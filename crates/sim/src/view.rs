//! What a screen shows of a zone.

use super::math::V2;

/// Base viewport size (`project.godot`).
pub const VIEW: V2 = V2::new(640.0, 360.0);

/// Camera bounds `[left, top, right, bottom]` for a `w`x`h` px zone: the zone itself, or a
/// view-sized box centred on it when the zone is smaller than the screen.
pub fn zone_view_limits(w: f32, h: f32) -> [f32; 4] {
    let span = |size: f32, view: f32| {
        if size < view {
            let a = ((size - view) / 2.0).floor();
            (a, a + view)
        } else {
            (0.0, size)
        }
    };
    let (l, r) = span(w, VIEW.x);
    let (t, b) = span(h, VIEW.y);
    [l, t, r, b]
}

/// Keeps a view centred at `c` inside `limits` (centred when the bounds are only view-sized).
pub fn clamp_view(c: V2, [l, t, r, b]: [f32; 4]) -> V2 {
    let (hw, hh) = (VIEW.x / 2.0, VIEW.y / 2.0);
    let axis = |v: f32, lo: f32, hi: f32, half: f32| {
        if hi - lo <= 2.0 * half {
            (lo + hi) / 2.0
        } else {
            v.clamp(lo + half, hi - half)
        }
    };
    V2::new(axis(c.x, l, r, hw), axis(c.y, t, b, hh))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_stays_inside_the_zone() {
        let big = zone_view_limits(2000.0, 800.0);
        assert_eq!(big, [0.0, 0.0, 2000.0, 800.0]);
        assert_eq!(clamp_view(V2::new(10.0, 10.0), big), V2::new(320.0, 180.0));
        assert_eq!(
            clamp_view(V2::new(1990.0, 790.0), big),
            V2::new(1680.0, 620.0)
        );
        assert_eq!(
            clamp_view(V2::new(900.0, 400.0), big),
            V2::new(900.0, 400.0)
        );
        // A small zone is centred, whatever the target.
        let small = zone_view_limits(400.0, 200.0);
        assert_eq!(small, [-120.0, -80.0, 520.0, 280.0]);
        assert_eq!(clamp_view(V2::new(0.0, 0.0), small), V2::new(200.0, 100.0));
    }
}
