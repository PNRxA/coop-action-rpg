//! Foes against what a player's body and weapons can do, with the real controller: that their moves can be
//! avoided (also with heavy feet) and answered. (How foes behave by themselves is tested in `crates/sim`.)

use super::daylight::Daylight;
use super::enemy_ai::rebounder;
use super::enemy_ai::rouse::{FAR, RANGED_LOOKS};
use super::enemy_ai::scales::{self, eye_box, eye_open, tilt, tipped};
use super::enemy_ai::{
    AttackId, BrainEvent, EnemyBrain, Footing, Mode, SNIPER_LOCK, Sense, catalog, crusher, defs,
    footing, keeper, projectile_def, projectile_id,
};
use super::math::{Rect, V2};
use super::movement::{Contacts, Controller, MoveInput, MoveParams};
use super::projectile::{Projectile, Step};
use super::ranged::ranged;
use super::stats::WeaponClass;
use super::weight::{HEAVY, LIGHT};

#[path = "../../../sim/src/enemy_ai/tests_dusk/stage.rs"]
mod stage;
use stage::*;

/// How late a person sees something.
const LATE: f32 = 0.25;

impl World {
    /// Whether anything of the foe's touches a player at `feet`.
    fn hurts(&self, b: &EnemyBrain, feet: V2) -> bool {
        let me = player(feet);
        self.shots.iter().any(|p| p.live() && p.touches(&me))
            || (b.contact_damage().is_some() && b.contact_rect(self.pos).intersects(&me))
            || b.strike(self.pos).is_some_and(|s| s.0.intersects(&me))
    }
}

/// A player on flat ground, moved by the real controller with the weight the foe gives them.
struct Hero {
    feet: V2,
    vel: V2,
    c: Controller,
    /// Weight whatever the foe says.
    weight: Option<f32>,
    jumped: bool,
}

impl Hero {
    fn at(x: f32) -> Self {
        Self {
            feet: V2::new(x, 0.0),
            vel: V2::ZERO,
            c: Controller::default(),
            weight: None,
            jumped: false,
        }
    }

    /// One frame: run (`x`), and whether jump is held.
    fn step(&mut self, b: &EnemyBrain, w: &World, x: f32, jump: bool) {
        self.c.weight =
            self.weight
                .unwrap_or_else(|| match crusher::weight_near(b, w.pos, self.feet) {
                    heavy if heavy > 1.0 => heavy,
                    _ => tilt(b, w.pos).map_or(1.0, |t| t.weight_at(self.feet.x)),
                });
        let input = MoveInput {
            x,
            jump_pressed: jump && !self.jumped,
            jump_held: jump,
            ..Default::default()
        };
        self.jumped = jump;
        let on = Contacts {
            on_floor: self.feet.y >= 0.0,
            wall: 0,
        };
        self.vel = self.c.step(DT, &input, on, self.vel).0;
        self.feet += self.vel * DT;
        if self.feet.y >= 0.0 {
            self.feet.y = 0.0;
            self.vel.y = self.vel.y.min(0.0);
        }
        self.feet.x = self.feet.x.clamp(w.span.0 + 5.0, w.span.1 - 5.0);
    }
}

#[test]
fn a_bound_is_left_on_foot_and_its_wave_jumped() {
    // (Off the mark, then a hop as the wave comes.)
    let t = V2::new(80.0, 0.0);
    let mut b = brain("thudkin");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &[t], 2.0, |b| b.winding_up());
    let (mut h, mut clock, mut hit) = (Hero::at(80.0), 0.0, false);
    while b.mode != Mode::Idle {
        w.step(&mut b, &[h.feet]);
        clock += DT;
        let near = w.shots.iter().any(|p| (p.pos.x - h.feet.x).abs() < 30.0);
        let run = if clock > LATE && h.feet.x < 128.0 {
            1.0
        } else {
            0.0
        };
        let up = near || h.vel.y < 0.0;
        h.step(&b, &w, run, up);
        hit |= w.hurts(&b, h.feet);
    }
    assert!(!hit);
    // Standing still is a hit.
    let mut b = brain("thudkin");
    let mut w = World::at(V2::ZERO);
    let mut hit = false;
    for _ in 0..180 {
        w.step(&mut b, &[t]);
        hit |= w.hurts(&b, t);
    }
    assert!(hit);
}

