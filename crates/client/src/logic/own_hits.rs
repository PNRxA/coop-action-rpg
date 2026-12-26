//! Our own hits that the zone hasn't answered yet, and the foes that are down by our count alone.
//!
//! Whoever strikes sees it at once; what came of it is the zone's to say ([`Hit`] → `HitResolved`). A foe
//! with no more health than our unanswered hits take goes down on our screen, and gets up again should the
//! zone know better. Nothing is earned by it. Blows that the foe may yet foil don't count towards that.

use coop_protocol::{EntityId, Hit};

/// Answers come in the order of the hits, or nearly: a blow may cause another one that is sent first.
const ASTRAY: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sent {
    pub hit: Hit,
    /// What it takes from the foe, as far as we can tell.
    pub worth: i32,
    /// Nothing the foe does in the next moment can change that.
    pub sure: bool,
    /// When (s).
    pub at: f64,
}

#[derive(Debug, Clone, Default)]
pub struct OwnHits {
    /// By their numbers, unless one overtook another.
    sent: Vec<Sent>,
    /// Which, and since when.
    down: Vec<(EntityId, f64)>,
    /// Foes that went down by our count so far, and how many of them got up again.
    downs: u32,
    wrong: u32,
}

impl OwnHits {
    pub fn sent(&mut self, hit: Hit, worth: i32, sure: bool, at: f64) {
        self.sent.push(Sent {
            hit,
            worth,
            sure,
            at,
        });
    }

    /// The zone answered `seq`: that one is settled, and what is much older never will be.
    pub fn answered(&mut self, seq: u32) {
        self.sent
            .retain(|s| s.hit.seq != seq && s.hit.seq.saturating_add(ASTRAY) > seq);
    }

    /// Forgets hits nobody has answered for `ttl` seconds.
    pub fn expire(&mut self, now: f64, ttl: f64) {
        self.sent.retain(|s| now - s.at <= ttl);
    }

    pub fn len(&self) -> usize {
        self.sent.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sent.is_empty()
    }

    /// What our unanswered hits take from `foe`.
    pub fn worth_on(&self, foe: EntityId) -> i32 {
        Self::sum(self.on(foe))
    }

    /// Of that, what is sure.
    fn sure_on(&self, foe: EntityId) -> i32 {
        Self::sum(self.on(foe).filter(|s| s.sure))
    }

    fn on(&self, foe: EntityId) -> impl Iterator<Item = &Sent> {
        self.sent.iter().filter(move |s| s.hit.entity == foe)
    }

