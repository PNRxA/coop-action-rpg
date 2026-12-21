//! Face-to-face trading between two players (pure state machine + the commit on a
//! character; the window is `nodes/game/trade.rs`, the wire steps `coop_protocol::TradeStep`).
//!
//! Each side only ever moves its *own* items: when a client holds its own `Ready` and the
//! peer's `Ready` for the very same pair of offers (`rev`s), it commits its half in one step
//! (takes what it gave out of the bag, puts what it got in, adjusts coins) and the game saves
//! at once. So from each player's point of view a trade either happened completely or not at
//! all. Offers are locked once you are ready (only cancelling is possible), and any change of
//! the other side's offer withdraws your readiness, so nobody can be surprised by a late swap.
//! Cheating is not a concern here (a modified client can always give itself items); accidental
//! loss is: items that don't fit the bag at commit time are handed back to the caller to put
//! somewhere safe (stash / dropped at the player's feet), never discarded.

use super::character::Character;
use super::items::Item;

/// Most item stacks one side can offer.
pub const MAX_ITEMS: usize = 8;
/// Players must be this close to start a trade (px, feet to feet).
pub const RANGE: f32 = 72.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// We asked; waiting for their answer.
    Asked,
    /// They asked us; waiting for our answer.
    Invited,
    /// Both windows open.
    Open,
    Done,
    Cancelled,
}

/// What the window should send after a local action.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Offer {
        rev: u16,
        items: Vec<Item>,
        coins: u32,
    },
    Ready {
        rev: u16,
        peer_rev: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeError {
    /// We are ready: the offer is locked until the trade ends.
    Locked,
    NotOpen,
    TooManyItems,
    NotEnoughCoins,
    /// The bag can't hold what we'd get (after what we give away).
    NoRoom,
    /// The bag slot no longer holds what we offered.
    Changed,
}

impl std::fmt::Display for TradeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TradeError::Locked => "your offer is locked (you are ready)",
            TradeError::NotOpen => "the trade isn't open",
            TradeError::TooManyItems => "at most 8 items per offer",
            TradeError::NotEnoughCoins => "not enough coins",
            TradeError::NoRoom => "your bag can't hold what you'd get",
            TradeError::Changed => "your bag changed; offer again",
        })
    }
}

/// One trade, as one side sees it. `peer` is the other player's raw id.
#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    pub peer: u32,
    pub phase: Phase,
    /// Our offer: bag slots and the item each held when offered.
    pub mine: Vec<(usize, Item)>,
    pub my_coins: u32,
    pub my_rev: u16,
    pub theirs: Vec<Item>,
    pub their_coins: u32,
    pub their_rev: u16,
    /// Our readiness: (our rev, their rev) we agreed to.
    pub my_ready: Option<(u16, u16)>,
    /// Their readiness: (their rev, our rev) they agreed to.
    pub their_ready: Option<(u16, u16)>,
    /// They changed their offer after we were ready (shown in the window).
    pub they_changed: bool,
}

impl Trade {
    pub fn asked(peer: u32) -> Self {
        Self::new(peer, Phase::Asked)
    }

    pub fn invited(peer: u32) -> Self {
        Self::new(peer, Phase::Invited)
    }

    fn new(peer: u32, phase: Phase) -> Self {
        Self {
            peer,
            phase,
            mine: Vec::new(),
            my_coins: 0,
            my_rev: 0,
            theirs: Vec::new(),
            their_coins: 0,
            their_rev: 0,
            my_ready: None,
            their_ready: None,
            they_changed: false,
        }
    }

    pub fn open(&mut self) {
        if matches!(self.phase, Phase::Asked | Phase::Invited) {
            self.phase = Phase::Open;
        }
    }

    pub fn is_live(&self) -> bool {
        matches!(self.phase, Phase::Asked | Phase::Invited | Phase::Open)
    }

    /// Replaces our offer (bag slots + coins), checked against `c`. Withdraws nothing on the
    /// other side by itself: the peer sees the new `rev` and its readiness no longer matches.
    pub fn set_offer(
        &mut self,
        c: &Character,
        slots: &[usize],
        coins: u32,
    ) -> Result<Out, TradeError> {
        if self.phase != Phase::Open {
            return Err(TradeError::NotOpen);
        }
        if self.my_ready.is_some() {
            return Err(TradeError::Locked);
        }
        if slots.len() > MAX_ITEMS {
            return Err(TradeError::TooManyItems);
        }
        if coins > c.coins {
            return Err(TradeError::NotEnoughCoins);
        }
        let mut mine = Vec::new();
        for &i in slots {
            if mine.iter().any(|(j, _)| *j == i) {
                continue;
            }
            let it = c.bag.get(i).ok_or(TradeError::Changed)?;
            mine.push((i, it.clone()));
        }
        self.mine = mine;
        self.my_coins = coins;
        self.my_rev = self.my_rev.wrapping_add(1);
        Ok(Out::Offer {
            rev: self.my_rev,
            items: self.mine.iter().map(|(_, it)| it.clone()).collect(),
            coins,
        })
    }