#[test]
fn its_line_follows_then_stands_still_and_stepping_off_it_is_enough() {
    let t = V2::new(180.0, 0.0);
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -70.0));
    w.until(&mut b, &[t], 3.0, |b| b.winding_up());
    let (mut h, mut hit, mut still) = (Hero::at(t.x), false, None);
    for _ in 0..150 {
        w.step(&mut b, &[h.feet]);
        let locked = b.winding_up() && b.t <= SNIPER_LOCK;
        if locked {
            let at = *still.get_or_insert(b.aim);
            assert_eq!(b.aim, at, "locked");
        }
        let go = still.is_some() && (b.t < SNIPER_LOCK - LATE || !b.winding_up());
        let run = if go && h.feet.x > 110.0 { -1.0 } else { 0.0 };
        h.step(&b, &w, run, false);
        hit |= w.hurts(&b, h.feet);
    }
    assert!(still.is_some() && !hit);
    // Standing on it: hit.
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -70.0));
    let mut hit = false;
    for _ in 0..240 {
        w.step(&mut b, &[t]);
        hit |= w.hurts(&b, t);
    }
    assert!(hit);
}

#[test]
fn a_press_is_stepped_out_of_with_heavy_feet_and_not_jumped() {
    let near = [V2::new(26.0, 0.0)];
    let start = || {
        let mut b = brain("lodehulk");
        let mut w = World::at(V2::ZERO);
        w.until(&mut b, &near, 3.0, |b| b.winding_up());
        (b, w)
    };
    let run = |x: f32, jump: bool| {
        let (mut b, mut w) = start();
        let (mut h, mut clock) = (Hero::at(26.0), 0.0);
        while b.mode != Mode::Recover {
            w.step(&mut b, &[h.feet]);
            clock += DT;
            let go = clock > LATE;
            h.step(&b, &w, if go { x } else { 0.0 }, go && jump);
            if w.hurts(&b, h.feet) {
                return true;
            }
        }
        false
    };
    assert!(!run(1.0, false), "step out");
    assert!(run(0.0, false), "stay");
    assert!(run(0.0, true), "in the air too");
    // Poised.
    let (mut b, _) = start();
    b.take_hit_from(1, side(-1.0));
    assert!(b.winding_up());
}

// ---------------------------------------------------------------------------------------------
// The Eaves
// ---------------------------------------------------------------------------------------------

/// One of the Eaves' foes from its first wind-up of `a` at a player at `x` until it is over it: whether that player,
/// who does what `keys` say (seconds since the warning, the foe, where one is) from [`LATE`] on, is struck.
/// `players` more stand about.
fn met(
    key: &str,
    a: AttackId,
    x: f32,
    others: &[f32],
    keys: impl Fn(f32, &EnemyBrain, &World, V2) -> (f32, bool),
) -> bool {
    let mut b = brain(key);
    let mut w = World::at(V2::ZERO);
    w.span = (-170.0, 170.0);
    w.players = 1 + others.len() as u32;
    let feet = |h: V2| -> Vec<V2> {
        let all = others.iter().map(|x| V2::new(*x, 0.0));
        std::iter::once(h).chain(all).collect()
    };
    if a == AttackId::Pins {
        b.take_hit_from(1, side(1.0));
        for _ in 0..12 {
            w.step(&mut b, &[]);
        }
        b.take_hit_from(1, side(1.0));
    }
    let start = V2::new(x, 0.0);
    if !(b.winding_up() && b.n == a) {
        // (Whatever else it does until then is another test's.)
        w.until(&mut b, &feet(start), 9.0, |b| b.winding_up() && b.n == a);
        w.shots.clear();
        if a == AttackId::Strike {
            // (It may not have marched into whoever stood there and was never pushed.)
            w.pos.x = w.pos.x.min(x - b.size().x / 2.0 - 8.0);
        }
    }
    let (mut h, mut clock) = (Hero::at(x), 0.0);
    while clock < 12.0 && (b.attacking() || !w.shots.is_empty()) {
        w.step(&mut b, &feet(h.feet));
        clock += DT;
        let (run, jump) = if clock > LATE {
            keys(clock, &b, &w, h.feet)
        } else {
            (0.0, false)
        };
        h.step(&b, &w, run, jump);
        if w.hurts(&b, h.feet) {
            return true;
        }
    }
    false
}

