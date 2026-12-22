//! State machine tests for the Plumbless kinds (leaper, sniper, blinker, bearer, crusher, splicer)
//! and the Counterpoise (scales-style boss): telegraphs, reactions, the thread, the tip and its
//! weight, that every move can be avoided (also with heavy feet), and the wire hand-over.

use super::defs::projectile_def;
use super::scales::{eye_box, eye_open, tilt, tipped};
use super::*;
use crate::logic::math::V2;
use crate::logic::movement::{Contacts, Controller, MoveInput};
use crate::logic::projectile::{Projectile, Step};
use crate::logic::weight::{HEAVY, LIGHT};

const DT: f32 = 1.0 / 60.0;
/// Knockbacks as the player's swings give them (`tuning.json`).
const DOWN: V2 = V2::new(0.0, 130.0);
const UP: V2 = V2::new(0.0, -190.0);
/// How late a person sees something.
const LATE: f32 = 0.25;

fn side(dir: f32) -> V2 {
    V2::new(dir * 150.0, -90.0)
}

fn brain(key: &str) -> EnemyBrain {
    EnemyBrain::new(catalog().by_name(key).unwrap(), V2::ZERO, 1)
}

/// Floors, walls and gates; integrates the brain's `Drive` like the node does and flies its shots.
struct World {
    pos: V2,
    vel: V2,
    on_floor: bool,
    wall: i8,
    span: (f32, f32),
    solids: Vec<Rect>,
    platforms: Vec<Rect>,
    gates: Vec<Rect>,
    allies: Vec<(u32, V2)>,
    partner: Option<V2>,
    players: u32,
    shots: Vec<Projectile>,
}

impl World {
    /// Flat ground at y = 0.
    fn at(pos: V2) -> Self {
        Self {
            pos,
            vel: V2::ZERO,
            on_floor: pos.y >= 0.0,
            wall: 0,
            span: (-2000.0, 2000.0),
            solids: vec![Rect::new(-3000.0, 0.0, 6000.0, 64.0)],
            platforms: Vec::new(),
            gates: Vec::new(),
            allies: Vec::new(),
            partner: None,
            players: 1,
            shots: Vec::new(),
        }
    }

    fn arena() -> Self {
        let half = catalog()
            .by_name("counterpoise")
            .unwrap()
            .ai
            .boss
            .arena_half;
        let mut w = Self::at(V2::ZERO);
        w.span = (-half, half);
        w
    }

    fn footing(&self) -> Footing<'_> {
        Footing {
            solids: &self.solids,
            platforms: &self.platforms,
            gates: &self.gates,
            span: self.span,
        }
    }

    fn step(&mut self, b: &mut EnemyBrain, targets: &[V2]) -> Vec<BrainEvent> {
        let half = b.size().x / 2.0;
        let ahead = self.pos + V2::new(f32::from(b.facing) * (half + 3.0), 0.0);
        let d = {
            let f = self.footing();
            let mut s = Sense::new(DT, self.pos, targets);
            s.vel = self.vel;
            s.on_floor = self.on_floor;
            s.wall = self.wall;
            s.ledge = self.on_floor && f.floor_below(ahead, 8.0).is_none();
            s.players = self.players;
            s.allies = &self.allies;
            s.partner = self.partner;
            s.footing = b.def.needs_footing().then_some(f);
            b.tick(&s)
        };
        if let Some(p) = d.snap {
            self.pos = p;
        }
        self.vel.x = d.vx;
        if let Some(vy) = d.vy {
            self.vel.y = vy;
        }
        if d.gravity {
            self.vel.y = (self.vel.y + 900.0 * DT).min(400.0);
        }
        let fall = self.vel.y * DT;
        let floor = self.footing().floor_below(self.pos, fall.max(0.0) + 0.01);
        self.pos += self.vel * DT;
        self.on_floor = false;
        if let Some(y) = floor.filter(|y| self.vel.y >= 0.0 && self.pos.y >= *y) {
            self.pos.y = y;
            self.vel.y = 0.0;
            self.on_floor = true;
        }
        self.wall = 0;
        if self.pos.x - half <= self.span.0 {
            self.pos.x = self.span.0 + half;
            self.wall = -1;
        } else if self.pos.x + half >= self.span.1 {
            self.pos.x = self.span.1 - half;
            self.wall = 1;
        }
        let ev = std::mem::take(&mut b.events);
        for e in &ev {
            if let BrainEvent::Fire {
                kind,
                pos,
                vel,
                delay,
            } = e
            {
                let p = projectile_def(*kind).unwrap();
                self.shots.push(Projectile::new(p, *pos, *vel, *delay));
            }
        }
        let floor = [Rect::new(-3000.0, 0.0, 6000.0, 64.0)];
        self.shots
            .retain_mut(|p| p.step(DT, &floor) == Step::Flying);
        ev
    }

    /// Steps until `done`, at most `secs`; every event on the way.
    fn until(
        &mut self,
        b: &mut EnemyBrain,
        targets: &[V2],
        secs: f32,
        done: impl Fn(&EnemyBrain) -> bool,
    ) -> Vec<BrainEvent> {
        let mut all = Vec::new();
        for _ in 0..(secs / DT) as u32 {
            all.extend(self.step(b, targets));
            if done(b) {
                return all;
            }
        }
        panic!(
            "{}: not reached in {secs} s ({:?} {:?})",
            b.def.key, b.mode, b.n
        );
    }

    /// Whether anything of the foe's touches a player at `feet`.
    fn hurts(&self, b: &EnemyBrain, feet: V2) -> bool {
        let me = player(feet);
        self.shots.iter().any(|p| p.live() && p.touches(&me))
            || (b.contact_damage().is_some() && b.contact_rect(self.pos).intersects(&me))
            || b.strike(self.pos).is_some_and(|s| s.0.intersects(&me))
    }
}

fn player(feet: V2) -> Rect {
    Rect::from_feet(feet, 10.0, 26.0)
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

fn telegraphs(evs: &[BrainEvent]) -> Vec<(AttackId, f32)> {
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Telegraph { attack, secs, .. } => Some((*attack, *secs)),
            _ => None,
        })
        .collect()
}

fn fired(evs: &[BrainEvent], key: &str) -> Vec<(V2, V2)> {
    let id = projectile_id(key);
    assert_ne!(id, 0, "{key} exists");
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { kind, pos, vel, .. } if *kind == id => Some((*pos, *vel)),
            _ => None,
        })
        .collect()
}

const LIVE: fn(&EnemyBrain) -> bool = |b| b.mode == Mode::Attack;
const OVER: fn(&EnemyBrain) -> bool = |b| b.mode == Mode::Recover;

const REGULAR: [&str; 7] = [
    "thudkin",
    "glintwing",
    "lacuna",
    "lintelhob",
    "lodehulk",
    "splicer",
    "assayer",
];

