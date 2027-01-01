//! The weather underground, drawn (docs/WEATHER_AND_PHOTOS.md; which one is where and when:
//! `logic/weather.rs` and `game/weather.rs`).
//!
//! What it does to mist, haze and colours goes into the passes of the air (`nodes/atmosphere.rs`), which
//! owns it. What falls and flies near by is here: single pixels and small flat shapes behind the
//! characters, everything worked out from the air's clock and from places in the world, nothing kept from
//! one frame to the next. Only what is in view is worked on.

use std::cell::Cell;

use godot::classes::{INode2D, Node2D, Texture2D};
use godot::prelude::*;

use super::lv;
use crate::logic::atmosphere::{LightMap, Look};
use crate::logic::autotile::cell_hash;
use crate::logic::weather::{self, Fall, Kind, Weather};
use crate::logic::zone::{Cell as Tile, TILE, ZoneDef};

thread_local! {
    /// The weather of a photo instead of the zone's.
    static PICTURE: Cell<Option<Weather>> = const { Cell::new(None) };
}

/// Photo mode's own weather: there at once, whatever the zone's is and however much of it the settings
/// allow. `None`: the zone's again.
pub fn set_picture(w: Option<Weather>) {
    PICTURE.set(w);
}

pub fn picture() -> Option<Weather> {
    PICTURE.get()
}

/// How much of a weather is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Show {
    #[default]
    Nothing,
    /// Its colours only: nothing falls while the picture is calm.
    Tint,
    /// Single pixels too.
    Light,
    Full,
}

/// The weather the air is told of every frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sky {
    pub now: Weather,
    pub show: Show,
    /// It is a photo's: there although the settings have no air at all.
    pub picture: bool,
}

/// Nothing further than this from the middle of the view is drawn.
const NEAR: Vector2 = Vector2::new(332.0, 196.0);
/// A cell of `weather.png`, and its frames.
const CELL: f32 = 12.0;
const FRAMES: i32 = 4;
/// Its rows.
const SPORES: [i32; 3] = [0, 1, 2];
const FLAKES: [i32; 2] = [3, 4];
const SLIVERS: [i32; 2] = [5, 6];
const LEAF: i32 = 7;
/// Somewhere in the plain one: single pixels come out of the same texture, or each change between the two
/// would be a draw call.
const PLAIN: Vector2 = Vector2::new(5.0, 8.0 * CELL + 5.0);
/// What still glows at the edge of a flake of ash.
const EMBER: [f32; 3] = [1.0, 0.5, 0.2];

/// 0 to 1 out of a seed and a number.
fn rnd(seed: u32, k: i32) -> f32 {
    ((cell_hash(seed, k, k.wrapping_mul(31) ^ 0x55) >> 8) & 0xffff) as f32 / 65_536.0
}

/// The tones of what falls and flies, out of the region's own.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tones {
    drop: [f32; 3],
    spore: [f32; 3],
    ash: [f32; 3],
    glass: [f32; 3],
    dust: [f32; 3],
}

