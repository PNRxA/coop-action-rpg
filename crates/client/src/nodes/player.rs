//! `PlayerAvatar`: the locally controlled character (CharacterBody2D).
//!
//! The `Game` node drives it once per physics tick via [`PlayerAvatar::tick`]; movement and combat
//! rules live in [`crate::logic::movement`].

use std::collections::HashSet;

use coop_protocol::{AnimState, Appearance, EntityId, PlayerState, state_flags};
use godot::classes::{CharacterBody2D, CollisionShape2D, RectangleShape2D, ShaderMaterial};
use godot::prelude::*;

use super::appearance_rig::AppearanceRig;
use super::fx::{flash_material, inherit_material, set_flash};
use super::{gv, layers, lv};
use crate::logic::math::{Rect, V2};
use crate::logic::movement::{AttackDir, Contacts, Controller, MoveInput, StepEvents};
use crate::logic::moves::{Swing, Trail};
use crate::logic::stats::CombatProfile;

pub const HURTBOX: V2 = V2::new(10.0, 26.0);

/// Result of one tick.
#[derive(Debug, Default)]
pub struct TickOut {
    pub events: StepEvents,
    /// Enemies newly hit by the current swing.
    pub hits: Vec<(EntityId, AttackDir)>,
    /// Touched the ground this tick, with this downward speed (px/s).
    pub landed: Option<f32>,
    pub wall_sliding: bool,
    /// Displayed animation this tick.
    pub anim: AnimState,
}

#[derive(GodotClass)]
#[class(base = CharacterBody2D, init)]
pub struct PlayerAvatar {
    base: Base<CharacterBody2D>,
    controller: Controller,
    contacts: Contacts,
    rig: Option<Gd<AppearanceRig>>,
    /// (swing id, entity) pairs already hit, so one swing hits each enemy once.
    swing_hits: HashSet<(u32, EntityId)>,
    pub hp: i32,
    pub max_hp: i32,
    /// Combat level (replicated in `PlayerState::level`).
    pub level: u16,
    /// Total level and aura bits (replicated, set by `game/skills.rs`).
    pub total_level: u16,
    pub aura: u8,
    /// Kindle meter in percent (replicated for the party list, set by `game/kit.rs`).
    pub kindle_pct: u8,
    /// Aiming pose (`PlayerState::aim`, set by `game/ranged.rs`; 0 = none).
    pub aim: u8,
    /// Glow of the wielded focus and where its wisp is (`PlayerState::{glow, wisp}`, set by
    /// `game/magic.rs`).
    pub glow: u8,
    pub wisp: Option<V2>,
    pub spawn: V2,
    blink_t: f32,
    /// Hit-stop: while set, the avatar holds its pose and velocity (the caller times it).
    pub frozen: bool,
    /// Flying through walls at this speed (developer tools, `noclip`).
    pub fly: Option<f32>,
    /// Downed (co-op): replicated as `AnimState::Downed`.
    pub downed: bool,
    /// In a friendly duel: health is out of play, nothing heals either (`game/duel.rs`).
    pub dueling: bool,
    flash_mat: Option<Gd<ShaderMaterial>>,
    flash_t: f32,
    /// Active statuses (replicated in `PlayerState::status`), set by the kit layer.
    pub status_mask: u16,
    /// Tint while a status is active (chill blue, burn orange...), set by the kit layer.
    pub status_tint: Option<Color>,
    /// Emote / profession pose shown while standing still (`AnimState::Sit`, `Mine`...);
    /// cleared as soon as the player does anything else.
    pub pose: Option<AnimState>,
    /// Seconds left of a timed pose (infinite for poses that last until the player moves).
    pub pose_t: f32,
    /// Cosmetic companion (`Appearance::style`).
    companion: Option<Gd<super::companion::Companion>>,
}

#[godot_api]
impl PlayerAvatar {
    #[func]
    pub fn get_hp(&self) -> i32 {
        self.hp
    }
}

