//! What a photo must not give away. The camera leaves the usual view, so it could look into places the
//! player knows nothing of: rooms behind closed gates and secret walls. Those are drawn as solid rock.

use std::collections::HashSet;

use crate::logic::math::{Rect, V2};
use crate::logic::zone::{TILE, ZoneDef};

pub type Cell = (i32, i32);

fn at(p: V2) -> Cell {
    ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32)
}

const NEXT: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// The cells of `z` to be drawn as rock: every pocket of open cells that has no way to the player at
/// `feet` through open air (a closed gate, `shut`, and a secret wall are walls) and of which nothing is in
/// the `usual` view. With it go the gates between such pockets.
pub fn veiled(z: &ZoneDef, feet: V2, shut: &[Cell], usual: Rect) -> HashSet<Cell> {
    let inside = |(x, y): Cell| x >= 0 && y >= 0 && x < z.width && y < z.height;
    let shut: HashSet<Cell> = shut.iter().copied().collect();
    // (In a secret passage it is no wall: one sees both its ends.)
    let body = [4.0, 20.0].map(|up| at(feet - V2::new(0.0, up)));
    let mut passage = HashSet::new();
    let mut todo: Vec<Cell> = body.into_iter().filter(|c| z.hidden(c.0, c.1)).collect();
    while let Some(c) = todo.pop() {
        if passage.insert(c) {
            let near = NEXT.map(|d| (c.0 + d.0, c.1 + d.1));
            todo.extend(near.into_iter().filter(|c| z.hidden(c.0, c.1)));
        }
    }
    let open = |c: Cell| {
        inside(c)
            && !z.solid(c.0, c.1)
            && !shut.contains(&c)
            && (!z.hidden(c.0, c.1) || passage.contains(&c))
    };
    let known = |c: Cell| {
        let r = Rect::new(c.0 as f32 * TILE, c.1 as f32 * TILE, TILE, TILE);
        body.contains(&c) || r.intersects(&usual)
    };
    let mut seen = HashSet::new();
    let mut out = HashSet::new();
    for y in 0..z.height {
        for x in 0..z.width {
            if !open((x, y)) || !seen.insert((x, y)) {
                continue;
            }
            let mut pocket = vec![(x, y)];
            let mut i = 0;
            let mut mine = false;
            while let Some(&c) = pocket.get(i) {
                i += 1;
                mine |= known(c);
                for d in NEXT {
                    let n = (c.0 + d.0, c.1 + d.1);
                    if open(n) && seen.insert(n) {
                        pocket.push(n);
                    }
                }
            }
            if !mine {
                out.extend(pocket);
            }
        }
    }
    // A gate one would see only from in there.
    let mut left: HashSet<Cell> = shut.iter().copied().filter(|c| inside(*c)).collect();
    while let Some(&first) = left.iter().next() {
        left.remove(&first);
        let mut gate = vec![first];
        let mut i = 0;
        while let Some(&c) = gate.get(i) {
            i += 1;
            for d in NEXT {
                let n = (c.0 + d.0, c.1 + d.1);
                if left.remove(&n) {
                    gate.push(n);
                }
            }
        }
        let beside = |c: &Cell| NEXT.map(|d| (c.0 + d.0, c.1 + d.1));
        let from_here = gate
            .iter()
            .any(|c| known(*c) || beside(c).iter().any(|n| open(*n) && !out.contains(n)));
        if !from_here {
            out.extend(gate);
        }
    }
    out
}