#[test]
fn ids_names_and_shots_are_the_contracts() {
    let names = [
        "bound",
        "glint",
        "step",
        "reave",
        "stoop",
        "press",
        "splice",
        "pan",
        "swing",
        "tip",
        "weights",
        "plumbfall",
        "whirl",
    ];
    for (i, n) in names.iter().enumerate() {
        let id = 45 + i as u8;
        assert_eq!(AttackId::from_u8(id) as u8, id);
        assert_eq!(AttackId::from_u8(id).name(), *n);
    }
    for (i, key) in [
        "thud_wave",
        "glint_bolt",
        "press_ring",
        "assay_weight",
        "pan_wave",
        "counterweight",
        "plumb_fall",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(projectile_id(key), 25 + i as u8, "{key}");
    }
    for (i, key) in REGULAR.iter().enumerate() {
        let d = catalog().by_name(key).unwrap();
        assert_eq!(d.id, 26 + i as u16);
        assert!(d.respawn.is_none(), "{key} stays down until a rest");
    }
    for (key, want) in [
        ("glint_bolt", true),
        ("assay_weight", true),
        ("counterweight", true),
        ("press_ring", false),
        ("plumb_fall", false),
    ] {
        let p = projectile_def(projectile_id(key)).unwrap();
        assert_eq!(p.strikable, want, "{key}");
    }
}

#[test]
fn every_dusk_kind_keeps_its_telegraphs_readable_and_fixed() {
    for key in REGULAR {
        let mut b = brain(key);
        let mut w = World::at(V2::new(0.0, if b.def.flies() { -70.0 } else { 0.0 }));
        w.span = (-260.0, 260.0);
        w.allies = vec![(3, V2::new(30.0, 0.0))];
        let mut seen: Vec<(AttackId, f32)> = Vec::new();
        for i in 0..(60 * 60) {
            let t = [V2::new((i as f32 * 0.005).sin() * 180.0, 0.0)];
            for (a, secs) in telegraphs(&w.step(&mut b, &t)) {
                assert!(secs >= 0.45, "{key} {a:?}: {secs}");
                if let Some((_, first)) = seen.iter().find(|(x, _)| *x == a) {
                    assert_eq!(*first, secs, "{key} {a:?}: always the same length");
                } else {
                    seen.push((a, secs));
                }
            }
        }
        let want: &[AttackId] = match key {
            "thudkin" => &[AttackId::Bound],
            "glintwing" => &[AttackId::Glint],
            "lacuna" => &[AttackId::Step, AttackId::Reave],
            "lintelhob" => &[AttackId::Stoop],
            "lodehulk" => &[AttackId::Press],
            "splicer" => &[AttackId::Splice],
            _ => &[AttackId::Step, AttackId::Reave, AttackId::Throw],
        };
        for a in want {
            assert!(seen.iter().any(|(x, _)| x == a), "{key}: {a:?} in {seen:?}");
        }
        assert_eq!(seen.len(), want.len(), "{key}: {seen:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Thudkin
// ---------------------------------------------------------------------------------------------

#[test]
fn a_thudkin_comes_down_on_its_mark_and_thuds_both_ways() {
    for (dx, up) in [(110.0, 0.0), (-90.0, 0.0), (80.0, 48.0), (30.0, 0.0)] {
        let mut b = brain("thudkin");
        let mut w = World::at(V2::ZERO);
        if up > 0.0 {
            w.platforms.push(Rect::new(dx - 40.0, -up, 80.0, 16.0));
        }
        let from = V2::new(dx, -up);
        let ev = w.until(&mut b, &[from], 2.0, LIVE);
        assert_eq!(telegraphs(&ev)[0].0, AttackId::Bound);
        let mark = leaper::marked(&b).expect("marked");
        assert_eq!(mark, from);
        // Whoever it was meant for has left: it comes down on the mark all the same.
        let gone = [V2::new(dx + 60.0, 0.0)];
        let mut top = 0.0f32;
        let mut all = Vec::new();
        while b.mode == Mode::Attack {
            all.extend(w.step(&mut b, &gone));
            top = top.max(-w.pos.y);
        }
        assert!((w.pos - mark).length() < 6.0, "{:?} vs {mark:?}", w.pos);
        assert!(top > up + 30.0, "an arc: {top}");
        assert_eq!(b.mode, Mode::Recover);
        let waves = fired(&all, "thud_wave");
        assert_eq!(waves.len(), 2);
        assert!(waves[0].1.x * waves[1].1.x < 0.0, "both ways");
        // Stuck: harmless, open.
        assert!(b.contact_damage().is_none() && b.vulnerable());
        assert!(leaper::marked(&b).is_none());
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
fn a_hit_knocks_a_thudkin_out_of_its_bound_and_nobody_is_followed_into_a_pit() {
    let mut b = brain("thudkin");
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(80.0, 0.0)];
    w.until(&mut b, &t, 2.0, |b| b.winding_up());
    b.take_hit_from(1, side(-1.0));
    assert!(!b.attacking());
    // Someone over a pit gets no mark.
    let mut b = brain("thudkin");
    let mut w = World::at(V2::ZERO);
    w.solids = vec![Rect::new(-3000.0, 0.0, 3060.0, 64.0)];
    for _ in 0..240 {
        let ev = w.step(&mut b, &[V2::new(90.0, -10.0)]);
        assert!(telegraphs(&ev).is_empty());
    }
    assert!(w.on_floor && w.pos.x < 60.0);
}

// ---------------------------------------------------------------------------------------------
// Glintwing
// ---------------------------------------------------------------------------------------------

#[test]
fn a_glintwing_shoots_the_farthest_and_never_point_blank() {
    let (near, mid, far) = (
        V2::new(20.0, 0.0),
        V2::new(-110.0, 0.0),
        V2::new(190.0, 0.0),
    );
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -76.0));
    let ev = w.until(&mut b, &[near, mid, far], 3.0, LIVE);
    let shot = fired(&ev, "glint_bolt")[0];
    assert!(shot.1.x > 0.0, "at the far one: {shot:?}");
    assert!((b.aim.x - far.x).abs() < 1.0);
    // Only someone right under it: helpless.
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -50.0));
    for _ in 0..(60 * 6) {
        let under = [V2::new(w.pos.x + 10.0, 0.0)];
        assert!(telegraphs(&w.step(&mut b, &under)).is_empty());
    }
    // Whoever it aimed at ran in under it: it lets the shot go.
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -50.0));
    w.until(&mut b, &[V2::new(150.0, 0.0)], 3.0, |b| b.winding_up());
    let mut x = 150.0f32;
    for _ in 0..70 {
        x = (x - 3.5).max(10.0);
        assert!(fired(&w.step(&mut b, &[V2::new(x, 0.0)]), "glint_bolt").is_empty());
    }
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
fn a_spent_glintwing_sinks_to_head_height_and_rock_hides_from_it() {
    let t = [V2::new(170.0, 0.0)];
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -90.0));
    w.until(&mut b, &t, 4.0, OVER);
    let mut low = -1000.0f32;
    let mut secs = 0.0;
    while b.mode == Mode::Recover {
        w.step(&mut b, &t);
        low = low.max(w.pos.y);
        secs += DT;
    }
    assert!((-40.0..-12.0).contains(&low), "in reach: {low}");
    assert!(secs > 1.5);
    // Hit while it aims: the same, without a shot.
    w.until(&mut b, &t, 6.0, |b| b.winding_up());
    b.take_hit_from(1, side(1.0));
    assert_eq!(b.mode, Mode::Recover);
    // A wall between them: it doesn't even look.
    let mut b = brain("glintwing");
    let mut w = World::at(V2::new(0.0, -60.0));
    w.solids.push(Rect::new(80.0, -300.0, 16.0, 300.0));
    for _ in 0..(60 * 5) {
        assert!(w.step(&mut b, &t).is_empty());
    }
    assert!(!b.aggro);
}

