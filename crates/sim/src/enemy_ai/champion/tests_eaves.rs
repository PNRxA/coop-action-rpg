//! What only the mini-bosses of the Eaves have.

use super::super::tests_dusk::stage::{DT, World, fired, player, side};
use super::super::*;
use super::own_eaves::{
    self, NEST, OUT, SHUT, TOPS, drawers, hangs_low, holds, nest, nesting, pinched, rod, rung,
    until_turn,
};
use super::{danger, engaged, struck};

const DOWN: V2 = V2::new(0.0, 130.0);

/// Awake, over (or on) a floor between two walls, under a roof.
fn awake(key: &str) -> (EnemyBrain, World) {
    let def = catalog().by_name(key).unwrap();
    let mut b = EnemyBrain::new(def, V2::ZERO, 1);
    (b.max_hp, b.hp) = (100_000, 100_000);
    let mut w = World::at(V2::ZERO);
    w.span = (-240.0, 240.0);
    w.solids.push(Rect::new(-400.0, -260.0, 800.0, 32.0));
    b.take_hit_from(1, side(1.0));
    w.until(&mut b, &[V2::new(60.0, 0.0)], 3.0, |b| {
        engaged(b) && b.mode != Mode::Intro
    });
    b.hp = b.max_hp;
    (b, w)
}

/// Its next move is the `i`-th, and it makes it on somebody at `t`: until that is live.
fn makes(b: &mut EnemyBrain, w: &mut World, i: u8, t: V2) {
    b.mini.ready = [0.0; 3];
    for _ in 0..(60 * 30) {
        if b.mode == Mode::Chase {
            b.w = i;
        }
        w.step(b, &[t]);
        if b.mode == Mode::Attack && b.k == i {
            return;
        }
    }
    panic!(
        "{}: never made move {i} ({:?} {:?})",
        b.def.key, b.mode, b.n
    );
}

// ---------------------------------------------------------------------------------------------
// Old Bellpull
// ---------------------------------------------------------------------------------------------

#[test]
fn three_pulls_ring_the_bell_and_a_down_slash_is_two() {
    let t = V2::new(30.0, 0.0);
    for (blows, pulls) in [
        (&[side(1.0), side(1.0), side(1.0)][..], [1, 2, 0]),
        (&[DOWN, side(1.0)][..], [2, 0, 0]),
    ] {
        let (mut b, mut w) = awake("bellpull");
        // In the air no blow is a pull.
        b.take_hit_from(1, side(1.0));
        assert_eq!(b.meter, 0);
        for (i, knock) in blows.iter().enumerate() {
            makes(&mut b, &mut w, 0, t);
            w.until(&mut b, &[t], 4.0, hangs_low);
            assert!((b.t - 1.8).abs() < 0.05 && b.vulnerable());
            w.until(&mut b, &[t], 1.0, |b| b.t < 1.5);
            assert!(w.pos.y > -4.0, "low: {:?}", w.pos);
            b.take_hit_from(1, *knock);
            // Only the first of an opening.
            b.take_hit_from(1, *knock);
            b.take_hit(1);
            assert_eq!(b.meter, pulls[i]);
            if i + 1 < blows.len() {
                assert!(!rung(&b));
                w.until(&mut b, &[t], 4.0, |b| b.mode == Mode::Chase);
            }
        }
        assert!(rung(&b) && b.vulnerable() && b.t > 3.0);
        assert_eq!(b.sprite_anim(V2::ZERO), "rung");
    }
}

