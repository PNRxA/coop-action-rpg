//! Host online / Join with code (docs/HOST_ONLINE.md), all of it but the screens: our server in
//! the process, real tunnels over a real Lilypad server on 127.0.0.1, and the game's own client.
//! Nothing here ever asks a server elsewhere.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use coop_client::host::{HostPlan, Hosted};
use coop_client::hosting;
use coop_client::logic::online::{self, Line, Link, Over, Removal, Route, Row, Trouble};
use coop_client::logic::prefs::Settings;
use coop_client::net::{Greeting, NetClient, NetEvent};
use coop_client::tunnel::{Doorkeeper, Hosting, Joining, PeerKey, Tunnels};
use coop_protocol::*;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

const ADA: PlayerKey = PlayerKey([1; 32]);
const BRYN: PlayerKey = PlayerKey([2; 32]);
const CASS: PlayerKey = PlayerKey([3; 32]);
const LONG: Duration = Duration::from_secs(30);

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let name = format!("coop-online-{}-{n}", std::process::id());
        let d = std::env::temp_dir().join(name);
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// A Lilypad server on this computer.
struct Pond {
    address: String,
    _server: Option<lilypad_server::Server>,
    _rt: tokio::runtime::Runtime,
}

fn pond() -> Pond {
    let (rt, dir) = (runtime(), Dir::new());
    let key = || lilypad::identity(&dir.0.join("key")).unwrap();
    let server = rt.block_on(async {
        for _ in 0..20 {
            // (The port has to be free for TCP and UDP.)
            let config = lilypad_server::Config::new("127.0.0.1:0".parse().unwrap(), key());
            if let Ok(s) = lilypad_server::Server::start(config).await {
                return s;
            }
        }
        panic!("no port is free");
    });
    Pond {
        address: server.address("127.0.0.1").to_string(),
        _server: Some(server),
        _rt: rt,
    }
}

fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + LONG;
    while Instant::now() < end {
        if let Some(v) = f() {
            return v;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("still waiting for: {what}");
}

/// As the game greets a world (`Game::store_greeting`).
fn greeting(name: &str, key: Option<PlayerKey>, binding: Binding) -> Greeting {
    let name = name.to_owned();
    Box::new(move |code| {
        let key = key.map(|k| k.for_world(code));
        let hello = ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name,
            world: code.into(),
            appearance: Appearance::default(),
            who: Identity {
                key: key.map(|k| k.public()),
                character: 5,
                binding,
                ..Default::default()
            },
        };
        (hello, key)
    })
}

/// What became of a try to get in.
#[derive(Debug)]
struct In {
    welcome: Welcome,
    /// Whose world it is, as they told (by code only).
    host: String,
}

fn answer(c: &NetClient) -> Result<In, RejectReason> {
    let mut told = String::new();
    until("an answer", || {
        for ev in c.poll() {
            match ev {
                NetEvent::Message(ServerMsg::Welcome(welcome)) => {
                    let host = std::mem::take(&mut told);
                    return Some(Ok(In { welcome, host }));
                }
                NetEvent::Message(ServerMsg::Rejected(r)) => return Some(Err(r)),
                NetEvent::TheWorld { host, .. } => told = host,
                NetEvent::Disconnected(why) => panic!("{why}"),
                _ => {}
            }
        }
        None
    })
}

fn message<T>(c: &NetClient, what: &str, mut f: impl FnMut(ServerMsg) -> Option<T>) -> T {
    until(what, || {
        c.poll().into_iter().find_map(|ev| match ev {
            NetEvent::Message(m) => f(m),
            NetEvent::Disconnected(why) => panic!("{what}: {why}"),
            _ => None,
        })
    })
}

/// How the connection ended, and whether the server said we were removed.
fn end(c: &NetClient) -> (bool, String) {
    let mut removed = false;
    until("the end", || {
        for ev in c.poll() {
            match ev {
                NetEvent::Message(ServerMsg::Rejected(RejectReason::Removed)) => removed = true,
                NetEvent::Disconnected(why) => return Some((removed, why)),
                _ => {}
            }
        }
        None
    })
}

fn page(c: &NetClient) -> WorldPage {
    c.send(ClientMsg::AskWorld);
    message(c, "the world page", |m| match m {
        ServerMsg::WorldPage(p) => Some(p),
        _ => None,
    })
}

/// Ada, who hosts.
struct Host {
    hosted: Hosted,
    keeper: Doorkeeper,
    tunnels: Tunnels,
}

impl Host {
    fn new(dir: &Dir, seats: usize) -> Self {
        let keeper = Doorkeeper::default();
        let plan = HostPlan {
            folder: Some(dir.0.join("world")),
            host: "Ada".into(),
            key: Some(ADA),
            seats,
            keeper: keeper.clone(),
            flags: Vec::new(),
            content: None,
        };
        Self {
            hosted: Hosted::start(plan).unwrap(),
            keeper,
            tunnels: Tunnels::default(),
        }
    }

    /// Ada's own game.
    fn own(&self) -> NetClient {
        let (hello, key) = greeting("Ada", Some(ADA), self.hosted.own_way())(self.hosted.world());
        NetClient::connect_as(self.hosted.own_url(), hello, key)
    }

    fn go_online(&mut self, pond: &Pond) -> Hosting {
        let door = self.hosted.guest_door();
        let t = &mut self.tunnels;
        t.host(&pond.address, door, 7, false, &self.keeper).unwrap()
    }

