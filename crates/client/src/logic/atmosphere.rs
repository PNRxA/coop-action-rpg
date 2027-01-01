//! The air between the lamps (docs/ATMOSPHERE.md): what each region and zone looks like (from
//! `data/atmosphere.json`), and the light map its shaders read. Rules only; `nodes/atmosphere.rs`
//! draws. All of it is looks: nothing here is sent, saved or felt in play.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::math::V2;
use super::zone::{Cell, ObjKind, TILE, ZoneDef};

pub const ATMOSPHERE_EMBEDDED: &str = include_str!("../../../../godot/data/atmosphere.json");

type Tone = [f32; 3];

/// A region's air. Strengths are 0 to 1.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// How far what no lamp reaches sinks towards `cold`.
    pub shade: f32,
    pub cold: Tone,
    /// The region's own colours, dark tones and light ones.
    pub grade: f32,
    pub low: Tone,
    pub high: Tone,
    pub sat: f32,
    /// Over the far scenery / drifting before the back walls / lying on floors.
    pub haze: f32,
    pub haze_tone: Tone,
    pub mist: f32,
    pub ground: f32,
    pub mist_tone: Tone,
    /// Slanted light with dust in it (0: the backdrop keeps its own).
    pub shafts: f32,
    pub shaft_tone: Tone,
    pub motes: f32,
    pub mote_tone: Tone,
    pub rising: bool,
    pub drips: f32,
    pub drip_tone: Tone,
    pub insects: f32,
    /// Dark shapes before the camera, along the edges of the view.
    pub front: bool,
    /// How much the wind moves plants and hanging lamps.
    pub sway: f32,
    pub lamp_tone: Tone,
    /// How dark it gets away from any light: inside the rock, under ceilings, in corners, and towards
    /// the edges of the view.
    pub depth: f32,
    pub edges: f32,
    /// What stands in lamplight glows with it, and how far beyond its lamp (1: as the lamp itself).
    pub glow: f32,
    pub reach: f32,
    /// Mist banks and wind-torn streaks high up and far away.
    pub banks: f32,
    pub streaks: f32,
    /// Heat from below: a glow in this tone, and the far scenery shimmers.
    #[serde(default)]
    pub heat: f32,
    #[serde(default)]
    pub heat_tone: Tone,
    /// Ash that drifts down.
    #[serde(default)]
    pub ash: f32,
    /// The colours lamps and lit growth take, one or the other (none: their own).
    #[serde(default)]
    pub facets: Vec<Tone>,
    /// While a boss fight runs: this much more of what is high up, and light that falls on the arena.
    #[serde(default = "one")]
    pub fight: f32,
    #[serde(default)]
    pub spot: f32,
    #[serde(default)]
    pub spot_tone: Tone,
}

