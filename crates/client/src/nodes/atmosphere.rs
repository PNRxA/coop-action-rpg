//! The air between the lamps, drawn (docs/ATMOSPHERE.md; what it looks like where: `logic/atmosphere.rs`
//! and `data/atmosphere.json`).
//!
//! Two passes over the view: one behind the rock (drifting mist, light shafts) and one behind the
//! characters (the region's colours, shade between the lamps, mist on the floors). Both read a small
//! light map worked out once a frame. Over that single pixels: insects, drips, motes; plants and hanging
//! lamps that give way; dark shapes along the edges of the view.
//!
//! Players, foes, shots and loot are drawn above all of it, and the air round them is clear. It moves by
//! its own clock, which stands still with the calm picture. Without a window there is none of it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use godot::classes::back_buffer_copy::CopyMode;
use godot::classes::image::Format;
use godot::classes::{
    BackBufferCopy, FileAccess, INode2D, Image, ImageTexture, Node2D, ShaderMaterial, Sprite2D,
    Texture2D, TileMapLayer,
};
use godot::prelude::*;

use super::fx::shader_material;
use super::lighting::{soft_material, unshaded_material};
use super::sheet_sprite::texture;
use super::weather::{Show, Sky, Tones, WeatherLife};
use super::zone_view::{biome_tiles, z};
use super::{gv, lv};
use crate::logic::atmosphere::{self as air, Clear, Glow, LightMap, Look, Mount};
use crate::logic::autotile::cell_hash;
use crate::logic::math::V2;
use crate::logic::prefs::Atmosphere;
use crate::logic::weather::{self, Kind, Table};
use crate::logic::zone::{Biome, Cell as Tile, ObjKind, TILE, ZoneDef};

thread_local! {
    /// For tuning (`atmosphere` in the console): the level instead of the setting's, the file read anew.
    static LEVEL: Cell<Option<Atmosphere>> = const { Cell::new(None) };
    static DATA: RefCell<Option<Rc<air::Atmosphere>>> = const { RefCell::new(None) };
    static WEATHER: RefCell<Option<Rc<Table>>> = const { RefCell::new(None) };
    /// Goes up with every reading: what stands is built anew.
    static READING: Cell<u32> = const { Cell::new(0) };
    /// The shapes in front are there though nothing moves (`nodes/game/contrast.rs`).
    static FRONTS: Cell<bool> = const { Cell::new(false) };
}

/// Has the air built anew: nothing of it is on its way in or out.
pub fn anew() {
    READING.set(READING.get() + 1);
}

/// Shows the shapes in front, and what falls and flies, even while everything stands still.
pub fn keep_fronts() {
    FRONTS.set(true);
}

pub fn fronts_kept() -> bool {
    FRONTS.get()
}

/// The level for this run instead of the setting's; `None`: the setting's again.
pub fn force(level: Option<Atmosphere>) {
    LEVEL.set(level);
}

/// Reads `data/atmosphere.json` and `data/weather.json` from the project again.
pub fn reload() -> Result<(), String> {
    let text = FileAccess::get_file_as_string("res://data/atmosphere.json").to_string();
    let a = air::Atmosphere::parse(&text)?;
    let text = FileAccess::get_file_as_string("res://data/weather.json").to_string();
    let w = Table::parse(&text).map_err(|e| format!("weather.json: {e}"))?;
    DATA.with(|d| *d.borrow_mut() = Some(Rc::new(a)));
    WEATHER.with(|d| *d.borrow_mut() = Some(Rc::new(w)));
    anew();
    Ok(())
}

fn data<R>(f: impl FnOnce(&air::Atmosphere) -> R) -> R {
    match DATA.with(|d| d.borrow().clone()) {
        Some(a) => f(&a),
        None => f(air::atmosphere()),
    }
}

/// The table of the weather: as read last, else the build's.
pub fn weather_table<R>(f: impl FnOnce(&Table) -> R) -> R {
    match WEATHER.with(|d| d.borrow().clone()) {
        Some(t) => f(&t),
        None => f(weather::table()),
    }
}

/// The passes reach this far past the view (camera shake).
const BLEED: f32 = 24.0;
const VIEW: Vector2 = Vector2::new(640.0, 360.0);
/// How much darker it is right behind what must be seen.
const HUSH: f32 = 0.145;
/// How much faster than the play the front shapes pass.
const FRONT_SCALE: f32 = 1.6;
/// A lamp's cell in `lamps.png`: a column for each way it is fixed, a row for each region.
const LAMP_CELL: Vector2 = Vector2::new(16.0, 32.0);
/// Nothing further than this from the middle of the view is drawn or moved.
const NEAR: Vector2 = Vector2::new(345.0, 215.0);

/// What the far scenery is seen through: its tone, how much of it there is, whether the backdrop's own
/// light shafts give way to the air's, and how far heat makes it waver.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Haze {
    pub tone: [f32; 3],
    pub amount: f32,
    pub shafts_go: bool,
    pub shimmer: f32,
}

/// What the air is told every frame.
pub struct Moment<'a> {
    pub view: Vector2,
    pub dt: f32,
    /// A boss fight: nothing before the ground, thinner mist.
    pub fight: bool,
    /// How much of the usual light there is (darker worlds, the dark that falls, moods).
    pub dim: f32,
    pub lights: &'a [Glow],
    /// Feet and speed of everyone about.
    pub bodies: &'a [(V2, V2)],
    /// How far somebody has put out the lights, 0 to 1.
    pub dark: f32,
    /// What has to be seen.
    pub clear: &'a [Clear],
    /// What only front shapes must not cover.
    pub seen: &'a [V2],
    /// How solid each secret wall is drawn (`SecretWalls::solid`).
    pub walls: &'a [f32],
    pub sky: Sky,
    /// Water: from x, to x, its surface, its bed.
    pub waters: &'a [[f32; 4]],
}

fn v3(c: [f32; 3]) -> Variant {
    Vector3::new(c[0], c[1], c[2]).to_variant()
}

fn rgba(c: [f32; 3], a: f32) -> Color {
    Color::from_rgba(c[0], c[1], c[2], a)
}

/// 0 to 1 out of a seed and a number.
fn rnd(seed: u32, k: i32) -> f32 {
    ((cell_hash(seed, k, k.wrapping_mul(31) ^ 0x55) >> 8) & 0xffff) as f32 / 65_536.0
}

fn near(view: Vector2, at: Vector2) -> bool {
    (at.x - view.x).abs() < NEAR.x && (at.y - view.y).abs() < NEAR.y
}

/// A plain rectangle over the view for a shader to fill.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AirPass {
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for AirPass {
    fn draw(&mut self) {
        let area = Rect2::new(
            Vector2::new(-BLEED, -BLEED),
            VIEW + Vector2::new(BLEED, BLEED) * 2.0,
        );
        self.base_mut().draw_rect(area, Color::WHITE);
    }
}

/// The secret walls once more, as the pass behind the characters shows the rock beside them: they are
/// drawn before everybody, so that pass doesn't reach them, and without this one they would give
/// themselves away.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AirWalls {
    base: Base<Node2D>,
    walls: Vec<Vec<(i32, i32)>>,
    solid: Vec<f32>,
}

#[godot_api]
impl INode2D for AirWalls {
    fn draw(&mut self) {
        let walls = std::mem::take(&mut self.walls);
        let solid = std::mem::take(&mut self.solid);
        let mut b = self.base_mut();
        for (cells, k) in walls.iter().zip(&solid) {
            for (x, y) in cells {
                let at = Vector2::new(*x as f32, *y as f32) * TILE;
                let area = Rect2::new(at, Vector2::new(TILE, TILE));
                b.draw_rect(area, Color::from_rgba(1.0, 1.0, 1.0, *k));
            }
        }
        drop(b);
        (self.walls, self.solid) = (walls, solid);
    }
}