    /// The peer's new offer.
    pub fn on_offer(&mut self, rev: u16, items: Vec<Item>, coins: u32) {
        if !self.is_live() {
            return;
        }
        self.open();
        if self.my_ready.is_some() {
            self.they_changed = true;
        }
        // Our agreement was to their previous offer.
        self.my_ready = None;
        self.their_rev = rev;
        self.theirs = items.into_iter().take(MAX_ITEMS).collect();
        self.their_coins = coins;
    }

    /// We agree to the current pair of offers (checked: we still own what we offer and have
    /// room for what we get).
    pub fn ready(&mut self, c: &Character) -> Result<Out, TradeError> {
        if self.phase != Phase::Open {
            return Err(TradeError::NotOpen);
        }
        self.check(c)?;
        self.my_ready = Some((self.my_rev, self.their_rev));
        self.they_changed = false;
        Ok(Out::Ready {
            rev: self.my_rev,
            peer_rev: self.their_rev,
        })
    }

    pub fn on_ready(&mut self, rev: u16, peer_rev: u16) {
        if self.phase == Phase::Open {
            self.their_ready = Some((rev, peer_rev));
        }
    }

    /// Both sides agreed to exactly the current offers.
    pub fn agreed(&self) -> bool {
        self.phase == Phase::Open
            && self.my_ready == Some((self.my_rev, self.their_rev))
            && self.their_ready == Some((self.their_rev, self.my_rev))
    }

    pub fn cancel(&mut self) {
        if self.phase != Phase::Done {
            self.phase = Phase::Cancelled;
        }
    }

    /// Whether committing would work on `c` right now.
    pub fn check(&self, c: &Character) -> Result<(), TradeError> {
        if c.coins < self.my_coins {
            return Err(TradeError::NotEnoughCoins);
        }
        for (i, it) in &self.mine {
            if c.bag.get(*i) != Some(it) {
                return Err(TradeError::Changed);
            }
        }
        // Room: after taking our items out, everything we get must fit.
        let mut bag = c.bag.clone();
        for (i, _) in &self.mine {
            bag.take(*i);
        }
        for it in &self.theirs {
            if bag.add(it.clone()).is_err() {
                return Err(TradeError::NoRoom);
            }
        }
        Ok(())
    }

    /// Commits our half on `c` (only when [`Self::agreed`]): returns what didn't fit (to be
    /// put somewhere safe by the caller; normally nothing, [`Self::ready`] checked the room).
    /// On an error nothing has changed.
    pub fn commit(&mut self, c: &mut Character) -> Result<Vec<Item>, TradeError> {
        if !self.agreed() {
            return Err(TradeError::NotOpen);
        }
        if c.coins < self.my_coins {
            return Err(TradeError::NotEnoughCoins);
        }
        for (i, it) in &self.mine {
            if c.bag.get(*i) != Some(it) {
                return Err(TradeError::Changed);
            }
        }
        for (i, _) in &self.mine {
            c.bag.take(*i);
        }
        c.coins = c.coins - self.my_coins + self.their_coins;
        let mut overflow = Vec::new();
        for it in &self.theirs {
            if let Err(back) = c.bag.add(it.clone()) {
                overflow.push(back);
            }
        }
        self.phase = Phase::Done;
        Ok(overflow)
    }
}

/// Kinship XP for a finished trade.
pub const TRADE_KINSHIP_XP: f32 = 15.0;

/// Which partners already paid trade XP this session: passing an item back and forth must not
/// farm Kinship (only the first trade with each partner that moved something pays).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XpLedger {
    paid: std::collections::BTreeSet<String>,
}

impl XpLedger {
    /// Kinship XP for a finished trade with `partner` (0 if nothing moved or already paid).
    pub fn xp_for(&mut self, partner: &str, moved: bool) -> f32 {
        if !moved || !self.paid.insert(partner.to_owned()) {
            return 0.0;
        }
        TRADE_KINSHIP_XP
    }
}

impl Trade {
    /// Whether anything changes hands.
    pub fn moves_anything(&self) -> bool {
        !self.mine.is_empty()
            || !self.theirs.is_empty()
            || self.my_coins > 0
            || self.their_coins > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{HEARTY_DRAUGHT, Item, RED_TONIC};

    fn bag_item(def: u16, n: u16) -> Item {
        Item::new(def, n)
    }

    fn base_def(def: u16) -> Option<&'static crate::logic::items::ItemDef> {
        crate::logic::items::item_def(def)
    }

    fn pair() -> (Character, Character, Trade, Trade) {
        let mut a = Character::new("Ann");
        let mut b = Character::new("Bea");
        a.bag = Default::default();
        b.bag = Default::default();
        a.coins = 500;
        b.coins = 40;
        a.bag.add(bag_item(RED_TONIC, 3)).unwrap();
        b.bag.add(bag_item(HEARTY_DRAUGHT, 2)).unwrap();
        let mut ta = Trade::asked(2);
        let mut tb = Trade::invited(1);
        ta.open();
        tb.open();
        (a, b, ta, tb)
    }

