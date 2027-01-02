//! Lights and atmosphere: the 2D lighting model of a play session.
//!
//! - **Ambient**: a `CanvasModulate` darkens the world canvas to a per-biome ambient colour (the
//!   HUD and menus live on canvas layers and are not affected). Boss fights shift it by phase.
//! - **Lights**: a fixed pool of `PointLight2D` (additive, no shadows) is assigned every frame to
//!   the most relevant light *sources* in view: every player's lantern first (the local player and
//!   each remote player are moving lights), then bosses, then static sources (lanterns, crystals,
//!   furnaces, shrines, waypoints...) by distance to the view centre. Sources are plain structs in
//!   reused vectors, so the per-frame work allocates nothing and costs O(sources); the number of
//!   real lights never exceeds the pool (quality setting: 8 or 20).
//! - **No overexposure**: lit art uses a material with a `light()` function
//!   (`shaders/soft_light.gdshaderinc`: tiles, props and furniture through [`soft_material`],
//!   characters and enemies in the hit-flash shader) and the pool's lights use the MIX blend: a
//!   light takes a pixel towards a ceiling below white, with a shoulder for bright colours, so
//!   painted ramps survive next to a lantern and overlapping lanterns don't add up past it.
//! - **Emissives**: things that must stay readable (VFX, projectiles, telegraphs, glow overlays)
//!   use [`unshaded_material`] (ignores the ambient darkening). Characters and enemies use the
//!   hit-flash shader, which partially undoes the ambient through the global shader uniform
//!   `lantern_lift` (1 / ambient per channel) so they always read against the darkened world.
//! - **Ambient particles** per biome (spores and dust, crystal motes, embers and ash) follow the
//!   view; see [`Ambience`].
//!
//! Light textures come from `tools/artgen/redraw/lights.py` (`assets/lights/`): banded,
//! dithered falloffs drawn at scale 1 so light pools look like pixel art.

use std::cell::RefCell;

use godot::classes::canvas_item_material::{BlendMode, LightMode};
use godot::classes::cpu_particles_2d::{EmissionShape, Parameter};
use godot::classes::light_2d::BlendMode as LightBlend;
use godot::classes::{
    CanvasItem, CanvasItemMaterial, CanvasModulate, CpuParticles2D, DisplayServer, Gradient, Node,
    Node2D, PointLight2D, RenderingServer, ShaderMaterial, Sprite2D, Texture2D,
};
use godot::prelude::*;

use super::props::PropLight;
use crate::logic::math::V2;
use crate::logic::prefs::LightingQuality;
use crate::logic::zone::{Biome, ZoneDef, cell_feet};

/// Name of the global shader uniform (declared in `project.godot`, `[shader_globals]`).
const LIFT_UNIFORM: &str = "lantern_lift";
/// The same: how much of the light around them characters and foes take.
const PART_UNIFORM: &str = "lamp_part";
/// Round the Low Lamp: all of them stand in it all the time, and would end up in its pale yellow.
const LANDING_PART: f32 = 0.3;

/// All light energies are multiplied by this (the textures are dark-biased: unlit rock is
/// dim, so lights need headroom to read).
const ENERGY_SCALE: f32 = 1.8;

/// Pool sizes per quality.
const POOL_HIGH: usize = 20;
const POOL_LOW: usize = 8;

/// Light texture sizes (radius in px at scale 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightSize {
    Glint,
    Small,
    Medium,
    Large,
}

impl LightSize {
    fn index(self) -> usize {
        match self {
            LightSize::Glint => 0,
            LightSize::Small => 1,
            LightSize::Medium => 2,
            LightSize::Large => 3,
        }
    }
    pub(super) fn radius(self) -> f32 {
        match self {
            LightSize::Glint => 16.0,
            LightSize::Small => 48.0,
            LightSize::Medium => 80.0,
            LightSize::Large => 128.0,
        }
    }
}

const TEXTURES: [&str; 4] = [
    "res://assets/lights/light_glint.png",
    "res://assets/lights/light_s.png",
    "res://assets/lights/light_m.png",
    "res://assets/lights/light_l.png",
];

/// One light source (static or for this frame).
#[derive(Debug, Clone, Copy)]
pub struct Source {
    pub pos: Vector2,
    pub color: Color,
    pub energy: f32,
    pub size: LightSize,
    /// Flicker amplitude (0 = steady; fire ~0.06-0.1, kept subtle).
    pub flicker: f32,
    /// Phase seed for the flicker.
    pub seed: f32,
    /// Lower sorts first (players < bosses < the rest).
    pub tier: u8,
    /// Prop index whose activated state switches this light between `energy` and `dim`.
    prop: Option<usize>,
    dim: f32,
    /// Strength of the additive glow sprite drawn around the source (the light in the air,
    /// which reads even where there is no surface to light). 0 = none.
    pub halo: f32,
    /// It takes one of the colours of the region's crystals, if the region has some (`Air::facet`).
    facet: bool,
}

impl Source {
    pub fn new(pos: Vector2, color: Color, energy: f32, size: LightSize) -> Self {
        Self {
            pos,
            color,
            energy,
            size,
            flicker: 0.0,
            seed: (pos.x * 0.137 + pos.y * 0.071).fract() * 50.0,
            tier: 2,
            prop: None,
            dim: 0.0,
            halo: 0.2,
            facet: false,
        }
    }
    pub fn halo(mut self, h: f32) -> Self {
        self.halo = h;
        self
    }
    pub fn flicker(mut self, f: f32) -> Self {
        self.flicker = f;
        self
    }
    pub fn tier(mut self, t: u8) -> Self {
        self.tier = t;
        self
    }
}

/// A player's lantern (local or remote): warm, large, gently swaying.
pub fn lantern(feet: Vector2, seed: f32) -> Source {
    let mut s = Source::new(
        feet + Vector2::new(0.0, -18.0),
        Color::from_rgba(1.0, 0.8, 0.55, 1.0),
        0.95,
        LightSize::Large,
    )
    .flicker(0.035)
    .tier(0)
    .halo(0.2);
    s.seed = seed;
    s
}

/// Whose light a boss fight is lit by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BossLight {
    #[default]
    Lantern,
    Kiln,
    /// The Falselight's lime-gold lamp over black water.
    Beacon,
    /// The Counterpoise's star-white eye over the dusk.
    Scales,
    /// The butter-yellow light somebody left burning in the Caretaker's ribs.
    NightLight,
}

/// Mood of the scene on top of the biome ambient (boss phases).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Mood {
    #[default]
    Calm,
    /// A boss fight: `phase` from 1, in the boss's own light.
    Boss { phase: u8, light: BossLight },
    /// A Lantern Trial's gloom: the room is dark but for the lantern (`game/trials.rs`).
    Gloam,
    /// A lodging's lighting mood (`logic::lodging::catalog::MOODS`).
    Lodge(u8),
}

