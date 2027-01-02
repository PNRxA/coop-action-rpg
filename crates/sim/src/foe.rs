//! How a foe's body goes where its brain wants it: the speed asked for, gravity, blows, rims and the
//! zone's edges, then the slide. Who slides the box is left open ([`Slide`]): the engine for the
//! foes on the screen, [`super::body`] where there is none. Both sides run the same steps.

use super::body::Body;
use super::enemy_ai::keep::{self, Bounds, Keep};
use super::enemy_ai::{Archetype, Drive, EnemyBrain, HitResult, shroud};
use super::math::{V2, between};
use super::terrain::Terrain;

pub const GRAVITY: f32 = 900.0;
/// Nobody falls faster.
pub const FALL: f32 = 400.0;

/// What the box touched in its last slide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Contacts {
    /// -1 a wall on the left, 1 on the right, 0 none.
    pub wall: i8,
    pub floor: bool,
    pub ceiling: bool,
}

/// A box with its feet at the bottom in the middle that something moves through the zone.
pub trait Slide {
    fn feet(&self) -> V2;
    /// Puts it there as it is.
    fn place(&mut self, feet: V2);
    fn vel(&self) -> V2;
    fn set_vel(&mut self, vel: V2);
    /// One physics step with its velocity.
    fn slide(&mut self) -> Contacts;
    /// Something is in the way from `from` (feet) along `way`.
    fn blocked(&self, from: V2, way: V2) -> bool;
}

/// Our own body in a terrain, a step of `dt` at a time.
pub struct InTerrain<'a> {
    pub body: &'a mut Body,
    pub terrain: &'a Terrain,
    pub dt: f32,
}

impl Slide for InTerrain<'_> {
    fn feet(&self) -> V2 {
        self.body.feet
    }

    fn place(&mut self, feet: V2) {
        self.body.feet = feet;
    }

    fn vel(&self) -> V2 {
        self.body.vel
    }

    fn set_vel(&mut self, vel: V2) {
        self.body.vel = vel;
    }

    fn slide(&mut self) -> Contacts {
        self.body.slide(self.terrain, self.dt);
        Contacts {
            wall: self.body.wall,
            floor: self.body.on_floor,
            ceiling: self.body.on_ceiling,
        }
    }

    fn blocked(&self, from: V2, way: V2) -> bool {
        self.body.test_move(self.terrain, from, way)
    }
}

/// How a living foe is to move this tick.
#[derive(Debug, Clone, Copy)]
pub struct Order<'a> {
    pub drive: Drive,
    /// Where its brain saw itself, and its speed until now.
    pub pos: V2,
    pub vel: V2,
    /// Its brain's time and the slide's (a chilled foe thinks slower than it slides).
    pub dt: f32,
    pub step: f32,
    pub on_floor: bool,
    pub bounds: Option<&'a Bounds<'a>>,
    /// Feet and flanks stay between these, as between walls.
    pub limits: Option<(f32, f32)>,
}

/// Moves it. `knockback`: a blow that throws it now; it is used up.
pub fn go(
    s: &mut impl Slide,
    b: &EnemyBrain,
    o: &Order,
    keep: &mut Keep,
    knockback: &mut V2,
) -> Contacts {
    let (drive, size) = (&o.drive, b.size());
    let mut vel = V2::new(drive.vx, drive.vy.unwrap_or(o.vel.y));
    let struck = *knockback != V2::ZERO;
    let legs = keep.legs(drive.vy, o.on_floor, struck);
    if struck {
        vel = std::mem::take(knockback);
    }
    if drive.gravity {
        vel.y = (vel.y + GRAVITY * o.dt).min(FALL);
        if let Some(z) = o.bounds
            && let Some(vx) = keep::brink(z, o.pos, vel, size, legs, o.step)
        {
            vel.x = vx;
        }
    }
    s.set_vel(vel);
    let mut on = s.slide();
    if let Some((lo, hi)) = o.limits {
        let half = size.x / 2.0;
        let mut p = s.feet();
        if p.x - half < lo || p.x + half > hi {
            on.wall = if p.x - half < lo { -1 } else { 1 };
            p.x = between(p.x, lo + half, (hi - half).max(lo + half));
            s.place(p);
            s.set_vel(V2::new(0.0, s.vel().y));
        }
    }
    // What flies doesn't leave through an exit in the floor or the ceiling either. (Bosses and
    // mini-bosses have moves of their own up there.)
    let big = b.def.is_boss() || b.def.archetype == Archetype::Champion;
    if let Some(z) = o.bounds.filter(|_| !drive.gravity && !big) {
        let mut p = s.feet();
        let y = between(p.y, size.y, z.height);
        if y != p.y {
            on.ceiling |= y > p.y;
            p.y = y;
            s.place(p);
            s.set_vel(V2::new(s.vel().x, 0.0));
        }
    }
    on
}

/// Killed in the air: the body drops. True once it lies on a floor.
pub fn drop_body(s: &mut impl Slide, vy: f32, dt: f32) -> bool {
    s.set_vel(V2::new(0.0, (vy + GRAVITY * dt).clamp(0.0, FALL)));
    s.slide().floor
}

/// No floor just in front of the feet (a ledge or a pit), probed with a short test move.
pub fn ledge_ahead(s: &impl Slide, b: &EnemyBrain) -> bool {
    let toe = f32::from(b.facing) * (b.size().x / 2.0 + 3.0);
    !s.blocked(s.feet() + V2::new(toe, -2.0), V2::new(0.0, 10.0))
}

/// How much of a blow's push moves it. `steady`: it is on its way to whoever shoots from afar.
pub fn sway(b: &EnemyBrain, steady: bool) -> f32 {
    let def = b.def;
    if def.is_boss()
        || b.hanging()
        || matches!(
            def.archetype,
            Archetype::Champion | Archetype::Ambusher | Archetype::Part
        )
        || shroud::hidden(b)
    {
        0.0
    } else if def.poise || steady {
        0.25
    } else {
        1.0
    }
}

/// A blow on a foe as the zone settles it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blow {
    pub damage: i32,
    pub knock: V2,
    /// Where they stand who shot, and what the shot counts towards a stagger (percent).
    pub shooter: Option<(V2, u8)>,
}

/// What came of a [`Blow`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Struck {
    pub result: HitResult,
    /// What it was worth (less behind a guard).
    pub damage: i32,
    /// How it is pushed.
    pub push: Option<V2>,
}

/// `blow` meets the foe `b` whose feet are there. The zone does it for good; whoever struck does it with a
/// copy, to know what to expect.
pub fn struck(b: &mut EnemyBrain, feet: V2, blow: &Blow) -> Struck {
    let (damage, knock) = (blow.damage, blow.knock);
    // On its way to a far shooter: arrows don't push it back.
    let steady = b.roused() && blow.shooter.is_some_and(|(p, _)| b.far_from(feet, p));
    let (result, damage) = match blow.shooter {
        Some((from, pct)) => {
            b.blow_pct = pct;
            let worth = b.worth(b.shot_damage(damage, feet, from), knock);
            (b.take_shot(damage, knock, feet, from), worth)
        }
        None => {
            // (What a splicer's line or a mini-boss's shell takes off it, as it stands now.)
            let worth = b.worth(damage, knock);
            (b.take_hit_from(damage, knock), worth)
        }
    };
    let moved = matches!(
        result,
        HitResult::Damaged | HitResult::Killed | HitResult::Shielded
    );
    let push = moved.then(|| knock * sway(b, steady));
    Struck {
        result,
        damage,
        push,
    }
}
