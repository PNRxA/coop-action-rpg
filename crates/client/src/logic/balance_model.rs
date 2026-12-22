//! The balance model: the "typical character" of a Combat level, its damage per second with
//! relics and abilities, and enemy / boss effective HP. The balance simulation
//! (`balance_sim.rs`, tests) checks its numbers against `balance.json`; the pilot's
//! `--pilot-level` preset (`pilot/preset.rs`) equips the same relics and ability bar, so
//! measurements and the simulation assume the same character.

#![allow(dead_code)]

use coop_protocol::{EquipSlot, Rarity};

use super::character::Character;
use super::enemy_ai::{catalog, enemy_def};
use super::items::{Item, roll_affixes};
use super::kit::RELIC_ITEM_BASE;
use super::kit::ability::{Caster, ability_damage, cooldown, cost};
use super::kit::data::{AbilityKind, StatusKind, kit};
use super::kit::relic::{Bonuses, can_wear};
use super::loot::Rng;
use super::skills::SkillSave;
use super::skills::migrate::{Legacy, migrate};
use super::stats::{Stat, WeaponClass};
use crate::nodes::sheet_sprite::enemy_kind_id as kind_id_for_key;

/// The skill cap: zones above it are met by a character at the cap in gear of the zone's level.
const LEVEL_CAP: u16 = 50;

/// Share of swings that connect, airborne share of hits, pogo share of hits.
const ACCURACY: f64 = 0.65;
const AIRBORNE: f64 = 0.3;
const POGO: f64 = 0.15;

/// Uncommon gear of item level `ilvl` (short blade, helm, coat, boots).
pub fn gear(c: &mut Character, ilvl: u16) {
    for (slot, def) in [
        (EquipSlot::Weapon, 101),
        (EquipSlot::Head, 201),
        (EquipSlot::Body, 301),
        (EquipSlot::Legs, 401),
    ] {
        wear(c, slot, def, Rarity::Uncommon, ilvl);
    }
}

pub fn wear(c: &mut Character, slot: EquipSlot, def: u16, rarity: Rarity, ilvl: u16) {
    let mut it = Item::new(def, 1);
    it.rarity = rarity;
    it.ilvl = ilvl;
    let mut k = u32::from(ilvl);
    it.affixes = roll_affixes(rarity, ilvl, |n| {
        k = k.wrapping_mul(2_654_435_761).wrapping_add(7);
        k % n
    });
    c.equipment.insert(slot, it);
}

/// A whole set of equipment: item ids (`weapon` is the short blade's; the other classes follow it
/// in [`WeaponClass::ALL`]'s order) and what it comes as.
#[derive(Debug, Clone, Copy)]
pub struct GearSet {
    pub name: &'static str,
    /// The level it can be worn from.
    pub level: u16,
    pub rarity: Rarity,
    pub weapon: u16,
    pub head: u16,
    pub body: u16,
    pub legs: u16,
    pub back: Option<u16>,
    pub trinket: Option<u16>,
}

/// What [`gear`] wears.
pub const TYPICAL_SET: GearSet = GearSet {
    name: "typical",
    level: 1,
    rarity: Rarity::Uncommon,
    weapon: 101,
    head: 201,
    body: 301,
    legs: 401,
    back: None,
    trinket: None,
};

/// The strongest looted piece of every slot.
pub const LOOT_SET: GearSet = GearSet {
    name: "best loot",
    level: 12,
    rarity: Rarity::Uncommon,
    weapon: 101,
    head: 207,
    body: 310,
    legs: 407,
    back: Some(505),
    trinket: Some(603),
};

const fn forged(name: &'static str, level: u16, rarity: Rarity, tier: u16) -> GearSet {
    GearSet {
        name,
        level,
        rarity,
        weapon: 1401 + tier * 10,
        head: 1501 + tier * 10,
        body: 1502 + tier * 10,
        legs: 1503 + tier * 10,
        back: Some(1504 + tier * 10),
        trinket: None,
    }
}

/// Every forged tier as its recipes make it.
pub const FORGED_SETS: [GearSet; 4] = [
    forged("Tempered", 14, Rarity::Rare, 0),
    forged("Cinderforged", 30, Rarity::Rare, 1),
    forged("Galeborn", 44, Rarity::Rare, 2),
    forged("Tidewrought", 50, Rarity::Rare, 3),
];

