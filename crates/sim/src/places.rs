//! Free places of a zone near a point: where somebody or a few foes can be set down.

use std::collections::{BTreeSet, VecDeque};

use super::math::V2;
use super::zone::{Cell, TILE, ZoneDef, cell_feet};

/// Height a standing player needs above the floor (cells).
const HEAD: i32 = 2;

/// A cell a player fits in (standing or in the air).
pub fn free(zone: &ZoneDef, x: i32, y: i32) -> bool {
    x >= 0
        && y >= 0
        && x < zone.width
        && y < zone.height
        && (0..HEAD).all(|d| y < d || zone.cell(x, y - d) != Cell::Solid)
}

/// The cell somebody with their feet at `p` stands in.
pub fn cell_of(p: V2) -> (i32, i32) {
    (
        (p.x / TILE).floor() as i32,
        // Feet on a floor are on the cell's bottom edge.
        ((p.y - 1.0) / TILE).floor() as i32,
    )
}

/// `feet` if a player fits there, else the nearest spot where they do.
pub fn settle(zone: &ZoneDef, feet: V2) -> V2 {
    let (cx, cy) = cell_of(feet);
    if free(zone, cx, cy) {
        return feet;
    }
    let mut best: Option<(i32, V2)> = None;
    for y in 0..zone.height {
        for x in 0..zone.width {
            let d = (x - cx).pow(2) + (y - cy).pow(2);
            if best.is_none_or(|(b, _)| d < b) && free(zone, x, y) {
                best = Some((d, cell_feet(x, y)));
            }
        }
    }
    best.map_or(zone.spawn, |(_, p)| p)
}

/// `n` spots for bodies of `size` around `at`, nearest first by walking distance (never behind
/// a wall). Walkers stand on floors; `flying` ones may hang anywhere. Reused in turn when the
/// room is too small.
pub fn spots(zone: &ZoneDef, at: V2, n: usize, size: V2, flying: bool) -> Vec<V2> {
    let (w, h) = (
        (size.x / TILE / 2.0).ceil() as i32 - 1,
        (size.y / TILE).ceil() as i32,
    );
    let fits = |x: i32, y: i32| {
        (-w..=w).all(|dx| (0..h).all(|dy| zone.cell(x + dx, y - dy) != Cell::Solid))
    };
    let start = cell_of(settle(zone, at));
    let mut out = Vec::new();
    let mut seen = BTreeSet::from([start]);
    let mut todo = VecDeque::from([start]);
    while let Some((x, y)) = todo.pop_front() {
        if out.len() >= n || seen.len() > 4000 {
            break;
        }
        // (Bodies a cell apart: a pile in one place would read as one enemy.)
        let floor = zone.standable(x, y + 1);
        if (flying || floor) && fits(x, y) {
            out.push(cell_feet(x, y));
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let c = (x + dx, y + dy);
            let inside = c.0 > 0 && c.1 > 0 && c.0 < zone.width - 1 && c.1 < zone.height - 1;
            if inside && zone.cell(c.0, c.1) != Cell::Solid && seen.insert(c) {
                todo.push_back(c);
            }
        }
    }
    if out.is_empty() {
        out.push(settle(zone, at));
    }
    let found = out.len();
    (0..n).map(|i| out[i % found]).collect()
}
