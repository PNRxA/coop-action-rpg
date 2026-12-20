//! Character data model: item catalogue, inventory, equipment, stats, progression and the
//! client-side save file. The character belongs to the player and travels between worlds.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use coop_protocol::{Appearance, EquipSlot, ItemId, ItemInstance, Rarity, Slot, Stats};
use serde::{Deserialize, Serialize};

/// Static item definition (game content).
#[derive(Debug, Clone, Copy)]
pub struct ItemDef {
    pub id: ItemId,
    pub name: &'static str,
    pub slot: EquipSlot,
    pub base: Stats,
    /// Appearance part variant this item shows when equipped (overrides the cosmetic variant,
    /// keeps the player's chosen tint).
    pub visual: Option<(Slot, u16)>,
}

const fn stats(max_hp: i32, attack: i32, defense: i32, crit: i32, speed: i32) -> Stats {
    Stats {
        max_hp,
        attack,
        defense,
        crit,
        speed,
    }
}

/// Placeholder catalogue. Ids are stable (they are saved); append, never reorder.
pub const ITEMS: &[ItemDef] = &[
    ItemDef {
        id: ItemId(1),
        name: "Rusty Blade",
        slot: EquipSlot::Weapon,
        base: stats(0, 3, 0, 2, 0),
        visual: Some((Slot::Weapon, 1)),
    },
    ItemDef {
        id: ItemId(2),
        name: "Long Blade",
        slot: EquipSlot::Weapon,
        base: stats(0, 5, 0, 4, -2),
        visual: Some((Slot::Weapon, 2)),
    },
    ItemDef {
        id: ItemId(3),
        name: "Leaf Cap",
        slot: EquipSlot::Head,
        base: stats(4, 0, 1, 0, 0),
        visual: Some((Slot::Headgear, 1)),
    },
    ItemDef {
        id: ItemId(4),
        name: "Iron Helm",
        slot: EquipSlot::Head,
        base: stats(6, 0, 3, 0, -2),
        visual: Some((Slot::Headgear, 2)),
    },
    ItemDef {
        id: ItemId(5),
        name: "Padded Tunic",
        slot: EquipSlot::Body,
        base: stats(8, 0, 2, 0, 0),
        visual: Some((Slot::Top, 2)),
    },
    ItemDef {
        id: ItemId(6),
        name: "Traveller Trousers",
        slot: EquipSlot::Legs,
        base: stats(4, 0, 1, 0, 4),
        visual: Some((Slot::Bottom, 2)),
    },
    ItemDef {
        id: ItemId(7),
        name: "Wind Cape",
        slot: EquipSlot::Back,
        base: stats(0, 0, 0, 2, 8),
        visual: Some((Slot::Cape, 1)),
    },
    ItemDef {
        id: ItemId(8),
        name: "Lucky Charm",
        slot: EquipSlot::Trinket,
        base: stats(2, 1, 0, 6, 0),
        visual: None,
    },
];

pub fn item_def(id: ItemId) -> Option<&'static ItemDef> {
    ITEMS.iter().find(|d| d.id == id)
}

/// Final stats an item instance grants (base scaled by rarity and item level).
pub fn item_stats(item: &ItemInstance) -> Stats {
    let Some(def) = item_def(item.def) else {
        return Stats::default();
    };
    let level_pct = 100 + 10 * i32::from(item.level.saturating_sub(1));
    def.base
        .scaled(item.rarity.stat_percent())
        .scaled(level_pct)
}

/// Single-number ranking used for auto-equip suggestions.
pub fn item_power(item: &ItemInstance) -> i32 {
    let s = item_stats(item);
    s.max_hp + s.attack * 3 + s.defense * 2 + s.crit + s.speed / 2
}

pub fn item_display_name(item: &ItemInstance) -> String {
    let name = item_def(item.def).map_or("Unknown Item", |d| d.name);
    let prefix = match item.rarity {
        Rarity::Common => "",
        Rarity::Uncommon => "Fine ",
        Rarity::Rare => "Rare ",
        Rarity::Epic => "Epic ",
        Rarity::Legendary => "Legendary ",
    };
    format!("{prefix}{name} (Lv{})", item.level)
}

