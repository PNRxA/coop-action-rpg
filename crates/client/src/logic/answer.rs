//! Answering a card that comes up in the middle of play (a trade, a duel) with keys that are for
//! something else: Jump is the yes and Dash the no. The card takes nothing away from play, so the
//! two still jump and dash; an answer is what nobody does by accident. Whoever stands still with
//! nothing pressed presses one of them, and nothing else, and holds it.
//!
//! With the option for taps in place of holds it is two taps: the first one begins to fill the
//! button, and once it is full the same key again is the answer. Any other press in between, the
//! same key too early among them, takes it back.

/// Standing still with nothing pressed this long before a press can begin an answer.
pub const ARM_SECS: f32 = 0.35;
/// How long the key is held. (A jump as high as can be needs 0.4 s.)
pub const HOLD_SECS: f32 = 0.6;
/// With taps: how long the button takes to fill, and how long it then waits for the second.
pub const FILL_SECS: f32 = 1.0;
pub const AGAIN_SECS: f32 = 3.0;

/// The hands, and what we do, this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hands {
    /// The card is on screen, and nothing else has the keys.
    pub shown: bool,
    /// We stand on the ground and aim at nothing.
    pub still: bool,
    /// All actions that are pressed, a bit each, and the two that answer.
    pub down: u128,
    pub yes: u128,
    pub no: u128,
    /// Taps in place of holds.
    pub taps: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    #[default]
    Idle,
    /// The key is held (or was tapped) for `t` seconds; `with`: what else that input does.
    Fill { yes: bool, t: f32, with: u128 },
    /// Tapped once, and full.
    Full { yes: bool, t: f32, with: u128 },
}

/// How far an answer is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Answer {
    stage: Stage,
    still: f32,
    was: u128,
}

impl Answer {
    /// What was answered this tick, if anything.
    pub fn tick(&mut self, dt: f32, h: &Hands) -> Option<bool> {
        let fresh = h.down & !self.was;
        self.was = h.down;
        if !h.shown {
            (self.stage, self.still) = (Stage::Idle, 0.0);
            return None;
        }
        match self.stage {
            Stage::Idle => {
                let armed = self.armed();
                self.still = if h.still && h.down == 0 {
                    self.still + dt
                } else {
                    0.0
                };
                // (One input may be both: the one that also confirms in menus says yes.)
                let yes = fresh & h.yes != 0;
                if armed && (yes || fresh & h.no != 0) {
                    self.stage = Stage::Fill {
                        yes,
                        t: 0.0,
                        with: fresh,
                    };
                }
                None
            }
            Stage::Fill { yes, t, with } => {
                let key = if yes { h.yes } else { h.no };
                let t = t + dt;
                let broken = if h.taps {
                    fresh != 0
                } else {
                    fresh & !with != 0 || h.down & key == 0
                };
                self.stage = match (broken, h.taps) {
                    (true, _) => Stage::Idle,
                    (_, true) if t >= FILL_SECS => Stage::Full { yes, t: 0.0, with },
                    (_, false) if t >= HOLD_SECS => {
                        self.stage = Stage::Idle;
                        return Some(yes);
                    }
                    _ => Stage::Fill { yes, t, with },
                };
                None
            }
            Stage::Full { yes, t, with } => {
                let key = if yes { h.yes } else { h.no };
                let t = t + dt;
                if fresh != 0 || t > AGAIN_SECS {
                    self.stage = Stage::Idle;
                    return (fresh & key != 0 && fresh & !with == 0).then_some(yes);
                }
                self.stage = Stage::Full { yes, t, with };
                None
            }
        }
    }

    /// A press now would begin an answer.
    fn armed(&self) -> bool {
        self.still >= ARM_SECS
    }

    /// The card says which keys answer (else: that one has to stand still).
    pub fn ready(&self) -> bool {
        self.armed() || self.stage != Stage::Idle
    }

    /// How full which button is.
    pub fn fill(&self, taps: bool) -> Option<(bool, f32)> {
        match self.stage {
            Stage::Idle => None,
            Stage::Fill { yes, t, .. } => {
                let all = if taps { FILL_SECS } else { HOLD_SECS };
                Some((yes, (t / all).min(1.0)))
            }
            Stage::Full { yes, .. } => Some((yes, 1.0)),
        }
    }

