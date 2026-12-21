//! `EnemyNode`: a world enemy. Simulated (AI + physics) only on the world's authority client;
//! a replicated puppet everywhere else.
//!
//! HP changes arrive reliably (`HitResolved`) and are applied immediately; the latest-wins
//! snapshots also carry HP, but are ignored for a short window after a reliable update so a
//! stale snapshot can't roll the bar back.

use coop_protocol::{AnimState, EntityId, EntityState};
use godot::classes::{
    CharacterBody2D, CollisionShape2D, Node2D, Polygon2D, RectangleShape2D, ShaderMaterial,
};
use godot::prelude::*;

use super::fx::{flash_material, inherit_material, set_flash};
use super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite, enemy_sheet_key};
use super::{gv, layers, lv, rect_points};
use crate::logic::enemy_ai::{CRAWLER, EnemyAttackParams, EnemyBrain, HitResult, enemy_kind};
use crate::logic::feel::HitStop;
use crate::logic::interp::InterpBuffer;
use crate::logic::math::{Rect, V2};

const GRAVITY: f32 = 900.0;
/// After a reliable HP update, snapshot HP is ignored for this long (seconds).
const HP_LOCK: f64 = 0.4;
const BODY_COLOR: Color = Color::from_rgba8(150, 60, 70, 255);

/// What happened during one enemy tick / state application.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EnemyTick {
    pub respawned: bool,
    pub attack_started: bool,
    pub died: bool,
}

#[derive(GodotClass)]
#[class(base = CharacterBody2D, init)]
pub struct EnemyNode {
    base: Base<CharacterBody2D>,
    pub id: EntityId,
    #[init(val = EnemyBrain::new(&CRAWLER, V2::ZERO))]
    brain: EnemyBrain,
    interp: InterpBuffer,
    wall: i8,
    visual: Option<Gd<Node2D>>,
    flash_mat: Option<Gd<ShaderMaterial>>,
    bar_root: Option<Gd<Node2D>>,
    bar_fill: Option<Gd<Polygon2D>>,
    /// Sprite-sheet visual from `enemies.json` (placeholder shapes if missing).
    sprite: Option<SheetSprite>,
    /// Set while following snapshots (non-authority).
    puppet_mode: bool,
    knockback: V2,
    stop: HitStop,
    hp_lock_until: f64,
    /// Puppet: animation from the latest snapshot.
    snap_anim: AnimState,
    /// Remaining telegraph flash (seconds).
    telegraph_t: f32,
    bar_t: f32,
}

#[godot_api]
impl EnemyNode {
    #[func]
    pub fn get_hp(&self) -> i32 {
        self.brain.hp
    }
}

impl EnemyNode {
    pub fn setup(&mut self, id: EntityId, kind: u16, home: V2) {
        self.id = id;
        self.brain = EnemyBrain::new(enemy_kind(kind), home);
        let size = self.brain.kind.size;

        let mut shape = RectangleShape2D::new_gd();
        shape.set_size(gv(size));
        let mut col = CollisionShape2D::new_alloc();
        col.set_shape(&shape);
        col.set_position(Vector2::new(0.0, -size.y / 2.0));

        let mut visual = Node2D::new_alloc();
        self.sprite =
            enemy_sheet_key(kind).and_then(|key| SheetSprite::new(ENEMIES_MANIFEST, key, "idle"));
        if let Some(s) = &self.sprite {
            visual.add_child(&s.sprite);
        }
        // Placeholder body (no sheet): a squat blob with an eye.
        let mut body = Polygon2D::new_alloc();
        body.set_polygon(&rect_points([-size.x / 2.0, -size.y, size.x, size.y]));
        body.set_color(BODY_COLOR);
        let mut eye = Polygon2D::new_alloc();
        eye.set_polygon(&rect_points([size.x / 2.0 - 6.0, -size.y + 3.0, 3.0, 3.0]));
        eye.set_color(Color::from_rgba8(250, 230, 120, 255));
        if self.sprite.is_none() {
            visual.add_child(&body);
            visual.add_child(&eye);
        } else {
            body.queue_free();
            eye.queue_free();
        }
        // One flash material for the whole visual (sprite or placeholder parts).
        let mat = flash_material();
        visual.set_material(&mat);
        inherit_material(&visual.clone().upcast());

        // Health bar, shown for a few seconds after taking damage.
        let w = size.x + 4.0;
        let mut bar_root = Node2D::new_alloc();
        bar_root.set_position(Vector2::new(-w / 2.0, -size.y - 7.0));
        let mut back = Polygon2D::new_alloc();
        back.set_polygon(&rect_points([-1.0, -1.0, w + 2.0, 4.0]));
        back.set_color(Color::from_rgba8(15, 10, 20, 220));
        let mut fill = Polygon2D::new_alloc();
        fill.set_polygon(&rect_points([0.0, 0.0, w, 2.0]));
        fill.set_color(Color::from_rgba8(230, 70, 70, 255));
        bar_root.add_child(&back);
        bar_root.add_child(&fill);
        bar_root.set_visible(false);

        let mut base = self.base_mut();
        base.set_collision_layer(layers::ENEMIES);
        base.set_collision_mask(layers::WORLD);
        base.add_child(&col);
        base.add_child(&visual);
        base.add_child(&bar_root);
        base.set_global_position(gv(home));
        drop(base);
        self.visual = Some(visual);
        self.flash_mat = Some(mat);
        self.bar_root = Some(bar_root);
        self.bar_fill = Some(fill);
    }

