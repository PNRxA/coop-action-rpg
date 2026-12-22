//! Hollows (the Plumbless, act 6): places where weight has come loose. Pure rules; the Godot
//! side draws them (`nodes/hollow.rs`) and the player's movement controller feels them
//! ([`crate::logic::movement::Controller::weight`]).
//!
//! - A **hollow** (`hollow <w> <h> light|heavy|turn [period] [phase]`) is a rectangle of tiles from
//!   the object's cell (its bottom-left) in which a player weighs [`LIGHT`] or [`HEAVY`] times the
//!   usual. A **turning** one is light for half of its period and heavy for the other half, on the
//!   shared wall clock; [`WARN`] s before each change it warns, and the change takes [`SHIFT`] s.
//! - `hollow <w> <h> scale` is a boss arena's: its weight follows the boss's replicated state
//!   ([`Tilt`]): one side of the boss heavy, the other light.
//!
//! Weight only changes how players move (each client its own player), never foes, shots or loot,
//! and because it is a function of the shared clock no message is needed.

use super::math::{Rect, V2};
use super::zone::{ObjKind, TILE, ZoneDef, ZoneObject};

/// Gravity multipliers. A full jump is 3.3 tiles, 7.9 in a light hollow, 2 in a heavy one.
pub const LIGHT: f32 = 0.42;
pub const HEAVY: f32 = 1.6;
/// Chime and trembling lines before a turning hollow changes (seconds).
pub const WARN: f64 = 1.6;
/// The change itself takes this long.
pub const SHIFT: f64 = 0.8;
/// Shortest full cycle (each half must leave time to use it).
pub const MIN_PERIOD: f64 = 10.0;
/// A tilted arena changes from heavy to light over this many px on either side of the boss.
const TILT_EDGE: f32 = 20.0;

/// Fastest fall at weight `w`, as a share of the usual.
pub fn fall_share(w: f32) -> f32 {
    if w < 1.0 { w } else { 1.0 + (w - 1.0) * 0.53 }
}

/// Running speed at weight `w`, as a share of the usual (heavy feet drag, light ones don't fly).
pub fn run_share(w: f32) -> f32 {
    1.0 - (w - 1.0).max(0.0) * 0.25
}

/// Falling at least this fast in a heavy hollow is falling hard (px/s; a jump's own way down).
const HARD_FALL: f32 = 240.0;

/// Whether loose weight works for a swing (the Plumb Bob): light as a feather, or coming down
/// hard where everything is heavy.
pub fn swings(w: f32, fall: f32) -> bool {
    w < 0.8 || (w > 1.2 && fall >= HARD_FALL)
}

/// What is left of a heavy weight with `pct` % of the excess taken off (the Loose Thread).
pub fn eased(w: f32, pct: i32) -> f32 {
    if w > 1.0 {
        1.0 + (w - 1.0) * (100 - pct.clamp(0, 100)) as f32 / 100.0
    } else {
        w
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    Light,
    Heavy,
    /// Light, then heavy, by the clock.
    Turn,
    /// By the zone's boss.
    Scale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Light,
    /// Still light, but it turns heavy in a moment.
    LightWarn,
    Heavy,
    /// Still heavy, but it turns light in a moment.
    HeavyWarn,
}

/// How a boss tips its arena: everything on one side of `x` heavy, on the other light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    pub x: f32,
    /// -1 (left side heavy) to 1 (right side heavy); 0 = level.
    pub amount: f32,
}

impl Tilt {
    pub fn weight_at(&self, x: f32) -> f32 {
        let side = ((x - self.x) / TILT_EDGE).clamp(-1.0, 1.0) * self.amount.clamp(-1.0, 1.0);
        mix(side)
    }
}

/// -1 = light, 0 = ordinary, 1 = heavy.
fn mix(k: f32) -> f32 {
    if k < 0.0 {
        1.0 + (1.0 - LIGHT) * k
    } else {
        1.0 + (HEAVY - 1.0) * k
    }
}

/// A hollow placed in a zone, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hollow {
    pub area: Rect,
    pub pull: Pull,
    pub period: f64,
    pub phase: f64,
}

impl Hollow {
    pub fn turns(&self) -> bool {
        self.pull == Pull::Turn
    }

    /// Seconds into the current half of the cycle, the half's length, and whether it is the
    /// heavy one.
    fn half(&self, clock: f64) -> (f64, f64, bool) {
        let p = self.period.max(MIN_PERIOD);
        let t = (clock + self.phase).rem_euclid(p);
        let h = p / 2.0;
        if t < h {
            (t, h, false)
        } else {
            (t - h, h, true)
        }
    }

