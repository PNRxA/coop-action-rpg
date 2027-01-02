//! The picture on a chart: a piece of a real zone in brown ink on old paper, drawn from the level's own
//! rock, planks, plants and things (docs/CHARTS.md#the-picture). Pure: pixels in, pixels out.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::places::{Spot, VIEW_H, VIEW_W};
use crate::logic::autotile::{TileCatalog, cell_hash};
use crate::logic::prof::data::prof;
use crate::logic::sheet::SheetManifest;
use crate::logic::zone::{Biome, Cell, ObjKind, Side, Station, ZoneDef};

/// Pixels of the picture a tile takes.
pub const S: i32 = 10;
pub const WIDTH: i32 = VIEW_W * S;
pub const HEIGHT: i32 = VIEW_H * S;

/// An image: RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub w: i32,
    pub h: i32,
    pub rgba: Vec<u8>,
}

impl Pixels {
    fn at(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return [0; 4];
        }
        let i = ((y * self.w + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }
}

/// The game's own art, to be traced. What is missing is left out of the picture.
pub struct Art<'a> {
    pub props: &'a SheetManifest,
    /// The zone's tiles (its plants).
    pub tiles: Option<&'a TileCatalog>,
    pub image: &'a dyn Fn(&str) -> Option<Rc<Pixels>>,
}

/// What is done to a picture to make it a worse guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// The cross, on this spot (the right one or not).
    pub cross: Option<Spot>,
    /// Columns of tiles that are left of it; what lies outside is torn off.
    pub left: (i32, i32),
    pub seed: u32,
}

impl Look {
    pub fn whole(seed: u32) -> Self {
        Self {
            cross: None,
            left: (0, VIEW_W),
            seed,
        }
    }
}

type Rgb = [f32; 3];
const PAPER: Rgb = [222.0, 201.0, 158.0];
const PAPER_DARK: Rgb = [171.0, 138.0, 92.0];
const INK: Rgb = [58.0, 38.0, 27.0];
const RED: Rgb = [150.0, 32.0, 24.0];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A number in 0..1 for a point, the same every time.
fn speck(seed: u32, x: i32, y: i32) -> f32 {
    (cell_hash(seed, x, y) % 1024) as f32 / 1023.0
}

/// Smooth noise in 0..1 with bumps `step` pixels apart.
fn noise(seed: u32, x: f32, y: f32, step: f32) -> f32 {
    let (x, y) = (x / step, y / step);
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let at = |dx: i32, dy: i32| speck(seed, ix as i32 + dx, iy as i32 + dy);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (low - top) * fy
}

/// The sheet of paper being drawn on.
struct Sheet {
    rgb: Vec<Rgb>,
    seed: u32,
}

impl Sheet {
    fn ink(&mut self, x: i32, y: i32, how: f32) {
        self.dab(x, y, INK, how);
    }

    fn dab(&mut self, x: i32, y: i32, c: Rgb, how: f32) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            // (The pen runs dry here and there.)
            let dry = 0.78 + 0.22 * noise(self.seed ^ 77, x as f32, y as f32, 5.0);
            let p = &mut self.rgb[(y * WIDTH + x) as usize];
            *p = mix(*p, c, how * dry);
        }
    }

    fn blank(&mut self, x: i32, y: i32, how: f32) {
        self.dab(x, y, PAPER, how);
    }

    /// A stroke of the pen with a slight tremble.
    fn stroke(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb, how: f32, thick: bool) {
        let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs())).ceil().max(1.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let off = noise(self.seed ^ 5, x, y, 7.0) * 1.6 - 0.8;
            let (x, y) = ((x + off).round() as i32, (y + off).round() as i32);
            self.dab(x, y, c, how);
            if thick {
                self.dab(x + 1, y, c, how * 0.8);
                self.dab(x, y + 1, c, how * 0.8);
            }
        }
    }
}