    /// The row of the host's window with this player, as it is now.
    fn row(&self, id: PlayerId) -> Row<PeerKey> {
        let guests = self.hosted.control().guests();
        let g = guests.iter().find(|g| g.id == id).expect("in");
        Row {
            players: vec![(id, g.name.clone())],
            tunnel: self.keeper.tunnel(g.from),
            route: None,
            ping: Duration::ZERO,
        }
    }

    /// As `Game::online_remove`, with what its ticks do after it.
    fn remove(&self, line: &Hosting, row: &Row<PeerKey>, new_code: bool) -> Removal {
        let control = self.hosted.control();
        let mut done = hosting::remove(control, Some(line), &self.keeper, row, new_code);
        until("the cuts", || {
            hosting::cut_due(Some(line), &mut done.cuts);
            done.cuts.is_empty().then_some(())
        });
        done.how
    }

    fn names(&self) -> Vec<String> {
        let guests = self.hosted.control().guests();
        guests.into_iter().map(|g| g.name).collect()
    }
}

fn code(h: &Hosting) -> String {
    until("a code", || {
        let l = h.line();
        assert!(!matches!(l, Line::Failed(_) | Line::Retrying(_)), "{l:?}");
        h.code().filter(|_| l == Line::Online)
    })
}

/// A friend with the way to a world, not in it yet.
struct Friend {
    tunnels: Tunnels,
    way: Joining,
}

fn find(pond: &Pond, code: &str) -> Result<Friend, Trouble> {
    let mut tunnels = Tunnels::default();
    let way = tunnels.join(&pond.address, code, false)?;
    until("the way", || match way.link() {
        Link::Connecting => None,
        Link::Up { .. } => Some(Ok(())),
        Link::Ended(t) => Some(Err(t)),
    })?;
    Ok(Friend { tunnels, way })
}

impl Friend {
    fn enter(&self, name: &str, key: PlayerKey) -> NetClient {
        let (url, binding) = self.way.way_in().expect("a way in");
        self.enter_by(url, name, Some(key), binding)
    }

    fn enter_by(
        &self,
        url: String,
        name: &str,
        key: Option<PlayerKey>,
        binding: Binding,
    ) -> NetClient {
        NetClient::connect_by_code(url, String::new(), greeting(name, key, binding))
    }

    fn ended(&self) -> Trouble {
        until("the tunnel's end", || match self.way.link() {
            Link::Ended(t) => Some(t),
            _ => None,
        })
    }
}

fn worlds(dir: &Dir) -> usize {
    std::fs::read_dir(dir.0.join("world/worlds"))
        .unwrap()
        .count()
}

#[test]
fn a_friend_with_the_code_gets_in_as_a_guest() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let ada = host.own();
    let own = answer(&ada).unwrap().welcome;
    let line = host.go_online(&pond);
    let bryn = find(&pond, &code(&line).to_lowercase().replace('-', " ")).unwrap();
    let net = bryn.enter("Bryn", BRYN);
    let got = answer(&net).unwrap();
    assert_eq!((got.host.as_str(), &got.welcome.world), ("Ada", &own.world));
    assert!(online::is_hosted_code(&own.world));
    // The same world, proven by its key.
    let world = |w: &Welcome| w.proof.as_ref().unwrap().world.unwrap().key;
    assert_eq!(world(&got.welcome), world(&own));

    // The player and their tunnel are put together.
    let guests = host.hosted.control().guests();
    let peers = line.peers();
    assert_eq!((guests.len(), peers.len()), (1, 1));
    assert_eq!(host.keeper.tunnel(guests[0].from), Some(peers[0].key));

    // The founder is Ada, also while she is away: a guest never gets her rights.
    assert!(page(&ada).founder && !page(&net).founder);
    drop(ada);
    let left = |m| matches!(m, ServerMsg::PlayerLeft { .. }).then_some(());
    message(&net, "Ada to leave", left);
    let password = WorldPassword("mine now".into());
    net.send(ClientMsg::LockWorld { password });
    let p = page(&net);
    assert!(!p.founder && !p.locked);
    // Nor another world, neither one that is there nor a new one.
    let (url, binding) = bryn.way.way_in().unwrap();
    let (hello, key) = greeting("Bryn", Some(BRYN), binding)("home");
    let elsewhere = NetClient::connect_as(url, hello, key);
    assert!(answer(&elsewhere).is_err());
    assert_eq!(worlds(&dir), 1);
    assert!(page(&host.own()).founder);
}

/// Nobody but a tunnel's own guests, who name the host at its end, gets through the guest door.
#[test]
fn a_login_is_for_the_host_it_names() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let ada = host.own();
    answer(&ada).unwrap();
    let door = format!("ws://{}", host.hosted.guest_door());
    let straight = |binding| {
        let (hello, key) = greeting("Mallory", Some(CASS), binding)(host.hosted.world());
        answer(&NetClient::connect_as(door.clone(), hello, key)).map(|_| ())
    };
    // Not online yet: nobody.
    assert_eq!(straight(Binding::none()), Err(RejectReason::WrongWay));

    let line = host.go_online(&pond);
    let bryn = find(&pond, &code(&line)).unwrap();
    let (url, right) = bryn.way.way_in().unwrap();
    let mut other = right.clone();
    other.bytes[0] ^= 1;
    for wrong in [Binding::none(), other] {
        let net = bryn.enter_by(url.clone(), "Bryn", Some(BRYN), wrong.clone());
        assert_eq!(answer(&net).err(), Some(RejectReason::WrongWay));
        let (hello, key) = greeting("Mallory", Some(CASS), wrong)(host.hosted.world());
        let straight = NetClient::connect_as(door.clone(), hello, key);
        assert_eq!(answer(&straight).err(), Some(RejectReason::WrongWay));
    }
    // And the host's own door is not for those who came through a tunnel.
    let (hello, key) = greeting("Bryn", Some(BRYN), right)(host.hosted.world());
    let own = NetClient::connect_as(host.hosted.own_url(), hello, key);
    assert_eq!(answer(&own).err(), Some(RejectReason::WrongWay));

    let net = bryn.enter("Bryn", BRYN);
    let me = answer(&net).unwrap().welcome.who;
    // A new code changes nothing for who is inside: they reconnect as ever.
    line.new_code().unwrap();
    drop(net);
    let again = bryn.enter("Bryn", BRYN);
    assert_eq!(answer(&again).unwrap().welcome.who, me);
}

