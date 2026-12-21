//! Tileset catalogue (from `tiles/<biome>_tiles.json`) and autotile resolution.
//!
//! Each terrain tile in the JSON lists the neighbours (N, NE, E, SE, S, SW, W, NW) that must be
//! solid for it to be used. We build an 8-bit mask per tile, reduce masks the usual "blob" way
//! (a diagonal only matters when both cardinals next to it are solid) and pick, for every solid
//! cell, the tile with the same reduced mask. Several centre-fill variants share a mask; one is
//! picked by weighted random (`centre_weight`), seeded by the cell position so a level always
//! looks the same. Masks the minimal set doesn't cover fall back to the closest tile.

use std::collections::BTreeMap;

use serde::Deserialize;

pub const N: u8 = 1;
pub const NE: u8 = 1 << 1;
pub const E: u8 = 1 << 2;
pub const SE: u8 = 1 << 3;
pub const S: u8 = 1 << 4;
pub const SW: u8 = 1 << 5;
pub const W: u8 = 1 << 6;
pub const NW: u8 = 1 << 7;

/// (bit, dx, dy) for every neighbour, clockwise from north.
pub const NEIGHBOURS: [(u8, i32, i32); 8] = [
    (N, 0, -1),
    (NE, 1, -1),
    (E, 1, 0),
    (SE, 1, 1),
    (S, 0, 1),
    (SW, -1, 1),
    (W, -1, 0),
    (NW, -1, -1),
];

fn bit_for(name: &str) -> Option<u8> {
    Some(match name {
        "N" => N,
        "NE" => NE,
        "E" => E,
        "SE" => SE,
        "S" => S,
        "SW" => SW,
        "W" => W,
        "NW" => NW,
        _ => return None,
    })
}

/// Drops diagonal bits whose two adjacent cardinals aren't both solid.
pub fn reduce(mask: u8) -> u8 {
    let mut m = mask & (N | E | S | W);
    for (d, a, b) in [(NE, N, E), (SE, S, E), (SW, S, W), (NW, N, W)] {
        if mask & d != 0 && mask & a != 0 && mask & b != 0 {
            m |= d;
        }
    }
    m
}

