//! The balance model: the "typical character" of a Combat level, its damage per second with
//! relics and abilities, and enemy / boss effective HP. The balance simulation
//! (`balance_sim.rs`, tests) checks its numbers against `balance.json`; the pilot's
//! `--pilot-level` preset (`pilot/preset.rs`) equips the same relics and ability bar, so
//! measurements and the simulation assume the same character.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use coop_protocol::{EquipSlot, Rarity};

use super::character::Character;
use super::enemy_ai::{catalog, enemy_def};
use super::items::{ITEM_DB, Item, roll_affixes};
use super::kit::RELIC_ITEM_BASE;
use super::kit::ability::{Caster, ability_damage, cooldown, cost};
use super::kit::data::{AbilityKind, RelicDef, StatusKind, kit};
use super::kit::relic::{Bonuses, can_wear};
use super::loot::Rng;
use super::named;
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

/// The plain (tier I) weapon of a class.
pub fn plain_weapon(class: WeaponClass) -> u16 {
    ITEM_DB
        .iter()
        .find(|d| d.weapon_class() == Some(class) && !d.is_starter())
        .expect("every class has a tier I weapon")
        .id
}

/// Seeds of the typical gear: every figure of a typical character is the median over these ([`medians`]).
pub const ROLLS: std::ops::RangeInclusive<u32> = 1..=201;

/// Uncommon gear of item level `ilvl` (plain weapon of `class`, helm, coat, boots), its affixes not rolled yet.
pub fn gear(c: &mut Character, ilvl: u16, class: WeaponClass) {
    for (slot, def) in [
        (EquipSlot::Weapon, plain_weapon(class)),
        (EquipSlot::Head, 201),
        (EquipSlot::Body, 301),
        (EquipSlot::Legs, 401),
    ] {
        wear(c, slot, def, Rarity::Uncommon, ilvl);
    }
}

/// Puts a piece on that has no affixes yet ([`rolled`] and [`medians`] roll them).
pub fn wear(c: &mut Character, slot: EquipSlot, def: u16, rarity: Rarity, ilvl: u16) {
    let mut it = Item::new(def, 1);
    it.rarity = rarity;
    it.ilvl = ilvl;
    c.equipment.insert(slot, it);
}

/// `c` with the affixes of its gear rolled from `seed`, every piece by itself, as it drops: for
/// [`typical`] the gear of the pilot's `--pilot-gear=mixed` with that seed.
pub fn rolled(c: &Character, seed: u32) -> Character {
    let mut c = c.clone();
    let ilvl = c.equipment.values().next().map_or(1, |it| it.ilvl);
    super::pilot::preset::mix(&mut c, ilvl, seed);
    c
}

/// What `figures` says of `c` in typical gear: the median of each over [`ROLLS`]. (One roll swings a lot: one
/// piece in six has Attack, and four of them strike more than twice as hard as none.)
pub fn medians<const N: usize>(
    c: &Character,
    figures: impl Fn(&Character) -> [f64; N],
) -> [f64; N] {
    medians_over(ROLLS, c, figures)
}

pub(super) fn medians_over<const N: usize>(
    seeds: std::ops::RangeInclusive<u32>,
    c: &Character,
    figures: impl Fn(&Character) -> [f64; N],
) -> [f64; N] {
    let all: Vec<[f64; N]> = seeds.map(|seed| figures(&rolled(c, seed))).collect();
    std::array::from_fn(|i| {
        let mut v: Vec<f64> = all.iter().map(|f| f[i]).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    })
}

/// A whole set of equipment: item ids (`weapon` is the short blade's; the other classes':
/// [`GearSet::weapon_of`]) and what it comes as.
#[derive(Debug, Clone, Copy)]
pub struct GearSet {
    pub name: &'static str,
    /// The zone level it is met at (and worn from, as far as Combat goes).
    pub level: u16,
    /// The item level its tables are written for and it is at least made at.
    pub made: u16,
    pub rarity: Rarity,
    pub weapon: u16,
    pub head: u16,
    pub body: u16,
    pub legs: u16,
    pub back: Option<u16>,
    pub trinket: Option<u16>,
}

impl GearSet {
    /// The set's weapon for a class: melee follow the short blade's id, the others have their own,
    /// three to a tier: ranged 131-133 and 1451-1465 (forged), focuses 141-143 and 1466-1480. Tier VII has
    /// all fourteen in a row, 1481-1494.
    pub fn weapon_of(&self, class: WeaponClass) -> u16 {
        for (family, plain, made, late) in [
            (WeaponClass::RANGED, 131, 1451, 1489),
            (WeaponClass::MAGIC, 141, 1466, 1492),
        ] {
            if let Some(n) = family.iter().position(|c| *c == class) {
                return match self.weapon.checked_sub(1401) {
                    Some(DAYBRIGHT) => late,
                    Some(tier) => made + tier / 10 * 3,
                    None => plain,
                } + n as u16;
            }
        }
        let n = WeaponClass::ALL.iter().position(|c| *c == class);
        self.weapon + n.unwrap_or(0) as u16
    }
}

/// Where tier VII begins, counted from the first forged weapon.
const DAYBRIGHT: u16 = 1481 - 1401;

/// What [`gear`] wears.
pub const TYPICAL_SET: GearSet = GearSet {
    name: "typical",
    level: 1,
    made: 1,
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
    made: 1,
    rarity: Rarity::Uncommon,
    weapon: 101,
    head: 207,
    body: 310,
    legs: 407,
    back: Some(505),
    trinket: Some(603),
};