    pub fn set_attack_params(&mut self, p: EnemyAttackParams) {
        self.brain.attack_params = p;
    }

    pub fn alive(&self) -> bool {
        self.brain.alive()
    }

    pub fn hp(&self) -> i32 {
        self.brain.hp
    }

    pub fn max_hp(&self) -> i32 {
        self.brain.max_hp
    }

    pub fn base_max_hp(&self) -> i32 {
        self.brain.kind.max_hp
    }

    pub fn aggro(&self) -> bool {
        self.brain.aggro
    }

    pub fn feet(&self) -> V2 {
        lv(self.base().get_global_position())
    }

    pub fn center(&self) -> V2 {
        self.feet() - V2::new(0.0, self.brain.kind.size.y / 2.0)
    }

    pub fn body_color(&self) -> Color {
        BODY_COLOR
    }

    pub fn hurtbox(&self) -> Rect {
        let s = self.brain.kind.size;
        Rect::from_feet(self.feet(), s.x, s.y)
    }

    /// Unscaled contact damage (callers scale it for the player count).
    pub fn contact_damage(&self) -> i32 {
        self.brain.kind.contact_damage
    }

    pub fn xp(&self) -> u32 {
        self.brain.kind.xp
    }

    pub fn kind_level(&self) -> u16 {
        self.brain.kind.level
    }

    /// Authority: changes max HP (player-count scaling), keeping the HP fraction.
    pub fn rescale(&mut self, new_max: i32) {
        self.brain.rescale(new_max);
        self.refresh_bar();
    }

    /// Puppet: max HP used for the health bar (HP itself comes from the authority).
    pub fn set_display_max(&mut self, max: i32) {
        self.brain.max_hp = max.max(1);
        self.refresh_bar();
    }

    /// Authority only: apply a hit.
    pub fn take_hit(&mut self, damage: i32, knockback: V2) -> HitResult {
        let r = self.brain.take_hit(damage);
        if r != HitResult::Ignored {
            self.knockback = knockback;
            self.bar_t = 3.0;
            self.refresh_bar();
        }
        r
    }

    /// Any client: the authority's verdict on a hit (reliable). Returns true if it died now.
    pub fn apply_resolved(&mut self, now: f64, hp: i32, max_hp: i32, killed: bool) -> bool {
        let was_alive = self.brain.alive();
        self.hp_lock_until = now + HP_LOCK;
        self.brain.max_hp = max_hp.max(1);
        if killed || hp <= 0 {
            self.brain.mark_dead();
        } else {
            self.brain.hp = hp;
        }
        self.bar_t = 3.0;
        self.refresh_bar();
        was_alive && !self.brain.alive()
    }

    /// Any client: instant local feedback.
    pub fn flash(&mut self) {
        self.brain.flash();
    }

    /// Hit-stop: hold this enemy for `secs` (simulation on the authority, display elsewhere).
    pub fn freeze(&mut self, secs: f32) {
        self.stop.add(secs);
    }

    /// Puppet: show the attack telegraph (from `EnemyAttack`).
    pub fn telegraph(&mut self, secs: f32) {
        self.telegraph_t = secs;
    }

    /// Authority: AI + physics.
    pub fn simulate(&mut self, dt: f32, targets: &[V2]) -> EnemyTick {
        let mut out = EnemyTick::default();
        self.puppet_mode = false;
        if self.stop.tick(dt) {
            self.brain.tick_cosmetic(dt);
            self.refresh_visual(dt);
            return out;
        }
        let pos = self.feet();
        let mut vel = lv(self.base().get_velocity());
        let (vx, respawned) = self.brain.tick(dt, pos, vel.x, self.wall, targets);
        if respawned {
            let home = gv(self.brain.home);
            self.base_mut().set_global_position(home);
            vel = V2::ZERO;
            out.respawned = true;
            self.bar_t = 0.0;
        }
        if std::mem::take(&mut self.brain.attack_started) {
            out.attack_started = true;
            self.telegraph_t = self.brain.attack_params.windup;
        }
        if self.brain.alive() {
            vel.x = vx;
            if self.knockback != V2::ZERO {
                vel = self.knockback;
                self.knockback = V2::ZERO;
            }
            vel.y = (vel.y + GRAVITY * dt).min(400.0);
            let mut base = self.base_mut();
            base.set_velocity(gv(vel));
            base.move_and_slide();
            let wall = if base.is_on_wall() {
                if base.get_wall_normal().x > 0.0 {
                    -1
                } else {
                    1
                }
            } else {
                0
            };
            drop(base);
            self.wall = wall;
        }
        self.refresh_visual(dt);
        out
    }

