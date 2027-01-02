//! Where a chart can lead: dry, level ground in a zone that anybody can walk to, away from everything
//! else that answers Up, and looking like no other place (docs/CHARTS.md#places).
//!
//! Nothing here is a list of places: any zone of the world takes part by being there. What is worked out
//! while the game runs is a cheap walk over the tiles that gives a player less than they can really do;
//! the tests hold every place it finds against the real movement controller (`logic/reach.rs`).

use std::collections::{BTreeSet, VecDeque};

use coop_sim::balance::zone_level;

use super::{Grade, LEFT_AT_LEAST};
use crate::logic::enemy_ai::{enemy_def, kind_id};
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::weight::Pull;
use crate::logic::world::{WorldDef, on_map};
use crate::logic::zone::{Biome, Cell, GateTrigger, ObjKind, TILE, ZoneDef, ZoneObject};

/// What a picture shows, in tiles.
pub const VIEW_W: i32 = 27;
pub const VIEW_H: i32 = 15;
/// Share of a picture's tiles that have to differ from every other view in the world, whichever way
/// the two are laid over each other.
pub const DISTINCT: f32 = 0.10;
/// Two views of one zone are the same place up to so many tiles apart.
const SAME: i32 = 7;
/// Rock makes up between these shares of a picture: neither a blot nor an empty sheet.
const ROCK: (f32, f32) = (0.22, 0.80);

/// A cell somebody stands in (their feet on its lower edge).
pub type Spot = (i32, i32);

/// Whether charts lead to `z` at all: a place on the map that is neither the town nor a boss's.
pub fn takes_part(z: &ZoneDef) -> bool {
    on_map(&z.id) && !z.start && !is_arena(z)
}

fn is_arena(z: &ZoneDef) -> bool {
    z.objects.iter().any(|o| match &o.kind {
        ObjKind::Gate(GateTrigger::Boss) => true,
        ObjKind::Enemy(e) => kind_id(&e.kind).is_some_and(|k| enemy_def(k).is_boss()),
        _ => false,
    })
}

/// Rock to the body: a secret wall is none.
fn rock(z: &ZoneDef, x: i32, y: i32) -> bool {
    z.cell(x, y) == Cell::Solid && !z.hidden(x, y)
}

/// A rectangle of cells: x0, x1, y0, y1.
type Area = (i32, i32, i32, i32);

/// Whether a cell lies in an area.
fn within(a: &Area, (x, y): Spot) -> bool {
    (a.0..=a.1).contains(&x) && (a.2..=a.3).contains(&y)
}

/// The zone as a walker of little skill sees it.
pub(super) struct Walk<'a> {
    z: &'a ZoneDef,
    belts: BTreeSet<Spot>,
    spikes: BTreeSet<Spot>,
    /// What bears at times, dust in the light and a stone that travels: to get on by, never to dig in.
    bears: BTreeSet<Spot>,
    /// Hollows (x0, x1, y0, y1 in tiles), and what a jump in them is worth.
    hollows: Vec<(Area, (i32, i32))>,
    /// Basins one can float in.
    water: Vec<Area>,
}

impl<'a> Walk<'a> {
    pub(super) fn new(z: &'a ZoneDef) -> Self {
        let mut w = Self {
            z,
            belts: BTreeSet::new(),
            spikes: BTreeSet::new(),
            bears: BTreeSet::new(),
            hollows: Vec::new(),
            water: Vec::new(),
        };
        for o in &z.objects {
            match &o.kind {
                ObjKind::Conveyor { .. } => {
                    w.belts.insert(o.cell);
                }
                ObjKind::Spikes { .. } => {
                    w.spikes.insert(o.cell);
                }
                // (One can wait for the light, or sees to the lamp.)
                ObjKind::Dust => {
                    w.bears.insert(o.cell);
                }
                // (It carries one along: every cell of its way is ground, three tiles wide.)
                ObjKind::Platform { dx, dy, .. } => {
                    for (x, y) in way(o.cell, *dx, *dy) {
                        w.bears.extend((x - 1..=x + 1).map(|x| (x, y + 1)));
                    }
                }
                ObjKind::Hollow {
                    w: wide, h, pull, ..
                } => {
                    let (x, y) = o.cell;
                    // (One can wait for a turning one to be light.)
                    let worth = match pull {
                        Pull::Light => (5, 8),
                        Pull::Turn => (4, 6),
                        Pull::Heavy | Pull::Scale => (1, 2),
                    };
                    let area = (x, x + *wide as i32 - 1, y - *h as i32 + 1, y);
                    w.hollows.push((area, worth));
                }
                ObjKind::Tide {
                    w: wide,
                    high,
                    flood: false,
                    ..
                } if *high >= 2.0 => {
                    let (x, y) = o.cell;
                    w.water
                        .push((x, x + *wide as i32 - 1, y + 2 - *high as i32, y));
                }
                _ => {}
            }
        }
        w
    }

