//! Character data model: progression, bag, equipment, wardrobe, and the client-side save file.
//! The character belongs to the player and travels between worlds.
//!
//! Appearance is split from stats: the creator look (`appearance`) is the base, equipped items
//! show their part, and a per-slot wardrobe override can show any *owned* part (or hide the
//! slot) regardless of what is worn. Hair, face, skin and colours are free to change any time.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use coop_protocol::{Appearance, EquipSlot, PartRef, Rarity, Rgba8, Slot};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::econ::CharEcon;
use super::inventory::Inventory;
use super::items::{
    DefId, Item, ItemKind, PotionEffect, RED_TONIC, def_for_part, item_def, part_variants,
};
use super::stats::{
    Attribute, Attributes, CombatProfile, MAX_LEVEL, POINTS_PER_LEVEL, StatBlock, base_stats,
};

/// 3: economy update (`econ`: title, bounties, buy-back, shop purchases; item `upgrades`).
pub const SAVE_VERSION: u32 = 3;
/// Share of carried coins dropped on death, percent.
pub const DEATH_COIN_PCT: u32 = 10;

/// Appearance slots that are driven by equipment (and therefore by the wardrobe).
pub const GEAR_LOOK_SLOTS: [Slot; 5] = [
    Slot::Headgear,
    Slot::Top,
    Slot::Bottom,
    Slot::Cape,
    Slot::Weapon,
];

