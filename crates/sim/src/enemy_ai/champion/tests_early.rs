//! The own things of the mini-bosses of the Mossy Ruins and the Crystal Caverns (docs/MINIBOSSES.md).

use super::super::*;
use super::own_early::*;
use super::tests::play;
use super::*;

const SIDE: V2 = V2::new(60.0, -10.0);
const DOWN: V2 = V2::new(0.0, 60.0);
const DT: f32 = 1.0 / 60.0;

/// Awake and ready, struck once from its left.
fn awake(key: &str) -> EnemyBrain {
    let d = catalog().kinds.iter().find(|k| k.key == key).unwrap();
    let mut b = EnemyBrain::new(d, V2::ZERO, 10);
    b.take_hit_from(1, SIDE);
    let mut pos = V2::ZERO;
    // (Nothing of its own begins while it rises.)
    play(&mut b, &mut pos, V2::new(200.0, 0.0), WAKE + 0.05);
    b.hp = b.max_hp / 2;
    b
}

/// In the middle of its own move, `into` s after it went live, aimed at `t`.
fn at_own(b: &mut EnemyBrain, t: V2, into: f32) -> Vec<BrainEvent> {
    let i = params(b)
        .moves
        .iter()
        .position(|m| m.pattern == Pattern::Own)
        .unwrap();
    b.k = i as u8;
    let foes = [t];
    let s = Sense::new(DT, V2::ZERO, &foes);
    let m = &params(b).moves[i];
    let aim = own::aim(b, &s, t).unwrap_or_else(|| lock(m, &s, t));
    b.begin_windup(AttackId::Own, DT, aim);
    own::windup(b, &s, &foes);
    let mut pos = V2::ZERO;
    let mut ev = play(b, &mut pos, t, 1.5 * DT);
    ev.extend(play(b, &mut pos, t, into));
    ev
}

/// What a client makes of it that only has the wire.
fn puppet(b: &EnemyBrain) -> EnemyBrain {
    let mut c = EnemyBrain::new(b.def, b.home, 10);
    (c.hp, c.facing) = (b.hp, b.facing);
    c.restore(&b.wire());
    c
}

fn fired(ev: &[BrainEvent], key: &str) -> Vec<(V2, f32)> {
    ev.iter()
        .filter_map(|e| match e {
            BrainEvent::Fire {
                kind, pos, delay, ..
            } if *kind == projectile_id(key) => Some((*pos, *delay)),
            _ => None,
        })
        .collect()
}

#[test]
fn only_tollbars_smash_takes_toll_and_never_much() {
    let mut b = awake("tollbar");
    assert!(!takes_toll(&b));
    at_own(&mut b, V2::new(40.0, 0.0), 0.1);
    assert!(takes_toll(&b) && takes_toll(&puppet(&b)));
    assert!(b.strike(V2::ZERO).is_some());
    (b.k, b.n) = (0, AttackId::Cleave);
    assert!(!takes_toll(&b));
    assert_eq!(toll(0, 3), 0);
    assert_eq!(toll(10, 3), 1);
    assert_eq!(toll(500, 3), 10);
    assert_eq!(toll(1_000_000, 3), 12);
}

#[test]
fn mother_tangle_drinks_unless_three_blows_choke_her() {
    let mut b = awake("tangle");
    let hp = b.hp;
    at_own(&mut b, V2::new(40.0, 0.0), 1.1);
    assert!(drinking(&b) && drinking(&puppet(&b)));
    let two = 2 * (b.max_hp as f32 * 0.04).ceil() as i32;
    assert_eq!(b.hp - hp, two, "4 % every half second");
    play(&mut b, &mut V2::ZERO.clone(), V2::new(40.0, 0.0), 1.6);
    assert_eq!(b.mode, Mode::Recover);
    assert_eq!(b.hp - hp, two / 2 * 5, "five gulps in all");

    let mut b = awake("tangle");
    at_own(&mut b, V2::new(40.0, 0.0), 0.2);
    b.take_hit_from(1, SIDE);
    b.take_hit_from(1, SIDE);
    assert!(drinking(&b));
    assert_eq!(puppet(&b).meter, 2, "everyone sees how many");
    b.take_hit_from(1, SIDE);
    assert_eq!(b.mode, Mode::Stunned);
    let hp = b.hp;
    play(&mut b, &mut V2::ZERO.clone(), V2::new(40.0, 0.0), 2.0);
    assert_eq!(b.hp, hp, "choked: no more of it");
}

