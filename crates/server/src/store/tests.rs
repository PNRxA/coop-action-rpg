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
        full > 0 && size < super::core::MAX_GOODS_BYTES * 5 / 4,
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
        from_json::<Core>(br#"{"format":3,"data":[]}"#),
        Parsed::Newer(3)
    ));
}

/// Somebody made up: key `n` of any number.
fn made_up(n: u32) -> (Who, [u8; 32]) {
    let mut k = [0u8; 32];
    k[..4].copy_from_slice(&n.to_le_bytes());
    let h = PlayerPublic(k).hash();
    let player = PublicId::of_hash(&h);
    (
        Who {
            player,
            character: 1,
        },
        h,
    )
}

fn comes(c: &mut Core, n: u32, now: u64) -> bool {
    let (w, h) = made_up(n);
    c.player_joins(w.player, &h, &format!("N{n}"), &look(), now, |_| false)
}

fn leaves(c: &mut Core, n: u32, now: u64) {
    c.players
        .get_mut(&made_up(n).0.player)
        .expect("known")
        .last_seen = now;
}

/// A small world that takes everybody at once.
fn small(max: usize) -> Core {
    Core {
        known: super::core::Known {
            max,
            new_per_hour: 0,
        },
        ..Default::default()
    }
}

#[test]
fn a_full_world_forgets_who_looked_in_and_never_their_goods() {
    let mut c = small(8);
    for n in 0..8 {
        assert!(comes(&mut c, n, u64::from(n) + 1));
    }
    let who = |n| made_up(n).0;
    let known = |c: &Core, n| c.players.contains_key(&who(n).player);
    // The first made the world, the third is here: the second goes, though it has a parcel, a
    // delivery it hasn't confirmed, a listing, coins waiting and an answer it may not have heard.
    c.request(who(3), "N3", put(1, 50, Place::Player(who(1).player)), 20);
    c.request(who(1), "N1", put(1, 7, chest()), 20);
    let held = c.shelf(&chest())[0].id;
    let from = chest();
    c.request(
        who(1),
        "N1",
        ask(2, coins(0), StoreOp::Take { from, held }),
        20,
    );
    for id in [3, 4] {
        let op = StoreOp::MarketList { price: 9 };
        c.request(who(1), "N1", ask(id, thing("sword"), op), 20);
    }
    let listing = c.market.listings[0].id;
    let op = StoreOp::MarketBuy { listing };
    c.request(who(3), "N3", ask(5, coins(9), op), 20);
    let (new, h) = person(200);
    let here = who(2).player;
    assert!(c.player_joins(new, &h, "y", &look(), 9999, |p| p == here));
    assert!(!known(&c, 1) && (known(&c, 0) && known(&c, 2) && known(&c, 3)));
    // Nobody else gets in under their id, and the file has it all.
    let Parsed::Ok(mut c) = from_json::<Core>(&to_json(&c).unwrap()) else {
        panic!("unreadable");
    };
    c.known = small(8).known;
    assert!(!c.player_joins(who(1).player, &[0; 32], "z", &look(), 9999, |_| false));
    // Back again, all of it is there, and the old request isn't carried out twice.
    assert!(comes(&mut c, 1, 10_000));
    assert!(c.left.is_empty());
    assert_eq!(c.players[&who(1).player].first_seen, 2);
    assert_eq!(c.undelivered(who(1))[0].goods, coins(7));
    assert_eq!(c.shelf(&Place::Player(who(1).player))[0].goods, coins(50));
    assert!(!c.request(who(1), "N1", put(1, 7, chest()), 10_000).changed);
    let coins_waiting = c.request(
        who(1),
        "N1",
        ask(9, coins(0), StoreOp::MarketCollect),
        10_000,
    );
    assert_eq!(answer(&coins_waiting), StoreAnswer::Done);
    assert!(c.market.listings.iter().any(|l| l.seller == who(1).player));
    // Another key that came to the same id would not be let into the record.
    let (id, _) = person(200);
    assert!(!c.player_joins(id, &[0; 32], "z", &look(), 9999, |_| false));
    // Nobody can go: strangers stay strangers, but whoever comes for their goods gets in.
    let mut c = small(2);
    assert!(comes(&mut c, 1, 1) && comes(&mut c, 2, 1));
    c.request(who(1), "N1", put(1, 5, Place::Player(who(2).player)), 2);
    assert!(comes(&mut c, 3, 9));
    let all = |c: &mut Core, n| {
        let (w, h) = made_up(n);
        c.player_joins(w.player, &h, "x", &look(), 10, |_| true)
    };
    assert!(!all(&mut c, 4) && all(&mut c, 2));
}