fn mixed(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// The same colour with its strongest channel at `top`.
fn lifted(c: [f32; 3], top: f32) -> [f32; 3] {
    let most = c[0].max(c[1]).max(c[2]).max(0.01);
    c.map(|c| c * top / most)
}

impl Tones {
    pub fn of(l: &Look) -> Self {
        Self {
            drop: lifted(mixed(l.drip_tone, l.mist_tone, 0.35), 0.95),
            spore: lifted(l.mote_tone, 1.0),
            // (Grey-brown: pale and even it would be snow.)
            ash: mixed([0.64, 0.54, 0.46], lifted(l.mist_tone, 0.6), 0.2),
            glass: mixed([0.86, 0.95, 1.0], lifted(l.lamp_tone, 1.0), 0.35),
            dust: mixed(lifted(l.mist_tone, 0.85), [0.85, 0.8, 0.72], 0.4),
        }
    }

    /// That of a kind of weather, for its far layer.
    pub fn far(&self, k: Kind) -> [f32; 3] {
        match k {
            Kind::Rain => self.drop,
            Kind::Spores => self.spore,
            Kind::Ash => self.ash,
            Kind::Glass => self.glass,
            Kind::Draught => self.dust,
            Kind::Clear | Kind::Mist => [0.0; 3],
        }
    }
}

/// Which channel of `weather_far.png` a kind has, and how its near and its far layer have moved by `t`.
pub fn sheet(k: Kind, t: f32) -> ([f32; 4], Vector2, Vector2) {
    let sway = (t * 0.5).sin();
    let (channel, near, far) = match k {
        Kind::Rain => (0, (0.0, 270.0 * t), (0.0, 190.0 * t)),
        Kind::Ash => (
            1,
            (14.0 * sway - 4.0 * t, 11.0 * t),
            (9.0 * sway - 3.0 * t, 7.0 * t),
        ),
        Kind::Spores => (
            1,
            (12.0 * sway + 4.0 * t, 6.0 * t),
            (6.0 * sway + 3.0 * t, 4.0 * t),
        ),
        Kind::Glass => (2, (4.0 * sway, 26.0 * t), (2.0 * sway, 17.0 * t)),
        Kind::Clear | Kind::Mist | Kind::Draught => {
            return ([0.0; 4], Vector2::ZERO, Vector2::ZERO);
        }
    };
    let mut c = [0.0; 4];
    c[channel] = 1.0;
    let whole =
        |(x, y): (f32, f32)| Vector2::new(x.rem_euclid(256.0).floor(), y.rem_euclid(256.0).floor());
    (c, whole(near), whole(far))
}

/// What falls and flies near by.
#[derive(GodotClass)]
#[class(base = Node2D, init)]
pub struct WeatherLife {
    base: Base<Node2D>,
    falls: Vec<Vec<Fall>>,
    floors: Vec<(f32, f32, f32)>,
    /// The cells one sees into, row by row (nothing flies in rock, or in secret places).
    open: Vec<bool>,
    width: i32,
    wind: f32,
    pub tones: Tones,
    art: Option<Gd<Texture2D>>,
    // This frame's.
    kind: Kind,
    /// How much there is, and how plain it is, 0 to 1.
    amount: f32,
    alpha: f32,
    whole: bool,
    time: f32,
    view: Vector2,
    map: Option<LightMap>,
    waters: Vec<[f32; 4]>,
    drawn: bool,
}

/// What a frame's weather is, for the node.
pub struct Moment<'a> {
    pub sky: Sky,
    /// Thinner in a fight, with a dimmed background, in the dark; 0 to 1.
    pub plain: f32,
    pub time: f32,
    pub view: Vector2,
    pub map: &'a LightMap,
    /// Water: from x, to x, its surface, its bed.
    pub waters: &'a [[f32; 4]],
}

#[godot_api]
impl INode2D for WeatherLife {
    fn draw(&mut self) {
        if self.amount <= 0.0 || self.alpha <= 0.0 {
            return;
        }
        // (Taken out for the time of the drawing, for the base is borrowed.)
        let p = Parts {
            falls: std::mem::take(&mut self.falls),
            floors: std::mem::take(&mut self.floors),
            open: std::mem::take(&mut self.open),
            map: self.map.take().unwrap_or_default(),
            waters: std::mem::take(&mut self.waters),
            width: self.width,
            wind: self.wind,
            tones: self.tones,
            t: self.time,
            view: self.view,
            amount: self.amount,
            alpha: self.alpha,
            whole: self.whole,
        };
        let (art, kind) = (self.art.clone(), self.kind);
        let mut b = self.base_mut();
        let mut pen = Pen { on: &mut b, art };
        match kind {
            Kind::Clear | Kind::Mist => {}
            Kind::Rain => p.rain(&mut pen),
            Kind::Spores => p.spores(&mut pen),
            Kind::Ash => p.ash(&mut pen),
            Kind::Glass => p.glass(&mut pen),
            Kind::Draught => p.draught(&mut pen),
        }
        drop(b);
        (self.falls, self.floors, self.open) = (p.falls, p.floors, p.open);
        (self.map, self.waters) = (Some(p.map), p.waters);
    }
}