thread_local! {
    static GLOW_MAP: RefCell<Option<Gd<ShaderMaterial>>> = const { RefCell::new(None) };
    static UNSHADED: RefCell<Option<Gd<CanvasItemMaterial>>> = const { RefCell::new(None) };
    static ADDITIVE: RefCell<Option<Gd<CanvasItemMaterial>>> = const { RefCell::new(None) };
    static SOFT: RefCell<Option<Gd<ShaderMaterial>>> = const { RefCell::new(None) };
    static GIANT: RefCell<Option<Gd<ShaderMaterial>>> = const { RefCell::new(None) };
}

/// Shared material of lit world art (tiles, props, furniture): lights brighten it without
/// clipping. Everything lit needs it (or the hit-flash shader).
pub fn soft_material() -> Gd<ShaderMaterial> {
    SOFT.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| super::fx::shader_material("res://shaders/soft_light.gdshader"))
            .clone()
    })
}

/// The same for Old Fathom: eight players' lanterns before its pale face leave the face a face.
pub fn giant_material() -> Gd<ShaderMaterial> {
    GIANT.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| {
                let mut m = super::fx::shader_material("res://shaders/soft_light.gdshader");
                m.set_shader_parameter("most", &0.42f32.to_variant());
                m
            })
            .clone()
    })
}

/// Gives [`soft_material`] to every descendant of `node` that has no look of its own.
pub fn soften(node: &Gd<Node>) {
    for child in node.get_children().iter_shared() {
        if let Ok(mut ci) = child.clone().try_cast::<CanvasItem>()
            && ci.get_material().is_none()
            && !ci.get_use_parent_material()
        {
            ci.set_material(&soft_material());
        }
        soften(&child);
    }
}

/// Shared material of the foes' glow maps: as [`unshaded_material`], and only the piece of the file that belongs to
/// the frame (`sheet_sprite::show_frame` says which).
pub fn glow_map_material() -> Gd<ShaderMaterial> {
    GLOW_MAP.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| super::fx::shader_material("res://shaders/glow_map.gdshader"))
            .clone()
    })
}

/// Shared material for emissive things: ignores the ambient darkening and lights.
pub fn unshaded_material() -> Gd<CanvasItemMaterial> {
    UNSHADED.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| {
                let mut mat = CanvasItemMaterial::new_gd();
                mat.set_light_mode(LightMode::UNSHADED);
                mat
            })
            .clone()
    })
}

/// Shared material for glows: additive and unshaded (sparks, light shafts, auras).
pub fn additive_material() -> Gd<CanvasItemMaterial> {
    ADDITIVE.with(|m| {
        m.borrow_mut()
            .get_or_insert_with(|| {
                let mut mat = CanvasItemMaterial::new_gd();
                mat.set_light_mode(LightMode::UNSHADED);
                mat.set_blend_mode(BlendMode::ADD);
                mat
            })
            .clone()
    })
}

/// Drops the shared materials (call at exit).
pub fn release() {
    UNSHADED.with(|m| *m.borrow_mut() = None);
    GLOW_MAP.with(|m| *m.borrow_mut() = None);
    ADDITIVE.with(|m| *m.borrow_mut() = None);
    SOFT.with(|m| *m.borrow_mut() = None);
    GIANT.with(|m| *m.borrow_mut() = None);
    set_lift(Color::WHITE);
    set_part(1.0);
}

fn set_part(part: f32) {
    RenderingServer::singleton().global_shader_parameter_set(PART_UNIFORM, &part.to_variant());
}

fn set_lift(ambient: Color) {
    let inv = |c: f32| (1.0 / c.max(0.3)).min(3.0);
    RenderingServer::singleton().global_shader_parameter_set(
        LIFT_UNIFORM,
        &Vector3::new(inv(ambient.r), inv(ambient.g), inv(ambient.b)).to_variant(),
    );
}

/// Base ambient colour per biome (what unlit rock is multiplied by).
pub fn biome_ambient(biome: Biome, hub: bool) -> Color {
    let c = match biome {
        Biome::Ruins => Color::from_rgba(0.5, 0.47, 0.6, 1.0),
        Biome::Crystal => Color::from_rgba(0.42, 0.48, 0.64, 1.0),
        Biome::Foundry => Color::from_rgba(0.52, 0.44, 0.47, 1.0),
        // The Galewell: cold dawn-teal air, pale stone.
        Biome::Gale => Color::from_rgba(0.5, 0.56, 0.62, 1.0),
        // The Slackwater: sunless green-black air over the drowned lights.
        Biome::Tide => Color::from_rgba(0.44, 0.52, 0.48, 1.0),
        // The Plumbless: an orchid dusk that comes from below.
        Biome::Dusk => Color::from_rgba(0.56, 0.47, 0.6, 1.0),
        // The Eaves: a pale dusty morning, high and open: the one bright region.
        Biome::Eaves => Color::from_rgba(0.87, 0.83, 0.85, 1.0),
    };
    if hub {
        // The town is kept brighter: lamps everywhere, a safe place.
        Color::from_rgba(c.r * 1.12, c.g * 1.12, c.b * 1.08, 1.0)
    } else {
        c
    }
}

fn mood_tint(m: Mood, t: f32) -> Color {
    match m {
        Mood::Calm => Color::WHITE,
        Mood::Gloam => Color::from_rgba(0.5, 0.5, 0.62, 1.0),
        // Lanternlight, Moonlit, Bright Morning, Candle Dusk.
        Mood::Lodge(0) => Color::from_rgba(1.25, 1.12, 0.95, 1.0),
        Mood::Lodge(1) => Color::from_rgba(0.85, 0.95, 1.25, 1.0),
        Mood::Lodge(2) => Color::from_rgba(1.5, 1.45, 1.35, 1.0),
        Mood::Lodge(_) => Color::from_rgba(0.95, 0.78, 0.68, 1.0),
        Mood::Boss { phase, light } => {
            let p = f32::from(phase.clamp(1, 3) - 1);
            // A slow pulse in the last phase.
            let pulse = if phase >= 3 && super::prefs::flash_scale() > 0.0 {
                0.04 * (t * 2.2).sin()
            } else {
                0.0
            };
            if light == BossLight::Beacon {
                // The harbour darkens around the false lamp, greener with every crack.
                Color::from_rgba(
                    0.95 - 0.07 * p + pulse,
                    1.0 - 0.02 * p + pulse,
                    0.92 - 0.07 * p,
                    1.0,
                )
            } else if light == BossLight::Scales {
                // The dusk deepens to plum around the eye.
                Color::from_rgba(
                    0.99 - 0.02 * p + pulse,
                    0.95 - 0.05 * p + pulse,
                    1.03 - 0.01 * p + pulse,
                    1.0,
                )
            } else if light == BossLight::NightLight {
                // The loft greys as it tidies; bare, its light is the warmest thing in the room.
                Color::from_rgba(
                    0.98 - 0.04 * p + pulse,
                    0.95 - 0.05 * p + pulse,
                    0.98 - 0.05 * p,
                    1.0,
                )
            } else if light == BossLight::Kiln {
                // The kiln heats up: redder, darker blues.
                Color::from_rgba(1.0 + 0.04 * p + pulse, 0.93 - 0.07 * p, 0.88 - 0.1 * p, 1.0)
            } else {
                // The lantern dims: colder and darker around the Colossus.
                Color::from_rgba(
                    0.95 - 0.07 * p + pulse,
                    0.95 - 0.05 * p,
                    1.0 - 0.02 * p,
                    1.0,
                )
            }
        }
    }
}

