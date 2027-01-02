//! World map screen: a chart of the underground. Discovered zones are plates laid out by their
//! `map` coordinates and joined by passages; the local player, the party, lit waypoints and
//! quests are small marks; a legend explains them. Beside a name stands the level of the zone's foes, red and
//! with a "!" where they are far above one (`logic/way.rs`). Art: `tools/artgen/redraw/ui_map.py`.

use std::collections::BTreeSet;

use godot::classes::control::{LayoutPreset, MouseFilter};
use godot::classes::nine_patch_rect::AxisStretchMode;
use godot::classes::{
    ColorRect, Control, Font, HBoxContainer, Label, NinePatchRect, Panel, TextureRect,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use super::{glyphs, prefs, theme};
use crate::logic::bindings::{Bind, Device, keys, pad};
use crate::logic::math::V2;
use crate::logic::way;
use crate::logic::world::{WorldDef, map_rect};
use crate::logic::zone::{Biome, Side, TILE, ZoneDef};

/// A party member as the map shows them.
pub struct MapMember {
    pub name: String,
    pub zone: String,
    /// Position inside the zone (pixels), when known (same zone as us).
    pub pos: Option<V2>,
}

// ---------------------------------------------------------------------------------------------
// Measures (640x360 view) and colours
// ---------------------------------------------------------------------------------------------

const VIEW: Vector2 = Vector2::new(640.0, 360.0);
/// Where the chart is drawn on the full-screen map. The legend band under it starts where the
/// waypoint menu's panel does (`game/travel.rs`), which covers the band's left half.
const AREA: Rect2 = Rect2 {
    position: Vector2::new(14.0, 34.0),
    size: Vector2::new(612.0, 222.0),
};
/// Gap between the chart and the legend band; the band ends at `BAND_END`.
const BAND_GAP: f32 = 6.0;
const BAND_END: f32 = 350.0;
/// The chart beside the Party window's member list, with only the symbols under it.
pub const PARTY_AREA: Rect2 = Rect2 {
    position: Vector2::new(12.0, 34.0),
    size: Vector2::new(346.0, 274.0),
};
/// Left edge of the marks / quests box of the full-screen map (the party's box is left of it).
const LEGEND_X: f32 = 298.0;
/// Padding inside a legend box.
const PAD: f32 = 5.0;
const LEGEND_COLS: usize = 4;
const LEGEND_ROW: f32 = 13.0;
const LIST_ROW: f32 = 10.0;
/// Height of the key hints at the bottom of the legend.
const HINT_H: f32 = 14.0;
/// The chart may be stretched this much more one way than the other: the world is much wider
/// than tall, and taller plates leave room for names.
const MAX_STRETCH: f32 = 2.0;
/// Plates are this much smaller than their zone on every side; passages cross the gap.
const INSET: f32 = 2.0;
/// Half the width of a passage's floor.
const PASSAGE: f32 = 1.5;
const TITLE_H: f32 = 24.0;
/// A level stands at most this far from the plate it belongs to, or beside the name.
const LEVEL_ADRIFT: f32 = 6.0;
/// A name moves off its plate rather than cover more of it than this.
const MAX_HIDDEN: f32 = 0.3;

const ART: &str = "res://assets/ui/map/";
/// Nine-slice margins of the art.
const PLATE_MARGIN: i32 = 6;
const HERE_MARGIN: i32 = 8;
const FRAME_MARGIN: i32 = 16;
const TITLE_MARGIN: i32 = 12;
/// `marks.png`: cell size and the pixel of a cell that sits on the marked place.
const MARK_CELL: f32 = 16.0;
const MARK_AT: Vector2 = Vector2::new(8.0, 9.0);

const COL_PASSAGE: Color = theme::COL_IRON;
/// A way into the unknown: three pieces, each darker than the one before.
const COL_STUB: [Color; 3] = [theme::COL_IRON, theme::COL_IRON_DARK, theme::COL_RAISED];
const COL_LEADER: Color = theme::COL_IRON;
/// High contrast: flat plates on black.
const HC_GROUND: Color = Color::from_rgb(0.0, 0.0, 0.0);

/// The symbols, in the order of `marks.png` (`MARKS` in `ui_map.py`), told apart by shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    You,
    Party,
    Waypoint,
    Chosen,
    Quest,
    Unexplored,
    Mini,
    /// (Not in the legend: the tick says it.)
    MiniDone,
    /// A lamp of one's own (docs/OWN_LAMPS.md), and a dead post one has seen. (Not in the legend: they look like what they are, and the
    /// pointer names them.)
    Lamp,
    DeadLamp,
}

impl Mark {
    /// The ones the legend explains.
    const ALL: [Mark; 7] = [
        Mark::You,
        Mark::Party,
        Mark::Waypoint,
        Mark::Chosen,
        Mark::Quest,
        Mark::Unexplored,
        Mark::Mini,
    ];

    fn word(self) -> &'static str {
        match self {
            Mark::You => "You",
            Mark::Party => "Party",
            Mark::Waypoint => "Waypoint",
            Mark::Chosen => "Destination",
            Mark::Quest => "Quest",
            Mark::Unexplored => "Unexplored",
            Mark::Mini | Mark::MiniDone => "Mini-boss",
            Mark::Lamp | Mark::DeadLamp => "Lamp",
        }
    }

    /// The drawn part around the marked place (names and other marks keep clear of it).
    fn rect(self, at: Vector2) -> Rect2 {
        let (x, y, w, h) = match self {
            Mark::You => (-4.0, -9.0, 9.0, 11.0),
            Mark::Party => (-4.0, -7.0, 8.0, 8.0),
            Mark::Waypoint => (-3.0, -8.0, 7.0, 9.0),
            Mark::Chosen => (-7.0, -9.0, 15.0, 15.0),
            Mark::Quest | Mark::Unexplored => (-5.0, -5.0, 11.0, 11.0),
            Mark::Mini | Mark::MiniDone => (-5.0, -5.0, 11.0, 10.0),
            Mark::Lamp | Mark::DeadLamp => (-3.0, -8.0, 7.0, 10.0),
        };
        Rect2::new(at + Vector2::new(x, y), Vector2::new(w, h))
    }
}

/// Plate art of a biome (`zone_<name>.png`). A new biome gets the plain rock plate until it has
/// a line here.
fn biome_art(b: Biome) -> &'static str {
    #[allow(unreachable_patterns)]
    match b {
        Biome::Ruins => "zone_ruins",
        Biome::Crystal => "zone_crystal",
        Biome::Foundry => "zone_foundry",
        Biome::Gale => "zone_gale",
        Biome::Tide => "zone_tide",
        Biome::Dusk => "zone_dusk",
        Biome::Eaves => "zone_eaves",
        _ => "zone_default",
    }
}

// ---------------------------------------------------------------------------------------------
// Layout (no nodes)
// ---------------------------------------------------------------------------------------------

/// World tiles -> view, for one chart area.
#[derive(Clone, Copy)]
struct Chart {
    min: Vector2,
    origin: Vector2,
    scale: Vector2,
}

impl Chart {
    fn new(world: &WorldDef, area: Rect2) -> Self {
        let (x0, y0, x1, y1) = world.bounds();
        let size = Vector2::new((x1 - x0).max(1) as f32, (y1 - y0).max(1) as f32);
        let fit = Vector2::new(area.size.x / size.x, area.size.y / size.y);
        let most = fit.x.min(fit.y) * MAX_STRETCH;
        let scale = Vector2::new(fit.x.min(most), fit.y.min(most));
        Self {
            min: Vector2::new(x0 as f32, y0 as f32),
            origin: area.position + (area.size - size * scale) / 2.0,
            scale,
        }
    }

    fn at(&self, tx: f32, ty: f32) -> Vector2 {
        self.origin + (Vector2::new(tx, ty) - self.min) * self.scale
    }

    /// The zone's plate, on whole pixels.
    fn plate(&self, z: &ZoneDef) -> Rect2 {
        let r = map_rect(z);
        let a = (self.at(r.x0 as f32, r.y0 as f32) + Vector2::ONE * INSET).round();
        let b = (self.at(r.x1 as f32, r.y1 as f32) - Vector2::ONE * INSET).round();
        Rect2::new(
            a,
            (b - a).coord_max(Vector2::ONE * (2 * PLATE_MARGIN) as f32),
        )
    }

