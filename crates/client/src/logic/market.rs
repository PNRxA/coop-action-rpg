//! The market between the players of a world: listings, sales and what a buyer browses (pure
//! rules on a character; the screen is `nodes/game/market.rs`, the wire is
//! `coop_protocol::MarketMsg`).
//!
//! **Where things are.** The relay stores nothing. A listing lives in its seller's save
//! ([`MarketSave::listings`]): the item left the bag when it was put up, so it can't be sold,
//! used or traded meanwhile. While the seller is connected everybody in the world is told what
//! is on their shelf ([`Shelves`]); when they leave, the shelf goes with them.
//!
//! **A sale.** The seller alone decides, in one save:
//!
//! 1. The buyer puts the price aside ([`MarketSave::buying`]), saves, sends `Buy`.
//! 2. The seller, if the listing is still there, takes it off, takes the coins and writes the
//!    sale down ([`MarketSave::sales`], not settled), all in one save; then answers `Sold`. If
//!    it isn't there: `Refused`.
//! 3. The buyer, on `Sold`, takes the item and forgets the coins put aside, in one save; on
//!    `Refused` takes the coins back. Either way there is nothing left to do twice.
//! 4. The buyer answers `Got`; the seller marks the sale settled.
//!
//! `Buy` is repeated until it is answered and `Sold` until it is acknowledged, across restarts
//! too ([`resend`]). Repeating is harmless: a `Buy` the seller already sold to answers `Sold`
//! again, a second `Sold` finds nothing put aside. And a refusal is final: a listing's id is
//! never used again and its price never changes (a new price is a new listing), so a late copy
//! of a refused `Buy` can't be accepted. So whatever is cut off or killed at whatever moment,
//! each listing ends up with exactly one owner and each price is paid exactly once (the tests
//! below stop a client after every message and between every save and send).
//!
//! Characters are known by a random id of their own ([`MarketSave::uid`]), not by name: names
//! are free text and two players may share one.

use std::collections::BTreeMap;

use coop_protocol::{EquipSlot, MARKET_MAX_GOODS, MarketGood, MarketMsg, Rarity};
use serde::{Deserialize, Serialize};

use super::balance::balance;
use super::character::Character;
use super::items::{DefId, Item, ItemKind};
use super::quests::data::ObjKind;
use super::stats::WeaponClass;

/// Finished sales and purchases remembered (each).
pub const RECORD_KEPT: usize = 30;
/// Longest item text a shelf may carry (bytes); ours are under 300.
const MAX_ITEM_JSON: usize = 2048;

/// One thing on offer. `id` is random and never used again; `price` never changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub id: u64,
    pub item: Item,
    pub price: u32,
    /// Put up at (unix seconds).
    #[serde(default)]
    pub since: u64,
}

/// Something of ours a buyer took.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sale {
    /// The buyer's id for it.
    pub nonce: u64,
    pub buyer: u64,
    #[serde(default)]
    pub buyer_name: String,
    pub item: Item,
    pub price: u32,
    #[serde(default)]
    pub when: u64,
    /// The buyer said they have it.
    #[serde(default)]
    pub settled: bool,
}

/// A price put aside for a listing, until its seller answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Buying {
    pub nonce: u64,
    pub seller: u64,
    #[serde(default)]
    pub seller_name: String,
    pub listing: u64,
    pub item: Item,
    pub price: u32,
    #[serde(default)]
    pub since: u64,
}

/// Something we bought.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bought {
    #[serde(default)]
    pub seller_name: String,
    pub item: Item,
    pub price: u32,
    #[serde(default)]
    pub when: u64,
}

/// A character's side of the market (`Character::coop.market`; a defaulted field within save
/// v5, older saves load with nothing on offer).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MarketSave {
    /// This character's id towards other players (random; 0 = none yet).
    pub uid: u64,
    pub listings: Vec<Listing>,
    /// Newest first. Those not settled are never dropped.
    pub sales: Vec<Sale>,
    pub buying: Vec<Buying>,
    /// Newest first.
    pub bought: Vec<Bought>,
    /// Ours, but there was no room in the bag: handed over as soon as there is.
    pub parcels: Vec<Item>,
    /// Sales since the record was last looked at.
    pub unseen: u32,
}