#[test]
fn the_cracked_bell_rings_only_from_above() {
    let mut b = awake("clapper");
    b.mode = Mode::Chase;
    let hp = b.hp;
    b.take_hit_from(100, SIDE);
    assert_eq!(hp - b.hp, 40, "bronze");
    assert_eq!(b.mode, Mode::Chase);
    let hp = b.hp;
    b.take_hit_from(100, DOWN);
    assert_eq!(hp - b.hp, 100, "the crown");
    assert_eq!(b.mode, Mode::Stunned);
    let hp = b.hp;
    b.take_hit_from(100, SIDE);
    assert_eq!(hp - b.hp, 130, "ringing it is open all round");
    // Once in seven seconds.
    let mut pos = V2::ZERO;
    play(&mut b, &mut pos, V2::new(900.0, 0.0), 2.4);
    b.lonely_t = 0.0;
    b.take_hit_from(1, DOWN);
    assert_ne!(b.mode, Mode::Stunned);
    assert!(!crown_ready(&puppet(&b)));
    play(&mut b, &mut pos, V2::new(60.0, 0.0), 4.8);
    assert!(crown_ready(&b) && crown_ready(&puppet(&b)));
    b.take_hit_from(1, DOWN);
    assert_eq!(b.mode, Mode::Stunned);
}

#[test]
fn the_bells_spin_stays_inside_its_mark() {
    let mut b = awake("clapper");
    let t = V2::new(80.0, 0.0);
    at_own(&mut b, t, 0.0);
    let Danger::Box(mark) = danger(&b, V2::ZERO)[0] else {
        panic!("no box");
    };
    let mut pos = V2::ZERO;
    while b.mode == Mode::Attack {
        if let Some((r, ..)) = b.strike(pos) {
            assert!(r.pos.x >= mark.pos.x - 1.0);
            assert!(r.pos.x + r.size.x <= mark.pos.x + mark.size.x + 4.0);
            assert!(r.size.y <= 20.0, "low enough to be jumped");
        }
        play(&mut b, &mut pos, t, 1.5 * DT);
    }
    assert!(pos.x > 120.0, "it crossed the floor: {}", pos.x);
}

#[test]
fn the_draught_pulls_those_in_front_and_then_bites() {
    let mut b = awake("siphon");
    let t = V2::new(100.0, 0.0);
    at_own(&mut b, t, 0.5);
    let p = puppet(&b);
    let pull = |at: V2| draught_pull(&p, V2::ZERO, at);
    assert!(drawing(&p));
    assert!(pull(t) < -30.0, "towards its mouth");
    assert!(
        pull(V2::new(10.0, 0.0)).abs() < 100.0,
        "a run (120) gets away"
    );
    assert_eq!(pull(V2::new(-40.0, 0.0)), 0.0, "behind it is calm");
    assert_eq!(pull(V2::new(400.0, 0.0)), 0.0);
    assert_eq!(b.strike(V2::ZERO), None, "it doesn't bite yet");
    assert!(!danger(&p, V2::ZERO).is_empty(), "but shows where it will");
    play(&mut b, &mut V2::ZERO.clone(), t, 1.4);
    assert!(b.strike(V2::ZERO).is_some() && !drawing(&b));
    play(&mut b, &mut V2::ZERO.clone(), t, 0.3);
    assert_eq!(b.mode, Mode::Recover, "hiccups");
}