    fn open(&self, x: i32, y: i32) -> bool {
        !rock(self.z, x, y) && !self.belts.contains(&(x, y))
    }

    fn stands(&self, x: i32, y: i32) -> bool {
        let under = self.z.cell(x, y + 1) == Cell::OneWay
            || self.bears.contains(&(x, y + 1))
            || !self.open(x, y + 1);
        under
            && y < self.z.height
            && self.open(x, y)
            && self.open(x, y - 1)
            && !self.spikes.contains(&(x, y))
    }

    fn lands(&self, x: i32, mut y: i32) -> Option<Spot> {
        while y < self.z.height && self.open(x, y) {
            if self.stands(x, y) || self.floats(x, y) {
                return Some((x, y));
            }
            if self.spikes.contains(&(x, y)) {
                return None;
            }
            y += 1;
        }
        None
    }

    fn floats(&self, x: i32, y: i32) -> bool {
        self.water.iter().any(|a| within(a, (x, y))) && self.open(x, y) && self.open(x, y - 1)
    }

    /// (Highest step, longest gap) of a plain jump from there.
    fn jump(&self, at: Spot) -> (i32, i32) {
        if self.floats(at.0, at.1) {
            return (1, 3);
        }
        let here = self.hollows.iter().filter(|(a, _)| within(a, at));
        // (Where two overlap, the one that gives less.)
        here.map(|(_, worth)| *worth).min().unwrap_or((3, 4))
    }

    fn next(&self, at: Spot, out: &mut Vec<Spot>) {
        let (x, y) = at;
        let (high, far) = self.jump(at);
        if self.floats(x, y) {
            let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
            out.extend(around.into_iter().filter(|c| self.floats(c.0, c.1)));
        }
        for up in 0..=high {
            // Straight up first, then along.
            if !(0..=up + 1).all(|d| self.open(x, y - d)) {
                break;
            }
            let row = y - up;
            if up > 0 && self.stands(x, row) {
                out.push((x, row));
            }
            for side in [-1, 1] {
                for d in 1..=(if up > 1 { far - 1 } else { far }) {
                    let nx = x + side * d;
                    if !(self.open(nx, row) && self.open(nx, row - 1)) {
                        break;
                    }
                    if up == 0 || self.stands(nx, row) {
                        out.extend(self.lands(nx, row));
                    }
                }
            }
        }
    }

    /// Everywhere one gets to from the zone's entrances.
    pub(super) fn everywhere(&self) -> BTreeSet<Spot> {
        let cell = |p: V2| {
            (
                (p.x / TILE).floor() as i32,
                ((p.y - 1.0) / TILE).floor() as i32,
            )
        };
        let mut seen = BTreeSet::new();
        let mut todo = VecDeque::new();
        let doors = self.z.exits.iter().map(|e| e.arrival);
        for p in std::iter::once(self.z.spawn).chain(doors) {
            let (x, y) = cell(p);
            if let Some(at) = self.lands(x, y)
                && seen.insert(at)
            {
                todo.push_back(at);
            }
        }
        let mut out = Vec::new();
        while let Some(at) = todo.pop_front() {
            self.next(at, &mut out);
            for n in out.drain(..) {
                if seen.insert(n) {
                    todo.push_back(n);
                }
            }
        }
        seen.retain(|at| self.stands(at.0, at.1));
        seen
    }
}

