//! Platformer movement + melee state machine, engine-independent.
//!
//! The Godot node feeds in input and collision flags each physics tick, calls [`Controller::step`]
//! to get the new velocity, then runs `move_and_slide`. All "feel" lives here so it can be tuned
//! and unit-tested without the engine.

use coop_protocol::AnimState;

use super::math::{Rect, V2, approach};

/// Tunables, in pixels and seconds (base viewport is 640x360, tiles are 16px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveParams {
    pub run_speed: f32,
    pub ground_accel: f32,
    pub air_accel: f32,
    pub gravity: f32,
    /// Gravity multiplier while falling (snappier arcs).
    pub fall_gravity_mul: f32,
    pub max_fall: f32,
    pub jump_velocity: f32,
    /// Vertical velocity multiplier applied when jump is released while rising (variable height).
    pub jump_cut: f32,
    pub coyote_time: f32,
    pub jump_buffer: f32,
    pub dash_speed: f32,
    pub dash_time: f32,
    pub dash_cooldown: f32,
    pub wall_slide_speed: f32,
    pub attack_time: f32,
    /// Portion of `attack_time` during which the hitbox is live.
    pub attack_active: f32,
    pub attack_cooldown: f32,
    /// An attack pressed up to this long before the swing cooldown ends still fires (buffering).
    pub attack_buffer: f32,
    /// Dashing makes the player invulnerable (i-frames).
    pub dash_iframes: bool,
    /// Horizontal push-back when a side slash connects.
    pub recoil_speed: f32,
    pub recoil_time: f32,
    /// Upward velocity from a down-slash that connects (pogo).
    pub pogo_velocity: f32,
    pub hurt_time: f32,
    pub invuln_time: f32,
    pub hurt_knockback: V2,
    /// Melee hitbox reach multiplier (weapon class).
    pub attack_reach: f32,
    /// Holding attack this long after a swing charges a heavy swing, released on letting go.
    pub charge_time: f32,
    /// Heavy swing: reach multiplier and how much longer its hitbox stays live.
    pub heavy_reach: f32,
    pub heavy_active_mul: f32,
}

impl Default for MoveParams {
    fn default() -> Self {
        Self {
            run_speed: 120.0,
            ground_accel: 1400.0,
            air_accel: 1000.0,
            gravity: 900.0,
            fall_gravity_mul: 1.45,
            max_fall: 380.0,
            jump_velocity: 310.0,
            jump_cut: 0.4,
            coyote_time: 0.1,
            jump_buffer: 0.12,
            dash_speed: 280.0,
            dash_time: 0.16,
            dash_cooldown: 0.45,
            wall_slide_speed: 70.0,
            attack_time: 0.26,
            attack_active: 0.12,
            attack_cooldown: 0.34,
            attack_buffer: 0.15,
            dash_iframes: true,
            recoil_speed: 140.0,
            recoil_time: 0.1,
            pogo_velocity: 270.0,
            hurt_time: 0.25,
            invuln_time: 1.0,
            hurt_knockback: V2::new(150.0, 190.0),
            attack_reach: 1.0,
            charge_time: 0.5,
            heavy_reach: 1.35,
            heavy_active_mul: 1.5,
        }
    }
}

/// One tick of player intent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveInput {
    /// -1..=1
    pub x: f32,
    pub up: bool,
    pub down: bool,
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub dash_pressed: bool,
    pub attack_pressed: bool,
    /// Attack held (charging a heavy swing).
    pub attack_held: bool,
}

/// Collision feedback from the previous `move_and_slide`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Contacts {
    pub on_floor: bool,
    /// Wall side relative to the body: -1 wall on the left, 1 on the right, 0 none.
    pub wall: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackDir {
    Side,
    Up,
    Down,
}

/// Things that happened this tick (for VFX/SFX/network events).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StepEvents {
    pub jumped: bool,
    pub dashed: bool,
    pub attack: Option<AttackDir>,
    /// The swing started this tick is a charged heavy swing.
    pub heavy: bool,
    /// A heavy swing just became ready (charge complete).
    pub charged: bool,
}