// ---------------------------------------------------------------------------------------------
// Lacuna, Assayer
// ---------------------------------------------------------------------------------------------

#[test]
fn a_lacuna_steps_out_beside_you_cuts_once_and_stands_open() {
    let t = V2::new(150.0, 0.0);
    let mut b = brain("lacuna");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &[t], 3.0, |b| b.winding_up());
    assert_eq!(b.n, AttackId::Step);
    let ring = blinker::marked(&b).unwrap();
    assert!((ring.x - t.x).abs() < 40.0 && ring.y == 0.0, "{ring:?}");
    assert!(!b.untouchable(), "still here at first");
    while b.mode == Mode::Windup {
        assert_eq!(blinker::marked(&b), Some(ring));
        w.step(&mut b, &[t]);
    }
    assert!((w.pos - ring).length() < 1.0, "there it is");
    assert!(b.contact_damage().is_none(), "stepping out hurts nobody");
    let ev = w.until(&mut b, &[t], 1.0, |b| b.winding_up());
    let (a, secs) = telegraphs(&ev)[0];
    assert!(a == AttackId::Reave && secs >= 0.45);
    assert!(!b.untouchable());
    w.until(&mut b, &[t], 1.0, LIVE);
    let (r, dmg, _) = b.strike(w.pos).unwrap();
    assert!(dmg > 0 && r.intersects(&player(t)), "{r:?}");
    let back = V2::new(t.x + (t.x - w.pos.x).signum() * 24.0, 0.0);
    assert!(!r.intersects(&player(back)), "one step back is enough");
    w.until(&mut b, &[t], 1.0, OVER);
    assert!(b.vulnerable() && b.contact_damage().is_none() && b.t > 1.0);
}

#[test]
fn a_folding_lacuna_can_be_kept_here_but_not_hit_once_it_is_gone() {
    let t = [V2::new(150.0, 0.0)];
    let mut b = brain("lacuna");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &t, 3.0, |b| b.winding_up());
    let mut kept = b.clone();
    assert_eq!(kept.take_hit_from(1, side(-1.0)), HitResult::Damaged);
    assert!(!kept.attacking());
    w.until(&mut b, &t, 1.0, blinker::folded);
    assert_eq!(b.take_hit_from(1, side(-1.0)), HitResult::Ignored);
    // A puppet folds on its own clock between snapshots.
    let mut p = brain("lacuna");
    p.restore(&b.wire());
    assert!(p.untouchable());
    let t0 = p.t;
    p.tick_puppet(DT);
    assert!(p.t < t0);
    // And it is back before it cuts.
    w.until(&mut b, &t, 2.0, |b| b.n == AttackId::Reave);
    assert!(!b.untouchable());
}

/// Wherever people stand, it only ever steps to floor in the open, on this side of a gate.
#[test]
fn a_lacuna_never_steps_into_rock_over_a_pit_or_through_a_gate() {
    let ground = |w: &mut World| {
        // Floor, a pit from 100 to 200, floor again, a wall at 400.
        w.solids = vec![
            Rect::new(-400.0, 0.0, 500.0, 64.0),
            Rect::new(200.0, 0.0, 300.0, 64.0),
            Rect::new(400.0, -200.0, 32.0, 200.0),
            Rect::new(-432.0, -200.0, 32.0, 200.0),
        ];
        w.platforms = vec![Rect::new(-120.0, -90.0, 64.0, 16.0)];
    };
    let mut steps = 0;
    for key in ["lacuna", "assayer"] {
        for i in 0..160 {
            let x = -396.0 + 5.0 * i as f32;
            for y in [0.0, -40.0, -90.0] {
                let t = V2::new(x, y);
                let mut b = brain(key);
                b.def = catalog().by_name(key).unwrap();
                let mut w = World::at(V2::new(40.0, 0.0));
                ground(&mut w);
                for _ in 0..110 {
                    let before = w.pos;
                    w.step(&mut b, &[t]);
                    if (w.pos - before).length() > 12.0 {
                        steps += 1;
                        assert!(w.footing().holds(w.pos, b.size()), "{key} {:?}", w.pos);
                    }
                }
                assert!(w.pos.y <= 0.1, "{key} fell: {:?}", w.pos);
            }
        }
    }
    assert!(steps > 200, "{steps}");
    // Behind a closed gate nobody is seen; one that closes while it folds keeps it here.
    let gate = Rect::new(80.0, -64.0, 16.0, 64.0);
    let t = [V2::new(150.0, 0.0)];
    let mut b = brain("lacuna");
    let mut w = World::at(V2::ZERO);
    w.solids.push(Rect::new(80.0, -400.0, 16.0, 336.0));
    w.gates.push(gate);
    for _ in 0..240 {
        assert!(w.step(&mut b, &t).is_empty());
    }
    let mut w = World::at(V2::ZERO);
    let mut b = brain("lacuna");
    w.until(&mut b, &t, 2.0, |b| b.winding_up());
    let ring = b.aim;
    w.gates.push(Rect::new(ring.x - 8.0, -64.0, 16.0, 64.0));
    w.until(&mut b, &t, 2.0, LIVE);
    assert!(w.pos.x < 10.0, "{:?}", w.pos);
    // Without knowing the ground it stays on its feet.
    let mut b = brain("lacuna");
    for _ in 0..240 {
        let d = b.tick(&Sense::new(DT, V2::ZERO, &t));
        assert!(d.snap.is_none());
    }
}

#[test]
fn the_assayer_steps_twice_and_slings_a_weight_in_between() {
    let mut b = brain("assayer");
    let mut w = World::at(V2::ZERO);
    let mut order = Vec::new();
    for i in 0..(60 * 40) {
        let t = [V2::new(if i % 600 < 300 { 100.0 } else { -100.0 }, 0.0)];
        order.extend(telegraphs(&w.step(&mut b, &t)).iter().map(|(a, _)| *a));
    }
    let twice = order
        .windows(3)
        .any(|w| w == [AttackId::Step, AttackId::Step, AttackId::Reave]);
    assert!(twice, "{order:?}");
    assert!(order.contains(&AttackId::Throw), "{order:?}");
    // Hits don't stop it.
    let mut b = brain("assayer");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &[V2::new(150.0, 0.0)], 3.0, |b| b.winding_up());
    b.take_hit_from(1, side(-1.0));
    assert!(b.winding_up());
}

// ---------------------------------------------------------------------------------------------
// Lintelhob
// ---------------------------------------------------------------------------------------------

