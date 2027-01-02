//! The world graph: every zone, how exits connect them, plus the small bits of per-player world
//! progress (discovered zones, checkpoint) and the relay-world naming used for co-op.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::zone::{ExitDef, ZoneDef};

/// File extension of zone files in `godot/levels/`.
pub const ZONE_EXT: &str = "zone";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorldDef {
    pub zones: BTreeMap<String, ZoneDef>,
    pub start: String,
}

impl WorldDef {
    /// Builds the world from `(file name, contents)` pairs. Every problem found is returned
    /// (not just the first), so the validator can print them all.
    pub fn from_sources<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, Vec<String>> {
        let mut errs = Vec::new();
        let mut w = WorldDef::default();
        for (file, src) in files {
            match ZoneDef::parse(src) {
                Ok(z) => {
                    let stem = file.rsplit('/').next().unwrap_or(file);
                    let stem = stem.strip_suffix(&format!(".{ZONE_EXT}")).unwrap_or(stem);
                    if stem != z.id {
                        errs.push(format!("{file}: zone id `{}` must match file name", z.id));
                    }
                    if w.zones.contains_key(&z.id) {
                        errs.push(format!("{file}: duplicate zone id `{}`", z.id));
                    }
                    w.zones.insert(z.id.clone(), z);
                }
                Err(e) => errs.push(format!("{file}: {e}")),
            }
        }
        let starts: Vec<&String> = w
            .zones
            .values()
            .filter(|z| z.start)
            .map(|z| &z.id)
            .collect();
        match starts.as_slice() {
            [s] => w.start = (*s).clone(),
            [] => errs.push("no zone is marked `start`".into()),
            _ => errs.push(format!("several zones are marked `start`: {starts:?}")),
        }
        errs.extend(w.validate_links());
        if errs.is_empty() { Ok(w) } else { Err(errs) }
    }

    /// Loads every `*.zone` file in `dir` (validator / tests; the game reads via Godot).
    pub fn load_dir(dir: &Path) -> Result<Self, Vec<String>> {
        let mut files = Vec::new();
        let rd = std::fs::read_dir(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?;
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some(ZONE_EXT) {
                let name = p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                match std::fs::read_to_string(&p) {
                    Ok(s) => files.push((name, s)),
                    Err(e) => return Err(vec![format!("{}: {e}", p.display())]),
                }
            }
        }
        files.sort();
        Self::from_sources(files.iter().map(|(n, s)| (n.as_str(), s.as_str())))
    }

    /// Cross-zone checks: exits lead to existing exits that lead back, on opposite sides;
    /// world-map rectangles don't overlap; every zone is reachable from the start zone.
    pub fn validate_links(&self) -> Vec<String> {
        let mut errs = Vec::new();
        for z in self.zones.values() {
            for (spawn, _) in z.enemy_spawners() {
                if super::enemy_ai::kind_id(&spawn.kind).is_none() {
                    errs.push(format!(
                        "{}: unknown enemy kind `{}` (see data/enemies.json)",
                        z.id, spawn.kind
                    ));
                }
            }
            if let Some((d, until)) = &z.resume
                && (z.exit(*d).is_none() || !self.zones.contains_key(until))
            {
                errs.push(format!(
                    "{}: `resume {d} until {until}` needs an exit and a zone that exist",
                    z.id
                ));
            }
            for e in &z.exits {
                let Some(t) = self.zones.get(&e.target_zone) else {
                    errs.push(format!(
                        "{}: exit {} leads to unknown zone `{}`",
                        z.id, e.digit, e.target_zone
                    ));
                    continue;
                };
                let Some(te) = t.exit(e.target_exit) else {
                    errs.push(format!(
                        "{}: exit {} leads to {} exit {}, which doesn't exist",
                        z.id, e.digit, t.id, e.target_exit
                    ));
                    continue;
                };
                if te.target_zone != z.id || te.target_exit != e.digit {
                    errs.push(format!(
                        "{}: exit {} -> {} {} but that exit leads to {} {} (links must be two-way)",
                        z.id, e.digit, t.id, te.digit, te.target_zone, te.target_exit
                    ));
                }
                if te.side != e.side.opposite() {
                    errs.push(format!(
                        "{}: exit {} is on the {:?} edge but {} exit {} is on the {:?} edge \
                         (expected {:?})",
                        z.id,
                        e.digit,
                        e.side,
                        t.id,
                        te.digit,
                        te.side,
                        e.side.opposite()
                    ));
                }
            }
        }
        let zs: Vec<&ZoneDef> = self.zones.values().collect();
        for (i, a) in zs.iter().enumerate() {
            for b in &zs[i + 1..] {
                if map_rect(a).overlaps(&map_rect(b)) {
                    errs.push(format!("world map: {} and {} overlap", a.id, b.id));
                }
            }
        }
        if self.zones.contains_key(&self.start) {
            let reach = self.reachable_from(&self.start);
            for id in self.zones.keys() {
                if !reach.contains(id) {
                    errs.push(format!("{id}: not reachable from the start zone"));
                }
            }
        }
        errs
    }

