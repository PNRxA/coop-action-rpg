//! Enemy projectiles (globs, orbs, shockwaves, falling shards, blasts): pure flight math.
//!
//! The zone's enemy authority fires a projectile (`GameEvent::ProjectileFired`) and every client
//! simulates it from the same initial conditions, so nothing else needs replicating. Each client
//! checks its own character against projectiles (victim-authoritative damage) and anyone can
//! strike a strikable one down with a slash (`GameEvent::ProjectileGone`).

use std::collections::BTreeMap;

use coop_protocol::PlayerId;

use super::enemy_ai::defs::ProjectileDef;
use super::math::{Rect, V2};

/// Projectile kind ids with this bit set were deflected by a player (harmless to players,
/// they hurt enemies instead).
pub const FRIENDLY_BIT: u8 = 0x80;

/// The mini-bosses' projectiles have ids from here on (docs/MINIBOSSES.md).
pub const FIRST_MINI_KIND: u8 = 32;

/// Shots of one player's in the air at once, and of all together. Whoever simulates a zone fires
/// for all of its foes: some forty, each with a volley of a handful at most, and a boss's rain.
pub const MOST_OF_ONE: usize = 512;
const MOST: usize = 2048;

/// Whether another shot of `from`'s may fly, with these `(sender, seq)` in the air.
pub fn has_room<T>(shots: &BTreeMap<(PlayerId, u32), T>, from: PlayerId) -> bool {
    let theirs = shots.range((from, 0)..=(from, u32::MAX));
    shots.len() < MOST && theirs.count() < MOST_OF_ONE
}

#[derive(Debug, Clone, PartialEq)]
pub struct Projectile {
    pub kind: u8,
    /// Centre (or bottom-centre for ground waves).
    pub pos: V2,
    pub vel: V2,
    pub gravity: f32,
    pub size: V2,
    /// Telegraph time left before it moves / becomes dangerous.
    pub delay: f32,
    /// Seconds of flight so far (after the delay).
    pub age: f32,
    pub life: f32,
    pub damage: i32,
    pub strikable: bool,
    pub ground: bool,
    pub pierce: bool,
    /// Its hit area is a disc, not a box.
    pub round: bool,
    /// Deflected by a player: hurts enemies, not players.
    pub friendly: bool,
}

/// What happened during a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Flying,
    /// Hit level geometry (bursts).
    HitSolid,
    /// Ran out of life.
    Expired,
}

impl Projectile {
    pub fn new(def: &ProjectileDef, pos: V2, vel: V2, delay: f32) -> Self {
        Self {
            kind: def.id,
            pos,
            vel,
            gravity: def.gravity,
            size: V2::new(def.size[0], def.size[1]),
            delay: delay.max(0.0),
            age: 0.0,
            life: def.life,
            damage: def.damage,
            strikable: def.strikable,
            ground: def.ground,
            pierce: def.pierce,
            round: def.round,
            friendly: false,
        }
    }

    /// Dangerous / hittable now (telegraph over).
    pub fn live(&self) -> bool {
        self.delay <= 0.0
    }

    pub fn rect(&self) -> Rect {
        if self.ground {
            Rect::from_feet(self.pos, self.size.x, self.size.y)
        } else {
            Rect::new(
                self.pos.x - self.size.x / 2.0,
                self.pos.y - self.size.y / 2.0,
                self.size.x,
                self.size.y,
            )
        }
    }

    /// Whether its hit area touches `r`.
    pub fn touches(&self, r: &Rect) -> bool {
        if !self.round {
            return self.rect().intersects(r);
        }
        (self.pos - r.nearest(self.pos)).length() < self.size.x / 2.0
    }

    /// Advances by `dt` against level geometry (`solids`: walls/floors; one-way platforms are
    /// not included, projectiles fly through them).
    pub fn step(&mut self, dt: f32, solids: &[Rect]) -> Step {
        self.step_through(dt, |probe| solids.iter().any(|s| s.intersects(probe)))
    }