fn deco_light(biome: Biome, name: &str, at: Vector2) -> Option<Source> {
    let warm = Color::from_rgba(1.0, 0.72, 0.4, 1.0);
    let ember = Color::from_rgba(1.0, 0.5, 0.22, 1.0);
    Some(match (biome, name) {
        (Biome::Foundry, "lantern") => {
            Source::new(at, ember, 0.85, LightSize::Medium).flicker(0.08)
        }
        (Biome::Foundry, "crystal") => Source::new(at, ember, 0.6, LightSize::Small).flicker(0.05),
        (Biome::Foundry, "mushrooms") => {
            Source::new(at, ember, 0.55, LightSize::Small).flicker(0.06)
        }
        // Galewell: wind-chime lanterns burn a cold teal; mushrooms are pale rose lichen.
        (Biome::Gale, "lantern") => Source::new(
            at,
            Color::from_rgba(0.62, 0.95, 0.92, 1.0),
            0.8,
            LightSize::Medium,
        )
        .flicker(0.05),
        (Biome::Gale, "crystal") => Source::new(
            at,
            Color::from_rgba(0.75, 0.95, 1.0, 1.0),
            0.55,
            LightSize::Small,
        ),
        (Biome::Gale, "mushrooms") => Source::new(
            at,
            Color::from_rgba(1.0, 0.7, 0.78, 1.0),
            0.45,
            LightSize::Small,
        ),
        // Slackwater: drowned lights burn a pale lime-gold, salt crystals catch it.
        (Biome::Tide, "lantern") => Source::new(
            at,
            Color::from_rgba(0.88, 1.0, 0.5, 1.0),
            0.85,
            LightSize::Medium,
        )
        .flicker(0.04),
        (Biome::Tide, "crystal") => Source::new(
            at,
            Color::from_rgba(1.0, 0.92, 0.8, 1.0),
            0.45,
            LightSize::Small,
        ),
        (Biome::Tide, "mushrooms") => Source::new(
            at,
            Color::from_rgba(0.72, 1.0, 0.45, 1.0),
            0.55,
            LightSize::Small,
        )
        .flicker(0.03),
        // Plumbless: pale starlight in every lamp, nothing burns.
        (Biome::Dusk, "lantern") => Source::new(
            at,
            Color::from_rgba(1.0, 0.95, 0.76, 1.0),
            0.8,
            LightSize::Medium,
        )
        .flicker(0.02),
        (Biome::Dusk, "crystal") => Source::new(
            at,
            Color::from_rgba(0.92, 0.84, 1.0, 1.0),
            0.5,
            LightSize::Small,
        ),
        (Biome::Dusk, "mushrooms") => Source::new(
            at,
            Color::from_rgba(1.0, 0.92, 0.72, 1.0),
            0.45,
            LightSize::Small,
        ),
        // The Eaves: candle stubs and slits, all of them butter yellow.
        (Biome::Eaves, "lantern" | "crystal" | "mushrooms") => {
            let small = name != "lantern";
            let size = if small {
                LightSize::Small
            } else {
                LightSize::Medium
            };
            let energy = if small { 0.4 } else { 0.7 };
            Source::new(at, Color::from_rgba(0.973, 0.91, 0.675, 1.0), energy, size).flicker(0.04)
        }
        (Biome::Crystal, "lantern") => Source::new(
            at,
            Color::from_rgba(0.6, 0.85, 1.0, 1.0),
            0.8,
            LightSize::Medium,
        )
        .flicker(0.02),
        (Biome::Crystal, "crystal") => Source::new(
            at,
            Color::from_rgba(0.55, 0.9, 1.0, 1.0),
            0.65,
            LightSize::Small,
        ),
        (Biome::Crystal, "mushrooms") => Source::new(
            at,
            Color::from_rgba(0.85, 0.55, 1.0, 1.0),
            0.55,
            LightSize::Small,
        ),
        (_, "lantern") => Source::new(at, warm, 0.85, LightSize::Medium).flicker(0.07),
        (_, "crystal") => Source::new(
            at,
            Color::from_rgba(0.5, 1.0, 0.9, 1.0),
            0.55,
            LightSize::Small,
        ),
        (_, "mushrooms") => Source::new(
            at,
            Color::from_rgba(0.6, 1.0, 0.65, 1.0),
            0.45,
            LightSize::Small,
        ),
        _ => return None,
    })
}

/// A shrine's fire takes a little of the air it burns in, so the stone under it keeps its colours.
fn shrine_glow(biome: Biome) -> Color {
    let (r, g, b) = match biome {
        Biome::Ruins => (0.6, 0.9, 1.0),
        Biome::Crystal => (0.62, 0.8, 1.0),
        Biome::Foundry => (0.72, 0.82, 0.76),
        Biome::Gale => (0.66, 0.82, 0.76),
        Biome::Tide => (0.72, 1.0, 0.78),
        Biome::Dusk => (0.82, 0.84, 1.0),
        Biome::Eaves => (0.9, 0.9, 0.96),
    };
    Color::from_rgb(r, g, b)
}

/// The lantern gold that swells around a rest, leaning to the biome's own warm light.
pub fn rest_glow(biome: Biome) -> Color {
    let (r, g, b) = match biome {
        Biome::Ruins => (1.0, 0.8, 0.45),
        Biome::Crystal => (1.0, 0.8, 0.72),
        Biome::Foundry => (1.0, 0.7, 0.34),
        Biome::Gale => (1.0, 0.82, 0.62),
        Biome::Tide => (0.95, 0.95, 0.48),
        Biome::Dusk => (1.0, 0.9, 0.66),
        Biome::Eaves => (1.0, 0.9, 0.62),
    };
    Color::from_rgb(r, g, b)
}

