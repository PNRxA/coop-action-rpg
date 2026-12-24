//! Foes stay in their zone. Exits in the floor are open shafts with nothing at their end, and a foe
//! that went over the rim fell for ever: alive, out of reach, and whatever waited for the zone to be
//! cleared waited with it. (A Stonehorn's charge looked for the edge, the skid after it didn't:
//! [`EnemyBrain::tick`].) Two things see to it, for every kind:
//!
//! - [`brink`]: nobody on foot gets over a drop without a floor under it, by its own legs, by a blow or
//!   in a hop a blow gave it (in the air a brain sees no ledge, [`Sense::ledge`]). Only a leap of its
//!   own that comes down on a floor beyond goes on. (Struck in the middle of that it may still fall in.)
//! - [`Keep`]: whoever is outside all the same, or somewhere it can't walk home from with nobody to
//!   fight, is put back at its home by the zone's authority. It keeps its health; nobody killed it.

use super::footing::Footing;
use super::{Archetype, EnemyBrain, Mode, Sense};
use crate::logic::math::{V2, between};
use crate::logic::zone::TILE;

/// Past the zone's edge by this much is outside.
const MARGIN: f32 = 16.0;
/// Bosses and mini-bosses may have a move that leaves the picture: outside for this long, they are lost.
const BOSS_OUT: f32 = 2.0;
/// Without a way home and with nobody to fight for this long, a foe is put back: sooner if nobody is
/// there to see it.
const ASTRAY: f32 = 20.0;
const ASTRAY_SEEN: f32 = 40.0;
const UNSEEN: f32 = 380.0;
/// Nobody is put down this close to a player, who would be hurt out of nowhere.
const ROOM: f32 = 64.0;
/// This close to home nobody is lost.
const NEAR: f32 = 48.0;
/// How often it is asked whether a foe has a way home.
const LOOK_EVERY: f32 = 0.5;
/// What flies and hasn't come home by itself is stuck behind something: this far off.
const FAR_OFF: f32 = 140.0;
const GRAVITY: f32 = 900.0;
const FALL: f32 = 400.0;

/// The zone's terrain and how high the zone is (px).
#[derive(Debug, Clone, Copy)]
pub struct Bounds<'a> {
    pub ground: Footing<'a>,
    /// [`crate::logic::level::Level::deepest`].
    pub deepest: &'a [f32],
    pub height: f32,
}

/// Why a foe was put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    Outside,
    Astray,
}

