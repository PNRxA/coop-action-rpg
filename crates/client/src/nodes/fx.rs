//! `FxLayer`: transient combat VFX in world space — slash arcs, hit sparks, dust, death bursts,
//! floating damage numbers and pings — plus the hit-flash shader shared by enemies and players.
//!
//! Visuals come from sprite sheets in `res://assets/vfx/` when present (see docs/ASSETS.md,
//! "VFX": the `vfx.json` manifest, see [`crate::logic::vfx`]), and
//! fall back to generated placeholders (`Polygon2D` arcs, `CPUParticles2D` squares) otherwise.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::logic::coop::weapon_from_id;
use crate::logic::moves::Trail;
use crate::logic::stats::WeaponClass;
use crate::logic::vfx::{SheetDef, parse_manifest};
use godot::classes::cpu_particles_2d::Parameter;
use godot::classes::{
    CanvasItem, CpuParticles2D, FileAccess, INode2D, Label, Node, Node2D, Polygon2D,
    ResourceLoader, Shader, ShaderMaterial, Sprite2D, Texture2D,
};
use godot::prelude::*;

use super::display::part;
use super::gv;
use crate::logic::feel::{damage_number_rise, damage_text};
use crate::logic::math::V2;
use crate::logic::telegraph_look::{Look, PARAMS};

const VFX_DIR: &str = "res://assets/vfx";
const VFX_MANIFEST: &str = "res://assets/vfx/vfx.json";

const FLASH_SHADER: &str = "res://shaders/hit_flash.gdshader";
const RIM_SHADER: &str = "res://shaders/enemy_rim.gdshader";

const PERSON_LAMP_SHARE: f32 = 0.1;

/// Sheets with cells this large are a burst of light of their own, for the flash limit (the arcs
/// of weapons are thin lines in a large cell: they are not).
const BIG_BURST: u32 = 64 * 64;

/// Sheets drawn at every blow and death (by the start of their name).
const BLOWS: [&str; 5] = [
    "slash_",
    "hit_spark",
    "death_poof",
    "hostile_",
    "projectile_impact",
];

thread_local! {
    static LIMIT: RefCell<crate::logic::flash::Limiter> = RefCell::default();
    static SHEETS: RefCell<Option<HashMap<String, SheetDef>>> = const { RefCell::new(None) };
}

/// A fresh material instance of the hit-flash shader (one per flashing object).
pub fn flash_material() -> Gd<ShaderMaterial> {
    shader_material(FLASH_SHADER)
}

/// The hit-flash shader for named people (NPCs and the merchant): lifted out of the dark like
/// players, but taking less of the lamps they stand between, so their colours survive.
pub fn person_material() -> Gd<ShaderMaterial> {
    let mut m = flash_material();
    m.set_shader_parameter("lamp_share", &PERSON_LAMP_SHARE.to_variant());
    m
}

/// A fresh material instance of the telegraph / stun rim (one per enemy).
pub fn rim_material() -> Gd<ShaderMaterial> {
    shader_material(RIM_SHADER)
}

pub fn shader_material(path: &str) -> Gd<ShaderMaterial> {
    // Loaded through the resource cache (shared, and freed cleanly at exit).
    let mut m = ShaderMaterial::new_gd();
    match godot::tools::try_load::<Shader>(path) {
        Ok(shader) => m.set_shader(&shader),
        Err(e) => godot_warn!("{path}: {e}"),
    }
    m
}

/// Sets the rim shader's parameters.
pub fn set_rim(mat: &mut Gd<ShaderMaterial>, l: &Look) {
    let c = |c: [f32; 3]| Color::from_rgb(c[0], c[1], c[2]).to_variant();
    let values = [
        c(l.color),
        c(l.stripe),
        l.strength.to_variant(),
        l.inner.to_variant(),
        l.ring_px.to_variant(),
        l.edge.to_variant(),
        l.dash.to_variant(),
        l.march.to_variant(),
    ];
    for (name, v) in PARAMS.into_iter().zip(&values) {
        mat.set_shader_parameter(name, v);
    }
}

/// Game time in seconds: runs on through pauses and is the same in a recording.
fn flash_clock() -> f64 {
    let e = godot::classes::Engine::singleton();
    e.get_physics_frames() as f64 / f64::from(e.get_physics_ticks_per_second().max(1))
}

/// Settings -> Access -> Limit flashing: the share of its strength a burst of light starting now
/// may have (1 with the option off).
pub fn flash_share() -> f32 {
    if !super::prefs::flash_limit() {
        return 1.0;
    }
    held_back(LIMIT.with(|l| l.borrow_mut().ask(flash_clock())))
}

