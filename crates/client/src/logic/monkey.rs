//! The monkey: random input for long soak sessions (`--monkey=SECS`, smoke stage `monkey`).
//!
//! [`Monkey`] decides which input action to press and for how long (deterministic for a seed),
//! weighted towards play (moving, jumping, fighting) with menus, dialogue, the map and the
//! other hotkeys mixed in. [`Watch`] is the referee: it flags a player who can't move for too
//! long while nothing should stop them, and bad numbers (NaN / negative / over the maximum).
//! The Godot side (`nodes/monkey.rs`, `game.rs`) presses through the real input map and feeds
//! the referee once per second.

use super::loot::Rng;
use super::math::V2;

/// (action, weight, shortest hold s, longest hold s).
pub const ACTIONS: &[(&str, u32, f32, f32)] = &[
    ("move_left", 90, 0.1, 1.6),
    ("move_right", 90, 0.1, 1.6),
    ("move_up", 30, 0.05, 0.4),
    ("move_down", 20, 0.05, 0.4),
    ("jump", 60, 0.05, 0.5),
    ("attack", 60, 0.05, 0.9),
    ("dash", 25, 0.05, 0.1),
    ("use_potion", 4, 0.05, 0.1),
    ("interact", 8, 0.1, 2.0),
    ("ping", 3, 0.05, 0.1),
    ("ability_1", 4, 0.05, 0.1),
    ("ability_2", 4, 0.05, 0.1),
    ("ability_3", 4, 0.05, 0.1),
    ("mend", 3, 0.2, 1.5),
    ("ability_mod", 3, 0.2, 1.0),
    ("inventory", 6, 0.05, 0.1),
    ("menu", 5, 0.05, 0.1),
    ("world_map", 4, 0.05, 0.1),
    ("emote", 3, 0.05, 0.1),
    ("chat", 2, 0.05, 0.1),
    ("inspect", 2, 0.05, 0.1),
    ("ui_accept", 14, 0.05, 0.1),
    ("ui_cancel", 10, 0.05, 0.1),
    ("ui_up", 8, 0.05, 0.1),
    ("ui_down", 8, 0.05, 0.1),
    ("ui_left", 6, 0.05, 0.1),
    ("ui_right", 6, 0.05, 0.1),
    ("ui_tab_next", 4, 0.05, 0.1),
    ("ui_tab_prev", 3, 0.05, 0.1),
];

/// One press: hold `action` for `hold` seconds, starting `after` seconds from now.
#[derive(Debug, Clone, PartialEq)]
pub struct Press {
    pub action: &'static str,
    pub hold: f32,
    pub after: f32,
}

pub struct Monkey {
    rng: Rng,
    total: u32,
}

impl Monkey {
    pub fn new(seed: u32) -> Self {
        Self {
            rng: Rng::new(seed.max(1)),
            total: ACTIONS.iter().map(|a| a.1).sum(),
        }
    }

    /// The next press (the caller waits `after`, presses, releases after `hold`).
    pub fn next_press(&mut self) -> Press {
        let mut k = self.rng.below(self.total);
        let mut pick = ACTIONS[0];
        for a in ACTIONS {
            if k < a.1 {
                pick = *a;
                break;
            }
            k -= a.1;
        }
        Press {
            action: pick.0,
            hold: self.rng.range_f(pick.2, pick.3),
            after: self.rng.range_f(0.02, 0.35),
        }
    }
}

/// What the referee sees once a second.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sample {
    pub t: f32,
    pub pos: V2,
    /// Something legitimately stops the player moving (menu, dialogue, overlay, station, check,
    /// downed, a zone change in progress...).
    pub held: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub kindle: f32,
    pub kindle_max: f32,
}

/// The referee: stuck detection and number sanity.
#[derive(Debug, Clone, Default)]
pub struct Watch {
    /// Seconds of free play without moving more than [`MOVED_PX`].
    still: f32,
    last: Option<V2>,
    last_t: f32,
    pub worst_still: f32,
}

/// Free (not `held`) seconds without moving before the player counts as stuck.
pub const STUCK_SECS: f32 = 30.0;
const MOVED_PX: f32 = 3.0;

impl Watch {
    /// Feeds a sample; returns every problem found.
    pub fn sample(&mut self, s: Sample) -> Vec<String> {
        let mut bad = Vec::new();
        if !s.pos.x.is_finite() || !s.pos.y.is_finite() {
            bad.push(format!("position not finite: {:?}", s.pos));
        }
        if s.max_hp <= 0 || s.hp < 0 || s.hp > s.max_hp {
            bad.push(format!("hp {} / {}", s.hp, s.max_hp));
        }
        if !s.kindle.is_finite() || s.kindle < -0.01 || s.kindle > s.kindle_max + 0.01 {
            bad.push(format!("kindle {} / {}", s.kindle, s.kindle_max));
        }
        let dt = (s.t - self.last_t).max(0.0);
        self.last_t = s.t;
        let moved = self
            .last
            .is_none_or(|p| (p - s.pos).length() > MOVED_PX || !p.x.is_finite());
        self.last = Some(s.pos);
        if s.held || moved {
            self.still = 0.0;
        } else {
            self.still += dt;
            self.worst_still = self.worst_still.max(self.still);
            if self.still >= STUCK_SECS {
                bad.push(format!(
                    "stuck: no movement for {:.0} s of free play at {:?}",
                    self.still, s.pos
                ));
                self.still = 0.0;
            }
        }
        bad
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_are_deterministic_and_cover_play_and_menus() {
        let mut a = Monkey::new(7);
        let mut b = Monkey::new(7);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..4000 {
            let p = a.next_press();
            assert_eq!(p, b.next_press());
            assert!(p.hold > 0.0 && p.after >= 0.0);
            seen.insert(p.action);
        }
        assert_eq!(seen.len(), ACTIONS.len(), "every action gets pressed");
    }

    #[test]
    fn referee_flags_stuck_players_and_bad_numbers() {
        let ok = |t: f32, x: f32, held: bool| Sample {
            t,
            pos: V2::new(x, 10.0),
            held,
            hp: 10,
            max_hp: 20,
            kindle: 5.0,
            kindle_max: 100.0,
        };
        let mut w = Watch::default();
        // Moving: fine.
        for t in 0..40 {
            assert!(w.sample(ok(t as f32, t as f32 * 10.0, false)).is_empty());
        }
        // Standing in a menu for a minute: fine.
        for t in 40..100 {
            assert!(w.sample(ok(t as f32, 400.0, true)).is_empty());
        }
        // Not moving in free play for 30 s: stuck.
        let mut flagged = false;
        for t in 100..140 {
            flagged |= w
                .sample(ok(t as f32, 400.0, false))
                .iter()
                .any(|b| b.starts_with("stuck"));
        }
        assert!(flagged);
        let mut s = ok(200.0, 1.0, false);
        s.pos.x = f32::NAN;
        assert!(!w.sample(s).is_empty());
        let mut s = ok(201.0, 1.0, false);
        s.hp = 30;
        assert!(!w.sample(s).is_empty());
        let mut s = ok(202.0, 1.0, false);
        s.kindle = f32::NAN;
        assert!(!w.sample(s).is_empty());
    }
}