impl Bounds<'_> {
    /// Nothing to land on under `p`.
    pub fn bottomless(&self, p: V2) -> bool {
        let col = (p.x / TILE).floor();
        let floor = (col >= 0.0)
            .then(|| self.deepest.get(col as usize))
            .flatten();
        floor.is_none_or(|y| p.y > *y + 2.0)
    }

    /// A body of `size` with its feet there is out of the zone.
    pub fn outside(&self, feet: V2, size: V2) -> bool {
        let (lo, hi) = self.ground.span;
        !(feet.x.is_finite() && feet.y.is_finite())
            || feet.y - size.y > self.height
            || feet.y < -MARGIN
            || feet.x < lo - MARGIN * 2.0
            || feet.x > hi + MARGIN * 2.0
    }

    /// Where a foe of `size` that belongs at `home` can be put: there, or on the nearest floor it fits
    /// on, should its home be over a shaft or outside.
    pub fn settle(&self, home: V2, size: V2, flies: bool) -> V2 {
        if !self.outside(home, size) && (flies || !self.bottomless(home)) {
            return home;
        }
        let half = size.x / 2.0;
        let floors = self.ground.solids.iter().chain(self.ground.platforms);
        floors
            .map(|r| {
                let (a, b) = (r.pos.x + half, r.pos.x + r.size.x - half);
                V2::new(between(home.x, a, b.max(a)), r.pos.y)
            })
            .filter(|p| self.ground.holds(*p, size) && !self.bottomless(*p))
            .min_by(|p, q| (*p - home).length().total_cmp(&(*q - home).length()))
            .unwrap_or(home)
    }

    /// Where a foe comes back to: home, or a little beside it on the same floor if a player stands there.
    /// `None`: they stand all over the place.
    pub fn way_back(&self, b: &EnemyBrain, targets: &[V2]) -> Option<V2> {
        let (size, flies) = (b.size(), b.def.flies());
        let home = self.settle(b.home, size, flies);
        let free = |p: &V2| !targets.iter().any(|t| (*t - *p).length() < ROOM);
        // (Up at its ceiling it isn't in anybody's way.)
        if b.def.archetype == Archetype::Dropper || free(&home) {
            return Some(home);
        }
        let floor = self.ground.floor_below(home, f32::INFINITY);
        [96.0, -96.0, 160.0, -160.0]
            .into_iter()
            .filter_map(|dx| {
                if flies {
                    let p = home + V2::new(dx, 0.0);
                    return self.ground.flies(home, p, size).then_some(p);
                }
                let at = V2::new(home.x, floor?);
                let p = at + V2::new(dx, 0.0);
                (self.ground.holds(p, size) && self.ground.walks(at, p.x, size)).then_some(p)
            })
            .find(free)
    }

    /// Going on like this through the air, does it come down on a floor?
    fn lands(&self, feet: V2, vel: V2, size: V2) -> bool {
        const STEP: f32 = 1.0 / 60.0;
        let toe = vel.x.signum() * size.x / 2.0;
        let (mut p, mut vy) = (feet, vel.y);
        while p.y <= self.height {
            vy = (vy + GRAVITY * STEP).min(FALL);
            let next = p + V2::new(vel.x, vy) * STEP;
            if vy >= 0.0
                && self
                    .ground
                    .floor_below(V2::new(next.x, p.y + 2.0), next.y - p.y)
                    .is_some()
            {
                return true;
            }
            // A wall in the way: from there it goes straight down.
            let lead = V2::new(next.x + toe, next.y - 2.0);
            let mut walls = self.ground.solids.iter().chain(self.ground.gates);
            if walls.any(|r| r.contains(lead)) {
                return !self.bottomless(p);
            }
            p = next;
        }
        false
    }
}

/// How it is on its feet: on the floor, or in the middle of a leap of its own (a blow ends that).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Legs {
    pub on_floor: bool,
    pub leaping: bool,
}

/// On foot or falling at `feet` with `vel`, a physics step of `dt` ahead: the speed to go on with
/// instead, if the next step were over a drop it doesn't come down from. It is set right on the rim.
pub fn brink(z: &Bounds, feet: V2, vel: V2, size: V2, legs: Legs, dt: f32) -> Option<f32> {
    if vel.x == 0.0 {
        return None;
    }
    let next = V2::new(feet.x + vel.x * dt, feet.y);
    if !z.bottomless(next) {
        return None;
    }
    let dir = vel.x.signum();
    if z.bottomless(feet) {
        // Over it already: with a heel or a toe still on the rim it goes no further out.
        let toe = V2::new(feet.x + dir * size.x / 2.0, feet.y);
        return (legs.on_floor && z.bottomless(toe)).then_some(0.0);
    }
    if legs.leaping && z.lands(feet, vel, size) {
        return None;
    }
    let col = (next.x / TILE).floor();
    let rim = if dir > 0.0 {
        col * TILE - 0.5
    } else {
        (col + 1.0) * TILE + 0.5
    };
    let vx = (rim - feet.x) / dt.max(1e-4);
    Some(if vx * dir > 0.0 { vx } else { 0.0 })
}

/// How long a foe has been outside, or without a way home (authority; a new one starts over).
#[derive(Debug, Clone, Copy, Default)]
pub struct Keep {
    out_t: f32,
    astray_t: f32,
    look_t: f32,
    leaping: bool,
}

