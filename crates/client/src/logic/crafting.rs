//! The hub forge: data-driven recipes (`crates/client/data/recipes.json`), item upgrades
//! (+1..+N, each raising the item level), affix rerolls and salvage. Costs come from
//! `balance.rs`.

use std::sync::OnceLock;

use coop_protocol::Rarity;
use serde::Deserialize;

use super::account::Account;
use super::balance::{Cost, balance};
use super::character::Character;
use super::cosmetics;
use super::items::{DefId, Item, item_def, roll_affix_excluding, roll_affixes};
use super::loot::Rng;

const RECIPES_JSON: &str = include_str!("../../data/recipes.json");

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct RecipeOut {
    /// A plain item (consumable/material) and how many.
    #[serde(default)]
    pub item: Option<DefId>,
    #[serde(default)]
    pub count: Option<u16>,
    /// A piece of gear made at the crafter's level with at least this rarity.
    #[serde(default)]
    pub gear: Option<DefId>,
    #[serde(default)]
    pub rarity: Option<Rarity>,
    /// An account-wide dye unlock.
    #[serde(default)]
    pub dye: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Recipe {
    pub id: String,
    pub cat: String,
    pub level: u16,
    pub coins: u32,
    #[serde(default)]
    pub coins_per_level: u32,
    #[serde(rename = "in")]
    pub inputs: Vec<(DefId, u16)>,
    pub out: RecipeOut,
}

pub fn recipes() -> &'static [Recipe] {
    static R: OnceLock<Vec<Recipe>> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str(RECIPES_JSON).expect("data/recipes.json is valid"))
}

pub fn recipe(id: &str) -> Option<&'static Recipe> {
    recipes().iter().find(|r| r.id == id)
}

/// What a craft produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Crafted {
    Item(Item),
    Dye(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    LevelTooLow(u16),
    Missing(Cost),
    BagFull,
    AlreadyOwned,
    CantUpgrade,
    CantReroll,
    CantSalvage,
    NoItem,
}

impl std::fmt::Display for ForgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ForgeError::LevelTooLow(l) => write!(f, "requires Anvilwork {l}"),
            ForgeError::Missing(_) => write!(f, "missing coins or materials"),
            ForgeError::BagFull => write!(f, "bag is full"),
            ForgeError::AlreadyOwned => write!(f, "already unlocked"),
            ForgeError::CantUpgrade => write!(f, "can't be upgraded further"),
            ForgeError::CantReroll => write!(f, "has no affixes to reroll"),
            ForgeError::CantSalvage => write!(f, "only gear can be salvaged"),
            ForgeError::NoItem => write!(f, "nothing there"),
        }
    }
}

impl Recipe {
    /// Display name (from the output).
    pub fn name(&self) -> String {
        if let Some(d) = &self.out.dye {
            return format!("{} dye", cosmetics::dye(d).map_or(d.as_str(), |d| d.name));
        }
        let def = self.out.item.or(self.out.gear).and_then(item_def);
        let name = def.map_or("?", |d| d.name);
        match self.out.count {
            Some(n) if n > 1 => format!("{name} x{n}"),
            _ => name.to_owned(),
        }
    }

    pub fn cost(&self, level: u16) -> Cost {
        Cost {
            coins: self.coins + self.coins_per_level * u32::from(level.saturating_sub(1)),
            items: self.inputs.clone(),
        }
    }

