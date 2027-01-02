//! Economy and progression tunables, loaded from `crates/client/data/balance.json` (compiled
//! in, so tests, the game and exported builds all use the same numbers). Everything that
//! decides a price, a cost, a drop rate or the XP curve reads from here; the balance simulation
//! (`logic/balance_sim.rs`) asserts the resulting curves stay within sane bounds.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use coop_protocol::Rarity;
use serde::Deserialize;

use super::items::{DefId, GLIMMER_DUST, Item, ItemKind, RESONANT_EMBER, SCRAP_BUNDLE};

const BALANCE_JSON: &str = include_str!("../../data/balance.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Prices {
    pub gear_base: u32,
    pub gear_per_level: u32,
    pub rarity_pct: [u32; 5],
    pub upgrade_value_pct: u32,
    pub sell_pct: u32,
    /// The merchant buys raw and refined goods (materials) at this share of their value
    /// (gear and consumables: `sell_pct`). Defaults to `sell_pct`.
    #[serde(default)]
    pub goods_sell_pct: Option<u32>,
    pub buyback_slots: usize,
    pub consumables: BTreeMap<String, u32>,
    pub materials: BTreeMap<String, u32>,
    pub material_default: u32,
    pub consumable_per_level_pct: u32,
    /// The merchant never pays more for something than this share of the cheapest way the
    /// seller could get one from him (buying it, or making it from his goods at the best
    /// yield): no buy-and-sell or craft-and-sell loop mints coins, however good the Haggling.
    #[serde(default = "default_resale_cap_pct")]
    pub resale_cap_pct: u32,
}