/// The Eavesdropper with somebody at `at`, who then stands still for `secs`.
fn still_for(b: &mut EnemyBrain, at: V2, secs: f32) {
    b.cd = 9.0;
    play(b, &mut V2::ZERO.clone(), at, secs);
}

#[test]
fn the_eavesdropper_goes_by_ear() {
    let mut b = awake("eavesdrop");
    (b.mode, b.cd) = (Mode::Chase, 9.0);
    // Two of them: the one far off walks, the near one stands.
    let near = V2::new(-30.0, 0.0);
    let mut far = V2::new(100.0, 0.0);
    for _ in 0..90 {
        far.x += 100.0 * DT;
        let foes = [near, far];
        b.tick(&Sense::new(DT, V2::ZERO, &foes));
    }
    assert_eq!(b.spot, Some(far), "whoever moves");
    assert_eq!(puppet(&b).spot, Some(far));
    // It stands still: at first it is still known where, then only where it was.
    let foes = [near, far];
    for _ in 0..30 {
        b.tick(&Sense::new(DT, V2::ZERO, &foes));
    }
    assert_eq!(b.spot, Some(far));
    for _ in 0..9 {
        b.tick(&Sense::new(DT, V2::ZERO, &foes));
    }
    let s = b.spot.unwrap();
    assert!((far.x - s.x) > 35.0, "aims where it was: {s:?} of {far:?}");
    // The near one strikes it: that is heard.
    b.take_hit_from(1, V2::new(60.0, 0.0));
    b.tick(&Sense::new(DT, V2::ZERO, &foes));
    assert_eq!(b.spot, Some(near));
}

#[test]
fn silence_makes_the_eavesdropper_lean_in_open() {
    let mut b = awake("eavesdrop");
    b.mode = Mode::Chase;
    let t = V2::new(80.0, 0.0);
    still_for(&mut b, t, 0.1);
    still_for(&mut b, t, 1.0);
    assert!(!b.vulnerable());
    still_for(&mut b, t, 0.4);
    let p = puppet(&b);
    assert!(listening(&b) && b.vulnerable() && p.vulnerable());
    assert_eq!(p.sprite_anim(V2::ZERO), "tired");
    // A step, and it is up again.
    still_for(&mut b, t + V2::new(5.0, 0.0), 0.05);
    assert!(!listening(&b));
    // Nobody stirs at all: in the end it strikes out all the same.
    b.cd = 0.0;
    let ev = play(&mut b, &mut V2::ZERO.clone(), t, 6.0);
    assert!(ev.iter().any(|e| matches!(e, BrainEvent::Telegraph { .. })));
}

#[test]
fn three_blows_while_it_hangs_low_cut_the_thread() {
    let mut b = awake("wickweaver");
    let mut pos = V2::new(0.0, -74.0);
    // High up blows don't count.
    b.mode = Mode::Chase;
    for _ in 0..4 {
        b.take_hit_from(1, SIDE);
    }
    assert_eq!((b.meter, b.mode), (0, Mode::Chase));
    let t = V2::new(20.0, 0.0);
    b.cd = 0.0;
    b.w = 0;
    while !hangs_low(&b) || b.mode != Mode::Recover {
        play(&mut b, &mut pos, t, 1.5 * DT);
    }
    assert!(
        (-30.0..-16.0).contains(&pos.y),
        "low, legs clear: {}",
        pos.y
    );
    (b.mode, b.k) = (Mode::Windup, 0);
    let floor = danger(&puppet(&b), pos);
    assert_eq!(floor, [Danger::Spot(V2::new(b.aim.x, 0.0))]);
    b.mode = Mode::Recover;
    play(&mut b, &mut pos, t, 0.6);
    assert!(pos.y < -10.0, "it hangs there");
    b.take_hit_from(1, SIDE);
    b.take_hit_from(1, SIDE);
    assert_eq!(puppet(&b).meter, 2);
    b.take_hit_from(1, SIDE);
    assert_eq!(b.mode, Mode::Stunned);
    assert!((b.t - 3.0).abs() < 0.01);
    play(&mut b, &mut pos, t, 1.0);
    assert_eq!(pos.y, 0.0, "on its back on the floor");
    play(&mut b, &mut pos, V2::new(200.0, 0.0), 2.6);
    assert!(pos.y < -40.0, "up again on a new thread: {}", pos.y);
}