fn prop_light(kind: PropLight, biome: Biome, feet: Vector2) -> Source {
    let ember = Color::from_rgba(1.0, 0.52, 0.22, 1.0);
    let starlight = Color::from_rgba(0.98, 0.95, 0.77, 1.0);
    let (off, color, energy, dim, size, flicker) = match kind {
        PropLight::Shrine => (
            -22.0,
            shrine_glow(biome),
            0.95,
            0.35,
            LightSize::Medium,
            0.02,
        ),
        PropLight::Waypoint => (
            -38.0,
            Color::from_rgba(1.0, 0.85, 0.5, 1.0),
            1.1,
            0.25,
            LightSize::Large,
            0.04,
        ),
        PropLight::Forge => (-12.0, ember, 1.0, 1.0, LightSize::Large, 0.09),
        PropLight::Merchant => (
            -26.0,
            Color::from_rgba(1.0, 0.8, 0.5, 1.0),
            0.7,
            0.7,
            LightSize::Medium,
            0.05,
        ),
        PropLight::Market => (
            -33.0,
            Color::from_rgba(1.0, 0.8, 0.5, 1.0),
            0.45,
            0.45,
            LightSize::Small,
            0.05,
        ),
        PropLight::Vent => (-4.0, ember, 0.35, 0.35, LightSize::Small, 0.1),
        PropLight::Furnace => (-14.0, ember, 1.15, 1.15, LightSize::Large, 0.1),
        PropLight::HarbourLamp => (
            -34.0,
            Color::from_rgba(0.88, 1.0, 0.5, 1.0),
            0.8,
            0.8,
            LightSize::Medium,
            0.05,
        ),
        PropLight::DrownedLight => (
            -4.0,
            Color::from_rgba(0.9, 1.0, 0.5, 1.0),
            0.6,
            0.6,
            LightSize::Small,
            0.06,
        ),
        // (It hangs: its flame is below the cell it is fixed in.)
        PropLight::HungLamp => (19.0, starlight, 0.8, 0.8, LightSize::Medium, 0.04),
        PropLight::StarJar => (-5.0, starlight, 0.5, 0.5, LightSize::Small, 0.05),
        PropLight::Crucible => (-12.0, ember, 0.9, 0.9, LightSize::Medium, 0.08),
    };
    let mut s = Source::new(feet + Vector2::new(0.0, off), color, energy, size).flicker(flicker);
    s.dim = dim;
    s
}

/// The lighting rig of a play session (one per session, re-targeted per zone).
pub struct Lighting {
    canvas: Gd<CanvasModulate>,
    lights_root: Gd<Node2D>,
    pool: Vec<Gd<PointLight2D>>,
    /// One additive glow sprite per pool slot.
    halos: Vec<Gd<Sprite2D>>,
    /// Pool slot -> what it showed last frame (texture index), to skip redundant texture sets.
    shown: Vec<Option<usize>>,
    textures: [Option<Gd<Texture2D>>; 4],
    statics: Vec<Source>,
    dynamics: Vec<Source>,
    /// Candidate list, reused every frame: (sort key, index; dynamics are offset by `statics`).
    order: Vec<(f32, u32)>,
    base_ambient: Color,
    /// The zone's light in the usual world.
    usual: Color,
    ambient: Color,
    mood: Mood,
    time: f32,
    quality: LightingQuality,
    /// Settings -> Graphics -> Ambient effects (particles and flicker).
    ambient_on: bool,
    ambience: Option<Ambience>,
    /// Ambient brightness dip (boss intro), 0 = none.
    dip: f32,
    /// Somebody has put out the lights (the Snuffer): whether, and how far it has come, 0 to 1.
    dark: bool,
    darkness: f32,
    /// Shade, mist and what lives in it (`nodes/atmosphere.rs`), and what it is told each frame: the
    /// lights that burn, who moves about, and what has to be seen (with the room it wants).
    air: Option<super::atmosphere::Air>,
    glows: Vec<crate::logic::atmosphere::Glow>,
    pub(super) bodies: Vec<(V2, V2)>,
    pub(super) clear: Vec<crate::logic::atmosphere::Clear>,
    /// What front shapes must not cover, besides that; how solid the secret walls are; whether the view
    /// shows more than its 640x360 (zoomed out); the chests opened.
    pub(super) seen: Vec<V2>,
    pub(super) walls: Vec<f32>,
    pub(super) whole: bool,
    /// The weather, and the water it falls on (from x, to x, its surface, its bed).
    pub(super) sky: super::weather::Sky,
    pub(super) waters: Vec<[f32; 4]>,
    /// Test hook `--contrast-shots`: lights that burn on though whoever carried them is taken away.
    pub(super) left: Vec<Source>,
    /// A photo shows these cells as rock (`logic/photo/veil.rs`): no light from in there.
    pub(super) veil: Option<std::rc::Rc<std::collections::HashSet<(i32, i32)>>>,
}

/// The lights go out, and come back, over this long (no flash).
const DARK_EASE: f32 = 0.4;
/// What is left of the ambient light in the dark, and with the lighting turned off.
const DARK_AMBIENT: f32 = 0.16;
const DARK_FLAT: f32 = 0.5;
/// How far a player's lantern reaches in it.
const DARK_POOL: f32 = 0.55;

impl Lighting {
    pub fn new(world_root: &mut Gd<Node2D>) -> Self {
        let mut canvas = CanvasModulate::new_alloc();
        canvas.set_name("Ambient");
        canvas.set_color(Color::WHITE);
        world_root.add_child(&canvas);
        let mut lights_root = Node2D::new_alloc();
        lights_root.set_name("Lights");
        world_root.add_child(&lights_root);
        let textures = TEXTURES.map(|p| godot::tools::try_load::<Texture2D>(p).ok());
        if textures.iter().any(Option::is_none) {
            godot_warn!("[light] light textures missing under res://assets/lights/");
        }
        let mut pool = Vec::with_capacity(POOL_HIGH);
        let mut halos = Vec::with_capacity(POOL_HIGH);
        for i in 0..POOL_HIGH {
            let mut l = PointLight2D::new_alloc();
            l.set_name(&format!("L{i}"));
            l.set_visible(false);
            l.set_shadow_enabled(false);
            l.set_texture_scale(1.0);
            l.set_blend_mode(LightBlend::MIX);
            lights_root.add_child(&l);
            pool.push(l);
            let mut h = Sprite2D::new_alloc();
            h.set_visible(false);
            h.set_material(&additive_material());
            h.set_z_index(super::zone_view::z::PROPS);
            lights_root.add_child(&h);
            halos.push(h);
        }
        Self {
            canvas,
            lights_root,
            pool,
            halos,
            shown: vec![None; POOL_HIGH],
            textures,
            statics: Vec::with_capacity(64),
            dynamics: Vec::with_capacity(32),
            order: Vec::with_capacity(96),
            base_ambient: Color::WHITE,
            usual: Color::WHITE,
            ambient: Color::WHITE,
            mood: Mood::Calm,
            time: 0.0,
            quality: LightingQuality::High,
            ambient_on: true,
            ambience: None,
            dip: 0.0,
            dark: false,
            darkness: 0.0,
            air: None,
            glows: Vec::with_capacity(POOL_HIGH),
            bodies: Vec::new(),
            clear: Vec::new(),
            seen: Vec::new(),
            walls: Vec::new(),
            left: Vec::new(),
            veil: None,
            whole: false,
            sky: Default::default(),
            waters: Vec::new(),
        }
    }

