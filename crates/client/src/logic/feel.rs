//! Game-feel math, engine-free: trauma camera shake, hit-stop timers, camera follow with
//! look-ahead and a vertical dead zone, and damage-number formatting.

use super::math::V2;
use super::tuning::{CameraTuning, ShakeTuning};

/// Trauma-model screen shake (Squirrel Eiserloh, "Juicing your cameras"): events add trauma in
/// `0..=1`, trauma decays linearly, and the shake amplitude is `trauma^exponent`, so small hits
/// barely move the camera and big ones punch.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Trauma {
    pub value: f32,
    time: f32,
}

impl Trauma {
    pub fn add(&mut self, amount: f32) {
        self.value = (self.value + amount.max(0.0)).min(1.0);
    }

    pub fn tick(&mut self, dt: f32, decay: f32) {
        self.value = (self.value - decay * dt).max(0.0);
        self.time += dt;
    }

    /// Shake amplitude in `0..=1`.
    pub fn amount(&self, exponent: f32) -> f32 {
        self.value.powf(exponent.max(0.1))
    }

    /// Camera offset (px) and roll (rad) for the current trauma.
    pub fn offset(&self, t: &ShakeTuning) -> (V2, f32) {
        let a = self.amount(t.exponent);
        if a <= 0.0 {
            return (V2::ZERO, 0.0);
        }
        let ft = self.time * t.frequency;
        (
            V2::new(
                t.max_offset * a * noise(ft, 0.0),
                t.max_offset * a * noise(ft, 17.3),
            ),
            t.max_roll * a * noise(ft, 41.9),
        )
    }
}

/// Smooth pseudo-noise in `-1..=1` (sum of incommensurate sines; cheap and seamless).
pub fn noise(t: f32, seed: f32) -> f32 {
    let v = (t * 1.0 + seed).sin() * 0.5
        + (t * 2.31 + seed * 1.7).sin() * 0.3
        + (t * 4.79 + seed * 0.3).sin() * 0.2;
    v.clamp(-1.0, 1.0)
}

/// A freeze timer. Freezes never shorten: a new, shorter freeze doesn't cut a longer one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HitStop {
    remaining: f32,
}

impl HitStop {
    pub fn add(&mut self, seconds: f32) {
        self.remaining = self.remaining.max(seconds);
    }

    /// Advances by `dt`; returns true while frozen (the caller skips its simulation step).
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.remaining <= 0.0 {
            return false;
        }
        self.remaining = (self.remaining - dt).max(0.0);
        true
    }

    pub fn active(&self) -> bool {
        self.remaining > 0.0
    }
}

/// Exponential smoothing factor for rate `k` (1/s) over `dt`.
pub fn smooth_factor(k: f32, dt: f32) -> f32 {
    1.0 - (-k.max(0.0) * dt).exp()
}

/// Platformer camera follow: horizontal look-ahead in the facing direction, a vertical dead zone
/// (small jumps don't move the camera; landing re-anchors), exponential smoothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraFollow {
    pub pos: V2,
    look: f32,
    anchor_y: f32,
}

impl CameraFollow {
    pub fn new(target: V2, t: &CameraTuning) -> Self {
        Self {
            pos: V2::new(target.x, target.y + t.offset_y),
            look: 0.0,
            anchor_y: target.y,
        }
    }

    /// Jumps to `target` without smoothing (spawn, teleport).
    pub fn snap(&mut self, target: V2, t: &CameraTuning) {
        *self = Self::new(target, t);
    }

    pub fn update(
        &mut self,
        dt: f32,
        target: V2,
        vel: V2,
        facing: i8,
        on_floor: bool,
        t: &CameraTuning,
    ) -> V2 {
        let moving = vel.x.abs() > 20.0;
        let want_look = f32::from(facing.signum())
            * if moving {
                t.look_ahead
            } else {
                t.look_ahead_idle
            };
        self.look += (want_look - self.look) * smooth_factor(t.look_ahead_speed, dt);

        if on_floor {
            self.anchor_y = target.y;
        } else if target.y < self.anchor_y - t.dead_zone_up {
            self.anchor_y = target.y + t.dead_zone_up;
        } else if target.y > self.anchor_y + t.dead_zone_down {
            self.anchor_y = target.y - t.dead_zone_down;
        }

        let desired = V2::new(target.x + self.look, self.anchor_y + t.offset_y);
        self.pos.x += (desired.x - self.pos.x) * smooth_factor(t.smoothing_x, dt);
        self.pos.y += (desired.y - self.pos.y) * smooth_factor(t.smoothing_y, dt);
        self.pos
    }
}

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