/// A plant or lamp that moves: a column of tiles fixed at its top or its foot.
struct Plant {
    cell: (i32, i32),
    tiles: Vec<[i32; 2]>,
    hangs: bool,
    /// Stiff: it swings hardly.
    lamp: bool,
    /// How far it is pushed aside (px at its free end) and how fast that changes.
    push: f32,
    speed: f32,
    seed: f32,
    /// How far it hangs above its cell.
    up: f32,
}

impl Plant {
    /// Any of it near the view.
    fn near(&self, view: Vector2) -> bool {
        let (x, top) = (self.cell.0 as f32 * TILE, self.cell.1 as f32 * TILE);
        let bottom = top + self.tiles.len() as f32 * TILE;
        (x - view.x).abs() < NEAR.x && top < view.y + NEAR.y && bottom > view.y - NEAR.y
    }
}

/// Grass, vines, roots and hanging lamps, drawn in strips that shift by whole pixels.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct AirPlants {
    base: Base<Node2D>,
    plants: Vec<Plant>,
    tex: Option<Gd<Texture2D>>,
    time: f32,
    view: Vector2,
    wind: f32,
    /// How far a draught bends them, to the right or (less than 0) to the left.
    lean: f32,
    /// Nobody brushes them aside.
    still: bool,
}

