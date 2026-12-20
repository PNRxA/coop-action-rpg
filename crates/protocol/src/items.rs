//! Item, equipment and stat data types.
//!
//! These are shared so that other players can (later) inspect gear, and so that character
//! saves use the same types as the wire. Item *definitions* (names, base stats, visuals) are
//! game content and live in the client crate; here an item is just a definition id plus
//! per-instance rolls.

use std::ops::{Add, AddAssign};

use serde::{Deserialize, Serialize};

/// Id of an item definition in the client-side item catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(pub u16);

/// Where an item is worn. Several map onto appearance [`crate::Slot`]s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EquipSlot {
    Weapon,
    Head,
    Body,
    Legs,
    Back,
    Trinket,
}

impl EquipSlot {
    pub const ALL: [EquipSlot; 6] = [
        EquipSlot::Weapon,
        EquipSlot::Head,
        EquipSlot::Body,
        EquipSlot::Legs,
        EquipSlot::Back,
        EquipSlot::Trinket,
    ];
}

/// Loot rarity tier; scales rolled stats.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    /// Stat multiplier in percent.
    pub const fn stat_percent(self) -> i32 {
        match self {
            Rarity::Common => 100,
            Rarity::Uncommon => 120,
            Rarity::Rare => 145,
            Rarity::Epic => 175,
            Rarity::Legendary => 210,
        }
    }
}

/// Additive character statistics. Equipment contributes `Stats`; the character total is a sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stats {
    pub max_hp: i32,
    pub attack: i32,
    pub defense: i32,
    /// Critical hit chance, percent.
    pub crit: i32,
    /// Move speed bonus, percent.
    pub speed: i32,
}

impl Stats {
    /// Scales every stat by `percent / 100` (rounding toward zero).
    pub fn scaled(self, percent: i32) -> Self {
        let s = |v: i32| v * percent / 100;
        Self {
            max_hp: s(self.max_hp),
            attack: s(self.attack),
            defense: s(self.defense),
            crit: s(self.crit),
            speed: s(self.speed),
        }
    }
}

impl Add for Stats {
    type Output = Stats;
    fn add(self, o: Stats) -> Stats {
        Stats {
            max_hp: self.max_hp + o.max_hp,
            attack: self.attack + o.attack,
            defense: self.defense + o.defense,
            crit: self.crit + o.crit,
            speed: self.speed + o.speed,
        }
    }
}

impl AddAssign for Stats {
    fn add_assign(&mut self, o: Stats) {
        *self = *self + o;
    }
}

/// A concrete item a character owns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub def: ItemId,
    pub rarity: Rarity,
    /// Item level; scales base stats together with rarity.
    pub level: u16,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_add_and_scale() {
        let a = Stats {
            max_hp: 10,
            attack: 4,
            ..Default::default()
        };
        let b = Stats {
            attack: 1,
            defense: 2,
            ..Default::default()
        };
        let mut c = a + b;
        assert_eq!(c.attack, 5);
        c += b;
        assert_eq!(c.defense, 4);
        assert_eq!(a.scaled(150).max_hp, 15);
    }

    #[test]
    fn rarity_orders_by_power() {
        assert!(Rarity::Legendary > Rarity::Common);
        assert!(Rarity::Epic.stat_percent() > Rarity::Rare.stat_percent());
    }
}