    pub fn reachable_from(&self, from: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut q = VecDeque::from([from.to_owned()]);
        while let Some(id) = q.pop_front() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(z) = self.zones.get(&id) {
                for e in &z.exits {
                    q.push_back(e.target_zone.clone());
                }
            }
        }
        seen
    }

    /// The exit of `from` that starts a shortest way to a zone for which `goal` holds (`None` if
    /// there is none, or we are in one).
    pub fn exit_towards(&self, from: &str, goal: impl Fn(&str) -> bool) -> Option<&ExitDef> {
        let start = self.zones.get(from)?;
        if goal(from) {
            return None;
        }
        let mut seen = BTreeSet::from([from]);
        let mut q: VecDeque<(&str, &ExitDef)> = start
            .exits
            .iter()
            .map(|e| (e.target_zone.as_str(), e))
            .collect();
        while let Some((id, first)) = q.pop_front() {
            if !seen.insert(id) {
                continue;
            }
            if goal(id) {
                return Some(first);
            }
            if let Some(z) = self.zones.get(id) {
                q.extend(z.exits.iter().map(|e| (e.target_zone.as_str(), first)));
            }
        }
        None
    }

    pub fn zone(&self, id: &str) -> Option<&ZoneDef> {
        self.zones.get(id)
    }

    /// Bounding box of all zones in world tiles: (min_x, min_y, max_x, max_y).
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let mut b = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for z in self.zones.values().filter(|z| on_map(&z.id)) {
            let r = map_rect(z);
            b.0 = b.0.min(r.x0);
            b.1 = b.1.min(r.y0);
            b.2 = b.2.max(r.x1);
            b.3 = b.3.max(r.y1);
        }
        b
    }
}

/// Whether a zone is a place on the world map: the rooms built at runtime (Sounding dives,
/// lodgings, Lantern Trials) lie far off and would shrink everything else to dots.
pub fn on_map(id: &str) -> bool {
    !super::sounding::is_room(id)
        && !super::lodge::is_lodge(id)
        && !super::trials::is_trial(id)
        && !super::giant::is_landing(id)
        && !super::haul::is_road(id)
}

/// A zone's rectangle on the world map, in world tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl MapRect {
    pub fn overlaps(&self, o: &MapRect) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
}

pub fn map_rect(z: &ZoneDef) -> MapRect {
    MapRect {
        x0: z.map_pos.0,
        y0: z.map_pos.1,
        x1: z.map_pos.0 + z.width,
        y1: z.map_pos.1 + z.height,
    }
}

// ---------------------------------------------------------------------------------------------
// Zones on the wire
// ---------------------------------------------------------------------------------------------

/// Zone id as the server sees it (protocol v3 `SetZone`): zone ids are already `[a-z0-9_]`, so
/// this is the identity for valid zones; the round trip is checked in the tests.
pub fn wire_zone(zone: &str) -> String {
    coop_protocol::normalize_zone(zone)
}

// ---------------------------------------------------------------------------------------------
// Per-player progress
// ---------------------------------------------------------------------------------------------

