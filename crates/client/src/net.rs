//! Network client: a WebSocket connection running on its own thread with a single-threaded tokio
//! runtime. The game (main) thread talks to it only through channels, so no Godot object is ever
//! touched off the main thread.
//!
//! - Reliable messages go through an unbounded queue, in order.
//! - Own player state and entity snapshots go through `watch` channels: latest-wins, so a slow
//!   link never builds a backlog of stale positions.
//! - What comes is bounded (`logic/inbound.rs`), and so is what waits for the game to look:
//!   beyond [`MAX_UNREAD`] we stop reading until it has.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use coop_protocol::secure::{Channel, Joining, checked};
use coop_protocol::{
    Binding, ClientMsg, EntityState, PROTOCOL_VERSION, PlayerKey, PlayerState, ServerMsg, decode,
    encode, normalize_player_name, normalize_world_code,
};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc as tmpsc, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use crate::logic::dev::netsim::{Class, Conditions, Link};
use crate::logic::inbound::{self, MAX_MESSAGE_BYTES};

/// How long a server may take to be reached and to welcome us (its name looked up included).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Why the connection ended when the server didn't ask for the proof of our key.
const UNASKED: &str = "the server did not ask who we are";

/// Why the connection ended when the player has to name a world first ([`NetEvent::TheWorld`]).
const MANY_WORLDS: &str = "the server has many worlds";

/// How often a server reached by a code is asked for a sign of life ([`NetClient::unheard`]).
const BEAT: Duration = Duration::from_secs(1);
/// The payload of those pings, which are no measurement for [`ping`].
const BEAT_MARK: &[u8] = b"beat";

/// What may wait for the game to look, in bytes as they came. That is minutes of a zone with a
/// hundred players in it, and hours of an ordinary one, so a game that stands still for a while
/// (loading, a dragged window, a slow machine) never gets there. Beyond it nothing is thrown away:
/// the network thread stops reading, and the server, which replaces old positions with new ones,
/// holds the rest.
pub const MAX_UNREAD: usize = 256 * 1024 * 1024;
/// The least a message counts for in [`MAX_UNREAD`] (what it takes in memory, about).
const MIN_COST: usize = 256;

/// Payload bytes and messages received / sent by this process's connection (all sessions),
/// for the `[net] traffic` log line (bandwidth measurements; WebSocket framing not counted).
pub mod traffic {
    use std::sync::atomic::{AtomicU64, Ordering};

    pub static BYTES_IN: AtomicU64 = AtomicU64::new(0);
    pub static BYTES_OUT: AtomicU64 = AtomicU64::new(0);
    pub static MSGS_IN: AtomicU64 = AtomicU64::new(0);
    pub static MSGS_OUT: AtomicU64 = AtomicU64::new(0);

    pub(super) fn add(bytes: &AtomicU64, msgs: &AtomicU64, n: usize) {
        bytes.fetch_add(n as u64, Ordering::Relaxed);
        msgs.fetch_add(1, Ordering::Relaxed);
    }

    /// (bytes in, bytes out, messages in, messages out) so far.
    pub fn totals() -> (u64, u64, u64, u64) {
        (
            BYTES_IN.load(Ordering::Relaxed),
            BYTES_OUT.load(Ordering::Relaxed),
            MSGS_IN.load(Ordering::Relaxed),
            MSGS_OUT.load(Ordering::Relaxed),
        )
    }
}

/// Round trip to the server, measured with WebSocket pings only while something asks
/// (the debug view's `net` layer).
pub mod ping {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    static WANTED: AtomicBool = AtomicBool::new(false);
    /// Microseconds (0 = not measured yet).
    static RTT: AtomicU32 = AtomicU32::new(0);

    /// Measures once more, along with the next state sent.
    pub fn ask() {
        WANTED.store(true, Ordering::Relaxed);
    }
    pub(super) fn wanted() -> bool {
        WANTED.load(Ordering::Relaxed) && WANTED.swap(false, Ordering::Relaxed)
    }
    pub(super) fn answered(at: std::time::Instant) {
        let us = at.elapsed().as_micros().clamp(1, u128::from(u32::MAX));
        RTT.store(us as u32, Ordering::Relaxed);
    }
    /// The last round trip (ms).
    pub fn rtt_ms() -> Option<f32> {
        match RTT.load(Ordering::Relaxed) {
            0 => None,
            us => Some(us as f32 / 1000.0),
        }
    }
}

/// `netsim`: simulated conditions of every connection of this process (packed; 0 = off).
static CONDITIONS: AtomicU64 = AtomicU64::new(0);

/// Sets the simulated network conditions (applies at once, and to later connections).
pub fn set_conditions(c: Conditions) {
    CONDITIONS.store(c.pack(), Ordering::Relaxed);
}

pub fn conditions() -> Conditions {
    Conditions::unpack(CONDITIONS.load(Ordering::Relaxed))
}

/// A message on its way out, held back by the simulation.
enum Outgoing {
    Msg(Box<ClientMsg>),
    State(PlayerState),
    Entities(Vec<EntityState>),
}

/// Both directions of a connection under simulated conditions (game thread).
struct Sim {
    start: Instant,
    inbound: Link<NetEvent>,
    outbound: Link<Outgoing>,
}

impl Sim {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            inbound: Link::new(1),
            outbound: Link::new(2),
        }
    }
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}

/// Which messages from the server a newer one replaces.
fn class_of(ev: &NetEvent) -> Class {
    match ev {
        NetEvent::Message(ServerMsg::PlayerState { id, .. }) => Class::Latest(id.0),
        NetEvent::Message(ServerMsg::EntityStates { .. }) => Class::Latest(u32::MAX),
        _ => Class::Reliable,
    }
}