    /// The same where `solid` says whether there is rock in a box.
    pub fn step_through(&mut self, dt: f32, solid: impl Fn(&Rect) -> bool) -> Step {
        if self.delay > 0.0 {
            self.delay -= dt;
            if self.delay > 0.0 {
                return Step::Flying;
            }
        }
        self.age += dt;
        if self.age >= self.life {
            return Step::Expired;
        }
        // A standing area (a toll's ring, an ink cloud, a puff of salt) only ends by its life:
        // the floor and walls it overlaps don't burst it.
        // (Older ground areas burst at a wall; a mini-boss's marked spot keeps its promise there.)
        let stands = !self.ground || self.kind >= FIRST_MINI_KIND;
        if stands && self.vel == V2::ZERO && self.gravity == 0.0 {
            return Step::Flying;
        }
        self.vel.y += self.gravity * dt;
        self.pos += self.vel * dt;
        // Ground waves only stop at walls: probe their upper part (the floor under them is fine).
        let probe = if self.ground {
            let r = self.rect();
            Rect::new(r.pos.x, r.pos.y, r.size.x, (r.size.y - 3.0).max(1.0))
        } else {
            // A smaller core so grazing a corner doesn't pop it.
            let r = self.rect();
            Rect::new(
                r.pos.x + r.size.x * 0.25,
                r.pos.y + r.size.y * 0.25,
                r.size.x * 0.5,
                r.size.y * 0.5,
            )
        };
        if solid(&probe) {
            Step::HitSolid
        } else {
            Step::Flying
        }
    }

    /// Reflects it back along where it came from (a well-timed slash): friendly, a bit faster,
    /// no gravity drift for the first stretch so the return is readable.
    pub fn deflect(&mut self, toward: Option<V2>) {
        let speed = self.vel.length().max(160.0) * 1.15;
        let dir = match toward {
            Some(t) => (t - self.pos).normalized(),
            None => (self.vel * -1.0).normalized(),
        };
        self.vel = dir * speed;
        self.gravity *= 0.3;
        self.friendly = true;
        self.age = 0.0;
        self.life = self.life.max(2.0);
    }
}

/// Launch velocity that lobs a projectile from `from` onto `to` under gravity `g`, with a flight
/// time proportional to the horizontal distance (`dx / pace`, clamped to `[t_min, t_max]`).
/// Always reaches the target point (unlike a fixed-speed solve), so the arc is predictable.
pub fn lob_velocity(from: V2, to: V2, g: f32, pace: f32, t_min: f32, t_max: f32) -> V2 {
    let d = to - from;
    let t = (d.x.abs() / pace.max(1.0)).clamp(t_min.max(0.05), t_max.max(t_min.max(0.05)));
    V2::new(d.x / t, (d.y - 0.5 * g * t * t) / t)
}

