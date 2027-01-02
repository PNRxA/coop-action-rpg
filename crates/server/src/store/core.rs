//! The part of a world where nothing may be lost or doubled: its players and the goods in the
//! server's custody. One file per world, replaced as a whole, so whatever one request changes
//! is on the disk together or not at all.
//!
//! Everything here is a plain function of the record and a request, without clocks, disks or
//! sockets. The hub applies a request, hands the new record to the writer, and sends the
//! [`Effect`]s only when that record is on the disk (`crates/server/src/hub.rs`).
//!
//! **Adding an operation** (a market, say): a variant at the end of [`StoreOp`], an arm in
//! [`Core::carry_out`]. Take what you need from `self.places`, hand goods over with
//! [`Core::deliver`] or [`Core::lay`], and check everything before changing anything: an `Err`
//! must leave the record as it was. State of your own goes into a field of [`Core`] with a
//! default.

use std::collections::{BTreeMap, VecDeque};

use coop_protocol::store::{MAX_STORE_NOTE, MAX_TAG, is_store_name};
use coop_protocol::{
    Appearance, ChestAct, ChestLine, Delivery, Goods, Held, HostKey, KnownPlayer, MarketSale,
    Place, PublicId, StoreAnswer, StoreOp, StoreRefusal, StoreReq,
};
use serde::{Deserialize, Serialize};

/// Players a world remembers, and new ones within an hour, unless the host says otherwise
/// ([`Known`]). Beyond that somebody is forgotten ([`Core::forget`]), but never their goods.
pub const MAX_PLAYERS: usize = 1024;
pub const NEW_PLAYERS_PER_HOUR: usize = 500;
/// Players of whom one is remembered as having shared a zone with them.
pub const MAX_MET: usize = 256;
/// Forgotten players whose answers are still remembered, and for how long (seconds).
pub const MAX_LEFT: usize = 512;
pub const LEFT_KEPT: u64 = 30 * DAY;
/// Parcels in one shared container. (What bounds a message and the file is [`MAX_SHARED_BYTES`]; this keeps
/// the list short enough for games that build a row for each, up to 0.5.1.)
pub const MAX_SHARED: usize = 500;
/// Parcels waiting for one player, and how many of those from the same sender.
pub const MAX_WAITING: usize = 100;
pub const MAX_WAITING_FROM_ONE: usize = 20;
/// Shared containers in one world.
pub const MAX_CONTAINERS: usize = 32;
/// Bytes of goods in one world: at most what they take in the file ([`text_bytes`]).
pub const MAX_GOODS_BYTES: usize = 4 * 1024 * 1024;
/// Undelivered goods of one player. (Requests beyond are refused, so nothing is dropped.)
pub const MAX_DELIVERIES: usize = 64;
/// Characters of one player whose answers are remembered (the ones played longest ago go).
pub const ANSWERING_CHARACTERS: usize = 32;
/// Parcels of one player in one shared container, and bytes in one (whoever stands at it is
/// sent all of it).
pub const MAX_SHARED_FROM_ONE: usize = 100;
pub const MAX_SHARED_BYTES: usize = 512 * 1024;
/// Of those, what parcels may take (the rest is always free for trades), what shared
/// containers may, and what one player may lay down.
pub const MAX_PARCEL_BYTES: usize = MAX_GOODS_BYTES / 4 * 3;
pub const MAX_SHARED_TOTAL: usize = MAX_GOODS_BYTES / 2;
pub const MAX_BYTES_FROM_ONE: usize = 512 * 1024;
/// Trades of one player waiting for the other side.
pub const MAX_OPEN_TRADES: usize = 8;
/// Deliveries confirmed with one message (a client remembers no more).
pub const MAX_CONFIRMED: usize = 256;
/// Answers remembered per character, for requests that come again. A client has at most a few
/// requests open and repeats the oldest first, so an open one is never that far back.
pub const ANSWERS: usize = 256;
/// Of all characters of one player, and in the whole world. The longest lists give way, never
/// the newest [`OPEN`] of a character: as many requests as a client can have open.
pub const ANSWERS_OF_ONE: usize = 512;
pub const ANSWERS_IN_ALL: usize = 20_000;
pub const OPEN: usize = 16;
/// A side of a trade waits this long for the other (seconds).
pub const TRADE_WAIT: u64 = 30;