    /// Non-authority: follow replicated state.
    pub fn puppet(&mut self, now: f64, dt: f32) {
        self.brain.tick_puppet(dt);
        self.puppet_mode = true;
        if self.stop.tick(dt) {
            self.refresh_visual(dt);
            return;
        }
        if let Some(p) = self.interp.sample(now) {
            self.base_mut().set_global_position(gv(p));
        }
        self.refresh_visual(dt);
    }

    /// Applies an authority snapshot. Reports deaths/respawns seen through snapshots.
    pub fn apply_state(&mut self, now: f64, s: &EntityState) -> EnemyTick {
        let mut out = EnemyTick::default();
        let pos = V2::from_arr(s.pos);
        let was_dead = !self.brain.alive();
        if now >= self.hp_lock_until {
            if s.hp <= 0 {
                if !was_dead {
                    self.brain.mark_dead();
                    out.died = true;
                }
            } else {
                if was_dead {
                    out.respawned = true;
                    self.bar_t = 0.0;
                }
                self.brain.hp = s.hp;
            }
        }
        self.brain.facing = s.facing;
        self.snap_anim = s.anim;
        if out.respawned || self.interp.is_empty() {
            self.interp.reset(now, pos);
        } else {
            self.interp.push(now, pos, V2::from_arr(s.vel));
        }
        // Keep velocity so a future authority migration continues smoothly.
        self.base_mut()
            .set_velocity(Vector2::new(s.vel[0], s.vel[1]));
        self.refresh_bar();
        out
    }

    pub fn state(&self) -> EntityState {
        let vel = lv(self.base().get_velocity());
        EntityState {
            id: self.id,
            kind: self.brain.kind.id,
            pos: self.feet().arr(),
            vel: vel.arr(),
            facing: self.brain.facing,
            hp: self.brain.hp,
            anim: self.brain.anim(vel.x),
        }
    }

    /// Called when this client becomes the authority, so simulation starts from what we see:
    /// the displayed position, the last replicated velocity, HP and the respawn countdown.
    pub fn take_over(&mut self) {
        self.interp = InterpBuffer::default();
    }

    fn refresh_bar(&mut self) {
        let frac = (self.brain.hp as f32 / self.brain.max_hp.max(1) as f32).clamp(0.0, 1.0);
        let show = self.bar_t > 0.0 && self.brain.alive();
        if let Some(f) = &mut self.bar_fill {
            f.set_scale(Vector2::new(frac.max(0.001), 1.0));
        }
        if let Some(b) = &mut self.bar_root {
            b.set_visible(show);
        }
    }

    fn refresh_visual(&mut self, dt: f32) {
        self.telegraph_t = (self.telegraph_t - dt).max(0.0);
        if self.bar_t > 0.0 {
            self.bar_t -= dt;
            if self.bar_t <= 0.0 {
                self.refresh_bar();
            }
        }
        let vx = self.base().get_velocity().x;
        let state = if self.puppet_mode {
            self.snap_anim
        } else {
            self.brain.anim(vx)
        };
        if let Some(s) = &mut self.sprite {
            let want = super::sheet_sprite::enemy_anim(state);
            let anim = [want, "move", "walk", "idle"]
                .into_iter()
                .find(|a| s.has_anim(a))
                .unwrap_or("idle");
            s.play(anim);
            s.advance(dt);
        }
        let alive = self.brain.alive();
        let facing = f32::from(self.brain.facing);
        let flashing = self.brain.flashing();
        let telegraph = self.telegraph_t > 0.0;
        // Squash while winding up, stretch while lunging.
        let lunging = !telegraph
            && (self.brain.attacking()
                || self.snap_anim == AnimState::AttackSide && !self.stop.active());
        let (sx, sy) = if telegraph {
            (1.15, 0.85)
        } else if lunging {
            (1.2, 0.9)
        } else {
            (1.0, 1.0)
        };
        if let Some(v) = &mut self.visual {
            v.set_visible(alive);
            v.set_scale(Vector2::new(facing * sx, sy));
        }
        if let Some(m) = &mut self.flash_mat {
            if flashing {
                set_flash(m, 1.0, Color::WHITE);
            } else if telegraph {
                // Pulsing red warning.
                let pulse = 0.35 + 0.3 * (self.telegraph_t * 40.0).sin().abs();
                set_flash(m, pulse, Color::from_rgba8(255, 40, 40, 255));
            } else {
                set_flash(m, 0.0, Color::WHITE);
            }
        }
    }
}
