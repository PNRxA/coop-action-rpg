//! Which zones a character can get to alone: the exits of the level files, walked from the places
//! they can always start at (Lanternrest and the waypoints they lit), past what is open to them.
//! A friend can take someone further ([`super::Known`] leaves those places out).
//!
//! Shut are a gate that opens when its zone is clear (`gate clear`) while the boss there was never
//! beaten, and a gate with a lever until the lever can be got at: Lanternrest's old lift only
//! opens from below. Every other gate opens for whoever comes by.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::logic::enemy_ai::{enemy_def, kind_id};
use crate::logic::math::V2;
use crate::logic::world::WorldDef;
use crate::logic::zone::{GateTrigger, ObjKind, TILE, ZoneDef};

type Cell = (i32, i32);

/// A gate stands this many cells tall.
const GATE_CELLS: i32 = 3;

/// The cell something with its feet at `feet` stands in.
fn cell(feet: V2) -> Cell {
    let at = |v: f32| (v / TILE).floor() as i32;
    (at(feet.x), at(feet.y - 8.0))
}

/// The cells of `z` there is a way to from `feet`, as if flying, with `shut` closed.
/// (`ZoneDef::open_from` with flags for cells: a walk looks at every zone.)
fn open_from(z: &ZoneDef, feet: V2, shut: &BTreeSet<Cell>) -> impl Fn(Cell) -> bool + use<> {
    let (w, h) = (z.width, z.height);
    let inside = move |(x, y): Cell| (0..w).contains(&x) && (0..h).contains(&y);
    let mut seen = vec![false; (w * h) as usize];
    let mut todo = vec![cell(feet)];
    while let Some(at @ (x, y)) = todo.pop() {
        if !inside(at) || (z.solid(x, y) && !z.hidden(x, y)) || shut.contains(&at) {
            continue;
        }
        if !std::mem::replace(&mut seen[(y * w + x) as usize], true) {
            todo.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }
    move |at| inside(at) && seen[(at.1 * w + at.0) as usize]
}

/// The exits of `z` that can be got to from `feet`; nothing if a lever gate shuts whoever comes
/// in there out of the rest of the zone.
fn through(z: &ZoneDef, feet: V2, beaten: &impl Fn(&str) -> bool) -> Option<Vec<char>> {
    let boss_up = z
        .enemy_spawners()
        .iter()
        .any(|(e, _)| kind_id(&e.kind).is_some_and(|k| enemy_def(k).is_boss()) && !beaten(&e.kind));
    let mut opened = BTreeSet::new();
    loop {
        let mut shut = BTreeSet::new();
        let mut levers = BTreeSet::new();
        for o in &z.objects {
            match &o.kind {
                ObjKind::Gate(GateTrigger::Lever(c)) if !opened.contains(c) => {
                    levers.insert(*c);
                }
                ObjKind::Gate(GateTrigger::Clear) if boss_up => {}
                _ => continue,
            }
            shut.extend((0..GATE_CELLS).map(|n| (o.cell.0, o.cell.1 - n)));
        }
        let open = open_from(z, feet, &shut);
        let pulled: Vec<char> = z
            .objects
            .iter()
            .filter(|o| o.kind == ObjKind::Lever && levers.contains(&o.ch) && open(o.cell))
            .map(|o| o.ch)
            .collect();
        if !pulled.is_empty() {
            opened.extend(pulled);
            continue;
        }
        let exits = z.exits.iter().filter(|e| open(cell(e.arrival)));
        return levers.is_empty().then(|| exits.map(|e| e.digit).collect());
    }
}

/// Every zone that can be got to from `starts` (from their spawn or waypoint), with the exits to
/// go through from the nearest of them. `beaten`: whether the character has defeated a boss.
pub(super) fn from<'a>(
    starts: impl IntoIterator<Item = &'a str>,
    w: &'a WorldDef,
    beaten: impl Fn(&str) -> bool,
) -> BTreeMap<&'a str, u32> {
    let mut out = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut todo: VecDeque<(&str, Option<char>, u32)> =
        starts.into_iter().map(|z| (z, None, 0)).collect();
    while let Some((id, by, n)) = todo.pop_front() {
        let Some(z) = w.zone(id) else { continue };
        if !seen.insert((id, by)) {
            continue;
        }
        let feet = match by {
            Some(d) => z.exit(d).map(|e| e.arrival),
            None => z.waypoint().map(|o| o.feet()),
        };
        let Some(exits) = through(z, feet.unwrap_or(z.spawn), &beaten) else {
            continue;
        };
        out.entry(z.id.as_str()).or_insert(n);
        let ways = z.exits.iter().filter(|e| exits.contains(&e.digit));
        todo.extend(ways.map(|e| (e.target_zone.as_str(), Some(e.target_exit), n + 1)));
    }
    out
}
