//! **Mock-up, not a feature**: richer atmospheres to choose from, switched with `--mood=NAME` or
//! the console's `mood NAME` (`now`, `a` lantern light, `b` mist and depth, `c` a living place,
//! `d` the mix).
//!
//! The rig hangs under the zone root and is told once a frame where the view, the lights and the
//! bodies are (`nodes/lighting.rs`). Everything it shows is a function of its own clock and of
//! hashes, so the same moment looks the same in every run.
//!
//! What must be read (players, foes, shots, loot, marks) is drawn above the re-lit world and keeps
//! its own colours.

use std::cell::Cell as StdCell;

use godot::classes::back_buffer_copy::CopyMode;
use godot::classes::canvas_item::TextureRepeat;
use godot::classes::image::Format;
use godot::classes::{
    BackBufferCopy, INode2D, Image, ImageTexture, Node2D, Os, ShaderMaterial, Sprite2D, Texture2D,
    TileMapLayer,
};
use godot::prelude::*;

use super::fx::shader_material;
use super::lighting::{Source, soft_material, unshaded_material};
use super::sheet_sprite::texture;
use super::zone_view::{biome_tiles, z};
use crate::logic::autotile::cell_hash;
use crate::logic::zone::{Biome, Cell, TILE, ZoneDef};

/// Lights the shaders take (the pool has 20, exits and the like come on top).
const MAX_LIGHTS: usize = 24;
/// The quads reach this far past the view (camera shake).
/// Air between the underside of a ledge and the next cell.
const LEDGE_GAP: f32 = 7.0;
const BLEED: f32 = 24.0;
const VIEW: Vector2 = Vector2::new(640.0, 360.0);

/// The knobs of one direction; all 0 = the game as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub name: &'static str,
    /// Ambient light and what lamps give, times this.
    pub ambient: [f32; 3],
    pub energy: f32,
    pub flicker: f32,
    /// How far everything out of the lamps' reach sinks into `cold`, how warm it is in it.
    shade: f32,
    cold: [f32; 3],
    warmth: f32,
    reach: f32,
    /// The region's colours.
    grade: f32,
    /// Fog: over the far scenery, between it and the rock, on the floors, before the camera.
    haze: f32,
    mid_fog: f32,
    ground: f32,
    wisps: f32,
    shafts: f32,
    dust: f32,
    front: bool,
    sway: bool,
    /// Insects, drips, sparks: how many.
    life: f32,
    pools: bool,
    /// Lamps hung where there are none, by rule (in the real thing: by hand): chance per ledge.
    lamps: f32,
    /// More plants: chance per floor cell and per ledge.
    lush: f32,
    /// Pixels the scenery drifts by itself.
    breath: f32,
}

const NOW: Style = Style {
    name: "now",
    ambient: [1.0; 3],
    energy: 1.0,
    flicker: 1.0,
    shade: 0.0,
    cold: [0.3, 0.36, 0.58],
    warmth: 0.0,
    reach: 1.0,
    grade: 0.0,
    haze: 0.0,
    mid_fog: 0.0,
    ground: 0.0,
    wisps: 0.0,
    shafts: 0.0,
    dust: 0.0,
    front: false,
    sway: false,
    life: 0.0,
    pools: false,
    lamps: 0.0,
    lush: 0.0,
    breath: 0.0,
};

const STYLES: [Style; 5] = [
    NOW,
    Style {
        name: "a",
        ambient: [0.72, 0.72, 0.86],
        energy: 1.25,
        flicker: 2.0,
        shade: 0.86,
        warmth: 0.8,
        reach: 1.25,
        lamps: 0.75,
        ..NOW
    },
    Style {
        name: "b",
        haze: 0.52,
        mid_fog: 0.6,
        ground: 0.8,
        wisps: 0.16,
        shafts: 0.62,
        dust: 1.0,
        front: true,
        ..NOW
    },
    Style {
        name: "c",
        grade: 1.0,
        sway: true,
        life: 1.0,
        pools: true,
        lush: 0.34,
        breath: 5.0,
        ..NOW
    },
    Style {
        name: "d",
        ambient: [0.9, 0.9, 0.96],
        energy: 1.12,
        flicker: 1.4,
        shade: 0.55,
        warmth: 0.6,
        reach: 1.3,
        grade: 0.6,
        haze: 0.32,
        mid_fog: 0.3,
        ground: 0.5,
        shafts: 0.36,
        dust: 0.8,
        front: true,
        sway: true,
        life: 0.6,
        lamps: 0.45,
        lush: 0.16,
        breath: 3.0,
        ..NOW
    },
];

thread_local! {
    static STYLE: StdCell<Option<Style>> = const { StdCell::new(None) };
}

/// The style in effect: `--mood=` until `mood` in the console says otherwise.
pub fn style() -> Style {
    if let Some(s) = STYLE.get() {
        return s;
    }
    let named = Os::singleton()
        .get_cmdline_user_args()
        .as_slice()
        .iter()
        .find_map(|a| a.to_string().strip_prefix("--mood=").map(str::to_owned));
    let s = named.and_then(|n| find(&n)).unwrap_or(NOW);
    STYLE.set(Some(s));
    s
}

impl Style {
    /// It brings its own light shafts (the backdrop's go).
    pub fn own_shafts(&self) -> bool {
        self.shafts > 0.0
    }
}

/// `--still-clock`: what cycles (platforms, vents) follows the game's own time, for pictures of one
/// moment in several moods.
pub fn still_clock() -> bool {
    thread_local!(static ON: StdCell<Option<bool>> = const { StdCell::new(None) });
    ON.with(|on| {
        on.get().unwrap_or_else(|| {
            let v = Os::singleton()
                .get_cmdline_user_args()
                .as_slice()
                .iter()
                .any(|a| a.to_string() == "--still-clock");
            on.set(Some(v));
            v
        })
    })
}