pub const INVENTORY_CAPACITY: usize = 40;
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    /// Cosmetic base look chosen in the creator.
    pub appearance: Appearance,
    pub level: u16,
    pub xp: u32,
    pub inventory: Vec<ItemInstance>,
    pub equipment: BTreeMap<EquipSlot, ItemInstance>,
}

impl Character {
    pub fn new(name: impl Into<String>) -> Self {
        let mut c = Self {
            name: name.into(),
            appearance: Appearance::default(),
            level: 1,
            xp: 0,
            inventory: Vec::new(),
            equipment: BTreeMap::new(),
        };
        c.equipment.insert(
            EquipSlot::Weapon,
            ItemInstance {
                def: ItemId(1),
                rarity: Rarity::Common,
                level: 1,
            },
        );
        c
    }

    /// Base stats from level alone.
    pub fn base_stats(&self) -> Stats {
        let l = i32::from(self.level);
        Stats {
            max_hp: 20 + 4 * (l - 1),
            attack: 5 + 2 * (l - 1),
            defense: l / 2,
            crit: 5,
            speed: 0,
        }
    }

    pub fn stats(&self) -> Stats {
        self.equipment
            .values()
            .fold(self.base_stats(), |acc, it| acc + item_stats(it))
    }

    /// Appearance as other players see it: cosmetic base with equipment visuals applied.
    pub fn effective_appearance(&self) -> Appearance {
        let mut a = self.appearance.clone();
        for item in self.equipment.values() {
            if let Some((slot, variant)) = item_def(item.def).and_then(|d| d.visual) {
                let tint = a.get(slot).map_or(coop_protocol::Rgba8::WHITE, |p| p.tint);
                a.set(slot, Some(coop_protocol::PartRef::new(variant, tint)));
            }
        }
        a
    }

    pub fn xp_to_next(level: u16) -> u32 {
        let l = u32::from(level);
        30 + l * l * 12
    }

    /// Adds XP; returns the number of levels gained.
    pub fn add_xp(&mut self, xp: u32) -> u16 {
        self.xp = self.xp.saturating_add(xp);
        let mut gained = 0;
        while self.xp >= Self::xp_to_next(self.level) && self.level < 999 {
            self.xp -= Self::xp_to_next(self.level);
            self.level += 1;
            gained += 1;
        }
        gained
    }

    /// Puts an item in the bag. Returns it back if the bag is full.
    pub fn add_item(&mut self, item: ItemInstance) -> Result<(), ItemInstance> {
        if self.inventory.len() >= INVENTORY_CAPACITY {
            return Err(item);
        }
        self.inventory.push(item);
        Ok(())
    }

    /// Equips the bag item at `index`, swapping any previously equipped item into the bag.
    pub fn equip(&mut self, index: usize) -> bool {
        if index >= self.inventory.len() {
            return false;
        }
        let item = self.inventory.remove(index);
        let Some(def) = item_def(item.def) else {
            self.inventory.insert(index, item);
            return false;
        };
        if let Some(old) = self.equipment.insert(def.slot, item) {
            self.inventory.push(old);
        }
        true
    }

    pub fn unequip(&mut self, slot: EquipSlot) -> bool {
        if self.inventory.len() >= INVENTORY_CAPACITY {
            return false;
        }
        match self.equipment.remove(&slot) {
            Some(it) => {
                self.inventory.push(it);
                true
            }
            None => false,
        }
    }

