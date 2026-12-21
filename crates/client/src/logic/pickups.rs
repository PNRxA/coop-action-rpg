//! Physics for loot lying in the world: pops out of a kill/chest, bounces on the level, then
//! gets pulled toward the player (magnet) and collected on touch. Engine-free.

use super::loot::Rng;
use super::math::{Rect, V2};

pub const GRAVITY: f32 = 640.0;
pub const MAX_FALL: f32 = 360.0;
pub const BOUNCE: f32 = 0.35;
pub const FRICTION: f32 = 6.0;
pub const MAGNET_RADIUS: f32 = 56.0;
pub const MAGNET_ACCEL: f32 = 900.0;
pub const COLLECT_RADIUS: f32 = 12.0;
/// Seconds before freshly popped loot can be magnetised.
pub const POP_DELAY: f32 = 0.45;
/// Seconds before loot the player dropped can be picked up again.
pub const DROPPED_DELAY: f32 = 2.0;
/// Pickup half-size for collision.
const R: f32 = 3.0;

#[derive(Debug, Clone, PartialEq)]
pub struct PickupBody {
    pub pos: V2,
    pub vel: V2,
    pub age: f32,
    /// Seconds until magnet/collection is allowed.
    pub delay: f32,
    pub grounded: bool,
    pub magnetised: bool,
    /// Magnet reach (relics extend it).
    pub magnet: f32,
}

impl PickupBody {
    pub fn new(pos: V2, vel: V2, delay: f32) -> Self {
        Self {
            pos,
            vel,
            age: 0.0,
            delay,
            grounded: false,
            magnetised: false,
            magnet: MAGNET_RADIUS,
        }
    }

    /// Fountain-style launch velocity for drop `i` of `n`.
    pub fn pop_velocity(rng: &mut Rng, i: usize, n: usize) -> V2 {
        let spread = if n <= 1 {
            0.0
        } else {
            (i as f32 / (n - 1) as f32) * 2.0 - 1.0
        };
        V2::new(
            spread * 70.0 + rng.range_f(-15.0, 15.0),
            -rng.range_f(150.0, 220.0),
        )
    }