fn find(name: &str) -> Option<Style> {
    STYLES
        .into_iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
}

/// Switches (on the next frame).
pub fn choose(name: &str) -> bool {
    let s = find(name);
    if let Some(s) = s {
        STYLE.set(Some(s));
        godot_print!("[mood] {}", s.name);
    }
    s.is_some()
}

/// A region's own colours.
struct Look {
    haze: [f32; 3],
    mist: [f32; 3],
    shaft: [f32; 3],
    low: [f32; 3],
    high: [f32; 3],
    sat: f32,
    /// What drifts in the air by itself, and whether it rises like a spark.
    mote: [f32; 3],
    rising: bool,
    drip: [f32; 3],
}

fn look(b: Biome) -> Look {
    match b {
        // Moss, damp and old lanterns: green shade under honey.
        Biome::Ruins => Look {
            haze: [0.36, 0.42, 0.55],
            mist: [0.46, 0.53, 0.6],
            shaft: [0.3, 0.3, 0.24],
            low: [0.56, 1.0, 0.88],
            high: [1.24, 1.1, 0.74],
            sat: 1.15,
            mote: [0.8, 1.0, 0.5],
            rising: false,
            drip: [0.6, 0.8, 0.9],
        },
        // Ice blue with a rose edge.
        Biome::Crystal => Look {
            haze: [0.32, 0.46, 0.72],
            mist: [0.45, 0.6, 0.85],
            shaft: [0.16, 0.28, 0.36],
            low: [0.9, 0.78, 1.12],
            high: [0.98, 1.1, 1.12],
            sat: 1.08,
            mote: [1.0, 0.62, 0.92],
            rising: false,
            drip: [0.6, 0.9, 1.0],
        },
        // Soot and slag: plum shade, copper light.
        Biome::Foundry => Look {
            haze: [0.33, 0.33, 0.43],
            mist: [0.42, 0.38, 0.45],
            shaft: [0.17, 0.13, 0.13],
            low: [0.8, 0.8, 1.06],
            high: [1.32, 1.02, 0.7],
            sat: 1.15,
            mote: [1.0, 0.6, 0.2],
            rising: true,
            drip: [1.0, 0.55, 0.2],
        },
        Biome::Gale => Look {
            haze: [0.52, 0.62, 0.68],
            mist: [0.62, 0.72, 0.76],
            shaft: [0.26, 0.32, 0.32],
            low: [0.8, 0.95, 1.1],
            high: [1.12, 1.05, 0.96],
            sat: 1.0,
            mote: [1.0, 0.8, 0.85],
            rising: false,
            drip: [0.7, 0.9, 0.95],
        },
        Biome::Tide => Look {
            haze: [0.3, 0.45, 0.4],
            mist: [0.42, 0.56, 0.5],
            shaft: [0.2, 0.28, 0.14],
            low: [0.7, 1.0, 0.92],
            high: [1.12, 1.08, 0.84],
            sat: 1.06,
            mote: [0.85, 1.0, 0.5],
            rising: false,
            drip: [0.7, 0.95, 0.8],
        },
        Biome::Dusk => Look {
            haze: [0.46, 0.36, 0.56],
            mist: [0.56, 0.46, 0.66],
            shaft: [0.3, 0.22, 0.32],
            low: [0.88, 0.78, 1.12],
            high: [1.14, 1.04, 0.92],
            sat: 1.06,
            mote: [1.0, 0.94, 0.75],
            rising: false,
            drip: [0.8, 0.75, 1.0],
        },
    }
}

fn v3(c: [f32; 3]) -> Variant {
    Vector3::new(c[0], c[1], c[2]).to_variant()
}

fn rgba(c: [f32; 3], a: f32) -> Color {
    Color::from_rgba(c[0], c[1], c[2], a)
}

/// 0 to 1 out of a seed and a number.
fn rnd(seed: u32, k: i32) -> f32 {
    (cell_hash(seed, k, k.wrapping_mul(31) ^ 0x55) >> 8 & 0xffff) as f32 / 65_536.0
}

/// A plain rectangle for a shader to fill (local 0,0 = where it is placed).
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AtmosQuad {
    base: Base<Node2D>,
    area: Rect2,
}

#[godot_api]
impl INode2D for AtmosQuad {
    fn draw(&mut self) {
        let area = self.area;
        self.base_mut().draw_rect(area, Color::WHITE);
    }
}

fn quad(name: &str, shader: &str, area: Rect2, zi: i32) -> (Gd<AtmosQuad>, Gd<ShaderMaterial>) {
    let mut q = AtmosQuad::new_alloc();
    let mat = shader_material(&format!("res://shaders/{shader}.gdshader"));
    q.bind_mut().area = area;
    q.set_name(name);
    q.set_material(&mat);
    q.set_z_index(zi);
    (q, mat)
}

fn view_area() -> Rect2 {
    Rect2::new(
        Vector2::new(-BLEED, -BLEED),
        VIEW + Vector2::new(BLEED, BLEED) * 2.0,
    )
}

/// A plant or lamp that moves: a column of tiles fixed at its top or its foot.
struct Plant {
    cell: (i32, i32),
    tiles: Vec<[i32; 2]>,
    hangs: bool,
    lamp: bool,
    /// Hangs from a ledge, which is thinner than its cell: px up from the top of its own.
    lift: f32,
    /// How far it is pushed aside (px at its free end) and how fast that changes.
    push: f32,
    speed: f32,
    seed: f32,
}

/// Grass, vines, roots and hanging lamps, drawn in strips that shift by whole pixels.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AtmosPlants {
    base: Base<Node2D>,
    plants: Vec<Plant>,
    tex: Option<Gd<Texture2D>>,
    time: f32,
    view: Vector2,
    wind: f32,
}

