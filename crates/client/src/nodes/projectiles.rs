//! Enemy projectiles in the current zone: flight (`logic::projectile`), visuals and the
//! telegraph markers of delayed ones (falling shards, volatile-elite blasts).
//!
//! Every client runs the same flights from the authority's `ProjectileFired`; a projectile is
//! identified by `(sender, seq)`. The game glue (`game/encounter.rs`) checks the local player
//! against hostile ones, lets slashes strike them down, and sends `ProjectileGone`.

use std::collections::BTreeMap;

use coop_protocol::{EntityId, PlayerId};
use godot::classes::{Node2D, Polygon2D};
use godot::prelude::*;

use super::gv;
use super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};
use crate::logic::enemy_ai::pose::Clip;
use crate::logic::enemy_ai::projectile_def;
use crate::logic::level::Level;
use crate::logic::math::{Rect, V2};
use crate::logic::projectile::{Projectile, Step};

/// Projectiles show up in the player's hit list with ids at and above this (so slashes,
/// recoil and pogo work on them exactly like on enemies).
pub const PROJ_ENTITY_BASE: u32 = 0xF000_0000;

pub type ShotKey = (PlayerId, u32);

pub struct Shot {
    pub p: Projectile,
    /// Enemy that fired it (damage source for `PlayerHurt`).
    pub owner: EntityId,
    pub handle: u32,
    /// Already hurt the local player (piercing waves hit each player once).
    pub hit_me: bool,
    /// Friendly (deflected) shots: enemies already hit.
    pub hit_enemies: Vec<EntityId>,
    /// Deflected by the local player (only its client applies the hits).
    pub mine: bool,
    node: Gd<Node2D>,
    sprite: Option<SheetSprite>,
    marker: Option<Gd<Polygon2D>>,
}

pub struct ProjectileLayer {
    root: Gd<Node2D>,
    shots: BTreeMap<ShotKey, Shot>,
    next_handle: u32,
}

fn circle(r: f32, color: Color, n: usize) -> Gd<Polygon2D> {
    let mut p = Polygon2D::new_alloc();
    let pts: PackedVector2Array = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Vector2::new(a.cos() * r, a.sin() * r)
        })
        .collect();
    p.set_polygon(&pts);
    p.set_color(color);
    p
}