/// How rock is hatched: every region's in its own way, so that a picture says where it was drawn.
fn hatch(b: Biome, x: i32, y: i32) -> bool {
    match b.id() {
        // Courses of stone.
        "ruins" => y % 6 == 0 && (x + y / 6 * 5) % 12 < 9 || (x + y / 6 * 7) % 14 == 0 && y % 6 < 4,
        // Facets.
        "crystal" => (x + y) % 9 == 0 || (x - y).rem_euclid(13) == 0,
        // Plates and rivets.
        "foundry" => y % 10 == 0 && x % 2 == 0 || x % 15 == 0 || x % 15 == 3 && y % 5 == 2,
        // Long slants, as the wind combs it.
        "gale" => (x * 2 + y * 5) % 22 < 2,
        // Ripples.
        "tide" => {
            let w = ((x as f32 * 0.55).sin() * 1.6).round() as i32;
            (y + w).rem_euclid(6) == 0
        }
        // Dots, like the sky under it.
        "dusk" => (x + y / 4 % 2 * 3) % 6 == 0 && y % 4 == 0,
        // Long boards, butt to butt.
        "eaves" => y % 8 == 0 || (x + y / 8 * 17) % 38 == 0 || y % 8 == 4 && (x + y * 3) % 38 < 7,
        // A region that came later: shingles, until somebody gives it a hatch of its own.
        _ => y % 7 == 0 || (x + y / 7 % 2 * 5) % 10 == 0 && y % 7 < 4,
    }
}

/// The sheet and animation a thing is drawn from. `None`: nothing of it can be seen.
pub(super) fn sheet_of(k: &ObjKind) -> Option<(&str, &str)> {
    Some(match k {
        ObjKind::Shrine => ("checkpoint_shrine", "inactive"),
        ObjKind::Chest { .. } => ("chest", "closed"),
        ObjKind::Gate(_) => ("gate", "closed"),
        ObjKind::Lever => ("lever", "off"),
        ObjKind::Sign(_) => ("signpost", "idle"),
        ObjKind::Waypoint => ("waypoint", "dormant"),
        ObjKind::Vent { .. } => ("steam_vent", "idle"),
        ObjKind::Gust { .. } => ("gust_vane", "idle"),
        ObjKind::Updraft { .. } => ("updraft_grate", "idle"),
        ObjKind::Spikes { .. } => ("spikes", "static"),
        ObjKind::Wakelamp { .. } => ("wakelamp", "cold"),
        ObjKind::Sounding => ("sounding_well", "idle"),
        ObjKind::Merchant => ("merchant", "idle"),
        ObjKind::Station(Station::Forge) => ("forge", "idle"),
        ObjKind::Station(Station::Board) => ("notice_board", "idle"),
        ObjKind::Station(Station::Market) => ("market_stall", "idle"),
        ObjKind::Craft(id) => match id.as_str() {
            "campfire" => ("campfire", ""),
            "kitchen" => ("kitchen_hearth", ""),
            _ => ("copper_still", ""),
        },
        ObjKind::Prop(name) => (name, "idle"),
        ObjKind::Node { kind, .. } => {
            let (sheet, row) = &prof().node(kind)?.sprite;
            (sheet.as_str(), row.as_str())
        }
        // (Pots, crates and plants don't stay, foes and people walk about.)
        _ => return None,
    })
}

/// Something to trace: a cell of a sheet and its foot on the picture.
struct Stamp {
    image: Rc<Pixels>,
    /// Upper left corner in the image, and size.
    from: (i32, i32),
    size: (i32, i32),
    /// Where that corner comes to lie, in pixels of the zone.
    to: (f32, f32),
    flip: bool,
}

