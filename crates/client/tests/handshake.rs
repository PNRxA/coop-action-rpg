//! The game's own network client and a real server, with somebody hostile in between
//! (`coop_protocol::secure`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_client::net::{NetClient, NetEvent, join_failure};
use coop_protocol::secure::{Asking, HostProof, TAG};
use coop_protocol::*;
use coop_server::store::{Config, Store};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, connect_async, tungstenite::Message};

const MASTER: PlayerKey = PlayerKey([1; 32]);

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let d = std::env::temp_dir().join(format!("coop-hand-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        Self(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// An honest server that keeps its worlds; its address.
async fn honest(dir: &Dir) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let store = Store::open(Config::new(&dir.0)).unwrap();
    tokio::spawn(coop_server::serve_stored(
        l,
        std::future::pending(),
        Default::default(),
        Some(store),
    ));
    addr
}

fn hello(key: PlayerKey, name: &str, password: &str) -> ClientMsg {
    ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: name.into(),
        world: "home".into(),
        appearance: Appearance::default(),
        who: Identity {
            key: Some(key.for_world("home").public()),
            character: 5,
            password: WorldPassword(password.into()),
            ..Default::default()
        },
    }
}

fn join(addr: &str, key: PlayerKey) -> NetClient {
    let hello = hello(key, "Victim", "");
    NetClient::connect_as(addr.to_owned(), hello, Some(key.for_world("home")))
}

/// The next events until `f` makes something of one, or the connection has ended.
async fn until<T>(c: &NetClient, mut f: impl FnMut(&ServerMsg) -> Option<T>) -> Result<T, String> {
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        for ev in c.poll() {
            match ev {
                NetEvent::Message(m) => {
                    if let Some(v) = f(&m) {
                        return Ok(v);
                    }
                }
                NetEvent::Disconnected(why) => return Err(why),
                NetEvent::Clock { .. } | NetEvent::TheWorld { .. } => {}
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("nothing came");
}

async fn welcome(c: &NetClient) -> Result<Welcome, String> {
    until(c, |m| match m {
        ServerMsg::Welcome(w) => Some(w.clone()),
        ServerMsg::Rejected(r) => panic!("{r:?}"),
        _ => None,
    })
    .await
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    ToServer,
    ToClient,
}

/// What to pass on instead of this frame, the `n`th (from 0) on its way.
type Tamper = Arc<dyn Fn(Way, usize, Vec<u8>) -> Vec<Vec<u8>> + Send + Sync>;

/// A host in the middle: whoever joins it is led on to `server`. Its address.
async fn relay(server: String, tamper: Tamper) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            let (server, tamper) = (server.clone(), tamper.clone());
            tokio::spawn(async move {
                let (mut to_client, mut from_client) = accept_async(s).await.unwrap().split();
                let (ws, _) = connect_async(format!("ws://{server}")).await.unwrap();
                let (mut to_server, mut from_server) = ws.split();
                let (mut up, mut down) = (0, 0);
                loop {
                    let (way, m) = tokio::select! {
                        m = from_client.next() => (Way::ToServer, m),
                        m = from_server.next() => (Way::ToClient, m),
                    };
                    let Some(Ok(m)) = m else { break };
                    let Message::Binary(b) = m else { continue };
                    let n = match way {
                        Way::ToServer => &mut up,
                        Way::ToClient => &mut down,
                    };
                    for f in tamper(way, *n, b.to_vec()) {
                        let f = Message::Binary(f.into());
                        let sent = match way {
                            Way::ToServer => to_server.send(f).await,
                            Way::ToClient => to_client.send(f).await,
                        };
                        if sent.is_err() {
                            return;
                        }
                    }
                    *n += 1;
                }
                to_client.close().await.ok();
                to_server.close().await.ok();
            });
        }
    });
    addr
}

fn enter(c: &NetClient, zone: &str) {
    c.send(ClientMsg::SetZone {
        zone: zone.into(),
        visitor: Default::default(),
    });
}

