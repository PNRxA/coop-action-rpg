//! What `--contrast-shots` looks at: the things of a zone that must be easy to see, and as few views as
//! possible that show each of them once. Engine-free; the pictures are taken by `nodes/game/contrast.rs`.

use super::autotile::cell_hash;
use super::feel::{clamp_view, zone_view_limits};
use super::math::{Rect, V2};
use super::zone::{Cell, ObjKind, TILE, ZoneDef};

const VIEW: V2 = V2::new(640.0, 360.0);
/// Room kept between a subject and the edge of its view, where the zone goes on past it.
const ROOM: V2 = V2::new(28.0, 40.0);
/// A row of spikes is cut into pieces of at most this many.
const RUN: i32 = 8;
/// A thing placed for the test stands this far from everything else (px), at least and at most.
const APART: f32 = 44.0;
const REACH: f32 = 220.0;

/// Something to be seen, before its picture's box is known.
#[derive(Debug, Clone, PartialEq)]
pub struct Subject {
    pub kind: &'static str,
    pub name: String,
    /// Where it is (its first cell).
    pub cell: (i32, i32),
    /// The ids of the zone's objects it is made of; none: an exit, which is a hole and has no picture.
    pub ids: Vec<String>,
    /// Its cells (px).
    pub area: Rect,
}

fn cells(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect::new(
        x as f32 * TILE,
        y as f32 * TILE,
        w as f32 * TILE,
        h as f32 * TILE,
    )
}

/// The name of a kind of object in the report; `None`: scenery, or it has a list of its own (foes).
fn kind_of(k: &ObjKind) -> Option<(&'static str, String)> {
    let own = |k: &'static str| Some((k, String::new()));
    match k {
        ObjKind::Shrine => own("shrine"),
        ObjKind::Chest { .. } => own("chest"),
        ObjKind::Gate(_) => own("gate"),
        ObjKind::Lever => own("lever"),
        ObjKind::Pot => Some(("breakable", "pot".into())),
        ObjKind::Crate => Some(("breakable", "crate".into())),
        ObjKind::Spikes { ceiling } => {
            Some(("spikes", if *ceiling { "ceiling" } else { "" }.into()))
        }
        ObjKind::Platform { .. } => Some(("platform", "moving".into())),
        ObjKind::Crumble => Some(("platform", "crumbling".into())),
        ObjKind::Dust => Some(("platform", "dust".into())),
        ObjKind::Wakelamp { .. } => own("wakelamp"),
        ObjKind::Sign(_) => own("sign"),
        ObjKind::Merchant => Some(("npc", "merchant".into())),
        ObjKind::Npc(id) => Some(("npc", id.clone())),
        ObjKind::Station(s) => Some(("station", format!("{s:?}").to_lowercase())),
        ObjKind::Craft(id) => Some(("station", id.clone())),
        ObjKind::Waypoint => own("waypoint"),
        ObjKind::Vent { .. } => own("vent"),
        ObjKind::Node { kind, .. } => Some(("node", kind.clone())),
        _ => None,
    }
}

/// What stands in the zone by its file: objects (spikes side by side as one) and ways out.
pub fn standing(z: &ZoneDef) -> Vec<Subject> {
    let mut out: Vec<Subject> = Vec::new();
    let mut objects: Vec<_> = z
        .objects
        .iter()
        .filter_map(|o| Some((kind_of(&o.kind)?, o)))
        .collect();
    objects.sort_by_key(|(_, o)| (o.cell.1, o.cell.0));
    for ((kind, name), o) in objects {
        let (x, y) = o.cell;
        if kind == "spikes"
            && let Some(run) = out.iter_mut().rev().find(|s| {
                let n = s.ids.len() as i32;
                s.kind == kind && s.name == name && s.cell == (x - n, y) && n < RUN
            })
        {
            run.ids.push(o.id.clone());
            run.area.size.x += TILE;
            continue;
        }
        out.push(Subject {
            kind,
            name,
            cell: o.cell,
            ids: vec![o.id.clone()],
            area: cells(x, y, 1, 1),
        });
    }
    for e in &z.exits {
        let xs = || e.cells.iter().map(|c| c.0);
        let ys = || e.cells.iter().map(|c| c.1);
        let (Some(l), Some(r), Some(t), Some(b)) = (xs().min(), xs().max(), ys().min(), ys().max())
        else {
            continue;
        };
        out.push(Subject {
            kind: "exit",
            name: format!("{} to {}", e.digit, e.target_zone),
            cell: (l, t),
            ids: Vec::new(),
            area: cells(l, t, r - l + 1, b - t + 1),
        });
    }
    out
}