/// Up as soon as something that runs along the floor is this near, and down again.
fn hops(b: &EnemyBrain, w: &World, me: V2) -> bool {
    let near = |x: f32, v: f32, half: f32| {
        let d = me.x - x;
        d * v > 0.0 && d.abs() < half + v.abs() * 0.16
    };
    me.y < 0.0
        || w.shots
            .iter()
            .any(|p| p.vel.y == 0.0 && near(p.pos.x, p.vel.x, 13.0))
        || b.mode == Mode::Attack && near(w.pos.x, w.vel.x, b.size().x / 2.0 + 5.0)
}

/// (Further off than whoever is meant.)
const CROWD: [f32; 7] = [-160.0, -150.0, -140.0, -130.0, 140.0, 150.0, 160.0];

/// Every move of the Eaves' foes: standing there is a hit, and the plain answer is enough, alone and with
/// seven others about, wherever it caught one.
#[test]
fn every_move_of_the_eaves_is_answered() {
    let off = |to: f32| move |_: f32, _: &EnemyBrain, _: &World, _: V2| (to, false);
    for others in [&[][..], &CROWD[..]] {
        for x in [40.0f32, 60.0, 80.0] {
            assert!(met("dustkin", AttackId::Tumble, x, others, off(0.0)), "{x}");
            assert!(
                !met("dustkin", AttackId::Tumble, x, others, |_, b, w, me| (
                    0.0,
                    hops(b, w, me)
                )),
                "{x}"
            );
        }
        for x in [30.0f32, 60.0, 95.0] {
            assert!(met("douser", AttackId::Snuff, x, others, off(0.0)), "{x}");
            for to in [-1.0, 1.0] {
                // (Not back through it.)
                if to > 0.0 || x > 80.0 {
                    assert!(
                        !met("douser", AttackId::Snuff, x, others, |_, _, _, me| {
                            (if (me.x - x).abs() < 40.0 { to } else { 0.0 }, false)
                        }),
                        "{x} {to}"
                    );
                }
            }
        }
        for x in [20.0f32, 30.0, 36.0] {
            assert!(met("swathe", AttackId::Billow, x, others, off(0.0)), "{x}");
            assert!(!met("swathe", AttackId::Billow, x, others, off(1.0)), "{x}");
        }
        for x in [60.0f32, 110.0] {
            assert!(met("castor", AttackId::Run, x, others, off(0.0)), "{x}");
            assert!(
                !met("castor", AttackId::Run, x, others, |_, b, w, me| {
                    // (While it sits against the wall one comes down and lets go of the key; close by, one is up
                    // again before it is off.)
                    let sits = rebounder::bouncing(b);
                    let back = b.cd < 0.3 && (me.x - w.pos.x).abs() < 70.0;
                    (0.0, if sits { back } else { hops(b, w, me) })
                }),
                "{x}"
            );
        }
        for x in [22.0f32, 29.0] {
            assert!(met("pincushion", AttackId::Jab, x, others, off(0.0)), "{x}");
            assert!(
                !met("pincushion", AttackId::Jab, x, others, off(1.0)),
                "{x}"
            );
            assert!(
                // (A step back, and they go over one's head.)
                x > 25.0 || met("pincushion", AttackId::Pins, x, others, off(0.0)),
                "{x}"
            );
            assert!(
                !met("pincushion", AttackId::Pins, x, others, |_, _, _, me| {
                    (if me.x < 76.0 { 1.0 } else { 0.0 }, false)
                }),
                "{x}"
            );
        }
        for x in [27.0f32, 60.0, 110.0] {
            assert!(
                met("quarterjack", AttackId::Strike, x, others, off(0.0)),
                "{x}"
            );
            assert!(
                !met("quarterjack", AttackId::Strike, x, others, |_, b, w, me| {
                    // Out from under the hammer first (the warning is long enough to get well clear), then
                    // over the ring.
                    (
                        if me.x - w.pos.x < 84.0 { 1.0 } else { 0.0 },
                        me.x - w.pos.x > 78.0 && hops(b, w, me),
                    )
                }),
                "{x}"
            );
        }
        assert!(met(
            "quarterjack",
            AttackId::Shoulder,
            22.0,
            others,
            off(0.0)
        ));
        assert!(!met(
            "quarterjack",
            AttackId::Shoulder,
            22.0,
            others,
            off(1.0)
        ));
    }
}