/// `Ok` once the server has answered from `zone`.
async fn entered(c: &NetClient, zone: &str) -> Result<(), String> {
    until(c, |m| {
        matches!(m, ServerMsg::ZoneWelcome(z) if z.zone == zone).then_some(())
    })
    .await
}

#[tokio::test]
async fn a_relay_that_changes_nothing_is_only_a_detour() {
    let dir = Dir::new("detour");
    let server = honest(&dir).await;
    let direct = welcome(&join(&server, MASTER)).await.unwrap();
    let detour = relay(server, Arc::new(|_, _, f| vec![f])).await;
    let c = join(&detour, MASTER);
    let w = welcome(&c).await.unwrap();
    assert_eq!(w.who, direct.who);
    let keys = |w: &Welcome| {
        let p = w.proof.as_deref().expect("proven");
        (p.server.key, p.world.unwrap().key)
    };
    assert_eq!(keys(&w), keys(&direct), "it is that server's world");
    enter(&c, "cave");
    entered(&c, "cave").await.unwrap();
}

/// A host leads its guest's `Hello` on to another server, to be let in there as them: with a word
/// of it changed, or with keys for the connection of its own.
#[tokio::test]
async fn a_host_is_not_let_in_elsewhere_as_its_guest() {
    let dir = Dir::new("relay");
    let server = honest(&dir).await;
    // The victim's own world, and the victim is in it.
    let home = join(&server, MASTER);
    let me = welcome(&home).await.unwrap();

    type Change = fn(&mut String, &mut Identity);
    let changes: [(&str, Change); 7] = [
        ("password", |_, w| {
            w.password = WorldPassword("stolen".into())
        }),
        ("character", |_, w| w.character += 1),
        ("name", |n, _| n.push('x')),
        ("binding", |_, w| {
            // (Refused before any signature.)
            w.binding.kind = Binding::JOIN_CODE;
        }),
        ("no key", |_, w| w.session = [0; 32]),
        ("own key", |_, w| w.session = [9; 32]),
        ("nothing, but its own Prove", |_, _| {}),
    ];
    for (what, change) in changes {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let tap = heard.clone();
        let tamper: Tamper = Arc::new(move |way, n, f| match (way, n) {
            (Way::ToServer, 0) => {
                let ClientMsg::Hello {
                    version,
                    mut name,
                    world,
                    appearance,
                    mut who,
                } = decode(&f).unwrap()
                else {
                    panic!("not a hello");
                };
                change(&mut name, &mut who);
                let hello = ClientMsg::Hello {
                    version,
                    name,
                    world,
                    appearance,
                    who,
                };
                vec![encode(&hello).unwrap()]
            }
            (Way::ToClient, 0) if what.starts_with("nothing") => {
                tap.lock().unwrap().push(f);
                vec![Asking::new().unwrap().prove().to_vec()]
            }
            (Way::ToClient, _) => {
                tap.lock().unwrap().push(f.clone());
                vec![f]
            }
            _ => vec![f],
        });
        let evil = relay(server.clone(), tamper).await;
        let victim = join(&evil, MASTER);
        let end = until(&victim, |m| match m {
            ServerMsg::Welcome(_) => panic!("{what}: welcomed"),
            ServerMsg::Rejected(_) => Some(()),
            _ => None,
        })
        .await;
        // (A refusal with a tag for another's keys can't be read: the connection just ends.)
        assert!(end.is_ok() || end.is_err_and(|e| e.contains("clos")));
        let heard = heard.lock().unwrap();
        assert!(!heard.is_empty(), "{what}: the server did answer");
        for (i, f) in heard.iter().enumerate() {
            // All the server ever says to the host in the middle is no (plain, or with a tag).
            let said = decode::<ServerMsg>(f).ok();
            let said = said.or_else(|| decode(&f[..f.len().checked_sub(TAG)?]).ok());
            let no = matches!(said, Some(ServerMsg::Rejected(_)));
            let asked = i == 0 && matches!(said, Some(ServerMsg::Prove { .. }));
            assert!(no || asked && heard.len() > 1, "{what}: {said:?}");
        }
    }
    // The victim at home was not thrown out (that is what the same character joining does).
    home.send(ClientMsg::AskWorld);
    let page = until(&home, |m| match m {
        ServerMsg::WorldPage(p) => Some(p.clone()),
        _ => None,
    })
    .await
    .unwrap();
    assert_eq!(page.players.len(), 1);
    assert_eq!(page.players[0].who, me.who);
    assert!(!page.locked);
}