impl Look {
    /// Only its tones: for a photo's weather where the settings have no air.
    pub fn bare(&self) -> Self {
        Self {
            shade: 0.0,
            grade: 0.6,
            low: [1.0; 3],
            high: [1.0; 3],
            sat: 1.0,
            haze: 0.0,
            mist: 0.0,
            ground: 0.0,
            shafts: 0.0,
            motes: 0.0,
            drips: 0.0,
            insects: 0.0,
            depth: 0.0,
            edges: 0.0,
            glow: 0.0,
            banks: 0.0,
            streaks: 0.0,
            heat: 0.0,
            ash: 0.0,
            spot: 0.0,
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mount {
    Hang,
    Stand,
}

/// A lamp: its cell, and what it is fixed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Lamp(pub i32, pub i32, pub Mount);

impl Lamp {
    /// Where the lamp touches what holds it (world px).
    pub fn anchor(&self) -> V2 {
        let x = (self.0 as f32 + 0.5) * TILE;
        match self.2 {
            Mount::Hang => V2::new(x, self.1 as f32 * TILE),
            Mount::Stand => V2::new(x, (self.1 + 1) as f32 * TILE),
        }
    }
}

const fn one() -> f32 {
    1.0
}

/// What one zone does differently: factors on its region's strengths, and its lamps.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneLook {
    #[serde(default = "one")]
    pub shade: f32,
    #[serde(default = "one")]
    pub haze: f32,
    #[serde(default = "one")]
    pub mist: f32,
    #[serde(default = "one")]
    pub ground: f32,
    #[serde(default = "one")]
    pub shafts: f32,
    #[serde(default = "one")]
    pub motes: f32,
    #[serde(default)]
    pub front: Option<bool>,
    /// Its region, if it has a `look` of its own.
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    /// What it has of its own instead of its region's (any field of [`Look`]).
    #[serde(default)]
    pub look: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Atmosphere {
    pub regions: BTreeMap<String, Look>,
    pub zones: BTreeMap<String, ZoneLook>,
    /// The looks of zones that have something of their own.
    #[serde(skip)]
    own: BTreeMap<String, Look>,
}

impl Atmosphere {
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Raw {
            regions: BTreeMap<String, serde_json::Value>,
        }
        let e = |e: serde_json::Error| e.to_string();
        let mut a: Self = serde_json::from_str(text).map_err(e)?;
        let raw: Raw = serde_json::from_str(text).map_err(e)?;
        for (id, z) in a.zones.iter().filter(|(_, z)| !z.look.is_empty()) {
            let mut v = (z.region.as_ref())
                .and_then(|r| raw.regions.get(r))
                .cloned()
                .ok_or_else(|| format!("{id}: a look of its own needs its `region`"))?;
            if let Some(o) = v.as_object_mut() {
                o.extend(z.look.clone());
            }
            let look = serde_json::from_value(v).map_err(|e| format!("{id}: {e}"))?;
            a.own.insert(id.clone(), look);
        }
        Ok(a)
    }

    /// The air of a zone: its region's, as the zone changes it. Rooms made up on the way (dives) have
    /// their region's; a lodging has moods of its own and none of this.
    pub fn of(&self, zone: &ZoneDef) -> Option<Look> {
        if super::lodging::is_lodge(&zone.id) {
            return None;
        }
        let own = self.own.get(file(&zone.id));
        let mut l = own.or_else(|| self.regions.get(zone.biome.id()))?.clone();
        if let Some(z) = self.zones.get(file(&zone.id)) {
            l.shade *= z.shade;
            l.haze *= z.haze;
            l.mist *= z.mist;
            l.ground *= z.ground;
            l.shafts *= z.shafts;
            l.motes *= z.motes;
            l.banks *= z.mist;
            l.depth *= z.shade;
            l.front = z.front.unwrap_or(l.front);
        }
        Some(l)
    }

    pub fn lamps(&self, zone: &str) -> &[Lamp] {
        self.zones.get(file(zone)).map_or(&[], |z| &z.lamps)
    }
}

/// The level file of a zone: a trial under way has an id of its own.
fn file(zone: &str) -> &str {
    super::trials::RunId::parse(zone).map_or(zone, |r| r.kind.base_zone())
}

/// The game's own file (it is checked by the tests).
pub fn atmosphere() -> &'static Atmosphere {
    static A: OnceLock<Atmosphere> = OnceLock::new();
    A.get_or_init(|| {
        Atmosphere::parse(ATMOSPHERE_EMBEDDED).unwrap_or_else(|e| {
            eprintln!("[atmosphere] data/atmosphere.json: {e}");
            Atmosphere {
                regions: BTreeMap::new(),
                zones: BTreeMap::new(),
                own: BTreeMap::new(),
            }
        })
    })
}

/// What is wrong with a lamp in its zone, if anything.
pub fn lamp_fault(zone: &ZoneDef, l: &Lamp) -> Option<&'static str> {
    let Lamp(x, y, mount) = *l;
    if x < 0 || y < 0 || x >= zone.width || y >= zone.height {
        return Some("outside the zone");
    }
    if zone.cell(x, y) != Cell::Air || zone.hidden(x, y) {
        return Some("in the rock");
    }
    let holds = |y: i32| zone.cell(x, y) != Cell::Air && !zone.hidden(x, y);
    match mount {
        Mount::Hang if !holds(y - 1) => return Some("hangs from nothing"),
        Mount::Stand if !holds(y + 1) => return Some("stands on nothing"),
        _ => {}
    }
    if zone.exit_at(x, y).is_some() {
        return Some("in a way out");
    }
    // (Lamps are scenery: nothing one meets, uses or fears may stand in the same place.)
    let near = |o: &super::zone::ZoneObject| {
        let (dx, dy) = ((o.cell.0 - x).abs(), o.cell.1 - y);
        match &o.kind {
            ObjKind::Deco(_) => dx == 0 && dy == 0,
            ObjKind::Enemy(_) | ObjKind::Hidden | ObjKind::Shaft { .. } => false,
            _ => dx <= 1 && (0..=1).contains(&dy) && (mount == Mount::Stand || dy == 0),
        }
    };
    if zone.objects.iter().any(near) {
        return Some("on top of something");
    }
    None
}