/// Who goes first when the places are full: nobody can buy a place with things a client
/// makes up, only with time.
#[test]
fn old_friends_stay_whatever_strangers_make_up() {
    const DAY: u64 = 86_400;
    let mut c = small(100);
    let now = 400 * DAY;
    assert!(comes(&mut c, 9000, 1));
    // Somebody who came for months, long ago; one who was here on two days; one who got
    // something from a friend on their only visit; one who played for one evening.
    assert!(comes(&mut c, 9001, DAY));
    leaves(&mut c, 9001, 200 * DAY);
    assert!(comes(&mut c, 9002, 300 * DAY));
    leaves(&mut c, 9002, 302 * DAY);
    assert!(comes(&mut c, 9003, 300 * DAY) && comes(&mut c, 9004, 399 * DAY));
    let to = Place::Player(made_up(9003).0.player);
    let gift = c.request(made_up(9001).0, "N9001", put(1, 5, to), 300 * DAY);
    assert_eq!(answer(&gift), StoreAnswer::Done);
    leaves(&mut c, 9004, 399 * DAY + 7200);
    // Hundreds of made-up ones: they put coins into their own boxes and each other's, list
    // things, and ask for more.
    for n in 0..400 {
        assert!(comes(&mut c, n, now + u64::from(n)), "{n}");
        let me = made_up(n).0;
        let last = made_up(n.saturating_sub(1)).0.player;
        for (id, to) in [(1, me.player), (2, last)] {
            c.request(me, "x", put(id, 1, Place::Player(to)), now);
        }
        c.request(
            me,
            "x",
            ask(3, thing("{}"), StoreOp::MarketList { price: 1 }),
            now,
        );
    }
    let known = |c: &Core, n| c.players.contains_key(&made_up(n).0.player);
    assert_eq!(c.players.len(), 100);
    for n in [9000, 9001, 9002, 9003, 9004] {
        assert!(known(&c, n), "{n}");
    }
    assert!(!known(&c, 0) && known(&c, 399));
    // A real newcomer is known at once and, having stayed a while, outlasts more of them.
    assert!(comes(&mut c, 9005, now + 1000));
    leaves(&mut c, 9005, now + 1000 + 1200);
    for n in 400..800 {
        assert!(comes(&mut c, n, now + 3000));
    }
    assert!(known(&c, 9005) && known(&c, 9001));
    // Even patient ones, who all come back the next day, go before the friend of months.
    for n in 700..800 {
        assert!(comes(&mut c, n, now + DAY + 3001));
    }
    for n in 800..900 {
        assert!(comes(&mut c, n, now + DAY + 4000));
    }
    assert!(known(&c, 9001) && known(&c, 9000));
}

#[test]
fn only_so_many_new_players_within_an_hour() {
    let mut c = small(100);
    c.known.new_per_hour = 10;
    for n in 0..10 {
        assert!(comes(&mut c, n, 1000));
    }
    // More take the place of one who only looked in (not of the founder)...
    for n in 10..50 {
        assert!(comes(&mut c, n, 1001));
    }
    assert_eq!(c.players.len(), 10);
    // ... and of nobody who stayed.
    for p in c.players.values_mut() {
        p.last_seen += 700;
    }
    assert!(!comes(&mut c, 50, 1800));
    assert!(comes(&mut c, 49, 1800), "known already");
    assert!(comes(&mut c, 50, 1002 + 3600));
}

