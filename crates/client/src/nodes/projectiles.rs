//! Enemy projectiles in the current zone: flight (`logic::projectile`), visuals and the
//! telegraph markers of delayed ones (falling shards, volatile-elite blasts).
//!
//! Every client runs the same flights from the zone's `ProjectileFired`; a projectile is
//! identified by `(sender, seq)`. The game glue (`game/encounter.rs`) checks the local player
//! against hostile ones, lets slashes strike them down, and sends `ProjectileGone`.

use std::collections::BTreeMap;

use coop_protocol::{EntityId, PlayerId, ShotSnap};
use godot::classes::{CanvasItem, Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use super::fx::LoopSprite;
use super::gv;
use super::outline::SpriteOutline;
use super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};
use crate::logic::access::Outline;
use crate::logic::enemy_ai::defs::ProjectileDef;
use crate::logic::enemy_ai::pose::Clip;
use crate::logic::enemy_ai::projectile_def;
use crate::logic::level::Level;
use crate::logic::math::{Rect, V2};
use crate::logic::projectile::{Projectile, Step, has_room};
use crate::logic::sheet::{SheetAnim, SheetDef};

/// Projectiles show up in the player's hit list with ids at and above this (so slashes,
/// recoil and pogo work on them exactly like on enemies).
pub const PROJ_ENTITY_BASE: u32 = 0xF000_0000;

pub type ShotKey = (PlayerId, u32);

pub struct Shot {
    pub p: Projectile,
    /// How it was fired, and how long ago.
    from: ShotSnap,
    /// Enemy that fired it (damage source for `PlayerHurt`).
    pub owner: EntityId,
    pub handle: u32,
    /// Already hurt the local player (piercing waves hit each player once; what burns, for a while).
    pub hit_me: bool,
    /// Friendly (deflected) shots: enemies already hit.
    pub hit_enemies: Vec<EntityId>,
    /// Deflected by the local player (only its client applies the hits).
    pub mine: bool,
    node: Gd<Node2D>,
    sprite: Option<SheetSprite>,
    /// Blasts and slams: their warning, then the burst (`vfx/hostile_*`).
    burst: Option<LoopSprite>,
    /// The burst has begun (its strength was settled then).
    burst_lit: bool,
    outline: SpriteOutline,
    /// Drawn as a plain round shape of this size: its outline, once one is asked for.
    round: Option<[f32; 2]>,
    edge: Option<Gd<Line2D>>,
    /// Where a falling one will land.
    marker: Option<LoopSprite>,
    /// A mini-boss's marked area (its sheet has a `warn` row).
    area: Option<Area>,
}

/// A marked area of a mini-boss: its `warn` row develops while the delay runs, then its other row
/// plays over its life (a looping one, a burning pool, goes on at its own pace).
struct Area {
    row: String,
    /// How fast the two rows are played.
    warn_rate: f32,
    live_rate: f32,
    /// It burns: whoever stays in it is hurt again and again, not once.
    burns: bool,
    /// Seconds until it may hurt the same player again.
    again: f32,
}

/// A burning area bites this often.
const BURN_EVERY: f32 = 0.9;

impl Area {
    fn new(def: &SheetDef, life: f32, delay: f32) -> Option<Self> {
        let warn = def.animations.get("warn")?;
        let (row, a) = def.animations.iter().find(|(k, _)| *k != "warn")?;
        let secs = |a: &SheetAnim| a.frames as f32 / a.fps.max(1.0);
        Some(Self {
            row: row.clone(),
            warn_rate: secs(warn) / delay.max(0.05),
            live_rate: if a.looping {
                1.0
            } else {
                secs(a) / life.max(0.05)
            },
            burns: a.looping,
            again: 0.0,
        })
    }
}

impl Shot {
    /// Hits (and is drawn) only `w` of its `full` px wide: a pool that cools from its edges in.
    pub fn set_width(&mut self, w: f32, full: f32) {
        self.p.size.x = w;
        if let Some(s) = &mut self.sprite {
            s.sprite.set_scale(Vector2::new(w / full.max(1.0), 1.0));
        }
    }
}