const DAY: u64 = 86_400;

/// How many players a world remembers (`Config::known`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    pub max: usize,
    /// New ones within an hour; 0 = any number. Beyond that each takes the place of one who only
    /// looked in.
    pub new_per_hour: usize,
}

impl Default for Known {
    fn default() -> Self {
        Self {
            max: MAX_PLAYERS,
            new_per_hour: NEW_PLAYERS_PER_HOUR,
        }
    }
}

/// Who sends a request: the player and the character it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Who {
    pub player: PublicId,
    pub character: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Core {
    /// The world's code (its folder's name is what counts).
    pub code: String,
    pub world_id: u64,
    pub since: u64,
    /// Who made the world: may set its password.
    pub founder: PublicId,
    pub password: Option<super::password::Stored>,
    /// How dark its founder made it (`Welcome::dusk`, docs/DUSK.md).
    pub dusk: u8,
    pub players: BTreeMap<PublicId, Player>,
    /// Parcels by place, oldest first. No empty lists.
    #[serde(with = "places")]
    pub places: BTreeMap<Place, Vec<Held>>,
    /// Sides of trades waiting for the other side.
    pub trades: Vec<TradeSide>,
    pub market: super::market::Market,
    /// What was done at the friends' chest, newest first.
    pub chest_log: VecDeque<ChestLine>,
    /// What proves that this is the world its players know. It moves with the folder. (`None`
    /// only in a file from before there were keys: `Store::load` sees to it.)
    #[serde(with = "host_key")]
    pub key: Option<HostKey>,
    /// The lamps players built (docs/OWN_LAMPS.md).
    pub lamps: coop_sim::lamps::book::Book,
    /// Players the world forgot who still have something here.
    pub left: BTreeMap<PublicId, Left>,
    #[serde(skip)]
    pub known: Known,
}

/// In JSON: hex. One that can't be read is none: the players and goods beside it matter more.
mod host_key {
    use coop_protocol::HostKey;
    use coop_protocol::secure::{from_hex, to_hex};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(k: &Option<HostKey>, s: S) -> Result<S::Ok, S::Error> {
        k.map(|k| to_hex(&k.0)).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<HostKey>, D::Error> {
        let hex = Option::<String>::deserialize(d)?;
        Ok(hex.as_deref().and_then(from_hex).map(HostKey))
    }
}

/// What stays of a forgotten player: enough to know them again and to give them what is
/// theirs. (Their parcels, listings and coins stay where they are, under their id.)
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    pub key_hash: String,
    pub first_seen: u64,
    pub last_seen: u64,
    pub answers: BTreeMap<u64, Answers>,
    pub deliveries: Vec<Outgoing>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Hash of the player's key, in hex.
    pub key_hash: String,
    pub name: String,
    pub look: Option<Appearance>,
    pub level: u16,
    pub title: String,
    pub first_seen: u64,
    pub last_seen: u64,
    /// Players this one has shared a zone with (lodging doors open to the party).
    pub met: Vec<PublicId>,
    /// Final answers to the newest requests of each character (it is a character's save that
    /// repeats a request, however long another one has been played since).
    #[serde(rename = "answers_of")]
    pub answers: BTreeMap<u64, Answers>,
    /// Goods sent out and not confirmed.
    pub deliveries: Vec<Outgoing>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answers {
    /// The player's visit it was last added to ([`Player::last_seen`]).
    pub at: u64,
    /// Oldest first.
    pub list: VecDeque<(u64, StoreAnswer)>,
}

/// A delivery and the character whose save it goes into.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outgoing {
    pub character: u64,
    pub delivery: Delivery,
}

/// One side of a trade, its goods in custody. Its request is unanswered until the trade is
/// settled.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TradeSide {
    pub trade: u64,
    pub player: PublicId,
    pub character: u64,
    pub request: u64,
    pub peer: PublicId,
    pub give: Goods,
    pub want: Goods,
    pub at: u64,
}

/// What to tell whom once the changed record is on the disk.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Answer(Who, u64, StoreAnswer),
    Deliver(Who, Delivery),
    /// These deliveries are forgotten.
    Confirmed(Who, Vec<u64>),
}