impl Keep {
    /// Once per step: `vy` is what its brain asks for (none: the fall goes on), `struck` a blow that
    /// throws it now.
    pub fn legs(&mut self, vy: Option<f32>, on_floor: bool, struck: bool) -> Legs {
        self.leaping = !struck && (vy.is_some_and(|v| v < 0.0) || self.leaping && !on_floor);
        Legs {
            on_floor,
            leaping: self.leaping,
        }
    }

    /// It was hit or put somewhere: it isn't forgotten.
    pub fn touched(&mut self) {
        self.astray_t = 0.0;
    }

    /// `Some` once it has to be put back at its home.
    pub fn tick(&mut self, b: &EnemyBrain, z: &Bounds, s: &Sense) -> Option<Lost> {
        if !b.alive() {
            (self.out_t, self.astray_t) = (0.0, 0.0);
            return None;
        }
        if z.outside(s.pos, b.size()) {
            self.out_t += s.dt;
            let big = b.def.is_boss() || b.def.archetype == Archetype::Champion;
            if !big || self.out_t >= BOSS_OUT {
                self.out_t = 0.0;
                return Some(Lost::Outside);
            }
            return None;
        }
        self.out_t = 0.0;
        // (Mini-bosses and rare foes find home by their own rules, a boss's arena is its home.)
        let calm = b.is_ordinary()
            && !b.aggro
            && !b.roused()
            && !b.hanging()
            && matches!(b.mode, Mode::Idle | Mode::Chase | Mode::Prowl);
        if !calm {
            (self.astray_t, self.look_t) = (0.0, 0.0);
            return None;
        }
        self.look_t += s.dt;
        if self.look_t < LOOK_EVERY {
            return None;
        }
        let past = std::mem::take(&mut self.look_t);
        if !astray(b, z, s) {
            self.astray_t = 0.0;
            return None;
        }
        self.astray_t += past;
        let seen = s
            .targets
            .iter()
            .any(|t| (*t - s.pos).length() < UNSEEN || (*t - b.home).length() < UNSEEN);
        let long = self.astray_t >= if seen { ASTRAY_SEEN } else { ASTRAY };
        (long && z.way_back(b, s.targets).is_some()).then(|| {
            self.astray_t = 0.0;
            Lost::Astray
        })
    }
}

/// It won't get home from there by itself.
fn astray(b: &EnemyBrain, z: &Bounds, s: &Sense) -> bool {
    // (Some are set up in the air and stand on the floor below that.)
    let home = if b.def.flies() || b.def.archetype == Archetype::Dropper {
        b.home
    } else {
        let floor = z.ground.floor_below(b.home, f32::INFINITY);
        V2::new(b.home.x, floor.unwrap_or(b.home.y))
    };
    let off = home - s.pos;
    if off.length() < NEAR && off.y.abs() < 4.0 {
        return false;
    }
    let walks = |x| z.ground.walks(s.pos, x, b.size());
    if b.def.flies() {
        return off.length() > FAR_OFF;
    }
    match b.def.archetype {
        // They don't walk.
        Archetype::Turret | Archetype::Ambusher => s.on_floor,
        // Climbs up to its ceiling from the floor below it.
        Archetype::Dropper => s.on_floor && !walks(b.home.x),
        _ => s.on_floor && (off.y.abs() > 4.0 || !walks(b.home.x)),
    }
}

impl EnemyBrain {
    /// Put back at its home: calm, with the health it had. (What a boss or a mini-boss was in the
    /// middle of goes on: its phases hang on it.)
    pub fn brought_home(&mut self) {
        self.stun_t = 0.0;
        self.events.clear();
        if self.def.archetype == Archetype::Rare {
            self.mode = Mode::Idle;
        }
        if self.is_ordinary() {
            let (n, haste) = (self.lives, self.haste);
            self.reset_state();
            (self.lives, self.haste) = (n, haste);
            self.aggro = false;
        }
        self.cd = self.cd.max(1.0);
    }
}

#[cfg(test)]
#[path = "tests_keep.rs"]
mod tests;
