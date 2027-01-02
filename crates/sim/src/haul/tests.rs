use super::chores::{Chore, chore};
use super::road::{CAGE, Kind, What, WorkKind};
use super::run::{Act, Did, LYING, Now, One, Run, Stage};
use super::*;
use crate::zone::{Cell, TILE};
use std::collections::BTreeSet;

const DT: f32 = 1.0 / 30.0;

fn id(seed: u32) -> HaulId {
    HaulId::new(seed, 30)
}

#[test]
fn ids_go_round() {
    for (seed, level) in [(0, 1), (0xffff_ffff, 50), (0x1f, 20)] {
        let i = HaulId::new(seed, level);
        assert_eq!(HaulId::parse(&i.zone_id()), Some(i));
        assert!(i.zone_id().len() <= coop_protocol::MAX_ZONE_LEN);
        assert!(coop_protocol::is_run_zone(&i.zone_id()));
    }
    for bad in [
        "haul-",
        "haul-1",
        "haul-1-0",
        "haul-1-33",
        "haul-01-2",
        "haul-1-2-3",
        "haul-+1-2",
        "haul-g-1",
    ] {
        assert_eq!(HaulId::parse(bad), None, "{bad}");
    }
}

#[test]
fn every_road_has_its_ends_six_places_and_a_rest() {
    let mut seen = BTreeSet::new();
    for seed in 0..120 {
        let r = Road::build(&id(seed * 7919));
        let kinds: Vec<Kind> = r.pieces.iter().map(|p| p.kind).collect();
        assert_eq!(kinds.len(), 10);
        assert_eq!((kinds[0], kinds[4]), (Kind::Start, Kind::Rest));
        assert_eq!((kinds[8], kinds[9]), (Kind::Hoist, Kind::End));
        let set: BTreeSet<Kind> = kinds.iter().copied().collect();
        assert_eq!(set.len(), 10, "one comes twice: {kinds:?}");
        seen.extend(r.pieces.iter().map(|p| (p.kind, p.shape)));
        assert_eq!(r, Road::build(&id(seed * 7919)));
        assert!(r.stops.windows(2).all(|s| s[0].x < s[1].x));
        assert!(r.lamps.len() <= 32);
        assert_eq!(r.stops.last().unwrap().what, What::End);
    }
    let all = Road::of_all(&id(1));
    assert_eq!(seen.len(), all.pieces.len(), "a shape never turns up");
    assert!(Kind::SET.iter().all(|k| {
        let n = all.pieces.iter().filter(|p| p.kind == *k).count();
        (2..=3).contains(&n)
    }));
}

/// Everything stands on something, in the open, with room for a head.
#[test]
fn what_stands_on_the_road_stands_on_something() {
    let r = Road::of_all(&id(5));
    let z = &r.zone;
    let check = |what: &str, at: V2| {
        let (x, y) = ((at.x / TILE) as i32, (at.y / TILE) as i32);
        let piece = r.piece_at(at.x).unwrap().1;
        let say = format!(
            "{what} at tile {} of {:?} {}",
            x - (piece.x0 / TILE) as i32,
            piece.kind,
            piece.shape
        );
        assert_ne!(z.cell(x, y), Cell::Air, "{say} hangs in the air");
        assert_eq!(z.cell(x, y - 1), Cell::Air, "{say} is in the rock");
        assert_eq!(z.cell(x, y - 2), Cell::Air, "{say} has no headroom");
    };
    r.spots.iter().for_each(|s| check("a cask", s.at));
    r.lamps.iter().for_each(|l| check("a lamp", *l));
    for w in r.works.iter().filter(|w| w.kind != WorkKind::Cage) {
        check("a winch", w.at);
    }
    for s in r.stops.iter() {
        check("a stop", r.cart(s.x, 0.0, 0));
    }
    // The cart has headroom everywhere.
    let mut x = r.from;
    while x < r.stops.last().unwrap().x {
        let at = r.cart(x, 0.0, 0);
        for up in 1..5 {
            let c = z.cell((x / TILE) as i32, (at.y / TILE - 0.6) as i32 - up);
            assert_ne!(c, Cell::Solid, "{:?} at {x}", r.piece_at(x).unwrap().1);
        }
        x += TILE;
    }
}