const fn forged(
    name: &'static str,
    (level, made): (u16, u16),
    rarity: Rarity,
    tier: u16,
) -> GearSet {
    GearSet {
        name,
        level,
        made,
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
pub const FORGED_SETS: [GearSet; 6] = [
    forged("Tempered", (14, 14), Rarity::Rare, 0),
    forged("Cinderforged", (30, 30), Rarity::Rare, 1),
    forged("Galeborn", (44, 44), Rarity::Rare, 2),
    forged("Tidewrought", (50, 50), Rarity::Rare, 3),
    forged("Starhung", (59, 58), Rarity::Rare, 4),
    GearSet {
        weapon: 1401 + DAYBRIGHT,
        ..forged("Daybright", (67, 66), Rarity::Rare, 5)
    },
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
    let weapon = set.weapon_of(class);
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

/// [`typical`] with weapon class `class` and gear `set` of item level `ilvl`, upgraded (affix
/// rolls from `seed`).
pub fn geared(
    set: &GearSet,
    class: WeaponClass,
    level: u16,
    (ilvl, upgrades): (u16, u16),
    seed: u32,
) -> Character {
    let mut c = Character::new("Sim");
    c.skills = migrate(&Legacy {
        level: level.min(LEVEL_CAP),
        weapon: Some(class),
        ..Default::default()
    });
    let mut rng = Rng::new(seed * 77 + 5);
    wear_set(&mut c, set, class, ilvl, upgrades, |n| rng.below(n));
    c.sync_kit();
    c
}

/// A typical character for a zone of `level`: its core skills at that level (at most the
/// cap), the others at half, every tree spent in its default order (the same shape the
/// old-save migration produces), uncommon gear of the zone's level. The gear has no affixes yet, so that
/// relics and abilities are chosen without luck: take its figures from [`medians`].
pub fn typical(level: u16) -> Character {
    typical_with(level, WeaponClass::ShortBlade)
}

/// [`typical`] with another weapon class (its skill at `level`, its plain weapon).
pub fn typical_with(level: u16, class: WeaponClass) -> Character {
    let mut c = Character::new("Sim");
    c.skills = migrate(&Legacy {
        level: level.min(LEVEL_CAP),
        weapon: Some(class),
        ..Default::default()
    });
    gear(&mut c, level, class);
    c.sync_kit();
    c
}

/// A character with these skills, gear of its Combat level (as [`typical`]'s) and trees spent.
pub fn with_skills(s: &SkillSave) -> Character {
    let mut c = Character::new("Sim");
    c.skills = s.clone();
    for d in &super::skills::skills().skills {
        c.skills.auto_spend(&d.id);
    }
    let l = c.combat_level();
    gear(&mut c, l, WeaponClass::ShortBlade);
    c.sync_kit();
    c
}

/// Basic-attack DPS (expected crits, accuracy, combo finishers) and hits per second.
pub fn basic(c: &Character, r: &Bonuses) -> (f64, f64) {
    let o = basic_in(c, r, Stance::Ordinary);
    (o.dps, o.hits)
}

/// What the weapon alone does.
#[derive(Debug, Clone, Copy, Default)]
pub struct Output {
    pub dps: f64,
    /// Hits that land per second, and how many of them count as heavy (kindle).
    pub hits: f64,
    pub heavy: f64,
    /// How much of `dps` is on-hit burn and poison.
    pub dot: f64,
}

/// [`basic`] for a way of fighting (melee knows only one).
pub fn basic_in(c: &Character, r: &Bonuses, stance: Stance) -> Output {
    let p = c.combat();
    let crit = f64::from(p.crit_pct.min(75)) / 100.0;
    if let Some(class) = c.wielded().filter(|k| k.is_ranged()) {
        let v = shooting(class, &p, r, stance);
        let one =
            f64::from(p.hit_damage(false)) * (1.0 - crit) + f64::from(p.hit_damage(true)) * crit;
        let play = Play::of(class, stance);
        let relic = 1.0 + play.airborne * f64::from(r.airborne_damage_pct) / 100.0;
        let dot = on_hit_dot(f64::from(p.attack), r) * v.hits;
        return Output {
            dps: one * v.damage * relic + dot,
            hits: v.hits,
            heavy: v.heavy,
            dot,
        };
    }
    if let Some(class) = c.wielded().filter(|k| k.is_magic()) {
        let v = casting(class, &p, r, stance);
        let one =
            f64::from(p.hit_damage(false)) * (1.0 - crit) + f64::from(p.hit_damage(true)) * crit;
        let play = CastPlay::of(class, stance);
        let relic = 1.0 + play.airborne * f64::from(r.airborne_damage_pct) / 100.0;
        let dot = on_hit_dot(f64::from(p.attack), r) * v.hits;
        return Output {
            dps: one * v.damage * relic + dot,
            hits: v.hits,
            heavy: v.heavy,
            dot,
        };
    }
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
    let dot = on_hit_dot(f64::from(p.attack), r) * rate;
    Output {
        dps: hit * relic * rate + dot,
        hits: rate,
        heavy: 0.0,
        dot,
    }
}

/// Expected damage of on-hit DoTs per hit (burn 15% Attack x 6 ticks, poison 10% x 5).
fn on_hit_dot(attack: f64, r: &Bonuses) -> f64 {
    f64::from(r.on_hit_burn) / 100.0 * attack * 0.15 * 6.0
        + f64::from(r.on_hit_poison) / 100.0 * attack * 0.10 * 5.0
}

/// How a fight is fought with a ranged weapon or a focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    /// Zones: foes at every distance, some of them on top of you.
    Ordinary,
    /// A boss, from the distance the family likes.
    Boss,
    /// A boss, always from as far away as the weapon carries.
    Safe,
}

/// What a person with a ranged weapon does, measured with the pilot (`scripts/
/// ranged_measure.sh`; the columns of its report have the same names). How to measure again:
/// docs/RANGED.md, "Balance". One target at a time: what an arrow pierces, a fan's outer
/// arrows or splinters add on others is not counted.
#[derive(Debug, Clone, Copy)]
struct Play {
    /// Share of loosed shots that land (`hit_pct`).
    accuracy: f64,
    /// Where the targets are: (share of shots, distance flown in px; `d25`, `d50`, `d75`).
    distances: &'static [(f64, f32)],
    /// Share of shots loosed in the air (`air`).
    airborne: f64,
    /// Seconds between dashes (`dash_every`).
    dash_every: f64,
    /// Share of the time spent standing still (`still`).
    still: f64,
    /// Hits per second on a boss over those of shooting without a pause (`hits_s`): a bow keeps
    /// getting away and picking its line, a drawn weapon is drawn meanwhile. In zones from the
    /// harm done per second (`foe_dps`) against [`ZONE_SHOTS`].
    pace: f64,
    /// Arrows of a full Fantail that hit (`fan_lands`; bosses are large enough for all three).
    fan_lands: f64,
    /// Share of landed stones that skipped on the way (`skipped`).
    skipped: f64,
    /// Share of missed Shatterstones whose burst still catches the target (a guess: 26 px
    /// around the spot, on the near side only).
    burst_catches: f64,
}

/// The measured habits, by class: zones, bosses, bosses from afar.
const PLAY: [(WeaponClass, [Play; 3]); 3] = [
    (
        WeaponClass::Bow,
        [
            Play {
                accuracy: 0.65,
                distances: &[(0.25, 55.0), (0.5, 95.0), (0.25, 130.0)],
                airborne: 0.5,
                dash_every: 3.7,
                still: 0.1,
                pace: 0.8,
                fan_lands: 1.0,
                skipped: 0.0,
                burst_catches: 0.0,
            },
            Play {
                accuracy: 0.88,
                distances: &[(0.25, 62.0), (0.5, 92.0), (0.25, 125.0)],
                airborne: 0.5,
                dash_every: 2.6,
                still: 0.05,
                pace: 0.77,
                fan_lands: 2.6,
                skipped: 0.0,
                burst_catches: 0.0,
            },
            Play {
                accuracy: 0.86,
                distances: &[(0.25, 90.0), (0.5, 120.0), (0.25, 147.0)],
                airborne: 0.5,
                dash_every: 3.1,
                still: 0.1,
                pace: 0.77,
                fan_lands: 2.2,
                skipped: 0.0,
                burst_catches: 0.0,
            },
        ],
    ),
    (
        WeaponClass::Arbalest,
        [
            Play {
                accuracy: 0.62,
                distances: &[(0.25, 55.0), (0.5, 120.0), (0.25, 200.0)],
                airborne: 0.35,
                dash_every: 5.0,
                still: 0.35,
                pace: 1.0,
                fan_lands: 1.0,
                skipped: 0.0,
                burst_catches: 0.0,
            },
            Play {
                accuracy: 0.9,
                distances: &[(0.25, 88.0), (0.5, 122.0), (0.25, 160.0)],
                airborne: 0.15,
                dash_every: 7.0,
                still: 0.6,
                pace: 1.0,
                fan_lands: 1.0,
                skipped: 0.0,
                burst_catches: 0.0,
            },
            Play {
                accuracy: 0.91,
                distances: &[(0.25, 102.0), (0.5, 144.0), (0.25, 175.0)],
                airborne: 0.14,
                dash_every: 4.8,
                still: 0.55,
                pace: 1.0,
                fan_lands: 1.0,
                skipped: 0.0,
                burst_catches: 0.0,
            },
        ],
    ),
    (
        WeaponClass::Sling,
        [
            Play {
                accuracy: 0.68,
                distances: &[(0.25, 50.0), (0.5, 85.0), (0.25, 140.0)],
                airborne: 0.3,
                dash_every: 6.0,
                still: 0.22,
                pace: 1.05,
                fan_lands: 1.0,
                skipped: 0.17,
                burst_catches: 0.25,
            },
            Play {
                accuracy: 0.9,
                distances: &[(0.25, 79.0), (0.5, 115.0), (0.25, 155.0)],
                airborne: 0.12,
                dash_every: 9.0,
                still: 0.34,
                pace: 0.92,
                fan_lands: 1.0,
                skipped: 0.4,
                burst_catches: 0.25,
            },
            Play {
                accuracy: 0.84,
                distances: &[(0.25, 108.0), (0.5, 152.0), (0.25, 190.0)],
                airborne: 0.12,
                dash_every: 8.0,
                still: 0.36,
                pace: 0.92,
                fan_lands: 1.0,
                skipped: 0.36,
                burst_catches: 0.25,
            },
        ],
    ),
];

/// What the pilot got out of a boss fight, as shares of what the sheets promise: how much of
/// the time there is something to hit, openings (extra damage) included. The one place where
/// melee and ranged really differ: a blade has to get there first.
#[derive(Debug, Clone, Copy)]
pub struct BossFight {
    pub key: &'static str,
    /// Weapon damage: melee against swinging and hitting without a pause, ranged against
    /// shooting without one at [`PLAY`]'s accuracy, before the hide (`shot_pct`).
    pub swings: f64,
    pub shots: f64,
    /// Abilities, burns and poisons against [`abilities`]' perfect bar.
    pub swing_kit: f64,
    pub shot_kit: f64,
    /// A focus against casting without a pause at [`CASTS`]' habits, before the hide
    /// (`EnemyDef::cast_hide`), and its abilities.
    pub casts: f64,
    pub cast_kit: f64,
}

pub const BOSS_FIGHTS: [BossFight; 6] = [
    BossFight {
        key: "colossus",
        swings: 0.52,
        shots: 1.05,
        swing_kit: 0.35,
        shot_kit: 0.33,
        casts: 1.08,
        cast_kit: 0.17,
    },
    BossFight {
        key: "kilnwraith",
        swings: 0.40,
        shots: 0.80,
        swing_kit: 0.25,
        shot_kit: 0.26,
        casts: 0.59,
        cast_kit: 0.14,
    },
    BossFight {
        key: "soughmother",
        swings: 0.23,
        shots: 0.63,
        swing_kit: 0.18,
        shot_kit: 0.10,
        casts: 0.58,
        cast_kit: 0.06,
    },
    BossFight {
        key: "falselight",
        swings: 0.54,
        shots: 0.90,
        swing_kit: 0.31,
        shot_kit: 0.27,
        casts: 0.87,
        cast_kit: 0.16,
    },
    // (Its open eye is in it: a blade is at it three times as hard now and then.)
    BossFight {
        key: "counterpoise",
        swings: 0.53,
        shots: 0.87,
        swing_kit: 0.24,
        shot_kit: 0.23,
        casts: 0.77,
        cast_kit: 0.13,
    },
    // (Not measured yet: the Counterpoise's, the nearest to it, until the pilot has fought it.)
    BossFight {
        key: "caretaker",
        swings: 0.53,
        shots: 0.87,
        swing_kit: 0.24,
        shot_kit: 0.23,
        casts: 0.77,
        cast_kit: 0.13,
    },
];

/// An afterlit boss counts as the one it remembers: the same creature, the same habits against it.
pub fn remembered(key: &str) -> &str {
    catalog().by_name(key).map_or(key, |d| d.counts_as())
}

/// What a person with a focus does, measured with the pilot as [`Play`] is (the columns of the
/// report are named). One target: what else a wisp flies through, the echoes of a stitch, the
/// pull's gain for several tied foes and others standing in the fire are not counted. (In zones
/// the pilot had two or more within reach about a third of the time; what they add there is
/// in [`ZONE_CASTS`].)
#[derive(Debug, Clone, Copy)]
struct CastPlay {
    /// Needles and coals that strike per cast, a wisp's strikes per second it is out (`lands`).
    lands: f64,
    /// Seconds a hand needs beyond the focus's own cadence.
    lag: f32,
    /// Share of the smoulders its foe stands in.
    stands: f64,
    /// Share of the lights a special still has the foe in.
    catches: f64,
    /// Share of the casts made in the air (`air`).
    airborne: f64,
    /// Glow at which it cashes in.
    pour: f32,
}

/// The measured habits, by class: zones, bosses, bosses from afar.
const CASTS: [(WeaponClass, [CastPlay; 3]); 3] = [
    (
        WeaponClass::Wisplamp,
        [
            CastPlay {
                lands: 0.9,
                lag: 0.2,
                stands: 1.0,
                catches: 0.75,
                airborne: 0.2,
                pour: 86.0,
            },
            CastPlay {
                lands: 1.82,
                lag: 0.2,
                stands: 1.0,
                catches: 0.9,
                airborne: 0.17,
                pour: 86.0,
            },
            CastPlay {
                lands: 1.74,
                lag: 0.2,
                stands: 1.0,
                catches: 0.9,
                airborne: 0.17,
                pour: 86.0,
            },
        ],
    ),
    (
        WeaponClass::Spindle,
        [
            CastPlay {
                lands: 0.73,
                lag: 0.25,
                stands: 1.0,
                catches: 0.8,
                airborne: 0.42,
                pour: 86.0,
            },
            CastPlay {
                lands: 0.87,
                lag: 0.25,
                stands: 1.0,
                catches: 1.0,
                airborne: 0.2,
                pour: 86.0,
            },
            CastPlay {
                lands: 0.83,
                lag: 0.25,
                stands: 1.0,
                catches: 1.0,
                airborne: 0.2,
                pour: 86.0,
            },
        ],
    ),
    (
        WeaponClass::Censer,
        [
            CastPlay {
                lands: 0.69,
                lag: 0.15,
                stands: 0.6,
                catches: 0.6,
                airborne: 0.25,
                pour: 80.0,
            },
            CastPlay {
                lands: 0.84,
                lag: 0.15,
                stands: 0.68,
                catches: 0.75,
                airborne: 0.2,
                pour: 80.0,
            },
            CastPlay {
                lands: 0.8,
                lag: 0.15,
                stands: 0.65,
                catches: 0.7,
                airborne: 0.2,
                pour: 80.0,
            },
        ],
    ),
];

impl CastPlay {
    fn of(class: WeaponClass, stance: Stance) -> Self {
        let (_, p) = CASTS.iter().find(|(c, _)| *c == class).expect("a focus");
        p[stance as usize]
    }
}

/// What is done with the glow. (A lamp let go in the gold bursts: there [`Glowing::Ride`] is
/// letting go as soon as it is bright.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glowing {
    /// Never into the gold, no special.
    Steady,
    /// The special as soon as everything is lit, gold or not.
    Early,
    /// Up into the gold and held there, no special.
    Ride,
    /// Up to near the top, then the special.
    Pour,
    /// Without a look at the meter: it goes out again and again.
    Gutter,
}

pub const GLOWINGS: [Glowing; 5] = [
    Glowing::Steady,
    Glowing::Early,
    Glowing::Ride,
    Glowing::Pour,
    Glowing::Gutter,
];

/// Every way to deal with the glow and its sustained damage (in plain hits per second), and the
/// share of it the special does.
pub fn glowings(c: &Character, r: &Bonuses, stance: Stance) -> Vec<(Glowing, f64, f64)> {
    let Some(class) = c.wielded().filter(|k| k.is_magic()) else {
        return Vec::new();
    };
    let p = c.combat();
    GLOWINGS
        .into_iter()
        .map(|g| {
            let (v, special) = tended(class, &p, r, stance, g);
            (g, v.damage, special / v.damage.max(1e-9))
        })
        .collect()
}

/// Sustained casting with the game's own glow (`magic::Focus`); a competent player finds the best
/// of the [`Glowing`]s.
fn casting(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
) -> Volley {
    use super::magic::Tune;
    let d = super::magic_build::tuned(class, r);
    let tune = Tune::new(class, p, 1.0, 0.0);
    let key = format!("{:?}", (class, stance, d, tune, p.special_pct));
    once(key, || {
        // (The other two are only there to be worse: `the_gold_is_where_to_be`.)
        [Glowing::Early, Glowing::Ride, Glowing::Pour]
            .into_iter()
            .map(|g| tended(class, p, r, stance, g).0)
            .max_by(|a, b| a.damage.total_cmp(&b.damage))
            .unwrap_or_default()
    })
}

fn tended(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
    way: Glowing,
) -> (Volley, f64) {
    use super::magic::{Focus, Trigger, Tune, pull_pct};
    // (Coarse and short: relic choices ask for this hundreds of times.)
    const DT: f32 = 1.0 / 30.0;
    const TICKS: u32 = 30 * 60;
    let d = super::magic_build::tuned(class, r).expect("a focus");
    let f = &d.focus;
    let play = CastPlay::of(class, stance);
    let tune = Tune::new(class, p, 1.0, 0.0);
    let lamp = class == WeaponClass::Wisplamp;
    let power = f64::from(kit().special(class).power * p.special_pct) / 10_000.0;
    let own = f64::from(f.cast_pct) / 100.0;
    let cap = f64::from(tune.lights);
    let brink = super::magic::MAX_GLOW - 3.0;
    let mut s = Focus::default();
    let mut out = Volley::default();
    let mut poured = 0.0;
    // Lights: (seconds left, how much of one it is: casts that miss light nothing).
    let mut lit: Vec<(f32, f64)> = Vec::new();
    let (mut wait, mut bite, mut held) = (0.0f32, 0.0f32, false);
    let mut resting = false;
    for _ in 0..TICKS {
        wait -= DT;
        lit.iter_mut().for_each(|l| l.0 -= DT);
        lit.retain(|l| l.0 > 0.0);
        let lights: f64 = lit.iter().map(|l| l.1).sum();
        let glow = s.glow.cur;
        let gold = d.glow.bright_from;
        let mut t = Trigger {
            free: true,
            lit: lights > 0.3 || s.wisp_out(),
            ..Trigger::default()
        };
        if lamp {
            let home = match way {
                Glowing::Steady | Glowing::Early => glow >= gold - 4.0,
                Glowing::Ride => glow >= gold + 1.0,
                Glowing::Pour => glow >= play.pour,
                Glowing::Gutter => false,
            };
            if s.wisp_out() {
                t.held = !home;
                resting = home;
            } else {
                // (Called home warm, it waits until the lamp has cooled.)
                resting &= glow > 15.0;
                wait = if s.ready() { wait } else { play.lag };
                t.held = !resting && wait <= 0.0;
            }
        } else {
            wait = if s.ready() { wait } else { play.lag };
            let next = glow + f.glow;
            let special = match way {
                Glowing::Early => lights + play.lands >= cap - 0.5,
                Glowing::Pour => next >= play.pour && lights >= 1.0,
                _ => false,
            };
            let cast = match way {
                Glowing::Steady => next < gold,
                Glowing::Gutter => true,
                _ => next < brink,
            };
            t.pressed = !held && wait <= 0.0 && s.ready() && cast;
            held = if held {
                !s.charged(f)
            } else {
                t.pressed && special
            };
            t.held = held;
        }
        let bright = f64::from(s.glow.damage_pct(&d.glow)) / 100.0;
        let e = s.step(class, &d, &tune, t, DT);
        if e.cast && !lamp {
            out.damage += own * bright * play.lands;
            out.hits += play.lands;
            // A new knot holds the whole thread anew; a coal lies wherever it fell.
            let weight = if class == WeaponClass::Spindle {
                lit.iter_mut().for_each(|l| l.0 = f.light_secs);
                play.lands
            } else {
                play.stands
            };
            if lit.len() >= usize::from(tune.lights) {
                lit.remove(0);
            }
            lit.push((f.light_secs, weight));
        }
        if s.wisp_out() {
            let strikes = play.lands * f64::from(tune.rate * DT);
            out.damage += own * bright * strikes;
            out.hits += strikes;
        }
        // (`n` whole lights under one foe: `magic::stacked_pct`.)
        let stacked = |n: f64| n.min(1.0) + f64::from(f.more_pct) / 100.0 * (n - 1.0).max(0.0);
        bite -= DT;
        if class == WeaponClass::Censer && bite <= 0.0 && !lit.is_empty() {
            bite = f.tick_secs;
            let n = lit.iter().map(|l| l.1).sum();
            out.damage += f64::from(f.tick_pct) / 100.0 * bright * stacked(n);
            out.hits += 0.35 * lights.min(1.0);
        }
        if let Some((strength, gold)) = e.special {
            let glow = 1.0
                + if gold {
                    f64::from(d.glow.bright_pct) / 100.0
                } else {
                    0.0
                };
            let caught = match class {
                WeaponClass::Wisplamp => play.catches,
                WeaponClass::Spindle => lights * play.catches * f64::from(pull_pct(1, 1)) / 100.0,
                _ => stacked(lights * play.catches / play.stands),
            };
            let burst = power * f64::from(strength) * glow * caught;
            poured += burst;
            out.damage += burst;
            out.hits += play.catches;
            out.heavy += play.catches;
            lit.clear();
        }
    }
    let secs = f64::from(TICKS as f32 * DT);
    let v = Volley {
        damage: out.damage / secs,
        hits: out.hits / secs,
        heavy: out.heavy / secs,
    };
    (v, poured / secs)
}

/// Zones: harm done to a foe per second from the first hit to its last breath, ranged over melee
/// for the same weapon damage on paper (`foe_dps`). (What a shooter saves on the way from foe to
/// foe is not in it, see docs/RANGED.md.)
const ZONE_SHOTS: f64 = 1.15;
/// The same for the focuses (wisplamp, spindle, censer), with what they do to others nearby in
/// it: a burst among several, echoes, foes that share a fire. (The pilot's harm per second was 1.29,
/// 1.29 and 1.07 of the blade's over four zones, single runs +-30%: these lie on the careful side.)
const ZONE_CASTS: [f64; 3] = [1.35, 1.1, 0.95];
/// Abilities and statuses in zones against the perfect bar (as on bosses; not measured apart).
const ZONE_KIT: f64 = 0.33;

/// DPS as a person gets it out of `c` in a boss fight (`key`) or, `None`, in a zone: the
/// model's numbers times the measured shares. Judge melee against ranged with this;
/// [`dps`] is the same character on paper.
pub fn played(c: &Character, worn: &[u16], key: Option<&str>, stance: Stance) -> f64 {
    let mut c = c.clone();
    c.kit.relics = worn
        .iter()
        .map(|n| Item::new(RELIC_ITEM_BASE + n, 1))
        .collect();
    let b = c.bonuses();
    let o = basic_in(&c, &b, stance);
    let ranged = c.wielded().is_some_and(WeaponClass::is_ranged);
    let family = c
        .wielded()
        .and_then(|w| WeaponClass::MAGIC.iter().position(|m| *m == w));
    let weapon = o.dps - o.dot;
    let kit = abilities(&c, &b, &o) + o.dot;
    let Some(key) = key else {
        let share = match family {
            Some(i) => ZONE_CASTS[i],
            None if ranged => ZONE_SHOTS,
            None => 1.0,
        };
        return weapon * share + kit * ZONE_KIT;
    };
    let f = BOSS_FIGHTS
        .iter()
        .find(|f| f.key == remembered(key))
        .unwrap_or(&BOSS_FIGHTS[0]);
    if ranged {
        let hide = kind_id_for_key(key).map_or(100, |id| enemy_def(id).shot_pct);
        weapon * f.shots * f64::from(hide) / 100.0 + kit * f.shot_kit
    } else if family.is_some() {
        let hide = kind_id_for_key(key).map_or(100, |id| enemy_def(id).cast_hide());
        weapon * f.casts * f64::from(hide) / 100.0 + kit * f.cast_kit
    } else {
        weapon / ACCURACY * f.swings + kit * f.swing_kit
    }
}

impl Play {
    fn of(class: WeaponClass, stance: Stance) -> Self {
        let (_, p) = PLAY
            .iter()
            .find(|(c, _)| *c == class)
            .expect("a ranged class");
        p[stance as usize]
    }

    /// Share of shots loosed fleet: in the air, or just out of a dash.
    fn fleet(&self, d: &super::ranged::RangedDef) -> f64 {
        let dashed = f64::from(d.fleet_secs) / self.dash_every;
        self.airborne + (1.0 - self.airborne) * dashed.min(1.0)
    }

    /// Average damage of a landed shot at `draw`, 1 = the weapon's plain hit.
    fn worth(&self, d: &super::ranged::RangedDef, draw: f32, reach: f32) -> f64 {
        let at = |fleet, travelled, bounces| {
            let pct = super::ranged::damage_pct(d, draw, fleet, reach, travelled, bounces);
            f64::from(pct) / 100.0
        };
        let mix = |share: f64, yes: f64, no: f64| share * yes + (1.0 - share) * no;
        self.distances
            .iter()
            .map(|&(share, x)| {
                let plain = mix(self.skipped, at(false, x, 1), at(false, x, 0));
                let fleet = mix(self.skipped, at(true, x, 1), at(true, x, 0));
                share * mix(self.fleet(d), fleet, plain)
            })
            .sum()
    }
}

/// Damage per second in units of one plain hit, hits and heavy hits per second.
#[derive(Debug, Clone, Copy, Default)]
struct Volley {
    damage: f64,
    hits: f64,
    heavy: f64,
}

/// What is loosed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shots {
    Taps,
    /// Nothing but full draws.
    Specials,
    /// A full draw off the full quiver, then taps down to the finisher.
    Mixed,
}

