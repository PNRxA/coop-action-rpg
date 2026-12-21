//! The world graph: every zone, how exits connect them, plus the small bits of per-player world
//! progress (discovered zones, checkpoint) and the relay-world naming used for co-op.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

use coop_protocol::{MAX_WORLD_LEN, normalize_world_code};
use serde::{Deserialize, Serialize};

use super::zone::ZoneDef;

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

    pub fn zone(&self, id: &str) -> Option<&ZoneDef> {
        self.zones.get(id)
    }

    /// Bounding box of all zones in world tiles: (min_x, min_y, max_x, max_y).
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let mut b = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for z in self.zones.values() {
            let r = map_rect(z);
            b.0 = b.0.min(r.x0);
            b.1 = b.1.min(r.y0);
            b.2 = b.2.max(r.x1);
            b.3 = b.3.max(r.y1);
        }
        b
    }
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
// Relay worlds
// ---------------------------------------------------------------------------------------------

/// Separator between the world code and the zone id in relay world keys. The server normalises
/// world codes to `[a-z0-9_-]`, so `/` can't be used; `__` survives normalisation.
pub const ZONE_SEP: &str = "__";
/// Pseudo-zone used for the party presence channel (who is in which zone).
pub const PARTY_ZONE: &str = "party";

/// Relay world key for `zone` in the world `code`: `<code>__<zone>`, truncated on the code side
/// so it fits the server's world-code length limit.
pub fn relay_world(code: &str, zone: &str) -> String {
    let code = normalize_world_code(code);
    let room = MAX_WORLD_LEN.saturating_sub(zone.len() + ZONE_SEP.len());
    let code: String = code.chars().take(room.max(1)).collect();
    normalize_world_code(&format!("{code}{ZONE_SEP}{zone}"))
}

/// Party presence messages ride on the existing `GameEvent::Chat` inside the party relay world.
/// The control-char prefix keeps them distinguishable from anything a person could type.
const PRESENCE_PREFIX: &str = "\u{1}zone:";

pub fn presence_text(zone: &str) -> String {
    format!("{PRESENCE_PREFIX}{zone}")
}

pub fn parse_presence(text: &str) -> Option<&str> {
    text.strip_prefix(PRESENCE_PREFIX)
        .filter(|z| !z.is_empty() && z.len() <= 64)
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
}

impl WorldProgress {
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn valid_two_zone_world() {
        let a = zone("a", (0, 0), "exit 2 b 1", A_GRID, true);
        let b = zone("b", (6, 0), "exit 1 a 2", B_GRID, false);
        let w = WorldDef::from_sources([("a.zone", a.as_str()), ("b.zone", b.as_str())]).unwrap();
        assert_eq!(w.start, "a");
        assert_eq!(w.reachable_from("a").len(), 2);
        assert_eq!(w.bounds(), (0, 0, 12, 4));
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
    fn relay_world_keys() {
        assert_eq!(relay_world("My World!", "hub"), "my-world__hub");
        assert_eq!(relay_world("", "hub"), "public__hub");
        let long = relay_world(&"x".repeat(40), "glimmer_hall");
        assert!(long.len() <= MAX_WORLD_LEN, "{long}");
        assert!(long.ends_with("__glimmer_hall"));
        // Normalisation by the server must be a no-op on our keys.
        assert_eq!(normalize_world_code(&long), long);
    }

    #[test]
    fn presence_roundtrip() {
        assert_eq!(parse_presence(&presence_text("hub")), Some("hub"));
        assert_eq!(parse_presence("hello"), None);
        assert_eq!(parse_presence("\u{1}zone:"), None);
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
            for (kind, _) in z.enemy_spawns() {
                assert_eq!(kind, "shellgrub", "{}: only the crawler is wired up", z.id);
            }
        }
        // Relay keys stay distinct per zone.
        let keys: BTreeSet<String> = w.zones.keys().map(|z| relay_world("code", z)).collect();
        assert_eq!(keys.len(), w.zones.len());
    }
}