/// How far each cell lies from the open, 0 to 1: deep in the rock, close under a ceiling, in a corner.
fn depths(zone: &ZoneDef) -> Vec<f32> {
    let rock = |x: i32, y: i32| zone.looks_solid(x, y);
    let one = |x: i32, y: i32| {
        if rock(x, y) {
            let open = |d: i32| {
                (-d..=d).any(|a| {
                    !rock(x + a, y - d)
                        || !rock(x + a, y + d)
                        || !rock(x - d, y + a)
                        || !rock(x + d, y + a)
                })
            };
            return match (1..=4).find(|d| open(*d)) {
                Some(1) => 0.12,
                Some(2) => 0.5,
                Some(3) => 0.78,
                Some(4) => 0.92,
                _ => 1.0,
            };
        }
        let above: f32 = match (1..=4).find(|d| rock(x, y - d)) {
            Some(1) => 0.4,
            Some(2) => 0.3,
            Some(3) => 0.2,
            Some(4) => 0.1,
            _ => 0.0,
        };
        let beside: f32 = match (1..=3).find(|d| rock(x - d, y) || rock(x + d, y)) {
            Some(1) => 0.26,
            Some(2) => 0.16,
            Some(3) => 0.07,
            _ => 0.0,
        };
        (above + beside).min(0.85)
    };
    (0..zone.width * zone.height)
        .map(|i| one(i % zone.width, i / zone.width))
        .collect()
}

/// The cells along the edges of the zone's hollows (`logic/weight.rs`).
pub fn hollow_edges(zone: &ZoneDef) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for o in &zone.objects {
        let ObjKind::Hollow { w, h, .. } = o.kind else {
            continue;
        };
        let (w, h) = (w as i32, h as i32);
        let (x0, y0) = (o.cell.0, o.cell.1 - h + 1);
        let edge = |x: i32, y: i32| x == 0 || y == 0 || x == w - 1 || y == h - 1;
        out.extend(
            (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .filter(|(x, y)| edge(*x, *y))
                .map(|(x, y)| (x0 + x, y0 + y)),
        );
    }
    out
}