/// Wardrobe override for one gear appearance slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// Show nothing in this slot.
    Hidden,
    /// Show this owned part variant.
    Part(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipError {
    NoItem,
    NotEquippable,
    LevelTooLow(u16),
    BagFull,
}

impl std::fmt::Display for EquipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EquipError::NoItem => write!(f, "nothing there"),
            EquipError::NotEquippable => write!(f, "can't equip that"),
            EquipError::LevelTooLow(l) => write!(f, "requires level {l}"),
            EquipError::BagFull => write!(f, "bag is full"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Character {
    pub name: String,
    /// Base look chosen in the creator (also the "under-layer" when a gear slot is empty).
    pub appearance: Appearance,
    pub level: u16,
    pub xp: u32,
    pub attributes: Attributes,
    /// Unspent attribute points.
    pub points: u16,
    pub coins: u32,
    pub bag: Inventory,
    pub equipment: BTreeMap<EquipSlot, Item>,
    /// Per-slot cosmetic override.
    pub wardrobe: BTreeMap<Slot, Look>,
    /// Gear parts unlocked for the wardrobe (by owning an item that shows them).
    pub owned_looks: BTreeSet<(Slot, u16)>,
    /// Per-slot dye that also applies to gear/wardrobe parts.
    pub dyes: BTreeMap<Slot, Rgba8>,
    /// Economy state: title, bounties, buy-back list, today's shop purchases (save v3).
    pub econ: CharEcon,
    /// Bosses this character has defeated (`enemies.json` kind keys). Added within save v3:
    /// older saves load with none; older games ignore it.
    pub bosses_defeated: BTreeSet<String>,
}

impl Default for Character {
    fn default() -> Self {
        Self::new("Wanderer")
    }
}

impl Character {
    /// Records a boss kill; returns true the first time (first-kill reward).
    pub fn record_boss_defeat(&mut self, boss: &str) -> bool {
        self.bosses_defeated.insert(boss.to_owned())
    }

    pub fn new(name: impl Into<String>) -> Self {
        let mut c = Self {
            name: name.into(),
            appearance: Appearance::default(),
            level: 1,
            xp: 0,
            attributes: Attributes::default(),
            points: 0,
            coins: 0,
            bag: Inventory::default(),
            equipment: BTreeMap::new(),
            wardrobe: BTreeMap::new(),
            owned_looks: BTreeSet::new(),
            dyes: BTreeMap::new(),
            econ: CharEcon::default(),
            bosses_defeated: BTreeSet::new(),
        };
        for def in [101, 301, 401] {
            let it = Item::new(def, 1);
            c.unlock_look(&it);
            if let Some(slot) = it.def().and_then(|d| d.equip_slot()) {
                c.equipment.insert(slot, it);
            }
        }
        let _ = c.bag.add(Item::new(RED_TONIC, 3));
        // Starting appearance parts are always owned.
        for slot in GEAR_LOOK_SLOTS {
            if let Some(p) = c.appearance.get(slot) {
                c.owned_looks.insert((slot, p.id));
            }
        }
        c
    }

    // -- stats ----------------------------------------------------------------------------------

    pub fn stats(&self) -> StatBlock {
        self.equipment
            .values()
            .fold(base_stats(self.level, &self.attributes), |acc, it| {
                acc + it.stats()
            })
    }

    pub fn combat(&self) -> CombatProfile {
        let class = self
            .equipment
            .get(&EquipSlot::Weapon)
            .and_then(|w| w.def())
            .and_then(|d| d.weapon_class());
        CombatProfile::new(&self.stats(), class)
    }

    // -- progression ----------------------------------------------------------------------------

    pub fn xp_to_next(level: u16) -> u32 {
        super::balance::balance().xp_to_next(level)
    }

    /// Adds XP; returns the number of levels gained. Each level grants attribute points.
    pub fn add_xp(&mut self, xp: u32) -> u16 {
        if self.level >= MAX_LEVEL {
            return 0;
        }
        self.xp = self.xp.saturating_add(xp);
        let mut gained = 0;
        while self.level < MAX_LEVEL && self.xp >= Self::xp_to_next(self.level) {
            self.xp -= Self::xp_to_next(self.level);
            self.level += 1;
            gained += 1;
        }
        if self.level >= MAX_LEVEL {
            self.xp = 0;
        }
        self.points += gained * POINTS_PER_LEVEL;
        gained
    }

    pub fn spend_point(&mut self, a: Attribute) -> bool {
        if self.points == 0 {
            return false;
        }
        self.points -= 1;
        *self.attributes.get_mut(a) += 1;
        true
    }

    /// Free respec: all spent points come back.
    pub fn reset_points(&mut self) {
        self.points += self.attributes.total();
        self.attributes = Attributes::default();
    }

    /// Coins lost on death (the caller drops them in the world to be picked up again).
    pub fn apply_death_penalty(&mut self) -> u32 {
        let lost = (self.coins * DEATH_COIN_PCT).div_ceil(100).min(self.coins);
        self.coins -= lost;
        lost
    }

    // -- items ----------------------------------------------------------------------------------

    fn unlock_look(&mut self, item: &Item) {
        if let Some(v) = item.def().and_then(|d| d.visual) {
            self.owned_looks.insert(v);
        }
    }

    /// Picks up an item into the bag; unlocks its look for the wardrobe.
    pub fn add_item(&mut self, item: Item) -> Result<(), Item> {
        let look = item.clone();
        self.bag.add(item)?;
        self.unlock_look(&look);
        Ok(())
    }

    pub fn can_equip(&self, item: &Item) -> Result<EquipSlot, EquipError> {
        let def = item.def().ok_or(EquipError::NoItem)?;
        let slot = def.equip_slot().ok_or(EquipError::NotEquippable)?;
        if self.level < def.level_req {
            return Err(EquipError::LevelTooLow(def.level_req));
        }
        Ok(slot)
    }

    /// Equips the bag item at `index`; the previously worn item takes its bag slot.
    pub fn equip(&mut self, index: usize) -> Result<EquipSlot, EquipError> {
        let item = self.bag.get(index).ok_or(EquipError::NoItem)?;
        let slot = self.can_equip(item)?;
        let item = self.bag.take(index).ok_or(EquipError::NoItem)?;
        self.unlock_look(&item);
        if let Some(old) = self.equipment.insert(slot, item) {
            // The slot we just emptied is free, so this cannot fail.
            let _ = self.bag.put_at(index, old);
        }
        Ok(slot)
    }

    pub fn unequip(&mut self, slot: EquipSlot) -> Result<(), EquipError> {
        let item = self.equipment.get(&slot).ok_or(EquipError::NoItem)?;
        if !self.bag.can_fit(item) {
            return Err(EquipError::BagFull);
        }
        let item = self.equipment.remove(&slot).ok_or(EquipError::NoItem)?;
        self.bag.add(item).map_err(|_| EquipError::BagFull)
    }

    /// Consumes one potion from bag slot `index`, returning its effect.
    pub fn use_item(&mut self, index: usize) -> Option<PotionEffect> {
        let effect = match self.bag.get(index)?.def()?.kind {
            ItemKind::Potion(e) => e,
            _ => return None,
        };
        self.bag.take_one(index);
        Some(effect)
    }

    /// Bag slot of the potion the quick-use key drinks: the smallest healing potion.
    pub fn quick_potion_slot(&self) -> Option<usize> {
        self.bag
            .iter()
            .filter_map(|(i, it)| match it.def()?.kind {
                ItemKind::Potion(PotionEffect::Heal(p)) => Some((p, i)),
                _ => None,
            })
            .min()
            .map(|(_, i)| i)
    }

    pub fn healing_potions(&self) -> u32 {
        self.bag
            .iter()
            .filter(|(_, it)| {
                it.def()
                    .is_some_and(|d| matches!(d.kind, ItemKind::Potion(PotionEffect::Heal(_))))
            })
            .map(|(_, it)| u32::from(it.count))
            .sum()
    }

    // -- appearance -----------------------------------------------------------------------------

    pub fn owns_look(&self, slot: Slot, variant: u16) -> bool {
        !GEAR_LOOK_SLOTS.contains(&slot) || self.owned_looks.contains(&(slot, variant))
    }

    /// Variants the wardrobe/creator may pick for `slot` (gear slots: owned only).
    pub fn look_options(&self, slot: Slot, available: u16) -> Vec<u16> {
        let n = available.max(part_variants(slot));
        (1..=n).filter(|v| self.owns_look(slot, *v)).collect()
    }

    pub fn set_look(&mut self, slot: Slot, look: Option<Look>) -> bool {
        match look {
            Some(Look::Part(v)) if !self.owns_look(slot, v) => false,
            Some(l) if GEAR_LOOK_SLOTS.contains(&slot) => {
                self.wardrobe.insert(slot, l);
                true
            }
            Some(_) => false,
            None => {
                self.wardrobe.remove(&slot);
                true
            }
        }
    }

    /// Appearance as other players see it: base look, then equipped items, then wardrobe.
    pub fn effective_appearance(&self) -> Appearance {
        let mut a = self.appearance.clone();
        for item in self.equipment.values() {
            if let Some((slot, variant)) = item.def().and_then(|d| d.visual) {
                a.set(slot, Some(PartRef::new(variant, self.tint(slot))));
            }
        }
        for (&slot, &look) in &self.wardrobe {
            match look {
                Look::Hidden => a.set(slot, None),
                Look::Part(v) => a.set(slot, Some(PartRef::new(v, self.tint(slot)))),
            }
        }
        a
    }

    /// Dye of `slot` (explicit dye, else the base part's tint).
    pub fn tint(&self, slot: Slot) -> Rgba8 {
        self.dyes
            .get(&slot)
            .copied()
            .unwrap_or_else(|| tint_of(&self.appearance, slot))
    }

    /// Sets the dye of `slot`; applies to whatever part ends up shown there.
    pub fn set_tint(&mut self, slot: Slot, tint: Rgba8) {
        if let Some(mut p) = self.appearance.get(slot) {
            p.tint = tint;
            self.appearance.set(slot, Some(p));
        }
        self.dyes.insert(slot, tint);
    }

    // -- save -----------------------------------------------------------------------------------

    /// Restores invariants after loading (unknown items dropped, ranges clamped).
    pub fn sanitize(&mut self) {
        self.appearance.sanitize();
        self.level = self.level.clamp(1, MAX_LEVEL);
        self.equipment
            .retain(|slot, it| it.def().and_then(|d| d.equip_slot()) == Some(*slot));
        self.wardrobe
            .retain(|slot, _| GEAR_LOOK_SLOTS.contains(slot));
        let items: Vec<Item> = self
            .equipment
            .values()
            .cloned()
            .chain(self.bag.iter().map(|(_, i)| i.clone()))
            .collect();
        for it in &items {
            self.unlock_look(it);
        }
        for slot in GEAR_LOOK_SLOTS {
            if let Some(p) = self.appearance.get(slot) {
                self.owned_looks.insert((slot, p.id));
            }
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&SaveFile {
            version: SAVE_VERSION,
            character: self.clone(),
        })
        .expect("character serialises")
    }

    pub fn from_json(s: &str) -> Result<Self, SaveError> {
        let v: Value = serde_json::from_str(s)?;
        let version = v.get("version").and_then(Value::as_u64).unwrap_or(1) as u32;
        if version > SAVE_VERSION {
            return Err(SaveError::TooNew(version));
        }
        let ch = v.get("character").cloned().unwrap_or(Value::Null);
        let mut c = match version {
            0 | 1 => migrate_v1(ch)?,
            // v2 -> v3 only added fields (`econ`, item `upgrades`), which default.
            _ => serde_json::from_value(ch)?,
        };
        c.sanitize();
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

fn tint_of(base: &Appearance, slot: Slot) -> Rgba8 {
    base.get(slot).map_or(Rgba8::WHITE, |p| p.tint)
}

#[derive(Serialize)]
struct SaveFile {
    version: u32,
    character: Character,
}

/// Version-1 saves: `inventory` was a list of `{def, rarity, level}` with an 8-item placeholder
/// catalogue, and `equipment` mapped slots to the same shape.
fn migrate_v1(v: Value) -> Result<Character, SaveError> {
    #[derive(Deserialize)]
    struct OldItem {
        def: u16,
        #[serde(default)]
        rarity: Rarity,
        #[serde(default)]
        level: u16,
    }
    #[derive(Deserialize)]
    struct Old {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        appearance: Option<Appearance>,
        #[serde(default)]
        level: Option<u16>,
        #[serde(default)]
        xp: u32,
        #[serde(default)]
        inventory: Vec<OldItem>,
        #[serde(default)]
        equipment: BTreeMap<EquipSlot, OldItem>,
    }
    fn convert(o: &OldItem) -> Option<Item> {
        // Old placeholder ids -> new catalogue.
        let def: DefId = match o.def {
            1 => 101,
            2 => 102,
            3 => 201,
            4 => 204,
            5 => 302,
            6 => 402,
            7 => 501,
            8 => 601,
            _ => return None,
        };
        item_def(def)?;
        let mut it = Item::new(def, 1);
        it.rarity = o.rarity.min(Rarity::Epic);
        it.ilvl = o.level.max(1);
        Some(it)
    }
    let old: Old = serde_json::from_value(v)?;
    let mut c = Character::new(old.name.unwrap_or_else(|| "Wanderer".to_owned()));
    if let Some(a) = old.appearance {
        c.appearance = a;
    }
    c.level = old.level.unwrap_or(1).max(1);
    c.xp = old.xp;
    c.points = (c.level - 1) * POINTS_PER_LEVEL;
    c.equipment.clear();
    for (slot, o) in &old.equipment {
        if let Some(it) =
            convert(o).filter(|it| it.def().and_then(|d| d.equip_slot()) == Some(*slot))
        {
            c.equipment.insert(*slot, it);
        }
    }
    for o in &old.inventory {
        if let Some(it) = convert(o) {
            let _ = c.bag.add(it);
        }
    }
    Ok(c)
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

/// Exposed so the UI can show which item would show a given part.
pub fn item_for_look(slot: Slot, variant: u16) -> Option<&'static str> {
    def_for_part(slot, variant).map(|d| d.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{EMBER_ELIXIR, HEARTY_DRAUGHT};
    use crate::logic::stats::Stat;

    #[test]
    fn starter_kit() {
        let c = Character::new("Ada");
        assert_eq!(c.equipment.len(), 3);
        assert!(c.combat().weapon.reach >= 1.0);
        assert_eq!(c.healing_potions(), 3);
        assert!(c.owns_look(Slot::Weapon, 1));
        assert!(!c.owns_look(Slot::Headgear, 5));
        assert!(c.owns_look(Slot::Hair, 9), "hair is always free");
    }

    #[test]
    fn equip_swaps_and_respects_level() {
        let mut c = Character::new("Ada");
        let before = c.stats();
        c.add_item(Item::new(204, 1)).unwrap(); // Riveted Helm, level 4
        let idx = c.bag.find(204).unwrap();
        assert_eq!(c.equip(idx), Err(EquipError::LevelTooLow(4)));
        c.add_xp(10_000);
        assert_eq!(c.equip(idx), Ok(EquipSlot::Head));
        assert!(c.stats().get(Stat::Defence) > before.get(Stat::Defence));
        assert_eq!(
            c.effective_appearance().get(Slot::Headgear).map(|p| p.id),
            Some(4)
        );
        // Swap: equip another weapon, old one lands in the same bag slot.
        c.add_item(Item::new(105, 1)).unwrap();
        let w = c.bag.find(105).unwrap();
        c.equip(w).unwrap();
        assert_eq!(c.bag.get(w).unwrap().def, 101);
        assert!(c.unequip(EquipSlot::Head).is_ok());
        assert!(!c.equipment.contains_key(&EquipSlot::Head));
        assert_eq!(
            c.equip(c.bag.find(RED_TONIC).unwrap()),
            Err(EquipError::NotEquippable)
        );
    }

    #[test]
    fn levelling_grants_points() {
        let mut c = Character::new("Ada");
        assert_eq!(c.add_xp(10), 0);
        let gained = c.add_xp(10_000);
        assert!(gained >= 3);
        assert_eq!(c.points, gained * POINTS_PER_LEVEL);
        assert!(c.xp < Character::xp_to_next(c.level));
        let atk = c.stats().get(Stat::Attack);
        assert!(c.spend_point(Attribute::Might));
        assert_eq!(c.stats().get(Stat::Attack), atk + 2);
        c.reset_points();
        assert_eq!(c.points, gained * POINTS_PER_LEVEL);
        assert_eq!(c.attributes.total(), 0);
        let mut capped = Character::new("x");
        capped.add_xp(u32::MAX);
        assert_eq!(capped.level, MAX_LEVEL);
    }

    #[test]
    fn potions_and_death() {
        let mut c = Character::new("Ada");
        c.add_item(Item::new(HEARTY_DRAUGHT, 1)).unwrap();
        c.add_item(Item::new(EMBER_ELIXIR, 1)).unwrap();
        let q = c.quick_potion_slot().unwrap();
        assert_eq!(c.bag.get(q).unwrap().def, RED_TONIC, "smallest heal first");
        assert_eq!(c.use_item(q), Some(PotionEffect::Heal(35)));
        assert_eq!(c.healing_potions(), 3);
        let e = c.bag.find(EMBER_ELIXIR).unwrap();
        assert!(matches!(c.use_item(e), Some(PotionEffect::Fury { .. })));
        assert!(c.use_item(0).is_none() || c.bag.get(0).is_some());
        c.coins = 95;
        assert_eq!(c.apply_death_penalty(), 10);
        assert_eq!(c.coins, 85);
        c.coins = 0;
        assert_eq!(c.apply_death_penalty(), 0);
    }

    #[test]
    fn wardrobe_overrides_gear() {
        let mut c = Character::new("Ada");
        assert!(
            !c.set_look(Slot::Headgear, Some(Look::Part(3))),
            "not owned"
        );
        c.add_item(Item::new(203, 1)).unwrap();
        assert!(c.set_look(Slot::Headgear, Some(Look::Part(3))));
        assert_eq!(c.effective_appearance().get(Slot::Headgear).unwrap().id, 3);
        // Hide the weapon even though one is equipped.
        assert!(c.set_look(Slot::Weapon, Some(Look::Hidden)));
        assert!(c.effective_appearance().get(Slot::Weapon).is_none());
        assert!(c.set_look(Slot::Weapon, None));
        assert!(c.effective_appearance().get(Slot::Weapon).is_some());
        // Hair is not a wardrobe slot (changed directly on the base look).
        assert!(!c.set_look(Slot::Hair, Some(Look::Part(2))));
        let tint = Rgba8::rgb(1, 2, 3);
        c.set_tint(Slot::Cape, tint);
        assert_eq!(c.tint(Slot::Cape), tint);
        c.add_item(Item::new(501, 1)).unwrap();
        c.set_look(Slot::Cape, Some(Look::Part(1)));
        assert_eq!(c.effective_appearance().get(Slot::Cape).unwrap().tint, tint);
        assert_eq!(c.look_options(Slot::Headgear, 3), vec![3]);
        assert_eq!(c.look_options(Slot::Hair, 4).len(), 10);
    }

    #[test]
    fn save_roundtrip_on_disk() {
        let mut c = Character::new("Ada");
        let mut it = Item::new(207, 1);
        it.rarity = Rarity::Epic;
        it.affixes.push(crate::logic::items::Affix {
            stat: Stat::Crit,
            value: 5,
        });
        c.add_item(it).unwrap();
        c.add_xp(77);
        c.coins = 42;
        c.set_look(Slot::Weapon, Some(Look::Hidden));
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
            .replace("\"version\": 3", "\"version\": 999");
        assert!(matches!(
            Character::from_json(&json),
            Err(SaveError::TooNew(999))
        ));
    }

    #[test]
    fn migrates_v1_saves() {
        let v1 = r#"{
          "version": 1,
          "character": {
            "name": "Old Timer",
            "appearance": {"skin": {"r":1,"g":2,"b":3,"a":255},
              "parts": [["Body", {"id":1,"tint":{"r":255,"g":255,"b":255,"a":255}}]]},
            "level": 4, "xp": 12,
            "inventory": [{"def": 4, "rarity": "Legendary", "level": 3}, {"def": 99, "rarity": "Common", "level": 1}],
            "equipment": {"Weapon": {"def": 2, "rarity": "Rare", "level": 2}}
          }
        }"#;
        let c = Character::from_json(v1).unwrap();
        assert_eq!(c.name, "Old Timer");
        assert_eq!(c.level, 4);
        assert_eq!(c.points, 9);
        assert_eq!(c.equipment[&EquipSlot::Weapon].def, 102);
        assert_eq!(c.equipment[&EquipSlot::Weapon].rarity, Rarity::Rare);
        let helm = c.bag.find(204).expect("helm migrated");
        assert_eq!(c.bag.get(helm).unwrap().rarity, Rarity::Epic);
        assert!(c.appearance.get(Slot::Face).is_some(), "sanitised");
        assert!(c.owns_look(Slot::Headgear, 4));
    }

    #[test]
    fn migrates_v2_saves() {
        // A save written by the pre-economy game (version 2).
        let v2 = r#"{"version": 2, "character": {"name": "Veteran", "level": 7, "xp": 5,
            "coins": 321, "bag": [{"def": 951, "count": 4}, null, {"def": 102, "rarity": "Rare",
            "ilvl": 6, "affixes": [{"stat": "Crit", "value": 3}]}],
            "equipment": {"Weapon": {"def": 101}}, "owned_looks": [["Headgear", 2]]}}"#;
        let c = Character::from_json(v2).unwrap();
        assert_eq!((c.name.as_str(), c.level, c.coins), ("Veteran", 7, 321));
        assert_eq!(c.bag.count_of(951), 4);
        assert_eq!(c.bag.get(2).unwrap().upgrades, 0);
        assert!(c.econ.title.is_none() && c.econ.bounties.is_empty());
        assert!(c.owns_look(Slot::Headgear, 2));
        // Saving writes the current version, which loads back identically.
        let json = c.to_json();
        assert!(json.contains("\"version\": 3"));
        assert_eq!(Character::from_json(&json).unwrap(), c);
    }

    #[test]
    fn tolerant_of_missing_and_unknown_fields() {
        let json = r#"{"version":2,"character":{"name":"Min","future_field":true,
            "equipment":{"Head":{"def":101}}, "bag":[{"def":951,"count":5}]}}"#;
        let c = Character::from_json(json).unwrap();
        assert_eq!(c.name, "Min");
        assert!(c.equipment.is_empty(), "weapon in head slot dropped");
        assert_eq!(c.bag.count_of(951), 5);
        assert_eq!(c.level, 1);
    }

    #[test]
    fn boss_defeats_persist_and_old_saves_have_none() {
        let mut c = Character::new("Vel");
        assert!(c.record_boss_defeat("colossus"));
        assert!(!c.record_boss_defeat("colossus"), "first kill only once");
        let back = Character::from_json(&c.to_json()).unwrap();
        assert!(back.bosses_defeated.contains("colossus"));
        let old = r#"{"version":3,"character":{"name":"Old"}}"#;
        assert!(
            Character::from_json(old)
                .unwrap()
                .bosses_defeated
                .is_empty()
        );
    }
}
