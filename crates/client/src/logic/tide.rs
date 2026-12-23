//! The tides of the Slackwater (act 5): basins of water whose surface rises and falls on the
//! wall clock, and the flood the Falselight calls into its harbour. Pure rules; the Godot side
//! is `nodes/props.rs` (drawing, sounds) and the player's movement controller
//! (`logic/movement.rs`, [`Water`]).
//!
//! - A **tide** (`tide <w> <low> <high> [period] [phase]`) is a basin `w` tiles wide whose
//!   floor is the bottom of the object's cell (its bottom-left). Its surface stands `low` tiles
//!   above that floor at low water and `high` tiles at high water. Every `period` s it holds
//!   low, *turns* (a bell and rising bubbles for [`TURN_WARN`] s), rises, holds high and ebbs.
//!   Period 0 (or `low` = `high`) = still water at `high`.
//! - A **flood** (`flood <w> <high>`) is a dry basin in a boss arena: its level follows the
//!   boss's replicated state ([`crate::logic::enemy_ai::beacon::flood`]), 0 = dry, 1 = `high`.
//!
//! In deep water a player floats up to the surface, sinks while holding Down, and kicks up with
//! Jump; from the surface a jump is a full jump, so the tide is a lift. Nobody drowns. Water
//! only moves players (each client its own player), never enemies or loot, and because the level
//! is a function of the shared clock no message is needed.

use super::math::{Rect, V2};
use super::zone::{ObjKind, TILE, ZoneDef, ZoneObject};

/// Bell and bubbles before the water starts to rise (seconds).
pub const TURN_WARN: f64 = 1.6;
/// Shares of the period: low until here, then rising, then high, then ebbing to the end.
const RISE_AT: f64 = 0.28;
const HIGH_AT: f64 = 0.46;
const EBB_AT: f64 = 0.80;
/// Shortest full cycle (the rise must stay readable).
pub const MIN_PERIOD: f64 = 10.0;

/// Feet this far under the surface: the water carries the body (px).
pub const SWIM_DEPTH: f32 = 18.0;
/// Depth of the feet while floating at rest (head and shoulders out).
pub const FLOAT_DEPTH: f32 = 20.0;
/// Water this deep (over your head) lifts you off the bed you stand on, unless you hold Down.
pub const LIFT_OFF: f32 = 29.0;
/// Fastest float upward / sink (px/s).
pub const FLOAT_RISE: f32 = 120.0;
pub const SINK: f32 = 130.0;
/// Within this of the resting depth a jump is a full jump out of the water.
pub const SURFACE_BAND: f32 = 14.0;
/// Strength of an underwater kick relative to a full jump, and the pause between kicks.
pub const KICK: f32 = 0.6;
pub const KICK_GAP: f32 = 0.32;
/// Run speed share while swimming.
pub const SWIM_SPEED: f32 = 0.8;

/// Water around a body this tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Water {
    /// How far the feet are under the surface (px; 0 = dry).
    pub depth: f32,
}

impl Water {
    pub fn is_dry(&self) -> bool {
        self.depth <= 0.0
    }

    /// Deep enough to float.
    pub fn deep(&self) -> bool {
        self.depth >= SWIM_DEPTH
    }

    /// The deeper of two overlapping waters.
    pub fn max(self, o: Water) -> Water {
        Water {
            depth: self.depth.max(o.depth),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Low,
    /// Still low, but the bell rings: it rises in a moment.
    Turning,
    Rising,
    High,
    Ebbing,
    /// Never moves.
    Still,
}

/// A basin placed in a zone, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tide {
    pub x: f32,
    /// The basin's floor (y grows downward).
    pub floor_y: f32,
    pub w: f32,
    /// Surface height over the floor at low / high water (px).
    pub low: f32,
    pub high: f32,
    pub period: f64,
    pub phase: f64,
    /// Level driven by the zone's boss instead of the clock.
    pub flood: bool,
}

fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

impl Tide {
    pub fn is_still(&self) -> bool {
        !self.flood && (self.period <= 0.0 || self.low == self.high)
    }

    fn cycle(&self, clock: f64) -> f64 {
        let p = self.period.max(MIN_PERIOD);
        (clock + self.phase).rem_euclid(p) / p
    }

    pub fn stage(&self, clock: f64) -> Stage {
        if self.is_still() || self.flood {
            return Stage::Still;
        }
        let u = self.cycle(clock);
        let warn = TURN_WARN / self.period.max(MIN_PERIOD);
        if u < RISE_AT - warn {
            Stage::Low
        } else if u < RISE_AT {
            Stage::Turning
        } else if u < HIGH_AT {
            Stage::Rising
        } else if u < EBB_AT {
            Stage::High
        } else {
            Stage::Ebbing
        }
    }

    /// Water height over the floor (px). `flood`: the boss's flood, 0..1.
    pub fn level(&self, clock: f64, flood: f32) -> f32 {
        if self.flood {
            return self.high * flood.clamp(0.0, 1.0);
        }
        if self.is_still() {
            return self.high;
        }
        let u = self.cycle(clock);
        let k = if u < RISE_AT {
            0.0
        } else if u < HIGH_AT {
            smooth((u - RISE_AT) / (HIGH_AT - RISE_AT))
        } else if u < EBB_AT {
            1.0
        } else {
            1.0 - smooth((u - EBB_AT) / (1.0 - EBB_AT))
        };
        self.low + (self.high - self.low) * k
    }