impl Stamp {
    /// Traces it: bare paper inside, a line around it and where it is dark.
    fn draw(&self, sheet: &mut Sheet, frame: Spot) {
        let scale = S as f32 / 16.0;
        let to = |v: f32, f: i32| (v - f as f32 * 16.0) * scale;
        let (ox, oy) = (to(self.to.0, frame.0), to(self.to.1, frame.1));
        let (w, h) = (
            (self.size.0 as f32 * scale).ceil() as i32,
            (self.size.1 as f32 * scale).ceil() as i32,
        );
        // Mean light and cover of the pixels a point of the picture stands for.
        let look = |x: i32, y: i32| -> (f32, f32) {
            let (mut light, mut cover, mut n) = (0.0, 0.0, 0.0);
            for sy in 0..2 {
                for sx in 0..2 {
                    let u = ((x as f32 + 0.25 + sx as f32 * 0.5) / scale).floor() as i32;
                    let v = ((y as f32 + 0.25 + sy as f32 * 0.5) / scale).floor() as i32;
                    n += 1.0;
                    if u < 0 || v < 0 || u >= self.size.0 || v >= self.size.1 {
                        continue;
                    }
                    let v = if self.flip { self.size.1 - 1 - v } else { v };
                    let p = self.image.at(self.from.0 + u, self.from.1 + v);
                    if p[3] > 100 {
                        cover += 1.0;
                        light +=
                            0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]);
                    }
                }
            }
            (if cover > 0.0 { light / cover } else { 0.0 }, cover / n)
        };
        let mut all: Vec<(i32, i32, f32, bool)> = Vec::new();
        for y in -1..=h {
            for x in -1..=w {
                let (light, cover) = look(x, y);
                if cover < 0.5 {
                    continue;
                }
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| look(x + dx, y + dy).1 < 0.5);
                all.push((x, y, light, edge));
            }
        }
        let inner: Vec<f32> = all.iter().filter(|p| !p.3).map(|p| p.2).collect();
        let mean = inner.iter().sum::<f32>() / inner.len().max(1) as f32;
        for (x, y, light, edge) in all {
            let (px, py) = (
                (ox + x as f32).round() as i32,
                (oy + y as f32).round() as i32,
            );
            sheet.blank(px, py, 0.9);
            if edge {
                sheet.ink(px, py, 0.92);
            } else if light < mean * 0.72 {
                sheet.ink(px, py, 0.62);
            } else if light < mean * 0.95 && (px + py) % 2 == 0 {
                sheet.ink(px, py, 0.3);
            }
        }
    }
}

/// The things and plants of `z` near the view, as what can be traced.
fn stamps(z: &ZoneDef, art: &Art) -> Vec<Stamp> {
    let mut out = Vec::new();
    if let Some(cat) = art.tiles
        && let Some(image) = (art.image)(&cat.texture)
    {
        for ((x, y), name) in z.decorations(cat) {
            let Some(d) = cat.decorations.get(&name) else {
                continue;
            };
            out.push(Stamp {
                image: image.clone(),
                from: (d.atlas[0] * 16, d.atlas[1] * 16),
                size: (16, 16),
                to: (x as f32 * 16.0, y as f32 * 16.0),
                flip: false,
            });
        }
    }
    for o in &z.objects {
        let Some((name, anim)) = sheet_of(&o.kind) else {
            continue;
        };
        let own = format!("{name}_{}", z.biome.id());
        let Some(def) = art.props.get(&own).or_else(|| art.props.get(name)) else {
            continue;
        };
        let Some(image) = (art.image)(&def.sheet) else {
            continue;
        };
        let i = def.frame_index(anim, 0.0) as i32;
        let cols = def.columns.max(1) as i32;
        let (w, h) = (def.cell[0] as i32, def.cell[1] as i32);
        let hangs = matches!(o.kind, ObjKind::Spikes { ceiling: true });
        // What hangs is set by its top; its anchor lies there.
        let (fx, fy) = (o.cell.0 as f32 * 16.0 + 8.0, (o.cell.1 + 1) as f32 * 16.0);
        let top = if hangs {
            o.cell.1 as f32 * 16.0
        } else if def.anchor[1] < 8.0 {
            o.cell.1 as f32 * 16.0 - def.anchor[1]
        } else {
            fy - def.anchor[1] - 1.0
        };
        out.push(Stamp {
            image,
            from: (i % cols * w, i / cols * h),
            size: (w, h),
            to: (fx - def.anchor[0], top),
            flip: hangs,
        });
    }
    out
}