/// Where a lobbed projectile is after `t` seconds (for tests / previews).
pub fn ballistic_at(from: V2, vel: V2, g: f32, t: f32) -> V2 {
    V2::new(from.x + vel.x * t, from.y + vel.y * t + 0.5 * g * t * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_ai::defs::projectile_def;

    fn glob() -> Projectile {
        Projectile::new(projectile_def(1).unwrap(), V2::new(0.0, 0.0), V2::ZERO, 0.0)
    }

    #[test]
    fn lob_lands_on_the_target() {
        for to in [
            V2::new(120.0, 0.0),
            V2::new(-80.0, 30.0),
            V2::new(40.0, -40.0),
            V2::new(5.0, 10.0),
        ] {
            let from = V2::new(0.0, 0.0);
            let v = lob_velocity(from, to, 420.0, 150.0, 0.55, 1.25);
            let t = (to.x.abs() / 150.0).clamp(0.55, 1.25);
            let at = ballistic_at(from, v, 420.0, t);
            assert!((at - to).length() < 0.01, "{to:?} -> {at:?}");
            // Lobs go up first (readable arc).
            assert!(v.y < 0.0);
        }
    }

    #[test]
    fn simulated_flight_matches_the_formula() {
        let from = V2::new(10.0, 100.0);
        let to = V2::new(130.0, 100.0);
        let mut p = glob();
        p.pos = from;
        p.vel = lob_velocity(from, to, p.gravity, 150.0, 0.55, 1.25);
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        while t < 0.8 - dt / 2.0 {
            assert_eq!(p.step(dt, &[]), Step::Flying);
            t += dt;
        }
        // Semi-implicit Euler drifts a little; within a few pixels of the target.
        assert!((p.pos - to).length() < 6.0, "{:?}", p.pos);
    }

    #[test]
    fn delay_holds_then_flies_and_solids_burst_it() {
        let mut p = glob();
        p.vel = V2::new(100.0, 0.0);
        p.gravity = 0.0;
        p.delay = 0.1;
        assert!(!p.live());
        p.step(0.05, &[]);
        assert_eq!(p.pos, V2::ZERO, "held during the telegraph");
        p.step(0.06, &[]);
        assert!(p.live());
        let wall = [Rect::new(20.0, -50.0, 16.0, 100.0)];
        let mut hit = false;
        for _ in 0..30 {
            if p.step(1.0 / 60.0, &wall) == Step::HitSolid {
                hit = true;
                break;
            }
        }
        assert!(hit);
    }

    #[test]
    fn ground_wave_slides_over_the_floor_and_stops_at_walls() {
        let def = projectile_def(3).unwrap();
        assert!(def.ground && !def.strikable);
        let floor = Rect::new(-500.0, 0.0, 1000.0, 16.0);
        let wall = Rect::new(100.0, -64.0, 16.0, 64.0);
        let mut p = Projectile::new(def, V2::ZERO, V2::new(150.0, 0.0), 0.0);
        let mut steps = 0;
        let res = loop {
            steps += 1;
            let s = p.step(1.0 / 60.0, &[floor, wall]);
            if s != Step::Flying {
                break s;
            }
        };
        assert_eq!(res, Step::HitSolid);
        assert!(p.pos.x > 80.0, "rode the floor to the wall ({steps} steps)");
        // A wave is low: a jump (feet 20 px up) clears it.
        let jumping = Rect::from_feet(V2::new(40.0, -20.0), 10.0, 26.0);
        let mut w = Projectile::new(def, V2::new(40.0, 0.0), V2::ZERO, 0.0);
        w.step(0.0, &[]);
        assert!(!w.rect().intersects(&jumping));
        let standing = Rect::from_feet(V2::new(40.0, 0.0), 10.0, 26.0);
        assert!(w.rect().intersects(&standing));
    }

    #[test]
    fn expires_and_deflects() {
        let mut p = glob();
        p.vel = V2::new(-120.0, 0.0);
        p.gravity = 0.0;
        p.deflect(None);
        assert!(p.friendly && p.vel.x > 120.0);
        p.deflect(Some(V2::new(0.0, -100.0)));
        assert!(p.vel.y < 0.0 && p.vel.x.abs() < 1.0);
        let mut q = glob();
        q.life = 0.1;
        let mut r = Step::Flying;
        for _ in 0..10 {
            r = q.step(0.016, &[]);
            if r != Step::Flying {
                break;
            }
        }
        assert_eq!(r, Step::Expired);
    }

    #[test]
    fn a_standing_area_is_not_burst_by_the_floor_it_overlaps() {
        use crate::enemy_ai::{projectile_def, projectile_id};
        // A toll rung 14 px over the floor, next to a wall.
        let solids = [
            Rect::new(-200.0, 14.0, 400.0, 32.0),
            Rect::new(12.0, -100.0, 32.0, 200.0),
        ];
        for key in ["knell_ring", "ink_cloud", "salt_puff"] {
            let mut p = {
                let def = projectile_def(projectile_id(key)).unwrap();
                Projectile::new(def, V2::ZERO, V2::ZERO, 0.0)
            };
            let mut n = 0;
            let end = loop {
                n += 1;
                match p.step(1.0 / 60.0, &solids) {
                    Step::Flying => {}
                    s => break s,
                }
            };
            assert!(
                matches!(end, Step::Expired) && n > 3,
                "{key}: {end:?} after {n}"
            );
        }
    }

    #[test]
    fn a_round_one_meets_a_body_at_no_place_without_a_panic() {
        let mut defs = (0..=u8::MAX).filter_map(crate::enemy_ai::projectile_def);
        let def = defs.next().unwrap();
        let mut p = Projectile::new(def, V2::ZERO, V2::ZERO, 0.0);
        p.round = true;
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            p.touches(&Rect::new(bad, bad, 10.0, 10.0));
        }
    }

    #[test]
    fn one_player_does_not_fill_the_air() {
        let mut air = BTreeMap::new();
        let mut fly = |from: u32, n: u32| -> usize {
            let flew = (0..n).filter(|seq| {
                let room = has_room(&air, PlayerId(from));
                if room {
                    air.insert((PlayerId(from), *seq), ());
                }
                room
            });
            flew.count()
        };
        // (Forty foes with a volley of eight each.)
        assert_eq!(fly(1, 320), 320);
        assert_eq!(fly(2, 50_000), MOST_OF_ONE);
        assert_eq!(fly(3, 320), 320, "the others' still fly");
        let more: usize = (4..100).map(|p| fly(p, 5000)).sum();
        assert_eq!(more + 320 + 320 + MOST_OF_ONE, MOST);
    }
}