    /// Re-targets the rig to a freshly built zone: biome ambient, static light sources from the
    /// zone's decorations and light-giving props, and the biome's ambient particles (added under
    /// `zone_root`, so they go with the zone).
    pub fn set_zone(
        &mut self,
        zone: &ZoneDef,
        props: &[(usize, crate::logic::math::V2, PropLight)],
        zone_root: &mut Gd<Node2D>,
    ) {
        self.statics.clear();
        self.mood = Mood::Calm;
        self.dip = 0.0;
        (self.dark, self.darkness) = (false, 0.0);
        if let Some(bt) = super::zone_view::biome_tiles(zone.biome) {
            for ((x, y), name) in zone.decorations(&bt.catalog) {
                let lit = bt.catalog.decorations.get(&name).is_some_and(|d| d.light);
                if !lit {
                    continue;
                }
                let f = cell_feet(x, y);
                let ceiling = bt
                    .catalog
                    .decorations
                    .get(&name)
                    .is_some_and(|d| d.attach == "ceiling");
                // Hanging lanterns glow from the middle of their cell, floor ones near the base.
                let at = Vector2::new(f.x, f.y - if ceiling { 9.0 } else { 5.0 });
                if let Some(mut s) = deco_light(zone.biome, &name, at) {
                    s.facet = zone.biome == Biome::Crystal;
                    self.statics.push(s);
                }
            }
        }
        for (i, feet, kind) in props {
            let mut s = prop_light(*kind, zone.biome, Vector2::new(feet.x, feet.y));
            if matches!(kind, PropLight::Shrine | PropLight::Waypoint) {
                s.prop = Some(*i);
            }
            self.statics.push(s);
        }
        self.set_ambient_of(zone);
        self.ambient = self.target_ambient();
        set_part(if coop_sim::giant::is_landing(&zone.id) {
            LANDING_PART
        } else {
            1.0
        });
        let q = if super::prefs::ambient() {
            self.quality
        } else {
            LightingQuality::Off
        };
        self.ambience = Some(Ambience::new(zone.biome, zone_root, q));
        // (Without a window there is none.)
        self.air = (DisplayServer::singleton().get_name() != "headless")
            .then(|| super::atmosphere::Air::new(zone, zone_root));
        self.apply_quality(true);
        godot_print!(
            "[light] zone {}: {} static lights, quality {:?}",
            zone.id,
            self.statics.len(),
            self.quality
        );
    }

    /// Colour for the (unshaded) parallax backdrop: the mood tint over a lifted ambient, so the
    /// scenery follows boss phases and quality but keeps its own authored values.
    pub fn backdrop_tint(&self) -> Color {
        if self.quality == LightingQuality::Off {
            let k = self.dimmed(DARK_FLAT);
            return Color::from_rgb(k, k, k);
        }
        let t = mood_tint(self.mood, self.time);
        let d = 1.0 - 0.3 * self.dip;
        let k = 0.82 * d * self.dimmed(DARK_AMBIENT);
        Color::from_rgba(t.r * k, t.g * k, t.b * k, 1.0)
    }

    /// Starts a frame's dynamic sources (players, bosses).
    /// (`opened`: whether the chest of that id was.)
    pub fn begin(&mut self, opened: impl Fn(&str) -> bool) {
        self.dynamics.clone_from(&self.left);
        self.bodies.clear();
        self.clear.clear();
        self.seen.clear();
        self.walls.clear();
        self.waters.clear();
        let Some(air) = &mut self.air else { return };
        air.sync(self.whole, self.sky);
        for (at, tone) in air.lamps() {
            let mut s = Source::new(at, tone, 0.78, LightSize::Medium).flicker(0.05);
            s.facet = true;
            self.dynamics.push(s);
        }
        // (Chests glint, for the shade between the lamps must not hide them.)
        for (_, at) in air.chests().filter(|(id, _)| !opened(id)) {
            let gold = Color::from_rgba(1.0, 0.86, 0.6, 1.0);
            self.dynamics
                .push(Source::new(at, gold, 0.4, LightSize::Small).halo(0.0));
        }
    }

    pub fn push(&mut self, s: Source) {
        self.dynamics.push(s);
    }