impl MarketSave {
    /// Restores invariants after loading: unknown items leave, as they do from the bag.
    pub fn sanitize(&mut self) {
        let mut seen = std::collections::BTreeSet::new();
        self.listings
            .retain(|l| l.item.is_valid() && seen.insert(l.id));
        self.parcels.retain(Item::is_valid);
    }

    pub fn listing(&self, id: u64) -> Option<&Listing> {
        self.listings.iter().find(|l| l.id == id)
    }

    /// Coins put aside for purchases not answered yet.
    pub fn coins_aside(&self) -> u32 {
        self.buying.iter().fold(0, |n, b| n.saturating_add(b.price))
    }

    /// What everybody is told is on offer.
    pub fn shelf(&self, ask: bool) -> MarketMsg {
        MarketMsg::Shelf {
            seller: self.uid,
            goods: self
                .listings
                .iter()
                .filter_map(|l| {
                    Some(MarketGood {
                        id: l.id,
                        price: l.price,
                        item: serde_json::to_string(&l.item).ok()?,
                    })
                })
                .take(MARKET_MAX_GOODS)
                .collect(),
            ask,
        }
    }

    fn trim(&mut self) {
        let mut kept = 0;
        self.sales.retain(|s| {
            kept += usize::from(s.settled);
            !s.settled || kept <= RECORD_KEPT
        });
        self.bought.truncate(RECORD_KEPT);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketError {
    NoItem,
    /// Never for sale.
    Bound,
    /// An active quest (its name) still needs this many of them.
    Quest(String, u32),
    /// The stall is full (its size).
    StallFull(usize),
    /// Outside the price bounds.
    Price(u32, u32),
    BagFull,
    NotEnoughCoins(u32),
    /// Not on offer any more.
    Gone,
    /// Already asked for.
    Asked,
}

impl std::fmt::Display for MarketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MarketError::NoItem => write!(f, "nothing there"),
            MarketError::Bound => write!(f, "that can't be sold to others"),
            MarketError::Quest(q, n) => write!(f, "your quest \"{q}\" still needs {n}"),
            MarketError::StallFull(n) => write!(f, "your stall holds {n} at most"),
            MarketError::Price(a, b) => write!(f, "the price must be {a} to {b} coins"),
            MarketError::BagFull => write!(f, "your bag is full"),
            MarketError::NotEnoughCoins(n) => write!(f, "need {n} coins"),
            MarketError::Gone => write!(f, "it is gone"),
            MarketError::Asked => write!(f, "you already asked for it"),
        }
    }
}

// -- prices -------------------------------------------------------------------------------------

/// What `item` (the whole stack) is worth: the value every price in the game comes from.
pub fn worth(item: &Item) -> u32 {
    balance()
        .unit_value(item)
        .saturating_mul(u32::from(item.count.max(1)))
}

/// A fair price between friends: less than the merchant asks, more than he pays `c`.
pub fn suggested(c: &Character, item: &Item) -> u32 {
    let m = &balance().market;
    let p = worth(item).saturating_mul(m.suggest_pct) / 100;
    let (lo, hi) = bounds(item);
    p.max(super::shop::sell_price_for(c, item).saturating_add(1))
        .clamp(lo, hi)
}

/// Lowest and highest price `item` may be put up for: a slip of the hand is caught, a gift for
/// a coin is fine.
pub fn bounds(item: &Item) -> (u32, u32) {
    let m = &balance().market;
    let hi = worth(item).saturating_mul(m.max_times_worth);
    (1, hi.clamp(m.max_price_floor, m.max_price))
}

/// How far the price buttons move: ones for small change, hundreds for dear things.
pub fn price_steps(item: &Item) -> [u32; 3] {
    match suggested_plain(item) {
        0..=60 => [1, 5, 20],
        61..=1500 => [1, 10, 100],
        _ => [10, 100, 1000],
    }
}

fn suggested_plain(item: &Item) -> u32 {
    worth(item).saturating_mul(balance().market.suggest_pct) / 100
}

// -- what may be sold ---------------------------------------------------------------------------

