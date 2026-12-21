//! ASCII test levels. Real levels will move to Godot TileMapLayer scenes; this keeps a playable
//! test map without any art or editor work, and is unit-testable.
//!
//! Legend: `#` solid, `=` one-way platform, `P` player spawn, `E` enemy spawn, `C` treasure chest,
//! `S` checkpoint shrine, anything else empty.

use super::math::{Rect, V2};

pub const TILE: f32 = 16.0;

pub const TEST_LEVEL: &str = r"
################################################################################
#..............................................................................#
#..............................................................................#
#..............................................................................#
#..............................................................................#
#..............................................................................#
#....................................=====.....................................#
#..............................................................................#
#..........................=====..............=====...............E............#
#.....................................................................######...#
#.................#####.........................E..............................#
#...................................=======..................=====.............#
#.........====.........................................####....................#
#...........................E..................................................#
#.....P.............................C........#####.......................E......#
#.................................######.........................#####.........#
#...........######.................................E...........................#
#..............................................................................#
#......E..............C.......S..........................######................#
################################################################################
################################################################################
";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Level {
    pub width: usize,
    pub height: usize,
    /// Solid blocks (horizontal runs merged).
    pub solids: Vec<Rect>,
    /// One-way platforms (horizontal runs merged).
    pub platforms: Vec<Rect>,
    /// Feet position of the player spawn.
    pub spawn: V2,
    /// Feet positions of enemy spawns, in map order (index = stable entity id).
    pub enemy_spawns: Vec<V2>,
    /// Feet positions of treasure chests, in map order.
    pub chests: Vec<V2>,
    /// Feet positions of checkpoint shrines, in map order.
    pub checkpoints: Vec<V2>,
}

impl Level {
    pub fn parse(src: &str) -> Self {
        let rows: Vec<&str> = src.lines().filter(|l| !l.trim().is_empty()).collect();
        let mut lvl = Level {
            height: rows.len(),
            width: rows.iter().map(|r| r.chars().count()).max().unwrap_or(0),
            ..Default::default()
        };
        for (y, row) in rows.iter().enumerate() {
            let chars: Vec<char> = row.chars().collect();
            let mut x = 0;
            while x < chars.len() {
                let c = chars[x];
                match c {
                    '#' | '=' => {
                        let start = x;
                        while x < chars.len() && chars[x] == c {
                            x += 1;
                        }
                        let r = Rect::new(
                            start as f32 * TILE,
                            y as f32 * TILE,
                            (x - start) as f32 * TILE,
                            TILE,
                        );
                        if c == '#' {
                            lvl.solids.push(r);
                        } else {
                            lvl.platforms.push(r);
                        }
                        continue;
                    }
                    'P' => lvl.spawn = feet_of(x, y),
                    'E' => lvl.enemy_spawns.push(feet_of(x, y)),
                    'C' => lvl.chests.push(feet_of(x, y)),
                    'S' => lvl.checkpoints.push(feet_of(x, y)),
                    _ => {}
                }
                x += 1;
            }
        }
        lvl
    }

    pub fn pixel_size(&self) -> V2 {
        V2::new(self.width as f32 * TILE, self.height as f32 * TILE)
    }
}

fn feet_of(x: usize, y: usize) -> V2 {
    V2::new((x as f32 + 0.5) * TILE, (y as f32 + 1.0) * TILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_small_map() {
        let l = Level::parse("\n#....#\n#P.E.#\n##==##\n");
        assert_eq!((l.width, l.height), (6, 3));
        assert_eq!(l.spawn, V2::new(1.5 * TILE, 2.0 * TILE));
        assert_eq!(l.enemy_spawns, vec![V2::new(3.5 * TILE, 2.0 * TILE)]);
        // Rows 0,1 each have two single '#'; row 2 has "##" twice.
        assert_eq!(l.solids.len(), 6);
        assert_eq!(l.platforms, vec![Rect::new(32.0, 32.0, 32.0, 16.0)]);
    }

    #[test]
    fn test_level_is_valid() {
        let l = Level::parse(TEST_LEVEL);
        assert!(l.spawn != V2::ZERO);
        assert!(l.enemy_spawns.len() >= 3);
        assert!(l.width >= 40 && l.height >= 15);
        assert!(!l.chests.is_empty() && !l.checkpoints.is_empty());
        let c = Level::parse("\n#C.S#\n#####\n");
        assert_eq!(c.chests, vec![V2::new(1.5 * TILE, TILE)]);
        assert_eq!(c.checkpoints, vec![V2::new(3.5 * TILE, TILE)]);
    }
}
