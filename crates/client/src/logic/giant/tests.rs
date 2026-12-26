use super::*;
use crate::logic::compendium::Compendium;
use crate::logic::items::item_def;
use crate::logic::named::source::{self, Known};

const LONG: f32 = 480.0;

fn won() -> Outcome {
    Outcome {
        won: true,
        secs: LONG,
        hold: 0.0,
        level: 66,
        dusk: 0,
    }
}

fn busy() -> Mine {
    Mine {
        present: LONG,
        blows: 1.0,
        turned: 60.0,
        carried: 3,
        ..Mine::default()
    }
}

fn of(m: Mine) -> f32 {
    share(&m, &won()).unwrap()
}

#[test]
fn whoever_took_no_part_gets_nothing() {
    let looked_in = Mine {
        present: 29.0,
        ..Mine::default()
    };
    assert_eq!(share(&looked_in, &won()), None);
    assert_eq!(GiantSave::default().settle(1, &won(), &looked_in, 5), None);
    // One lantern, or half a minute, is a part.
    let one = Mine {
        carried: 1,
        ..looked_in
    };
    assert!(share(&one, &won()).is_some());
    let stood = Mine {
        present: LONG,
        ..Mine::default()
    };
    assert_eq!(of(stood), 0.5, "but standing about is the least there is");
}

#[test]
fn every_kind_of_work_is_a_full_share_and_none_decides() {
    let here = Mine {
        present: LONG,
        ..Mine::default()
    };
    // Only cranking and carrying.
    let helper = Mine {
        turned: 110.0,
        carried: 4,
        ..here
    };
    assert!(of(helper) >= 1.0, "{}", of(helper));
    // A share of damage beyond the fair one brings nothing more.
    let fair = Mine { blows: 1.0, ..here };
    let raw = Mine {
        blows: 40.0,
        ..here
    };
    assert_eq!(of(fair), of(raw));
    assert!(
        of(raw)
            < of(Mine {
                blows: 1.0,
                ..helper
            })
    );
    // Any of them alone is worth the same.
    for one in [
        Mine {
            turned: 400.0,
            ..here
        },
        Mine {
            carried: 60,
            ..here
        },
        Mine {
            guarded: 60,
            ..here
        },
        Mine { raised: 9, ..here },
    ] {
        assert_eq!(of(one), of(raw), "{one:?}");
        assert!((0.9..=1.05).contains(&of(one)));
    }
    // More of anything never costs something, and everything together is the most.
    let all = Mine {
        blows: 9.0,
        turned: 400.0,
        carried: 60,
        guarded: 60,
        raised: 9,
        ..here
    };
    assert_eq!(of(all), 1.2);
}

#[test]
fn the_time_one_was_there_is_what_counts() {
    // The last two minutes of eight, with a hand in everything.
    let late = Mine {
        present: 120.0,
        blows: 0.25,
        turned: 20.0,
        carried: 1,
        ..Mine::default()
    };
    assert!((0.95..1.2).contains(&of(late)), "{}", of(late));
    // The same in eight minutes is less.
    let slow = Mine {
        present: LONG,
        ..late
    };
    assert!(of(slow) < of(late));
    // One blow at the very end is no fight's work.
    let snipe = Mine {
        present: 4.0,
        blows: 0.01,
        ..Mine::default()
    };
    assert!(of(snipe) < 0.65, "{}", of(snipe));
}

#[test]
fn nothing_odd_comes_of_odd_numbers() {
    for v in [f32::NAN, f32::INFINITY, -5.0, 0.0, 1e30] {
        let m = Mine {
            present: v,
            blows: v,
            turned: v,
            carried: 1,
            ..Mine::default()
        };
        for secs in [f32::NAN, -1.0, 0.0, 400.0] {
            let o = Outcome {
                won: false,
                secs,
                hold: v,
                level: 0,
                dusk: 0,
            };
            let s = share(&m, &o).unwrap();
            assert!((0.5..=1.2).contains(&s), "{v} {secs}: {s}");
            let pay = GiantSave::default().settle(1, &o, &m, 0).unwrap();
            assert!(pay.coins < 1000);
        }
    }
}

