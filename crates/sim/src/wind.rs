//! Air currents of the Galewell (act 4): **gust lanes** and **updrafts**, plus the pull of the
//! Soughmother's inhale. Pure rules; the Godot side is `nodes/props.rs` (visuals, sounds) and
//! the player's movement controller (`logic/movement.rs`, [`AirCurrent`]).
//!
//! - A **gust lane** (`gust <left|right> <w> <h> [period] [phase] [on]`) is a rectangle of
//!   `w` x `h` tiles whose bottom-left cell is the object's cell. On the wall clock (so every
//!   client sees the same cycle without traffic) it is calm, then *warns* for
//!   [`GUST_WARN`] s (streaks and flapping banners), then blows for `on` s, pushing whoever is
//!   inside sideways. Dashing cuts straight through it.
//! - An **updraft** (`updraft <h> [period] [phase] [on]`) is a column two tiles wide whose base
//!   is the object's cell (it rises `h` tiles). Inside it the player rises (hold Down to sink
//!   out of it). With a `period` it *breathes*: on for `on` s, off for the rest (a short
//!   sputter warns before it stops). Period 0 = always on.
//!
//! Wind only moves players (each client its own player), never enemies or loot.

use super::math::{Rect, V2};
use super::zone::{ObjKind, TILE, ZoneDef, ZoneObject};

/// Gust warning before it blows (seconds).
pub const GUST_WARN: f64 = 0.9;
/// Default gust push (px/s added to the player's horizontal target speed).
pub const GUST_PUSH: f32 = 150.0;
/// Upward acceleration inside an updraft (px/s^2, on top of cancelling gravity).
pub const UPDRAFT_LIFT: f32 = 520.0;
/// Fastest rise inside an updraft (px/s).
pub const UPDRAFT_RISE: f32 = 200.0;
/// An updraft sputters this long before it stops (seconds).
pub const UPDRAFT_SPUTTER: f64 = 0.8;

/// External air acting on a player this tick (sum of every current they stand in).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AirCurrent {
    /// Horizontal push (px/s added to the target speed; negative = to the left).
    pub push: f32,
    /// Upward lift (px/s^2 beyond gravity; 0 = none).
    pub lift: f32,
}

impl AirCurrent {
    pub fn is_calm(&self) -> bool {
        self.push == 0.0 && self.lift == 0.0
    }

    pub fn add(&mut self, o: AirCurrent) {
        self.push += o.push;
        self.lift = self.lift.max(o.lift);
    }
}

/// Stage of a cycling current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Calm,
    /// About to blow (gust) / about to stop (updraft sputter).
    Warn,
    Blowing,
}

/// Gust stage at wall-clock `clock`: blows for `on` s at the start of each `period`, warns
/// for [`GUST_WARN`] s before that.
pub fn gust_stage(clock: f64, period: f64, phase: f64, on: f64) -> Stage {
    let period = period.max(on + GUST_WARN + 0.5);
    let t = (clock + phase).rem_euclid(period);
    if t < on {
        Stage::Blowing
    } else if t >= period - GUST_WARN {
        Stage::Warn
    } else {
        Stage::Calm
    }
}

/// Updraft stage: always blowing with `period` 0; otherwise on for `on` s per period (the last
/// [`UPDRAFT_SPUTTER`] s of that is the warning), calm for the rest.
pub fn updraft_stage(clock: f64, period: f64, phase: f64, on: f64) -> Stage {
    if period <= 0.0 {
        return Stage::Blowing;
    }
    let period = period.max(on + 0.5);
    let t = (clock + phase).rem_euclid(period);
    if t < on - UPDRAFT_SPUTTER {
        Stage::Blowing
    } else if t < on {
        Stage::Warn
    } else {
        Stage::Calm
    }
}

/// A current placed in a zone, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Current {
    pub area: Rect,
    pub kind: CurrentKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurrentKind {
    Gust {
        dir: f32,
        period: f64,
        phase: f64,
        on: f64,
    },
    Updraft {
        period: f64,
        phase: f64,
        on: f64,
    },
}

impl Current {
    pub fn stage(&self, clock: f64) -> Stage {
        match self.kind {
            CurrentKind::Gust {
                period, phase, on, ..
            } => gust_stage(clock, period, phase, on),
            CurrentKind::Updraft { period, phase, on } => updraft_stage(clock, period, phase, on),
        }
    }

    /// What this current does to a body at `feet` (an updraft still lifts while sputtering).
    pub fn air_at(&self, feet: V2, clock: f64) -> AirCurrent {
        let probe = V2::new(feet.x, feet.y - 8.0);
        if !self.area.contains(probe) {
            return AirCurrent::default();
        }
        match (self.kind, self.stage(clock)) {
            (CurrentKind::Gust { dir, .. }, Stage::Blowing) => AirCurrent {
                push: dir * GUST_PUSH,
                lift: 0.0,
            },
            (CurrentKind::Updraft { .. }, Stage::Blowing | Stage::Warn) => AirCurrent {
                push: 0.0,
                lift: UPDRAFT_LIFT,
            },
            _ => AirCurrent::default(),
        }
    }
}

/// Every current in a zone.
pub fn currents(zone: &ZoneDef) -> Vec<Current> {
    zone.objects.iter().filter_map(current_of).collect()
}