#[derive(Debug, Clone)]
pub struct Controller {
    pub params: MoveParams,
    /// Speed multiplier from stats (1.0 = base).
    pub speed_mul: f32,
    pub facing: i8,
    coyote_t: f32,
    buffer_t: f32,
    dash_t: f32,
    dash_cd: f32,
    air_dash_ready: bool,
    attack_t: f32,
    attack_cd: f32,
    attack_buffer_t: f32,
    attack_dir: AttackDir,
    /// Current swing is a heavy one.
    heavy: bool,
    /// Seconds attack has been held since the last swing ended.
    charge_t: f32,
    /// Incremented per swing so callers can de-duplicate hits.
    swing: u32,
    recoil_t: f32,
    recoil_vx: f32,
    hurt_t: f32,
    invuln_t: f32,
    jumping: bool,
    wall_sliding: bool,
    pub dead: bool,
}

impl Default for Controller {
    fn default() -> Self {
        Self::new(MoveParams::default())
    }
}

impl Controller {
    pub fn new(params: MoveParams) -> Self {
        Self {
            params,
            speed_mul: 1.0,
            facing: 1,
            coyote_t: 0.0,
            buffer_t: 0.0,
            dash_t: 0.0,
            dash_cd: 0.0,
            air_dash_ready: true,
            attack_t: 0.0,
            attack_cd: 0.0,
            attack_buffer_t: 0.0,
            attack_dir: AttackDir::Side,
            heavy: false,
            charge_t: 0.0,
            swing: 0,
            recoil_t: 0.0,
            recoil_vx: 0.0,
            hurt_t: 0.0,
            invuln_t: 0.0,
            jumping: false,
            wall_sliding: false,
            dead: false,
        }
    }

    pub fn is_dashing(&self) -> bool {
        self.dash_t > 0.0
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invuln_t > 0.0 || self.dead || (self.params.dash_iframes && self.dash_t > 0.0)
    }

    /// Post-hit invulnerability window (the blinking period), not counting dash i-frames.
    pub fn is_recovering(&self) -> bool {
        self.invuln_t > 0.0 && !self.dead
    }

    pub fn is_hurt(&self) -> bool {
        self.hurt_t > 0.0
    }

    pub fn swing_id(&self) -> u32 {
        self.swing
    }

    /// Seconds since the current swing started (`None` when not swinging).
    pub fn swing_age(&self) -> Option<f32> {
        (self.attack_t > 0.0).then_some(self.params.attack_time - self.attack_t)
    }