/// What became of a request.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Applied {
    /// The record changed: it must reach the disk before the effects are sent.
    pub changed: bool,
    pub effects: Vec<Effect>,
    /// Places whose contents changed.
    pub places: Vec<Place>,
    /// The market changed; what was sold and whose it was; the chest's log changed.
    pub market: bool,
    pub sold: Vec<(PublicId, MarketSale)>,
    pub chest: bool,
}

impl Core {
    /// Carries out `req` once. A request that was answered before gets the same answer again;
    /// one that is still open (a trade waiting for the other side) none yet.
    pub fn request(&mut self, who: Who, name: &str, req: StoreReq, now: u64) -> Applied {
        let mut done = Applied::default();
        let Some(p) = self.players.get(&who.player) else {
            return done;
        };
        let before = p.answers.get(&who.character);
        if let Some((_, a)) = before.and_then(|b| b.list.iter().find(|(id, _)| *id == req.id)) {
            done.effects.push(Effect::Answer(who, req.id, a.clone()));
            return done;
        }
        if self
            .trades
            .iter()
            .any(|t| t.player == who.player && t.request == req.id)
        {
            return done;
        }
        done.changed = true;
        let id = req.id;
        match self.carry_out(who, name, req, now, &mut done) {
            Ok(true) => self.answer(who, id, StoreAnswer::Done, &mut done),
            Ok(false) => {}
            Err(why) => self.answer(who, id, StoreAnswer::Refused(why), &mut done),
        }
        done
    }

    /// `Ok(true)`: done. `Ok(false)`: answered later. `Err`: nothing has changed.
    fn carry_out(
        &mut self,
        who: Who,
        name: &str,
        req: StoreReq,
        now: u64,
        done: &mut Applied,
    ) -> Result<bool, StoreRefusal> {
        if req.id == 0 || !req.give.fits() {
            return Err(StoreRefusal::Invalid);
        }
        match req.op {
            StoreOp::Put { to, tag, note } => {
                if req.give.is_empty() && note.trim().is_empty() || !is_store_name(&tag, MAX_TAG) {
                    return Err(StoreRefusal::Invalid);
                }
                let held = Held {
                    id: super::random_id(),
                    goods: req.give,
                    tag,
                    note: clean_note(&note),
                    from: who.player,
                    from_name: name.to_owned(),
                    at: now,
                };
                let goods = held.goods.clone();
                let gift = held.tag == "gift";
                self.lay(&to, held)?;
                if gift || !matches!(to, Place::Player(_)) {
                    self.chest_note(who, name, &to, ChestAct::Put, &goods, now, done);
                }
                done.places.push(to);
            }
            StoreOp::Take { from, held } => {
                no_goods(&req.give)?;
                self.may_take(who, &from)?;
                self.can_deliver(who)?;
                let held = self.lift(&from, held)?;
                self.chest_note(who, name, &from, ChestAct::Took, &held.goods, now, done);
                self.deliver(who, held, done);
                done.places.push(from);
            }
            StoreOp::Move { from, held, to } => {
                no_goods(&req.give)?;
                self.may_take(who, &from)?;
                if from == to {
                    return Err(StoreRefusal::Invalid);
                }
                let mut held = self.lift(&from, held)?;
                let was_from = (held.from, held.from_name.clone());
                held.from = who.player;
                held.from_name = name.to_owned();
                let goods = held.goods.clone();
                if let Err((mut back, why)) = self.try_lay(&to, held) {
                    (back.from, back.from_name) = was_from;
                    self.put_back(&from, back);
                    return Err(why);
                }
                for (place, act) in [(&from, ChestAct::Took), (&to, ChestAct::Put)] {
                    if !matches!(place, Place::Player(_)) {
                        self.chest_note(who, name, place, act, &goods, now, done);
                    }
                }
                done.places.push(from);
                done.places.push(to);
            }
            StoreOp::Trade { trade, peer, want } => {
                if trade == 0
                    || peer == who.player
                    || !want.fits()
                    || !self.players.contains_key(&peer)
                {
                    return Err(StoreRefusal::Invalid);
                }
                self.can_deliver(who)?;
                let side = TradeSide {
                    trade,
                    player: who.player,
                    character: who.character,
                    request: req.id,
                    peer,
                    give: req.give,
                    want,
                    at: now,
                };
                return self.trade(side, done);
            }
            StoreOp::TradeCancel { trade } => {
                no_goods(&req.give)?;
                self.trades_off(done, |t| t.trade == trade && t.player == who.player);
            }
            StoreOp::MarketList { price } => {
                self.market_list(who, name, req.give, price, now, done)?;
            }
            StoreOp::MarketBuy { listing } => {
                self.market_buy(who, name, &req.give, listing, now, done)?;
            }
            StoreOp::MarketPrice { listing, price } => {
                no_goods(&req.give)?;
                self.market_price(who, listing, price, done)?;
            }
            StoreOp::MarketCancel { listing } => {
                no_goods(&req.give)?;
                self.market_cancel(who, listing, now, done)?;
            }
            StoreOp::MarketCollect => {
                no_goods(&req.give)?;
                self.market_collect(who, now, done)?;
            }
        }
        Ok(true)
    }