/// Per cell of the zone, three bytes: how thick mist lies there; how far the cell must stay out of mist
/// and shade (what hurts, what one uses, the edge one walks on); and how far it lies from the open.
pub fn ground_map(zone: &ZoneDef) -> Vec<u8> {
    let (w, h) = (zone.width, zone.height);
    let mut lie = vec![0.0f32; (w * h) as usize];
    let mut keep = vec![0.0f32; (w * h) as usize];
    let rock = |x: i32, y: i32| zone.looks_solid(x, y);
    // Mist thins towards the open end of a floor (`y`: its rock), not towards a wall; on a short ledge it
    // finds no hold at all.
    let taper = |x: i32, y: i32| {
        const SHORT: i32 = 6;
        const THIN: i32 = 4;
        let drop = |side: i32| {
            (1..=SHORT.max(THIN))
                .find(|d| !rock(x + side * d, y))
                .filter(|d| (1..=*d).all(|d| !rock(x + side * d, y - 1)))
        };
        let (l, r) = (drop(-1), drop(1));
        if let (Some(l), Some(r)) = (l, r)
            && l + r - 1 < SHORT
        {
            return 0.0;
        }
        let end = l.unwrap_or(THIN).min(r.unwrap_or(THIN));
        (end as f32 / THIN as f32).min(1.0)
    };
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if rock(x, y) {
                // (The lip of the floor itself, so that the mist hangs over its edge.)
                if y > 0 && !rock(x, y - 1) {
                    lie[i] = 0.2 * taper(x, y);
                    keep[i] = 0.5;
                }
                continue;
            }
            if zone.cell(x, y) == Cell::OneWay {
                keep[i] = 0.5;
            }
            let down = (1..=3).find(|d| rock(x, y + d));
            let k: f32 = match down {
                Some(1) => 0.8,
                Some(2) => 0.42,
                Some(3) => 0.12,
                _ => 0.0,
            };
            // Walls close by on both sides: a pit holds more.
            let pit = (1..=9).any(|d| rock(x - d, y)) && (1..=9).any(|d| rock(x + d, y));
            let k = if pit { (k * 1.3 + 0.1).min(1.0) } else { k };
            lie[i] = k * down.map_or(1.0, |d| taper(x, y + d));
        }
    }
    // No mist where water stands or rises to.
    for t in super::tide::tides(zone) {
        let a = t.area();
        for y in 0..h {
            for x in 0..w {
                let (cx, cy) = ((x as f32 + 0.5) * TILE, (y as f32 + 0.5) * TILE);
                let floor = a.pos.y + a.size.y + TILE;
                if (a.pos.x..a.pos.x + a.size.x).contains(&cx) && (a.pos.y..floor).contains(&cy) {
                    lie[(y * w + x) as usize] = 0.0;
                }
            }
        }
    }
    let mut put = |x: i32, y: i32, k: f32| {
        if x >= 0 && y >= 0 && x < w && y < h {
            let c = &mut keep[(y * w + x) as usize];
            *c = c.max(k);
        }
    };
    for o in &zone.objects {
        let (x, y) = o.cell;
        match &o.kind {
            ObjKind::Deco(_)
            | ObjKind::Enemy(_)
            | ObjKind::Spawn
            | ObjKind::Hidden
            | ObjKind::Shaft { .. }
            | ObjKind::Prop(_)
            | ObjKind::Npc(_) => {}
            // The way a platform goes. (It hangs from the foot of its cell, 48 px wide.)
            ObjKind::Platform { dx, dy, .. } => {
                let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
                for i in 0..=steps as i32 {
                    let k = i as f32 / steps;
                    let (cx, cy) = (x + (dx * k).round() as i32, y + (dy * k).round() as i32);
                    for ox in -2..=2 {
                        put(cx + ox, cy, 1.0);
                        put(cx + ox, cy + 1, 1.0);
                    }
                }
            }
            // A gate is as tall as its opening.
            ObjKind::Gate(_) => {
                for up in 0..6 {
                    if up > 0 && zone.solid(x, y - up) {
                        break;
                    }
                    for ox in -1..=1 {
                        put(x + ox, y - up, 1.0);
                    }
                }
            }
            _ => {
                // (The neighbours too: the map is read smoothly.)
                for i in 0..9 {
                    put(x - 1 + i % 3, y - 1 + i / 3, 1.0);
                }
                put(x, y - 2, 0.7);
            }
        }
    }
    for e in &zone.exits {
        for (x, y) in &e.cells {
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                put(x + dx, y + dy, 1.0);
            }
        }
    }
    // (Where one's weight changes is drawn as a line.)
    for (x, y) in hollow_edges(zone) {
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            put(x + dx, y + dy, 1.0);
        }
    }
    let byte = |k: f32| (k.clamp(0.0, 1.0) * 255.0).round() as u8;
    lie.iter()
        .zip(&keep)
        .zip(depths(zone))
        .flat_map(|((a, b), c)| [byte(*a), byte(*b), byte(c)])
        .collect()
}

/// The light over the view on a coarse grid: how much lamplight of what colour reaches a point, and
/// how clear the air must be there. Fixed to the world, so that it doesn't swim with the camera.
pub struct LightMap {
    /// World px of the first cell's corner.
    pub origin: V2,
    sum: Vec<[f32; 4]>,
    /// RGBA, row by row: light (its strongest channel is how lit the point is), clearness.
    pub bytes: Vec<u8>,
}

/// One light: where, how far, how strong, what colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    pub at: V2,
    pub reach: f32,
    pub strength: f32,
    pub tone: Tone,
}

