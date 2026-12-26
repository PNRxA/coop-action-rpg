//! Platformer movement + melee state machine, engine-independent.
//!
//! The Godot node feeds in input and collision flags each physics tick, calls [`Controller::step`]
//! to get the new velocity, then runs `move_and_slide`. All "feel" lives here so it can be tuned
//! and unit-tested without the engine.

use coop_protocol::AnimState;

use super::math::{Rect, V2, approach};
use super::tide;
use super::weight;

/// Tunables, in pixels and seconds (base viewport is 640x360, tiles are 16px).
/// A knockback for [`Controller::hurt_scaled`] that moves nobody and breaks off nothing.
pub const STANDS: f32 = -1.0;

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
    /// Swings per combo (weapon class); consecutive swings within `combo_window` of the
    /// previous swing's cooldown advance the combo.
    pub combo_len: u8,
    pub combo_window: f32,
    /// Extra jumps in mid-air (double jump unlock).
    pub air_jumps: u8,
    /// Air jump strength relative to `jump_velocity`.
    pub air_jump_mul: f32,
    /// Jump off a wall while touching it in the air (wall-jump unlock).
    pub wall_jump: bool,
    /// Horizontal push of a wall jump.
    pub wall_jump_push: f32,
    /// Dashes allowed per airtime (1 + relics).
    pub air_dashes: u8,
    /// Gliding (Jump held in a fall): seconds a flight, 0 = not at all.
    pub glide_secs: f32,
    /// Assist option (`logic/assist.rs`): factor (1..=3) on the player's own timing windows:
    /// late and early jumps, early attacks, combos, a dash's protection, how long a down-slash
    /// finds something to bounce off and any slash strikes shots down. No speed or height.
    pub timing: f32,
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
            combo_len: 1,
            combo_window: 0.3,
            air_jumps: 0,
            air_jump_mul: 0.88,
            wall_jump: false,
            wall_jump_push: 175.0,
            air_dashes: 1,
            glide_secs: 0.0,
            timing: 1.0,
        }
    }
}

