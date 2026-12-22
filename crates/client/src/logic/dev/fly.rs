//! Coming out of `noclip` inside a wall: the nearest place to stand.

use crate::logic::math::{Rect, V2};

/// Pixels between the places tried.
const STEP: f32 = 8.0;

/// `feet` if a body of `size` is free there, else the nearest free place inside the level.
pub fn free_spot(solids: &[Rect], level: V2, size: V2, feet: V2) -> V2 {
    let free = |p: V2| {
        let r = Rect::from_feet(p, size.x, size.y);
        r.pos.x >= 0.0
            && r.pos.y >= 0.0
            && r.pos.x + r.size.x <= level.x
            && p.y <= level.y
            && !solids.iter().any(|s| s.intersects(&r))
    };
    if free(feet) {
        return feet;
    }
    let rings = (level.x.max(level.y) / STEP) as i32 + 1;
    for ring in 1..=rings {
        let mut best: Option<(f32, V2)> = None;
        for dy in -ring..=ring {
            // Only the ring's edge: the inside was tried before.
            let step = if dy.abs() == ring { 1 } else { 2 * ring };
            for dx in (-ring..=ring).step_by(step as usize) {
                let off = V2::new(dx as f32 * STEP, dy as f32 * STEP);
                let (d, p) = (off.length(), feet + off);
                if best.is_none_or(|(b, _)| d < b) && free(p) {
                    best = Some((d, p));
                }
            }
        }
        if let Some((_, p)) = best {
            return p;
        }
    }
    feet
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: V2 = V2::new(10.0, 26.0);

    #[test]
    fn walls_push_you_to_the_nearest_side() {
        let level = V2::new(400.0, 200.0);
        let wall = [Rect::new(100.0, 0.0, 60.0, 200.0)];
        let at = |x, y| free_spot(&wall, level, BODY, V2::new(x, y));
        assert_eq!(at(50.0, 100.0), V2::new(50.0, 100.0), "free already");
        assert!(at(110.0, 100.0).x <= 95.0, "left");
        assert!(at(150.0, 100.0).x >= 165.0, "right");
        assert!(at(395.0, 300.0).y <= 200.0, "back into the level");
        // Nothing free at all: stay.
        let full = [Rect::new(-10.0, -10.0, 500.0, 500.0)];
        let p = V2::new(40.0, 40.0);
        assert_eq!(free_spot(&full, level, BODY, p), p);
    }
}