/// Whether the point `p` lies in a veiled pocket.
pub fn hides(veil: &HashSet<Cell>, p: V2) -> bool {
    veil.contains(&at(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::photo::{Camera, view_of};
    use crate::logic::world::WorldDef;
    use crate::logic::zone::ObjKind;

    fn world() -> WorldDef {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        WorldDef::load_dir(std::path::Path::new(dir)).unwrap_or_else(|e| panic!("{}", e.join("\n")))
    }

    /// Closed gates fill their cell and the two over it (`nodes/props.rs`).
    fn gates(z: &ZoneDef) -> Vec<Cell> {
        z.objects_of(|k| matches!(k, ObjKind::Gate(_)))
            .flat_map(|o| (0..3).map(move |d| (o.cell.0, o.cell.1 - d)))
            .collect()
    }

    fn flood(z: &ZoneDef, from: Cell, shut: &[Cell]) -> HashSet<Cell> {
        let mut seen = HashSet::from([from]);
        let mut todo = vec![from];
        while let Some(c) = todo.pop() {
            for d in NEXT {
                let (x, y) = (c.0 + d.0, c.1 + d.1);
                let out = x < 0 || y < 0 || x >= z.width || y >= z.height;
                if !out
                    && !z.solid(x, y)
                    && !z.hidden(x, y)
                    && !shut.contains(&(x, y))
                    && seen.insert((x, y))
                {
                    todo.push((x, y));
                }
            }
        }
        seen
    }

    /// In every zone, from its spawn: what the camera can come to see is the player's own air, or was
    /// partly in the usual view, or is veiled; and some zones do have something to veil.
    #[test]
    fn no_zone_gives_a_secret_away() {
        let w = world();
        let (mut secrets, mut hid) = (0, 0);
        for z in w.zones.values() {
            let shut = gates(z);
            let mine = flood(z, at(z.spawn - V2::new(0.0, 4.0)), &shut);
            // (Every spot one can stand on, thinned out.)
            let spots = mine
                .iter()
                .filter(|(x, y)| z.solid(*x, *y + 1) && (x + 3 * y) % 11 == 0);
            for &(x, y) in spots.take(40) {
                let feet = V2::new((x as f32 + 0.5) * TILE, (y + 1) as f32 * TILE);
                let cam = Camera::new(feet - V2::new(0.0, 16.0), z.pixel_size());
                let usual = cam.usual();
                let veil = veiled(z, feet, &shut, usual);
                let window = cam.window();
                for cy in 0..z.height {
                    for cx in 0..z.width {
                        let r = Rect::new(cx as f32 * TILE, cy as f32 * TILE, TILE, TILE);
                        let c = (cx, cy);
                        if z.solid(cx, cy) || z.hidden(cx, cy) {
                            assert!(!veil.contains(&c));
                            continue;
                        }
                        if veil.contains(&c) {
                            assert!(!mine.contains(&c), "{}: {c:?} is known", z.id);
                            assert!(!r.intersects(&usual), "{}: {c:?} was in view", z.id);
                            hid += 1;
                        } else if r.intersects(&window) && !shut.contains(&c) && !mine.contains(&c)
                        {
                            let pocket = flood(z, c, &shut);
                            let seen = pocket.iter().any(|(x, y)| {
                                Rect::new(*x as f32 * TILE, *y as f32 * TILE, TILE, TILE)
                                    .intersects(&usual)
                            });
                            assert!(seen, "{}: {c:?} shows from {feet:?}", z.id);
                        }
                    }
                }
            }
            secrets += usize::from(z.objects.iter().any(|o| o.kind == ObjKind::Hidden));
        }
        assert!(secrets >= 5, "{secrets} zones with secret walls");
        assert!(hid > 0, "nothing to hide anywhere");
    }

    fn zone(rows: &[&str]) -> ZoneDef {
        let w = rows[0].len();
        let src = format!(
            "zone t\nname T\nbiome ruins\nmap 0 0\nstart\nlegend G gate clear\ngrid\n{}\nend\n",
            rows.join("\n")
        );
        let z = ZoneDef::parse(&src).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(z.width as usize, w);
        z
    }

    #[test]
    fn gates_and_secret_walls_are_walls_until_one_is_through() {
        // Forty cells wide: the right part is out of a view made narrow for the test.
        let rows = [
            "########################################",
            "#.........#.........#........#.........#",
            "#.........G.........?........G.........#",
            "#.........#.........?........#.........#",
            "#.P.......#.........?........#.........#",
            "########################################",
            "########################################",
        ];
        let rows: Vec<String> = rows
            .iter()
            .enumerate()
            .map(|(y, r)| {
                // (A gate stands on the floor and is three high.)
                if (1..=4).contains(&y) {
                    let g = if y == 4 { "G" } else { "." };
                    let mut c: Vec<char> = r.chars().collect();
                    for x in [10, 29] {
                        c[x] = if y == 1 {
                            '#'
                        } else {
                            g.chars().next().unwrap()
                        };
                    }
                    c.into_iter().collect()
                } else {
                    (*r).to_owned()
                }
            })
            .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let z = zone(&rows);
        let shut = gates(&z);
        assert_eq!(shut.len(), 6);
        let usual = Rect::new(0.0, 0.0, 60.0, 100.0);
        let feet = z.spawn;
        let v = veiled(&z, feet, &shut, usual);
        assert!(v.contains(&(15, 4)) && v.contains(&(25, 4)) && v.contains(&(35, 4)));
        assert!(!v.contains(&(5, 4)));
        // The gate before one shows, the one between two pockets doesn't.
        assert!(!v.contains(&(10, 4)) && v.contains(&(29, 4)) && v.contains(&(29, 2)));
        assert!(hides(&v, V2::new(15.5 * TILE, 4.5 * TILE)));
        // Open, the next room is known; the secret one stays a secret.
        let first: Vec<Cell> = shut.iter().copied().filter(|c| c.0 != 10).collect();
        let v = veiled(&z, feet, &first, usual);
        assert!(!v.contains(&(15, 4)) && v.contains(&(25, 4)));
        // From within the passage both its ends are open.
        let v = veiled(&z, V2::new(20.5 * TILE, 5.0 * TILE), &first, usual);
        assert!(!v.contains(&(25, 4)) && v.contains(&(35, 4)));
        // A pocket partly in the usual view is no secret.
        let wide = view_of(V2::new(320.0, 60.0));
        assert!(veiled(&z, feet, &shut, wide).is_empty());
    }
}