#[test]
fn the_gifts_come_in_their_order_and_none_is_missed() {
    let mut s = GiantSave::default();
    let mut got = Vec::new();
    // (Days apart: nothing runs out.)
    let days = [3, 4, 9, 10, 40, 41, 400, 401];
    for (n, day) in days.into_iter().enumerate() {
        let p = s.settle(n as u64, &won(), &busy(), day).unwrap();
        assert_eq!(p.first_ever, n == 0);
        assert!(p.first_today);
        assert_eq!(p.loot_rolls, FIRST_ROLLS);
        assert_eq!(p.gifts.len(), if n == 0 { 3 } else { 1 });
        got.extend(p.gifts);
        // Another one on the same day: no gift.
        let p = s.settle(100 + n as u64, &won(), &busy(), day).unwrap();
        assert!(!p.first_today && p.gifts.is_empty());
        assert_eq!(p.loot_rolls, AGAIN_ROLLS);
    }
    assert_eq!(got, Gift::ALL);
    // Everything had: one more roll instead.
    let p = s.settle(50, &won(), &busy(), 900).unwrap();
    assert!(p.first_today && p.gifts.is_empty());
    assert_eq!(p.loot_rolls, FIRST_ROLLS + 1);
    assert_eq!(s.wins, 17);
}

#[test]
fn a_fight_is_paid_once() {
    let mut s = GiantSave::default();
    assert!(s.settle(7, &won(), &busy(), 1).is_some());
    let back = |s: &GiantSave| {
        let json = serde_json::to_string(s).unwrap();
        serde_json::from_str::<GiantSave>(&json).unwrap()
    };
    let mut s = back(&s);
    assert!(s.settle(7, &won(), &busy(), 1).is_none());
    assert!(s.settle(7, &won(), &busy(), 2).is_none(), "on no other day");
    // The last ones are remembered.
    for n in 8..200 {
        s.settle(n, &won(), &busy(), 1).unwrap();
    }
    assert_eq!(s.settled.len(), SETTLED_KEPT);
    assert!(s.settle(199, &won(), &busy(), 1).is_none());
}

#[test]
fn whoever_reconnects_goes_on_with_what_they_did() {
    let mut s = GiantSave::default();
    s.keep(3, busy());
    let json = serde_json::to_string(&s).unwrap();
    let mut s: GiantSave = serde_json::from_str(&json).unwrap();
    assert_eq!(s.mine(3), busy());
    assert_eq!(s.mine(4), Mine::default());
    s.settle(3, &won(), &busy(), 1).unwrap();
    assert_eq!(s.mine(3), Mine::default());
    s.keep(3, busy());
    assert!(s.under_way.is_none(), "it is over");
}

#[test]
fn a_defeat_pays_by_how_far_it_came_down_and_costs_no_first_win() {
    let lost = |hold| Outcome {
        won: false,
        hold,
        ..won()
    };
    let mut s = GiantSave::default();
    let near = s.settle(1, &lost(0.05), &busy(), 1).unwrap();
    let far = s.settle(2, &lost(0.9), &busy(), 1).unwrap();
    assert!(near.coins > 4 * far.coins && far.coins > 0);
    assert_eq!((near.loot_rolls, near.gifts.len()), (0, 0));
    assert!(!near.first_today && s.wins == 0 && s.day.is_none());
    let win = s.settle(3, &won(), &busy(), 1).unwrap();
    assert!(win.first_ever && win.first_today && win.gifts.len() == 3);
    let again = s.settle(4, &won(), &busy(), 1).unwrap();
    assert!(near.coins < again.coins && near.xp < again.xp);
}