/// The frames (from now) on which pressing jump, held, gets a standing player past everything the
/// boss does until it recovers and its shots are gone.
fn good_jumps(b: &EnemyBrain, w: &World, x: f32, weight: f32) -> Vec<u32> {
    let run = |press: Option<u32>| {
        let (mut b, mut h) = (b.clone(), Hero::at(x));
        let mut w = World {
            shots: w.shots.clone(),
            solids: w.solids.clone(),
            platforms: Vec::new(),
            gates: Vec::new(),
            allies: Vec::new(),
            day: None,
            ..*w
        };
        h.weight = Some(weight);
        for i in 0..240u32 {
            if b.mode == Mode::Idle {
                b.cd = 9.0;
            }
            w.step(&mut b, &[V2::new(x, 0.0)]);
            h.step(&b, &w, 0.0, press.is_some_and(|p| i >= p));
            if w.hurts(&b, h.feet) {
                return false;
            }
        }
        true
    };
    assert!(!run(None), "standing still is a hit (x {x})");
    (0..150).filter(|p| run(Some(*p))).collect()
}

/// The longest run of consecutive frames in `v`.
fn window(v: &[u32]) -> usize {
    let (mut best, mut n) = (0, 0);
    let mut last = None;
    for f in v {
        n = if last == Some(f.wrapping_sub(1)) {
            n + 1
        } else {
            1
        };
        best = best.max(n);
        last = Some(*f);
    }
    best
}

/// The wind-up the boss itself gives an attack in `phase`.
fn scales_windup(phase: u8, a: AttackId) -> f32 {
    let bp = &catalog().by_name("counterpoise").unwrap().ai.boss;
    let w = match a {
        AttackId::Pan => bp.pan_windup,
        AttackId::Swing => bp.swing_windup,
        _ => bp.whirl_windup,
    };
    (w / bp.phase_speed[usize::from(phase) - 1].sqrt()).max(0.45)
}

#[test]
fn a_heavy_jump_clears_the_waves_with_time_to_spare() {
    // How high it is: the numbers the waves are fitted to.
    let mut h = Hero::at(0.0);
    h.weight = Some(HEAVY);
    let (b, w) = (boss(), World::arena());
    let mut top = 0.0f32;
    for _ in 0..60 {
        h.step(&b, &w, 0.0, true);
        top = top.max(-h.feet.y);
    }
    assert!((29.0..37.0).contains(&top), "{top}");
    for phase in 1..=3 {
        for x in [180.0, 280.0] {
            let (mut b, mut w) = boss_at(phase, AttackId::Pan, V2::new(x, 0.0));
            w.until(&mut b, &[V2::new(x, 0.0)], 2.0, LIVE);
            for (weight, need) in [(HEAVY, 7), (1.0, 12), (LIGHT, 20)] {
                let n = window(&good_jumps(&b, &w, x, weight));
                println!("phase {phase} at {x}, weight {weight}: {n} frames");
                assert!(n >= need, "phase {phase} at {x}, weight {weight}: {n}");
            }
        }
    }
}

#[test]
fn a_pan_marks_where_it_drops_and_the_spot_is_left_in_time() {
    for phase in 1..=3 {
        for dir in [-1.0, 1.0] {
            let (mut b, mut w) = boss_at(phase, AttackId::Pan, V2::new(60.0, 0.0));
            b.t = scales_windup(phase, AttackId::Pan);
            let mark = scales::marked(&b).unwrap();
            assert_eq!(mark, V2::new(b.def.ai.boss.pan_at, 0.0));
            let (mut h, mut clock) = (Hero::at(mark.x), 0.0);
            let mut struck = false;
            let mut still = false;
            while b.mode != Mode::Recover {
                w.step(&mut b, &[h.feet]);
                clock += DT;
                h.step(&b, &w, if clock > LATE { dir } else { 0.0 }, false);
                if let Some((r, ..)) = b.strike(w.pos) {
                    struck |= r.intersects(&player(h.feet));
                    still |= r.intersects(&player(mark));
                }
            }
            assert!(still, "it falls on the mark");
            assert!(!struck, "phase {phase} to {dir}: {:?}", h.feet);
        }
    }
    // Three times harder: it drops twice in phase 3, with a telegraph each.
    let (mut b, mut w) = boss_at(3, AttackId::Pan, V2::new(60.0, 0.0));
    b.k = 2;
    let ev = w.until(&mut b, &[V2::new(60.0, 0.0)], 5.0, OVER);
    assert_eq!(fired(&ev, "pan_wave").len(), 4);
    assert!(telegraphs(&ev)[0].1 >= 0.45);
}