/// Says once that the limit is at work.
fn held_back(share: f32) -> f32 {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if share < 1.0 && !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        godot_print!("[fx] flash limit: first flash held back");
    }
    share
}

/// The same for light that is drawn anew every frame; `key` says which.
pub fn flash_share_held(key: i64) -> f32 {
    if !super::prefs::flash_limit() {
        return 1.0;
    }
    held_back(LIMIT.with(|l| l.borrow_mut().hold(key, flash_clock())))
}

/// How far a drawn burst fades when it is over the limit: its reach must still be seen.
pub fn burst_alpha(share: f32) -> f32 {
    share.max(0.35)
}

/// Strength of what a blow or blast draws (Settings -> Flashes: at 0 a pale sketch of it is left);
/// a large one asks the flash limit too. 1 with the options as they come.
pub fn blow_alpha(large: bool) -> f32 {
    let a = if large {
        burst_alpha(flash_share())
    } else {
        1.0
    };
    a * (0.4 + 0.6 * super::prefs::flash_scale())
}

pub fn set_flash(mat: &mut Gd<ShaderMaterial>, amount: f32, color: Color) {
    // Settings -> Gameplay -> Flashes scales every hit flash.
    let asked = amount.clamp(0.0, 1.0);
    let mut amount = asked * crate::nodes::prefs::flash_scale();
    // (Blows flash white; other colours are the tints of wind-ups, charges and statuses.)
    if super::prefs::flash_limit() {
        let key = mat.instance_id().to_i64();
        if amount > 0.2 && color == Color::WHITE {
            amount *= flash_share_held(key);
        } else {
            LIMIT.with(|l| l.borrow_mut().dark(key));
        }
    }
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    // (Below 0.5 it is a wind-up's body tint.)
    if asked > 0.5 && !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        godot_print!("[fx] first hit flash: {asked:.2} asked, {amount:.2} shown");
    }
    mat.set_shader_parameter("flash", &amount.to_variant());
    mat.set_shader_parameter("flash_color", &color.to_variant());
}