/// When: every shot as it comes back, or the quiver emptied, then left alone (you move) until
/// it is full again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rhythm {
    Trickle,
    Volleys,
}

/// The plausible ways to shoot, each with its sustained damage (in plain hits per second).
pub fn ways(c: &Character, r: &Bonuses, stance: Stance) -> Vec<(Shots, Rhythm, f64)> {
    let Some(class) = c.wielded().filter(|k| k.is_ranged()) else {
        return Vec::new();
    };
    let p = c.combat();
    all_ways()
        .map(|(s, w)| (s, w, habit(class, &p, r, stance, s, w).damage))
        .collect()
}

fn all_ways() -> impl Iterator<Item = (Shots, Rhythm)> {
    [Shots::Taps, Shots::Specials, Shots::Mixed]
        .into_iter()
        .flat_map(|s| [(s, Rhythm::Trickle), (s, Rhythm::Volleys)])
}

/// Sustained shooting: two minutes with the game's own quiver and draw (`ranged::Shooter`);
/// a competent player finds the best of the [`ways`].
fn shooting(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
) -> Volley {
    use super::ranged::Tune;
    // (All that [`habit`] looks at: most relics change none of it.)
    let d = super::ranged_build::tuned(class, r);
    let hand = (p.weapon.finisher_pct, p.special_pct);
    let key = format!(
        "{:?}",
        (class, stance, d, Tune::new(class, p, 1.0, 0.0), hand)
    );
    once(key, || {
        all_ways()
            .map(|(s, w)| habit(class, p, r, stance, s, w))
            .max_by(|a, b| a.damage.total_cmp(&b.damage))
            .unwrap_or_default()
    })
}

