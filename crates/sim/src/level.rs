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
    /// Per column of tiles, the top of the lowest one to stand on (none: `NEG_INFINITY`). Below that there is only
    /// the way out of the zone.
    pub deepest: Vec<f32>,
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
        lvl.deepest = (0..z.width)
            .map(|x| {
                let low = (0..z.height).rev().find(|y| z.standable(x, *y));
                low.map_or(f32::NEG_INFINITY, |y| y as f32 * TILE)
            })
            .collect();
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

    /// The way (-1 / 1) for a scripted fighter at `feet` to get down to `foe`, if that is right under
    /// the floor it stands on. Walking towards it would end over its head: too far away for a blade,
    /// and nothing drops through a floor. `off`: it was on its way off already. `None`: no need, or none.
    pub fn down_to(&self, feet: V2, on_floor: bool, foe: V2, off: Option<f32>) -> Option<f32> {
        // Out of a blade's reach, and nearly overhead.
        const DEEP: f32 = 40.0;
        const OVER: f32 = 14.0;
        let d = foe - feet;
        if d.y <= DEEP {
            None
        } else if !on_floor {
            off
        } else if d.x.abs() <= OVER || off.is_some() {
            self.step_off(feet)
        } else {
            None
        }
    }

    /// Standing at `feet`: which way (-1 / 1) leads off the nearer open end of this floor or
    /// ledge, `None` where both ends run into a wall. Ledges have no drop-through, so someone
    /// who wants to get below one has to walk off it.
    pub fn step_off(&self, feet: V2) -> Option<f32> {
        // Half a body, and the room it needs past the end.
        const HALF: f32 = 6.0;
        const TALL: f32 = 24.0;
        let same_top = |r: &&Rect| (r.pos.y - feet.y).abs() < 2.0;
        let (mut l, mut r) = (feet.x - HALF, feet.x + HALF);
        let floor: Vec<&Rect> = self
            .solids
            .iter()
            .chain(&self.platforms)
            .filter(same_top)
            .collect();
        // Runs that touch (rock beside a ledge) are one floor.
        let mut under = false;
        while let Some(f) = floor.iter().find(|f| {
            let (a, b) = (f.pos.x, f.pos.x + f.size.x);
            a <= r && b >= l && (a < l || b > r)
        }) {
            // The first run found sets the ends: a body over an edge stands past them.
            let (a, b) = (f.pos.x, f.pos.x + f.size.x);
            (l, r) = if under { (l.min(a), r.max(b)) } else { (a, b) };
            under = true;
        }
        if !under {
            return None;
        }
        // Nothing in the way from here to just past the end.
        let open = |x: f32| {
            let (a, b) = (feet.x.min(x) - HALF, feet.x.max(x) + HALF);
            let way = Rect::new(a, feet.y - TALL, b - a, TALL - 2.0);
            !self.solids.iter().any(|s| s.intersects(&way))
        };
        [(-1.0, feet.x - l, l - HALF), (1.0, r - feet.x, r + HALF)]
            .into_iter()
            .filter(|(_, _, past)| open(*past))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(dir, ..)| dir)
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
        assert_eq!(l.deepest, [48.0; 6]);
        assert!(l.ground_below(V2::new(24.0, 0.0)).is_some());
        assert_eq!(l.platforms, vec![Rect::new(32.0, 48.0, 32.0, 16.0)]);
    }

    #[test]
    fn steps_off_the_nearer_open_end() {
        let z = ZoneDef::parse(
            "zone t\nbiome ruins\nmap 0 0\ngrid\n############\n#..........#\n#..........#\n\
             #..==##==..#\n#..........#\n#..........#\n#====......#\n#P.E.......#\n############\nend\n",
        )
        .unwrap();
        let l = Level::from_zone(&z);
        let at = |x: f32, row: f32| V2::new(x * TILE, row * TILE);
        // Ledge, rock and ledge side by side are one floor from column 3 to 9.
        assert_eq!(l.step_off(at(4.0, 3.0)), Some(-1.0));
        assert_eq!(l.step_off(at(7.5, 3.0)), Some(1.0));
        // Standing over the edge itself (feet past the last tile, half the body still on it).
        assert_eq!(l.step_off(at(2.8, 3.0)), Some(-1.0));
        assert_eq!(l.step_off(at(9.2, 3.0)), Some(1.0));
        // A ledge against the wall: only the far end is open, however near the wall is.
        assert_eq!(l.step_off(at(1.5, 6.0)), Some(1.0));
        // The zone's floor runs from wall to wall; in the air there is nothing to step off.
        assert_eq!(l.step_off(at(5.0, 8.0)), None);
        assert_eq!(l.step_off(at(5.0, 1.5)), None);
    }

    /// The scaffold in Mossgate Walk where the test fighter stood still over a bloomspitter.
    #[test]
    fn a_fighter_over_a_foe_walks_off_the_scaffold() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        let text = std::fs::read_to_string(dir.join("mossgate_walk.zone")).unwrap();
        let l = Level::from_zone(&ZoneDef::parse(&text).unwrap());
        let (me, foe) = (V2::new(473.0, 272.0), V2::new(471.0, 336.0));
        assert_eq!(l.down_to(me, true, foe, None), Some(-1.0));
        // On its way it goes on, also in the air, until the foe is in reach.
        let edge = V2::new(460.0, 272.0);
        assert_eq!(l.down_to(edge, true, foe, Some(-1.0)), Some(-1.0));
        assert_eq!(l.down_to(edge, false, foe, Some(-1.0)), Some(-1.0));
        let low = V2::new(450.0, 300.0);
        assert_eq!(l.down_to(low, false, foe, Some(-1.0)), None);
        // One that isn't overhead yet walks on towards it.
        assert_eq!(l.down_to(V2::new(530.0, 272.0), true, foe, None), None);
    }
}