/// Over everybody in a zone.
const Z: i32 = 5;

pub struct ProjectileLayer {
    root: Gd<Node2D>,
    shots: BTreeMap<ShotKey, Shot>,
    next_handle: u32,
}

/// Shots that run along the floor: their sheet row and the scale it is drawn at, so that the
/// picture is as wide as the hit area. `None`: it flies.
fn ground_look(def: &ProjectileDef) -> Option<(&'static str, [f32; 2])> {
    def.ground.then_some(match def.key.as_str() {
        "gust_shove" => ("roll", [1.0, 1.0]),
        "squall_wave" | "bell_wave" => ("shockwave", [0.8, 0.85]),
        // (Mini-bosses: drawn as wide as they hit; marked areas show their `warn` row first.)
        k if mini_shot(k) => ("roll", [1.0, 1.0]),
        "thud_wave" => ("roll", [0.75, 0.8]),
        "pan_wave" => ("shockwave", [0.7, 0.7]),
        _ => ("shockwave", [0.6, 0.85]),
    })
}

/// A mini-boss's (docs/MINIBOSSES.md): its sheet names its rows itself.
fn mini_shot(key: &str) -> bool {
    crate::logic::enemy_ai::projectile_id(key) >= crate::logic::projectile::FIRST_MINI_KIND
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

/// The outline of a shot drawn as a plain shape (`SpriteOutline` needs a sheet).
fn round_edge(node: &mut Gd<Node2D>, edge: &mut Option<Gd<Line2D>>, size: [f32; 2], want: Outline) {
    let Some(hex) = want.rgb() else {
        if let Some(l) = edge {
            l.set_visible(false);
        }
        return;
    };
    let l = edge.get_or_insert_with(|| {
        let mut l = Line2D::new_alloc();
        let pts: PackedVector2Array = (0..24)
            .map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                Vector2::new(a.cos() * size[0] / 2.0, a.sin() * size[1] / 2.0)
            })
            .collect();
        l.set_points(&pts);
        l.set_closed(true);
        l.set_width(1.0);
        l.set_use_parent_material(true);
        node.add_child(&l);
        l
    });
    l.set_default_color(super::outline::rgb(hex));
    l.set_visible(true);
}

impl ProjectileLayer {
    /// Over the dark of the Dead Mile (`over`), or where it usually is.
    pub fn lift(&mut self, over: Option<i32>) {
        self.root.set_z_index(over.unwrap_or(Z));
    }

    pub fn new(parent: &mut Gd<Node2D>) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("Projectiles");
        root.set_z_index(Z);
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

    /// What is drawn of a shot, or of the mark on the floor below it (test hook `--contrast-shots`).
    pub fn drawn(&self, key: &ShotKey, mark: bool) -> Vec<Gd<CanvasItem>> {
        let Some(s) = self.shots.get(key) else {
            return Vec::new();
        };
        let below = s.marker.as_ref().map(|m| m.sprite.clone().upcast());
        if mark {
            below.into_iter().collect()
        } else {
            vec![s.node.clone().upcast()]
        }
    }

    pub fn get_mut(&mut self, key: &ShotKey) -> Option<&mut Shot> {
        self.shots.get_mut(key)
    }

