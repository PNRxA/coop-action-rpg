//! The dedicated server joined by a code: the real binary, a real Lilypad server in this process
//! (on 127.0.0.1, never one elsewhere) and real tunnels to it.
//!
//! cargo test -p coop-server --features lilypad-tests --test by_code
#![cfg(unix)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

use coop_protocol::secure::{self, Channel};
use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use lilypad::{JoinOptions, JoinStatus, Lilypad};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const LONG: Duration = Duration::from_secs(40);

/// A new empty folder.
fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("coop-by-code-{tag}-{}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A Lilypad server with the key in `dir`, and its address.
async fn pond(dir: &Path, port: u16) -> Option<(lilypad_server::Server, String)> {
    let key = lilypad::identity(&dir.join("pond.key")).unwrap();
    let config = lilypad_server::Config::new(([127, 0, 0, 1], port).into(), key);
    let server = lilypad_server::Server::start(config).await.ok()?;
    let address = server.address("127.0.0.1").to_string();
    Some((server, address))
}

/// The same on a port of its own (which has to be free for TCP and UDP).
async fn any_pond(dir: &Path) -> (lilypad_server::Server, String) {
    for _ in 0..20 {
        if let Some(p) = pond(dir, 0).await {
            return p;
        }
    }
    panic!("no port is free");
}

/// Back on the port it had. Another test may hold that for a moment: it was free meanwhile.
async fn pond_again(dir: &Path, port: u16) -> (lilypad_server::Server, String) {
    for _ in 0..50 {
        if let Some(p) = pond(dir, port).await {
            return p;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    panic!("port {port} stays taken");
}

/// The program itself.
struct Server {
    child: Child,
    log: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

impl Server {
    fn start(dir: &Path, address: &str, more: &[&str]) -> Self {
        let log = dir.join("log");
        let mut command = Command::new(env!("CARGO_BIN_EXE_coop-server"));
        command
            .args(["--bind", "127.0.0.1", "--port", "0"])
            .args(more)
            .env("LILYPAD_SERVER", address)
            .env_remove("LILYPAD_IDENTITY")
            .env_remove("RUST_LOG")
            .env("NO_COLOR", "1")
            .stdout(std::fs::File::create(&log).unwrap());
        if !more.contains(&"--no-store") {
            command.arg("--data").arg(dir.join("data"));
        }
        let child = command.spawn().unwrap();
        Self { child, log }
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap()
    }

    /// The word after `mark` in the log, as soon as it is there.
    async fn says(&self, mark: &str) -> String {
        let end = Instant::now() + LONG;
        while Instant::now() < end {
            let log = self.log();
            // (Whole lines only: it may be writing one.)
            let whole = &log[..log.rfind('\n').unwrap_or(0)];
            if let Some((_, rest)) = whole.split_once(mark) {
                return rest.split_whitespace().next().unwrap_or("").to_owned();
            }
            sleep(Duration::from_millis(30)).await;
        }
        panic!("the log never says '{mark}':\n{}", self.log());
    }

    /// The normal port. (It is the first one the log names.)
    async fn port(&self) -> SocketAddr {
        let at = self.says("relay listening addr=").await;
        at.parse().unwrap()
    }

    async fn code(&self) -> String {
        self.says("friends can join with the code ").await
    }

    async fn ended(&mut self) -> ExitStatus {
        let end = Instant::now() + LONG;
        while Instant::now() < end {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            sleep(Duration::from_millis(10)).await;
        }
        panic!("it never ends:\n{}", self.log());
    }

    fn ask_to_stop(&self) {
        let pid = self.child.id().to_string();
        let sent = Command::new("kill").args(["-TERM", &pid]).status();
        assert!(sent.unwrap().success());
    }

    async fn stop(mut self) {
        self.ask_to_stop();
        assert!(self.ended().await.success(), "{}", self.log());
    }
}

/// A friend's computer.
fn friend(address: &str) -> Lilypad {
    Lilypad::new(lilypad::Config {
        server: address.parse().unwrap(),
        game: "coop-action-rpg".into(),
        version: PROTOCOL_VERSION.to_string(),
    })
    .unwrap()
}

/// A tunnel to the server: where to connect to, and the way in as the game names it.
struct Tunnel {
    joining: lilypad::Joining,
    at: SocketAddr,
    way: Binding,
}

async fn tunnel(friend: &Lilypad, code: &str) -> Tunnel {
    let joining = friend.join(code, JoinOptions::default()).unwrap();
    let end = Instant::now() + LONG;
    let at = loop {
        match joining.status() {
            JoinStatus::Connected { addr, .. } => break addr,
            JoinStatus::Ended(e) => panic!("{e}"),
            JoinStatus::Connecting => assert!(Instant::now() < end, "no way in"),
        }
        sleep(Duration::from_millis(10)).await;
    };
    let way = Binding {
        kind: Binding::TUNNEL_HOST_KEY,
        bytes: joining.host_id().unwrap().as_bytes().to_vec(),
    };
    Tunnel { joining, at, way }
}

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn connect(at: SocketAddr) -> Option<Ws> {
    let tried = timeout(LONG, connect_async(format!("ws://{at}"))).await;
    Some(tried.expect("timed out").ok()?.0)
}

/// The next frame of the game; `None`: the connection has ended.
async fn frame(ws: &mut Ws) -> Option<Vec<u8>> {
    loop {
        match timeout(LONG, ws.next()).await.expect("timed out")? {
            Ok(Message::Binary(b)) => return Some(b.to_vec()),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

struct Player {
    ws: Ws,
    channel: Channel,
    welcome: Welcome,
}

/// Player `n` joins the world `home`.
async fn join(mut ws: Ws, n: u8, way: Binding) -> Result<Player, RejectReason> {
    let key = PlayerKey([n; 32]).for_world("home");
    let hello = ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: format!("P{n}"),
        world: "home".into(),
        appearance: Appearance::default(),
        who: Identity {
            key: Some(key.public()),
            character: 1,
            binding: way,
            ..Default::default()
        },
    };
    let joining = secure::Joining::new(hello, key).unwrap();
    let hello = joining.hello().to_vec();
    ws.send(Message::Binary(hello.into())).await.unwrap();
    let first = frame(&mut ws).await.expect("ended");
    if let Ok(ServerMsg::Rejected(r)) = decode(&first) {
        return Err(r);
    }
    let (proof, mut channel) = joining.answer(&first).unwrap();
    ws.send(Message::Binary(proof.into())).await.unwrap();
    let answer = frame(&mut ws).await.expect("ended");
    match decode(channel.open.open(&answer).unwrap()).unwrap() {
        ServerMsg::Welcome(welcome) => Ok(Player {
            ws,
            channel,
            welcome,
        }),
        ServerMsg::Rejected(r) => Err(r),
        other => panic!("{other:?}"),
    }
}

impl Player {
    /// Reads on until the server closes the connection; whether it did so in good order.
    async fn hears_goodbye(&mut self) -> bool {
        loop {
            match timeout(LONG, self.ws.next()).await.expect("timed out") {
                Some(Ok(Message::Close(_))) => return true,
                Some(Ok(Message::Binary(b))) => {
                    self.channel.open.open(&b).expect("a wrong tag");
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return false,
            }
        }
    }
}

#[tokio::test]
async fn friends_join_by_code_and_the_code_stays() {
    let dir = folder("join");
    let (_pond, address) = any_pond(&dir).await;
    let server = Server::start(&dir, &address, &["--connections-per-address", "3"]);
    let port = server.port().await;
    let code = server.code().await;
    let (bryns, casss) = (friend(&address), friend(&address));
    let t = tunnel(&bryns, &code).await;

    // The server has as many worlds as people name. The login goes on over the same connection.
    let mut ws = connect(t.at).await.unwrap();
    let ask = encode(&ClientMsg::WhichWorld {
        version: PROTOCOL_VERSION,
    });
    ws.send(Message::Binary(ask.unwrap().into())).await.unwrap();
    let told: ServerMsg = decode(&frame(&mut ws).await.unwrap()).unwrap();
    let (none, host) = (String::new(), String::new());
    assert_eq!(told, ServerMsg::TheWorld { code: none, host });
    let mut bryn = join(ws, 2, t.way.clone()).await.unwrap();

    // A web page on a friend's computer doesn't get through the friend's tunnel.
    let mut page = format!("ws://{}", t.at).into_client_request().unwrap();
    let origin = "https://a.example".parse().unwrap();
    page.headers_mut().insert("origin", origin);
    assert!(connect_async(page).await.is_err());

    // Who comes by address is in the same world.
    let ws = connect(port).await.unwrap();
    let ada = join(ws, 1, Binding::none()).await.unwrap();
    assert!(
        ada.welcome
            .players
            .iter()
            .any(|p| p.id == bryn.welcome.your_id)
    );

    // Each way in takes its own name and no other.
    let wrong = Binding {
        bytes: vec![9; 32],
        ..t.way.clone()
    };
    for (at, way) in [
        (t.at, Binding::none()),
        (t.at, wrong),
        (port, t.way.clone()),
    ] {
        let ws = connect(at).await.unwrap();
        let refused = join(ws, 3, way).await.err();
        assert_eq!(refused, Some(RejectReason::WrongWay));
    }

    // Every guest is counted alone, though all seem to come from this computer, which isn't.
    let mut held = Vec::new();
    let end = Instant::now() + LONG;
    while held.len() < 2 {
        assert!(Instant::now() < end, "the refused ones still count");
        held.extend(connect(t.at).await);
    }
    assert!(connect(t.at).await.is_none(), "a fourth one of three");
    let u = tunnel(&casss, &code).await;
    let ws = connect(u.at).await.unwrap();
    let cass = join(ws, 3, u.way.clone()).await.unwrap();
    for _ in 0..4 {
        held.push(connect(port).await.expect("by address"));
    }

    // It stops: friends hear so at once, both from the server and from the tunnel.
    let asked = Instant::now();
    server.ask_to_stop();
    drop((held, cass, ada));
    assert!(bryn.hears_goodbye().await, "cut off");
    drop(bryn);
    server.stop().await;
    assert!(asked.elapsed() < Duration::from_secs(8), "slow to stop");
    let end = Instant::now() + Duration::from_secs(5);
    while !matches!(t.joining.status(), JoinStatus::Ended(_)) {
        assert!(Instant::now() < end, "the tunnel says nothing");
        sleep(Duration::from_millis(10)).await;
    }

    // The next day: the same code and the same key.
    let server = Server::start(&dir, &address, &[]);
    assert_eq!(server.code().await, code);
    let again = tunnel(&bryns, &code).await;
    assert_eq!(again.way, t.way);
    let ws = connect(again.at).await.unwrap();
    let bryn = join(ws, 2, again.way.clone()).await.unwrap();
    assert!(bryn.welcome.players.is_empty());
    server.stop().await;
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn without_a_folder_the_code_is_new_every_time_unless_a_file_is_named() {
    let dir = folder("new");
    let (_pond, address) = any_pond(&dir).await;
    let file = dir.join("keys/mine.key");
    let named = ["--no-store", "--lilypad-identity", file.to_str().unwrap()];
    let mut codes = Vec::new();
    for more in [&named[..1], &named[..1], &named, &named] {
        let server = Server::start(&dir, &address, more);
        codes.push(server.code().await);
        let said = server.log().contains("NEW CODE AT EVERY START");
        assert_eq!(said, more.len() == 1, "{}", server.log());
        server.stop().await;
    }
    assert_ne!(codes[0], codes[1]);
    assert_eq!(codes[2], codes[3]);
    assert!(file.is_file());
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn the_normal_port_never_waits_for_the_lilypad_server() {
    let dir = folder("away");
    let (first, address) = any_pond(&dir).await;
    let at = first.local_addr().port();
    first.shut_down().await;

    let server = Server::start(&dir, &address, &[]);
    let port = server.port().await;
    let ws = connect(port).await.unwrap();
    let _ada = join(ws, 1, Binding::none()).await.unwrap();
    server.says("nobody new can join by code").await;
    assert!(!server.log().contains("friends can join"));

    // It comes back, and all is well by itself.
    let _pond = pond_again(&dir, at).await;
    let code = server.code().await;
    let bryns = friend(&address);
    let t = tunnel(&bryns, &code).await;
    let ws = connect(t.at).await.unwrap();
    let bryn = join(ws, 2, t.way.clone()).await.unwrap();
    assert_eq!(bryn.welcome.players.len(), 1);
    server.stop().await;
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn off_and_nonsense() {
    let dir = folder("off");
    for off in ["", " off "] {
        let server = Server::start(&dir, off, &[]);
        let ws = connect(server.port().await).await.unwrap();
        join(ws, 1, Binding::none()).await.unwrap();
        let log = server.log();
        assert_eq!(log.matches("relay listening").count(), 1, "{log}");
        assert!(!log.contains("join by code"), "{log}");
        assert!(!log.contains("joining by code"), "{log}");
        server.stop().await;
        assert!(!dir.join("data/lilypad.key").exists());
    }
    // What was asked for and can't be is no server that seems to work.
    let mut server = Server::start(&dir, "lily.test:5459/short", &[]);
    assert!(!server.ended().await.success());
    // The option goes before the variable.
    let server = Server::start(&dir, "lily.test:5459/short", &["--lilypad-server", "off"]);
    server.port().await;
    // A key file that can't be used: only the code is missing.
    drop(server);
    std::fs::create_dir_all(dir.join("data/lilypad.key")).unwrap();
    let (_pond, address) = any_pond(&dir).await;
    let server = Server::start(&dir, &address, &[]);
    server.says("joining by code is off").await;
    let ws = connect(server.port().await).await.unwrap();
    join(ws, 1, Binding::none()).await.unwrap();
    server.stop().await;
    std::fs::remove_dir_all(&dir).ok();
}