    /// How far a turning tide has risen round someone standing in its basin (or on its rim).
    pub fn risen_at(&self, feet: V2, clock: f64) -> Option<f32> {
        let beside = feet.x >= self.x && feet.x <= self.x + self.w;
        let level = feet.y <= self.floor_y + 8.0 && feet.y >= self.floor_y - self.high - 32.0;
        (!self.flood && !self.is_still() && beside && level)
            .then(|| (self.level(clock, 0.0) - self.low) / (self.high - self.low))
    }

    pub fn surface_y(&self, clock: f64, flood: f32) -> f32 {
        self.floor_y - self.level(clock, flood)
    }

    /// The basin at its highest.
    pub fn area(&self) -> Rect {
        Rect::new(self.x, self.floor_y - self.high, self.w, self.high)
    }

    pub fn water_at(&self, feet: V2, clock: f64, flood: f32) -> Water {
        if feet.x < self.x || feet.x > self.x + self.w || feet.y > self.floor_y + 2.0 {
            return Water::default();
        }
        Water {
            depth: (feet.y - self.surface_y(clock, flood)).max(0.0),
        }
    }
}

/// The basin a zone object makes, if it is a tide or a flood.
pub fn tide_of(o: &ZoneObject) -> Option<Tide> {
    let ObjKind::Tide {
        w,
        low,
        high,
        period,
        phase,
        flood,
    } = o.kind
    else {
        return None;
    };
    Some(Tide {
        x: o.cell.0 as f32 * TILE,
        floor_y: (o.cell.1 + 1) as f32 * TILE,
        w: w * TILE,
        low: low * TILE,
        high: high * TILE,
        period: f64::from(period),
        phase: f64::from(phase),
        flood,
    })
}

/// Every basin of a zone.
pub fn tides(zone: &ZoneDef) -> Vec<Tide> {
    zone.objects.iter().filter_map(tide_of).collect()
}

/// The water at `feet` (the deepest basin there).
pub fn water_at(tides: &[Tide], feet: V2, clock: f64, flood: f32) -> Water {
    tides
        .iter()
        .map(|t| t.water_at(feet, clock, flood))
        .fold(Water::default(), Water::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tide() -> Tide {
        Tide {
            x: 32.0,
            floor_y: 320.0,
            w: 160.0,
            low: 16.0,
            high: 160.0,
            period: 20.0,
            phase: 0.0,
            flood: false,
        }
    }

    #[test]
    fn the_cycle_warns_rises_holds_and_ebbs() {
        let t = tide();
        assert_eq!(t.stage(0.0), Stage::Low);
        assert_eq!(t.stage(4.5), Stage::Turning);
        assert_eq!(t.stage(7.0), Stage::Rising);
        assert_eq!(t.stage(12.0), Stage::High);
        assert_eq!(t.stage(18.0), Stage::Ebbing);
        assert_eq!(t.stage(20.5), Stage::Low, "it comes round again");
        assert_eq!(t.level(1.0, 0.0), 16.0);
        assert_eq!(t.level(12.0, 0.0), 160.0);
        // Never faster than a player floats, and never a jump in level.
        let (mut last, mut worst) = (t.level(0.0, 0.0), 0.0f32);
        for i in 1..=2400 {
            let l = t.level(f64::from(i) / 60.0, 0.0);
            worst = worst.max((l - last).abs() * 60.0);
            last = l;
        }
        assert!(worst < FLOAT_RISE, "{worst} px/s");
    }

    #[test]
    fn still_water_and_boss_floods() {
        let still = Tide {
            period: 0.0,
            ..tide()
        };
        assert_eq!(still.stage(3.0), Stage::Still);
        assert_eq!(still.level(3.0, 0.0), 160.0);
        let flood = Tide {
            flood: true,
            low: 0.0,
            ..tide()
        };
        assert_eq!(flood.level(9.0, 0.0), 0.0);
        assert_eq!(flood.level(9.0, 0.5), 80.0);
        assert_eq!(flood.level(9.0, 7.0), 160.0, "clamped");
    }

    #[test]
    fn water_is_only_inside_the_basin() {
        let t = [tide()];
        let high = 12.0;
        assert_eq!(water_at(&t, V2::new(100.0, 320.0), high, 0.0).depth, 160.0);
        assert!(water_at(&t, V2::new(100.0, 320.0), high, 0.0).deep());
        assert!(water_at(&t, V2::new(100.0, 150.0), high, 0.0).is_dry());
        assert!(water_at(&t, V2::new(10.0, 320.0), high, 0.0).is_dry());
        assert!(water_at(&t, V2::new(100.0, 340.0), high, 0.0).is_dry());
        assert_eq!(water_at(&t, V2::new(100.0, 320.0), 0.0, 0.0).depth, 16.0);
    }
}
