//! Settings -> Access -> Limit flashing: every flash asks here first, engine-free.
//!
//! The measure is WCAG 2.3.1: nothing may flash more than three times in any second. This keeps
//! one below it: two bursts in any one second over the whole view. A burst is a moment
//! ([`BURST`]): what lights up together is seen as one flash. Whatever comes too soon after two
//! bursts is dimmed to [`DIMMED`] of its strength, never delayed: a late flash would tell a lie
//! about when the blow landed.

/// Bursts allowed in any [`WINDOW`].
pub const PER_SECOND: usize = 2;
/// Seconds looked back. A little over one: frames do not fall on whole seconds.
pub const WINDOW: f64 = 1.05;
/// Flashes that start this close together are one flash to the eye.
pub const BURST: f64 = 0.05;
/// What is left of a flash over the limit.
pub const DIMMED: f32 = 0.12;
/// A lit thing not heard of for this long has gone dark (several frames, also on a slow machine).
const HOLD: f64 = 0.15;
/// Things that can flash at once and be told apart; more than are ever on screen.
const SLOTS: usize = 64;

#[derive(Debug, Clone, Copy)]
struct Lit {
    key: i64,
    seen: f64,
    share: f32,
}

/// Seconds in which a light that stays comes up from the share it was dimmed to.
const EASE: f32 = 0.6;

/// Share of a light that stays for a while, `age` seconds after it began with `share`: over the
/// limit it comes up slowly (which is no flash), because where it lies must be seen.
pub fn come_up(share: f32, age: f32) -> f32 {
    share + (1.0 - share) * (age / EASE).clamp(0.0, 1.0)
}

/// The flashes of the last second.
#[derive(Debug)]
pub struct Limiter {
    /// When the last bursts started, oldest first.
    bursts: [f64; PER_SECOND],
    lit: Vec<Lit>,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            bursts: [f64::NEG_INFINITY; PER_SECOND],
            lit: Vec::with_capacity(SLOTS),
        }
    }
}

impl Limiter {
    /// A single flash that starts `now` (seconds): the share of its strength it may have.
    pub fn ask(&mut self, now: f64) -> f32 {
        let last = self.bursts[PER_SECOND - 1];
        // (A clock that went back: another session.)
        if now < last {
            self.bursts = [f64::NEG_INFINITY; PER_SECOND];
        } else if now - last <= BURST {
            return 1.0;
        }
        if now - self.bursts[0] <= WINDOW {
            return DIMMED;
        }
        self.bursts.rotate_left(1);
        self.bursts[PER_SECOND - 1] = now;
        1.0
    }

    /// The same for something that says every frame that it is lit (`key`: which thing): what it
    /// was given when it lit up holds until it goes dark ([`Limiter::dark`], or it stops asking).
    pub fn hold(&mut self, key: i64, now: f64) -> f32 {
        self.lit.retain(|l| now >= l.seen && now - l.seen <= HOLD);
        if let Some(l) = self.lit.iter_mut().find(|l| l.key == key) {
            l.seen = now;
            return l.share;
        }
        let share = self.ask(now);
        if self.lit.len() < SLOTS {
            self.lit.push(Lit {
                key,
                seen: now,
                share,
            });
        }
        share
    }

    /// `key` is not lit any more: the next time counts as a new flash.
    pub fn dark(&mut self, key: i64) {
        self.lit.retain(|l| l.key != key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stays_comes_up_to_full_strength() {
        assert_eq!(come_up(0.35, 0.0), 0.35);
        assert!(come_up(0.35, 0.1) < 0.5, "not at once");
        assert_eq!(come_up(0.35, 3.0), 1.0);
        assert_eq!(come_up(1.0, 0.0), 1.0);
    }

    /// Most bursts of full flashes in any second.
    fn worst(full: &[f64]) -> usize {
        let mut starts: Vec<f64> = Vec::new();
        for t in full {
            if starts.last().is_none_or(|s| t - s > BURST) {
                starts.push(*t);
            }
        }
        starts
            .iter()
            .map(|a| starts.iter().filter(|b| *b >= a && *b - a <= 1.0).count())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn at_most_two_flashes_in_any_second_however_many_ask() {
        // Blows at every rhythm, for 20 s each.
        for gap in [0.013, 0.05, 0.07, 0.1, 0.21, 0.34, 0.5, 0.9, 1.3] {
            let mut l = Limiter::default();
            let (mut full, mut t) = (Vec::new(), 0.0);
            while t < 20.0 {
                if l.ask(t) == 1.0 {
                    full.push(t);
                }
                t += gap;
            }
            assert!(
                worst(&full) <= PER_SECOND,
                "every {gap} s: {}",
                worst(&full)
            );
            assert!(full.len() >= 15, "every {gap} s: only {}", full.len());
        }
    }

    #[test]
    fn a_calm_fight_is_not_touched_and_extra_flashes_are_dimmed_not_late() {
        let mut l = Limiter::default();
        assert_eq!([l.ask(0.0), l.ask(0.4)], [1.0, 1.0]);
        assert_eq!(l.ask(0.8), DIMMED);
        assert_eq!(l.ask(1.2), 1.0, "the first one is over a second ago");
        for i in 0..20 {
            assert_eq!(l.ask(10.0 + f64::from(i) * 0.7), 1.0);
        }
    }

    #[test]
    fn what_lights_up_together_is_one_flash() {
        let mut l = Limiter::default();
        for i in 0..4 {
            assert_eq!(l.ask(5.0 + f64::from(i) * 0.012), 1.0);
        }
        assert_eq!(l.ask(5.3), 1.0);
        assert_eq!(l.ask(5.6), DIMMED);
    }

    #[test]
    fn a_flash_keeps_its_strength_until_it_goes_dark() {
        let mut l = Limiter::default();
        let frame = 1.0 / 60.0;
        for i in 0..30 {
            assert_eq!(l.hold(1, f64::from(i) * frame), 1.0);
        }
        // Two more things in the same second: the second is one too many and stays dimmed.
        assert_eq!(l.hold(2, 0.6), 1.0);
        for i in 0..6 {
            assert_eq!(l.hold(3, 0.8 + f64::from(i) * frame), DIMMED);
        }
        // Dark in between: it asks anew.
        assert_eq!(l.hold(3, 2.5), 1.0);
        l.dark(3);
        assert_eq!(l.hold(3, 2.6), 1.0);
        l.dark(3);
        assert_eq!(l.hold(3, 2.7), DIMMED);
    }

    #[test]
    fn a_clock_that_starts_over_does_not_lock_the_light_out() {
        let mut l = Limiter::default();
        l.hold(1, 500.0);
        l.ask(500.4);
        assert_eq!(l.ask(1.0), 1.0);
        assert_eq!(l.hold(1, 1.4), 1.0);
    }
}
