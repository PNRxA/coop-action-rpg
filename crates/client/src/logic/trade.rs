//! Face-to-face trading between two players (pure state machine + the commit on a
//! character; the window is `nodes/game/coop_trade.rs`, the wire steps `coop_protocol::TradeStep`).
//!
//! Each side only ever moves its *own* items: when a client holds its own `Ready` and the
//! peer's `Ready` for the very same pair of offers (`rev`s), it commits its half in one step
//! (takes what it gave out of the bag, puts what it got in, adjusts coins) and the game saves
//! at once. So from each player's point of view a trade either happened completely or not at
//! all. Offers are locked once you are ready (only cancelling is possible), and any change of
//! the other side's offer withdraws your readiness, so nobody can be surprised by a late swap.
//! Cheating is not a concern here (a modified client can always give itself items); accidental
//! loss is: items that don't fit the bag at commit time are handed back to the caller to put
//! somewhere safe (`custody.owed` in the save), never discarded.
//!
//! **Crash-safe commit (journal, protocol v14).** Committing each half on its own could
//! duplicate or lose items when a connection dropped between the two halves (one side
//! committed, the other never heard it was agreed). Now, once both sides are ready on the same
//! offers, each side first *prepares*: it moves what it gives out of the bag into a
//! [`PendingTrade`] in its character save (escrow) and saves, then sends `Prepared`. A side
//! *commits* (takes what it gets) only when it is prepared itself and has heard the peer is
//! prepared or committed; it then sends `Sync { state: committed }`. A journal entry is
//! deleted once both sides are known to have committed (or the trade is known to be off). If
//! the connection drops in between, the entries survive restarts and are resolved the next
//! time both players are online in the same world (any zone): each side tells the other the
//! state of its entry ([`Journal::on_peer`]), and the rules below make both end up committed or
//! both aborted (escrow returned), never one of each:
//!
//! | me \ peer says | none (never prepared / aborted / finished) | prepared | committed |
//! | --- | --- | --- | --- |
//! | prepared | abort: escrow back to the bag | commit | commit, delete |
//! | committed | delete (the peer finished) | keep, tell them | delete |
//!
//! A side commits only after hearing the peer's nonce from a prepared or committed peer, so
//! "none" from a peer that knows our nonce can't come from a committed peer; a peer that never
//! heard our nonce can't have committed either (it needed our `Prepared`), so it aborts too.
//!
//! **Settled by the server (v22).** In a world the server keeps, nobody has to wait for the
//! other: each side hands its half to the server (`StoreOp::Trade`, docs/WORLD_STORE.md), which
//! swaps both or gives each back its own. The two sides must choose the same way, and what a
//! client knows of the server can differ from what the other knows. So the choice is part of
//! being ready: a side that can use the server says so in the same message
//! ([`Trade::ready_by_server`]), and [`Trade::by_server`] looks only at what both *said* about
//! the agreed offers, which both know alike. If the server has trouble after that, the side
//! that notices cancels; the other's half comes back, at the latest when the server gives up
//! waiting. What happens after the halves are sent is in [`settle`].

use coop_protocol::Goods;

use super::character::Character;
use super::custody;
use super::items::Item;
use super::plausible::{self, MAX_COINS};

pub mod settle;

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
    /// Our half is on its way to the server: waiting for the outcome.
    Settling,
    Done,
    Cancelled,
}

