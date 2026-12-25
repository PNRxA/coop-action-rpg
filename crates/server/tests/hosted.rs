//! A world hosted from inside the game: the host's own entrance and one for guests on the same
//! server, real sockets, real files.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_protocol::secure::{Channel, Joining};
use coop_protocol::*;
use coop_server::store::{Config, InUse, Store};
use coop_server::{Control, DevTools, Entrance, Limits, OnlyWorld, Serving, serve_entrances};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const CODE: &str = "h-0123456789abcdefghij";
const HOST: u8 = 1;

fn tunnel(n: u8) -> Binding {
    Binding {
        kind: Binding::TUNNEL_HOST_KEY,
        bytes: vec![n; 32],
    }
}

/// What the host's own game says at its entrance.
const SECRET: [u8; 32] = [77; 32];

fn own_game() -> Binding {
    Binding {
        kind: Binding::OWN_GAME,
        bytes: SECRET.to_vec(),
    }
}

fn key(n: u8) -> PlayerKey {
    PlayerKey([n; 32]).for_world(CODE)
}

type Who = dyn Fn(SocketAddr) -> Option<IpAddr> + Send + Sync;

struct Hosted {
    dir: PathBuf,
    own: SocketAddr,
    door: SocketAddr,
    way: Arc<Mutex<Option<Binding>>>,
    control: Control,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl Hosted {
    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("coop-hosted-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        d
    }

    async fn new(tag: &str) -> Self {
        Self::counting(Self::dir(tag), Arc::new(|_| None)).await
    }

    async fn counting(dir: PathBuf, who: Arc<Who>) -> Self {
        // (Tests say much at once.)
        let limits = Limits {
            event_bytes_per_sec: 0,
            ..Default::default()
        };
        Self::limited(dir, who, limits).await
    }

    async fn limited(dir: PathBuf, who: Arc<Who>, limits: Limits) -> Self {
        let own = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (own_at, door_at) = (own.local_addr().unwrap(), door.local_addr().unwrap());
        let way = Arc::new(Mutex::new(Some(tunnel(1))));
        let now = way.clone();
        let guests = Entrance {
            listener: door,
            way: Arc::new(move || now.lock().unwrap().clone()),
            who,
            guests: true,
            own: false,
            web: false,
        };
        let control = Control::default();
        let serving = Serving {
            entrances: vec![guests, Entrance::own(own, SECRET)],
            limits,
            store: Some(Store::open(Config::new(&dir)).unwrap()),
            only: Some(OnlyWorld {
                code: CODE.into(),
                owner: key(HOST).public().hash(),
                host: "Ada".into(),
            }),
            control: control.clone(),
            ..Default::default()
        };
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(serve_entrances(serving, async {
            stopped.await.ok();
        }));
        Self {
            dir,
            own: own_at,
            door: door_at,
            way,
            control,
            stop,
            task,
        }
    }

    /// Stops it; the folder stays.
    async fn stop(self) -> PathBuf {
        self.stop.send(()).unwrap();
        self.task.await.unwrap().unwrap();
        self.dir
    }

    async fn end(self) {
        std::fs::remove_dir_all(self.stop().await).ok();
    }

    async fn host(&self) -> Client {
        let hello = Hello::of(HOST).by(own_game());
        Client::join(self.own, hello).await.unwrap()
    }

    async fn guest(&self, n: u8) -> Result<Client, RejectReason> {
        Client::join(self.door, Hello::of(n)).await
    }

    fn worlds(&self) -> Vec<String> {
        let list = std::fs::read_dir(self.dir.join("worlds")).unwrap();
        list.map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

/// How somebody joins: by the tunnel, unless said otherwise.
#[derive(Clone)]
struct Hello {
    key: Option<PlayerKey>,
    world: String,
    password: &'static str,
    binding: Binding,
    character: u64,
}

impl Hello {
    fn of(n: u8) -> Self {
        Self {
            key: Some(key(n)),
            world: CODE.into(),
            password: "",
            binding: tunnel(1),
            character: 1,
        }
    }

    fn nobody() -> Self {
        Self {
            key: None,
            ..Self::of(0)
        }
    }

    fn by(self, binding: Binding) -> Self {
        Self { binding, ..self }
    }

    fn to(self, world: &str) -> Self {
        Self {
            world: world.into(),
            ..self
        }
    }

    fn msg(&self) -> ClientMsg {
        ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: "P".into(),
            world: self.world.clone(),
            appearance: Appearance::default(),
            who: Identity {
                key: self.key.as_ref().map(PlayerKey::public),
                character: self.character,
                password: WorldPassword(self.password.into()),
                binding: self.binding.clone(),
                ..Default::default()
            },
        }
    }
}

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn connect(at: SocketAddr) -> Option<Ws> {
    Some(connect_async(format!("ws://{at}")).await.ok()?.0)
}

async fn send(ws: &mut Ws, m: &ClientMsg) {
    let b = encode(m).unwrap();
    ws.send(Message::Binary(b.into())).await.unwrap();
}

/// The next frame of the game; `None`: the connection has ended.
async fn frame(ws: &mut Ws) -> Option<Vec<u8>> {
    loop {
        let f = tokio::time::timeout(Duration::from_secs(5), ws.next()).await;
        match f.expect("timed out")? {
            Ok(Message::Binary(b)) => return Some(b.to_vec()),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

struct Client {
    ws: Ws,
    channel: Option<Channel>,
    waiting: std::collections::VecDeque<ServerMsg>,
    id: PlayerId,
    /// As the welcome said.
    dev: bool,
}

impl Client {
    async fn join(at: SocketAddr, h: Hello) -> Result<Self, RejectReason> {
        let ws = connect(at).await.expect("no connection");
        Self::join_on(ws, h).await
    }

    async fn join_on(mut ws: Ws, h: Hello) -> Result<Self, RejectReason> {
        let mut channel = None;
        if let Some(key) = h.key {
            let joining = Joining::new(h.msg(), key).unwrap();
            let hello = joining.hello().to_vec();
            ws.send(Message::Binary(hello.into())).await.unwrap();
            let first = frame(&mut ws).await.expect("ended");
            if let Ok(ServerMsg::Rejected(r)) = decode(&first) {
                return Err(r);
            }
            let (proof, ch) = joining.answer(&first).unwrap();
            ws.send(Message::Binary(proof.into())).await.unwrap();
            channel = Some(ch);
        } else {
            send(&mut ws, &h.msg()).await;
        }
        let mut c = Self {
            ws,
            channel,
            waiting: Default::default(),
            id: PlayerId(0),
            dev: false,
        };
        match c.recv().await.expect("ended") {
            ServerMsg::Welcome(w) => (c.id, c.dev) = (w.your_id, w.dev),
            ServerMsg::Rejected(r) => return Err(r),
            other => panic!("{other:?}"),
        }
        Ok(c)
    }

    async fn send(&mut self, m: ClientMsg) {
        let mut b = encode(&m).unwrap();
        if let Some(c) = &mut self.channel {
            b = c.seal.seal(&b);
        }
        self.ws.send(Message::Binary(b.into())).await.unwrap();
    }

    /// `None`: the connection has ended.
    async fn recv(&mut self) -> Option<ServerMsg> {
        loop {
            if let Some(m) = self.waiting.pop_front() {
                return Some(m);
            }
            let f = frame(&mut self.ws).await?;
            let b = match &mut self.channel {
                Some(c) => c.open.open(&f).expect("a frame with a wrong tag"),
                None => &f[..],
            };
            match decode(b).unwrap() {
                ServerMsg::Bundle { frames } => {
                    let all = frames.iter().map(|f| decode::<ServerMsg>(f).unwrap());
                    self.waiting.extend(all);
                }
                m => return Some(m),
            }
        }
    }

    /// What comes until the server has worked through everything sent so far.
    async fn settled(&mut self) -> (Vec<ServerMsg>, WorldPage) {
        self.send(ClientMsg::AskWorld).await;
        let mut heard = Vec::new();
        loop {
            match self.recv().await.expect("ended") {
                ServerMsg::WorldPage(p) => return (heard, p),
                m => heard.push(m),
            }
        }
    }

    /// The last thing heard before the connection ended.
    async fn last_words(&mut self) -> Option<ServerMsg> {
        let mut last = None;
        while let Some(m) = self.recv().await {
            last = Some(m);
        }
        last
    }
}

async fn until(what: &str, mut is: impl FnMut() -> bool) {
    for _ in 0..200 {
        if is() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("never: {what}");
}

async fn http(at: SocketAddr, path: &str) -> String {
    let mut c = TcpStream::connect(at).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n");
    c.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    // (Closed with what we sent unread is a reset.)
    c.read_to_string(&mut out).await.ok();
    out
}

#[tokio::test]
async fn two_entrances_lead_into_one_world() {
    let s = Hosted::new("two").await;
    let mut host = s.host().await;
    let mut guest = s.guest(2).await.unwrap();
    let (heard, page) = host.settled().await;
    assert_eq!(page.players.iter().filter(|p| p.online).count(), 2);
    let party = heard.iter().rev().find_map(|m| match m {
        ServerMsg::Party { members } => Some(members.len()),
        _ => None,
    });
    assert_eq!(party, Some(2));
    let text = "hello".to_owned();
    let line = GameEvent::Chat { text };
    host.send(ClientMsg::Event(line.clone())).await;
    host.settled().await;
    let (heard, _) = guest.settled().await;
    let from = host.id;
    assert!(heard.contains(&ServerMsg::Event { from, event: line }));

    // The host is no guest, and only guests are in the host's hand.
    let there = s.control.guests();
    assert_eq!(there.len(), 1);
    assert_eq!(there[0].id, guest.id);
    assert_eq!(there[0].who, PublicId::of_hash(&key(2).public().hash()));
    assert_eq!(there[0].name, "P");
    let MaybeTlsStream::Plain(tcp) = guest.ws.get_ref() else {
        panic!();
    };
    assert_eq!(there[0].from, tcp.local_addr().unwrap());
    assert!(!s.control.remove(host.id));

    // Each takes only those who came its way, and neither says anything to a browser.
    let wrong = Some(RejectReason::WrongWay);
    for h in [Hello::of(3), Hello::nobody()] {
        assert_eq!(Client::join(s.own, h.clone()).await.err(), wrong);
        let h = h.by(Binding::none());
        assert_eq!(Client::join(s.door, h).await.err(), wrong);
    }
    assert_eq!(http(s.own, "/health").await, "");
    for path in ["/health", "/healthz", "/"] {
        assert_eq!(http(s.door, path).await, "");
    }
    s.end().await;
}

#[tokio::test]
async fn the_way_in_is_asked_for_each_time() {
    let s = Hosted::new("way").await;
    let mut inside = s.guest(2).await.unwrap();
    // Connected before it changed, said hello after.
    let early = connect(s.door).await.unwrap();
    *s.way.lock().unwrap() = Some(tunnel(9));
    let wrong = Some(RejectReason::WrongWay);
    assert_eq!(Client::join_on(early, Hello::of(3)).await.err(), wrong);
    assert_eq!(s.guest(3).await.err(), wrong);
    let new = Hello::of(3).by(tunnel(9));
    Client::join(s.door, new.clone()).await.unwrap();
    *s.way.lock().unwrap() = None;
    assert_eq!(Client::join(s.door, new.clone()).await.err(), wrong);
    let by_address = new.by(Binding::none());
    assert_eq!(Client::join(s.door, by_address).await.err(), wrong);
    // Who is in stays in, and the host's own way is another.
    inside.settled().await;
    s.host().await.settled().await;
    s.end().await;
}

/// Whatever other code somebody names, at whichever entrance, whoever is here: they hear the same,
/// and the folder stays as it is. Also of a world that is in it.
#[tokio::test]
async fn there_is_only_one_world() {
    let dir = Hosted::dir("only");
    let old = Store::open(Config::new(&dir)).unwrap();
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = l.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let stopped = async {
        stopped.await.ok();
    };
    let task = tokio::spawn(coop_server::serve_stored(
        l,
        stopped,
        Default::default(),
        Some(old),
    ));
    let locked = Hello {
        password: "secret",
        ..Hello::of(5).to("old").by(Binding::none())
    };
    Client::join(at, locked).await.unwrap().settled().await;
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();

    let s = Hosted::counting(dir, Arc::new(|_| None)).await;
    let refused = async |s: &Hosted| {
        for world in ["old", "public", "", "h-", "nowhere"] {
            for (at, way) in [(s.door, tunnel(1)), (s.own, own_game())] {
                for h in [Hello::of(HOST), Hello::of(5), Hello::nobody()] {
                    let password = if world == "old" { "secret" } else { "" };
                    let h = Hello { password, ..h };
                    let mut ws = connect(at).await.unwrap();
                    send(&mut ws, &h.to(world).by(way.clone()).msg()).await;
                    let said: ServerMsg = decode(&frame(&mut ws).await.unwrap()).unwrap();
                    let no = ServerMsg::Rejected(RejectReason::NotJoined);
                    assert_eq!(said, no, "{world}");
                    assert_eq!(frame(&mut ws).await, None);
                }
            }
        }
    };
    refused(&s).await;
    assert_eq!(s.worlds(), ["w-old"]);
    let mut host = s.host().await;
    host.settled().await;
    refused(&s).await;
    let folder = format!("w-{CODE}");
    until("the world's folder", || s.worlds().len() == 2).await;
    assert!(s.worlds().contains(&folder));
    // As it may be typed.
    let typed = format!(" {} ", CODE.to_uppercase());
    Client::join(s.door, Hello::of(2).to(&typed)).await.unwrap();
    s.end().await;
}

#[tokio::test]
async fn the_host_is_the_founder_whoever_comes_first() {
    let s = Hosted::new("owner").await;
    let first = Hello {
        password: "mine now",
        ..Hello::of(2)
    };
    let mut guest = Client::join(s.door, first).await.unwrap();
    let lock = || ClientMsg::LockWorld {
        password: WorldPassword("mine now".into()),
    };
    guest.send(lock()).await;
    let (_, page) = guest.settled().await;
    assert!(!page.founder && !page.locked);
    // Also when the host has never been there before the server ends.
    let dir = s.stop().await;
    let s = Hosted::counting(dir, Arc::new(|_| None)).await;
    let mut guest = s.guest(2).await.unwrap();
    assert!(!guest.settled().await.1.founder);
    let mut host = s.host().await;
    assert!(host.settled().await.1.founder);
    host.send(lock()).await;
    host.settled().await;
    assert!(host.settled().await.1.locked);
    s.end().await;
}

#[tokio::test]
async fn seats_are_counted_by_key() {
    let s = Hosted::new("seats").await;
    s.control.set_seats(2);
    let full = Some(RejectReason::ServerFull);
    let mut two = s.guest(2).await.unwrap();
    let mut nobody = Client::join(s.door, Hello::nobody()).await.unwrap();
    assert_eq!(s.guest(3).await.err(), full);
    assert_eq!(Client::join(s.door, Hello::nobody()).await.err(), full);
    // The host needs none.
    let mut host = s.host().await;
    // Back from a crash: the old connection still stands. As the same character or another.
    for character in [1, 7, 0] {
        let back = Hello {
            character,
            ..Hello::of(2)
        };
        let new = Client::join(s.door, back).await.unwrap();
        two.last_words().await;
        two = new;
        assert_eq!(s.control.guests().len(), 2);
    }
    let (_, page) = host.settled().await;
    assert_eq!(page.players.iter().filter(|p| p.online).count(), 2);
    // Fewer seats throw nobody out.
    s.control.set_seats(1);
    nobody.settled().await;
    s.control.set_seats(2);
    // Whoever goes makes room, politely or not.
    drop(nobody);
    until("a free seat", || s.control.guests().len() == 1).await;
    s.guest(3).await.unwrap();
    s.end().await;
}

/// Many at once for the last places: never more than there are.
#[tokio::test(flavor = "multi_thread")]
async fn a_rush_takes_no_more_seats_than_there_are() {
    let s = Hosted::new("rush").await;
    s.control.set_seats(3);
    let all = (10..30).map(|n| s.guest(n));
    let got = futures_util::future::join_all(all).await;
    assert_eq!(got.iter().filter(|g| g.is_ok()).count(), 3);
    let full = Some(&RejectReason::ServerFull);
    assert!(got.iter().all(|g| g.is_ok() || g.as_ref().err() == full));
    assert_eq!(s.control.guests().len(), 3);
    s.end().await;
}

#[tokio::test]
async fn a_removed_guest_hears_why_and_stays_out() {
    let s = Hosted::new("remove").await;
    let mut host = s.host().await;
    let mut two = s.guest(2).await.unwrap();
    let mut three = s.guest(3).await.unwrap();
    assert!(s.control.remove(two.id));
    let removed = ServerMsg::Rejected(RejectReason::Removed);
    // (With a tag, or `recv` would have panicked.)
    assert_eq!(two.last_words().await, Some(removed.clone()));
    assert!(!s.control.remove(two.id));
    for character in [1, 2] {
        let again = Hello {
            character,
            ..Hello::of(2)
        };
        let again = Client::join(s.door, again).await;
        assert_eq!(again.err(), Some(RejectReason::Removed));
    }
    // Only whoever has the key hears that.
    let mut posing = Hello::of(2).msg();
    if let ClientMsg::Hello { who, .. } = &mut posing {
        who.session = [7; 32];
    }
    let mut ws = connect(s.door).await.unwrap();
    send(&mut ws, &posing).await;
    let first = decode(&frame(&mut ws).await.unwrap()).unwrap();
    assert!(matches!(first, ServerMsg::Prove { .. }));
    // The others play on, and somebody without a key hears it too.
    three.settled().await;
    let (_, page) = host.settled().await;
    assert_eq!(page.players.iter().filter(|p| p.online).count(), 2);
    let mut nobody = Client::join(s.door, Hello::nobody()).await.unwrap();
    assert!(s.control.remove(nobody.id));
    assert_eq!(nobody.last_words().await, Some(removed));
    // Until the server ends.
    let dir = s.stop().await;
    let s = Hosted::counting(dir, Arc::new(|_| None)).await;
    s.guest(2).await.unwrap();
    s.end().await;
}

#[tokio::test]
async fn a_code_is_all_a_guest_needs() {
    let which = |version| ClientMsg::WhichWorld { version };
    let s = Hosted::new("which").await;
    let ask = async |at, version| {
        let mut ws = connect(at).await.unwrap();
        send(&mut ws, &which(version)).await;
        let said: ServerMsg = decode(&frame(&mut ws).await.unwrap()).unwrap();
        (said, ws)
    };
    let (said, ws) = ask(s.door, PROTOCOL_VERSION).await;
    let here = ServerMsg::TheWorld {
        code: CODE.into(),
        host: "Ada".into(),
    };
    assert_eq!(said, here);
    let mut guest = Client::join_on(ws, Hello::of(2)).await.unwrap();
    // Later it means nothing.
    guest.send(which(PROTOCOL_VERSION)).await;
    let (heard, _) = guest.settled().await;
    assert!(!heard.contains(&here));

    let (said, mut ws) = ask(s.door, 14).await;
    let server = PROTOCOL_VERSION;
    let mismatch = ServerMsg::Rejected(RejectReason::VersionMismatch { server });
    assert_eq!(said, mismatch);
    assert_eq!(frame(&mut ws).await, None);

    // Twice is once too often, and a flood gets no further.
    let (_, mut ws) = ask(s.door, PROTOCOL_VERSION).await;
    let b = encode(&which(PROTOCOL_VERSION)).unwrap();
    for _ in 0..1000 {
        if ws
            .feed(Message::Binary(b.clone().into()))
            .await
            .and(ws.flush().await)
            .is_err()
        {
            break;
        }
    }
    let mut answers = Vec::new();
    while let Some(f) = frame(&mut ws).await {
        answers.push(decode::<ServerMsg>(&f).unwrap());
    }
    // (The refusal itself may be lost with a line that is cut in the middle of a flood.)
    let no = ServerMsg::Rejected(RejectReason::NotJoined);
    assert!(answers.is_empty() || answers == [no], "{answers:?}");

    *s.way.lock().unwrap() = None;
    let closed = ServerMsg::Rejected(RejectReason::WrongWay);
    assert_eq!(ask(s.door, PROTOCOL_VERSION).await.0, closed);
    s.end().await;

    // A server with many worlds: name one.
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = l.local_addr().unwrap();
    tokio::spawn(coop_server::serve(l, std::future::pending()));
    let (said, ws) = ask(at, PROTOCOL_VERSION).await;
    let (code, host) = Default::default();
    assert_eq!(said, ServerMsg::TheWorld { code, host });
    let named = Hello::of(2).to("ours").by(Binding::none());
    Client::join_on(ws, named).await.unwrap();
}

/// What the zone, or the server for it, answers to a line of `c`'s console.
async fn answer(c: &mut Client, line: &str) -> String {
    c.send(ClientMsg::Event(GameEvent::Dev { line: line.into() }))
        .await;
    loop {
        match c.recv().await.expect("still there") {
            ServerMsg::Event {
                from: PlayerId::ZONE,
                event: GameEvent::Dev { line },
            } => return line,
            _ => continue,
        }
    }
}

/// The developer tools are off for everybody, the host too, until whoever runs the server says otherwise;
/// everybody whom a change concerns hears of it at once, and everybody hears who uses them.
#[tokio::test]
async fn the_developer_tools_are_off_until_the_host_switches_them_on() {
    const NO: &str = "the developer tools are off in this world";
    let s = Hosted::new("dev").await;
    let mut host = s.host().await;
    let mut guest = s.guest(2).await.unwrap();
    assert!(!host.dev && !guest.dev);
    let told = |all: &[ServerMsg]| {
        let of = |m: &ServerMsg| match m {
            ServerMsg::DevTools { allowed } => Some(*allowed),
            _ => None,
        };
        all.iter().filter_map(of).collect::<Vec<_>>()
    };
    let users = |all: &[ServerMsg]| {
        let of = |m: &ServerMsg| match m {
            ServerMsg::DevUsed { name, .. } => Some(name.clone()),
            _ => None,
        };
        all.iter().filter_map(of).collect::<Vec<_>>()
    };
    for c in [&mut host, &mut guest] {
        c.send(ClientMsg::SetZone {
            zone: "rootwound".into(),
            visitor: Default::default(),
        })
        .await;
        while !matches!(c.recv().await, Some(ServerMsg::ZoneWelcome(_))) {}
    }
    for (who, says, host_may, guest_may) in [
        (DevTools::Off, [None, None], false, false),
        (DevTools::HostOnly, [Some(true), None], true, false),
        (DevTools::Everyone, [None, Some(true)], true, true),
        (DevTools::HostOnly, [None, Some(false)], true, false),
        (DevTools::Off, [Some(false), None], false, false),
    ] {
        s.control.set_dev_tools(who);
        let [h, g] = says;
        assert_eq!(told(&host.settled().await.0), Vec::from_iter(h), "{who:?}");
        assert_eq!(told(&guest.settled().await.0), Vec::from_iter(g), "{who:?}");
        for (c, may) in [(&mut host, host_may), (&mut guest, guest_may)] {
            let said = answer(c, "freeze off").await;
            let want = if may { "enemies move again" } else { NO };
            assert_eq!(said, want, "{who:?}");
            // What only touches one's own character is known too, if it is allowed.
            c.send(ClientMsg::DevUsed).await;
            c.settled().await;
        }
    }
    // Who comes later finds it as it is, and each is named once in a while.
    s.control.set_dev_tools(DevTools::Everyone);
    let mut third = s.guest(3).await.unwrap();
    assert!(third.dev);
    third.settled().await;
    host.send(ClientMsg::DevUsed).await;
    for _ in 0..3 {
        third.send(ClientMsg::DevUsed).await;
    }
    let heard = third.settled().await.0;
    assert_eq!(users(&heard), ["P3"]);
    let heard = host.settled().await.0;
    assert_eq!(users(&heard), ["P3"], "the host was named before");
    s.end().await;
}

/// One guest has four connections, all together 64, whatever their request says; the host always
/// gets in.
#[tokio::test]
async fn guests_have_few_connections() {
    // Each connection is somebody else's, unless the test says whose.
    let next: Arc<Mutex<Option<IpAddr>>> = Arc::default();
    let who = next.clone();
    let who: Arc<Who> = Arc::new(move |_| *who.lock().unwrap());
    let s = Hosted::counting(Hosted::dir("places"), who).await;
    let from = |n: u8| *next.lock().unwrap() = Some([10, 0, 0, n].into());
    let forged = async || {
        let mut req = format!("ws://{}", s.door).into_client_request().unwrap();
        let ip = "127.0.0.1".parse().unwrap();
        req.headers_mut().insert("x-forwarded-for", ip);
        Some(connect_async(req).await.ok()?.0)
    };
    let mut held = Vec::new();
    from(1);
    for _ in 0..4 {
        held.push(connect(s.door).await.expect("one of four"));
    }
    assert!(connect(s.door).await.is_none() && forged().await.is_none());
    for n in 2..=16 {
        from(n);
        for _ in 0..4 {
            held.push(connect(s.door).await.expect("one of 64"));
        }
    }
    from(17);
    assert!(connect(s.door).await.is_none());
    *next.lock().unwrap() = None;
    assert!(connect(s.door).await.is_none());
    s.host().await.settled().await;
    // Whoever goes makes room.
    held.truncate(60);
    from(17);
    let mut got = None;
    for _ in 0..100 {
        got = connect(s.door).await;
        if got.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Client::join_on(got.expect("room again"), Hello::of(2))
        .await
        .unwrap();
    s.end().await;
}

/// Nobody can keep the host from quitting: not who says nothing, nor who stopped half way, nor a
/// player who no longer reads. What happened is on the disk all the same.
#[tokio::test(flavor = "multi_thread")]
async fn stopping_waits_for_nobody() {
    let s = Hosted::new("stop").await;
    let mut host = s.host().await;
    let zone = "mossgate_walk";
    let enter = || ClientMsg::SetZone {
        zone: zone.into(),
        visitor: Default::default(),
    };
    host.send(enter()).await;
    let _silent = TcpStream::connect(s.door).await.unwrap();
    let _no_hello = connect(s.door).await.unwrap();
    let mut half = connect(s.door).await.unwrap();
    send(&mut half, &Hello::of(4).msg()).await;
    let small = tokio::net::TcpSocket::new_v4().unwrap();
    small.set_recv_buffer_size(4096).unwrap();
    let small = MaybeTlsStream::Plain(small.connect(s.door).await.unwrap());
    let url = format!("ws://{}", s.door);
    let (ws, _) = tokio_tungstenite::client_async(url, small).await.unwrap();
    let mut deaf = Client::join_on(ws, Hello::of(3)).await.unwrap();
    deaf.send(enter()).await;
    deaf.settled().await;
    // More than the line between them holds.
    let text = "x".repeat(8000);
    for _ in 0..1000 {
        let text = text.clone();
        host.send(ClientMsg::Event(GameEvent::Chat { text })).await;
    }
    let id = format!("{zone}/lever0");
    let pulled = GameEvent::PropChanged { id, state: 1 };
    host.send(ClientMsg::Event(pulled)).await;
    host.settled().await;
    let t = Instant::now();
    let dir = s.stop().await;
    let took = t.elapsed();
    println!("stopped in {took:?}");
    assert!(took < Duration::from_secs(3), "{took:?}");
    let file = format!("worlds/w-{CODE}/zones/z-{zone}.json");
    let kept = std::fs::read_to_string(dir.join(file)).unwrap();
    assert!(kept.contains("lever0"));
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test]
async fn a_folder_in_use_is_an_error_of_its_own() {
    let s = Hosted::new("in-use").await;
    let e = Store::open(Config::new(&s.dir)).err().unwrap();
    assert_eq!(e.downcast_ref(), Some(&InUse(s.dir.clone())));
    let dir = s.stop().await;
    drop(Store::open(Config::new(&dir)).unwrap());
    // Another trouble isn't that one.
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::write(&dir, "a file").unwrap();
    let e = Store::open(Config::new(&dir)).err().unwrap();
    assert!(e.downcast_ref::<InUse>().is_none());
    std::fs::remove_file(dir).ok();
}

/// Asks for a WebSocket with one more header. `Err`: the status of the answer.
async fn upgrade(at: SocketAddr, header: (&'static str, String)) -> Result<Ws, u16> {
    let mut req = format!("ws://{at}").into_client_request().unwrap();
    req.headers_mut()
        .insert(header.0, header.1.parse().unwrap());
    match connect_async(req).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(r)) => Err(r.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}

/// Any page in a browser can reach the ports of its computer: the host's by both entrances, a
/// guest's by the end of their tunnel. It gets no further than its request.
#[tokio::test]
async fn web_pages_get_no_word_in() {
    let s = Hosted::new("web").await;
    for at in [s.own, s.door] {
        for origin in ["https://a.example", "null", "http://127.0.0.1"] {
            let refused = upgrade(at, ("origin", origin.into())).await.err();
            assert_eq!(refused, Some(403), "{origin}");
        }
        // (Behind more than what is looked at first.)
        let mut c = TcpStream::connect(at).await.unwrap();
        let req = format!(
            "GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
             X-Long: {}\r\nORIGIN: null\r\n\r\n",
            "x".repeat(4000)
        );
        c.write_all(req.as_bytes()).await.unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).await.ok();
        assert!(out.starts_with("HTTP/1.1 403"), "{out}");
        assert!(http(at, "/health").await.is_empty());
        // The game's own client sends no such header.
        assert!(upgrade(at, ("x-other", "a".into())).await.is_ok());
    }
    s.host().await.settled().await;
    s.end().await;

    // An ordinary server minds none of it.
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = l.local_addr().unwrap();
    tokio::spawn(coop_server::serve(l, std::future::pending()));
    assert!(upgrade(at, ("origin", "null".into())).await.is_ok());
}

/// Another program on the host's computer finds the port of the host's own entrance.
#[tokio::test]
async fn the_hosts_own_entrance_is_for_their_game_alone() {
    let s = Hosted::new("own").await;
    let mut near = own_game();
    near.bytes[31] ^= 1;
    for wrong in [Binding::none(), tunnel(1), near] {
        for h in [Hello::of(HOST), Hello::nobody()] {
            let refused = Client::join(s.own, h.by(wrong.clone())).await.err();
            assert_eq!(refused, Some(RejectReason::WrongWay), "{wrong:?}");
        }
    }
    // The world's code is not told, and nobody comes in without a key.
    let mut ws = connect(s.own).await.unwrap();
    let version = PROTOCOL_VERSION;
    send(&mut ws, &ClientMsg::WhichWorld { version }).await;
    let answer: ServerMsg = decode(&frame(&mut ws).await.unwrap()).unwrap();
    assert_eq!(answer, ServerMsg::Rejected(RejectReason::WrongWay));
    let nobody = Client::join(s.own, Hello::nobody().by(own_game())).await;
    assert_eq!(nobody.err(), Some(RejectReason::NotJoined));
    // Nor does the secret open the other entrance.
    let there = Client::join(s.door, Hello::of(2).by(own_game())).await;
    assert_eq!(there.err(), Some(RejectReason::WrongWay));

    // Few places, and none of the guests'.
    let mut held = Vec::new();
    until_async("eight places", async || {
        held.extend(connect(s.own).await);
        held.len() == 8
    })
    .await;
    assert!(connect(s.own).await.is_none(), "a ninth one");
    s.guest(2).await.unwrap();
    held.clear();
    until_async("room again", async || connect(s.own).await.is_some()).await;
    s.end().await;
}

async fn until_async(what: &str, mut is: impl AsyncFnMut() -> bool) {
    for _ in 0..200 {
        if is().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("never: {what}");
}

/// The host's computer has slept, and its clock went on: that is no reason to lose the host.
#[tokio::test]
async fn the_host_may_be_silent() {
    let limits = Limits {
        silence: Duration::from_millis(300),
        ..Default::default()
    };
    let s = Hosted::limited(Hosted::dir("silent"), Arc::new(|_| None), limits).await;
    let mut host = s.host().await;
    let _guest = s.guest(2).await.unwrap();
    // (Who doesn't read doesn't answer pings either.)
    until("the guest is gone", || s.control.guests().is_empty()).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    host.settled().await;
    s.end().await;
}