/// Something to be seen: where, half its size, how much room it wants (px), and how clear the air gets
/// there at most.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clear {
    pub at: V2,
    pub half: V2,
    pub room: f32,
    pub most: f32,
}

impl Clear {
    pub fn new(at: V2, half: V2, room: f32) -> Self {
        Self {
            at,
            half,
            room,
            most: 1.0,
        }
    }

    /// Something that hangs or flies in the open air. Round a small one the air clears only in part: in
    /// bright air a full clearing would be a dark hole, seen before the thing itself.
    pub fn aloft(at: V2, half: V2, room: f32) -> Self {
        let size = half.x.max(half.y);
        Self {
            most: ((size - 2.0) / 18.0).clamp(0.6, 1.0),
            // (Wide, so that it has no edge.)
            ..Self::new(at, half, room + 10.0)
        }
    }
}

/// Whether a shape hides any of a box: `mask` tells of its squares of `side` px, `cols` to a row, whether
/// something is drawn there; `at` is the middle of the box, seen from the shape's upper left corner.
pub fn hides(mask: &[bool], cols: i32, side: f32, at: V2, half: V2) -> bool {
    let rows = mask.len() as i32 / cols.max(1);
    let span = |a: f32, h: f32, n: i32| {
        let from = ((a - h) / side).floor().max(0.0) as i32;
        let to = ((a + h) / side).floor().min(n as f32 - 1.0) as i32;
        from..=to
    };
    span(at.y, half.y, rows)
        .any(|y| span(at.x, half.x, cols).any(|x| mask[(y * cols + x) as usize]))
}

impl LightMap {
    pub const CELL: f32 = 8.0;
    pub const W: usize = 90;
    pub const H: usize = 55;

    pub fn new() -> Self {
        let n = Self::W * Self::H;
        Self {
            origin: V2::ZERO,
            sum: vec![[0.0; 4]; n],
            bytes: vec![0; n * 4],
        }
    }

    pub fn size() -> V2 {
        V2::new(Self::W as f32 * Self::CELL, Self::H as f32 * Self::CELL)
    }

    /// Works it out for a view centred on `view`. `clear`: what is to be seen.
    pub fn fill(&mut self, view: V2, lights: &[Glow], clear: &[Clear]) {
        let c = Self::CELL;
        let half = Self::size() * 0.5;
        self.origin = V2::new(
            ((view.x - half.x) / c).round() * c,
            ((view.y - half.y) / c).round() * c,
        );
        self.sum.fill([0.0; 4]);
        for l in lights {
            self.each(l.at, l.reach, |s, near| {
                let k = near * near * l.strength;
                for (s, t) in s.iter_mut().zip(l.tone) {
                    *s += t * k;
                }
            });
        }
        for c in clear {
            // (Out of a full middle into nothing without an edge: else bright air has a hole in it.)
            self.each(c.at, c.room * 1.45, |s, near| {
                s[3] = s[3].max((near * near * 1.3).min(1.0) * c.most);
            });
        }
        for (s, b) in self.sum.iter().zip(self.bytes.as_chunks_mut::<4>().0) {
            let top = s[0].max(s[1]).max(s[2]);
            let lit = 1.0 - (-1.9 * top).exp();
            let k = if top > 0.0 { lit / top } else { 0.0 };
            for (b, s) in b.iter_mut().zip([s[0] * k, s[1] * k, s[2] * k, s[3]]) {
                *b = (s * 255.0 + 0.5) as u8;
            }
        }
    }

    /// Every cell within `r` of `at`, with 1 at its middle and 0 at its edge.
    fn each(&mut self, at: V2, r: f32, mut f: impl FnMut(&mut [f32; 4], f32)) {
        let c = Self::CELL;
        let (px, py) = (at.x - self.origin.x, at.y - self.origin.y);
        let span = |p: f32, n: usize| {
            let a = ((p - r) / c).floor().clamp(0.0, n as f32) as usize;
            let b = ((p + r) / c).ceil().clamp(0.0, n as f32) as usize;
            a..b
        };
        for y in span(py, Self::H) {
            for x in span(px, Self::W) {
                let dx = (x as f32 + 0.5) * c - px;
                let dy = (y as f32 + 0.5) * c - py;
                let near = 1.0 - (dx * dx + dy * dy) / (r * r);
                if near > 0.0 {
                    f(&mut self.sum[y * Self::W + x], near);
                }
            }
        }
    }

