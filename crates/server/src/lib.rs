//! Server for coop-action-rpg.
//!
//! The server knows about *worlds* (keyed by a normalised join code, created on first join and
//! kept in a [`store`], or dropped when the last player leaves) and the players in them. It:
//! - runs every zone that has players in it (`zones.rs`): foes, gates, trials, world events,
//! - hands each newcomer to a zone all that is in it,
//! - relays players' snapshots latest-wins and what they do reliably.
//!
//! Each client is trusted with its own character, and with what its blows do.

mod guests;
mod hub;
mod interest;
mod limits;
mod outbox;
pub mod store;
mod zones;

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use coop_protocol::secure::{self, Open, Seal};
use coop_protocol::{
    Binding, ClientMsg, PROTOCOL_VERSION, PlayerId, RejectReason, ServerMsg, decode, encode,
    hello_version, normalize_player_name, normalize_world_code,
};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::{Bytes, Message};
use tracing::{debug, info, warn};

pub use coop_sim::content::Content;
pub use coop_sim::zone_sim::Hooks;
pub use guests::{Control, DevTools, Guest};
pub use hub::{Hub, OnlyWorld};
pub use limits::Limits;
use limits::{Load, Pace, Places, Rarely};
use outbox::Outbox;
#[doc(hidden)]
pub use zones::Trip;

static PLAIN_RELAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns interest management and snapshot bundling off (`--plain-relay`): every snapshot to
/// everyone in the zone, one message each, as before protocol v13. For measurements.
pub fn set_plain_relay(on: bool) {
    PLAIN_RELAY.store(on, std::sync::atomic::Ordering::Relaxed);
}

static ANNOUNCED_VERSION: std::sync::atomic::AtomicU16 =
    std::sync::atomic::AtomicU16::new(PROTOCOL_VERSION);

/// Test hook (`--test-protocol-version`, hidden): behave as a relay of another network version
/// in the handshake, so a client's "update your game / the server" message can be tested
/// end to end without an old build.
pub fn set_announced_version(v: u16) {
    ANNOUNCED_VERSION.store(v, std::sync::atomic::Ordering::Relaxed);
}