    /// A position inside a zone (pixels), kept on its plate.
    fn place(&self, z: &ZoneDef, pos: V2) -> Vector2 {
        let p = self.plate(z);
        self.at(
            z.map_pos.0 as f32 + pos.x / TILE,
            z.map_pos.1 as f32 + pos.y / TILE,
        )
        .round()
        .coord_max(p.position + Vector2::ONE * 3.0)
        .coord_min(p.end() - Vector2::ONE * 3.0)
    }

    /// Where exit `cells` on `side` leave the plate.
    fn mouth(&self, z: &ZoneDef, side: Side, cells: &[(i32, i32)]) -> Vector2 {
        let p = self.plate(z);
        let n = cells.len().max(1) as f32;
        let (sx, sy) = cells
            .iter()
            .fold((0, 0), |(x, y), c| (x + 2 * c.0 + 1, y + 2 * c.1 + 1));
        let mid = self
            .at(
                z.map_pos.0 as f32 + sx as f32 / (2.0 * n),
                z.map_pos.1 as f32 + sy as f32 / (2.0 * n),
            )
            .round();
        let keep = PLATE_MARGIN as f32 - 1.0;
        let x = mid.x.clamp(p.position.x + keep, p.end().x - keep);
        let y = mid.y.clamp(p.position.y + keep, p.end().y - keep);
        match side {
            Side::Left => Vector2::new(p.position.x, y),
            Side::Right => Vector2::new(p.end().x, y),
            Side::Top => Vector2::new(x, p.position.y),
            Side::Bottom => Vector2::new(x, p.end().y),
        }
    }
}

fn outward(side: Side) -> Vector2 {
    match side {
        Side::Left => Vector2::new(-1.0, 0.0),
        Side::Right => Vector2::new(1.0, 0.0),
        Side::Top => Vector2::new(0.0, -1.0),
        Side::Bottom => Vector2::new(0.0, 1.0),
    }
}

/// The rectangle around a straight run from `a` to `b`, `half` wide on each side.
fn run(a: Vector2, b: Vector2, half: f32) -> Rect2 {
    let lo = a.coord_min(b) - Vector2::ONE * half;
    let hi = a.coord_max(b) + Vector2::ONE * half;
    Rect2::new(lo.floor(), hi.floor() - lo.floor())
}

/// The runs of a passage between two mouths: straight, or with one jog - halfway, or where the
/// passage stays clear of `others` (the plates it does not belong to).
fn passage(a: Vector2, b: Vector2, side: Side, others: &[Rect2]) -> Vec<(Vector2, Vector2)> {
    let across = matches!(side, Side::Left | Side::Right);
    let (from, to) = if across { (a.x, b.x) } else { (a.y, b.y) };
    let mid = ((from + to) / 2.0).round();
    let (lo, hi) = (from.min(to) - 12.0, from.max(to) + 12.0);
    let mut best: Option<(f32, Vec<(Vector2, Vector2)>)> = None;
    let mut at = lo.round();
    while at <= hi {
        let (m, n) = if across {
            (Vector2::new(at, a.y), Vector2::new(at, b.y))
        } else {
            (Vector2::new(a.x, at), Vector2::new(b.x, at))
        };
        let runs = vec![(a, m), (m, n), (n, b)];
        let hidden: f32 = runs
            .iter()
            .map(|(p, q)| run(*p, *q, PASSAGE).grow(1.0))
            .flat_map(|r| others.iter().map(move |o| overlap(r, *o)))
            .sum();
        // A jog past a mouth would run through its own plate.
        let outside = if (from.min(to)..=from.max(to)).contains(&at) {
            0.0
        } else {
            400.0
        };
        let cost = hidden * 10.0 + outside + (at - mid).abs();
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, runs));
        }
        at += 1.0;
    }
    best.map_or_else(Vec::new, |b| b.1)
}

/// Dashes along the part of the run `p`-`q` that lies under `plate`: a passage with no free way
/// shows through the zone it passes, so it does not seem to end there.
fn dashes(p: Vector2, q: Vector2, plate: Rect2) -> Vec<Rect2> {
    let r = run(p, q, PASSAGE);
    let lo = r.position.coord_max(plate.position);
    let hi = r.end().coord_min(plate.end());
    if hi.x <= lo.x || hi.y <= lo.y {
        return Vec::new();
    }
    let along_x = (q.x - p.x).abs() >= (q.y - p.y).abs();
    let (from, to) = if along_x { (lo.x, hi.x) } else { (lo.y, hi.y) };
    let mut out = Vec::new();
    let mut at = from + 2.0;
    while at < to {
        let len = (to - at).min(3.0);
        out.push(if along_x {
            Rect2::new(Vector2::new(at, lo.y), Vector2::new(len, hi.y - lo.y))
        } else {
            Rect2::new(Vector2::new(lo.x, at), Vector2::new(hi.x - lo.x, len))
        });
        at += 6.0;
    }
    out
}