/// A steady tint that says something (a charge that is ready, a status): not a flash, so the
/// Flashes setting leaves it alone.
pub fn set_tint(mat: &mut Gd<ShaderMaterial>, amount: f32, color: Color) {
    mat.set_shader_parameter("flash", &amount.to_variant());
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

/// Effect sheets from `vfx.json` (loaded once).
pub fn sheet(name: &str) -> Option<SheetDef> {
    SHEETS.with(|s| {
        let mut s = s.borrow_mut();
        let map = s.get_or_insert_with(|| {
            if !FileAccess::file_exists(VFX_MANIFEST) {
                return HashMap::new();
            }
            let text = FileAccess::get_file_as_string(VFX_MANIFEST).to_string();
            match parse_manifest(&text) {
                Ok((m, bad)) => {
                    for b in bad {
                        godot_warn!("{VFX_MANIFEST}: skipped {b}");
                    }
                    godot_print!("[fx] {} VFX sheets in {VFX_MANIFEST}", m.len());
                    m
                }
                Err(e) => {
                    godot_warn!("{VFX_MANIFEST}: {e}");
                    HashMap::new()
                }
            }
        });
        map.get(name).cloned()
    })
}

/// The texture of effect sheet `name` (cached with the prop and enemy sheets).
pub fn sheet_texture(name: &str, def: &SheetDef) -> Option<Gd<Texture2D>> {
    let path = def.texture_path(VFX_DIR, name);
    if !ResourceLoader::singleton().exists(&path) {
        return None;
    }
    super::sheet_sprite::texture(&path)
}

/// A looping sprite of one row of an effect sheet (pickups, warnings on the floor, marks).
pub struct LoopSprite {
    pub sprite: Gd<Sprite2D>,
    base: i32,
    def: SheetDef,
    t: f32,
}

impl LoopSprite {
    pub fn new(name: &str, row: &str) -> Option<Self> {
        let (sprite, base, def) = sheet_sprite(name, row)?;
        Some(Self {
            sprite,
            base,
            def,
            t: 0.0,
        })
    }

    pub fn advance(&mut self, dt: f32) {
        self.t += dt;
        let f = self.base + self.def.frame_at(self.t) as i32;
        if self.sprite.get_frame() != f {
            self.sprite.set_frame(f);
        }
    }

    /// Switches to another row of the sheet, keeping the beat.
    pub fn set_row(&mut self, row: &str) {
        let cols = self.sprite.get_hframes();
        self.base = self.def.row(row) as i32 * cols;
        self.advance(0.0);
    }

    /// Shows a fixed frame (sheets whose frames are steps, not time).
    pub fn set_step(&mut self, step: u32) {
        let f = self.base + step.min(self.def.frames.saturating_sub(1)) as i32;
        if self.sprite.get_frame() != f {
            self.sprite.set_frame(f);
        }
    }
}

/// A sprite for one row of effect sheet `name`: (sprite, first frame index, def).
fn sheet_sprite(name: &str, row: &str) -> Option<(Gd<Sprite2D>, i32, SheetDef)> {
    let def = sheet(name)?;
    let tex = sheet_texture(name, &def)?;
    let size = tex.get_size();
    let cols = ((size.x as u32) / def.cell[0].max(1)).max(1);
    let rows = ((size.y as u32) / def.cell[1].max(1)).max(1);
    let mut s = Sprite2D::new_alloc();
    s.set_texture(&tex);
    s.set_hframes(cols as i32);
    s.set_vframes(rows as i32);
    let [ax, ay] = def
        .anchor
        .unwrap_or([def.cell[0] as f32 / 2.0, def.cell[1] as f32 / 2.0]);
    s.set_centered(false);
    s.set_offset(Vector2::new(-ax, -ay));
    let base = (def.row(row).min(rows - 1) * cols) as i32;
    s.set_frame(base);
    Some((s, base, def))
}

/// Concurrent light pops kept by the effect layer.
const FLASH_SLOTS: usize = 6;

/// A brief light at an effect (read by `nodes::lighting` every frame).
#[derive(Debug, Clone, Copy, Default)]
pub struct LightFlash {
    pub pos: Vector2,
    pub color: Color,
    pub energy: f32,
    pub age: f32,
    pub life: f32,
    /// Another player's doing.
    pub theirs: bool,
}

thread_local! {
    static THEIRS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What starts while this lives is another player's doing, or (`false`) our own: a photo may be without
/// the others. Then it is again as it was before.
#[must_use]
pub struct By(bool);

pub fn by_other(theirs: bool) -> By {
    By(THEIRS.replace(theirs))
}

pub fn is_theirs() -> bool {
    THEIRS.get()
}

impl Drop for By {
    fn drop(&mut self) {
        THEIRS.set(self.0);
    }
}

impl LightFlash {
    /// Current strength (0 when spent): a quick rise, then a fall.
    pub fn strength(&self) -> f32 {
        if self.life <= 0.0 || self.age >= self.life {
            return 0.0;
        }
        let u = self.age / self.life;
        self.energy * (1.0 - u) * (1.0 - u)
    }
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
    /// Sprite-sheet animation from frame `base`; freed after the last frame.
    Sheet { base: i32, frames: u32, fps: f32 },
    /// Particles: just wait for them to finish.
    Wait,
    /// Ping marker: its sheet loops, then it fades.
    Mark { mark: Option<LoopSprite> },
    /// Drift along and fade.
    Drift { start: Vector2, vel: Vector2 },
}

struct Transient {
    node: Gd<Node2D>,
    age: f32,
    life: f32,
    motion: Motion,
    /// A swing's effect goes along with whoever swings: who, and where from their feet.
    hangs: Option<(u32, V2)>,
}

/// How long it does: as long as the blow is live.
const HANGS: f32 = 0.12;

#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct FxLayer {
    base: Base<Node2D>,
    items: Vec<Transient>,
    /// Short light pops for the lighting rig (hits, kills, heals): a fixed ring, no allocation.
    flashes: [LightFlash; FLASH_SLOTS],
    next_flash: usize,
    /// Counters for headless verification.
    pub spawned: HashMap<&'static str, u32>,
}

#[godot_api]
impl INode2D for FxLayer {
    fn ready(&mut self) {
        self.base_mut().set_z_index(50);
        self.base_mut()
            .set_material(&super::lighting::unshaded_material());
    }

    fn process(&mut self, delta: f64) {
        let dt = delta as f32;
        for f in &mut self.flashes {
            f.age += dt;
        }
        let mut i = 0;
        while i < self.items.len() {
            let t = &mut self.items[i];
            t.age += dt;
            let u = (t.age / t.life).clamp(0.0, 1.0);
            if !t.node.is_instance_valid() {
                self.items.swap_remove(i);
                continue;
            }
            match &mut t.motion {
                Motion::Fade { grow } => {
                    t.node
                        .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 1.0 - u * u));
                    let s = 1.0 + *grow * u;
                    let sx = t.node.get_scale().x.signum();
                    t.node.set_scale(Vector2::new(s * sx, s));
                }
                Motion::Rise { start, rise } => {
                    let y = damage_number_rise(t.age, t.life, *rise);
                    t.node.set_position(*start - Vector2::new(0.0, y));
                    let a = if u > 0.6 { 1.0 - (u - 0.6) / 0.4 } else { 1.0 };
                    t.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
                }
                Motion::Sheet { base, frames, fps } => {
                    let f = ((t.age * *fps) as u32).min(frames.saturating_sub(1));
                    if let Ok(mut s) = t.node.clone().try_cast::<Sprite2D>() {
                        s.set_frame(*base + f as i32);
                    }
                }
                Motion::Wait => {}
                Motion::Drift { start, vel } => {
                    t.node.set_position(*start + *vel * t.age);
                    let a = (2.0 - 2.0 * u).min(1.0);
                    t.node.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
                }
                Motion::Mark { mark } => {
                    if let Some(m) = mark {
                        m.advance(dt);
                    }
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
    /// Starts a light pop (oldest slot reused).
    pub fn light_pop(&mut self, pos: V2, color: Color, energy: f32, life: f32) {
        let scale = crate::nodes::prefs::flash_scale();
        let share = if scale > 0.0 { flash_share() } else { 1.0 };
        self.flashes[self.next_flash] = LightFlash {
            pos: gv(pos),
            color,
            energy: energy * scale * share,
            age: 0.0,
            life,
            theirs: is_theirs(),
        };
        self.next_flash = (self.next_flash + 1) % FLASH_SLOTS;
    }

    /// Light pops still glowing, of whoever is to be seen.
    pub fn light_pops(&self) -> impl Iterator<Item = &LightFlash> {
        let all = super::display::shows_others();
        (self.flashes.iter()).filter(move |f| f.strength() > 0.02 && (all || !f.theirs))
    }

    fn add(&mut self, name: &'static str, mut node: Gd<Node2D>, life: f32, motion: Motion) {
        // Combat VFX are emissive (the layer's unshaded material): bright under the lighting.
        node.set_use_parent_material(true);
        inherit_material(&node.clone().upcast());
        if is_theirs() && node.get_visibility_layer() == 1 {
            node.set_visibility_layer(part::OTHERS);
        }
        self.base_mut().add_child(&node);
        *self.spawned.entry(name).or_default() += 1;
        self.items.push(Transient {
            node,
            age: 0.0,
            life,
            motion,
            hangs: None,
        });
    }

    /// Plays a one-shot effect sheet once at `pos` (`facing` < 0 mirrors it).
    pub fn play(&mut self, name: &'static str, row: &str, pos: V2, facing: f32) {
        let flip = if facing < 0.0 { -1.0 } else { 1.0 };
        self.try_sheet(name, name, row, pos, flip, Color::WHITE);
    }

    /// Plays row `row` of effect sheet `sheet_name` at `pos`; false if the sheet is missing.
    fn try_sheet(
        &mut self,
        label: &'static str,
        sheet_name: &str,
        row: &str,
        pos: V2,
        flip: f32,
        tint: Color,
    ) -> bool {
        let Some((mut s, base, def)) = sheet_sprite(sheet_name, row) else {
            return false;
        };
        // On whole pixels: the art is never drawn between two.
        s.set_position(gv(pos).round());
        s.set_scale(Vector2::new(flip, 1.0));
        let big = def.cell[0] * def.cell[1] >= BIG_BURST && !sheet_name.starts_with("slash_");
        let a = if BLOWS.iter().any(|b| sheet_name.starts_with(b)) {
            blow_alpha(big)
        } else if big {
            burst_alpha(flash_share())
        } else {
            1.0
        };
        s.set_self_modulate(Color::from_rgba(tint.r, tint.g, tint.b, tint.a * a));
        let motion = Motion::Sheet {
            base,
            frames: def.frames,
            fps: def.fps,
        };
        self.add(label, s.upcast(), def.duration(), motion);
        true
    }

    /// `who` stands at `feet` now: the effect of their running blow goes along.
    pub fn follow(&mut self, who: u32, feet: V2) {
        for t in &mut self.items {
            if let Some((w, off)) = t.hangs
                && w == who
                && t.age < HANGS
                && t.node.is_instance_valid()
            {
                t.node.set_position(gv(feet + off).round());
            }
        }
    }

    /// Slash arc for a swing in direction `dir` (x, y in -1..=1) from a character at `feet`.
    /// `weapon` is the class byte of `AttackStarted` (top bit: a charged heavy swing): every
    /// class has its own arc, as long as its hitbox.
    /// `trail`: how it hangs on the picture of a class with moves of its own. `who` swings:
    /// [`Self::follow`] keeps it with them.
    pub fn slash(
        &mut self,
        who: u32,
        feet: V2,
        dir: [i8; 2],
        weapon: u8,
        trail: Trail,
        tint: Color,
    ) {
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
        // Sheet anchor is the attacker's chest, ~16 px above the feet; rows are pre-drawn.
        let heavy = weapon & 0x80 != 0;
        let row = match (dir[1], heavy) {
            (-1, false) => "up",
            (1, false) => "down",
            (_, false) => "side",
            (-1, true) => "up_heavy",
            (1, true) => "down_heavy",
            (_, true) => "side_heavy",
        };
        let chest = V2::new(feet.x, feet.y - 16.0);
        let class = weapon_from_id(weapon & 0x7f);
        let (sheet, row) = match class {
            Some(class) => (slash_sheet(class), row),
            None => ("slash_arc", row.trim_end_matches("_heavy")),
        };
        let below = dir[1] == 0 && trail.back;
        // (Upside down about the middle of the blow, which is 2 px above the chest.)
        let up = if below { 4.0 } else { 0.0 };
        let at = chest + V2::new(trail.off[0] * flip, trail.off[1] - up);
        if self.try_sheet(name, sheet, row, at, flip, tint) {
            if let Some(t) = self.items.last_mut() {
                if below {
                    t.node.set_scale(Vector2::new(flip, -1.0));
                }
                t.hangs = Some((who, at - feet));
                t.age = trail.lead;
                if let (Motion::Sheet { base, fps, .. }, Ok(mut s)) =
                    (&t.motion, t.node.clone().try_cast::<Sprite2D>())
                {
                    s.set_frame(*base + (t.age * *fps + 0.01) as i32);
                }
            }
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

    /// A small friendly impact star (tools, bombs, throws).
    pub fn hit_spark(&mut self, pos: V2, dir: V2, crit: bool) {
        self.impact(pos, dir, crit, "hit_spark", "");
    }

    /// A weapon blow landing: its own star per kind of blow.
    pub fn weapon_hit(&mut self, pos: V2, dir: V2, crit: bool, class: Option<WeaponClass>) {
        self.impact(pos, dir, crit, "hit_sparks", blow_row(class));
    }

    /// A blow turned aside (a shield, a wall, a struck projectile).
    pub fn clank(&mut self, pos: V2, dir: V2) {
        self.impact(pos, dir, false, "hit_sparks", "clank");
    }

    fn impact(&mut self, pos: V2, dir: V2, crit: bool, sheet: &str, row: &str) {
        self.light_pop(
            pos,
            Color::from_rgba(1.0, 0.85, 0.6, 1.0),
            if crit { 1.2 } else { 0.7 },
            if crit { 0.22 } else { 0.14 },
        );
        let tint = if crit {
            Color::from_rgba8(255, 210, 90, 255)
        } else {
            Color::from_rgba8(255, 250, 230, 255)
        };
        let flip = if dir.x < 0.0 { -1.0 } else { 1.0 };
        let (sheet, row) = if crit {
            ("hit_sparks", "crit")
        } else {
            (sheet, row)
        };
        let drawn = self.try_sheet("hit_spark", sheet, row, pos, flip, Color::WHITE);
        if drawn && !crit {
            return;
        }
        if super::prefs::flash_scale() <= 0.0 {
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
        if drawn {
            return;
        }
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
        let flip = if f == 0.0 { 1.0 } else { f };
        let offset = if kind == Dust::Wall {
            V2::new(f * 5.0, -12.0)
        } else {
            V2::ZERO
        };
        let sheet_name = match kind {
            Dust::Land => "land_dust",
            Dust::Jump => "jump_dust",
            Dust::Dash => "dash_puff",
            Dust::Wall => "wall_dust",
        };
        if self.try_sheet(name, sheet_name, "", feet + offset, flip, Color::WHITE) {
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
        p.set_position(gv(feet + offset));
        self.add(name, p.upcast(), 0.5, Motion::Wait);
    }

    /// Water thrown up where a body breaks the surface (`strength` 0..1).
    pub fn splash(&mut self, pos: V2, strength: f32) {
        let k = strength.clamp(0.0, 1.0);
        let mut p = particles(
            6 + (k * 12.0) as i32,
            0.45,
            Color::from_rgba8(223, 245, 216, 220),
        );
        p.set_direction(Vector2::new(0.0, -1.0));
        p.set_spread(48.0);
        p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 40.0 + 30.0 * k);
        p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 80.0 + 90.0 * k);
        p.set_param_min(Parameter::SCALE, 1.0);
        p.set_param_max(Parameter::SCALE, 2.5);
        p.set_gravity(Vector2::new(0.0, 420.0));
        p.set_position(gv(pos));
        self.add("splash", p.upcast(), 0.6, Motion::Wait);
    }

    /// Enemy death: a burst of chunks in the enemy's colour plus a white pop.
    pub fn death_burst(&mut self, center: V2, tint: Color) {
        self.light_pop(center, Color::from_rgba(1.0, 0.9, 0.75, 1.0), 1.3, 0.35);
        let poof = V2::new(center.x, center.y + 4.0);
        let sheet = self.try_sheet("death_poof", "death_poof", "", poof, 1.0, Color::WHITE);
        // Chunks in the enemy's colour fly either way; the white pop only without the sheet.
        let mut p = particles(if sheet { 14 } else { 26 }, 0.7, tint);
        p.set_direction(Vector2::new(0.0, -1.0));
        p.set_spread(180.0);
        p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 60.0);
        p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 170.0);
        p.set_param_min(Parameter::SCALE, 2.0);
        p.set_param_max(Parameter::SCALE, 4.0);
        p.set_gravity(Vector2::new(0.0, 420.0));
        p.set_position(gv(center));
        self.add("death_burst", p.upcast(), 0.8, Motion::Wait);
        if sheet {
            return;
        }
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
        self.light_pop(
            feet - V2::new(0.0, 14.0),
            Color::from_rgba(0.6, 1.0, 0.7, 1.0),
            0.9,
            0.6,
        );
        if self.try_sheet("heal_aura", "heal_aura", "", feet, 1.0, Color::WHITE) {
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

    /// Coins knocked out of a purse, on their way to whoever took them.
    pub fn coins_fly(&mut self, from: V2, to: V2) {
        for i in 0..5 {
            let mut c = Polygon2D::new_alloc();
            c.set_polygon(&circle(2.5, 6));
            c.set_color(super::theme::COL_COIN);
            let start = gv(from) + Vector2::new(i as f32 * 3.0 - 6.0, (i % 3) as f32 * -4.0);
            c.set_position(start);
            let life = 0.3 + 0.06 * i as f32;
            let vel = (gv(to) - start) / life;
            self.add("coins_fly", c.upcast(), life, Motion::Drift { start, vel });
        }
    }

    /// The `burst` row of an enemy projectile's sheet, where it broke.
    pub fn shot_burst(&mut self, at: V2, key: &str) {
        use super::sheet_sprite::{ENEMIES_MANIFEST, SheetSprite};
        let Some(s) = SheetSprite::new(ENEMIES_MANIFEST, key, "burst") else {
            return;
        };
        let Some(a) = s.def.animations.get("burst").cloned() else {
            s.sprite.free();
            return;
        };
        self.light_pop(at, Color::from_rgba(0.9, 1.0, 0.5, 1.0), 0.9, 0.3);
        let mut sprite = s.sprite;
        sprite.set_position(gv(at));
        let motion = Motion::Sheet {
            base: (a.row * s.def.columns + a.col) as i32,
            frames: a.frames,
            fps: a.fps,
        };
        let life = a.frames as f32 / a.fps.max(1.0);
        self.add("shot_burst", sprite.upcast(), life, motion);
    }

    /// A choir's chord: lit notes drift up and out.
    pub fn notes(&mut self, at: V2) {
        self.light_pop(at, Color::from_rgba(0.9, 1.0, 0.5, 1.0), 1.0, 0.7);
        for i in 0..5 {
            let a = (i as f32 - 2.0) * 0.45;
            let vel = Vector2::new(a.sin() * 46.0, -a.cos() * 40.0 - 8.0);
            let mut root = Node2D::new_alloc();
            let start = gv(at);
            root.set_position(start);
            let key = "brinechoir_note";
            let first = super::sheet_sprite::manifest(super::sheet_sprite::ENEMIES_MANIFEST)
                .get(key)
                .and_then(|d| d.animations.keys().next().cloned());
            let sheet = first.and_then(|a| {
                super::sheet_sprite::SheetSprite::new(
                    super::sheet_sprite::ENEMIES_MANIFEST,
                    key,
                    &a,
                )
            });
            if let Some(mut n) = sheet {
                // (Different frames, so the notes differ.)
                n.advance(i as f32 * 0.13);
                root.add_child(&n.sprite);
            } else {
                let mut dot = Polygon2D::new_alloc();
                dot.set_polygon(&super::rect_points([-1.5, -1.5, 3.0, 3.0]));
                dot.set_color(Color::from_rgba8(230, 255, 128, 255));
                root.add_child(&dot);
            }
            self.add("note", root, 0.9, Motion::Drift { start, vel });
        }
    }

    /// Level-up burst at the feet: the big one on a milestone (every tenth level of a skill),
    /// its small everyday cousin otherwise.
    pub fn level_up(&mut self, feet: V2, milestone: bool) {
        self.light_pop(
            feet - V2::new(0.0, 16.0),
            Color::from_rgba(1.0, 0.9, 0.55, 1.0),
            if milestone { 1.3 } else { 0.9 },
            0.8,
        );
        let name = if milestone { "level_up" } else { "skill_up" };
        self.play(name, "", feet, 1.0);
    }

    /// An ally (or we) back on their feet.
    pub fn revive(&mut self, feet: V2) {
        self.light_pop(
            feet - V2::new(0.0, 16.0),
            Color::from_rgba(1.0, 0.75, 0.5, 1.0),
            1.1,
            0.7,
        );
        self.play("revive", "", feet, 1.0);
    }

    /// Something hostile arrives. (Not the heal sparkle: that one belongs to friends.)
    pub fn enemy_spawn(&mut self, feet: V2) {
        self.light_pop(
            feet - V2::new(0.0, 12.0),
            Color::from_rgba(0.75, 0.4, 0.9, 1.0),
            0.7,
            0.4,
        );
        self.play("enemy_spawn", "", feet, 1.0);
    }

    /// A shot ends against the level: ours in a round teal ring, theirs in ember shards.
    pub fn shot_end(&mut self, pos: V2, friendly: bool) {
        let (name, col) = if friendly {
            ("projectile_impact", Color::from_rgba(0.6, 1.0, 0.95, 1.0))
        } else {
            ("hostile_impact", Color::from_rgba(1.0, 0.6, 0.35, 1.0))
        };
        self.light_pop(pos, col, 0.6, 0.14);
        self.play(name, "", pos, 1.0);
    }

    /// Damage number from the `damage_digits` glyph sheet; false if the sheet is missing.
    fn sheet_number(
        &mut self,
        start: Vector2,
        text: &str,
        row: &str,
        scale: f32,
        life: f32,
        rise: f32,
    ) -> bool {
        let Some(def) = sheet("damage_digits") else {
            return false;
        };
        let cells = def.glyph_cells(text);
        if cells.is_empty() {
            return false;
        }
        let advance = def.advance.unwrap_or(def.cell[0] as f32);
        let width = advance * (cells.len() as f32 - 1.0);
        let mut root = Node2D::new_alloc();
        for (i, cell) in cells.iter().enumerate() {
            let Some((mut g, base, _)) = sheet_sprite("damage_digits", row) else {
                return false;
            };
            g.set_frame(base + *cell as i32);
            g.set_offset(Vector2::new(
                -(def.cell[0] as f32) / 2.0,
                -(def.cell[1] as f32) / 2.0,
            ));
            g.set_position(Vector2::new(i as f32 * advance - width / 2.0, 0.0));
            root.add_child(&g);
        }
        root.set_scale(Vector2::new(scale, scale));
        root.set_position(start);
        root.set_visibility_layer(part::NEVER);
        self.add("damage_number", root, life, Motion::Rise { start, rise });
        true
    }

    /// Floating damage number above `pos`. Crits are bolder, warmer and end in "!".
    pub fn damage_number(
        &mut self,
        pos: V2,
        amount: i32,
        crit: bool,
        against_player: bool,
        life: f32,
        rise: f32,
    ) {
        // Player setting: damage numbers can be turned off.
        if !super::prefs::damage_numbers() {
            return;
        }
        // Small horizontal scatter so simultaneous numbers don't overlap.
        let scatter = ((amount * 37) % 9 - 4) as f32;
        let at = gv(pos) + Vector2::new(scatter, 0.0);
        let row = match (against_player, crit) {
            (true, _) => "player_hurt",
            (false, true) => "crit",
            (false, false) => "damage",
        };
        let (scale, l2, r2) = if crit {
            // (Its own bold, slanted digits: scaled ones would smear their pixels.)
            (1.0, life * 1.3, rise * 1.3)
        } else {
            (1.0, life, rise)
        };
        if self.sheet_number(at, &damage_text(amount, crit), row, scale, l2, r2) {
            return;
        }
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
        crate::nodes::theme::text_shadow(&mut l);
        l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        l.set_size(Vector2::new(40.0, 14.0));
        l.set_position(Vector2::new(-20.0, -7.0));
        let mut root = Node2D::new_alloc();
        root.add_child(&l);
        // Small horizontal scatter so simultaneous numbers don't overlap.
        let jitter = ((amount * 37) % 9 - 4) as f32;
        let start = gv(pos) + Vector2::new(jitter, 0.0);
        root.set_position(start);
        root.set_visibility_layer(part::NEVER);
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
        // Ping wheel kinds (`logic/party.rs`): here, help, loot, danger.
        let k = crate::logic::party::ping_kind(kind);
        let glyph = match kind {
            1 => "HELP!",
            3 => "LOOT",
            4 => "DANGER",
            _ => "HERE",
        };
        let color = Color::from_rgba8(k.rgb[0], k.rgb[1], k.rgb[2], 255);
        let mut l = Label::new_alloc();
        l.set_text(&format!("{glyph}\n{who}"));
        l.add_theme_font_size_override("font_size", 8);
        l.add_theme_color_override("font_color", color);
        l.add_theme_color_override("font_outline_color", Color::from_rgba8(0, 0, 0, 255));
        l.add_theme_constant_override("outline_size", 3);
        crate::nodes::theme::text_shadow(&mut l);
        l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        l.set_size(Vector2::new(60.0, 22.0));
        l.set_position(Vector2::new(-30.0, -48.0));
        // A marker on the spot itself, one shape per kind (the label floats above it).
        let mark = LoopSprite::new(
            "ping_marks",
            match kind {
                1 => "help",
                3 => "loot",
                4 => "danger",
                _ => "here",
            },
        );
        l.set_material(&super::lighting::unshaded_material());
        let mut root = Node2D::new_alloc();
        if let Some(m) = &mark {
            root.add_child(&m.sprite);
        }
        root.add_child(&l);
        root.set_position(gv(pos).round());
        root.set_visibility_layer(part::NAMES);
        self.add(
            "ping",
            root,
            crate::logic::party::PING_SECS,
            Motion::Mark { mark },
        );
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

/// The slash sheet of a weapon class.
fn slash_sheet(class: WeaponClass) -> &'static str {
    match class {
        WeaponClass::ShortBlade => "slash_short_blade",
        WeaponClass::LongBlade => "slash_long_blade",
        WeaponClass::Hammer => "slash_hammer",
        WeaponClass::Spear => "slash_spear",
        WeaponClass::Dagger => "slash_dagger",
        WeaponClass::Axe => "slash_axe",
        WeaponClass::Staff => "slash_staff",
        WeaponClass::Scythe => "slash_scythe",
        // (They loose shots, `game/ranged.rs`; never drawn as a slash.)
        WeaponClass::Bow | WeaponClass::Arbalest | WeaponClass::Sling => "slash_arc",
        // (Nor do focuses, `game/magic.rs`.)
        WeaponClass::Wisplamp | WeaponClass::Spindle | WeaponClass::Censer => "slash_arc",
    }
}

/// How a weapon class lands: row of `hit_sparks`.
fn blow_row(class: Option<WeaponClass>) -> &'static str {
    match class {
        Some(
            WeaponClass::Hammer
            | WeaponClass::Staff
            | WeaponClass::Sling
            | WeaponClass::Wisplamp
            | WeaponClass::Censer,
        )
        | None => "blunt",
        Some(
            WeaponClass::Spear
            | WeaponClass::Dagger
            | WeaponClass::Bow
            | WeaponClass::Arbalest
            | WeaponClass::Spindle,
        ) => "pierce",
        Some(_) => "blade",
    }
}

fn particles(amount: i32, lifetime: f64, color: Color) -> Gd<CpuParticles2D> {
    let mut p = CpuParticles2D::new_alloc();
    // Settings -> Graphics -> Particles (0 = none: one invisible particle, the burst's
    // node and timer stay as they are).
    let k = super::prefs::particles();
    let n = (amount as f32 * k).round() as i32;
    if n < 1 {
        p.set_visible(false);
    }
    p.set_amount(n.max(1));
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