/// Up to `n` free places on floors (feet) for things put there for the test: apart from what is there
/// and from each other, but near enough to share its pictures.
pub fn free_places(z: &ZoneDef, taken: &[Rect], n: usize) -> Vec<V2> {
    let mut floor: Vec<(i32, i32)> = (3..z.height - 1)
        .flat_map(|y| (2..z.width - 2).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            z.solid(x, y + 1)
                && (x - 1..=x + 1)
                    .all(|c| (y - 2..=y).all(|r| z.cell(c, r) == Cell::Air && !z.hidden(c, r)))
        })
        .collect();
    floor.sort_by_key(|&(x, y)| cell_hash(z.seed ^ 0xC0A7, x, y));
    let gap = |r: &Rect, p: V2| (r.nearest(p) - p).length();
    let mut out: Vec<V2> = Vec::new();
    for (x, y) in floor {
        if out.len() == n {
            break;
        }
        let p = super::zone::cell_feet(x, y);
        let mid = p - V2::new(0.0, 14.0);
        let near = taken.iter().map(|r| gap(r, mid)).fold(f32::MAX, f32::min);
        if (APART..REACH).contains(&near) && out.iter().all(|o| (*o - p).length() >= APART) {
            out.push(p);
        }
    }
    out
}

/// Whether a fight has come far enough for its picture, `secs` after the boss began to attack: something flies
/// and something is marked, or after a while whatever there is.
pub fn enough(secs: f32, shots: usize, marks: usize, winds_up: bool) -> bool {
    let all = shots + marks + usize::from(winds_up);
    match secs {
        ..=1.0 => false,
        ..=8.0 => shots > 0 && marks > 0,
        ..=14.0 => all > 1,
        ..=20.0 => all > 0,
        _ => true,
    }
}

/// A view: its middle, and which of the boxes it is for.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub at: V2,
    pub boxes: Vec<usize>,
}

/// The part of a box that any view has room for, and that lies in the zone.
pub fn viewable(b: Rect, size: V2) -> Rect {
    let axis = |p: f32, w: f32, end: f32, most: f32| {
        let (a, z) = (p.clamp(0.0, end), (p + w).clamp(0.0, end));
        let w = (z - a).min(most);
        ((a + z - w) / 2.0, w)
    };
    let (x, w) = axis(b.pos.x, b.size.x, size.x, VIEW.x - 2.0 * ROOM.x - 2.0);
    let (y, h) = axis(b.pos.y, b.size.y, size.y, VIEW.y - 2.0 * ROOM.y - 2.0);
    Rect::new(x, y, w, h)
}

