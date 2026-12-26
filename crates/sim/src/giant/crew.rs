//! How the giant's hold grows with the players who take part, so that it is work for one and for thirty.
//!
//! - **For whom**: players out on the landing. Whoever only stands under the roof, or has lain there for long,
//!   doesn't count. The number glides ([`toward`]): nobody who comes or goes makes a jump.
//! - **No melting** ([`giving`]): what comes in faster than a part can come undone counts for less and less.
//! - **No dragging** ([`tired`]): past its time in a part of the fight everything counts for more.

use super::Part;

/// It goes to the new number so fast (players a second), up and down.
const UP: f32 = 0.5;
const DOWN: f32 = 0.2;
/// More make no difference.
pub const MOST: f32 = 40.0;

/// The crew it is scaled for a moment later, on its way to `n` players.
pub fn toward(crew: f32, n: u32, dt: f32) -> f32 {
    let to = (n as f32).clamp(1.0, MOST);
    if to > crew {
        (crew + UP * dt * (to / 4.0).max(1.0)).min(to)
    } else {
        (crew - DOWN * dt * (crew / 4.0).max(1.0)).max(to)
    }
}

/// How many times its usual health a part has for `crew` (alone a little less: nobody else is there to run). Each further player adds less than the first:
/// more of them carry, crank and run, and there is room at a knot only for so many.
pub fn health(crew: f32) -> f32 {
    let extra = (crew - 1.0).max(0.0);
    0.72 + 0.28 * extra.min(1.0) + 0.78 * extra.min(7.0) + 0.62 * (extra - 7.0).max(0.0)
}

/// What a knot has of its health when its hand goes out for the lamp, in the last part.
const REACHING: f32 = 0.12;

/// How much of its usual health `p` comes with. `over`: in the last part of the fight.
pub fn share(p: Part, over: bool) -> f32 {
    match p {
        Part::KnotLeft | Part::KnotRight if over => REACHING,
        _ => 1.0,
    }
}

/// A part can't come undone in fewer seconds of blows than this. (A hand that is after the lamp can be struck away at once.)
pub fn least_secs(p: Part, over: bool) -> f32 {
    match p {
        Part::KnotLeft | Part::KnotRight if over => 1.5,
        Part::KnotLeft | Part::KnotRight => 72.0,
        Part::SnagLeft | Part::SnagRight => 45.0,
        Part::Keeping | Part::Line => 110.0,
    }
}

/// A part comes undone in so many windings. After each it can't be got at for [`SHUT`] seconds: time to look what else there
/// is to do.
pub fn windings(p: Part) -> u8 {
    match p {
        Part::SnagLeft | Part::SnagRight => 2,
        _ => 3,
    }
}

pub const SHUT: f32 = 6.0;

/// How many windings of `p` are still tight with `left` of its health.
pub fn tight(p: Part, left: f32) -> u8 {
    (left * f32::from(windings(p)) - 1e-3).ceil().max(0.0) as u8
}

/// What a blow counts for on a part that has been losing `rate` of its health a second and should take `least` seconds at
/// least, percent.
pub fn giving(least: f32, rate: f32, dazzled: bool) -> f32 {
    let most = 1.0 / least * if dazzled { 1.5 } else { 1.0 };
    let bonus = if dazzled { 150.0 } else { 100.0 };
    if rate <= most {
        bonus
    } else {
        // (What is measured is what came of it: so it has to fall off faster than the pace grows. Five times the blows
        // are half as fast again.)
        (bonus * (most / rate).powi(3)).max(3.0)
    }
}

/// (At most what the zone can say of a blow: 250 %.) How much more everything counts after `t` seconds in a part of the fight that should take `par`.
pub fn tired(t: f32, par: f32) -> f32 {
    1.0 + ((t - par).max(0.0) / 60.0).min(1.5)
}

/// So much dims the lamp when somebody falls: alone the fourth fall is one too many, among many a fall is nothing.
pub fn fall_costs(crew: f32) -> f32 {
    30.0 / (1.0 + 0.4 * (crew - 1.0).max(0.0))
}

/// A lost lantern gives it back so much, and a flare.
pub fn lantern_gives(crew: f32) -> f32 {
    (12.0 / (1.0 + 0.15 * (crew - 1.0).max(0.0))).max(3.0)
}