    /// Two clocks: a moment after it has become light, and after it has become heavy (it stays so
    /// for the rest of that half).
    pub fn starts(&self) -> [f64; 2] {
        let p = self.period.max(MIN_PERIOD);
        [SHIFT - self.phase, p / 2.0 + SHIFT - self.phase]
    }

    /// Does a hop planned to start at clock `planned` and to take `secs` go the same way when it
    /// starts at `now`? (It must be as light or heavy, and stay so as long.)
    pub fn same_hop(&self, planned: f64, now: f64, secs: f64) -> bool {
        if !self.turns() {
            return true;
        }
        let ((t0, h, heavy0), (t, _, heavy)) = (self.half(planned), self.half(now));
        heavy == heavy0 && t + 0.02 >= SHIFT && (t + secs <= h || t <= t0 + 0.25)
    }

    /// Seconds until [`Self::same_hop`] next holds.
    pub fn wait(&self, planned: f64, now: f64, secs: f64) -> f64 {
        if self.same_hop(planned, now, secs) {
            return 0.0;
        }
        let p = self.period.max(MIN_PERIOD);
        let ((_, h, heavy0), (t, _, heavy)) = (self.half(planned), self.half(now));
        let left = h - t + SHIFT;
        if heavy != heavy0 {
            left
        } else if t < SHIFT {
            SHIFT - t
        } else {
            (left + h).min(p)
        }
    }

    /// What it is doing (a boss's hollow: by the tilt at its middle, never a warning).
    pub fn stage(&self, clock: f64, tilt: Option<Tilt>) -> Stage {
        match self.pull {
            Pull::Light => Stage::Light,
            Pull::Heavy => Stage::Heavy,
            Pull::Turn => {
                let (t, h, heavy) = self.half(clock);
                match (heavy, t >= h - WARN) {
                    (false, false) => Stage::Light,
                    (false, true) => Stage::LightWarn,
                    (true, false) => Stage::Heavy,
                    (true, true) => Stage::HeavyWarn,
                }
            }
            Pull::Scale => {
                let mid = self.area.pos.x + self.area.size.x / 2.0;
                match tilt {
                    Some(t) if t.weight_at(mid) > 1.0 => Stage::Heavy,
                    _ => Stage::Light,
                }
            }
        }
    }

    /// What it is doing at `x`, for a line that hangs there: a boss's hollow is light or heavy by
    /// the side, and heavy (a straight line) while it is level.
    pub fn stage_at(&self, x: f32, clock: f64, tilt: Option<Tilt>) -> Stage {
        match (self.pull, tilt) {
            (Pull::Scale, Some(t)) if t.weight_at(x) < 1.0 => Stage::Light,
            (Pull::Scale, _) => Stage::Heavy,
            _ => self.stage(clock, tilt),
        }
    }

    /// Weight at `x` inside it.
    pub fn weight(&self, x: f32, clock: f64, tilt: Option<Tilt>) -> f32 {
        match self.pull {
            Pull::Light => LIGHT,
            Pull::Heavy => HEAVY,
            Pull::Turn => {
                let (t, _, heavy) = self.half(clock);
                let k = (t / SHIFT).clamp(0.0, 1.0);
                let k = (k * k * (3.0 - 2.0 * k)) as f32;
                let k = if heavy { k } else { 1.0 - k };
                LIGHT + (HEAVY - LIGHT) * k
            }
            Pull::Scale => tilt.map_or(1.0, |t| t.weight_at(x)),
        }
    }

    /// Whether a body standing at `feet` is in it (by its middle).
    pub fn holds(&self, feet: V2) -> bool {
        let (a, y) = (&self.area, feet.y - 13.0);
        feet.x >= a.pos.x && feet.x <= a.pos.x + a.size.x && y >= a.pos.y && y <= a.pos.y + a.size.y
    }
}

/// The hollow a zone object makes, if it is one.
pub fn hollow_of(o: &ZoneObject) -> Option<Hollow> {
    let ObjKind::Hollow {
        w,
        h,
        pull,
        period,
        phase,
    } = o.kind
    else {
        return None;
    };
    Some(Hollow {
        area: Rect::new(
            o.cell.0 as f32 * TILE,
            (o.cell.1 + 1) as f32 * TILE - h * TILE,
            w * TILE,
            h * TILE,
        ),
        pull,
        period: f64::from(period),
        phase: f64::from(phase),
    })
}

/// Every hollow of a zone.
pub fn hollows(zone: &ZoneDef) -> Vec<Hollow> {
    zone.objects.iter().filter_map(hollow_of).collect()
}

