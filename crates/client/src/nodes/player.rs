//! `PlayerAvatar`: the locally controlled character (CharacterBody2D).
//!
//! The `Game` node drives it once per physics tick via [`PlayerAvatar::tick`]; movement and combat
//! rules live in [`crate::logic::movement`].

use std::collections::HashSet;

use coop_protocol::{AnimState, Appearance, EntityId, PlayerState};
use godot::builtin::Side;
use godot::classes::{Camera2D, CharacterBody2D, CollisionShape2D, RectangleShape2D};
use godot::prelude::*;

use super::appearance_rig::AppearanceRig;
use super::{gv, layers, lv};
use crate::logic::math::{Rect, V2};
use crate::logic::movement::{AttackDir, Contacts, Controller, MoveInput, StepEvents};
use crate::logic::stats::CombatProfile;

pub const HURTBOX: V2 = V2::new(10.0, 26.0);
const RESPAWN_DELAY: f32 = 2.0;

/// Result of one tick.
#[derive(Debug, Default)]
pub struct TickOut {
    pub events: StepEvents,
    /// Enemies newly hit by the current swing.
    pub hits: Vec<(EntityId, AttackDir)>,
    pub respawned: bool,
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
    pub level: u16,
    pub spawn: V2,
    respawn_t: f32,
    blink_t: f32,
}

#[godot_api]
impl PlayerAvatar {
    #[func]
    pub fn get_hp(&self) -> i32 {
        self.hp
    }
}

impl PlayerAvatar {
    /// Builds collision + rig + camera. Call once after creation.
    pub fn setup(&mut self, spawn: V2, appearance: &Appearance, limits: V2) {
        self.spawn = spawn;
        let mut shape = RectangleShape2D::new_gd();
        shape.set_size(Vector2::new(HURTBOX.x, HURTBOX.y));
        let mut col = CollisionShape2D::new_alloc();
        col.set_shape(&shape);
        col.set_position(Vector2::new(0.0, -HURTBOX.y / 2.0));

        let mut rig = AppearanceRig::new_alloc();
        rig.bind_mut().set_appearance(appearance);

        let mut cam = Camera2D::new_alloc();
        cam.set_position(Vector2::new(0.0, -24.0));
        cam.set_position_smoothing_enabled(true);
        cam.set_position_smoothing_speed(10.0);
        cam.set_limit(Side::LEFT, 0);
        cam.set_limit(Side::TOP, 0);
        cam.set_limit(Side::RIGHT, limits.x as i32);
        cam.set_limit(Side::BOTTOM, limits.y as i32);

        let mut base = self.base_mut();
        base.set_collision_layer(layers::PLAYERS);
        base.set_collision_mask(layers::WORLD);
        base.set_floor_snap_length(4.0);
        base.add_child(&col);
        base.add_child(&rig);
        base.add_child(&cam);
        base.set_global_position(gv(spawn));
        drop(base);
        self.rig = Some(rig);
    }

    pub fn set_appearance(&mut self, appearance: &Appearance) {
        if let Some(rig) = &mut self.rig {
            rig.bind_mut().set_appearance(appearance);
        }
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

    pub fn tick(&mut self, dt: f32, input: &MoveInput, enemies: &[(EntityId, Rect)]) -> TickOut {
        let mut out = TickOut::default();

        if self.controller.dead {
            self.respawn_t -= dt;
            if self.respawn_t <= 0.0 {
                self.controller.revive();
                self.hp = self.max_hp;
                let spawn = gv(self.spawn);
                self.base_mut().set_global_position(spawn);
                self.base_mut().set_velocity(Vector2::ZERO);
                out.respawned = true;
            }
        }

        let vel = lv(self.base().get_velocity());
        let (mut vel, events) = self.controller.step(dt, input, self.contacts, vel);
        out.events = events;

        // Melee hits.
        let feet = self.feet();
        if let Some((hitbox, dir)) = self.controller.attack_hitbox(feet) {
            let swing = self.controller.swing_id();
            let mut landed = false;
            for (id, hurt) in enemies {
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

        let mut base = self.base_mut();
        base.set_velocity(gv(vel));
        base.move_and_slide();
        let on_floor = base.is_on_floor();
        let wall = if base.is_on_wall() {
            let n = base.get_wall_normal();
            if n.x > 0.0 { -1 } else { 1 }
        } else {
            0
        };
        let vel_after = lv(base.get_velocity());
        drop(base);
        self.contacts = Contacts { on_floor, wall };

        // Visuals.
        let anim = self.controller.anim(self.contacts, vel_after);
        let facing = self.controller.facing;
        self.blink_t += dt;
        let blink = self.controller.is_invulnerable() && !self.controller.dead;
        let visible = !blink || (self.blink_t * 20.0) as i32 % 2 == 0;
        if let Some(rig) = &mut self.rig {
            let mut r = rig.bind_mut();
            r.set_anim(anim);
            r.set_facing(facing);
            r.advance(dt);
            drop(r);
            rig.set_visible(visible);
        }
        out
    }

    /// Applies contact damage from a source at `from_x`. Returns true if it landed.
    pub fn take_damage(&mut self, amount: i32, defense: i32, from_x: f32) -> bool {
        let mut vel = lv(self.base().get_velocity());
        let my_x = self.feet().x;
        if !self.controller.hurt(from_x, my_x, &mut vel) {
            return false;
        }
        self.hp -= (amount - defense / 2).max(1);
        if self.hp <= 0 {
            self.hp = 0;
            self.controller.kill();
            self.respawn_t = RESPAWN_DELAY;
        }
        self.base_mut().set_velocity(gv(vel));
        true
    }

    pub fn state(&self) -> PlayerState {
        let anim = self
            .controller
            .anim(self.contacts, lv(self.base().get_velocity()));
        PlayerState {
            pos: self.feet().arr(),
            vel: lv(self.base().get_velocity()).arr(),
            facing: self.controller.facing,
            anim: if self.controller.dead {
                AnimState::Dead
            } else {
                anim
            },
            hp: self.hp,
            max_hp: self.max_hp,
            level: self.level,
        }
    }
}
