//! The rooms of trials and dives and the grounds of world events, walked with the real movement controller:
//! everything one has to get to can be got to.

use super::enemy_ai::kind_id;
use super::movement::MoveParams;
use super::reach::{Reach, explore, par_map, unreachable};
use super::sounding::{AIR, ROOM_POOL, RoomId, build_room};
use super::trials::TrialKind;
use super::world::WorldDef;
use super::world_events::{EventKind, site};
use super::zone::{ObjKind, ZoneDef};

fn trial_rooms() -> Vec<ZoneDef> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels/trials");
    TrialKind::ALL
        .iter()
        .map(|k| {
            let p = dir.join(format!("{}.zone", k.base_zone()));
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            ZoneDef::parse(&text).unwrap_or_else(|e| panic!("{p:?}: {e}"))
        })
        .collect()
}

#[test]
fn every_trial_room_is_walkable_without_unlocks() {
    for z in trial_rooms() {
        let bad = unreachable(&z);
        assert!(bad.is_empty(), "{}: unreachable: {bad:?}", z.id);
    }
}

fn world() -> WorldDef {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    WorldDef::load_dir(&dir).unwrap()
}

/// Where a ground foe placed at `cell` ends up: the floor (solid or one-way) under it.
fn landing_floor(z: &ZoneDef, (x, mut y): (i32, i32)) -> (i32, i32) {
    while y + 1 < z.height && !z.standable(x, y + 1) {
        y += 1;
    }
    (x, y)
}

/// Soft-lock hunt over many weekly seeds: every fathom down to 20 (the first offer voted at
/// each landing, so modifiers pile up) has foes, and every foe can be fought by a player
/// with no movement unlocks: fliers come to you; every walker, turret, warden, burrower...
/// lands on a floor reachable from where the room is entered (the line is there too).
#[test]
fn every_room_of_many_weeks_can_be_cleared() {
    let w = world();
    // A room's floors depend only on its base zone (gusts don't change them).
    let reach: std::collections::HashMap<&str, Reach> = par_map(ROOM_POOL, |b| {
        let z = build_room(&w.zones[*b], &RoomId::first(0, 1));
        (*b, explore(&z, &[z.spawn], MoveParams::default()))
    })
    .into_iter()
    .collect();
    let weeks = (0..60).chain(2_900..3_200);
    let mut rooms = 0;
    for week in weeks {
        let mut r = RoomId::first(week, 1);
        for _ in 0..20 {
            let base = r.base_zone();
            let z = build_room(&w.zones[base], &r);
            if r.is_landing() {
                assert!(z.enemy_spawners().is_empty());
            } else {
                rooms += 1;
                let foes = z.enemy_spawns();
                assert!(!foes.is_empty(), "{}: no foes", z.id);
                let at = &reach[base];
                for o in &z.objects {
                    let ObjKind::Enemy(s) = &o.kind else {
                        continue;
                    };
                    if s.summon {
                        continue;
                    }
                    assert!(kind_id(&s.kind).is_some(), "roster kind {} exists", s.kind);
                    if AIR.contains(&s.kind.as_str()) {
                        continue;
                    }
                    let (x, y) = landing_floor(&z, o.cell);
                    let ok = at
                        .spots
                        .iter()
                        .any(|(sx, sy)| (sx - x).abs() <= 2 && (sy - y).abs() <= 1);
                    assert!(
                        ok,
                        "{} (from {base}): {} at {:?} lands at {:?}, out of reach of the entry",
                        z.id,
                        s.kind,
                        o.cell,
                        (x, y)
                    );
                }
            }
            r = if r.is_landing() {
                r.next(r.offers().first().copied())
            } else {
                r.next(None)
            };
        }
    }
    assert!(rooms > 5_000);
}

#[test]
fn every_event_zone_has_reachable_open_ground() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let w = WorldDef::load_dir(&dir).unwrap();
    let mut zones: Vec<&str> = EventKind::Vigil
        .zones()
        .iter()
        .chain(EventKind::Hunt.zones())
        .copied()
        .collect();
    zones.sort_unstable();
    zones.dedup();
    let bad = par_map(&zones, |id| {
        let mut bad = Vec::new();
        let z = w.zone(id).unwrap_or_else(|| panic!("{id}"));
        let Some(st) = site(z) else {
            bad.push(format!("{id}: no event ground"));
            return bad;
        };
        let (x0, x1, y) = st.floor;
        // A player can stand at the beacon and at every spawn / roam point (from the
        // zone's spawn and every arrival).
        let entries: Vec<_> = std::iter::once(z.spawn)
            .chain(z.exits.iter().map(|e| e.arrival))
            .collect();
        let r = explore(z, &entries, MoveParams::default());
        for p in std::iter::once(st.beacon)
            .chain(st.spawns.clone())
            .chain(st.roam.clone())
        {
            let spot = ((p.x / 16.0).floor() as i32, (p.y / 16.0).round() as i32 - 1);
            if !r.spots.contains(&spot) {
                bad.push(format!("{id}: {p:?} ({spot:?}) unreachable"));
            }
            assert!(p.x >= x0 && p.x <= x1 && (p.y - y).abs() < 0.1);
        }
        println!("{id}: beacon {:?} floor {:.0}..{:.0}", st.beacon, x0, x1);
        bad
    })
    .concat();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
