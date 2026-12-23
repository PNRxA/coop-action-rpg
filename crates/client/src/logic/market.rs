//! The market and the friends' chest as a player's own machine judges them (docs/MARKET.md):
//! what may be put up and for how much, what others offer and how it is browsed. Pure; the
//! screens are `nodes/game/market.rs`, the rules about whose things are where are the server's
//! (`coop_server::store::market`), and goods travel by `logic/custody.rs`.

use coop_protocol::market::{MAX_LISTINGS_EACH, MAX_PRICE};
use coop_protocol::{EquipSlot, MarketListing, PublicId, Rarity};

use super::balance::balance;
use super::character::Character;
use super::items::{DefId, Item, ItemKind};
use super::quests::data::ObjKind;
use super::stats::WeaponClass;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketError {
    NoItem,
    /// Never for sale.
    Bound,
    /// Named gear is given, not sold.
    Named,
    /// Whoever gets it would refuse it (`logic/plausible.rs`).
    Strange,
    /// An active quest (its name) still needs this many of them.
    Quest(String, u32),
    /// The stall is full (its size).
    StallFull(usize),
    /// Outside the price bounds.
    Price(u32, u32),
    BagFull,
    /// Part of a stack needs a free slot to be counted out into.
    NoSlot,
    NotEnoughCoins(u32),
}

impl std::fmt::Display for MarketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MarketError::NoItem => write!(f, "nothing there"),
            MarketError::Bound => write!(f, "that stays with you"),
            MarketError::Named => write!(
                f,
                "named gear isn't for sale: trade it face to face, or leave it as a gift"
            ),
            MarketError::Strange => {
                write!(f, "no other game would take that, so it stays with you")
            }
            MarketError::Quest(q, n) => write!(f, "your quest \"{q}\" still needs {n}"),
            MarketError::StallFull(n) => write!(f, "your stall holds {n} at most"),
            MarketError::Price(a, b) => write!(f, "the price must be {a} to {b} coins"),
            MarketError::BagFull => write!(f, "your bag is full"),
            MarketError::NoSlot => write!(f, "a part of a stack needs a free slot in your bag"),
            MarketError::NotEnoughCoins(n) => write!(f, "need {n} coins"),
        }
    }
}

// -- prices -------------------------------------------------------------------------------------