/// What a guest writes into the request changes nothing.
#[test]
fn forwarded_addresses_are_not_believed() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let bryn = find(&pond, &code(&line)).unwrap();
    let (url, _) = bryn.way.way_in().unwrap();
    let rt = runtime();
    let refused = rt.block_on(async {
        let mut open = Vec::new();
        // (Each a computer of its own, says this guest.)
        for i in 0..12 {
            let mut r = url.as_str().into_client_request().unwrap();
            let from = if i == 0 {
                "127.0.0.1".into()
            } else {
                format!("203.0.113.{i}")
            };
            r.headers_mut()
                .insert("X-Forwarded-For", from.parse().unwrap());
            match tokio_tungstenite::connect_async(r).await {
                Ok((ws, _)) => open.push(ws),
                Err(_) => break,
            }
        }
        // Local still they are not: the binding is asked for.
        let (hello, _) = greeting("Bryn", None, Binding::none())("home");
        let ws = &mut open[0];
        ws.send(Message::Binary(encode(&hello).unwrap().into()))
            .await
            .unwrap();
        let first = ws.next().await.unwrap().unwrap().into_data();
        let msg = decode::<ServerMsg>(&first).unwrap();
        assert!(
            matches!(msg, ServerMsg::Rejected(RejectReason::WrongWay)),
            "{msg:?}"
        );
        12 - open.len()
    });
    assert!(
        refused > 0,
        "one guest has as many connections as they like"
    );
    // The host's own door has places of its own.
    assert!(answer(&host.own()).is_ok());
}

/// Somebody has the code, joins, and hosts what they reached on under a code of their own: as a
/// Lilypad server that lies about codes could.
#[test]
fn somebody_in_between_gets_nothing() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let ada = host.own();
    answer(&ada).unwrap();
    let line = host.go_online(&pond);
    let real = code(&line);

    // Bryn has been here before.
    let bryn = find(&pond, &real).unwrap();
    let net = bryn.enter("Bryn", BRYN);
    let me = answer(&net).unwrap().welcome.who;
    drop((net, bryn));
    until("Bryn to be gone", || host.names().is_empty().then_some(()));
    let known = page(&ada).players.len();

    let mut mallory = find(&pond, &real).unwrap();
    let (inside, _) = mallory.way.way_in().unwrap();
    let inside: SocketAddr = inside
        .trim_start_matches("ws://")
        .trim_end_matches('/')
        .parse()
        .unwrap();
    let theirs = Doorkeeper::default();
    let posing = (mallory.tunnels)
        .host(&pond.address, inside, 7, false, &theirs)
        .unwrap();
    let misled = find(&pond, &code(&posing)).unwrap();
    // Everything is passed on, and still: neither in as Bryn, nor as somebody new.
    for key in [BRYN, CASS] {
        let net = misled.enter("Bryn", key);
        assert_eq!(answer(&net).err(), Some(RejectReason::WrongWay));
    }
    assert!(host.names().is_empty());
    assert_eq!(page(&ada).players.len(), known, "nobody new is known");
    // With the real code all is well.
    let bryn = find(&pond, &real).unwrap();
    assert_eq!(answer(&bryn.enter("Bryn", BRYN)).unwrap().welcome.who, me);
}

#[test]
fn another_day_is_the_same_world_with_a_new_code() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let old = code(&line);
    let bryn = find(&pond, &old).unwrap();
    let net = bryn.enter("Bryn", BRYN);
    let first = answer(&net).unwrap().welcome;

    // Stopped as the game does: the server, then the tunnel. The guest hears both.
    let t = Instant::now();
    let closing = hosting::close(None, host.hosted, Some(line)).unwrap();
    closing.join().unwrap();
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    let (removed, why) = end(&net);
    assert!(!removed && !why.contains("127.0.0.1"), "{why}");
    let gone = Instant::now();
    let over = until("a verdict", || {
        online::verdict(removed, Some(&bryn.way.link()), gone.elapsed())
    });
    assert_eq!(over, Over::Closed);
    assert_eq!(find(&pond, &old).err(), Some(Trouble::NoSuchGame));

    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let new = code(&line);
    assert_ne!(new, old);
    let bryn = find(&pond, &new).unwrap();
    let again = answer(&bryn.enter("Bryn", BRYN)).unwrap().welcome;
    assert_eq!((&again.world, again.who), (&first.world, first.who));
    assert_eq!(worlds(&dir), 1);
}