#[test]
fn a_swing_is_jumped_or_stood_behind() {
    for phase in 1..=3 {
        for x in [30.0, 55.0, 85.0] {
            let (mut b, w) = boss_at(phase, AttackId::Swing, V2::new(x, 0.0));
            b.t = scales_windup(phase, AttackId::Swing);
            // (Close by its body would touch us: only the sweep counts here.)
            let mut c = b.clone();
            let mut wc = World::arena();
            let mut behind = false;
            while c.mode != Mode::Recover {
                wc.step(&mut c, &[V2::new(x, 0.0)]);
                behind |= c
                    .strike(wc.pos)
                    .is_some_and(|s| s.0.intersects(&player(V2::new(-x, 0.0))));
            }
            assert!(!behind);
            if x > 40.0 {
                let n = window(&good_jumps(&b, &w, x, 1.0));
                println!("swing phase {phase} at {x}: {n} frames");
                assert!(n >= 8, "phase {phase} at {x}: {n}");
            }
        }
    }
}

#[test]
fn a_whirl_crosses_the_arena_low_enough_to_jump() {
    let t = V2::new(-150.0, 0.0);
    let (mut b, mut w) = boss_at(3, AttackId::Whirl, t);
    w.pos.x = 200.0;
    w.until(&mut b, &[t], 2.0, LIVE);
    let body = b.contact_rect(w.pos);
    assert!(body.size.y <= 40.0 && body.size.x >= 60.0, "{body:?}");
    assert_eq!(b.contact_damage().unwrap().0, b.scale_damage(b.def.attack));
    assert!(b.hurt_rect(w.pos).size.y < 60.0, "folded: hit it low");
    let n = window(&good_jumps(&b, &w, t.x, 1.0));
    println!("whirl: {n} frames");
    assert!(n >= 8, "{n}");
    w.until(&mut b, &[t], 4.0, OVER);
    assert!(w.pos.x < -200.0, "to the far side: {}", w.pos.x);
}

/// The Caretaker awake in `phase` at the middle of its arena, about to do `a` to a player at `x`, with the wind-up it
/// gives itself.
fn keeper_at(phase: u8, a: AttackId, x: f32) -> (EnemyBrain, World) {
    let mut b = brain("caretaker");
    let bp = &b.def.ai.boss;
    let half = bp.arena_half;
    b.phase = phase;
    b.r = (0..)
        .find(|r| {
            let p = &bp.patterns[usize::from(phase) - 1];
            p[usize::from(*r) % p.len()] == a.name()
        })
        .unwrap();
    let mut w = World::at(V2::ZERO);
    w.span = (-half, half);
    w.until(&mut b, &[V2::new(x, 0.0)], 3.0, |b| b.winding_up());
    assert_eq!(b.n, a);
    (b, w)
}

#[test]
fn the_caretakers_broom_is_jumped_or_stood_behind() {
    for phase in 1..=3 {
        for (a, x) in [
            (AttackId::Broom, 60.0),
            (AttackId::Broom, 88.0),
            (AttackId::Broom, 200.0),
            (AttackId::Beat, 170.0),
            (AttackId::Beat, 300.0),
        ] {
            let (b, w) = keeper_at(phase, a, x);
            let n = window(&good_jumps(&b, &w, x, 1.0));
            println!("{a:?} phase {phase} at {x}: {n} frames");
            assert!(n >= 8, "{a:?} phase {phase} at {x}: {n}");
        }
    }
    // The run comes past twice: how many frames of notice there is room for, jumping both times as early.
    let clears = |lead: f32| {
        let (mut b, mut w) = keeper_at(3, AttackId::SpringClean, 150.0);
        let mut h = Hero::at(150.0);
        while b.attacking() {
            w.step(&mut b, &[h.feet]);
            let d = h.feet.x - w.pos.x;
            let near = d * w.vel.x > 0.0 && d.abs() < lead;
            h.step(&b, &w, 0.0, near || h.feet.y < 0.0 && h.vel.y < 0.0);
            if w.hurts(&b, h.feet) {
                return false;
            }
        }
        true
    };
    let frame = keeper::clean_speed(&brain("caretaker")) * DT;
    let good: Vec<u32> = (0..60)
        .filter(|i| clears(f32::from(*i as u8) * frame))
        .collect();
    println!("clean: {} frames", window(&good));
    assert!(window(&good) >= 7, "{good:?}");
}