/// The active quest that needs most of `def` in the bag, and how many.
pub fn quest_need(c: &Character, def: DefId) -> Option<(String, u32)> {
    let cat = super::quests::quests();
    let mut most: Option<(String, u32)> = None;
    for (id, p) in &c.quests.active {
        let Some(q) = cat.quest(id) else { continue };
        let Some(step) = q.steps.get(p.step) else {
            continue;
        };
        for (i, o) in step.objectives.iter().enumerate() {
            let need = match o.kind {
                ObjKind::Collect { item } if item == def => o.count,
                ObjKind::Deliver { item, .. } if item == def => o
                    .count
                    .saturating_sub(p.counts.get(i).copied().unwrap_or(0)),
                _ => continue,
            };
            if need > most.as_ref().map_or(0, |m| m.1) {
                most = Some((q.name.clone(), need));
            }
        }
    }
    most
}

/// Whether `count` of the bag's stack `slot` may be put up: never bound things, and never what
/// an active quest still needs.
pub fn can_list(c: &Character, slot: usize, count: u16) -> Result<(), MarketError> {
    let it = c.bag.get(slot).ok_or(MarketError::NoItem)?;
    if balance().market.bound.contains(&it.def) {
        return Err(MarketError::Bound);
    }
    if let Some((quest, need)) = quest_need(c, it.def)
        && c.bag.count_of(it.def) < need + u32::from(count.clamp(1, it.count))
    {
        return Err(MarketError::Quest(quest, need));
    }
    let max = balance().market.max_listings;
    if c.coop.market.listings.len() >= max {
        return Err(MarketError::StallFull(max));
    }
    Ok(())
}

// -- the seller's stall ---------------------------------------------------------------------------

fn check_price(item: &Item, price: u32) -> Result<(), MarketError> {
    let (lo, hi) = bounds(item);
    if (lo..=hi).contains(&price) {
        Ok(())
    } else {
        Err(MarketError::Price(lo, hi))
    }
}

/// Puts `count` of the bag's stack `slot` up for `price` (all of them together) as listing
/// `id`. The caller saves, then tells everybody.
pub fn list(
    c: &mut Character,
    slot: usize,
    count: u16,
    price: u32,
    id: u64,
    now: u64,
) -> Result<Item, MarketError> {
    can_list(c, slot, count)?;
    let stack = c.bag.get(slot).ok_or(MarketError::NoItem)?;
    let mut item = stack.clone();
    item.count = count.clamp(1, stack.count);
    check_price(&item, price)?;
    if item.count == stack.count {
        c.bag.take(slot);
    } else if let Some(left) = c.bag.get_mut(slot) {
        left.count -= item.count;
    }
    c.coop.market.listings.push(Listing {
        id,
        item: item.clone(),
        price,
        since: now,
    });
    Ok(item)
}

/// Takes listing `id` back into the bag.
pub fn unlist(c: &mut Character, id: u64) -> Result<Item, MarketError> {
    let m = &mut c.coop.market;
    let i = m
        .listings
        .iter()
        .position(|l| l.id == id)
        .ok_or(MarketError::Gone)?;
    if !c.bag.can_fit(&m.listings[i].item) {
        return Err(MarketError::BagFull);
    }
    let l = m.listings.remove(i);
    let item = l.item.clone();
    if let Err(back) = c.bag.add(l.item) {
        m.parcels.push(back);
    }
    Ok(item)
}

/// Another price for listing `id`: a new listing `new_id` in its place, so that nobody who
/// saw the old price can buy for it.
pub fn reprice(c: &mut Character, id: u64, new_id: u64, price: u32) -> Result<(), MarketError> {
    let l = c
        .coop
        .market
        .listings
        .iter_mut()
        .find(|l| l.id == id)
        .ok_or(MarketError::Gone)?;
    check_price(&l.item, price)?;
    l.id = new_id;
    l.price = price;
    Ok(())
}

// -- buying ----------------------------------------------------------------------------------------

/// Room for `item` once everything already on its way has arrived.
fn has_room(c: &Character, item: &Item) -> bool {
    let mut bag = c.bag.clone();
    c.coop
        .market
        .parcels
        .iter()
        .chain(c.coop.market.buying.iter().map(|b| &b.item))
        .chain(std::iter::once(item))
        .all(|it| bag.add(it.clone()).is_ok())
}

/// Whether `c` could buy `g` now.
pub fn can_buy(c: &Character, g: &Good) -> Result<(), MarketError> {
    if c.coop.market.buying.iter().any(|b| b.listing == g.id) {
        return Err(MarketError::Asked);
    }
    if c.coins < g.price {
        return Err(MarketError::NotEnoughCoins(g.price));
    }
    if !has_room(c, &g.item) {
        return Err(MarketError::BagFull);
    }
    Ok(())
}