#[test]
fn whoever_is_removed_stays_out() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let old = code(&line);
    let (bryn, cass) = (find(&pond, &old).unwrap(), find(&pond, &old).unwrap());
    let (b, c) = (bryn.enter("Bryn", BRYN), cass.enter("Cass", CASS));
    let id = answer(&b).unwrap().welcome.your_id;
    answer(&c).unwrap();

    let row = host.row(id);
    let control = host.hosted.control();
    let mut done = hosting::remove(control, Some(&line), &host.keeper, &row, true);
    assert_eq!((done.how, done.cuts.len()), (Removal::NewCode, 1));
    let (removed, _) = end(&b);
    assert!(removed, "told why");
    // Still in the tunnel, but the key is refused.
    let back = bryn.enter("Bryn", BRYN);
    assert_eq!(answer(&back).err(), Some(RejectReason::Removed));
    until("the cut", || {
        hosting::cut_due(Some(&line), &mut done.cuts);
        done.cuts.is_empty().then_some(())
    });
    assert_eq!(bryn.ended(), Trouble::Kicked);
    assert_eq!(
        online::verdict(false, Some(&bryn.way.link()), Duration::ZERO),
        Some(Over::Removed)
    );
    // The old code is void, the new one works, and the others have noticed nothing.
    let new = code(&line);
    assert!(new != old && find(&pond, &old).is_err());
    page(&c);
    let other = find(&pond, &new).unwrap();
    assert!(answer(&other.enter("Dee", PlayerKey([4; 32]))).is_ok());
    // Closed: who is in stays, nobody new comes.
    line.set_open(false);
    assert_eq!(find(&pond, &new).err(), Some(Trouble::HostClosed));
    page(&c);
}

/// The question whether to remove somebody stands open for a while: they have come back since then
/// over another tunnel, or are gone.
#[test]
fn a_row_of_a_moment_ago_still_finds_its_player() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let code = code(&line);
    let first = find(&pond, &code).unwrap();
    let net = first.enter("Bryn", BRYN);
    let row = host.row(answer(&net).unwrap().welcome.your_id);
    drop((net, first));
    let second = find(&pond, &code).unwrap();
    let net = second.enter("Bryn", BRYN);
    answer(&net).unwrap();
    let how = host.remove(&line, &row, false);
    assert_eq!(how, Removal::LockedOut);
    assert!(!how.text("Bryn", true).contains("can come back"));
    assert!(end(&net).0, "told why");
    assert_eq!(second.ended(), Trouble::Kicked);
    // The code still works, but not for them: so the host was not told that it would.
    let third = find(&pond, &code).unwrap();
    let refused = answer(&third.enter("Bryn", BRYN)).err();
    assert_eq!(refused, Some(RejectReason::Removed));
    drop(third);

    // Nobody there at that moment: the key is refused all the same.
    let cass = find(&pond, &code).unwrap();
    let net = cass.enter("Cass", CASS);
    let row = host.row(answer(&net).unwrap().welcome.your_id);
    drop((net, cass));
    until("Cass to be gone", || {
        (host.names().is_empty() && line.peers().is_empty()).then_some(())
    });
    assert_eq!(host.remove(&line, &row, false), Removal::KeptOut);
    let back = find(&pond, &code).unwrap();
    let refused = answer(&back.enter("Cass", CASS)).err();
    assert_eq!(refused, Some(RejectReason::Removed));

    // Nor anything to know them by: it is said.
    let row = Row {
        players: Vec::new(),
        ..row
    };
    assert_eq!(host.remove(&line, &row, false), Removal::Nobody);
    let new = host.remove(&line, &row, true);
    assert_eq!(new, Removal::NobodyNewCode);
}

/// *New code* by itself, with nobody to remove: the old one lets nobody in any more, nor does a tunnel
/// made with it that was held ready; who is in stays.
#[test]
fn a_new_code_alone_keeps_who_is_in() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let old = code(&line);
    let (bryn, spare) = (find(&pond, &old).unwrap(), find(&pond, &old).unwrap());
    let b = bryn.enter("Bryn", BRYN);
    answer(&b).unwrap();
    until("two tunnels", || (line.peers().len() == 2).then_some(()));
    let cut = hosting::new_code(host.hosted.control(), Some(&line), &host.keeper).unwrap();
    assert_eq!(cut.len(), 1);
    assert_eq!(spare.ended().on_the_way(), Trouble::CodeChanged);
    let new = code(&line);
    assert!(new != old && find(&pond, &old).is_err());
    page(&b);
    let cass = find(&pond, &new).unwrap();
    assert!(answer(&cass.enter("Cass", CASS)).is_ok());
}

/// Who is removed with a new code holds a second tunnel, to come back with another key.
#[test]
fn a_new_code_leaves_no_tunnel_to_come_back_by() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let old = code(&line);
    let (bryn, spare) = (find(&pond, &old).unwrap(), find(&pond, &old).unwrap());
    let (cass, dee) = (find(&pond, &old).unwrap(), find(&pond, &old).unwrap());
    let (b, c) = (bryn.enter("Bryn", BRYN), cass.enter("Cass", CASS));
    let id = answer(&b).unwrap().welcome.your_id;
    answer(&c).unwrap();
    until("four tunnels", || (line.peers().len() == 4).then_some(()));
    // (Without a new code they stay: anybody could come back anyway.)
    let nobody = Row {
        players: Vec::new(),
        tunnel: None,
        ..host.row(id)
    };
    assert_eq!(host.remove(&line, &nobody, false), Removal::Nobody);
    assert_eq!(line.peers().len(), 4);

    assert_eq!(host.remove(&line, &host.row(id), true), Removal::NewCode);
    assert!(end(&b).0);
    assert_eq!(spare.ended(), Trouble::Kicked);
    assert!(spare.way.way_in().is_none(), "a way back");
    assert_eq!(bryn.ended(), Trouble::Kicked);
    // Dee, a friend, was just on the way in, and reads what to do.
    let why = dee.ended().on_the_way();
    assert_eq!(why, Trouble::CodeChanged);
    assert!(why.text("Ada").contains("Ask for the new one"));
    // Who plays plays on.
    page(&c);
    assert_eq!(host.names(), ["Cass"]);
    let dee = find(&pond, &code(&line)).unwrap();
    assert!(answer(&dee.enter("Dee", PlayerKey([4; 32]))).is_ok());
}