#[test]
fn a_beat_marks_where_it_falls_and_the_spot_is_left_in_time() {
    for phase in 1..=3 {
        for dir in [-1.0, 1.0] {
            let (mut b, mut w) = keeper_at(phase, AttackId::Beat, 80.0);
            let mark = keeper::marked(&b).unwrap();
            let (mut h, mut clock) = (Hero::at(mark.x), 0.0);
            let (mut struck, mut still) = (false, false);
            while b.mode != Mode::Recover {
                w.step(&mut b, &[h.feet]);
                clock += DT;
                h.step(&b, &w, if clock > LATE { dir } else { 0.0 }, false);
                if let Some((r, ..)) = b.strike(w.pos) {
                    struck |= r.intersects(&player(h.feet));
                    still |= r.intersects(&player(mark));
                }
            }
            assert!(still && !struck, "phase {phase} to {dir}: {:?}", h.feet);
        }
    }
}

#[test]
fn mothballs_miss_whoever_strolls_on() {
    for phase in 2..=3 {
        let t = V2::new(170.0, 0.0);
        let (mut b, mut w) = keeper_at(phase, AttackId::Shake, t.x);
        let (mut h, mut hit, mut stood) = (Hero::at(t.x), false, false);
        for i in 0..280 {
            w.step(&mut b, &[h.feet]);
            // (Off, and back again before the wall.)
            let go = if i <= 34 {
                0.0
            } else if i < 110 {
                1.0
            } else {
                -1.0
            };
            h.step(&b, &w, go, false);
            let me = player(h.feet);
            hit |= w.shots.iter().any(|p| p.touches(&me));
            stood |= w.shots.iter().any(|p| p.touches(&player(t)));
        }
        assert!(!hit && stood, "phase {phase}: {hit} {stood}");
    }
}

#[test]
fn weights_and_bobs_miss_whoever_moves() {
    for phase in 1..=3 {
        let t = V2::new(170.0, 0.0);
        let (mut b, mut w) = boss_at(phase, AttackId::Weights, t);
        let (mut h, mut hit, mut stood) = (Hero::at(t.x), false, false);
        let ev = w.until(&mut b, &[t], 2.0, LIVE);
        assert!(ev.is_empty());
        for i in 0..200 {
            w.step(&mut b, &[h.feet]);
            // Strolling on, out from under each.
            h.step(&b, &w, f32::from(u8::from(i > 14)), false);
            hit |= w.hurts(&b, h.feet);
            stood |= w.hurts(&b, t);
        }
        assert!(!hit && stood, "phase {phase}");
    }
    // Bobs: each has its mark for 0.9 s, and there is room between them.
    let t = V2::new(100.0, 0.0);
    let (mut b, mut w) = boss_at(3, AttackId::Plumbfall, t);
    let ev = w.until(&mut b, &[t], 3.0, OVER);
    let marks: Vec<(f32, f32)> = ev
        .iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { pos, delay, .. } => Some((pos.x, *delay)),
            _ => None,
        })
        .collect();
    assert_eq!(marks.len(), 3);
    assert!(marks.iter().any(|(x, _)| (x - t.x).abs() < 1.0));
    assert!(marks.iter().all(|(_, d)| *d >= 0.9));
    let half = projectile_def(projectile_id("plumb_fall")).unwrap().size[0] / 2.0 + 5.0;
    let safe = (0..40).any(|i| {
        marks
            .iter()
            .all(|(x, _)| (x - t.x - i as f32).abs() > half + 2.0)
    });
    assert!(safe, "{marks:?}");
}

#[test]
fn only_a_light_jump_puts_a_blade_on_the_eye() {
    let t = V2::new(60.0, 0.0);
    let (mut b, mut w) = boss_at(1, AttackId::Tip, t);
    assert!(b.weak_spot(w.pos).is_none());
    w.until(&mut b, &[t], 5.0, |b| tipped(b).abs() >= 1.0);
    let (eye, pct) = b.weak_spot(w.pos).unwrap();
    // (Worth the jumps it takes: a blade on the ground lands about twice as often.)
    assert!(pct[0] >= 250 && pct[1] > 130 && b.opening());
    assert_eq!(eye_box(&b, w.pos), Some(eye));
    assert!(b.hurt_rect(w.pos).contains(eye.center()), "it can be hit");
    // The up-slash and the side slash (`movement.rs`) at the top of a jump from `x`.
    let reaches = |x: f32| {
        let mut h = Hero::at(x);
        let mut frames = 0;
        for i in 0..200 {
            h.step(&b, &w, 0.0, true);
            let up = Rect::new(h.feet.x - 15.0, h.feet.y - 58.0, 30.0, 30.0);
            let aside = Rect::new(h.feet.x + 2.0, h.feet.y - 30.0, 30.0, 24.0);
            let meets = up.intersects(&eye) || aside.intersects(&eye);
            frames += u32::from(i > 0 && meets && h.feet.y < 0.0);
        }
        frames
    };
    let (light, heavy) = (reaches(-20.0), reaches(24.0));
    // Standing under it no blade is long enough.
    assert!(eye.pos.y + eye.size.y < -58.0 - 12.0);
    println!("eye in reach: light {light} frames, heavy {heavy}");
    assert!(light >= 30, "{light}");
    assert!(heavy * 6 <= light, "{heavy} vs {light}");
    // From afar a level or a climbing shot gets there.
    let from = V2::new(180.0, -17.0);
    let to = eye.center();
    assert!(footing::segment_hits(from, to, 4.0, &eye));
    // The hit itself is worth what the attacker's client says: no second bonus.
    let hp = b.hp;
    b.take_hit(100);
    assert_eq!(hp - b.hp, 100);
    // Nothing cuts the opening short: these blows don't count towards a stagger.
    for _ in 0..100 {
        b.take_hit(1);
    }
    assert!(eye_open(&b) && b.meter == 0);
}

