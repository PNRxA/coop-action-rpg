//! What one hostile or broken visitor may do to the others: hold up the server, flood them, use
//! up places and worlds. Real server, real sockets.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use coop_protocol::secure::{Channel, Joining};
use coop_protocol::*;
use coop_server::Limits;
use coop_server::store::{Config, Store, core::Known};
use futures_util::{SinkExt, StreamExt};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let d = std::env::temp_dir().join(format!("coop-hard-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        Self(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Server {
    addr: String,
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl Server {
    async fn start(limits: Limits, store: Option<Config>) -> Self {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let (stop, rx) = tokio::sync::oneshot::channel::<()>();
        let until = async {
            rx.await.ok();
        };
        let store = store.map(|c| Store::open(c).unwrap());
        let task = tokio::spawn(coop_server::serve_stored(l, until, limits, store));
        Self { addr, stop, task }
    }

    /// Stops it; how long that took.
    async fn stop(self) -> Duration {
        let t = Instant::now();
        self.stop.send(()).unwrap();
        self.task.await.unwrap().unwrap();
        t.elapsed()
    }

    /// Players by its own count.
    async fn players(&self) -> usize {
        use tokio::io::AsyncReadExt;
        let mut s = TcpStream::connect(&self.addr).await.unwrap();
        s.write_all(b"GET /health HTTP/1.1\r\n\r\n").await.unwrap();
        let mut text = String::new();
        s.read_to_string(&mut text).await.unwrap();
        text.trim().rsplit(' ').next().unwrap().parse().unwrap()
    }
}

/// A connection, and what the handshake with a key left.
struct Ws {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    channel: Option<Channel>,
}

impl Ws {
    async fn open(addr: &str) -> Self {
        let (ws, _) = connect_async(format!("ws://{addr}")).await.unwrap();
        Self { ws, channel: None }
    }

    async fn send_raw(&mut self, b: Vec<u8>) -> bool {
        self.ws.send(Message::Binary(b.into())).await.is_ok()
    }

    /// The next frame as it comes; `None`: the connection ended.
    async fn frame(&mut self) -> Option<Vec<u8>> {
        loop {
            let f = tokio::time::timeout(Duration::from_secs(20), self.ws.next()).await;
            match f.expect("timed out")?.ok()? {
                Message::Binary(b) => return Some(b.to_vec()),
                Message::Close(_) => return None,
                _ => {}
            }
        }
    }
}

struct Client {
    ws: Ws,
    welcome: Welcome,
}

fn hello(world: &str, who: Identity) -> ClientMsg {
    ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: "P".into(),
        world: world.into(),
        appearance: Appearance::default(),
        who,
    }
}

async fn send(ws: &mut Ws, m: &ClientMsg) -> bool {
    let mut b = encode(m).unwrap();
    if let Some(c) = &mut ws.channel {
        b = c.seal.seal(&b);
    }
    ws.send_raw(b).await
}

/// The next messages; `None`: the connection ended.
async fn recv(ws: &mut Ws) -> Option<Vec<ServerMsg>> {
    let f = ws.frame().await?;
    let b = match &mut ws.channel {
        Some(c) => c.open.open(&f).expect("a tag that fits"),
        None => &f[..],
    };
    Some(match decode(b).unwrap() {
        ServerMsg::Bundle { frames } => frames.iter().map(|f| decode(f).unwrap()).collect(),
        m => vec![m],
    })
}

impl Client {
    /// Joins `world` with key `n` (`None`: as nobody in particular).
    async fn join(addr: &str, n: Option<u32>, world: &str) -> Result<Self, RejectReason> {
        let key = n.map(|n| {
            let mut k = [9; 32];
            k[..4].copy_from_slice(&n.to_le_bytes());
            PlayerKey(k).for_world(world)
        });
        let who = Identity {
            key: key.map(|k| k.public()),
            character: 1,
            ..Default::default()
        };
        let mut ws = Ws::open(addr).await;
        let hello = hello(world, who);
        if let Some(key) = key {
            let joining = Joining::new(hello, key).unwrap();
            ws.send_raw(joining.hello().to_vec()).await;
            let asked = ws.frame().await.expect("an answer");
            let (proof, channel) = joining.answer(&asked).unwrap();
            ws.send_raw(proof).await;
            ws.channel = Some(channel);
        } else {
            send(&mut ws, &hello).await;
        }
        match recv(&mut ws).await.expect("an answer").remove(0) {
            ServerMsg::Welcome(welcome) => Ok(Self { ws, welcome }),
            ServerMsg::Rejected(r) => Err(r),
            m => panic!("{m:?}"),
        }
    }

    async fn send(&mut self, m: ClientMsg) {
        assert!(send(&mut self.ws, &m).await);
    }

    async fn until<T>(&mut self, mut f: impl FnMut(ServerMsg) -> Option<T>) -> T {
        loop {
            let msgs = recv(&mut self.ws).await.expect("still connected");
            if let Some(v) = msgs.into_iter().find_map(&mut f) {
                return v;
            }
        }
    }

    async fn page(&mut self) -> WorldPage {
        self.send(ClientMsg::AskWorld).await;
        self.until(|m| match m {
            ServerMsg::WorldPage(p) => Some(p),
            _ => None,
        })
        .await
    }

    async fn put(&mut self, id: u64, coins: u32, to: PublicId) -> StoreAnswer {
        self.send(ClientMsg::Store(StoreReq {
            id,
            give: Goods {
                items: vec![],
                coins,
            },
            op: StoreOp::Put {
                to: Place::Player(to),
                tag: "gift".into(),
                note: "n".into(),
            },
        }))
        .await;
        self.until(|m| match m {
            ServerMsg::StoreAnswer { id: i, answer } if i == id => Some(answer),
            _ => None,
        })
        .await
    }
}

fn chat(len: usize) -> ClientMsg {
    ClientMsg::Event(GameEvent::Chat {
        text: "x".repeat(len),
    })
}

/// Out of file descriptors the server waits, says so once, and goes on when there are some
/// again. (Its own process, with a low limit.)
#[cfg(target_os = "linux")]
#[tokio::test]
async fn out_of_file_descriptors_it_waits_quietly() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let dir = Dir::new("fds");
    std::fs::create_dir_all(&dir.0).unwrap();
    let log = dir.0.join("log");
    let mut server = std::process::Command::new("sh")
        .args(["-c", "ulimit -n 40; exec \"$0\" \"$@\""])
        .arg(env!("CARGO_BIN_EXE_coop-server"))
        .args(["--bind", "127.0.0.1", "--no-store", "--port"])
        .arg(port.to_string())
        .stdout(std::fs::File::create(&log).unwrap())
        .stderr(std::process::Stdio::null())
        .env("RUST_LOG", "info")
        // (Built with the feature `lilypad`, it would go online at the address of the shell.)
        .env("LILYPAD_SERVER", "off")
        .spawn()
        .unwrap();
    let addr = format!("127.0.0.1:{port}");
    let mut first = None;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if TcpStream::connect(&addr).await.is_ok() {
            first = Client::join(&addr, None, "w").await.ok();
            break;
        }
    }
    let mut first = first.expect("the server runs");
    let mut many = Vec::new();
    for _ in 0..60 {
        many.push(TcpStream::connect(&addr).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = ticks(server.id());
    tokio::time::sleep(Duration::from_secs(3)).await;
    let used = ticks(server.id()) - before;
    assert!(used < 30, "{used} hundredths of a second of work in three");
    // Whoever is in plays on.
    first.page().await;
    let text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(text.matches("accept failed").count(), 1, "{text}");
    // Room again: soon the next one gets in.
    drop(many);
    let next = tokio::time::timeout(Duration::from_secs(5), Client::join(&addr, None, "w"));
    assert!(next.await.expect("accepts again").is_ok());
    server.kill().unwrap();
    server.wait().unwrap();
}

/// Processor time of a process so far, in hundredths of a second.
#[cfg(target_os = "linux")]
fn ticks(pid: u32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let rest = stat.rsplit_once(')').unwrap().1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    f[11].parse::<u64>().unwrap() + f[12].parse::<u64>().unwrap()
}

/// Connections that say nothing, half a request, no `Hello` or no proof hold nobody up.
#[tokio::test]
async fn shutdown_reaches_every_stage_of_the_handshake() {
    let dir = Dir::new("stop");
    let s = Server::start(Limits::default(), Some(Config::new(&dir.0))).await;
    let mut silent = Vec::new();
    for said in ["", "GET / HTTP/1.1\r\n", "\u{16}\u{3}\u{1}\r\n\r\n"] {
        let mut c = TcpStream::connect(&s.addr).await.unwrap();
        c.write_all(said.as_bytes()).await.unwrap();
        silent.push(c);
    }
    let _no_hello = Ws::open(&s.addr).await;
    let mut no_proof = Ws::open(&s.addr).await;
    let who = Identity {
        key: Some(PlayerKey([1; 32]).public()),
        character: 1,
        ..Default::default()
    };
    let joining = Joining::new(hello("w", who), PlayerKey([1; 32])).unwrap();
    no_proof.send_raw(joining.hello().to_vec()).await;
    let asked = recv(&mut no_proof).await.unwrap();
    assert!(matches!(asked[..], [ServerMsg::Prove { .. }]));
    let _in = Client::join(&s.addr, Some(1), "w").await.ok().unwrap();
    let took = s.stop().await;
    assert!(took < Duration::from_secs(2), "{took:?}");
}

/// More than its share is read later; nobody is thrown out for it, and nothing gets lost.
#[tokio::test(flavor = "multi_thread")]
async fn whoever_sends_too_much_is_read_more_slowly() {
    let limits = Limits {
        events_per_sec: 100,
        ..Default::default()
    };
    let s = Server::start(limits, None).await;
    let mut a = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let mut b = Client::join(&s.addr, None, "w").await.ok().unwrap();
    // One too long to pass on, then 400 at once and two seconds' worth.
    let t = Instant::now();
    a.send(chat(200_000)).await;
    for n in 0..600 {
        a.send(chat(n % 90 + 1)).await;
    }
    for n in 0..600 {
        let text = b
            .until(|m| match m {
                ServerMsg::Event {
                    event: GameEvent::Chat { text },
                    ..
                } => Some(text),
                _ => None,
            })
            .await;
        assert_eq!(text.len(), n % 90 + 1);
    }
    let took = t.elapsed().as_secs_f32();
    assert!((1.5..10.0).contains(&took), "{took}");
    a.page().await;
    s.stop().await;
}

/// A friend who doesn't read for a while (a slow line), and somebody who floods: the flooder
/// goes, the friend stays and hears the others.
#[tokio::test(flavor = "multi_thread")]
async fn a_flooder_is_disconnected_and_not_its_victim() {
    let limits = Limits {
        events_per_sec: 0,
        event_bytes_per_sec: 0,
        ..Default::default()
    };
    let s = Server::start(limits, None).await;
    let mut friend = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let mut other = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let mut evil = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let flood = tokio::spawn(async move {
        let mut n = 0;
        while send(&mut evil.ws, &chat(8000)).await {
            n += 1;
            assert!(n < 100_000, "never stopped");
        }
    });
    // (The others read all of it as fast as they can.)
    let hears = tokio::spawn(async move {
        let gone = |m| matches!(m, ServerMsg::PlayerLeft { .. }).then_some(());
        other.until(gone).await;
        other.send(chat(5)).await;
        other
    });
    flood.await.unwrap();
    let _other = hears.await.unwrap();
    friend
        .until(|m| match m {
            ServerMsg::Event {
                event: GameEvent::Chat { text },
                ..
            } => (text.len() == 5).then_some(()),
            _ => None,
        })
        .await;
    friend.page().await;
    assert_eq!(s.players().await, 2);
    s.stop().await;
}

/// Somebody knocks and doesn't read the answers; a third player doesn't read for a while either (a slow
/// line). Whoever gave the answers, by itself as their game does, stays, and so does the third.
#[tokio::test(flavor = "multi_thread")]
async fn answers_cost_nobody_the_connection() {
    let limits = Limits {
        events_per_sec: 0,
        event_bytes_per_sec: 0,
        ..Default::default()
    };
    let s = Server::start(limits, None).await;
    let mut host = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let mut slow = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let mut asks = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let question = GameEvent::Lodging {
        to: Some(host.welcome.your_id),
        msg: LodgingMsg::Knock,
    };
    asks.send(ClientMsg::Event(question.clone())).await;
    host.until(|m| match m {
        ServerMsg::Event { event, .. } => (event == question).then_some(()),
        _ => None,
    })
    .await;
    // (As many as somebody who asks all the time gets.) More than the sockets and the queue hold.
    let layout = LodgingLayout {
        items: vec![
            LodgingItem {
                text: "x".repeat(LODGING_MAX_TEXT),
                ..Default::default()
            };
            64
        ],
        ..Default::default()
    };
    for _ in 0..3000 {
        let answer = GameEvent::Lodging {
            to: Some(asks.welcome.your_id),
            msg: LodgingMsg::Layout(layout.clone()),
        };
        host.send(ClientMsg::Event(answer)).await;
    }
    host.page().await;
    assert_eq!(s.players().await, 3);
    // The slow one catches up, and hears what is said next.
    host.send(chat(5)).await;
    slow.until(|m| match m {
        ServerMsg::Event {
            event: GameEvent::Chat { text },
            ..
        } => (text.len() == 5).then_some(()),
        ServerMsg::PlayerLeft { id } => panic!("{id:?} left"),
        _ => None,
    })
    .await;
    s.stop().await;
}

/// The same with a zone's answers: somebody strikes without end and reads none of what comes of it, and a
/// friend in the zone doesn't read for a while. Both stay.
#[tokio::test(flavor = "multi_thread")]
async fn a_zones_answers_cost_nobody_the_connection() {
    let limits = Limits {
        events_per_sec: 0,
        event_bytes_per_sec: 0,
        ..Default::default()
    };
    let s = Server::start(limits, None).await;
    let mut all = Vec::new();
    for _ in 0..2 {
        let mut c = Client::join(&s.addr, None, "w").await.ok().unwrap();
        c.send(ClientMsg::SetZone {
            zone: "rootwound".into(),
            visitor: Default::default(),
        })
        .await;
        c.until(|m| matches!(m, ServerMsg::ZoneWelcome(_)).then_some(()))
            .await;
        all.push(c);
    }
    let [mut slow, mut asks] = <[Client; 2]>::try_from(all).ok().unwrap();
    for seq in 1..=100_000 {
        let hit = Hit {
            seq,
            entity: EntityId(4),
            damage: 0,
            crit: false,
            knockback: [0.0; 2],
            hold_ms: 0,
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
        };
        asks.send(ClientMsg::Event(GameEvent::Hit(hit))).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(s.players().await, 2);
    slow.page().await;
    asks.page().await;
    s.stop().await;
}

/// New worlds run out, those that are there don't. With and without a store.
#[tokio::test]
async fn only_so_many_new_worlds() {
    let dir = Dir::new("new");
    for store in [None, Some(Config::new(&dir.0))] {
        let kept = store.is_some();
        let limits = Limits {
            new_worlds_per_hour: 3,
            // (Nobody is counted by a loopback address.)
            new_worlds_per_address: 1,
            ..Default::default()
        };
        let s = Server::start(limits, store.clone()).await;
        let mut in_there = Vec::new();
        for n in 0..3 {
            in_there.push(Client::join(&s.addr, Some(n), &format!("w{n}")).await);
        }
        let more = Client::join(&s.addr, Some(9), "w9").await.err();
        assert_eq!(more, Some(RejectReason::NewWorlds));
        assert!(Client::join(&s.addr, Some(9), "w1").await.is_ok());
        in_there.clear();
        tokio::time::sleep(Duration::from_millis(2500)).await;
        // Empty by now, and out of memory: on the disk it is still there.
        assert_eq!(Client::join(&s.addr, Some(9), "w2").await.is_ok(), kept);
        s.stop().await;
        let Some(store) = store else { continue };
        let limits = Limits {
            new_worlds_per_hour: 0,
            ..limits
        };
        let s = Server::start(limits, Some(store)).await;
        for n in 0..10 {
            let world = format!("w{n}");
            assert!(Client::join(&s.addr, Some(9), &world).await.is_ok());
        }
        s.stop().await;
    }
}

/// A tunnel that died says nothing: its player is gone after a while. Whoever answers pings,
/// though it never sends anything itself, stays.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_connection_is_dropped_and_a_quiet_one_stays() {
    let limits = Limits {
        silence: Duration::from_millis(1200),
        ..Default::default()
    };
    let s = Server::start(limits, None).await;
    let dead = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let mut quiet = Client::join(&s.addr, None, "w").await.ok().unwrap();
    let gone = dead.welcome.your_id;
    // (Never read again, so its pings are never answered; the socket stays open.)
    let left = |m| matches!(m, ServerMsg::PlayerLeft { id } if id == gone).then_some(());
    quiet.until(left).await;
    let listens = tokio::spawn(async move { while recv(&mut quiet.ws).await.is_some() {} });
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(s.players().await, 1);
    assert!(!listens.is_finished());
    s.stop().await;
    drop(dead);
}

/// One visitor with ever new keys, each with goods in its own letter box, or with letters
/// from one to the next: newcomers are still known, and old friends too.
#[tokio::test]
async fn made_up_players_use_up_no_places() {
    for to_each_other in [false, true] {
        let dir = Dir::new(if to_each_other { "ring" } else { "self" });
        let cfg = Config {
            known: Known {
                max: 40,
                new_per_hour: 0,
            },
            ..Config::new(&dir.0)
        };
        let s = Server::start(Limits::default(), Some(cfg)).await;
        let host = Client::join(&s.addr, Some(5001), "home").await;
        let mut host = host.ok().unwrap();
        // A friend with a room and a gift that waits; they were here for an evening.
        let friend = Client::join(&s.addr, Some(5002), "home").await;
        let mut friend = friend.ok().unwrap();
        let friend_id = friend.welcome.who;
        let room = LodgingLayout {
            rev: 1,
            ..Default::default()
        };
        friend.send(ClientMsg::KeepLodging(room)).await;
        friend.page().await;
        assert_eq!(host.put(1, 70, friend_id).await, StoreAnswer::Done);
        drop(friend);
        let mut last = None;
        for n in 0..80 {
            let mut c = Client::join(&s.addr, Some(n), "home").await.ok().unwrap();
            let me = c.welcome.who;
            assert!(!me.is_none(), "{n}");
            let to = last.filter(|_| to_each_other).unwrap_or(me);
            // (The one before may be forgotten by now.)
            c.put(5, 1, to).await;
            last = Some(me);
        }
        let mut newcomer = Client::join(&s.addr, Some(5003), "home")
            .await
            .ok()
            .unwrap();
        assert!(!newcomer.welcome.who.is_none());
        let page = newcomer.page().await;
        assert!(page.players.len() <= 41, "{}", page.players.len());
        let f = page.players.iter().find(|p| p.who == friend_id);
        assert!(f.expect("the friend is known").lodging);
        // Whoever was forgotten finds what waits for them, and so does the friend.
        for (n, coins) in [(5002, 70), (0, 1)] {
            let mut c = Client::join(&s.addr, Some(n), "home").await.ok().unwrap();
            let me = c.welcome.who;
            let held = c
                .until(|m| match m {
                    ServerMsg::Shelf { place, held } if place == Place::Player(me) => Some(held),
                    _ => None,
                })
                .await;
            assert!(held.iter().any(|h| h.goods.coins == coins), "{n}: {held:?}");
        }
        s.stop().await;
    }
}