/// A page open in a browser: on the host's computer, and on a guest's, whose tunnel ends there.
/// And another program on the host's computer that is no browser.
#[test]
fn only_the_game_gets_in_from_the_same_computer() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let bryn = find(&pond, &code(&line)).unwrap();
    let (tunnel, _) = bryn.way.way_in().unwrap();
    let rt = runtime();
    for url in [host.hosted.own_url(), tunnel] {
        let mut page = url.as_str().into_client_request().unwrap();
        let origin = "https://a.example".parse().unwrap();
        page.headers_mut().insert("origin", origin);
        let e = rt.block_on(tokio_tungstenite::connect_async(page)).err();
        assert!(e.unwrap().to_string().contains("403"));
        // (The game's own way to connect goes through.)
        let game = rt.block_on(tokio_tungstenite::connect_async(url));
        assert!(game.is_ok());
    }
    let url = host.hosted.own_url();
    let c = NetClient::connect_by_code(
        url.clone(),
        String::new(),
        greeting("Mallory", Some(CASS), Binding::none()),
    );
    assert_eq!(answer(&c).err(), Some(RejectReason::WrongWay), "the code");
    let (hello, key) = greeting("Mallory", Some(CASS), Binding::none())(host.hosted.world());
    let c = NetClient::connect_as(url, hello, key);
    assert_eq!(answer(&c).err(), Some(RejectReason::WrongWay));
    let ada = host.own();
    answer(&ada).unwrap();
    assert_eq!(page(&ada).players.len(), 1);
}

#[test]
fn seats_are_for_players_and_who_comes_back_gets_theirs() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 1);
    let ada = host.own();
    answer(&ada).unwrap();
    let line = host.go_online(&pond);
    let code = code(&line);
    let bryn = find(&pond, &code).unwrap();
    let net = bryn.enter("Bryn", BRYN);
    let me = answer(&net).unwrap().welcome.who;
    let cass = find(&pond, &code).unwrap();
    let full = answer(&cass.enter("Cass", CASS)).err();
    assert_eq!(full, Some(RejectReason::ServerFull));
    // Bryn's game has crashed: the old connection is still there when they come back.
    let again = find(&pond, &code).unwrap();
    let new = again.enter("Bryn", BRYN);
    assert_eq!(answer(&new).unwrap().welcome.who, me);
    end(&net);
    assert_eq!(host.names(), ["Bryn"]);
}