/// Puts the price of `g` aside. The caller saves, then sends the answer.
pub fn buy(
    c: &mut Character,
    g: &Good,
    seller_name: &str,
    nonce: u64,
    now: u64,
) -> Result<MarketMsg, MarketError> {
    can_buy(c, g)?;
    c.coins -= g.price;
    let b = Buying {
        nonce,
        seller: g.seller,
        seller_name: seller_name.to_owned(),
        listing: g.id,
        item: g.item.clone(),
        price: g.price,
        since: now,
    };
    let msg = buy_msg(&c.coop.market, &b);
    c.coop.market.buying.push(b);
    Ok(msg)
}

fn buy_msg(m: &MarketSave, b: &Buying) -> MarketMsg {
    MarketMsg::Buy {
        seller: b.seller,
        buyer: m.uid,
        listing: b.listing,
        price: b.price,
        nonce: b.nonce,
    }
}

/// Seller: somebody wants a listing. Returns the answer and, if it was sold just now, the
/// sale (save before answering).
pub fn on_buy(
    c: &mut Character,
    buyer: u64,
    buyer_name: &str,
    listing: u64,
    price: u32,
    nonce: u64,
    now: u64,
) -> (MarketMsg, Option<Sale>) {
    let m = &mut c.coop.market;
    if m.sales.iter().any(|s| s.buyer == buyer && s.nonce == nonce) {
        return (MarketMsg::Sold { buyer, nonce }, None);
    }
    let Some(i) = m
        .listings
        .iter()
        .position(|l| l.id == listing && l.price == price)
    else {
        return (MarketMsg::Refused { buyer, nonce }, None);
    };
    let l = m.listings.remove(i);
    let sale = Sale {
        nonce,
        buyer,
        buyer_name: buyer_name.to_owned(),
        item: l.item,
        price: l.price,
        when: now,
        settled: false,
    };
    m.sales.insert(0, sale.clone());
    m.unseen = m.unseen.saturating_add(1);
    m.trim();
    c.coins = c.coins.saturating_add(sale.price);
    (MarketMsg::Sold { buyer, nonce }, Some(sale))
}

/// Buyer: it is ours. Returns the purchase if this is news (save before answering `Got`; an
/// old one is answered too). What doesn't fit the bag waits as a parcel.
pub fn on_sold(c: &mut Character, nonce: u64, now: u64) -> Option<Buying> {
    let i = c.coop.market.buying.iter().position(|b| b.nonce == nonce)?;
    let b = c.coop.market.buying.remove(i);
    c.coop.market.parcels.push(b.item.clone());
    collect_parcels(c);
    super::shop::record_from_player(c, &b.item);
    let m = &mut c.coop.market;
    m.bought.insert(
        0,
        Bought {
            seller_name: b.seller_name.clone(),
            item: b.item.clone(),
            price: b.price,
            when: now,
        },
    );
    m.trim();
    Some(b)
}

/// Buyer: it wasn't to be had; the coins come back. `None`: old news.
pub fn on_refused(c: &mut Character, nonce: u64) -> Option<Buying> {
    let m = &mut c.coop.market;
    let i = m.buying.iter().position(|b| b.nonce == nonce)?;
    let b = m.buying.remove(i);
    c.coins = c.coins.saturating_add(b.price);
    Some(b)
}

/// Seller: the buyer has it. Returns whether that is news.
pub fn on_got(c: &mut Character, buyer: u64, nonce: u64) -> bool {
    let m = &mut c.coop.market;
    let Some(s) = m
        .sales
        .iter_mut()
        .find(|s| s.buyer == buyer && s.nonce == nonce && !s.settled)
    else {
        return false;
    };
    s.settled = true;
    m.trim();
    true
}

/// Everything still waiting for an answer: whom it is for (their id) and what to say (again).
pub fn resend(m: &MarketSave) -> Vec<(u64, MarketMsg)> {
    let sold = m.sales.iter().filter(|s| !s.settled).map(|s| {
        let msg = MarketMsg::Sold {
            buyer: s.buyer,
            nonce: s.nonce,
        };
        (s.buyer, msg)
    });
    m.buying
        .iter()
        .map(|b| (b.seller, buy_msg(m, b)))
        .chain(sold)
        .collect()
}