/// Lists of answers and all goods, with the nastiest texts a client may send, stay within
/// what docs/WORLD_STORE.md says of the file.
#[test]
fn the_record_stays_as_small_as_we_say() {
    use super::core::{ANSWERS_IN_ALL, ANSWERS_OF_ONE, MAX_GOODS_BYTES, MAX_PLAYERS};
    let mut c = small(MAX_PLAYERS);
    let mut id = u64::MAX;
    let mut next = || {
        id -= 1;
        id
    };
    // One asks and asks, with as many characters as it likes.
    assert!(comes(&mut c, 0, 1));
    for n in 0..20_000 {
        let w = Who {
            character: u64::MAX - n % 64,
            ..made_up(0).0
        };
        c.request(w, "x", ask(next(), coins(0), StoreOp::MarketCollect), 1);
    }
    let count = |c: &Core| -> usize {
        let of = |p: &super::core::Player| p.answers.values().map(|a| a.list.len()).sum::<usize>();
        c.players.values().map(of).sum()
    };
    assert_eq!(count(&c), ANSWERS_OF_ONE);
    let one = to_json(&c).unwrap().len();
    assert!(one < 40_000, "{one}");
    // The same from everybody. The newest stay for each.
    for n in 1..MAX_PLAYERS as u32 {
        assert!(comes(&mut c, n, 1));
        for m in 0..40 {
            let w = Who {
                character: u64::MAX - m % 4,
                ..made_up(n).0
            };
            c.request(w, "x", ask(next(), coins(0), StoreOp::MarketCollect), 1);
        }
    }
    assert!(count(&c) <= ANSWERS_IN_ALL, "{}", count(&c));
    let last = made_up(MAX_PLAYERS as u32 - 1).0.player;
    assert!(
        c.players[&last]
            .answers
            .values()
            .any(|a| a.list.len() >= 10)
    );
    // Control characters are in no item. Goods of quotes, wherever they may lie.
    assert!(!thing("a\u{1}b").fits() && thing("Ätsch 🗡\u{7f}").fits());
    let nasty = |s: &str| Goods {
        items: vec![s.repeat(1024); 16],
        coins: u32::MAX,
    };
    let name = "\"".repeat(24);
    for n in 0..MAX_PLAYERS as u32 {
        let me = made_up(n).0;
        let peer = made_up((n + 1) % MAX_PLAYERS as u32).0.player;
        for (m, s) in ["\\", "\"", "x"].into_iter().enumerate() {
            let place = Place::Shared(format!("c{}", n % 32));
            for to in [Place::Player(peer), place, chest()] {
                let op = StoreOp::Put {
                    to,
                    tag: "gift".into(),
                    note: "\"".repeat(120),
                };
                c.request(me, &name, ask(next(), nasty(s), op), 1);
            }
            let mut one = nasty(s);
            (one.coins, one.items) = (0, vec![s.repeat(if m == 2 { 1 } else { 1024 })]);
            let op = StoreOp::MarketList { price: 1 };
            c.request(me, &name, ask(next(), one, op), 1);
            let small = put(next(), 1, Place::Player(peer));
            c.request(me, &name, small, 1);
        }
    }
    // (Everybody has met as many as are remembered.)
    let ids: Vec<PublicId> = c.players.keys().copied().collect();
    for p in c.players.values_mut() {
        p.met = ids[..super::core::MAX_MET].to_vec();
    }
    // (And wears something in every place.)
    let mut look = look();
    for s in Slot::DRAW_ORDER {
        look.set(s, Some(PartRef::new(u16::MAX, Rgba8::WHITE)));
    }
    for p in c.players.values_mut() {
        p.look = Some(look.clone());
    }
    let goods = c.goods_bytes();
    let of = |v: serde_json::Value| v.to_string().len();
    let places = of(serde_json::to_value(&c).unwrap()["places"].take());
    let market = of(serde_json::to_value(&c.market).unwrap());
    let log = of(serde_json::to_value(&c.chest_log).unwrap());
    let all = to_json(&c).unwrap().len();
    println!("goods counted {goods}, places {places}, market {market}, log {log}, all {all}");
    assert!(goods <= MAX_GOODS_BYTES && goods > MAX_GOODS_BYTES / 2);
    assert!(places + market <= goods + super::market::MAX_SALE_BYTES);
    assert!(log <= super::market::MAX_CHEST_LOG_BYTES + 10_000);
    assert!(all < 15_000_000, "{all}");

    // A lodging, and one of the game's zones, as full as they can be.
    let room = RoomRecord {
        owner: PublicId(u64::MAX),
        layout: LodgingLayout {
            items: vec![
                LodgingItem {
                    id: u16::MAX,
                    x: 255,
                    y: 255,
                    flags: 255,
                    shown: vec![u16::MAX; LODGING_MAX_SHOWN],
                    text: "\"".repeat(LODGING_MAX_TEXT),
                };
                LODGING_MAX_ITEMS
            ],
            trophies: vec![u16::MAX; LODGING_MAX_TROPHIES],
            ..Default::default()
        },
    };
    let room = to_json(&room).unwrap().len();
    println!("a lodging: {room}");
    assert!(room < 25_000, "{room}");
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
    c.known.new_per_hour = 0;
    for n in 0..super::core::MAX_PLAYERS as u32 - 2 {
        assert!(join(&mut c, n, 10_000_000));
        let who = Who {
            player: id(n).0,
            character: 1,
        };
        c.request(who, "x", put(1, 0, chest()), 10_000_000);
    }
    assert!(join(&mut c, 9002, 10_000_001), "a newcomer at once");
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

/// Until v0.3.0 players' games had the server keep notes with a zone.
#[test]
fn a_zone_saved_with_memos_still_reads() {
    let z = ZoneRecord {
        zone: "rootwound".into(),
        seed: 9,
        ..Default::default()
    };
    let mut v: serde_json::Value = serde_json::from_slice(&to_json(&z).unwrap()).unwrap();
    v["data"]["memos"] =
        serde_json::json!([{ "key": "rare", "value": [5, 80], "until_rest": true }]);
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

// -- The market and the chest --------------------------------------------------------------------

fn ask(id: u64, give: Goods, op: StoreOp) -> StoreReq {
    StoreReq { id, give, op }
}

fn thing(s: &str) -> Goods {
    Goods {
        items: vec![s.into()],
        coins: 0,
    }
}

fn answer(a: &super::core::Applied) -> StoreAnswer {
    a.effects
        .iter()
        .find_map(|e| match e {
            Effect::Answer(_, _, a) => Some(a.clone()),
            _ => None,
        })
        .expect("an answer")
}

const GONE: StoreAnswer = StoreAnswer::Refused(StoreRefusal::Gone);
const INVALID: StoreAnswer = StoreAnswer::Refused(StoreRefusal::Invalid);

#[test]
fn a_listing_sells_once_for_its_price_and_the_coins_wait() {
    let mut c = world_of(&[1, 2, 3]);
    let a = c.request(
        who(1),
        "P1",
        ask(1, thing("ore"), StoreOp::MarketList { price: 80 }),
        5,
    );
    assert!(a.market && answer(&a) == StoreAnswer::Done);
    let l = c.market.listings[0].clone();
    assert_eq!(
        (l.price, l.seller, l.seller_name.as_str()),
        (80, who(1).player, "P1")
    );
    let buy = |id, n| ask(id, coins(n), StoreOp::MarketBuy { listing: l.id });
    // Another price than the listing's, one's own listing, an item instead of coins.
    let before = c.market.clone();
    assert_eq!(answer(&c.request(who(2), "P2", buy(10, 79), 6)), GONE);
    assert_eq!(answer(&c.request(who(1), "P1", buy(11, 80), 6)), INVALID);
    let odd = ask(12, thing("x"), StoreOp::MarketBuy { listing: l.id });
    assert_eq!(answer(&c.request(who(2), "P2", odd, 6)), INVALID);
    assert_eq!(c.market, before);
    // Two want it at once: the first gets it, the second their coins back; asked again, the same.
    for _ in 0..2 {
        let a = c.request(who(2), "P2", buy(20, 80), 7);
        assert_eq!(answer(&a), StoreAnswer::Done);
        assert_eq!(answer(&c.request(who(3), "P3", buy(21, 80), 7)), GONE);
    }
    let got = c.undelivered(who(2));
    assert_eq!(
        (got.len(), got[0].tag.as_str(), &got[0].goods),
        (1, "market/bought", &thing("ore"))
    );
    assert!(c.undelivered(who(3)).is_empty() && c.market.listings.is_empty());
    let v = c.market.view(who(1).player);
    assert_eq!((v.coins, v.sold, v.sales.len()), (80, 1, 1));
    assert_eq!(
        (v.sales[0].buyer_name.as_str(), v.sales[0].price),
        ("P2", 80)
    );
    // Collected once; the record stays.
    let collect = |id| ask(id, Goods::default(), StoreOp::MarketCollect);
    assert_eq!(
        answer(&c.request(who(1), "P1", collect(30), 8)),
        StoreAnswer::Done
    );
    assert_eq!(answer(&c.request(who(1), "P1", collect(31), 8)), GONE);
    assert_eq!(c.undelivered(who(1))[0].goods, coins(80));
    let v = c.market.view(who(1).player);
    assert_eq!((v.coins, v.sold, v.sales.len()), (0, 0, 1));
    // Nobody else sees what somebody earned.
    assert!(c.market.view(who(2).player).sales.is_empty());
}

/// A client takes no more than so many coins at once: a fuller till is paid out in parts, and
/// nothing of it is lost.
#[test]
fn a_very_full_till_is_paid_out_in_parts() {
    const MAX: u32 = coop_protocol::store::MAX_GOODS_COINS;
    let mut c = world_of(&[1, 2]);
    let till = c.market.tills.entry(who(1).player).or_default();
    (till.coins, till.sold) = (2 * MAX + 7, 450);
    let collect = |id| ask(id, Goods::default(), StoreOp::MarketCollect);
    for (id, left) in [(1, MAX + 7), (2, 7), (3, 0)] {
        let a = c.request(who(1), "P1", collect(id), 8);
        assert_eq!(answer(&a), StoreAnswer::Done);
        // (Asked again, the same.)
        assert_eq!(
            answer(&c.request(who(1), "P1", collect(id), 8)),
            StoreAnswer::Done
        );
        let v = c.market.view(who(1).player);
        assert_eq!((v.coins, v.sold), (left, if left > 0 { 450 } else { 0 }));
    }
    assert_eq!(answer(&c.request(who(1), "P1", collect(4), 8)), GONE);
    let got: Vec<u32> = c
        .undelivered(who(1))
        .iter()
        .map(|d| d.goods.coins)
        .collect();
    assert_eq!(got, [MAX, MAX, 7]);
}

#[test]
fn a_listing_is_its_owners_to_change_and_goes_home_in_time() {
    use coop_protocol::market::{LISTING_SECS, MAX_LISTINGS_EACH, MAX_PRICE};
    let mut c = world_of(&[1, 2]);
    let list = |id, p| ask(id, thing("ore"), StoreOp::MarketList { price: p });
    for (id, bad) in [(1, 0), (2, MAX_PRICE + 1)] {
        assert_eq!(answer(&c.request(who(1), "P1", list(id, bad), 5)), INVALID);
    }
    let two = Goods {
        items: vec!["a".into(), "b".into()],
        coins: 0,
    };
    let two = ask(3, two, StoreOp::MarketList { price: 5 });
    assert_eq!(answer(&c.request(who(1), "P1", two, 5)), INVALID);
    for n in 0..MAX_LISTINGS_EACH as u64 {
        assert_eq!(
            answer(&c.request(who(1), "P1", list(10 + n, 5), 5)),
            StoreAnswer::Done
        );
    }
    let full = StoreAnswer::Refused(StoreRefusal::Full);
    assert_eq!(answer(&c.request(who(1), "P1", list(99, 5), 5)), full);
    let listing = c.market.listings[0].id;
    let price = |id| {
        ask(
            id,
            Goods::default(),
            StoreOp::MarketPrice { listing, price: 9 },
        )
    };
    let cancel = |id| ask(id, Goods::default(), StoreOp::MarketCancel { listing });
    assert_eq!(answer(&c.request(who(2), "P2", price(200), 6)), GONE);
    assert_eq!(answer(&c.request(who(2), "P2", cancel(201), 6)), GONE);
    assert_eq!(
        answer(&c.request(who(1), "P1", price(202), 6)),
        StoreAnswer::Done
    );
    assert_eq!(c.market.listings[0].price, 9);
    assert_eq!(
        answer(&c.request(who(1), "P1", cancel(203), 6)),
        StoreAnswer::Done
    );
    assert_eq!(c.undelivered(who(1))[0].tag, "market/back");
    // Time is up: all of them lie in the owner's letter box, however many.
    assert!(!c.market_overdue(5 + LISTING_SECS - 1).changed);
    let left = c.market.listings.len();
    let done = c.market_overdue(5 + LISTING_SECS);
    assert!(done.changed && done.market && c.market.listings.is_empty());
    let home = c.shelf(&Place::Player(who(1).player));
    assert_eq!(home.len(), left);
    assert!(
        home.iter()
            .all(|h| h.tag == "market/expired" && h.goods == thing("ore"))
    );
}

/// Somebody with goods on sale or coins waiting is never forgotten to make room.
#[test]
fn a_seller_is_remembered() {
    use super::core::MAX_PLAYERS;
    let mut c = world_of(&[1, 2]);
    let l = ask(1, thing("ore"), StoreOp::MarketList { price: 80 });
    c.request(who(1), "P1", l, 5);
    let year = 365 * 86_400;
    for n in 0..MAX_PLAYERS as u64 {
        let mut h = [9; 32];
        h[..8].copy_from_slice(&n.to_le_bytes());
        c.player_joins(PublicId::of_hash(&h), &h, "x", &look(), year + n, |_| false);
    }
    assert!(c.players.contains_key(&who(1).player), "sells something");
    assert!(!c.players.contains_key(&who(2).player), "left nothing here");
}

#[test]
fn the_chest_writes_down_who_did_what() {
    let mut c = world_of(&[1, 2]);
    c.request(who(1), "P1", put(1, 50, chest()), 5);
    let gift = put(2, 7, Place::Player(who(2).player));
    assert!(c.request(who(1), "P1", gift, 6).chest);
    let held = c.shelf(&chest())[0].id;
    let take = StoreOp::Take {
        from: chest(),
        held,
    };
    let a = c.request(who(2), "P2", ask(3, Goods::default(), take.clone()), 7);
    assert!(a.chest);
    // Too late: nothing happened, nothing is written.
    assert!(
        !c.request(who(1), "P1", ask(4, Goods::default(), take), 8)
            .chest
    );
    let log: Vec<_> = c
        .chest_log
        .iter()
        .map(|l| (l.name.as_str(), l.act, l.goods.coins, l.to.as_str()))
        .collect();
    assert_eq!(
        log,
        [
            ("P2", ChestAct::Took, 50, ""),
            ("P1", ChestAct::Gift, 0, "P2"),
            ("P1", ChestAct::Put, 50, ""),
        ],
        "newest first; what a gift was is between the two"
    );
    // Fetching one's own parcels is nobody's business.
    let place = Place::Player(who(2).player);
    let held = c.shelf(&place)[0].id;
    let own = ask(5, Goods::default(), StoreOp::Take { from: place, held });
    assert!(!c.request(who(2), "P2", own, 9).chest);
}

/// A record from before the market loads, and one with it survives the disk.
#[test]
fn records_without_a_market_load() {
    let mut c = world_of(&[1, 2]);
    let l = ask(1, thing("ore"), StoreOp::MarketList { price: 80 });
    c.request(who(1), "P1", l, 5);
    c.request(who(2), "P2", put(2, 5, chest()), 6);
    let mut v = serde_json::to_value(&c).unwrap();
    let back: Core = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(back, c);
    v.as_object_mut().unwrap().remove("market").unwrap();
    v.as_object_mut().unwrap().remove("chest_log").unwrap();
    let old: Core = serde_json::from_value(v).unwrap();
    assert_eq!(old.places, c.places);
    assert!(old.market == Default::default() && old.chest_log.is_empty());
}

/// A request belongs to a character's save. However much the same player asks with another
/// character meanwhile, it is still answered, not carried out again.
#[test]
fn another_characters_requests_dont_push_an_answer_out() {
    use super::core::{ANSWERING_CHARACTERS, ANSWERS};
    let mut c = world_of(&[1]);
    let l = ask(1, thing("ore"), StoreOp::MarketList { price: 80 });
    c.request(who(1), "P1", l.clone(), 5);
    let alt = Who {
        character: 7,
        ..who(1)
    };
    for n in 0..ANSWERS as u64 + 50 {
        c.request(alt, "P1", put(100 + n, 0, chest()), 6);
    }
    let again = c.request(who(1), "P1", l, 7);
    assert!(!again.changed && answer(&again) == StoreAnswer::Done);
    assert_eq!(c.market.listings.len(), 1);
    // Made-up characters don't fill the record.
    for n in 0..200 {
        let odd = Who {
            character: 1000 + n,
            ..who(1)
        };
        c.request(odd, "P1", put(9000 + n, 0, chest()), 8);
    }
    let kept = &c.players[&who(1).player].answers;
    assert_eq!(kept.len(), ANSWERING_CHARACTERS);
}

#[test]
fn history_gives_way_and_one_player_cannot_fill_the_chest() {
    use super::core::{MAX_SHARED_BYTES, MAX_SHARED_FROM_ONE};
    use super::market::MAX_SALE_BYTES;
    let mut c = world_of(&(1..=20).collect::<Vec<u8>>());
    let big = "x".repeat(1000);
    let mut id = 0;
    for round in 0..30 {
        for n in 1..=19 {
            id += 2;
            let l = ask(id, thing(&big), StoreOp::MarketList { price: 1 });
            c.request(who(n), "S", l, 5 + round);
            let listing = c.market.listings[0].id;
            let b = ask(id + 1, coins(1), StoreOp::MarketBuy { listing });
            assert_eq!(
                answer(&c.request(who(20), "B", b, 5 + round)),
                StoreAnswer::Done
            );
            let got: Vec<u64> = c.undelivered(who(20)).iter().map(|d| d.id).collect();
            c.confirm(who(20), &got);
        }
    }
    let sales: Vec<_> = c.market.tills.values().flat_map(|t| &t.sales).collect();
    let bytes: usize = sales.iter().map(|s| s.item.len()).sum();
    assert!(
        2 * bytes <= MAX_SALE_BYTES && 4 * bytes > MAX_SALE_BYTES,
        "{bytes}"
    );
    assert!(sales.iter().all(|s| s.at > 5), "the oldest went");
    let full = StoreAnswer::Refused(StoreRefusal::Full);
    for n in 0..MAX_SHARED_FROM_ONE as u64 {
        assert_eq!(
            answer(&c.request(who(1), "P1", put(9000 + n, 1, chest()), 90)),
            StoreAnswer::Done
        );
    }
    assert_eq!(
        answer(&c.request(who(1), "P1", put(9900, 1, chest()), 90)),
        full
    );
    let heap = |id| {
        let give = Goods {
            items: vec![big.clone(); 16],
            coins: 0,
        };
        let op = StoreOp::Put {
            to: chest(),
            tag: "chest".into(),
            note: String::new(),
        };
        ask(id, give, op)
    };
    let mut taken = 0;
    for n in 0..40u64 {
        let p = 2 + (n % 10) as u8;
        taken +=
            usize::from(answer(&c.request(who(p), "P", heap(9950 + n), 91)) == StoreAnswer::Done);
    }
    assert!((10..=MAX_SHARED_BYTES / 16_000).contains(&taken), "{taken}");
}

/// New versions keep coming while the disk refuses, also in the moment a write fails: they don't
/// put the next try off, and when the disk takes writes again the newest is reported.
#[test]
fn new_versions_dont_put_off_the_next_try() {
    let root = test_dir("retry");
    let store = Store::open(Config::new(&root)).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    store.on_written(move |w| {
        tx.send(w).ok();
    });
    let broken = store.breaker();
    let core = Arc::new(world_of(&[1]));
    let write = || {
        let seq = store.next_seq();
        store.write("w", FileId::Core, Doc::Core(core.clone()), seq);
        seq
    };
    broken(true);
    write();
    assert_eq!(rx.recv().unwrap(), Written::Trouble(true));
    let failed = Instant::now();
    broken(false);
    let mut last = 0;
    let first = loop {
        last = write().max(last);
        if let Ok(w) = rx.recv_timeout(Duration::from_millis(1)) {
            break w;
        }
        assert!(failed.elapsed() < RETRY * 2, "put off again and again");
    };
    assert!(failed.elapsed() >= RETRY - Duration::from_millis(500));
    let seq_of = |w: Written| match w {
        Written::Done { seq, .. } => Some(seq),
        Written::Trouble(on) => {
            assert!(!on);
            None
        }
    };
    let mut done = seq_of(first).expect("the version first, then the news of the disk");
    let deadline = Instant::now() + RETRY;
    while done < last && Instant::now() < deadline {
        if let Ok(w) = rx.recv_timeout(Duration::from_millis(100)) {
            done = seq_of(w).unwrap_or(done);
        }
    }
    assert_eq!(done, last);
    drop(store);
    std::fs::remove_dir_all(&root).ok();
}

/// Where files take what is written but no modes (a mounted share), worlds are kept all the same.
#[cfg(unix)]
#[test]
fn a_folder_without_file_modes_keeps_worlds() {
    use std::os::unix::fs::PermissionsExt;
    let root = test_dir("no-modes");
    let open = || Store::open(Config::new(&root)).unwrap();
    let store = open();
    let id = store.server_id;
    let core = Doc::Core(Arc::new(world_of(&[1])));
    store.write("w", FileId::Core, core, store.next_seq());
    store.close();
    let file = FileId::Core.path(&store.world_dir("w"));
    drop(store);
    assert!(file.exists());
    let store = open();
    assert_eq!(store.server_id, id);
    assert!(!store.load("w").unwrap().new);
    drop(store);
    std::fs::remove_dir_all(&root).ok();

    // Where there are modes, one left over from a crash with a wide one isn't used.
    let root = test_dir("left-over");
    let path = root.join("server.json");
    let tmp = disk::with_suffix(&path, ".tmp");
    std::fs::write(&tmp, "x").unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644)).unwrap();
    let reader = std::fs::File::open(&tmp).unwrap();
    disk::write_private(&path, b"secret").unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(std::io::read_to_string(reader).unwrap(), "x");
    std::fs::remove_dir_all(&root).ok();
}

