//! `FxLayer`: transient combat VFX in world space — slash arcs, hit sparks, dust, death bursts,
//! floating damage numbers and pings — plus the hit-flash shader shared by enemies and players.
//!
//! Visuals come from sprite sheets in `res://assets/vfx/` when present (see docs/ASSETS.md,
//! "VFX": an optional `vfx.json` manifest, else `<name>.png` with square frames in one row), and
//! fall back to generated placeholders (`Polygon2D` arcs, `CPUParticles2D` squares) otherwise.

use std::cell::RefCell;
use std::collections::HashMap;

use godot::classes::cpu_particles_2d::Parameter;
use godot::classes::{
    CanvasItem, CpuParticles2D, FileAccess, INode2D, Label, Node, Node2D, Polygon2D,
    ResourceLoader, Shader, ShaderMaterial, Sprite2D, Texture2D,
};
use godot::prelude::*;
use serde::Deserialize;

use super::gv;
use crate::logic::feel::{damage_number_rise, damage_text};
use crate::logic::math::V2;

const VFX_DIR: &str = "res://assets/vfx";
const VFX_MANIFEST: &str = "res://assets/vfx/vfx.json";

const FLASH_SHADER: &str = "res://shaders/hit_flash.gdshader";

thread_local! {
    static SHEETS: RefCell<Option<HashMap<String, Option<SheetDef>>>> = const { RefCell::new(None) };
}

/// A fresh material instance of the hit-flash shader (one per flashing object).
pub fn flash_material() -> Gd<ShaderMaterial> {
    // Loaded through the resource cache (shared, and freed cleanly at exit).
    let mut m = ShaderMaterial::new_gd();
    match godot::tools::try_load::<Shader>(FLASH_SHADER) {
        Ok(shader) => m.set_shader(&shader),
        Err(e) => godot_warn!("{FLASH_SHADER}: {e}"),
    }
    m
}

pub fn set_flash(mat: &mut Gd<ShaderMaterial>, amount: f32, color: Color) {
    mat.set_shader_parameter("flash", &amount.clamp(0.0, 1.0).to_variant());
    mat.set_shader_parameter("flash_color", &color.to_variant());
}

/// Makes every descendant draw with its parent's material (so one flash material covers a
/// multi-part placeholder or a layered paper doll).
pub fn inherit_material(node: &Gd<Node>) {
    for child in node.get_children().iter_shared() {
        if let Ok(mut ci) = child.clone().try_cast::<CanvasItem>() {
            ci.set_use_parent_material(true);
        }
        inherit_material(&child);
    }
}

/// One VFX sprite sheet: a single row of frames.
#[derive(Debug, Clone, Deserialize)]
struct SheetDef {
    path: String,
    #[serde(default)]
    frames: u32,
    #[serde(default = "default_fps")]
    fps: f32,
    /// Anchor (pivot) within a frame; default: centre.
    #[serde(default)]
    anchor: Option<[f32; 2]>,
}

fn default_fps() -> f32 {
    20.0
}

#[derive(Debug, Clone, Deserialize)]
struct VfxManifest {
    #[serde(default)]
    effects: HashMap<String, SheetDef>,
}

/// Looks up a sheet by effect name: manifest entry first, else `res://assets/vfx/<name>.png`.
fn sheet(name: &str) -> Option<SheetDef> {
    SHEETS.with(|s| {
        let mut s = s.borrow_mut();
        let map = s.get_or_insert_with(|| {
            let mut m = HashMap::new();
            if FileAccess::file_exists(VFX_MANIFEST) {
                let text = FileAccess::get_file_as_string(VFX_MANIFEST).to_string();
                match serde_json::from_str::<VfxManifest>(&text) {
                    Ok(man) => {
                        for (k, v) in man.effects {
                            m.insert(k, Some(v));
                        }
                    }
                    Err(e) => godot_warn!("{VFX_MANIFEST}: {e}"),
                }
            }
            m
        });
        map.entry(name.to_owned())
            .or_insert_with(|| {
                let path = format!("{VFX_DIR}/{name}.png");
                ResourceLoader::singleton().exists(&path).then(|| SheetDef {
                    path,
                    frames: 0,
                    fps: default_fps(),
                    anchor: None,
                })
            })
            .clone()
    })
}