/// Every standing place one gets to from `from`, how far that is (tiles, heights twice), and from where. No gate
/// has been opened.
#[cfg(test)]
pub fn way_through(z: &ZoneDef, from: &[Spot]) -> std::collections::BTreeMap<Spot, (i32, Spot)> {
    let mut w = Walk::new(z);
    let gates = (z.objects.iter()).filter(|o| matches!(o.kind, ObjKind::Gate(_)));
    w.belts.extend(gates.map(|o| o.cell));
    let mut seen = std::collections::BTreeMap::new();
    let mut todo = std::collections::BinaryHeap::new();
    for at in from.iter().filter_map(|at| w.lands(at.0, at.1)) {
        todo.push(std::cmp::Reverse((0, at, at)));
    }
    let mut out = Vec::new();
    while let Some(std::cmp::Reverse((d, at, came))) = todo.pop() {
        if seen.contains_key(&at) {
            continue;
        }
        seen.insert(at, (d, came));
        w.next(at, &mut out);
        for n in out.drain(..).filter(|n| !seen.contains_key(n)) {
            let step = (n.0 - at.0).abs() + 2 * (n.1 - at.1).abs();
            todo.push(std::cmp::Reverse((d + step.max(1), n, at)));
        }
    }
    seen
}

/// How near something may stand to a place: tiles beside it, tiles above or below it.
fn room_around(k: &ObjKind) -> Option<(i32, i32)> {
    Some(match k {
        // (Its foe would be at work on whoever digs, before anything comes up.)
        ObjKind::Enemy(e) if e.summon => return None,
        ObjKind::Enemy(_) => (3, 3),
        ObjKind::Merchant | ObjKind::Station(_) | ObjKind::Npc(_) => (7, 4),
        ObjKind::Shrine | ObjKind::Waypoint | ObjKind::Craft(_) | ObjKind::Sounding => (3, 3),
        ObjKind::Wakelamp { .. } => (3, 3),
        ObjKind::Chest { .. } | ObjKind::Sign(_) | ObjKind::Lever => (3, 3),
        ObjKind::Node { .. } | ObjKind::Gate(_) => (3, 3),
        ObjKind::Spikes { .. } | ObjKind::Conveyor { .. } | ObjKind::Crumble | ObjKind::Dust => {
            (2, 2)
        }
        ObjKind::Pot | ObjKind::Crate => (2, 1),
        ObjKind::Spawn => (3, 3),
        ObjKind::Deco(_) | ObjKind::Hidden | ObjKind::Prop(_) => return None,
        ObjKind::Vent { height, .. } => (3, *height as i32 + 1),
        // (These cover ground: see `covered`.)
        ObjKind::Gust { .. } | ObjKind::Updraft { .. } | ObjKind::Tide { .. } => return None,
        ObjKind::Hollow { .. } | ObjKind::Shaft { .. } => return None,
        ObjKind::Platform { .. } => (3, 2),
        ObjKind::TrialGate
        | ObjKind::TrialBell
        | ObjKind::Plate(_)
        | ObjKind::TrialLantern
        | ObjKind::TrialAltar
        | ObjKind::Lodge(_) => (8, 8),
    })
}

/// The cells a travelling stone that starts at `at` comes through.
fn way(at: Spot, dx: f32, dy: f32) -> impl Iterator<Item = Spot> {
    let n = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    (0..=n).map(move |i| {
        let t = i as f32 / n as f32;
        (
            at.0 + (dx * t).round() as i32,
            at.1 + (dy * t).round() as i32,
        )
    })
}

/// Ground under water, in a draught or in the way of a travelling stone.
fn covered(z: &ZoneDef, (x, y): Spot) -> bool {
    z.objects.iter().any(|o| {
        let (w, h) = match &o.kind {
            ObjKind::Platform { dx, dy, .. } => {
                return way(o.cell, *dx, *dy).any(|c| (c.0 - x).abs() < 3 && (c.1 - y).abs() < 2);
            }
            ObjKind::Gust { w, h, .. } => (*w, *h),
            ObjKind::Updraft { h, .. } => (2.0, *h),
            ObjKind::Tide { w, high, .. } => (*w, *high),
            _ => return false,
        };
        (o.cell.0 - 1..=o.cell.0 + w as i32).contains(&x)
            && (o.cell.1 - h.ceil() as i32..=o.cell.1).contains(&y)
    })
}

/// Whether what is hidden at `at` hangs under planks, and doesn't lie in the ground.
pub fn on_planks(z: &ZoneDef, at: Spot) -> bool {
    z.cell(at.0, at.1 + 1) == Cell::OneWay
}

