//! Where the travel and spawn commands put things: a zone's named places, a free spot near a
//! point, a boss's side, a Sounding dive's room, weeks. Pure rules over the zone files.

use std::collections::{BTreeMap, VecDeque};

use super::names::Named;
use crate::logic::math::V2;
use crate::logic::sounding::RoomId;
use crate::logic::world::WorldDef;
use crate::logic::zone::{Cell, LodgeObj, ObjKind, Station, TILE, ZoneDef, cell_feet};

/// Height a standing player needs above the floor (cells).
const HEAD: i32 = 2;

/// A named place of a zone and where a player stands there (feet).
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: Named,
    pub feet: V2,
}

/// Every place `tp <zone> <entry>` knows: the spawn, exits by digit, shrine, waypoint, people,
/// stations, chests. `person` names an NPC id.
pub fn places(zone: &ZoneDef, world: &WorldDef, person: impl Fn(&str) -> String) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut add = |id: &str, label: String, feet: V2| {
        // The second of a kind gets a number (`campfire_2`), chests always do.
        let n = seen.entry(id.to_owned()).or_default();
        *n += 1;
        let (id, label) = if *n > 1 || id == "chest" {
            (format!("{id}_{n}"), format!("{label} {n}"))
        } else {
            (id.to_owned(), label)
        };
        out.push(Place {
            name: Named::new(id, label),
            feet: settle(zone, feet),
        });
    };
    add("spawn", "start".into(), zone.spawn);
    for e in &zone.exits {
        let from = world
            .zone(&e.target_zone)
            .map_or(e.target_zone.as_str(), |z| z.name.as_str());
        add(&e.digit.to_string(), format!("from {from}"), e.arrival);
    }
    let landmark = |k: &ObjKind| matches!(k, ObjKind::Shrine | ObjKind::Waypoint);
    // Landmarks first, then the rest in the grid's order.
    for o in zone
        .objects_of(landmark)
        .chain(zone.objects_of(|k| !landmark(k)))
    {
        let at = o.feet();
        match &o.kind {
            ObjKind::Shrine => add("shrine", "shrine".into(), at),
            ObjKind::Waypoint => add("waypoint", "waypoint".into(), at + V2::new(18.0, 0.0)),
            ObjKind::Npc(id) => add(id, person(id), at),
            ObjKind::Merchant => add("merchant", "merchant".into(), at),
            ObjKind::Station(st) => add(
                st.id(),
                match st {
                    Station::Forge => "forge",
                    Station::Stash => "stash",
                    Station::Board => "bounty board",
                    Station::Mirror => "dressing mirror",
                    Station::Market => "market",
                    Station::Chest => "friends' chest",
                }
                .into(),
                at,
            ),
            ObjKind::Craft(id) => add(id, id.replace('_', " "), at),
            ObjKind::Sounding => add("sounding", "the Sounding".into(), at),
            ObjKind::TrialGate => add("trials", "Trial Gate".into(), at),
            ObjKind::Lodge(LodgeObj::Door) => add("lodgings", "lodging door".into(), at),
            ObjKind::Lodge(LodgeObj::Cart) => add("furnisher", "furnishing cart".into(), at),
            ObjKind::Lever => add("lever", "lever".into(), at),
            ObjKind::Chest { .. } => add("chest", "chest".into(), at),
            _ => {}
        }
    }
    out
}

/// A cell a player fits in (standing or in the air).
fn free(zone: &ZoneDef, x: i32, y: i32) -> bool {
    x >= 0
        && y >= 0
        && x < zone.width
        && y < zone.height
        && (0..HEAD).all(|d| y < d || zone.cell(x, y - d) != Cell::Solid)
}