#[test]
fn no_slash_is_a_far_hit() {
    // Longest side slash the controller allows, charged, from the feet's middle.
    let reach = 2.0 + 30.0 * 2.0 * MoveParams::default().heavy_reach;
    assert!(reach + 5.0 < FAR, "{reach}");
    assert_eq!(RANGED_LOOKS.map(|r| r.count()), [24, 3]);
}

/// Light shots stagger a boss by their share of a blow: two arrows are one.
#[test]
fn arrows_count_half_towards_a_stagger() {
    let hits = |pct: u8| {
        let mut b = brain("colossus");
        let def = b.def;
        b.phase = 1;
        b.mode = Mode::Idle;
        let mut n = 0;
        while b.mode != Mode::Stunned {
            b.blow_pct = pct;
            b.take_hit_from(1, V2::ZERO);
            n += 1;
            assert!(n < 200);
        }
        (n, def.ai.boss.stagger_hits)
    };
    let (blows, need) = hits(100);
    assert_eq!(blows, i32::from(need));
    let bow = ranged(WeaponClass::Bow).unwrap();
    let (arrows, _) = hits(bow.stagger_pct);
    assert!(
        (blows * 3 / 2..=blows * 5 / 2).contains(&arrows),
        "{arrows}"
    );
}

/// (Fleeing, it is faster than a run, and a dash gets there.)
#[test]
fn a_fleeing_rare_one_is_faster_than_a_run_and_slower_than_a_dash() {
    let p = MoveParams::default();
    let flees = |r: &defs::RareParams| r.way == defs::RareWay::Flee;
    let mut n = 0;
    for d in &catalog().kinds {
        if d.ai.rare.as_ref().is_some_and(flees) {
            n += 1;
            assert!(d.chase_speed > p.run_speed * 1.1 && d.chase_speed < p.dash_speed * 0.7);
        }
    }
    assert!(n > 0);
}

#[test]
fn even_heavy_a_jump_clears_a_stairwrights_step() {
    let p = MoveParams::default();
    let jump = p.jump_velocity * p.jump_velocity / (2.0 * p.gravity * 1.5);
    let step = projectile_def(projectile_id("stairwright_step")).unwrap();
    assert!(jump > step.size[1] + 2.0, "{jump}");
}

/// What hurts in one frame of a boss's turn.
type Moment = (EnemyBrain, V2, Vec<Projectile>);

/// `b` at what its pattern has at `turn` and right after it, someone standing at `x` all the while.
fn two_moves(mut b: EnemyBrain, phase: u8, turn: usize, x: f32) -> Vec<Moment> {
    let up = if b.def.ai.boss.style == "sough" {
        b.def.ai.boss.hover
    } else {
        0.0
    };
    let mut w = World::at(V2::new(0.0, -up));
    let half = b.def.ai.boss.arena_half;
    w.span = (-half, half);
    (b.phase, b.r) = (phase, turn as u8);
    b.facing = if x < 0.0 { -1 } else { 1 };
    let (mut out, mut done, mut was) = (Vec::new(), 0, b.mode);
    while done < 2 || !w.shots.is_empty() {
        if b.mode == Mode::Idle && done == 2 {
            b.cd = 9.0;
        }
        w.step(&mut b, &[V2::new(x, 0.0)]);
        out.push((b.clone(), w.pos, w.shots.clone()));
        done += u32::from(was == Mode::Recover && b.mode == Mode::Idle);
        was = b.mode;
        assert!(out.len() < 3000, "{}: never ends", b.def.key);
    }
    out
}