/// Draws the view of `z` from `frame` (its upper left tile).
pub fn draw(z: &ZoneDef, frame: Spot, look: &Look, art: &Art) -> Pixels {
    let seed = look.seed;
    let mut sheet = Sheet {
        rgb: vec![PAPER; (WIDTH * HEIGHT) as usize],
        seed,
    };
    // Old paper: blotches, and folds that have been opened often.
    let folds = [
        WIDTH / 3 + (seed % 9) as i32 - 4,
        WIDTH * 2 / 3 + (seed / 9 % 9) as i32 - 4,
    ];
    let across = HEIGHT / 2 + (seed / 81 % 7) as i32 - 3;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (fx, fy) = (x as f32, y as f32);
            let blotch = noise(seed, fx, fy, 38.0) * 0.45 + noise(seed ^ 3, fx, fy, 11.0) * 0.18;
            let mut d = (blotch - 0.22).max(0.0) * 0.75 + speck(seed ^ 9, x, y) * 0.05;
            if folds.contains(&x) || y == across {
                d += 0.16;
            }
            sheet.rgb[(y * WIDTH + x) as usize] = mix(PAPER, PAPER_DARK, d);
        }
    }

    // Rock, with a hand that isn't steady.
    let rock = |x: i32, y: i32| -> bool {
        let (fx, fy) = (x as f32, y as f32);
        let dx = noise(seed ^ 21, fx, fy, 9.0) * 2.6 - 1.3;
        let dy = noise(seed ^ 22, fx, fy, 9.0) * 2.0 - 1.0;
        let t = |v: f32, f: i32| f + (v / S as f32).floor() as i32;
        z.looks_solid(t(fx + dx, frame.0), t(fy + dy, frame.1))
    };
    let (w, h) = (WIDTH + 2, HEIGHT + 2);
    let solid: Vec<bool> = (0..w * h).map(|i| rock(i % w - 1, i / w - 1)).collect();
    // How deep inside the rock: two sweeps.
    let mut deep: Vec<i32> = solid.iter().map(|s| if *s { 999 } else { 0 }).collect();
    for i in 0..(w * h) as usize {
        let (x, y) = (i as i32 % w, i as i32 / w);
        let a = if x > 0 { deep[i - 1] } else { 999 };
        let b = if y > 0 { deep[i - w as usize] } else { 999 };
        deep[i] = deep[i].min(a.min(b) + 1);
    }
    for i in (0..(w * h) as usize).rev() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        let a = if x < w - 1 { deep[i + 1] } else { 999 };
        let b = if y < h - 1 { deep[i + w as usize] } else { 999 };
        deep[i] = deep[i].min(a.min(b) + 1);
    }
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let i = ((y + 1) * w + x + 1) as usize;
            if !solid[i] {
                continue;
            }
            let d = deep[i];
            // (Lines keep their place in the zone.)
            let (gx, gy) = (x + frame.0 * S + 4000, y + frame.1 * S + 4000);
            let wash = if d < 14 { 0.24 } else { 0.13 };
            sheet.ink(x, y, wash);
            if hatch(z.biome, gx, gy) {
                let fade = (1.0 - d as f32 / 26.0).clamp(0.10, 0.55);
                sheet.ink(x, y, fade);
            }
            // Floors are drawn stronger than walls.
            let floor = !solid[i - w as usize] || (y > 0 && !solid[i - 2 * w as usize]);
            if d == 1 || floor {
                sheet.ink(x, y, 0.95);
            }
        }
    }

    for s in &stamps(z, art) {
        s.draw(&mut sheet, frame);
    }

    // Planks, over the plants.
    for j in 0..VIEW_H {
        for i in 0..VIEW_W {
            if z.view_cell(frame.0 + i, frame.1 + j) != Cell::OneWay {
                continue;
            }
            let (x, y) = ((i * S) as f32, (j * S) as f32);
            let e = S as f32;
            for d in 0..3 {
                for k in 0..S {
                    sheet.blank(i * S + k, j * S + d + 1, 0.8);
                }
            }
            sheet.stroke((x, y), (x + e, y), INK, 0.95, false);
            sheet.stroke((x, y + 3.0), (x + e, y + 3.0), INK, 0.8, false);
            let before = z.view_cell(frame.0 + i - 1, frame.1 + j) == Cell::OneWay;
            if !before || (frame.0 + i) % 2 == 0 {
                sheet.stroke((x, y), (x, y + 3.0), INK, 0.8, false);
            }
        }
    }

    moving(z, frame, &mut sheet);

    if let Some(c) = look.cross {
        // On the floor, over everything.
        let (cx, cy) = (
            ((c.0 - frame.0) * S + S / 2) as f32,
            ((c.1 - frame.1) * S + S / 2) as f32,
        );
        for (a, b) in [((-5.0, -5.0), (5.0, 4.0)), ((5.0, -5.0), (-5.0, 4.0))] {
            let p = |d: (f32, f32)| (cx + d.0, cy + d.1);
            sheet.stroke(p(a), p(b), PAPER, 0.6, true);
        }
        for (a, b) in [((-5.0, -5.0), (5.0, 4.0)), ((5.0, -5.0), (-5.0, 4.0))] {
            let p = |d: (f32, f32)| (cx + d.0, cy + d.1);
            sheet.stroke(p(a), p(b), RED, 1.0, true);
        }
    }
    cut(&sheet, look)
}