/// Hands that do what there is to do, without legs: each is where it is wanted after `walk` seconds.
struct Party {
    n: usize,
    /// What each does, and how long until it is there.
    at: Vec<(V2, f32)>,
}

fn play(seed: u32, n: usize, party: Party, secs: f32) -> (Run, Road, f32) {
    play_with(seed, n, party, secs, Others::Work)
}

/// What everybody but the first does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Others {
    Work,
    /// Along with her, and no hand on anything.
    Follow,
    /// They stand where they came in.
    Away,
}

fn play_with(seed: u32, n: usize, mut party: Party, secs: f32, others: Others) -> (Run, Road, f32) {
    let road = Road::build(&id(seed));
    let mut run = Run::new(&road, seed);
    let mut foes: Vec<(V2, f32)> = Vec::new();
    let mut t = 0.0;
    party.at = vec![(V2::new(road.from, 0.0), 0.0); party.n];
    while t < secs && !run.stage().over() {
        t += DT;
        let mut did = Vec::new();
        let cart = road.cart(run.s.x, run.s.lift, run.s.stop);
        // Who fights: a foe takes one pair of hands four seconds.
        let guards = (n / 3).max(1) as f32;
        if let Some(f) = foes.first_mut() {
            f.1 -= DT * guards;
        }
        foes.retain(|f| f.1 > 0.0);
        let mut ones = Vec::new();
        for (i, h) in party.at.iter_mut().enumerate() {
            let who = PlayerId(i as u32 + 1);
            let Chore { at: want, act } = chore(&run.s, &road, who, h.0, i, n);
            let far = (want - h.0).length();
            // (A hundred px a second, as the crow flies; climbing takes longer.)
            let away = i > 0 && others == Others::Away;
            let step = if away { 0.0 } else { 75.0 * DT };
            h.0 = if far <= step {
                want
            } else {
                h.0 + (want - h.0) * (step / far)
            };
            let one = One {
                id: who,
                feet: h.0,
                stands: true,
                walks: true,
            };
            ones.push(one);
            if let Some((a, arg)) = act.filter(|_| i == 0 || others == Others::Work)
                && far < 20.0
                && (t * 2.0).fract() < DT * 2.0
            {
                run.act(one, a, arg, &road, &mut did);
            }
        }
        let at: Vec<V2> = foes.iter().map(|f| f.0).collect();
        let now = Now {
            people: &ones,
            foes: &at,
        };
        run.tick(DT, &now, &road, &mut did);
        for d in did {
            if let Did::Foes(all) = d {
                let c = V2::new(0.0, -20.0);
                foes.extend(all.iter().map(|_| (cart + c, 4.0)));
            }
        }
    }
    (run, road, t)
}

#[test]
fn hands_bring_her_there_alone_and_together() {
    for n in [1, 2, 3, 4, 8, 12, 16] {
        let mut times = Vec::new();
        for seed in [3, 77, 1234, 99_991, 5_000_011] {
            let p = Party { n, at: Vec::new() };
            let (run, road, t) = play(seed, n, p, 1800.0);
            let st = run.stop(&road).map(|s| s.what);
            assert_eq!(
                run.stage(),
                Stage::There,
                "{n} players, seed {seed}: stuck at {st:?}, {:?}",
                run.s
            );
            times.push(t / 60.0);
        }
        let mean = times.iter().sum::<f32>() / times.len() as f32;
        println!("{n} players: {times:.1?} min, mean {mean:.1}");
        assert!((5.0..16.0).contains(&mean), "{n}: {mean}");
    }
}