fn announced_version() -> u16 {
    ANNOUNCED_VERSION.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn plain_relay() -> bool {
    PLAIN_RELAY.load(std::sync::atomic::Ordering::Relaxed)
}

/// How long a fresh connection may take to send its `Hello`.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// How long everything before the welcome may take together: the request, the `Hello`, the
/// proof, the password, the world's files. (The game itself gives up after 10 seconds.)
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

/// How long shutdown waits for open connections to close cleanly before giving up on them.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// How long a closed connection may take to hear the last of what was queued for it.
const LAST_WORDS: Duration = Duration::from_secs(4);

/// The same for a guest once the server stops: the host is quitting the game, and must not be
/// kept by somebody who doesn't listen.
const LAST_WORDS_TO_GUESTS: Duration = Duration::from_millis(1000);

/// Largest WebSocket message (and frame) a client may send. The biggest legitimate one is a request
/// with goods (some 16 KB); tungstenite's default (64 MiB) let one client make
/// the server buffer that much.
pub const MAX_MESSAGE_BYTES: usize = 256 * 1024;

/// Undecodable messages a connection may send before it is dropped (a wrong or broken client;
/// a few stray frames are tolerated).
const MAX_BAD_MESSAGES: u32 = 64;

/// Accepts connections on `listener` until `shutdown` resolves, then closes every open
/// connection (WebSocket close frame, so clients see "server closed the connection") and waits
/// up to [`SHUTDOWN_GRACE`] for them to finish.
///
/// Besides WebSocket upgrades, a plain `GET /health` (or `/healthz`) answers `200 ok` for
/// load balancers and container health checks; any other plain HTTP request gets a short
/// `426 Upgrade Required` text explaining what this port is.
pub async fn serve(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
) -> anyhow::Result<()> {
    serve_with(listener, shutdown, Limits::default()).await
}

/// [`serve`] with explicit [`Limits`].
pub async fn serve_with(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
    limits: Limits,
) -> anyhow::Result<()> {
    serve_stored(listener, shutdown, limits, None).await
}

/// How often changed zones are written, empty worlds put away and the zones' threads looked after.
const UPKEEP: Duration = Duration::from_secs(1);
/// How often worlds are checked for expiry (`store::Config::expire_days`).
const EXPIRY: Duration = Duration::from_secs(6 * 60 * 60);

/// [`serve_with`], keeping the worlds in `store` (`None`: nothing is kept). Everything is on the
/// disk when it returns.
pub async fn serve_stored(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
    limits: Limits,
    store: Option<store::Store>,
) -> anyhow::Result<()> {
    let by_address = || Some(Binding::none());
    serve_bound(listener, shutdown, limits, store, by_address).await
}

/// [`serve_stored`] for a listener that players reach in a way of its own: see [`Entrance::way`].
pub async fn serve_bound(
    listener: TcpListener,
    shutdown: impl Future<Output = ()>,
    limits: Limits,
    store: Option<store::Store>,
    way: impl Fn() -> Option<Binding> + Send + Sync + 'static,
) -> anyhow::Result<()> {
    let entrance = Entrance {
        way: Arc::new(way),
        ..Entrance::by_address(listener)
    };
    let serving = Serving {
        entrances: vec![entrance],
        limits,
        store,
        ..Default::default()
    };
    serve_entrances(serving, shutdown).await
}

type Way = dyn Fn() -> Option<Binding> + Send + Sync;
type Counted = dyn Fn(SocketAddr) -> Option<IpAddr> + Send + Sync;

/// One listener and its rules.
pub struct Entrance {
    pub listener: TcpListener,
    /// The way players come in here, asked for each `Hello`: it may change while the server runs.
    /// Only a client that names exactly this gets in; with `None` nobody does. What the client says
    /// is only ever compared with it. Who is in stays in when it changes.
    pub way: Arc<Way>,
    /// The address a connection counts for in the limits; `None`: it isn't counted. Asked right
    /// after it was accepted.
    pub who: Arc<Counted>,
    /// For the guests of a hosted world: they have few connections each and in all (and none of
    /// the other entrances'), take a seat ([`Control::set_seats`]) and can be removed. Plain HTTP,
    /// `/health` too, gets no answer.
    pub guests: bool,
    /// For the game this server runs in, the host ([`DevTools::HostOnly`]): `way` is a secret that only it knows. Without a key nobody
    /// comes in, the world's code is told to nobody, there are few places (none of the other
    /// entrances'), and silence is no reason to drop somebody (a computer that has slept). Plain
    /// HTTP gets no answer.
    pub own: bool,
    /// Whether web pages may connect. Any page open in a browser can reach the ports of its
    /// computer, but can't leave out the header `Origin`; the game never sends one. `false`:
    /// whoever does is refused before anything else.
    pub web: bool,
}

impl Entrance {
    /// For players who come by address, as at any server.
    pub fn by_address(listener: TcpListener) -> Self {
        Self {
            listener,
            way: Arc::new(|| Some(Binding::none())),
            who: Arc::new(|peer| limits::counted_address(peer.ip())),
            guests: false,
            own: false,
            web: true,
        }
    }

    /// For the game this server runs in, and nobody else: `secret` is made anew for each start.
    pub fn own(listener: TcpListener, secret: [u8; 32]) -> Self {
        let way = Binding {
            kind: Binding::OWN_GAME,
            bytes: secret.to_vec(),
        };
        Self {
            way: Arc::new(move || Some(way.clone())),
            own: true,
            web: false,
            ..Self::by_address(listener)
        }
    }
}

/// What [`serve_entrances`] serves.
#[derive(Default)]
pub struct Serving {
    pub entrances: Vec<Entrance>,
    pub limits: Limits,
    /// `None`: nothing is kept.
    pub store: Option<store::Store>,
    /// `None`: as many worlds as people name.
    pub only: Option<OnlyWorld>,
    pub control: Control,
    /// The levels and numbers the zones run on. `None`: those the game was built with.
    pub content: Option<Arc<Content>>,
    /// Options for tests ([`Hooks::parse`]).
    pub hooks: Hooks,
}

/// Several listeners on the same worlds; else as [`serve`]. All other `serve_*` end here.
pub async fn serve_entrances(s: Serving, shutdown: impl Future<Output = ()>) -> anyhow::Result<()> {
    let Serving {
        entrances,
        limits,
        store,
        only,
        control,
        content,
        hooks,
    } = s;
    let store = store.map(Arc::new);
    let play = (content.unwrap_or_else(Content::built_in), hooks);
    let hub = Arc::new(Hub::limited(store.clone(), &limits, only, control, play));
    if let Some(store) = &store {
        let weak = Arc::downgrade(&hub);
        store.on_written(move |w| {
            if let Some(hub) = weak.upgrade() {
                hub.written(w);
            }
        });
    }
    let (stop_tx, stop_rx) = watch::channel(false);
    let common = Room::new(limits.max_connections, limits.connections_per_address);
    let mut doors = Vec::new();
    for e in entrances {
        info!(addr = %e.listener.local_addr()?, guests = e.guests, "relay listening");
        let room = if e.guests {
            Room::new(limits::GUESTS, limits::PER_GUEST)
        } else if e.own {
            Room::new(limits::OWN, limits::OWN)
        } else {
            common.clone()
        };
        let rules = Rules {
            hub: hub.clone(),
            limits: Limits {
                silence: if e.own {
                    Duration::ZERO
                } else {
                    limits.silence
                },
                ..limits
            },
            way: e.way,
            guests: e.guests,
            own: e.own,
            web: e.web,
            stop: stop_rx.clone(),
        };
        doors.push(Door::new(rules, e.who, room).run(e.listener));
    }
    // (In this task and not in ones of their own: whoever drops the server drops all of it.)
    let doors = futures_util::future::join_all(doors);
    let mut upkeep = tokio::time::interval(UPKEEP);
    upkeep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut expiry = tokio::time::interval(EXPIRY);
    tokio::pin!(shutdown, doors);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            // (They only end when told to: here there are none.)
            _ = &mut doors => {
                shutdown.await;
                doors.set(futures_util::future::join_all(Vec::new()));
                break;
            }
            _ = upkeep.tick() => {
                hub.watch();
                hub.upkeep();
            }
            _ = expiry.tick(), if store.is_some() => {
                let hub = hub.clone();
                tokio::spawn(async move { hub.expire().await });
            }
        }
    }
    info!(players = hub.player_count(), "shutting down");
    // What has changed is on its way to the disk while the last ones hear their goodbye.
    hub.upkeep();
    stop_tx.send(true).ok();
    doors.await;
    hub.control().ended();
    hub.put_zones_down().await;
    if let Some(store) = store {
        hub.upkeep();
        // Every file is tried once more, however long the disk takes over it: what is given up
        // here would be gone. (A disk that hangs is for whoever stops the process to judge.)
        let mut writing = tokio::task::spawn_blocking(move || store.close());
        while tokio::time::timeout(SHUTDOWN_GRACE, &mut writing)
            .await
            .is_err()
        {
            warn!("still writing the worlds to the disk");
        }
    }
    info!("shut down");
    Ok(())
}

