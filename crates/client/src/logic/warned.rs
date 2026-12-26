//! The time to dodge, kept over a bad connection.
//!
//! A foe's warning shows when it arrives, and its strike may hurt as soon as that has. The two take the same
//! way, but not always as long: a warning that had to be sent again comes late, and then the strike would come
//! early. [`Warned`] keeps such a strike back until the wind-up has been on the screen for as long as it was
//! said to be, and a little: how the foe stands comes that much later from then on, and catches up once the
//! attack is over. The zone never strikes before the time it said (`no_strike_comes_before_its_warning_is_over`
//! in `coop-sim`), so what comes earlier has only travelled faster.

use std::collections::VecDeque;

use coop_protocol::EntityState;

use super::enemy_ai::Mode;

/// Beyond the wind-up (s): strikes are told of with the next snapshot, now sooner, now later.
pub const LEAD: f64 = 0.06;
/// How fast a foe catches up (seconds of delay per second).
const CATCH_UP: f64 = 0.5;
/// Shorter than a frame: not worth waiting for (s).
const FRAME: f64 = 0.008;

#[derive(Debug, Clone, Default)]
pub struct Warned {
    /// No strike of the attack it warned of may show before this.
    until: f64,
    /// How much later than it is told the foe shows.
    late: f64,
    told: f64,
    /// Kept back, and until when, in order.
    kept: VecDeque<(f64, EntityState)>,
}

impl Warned {
    /// The warning of an attack shows from `now` on, whose wind-up takes `secs`.
    pub fn warns(&mut self, now: f64, secs: f32) {
        self.until = now + f64::from(secs.clamp(0.0, 10.0)) + LEAD;
    }

    /// The zone says how the foe stands. True: that is kept back ([`Self::due`]).
    pub fn keeps(&mut self, now: f64, st: &EntityState) -> bool {
        if st.hp <= 0 {
            self.clear();
            return false;
        }
        let strikes = matches!(Mode::from_u8(st.ai.mode), Mode::Attack | Mode::Fall);
        if strikes {
            self.late = self.late.max(self.until - now);
        } else {
            self.late = (self.late - CATCH_UP * (now - self.told).max(0.0)).max(0.0);
        }
        self.told = now;
        if self.late < FRAME && self.kept.is_empty() {
            return false;
        }
        // (Nothing overtakes what was said before it.)
        let after = self.kept.back().map_or(now, |k| k.0);
        self.kept.push_back(((now + self.late).max(after), *st));
        true
    }

    /// The next state whose time has come.
    pub fn due(&mut self, now: f64) -> Option<EntityState> {
        if self.kept.front()?.0 > now + FRAME {
            return None;
        }
        let (_, mut st) = self.kept.pop_front()?;
        // (Its health is no matter of when it strikes.)
        if let Some((_, last)) = self.kept.back() {
            (st.hp, st.max_hp) = (last.hp, last.max_hp);
        }
        Some(st)
    }

    /// How long a shot it has fired waits (s).
    pub fn shot_waits(&self, now: f64) -> f64 {
        let wait = self.late.max(self.until - now);
        if wait < FRAME { 0.0 } else { wait }
    }

    /// It is dead, or was never there: nothing it was about to do counts.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(mode: Mode, x: f32) -> EntityState {
        let mut s = EntityState {
            hp: 10,
            max_hp: 10,
            pos: [x, 0.0],
            ..Default::default()
        };
        s.ai.mode = mode as u8;
        s
    }

    /// Plays what arrives when; every state as it shows, and when.
    fn plays(w: &mut Warned, told: &[(f64, EntityState)], till: f64) -> Vec<(f64, EntityState)> {
        let mut out = Vec::new();
        let (mut i, mut now) = (0, told[0].0);
        while now < till {
            while let Some(s) = w.due(now) {
                out.push((now, s));
            }
            while i < told.len() && told[i].0 <= now {
                if !w.keeps(now, &told[i].1) {
                    out.push((now, told[i].1));
                }
                i += 1;
            }
            now += 1.0 / 60.0;
        }
        out
    }

    #[test]
    fn a_strike_waits_for_a_warning_that_came_late() {
        // A wind-up of 0.5 s, whose warning needed 0.2 s more than what came after it.
        let mut w = Warned::default();
        w.warns(0.2, 0.5);
        let told: Vec<_> = (0..40)
            .map(|i| {
                let t = 0.2 + f64::from(i) / 15.0;
                let mode = match t {
                    t if t < 0.5 => Mode::Windup,
                    t if t < 0.9 => Mode::Attack,
                    _ => Mode::Recover,
                };
                (t, st(mode, i as f32))
            })
            .collect();
        let shown = plays(&mut w, &told, 4.0);
        assert_eq!(shown.len(), told.len(), "everything shows");
        assert!(shown.is_sorted_by_key(|s| s.1.pos[0] as i32), "in order");
        let first = |m: Mode| shown.iter().find(|s| s.1.ai.mode == m as u8).unwrap().0;
        assert!((0.74..0.78).contains(&first(Mode::Attack)));
        // It hurts for no shorter and no longer, and is up to date again a second later.
        let hurts = first(Mode::Recover) - first(Mode::Attack);
        assert!((0.3..0.47).contains(&hurts), "{hurts}");
        let (last, x) = (shown.last().unwrap(), told.last().unwrap());
        assert!(last.0 - x.0 < 0.02);
    }

    #[test]
    fn a_strike_in_time_shows_at_once() {
        let mut w = Warned::default();
        w.warns(1.0, 0.5);
        assert!(!w.keeps(1.2, &st(Mode::Windup, 0.0)));
        assert!(!w.keeps(1.57, &st(Mode::Attack, 0.0)));
        assert!(w.shot_waits(1.57) < 1e-9);
        // Nobody was warned at all: whatever it does shows.
        let mut w = Warned::default();
        assert!(!w.keeps(5.0, &st(Mode::Attack, 0.0)));
    }

    #[test]
    fn its_shots_wait_as_long_and_its_death_does_not() {
        let mut w = Warned::default();
        w.warns(1.0, 0.5);
        assert!((w.shot_waits(1.4) - 0.16).abs() < 1e-9);
        assert!(w.keeps(1.4, &st(Mode::Attack, 0.0)));
        // The next one of the volley, too.
        assert!((w.shot_waits(1.7) - 0.16).abs() < 1e-9);
        let mut hurt = st(Mode::Attack, 1.0);
        hurt.hp = 4;
        assert!(w.keeps(1.45, &hurt));
        assert_eq!(w.due(1.5), None);
        assert_eq!(
            w.due(1.561).map(|s| s.hp),
            Some(4),
            "its health is the last heard"
        );
        let mut dead = st(Mode::Idle, 2.0);
        dead.hp = 0;
        assert!(!w.keeps(1.56, &dead));
        assert!(w.due(9.0).is_none() && w.shot_waits(1.56) == 0.0);
    }
}