#[test]
fn nobody_lifts_a_hand_and_it_is_lost_in_stages() {
    // (Behind the start there is a gate nobody turns.)
    let gate = |s: &u32| Road::build(&id(*s)).pieces[1].kind == Kind::Gate;
    let road = Road::build(&id((0..99).find(gate).unwrap()));
    let mut run = Run::new(&road, 9);
    let me = One {
        id: PlayerId(1),
        feet: V2::new(road.from, road.height(road.from)),
        stands: true,
        walks: true,
    };
    let mut did = Vec::new();
    let now = Now {
        people: &[me],
        foes: &[],
    };
    // She waits for the first shoulder, for ever.
    for _ in 0..3000 {
        run.tick(DT, &now, &road, &mut did);
    }
    assert_eq!((run.stage(), run.s.oil), (Stage::Waits, 40.0));
    run.jump(3, &road);
    run.s.oil = 30.0;
    let from = run.s.x;
    let mut lamps = vec![Lamp::of(run.s.oil)];
    let (mut far, mut t) = (from, 0.0);
    while !run.stage().over() && t < 600.0 {
        t += DT;
        run.tick(DT, &now, &road, &mut did);
        let l = Lamp::of(run.s.oil);
        if *lamps.last().unwrap() != l {
            lamps.push(l);
        }
        far = far.max(run.s.x);
    }
    assert_eq!(lamps, [Lamp::Good, Lamp::Low, Lamp::Out]);
    assert_eq!(run.stage(), Stage::Lost);
    assert!(run.s.x < far, "she is dragged back");
    assert!(
        run.s.x >= road.stops[2].x - 1.0,
        "but not past what was seen to"
    );
    assert!(t > 120.0, "not one mistake and out: {t}");
}

#[test]
fn whoever_leaves_or_falls_lets_go_of_everything() {
    let road = Road::build(&id(4));
    let mut run = Run::new(&road, 4);
    let cask = road.spots[0].at;
    let one = |feet| One {
        id: PlayerId(7),
        feet,
        stands: true,
        walks: true,
    };
    let mut did = Vec::new();
    run.act(one(cask), Act::Take, 0, &road, &mut did);
    assert_eq!(run.s.loads.len(), 1);
    run.act(one(cask), Act::Take, 0, &road, &mut did);
    assert_eq!(run.s.loads.len(), 1, "one pair of hands, and it is empty");
    run.left(PlayerId(7), cask, &mut did);
    assert!(carried_by(&run.s, PlayerId(7)).is_none());
    let id = u32::from(run.s.loads[0].id);
    run.act(one(cask), Act::Take, LYING + id, &road, &mut did);
    assert!(carried_by(&run.s, PlayerId(7)).is_some());
    run.s.stage = Stage::Rolls as u8;
    run.fell(PlayerId(7), cask, &mut did);
    assert!(run.s.oil < 40.0 && carried_by(&run.s, PlayerId(7)).is_none());
    // A shoulder counts only at the cart.
    run.act(one(cask), Act::Push, 0, &road, &mut did);
    assert!(run.s.push.is_empty());
    let cart = road.cart(run.s.x, 0.0, 0);
    run.act(one(cart), Act::Push, 0, &road, &mut did);
    assert_eq!(run.s.push, [PlayerId(7)]);
    let now = Now {
        people: &[one(cask)],
        foes: &[],
    };
    run.tick(DT, &now, &road, &mut did);
    assert!(run.s.push.is_empty());
}

#[test]
fn a_bad_state_from_the_wire_is_tamed() {
    let road = Road::build(&id(2));
    let mut s = HaulSnap {
        stage: 200,
        x: f32::NAN,
        v: f32::INFINITY,
        oil: -4.0,
        stop: 255,
        works: vec![u16::MAX; 500],
        spots: vec![3; 1],
        ..Default::default()
    };
    tame(&mut s);
    assert!(s.x.is_finite() && s.v.is_finite() && s.works.len() <= 64);
    let run = Run::from(s, &road, 1);
    assert_eq!(run.s.spots.len(), road.spots.len());
    assert!(is_lit(&run.s, &road, road.zone.spawn));
}

