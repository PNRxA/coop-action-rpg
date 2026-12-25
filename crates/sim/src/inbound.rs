//! How much of what somebody says is listened to and answered.

use std::collections::BTreeMap;

use coop_protocol::PlayerId;

/// Players in one list: everybody in a zone, a world, or ever seen in it.
pub const MAX_PEOPLE: usize = 16_384;

/// How often something others merely say may earn us something ("you healed me", "you revived
/// me"): in bursts up to `most`, then `per_sec`. Far above what a full zone of friends does; it
/// is there so that a stream of such messages can't fill a character's skills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Allowance {
    most: f32,
    per_sec: f32,
    left: f32,
    at: f32,
}

impl Allowance {
    pub const fn new(most: f32, per_sec: f32) -> Self {
        Self {
            most,
            per_sec,
            left: most,
            at: 0.0,
        }
    }

    fn now(&self, now: f32) -> f32 {
        (self.left + (now - self.at).max(0.0) * self.per_sec).min(self.most)
    }

    fn full(&self, now: f32) -> bool {
        self.now(now) >= self.most
    }

    /// Whether it counts, `now` seconds into the session.
    pub fn take(&mut self, now: f32) -> bool {
        self.left = self.now(now);
        self.at = now;
        let ok = self.left >= 1.0;
        if ok {
            self.left -= 1.0;
        }
        ok
    }
}

/// An [`Allowance`] for each player who makes us answer: how much of it we do. What we say then
/// goes out in our name, so somebody who asks without end would make us flood others.
#[derive(Debug, Clone, PartialEq)]
pub struct Answers {
    each: Allowance,
    by: BTreeMap<PlayerId, Allowance>,
    /// When those who have been quiet were last left out.
    swept: f32,
}

impl Answers {
    /// Blows of one player we settle as a zone's simulation. A whirl among forty foes is 400 in
    /// half a second, and nobody goes on like that; the server minds a sender from 1000 messages a
    /// second on.
    pub const fn hits() -> Self {
        Self::new(Allowance::new(2000.0, 400.0))
    }

    /// Knocks at our door (and praise for the room) of one player.
    pub const fn knocks() -> Self {
        Self::new(Allowance::new(20.0, 1.0))
    }

    const fn new(each: Allowance) -> Self {
        Self {
            each,
            by: BTreeMap::new(),
            swept: 0.0,
        }
    }

    /// Whether `who` gets an answer, `now` seconds into the session.
    pub fn to(&mut self, who: PlayerId, now: f32) -> bool {
        if self.by.len() >= MAX_PEOPLE && !self.by.contains_key(&who) {
            // (Whoever has been quiet for long enough counts as new anyway.)
            if now >= self.swept + 1.0 {
                self.swept = now;
                self.by.retain(|_, a| !a.full(now));
            }
            if self.by.len() >= MAX_PEOPLE {
                return false;
            }
        }
        let new = Allowance {
            at: now,
            ..self.each
        };
        self.by.entry(who).or_insert(new).take(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_knocks_without_end_is_not_answered_without_end() {
        let mut door = Answers::knocks();
        // A minute of twenty knocks a second, and somebody else's in between.
        let n = (0..1200).filter(|i| door.to(PlayerId(7), *i as f32 / 20.0));
        assert!((60..=81).contains(&n.count()));
        for i in 0..20 {
            assert!(door.to(PlayerId(1), i as f32 * 3.0));
        }
        // Any number of players makes it no larger than a full world.
        for id in 0..100_000 {
            door.to(PlayerId(id), 60.0);
        }
        assert!(door.by.len() <= MAX_PEOPLE);
        assert!(door.to(PlayerId(200_000), 90.0), "and the quiet make room");
    }
}