/// Water, draughts and ways out: what has no sheet, or moves.
fn moving(z: &ZoneDef, frame: Spot, sheet: &mut Sheet) {
    let at = |x: f32, y: f32| {
        (
            (x - frame.0 as f32) * S as f32,
            (y - frame.1 as f32) * S as f32,
        )
    };
    for o in &z.objects {
        let (x, y) = (o.cell.0 as f32, (o.cell.1 + 1) as f32);
        match &o.kind {
            ObjKind::Tide {
                w,
                high,
                flood: false,
                ..
            } => {
                let ((x0, y0), (x1, _)) = (at(x, y - high), at(x + w, y));
                let mut px = x0;
                while px < x1 {
                    for k in 0..3 {
                        let (py, px) = (y0 + k as f32 * 4.0, px + k as f32 * 3.0);
                        if px + 4.0 < x1 {
                            sheet.stroke((px, py), (px + 2.0, py - 1.5), INK, 0.7, false);
                            sheet.stroke((px + 2.0, py - 1.5), (px + 4.0, py), INK, 0.7, false);
                        }
                    }
                    px += 9.0;
                }
            }
            ObjKind::Platform { dx, dy, .. } => {
                let (a, b) = (at(x + 0.5, y), at(x + 0.5 + dx, y + dy));
                let n = ((b.0 - a.0).abs() + (b.1 - a.1).abs()) / 6.0;
                for i in 0..n as i32 {
                    let t = i as f32 / n;
                    let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    sheet.ink(p.0 as i32, p.1 as i32, 0.7);
                }
                let (l, r) = ((a.0 - 14.0, a.1), (a.0 + 14.0, a.1));
                sheet.stroke(l, r, INK, 0.9, true);
            }
            ObjKind::Crumble => {
                let (a, b) = (at(x, y - 1.0), at(x + 1.0, y - 1.0));
                sheet.stroke(a, (b.0 - 2.0, b.1), INK, 0.9, false);
                sheet.stroke(
                    (a.0 + 2.0, a.1 + 2.0),
                    (a.0 + 4.0, a.1 + 5.0),
                    INK,
                    0.7,
                    false,
                );
            }
            // (A ledge that is only there in the light: a row of dots.)
            ObjKind::Dust => {
                let (x0, y0) = at(x, y - 1.0);
                for k in [1, 4, 7] {
                    sheet.ink(x0 as i32 + k, y0 as i32 + k % 2, 0.8);
                }
            }
            ObjKind::Conveyor { speed } => {
                let (a, b) = (at(x, y - 0.5), at(x + 1.0, y - 0.5));
                sheet.stroke(a, b, INK, 0.9, true);
                let m = (a.0 + b.0) / 2.0;
                let d = 2.0 * speed.signum();
                sheet.stroke((m - d, a.1 + 2.0), (m + d, a.1 + 3.5), INK, 0.8, false);
            }
            _ => {}
        }
    }
    // An arrow where a way leads out.
    for e in &z.exits {
        let n = e.cells.len().max(1) as f32;
        let sum = e
            .cells
            .iter()
            .fold((0.0, 0.0), |s, c| (s.0 + c.0 as f32, s.1 + c.1 as f32));
        let (x, y) = at(sum.0 / n + 0.5, sum.1 / n + 0.5);
        let (dx, dy) = match e.side {
            Side::Left => (-1.0, 0.0),
            Side::Right => (1.0, 0.0),
            Side::Top => (0.0, -1.0),
            Side::Bottom => (0.0, 1.0),
        };
        let p = |along: f32, off: f32| (x + dx * along + dy * off, y + dy * along + dx * off);
        sheet.stroke(p(-9.0, 0.0), p(1.0, 0.0), INK, 0.8, false);
        sheet.stroke(p(1.0, 0.0), p(-3.0, 3.0), INK, 0.8, false);
        sheet.stroke(p(1.0, 0.0), p(-3.0, -3.0), INK, 0.8, false);
    }
}

