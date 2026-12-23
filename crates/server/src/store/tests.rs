//! The store as the relay uses it, and custody under crashes of either side at every step.

use coop_protocol::*;

use super::core::{Core, Effect, TRADE_WAIT, Who};
use super::*;

fn look() -> Appearance {
    Appearance::default()
}

fn person(n: u8) -> (PublicId, [u8; 32]) {
    let h = PlayerKey([n; 32]).for_world("w").public().hash();
    (PublicId::of_hash(&h), h)
}

fn who(n: u8) -> Who {
    Who {
        player: person(n).0,
        character: u64::from(n) + 100,
    }
}

fn world_of(people: &[u8]) -> Core {
    let mut c = Core::default();
    for n in people {
        let (id, h) = person(*n);
        assert!(c.player_joins(id, &h, &format!("P{n}"), &look(), 1, |_| false));
    }
    c
}

fn coins(n: u32) -> Goods {
    Goods {
        items: vec![],
        coins: n,
    }
}

fn put(id: u64, n: u32, to: Place) -> StoreReq {
    StoreReq {
        id,
        give: coins(n),
        op: StoreOp::Put {
            to,
            tag: "gift".into(),
            note: String::new(),
        },
    }
}

fn chest() -> Place {
    Place::Shared("chest".into())
}

#[test]
fn a_request_counts_once_however_often_it_comes() {
    let mut c = world_of(&[1, 2]);
    let r = put(9, 50, chest());
    let a = c.request(who(1), "P1", r.clone(), 5);
    assert_eq!(a.effects, [Effect::Answer(who(1), 9, StoreAnswer::Done)]);
    let b = c.request(who(1), "P1", r, 6);
    assert_eq!(b.effects, a.effects);
    assert!(!b.changed);
    assert_eq!(c.shelf(&chest()).len(), 1);
    // Two take the same parcel: one gets it, the other is told, and told again the same.
    let held = c.shelf(&chest())[0].id;
    let take = |id| StoreReq {
        id,
        give: Goods::default(),
        op: StoreOp::Take {
            from: chest(),
            held,
        },
    };
    let first = c.request(who(2), "P2", take(20), 7);
    assert!(
        matches!(&first.effects[..], [Effect::Deliver(w, d), Effect::Answer(_, 20, StoreAnswer::Done)]
        if *w == who(2) && d.goods.coins == 50)
    );
    for _ in 0..2 {
        assert_eq!(
            c.request(who(1), "P1", take(21), 8).effects,
            [Effect::Answer(
                who(1),
                21,
                StoreAnswer::Refused(StoreRefusal::Gone)
            )]
        );
    }
    // Taken again: no second delivery.
    let again = c.request(who(2), "P2", take(20), 9);
    assert_eq!(again.effects.len(), 1);
    // It stays until the character confirms, and only for that one.
    assert_eq!(c.undelivered(who(2)).len(), 1);
    let other = Who {
        character: 5,
        ..who(2)
    };
    assert!(c.undelivered(other).is_empty() && !c.confirm(other, &[held]));
    assert!(c.confirm(who(2), &[held]) && !c.confirm(who(2), &[held]));
    assert!(c.undelivered(who(2)).is_empty());
}

/// It is a character's save that repeats a request, however long another one has been played.
#[test]
fn a_character_away_for_long_is_still_answered() {
    use super::core::{ANSWERING_CHARACTERS, ANSWERS};
    let mut c = world_of(&[1]);
    let r = put(9, 50, chest());
    c.request(who(1), "P1", r.clone(), 5);
    let other = |character| Who {
        character,
        ..who(1)
    };
    let nothing = |id| StoreReq {
        id,
        give: Goods::default(),
        op: StoreOp::TradeCancel { trade: 1 },
    };
    for n in 0..ANSWERS as u64 + 50 {
        c.request(other(7), "P1", nothing(100 + n), 6);
    }
    assert!(!c.request(who(1), "P1", r, 7).changed);
    assert_eq!(c.shelf(&chest()).len(), 1);
    // Made-up characters don't fill the record.
    for n in 0..200 {
        c.request(other(1000 + n), "P1", nothing(9000 + n), 8);
    }
    let kept = &c.players[&who(1).player].answers;
    assert_eq!(kept.len(), ANSWERING_CHARACTERS);
}