#[godot_api]
impl INode2D for AirPlants {
    fn draw(&mut self) {
        let Some(tex) = self.tex.clone() else {
            return;
        };
        let (view, t, wind, lean) = (self.view, self.time, self.wind, self.lean);
        let plants = std::mem::take(&mut self.plants);
        let mut b = self.base_mut();
        for p in &plants {
            let at = Vector2::new(p.cell.0 as f32 * TILE, p.cell.1 as f32 * TILE - p.up);
            let len = p.tiles.len() as f32 * TILE;
            if !p.near(view) {
                continue;
            }
            let amp = if p.lamp {
                1.3
            } else if p.hangs {
                1.2 + p.tiles.len() as f32
            } else {
                1.6
            };
            // A slow gust runs over the zone, a quicker shiver on top.
            let g = (t * 0.9 + at.x * 0.011).sin() * 0.7 + (t * 2.3 + p.seed).sin() * 0.3;
            let mut end = g * amp * wind + p.push;
            if lean != 0.0 {
                // (It tears at them, and never lets them quite up.)
                let gust =
                    0.72 + 0.2 * (t * 1.9 + at.x * 0.013).sin() + 0.08 * (t * 7.0 + p.seed).sin();
                end += lean * gust * if p.lamp { 0.6 } else { 1.0 };
            }
            for (i, atlas) in p.tiles.iter().enumerate() {
                let src = Vector2::new(atlas[0] as f32 * TILE, atlas[1] as f32 * TILE);
                let shift = |row: i32| {
                    let y = i as f32 * TILE + row as f32 + 0.5;
                    let k = if p.hangs { y / len } else { 1.0 - y / len };
                    (end * k * k.sqrt()).round()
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

impl AirPlants {
    fn tick(&mut self, time: f32, dt: f32, lean: f32, m: &Moment) {
        self.time = time;
        self.lean = lean;
        self.view = m.view;
        // (A spring: it swings back past the middle and settles.)
        let dt = dt.min(0.05);
        for p in &mut self.plants {
            let x = (p.cell.0 as f32 + 0.5) * TILE;
            let top = p.cell.1 as f32 * TILE;
            if !p.near(m.view) {
                continue;
            }
            let bottom = top + p.tiles.len() as f32 * TILE;
            if self.still {
                continue;
            }
            let want = air::brushed(x, top, bottom, p.hangs, m.bodies);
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
pub struct AirLife {
    base: Base<Node2D>,
    drips: Vec<Drip>,
    /// Lamps that insects come to.
    lamps: Vec<Vector2>,
    /// The zone's rock, row by row (nothing flies in it).
    rock: Vec<bool>,
    width: i32,
    bug: Option<Gd<Texture2D>>,
    time: f32,
    view: Vector2,
    motes: f32,
    insects: f32,
    mote: [f32; 3],
    drip: [f32; 3],
    rising: bool,
    ash: f32,
    /// How fast its flakes go: 1, or less for the Eaves' dust.
    pace: f32,
    flake: Option<Gd<Texture2D>>,
}

#[godot_api]
impl INode2D for AirLife {
    fn draw(&mut self) {
        // (Taken out for the time of the drawing, for the base is borrowed.)
        let me = AirLifeParts {
            drips: std::mem::take(&mut self.drips),
            lamps: std::mem::take(&mut self.lamps),
            rock: std::mem::take(&mut self.rock),
        };
        self.draw_drips(&me);
        self.draw_motes(&me);
        self.draw_insects(&me);
        self.draw_ash(&me);
        (self.drips, self.lamps, self.rock) = (me.drips, me.lamps, me.rock);
    }
}

struct AirLifeParts {
    drips: Vec<Drip>,
    lamps: Vec<Vector2>,
    rock: Vec<bool>,
}

impl AirLife {
    /// A bead gathers, falls, and three pixels jump up where it lands.
    fn draw_drips(&mut self, me: &AirLifeParts) {
        let (t, view, tone) = (self.time, self.view, self.drip);
        let mut b = self.base_mut();
        let mut dot = |x: f32, y: f32, h: f32, a: f32| {
            let at = Vector2::new(x.round(), y.round());
            b.draw_rect(Rect2::new(at, Vector2::new(1.0, h)), rgba(tone, a));
        };
        for d in &me.drips {
            if (d.x - view.x).abs() > NEAR.x || d.top > view.y + NEAR.y || d.floor < view.y - NEAR.y
            {
                continue;
            }
            let s = (t + d.phase).rem_euclid(d.period);
            let fall = ((d.floor - d.top) / 260.0).sqrt();
            if s < 0.9 {
                dot(d.x, d.top, 1.0 + (s * 2.2).floor(), 0.7);
            } else if s < 0.9 + fall {
                let k = s - 0.9;
                dot(d.x, d.top + 260.0 * k * k, 4.0, 0.8);
            } else if s < 1.2 + fall {
                let k = (s - 0.9 - fall) / 0.3;
                let up = (k * (1.0 - k) * 16.0).round();
                for side in [-1.0f32, 0.0, 1.0] {
                    let x = d.x + side * (1.0 + k * 4.0);
                    dot(
                        x,
                        d.floor - 1.0 - up * (1.4 - side.abs() * 0.4),
                        1.0,
                        1.0 - k,
                    );
                }
            }
        }
    }

    /// Up to three to a cell of the world, on a slow walk, most of the time dark. Sparks rise.
    fn draw_motes(&mut self, me: &AirLifeParts) {
        const SIZE: f32 = 72.0;
        if self.motes <= 0.0 {
            return;
        }
        let (t, view, most, tone) = (self.time, self.view, self.motes, self.mote);
        let (rising, width) = (self.rising, self.width);
        let open = |x: f32, y: f32| {
            let (c, r) = ((x / TILE).floor() as i32, (y / TILE).floor() as i32);
            c >= 0 && r >= 0 && c < width && me.rock.get((r * width + c) as usize) == Some(&false)
        };
        let mut b = self.base_mut();
        let mut dot = |x: f32, y: f32, w: f32, h: f32, a: f32| {
            let at = Vector2::new(x.round(), y.round());
            b.draw_rect(Rect2::new(at, Vector2::new(w, h)), rgba(tone, a));
        };
        let c0 = ((view.x - 340.0) / SIZE).floor() as i32;
        let r0 = ((view.y - 200.0) / SIZE).floor() as i32;
        for (r, c) in (r0..r0 + 7).flat_map(|r| (c0..c0 + 11).map(move |c| (r, c))) {
            for n in 0..3u32 {
                let seed = cell_hash(77 + n, c, r);
                let h = |k: i32| rnd(seed, k);
                if h(0) > most * 0.75 {
                    continue;
                }
                let (x0, y0) = ((c as f32 + h(1)) * SIZE, (r as f32 + h(2)) * SIZE);
                let (x, y, k) = if rising {
                    let life = 3.0 + 3.0 * h(3);
                    let p = ((t + h(4) * 9.0) / life).fract();
                    (
                        x0 + (t * 1.7 + h(5) * 6.0).sin() * 5.0 + p * 14.0,
                        y0 + 40.0 - p * 90.0,
                        (p * 6.0).min(1.0) * (1.0 - p),
                    )
                } else {
                    let w = 0.25 + 0.3 * h(3);
                    let glow = (t * (0.5 + 0.5 * h(7)) + h(8) * 6.3).sin();
                    (
                        x0 + (t * w + h(4) * 6.3).sin() * 20.0 + (t * 1.1 + h(5)).sin() * 3.0,
                        y0 + (t * w * 0.8 + h(6) * 6.3).cos() * 14.0,
                        (glow * 1.4 - 0.2).clamp(0.0, 1.0),
                    )
                };
                if k > 0.06 && open(x, y) {
                    // (Faint pixels round a bright one: a glow without a blur.)
                    dot(x - 1.0, y, 3.0, 1.0, 0.3 * k);
                    dot(x, y - 1.0, 1.0, 3.0, 0.3 * k);
                    dot(x, y, 1.0, 1.0, k);
                }
            }
        }
    }

    /// Flakes that tumble down, one to a cell of the world.
    fn draw_ash(&mut self, me: &AirLifeParts) {
        const SIZE: f32 = 58.0;
        let Some(tex) = self.flake.clone().filter(|_| self.ash > 0.0) else {
            return;
        };
        let (t, view, most, width) = (self.time * self.pace, self.view, self.ash, self.width);
        let open = |p: Vector2| {
            let (c, r) = ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32);
            c >= 0 && r >= 0 && c < width && me.rock.get((r * width + c) as usize) == Some(&false)
        };
        let mut b = self.base_mut();
        let c0 = ((view.x - NEAR.x) / SIZE).floor() as i32;
        let r0 = ((view.y - NEAR.y) / SIZE).floor() as i32;
        for (r, c) in (r0..r0 + 9).flat_map(|r| (c0..c0 + 13).map(move |c| (r, c))) {
            let seed = cell_hash(991, c, r);
            let h = |k: i32| rnd(seed, k);
            if h(0) > most {
                continue;
            }
            // (Round and round through its cell and the next: it never jumps before one's eyes.)
            let life = 9.0 + 7.0 * h(1);
            let p = (t / life + h(2)).fract();
            let at = Vector2::new(
                (c as f32 + h(3)) * SIZE + (t * 0.9 + h(4) * 6.3).sin() * 9.0,
                (r as f32 - 0.5 + 2.0 * p) * SIZE,
            );
            if !open(at) {
                continue;
            }
            let f = ((t * 2.2 + h(5) * 3.0) as i32).rem_euclid(3) as f32;
            let size = Vector2::new(8.0, 8.0);
            let k = (p * 6.0).min((1.0 - p) * 6.0).min(1.0);
            b.draw_texture_rect_region_ex(
                &tex,
                Rect2::new((at - size / 2.0).round(), size),
                Rect2::new(Vector2::new(f * 8.0, 0.0), size),
            )
            .modulate(Color::from_rgba(1.0, 1.0, 1.0, k))
            .done();
        }
    }

    /// Each on its own knot of a path about a lamp.
    fn draw_insects(&mut self, me: &AirLifeParts) {
        let Some(tex) = self.bug.clone().filter(|_| self.insects > 0.0) else {
            return;
        };
        let (t, view, most) = (self.time, self.view, self.insects);
        let mut b = self.base_mut();
        for l in me.lamps.iter().filter(|l| near(view, **l)) {
            let seed = cell_hash(5, l.x as i32, l.y as i32);
            for m in 0..(1.0 + 2.6 * rnd(seed, 1) * most) as i32 {
                let h = |k: i32| rnd(seed, m * 17 + k + 3);
                let (w, r) = (1.1 + 1.3 * h(1), 8.0 + 13.0 * h(2));
                let path = |t: f32| {
                    *l + Vector2::new(
                        (t * w + h(3) * 6.3).sin() * r + (t * w * 2.7 + h(4) * 6.3).sin() * 4.0,
                        (t * w * 1.4 + h(5) * 6.3).cos() * r * 0.6 + (t * 3.7 + h(6)).sin() * 3.0,
                    )
                };
                let (at, was) = (path(t), path(t - 0.05));
                let f = ((t * 14.0 + h(7) * 4.0) as i32).rem_euclid(4) as f32;
                let size = Vector2::new(8.0, 8.0);
                let mut to = Rect2::new((at - size / 2.0).round(), size);
                if at.x < was.x {
                    to.size.x = -8.0;
                }
                b.draw_texture_rect_region(&tex, to, Rect2::new(Vector2::new(f * 8.0, 0.0), size));
            }
        }
    }
}

/// One dark shape before the camera, out of the strip along the top or the bottom edge.
struct Front {
    sprite: Gd<Sprite2D>,
    /// Its columns in the strip, and how many the strip has (it comes round again).
    x: f32,
    size: Vector2,
    period: f32,
    top: bool,
    /// 0 out of sight, 1 there; `None` before its first frame (no fading in with the zone).
    shown: Option<f32>,
}

/// A great dark shape in an upper corner of the view. It leans with the camera, and draws back out of
/// the view while anything to be seen is behind it.
struct Corner {
    sprite: Gd<Sprite2D>,
    left: bool,
    /// Which of its 16 px squares have something in them, row by row.
    mask: Vec<bool>,
    /// How far it is drawn back, 0 to 1, and how long nothing has been behind it.
    back: Option<f32>,
    free: f32,
}

/// Half of what a chest, a lever, a ledge, a piece of loot takes up, a little more than less.
const THING: V2 = V2::new(9.0, 11.0);

/// The size of a corner's shape, and its squares.
const CORNER: Vector2 = Vector2::new(320.0, 200.0);
const SQUARE: i32 = 16;

/// The shapes of a strip: runs of columns (from, to) with something in them.
fn shapes(tex: &Gd<Texture2D>) -> Vec<(i32, i32)> {
    /// Shapes closer than this belong together.
    const GAP: i32 = 12;
    let Some(mut img) = tex.get_image() else {
        return Vec::new();
    };
    img.convert(Format::RGBA8);
    let (w, data) = (img.get_width(), img.get_data());
    let mut out: Vec<(i32, i32)> = Vec::new();
    for x in 0..w {
        let column = data.as_slice().iter().skip(x as usize * 4 + 3);
        if column.step_by(w as usize * 4).all(|a| *a < 128) {
            continue;
        }
        match out.last_mut() {
            Some((_, to)) if x - *to < GAP => *to = x + 1,
            _ => out.push((x, x + 1)),
        }
    }
    out
}

/// The air of the zone we are in. Built with the zone, and anew when the setting changes.
pub struct Air {
    root: Gd<Node2D>,
    zone_root: Gd<Node2D>,
    zone: ZoneDef,
    look: Option<Look>,
    /// The one that was built, and the same as the weather has it just now.
    built: Option<Look>,
    now: Option<Look>,
    /// Built for a photo's weather: with its passes although the settings have fewer or none.
    posed: bool,
    weather: Option<Gd<WeatherLife>>,
    /// How much of a weather was drawn last.
    shown: Show,
    /// The clock of mist and banks, which weather hurries, and which way the wind goes here.
    drift: f32,
    wind: f32,
    level: Atmosphere,
    reading: u32,
    moves: bool,
    time: f32,
    air: Option<Gd<ShaderMaterial>>,
    world: Option<Gd<ShaderMaterial>>,
    passes: Vec<Gd<AirPass>>,
    front: Vec<Front>,
    corners: Vec<Corner>,
    plants: Option<Gd<AirPlants>>,
    /// The hanging lamps, for a draught to swing.
    swings: Option<Gd<AirPlants>>,
    life: Option<Gd<AirLife>>,
    /// Cells taken out of the zone's own layer while they sway.
    taken: Vec<((i32, i32), [i32; 2])>,
    /// Where the zone's lamps shine from, and what is drawn of them.
    lamps: Vec<V2>,
    lamp_sprites: Vec<Gd<Sprite2D>>,
    chests: Vec<(String, V2)>,
    /// The secret walls' cells, and the pass over them.
    walls: Vec<Vec<(i32, i32)>>,
    veil: Option<(Gd<AirWalls>, Gd<ShaderMaterial>)>,
    /// How far a boss fight has come up, 0 to 1.
    fight: Option<f32>,
    /// What the shaders were last told: how calm it is, how far the fight has come up, the weather (its
    /// strength in 255 steps).
    sent: Option<(f32, f32, Kind, u8, Show)>,
    /// Whether there are front shapes (not in the calm picture, which has no near scenery either).
    fronts: bool,
    /// Everything one uses, finds or fears: the air over it stays clear.
    things: Vec<Clear>,
    /// What front shapes must not cover, besides what is told each frame: all one uses, looks for or
    /// stands on.
    kept: Vec<V2>,
    map: LightMap,
    map_image: Option<Gd<Image>>,
    map_tex: Option<Gd<ImageTexture>>,
    map_bytes: PackedByteArray,
    clear: Vec<Clear>,
}

impl Air {
    pub fn new(zone: &ZoneDef, zone_root: &Gd<Node2D>) -> Self {
        let look = data(|a| a.of(zone));
        let mut root = Node2D::new_alloc();
        root.set_name("Air");
        let mut zone_root = zone_root.clone();
        zone_root.add_child(&root);
        // (Test hook `--air-time=SECONDS`: another moment for pictures of it standing still.)
        let start = super::arg_value("--air-time")
            .and_then(|v| v.parse().ok())
            .unwrap_or(20.0);
        Self {
            root,
            zone_root,
            built: None,
            now: None,
            look,
            posed: false,
            weather: None,
            shown: Show::Nothing,
            drift: start,
            wind: weather::wind(&zone.id),
            level: Atmosphere::Off,
            reading: READING.get(),
            moves: true,
            time: start,
            air: None,
            world: None,
            passes: Vec::new(),
            front: Vec::new(),
            corners: Vec::new(),
            plants: None,
            swings: None,
            life: None,
            taken: Vec::new(),
            lamps: Vec::new(),
            lamp_sprites: Vec::new(),
            chests: chests(zone),
            walls: Vec::new(),
            veil: None,
            fight: None,
            sent: None,
            fronts: false,
            things: clearings(zone),
            kept: kept(zone),
            map: LightMap::new(),
            map_image: None,
            map_tex: None,
            map_bytes: PackedByteArray::new(),
            clear: Vec::new(),
            zone: zone.clone(),
        }
    }

    /// How much of a weather is drawn, whatever was asked for.
    pub fn shown(&self) -> Show {
        if self.off() && !self.posed {
            Show::Nothing
        } else {
            self.shown
        }
    }

    /// Off, or nothing to show here.
    pub fn off(&self) -> bool {
        self.level == Atmosphere::Off
    }

    /// The region's lamp colour and where its lamps shine from.
    pub fn lamps(&self) -> impl Iterator<Item = (Vector2, Color)> + '_ {
        let tone = self.look.as_ref().map_or([1.0; 3], |l| l.lamp_tone);
        self.lamps.iter().map(move |p| (gv(*p), rgba(tone, 1.0)))
    }

    /// The chests (id, place) while there is any air.
    pub fn chests(&self) -> impl Iterator<Item = (&str, Vector2)> + '_ {
        self.chests
            .iter()
            .filter(|_| !self.off())
            .map(|(id, p)| (id.as_str(), gv(*p)))
    }

    /// The zone's secret walls, told before the first frame.
    pub fn set_walls(&mut self, walls: Vec<Vec<(i32, i32)>>) {
        self.walls = walls;
    }

    /// The zone as a photo shows it (`Lighting::set_veil`): with rock where there is none, which is one of
    /// the `walls`. Built anew.
    pub fn set_zone(&mut self, zone: ZoneDef, walls: Vec<Vec<(i32, i32)>>) {
        (self.chests, self.things, self.kept) = (chests(&zone), clearings(&zone), kept(&zone));
        (self.zone, self.walls) = (zone, walls);
        if !self.off() || self.posed {
            self.build();
        }
    }

    /// Its place among the zone's layers.
    pub fn place(&self) -> i32 {
        self.root.get_index()
    }

    /// How the backdrop looks through it.
    pub fn haze(&self) -> Haze {
        match &self.now {
            Some(l) if self.posed && self.off() => Haze {
                tone: l.haze_tone,
                amount: l.haze,
                ..Haze::default()
            },
            Some(l) if !self.off() => {
                let full = self.level == Atmosphere::Full;
                Haze {
                    tone: l.haze_tone,
                    amount: l.haze,
                    shafts_go: full && l.shafts > 0.0,
                    shimmer: if full { l.heat } else { 0.0 },
                }
            }
            _ => Haze::default(),
        }
    }

    /// Its own clock (it stands still with the calm picture).
    pub fn time(&self) -> f32 {
        self.time
    }

    /// The colour a crystal's light takes here (`seed`: which one it is), if they have some.
    pub fn facet(&self, seed: f32) -> Option<Color> {
        let l = self
            .look
            .as_ref()
            .filter(|l| !self.off() && !l.facets.is_empty())?;
        Some(rgba(l.facets[seed.abs() as usize % l.facets.len()], 1.0))
    }

    /// How far beyond itself a lamp reaches here.
    pub fn reach(&self) -> f32 {
        let l = self.look.as_ref().filter(|_| !self.off());
        l.map_or(1.0, |l| l.reach)
    }

    /// Follows the setting. `whole`: the view shows more than its 640x360 (the free camera zoomed
    /// out, pictures of a whole zone), which the air doesn't fill: then there is none.
    /// `sky`: with a photo's weather there are passes for it, whatever the setting.
    pub fn sync(&mut self, whole: bool, sky: Sky) {
        let level = if self.look.is_some() && !whole {
            LEVEL.get().unwrap_or_else(super::prefs::atmosphere)
        } else {
            Atmosphere::Off
        };
        self.moves = super::prefs::atmosphere_moves();
        let fronts = (self.moves
            && super::prefs::parallax() == crate::logic::prefs::ParallaxMode::Full)
            || FRONTS.get();
        let posed =
            sky.picture && sky.now.kind != Kind::Clear && !whole && level != Atmosphere::Full;
        // (An air there is only for the photo's sake moves by the calm picture's word alone.)
        if posed && level == Atmosphere::Off {
            self.moves = super::prefs::ambient();
        }
        let reading = READING.get();
        if (level, reading, fronts, posed) == (self.level, self.reading, self.fronts, self.posed) {
            return;
        }
        if reading != self.reading {
            self.look = data(|a| a.of(&self.zone));
        }
        (self.level, self.reading, self.fronts) = (level, reading, fronts);
        self.posed = posed;
        self.build();
    }

    fn decor(&self) -> Option<Gd<TileMapLayer>> {
        self.zone_root.try_get_node_as::<TileMapLayer>("Decor")
    }

    fn build(&mut self) {
        self.clear_away();
        (self.fight, self.sent) = (None, None);
        let bare = self.off();
        let look = if bare {
            // (A place without an air of its own: its region's tones.)
            (self.look.clone())
                .or_else(|| data(|a| a.regions.get(self.zone.biome.id()).cloned()))
                .filter(|_| self.posed)
                .map(|l| l.bare())
        } else {
            self.look.clone()
        };
        self.now.clone_from(&look);
        self.built.clone_from(&look);
        let Some(l) = look else {
            return;
        };
        let full = self.level == Atmosphere::Full;
        let blank = Image::create(LightMap::W as i32, LightMap::H as i32, false, Format::RGBA8);
        self.map_tex = blank.as_ref().and_then(ImageTexture::create_from_image);
        self.map_image = blank;
        self.map_bytes.resize(LightMap::W * LightMap::H * 4);
        let mist = texture("res://assets/atmosphere/mist.png").filter(|_| full || self.posed);
        if let Some(mist) = &mist {
            let mut m = self.pass("AirBack", "atmosphere_air", z::BACKWALL + 1);
            m.set_shader_parameter("mist_tex", &mist.to_variant());
            m.set_shader_parameter("mist_tone", &v3(l.mist_tone));
            m.set_shader_parameter("shaft_tone", &v3(l.shaft_tone));
            if let Some(t) = texture("res://assets/atmosphere/shafts.png") {
                m.set_shader_parameter("shaft_tex", &t.to_variant());
            }
            if let Some(t) = texture("res://assets/atmosphere/mist_banks.png") {
                m.set_shader_parameter("bank_tex", &t.to_variant());
            }
            if let Some(t) = texture("res://assets/atmosphere/weather_far.png") {
                m.set_shader_parameter("sheet_tex", &t.to_variant());
            }
            m.set_shader_parameter("heat_tone", &v3(l.heat_tone));
            m.set_shader_parameter("spot_tone", &v3(l.spot_tone));
            // (It falls where the boss is at home.)
            let boss = self.zone.objects.iter().find(|o| match &o.kind {
                ObjKind::Enemy(e) => !e.summon,
                _ => false,
            });
            let middle =
                boss.map_or(self.zone.width as f32 * 0.5, |o| o.cell.0 as f32 + 0.5) * TILE;
            m.set_shader_parameter("spot_x", &middle.to_variant());
            self.air = Some(m);
        }
        // (Reading the picture back is the dear part: Reduced does without.)
        let shader = if full {
            self.copy_picture(z::PROPS);
            "atmosphere_world"
        } else {
            "atmosphere_shade"
        };
        let (w, h) = (self.zone.width, self.zone.height);
        let bytes = PackedByteArray::from(air::ground_map(&self.zone).as_slice());
        let cells = Image::create_from_data(w, h, false, Format::RGB8, &bytes)
            .and_then(|i| ImageTexture::create_from_image(&i));
        let mut m = self.pass("AirWorld", shader, z::PROPS);
        for (k, v) in [
            ("shade", l.shade.to_variant()),
            ("cold", v3(l.cold)),
            ("grade", l.grade.to_variant()),
            ("low", v3(l.low)),
            ("high", v3(l.high)),
            ("sat", l.sat.to_variant()),
            ("mist_tone", v3(l.mist_tone)),
            ("depth", l.depth.to_variant()),
            ("edges", l.edges.to_variant()),
            ("glow", l.glow.to_variant()),
            ("heat_tone", v3(l.heat_tone)),
        ] {
            m.set_shader_parameter(k, &v);
        }
        if let Some(mist) = &mist {
            m.set_shader_parameter("mist_tex", &mist.to_variant());
        }
        if let Some(t) = cells {
            let size = Vector2::new(w as f32, h as f32) * TILE;
            for m in self.air.iter_mut().chain([&mut m]) {
                m.set_shader_parameter("cells", &t.to_variant());
                m.set_shader_parameter("zone_size", &size.to_variant());
            }
        }
        if !self.walls.is_empty() {
            self.veil_walls(&m, full);
        }
        if bare {
            m.set_shader_parameter("hush", &0.0f32.to_variant());
        }
        self.world = Some(m);
        self.bring_weather(&l);
        if bare {
            return;
        }
        self.hang_lamps(full);
        if l.front && self.fronts {
            self.front();
            self.frame();
        }
        if full && l.sway > 0.0 {
            self.plant(l.sway);
        }
        if full && (l.motes > 0.0 || l.drips > 0.0 || l.insects > 0.0 || l.ash > 0.0) {
            self.bring_life(&l);
        }
    }

    /// Everything it added goes, and the zone's own layer is whole again.
    fn clear_away(&mut self) {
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
        self.passes.clear();
        self.front.clear();
        self.corners.clear();
        self.lamps.clear();
        self.lamp_sprites.clear();
        (self.air, self.world, self.veil) = (None, None, None);
        (self.plants, self.swings, self.life, self.weather) = (None, None, None, None);
        (self.map_tex, self.map_image) = (None, None);
    }

    /// What is drawn so far, for a pass from there on to read.
    fn copy_picture(&mut self, zi: i32) {
        let mut copy = BackBufferCopy::new_alloc();
        copy.set_copy_mode(CopyMode::VIEWPORT);
        copy.set_z_index(zi);
        self.root.add_child(&copy);
    }

    /// The pass behind the characters again, over the secret walls alone.
    fn veil_walls(&mut self, world: &Gd<ShaderMaterial>, full: bool) {
        let mut m = world.duplicate_resource();
        // (It lies in the world and not on the view.)
        m.set_shader_parameter("origin", &Vector2::ZERO.to_variant());
        if full {
            self.copy_picture(z::FOREGROUND);
        }
        let mut n = AirWalls::new_alloc();
        n.set_name("AirWalls");
        n.set_z_index(z::FOREGROUND);
        n.set_material(&m);
        n.bind_mut().walls = self.walls.clone();
        self.root.add_child(&n);
        self.veil = Some((n, m));
    }

    fn pass(&mut self, name: &str, shader: &str, zi: i32) -> Gd<ShaderMaterial> {
        let mut p = AirPass::new_alloc();
        let mut m = shader_material(&format!("res://shaders/{shader}.gdshader"));
        if let Some(t) = &self.map_tex {
            m.set_shader_parameter("light", &t.to_variant());
        }
        m.set_shader_parameter("light_size", &gv(LightMap::size()).to_variant());
        p.set_name(name);
        p.set_material(&m);
        p.set_z_index(zi);
        self.root.add_child(&p);
        self.passes.push(p);
        m
    }

    fn hang_lamps(&mut self, full: bool) {
        let Some(tex) = texture("res://assets/atmosphere/lamps.png") else {
            return;
        };
        let row = Biome::ALL
            .iter()
            .position(|b| *b == self.zone.biome)
            .unwrap_or(0) as f32;
        let mut swings = Vec::new();
        for lamp in data(|a| a.lamps(&self.zone.id).to_vec()) {
            // (In a photo's rock.)
            if self.zone.solid(lamp.0, lamp.1) {
                continue;
            }
            if let Some(why) = air::lamp_fault(&self.zone, &lamp) {
                godot_warn!("[atmosphere] {}: {lamp:?} {why}", self.zone.id);
            }
            let hangs = lamp.2 == Mount::Hang;
            // (A ledge one jumps through is thinner than its cell.)
            let thin = hangs && self.zone.cell(lamp.0, lamp.1 - 1) == Tile::OneWay;
            let at = lamp.anchor() - V2::new(0.0, if thin { 7.0 } else { 0.0 });
            self.lamps
                .push(at + V2::new(0.0, if hangs { 14.0 } else { -20.0 }));
            if hangs && full {
                let row = row as i32 * 2;
                swings.push(Plant {
                    cell: (lamp.0, lamp.1),
                    tiles: vec![[0, row], [0, row + 1]],
                    hangs: true,
                    lamp: true,
                    push: 0.0,
                    speed: 0.0,
                    seed: rnd(self.zone.seed, lamp.0 * 91 + lamp.1) * 6.3,
                    up: if thin { 7.0 } else { 0.0 },
                });
                continue;
            }
            let mut s = Sprite2D::new_alloc();
            s.set_texture(&tex);
            s.set_centered(false);
            s.set_region_enabled(true);
            let col = if hangs { 0.0 } else { 1.0 };
            s.set_region_rect(Rect2::new(
                Vector2::new(col * LAMP_CELL.x, row * LAMP_CELL.y),
                LAMP_CELL,
            ));
            let up = if hangs { 0.0 } else { LAMP_CELL.y };
            s.set_position(gv(at) - Vector2::new(LAMP_CELL.x / 2.0, up));
            s.set_z_index(z::DECOR);
            s.set_material(&unshaded_material());
            self.root.add_child(&s);
            self.lamp_sprites.push(s);
        }
        if !swings.is_empty() {
            let mut n = AirPlants::new_alloc();
            n.set_name("AirLamps");
            n.set_z_index(z::DECOR);
            n.set_material(&unshaded_material());
            {
                let mut b = n.bind_mut();
                (b.plants, b.tex, b.still) = (swings, Some(tex), true);
            }
            self.root.add_child(&n);
            self.swings = Some(n);
        }
    }

    fn front(&mut self) {
        for part in ["top", "bottom"] {
            let id = self.zone.biome.id();
            let Some(tex) = texture(&format!("res://assets/atmosphere/front_{id}_{part}.png"))
            else {
                continue;
            };
            let whole = tex.get_size();
            for (from, to) in shapes(&tex) {
                let size = Vector2::new((to - from) as f32, whole.y);
                let mut s = Sprite2D::new_alloc();
                s.set_texture(&tex);
                s.set_centered(false);
                s.set_region_enabled(true);
                s.set_region_rect(Rect2::new(Vector2::new(from as f32, 0.0), size));
                s.set_material(&unshaded_material());
                s.set_z_index(z::BACKDROP_NEAR + 1);
                self.root.add_child(&s);
                self.front.push(Front {
                    sprite: s,
                    x: from as f32,
                    size,
                    period: whole.x,
                    top: part == "top",
                    shown: None,
                });
            }
        }
    }

    fn frame(&mut self) {
        let id = self.zone.biome.id();
        let Some(tex) = texture(&format!("res://assets/atmosphere/frame_{id}.png")) else {
            return;
        };
        let Some(mut img) = tex.get_image() else {
            return;
        };
        img.convert(Format::RGBA8);
        let (wide, data) = (img.get_width(), img.get_data());
        for left in [true, false] {
            let x0 = if left { 0 } else { CORNER.x as i32 };
            let (cols, rows) = (
                CORNER.x as i32 / SQUARE,
                (CORNER.y as i32 + SQUARE - 1) / SQUARE,
            );
            let full = |c: i32, r: i32| {
                let ys = r * SQUARE..((r + 1) * SQUARE).min(CORNER.y as i32);
                ys.flat_map(|y| (0..SQUARE).map(move |x| (x0 + c * SQUARE + x, y)))
                    .any(|(x, y)| data.as_slice()[((y * wide + x) * 4 + 3) as usize] > 128)
            };
            let mask = (0..rows)
                .flat_map(|r| (0..cols).map(move |c| (c, r)))
                .map(|(c, r)| full(c, r))
                .collect();
            let mut s = Sprite2D::new_alloc();
            s.set_texture(&tex);
            s.set_centered(false);
            s.set_region_enabled(true);
            s.set_region_rect(Rect2::new(Vector2::new(x0 as f32, 0.0), CORNER));
            s.set_material(&unshaded_material());
            s.set_z_index(z::BACKDROP_NEAR + 2);
            self.root.add_child(&s);
            self.corners.push(Corner {
                sprite: s,
                left,
                mask,
                back: None,
                free: 0.0,
            });
        }
    }

    /// The corners: outwards and up only, for they are cut off at the edges of the view.
    fn lean_corners(&mut self, m: &Moment, origin: Vector2) {
        for c in &mut self.corners {
            // (A slow drift against the camera, and never quite still.)
            let sway = 0.5 + 0.5 * (origin.x * 0.006 + self.time * 0.13).sin();
            let out = 10.0 + 34.0 * if c.left { sway } else { 1.0 - sway };
            // (Enough above the view that a shaking camera doesn't show where it is cut off.)
            let up = 14.0 + 8.0 * (0.5 + 0.5 * (origin.y * 0.01 + self.time * 0.09).sin());
            let place = |back: f32| {
                let away = out + back * CORNER.x;
                let x = if c.left {
                    -away
                } else {
                    VIEW.x - CORNER.x + away
                };
                Vector2::new(x.round(), -(up + back * 40.0).round())
            };
            // (Where it would be if it weren't drawn back.)
            let at = lv(origin + place(0.0));
            let cols = CORNER.x as i32 / SQUARE;
            let hides = self
                .clear
                .iter()
                .map(|c| (c.at, c.half))
                .chain(m.seen.iter().chain(&self.kept).map(|p| (*p, THING)))
                .any(|(p, half)| air::hides(&c.mask, cols, SQUARE as f32, p - at, half));
            c.free = if hides { 0.0 } else { c.free + m.dt };
            let was = c.back.unwrap_or(f32::from(u8::from(hides)));
            let step = if hides {
                m.dt / 0.45
            } else if c.free > 1.2 {
                -m.dt / 2.5
            } else {
                0.0
            };
            let back = (was + step).clamp(0.0, 1.0);
            c.back = Some(back);
            c.sprite.set_visible(back < 0.99);
            // (Off slowly, away fast, in again slowly.)
            c.sprite
                .set_position(origin + place(back * back * (3.0 - 2.0 * back)));
            c.sprite.set_modulate(Color::from_rgb(m.dim, m.dim, m.dim));
        }
    }

    /// The shapes pass faster than the play. Each fades while it is before anything that has to be
    /// seen, and those along the ground during a boss fight, for a boss marks it.
    fn pass_front(&mut self, m: &Moment, origin: Vector2) {
        // (They give way a little as the view climbs, and hide their cut edge.)
        let mid = self.zone.height as f32 * TILE / 2.0;
        let lean = ((m.view.y - mid) * 0.12).clamp(-14.0, 14.0).round();
        for (i, f) in self.front.iter_mut().enumerate() {
            let along = (f.x - origin.x * FRONT_SCALE).round();
            let mut x = along.rem_euclid(f.period);
            if x > f.period - f.size.x {
                x -= f.period;
            }
            let y = if f.top {
                (-lean - 8.0).min(0.0)
            } else {
                let rest = VIEW.y - f.size.y;
                (rest - lean + 8.0).max(rest)
            };
            let on = x < VIEW.x + BLEED && x + f.size.x > -BLEED;
            if !on {
                f.shown = None;
                f.sprite.set_visible(false);
                continue;
            }
            let at = origin + Vector2::new(x, y);
            let room = 10.0;
            let hides = self
                .clear
                .iter()
                .map(|c| (c.at, c.half))
                .chain(m.seen.iter().chain(&self.kept).map(|p| (*p, V2::ZERO)))
                .any(|(p, half)| {
                    p.x + half.x > at.x - room
                        && p.x - half.x < at.x + f.size.x + room
                        && p.y + half.y > at.y - room
                        && p.y - half.y < at.y + f.size.y + room
                });
            let away = hides || (m.fight && !f.top);
            // It comes into the view or it doesn't: there is no fading in before one's eyes. Not every
            // time round, for the strip is short; and not before unlit rock, where only its pale edges
            // would show.
            let was = f.shown.unwrap_or_else(|| {
                let round = ((along - x) / f.period).round() as i32;
                let turn = cell_hash(self.zone.seed, round, i as i32);
                f.sprite.set_flip_h(turn & 1 == 1);
                let middle = lv(at + f.size / 2.0);
                let (cx, cy) = ((middle.x / TILE).floor(), (middle.y / TILE).floor());
                let lost =
                    self.zone.looks_solid(cx as i32, cy as i32) && self.map.light_at(middle) < 0.25;
                f32::from(u8::from(!away && !lost && !(turn >> 4).is_multiple_of(4)))
            });
            let now = if away {
                (was - m.dt / 0.3).max(0.0)
            } else {
                was
            };
            // (Gone, it stays gone until it has left the view.)
            let now = if was < 1.0 {
                (was - m.dt / 0.3).max(0.0)
            } else {
                now
            };
            f.shown = Some(now);
            f.sprite.set_visible(now > 0.01);
            f.sprite.set_position(at);
            f.sprite
                .set_modulate(Color::from_rgba(m.dim, m.dim, m.dim, now));
        }
    }

    /// Takes grass, vines, roots and hanging lamps out of the tile layer and lets them move.
    fn plant(&mut self, wind: f32) {
        let Some(bt) = biome_tiles(self.zone.biome) else {
            return;
        };
        let Some(mut layer) = self.decor() else {
            return;
        };
        let mut plants: Vec<Plant> = Vec::new();
        for ((x, y), name) in self.zone.decorations(&bt.catalog) {
            let Some(d) = bt.catalog.decorations.get(&name) else {
                continue;
            };
            let vine = name.starts_with("vine");
            let hangs = vine || d.attach == "ceiling";
            let lamp = name == "lantern";
            if !(vine || name.starts_with("grass") || name == "roots" || (lamp && hangs)) {
                continue;
            }
            self.taken.push(((x, y), d.atlas));
            layer.erase_cell(Vector2i::new(x, y));
            // The next piece of the vine above it?
            if vine
                && let Some(p) = plants.iter_mut().find(|p| {
                    p.hangs && !p.lamp && p.cell.0 == x && p.cell.1 + p.tiles.len() as i32 == y
                })
            {
                p.tiles.push(d.atlas);
                continue;
            }
            plants.push(Plant {
                cell: (x, y),
                tiles: vec![d.atlas],
                hangs,
                lamp,
                push: 0.0,
                speed: 0.0,
                seed: rnd(self.zone.seed, x * 91 + y) * 6.3,
                up: 0.0,
            });
        }
        let mut n = AirPlants::new_alloc();
        n.set_name("AirPlants");
        n.set_z_index(z::DECOR);
        n.set_material(&soft_material());
        {
            let mut b = n.bind_mut();
            b.plants = plants;
            b.tex = texture(&bt.catalog.texture);
            b.wind = wind;
        }
        self.root.add_child(&n);
        self.plants = Some(n);
    }

    fn bring_weather(&mut self, l: &Look) {
        let mut n = WeatherLife::new_alloc();
        n.set_name("WeatherLife");
        n.set_z_index(z::PROPS);
        n.set_material(&unshaded_material());
        let art = texture("res://assets/atmosphere/weather.png");
        n.bind_mut().set_zone(&self.zone, Tones::of(l), art);
        self.root.add_child(&n);
        self.weather = Some(n);
    }

    fn bring_life(&mut self, l: &Look) {
        let z = &self.zone;
        let mut n = AirLife::new_alloc();
        n.set_name("AirLife");
        n.set_z_index(z::PROPS);
        n.set_material(&unshaded_material());
        {
            let mut b = n.bind_mut();
            b.drips = drips(z, l.drips);
            b.bug = texture("res://assets/atmosphere/insects.png");
            (b.motes, b.insects, b.ash) = (l.motes, l.insects, l.ash);
            // (Up in the Eaves it isn't ash: wisps of fluff that take their time.)
            let dust = z.biome == Biome::Eaves;
            b.flake = texture(if dust {
                "res://assets/atmosphere/dust.png"
            } else {
                "res://assets/atmosphere/ash.png"
            });
            b.pace = if dust { 0.35 } else { 1.0 };
            (b.mote, b.drip, b.rising) = (l.mote_tone, l.drip_tone, l.rising);
            b.width = z.width;
            b.rock = (0..z.width * z.height)
                .map(|i| z.solid(i % z.width, i / z.width))
                .collect();
            b.lamps = self.lamps.iter().map(|p| gv(*p)).collect();
        }
        self.root.add_child(&n);
        self.life = Some(n);
    }

    pub fn tick(&mut self, m: &Moment) {
        if self.off() && !self.posed {
            return;
        }
        let Some(base) = &self.built else { return };
        let dt = if self.moves { m.dt } else { 0.0 };
        self.time += dt;
        let mut sky = m.sky;
        // (Whatever the setting says: with a reduced air there is no pass for more.)
        if self.level != Atmosphere::Full && !self.posed {
            sky.show = sky.show.min(Show::Light);
        }
        let k = if sky.show == Show::Nothing {
            0.0
        } else {
            sky.now.strength
        };
        // (The mist's own way is to the left. Only a draught turns it round.)
        let way = if sky.now.kind == Kind::Draught {
            -self.wind
        } else {
            1.0
        };
        let (hurry, lean, sheet) = weather_table(|t| {
            t.push(sky.now.kind)
                .map_or((0.0, 0.0, 0.0), |p| (p.drift, p.lean, p.sheet))
        });
        // (A weather without its mist leaves the region's at its own pace.)
        let hurry = if sky.show == Show::Full { hurry } else { 0.0 };
        self.drift += dt * (1.0 + hurry * k * way);
        self.shown = sky.show;
        let origin = (m.view - VIEW / 2.0).round();
        for p in &mut self.passes {
            p.set_position(origin);
        }
        // --- The light map ---
        self.clear.clear();
        // (Who is in a secret passage doesn't show through its wall.)
        let zone = &self.zone;
        let open = |p: V2| !zone.hidden((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32);
        self.clear
            .extend(m.clear.iter().filter(|c| open(c.at)).copied());
        let view = m.view;
        self.clear
            .extend(self.things.iter().filter(|c| near(view, gv(c.at))).copied());
        self.map.fill(lv(m.view), m.lights, &self.clear);
        if let (Some(i), Some(t)) = (&mut self.map_image, &mut self.map_tex) {
            self.map_bytes
                .as_mut_slice()
                .copy_from_slice(&self.map.bytes);
            let (w, h) = (LightMap::W as i32, LightMap::H as i32);
            i.set_data(w, h, false, Format::RGBA8, &self.map_bytes);
            t.update(&*i);
        }
        let full = self.level == Atmosphere::Full;
        // ("Dim the background" is for this too; high contrast wants less of it.)
        let mut calm = 1.0 - super::prefs::dim_background();
        if super::prefs::high_contrast() {
            calm = calm.min(0.5);
        }
        // A fight comes up, and goes, over a second or two. (Newly built, the air is where it belongs.)
        let to = f32::from(u8::from(m.fight));
        let was = self.fight.unwrap_or(to);
        let fight = was + (to - was).clamp(-m.dt / 2.5, m.dt / 1.6);
        self.fight = Some(fight);
        for s in self.air.iter_mut().chain(&mut self.world) {
            s.set_shader_parameter("origin", &origin.to_variant());
        }
        let veil = self.veil.as_mut().map(|(_, m)| m);
        for s in self.world.iter_mut().chain(veil) {
            s.set_shader_parameter("corner", &origin.to_variant());
        }
        let veil = self.veil.as_mut().map(|(_, m)| m);
        for s in self.air.iter_mut().chain(&mut self.world).chain(veil) {
            s.set_shader_parameter("drift", &self.drift.to_variant());
            s.set_shader_parameter("dim", &m.dim.to_variant());
            s.set_shader_parameter("light_origin", &gv(self.map.origin).to_variant());
        }
        if let Some(s) = &mut self.air {
            s.set_shader_parameter("time", &self.time.to_variant());
            if sheet * k > 0.0 {
                let (_, near, far) = super::weather::sheet(sky.now.kind, self.time);
                s.set_shader_parameter("sheet_near", &near.to_variant());
                s.set_shader_parameter("sheet_far", &far.to_variant());
            }
        }
        let falls = if sky.show >= Show::Light && (full || self.posed) {
            sheet * k
        } else {
            0.0
        };
        let state = (calm, fight, sky.now.kind, (k * 255.0) as u8, sky.show);
        if self.sent != Some(state) {
            self.sent = Some(state);
            let whole = sky.show == Show::Full;
            let (l, hush) = weather_table(|t| match t.push(sky.now.kind) {
                Some(p) if k > 0.0 => {
                    let tint = if whole { k } else { p.light * k };
                    (
                        p.onto(base, tint, whole),
                        if whole { p.hush * k } else { 0.0 },
                    )
                }
                _ => (base.clone(), 0.0),
            });
            // Where one fights there is less mist; high up there is more of everything.
            let low = calm * (1.0 - 0.5 * fight);
            let far = calm.sqrt();
            let more = far * (1.0 + (l.fight - 1.0) * fight);
            if let Some(s) = &mut self.air {
                for (k, v) in [
                    ("mist", l.mist * low),
                    ("shafts", l.shafts * more),
                    ("banks", l.banks * more),
                    ("streaks", l.streaks * more),
                    ("spot", l.spot * far * fight),
                    ("heat", l.heat * far),
                    ("fight", fight),
                    ("sheet", falls * low),
                    ("part", 0.85 + 0.13 * k),
                    ("sooner", 1.0 + 0.45 * k),
                    ("roofs", 0.8 * k),
                ] {
                    s.set_shader_parameter(k, &v.to_variant());
                }
                s.set_shader_parameter("mist_tone", &v3(l.mist_tone));
                let (c, ..) = super::weather::sheet(sky.now.kind, 0.0);
                let c = Vector4::new(c[0], c[1], c[2], c[3]);
                s.set_shader_parameter("sheet_kind", &c.to_variant());
                let tone = Tones::of(base).far(sky.now.kind).map(|t| t * 0.6);
                s.set_shader_parameter("sheet_tone", &v3(tone));
            }
            let veil = self.veil.as_mut().map(|(_, m)| m);
            for s in self.world.iter_mut().chain(veil) {
                s.set_shader_parameter("shade", &l.shade.to_variant());
                if !self.posed || self.level != Atmosphere::Off {
                    s.set_shader_parameter("hush", &(HUSH + hush).to_variant());
                }
                s.set_shader_parameter("low", &v3(l.low));
                s.set_shader_parameter("high", &v3(l.high));
                if full {
                    s.set_shader_parameter("sat", &l.sat.to_variant());
                    s.set_shader_parameter("part", &(0.8 + 0.17 * k).to_variant());
                    s.set_shader_parameter("sooner", &(1.0 + 0.45 * k).to_variant());
                    s.set_shader_parameter("mist_tone", &v3(l.mist_tone));
                    s.set_shader_parameter("ground", &(l.ground * low).to_variant());
                    s.set_shader_parameter("heat", &(l.heat * far).to_variant());
                }
            }
            self.now = Some(l);
        }
        if let Some((n, _)) = &mut self.veil
            && n.bind().solid != m.walls
        {
            let mut b = n.bind_mut();
            b.solid.clear();
            b.solid.extend_from_slice(m.walls);
            b.base_mut().queue_redraw();
        }
        // Put out, a lamp is out: only a glimmer is left of it, and nothing flies about it.
        let lit = 1.0 - 0.85 * m.dark;
        for s in &mut self.lamp_sprites {
            s.set_modulate(Color::from_rgb(lit, lit, lit));
        }
        if let Some(n) = &mut self.life {
            n.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, lit));
        }
        self.pass_front(m, origin);
        self.lean_corners(m, origin);
        // (Whole pixels, and by the air's clock: with the calm picture they lean and stand still.)
        let lean = if sky.show == Show::Full {
            lean * k * self.wind
        } else {
            0.0
        };
        for p in self.plants.iter_mut().chain(&mut self.swings) {
            p.bind_mut().tick(self.time, dt, lean, m);
        }
        if let Some(n) = &mut self.swings {
            n.set_modulate(Color::from_rgb(lit, lit, lit));
        }
        if let Some(n) = &mut self.weather {
            n.bind_mut().tick(&super::weather::Moment {
                sky,
                plain: calm * (1.0 - 0.5 * fight) * lit * (0.4 + 0.6 * m.dim),
                time: self.time,
                view: m.view,
                map: &self.map,
                waters: m.waters,
            });
        }
        if let Some(n) = &mut self.life {
            let mut b = n.bind_mut();
            (b.time, b.view) = (self.time, m.view);
            b.base_mut().queue_redraw();
        }
    }
}

/// The things of a zone that must be seen: all but scenery, people and what is a secret.
fn things(z: &ZoneDef) -> impl Iterator<Item = &crate::logic::zone::ZoneObject> {
    z.objects.iter().filter(|o| {
        !matches!(
            o.kind,
            ObjKind::Deco(_)
                | ObjKind::Prop(_)
                | ObjKind::Npc(_)
                | ObjKind::Enemy(_)
                | ObjKind::Spawn
                | ObjKind::Hidden
                | ObjKind::Shaft { .. }
        )
    })
}

/// The middle of a thing.
fn middle(o: &crate::logic::zone::ZoneObject) -> V2 {
    o.feet() - V2::new(0.0, 8.0)
}

fn chests(z: &ZoneDef) -> Vec<(String, V2)> {
    z.objects
        .iter()
        .filter(|o| matches!(o.kind, ObjKind::Chest { .. }))
        .map(|o| (o.id.clone(), middle(o)))
        .collect()
}

/// The room the things of a zone want.
fn clearings(z: &ZoneDef) -> Vec<Clear> {
    things(z)
        .map(|o| {
            // (Less for what is only useful: a black hole round every pot would be odd.)
            let vital = matches!(
                o.kind,
                ObjKind::Spikes { .. }
                    | ObjKind::Vent { .. }
                    | ObjKind::Crumble
                    | ObjKind::Dust
                    | ObjKind::Platform { .. }
            );
            let plain = matches!(o.kind, ObjKind::Sign(_) | ObjKind::Pot);
            Clear {
                at: middle(o),
                half: THING,
                room: if vital { 30.0 } else { 38.0 },
                most: match (vital, plain) {
                    (true, _) => 1.0,
                    (_, true) => 0.65,
                    _ => 0.85,
                },
            }
        })
        .collect()
}

/// What front shapes must not cover, for as long as the zone stands.
fn kept(z: &ZoneDef) -> Vec<V2> {
    let at = |x: i32, y: i32| crate::logic::zone::cell_feet(x, y) - V2::new(0.0, 8.0);
    let ledges = (0..z.width * z.height)
        .map(|i| (i % z.width, i / z.width))
        .filter(|(x, y)| z.cell(*x, *y) == Tile::OneWay);
    things(z)
        .map(|o| o.cell)
        .chain(z.exits.iter().flat_map(|e| e.cells.iter().copied()))
        .chain(ledges)
        .chain(air::hollow_edges(z))
        .map(|(x, y)| at(x, y))
        .collect()
}

/// Where water drips in a zone.
fn drips(z: &ZoneDef, amount: f32) -> Vec<Drip> {
    let mut out = Vec::new();
    for y in 1..z.height {
        for x in 1..z.width - 1 {
            if z.cell(x, y) != Tile::Air
                || z.hidden(x, y)
                || !z.looks_solid(x, y - 1)
                || z.exit_at(x, y).is_some()
            {
                continue;
            }
            let h = cell_hash(z.seed ^ 0xD21B, x, y);
            if rnd(h, 0) > amount * 0.12 {
                continue;
            }
            let Some(down) =
                (y..z.height).find(|r| z.cell(x, r + 1) != Tile::Air || z.looks_solid(x, r + 1))
            else {
                continue;
            };
            if down - y < 2 {
                continue;
            }
            out.push(Drip {
                x: x as f32 * TILE + 3.0 + (10.0 * rnd(h, 1)).floor(),
                top: y as f32 * TILE,
                floor: (down + 1) as f32 * TILE + 1.0,
                period: 2.6 + 3.5 * rnd(h, 2),
                phase: 9.0 * rnd(h, 3),
            });
        }
    }
    out
}