    /// Advances one physics tick and returns the new velocity.
    pub fn step(
        &mut self,
        dt: f32,
        input: &MoveInput,
        contacts: Contacts,
        mut vel: V2,
    ) -> (V2, StepEvents) {
        let p = self.params;
        let mut ev = StepEvents::default();

        for t in [
            &mut self.coyote_t,
            &mut self.buffer_t,
            &mut self.dash_t,
            &mut self.dash_cd,
            &mut self.attack_t,
            &mut self.attack_cd,
            &mut self.attack_buffer_t,
            &mut self.recoil_t,
            &mut self.hurt_t,
            &mut self.invuln_t,
        ] {
            *t = (*t - dt).max(0.0);
        }

        if self.dead {
            vel.x = approach(vel.x, 0.0, p.ground_accel * dt);
            vel.y = (vel.y + p.gravity * dt).min(p.max_fall);
            return (vel, ev);
        }

        if contacts.on_floor {
            self.coyote_t = p.coyote_time;
            self.air_dash_ready = true;
            if vel.y >= 0.0 {
                self.jumping = false;
            }
        }
        if input.jump_pressed {
            self.buffer_t = p.jump_buffer;
        }
        if input.attack_pressed {
            self.attack_buffer_t = p.attack_buffer.max(dt);
        }

        // Hurt stun: no control, just physics.
        if self.hurt_t > 0.0 {
            vel.y = (vel.y + p.gravity * dt).min(p.max_fall);
            return (vel, ev);
        }

        // Facing follows input, but not mid-swing (so a slash stays where it was aimed).
        if input.x.abs() > 0.2 && self.attack_t <= 0.0 && self.dash_t <= 0.0 {
            self.facing = if input.x > 0.0 { 1 } else { -1 };
        }

        // Dash.
        if input.dash_pressed && self.dash_cd <= 0.0 && (contacts.on_floor || self.air_dash_ready) {
            self.dash_t = p.dash_time;
            self.dash_cd = p.dash_cooldown;
            if !contacts.on_floor {
                self.air_dash_ready = false;
            }
            ev.dashed = true;
        }
        if self.dash_t > 0.0 {
            vel = V2::new(p.dash_speed * f32::from(self.facing), 0.0);
            return (vel, ev);
        }

        // Attack (can be started on ground or air; doesn't stop movement). Keep holding after a
        // swing to charge a heavy one; it goes off when attack is released.
        let dir = if input.up {
            AttackDir::Up
        } else if input.down && !contacts.on_floor {
            AttackDir::Down
        } else {
            AttackDir::Side
        };
        let ready = self.charge_t >= p.charge_time;
        if input.attack_held && self.attack_t <= 0.0 {
            self.charge_t += dt;
            ev.charged = !ready && self.charge_t >= p.charge_time;
        } else if !input.attack_held && ready && self.attack_cd <= 0.0 {
            self.charge_t = 0.0;
            self.start_swing(dir, true);
            ev.attack = Some(dir);
            ev.heavy = true;
        } else if !input.attack_held {
            self.charge_t = 0.0;
        }
        if self.attack_buffer_t > 0.0 && self.attack_cd <= 0.0 && ev.attack.is_none() {
            self.attack_buffer_t = 0.0;
            self.start_swing(dir, false);
            ev.attack = Some(dir);
        }

        // Horizontal.
        let target = input.x.clamp(-1.0, 1.0) * p.run_speed * self.speed_mul;
        let accel = if contacts.on_floor {
            p.ground_accel
        } else {
            p.air_accel
        };
        vel.x = approach(vel.x, target, accel * dt);
        if self.recoil_t > 0.0 {
            vel.x = self.recoil_vx;
        }

        // Jump (buffered + coyote).
        if self.buffer_t > 0.0 && self.coyote_t > 0.0 {
            vel.y = -p.jump_velocity;
            self.buffer_t = 0.0;
            self.coyote_t = 0.0;
            self.jumping = true;
            ev.jumped = true;
        }

        // Variable jump height: releasing jump while rising cuts the arc.
        if self.jumping && !input.jump_held && vel.y < 0.0 {
            vel.y *= p.jump_cut;
            self.jumping = false;
        }

        // Gravity.
        let g = if vel.y > 0.0 {
            p.gravity * p.fall_gravity_mul
        } else {
            p.gravity
        };
        vel.y = (vel.y + g * dt).min(p.max_fall);

        // Wall slide: falling, airborne, pushing into a wall.
        self.wall_sliding = !contacts.on_floor
            && contacts.wall != 0
            && vel.y > 0.0
            && input.x.signum() as i8 == contacts.wall;
        if self.wall_sliding {
            vel.y = vel.y.min(p.wall_slide_speed);
        }

        (vel, ev)
    }

    fn start_swing(&mut self, dir: AttackDir, heavy: bool) {
        let p = self.params;
        self.attack_dir = dir;
        self.attack_t = p.attack_time;
        self.attack_cd = p.attack_cooldown;
        self.swing = self.swing.wrapping_add(1);
        self.heavy = heavy;
        self.charge_t = 0.0;
    }

    /// The current swing is a charged heavy swing.
    pub fn swing_heavy(&self) -> bool {
        self.heavy && self.attack_t > 0.0
    }