/// Whoever is set down at the cart stands at her height, on something: on the road, in the cage, and where the one goes over into the other.
#[test]
fn one_is_set_down_at_her_side_all_along_the_road() {
    for seed in 0..40 {
        let r = Road::build(&id(seed * 7919));
        let hoist = r.stops.iter().position(|s| s.what == What::Hoist).unwrap();
        let mut s = Run::new(&r, 1).s.clone();
        let end = r.stops.last().unwrap().x;
        let mut spots: Vec<(f32, f32, usize)> = Vec::new();
        let mut x = r.from;
        while x < end {
            let stop = r.stops.iter().position(|s| s.x > x).unwrap();
            let up = if stop > hoist { r.rise } else { 0.0 };
            spots.push((x, up, stop));
            x += 5.0;
        }
        spots.extend((0..=r.rise as i32).map(|up| (r.stops[hoist].x, up as f32, hoist)));
        for (x, lift, stop) in spots {
            (s.x, s.lift, s.stop) = (x, lift, stop as u8);
            let (cart, at) = (r.cart(x, lift, s.stop), r.beside(&s));
            let d = at - cart;
            assert!(
                d.x.abs() < 45.0 && d.y.abs() < 24.0,
                "{seed}: {x} up {lift}: {cart:?} {at:?}"
            );
            let deck = r.cage(&s).filter(|c| (c.y - cart.y).abs() < 1.0);
            let on_deck = deck.is_some_and(|c| (c.x - at.x).abs() < CAGE - 4.0);
            let under = (0..3).any(|i| {
                let (cx, cy) = ((at.x / TILE) as i32, (at.y / TILE) as i32 + i);
                r.zone.cell(cx, cy) != Cell::Air
            });
            let hole = r.is_open(cart.x);
            assert!(
                on_deck || under || hole,
                "{seed}: {x} up {lift}: nothing under {at:?}"
            );
        }
    }
}

#[test]
fn a_fall_does_not_light_her_again() {
    let road = Road::build(&id(4));
    let mut run = Run::new(&road, 4);
    run.jump(4, &road);
    (run.s.oil, run.s.cold) = (0.0, 60.0);
    let mut did = Vec::new();
    run.fell(PlayerId(1), V2::new(run.s.x, 0.0), &mut did);
    assert_eq!(Lamp::of(run.s.oil), Lamp::Out);
    // (One that burns is never put out by a fall, either.)
    run.s.oil = 3.0;
    run.fell(PlayerId(1), V2::new(run.s.x, 0.0), &mut did);
    assert_eq!(Lamp::of(run.s.oil), Lamp::Low);
}

/// A can that has been lying by the road since the start is still that one after hundreds of others.
#[test]
fn no_two_things_on_the_road_have_one_number() {
    let road = Road::build(&id(4));
    let mut run = Run::new(&road, 4);
    let cask = road.spots[0].at;
    let one = |n| One {
        id: PlayerId(n),
        feet: cask,
        stands: true,
        walks: true,
    };
    let mut did = Vec::new();
    run.act(one(1), Act::Take, 0, &road, &mut did);
    for i in 0..600 {
        // (Somebody comes, takes one and pours it, so to speak.)
        run.tick(
            40.0,
            &Now {
                people: &[one(1), one(2)],
                foes: &[],
            },
            &road,
            &mut did,
        );
        run.act(one(2), Act::Take, 0, &road, &mut did);
        let all: BTreeSet<u8> = run.s.loads.iter().map(|l| l.id).collect();
        assert_eq!(all.len(), run.s.loads.len(), "after {i}");
        run.s.loads.retain(|l| l.by != Some(PlayerId(2)));
    }
}

/// Whoever takes a winch of the cage goes up with it, from whichever side they have reached for it.
#[test]
fn a_hand_on_the_cages_winch_stands_on_the_cage() {
    let r = Road::build(&id(7));
    let hoist = r.stops.iter().position(|s| s.what == What::Hoist).unwrap();
    let mut s = Run::new(&r, 1).s.clone();
    (s.x, s.stop) = (r.stops[hoist].x, hoist as u8);
    for lift in [0.0, 60.0] {
        s.lift = lift;
        let deck = r.cage(&s).unwrap();
        for w in (0..r.works.len()).filter(|w| r.works[*w].kind == WorkKind::Cage) {
            let at = r.work_at(w, &s).unwrap();
            assert!(r.aboard(&s, at), "where one is set down is on it");
        }
        assert!(r.aboard(&s, deck));
        // (Beside it the winch is within reach, too.)
        assert!(!r.aboard(&s, deck - V2::new(CAGE + 5.0, 0.0)));
        assert!(!r.aboard(&s, deck + V2::new(0.0, 48.0)));
    }
}