#[test]
fn a_lintelhob_is_armoured_above_and_behind_until_its_stone_slips() {
    let mut b = brain("lintelhob");
    b.facing = 1;
    b.mode = Mode::Chase;
    // (A hit from the front pushes it back: against its facing.)
    assert!(!b.blocks(side(-1.0)), "its front is soft");
    assert!(b.blocks(side(1.0)) && b.blocks(DOWN), "back and top");
    assert!(
        !b.blocks(UP) && !b.blocks(V2::ZERO),
        "belly; harm over time"
    );
    // Lobs ring off, flat shots at the front don't.
    let (feet, far) = (V2::ZERO, V2::new(200.0, 0.0));
    assert!(b.blocks_shot(V2::new(-90.0, 180.0), feet, far));
    assert!(!b.blocks_shot(V2::new(-140.0, 10.0), feet, far));
    assert_eq!(b.take_hit_from(9, DOWN), HitResult::Blocked);
    assert_eq!(b.take_hit_from(9, side(-1.0)), HitResult::Damaged);
    // It butts, short and heavy; then it is open all round.
    let mut w = World::at(V2::ZERO);
    let t = [V2::new(30.0, 0.0)];
    let ev = w.until(&mut b, &t, 4.0, LIVE);
    assert_eq!(telegraphs(&ev)[0].0, AttackId::Stoop);
    let mut hit = [false; 3];
    while let Some((r, _, knock)) = b.strike(w.pos) {
        assert!(knock >= 1.8);
        // (Stood there; a step back; a hop.)
        for (i, at) in [(30.0, 0.0), (58.0, 0.0), (30.0, -30.0)].iter().enumerate() {
            hit[i] |= r.intersects(&player(V2::new(at.0, at.1)));
        }
        w.step(&mut b, &t);
    }
    assert_eq!(hit, [true, false, false]);
    assert_eq!(b.mode, Mode::Recover);
    for k in [side(1.0), side(-1.0), DOWN, UP] {
        assert!(!b.blocks(k), "{k:?}");
    }
}

#[test]
fn a_lintelhob_turns_to_whoever_gets_behind_it() {
    let mut b = brain("lintelhob");
    let mut w = World::at(V2::ZERO);
    w.until(&mut b, &[V2::new(80.0, 0.0)], 1.0, |b| b.facing == 1);
    let mut secs = 0.0;
    while b.facing == 1 {
        w.step(&mut b, &[V2::new(w.pos.x - 40.0, 0.0)]);
        secs += DT;
    }
    assert!((0.25..0.8).contains(&secs), "{secs}");
}

// ---------------------------------------------------------------------------------------------
// Lodehulk
// ---------------------------------------------------------------------------------------------