#[test]
fn the_swing_drips_on_its_marks() {
    let mut b = awake("wickweaver");
    let t = V2::new(30.0, 0.0);
    let ev = at_own(&mut b, t, 1.7);
    let marks: Vec<f32> = {
        let mut c = b.clone();
        (c.mode, c.t) = (Mode::Windup, 0.5);
        danger(&puppet(&c), V2::ZERO)
            .iter()
            .map(|d| match d {
                Danger::Spot(p) => p.x,
                _ => panic!("{d:?}"),
            })
            .collect()
    };
    let drops = fired(&ev, "wickweaver_wax");
    assert_eq!(drops.len(), 3);
    for (p, _) in drops {
        assert!(marks.iter().any(|m| (m - p.x).abs() < 1.0), "{p:?}");
    }
    assert!(b.contact_damage().is_none());
}

#[test]
fn sevenfolds_change_places_and_only_one_is_true() {
    let mut b = awake("sevenfold");
    assert_eq!(images(&b), Some([-APART, APART]));
    let t = V2::new(100.0, 0.0);
    let mut seen = std::collections::BTreeSet::new();
    let mut pos = V2::ZERO;
    for _ in 0..8 {
        // The three places stay; which one is the true one changes.
        let places = |b: &EnemyBrain, at: V2| {
            let mut v: Vec<i32> = images(b).unwrap().map(|x| (at.x + x) as i32).to_vec();
            v.push(at.x as i32);
            v.sort_unstable();
            v
        };
        let (was, slot) = (places(&b, pos), b.meter);
        (b.k, b.mode, b.t, b.r, b.n) = (2, Mode::Attack, 0.5, 0, AttackId::Own);
        play(&mut b, &mut pos, t, 1.5 * DT);
        assert_ne!(b.meter, slot);
        assert_eq!(places(&b, pos), was);
        assert_eq!(images(&puppet(&b)), images(&b));
        assert!(b.strike(pos).is_none() && b.contact_damage().is_none());
        seen.insert(b.meter);
        play(&mut b, &mut pos, t, 0.13);
    }
    assert_eq!(seen.len(), 3);
    b.mode = Mode::Idle;
    b.phase = 0;
    assert_eq!(images(&b), None, "asleep there is one");
}

#[test]
fn a_false_place_must_have_a_floor() {
    let mut b = awake("sevenfold");
    let solids = [Rect::new(-30.0, 0.0, 130.0, 16.0)];
    let footing = footing::Footing {
        solids: &solids,
        platforms: &[],
        gates: &[],
        span: (-500.0, 500.0),
    };
    let foes = [V2::new(50.0, 0.0)];
    for _ in 0..5 {
        b.meter = 1;
        (b.k, b.mode, b.t, b.r, b.n) = (2, Mode::Attack, 0.5, 0, AttackId::Own);
        let mut s = Sense::new(DT, V2::ZERO, &foes);
        s.footing = Some(footing);
        let d = b.tick(&s);
        assert_eq!(d.snap, Some(V2::new(APART, 0.0)));
        b.clock += 0.37;
    }
}