    // -- Places -----------------------------------------------------------------------------

    fn may_take(&self, who: Who, from: &Place) -> Result<(), StoreRefusal> {
        match from {
            Place::Player(p) if *p != who.player => Err(StoreRefusal::Invalid),
            _ => Ok(()),
        }
    }

    /// Lays a parcel down in `to`, or says why it can't.
    pub fn lay(&mut self, to: &Place, held: Held) -> Result<(), StoreRefusal> {
        self.try_lay(to, held).map_err(|(_, why)| why)
    }

    #[allow(clippy::result_large_err)]
    fn try_lay(&mut self, to: &Place, held: Held) -> Result<(), (Held, StoreRefusal)> {
        let there = self.places.get(to).map_or(&[][..], Vec::as_slice);
        let refusal = match to {
            Place::Player(p) if !self.players.contains_key(p) => Some(StoreRefusal::Invalid),
            Place::Player(_) => (there.len() >= MAX_WAITING
                || there.iter().filter(|h| h.from == held.from).count() >= MAX_WAITING_FROM_ONE)
                .then_some(StoreRefusal::Full),
            Place::Shared(name) if !is_store_name(name, MAX_TAG) => Some(StoreRefusal::Invalid),
            Place::Shared(_) => (there.len() >= MAX_SHARED
                || there.iter().filter(|h| h.from == held.from).count() >= MAX_SHARED_FROM_ONE
                || there.iter().chain([&held]).map(held_bytes).sum::<usize>() > MAX_SHARED_BYTES
                || (there.is_empty()
                    && self
                        .places
                        .keys()
                        .filter(|p| matches!(p, Place::Shared(_)))
                        .count()
                        >= MAX_CONTAINERS))
                .then_some(StoreRefusal::Full),
        }
        .or_else(|| {
            let new = held_bytes(&held);
            let parcels = |pick: &dyn Fn(&Place, &Held) -> bool| {
                let all = self
                    .places
                    .iter()
                    .flat_map(|(p, v)| v.iter().map(move |h| (p, h)));
                all.filter(|(p, h)| pick(p, h))
                    .map(|(_, h)| held_bytes(h))
                    .sum::<usize>()
            };
            let shared = |p: &Place| matches!(p, Place::Shared(_));
            let full = self.goods_bytes() + new > MAX_PARCEL_BYTES
                || parcels(&|_, h| h.from == held.from) + new > MAX_BYTES_FROM_ONE
                || (shared(to) && parcels(&|p, _| shared(p)) + new > MAX_SHARED_TOTAL);
            full.then_some(StoreRefusal::Full)
        });
        if let Some(why) = refusal {
            return Err((held, why));
        }
        self.places.entry(to.clone()).or_default().push(held);
        Ok(())
    }

    /// Takes a parcel out of `from`.
    pub fn lift(&mut self, from: &Place, held: u64) -> Result<Held, StoreRefusal> {
        let list = self.places.get_mut(from).ok_or(StoreRefusal::Gone)?;
        let i = list
            .iter()
            .position(|h| h.id == held)
            .ok_or(StoreRefusal::Gone)?;
        let h = list.remove(i);
        if list.is_empty() {
            self.places.remove(from);
        }
        Ok(h)
    }

    /// Undoes a [`Self::lift`] (without the limits: it was there a moment ago).
    pub(super) fn put_back(&mut self, to: &Place, held: Held) {
        let list = self.places.entry(to.clone()).or_default();
        let i = list.partition_point(|h| h.at <= held.at);
        list.insert(i, held);
    }