/// Level rock or planks with room for somebody at work, and nothing else there.
pub(super) fn fit(z: &ZoneDef, at: Spot) -> bool {
    let (x, y) = at;
    let floor = z.cell(x, y + 1);
    let level = floor != Cell::Air
        && (x - 1..=x + 1).all(|x| {
            z.cell(x, y + 1) == floor
                && !z.hidden(x, y + 1)
                && (0..2).all(|d| !z.looks_solid(x, y - d) && z.cell(x, y - d) == Cell::Air)
        });
    level
        && !covered(z, at)
        && z.objects.iter().all(|o| {
            room_around(&o.kind)
                .is_none_or(|(w, h)| (o.cell.0 - x).abs() >= w || (o.cell.1 - y).abs() >= h)
        })
        && (z.exits.iter().flat_map(|e| &e.cells))
            .all(|c| (c.0 - x).abs() >= 4 || (c.1 - y).abs() >= 4)
        && (z.miniboss.as_ref()).is_none_or(|(_, p)| {
            (p.x / TILE - x as f32).abs() > 12.0 || (p.y / TILE - y as f32).abs() > 8.0
        })
}

/// Every cell of `z` somebody could be sent to, whatever it looks like.
pub fn ground(z: &ZoneDef) -> Vec<Spot> {
    if !takes_part(z) {
        return Vec::new();
    }
    // (A lamp post is a place of its own, docs/OWN_LAMPS.md. An old chart that leads beside one stays good.)
    let posts = coop_sim::lamps::posts_in(&z.id);
    let taken = |at: &Spot| {
        (posts.iter().map(|p| p.cell)).any(|c| (c.0 - at.0).abs() < 4 && (c.1 - at.1).abs() < 3)
    };
    let all = Walk::new(z).everywhere();
    all.into_iter()
        .filter(|at| fit(z, *at) && !taken(at))
        .collect()
}

/// Whether a chart drawn by another version of the game still leads to a place.
pub fn still_there(z: &ZoneDef, at: Spot) -> bool {
    takes_part(z) && fit(z, at)
}

/// The upper left tile of the picture of `at`. `seed` moves it about, so that the place is not always in
/// the middle (or near an edge, if that is to be torn off); it shows little of what lies outside the zone.
pub fn frame(z: &ZoneDef, at: Spot, seed: u32, grade: Grade) -> Spot {
    let mut r = Rng::new(seed ^ 0x5ce7_c4a2);
    let in_x = match grade {
        Grade::Torn if r.chance(50) => 4 + r.below(3) as i32,
        Grade::Torn => VIEW_W - 5 - r.below(3) as i32,
        _ => 7 + r.below(VIEW_W as u32 - 14) as i32,
    };
    let in_y = 7 + r.below(4) as i32;
    let keep = |v: i32, view: i32, size: i32| {
        if size + 2 <= view {
            (size - view) / 2
        } else {
            v.clamp(-1, size + 1 - view)
        }
    };
    (
        keep(at.0 - in_x, VIEW_W, z.width),
        keep(at.1 - in_y, VIEW_H, z.height),
    )
}

/// The columns of the picture that are left of it.
pub fn left_of(z: &ZoneDef, at: Spot, seed: u32, grade: Grade) -> (i32, i32) {
    let col = at.0 - frame(z, at, seed, grade).0;
    let mut r = Rng::new(seed ^ 0x7ea4_0001);
    let n = r.below(3) as i32;
    match grade {
        // The tear runs two to four paces before the place.
        Grade::Torn if col < VIEW_W / 2 => ((col + 2 + n).min(VIEW_W - LEFT_AT_LEAST), VIEW_W),
        Grade::Torn => (0, (col - 1 - n).max(LEFT_AT_LEAST)),
        Grade::Riddled => {
            let wide = 17 + n;
            let from = (col - 3 - r.below(wide as u32 - 6) as i32).clamp(0, VIEW_W - wide);
            (from, from + wide)
        }
        _ => (0, VIEW_W),
    }
}

/// Rock and planks of a view, a word for each row, and what stands in it.
struct Print {
    rock: [u32; VIEW_H as usize],
    plank: [u32; VIEW_H as usize],
    /// (What, and where in the view.)
    marks: Vec<(u32, i32, i32)>,
    biome: Biome,
    /// The columns that can be seen.
    left: (i32, i32),
}

impl Print {
    fn tiles(&self) -> f32 {
        ((self.left.1 - self.left.0) * VIEW_H) as f32
    }
}

/// Something one knows a place by counts as so many tiles of rock.
const MARK: u32 = 6;
/// Rock is hatched in every region's own way, which tells as much as this share of the tiles.
const OTHER_REGION: f32 = 0.05;