#[godot_api]
impl INode2D for AtmosPlants {
    fn draw(&mut self) {
        let Some(tex) = self.tex.clone() else {
            return;
        };
        let (view, t, wind) = (self.view, self.time, self.wind);
        let plants = std::mem::take(&mut self.plants);
        let mut b = self.base_mut();
        for p in &plants {
            let at = Vector2::new(p.cell.0 as f32 * TILE, p.cell.1 as f32 * TILE - p.lift);
            if (at.x - view.x).abs() > 350.0 || (at.y - view.y).abs() > 250.0 {
                continue;
            }
            let len = p.tiles.len() as f32 * TILE;
            let amp = if p.lamp {
                1.6
            } else if p.hangs {
                1.2 + 1.0 * p.tiles.len() as f32
            } else {
                1.7
            };
            // A slow gust runs over the zone, a quicker shiver on top.
            let g = (t * 0.9 + at.x * 0.011).sin() * 0.7 + (t * 2.3 + p.seed).sin() * 0.3;
            let end = g * amp * wind + p.push;
            for (i, atlas) in p.tiles.iter().enumerate() {
                let src = Vector2::new(atlas[0] as f32 * TILE, atlas[1] as f32 * TILE);
                let shift = |row: i32| {
                    let y = i as f32 * TILE + row as f32 + 0.5;
                    let k = if p.hangs { y / len } else { 1.0 - y / len };
                    (end * k.powf(1.4)).round()
                };
                let mut row = 0;
                while row < TILE as i32 {
                    let s = shift(row);
                    let mut to = row + 1;
                    while to < TILE as i32 && shift(to) == s {
                        to += 1;
                    }
                    let (y, h) = (row as f32, (to - row) as f32);
                    b.draw_texture_rect_region(
                        &tex,
                        Rect2::new(
                            at + Vector2::new(s, i as f32 * TILE + y),
                            Vector2::new(TILE, h),
                        ),
                        Rect2::new(src + Vector2::new(0.0, y), Vector2::new(TILE, h)),
                    );
                    row = to;
                }
            }
        }
        drop(b);
        self.plants = plants;
    }
}

impl AtmosPlants {
    fn tick(&mut self, dt: f32, view: Vector2, bodies: &[(Vector2, Vector2)]) {
        self.time += dt;
        self.view = view;
        for p in &mut self.plants {
            let x = (p.cell.0 as f32 + 0.5) * TILE;
            let top = p.cell.1 as f32 * TILE;
            let bottom = top + p.tiles.len() as f32 * TILE;
            if (x - view.x).abs() > 400.0 {
                continue;
            }
            let mut want = 0.0;
            for (feet, vel) in bodies {
                let d = x - feet.x;
                if d.abs() < 15.0 && feet.y > top + 2.0 && feet.y - 26.0 < bottom {
                    // Pushed ahead of whoever comes, parted by whoever stands in it.
                    let side = if vel.x.abs() > 20.0 {
                        vel.x.signum()
                    } else if d < 0.0 {
                        -1.0
                    } else {
                        1.0
                    };
                    let reach = if p.hangs { 7.0 } else { 5.0 };
                    want = side * reach * (1.0 - d.abs() / 18.0);
                }
            }
            // A spring: it swings back past the middle and settles.
            let dt = dt.min(0.05);
            p.speed += ((want - p.push) * 90.0 - p.speed * 6.0) * dt;
            p.push += p.speed * dt;
        }
        self.base_mut().queue_redraw();
    }
}

/// A place water drips from: x, the ceiling, the floor below, and its rhythm.
struct Drip {
    x: f32,
    top: f32,
    floor: f32,
    period: f32,
    phase: f32,
}

/// Insects round the lamps, drips, motes: single pixels, all from the clock.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AtmosLife {
    base: Base<Node2D>,
    drips: Vec<Drip>,
    lamps: Vec<Vector2>,
    /// The zone's rock, row by row (nothing flies in it).
    rock: Vec<bool>,
    width: i32,
    bug: Option<Gd<Texture2D>>,
    time: f32,
    view: Vector2,
    amount: f32,
    mote: [f32; 3],
    drip: [f32; 3],
    rising: bool,
}