/// Moves parcels into the bag as far as they fit; returns those that did.
pub fn collect_parcels(c: &mut Character) -> Vec<Item> {
    let mut got = Vec::new();
    for it in std::mem::take(&mut c.coop.market.parcels) {
        if c.bag.can_fit(&it) && c.add_item(it.clone()).is_ok() {
            got.push(it);
        } else {
            c.coop.market.parcels.push(it);
        }
    }
    got
}

// -- what others offer -------------------------------------------------------------------------

/// Something another player offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Good {
    pub id: u64,
    /// The seller's own id.
    pub seller: u64,
    /// The seller's `PlayerId` in this world.
    pub from: u32,
    pub price: u32,
    pub item: Item,
}

/// Everybody's shelf in this world, by `PlayerId`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shelves {
    by: BTreeMap<u32, (u64, Vec<Good>)>,
}

impl Shelves {
    /// Someone's shelf (checked: what we don't know or can't be is left out). Returns whether
    /// they had nothing before and offer something now.
    pub fn set(&mut self, from: u32, seller: u64, goods: &[MarketGood]) -> bool {
        let goods: Vec<Good> = goods
            .iter()
            .take(MARKET_MAX_GOODS)
            .filter(|g| g.item.len() <= MAX_ITEM_JSON)
            .filter_map(|g| {
                let item: Item = serde_json::from_str(&g.item).ok()?;
                let stack = item.def()?.max_stack.max(1);
                (item.is_valid() && item.count <= stack && g.price > 0).then_some(Good {
                    id: g.id,
                    seller,
                    from,
                    price: g.price,
                    item,
                })
            })
            .collect();
        let had = self.by.get(&from).is_some_and(|(_, g)| !g.is_empty());
        let news = !had && !goods.is_empty();
        self.by.insert(from, (seller, goods));
        news
    }

    /// Only those `here` stay (someone left the world).
    pub fn retain(&mut self, here: impl Fn(u32) -> bool) -> bool {
        let n = self.by.len();
        self.by.retain(|id, _| here(*id));
        n != self.by.len()
    }

    pub fn clear(&mut self) {
        self.by.clear();
    }

    /// The character id of player `from` (0 = not heard yet).
    pub fn uid(&self, from: u32) -> u64 {
        self.by.get(&from).map_or(0, |(u, _)| *u)
    }

    /// The player with character id `uid`, if they are here.
    pub fn player(&self, uid: u64) -> Option<u32> {
        self.by
            .iter()
            .find(|(_, (u, _))| uid != 0 && *u == uid)
            .map(|(id, _)| *id)
    }

    pub fn goods(&self) -> impl Iterator<Item = &Good> {
        self.by.values().flat_map(|(_, g)| g)
    }

    pub fn good(&self, id: u64) -> Option<&Good> {
        self.goods().find(|g| g.id == id)
    }

    /// Something was sold or is gone: don't offer it until its seller's next word.
    pub fn remove(&mut self, id: u64) {
        for (_, g) in self.by.values_mut() {
            g.retain(|g| g.id != id);
        }
    }
}

// -- browsing --------------------------------------------------------------------------------------

/// Shelves of the market, in the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Weapon,
    Head,
    Body,
    Legs,
    Back,
    Trinket,
    Relic,
    Consumable,
    Lore,
    Material,
}