    /// How lit a place is, 0 to 1 (0 outside the map).
    pub fn light_at(&self, p: V2) -> f32 {
        let [r, g, b, _] = self.read(p);
        f32::from(r.max(g).max(b)) / 255.0
    }

    /// The bytes of the cell a place lies in (0 outside the map).
    pub fn read(&self, p: V2) -> [u8; 4] {
        let d = p - self.origin;
        let (x, y) = ((d.x / Self::CELL).floor(), (d.y / Self::CELL).floor());
        if x < 0.0 || y < 0.0 || x >= Self::W as f32 || y >= Self::H as f32 {
            return [0; 4];
        }
        self.bytes.as_chunks::<4>().0[y as usize * Self::W + x as usize]
    }

    /// Takes over what another one shows.
    pub fn copy(&mut self, other: &Self) {
        self.origin = other.origin;
        self.bytes.copy_from_slice(&other.bytes);
    }

    #[cfg(test)]
    fn at(&self, p: V2) -> [u8; 4] {
        let x = ((p.x - self.origin.x) / Self::CELL) as usize;
        let y = ((p.y - self.origin.y) / Self::CELL) as usize;
        let i = (y * Self::W + x) * 4;
        self.bytes[i..i + 4].try_into().unwrap()
    }
}

impl Default for LightMap {
    fn default() -> Self {
        Self::new()
    }
}