/// What the window should send after a local action.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Offer {
        rev: u16,
        /// As they go over the wire ([`custody::pack`]).
        items: Vec<String>,
        coins: u32,
    },
    Ready {
        rev: u16,
        peer_rev: u16,
    },
    /// Ready, and able to let the server settle it.
    ReadyByServer {
        rev: u16,
        peer_rev: u16,
        nonce: u64,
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
    /// They offer something this game can't read or can't believe (`logic/plausible.rs`).
    Unknown,
    /// Their game would refuse this thing of ours, so it isn't offered.
    Strange,
    TooManyCoins,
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
            TradeError::Unknown => "they offer something your game doesn't know",
            TradeError::Strange => "no other game would take that, so it stays with you",
            TradeError::TooManyCoins => "that is more coins than one trade takes",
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
    /// `theirs` exactly as it came (the server compares it with what they hand over).
    theirs_raw: Vec<String>,
    pub their_coins: u32,
    pub their_rev: u16,
    /// Our readiness: (our rev, their rev) we agreed to.
    pub my_ready: Option<(u16, u16)>,
    /// Their readiness: (their rev, our rev) they agreed to.
    pub their_ready: Option<(u16, u16)>,
    /// With `my_ready` / `their_ready`: that side can let the server settle it.
    my_nonce: Option<u64>,
    their_nonce: Option<u64>,
    /// What we were ready for when our bag changed.
    withdrawn: Option<(u16, u16)>,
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
            theirs_raw: Vec::new(),
            their_coins: 0,
            their_rev: 0,
            my_ready: None,
            their_ready: None,
            my_nonce: None,
            their_nonce: None,
            withdrawn: None,
            they_changed: false,
        }
    }

    pub fn open(&mut self) {
        if matches!(self.phase, Phase::Asked | Phase::Invited) {
            self.phase = Phase::Open;
        }
    }

    pub fn is_live(&self) -> bool {
        matches!(
            self.phase,
            Phase::Asked | Phase::Invited | Phase::Open | Phase::Settling
        )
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
        if coins > MAX_COINS {
            return Err(TradeError::TooManyCoins);
        }
        let mut mine: Vec<(usize, Item)> = Vec::new();
        for &i in slots {
            if mine.iter().any(|(j, _)| *j == i) {
                continue;
            }
            let it = c.bag.get(i).ok_or(TradeError::Changed)?;
            if !plausible::item(it) {
                return Err(TradeError::Strange);
            }
            mine.push((i, it.clone()));
        }
        let items = mine.iter().filter_map(|(_, it)| custody::pack(it));
        let items: Vec<String> = items.collect();
        self.mine = mine;
        self.my_coins = coins;
        self.my_rev = self.my_rev.wrapping_add(1);
        // They agreed to the previous one. (The count goes round some day.)
        self.their_ready = None;
        Ok(Out::Offer {
            rev: self.my_rev,
            items,
            coins,
        })
    }

    /// The peer's new offer (items as they came over the wire).
    pub fn on_offer(&mut self, rev: u16, items: Vec<String>, coins: u32) {
        if !self.is_live() || self.phase == Phase::Settling {
            return;
        }
        self.open();
        if self.my_ready.is_some() {
            self.they_changed = true;
        }
        // Our agreement was to their previous offer.
        self.my_ready = None;
        self.my_nonce = None;
        self.their_rev = rev;
        self.theirs = items
            .iter()
            .take(MAX_ITEMS)
            .filter_map(|j| plausible::read(j))
            .collect();
        self.theirs_raw = items;
        self.their_coins = coins;
    }

    /// We agree to the current pair of offers (checked: we still own what we offer and have
    /// room for what we get).
    pub fn ready(&mut self, c: &Character) -> Result<Out, TradeError> {
        if self.phase != Phase::Open {
            return Err(TradeError::NotOpen);
        }
        if self.my_ready.is_some() {
            // (Said already. A second word could choose the other way to settle it.)
            return Err(TradeError::Locked);
        }
        self.check(c)?;
        self.my_ready = Some((self.my_rev, self.their_rev));
        self.my_nonce = None;
        self.they_changed = false;
        Ok(Out::Ready {
            rev: self.my_rev,
            peer_rev: self.their_rev,
        })
    }

    /// [`Self::ready`] on a side that can let the server settle it. `nonce`: random, new every
    /// time. (Goods the server wouldn't take go the other way.)
    pub fn ready_by_server(&mut self, c: &Character, nonce: u64) -> Result<Out, TradeError> {
        let out = self.ready(c)?;
        if !self.give().fits() || !self.want().fits() {
            return Ok(out);
        }
        self.my_nonce = Some(nonce);
        Ok(Out::ReadyByServer {
            rev: self.my_rev,
            peer_rev: self.their_rev,
            nonce,
        })
    }

    pub fn on_ready(&mut self, rev: u16, peer_rev: u16) {
        if self.phase == Phase::Open {
            self.their_ready = Some((rev, peer_rev));
            self.their_nonce = None;
        }
    }

    pub fn on_ready_by_server(&mut self, rev: u16, peer_rev: u16, nonce: u64) {
        if self.phase == Phase::Open {
            self.their_ready = Some((rev, peer_rev));
            self.their_nonce = Some(nonce);
        }
    }

    /// The trade's number, if it is agreed and both sides said the server shall settle it. Both
    /// sides get the same answer.
    pub fn by_server(&self) -> Option<u64> {
        let (a, b) = (self.my_nonce?, self.their_nonce?);
        self.agreed().then(|| trade_number(a, b))
    }

    /// Our offer as the server gets it.
    pub fn give(&self) -> Goods {
        Goods {
            items: self
                .mine
                .iter()
                .filter_map(|(_, it)| custody::pack(it))
                .collect(),
            coins: self.my_coins,
        }
    }

    /// Their offer, to the letter.
    pub fn want(&self) -> Goods {
        Goods {
            items: self.theirs_raw.clone(),
            coins: self.their_coins,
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

    /// The bag or the purse changed under our offer (a pickup merged into an offered stack,
    /// coins were lost): offers what those slots hold now, and withdraws our readiness. `None`
    /// when the offer still holds. (They may agree to the old one before they hear of it:
    /// [`Self::crossed`].)
    pub fn refresh(&mut self, c: &Character) -> Option<Out> {
        if self.phase != Phase::Open
            || (self.my_coins <= c.coins
                && self.mine.iter().all(|(i, it)| c.bag.get(*i) == Some(it)))
        {
            return None;
        }
        self.mine = std::mem::take(&mut self.mine)
            .into_iter()
            .filter_map(|(i, was)| {
                let now = c.bag.get(i)?;
                (*now == was || now.stacks_with(&was)).then(|| (i, now.clone()))
            })
            .collect();
        self.my_coins = self.my_coins.min(c.coins);
        self.withdrawn = self.my_ready.take().or(self.withdrawn);
        self.my_nonce = None;
        self.their_ready = None;
        self.my_rev = self.my_rev.wrapping_add(1);
        Some(Out::Offer {
            rev: self.my_rev,
            items: self.give().items,
            coins: self.my_coins,
        })
    }

    /// They got ready for a pair of offers we had been ready for and then took back
    /// ([`Self::refresh`]): for them it is agreed, and their half is on its way. They must be told
    /// that ours isn't (`Cancel`).
    pub fn crossed(&self) -> bool {
        self.withdrawn
            .is_some_and(|(mine, theirs)| self.their_ready == Some((theirs, mine)))
    }

    /// Whether committing would work on `c` right now.
    pub fn check(&self, c: &Character) -> Result<(), TradeError> {
        if self.theirs.len() != self.theirs_raw.len() || self.their_coins > MAX_COINS {
            return Err(TradeError::Unknown);
        }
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
        c.coins = (c.coins - self.my_coins).saturating_add(self.their_coins);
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

/// One number from both sides' nonces, the same whichever side computes it.
fn trade_number(a: u64, b: u64) -> u64 {
    let mut x = 0;
    for n in [a.min(b), a.max(b)] {
        x = (x ^ n).wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
    }
    x.max(1)
}

/// Journal entry state (`TradeStep::Sync::state`: 0 = no entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JState {
    Prepared,
    Committed,
}

impl JState {
    pub fn wire(state: Option<JState>) -> u8 {
        match state {
            None => 0,
            Some(JState::Prepared) => 1,
            Some(JState::Committed) => 2,
        }
    }

    pub fn from_wire(n: u8) -> Option<JState> {
        match n {
            1 => Some(JState::Prepared),
            2 => Some(JState::Committed),
            _ => None,
        }
    }
}

/// A trade this character agreed to and hasn't finished with its peer (saved with the
/// character; see the module docs).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PendingTrade {
    /// Our entry's id (random, never 0).
    pub nonce: u64,
    /// The peer's entry id, once heard (0 = not yet).
    #[serde(default)]
    pub peer_nonce: u64,
    /// Character name of the peer (who to resolve it with after reconnecting).
    pub peer_name: String,
    /// The peer character's id: two players may have the same name (0 = unknown, older saves).
    #[serde(default)]
    pub peer_uid: u64,
    /// What we give (in escrow while prepared).
    pub gave: Vec<Item>,
    pub gave_coins: u32,
    /// What we get once committed.
    pub got: Vec<Item>,
    pub got_coins: u32,
    pub state: JState,
    /// When it was prepared (unix seconds; the log and a "pending since" line).
    #[serde(default)]
    pub since: u64,
}

/// The id of the character `name` of player `who`: FNV-1a over both, 0 if the player is unknown.
pub fn uid(who: coop_protocol::PublicId, name: &str) -> u64 {
    if who == coop_protocol::PublicId::NONE {
        return 0;
    }
    let bytes = who.0.to_le_bytes();
    bytes
        .iter()
        .chain(name.as_bytes())
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        })
        .max(1)
}

