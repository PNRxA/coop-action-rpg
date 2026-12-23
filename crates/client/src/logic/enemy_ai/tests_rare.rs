//! Rare foes (docs/MINIBOSSES.md): each way does what it says, fairly, and finds home again.

use super::rare::{self, BREATH, PATIENCE};
use super::*;

const DT: f32 = 1.0 / 60.0;

/// A strip of terrain with real floors, walls and spikes.
pub(super) struct World {
    pub solids: Vec<Rect>,
    /// One-way floors.
    pub platforms: Vec<Rect>,
    pub spikes: Vec<Rect>,
    pub span: (f32, f32),
    pub pos: V2,
    pub vel: V2,
    pub on_floor: bool,
    pub on_ceiling: bool,
    pub wall: i8,
    pub water: Option<f32>,
}

impl World {
    /// Floors `(x0, x1, y)`, solid down to y = 400.
    pub fn new(floors: &[(f32, f32, f32)]) -> Self {
        let rock = |&(a, b, y): &(f32, f32, f32)| Rect::new(a, y, b - a, 400.0 - y);
        let lo = floors.iter().map(|f| f.0).fold(f32::MAX, f32::min);
        let hi = floors.iter().map(|f| f.1).fold(f32::MIN, f32::max);
        Self {
            solids: floors.iter().map(rock).collect(),
            platforms: Vec::new(),
            spikes: Vec::new(),
            span: (lo, hi),
            pos: V2::ZERO,
            vel: V2::ZERO,
            on_floor: true,
            on_ceiling: false,
            wall: 0,
            water: None,
        }
    }

    pub fn step(&mut self, b: &mut EnemyBrain, targets: &[V2]) -> Vec<BrainEvent> {
        let half = b.size().x / 2.0;
        let d = {
            let f = Footing {
                solids: &self.solids,
                platforms: &self.platforms,
                gates: &[],
                span: self.span,
            };
            let ahead = self.pos + V2::new(f32::from(b.facing) * (half + 3.0), 0.0);
            let mut s = Sense::new(DT, self.pos, targets);
            s.vel = self.vel;
            s.on_floor = self.on_floor;
            s.wall = self.wall;
            s.ledge = self.on_floor && f.floor_below(ahead, 8.0).is_none();
            s.footing = Some(f);
            s.hazards = &self.spikes;
            s.on_ceiling = self.on_ceiling;
            s.water = self.water;
            b.tick(&s)
        };
        if let Some(p) = d.snap {
            self.pos = p;
        }
        self.vel = V2::new(d.vx, d.vy.unwrap_or(self.vel.y));
        if d.gravity {
            self.vel.y = (self.vel.y + 900.0 * DT).min(400.0);
        }
        // One axis after the other, as a body slides.
        let h = b.size().y;
        let hits = |p: V2| {
            let body = Rect::new(p.x - half, p.y - h, half * 2.0, h - 0.1);
            self.solids.iter().find(|r| r.intersects(&body)).copied()
        };
        self.wall = 0;
        let x = V2::new(self.pos.x + self.vel.x * DT, self.pos.y);
        if hits(x).is_some() || x.x - half < self.span.0 || x.x + half > self.span.1 {
            self.wall = if self.vel.x > 0.0 { 1 } else { -1 };
            self.vel.x = 0.0;
        } else {
            self.pos = x;
        }
        let y = V2::new(self.pos.x, self.pos.y + self.vel.y * DT);
        (self.on_floor, self.on_ceiling) = (false, false);
        let plank = self.platforms.iter().find(|r| {
            let over = self.pos.x + half > r.pos.x && self.pos.x - half < r.pos.x + r.size.x;
            over && self.vel.y >= 0.0 && self.pos.y <= r.pos.y + 0.01 && y.y >= r.pos.y
        });
        if let Some(r) = plank.copied().or_else(|| hits(y)) {
            if self.vel.y >= 0.0 {
                self.pos.y = r.pos.y;
                self.on_floor = true;
            } else {
                self.pos.y = r.pos.y + r.size.y + h;
                self.on_ceiling = true;
            }
            self.vel.y = 0.0;
        } else {
            self.pos = y;
        }
        let half_box = Rect::new(self.pos.x - half, self.pos.y - 8.0, half * 2.0, 8.0);
        assert!(
            !self.on_floor || !self.spikes.iter().any(|s| s.intersects(&half_box)),
            "{} stands in spikes at {:?}",
            b.def.key,
            self.pos
        );
        std::mem::take(&mut b.events)
    }
}