/// What two minutes of shooting or casting came to, kept by everything it depends on (`key`): choosing
/// relics asks for the same ones hundreds of times.
fn once(key: String, play: impl FnOnce() -> Volley) -> Volley {
    static KEPT: Mutex<BTreeMap<String, Volley>> = Mutex::new(BTreeMap::new());
    let kept = || KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(v) = kept().get(&key) {
        return *v;
    }
    let v = play();
    kept().insert(key, v);
    v
}

fn habit(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
    shots: Shots,
    rhythm: Rhythm,
) -> Volley {
    use super::ranged::{Shooter, Trigger, Tune};
    const DT: f32 = 1.0 / 60.0;
    const TICKS: u32 = 60 * 120;
    /// A dash and getting back on aim.
    const DASH: f32 = 0.25;
    let d = super::ranged_build::tuned(class, r).expect("a ranged class");
    let play = Play::of(class, stance);
    let tune = Tune::new(class, p, 1.0, 0.0);
    let power = f64::from(kit().special(class).power * p.special_pct) / 10_000.0;
    let mut s = Shooter::new(tune.capacity);
    let mut out = Volley::default();
    let (mut dashing, mut to_dash, mut refunds) = (0.0f32, play.dash_every, 0.0f64);
    let (mut holding, mut shooting) = (false, true);
    for tick in 0..TICKS {
        to_dash -= f64::from(DT);
        dashing -= DT;
        let dashed = to_dash <= 0.0 && !holding;
        if dashed {
            to_dash = play.dash_every;
            dashing = DASH;
        }
        if s.quiver.cur == s.quiver.cap {
            shooting = true;
        }
        let act = shooting && dashing <= 0.0;
        let pressed = act && !holding && s.ready();
        let draw = match shots {
            Shots::Taps => false,
            Shots::Specials => true,
            Shots::Mixed => holding || s.quiver.cur == s.quiver.cap,
        };
        holding = draw && (holding || pressed) && !s.full(&d);
        let t = Trigger {
            pressed,
            held: holding,
            free: dashing <= 0.0,
            dashed,
            // (Spread evenly: one tick in so many.)
            still: f64::from(tick % 20) < play.still * 20.0,
            ..Trigger::default()
        };
        let Some(l) = s.step(&d, &tune, t, DT).loose else {
            continue;
        };
        if s.quiver.cur == 0 {
            shooting = rhythm == Rhythm::Trickle;
        }
        let one = play.accuracy * play.worth(&d, l.draw, tune.reach);
        if l.full {
            let fan = if l.count > 1 {
                play.fan_lands * f64::from(l.count) / f64::from(d.special.count)
            } else {
                1.0
            };
            // A burst reaches some of those the stone itself missed (its splinters spare
            // whoever the stone struck, so they add nothing on one target).
            let caught = if d.special.burst_shards > 0 {
                1.0 + play.burst_catches * (1.0 - play.accuracy) / play.accuracy
            } else {
                1.0
            };
            out.damage += one * power * fan * caught;
            out.hits += play.accuracy * fan * caught;
            out.heavy += play.accuracy * caught;
        } else {
            let finisher = if l.last { p.weapon.finisher_pct } else { 100 };
            out.damage += one * f64::from(finisher) / 100.0;
            out.hits += play.accuracy;
        }
        refunds += play.accuracy * play.skipped * f64::from(d.bounce_refund);
        if refunds >= 1.0 {
            refunds -= 1.0;
            s.quiver.give(1);
        }
    }
    let secs = f64::from(TICKS) / 60.0;
    Volley {
        damage: play.pace * out.damage / secs,
        hits: play.pace * out.hits / secs,
        heavy: play.pace * out.heavy / secs,
    }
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
/// (A down-shot bounces nobody: pogo kindle is melee's.)
pub fn abilities(c: &Character, r: &Bonuses, o: &Output) -> f64 {
    let k = &kit().kindle;
    let pogo = if c.wielded().is_some_and(WeaponClass::is_far) {
        0.0
    } else {
        POGO * f64::from(k.per_pogo + r.pogo_kindle as f32)
    };
    let mut kindle = (o.hits * (f64::from(k.per_hit) + pogo)
        + o.heavy * f64::from(k.per_heavy - k.per_hit))
        * f64::from(100 + r.kindle_on_hit_pct)
        / 100.0;
    // A focus's hits limn: the ability strikes the light out and does more (nearly every time:
    // the light lasts longer than it takes to come back).
    let struck = c.wielded().is_some_and(WeaponClass::is_magic);
    let limned = kit().status_by_kind(StatusKind::Limned);
    let light = match limned.filter(|_| struck) {
        Some(d) => 1.0 + 0.9 * f64::from(d.magnitude + r.limn_pct) / 100.0,
        None => 1.0,
    };
    let mut dps = 0.0;
    for (_, dmg, cost, cd) in ability_options(c, r).into_iter().take(3) {
        let casts = (1.0 / cd).min(kindle / cost.max(1.0));
        kindle -= casts * cost;
        dps += casts * dmg * light;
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
    dps_in(c, worn, Stance::Ordinary)
}

/// [`dps`] for a way of fighting.
pub fn dps_in(c: &Character, worn: &[u16], stance: Stance) -> (f64, f64) {
    let mut c = c.clone();
    c.kit.relics = worn
        .iter()
        .map(|n| Item::new(RELIC_ITEM_BASE + n, 1))
        .collect();
    let b = c.bonuses();
    let o = basic_in(&c, &b, stance);
    (o.dps, abilities(&c, &b, &o))
}

/// Greedy best damage relic set (slots from Total level, stacking and exclusions) of those anyone
/// comes by: what only a mini-boss brings is no part of a typical character.
pub fn best_relics(c: &Character) -> Vec<u16> {
    best_relics_of(c, |r| r.drop > 0 || r.shop.is_some())
}

/// [`best_relics`] of the relics `may` lets through.
pub fn best_relics_of(c: &Character, may: impl Fn(&RelicDef) -> bool) -> Vec<u16> {
    let slots = c.relic_slots();
    let mut worn: Vec<u16> = Vec::new();
    for _ in 0..slots {
        let mut best: Option<(f64, u16)> = None;
        for r in kit().relics.iter().filter(|r| may(r)) {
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
        return match def.counts_as() {
            "soughmother" => 0.5,
            "kilnwraith" => 0.65,
            // It walks the floor, but its surges lift everyone off it.
            "falselight" => 0.8,
            // It walks too, but half of its arena is heavy while it tips.
            "counterpoise" => 0.8,
            // It stands and holds things up; phase 3 runs the room.
            "caretaker" => 0.8,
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
        // Plumbless: a glintwing hangs high until it has shot, a lacuna folds away, a hob's back
        // and top turn hits (its front is soft), a hulk's ring wants stepping out of, a splicer hides behind others
        // (and what it ties takes less); a thudkin is in the air as often as not.
        "thudkin" => 0.8,
        "glintwing" => 0.65,
        "lacuna" => 0.75,
        "lintelhob" => 0.75,
        "lodehulk" => 0.85,
        "splicer" => 0.7,
        "assayer" => 0.8,
        // Mini-bosses: blows ring off one or the other, some hang or fly (between the kinds; the
        // fights themselves are in `enemy_ai/champion`).
        _ if def.is_mini() => 0.8,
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
    catalog()
        .kinds
        .iter()
        .filter(|d| d.is_boss())
        .map(|d| {
            let level = b.zone_level(super::balance::arena(&d.key));
            let hp = f64::from(catalog().level_scaling.hp(d.hp, level)) / uptime(&d.key);
            (d.key.clone(), hp, level)
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Named gear (docs/NAMED_GEAR.md)
// ---------------------------------------------------------------------------------------------

/// What a named piece's effect adds to its wearer's weapon damage, percent, in the hands of somebody who
/// plays it: worked out from [`named::fight`]'s numbers and the habits above (a dash every 3.5 s, three
/// swings of five within reach, one blow in three from the air), and checked against the pilot's fights
/// with it (docs/GAMEPLAY.md, "Named gear, measured").
pub fn named_gain(p: named::Power, class: WeaponClass) -> f64 {
    use named::Power as P;
    use named::fight as f;
    let rate = ACCURACY / f64::from(class.params().cooldown);
    let share = |pct: i32| f64::from(pct) / 100.0;
    // (A share of blows at one worth, the rest at another.)
    let mix =
        |part: f64, a: i32, b: i32| 100.0 * (part * share(a) + (1.0 - part) * share(b)) - 100.0;
    // Something worth `pct` of a blow every `secs`.
    let every = |secs: f64, pct: f64| pct / (secs * rate);
    const DASH: f64 = 3.5;
    match p {
        // Three swings beside the shade, half of them where the foe stands.
        P::Shade => every(DASH, 1.5 * f64::from(f::SHADE_PCT)),
        // One blow in six comes after a wait there was anyway.
        P::Pause => mix(1.0 / 6.0, f::PAUSE_PCT, f::HASTY_PCT),
        P::CellarDoor => every(2.6, 72.0),
        P::ArmsLength => mix(0.6, f::TIP_PCT, f::CLOSE_PCT),
        // Five blows, then a charged one (2.2 blows) that collects them, in 2.4 s.
        P::SmallPrint => every(
            2.4,
            2.2 * ACCURACY * f64::from(f::SLIP_PCT) * f64::from(f::MAX_SLIPS) * 0.8,
        ),
        // Once a combo, out and back, two ways of three meet somebody.
        P::RoundTrip => 1.3 * f64::from(f::AXE_PCT) / (3.0 * ACCURACY),
        // The last quarter falls at once: a third less work on ordinary foes.
        P::LastStraw => 100.0 * share(f::STRAW_PCT) / (1.0 - 0.8 * share(f::STRAW_BELOW)) - 100.0,
        // The third that misses comes back, and into the quiver.
        P::Homesick => 0.35 * f64::from(f::HOMESICK_PCT) * 0.7 + 8.0,
        P::RunningRepairs => 12.0,
        P::KnockOn => 0.45 * f64::from(f::KNOCK_PCT),
        P::HandMeDown => 8.0,
        // Armour.
        P::Duster => every(DASH * 1.4, f64::from(f::DUSTER_PCT)),
        P::EchoCoat => every(6.0, f64::from(f::ECHO_PCT)),
        P::HeavyWelcome => every(12.0, f64::from(f::WELCOME_PCT)),
        P::Stilts | P::Prompter => 3.0,
        P::CueCloak => 2.0,
        P::Juggler => 2.0,
        // One blow in six fells something, half the time with another foe near.
        P::LongShadow => f64::from(f::REACH_PCT) / 12.0,
        // A shot in the pocket every six seconds, among foes of which some shoot: what it does more than one
        // that is sent back at once (`parry_damage_mul`).
        P::DeepPockets => every(6.0, f64::from(f::POCKET_PCT - 150)),
        // An elite every other minute, a burst or a guard from it.
        P::CandleThief => 1.0,
        _ => 0.0,
    }
}

/// The same for a set, two pieces and four.
pub fn set_gain(s: named::SetId, four: bool, class: WeaponClass) -> f64 {
    use named::SetId as S;
    use named::fight as f;
    let rate = ACCURACY / f64::from(class.params().cooldown);
    match (s, four) {
        (S::NightDoor, false) | (S::Sickroom, _) => 0.0,
        // A shell every 18 s that breaks among two.
        (S::NightDoor, true) => f64::from(f::SHELL_BURST_PCT) / (18.0 * rate),
        // A light every five seconds that somebody's blow strikes out for 60 % more.
        (S::CallAnswer, false) => 60.0 / (5.0 * rate),
        (S::CallAnswer, true) => 60.0 / (4.0 * rate) + 3.0,
        // One blow in three from the air, two to three on top of each other.
        (S::Featherweight, false) => 0.5 * 2.5 * f64::from(f::LIFT_PCT),
        (S::Featherweight, true) => 0.5 * 2.5 * f64::from(f::LIFT_PCT) + 104.0 / (6.0 * rate),
        // A late dodge every six seconds.
        (S::CloseShave, _) => 100.0 / (6.0 * rate),
    }
}

/// Damage per second of `c` with what its named pieces do, over that without, as a factor.
pub fn named_factor(c: &Character) -> f64 {
    let Some(class) = c.wielded() else {
        return 1.0;
    };
    let w = c.named_worn();
    let own: f64 = named::pieces()
        .iter()
        .filter(|p| w.has(p.power))
        .map(|p| named_gain(p.power, class))
        .sum();
    let sets: f64 = named::SetId::ALL
        .into_iter()
        .filter(|s| w.two(*s))
        .map(|s| set_gain(s, w.four(s), class))
        .sum();
    1.0 + (own + sets) / 100.0
}

/// Puts named piece `id` on `c`, made at item level `ilvl` and upgraded.
pub fn wear_named(
    c: &mut Character,
    id: u16,
    (ilvl, upgrades): (u16, u16),
    rng: &mut Rng,
) -> EquipSlot {
    let mut it = named::made(id, ilvl, rng).expect("a named piece");
    it.ilvl = ilvl + upgrades;
    it.upgrades = upgrades as u8;
    let slot = it.def().and_then(|d| d.equip_slot()).expect("gear");
    c.equipment.insert(slot, it);
    slot
}