fn cell_of(p: V2) -> (i32, i32) {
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
    let mut seen = std::collections::BTreeSet::from([start]);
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

/// Beside a boss standing at `home`, close enough to wake it, on the side of the arena's gate
/// and inside it.
pub fn beside_boss(zone: &ZoneDef, home: V2, gate: Option<V2>) -> V2 {
    let to = gate.map_or(100.0, |g| g.x - home.x);
    let off = (to.abs() - 3.0 * TILE).clamp(TILE, 100.0) * to.signum();
    settle(zone, home + V2::new(off, 0.0))
}

/// The zone where `boss` (an enemy key) sleeps and where: its arena.
pub fn arena(world: &WorldDef, boss: u16) -> Option<(&ZoneDef, V2)> {
    world.zones.values().find_map(|z| {
        z.enemy_spawners()
            .into_iter()
            .find(|(sp, _)| !sp.summon && crate::logic::enemy_ai::kind_id(&sp.kind) == Some(boss))
            .map(|(_, home)| (z, home))
    })
}

/// The room at `fathom` of a dive, as if the first modifier on offer won every landing's vote.
pub fn dive(week: u32, run: u16, fathom: u16) -> RoomId {
    let mut r = RoomId::first(week, run);
    while r.depth < fathom {
        let pick = if r.is_landing() {
            r.offers().first().copied()
        } else {
            None
        };
        r = r.next(pick);
    }
    r
}

/// A dive's seed: `week:run`, or just the run (in `week`).
pub fn dive_seed(text: &str, week: u32) -> Result<(u32, u16), String> {
    let (w, r) = match text.split_once(':') {
        Some((w, r)) => (w.parse().ok(), r.parse().ok()),
        None => (Some(week), text.parse().ok()),
    };
    w.zip(r).ok_or_else(|| {
        format!("`{text}` is not a seed: expected week:run or a run from 0 to 65535")
    })
}

/// The week meant by `now`, `+1`, `-2` or a week number, when the real one is `real`.
pub fn week(text: &str, real: u32) -> Result<u32, String> {
    if text.eq_ignore_ascii_case("now") {
        return Ok(real);
    }
    let n: i64 = text
        .parse()
        .map_err(|_| format!("`{text}` is not a week: expected a number, +1, -1 or now"))?;
    let w = if text.starts_with(['+', '-']) {
        i64::from(real) + n
    } else {
        n
    };
    u32::try_from(w).map_err(|_| format!("week {w} is out of range"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn world() -> WorldDef {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        WorldDef::load_dir(Path::new(dir)).unwrap()
    }

    #[test]
    fn every_place_of_every_zone_is_somewhere_to_stand() {
        let w = world();
        for z in w.zones.values() {
            let all = places(z, &w, str::to_owned);
            assert_eq!(all[0].name.id, "spawn");
            assert_eq!(
                all.iter()
                    .filter(|p| p.name.label.starts_with("from "))
                    .count(),
                z.exits.len()
            );
            let mut ids = std::collections::BTreeSet::new();
            for p in &all {
                assert!(
                    ids.insert(p.name.id.clone()),
                    "{}: {} twice",
                    z.id,
                    p.name.id
                );
                let (x, y) = cell_of(p.feet);
                assert!(free(z, x, y), "{} {}: in a wall", z.id, p.name.id);
                // (Arriving in an exit's cells would walk straight out again.)
                assert!(
                    z.exit_for_feet(p.feet).is_none(),
                    "{} {}: inside an exit",
                    z.id,
                    p.name.id
                );
            }
        }
        let hub = places(w.zone("hub").unwrap(), &w, str::to_owned);
        for want in ["waypoint", "forge", "trials", "lodgings"] {
            assert!(hub.iter().any(|p| p.name.id == want), "hub has no {want}");
        }
    }

    #[test]
    fn a_wall_is_left_by_the_shortest_way() {
        let w = world();
        let z = w.zone("hub").unwrap();
        assert_eq!(settle(z, z.spawn), z.spawn);
        for p in [V2::new(1.0, 1.0), V2::new(-500.0, 90_000.0)] {
            let q = settle(z, p);
            let (x, y) = cell_of(q);
            assert!(free(z, x, y));
        }
    }

    #[test]
    fn spawns_spread_over_the_floor_around_you() {
        let w = world();
        let z = w.zone("rootwound").unwrap();
        let s = spots(z, z.spawn, 12, V2::new(20.0, 16.0), false);
        assert_eq!(s.len(), 12);
        assert_eq!(
            s.iter()
                .map(|p| cell_of(*p))
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            12
        );
        for p in &s {
            let (x, y) = cell_of(*p);
            assert!(z.standable(x, y + 1), "{p:?} is in the air");
            assert!((*p - z.spawn).length() < 400.0);
        }
        assert_eq!(spots(z, z.spawn, 500, V2::new(20.0, 16.0), true).len(), 500);
    }

    #[test]
    fn every_boss_has_an_arena_and_a_side_that_wakes_it() {
        let w = world();
        for d in crate::logic::enemy_ai::catalog()
            .kinds
            .iter()
            .filter(|d| d.is_boss())
        {
            let (z, home) = arena(&w, d.id).unwrap_or_else(|| panic!("{} has no arena", d.key));
            let gate = z
                .objects
                .iter()
                .find(|o| o.kind == ObjKind::Gate(crate::logic::zone::GateTrigger::Boss))
                .map(|o| o.feet());
            let p = beside_boss(z, home, gate);
            assert!((p.x - home.x).abs() < d.ai.boss.trigger_range, "{}", d.key);
            assert!((p.y - home.y).abs() < 48.0, "{}", d.key);
            if let Some(g) = gate {
                assert!((p.x - g.x).signum() == (home.x - g.x).signum(), "{}", d.key);
            }
        }
    }

    #[test]
    fn dives_take_a_modifier_at_every_landing() {
        assert_eq!(dive(7, 3, 1), RoomId::first(7, 3));
        assert_eq!(dive(7, 3, 5).mods, 0);
        assert_eq!(dive(7, 3, 6).mods.count_ones(), 1);
        assert_eq!(dive(7, 3, 21).mods.count_ones(), 4);
        assert_eq!(dive(7, 3, 200).depth, 200);
        assert!(dive(7, 3, 200).zone_id().len() <= 32);
        assert_eq!(dive_seed("9:12", 7), Ok((9, 12)));
        assert_eq!(dive_seed("12", 7), Ok((7, 12)));
        assert!(dive_seed("a:b", 7).is_err());
        assert!(dive_seed("70000", 7).is_err());
    }

    #[test]
    fn weeks_are_named_or_counted() {
        assert_eq!(week("now", 2900), Ok(2900));
        assert_eq!(week("+2", 2900), Ok(2902));
        assert_eq!(week("-1", 2900), Ok(2899));
        assert_eq!(week("17", 2900), Ok(17));
        assert!(week("-9999", 2900).is_err());
        assert!(week("soon", 2900).is_err());
    }
}