/// The weight of a player at `feet`: 1 outside every hollow; where two overlap, the one that
/// pulls furthest from ordinary.
pub fn weight_at<'a>(
    hollows: impl IntoIterator<Item = &'a Hollow>,
    feet: V2,
    clock: f64,
    tilt: Option<Tilt>,
) -> f32 {
    hollows
        .into_iter()
        .filter(|h| h.holds(feet))
        .map(|h| h.weight(feet.x, clock, tilt))
        .fold(
            1.0,
            |a: f32, b| {
                if b.ln().abs() > a.ln().abs() { b } else { a }
            },
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turning() -> Hollow {
        Hollow {
            area: Rect::new(0.0, 0.0, 160.0, 160.0),
            pull: Pull::Turn,
            period: 16.0,
            phase: 0.0,
        }
    }

    #[test]
    fn a_turning_hollow_warns_changes_smoothly_and_comes_round() {
        let h = turning();
        assert_eq!(h.stage(1.0, None), Stage::Light);
        assert_eq!(h.stage(6.5, None), Stage::LightWarn);
        assert_eq!(h.stage(8.1, None), Stage::Heavy);
        assert_eq!(h.stage(15.0, None), Stage::HeavyWarn);
        assert_eq!(h.stage(17.0, None), Stage::Light);
        assert_eq!(
            h.weight(5.0, 7.9, None),
            LIGHT,
            "the warning is only a warning"
        );
        assert_eq!(h.weight(5.0, 10.0, None), HEAVY);
        let (mut last, mut worst) = (h.weight(5.0, 0.0, None), 0.0f32);
        for i in 1..=1920 {
            let w = h.weight(5.0, f64::from(i) / 60.0, None);
            worst = worst.max((w - last).abs());
            last = w;
        }
        assert!(worst < 0.05, "{worst} in one frame");
    }

    #[test]
    fn a_hop_waits_for_the_half_it_was_planned_in() {
        let h = Hollow {
            phase: 3.0,
            ..turning()
        };
        let [light, heavy] = h.starts();
        assert_eq!(h.weight(5.0, light, None), LIGHT);
        assert_eq!(h.weight(5.0, heavy, None), HEAVY);
        for (planned, w) in [(light, LIGHT), (heavy, HEAVY)] {
            for i in 0..320 {
                let now = 100.0 + f64::from(i) * 0.05;
                let wait = h.wait(planned, now, 1.8);
                assert!(wait <= 16.0);
                let go = now + wait;
                assert!(h.same_hop(planned, go + 1e-6, 1.8), "at {now}: {wait}");
                // It weighs the same all the way.
                assert!((h.weight(5.0, go + 1.7, None) - w).abs() < 0.01);
            }
        }
        // A light one never turns: no waiting.
        let l = Hollow {
            pull: Pull::Light,
            ..h
        };
        assert_eq!(l.wait(light, 3.0, 9.0), 0.0);
    }

    #[test]
    fn a_tipped_arena_is_heavy_on_the_low_side() {
        let t = Tilt {
            x: 100.0,
            amount: 1.0,
        };
        assert_eq!(t.weight_at(300.0), HEAVY);
        assert!((t.weight_at(0.0) - LIGHT).abs() < 1e-5);
        assert_eq!(t.weight_at(100.0), 1.0);
        let level = Tilt {
            x: 100.0,
            amount: 0.0,
        };
        assert_eq!(level.weight_at(300.0), 1.0);
        let h = Hollow {
            pull: Pull::Scale,
            ..turning()
        };
        let at = V2::new(150.0, 100.0);
        assert_eq!(weight_at(&[h], at, 0.0, None), 1.0);
        assert_eq!(weight_at(&[h], at, 0.0, Some(t)), HEAVY);
    }

    #[test]
    fn relics_swing_with_it_and_ease_it() {
        assert!(swings(LIGHT, 0.0) && swings(HEAVY, 300.0));
        assert!(!swings(1.0, 380.0) && !swings(HEAVY, 0.0));
        assert_eq!((eased(LIGHT, 70), eased(1.0, 70)), (LIGHT, 1.0));
        assert!((eased(HEAVY, 70) - 1.18).abs() < 1e-5);
        assert_eq!(eased(HEAVY, 0), HEAVY);
    }

    #[test]
    fn weight_is_only_inside_the_hollow() {
        let light = Hollow {
            pull: Pull::Light,
            ..turning()
        };
        assert_eq!(weight_at(&[light], V2::new(80.0, 100.0), 0.0, None), LIGHT);
        assert_eq!(weight_at(&[light], V2::new(200.0, 100.0), 0.0, None), 1.0);
        assert_eq!(weight_at(&[light], V2::new(80.0, 190.0), 0.0, None), 1.0);
    }
}