/// Something the network thread reports to the game thread.
#[derive(Debug, Clone, PartialEq)]
pub enum NetEvent {
    Message(ServerMsg),
    /// `ServerMsg::Clock`, and when it came: until the game looks, up to a frame passes, always on
    /// the way back and never on the way there, and the clock would be off by half of it.
    Clock {
        sent: f64,
        server_ms: u64,
        at: Instant,
    },
    /// Which world this server has and whose it is (joining by code), before the `Hello`. An empty
    /// `code`: it has many, none was named, and nothing was said to it. `only`: it has just this
    /// one and has told its code; else the code is the one that was named.
    TheWorld {
        code: String,
        host: String,
        only: bool,
    },
    /// Connection closed or failed. No further events follow.
    Disconnected(String),
}

/// Makes the `Hello`, and the key that goes with it, for the world with this code.
pub type Greeting = Box<dyn FnOnce(&str) -> (ClientMsg, Option<PlayerKey>) + Send>;

/// What is said first.
enum Opening {
    Hello(Box<ClientMsg>, Option<PlayerKey>),
    /// Joining by code: which world is here? Then the `Hello` for it. `named`: the world to ask
    /// for if there are many (empty: none).
    Ask {
        named: String,
        greet: Greeting,
    },
}

/// A message that has just come.
fn arrived(msg: ServerMsg) -> NetEvent {
    match msg {
        ServerMsg::Clock { sent, server_ms } => NetEvent::Clock {
            sent,
            server_ms,
            at: Instant::now(),
        },
        m => NetEvent::Message(m),
    }
}

/// Events with what each counts for in [`MAX_UNREAD`].
type Costed = (usize, NetEvent);

/// The network thread's end of the way to the game.
struct Inbox {
    events: mpsc::Sender<Costed>,
    unread: Arc<AtomicUsize>,
    heard: Arc<Heard>,
}

/// When something last came from the server, whatever it was.
struct Heard {
    start: Instant,
    /// Milliseconds after `start`.
    last: AtomicU64,
}

impl Heard {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            last: AtomicU64::new(0),
        }
    }

    fn now(&self) {
        let ms = self.start.elapsed().as_millis() as u64;
        self.last.store(ms, Ordering::Relaxed);
    }

    fn ago(&self) -> Duration {
        let last = Duration::from_millis(self.last.load(Ordering::Relaxed));
        self.start.elapsed().saturating_sub(last)
    }
}

impl Inbox {
    /// A message of `bytes` on the wire. `Err`: the game has let go.
    fn message(&self, msg: ServerMsg, bytes: usize) -> Result<(), ()> {
        // (What can't be right is as if it had never come.)
        let Some(msg) = inbound::tidy(msg) else {
            return Ok(());
        };
        let cost = bytes.max(MIN_COST);
        self.unread.fetch_add(cost, Ordering::Relaxed);
        let ev = arrived(msg);
        self.events.send((cost, ev)).map_err(|_| ())
    }

    /// Nothing follows this message.
    fn last_word(&self, msg: ServerMsg, bytes: usize) -> String {
        match self.message(msg, bytes) {
            Ok(()) => "server closed the connection".into(),
            Err(()) => "client dropped".into(),
        }
    }

    fn full(&self) -> bool {
        self.unread.load(Ordering::Relaxed) >= MAX_UNREAD
    }
}

pub struct NetClient {
    reliable: tmpsc::UnboundedSender<ClientMsg>,
    state: watch::Sender<Option<PlayerState>>,
    entities: watch::Sender<Option<Vec<EntityState>>>,
    events: mpsc::Receiver<Costed>,
    unread: Arc<AtomicUsize>,
    /// Joined by code: the server is asked for signs of life.
    heard: Option<Arc<Heard>>,
    thread: Option<thread::JoinHandle<()>>,
    /// Only while `netsim` is on (or its last messages are still on the way).
    sim: RefCell<Option<Box<Sim>>>,
}

impl NetClient {
    /// Starts connecting to `url` (e.g. `ws://127.0.0.1:7777`, or `wss://relay.example.com`
    /// through a TLS proxy; see [`server_url`] for the accepted forms) and sends `hello` once
    /// connected. Returns immediately; failures arrive as [`NetEvent::Disconnected`].
    pub fn connect(url: String, hello: ClientMsg) -> Self {
        Self::connect_as(url, hello, None)
    }

    /// [`Self::connect`] with the private half of the key in `hello`, to prove it is ours. It
    /// stays in the network thread, which also adds the key for the connection to the `Hello`,
    /// tags and checks every frame (`coop_protocol::secure`), and hands on a `Welcome::proof`
    /// only if it holds: whoever reads one can believe it.
    pub fn connect_as(url: String, hello: ClientMsg, key: Option<PlayerKey>) -> Self {
        Self::start(server_url(&url), Opening::Hello(Box::new(hello), key))
    }

    /// Connects through a tunnel to the server of a friend, whose address `url` is in no text and
    /// no log. It is asked first which world it has ([`NetEvent::TheWorld`]), then `greet` says
    /// `Hello` there. `named`: the world to join if there are many (empty: that ends it).
    pub fn connect_by_code(url: String, named: String, greet: Greeting) -> Self {
        Self::start(url, Opening::Ask { named, greet })
    }