    pub fn shelf(&self, place: &Place) -> Vec<Held> {
        self.places.get(place).cloned().unwrap_or_default()
    }

    pub(super) fn goods_bytes(&self) -> usize {
        let held = self.places.values().flatten().map(held_bytes);
        let trades = self
            .trades
            .iter()
            .map(|t| bytes_of(&t.give) + bytes_of(&t.want));
        let here = self.players.values().flat_map(|p| &p.deliveries);
        let gone = self.left.values().flat_map(|l| &l.deliveries);
        let on_the_way = here.chain(gone).map(|o| {
            let d = &o.delivery;
            parcel_bytes(&d.goods, &d.tag, &d.note, &d.from_name)
        });
        held.chain(trades).chain(on_the_way).sum::<usize>()
            + self.market.bytes()
            + self.left.len() * RECORD_BYTES
    }

    // -- Deliveries -------------------------------------------------------------------------

    /// Room for one more delivery to `who`. Check before taking the goods from anywhere.
    pub fn can_deliver(&self, who: Who) -> Result<(), StoreRefusal> {
        let p = self.players.get(&who.player).ok_or(StoreRefusal::Invalid)?;
        // (A side of a trade that waits will need one too.)
        let open = self
            .trades
            .iter()
            .filter(|t| t.player == who.player)
            .count();
        if who.character == 0 {
            Err(StoreRefusal::Invalid)
        } else if p.deliveries.len() + open >= MAX_DELIVERIES {
            Err(StoreRefusal::Full)
        } else {
            Ok(())
        }
    }

    /// Sends goods to a character: they stay in the record until it says they are saved.
    pub fn deliver(&mut self, who: Who, held: Held, done: &mut Applied) {
        let delivery = Delivery {
            id: held.id,
            goods: held.goods,
            tag: held.tag,
            note: held.note,
            from: held.from,
            from_name: held.from_name,
            at: held.at,
        };
        if let Some(p) = self.players.get_mut(&who.player) {
            p.deliveries.push(Outgoing {
                character: who.character,
                delivery: delivery.clone(),
            });
        }
        done.effects.push(Effect::Deliver(who, delivery));
    }

    /// The character has these in its save. Returns whether the record changed.
    pub fn confirm(&mut self, who: Who, ids: &[u64]) -> bool {
        let Some(p) = self.players.get_mut(&who.player) else {
            return false;
        };
        let before = p.deliveries.len();
        p.deliveries
            .retain(|o| o.character != who.character || !ids.contains(&o.delivery.id));
        p.deliveries.len() != before
    }

    /// Unconfirmed deliveries of a character, for when it joins.
    pub fn undelivered(&self, who: Who) -> Vec<Delivery> {
        self.players
            .get(&who.player)
            .into_iter()
            .flat_map(|p| &p.deliveries)
            .filter(|o| o.character == who.character)
            .map(|o| o.delivery.clone())
            .collect()
    }

    fn answer(&mut self, who: Who, id: u64, answer: StoreAnswer, done: &mut Applied) {
        if let Some(p) = self.players.get_mut(&who.player) {
            let mine = p.answers.entry(who.character).or_default();
            mine.at = p.last_seen;
            mine.list.push_back((id, answer.clone()));
            while mine.list.len() > ANSWERS {
                mine.list.pop_front();
            }
            while p.answers.len() > ANSWERING_CHARACTERS {
                let others = p.answers.iter().filter(|(c, _)| **c != who.character);
                let Some(c) = others.min_by_key(|(_, a)| a.at).map(|(c, _)| *c) else {
                    break;
                };
                p.answers.remove(&c);
            }
            while p.answers.values().map(|a| a.list.len()).sum::<usize>() > ANSWERS_OF_ONE {
                let Some(a) = p.answers.values_mut().max_by_key(|a| a.list.len()) else {
                    break;
                };
                a.list.pop_front();
            }
        }
        // All players together: whoever has by far the most keeps what they may still need.
        let count = |p: &Player| p.answers.values().map(|a| a.list.len()).sum::<usize>();
        while self.players.values().map(count).sum::<usize>() > ANSWERS_IN_ALL {
            let Some(p) = self.players.values_mut().max_by_key(|p| count(p)) else {
                break;
            };
            if !trim_answers(p) && !forget_character(p) {
                break;
            }
        }
        done.effects.push(Effect::Answer(who, id, answer));
    }