#[test]
fn what_a_call_costs() {
    let mut s = GiantSave::default();
    assert_eq!(s.call_costs(1000), CALL_COINS);
    s.called(1000, 1);
    // It broke off: once free. So is the one after a defeat.
    assert!(!s.broke_off(2) && s.broke_off(1) && !s.broke_off(1));
    assert_eq!(s.call_costs(1000), 0);
    s.called(1000, 3);
    assert_eq!(s.call_costs(1000), CALL_COINS, "once");
    s.had_it(3);
    s.lost(1000);
    assert_eq!(s.call_costs(1000 + FREE_AFTER_LOSS - 1), 0);
    assert_eq!(s.call_costs(1000 + FREE_AFTER_LOSS), CALL_COINS);
    s.called(1001, 4);
    assert_eq!(s.call_costs(1002), CALL_COINS, "the next call, not all");
    // What came to its end, or was left, was what was paid for.
    s.had_it(4);
    assert!(!s.broke_off(4));
    // A free call that is owed outlives the end of any other fight, and one that is free anyway.
    s.called(1500, 5);
    assert!(s.broke_off(5));
    s.had_it(6);
    s.lost(2000);
    s.called(2001, 7);
    s.had_it(7);
    assert_eq!(s.call_costs(9000), 0);
    s.called(9000, 8);
    assert_eq!(s.call_costs(9000), CALL_COINS);
    // A clock that was a year ahead.
    s.lost(40_000_000);
    assert_eq!(s.call_costs(10_000), CALL_COINS);
}

/// Won a moment before the game was closed: it is paid by the next one.
#[test]
fn a_win_is_kept_until_it_is_paid() {
    let mut c = Character::new("Quick");
    c.giant.keep(7, busy());
    c.giant.won = Some((7, won()));
    let mut c = Character::from_json(&c.to_json()).unwrap();
    let (fight, o) = c.giant.won.expect("kept");
    let m = c.giant.mine(fight);
    let pay = c.giant.settle(fight, &o, &m, 3).expect("paid");
    assert!(pay.first_ever && c.giant.won.is_none());
    assert!(c.giant.settle(fight, &o, &m, 3).is_none());
}

/// Going between worlds whose clocks differ doesn't make two days of one.
#[test]
fn a_day_that_is_over_is_no_new_one() {
    let mut s = GiantSave::default();
    let mut first = |fight, day| s.settle(fight, &won(), &busy(), day).unwrap().first_today;
    assert!(first(1, 100) && first(2, 101));
    assert!(!first(3, 100) && !first(4, 101));
    assert!(first(5, 102));
    // (A clock that was years ahead once doesn't hold it up for years.)
    assert!(first(6, 3000) && first(7, 103) && !first(8, 103));
}

#[test]
fn a_save_loads_whatever_is_in_it() {
    // An unused one isn't written; an old save has none.
    let c = Character::new("Old");
    let json = c.to_json();
    assert!(!json.contains("\"giant\""));
    assert!(Character::from_json(&json).unwrap().giant.is_empty());
    let with = |giant: Value| {
        let mut v: Value = serde_json::from_str(&json).unwrap();
        v["character"]["giant"] = giant;
        Character::from_json(&v.to_string()).unwrap().giant
    };
    // One of a newer game: what it knows more is left out, the rest stays.
    let s = with(serde_json::json!({
        "wins": 3, "day": 12, "settled": [1, "two", 3], "had": ["title", "moon", "kettle"],
        "credit": true, "free_until": -4, "under_way": [9, {"present": 50.0, "sang": 4}], "songs": 2
    }));
    assert_eq!(
        (s.wins, s.day, s.credit, s.free_until),
        (3, Some(12), true, 0)
    );
    assert_eq!(s.settled, [1, 3]);
    assert_eq!(s.had, BTreeSet::from([Gift::Title, Gift::Kettle]));
    assert_eq!(s.mine(9).present, 50.0);
    for odd in [Value::Null, Value::from(5), serde_json::json!([1, 2])] {
        assert!(with(odd).is_empty());
    }
    // There and back.
    let mut c = Character::new("New");
    c.giant.settle(1, &won(), &busy(), 1);
    c.giant.keep(2, busy());
    let back = Character::from_json(&c.to_json()).unwrap();
    assert_eq!(back.giant, c.giant);
}