#[godot_api]
impl INode2D for AtmosLife {
    fn draw(&mut self) {
        let (t, view, amount) = (self.time, self.view, self.amount);
        let (mote, drip, rising) = (self.mote, self.drip, self.rising);
        let (drips, lamps) = (
            std::mem::take(&mut self.drips),
            std::mem::take(&mut self.lamps),
        );
        let rock = std::mem::take(&mut self.rock);
        let width = self.width;
        let open = |x: f32, y: f32| {
            let (c, r) = ((x / TILE).floor() as i32, (y / TILE).floor() as i32);
            c >= 0 && r >= 0 && c < width && rock.get((r * width + c) as usize) == Some(&false)
        };
        let bug = self.bug.clone();
        let mut b = self.base_mut();
        let mut dot = |x: f32, y: f32, w: f32, h: f32, c: Color| {
            b.draw_rect(
                Rect2::new(Vector2::new(x.round(), y.round()), Vector2::new(w, h)),
                c,
            );
        };
        // Drips: a bead gathers, falls, and three pixels jump up where it lands.
        for d in &drips {
            if (d.x - view.x).abs() > 330.0 || d.top > view.y + 190.0 || d.floor < view.y - 190.0 {
                continue;
            }
            let s = (t + d.phase).rem_euclid(d.period);
            let fall = ((d.floor - d.top) * 2.0 / 520.0).sqrt();
            if s < 0.9 {
                dot(d.x, d.top, 1.0, 1.0 + (s * 2.2).floor(), rgba(drip, 0.75));
            } else if s < 0.9 + fall {
                let k = s - 0.9;
                dot(d.x, d.top + 260.0 * k * k, 1.0, 4.0, rgba(drip, 0.85));
            } else if s < 1.2 + fall {
                let k = (s - 0.9 - fall) / 0.3;
                let up = (k * (1.0 - k) * 16.0).round();
                for side in [-1.0f32, 0.0, 1.0] {
                    let (dx, dy) = (side * (1.0 + k * 4.0), up * (1.4 - side.abs() * 0.4));
                    dot(d.x + dx, d.floor - 1.0 - dy, 1.0, 1.0, rgba(drip, 1.0 - k));
                }
            }
        }
        // Motes: one to a cell of the world, on a slow walk; most of the time dark. Sparks rise.
        let size = 72.0;
        let (c0, r0) = (
            ((view.x - 340.0) / size).floor() as i32,
            ((view.y - 200.0) / size).floor() as i32,
        );
        for r in r0..r0 + 7 {
            for c in c0..c0 + 11 {
                for n in 0..3u32 {
                    let h = |k: i32| rnd(cell_hash(77 + n, c, r), k);
                    if h(0) > amount * 0.75 {
                        continue;
                    }
                    let (x0, y0) = ((c as f32 + h(1)) * size, (r as f32 + h(2)) * size);
                    let (x, y, k);
                    if rising {
                        let life = 3.0 + 3.0 * h(3);
                        let p = ((t + h(4) * 9.0) / life).fract();
                        x = x0 + (t * 1.7 + h(5) * 6.0).sin() * 5.0 + p * 14.0;
                        y = y0 + 40.0 - p * 90.0;
                        k = (p * 6.0).min(1.0) * (1.0 - p);
                    } else {
                        let w = 0.25 + 0.3 * h(3);
                        x = x0 + (t * w + h(4) * 6.3).sin() * 20.0 + (t * 1.1 + h(5)).sin() * 3.0;
                        y = y0 + (t * w * 0.8 + h(6) * 6.3).cos() * 14.0;
                        k = ((t * (0.5 + 0.5 * h(7)) + h(8) * 6.3).sin() * 1.4 - 0.2)
                            .clamp(0.0, 1.0);
                    }
                    if k > 0.06 && open(x, y) {
                        // (A plus of faint pixels round a bright one: a glow without a blur.)
                        dot(x - 1.0, y, 3.0, 1.0, rgba(mote, 0.3 * k));
                        dot(x, y - 1.0, 1.0, 3.0, rgba(mote, 0.3 * k));
                        dot(x, y, 1.0, 1.0, rgba(mote, k));
                    }
                }
            }
        }
        // Insects: each on its own knot of a path about a lamp.
        for (i, l) in lamps.iter().enumerate() {
            let seed = cell_hash(5, l.x as i32, l.y as i32);
            let n = (1.0 + 2.6 * rnd(seed, 1) * amount) as i32;
            for m in 0..n {
                let h = |k: i32| rnd(seed, m * 17 + k + 3);
                let w = 1.1 + 1.3 * h(1);
                let r = 8.0 + 13.0 * h(2);
                let p = |t: f32| {
                    *l + Vector2::new(
                        (t * w + h(3) * 6.3).sin() * r + (t * w * 2.7 + h(4) * 6.3).sin() * 4.0,
                        (t * w * 1.4 + h(5) * 6.3).cos() * r * 0.6 + (t * 3.7 + h(6)).sin() * 3.0,
                    )
                };
                let (at, was) = (p(t), p(t - 0.05));
                let f = ((t * 14.0 + h(7) * 4.0) as i32 + i as i32).rem_euclid(4) as f32;
                if let Some(tex) = &bug {
                    let mut to = Rect2::new(
                        (at - Vector2::new(4.0, 4.0)).round(),
                        Vector2::new(8.0, 8.0),
                    );
                    if at.x < was.x {
                        to.size.x = -8.0;
                    }
                    b.draw_texture_rect_region(
                        tex,
                        to,
                        Rect2::new(Vector2::new(f * 8.0, 0.0), Vector2::new(8.0, 8.0)),
                    );
                }
            }
        }
        drop(b);
        (self.drips, self.lamps, self.rock) = (drips, lamps, rock);
    }
}

/// The big dark shapes that pass before the camera: strips along the top and the bottom edge.
struct Front {
    sprite: Gd<Sprite2D>,
    size: Vector2,
    top: bool,
}

/// What a style adds to a zone.
pub struct Atmos {
    root: Gd<Node2D>,
    zone_root: Gd<Node2D>,
    zone: ZoneDef,
    built: Style,
    time: f32,
    world: Option<Gd<ShaderMaterial>>,
    /// Quads that go with the view, and the materials that want its place and the time.
    quads: Vec<Gd<AtmosQuad>>,
    fogs: Vec<Gd<ShaderMaterial>>,
    pools: Vec<Gd<ShaderMaterial>>,
    front: Vec<Front>,
    plants: Option<Gd<AtmosPlants>>,
    life: Option<Gd<AtmosLife>>,
    /// Cells taken out of the zone's own layer while they sway.
    taken: Vec<((i32, i32), [i32; 2])>,
    /// A little pale light at every way out, so that a darker world shows its doors.
    pub doors: Vec<Vector2>,
    /// Lamps the style hung.
    pub lamps: Vec<Vector2>,
    /// Chests: a glint of their own, so that a darker room still shows them.
    pub chests: Vec<Vector2>,
    at: PackedVector4Array,
    tint: PackedVector4Array,
}

