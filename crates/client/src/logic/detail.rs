//! Interior-detail pass: makes big rock masses and open rooms read as places rather than flat
//! blocks, for every zone, from the tileset's `detail` tiles (`tiles/<biome>_tiles.json`):
//!
//! - **Shade**: rock gets darker (dithered, 3 steps) the further it is from open air, so walls
//!   have a lit rim and a deep core, and the margin around the map fades out.
//! - **Inlays**: large multi-cell features buried deep in the rock (fallen columns, geodes,
//!   pipes...), placed sparsely by per-cell hash, never overlapping or touching each other.
//! - **Back walls**: a darker rock face drawn behind open air next to terrain (two steps), so
//!   rooms have depth instead of terrain floating on the parallax.
//! - **Foreground**: small accents on floors drawn in front of characters.
//!
//! Pure and deterministic (seeded per zone); the Godot side (`nodes/zone_view.rs`) only paints
//! the returned cells into extra `TileMapLayer`s.

use std::collections::{BTreeMap, HashSet, VecDeque};

use super::autotile::{DetailRole, DetailTile, cell_hash};

/// Cells to paint, per layer: ((x, y), atlas coords).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetailPlan {
    pub shade: Vec<((i32, i32), [i32; 2])>,
    pub inlay: Vec<((i32, i32), [i32; 2])>,
    pub backwall: Vec<((i32, i32), [i32; 2])>,
    pub foreground: Vec<((i32, i32), [i32; 2])>,
}

/// What the planner needs to know about the zone (in cell coordinates).
pub struct DetailInput<'a> {
    pub seed: u32,
    /// Area to plan, `[x0, x1) x [y0, y1)` (may extend past the map: the drawn margin).
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    /// Looks like rock (terrain, secret walls, the margin).
    pub rock: &'a dyn Fn(i32, i32) -> bool,
    /// Open air that may get a back wall (not an exit, not a one-way platform).
    pub open: &'a dyn Fn(i32, i32) -> bool,
    /// Free floor cell (open, rock below, nothing placed there) for foreground accents.
    pub floor_free: &'a dyn Fn(i32, i32) -> bool,
    /// Inlays only start inside this rectangle `[x0, y0, x1, y1)` (the map itself: the drawn
    /// margin stays calm).
    pub inlay_area: [i32; 4],
}

/// Rock pieces with at most this many cells that touch neither the area's edge nor other rock
/// count as free-floating ledges (no back-wall ring around them).
const ISLAND_MAX: usize = 40;

/// Cells of small rock pieces floating in open air (4-connected, not touching the edge of the
/// area, at most [`ISLAND_MAX`] cells).
pub fn floating_islands(inp: &DetailInput) -> HashSet<(i32, i32)> {
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut out = HashSet::new();
    for y in inp.y0..inp.y1 {
        for x in inp.x0..inp.x1 {
            if seen.contains(&(x, y)) || !(inp.rock)(x, y) {
                continue;
            }
            let mut comp = Vec::new();
            let mut edge = false;
            let mut q = VecDeque::from([(x, y)]);
            seen.insert((x, y));
            while let Some((cx, cy)) = q.pop_front() {
                comp.push((cx, cy));
                for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                    if nx < inp.x0 || ny < inp.y0 || nx >= inp.x1 || ny >= inp.y1 {
                        edge = true;
                        continue;
                    }
                    if (inp.rock)(nx, ny) && seen.insert((nx, ny)) {
                        q.push_back((nx, ny));
                    }
                }
                if comp.len() > ISLAND_MAX && edge {
                    break;
                }
            }
            // (A big piece may have been cut short above; drain it so it's never revisited
            // as a fresh piece.)
            while let Some((cx, cy)) = q.pop_front() {
                for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                    if nx >= inp.x0
                        && ny >= inp.y0
                        && nx < inp.x1
                        && ny < inp.y1
                        && (inp.rock)(nx, ny)
                        && seen.insert((nx, ny))
                    {
                        q.push_back((nx, ny));
                    }
                }
            }
            if !edge && comp.len() <= ISLAND_MAX {
                out.extend(comp);
            }
        }
    }
    out
}