/// The best forged tier a character of `level` can wear.
pub fn forged_for(level: u16) -> Option<&'static GearSet> {
    FORGED_SETS.iter().rev().find(|s| s.level <= level)
}

/// Puts `set` on: made at item level `ilvl` with affixes from `roll`, then upgraded.
pub fn wear_set(
    c: &mut Character,
    set: &GearSet,
    class: WeaponClass,
    ilvl: u16,
    upgrades: u16,
    mut roll: impl FnMut(u32) -> u32,
) {
    let nth = WeaponClass::ALL.iter().position(|k| *k == class);
    let weapon = set.weapon + nth.unwrap_or(0) as u16;
    for (slot, def) in [
        (EquipSlot::Weapon, Some(weapon)),
        (EquipSlot::Head, Some(set.head)),
        (EquipSlot::Body, Some(set.body)),
        (EquipSlot::Legs, Some(set.legs)),
        (EquipSlot::Back, set.back),
        (EquipSlot::Trinket, set.trinket),
    ] {
        let Some(def) = def else {
            c.equipment.remove(&slot);
            continue;
        };
        let mut it = Item::new(def, 1);
        it.rarity = set.rarity;
        it.affixes = roll_affixes(set.rarity, ilvl, &mut roll);
        it.ilvl = ilvl + upgrades;
        it.upgrades = upgrades as u8;
        c.equipment.insert(slot, it);
    }
}

/// [`typical`] with weapon class `class` and gear `set` (affix rolls from `seed`).
pub fn geared(
    set: &GearSet,
    class: WeaponClass,
    level: u16,
    upgrades: u16,
    seed: u32,
) -> Character {
    let mut c = Character::new("Sim");
    c.skills = migrate(&Legacy {
        level: level.min(LEVEL_CAP),
        weapon: Some(class),
        ..Default::default()
    });
    let mut rng = Rng::new(seed * 77 + 5);
    wear_set(&mut c, set, class, level, upgrades, |n| rng.below(n));
    c.sync_kit();
    c
}

/// A typical character for a zone of `level`: its core skills at that level (at most the
/// cap), the others at half, every tree spent in its default order (the same shape the
/// old-save migration produces), uncommon gear of the zone's level.
pub fn typical(level: u16) -> Character {
    let mut c = Character::new("Sim");
    c.skills = migrate(&Legacy {
        level: level.min(LEVEL_CAP),
        weapon: Some(WeaponClass::ShortBlade),
        ..Default::default()
    });
    gear(&mut c, level);
    c.sync_kit();
    c
}

/// A character with these skills, gear of its Combat level and trees spent.
pub fn with_skills(s: &SkillSave) -> Character {
    let mut c = Character::new("Sim");
    c.skills = s.clone();
    for d in &super::skills::skills().skills {
        c.skills.auto_spend(&d.id);
    }
    let l = c.combat_level();
    gear(&mut c, l);
    c.sync_kit();
    c
}

/// Basic-swing DPS (expected crits, accuracy, combo finishers) and swings per second.
pub fn basic(c: &Character, r: &Bonuses) -> (f64, f64) {
    let p = c.combat();
    let crit = f64::from(p.crit_pct.min(75)) / 100.0;
    let combo = f64::from(p.weapon.combo.max(1));
    let finisher = if p.weapon.combo > 1 {
        (f64::from(p.weapon.finisher_pct) / 100.0 - 1.0) / combo
    } else {
        0.0
    };
    let hit = f64::from(p.hit_damage(false)) * (1.0 - crit) + f64::from(p.hit_damage(true)) * crit;
    let hit = hit * (1.0 + finisher);
    let rate = ACCURACY / f64::from(p.weapon.cooldown);
    let relic = 1.0
        + AIRBORNE * f64::from(r.airborne_damage_pct) / 100.0
        + POGO * f64::from(r.pogo_damage_pct) / 100.0;
    // On-hit DoTs (burn 15% Attack x 6 ticks, poison 10% x 5).
    let attack = f64::from(p.attack);
    let dot = f64::from(r.on_hit_burn) / 100.0 * attack * 0.15 * 6.0
        + f64::from(r.on_hit_poison) / 100.0 * attack * 0.10 * 5.0;
    ((hit * relic + dot) * rate, rate)
}