fn default_resale_cap_pct() -> u32 {
    50
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShopCfg {
    pub gear_slots: usize,
    pub rarity_bonus_per_mille: u32,
    pub level_offsets: Vec<i32>,
    pub staples: Vec<DefId>,
    pub markup_pct: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpgradeCfg {
    pub max: u8,
    pub coins_base: u32,
    pub coins_per_ilvl: u32,
    pub step_pct: u32,
    /// `[min ilvl, ore def]`, ascending.
    pub ore_tiers: Vec<(u16, DefId)>,
    pub ore_base: u16,
    pub ore_every: u8,
    pub dust_from: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RerollCfg {
    pub coins_base: u32,
    pub coins_per_ilvl: u32,
    pub embers_by_rarity: [u16; 5],
}

#[derive(Debug, Clone, Deserialize)]
pub struct SalvageCfg {
    pub scrap_base: u16,
    pub scrap_per_levels: u16,
    pub embers_by_rarity: [u16; 5],
    pub ore_by_rarity: [u16; 5],
}

#[derive(Debug, Clone, Deserialize)]
pub struct BountyCfg {
    pub offers_per_day: usize,
    pub max_active: usize,
    pub kill_kinds: Vec<String>,
    pub kill_count: (u32, u32),
    pub collect: Vec<DefId>,
    pub collect_count: (u32, u32),
    pub chest_count: (u32, u32),
    pub reward_coins_base: u32,
    pub reward_coins_per_level: u32,
    /// [from level, coins per level above it]: the last levels before the cap stand for all the
    /// zones beyond it (51-66), whose kills pay far more.
    pub reward_coins_late: (u16, u32),
    pub reward_xp_pct: u32,
    pub reward_material_count: (u16, u16),
    /// Professions: gathering / crafting notices (skill ids and counts).
    #[serde(default)]
    pub gather_skills: Vec<String>,
    #[serde(default = "default_gather_count")]
    pub gather_count: (u32, u32),
    #[serde(default)]
    pub craft_skills: Vec<String>,
    #[serde(default = "default_craft_count")]
    pub craft_count: (u32, u32),
}

fn default_gather_count() -> (u32, u32) {
    (6, 14)
}

fn default_craft_count() -> (u32, u32) {
    (3, 6)
}

/// The market between players (`logic/market.rs`).
#[derive(Debug, Clone, Deserialize)]
pub struct MarketCfg {
    /// Suggested price, percent of what the item is worth.
    pub suggest_pct: u32,
    /// Highest price: this many times its worth, but at least `max_price_floor` (and at most
    /// what the server takes, `coop_protocol::market::MAX_PRICE`).
    pub max_times_worth: u32,
    pub max_price_floor: u32,
    /// Items that can't be put up at all.
    #[serde(default)]
    pub bound: Vec<DefId>,
    /// Whether named gear may be put up (it can always be traded, given and left in the chest).
    #[serde(default)]
    pub named: bool,
}

/// One weighted material table.
#[derive(Debug, Clone, Deserialize)]
pub struct DropTable {
    pub chance_pct: u32,
    pub count: (u16, u16),
    /// `[def, weight]`.
    pub table: Vec<(DefId, u32)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LootCfg {
    /// Keyed by enemy kind id from `godot/assets/enemies/enemies.json`.
    pub kinds: BTreeMap<String, DropTable>,
    /// Keyed by zone biome (`ruins`, `crystal`).
    pub biomes: BTreeMap<String, DropTable>,
    pub gems: Vec<DefId>,
    pub gem_per_mille_base: u32,
    pub gem_per_mille_per_level: u32,
}

/// Targets the balance simulation checks against (see `balance_sim.rs`).
#[derive(Debug, Clone, Deserialize)]
pub struct SimCfg {
    pub uncommon_price_clears: (f64, f64),
    pub tonic_price_kills: (f64, f64),
    pub full_upgrade_clears: (f64, f64),
    pub bounty_reward_clears: (f64, f64),
    /// Seconds to kill an average enemy of the zone at matched Combat level with typical trees,
    /// abilities and relics; with basic swings only; an elite; the boss solo.
    pub ttk_seconds: (f64, f64),
    pub ttk_basic_seconds: (f64, f64),
    pub elite_ttk_seconds: (f64, f64),
    pub boss_seconds: (f64, f64),
    /// How much abilities + relics may multiply basic-swing DPS (min, max).
    pub kit_dps_mult: (f64, f64),
    /// Enemy attacks a typical character of the zone's level survives from full HP.
    pub hits_to_die: (f64, f64),
    /// Seconds between kills that aren't fighting (walking, looting).
    pub kill_overhead_seconds: f64,
    /// Hours of steady play to a weapon skill at the max level.
    pub weapon_50_hours: (f64, f64),
    pub max_hours_to_combat_10: f64,
    /// Capped sources (running, acrobatics, near allies) alone take at least this long to max a
    /// skill.
    pub min_idle_hours: f64,
    /// Professions: hours of steady gathering to 50 in a gathering skill.
    #[serde(default = "default_gather_hours")]
    pub gather_50_hours: (f64, f64),
    /// Seconds between harvests that aren't the skill check (walking to the next node, picking
    /// up).
    #[serde(default = "default_gather_travel")]
    pub gather_travel_seconds: f64,
    /// Coins per hour from selling what you gather, divided by coins per hour from fighting at
    /// the same level (min, max).
    #[serde(default = "default_gold_ratio")]
    pub gather_gold_ratio: (f64, f64),
    /// With the best consumables (meal, coating) a typical fight is at least this long.
    #[serde(default = "default_buffed_ttk")]
    pub buffed_ttk_min_seconds: f64,
    /// Most consumables may multiply DPS.
    #[serde(default = "default_buff_mult")]
    pub buff_dps_mult_max: f64,
}

fn default_gather_hours() -> (f64, f64) {
    (15.0, 25.0)
}

fn default_gather_travel() -> f64 {
    7.0
}

fn default_gold_ratio() -> (f64, f64) {
    (0.4, 1.6)
}

fn default_buffed_ttk() -> f64 {
    1.5
}

fn default_buff_mult() -> f64 {
    1.45
}

#[derive(Debug, Clone, Deserialize)]
pub struct Balance {
    pub kill_xp_per_zone_level_pct: u32,
    /// XP multiplier (percent) for elite enemies.
    pub elite_xp_pct: u32,
    /// (`crates/sim/data/zone_levels.json`: the foes' levels are the simulation's.)
    #[serde(skip, default = "coop_sim::balance::zone_levels")]
    pub zone_levels: &'static BTreeMap<String, u16>,
    pub prices: Prices,
    pub shop: ShopCfg,
    pub upgrade: UpgradeCfg,
    pub reroll: RerollCfg,
    pub salvage: SalvageCfg,
    pub bounties: BountyCfg,
    pub market: MarketCfg,
    pub loot: LootCfg,
    pub sim: SimCfg,
}

/// Coins plus items (`def`, count) to pay for something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cost {
    pub coins: u32,
    pub items: Vec<(DefId, u16)>,
}

impl Cost {
    pub fn coins(coins: u32) -> Self {
        Self {
            coins,
            items: Vec::new(),
        }
    }
}

/// The acts' bosses and where each is fought.
pub const ARENAS: [(&str, &str); 6] = [
    ("colossus", "shardcrown_arena"),
    ("kilnwraith", "wraith_arena"),
    ("soughmother", "sough_arena"),
    ("falselight", "false_harbour"),
    ("counterpoise", "great_balance"),
    ("caretaker", "last_shutter"),
];

/// Where the boss of kind `key` is fought (one that a hall remembers: in that hall).
pub fn arena(key: &str) -> &'static str {
    let def = super::enemy_ai::catalog().by_name(key);
    let key = def.map_or(key, |d| d.counts_as());
    let at = ARENAS.iter().find(|(k, _)| *k == key);
    at.unwrap_or_else(|| panic!("{key} has no arena")).1
}

/// The compiled-in balance data (parsed once).
pub fn balance() -> &'static Balance {
    static B: OnceLock<Balance> = OnceLock::new();
    B.get_or_init(|| serde_json::from_str(BALANCE_JSON).expect("data/balance.json is valid"))
}

/// `pct` percent of `v`, never past the end of the numbers: `v` may come from an item in a save
/// that no forge ever made, or from another player's message.
pub(crate) fn percent(v: u32, pct: u32) -> u32 {
    (u64::from(v) * u64::from(pct) / 100).min(u64::from(u32::MAX)) as u32
}

pub(crate) fn rarity_index(r: Rarity) -> usize {
    match r {
        Rarity::Common => 0,
        Rarity::Uncommon => 1,
        Rarity::Rare => 2,
        Rarity::Epic => 3,
        Rarity::Legendary => 4,
    }
}

impl Balance {
    /// Level of a zone (drives kill XP and loot level). Unknown zones are level 1.
    pub fn zone_level(&self, zone: &str) -> u16 {
        coop_sim::balance::zone_level(zone)
    }

    /// Kill XP for an enemy worth `base` XP, killed in a zone of `zone_level`.
    pub fn kill_xp(&self, base: u32, zone_level: u16) -> u32 {
        let l = u32::from(zone_level.max(1)) - 1;
        percent(base, 100 + self.kill_xp_per_zone_level_pct * l)
    }

    /// [`Self::kill_xp`], multiplied for elite enemies.
    pub fn kill_xp_for(&self, base: u32, zone_level: u16, elite: bool) -> u32 {
        let xp = self.kill_xp(base, zone_level);
        if elite {
            percent(xp, self.elite_xp_pct)
        } else {
            xp
        }
    }

    /// Worth of one piece of gear (before shop markup / sell share).
    pub fn gear_value(&self, ilvl: u16, rarity: Rarity) -> u32 {
        let p = &self.prices;
        let plain = p.gear_base + p.gear_per_level * u32::from(ilvl.max(1));
        percent(plain, p.rarity_pct[rarity_index(rarity)])
    }

    /// Price of a consumable bought by a character of `level`.
    pub fn consumable_price(&self, def: DefId, level: u16) -> u32 {
        let base = self
            .prices
            .consumables
            .get(&def.to_string())
            .copied()
            .or_else(|| super::prof::prof().value(def))
            .unwrap_or(10);
        base * (100 + self.prices.consumable_per_level_pct * u32::from(level.max(1) - 1)) / 100
    }

    pub fn material_value(&self, def: DefId) -> u32 {
        self.prices
            .materials
            .get(&def.to_string())
            .copied()
            .or_else(|| super::prof::prof().value(def))
            .unwrap_or(self.prices.material_default)
    }

    /// Worth of one unit of `item` (sell prices are a share of this).
    pub fn unit_value(&self, item: &Item) -> u32 {
        let Some(def) = item.def() else {
            return 0;
        };
        match def.kind {
            ItemKind::Equip { .. } => {
                let up = 100 + self.prices.upgrade_value_pct * u32::from(item.upgrades);
                percent(self.gear_value(item.ilvl, item.rarity), up)
            }
            ItemKind::Potion(_) => self.consumable_price(def.id, 1),
            // Movement unlocks are priced like materials (`prices.materials`).
            ItemKind::Material | ItemKind::Unlock(_) => self.material_value(def.id),
            ItemKind::Chart => super::charts::value(def.id),
            ItemKind::Relic(_) | ItemKind::Lorestone(_) => {
                super::kit::kit_item_value(def.id).unwrap_or(1)
            }
        }
    }

    /// Coins the merchant pays for the whole stack.
    pub fn sell_price(&self, item: &Item) -> u32 {
        let pct = match item.def().map(|d| d.kind) {
            Some(ItemKind::Material) => self.prices.goods_sell_pct.unwrap_or(self.prices.sell_pct),
            _ => self.prices.sell_pct,
        };
        // (Everyone gets a training weapon for nothing: no coins in it, at any upgrade.)
        if item.def().is_some_and(super::items::ItemDef::is_starter) {
            return u32::from(item.count.max(1));
        }
        let each = percent(self.unit_value(item), pct).max(1);
        each.saturating_mul(u32::from(item.count.max(1)))
    }

    /// Shop price of one unit of `item` for a buyer of `level`.
    pub fn buy_price(&self, item: &Item, level: u16) -> u32 {
        let Some(def) = item.def() else {
            return 0;
        };
        match def.kind {
            ItemKind::Potion(_) => self.consumable_price(def.id, level),
            // Kit items the merchant stocks carry their own price in data.
            ItemKind::Relic(_) | ItemKind::Lorestone(_) if kit_shop_price(def.id).is_some() => {
                kit_shop_price(def.id).unwrap_or(1)
            }
            _ => percent(self.unit_value(item), self.shop.markup_pct).max(1),
        }
    }

    /// Ore used to upgrade an item of `ilvl`.
    pub fn tier_ore(&self, ilvl: u16) -> DefId {
        self.upgrade
            .ore_tiers
            .iter()
            .rev()
            .find(|(min, _)| ilvl >= *min)
            .or(self.upgrade.ore_tiers.first())
            .map_or(super::items::COPPER_ORE, |(_, d)| *d)
    }

    /// Cost of the next forge upgrade (+1), or `None` if `item` can't be upgraded further.
    pub fn upgrade_cost(&self, item: &Item) -> Option<Cost> {
        let u = &self.upgrade;
        item.def()?.equip_slot()?;
        if item.upgrades >= u.max {
            return None;
        }
        let n = u32::from(item.upgrades);
        let mut coins = u.coins_base + u.coins_per_ilvl * u32::from(item.ilvl);
        for _ in 0..n {
            coins = percent(coins, u.step_pct);
        }
        let mut items = vec![(
            self.tier_ore(item.ilvl),
            u.ore_base + u16::from(item.upgrades / u.ore_every.max(1)),
        )];
        if item.upgrades >= u.dust_from {
            items.push((GLIMMER_DUST, u16::from(item.upgrades - u.dust_from) + 1));
        }
        Some(Cost { coins, items })
    }

    /// Cost to reroll one affix, or `None` if the item has no affixes.
    pub fn reroll_cost(&self, item: &Item) -> Option<Cost> {
        item.def()?.equip_slot()?;
        if item.affixes.is_empty() {
            return None;
        }
        let r = &self.reroll;
        let embers = r.embers_by_rarity[rarity_index(item.rarity)];
        let mut cost = Cost::coins(r.coins_base + r.coins_per_ilvl * u32::from(item.ilvl));
        if embers > 0 {
            cost.items.push((RESONANT_EMBER, embers));
        }
        Some(cost)
    }

    /// Materials returned for salvaging a piece of gear (`None` for non-gear).
    pub fn salvage_yield(&self, item: &Item) -> Option<Vec<(DefId, u16)>> {
        item.def()?.equip_slot()?;
        let s = &self.salvage;
        if item.def()?.is_starter() {
            return Some(vec![(SCRAP_BUNDLE, 1)]);
        }
        let ri = rarity_index(item.rarity);
        let mut out = vec![(
            SCRAP_BUNDLE,
            s.scrap_base + item.ilvl / s.scrap_per_levels.max(1) + u16::from(item.upgrades / 2),
        )];
        if s.ore_by_rarity[ri] > 0 {
            out.push((self.tier_ore(item.ilvl), s.ore_by_rarity[ri]));
        }
        if s.embers_by_rarity[ri] > 0 {
            out.push((RESONANT_EMBER, s.embers_by_rarity[ri]));
        }
        Some(out)
    }

    /// Bounty reward for a character of Combat level `level`: (coins, skill xp: a share of
    /// the skill curve's step at that level).
    pub fn bounty_reward(&self, level: u16) -> (u32, u32) {
        let b = &self.bounties;
        (
            b.reward_coins_base
                + b.reward_coins_per_level * u32::from(level)
                + b.reward_coins_late.1 * u32::from(level.saturating_sub(b.reward_coins_late.0)),
            super::skills::skills().xp_to_next(level) * b.reward_xp_pct / 100,
        )
    }

    /// Gem chance per kill (per mille) in a zone of `zone_level`.
    pub fn gem_per_mille(&self, zone_level: u16) -> u32 {
        self.loot.gem_per_mille_base + self.loot.gem_per_mille_per_level * u32::from(zone_level)
    }
}

/// Merchant price of a relic / Lorestone that `relics.json` / `abilities.json` put on sale.
pub fn kit_shop_price(def: DefId) -> Option<u32> {
    use super::kit::{LORESTONE_ITEM_BASE, RELIC_ITEM_BASE, kit};
    if let Some(n) = def.checked_sub(LORESTONE_ITEM_BASE).filter(|n| *n < 100) {
        return kit().ability_by_num(n as u8)?.unlock.shop;
    }
    let n = def.checked_sub(RELIC_ITEM_BASE).filter(|n| *n < 100)?;
    kit().relic_by_num(n)?.shop
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::enemy_ai::enemy_def;
    use crate::logic::items::{ITEM_DB, RED_TONIC, item_def};

    #[test]
    fn data_file_parses_and_references_real_items() {
        let b = balance();
        let check =
            |d: DefId, what: &str| assert!(item_def(d).is_some(), "{what}: unknown item {d}");
        for d in &b.shop.staples {
            check(*d, "shop staple");
        }
        for k in b.prices.consumables.keys().chain(b.prices.materials.keys()) {
            check(k.parse().unwrap(), "price table");
        }
        for t in b.loot.kinds.values().chain(b.loot.biomes.values()) {
            assert!(!t.table.is_empty() && t.count.0 <= t.count.1);
            for (d, w) in &t.table {
                check(*d, "loot table");
                assert!(*w > 0);
            }
        }
        for (_, d) in &b.upgrade.ore_tiers {
            check(*d, "ore tier");
        }
        for d in b.bounties.collect.iter().chain(&b.loot.gems) {
            check(*d, "bounty/gem");
        }
        // Every material has an explicit value.
        for d in ITEM_DB.iter().filter(|d| d.kind == ItemKind::Material) {
            assert!(
                b.prices.materials.contains_key(&d.id.to_string()),
                "{}",
                d.name
            );
        }
    }

    #[test]
    fn loot_tables_cover_every_enemy_kind() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../godot/assets/enemies/enemies.json"
        ))
        .unwrap();
        let kinds: serde_json::Value = serde_json::from_str(&text).unwrap();
        for k in kinds.as_object().unwrap().keys() {
            // (An afterlit boss leaves what the one it remembers does.)
            let k = crate::logic::enemy_ai::catalog()
                .by_name(k)
                .map_or(k.as_str(), |d| d.counts_as());
            assert!(
                balance().loot.kinds.contains_key(k),
                "no loot table for {k}"
            );
        }
        for k in &balance().bounties.kill_kinds {
            assert!(kinds.get(k).is_some(), "bounty kind {k}");
        }
    }

    #[test]
    fn prices_scale_with_level_and_rarity() {
        let b = balance();
        assert!(b.gear_value(10, Rarity::Common) > b.gear_value(1, Rarity::Common));
        assert!(b.gear_value(5, Rarity::Rare) > b.gear_value(5, Rarity::Uncommon));
        let mut it = Item::new(104, 1);
        it.ilvl = 6;
        assert!(b.buy_price(&it, 6) > b.sell_price(&it), "no free money");
        let tonics = Item::new(RED_TONIC, 3);
        assert_eq!(
            b.sell_price(&tonics),
            3 * (b.consumable_price(RED_TONIC, 1) * b.prices.sell_pct / 100).max(1)
        );
        assert!(b.consumable_price(RED_TONIC, 20) > b.consumable_price(RED_TONIC, 1));
    }

    #[test]
    fn upgrade_costs_rise_and_cap() {
        let b = balance();
        let mut it = Item::new(101, 1);
        it.ilvl = 5;
        let mut last = 0;
        for n in 0..b.upgrade.max {
            it.upgrades = n;
            let c = b.upgrade_cost(&it).expect("upgradeable");
            assert!(c.coins > last, "+{n} must cost more");
            last = c.coins;
        }
        it.upgrades = b.upgrade.max;
        assert!(b.upgrade_cost(&it).is_none());
        assert!(b.upgrade_cost(&Item::new(RED_TONIC, 1)).is_none());
        assert_ne!(b.tier_ore(1), b.tier_ore(25));
    }

    #[test]
    fn xp_and_zone_levels() {
        let b = balance();
        assert_eq!(b.zone_level("hub"), 1);
        assert_eq!(b.zone_level("nowhere"), 1);
        assert!(b.zone_level("glimmer_hall") > b.zone_level("rootwound"));
        assert_eq!(b.kill_xp(enemy_def(1).xp, 1), enemy_def(1).xp);
        assert!(b.kill_xp(enemy_def(1).xp, 20) > 4 * enemy_def(1).xp);
    }
}