    /// The item this recipe makes for a crafter of `level` (gear rarity/affixes from `rng`).
    fn make(&self, level: u16, rng: &mut Rng) -> Option<Crafted> {
        if let Some(d) = &self.out.dye {
            return Some(Crafted::Dye(d.clone()));
        }
        if let Some(def) = self.out.gear {
            let d = item_def(def)?;
            let floor = self.out.rarity.unwrap_or(Rarity::Common);
            // Small chance to come out one tier better.
            let rarity = if rng.chance(12) {
                match floor {
                    Rarity::Common => Rarity::Uncommon,
                    Rarity::Uncommon => Rarity::Rare,
                    Rarity::Rare => Rarity::Epic,
                    r => r,
                }
            } else {
                floor
            };
            let ilvl = level.max(d.level_req).max(1);
            let affixes = roll_affixes(rarity, ilvl, |n| rng.below(n));
            return Some(Crafted::Item(Item {
                def,
                rarity,
                ilvl,
                affixes,
                count: 1,
                upgrades: 0,
            }));
        }
        let def = self.out.item?;
        item_def(def)?;
        Some(Crafted::Item(Item::new(def, self.out.count.unwrap_or(1))))
    }
}

/// Skill id of the forge (recipes need its level).
pub const FORGE_SKILL: &str = crate::logic::skills::xp::ids::ANVILWORK;

/// Coins after an Anvilwork discount (`pct`, capped).
fn discounted(coins: u32, pct: i32) -> u32 {
    coins * (100 - pct.clamp(0, 50) as u32) / 100
}

/// What crafting `r` costs `c` (Combat-level price, Anvilwork discount).
pub fn craft_cost(c: &Character, r: &Recipe) -> Cost {
    let mut cost = r.cost(c.combat_level());
    cost.coins = discounted(cost.coins, c.bonuses().craft_cost_pct);
    cost
}

/// What upgrading `item` costs `c` (Anvilwork discount on the coins).
pub fn upgrade_cost_for(c: &Character, item: &Item) -> Option<Cost> {
    let mut cost = balance().upgrade_cost(item)?;
    cost.coins = discounted(cost.coins, c.bonuses().upgrade_cost_pct);
    Some(cost)
}

/// What rerolling an affix of `item` costs `c`.
pub fn reroll_cost_for(c: &Character, item: &Item) -> Option<Cost> {
    let mut cost = balance().reroll_cost(item)?;
    cost.coins = discounted(cost.coins, c.bonuses().reroll_cost_pct);
    Some(cost)
}

/// What salvaging `item` gives `c` (Anvilwork: more of each yield).
pub fn salvage_yield_for(c: &Character, item: &Item) -> Option<Vec<(DefId, u16)>> {
    let pct = c.bonuses().salvage_bonus_pct.clamp(0, 200) as u32;
    Some(
        balance()
            .salvage_yield(item)?
            .into_iter()
            .map(|(d, n)| (d, ((u32::from(n) * (100 + pct) + 50) / 100).max(1) as u16))
            .collect(),
    )
}

/// Checks a recipe without changing anything.
pub fn can_craft(c: &Character, acct: &Account, r: &Recipe) -> Result<(), ForgeError> {
    if c.skill_level(FORGE_SKILL) < r.level {
        return Err(ForgeError::LevelTooLow(r.level));
    }
    if let Some(d) = &r.out.dye
        && acct.dyes.contains(d)
    {
        return Err(ForgeError::AlreadyOwned);
    }
    let cost = craft_cost(c, r);
    if !c.can_afford(cost.coins, &cost.items) {
        return Err(ForgeError::Missing(cost));
    }
    Ok(())
}

pub fn craft(
    c: &mut Character,
    acct: &mut Account,
    r: &Recipe,
    rng: &mut Rng,
) -> Result<Crafted, ForgeError> {
    can_craft(c, acct, r)?;
    let out = r.make(c.combat_level(), rng).ok_or(ForgeError::NoItem)?;
    let cost = craft_cost(c, r);
    // Inputs are consumed first, so a full bag can still take a brew that frees a stack.
    let before = c.clone();
    c.pay(cost.coins, &cost.items);
    match &out {
        Crafted::Item(it) => {
            if c.add_item(it.clone()).is_err() {
                *c = before;
                return Err(ForgeError::BagFull);
            }
            acct.compendium.see_item(it.def);
        }
        Crafted::Dye(d) => {
            acct.dyes.insert(d.clone());
        }
    }
    acct.compendium.crafts += 1;
    Ok(out)
}