#[derive(Debug, Clone, Deserialize)]
struct RawTile {
    name: String,
    atlas: [i32; 2],
    kind: String,
    #[serde(default)]
    solid_neighbours: Vec<String>,
    #[serde(default)]
    centre_weight: Option<u32>,
    #[serde(default)]
    collision_rect: Option<[f32; 4]>,
    #[serde(default)]
    attach: Option<String>,
    #[serde(default)]
    light: Option<bool>,
    // Detail tiles (interior pass): role, level, inlay group/part, minimum depth.
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    level: Option<u8>,
    #[serde(default)]
    group: Option<String>,
    #[serde(default)]
    part: Option<[i32; 2]>,
    #[serde(default)]
    depth: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawTileset {
    tile_size: [u32; 2],
    texture: String,
    biome: String,
    #[serde(default)]
    biome_name: String,
    tiles: Vec<RawTile>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TerrainTile {
    pub name: String,
    pub atlas: [i32; 2],
    /// Raw solid-neighbour mask from the JSON (used for Godot terrain peering bits).
    pub mask: u8,
    /// Random-pick weight among tiles with the same mask (centre variants); 1 otherwise.
    pub weight: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecoTile {
    pub atlas: [i32; 2],
    /// "floor", "ceiling" or "below vine".
    pub attach: String,
    pub light: bool,
}

/// What a detail tile (`kind: "detail"`) is for (see `logic/detail.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailRole {
    /// Dithered darkening over rock far from open air (`level` 1-3 = depth 2, 3, 4+).
    Shade,
    /// Part of a large feature embedded deep in rock (`group`, `part` = cell offset).
    Inlay,
    /// Back wall drawn in open air next to rock (`level` 1 = touching, 2 = one cell further).
    Backwall,
    /// Small accent drawn in front of characters on floors.
    Foreground,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetailTile {
    pub name: String,
    pub atlas: [i32; 2],
    pub role: DetailRole,
    pub level: u8,
    pub group: String,
    pub part: [i32; 2],
    /// Minimum rock depth (cells to the nearest air) for inlays.
    pub depth: u8,
}

/// Which piece of a one-way platform run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunPiece {
    Left,
    Mid,
    Right,
    Single,
}

impl RunPiece {
    pub fn of(has_left: bool, has_right: bool) -> Self {
        match (has_left, has_right) {
            (false, false) => RunPiece::Single,
            (false, true) => RunPiece::Left,
            (true, true) => RunPiece::Mid,
            (true, false) => RunPiece::Right,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TileCatalog {
    pub biome: String,
    pub biome_name: String,
    pub texture: String,
    pub tile_size: [u32; 2],
    pub terrain: Vec<TerrainTile>,
    /// Atlas coords of one-way pieces: left, mid, right, single.
    pub oneway: [[i32; 2]; 4],
    /// Collision rect of one-way tiles, tile-pixel coordinates `[x, y, w, h]`.
    pub oneway_rect: [f32; 4],
    pub decorations: BTreeMap<String, DecoTile>,
    /// Interior-detail tiles (shading, inlays, back walls, foreground accents).
    pub details: Vec<DetailTile>,
}

impl TileCatalog {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let raw: RawTileset = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut terrain = Vec::new();
        let mut oneway: [Option<[i32; 2]>; 4] = [None; 4];
        let mut oneway_rect = [0.0, 0.0, 16.0, 6.0];
        let mut decorations = BTreeMap::new();
        let mut details = Vec::new();
        for t in raw.tiles {
            match t.kind.as_str() {
                "terrain" => {
                    let mut mask = 0;
                    for n in &t.solid_neighbours {
                        mask |=
                            bit_for(n).ok_or_else(|| format!("{}: bad neighbour {n}", t.name))?;
                    }
                    terrain.push(TerrainTile {
                        name: t.name,
                        atlas: t.atlas,
                        mask,
                        weight: t.centre_weight.unwrap_or(1).max(1),
                    });
                }
                "one_way_platform" => {
                    let slot = match t.name.rsplit('_').next() {
                        Some("l") => 0,
                        Some("m") => 1,
                        Some("r") => 2,
                        Some("single") => 3,
                        _ => return Err(format!("unknown one-way piece {}", t.name)),
                    };
                    oneway[slot] = Some(t.atlas);
                    if let Some(r) = t.collision_rect {
                        oneway_rect = r;
                    }
                }
                "decoration" => {
                    decorations.insert(
                        t.name,
                        DecoTile {
                            atlas: t.atlas,
                            attach: t.attach.unwrap_or_else(|| "floor".into()),
                            light: t.light.unwrap_or(false),
                        },
                    );
                }
                "detail" => {
                    let role = match t.role.as_deref() {
                        Some("shade") => DetailRole::Shade,
                        Some("inlay") => DetailRole::Inlay,
                        Some("backwall") => DetailRole::Backwall,
                        Some("foreground") => DetailRole::Foreground,
                        other => return Err(format!("{}: unknown detail role {other:?}", t.name)),
                    };
                    details.push(DetailTile {
                        group: t.group.unwrap_or_else(|| t.name.clone()),
                        name: t.name,
                        atlas: t.atlas,
                        role,
                        level: t.level.unwrap_or(1),
                        part: t.part.unwrap_or([0, 0]),
                        depth: t.depth.unwrap_or(2),
                    });
                }
                other => return Err(format!("{}: unknown tile kind {other}", t.name)),
            }
        }
        if !terrain.iter().any(|t| t.mask == 0xFF) {
            return Err("no centre-fill terrain tile".into());
        }
        let mut ow = [[0; 2]; 4];
        for (i, o) in oneway.iter().enumerate() {
            ow[i] = o.ok_or("missing one-way platform pieces")?;
        }
        Ok(Self {
            biome: raw.biome,
            biome_name: raw.biome_name,
            texture: raw.texture,
            tile_size: raw.tile_size,
            terrain,
            oneway: ow,
            oneway_rect,
            decorations,
            details,
        })
    }

    pub fn oneway_atlas(&self, piece: RunPiece) -> [i32; 2] {
        self.oneway[match piece {
            RunPiece::Left => 0,
            RunPiece::Mid => 1,
            RunPiece::Right => 2,
            RunPiece::Single => 3,
        }]
    }

    /// Picks the terrain tile for a solid cell whose solid neighbours are `mask`.
    /// `roll` is any per-cell random number (used for weighted centre variants).
    pub fn resolve(&self, mask: u8, roll: u32) -> &TerrainTile {
        let want = reduce(mask);
        let exact: Vec<&TerrainTile> = self
            .terrain
            .iter()
            .filter(|t| reduce(t.mask) == want)
            .collect();
        if !exact.is_empty() {
            let total: u32 = exact.iter().map(|t| t.weight).sum();
            let mut r = roll % total;
            for t in &exact {
                if r < t.weight {
                    return t;
                }
                r -= t.weight;
            }
            return exact[0];
        }
        // Closest match: cardinal mismatches cost much more than diagonal ones, and a tile
        // that claims a solid neighbour where there is air (drawing a wall face into open
        // space) costs slightly more than the reverse.
        self.terrain
            .iter()
            .min_by_key(|t| {
                let tm = reduce(t.mask);
                let mut cost = 0;
                for (bit, _, _) in NEIGHBOURS {
                    let cardinal = bit & (N | E | S | W) != 0;
                    let w = if cardinal { 8 } else { 2 };
                    match (tm & bit != 0, want & bit != 0) {
                        (true, false) => cost += w + 1,
                        (false, true) => cost += w,
                        _ => {}
                    }
                }
                (cost, std::cmp::Reverse(t.weight))
            })
            .expect("catalog has terrain tiles")
    }
}

/// Small deterministic hash for per-cell randomness.
pub fn cell_hash(seed: u32, x: i32, y: i32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9;
    for v in [x as u32, y as u32] {
        h ^= v.wrapping_mul(0x85EB_CA6B);
        h = h.rotate_left(13).wrapping_mul(0xC2B2_AE35);
    }
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^ (h >> 15)
}

/// Neighbour mask of cell (x, y) given a solidity test (out-of-bounds handled by the caller).
pub fn neighbour_mask(x: i32, y: i32, solid: impl Fn(i32, i32) -> bool) -> u8 {
    NEIGHBOURS
        .iter()
        .filter(|(_, dx, dy)| solid(x + dx, y + dy))
        .fold(0, |m, (b, _, _)| m | b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUINS: &str = include_str!("../../../../godot/assets/tiles/ruins_tiles.json");
    const CRYSTAL: &str = include_str!("../../../../godot/assets/tiles/crystal_tiles.json");

    fn cat() -> TileCatalog {
        TileCatalog::from_json(RUINS).unwrap()
    }

    #[test]
    fn both_biomes_parse() {
        for j in [RUINS, CRYSTAL] {
            let c = TileCatalog::from_json(j).unwrap();
            assert_eq!(c.tile_size, [16, 16]);
            assert!(c.terrain.len() >= 20);
            assert!(c.decorations.contains_key("grass_1"));
            assert!(c.decorations.contains_key("vine_top"));
        }
        assert_eq!(cat().biome, "ruins");
    }

    #[test]
    fn json_masks_are_already_reduced() {
        for t in &cat().terrain {
            assert_eq!(reduce(t.mask), t.mask, "{}", t.name);
        }
    }

    #[test]
    fn resolves_basic_shapes() {
        let c = cat();
        let all = 0xFF;
        assert_eq!(c.resolve(E | SE | S, 0).name, "tl");
        assert_eq!(c.resolve(E | SE | S | SW | W, 0).name, "t");
        // A top edge with stray diagonals above still resolves to the top edge.
        assert_eq!(c.resolve(E | SE | S | SW | W | NE | NW, 0).name, "t");
        assert_eq!(c.resolve(all & !NW, 0).name, "inner_tl");
        assert_eq!(c.resolve(0, 0).name, "single");
        assert_eq!(c.resolve(E | W, 0).name, "strip_m");
        assert_eq!(c.resolve(N | S, 0).name, "col_m");
        assert_eq!(c.resolve(N | W | NW, 0).name, "br");
    }

    #[test]
    fn centre_variants_are_weighted() {
        let c = cat();
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        for i in 0..20_000 {
            let t = c.resolve(0xFF, cell_hash(7, i, i * 3));
            assert_eq!(t.mask, 0xFF);
            *counts.entry(t.name.clone()).or_default() += 1;
        }
        // "c" has weight 10, "c_alt1" weight 1: c must be far more common.
        assert!(counts["c"] > counts["c_alt1"] * 5, "{counts:?}");
        assert!(counts.len() >= 8, "all centre variants appear: {counts:?}");
    }

    #[test]
    fn uncovered_masks_fall_back_sensibly() {
        let c = cat();
        // Cross junction with all diagonals open: should still be a full-cardinal tile.
        let t = c.resolve(N | E | S | W, 0);
        let m = reduce(t.mask);
        assert_eq!(m & (N | E | S | W), N | E | S | W, "{}", t.name);
        // T-junction: floor continuing left/right with a pillar below.
        let t = c.resolve(E | W | S, 0);
        assert_eq!(
            reduce(t.mask) & N,
            0,
            "no grass-less wall face on top: {}",
            t.name
        );
    }

    #[test]
    fn oneway_runs() {
        let c = cat();
        assert_eq!(c.oneway_atlas(RunPiece::of(false, false)), [3, 3]);
        assert_eq!(c.oneway_atlas(RunPiece::of(false, true)), [0, 3]);
        assert_eq!(c.oneway_atlas(RunPiece::of(true, true)), [1, 3]);
        assert_eq!(c.oneway_atlas(RunPiece::of(true, false)), [2, 3]);
        assert_eq!(c.oneway_rect, [0.0, 0.0, 16.0, 6.0]);
    }

    #[test]
    fn neighbour_mask_works() {
        let m = neighbour_mask(0, 0, |x, y| y > 0 || x > 0);
        assert_eq!(m, NE | E | SE | S | SW);
    }
}