#[test]
fn strangers_requests_are_refused_and_change_nothing() {
    let mut c = world_of(&[1, 2]);
    c.request(who(1), "P1", put(1, 5, Place::Player(who(2).player)), 1);
    let held = c.shelf(&Place::Player(who(2).player))[0].id;
    let before = (c.places.clone(), c.trades.clone());
    let refused = |c: &mut Core, id: u64, give: Goods, op: StoreOp| {
        let a = c.request(who(1), "P1", StoreReq { id, give, op }, 2);
        assert!(
            matches!(
                a.effects[..],
                [Effect::Answer(_, _, StoreAnswer::Refused(_))]
            ),
            "{a:?}"
        );
    };
    let to = Place::Player(who(2).player);
    // Another's parcel, a parcel moved out of their reach, unknown players, bad names, too much.
    refused(
        &mut c,
        10,
        Goods::default(),
        StoreOp::Take {
            from: to.clone(),
            held,
        },
    );
    refused(
        &mut c,
        11,
        Goods::default(),
        StoreOp::Move {
            from: to.clone(),
            held,
            to: chest(),
        },
    );
    let op = |to: Place, tag: &str| StoreOp::Put {
        to,
        tag: tag.into(),
        note: String::new(),
    };
    refused(&mut c, 12, coins(1), op(Place::Player(PublicId(4)), "gift"));
    refused(
        &mut c,
        13,
        coins(1),
        op(Place::Shared("../../etc".into()), "gift"),
    );
    refused(&mut c, 14, coins(1), op(chest(), "Gift!"));
    refused(&mut c, 15, Goods::default(), op(chest(), "gift"));
    let many = Goods {
        items: vec!["x".into(); 17],
        coins: 0,
    };
    refused(&mut c, 16, many, op(chest(), "gift"));
    let long = Goods {
        items: vec!["x".repeat(5000)],
        coins: 0,
    };
    refused(&mut c, 17, long, op(chest(), "gift"));
    assert_eq!((c.places.clone(), c.trades.clone()), before);
    // Somebody the world doesn't know gets no answer at all.
    assert!(
        c.request(who(9), "P9", put(1, 5, chest()), 2)
            .effects
            .is_empty()
    );
}

#[test]
fn places_fill_up_without_dropping_anything() {
    let mut c = world_of(&[1, 2, 3]);
    let to = Place::Player(who(3).player);
    let mut refused = 0;
    for n in 0..300u64 {
        let a = c.request(who(1), "P1", put(n + 1, 1, to.clone()), n);
        refused += usize::from(matches!(
            a.effects[..],
            [Effect::Answer(
                _,
                _,
                StoreAnswer::Refused(StoreRefusal::Full)
            )]
        ));
    }
    // One stranger can't fill another player's letter box.
    assert_eq!(c.shelf(&to).len(), super::core::MAX_WAITING_FROM_ONE);
    assert_eq!(refused + c.shelf(&to).len(), 300);
    assert_eq!(
        c.request(who(2), "P2", put(1, 1, to.clone()), 400).effects,
        [Effect::Answer(who(2), 1, StoreAnswer::Done)]
    );
    // A move to a full place leaves the parcel where it was, as it was.
    c.request(who(1), "P1", put(1000, 7, chest()), 500);
    let was = c.shelf(&chest());
    let a = c.request(
        who(1),
        "P1",
        StoreReq {
            id: 1001,
            give: Goods::default(),
            op: StoreOp::Move {
                from: chest(),
                held: was[0].id,
                to: to.clone(),
            },
        },
        501,
    );
    assert_eq!(
        a.effects,
        [Effect::Answer(
            who(1),
            1001,
            StoreAnswer::Refused(StoreRefusal::Full)
        )]
    );
    assert_eq!(c.shelf(&chest()), was);
}

#[test]
fn a_world_holds_only_so_much() {
    // Players who take what they put and never confirm: that counts too.
    let people: Vec<u8> = (1..=200).collect();
    let mut c = world_of(&people);
    let (mut id, mut full) = (0, 0);
    for n in people {
        for _ in 0..70 {
            id += 2;
            let give = Goods {
                items: vec!["x".repeat(1000); 16],
                coins: 0,
            };
            let mut put = put(id, 0, chest());
            put.give = give;
            c.request(who(n), "x", put, 1);
            let Some(held) = c.shelf(&chest()).first().map(|h| h.id) else {
                full += 1;
                continue;
            };
            let op = StoreOp::Take {
                from: chest(),
                held,
            };
            let take = StoreReq {
                id: id + 1,
                give: Goods::default(),
                op,
            };
            c.request(who(n), "x", take, 1);
        }
    }
    let size = to_json(&c).unwrap().len();
    assert!(
        full > 0 && size < super::core::MAX_GOODS_BYTES * 2,
        "{size}"
    );
}