    fn start(url: String, opening: Opening) -> Self {
        let by_code = matches!(opening, Opening::Ask { .. });
        let (reliable_tx, reliable_rx) = tmpsc::unbounded_channel();
        let (state_tx, state_rx) = watch::channel(None);
        let (entities_tx, entities_rx) = watch::channel(None);
        let (event_tx, event_rx) = mpsc::channel();
        let unread = Arc::new(AtomicUsize::new(0));
        let heard = Arc::new(Heard::new());
        let inbox = Inbox {
            events: event_tx.clone(),
            unread: unread.clone(),
            heard: heard.clone(),
        };
        let heard = by_code.then_some(heard);

        let spawn = thread::Builder::new()
            .name("coop-net".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = event_tx.send((0, NetEvent::Disconnected(format!("runtime: {e}"))));
                        return;
                    }
                };
                let reason =
                    rt.block_on(run(url, opening, reliable_rx, state_rx, entities_rx, inbox));
                let _ = event_tx.send((0, NetEvent::Disconnected(reason)));
            });
        let (thread, events) = match spawn {
            Ok(t) => (Some(t), event_rx),
            Err(e) => {
                // Unlikely; surface it through the normal path.
                let (tx, rx) = mpsc::channel();
                let _ = tx.send((0, NetEvent::Disconnected(format!("thread spawn: {e}"))));
                (None, rx)
            }
        };
        Self {
            reliable: reliable_tx,
            state: state_tx,
            entities: entities_tx,
            events,
            unread,
            heard,
            thread,
            sim: RefCell::default(),
        }
    }

    /// How long nothing at all has come from a server joined by code. It is asked every second, so
    /// this is about the way there, not about whether anybody does something.
    pub fn unheard(&self) -> Option<Duration> {
        self.heard.as_ref().map(|h| h.ago())
    }

    /// Leaves, for whoever wants to wait until the server has been told.
    pub fn goodbye(mut self) -> Goodbye {
        Goodbye(self.thread.take())
    }

    /// Queues a reliable message.
    pub fn send(&self, msg: ClientMsg) {
        self.outgoing(Class::Reliable, Outgoing::Msg(Box::new(msg)));
    }

    /// Publishes own state (latest-wins).
    pub fn send_state(&self, state: PlayerState) {
        self.outgoing(Class::Latest(0), Outgoing::State(state));
    }

    /// Publishes entity snapshot (latest-wins). Only relayed if we are the authority.
    pub fn send_entities(&self, states: Vec<EntityState>) {
        self.outgoing(Class::Latest(1), Outgoing::Entities(states));
    }

    fn outgoing(&self, class: Class, out: Outgoing) {
        let c = conditions();
        if c.off() && self.sim.borrow().is_none() {
            return self.hand_over(out);
        }
        let mut sim = self.sim.borrow_mut();
        let sim = sim.get_or_insert_with(|| Box::new(Sim::new()));
        sim.outbound.push(sim.now(), &c, class, out);
    }

    /// To the network thread.
    fn hand_over(&self, out: Outgoing) {
        match out {
            Outgoing::Msg(m) => {
                if matches!(*m, ClientMsg::SetZone { .. }) {
                    // What was said last of the old zone and is not sent yet never is: sent after
                    // this, the server would take it for the new one (where we stand, and the
                    // health of its foes).
                    let _ = self.state.send(None);
                    let _ = self.entities.send(None);
                }
                let _ = self.reliable.send(*m);
            }
            Outgoing::State(s) => {
                let _ = self.state.send(Some(s));
            }
            Outgoing::Entities(e) => {
                let _ = self.entities.send(Some(e));
            }
        }
    }

    /// What has come since the last look.
    fn arrivals(&self) -> impl Iterator<Item = NetEvent> + '_ {
        self.events.try_iter().map(|(cost, ev)| {
            self.unread.fetch_sub(cost, Ordering::Relaxed);
            ev
        })
    }

    /// Drains pending events without blocking.
    pub fn poll(&self) -> Vec<NetEvent> {
        let c = conditions();
        if c.off() && self.sim.borrow().is_none() {
            return self.arrivals().collect();
        }
        let mut slot = self.sim.borrow_mut();
        let sim = slot.get_or_insert_with(|| Box::new(Sim::new()));
        if c.off() {
            // Switched off: what is still on the way arrives now, in order.
            sim.outbound
                .drain()
                .into_iter()
                .for_each(|o| self.hand_over(o));
            let mut events = sim.inbound.drain();
            events.extend(self.arrivals());
            *slot = None;
            return events;
        }
        let now = sim.now();
        while let Some(o) = sim.outbound.pop(now) {
            self.hand_over(o);
        }
        for ev in self.arrivals() {
            // (Its simulated way begins when it came.)
            let came = match &ev {
                NetEvent::Clock { at, .. } => at.duration_since(sim.start).as_secs_f64(),
                _ => now,
            };
            sim.inbound.push(came, &c, class_of(&ev), ev);
        }
        std::iter::from_fn(|| sim.inbound.pop(now))
            .map(|ev| match ev {
                NetEvent::Clock {
                    sent, server_ms, ..
                } => arrived(ServerMsg::Clock { sent, server_ms }),
                ev => ev,
            })
            .collect()
    }

    /// Blocks up to `timeout` for the next event (tests / tools only; never on the game thread).
    pub fn wait_event(&self, timeout: Duration) -> Option<NetEvent> {
        let (cost, ev) = self.events.recv_timeout(timeout).ok()?;
        self.unread.fetch_sub(cost, Ordering::Relaxed);
        Some(ev)
    }
}

impl Drop for NetClient {
    fn drop(&mut self) {
        if let Some(mut sim) = self.sim.take() {
            sim.outbound
                .drain()
                .into_iter()
                .for_each(|o| self.hand_over(o));
        }
        // Best-effort polite leave; dropping the senders then ends the network task.
        let _ = self.reliable.send(ClientMsg::Leave);
    }
}

/// A connection that is being closed.
pub struct Goodbye(Option<thread::JoinHandle<()>>);

impl Goodbye {
    /// Whether it is closed, by the end of this time at most.
    pub fn wait(&self, at_most: Duration) -> bool {
        let end = Instant::now() + at_most;
        while self.0.as_ref().is_some_and(|t| !t.is_finished()) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            thread::sleep(left.min(Duration::from_millis(2)));
        }
        true
    }
}