    pub fn iter_keys(&self) -> impl Iterator<Item = &ShotKey> {
        self.shots.keys()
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
        if self.shots.contains_key(&key) || !has_room(&self.shots, key.0) {
            return false;
        }
        let mut p = Projectile::new(def, pos, vel, delay);
        p.damage = damage;
        p.friendly = friendly;
        let mut node = Node2D::new_alloc();
        node.set_position(gv(pos));
        // Area hits: a warning ring while the fuse burns, then the burst.
        let burst = match def.key.as_str() {
            "blast" => LoopSprite::new("hostile_blast", "fuse"),
            "dusk_fall" => LoopSprite::new("dusk_fall", "fuse"),
            "slam" => LoopSprite::new("hostile_slam", "fuse"),
            _ => None,
        };
        if let Some(b) = &burst {
            node.add_child(&b.sprite);
        }
        let mut area = None;
        let mut sprite = def.sprite.as_deref().and_then(|key| {
            let mut anim = ground_look(def).map_or("fly", |(row, _)| row);
            let mut s = SheetSprite::new(ENEMIES_MANIFEST, key, anim)?;
            if mini_shot(&def.key) {
                area = Area::new(&s.def, def.life, delay);
            }
            if area.is_some() {
                anim = "warn";
                s.play(anim);
            }
            // A one-shot sheet (a ring, a gust) may name its only row anything.
            if !s.has_anim(anim)
                && let Some(only) = s.def.animations.keys().next().cloned()
            {
                s.play(&only);
            }
            Some(s)
        });
        // (The Lodger's nest is drawn with the bird: `mini_fx/eaves.rs`.)
        let unseen = def.sprite.is_none() && def.damage == 0;
        let round =
            (sprite.is_none() && burst.is_none() && !unseen).then_some(match def.key.as_str() {
                "hush_pulse" | "salt_puff" | "knell_ring" | "ink_cloud" | "press_ring" => def.size,
                _ => [def.size[0]; 2],
            });
        if let Some(s) = &mut sprite {
            // (An anchor that has bitten.)
            if vel == V2::ZERO && s.has_anim("stuck") {
                s.play("stuck");
            }
            if let Some((row, [w, h])) = ground_look(def).filter(|_| area.is_none()) {
                // It travels longer than its row: keep it moving.
                let last = s.def.animations.get(row).map_or(0, |a| a.frames.max(1) - 1);
                s.play_clip(row, Clip::Loop(0, last));
                // Bottom-centre on the floor; face the travel direction.
                s.sprite
                    .set_scale(Vector2::new(if vel.x < 0.0 { -w } else { w }, h));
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
        } else if def.key == "hush_pulse" {
            // The Hushpiper's burst: a flat ring, as wide and as high as it hits.
            let mut c = circle(def.size[0] / 2.0, Color::from_rgba8(255, 120, 70, 70), 24);
            c.set_scale(Vector2::new(1.0, def.size[1] / def.size[0]));
            node.add_child(&c);
        } else if matches!(
            def.key.as_str(),
            "salt_puff" | "knell_ring" | "ink_cloud" | "press_ring"
        ) {
            // Soft areas (the puff has no sheet; the others if theirs is missing).
            let color = match def.key.as_str() {
                "salt_puff" => Color::from_rgba8(255, 246, 222, 130),
                "press_ring" => Color::from_rgba8(210, 206, 236, 90),
                "knell_ring" => Color::from_rgba8(230, 255, 128, 90),
                _ => Color::from_rgba8(85, 52, 118, 170),
            };
            let mut c = circle(def.size[0] / 2.0, color, 20);
            c.set_scale(Vector2::new(1.0, def.size[1] / def.size[0]));
            node.add_child(&c);
        } else if burst.is_none() && !unseen {
            let c = circle(def.size[0] / 2.0, Color::from_rgba8(230, 120, 200, 255), 10);
            node.add_child(&c);
        }
        // Delayed shots from above: a pulsing marker on the floor where they will land.
        let mut marker = None;
        // (A blast's own ring and a marked area are their own warning.)
        if delay > 0.0 && !def.ground && burst.is_none() && area.is_none() {
            let ground = level.ground_below(pos).unwrap_or(pos.y + 120.0);
            if let Some(m) = LoopSprite::new("landing_mark", "") {
                let mut sp = m.sprite.clone();
                sp.set_use_parent_material(true);
                sp.set_position(Vector2::new(pos.x, ground).round());
                self.root.add_child(&sp);
                marker = Some(m);
            }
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
                from: ShotSnap {
                    seq: key.1,
                    owner,
                    kind,
                    pos: pos.arr(),
                    vel: vel.arr(),
                    delay,
                    age: 0.0,
                },
                owner,
                handle,
                hit_me: false,
                hit_enemies: Vec::new(),
                mine: false,
                node,
                sprite,
                burst,
                burst_lit: false,
                marker,
                area,
                outline: SpriteOutline::default(),
                round,
                edge: None,
            },
        );
        true
    }