fn side(id: u64, me: u8, peer: u8, give: u32, want: u32) -> (Who, StoreReq) {
    (
        who(me),
        StoreReq {
            id,
            give: coins(give),
            op: StoreOp::Trade {
                trade: 77,
                peer: who(peer).player,
                want: coins(want),
            },
        },
    )
}

#[test]
fn a_trade_happens_for_both_or_for_nobody() {
    let off = StoreAnswer::Refused(StoreRefusal::TradeOff);
    // Both sides in: each has its answer and the other's goods.
    let mut c = world_of(&[1, 2]);
    let (a, ra) = side(1, 1, 2, 30, 4);
    let (b, rb) = side(2, 2, 1, 4, 30);
    assert!(c.request(a, "P1", ra.clone(), 10).effects.is_empty());
    assert!(c.request(a, "P1", ra.clone(), 11).effects.is_empty());
    assert_eq!(c.request(b, "P2", rb, 12).effects.len(), 4);
    assert_eq!(c.undelivered(a)[0].goods, coins(4));
    assert_eq!(c.undelivered(b)[0].goods, coins(30));
    assert_eq!(
        c.request(a, "P1", ra, 13).effects,
        [Effect::Answer(a, 1, StoreAnswer::Done)]
    );
    // The other never comes: off after a while; when it does come, off for it too.
    let mut c = world_of(&[1, 2]);
    let (a, ra) = side(1, 1, 2, 30, 4);
    let (b, rb) = side(2, 2, 1, 4, 30);
    c.request(a, "P1", ra, 10);
    assert!(!c.trades_overdue(10 + TRADE_WAIT - 1).changed);
    assert_eq!(
        c.trades_overdue(10 + TRADE_WAIT).effects,
        [Effect::Answer(a, 1, off.clone())]
    );
    c.request(b, "P2", rb, 100);
    assert_eq!(
        c.trades_overdue(200).effects,
        [Effect::Answer(b, 2, off.clone())]
    );
    assert!(c.trades.is_empty() && c.undelivered(a).is_empty() && c.undelivered(b).is_empty());
    // Not what was agreed: off for both.
    let mut c = world_of(&[1, 2]);
    let (a, ra) = side(1, 1, 2, 30, 4);
    let (b, rb) = side(2, 2, 1, 4, 31);
    c.request(a, "P1", ra, 10);
    assert_eq!(
        c.request(b, "P2", rb, 11).effects,
        [
            Effect::Answer(a, 1, off.clone()),
            Effect::Answer(b, 2, off.clone())
        ]
    );
    // Called off by its owner; a third player can't touch it.
    let mut c = world_of(&[1, 2, 3]);
    let (a, ra) = side(1, 1, 2, 30, 4);
    c.request(a, "P1", ra, 10);
    let cancel = |id| StoreReq {
        id,
        give: Goods::default(),
        op: StoreOp::TradeCancel { trade: 77 },
    };
    c.request(who(3), "P3", cancel(5), 11);
    assert_eq!(c.trades.len(), 1);
    assert_eq!(
        c.request(a, "P1", cancel(6), 12).effects,
        [
            Effect::Answer(a, 1, off),
            Effect::Answer(a, 6, StoreAnswer::Done)
        ]
    );
}

