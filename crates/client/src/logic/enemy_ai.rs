//! Simple ground enemy ("crawler") brain. Only the world's authority client runs this; everyone
//! else displays the replicated state.

use coop_protocol::AnimState;

use super::math::{V2, approach};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyKind {
    pub id: u16,
    pub name: &'static str,
    pub max_hp: i32,
    pub contact_damage: i32,
    pub speed: f32,
    pub chase_speed: f32,
    pub aggro_range: f32,
    pub xp: u32,
    pub level: u16,
    pub size: V2,
    pub respawn_time: f32,
}

pub const CRAWLER: EnemyKind = EnemyKind {
    id: 1,
    name: "Crawler",
    max_hp: 24,
    contact_damage: 4,
    speed: 30.0,
    chase_speed: 55.0,
    aggro_range: 110.0,
    xp: 12,
    level: 1,
    size: V2::new(20.0, 14.0),
    respawn_time: 10.0,
};

pub const ENEMY_KINDS: &[EnemyKind] = &[CRAWLER];

pub fn enemy_kind(id: u16) -> &'static EnemyKind {
    ENEMY_KINDS.iter().find(|k| k.id == id).unwrap_or(&CRAWLER)
}

#[derive(Debug, Clone)]
pub struct EnemyBrain {
    pub kind: &'static EnemyKind,
    pub hp: i32,
    pub facing: i8,
    pub home: V2,
    stun_t: f32,
    respawn_t: f32,
    flash_t: f32,
}

/// Outcome of applying damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitResult {
    Ignored,
    Damaged,
    Killed,
}

impl EnemyBrain {
    pub fn new(kind: &'static EnemyKind, home: V2) -> Self {
        Self {
            kind,
            hp: kind.max_hp,
            facing: -1,
            home,
            stun_t: 0.0,
            respawn_t: 0.0,
            flash_t: 0.0,
        }
    }

    pub fn alive(&self) -> bool {
        self.hp > 0
    }

    pub fn flashing(&self) -> bool {
        self.flash_t > 0.0
    }

    /// Local cosmetic hit flash (also used on non-authority clients for instant feedback).
    pub fn flash(&mut self) {
        self.flash_t = 0.12;
    }

    pub fn take_hit(&mut self, damage: i32) -> HitResult {
        if !self.alive() {
            return HitResult::Ignored;
        }
        self.hp -= damage.max(1);
        self.stun_t = 0.25;
        self.flash();
        if self.hp <= 0 {
            self.hp = 0;
            self.respawn_t = self.kind.respawn_time;
            HitResult::Killed
        } else {
            HitResult::Damaged
        }
    }

    /// Advances cosmetic timers only (puppet mode).
    pub fn tick_cosmetic(&mut self, dt: f32) {
        self.flash_t = (self.flash_t - dt).max(0.0);
    }

    /// Advances the brain. Returns desired horizontal velocity; `true` in the second slot means
    /// the enemy respawned this tick (caller should teleport to `home`).
    pub fn tick(&mut self, dt: f32, pos: V2, vel_x: f32, wall: i8, targets: &[V2]) -> (f32, bool) {
        self.tick_cosmetic(dt);
        if !self.alive() {
            self.respawn_t -= dt;
            if self.respawn_t <= 0.0 {
                self.hp = self.kind.max_hp;
                self.stun_t = 0.0;
                return (0.0, true);
            }
            return (0.0, false);
        }
        if self.stun_t > 0.0 {
            self.stun_t -= dt;
            return (approach(vel_x, 0.0, 600.0 * dt), false);
        }
        if wall != 0 && wall == self.facing {
            self.facing = -self.facing;
        }
        let target = targets
            .iter()
            .filter(|t| (t.y - pos.y).abs() < 40.0)
            .map(|t| t.x - pos.x)
            .filter(|dx| dx.abs() < self.kind.aggro_range)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
        let speed = match target {
            Some(dx) if dx.abs() > 4.0 => {
                self.facing = if dx > 0.0 { 1 } else { -1 };
                self.kind.chase_speed
            }
            Some(_) => 0.0,
            None => {
                // Patrol around home.
                if (pos.x - self.home.x).abs() > 64.0 {
                    self.facing = if pos.x > self.home.x { -1 } else { 1 };
                }
                self.kind.speed
            }
        };
        (f32::from(self.facing) * speed, false)
    }

    pub fn anim(&self, vel_x: f32) -> AnimState {
        if !self.alive() {
            AnimState::Dead
        } else if self.stun_t > 0.0 {
            AnimState::Hurt
        } else if vel_x.abs() > 1.0 {
            AnimState::Run
        } else {
            AnimState::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dies_and_respawns() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        assert_eq!(b.take_hit(5), HitResult::Damaged);
        assert_eq!(b.take_hit(1000), HitResult::Killed);
        assert_eq!(b.take_hit(1), HitResult::Ignored);
        let mut respawned = false;
        for _ in 0..(60 * 11) {
            respawned |= b.tick(1.0 / 60.0, V2::ZERO, 0.0, 0, &[]).1;
        }
        assert!(respawned && b.alive());
    }

    #[test]
    fn chases_nearby_target() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        let (vx, _) = b.tick(0.016, V2::ZERO, 0.0, 0, &[V2::new(-50.0, 0.0)]);
        assert!(vx < -CRAWLER.speed);
        assert_eq!(b.facing, -1);
    }

    #[test]
    fn turns_at_walls() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        b.facing = 1;
        let (vx, _) = b.tick(0.016, V2::ZERO, 0.0, 1, &[]);
        assert!(vx < 0.0);
    }
}
