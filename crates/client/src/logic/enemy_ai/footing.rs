//! What a brain may know of the terrain around it ([`super::Sense::footing`]): lines of sight and
//! places to stand. Only the kinds that ask for it get it ([`super::EnemyDef::needs_footing`]).

use super::super::math::{Rect, V2};

/// Whether the segment `a`-`b`, thickened by `half`, touches a rectangle (slab test on the grown
/// rectangle).
pub fn segment_hits(a: V2, b: V2, half: f32, r: &Rect) -> bool {
    let (lo, hi) = (
        [r.pos.x - half, r.pos.y - half],
        [r.pos.x + r.size.x + half, r.pos.y + r.size.y + half],
    );
    let (o, d) = ([a.x, a.y], [b.x - a.x, b.y - a.y]);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..2 {
        if d[i].abs() < 1e-5 {
            if o[i] < lo[i] || o[i] > hi[i] {
                return false;
            }
            continue;
        }
        let (n, f) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        t0 = t0.max(n.min(f));
        t1 = t1.min(n.max(f));
    }
    t0 <= t1
}

/// The zone's terrain right now.
#[derive(Debug, Clone, Copy)]
pub struct Footing<'a> {
    /// Rock, as merged rows of tiles.
    pub solids: &'a [Rect],
    /// One-way platforms: floors, but nothing to look or walk into.
    pub platforms: &'a [Rect],
    /// Closed gates (a sealed arena's too).
    pub gates: &'a [Rect],
    /// Foes stay between these.
    pub span: (f32, f32),
}

impl Footing<'_> {
    fn walls(&self) -> impl Iterator<Item = &Rect> {
        self.solids.iter().chain(self.gates)
    }

    /// Nothing solid between two points (as wide as a small shot).
    pub fn clear(&self, a: V2, b: V2) -> bool {
        self.clear_for(a, b, 2.0)
    }

    /// The same for something `half` as wide to each side.
    pub fn clear_for(&self, a: V2, b: V2, half: f32) -> bool {
        !self.walls().any(|r| segment_hits(a, b, half, r))
    }

    /// The first floor under `p`, at most `within` px down (`y` of its top).
    pub fn floor_below(&self, p: V2, within: f32) -> Option<f32> {
        self.solids
            .iter()
            .chain(self.platforms)
            .filter(|r| p.x >= r.pos.x && p.x < r.pos.x + r.size.x)
            .map(|r| r.pos.y)
            .filter(|y| *y >= p.y - 2.0 && *y <= p.y + within)
            .min_by(f32::total_cmp)
    }

    /// A body of `size` can stand at `feet`: it fits, and has floor under its whole width.
    pub fn holds(&self, feet: V2, size: V2) -> bool {
        let half = size.x / 2.0;
        if feet.x - half < self.span.0 || feet.x + half > self.span.1 {
            return false;
        }
        let body = Rect::from_feet(feet - V2::new(0.0, 0.5), size.x, size.y - 0.5);
        if self.walls().any(|r| r.intersects(&body)) {
            return false;
        }
        [-half + 1.0, 0.0, half - 1.0].iter().all(|dx| {
            self.floor_below(feet + V2::new(*dx, 0.0), 2.0)
                .is_some_and(|y| (y - feet.y).abs() <= 2.0)
        })
    }

    /// A body of `size` fits at `feet`, in the air or not.
    pub fn fits(&self, feet: V2, size: V2) -> bool {
        self.flies(feet, feet, size)
    }

    /// A body of `size` can fly straight from `a` to `b` (feet), touching nothing solid.
    pub fn flies(&self, a: V2, b: V2, size: V2) -> bool {
        // (Lying against something is not being in it.)
        let (hw, h) = (size.x / 2.0 - 1.0, size.y - 2.0);
        let inside = |p: V2| p.x - hw > self.span.0 && p.x + hw < self.span.1;
        let up = V2::new(0.0, size.y / 2.0);
        inside(a)
            && inside(b)
            && !self.walls().any(|r| {
                let grown = Rect::new(
                    r.pos.x - hw,
                    r.pos.y - h / 2.0,
                    r.size.x + hw * 2.0,
                    r.size.y + h,
                );
                segment_hits(a - up, b - up, 0.0, &grown)
            })
    }

    /// Someone of `size` can walk from `a` to `x` on one level floor: no gap, no step, no wall.
    pub fn walks(&self, a: V2, x: f32, size: V2) -> bool {
        let steps = ((x - a.x).abs() / 8.0).ceil();
        let on = |i: i32| {
            let p = V2::new(a.x + (x - a.x) * i as f32 / steps.max(1.0), a.y);
            self.floor_below(p, 2.0).is_some()
        };
        self.flies(a, V2::new(x, a.y), size) && (0..=steps as i32).all(on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_walls_and_lines() {
        let solids = [
            Rect::new(0.0, 100.0, 200.0, 16.0),
            Rect::new(0.0, 116.0, 200.0, 16.0),
            // (A pit from 200 to 260, a wall at 300.)
            Rect::new(260.0, 100.0, 100.0, 16.0),
            Rect::new(300.0, 0.0, 16.0, 100.0),
        ];
        let platforms = [Rect::new(40.0, 60.0, 48.0, 16.0)];
        let gates = [Rect::new(160.0, 68.0, 16.0, 32.0)];
        let f = Footing {
            solids: &solids,
            platforms: &platforms,
            gates: &gates,
            span: (16.0, 344.0),
        };
        let size = V2::new(14.0, 34.0);
        assert_eq!(f.floor_below(V2::new(60.0, 20.0), 100.0), Some(60.0));
        assert_eq!(f.floor_below(V2::new(60.0, 80.0), 100.0), Some(100.0));
        assert_eq!(f.floor_below(V2::new(230.0, 80.0), 200.0), None);
        assert!(f.holds(V2::new(60.0, 60.0), size), "on a platform");
        assert!(f.holds(V2::new(120.0, 100.0), size));
        assert!(!f.holds(V2::new(120.0, 90.0), size), "in the air");
        assert!(!f.holds(V2::new(198.0, 100.0), size), "half over a pit");
        assert!(!f.holds(V2::new(296.0, 100.0), size), "in a wall");
        assert!(!f.holds(V2::new(168.0, 100.0), size), "in a gate");
        assert!(!f.holds(V2::new(20.0, 100.0), size), "off the map");
        assert!(f.clear(V2::new(20.0, 80.0), V2::new(150.0, 80.0)));
        assert!(!f.clear(V2::new(20.0, 80.0), V2::new(190.0, 80.0)));
        assert!(f.clear(V2::new(64.0, 90.0), V2::new(64.0, 20.0)), "one-way");
        // Walking: up to the edge, not over the pit, nor into the gate.
        let small = V2::new(10.0, 20.0);
        assert!(f.walks(V2::new(24.0, 100.0), 150.0, small));
        assert!(!f.walks(V2::new(24.0, 100.0), 190.0, small), "a gate");
        assert!(!f.walks(V2::new(190.0, 100.0), 280.0, small), "a pit");
        // Flying: over the pit, not through the wall, not half into it.
        assert!(f.flies(V2::new(190.0, 90.0), V2::new(280.0, 90.0), small));
        assert!(!f.flies(V2::new(190.0, 90.0), V2::new(330.0, 90.0), small));
        assert!(f.fits(V2::new(294.0, 90.0), small) && !f.fits(V2::new(297.0, 90.0), small));
        assert!(f.fits(V2::new(120.0, 100.0), size), "on the floor");
    }
}