#[test]
fn a_core_survives_its_file() {
    let mut c = world_of(&[1, 2]);
    c.request(who(1), "P1", put(1, 5, chest()), 3);
    c.request(who(1), "P1", put(2, 6, Place::Player(who(2).player)), 3);
    let (a, r) = side(3, 1, 2, 30, 4);
    c.request(a, "P1", r, 10);
    c.password = Some(password::Stored::new("x"));
    let Parsed::Ok(back) = from_json::<Core>(&to_json(&c).unwrap()) else {
        panic!("unreadable");
    };
    assert_eq!(back, c);
    // A place of a kind this version doesn't know makes the file unreadable, not poorer.
    let odd = String::from_utf8(to_json(&c).unwrap())
        .unwrap()
        .replace("shared/chest", "vault/chest");
    assert!(matches!(from_json::<Core>(odd.as_bytes()), Parsed::Bad(_)));
    // Fields a later version adds are no trouble for a file without them.
    assert!(matches!(
        from_json::<Core>(br#"{"format":1,"data":{"code":"w"}}"#),
        Parsed::Ok(_)
    ));
    assert!(matches!(
        from_json::<Core>(br#"{"format":2,"data":[]}"#),
        Parsed::Newer(2)
    ));
}

#[test]
fn a_full_world_forgets_only_who_left_nothing() {
    let mut c = Core::default();
    let ids: Vec<_> = (0..super::core::MAX_PLAYERS as u32)
        .map(|n| {
            let mut k = [0u8; 32];
            k[..4].copy_from_slice(&n.to_le_bytes());
            let h = PlayerPublic(k).hash();
            let id = PublicId::of_hash(&h);
            assert!(c.player_joins(id, &h, "x", &look(), u64::from(n) + 1, |_| false));
            id
        })
        .collect();
    // The first made the world, the second has a parcel, the third is here: the fourth goes.
    c.places
        .insert(Place::Player(ids[1]), vec![Held::default()]);
    let (new, h) = person(200);
    assert!(c.player_joins(new, &h, "y", &look(), 9999, |p| p == ids[2]));
    assert!(!c.players.contains_key(&ids[3]));
    for i in [0, 1, 2, 4] {
        assert!(c.players.contains_key(&ids[i]));
    }
    // Another key that came to the same id would not be let into the record.
    assert!(!c.player_joins(new, &[0; 32], "z", &look(), 9999, |_| false));
}

#[test]
fn made_up_players_and_one_players_hoard_block_nobody() {
    // Someone fills the list with keys that looked in once and asked for nonsense.
    let mut c = Core::default();
    let id = |n: u32| {
        let mut k = [0u8; 32];
        k[..4].copy_from_slice(&n.to_le_bytes());
        let h = PlayerPublic(k).hash();
        (PublicId::of_hash(&h), h)
    };
    let join = |c: &mut Core, n: u32, now: u64| {
        let (p, h) = id(n);
        c.player_joins(p, &h, "x", &look(), now, |_| false)
    };
    // An old friend, who has been here for months, though not lately.
    assert!(join(&mut c, 9000, 1) && join(&mut c, 9001, 1) && join(&mut c, 9001, 9_000_000));
    for n in 0..super::core::MAX_PLAYERS as u32 - 2 {
        assert!(join(&mut c, n, 10_000_000));
        let who = Who {
            player: id(n).0,
            character: 1,
        };
        c.request(who, "x", put(1, 0, chest()), 10_000_000);
    }
    let day = 86_400;
    assert!(
        join(&mut c, 9002, 10_000_001 + day),
        "a newcomer the next day"
    );
    assert!(c.players.contains_key(&id(9001).0), "at no friend's cost");

    // One player's parcels leave room for everybody else's, and for trades.
    let mut c = world_of(&[1, 2, 3]);
    let big = Goods {
        items: vec!["x".repeat(1000); 16],
        coins: 0,
    };
    let mut laid = 0;
    for n in 0..100 {
        let mut r = put(n + 1, 0, Place::Shared(format!("c{}", n % 5)));
        r.give = big.clone();
        let a = c.request(who(1), "P1", r, 1);
        laid += usize::from(matches!(
            a.effects[..],
            [Effect::Answer(_, _, StoreAnswer::Done)]
        ));
    }
    assert!((10..20).contains(&laid), "{laid}");
    let a = c.request(who(2), "P2", put(1, 5, chest()), 1);
    assert_eq!(a.effects, [Effect::Answer(who(2), 1, StoreAnswer::Done)]);
    // A trade with nobody is refused at once; only a few can wait.
    let trade = |id, peer| StoreReq {
        id,
        give: Goods::default(),
        op: StoreOp::Trade {
            trade: id,
            peer,
            want: big.clone(),
        },
    };
    let a = c.request(who(2), "P2", trade(50, PublicId(77)), 1);
    assert_eq!(
        a.effects,
        [Effect::Answer(
            who(2),
            50,
            StoreAnswer::Refused(StoreRefusal::Invalid)
        )]
    );
    for n in 0..50 {
        c.request(who(2), "P2", trade(100 + n, who(3).player), 1);
    }
    assert_eq!(c.trades.len(), super::core::MAX_OPEN_TRADES);
}

#[test]
fn foes_saved_before_mini_bosses_still_read() {
    let z = ZoneRecord {
        entities: vec![EntityState {
            hp: 7,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut v: serde_json::Value = serde_json::from_slice(&to_json(&z).unwrap()).unwrap();
    let ai = v["data"]["entities"][0]["ai"].as_object_mut().unwrap();
    assert!(ai.remove("w").is_some() && ai.remove("spot").is_some());
    let Parsed::Ok(back) = from_json::<ZoneRecord>(v.to_string().as_bytes()) else {
        panic!("unreadable");
    };
    assert_eq!(back, z);
}

#[test]
fn zones_come_back_settled() {
    let mut z = ZoneRecord {
        zone: "arena".into(),
        entities: vec![EntityState {
            pos: [f32::NAN, 5.0],
            vel: [f32::INFINITY, 0.0],
            hp: 7,
            ai: coop_protocol::EnemyAi {
                spot: Some([f32::NAN, 3.0]),
                ..Default::default()
            },
            ..Default::default()
        }],
        props: [("arena/gate0".into(), 2), ("arena/lever0".into(), 1)].into(),
        ..Default::default()
    };
    z.settle();
    let Parsed::Ok(back) = from_json::<ZoneRecord>(&to_json(&z).unwrap()) else {
        panic!("unreadable");
    };
    assert_eq!(back, z);
    assert_eq!(back.entities[0].pos, [0.0, 5.0]);
    assert_eq!(back.entities[0].ai.spot, Some([0.0, 3.0]));
    assert_eq!(back.props["arena/gate0"], 1, "a sealed arena opens");
    let mut votes = [("sounding-x/v".to_owned(), 2)].into();
    unseal("sounding-1-2-3-4", &mut votes);
    assert_eq!(votes["sounding-x/v"], 2, "a vote is no seal");
}

#[test]
fn folders_are_safe_for_any_code() {
    let root = test_dir("codes");
    let store = Store::open(Config::new(&root)).unwrap();
    for raw in [
        "../../etc/passwd",
        "..",
        "/",
        "C:\\x",
        "con",
        "a/b",
        "\0",
        "é",
        "%2e%2e",
        ".",
    ] {
        let code = normalize_world_code(raw);
        let dir = store.world_dir(&code);
        assert_eq!(dir.parent().unwrap(), root.join("worlds"), "{raw}");
        assert!(dir.file_name().unwrap().to_str().unwrap().starts_with("w-"));
    }
    drop(store);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_folder_has_one_server_and_a_limit_of_worlds() {
    let root = test_dir("limit");
    let cfg = Config {
        max_worlds: 2,
        ..Config::new(&root)
    };
    let store = Store::open(cfg.clone()).unwrap();
    assert!(Store::open(cfg.clone()).is_err(), "in use");
    let id = store.server_id;
    let w = store.load("a").unwrap().core.world_id;
    let core = Core {
        code: "a".into(),
        world_id: w,
        ..Default::default()
    };
    store.write("a", FileId::Core, Doc::Core(Arc::new(core)), 1);
    store.load("b").unwrap();
    assert_eq!(store.load("c").unwrap_err(), NotKept::Full);
    // `b` never reached the disk: its place is free again.
    store.forget("b");
    store.load("c").unwrap();
    store.close();
    drop(store);
    let store = Store::open(cfg).unwrap();
    assert_eq!(store.server_id, id);
    assert_eq!(store.load("a").unwrap().core.world_id, w);
    drop(store);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn worlds_expire_only_if_the_host_says_so() {
    let root = test_dir("expire");
    let old = |code: &str| {
        Doc::Core(Arc::new(Core {
            code: code.into(),
            since: now() - 40 * 86_400,
            ..Default::default()
        }))
    };
    let store = Store::open(Config::new(&root)).unwrap();
    store.write("old", FileId::Core, old("old"), 1);
    store.write("used", FileId::Core, old("used"), 1);
    store.close();
    store.expire(|_| false);
    assert!(store.world_dir("old").exists(), "never by default");
    drop(store);
    let store = Store::open(Config {
        expire_days: Some(30),
        ..Config::new(&root)
    })
    .unwrap();
    store.expire(|c| c == "used");
    assert!(!store.world_dir("old").exists());
    assert!(store.world_dir("used").exists());
    drop(store);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn an_unreadable_world_is_left_alone() {
    let root = test_dir("unreadable");
    let store = Store::open(Config::new(&root)).unwrap();
    let path = store.world_dir("x").join("core.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, br#"{"format":99,"data":{}}"#).unwrap();
    assert_eq!(store.load("x").unwrap_err(), NotKept::Unreadable);
    assert_eq!(std::fs::read(&path).unwrap(), br#"{"format":99,"data":{}}"#);
    std::fs::write(&path, b"{ torn").unwrap();
    assert_eq!(store.load("x").unwrap_err(), NotKept::Unreadable);
    // Set aside, and still not taken for a new world.
    assert!(!path.exists());
    assert_eq!(store.load("x").unwrap_err(), NotKept::Unreadable);
    drop(store);
    std::fs::remove_dir_all(&root).ok();
}
