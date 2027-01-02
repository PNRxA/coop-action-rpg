//! What this game believes of goods from outside: items and coins that another player or a
//! server says are ours now (docs/WORLD_STORE.md#what-a-client-accepts).
//!
//! The bounds come from the game's own data, with room to spare: whatever a drop, a chest, the
//! shop, the forge, a quest or the console can make is far inside. This protects a save from
//! numbers that would spoil it (or the arithmetic) for good. It does not ask how somebody came by
//! a thing.
//!
//! The same judge stands at the way out ([`super::custody::ask`], [`super::trade`]): what the
//! other side would not take never leaves the bag. Goods that come back from one's own journal
//! are not judged: they were ours.

use std::sync::OnceLock;

use coop_protocol::Goods;
use coop_protocol::store::MAX_ITEM_BYTES;

use super::balance::balance;
use super::items::{Item, affix_top};
use super::stats::Stat;

/// Most coins one delivery or one side of a trade carries. (The dearest thing at the market is
/// half a million, `coop_protocol::market::MAX_PRICE`.)
pub const MAX_COINS: u32 = coop_protocol::store::MAX_GOODS_COINS;

/// Twice what the game reaches, wherever it is about numbers.
const SLACK: u16 = 2;

/// The bounds for one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub ilvl: u16,
    pub upgrades: u8,
    /// Largest affix, by [`Stat::index`].
    pub affix: [i32; 6],
}

pub fn limits() -> &'static Limits {
    static L: OnceLock<Limits> = OnceLock::new();
    L.get_or_init(|| {
        let b = balance();
        // The highest level things are found, made or conjured at.
        let zones = b.zone_levels.values().copied().max().unwrap_or(1);
        let gear = super::items::ITEM_DB
            .iter()
            .chain(super::prof::prof().defs())
            .map(|d| d.made_at(1))
            .max()
            .unwrap_or(1);
        let top = [
            zones,
            gear,
            super::stats::MAX_LEVEL,
            super::sounding::LEVEL,
            super::trials::MAX_LEVEL,
            super::dev::content::MAX_ITEM_LEVEL,
        ]
        .into_iter()
        .max()
        .unwrap_or(1);
        // An elite's loot is two levels higher, a roll can add one, each upgrade adds one.
        let ilvl = (top + 3 + u16::from(b.upgrade.max)).saturating_mul(SLACK);
        Limits {
            ilvl,
            upgrades: b.upgrade.max.saturating_mul(SLACK as u8),
            affix: Stat::ALL.map(|s| affix_top(s, ilvl)),
        }
    })
}

/// Whether the game could have made `it`, and it is small enough to travel.
pub fn item(it: &Item) -> bool {
    let Some(def) = it.def() else {
        return false;
    };
    let l = limits();
    let gear = def.equip_slot().is_some();
    let mut seen = [false; 6];
    (1..=def.max_stack.max(1)).contains(&it.count)
        && (1..=l.ilvl).contains(&it.ilvl)
        && it.upgrades <= if gear { l.upgrades } else { 0 }
        // A chart has its picture, and nothing else has one.
        && it.chart.is_some() == (it.def == super::charts::CHART)
        && it.chart.as_ref().is_none_or(|c| c.sane())
        && (gear || it.affixes.is_empty())
        // (No stat is rolled twice, so there are never more than there are stats.)
        && it.affixes.iter().all(|a| {
            let i = a.stat.index();
            !std::mem::replace(&mut seen[i], true) && (1..=l.affix[i]).contains(&a.value)
        })
        && super::custody::pack(it).is_some_and(|j| j.len() <= MAX_ITEM_BYTES)
}

/// An item as it came over the wire, if there can be such a thing.
pub fn read(json: &str) -> Option<Item> {
    if json.len() > MAX_ITEM_BYTES {
        return None;
    }
    serde_json::from_str::<Item>(json).ok().filter(item)
}

/// The items of a parcel or an offer; `None` if anything about it can't be right. (Then nothing
/// of it is taken: half a parcel would be the other half lost.)
pub fn goods(g: &Goods) -> Option<Vec<Item>> {
    if !g.fits() || g.coins > MAX_COINS {
        return None;
    }
    g.items.iter().map(|j| read(j)).collect()
}

#[cfg(test)]
mod tests;