/// The current a zone object makes, if it is a gust lane or an updraft.
pub fn current_of(o: &ZoneObject) -> Option<Current> {
    {
        {
            let (x, y) = (o.cell.0 as f32 * TILE, o.cell.1 as f32 * TILE);
            match o.kind {
                ObjKind::Gust {
                    dir,
                    w,
                    h,
                    period,
                    phase,
                    on,
                } => Some(Current {
                    // Bottom-left cell; extends right and up.
                    area: Rect::new(x, y + TILE - h * TILE, w * TILE, h * TILE),
                    kind: CurrentKind::Gust {
                        dir: f32::from(dir),
                        period: f64::from(period),
                        phase: f64::from(phase),
                        on: f64::from(on),
                    },
                }),
                ObjKind::Updraft {
                    h,
                    period,
                    phase,
                    on,
                } => Some(Current {
                    // Two tiles wide from the base cell, rising `h` tiles (its base included).
                    area: Rect::new(x, y + TILE - h * TILE, 2.0 * TILE, h * TILE),
                    kind: CurrentKind::Updraft {
                        period: f64::from(period),
                        phase: f64::from(phase),
                        on: f64::from(on),
                    },
                }),
                _ => None,
            }
        }
    }
}

/// Sum of the zone's currents at `feet`.
pub fn air_at(currents: &[Current], feet: V2, clock: f64) -> AirCurrent {
    let mut a = AirCurrent::default();
    for c in currents {
        a.add(c.air_at(feet, clock));
    }
    a
}

/// The Soughmother's inhale: a pull toward `mouth` for a player at `feet`, weaker with
/// distance (players beyond `range` px are not pulled).
pub fn inhale_pull(mouth: V2, feet: V2, strength: f32, range: f32) -> AirCurrent {
    let dx = mouth.x - feet.x;
    let d = dx.abs();
    if d > range || d < 6.0 {
        return AirCurrent::default();
    }
    let falloff = 1.0 - 0.5 * (d / range);
    AirCurrent {
        push: dx.signum() * strength * falloff,
        lift: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gust_cycle_warns_then_blows() {
        // period 4, on 1.5: blow 0..1.5, calm 1.5..3.1, warn 3.1..4
        assert_eq!(gust_stage(0.2, 4.0, 0.0, 1.5), Stage::Blowing);
        assert_eq!(gust_stage(2.0, 4.0, 0.0, 1.5), Stage::Calm);
        assert_eq!(gust_stage(3.5, 4.0, 0.0, 1.5), Stage::Warn);
        assert_eq!(gust_stage(4.1, 4.0, 0.0, 1.5), Stage::Blowing);
        // A phase shifts it; a too-short period is stretched so the warning always fits.
        assert_eq!(gust_stage(2.0, 4.0, 2.0, 1.5), Stage::Blowing);
        let mut saw_warn = false;
        for i in 0..100 {
            saw_warn |= gust_stage(f64::from(i) * 0.05, 1.0, 0.0, 1.0) == Stage::Warn;
        }
        assert!(saw_warn);
    }

    #[test]
    fn updraft_breathes() {
        assert_eq!(updraft_stage(123.4, 0.0, 0.0, 0.0), Stage::Blowing);
        assert_eq!(updraft_stage(1.0, 6.0, 0.0, 3.0), Stage::Blowing);
        assert_eq!(updraft_stage(2.5, 6.0, 0.0, 3.0), Stage::Warn);
        assert_eq!(updraft_stage(4.0, 6.0, 0.0, 3.0), Stage::Calm);
    }

    #[test]
    fn currents_from_a_zone_push_and_lift() {
        let src = "zone t\nname T\nbiome gale\nmap 0 0\n\
                   legend g gust right 6 3 4 0 2\nlegend u updraft 5\n\
                   grid\n\
                   ##############\n\
                   #............#\n\
                   #............#\n\
                   #............#\n\
                   #............#\n\
                   #P.g.....u...#\n\
                   ##############\nend\n";
        let z = ZoneDef::parse(src).unwrap();
        let cs = currents(&z);
        assert_eq!(cs.len(), 2);
        // Inside the gust lane while it blows: pushed right.
        let feet = V2::new(5.0 * TILE, 6.0 * TILE);
        let a = air_at(&cs, feet, 0.5);
        assert!(a.push > 0.0 && a.lift == 0.0, "{a:?}");
        assert!(air_at(&cs, feet, 2.5).is_calm());
        // Left of the lane: nothing.
        assert!(air_at(&cs, V2::new(1.5 * TILE, 6.0 * TILE), 0.5).is_calm());
        // In the updraft column (cells 9-10), any time: lifted.
        let a = air_at(&cs, V2::new(10.0 * TILE, 6.0 * TILE), 7.0);
        assert!(a.lift > 0.0);
        // Above its top: nothing.
        assert!(air_at(&cs, V2::new(10.0 * TILE, 0.5 * TILE), 7.0).is_calm());
    }

    #[test]
    fn inhale_pulls_toward_the_mouth() {
        let m = V2::new(100.0, 50.0);
        assert!(inhale_pull(m, V2::new(20.0, 50.0), 120.0, 300.0).push > 0.0);
        assert!(inhale_pull(m, V2::new(200.0, 50.0), 120.0, 300.0).push < 0.0);
        assert!(inhale_pull(m, V2::new(500.0, 50.0), 120.0, 300.0).is_calm());
        let near = inhale_pull(m, V2::new(80.0, 50.0), 120.0, 300.0).push;
        let far = inhale_pull(m, V2::new(-150.0, 50.0), 120.0, 300.0).push;
        assert!(near > far);
    }
}
