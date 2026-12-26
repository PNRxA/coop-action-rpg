//! Worlds, characters and a player's key as the versions before wrote them (v23, v24:
//! `fixtures/worlds/`, made by `make_fixture.rs.txt` there with the code of those versions): the
//! player is known, and nothing of what was on its way is lost or doubled.
//!
//! Ann had 1000 coins and 3 tonics. She laid 10 coins into the chest and heard it. Bea sent her
//! 100, 200 and 300 coins: the first are in her save and the server doesn't know, the second were
//! fetched and she never heard, the third lie there. She laid the tonics and 7 coins into the
//! chest and never heard; 9 more, and it never was sent; and 3 into another world's.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coop_client::logic::character::Character;
use coop_client::logic::custody::{self, Here, Receive};
use coop_client::logic::identity::{self, Found};
use coop_client::logic::items::RED_TONIC;
use coop_client::net::{NetClient, NetEvent};
use coop_protocol::*;
use coop_server::store::{Config, Store};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let to = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

struct Server {
    addr: String,
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<()>,
}

impl Server {
    async fn start(data: &Path) -> Self {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let (stop, rx) = tokio::sync::oneshot::channel();
        let store = Store::open(Config::new(data)).unwrap();
        let task = tokio::spawn(async move {
            let stopped = async {
                rx.await.ok();
            };
            coop_server::serve_stored(l, stopped, Default::default(), Some(store))
                .await
                .unwrap();
        });
        Self { addr, stop, task }
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.task.await.unwrap();
    }
}