impl PlayerAvatar {
    /// Builds collision + rig. Call once after creation. (The camera is a separate
    /// `GameCamera` that follows the avatar.)
    pub fn setup(&mut self, spawn: V2, appearance: &Appearance, _limits: V2) {
        self.spawn = spawn;
        let mut shape = RectangleShape2D::new_gd();
        shape.set_size(Vector2::new(HURTBOX.x, HURTBOX.y));
        let mut col = CollisionShape2D::new_alloc();
        col.set_shape(&shape);
        col.set_position(Vector2::new(0.0, -HURTBOX.y / 2.0));

        let mut rig = AppearanceRig::new_alloc();
        rig.bind_mut().set_appearance(appearance);
        let mat = flash_material();
        rig.set_material(&mat);
        inherit_material(&rig.clone().upcast());

        let mut base = self.base_mut();
        base.set_collision_layer(layers::PLAYERS);
        base.set_collision_mask(layers::WORLD | layers::DUST);
        base.set_floor_snap_length(4.0);
        base.add_child(&col);
        base.add_child(&rig);
        base.set_global_position(gv(spawn));
        drop(base);
        self.rig = Some(rig);
        self.flash_mat = Some(mat);
        let mut owner = self.to_gd().upcast::<godot::classes::Node>();
        super::companion::sync(&mut owner, &mut self.companion, &appearance.style);
        if let Some(c) = &mut self.companion {
            c.set_visibility_layer(super::display::part::PET);
        }
    }