/// After the handshake: one frame altered, added, repeated, held back or overtaken by the next,
/// in either direction, and the connection is over before anything of it counts.
#[tokio::test]
async fn whatever_is_done_to_a_frame_ends_the_connection() {
    let dir = Dir::new("tamper");
    let server = honest(&dir).await;
    // Frame 2 of either direction: the first is the handshake's, or the welcome.
    for way in [Way::ToServer, Way::ToClient] {
        for what in ["altered", "added", "repeated", "left out", "swapped"] {
            let kept = Mutex::new(None::<Vec<u8>>);
            let tamper: Tamper = Arc::new(move |w, n, mut f| {
                if w != way {
                    return vec![f];
                }
                match (what, n) {
                    ("altered", 2) => {
                        f[0] ^= 1;
                        vec![f]
                    }
                    ("added", 2) => vec![encode(&ClientMsg::Leave).unwrap(), f],
                    ("repeated", 2) => vec![f.clone(), f],
                    ("left out", 2) => vec![],
                    ("swapped", 2) => {
                        *kept.lock().unwrap() = Some(f);
                        vec![]
                    }
                    ("swapped", 3) => vec![f, kept.lock().unwrap().take().unwrap()],
                    _ => vec![f],
                }
            });
            let evil = relay(server.clone(), tamper).await;
            let c = join(&evil, PlayerKey([2; 32]));
            welcome(&c).await.unwrap();
            for z in ["one", "two", "three", "four"] {
                enter(&c, z);
            }
            let end = entered(&c, "four").await;
            assert!(end.is_err(), "{what} {way:?}: went on");
        }
    }
}

/// A `Hello` with the key taken out of it: the server would let nobody in particular in, without
/// tags, and whoever did it could say and change what they like. The client doesn't go along.
#[tokio::test]
async fn a_hello_robbed_of_its_key_leads_nowhere() {
    let dir = Dir::new("strip");
    let server = honest(&dir).await;
    let friend = join(&server, PlayerKey([2; 32]));
    welcome(&friend).await.unwrap();
    let evil = relay(
        server.clone(),
        Arc::new(|way, n, f| match (way, n) {
            (Way::ToServer, 0) => {
                let ClientMsg::Hello {
                    version,
                    name,
                    world,
                    appearance,
                    mut who,
                } = decode(&f).unwrap()
                else {
                    panic!("not a hello");
                };
                (who.key, who.session) = (None, [0; 32]);
                let hello = ClientMsg::Hello {
                    version,
                    name,
                    world,
                    appearance,
                    who,
                };
                vec![encode(&hello).unwrap()]
            }
            _ => vec![f],
        }),
    )
    .await;
    let victim = join(&evil, MASTER);
    victim.send(ClientMsg::Event(GameEvent::Chat {
        text: "never heard".into(),
    }));
    let why = until(&victim, |m| panic!("{m:?} was believed") as Option<()>)
        .await
        .unwrap_err();
    let text = join_failure(&why, &evil);
    assert!(text.contains("did not check who you are"), "{text}");
    // Nobody heard anything of them but that somebody came and went.
    friend.send(ClientMsg::AskWorld);
    until(&friend, |m| match m {
        ServerMsg::Event { .. } => panic!("{m:?}"),
        ServerMsg::WorldPage(_) => Some(()),
        _ => None,
    })
    .await
    .unwrap();
}