#[test]
fn everything_the_heron_does_happens_twice() {
    let mut b = awake("echoheron");
    let t = V2::new(50.0, 0.0);
    // A cleave: the same place again, `ECHO` later.
    (b.k, b.n, b.mode, b.t, b.facing) = (0, AttackId::Cleave, Mode::Windup, DT, 1);
    let hit = b.front_box(current(&b).unwrap().hit, V2::ZERO);
    let ev = play(&mut b, &mut V2::ZERO.clone(), t, 2.5 * DT);
    let notes = fired(&ev, "echoheron_note");
    assert_eq!(notes.len(), 2);
    for (p, delay) in &notes {
        assert_eq!(*delay, ECHO);
        assert!(hit.contains(*p), "{p:?} outside {hit:?}");
    }
    // Its own move: three notes, each heard again where it fell.
    let mut b = awake("echoheron");
    let mut ev = at_own(&mut b, t, 1.3);
    ev.extend(play(&mut b, &mut V2::ZERO.clone(), t, 0.7));
    let notes: Vec<V2> = fired(&ev, "echoheron_note").iter().map(|n| n.0).collect();
    assert_eq!(notes.len(), 6, "{notes:?}");
    for p in &notes {
        assert_eq!(notes.iter().filter(|q| *q == p).count() % 2, 0);
    }
}

#[test]
fn ten_blows_open_the_clutchstone() {
    let mut b = awake("clutchstone");
    b.mode = Mode::Chase;
    b.meter = 0;
    let hp = b.hp;
    b.take_hit_from(100, SIDE);
    assert_eq!(hp - b.hp, 35);
    for _ in 0..8 {
        b.take_hit_from(1, SIDE);
    }
    assert_eq!((b.mode, puppet(&b).meter), (Mode::Chase, 9));
    b.take_hit_from(1, SIDE);
    assert_eq!(b.mode, Mode::Stunned);
    assert_eq!(puppet(&b).sprite_anim(V2::ZERO), "bare");
    let hp = b.hp;
    b.take_hit_from(100, SIDE);
    assert_eq!(hp - b.hp, 130, "the heart");
    let mut pos = V2::ZERO;
    play(&mut b, &mut pos, V2::new(200.0, 0.0), 5.8);
    assert_eq!(b.mode, Mode::Stunned);
    play(&mut b, &mut pos, V2::new(200.0, 0.0), 0.3);
    assert_ne!(b.mode, Mode::Stunned);
    assert_eq!((b.meter, b.worth(100, SIDE)), (0, 35), "shut again");
}

#[test]
fn the_snuffer_darkens_the_hall_until_struck_three_times() {
    let mut b = awake("snuffer");
    let t = V2::new(40.0, 0.0);
    at_own(&mut b, t, 0.1);
    let p = puppet(&b);
    assert!((dark_left(&p) - 4.9).abs() < 0.15, "{}", dark_left(&p));
    b.take_hit_from(1, SIDE);
    b.take_hit_from(1, SIDE);
    let p = puppet(&b);
    assert!(dark_left(&p) > 4.5 && dark_blows(&p) == 2);
    b.take_hit_from(1, SIDE);
    assert_eq!((dark_left(&b), b.mode), (0.0, Mode::Stunned));

    // Left alone it lasts five seconds, for a zone made again too.
    let mut b = awake("snuffer");
    at_own(&mut b, t, 2.0);
    let mut c = puppet(&b);
    for b in [&mut b, &mut c] {
        let mut pos = V2::ZERO;
        play(b, &mut pos, t, 2.6);
        assert!(dark_left(b) > 0.0);
        play(b, &mut pos, t, 0.6);
        assert_eq!(dark_left(b), 0.0);
    }
}

#[test]
fn in_the_dark_the_snuffer_steps_up_to_someone() {
    let mut b = awake("snuffer");
    let t = V2::new(230.0, 0.0);
    at_own(&mut b, t, 0.1);
    let mut pos = V2::ZERO;
    let mut stepped = None;
    for _ in 0..240 {
        let was = pos;
        let ev = play(&mut b, &mut pos, t, 1.5 * DT);
        if (pos - was).length() > 40.0 {
            stepped = Some(pos);
            assert!(dark_left(&b) > 0.0);
            assert!(!b.attacking(), "never into a blow");
        }
        if let Some(BrainEvent::Telegraph { secs, .. }) = ev.first()
            && stepped.is_some()
        {
            assert!(*secs >= 0.55, "the blow is still announced");
            break;
        }
    }
    let at = stepped.expect("it stayed where it was");
    assert!((at.x - t.x).abs() < 60.0, "{at:?}");
}