/// A sprite-sheet animation instance, if the sheet exists.
fn sheet_sprite(name: &str) -> Option<(Gd<Sprite2D>, u32, f32)> {
    let def = sheet(name)?;
    let tex = godot::tools::try_load::<Texture2D>(&def.path).ok()?;
    let size = tex.get_size();
    let frames = if def.frames > 0 {
        def.frames
    } else {
        ((size.x / size.y.max(1.0)).round() as u32).max(1)
    };
    let mut s = Sprite2D::new_alloc();
    s.set_texture(&tex);
    s.set_hframes(frames as i32);
    if let Some([ax, ay]) = def.anchor {
        s.set_centered(false);
        s.set_offset(Vector2::new(-ax, -ay));
    }
    Some((s, frames, def.fps))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dust {
    Land,
    Jump,
    Dash,
    Wall,
}

enum Motion {
    /// Fade out (and optionally grow) in place.
    Fade { grow: f32 },
    /// Floating number: rise and fade.
    Rise { start: Vector2, rise: f32 },
    /// Sprite-sheet animation; freed after the last frame.
    Sheet { frames: u32, fps: f32 },
    /// Particles: just wait for them to finish.
    Wait,
    /// Ping marker: bob, then fade.
    Bob { start: Vector2 },
}

struct Transient {
    node: Gd<Node2D>,
    age: f32,
    life: f32,
    motion: Motion,
}

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct FxLayer {
    base: Base<Node2D>,
    items: Vec<Transient>,
    /// Counters for headless verification.
    pub spawned: HashMap<&'static str, u32>,
}

#[godot_api]
impl INode2D for FxLayer {
    fn ready(&mut self) {
        self.base_mut().set_z_index(50);
    }

    fn process(&mut self, delta: f64) {
        let dt = delta as f32;
        let mut i = 0;
        while i < self.items.len() {
            let t = &mut self.items[i];
            t.age += dt;
            let u = (t.age / t.life).clamp(0.0, 1.0);
            if !t.node.is_instance_valid() {
                self.items.swap_remove(i);
                continue;
            }
            match &t.motion {
                Motion::Fade { grow } => {
                    t.node
                        .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 1.0 - u * u));
                    let s = 1.0 + grow * u;
                    let sx = t.node.get_scale().x.signum();
                    t.node.set_scale(Vector2::new(s * sx, s));
                }
                Motion::Rise { start, rise } => {
                    let y = damage_number_rise(t.age, t.life, *rise);
                    t.node.set_position(*start - Vector2::new(0.0, y));
                    let a = if u > 0.6 { 1.0 - (u - 0.6) / 0.4 } else { 1.0 };
                    t.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
                }
                Motion::Sheet { frames, fps } => {
                    let f = ((t.age * fps) as u32).min(frames.saturating_sub(1));
                    if let Ok(mut s) = t.node.clone().try_cast::<Sprite2D>() {
                        s.set_frame(f as i32);
                    }
                }
                Motion::Wait => {}
                Motion::Bob { start } => {
                    let y = (t.age * 6.0).sin() * 2.0;
                    t.node.set_position(*start + Vector2::new(0.0, y));
                    let a = if u > 0.8 { 1.0 - (u - 0.8) / 0.2 } else { 1.0 };
                    t.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
                }
            }
            if t.age >= t.life {
                let mut t = self.items.swap_remove(i);
                t.node.queue_free();
            } else {
                i += 1;
            }
        }
    }
}

impl FxLayer {
    fn add(&mut self, name: &'static str, node: Gd<Node2D>, life: f32, motion: Motion) {
        self.base_mut().add_child(&node);
        *self.spawned.entry(name).or_default() += 1;
        self.items.push(Transient {
            node,
            age: 0.0,
            life,
            motion,
        });
    }