    /// The lights go out (or come back): only the players' lanterns burn on, smaller. What is drawn
    /// unshaded (warnings, eyes, shots) stays as bright as ever.
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }

    /// 1 with the lights on, `least` in full darkness.
    fn dimmed(&self, least: f32) -> f32 {
        // (High contrast: a dusk, not a night.)
        let least = if super::prefs::high_contrast() {
            least.max(0.5)
        } else {
            least
        };
        1.0 - (1.0 - least) * self.darkness
    }

    pub fn set_mood(&mut self, mood: Mood) {
        if self.mood == Mood::Calm
            && matches!(mood, Mood::Boss { .. } | Mood::Gloam)
            && super::prefs::flash_scale() > 0.0
        {
            // The fight begins: the lights gutter for a moment.
            self.dip = 1.0;
        }
        self.mood = mood;
    }

    /// The zone's own light, less in a darker world (docs/DUSK.md).
    pub fn set_ambient_of(&mut self, zone: &ZoneDef) {
        let c = biome_ambient(zone.biome, zone.start);
        self.usual = c;
        let left = if crate::logic::dusk::reaches(&zone.id) {
            crate::logic::dusk::step(crate::logic::dusk::now()).light
        } else {
            1.0
        };
        self.base_ambient = Color::from_rgba(c.r * left, c.g * left, c.b * left, c.a);
    }

    fn target_ambient(&self) -> Color {
        let t = mood_tint(self.mood, self.time);
        let d = 1.0 - 0.3 * self.dip;
        Color::from_rgba(
            self.base_ambient.r * t.r * d,
            self.base_ambient.g * t.g * d,
            self.base_ambient.b * t.b * d,
            1.0,
        )
    }

    fn apply_quality(&mut self, force: bool) {
        let q = super::prefs::lighting();
        let ambient = super::prefs::ambient();
        if q == self.quality && ambient == self.ambient_on && !force {
            return;
        }
        let changed = q != self.quality || ambient != self.ambient_on;
        self.quality = q;
        self.ambient_on = ambient;
        if q == LightingQuality::Off {
            self.canvas.set_color(Color::WHITE);
            set_lift(Color::WHITE);
            for (l, shown) in self.pool.iter_mut().zip(self.shown.iter_mut()) {
                l.set_visible(false);
                *shown = None;
            }
            // Their glow in the air too: nothing dark is left for it to light.
            for h in &mut self.halos {
                h.set_visible(false);
            }
        }
        if changed && let Some(a) = &mut self.ambience {
            a.set_quality(if ambient { q } else { LightingQuality::Off });
        }
    }

    /// Per frame: ambient colour, light assignment, flicker, particles. `view` is the camera's
    /// view centre; `lit` says whether prop `i` is activated (waypoint lit, shrine touched).
    pub fn update(&mut self, view: Vector2, dt: f32, lit: impl Fn(usize) -> bool) {
        let _span = crate::logic::perf::span(crate::logic::perf::Sys::Lighting);
        self.update_inner(view, dt, lit);
        let on = self.shown.iter().filter(|s| s.is_some()).count() as u32;
        crate::logic::perf::update_scene(|sc| sc.lights = on);
    }

    fn update_inner(&mut self, view: Vector2, dt: f32, lit: impl Fn(usize) -> bool) {
        self.time += dt;
        self.apply_quality(false);
        if let Some(a) = &mut self.ambience {
            a.follow(view, self.time);
        }
        let was = self.darkness;
        let to = f32::from(u8::from(self.dark));
        self.darkness += (to - was).clamp(-dt / DARK_EASE, dt / DARK_EASE);
        if self.quality == LightingQuality::Off {
            if self.darkness != was {
                let k = self.dimmed(DARK_FLAT);
                self.canvas.set_color(Color::from_rgb(k, k, k));
            }
            if self.sky.picture {
                self.glows.clear();
                self.breathe(view, dt);
            }
            return;
        }
        self.dip = (self.dip - dt / 1.4).max(0.0);
        let target = self.target_ambient();
        let k = (dt * 3.0).min(1.0);
        self.ambient = Color::from_rgba(
            self.ambient.r + (target.r - self.ambient.r) * k,
            self.ambient.g + (target.g - self.ambient.g) * k,
            self.ambient.b + (target.b - self.ambient.b) * k,
            1.0,
        );
        let k = self.dimmed(DARK_AMBIENT);
        let a = self.ambient;
        self.canvas
            .set_color(Color::from_rgb(a.r * k, a.g * k, a.b * k));
        // (Bodies aren't lifted out of that darkness: only out of the ordinary dusk.)
        set_lift(a);

        // Candidates: everything whose light reaches the view (+ margin), sorted by tier then
        // distance to the view centre.
        let (hw, hh) = (320.0 + 24.0, 180.0 + 24.0);
        self.order.clear();
        let n_static = self.statics.len() as u32;
        let all = self
            .statics
            .iter()
            .enumerate()
            .map(|(i, s)| (i as u32, s))
            .chain(
                self.dynamics
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (n_static + i as u32, s)),
            );
        for (i, s) in all {
            let r = s.size.radius();
            let d = s.pos - view;
            if d.x.abs() > hw + r || d.y.abs() > hh + r {
                continue;
            }
            if let Some(v) = &self.veil
                && crate::logic::photo::veil::hides(v, super::lv(s.pos))
            {
                continue;
            }
            let key = f32::from(s.tier) * 1.0e7 + d.length_squared();
            self.order.push((key, i));
        }
        self.order
            .sort_unstable_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let cap = if self.quality == LightingQuality::High {
            POOL_HIGH
        } else {
            POOL_LOW
        };
        // Settings -> Graphics -> Ambient effects also turns the waver off.
        let flicker_on = self.quality == LightingQuality::High && super::prefs::ambient();
        let t = self.time;
        self.glows.clear();
        let far = self.air.as_ref().map_or(1.0, super::atmosphere::Air::reach);
        for slot in 0..self.pool.len() {
            let src = (slot < cap)
                .then(|| self.order.get(slot))
                .flatten()
                .map(|&(_, i)| {
                    if i < n_static {
                        self.statics[i as usize]
                    } else {
                        self.dynamics[(i - n_static) as usize]
                    }
                });
            let light = &mut self.pool[slot];
            let halo = &mut self.halos[slot];
            let Some(mut s) = src else {
                if self.shown[slot].is_some() {
                    light.set_visible(false);
                    halo.set_visible(false);
                    self.shown[slot] = None;
                }
                continue;
            };
            if s.facet
                && let Some(c) = self.air.as_ref().and_then(|a| a.facet(s.seed))
            {
                s.color = c;
            }
            let mut energy = match s.prop {
                Some(p) if !lit(p) => s.dim,
                _ => s.energy,
            };
            if flicker_on && s.flicker > 0.0 {
                // Two incommensurate sines: an organic, subtle waver (no randomness per frame).
                let w = (t * 7.3 + s.seed).sin() * 0.6 + (t * 12.9 + s.seed * 1.7).sin() * 0.4;
                energy *= 1.0 + s.flicker * w;
            }
            // Players sort first: theirs is the light that is left.
            let mut reach = 1.0;
            if s.tier == 0 {
                reach = 1.0 - (1.0 - DARK_POOL) * self.darkness;
            } else {
                energy *= 1.0 - self.darkness;
            }
            self.glows.push(crate::logic::atmosphere::Glow {
                at: super::lv(s.pos),
                reach: s.size.radius() * reach * 1.25 * far,
                strength: energy,
                tone: [s.color.r, s.color.g, s.color.b],
            });
            let ti = s.size.index();
            if self.shown[slot] != Some(ti) {
                if let Some(tex) = &self.textures[ti] {
                    light.set_texture(tex);
                    // The halo is one size down: a tight glow inside the light pool.
                    if let Some(h) = &self.textures[ti.saturating_sub(1)] {
                        halo.set_texture(h);
                    }
                }
                light.set_visible(true);
                self.shown[slot] = Some(ti);
            }
            let at = s.pos.round();
            light.set_position(at);
            light.set_color(s.color);
            light.set_energy(energy * ENERGY_SCALE);
            light.set_texture_scale(reach);
            let h = s.halo * energy;
            halo.set_visible(h > 0.01);
            if h > 0.01 {
                halo.set_position(at);
                halo.set_scale(Vector2::new(reach, reach));
                halo.set_modulate(Color::from_rgba(
                    s.color.r * h,
                    s.color.g * h,
                    s.color.b * h,
                    1.0,
                ));
            }
        }
        self.breathe(view, dt);
    }

    fn breathe(&mut self, view: Vector2, dt: f32) {
        // How much of the zone's usual light there is just now.
        let (a, b) = (self.ambient, self.usual);
        let dim = (a.r + a.g + a.b) / (b.r + b.g + b.b).max(0.1) * self.dimmed(DARK_AMBIENT);
        let fight = matches!(self.mood, Mood::Boss { .. });
        if let Some(air) = &mut self.air {
            air.tick(&super::atmosphere::Moment {
                view,
                dt,
                fight,
                dim: dim.min(1.0),
                dark: self.darkness,
                lights: &self.glows,
                bodies: &self.bodies,
                clear: &self.clear,
                seen: &self.seen,
                walls: &self.walls,
                sky: self.sky,
                waters: &self.waters,
            });
        }
    }

    /// The zone's secret walls, for the air to show them as the rock beside them.
    pub fn set_walls(&mut self, walls: Vec<Vec<(i32, i32)>>) {
        if let Some(a) = &mut self.air {
            a.set_walls(walls);
        }
    }

    /// A photo shows the cells of `veil` as rock: no light from in there, and the air as it is in rock.
    /// `walls`: the zone's secret ones, and the cells drawn in front. `None`: the zone is as it is again.
    pub fn set_veil(
        &mut self,
        zone: &ZoneDef,
        walls: Vec<Vec<(i32, i32)>>,
        veil: Option<std::rc::Rc<std::collections::HashSet<(i32, i32)>>>,
    ) {
        if self.veil.is_none() && veil.is_none() {
            return;
        }
        if let Some(a) = &mut self.air {
            let zone = match &veil {
                Some(v) => zone.with_rock(v),
                None => zone.clone(),
            };
            a.set_zone(zone, walls);
        }
        self.veil = veil;
    }

    /// How much of the weather is drawn (without a window: would be).
    pub fn weather_shown(&self) -> super::weather::Show {
        self.air
            .as_ref()
            .map_or(self.sky.show, super::atmosphere::Air::shown)
    }

    /// Where the air's node is among the zone's, if there is air.
    pub fn air_place(&self) -> Option<i32> {
        self.air.as_ref().map(super::atmosphere::Air::place)
    }

    /// How the far scenery looks through the air, and the air's clock.
    pub fn haze(&self) -> (super::atmosphere::Haze, f32) {
        self.air
            .as_ref()
            .map_or_else(Default::default, |a| (a.haze(), a.time()))
    }

    /// Removes the rig (session end).
    pub fn free(&mut self) {
        self.canvas.queue_free();
        self.lights_root.queue_free();
        set_lift(Color::WHITE);
    }
}