/// A newer version comes while the write of an older one is under way, and that write fails: the
/// newer one takes its place under its own number (else who waits for it would wait for good).
#[cfg(target_os = "linux")]
#[test]
fn a_version_that_comes_during_a_failing_write_is_the_one_reported() {
    let root = test_dir("during");
    let store = Store::open(Config::new(&root)).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    store.on_written(move |w| {
        tx.send(w).ok();
    });
    // The new version goes into a pipe: the write waits for a reader, then can't be flushed.
    let dir = store.world_dir("w");
    std::fs::create_dir_all(&dir).unwrap();
    let pipe = disk::with_suffix(&FileId::Core.path(&dir), ".tmp");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let core = Arc::new(world_of(&[1]));
    let write = || {
        let seq = store.next_seq();
        store.write("w", FileId::Core, Doc::Core(core.clone()), seq);
        seq
    };
    let older = write();
    let started = Instant::now();
    while store.shared.lock().busy.is_none() {
        assert!(started.elapsed() < RETRY);
        std::thread::sleep(Duration::from_millis(5));
    }
    let newer = write();
    assert!(newer > older);
    std::fs::read(&pipe).unwrap();
    assert_eq!(rx.recv().unwrap(), Written::Trouble(true));
    let done = Written::Done {
        world: "w".into(),
        file: FileId::Core,
        seq: newer,
    };
    assert_eq!(rx.recv_timeout(RETRY * 2).unwrap(), done);
    assert_eq!(
        rx.recv_timeout(RETRY).unwrap(),
        Written::Trouble(false),
        "nothing is left to write"
    );
    drop(store);
    std::fs::remove_dir_all(&root).ok();
}