/// How plants swing: what pushes one (px at its free end), from the feet and speed of whoever is
/// near. `x`: its middle, `top` and `bottom`: its span.
pub fn brushed(x: f32, top: f32, bottom: f32, hangs: bool, bodies: &[(V2, V2)]) -> f32 {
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
            let reach = if hangs { 7.0 } else { 5.0 };
            want = side * reach * (1.0 - d.abs() / 18.0);
        }
    }
    want
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::zone::Biome;
    use std::path::{Path, PathBuf};

    fn zones() -> Vec<ZoneDef> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|e| e == "zone") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        walk(&root, &mut files);
        files.sort();
        files
            .iter()
            .map(|p| ZoneDef::parse(&std::fs::read_to_string(p).unwrap()).unwrap())
            .collect()
    }

    #[test]
    fn every_zone_has_its_air() {
        let a = Atmosphere::parse(ATMOSPHERE_EMBEDDED).unwrap();
        for b in Biome::ALL {
            assert!(a.regions.contains_key(b.id()), "{}", b.id());
        }
        let zones = zones();
        for z in &zones {
            assert_eq!(
                a.of(z).is_none(),
                crate::logic::lodging::is_lodge(&z.id),
                "{}",
                z.id
            );
        }
        for id in a.zones.keys() {
            assert!(zones.iter().any(|z| z.id == *id), "no zone {id}");
        }
    }

    #[test]
    fn a_trial_under_way_keeps_its_gloom() {
        let a = Atmosphere::parse(ATMOSPHERE_EMBEDDED).unwrap();
        let zones = zones();
        let base = zones.iter().find(|z| z.id == "gloam_crossing").unwrap();
        let id = crate::logic::trials::RunId::parse("trial-l-1-5-0").unwrap();
        let l = a.of(&crate::logic::trials::build_run(base, &id)).unwrap();
        assert_eq!([l.mist, l.ground, l.shafts, l.haze], [0.0; 4]);
    }

    #[test]
    fn strengths_are_gentle() {
        let a = Atmosphere::parse(ATMOSPHERE_EMBEDDED).unwrap();
        for z in &zones() {
            let Some(l) = a.of(z) else { continue };
            let all = [
                ("shade", l.shade, 0.6),
                ("grade", l.grade, 0.8),
                ("haze", l.haze, 0.4),
                ("mist", l.mist, 0.4),
                ("ground", l.ground, 0.5),
                ("shafts", l.shafts, 0.5),
                ("motes", l.motes, 0.8),
                ("depth", l.depth, 0.8),
                ("edges", l.edges, 0.6),
                ("glow", l.glow, 1.2),
                ("banks", l.banks, 0.7),
                ("streaks", l.streaks, 0.7),
                ("heat", l.heat, 1.0),
                ("spot", l.spot, 1.0),
            ];
            for (what, k, most) in all {
                assert!((0.0..=most).contains(&k), "{}: {what} {k}", z.id);
            }
        }
    }

    #[test]
    fn a_zone_may_have_a_look_of_its_own() {
        let a = Atmosphere::parse(ATMOSPHERE_EMBEDDED).unwrap();
        let hub = zones().into_iter().find(|z| z.id == "hub").unwrap();
        let (l, ruins) = (a.of(&hub).unwrap(), &a.regions["ruins"]);
        assert!(l.glow > ruins.glow, "its own");
        assert_eq!(l.sat, ruins.sat, "the rest is its region's");
        for (id, z) in a.zones.iter().filter(|(_, z)| !z.look.is_empty()) {
            let zone = zones().into_iter().find(|z| z.id == *id).unwrap();
            assert_eq!(z.region.as_deref(), Some(zone.biome.id()), "{id}");
        }
        // A slip of the pen is told, with the zone it is in.
        for bad in [r#""glwo": 0.5"#, r#""glow": "much""#] {
            let text = ATMOSPHERE_EMBEDDED.replacen(
                r#""region": "ruins", "look": {"#,
                &format!(r#""region": "ruins", "look": {{ {bad},"#),
                1,
            );
            let e = Atmosphere::parse(&text.replacen(r#", "glow": 1.1"#, "", 1)).unwrap_err();
            assert!(e.starts_with("hub:"), "{e}");
        }
        let text = ATMOSPHERE_EMBEDDED.replacen(r#""region": "ruins", "look""#, r#""look""#, 1);
        assert!(Atmosphere::parse(&text).is_err(), "whose look is changed?");
    }

    #[test]
    fn deep_rock_is_darker_than_what_is_near_the_open() {
        let z = ZoneDef::parse(
            "zone t\nname T\nbiome ruins\nmap 0 0\ndecor none\ngrid\n\
             ####################\n\
             #..................#\n\
             #.P................#\n\
             #..................#\n\
             #..................#\n\
             #..................#\n\
             #..................#\n\
             ####################\n\
             ####################\n\
             ####################\n\
             ####################\n\
             ####################\n\
             ####################\nend\n",
        )
        .unwrap();
        let m = ground_map(&z);
        let deep = |x: i32, y: i32| m[((y * z.width + x) * 3 + 2) as usize];
        assert!(deep(10, 12) > deep(10, 9) && deep(10, 9) > deep(10, 7));
        assert!(deep(10, 1) > deep(10, 3), "under the ceiling");
        assert!(deep(1, 1) > deep(10, 1), "in the corner");
        assert_eq!(deep(10, 6), 0, "in the open");
    }

    #[test]
    fn a_shape_hides_what_any_part_of_is_behind_it() {
        // Two rows of three squares; only the lower right one is drawn.
        let mask = [false, false, false, false, false, true];
        let at =
            |x: f32, y: f32, w: f32, h: f32| hides(&mask, 3, 16.0, V2::new(x, y), V2::new(w, h));
        assert!(at(40.0, 24.0, 4.0, 4.0));
        assert!(!at(8.0, 8.0, 7.0, 7.0));
        assert!(at(20.0, 10.0, 26.0, 20.0), "a big one by its corner");
        assert!(at(70.0, 24.0, 30.0, 4.0), "its middle beside the shape");
        assert!(!at(90.0, 24.0, 10.0, 4.0) && !at(40.0, -30.0, 9.0, 9.0));
    }

    #[test]
    fn small_things_aloft_leave_no_hole_in_the_air() {
        let most = |w: f32| Clear::aloft(V2::ZERO, V2::new(w, 4.0), 40.0).most;
        assert_eq!(most(5.0), 0.6);
        assert!(most(14.0) < 0.7);
        assert_eq!(most(55.0), 1.0, "a boss");
        assert_eq!(Clear::new(V2::ZERO, V2::new(5.0, 5.0), 40.0).most, 1.0);
    }

    #[test]
    fn lamps_hang_and_stand_where_there_is_room() {
        let a = Atmosphere::parse(ATMOSPHERE_EMBEDDED).unwrap();
        let mut bad = Vec::new();
        for z in &zones() {
            let lamps = a.lamps(&z.id);
            for (i, l) in lamps.iter().enumerate() {
                if let Some(why) = lamp_fault(z, l) {
                    bad.push(format!("{}: {l:?} {why}", z.id));
                }
                if lamps[..i]
                    .iter()
                    .any(|o| (o.0 - l.0).abs() < 3 && (o.1 - l.1).abs() < 3)
                {
                    bad.push(format!("{}: {l:?} beside another", z.id));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn thorns_and_chests_stay_out_of_the_mist() {
        for z in &zones() {
            let m = ground_map(z);
            for o in &z.objects {
                if matches!(
                    o.kind,
                    ObjKind::Spikes { .. } | ObjKind::Chest { .. } | ObjKind::Gate(_)
                ) {
                    let i = (o.cell.1 * z.width + o.cell.0) as usize * 3;
                    assert_eq!(m[i + 1], 255, "{} {:?}", z.id, o.cell);
                }
            }
        }
    }

    #[test]
    fn mist_thins_at_open_ends_and_leaves_short_ledges() {
        let z = ZoneDef::parse(
            "zone t\nname T\nbiome ruins\nmap 0 0\ndecor none\ngrid\n\
             ####################\n\
             #..................#\n\
             #.P................#\n\
             #...............##.#\n\
             ###########.....##.#\n\
             ###########.....##.#\n\
             ####################\nend\n",
        )
        .unwrap();
        let m = ground_map(&z);
        let lie = |x: i32, y: i32| m[((y * z.width + x) * 3) as usize];
        assert!(lie(1, 3) > 150, "thick by the wall");
        assert!(lie(10, 3) < lie(8, 3), "thin at the edge");
        assert_eq!(lie(16, 2), 0, "none on a pillar");
    }

    #[test]
    fn light_falls_off_and_stands_still_while_the_view_moves() {
        let mut m = LightMap::new();
        let lamp = Glow {
            at: V2::new(500.0, 300.0),
            reach: 100.0,
            strength: 1.0,
            tone: [1.0, 0.8, 0.5],
        };
        m.fill(V2::new(500.0, 300.0), &[lamp], &[]);
        let (near, far) = (m.at(V2::new(502.0, 300.0)), m.at(V2::new(570.0, 300.0)));
        assert!(near[0] > far[0] && far[0] > 0, "{near:?} {far:?}");
        assert_eq!(m.at(V2::new(620.0, 300.0)), [0; 4]);
        assert!(near[0] > near[2], "it keeps its colour");
        m.fill(V2::new(533.7, 311.2), &[lamp], &[]);
        assert_eq!(m.at(V2::new(502.0, 300.0)), near);
        // The whole view is covered, wherever it is.
        assert!(m.origin.x <= 533.7 - 336.0 && m.origin.y <= 311.2 - 196.0);
        let end = m.origin + LightMap::size();
        assert!(end.x >= 533.7 + 336.0 && end.y >= 311.2 + 196.0);
    }

    #[test]
    fn many_lights_never_pass_full() {
        let mut m = LightMap::new();
        let l = Glow {
            at: V2::ZERO,
            reach: 128.0,
            strength: 1.3,
            tone: [1.0, 1.0, 1.0],
        };
        m.fill(V2::ZERO, &[l; 20], &[Clear::new(V2::ZERO, V2::ZERO, 30.0)]);
        let c = m.at(V2::new(1.0, 1.0));
        assert!(c[0] >= 254 && c[3] == 255);
    }

    #[test]
    fn a_walker_pushes_the_grass_ahead() {
        let v = |x, y| V2::new(x, y);
        let walk =
            |x: f32, vx: f32| brushed(100.0, 84.0, 100.0, false, &[(v(x, 100.0), v(vx, 0.0))]);
        assert!(walk(95.0, 80.0) > 0.0 && walk(95.0, -80.0) < 0.0);
        assert_eq!(walk(60.0, 80.0), 0.0);
        assert!(walk(105.0, 0.0) < 0.0, "parted, not pulled in");
    }
}