/// Fastest fall while gliding (px/s).
pub const GLIDE_FALL: f32 = 45.0;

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
    /// The aiming stance (ranged weapons): feet planted, the direction keys only aim.
    pub aim: bool,
    /// The right stick, if pushed: where to shoot (ranged weapons; a unit vector).
    pub stick: Option<V2>,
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
    /// Jumped in mid-air (double jump).
    pub air_jumped: bool,
    /// Jumped off a wall.
    pub wall_jumped: bool,
    /// Kicked upward under water.
    pub kicked: bool,
    /// A plunge (airborne slam) ended: it reached the ground, or its time ran out in the air
    /// (the slam still bursts where it ended).
    pub plunge_landed: bool,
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
    air_dashes_left: u8,
    air_jumps_left: u8,
    /// What is left of this flight's glide, and whether we glide now.
    glide_t: f32,
    gliding: bool,
    wall_lock_t: f32,
    /// Combo position of the current swing (0-based) and the window to chain the next one.
    combo_step: u8,
    combo_t: f32,
    /// Stagger: no control for a moment (no knockback, no i-frames).
    stun_t: f32,
    /// Forced velocity (spear lunge), seconds left.
    impulse_t: f32,
    impulse_v: V2,
    /// Slowed fall (spinning in the air).
    hang_t: f32,
    /// Plunging down (airborne slam) until landing.
    plunge_t: f32,
    /// I-frames without the blink (blink ability).
    ghost_t: f32,
    /// A dash's protection beyond the dash itself (assist option).
    dash_safe_t: f32,
    /// Rooted (channelling): no movement or actions.
    pub rooted: bool,
    /// Speed multiplier from statuses (chill / haste), applied on top of `speed_mul`.
    pub status_speed: f32,
    /// Swing cooldown multiplier from statuses.
    pub attack_time_mul: f32,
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
    /// Air currents acting on the player this tick (Galewell gusts / updrafts, the
    /// Soughmother's inhale; `logic/wind.rs`). Set by the game every tick.
    pub air: super::wind::AirCurrent,
    /// Water around the player this tick (`logic/tide.rs`). Set by the game every tick.
    pub water: super::tide::Water,
    /// How heavy the player is this tick: 1, or what a hollow makes of it (`logic/weight.rs`).
    /// Set by the game every tick ([`Self::set_weight`]).
    pub weight: f32,
    /// The same before the Loose Thread eases it: what the place does, whatever is worn.
    pub place_weight: f32,
    /// Pause before the next underwater kick.
    kick_t: f32,
    /// A ranged weapon is wielded: attack belongs to it (`logic/ranged.rs`), nothing swings.
    pub ranged: bool,
    /// Its special is drawn and waits for the release.
    pub drawn: bool,
    /// Faces this way whatever the feet do (aiming); a dash still goes where it is steered.
    pub aim_face: Option<i8>,
    /// Running speed multiplier while drawing.
    pub aim_speed: f32,
    /// Aim help: a side slash that starts this tick turns this way first (nothing else does: a
    /// dash under way keeps its course). Set by the game every tick.
    pub turn_to: Option<i8>,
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
            air_dashes_left: params.air_dashes,
            air_jumps_left: params.air_jumps,
            glide_t: 0.0,
            gliding: false,
            wall_lock_t: 0.0,
            combo_step: 0,
            combo_t: 0.0,
            stun_t: 0.0,
            impulse_t: 0.0,
            impulse_v: V2::ZERO,
            hang_t: 0.0,
            plunge_t: 0.0,
            ghost_t: 0.0,
            dash_safe_t: 0.0,
            rooted: false,
            status_speed: 1.0,
            attack_time_mul: 1.0,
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
            air: super::wind::AirCurrent::default(),
            water: super::tide::Water::default(),
            weight: 1.0,
            place_weight: 1.0,
            kick_t: 0.0,
            ranged: false,
            drawn: false,
            aim_face: None,
            aim_speed: 1.0,
            turn_to: None,
        }
    }

    /// The place makes the player `place` times as heavy; the Loose Thread takes `ward_pct` % of
    /// the excess off.
    pub fn set_weight(&mut self, place: f32, ward_pct: i32) {
        self.place_weight = place;
        self.weight = weight::eased(place, ward_pct);
    }

    /// Whether loose weight works for a swing now (the Plumb Bob), falling at `fall` px/s.
    pub fn swings(&self, fall: f32) -> bool {
        weight::swings(self.place_weight, fall)
    }

    /// Hanging from paper wings.
    pub fn is_gliding(&self) -> bool {
        self.gliding
    }

    /// The dash is there again at once, in the air too (one more).
    pub fn refresh_dash(&mut self) {
        self.dash_cd = 0.0;
        self.air_dashes_left = self.air_dashes_left.max(1);
    }

    /// Untouchable by a blink.
    pub fn is_ghost(&self) -> bool {
        self.ghost_t > 0.0
    }

    pub fn is_dashing(&self) -> bool {
        self.dash_t > 0.0
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invuln_t > 0.0
            || self.ghost_t > 0.0
            || self.dead
            || (self.params.dash_iframes && (self.dash_t > 0.0 || self.dash_safe_t > 0.0))
    }

    /// Combo position of the current swing (0 = first).
    pub fn combo_step(&self) -> u8 {
        self.combo_step
    }

    /// Stagger: lose control for `secs` (no knockback, no i-frames).
    pub fn stun(&mut self, secs: f32) {
        if !self.dead {
            self.stun_t = self.stun_t.max(secs);
            self.charge_t = 0.0;
        }
    }

    pub fn is_stunned(&self) -> bool {
        self.stun_t > 0.0
    }

    /// Forced movement for `secs` (lunges); gravity is off meanwhile.
    pub fn impulse(&mut self, vel: V2, secs: f32) {
        self.impulse_v = vel;
        self.impulse_t = secs;
    }

    /// Reeled in by a hook: the pull replaces the hit's knockback (i-frames stay).
    pub fn reel(&mut self, vel: V2, secs: f32) {
        self.hurt_t = 0.0;
        self.impulse(vel, secs);
    }

    /// Slow the fall for `secs` (spinning in the air).
    pub fn hang(&mut self, secs: f32) {
        self.hang_t = self.hang_t.max(secs);
    }

    /// Plunge straight down until landing (at most `secs`).
    pub fn plunge(&mut self, secs: f32) {
        self.plunge_t = secs;
    }

    pub fn is_plunging(&self) -> bool {
        self.plunge_t > 0.0
    }

    /// Untouchable for `secs` without the hurt blink.
    pub fn ghost(&mut self, secs: f32) {
        self.ghost_t = self.ghost_t.max(secs);
    }

    /// Busy with something that blocks casting (hurt, stunned, mid-dash, plunging, dead).
    pub fn busy(&self) -> bool {
        self.dead
            || self.hurt_t > 0.0
            || self.stun_t > 0.0
            || self.dash_t > 0.0
            || self.plunge_t > 0.0
            || self.rooted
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

    /// An attack was pressed and waits for its swing to start.
    pub fn attack_waiting(&self) -> bool {
        self.attack_buffer_t > 0.0
    }

    /// Advances one physics tick and returns the new velocity.
    pub fn step(
        &mut self,
        dt: f32,
        input: &MoveInput,
        contacts: Contacts,
        mut vel: V2,
    ) -> (V2, StepEvents) {
        let mut p = self.params;
        // In a hollow everything falls slower or faster; the push of a jump is the same.
        p.gravity *= self.weight;
        p.max_fall *= weight::fall_share(self.weight);
        let mut ev = StepEvents::default();
        self.gliding = false;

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
            &mut self.wall_lock_t,
            &mut self.combo_t,
            &mut self.stun_t,
            &mut self.impulse_t,
            &mut self.hang_t,
            &mut self.ghost_t,
            &mut self.dash_safe_t,
            &mut self.kick_t,
        ] {
            *t = (*t - dt).max(0.0);
        }

        if self.dead {
            vel.x = approach(vel.x, 0.0, p.ground_accel * dt);
            vel.y = (vel.y + p.gravity * dt).min(p.max_fall);
            return (vel, ev);
        }

        if contacts.on_floor {
            self.coyote_t = p.coyote_time * p.timing;
            self.air_dashes_left = p.air_dashes;
            self.air_jumps_left = p.air_jumps;
            self.glide_t = p.glide_secs;
            if vel.y >= 0.0 {
                self.jumping = false;
            }
        }
        // Plunge: straight down until the ground.
        if self.plunge_t > 0.0 {
            self.plunge_t = (self.plunge_t - dt).max(0.0);
            if contacts.on_floor {
                self.plunge_t = 0.0;
                ev.plunge_landed = true;
            } else if self.plunge_t <= 0.0 {
                // Timed out over a pit / long drop: end the plunge anyway, so the slam's burst
                // is not lost (it used to wait for a landing that never cleared it).
                ev.plunge_landed = true;
            } else {
                return (V2::new(0.0, 460.0), ev);
            }
        }
        if input.jump_pressed {
            self.buffer_t = p.jump_buffer * p.timing;
        }
        if input.attack_pressed {
            self.attack_buffer_t = (p.attack_buffer * p.timing).max(dt);
        }

        // Hurt stun / stagger: no control, just physics.
        if self.hurt_t > 0.0 || self.stun_t > 0.0 {
            if self.hurt_t <= 0.0 {
                // Staggered (no knockback): skid to a stop.
                vel.x = approach(vel.x, 0.0, p.ground_accel * 0.5 * dt);
            }
            vel.y = (vel.y + p.gravity * dt).min(self.fall_cap());
            return (vel, ev);
        }
        // Lunge: forced velocity.
        if self.impulse_t > 0.0 {
            return (self.impulse_v, ev);
        }
        // Rooted (channelling): stand still, no actions.
        if self.rooted {
            vel.x = approach(vel.x, 0.0, p.ground_accel * dt);
            vel.y = (vel.y + p.gravity * dt).min(self.fall_cap());
            self.charge_t = 0.0;
            return (vel, ev);
        }

        // Facing follows input, but not mid-swing (so a slash stays where it was aimed).
        if input.x.abs() > 0.2 && self.attack_t <= 0.0 && self.dash_t <= 0.0 {
            self.facing = if input.x > 0.0 { 1 } else { -1 };
        }
        if let Some(f) = self.aim_face
            && !input.dash_pressed
            && self.dash_t <= 0.0
        {
            self.facing = f;
        }

        // Swimming: water deep enough to carry the body. It refreshes air moves like a floor.
        let swimming = self.swimming(contacts);
        if swimming {
            self.air_dashes_left = p.air_dashes;
            self.air_jumps_left = p.air_jumps;
        }

        // Dash.
        if input.dash_pressed
            && self.dash_cd <= 0.0
            && (contacts.on_floor || self.air_dashes_left > 0)
        {
            self.dash_t = p.dash_time;
            self.dash_cd = if contacts.on_floor || swimming || self.air_dashes_left <= 1 {
                p.dash_cooldown
            } else {
                // Chained air dashes (relic) need only a short gap.
                p.dash_time + 0.05
            };
            self.dash_safe_t = super::assist::dash_safe(p.dash_time, self.dash_cd, p.timing);
            if !contacts.on_floor {
                self.air_dashes_left -= 1;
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
        if self.ranged {
            self.charge_t = 0.0;
            self.attack_buffer_t = 0.0;
        } else if input.attack_held && self.attack_t <= 0.0 {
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
            if let Some(f) = self.turn_to.filter(|_| dir == AttackDir::Side) {
                self.facing = f;
            }
            self.start_swing(dir, false);
            ev.attack = Some(dir);
        }

        // Horizontal (a gust adds to where you're trying to go; on the ground you brace).
        let push = if contacts.on_floor {
            self.air.push * 0.6
        } else {
            self.air.push
        };
        let wade = if swimming { tide::SWIM_SPEED } else { 1.0 };
        let target = input.x.clamp(-1.0, 1.0)
            * p.run_speed
            * self.speed_mul
            * self.status_speed
            * self.aim_speed
            * weight::run_share(self.weight)
            * wade
            + push;
        let accel = if contacts.on_floor {
            p.ground_accel
        } else {
            p.air_accel
        };
        if self.wall_lock_t <= 0.0 {
            vel.x = approach(vel.x, target, accel * dt);
        }
        if self.recoil_t > 0.0 {
            vel.x = self.recoil_vx;
        }

        // Jump (buffered + coyote), then wall jump and air jump on a fresh press.
        if self.buffer_t > 0.0 && self.coyote_t > 0.0 {
            vel.y = -p.jump_velocity;
            self.buffer_t = 0.0;
            self.coyote_t = 0.0;
            self.jumping = true;
            ev.jumped = true;
        } else if swimming && self.buffer_t > 0.0 && self.kick_t <= 0.0 {
            // From the surface: a full jump out of the water. Below it: a kick upward.
            self.buffer_t = 0.0;
            self.kick_t = tide::KICK_GAP;
            if self.water.depth <= tide::FLOAT_DEPTH + tide::SURFACE_BAND {
                vel.y = -p.jump_velocity;
                self.jumping = true;
                ev.jumped = true;
            } else {
                vel.y = -p.jump_velocity * tide::KICK;
                self.jumping = false;
                ev.kicked = true;
            }
        } else if swimming {
            // (No wall or air jumps while the water carries you.)
        } else if contacts.on_floor && self.water.depth >= tide::LIFT_OFF && !input.down {
            // Over your head and not holding Down: the water picks you up off the bed (the
            // tide is a lift even for someone who just stands there).
            vel.y = -tide::FLOAT_RISE;
            return (vel, ev);
        } else if input.jump_pressed && !contacts.on_floor && p.wall_jump && contacts.wall != 0 {
            let away = -f32::from(contacts.wall);
            vel = V2::new(away * p.wall_jump_push, -p.jump_velocity * 0.95);
            self.facing = if away > 0.0 { 1 } else { -1 };
            self.wall_lock_t = 0.14;
            self.buffer_t = 0.0;
            self.jumping = true;
            self.air_dashes_left = p.air_dashes;
            ev.jumped = true;
            ev.wall_jumped = true;
        } else if input.jump_pressed && !contacts.on_floor && self.air_jumps_left > 0 {
            vel.y = -p.jump_velocity * p.air_jump_mul;
            self.air_jumps_left -= 1;
            self.buffer_t = 0.0;
            self.jumping = true;
            ev.jumped = true;
            ev.air_jumped = true;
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
        if self.hang_t > 0.0 && vel.y > 0.0 {
            vel.y = vel.y.min(30.0);
        }
        // Paper wings: hold Jump in a fall.
        if self.glide_t > 0.0
            && input.jump_held
            && !input.down
            && !contacts.on_floor
            && !swimming
            && vel.y > GLIDE_FALL
        {
            self.glide_t -= dt;
            self.gliding = true;
            vel.y = approach(vel.y, GLIDE_FALL, 2400.0 * dt).max(GLIDE_FALL);
        }
        // Water: float up to the surface, sink while holding Down, fall softly. A jump ends in
        // it once the body stops rising (also with Jump still held).
        if swimming && vel.y >= 0.0 {
            self.jumping = false;
        }
        if swimming && !self.jumping {
            let want = if input.down {
                tide::SINK
            } else {
                ((tide::FLOAT_DEPTH - self.water.depth) * 6.0).clamp(-tide::FLOAT_RISE, tide::SINK)
            };
            // (Gravity was just added: take it back, the water carries the weight.)
            vel.y = approach(vel.y - g * dt, want, 700.0 * dt);
        } else if !self.water.is_dry() {
            vel.y = vel.y.min(self.fall_cap());
        }
        // Updraft: rises (hold Down to sink slowly out of it).
        if self.air.lift > 0.0 {
            if input.down {
                vel.y -= g * 0.5 * dt;
            } else {
                vel.y = (vel.y - (g + self.air.lift) * dt)
                    .clamp(-super::wind::UPDRAFT_RISE, super::wind::UPDRAFT_RISE * 0.25);
            }
        }

        // Wall slide: falling, airborne, pushing into a wall.
        self.wall_sliding = !contacts.on_floor
            && contacts.wall != 0
            && vel.y > 0.0
            && !swimming
            && input.x.signum() as i8 == contacts.wall;
        if self.wall_sliding {
            vel.y = vel.y.min(p.wall_slide_speed);
        }

        (vel, ev)
    }

    /// Carried by deep water (not standing on its bed).
    pub fn swimming(&self, contacts: Contacts) -> bool {
        self.water.deep() && !contacts.on_floor
    }

    /// Fastest fall right now (water breaks a fall).
    fn fall_cap(&self) -> f32 {
        let cap = self.params.max_fall * weight::fall_share(self.weight);
        if self.water.is_dry() {
            cap
        } else {
            cap.min(tide::SINK * 1.3)
        }
    }

    fn start_swing(&mut self, dir: AttackDir, heavy: bool) {
        let p = self.params;
        // Combo: a swing soon after the previous one continues the chain; heavies reset it.
        if heavy || self.combo_t <= 0.0 || p.combo_len <= 1 {
            self.combo_step = 0;
        } else {
            self.combo_step = (self.combo_step + 1) % p.combo_len;
        }
        let mul = self.attack_time_mul.clamp(0.4, 2.5);
        self.combo_t = if heavy {
            0.0
        } else {
            p.attack_cooldown * mul + p.combo_window * p.timing
        };
        self.attack_dir = dir;
        self.attack_t = p.attack_time;
        self.attack_cd = p.attack_cooldown * mul;
        self.swing = self.swing.wrapping_add(1);
        self.heavy = heavy;
        self.charge_t = 0.0;
    }

    /// The current swing is a charged heavy swing.
    pub fn swing_heavy(&self) -> bool {
        self.heavy && self.attack_t > 0.0
    }

    /// The pause after the last swing is over.
    pub fn attack_ready(&self) -> bool {
        self.attack_cd <= 0.0
    }

    /// A heavy swing is charged and waiting for the release.
    pub fn charged(&self) -> bool {
        self.charge_t >= self.params.charge_time || self.drawn
    }

    /// Hitbox of the current swing while it is active, relative to the feet position.
    pub fn attack_hitbox(&self, feet: V2) -> Option<(Rect, AttackDir)> {
        // (A down-slash is a jump's timing as much as a blow's.)
        let longer = if self.attack_dir == AttackDir::Down {
            self.params.timing
        } else {
            1.0
        };
        self.swing_box(feet, longer)
    }

    /// The same swing against shots in flight: with longer timing windows it strikes them for
    /// longer than it hits foes, else a longer deflect window would end with the blade.
    pub fn strike_hitbox(&self, feet: V2) -> Option<(Rect, AttackDir)> {
        self.swing_box(feet, self.params.timing)
    }

    /// `longer`: factor on how long it is live, at most the whole swing.
    fn swing_box(&self, feet: V2, longer: f32) -> Option<(Rect, AttackDir)> {
        let p = self.params;
        let active = if self.heavy {
            (p.attack_active * p.heavy_active_mul).min(p.attack_time)
        } else {
            p.attack_active
        };
        let active = if longer > 1.0 {
            (active * longer).min(p.attack_time)
        } else {
            active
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
                self.air_dashes_left = self.params.air_dashes;
                self.glide_t = self.params.glide_secs;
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
        if knock <= STANDS {
            self.invuln_t = self.params.invuln_time;
            return true;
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
        self.impulse_t = 0.0;
        self.plunge_t = 0.0;
        true
    }

    /// A blow in a friendly duel (`logic/duel`, which has judged whether it lands): thrown back like
    /// by any hit, and safe for `safe` seconds only.
    pub fn duel_hurt(&mut self, from_x: f32, my_x: f32, vel: &mut V2, knock: f32, safe: f32) {
        let was = self.dash_safe_t;
        (self.invuln_t, self.ghost_t, self.dash_t, self.dash_safe_t) = (0.0, 0.0, 0.0, 0.0);
        if self.hurt_scaled(from_x, my_x, vel, knock) {
            // (A light blow lets go of one sooner.)
            self.hurt_t *= knock.clamp(0.5, 1.0);
            self.invuln_t = safe;
        } else {
            self.dash_safe_t = was;
        }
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

    /// Refills air jumps/dashes after a parameter change (unlocks, relics).
    pub fn refresh_air(&mut self) {
        self.air_jumps_left = self.air_jumps_left.min(self.params.air_jumps);
        self.air_dashes_left = self.air_dashes_left.min(self.params.air_dashes.max(1));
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
        } else if self.swimming(contacts) {
            // Calm in the water: always treading (the waving arms of `Fall`); only a real jump
            // or kick shows as one, so the float's small bob never flickers. (Not `Run`: other
            // clients play footsteps and landings from the replicated animation.)
            if vel.y < -(tide::FLOAT_RISE + 25.0) {
                AnimState::Jump
            } else {
                AnimState::Fall
            }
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
    fn plunge_ends_with_a_burst_even_without_landing() {
        let mut c = Controller::default();
        c.plunge(0.1);
        let mut ended = 0;
        for _ in 0..20 {
            let (_, ev) = c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 460.0));
            ended += usize::from(ev.plunge_landed);
        }
        assert_eq!(ended, 1, "a timed-out plunge reports its end exactly once");
        assert!(!c.is_plunging());
        // Landing still ends it.
        let mut c = Controller::default();
        c.plunge(0.8);
        c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 460.0));
        let (_, ev) = c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        assert!(ev.plunge_landed);
    }

    #[test]
    fn updrafts_lift_and_gusts_push() {
        use super::super::wind::{AirCurrent, UPDRAFT_RISE};
        let mut c = Controller {
            air: AirCurrent {
                push: 0.0,
                lift: 520.0,
            },
            ..Default::default()
        };
        let mut v = V2::ZERO;
        for _ in 0..60 {
            v = c.step(DT, &MoveInput::default(), AIR, v).0;
        }
        assert!(v.y < -150.0 && v.y >= -UPDRAFT_RISE, "rises: {v:?}");
        // Holding Down sinks out of it.
        let down = MoveInput {
            down: true,
            ..Default::default()
        };
        for _ in 0..60 {
            v = c.step(DT, &down, AIR, v).0;
        }
        assert!(v.y > 0.0, "sinks: {v:?}");
        // A gust drifts an idle player, less on the ground; a dash cuts through it.
        let mut c = Controller {
            air: AirCurrent {
                push: 150.0,
                lift: 0.0,
            },
            ..Default::default()
        };
        let mut v = V2::ZERO;
        for _ in 0..60 {
            v = c.step(DT, &MoveInput::default(), AIR, v).0;
        }
        assert!((v.x - 150.0).abs() < 1.0, "{v:?}");
        let mut g = V2::ZERO;
        for _ in 0..60 {
            g = c.step(DT, &MoveInput::default(), GROUND, g).0;
        }
        assert!(g.x > 50.0 && g.x < 100.0, "{g:?}");
        c.facing = -1;
        let dash = MoveInput {
            dash_pressed: true,
            x: -1.0,
            ..Default::default()
        };
        let (d, _) = c.step(DT, &dash, GROUND, g);
        assert!(d.x < -200.0, "dash ignores the wind: {d:?}");
    }

    #[test]
    fn weight_changes_how_high_and_how_fast_but_not_how_hard() {
        let jump = |weight: f32| {
            let mut c = Controller {
                weight,
                ..Default::default()
            };
            let (mut v, mut y, mut top, mut fastest) = (V2::ZERO, 0.0f32, 0.0f32, 0.0f32);
            for i in 0..600 {
                let input = MoveInput {
                    jump_pressed: i == 0,
                    jump_held: true,
                    ..Default::default()
                };
                let on = Contacts {
                    on_floor: i == 0,
                    wall: 0,
                };
                (v, _) = c.step(1.0 / 60.0, &input, on, v);
                y -= v.y / 60.0;
                top = top.max(y);
                fastest = fastest.max(v.y);
            }
            (top / 16.0, fastest)
        };
        let (plain, light, heavy) = (jump(1.0), jump(weight::LIGHT), jump(weight::HEAVY));
        assert!((3.1..3.5).contains(&plain.0), "{plain:?}");
        assert!((7.4..8.1).contains(&light.0), "{light:?}");
        assert!((1.8..2.2).contains(&heavy.0), "{heavy:?}");
        assert!(light.1 < 165.0 && heavy.1 > plain.1, "{light:?} {heavy:?}");
    }

    #[test]
    fn water_floats_sinks_kicks_and_launches() {
        use super::super::tide::{FLOAT_DEPTH, FLOAT_RISE, SINK, Water};
        // A pool whose surface is at y = 0: feet at `y` are `y` px deep.
        let run = |start: f32, vy: f32, input: MoveInput, secs: f32| {
            let mut c = Controller::default();
            let (mut y, mut v) = (start, V2::new(0.0, vy));
            for _ in 0..(secs / DT) as i32 {
                c.water = Water { depth: y.max(0.0) };
                v = c.step(DT, &input, AIR, v).0;
                y += v.y * DT;
            }
            (y, v)
        };
        // Idle: rises to the surface and rests there with the head out.
        let (y, v) = run(150.0, 0.0, MoveInput::default(), 4.0);
        assert!((y - FLOAT_DEPTH).abs() < 4.0, "floats at rest: {y}");
        assert!(v.y.abs() < 15.0, "{v:?}");
        let (_, v) = run(400.0, 0.0, MoveInput::default(), 1.0);
        assert!(v.y >= -FLOAT_RISE - 1.0 && v.y < -80.0, "{v:?}");
        // Down sinks; a long fall is broken by the water.
        let down = MoveInput {
            down: true,
            ..Default::default()
        };
        let (_, v) = run(30.0, 0.0, down, 1.0);
        assert!((v.y - SINK).abs() < 5.0, "{v:?}");
        let mut c = Controller {
            water: Water { depth: 6.0 },
            ..Default::default()
        };
        let (v, _) = c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 380.0));
        assert!(v.y < 180.0, "{v:?}");
        // At the surface: a full jump. Deep down: a weaker kick, with a pause between kicks.
        let mut c = Controller {
            water: Water { depth: FLOAT_DEPTH },
            ..Default::default()
        };
        let (v, ev) = c.step(DT, &press_jump(), AIR, V2::ZERO);
        assert!(ev.jumped && v.y < -280.0, "{v:?}");
        let mut c = Controller {
            water: Water { depth: 120.0 },
            ..Default::default()
        };
        let (v, ev) = c.step(DT, &press_jump(), AIR, V2::ZERO);
        assert!(
            ev.kicked && !ev.jumped && v.y < -150.0 && v.y > -250.0,
            "{v:?}"
        );
        let (_, ev) = c.step(DT, &press_jump(), AIR, v);
        assert!(!ev.kicked, "not twice at once");
        // A jump from the surface clears three tiles.
        let mut c = Controller::default();
        let (mut y, mut v, mut top) = (FLOAT_DEPTH, V2::ZERO, 0.0f32);
        for i in 0..60 {
            c.water = Water { depth: y.max(0.0) };
            let input = MoveInput {
                jump_pressed: i == 0,
                jump_held: true,
                ..Default::default()
            };
            v = c.step(DT, &input, AIR, v).0;
            y += v.y * DT;
            top = top.min(y);
        }
        assert!(FLOAT_DEPTH - top >= 48.0, "rose {}", FLOAT_DEPTH - top);
        // Held through its apex, a jump that falls back into the water floats again.
        let mut c = Controller::default();
        let (mut y, mut v) = (FLOAT_DEPTH, V2::ZERO);
        for i in 0..360 {
            c.water = Water { depth: y.max(0.0) };
            let input = MoveInput {
                jump_pressed: i == 0,
                jump_held: true,
                ..Default::default()
            };
            v = c.step(DT, &input, AIR, v).0;
            y += v.y * DT;
        }
        assert!((y - FLOAT_DEPTH).abs() < 6.0, "floats after a jump: {y}");
        // Water is no way round the dash cooldown, also with a second air dash.
        let mut c = Controller::new(MoveParams {
            air_dashes: 2,
            ..Default::default()
        });
        let mut dashes = 0;
        for _ in 0..120 {
            c.water = Water { depth: 60.0 };
            let dash = MoveInput {
                dash_pressed: true,
                x: 1.0,
                ..Default::default()
            };
            dashes += usize::from(c.step(DT, &dash, AIR, V2::ZERO).1.dashed);
        }
        assert!(dashes <= 5, "{dashes} dashes in 2 s");
        // Wading (standing on the bed) is ordinary ground movement.
        let mut c = Controller {
            water: Water { depth: 60.0 },
            ..Default::default()
        };
        assert!(!c.swimming(GROUND));
        let (_, ev) = c.step(DT, &press_jump(), GROUND, V2::ZERO);
        assert!(ev.jumped);
        // Standing in water over your head: it lifts you off the bed, unless you hold Down.
        let mut c = Controller {
            water: Water { depth: 60.0 },
            ..Default::default()
        };
        let (v, _) = c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        assert!(v.y < -60.0, "{v:?}");
        let (v, _) = c.step(DT, &down, GROUND, V2::ZERO);
        assert!(v.y >= 0.0, "Down keeps you on the bed: {v:?}");
        c.water = Water { depth: 22.0 };
        let (v, _) = c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        assert!(v.y >= 0.0, "shallow water is waded: {v:?}");
        // The animation stays calm while floating (no jump / fall flicker).
        for vy in [-30.0, -5.0, 0.0, 5.0, 30.0] {
            assert_eq!(c.anim(AIR, V2::new(0.0, vy)), AnimState::Fall);
        }
        assert_eq!(c.anim(AIR, V2::new(90.0, -4.0)), AnimState::Fall);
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

    fn eased(timing: f32) -> Controller {
        Controller::new(MoveParams {
            timing,
            ..Default::default()
        })
    }

    #[test]
    fn the_timing_option_widens_the_windows() {
        // Late jumps: how many ticks after leaving a ledge still jump.
        let late = |timing| {
            (1..90)
                .take_while(|n| {
                    let mut c = eased(timing);
                    c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
                    for _ in 1..*n {
                        c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
                    }
                    c.step(DT, &press_jump(), AIR, V2::ZERO).1.jumped
                })
                .count()
        };
        assert!(late(2.0) >= 2 * late(1.0) - 1 && late(1.0) >= 5);
        // Early jumps: how many ticks before landing.
        let early = |timing| {
            (1..90)
                .take_while(|n| {
                    let mut c = eased(timing);
                    c.step(DT, &press_jump(), AIR, V2::ZERO);
                    let held = MoveInput {
                        jump_held: true,
                        ..Default::default()
                    };
                    for _ in 1..*n {
                        c.step(DT, &held, AIR, V2::ZERO);
                    }
                    c.step(DT, &held, GROUND, V2::ZERO).1.jumped
                })
                .count()
        };
        assert!(early(2.0) >= 2 * early(1.0) - 1 && early(1.0) >= 6);
        // Early attacks: pressed `n` ticks before the blade is ready again.
        let slash = MoveInput {
            attack_pressed: true,
            ..Default::default()
        };
        let queued = |timing| {
            (1..90)
                .take_while(|n| {
                    let mut c = eased(timing);
                    c.attack_cd = *n as f32 * DT;
                    (0..=*n).any(|i| {
                        let input = if i == 0 { slash } else { MoveInput::default() };
                        c.step(DT, &input, GROUND, V2::ZERO).1.attack.is_some()
                    })
                })
                .count()
        };
        assert!(queued(2.0) >= 2 * queued(1.0) - 2 && queued(1.0) >= 7);
    }

    #[test]
    fn a_dash_protects_longer_with_the_timing_option() {
        let dash = MoveInput {
            dash_pressed: true,
            ..Default::default()
        };
        let ticks = |timing, on: fn(&Controller) -> bool| {
            let mut c = eased(timing);
            c.step(DT, &dash, GROUND, V2::ZERO);
            let mut n = 0;
            while on(&c) {
                c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
                n += 1;
            }
            n
        };
        let safe = |t| ticks(t, Controller::is_invulnerable);
        assert_eq!(safe(1.0), ticks(1.0, Controller::is_dashing));
        assert!(safe(2.0) >= 2 * safe(1.0) - 1);
        let long = ticks(3.0, Controller::is_dashing);
        assert_eq!(long, ticks(1.0, Controller::is_dashing), "no longer dash");
        // Dashing on and on is no shield.
        let mut c = eased(3.0);
        let open = (0..240)
            .filter(|_| {
                c.step(DT, &dash, GROUND, V2::ZERO);
                !c.is_invulnerable()
            })
            .count();
        assert!(open >= 24, "{open} ticks open in 4 s");
    }

    #[test]
    fn slashes_strike_shots_for_longer_but_not_foes() {
        let live = |timing, down, shots: bool| {
            let mut c = eased(timing);
            let slash = MoveInput {
                attack_pressed: true,
                down,
                ..Default::default()
            };
            c.step(DT, &slash, AIR, V2::ZERO);
            (0..40)
                .filter(|_| {
                    let b = if shots {
                        c.strike_hitbox(V2::ZERO)
                    } else {
                        c.attack_hitbox(V2::ZERO)
                    };
                    c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
                    b.is_some()
                })
                .count()
        };
        for down in [false, true] {
            assert_eq!(live(1.0, down, true), live(1.0, down, false));
        }
        assert_eq!(live(3.0, false, false), live(1.0, false, false), "foes");
        assert!(live(2.0, false, true) > live(1.0, false, true), "shots");
        assert!(live(2.0, true, false) > live(1.0, true, false), "pogo");
    }

    /// Same speeds, same heights: a run, a jump and a dash end where they always did.
    #[test]
    fn the_timing_option_moves_nobody_further() {
        let path = |timing| {
            let mut c = eased(timing);
            let (mut v, mut at) = (V2::ZERO, V2::ZERO);
            for n in 0..120 {
                let input = MoveInput {
                    x: 1.0,
                    jump_pressed: n == 20,
                    jump_held: (20..50).contains(&n),
                    dash_pressed: n == 40,
                    ..Default::default()
                };
                let contacts = if at.y >= 0.0 { GROUND } else { AIR };
                v = c.step(DT, &input, contacts, v).0;
                at += v * DT;
                at.y = at.y.min(0.0);
            }
            at
        };
        assert_eq!(path(1.0), path(3.0));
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
    fn the_turn_to_a_foe_waits_for_the_slash_and_leaves_the_dash_alone() {
        let mut c = Controller::default();
        let floor = Contacts {
            on_floor: true,
            ..Default::default()
        };
        let dt = 1.0 / 60.0;
        let dash = MoveInput {
            dash_pressed: true,
            ..Default::default()
        };
        let (mut vel, ev) = c.step(dt, &dash, floor, V2::ZERO);
        assert!(ev.dashed && vel.x > 0.0);
        // Three ticks before the end of the dash, attack is pressed with a foe behind.
        while c.dash_t > 3.5 * dt {
            vel = c.step(dt, &MoveInput::default(), floor, vel).0;
        }
        c.turn_to = Some(-1);
        let mut press = true;
        for _ in 0..12 {
            let input = MoveInput {
                attack_pressed: std::mem::take(&mut press),
                ..Default::default()
            };
            let (v, ev) = c.step(dt, &input, floor, vel);
            vel = v;
            if ev.attack.is_some() {
                assert_eq!(c.facing, -1, "the slash turns");
                return;
            }
            assert!(c.attack_waiting() && c.facing == 1 && vel.x > 0.0);
        }
        panic!("no slash came");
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
    fn double_jump_only_when_unlocked_and_once_per_airtime() {
        let mut c = Controller::default();
        let (v, _) = c.step(DT, &press_jump(), GROUND, V2::ZERO);
        let mut v = v;
        for _ in 0..20 {
            v = c.step(DT, &MoveInput::default(), AIR, v).0;
        }
        let (_, ev) = c.step(DT, &press_jump(), AIR, v);
        assert!(!ev.jumped, "no double jump without the unlock");
        let mut c = Controller::default();
        c.params.air_jumps = 1;
        c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        let mut v = c.step(DT, &press_jump(), GROUND, V2::ZERO).0;
        for _ in 0..20 {
            v = c.step(DT, &MoveInput::default(), AIR, v).0;
        }
        let (v2, ev) = c.step(DT, &press_jump(), AIR, v);
        assert!(ev.jumped && ev.air_jumped);
        assert!(v2.y < -200.0);
        for _ in 0..10 {
            c.step(DT, &MoveInput::default(), AIR, v2);
        }
        assert!(!c.step(DT, &press_jump(), AIR, v2).1.jumped, "only one");
        // Landing refills it.
        c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        for _ in 0..12 {
            c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 50.0));
        }
        assert!(c.step(DT, &press_jump(), AIR, V2::ZERO).1.air_jumped);
    }

    #[test]
    fn wall_jump_pushes_away_from_the_wall() {
        let wall = Contacts {
            on_floor: false,
            wall: 1,
        };
        let mut c = Controller::default();
        for _ in 0..15 {
            c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 60.0));
        }
        assert!(!c.step(DT, &press_jump(), wall, V2::new(0.0, 60.0)).1.jumped);
        let mut c = Controller::default();
        c.params.wall_jump = true;
        for _ in 0..15 {
            c.step(DT, &MoveInput::default(), AIR, V2::new(0.0, 60.0));
        }
        let push = MoveInput {
            x: 1.0,
            ..press_jump()
        };
        let (v, ev) = c.step(DT, &push, wall, V2::new(0.0, 60.0));
        assert!(ev.wall_jumped);
        assert!(v.x < -100.0 && v.y < -200.0, "{v:?}");
        assert_eq!(c.facing, -1);
        // Holding into the wall doesn't cancel the push right away.
        let (v, _) = c.step(
            DT,
            &MoveInput {
                x: 1.0,
                ..Default::default()
            },
            AIR,
            v,
        );
        assert!(v.x < -100.0);
    }

    #[test]
    fn extra_air_dashes_from_relics() {
        let dash = MoveInput {
            dash_pressed: true,
            ..Default::default()
        };
        let mut c = Controller::default();
        c.params.air_dashes = 2;
        c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        let mut dashes = 0;
        for _ in 0..90 {
            dashes += usize::from(c.step(DT, &dash, AIR, V2::ZERO).1.dashed);
        }
        assert_eq!(dashes, 2);
    }

    #[test]
    fn combos_chain_within_the_window_and_reset() {
        let atk = MoveInput {
            attack_pressed: true,
            ..Default::default()
        };
        let mut c = Controller::default();
        c.params.combo_len = 3;
        let mut steps = vec![];
        for _ in 0..4 {
            let mut fired = false;
            for _ in 0..60 {
                if c.step(DT, &atk, GROUND, V2::ZERO).1.attack.is_some() {
                    steps.push(c.combo_step());
                    fired = true;
                    break;
                }
            }
            assert!(fired);
        }
        assert_eq!(steps, vec![0, 1, 2, 0]);
        // A pause breaks the chain.
        for _ in 0..90 {
            c.step(DT, &MoveInput::default(), GROUND, V2::ZERO);
        }
        c.step(DT, &atk, GROUND, V2::ZERO);
        assert_eq!(c.combo_step(), 0);
    }

    #[test]
    fn stun_root_haste_and_chill() {
        let run = MoveInput {
            x: 1.0,
            ..Default::default()
        };
        let mut c = Controller::default();
        c.stun(0.3);
        assert!(c.busy());
        let (v, _) = c.step(DT, &run, GROUND, V2::ZERO);
        assert_eq!(v.x, 0.0, "staggered: no control");
        let mut c = Controller {
            rooted: true,
            ..Default::default()
        };
        let (v, ev) = c.step(
            DT,
            &MoveInput {
                attack_pressed: true,
                ..run
            },
            GROUND,
            V2::ZERO,
        );
        assert!(v.x == 0.0 && ev.attack.is_none());
        let mut fast = Controller {
            status_speed: 1.25,
            ..Default::default()
        };
        let mut slow = Controller {
            status_speed: 0.65,
            ..Default::default()
        };
        let (mut vf, mut vs) = (V2::ZERO, V2::ZERO);
        for _ in 0..60 {
            vf = fast.step(DT, &run, GROUND, vf).0;
            vs = slow.step(DT, &run, GROUND, vs).0;
        }
        assert!(vf.x > 140.0 && vs.x < 90.0, "{} {}", vf.x, vs.x);
    }

    #[test]
    fn plunge_drops_until_landing_and_impulse_forces_velocity() {
        let mut c = Controller::default();
        c.plunge(0.6);
        let (v, ev) = c.step(DT, &MoveInput::default(), AIR, V2::new(50.0, -100.0));
        assert!(v.y > 400.0 && v.x == 0.0 && !ev.plunge_landed);
        let (_, ev) = c.step(DT, &MoveInput::default(), GROUND, v);
        assert!(ev.plunge_landed && !c.is_plunging());
        let mut c = Controller::default();
        c.impulse(V2::new(330.0, 0.0), 0.1);
        let (v, _) = c.step(DT, &MoveInput::default(), AIR, V2::ZERO);
        assert_eq!(v, V2::new(330.0, 0.0));
        let mut c = Controller::default();
        c.ghost(0.2);
        let mut v = V2::ZERO;
        assert!(!c.hurt(0.0, 1.0, &mut v));
        assert!(!c.is_recovering(), "no blink");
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

    #[test]
    fn a_ranged_weapon_never_swings_and_faces_its_aim() {
        let mut c = Controller {
            ranged: true,
            aim_face: Some(-1),
            aim_speed: 0.5,
            ..Controller::default()
        };
        let mut vel = V2::ZERO;
        let mut input = MoveInput {
            x: 1.0,
            attack_pressed: true,
            attack_held: true,
            ..MoveInput::default()
        };
        for i in 0..90 {
            input.attack_held = i < 80;
            let (v, ev) = c.step(DT, &input, GROUND, vel);
            vel = v;
            assert!(ev.attack.is_none() && !ev.charged);
        }
        assert_eq!(c.attack_hitbox(V2::ZERO), None);
        assert_eq!(c.facing, -1, "backs away while it aims");
        assert!((vel.x - 60.0).abs() < 1.0, "{vel:?}");
        // A dash goes where the feet want to.
        input.dash_pressed = true;
        let (v, _) = c.step(DT, &input, GROUND, vel);
        assert!(v.x > 200.0);
    }

    /// Both relics at once: the Loose Thread eases how heavy you are, the Plumb Bob still goes by
    /// the place.
    #[test]
    fn the_loose_thread_leaves_the_plumb_bob_its_heavy_places() {
        use crate::logic::weight::{HEAVY, LIGHT, eased, swings};
        let mut c = Controller::default();
        c.set_weight(HEAVY, 70);
        assert_eq!((c.place_weight, c.weight), (HEAVY, eased(HEAVY, 70)));
        assert!(!swings(c.weight, 300.0), "the eased weight isn't heavy");
        assert!(c.swings(300.0) && !c.swings(0.0));
        c.set_weight(LIGHT, 70);
        assert!(c.swings(0.0));
        c.set_weight(1.0, 70);
        assert!(!c.swings(380.0));
    }
}