/// Ambient particles of a biome: one or two `CpuParticles2D` emitters covering the view, moved
/// with the camera (particles live in world space, so they drift past as you move).
pub struct Ambience {
    emitters: Vec<(Gd<CpuParticles2D>, i32)>,
}

struct Emitter {
    amount: i32,
    lifetime: f64,
    color: Color,
    /// Colour ramp end (fades to transparent).
    end: Color,
    gravity: Vector2,
    velocity: (f32, f32),
    direction: Vector2,
    spread: f32,
    scale: (f32, f32),
    glow: bool,
    /// Twinkle: alpha ramps in and out (else fades out).
    twinkle: bool,
}

fn biome_emitters(biome: Biome) -> Vec<Emitter> {
    match biome {
        Biome::Ruins => vec![
            // Drifting spores: pale green, rising slowly, swaying.
            Emitter {
                amount: 46,
                lifetime: 9.0,
                color: Color::from_rgba(0.75, 1.0, 0.55, 0.85),
                end: Color::from_rgba(0.75, 1.0, 0.55, 0.0),
                gravity: Vector2::new(0.0, -2.0),
                velocity: (3.0, 9.0),
                direction: Vector2::new(0.3, -1.0),
                spread: 70.0,
                scale: (1.0, 1.0),
                glow: true,
                twinkle: true,
            },
            // Dust motes catching the light.
            Emitter {
                amount: 40,
                lifetime: 10.0,
                color: Color::from_rgba(0.9, 0.85, 0.75, 0.55),
                end: Color::from_rgba(0.9, 0.85, 0.75, 0.0),
                gravity: Vector2::new(1.0, 1.5),
                velocity: (1.0, 5.0),
                direction: Vector2::new(1.0, 0.2),
                spread: 180.0,
                scale: (1.0, 1.0),
                glow: false,
                twinkle: true,
            },
        ],
        Biome::Crystal => vec![
            // Crystal motes: cyan and pink twinkles hanging in the air.
            Emitter {
                amount: 44,
                lifetime: 7.0,
                color: Color::from_rgba(0.6, 0.95, 1.0, 1.0),
                end: Color::from_rgba(0.6, 0.95, 1.0, 0.0),
                gravity: Vector2::new(0.0, -1.0),
                velocity: (1.0, 4.0),
                direction: Vector2::new(0.0, -1.0),
                spread: 180.0,
                scale: (1.0, 1.0),
                glow: true,
                twinkle: true,
            },
            Emitter {
                amount: 18,
                lifetime: 8.0,
                color: Color::from_rgba(1.0, 0.6, 0.95, 1.0),
                end: Color::from_rgba(1.0, 0.6, 0.95, 0.0),
                gravity: Vector2::new(0.0, -0.5),
                velocity: (1.0, 3.0),
                direction: Vector2::new(0.0, -1.0),
                spread: 180.0,
                scale: (1.0, 2.0),
                glow: true,
                twinkle: true,
            },
        ],
        Biome::Foundry => vec![
            // Embers rising from the furnaces below.
            Emitter {
                amount: 54,
                lifetime: 6.0,
                color: Color::from_rgba(1.0, 0.75, 0.3, 1.0),
                end: Color::from_rgba(0.9, 0.2, 0.1, 0.0),
                gravity: Vector2::new(2.0, -6.0),
                velocity: (8.0, 22.0),
                direction: Vector2::new(0.15, -1.0),
                spread: 35.0,
                scale: (1.0, 2.0),
                glow: true,
                twinkle: false,
            },
            // Ash flakes drifting down.
            Emitter {
                amount: 36,
                lifetime: 11.0,
                color: Color::from_rgba(0.62, 0.58, 0.6, 0.7),
                end: Color::from_rgba(0.62, 0.58, 0.6, 0.0),
                gravity: Vector2::new(1.5, 3.0),
                velocity: (2.0, 6.0),
                direction: Vector2::new(0.4, 1.0),
                spread: 40.0,
                scale: (1.0, 1.0),
                glow: false,
                twinkle: true,
            },
        ],
        Biome::Gale => vec![
            // Wind-borne grit streaming sideways through the chasm.
            Emitter {
                amount: 60,
                lifetime: 5.0,
                color: Color::from_rgba(0.86, 0.94, 0.96, 0.7),
                end: Color::from_rgba(0.86, 0.94, 0.96, 0.0),
                gravity: Vector2::new(6.0, -1.0),
                velocity: (30.0, 60.0),
                direction: Vector2::new(1.0, -0.1),
                spread: 12.0,
                scale: (1.0, 2.0),
                glow: false,
                twinkle: false,
            },
            // Faint teal motes rising on the updrafts.
            Emitter {
                amount: 30,
                lifetime: 8.0,
                color: Color::from_rgba(0.55, 1.0, 0.92, 0.9),
                end: Color::from_rgba(0.55, 1.0, 0.92, 0.0),
                gravity: Vector2::new(1.0, -5.0),
                velocity: (4.0, 14.0),
                direction: Vector2::new(0.2, -1.0),
                spread: 40.0,
                scale: (1.0, 1.0),
                glow: true,
                twinkle: true,
            },
        ],
        Biome::Tide => vec![
            // Drowned lights rising slowly out of the black water.
            Emitter {
                amount: 34,
                lifetime: 9.0,
                color: Color::from_rgba(0.86, 1.0, 0.5, 0.95),
                end: Color::from_rgba(0.86, 1.0, 0.5, 0.0),
                gravity: Vector2::new(0.0, -2.0),
                velocity: (3.0, 9.0),
                direction: Vector2::new(0.1, -1.0),
                spread: 30.0,
                scale: (1.0, 2.0),
                glow: true,
                twinkle: true,
            },
            // Fine salt mist drifting low.
            Emitter {
                amount: 40,
                lifetime: 7.0,
                color: Color::from_rgba(0.95, 0.9, 0.82, 0.45),
                end: Color::from_rgba(0.95, 0.9, 0.82, 0.0),
                gravity: Vector2::new(-1.0, 1.0),
                velocity: (4.0, 12.0),
                direction: Vector2::new(-1.0, 0.1),
                spread: 25.0,
                scale: (1.0, 1.0),
                glow: false,
                twinkle: false,
            },
        ],
        Biome::Dusk => vec![
            // Far lights on their way up, hardly moving.
            Emitter {
                amount: 26,
                lifetime: 10.0,
                color: Color::from_rgba(1.0, 0.95, 0.78, 0.9),
                end: Color::from_rgba(1.0, 0.95, 0.78, 0.0),
                gravity: Vector2::new(0.0, -0.6),
                velocity: (1.0, 5.0),
                direction: Vector2::new(0.0, -1.0),
                spread: 60.0,
                scale: (1.0, 1.0),
                glow: true,
                twinkle: true,
            },
            // Stone dust that has forgotten which way to fall.
            Emitter {
                amount: 30,
                lifetime: 8.0,
                color: Color::from_rgba(0.82, 0.74, 0.9, 0.5),
                end: Color::from_rgba(0.82, 0.74, 0.9, 0.0),
                gravity: Vector2::ZERO,
                velocity: (2.0, 8.0),
                direction: Vector2::new(1.0, 0.0),
                spread: 180.0,
                scale: (1.0, 2.0),
                glow: false,
                twinkle: false,
            },
        ],
        Biome::Eaves => vec![
            // Dust that takes all morning to come down.
            Emitter {
                amount: 40,
                lifetime: 11.0,
                color: Color::from_rgba(0.98, 0.95, 0.86, 0.6),
                end: Color::from_rgba(0.98, 0.95, 0.86, 0.0),
                gravity: Vector2::new(0.0, 0.4),
                velocity: (1.0, 5.0),
                direction: Vector2::new(-0.4, 1.0),
                spread: 70.0,
                scale: (1.0, 1.0),
                glow: false,
                twinkle: true,
            },
        ],
    }
}