impl WeatherLife {
    pub fn set_zone(&mut self, z: &ZoneDef, tones: Tones, art: Option<Gd<Texture2D>>) {
        self.falls = weather::falls(z);
        self.floors = weather::floors(z);
        self.open = (0..z.width * z.height)
            .map(|i| (i % z.width, i / z.width))
            .map(|(x, y)| z.cell(x, y) != Tile::Solid && !z.hidden(x, y))
            .collect();
        (self.width, self.wind) = (z.width, weather::wind(&z.id));
        (self.tones, self.art) = (tones, art);
    }

    pub fn tick(&mut self, m: &Moment) {
        let there =
            m.sky.show >= Show::Light && !matches!(m.sky.now.kind, Kind::Clear | Kind::Mist);
        let k = if there { m.sky.now.strength } else { 0.0 };
        self.kind = m.sky.now.kind;
        self.amount = k * super::prefs::particles().max(if m.sky.picture { 1.0 } else { 0.0 });
        self.alpha = (k * 2.5).min(1.0) * m.plain;
        self.whole = m.sky.show == Show::Full;
        (self.time, self.view) = (m.time, m.view);
        let draws = self.amount > 0.0;
        if draws {
            self.map.get_or_insert_default().copy(m.map);
            self.waters.clear();
            self.waters.extend_from_slice(m.waters);
        }
        // (Once more after the last of it, to wipe it off.)
        if draws || self.drawn {
            self.base_mut().queue_redraw();
        }
        self.drawn = draws;
    }
}

/// What it is drawn with.
struct Pen<'a> {
    on: &'a mut Node2D,
    art: Option<Gd<Texture2D>>,
}

impl Pen<'_> {
    fn dot(&mut self, x: f32, y: f32, w: f32, h: f32, c: [f32; 3], a: f32) {
        let r = Rect2::new(Vector2::new(x.round(), y.round()), Vector2::new(w, h));
        let c = Color::from_rgba(c[0], c[1], c[2], a);
        match &self.art {
            Some(tex) => self
                .on
                .draw_texture_rect_region_ex(tex, r, Rect2::new(PLAIN, Vector2::ONE))
                .modulate(c)
                .done(),
            None => self.on.draw_rect(r, c),
        }
    }

    /// A shape of `weather.png` with its middle at `at`.
    fn shape(&mut self, row: i32, frame: i32, at: Vector2, c: [f32; 3], a: f32) {
        let Some(tex) = &self.art else { return };
        let size = Vector2::new(CELL, CELL);
        let from = Vector2::new(frame.rem_euclid(FRAMES) as f32, row as f32) * CELL;
        self.on
            .draw_texture_rect_region_ex(
                tex,
                Rect2::new((at - size / 2.0).round(), size),
                Rect2::new(from, size),
            )
            .modulate(Color::from_rgba(c[0], c[1], c[2], a))
            .done();
    }
}

struct Parts {
    falls: Vec<Vec<Fall>>,
    floors: Vec<(f32, f32, f32)>,
    open: Vec<bool>,
    map: LightMap,
    waters: Vec<[f32; 4]>,
    width: i32,
    wind: f32,
    tones: Tones,
    t: f32,
    view: Vector2,
    amount: f32,
    alpha: f32,
    whole: bool,
}