/// Where the forge works on an item: bag slot or an equipped slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Bag(usize),
    Equipped(coop_protocol::EquipSlot),
}

pub fn target_item(c: &Character, t: Target) -> Option<&Item> {
    match t {
        Target::Bag(i) => c.bag.get(i),
        Target::Equipped(s) => c.equipment.get(&s),
    }
}

fn target_mut(c: &mut Character, t: Target) -> Option<&mut Item> {
    match t {
        Target::Bag(i) => c.bag.get_mut(i),
        Target::Equipped(s) => c.equipment.get_mut(&s),
    }
}

/// Upgrades an item by +1 (item level +1).
pub fn upgrade(c: &mut Character, t: Target) -> Result<u8, ForgeError> {
    let item = target_item(c, t).ok_or(ForgeError::NoItem)?;
    let cost = upgrade_cost_for(c, item).ok_or(ForgeError::CantUpgrade)?;
    if !c.pay(cost.coins, &cost.items) {
        return Err(ForgeError::Missing(cost));
    }
    let it = target_mut(c, t).ok_or(ForgeError::NoItem)?;
    it.upgrades += 1;
    it.ilvl += 1;
    Ok(it.upgrades)
}

/// Rerolls affix `which` of an item into a different stat (never one it already has).
pub fn reroll(c: &mut Character, t: Target, which: usize, rng: &mut Rng) -> Result<(), ForgeError> {
    let item = target_item(c, t).ok_or(ForgeError::NoItem)?;
    if which >= item.affixes.len() {
        return Err(ForgeError::CantReroll);
    }
    let cost = reroll_cost_for(c, item).ok_or(ForgeError::CantReroll)?;
    let exclude: Vec<_> = item.affixes.iter().map(|a| a.stat).collect();
    // The base ilvl the affixes were rolled at (upgrades don't scale affixes).
    let base_ilvl = item.ilvl.saturating_sub(u16::from(item.upgrades)).max(1);
    let new = roll_affix_excluding(item.rarity, base_ilvl, &exclude, |n| rng.below(n))
        .ok_or(ForgeError::CantReroll)?;
    if !c.pay(cost.coins, &cost.items) {
        return Err(ForgeError::Missing(cost));
    }
    let it = target_mut(c, t).ok_or(ForgeError::NoItem)?;
    it.affixes[which] = new;
    Ok(())
}