/// Few views that show every box ([`viewable`]) whole with some room round it, inside a zone of `size` (greedy: again
/// and again the view that shows most of those left; of equal ones, that which has them nearest its middle).
pub fn views(boxes: &[Rect], size: V2) -> Vec<Shown> {
    let limits = zone_view_limits(size.x, size.y);
    let fits = |at: V2, b: &Rect| {
        let axis = |at: f32, lo: f32, hi: f32, p: f32, w: f32, view: f32, room: f32| {
            let (l, r) = (at - view / 2.0, at + view / 2.0);
            // (At the zone's end there is no more room to be had.)
            let a = if l <= lo { 0.0 } else { room };
            let z = if r >= hi { 0.0 } else { room };
            p >= l + a - 0.5 && p + w <= r - z + 0.5
        };
        axis(
            at.x, limits[0], limits[2], b.pos.x, b.size.x, VIEW.x, ROOM.x,
        ) && axis(
            at.y, limits[1], limits[3], b.pos.y, b.size.y, VIEW.y, ROOM.y,
        )
    };
    // Every box at the left or right edge or in the middle, with every box at the top, the bottom or the middle.
    let along = |p: f32, w: f32, view: f32, room: f32| {
        let half = view / 2.0;
        [p - room + half, p + w + room - half, p + w / 2.0]
    };
    let mut middles: Vec<V2> = Vec::new();
    for b in boxes {
        for c in boxes
            .iter()
            .filter(|c| (c.center().x - b.center().x).abs() < VIEW.x)
        {
            for x in along(b.pos.x, b.size.x, VIEW.x, ROOM.x) {
                for y in along(c.pos.y, c.size.y, VIEW.y, ROOM.y) {
                    let at = clamp_view(V2::new(x, y), limits);
                    middles.push(V2::new(at.x.round(), at.y.round()));
                }
            }
        }
    }
    middles.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    middles.dedup();
    let mut offers: Vec<Shown> = middles
        .into_iter()
        .map(|at| Shown {
            at,
            boxes: (0..boxes.len()).filter(|i| fits(at, &boxes[*i])).collect(),
        })
        .filter(|s| !s.boxes.is_empty())
        .collect();
    let mut out: Vec<Shown> = Vec::new();
    while let Some(best) = offers
        .iter()
        .max_by(|a, b| {
            let far = |s: &Shown| -> f32 {
                let d = s.boxes.iter().map(|i| (boxes[*i].center() - s.at).length());
                d.sum()
            };
            a.boxes
                .len()
                .cmp(&b.boxes.len())
                .then_with(|| far(b).total_cmp(&far(a)))
        })
        .cloned()
    {
        for o in &mut offers {
            o.boxes.retain(|i| !best.boxes.contains(i));
        }
        offers.retain(|o| !o.boxes.is_empty());
        out.push(best);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::world::WorldDef;

    fn world() -> WorldDef {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        WorldDef::load_dir(std::path::Path::new(dir)).unwrap()
    }

    #[test]
    fn every_box_is_shown_once_and_whole() {
        let boxes: Vec<Rect> = (0..40)
            .map(|i| {
                let k = i as f32;
                Rect::new((k * 211.0) % 1900.0, (k * 97.0) % 880.0, 20.0, 30.0)
            })
            .collect();
        let v = views(&boxes, V2::new(1920.0, 912.0));
        let mut seen: Vec<usize> = v.iter().flat_map(|s| s.boxes.clone()).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..40).collect::<Vec<_>>());
        for s in &v {
            for b in s.boxes.iter().map(|i| &boxes[*i]) {
                assert!(
                    (b.center().x - s.at.x).abs() <= 310.0
                        && (b.center().y - s.at.y).abs() <= 165.0
                );
            }
        }
        // (Three by three would do for the whole zone.)
        assert!(v.len() <= 12, "{} views", v.len());
    }

    #[test]
    fn every_zone_is_covered() {
        let w = world();
        for z in w.zones.values() {
            let s = standing(z);
            assert!(!s.is_empty(), "{}", z.id);
            let boxes: Vec<Rect> = s.iter().map(|s| s.area).collect();
            let v = views(&boxes, z.pixel_size());
            let n: usize = v.iter().map(|v| v.boxes.len()).sum();
            assert_eq!(n, boxes.len(), "{}", z.id);
            for p in free_places(z, &boxes, 12) {
                let at = ((p.x / TILE) as i32, (p.y / TILE) as i32 - 1);
                assert!(z.solid(at.0, at.1 + 1) && !z.solid(at.0, at.1), "{}", z.id);
            }
        }
    }

    #[test]
    fn a_box_too_large_or_half_outside_still_gets_a_view() {
        let size = V2::new(1600.0, 800.0);
        let all = [
            Rect::new(-30.0, 100.0, 60.0, 40.0),
            Rect::new(300.0, 100.0, 900.0, 500.0),
            Rect::new(1580.0, 780.0, 40.0, 40.0),
        ];
        let boxes = all.map(|b| viewable(b, size));
        assert_eq!(boxes[0], Rect::new(0.0, 100.0, 30.0, 40.0));
        let n: usize = views(&boxes, size).iter().map(|v| v.boxes.len()).sum();
        assert_eq!(n, 3);
    }

    #[test]
    fn a_fight_is_pictured_at_its_fullest_but_not_waited_for_for_ever() {
        assert!(!enough(0.5, 3, 3, true));
        assert!(enough(2.0, 1, 1, false) && !enough(2.0, 4, 0, true));
        assert!(enough(9.0, 1, 0, true) && !enough(9.0, 0, 1, false));
        assert!(enough(15.0, 0, 0, true) && !enough(15.0, 0, 0, false));
        assert!(enough(21.0, 0, 0, false));
    }

    #[test]
    fn spikes_side_by_side_are_one() {
        let w = world();
        let all: Vec<Subject> = w.zones.values().flat_map(standing).collect();
        let runs = all.iter().filter(|s| s.kind == "spikes");
        assert!(runs.clone().any(|s| s.ids.len() > 1));
        assert!(runs.clone().all(|s| s.ids.len() <= RUN as usize));
        assert!(all.iter().all(|s| (s.kind == "exit") == s.ids.is_empty()));
    }
}