/// How much further down the view may go at a UI scale over 100 % (px): the quick bar at the bottom edge
/// grows by that much, and the lowest floor of a zone (its spikes!) must not lie behind it.
pub fn room_for_bar(ui_scale: f32) -> f32 {
    /// The quick bar with its keys and its gap to the edge.
    const BAR: f32 = 38.0;
    (BAR * (ui_scale - 1.0).clamp(0.0, 1.0)).ceil()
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

/// Text for a floating damage number.
pub fn damage_text(amount: i32, crit: bool) -> String {
    if crit {
        format!("{amount}!")
    } else {
        amount.to_string()
    }
}

/// Position of a floating number after `age` of `life` seconds: eases up and slows down.
pub fn damage_number_rise(age: f32, life: f32, rise: f32) -> f32 {
    let u = (age / life.max(1e-3)).clamp(0.0, 1.0);
    rise * (1.0 - (1.0 - u) * (1.0 - u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trauma_is_clamped_and_decays() {
        let mut t = Trauma::default();
        t.add(0.7);
        t.add(0.7);
        assert_eq!(t.value, 1.0);
        t.tick(0.25, 2.0);
        assert!((t.value - 0.5).abs() < 1e-6);
        t.tick(10.0, 2.0);
        assert_eq!(t.value, 0.0);
        t.add(-1.0);
        assert_eq!(t.value, 0.0, "negative trauma ignored");
    }

    #[test]
    fn shake_scales_with_trauma_squared() {
        let mut t = Trauma::default();
        t.add(0.5);
        assert!((t.amount(2.0) - 0.25).abs() < 1e-6);
        let tune = ShakeTuning::default();
        let mut max_small: f32 = 0.0;
        let mut max_big: f32 = 0.0;
        let mut small = Trauma::default();
        let mut big = Trauma::default();
        for _ in 0..200 {
            small.value = 0.3;
            big.value = 0.9;
            small.tick(1.0 / 60.0, 0.0);
            big.tick(1.0 / 60.0, 0.0);
            max_small = max_small.max(small.offset(&tune).0.length());
            max_big = max_big.max(big.offset(&tune).0.length());
        }
        assert!(max_big > max_small * 4.0, "{max_big} vs {max_small}");
        assert!(max_big <= tune.max_offset * std::f32::consts::SQRT_2 + 1e-3);
        assert_eq!(Trauma::default().offset(&tune), (V2::ZERO, 0.0));
    }

    #[test]
    fn noise_is_bounded_and_smooth() {
        let mut prev = noise(0.0, 1.0);
        for i in 1..1000 {
            let v = noise(i as f32 * 0.01, 1.0);
            assert!((-1.0..=1.0).contains(&v));
            assert!((v - prev).abs() < 0.1, "smooth");
            prev = v;
        }
    }

    #[test]
    fn hitstop_freezes_then_releases_and_never_shortens() {
        let mut h = HitStop::default();
        assert!(!h.tick(0.016));
        h.add(0.05);
        h.add(0.01);
        let mut frozen = 0;
        while h.tick(1.0 / 60.0) {
            frozen += 1;
        }
        assert_eq!(frozen, 3, "0.05 s = 3 ticks at 60 Hz");
        assert!(!h.active());
    }

    #[test]
    fn camera_looks_ahead_and_ignores_small_hops() {
        let t = CameraTuning::default();
        let mut c = CameraFollow::new(V2::new(100.0, 200.0), &t);
        let mut pos = c.pos;
        for _ in 0..120 {
            pos = c.update(
                1.0 / 60.0,
                V2::new(100.0, 200.0),
                V2::new(120.0, 0.0),
                1,
                true,
                &t,
            );
        }
        assert!(pos.x > 100.0 + t.look_ahead * 0.8, "looks ahead: {}", pos.x);
        let rest_y = pos.y;
        // A small hop inside the dead zone keeps the camera's height.
        for _ in 0..30 {
            pos = c.update(1.0 / 60.0, V2::new(100.0, 180.0), V2::ZERO, 1, false, &t);
        }
        assert!(
            (pos.y - rest_y).abs() < 0.5,
            "dead zone: {} vs {rest_y}",
            pos.y
        );
        // A big rise drags the camera up.
        for _ in 0..120 {
            pos = c.update(1.0 / 60.0, V2::new(100.0, 100.0), V2::ZERO, 1, false, &t);
        }
        assert!(pos.y < rest_y - 50.0);
        // Facing left swings the look-ahead.
        for _ in 0..240 {
            pos = c.update(
                1.0 / 60.0,
                V2::new(100.0, 100.0),
                V2::new(-120.0, 0.0),
                -1,
                true,
                &t,
            );
        }
        assert!(pos.x < 100.0 - t.look_ahead * 0.8);
    }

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

    #[test]
    fn the_lowest_floor_stays_above_a_grown_quick_bar() {
        assert_eq!(room_for_bar(1.0), 0.0);
        assert_eq!(room_for_bar(1.5), 19.0);
        let mut l = zone_view_limits(2000.0, 800.0);
        l[3] += room_for_bar(1.5);
        let low = clamp_view(V2::new(900.0, 790.0), l);
        assert_eq!(low.y, 639.0);
    }

    #[test]
    fn damage_numbers() {
        assert_eq!(damage_text(12, false), "12");
        assert_eq!(damage_text(24, true), "24!");
        assert_eq!(damage_number_rise(0.0, 1.0, 20.0), 0.0);
        assert_eq!(damage_number_rise(1.0, 1.0, 20.0), 20.0);
        assert!(damage_number_rise(0.5, 1.0, 20.0) > 10.0, "eases out");
    }
}