    /// The same key once more is the answer (with taps).
    pub fn again(&self) -> Option<bool> {
        match self.stage {
            Stage::Full { yes, .. } => Some(yes),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const JUMP: u128 = 1;
    const DASH: u128 = 2;
    const LEFT: u128 = 4;

    fn hands(down: u128, still: bool, taps: bool) -> Hands {
        Hands {
            shown: true,
            still,
            down,
            yes: JUMP,
            no: DASH,
            taps,
        }
    }

    /// Plays `secs` with `down` pressed; the answer, if one came.
    fn play(a: &mut Answer, secs: f32, down: u128, taps: bool) -> Option<bool> {
        let still = down == 0;
        let n = (secs / DT).round() as u32;
        (0..n).find_map(|_| a.tick(DT, &hands(down, still, taps)))
    }

    #[test]
    fn a_hold_answers_and_a_tap_does_not() {
        for (key, yes) in [(JUMP, true), (DASH, false)] {
            let mut a = Answer::default();
            assert_eq!(play(&mut a, 0.5, 0, false), None);
            assert!(a.ready());
            assert_eq!(play(&mut a, 0.3, key, false), None);
            let (which, f) = a.fill(false).unwrap();
            assert!(which == yes && (0.4..0.6).contains(&f), "{f}");
            assert_eq!(play(&mut a, 0.1, 0, false), None);
            assert!(a.fill(false).is_none() && !a.ready(), "let go too early");
            assert_eq!(play(&mut a, 0.5, 0, false), None);
            assert_eq!(play(&mut a, 0.7, key, false), Some(yes));
        }
    }

    #[test]
    fn a_press_from_before_never_counts() {
        // Held since before the card came, or pressed before it took keys.
        let mut a = Answer::default();
        a.tick(
            DT,
            &Hands {
                shown: false,
                ..hands(JUMP, true, false)
            },
        );
        assert_eq!(play(&mut a, 20.0, JUMP, false), None);
        let mut a = Answer::default();
        assert_eq!(play(&mut a, 0.2, 0, false), None);
        assert_eq!(play(&mut a, 20.0, DASH, false), None);
        // Nobody who runs or is in the air begins one, however long they hold it.
        let mut a = Answer::default();
        play(&mut a, 1.0, LEFT, false);
        assert_eq!(play(&mut a, 20.0, LEFT | JUMP, false), None);
        // Running off, or a slash, in the middle of a hold takes it back.
        let mut a = Answer::default();
        play(&mut a, 0.5, 0, false);
        assert_eq!(play(&mut a, 0.4, JUMP, false), None);
        assert_eq!(play(&mut a, 5.0, JUMP | LEFT, false), None);
        // So does the card going away.
        let mut a = Answer::default();
        play(&mut a, 0.5, 0, false);
        play(&mut a, 0.4, JUMP, false);
        a.tick(
            DT,
            &Hands {
                shown: false,
                ..hands(JUMP, true, false)
            },
        );
        assert_eq!(play(&mut a, 5.0, JUMP, false), None);
    }

    #[test]
    fn mashing_jump_and_dash_answers_nothing() {
        // As the card comes up and for 20 s, at any pace, with rests in which it takes keys.
        for taps in [false, true] {
            for (n, (on, off)) in [
                (0.05, 0.05),
                (0.1, 0.15),
                (0.2, 0.1),
                (0.4, 0.4),
                (0.45, 0.5),
                (0.1, 0.7),
            ]
            .into_iter()
            .enumerate()
            {
                for keys in [[JUMP, JUMP], [DASH, DASH], [JUMP, DASH]] {
                    let mut a = Answer::default();
                    let mut t = 0.0;
                    let mut i = n;
                    while t < 20.0 {
                        let got = play(&mut a, on, keys[i % 2], taps)
                            .or_else(|| play(&mut a, off, 0, taps));
                        assert_eq!(got, None, "taps={taps} {on}/{off} at {t:.1} s");
                        t += on + off;
                        i += 1;
                    }
                }
            }
        }
    }

    #[test]
    fn with_taps_the_second_one_answers() {
        for (key, yes) in [(JUMP, true), (DASH, false)] {
            let mut a = Answer::default();
            play(&mut a, 0.5, 0, true);
            assert_eq!(play(&mut a, 0.1, key, true), None);
            assert_eq!(play(&mut a, 0.5, 0, true), None);
            assert_eq!(a.again(), None);
            assert_eq!(play(&mut a, 0.6, 0, true), None);
            assert_eq!(a.again(), Some(yes));
            let mut other = a;
            assert_eq!(play(&mut a, 0.1, key, true), Some(yes));
            // Another key takes it back, and so does waiting.
            assert_eq!(play(&mut other, 0.1, LEFT, true), None);
            assert_eq!(other.again(), None);
            assert_eq!(play(&mut other, 0.5, 0, true), None);
            play(&mut other, 0.1, key, true);
            play(&mut other, 5.0, 0, true);
            assert_eq!(other.again(), None);
        }
        // A hold is a tap here.
        let mut a = Answer::default();
        play(&mut a, 0.5, 0, true);
        assert_eq!(play(&mut a, 20.0, JUMP, true), None);
    }

    #[test]
    fn one_input_for_both_says_yes() {
        let mut a = Answer::default();
        play(&mut a, 0.5, 0, false);
        assert_eq!(play(&mut a, 0.7, JUMP | DASH | LEFT, false), Some(true));
    }
}