/// Another player as the journal knows them: the character's name, and its id (0 = unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer<'a> {
    pub name: &'a str,
    pub uid: u64,
}

impl PendingTrade {
    /// Whether `who` is the peer of this trade: by id when both are known, else by name.
    pub fn is_with(&self, who: Peer) -> bool {
        if self.peer_uid != 0 && who.uid != 0 {
            self.peer_uid == who.uid
        } else {
            self.peer_name == who.name
        }
    }

    /// Whom of the players here to ask about this trade. With a known id only that character
    /// (somebody of the same name whose id hasn't arrived yet would answer "no such trade", and
    /// we would take back what the real one already got). Without one the only player of that
    /// name; with two of them here nobody, until one leaves.
    pub fn pick_peer<'a, I: Copy>(
        &self,
        here: impl IntoIterator<Item = (I, Peer<'a>)>,
    ) -> Option<I> {
        let mut named = here.into_iter().filter(|(_, p)| {
            if self.peer_uid != 0 {
                p.uid == self.peer_uid
            } else {
                p.name == self.peer_name
            }
        });
        let first = named.next()?;
        named.next().is_none().then_some(first.0)
    }
}

/// What [`Journal::on_peer`] did with one message.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolution {
    /// The entry was committed now (the trade happened for us): what we got.
    pub committed: Option<PendingTrade>,
    /// The entry was aborted: escrow back in the bag.
    pub aborted: Option<PendingTrade>,
    /// Items that did not fit the bag (committed or aborted): put them somewhere safe.
    pub overflow: Vec<Item>,
    /// Entry finished and removed.
    pub deleted: bool,
    /// Message to send back: `Sync { mine, yours, state, reply }`.
    pub send: Option<(u64, u64, u8, bool)>,
    /// The journal changed (save it before sending).
    pub changed: bool,
}

/// This character's unfinished trades (`Character::coop.trades`).
pub type Journal = Vec<PendingTrade>;

/// Prepares our half of an agreed trade: checks, then moves what we give out of the bag and
/// the coins into a new journal entry (escrow). The caller saves, then sends `Prepared`.
pub fn prepare(
    t: &mut Trade,
    c: &mut Character,
    journal: &mut Journal,
    peer: Peer,
    nonce: u64,
    now: u64,
) -> Result<u64, TradeError> {
    if !t.agreed() {
        return Err(TradeError::NotOpen);
    }
    t.check(c)?;
    let mut gave = Vec::new();
    for (i, _) in &t.mine {
        if let Some(it) = c.bag.take(*i) {
            gave.push(it);
        }
    }
    c.coins -= t.my_coins;
    let nonce = nonce.max(1);
    journal.push(PendingTrade {
        nonce,
        peer_nonce: 0,
        peer_name: peer.name.to_owned(),
        peer_uid: peer.uid,
        gave,
        gave_coins: t.my_coins,
        got: t.theirs.clone(),
        got_coins: t.their_coins,
        state: JState::Prepared,
        since: now,
    });
    t.phase = Phase::Done;
    Ok(nonce)
}

fn put_back(c: &mut Character, items: &[Item], coins: u32, overflow: &mut Vec<Item>) {
    c.coins = c.coins.saturating_add(coins);
    for it in items {
        if let Err(back) = c.bag.add(it.clone()) {
            overflow.push(back);
        }
    }
}

/// The entry of `journal` a message from `peer` is about: the sender's entry is
/// `their` (its `mine`), ours is `ours` (its `yours`, 0 = it doesn't know it).
pub fn find(journal: &Journal, peer: Peer, their: u64, ours: u64) -> Option<usize> {
    journal.iter().position(|e| {
        e.is_with(peer) && ((ours != 0 && e.nonce == ours) || (their != 0 && e.peer_nonce == their))
    })
}

/// `peer` says its entry `their` (about our entry `ours`) is in `peer_state`
/// (`None` = it has no such trade). Applies the table in the module docs to our matching
/// entry. `reply`: the message was itself an answer (never answered again).
pub fn on_peer(
    journal: &mut Journal,
    c: &mut Character,
    peer: Peer,
    their: u64,
    ours: u64,
    peer_state: Option<JState>,
    reply: bool,
) -> Resolution {
    let mut r = Resolution::default();
    let Some(i) = find(journal, peer, their, ours) else {
        if !reply && their != 0 {
            r.send = Some((0, their, 0, true));
        }
        return r;
    };
    if their != 0 && journal[i].peer_nonce != their {
        journal[i].peer_nonce = their;
        r.changed = true;
    }
    let mine = journal[i].nonce;
    let mut just_committed = false;
    match (journal[i].state, peer_state) {
        (JState::Prepared, Some(_)) => {
            let e = journal[i].clone();
            put_back(c, &e.got, e.got_coins, &mut r.overflow);
            super::market::received(c, &e.got, true);
            journal[i].state = JState::Committed;
            r.committed = Some(e);
            r.changed = true;
            just_committed = true;
            if peer_state == Some(JState::Committed) {
                journal.remove(i);
                r.deleted = true;
            }
        }
        (JState::Prepared, None) => {
            let e = journal.remove(i);
            put_back(c, &e.gave, e.gave_coins, &mut r.overflow);
            r.aborted = Some(e);
            r.deleted = true;
            r.changed = true;
        }
        (JState::Committed, None | Some(JState::Committed)) => {
            journal.remove(i);
            r.deleted = true;
            r.changed = true;
        }
        (JState::Committed, Some(JState::Prepared)) => {}
    }
    // Answer a question, and tell the peer when we just committed (it may be waiting for
    // that to commit or to forget the trade). Answers are never answered.
    if !reply || just_committed {
        let state = if r.aborted.is_some() { 0 } else { 2 };
        let state = if r.deleted || r.committed.is_some() || r.aborted.is_some() {
            state
        } else {
            JState::wire(journal.iter().find(|e| e.nonce == mine).map(|e| e.state))
        };
        r.send = Some((mine, their, state, true));
    }
    r
}