/// What `item` (the whole stack) is worth: the value every price in the game comes from.
pub fn worth(item: &Item) -> u32 {
    // (Everyone gets a training weapon for nothing.)
    if item.def().is_some_and(super::items::ItemDef::is_starter) {
        return u32::from(item.count.max(1));
    }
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
    (1, hi.clamp(m.max_price_floor, MAX_PRICE))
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

/// Whether `count` of the bag's stack `slot` may leave for good (the market, the chest, a
/// gift): never bound things, and never what an active quest still needs.
pub fn can_part(c: &Character, slot: usize, count: u16) -> Result<(), MarketError> {
    let it = c.bag.get(slot).ok_or(MarketError::NoItem)?;
    if balance().market.bound.contains(&it.def) {
        return Err(MarketError::Bound);
    }
    if !super::plausible::item(it) {
        return Err(MarketError::Strange);
    }
    if let Some((quest, need)) = quest_need(c, it.def)
        && c.bag.count_of(it.def) < need + u32::from(count.clamp(1, it.count))
    {
        return Err(MarketError::Quest(quest, need));
    }
    Ok(())
}

/// [`can_part`], and there is a place on the stall (`listed`: how many are taken).
pub fn can_list(c: &Character, slot: usize, count: u16, listed: usize) -> Result<(), MarketError> {
    can_part(c, slot, count)?;
    let named = c
        .bag
        .get(slot)
        .is_some_and(|it| super::named::of(it.def).is_some());
    if named && !balance().market.named {
        return Err(MarketError::Named);
    }
    if listed >= MAX_LISTINGS_EACH {
        return Err(MarketError::StallFull(MAX_LISTINGS_EACH));
    }
    Ok(())
}

pub fn check_price(item: &Item, price: u32) -> Result<(), MarketError> {
    let (lo, hi) = bounds(item);
    if (lo..=hi).contains(&price) {
        Ok(())
    } else {
        Err(MarketError::Price(lo, hi))
    }
}

/// Counts `count` out of the bag's stack `slot` into a slot of their own, and returns that and
/// the item in it (the whole stack: where it is).
pub fn count_out(c: &mut Character, slot: usize, count: u16) -> Result<(usize, Item), MarketError> {
    let stack = c.bag.get(slot).cloned().ok_or(MarketError::NoItem)?;
    let count = count.clamp(1, stack.count);
    if count == stack.count {
        return Ok((slot, stack));
    }
    let free = (0..c.bag.len()).find(|i| c.bag.get(*i).is_none());
    let free = free.ok_or(MarketError::NoSlot)?;
    let part = Item {
        count,
        ..stack.clone()
    };
    if let Some(left) = c.bag.get_mut(slot) {
        left.count -= count;
    }
    let _ = c.bag.put_at(free, part.clone());
    Ok((free, part))
}

/// Whether `c` could buy `g` now (`coming`: what is on its way already).
pub fn can_buy(c: &Character, g: &Good, coming: &[Item]) -> Result<(), MarketError> {
    if c.coins < g.price {
        return Err(MarketError::NotEnoughCoins(g.price));
    }
    has_room(c, std::slice::from_ref(&g.item), coming)
}

/// Whether the bag holds `items` too once everything `coming` is there. (What the server hands
/// over is this character's; without room it would lie where nobody can reach it.)
pub fn has_room(c: &Character, items: &[Item], coming: &[Item]) -> Result<(), MarketError> {
    let mut bag = c.bag.clone();
    if coming
        .iter()
        .chain(items)
        .all(|it| bag.add(it.clone()).is_ok())
    {
        Ok(())
    } else {
        Err(MarketError::BagFull)
    }
}

/// How far the amount buttons move for coins.
pub fn coin_steps(purse: u32) -> [u32; 3] {
    match purse {
        0..=1000 => [1, 10, 100],
        1001..=20_000 => [10, 100, 1000],
        _ => [100, 1000, 10_000],
    }
}

/// Something from another player is in the bag now: its look is unlocked like any find's, and
/// selling it to the merchant teaches nothing (`shop::record_from_player`).
pub fn received(c: &mut Character, items: &[Item], from_other: bool) {
    for it in items {
        if let Some(look) = it.def().and_then(|d| d.visual) {
            c.owned_looks.insert(look);
        }
        if from_other {
            super::shop::record_from_player(c, it);
        }
    }
}

// -- what others offer -------------------------------------------------------------------------

/// Something on offer.
#[derive(Debug, Clone, PartialEq)]
pub struct Good {
    pub id: u64,
    pub price: u32,
    pub item: Item,
    pub seller: PublicId,
    pub seller_name: String,
    pub at: u64,
    pub until: u64,
}

impl Good {
    /// What we know and would take; anything else is nothing.
    pub fn of(l: &MarketListing) -> Option<Good> {
        super::plausible::read(&l.item).map(|item| Good {
            id: l.id,
            price: l.price,
            item,
            seller: l.seller,
            seller_name: l.seller_name.clone(),
            at: l.at,
            until: l.until,
        })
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

/// UI tour: made-up goods, with the longest names and highest prices there are.
pub fn tour_goods() -> Vec<Good> {
    let good = |id: u64, item: Item, price: u32, by: u64| Good {
        id,
        price,
        item,
        seller: PublicId(by),
        seller_name: ["Marzipan Tuppence", "Bea"][by as usize % 2].to_owned(),
        at: 0,
        until: 0,
    };
    let mut rng = super::loot::Rng::new(77);
    let mut gear: Vec<&super::items::ItemDef> = super::items::ITEM_DB
        .iter()
        .filter(|d| d.equip_slot().is_some() && !d.is_starter())
        .collect();
    gear.sort_by_key(|d| (std::cmp::Reverse(d.name.len()), d.id));
    let mut out = Vec::new();
    for (i, d) in gear.iter().take(12).enumerate() {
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
        let price = if i == 0 { MAX_PRICE } else { worth(&it) };
        out.push(good(100 + i as u64, it, price, 2));
    }
    let stacks = super::items::ITEM_DB.iter().filter(|d| d.stackable());
    for (i, d) in stacks.take(12).enumerate() {
        out.push(good(
            200 + i as u64,
            Item::new(d.id, d.max_stack),
            7 + i as u32,
            1,
        ));
    }
    out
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