#[test]
fn every_gift_exists_and_names_its_source() {
    for g in Gift::ALL {
        assert_eq!(Gift::from_id(g.id()), Some(g));
        assert_eq!(serde_json::to_value(g).unwrap(), g.id());
        let words = g.describe();
        assert!(
            words.len() > 12 && !words.contains('_') && words.is_ascii(),
            "{words}"
        );
        let kinds = [
            g == Gift::Title,
            g.item().is_some(),
            g.furnishing().is_some(),
            g.cosmetic().is_some(),
        ];
        assert_eq!(kinds.iter().filter(|k| **k).count(), 1, "{g:?}");
        if let Some(id) = g.item() {
            assert_eq!(source::Source::of(id), Some(source::Source::Giant));
            assert!(item_def(id).is_some());
        }
        if let Some(key) = g.furnishing() {
            let f = crate::logic::lodging::catalog::catalog().get(key).unwrap();
            assert!(
                matches!(&f.source, crate::logic::lodging::catalog::Source::Giant { gift } if gift == g.id())
            );
        }
    }
    // And nothing else comes from here.
    let looks = catalog().items.iter().map(|i| &i.source);
    let pets = catalog().companions.iter().map(|c| &c.source);
    let from_here = looks.chain(pets).filter(|s| s.kind == SourceKind::Giant);
    assert_eq!(from_here.count(), 5);
    let set = catalog().set("lost_property").unwrap();
    assert_eq!(set.pieces.len(), 4);
    assert!(crate::logic::compendium::title_name(TITLE).is_some() && title_from(TITLE).is_some());
}

/// The looks, the companion and the furnishings follow the list of what was had, also in a game whose
/// account forgot them; and a second character of the account gets what it lacks.
#[test]
fn an_account_and_its_characters() {
    let (mut a, mut c) = (Account::default(), Character::new("Ada"));
    for n in 0..8 {
        c.giant.settle(n, &won(), &busy(), n as u32).unwrap();
    }
    assert!(sync(&mut a, &mut c), "the title");
    assert!(!sync(&mut a, &mut c));
    let got = crate::logic::cosmetic_catalog::claim_earned(&mut a, &c);
    for g in Gift::ALL.into_iter().filter_map(Gift::cosmetic) {
        assert!(
            a.cosmetics.contains(&g) && got.iter().any(|e| e.key == g),
            "{g}"
        );
    }
    let rooms = crate::logic::lodging::claim_earned(&a, &mut c, &BTreeSet::new());
    assert!(rooms.contains(&"thumbprint".to_owned()) && rooms.contains(&"lost_door".to_owned()));
    // Somebody else of the account.
    let mut b = Character::new("Bo");
    sync(&mut a, &mut b);
    assert!(!b.giant.met(), "it has never been down there");
    let mut got = Vec::new();
    for n in 0..4 {
        let p = b.giant.settle(n, &won(), &busy(), n as u32).unwrap();
        assert_eq!(p.first_ever, n == 0);
        got.push(p.gifts);
    }
    assert_eq!(
        got,
        [
            vec![Gift::Thumbprint, Gift::DeepPockets],
            vec![Gift::OwedAndPaid],
            vec![Gift::LostDoor],
            vec![]
        ]
    );
}

#[test]
fn the_named_pieces_are_a_rumour_until_one_was_there() {
    let (mut c, book) = (Character::new("T"), Compendium::default());
    assert_eq!(source::known(1733, &c, &book), Known::Rumour);
    c.giant.keep(1, busy());
    assert_eq!(source::known(1733, &c, &book), Known::Heard);
    let line = source::odds_line(source::Source::Giant, 0);
    assert!(!line.contains("1 in") && line.contains("Not a matter of luck"));
}

#[test]
fn what_is_carried_and_waved_is_noted() {
    notes::take();
    lantern_brought();
    waved_back();
    assert_eq!(
        notes::take(),
        [
            notes::Note::Add("lamp_bearers", 1),
            notes::Note::Add("it_waved", 1)
        ]
    );
}

/// Paid for, and it never came: the next call is free, also if that is heard of only after another call.
#[test]
fn a_call_that_came_to_nothing_is_owed() {
    let mut s = GiantSave::default();
    s.called(1000, 7);
    assert_eq!(s.call_costs(1000), CALL_COINS);
    s.called(2000, 8);
    assert_eq!(s.call_costs(2000), 0, "7 never came to its end");
    s.called(3000, 9);
    assert!(s.broke_off(9) && !s.broke_off(9));
    s.called(4000, 10);
    s.had_it(10);
    s.called(5000, 11);
    assert_eq!(s.call_costs(5000), CALL_COINS);
}
