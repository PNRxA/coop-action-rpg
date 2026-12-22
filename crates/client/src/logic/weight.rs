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
/// hard where everything is heavy. `w` is the place's own weight, before the Loose Thread eases it
/// ([`crate::logic::movement::Controller::place_weight`]), so wearing both relics keeps the bonus.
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

/// How far a plumb line may hang from a hollow and still tell its state (px).
pub const LINE_REACH: f32 = 4.5 * TILE;

/// The hollow a line or chime at `at` belongs to: the nearest one within `reach` px (its index).
pub fn nearest<'a>(
    hollows: impl IntoIterator<Item = &'a Hollow>,
    at: V2,
    reach: f32,
) -> Option<usize> {
    hollows
        .into_iter()
        .map(|h| h.gap(at))
        .enumerate()
        .filter(|(_, g)| *g <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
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
    /// What everything well to the left (`side` < 0) or right of the boss weighs.
    pub fn side_weight(&self, side: f32) -> f32 {
        self.weight_at(self.x + TILT_EDGE.copysign(side))
    }

    /// `run` cut at the boss's feet: its light and its heavy part with their weights, leaving out
    /// what is empty.
    pub fn cut(&self, run: Rect) -> impl Iterator<Item = (Rect, f32)> {
        let (x0, x1) = (run.pos.x, run.pos.x + run.size.x);
        let at = self.x.clamp(x0, x1);
        [(x0, at, -1.0), (at, x1, 1.0)]
            .into_iter()
            .filter(|(a, b, _)| b > a)
            .map(move |(a, b, side)| {
                let part = Rect::new(a, run.pos.y, b - a, run.size.y);
                (part, self.side_weight(side))
            })
    }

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

    /// The point of it nearest to `p`.
    pub fn closest(&self, p: V2) -> V2 {
        let a = &self.area;
        V2::new(
            p.x.clamp(a.pos.x, a.pos.x + a.size.x),
            p.y.clamp(a.pos.y, a.pos.y + a.size.y),
        )
    }

    /// How far `p` is outside it (px; 0 inside).
    pub fn gap(&self, p: V2) -> f32 {
        (self.closest(p) - p).length()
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

    /// Both relics at once: the Loose Thread eases how heavy you are, the Plumb Bob still goes by
    /// the place.
    #[test]
    fn the_loose_thread_leaves_the_plumb_bob_its_heavy_places() {
        use crate::logic::movement::Controller;
        let mut c = Controller::default();
        c.set_weight(HEAVY, 70);
        assert_eq!((c.place_weight, c.weight), (HEAVY, eased(HEAVY, 70)));
        assert!(!swings(c.weight, 300.0), "the eased weight isn't heavy");
        assert!(c.swings(300.0) && !c.swings(0.0));
        c.set_weight(LIGHT, 70);
        assert!(c.swings(0.0));
        c.set_weight(1.0, 70);
        assert!(!c.swings(380.0));
    }

    #[test]
    fn a_tipped_run_is_cut_at_the_boss() {
        let run = Rect::new(100.0, 32.0, 600.0, 16.0);
        let cut = |x, amount| {
            let t = Tilt { x, amount };
            t.cut(run)
                .map(|(r, w)| (r.pos.x, r.size.x, w > 1.0))
                .collect::<Vec<_>>()
        };
        // The boss right of the middle (400): the strip left of it is light, and the other way.
        assert_eq!(
            cut(530.0, 1.0),
            [(100.0, 430.0, false), (530.0, 170.0, true)]
        );
        assert_eq!(
            cut(270.0, -1.0),
            [(100.0, 170.0, true), (270.0, 430.0, false)]
        );
        // A run on one side of it only; a narrow strip is as dark as the rest of its side.
        assert_eq!(cut(50.0, 1.0), [(100.0, 600.0, true)]);
        assert_eq!(cut(900.0, 1.0), [(100.0, 600.0, false)]);
        let t = Tilt {
            x: 698.0,
            amount: 1.0,
        };
        assert_eq!(t.cut(run).last().unwrap().1, HEAVY);
    }

    /// Every plumb line of the act tells the state of a hollow it hangs in or right beside; one far
    /// from all of them hangs straight.
    #[test]
    fn plumb_lines_only_tell_of_a_hollow_nearby() {
        let bound = |zone: &str| {
            let path = format!(
                "{}/../../godot/levels/{zone}.zone",
                env!("CARGO_MANIFEST_DIR")
            );
            let z = ZoneDef::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
            let all = hollows(&z);
            z.objects
                .iter()
                .filter(|o| matches!(&o.kind, ObjKind::Prop(n) if n == "plumb_line"))
                .map(|o| (o.cell, nearest(&all, o.feet(), LINE_REACH).is_some()))
                .collect::<Vec<_>>()
        };
        let straight = |zone: &str| {
            let mut v = bound(zone);
            v.retain(|(_, near)| !near);
            v.into_iter().map(|(cell, _)| cell).collect::<Vec<_>>()
        };
        assert_eq!(straight("assay_room"), [(44, 8)]);
        assert_eq!(bound("assay_room").len(), 2);
        assert_eq!(straight("long_plumb"), [(60, 90), (75, 90)]);
        for zone in [
            "loose_stair",
            "upside_row",
            "slack_lines",
            "riggers_rest",
            "great_balance",
        ] {
            assert!(!bound(zone).is_empty(), "{zone}");
            assert_eq!(straight(zone), [], "{zone}");
        }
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