#[test]
fn its_fringe_flies_at_the_floor_where_it_was_marked() {
    let (mut b, mut w) = awake("bellpull");
    let t = V2::new(30.0, 0.0);
    b.mini.ready = [0.0; 3];
    for _ in 0..(60 * 20) {
        if b.mode == Mode::Chase {
            b.w = 2;
        }
        w.step(&mut b, &[t]);
        if b.winding_up() && b.k == 2 {
            break;
        }
    }
    assert!(b.winding_up() && b.t > 0.7);
    let marks = danger(&b, w.pos);
    let [super::Danger::Box(mark)] = marks[..] else {
        panic!("{marks:?}")
    };
    let mut live = 0.0;
    while b.attacking() {
        if let Some((r, ..)) = b.strike(w.pos) {
            live += DT;
            assert_eq!(r, mark);
            let c = mark.center().x;
            assert!(r.intersects(&player(V2::new(c + 38.0, 0.0))));
            assert!(
                !r.intersects(&player(V2::new(c + 45.0, 0.0))),
                "further off"
            );
            assert!(!r.intersects(&player(V2::new(c, -24.0))), "above it");
        }
        w.step(&mut b, &[t]);
    }
    assert!((0.85..0.95).contains(&live), "{live}");
    assert!(hangs_low(&b));
}

// ---------------------------------------------------------------------------------------------
// The Good Chair
// ---------------------------------------------------------------------------------------------

#[test]
fn it_scoops_up_whoever_stands_before_it_and_three_blows_free_them() {
    let t = V2::new(70.0, 0.0);
    let (mut b, mut w) = awake("wingchair");
    w.pos.x = 0.0;
    makes(&mut b, &mut w, 2, t);
    w.until(&mut b, &[t], 1.0, |b| holds(b).is_some());
    assert_eq!(holds(&b), Some(t));
    assert_eq!(b.sprite_anim(V2::ZERO), "shut");
    assert!(b.contact_damage().is_none() && b.strike(w.pos).is_none());
    for i in 0..3 {
        assert!(holds(&b).is_some(), "{i}");
        // (From inside, wherever they face.)
        b.take_hit_from(1, side(if i % 2 == 0 { 1.0 } else { -1.0 }));
        w.step(&mut b, &[t]);
    }
    assert!(holds(&b).is_none() && b.vulnerable());
    // Alone and helpless: it lets go by itself, after three pinches.
    let (mut b, mut w) = awake("wingchair");
    makes(&mut b, &mut w, 2, t);
    w.until(&mut b, &[t], 1.0, |b| holds(b).is_some());
    let (mut secs, mut pinches) = (0.0, 0);
    while holds(&b).is_some() {
        pinches = pinches.max(pinched(&b));
        w.step(&mut b, &[t]);
        secs += DT;
    }
    assert!(
        (secs - SHUT).abs() < 0.05 && pinches >= 2,
        "{secs} {pinches}"
    );
    let sprung = b.t;
    // Nobody there: sprung for twice as long.
    let (mut b, mut w) = awake("wingchair");
    makes(&mut b, &mut w, 2, t);
    w.until(&mut b, &[V2::new(150.0, 0.0)], 1.0, |b| {
        b.mode == Mode::Recover
    });
    assert!((b.t / sprung - 2.0).abs() < 0.1 && b.vulnerable());
}

#[test]
fn blows_from_behind_ring_on_its_frame() {
    let (mut b, _) = awake("wingchair");
    b.mode = Mode::Chase;
    b.t = 0.0;
    b.facing = 1;
    assert_eq!(b.worth(100, side(1.0)), 25, "it is pushed the way it faces");
    assert_eq!(b.worth(100, side(-1.0)), 100);
    assert_eq!(b.worth(100, DOWN), 100);
    b.mode = Mode::Recover;
    assert_eq!(b.worth(100, side(1.0)), 100, "sprung");
}

// ---------------------------------------------------------------------------------------------
// The Lodger
// ---------------------------------------------------------------------------------------------