impl Atmos {
    pub fn new(zone: &ZoneDef, zone_root: &Gd<Node2D>) -> Self {
        let doors = zone
            .exits
            .iter()
            .filter(|e| !e.cells.is_empty())
            .map(|e| {
                let n = e.cells.len() as f32;
                let (x, y) = e.cells.iter().fold((0.0, 0.0), |a, c| {
                    (a.0 + c.0 as f32 + 0.5, a.1 + c.1 as f32 + 0.5)
                });
                Vector2::new(x / n * TILE, y / n * TILE)
            })
            .collect();
        let mut a = Self {
            root: Node2D::new_alloc(),
            zone_root: zone_root.clone(),
            zone: zone.clone(),
            built: NOW,
            time: 20.0,
            world: None,
            quads: Vec::new(),
            fogs: Vec::new(),
            pools: Vec::new(),
            front: Vec::new(),
            plants: None,
            life: None,
            taken: Vec::new(),
            doors,
            lamps: Vec::new(),
            chests: zone
                .objects
                .iter()
                .filter(|o| matches!(o.kind, crate::logic::zone::ObjKind::Chest { .. }))
                .map(|o| {
                    let f = crate::logic::zone::cell_feet(o.cell.0, o.cell.1);
                    Vector2::new(f.x, f.y - 9.0)
                })
                .collect(),
            at: PackedVector4Array::new(),
            tint: PackedVector4Array::new(),
        };
        a.root.set_name("Atmos");
        let r = a.root.clone();
        a.zone_root.add_child(&r);
        a.build(style());
        a
    }

    pub fn biome(&self) -> Biome {
        self.zone.biome
    }

    fn decor(&self) -> Option<Gd<TileMapLayer>> {
        self.zone_root.try_get_node_as::<TileMapLayer>("Decor")
    }

    fn build(&mut self, s: Style) {
        // --- What was there goes ---
        for mut c in self.root.get_children().iter_shared() {
            self.root.remove_child(&c);
            c.queue_free();
        }
        if let Some(mut d) = self.decor()
            && let Some(bt) = biome_tiles(self.zone.biome)
        {
            for ((x, y), a) in std::mem::take(&mut self.taken) {
                d.set_cell_ex(Vector2i::new(x, y))
                    .source_id(bt.source_id)
                    .atlas_coords(Vector2i::new(a[0], a[1]))
                    .done();
            }
        }
        self.quads.clear();
        self.fogs.clear();
        self.pools.clear();
        self.front.clear();
        self.lamps.clear();
        (self.world, self.plants, self.life) = (None, None, None);
        self.built = s;
        if s == NOW {
            return;
        }
        // (The town is a warm, clear place: a breath of all that weather is enough.)
        let mut s = s;
        if self.zone.start {
            s.shade *= 0.8;
            s.haze *= 0.6;
            s.mid_fog *= 0.6;
            s.ground *= 0.6;
            s.shafts *= 0.65;
        }
        let l = look(self.zone.biome);
        if s.shade > 0.0 || s.grade > 0.0 {
            self.copy_screen(z::PROPS);
            let mut m = self.quad("World", "atmos_world", z::PROPS);
            for (k, v) in [
                ("shade", s.shade.to_variant()),
                ("cold", v3(s.cold)),
                ("warmth", s.warmth.to_variant()),
                ("grade", s.grade.to_variant()),
                ("low", v3(l.low)),
                ("high", v3(l.high)),
                ("sat", l.sat.to_variant()),
            ] {
                m.set_shader_parameter(k, &v);
            }
            if let Some(tex) = self.kept() {
                let cells = Vector2::new(self.zone.width as f32, self.zone.height as f32);
                m.set_shader_parameter("kept", &tex.to_variant());
                m.set_shader_parameter("cells", &cells.to_variant());
            }
            self.world = Some(m);
        }
        // --- Fog, back to front ---
        let fog = |a: &mut Self, name: &str, zi: i32, tone: [f32; 3], set: &[(&str, Variant)]| {
            let mut m = a.quad(name, "atmos_fog", zi);
            m.set_shader_parameter("tone", &v3(tone));
            for (k, v) in set {
                m.set_shader_parameter(*k, v);
            }
            a.fogs.push(m);
        };
        if s.haze > 0.0 {
            fog(
                self,
                "Haze",
                z::BACKDROP_FAR + 2,
                l.haze,
                &[
                    ("amount", s.haze.to_variant()),
                    ("even", 0.55f32.to_variant()),
                    ("rise", Vector2::new(0.45, 1.0).to_variant()),
                    ("parallax", 0.25f32.to_variant()),
                    ("size", Vector2::new(210.0, 44.0).to_variant()),
                    ("drift", 3.0f32.to_variant()),
                    ("levels", 6.0f32.to_variant()),
                ],
            );
        }
        if s.mid_fog > 0.0 {
            fog(
                self,
                "MidFog",
                z::BACKWALL + 1,
                l.mist,
                &[
                    ("amount", s.mid_fog.to_variant()),
                    ("rise", Vector2::new(0.15, 1.0).to_variant()),
                    ("parallax", 0.6f32.to_variant()),
                    ("size", Vector2::new(150.0, 24.0).to_variant()),
                    ("drift", 7.0f32.to_variant()),
                ],
            );
        }
        if s.shafts > 0.0 {
            // Behind the rock, and once more, weaker, in the open air before it.
            for (zi, k, p) in [(z::BACKWALL + 1, 1.0, 0.85f32), (z::PROPS, 0.4, 0.85)] {
                let mut m = self.quad("Shafts", "atmos_shafts", zi);
                m.set_shader_parameter("tone", &v3(l.shaft));
                m.set_shader_parameter("amount", &(s.shafts * k).to_variant());
                m.set_shader_parameter("dust", &(s.dust * k * 1.6).to_variant());
                m.set_shader_parameter("parallax", &p.to_variant());
                self.fogs.push(m);
            }
        }
        if s.ground > 0.0
            && let Some(kept) = self.kept()
            && let Some(tex) = self.floors()
        {
            let cells = Vector2::new(self.zone.width as f32, self.zone.height as f32);
            fog(
                self,
                "Ground",
                z::PROPS,
                l.mist,
                &[
                    ("amount", s.ground.to_variant()),
                    ("ground", 1.0f32.to_variant()),
                    ("floors", tex.to_variant()),
                    ("kept", kept.to_variant()),
                    ("cells", cells.to_variant()),
                    ("size", Vector2::new(64.0, 13.0).to_variant()),
                    ("drift", 9.0f32.to_variant()),
                    ("glow", 0.3f32.to_variant()),
                ],
            );
        }
        if s.wisps > 0.0 {
            fog(
                self,
                "Wisps",
                z::BACKDROP_NEAR - 1,
                l.mist,
                &[
                    ("amount", s.wisps.to_variant()),
                    ("rise", Vector2::new(0.5, 1.0).to_variant()),
                    ("parallax", 1.35f32.to_variant()),
                    ("size", Vector2::new(260.0, 34.0).to_variant()),
                    ("drift", 14.0f32.to_variant()),
                    ("levels", 3.0f32.to_variant()),
                ],
            );
        }
        if s.front {
            for part in ["top", "bottom"] {
                let path = format!(
                    "res://assets/mood/front_{}_{part}.png",
                    self.zone.biome.id()
                );
                let Some(tex) = texture(&path) else { continue };
                let size = tex.get_size();
                let mut sp = Sprite2D::new_alloc();
                sp.set_texture(&tex);
                sp.set_centered(false);
                sp.set_region_enabled(true);
                sp.set_texture_repeat(TextureRepeat::ENABLED);
                sp.set_material(&unshaded_material());
                sp.set_z_index(z::BACKDROP_NEAR + 1);
                self.root.add_child(&sp);
                self.front.push(Front {
                    sprite: sp,
                    size,
                    top: part == "top",
                });
            }
        }
        if s.sway || s.lamps > 0.0 {
            self.plant(s);
        }
        if s.life > 0.0 {
            let mut n = AtmosLife::new_alloc();
            n.set_name("Life");
            n.set_z_index(z::PROPS);
            n.set_material(&unshaded_material());
            {
                let mut b = n.bind_mut();
                b.drips = self.drips();
                b.bug = texture("res://assets/mood/insects.png");
                b.amount = s.life;
                b.width = self.zone.width;
                b.rock = (0..self.zone.width * self.zone.height)
                    .map(|i| self.zone.solid(i % self.zone.width, i / self.zone.width))
                    .collect();
                (b.mote, b.drip, b.rising) = (l.mote, l.drip, l.rising);
            }
            self.root.add_child(&n);
            self.life = Some(n);
        }
        if s.pools {
            self.puddles(&l);
        }
    }