pub const FLARE_GIVES: f32 = 25.0;

/// Lanterns the lamp takes until it flares.
pub fn need(crew: f32) -> u8 {
    (3.0 + crew).round().clamp(4.0, 14.0) as u8
}

/// Seconds between two lanterns that drop by themselves, and how many lie about at once.
pub fn lantern_every(crew: f32) -> f32 {
    (20.0 / (1.0 + 0.5 * (crew - 1.0).max(0.0))).max(3.6)
}

pub fn lanterns_at_once(crew: f32) -> usize {
    (3.0 + crew / 2.0).min(12.0) as usize
}

/// Ravels that are up at once.
pub fn ravels(crew: f32) -> usize {
    (0.4 + crew * 0.7).min(16.0) as usize
}

/// Seconds a winch takes with one at it who never lets go, and what more of them are worth.
pub fn winch_secs(crew: f32) -> f32 {
    24.0 + 6.0 * (crew - 1.0).clamp(0.0, 8.0)
}

pub fn turners(n: u8) -> f32 {
    match n {
        0 => 0.0,
        1 => 1.0,
        2 => 1.5,
        _ => 1.8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_glides_to_the_number_of_players() {
        let mut c = 1.0;
        for _ in 0..60 {
            let next = toward(c, 8, 1.0 / 60.0);
            assert!(next > c && next - c < 0.03);
            c = next;
        }
        for _ in 0..60 * 30 {
            c = toward(c, 8, 1.0 / 60.0);
        }
        assert_eq!(c, 8.0);
        // Thirty at once are counted within half a minute, and gone within a minute and a half.
        for _ in 0..60 * 30 {
            c = toward(c, 30, 1.0 / 60.0);
        }
        assert_eq!(c, 30.0);
        for _ in 0..60 * 90 {
            c = toward(c, 1, 1.0 / 60.0);
        }
        assert_eq!(c, 1.0);
        assert_eq!(toward(MOST, 500, 1.0), MOST);
    }

    #[test]
    fn every_player_adds_and_none_more_than_the_first() {
        let mut last = health(1.0);
        assert!(last < 1.0);
        for n in 2..=40 {
            let h = health(n as f32);
            assert!(h > last && h - last < 1.1);
            last = h;
        }
        assert!((6.0..7.0).contains(&health(8.0)));
        assert!((18.0..22.0).contains(&health(30.0)));
    }

    /// However hard they strike: a part takes about its least time, and the harder it was the less a blow counts.
    #[test]
    fn nothing_melts() {
        for p in Part::ALL {
            for power in [0.5f32, 1.0, 5.0, 50.0] {
                // `power`: times the damage that would undo it in just the least time.
                let (mut left, mut rate, mut t) = (1.0f32, 0.0f32, 0.0f32);
                let dt = 1.0 / 60.0;
                while left > 0.0 && t < 300.0 {
                    let give = giving(least_secs(p, false), rate, false) / 100.0;
                    let took = power / least_secs(p, false) * dt * give;
                    left -= took;
                    rate += (took / dt - rate) * (dt / fight_window());
                    t += dt;
                }
                let least = if power > 10.0 { 0.2 } else { 0.5 };
                assert!(
                    t > least_secs(p, false) * least,
                    "{p:?} at {power}: {t:.1} s"
                );
                if power <= 1.0 {
                    assert!((t - least_secs(p, false) / power).abs() < 0.5);
                }
            }
            assert_eq!(tight(p, 1.0), windings(p));
            assert_eq!((tight(p, 0.01), tight(p, 0.0)), (1, 0));
        }
        assert_eq!(
            (tight(Part::Line, 0.6), tight(Part::SnagLeft, 0.51)),
            (2, 2)
        );
        fn fight_window() -> f32 {
            super::super::fight::RATE_WINDOW
        }
    }

    #[test]
    fn the_lamp_holds_a_few_falls() {
        assert_eq!((100.0 / fall_costs(1.0)).ceil(), 4.0);
        assert!(100.0 / fall_costs(8.0) > 12.0);
        assert!(100.0 / fall_costs(30.0) > 40.0);
        assert_eq!((need(1.0), need(8.0), need(30.0)), (4, 11, 14));
        assert!(tired(10.0, 60.0) == 1.0 && tired(1e6, 60.0) == 2.5);
    }
}
