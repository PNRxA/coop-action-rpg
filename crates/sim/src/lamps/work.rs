//! What is done about a dead lamp post until it can carry a lamp again: one small state for each post, a byte that
//! everybody in the zone sees as the prop `lamp/<post>`. Several hands work on the same one.

use super::Reason;

/// What somebody does ([`coop_protocol::GameEvent::LampWork`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Pours what is left of a can: 1 to [`GULPS`].
    Pour(u8),
    /// A blow in time at the crooked post; 2 = right in the middle.
    Strike(u8),
    /// Cuts through a knot of the vine, 0 to 2. The post's own can only go last.
    Cut(u8),
    /// Keeps it company for another [`SIT_EVERY`] seconds; 2 = and plays something.
    Sit(u8),
    /// Knocks at a post something lives in.
    Rouse,
    /// Takes the empty nest out.
    Clear,
    /// Says the right name.
    Name,
}

impl Act {
    pub fn wire(self) -> (u8, u8) {
        match self {
            Act::Pour(n) => (0, n),
            Act::Strike(n) => (1, n),
            Act::Cut(n) => (2, n),
            Act::Sit(n) => (3, n),
            Act::Rouse => (4, 0),
            Act::Clear => (5, 0),
            Act::Name => (6, 0),
        }
    }

    pub fn read(what: u8, arg: u8) -> Option<Act> {
        Some(match what {
            0 => Act::Pour(arg.clamp(1, GULPS)),
            1 => Act::Strike(arg.clamp(1, 2)),
            2 if arg < KNOTS => Act::Cut(arg),
            3 => Act::Sit(arg.clamp(1, 2)),
            4 => Act::Rouse,
            5 => Act::Clear,
            6 => Act::Name,
            _ => return None,
        })
    }
}

/// What a full can holds, and what a dry lamp drinks. Every blow the bearer takes spills one.
pub const GULPS: u8 = 3;
/// Blows that set a post upright; one right in the middle counts for two.
pub const BLOWS: u8 = 8;
pub const KNOTS: u8 = 3;
/// How often somebody who sits by a shy lamp says so, and how often that is wanted (alone half a minute).
pub const SIT_EVERY: f32 = 2.0;
pub const SITS: u8 = 14;

/// The post can carry a lamp.
pub const MENDED: u8 = 100;
/// What lived in a nested one is up, or gone.
pub const ROUSED: u8 = 1;
pub const EMPTY: u8 = 2;

/// What comes of an act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comes {
    Nothing,
    /// The state is another now.
    Of(u8),
    /// Whatever lives in it comes out.
    Lodgers,
}

/// What `act` makes of a post that went out for `why` and stands at `state`.
pub fn done(why: Reason, state: u8, act: Act) -> Comes {
    if state == MENDED {
        return Comes::Nothing;
    }
    let up_to = |n: u8, all: u8| Comes::Of(if n >= all { MENDED } else { n });
    match (why, act) {
        (Reason::Dry, Act::Pour(n)) => up_to(state.saturating_add(n), GULPS),
        (Reason::Crooked, Act::Strike(n)) => up_to(state.saturating_add(n), BLOWS),
        (Reason::Choked, Act::Cut(k)) => {
            let now = state | 1 << k;
            if now == state {
                Comes::Nothing
            } else {
                Comes::Of(if now == (1 << KNOTS) - 1 { MENDED } else { now })
            }
        }
        (Reason::Shy, Act::Sit(n)) => up_to(state.saturating_add(n), SITS),
        (Reason::Nested, Act::Rouse) if state == 0 => Comes::Lodgers,
        (Reason::Nested, Act::Clear) if state == EMPTY => Comes::Of(MENDED),
        (Reason::Named, Act::Name) => Comes::Of(MENDED),
        _ => Comes::Nothing,
    }
}

/// How far that is, 0 to 1.
pub fn share(why: Reason, state: u8) -> f32 {
    if state >= MENDED {
        return 1.0;
    }
    let of = |all: u8| f32::from(state) / f32::from(all);
    match why {
        Reason::Dry => of(GULPS),
        Reason::Crooked => of(BLOWS),
        Reason::Choked => state.count_ones() as f32 / f32::from(KNOTS),
        Reason::Shy => of(SITS),
        Reason::Nested => of(3),
        Reason::Named => 0.0,
    }
    .clamp(0.0, 1.0)
}

/// A state as it may come from a store or the wire: one that can't be is none. What had come out of a nest when the
/// zone was put down has gone back into it.
pub fn sound(why: Reason, state: u8) -> u8 {
    let most = match why {
        Reason::Dry => GULPS - 1,
        Reason::Crooked => BLOWS - 1,
        Reason::Choked => (1 << KNOTS) - 2,
        Reason::Shy => SITS - 1,
        Reason::Nested if state == EMPTY => EMPTY,
        Reason::Nested | Reason::Named => 0,
    };
    if state == MENDED || state <= most {
        state
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(why: Reason, acts: &[Act]) -> u8 {
        acts.iter().fold(0, |s, a| match done(why, s, *a) {
            Comes::Of(s) => s,
            Comes::Lodgers => EMPTY,
            Comes::Nothing => s,
        })
    }

    #[test]
    fn every_reason_can_be_put_right_and_only_by_what_it_wants() {
        let right: [(Reason, Vec<Act>); 6] = [
            (Reason::Dry, vec![Act::Pour(1), Act::Pour(2)]),
            (Reason::Nested, vec![Act::Rouse, Act::Clear]),
            (
                Reason::Crooked,
                vec![
                    Act::Strike(2),
                    Act::Strike(2),
                    Act::Strike(2),
                    Act::Strike(2),
                ],
            ),
            (Reason::Choked, vec![Act::Cut(2), Act::Cut(0), Act::Cut(1)]),
            (Reason::Shy, vec![Act::Sit(1); SITS as usize]),
            (Reason::Named, vec![Act::Name]),
        ];
        for (why, acts) in &right {
            assert_eq!(all(*why, acts), MENDED, "{why:?}");
            assert_ne!(all(*why, &acts[1..]), MENDED, "{why:?}");
            for (other, acts) in right.iter().filter(|r| r.0 != *why) {
                assert_eq!(all(*why, acts), 0, "{why:?} by what {other:?} wants");
            }
            assert_eq!(done(*why, MENDED, acts[0]), Comes::Nothing);
        }
    }

    #[test]
    fn the_same_knot_counts_once_and_a_tune_for_two() {
        assert_eq!(all(Reason::Choked, &[Act::Cut(1); 5]), 2);
        assert_eq!(all(Reason::Shy, &[Act::Sit(2); 7]), MENDED);
    }

    #[test]
    fn whatever_comes_over_the_wire_is_an_act_or_none() {
        for what in 0..=255u8 {
            for arg in [0, 1, 2, 3, 9, 255] {
                let Some(a) = Act::read(what, arg) else {
                    continue;
                };
                assert_eq!(Act::read(a.wire().0, a.wire().1), Some(a));
                for why in Reason::ALL {
                    for state in 0..=255u8 {
                        let s = sound(why, state);
                        if let Comes::Of(n) = done(why, s, a) {
                            assert_eq!(sound(why, n), n, "{why:?} {s} {a:?}");
                        }
                        assert!((0.0..=1.0).contains(&share(why, s)));
                    }
                }
            }
        }
    }
}