    fn deliver(t: &mut Trade, out: Out) {
        match out {
            Out::Offer { rev, items, coins } => t.on_offer(rev, items, coins),
            Out::Ready { rev, peer_rev } => t.on_ready(rev, peer_rev),
        }
    }

    #[test]
    fn a_trade_moves_items_and_coins_both_ways() {
        let (mut a, mut b, mut ta, mut tb) = pair();
        let slot_a = a.bag.find(base_def(901).unwrap().id).unwrap();
        let slot_b = b.bag.find(base_def(902).unwrap().id).unwrap();
        deliver(&mut tb, ta.set_offer(&a, &[slot_a], 120).unwrap());
        deliver(&mut ta, tb.set_offer(&b, &[slot_b], 0).unwrap());
        deliver(&mut tb, ta.ready(&a).unwrap());
        assert!(!ta.agreed() && !tb.agreed());
        deliver(&mut ta, tb.ready(&b).unwrap());
        assert!(ta.agreed() && tb.agreed());
        assert!(ta.commit(&mut a).unwrap().is_empty());
        assert!(tb.commit(&mut b).unwrap().is_empty());
        assert_eq!((a.coins, b.coins), (380, 160));
        assert_eq!(a.bag.count_of(base_def(902).unwrap().id), 2);
        assert_eq!(a.bag.count_of(base_def(901).unwrap().id), 0);
        assert_eq!(b.bag.count_of(base_def(901).unwrap().id), 3);
        assert_eq!(ta.phase, Phase::Done);
        // Committing twice does nothing.
        assert!(ta.commit(&mut a).is_err());
        assert_eq!(a.coins, 380);
    }

    #[test]
    fn a_changed_offer_withdraws_readiness_and_ready_locks() {
        let (a, b, mut ta, mut tb) = pair();
        deliver(&mut tb, ta.set_offer(&a, &[], 100).unwrap());
        deliver(&mut ta, tb.ready(&b).unwrap());
        // A changes the offer after B agreed: B's readiness no longer matches.
        deliver(&mut tb, ta.set_offer(&a, &[], 10).unwrap());
        deliver(&mut tb, ta.ready(&a).unwrap());
        assert!(!ta.agreed(), "B agreed to 100 coins, not 10");
        assert!(tb.my_ready.is_none() && tb.they_changed);
        // Ready locks your own offer.
        assert_eq!(ta.set_offer(&a, &[], 1), Err(TradeError::Locked));
        deliver(&mut ta, tb.ready(&b).unwrap());
        assert!(ta.agreed() && tb.agreed());
    }

    #[test]
    fn cancelling_or_a_changed_bag_never_moves_anything() {
        let (mut a, b, mut ta, mut tb) = pair();
        let slot = a.bag.find(base_def(901).unwrap().id).unwrap();
        deliver(&mut tb, ta.set_offer(&a, &[slot], 0).unwrap());
        deliver(&mut ta, tb.ready(&b).unwrap());
        deliver(&mut tb, ta.ready(&a).unwrap());
        // The item left the bag meanwhile (sold, dropped...): the commit refuses, untouched.
        let before = a.clone();
        a.bag.take(slot);
        let snapshot = a.clone();
        assert_eq!(ta.commit(&mut a), Err(TradeError::Changed));
        assert_eq!(a, snapshot);
        drop(before);
        let mut t = Trade::invited(9);
        t.cancel();
        assert!(!t.is_live());
        assert!(t.commit(&mut a).is_err());
    }

    #[test]
    fn offers_are_checked() {
        let (a, _b, mut ta, _tb) = pair();
        assert_eq!(ta.set_offer(&a, &[], 501), Err(TradeError::NotEnoughCoins));
        assert_eq!(
            ta.set_offer(&a, &[0, 1, 2, 3, 4, 5, 6, 7, 8], 0),
            Err(TradeError::TooManyItems)
        );
        assert_eq!(ta.set_offer(&a, &[31], 0), Err(TradeError::Changed));
        let mut asked = Trade::asked(3);
        assert_eq!(asked.set_offer(&a, &[], 0), Err(TradeError::NotOpen));
    }

    #[test]
    fn no_room_is_refused_before_anything_moves() {
        let (mut a, b, mut ta, mut tb) = pair();
        // Fill A's bag with distinct gear so nothing stacks.
        while a.bag.used() < a.bag.len() {
            a.bag.add(bag_item(112, 1)).unwrap();
        }
        let slot_b = b.bag.find(base_def(902).unwrap().id).unwrap();
        deliver(&mut ta, tb.set_offer(&b, &[slot_b], 0).unwrap());
        assert_eq!(ta.ready(&a), Err(TradeError::NoRoom));
        // Giving something away makes room.
        let first = 0;
        deliver(&mut tb, ta.set_offer(&a, &[first], 0).unwrap());
        assert!(ta.ready(&a).is_ok());
    }
}