    fn copy_screen(&mut self, zi: i32) {
        let mut c = BackBufferCopy::new_alloc();
        c.set_copy_mode(CopyMode::VIEWPORT);
        c.set_z_index(zi);
        self.root.add_child(&c);
    }

    fn quad(&mut self, name: &str, shader: &str, zi: i32) -> Gd<ShaderMaterial> {
        let (q, m) = quad(name, shader, view_area(), zi);
        self.root.add_child(&q);
        self.quads.push(q);
        m
    }

    /// Where fog lies: thick on a floor, thin two tiles up, full in pits. One texel per cell.
    fn floors(&self) -> Option<Gd<ImageTexture>> {
        let z = &self.zone;
        let mut img = Image::create(z.width, z.height, false, Format::R8)?;
        let floor = |x: i32, y: i32| z.looks_solid(x, y);
        for y in 0..z.height {
            for x in 0..z.width {
                let k = if floor(x, y) {
                    // (The lip of the floor itself, so that the fog hangs over its edge.)
                    if y > 0 && !floor(x, y - 1) { 0.5 } else { 0.0 }
                } else {
                    let up = (1..=4).find(|d| floor(x, y + d)).unwrap_or(9);
                    // Walls on both sides close by: a pit holds more.
                    let pit = (1..=9).any(|d| floor(x - d, y)) && (1..=9).any(|d| floor(x + d, y));
                    let k: f32 = match up {
                        1 => 0.8,
                        2 => 0.42,
                        3 => 0.12,
                        _ => 0.0,
                    };
                    if pit { (k * 1.3 + 0.1).min(1.0) } else { k }
                };
                img.set_pixel(x, y, Color::from_rgb(k, k, k));
            }
        }
        ImageTexture::create_from_image(&img)
    }