    /// Tries a sprite-sheet effect; returns false if there is no sheet for `name`.
    fn try_sheet(&mut self, name: &'static str, pos: V2, flip: f32, rot: f32, tint: Color) -> bool {
        let Some((mut s, frames, fps)) = sheet_sprite(name) else {
            return false;
        };
        s.set_position(gv(pos));
        s.set_scale(Vector2::new(flip, 1.0));
        s.set_rotation(rot);
        s.set_modulate(tint);
        let life = frames as f32 / fps.max(1.0);
        self.add(name, s.upcast(), life, Motion::Sheet { frames, fps });
        true
    }

    /// Slash arc for a swing in direction `dir` (x, y in -1..=1) from a character at `feet`.
    pub fn slash(&mut self, feet: V2, dir: [i8; 2], tint: Color) {
        let (name, center, angle) = match dir {
            [_, -1] => (
                "slash_up",
                V2::new(feet.x, feet.y - 40.0),
                -std::f32::consts::FRAC_PI_2,
            ),
            [_, 1] => (
                "slash_down",
                V2::new(feet.x, feet.y + 6.0),
                std::f32::consts::FRAC_PI_2,
            ),
            [x, _] => {
                let f = if x < 0 { -1.0 } else { 1.0 };
                (
                    "slash_side",
                    V2::new(feet.x + f * 16.0, feet.y - 18.0),
                    if f < 0.0 { std::f32::consts::PI } else { 0.0 },
                )
            }
        };
        let flip = if dir[0] < 0 { -1.0 } else { 1.0 };
        if self.try_sheet(
            name,
            center,
            if dir[1] == 0 { flip } else { 1.0 },
            if dir[1] == 0 { 0.0 } else { angle },
            tint,
        ) {
            return;
        }
        // Placeholder: a crescent.
        let mut pts = PackedVector2Array::new();
        let (r_out, r_in, span) = (22.0f32, 14.0f32, 2.4f32);
        let n = 10;
        for i in 0..=n {
            let a = angle - span / 2.0 + span * i as f32 / n as f32;
            pts.push(Vector2::new(a.cos() * r_out, a.sin() * r_out));
        }
        for i in (0..=n).rev() {
            let a = angle - span / 2.0 + span * i as f32 / n as f32;
            let taper = 1.0 - ((i as f32 / n as f32) - 0.5).abs() * 0.6;
            let r = r_in + (r_out - r_in) * (1.0 - taper);
            pts.push(Vector2::new(a.cos() * r, a.sin() * r));
        }
        let mut p = Polygon2D::new_alloc();
        p.set_polygon(&pts);
        p.set_color(tint);
        let mut root = Node2D::new_alloc();
        root.add_child(&p);
        root.set_position(gv(center));
        self.add(name, root, 0.13, Motion::Fade { grow: 0.25 });
    }