#[test]
fn struck_out_of_the_air_it_leaves_a_nest_and_mends_in_it() {
    let t = V2::new(60.0, 0.0);
    let (mut b, mut w) = awake("housemartlet");
    w.until(&mut b, &[t], 3.0, |b| b.mode == Mode::Chase);
    for _ in 0..60 {
        w.step(&mut b, &[t]);
    }
    assert!(w.pos.y < -30.0 && nest(&b).is_none());
    // (The one that woke it doesn't count.)
    b.meter = 0;
    for i in 0..3 {
        assert_ne!(b.mode, Mode::Stunned, "{i}");
        b.take_hit_from(1, side(1.0));
    }
    assert!(b.mode == Mode::Stunned && b.vulnerable());
    let ev = w.step(&mut b, &[t]);
    let (at, blows) = nest(&b).unwrap();
    assert_eq!((at.y, blows), (0.0, 3));
    let shots = fired(&ev, NEST);
    assert_eq!(shots.len(), 1);
    assert!(shots[0].1 == V2::ZERO && w.shots[0].damage == 0 && w.shots[0].strikable);
    // It sinks onto the floor, and up again after a while.
    for _ in 0..90 {
        w.step(&mut b, &[t]);
    }
    assert!(w.pos.y > -3.0, "{:?}", w.pos);
    // Then it goes to its nest and mends.
    b.hp = b.max_hp / 2;
    makes(&mut b, &mut w, 2, t);
    w.until(&mut b, &[t], 2.0, nesting);
    assert!((w.pos - at).length() < 8.0);
    let hp = b.hp;
    let mut secs = 0.0;
    while nesting(&b) {
        w.step(&mut b, &[t]);
        secs += DT;
    }
    let pct = (b.hp - hp) * 100 / b.max_hp;
    assert!((2.9..3.1).contains(&secs) && pct == 18, "{secs} s, {pct} %");
    assert!(nest(&b).is_some(), "it is still there");
}