/// The damage abilities the character knows or can get at its Combat level, best kindle
/// efficiency first: (id, damage per cast, kindle cost, cooldown).
pub fn ability_options(c: &Character, r: &Bonuses) -> Vec<(String, f64, f64, f64)> {
    let p = c.combat();
    let level = c.combat_level();
    let caster = Caster {
        attack: p.attack,
        max_hp: p.max_hp,
        defence: p.defence,
        dash_pct: c.stats().get(Stat::DashCooldown),
    };
    let mut options: Vec<(String, f64, f64, f64)> = kit()
        .abilities
        .iter()
        .filter(|a| a.kind.is_offensive() && a.power > 0)
        .filter(|a| {
            c.kit.knows(&a.id)
                || (a.unlock.drop > 0 && a.unlock.min_level <= level)
                || (a.unlock.shop.is_some() && a.unlock.shop_level <= level)
        })
        .map(|a| {
            let ticks = match a.kind {
                AbilityKind::Spin => f64::from(a.ticks),
                AbilityKind::Cloud => f64::from(a.secs / a.interval.max(0.05)),
                AbilityKind::Boomerang => 2.0,
                _ => 1.0,
            };
            let mut dmg = f64::from(ability_damage(a.power, p.attack, false)) * ticks;
            if let Some(st) = &a.status
                && let Some(sd) = kit().status_by_id(&st.0)
                && matches!(sd.kind, StatusKind::Burn | StatusKind::Poison)
            {
                dmg += f64::from(p.attack * st.2 / 100) * f64::from(st.1 / sd.tick.max(0.1));
            }
            // Tree power; abilities hit less reliably than they're cast.
            let dmg = dmg * f64::from(100 + r.ability_damage_pct) / 100.0 * 0.8;
            (
                a.id.clone(),
                dmg,
                f64::from(cost(a, r)),
                f64::from(cooldown(a, &caster, r)),
            )
        })
        .collect();
    options.sort_by(|a, b| (b.1 / b.2.max(1.0)).total_cmp(&(a.1 / a.2.max(1.0))));
    options
}

/// Ability DPS: kindle income from hits spent on the most kindle-efficient damage
/// abilities the character knows or can get at its Combat level (cooldowns respected).
pub fn abilities(c: &Character, r: &Bonuses, swings_per_sec: f64) -> f64 {
    let k = &kit().kindle;
    let mut kindle = swings_per_sec
        * (f64::from(k.per_hit) + POGO * f64::from(k.per_pogo + r.pogo_kindle as f32))
        * f64::from(100 + r.kindle_on_hit_pct)
        / 100.0;
    let mut dps = 0.0;
    for (_, dmg, cost, cd) in ability_options(c, r).into_iter().take(3) {
        let casts = (1.0 / cd).min(kindle / cost.max(1.0));
        kindle -= casts * cost;
        dps += casts * dmg;
        kindle += casts * f64::from(k.per_ability_hit);
    }
    dps
}

/// The three abilities [`abilities`] assumes on the bar (wearing relic set `worn`).
pub fn best_bar(c: &Character, worn: &[u16]) -> Vec<String> {
    let mut c = c.clone();
    c.kit.relics = worn
        .iter()
        .map(|n| Item::new(RELIC_ITEM_BASE + n, 1))
        .collect();
    let b = c.bonuses();
    ability_options(&c, &b)
        .into_iter()
        .take(3)
        .map(|o| o.0)
        .collect()
}

/// Total DPS of `c` wearing relic set `worn`: (basic, abilities).
pub fn dps(c: &Character, worn: &[u16]) -> (f64, f64) {
    let mut c = c.clone();
    c.kit.relics = worn
        .iter()
        .map(|n| Item::new(RELIC_ITEM_BASE + n, 1))
        .collect();
    let b = c.bonuses();
    let (basic, rate) = basic(&c, &b);
    (basic, abilities(&c, &b, rate))
}

/// Greedy best damage relic set (slots from Total level, stacking and exclusions).
pub fn best_relics(c: &Character) -> Vec<u16> {
    let slots = c.relic_slots();
    let mut worn: Vec<u16> = Vec::new();
    for _ in 0..slots {
        let mut best: Option<(f64, u16)> = None;
        for r in &kit().relics {
            if can_wear(&worn, r.num, slots, c.combat_level()).is_err() {
                continue;
            }
            let mut set = worn.clone();
            set.push(r.num);
            let (a, b) = dps(c, &set);
            if best.is_none_or(|(v, _)| a + b > v) {
                best = Some((a + b, r.num));
            }
        }
        match best {
            Some((_, n)) => worn.push(n),
            None => break,
        }
    }
    worn
}