/// What a player would know a place by (`sketch.rs` draws it), as a number for its kind.
fn mark_of(o: &ZoneObject) -> Option<u32> {
    super::sketch::sheet_of(&o.kind).map(|(name, row)| {
        (name.bytes().chain(row.bytes())).fold(5381u32, |h, b| h.wrapping_mul(33) ^ u32::from(b))
    })
}

fn print(z: &ZoneDef, (fx, fy): Spot, left: (i32, i32)) -> Print {
    let mut p = Print {
        rock: [0; VIEW_H as usize],
        plank: [0; VIEW_H as usize],
        marks: Vec::new(),
        biome: z.biome,
        left,
    };
    for o in &z.objects {
        let (x, y) = (o.cell.0 - fx, o.cell.1 - fy);
        if (left.0..left.1).contains(&x)
            && (0..VIEW_H).contains(&y)
            && let Some(m) = mark_of(o)
        {
            p.marks.push((m, x, y));
        }
    }
    for (j, (rock, plank)) in p.rock.iter_mut().zip(&mut p.plank).enumerate() {
        for i in left.0..left.1 {
            let (x, y) = (fx + i, fy + j as i32);
            *rock |= u32::from(z.looks_solid(x, y)) << i;
            *plank |= u32::from(z.view_cell(x, y) == Cell::OneWay) << i;
        }
    }
    p
}

/// A zone's rock and planks as rows of bits, with a margin of a picture's size.
struct Plan {
    id: String,
    w: i32,
    h: i32,
    rock: Vec<Vec<u64>>,
    plank: Vec<Vec<u64>>,
    marks: Vec<(u32, i32, i32)>,
    biome: Biome,
}

const MARGIN: i32 = 1;

impl Plan {
    fn new(z: &ZoneDef) -> Self {
        let (w, h) = (z.width + 2 * MARGIN, z.height + 2 * MARGIN);
        let rows = |f: &dyn Fn(i32, i32) -> bool| {
            (0..h)
                .map(|y| {
                    let mut row = vec![0u64; w as usize / 64 + 2];
                    for x in (0..w).filter(|x| f(x - MARGIN, y - MARGIN)) {
                        row[x as usize / 64] |= 1 << (x % 64);
                    }
                    row
                })
                .collect()
        };
        Self {
            id: z.id.clone(),
            w,
            h,
            rock: rows(&|x, y| z.looks_solid(x, y)),
            plank: rows(&|x, y| z.view_cell(x, y) == Cell::OneWay),
            marks: (z.objects.iter())
                .filter_map(|o| Some((mark_of(o)?, o.cell.0, o.cell.1)))
                .collect(),
            biome: z.biome,
        }
    }

    fn bits(row: &[u64], x: i32) -> u32 {
        let (i, s) = (x as usize / 64, x as u32 % 64);
        let v = (row[i] >> s) | row[i + 1].checked_shl(64 - s).unwrap_or(0);
        (v as u32) & ((1 << VIEW_W) - 1)
    }

    /// How many things stand in one view and not in the other.
    fn missing(&self, p: &Print, (fx, fy): Spot) -> u32 {
        let near = |a: &(u32, i32, i32), b: &(u32, i32, i32)| {
            a.0 == b.0 && (a.1 - b.1).abs() <= 1 && (a.2 - b.2).abs() <= 1
        };
        let here: Vec<_> = (self.marks.iter())
            .map(|m| (m.0, m.1 - fx, m.2 - fy))
            .filter(|m| (p.left.0..p.left.1).contains(&m.1) && (0..VIEW_H).contains(&m.2))
            .collect();
        let only = |a: &[(u32, i32, i32)], b: &[(u32, i32, i32)]| {
            a.iter().filter(|m| !b.iter().any(|o| near(m, o))).count() as u32
        };
        only(&p.marks, &here) + only(&here, &p.marks)
    }

    /// Fewest tiles in which a view of this zone differs from `p`, and where. Views within [`SAME`] of
    /// `own` don't count.
    fn nearest(&self, p: &Print, own: Option<Spot>, mut best: u32) -> (u32, Option<Spot>) {
        let mut at = None;
        let other = if self.biome == p.biome {
            0
        } else {
            (OTHER_REGION * p.tiles()) as u32
        };
        let mask = ((1u32 << p.left.1) - 1) & !((1u32 << p.left.0) - 1);
        for y in 0..=(self.h - VIEW_H).max(-1) {
            for x in 0..=(self.w - VIEW_W).max(-1) {
                let here = (x - MARGIN, y - MARGIN);
                if own.is_some_and(|o| (o.0 - here.0).abs() <= SAME && (o.1 - here.1).abs() <= SAME)
                {
                    continue;
                }
                let mut n = other;
                for j in 0..VIEW_H as usize {
                    let row = y as usize + j;
                    n += (p.rock[j] ^ Self::bits(&self.rock[row], x) & mask).count_ones();
                    n += (p.plank[j] ^ Self::bits(&self.plank[row], x) & mask).count_ones();
                    if n >= best {
                        break;
                    }
                }
                if n < best {
                    n += MARK * self.missing(p, here);
                }
                if n < best {
                    best = n;
                    at = Some(here);
                }
            }
        }
        (best, at)
    }
}