    // -- Trades -----------------------------------------------------------------------------

    fn trade(&mut self, side: TradeSide, done: &mut Applied) -> Result<bool, StoreRefusal> {
        // One side per player and trade.
        if self
            .trades
            .iter()
            .any(|t| t.trade == side.trade && t.player == side.player)
        {
            return Err(StoreRefusal::Invalid);
        }
        let Some(i) = self
            .trades
            .iter()
            .position(|t| t.trade == side.trade && t.player == side.peer && t.peer == side.player)
        else {
            let open = self.trades.iter().filter(|t| t.player == side.player);
            let size = bytes_of(&side.give) + bytes_of(&side.want);
            if open.count() >= MAX_OPEN_TRADES || self.goods_bytes() + size > MAX_GOODS_BYTES {
                return Err(StoreRefusal::Full);
            }
            self.trades.push(side);
            return Ok(false);
        };
        let other = &self.trades[i];
        if other.give != side.want || other.want != side.give {
            // They agreed on different things: off for both.
            self.trades_off(done, |t| t.trade == side.trade && t.player == side.peer);
            return Err(StoreRefusal::TradeOff);
        }
        let other = self.trades.remove(i);
        let who = |t: &TradeSide| Who {
            player: t.player,
            character: t.character,
        };
        self.answer(who(&other), other.request, StoreAnswer::Done, done);
        for (to, from) in [(&other, &side), (&side, &other)] {
            if from.give.is_empty() {
                continue;
            }
            let parcel = Held {
                id: super::random_id(),
                goods: from.give.clone(),
                tag: "trade".into(),
                note: String::new(),
                from: from.player,
                from_name: self
                    .players
                    .get(&from.player)
                    .map_or_else(String::new, |p| p.name.clone()),
                at: side.at,
            };
            self.deliver(who(to), parcel, done);
        }
        Ok(true)
    }

    /// Calls off every waiting side `off` matches: its goods are its owner's again.
    fn trades_off(&mut self, done: &mut Applied, off: impl Fn(&TradeSide) -> bool) {
        let (gone, kept) = std::mem::take(&mut self.trades).into_iter().partition(off);
        self.trades = kept;
        let gone: Vec<TradeSide> = gone;
        for t in gone {
            let who = Who {
                player: t.player,
                character: t.character,
            };
            self.answer(
                who,
                t.request,
                StoreAnswer::Refused(StoreRefusal::TradeOff),
                done,
            );
            done.changed = true;
        }
    }

    /// Calls off trades whose other side hasn't come in time. The other side may still send
    /// its half later, from its journal: that waits alone and is called off the same way.
    pub fn trades_overdue(&mut self, now: u64) -> Applied {
        let mut done = Applied::default();
        // (A clock set back must not keep goods for good.)
        self.trades_off(&mut done, |t| now.abs_diff(t.at) >= TRADE_WAIT);
        done
    }

    // -- Players ----------------------------------------------------------------------------

    /// A player with a key joins. `false`: not remembered (the world knows as many as it may,
    /// and all of them have something here, or the id belongs to another key).
    pub fn player_joins(
        &mut self,
        id: PublicId,
        key_hash: &[u8; 32],
        name: &str,
        look: &Appearance,
        now: u64,
        online: impl Fn(PublicId) -> bool,
    ) -> bool {
        let hash = hex(key_hash);
        if let Some(p) = self.players.get_mut(&id) {
            if p.key_hash != hash {
                return false;
            }
            p.name = name.to_owned();
            p.look = Some(look.clone());
            p.last_seen = now;
            return true;
        }
        if self.left.get(&id).is_some_and(|l| l.key_hash != hash) {
            return false;
        }
        let back = self.left.contains_key(&id);
        let lately = self
            .players
            .values()
            .filter(|p| p.first_seen + 60 * 60 > now)
            .count();
        let per_hour = self.known.new_per_hour;
        if !back && per_hour > 0 && lately >= per_hour {
            if !self.forget_one(now, &online, 0) {
                return false;
            }
        } else if self.players.len() >= self.known.max.max(1)
            && !self.forget_one(now, &online, u8::MAX)
            && !back
        {
            // (Everybody is here. Whoever comes back for their goods gets in all the same.)
            return false;
        }
        if self.players.is_empty() && self.founder.is_none() {
            self.founder = id;
        }
        let was = self.left.remove(&id).unwrap_or(Left {
            first_seen: now,
            ..Default::default()
        });
        self.players.insert(
            id,
            Player {
                key_hash: hash,
                name: name.to_owned(),
                look: Some(look.clone()),
                first_seen: was.first_seen,
                last_seen: now,
                answers: was.answers,
                deliveries: was.deliveries,
                ..Default::default()
            },
        );
        true
    }