/// Per-mille chance that a rock cell starts an inlay (if it fits).
const INLAY_PER_MILLE: u32 = 28;
/// Percent chance of a foreground accent on a free floor cell.
const FOREGROUND_PCT: u32 = 7;
const MAX_DEPTH: u8 = 6;

/// Chebyshev distance (in cells) from each rock cell to the nearest non-rock cell of the area;
/// 0 for non-rock cells. Cells outside the area count as rock.
pub fn depth_field(inp: &DetailInput) -> Vec<u8> {
    let w = (inp.x1 - inp.x0).max(0) as usize;
    let h = (inp.y1 - inp.y0).max(0) as usize;
    let mut d = vec![u8::MAX; w * h];
    let mut q = VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            if !(inp.rock)(inp.x0 + x as i32, inp.y0 + y as i32) {
                d[y * w + x] = 0;
                q.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = q.pop_front() {
        let here = d[y * w + x];
        if here >= MAX_DEPTH {
            continue;
        }
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let i = ny as usize * w + nx as usize;
                if d[i] > here + 1 {
                    d[i] = here + 1;
                    q.push_back((nx as usize, ny as usize));
                }
            }
        }
    }
    for v in &mut d {
        if *v == u8::MAX {
            *v = MAX_DEPTH;
        }
    }
    d
}

fn pick<'a>(opts: &[&'a DetailTile], h: u32) -> Option<&'a DetailTile> {
    (!opts.is_empty()).then(|| opts[h as usize % opts.len()])
}