#[test]
fn a_lodehulk_weighs_whoever_is_near_and_nobody_else() {
    let b = brain("lodehulk");
    let at = |x: f32, y: f32| crusher::weight_near(&b, V2::ZERO, V2::new(x, y));
    assert_eq!(at(30.0, 0.0), HEAVY);
    assert_eq!(at(-30.0, -30.0), HEAVY);
    assert_eq!(at(70.0, 0.0), 1.0);
    assert!((at(55.0, 0.0) - at(56.0, 0.0)).abs() < 0.15, "no step");
    let mut dead = brain("lodehulk");
    dead.take_hit(dead.max_hp * 2);
    assert_eq!(crusher::weight_near(&dead, V2::ZERO, V2::ZERO), 1.0);
    assert_eq!(
        crusher::weight_near(&brain("thudkin"), V2::ZERO, V2::ZERO),
        1.0
    );
    // A puppet weighs the same.
    let mut p = brain("lodehulk");
    p.restore(&b.wire());
    assert_eq!(
        crusher::weight_near(&p, V2::ZERO, V2::new(30.0, 0.0)),
        HEAVY
    );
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

#[test]
fn the_press_ring_is_round() {
    let p = projectile_def(projectile_id("press_ring")).unwrap();
    assert!(p.round && p.size == [128.0, 128.0]);
    let r = Projectile::new(p, V2::new(0.0, -21.0), V2::ZERO, 0.0);
    assert!(r.touches(&player(V2::new(60.0, 0.0))));
    assert!(r.touches(&player(V2::new(0.0, -70.0))));
    assert!(!r.touches(&player(V2::new(58.0, -58.0))), "no corners");
    assert!(!r.touches(&player(V2::new(72.0, 0.0))));
}

// ---------------------------------------------------------------------------------------------
// Splicer
// ---------------------------------------------------------------------------------------------

#[test]
fn a_splicer_ties_the_nearest_friend_and_any_hit_snaps_it() {
    let t = [V2::new(150.0, 0.0)];
    let ids = [70_001u32, 12, 5];
    let start = || {
        let mut b = brain("splicer");
        let mut w = World::at(V2::ZERO);
        w.allies = vec![
            (ids[1], V2::new(-120.0, 0.0)),
            (ids[0], V2::new(40.0, 0.0)),
            (ids[2], V2::new(400.0, 0.0)),
        ];
        w.until(&mut b, &t, 2.0, |b| b.winding_up());
        assert_eq!(splicer::tying(&b).unwrap().0, ids[0], "the nearest");
        assert_eq!(splicer::link(&b), None);
        (b, w)
    };
    let (mut b, mut w) = start();
    w.until(&mut b, &t, 2.0, |b| splicer::link(b).is_some());
    assert_eq!(splicer::link(&b), Some(ids[0]));
    // Every client reads the same from the wire.
    let mut p = brain("splicer");
    p.restore(&b.wire());
    assert_eq!(splicer::link(&p), Some(ids[0]));
    // It hides behind its friend, and holds on.
    for _ in 0..240 {
        w.step(&mut b, &t);
    }
    assert!(w.pos.x < 40.0, "behind it: {:?}", w.pos);
    assert_eq!(splicer::link(&b), Some(ids[0]));
    // Any hit: a far shot at a roused one, a shielded elite's too.
    for how in 0..3 {
        let (mut b, mut w) = start();
        w.until(&mut b, &t, 2.0, |b| splicer::link(b).is_some());
        match how {
            0 => {
                b.take_hit_from(1, side(-1.0));
            }
            1 => {
                b.rouse();
                b.take_shot(1, side(-1.0), w.pos, V2::new(200.0, 0.0));
            }
            _ => {
                b.set_elite(Elite::Shielded);
                assert_eq!(b.take_hit_from(1, side(-1.0)), HitResult::Shielded);
            }
        }
        assert_eq!(splicer::link(&b), None, "{how}");
        assert_eq!(b.mode, Mode::Recover);
        for _ in 0..120 {
            assert!(telegraphs(&w.step(&mut b, &t)).is_empty(), "tangled");
        }
    }
    // A hit while it whirls the thread stops it.
    let (mut b, _) = start();
    b.take_hit_from(1, side(-1.0));
    assert!(!b.winding_up() && splicer::link(&b).is_none());
}

#[test]
fn distance_or_death_ends_the_line() {
    let t = [V2::new(150.0, 0.0)];
    for gone in [false, true] {
        let mut b = brain("splicer");
        let mut w = World::at(V2::ZERO);
        w.allies = vec![(4, V2::new(30.0, 0.0))];
        w.until(&mut b, &t, 3.0, |b| {
            splicer::link(b).is_some() && b.mode != Mode::Attack
        });
        if gone {
            w.allies.clear();
        } else {
            w.allies[0].1 = V2::new(w.pos.x + 190.0, 0.0);
        }
        w.step(&mut b, &t);
        assert_eq!(splicer::link(&b), None);
        assert_eq!(b.mode == Mode::Recover, !gone, "tangled only if it snapped");
    }
    // Dead: no line.
    let mut b = brain("splicer");
    (b.r, b.aim) = (1, V2::new(4.0, 0.0));
    assert!(splicer::link(&b).is_some());
    b.take_hit(b.max_hp * 2);
    assert!(splicer::link(&b).is_none());
}

/// Floor from -400 to 0, nothing beyond.
fn on_a_ledge(x: f32) -> World {
    let mut w = World::at(V2::new(x, 0.0));
    w.solids = vec![Rect::new(-400.0, 0.0, 400.0, 64.0)];
    w
}

#[test]
fn backing_away_never_walks_a_splicer_or_a_choir_off_its_ledge() {
    for key in ["splicer", "brinechoir"] {
        for friend in [None, Some(V2::new(-12.0, 0.0))] {
            for x in [-20.0, -60.0] {
                let mut b = brain(key);
                b.home = V2::new(x, 0.0);
                let mut w = on_a_ledge(x);
                w.partner = friend;
                w.allies = friend.map(|p| (3, p)).into_iter().collect();
                let (mut turns, mut facing) = (0, b.facing);
                for _ in 0..600 {
                    w.step(&mut b, &[V2::new(-75.0, 0.0)]);
                    assert!(w.on_floor && w.pos.x < 1.0, "{key} from {x}: {:?}", w.pos);
                    turns += u32::from(b.facing != facing);
                    facing = b.facing;
                }
                assert!(turns < 40, "{key} from {x}: {turns} turns in 10 s");
            }
        }
    }
}

/// Far from home on an island: it goes round there, and doesn't tremble at the edge.
#[test]
fn whoever_cannot_get_home_keeps_its_rounds_where_it_is() {
    for key in ["thudkin", "lacuna", "assayer", "splicer"] {
        let mut b = brain(key);
        b.home = V2::new(300.0, 0.0);
        let mut w = on_a_ledge(-150.0);
        let (mut turns, mut facing) = (0, b.facing);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..(60 * 40) {
            w.step(&mut b, &[]);
            assert!(w.on_floor, "{key} fell");
            if i > 60 * 20 {
                turns += u32::from(b.facing != facing);
                (lo, hi) = (lo.min(w.pos.x), hi.max(w.pos.x));
            }
            facing = b.facing;
        }
        assert!((1..16).contains(&turns), "{key}: {turns} turns in 20 s");
        assert!(hi - lo > 30.0, "{key}: walks its rounds ({lo} to {hi})");
        // Sent somewhere else (a world event) it goes there.
        b.home = V2::new(-350.0, 0.0);
        for _ in 0..(60 * 25) {
            w.step(&mut b, &[]);
        }
        assert!((w.pos.x + 350.0).abs() < 60.0, "{key}: {:?}", w.pos);
    }
}

#[test]
fn a_shot_at_splicer_stays_by_its_thread() {
    let from = V2::new(220.0, 0.0);
    let mut b = brain("splicer");
    b.max_hp = 100_000;
    b.hp = b.max_hp;
    let mut w = World::at(V2::ZERO);
    w.allies = vec![(9, V2::new(40.0, 0.0))];
    w.step(&mut b, &[from]);
    b.take_shot(1, side(-1.0), w.pos, from);
    w.until(&mut b, &[from], 8.0, |b| splicer::link(b).is_some());
    assert!(b.roused());
    let mut covered = false;
    for _ in 0..(60 * 8) {
        // (Shots nearby keep it roused without hitting it.)
        b.rouse();
        w.step(&mut b, &[from]);
        covered |= b.guarding();
        assert_eq!(splicer::link(&b), Some(9), "{:?}", w.pos);
    }
    assert!(covered);
}

#[test]
fn what_is_not_there_gives_no_footing() {
    let t = [V2::new(150.0, 0.0)];
    let mut b = brain("lacuna");
    let mut w = World::at(V2::ZERO);
    assert!(b.touchable());
    w.until(&mut b, &t, 4.0, blinker::folded);
    assert!(!b.touchable());
    w.until(&mut b, &t, 2.0, |b| b.n == AttackId::Reave);
    assert!(b.touchable());
    // The Slagworm: only while it is up.
    let mut b = brain("slagworm");
    for (mode, up) in [
        (Mode::Idle, false),
        (Mode::Windup, false),
        (Mode::Attack, true),
        (Mode::Recover, true),
        (Mode::Burrow, false),
    ] {
        b.mode = mode;
        assert_eq!(b.touchable(), up, "{mode:?}");
    }
    b.take_hit(b.max_hp * 2);
    b.mark_dead();
    assert!(!b.touchable());
}

#[test]
fn a_tied_foe_takes_less_than_a_third() {
    let mut b = brain("lodehulk");
    b.tied = true;
    let hp = b.hp;
    b.take_hit_from(100, side(1.0));
    assert_eq!(hp - b.hp, 30);
    assert_eq!(b.tied_damage(100), 30);
    b.tied = false;
    let hp = b.hp;
    b.take_hit_from(100, side(1.0));
    assert_eq!(hp - b.hp, 100);
    let can = |k: &str| splicer::can_tie(catalog().by_name(k).unwrap());
    assert!(can("lodehulk") && can("assayer"));
    assert!(!can("splicer") && !can("counterpoise"));
}

// ---------------------------------------------------------------------------------------------
// The Counterpoise
// ---------------------------------------------------------------------------------------------

fn boss() -> EnemyBrain {
    brain("counterpoise")
}

/// A fight on in `phase`, about to start `attack` on `target`.
fn boss_at(phase: u8, attack: AttackId, target: V2) -> (EnemyBrain, World) {
    let mut b = boss();
    b.phase = phase;
    b.facing = if target.x >= 0.0 { 1 } else { -1 };
    b.k = 1;
    let aim = if attack == AttackId::Pan {
        V2::new(f32::from(b.facing) * b.def.ai.boss.pan_at, 0.0)
    } else {
        target
    };
    b.begin_windup(attack, 1.0, aim);
    b.events.clear();
    (b, World::arena())
}

#[test]
fn the_counterpoise_goes_through_three_phases_with_every_move() {
    let mut b = boss();
    let mut w = World::arena();
    w.players = 2;
    let mut cues = Vec::new();
    let mut tele: Vec<(u8, AttackId, f32)> = Vec::new();
    let (mut shots, mut summons, mut open) = (Vec::new(), 0, false);
    for i in 0..(60 * 900) {
        // Two players: one close, one far, both moving about.
        let s = (i as f32 * 0.004).sin();
        let t = [V2::new(w.pos.x + 60.0 * s, 0.0), V2::new(-200.0 * s, 0.0)];
        let mut ev = w.step(&mut b, &t);
        // (Slow enough to see every pattern to its end, more than the stagger meter needs.)
        if i % 110 == 0 {
            b.take_hit(28);
            ev.append(&mut b.events);
        }
        if !b.alive() {
            break;
        }
        open |= eye_open(&b);
        for e in ev {
            match e {
                BrainEvent::Cue { cue, arg } => cues.push((cue, arg)),
                BrainEvent::Fire { kind, .. } => shots.push(kind),
                BrainEvent::Summon { count } => summons += count,
                BrainEvent::Telegraph { attack, secs, .. } => tele.push((b.phase, attack, secs)),
                _ => {}
            }
        }
    }
    assert!(!b.alive(), "beaten");
    assert_eq!(cues.first(), Some(&(Cue::Intro, 1)));
    let phases: Vec<u8> = cues
        .iter()
        .filter(|(c, _)| *c == Cue::Phase)
        .map(|(_, a)| *a)
        .collect();
    assert_eq!(phases, vec![2, 3]);
    assert!(cues.iter().any(|(c, _)| *c == Cue::Stagger), "staggers");
    for key in ["counterweight", "plumb_fall", "pan_wave"] {
        assert!(shots.contains(&projectile_id(key)), "fires {key}");
    }
    assert!(summons > 0 && open);
    let seen = |p: u8, a: AttackId| tele.iter().any(|(q, x, _)| *q == p && *x == a);
    for a in [
        AttackId::Pan,
        AttackId::Swing,
        AttackId::Tip,
        AttackId::Weights,
    ] {
        assert!(seen(1, a) && seen(3, a), "{a:?}");
    }
    for a in [AttackId::Summon, AttackId::Plumbfall] {
        assert!(!seen(1, a) && seen(2, a) && seen(3, a), "{a:?}");
    }
    assert!(!seen(1, AttackId::Whirl) && !seen(2, AttackId::Whirl) && seen(3, AttackId::Whirl));
    for (p, a, secs) in tele {
        let min = if a == AttackId::Tip { 1.0 } else { 0.45 };
        assert!(secs >= min, "phase {p} {a:?}: {secs}");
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
fn its_body_stays_harmless_until_the_arena_is_level() {
    type Hit = fn(&mut EnemyBrain);
    let cases: [(Hit, Mode); 2] = [
        (
            |b| {
                b.hp = b.max_hp * 67 / 100;
                b.take_hit(b.max_hp / 50);
            },
            Mode::PhaseShift,
        ),
        (
            |b| {
                b.meter = 250;
                b.take_hit(1);
            },
            Mode::Stunned,
        ),
    ];
    for (hit, mode) in cases {
        let t = V2::new(60.0, 0.0);
        let (mut b, mut w) = boss_at(1, AttackId::Tip, t);
        w.until(&mut b, &[t], 4.0, |b| tipped(b) >= 1.0);
        hit(&mut b);
        assert_eq!(b.mode, mode);
        while tipped(&b) != 0.0 {
            assert!(b.contact_damage().is_none(), "{mode:?} at {}", tipped(&b));
            w.step(&mut b, &[t]);
        }
    }
    // Staggered at any other time it hurts to walk into.
    let (mut b, _) = boss_at(1, AttackId::Pan, V2::new(60.0, 0.0));
    b.meter = 250;
    b.take_hit(1);
    assert!(b.mode == Mode::Stunned && b.contact_damage().is_some());
}

#[test]
fn a_pan_by_the_wall_still_sends_its_waves() {
    let half = boss().def.ai.boss.arena_half;
    for (x, dir) in [(279.0, 1.0f32), (306.0, 1.0), (306.0, -1.0)] {
        let mut b = boss();
        let mut w = World::arena();
        b.phase = 3;
        b.r = (0..)
            .find(|r| boss::pattern_attack(&b.def.ai.boss, 3, *r) == AttackId::Pan)
            .unwrap();
        w.pos.x = x * dir;
        // Its victim is pressed into the corner.
        let t = [V2::new((half - 5.0) * dir, 0.0)];
        w.until(&mut b, &t, 4.0, |b| b.winding_up());
        assert_eq!(b.n, AttackId::Pan);
        let mark = scales::marked(&b).unwrap();
        assert!(mark.x.abs() <= half - 18.0, "in the open: {mark:?}");
        assert!((w.pos.x - x * dir).abs() < 60.0);
        let ev = w.until(&mut b, &t, 2.0, |b| b.strike(V2::ZERO).is_some());
        let (r, ..) = b.strike(w.pos).unwrap();
        assert!((r.center().x - mark.x).abs() < 1.0, "the blow on the mark");
        // Under the drawn pan, or nearly.
        let drawn = w.pos.x + f32::from(b.facing) * b.def.ai.boss.pan_at;
        assert!((drawn - mark.x).abs() <= 12.0, "{drawn} vs {}", mark.x);
        let waves = fired(&ev, "pan_wave");
        assert_eq!(waves.len(), 2);
        for (at, vel) in waves {
            let p = projectile_def(projectile_id("pan_wave")).unwrap();
            let mut p = Projectile::new(p, at, vel, 0.0);
            let walls = [
                Rect::new(-half - 32.0, -200.0, 32.0, 200.0),
                Rect::new(half, -200.0, 32.0, 200.0),
            ];
            assert_eq!(p.step(DT, &walls), Step::Flying, "{at:?}");
        }
    }
}

#[test]
fn the_low_side_is_heavy_and_the_other_light() {
    for dir in [1.0f32, -1.0] {
        let t = V2::new(100.0 * dir, 0.0);
        let (mut b, mut w) = boss_at(1, AttackId::Tip, t);
        // The tell: nothing weighs yet, and its body lets everyone past.
        assert!(tilt(&b, w.pos).is_none() && b.contact_damage().is_none());
        w.until(&mut b, &[t], 2.0, LIVE);
        w.until(&mut b, &[t], 2.0, |b| tipped(b).abs() >= 1.0);
        let l = tilt(&b, w.pos).unwrap();
        assert_eq!(l.weight_at(200.0 * dir), HEAVY, "where it was aimed");
        assert!((l.weight_at(-200.0 * dir) - LIGHT).abs() < 1e-4);
        assert!(b.contact_damage().is_none(), "the way past it is free");
        // For about six seconds; then a wave both ways.
        let mut secs = 0.0;
        while eye_open(&b) {
            w.step(&mut b, &[t]);
            secs += DT;
        }
        assert!((4.8..6.5).contains(&secs), "{secs}");
        let ev = w.until(&mut b, &[t], 2.0, OVER);
        let waves = fired(&ev, "pan_wave");
        assert_eq!(waves.len(), 2);
        assert!(waves[0].1.x * waves[1].1.x < 0.0);
        assert!(tilt(&b, w.pos).is_none());
    }
}

#[test]
fn it_tips_the_arena_from_near_its_middle() {
    let mut b = boss();
    let mut w = World::arena();
    w.until(&mut b, &[V2::new(250.0, 0.0)], 9.0, |b| {
        b.phase == 1 && b.mode == Mode::Idle
    });
    let bp = &b.def.ai.boss;
    b.r = bp.patterns[0].iter().position(|a| a == "tip").unwrap() as u8;
    b.cd = 0.0;
    w.pos.x = 280.0;
    let t = [V2::new(300.0, 0.0)];
    w.until(&mut b, &t, 12.0, |b| b.winding_up());
    assert_eq!(b.n, AttackId::Tip);
    assert!(w.pos.x.abs() <= bp.arena_half * 0.45, "{:?}", w.pos);
    assert_eq!(b.facing, 1, "the low pan on the player's side");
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
fn the_tilt_is_smooth_over_staggers_phase_changes_and_death() {
    // What the interrupting hit does to the brain, if anything.
    type Hit = fn(&mut EnemyBrain);
    let cases: [(&str, Hit); 4] = [
        ("whole tip", |_| {}),
        ("stagger", |b| {
            b.meter = 250;
            b.take_hit(1);
            assert_eq!(b.mode, Mode::Stunned);
        }),
        ("phase", |b| {
            b.hp = b.max_hp * 67 / 100;
            b.take_hit(b.max_hp / 50);
            assert_eq!(b.mode, Mode::PhaseShift);
        }),
        ("death", |b| {
            b.take_hit(b.max_hp * 2);
            assert!(!b.alive());
        }),
    ];
    for (name, hit) in cases {
        for at in [0.5f32, 3.0, 6.4] {
            for dir in [1.0f32, -1.0] {
                let t = V2::new(100.0 * dir, 0.0);
                let (mut b, mut w) = boss_at(1, AttackId::Tip, t);
                assert_eq!(tipped(&b), 0.0);
                w.until(&mut b, &[t], 2.0, LIVE);
                let (mut last, mut top, mut clock) = (tipped(&b), 0.0f32, 0.0);
                let mut check = |b: &EnemyBrain| {
                    let now = tipped(b);
                    assert!((now - last).abs() < 0.05, "{name} at {at}: {last} -> {now}");
                    assert!(now * dir >= 0.0, "never to the other side");
                    // A puppet has the same from the wire.
                    let mut p = boss();
                    p.facing = b.facing;
                    if b.alive() {
                        p.restore(&b.wire());
                        assert_eq!(tipped(&p), now);
                    }
                    last = now;
                };
                while clock < 12.0 {
                    w.step(&mut b, &[t]);
                    clock += DT;
                    top = top.max(tipped(&b).abs());
                    check(&b);
                    if (clock - at).abs() < DT * 0.5 {
                        hit(&mut b);
                        b.events.clear();
                        check(&b);
                    }
                    if b.alive() && b.mode == Mode::Idle && clock > at {
                        break;
                    }
                }
                assert_eq!(tipped(&b), 0.0, "{name} at {at}: level again");
                if name == "whole tip" {
                    assert_eq!(top, 1.0);
                }
            }
        }
    }
}

#[test]
fn between_phases_blows_ring_off_it() {
    let (mut b, mut w) = boss_at(1, AttackId::Pan, V2::new(60.0, 0.0));
    b.hp = b.max_hp * 67 / 100;
    b.take_hit_from(b.max_hp / 50, side(1.0));
    assert_eq!((b.mode, b.phase), (Mode::PhaseShift, 2));
    let hp = b.hp;
    for k in [side(1.0), UP, DOWN] {
        assert_eq!(b.take_hit_from(500, k), HitResult::Blocked);
    }
    assert_eq!(b.hp, hp);
    w.until(&mut b, &[V2::new(60.0, 0.0)], 6.0, |b| b.mode == Mode::Idle);
    assert_eq!(b.take_hit_from(500, side(1.0)), HitResult::Damaged);
}

#[test]
fn it_dies_tipped_on_a_puppet_too() {
    let t = V2::new(100.0, 0.0);
    let (mut b, mut w) = boss_at(2, AttackId::Tip, t);
    w.until(&mut b, &[t], 5.0, |b| tipped(b) >= 1.0);
    let mut p = boss();
    p.facing = b.facing;
    p.restore(&b.wire());
    p.mark_dead();
    let mut last = 1.0;
    for _ in 0..180 {
        p.tick_puppet(DT);
        let now = tipped(&p);
        assert!(now <= last && last - now < 0.05);
        last = now;
    }
    assert_eq!(last, 0.0);
}

/// A new authority every other tick, all the way through every attack: nothing gets stuck, the
/// same shots leave.
#[test]
fn every_attack_survives_hand_overs() {
    let cases: [(&str, u8, AttackId); 14] = [
        ("thudkin", 0, AttackId::Bound),
        ("glintwing", 0, AttackId::Glint),
        ("lacuna", 0, AttackId::Step),
        ("assayer", 0, AttackId::Step),
        ("lintelhob", 0, AttackId::Stoop),
        ("lodehulk", 0, AttackId::Press),
        ("splicer", 0, AttackId::Splice),
        ("counterpoise", 1, AttackId::Pan),
        ("counterpoise", 3, AttackId::Pan),
        ("counterpoise", 1, AttackId::Swing),
        ("counterpoise", 2, AttackId::Tip),
        ("counterpoise", 3, AttackId::Whirl),
        ("counterpoise", 2, AttackId::Weights),
        ("counterpoise", 2, AttackId::Plumbfall),
    ];
    for (key, phase, attack) in cases {
        let play = |swap: bool| {
            let dx = if matches!(attack, AttackId::Stoop | AttackId::Press) {
                26.0
            } else {
                150.0
            };
            let t = [V2::new(dx, 0.0)];
            let (mut b, mut w) = if phase > 0 {
                let (mut b, w) = boss_at(phase, attack, t[0]);
                b.k = if phase == 3 { 2 } else { 1 };
                (b, w)
            } else {
                let up = if key == "glintwing" { -70.0 } else { 0.0 };
                (brain(key), World::at(V2::new(0.0, up)))
            };
            w.allies = vec![(9, V2::new(-40.0, 0.0))];
            let mut ev = Vec::new();
            if phase == 0 {
                w.until(&mut b, &t, 3.0, |b| b.winding_up());
                assert_eq!(b.n, attack, "{key}");
            }
            let mut ended = false;
            for i in 0..(60 * 9) {
                ev.extend(w.step(&mut b, &t));
                if swap && i % 2 == 0 {
                    let mut next = brain(key);
                    next.facing = b.facing;
                    next.restore(&b.wire());
                    assert_eq!(next.sprite_anim(V2::ZERO), b.sprite_anim(V2::ZERO));
                    assert_eq!(next.strike(w.pos), b.strike(w.pos));
                    assert_eq!(tilt(&next, w.pos), tilt(&b, w.pos));
                    assert_eq!(next.untouchable(), b.untouchable());
                    b = next;
                }
                if !b.attacking() && splicer::link(&b).is_none() || splicer::link(&b).is_some() {
                    ended = true;
                    break;
                }
            }
            assert!(ended, "{key} {attack:?}: stuck in {:?}", b.mode);
            let shots: Vec<u8> = ev
                .iter()
                .filter_map(|e| match e {
                    BrainEvent::Fire { kind, .. } => Some(*kind),
                    _ => None,
                })
                .collect();
            (shots, w.pos, b.mode)
        };
        let (a, b) = (play(false), play(true));
        assert_eq!(a.0, b.0, "{key} {attack:?}: the same shots");
        assert!((a.1 - b.1).length() < 4.0, "{key} {attack:?}");
        assert_eq!(a.2, b.2, "{key} {attack:?}");
    }
}

#[test]
fn more_players_mean_more_of_everything() {
    let count = |players: u32, phase: u8, a: AttackId, key: &str| {
        let ts: Vec<V2> = (0..players)
            .map(|i| V2::new(100.0 - 60.0 * i as f32, 0.0))
            .collect();
        let (mut b, mut w) = boss_at(phase, a, ts[0]);
        w.players = players;
        let ev = w.until(&mut b, &ts, 8.0, OVER);
        let minions: u32 = ev
            .iter()
            .map(|e| match e {
                BrainEvent::Summon { count } => u32::from(*count),
                _ => 0,
            })
            .sum();
        (fired(&ev, key).len(), minions)
    };
    let weights = |n| count(n, 1, AttackId::Weights, "counterweight").0;
    assert_eq!((weights(1), weights(4)), (3, 6));
    let bobs = |n| count(n, 3, AttackId::Plumbfall, "plumb_fall").0;
    assert_eq!((bobs(1), bobs(3)), (3, 9));
    let minions = |n| count(n, 2, AttackId::Summon, "pan_wave").1;
    assert!(minions(4) > minions(1) && minions(1) == 1);
}

#[test]
fn the_fight_resets_only_once_the_arena_is_level() {
    let t = V2::new(100.0, 0.0);
    let (mut b, mut w) = boss_at(2, AttackId::Tip, t);
    b.hp = b.max_hp / 2;
    w.until(&mut b, &[t], 2.0, LIVE);
    let (mut last, mut reset) = (0.0f32, false);
    for _ in 0..(60 * 16) {
        let ev = w.step(&mut b, &[]);
        let now = tipped(&b);
        assert!((now - last).abs() < 0.05, "{last} -> {now}");
        last = now;
        reset |= ev.contains(&BrainEvent::Cue {
            cue: Cue::Reset,
            arg: 0,
        });
    }
    assert!(reset);
    assert_eq!((b.phase, b.hp, b.mode), (0, b.max_hp, Mode::Idle));
    assert_eq!(b.sprite_anim(V2::ZERO), "rest");
    assert!(b.contact_damage().is_none(), "dormant: harmless");
}

/// The boss's sounds hold the wind-up and the blow: the blow falls where they crash.
#[test]
fn the_blows_fall_on_their_sounds() {
    for phase in 1..=3 {
        for (attack, crash) in [
            (AttackId::Pan, 0.78),
            (AttackId::Swing, 0.65),
            (AttackId::Tip, 1.32),
        ] {
            let mut b = boss();
            let mut w = World::arena();
            b.phase = phase;
            b.r = (0..)
                .find(|r| boss::pattern_attack(&b.def.ai.boss, phase, *r) == attack)
                .unwrap();
            let t = [V2::new(70.0, 0.0)];
            w.until(&mut b, &t, 1.0, |b| b.winding_up());
            assert_eq!(b.n, attack);
            let mut secs = 0.0;
            loop {
                w.step(&mut b, &t);
                secs += DT;
                let blow = match attack {
                    AttackId::Tip => b.mode == Mode::Attack,
                    _ => b.strike(w.pos).is_some(),
                };
                if blow {
                    break;
                }
            }
            assert!((secs - crash).abs() <= 0.1, "{attack:?} p{phase}: {secs}");
        }
    }
}

#[test]
fn what_happens_is_heard_on_puppets_too() {
    use super::cues::{Look, sound};
    let cases: [(&str, V2, &[&str]); 7] = [
        ("thudkin", V2::new(90.0, 0.0), &["thudkin_land"]),
        ("glintwing", V2::new(150.0, 0.0), &["glintwing_shot"]),
        (
            "lacuna",
            V2::new(150.0, 0.0),
            &["lacuna_step", "lacuna_reave"],
        ),
        (
            "assayer",
            V2::new(150.0, 0.0),
            &["assayer_step", "lacuna_reave"],
        ),
        ("lintelhob", V2::new(26.0, 0.0), &["lintelhob_butt"]),
        ("lodehulk", V2::new(26.0, 0.0), &["lodehulk_press"]),
        ("splicer", V2::new(150.0, 0.0), &["splicer_snap"]),
    ];
    for (key, t, want) in cases {
        let mut b = brain(key);
        let mut w = World::at(V2::new(0.0, if key == "glintwing" { -70.0 } else { 0.0 }));
        w.allies = vec![(9, V2::new(-40.0, 0.0))];
        // It sees a snapshot every sixth tick.
        let mut p = brain(key);
        let (mut was, mut heard) = (Look::of(&p), Vec::new());
        for i in 0..(60 * 6) {
            w.step(&mut b, &[t]);
            if i == 200 && key == "splicer" {
                b.take_hit_from(1, side(1.0));
            }
            if i % 6 == 0 {
                p.restore(&b.wire());
            }
            heard.extend(sound(was, &p));
            was = Look::of(&p);
        }
        for s in want {
            assert!(heard.contains(s), "{key}: {s} in {heard:?}");
        }
    }
    let t = V2::new(60.0, 0.0);
    let (mut b, mut w) = boss_at(2, AttackId::Tip, t);
    w.until(&mut b, &[t], 2.0, LIVE);
    let was = Look::of(&b);
    w.until(&mut b, &[t], 9.0, OVER);
    assert_eq!(sound(was, &b), Some("poise_level"));
    let was = Look::of(&b);
    b.phase = 3;
    assert_eq!(sound(was, &b), Some("poise_line_snap"));
}

/// Every sheet row the Plumbless kinds' states ask for, and the drawn points the roster copies.
#[test]
fn plumbless_sheets_have_every_row() {
    let json = include_str!("../../../../../godot/assets/enemies/enemies.json");
    let (m, _) = crate::logic::sheet::parse_manifest(json).unwrap();
    let rows: [(&str, &[&str]); 7] = [
        (
            "thudkin",
            &["idle", "walk", "windup", "leap", "recover", "hurt", "death"],
        ),
        (
            "glintwing",
            &["glide", "windup", "shoot", "recover", "hurt", "death"],
        ),
        (
            "lacuna",
            &[
                "idle", "walk", "fade", "appear", "windup", "reave", "recover", "hurt", "death",
            ],
        ),
        (
            "assayer",
            &[
                "fade",
                "appear",
                "throw_windup",
                "throw",
                "recover",
                "death",
            ],
        ),
        (
            "lintelhob",
            &[
                "idle", "walk", "windup", "stoop", "recover", "hurt", "death",
            ],
        ),
        (
            "lodehulk",
            &[
                "idle", "walk", "windup", "press", "recover", "hurt", "death",
            ],
        ),
        (
            "splicer",
            &[
                "idle", "walk", "windup", "splice", "recover", "hurt", "death",
            ],
        ),
    ];
    for (key, rows) in rows {
        let def = m.get(key).unwrap_or_else(|| panic!("no sheet for {key}"));
        for r in rows {
            assert!(def.animations.contains_key(*r), "{key}: missing row {r}");
        }
        // The hurtbox is the sheet's.
        let k = catalog().by_name(key).unwrap();
        let hb = &def.extra["hitbox"];
        let at = |i: usize| hb[i].as_f64().unwrap() as f32;
        assert_eq!([at(2), at(3)], k.size, "{key}");
        let feet = [at(0) + at(2) / 2.0, at(1) + at(3)];
        assert_eq!(feet, k.sprite_feet, "{key}: feet");
    }
    let boss = &m["counterpoise"];
    for row in scales::PHASE_ROWS
        .iter()
        .flatten()
        .chain(["rest", "roar", "death"].iter())
    {
        assert!(boss.animations.contains_key(*row), "counterpoise: {row}");
    }
    assert!(!boss.animations["death"].looping);
    let points = &boss.extra["meta"]["points"];
    let at = |k: &str| {
        let p = |i: usize| {
            points[k][i]
                .as_f64()
                .unwrap_or_else(|| panic!("no point {k}")) as f32
        };
        [p(0) - boss.anchor[0], p(1) - boss.anchor[1]]
    };
    let bp = &catalog().by_name("counterpoise").unwrap().ai.boss;
    let near = |name: &str, got: [f32; 2]| {
        let want = at(name);
        let off = (want[0] - got[0]).abs().max((want[1] - got[1]).abs());
        assert!(off <= 3.0, "{name}: sheet {want:?}, roster {got:?}");
    };
    for (i, sfx) in ["", "_2", "_3"].iter().enumerate() {
        near(&format!("eye{sfx}"), bp.eye[i]);
        near(&format!("eye_tip{sfx}"), bp.eye_tip[i]);
    }
    near("eye_whirl_3", bp.eye_whirl);
    near("eye_rest", bp.eye_rest);
}