/// Salvages a bag item into materials.
pub fn salvage(c: &mut Character, acct: &mut Account, i: usize) -> Result<Vec<Item>, ForgeError> {
    let item = c.bag.get(i).ok_or(ForgeError::NoItem)?;
    let yields = salvage_yield_for(c, item).ok_or(ForgeError::CantSalvage)?;
    let out: Vec<Item> = yields.iter().map(|&(d, n)| Item::new(d, n)).collect();
    let before = c.clone();
    c.bag.take(i);
    for it in &out {
        if c.add_item(it.clone()).is_err() {
            *c = before;
            return Err(ForgeError::BagFull);
        }
        acct.compendium.see_item(it.def);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{
        COPPER_ORE, CRAWLER_SHELL, GLIMMER_DUST, MOSS_TUFT, RED_TONIC, RESONANT_EMBER,
        SCRAP_BUNDLE, SUNSTONE,
    };
    use crate::logic::stats::Stat;

    #[test]
    fn recipes_are_valid() {
        let mut ids = std::collections::BTreeSet::new();
        assert!(recipes().len() >= 20);
        for r in recipes() {
            assert!(ids.insert(r.id.clone()), "duplicate {}", r.id);
            let outs = [
                r.out.item.is_some(),
                r.out.gear.is_some(),
                r.out.dye.is_some(),
            ];
            assert_eq!(
                outs.iter().filter(|x| **x).count(),
                1,
                "{}: one output",
                r.id
            );
            if let Some(d) = r.out.item.or(r.out.gear) {
                assert!(item_def(d).is_some(), "{}", r.id);
            }
            if let Some(g) = r.out.gear {
                assert!(item_def(g).unwrap().equip_slot().is_some(), "{}", r.id);
            }
            if let Some(d) = &r.out.dye {
                assert_eq!(
                    cosmetics::dye(d).map(|d| d.source),
                    Some(cosmetics::DyeSource::Craft),
                    "{}",
                    r.id
                );
            }
            for (d, n) in &r.inputs {
                assert!(item_def(*d).is_some() && *n > 0, "{}", r.id);
            }
            assert!(!r.name().contains('?'), "{}", r.id);
        }
        // Every craftable dye has a recipe.
        for d in cosmetics::DYE_CATALOG
            .iter()
            .filter(|d| d.source == cosmetics::DyeSource::Craft)
        {
            assert!(recipes().iter().any(|r| r.out.dye.as_deref() == Some(d.id)));
        }
    }

    #[test]
    fn craft_consumes_and_produces() {
        let mut c = Character::new("Ada");
        let mut acct = Account::default();
        let mut rng = Rng::new(3);
        let tonic = recipe("red_tonic").unwrap();
        assert!(matches!(
            craft(&mut c, &mut acct, tonic, &mut rng),
            Err(ForgeError::Missing(_))
        ));
        c.coins = 100;
        c.add_item(Item::new(MOSS_TUFT, 2)).unwrap();
        let before = c.bag.count_of(RED_TONIC);
        craft(&mut c, &mut acct, tonic, &mut rng).unwrap();
        assert_eq!(c.bag.count_of(RED_TONIC), before + 2);
        assert_eq!(c.bag.count_of(MOSS_TUFT), 0);
        assert_eq!(c.coins, 96);
        assert_eq!(acct.compendium.crafts, 1);

        let blade = recipe("forge_shortblade").unwrap();
        c.add_item(Item::new(COPPER_ORE, 3)).unwrap();
        c.add_item(Item::new(CRAWLER_SHELL, 3)).unwrap();
        let Crafted::Item(it) = craft(&mut c, &mut acct, blade, &mut rng).unwrap() else {
            panic!("gear");
        };
        assert!(it.rarity >= Rarity::Uncommon && !it.affixes.is_empty());

        let dye = recipe("dye_ember_red").unwrap();
        c.add_item(Item::new(SUNSTONE, 2)).unwrap();
        c.add_item(Item::new(MOSS_TUFT, 4)).unwrap();
        assert_eq!(
            craft(&mut c, &mut acct, dye, &mut rng),
            Ok(Crafted::Dye("ember_red".into()))
        );
        assert!(acct.dyes.contains("ember_red"));
        assert_eq!(
            craft(&mut c, &mut acct, dye, &mut rng),
            Err(ForgeError::AlreadyOwned)
        );
        let scythe = recipe("forge_scythe").unwrap();
        assert_eq!(
            can_craft(&c, &acct, scythe),
            Err(ForgeError::LevelTooLow(9))
        );
        // Recipes follow Anvilwork, not combat.
        c.skills.xp.insert(
            FORGE_SKILL.into(),
            crate::logic::skills::skills().xp_for_level(9),
        );
        assert!(!matches!(
            can_craft(&c, &acct, scythe),
            Err(ForgeError::LevelTooLow(_))
        ));
    }

    #[test]
    fn anvilwork_makes_the_forge_cheaper() {
        let mut c = Character::new("Smith");
        let mut it = Item::new(101, 1);
        it.ilvl = 10;
        it.rarity = Rarity::Rare;
        let up = upgrade_cost_for(&c, &it).unwrap().coins;
        let salv: u32 = salvage_yield_for(&c, &it)
            .unwrap()
            .iter()
            .map(|(_, n)| u32::from(*n))
            .sum();
        c.skills.xp.insert(
            FORGE_SKILL.into(),
            crate::logic::skills::skills().xp_for_level(45),
        );
        c.skills.auto_spend(FORGE_SKILL);
        assert!(upgrade_cost_for(&c, &it).unwrap().coins < up);
        let more: u32 = salvage_yield_for(&c, &it)
            .unwrap()
            .iter()
            .map(|(_, n)| u32::from(*n))
            .sum();
        assert!(more > salv);
        let r = recipe("forge_shortblade").unwrap();
        assert!(craft_cost(&c, r).coins < r.cost(1).coins);
    }

    #[test]
    fn upgrade_raises_level_until_cap() {
        let mut c = Character::new("Ada");
        c.coins = 1_000_000;
        c.add_item(Item::new(COPPER_ORE, 99)).unwrap();
        c.add_item(Item::new(GLIMMER_DUST, 99)).unwrap();
        c.add_item(Item::new(crate::logic::items::IRON_ORE, 99))
            .unwrap();
        let t = Target::Equipped(coop_protocol::EquipSlot::Weapon);
        let atk = c.stats().get(Stat::Attack);
        assert_eq!(upgrade(&mut c, t), Ok(1));
        let w = target_item(&c, t).unwrap();
        assert_eq!((w.ilvl, w.upgrades), (2, 1));
        assert!(w.display_name().ends_with("+1"));
        for _ in 1..balance().upgrade.max {
            upgrade(&mut c, t).unwrap();
        }
        assert!(c.stats().get(Stat::Attack) > atk);
        assert_eq!(upgrade(&mut c, t), Err(ForgeError::CantUpgrade));
        c.coins = 0;
        let i = c.bag.find(RED_TONIC).unwrap();
        assert_eq!(
            upgrade(&mut c, Target::Bag(i)),
            Err(ForgeError::CantUpgrade)
        );
    }

    #[test]
    fn reroll_changes_one_affix() {
        let mut c = Character::new("Ada");
        let mut it = Item::new(102, 1);
        it.rarity = Rarity::Rare;
        it.ilvl = 4;
        it.affixes = roll_affixes(Rarity::Rare, 4, |n| n - 1);
        c.add_item(it.clone()).unwrap();
        let i = c.bag.find(102).unwrap();
        let mut rng = Rng::new(77);
        assert!(matches!(
            reroll(&mut c, Target::Bag(i), 0, &mut rng),
            Err(ForgeError::Missing(_))
        ));
        c.coins = 1_000;
        c.add_item(Item::new(RESONANT_EMBER, 5)).unwrap();
        reroll(&mut c, Target::Bag(i), 0, &mut rng).unwrap();
        let after = c.bag.get(i).unwrap();
        assert_ne!(after.affixes[0].stat, it.affixes[0].stat);
        assert_eq!(after.affixes[1], it.affixes[1]);
        let stats: std::collections::BTreeSet<_> = after.affixes.iter().map(|a| a.stat).collect();
        assert_eq!(stats.len(), after.affixes.len(), "still distinct stats");
        let plain = c.bag.find(RED_TONIC).unwrap();
        assert_eq!(
            reroll(&mut c, Target::Bag(plain), 0, &mut rng),
            Err(ForgeError::CantReroll)
        );
    }

    #[test]
    fn salvage_returns_materials() {
        let mut c = Character::new("Ada");
        let mut acct = Account::default();
        let mut it = Item::new(203, 1);
        it.rarity = Rarity::Epic;
        it.ilvl = 12;
        c.add_item(it).unwrap();
        let i = c.bag.find(203).unwrap();
        let got = salvage(&mut c, &mut acct, i).unwrap();
        assert!(c.bag.find(203).is_none());
        assert!(c.bag.count_of(SCRAP_BUNDLE) >= 2);
        assert!(c.bag.count_of(RESONANT_EMBER) >= 1);
        assert!(got.len() >= 3);
        let t = c.bag.find(RED_TONIC).unwrap();
        assert_eq!(salvage(&mut c, &mut acct, t), Err(ForgeError::CantSalvage));
    }
}