    /// The shots of `by` in the air, for whoever has to know them from now on.
    pub fn snaps(&self, by: PlayerId) -> Vec<ShotSnap> {
        let own = self.shots.iter().filter(|(k, _)| k.0 == by);
        own.map(|(_, s)| s.from).collect()
    }

    /// Brings a shot that has just been put there up to its `age`. One that is over by then is gone.
    pub fn catch_up(&mut self, key: &ShotKey, age: f32, solids: &[Rect]) {
        const STEP: f32 = 1.0 / 60.0;
        let Some(s) = self.shots.get_mut(key) else {
            return;
        };
        let most = s.p.delay + s.p.life;
        s.from.age = age.clamp(0.0, most);
        let steps = (s.from.age / STEP).round() as u32;
        if (0..steps).any(|_| s.p.step(STEP, solids) != Step::Flying) {
            self.remove(key);
        }
    }

    /// Removes one (struck, landed, hit someone). Returns where it was.
    pub fn remove(&mut self, key: &ShotKey) -> Option<V2> {
        let mut s = self.shots.remove(key)?;
        s.node.queue_free();
        if let Some(mut m) = s.marker.take() {
            m.sprite.queue_free();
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
            s.from.age += dt;
            let r = s.p.step(dt, solids);
            if r != Step::Flying {
                ended.push((*k, s.p.pos, r, s.p.kind));
                continue;
            }
            s.node.set_position(gv(s.p.pos));
            let live = s.p.live();
            let want = if s.p.friendly {
                Outline::Off
            } else {
                super::prefs::outline_foes()
            };
            if let Some(sp) = &mut s.sprite {
                let mut rate = 1.0;
                if let Some(a) = &mut s.area {
                    if live {
                        sp.play(&a.row);
                    }
                    rate = if live { a.live_rate } else { a.warn_rate };
                    a.again -= dt;
                    s.hit_me &= !a.burns || a.again > 0.0;
                }
                sp.advance(dt * rate);
                // Shots lean into their flight; what drops straight down stays upright, as its hit
                // area does.
                if !s.p.ground && s.p.vel.x.abs() > 1.0 {
                    sp.sprite.set_rotation(s.p.vel.y.atan2(s.p.vel.x) * 0.3);
                }
                s.outline.follow(&sp.sprite, want);
            }
            if let Some(size) = s.round {
                round_edge(&mut s.node, &mut s.edge, size, want);
            }
            if let Some(b) = &mut s.burst {
                if live {
                    b.set_row("burst");
                    if !s.burst_lit {
                        // (The fuse before it is the warning: always at full strength.)
                        s.burst_lit = true;
                        let a = super::fx::blow_alpha(true);
                        b.sprite.set_self_modulate(Color::WHITE.with_alpha(a));
                    }
                }
                b.advance(dt);
                s.outline.follow(&b.sprite, want);
            } else if s.area.is_none() {
                // Telegraph: delayed shots blink until they go (below 3 Hz, and never fully out).
                let a = if live {
                    1.0
                } else {
                    super::prefs::steady_fast(0.7 + 0.3 * (s.p.delay * 18.0).sin(), 0.7)
                };
                s.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            }
            if let Some(m) = &mut s.marker {
                m.sprite.set_visible(!live);
                m.advance(dt);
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
            // (Without harm: a thing to be struck, no shot.)
            let harmless = s.p.friendly || s.p.damage <= 0;
            if harmless || !s.p.live() || s.hit_me || !s.p.touches(hurtbox) {
                continue;
            }
            s.hit_me = true;
            if let Some(a) = &mut s.area {
                a.again = BURN_EVERY;
            }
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