/// Connections there is room for: in all, and from one address.
#[derive(Clone)]
struct Room {
    max: usize,
    each: usize,
    slots: Arc<tokio::sync::Semaphore>,
    places: Places,
}

impl Room {
    fn new(max: usize, each: usize) -> Self {
        Self {
            max,
            each,
            slots: Arc::new(tokio::sync::Semaphore::new(max.max(1))),
            places: Places::new(each),
        }
    }
}

/// What holds for every connection of an entrance.
#[derive(Clone)]
struct Rules {
    hub: Arc<Hub>,
    limits: Limits,
    way: Arc<Way>,
    guests: bool,
    own: bool,
    web: bool,
    stop: watch::Receiver<bool>,
}

/// Where connections come in.
struct Door {
    rules: Rules,
    who: Arc<Counted>,
    room: Room,
    /// Refused: too many in all, and from one address.
    full: Rarely,
    crowded: Rarely,
}

impl Door {
    fn new(rules: Rules, who: Arc<Counted>, room: Room) -> Self {
        Self {
            rules,
            who,
            room,
            full: Rarely::default(),
            crowded: Rarely::default(),
        }
    }

    /// Lets people in until the server stops, then waits for the last to go.
    async fn run(mut self, listener: TcpListener) {
        let mut stop = self.rules.stop.clone();
        let mut tasks = JoinSet::new();
        // Accepting failed (and how often in a row): not again before then.
        let (mut failures, mut pause) = (0, tokio::time::Instant::now());
        let mut failed = Rarely::default();
        loop {
            let accepted = tokio::select! {
                _ = stop.wait_for(|s| *s) => break,
                accepted = async {
                    tokio::time::sleep_until(pause).await;
                    listener.accept().await
                } => accepted,
                // Reap finished connection tasks so the set does not grow forever.
                Some(_) = tasks.join_next(), if !tasks.is_empty() => continue,
            };
            match accepted {
                Ok((stream, peer)) => {
                    failures = 0;
                    self.enter(&mut tasks, stream, peer);
                    // (A crowd at this entrance doesn't keep the others from being looked at.)
                    tokio::task::yield_now().await;
                }
                Err(e) => {
                    // (Out of file descriptors every try fails at once: without a pause this
                    // would take a whole core and fill the log.)
                    pause = tokio::time::Instant::now() + limits::accept_pause(failures);
                    failures += 1;
                    if let Some(times) = failed.count(Instant::now()) {
                        warn!(times, "accept failed: {e}");
                    }
                }
            }
        }
        drop(listener);
        let drained = tokio::time::timeout(SHUTDOWN_GRACE, async {
            while tasks.join_next().await.is_some() {}
        })
        .await;
        if drained.is_err() {
            warn!(
                left = tasks.len(),
                "connections still open after the grace period; dropping them"
            );
            tasks.shutdown().await;
        }
    }

    /// Serves `stream` in a task of its own, or closes it if there are too many.
    fn enter(&mut self, tasks: &mut JoinSet<()>, stream: TcpStream, peer: SocketAddr) {
        let counted = (self.who)(peer);
        let Some(place) = self.room.places.take(counted) else {
            if let Some(times) = self.crowded.count(Instant::now()) {
                let max = self.room.each;
                warn!(%peer, max, times, "too many connections from one address; refusing");
            }
            return;
        };
        let Ok(slot) = self.room.slots.clone().try_acquire_owned() else {
            if let Some(times) = self.full.count(Instant::now()) {
                let max = self.room.max;
                warn!(%peer, max, times, "connection limit reached; refusing");
            }
            return;
        };
        let rules = self.rules.clone();
        tasks.spawn(async move {
            let _held = (slot, place);
            if let Err(e) = handle_connection(rules, stream, peer, counted).await {
                debug!(%peer, "connection ended with error: {e:#}");
            }
        });
    }
}

/// What a fresh TCP connection turned out to be, from a peek at its request head.
#[derive(Debug, PartialEq, Eq)]
enum Probe {
    /// A WebSocket upgrade (or something we let tungstenite judge).
    WebSocket,
    /// A plain HTTP request for the health check path.
    Health,
    /// Some other plain HTTP request (a browser, a scanner...).
    OtherHttp,
}