    /// Who would be missed least: the smallest goes first. By the one thing nobody can make up in
    /// a hurry, the time between their first and their last visit; goods and letters say
    /// nothing, a client can make them up, unless they are from somebody known for long.
    ///
    /// 0: only looked in; 1: was here on one day; 2: came back on another, or has something
    /// from somebody who did. Among the first two the one away longest goes, among the others
    /// the one away longest for the time they were around (at first a month counts for little).
    fn standing(&self, id: PublicId, p: &Player, now: u64) -> (u8, u64) {
        let around = |p: &Player| p.last_seen.saturating_sub(p.first_seen);
        let known = |other: PublicId| {
            other != id
                && (other == self.founder && !other.is_none()
                    || self.players.get(&other).is_some_and(|o| around(o) >= DAY))
        };
        let given = self
            .places
            .get(&Place::Player(id))
            .into_iter()
            .flatten()
            .map(|h| h.from)
            .chain(p.deliveries.iter().map(|o| o.delivery.from));
        if around(p) >= DAY || given.into_iter().any(known) {
            let away = now.saturating_sub(p.last_seen) + 30 * DAY;
            return (2, u64::MAX - away.saturating_mul(1000) / (around(p) + DAY));
        }
        (u8::from(around(p) >= 600), p.last_seen)
    }

    /// Forgets whoever would be missed least, of a standing up to `most`: nobody who is here,
    /// has a trade open or made the world. Returns whether there was one.
    fn forget_one(&mut self, now: u64, online: &impl Fn(PublicId) -> bool, most: u8) -> bool {
        let gone = self
            .players
            .iter()
            .filter(|(id, _)| {
                !online(**id)
                    && **id != self.founder
                    && !self.trades.iter().any(|t| t.player == **id)
            })
            .map(|(id, p)| (self.standing(*id, p, now), *id))
            .filter(|((rank, _), _)| *rank <= most)
            .min();
        let Some((_, id)) = gone else {
            return false;
        };
        self.forget(id, now);
        true
    }

    /// Forgets a player: name, look, whom they met. What is theirs stays and waits for them
    /// ([`Left`]), and so for a while do the answers they may not have heard, so that a request
    /// that comes again is not carried out twice.
    fn forget(&mut self, id: PublicId, now: u64) {
        let Some(mut p) = self.players.remove(&id) else {
            return;
        };
        for other in self.players.values_mut() {
            other.met.retain(|m| *m != id);
        }
        // (Of the two characters played last: a client asks again as soon as it is back.)
        trim_answers(&mut p);
        while p.answers.len() > 2 {
            forget_character(&mut p);
        }
        self.left.insert(
            id,
            Left {
                key_hash: p.key_hash,
                first_seen: p.first_seen,
                last_seen: p.last_seen,
                answers: p.answers,
                deliveries: p.deliveries,
            },
        );
        // Answers alone don't stay for good, and only so many.
        let mut answered: Vec<_> = self
            .left
            .iter()
            .filter(|(_, l)| !l.answers.is_empty())
            .map(|(id, l)| (l.last_seen, *id))
            .collect();
        answered.sort_unstable();
        let over = answered.len().saturating_sub(MAX_LEFT);
        for (n, (seen, id)) in answered.into_iter().enumerate() {
            if (n < over || seen + LEFT_KEPT <= now)
                && let Some(l) = self.left.get_mut(&id)
            {
                l.answers.clear();
            }
        }
        let (places, market) = (&self.places, &self.market);
        self.left.retain(|id, l| {
            !l.answers.is_empty()
                || !l.deliveries.is_empty()
                || places.contains_key(&Place::Player(*id))
                || market.needs(*id)
        });
        if !self.market.needs(id) {
            self.market.tills.remove(&id);
        }
    }