/// Whether somebody who makes up their mind six times a second, first `LATE` into it, and neither dashes nor
/// strikes, gets through it unhurt from `x`.
fn a_way_through(turn: &[Moment], x: f32) -> Result<(), usize> {
    const THINK: usize = 10;
    // (A body that throws itself at one in an old move, like the Kilnwraith's dash, has always been for a dash of
    // one's own: only its shots count.)
    let old = |b: &EnemyBrain| {
        b.mode == Mode::Attack && !b.def.ai.boss.own.iter().any(|m| m.name == b.n.name())
    };
    let hurt = |i: usize, h: &Hero| {
        let (b, pos, shots) = &turn[i];
        let me = player(h.feet);
        shots.iter().any(|p| p.live() && p.touches(&me))
            || (!old(b) && b.contact_damage().is_some() && b.contact_rect(*pos).intersects(&me))
            || b.strike(*pos).is_some_and(|s| s.0.intersects(&me))
    };
    let half = turn[0].0.def.ai.boss.arena_half;
    let mut w = World::at(V2::ZERO);
    w.span = (-half, half);
    let mut here = vec![Hero::at(x)];
    let late = (LATE / DT) as usize;
    let mut i = 0;
    while i < turn.len() {
        let (mut next, mut seen) = (Vec::new(), std::collections::BTreeSet::new());
        let ways: &[(f32, bool)] = if i < late {
            &[(0.0, false)]
        } else {
            &[
                (0.0, false),
                (1.0, false),
                (-1.0, false),
                (0.0, true),
                (1.0, true),
                (-1.0, true),
            ]
        };
        for h in &here {
            for (run, up) in ways {
                let mut h = Hero {
                    c: h.c.clone(),
                    ..*h
                };
                let through = (i..(i + THINK).min(turn.len())).all(|i| {
                    (w.pos, w.on_floor) = (turn[i].1, true);
                    h.step(&turn[i].0, &w, *run, *up);
                    !hurt(i, &h)
                });
                let at = |v: f32, k: f32| (v / k).round() as i32;
                let key = (
                    at(h.feet.x, 4.0),
                    at(h.feet.y, 4.0),
                    at(h.vel.y, 40.0),
                    h.jumped,
                );
                if through && seen.insert(key) {
                    next.push(h);
                }
            }
        }
        if next.is_empty() {
            return Err(i);
        }
        here = next;
        i += THINK;
    }
    Ok(())
}

/// Every own move of an afterlit boss, whatever comes right after it, from near and far, on both sides.
#[test]
fn afterlit_moves_leave_a_way_out() {
    let all = || catalog().kinds.iter().filter(|k| k.remembers.is_some());
    let one = |def: &'static defs::EnemyDef, p: usize, turn: usize, name: &str| {
        let mut hit = 0;
        for x in [40.0, -56.0, 72.0, -100.0, 140.0, -180.0] {
            let b = EnemyBrain::new(def, V2::ZERO, 1);
            let t = two_moves(b, p as u8 + 1, turn, x);
            let who = format!("{} p{} {name} from {x}", def.key, p + 1);
            if let Err(i) = a_way_through(&t, x) {
                let (b, ..) = &t[i.min(t.len() - 1)];
                panic!(
                    "{who}: caught {:.2} s into it, in its {:?}",
                    i as f32 * DT,
                    b.n
                );
            }
            // Who stays where they are is hit from somewhere.
            let me = player(V2::new(x, 0.0));
            hit += u32::from(t.iter().any(|(b, pos, shots)| {
                shots.iter().any(|p| p.live() && p.touches(&me))
                    || b.strike(*pos).is_some_and(|s| s.0.intersects(&me))
            }));
        }
        assert!(hit >= 2, "{} {name}: no need to move", def.key);
    };
    // (A thread for each boss: together they take a while.)
    std::thread::scope(|threads| {
        for def in all() {
            threads.spawn(move || {
                for (p, pattern) in def.ai.boss.patterns.iter().enumerate() {
                    for (turn, name) in pattern.iter().enumerate() {
                        let own = name.trim_end_matches('+');
                        if def.ai.boss.own.iter().any(|m| m.name == own) {
                            one(def, p, turn, name);
                        }
                    }
                }
            });
        }
    });
}