/// Somebody who connects and says nothing does not hold up the end.
#[test]
fn silent_connections_do_not_hold_up_a_stop() {
    let dir = Dir::new();
    let host = Host::new(&dir, 7);
    let _raw = TcpStream::connect(host.hosted.guest_door()).unwrap();
    let rt = runtime();
    let url = format!("ws://{}", host.hosted.guest_door());
    let _ws = rt.block_on(tokio_tungstenite::connect_async(url)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let t = Instant::now();
    assert!(host.hosted.stop().wait(Duration::from_secs(5)));
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
}

/// The Lilypad server takes connections and never answers: quitting waits no longer than it says.
#[test]
fn a_server_that_hangs_does_not_hold_up_quitting() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let key = "a".repeat(52);
    let pond = format!("{}/{key}", l.local_addr().unwrap());
    let held = std::thread::spawn(move || {
        l.set_nonblocking(true).unwrap();
        let (mut all, end) = (Vec::new(), Instant::now() + Duration::from_secs(6));
        while Instant::now() < end {
            if let Ok((s, _)) = l.accept() {
                all.push(s);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        all.len()
    });
    let dir = Dir::new();
    let mut host = Host::new(&dir, 7);
    let ada = host.own();
    answer(&ada).unwrap();
    let door = host.hosted.guest_door();
    let line = host
        .tunnels
        .host(&pond, door, 7, false, &host.keeper)
        .unwrap();
    let way = host.tunnels.join(&pond, "7K3M-QX9D", false).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!((line.line(), line.code()), (Line::Starting, None));
    assert_eq!(way.link(), Link::Connecting);
    // As `Game::online_quit`.
    let t = Instant::now();
    let closing = hosting::close(Some(ada.goodbye()), host.hosted, Some(line));
    hosting::quit(None, closing, Some(way), &mut host.tunnels);
    let most = Duration::from_millis(2500);
    assert!(t.elapsed() < most, "{:?}", t.elapsed());
    assert!(held.join().unwrap() > 0, "it was asked");
}

/// The host quits while one guest's program keeps its connection open and reads nothing: the others
/// hear of it at once all the same, and so does that one's tunnel.
#[test]
fn quitting_says_goodbye_to_a_guest_that_does_not_hang_up() {
    use std::io::Write;
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let code = code(&line);
    let (bryn, stuck) = (find(&pond, &code).unwrap(), find(&pond, &code).unwrap());
    let net = bryn.enter("Bryn", BRYN);
    answer(&net).unwrap();
    let (url, _) = stuck.way.way_in().unwrap();
    let addr = url.trim_start_matches("ws://").trim_end_matches('/');
    let mut open = TcpStream::connect(addr).unwrap();
    write!(
        open,
        "GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    // As `Game::online_quit`.
    let t = Instant::now();
    let closing = hosting::close(None, host.hosted, Some(line));
    hosting::quit(None, closing, None, &mut host.tunnels);
    let took = t.elapsed();
    assert!(took < Duration::from_millis(3700), "{took:?}");
    for friend in [&bryn, &stuck] {
        assert_eq!(friend.ended(), Trouble::HostGone);
    }
    assert!(
        t.elapsed() < took + Duration::from_secs(2),
        "{:?}",
        t.elapsed()
    );
    assert!(!end(&net).0);
    drop(open);
}

/// A server of the first version gives out no new codes, and it is said.
#[test]
fn an_old_lilypad_server_keeps_the_code() {
    let (pond, dir) = (pond_of_old(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let old = code(&line);
    let none = hosting::new_code(host.hosted.control(), Some(&line), &host.keeper);
    assert_eq!(none.err(), Some(Trouble::ServerTooOld));
    assert_eq!(line.code(), Some(old.clone()), "it stays");
    // Closing works with any.
    line.set_open(false);
    assert_eq!(find(&pond, &old).err(), Some(Trouble::HostClosed));
}

#[test]
fn other_versions_and_wrong_codes_are_told_apart() {
    let pond = pond();
    assert_eq!(find(&pond, "7K3M-QX9D").err(), Some(Trouble::NoSuchGame));
    assert_eq!(find(&pond, "7K3M").err(), Some(Trouble::BadCode));
    let theirs = lilypad::Lilypad::new(lilypad::Config {
        server: pond.address.parse().unwrap(),
        game: "coop-action-rpg".into(),
        version: "1".into(),
    })
    .unwrap();
    let target = "127.0.0.1:1".parse().unwrap();
    let hosting = theirs.host(target, Default::default());
    let code = until("a code", || hosting.code()).to_string();
    let t = find(&pond, &code).err().unwrap();
    assert_eq!(t, Trouble::OtherVersion(Some(1)));
    assert!(t.text("").contains("older version"));
    // Away altogether.
    let address = pond.address.clone();
    drop((hosting, theirs, pond));
    let gone = Tunnels::default()
        .join(&address, "7K3M-QX9D", false)
        .unwrap();
    let t = until("the end", || match gone.link() {
        Link::Ended(t) => Some(t),
        _ => None,
    });
    assert_eq!(t, Trouble::Unreachable);
}

#[test]
fn hidden_addresses_go_over_the_server() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let mut tunnels = Tunnels::default();
    let way = tunnels.join(&pond.address, &code(&line), true).unwrap();
    until("the way", || {
        matches!(way.link(), Link::Up { .. }).then_some(())
    });
    let friend = Friend { tunnels, way };
    answer(&friend.enter("Bryn", BRYN)).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let link = friend.way.link();
    assert!(
        matches!(
            link,
            Link::Up {
                route: Route::Relayed,
                ..
            }
        ),
        "{link:?}"
    );
}

/// Hiding is one choice for joining and another for hosting: who hides as a guest is relayed, and then
/// hosts for a friend who reaches them directly, with the same settings and the same tunnels.
#[test]
fn a_guest_who_hides_hosts_as_they_chose_for_that() {
    let mut mine = Settings::default();
    mine.online.hide_joining = true;
    let mine = Settings::from_json(&mine.merge_into_json("{}")).online;
    let (pond, ada, bryn) = (pond(), Dir::new(), Dir::new());
    let mut host = Host::new(&ada, 7);
    let line = host.go_online(&pond);
    let mut tunnels = Tunnels::default();
    let hide = mine.hide_joining;
    let way = tunnels.join(&pond.address, &code(&line), hide).unwrap();
    stays_relayed(&way);

    let mut own = Host::new(&bryn, 7);
    own.tunnels = tunnels;
    let door = own.hosted.guest_door();
    let hide = mine.hide_hosting;
    let line = own.tunnels.host(&pond.address, door, 7, hide, &own.keeper);
    let line = line.unwrap();
    let friend = find(&pond, &code(&line)).unwrap();
    until("the direct way", || match friend.way.link() {
        Link::Up { route, .. } => (route == Route::Direct).then_some(()),
        l => panic!("{l:?}"),
    });
    drop(way);
}

/// A host who hides covers the guests, who chose nothing: their games hear of it before they connect,
/// also when they come again. What they chose for themselves is asked for as ever elsewhere.
#[test]
fn a_host_who_hides_hides_everyone() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let door = host.hosted.guest_door();
    let line = host
        .tunnels
        .host(&pond.address, door, 7, true, &host.keeper);
    let line = line.unwrap();
    for _ in 0..2 {
        let friend = find(&pond, &code(&line)).unwrap();
        assert_eq!(friend.way.host_hides(), Some(true));
        answer(&friend.enter("Bryn", BRYN)).unwrap();
        stays_relayed(&friend.way);
    }
    let friend = find(&pond, &code(&line)).unwrap();
    drop(line);
    assert_eq!(friend.ended(), Trouble::HostGone);
    assert_eq!(friend.way.host_hides(), Some(true), "for the next try");

    let line = host.go_online(&pond);
    let friend = find(&pond, &code(&line)).unwrap();
    assert_eq!(friend.way.host_hides(), Some(false));
}

/// An online server that can't tell the guests: a host who hides gets no code there, and reads why;
/// without hiding it works.
#[test]
fn an_old_lilypad_server_has_no_hiding_hosts() {
    let (pond, dir) = (pond_of_old(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let door = host.hosted.guest_door();
    let line = host
        .tunnels
        .host(&pond.address, door, 7, true, &host.keeper);
    let line = line.unwrap();
    until("the reason", || {
        (line.line() == Line::Retrying(Trouble::CantHide)).then_some(())
    });
    assert_eq!(line.code(), None);
    drop(line);
    let line = host.go_online(&pond);
    assert!(find(&pond, &code(&line)).is_ok());
}

/// A way that could be direct is so within a moment.
fn stays_relayed(way: &Joining) {
    until("the way", || {
        matches!(way.link(), Link::Up { .. }).then_some(())
    });
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        let link = way.link();
        assert!(
            matches!(
                link,
                Link::Up {
                    route: Route::Relayed,
                    ..
                }
            ),
            "{link:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ---- The question which world is here, without a tunnel ----

/// A server with many worlds: one has to be named, and nothing is said before.
#[test]
fn a_server_with_many_worlds_wants_a_name() {
    let rt = runtime();
    let addr = rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(coop_server::serve(l, std::future::pending()));
        addr
    });
    let ask = |named: &str| {
        let greet = greeting("Bryn", Some(BRYN), Binding::none());
        NetClient::connect_by_code(format!("ws://{addr}/"), named.into(), greet)
    };
    let c = ask("");
    let (mut all, end) = (Vec::new(), Instant::now() + LONG);
    while !matches!(all.last(), Some(NetEvent::Disconnected(_))) && Instant::now() < end {
        all.extend(c.poll());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        matches!(&all[0], NetEvent::TheWorld { code, host, .. } if code.is_empty() && host.is_empty())
    );
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(answer(&ask("moth")).unwrap().welcome.world, "moth");
    // It has not told that name itself, whatever it looks like: a hosted world that has moved here.
    // (So its key is remembered.)
    let moved = "h-0123456789abcdefghij";
    let c = ask(moved);
    let only = until("the world", || told(&c));
    assert_eq!(only, (moved.into(), false));
}

fn told(c: &NetClient) -> Option<(String, bool)> {
    c.poll().into_iter().find_map(|ev| match ev {
        NetEvent::TheWorld { code, only, .. } => Some((code, only)),
        _ => None,
    })
}

/// A password goes to the world it was typed with, not to whoever answers to the next code.
#[test]
fn a_password_is_not_told_to_another_world() {
    // Says that it has only `h-..`, and hands on the password in the `Hello`.
    let theirs = "h-0123456789abcdefghij";
    let ask = |named: &str| {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", l.local_addr().unwrap());
        let (tell, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            runtime().block_on(async move {
                l.set_nonblocking(true).unwrap();
                let l = tokio::net::TcpListener::from_std(l).unwrap();
                let (s, _) = l.accept().await.unwrap();
                let mut ws = tokio_tungstenite::accept_async(s).await.unwrap();
                ws.next().await;
                let world = ServerMsg::TheWorld {
                    code: theirs.into(),
                    host: "Eve".into(),
                };
                ws.send(Message::Binary(encode(&world).unwrap().into()))
                    .await
                    .unwrap();
                let hello = ws.next().await.unwrap().unwrap().into_data();
                if let Ok(ClientMsg::Hello { who, world, .. }) = decode(&hello) {
                    tell.send((world, who.password.0)).unwrap();
                }
            });
        });
        let hello = greeting("Bryn", None, Binding::none());
        let greet: Greeting = Box::new(move |code| {
            let (mut hello, key) = hello(code);
            if let ClientMsg::Hello { who, .. } = &mut hello {
                who.password = WorldPassword("hush".into());
            }
            (hello, key)
        });
        let c = NetClient::connect_by_code(url, named.into(), greet);
        assert_eq!(until("the world", || told(&c)), (theirs.into(), true));
        heard.recv_timeout(LONG).expect("a hello")
    };
    assert_eq!(ask("amber-moth"), (theirs.into(), String::new()));
    // For that very world (a Reconnect), or for whichever is there.
    assert_eq!(ask(theirs), (theirs.into(), "hush".into()));
    assert_eq!(ask(""), (theirs.into(), "hush".into()));
}

/// A quiet world is not a silent host.
#[test]
fn a_silent_host_is_noticed_and_a_quiet_one_is_not() {
    let (pond, dir) = (pond(), Dir::new());
    let mut host = Host::new(&dir, 7);
    let line = host.go_online(&pond);
    let bryn = find(&pond, &code(&line)).unwrap();
    let c = bryn.enter("Bryn", BRYN);
    assert_eq!(answer(&c).unwrap().host, "Ada");
    let mut most = Duration::ZERO;
    for _ in 0..80 {
        most = most.max(c.unheard().unwrap());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(most < online::SILENT, "{most:?}");

    // One that lets nothing through after its answer.
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        let rt = runtime();
        rt.block_on(async move {
            l.set_nonblocking(true).unwrap();
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            let (s, _) = l.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(s).await.unwrap();
            ws.next().await;
            let world = ServerMsg::TheWorld {
                code: "x".into(),
                host: " \u{1b}[31mEve\n".into(),
            };
            ws.send(Message::Binary(encode(&world).unwrap().into()))
                .await
                .unwrap();
            ws.next().await;
            tokio::time::sleep(LONG).await;
        });
    });
    let c = NetClient::connect_by_code(url, String::new(), greeting("Bryn", None, Binding::none()));
    let host = until("the world", || {
        c.poll().into_iter().find_map(|ev| match ev {
            NetEvent::TheWorld { host, .. } => Some(host),
            _ => None,
        })
    });
    assert_eq!(host, normalize_player_name(" \u{1b}[31mEve\n"), "tidied");
    let silence = until("the silence", || {
        online::silence("Eve", c.unheard().unwrap())
    });
    assert_eq!(silence, "No answer from Eve's computer...");
}

/// The address of a tunnel is in no reason that is logged.
#[test]
fn the_address_of_a_tunnel_is_not_in_the_log() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}/", l.local_addr().unwrap());
    drop(l);
    let c = NetClient::connect_by_code(url, String::new(), greeting("Bryn", None, Binding::none()));
    let (_, why) = end(&c);
    assert!(
        why.starts_with("connect to the friend's game failed"),
        "{why}"
    );
    let text = coop_client::net::code_failure(&why, "Ada");
    assert!(
        !why.contains("127.0.0.1") && text.starts_with("Ada closed"),
        "{text}"
    );
}

/// Nor that of our own server.
#[test]
fn the_address_of_our_own_server_is_not_in_the_log() {
    let dir = Dir::new();
    let host = Host::new(&dir, 7);
    let (hello, key) = greeting("Ada", Some(ADA), host.hosted.own_way())(host.hosted.world());
    let url = host.hosted.own_url();
    assert!(host.hosted.stop().wait(Duration::from_secs(5)));
    let (_, why) = end(&NetClient::connect_as(url, hello, key));
    assert!(why.starts_with("connect to our own server failed"), "{why}");
    assert!(!why.contains("127.0.0.1"), "{why}");
}

// ---- A Lilypad server of the first version ----

/// The one of today behind something that takes its word for "I can give out new codes" out of its
/// answers, and out of the requests what a server before 0.1.5 does not know (so that the signature is
/// wrong for it): all that tells them apart.
fn pond_of_old() -> Pond {
    use tokio_rustls::{TlsAcceptor, rustls};
    let (rt, dir) = (runtime(), Dir::new());
    let mut config = lilypad_server::Config::new(
        "127.0.0.1:0".parse().unwrap(),
        lilypad::identity(&dir.0.join("key")).unwrap(),
    );
    config.tls = lilypad_server::Tls::BehindProxy;
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap();
    let names = vec!["lilypad.invalid".to_owned()];
    let cert = rcgen::CertificateParams::new(names)
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let der = rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der());
    #[allow(deprecated)]
    let ring = rustls::crypto::ring::default_provider();
    let tls = rustls::ServerConfig::builder_with_provider(ring.into())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.der().clone()], der.into())
        .unwrap();
    let addr = rt.block_on(async {
        let mut server = None;
        for _ in 0..20 {
            if server.is_none() {
                server = lilypad_server::Server::start(config.clone()).await.ok();
            }
        }
        let server = server.expect("a free port");
        let front = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = front.local_addr().unwrap();
        let tls = TlsAcceptor::from(std::sync::Arc::new(tls));
        tokio::spawn(async move {
            while let Ok((s, _)) = front.accept().await {
                let (tls, to) = (tls.clone(), server.local_addr());
                tokio::spawn(async move {
                    let s = tls.accept(s).await?;
                    let inner = tokio::net::TcpStream::connect(to).await?;
                    let (from_client, to_client) = tokio::io::split(s);
                    let (from_server, to_server) = inner.into_split();
                    tokio::try_join!(
                        pass_on(from_client, to_server, false),
                        pass_on(from_server, to_client, true)
                    )
                });
            }
        });
        addr
    });
    Pond {
        address: format!("{addr}/{}", base32(key.public_key_raw())),
        _server: None,
        _rt: rt,
    }
}