/// Normalises a server address typed by a player into a WebSocket URL:
/// `host:port` → `ws://host:port`, `http://` → `ws://`, `https://` → `wss://`; `ws://` and
/// `wss://` are kept. Surrounding whitespace is ignored.
pub fn server_url(input: &str) -> String {
    let s = input.trim();
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("ws://") || lower.starts_with("wss://") {
        s.to_owned()
    } else if lower.starts_with("https://") {
        format!("wss://{}", &s["https://".len()..])
    } else if lower.starts_with("http://") {
        format!("ws://{}", &s["http://".len()..])
    } else if s.contains("://") {
        // Unknown scheme: let the connector report it.
        s.to_owned()
    } else {
        format!("ws://{s}")
    }
}

/// Makes `ring` the process-wide rustls crypto provider (once; harmless if already set).
///
/// `ring` is deprecated in rustls only for lacking post-quantum key exchange; it is kept because
/// it builds everywhere without CMake/NASM (unlike aws-lc-rs), which matters for the Windows and
/// macOS release builds. A game relay's traffic does not need post-quantum secrecy.
#[allow(deprecated)]
fn install_tls_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

async fn run(
    url: String,
    opening: Opening,
    mut reliable: tmpsc::UnboundedReceiver<ClientMsg>,
    mut state: watch::Receiver<Option<PlayerState>>,
    mut entities: watch::Receiver<Option<Vec<EntityState>>>,
    inbox: Inbox,
) -> String {
    install_tls_provider();
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let deadline = tokio::time::Instant::now() + CONNECT_TIMEOUT;
    // (What the reasons say, which are logged.)
    let by_code = matches!(opening, Opening::Ask { .. });
    let shown = match &opening {
        Opening::Ask { .. } => "the friend's game",
        // (Its port is of this start only, and nobody else's business.)
        Opening::Hello(hello, _) if to_own_game(hello) => "our own server",
        Opening::Hello(..) => &url,
    };
    let ws = tokio::select! {
        // (`true`: no Nagle, or a small message can wait about 40 ms for the last one's ACK.)
        r = tokio::time::timeout_at(
            deadline,
            tokio_tungstenite::connect_async_with_config(&url, Some(config), true),
        ) => match r {
            Ok(Ok((ws, _))) => ws,
            Ok(Err(e)) => return format!("connect to {shown} failed: {e}"),
            Err(_) => return format!("connect to {shown} timed out"),
        },
        // Cancelled meanwhile: never knock at that server.
        () = dropped(state.clone()) => return "client dropped".into(),
    };
    let (mut sink, mut source) = ws.split();

    let mut channel: Option<Channel> = None;

    macro_rules! send_frame {
        ($bytes:expr) => {
            if let Err(e) = sink.send(Message::Binary($bytes.into())).await {
                return format!("send failed: {e}");
            }
        };
    }
    macro_rules! send {
        ($msg:expr) => {
            match encode(&$msg) {
                Ok(mut b) => {
                    if let Some(c) = &mut channel {
                        b = c.seal.seal(&b);
                    }
                    traffic::add(&traffic::BYTES_OUT, &traffic::MSGS_OUT, b.len());
                    send_frame!(b);
                }
                Err(e) => return format!("encode failed: {e}"),
            }
        };
    }

    let (hello, key) = match opening {
        Opening::Hello(hello, key) => (*hello, key),
        Opening::Ask { named, greet } => {
            // (No tag yet, on either side. What is answered only says which key of ours to take
            // and what to call the world; the login proves the rest.)
            send!(ClientMsg::WhichWorld {
                version: PROTOCOL_VERSION
            });
            let first = tokio::time::timeout_at(deadline, first_frame(&mut source)).await;
            let (code, host) = match first {
                Ok(Ok((Ok(ServerMsg::TheWorld { code, host }), _))) => (code, host),
                Ok(Ok((Ok(msg @ ServerMsg::Rejected(_)), frame))) => {
                    return inbox.last_word(msg, frame.len());
                }
                Ok(Ok((Ok(_), _))) => return "protocol error: not the world asked for".into(),
                Ok(Ok((Err(e), _))) => return format!("protocol error: {e}"),
                Ok(Err(why)) => return why,
                Err(_) => return format!("connect to {shown} timed out: no world"),
            };
            inbox.heard.now();
            let tidy = |s: &str, f: fn(&str) -> String| match s.trim() {
                "" => String::new(),
                s => f(s),
            };
            let code = tidy(&code, normalize_world_code);
            let host = tidy(&host, normalize_player_name);
            let only = !code.is_empty();
            // (What was typed for another world.)
            let strangers = only && !named.is_empty() && named != code;
            let world = if only { code } else { named };
            let known = NetEvent::TheWorld {
                code: world.clone(),
                host,
                only,
            };
            if inbox.events.send((0, known)).is_err() {
                return "client dropped".into();
            }
            if world.is_empty() {
                return MANY_WORLDS.into();
            }
            let (mut hello, key) = greet(&world);
            if let (true, ClientMsg::Hello { who, .. }) = (strangers, &mut hello) {
                // Its password is nobody's business here.
                who.password = Default::default();
            }
            (hello, key)
        }
    };

    if let Some(key) = key {
        let joining = match Joining::new(hello, key) {
            Ok(j) => j,
            Err(e) => return format!("can't join: {e}"),
        };
        send_frame!(joining.hello().to_vec());
        // The server asks for the proof before anything else; until it has it we send nothing.
        // (Or it refuses us at once.)
        match tokio::time::timeout(CONNECT_TIMEOUT, first_frame(&mut source)).await {
            Ok(Ok((Ok(ServerMsg::Prove { .. }), frame))) => match joining.answer(&frame) {
                Ok((proof, c)) => {
                    send_frame!(proof);
                    channel = Some(c);
                }
                Err(e) => return format!("protocol error: {e}"),
            },
            // (No tag: it says nothing that anybody in between couldn't, by hanging up.)
            Ok(Ok((Ok(msg @ ServerMsg::Rejected(_)), frame))) => {
                return inbox.last_word(msg, frame.len());
            }
            // We said who we are, and somebody goes on as if we hadn't.
            Ok(Ok((Ok(_), _))) => return UNASKED.into(),
            Ok(Ok((Err(e), _))) => return format!("protocol error: {e}"),
            Ok(Err(why)) => return why,
            Err(_) => return "the server timed out".into(),
        }
    } else {
        send!(hello);
    }
    let transcript = channel.as_ref().map(|c| c.transcript);
    let mut pinged: Option<Instant> = None;
    let mut answered = false;
    let mut beat = tokio::time::interval(BEAT);
    beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    inbox.heard.now();

    loop {
        tokio::select! {
            // Something took the connection and says nothing.
            () = tokio::time::sleep_until(deadline), if !answered => {
                return format!("connect to {shown} timed out: no welcome");
            }
            // The game is far behind: it reads first.
            () = tokio::time::sleep(Duration::from_millis(20)), if inbox.full() => {}
            _ = beat.tick(), if by_code => {
                let mark = Message::Ping(BEAT_MARK.into());
                if let Err(e) = sink.send(mark).await {
                    return format!("send failed: {e}");
                }
            }
            frame = source.next(), if !inbox.full() => {
                inbox.heard.now();
                let bytes = match frame {
                    Some(Ok(Message::Binary(b))) => b,
                    Some(Ok(Message::Close(_))) | None => return "server closed the connection".into(),
                    Some(Ok(Message::Pong(p))) if p[..] == *BEAT_MARK => continue,
                    Some(Ok(Message::Pong(_))) => {
                        if let Some(at) = pinged.take() {
                            ping::answered(at);
                        }
                        continue;
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return format!("connection error: {e}"),
                };
                answered = true;
                traffic::add(&traffic::BYTES_IN, &traffic::MSGS_IN, bytes.len());
                let bytes = match &mut channel {
                    Some(c) => match c.open.open(&bytes) {
                        Some(b) => b,
                        None => return "connection closed: a message was changed on the way".into(),
                    },
                    None => &bytes[..],
                };
                match decode::<ServerMsg>(bytes) {
                    Ok(ServerMsg::Bundle { frames }) => {
                        // Bundled snapshots (v13): each frame is a message of its own.
                        for f in frames {
                            match decode::<ServerMsg>(&f) {
                                Ok(ServerMsg::Bundle { .. }) => {}
                                Ok(msg) => {
                                    let msg = checked(msg, transcript.as_ref());
                                    if inbox.message(msg, f.len()).is_err() {
                                        return "client dropped".into();
                                    }
                                }
                                Err(e) => return format!("protocol error: {e}"),
                            }
                        }
                    }
                    Ok(msg) => {
                        let msg = checked(msg, transcript.as_ref());
                        if inbox.message(msg, bytes.len()).is_err() {
                            return "client dropped".into();
                        }
                    }
                    Err(e) => return format!("protocol error: {e}"),
                }
            }
            msg = reliable.recv() => {
                match msg {
                    Some(ClientMsg::Leave) | None => {
                        send!(ClientMsg::Leave);
                        let _ = sink.close().await;
                        return "left".into();
                    }
                    Some(m) => send!(m),
                }
            }
            changed = state.changed() => {
                if changed.is_err() { return "client dropped".into(); }
                // (Before the state: a small packet behind another waits for its answer.)
                if ping::wanted() {
                    pinged = Some(Instant::now());
                    if let Err(e) = sink.send(Message::Ping(Vec::new().into())).await {
                        return format!("send failed: {e}");
                    }
                }
                let s = *state.borrow_and_update();
                if let Some(s) = s { send!(ClientMsg::State(s)); }
            }
            changed = entities.changed() => {
                if changed.is_err() { return "client dropped".into(); }
                let e = entities.borrow_and_update().clone();
                if let Some(e) = e { send!(ClientMsg::EntityStates(e)); }
            }
        }
    }
}

/// Whether this is for the server in our own program (or, as a bot, in the one that started us).
fn to_own_game(hello: &ClientMsg) -> bool {
    matches!(hello, ClientMsg::Hello { who, .. } if who.binding.kind == Binding::OWN_GAME)
}

/// The server's first binary frame, as it came and decoded.
async fn first_frame(
    source: &mut (
             impl futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
             + Unpin
         ),
) -> Result<
    (
        Result<ServerMsg, coop_protocol::CodecError>,
        tokio_tungstenite::tungstenite::Bytes,
    ),
    String,
> {
    loop {
        match source.next().await {
            Some(Ok(Message::Binary(b))) => return Ok((decode::<ServerMsg>(&b), b)),
            Some(Ok(Message::Close(_))) | None => {
                return Err("server closed the connection".to_owned());
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(format!("connection error: {e}")),
        }
    }
}

/// Ends when the game has let go of its [`NetClient`].
async fn dropped(mut state: watch::Receiver<Option<PlayerState>>) {
    while state.changed().await.is_ok() {}
}

/// What a player reads on the connect screen when the server at `url` could not be joined: what
/// went wrong and what to try (`raw`: the reason in the log).
pub fn join_failure(raw: &str, url: &str) -> String {
    // (Without the address in it: "duckdns.org" is no trouble with names.)
    let r = raw
        .to_ascii_lowercase()
        .replace(&server_url(url).to_ascii_lowercase(), "");
    let secure = url.to_ascii_lowercase().starts_with("wss://");
    let shown = url.strip_prefix("ws://").unwrap_or(url);
    let host = shown.strip_prefix("wss://").unwrap_or(shown);
    // (Nobody writes the port of a web address, so its absence is easy to miss.)
    let port = if secure
        || host
            .rsplit(':')
            .next()
            .is_some_and(|p| p.parse::<u16>().is_ok())
    {
        "Check the address and the port"
    } else {
        "The address has no port: most servers want :7777 behind it"
    };
    let has = |words: &[&str]| words.iter().any(|w| r.contains(w));
    let closed = format!("{shown} closed the connection. {port}, or try again in a moment.");
    if raw == UNASKED {
        format!(
            "{shown} did not check who you are, so somebody may be in between. You were not \
             joined. Try another network, or a wss:// address if the server has one."
        )
    } else if has(&["dns", "lookup", "resolve", "no such host", "not known"]) {
        format!("There is no server called {shown}. Check the spelling, and that you are online.")
    } else if has(&["url error", "uri", "invalid socket address", "http format"]) {
        format!(
            "\"{shown}\" is not a server address. Write it like 203.0.113.5:7777 or \
             wss://relay.example.com."
        )
    } else if has(&["timed out", "timeout"]) {
        format!(
            "{shown} did not answer within {} seconds. {port}, and that its firewall lets you in.",
            CONNECT_TIMEOUT.as_secs()
        )
    } else if has(&["refused", "unreachable", "no route"]) {
        format!("Can't reach the server at {shown}. Is it running? {port}.")
    } else if secure
        && has(&[
            "tls",
            "certificate",
            "handshake",
            "corrupt",
            "invalid message",
        ])
    {
        format!("No secure connection to {shown}. If its host set up no TLS, try ws:// instead.")
    } else if has(&["handshake not finished"]) {
        closed
    } else if has(&[
        "http error",
        "httparse",
        "handshake",
        "protocol error",
        "sec-websocket",
    ]) {
        format!("Something else than a game server answers at {shown}. {port}.")
    } else {
        closed
    }
}

/// [`join_failure`] for a friend's world joined by code (`host`: whose, if known). The address of
/// the tunnel is in neither.
pub fn code_failure(raw: &str, host: &str) -> String {
    use crate::logic::online::{Trouble, their, who, whose};
    let r = raw.to_ascii_lowercase();
    if raw == UNASKED {
        format!(
            "The game at the other end did not check who you are, so it may not be {}. You were \
             not joined. Ask for the code again.",
            whose(host)
        )
    } else if r.contains("timed out") {
        Trouble::TimedOut.text(host)
    } else if r.contains("protocol error") {
        format!(
            "{} game gives answers that make no sense. Try again in a moment.",
            their(host)
        )
    } else {
        format!(
            "{} closed the connection. Try again in a moment.",
            who(host)
        )
    }
}

/// What a player reads when a server refuses them for a different network version: which side
/// has to update.
pub fn version_refusal(server: u16, ours: u16) -> String {
    use std::cmp::Ordering::*;
    match server.cmp(&ours) {
        Greater => format!(
            "This server runs a newer version of the game (network v{server}, yours v{ours}). \
             Update your game to play on it."
        ),
        Less => format!(
            "This server runs an older version of the game (network v{server}, yours v{ours}). \
             Its host needs to update the server."
        ),
        Equal => "The server refused the join".to_owned(),
    }
}

/// A player-facing explanation of a lost / failed connection (the raw reason goes to the log).
pub fn friendly_reason(raw: &str) -> String {
    let r = raw.to_ascii_lowercase();
    if raw == UNASKED {
        "The server did not check who you are: not joined, somebody may be in between".into()
    } else if r.contains("refused") || r.contains("unreachable") || r.contains("no route") {
        "Can't reach the server (is it running? check the address and port)".into()
    } else if r.contains("dns") || r.contains("lookup") || r.contains("resolve") {
        "Unknown server address (check the spelling)".into()
    } else if r.contains("timed out") || r.contains("timeout") {
        "The server did not answer in time".into()
    } else if r.contains("tls") || r.contains("certificate") || r.contains("handshake") {
        "Secure connection failed (wss:// needs a TLS proxy; try ws://)".into()
    } else if r.contains("closed") || r.contains("reset") || r.contains("eof") {
        "The connection to the server was lost".into()
    } else {
        "Connection problem".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The network thread takes what is ready in any order: a position of the old zone sent after
    /// `SetZone` would stand in the new one, and an ally who travels to us would land there.
    #[test]
    fn nothing_of_the_old_zone_is_sent_after_leaving_it() {
        let (reliable, mut sent) = tmpsc::unbounded_channel();
        let (state, state_rx) = watch::channel(None);
        let (entities, entities_rx) = watch::channel(None);
        let (_events_tx, events) = mpsc::channel();
        let c = NetClient {
            reliable,
            state,
            entities,
            events,
            unread: Default::default(),
            heard: None,
            thread: None,
            sim: RefCell::default(),
        };
        c.hand_over(Outgoing::State(PlayerState::default()));
        c.hand_over(Outgoing::Entities(Vec::new()));
        c.hand_over(Outgoing::Msg(Box::new(ClientMsg::Clock { sent: 1.0 })));
        assert!(state_rx.borrow().is_some() && entities_rx.borrow().is_some());
        c.hand_over(Outgoing::Msg(Box::new(ClientMsg::SetZone {
            zone: "a".into(),
            visitor: Default::default(),
        })));
        assert!(state_rx.borrow().is_none() && entities_rx.borrow().is_none());
        c.hand_over(Outgoing::State(PlayerState::default()));
        assert!(state_rx.borrow().is_some(), "the new zone's are");
        assert!(matches!(sent.try_recv(), Ok(ClientMsg::Clock { .. })));
        assert!(matches!(sent.try_recv(), Ok(ClientMsg::SetZone { .. })));
    }

    #[test]
    fn a_version_refusal_says_who_must_update() {
        assert!(version_refusal(16, 15).contains("Update your game"));
        assert!(version_refusal(14, 15).contains("host needs to update the server"));
        assert!(version_refusal(14, 15).contains("v14") && version_refusal(14, 15).contains("v15"));
    }

    #[test]
    fn server_urls_are_normalised() {
        assert_eq!(server_url("127.0.0.1:7777"), "ws://127.0.0.1:7777");
        assert_eq!(server_url("  host:1 "), "ws://host:1");
        assert_eq!(server_url("ws://h:1"), "ws://h:1");
        assert_eq!(
            server_url("wss://relay.example.com"),
            "wss://relay.example.com"
        );
        assert_eq!(
            server_url("WSS://Relay.example.com/x"),
            "WSS://Relay.example.com/x"
        );
        assert_eq!(
            server_url("https://relay.example.com"),
            "wss://relay.example.com"
        );
        assert_eq!(server_url("HTTP://h:2"), "ws://h:2");
    }

    /// The TLS stack is compiled in and reports certificate problems as connection errors
    /// (no network needed: a local plain-TCP listener that is not speaking TLS).
    #[test]
    fn wss_uses_tls() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                use std::io::Write;
                let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        let c = NetClient::connect(format!("wss://{addr}"), hello("x"));
        match c.wait_event(Duration::from_secs(10)) {
            Some(NetEvent::Disconnected(reason)) => {
                assert!(
                    !reason.contains("TLS support not compiled in"),
                    "rustls missing: {reason}"
                );
                assert!(reason.contains("failed"), "{reason}");
            }
            other => panic!("expected a TLS failure, got {other:?}"),
        }
    }
    use coop_protocol::{Appearance, PROTOCOL_VERSION, PlayerId, Welcome};

    fn start_server() -> String {
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                tx.send(l.local_addr().unwrap()).unwrap();
                coop_server::serve(l, std::future::pending()).await.unwrap();
            });
        });
        format!("ws://{}", rx.recv().unwrap())
    }

    fn hello(name: &str) -> ClientMsg {
        ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: name.into(),
            world: "net-test".into(),
            appearance: Appearance::default(),
            who: Default::default(),
        }
    }

    fn welcome(c: &NetClient) -> Welcome {
        match c.wait_event(Duration::from_secs(5)) {
            Some(NetEvent::Message(ServerMsg::Welcome(w))) => w,
            other => panic!("expected welcome, got {other:?}"),
        }
    }

    fn wait_for(c: &NetClient, mut pred: impl FnMut(&ServerMsg) -> bool) -> ServerMsg {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if let Some(NetEvent::Message(m)) = c.wait_event(Duration::from_millis(100))
                && pred(&m)
            {
                return m;
            }
        }
        panic!("timed out");
    }

    #[test]
    fn two_clients_see_each_other_and_leave() {
        let url = start_server();
        let a = NetClient::connect(url.clone(), hello("A"));
        let wa = welcome(&a);
        let b = NetClient::connect(url, hello("B"));
        let wb = welcome(&b);
        assert_eq!(wb.players.len(), 1);
        assert_eq!(wb.authority, wa.your_id);

        wait_for(
            &a,
            |m| matches!(m, ServerMsg::PlayerJoined(p) if p.id == wb.your_id),
        );

        b.send_state(PlayerState {
            pos: [42.0, 1.0],
            ..Default::default()
        });
        let m = wait_for(&a, |m| matches!(m, ServerMsg::PlayerState { .. }));
        assert!(
            matches!(m, ServerMsg::PlayerState { id, state } if id == wb.your_id && state.pos[0] == 42.0)
        );

        drop(a);
        wait_for(&b, |m| *m == ServerMsg::PlayerLeft { id: wa.your_id });
        let m = wait_for(&b, |m| matches!(m, ServerMsg::AuthorityChanged { .. }));
        assert_eq!(
            m,
            ServerMsg::AuthorityChanged {
                authority: PlayerId(wb.your_id.0)
            }
        );
    }

    /// A server that says `frames`, one after another, to whoever comes.
    fn server_saying(frames: Vec<Vec<u8>>) -> String {
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                tx.send(l.local_addr().unwrap()).unwrap();
                let (tcp, _) = l.accept().await.unwrap();
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                for f in frames {
                    if ws.send(Message::Binary(f.into())).await.is_err() {
                        return;
                    }
                }
                std::future::pending::<()>().await;
            });
        });
        format!("ws://{}", rx.recv().unwrap())
    }

    fn chat(len: usize) -> Vec<u8> {
        encode(&ServerMsg::Event {
            from: PlayerId(1),
            event: coop_protocol::GameEvent::Chat {
                text: "x".repeat(len),
            },
        })
        .unwrap()
    }

    #[test]
    fn a_message_beyond_all_measure_ends_the_connection() {
        let url = server_saying(vec![chat(MAX_MESSAGE_BYTES - 100), chat(MAX_MESSAGE_BYTES)]);
        let c = NetClient::connect(url, hello("A"));
        let first = c.wait_event(Duration::from_secs(20));
        assert!(matches!(
            first,
            Some(NetEvent::Message(ServerMsg::Event { .. }))
        ));
        let then = c.wait_event(Duration::from_secs(20));
        assert!(matches!(then, Some(NetEvent::Disconnected(_))), "{then:?}");
    }

    /// Nothing is lost when the game looks away for long: the rest waits outside.
    #[test]
    fn a_game_that_does_not_look_is_not_buried() {
        const N: usize = 40;
        let each = MAX_MESSAGE_BYTES - 100;
        let url = server_saying(vec![chat(each); N]);
        let c = NetClient::connect(url, hello("A"));
        let since = Instant::now();
        while c.unread.load(Ordering::Relaxed) < MAX_UNREAD {
            assert!(since.elapsed() < Duration::from_secs(60), "never got there");
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(300));
        let waits = c.unread.load(Ordering::Relaxed);
        assert!(waits <= MAX_UNREAD + MAX_MESSAGE_BYTES, "{waits}");
        for i in 0..N {
            let ev = c.wait_event(Duration::from_secs(20));
            assert!(matches!(ev, Some(NetEvent::Message(_))), "{i}: {ev:?}");
        }
        assert_eq!(c.unread.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn a_ping_is_measured_when_asked() {
        let c = NetClient::connect(start_server(), hello("A"));
        welcome(&c);
        ping::ask();
        c.send_state(PlayerState::default());
        for _ in 0..500 {
            if let Some(ms) = ping::rtt_ms() {
                eprintln!("round trip {ms} ms");
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("no answer to the ping");
    }

    #[test]
    fn connection_failure_is_reported() {
        // Port 1 on localhost: nothing listens there.
        let c = NetClient::connect("ws://127.0.0.1:1".into(), hello("x"));
        match c.wait_event(Duration::from_secs(6)) {
            Some(NetEvent::Disconnected(_)) => {}
            other => panic!("expected Disconnected, got {other:?}"),
        }
    }

    /// What `url` ends in, as the connect screen says it (nothing may welcome us).
    fn failure(url: &str) -> String {
        let url = server_url(url);
        let c = NetClient::connect(url.clone(), hello("x"));
        match c.wait_event(CONNECT_TIMEOUT + Duration::from_secs(5)) {
            Some(NetEvent::Disconnected(raw)) => {
                let text = join_failure(&raw, &url);
                eprintln!("{raw}\n  -> {text}");
                text
            }
            other => panic!("expected Disconnected, got {other:?}"),
        }
    }

    /// A listener that does `with` to whoever connects; its address.
    fn listener(with: fn(std::net::TcpStream)) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        thread::spawn(move || l.incoming().flatten().for_each(with));
        addr
    }

    #[test]
    fn a_failed_join_says_what_and_what_to_try() {
        assert!(failure("127.0.0.1:1").contains("Can't reach the server at 127.0.0.1:1. Is it"));
        assert!(failure("nobody.invalid:7777").contains("no server called nobody.invalid:7777"));
        for garbage in ["not an address", "ws://", "foo://bar", "host:port:7"] {
            assert!(
                failure(garbage).contains("not a server address"),
                "{garbage}"
            );
        }
        let web = listener(|mut s| {
            use std::io::{Read, Write};
            let _ = s.read(&mut [0; 1024]);
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        });
        assert!(failure(&web).contains("Something else than a game server"));
        assert!(failure(&listener(drop)).contains("closed the connection"));
        // Words in the address are not the reason.
        for host in ["home.duckdns.org:7777", "mauri-pc:7777"] {
            let raw = format!("connect to ws://{host} failed: IO error: Connection refused");
            for url in [host.to_owned(), format!("ws://{host}")] {
                assert!(join_failure(&raw, &url).contains("Is it running?"), "{url}");
            }
            let raw = format!("connect to ws://{host} timed out");
            assert!(
                join_failure(&raw, host).contains("did not answer"),
                "{host}"
            );
        }
        let bare = join_failure("Connection refused", "ws://myserver");
        assert!(bare.contains(":7777 behind it"), "{bare}");
    }

    #[test]
    fn a_server_that_says_nothing_times_out() {
        // Takes the connection and never answers.
        let mute = listener(std::mem::forget);
        let t = Instant::now();
        assert!(failure(&mute).contains("did not answer within 10 seconds"));
        assert!(t.elapsed() < CONNECT_TIMEOUT + Duration::from_secs(2));
    }

    /// A cancelled attempt never joins, even when the server answers later.
    #[test]
    fn a_cancelled_attempt_ends_at_once() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", l.local_addr().unwrap());
        let c = NetClient::connect(url, hello("x"));
        let (mut s, _) = l.accept().unwrap();
        drop(c);
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // Its request for a WebSocket, then nothing: hung up.
        let mut all = Vec::new();
        std::io::Read::read_to_end(&mut s, &mut all).expect("still connected");
    }

    #[test]
    fn friendly_reasons() {
        assert!(
            super::friendly_reason(
                "connect to ws://h:1 failed: IO error: Connection refused (os error 111)"
            )
            .contains("Can't reach")
        );
        assert!(super::friendly_reason("connection closed by server").contains("lost"));
        assert!(super::friendly_reason("weird").contains("Connection problem"));
    }

    /// The game may stand still (minimised, loading, a debugger) for as long as it likes: the
    /// network thread answers the server's pings by itself, and the server keeps us.
    #[test]
    fn a_game_that_stands_still_is_not_dropped() {
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                tx.send(l.local_addr().unwrap()).unwrap();
                let limits = coop_server::Limits {
                    silence: Duration::from_millis(900),
                    ..Default::default()
                };
                let forever = std::future::pending();
                coop_server::serve_with(l, forever, limits).await.unwrap();
            });
        });
        let c = NetClient::connect(format!("ws://{}", rx.recv().unwrap()), hello("A"));
        welcome(&c);
        thread::sleep(Duration::from_secs(4));
        c.send(ClientMsg::Clock { sent: 5.0 });
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match c.wait_event(Duration::from_secs(5)) {
                Some(NetEvent::Clock { sent, .. }) => break assert_eq!(sent, 5.0),
                Some(NetEvent::Message(_)) if Instant::now() < deadline => {}
                other => panic!("{other:?}"),
            }
        }
    }
}