    /// Equips the bag item at `index` if it beats what is worn in its slot.
    pub fn equip_if_better(&mut self, index: usize) -> bool {
        let Some(item) = self.inventory.get(index) else {
            return false;
        };
        let Some(def) = item_def(item.def) else {
            return false;
        };
        let better = self
            .equipment
            .get(&def.slot)
            .is_none_or(|cur| item_power(item) > item_power(cur));
        better && self.equip(index)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&SaveFile {
            version: SAVE_VERSION,
            character: self.clone(),
        })
        .expect("character serialises")
    }

    pub fn from_json(s: &str) -> Result<Self, SaveError> {
        let save: SaveFile = serde_json::from_str(s)?;
        if save.version > SAVE_VERSION {
            return Err(SaveError::TooNew(save.version));
        }
        let mut c = save.character;
        c.appearance.sanitize();
        c.level = c.level.max(1);
        Ok(c)
    }

    /// Writes atomically (temp file + rename) so a crash can't corrupt the save.
    pub fn save_to(&self, path: &Path) -> Result<(), SaveError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load_from(path: &Path) -> Result<Self, SaveError> {
        Self::from_json(&std::fs::read_to_string(path)?)
    }
}

#[derive(Serialize, Deserialize)]
struct SaveFile {
    version: u32,
    character: Character,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("io: {0}")]
    Io(#[from] io::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("save version {0} is newer than this game supports")]
    TooNew(u32),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u16, rarity: Rarity, level: u16) -> ItemInstance {
        ItemInstance {
            def: ItemId(id),
            rarity,
            level,
        }
    }

    #[test]
    fn catalogue_ids_unique() {
        let mut ids: Vec<_> = ITEMS.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ITEMS.len());
    }

    #[test]
    fn equipment_adds_stats_and_visuals() {
        let mut c = Character::new("Ada");
        let before = c.stats();
        c.add_item(item(4, Rarity::Rare, 2)).unwrap();
        assert!(c.equip(0));
        let after = c.stats();
        assert!(after.defense > before.defense);
        assert!(after.max_hp > before.max_hp);
        assert_eq!(
            c.effective_appearance().get(Slot::Headgear).map(|p| p.id),
            Some(2)
        );
        // Cosmetic base untouched.
        assert!(c.appearance.get(Slot::Headgear).is_none());
    }

    #[test]
    fn equip_swaps_into_bag() {
        let mut c = Character::new("Ada");
        c.add_item(item(2, Rarity::Common, 1)).unwrap();
        assert!(c.equip(0));
        assert_eq!(c.inventory.len(), 1);
        assert_eq!(c.inventory[0].def, ItemId(1));
        assert!(c.unequip(EquipSlot::Weapon));
        assert_eq!(c.inventory.len(), 2);
    }

    #[test]
    fn equip_if_better_only_upgrades() {
        let mut c = Character::new("Ada");
        c.add_item(item(1, Rarity::Common, 1)).unwrap(); // same as starter
        assert!(!c.equip_if_better(0));
        c.add_item(item(1, Rarity::Epic, 3)).unwrap();
        assert!(c.equip_if_better(1));
    }

    #[test]
    fn levelling() {
        let mut c = Character::new("Ada");
        assert_eq!(c.add_xp(10), 0);
        let gained = c.add_xp(10_000);
        assert!(gained >= 3);
        assert!(c.xp < Character::xp_to_next(c.level));
        assert!(c.stats().attack > Character::new("x").stats().attack);
    }

    #[test]
    fn bag_capacity() {
        let mut c = Character::new("Ada");
        for _ in 0..INVENTORY_CAPACITY {
            c.add_item(item(8, Rarity::Common, 1)).unwrap();
        }
        assert!(c.add_item(item(8, Rarity::Common, 1)).is_err());
    }

    #[test]
    fn save_roundtrip_on_disk() {
        let mut c = Character::new("Ada");
        c.add_item(item(7, Rarity::Legendary, 5)).unwrap();
        c.add_xp(77);
        let dir = std::env::temp_dir().join(format!("coop-save-test-{}", std::process::id()));
        let path = dir.join("character.json");
        c.save_to(&path).unwrap();
        let back = Character::load_from(&path).unwrap();
        assert_eq!(back, c);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_future_saves() {
        let json = Character::new("x")
            .to_json()
            .replace("\"version\": 1", "\"version\": 999");
        assert!(matches!(
            Character::from_json(&json),
            Err(SaveError::TooNew(999))
        ));
    }
}
