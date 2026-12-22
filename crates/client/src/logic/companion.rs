//! Cosmetic companions: following behaviour (engine-free). A companion trails a little behind
//! its owner, hovering (fliers) or walking at the owner's feet height, catches up quickly when
//! left behind and teleports when far away (zone travel, respawn). No combat, no collision.

use super::math::V2;

/// Companions that fly (hover beside the head) rather than walk.
pub fn flies(id: &str) -> bool {
    matches!(
        id,
        "glow_moth" | "spark" | "lantern_jelly" | "ink_bat" | "breath_wisp" | "fathom_ray"
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    pub pos: V2,
    pub vel: V2,
    /// Facing (-1 / 1), towards the owner when moving.
    pub facing: i8,
    pub t: f32,
    started: bool,
}

impl Default for Follow {
    fn default() -> Self {
        Self {
            pos: V2::new(0.0, 0.0),
            vel: V2::new(0.0, 0.0),
            facing: 1,
            t: 0.0,
            started: false,
        }
    }
}

/// Distance beyond which a companion jumps straight to its owner.
pub const TELEPORT: f32 = 220.0;

impl Follow {
    /// Where the companion wants to be: behind the owner (`facing`) at its height.
    pub fn target(owner_feet: V2, owner_facing: i8, flying: bool) -> V2 {
        let side = if owner_facing < 0 { 1.0 } else { -1.0 };
        if flying {
            owner_feet + V2::new(16.0 * side, -30.0)
        } else {
            owner_feet + V2::new(14.0 * side, 0.0)
        }
    }

    /// Advances by `dt`; returns whether it is moving (picks the animation row).
    pub fn step(&mut self, owner_feet: V2, owner_facing: i8, flying: bool, dt: f32) -> bool {
        self.t += dt;
        let mut target = Self::target(owner_feet, owner_facing, flying);
        if flying {
            target.y += (self.t * 3.0).sin() * 2.0;
        }
        if !self.started || (target - self.pos).length() > TELEPORT {
            self.pos = target;
            self.vel = V2::new(0.0, 0.0);
            self.started = true;
            return false;
        }
        let to = target - self.pos;
        // Critically damped-ish spring, capped speed.
        let k = if flying { 9.0 } else { 12.0 };
        let mut acc = to * k - self.vel * 6.0;
        if !flying {
            acc.y = 0.0;
            // walkers snap to the owner's floor height
            self.pos.y += (target.y - self.pos.y) * (dt * 10.0).min(1.0);
        }
        self.vel += acc * dt;
        let max = 260.0;
        let sp = self.vel.length();
        if sp > max {
            self.vel = self.vel * (max / sp);
        }
        self.pos += self.vel * dt;
        if self.vel.x.abs() > 6.0 {
            self.facing = if self.vel.x > 0.0 { 1 } else { -1 };
        } else {
            self.facing = owner_facing.signum().max(-1);
            if self.facing == 0 {
                self.facing = 1;
            }
        }
        self.vel.length() > 12.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_and_settles_behind() {
        let mut f = Follow::default();
        let owner = V2::new(100.0, 200.0);
        f.step(owner, 1, false, 0.016);
        assert_eq!(f.pos, Follow::target(owner, 1, false), "starts in place");
        // owner walks right; the companion follows and settles behind (to the left)
        let mut moving = false;
        for i in 0..120 {
            let o = V2::new(100.0 + i as f32 * 2.0, 200.0);
            moving |= f.step(o, 1, false, 1.0 / 60.0);
        }
        assert!(moving);
        let owner = V2::new(338.0, 200.0);
        for _ in 0..300 {
            f.step(owner, 1, false, 1.0 / 60.0);
        }
        let want = Follow::target(owner, 1, false);
        assert!((f.pos - want).length() < 2.0, "{:?} vs {want:?}", f.pos);
        assert!(f.pos.x < owner.x, "behind a right-facing owner");
    }

    #[test]
    fn teleports_when_far_and_flyers_hover() {
        let mut f = Follow::default();
        f.step(V2::new(0.0, 0.0), 1, true, 0.016);
        f.step(V2::new(1000.0, 0.0), 1, true, 0.016);
        assert!((f.pos.x - 1000.0).abs() < 40.0, "jumped to the owner");
        assert!(f.pos.y < -20.0, "hovers above the feet");
        assert!(flies("glow_moth") && !flies("potlid_crab"));
    }
}