    pub fn set_appearance(&mut self, appearance: &Appearance) {
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_appearance(appearance);
            inherit_material(&rig.clone().upcast());
        }
        let mut owner = self.to_gd().upcast::<godot::classes::Node>();
        super::companion::sync(&mut owner, &mut self.companion, &appearance.style);
        if let Some(c) = &mut self.companion {
            c.set_visibility_layer(super::display::part::PET);
        }
    }

    /// An instrument in hand (`game/music.rs`).
    pub fn set_instrument(
        &mut self,
        inst: Option<crate::logic::music::Instrument>,
        step: u32,
        look: &Appearance,
    ) {
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_instrument(inst, step, look);
        }
    }

    /// White hit flash for `secs`.
    pub fn flash(&mut self, secs: f32) {
        self.flash_t = self.flash_t.max(secs);
    }

    /// Strikes a pose (emotes, professions) until the player moves or `secs` pass.
    pub fn set_pose(&mut self, pose: Option<AnimState>, secs: Option<f32>) {
        self.pose = pose;
        self.pose_t = secs.unwrap_or(f32::INFINITY);
    }

    /// Shows a pose for a photo, whatever the character does (`None`: that again). Only drawn: what
    /// is sent and simulated knows nothing of it.
    /// Which swing of the combo the last one is, for its picture.
    pub fn swing_shown(&self) -> Swing {
        let c = &self.controller;
        Swing::new(c.combo_step(), c.params.combo_len, c.swing_heavy())
    }

    /// The effect of a swing waits for the blow in the picture (`AppearanceRig::take_trail`).
    pub fn has_moves(&self) -> bool {
        self.rig.as_ref().is_some_and(|r| r.bind().has_moves())
    }

    pub fn take_trail(&mut self) -> Option<Trail> {
        self.rig.as_mut()?.bind_mut().take_trail()
    }

    pub fn set_photo(&mut self, posed: Option<super::appearance_rig::Posed>) {
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_photo(posed);
        }
    }

    pub fn photo_held(&self) -> bool {
        self.rig.as_ref().is_some_and(|r| r.bind().posed())
    }

    /// How many pictures `pose` has. (`throw`: the weapon is thrown, not drawn.)
    pub fn moments(&self, pose: crate::logic::photo::Pose, throw: bool) -> u32 {
        (self.rig.as_ref()).map_or(0, |r| r.bind().moments(pose, throw))
    }

    /// The companion that is out, if any.
    pub fn companion(&self) -> Option<Gd<super::companion::Companion>> {
        self.companion.clone()
    }

    /// Hides the companion (it naps on a lodging's companion bed meanwhile).
    pub fn set_companion_hidden(&mut self, hidden: bool) {
        if let Some(c) = &mut self.companion {
            c.bind_mut().set_napping(hidden);
        }
    }

    /// The companion's light (glowing species), for the lighting pass.
    pub fn companion_light(&self) -> Option<(V2, Color, f32)> {
        self.companion.as_ref().and_then(|c| c.bind().light())
    }

    pub fn velocity(&self) -> V2 {
        lv(self.base().get_velocity())
    }

    pub fn on_floor(&self) -> bool {
        self.contacts.on_floor
    }

    pub fn facing(&self) -> i8 {
        self.controller.facing
    }

    /// The live swing hitbox, if any, and the swing's id (for once-per-swing effects).
    pub fn attack_hitbox(&self) -> Option<(Rect, AttackDir, u32)> {
        self.controller
            .attack_hitbox(self.feet())
            .map(|(r, d)| (r, d, self.controller.swing_id()))
    }

    /// Swings started so far.
    pub fn swings(&self) -> u32 {
        self.controller.swing_id()
    }

    /// The current swing is a charged heavy swing.
    pub fn swing_heavy(&self) -> bool {
        self.controller.swing_heavy()
    }

    /// Seconds into the current swing (parry window), if swinging.
    pub fn swing_age(&self) -> Option<f32> {
        self.controller.swing_age()
    }

    /// Wall being touched: -1 left, 1 right, 0 none.
    pub fn wall(&self) -> i8 {
        self.contacts.wall
    }

    /// Launch point of shots: the chest.
    pub fn chest(&self) -> V2 {
        self.feet() + V2::new(0.0, -17.0)
    }

    pub fn controller(&self) -> &Controller {
        &self.controller
    }

    /// Kit layer: movement unlocks, relic air dashes, status speed, root, stun, lunge...
    pub fn controller_mut(&mut self) -> &mut Controller {
        &mut self.controller
    }

    /// Restores HP (capped); returns what was actually healed.
    pub fn heal(&mut self, amount: i32) -> i32 {
        if !self.alive() || self.downed || self.dueling {
            return 0;
        }
        let before = self.hp;
        self.hp = (self.hp + amount.max(0)).min(self.max_hp);
        self.hp - before
    }

    /// Damage over time (burn, poison): no knockback, no i-frames, ignores defence. Returns
    /// the damage dealt (0 if already down).
    pub fn take_dot(&mut self, amount: i32) -> i32 {
        if !self.alive() || self.downed || amount <= 0 {
            return 0;
        }
        let dealt = amount.min(self.hp);
        self.hp -= dealt;
        if self.hp <= 0 {
            self.hp = 0;
            self.controller.kill();
        }
        dealt
    }

    /// Teleports up to `offset`, stopping at walls (blink). Returns the distance moved.
    pub fn blink(&mut self, offset: V2) -> f32 {
        let start = self.feet();
        let mut base = self.base_mut();
        // Lift a hair so floor contact doesn't stop a horizontal blink.
        base.move_and_collide(Vector2::new(0.0, -1.0));
        base.move_and_collide(gv(offset));
        base.move_and_collide(Vector2::new(0.0, 1.0));
        drop(base);
        (self.feet() - start).length()
    }

    /// Applies combat tunables (attack buffering, dash i-frames).
    pub fn set_combat_params(&mut self, attack_buffer: f32, dash_iframes: bool) {
        self.controller.params.attack_buffer = attack_buffer;
        self.controller.params.dash_iframes = dash_iframes;
    }

    /// Assist option: factor on the player's own timing windows.
    pub fn set_timing(&mut self, timing: f32) {
        self.controller.params.timing = timing;
    }

    /// A hazard that costs nothing (assist option): thrown back and safe for a moment like any
    /// hit, without losing HP. False if it didn't land.
    pub fn shoved(&mut self, from_x: f32, knock: f32) -> bool {
        let mut vel = lv(self.base().get_velocity());
        let my_x = self.feet().x;
        if !self.controller.hurt_scaled(from_x, my_x, &mut vel, knock) {
            return false;
        }
        self.base_mut().set_velocity(gv(vel));
        true
    }

    /// Drops straight to 0 HP (test hook / instant-death hazards).
    pub fn kill_now(&mut self) {
        self.hp = 0;
        self.controller.kill();
    }

    /// Full respawn at the spawn point (after a full death).
    pub fn respawn_at_spawn(&mut self) {
        self.controller.revive();
        self.downed = false;
        self.hp = self.max_hp;
        let spawn = gv(self.spawn);
        let mut base = self.base_mut();
        base.set_global_position(spawn);
        base.set_velocity(Vector2::ZERO);
    }

    /// Back on your feet where you lie (revived by a teammate).
    pub fn revive_in_place(&mut self, hp: i32) {
        self.controller.revive();
        self.downed = false;
        self.hp = hp.clamp(1, self.max_hp);
    }

    pub fn set_stats(&mut self, max_hp: i32, speed_pct: i32, level: u16) {
        let was_full = self.hp >= self.max_hp;
        self.max_hp = max_hp.max(1);
        if was_full || self.hp > self.max_hp {
            self.hp = self.max_hp;
        }
        self.level = level;
        self.controller.speed_mul = (1.0 + speed_pct as f32 / 100.0).clamp(0.5, 2.0);
    }

    /// Applies derived combat stats: HP pool, run speed, dash cooldown and weapon timing/reach.
    pub fn apply_combat(&mut self, p: &CombatProfile, level: u16) {
        let speed_pct = ((p.speed_mul - 1.0) * 100.0).round() as i32;
        self.set_stats(p.max_hp, speed_pct, level);
        let params = &mut self.controller.params;
        params.dash_cooldown = p.dash_cooldown;
        params.attack_cooldown = p.weapon.cooldown;
        params.attack_time = p.attack_time;
        params.attack_active = p.attack_time * 0.46;
        params.attack_reach = p.weapon.reach;
    }

    pub fn feet(&self) -> V2 {
        lv(self.base().get_global_position())
    }

    /// Moves the avatar (e.g. back to spawn after falling out of the level).
    pub fn teleport(&mut self, feet: V2) {
        let mut base = self.base_mut();
        base.set_global_position(gv(feet));
        base.set_velocity(Vector2::ZERO);
    }

    /// Hitbox of the swing in progress, if it is active this tick.
    pub fn attack_box(&self) -> Option<Rect> {
        self.controller.attack_hitbox(self.feet()).map(|(r, _)| r)
    }

    pub fn hurtbox(&self) -> Rect {
        Rect::from_feet(self.feet(), HURTBOX.x, HURTBOX.y)
    }

    pub fn alive(&self) -> bool {
        !self.controller.dead
    }

    /// Reeled in by a hook: a short forced pull toward `src` (stops a body's length away).
    pub fn reel_toward(&mut self, src: V2) {
        let feet = self.feet();
        let d = src.x - feet.x;
        let dist = (d.abs() - 22.0).max(0.0);
        if dist <= 0.0 {
            return;
        }
        let speed = 300.0;
        let secs = (dist / speed).min(0.45);
        self.controller
            .reel(V2::new(d.signum() * speed, -40.0), secs);
    }

    /// Off the ground (jumping, falling, riding a current).
    pub fn airborne(&self) -> bool {
        !self.contacts.on_floor
    }

    /// Air currents acting on the player (Galewell wind, a boss's inhale).
    pub fn set_air(&mut self, air: crate::logic::wind::AirCurrent) {
        self.controller.air = air;
    }

    /// Water around the player (the Slackwater's tides, a boss's flood).
    pub fn set_water(&mut self, water: crate::logic::tide::Water) {
        self.controller.water = water;
    }

    /// How heavy the place makes the player (hollows; 1 = as ever), and how much of the excess the
    /// Loose Thread takes off (%).
    pub fn set_weight(&mut self, place: f32, ward_pct: i32) {
        self.controller.set_weight(place, ward_pct);
    }

    /// Carried by deep water right now.
    pub fn swimming(&self) -> bool {
        self.controller.swimming(self.contacts)
    }

    pub fn tick(&mut self, dt: f32, input: &MoveInput, enemies: &[(EntityId, Rect)]) -> TickOut {
        let mut out = TickOut::default();
        self.flash_t = (self.flash_t - dt).max(0.0);
        if let Some(m) = &mut self.flash_mat {
            if self.flash_t > 0.0 {
                set_flash(m, 0.85, Color::WHITE);
            } else if self.controller.charged() {
                // Heavy swing ready: a warm pulse until released.
                let beat = (self.blink_t * 14.0).sin().abs();
                // (A full draw is held through most of a fight: only a shimmer over the pose.)
                let pulse = if self.controller.drawn {
                    0.05 + 0.1 * beat
                } else {
                    0.25 + 0.2 * beat
                };
                let warm = Color::from_rgba8(255, 210, 120, 255);
                if super::prefs::no_fast_blinks() {
                    super::fx::set_tint(m, 0.25, warm);
                } else {
                    set_flash(m, pulse, warm);
                }
            } else if let Some(tint) = self.status_tint {
                let pulse = 0.18 + 0.12 * (self.blink_t * 6.0).sin().abs();
                if super::prefs::flash_scale() <= 0.0 {
                    super::fx::set_tint(m, 0.2, tint);
                } else {
                    set_flash(m, pulse, tint);
                }
            } else {
                set_flash(m, 0.0, Color::WHITE);
            }
        }
        if self.frozen {
            // Hit-stop: hold pose and momentum; nothing advances.
            out.anim = self.controller.anim(self.contacts, self.velocity());
            return out;
        }

        let was_on_floor = self.contacts.on_floor;
        let vel = lv(self.base().get_velocity());
        let fall_speed = vel.y;
        let (mut vel, events) = self.controller.step(dt, input, self.contacts, vel);
        out.events = events;

        // Melee hits. (Shots in flight can be struck for longer with the timing option.)
        let feet = self.feet();
        let blade = self.controller.attack_hitbox(feet);
        if let Some((strike, dir)) = self.controller.strike_hitbox(feet) {
            let swing = self.controller.swing_id();
            let mut landed = false;
            for (id, hurt) in enemies {
                let hitbox = if id.0 >= super::projectiles::PROJ_ENTITY_BASE {
                    strike
                } else if let Some((r, _)) = blade {
                    r
                } else {
                    continue;
                };
                if hitbox.intersects(hurt) && self.swing_hits.insert((swing, *id)) {
                    out.hits.push((*id, dir));
                    landed = true;
                }
            }
            if landed {
                self.controller.on_hit_landed(dir, &mut vel);
            }
        } else if !self.swing_hits.is_empty() {
            self.swing_hits.clear();
        }

        if let Some(speed) = self.fly {
            let y = f32::from(i8::from(input.down) - i8::from(input.up || input.jump_held));
            vel = V2::new(input.x, y) * speed;
        }
        let fly = self.fly.is_some();
        let mut base = self.base_mut();
        base.set_velocity(gv(vel));
        if fly {
            let to = base.get_global_position() + gv(vel) * dt;
            base.set_global_position(to);
        } else {
            base.move_and_slide();
        }
        let on_floor = !fly && base.is_on_floor();
        let wall = if !fly && base.is_on_wall() {
            let n = base.get_wall_normal();
            if n.x > 0.0 { -1 } else { 1 }
        } else {
            0
        };
        let vel_after = lv(base.get_velocity());
        drop(base);
        self.contacts = Contacts { on_floor, wall };
        if on_floor && !was_on_floor && !self.controller.dead {
            out.landed = Some(fall_speed.max(0.0));
        }

        // Visuals.
        let mut anim = if self.downed {
            AnimState::Downed
        } else {
            self.controller.anim(self.contacts, vel_after)
        };
        if self.pose.is_some() {
            self.pose_t -= dt;
            if self.pose_t <= 0.0 {
                self.pose = None;
            }
        }
        match (anim, self.pose) {
            (AnimState::Idle, Some(p)) => anim = p,
            (_, Some(_)) => self.pose = None,
            _ => {}
        }
        let (feet_now, face_now) = (self.feet(), self.controller.facing);
        if let Some(c) = &mut self.companion {
            c.bind_mut().update(feet_now, face_now, anim, dt);
        }
        out.anim = anim;
        out.wall_sliding = anim == AnimState::WallSlide;
        let facing = self.controller.facing;
        self.blink_t += dt;
        let blink = self.controller.is_recovering();
        // Just hurt: the sprite blinks; with the calm picture, Flashes at 0 or Limit flashing it is
        // half see-through instead.
        let calm = super::prefs::no_fast_blinks();
        let visible = calm || !blink || (self.blink_t * 20.0) as i32 % 2 == 0;
        let ghost = if calm && blink { 0.55 } else { 1.0 };
        let (aim, swing) = (self.aim, self.swing_shown());
        if let Some(rig) = &mut self.rig {
            let mut r = rig.bind_mut();
            if out.events.attack.is_some() {
                r.swing(swing);
            }
            r.set_anim(anim);
            r.set_air(!on_floor);
            if !out.hits.is_empty() {
                r.strike();
            }
            r.set_aim(aim);
            r.set_facing(facing);
            r.outline = super::prefs::outline_me();
            r.advance(dt);
            drop(r);
            rig.set_visible(visible);
            if rig.get_modulate().a != ghost {
                rig.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, ghost));
            }
        }
        out
    }

    /// Applies contact damage from a source at `from_x`. Returns the damage taken, or `None`
    /// if it didn't land (i-frames, dash, already down). At 0 HP the character stops being
    /// controllable; the caller decides between downed and dead (`logic::coop::Vitals`).
    pub fn take_damage(&mut self, amount: i32, defense: i32, from_x: f32) -> Option<i32> {
        self.take_damage_knock(amount, defense, from_x, 1.0)
    }

    /// [`Self::take_damage`] with a knockback multiplier (heavy hits, charges).
    pub fn take_damage_knock(
        &mut self,
        amount: i32,
        defense: i32,
        from_x: f32,
        knock: f32,
    ) -> Option<i32> {
        let mut vel = lv(self.base().get_velocity());
        let my_x = self.feet().x;
        if !self.controller.hurt_scaled(from_x, my_x, &mut vel, knock) {
            return None;
        }
        let dealt = (amount - defense / 2).max(1);
        self.hp -= dealt;
        if self.hp <= 0 {
            self.hp = 0;
            self.controller.kill();
        }
        self.base_mut().set_velocity(gv(vel));
        self.flash(0.1);
        Some(dealt)
    }

    /// A blow of a friendly duel: thrown back like by any other, but no health lost.
    pub fn duel_hurt(&mut self, from_x: f32, knock: f32, safe: f32) {
        let mut vel = lv(self.base().get_velocity());
        let my_x = self.feet().x;
        self.controller
            .duel_hurt(from_x, my_x, &mut vel, knock, safe);
        self.base_mut().set_velocity(gv(vel));
        self.flash(0.1);
    }

    pub fn state(&self) -> PlayerState {
        let anim = self
            .controller
            .anim(self.contacts, lv(self.base().get_velocity()));
        PlayerState {
            pos: self.feet().arr(),
            vel: lv(self.base().get_velocity()).arr(),
            facing: self.controller.facing,
            anim: if self.downed {
                AnimState::Downed
            } else if self.controller.dead {
                AnimState::Dead
            } else if anim == AnimState::Idle {
                self.pose.unwrap_or(anim)
            } else {
                anim
            },
            hp: self.hp,
            max_hp: self.max_hp,
            level: self.level,
            status: self.status_mask,
            total_level: self.total_level,
            aura: self.aura,
            kindle: self.kindle_pct,
            aim: self.aim,
            glow: self.glow,
            // (From where we stand, so it can't get lost on the way.)
            wisp: self.wisp.map(|w| {
                let d = w - self.feet();
                [d.x, d.y].map(|v| v.clamp(-2000.0, 2000.0) as i16)
            }),
            // (Being spared and luring foes are the session's to say.)
            flags: if self.airborne() { state_flags::AIR } else { 0 },
        }
    }
}