impl Kind {
    pub fn of(item: &Item) -> Option<Kind> {
        Some(match item.def()?.kind {
            ItemKind::Equip { slot, .. } => match slot {
                EquipSlot::Weapon => Kind::Weapon,
                EquipSlot::Head => Kind::Head,
                EquipSlot::Body => Kind::Body,
                EquipSlot::Legs => Kind::Legs,
                EquipSlot::Back => Kind::Back,
                EquipSlot::Trinket => Kind::Trinket,
            },
            ItemKind::Relic(_) => Kind::Relic,
            ItemKind::Potion(_) => Kind::Consumable,
            ItemKind::Lorestone(_) | ItemKind::Unlock(_) => Kind::Lore,
            ItemKind::Material => Kind::Material,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Weapon => "Weapons",
            Kind::Head => "Headgear",
            Kind::Body => "Body armour",
            Kind::Legs => "Leg armour",
            Kind::Back => "Capes",
            Kind::Trinket => "Trinkets",
            Kind::Relic => "Relics",
            Kind::Consumable => "Brews & food",
            Kind::Lore => "Lore",
            Kind::Material => "Materials",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Level {
    #[default]
    Any,
    /// Wearable (or usable) at the browser's Combat level.
    Mine,
    /// Gear of item levels `n * 10 + 1 ..= n * 10 + 10`.
    Band(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    #[default]
    Cheapest,
    Dearest,
    Level,
    Rarity,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Cheapest, Sort::Dearest, Sort::Level, Sort::Rarity];
}

/// The five things the browser is asked, in the order of their buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ask {
    Kind,
    Class,
    Rarity,
    Level,
    Sort,
}

impl Ask {
    pub const ALL: [Ask; 5] = [Ask::Kind, Ask::Class, Ask::Rarity, Ask::Level, Ask::Sort];
}

/// What the browser wants to see. The choices of [`Filter::cycle`] come from what is on
/// offer, so a new item kind or weapon class needs nothing here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Filter {
    pub kind: Option<Kind>,
    pub class: Option<WeaponClass>,
    /// This rarity or better.
    pub rarity: Option<Rarity>,
    pub level: Level,
    pub sort: Sort,
}

fn class_of(item: &Item) -> Option<WeaponClass> {
    item.def()?.weapon_class()
}

fn band_of(item: &Item) -> Option<u16> {
    item.def()?.equip_slot()?;
    Some((item.ilvl.max(1) - 1) / 10)
}

/// The next of `all` after `now`, round and round.
fn next<T: PartialEq + Copy>(all: &[T], now: T, back: bool) -> T {
    let n = all.len();
    let at = all.iter().position(|x| *x == now);
    match (at, back) {
        (None, _) => all[0],
        (Some(i), false) => all[(i + 1) % n],
        (Some(i), true) => all[(i + n - 1) % n],
    }
}

impl Filter {
    pub fn shows(&self, item: &Item, combat_level: u16) -> bool {
        self.kind.is_none_or(|k| Kind::of(item) == Some(k))
            && self.class.is_none_or(|k| class_of(item) == Some(k))
            && self.rarity.is_none_or(|r| item.rarity >= r)
            && match self.level {
                Level::Any => true,
                Level::Mine => usable(item, combat_level),
                Level::Band(b) => band_of(item) == Some(b),
            }
    }

    /// Anything but "everything"?
    pub fn narrows(&self) -> bool {
        *self
            != Filter {
                sort: self.sort,
                ..Filter::default()
            }
    }

    /// Moves one question on to its next answer among what `goods` have.
    pub fn cycle(&mut self, ask: Ask, goods: &[&Item], back: bool) {
        fn choices<T: Ord + Copy>(it: impl Iterator<Item = T>, now: Option<T>) -> Vec<Option<T>> {
            let set: std::collections::BTreeSet<T> = it.chain(now).collect();
            std::iter::once(None)
                .chain(set.into_iter().map(Some))
                .collect()
        }
        match ask {
            Ask::Kind => {
                let all = choices(goods.iter().filter_map(|i| Kind::of(i)), self.kind);
                self.kind = next(&all, self.kind, back);
                // A class of weapon and another kind would show nothing, ever.
                if self.kind != Some(Kind::Weapon) {
                    self.class = None;
                }
            }
            Ask::Class => {
                let have: Vec<WeaponClass> = goods.iter().filter_map(|i| class_of(i)).collect();
                let all: Vec<Option<WeaponClass>> = std::iter::once(None)
                    .chain(
                        WeaponClass::ALL
                            .into_iter()
                            .filter(|c| have.contains(c) || self.class == Some(*c))
                            .map(Some),
                    )
                    .collect();
                self.class = next(&all, self.class, back);
                if self.class.is_some() {
                    self.kind = Some(Kind::Weapon);
                }
            }
            Ask::Rarity => {
                let all = choices(
                    goods
                        .iter()
                        .map(|i| i.rarity)
                        .filter(|r| *r > Rarity::Common),
                    self.rarity,
                );
                self.rarity = next(&all, self.rarity, back);
            }
            Ask::Level => {
                let mut bands: Vec<Level> = goods
                    .iter()
                    .filter_map(|i| band_of(i))
                    .map(Level::Band)
                    .chain([Level::Any, Level::Mine, self.level])
                    .collect();
                bands.sort();
                bands.dedup();
                self.level = next(&bands, self.level, back);
            }
            Ask::Sort => self.sort = next(&Sort::ALL, self.sort, back),
        }
    }

    /// A button's text: the question and its answer.
    pub fn label(&self, ask: Ask) -> String {
        match ask {
            Ask::Kind => self.kind.map_or("All kinds", Kind::name).to_owned(),
            Ask::Class => self
                .class
                .map_or("Any weapon", WeaponClass::name)
                .to_owned(),
            Ask::Rarity => self.rarity.map_or("Any rarity".to_owned(), |r| {
                if r == Rarity::Legendary {
                    super::items::rarity_name(r).to_owned()
                } else {
                    format!("{}+", super::items::rarity_name(r))
                }
            }),
            Ask::Level => match self.level {
                Level::Any => "Any level".to_owned(),
                Level::Mine => "I can use".to_owned(),
                Level::Band(b) => format!("Lv {}-{}", b * 10 + 1, b * 10 + 10),
            },
            Ask::Sort => match self.sort {
                Sort::Cheapest => "Cheapest",
                Sort::Dearest => "Dearest",
                Sort::Level => "By level",
                Sort::Rarity => "By rarity",
            }
            .to_owned(),
        }
    }

    /// The goods to list, in order (ties: by price, then always the same way).
    pub fn view<'a>(
        &self,
        goods: impl Iterator<Item = &'a Good>,
        combat_level: u16,
    ) -> Vec<&'a Good> {
        let mut v: Vec<&Good> = goods
            .filter(|g| self.shows(&g.item, combat_level))
            .collect();
        v.sort_by(|a, b| {
            let by = match self.sort {
                Sort::Cheapest => std::cmp::Ordering::Equal,
                Sort::Dearest => b.price.cmp(&a.price),
                Sort::Level => b.item.ilvl.cmp(&a.item.ilvl),
                Sort::Rarity => b.item.rarity.cmp(&a.item.rarity),
            };
            by.then(a.price.cmp(&b.price)).then(a.id.cmp(&b.id))
        });
        v
    }
}