/// Classifies a request head (bytes up to the blank line, possibly truncated).
fn classify_request(head: &[u8]) -> Probe {
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let mut lines = text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let (Some(method), Some(path)) = (parts.next(), parts.next()) else {
        return Probe::WebSocket;
    };
    let upgrade = lines.any(|l| {
        l.split_once(':')
            .is_some_and(|(k, v)| k.trim() == "upgrade" && v.contains("websocket"))
    });
    if upgrade || !matches!(method, "get" | "head") {
        return Probe::WebSocket;
    }
    let path = path.split('?').next().unwrap_or_default();
    if path == "/health" || path == "/healthz" {
        Probe::Health
    } else {
        Probe::OtherHttp
    }
}

/// Whether a web page may have sent this request head, or it isn't all there to tell.
fn maybe_from_web(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let Some((head, _)) = text.split_once("\r\n\r\n") else {
        return true;
    };
    head.lines()
        .any(|l| l.split_once(':').is_some_and(|(k, _)| k.trim() == "origin"))
}

/// Peeks (without consuming) at the start of the stream until the HTTP request head is
/// complete, the buffer is full or the peer stops sending.
async fn peek_head(stream: &TcpStream) -> std::io::Result<Vec<u8>> {
    let mut buf = vec![0u8; 2048];
    let mut last = 0;
    loop {
        let n = stream.peek(&mut buf).await?;
        let complete = buf[..n].windows(4).any(|w| w == b"\r\n\r\n");
        if n == 0 || complete || n == buf.len() {
            buf.truncate(n);
            return Ok(buf);
        }
        if n == last {
            // `peek` returns at once while data is buffered; wait a little for the rest.
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        last = n;
    }
}

async fn answer_http<T>(
    mut stream: TcpStream,
    status: &str,
    body: &str,
) -> anyhow::Result<Option<T>> {
    // Read (and discard) the request so closing does not reset the connection under the reply.
    let mut scratch = [0u8; 2048];
    let _ = tokio::time::timeout(Duration::from_millis(50), stream.read(&mut scratch)).await;
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(reply.as_bytes()).await?;
    stream.shutdown().await.ok();
    Ok(None)
}

fn encode_server(msg: &ServerMsg) -> Option<Vec<u8>> {
    match encode(msg) {
        Ok(b) => Some(b),
        Err(e) => {
            warn!("failed to encode server message: {e}");
            None
        }
    }
}

/// One password is hashed at a time.
static HASHING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// `ClientMsg::LockWorld`.
async fn lock_world(hub: &Hub, world: &str, id: PlayerId, password: String) -> anyhow::Result<()> {
    let stored = if hub.may_lock(world, id)
        && (1..=store::password::MAX_LEN).contains(&password.len())
    {
        let _one_at_a_time = HASHING.acquire().await;
        let hashed = tokio::task::spawn_blocking(move || store::password::Stored::new(&password));
        Some(hashed.await?)
    } else {
        None
    };
    hub.lock_world(world, id, stored);
    Ok(())
}

/// How long somebody who was refused may take to hang up.
const HANG_UP: Duration = Duration::from_secs(1);

/// Says why, and closes. (`seal`: once the handshake is through, this has a tag too.)
async fn reject<T>(
    sink: &mut (impl futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin),
    source: &mut SplitStream<Socket>,
    seal: Option<&mut Seal>,
    why: RejectReason,
) -> anyhow::Result<Option<T>> {
    if let Some(b) = encode_server(&ServerMsg::Rejected(why)) {
        let b = match seal {
            Some(s) => s.seal(&b),
            None => b,
        };
        sink.send(Message::Binary(b.into())).await?;
    }
    sink.close().await.ok();
    // Closed with something unread, a connection is reset, and that may throw away what we just
    // said: a client sends more right behind its `Hello`.
    let rest = async { while let Some(Ok(_)) = source.next().await {} };
    tokio::time::timeout(HANG_UP, rest).await.ok();
    Ok(None)
}

type Socket = tokio_tungstenite::WebSocketStream<TcpStream>;

/// Somebody the hub has let in.
struct Joined {
    id: PlayerId,
    world: String,
    outbox: Arc<Outbox>,
    sink: SplitSink<Socket, Message>,
    source: SplitStream<Socket>,
    /// Tags what goes out and checks what comes in (`None`: joined without a key).
    seal: Option<Seal>,
    open: Option<Open>,
}

/// Everything from the first byte to the hub's yes (`None`: answered and done). Dropped where it
/// waits when it takes too long or the server stops, so nothing may wait after `Hub::join`.
async fn greet(
    rules: &Rules,
    stream: TcpStream,
    peer: SocketAddr,
    from: Option<IpAddr>,
) -> anyhow::Result<Option<Joined>> {
    let (hub, way) = (&rules.hub, &rules.way);
    stream.set_nodelay(true)?;
    let head = tokio::time::timeout(HELLO_TIMEOUT, peek_head(&stream)).await??;
    match classify_request(&head) {
        Probe::WebSocket => {}
        _ if rules.guests || rules.own => return Ok(None),
        _ if !rules.web && maybe_from_web(&head) => return Ok(None),
        Probe::Health => {
            let body = format!("ok\nplayers {}\n", hub.player_count());
            return answer_http(stream, "200 OK", &body).await;
        }
        Probe::OtherHttp => {
            let body = "This is a coop-action-rpg relay server. Enter this address in the game \
                        (ws://host:port, or wss://host behind a TLS proxy) to play.\n";
            return answer_http(stream, "426 Upgrade Required", body).await;
        }
    }
    let config = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES))
        // The 128 KiB default is allocated per connection up front; frames are small.
        .read_buffer_size(16 * 1024)
        .write_buffer_size(16 * 1024);
    let web = rules.web;
    // (Here all of the request has been read, however long it is.)
    let judge = move |req: &Request, answer: Response| {
        if web || !req.headers().contains_key("origin") {
            return Ok(answer);
        }
        info!(%peer, "refused: a web page");
        let mut no = ErrorResponse::new(None);
        *no.status_mut() = StatusCode::FORBIDDEN;
        Err(no)
    };
    let ws = tokio::time::timeout(
        HELLO_TIMEOUT,
        tokio_tungstenite::accept_hdr_async_with_config(stream, judge, Some(config)),
    )
    .await??;
    let (mut sink, mut source) = ws.split();

    // --- Handshake -------------------------------------------------------------------------
    // (Their own game knows which world it is.)
    let mut asked = rules.own;
    let hello = tokio::time::timeout(HELLO_TIMEOUT, async {
        while let Some(frame) = source.next().await {
            match frame? {
                // The version first: another version's `Hello` may not decode as a whole, and its
                // player should read that, not "connection lost".
                Message::Binary(bytes) => match hello_version(&bytes) {
                    Some(v) if v != announced_version() => return Ok(Some(Err(v))),
                    _ => match decode::<ClientMsg>(&bytes)? {
                        // (Once, and not where nobody comes in at the moment.)
                        ClientMsg::WhichWorld { .. } if !asked && way().is_some() => {
                            asked = true;
                            if let Some(b) = encode_server(&hub.the_world()) {
                                sink.send(Message::Binary(b.into())).await?;
                            }
                        }
                        m => return Ok(Some(Ok((m, bytes)))),
                    },
                },
                Message::Close(_) => return Ok(None),
                _ => continue,
            }
        }
        Ok::<_, anyhow::Error>(None)
    })
    .await??;

    let (hello, hello_frame) = match hello {
        Some(Ok(m)) => m,
        Some(Err(version)) => {
            info!(%peer, version, "rejected: protocol version mismatch");
            let server = announced_version();
            return reject(
                &mut sink,
                &mut source,
                None,
                RejectReason::VersionMismatch { server },
            )
            .await;
        }
        None => return Ok(None),
    };
    if matches!(hello, ClientMsg::WhichWorld { .. }) && (rules.own || way().is_none()) {
        return reject(&mut sink, &mut source, None, RejectReason::WrongWay).await;
    }
    let ClientMsg::Hello {
        name,
        world,
        mut appearance,
        who,
        ..
    } = hello
    else {
        return reject(&mut sink, &mut source, None, RejectReason::NotJoined).await;
    };
    if !way().is_some_and(|w| w.accepts(&who.binding)) {
        info!(%peer, theirs = ?who.binding, "rejected: not the way into this server");
        return reject(&mut sink, &mut source, None, RejectReason::WrongWay).await;
    }
    if rules.own && who.key.is_none() {
        info!(%peer, "rejected: no key");
        return reject(&mut sink, &mut source, None, RejectReason::NotJoined).await;
    }
    let world = normalize_world_code(&world);
    if hub.is_elsewhere(&world) {
        // (Before anything is asked, made or looked up: whether it exists, or once did, can't be
        // told from the answer.)
        info!(%peer, "rejected: not the world that is here");
        return reject(&mut sink, &mut source, None, RejectReason::NotJoined).await;
    }
    // (From here on `coop_protocol::secure` says what happens and why.)
    let mut channel = None;
    if let Some(key) = &who.key {
        // Is it theirs? (A key alone could be another's, heard at another server.)
        if who.session == [0; 32] {
            info!(%peer, "rejected: a key without one for the connection");
            return reject(&mut sink, &mut source, None, RejectReason::NotJoined).await;
        }
        let asking = secure::Asking::new()?;
        sink.send(Message::Binary(asking.prove().to_vec().into()))
            .await?;
        let answer = tokio::time::timeout(HELLO_TIMEOUT, async {
            while let Some(frame) = source.next().await {
                if let Message::Binary(b) = frame? {
                    return Ok(decode::<ClientMsg>(&b).ok());
                }
            }
            Ok::<_, anyhow::Error>(None)
        })
        .await??;
        let Some(mut ch) = asking.agree(&hello_frame, &who.session) else {
            info!(%peer, "rejected: no usable key for the connection");
            return reject(&mut sink, &mut source, None, RejectReason::NotJoined).await;
        };
        if !matches!(answer, Some(ClientMsg::Proof(p)) if key.proves(&ch.transcript, &p)) {
            info!(%peer, "rejected: no proof of the key");
            return reject(
                &mut sink,
                &mut source,
                Some(&mut ch.seal),
                RejectReason::NotJoined,
            )
            .await;
        }
        channel = Some(ch);
    }
    drop(hello_frame);
    let transcript = channel.as_ref().map(|c| c.transcript);
    let (mut seal, open) = channel.map(|c| (c.seal, c.open)).unzip();
    appearance.sanitize();
    let outbox = Arc::new(Outbox::default());
    let name = normalize_player_name(&name);
    let password = Some(who.password.0).filter(|p| !p.is_empty());
    let key_hash = who.key.map(|k| k.hash());
    if rules.guests
        && let Some(why) = hub.control().refusal(key_hash.as_ref())
    {
        info!(%peer, ?why, "rejected");
        return reject(&mut sink, &mut source, seal.as_mut(), why).await;
    }
    let Some(wait) = hub.join_wait(from) else {
        anyhow::bail!("too many joins from this address");
    };
    tokio::time::sleep(wait).await;
    if !hub.may_make(&world, from) {
        info!(%peer, %world, "rejected: too many new worlds");
        return reject(
            &mut sink,
            &mut source,
            seal.as_mut(),
            RejectReason::NewWorlds,
        )
        .await;
    }
    let mut tries = 0;
    let id = loop {
        let wanted = hub.open(&world).await;
        // (Hashing a password takes a while on purpose; one at a time, so that a stranger who
        // tries many can't keep the machine from relaying.)
        let (checked, new_password) = if wanted.is_none() && password.is_none() {
            (Ok(None), None)
        } else {
            let _one_at_a_time = HASHING.acquire().await;
            let password = password.clone().filter(|_| hub.keeps());
            tokio::task::spawn_blocking(move || match (wanted, password) {
                (Some(w), Some(p)) if w.matches(&p) => (Ok(Some(w)), None),
                (Some(_), p) => (Err(p.is_some()), None),
                (None, Some(p)) if p.len() <= store::password::MAX_LEN => {
                    (Ok(None), Some(store::password::Stored::new(&p)))
                }
                (None, _) => (Ok(None), None),
            })
            .await?
        };
        let checked = match checked {
            Ok(c) => c,
            Err(given) => {
                info!(%peer, %world, given, "rejected: password");
                return reject(
                    &mut sink,
                    &mut source,
                    seal.as_mut(),
                    RejectReason::Password { given },
                )
                .await;
            }
        };
        let newcomer = hub::Newcomer {
            name: name.clone(),
            appearance: appearance.clone(),
            key_hash,
            character: who.character,
            transcript,
            door: match (rules.guests, rules.own) {
                (true, _) => hub::DoorKind::Guest(peer),
                (_, true) => hub::DoorKind::Own,
                _ => hub::DoorKind::Open,
            },
            dusk: who.dusk,
        };
        match hub.join(
            &world,
            newcomer,
            outbox.clone(),
            checked.as_ref(),
            new_password,
        ) {
            Ok(id) => break id,
            // The last place went to somebody else meanwhile, or the host was quick.
            Err(hub::JoinError::Guest(why)) => {
                info!(%peer, ?why, "rejected");
                return reject(&mut sink, &mut source, seal.as_mut(), why).await;
            }
            Err(hub::JoinError::Darker(step)) => {
                info!(%peer, %world, step, "rejected: darker than they know");
                let why = RejectReason::Darker { step };
                return reject(&mut sink, &mut source, seal.as_mut(), why).await;
            }
            // Put away, or given a password, since it was opened: once more.
            Err(e) if tries < 10 => {
                debug!(%world, "join again: {e:?}");
                tries += 1;
            }
            Err(e) => anyhow::bail!("can't join {world}: {e:?}"),
        }
    };
    info!(%peer, player = id.0, %name, %world, "joined");
    Ok(Some(Joined {
        id,
        world,
        outbox,
        sink,
        source,
        seal,
        open,
    }))
}