/// Live trade: the peer said it aborted before preparing (`Cancel` after we prepared, while we
/// haven't heard its `Prepared`): it never will, so our escrow goes back.
pub fn abort_unheard(journal: &mut Journal, c: &mut Character, nonce: u64) -> Option<Resolution> {
    let i = journal
        .iter()
        .position(|e| e.nonce == nonce && e.peer_nonce == 0 && e.state == JState::Prepared)?;
    let mut r = Resolution::default();
    let e = journal.remove(i);
    put_back(c, &e.gave, e.gave_coins, &mut r.overflow);
    r.aborted = Some(e);
    r.deleted = true;
    r.changed = true;
    Some(r)
}

/// Left / Right (or a mouse button on - / +) held on the coins: one step at once, then after a
/// moment a stream of them, ten times bigger once it has been held for a while.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoinHold {
    dir: i32,
    held: f32,
    next: f32,
}

impl CoinHold {
    const DELAY: f32 = 0.4;
    const EVERY: f32 = 0.08;
    const FAST: f32 = 1.6;

    /// Coins to add now (negative: to take off). `dir`: -1, 0 (let go), 1; `big`: ten times the
    /// step (Ctrl / LT).
    pub fn tick(&mut self, dt: f32, dir: i32, big: bool) -> i64 {
        if dir != self.dir {
            *self = Self {
                dir,
                ..Default::default()
            };
        } else {
            self.held += dt;
        }
        if dir == 0 || self.held < self.next {
            return 0;
        }
        self.next = if self.next == 0.0 {
            Self::DELAY
        } else {
            self.held + Self::EVERY
        };
        let fast = if self.held >= Self::FAST { 10 } else { 1 };
        i64::from(dir) * if big { 100 } else { 10 } * fast
    }
}

/// The steps of the coins, one after the other with each press on their row: large sums without
/// holding anything.
const COIN_STEPS: [u32; 5] = [10, 100, 1000, 10_000, 1];

/// The step after `step` that somebody with `have` coins can use.
pub fn next_coin_step(step: u32, have: u32) -> u32 {
    let at = COIN_STEPS.iter().position(|x| *x == step).unwrap_or(0);
    (1..COIN_STEPS.len())
        .map(|i| COIN_STEPS[(at + i) % COIN_STEPS.len()])
        .find(|x| *x <= have)
        .unwrap_or(COIN_STEPS[0])
}

/// What somebody offers, in words.
pub fn offer_text(items: &[Item], coins: u32) -> String {
    let mut parts: Vec<String> = items.iter().map(Item::label).collect();
    if coins > 0 {
        parts.push(format!(
            "{coins} {}",
            if coins == 1 { "coin" } else { "coins" }
        ));
    }
    if parts.is_empty() {
        "nothing".to_owned()
    } else {
        parts.join(", ")
    }
}