impl ProjectileLayer {
    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("Projectiles");
        root.set_z_index(5);
        // Projectiles and their landing marks are emissive: they read in the dark.
        root.set_material(&super::lighting::unshaded_material());
        parent.add_child(&root);
        Self {
            root,
            shots: BTreeMap::new(),
            next_handle: 1,
        }
    }

    /// Flying shots for the lighting rig: (centre, friendly).
    pub fn glows(&self) -> impl Iterator<Item = (V2, bool)> + '_ {
        self.shots
            .values()
            .filter(|s| s.p.delay <= 0.0)
            .map(|s| (s.p.pos, s.p.friendly))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Shot> {
        self.shots.values()
    }

    pub fn len(&self) -> usize {
        self.shots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shots.is_empty()
    }

    pub fn get(&self, key: &ShotKey) -> Option<&Shot> {
        self.shots.get(key)
    }

    pub fn get_mut(&mut self, key: &ShotKey) -> Option<&mut Shot> {
        self.shots.get_mut(key)
    }

    pub fn keys(&self) -> Vec<ShotKey> {
        self.shots.keys().copied().collect()
    }

    /// Starts a projectile. `damage` already scaled (level, elite); `level` places telegraph
    /// markers on the floor below delayed shots.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        key: ShotKey,
        owner: EntityId,
        kind: u8,
        pos: V2,
        vel: V2,
        delay: f32,
        damage: i32,
        level: &Level,
    ) -> bool {
        let friendly = kind & crate::logic::projectile::FRIENDLY_BIT != 0;
        let Some(def) = projectile_def(kind & !crate::logic::projectile::FRIENDLY_BIT) else {
            return false;
        };
        if self.shots.contains_key(&key) {
            return false;
        }
        let mut p = Projectile::new(def, pos, vel, delay);
        p.damage = damage;
        p.friendly = friendly;
        let mut node = Node2D::new_alloc();
        node.set_position(gv(pos));
        let mut sprite = def.sprite.as_deref().and_then(|key| {
            let anim = if def.ground { "shockwave" } else { "fly" };
            let mut s = SheetSprite::new(ENEMIES_MANIFEST, key, anim)?;
            // A one-shot sheet (a ring, a gust) may name its only row anything.
            if !s.has_anim(anim)
                && let Some(only) = s.def.animations.keys().next().cloned()
            {
                s.play(&only);
            }
            Some(s)
        });
        if let Some(s) = &mut sprite {
            if def.ground {
                // It travels longer than its row: keep it moving.
                let last = s
                    .def
                    .animations
                    .get("shockwave")
                    .map_or(0, |a| a.frames.max(1) - 1);
                s.play_clip("shockwave", Clip::Loop(0, last));
                // Bottom-centre on the floor; face the travel direction.
                s.sprite
                    .set_scale(Vector2::new(if vel.x < 0.0 { -0.6 } else { 0.6 }, 0.85));
                s.sprite.set_modulate(Color::from_rgba(1.5, 1.2, 1.0, 1.0));
            }
            if def.key == "shard" {
                s.sprite.set_modulate(Color::from_rgba8(150, 230, 255, 255));
                s.sprite.set_scale(Vector2::new(0.9, 1.3));
            }
            if friendly {
                s.sprite.set_modulate(Color::from_rgba8(170, 255, 200, 255));
            }
            node.add_child(&s.sprite);
        } else if def.key == "blast" || def.key == "slam" {
            // Area hits: a ring (the fuse is the telegraph).
            let r = def.size[0] / 2.0;
            let mut c = circle(r, Color::from_rgba8(255, 120, 70, 70), 24);
            if def.ground {
                c.set_scale(Vector2::new(1.0, def.size[1] / def.size[0]));
                c.set_position(Vector2::new(0.0, -def.size[1] / 2.0));
            }
            node.add_child(&c);
        } else if matches!(def.key.as_str(), "salt_puff" | "knell_ring" | "ink_cloud") {
            // Soft areas (the puff has no sheet; the others if theirs is missing).
            let color = match def.key.as_str() {
                "salt_puff" => Color::from_rgba8(255, 246, 222, 130),
                "knell_ring" => Color::from_rgba8(230, 255, 128, 90),
                _ => Color::from_rgba8(85, 52, 118, 170),
            };
            let mut c = circle(def.size[0] / 2.0, color, 20);
            c.set_scale(Vector2::new(1.0, def.size[1] / def.size[0]));
            node.add_child(&c);
        } else {
            let c = circle(def.size[0] / 2.0, Color::from_rgba8(230, 120, 200, 255), 10);
            node.add_child(&c);
        }
        // Delayed shots from above: a pulsing marker on the floor where they will land.
        let mut marker = None;
        if delay > 0.0 && !def.ground {
            let ground = level.ground_below(pos).unwrap_or(pos.y + 120.0);
            let mut m = Polygon2D::new_alloc();
            let w = def.size[0].max(14.0);
            m.set_polygon(
                &[
                    Vector2::new(-w, 0.0),
                    Vector2::new(w, 0.0),
                    Vector2::new(w * 0.6, -4.0),
                    Vector2::new(-w * 0.6, -4.0),
                ]
                .into_iter()
                .collect::<PackedVector2Array>(),
            );
            m.set_color(Color::from_rgba8(255, 80, 60, 200));
            m.set_use_parent_material(true);
            m.set_position(Vector2::new(pos.x, ground));
            self.root.add_child(&m);
            marker = Some(m);
        }
        node.set_use_parent_material(true);
        super::fx::inherit_material(&node.clone().upcast());
        self.root.add_child(&node);
        let handle = self.next_handle;
        self.next_handle = (self.next_handle + 1) % 0x0FFF_FFFF;
        self.shots.insert(
            key,
            Shot {
                p,
                owner,
                handle,
                hit_me: false,
                hit_enemies: Vec::new(),
                mine: false,
                node,
                sprite,
                marker,
            },
        );
        true
    }

    /// Removes one (struck, landed, hit someone). Returns where it was.
    pub fn remove(&mut self, key: &ShotKey) -> Option<V2> {
        let mut s = self.shots.remove(key)?;
        s.node.queue_free();
        if let Some(mut m) = s.marker.take() {
            m.queue_free();
        }
        Some(s.p.pos)
    }

    pub fn clear(&mut self) {
        for k in self.keys() {
            self.remove(&k);
        }
    }

    /// Advances every flight; returns those that ended (burst on terrain / expired).
    /// Advances every shot; returns the ones that ended: (key, position, how, kind).
    pub fn step(&mut self, dt: f32, solids: &[Rect]) -> Vec<(ShotKey, V2, Step, u8)> {
        let mut ended = Vec::new();
        for (k, s) in &mut self.shots {
            let r = s.p.step(dt, solids);
            if r != Step::Flying {
                ended.push((*k, s.p.pos, r, s.p.kind));
                continue;
            }
            s.node.set_position(gv(s.p.pos));
            let live = s.p.live();
            if let Some(sp) = &mut s.sprite {
                sp.advance(dt);
                if !s.p.ground && s.p.vel.length() > 1.0 {
                    sp.sprite.set_rotation(s.p.vel.y.atan2(s.p.vel.x) * 0.3);
                }
            }
            // Telegraph: delayed shots blink until they go.
            let a = if live {
                1.0
            } else {
                0.45 + 0.4 * (s.p.delay * 18.0).sin().abs()
            };
            s.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            if let Some(m) = &mut s.marker {
                if live {
                    m.set_visible(false);
                } else {
                    let pulse = 0.5 + 0.5 * (s.p.delay * 14.0).sin().abs();
                    m.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, pulse));
                }
            }
        }
        for (k, _, _, _) in &ended {
            self.remove(k);
        }
        ended
    }

    /// Hostile, live projectiles touching `hurtbox` that haven't hit us yet: (key, damage,
    /// x of the source, owner, pierce). Marks them as having hit.
    pub fn hits_on(&mut self, hurtbox: &Rect) -> Vec<(ShotKey, i32, f32, EntityId, bool)> {
        let mut out = Vec::new();
        for (k, s) in &mut self.shots {
            if s.p.friendly || !s.p.live() || s.hit_me || !s.p.rect().intersects(hurtbox) {
                continue;
            }
            s.hit_me = true;
            let from_x = s.p.pos.x - s.p.vel.x.signum() * 8.0;
            out.push((*k, s.p.damage, from_x, s.owner, s.p.pierce));
        }
        out
    }

    /// Boxes a slash can strike (strikable, live, hostile), with pseudo entity ids.
    pub fn strike_boxes(&self) -> Vec<(EntityId, Rect)> {
        self.shots
            .values()
            .filter(|s| s.p.strikable && s.p.live() && !s.p.friendly)
            .map(|s| (EntityId(PROJ_ENTITY_BASE | s.handle), s.p.rect()))
            .collect()
    }

    pub fn key_for(&self, id: EntityId) -> Option<ShotKey> {
        if id.0 < PROJ_ENTITY_BASE {
            return None;
        }
        let h = id.0 & !PROJ_ENTITY_BASE;
        self.shots
            .iter()
            .find(|(_, s)| s.handle == h)
            .map(|(k, _)| *k)
    }

    /// Friendly shots deflected by the local player touching enemy boxes (each enemy once).
    pub fn friendly_hits(&mut self, enemies: &[(EntityId, Rect)]) -> Vec<(ShotKey, EntityId, V2)> {
        let mut out = Vec::new();
        for (k, s) in &mut self.shots {
            if !s.p.friendly || !s.mine {
                continue;
            }
            for (id, r) in enemies {
                if !s.hit_enemies.contains(id) && s.p.rect().intersects(r) {
                    s.hit_enemies.push(*id);
                    out.push((*k, *id, s.p.vel));
                }
            }
        }
        out
    }
}
