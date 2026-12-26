//! When the giant comes by the clock: every two hours, the same for everybody, from the server's clock alone.

/// Seconds from one time to the next (at even hours, UTC), and how long it waits at the landing.
pub const EVERY: u64 = 2 * 3600;
pub const WAITS: u64 = 20 * 60;
/// It is announced so long ahead, and once more.
pub const FAR_HORN: u64 = 10 * 60;
pub const NEAR_HORN: u64 = 60;

/// What the clock says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Seconds until it comes.
    In(u64),
    /// It waits down there, for so many seconds yet.
    Here(u64),
}

/// The time that matters at `now` (Unix seconds): its number, and how far off it is. A test may have it come more often
/// (`every`).
pub fn at(now: u64, every: u64) -> (u64, When) {
    let every = every.max(60);
    let waits = WAITS.min(every / 2);
    let (slot, into) = (now / every, now % every);
    if into < waits {
        (slot, When::Here(waits - into))
    } else {
        (slot + 1, When::In(every - into))
    }
}

/// Unix seconds at which time number `slot` begins.
pub fn begins(slot: u64, every: u64) -> u64 {
    slot.saturating_mul(every.max(60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_at_even_hours_and_waits() {
        let day = 20_000 * 86_400;
        for h in 0..24 {
            let (slot, when) = at(day + h * 3600, EVERY);
            if h % 2 == 0 {
                assert_eq!(when, When::Here(WAITS));
                assert_eq!(begins(slot, EVERY), day + h * 3600);
            } else {
                assert_eq!(when, When::In(3600));
            }
        }
        assert_eq!(at(day + WAITS - 1, EVERY).1, When::Here(1));
        let (slot, when) = at(day + WAITS, EVERY);
        assert_eq!(when, When::In(EVERY - WAITS));
        assert_eq!(slot, at(day + EVERY, EVERY).0);
        // A test's own clock; none makes it stumble.
        assert_eq!(at(125, 60).1, When::Here(25));
        assert_eq!(at(u64::MAX, 0).0, u64::MAX / 60);
    }
}