    /// A heavy swing is charged and waiting for the release.
    pub fn charged(&self) -> bool {
        self.charge_t >= self.params.charge_time
    }

    /// Hitbox of the current swing while it is active, relative to the feet position.
    pub fn attack_hitbox(&self, feet: V2) -> Option<(Rect, AttackDir)> {
        let p = self.params;
        let active = if self.heavy {
            (p.attack_active * p.heavy_active_mul).min(p.attack_time)
        } else {
            p.attack_active
        };
        if self.attack_t <= p.attack_time - active || self.attack_t <= 0.0 {
            return None;
        }
        let f = f32::from(self.facing);
        let k = p.attack_reach.clamp(0.5, 2.0) * if self.heavy { p.heavy_reach } else { 1.0 };
        let rect = match self.attack_dir {
            AttackDir::Side => Rect::new(
                if f > 0.0 {
                    feet.x + 2.0
                } else {
                    feet.x - 2.0 - 30.0 * k
                },
                feet.y - 30.0,
                30.0 * k,
                24.0,
            ),
            AttackDir::Up => Rect::new(feet.x - 15.0, feet.y - 28.0 - 30.0 * k, 30.0, 30.0 * k),
            AttackDir::Down => Rect::new(feet.x - 13.0, feet.y - 4.0, 26.0, 28.0 * k),
        };
        Some((rect, self.attack_dir))
    }

    /// Call when the current swing connects. Applies recoil (side), pogo bounce (down).
    pub fn on_hit_landed(&mut self, dir: AttackDir, vel: &mut V2) {
        match dir {
            AttackDir::Side => {
                self.recoil_t = self.params.recoil_time;
                self.recoil_vx = -f32::from(self.facing) * self.params.recoil_speed;
            }
            AttackDir::Down => {
                vel.y = -self.params.pogo_velocity;
                self.jumping = false;
                self.air_dash_ready = true;
                self.dash_cd = 0.0;
            }
            AttackDir::Up => {}
        }
    }

    /// Applies damage knockback from a source at `from_x`. Returns false if invulnerable.
    pub fn hurt(&mut self, from_x: f32, my_x: f32, vel: &mut V2) -> bool {
        self.hurt_scaled(from_x, my_x, vel, 1.0)
    }

    /// [`Self::hurt`] with the knockback scaled (heavy hitters push harder).
    pub fn hurt_scaled(&mut self, from_x: f32, my_x: f32, vel: &mut V2, knock: f32) -> bool {
        if self.is_invulnerable() {
            return false;
        }
        let away = if my_x >= from_x { 1.0 } else { -1.0 };
        let k = knock.clamp(0.3, 3.0);
        *vel = V2::new(
            away * self.params.hurt_knockback.x * k,
            -self.params.hurt_knockback.y * k.sqrt(),
        );
        self.hurt_t = self.params.hurt_time;
        self.invuln_t = self.params.invuln_time;
        self.dash_t = 0.0;
        self.attack_t = 0.0;
        self.charge_t = 0.0;
        true
    }

    pub fn kill(&mut self) {
        self.dead = true;
    }

    pub fn revive(&mut self) {
        let params = self.params;
        let speed_mul = self.speed_mul;
        *self = Self::new(params);
        self.speed_mul = speed_mul;
        self.invuln_t = params.invuln_time;
    }

