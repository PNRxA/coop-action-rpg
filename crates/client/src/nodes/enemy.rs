//! `EnemyNode`: a world enemy. Simulated (AI + physics) only on the world's authority client;
//! a replicated puppet everywhere else.

use coop_protocol::{EntityId, EntityState};
use godot::classes::{CharacterBody2D, CollisionShape2D, Node2D, Polygon2D, RectangleShape2D};
use godot::prelude::*;

use super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite, enemy_sheet_key};
use super::{gv, layers, lv, rect_points};
use crate::logic::enemy_ai::{CRAWLER, EnemyBrain, HitResult, enemy_kind};
use crate::logic::interp::InterpBuffer;
use crate::logic::math::{Rect, V2};

const GRAVITY: f32 = 900.0;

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
    /// Sprite-sheet visual from `enemies.json` (placeholder shapes if missing).
    sprite: Option<SheetSprite>,
    knockback: V2,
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
        body.set_color(Color::from_rgba8(150, 60, 70, 255));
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

        let mut base = self.base_mut();
        base.set_collision_layer(layers::ENEMIES);
        base.set_collision_mask(layers::WORLD);
        base.add_child(&col);
        base.add_child(&visual);
        base.set_global_position(gv(home));
        drop(base);
        self.visual = Some(visual);
    }

    pub fn alive(&self) -> bool {
        self.brain.alive()
    }

    pub fn feet(&self) -> V2 {
        lv(self.base().get_global_position())
    }

    pub fn hurtbox(&self) -> Rect {
        let s = self.brain.kind.size;
        Rect::from_feet(self.feet(), s.x, s.y)
    }

    pub fn contact_damage(&self) -> i32 {
        self.brain.kind.contact_damage
    }

    pub fn xp(&self) -> u32 {
        self.brain.kind.xp
    }

    pub fn kind_level(&self) -> u16 {
        self.brain.kind.level
    }

    /// Authority only: apply a hit.
    pub fn take_hit(&mut self, damage: i32, knockback: V2) -> HitResult {
        let r = self.brain.take_hit(damage);
        if r != HitResult::Ignored {
            self.knockback = knockback;
        }
        r
    }

    /// Any client: instant local feedback.
    pub fn flash(&mut self) {
        self.brain.flash();
    }

    /// Authority: AI + physics.
    pub fn simulate(&mut self, dt: f32, targets: &[V2]) {
        let pos = self.feet();
        let mut vel = lv(self.base().get_velocity());
        let (vx, respawned) = self.brain.tick(dt, pos, vel.x, self.wall, targets);
        if respawned {
            let home = gv(self.brain.home);
            self.base_mut().set_global_position(home);
            vel = V2::ZERO;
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
    }

    /// Non-authority: follow replicated state.
    pub fn puppet(&mut self, now: f64, dt: f32) {
        self.brain.tick_cosmetic(dt);
        if let Some(p) = self.interp.sample(now) {
            self.base_mut().set_global_position(gv(p));
        }
        self.refresh_visual(dt);
    }

    pub fn apply_state(&mut self, now: f64, s: &EntityState) {
        let pos = V2::from_arr(s.pos);
        let was_dead = !self.brain.alive();
        self.brain.hp = s.hp;
        self.brain.facing = s.facing;
        if was_dead && s.hp > 0 || self.interp.is_empty() {
            self.interp.reset(now, pos);
        } else {
            self.interp.push(now, pos, V2::from_arr(s.vel));
        }
        // Keep velocity so a future authority migration continues smoothly.
        self.base_mut()
            .set_velocity(Vector2::new(s.vel[0], s.vel[1]));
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

    /// Called when this client becomes the authority, so simulation starts from what we see.
    pub fn take_over(&mut self) {
        self.interp = InterpBuffer::default();
    }

    fn refresh_visual(&mut self, dt: f32) {
        let vx = self.base().get_velocity().x;
        if let Some(s) = &mut self.sprite {
            let want = super::sheet_sprite::enemy_anim(self.brain.anim(vx));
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
        if let Some(v) = &mut self.visual {
            v.set_visible(alive);
            v.set_scale(Vector2::new(facing, 1.0));
            v.set_modulate(if flashing {
                Color::from_rgba(3.0, 3.0, 3.0, 1.0)
            } else {
                Color::WHITE
            });
        }
    }
}