    /// Advances one tick. `target` is the collecting player's body centre (None if dead/absent).
    /// Returns true when collected.
    pub fn step(
        &mut self,
        dt: f32,
        solids: &[Rect],
        platforms: &[Rect],
        target: Option<V2>,
    ) -> bool {
        self.age += dt;
        self.delay = (self.delay - dt).max(0.0);
        if let Some(t) = target.filter(|_| self.delay <= 0.0) {
            let to = V2::new(t.x - self.pos.x, t.y - self.pos.y);
            let d = to.length();
            if d <= COLLECT_RADIUS {
                return true;
            }
            if d <= self.magnet || self.magnetised {
                // Once caught, keep homing (ignores terrain) until collected.
                self.magnetised = true;
                let speed = (self.vel.length() + MAGNET_ACCEL * dt).min(420.0);
                self.vel = V2::new(to.x / d * speed, to.y / d * speed);
                let step = speed * dt;
                if step >= d {
                    self.pos = t;
                    return true;
                }
                self.pos = V2::new(self.pos.x + self.vel.x * dt, self.pos.y + self.vel.y * dt);
                return false;
            }
        }
        self.magnetised = false;

        // Ballistic with simple tile collision.
        self.vel.y = (self.vel.y + GRAVITY * dt).min(MAX_FALL);
        if self.grounded {
            self.vel.x *= (1.0 - FRICTION * dt).max(0.0);
        }
        let nx = self.pos.x + self.vel.x * dt;
        if solids
            .iter()
            .any(|r| r.intersects(&Rect::new(nx - R, self.pos.y - 2.0 * R, 2.0 * R, 2.0 * R)))
        {
            self.vel.x = -self.vel.x * 0.5;
        } else {
            self.pos.x = nx;
        }
        let prev_y = self.pos.y;
        let ny = self.pos.y + self.vel.y * dt;
        self.grounded = false;
        if self.vel.y >= 0.0 {
            // Land on the top of any solid or one-way platform we crossed this tick.
            let landing = solids
                .iter()
                .chain(platforms)
                .filter(|r| {
                    self.pos.x >= r.pos.x
                        && self.pos.x <= r.pos.x + r.size.x
                        && prev_y <= r.pos.y + 0.01
                        && ny >= r.pos.y
                })
                .map(|r| r.pos.y)
                .min_by(f32::total_cmp);
            if let Some(top) = landing {
                self.pos.y = top;
                if self.vel.y > 60.0 {
                    self.vel.y = -self.vel.y * BOUNCE;
                } else {
                    self.vel.y = 0.0;
                    self.grounded = true;
                }
                return false;
            }
        } else if let Some(bottom) = solids
            .iter()
            .filter(|r| {
                self.pos.x >= r.pos.x
                    && self.pos.x <= r.pos.x + r.size.x
                    && prev_y - 2.0 * R >= r.pos.y + r.size.y - 0.01
                    && ny - 2.0 * R < r.pos.y + r.size.y
            })
            .map(|r| r.pos.y + r.size.y)
            .max_by(f32::total_cmp)
        {
            // Bonk on a ceiling.
            self.pos.y = bottom + 2.0 * R;
            self.vel.y = 0.0;
            return false;
        }
        self.pos.y = ny;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn floor() -> Vec<Rect> {
        vec![Rect::new(-500.0, 100.0, 1000.0, 16.0)]
    }

    #[test]
    fn falls_bounces_and_settles() {
        let mut p = PickupBody::new(V2::new(0.0, 0.0), V2::new(30.0, -150.0), POP_DELAY);
        let solids = floor();
        let mut bounced = false;
        for _ in 0..300 {
            assert!(!p.step(DT, &solids, &[], None));
            if p.pos.y >= 100.0 && p.vel.y < 0.0 {
                bounced = true;
            }
        }
        assert!(bounced);
        assert!(p.grounded);
        assert!((p.pos.y - 100.0).abs() < 0.01);
        assert!(p.vel.x.abs() < 1.0, "friction stops it");
    }

    #[test]
    fn lands_on_one_way_platforms() {
        let mut p = PickupBody::new(V2::new(0.0, 0.0), V2::ZERO, 0.0);
        let plat = vec![Rect::new(-20.0, 50.0, 40.0, 16.0)];
        for _ in 0..120 {
            p.step(DT, &floor(), &plat, None);
        }
        assert!((p.pos.y - 50.0).abs() < 0.01);
    }

    #[test]
    fn magnet_collects_after_delay() {
        let mut p = PickupBody::new(V2::new(0.0, 100.0), V2::ZERO, POP_DELAY);
        let target = Some(V2::new(40.0, 87.0));
        // Not during the pop delay.
        for _ in 0..10 {
            assert!(!p.step(DT, &floor(), &[], target));
        }
        let mut collected = false;
        for _ in 0..120 {
            if p.step(DT, &floor(), &[], target) {
                collected = true;
                break;
            }
        }
        assert!(collected);
        // Out of range: never collected.
        let mut far = PickupBody::new(V2::new(0.0, 100.0), V2::ZERO, 0.0);
        for _ in 0..120 {
            assert!(!far.step(DT, &floor(), &[], Some(V2::new(400.0, 87.0))));
        }
    }

    #[test]
    fn walls_stop_horizontal_motion() {
        let solids = vec![
            Rect::new(-500.0, 100.0, 1000.0, 16.0),
            Rect::new(20.0, 0.0, 16.0, 100.0),
        ];
        let mut p = PickupBody::new(V2::new(0.0, 99.0), V2::new(200.0, 0.0), 0.0);
        for _ in 0..60 {
            p.step(DT, &solids, &[], None);
        }
        assert!(p.pos.x < 20.0);
    }

    #[test]
    fn pop_velocities_fan_out() {
        let mut rng = Rng::new(3);
        let a = PickupBody::pop_velocity(&mut rng, 0, 3);
        let b = PickupBody::pop_velocity(&mut rng, 2, 3);
        assert!(a.x < 0.0 && b.x > 0.0);
        assert!(a.y < 0.0 && b.y < 0.0);
    }
}