fn overlap(a: Rect2, b: Rect2) -> f32 {
    let w = a.end().x.min(b.end().x) - a.position.x.max(b.position.x);
    let h = a.end().y.min(b.end().y) - a.position.y.max(b.position.y);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

fn within(inner: Rect2, outer: Rect2) -> bool {
    inner.position.x >= outer.position.x
        && inner.position.y >= outer.position.y
        && inner.end().x <= outer.end().x
        && inner.end().y <= outer.end().y
}

/// Close enough that the eye joins them without a line.
fn touches(tag: Rect2, plate: Rect2) -> bool {
    overlap(tag, plate.grow(3.0)) >= 12.0
}

/// The free place for `mark` nearest to `want` on `plate`, so marks don't hide each other.
fn free_spot(mark: Mark, want: Vector2, plate: Rect2, taken: &[Rect2]) -> Vector2 {
    let mut best = (f32::MAX, want);
    for row in -3..=3 {
        for col in -8..=8 {
            let off = Vector2::new(col as f32 * 4.0, row as f32 * 4.0);
            let at = want + off;
            let r = mark.rect(at);
            if off != Vector2::ZERO && !within(r, plate.grow(2.0)) {
                continue;
            }
            let hit: f32 = taken.iter().map(|t| overlap(r, *t)).sum();
            let cost = hit * 100.0 + off.x.abs() + off.y.abs() * 1.5;
            if cost < best.0 {
                best = (cost, at);
            }
        }
    }
    best.1
}

/// `text` on two lines of about the same length, if it has a space.
fn two_lines(text: &str) -> Option<String> {
    let mid = text.len() as i32 / 2;
    let cut = text
        .char_indices()
        .filter(|(_, c)| *c == ' ')
        .map(|(i, _)| i)
        .min_by_key(|i| (*i as i32 - mid).abs())?;
    Some(format!("{}\n{}", &text[..cut], &text[cut + 1..]))
}

/// A zone name on the chart.
#[derive(Debug, Clone)]
struct Tag {
    zone: String,
    text: String,
    rect: Rect2,
    /// Size of its letters (`theme::map_type`).
    size: u8,
}

/// Places the zone names: on their plate if possible, never on each other, off the marks, and
/// off other plates where there is a choice. `zones`: (id, name, plate), the most important
/// first. The same input always gives the same map. A name with no free place on the whole chart is left out.
fn place_names(
    zones: &[(String, String, Rect2)],
    marks: &[Rect2],
    area: Rect2,
    size: &dyn Fn(&str) -> Vector2,
) -> Vec<Tag> {
    let mut out: Vec<Tag> = Vec::new();
    for (id, name, plate) in zones {
        let near: Vec<Rect2> = zones
            .iter()
            .filter(|z| z.0 != *id)
            .map(|z| z.2)
            .filter(|p| overlap(*p, plate.grow(110.0)) > 0.0)
            .collect();
        let mut best: Option<(f32, Tag)> = None;
        let forms = [Some(name.clone()), two_lines(name)];
        for (lines, text) in forms.into_iter().flatten().enumerate() {
            let s = size(&text);
            let home = (plate.center() - s / 2.0).round();
            for row in -28i32..=28 {
                for col in -34i32..=34 {
                    let off = Vector2::new(col as f32 * 3.0, row as f32 * 3.0);
                    let far = off.x.abs() + off.y.abs() * 1.5 + lines as f32 * 4.0;
                    if best.as_ref().is_some_and(|b| b.0 <= far) {
                        continue;
                    }
                    let rect = Rect2::new(home + off, s);
                    if !within(rect, area) || out.iter().any(|t| overlap(rect, t.rect) > 0.0) {
                        continue;
                    }
                    let on_others: f32 = near.iter().map(|p| overlap(rect, *p)).sum();
                    let on_marks: f32 = marks.iter().map(|m| overlap(rect, *m)).sum();
                    // Beside its plate is fine, away from it is not; nor is hiding it.
                    let adrift = if touches(rect, *plate) { 0.0 } else { 70.0 };
                    let hides = overlap(rect, *plate) / (plate.size.x * plate.size.y);
                    let cost = far
                        + on_others * 0.15
                        + on_marks * 100.0
                        + adrift
                        + (hides - MAX_HIDDEN).max(0.0) * 60.0;
                    if best.as_ref().is_none_or(|b| cost < b.0) {
                        let tag = Tag {
                            zone: id.clone(),
                            text: text.clone(),
                            rect,
                            size: 0,
                        };
                        best = Some((cost, tag));
                    }
                }
            }
        }
        // A crowded corner of a small chart: the closest free place anywhere on it.
        let tag = best.map(|b| b.1).or_else(|| {
            let rect_of = |s: Vector2, x: i32, y: i32| {
                Rect2::new(
                    area.position + Vector2::new(x as f32 * 2.0, y as f32 * 2.0),
                    s,
                )
            };
            let away = |r: &Rect2| {
                let d = (r.center() - plate.center()).abs();
                d.x + d.y * 1.5
            };
            [Some(name.clone()), two_lines(name)]
                .into_iter()
                .flatten()
                .flat_map(|text| {
                    let s = size(&text);
                    let (nx, ny) = (area.size.x as i32 / 2, area.size.y as i32 / 2);
                    (0..ny)
                        .flat_map(move |y| (0..nx).map(move |x| rect_of(s, x, y)))
                        .map(move |r| (r, text.clone()))
                })
                .filter(|(r, _)| within(*r, area) && out.iter().all(|t| overlap(*r, t.rect) == 0.0))
                .min_by(|a, b| away(&a.0).total_cmp(&away(&b.0)))
                .map(|(rect, text)| Tag {
                    zone: id.clone(),
                    text,
                    rect,
                    size: 0,
                })
        });
        out.extend(tag);
    }
    out
}

/// Every zone has its name, on or beside its own plate and without hiding half of another.
fn names_hold(tags: &[Tag], zones: &[(String, String, Rect2)]) -> bool {
    tags.len() == zones.len()
        && tags.iter().all(|t| {
            zones.iter().all(|(id, _, plate)| {
                if *id == t.zone {
                    touches(t.rect, *plate)
                } else {
                    overlap(t.rect, *plate) < 0.5 * plate.size.x * plate.size.y
                }
            })
        })
}

/// Where all names are too many for larger letters: each one, the most important first, in the
/// largest letters it has room for beside the others where it stands. `size`: of a text in letters of
/// size `n`.
fn grow_names(
    tags: &mut [Tag],
    zones: &[(String, String, Rect2)],
    marks: &[Rect2],
    area: Rect2,
    most: u8,
    size: &dyn Fn(&str, u8) -> Vector2,
) {
    for i in 0..tags.len() {
        let Some((id, name, plate)) = zones.iter().find(|z| z.0 == tags[i].zone) else {
            continue;
        };
        let covered = |r: Rect2| marks.iter().map(|m| overlap(r, *m)).sum::<f32>();
        let before = covered(tags[i].rect);
        // (Of its own plate at most what `place_names` may hide, of the others a sliver, or what there was.)
        let hides = |r: Rect2, p: Rect2| overlap(r, p) / (p.size.x * p.size.y);
        let was: Vec<f32> = zones
            .iter()
            .map(|z| hides(tags[i].rect, z.2).max(if z.0 == *id { MAX_HIDDEN } else { 0.05 }))
            .collect();
        let fits = |r: Rect2| {
            within(r, area)
                && touches(r, *plate)
                && tags
                    .iter()
                    .enumerate()
                    .all(|(k, t)| k == i || overlap(r, t.rect) == 0.0)
                && covered(r) <= before
                && zones.iter().zip(&was).all(|(z, was)| hides(r, z.2) <= *was)
        };
        let old = tags[i].rect.center();
        let found = (1..=most).rev().find_map(|n| {
            let forms = [Some(name.clone()), two_lines(name)];
            forms.into_iter().flatten().find_map(|text| {
                let s = size(&text, n);
                let at = |dx: i32, dy: i32| {
                    let off = Vector2::new(dx as f32 * 2.0, dy as f32 * 2.0);
                    Rect2::new((old - s / 2.0).round() + off, s)
                };
                (-6i32..=6)
                    .flat_map(|dy| (-12i32..=12).map(move |dx| (dx, dy)))
                    .filter(|(dx, dy)| fits(at(*dx, *dy)))
                    .min_by_key(|(dx, dy)| dx.abs() + dy.abs() * 2)
                    .map(|(dx, dy)| (at(dx, dy), text, n))
            })
        });
        if let Some((rect, text, n)) = found {
            let t = &mut tags[i];
            (t.rect, t.text, t.size) = (rect, text, n);
        }
    }
}

/// The levels to write on a chart, those nearest to one's own first: they are what one chooses by.
fn levels_of(
    world: &WorldDef,
    zones: &[(String, String, Rect2)],
    mine: u16,
) -> Vec<(String, String)> {
    let mut v: Vec<(u16, String, String)> = (zones.iter())
        .filter_map(|(id, _, _)| world.zone(id))
        .filter_map(|z| {
            Some((
                way::foes(z)?.abs_diff(mine),
                z.id.clone(),
                way::level(z, mine)?,
            ))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, id, text)| (id, text)).collect()
}

/// Places the level of a zone's foes (`texts`: zone, text) beside its name, else on its plate: never on a
/// name or another level, off the marks and other plates where there is a choice. In letters of size `most` if they
/// have the room, else smaller. Where a full chart has no room, the last of `texts` go without.
fn place_levels(
    texts: &[(String, String)],
    tags: &[Tag],
    zones: &[(String, String, Rect2)],
    marks: &[Rect2],
    area: Rect2,
    most: u8,
    size: &dyn Fn(&str, u8) -> Vector2,
) -> Vec<Tag> {
    let mut out: Vec<Tag> = Vec::new();
    for (id, text) in texts {
        let Some((_, _, plate)) = zones.iter().find(|z| z.0 == *id) else {
            continue;
        };
        let name = tags.iter().find(|t| t.zone == *id).map(|t| t.rect);
        let found = (0..=most).rev().find_map(|n| {
            let s = size(text, n);
            let mut at: Vec<(f32, Vector2)> = Vec::new();
            if let Some(r) = name {
                // (Right of it, as one reads; left; under and over it from the middle outwards.)
                let y = r.position.y;
                for dy in [0.0, r.size.y - s.y] {
                    at.push((0.0, Vector2::new(r.end().x, y + dy)));
                    at.push((4.0, Vector2::new(r.position.x - s.x, y + dy)));
                }
                let mid = (r.center().x - s.x / 2.0).round();
                let reach = ((r.size.x - s.x) / 4.0).max(0.0) as i32;
                for dx in -reach..=reach {
                    let x = mid + 2.0 * dx as f32;
                    let far = dx.abs() as f32 * 0.2;
                    at.push((6.0 + far, Vector2::new(x, r.end().y)));
                    at.push((7.0 + far, Vector2::new(x, y - s.y)));
                }
            }
            // (On the plate, or so close to it that the eye joins them.)
            let home = (plate.center() - s / 2.0).round();
            let far = ((plate.size + s) / 2.0 + Vector2::ONE * LEVEL_ADRIFT) / 2.0;
            for y in -(far.y as i32)..=(far.y as i32) {
                for x in -(far.x as i32)..=(far.x as i32) {
                    let off = Vector2::new(x as f32 * 2.0, y as f32 * 2.0);
                    let on = within(Rect2::new(home + off, s), plate.grow(2.0));
                    let away = if on {
                        0.0
                    } else {
                        (off.x.abs() + off.y.abs()) * 0.3
                    };
                    at.push((8.0 + away, home + off));
                }
            }
            at.into_iter()
                .map(|(cost, p)| (cost, Rect2::new(p, s)))
                .filter(|(_, r)| {
                    within(*r, area) && tags.iter().chain(&out).all(|t| overlap(*r, t.rect) == 0.0)
                })
                .map(|(cost, r)| {
                    let on_marks: f32 = marks.iter().map(|m| overlap(r, *m)).sum();
                    let others = zones.iter().filter(|z| z.0 != *id);
                    let on_others: f32 = others.map(|z| overlap(r, z.2)).sum();
                    (cost + on_marks * 10.0 + on_others * 0.3, r)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                // (Larger letters only where they hide nothing.)
                .filter(|(cost, _)| n == 0 || *cost < 20.0)
                .map(|(_, rect)| Tag {
                    zone: id.clone(),
                    text: text.clone(),
                    rect,
                    size: n,
                })
        });
        out.extend(found);
    }
    out
}

/// The order to place names in: the zone we are in, then the smallest plates (they have the
/// least room).
fn by_need(zones: &mut [(String, String, Rect2)], current: &str) {
    zones.sort_by_key(|(id, _, p)| (id != current, (p.size.x * p.size.y) as i32));
}

/// `rows` cut to `room` lines: the last one says how many are left out.
fn cap_rows(mut rows: Vec<String>, room: usize) -> Vec<String> {
    if rows.len() > room && room > 0 {
        let more = rows.len() - (room - 1);
        rows.truncate(room - 1);
        rows.push(format!("+{more} more"));
    }
    rows.truncate(room);
    rows
}

/// `text` cut to `width` with "..".
fn fit(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> String {
    if measure(text) <= width {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.pop().is_some() {
        let t = format!("{}..", chars.iter().collect::<String>().trim_end());
        if measure(&t) <= width {
            return t;
        }
    }
    String::new()
}

// ---------------------------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------------------------

/// Text measures of the map's font (labels outside the tree can't tell their size yet).
struct Type(Option<Gd<Font>>, Option<i32>);

impl Type {
    fn new() -> Self {
        Self(theme::ui_theme().get_default_font(), None)
    }

    /// The font of the zone names at size `n` (`theme::map_size`).
    fn name(n: u8) -> Self {
        let (font, px) = theme::map_font(n);
        Self(font, Some(px))
    }

    fn size(&self, text: &str, font_size: i32) -> Vector2 {
        let font_size = self.1.unwrap_or_else(|| theme::font_px(font_size));
        let Some(f) = &self.0 else {
            // No font (missing assets): the fallback is about this wide.
            return Vector2::new(
                text.len() as f32 * font_size as f32 * 0.75,
                font_size as f32,
            );
        };
        let mut s = Vector2::ZERO;
        for l in text.lines() {
            let w = f.get_string_size_ex(l).font_size(font_size).done().x;
            s.x = s.x.max(w);
            s.y += f.get_height_ex().font_size(font_size).done();
        }
        s.ceil()
    }

    fn width(&self, text: &str) -> f32 {
        self.size(text, theme::FONT_SMALL).x
    }

    /// Size of a name's strip.
    fn tag(&self, text: &str) -> Vector2 {
        self.size(text, theme::FONT_SMALL) + Vector2::new(6.0, 3.0)
    }
}

/// A plain full-view holder: pieces under it keep their place at every UI scale.
fn holder(name: &str) -> Gd<Control> {
    let mut c = Control::new_alloc();
    c.set_name(name);
    c.set_anchors_preset(LayoutPreset::FULL_RECT);
    c.set_mouse_filter(MouseFilter::IGNORE);
    c
}

fn rect(r: Rect2, c: Color) -> Gd<ColorRect> {
    let mut n = ColorRect::new_alloc();
    n.set_position(r.position);
    n.set_size(r.size);
    n.set_color(c);
    n.set_mouse_filter(MouseFilter::IGNORE);
    n
}

/// Nine-slice piece of the map art, its edges and centre repeated.
fn patch(art: &str, r: Rect2, margin: i32) -> Option<Gd<NinePatchRect>> {
    let tex = theme::texture(&format!("{ART}{art}.png"))?;
    let mut n = NinePatchRect::new_alloc();
    n.set_texture(&tex);
    for side in [Side4::LEFT, Side4::TOP, Side4::RIGHT, Side4::BOTTOM] {
        n.set_patch_margin(side, margin);
    }
    n.set_h_axis_stretch_mode(AxisStretchMode::TILE);
    n.set_v_axis_stretch_mode(AxisStretchMode::TILE);
    n.set_position(r.position);
    n.set_size(r.size);
    n.set_mouse_filter(MouseFilter::IGNORE);
    Some(n)
}

type Side4 = godot::builtin::Side;

fn label(text: &str, r: Rect2, font_size: i32, c: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.add_theme_font_size_override("font_size", font_size);
    l.add_theme_color_override("font_color", c);
    l.add_theme_constant_override("line_spacing", 0);
    l.set_text(text);
    l.set_vertical_alignment(VerticalAlignment::CENTER);
    l.set_mouse_filter(MouseFilter::IGNORE);
    // Offsets, not `set_size`: outside the tree a label has no theme yet, and `set_size` would
    // keep it at least as tall as the engine's own, much larger font.
    l.set_offset(Side4::LEFT, r.position.x);
    l.set_offset(Side4::TOP, r.position.y);
    l.set_offset(Side4::RIGHT, r.end().x);
    l.set_offset(Side4::BOTTOM, r.end().y);
    l
}

fn mark_sprite(m: Mark, at: Vector2) -> Option<Gd<TextureRect>> {
    let tex = theme::atlas_cell(
        &format!("{ART}marks.png"),
        Vector2::ONE * MARK_CELL,
        m as i32,
    )?;
    let mut t = TextureRect::new_alloc();
    t.set_texture(&tex);
    t.set_position(at - MARK_AT);
    t.set_mouse_filter(MouseFilter::IGNORE);
    Some(t)
}

fn add_mark(marks: &mut Gd<Control>, m: Mark, at: Vector2) {
    if let Some(s) = mark_sprite(m, at) {
        marks.add_child(&s);
    }
}

/// A plate (or, with high contrast, a black box with a bright rim).
fn draw_plate(parent: &mut Gd<Control>, z: &ZoneDef, r: Rect2, here: bool) {
    if prefs::high_contrast() {
        let (rim, w) = if here {
            (theme::COL_ACCENT, 2.0)
        } else {
            (theme::HC_DIM, 1.0)
        };
        parent.add_child(&rect(r.grow(w - 1.0), rim));
        parent.add_child(&rect(r.grow(-1.0), HC_GROUND));
        return;
    }
    match patch(biome_art(z.biome), r, PLATE_MARGIN) {
        Some(p) => parent.add_child(&p),
        None => parent.add_child(&rect(r, theme::COL_RAISED)),
    }
    if here && let Some(p) = patch("here", r.grow(2.0), HERE_MARGIN) {
        parent.add_child(&p);
    }
}

/// The strip of a zone name.
fn draw_tag(parent: &mut Gd<Control>, t: &Tag, here: bool) {
    let c = if here {
        theme::COL_ACCENT
    } else {
        theme::text()
    };
    draw_strip(parent, t, if here { "tag_here" } else { "tag" }, c);
}

/// The level of a zone's foes: red and with its "!" far above one.
fn draw_level(parent: &mut Gd<Control>, t: &Tag) {
    let c = if t.text.ends_with('!') {
        theme::bad()
    } else {
        theme::dim()
    };
    draw_strip(parent, t, "tag", c);
}

fn draw_strip(parent: &mut Gd<Control>, t: &Tag, art: &str, c: Color) {
    let size = t.size;
    let mut l = label(&t.text, t.rect, theme::FONT_SMALL, c);
    l.set_theme_type_variation(theme::map_type(size));
    if size > 0 {
        // (The type has the size of its own font.)
        l.remove_theme_font_size_override("font_size");
    }
    l.set_horizontal_alignment(HorizontalAlignment::CENTER);
    if !prefs::high_contrast()
        && let Some(mut sb) = theme::nine_slice_margins(&format!("{ART}{art}.png"), [2.0; 4])
    {
        sb.set_content_margin_all(1.0);
        l.add_theme_stylebox_override("normal", &sb);
    }
    parent.add_child(&l);
}

/// Exits: passages between known zones, dark stubs where nobody has been. Returns the openings
/// to draw over the plates' rims.
fn draw_exits(
    parent: &mut Gd<Control>,
    world: &WorldDef,
    chart: &Chart,
    shown: &[&ZoneDef],
) -> Vec<(Rect2, Color)> {
    let mut mouths = Vec::new();
    let mut edges = Vec::new();
    let mut floors = Vec::new();
    for z in shown {
        for e in &z.exits {
            let a = chart.mouth(z, e.side, &e.cells);
            let out = outward(e.side);
            let target = shown.iter().find(|t| t.id == e.target_zone);
            let Some(t) = target else {
                if world.zone(&e.target_zone).is_none() {
                    continue;
                }
                mouths.push((run(a - out * 3.0, a, PASSAGE), COL_STUB[0]));
                let mut from = a;
                for (len, half, c) in [
                    (4.0, PASSAGE, COL_STUB[0]),
                    (3.0, PASSAGE, COL_STUB[1]),
                    (2.0, 1.0, COL_STUB[2]),
                ] {
                    // `run` widens both ways: keep the pieces apart along the passage.
                    let r = run(from + out * half, from + out * (len - half + 1.0), half);
                    edges.push(r.grow(1.0));
                    floors.push((r, c));
                    from += out * (len + 2.0);
                }
                continue;
            };
            mouths.push((run(a - out * 2.0, a, PASSAGE), COL_PASSAGE));
            // Both ends name each other: draw the passage once.
            if (&z.id, e.digit) > (&t.id, e.target_exit) {
                continue;
            }
            let Some(te) = t.exit(e.target_exit) else {
                continue;
            };
            let b = chart.mouth(t, te.side, &te.cells);
            let others: Vec<Rect2> = shown
                .iter()
                .filter(|o| o.id != z.id && o.id != t.id)
                .map(|o| chart.plate(o))
                .collect();
            for (p, q) in passage(a, b, e.side, &others) {
                let r = run(p, q, PASSAGE);
                for o in &others {
                    mouths.extend(dashes(p, q, *o).into_iter().map(|d| (d, COL_PASSAGE)));
                }
                edges.push(r.grow(1.0));
                floors.push((r, COL_PASSAGE));
            }
        }
    }
    let hc = prefs::high_contrast();
    let ink = if hc { HC_GROUND } else { theme::COL_INK };
    let bright = |c: Color| if hc { theme::HC_DIM } else { c };
    for r in edges {
        parent.add_child(&rect(r, ink));
    }
    for (r, c) in floors {
        parent.add_child(&rect(r, bright(c)));
    }
    mouths.into_iter().map(|(r, c)| (r, bright(c))).collect()
}

/// A thin line from a name that found no room on its plate to that plate.
fn draw_leader(parent: &mut Gd<Control>, tag: Rect2, plate: Rect2) {
    if touches(tag, plate) {
        return;
    }
    let from = tag.center().round();
    let to = plate.center().round();
    let knee = Vector2::new(to.x, from.y);
    parent.add_child(&rect(run(from, knee, 0.5), COL_LEADER));
    parent.add_child(&rect(run(knee, to, 0.5), COL_LEADER));
    parent.add_child(&rect(run(to, to, 1.5), COL_LEADER));
}

/// A legend box (the kit's inset, like every box inside a window).
fn draw_box(parent: &mut Gd<Control>, r: Rect2) {
    let mut p = Panel::new_alloc();
    p.set_theme_type_variation("InsetPanel");
    p.set_position(r.position);
    p.set_size(r.size);
    p.set_mouse_filter(MouseFilter::IGNORE);
    parent.add_child(&p);
}

/// The symbols with their words, in a grid.
fn draw_symbols(parent: &mut Gd<Control>, x: f32, y: f32, width: f32) {
    let col = (width / LEGEND_COLS as f32).floor();
    for (i, m) in Mark::ALL.into_iter().enumerate() {
        let at = Vector2::new(
            x + (i % LEGEND_COLS) as f32 * col,
            y + (i / LEGEND_COLS) as f32 * LEGEND_ROW,
        );
        // The marked place is not the middle of the symbol: centre what is drawn.
        let mid = m.rect(Vector2::ZERO).center().floor();
        add_mark(
            parent,
            m,
            at + Vector2::new(7.0, LEGEND_ROW / 2.0 + 1.0).floor() - mid,
        );
        parent.add_child(&label(
            m.word(),
            Rect2::new(
                at + Vector2::new(18.0, 0.0),
                Vector2::new(col - 20.0, LEGEND_ROW),
            ),
            theme::FONT_SMALL,
            theme::dim(),
        ));
    }
    draw_level_word(parent, x, y, width);
}

/// What the number beside a name is: the last place of the symbols' grid.
fn draw_level_word(parent: &mut Gd<Control>, x: f32, y: f32, width: f32) {
    let col = (width / LEGEND_COLS as f32).floor();
    let i = Mark::ALL.len();
    let at = Vector2::new(
        x + (i % LEGEND_COLS) as f32 * col,
        y + (i / LEGEND_COLS) as f32 * LEGEND_ROW,
    );
    for (text, dx, w, c) in [
        ("14", 1.0, 16.0, theme::dim()),
        ("Foes' level", 18.0, col - 18.0, theme::dim()),
    ] {
        let r = Rect2::new(at + Vector2::new(dx, 0.0), Vector2::new(w, LEGEND_ROW));
        parent.add_child(&label(text, r, theme::FONT_SMALL, c));
    }
}

/// A list under the symbols, one line each, that never leaves `r`.
fn draw_list(parent: &mut Gd<Control>, r: Rect2, rows: Vec<String>, mark: Mark, c: Color) {
    let ty = Type::new();
    let total = rows.len();
    let rows = cap_rows(rows, (r.size.y / LIST_ROW).max(0.0) as usize);
    for (i, text) in rows.iter().enumerate() {
        let y = r.position.y + i as f32 * LIST_ROW;
        // The last line of a cut list is not an entry.
        if rows.len() == total || i + 1 < rows.len() {
            let mid = mark.rect(Vector2::ZERO).center().floor();
            let at = Vector2::new(r.position.x + 7.0, y + LIST_ROW / 2.0 + 1.0);
            add_mark(parent, mark, at - mid);
        }
        let w = r.size.x - 18.0;
        parent.add_child(&label(
            &fit(text, w, &|t| ty.width(t)),
            Rect2::new(
                Vector2::new(r.position.x + 18.0, y),
                Vector2::new(w, LIST_ROW),
            ),
            theme::FONT_SMALL,
            c,
        ));
    }
}

/// The box of the symbols, quests and keys on the full-screen map.
fn legend_box() -> Rect2 {
    let y = AREA.end().y + BAND_GAP;
    Rect2::new(
        Vector2::new(LEGEND_X, y),
        Vector2::new(AREA.end().x - LEGEND_X, BAND_END - y),
    )
}

/// The line of key hints at the bottom of [`legend_box`].
fn hint_row(root: &mut Gd<Control>, end: bool) -> Gd<HBoxContainer> {
    let b = legend_box();
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", 3);
    h.set_position(Vector2::new(b.position.x + PAD, b.end().y - HINT_H - 3.0));
    h.set_size(Vector2::new(b.size.x - 2.0 * PAD, HINT_H));
    if end {
        h.set_alignment(godot::classes::box_container::AlignmentMode::END);
    }
    h.set_mouse_filter(MouseFilter::IGNORE);
    let mut hold = holder("Keys");
    hold.add_child(&h);
    root.add_child(&hold);
    h
}

fn hint_text(h: &mut Gd<HBoxContainer>, text: &str) {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", theme::dim());
    h.add_child(&l);
}

/// Adds "[key] text" to the key hints of a map built by [`build`].
pub fn add_hint(root: &mut Gd<Control>, action: &str, text: &str) {
    let mut h = hint_row(root, false);
    h.add_child(&glyphs::action_glyph(action));
    hint_text(&mut h, text);
}

/// Builds the full-screen map control. `waypoints`: lit waypoints to mark (zone id, selected
/// as the fast-travel destination). `mine`: one's own Combat level.
pub fn build(
    world: &WorldDef,
    discovered: &BTreeSet<String>,
    current: &str,
    me: V2,
    mine: u16,
    party: &[MapMember],
    waypoints: &[(String, bool)],
) -> Gd<Control> {
    build_in(
        world, discovered, current, me, mine, party, waypoints, AREA, true,
    )
}

/// [`build`] drawing the map into `area` (the Party window keeps the right side for its list);
/// `footer`: the full-screen legend with the keys that close it. Without it the legend is the
/// symbols alone, as wide as `area`.
#[allow(clippy::too_many_arguments)]
pub fn build_in(
    world: &WorldDef,
    discovered: &BTreeSet<String>,
    current: &str,
    me: V2,
    mine: u16,
    party: &[MapMember],
    waypoints: &[(String, bool)],
    area: Rect2,
    footer: bool,
) -> Gd<Control> {
    let hc = prefs::high_contrast();
    let ty = Type::new();
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    theme::apply(&mut root);
    let view = Rect2::new(Vector2::ZERO, VIEW);
    let ground = if hc { HC_GROUND } else { theme::COL_WELL };
    root.add_child(&rect(view, ground));
    let mut sheet = holder("Chart");
    draw_surface(&mut sheet, area, footer && party.is_empty());

    let chart = Chart::new(world, area);
    let shown: Vec<&ZoneDef> = world
        .zones
        .values()
        .filter(|z| crate::logic::world::on_map(&z.id))
        .filter(|z| discovered.contains(&z.id) || z.id == current)
        .collect();
    let mouths = draw_exits(&mut sheet, world, &chart, &shown);
    for z in shown.iter().filter(|z| z.id != current) {
        draw_plate(&mut sheet, z, chart.plate(z), false);
    }
    // The zone we are in last: its ring lies over its neighbours.
    if let Some(z) = shown.iter().find(|z| z.id == current) {
        draw_plate(&mut sheet, z, chart.plate(z), true);
    }
    for (r, c) in mouths {
        sheet.add_child(&rect(r, c));
    }

    // Marks first (names keep clear of them), drawn on top.
    let mut marks = holder("Marks");
    let mut taken: Vec<Rect2> = Vec::new();
    let mut put = |m: Mark, zone: &ZoneDef, want: Vector2| {
        let at = free_spot(m, want, chart.plate(zone), &taken);
        taken.push(m.rect(at));
        add_mark(&mut marks, m, at);
    };
    let me_at = world.zone(current).map(|z| (z, chart.place(z, me)));
    if let Some((z, at)) = me_at {
        put(Mark::You, z, at);
    }
    let chosen: BTreeSet<&str> = waypoints
        .iter()
        .filter(|w| w.1)
        .map(|w| w.0.as_str())
        .collect();
    let mut done = BTreeSet::new();
    for (id, _) in waypoints {
        let Some(z) = world.zone(id) else { continue };
        let Some(wp) = z.waypoint() else { continue };
        // The Party window lists its destination twice (lit and chosen).
        if done.insert(id.as_str()) {
            let m = if chosen.contains(id.as_str()) {
                Mark::Chosen
            } else {
                Mark::Waypoint
            };
            put(m, z, chart.place(z, wp.feet()));
        }
    }
    let mut rows = Vec::new();
    for m in party {
        let Some(z) = world.zone(&m.zone) else {
            continue;
        };
        // Exact place in our zone, the middle of the floor elsewhere.
        let at = m.pos.map_or_else(
            || {
                let p = chart.plate(z);
                Vector2::new(p.center().x.round(), p.end().y - 4.0)
            },
            |p| chart.place(z, p),
        );
        put(Mark::Party, z, at);
        rows.push(format!("{}  -  {}", m.name, z.name));
    }

    let mut order: Vec<(String, String, Rect2)> = shown
        .iter()
        .map(|z| (z.id.clone(), z.name.clone(), chart.plate(z)))
        .collect();
    by_need(&mut order, current);
    // The largest letters with which every name still finds its place by its zone; then whichever
    // names have the room larger ones.
    let most = theme::map_size();
    let types: Vec<Type> = (0..=most).map(Type::name).collect();
    let mut all = most;
    let mut tags = loop {
        let mut tags = place_names(&order, &taken, area, &|t| types[usize::from(all)].tag(t));
        if all == 0 || names_hold(&tags, &order) {
            tags.iter_mut().for_each(|t| t.size = all);
            break tags;
        }
        all -= 1;
    };
    if all < most {
        // (One step at most: names of three sizes make a restless chart.)
        let most = all + 1;
        let size = |t: &str, n: u8| types[usize::from(n)].tag(t);
        grow_names(&mut tags, &order, &taken, area, most, &size);
    }
    let mut names = holder("Names");
    for t in &tags {
        if let Some(z) = order.iter().find(|z| z.0 == t.zone) {
            draw_leader(&mut sheet, t.rect, z.2);
        }
        draw_tag(&mut names, t, t.zone == current);
    }
    let levels = levels_of(world, &order, mine);
    let size = |t: &str, n: u8| types[usize::from(n)].tag(t);
    for l in place_levels(&levels, &tags, &order, &taken, area, most, &size) {
        draw_level(&mut names, &l);
    }
    sheet.add_child(&names);
    sheet.add_child(&marks);

    // The legend band.
    let band_y = area.end().y + BAND_GAP;
    if footer {
        let b = legend_box();
        draw_box(&mut sheet, b);
        draw_symbols(
            &mut sheet,
            b.position.x + PAD,
            b.position.y + PAD - 1.0,
            b.size.x - 2.0 * PAD,
        );
        if !rows.is_empty() {
            let b = Rect2::new(
                Vector2::new(area.position.x, band_y),
                Vector2::new(LEGEND_X - 6.0 - area.position.x, BAND_END - band_y),
            );
            draw_box(&mut sheet, b);
            draw_list(&mut sheet, b.grow(-PAD), rows, Mark::Party, theme::COL_CHAT);
        }
    } else {
        let b = Rect2::new(
            Vector2::new(area.position.x, band_y),
            Vector2::new(area.size.x, BAND_END - band_y),
        );
        draw_box(&mut sheet, b);
        // Who is where stands in the member list beside the chart.
        let r = b.grow(-PAD);
        draw_symbols(&mut sheet, r.position.x, r.position.y - 1.0, r.size.x);
    }
    let title = world.zone(current).map_or_else(
        || "World map".to_owned(),
        |z| format!("World map  -  {}", z.name),
    );
    draw_title(&mut sheet, &title, &ty, footer, area);
    root.add_child(&sheet);
    root
}

/// How to close the map (not when it is the backdrop of the waypoint menu, which has its own
/// keys): the current bindings, since the map key is rebindable.
pub fn add_close_hint(root: &mut Gd<Control>) {
    let mut h = hint_row(root, true);
    h.add_child(&glyphs::action_glyph("world_map"));
    hint_text(&mut h, "/");
    h.add_child(&glyphs::glyph(match prefs::prompt_device() {
        Device::Keyboard => Bind::key(keys::ESCAPE),
        Device::Gamepad => Bind::button(pad::B),
    }));
    hint_text(&mut h, "close");
}

/// The board, the neatline around the view and the compass rose: in the free half of the legend
/// band (`low_compass`) or in the chart's top left corner.
fn draw_surface(sheet: &mut Gd<Control>, area: Rect2, low_compass: bool) {
    let view = Rect2::new(Vector2::ZERO, VIEW);
    if prefs::high_contrast() {
        for r in [
            run(Vector2::ZERO, Vector2::new(VIEW.x, 0.0), 1.0),
            run(Vector2::new(0.0, VIEW.y), VIEW, 1.0),
            run(Vector2::ZERO, Vector2::new(0.0, VIEW.y), 1.0),
            run(Vector2::new(VIEW.x, 0.0), VIEW, 1.0),
        ] {
            sheet.add_child(&rect(r, theme::HC_DIM));
        }
        return;
    }
    if let Some(tex) = theme::texture(&format!("{ART}board.png")) {
        let mut t = TextureRect::new_alloc();
        t.set_texture(&tex);
        t.set_stretch_mode(godot::classes::texture_rect::StretchMode::TILE);
        t.set_size(VIEW);
        t.set_mouse_filter(MouseFilter::IGNORE);
        sheet.add_child(&t);
    }
    if let Some(tex) = theme::texture(&format!("{ART}compass.png")) {
        let mut t = TextureRect::new_alloc();
        t.set_texture(&tex);
        t.set_position(if low_compass {
            Vector2::new(26.0, area.end().y + 28.0)
        } else {
            area.position + Vector2::new(24.0, 12.0)
        });
        t.set_mouse_filter(MouseFilter::IGNORE);
        sheet.add_child(&t);
    }
    if let Some(p) = patch("frame", view, FRAME_MARGIN) {
        sheet.add_child(&p);
    }
}

fn draw_title(sheet: &mut Gd<Control>, text: &str, ty: &Type, centred: bool, area: Rect2) {
    let w =
        (ty.size(text, theme::FONT_TITLE).x + 2.0 * TITLE_MARGIN as f32 + 8.0).min(VIEW.x - 24.0);
    let x = if centred {
        ((VIEW.x - w) / 2.0).round()
    } else {
        area.position.x
    };
    let r = Rect2::new(Vector2::new(x, 5.0), Vector2::new(w, TITLE_H));
    if !prefs::high_contrast()
        && let Some(p) = patch("title", r, TITLE_MARGIN)
    {
        sheet.add_child(&p);
    }
    let mut l = label(text, r, theme::FONT_TITLE, theme::COL_ACCENT);
    l.set_theme_type_variation("TitleLabel");
    l.set_horizontal_alignment(HorizontalAlignment::CENTER);
    sheet.add_child(&l);
}

/// What is on the chart already: names and marks, for later marks to keep clear of.
fn taken_on(root: &Gd<Control>) -> Vec<Rect2> {
    let mut taken: Vec<Rect2> = Vec::new();
    if let Some(names) = root.try_get_node_as::<Control>("Chart/Names") {
        for n in names.get_children().iter_shared() {
            if let Ok(c) = n.try_cast::<Control>() {
                let at = Vector2::new(c.get_offset(Side4::LEFT), c.get_offset(Side4::TOP));
                let end = Vector2::new(c.get_offset(Side4::RIGHT), c.get_offset(Side4::BOTTOM));
                taken.push(Rect2::new(at, end - at));
            }
        }
    }
    for layer in ["Chart/Marks", "Minis"] {
        let Some(m) = root.try_get_node_as::<Control>(layer) else {
            continue;
        };
        for n in m.get_children().iter_shared() {
            if let Ok(c) = n.try_cast::<Control>() {
                taken.push(Rect2::new(c.get_position(), Vector2::ONE * MARK_CELL).grow(-3.0));
            }
        }
    }
    taken
}

/// A lamp of one's own, or a dead post one has seen, for the map.
pub struct LampMark {
    pub zone: String,
    pub pos: V2,
    pub burns: bool,
    /// What the pointer says.
    pub tip: String,
}

/// The lamps, each about where it stands. Before [`add_mini_marks`] and [`add_quest_marks`], which keep clear of them.
pub fn add_lamp_marks(root: &mut Gd<Control>, world: &WorldDef, lamps: &[LampMark]) {
    let chart = Chart::new(world, AREA);
    let mut taken = taken_on(root);
    let mut layer = holder("Lamps");
    for l in lamps {
        let Some(z) = world.zone(&l.zone) else {
            continue;
        };
        let mark = if l.burns { Mark::Lamp } else { Mark::DeadLamp };
        let at = free_spot(mark, chart.place(z, l.pos).round(), chart.plate(z), &taken);
        taken.push(mark.rect(at));
        if let Some(mut s) = mark_sprite(mark, at) {
            s.set_mouse_filter(MouseFilter::PASS);
            s.set_tooltip_text(&l.tip);
            layer.add_child(&s);
        }
    }
    root.add_child(&layer);
}

/// A mini-boss somebody has met, for the map.
pub struct MiniMark {
    pub name: String,
    pub zone: String,
    pub pos: V2,
    /// Beaten by this character.
    pub beaten: bool,
}

/// The first line of the list under the symbols, `row` lines down.
fn legend_list(row: usize) -> Rect2 {
    let b = legend_box();
    let y = b.position.y + PAD - 1.0
        + Mark::ALL.len().div_ceil(LEGEND_COLS) as f32 * LEGEND_ROW
        + row as f32 * LIST_ROW;
    Rect2::new(
        Vector2::new(b.position.x + PAD, y),
        Vector2::new(b.size.x - 2.0 * PAD, b.end().y - HINT_H - 4.0 - y),
    )
}

/// The mini-bosses met, each about where it lives in its zone (its name under the pointer). Before
/// [`add_quest_marks`], which keeps clear of them. `named`: this one is ringed and has the first line
/// of the legend's list, for those without a pointer; `step`: Left / Right names the next (the caller
/// builds the map anew).
pub fn add_mini_marks(
    root: &mut Gd<Control>,
    world: &WorldDef,
    minis: &[MiniMark],
    named: Option<usize>,
    step: bool,
) {
    let chart = Chart::new(world, AREA);
    let mut taken = taken_on(root);
    let mut layer = holder("Minis");
    for (i, m) in minis.iter().enumerate() {
        let Some(z) = world.zone(&m.zone) else {
            continue;
        };
        let mark = if m.beaten { Mark::MiniDone } else { Mark::Mini };
        let at = free_spot(mark, chart.place(z, m.pos).round(), chart.plate(z), &taken);
        taken.push(mark.rect(at));
        if let Some(mut s) = mark_sprite(mark, at) {
            s.set_mouse_filter(MouseFilter::PASS);
            let done = if m.beaten { " (beaten)" } else { "" };
            s.set_tooltip_text(&format!("{}{done}", m.name));
            layer.add_child(&s);
        }
        if named == Some(i) {
            let r = mark.rect(at).grow(1.0);
            let (w, h) = (r.size.x, r.size.y);
            for (x, y, w, h) in [
                (0.0, 0.0, w, 1.0),
                (0.0, h - 1.0, w, 1.0),
                (0.0, 0.0, 1.0, h),
                (w - 1.0, 0.0, 1.0, h),
            ] {
                let side = Rect2::new(r.position + Vector2::new(x, y), Vector2::new(w, h));
                layer.add_child(&rect(side, theme::COL_ACCENT));
            }
        }
    }
    root.add_child(&layer);
    let first = named.and_then(|i| minis.get(i).map(|m| (i, m)));
    if first.is_none() && !(step && !minis.is_empty()) {
        return;
    }
    // Its line; the quests' list goes under it.
    let (mark, text) = match first {
        Some((i, m)) => {
            let zone = world.zone(&m.zone).map_or("", |z| z.name.as_str());
            let done = if m.beaten { " (beaten)" } else { "" };
            let text = format!("{}{done}, {zone}", m.name);
            let mark = if m.beaten { Mark::MiniDone } else { Mark::Mini };
            let more = step && minis.len() > 1;
            let n = minis.len();
            (
                mark,
                if more {
                    format!("< {}/{n} >  {text}", i + 1)
                } else {
                    text
                },
            )
        }
        None => (Mark::Mini, format!("< {} met >", minis.len())),
    };
    let mut line = holder("MiniLine");
    let mut r = legend_list(0);
    r.size.y = LIST_ROW;
    draw_list(&mut line, r, vec![text], mark, theme::text());
    root.add_child(&line);
}

/// Quest markers on a map built by [`build`]: a gold diamond on each zone an active quest
/// points at, and a legend line per zone (bottom right).
pub fn add_quest_marks(
    root: &mut Gd<Control>,
    world: &WorldDef,
    mine: u16,
    marks: &[(String, Vec<String>)],
) {
    let chart = Chart::new(world, AREA);
    // (The diamonds take the free places.)
    let mut taken = taken_on(root);
    let mut layer = holder("Quests");
    let mut rows = Vec::new();
    for (zone, names) in marks {
        let Some(z) = world.zone(zone) else { continue };
        let p = chart.plate(z);
        let want = Vector2::new(p.center().x, p.position.y + 7.0).round();
        let at = free_spot(Mark::Quest, want, p, &taken);
        taken.push(Mark::Quest.rect(at));
        add_mark(&mut layer, Mark::Quest, at);
        // (It may be a place one hasn't been to, with no name on the chart.)
        let place = way::on_chart(z, mine);
        rows.push(format!("{place}: {}", names.join(", ")));
    }
    let list = legend_list(usize::from(root.has_node("MiniLine")));
    draw_list(&mut layer, list, rows, Mark::Quest, theme::COL_ACCENT);
    root.add_child(&layer);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels() -> WorldDef {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")))
    }

    fn size(t: &str) -> Vector2 {
        let w = t.lines().map(|l| l.chars().count()).max().unwrap_or(0);
        Vector2::new(w as f32 * 6.0 + 6.0, t.lines().count() as f32 * 8.0 + 3.0)
    }

    /// Every zone of the game known, on the full map and in the Party window: every name is on
    /// the chart and none lies on another.
    #[test]
    fn every_name_has_its_own_place() {
        let w = levels();
        for area in [AREA, PARTY_AREA] {
            let chart = Chart::new(&w, area);
            let zones: Vec<_> = w
                .zones
                .values()
                .map(|z| (z.id.clone(), z.name.clone(), chart.plate(z)))
                .collect();
            let tags = place_names(&zones, &[], area, &size);
            assert_eq!(tags.len(), zones.len(), "a name was left out");
            for (i, a) in tags.iter().enumerate() {
                assert!(within(a.rect, area), "{a:?} leaves the chart");
                for b in &tags[i + 1..] {
                    assert!(overlap(a.rect, b.rect) == 0.0, "{a:?} on {b:?}");
                }
            }
            let again = place_names(&zones, &[], area, &size);
            assert!(tags.iter().zip(&again).all(|(a, b)| a.rect == b.rect));
        }
    }

    /// The world is laid out with room for its names (`map` lines of the level files): each one
    /// sits on or beside its own plate and leaves most of every other plate in sight.
    #[test]
    fn names_stay_with_their_zones() {
        let w = levels();
        for area in [AREA, PARTY_AREA] {
            let chart = Chart::new(&w, area);
            let mut zones: Vec<_> = w
                .zones
                .values()
                .map(|z| (z.id.clone(), z.name.clone(), chart.plate(z)))
                .collect();
            by_need(&mut zones, "hub");
            for t in place_names(&zones, &[], area, &size) {
                for (id, _, plate) in &zones {
                    if *id == t.zone {
                        assert!(touches(t.rect, *plate), "{t:?} is away from {plate:?}");
                        continue;
                    }
                    let hidden = overlap(t.rect, *plate) / (plate.size.x * plate.size.y);
                    assert!(hidden < 0.5, "{t:?} hides {hidden:.2} of {id} {plate:?}");
                }
            }
        }
    }

    /// The levels stand by their zones and on no name. On the full map every one has its place, whatever is known; on the
    /// narrow chart of the Party window too, until nearly the whole world is on it.
    #[test]
    fn levels_stand_by_their_zones() {
        let w = levels();
        for (area, most_missing) in [(AREA, 0), (PARTY_AREA, 20)] {
            let chart = Chart::new(&w, area);
            for (mine, known) in [(3, 14), (10, 24), (20, 32), (30, 44), (50, 99), (1, 99)] {
                let mut zones: Vec<_> = (w.zones.values())
                    .filter(|z| way::foes(z).is_none_or(|f| f <= known))
                    .map(|z| (z.id.clone(), z.name.clone(), chart.plate(z)))
                    .collect();
                by_need(&mut zones, "hub");
                let tags = place_names(&zones, &[], area, &size);
                let texts = levels_of(&w, &zones, mine);
                let larger = |t: &str, n: u8| size(t) * (1.0 + 0.25 * f32::from(n));
                let out = place_levels(&texts, &tags, &zones, &[], area, 2, &larger);
                let missing = texts.len() - out.len();
                let allowed = if known == 99 { most_missing } else { 0 };
                assert!(missing <= allowed, "{missing} of {} at {mine}", texts.len());
                for (i, l) in out.iter().enumerate() {
                    assert!(within(l.rect, area), "{l:?}");
                    for o in tags.iter().chain(&out[i + 1..]) {
                        assert!(overlap(l.rect, o.rect) == 0.0, "{l:?} on {o:?}");
                    }
                    let plate = zones.iter().find(|z| z.0 == l.zone).unwrap().2;
                    let name = tags.iter().find(|t| t.zone == l.zone).unwrap().rect;
                    let close = overlap(l.rect.grow(1.0), name) > 0.0
                        || overlap(l.rect.grow(LEVEL_ADRIFT + 2.0), plate) > 0.0;
                    assert!(close, "{l:?} is adrift");
                }
            }
        }
    }

    /// Larger letters where not all names have the room: many still get them, none is lost, and
    /// they keep to their zones and off each other.
    #[test]
    fn names_with_room_grow() {
        let w = levels();
        for (area, least) in [(AREA, 12), (PARTY_AREA, 3)] {
            let chart = Chart::new(&w, area);
            let mut zones: Vec<_> = w
                .zones
                .values()
                .map(|z| (z.id.clone(), z.name.clone(), chart.plate(z)))
                .collect();
            by_need(&mut zones, "hub");
            let mut tags = place_names(&zones, &[], area, &size);
            let n = tags.len();
            let held = names_hold(&tags, &zones);
            let larger = |t: &str, n: u8| size(t) * (1.0 + 0.25 * f32::from(n));
            grow_names(&mut tags, &zones, &[], area, 2, &larger);
            assert_eq!(tags.len(), n);
            assert_eq!(names_hold(&tags, &zones), held);
            for (i, a) in tags.iter().enumerate() {
                assert!(tags[..i].iter().all(|b| overlap(a.rect, b.rect) == 0.0));
            }
            let grown = tags.iter().filter(|t| t.size > 0).count();
            assert!(grown >= least, "only {grown} of {n} names grew");
        }
    }

    #[test]
    fn long_lists_are_capped() {
        let rows = |n: usize| (0..n).map(|i| i.to_string()).collect::<Vec<_>>();
        assert_eq!(cap_rows(rows(4), 4), rows(4));
        assert_eq!(cap_rows(rows(6), 4), ["0", "1", "2", "+3 more"]);
        assert!(cap_rows(rows(3), 0).is_empty());
        let w = |t: &str| t.chars().count() as f32;
        assert_eq!(fit("Lanternrest", 11.0, &w), "Lanternrest");
        assert_eq!(fit("Lanternrest", 6.0, &w), "Lant..");
    }

    #[test]
    fn marks_on_one_spot_are_spread_out() {
        let plate = Rect2::new(Vector2::ZERO, Vector2::new(70.0, 32.0));
        let mut taken: Vec<Rect2> = Vec::new();
        for _ in 0..6 {
            let at = free_spot(Mark::Party, Vector2::new(35.0, 28.0), plate, &taken);
            let r = Mark::Party.rect(at);
            assert!(taken.iter().all(|t| overlap(r, *t) == 0.0));
            taken.push(r);
        }
    }
}
