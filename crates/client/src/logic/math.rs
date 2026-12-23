//! Tiny engine-independent vector/rect types so game logic is testable without Godot.

use std::ops::{Add, AddAssign, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    pub const ZERO: V2 = V2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn from_arr(a: [f32; 2]) -> Self {
        Self::new(a[0], a[1])
    }

    pub fn arr(self) -> [f32; 2] {
        [self.x, self.y]
    }

    pub fn lerp(self, o: V2, t: f32) -> V2 {
        V2::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// Unit vector in the same direction (zero stays zero).
    pub fn normalized(self) -> V2 {
        let l = self.length();
        if l <= 1e-6 {
            V2::ZERO
        } else {
            self * (1.0 / l)
        }
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        *self = *self + o;
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, s: f32) -> V2 {
        V2::new(self.x * s, self.y * s)
    }
}

/// Axis-aligned rectangle, `pos` is the top-left corner (y grows downward, like Godot 2D).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub pos: V2,
    pub size: V2,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            pos: V2::new(x, y),
            size: V2::new(w, h),
        }
    }

    /// Rect of size `w`x`h` standing on `feet` (bottom-centre anchor).
    pub fn from_feet(feet: V2, w: f32, h: f32) -> Self {
        Self::new(feet.x - w / 2.0, feet.y - h, w, h)
    }

    pub fn center(&self) -> V2 {
        V2::new(
            self.pos.x + self.size.x / 2.0,
            self.pos.y + self.size.y / 2.0,
        )
    }

    /// Shrunk by `d` on every side (never below zero size).
    pub fn inset(&self, d: f32) -> Rect {
        let d = d.min(self.size.x / 2.0).min(self.size.y / 2.0).max(0.0);
        Rect::new(
            self.pos.x + d,
            self.pos.y + d,
            self.size.x - 2.0 * d,
            self.size.y - 2.0 * d,
        )
    }

    pub fn contains(&self, p: V2) -> bool {
        p.x >= self.pos.x
            && p.x < self.pos.x + self.size.x
            && p.y >= self.pos.y
            && p.y < self.pos.y + self.size.y
    }

    /// The point in it nearest to `p`. (Not `f32::clamp`: that stops the game if a rectangle has
    /// come to stand at a place that is no number.)
    pub fn nearest(&self, p: V2) -> V2 {
        V2::new(
            between(p.x, self.pos.x, self.pos.x + self.size.x),
            between(p.y, self.pos.y, self.pos.y + self.size.y),
        )
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        self.pos.x < o.pos.x + o.size.x
            && o.pos.x < self.pos.x + self.size.x
            && self.pos.y < o.pos.y + o.size.y
            && o.pos.y < self.pos.y + self.size.y
    }
}

/// `x` kept within `lo..=hi`, like `f32::clamp`, for bounds that come from where something stands:
/// it never panics, whatever they are (`hi` wins if they are the wrong way round).
pub fn between(x: f32, lo: f32, hi: f32) -> f32 {
    x.max(lo).min(hi)
}

/// Moves `current` toward `target` by at most `max_delta`.
pub fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    if current < target {
        (current + max_delta).min(target)
    } else {
        (current - max_delta).max(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_intersection() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(a.intersects(&Rect::new(5.0, 5.0, 10.0, 10.0)));
        assert!(!a.intersects(&Rect::new(10.0, 0.0, 5.0, 5.0)));
        let f = Rect::from_feet(V2::new(0.0, 0.0), 10.0, 20.0);
        assert_eq!(f.pos, V2::new(-5.0, -20.0));
    }

    #[test]
    fn between_is_a_clamp_that_never_panics() {
        for x in [-3.0f32, 0.0, 0.5, 1.0, 7.0] {
            assert_eq!(between(x, 0.0, 1.0), x.clamp(0.0, 1.0));
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            between(bad, 0.0, 1.0);
            between(0.0, bad, 1.0);
            between(0.0, 0.0, bad);
            Rect::new(bad, bad, bad, bad).nearest(V2::ZERO);
        }
    }

    #[test]
    fn approach_clamps() {
        assert_eq!(approach(0.0, 10.0, 3.0), 3.0);
        assert_eq!(approach(9.0, 10.0, 3.0), 10.0);
        assert_eq!(approach(0.0, -10.0, 3.0), -3.0);
    }
}