/// Whether a character of `combat_level` can wear or use `item`.
pub fn usable(item: &Item, combat_level: u16) -> bool {
    let relic_req = match item.def().map(|d| d.kind) {
        Some(ItemKind::Relic(n)) => super::kit::kit().relic_by_num(n).map_or(1, |r| r.min_level),
        _ => 1,
    };
    item.level_req().max(relic_req) <= combat_level
}

/// UI tour: two made-up shelves, with the longest names and highest prices there are.
pub fn tour_goods() -> (Vec<MarketGood>, Vec<MarketGood>) {
    let good = |id: u64, item: Item, price: u32| MarketGood {
        id,
        price,
        item: serde_json::to_string(&item).unwrap_or_default(),
    };
    let mut rng = super::loot::Rng::new(77);
    let mut gear: Vec<&super::items::ItemDef> = super::items::ITEM_DB
        .iter()
        .filter(|d| d.equip_slot().is_some() && !d.is_starter())
        .collect();
    gear.sort_by_key(|d| (std::cmp::Reverse(d.name.len()), d.id));
    let a = gear.iter().take(12).enumerate().map(|(i, d)| {
        let rarity = [
            Rarity::Uncommon,
            Rarity::Rare,
            Rarity::Epic,
            Rarity::Legendary,
        ][i % 4];
        let ilvl = 5 + 5 * i as u16;
        let it = Item {
            rarity,
            ilvl,
            affixes: super::items::roll_affixes(rarity, ilvl, |n| rng.below(n)),
            upgrades: (i % 3) as u8 * 5,
            ..Item::new(d.id, 1)
        };
        let price = if i == 0 { 500_000 } else { worth(&it) };
        good(100 + i as u64, it, price)
    });
    let a = a.collect();
    let b = super::items::ITEM_DB
        .iter()
        .filter(|d| d.stackable())
        .take(12)
        .enumerate()
        .map(|(i, d)| good(200 + i as u64, Item::new(d.id, d.max_stack), 7 + i as u32));
    (a, b.collect())
}

/// "just now", "12 min ago", "3 h ago", "2 days ago".
pub fn ago(when: u64, now: u64) -> String {
    match now.saturating_sub(when) {
        0..=59 => "just now".to_owned(),
        s @ 60..=3599 => format!("{} min ago", s / 60),
        s @ 3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".to_owned(),
        s => format!("{} days ago", s / 86_400),
    }
}

#[cfg(test)]
#[path = "market_tests.rs"]
mod tests;