/// The founder types `code#password` for another server, which leads them on to their own world:
/// that doesn't lock it. They can do so themselves.
#[tokio::test]
async fn a_password_typed_elsewhere_locks_nothing() {
    let dir = Dir::new("plant");
    let server = honest(&dir).await;
    let join_with = |addr: &str, key: PlayerKey, password: &str| {
        let hello = hello(key, "P", password);
        NetClient::connect_as(addr.to_owned(), hello, Some(key.for_world("home")))
    };
    welcome(&join_with(&server, MASTER, "")).await.unwrap();
    let evil = relay(server.clone(), Arc::new(|_, _, f| vec![f])).await;
    let founder = join_with(&evil, MASTER, "apw");
    welcome(&founder).await.unwrap();
    let page = async |c: &NetClient| {
        until(c, |m| match m {
            ServerMsg::WorldPage(p) => Some((p.locked, p.founder)),
            _ => None,
        })
        .await
        .unwrap()
    };
    founder.send(ClientMsg::AskWorld);
    assert_eq!(page(&founder).await, (false, true));
    let friend = join_with(&server, PlayerKey([3; 32]), "");
    welcome(&friend).await.unwrap();
    // Not theirs to lock.
    let lock = |p: &str| ClientMsg::LockWorld {
        password: WorldPassword(p.into()),
    };
    friend.send(lock("mine"));
    assert_eq!(page(&friend).await, (false, false));
    // The founder: not with nothing or with too much, then once.
    for (typed, locked) in [("", false), (&*"x".repeat(65), false), ("hush", true)] {
        founder.send(lock(typed));
        assert_eq!(page(&founder).await, (locked, true), "{typed}");
    }
    founder.send(lock("another"));
    assert_eq!(page(&founder).await, (true, true));
    drop((founder, friend));
    for (password, gets_in) in [("", false), ("another", false), ("hush", true)] {
        let c = join_with(&server, PlayerKey([3; 32]), password);
        let said = until(&c, |m| match m {
            ServerMsg::Welcome(_) => Some(true),
            ServerMsg::Rejected(RejectReason::Password { .. }) => Some(false),
            _ => None,
        });
        assert_eq!(said.await, Ok(gets_in), "{password}");
    }
}

/// A server that signs something else has proven nothing, whatever it claims to be; one that
/// doesn't even ask who we are isn't joined.
#[tokio::test]
async fn a_server_that_proves_nothing_is_not_believed() {
    let dir = Dir::new("claim");
    let server = honest(&dir).await;
    let real = welcome(&join(&server, MASTER)).await.unwrap();
    let proof: HostProof = *real.proof.clone().unwrap();
    for asks in [false, true] {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let mut claim = real.clone();
        claim.proof = Some(Box::new(proof));
        tokio::spawn(async move {
            let mut ws = accept_async(l.accept().await.unwrap().0).await.unwrap();
            let Some(Ok(Message::Binary(hello))) = ws.next().await else {
                panic!("no hello");
            };
            let mut b = encode(&ServerMsg::Welcome(claim)).unwrap();
            if asks {
                let asking = Asking::new().unwrap();
                let prove = asking.prove().to_vec();
                ws.send(Message::Binary(prove.into())).await.unwrap();
                ws.next().await;
                let Ok(ClientMsg::Hello { who, .. }) = decode(&hello) else {
                    panic!("no hello");
                };
                b = asking.agree(&hello, &who.session).unwrap().seal.seal(&b);
            }
            ws.send(Message::Binary(b.into())).await.unwrap();
            while let Some(Ok(_)) = ws.next().await {}
        });
        let c = join(&addr, MASTER);
        let w = welcome(&c).await;
        if !asks {
            assert!(w.is_err(), "welcomed without a question");
            continue;
        }
        let w = w.unwrap();
        assert_eq!(w.store.world_id, real.store.world_id, "it can say that");
        assert_eq!(w.proof, None, "but not that it is");
    }
}
