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

/// Players a world remembers. Beyond that the one away longest who has nothing here goes.
pub const MAX_PLAYERS: usize = 256;
/// Parcels in one shared container.
pub const MAX_SHARED: usize = 200;
/// Parcels waiting for one player, and how many of those from the same sender.
pub const MAX_WAITING: usize = 100;
pub const MAX_WAITING_FROM_ONE: usize = 20;
/// Shared containers in one world.
pub const MAX_CONTAINERS: usize = 32;
/// Bytes of items and notes in one world.
pub const MAX_GOODS_BYTES: usize = 2 * 1024 * 1024;
/// Undelivered goods of one player. (Requests beyond are refused, so nothing is dropped.)
pub const MAX_DELIVERIES: usize = 64;
/// Characters of one player whose answers are remembered (the ones played longest ago go).
pub const ANSWERING_CHARACTERS: usize = 32;
/// Parcels of one player in one shared container, and bytes in one (whoever stands at it is
/// sent all of it).
pub const MAX_SHARED_FROM_ONE: usize = 40;
pub const MAX_SHARED_BYTES: usize = 256 * 1024;
/// Of those, what parcels may take (the rest is always free for trades), what shared
/// containers may, and what one player may lay down.
pub const MAX_PARCEL_BYTES: usize = MAX_GOODS_BYTES / 4 * 3;
pub const MAX_SHARED_TOTAL: usize = MAX_GOODS_BYTES / 2;
pub const MAX_BYTES_FROM_ONE: usize = 256 * 1024;
/// Trades of one player waiting for the other side.
pub const MAX_OPEN_TRADES: usize = 8;
/// Deliveries confirmed with one message (a client remembers no more).
pub const MAX_CONFIRMED: usize = 256;
/// Answers remembered per character, for requests that come again. A client has at most a few
/// requests open and repeats the oldest first, so an open one is never that far back.
pub const ANSWERS: usize = 256;
/// A side of a trade waits this long for the other (seconds).
pub const TRADE_WAIT: u64 = 30;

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
            let new = bytes_of(&held.goods) + held.note.len();
            let parcels = |pick: &dyn Fn(&Place, &Held) -> bool| {
                let all = self
                    .places
                    .iter()
                    .flat_map(|(p, v)| v.iter().map(move |h| (p, h)));
                all.filter(|(p, h)| pick(p, h))
                    .map(|(_, h)| bytes_of(&h.goods) + h.note.len())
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
        let held = self
            .places
            .values()
            .flatten()
            .map(|h| bytes_of(&h.goods) + h.note.len());
        let trades = self
            .trades
            .iter()
            .map(|t| bytes_of(&t.give) + bytes_of(&t.want));
        let on_the_way = self
            .players
            .values()
            .flat_map(|p| &p.deliveries)
            .map(|o| bytes_of(&o.delivery.goods) + o.delivery.note.len());
        held.chain(trades).chain(on_the_way).sum::<usize>() + self.market.bytes()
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
        if self.players.len() >= MAX_PLAYERS && !self.forget_one(now, online) {
            return false;
        }
        if self.players.is_empty() && self.founder.is_none() {
            self.founder = id;
        }
        self.players.insert(
            id,
            Player {
                key_hash: hash,
                name: name.to_owned(),
                look: Some(look.clone()),
                first_seen: now,
                last_seen: now,
                ..Default::default()
            },
        );
        true
    }

    /// Forgets a player who left nothing behind: first of all one who only looked in (or a
    /// client that made up a key to fill the list), else the one away longest. Nobody who sent
    /// a request lately: their client may repeat it, and it must not be carried out twice.
    fn forget_one(&mut self, now: u64, online: impl Fn(PublicId) -> bool) -> bool {
        const DAY: u64 = 86_400;
        let brief = |p: &Player| p.last_seen < p.first_seen + 600;
        let gone = self
            .players
            .iter()
            .filter(|(id, p)| {
                let quiet = if brief(p) { DAY } else { 30 * DAY };
                p.deliveries.is_empty()
                    && (p.answers.is_empty() || p.last_seen + quiet < now)
                    && !online(**id)
                    && **id != self.founder
                    && !self.places.contains_key(&Place::Player(**id))
                    && !self.trades.iter().any(|t| t.player == **id)
                    && !self.market.needs(**id)
            })
            .min_by_key(|(_, p)| (!brief(p), p.last_seen))
            .map(|(id, _)| *id);
        match gone {
            Some(id) => {
                self.market.tills.remove(&id);
                self.players.remove(&id).is_some()
            }
            None => false,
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
                if p.met.len() >= MAX_PLAYERS {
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

fn held_bytes(h: &Held) -> usize {
    bytes_of(&h.goods) + h.note.len()
}

fn bytes_of(g: &Goods) -> usize {
    g.items.iter().map(|i| i.len() + 4).sum::<usize>() + 64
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