    /// Animation to display / replicate.
    pub fn anim(&self, contacts: Contacts, vel: V2) -> AnimState {
        if self.dead {
            AnimState::Dead
        } else if self.hurt_t > 0.0 {
            AnimState::Hurt
        } else if self.dash_t > 0.0 {
            AnimState::Dash
        } else if self.attack_t > 0.0 {
            match self.attack_dir {
                AttackDir::Side => AnimState::AttackSide,
                AttackDir::Up => AnimState::AttackUp,
                AttackDir::Down => AnimState::AttackDown,
            }
        } else if self.wall_sliding {
            AnimState::WallSlide
        } else if !contacts.on_floor {
            if vel.y < 0.0 {
                AnimState::Jump
            } else {
                AnimState::Fall
            }
        } else if vel.x.abs() > 5.0 {
            AnimState::Run
        } else {
            AnimState::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const GROUND: Contacts = Contacts {
        on_floor: true,
        wall: 0,
    };
    const AIR: Contacts = Contacts {
        on_floor: false,
        wall: 0,
    };

    fn press_jump() -> MoveInput {
        MoveInput {
            jump_pressed: true,
            jump_held: true,
            ..Default::default()
        }
    }

    #[test]
    fn jumps_from_ground() {
        let mut c = Controller::default();
        let (v, ev) = c.step(DT, &press_jump(), GROUND, V2::ZERO);
        assert!(ev.jumped);
        assert!(v.y < -250.0);
    }

    #[test]
    fn coyote_time_allows_late_jump() {
        let mut c = Controller::default();
        c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        // Walked off a ledge 3 frames ago.
        for _ in 0..3 {
            c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
        }
        let (_, ev) = c.step(DT, &press_jump(), AIR, V2::ZERO);
        assert!(ev.jumped, "coyote jump should fire");

        // But not after the window.
        let mut c = Controller::default();
        c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        for _ in 0..20 {
            c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
        }
        let (_, ev) = c.step(DT, &press_jump(), AIR, V2::ZERO);
        assert!(!ev.jumped);
    }

    #[test]
    fn jump_buffer_fires_on_landing() {
        let mut c = Controller::default();
        for _ in 0..30 {
            c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 100.0));
        }
        // Press jump just before landing.
        let (_, ev) = c.step(DT, &press_jump(), AIR, V2::new(0.0, 100.0));
        assert!(!ev.jumped);
        let held = MoveInput {
            jump_held: true,
            ..Default::default()
        };
        c.step(DT, &held, AIR, V2::new(0.0, 100.0));
        let (_, ev) = c.step(DT, &held, GROUND, V2::ZERO);
        assert!(ev.jumped, "buffered jump should fire on landing");
    }

    #[test]
    fn releasing_jump_cuts_height() {
        let mut held = Controller::default();
        let mut tapped = Controller::default();
        let (mut vh, _) = held.step(DT, &press_jump(), GROUND, V2::ZERO);
        let (mut vt, _) = tapped.step(DT, &press_jump(), GROUND, V2::ZERO);
        let hold = MoveInput {
            jump_held: true,
            ..Default::default()
        };
        let (mut yh, mut yt) = (0.0f32, 0.0f32);
        for _ in 0..40 {
            vh = held.step(DT, &hold, AIR, vh).0;
            vt = tapped.step(DT, &MoveInput::default(), AIR, vt).0;
            yh = yh.min(yh + vh.y * DT);
            yt = yt.min(yt + vt.y * DT);
        }
        assert!(yh < yt, "held jump should go higher ({yh} vs {yt})");
    }

    #[test]
    fn dash_moves_fast_horizontally_and_has_cooldown() {
        let mut c = Controller::default();
        let dash = MoveInput {
            dash_pressed: true,
            ..Default::default()
        };
        let (v, ev) = c.step(DT, &dash, GROUND, V2::ZERO);
        assert!(ev.dashed);
        assert_eq!(v.y, 0.0);
        assert!(v.x > 200.0);
        let (_, ev) = c.step(DT, &dash, GROUND, v);
        assert!(!ev.dashed, "cooldown prevents chaining");
    }

    #[test]
    fn single_air_dash_until_landing() {
        let mut c = Controller::default();
        let dash = MoveInput {
            dash_pressed: true,
            ..Default::default()
        };
        assert!(c.step(DT, &dash, AIR, V2::ZERO).1.dashed);
        for _ in 0..60 {
            c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
        }
        assert!(!c.step(DT, &dash, AIR, V2::ZERO).1.dashed);
        c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        assert!(c.step(DT, &dash, AIR, V2::ZERO).1.dashed);
    }