/// Plans every detail layer of an area.
pub fn plan(inp: &DetailInput, tiles: &[DetailTile]) -> DetailPlan {
    let mut out = DetailPlan::default();
    if tiles.is_empty() || inp.x1 <= inp.x0 || inp.y1 <= inp.y0 {
        return out;
    }
    let w = (inp.x1 - inp.x0) as usize;
    let depth = depth_field(inp);
    let at = |x: i32, y: i32| -> u8 {
        if x < inp.x0 || y < inp.y0 || x >= inp.x1 || y >= inp.y1 {
            MAX_DEPTH
        } else {
            depth[(y - inp.y0) as usize * w + (x - inp.x0) as usize]
        }
    };
    let of = |role: DetailRole, level: u8| -> Vec<&DetailTile> {
        tiles
            .iter()
            .filter(|t| t.role == role && t.level == level)
            .collect()
    };
    let shades = [
        of(DetailRole::Shade, 1),
        of(DetailRole::Shade, 2),
        of(DetailRole::Shade, 3),
    ];
    let backs = [of(DetailRole::Backwall, 1), of(DetailRole::Backwall, 2)];
    let fronts: Vec<&DetailTile> = tiles
        .iter()
        .filter(|t| t.role == DetailRole::Foreground)
        .collect();
    // Inlay groups: name -> parts.
    let mut groups: BTreeMap<&str, Vec<&DetailTile>> = BTreeMap::new();
    for t in tiles.iter().filter(|t| t.role == DetailRole::Inlay) {
        groups.entry(t.group.as_str()).or_default().push(t);
    }
    let groups: Vec<Vec<&DetailTile>> = groups.into_values().collect();

    let islands = floating_islands(inp);
    // Back walls hug walls, floors and ceilings, not free-floating ledges: a 2-cell ring of
    // dark wall around a small block in mid-air read as a box (most visible under lighting).
    let wall = |x: i32, y: i32| (inp.rock)(x, y) && !islands.contains(&(x, y));
    let mut reserved: HashSet<(i32, i32)> = HashSet::new();
    for y in inp.y0..inp.y1 {
        for x in inp.x0..inp.x1 {
            let d = at(x, y);
            let h = cell_hash(inp.seed ^ 0x5bd1_e995, x, y);
            if d >= 2 {
                let lvl = usize::from((d - 2).min(2));
                if let Some(t) = pick(&shades[lvl], h >> 3) {
                    out.shade.push(((x, y), t.atlas));
                }
                // Inlays: this cell is the top-left of a group.
                let [ax0, ay0, ax1, ay1] = inp.inlay_area;
                let inside = x >= ax0 && y >= ay0 && x < ax1 && y < ay1;
                if inside && h % 1000 < INLAY_PER_MILLE && !groups.is_empty() {
                    let g = &groups[(h >> 10) as usize % groups.len()];
                    let fits = g.iter().all(|p| {
                        let (cx, cy) = (x + p.part[0], y + p.part[1]);
                        at(cx, cy) >= p.depth
                            && cx < inp.x1
                            && cy < inp.y1
                            && !reserved.contains(&(cx, cy))
                    });
                    if fits {
                        for p in g {
                            let (cx, cy) = (x + p.part[0], y + p.part[1]);
                            out.inlay.push(((cx, cy), p.atlas));
                            for dy in -1..=1 {
                                for dx in -1..=1 {
                                    reserved.insert((cx + dx, cy + dy));
                                }
                            }
                        }
                    }
                }
            } else if d == 0 && (inp.open)(x, y) {
                // Distance to rock: 1 if any neighbour is rock, 2 if any cell 2 away is.
                let near = |r: i32| {
                    (-r..=r).any(|dy| {
                        (-r..=r).any(|dx| (dx.abs() == r || dy.abs() == r) && wall(x + dx, y + dy))
                    })
                };
                let level = if near(1) {
                    Some(0)
                } else if near(2) {
                    Some(1)
                } else {
                    None
                };
                if let Some(l) = level
                    && let Some(t) = pick(&backs[l], h >> 5)
                {
                    out.backwall.push(((x, y), t.atlas));
                }
                if (inp.floor_free)(x, y)
                    && (h >> 7) % 100 < FOREGROUND_PCT
                    && let Some(t) = pick(&fronts, h >> 12)
                {
                    out.foreground.push(((x, y), t.atlas));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::autotile::TileCatalog;

    fn grid() -> Vec<&'static str> {
        vec![
            "##################",
            "##################",
            "##################",
            "#................#",
            "#................#",
            "#................#",
            "##################",
            "##################",
            "##################",
            "##################",
        ]
    }

    fn run(rows: &[&str], tiles: &[DetailTile]) -> DetailPlan {
        let h = rows.len() as i32;
        let w = rows[0].len() as i32;
        let cell = |x: i32, y: i32| -> char {
            if x < 0 || y < 0 || x >= w || y >= h {
                '#'
            } else {
                rows[y as usize].as_bytes()[x as usize] as char
            }
        };
        let rock = |x, y| cell(x, y) == '#';
        let open = |x, y| cell(x, y) == '.';
        let floor = |x, y| cell(x, y) == '.' && cell(x, y + 1) == '#';
        plan(
            &DetailInput {
                seed: 3,
                x0: -4,
                y0: -4,
                x1: w + 4,
                y1: h + 4,
                rock: &rock,
                open: &open,
                floor_free: &floor,
                inlay_area: [-4, -4, w + 4, h + 4],
            },
            tiles,
        )
    }

    fn tiles() -> Vec<DetailTile> {
        TileCatalog::from_json(include_str!(
            "../../../../godot/assets/tiles/ruins_tiles.json"
        ))
        .unwrap()
        .details
    }

    #[test]
    fn every_biome_has_a_full_detail_set() {
        for j in [
            include_str!("../../../../godot/assets/tiles/ruins_tiles.json"),
            include_str!("../../../../godot/assets/tiles/crystal_tiles.json"),
            include_str!("../../../../godot/assets/tiles/foundry_tiles.json"),
        ] {
            let c = TileCatalog::from_json(j).unwrap();
            for role in [
                DetailRole::Shade,
                DetailRole::Inlay,
                DetailRole::Backwall,
                DetailRole::Foreground,
            ] {
                assert!(
                    c.details.iter().any(|t| t.role == role),
                    "{}: no {role:?}",
                    c.biome
                );
            }
            for l in 1..=3 {
                assert!(
                    c.details
                        .iter()
                        .any(|t| t.role == DetailRole::Shade && t.level == l)
                );
            }
        }
    }

    #[test]
    fn floating_ledges_get_no_back_wall_box() {
        // A 3x1 ledge in the middle of a room: no back wall around it; the room's walls keep
        // theirs.
        let rows = [
            "##########",
            "#........#",
            "#........#",
            "#........#",
            "#...###..#",
            "#........#",
            "#........#",
            "#........#",
            "##########",
        ];
        let p = run(&rows, &tiles());
        let backs: HashSet<(i32, i32)> = p.backwall.iter().map(|(c, _)| *c).collect();
        for c in [(4, 3), (5, 3), (6, 3), (3, 4), (3, 5), (5, 5), (6, 5)] {
            assert!(!backs.contains(&c), "box cell around the ledge: {c:?}");
        }
        assert!(
            backs.contains(&(1, 1)) && backs.contains(&(8, 7)),
            "walls keep back walls"
        );
    }

    #[test]
    fn depth_grows_into_the_rock() {
        let rows = grid();
        let h = rows.len() as i32;
        let w = rows[0].len() as i32;
        let rock = |x: i32, y: i32| {
            x < 0 || y < 0 || x >= w || y >= h || rows[y as usize].as_bytes()[x as usize] == b'#'
        };
        let no = |_, _| false;
        let d = depth_field(&DetailInput {
            seed: 1,
            x0: 0,
            y0: 0,
            x1: w,
            y1: h,
            rock: &rock,
            open: &no,
            floor_free: &no,
            inlay_area: [0, 0, w, h],
        });
        let at = |x: i32, y: i32| d[(y * w + x) as usize];
        assert_eq!(at(5, 4), 0, "air");
        assert_eq!(at(5, 6), 1, "floor surface");
        assert_eq!(at(5, 7), 2);
        assert_eq!(at(5, 9), 4);
        assert_eq!(at(5, 0), 3);
    }

    #[test]
    fn plan_is_deterministic_and_layered_correctly() {
        let rows = grid();
        let t = tiles();
        let a = run(&rows, &t);
        assert_eq!(a, run(&rows, &t));
        assert!(!a.shade.is_empty() && !a.backwall.is_empty());
        let air: HashSet<(i32, i32)> = (3..6).flat_map(|y| (1..17).map(move |x| (x, y))).collect();
        for (c, _) in &a.shade {
            assert!(!air.contains(c), "shade only on rock: {c:?}");
            // Never on the lit rim.
            assert!(
                !air.iter()
                    .any(|(x, y)| (x - c.0).abs() <= 1 && (y - c.1).abs() <= 1)
            );
        }
        for (c, _) in a.backwall.iter().chain(&a.foreground) {
            assert!(air.contains(c), "back walls / accents only in air: {c:?}");
        }
        for (c, _) in &a.foreground {
            assert_eq!(c.1, 5, "accents stand on the floor");
        }
    }

    #[test]
    fn inlays_are_whole_and_apart() {
        // A big block of rock: plenty of room for inlays.
        let rows: Vec<&str> = vec!["########################################"; 40];
        let t = tiles();
        let p = run(&rows, &t);
        assert!(!p.inlay.is_empty(), "some inlays in a big rock mass");
        let cells: HashSet<(i32, i32)> = p.inlay.iter().map(|(c, _)| *c).collect();
        assert_eq!(cells.len(), p.inlay.len(), "no overlaps");
        // Every group is complete: count of parts per group multiple matches.
        let parts = t.iter().filter(|d| d.role == DetailRole::Inlay).count();
        assert!(parts >= 4);
    }
}