    /// Hit sparks flying along `dir`.
    pub fn hit_spark(&mut self, pos: V2, dir: V2, crit: bool) {
        let rot = dir.y.atan2(dir.x);
        let tint = if crit {
            Color::from_rgba8(255, 210, 90, 255)
        } else {
            Color::from_rgba8(255, 250, 230, 255)
        };
        if self.try_sheet("hit_spark", pos, 1.0, rot, tint) {
            return;
        }
        let mut p = particles(if crit { 16 } else { 10 }, 0.28, tint);
        p.set_direction(gv(if dir.length() > 0.01 {
            dir
        } else {
            V2::new(0.0, -1.0)
        }));
        p.set_spread(if crit { 70.0 } else { 45.0 });
        p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 90.0);
        p.set_param_max(
            Parameter::INITIAL_LINEAR_VELOCITY,
            if crit { 230.0 } else { 170.0 },
        );
        p.set_param_min(Parameter::DAMPING, 300.0);
        p.set_param_max(Parameter::DAMPING, 500.0);
        p.set_param_min(Parameter::SCALE, 1.0);
        p.set_param_max(Parameter::SCALE, if crit { 3.0 } else { 2.0 });
        p.set_gravity(Vector2::new(0.0, 200.0));
        p.set_position(gv(pos));
        self.add("hit_spark", p.upcast(), 0.4, Motion::Wait);
        // A short white flash disc at the impact point.
        let mut flash = Polygon2D::new_alloc();
        flash.set_polygon(&circle(if crit { 7.0 } else { 5.0 }, 8));
        flash.set_color(tint);
        let mut root = Node2D::new_alloc();
        root.add_child(&flash);
        root.set_position(gv(pos));
        self.add("hit_flash", root, 0.07, Motion::Fade { grow: 0.8 });
    }

    pub fn dust(&mut self, feet: V2, kind: Dust, facing: i8) {
        let name = match kind {
            Dust::Land => "dust_land",
            Dust::Jump => "dust_jump",
            Dust::Dash => "dash_trail",
            Dust::Wall => "dust_wall",
        };
        let f = f32::from(facing.signum());
        if self.try_sheet(
            name,
            feet,
            if f == 0.0 { 1.0 } else { f },
            0.0,
            Color::WHITE,
        ) {
            return;
        }
        let tint = Color::from_rgba8(190, 180, 160, 200);
        let mut p = match kind {
            Dust::Land => {
                let mut p = particles(10, 0.4, tint);
                p.set_direction(Vector2::new(0.0, -1.0));
                p.set_spread(80.0);
                p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 25.0);
                p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 60.0);
                p
            }
            Dust::Jump => {
                let mut p = particles(6, 0.3, tint);
                p.set_direction(Vector2::new(0.0, -1.0));
                p.set_spread(60.0);
                p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 15.0);
                p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 40.0);
                p
            }
            Dust::Dash => {
                let mut p = particles(8, 0.35, tint);
                p.set_direction(Vector2::new(-f, -0.3));
                p.set_spread(25.0);
                p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 30.0);
                p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 80.0);
                p
            }
            Dust::Wall => {
                let mut p = particles(2, 0.3, tint);
                p.set_direction(Vector2::new(-f, -0.5));
                p.set_spread(30.0);
                p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 10.0);
                p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 30.0);
                p
            }
        };
        p.set_param_min(Parameter::DAMPING, 60.0);
        p.set_param_max(Parameter::DAMPING, 120.0);
        p.set_param_min(Parameter::SCALE, 1.0);
        p.set_param_max(Parameter::SCALE, 3.0);
        p.set_gravity(Vector2::new(0.0, -20.0));
        let offset = if kind == Dust::Wall {
            V2::new(f * 5.0, -12.0)
        } else {
            V2::ZERO
        };
        p.set_position(gv(feet + offset));
        self.add(name, p.upcast(), 0.5, Motion::Wait);
    }

    /// Enemy death: a burst of chunks in the enemy's colour plus a white pop.
    pub fn death_burst(&mut self, center: V2, tint: Color) {
        if self.try_sheet("death_burst", center, 1.0, 0.0, Color::WHITE) {
            return;
        }
        let mut p = particles(26, 0.7, tint);
        p.set_direction(Vector2::new(0.0, -1.0));
        p.set_spread(180.0);
        p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 60.0);
        p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 170.0);
        p.set_param_min(Parameter::SCALE, 2.0);
        p.set_param_max(Parameter::SCALE, 4.0);
        p.set_gravity(Vector2::new(0.0, 420.0));
        p.set_position(gv(center));
        self.add("death_burst", p.upcast(), 0.8, Motion::Wait);
        let mut ring = Polygon2D::new_alloc();
        ring.set_polygon(&circle(10.0, 12));
        ring.set_color(Color::from_rgba8(255, 255, 255, 220));
        let mut root = Node2D::new_alloc();
        root.add_child(&ring);
        root.set_position(gv(center));
        self.add("death_pop", root, 0.16, Motion::Fade { grow: 1.6 });
    }

    /// Green sparkles (revive, heal, respawn).
    pub fn sparkle(&mut self, feet: V2) {
        if self.try_sheet("heal", feet, 1.0, 0.0, Color::WHITE) {
            return;
        }
        let mut p = particles(14, 0.8, Color::from_rgba8(140, 255, 160, 230));
        p.set_direction(Vector2::new(0.0, -1.0));
        p.set_spread(40.0);
        p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 20.0);
        p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 50.0);
        p.set_gravity(Vector2::new(0.0, -30.0));
        p.set_position(gv(feet - V2::new(0.0, 12.0)));
        self.add("sparkle", p.upcast(), 0.9, Motion::Wait);
    }

    /// Floating damage number above `pos`. Crits are bigger, warmer and end in "!".
    pub fn damage_number(
        &mut self,
        pos: V2,
        amount: i32,
        crit: bool,
        against_player: bool,
        life: f32,
        rise: f32,
    ) {
        let mut l = Label::new_alloc();
        l.set_text(&damage_text(amount, crit));
        let size = if crit { 12 } else { 8 };
        l.add_theme_font_size_override("font_size", size);
        let color = match (against_player, crit) {
            (true, _) => Color::from_rgba8(255, 90, 90, 255),
            (false, true) => Color::from_rgba8(255, 200, 60, 255),
            (false, false) => Color::from_rgba8(255, 255, 255, 255),
        };
        l.add_theme_color_override("font_color", color);
        l.add_theme_color_override("font_outline_color", Color::from_rgba8(20, 12, 20, 255));
        l.add_theme_constant_override("outline_size", if crit { 4 } else { 3 });
        l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        l.set_size(Vector2::new(40.0, 14.0));
        l.set_position(Vector2::new(-20.0, -7.0));
        let mut root = Node2D::new_alloc();
        root.add_child(&l);
        // Small horizontal scatter so simultaneous numbers don't overlap.
        let jitter = ((amount * 37) % 9 - 4) as f32;
        let start = gv(pos) + Vector2::new(jitter, 0.0);
        root.set_position(start);
        if crit {
            root.set_scale(Vector2::new(1.0, 1.0));
        }
        self.add(
            "damage_number",
            root,
            if crit { life * 1.3 } else { life },
            Motion::Rise {
                start,
                rise: if crit { rise * 1.3 } else { rise },
            },
        );
    }

    /// A ping marker with the pinger's name.
    pub fn ping(&mut self, pos: V2, who: &str, kind: u8) {
        let (glyph, color) = match kind {
            1 => ("HELP", Color::from_rgba8(255, 110, 110, 255)),
            2 => ("GO", Color::from_rgba8(120, 220, 255, 255)),
            _ => ("!", Color::from_rgba8(255, 230, 90, 255)),
        };
        let mut l = Label::new_alloc();
        l.set_text(&format!("{glyph}\n{who}"));
        l.add_theme_font_size_override("font_size", 8);
        l.add_theme_color_override("font_color", color);
        l.add_theme_color_override("font_outline_color", Color::from_rgba8(0, 0, 0, 255));
        l.add_theme_constant_override("outline_size", 3);
        l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        l.set_size(Vector2::new(60.0, 22.0));
        l.set_position(Vector2::new(-30.0, -22.0));
        let mut root = Node2D::new_alloc();
        root.add_child(&l);
        let start = gv(pos);
        root.set_position(start);
        self.add("ping", root, 3.0, Motion::Bob { start });
    }

    pub fn spawned_summary(&self) -> String {
        let mut v: Vec<String> = self
            .spawned
            .iter()
            .map(|(k, n)| format!("{k}={n}"))
            .collect();
        v.sort();
        v.join(" ")
    }
}

fn particles(amount: i32, lifetime: f64, color: Color) -> Gd<CpuParticles2D> {
    let mut p = CpuParticles2D::new_alloc();
    p.set_amount(amount);
    p.set_lifetime(lifetime);
    p.set_lifetime_randomness(0.4);
    p.set_one_shot(true);
    p.set_explosiveness_ratio(0.95);
    p.set_color(color);
    p.set_emitting(true);
    p
}

fn circle(r: f32, n: usize) -> PackedVector2Array {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Vector2::new(a.cos() * r, a.sin() * r)
        })
        .collect()
}