/// `coins` after a step of `by`, never below 0 or over what we have.
pub fn step_coins(coins: u32, by: i64, have: u32) -> u32 {
    (i64::from(coins) + by).clamp(0, i64::from(have)) as u32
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
            Out::ReadyByServer {
                rev,
                peer_rev,
                nonce,
            } => t.on_ready_by_server(rev, peer_rev, nonce),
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

    /// What can't be right is never agreed to, and never offered (`logic/plausible.rs`).
    #[test]
    fn absurd_offers_come_to_nothing() {
        let (mut a, b, mut ta, _) = pair();
        let good = custody::pack(&bag_item(RED_TONIC, 1)).unwrap();
        let absurd = r#"{"def":101,"affixes":[{"stat":"Attack","value":2000000000}]}"#;
        for items in [
            vec![good.clone(), absurd.to_owned()],
            vec![good.clone(); MAX_ITEMS + 1],
            vec![String::new()],
        ] {
            ta.on_offer(1, items, 0);
            assert_eq!(ta.ready(&a), Err(TradeError::Unknown));
        }
        ta.on_offer(2, vec![good.clone()], MAX_COINS + 1);
        assert_eq!(ta.ready(&a), Err(TradeError::Unknown));
        ta.on_offer(3, vec![good], MAX_COINS);
        assert!(ta.ready(&a).is_ok());
        // Ours.
        let (_, _, mut ta, mut tb) = pair();
        let mut odd = bag_item(101, 1);
        odd.ilvl = u16::MAX;
        a.bag.put_at(9, odd).unwrap();
        a.coins = u32::MAX;
        assert_eq!(ta.set_offer(&a, &[9], 0), Err(TradeError::Strange));
        assert_eq!(
            ta.set_offer(&a, &[], MAX_COINS + 1),
            Err(TradeError::TooManyCoins)
        );
        assert_eq!((ta.my_rev, ta.mine.len()), (0, 0), "nothing was offered");
        // A full purse stays full.
        deliver(&mut ta, tb.set_offer(&b, &[], 40).unwrap());
        deliver(&mut tb, ta.set_offer(&a, &[], 1).unwrap());
        deliver(&mut tb, ta.ready(&a).unwrap());
        deliver(&mut ta, tb.ready(&b).unwrap());
        ta.commit(&mut a).unwrap();
        assert_eq!(a.coins, u32::MAX);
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

    // ---- By the server: both sides choose alike ----

    /// Both offer, then get ready: `can` says who can use the server at that moment.
    fn agree(can: [bool; 2], nonces: [u64; 2]) -> (Trade, Trade) {
        let (a, b, mut ta, mut tb) = pair();
        deliver(&mut tb, ta.set_offer(&a, &[0], 120).unwrap());
        deliver(&mut ta, tb.set_offer(&b, &[0], 7).unwrap());
        let ready = |t: &mut Trade, c: &Character, can: bool, n: u64| {
            if can {
                t.ready_by_server(c, n).unwrap()
            } else {
                t.ready(c).unwrap()
            }
        };
        // (Their messages cross.)
        let ra = ready(&mut ta, &a, can[0], nonces[0]);
        let rb = ready(&mut tb, &b, can[1], nonces[1]);
        deliver(&mut tb, ra);
        deliver(&mut ta, rb);
        assert!(ta.agreed() && tb.agreed());
        (ta, tb)
    }

    #[test]
    fn both_sides_choose_the_same_way_whatever_each_knows_of_the_server() {
        for can in [[true, true], [true, false], [false, true], [false, false]] {
            let (ta, tb) = agree(can, [5, 9]);
            assert_eq!(ta.by_server(), tb.by_server(), "{can:?}");
            assert_eq!(ta.by_server().is_some(), can == [true, true], "{can:?}");
            assert_eq!((ta.give(), ta.want()), (tb.want(), tb.give()));
        }
    }

    #[test]
    fn every_trade_has_a_number_of_its_own() {
        let n = |nonces| agree([true; 2], nonces).0.by_server().unwrap();
        // The same two, the same offers, again; and who asks doesn't matter.
        assert_ne!(n([5, 9]), n([5, 10]));
        assert_ne!(n([5, 9]), n([6, 9]));
        assert_ne!(n([5, 5]), n([6, 6]), "equal nonces don't cancel out");
        assert_eq!(n([5, 9]), n([9, 5]));
    }

    #[test]
    fn an_older_word_on_the_server_does_not_count() {
        let (a, b, mut ta, mut tb) = pair();
        // Bea was ready by the server, for an offer Ann then changes.
        deliver(&mut ta, tb.ready_by_server(&b, 9).unwrap());
        deliver(&mut tb, ta.set_offer(&a, &[], 10).unwrap());
        deliver(&mut tb, ta.ready_by_server(&a, 5).unwrap());
        assert_eq!((ta.by_server(), tb.by_server()), (None, None));
        // Now the server has trouble, as Bea knows and Ann doesn't.
        deliver(&mut ta, tb.ready(&b).unwrap());
        assert!(ta.agreed() && tb.agreed());
        assert_eq!((ta.by_server(), tb.by_server()), (None, None));
        // Ready is said once: no second word that chooses otherwise.
        assert_eq!(tb.ready_by_server(&b, 11), Err(TradeError::Locked));
        assert_eq!(tb.by_server(), None);
    }

    /// Rev counters that went all the way round: the pair of numbers says nothing about the
    /// choice from the round before.
    #[test]
    fn revs_that_wrap_change_nothing() {
        let (a, b, mut ta, mut tb) = pair();
        deliver(&mut tb, ta.set_offer(&a, &[], 1).unwrap());
        deliver(&mut ta, tb.ready_by_server(&b, 9).unwrap());
        for n in 0..=u16::MAX {
            let coins = u32::from(n % 100);
            deliver(&mut tb, ta.set_offer(&a, &[], coins).unwrap());
        }
        assert_eq!(ta.my_rev, 1);
        deliver(&mut tb, ta.ready_by_server(&a, 5).unwrap());
        assert!(!ta.agreed() && !tb.agreed(), "Bea has to look again");
        deliver(&mut ta, tb.ready(&b).unwrap());
        assert_eq!((ta.by_server(), tb.by_server()), (None, None));
    }

    #[test]
    fn what_we_want_is_their_offer_to_the_letter() {
        let (a, _, mut ta, _) = pair();
        // Written differently than we would, with a field we don't have.
        let odd = r#"{ "count":2, "def":902, "shine":1 }"#.to_owned();
        ta.on_offer(1, vec![odd.clone()], 3);
        assert_eq!(ta.theirs, [bag_item(HEARTY_DRAUGHT, 2)]);
        assert_eq!(ta.want().items, [odd]);
        // Something nobody here can read is no offer to agree to.
        ta.on_offer(2, vec![r#"{"def":65000}"#.into()], 3);
        assert_eq!(ta.ready(&a), Err(TradeError::Unknown));
    }

    // ---- Journal: a client killed at every step of a trade ----

    #[derive(Clone, Debug)]
    enum Msg {
        Out(Out),
        Prepared(u64),
        Sync(u64, u64, u8, bool),
        Cancel,
    }

    const BEA: Peer = Peer {
        name: "Bea",
        uid: 0,
    };

    #[derive(Clone)]
    struct Side {
        c: Character,
        j: Journal,
        t: Option<Trade>,
        live: u64,
        /// What a restart loads (saved at every journal change).
        saved: (Character, Journal),
        next_nonce: u64,
    }

    impl Side {
        fn save(&mut self) {
            self.saved = (self.c.clone(), self.j.clone());
        }
        fn crash(&mut self) {
            self.c = self.saved.0.clone();
            self.j = self.saved.1.clone();
            self.t = None;
            self.live = 0;
        }
        /// Both ready: prepare (escrow), save, tell the peer.
        fn try_prepare(&mut self, out: &mut Vec<Msg>, peer: Peer) {
            let Some(t) = &mut self.t else { return };
            if !t.agreed() {
                return;
            }
            self.next_nonce += 1;
            let n = prepare(t, &mut self.c, &mut self.j, peer, self.next_nonce, 0).unwrap();
            self.live = n;
            self.save();
            out.push(Msg::Prepared(n));
        }
        fn on(&mut self, m: Msg, peer: Peer, out: &mut Vec<Msg>) {
            match m {
                Msg::Out(o) => {
                    if let Some(t) = &mut self.t {
                        match o {
                            Out::Offer { rev, items, coins } => t.on_offer(rev, items, coins),
                            Out::Ready { rev, peer_rev } => t.on_ready(rev, peer_rev),
                            Out::ReadyByServer { .. } => unreachable!("no server here"),
                        }
                    }
                    self.try_prepare(out, peer);
                }
                Msg::Prepared(n) => {
                    let r = on_peer(
                        &mut self.j,
                        &mut self.c,
                        peer,
                        n,
                        self.live,
                        Some(JState::Prepared),
                        false,
                    );
                    self.after(r, out);
                }
                Msg::Sync(mine, yours, st, reply) => {
                    let r = on_peer(
                        &mut self.j,
                        &mut self.c,
                        peer,
                        mine,
                        yours,
                        JState::from_wire(st),
                        reply,
                    );
                    self.after(r, out);
                }
                Msg::Cancel => {
                    self.t = None;
                    if let Some(r) = abort_unheard(&mut self.j, &mut self.c, self.live) {
                        self.after(r, out);
                    }
                }
            }
        }
        fn after(&mut self, r: Resolution, out: &mut Vec<Msg>) {
            assert!(r.overflow.is_empty());
            if r.changed {
                self.save();
            }
            if let Some((a, b, c, d)) = r.send {
                out.push(Msg::Sync(a, b, c, d));
            }
        }
        /// After a reconnect: ask about every unfinished entry.
        fn resync(&self, out: &mut Vec<Msg>) {
            for e in &self.j {
                out.push(Msg::Sync(
                    e.nonce,
                    e.peer_nonce,
                    JState::wire(Some(e.state)),
                    false,
                ));
            }
        }
    }

    fn worth(c: &Character) -> (u32, u32, u32) {
        (
            c.coins,
            c.bag.count_of(base_def(901).unwrap().id),
            c.bag.count_of(base_def(902).unwrap().id),
        )
    }

    fn escrow(j: &Journal) -> (u32, u32, u32) {
        let mut w = (0, 0, 0);
        for e in j.iter().filter(|e| e.state == JState::Prepared) {
            w.0 += e.gave_coins;
            for it in &e.gave {
                if it.def == base_def(901).unwrap().id {
                    w.1 += u32::from(it.count);
                } else if it.def == base_def(902).unwrap().id {
                    w.2 += u32::from(it.count);
                }
            }
        }
        w
    }

    fn play(kill_at: usize, victim: usize, a_first: bool) -> (Side, Side) {
        play_among(kill_at, victim, a_first, [0; 3], None)
    }

    /// How the unfinished trades are asked about after the crash when a third player with B's
    /// name is around.
    #[derive(Clone, Copy, PartialEq)]
    enum Ask {
        /// Whom `PendingTrade::pick_peer` names (the game).
        Picked,
        /// Everybody (their "no such trade" must not count).
        All,
    }

    /// Runs the whole trade with message delivery in order (A's and B's messages
    /// interleaved by `order`), killing `victim` after `kill_at` deliveries; then both come
    /// back online and resolve. Returns (A, B) characters. `uids`: the ids the three characters
    /// are known by. `stranger`: a third player, also called Bea and listed first, is there when
    /// they come back.
    fn play_among(
        kill_at: usize,
        victim: usize,
        a_first: bool,
        uids: [u64; 3],
        stranger: Option<Ask>,
    ) -> (Side, Side) {
        let (a, b, ta, tb) = pair();
        let mk = |name: &str, c: Character, t| Side {
            saved: (c.clone(), Vec::new()),
            c,
            j: Vec::new(),
            t: Some(t),
            live: 0,
            next_nonce: if name == "Ann" { 100 } else { 200 },
        };
        let mut sides = [mk("Ann", a, ta), mk("Bea", b, tb)];
        let who = |i: usize| Peer {
            name: ["Ann", "Bea", "Bea"][i],
            uid: uids[i],
        };
        // The third player: no trade, no journal.
        let mut third = Side {
            t: None,
            next_nonce: 300,
            ..sides[1].clone()
        };
        let mut asked_third: std::collections::VecDeque<(usize, Msg)> = Default::default();
        // Queues: messages to A, to B.
        let mut q: [std::collections::VecDeque<Msg>; 2] = Default::default();
        let slot_a = sides[0].c.bag.find(base_def(901).unwrap().id).unwrap();
        let slot_b = sides[1].c.bag.find(base_def(902).unwrap().id).unwrap();
        let oa = sides[0]
            .t
            .as_mut()
            .unwrap()
            .set_offer(&sides[0].c, &[slot_a], 120)
            .unwrap();
        q[1].push_back(Msg::Out(oa));
        let ob = sides[1]
            .t
            .as_mut()
            .unwrap()
            .set_offer(&sides[1].c, &[slot_b], 0)
            .unwrap();
        q[0].push_back(Msg::Out(ob));
        // Ready: both press it right away (their Ready is queued behind their offer).
        let ra = {
            let s = &mut sides[0];
            let t = s.t.as_mut().unwrap();
            // A agrees to B's offer: deliver B's offer first.
            if let Some(Msg::Out(Out::Offer { rev, items, coins })) = q[0].pop_front() {
                t.on_offer(rev, items, coins);
            }
            t.ready(&s.c).unwrap()
        };
        q[1].push_back(Msg::Out(ra));
        let rb = {
            let s = &mut sides[1];
            let t = s.t.as_mut().unwrap();
            if let Some(Msg::Out(Out::Offer { rev, items, coins })) = q[1].pop_front() {
                t.on_offer(rev, items, coins);
            }
            t.ready(&s.c).unwrap()
        };
        q[0].push_back(Msg::Out(rb));
        let mut delivered = 0;
        let mut crashed = false;
        let mut turn = usize::from(!a_first);
        for _ in 0..200 {
            if !crashed && delivered == kill_at {
                crashed = true;
                sides[victim].crash();
                // Everything in flight to or from the victim is lost with its connection.
                q[0].clear();
                q[1].clear();
                // The survivor sees them leave: a live trade that hasn't prepared ends.
                let other = 1 - victim;
                sides[other].t = None;
                // Both are back: each asks about its unfinished trades.
                for (me, side) in sides.iter().enumerate() {
                    let mut here = vec![(1 - me, who(1 - me))];
                    if stranger.is_some() {
                        here.insert(0, (2, who(2)));
                    }
                    let mut out = Vec::new();
                    side.resync(&mut out);
                    for (e, m) in side.j.iter().zip(out) {
                        let to: Vec<usize> = if stranger == Some(Ask::All) {
                            here.iter().map(|(i, _)| *i).collect()
                        } else {
                            e.pick_peer(here.iter().copied()).into_iter().collect()
                        };
                        for i in to {
                            match i {
                                2 => asked_third.push_back((me, m.clone())),
                                i => q[i].push_back(m.clone()),
                            }
                        }
                    }
                }
            }
            // (The stranger answers before anybody else does.)
            while let Some((from, m)) = asked_third.pop_front() {
                let mut out = Vec::new();
                third.on(m, who(from), &mut out);
                for m in out {
                    let mut back = Vec::new();
                    sides[from].on(m, who(2), &mut back);
                    asked_third.extend(back.into_iter().map(|m| (from, m)));
                }
            }
            let to = if q[turn].is_empty() { 1 - turn } else { turn };
            turn = 1 - turn;
            let Some(m) = q[to].pop_front() else { break };
            delivered += 1;
            let mut out = Vec::new();
            sides[to].on(m, who(1 - to), &mut out);
            q[1 - to].extend(out);
        }
        assert!(q[0].is_empty() && q[1].is_empty(), "no quiescence");
        if !crashed {
            assert!(
                delivered < 14,
                "the kill points don't cover every step ({delivered})"
            );
        }
        let [a, b] = sides;
        (a, b)
    }

    /// Kills either side at every step and checks that the trade happened for both or neither.
    fn kill_everywhere(play: impl Fn(usize, usize, bool) -> (Side, Side)) {
        let (a0, b0, _, _) = pair();
        let total = |x: (u32, u32, u32), y: (u32, u32, u32)| (x.0 + y.0, x.1 + y.1, x.2 + y.2);
        let before = total(worth(&a0), worth(&b0));
        let mut outcomes = std::collections::BTreeMap::new();
        for a_first in [true, false] {
            for victim in 0..2 {
                for kill_at in 0..15 {
                    let (a, b) = play(kill_at, victim, a_first);
                    let ctx = format!(
                        "kill {} after {kill_at} deliveries (a_first={a_first})",
                        ["Ann", "Bea"][victim]
                    );
                    // Every entry resolved, nothing left in escrow.
                    assert!(
                        a.j.is_empty() && b.j.is_empty(),
                        "{ctx}: unresolved {:?} {:?}",
                        a.j,
                        b.j
                    );
                    // Conserved.
                    assert_eq!(total(worth(&a.c), worth(&b.c)), before, "{ctx}");
                    assert_eq!(escrow(&a.j), (0, 0, 0));
                    // All or nothing: either both halves happened or neither.
                    let traded_a = worth(&a.c) == (380, 0, 2);
                    let untouched_a = worth(&a.c) == worth(&a0);
                    let traded_b = worth(&b.c) == (160, 3, 0);
                    let untouched_b = worth(&b.c) == worth(&b0);
                    assert!(
                        (traded_a && traded_b) || (untouched_a && untouched_b),
                        "{ctx}: A {:?} B {:?}",
                        worth(&a.c),
                        worth(&b.c)
                    );
                    *outcomes.entry(traded_a).or_insert(0) += 1;
                }
            }
        }
        // Both endings occur (early kills cancel, late ones complete).
        assert!(outcomes.len() == 2, "{outcomes:?}");
    }

    #[test]
    fn a_killed_client_at_any_step_never_duplicates_or_loses_anything() {
        kill_everywhere(play);
    }

    /// A third player with the same name as one of the two (the default name is common) is
    /// there when they come back.
    #[test]
    fn somebody_of_the_same_name_never_answers_for_the_peer() {
        for ask in [Ask::Picked, Ask::All] {
            kill_everywhere(|k, v, a| play_among(k, v, a, [11, 22, 33], Some(ask)));
        }
        // (Without ids their "no such trade" is believed: this is what the ids are for.)
        let coins = |k, v, a_first| {
            let (a, b) = play_among(k, v, a_first, [0; 3], Some(Ask::All));
            a.c.coins + b.c.coins
        };
        let broken = (0..15).any(|k| {
            [(0, true), (0, false), (1, true), (1, false)]
                .into_iter()
                .any(|(v, a)| coins(k, v, a) != 540)
        });
        assert!(broken, "the test sees the wrong one answering");
    }

    #[test]
    fn the_peer_is_picked_by_id_then_by_name() {
        let p = |name, uid| Peer { name, uid };
        let mut e = PendingTrade {
            nonce: 7,
            peer_nonce: 0,
            peer_name: "Bea".into(),
            peer_uid: 22,
            gave: vec![],
            gave_coins: 5,
            got: vec![],
            got_coins: 0,
            state: JState::Prepared,
            since: 1,
        };
        let here = [(1, p("Bea", 33)), (2, p("Bea", 0)), (3, p("Bee", 22))];
        assert_eq!(e.pick_peer(here), Some(3), "the id counts, not the name");
        assert_eq!(
            e.pick_peer([here[0], here[1]]),
            None,
            "wait for the real one"
        );
        assert!(!e.is_with(here[0].1) && e.is_with(here[1].1) && e.is_with(here[2].1));
        // An entry of an older save knows no id: the name, if it names one player.
        e.peer_uid = 0;
        assert_eq!(e.pick_peer([here[0], here[2]]), Some(1));
        assert_eq!(e.pick_peer(here), None, "two players of that name");
        assert_eq!(e.pick_peer([here[2]]), None);
    }

    #[test]
    fn a_characters_id_tells_players_and_their_characters_apart() {
        use coop_protocol::PublicId;
        let ids = [
            uid(PublicId(1), "Bea"),
            uid(PublicId(2), "Bea"),
            uid(PublicId(1), "Ann"),
        ];
        assert!(ids[0] != ids[1] && ids[0] != ids[2] && !ids.contains(&0));
        assert_eq!(ids[0], uid(PublicId(1), "Bea"));
        assert_eq!(uid(PublicId::NONE, "Bea"), 0);
    }

    #[test]
    fn a_bag_that_changes_under_the_offer_is_offered_again() {
        let (mut a, b, mut ta, mut tb) = pair();
        let slot = a.bag.find(RED_TONIC).unwrap();
        deliver(&mut tb, ta.set_offer(&a, &[slot], 120).unwrap());
        deliver(&mut tb, ta.ready(&a).unwrap());
        assert_eq!(ta.refresh(&a), None, "nothing changed");
        // A tonic is picked up into the offered stack, some coins are lost.
        a.bag.add(bag_item(RED_TONIC, 1)).unwrap();
        a.coins = 100;
        assert_eq!(ta.check(&a), Err(TradeError::NotEnoughCoins));
        let out = ta.refresh(&a).expect("offered again");
        assert!(ta.my_ready.is_none(), "not agreed to by us");
        // They agree to the old offer before they hear of it: that is no agreement.
        let late = tb.ready(&b).unwrap();
        assert!(!ta.crossed());
        deliver(&mut ta, late);
        assert!(!ta.agreed() && ta.crossed(), "they have to be told");
        deliver(&mut tb, out);
        assert_eq!((tb.theirs[0].count, tb.their_coins), (4, 100));
        assert!(tb.my_ready.is_none());
        assert!(ta.ready(&a).is_ok());
        // The stack is gone: so it is from the offer.
        a.bag.take(slot);
        assert!(ta.refresh(&a).is_some() && ta.mine.is_empty());
    }

    #[test]
    fn traded_gear_unlocks_its_look() {
        let (_, mut b, _, _) = pair();
        let hat = crate::logic::items::ITEM_DB
            .iter()
            .filter(|d| d.equip_slot().is_some())
            .map(|d| Item::new(d.id, 1))
            .find(|it| {
                let mut c = b.clone();
                c.add_item(it.clone()).unwrap();
                c.owned_looks != b.owned_looks
            })
            .expect("gear with a new look");
        let looks = b.owned_looks.len();
        let mut j = vec![PendingTrade {
            nonce: 7,
            peer_nonce: 0,
            peer_name: "Ann".into(),
            peer_uid: 0,
            gave: vec![],
            gave_coins: 0,
            got: vec![hat],
            got_coins: 0,
            state: JState::Prepared,
            since: 1,
        }];
        let ann = Peer {
            name: "Ann",
            uid: 0,
        };
        let r = on_peer(&mut j, &mut b, ann, 9, 7, Some(JState::Prepared), false);
        assert!(r.committed.is_some());
        assert_eq!(b.owned_looks.len(), looks + 1);
    }

    #[test]
    fn held_coins_repeat_and_speed_up() {
        let mut h = CoinHold::default();
        assert_eq!(h.tick(0.02, 1, false), 10, "one press, one step");
        assert_eq!(h.tick(0.02, 1, false), 0);
        assert_eq!(h.tick(0.02, 0, false), 0);
        assert_eq!(h.tick(0.02, -1, true), -100, "Ctrl / LT");
        let mut h = CoinHold::default();
        let mut run = |secs: f32| -> i64 {
            let steps = (secs / 0.02) as usize;
            (0..steps).map(|_| h.tick(0.02, 1, false)).sum()
        };
        assert_eq!(run(0.3), 10);
        let second = run(1.0);
        assert!((80..200).contains(&second), "{second}");
        assert!(run(1.0) > 5 * second, "faster after a while");
        assert_eq!(step_coins(5, -10, 100), 0);
        assert_eq!(step_coins(95, 10, 100), 100);
        assert_eq!(step_coins(300, 10, 100), 100, "coins lost meanwhile");
    }

    #[test]
    fn a_press_changes_the_step_of_the_coins() {
        let round = |have| -> Vec<u32> {
            let mut v = vec![10];
            while v.len() < 6 {
                v.push(next_coin_step(v[v.len() - 1], have));
            }
            v
        };
        assert_eq!(round(50_000), [10, 100, 1000, 10_000, 1, 10]);
        assert_eq!(round(450), [10, 100, 1, 10, 100, 1]);
        assert_eq!(next_coin_step(10, 0), 10, "nothing to give");
    }

    #[test]
    fn an_offer_in_words() {
        assert_eq!(offer_text(&[], 0), "nothing");
        assert_eq!(offer_text(&[], 1), "1 coin");
        assert_eq!(
            offer_text(&[bag_item(RED_TONIC, 2)], 30),
            "Red Tonic x2, 30 coins"
        );
    }

    #[test]
    fn journal_entries_survive_a_save_round_trip_and_old_saves_have_none() {
        let mut c = Character::new("Ann");
        c.coop.trades.push(PendingTrade {
            nonce: 7,
            peer_nonce: 0,
            peer_name: "Bea".into(),
            peer_uid: 0,
            gave: vec![bag_item(RED_TONIC, 2)],
            gave_coins: 5,
            got: vec![],
            got_coins: 9,
            state: JState::Prepared,
            since: 1,
        });
        let json = serde_json::to_string(&c).unwrap();
        let back: Character = serde_json::from_str(&json).unwrap();
        assert_eq!(back.coop, c.coop);
        // A pre-v14 character JSON has no `coop` field: it loads with an empty journal.
        let mut v: serde_json::Value = serde_json::to_value(&c).unwrap();
        v.as_object_mut().unwrap().remove("coop");
        let old: Character = serde_json::from_value(v).unwrap();
        assert!(old.coop.trades.is_empty() && old.coop.events_paid().is_empty());
    }

    #[test]
    fn a_peer_that_cannot_hold_its_side_cancels_and_the_escrow_comes_back() {
        let (a0, b0, ta, tb) = pair();
        let mut a = Side {
            saved: (a0.clone(), Vec::new()),
            c: a0.clone(),
            j: Vec::new(),
            t: Some(ta),
            live: 0,
            next_nonce: 100,
        };
        let mut b = b0;
        let mut tb = tb;
        let slot_a = a.c.bag.find(base_def(901).unwrap().id).unwrap();
        let oa =
            a.t.as_mut()
                .unwrap()
                .set_offer(&a.c, &[slot_a], 50)
                .unwrap();
        let mut out = Vec::new();
        if let Out::Offer { rev, items, coins } = oa {
            tb.on_offer(rev, items, coins);
        }
        let rb = tb.ready(&b).unwrap();
        a.on(Msg::Out(rb), BEA, &mut out);
        let ra = a.t.as_mut().unwrap().ready(&a.c).unwrap();
        if let Out::Ready { rev, peer_rev } = ra {
            tb.on_ready(rev, peer_rev);
        }
        a.try_prepare(&mut out, BEA);
        assert_eq!(a.j.len(), 1, "A prepared");
        assert_eq!(worth(&a.c).0, 450, "coins in escrow");
        // B's bag changed meanwhile (here: it gave its coins away), so it can't prepare and
        // says so with Cancel; A never heard B's Prepared, so it is safe to give A's back.
        assert!(tb.agreed());
        b.coins = 0;
        a.on(Msg::Cancel, BEA, &mut out);
        assert!(a.j.is_empty());
        assert_eq!(worth(&a.c), worth(&a0), "escrow back");
    }
}
