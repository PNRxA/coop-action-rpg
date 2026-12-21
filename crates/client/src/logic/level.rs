//! Collision summary of the current zone: merged solid / one-way rectangles, size and spawn.
//! Built from a [`ZoneDef`] (the zone files in `godot/levels/` are the source of truth); used by
//! engine-free code that needs the level geometry, e.g. loot pickup physics.

use super::math::{Rect, V2};
use super::zone::{Cell, ZoneDef};

pub use super::zone::TILE;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Level {
    pub width: usize,
    pub height: usize,
    /// Solid blocks (horizontal runs merged).
    pub solids: Vec<Rect>,
    /// One-way platforms (horizontal runs merged).
    pub platforms: Vec<Rect>,
    /// Feet position of the zone's default player spawn.
    pub spawn: V2,
}

impl Level {
    pub fn from_zone(z: &ZoneDef) -> Self {
        let mut lvl = Level {
            width: z.width as usize,
            height: z.height as usize,
            spawn: z.spawn,
            ..Default::default()
        };
        for y in 0..z.height {
            let mut x = 0;
            while x < z.width {
                let c = z.cell(x, y);
                if c == Cell::Air {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < z.width && z.cell(x, y) == c {
                    x += 1;
                }
                let r = Rect::new(
                    start as f32 * TILE,
                    y as f32 * TILE,
                    (x - start) as f32 * TILE,
                    TILE,
                );
                if c == Cell::Solid {
                    lvl.solids.push(r);
                } else {
                    lvl.platforms.push(r);
                }
            }
        }
        lvl
    }

    /// Top of the first solid floor at or below `p`, if any (one-way platforms don't count:
    /// falling projectiles go through them).
    pub fn ground_below(&self, p: V2) -> Option<f32> {
        self.solids
            .iter()
            .filter(|r| r.pos.x <= p.x && p.x < r.pos.x + r.size.x && r.pos.y + r.size.y > p.y)
            .map(|r| r.pos.y.max(p.y))
            .min_by(f32::total_cmp)
    }

    pub fn pixel_size(&self) -> V2 {
        V2::new(self.width as f32 * TILE, self.height as f32 * TILE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_runs() {
        let z = ZoneDef::parse(
            "zone t\nbiome ruins\nmap 0 0\ngrid\n######\n#....#\n#P.E.#\n##==##\nend\n",
        )
        .unwrap();
        let l = Level::from_zone(&z);
        assert_eq!((l.width, l.height), (6, 4));
        assert_eq!(l.spawn, V2::new(1.5 * TILE, 3.0 * TILE));
        // Row 0 one run, rows 1-2 two singles each, row 3 "##" twice.
        assert_eq!(l.solids.len(), 7);
        assert!(l.ground_below(V2::new(24.0, 0.0)).is_some());
        assert_eq!(l.platforms, vec![Rect::new(32.0, 48.0, 32.0, 16.0)]);
    }
}