impl Parts {
    /// Neither rock nor water.
    fn is_open(&self, p: Vector2) -> bool {
        let under = |w: &[f32; 4]| p.x >= w[0] && p.x < w[1] && p.y >= w[2] && p.y < w[3];
        if self.waters.iter().any(under) {
            return false;
        }
        let (c, r) = ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32);
        c >= 0
            && r >= 0
            && c < self.width
            && self.open.get((r * self.width + c) as usize) == Some(&true)
    }

    /// How plain something may be there (less round what must be seen), how lit the place is, and the
    /// colour of that light.
    fn at(&self, p: Vector2) -> (f32, f32, [f32; 3]) {
        let [r, g, b, clear] = self.map.read(lv(p)).map(|b| f32::from(b) / 255.0);
        (
            self.alpha * (1.0 - (1.25 * clear).min(1.0)),
            r.max(g).max(b),
            [r, g, b],
        )
    }

    /// Drops in columns from the roofs, and what they do where they land.
    fn rain(&self, pen: &mut Pen) {
        let (view, t, tone) = (self.view, self.t, self.tones.drop);
        let (c0, c1) = (
            ((view.x - NEAR.x) / TILE).floor() as i32,
            ((view.x + NEAR.x) / TILE).ceil() as i32,
        );
        let (up, down) = (view.y - NEAR.y, view.y + NEAR.y);
        for c in c0.max(0)..c1.min(self.falls.len() as i32) {
            for f in &self.falls[c as usize] {
                if f.floor < up || f.top > down {
                    continue;
                }
                for lane in 0..4u32 {
                    let seed = cell_hash(31 + lane, c, f.top as i32);
                    let h = |k: i32| rnd(seed, k);
                    if h(0) > f.heavy * self.amount {
                        continue;
                    }
                    let x = c as f32 * TILE + (h(1) * TILE).floor();
                    // (Water that stands higher than the floor.)
                    let land = self
                        .waters
                        .iter()
                        .filter(|w| x >= w[0] && x < w[1] && w[2] > f.top && w[2] < f.floor)
                        .map(|w| w[2])
                        .fold(f.floor, f32::min);
                    let wet = land < f.floor;
                    let high = land - f.top;
                    let (v, gap) = (300.0 + 90.0 * h(2), 80.0 + 110.0 * h(3));
                    let long = 6.0 + (5.0 * h(4)).floor();
                    let run = t * v + h(5) * gap;
                    let mut y = run.rem_euclid(gap);
                    if up - f.top > y {
                        y += ((up - f.top - y) / gap).ceil() * gap;
                    }
                    while y < high + long && f.top + y - long < down {
                        let (a, b) = ((y - long).max(0.0), y.min(high));
                        let (k, lit, _) = self.at(Vector2::new(x, f.top + b));
                        let k = k * (0.36 + 0.4 * lit);
                        if b - a >= 1.0 && k > 0.03 {
                            pen.dot(x, f.top + a, 1.0, (b - a).round(), tone, k * 0.7);
                            pen.dot(x, f.top + b - 2.0, 1.0, 2.0, tone, k);
                        }
                        y += gap;
                    }
                    // What the last one did: three pixels jump up, or a ring runs out over water.
                    let since = (run - high).rem_euclid(gap) / v;
                    if since < 0.26 && land < down && land > up {
                        let s = since / 0.26;
                        let (k, lit, _) = self.at(Vector2::new(x, land - 2.0));
                        let k = k * (1.0 - s) * (0.55 + 0.45 * lit);
                        if wet {
                            let r = 1.0 + (s * 7.0).floor();
                            pen.dot(x - r, land, 2.0, 1.0, tone, k);
                            pen.dot(x + r - 1.0, land, 2.0, 1.0, tone, k);
                            if s > 0.3 {
                                pen.dot(x - r + 2.0, land - 1.0, 2.0 * r - 3.0, 1.0, tone, k * 0.5);
                            }
                        } else {
                            let up = (s * (1.0 - s) * 18.0).round();
                            let out = 1.0 + (s * 4.0).floor();
                            pen.dot(x - out, land - 1.0 - up, 1.0, 1.0, tone, k);
                            pen.dot(x + out, land - 1.0 - (up * 0.7).round(), 1.0, 1.0, tone, k);
                            if s < 0.4 {
                                pen.dot(x - 1.0, land - 1.0, 3.0, 1.0, tone, k * 0.8);
                            }
                        }
                    }
                }
            }
        }
    }

    /// `f(place, seed, k)` for everything on its slow way through a cell of the world and into the next,
    /// `n` to a cell of `size` px. `k`: it fades in and out at the ends of its way.
    fn drifting(
        &self,
        size: f32,
        n: u32,
        (life, fall, sway): (f32, f32, f32),
        mut f: impl FnMut(Vector2, u32, f32),
    ) {
        let (view, t) = (self.view, self.t);
        let c0 = ((view.x - NEAR.x) / size).floor() as i32 - 1;
        let r0 = ((view.y - NEAR.y) / size).floor() as i32 - 1;
        let (cols, rows) = (
            (2.0 * NEAR.x / size) as i32 + 4,
            (2.0 * NEAR.y / size) as i32 + 4,
        );
        for (r, c) in (r0..r0 + rows).flat_map(|r| (c0..c0 + cols).map(move |c| (r, c))) {
            for i in 0..n {
                let seed = cell_hash(977 + i, c, r);
                let h = |k: i32| rnd(seed, k);
                if h(0) > self.amount {
                    continue;
                }
                let life = life * (0.75 + 0.5 * h(1));
                let p = (t / life + h(2)).fract();
                let at = Vector2::new(
                    (c as f32 + h(3)) * size + (t * (0.5 + 0.5 * h(4)) + h(5) * 6.3).sin() * sway,
                    (r as f32 + h(6)) * size + (p - 0.5) * fall,
                );
                if (at.x - view.x).abs() < NEAR.x
                    && (at.y - view.y).abs() < NEAR.y
                    && self.is_open(at)
                {
                    f(at, seed, (p * 6.0).min((1.0 - p) * 6.0).min(1.0));
                }
            }
        }
    }

    /// Soft clumps that turn and glow a little, and single ones round them.
    fn spores(&self, pen: &mut Pen) {
        let tone = self.tones.spore;
        self.drifting(46.0, 3, (13.0, 60.0, 16.0), |at, seed, k| {
            let h = |k: i32| rnd(seed, k);
            let (plain, lit, _) = self.at(at);
            let glow = 0.75 + 0.25 * (self.t * 0.8 + h(9) * 6.3).sin();
            let a = plain * k * glow * (0.62 + 0.38 * lit);
            if self.whole && h(7) < 0.4 {
                let row = SPORES[(h(8) * 3.0) as usize % 3];
                // (A glow without a blur: two flat steps.)
                let r = if row == 2 { 4.0 } else { 6.0 };
                pen.dot(
                    at.x - r,
                    at.y - r + 3.0,
                    2.0 * r,
                    2.0 * r - 6.0,
                    tone,
                    a * 0.1,
                );
                pen.dot(
                    at.x - r + 3.0,
                    at.y - r,
                    2.0 * r - 6.0,
                    2.0 * r,
                    tone,
                    a * 0.1,
                );
                let turn = self.t * (0.5 + 0.7 * h(10)) + h(11) * 4.0;
                pen.shape(row, turn as i32, at, tone, a * 0.85);
            } else {
                pen.dot(at.x - 1.0, at.y, 3.0, 1.0, tone, 0.28 * a);
                pen.dot(at.x, at.y - 1.0, 1.0, 3.0, tone, 0.28 * a);
                pen.dot(at.x, at.y, 1.0, 1.0, tone, a);
            }
        });
    }

    /// Flakes of several sizes that tumble down, and what has settled on the floors.
    fn ash(&self, pen: &mut Pen) {
        let tone = self.tones.ash;
        self.drifting(40.0, 4, (12.0, 120.0, 19.0), |at, seed, k| {
            let h = |k: i32| rnd(seed, k);
            let (plain, lit, _) = self.at(at);
            // (It comes in drifts, with thin air between them.)
            let drift = 0.5 + 0.5 * (at.x * 0.011 + at.y * 0.007 + self.t * 0.12).sin();
            let thin = ((0.55 + 0.7 * drift - h(12)) * 4.0).clamp(0.0, 1.0);
            let a = plain * k * thin * (0.62 + 0.38 * lit);
            let size = h(7);
            if self.whole && size < 0.5 {
                let row = FLAKES[usize::from(size > 0.18)];
                let turn = self.t * (0.8 + 1.3 * h(8)) + h(9) * 4.0;
                pen.shape(row, turn as i32, at, tone, a);
                // Some still glow along an edge, on and off as the air fans them.
                if h(13) < 0.3 {
                    let g = 0.55 + 0.45 * (self.t * 1.3 + h(14) * 6.3).sin();
                    let x = if h(15) < 0.5 { -2.0 } else { 1.0 };
                    pen.dot(at.x + x, at.y, 2.0, 1.0, EMBER, a * g);
                    pen.dot(at.x + x, at.y + 1.0, 1.0, 1.0, EMBER, a * g * 0.6);
                }
            } else {
                let w = if size > 0.8 { 1.0 } else { 2.0 };
                let c = if size > 0.95 { EMBER } else { tone };
                pen.dot(at.x, at.y, w, 1.0, c, a * 0.9);
            }
        });
        if self.whole {
            self.settled(pen, tone);
        }
    }

    /// A broken line of it along the floors.
    fn settled(&self, pen: &mut Pen, tone: [f32; 3]) {
        const STEP: f32 = 6.0;
        for (x0, x1, y) in &self.floors {
            if (y - self.view.y).abs() > NEAR.y {
                continue;
            }
            let from = (x0.max(self.view.x - NEAR.x) / STEP).ceil() as i32;
            let to = ((x1.min(self.view.x + NEAR.x) - 5.0) / STEP).floor() as i32;
            for i in from..=to {
                let seed = cell_hash(53, i, *y as i32);
                if rnd(seed, 0) > 0.8 * self.amount {
                    continue;
                }
                let x = i as f32 * STEP;
                let (k, lit, _) = self.at(Vector2::new(x, y - 2.0));
                let w = 2.0 + (rnd(seed, 1) * 4.0).floor();
                pen.dot(x, y - 1.0, w, 1.0, tone, k * (0.32 + 0.3 * lit));
            }
        }
    }

    /// Slivers that turn as they fall and take the colour of the lamps.
    fn glass(&self, pen: &mut Pen) {
        self.drifting(44.0, 3, (9.0, 150.0, 5.0), |at, seed, k| {
            let h = |k: i32| rnd(seed, k);
            let (plain, lit, light) = self.at(at);
            let tone = mixed(self.tones.glass, lifted(light, 1.0), (lit * 1.4).min(0.75));
            // (It catches the light and lets it go, slowly: no glitter.)
            let turn = self.t * (0.7 + 0.5 * h(9)) + h(10) * 4.0;
            let shine = 0.5 + 0.5 * (turn * std::f32::consts::FRAC_PI_2).cos();
            let a = plain * k * (0.4 + 0.25 * lit + 0.35 * shine);
            if self.whole && h(7) < 0.45 {
                pen.shape(SLIVERS[usize::from(h(8) > 0.4)], turn as i32, at, tone, a);
            } else {
                pen.dot(at.x, at.y, 1.0, 2.0, tone, a);
            }
        });
    }

    /// Torn streaks, a leaf now and then, dust that skims the floors.
    fn draught(&self, pen: &mut Pen) {
        const ROW: f32 = 11.0;
        let (view, t, wind, tone) = (self.view, self.t, self.wind, self.tones.dust);
        // `f(x)` for each of an endless row of things `gap` apart that is in view.
        let along = |run: f32, gap: f32, f: &mut dyn FnMut(f32)| {
            let left = view.x - NEAR.x;
            let mut x = left + (wind * run - left).rem_euclid(gap);
            while x < view.x + NEAR.x {
                f(x);
                x += gap;
            }
        };
        let r0 = ((view.y - NEAR.y) / ROW).floor() as i32;
        for r in r0..r0 + (2.0 * NEAR.y / ROW) as i32 + 2 {
            let seed = cell_hash(613, r, 0);
            let h = |k: i32| rnd(seed, k);
            if h(0) > self.amount * 0.95 {
                continue;
            }
            let y0 = (r as f32 + h(1)) * ROW;
            let v = 210.0 + 150.0 * h(2);
            along(t * v + h(3) * 900.0, 190.0 + 210.0 * h(4), &mut |x| {
                let y = y0 + 4.0 * (x * 0.014 + h(5) * 6.3).sin();
                let long = 14.0 + (24.0 * h(6)).floor();
                let tail = Vector2::new(x - wind * long, y);
                if !self.is_open(Vector2::new(x, y)) || !self.is_open(tail) {
                    return;
                }
                let (k, lit, _) = self.at(Vector2::new(x, y));
                let gust = 0.7 + 0.3 * (t * 0.7 + x * 0.006).sin();
                let a = k * gust * (0.46 + 0.3 * lit);
                // (Its left end: `draw_rect` wants a width that is not negative.)
                let l = |n: f32| if wind > 0.0 { x - n } else { x };
                pen.dot(l(long), y, long, 1.0, tone, a * 0.45);
                pen.dot(l(long * 0.45), y, (long * 0.45).round(), 1.0, tone, a * 0.8);
                if self.whole && h(7) < 0.4 {
                    pen.dot(
                        l(long * 0.7),
                        y + 2.0,
                        (long * 0.5).round(),
                        1.0,
                        tone,
                        a * 0.35,
                    );
                }
            });
            if self.whole && r.rem_euclid(3) == 0 {
                along(
                    t * v * 0.55 + h(8) * 900.0,
                    420.0 + 300.0 * h(9),
                    &mut |x| {
                        let at = Vector2::new(x, y0 + 9.0 * (x * 0.03 + h(10) * 6.3).sin());
                        if self.is_open(at) {
                            let (k, lit, _) = self.at(at);
                            let turn = (t * 7.0 + h(11) * 4.0) as i32;
                            pen.shape(LEAF, turn, at, tone, k * (0.5 + 0.4 * lit));
                        }
                    },
                );
            }
        }
        for (x0, x1, y) in &self.floors {
            if (y - view.y).abs() > NEAR.y || *x0 > view.x + NEAR.x || *x1 < view.x - NEAR.x {
                continue;
            }
            let long = x1 - x0;
            for i in 0..(long / 11.0 * self.amount) as i32 {
                let seed = cell_hash(619, i, (*x0 + y * 7.0) as i32);
                let h = |k: i32| rnd(seed, k);
                let p = (t * (80.0 + 90.0 * h(1)) / long + h(2)).fract();
                let x = if wind > 0.0 {
                    x0 + p * long
                } else {
                    x1 - p * long
                };
                if (x - view.x).abs() > NEAR.x {
                    continue;
                }
                let up = 1.0 + 6.0 * h(3) * (x * 0.05 + h(4) * 6.3).sin().abs();
                let (k, lit, _) = self.at(Vector2::new(x, y - up));
                let ends = (p.min(1.0 - p) * long / 20.0).min(1.0);
                let w = 1.0 + (3.0 * h(5)).floor();
                pen.dot(x, y - up, w, 1.0, tone, k * ends * (0.34 + 0.25 * lit));
            }
        }
    }
}
