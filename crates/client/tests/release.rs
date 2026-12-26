//! What release 0.1.0 (protocol v27) left on a computer: a character and the world it hosted, made with
//! that release's own code (`fixtures/hosted/make_hosted.rs.txt`). Both must go on in this build.
//! (The other files of that release, account, progress and settings: `save_compat.rs`.)
//!
//! Ada has beaten the Counterpoise and wields a Legendary blade. In her world a lever in Rootwound is
//! pulled, foe 1 lies dead there and foe 3 stands, three tonics and 25 coins lie in the friends' chest,
//! and another such blade is on the market for 900.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coop_client::host::{HostPlan, Hosted};
use coop_client::logic::character::Character;
use coop_client::logic::custody;
use coop_client::logic::items::RED_TONIC;
use coop_client::net::{NetClient, NetEvent};
use coop_protocol::*;

const ADA: PlayerKey = PlayerKey([1; 32]);

fn made() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hosted/0.1.0")
}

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

fn until<T>(c: &NetClient, what: &str, mut f: impl FnMut(&ServerMsg) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        match c.wait_event(Duration::from_millis(100)) {
            Some(NetEvent::Message(m)) => {
                if let Some(v) = f(&m) {
                    return v;
                }
            }
            Some(NetEvent::Disconnected(why)) => panic!("{what}: {why}"),
            _ => {}
        }
    }
    panic!("still waiting for: {what}");
}

fn host(folder: &Path) -> Hosted {
    Hosted::start(HostPlan {
        folder: Some(folder.to_owned()),
        host: "Ada".into(),
        key: Some(ADA),
        seats: 4,
        keeper: Default::default(),
        flags: Vec::new(),
        content: None,
    })
    .unwrap()
}

/// Ada's own game goes in; `dusk`: how dark a world she dares.
fn enter(h: &Hosted, c: &Character, dusk: u8) -> (NetClient, Result<Welcome, RejectReason>) {
    let key = ADA.for_world(h.world());
    let hello = ClientMsg::Hello {
        version: PROTOCOL_VERSION,
        name: c.name.clone(),
        world: h.world().into(),
        appearance: c.effective_appearance(),
        who: Identity {
            key: Some(key.public()),
            character: c.coop.id,
            binding: h.own_way(),
            dusk,
            ..Default::default()
        },
    };
    let net = NetClient::connect_as(h.own_url(), hello, Some(key));
    let said = until(&net, "an answer", |m| match m {
        ServerMsg::Welcome(w) => Some(Ok(w.clone())),
        ServerMsg::Rejected(r) => Some(Err(*r)),
        _ => None,
    });
    (net, said)
}

fn stop(h: Hosted) {
    assert!(h.stop().wait(Duration::from_secs(10)));
}

#[test]
fn a_character_of_the_first_release_goes_on() {
    let old = std::fs::read_to_string(made().join("character.json")).unwrap();
    let c = Character::from_json(&old).unwrap();
    assert_eq!((c.name.as_str(), c.coins, c.coop.id), ("Ada", 500, 5));
    assert!(c.bosses_defeated.contains("counterpoise"));
    let blade = &c.equipment[&EquipSlot::Weapon];
    assert_eq!((blade.ilvl, blade.rarity), (58, Rarity::Legendary));
    // What is new since then is as if nothing had happened.
    assert!(c.named.is_empty() && c.named_worn().none());
    assert_eq!(c.dusk, 0);
    // Saved again it says the same, and nothing of what is new. (But for the look of the blade in hand: what
    // is worn and not in the wardrobe yet is added on loading, as it always was.)
    let [mut a, mut b] = [&old, &c.to_json()].map(|s| {
        let v: serde_json::Value = serde_json::from_str(s).unwrap();
        v
    });
    let [had, has] = [&mut a, &mut b].map(|v| v["character"]["owned_looks"].take());
    assert_eq!(a, b);
    let has = has.as_array().unwrap();
    assert!(had.as_array().unwrap().iter().all(|l| has.contains(l)));
}

#[test]
fn a_world_hosted_with_the_first_release_goes_on() {
    let dir = std::env::temp_dir().join(format!("coop-release-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    copy_dir(&made().join("world"), &dir);
    let code = std::fs::read_to_string(dir.join("hosted.json")).unwrap();
    let c = Character::from_json(&std::fs::read_to_string(made().join("character.json")).unwrap());
    let c = c.unwrap();

    let h = host(&dir);
    assert!(code.contains(h.world()), "the same world");
    let (net, w) = enter(&h, &c, 0);
    let w = w.unwrap();
    assert_eq!((w.dusk, w.store.state), (0, StoreState::Kept));
    net.send(ClientMsg::AskWorld);
    let page = until(&net, "the page", |m| match m {
        ServerMsg::WorldPage(p) => Some(p.clone()),
        _ => None,
    });
    assert!(page.founder && page.players.iter().any(|p| p.name == "Ada"));
    let chest = Place::Shared("chest".into());
    net.send(ClientMsg::StoreLook {
        place: chest.clone(),
        watch: false,
    });
    let held = until(&net, "the chest", |m| match m {
        ServerMsg::Shelf { place, held } if *place == chest => Some(held.clone()),
        _ => None,
    });
    assert_eq!((held.len(), held[0].goods.coins), (1, 25));
    let tonics = custody::unpack(&held[0].goods);
    assert_eq!((tonics[0].def, tonics[0].count), (RED_TONIC, 3));
    net.send(ClientMsg::MarketLook { watch: false });
    let market = until(&net, "the market", |m| match m {
        ServerMsg::Market(m) => Some(m.clone()),
        _ => None,
    });
    assert_eq!((market.goods.len(), market.goods[0].price), (1, 900));
    let enter_zone = |net: &NetClient, zone: &str| {
        net.send(ClientMsg::SetZone {
            zone: zone.into(),
            visitor: Default::default(),
        });
        until(net, "the zone", |m| match m {
            ServerMsg::ZoneWelcome(z) if z.zone == zone => Some(z.clone()),
            _ => None,
        })
    };
    let z = enter_zone(&net, "rootwound");
    assert_eq!(z.props, [("rootwound/lever0".to_owned(), 1)]);
    // The one that had fallen lies there, the others stand. (From 900 on: helpers of an event, which sleep.)
    let fallen = |z: &ZoneWelcome| {
        let foes = z.entities.iter().filter(|e| e.id.0 < 900);
        let down = foes.clone().filter(|e| e.hp <= 0).map(|e| e.id.0);
        (foes.count(), down.collect::<Vec<u32>>())
    };
    assert_eq!(fallen(&z), (7, vec![1]));
    // Its founder may let it get dark, though nobody asked whether she was one then.
    enter_zone(&net, "hub");
    net.send(ClientMsg::SetDusk { step: 1 });
    let step = until(&net, "the dark", |m| match m {
        ServerMsg::Dusk { step, .. } => Some(Ok(*step)),
        ServerMsg::DuskRefused(why) => Some(Err(why.clone())),
        _ => None,
    });
    assert_eq!(step, Ok(1));
    drop(net);
    stop(h);

    let h = host(&dir);
    let (_net, said) = enter(&h, &c, 0);
    assert_eq!(said.err(), Some(RejectReason::Darker { step: 1 }));
    let (net, said) = enter(&h, &c, 1);
    assert_eq!(said.unwrap().dusk, 1);
    // The foes began anew; the lever stays pulled.
    let z = enter_zone(&net, "rootwound");
    assert_eq!((fallen(&z), z.props.len()), ((7, vec![]), 1));
    drop(net);
    stop(h);
    std::fs::remove_dir_all(&dir).ok();
}