/// Every zone a player could take for another.
pub struct Atlas {
    plans: Vec<Plan>,
}

impl Atlas {
    pub fn new(w: &WorldDef) -> Self {
        let zones = w.zones.values().filter(|z| on_map(&z.id));
        Self {
            plans: zones.map(Plan::new).collect(),
        }
    }

    /// How different the view of `z` from `frame` is from the one most like it anywhere: the share of its
    /// tiles, and which that is.
    pub fn distinct(
        &self,
        z: &ZoneDef,
        frame: Spot,
        left: (i32, i32),
    ) -> (f32, Option<(String, Spot)>) {
        let p = print(z, frame, left);
        let mut best = p.tiles() as u32;
        let mut like = None;
        for plan in &self.plans {
            let own = (plan.id == z.id).then_some(frame);
            let (n, at) = plan.nearest(&p, own, best);
            if let Some(at) = at {
                best = n;
                like = Some((plan.id.clone(), at));
            }
        }
        (best as f32 / p.tiles(), like)
    }

    /// Whether a picture of `at` with this `seed` can be told from all others.
    pub fn tells(&self, z: &ZoneDef, at: Spot, seed: u32, grade: Grade) -> bool {
        let (f, left) = (frame(z, at, seed, grade), left_of(z, at, seed, grade));
        let p = print(z, f, left);
        let col = at.0 - f.0;
        let fits = match grade {
            // (At the zone's edge the picture gives way, and the tear may have come to lie wrong.)
            Grade::Torn => {
                let gone = if left.0 > 0 {
                    left.0 - col
                } else {
                    col - left.1 + 1
                };
                (2..=6).contains(&gone)
            }
            _ => (left.0 + 2..left.1 - 2).contains(&col),
        };
        let rock: u32 = p.rock.iter().map(|r| r.count_ones()).sum();
        let share = rock as f32 / p.tiles();
        fits && (ROCK.0..=ROCK.1).contains(&share) && self.distinct(z, f, left).0 >= DISTINCT
    }
}

/// A place in `z` and the seed of its picture. Every part of the zone has the same chance, however long
/// its floors are. `None`: this zone has none.
pub fn pick(atlas: &Atlas, z: &ZoneDef, grade: Grade, rng: &mut Rng) -> Option<(Spot, u32)> {
    let ground = ground(z);
    let block = |at: &Spot| (at.0 / 8, at.1 / 6);
    let blocks: BTreeSet<Spot> = ground.iter().map(block).collect();
    let mut blocks: Vec<Spot> = blocks.into_iter().collect();
    while !blocks.is_empty() {
        let b = blocks.swap_remove(rng.below(blocks.len() as u32) as usize);
        let here: Vec<Spot> = ground.iter().copied().filter(|g| block(g) == b).collect();
        let at = here[rng.below(here.len() as u32) as usize];
        // (Another cut of the same place may tell more.)
        for _ in 0..6 {
            let seed = rng.next_u32();
            if atlas.tells(z, at, seed, grade) && super::clue::tells(z, at, seed, grade) {
                return Some((at, seed));
            }
        }
    }
    None
}

/// The zones of `known` a chart may lead to for somebody of `level`, and how likely: what suits them
/// best comes most often, and nothing far over their head.
pub fn zones_for(w: &WorldDef, known: impl Fn(&str) -> bool, level: u16) -> Vec<(&ZoneDef, u32)> {
    let fits = |z: &&ZoneDef| takes_part(z) && known(&z.id) && zone_level(&z.id) <= level + 4;
    let all: Vec<&ZoneDef> = w.zones.values().filter(fits).collect();
    all.into_iter()
        .map(|z| {
            let under = level.saturating_sub(zone_level(&z.id));
            (z, if under <= 12 { 3 } else { 1 })
        })
        .collect()
}