#[test]
fn three_blows_scatter_its_nest_with_it_inside_or_before() {
    let t = V2::new(60.0, 0.0);
    for inside in [false, true] {
        let (mut b, mut w) = awake("housemartlet");
        b.meter = 2;
        b.mode = Mode::Chase;
        b.take_hit_from(1, side(1.0));
        w.step(&mut b, &[t]);
        assert!(nest(&b).is_some());
        b.hp = b.max_hp / 2;
        if inside {
            makes(&mut b, &mut w, 2, t);
            w.until(&mut b, &[t], 2.0, nesting);
        }
        for i in 0..3 {
            assert_eq!(nest(&b).unwrap().1, 3 - i);
            // (On the thing itself, or on the bird in it.)
            if inside && i == 1 {
                b.take_hit_from(1, side(1.0));
            } else {
                struck(&mut b, NEST);
            }
            // It stands there to be struck again soon.
            let mut ev = Vec::new();
            for _ in 0..10 {
                ev.extend(w.step(&mut b, &[t]));
            }
            assert_eq!(fired(&ev, NEST).len(), usize::from(i < 2), "{inside} {i}");
        }
        assert!(nest(&b).is_none());
        assert!(
            !inside || b.mode == Mode::Stunned && b.vulnerable(),
            "it tumbles out"
        );
        // With none it keeps to its other moves.
        b.take_hit(1);
        for _ in 0..(60 * 20) {
            w.step(&mut b, &[t]);
            assert!(!(b.attacking() && b.n == AttackId::Own));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Tallboy
// ---------------------------------------------------------------------------------------------

#[test]
fn it_pulls_out_one_drawer_after_another_and_they_stay_out() {
    let t = V2::new(60.0, 0.0);
    let (mut b, mut w) = awake("tallboy");
    assert_eq!(b.worth(100, side(-1.0)), 35, "solid walnut");
    makes(&mut b, &mut w, 2, t);
    let mut at = Vec::new();
    let mut secs = 0.0;
    let mut heaps = 0;
    while b.mode == Mode::Attack {
        if let Some((r, ..)) = b.strike(w.pos) {
            let i = drawers(&b) - 1;
            if at.len() == i {
                at.push(secs);
            }
            assert!((r.pos.y + TOPS[i]).abs() < 0.1, "{r:?}");
            // (The top one only meets whoever jumps.)
            let up = if i == 2 { -20.0 } else { 0.0 };
            assert!(r.intersects(&player(w.pos + V2::new(40.0, up))) && i < 3);
            assert!(!r.intersects(&player(w.pos + V2::new(OUT + 10.0, 0.0))));
        }
        heaps += fired(&w.step(&mut b, &[t]), "tallboy_heap").len();
        secs += DT;
    }
    assert_eq!(at.len(), 3);
    assert!((at[1] - at[0] - 0.45).abs() < 0.03 && (at[2] - at[1] - 0.45).abs() < 0.03);
    assert_eq!(heaps, 3);
    // Out for four seconds: open from the front and from above, not from behind.
    assert!(drawers(&b) == 3 && b.vulnerable() && (b.t - 4.0).abs() < 0.05);
    assert_eq!(b.sprite_anim(V2::ZERO), "open");
    let f = f32::from(b.facing);
    let hurt = |knock: V2| {
        let mut b = b.clone();
        let hp = b.hp;
        b.take_hit_from(100, knock);
        hp - b.hp
    };
    assert_eq!((hurt(side(-f)), hurt(DOWN), hurt(side(f))), (130, 130, 35));
    // After its other moves it stays shut.
    w.until(&mut b, &[t], 6.0, |b| b.mode == Mode::Chase);
    assert_eq!(drawers(&b), 0);
    makes(&mut b, &mut w, 1, t);
    w.until(&mut b, &[t], 3.0, |b| b.mode == Mode::Recover);
    assert!(!b.vulnerable());
}

// ---------------------------------------------------------------------------------------------
// Half-Past
// ---------------------------------------------------------------------------------------------

/// Runs it for `secs`; `f` sees every tick.
fn runs(
    b: &mut EnemyBrain,
    w: &mut World,
    t: V2,
    secs: f32,
    mut f: impl FnMut(&mut EnemyBrain, &World),
) {
    for _ in 0..(secs / DT) as u32 {
        w.step(b, &[t]);
        f(b, w);
    }
}

#[test]
fn it_swings_on_the_shared_beat_and_stands_still_at_its_ends() {
    let t = V2::new(40.0, 0.0);
    // Whenever it was woken, two of them are at the same place at the same time.
    let (mut a, mut wa) = awake("halfpast");
    let (mut b, mut wb) = awake("halfpast");
    runs(&mut b, &mut wb, t, 1.3, |_, _| ());
    wb.clock = 100.0;
    wa.clock = 100.0;
    for (x, w) in [(&mut a, &mut wa), (&mut b, &mut wb)] {
        runs(x, w, t, 6.0, |_, _| ());
    }
    assert!(
        (wa.pos - wb.pos).length() < 4.0,
        "{:?} {:?}",
        wa.pos,
        wb.pos
    );
    let (mut lo, mut hi, mut low) = (0.0f32, 0.0f32, -999.0f32);
    runs(&mut a, &mut wa, t, 8.0, |_, w| {
        (lo, hi, low) = (lo.min(w.pos.x), hi.max(w.pos.x), low.max(w.pos.y));
        if until_turn(w.clock) < 0.05 {
            assert!(w.vel.length() < 40.0, "still at its ends: {:?}", w.vel);
            assert!(w.pos.x.abs() > 120.0);
        }
    });
    assert!(
        lo < -140.0 && hi > 140.0 && (-6.0..0.0).contains(&low),
        "{lo} {hi} {low}"
    );
    assert!(rod(&a).is_some_and(|p| p.x == 0.0 && p.y <= -190.0));
}

#[test]
fn its_blows_fall_at_the_ends_and_only_the_great_swing_hurts() {
    let t = V2::new(90.0, 0.0);
    let (mut b, mut w) = awake("halfpast");
    let mut seen = [0; 3];
    let mut was = b.mode;
    let mut fast = 0.0f32;
    runs(&mut b, &mut w, t, 60.0, |b, w| {
        let began = b.mode == Mode::Attack && was == Mode::Windup;
        was = b.mode;
        if began {
            seen[usize::from(b.k)] += 1;
            let left = until_turn(w.clock);
            assert!(!(0.06..1.94).contains(&left), "{left} from the turn");
        }
        assert!(b.contact_damage().is_none());
        if b.strike(w.pos).is_some() {
            assert_eq!(b.n, AttackId::Own);
            fast = fast.max(w.vel.x.abs());
        }
    });
    assert!(seen.iter().all(|n| *n >= 2), "{seen:?}");
    assert!((150.0..260.0).contains(&fast), "{fast}");
}

#[test]
fn a_blow_on_each_turn_shortens_it_until_it_stands_open() {
    // (A server's clock counts from 1970.)
    for clock in [0.0, 1_800_000_000.0] {
        shortens(clock);
    }
}

fn shortens(clock: f64) {
    let t = V2::new(60.0, 0.0);
    let (mut b, mut w) = awake("halfpast");
    w.clock = clock;
    runs(&mut b, &mut w, t, 6.0, |_, _| ());
    // In the middle of a swing nothing comes of it.
    while (until_turn(w.clock) - 1.0).abs() > 0.05 {
        w.step(&mut b, &[t]);
    }
    b.take_hit_from(1, side(1.0));
    assert_eq!(b.meter, 0);
    let mut widths = Vec::new();
    for n in 1..=5u8 {
        while until_turn(w.clock) > 0.1 {
            w.step(&mut b, &[t]);
        }
        widths.push(w.pos.x.abs());
        // Hammering away at one turn is one.
        for _ in 0..3 {
            b.take_hit_from(1, side(1.0));
        }
        assert_eq!(b.meter, n);
        for _ in 0..60 {
            w.step(&mut b, &[t]);
        }
    }
    assert!(widths.is_sorted_by(|a, b| a > b), "{widths:?}");
    assert!(b.mode == Mode::Stunned && b.vulnerable() && b.t > 2.5);
    runs(&mut b, &mut w, t, 1.0, |_, _| ());
    assert!(w.pos.x.abs() < 6.0, "it hangs still: {:?}", w.pos);
    w.until(&mut b, &[t], 4.0, |b| b.mode == Mode::Chase);
    assert_eq!(b.meter, 0, "wound up again");
    runs(&mut b, &mut w, t, 5.0, |_, _| ());
    while until_turn(w.clock) > 0.1 {
        w.step(&mut b, &[t]);
    }
    assert!(w.pos.x.abs() > 130.0);
}

/// Every one of them, struck now and then, by one or eight, for two minutes: no panic, nobody stuck, every move
/// warned of for long enough.
#[test]
fn they_fight_on_whoever_and_however_many_are_there() {
    for key in [
        "bellpull",
        "wingchair",
        "housemartlet",
        "tallboy",
        "halfpast",
    ] {
        for players in [1usize, 8] {
            let (mut b, mut w) = awake(key);
            w.players = players as u32;
            let (mut calm, mut told) = (0.0f32, 0);
            for i in 0..(60 * 120) {
                let ts: Vec<V2> = (0..players)
                    .map(|p| V2::new((i as f32 * 0.006 + p as f32).sin() * 200.0, 0.0))
                    .collect();
                if i % 37 == 0 {
                    b.take_hit_from(1, side(if i % 2 == 0 { 1.0 } else { -1.0 }));
                    b.hp = b.max_hp;
                }
                for e in w.step(&mut b, &ts) {
                    if let BrainEvent::Telegraph { secs, .. } = e {
                        assert!(secs >= 0.55, "{key}: {secs}");
                        (calm, told) = (0.0, told + 1);
                    }
                }
                calm += DT;
                assert!(calm < 14.0, "{key}: stuck in {:?} {:?}", b.mode, b.n);
                assert!(w.pos.x.abs() < 242.0 && w.pos.y < 3.0);
            }
            assert!(told > 16, "{key}: {told}");
            assert!(own_eaves::holds(&b).is_none() || key == "wingchair");
        }
    }
}