impl Ambience {
    fn new(biome: Biome, parent: &mut Gd<Node2D>, q: LightingQuality) -> Self {
        let mut emitters = Vec::new();
        for e in biome_emitters(biome) {
            let mut p = CpuParticles2D::new_alloc();
            p.set_name("Ambience");
            p.set_use_local_coordinates(false);
            p.set_emission_shape(EmissionShape::RECTANGLE);
            p.set_emission_rect_extents(Vector2::new(380.0, 230.0));
            p.set_lifetime(e.lifetime);
            p.set_pre_process_time(e.lifetime);
            p.set_direction(e.direction);
            p.set_spread(e.spread);
            p.set_gravity(e.gravity);
            p.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, e.velocity.0);
            p.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, e.velocity.1);
            p.set_param_min(Parameter::SCALE, e.scale.0);
            p.set_param_max(Parameter::SCALE, e.scale.1);
            p.set_param_min(Parameter::DAMPING, 0.0);
            p.set_param_max(Parameter::DAMPING, 2.0);
            let mut g = Gradient::new_gd();
            if e.twinkle {
                g.set_offsets(&PackedFloat32Array::from(&[0.0, 0.25, 0.7, 1.0][..]));
                g.set_colors(&PackedColorArray::from(
                    &[e.end, e.color, e.color, e.end][..],
                ));
            } else {
                g.set_offsets(&PackedFloat32Array::from(&[0.0, 0.6, 1.0][..]));
                let mid = Color::from_rgba(
                    (e.color.r + e.end.r) / 2.0,
                    (e.color.g + e.end.g) / 2.0,
                    (e.color.b + e.end.b) / 2.0,
                    e.color.a * 0.8,
                );
                g.set_colors(&PackedColorArray::from(&[e.color, mid, e.end][..]));
            }
            p.set_color_ramp(&g);
            if e.glow {
                p.set_material(&unshaded_material());
            }
            // In front of the back layers and the rock face, behind characters.
            p.set_z_index(super::zone_view::z::PROPS);
            parent.add_child(&p);
            emitters.push((p, e.amount));
        }
        let mut a = Self { emitters };
        a.set_quality(q);
        a
    }

    fn set_quality(&mut self, q: LightingQuality) {
        for (p, amount) in &mut self.emitters {
            match q {
                LightingQuality::Off => p.set_emitting(false),
                LightingQuality::Low => {
                    p.set_amount((*amount / 2).max(4));
                    p.set_emitting(true);
                }
                LightingQuality::High => {
                    p.set_amount(*amount);
                    p.set_emitting(true);
                }
            }
            p.set_visible(q != LightingQuality::Off);
        }
    }

    fn follow(&mut self, view: Vector2, _t: f32) {
        for (p, _) in &mut self.emitters {
            p.set_position(view.round());
        }
    }
}