/// Saved next to the character (`user://world_<profile>.json`): where you were and what you've
/// seen. Prop state (opened chests/gates) is deliberately not saved yet.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WorldProgress {
    #[serde(default)]
    pub last_zone: Option<String>,
    /// Zone + feet position of the last checkpoint shrine used.
    #[serde(default)]
    pub checkpoint: Option<(String, [f32; 2])>,
    #[serde(default)]
    pub discovered: BTreeSet<String>,
    /// Zones whose fast-travel waypoint this character has lit (touched).
    #[serde(default)]
    pub waypoints: BTreeSet<String>,
    /// Secret-wall groups this character has found (`zone#group`): exploration XP once each.
    #[serde(default)]
    pub secrets: BTreeSet<String>,
}

impl WorldProgress {
    /// Lights the waypoint of `zone`; returns true if it was new.
    pub fn unlock_waypoint(&mut self, zone: &str) -> bool {
        self.waypoints.insert(zone.to_owned())
    }

    /// Waypoints you can travel to from `here`: lit ones (plus any marked always-lit by the
    /// world, e.g. the start zone's) that still exist and have a waypoint, sorted by map position
    /// (west to east, then north to south); `here` excluded.
    pub fn travel_targets<'a>(&'a self, world: &'a WorldDef, here: &str) -> Vec<&'a str> {
        let mut out: Vec<&ZoneDef> = world
            .zones
            .values()
            .filter(|z| z.id != here && z.waypoint().is_some())
            .filter(|z| self.waypoints.contains(&z.id) || z.start)
            .collect();
        out.sort_by_key(|z| (z.map_pos.1 / 20, z.map_pos.0, z.id.clone()));
        out.into_iter().map(|z| z.id.as_str()).collect()
    }