async fn pass_on(
    mut from: impl tokio::io::AsyncRead + Unpin,
    mut to: impl tokio::io::AsyncWrite + Unpin,
    answers: bool,
) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // (Of the same length; what nobody knows is skipped.)
    let (word, other): (&[u8], &[u8]) = match answers {
        true => (b"\"renews\"", b"\"xxxxxx\""),
        false => (b"\"relay_only\"", b"\"xxxxxxxxxx\""),
    };
    let mut buf = vec![0; 32 * 1024];
    loop {
        let n = from.read(&mut buf).await?;
        if n == 0 {
            return to.shutdown().await;
        }
        if let Some(i) = buf[..n].windows(word.len()).position(|w| w == word) {
            buf[i..i + word.len()].copy_from_slice(other);
        }
        to.write_all(&buf[..n]).await?;
        to.flush().await?;
    }
}

/// As the key stands in the address of a Lilypad server.
fn base32(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let letter = |n: u32| char::from(LETTERS[(n & 31) as usize]);
    let mut out = String::new();
    let (mut word, mut bits) = (0u32, 0);
    for b in bytes {
        (word, bits) = (word << 8 | u32::from(*b), bits + 8);
        while bits >= 5 {
            bits -= 5;
            out.push(letter(word >> bits));
        }
    }
    if bits > 0 {
        out.push(letter(word << (5 - bits)));
    }
    out
}