/// Joins and does what the game does with what comes (`nodes/game/custody.rs`), fetching what
/// lies there, until all has been quiet for a moment. Returns the welcome, the custody's view of
/// it and what is in the chest.
async fn visit(addr: &str, key: PlayerKey, c: &mut Character) -> (Welcome, Here, Vec<Held>) {
    let k = key.for_world("home");
    let hello = ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: "Ann".into(),
        world: "home".into(),
        appearance: Appearance::default(),
        who: Identity {
            key: Some(k.public()),
            character: c.coop.id,
            ..Default::default()
        },
    };
    let net = NetClient::connect_as(addr.into(), hello, Some(k));
    let mut joined = None;
    let mut chest = Vec::new();
    let mut quiet = Instant::now();
    while quiet.elapsed() < Duration::from_millis(500) {
        for ev in net.poll() {
            quiet = Instant::now();
            let msg = match ev {
                NetEvent::Message(m) => m,
                NetEvent::Clock { .. } | NetEvent::TheWorld { .. } => continue,
                NetEvent::Disconnected(why) => panic!("{why}"),
            };
            if let ServerMsg::Welcome(w) = msg {
                let (here, unproven) = Here::new(w.store, w.proof.as_deref(), true);
                assert!(!unproven);
                custody::bind(c, &here, "home");
                assert_eq!(custody::abandon_lost(c, &here, "home"), 0);
                for r in custody::unanswered(c, &here) {
                    net.send(ClientMsg::Store(r));
                }
                let ids = custody::unforgotten(c, &here);
                net.send(ClientMsg::StoreConfirm { ids });
                net.send(ClientMsg::StoreLook {
                    place: Place::Shared("chest".into()),
                    watch: true,
                });
                joined = Some((w, here));
                continue;
            }
            let Some((w, here)) = &joined else {
                panic!("{msg:?} before the welcome");
            };
            match msg {
                ServerMsg::StoreAnswer { id, answer } => {
                    assert_eq!(answer, StoreAnswer::Done, "{id}");
                    custody::on_answer(c, here, id, &answer);
                }
                ServerMsg::Delivery(d) => {
                    assert_ne!(custody::receive(c, here, &d), Receive::NoRoom);
                    net.send(ClientMsg::StoreConfirm { ids: vec![d.id] });
                }
                ServerMsg::DeliveriesDone { ids } => custody::forget(c, here, &ids),
                ServerMsg::Shelf { place, held } if place == Place::Player(w.who) => {
                    if let custody::Fetch::Take(held) = custody::next_parcel(c, here, &held, false)
                    {
                        let op = StoreOp::Take { from: place, held };
                        let id = identity::random_id();
                        let r = custody::ask(c, here, "home", id, &[], 0, op, 2);
                        net.send(ClientMsg::Store(r.unwrap()));
                    }
                }
                ServerMsg::Shelf { held, .. } => chest = held,
                _ => {}
            }
            // (As from the disk, every time.)
            *c = Character::from_json(&c.to_json()).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (w, here) = joined.expect("welcomed");
    (w, here, chest)
}

#[tokio::test]
async fn what_v23_and_v24_left_goes_on() {
    for v in ["v23", "v24"] {
        let made = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/worlds/{v}"));
        let dir: PathBuf =
            std::env::temp_dir().join(format!("coop-old-{v}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        copy_dir(&made, &dir);
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
        let core = "data/worlds/w-home/core.json";
        assert!(!read(core).contains("\"key\"") && !read("data/server.json").contains("secret"));
        assert!(!read("character.json").contains("world_key"), "{v}");
        let old: serde_json::Value = serde_json::from_str(&read(core)).unwrap();

        let (key, found) = identity::load_or_make(&dir.join("player_key.json")).unwrap();
        assert_eq!(found, Found::Kept, "{v}");
        let mut c = Character::from_json(&read("character.json")).unwrap();
        // (The character's version stays: the game that wrote this still opens it.)
        assert_eq!(
            Character::save_version_of(&c.to_json()),
            Character::save_version_of(&read("character.json"))
        );
        assert_eq!(
            (c.coop.custody.open.len(), c.coop.custody.saved.len()),
            (4, 1)
        );
        assert_eq!(c.coins, 1000 - 10 + 100 - 7 - 9 - 3, "{v}");

        let s = Server::start(&dir.join("data")).await;
        let (w, here, chest) = visit(&s.addr, key, &mut c).await;
        let me = w.who.to_string();
        assert_eq!(old["data"]["players"][&me]["name"], "Ann", "{v}: known");
        assert_eq!(old["data"]["world_id"], w.store.world_id, "{v}");
        let settled = |c: &Character, chest: &[Held]| {
            assert_eq!(c.coins, 1000 - 10 + 600 - 7 - 9 - 3, "{v}");
            assert_eq!(c.bag.count_of(RED_TONIC), 0, "{v}");
            let mut coins: Vec<_> = chest.iter().map(|h| h.goods.coins).collect();
            coins.sort_unstable();
            assert_eq!(coins, [7, 9, 10], "{v}: each once");
            let things = chest.iter().flat_map(|h| custody::unpack(&h.goods));
            assert_eq!(things.map(|i| i.count).sum::<u16>(), 3, "{v}");
            // What is for the other world waits for it, as it was.
            let open = &c.coop.custody.open;
            assert_eq!((open.len(), open[0].req.id, open[0].world), (1, 4001, 4242));
            assert_eq!(open[0].world_key, None);
            assert!(c.coop.custody.saved.is_empty(), "{v}");
        };
        settled(&c, &chest);
        s.stop().await;
        // (An older server that finds these says that they are from a newer one, and leaves them.)
        for f in [core, "data/server.json"] {
            assert!(read(f).starts_with("{\"format\":2,"), "{v}: {f}");
        }
        // It has its key now, and keeps it; a restart changes nothing more.
        assert!(read(core).contains("\"key\"") && read("data/server.json").contains("secret"));
        let props = "data/worlds/w-home/zones/z-hub.json";
        assert!(read(props).contains("hub/lever0"), "{v}");
        let s = Server::start(&dir.join("data")).await;
        let (_, again, chest) = visit(&s.addr, key, &mut c).await;
        assert_eq!(again, here, "{v}");
        settled(&c, &chest);
        s.stop().await;

        // The old copy put back into the same data folder: the same key again.
        std::fs::remove_dir_all(dir.join("data/worlds")).unwrap();
        copy_dir(&made.join("data/worlds"), &dir.join("data/worlds"));
        let s = Server::start(&dir.join("data")).await;
        assert_eq!(
            visit(&s.addr, key, &mut c).await.1.proven,
            here.proven,
            "{v}"
        );
        s.stop().await;
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Every field of `old` is in `new` too, and says the same. (New ones may stand beside them.)
fn all_there(at: &str, old: &serde_json::Value, new: &serde_json::Value) {
    use serde_json::Value::{Array, Object};
    match (old, new) {
        (Object(o), Object(n)) => {
            for (k, v) in o {
                let new = n.get(k).unwrap_or_else(|| panic!("{at}/{k} is lost"));
                all_there(&format!("{at}/{k}"), v, new);
            }
        }
        (Array(o), Array(n)) => {
            assert_eq!(o.len(), n.len(), "{at}");
            for (i, (o, n)) in o.iter().zip(n).enumerate() {
                all_there(&format!("{at}/{i}"), o, n);
            }
        }
        _ => assert_eq!(old, new, "{at}"),
    }
}

/// Characters as the released games saved them (`fixtures/characters/`): level 31, a full set, coins, quests
/// under way and done. Loaded and saved again, nothing in them is lost or another.
#[test]
fn characters_of_the_released_versions_load_whole() {
    for v in ["v0.2.0", "v0.3.0"] {
        let file = format!("tests/fixtures/characters/{v}.json");
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let text = std::fs::read_to_string(path).unwrap();
        let c = Character::from_json(&text).unwrap();
        assert_eq!((c.name.as_str(), c.coins), ("Ada", 4321), "{v}");
        assert_eq!(c.bag.count_of(RED_TONIC), 7, "{v}");
        assert!(c.quests.is_active("shardcrown"), "{v}");
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut new: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        // (A set that grows: loading, in those versions too, adds the looks of what is worn.)
        let looks = |v: &mut serde_json::Value| v["character"]["owned_looks"].take();
        let (had, has) = (looks(&mut old), looks(&mut new));
        let has = has.as_array().unwrap();
        assert!(
            had.as_array().unwrap().iter().all(|l| has.contains(l)),
            "{v}"
        );
        all_there(v, &old, &new);
    }
}

/// Somebody who had finished it all in 0.4.1 (`fixtures/characters/make_finished.rs.txt`), act six and its
/// gear: loaded with what came after, they have the same things, worth and good for the same, and the levels
/// they had. (What came after may only be added: the next quest starts when they play.)
#[test]
fn a_character_that_finished_act_six_is_what_it_was() {
    use coop_client::logic::balance::balance;
    use coop_client::logic::stats::Stat;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/characters");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
    let text = read("v0.4.1-finished.json");
    let c = Character::from_json(&text).unwrap();
    let [mut old, mut new] =
        [&text, &c.to_json()].map(|t| serde_json::from_str::<serde_json::Value>(t).unwrap());
    let [had, has] = [&mut old, &mut new].map(|v| v["character"]["owned_looks"].take());
    let has = has.as_array().unwrap();
    assert!(had.as_array().unwrap().iter().all(|l| has.contains(l)));
    all_there("finished", &old, &new);

    let was: serde_json::Value = serde_json::from_str(&read("v0.4.1-finished-worth.json")).unwrap();
    let items = c
        .equipment
        .values()
        .chain(c.bag.iter().map(|(_, it)| it))
        .chain(&c.kit.relics);
    let items: Vec<_> = items.collect();
    let worth = was["items"].as_array().unwrap();
    assert_eq!(items.len(), worth.len());
    for (it, was) in items.into_iter().zip(worth) {
        let stats = Stat::ALL.map(|s| it.stats().get(s)).to_vec();
        let is = serde_json::json!([it.def, it.ilvl, stats, balance().sell_price(it)]);
        assert_eq!(&is, was, "{}", it.def().unwrap().name);
    }
    let p = c.combat();
    let combat = serde_json::json!([p.max_hp, p.attack, p.defence, p.crit_pct]);
    assert_eq!(combat, was["combat"]);
    let levels = serde_json::json!([u32::from(c.combat_level()), c.total_level()]);
    assert_eq!(levels, was["levels"]);
    // Every main quest up to the last of act six is done, and the boss of the act beaten.
    assert!(c.quests.is_done("even_keel") && c.bosses_defeated.contains("counterpoise"));
}