    /// What must not sink into the shade: things to use, things that hurt, the edge one walks on.
    fn kept(&self) -> Option<Gd<ImageTexture>> {
        use crate::logic::zone::ObjKind as K;
        let z = &self.zone;
        let mut img = Image::create(z.width, z.height, false, Format::R8)?;
        let mut put = |x: i32, y: i32, k: f32| {
            if x >= 0 && y >= 0 && x < z.width && y < z.height && img.get_pixel(x, y).r < k {
                img.set_pixel(x, y, Color::from_rgb(k, k, k));
            }
        };
        for y in 0..z.height {
            for x in 0..z.width {
                match z.cell(x, y) {
                    Cell::OneWay => put(x, y, 0.5),
                    Cell::Solid if y > 0 && z.cell(x, y - 1) == Cell::Air => put(x, y, 0.35),
                    _ => {}
                }
            }
        }
        for o in &z.objects {
            let (x, y) = o.cell;
            match o.kind {
                K::Deco(_) | K::Enemy(_) | K::Spawn | K::Hidden | K::Prop(_) | K::Npc(_) => {}
                K::Spikes { .. } | K::Vent { .. } => {
                    // (Their neighbours too: the map is read smoothly.)
                    for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                        put(x + dx, y + dy, 1.0);
                    }
                }
                K::Chest { .. } => {
                    for d in 0..2 {
                        put(x, y - d, 1.0);
                        put(x - 1, y - d, 0.8);
                        put(x + 1, y - d, 0.8);
                    }
                }
                _ => {
                    for d in 0..3 {
                        put(x, y - d, 0.9 - 0.2 * d as f32);
                    }
                }
            }
        }
        ImageTexture::create_from_image(&img)
    }

    /// Runs of ledges one can jump through, with the free cells under them: (x, y, length).
    fn ledges(&self) -> Vec<(i32, i32, i32)> {
        let z = &self.zone;
        let mut out = Vec::new();
        for y in 0..z.height {
            let mut x = 0;
            while x < z.width {
                let mut n = 0;
                while z.cell(x + n, y) == Cell::OneWay {
                    n += 1;
                }
                if n >= 2 {
                    out.push((x, y, n));
                }
                x += n.max(1);
            }
        }
        out
    }

    /// Takes grass, vines, roots and hanging lamps out of the tile layer and lets them move.
    fn plant(&mut self, style: Style) {
        let Some(bt) = biome_tiles(self.zone.biome) else {
            return;
        };
        let decos = self.zone.decorations(&bt.catalog);
        let mut plants: Vec<Plant> = Vec::new();
        let mut layer = self.decor();
        for ((x, y), name) in &decos {
            let Some(d) = bt.catalog.decorations.get(name) else {
                continue;
            };
            let vine = name.starts_with("vine");
            let hangs = vine || d.attach == "ceiling";
            let lamp = name == "lantern";
            if !(vine || name.starts_with("grass") || name == "roots" || (lamp && hangs)) {
                continue;
            }
            self.taken.push(((*x, *y), d.atlas));
            if let Some(l) = &mut layer {
                l.erase_cell(Vector2i::new(*x, *y));
            }
            // The next piece of the vine above it?
            if vine
                && let Some(p) = plants.iter_mut().find(|p| {
                    p.hangs && !p.lamp && p.cell.0 == *x && p.cell.1 + p.tiles.len() as i32 == *y
                })
            {
                p.tiles.push(d.atlas);
                continue;
            }
            plants.push(Plant {
                cell: (*x, *y),
                tiles: vec![d.atlas],
                hangs,
                lamp,
                lift: 0.0,
                push: 0.0,
                speed: 0.0,
                seed: rnd(self.zone.seed, x * 91 + y) * 6.3,
            });
        }
        // --- What the style adds ---
        let z = &self.zone;
        let mut busy: std::collections::HashSet<(i32, i32)> =
            decos.iter().map(|(c, _)| *c).collect();
        for o in &z.objects {
            busy.extend(
                (-1..=1).flat_map(|d| [(o.cell.0 + d, o.cell.1), (o.cell.0 + d, o.cell.1 - 1)]),
            );
        }
        let atlas = |name: &str| bt.catalog.decorations.get(name).map(|d| d.atlas);
        let mut add = |cell: (i32, i32), name: &str, hangs: bool, lamp: bool| {
            if let Some(a) = atlas(name)
                && busy.insert(cell)
            {
                plants.push(Plant {
                    cell,
                    tiles: vec![a],
                    hangs,
                    lamp,
                    lift: if hangs { LEDGE_GAP } else { 0.0 },
                    push: 0.0,
                    speed: 0.0,
                    seed: rnd(z.seed, cell.0 * 91 + cell.1) * 6.3,
                });
            }
        };
        let free = |x: i32, y: i32| z.cell(x, y) == Cell::Air && z.exit_at(x, y).is_none();
        for (x, y, n) in self.ledges() {
            let r = |k: i32| rnd(cell_hash(z.seed ^ 0x1A3, x, y), k);
            let mid = x + n / 2;
            if n >= 3 && r(1) < style.lamps && (1..=3).all(|d| free(mid, y + d)) {
                add((mid, y + 1), "lantern", true, true);
                self.lamps.push(Vector2::new(
                    (mid as f32 + 0.5) * TILE,
                    (y as f32 + 1.5) * TILE - LEDGE_GAP,
                ));
            }
            for c in x..x + n {
                if rnd(cell_hash(z.seed ^ 0x77, c, y), 2) < style.lush && free(c, y + 1) {
                    add(
                        (c, y + 1),
                        if c % 2 == 0 { "roots" } else { "vine_end" },
                        true,
                        false,
                    );
                }
            }
        }
        for y in 0..z.height - 1 {
            for x in 1..z.width - 1 {
                let r = rnd(cell_hash(z.seed ^ 0x6A5, x, y), 1);
                if r < style.lush && free(x, y) && z.solid(x, y + 1) {
                    add(
                        (x, y),
                        ["grass_1", "grass_2", "grass_3"][(r * 1000.0) as usize % 3],
                        false,
                        false,
                    );
                }
            }
        }
        let mut n = AtmosPlants::new_alloc();
        n.set_name("Plants");
        n.set_z_index(z::DECOR);
        n.set_material(&soft_material());
        {
            let mut b = n.bind_mut();
            b.plants = plants;
            b.tex = texture(&bt.catalog.texture);
            b.wind = if self.zone.biome == Biome::Gale {
                1.8
            } else {
                1.0
            };
        }
        self.root.add_child(&n);
        self.plants = Some(n);
    }

    fn drips(&self) -> Vec<Drip> {
        let z = &self.zone;
        let mut out = Vec::new();
        for y in 1..z.height {
            for x in 1..z.width - 1 {
                if z.cell(x, y) != Cell::Air
                    || !z.looks_solid(x, y - 1)
                    || z.exit_at(x, y).is_some()
                {
                    continue;
                }
                let h = cell_hash(z.seed ^ 0xD21B, x, y);
                if h % 13 != 0 {
                    continue;
                }
                let Some(down) = (y..z.height).find(|r| z.cell(x, r + 1) != Cell::Air) else {
                    continue;
                };
                if down - y < 2 {
                    continue;
                }
                let r = |k: i32| rnd(h, k);
                out.push(Drip {
                    x: (x as f32) * TILE + 3.0 + (10.0 * r(1)).floor(),
                    top: y as f32 * TILE,
                    floor: (down + 1) as f32 * TILE + 1.0,
                    period: 2.6 + 3.5 * r(2),
                    phase: 9.0 * r(3),
                });
            }
        }
        out
    }

    /// Puddles on long flat floors.
    fn puddles(&mut self, l: &Look) {
        let z = self.zone.clone();
        let mut spots = Vec::new();
        for y in 1..z.height {
            let flat = |x: i32| {
                x > 0
                    && x < z.width - 1
                    && z.solid(x, y)
                    && z.cell(x, y - 1) == Cell::Air
                    && !z.objects.iter().any(|o| o.cell == (x, y - 1))
                    && z.exit_at(x, y - 1).is_none()
            };
            let mut x = 1;
            while x < z.width {
                let h = cell_hash(z.seed ^ 0x9001, x, y);
                let len = 4 + (h >> 5 & 3) as i32;
                if h % 4 == 0 && (x - 1..=x + len).all(flat) {
                    spots.push((x, y, len));
                    x += len + 5;
                } else {
                    x += 1;
                }
            }
        }
        if spots.is_empty() {
            return;
        }
        self.copy_screen(z::FOREGROUND - 1);
        for (x, y, len) in spots {
            let w = len as f32 * TILE - 6.0;
            let extent = Vector2::new(w, 8.0);
            let (mut q, mut m) = quad(
                "Pool",
                "atmos_pool",
                Rect2::new(Vector2::ZERO, extent),
                z::FOREGROUND - 1,
            );
            q.set_position(Vector2::new(x as f32 * TILE + 3.0, y as f32 * TILE + 2.0));
            m.set_shader_parameter("extent", &extent.to_variant());
            m.set_shader_parameter("tone", &v3(l.low.map(|c| c * 0.17)));
            m.set_shader_parameter("shine", &v3(l.mist));
            self.root.add_child(&q);
            self.pools.push(m);
        }
    }

    /// Pixels the scenery drifts sideways by itself just now, each layer by its own share: the camera
    /// breathing without the play leaving its pixels.
    pub fn breath(&self) -> f32 {
        self.built.breath * 4.0 * (self.time * 0.31).sin()
    }

    /// Follows a switch of the style; whether there was one.
    pub fn sync(&mut self) -> bool {
        let s = style();
        let new = s != self.built;
        if new {
            self.build(s);
        }
        new
    }

    /// Once a frame. `lights`: what the pool shows (place, colour, strength); `bodies`: feet and
    /// speed of everyone who can brush against something.
    pub fn tick(
        &mut self,
        view: Vector2,
        dt: f32,
        fight: bool,
        lights: &[(Source, f32)],
        bodies: &[(Vector2, Vector2)],
    ) {
        let s = style();
        if s == NOW {
            return;
        }
        let dt = if super::prefs::ambient() { dt } else { 0.0 };
        self.time += dt;
        let origin = (view - VIEW / 2.0).round();
        for q in &mut self.quads {
            q.set_position(origin);
        }
        self.at.clear();
        self.tint.clear();
        for (l, energy) in lights.iter().take(MAX_LIGHTS) {
            self.at.push(Vector4::new(
                l.pos.x.round(),
                l.pos.y.round(),
                l.size.radius() * s.reach,
                *energy,
            ));
            self.tint
                .push(Vector4::new(l.color.r, l.color.g, l.color.b, 1.0));
        }
        let n = self.at.len() as i32;
        self.at.resize(MAX_LIGHTS);
        self.tint.resize(MAX_LIGHTS);
        for m in self.world.iter_mut().chain(&mut self.fogs) {
            m.set_shader_parameter("origin", &origin.to_variant());
            m.set_shader_parameter("time", &self.time.to_variant());
            m.set_shader_parameter("n_lights", &n.to_variant());
            m.set_shader_parameter("lights", &self.at.to_variant());
            m.set_shader_parameter("tints", &self.tint.to_variant());
        }
        for m in &mut self.pools {
            m.set_shader_parameter("time", &self.time.to_variant());
        }
        for f in &mut self.front {
            // (Nothing before the ground a boss marks.)
            f.sprite.set_visible(f.top || !fight);
            let off = (origin.x * 1.6).round().rem_euclid(f.size.x);
            f.sprite.set_region_rect(Rect2::new(
                Vector2::new(off, 0.0),
                Vector2::new(VIEW.x, f.size.y),
            ));
            // (They give way a little as the view climbs, and hide their cut edge.)
            let mid = self.zone.height as f32 * TILE / 2.0;
            let lean = ((view.y - mid) * 0.12).clamp(-14.0, 14.0).round();
            let y = if f.top {
                (-lean - 8.0).min(0.0)
            } else {
                (VIEW.y - f.size.y - lean + 8.0).max(VIEW.y - f.size.y)
            };
            f.sprite.set_position(origin + Vector2::new(0.0, y));
        }
        if let Some(p) = &mut self.plants {
            p.bind_mut().tick(dt, view, bodies);
        }
        if let Some(n) = &mut self.life {
            let mut b = n.bind_mut();
            b.time = self.time;
            b.view = view;
            b.lamps.clear();
            b.lamps.extend(
                lights
                    .iter()
                    .filter(|(l, _)| l.draws_insects())
                    .map(|(l, _)| l.pos),
            );
            b.base_mut().queue_redraw();
        }
    }
}