    fn sum<'a>(hits: impl Iterator<Item = &'a Sent>) -> i32 {
        hits.fold(0, |n, s| n.saturating_add(s.worth.max(0)))
    }

    /// Whether `foe`, with `hp` by the zone's last word, goes down by our count now.
    pub fn fells(&mut self, foe: EntityId, hp: i32, now: f64) -> bool {
        if hp <= 0 || self.is_down(foe) || self.sure_on(foe) < hp {
            return false;
        }
        self.down.push((foe, now));
        self.downs += 1;
        true
    }

    pub fn is_down(&self, foe: EntityId) -> bool {
        self.down.iter().any(|d| d.0 == foe)
    }

    /// The foes that are down by our count, and since when.
    pub fn downed(&self) -> Vec<(EntityId, f64)> {
        self.down.clone()
    }

    /// `foe` was downed by our count and has `hp` by the zone's last word: `Some(true)`, it did fall;
    /// `Some(false)`, it gets up; `None`, that isn't settled yet.
    pub fn settles(&mut self, foe: EntityId, hp: i32) -> Option<bool> {
        let right = hp <= 0;
        if !right && self.sure_on(foe) >= hp {
            return None;
        }
        self.down.retain(|d| d.0 != foe);
        self.wrong += u32::from(!right);
        Some(right)
    }

    /// How many got up again, of how many.
    pub fn wrong_downs(&self) -> (u32, u32) {
        (self.wrong, self.downs)
    }

    /// The unanswered hits, oldest first, for whoever settles them now. (Whether the foes they brought down
    /// stay so is still to be seen: [`Self::settles`].)
    pub fn take(&mut self) -> Vec<Hit> {
        let mut all = std::mem::take(&mut self.sent);
        all.sort_by_key(|s| s.hit.seq);
        all.into_iter().map(|s| s.hit).collect()
    }

    /// Another zone: neither its foes nor its answers are the old one's.
    pub fn zone_left(&mut self) {
        self.sent.clear();
        self.down.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOE: EntityId = EntityId(3);

    fn hit(seq: u32, entity: EntityId) -> Hit {
        Hit {
            seq,
            entity,
            damage: 5,
            crit: false,
            knockback: [0.0, 0.0],
            hold_ms: 0,
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
        }
    }

    #[test]
    fn a_foe_falls_by_our_count_and_the_zone_agrees() {
        let mut o = OwnHits::default();
        o.sent(hit(1, FOE), 5, true, 0.0);
        assert!(!o.fells(FOE, 9, 0.0));
        o.sent(hit(2, EntityId(4)), 50, true, 0.0);
        assert!(!o.fells(FOE, 9, 0.0), "another one's");
        o.sent(hit(3, FOE), 5, true, 0.1);
        assert!(o.fells(FOE, 9, 0.0) && !o.fells(FOE, 9, 0.0));
        // The first answer: 4 left, and one more hit of 5 on its way.
        o.answered(1);
        assert_eq!(o.settles(FOE, 4), None);
        o.answered(3);
        assert_eq!(o.settles(FOE, 0), Some(true));
        assert!(!o.is_down(FOE));
        assert_eq!(o.wrong_downs(), (0, 1));
    }

    #[test]
    fn it_gets_up_if_the_zone_knows_better() {
        let mut o = OwnHits::default();
        o.sent(hit(1, FOE), 5, true, 0.0);
        assert!(o.fells(FOE, 5, 0.0));
        // A shield took it.
        o.answered(1);
        assert_eq!(o.settles(FOE, 5), Some(false));
        assert_eq!(o.wrong_downs(), (1, 1));
        // Nobody answers at all.
        o.sent(hit(2, FOE), 5, true, 1.0);
        assert!(o.fells(FOE, 5, 0.0));
        o.expire(3.0, 4.0);
        assert_eq!(o.settles(FOE, 5), None);
        o.expire(5.5, 4.0);
        assert_eq!(o.settles(FOE, 5), Some(false));
        assert_eq!(o.wrong_downs(), (2, 2));
    }

    #[test]
    fn a_blow_it_may_foil_shows_but_fells_nobody() {
        let mut o = OwnHits::default();
        o.sent(hit(1, FOE), 5, false, 0.0);
        assert_eq!(o.worth_on(FOE), 5);
        assert!(!o.fells(FOE, 5, 0.0));
        o.sent(hit(2, FOE), 5, true, 0.0);
        assert!(!o.fells(FOE, 9, 0.0));
        assert!(o.fells(FOE, 5, 0.0));
    }

    #[test]
    fn a_hit_that_was_passed_over_is_not_waited_for() {
        let mut o = OwnHits::default();
        for seq in 1..=40 {
            o.sent(hit(seq, FOE), 1, true, 0.0);
        }
        // (One that was sent first may be answered first.)
        o.answered(3);
        o.answered(2);
        assert_eq!(o.len(), 38);
        o.answered(40);
        assert_eq!(o.len(), 15);
    }

    #[test]
    fn who_goes_on_alone_settles_them_in_order() {
        let mut o = OwnHits::default();
        for seq in [2, 1, 3] {
            o.sent(hit(seq, FOE), 1, true, 0.0);
        }
        o.answered(1);
        assert!(o.fells(FOE, 2, 0.0));
        let seqs: Vec<u32> = o.take().iter().map(|h| h.seq).collect();
        assert_eq!(seqs, [2, 3]);
        assert!(o.is_empty());
        // It stands after all: up it gets.
        assert_eq!(o.downed(), [(FOE, 0.0)]);
        assert_eq!(o.settles(FOE, 1), Some(false));
        assert!(!o.is_down(FOE));
    }
}