/// Cuts the sheet out: ragged at its edges, torn where a part is gone.
fn cut(sheet: &Sheet, look: &Look) -> Pixels {
    let seed = look.seed ^ 0x77;
    let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    let (l, r) = (look.left.0 * S, look.left.1 * S);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (fx, fy) = (x as f32, y as f32);
            let rag = |along: f32, side: i32, torn: bool| {
                let fine = noise(seed + side as u32, along, side as f32 * 50.0, 4.0);
                let broad = noise(seed + 9 + side as u32, along, side as f32 * 50.0, 21.0);
                if torn {
                    fine * 3.0 + broad * 13.0
                } else {
                    fine * 1.6 + broad * 2.0
                }
            };
            // How far in from each edge.
            let inside = [
                fx - l as f32 - rag(fy, 0, l > 0),
                r as f32 - 1.0 - fx - rag(fy, 1, r < WIDTH),
                fy - rag(fx, 2, false),
                (HEIGHT - 1) as f32 - fy - rag(fx, 3, false),
            ];
            let near = inside.iter().copied().fold(f32::MAX, f32::min);
            if near < 0.0 {
                rgba.extend([0, 0, 0, 0]);
                continue;
            }
            let c = sheet.rgb[(y * WIDTH + x) as usize];
            // Browned towards the edge; a fresh tear is pale.
            let torn = (l > 0 && inside[0] < 2.5) || (r < WIDTH && inside[1] < 2.5);
            let c = if torn {
                mix(c, [240.0, 228.0, 198.0], 0.7)
            } else {
                mix(
                    c,
                    [96.0, 62.0, 34.0],
                    (1.0 - near / 9.0).clamp(0.0, 1.0) * 0.55,
                )
            };
            rgba.extend(c.map(|v| v.round().clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Pixels {
        w: WIDTH,
        h: HEIGHT,
        rgba,
    }
}

/// Keeps images that were read.
#[derive(Default)]
pub struct Images(BTreeMap<String, Option<Rc<Pixels>>>);

impl Images {
    pub fn get(&mut self, path: &str, read: impl Fn(&str) -> Option<Pixels>) -> Option<Rc<Pixels>> {
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| read(path).map(Rc::new))
            .clone()
    }
}