/// Oil somebody brings before anybody has pushed is the oil the start asks for: nobody waits at an empty cask for more.
#[test]
fn oil_brought_before_she_rolls_counts() {
    let road = Road::build(&id(4));
    let mut run = Run::new(&road, 4);
    let cart = road.cart(run.s.x, 0.0, 0);
    let one = |feet| One {
        id: PlayerId(1),
        feet,
        stands: true,
        walks: true,
    };
    let mut did = Vec::new();
    run.act(one(road.spots[0].at), Act::Take, 0, &road, &mut did);
    let people = [one(cart)];
    let now = Now {
        people: &people,
        foes: &[],
    };
    run.tick(DT, &now, &road, &mut did);
    assert!(run.s.loads.is_empty() && run.s.oil > 60.0);
    run.act(one(cart), Act::Push, 0, &road, &mut did);
    for _ in 0..3 {
        run.tick(DT, &now, &road, &mut did);
    }
    assert_eq!(run.stop(&road).map(|s| s.what), Some(What::Gate));
}

/// Nobody's absence costs a journey: one who works brings her home, whether the others only follow or aren't at their keys at all.
#[test]
fn one_who_works_is_enough_in_any_company() {
    for n in [2, 3, 4, 5, 8, 16] {
        for others in [Others::Follow, Others::Away] {
            for seed in [3, 77, 1234, 99_991] {
                let p = Party { n, at: Vec::new() };
                let (run, road, _) = play_with(seed, n, p, 1800.0, others);
                let st = run.stop(&road).map(|s| s.what);
                assert_eq!(
                    run.stage(),
                    Stage::There,
                    "{n}, {others:?}, {seed}: at {st:?}"
                );
            }
        }
    }
}

/// What one person has turned stays where it is when they have to fight, whoever else is there without a hand in it.
#[test]
fn what_one_has_turned_does_not_slip_while_the_others_are_away() {
    let road = Road::build(&id(4));
    for (away, slips) in [(true, false), (false, true)] {
        let mut run = Run::new(&road, 4);
        let h = road.stops.iter().position(|s| s.what == What::Hoist);
        run.jump(h.unwrap(), &road);
        (run.s.x, run.s.lift) = (road.stops[h.unwrap()].x, 100.0);
        let mut did = Vec::new();
        for i in 0..900 {
            let x = |n: u32| {
                run.s.x
                    + if (n == 1 || !away) && i % 60 < 30 {
                        20.0
                    } else {
                        0.0
                    }
            };
            let ones = [1, 2, 3, 4].map(|n| One {
                id: PlayerId(n),
                feet: V2::new(x(n), 0.0),
                stands: true,
                walks: true,
            });
            let now = Now {
                people: &ones,
                foes: &[],
            };
            if i == 750 {
                run.s.lift = 100.0;
            }
            run.tick(DT, &now, &road, &mut did);
        }
        assert_eq!(run.s.lift < 99.0, slips, "away: {away}, {}", run.s.lift);
    }
}

/// Foes that throw somebody about who isn't at their keys don't make a hand of them, and the dark sends what the others can keep off.
#[test]
fn whoever_is_only_knocked_about_is_no_hand() {
    // (Behind the start there is a gate nobody turns: she waits there.)
    let gate = |s: &u32| Road::build(&id(*s)).pieces[1].kind == Kind::Gate;
    let road = Road::build(&id((0..99).find(gate).unwrap()));
    let mut run = Run::new(&road, 4);
    run.jump(3, &road);
    let mut most = 0;
    for i in 0..3600 {
        let x = run.s.x + if i % 60 < 30 { 30.0 } else { 0.0 };
        let ones = [1, 2, 3, 4].map(|n| One {
            id: PlayerId(n),
            feet: V2::new(x, 0.0),
            stands: true,
            walks: n == 1,
        });
        let now = Now {
            people: &ones,
            foes: &[],
        };
        let mut did = Vec::new();
        run.tick(DT, &now, &road, &mut did);
        run.s.oil = 90.0;
        for d in did.iter().filter(|_| i > 700) {
            if let Did::Foes(all) = d {
                most = most.max(all.len());
            }
        }
    }
    assert_eq!((run.s.hands, most), (1, foes(1)));
}