async fn handle_connection(
    rules: Rules,
    stream: TcpStream,
    peer: SocketAddr,
    from: Option<IpAddr>,
) -> anyhow::Result<()> {
    let greeting = greet(&rules, stream, peer, from);
    let (hub, limits, mut stop) = (rules.hub.clone(), rules.limits, rules.stop.clone());
    let joined = tokio::select! {
        joined = tokio::time::timeout(HANDSHAKE_TIMEOUT, greeting) => joined??,
        _ = stop.wait_for(|s| *s) => return Ok(()),
    };
    let Some(joined) = joined else {
        return Ok(());
    };
    let Joined {
        id,
        world,
        outbox,
        mut sink,
        mut source,
        mut seal,
        mut open,
    } = joined;

    // --- Writer task -----------------------------------------------------------------------
    let writer_outbox = outbox.clone();
    let silence = limits.silence;
    let mut writer = tokio::spawn(async move {
        let mut batch = Vec::new();
        // A live client's network thread answers a ping whatever its game is doing.
        const DAY: Duration = Duration::from_secs(86_400);
        let every = if silence.is_zero() { DAY } else { silence / 3 };
        let mut ping = tokio::time::interval(every.max(Duration::from_millis(1)));
        ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ping.tick().await;
        loop {
            let open = tokio::select! {
                open = writer_outbox.drain_into(&mut batch) => open,
                _ = ping.tick() => {
                    if sink.send(Message::Ping(Bytes::new())).await.is_err() {
                        return;
                    }
                    continue;
                }
            };
            for bytes in batch.drain(..) {
                // (Here and not earlier: one frame goes to many, each with keys of their own.)
                let bytes = match &mut seal {
                    Some(s) => s.seal(&bytes).into(),
                    None => bytes,
                };
                if sink.feed(Message::Binary(bytes)).await.is_err() {
                    return;
                }
            }
            if sink.flush().await.is_err() || !open {
                break;
            }
        }
        sink.close().await.ok();
    });

    // --- Reader loop -----------------------------------------------------------------------
    let result: anyhow::Result<()> = async {
        let mut bad = 0u32;
        let mut pace = Pace::new(&limits, Instant::now());
        // Players in the world at the last message.
        let mut players = 1;
        let mut wait = Duration::ZERO;
        loop {
            if !wait.is_zero() {
                // Over its rate: what it sends stays in the line meanwhile.
                tokio::select! {
                    () = tokio::time::sleep(wait) => {}
                    _ = stop.wait_for(|s| *s) => {}
                    () = outbox.closed() => {}
                }
            }
            let frame = tokio::select! {
                frame = source.next() => frame,
                _ = stop.wait_for(|s| *s) => break,
                // Too far behind on reliable traffic, a flooder, or a ghost: the hub kicked us.
                () = outbox.closed() => break,
                // Not even an answer to our pings: the other end is gone (a cut line says
                // nothing), and must not stand in the way of others.
                () = tokio::time::sleep(silence), if !silence.is_zero() => {
                    info!(player = id.0, "nothing heard for {silence:?}; dropped");
                    break;
                }
            };
            let Some(frame) = frame else { break };
            let bytes = match frame? {
                Message::Binary(b) => b,
                Message::Close(_) => break,
                other => {
                    wait = pace.take(Load::Event, other.len(), players, Instant::now());
                    continue;
                }
            };
            let bytes = match &mut open {
                Some(o) => {
                    let Some(b) = o.open(&bytes) else {
                        warn!(
                            player = id.0,
                            "a frame that isn't the player's; disconnecting"
                        );
                        break;
                    };
                    b
                }
                None => &bytes[..],
            };
            let msg = match decode::<ClientMsg>(bytes) {
                Ok(m) => m,
                Err(e) => {
                    wait = pace.take(Load::Event, bytes.len(), players, Instant::now());
                    bad += 1;
                    debug!(player = id.0, bad, "dropping undecodable message: {e}");
                    if bad > MAX_BAD_MESSAGES {
                        warn!(
                            player = id.0,
                            "too many undecodable messages; disconnecting"
                        );
                        break;
                    }
                    continue;
                }
            };
            let load = match &msg {
                ClientMsg::State(_) | ClientMsg::EntityStates(_) => Load::State,
                ClientMsg::SetZone { .. } => Load::Zone,
                _ => Load::Event,
            };
            match msg {
                ClientMsg::Leave => break,
                ClientMsg::Hello { .. } | ClientMsg::WhichWorld { .. } => {}
                ClientMsg::Event(e) if bytes.len() > limits::max_event_bytes(&e) => {
                    debug!(
                        player = id.0,
                        bytes = bytes.len(),
                        "event too large; not passed on"
                    );
                }
                ClientMsg::LockWorld { password } => {
                    lock_world(&hub, &world, id, password.0).await?;
                }
                other => players = hub.handle(&world, id, other),
            }
            wait = pace.take(load, bytes.len(), players, Instant::now());
        }
        Ok(())
    }
    .await;

    hub.leave(&world, id);
    outbox.close();
    // (Whoever is gone takes nothing more, and would hold the connection for good.)
    tokio::select! {
        _ = &mut writer => {}
        () = tokio::time::sleep(LAST_WORDS) => writer.abort(),
        () = async {
            stop.wait_for(|s| *s).await.ok();
            tokio::time::sleep(LAST_WORDS_TO_GUESTS).await;
        }, if rules.guests => writer.abort(),
    }
    info!(player = id.0, %world, "left");
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::{Appearance, Identity};
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    /// A server whose visitors come from wherever the test says.
    struct Far {
        door: Door,
        tasks: JoinSet<()>,
        listener: TcpListener,
        _stop: watch::Sender<bool>,
    }

    impl Far {
        async fn new(limits: Limits) -> Self {
            let (stop, stopped) = watch::channel(false);
            let hub = Hub::limited(
                None,
                &limits,
                None,
                Control::default(),
                (Content::built_in(), Hooks::default()),
            );
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let Entrance {
                listener,
                way,
                who,
                guests,
                own,
                web,
            } = Entrance::by_address(listener);
            let rules = Rules {
                hub: Arc::new(hub),
                limits,
                way,
                guests,
                own,
                web,
                stop: stopped,
            };
            let room = Room::new(limits.max_connections, limits.connections_per_address);
            Self {
                door: Door::new(rules, who, room),
                tasks: JoinSet::new(),
                listener,
                _stop: stop,
            }
        }

        async fn connect(&mut self, from: &str) -> TcpStream {
            let c = TcpStream::connect(self.listener.local_addr().unwrap());
            let (c, s) = tokio::join!(c, self.listener.accept());
            let peer = SocketAddr::new(from.parse().unwrap(), 5000);
            self.door.enter(&mut self.tasks, s.unwrap().0, peer);
            c.unwrap()
        }

        /// Joins `world` with a request that says a proxy passed it on.
        async fn join(
            &mut self,
            from: &str,
            world: &str,
        ) -> Option<(ServerMsg, impl Sized + use<>)> {
            let c = self.connect(from).await;
            let mut req = "ws://x/".into_client_request().unwrap();
            for (k, v) in [("x-forwarded-for", "10.0.0.1"), ("via", "1.1 x")] {
                req.headers_mut().insert(k, v.parse().unwrap());
            }
            // (Every other one longer than what is looked at.)
            if world.ends_with(['1', '3', '5', '7']) {
                let long = "x".repeat(3000).parse().unwrap();
                req.headers_mut().insert("x-long", long);
            }
            let (mut ws, _) = tokio_tungstenite::client_async(req, c).await.ok()?;
            let hello = ClientMsg::Hello {
                version: PROTOCOL_VERSION,
                name: "P".into(),
                world: world.into(),
                appearance: Appearance::default(),
                who: Identity::default(),
            };
            let hello = Message::Binary(encode(&hello).unwrap().into());
            ws.send(hello).await.ok()?;
            match ws.next().await? {
                Ok(Message::Binary(b)) => Some((decode(&b).unwrap(), ws)),
                _ => None,
            }
        }
    }

    /// A header doesn't take a visitor from the internet out of the count; a proxy on this
    /// machine or beside it isn't in it.
    #[tokio::test]
    async fn a_header_opens_no_more_worlds() {
        let limits = Limits {
            new_worlds_per_address: 3,
            ..Default::default()
        };
        for (from, made) in [
            ("203.0.113.5", 3),
            ("::ffff:203.0.113.9", 3),
            ("2001:db8::1", 3),
            ("127.0.0.1", 8),
            ("172.17.0.1", 8),
            ("100.64.3.4", 8),
        ] {
            let mut s = Far::new(limits).await;
            let mut got = Vec::new();
            for n in 0..8 {
                got.push(s.join(from, &format!("w{n}")).await.unwrap());
            }
            let is_in = |m: &ServerMsg| matches!(m, ServerMsg::Welcome(_));
            assert_eq!(got.iter().filter(|g| is_in(&g.0)).count(), made, "{from}");
            let refused = ServerMsg::Rejected(RejectReason::NewWorlds);
            assert!(got.iter().all(|g| is_in(&g.0) || g.0 == refused));
        }
    }

    /// One visitor who opens all connections it can, silent ones or players that only answer
    /// pings, leaves room for others.
    #[tokio::test]
    async fn one_address_cannot_hold_every_slot() {
        let limits = Limits {
            max_connections: 12,
            connections_per_address: 8,
            ..Default::default()
        };
        let mut s = Far::new(limits).await;
        let mut held = Vec::new();
        for _ in 0..3 {
            held.push(s.join("203.0.113.5", "w").await.expect("lets some in"));
        }
        let mut silent = Vec::new();
        for _ in 0..20 {
            silent.push(s.connect("203.0.113.5").await);
        }
        assert!(s.join("203.0.113.5", "w").await.is_none());
        let friend = s.join("203.0.113.6", "w").await;
        assert!(matches!(friend, Some((ServerMsg::Welcome(_), _))));
        // Whoever goes makes room.
        drop(silent);
        for _ in 0..100 {
            if s.tasks.len() <= 4 {
                break;
            }
            tokio::time::timeout(Duration::from_secs(5), s.tasks.join_next())
                .await
                .unwrap();
        }
        assert!(s.join("203.0.113.5", "w").await.is_some());
    }

    /// Somebody who joins and leaves without end is let in ever more slowly, then not at all;
    /// others at once.
    #[tokio::test]
    async fn coming_and_going_all_the_time_is_slowed_down() {
        let limits = Limits {
            // (Ten at once, one more every six seconds.)
            joins_per_address: 10,
            ..Default::default()
        };
        let mut s = Far::new(limits).await;
        let t = Instant::now();
        for _ in 0..10 {
            assert!(s.join("203.0.113.5", "w").await.is_some());
        }
        assert!(s.join("203.0.113.5", "w").await.is_none());
        assert!(s.join("203.0.113.6", "w").await.is_some());
        assert!(s.join("10.0.0.6", "w").await.is_some());
        assert!(t.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn classifies_request_heads() {
        let ws = b"GET / HTTP/1.1\r\nHost: a\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n";
        assert_eq!(classify_request(ws), Probe::WebSocket);
        let ws_health = b"GET /health HTTP/1.1\r\nUPGRADE: WebSocket\r\n\r\n";
        assert_eq!(classify_request(ws_health), Probe::WebSocket);
        assert_eq!(
            classify_request(b"GET /health HTTP/1.1\r\nHost: a\r\n\r\n"),
            Probe::Health
        );
        assert_eq!(
            classify_request(b"HEAD /healthz?x=1 HTTP/1.1\r\n\r\n"),
            Probe::Health
        );
        assert_eq!(
            classify_request(b"GET /index.html HTTP/1.1\r\n\r\n"),
            Probe::OtherHttp
        );
        // Garbage or non-GET requests are left to the WebSocket handshake to reject.
        assert_eq!(classify_request(b""), Probe::WebSocket);
        assert_eq!(classify_request(b"\x16\x03\x01"), Probe::WebSocket);
        assert_eq!(
            classify_request(b"POST / HTTP/1.1\r\n\r\n"),
            Probe::WebSocket
        );
    }
}