fn kinds(way: defs::RareWay) -> impl Iterator<Item = &'static EnemyDef> {
    catalog()
        .kinds
        .iter()
        .filter(move |k| k.ai.rare.as_ref().is_some_and(|r| r.way == way))
}

fn run_after(from: f32, to: f32) -> f32 {
    from + (to - from).signum() * (120.0 * DT).min((to - from).abs())
}

#[test]
fn a_fleeing_one_outruns_a_run_and_has_to_catch_its_breath() {
    let p = crate::logic::movement::MoveParams::default();
    for d in kinds(defs::RareWay::Flee) {
        assert!(d.chase_speed > p.run_speed * 1.1 && d.chase_speed < p.dash_speed * 0.7);
        let mut w = World::new(&[(-2000.0, 2000.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        let mut t = V2::new(-100.0, 0.0);
        let (mut widest, mut open) = (0.0f32, 0);
        for _ in 0..(2.5 * 60.0) as u32 {
            w.step(&mut b, &[t]);
            t.x = run_after(t.x, w.pos.x);
            widest = widest.max(w.pos.x - t.x);
        }
        assert!(widest > 110.0, "{}: {widest}", d.key);
        assert!(b.contact_damage().is_none());
        for _ in 0..((BREATH + 1.5) * 60.0) as u32 {
            w.step(&mut b, &[t]);
            open += u32::from(b.vulnerable());
        }
        assert!((60..90).contains(&open), "{}: open {open} ticks", d.key);
    }
}

#[test]
fn it_hops_gaps_ledges_and_spikes_and_turns_at_a_dead_end() {
    // A gap, a step up, spikes, then a cliff nobody comes down from and the edge of the map.
    let floors = [
        (-120.0, 100.0, 0.0),
        (148.0, 250.0, 0.0),
        (250.0, 440.0, -32.0),
    ];
    for d in kinds(defs::RareWay::Flee) {
        let mut w = World::new(&floors);
        w.spikes = vec![Rect::new(330.0, -48.0, 16.0, 16.0)];
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        let mut t = V2::new(-60.0, 0.0);
        let (mut right, mut back) = (0.0f32, false);
        for _ in 0..12 * 60 {
            w.step(&mut b, &[t]);
            t = V2::new(run_after(t.x, w.pos.x), w.pos.y);
            right = right.max(w.pos.x);
            back |= right > 380.0 && w.pos.x < t.x - 20.0;
            assert!(w.pos.y <= 0.5, "{} fell at {:?}", d.key, w.pos);
        }
        assert!(right > 380.0, "{} got to {right}", d.key);
        assert!(back, "{} never ran past", d.key);
    }
}

#[test]
fn it_goes_home_when_nobody_is_after_it() {
    let floors = [
        (-120.0, 100.0, 0.0),
        (148.0, 250.0, 0.0),
        (250.0, 440.0, -32.0),
    ];
    for d in kinds(defs::RareWay::Flee) {
        let mut w = World::new(&floors);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        w.pos = V2::new(400.0, -32.0);
        for _ in 0..40 * 60 {
            w.step(&mut b, &[]);
        }
        assert!(w.pos.x.abs() < 80.0, "{} at {:?}", d.key, w.pos);
        // Down a hole there is no way out of: back at once.
        w.pos = V2::new(120.0, 300.0);
        w.on_floor = false;
        w.step(&mut b, &[]);
        assert!(w.pos.length() < 20.0);
    }
}

#[test]
fn chased_for_long_it_is_gone_without_a_trace() {
    for d in kinds(defs::RareWay::Flee) {
        let mut w = World::new(&[(-300.0, 300.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        let mut puffed = 0;
        for i in 0..40 * 60 {
            let t = V2::new(w.pos.x - 90.0, 0.0);
            w.step(&mut b, &[t]);
            puffed += u32::from(rare::gone(&b));
            // (And whoever takes over in the middle doesn't start counting again.)
            if i == 600 {
                let mut c = EnemyBrain::new(d, V2::ZERO, 5);
                c.hp = b.hp;
                c.facing = b.facing;
                c.restore(&b.wire());
                b = c;
            }
            if !b.alive() {
                let secs = i as f32 * DT;
                assert!((PATIENCE..PATIENCE + 3.0).contains(&secs), "{secs}");
                break;
            }
        }
        assert!(!b.alive() && puffed > 10, "{}", d.key);
        assert!(b.respawn_in().is_infinite());
    }
}

/// Plays `secs`; returns for how many ticks it stood open.
fn watch(w: &mut World, b: &mut EnemyBrain, t: V2, secs: f32) -> u32 {
    (0..(secs * 60.0) as u32)
        .map(|_| {
            w.step(b, &[t]);
            u32::from(b.mode == Mode::Chase)
        })
        .sum()
}

#[test]
fn a_hiding_one_peeks_only_while_nobody_is_close() {
    for d in kinds(defs::RareWay::Hide) {
        let mut w = World::new(&[(-300.0, 300.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        assert_eq!(b.sprite_anim(V2::ZERO), "hidden");
        assert!(!b.shows_itself() && b.worth(100, V2::ZERO) == 10);
        assert_eq!(watch(&mut w, &mut b, V2::new(30.0, 0.0), 12.0), 0, "close");
        // Nor does it turn about under somebody's nose.
        let side = b.facing;
        for _ in 0..600 {
            w.step(&mut b, &[V2::new(30.0, 0.0)]);
            assert_eq!(b.facing, side, "{} stirs", d.key);
        }
        assert!(
            watch(&mut w, &mut b, V2::new(120.0, 0.0), 12.0) > 120,
            "far"
        );
        // From behind there is a chance too (it looks one way, then the other).
        assert!(
            watch(&mut w, &mut b, V2::new(60.0, 0.0), 14.0) > 60,
            "behind"
        );
        while b.mode != Mode::Chase {
            w.step(&mut b, &[V2::new(120.0, 0.0)]);
        }
        assert_eq!(b.worth(100, V2::ZERO), 100);
        // Someone walks up: shut. Someone dashes in: too quick for it.
        let mut x = 80.0;
        while x > 40.0 {
            x -= 2.0;
            w.step(&mut b, &[V2::new(x, 0.0)]);
        }
        assert_eq!(b.mode, Mode::Idle, "{} saw them walk up", d.key);
        while b.mode != Mode::Chase {
            w.step(&mut b, &[V2::new(120.0, 0.0)]);
        }
        let mut x = 90.0;
        while x > 24.0 {
            x -= 280.0 * DT;
            w.step(&mut b, &[V2::new(x, 0.0)]);
        }
        assert_eq!(b.mode, Mode::Chase, "{} was too slow", d.key);
    }
}

#[test]
fn prodded_it_bites_once_and_then_stands_open() {
    for d in kinds(defs::RareWay::Hide) {
        let mut w = World::new(&[(-300.0, 300.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        let t = V2::new(28.0, 0.0);
        b.take_hit_from(20, V2::new(-40.0, 0.0));
        assert_eq!(b.hp, b.max_hp - 2);
        let warned = b.events.iter().any(
            |e| matches!(e, BrainEvent::Telegraph { attack: AttackId::Bite, secs, .. } if *secs >= 0.5),
        );
        assert!(warned, "{}", d.key);
        let (mut live, mut open, mut windup) = (0, 0, 0);
        while b.mode != Mode::Idle {
            w.step(&mut b, &[t]);
            windup += u32::from(b.mode == Mode::Windup);
            if let Some((r, dmg, _)) = b.strike(w.pos) {
                live += 1;
                // Reaches who stands in front of it, not who has stepped back.
                assert!(dmg > 0 && r.intersects(&Rect::from_feet(V2::new(22.0, 0.0), 10.0, 24.0)));
                assert!(!r.intersects(&Rect::from_feet(V2::new(40.0, 0.0), 10.0, 24.0)));
            }
            open += u32::from(b.mode == Mode::Recover);
        }
        assert!(windup >= 30 && (8..16).contains(&live), "{windup} {live}");
        assert!((85..=95).contains(&open), "{}: {open}", d.key);
    }
}

#[test]
fn a_caller_keeps_its_distance_and_calls_now_and_then() {
    for d in kinds(defs::RareWay::Call) {
        let mut w = World::new(&[(-900.0, 900.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        let mut calls = Vec::new();
        for i in 0..20 * 60 {
            // Someone who follows, slower than a run.
            let t = V2::new(w.pos.x - 60.0, 0.0);
            for e in w.step(&mut b, &[t]) {
                if let BrainEvent::Call { range } = e {
                    assert_eq!(range, 400.0);
                    calls.push(i as f32 * DT);
                }
            }
            assert!(b.contact_damage().is_none() && b.strike(w.pos).is_none());
        }
        assert!(w.pos.x > 100.0, "{} backs away: {}", d.key, w.pos.x);
        assert!(calls.len() >= 2 && calls[0] >= 0.58, "{calls:?}");
        assert!(calls.windows(2).all(|c| c[1] - c[0] >= 9.0), "{calls:?}");
    }
}

#[test]
fn a_blow_takes_the_callers_breath_away() {
    for d in kinds(defs::RareWay::Call) {
        let mut w = World::new(&[(-900.0, 900.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        let t = V2::new(-100.0, 0.0);
        while b.mode != Mode::Windup {
            w.step(&mut b, &[t]);
        }
        b.take_hit_from(1, V2::new(40.0, 0.0));
        for _ in 0..4 * 60 {
            let ev = w.step(&mut b, &[t]);
            assert!(!ev.iter().any(|e| matches!(e, BrainEvent::Call { .. })));
        }
    }
}

#[test]
fn a_puppet_of_a_rare_foe_shows_the_same() {
    for d in catalog().kinds.iter().filter(|k| k.is_rare()) {
        let mut w = World::new(&[(-600.0, 600.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        for i in 0..20 * 60 {
            let t = V2::new((i as f32 * 0.02).sin() * 200.0, 0.0);
            if i % 400 == 200 {
                b.take_hit_from(1, V2::new(40.0, 0.0));
            }
            w.step(&mut b, &[t]);
            let mut c = EnemyBrain::new(d, V2::ZERO, 5);
            c.hp = b.hp;
            c.facing = b.facing;
            c.restore(&b.wire());
            assert_eq!(c.sprite_anim(w.vel), b.sprite_anim(w.vel), "{}", d.key);
            assert_eq!(c.strike(w.pos), b.strike(w.pos));
            assert_eq!(c.worth(100, V2::ZERO), b.worth(100, V2::ZERO));
            assert_eq!(c.vulnerable(), b.vulnerable());
        }
    }
}

#[test]
fn nobody_picks_a_rare_foe_off_from_afar() {
    let from = V2::new(320.0, 0.0);
    let knock = V2::new(-60.0, 0.0);
    for d in catalog().kinds.iter().filter(|k| k.is_rare()) {
        let mut w = World::new(&[(-900.0, 900.0, 0.0)]);
        let mut b = EnemyBrain::new(d, V2::ZERO, 5);
        // (One that hides is shut just now.)
        b.cd = if rare::hidden(&b) { 9.0 } else { 0.0 };
        w.step(&mut b, &[from]);
        b.take_shot(20, knock, w.pos, from);
        let mut calls = 0;
        for _ in 0..90 {
            let ev = w.step(&mut b, &[from]);
            calls += ev
                .iter()
                .filter(|e| matches!(e, BrainEvent::Call { .. }))
                .count();
        }
        match d.ai.rare.as_ref().unwrap().way {
            defs::RareWay::Flee => assert!(w.pos.x < -100.0, "{} at {:?}", d.key, w.pos),
            defs::RareWay::Hide => {
                assert!(rare::hidden(&b), "{}", d.key);
                assert_eq!(b.hp, b.max_hp - 2);
                // Found out: from now on the aim finds it too.
                assert!(b.draws_aim() && !EnemyBrain::new(d, V2::ZERO, 5).draws_aim());
            }
            defs::RareWay::Call => assert_eq!(calls, 1, "{}", d.key),
        }
    }
}

#[test]
fn a_cornered_caller_looks_at_who_comes_and_keeps_to_it() {
    for d in kinds(defs::RareWay::Call) {
        for wall in [false, true] {
            let mut w = World::new(&[(-900.0, 60.0, 0.0)]);
            w.span.1 = 200.0;
            if wall {
                w.solids.push(Rect::new(60.0, -80.0, 16.0, 200.0));
            }
            let mut b = EnemyBrain::new(d, V2::ZERO, 5);
            for _ in 0..600 {
                let t = V2::new(w.pos.x - 60.0, 0.0);
                w.step(&mut b, &[t]);
            }
            let (mut side, mut turns) = (b.facing, 0);
            for _ in 0..300 {
                let t = V2::new(w.pos.x - 60.0, 0.0);
                w.step(&mut b, &[t]);
                turns += u32::from(b.facing != side);
                side = b.facing;
            }
            assert!(turns <= 2, "{} (wall: {wall}): {turns}", d.key);
            assert_eq!(side, -1, "{}", d.key);
        }
    }
}