/// Share of a fight an enemy can actually be hit: an Anvilback blocks frontal side hits
/// (only its back, pogos and its recovery are open), a Slagworm is underground most of the
/// time (only while it erupts and lies exposed); bosses spend some time in intros, phase
/// shifts and out of reach.
pub fn uptime(key: &str) -> f64 {
    let Some(def) = kind_id_for_key(key).map(enemy_def) else {
        return 1.0;
    };
    if def.is_boss() {
        // The Soughmother glides above the floor between moves (reach it with a jump and an
        // up-slash, or ride an updraft); the Kilnwraith never stands still (dashes, perches,
        // keeps its distance). Measured with the pilot (docs/GAMEPLAY.md, "Bosses, measured"):
        // both take hits a good deal less of the time than the Colossus.
        return match key {
            "soughmother" => 0.6,
            "kilnwraith" => 0.65,
            // It walks the floor, but its surges lift everyone off it.
            "falselight" => 0.8,
            _ => 0.85,
        };
    }
    match key {
        "anvilback" => 0.55,
        "slagworm" => 0.45,
        // Linked wardens block both sides; skimmers hang high between rakes.
        "cairnwarden" => 0.5,
        "galeshrike" => 0.6,
        "hushpiper" => 0.85,
        // Slackwater: a rolling shell turns hits, a cuttle jets out of reach, a choir hides
        // behind its allies, an oarsman wants reading; a bell is left alone as it tolls.
        "ballastback" => 0.6,
        "inkcuttle" => 0.65,
        "brinechoir" => 0.75,
        "oarsman" | "ferrymaster" => 0.85,
        "knelljelly" => 0.75,
        "wicklure" => 0.85,
        _ => 1.0,
    }
}

/// Average effective HP (HP / uptime) of the kinds at `level`.
pub fn enemy_hp(kinds: &[String], level: u16) -> f64 {
    let ls = &catalog().level_scaling;
    let total: f64 = kinds
        .iter()
        .map(|k| {
            let hp = kind_id_for_key(k).map_or(40, |id| enemy_def(id).hp);
            f64::from(ls.hp(hp, level)) / uptime(k)
        })
        .sum();
    total / kinds.len().max(1) as f64
}

/// Average kill XP of the kinds in a zone of level `level` (as the game grants it: the
/// kind's XP scaled by the zone level, `Game::scaled_kill_xp`).
pub fn kill_xp(kinds: &[String], level: u16) -> f64 {
    let b = super::balance::balance();
    let total: f64 = kinds
        .iter()
        .map(|k| {
            let base = kind_id_for_key(k).map_or(12, |id| enemy_def(id).xp);
            f64::from(b.kill_xp(base, level))
        })
        .sum();
    total / kinds.len().max(1) as f64
}

pub fn elite_hp_mul() -> f64 {
    f64::from(catalog().elite.hp_mul)
}

/// Average hits of an enemy's attack (contact / attack damage, the larger) a character
/// survives from full HP.
pub fn hits_to_die(c: &Character, kinds: &[String], level: u16) -> f64 {
    let p = c.combat();
    let ls = &catalog().level_scaling;
    let dmg: f64 = kinds
        .iter()
        .map(|k| {
            let raw =
                kind_id_for_key(k).map_or(6, |id| enemy_def(id).contact.max(enemy_def(id).attack));
            f64::from(p.damage_taken(ls.damage(raw, level)))
        })
        .sum::<f64>()
        / kinds.len().max(1) as f64;
    f64::from(p.max_hp) / dmg.max(1.0)
}

/// Every boss with the level of its arena: (key, HP at that level / uptime, level).
pub fn bosses() -> Vec<(String, f64, u16)> {
    let b = super::balance::balance();
    let arenas = [
        ("colossus", "shardcrown_arena"),
        ("kilnwraith", "wraith_arena"),
        ("soughmother", "sough_arena"),
        ("falselight", "false_harbour"),
    ];
    catalog()
        .kinds
        .iter()
        .filter(|d| d.is_boss())
        .map(|d| {
            let zone = arenas
                .iter()
                .find(|(k, _)| *k == d.key)
                .map_or("shardcrown_arena", |(_, z)| *z);
            let level = b.zone_level(zone);
            let hp = f64::from(catalog().level_scaling.hp(d.hp, level)) / uptime(&d.key);
            (d.key.clone(), hp, level)
        })
        .collect()
}