    /// `a` and `b` share a zone. Returns whether that is news.
    pub fn met(&mut self, a: PublicId, b: PublicId) -> bool {
        let mut news = false;
        for (x, y) in [(a, b), (b, a)] {
            if x == y || y.is_none() {
                continue;
            }
            if let Some(p) = self.players.get_mut(&x)
                && !p.met.contains(&y)
            {
                if p.met.len() >= MAX_MET {
                    p.met.remove(0);
                }
                p.met.push(y);
                news = true;
            }
        }
        news
    }

    /// Everyone this world knows, last seen first.
    pub fn known(&self) -> Vec<KnownPlayer> {
        let mut out: Vec<KnownPlayer> = self
            .players
            .iter()
            .map(|(id, p)| KnownPlayer {
                who: *id,
                name: p.name.clone(),
                first_seen: p.first_seen,
                last_seen: p.last_seen,
                level: p.level,
                title: p.title.clone(),
                look: p.look.clone(),
                ..Default::default()
            })
            .collect();
        out.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then(a.name.cmp(&b.name)));
        out
    }

    /// When somebody was last here (Unix seconds).
    pub fn last_seen(&self) -> u64 {
        self.players
            .values()
            .map(|p| p.last_seen)
            .max()
            .unwrap_or(0)
            .max(self.since)
    }
}

fn no_goods(g: &Goods) -> Result<(), StoreRefusal> {
    if g.is_empty() {
        Ok(())
    } else {
        Err(StoreRefusal::Invalid)
    }
}

/// What a record (a parcel, a listing) takes in the file besides its texts: names of fields,
/// ids, times. (At most; a test looks.)
pub(super) const RECORD_BYTES: usize = 240;

fn held_bytes(h: &Held) -> usize {
    parcel_bytes(&h.goods, &h.tag, &h.note, &h.from_name)
}

fn parcel_bytes(goods: &Goods, tag: &str, note: &str, name: &str) -> usize {
    bytes_of(goods) + text_bytes(tag) + text_bytes(note) + text_bytes(name)
}

pub(super) fn bytes_of(g: &Goods) -> usize {
    g.items.iter().map(|i| text_bytes(i)).sum::<usize>() + RECORD_BYTES
}

/// The most bytes a text takes in JSON, with its quotes and a comma: an item is JSON itself, and
/// each quote in it takes two. (Control characters, six each, are let into none.)
pub(super) fn text_bytes(s: &str) -> usize {
    2 * s.len() + 3
}

/// Drops the answers to the character of `p` played longest ago, unless it is the only one.
fn forget_character(p: &mut Player) -> bool {
    if p.answers.len() < 2 {
        return false;
    }
    let oldest = p.answers.iter().min_by_key(|(_, a)| a.at);
    oldest
        .map(|(c, _)| *c)
        .is_some_and(|c| p.answers.remove(&c).is_some())
}

/// Leaves each character of `p` the newest [`OPEN`] answers. Returns whether any went.
fn trim_answers(p: &mut Player) -> bool {
    let mut any = false;
    for a in p.answers.values_mut() {
        let over = a.list.len().saturating_sub(OPEN);
        a.list.drain(..over);
        any |= over > 0;
    }
    any
}

fn clean_note(raw: &str) -> String {
    let s: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_STORE_NOTE)
        .collect();
    s.trim().to_owned()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Places in JSON: a map from `player/<public id>` or `shared/<name>`.
mod places {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(
        m: &BTreeMap<Place, Vec<Held>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_map(m.iter().map(|(p, v)| {
            let key = match p {
                Place::Player(id) => format!("player/{id}"),
                Place::Shared(name) => format!("shared/{name}"),
            };
            (key, v)
        }))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<Place, Vec<Held>>, D::Error> {
        let raw = BTreeMap::<String, Vec<Held>>::deserialize(d)?;
        raw.into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| {
                let place = match k.split_once('/') {
                    Some(("player", id)) => u64::from_str_radix(id, 16)
                        .ok()
                        .map(|n| Place::Player(PublicId(n))),
                    Some(("shared", name)) => Some(Place::Shared(name.to_owned())),
                    _ => None,
                };
                // (An unknown kind of place: better unreadable than its goods dropped.)
                place
                    .map(|p| (p, v))
                    .ok_or_else(|| D::Error::custom(format!("unknown place `{k}`")))
            })
            .collect()
    }
}
