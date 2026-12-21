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

/// Lunge attack timings (from `Tuning::combat`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyAttackParams {
    pub windup: f32,
    pub lunge_time: f32,
    pub lunge_speed: f32,
    pub cooldown: f32,
    /// Horizontal distance to a target that triggers an attack.
    pub range: f32,
}

impl Default for EnemyAttackParams {
    fn default() -> Self {
        Self {
            windup: 0.38,
            lunge_time: 0.2,
            lunge_speed: 170.0,
            cooldown: 1.6,
            range: 44.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum AttackPhase {
    Idle,
    Windup(f32),
    Lunge(f32),
}

#[derive(Debug, Clone)]
pub struct EnemyBrain {
    pub kind: &'static EnemyKind,
    pub hp: i32,
    /// Current max HP (the kind's base, scaled for the number of players).
    pub max_hp: i32,
    pub facing: i8,
    pub home: V2,
    pub attack_params: EnemyAttackParams,
    /// Set when an attack windup starts; the owner consumes it (to broadcast `EnemyAttack`).
    pub attack_started: bool,
    /// Whether a target is currently in aggro range.
    pub aggro: bool,
    stun_t: f32,
    respawn_t: f32,
    flash_t: f32,
    attack: AttackPhase,
    attack_cd: f32,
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
            max_hp: kind.max_hp,
            facing: -1,
            home,
            attack_params: EnemyAttackParams::default(),
            attack_started: false,
            aggro: false,
            stun_t: 0.0,
            respawn_t: 0.0,
            flash_t: 0.0,
            attack: AttackPhase::Idle,
            attack_cd: 0.0,
        }
    }

    /// Changes max HP (player-count scaling), keeping the HP fraction.
    pub fn rescale(&mut self, new_max: i32) {
        self.hp = super::coop::rescale_hp(self.hp, self.max_hp, new_max);
        self.max_hp = new_max.max(1);
    }

    /// Puppet: the authority reported this enemy dead. Starts the local respawn countdown so a
    /// client that later takes over authority respawns it on schedule (not instantly).
    pub fn mark_dead(&mut self) {
        if self.alive() {
            self.respawn_t = self.kind.respawn_time;
        }
        self.hp = 0;
        self.attack = AttackPhase::Idle;
    }

    /// Puppet: cosmetic timers plus the respawn countdown (never respawns by itself).
    pub fn tick_puppet(&mut self, dt: f32) {
        self.tick_cosmetic(dt);
        if !self.alive() {
            self.respawn_t = (self.respawn_t - dt).max(0.0);
        }
    }

    /// True during the windup + lunge of an attack.
    pub fn attacking(&self) -> bool {
        self.attack != AttackPhase::Idle
    }

    /// True during the telegraph before a lunge.
    pub fn winding_up(&self) -> bool {
        matches!(self.attack, AttackPhase::Windup(_))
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
        // Getting hit interrupts an attack (rewarding aggression).
        self.attack = AttackPhase::Idle;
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
                self.hp = self.max_hp;
                self.stun_t = 0.0;
                self.attack = AttackPhase::Idle;
                return (0.0, true);
            }
            return (0.0, false);
        }
        self.attack_cd = (self.attack_cd - dt).max(0.0);
        if self.stun_t > 0.0 {
            self.stun_t -= dt;
            return (approach(vel_x, 0.0, 600.0 * dt), false);
        }
        let ap = self.attack_params;
        match &mut self.attack {
            AttackPhase::Windup(t) => {
                *t -= dt;
                if *t <= 0.0 {
                    self.attack = AttackPhase::Lunge(ap.lunge_time);
                }
                return (approach(vel_x, 0.0, 900.0 * dt), false);
            }
            AttackPhase::Lunge(t) => {
                *t -= dt;
                if *t <= 0.0 || (wall != 0 && wall == self.facing) {
                    self.attack = AttackPhase::Idle;
                    self.attack_cd = ap.cooldown;
                }
                return (f32::from(self.facing) * ap.lunge_speed, false);
            }
            AttackPhase::Idle => {}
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
        self.aggro = target.is_some();
        if let Some(dx) = target
            && dx.abs() <= ap.range
            && self.attack_cd <= 0.0
        {
            self.facing = if dx >= 0.0 { 1 } else { -1 };
            self.attack = AttackPhase::Windup(ap.windup);
            self.attack_started = true;
            return (0.0, false);
        }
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
        } else if self.attacking() {
            AnimState::AttackSide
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
    fn telegraphs_then_lunges_then_cools_down() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        let target = [V2::new(30.0, 0.0)];
        let dt = 1.0 / 60.0;
        let (vx, _) = b.tick(dt, V2::ZERO, 0.0, 0, &target);
        assert!(b.attack_started && b.winding_up());
        assert_eq!(vx, 0.0);
        assert_eq!(b.anim(0.0), AnimState::AttackSide);
        b.attack_started = false;
        let mut lunged = false;
        for _ in 0..60 {
            let (vx, _) = b.tick(dt, V2::ZERO, 0.0, 0, &target);
            lunged |= vx > 100.0;
        }
        assert!(lunged, "lunges toward the target after the windup");
        assert!(!b.attacking());
        assert!(
            !b.attack_started,
            "cooldown prevents an immediate second attack"
        );
    }

    #[test]
    fn hit_interrupts_attack_and_rescale_keeps_fraction() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        b.tick(0.016, V2::ZERO, 0.0, 0, &[V2::new(30.0, 0.0)]);
        assert!(b.attacking());
        b.take_hit(1);
        assert!(!b.attacking());
        b.hp = 12;
        b.rescale(48);
        assert_eq!((b.hp, b.max_hp), (24, 48));
        b.take_hit(1000);
        let mut respawned = false;
        for _ in 0..(60 * 11) {
            respawned |= b.tick(1.0 / 60.0, V2::ZERO, 0.0, 0, &[]).1;
        }
        assert!(respawned);
        assert_eq!(b.hp, 48, "respawns at scaled max");
    }

    #[test]
    fn puppet_respawn_countdown_survives_takeover() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        b.mark_dead();
        for _ in 0..(60 * 6) {
            b.tick_puppet(1.0 / 60.0);
        }
        // Taking over 6 s after the death: respawns ~4 s later, not instantly.
        assert!(!b.tick(1.0 / 60.0, V2::ZERO, 0.0, 0, &[]).1);
        let mut t = 0.0;
        while !b.tick(1.0 / 60.0, V2::ZERO, 0.0, 0, &[]).1 {
            t += 1.0 / 60.0;
            assert!(t < 10.0);
        }
        assert!((t - (CRAWLER.respawn_time - 6.0)).abs() < 0.1, "{t}");
    }

    #[test]
    fn turns_at_walls() {
        let mut b = EnemyBrain::new(&CRAWLER, V2::ZERO);
        b.facing = 1;
        let (vx, _) = b.tick(0.016, V2::ZERO, 0.0, 1, &[]);
        assert!(vx < 0.0);
    }
}