    pub fn from_json(s: &str) -> Self {
        serde_json::from_str(s).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Zone a (re)joining player starts in: the last zone if it still exists, else the start.
    pub fn entry_zone<'a>(&'a self, world: &'a WorldDef) -> &'a str {
        match &self.last_zone {
            Some(z) if world.zones.contains_key(z) => z,
            _ => &world.start,
        }
    }

    /// Where a session that starts in `zone` without a checkpoint there puts the character:
    /// the exit whose arrival it is, or `None` for the zone's spawn.
    pub fn resume_exit(&self, zone: &ZoneDef) -> Option<char> {
        let (d, until) = zone.resume.as_ref()?;
        (!self.discovered.contains(until)).then_some(*d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server keeps the levels it knows for good; one missing there would be kept only as
    /// long as strangers' made-up zones leave room.
    #[test]
    fn the_server_knows_every_level() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let mut ids: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".zone")?.to_owned()))
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            coop_protocol::LEVELS,
            "update LEVELS in crates/protocol/src/lib.rs"
        );
        assert!(
            ids.iter()
                .all(|z| wire_zone(z) == *z && coop_protocol::is_level(z))
        );
    }

    fn zone(id: &str, map: (i32, i32), exits: &str, grid: &str, start: bool) -> String {
        format!(
            "zone {id}\nbiome ruins\nmap {} {}\n{}{exits}\ngrid\n{grid}end\n",
            map.0,
            map.1,
            if start { "start\n" } else { "" }
        )
    }

    const A_GRID: &str = "######\n#....2\n#.P..2\n######\n";
    const B_GRID: &str = "######\n1....#\n1..P.#\n######\n";

    #[test]
    fn waypoints_unlock_and_list_travel_targets() {
        let a = zone(
            "a",
            (0, 0),
            "exit 2 b 1",
            "######\n#..W.2\n#.P..2\n######\n",
            true,
        );
        let b = zone(
            "b",
            (10, 0),
            "exit 1 a 2",
            "######\n1.W..#\n1..P.#\n######\n",
            false,
        );
        let w = WorldDef::from_sources([("a.zone", a.as_str()), ("b.zone", b.as_str())])
            .unwrap_or_else(|e| panic!("{e:?}"));
        let mut p = WorldProgress::default();
        // The start zone's waypoint is always lit; others once touched.
        assert_eq!(p.travel_targets(&w, "b"), vec!["a"]);
        assert!(p.travel_targets(&w, "a").is_empty());
        assert!(p.unlock_waypoint("b"));
        assert!(!p.unlock_waypoint("b"));
        assert_eq!(p.travel_targets(&w, "a"), vec!["b"]);
        // Zones that don't exist (any more) are never targets; old saves load without the field.
        p.unlock_waypoint("c");
        assert_eq!(p.travel_targets(&w, "a"), vec!["b"]);
        let old = WorldProgress::from_json(r#"{"last_zone":"a","discovered":["a"]}"#);
        assert!(old.waypoints.is_empty() && old.last_zone.as_deref() == Some("a"));
        let back = WorldProgress::from_json(&p.to_json());
        assert_eq!(back, p);
    }

    #[test]
    fn found_secrets_are_remembered_across_sessions() {
        // Regression: secret-wall exploration XP used to repeat on every zone visit / session.
        let mut p = WorldProgress::default();
        assert!(p.secrets.insert("a#0".into()));
        let back = WorldProgress::from_json(&p.to_json());
        assert!(back.secrets.contains("a#0"));
        let mut back = back;
        assert!(
            !back.secrets.insert("a#0".into()),
            "found once per character"
        );
        assert!(
            WorldProgress::from_json(r#"{"discovered":["a"]}"#)
                .secrets
                .is_empty()
        );
    }

    #[test]
    fn rooms_built_at_runtime_stay_off_the_world_map() {
        let a = zone("a", (0, 0), "exit 2 b 1", A_GRID, true);
        let b = zone("b", (10, 0), "exit 1 a 2", B_GRID, false);
        let mut w =
            WorldDef::from_sources([("a.zone", a.as_str()), ("b.zone", b.as_str())]).unwrap();
        let before = w.bounds();
        // As `trials::build_run` puts a trial into the world: far away, for the whole session.
        let mut room = w.zones["a"].clone();
        room.id = format!("{}l-1-5-0", crate::trials::PREFIX);
        room.map_pos = (-6000, 6000);
        w.zones.insert(room.id.clone(), room);
        assert_eq!(w.bounds(), before);
    }

    #[test]
    fn valid_two_zone_world() {
        let a = zone("a", (0, 0), "exit 2 b 1", A_GRID, true);
        let b = zone("b", (6, 0), "exit 1 a 2", B_GRID, false);
        let w = WorldDef::from_sources([("a.zone", a.as_str()), ("b.zone", b.as_str())]).unwrap();
        assert_eq!(w.start, "a");
        assert_eq!(w.reachable_from("a").len(), 2);
        assert_eq!(w.bounds(), (0, 0, 12, 4));
    }

    #[test]
    fn exit_towards_starts_a_shortest_way() {
        // a - b - c in a row, and a long way round from a over d and e to c.
        let row = "########\n1......2\n1..P...2\n########\n";
        let z = |id: &str, exits: &str, start: bool| {
            ZoneDef::parse(&zone(id, (0, 0), exits, row, start)).unwrap()
        };
        let w = WorldDef {
            zones: [
                z("a", "exit 1 d 2\nexit 2 b 1", true),
                z("b", "exit 1 a 2\nexit 2 c 1", false),
                z("c", "exit 1 b 2\nexit 2 e 1", false),
                z("d", "exit 1 e 2\nexit 2 a 1", false),
                z("e", "exit 1 c 2\nexit 2 d 1", false),
            ]
            .into_iter()
            .map(|z| (z.id.clone(), z))
            .collect(),
            start: "a".into(),
        };
        let to = |from: &str, goals: &[&str]| {
            w.exit_towards(from, |z| goals.contains(&z))
                .map(|e| (e.digit, e.target_zone.as_str()))
        };
        assert_eq!(to("a", &["b"]), Some(('2', "b")), "next door");
        assert_eq!(to("a", &["c"]), Some(('2', "b")), "two zones, not three");
        assert_eq!(to("a", &["e"]), Some(('1', "d")));
        assert_eq!(to("a", &["c", "d"]), Some(('1', "d")), "the nearer goal");
        assert_eq!(to("a", &["a", "c"]), None, "we are there");
        assert_eq!(to("a", &["nowhere"]), None);
        assert_eq!(to("nowhere", &["a"]), None);
    }

    #[test]
    fn catches_broken_links() {
        let a = zone("a", (0, 0), "exit 2 b 1", A_GRID, true);
        // b's exit leads somewhere else, and overlaps a on the map.
        let b = zone("b", (3, 0), "exit 1 c 2", B_GRID, false);
        let errs = WorldDef::from_sources([("a.zone", a.as_str()), ("b.zone", b.as_str())])
            .unwrap_err()
            .join("\n");
        assert!(errs.contains("two-way"), "{errs}");
        assert!(errs.contains("unknown zone `c`"), "{errs}");
        assert!(errs.contains("overlap"), "{errs}");
    }

    #[test]
    fn catches_wrong_sides_and_names() {
        let a = zone("a", (0, 0), "exit 2 b 2", A_GRID, true);
        let b = zone("b", (6, 0), "exit 2 a 2", A_GRID, false);
        let errs = WorldDef::from_sources([("a.zone", a.as_str()), ("bee.zone", b.as_str())])
            .unwrap_err()
            .join("\n");
        assert!(errs.contains("edge"), "{errs}");
        assert!(errs.contains("must match file name"), "{errs}");
    }

    #[test]
    fn unreachable_and_start_checks() {
        let a = zone("a", (0, 0), "", "####\n#P.#\n#..#\n####\n", true);
        let b = zone("b", (10, 0), "", "####\n#P.#\n#..#\n####\n", true);
        let errs = WorldDef::from_sources([("a.zone", a.as_str()), ("b.zone", b.as_str())])
            .unwrap_err()
            .join("\n");
        assert!(errs.contains("several zones"), "{errs}");
    }

    #[test]
    fn progress_roundtrip_and_entry() {
        let mut p = WorldProgress::default();
        p.discovered.insert("hub".into());
        p.last_zone = Some("gone".into());
        let back = WorldProgress::from_json(&p.to_json());
        assert_eq!(back, p);
        let a = zone("a", (0, 0), "", "####\n#P.#\n#..#\n####\n", true);
        let w = WorldDef::from_sources([("a.zone", a.as_str())]).unwrap();
        assert_eq!(p.entry_zone(&w), "a");
        assert_eq!(
            WorldProgress::from_json("garbage"),
            WorldProgress::default()
        );
    }

    /// Quitting on the hub's side of the Cinder Lift's gate and coming back is no way past it.
    #[test]
    fn resuming_on_the_cinder_lift_landing_stays_on_the_landing() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        let w = WorldDef::load_dir(&dir).unwrap();
        let lift = w.zone("cinder_lift").unwrap();
        let mut p = WorldProgress::default();
        p.discovered
            .extend(["hub".to_owned(), "cinder_lift".to_owned()]);
        assert_eq!(p.resume_exit(lift), Some('2'));
        assert_eq!(lift.exit('2').unwrap().target_zone, "hub");
        // A look into the Great Kiln doesn't open the lift...
        p.discovered.insert("wraith_arena".into());
        assert_eq!(p.resume_exit(lift), Some('2'));
        // ...having been down the shaft past it does.
        p.discovered.insert("gale_stair".into());
        assert_eq!(p.resume_exit(lift), None);
    }

    /// The real game levels: everything parses, links are two-way, all reachable.
    #[test]
    fn game_levels_are_valid() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        let w = WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")));
        assert!(w.zones.len() >= 8, "expected a world of 8+ zones");
        assert!(
            w.zones
                .values()
                .any(|z| z.biome == super::super::zone::Biome::Crystal)
        );
        assert!(
            w.zones
                .values()
                .any(|z| z.biome == super::super::zone::Biome::Ruins)
        );
        let hub = w.zone(&w.start).unwrap();
        assert!(
            hub.objects
                .iter()
                .any(|o| o.kind == super::super::zone::ObjKind::Merchant)
        );
        for z in w.zones.values() {
            for (spawn, _) in z.enemy_spawners() {
                assert!(
                    crate::enemy_ai::kind_id(&spawn.kind).is_some(),
                    "{}: unknown enemy kind `{}`",
                    z.id,
                    spawn.kind
                );
            }
        }
        // Zone ids survive the server's normalisation unchanged (and stay distinct).
        let keys: BTreeSet<String> = w.zones.keys().map(|z| wire_zone(z)).collect();
        assert_eq!(keys.len(), w.zones.len());
        for z in w.zones.keys() {
            assert_eq!(&wire_zone(z), z);
            assert!(z.len() <= coop_protocol::MAX_ZONE_LEN);
        }
    }
}
