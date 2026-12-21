//! Per-character economy state saved inside the character file (save v3): the active title,
//! accepted bounties, the merchant buy-back list and today's purchases of rotating stock.
//! Account-wide things (stash, compendium, dye/look/title unlocks) live in `account.rs`.

use serde::{Deserialize, Serialize};

use super::bounties::ActiveBounty;
use super::character::Character;
use super::items::{DefId, Item};

/// One sold item the merchant still holds for the seller, with the coins paid for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoldItem {
    pub item: Item,
    pub price: u32,
    /// Haggling XP the sale paid (taken back if it's bought back).
    #[serde(default)]
    pub xp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CharEcon {
    /// Active title id (see `compendium::TITLES`); shown on the sheet and, later, nameplates.
    pub title: Option<String>,
    /// Most recent first.
    pub buyback: Vec<SoldItem>,
    /// Day of `shop_bought` (rotating stock resets daily).
    pub shop_day: u32,
    /// Indices of rotating-stock items already bought today.
    pub shop_bought: Vec<u8>,
    pub bounties: Vec<ActiveBounty>,
    /// Day of `bounties_claimed`.
    pub bounty_day: u32,
    /// Offer indices accepted (and so used up) today.
    pub bounties_taken: Vec<u8>,
    /// Haggling XP owed back (sales that were bought back): paid off by the next Haggling XP
    /// from trading, so selling and buying back trains nothing.
    pub haggle_debt: u32,
    /// Recent purchases from the merchant with the Haggling XP each one paid, most recent
    /// first (`shop::record_purchase`): selling one back owes that XP back and pays none, so
    /// buying and selling back trains nothing. Defaulted: older saves load with none.
    pub bought: Vec<Purchase>,
}

/// One purchase from the merchant still remembered (see [`CharEcon::bought`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Purchase {
    /// What was bought (`count` = how many of them are still unsold).
    pub item: Item,
    /// Haggling XP the purchase paid for the unsold ones.
    #[serde(default)]
    pub xp: u32,
}

impl Character {
    /// Display text of the active title, if any (for the sheet and nameplates).
    pub fn title_text(&self) -> Option<&'static str> {
        self.econ
            .title
            .as_deref()
            .and_then(super::compendium::title_name)
    }

    pub fn can_afford(&self, coins: u32, items: &[(DefId, u16)]) -> bool {
        self.coins >= coins
            && items
                .iter()
                .all(|(d, n)| self.bag.count_of(*d) >= u32::from(*n))
    }

    /// Removes `n` of item `def` from the bag (any stacks). Returns false (and removes nothing)
    /// if there aren't enough.
    pub fn remove_items(&mut self, def: DefId, n: u16) -> bool {
        if self.bag.count_of(def) < u32::from(n) {
            return false;
        }
        for _ in 0..n {
            if let Some(i) = self.bag.find(def) {
                self.bag.take_one(i);
            }
        }
        true
    }

    /// Pays coins + items if affordable (all or nothing).
    pub fn pay(&mut self, coins: u32, items: &[(DefId, u16)]) -> bool {
        if !self.can_afford(coins, items) {
            return false;
        }
        self.coins -= coins;
        for (d, n) in items {
            self.remove_items(*d, *n);
        }
        true
    }

    /// Whether every item fits into the bag together.
    pub fn can_fit_all(&self, items: &[Item]) -> bool {
        let mut bag = self.bag.clone();
        items.iter().all(|it| bag.add(it.clone()).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{CRAWLER_SHELL, RED_TONIC};

    #[test]
    fn pay_is_all_or_nothing() {
        let mut c = Character::new("Ada");
        c.coins = 50;
        c.add_item(Item::new(CRAWLER_SHELL, 3)).unwrap();
        assert!(!c.pay(10, &[(CRAWLER_SHELL, 4)]));
        assert_eq!((c.coins, c.bag.count_of(CRAWLER_SHELL)), (50, 3));
        assert!(c.pay(10, &[(CRAWLER_SHELL, 2), (RED_TONIC, 1)]));
        assert_eq!(c.coins, 40);
        assert_eq!(c.bag.count_of(CRAWLER_SHELL), 1);
        assert_eq!(c.bag.count_of(RED_TONIC), 2);
        assert!(!c.pay(41, &[]));
        assert!(c.can_fit_all(&[Item::new(101, 1), Item::new(RED_TONIC, 5)]));
    }
}