    #[test]
    fn attack_directions_and_hitbox() {
        let mut c = Controller::default();
        let up = MoveInput {
            attack_pressed: true,
            up: true,
            ..Default::default()
        };
        assert_eq!(
            c.step(DT, &up, GROUND, V2::ZERO).1.attack,
            Some(AttackDir::Up)
        );
        let (hb, dir) = c.attack_hitbox(V2::ZERO).unwrap();
        assert_eq!(dir, AttackDir::Up);
        assert!(hb.center().y < -28.0);

        // Down-slash only in the air; on the ground it's a side slash.
        let mut c = Controller::default();
        let down = MoveInput {
            attack_pressed: true,
            down: true,
            ..Default::default()
        };
        assert_eq!(
            c.step(DT, &down, GROUND, V2::ZERO).1.attack,
            Some(AttackDir::Side)
        );
        let mut c = Controller::default();
        assert_eq!(
            c.step(DT, &down, AIR, V2::ZERO).1.attack,
            Some(AttackDir::Down)
        );

        // Hitbox goes inactive after the active window.
        for _ in 0..20 {
            c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
        }
        assert!(c.attack_hitbox(V2::ZERO).is_none());
    }

    #[test]
    fn reach_scales_hitbox() {
        let atk = MoveInput {
            attack_pressed: true,
            ..Default::default()
        };
        let mut short = Controller::default();
        let mut long = Controller::default();
        long.params.attack_reach = 1.5;
        short.step(DT, &atk, GROUND, V2::ZERO);
        long.step(DT, &atk, GROUND, V2::ZERO);
        let (a, _) = short.attack_hitbox(V2::ZERO).unwrap();
        let (b, _) = long.attack_hitbox(V2::ZERO).unwrap();
        assert!(b.size.x > a.size.x);
        assert_eq!(a.size.x, 30.0, "default reach unchanged");
    }

    #[test]
    fn down_slash_hit_bounces() {
        let mut c = Controller::default();
        let mut v = V2::new(0.0, 200.0);
        c.on_hit_landed(AttackDir::Down, &mut v);
        assert!(v.y < -200.0);
    }

    #[test]
    fn side_hit_recoils_away() {
        let mut c = Controller {
            facing: 1,
            ..Default::default()
        };
        let mut v = V2::ZERO;
        c.on_hit_landed(AttackDir::Side, &mut v);
        let (v, _) = c.step(
            DT,
            &MoveInput {
                x: 1.0,
                ..Default::default()
            },
            GROUND,
            v,
        );
        assert!(v.x < 0.0, "recoil pushes back against facing");
    }

    #[test]
    fn hurt_gives_iframes() {
        let mut c = Controller::default();
        let mut v = V2::ZERO;
        assert!(c.hurt(10.0, 0.0, &mut v));
        assert!(v.x < 0.0 && v.y < 0.0);
        assert!(!c.hurt(10.0, 0.0, &mut v), "invulnerable right after");
        for _ in 0..70 {
            c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        }
        assert!(c.hurt(10.0, 0.0, &mut v));
    }

    #[test]
    fn attack_pressed_during_cooldown_is_buffered() {
        let mut c = Controller::default();
        let attack = MoveInput {
            attack_pressed: true,
            ..Default::default()
        };
        assert!(c.step(DT, &attack, GROUND, V2::ZERO).1.attack.is_some());
        // Mash again 0.1 s before the cooldown ends: no swing yet...
        let wait = ((c.params.attack_cooldown - 0.1) / DT) as i32;
        for _ in 0..wait {
            c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        }
        assert!(c.step(DT, &attack, GROUND, V2::ZERO).1.attack.is_none());
        // ...but it fires on its own once the cooldown is over.
        let mut fired = false;
        for _ in 0..10 {
            fired |= c
                .step(DT, &MoveInput::default(), GROUND, V2::ZERO)
                .1
                .attack
                .is_some();
        }
        assert!(fired, "buffered attack fires");
        // A press long before the cooldown ends is dropped.
        let mut c = Controller::default();
        c.step(DT, &attack, GROUND, V2::ZERO);
        c.step(DT, &attack, GROUND, V2::ZERO);
        let mut fired = 0;
        for _ in 0..60 {
            fired += i32::from(
                c.step(DT, &MoveInput::default(), GROUND, V2::ZERO)
                    .1
                    .attack
                    .is_some(),
            );
        }
        assert_eq!(fired, 0, "stale press expired");
    }

    #[test]
    fn dash_grants_iframes() {
        let mut c = Controller::default();
        let dash = MoveInput {
            dash_pressed: true,
            ..Default::default()
        };
        c.step(DT, &dash, GROUND, V2::ZERO);
        assert!(c.is_invulnerable() && !c.is_recovering());
        let mut v = V2::ZERO;
        assert!(!c.hurt(10.0, 0.0, &mut v), "dash dodges damage");
        for _ in 0..20 {
            c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        }
        assert!(!c.is_invulnerable());
    }

    #[test]
    fn wall_slide_caps_fall() {
        let mut c = Controller::default();
        let push = MoveInput {
            x: 1.0,
            ..Default::default()
        };
        let wall = Contacts {
            on_floor: false,
            wall: 1,
        };
        let (v, _) = c.step(DT, &push, wall, V2::new(0.0, 300.0));
        assert!(v.y <= c.params.wall_slide_speed);
        assert_eq!(c.anim(wall, v), AnimState::WallSlide);
    }

    #[test]
    fn holding_attack_charges_a_heavy_swing_released_on_letting_go() {
        let mut c = Controller::default();
        let floor = Contacts {
            on_floor: true,
            wall: 0,
        };
        let dt = 1.0 / 60.0;
        let press = MoveInput {
            attack_pressed: true,
            attack_held: true,
            ..Default::default()
        };
        let hold = MoveInput {
            attack_held: true,
            ..Default::default()
        };
        // The press itself is an ordinary swing (no input lag for taps).
        let (_, ev) = c.step(dt, &press, floor, V2::ZERO);
        assert_eq!(ev.attack, Some(AttackDir::Side));
        assert!(!ev.heavy && !c.swing_heavy());
        let normal = c.attack_hitbox(V2::ZERO).unwrap().0;
        // Keep holding: charges after the swing, signals once when ready.
        let mut charged = 0;
        for _ in 0..90 {
            let (_, ev) = c.step(dt, &hold, floor, V2::ZERO);
            assert!(ev.attack.is_none(), "holding never re-swings");
            charged += usize::from(ev.charged);
        }
        assert_eq!(charged, 1);
        assert!(c.charged());
        // Release: the heavy swing, with a longer reach.
        let (_, ev) = c.step(dt, &MoveInput::default(), floor, V2::ZERO);
        assert_eq!(ev.attack, Some(AttackDir::Side));
        assert!(ev.heavy && c.swing_heavy());
        let heavy = c.attack_hitbox(V2::ZERO).unwrap().0;
        assert!(heavy.size.x > normal.size.x);
        // Letting go early (not charged) does nothing.
        let mut c = Controller::default();
        c.step(dt, &press, floor, V2::ZERO);
        for _ in 0..20 {
            c.step(dt, &hold, floor, V2::ZERO);
        }
        let (_, ev) = c.step(dt, &MoveInput::default(), floor, V2::ZERO);
        assert!(ev.attack.is_none() && !c.charged());
        // Getting hit loses the charge.
        let mut c = Controller::default();
        c.step(dt, &press, floor, V2::ZERO);
        for _ in 0..90 {
            c.step(dt, &hold, floor, V2::ZERO);
        }
        let mut v = V2::ZERO;
        assert!(c.hurt(10.0, 0.0, &mut v));
        assert!(!c.charged());
    }
}
