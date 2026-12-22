//! The balance model: the "typical character" of a Combat level, its damage per second with
//! relics and abilities, and enemy / boss effective HP. The balance simulation
//! (`balance_sim.rs`, tests) checks its numbers against `balance.json`; the pilot's
//! `--pilot-level` preset (`pilot/preset.rs`) equips the same relics and ability bar, so
//! measurements and the simulation assume the same character.

#![allow(dead_code)]

use coop_protocol::{EquipSlot, Rarity};

use super::character::Character;
use super::enemy_ai::{catalog, enemy_def};
use super::items::{ITEM_DB, Item, roll_affixes};
use super::kit::RELIC_ITEM_BASE;
use super::kit::ability::{Caster, ability_damage, cooldown, cost};
use super::kit::data::{AbilityKind, StatusKind, kit};
use super::kit::relic::{Bonuses, can_wear};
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

/// Uncommon gear of item level `ilvl` (plain weapon of `class`, helm, coat, boots).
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

/// A typical character for a zone of `level`: its core skills at that level (at most the
/// cap), the others at half, every tree spent in its default order (the same shape the
/// old-save migration produces), uncommon gear of the zone's level.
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

/// A character with these skills, gear of its Combat level and trees spent.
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
}

/// [`basic`] for a way of fighting (melee knows only one).
pub fn basic_in(c: &Character, r: &Bonuses, stance: Stance) -> Output {
    let p = c.combat();
    let crit = f64::from(p.crit_pct.min(75)) / 100.0;
    if let Some(class) = c.wielded().filter(|k| k.is_ranged()) {
        let v = shooting(class, &p, r, stance);
        let one = f64::from(p.hit_damage(false)) * (1.0 - crit)
            + f64::from(p.hit_damage(true)) * crit;
        let play = Play::of(class, stance);
        let relic = 1.0 + play.airborne * f64::from(r.airborne_damage_pct) / 100.0;
        return Output {
            dps: one * v.damage * relic + on_hit_dot(f64::from(p.attack), r) * v.hits,
            hits: v.hits,
            heavy: v.heavy,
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
    Output {
        dps: (hit * relic + on_hit_dot(f64::from(p.attack), r)) * rate,
        hits: rate,
        heavy: 0.0,
    }
}

/// Expected damage of on-hit DoTs per hit (burn 15% Attack x 6 ticks, poison 10% x 5).
fn on_hit_dot(attack: f64, r: &Bonuses) -> f64 {
    f64::from(r.on_hit_burn) / 100.0 * attack * 0.15 * 6.0
        + f64::from(r.on_hit_poison) / 100.0 * attack * 0.10 * 5.0
}

/// How a fight is fought with a ranged weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    /// Foes at every distance, some of them on top of you.
    Ordinary,
    /// Always as far away as the weapon carries (a boss played for safety).
    Safe,
}

/// Assumptions about the person shooting: one target at a time (what an arrow pierces, a
/// fan's outer arrows or a burst's bystanders add is not counted), nobody plays the family's
/// habit all the time.
struct Play {
    /// Share of loosed shots that land.
    accuracy: f64,
    /// Shots of one full-draw special that land on the target, given it is aimed true.
    special_lands: f64,
    /// Share of shots with the family's sweet spot (fleet, far away, one bounce).
    sweet: f64,
    /// Damage left to distance (falloff, too close), averaged over the shots.
    distance: f64,
    dashes_per_sec: f64,
    /// Share of the time spent standing still.
    still: f64,
    airborne: f64,
}

impl Play {
    fn of(class: WeaponClass, stance: Stance) -> Self {
        let safe = stance == Stance::Safe;
        let d = super::ranged::ranged(class).expect("a ranged class");
        match class {
            // Straight, quick, helped by the widest assist but one; most dashes are for the
            // legs, not the quiver. From safety every arrow flies well into its falloff.
            WeaponClass::Bow => {
                let falloff = 1.0 - f64::from(d.far_pct) / 100.0;
                Self {
                    accuracy: if safe { 0.62 } else { 0.72 },
                    special_lands: if safe { 1.0 } else { 1.7 },
                    sweet: 0.45,
                    distance: 1.0 - falloff * if safe { 0.5 } else { 0.1 },
                    dashes_per_sec: if safe { 0.25 } else { 0.3 },
                    still: 0.2,
                    airborne: AIRBORNE,
                }
            }
            // Aimed shots; rooms are rarely long enough for the far mark unless you make them.
            // A safe player hurries: shots are pushed or put off by what flies back.
            WeaponClass::Arbalest => {
                let near = 1.0 - f64::from(d.near_pct) / 100.0;
                Self {
                    accuracy: if safe { 0.62 } else { 0.78 },
                    special_lands: 1.0,
                    sweet: if safe { 0.7 } else { 0.3 },
                    distance: 1.0 - near * if safe { 0.0 } else { 0.2 },
                    dashes_per_sec: 0.2,
                    still: if safe { 0.25 } else { 0.4 },
                    airborne: 0.1,
                }
            }
            // Arcs miss more, and a stone that skips first is half luck.
            _ => Self {
                accuracy: if safe { 0.55 } else { 0.64 },
                special_lands: 1.0,
                sweet: if safe { 0.3 } else { 0.4 },
                distance: 1.0,
                dashes_per_sec: 0.2,
                still: 0.2,
                airborne: 0.2,
            },
        }
    }
}

/// Damage per second in units of one ordinary hit, hits and heavy hits per second.
#[derive(Debug, Clone, Copy, Default)]
struct Volley {
    damage: f64,
    hits: f64,
    heavy: f64,
}

/// Sustained shooting: a minute of loosing, drawing and refilling with the wielder's own
/// numbers (`ranged_build::tuned`), the best of the simple habits: tap or full draw, as
/// soon as there is a shot or only with a full quiver.
fn shooting(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
) -> Volley {
    let full = p.weapon.combo.max(1);
    let mut best = Volley::default();
    for draw in [false, true] {
        for wait_for in [1, full] {
            let v = habit(class, p, r, stance, draw, wait_for);
            if std::env::var_os("HABIT").is_some() {
                eprintln!("  {class:?} {stance:?} draw={draw} wait={wait_for}: {v:.2?}");
            }
            if v.damage > best.damage {
                best = v;
            }
        }
    }
    best
}

fn habit(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
    draw: bool,
    wait_for: u8,
) -> Volley {
    const DT: f64 = 0.01;
    const SECS: f64 = 60.0;
    let d = super::ranged_build::tuned(class, r).expect("a ranged class");
    let play = Play::of(class, stance);
    let power = f64::from(kit().special(class).power) / 100.0 * f64::from(p.special_pct) / 100.0;
    let sweet = match class {
        WeaponClass::Bow => d.fleet_pct,
        WeaponClass::Arbalest => d.sweet_pct - 100,
        _ => d.bounce_damage_pct,
    };
    let mult = play.accuracy * play.distance * (1.0 + play.sweet * f64::from(sweet) / 100.0);
    let quiver = f64::from(p.weapon.combo.max(1));
    let refill = f64::from(d.refill_secs) / (1.0 + play.still * f64::from(d.still_refill_pct) / 100.0);
    let mut out = Volley::default();
    // (Fractions of a shot from refunds add up in `q` like the refill's own progress.)
    let (mut q, mut since, mut busy, mut waiting) = (quiver, 0.0, 0.0, false);
    let mut t = 0.0;
    while t < SECS {
        t += DT;
        since += DT;
        busy -= DT;
        if since >= f64::from(d.refill_delay) {
            q += DT / refill;
        }
        q = (q + DT * play.dashes_per_sec * f64::from(d.dash_refund)).min(quiver);
        waiting &= q + 1e-6 < f64::from(wait_for);
        if busy > 0.0 || waiting || q + 1e-6 < 1.0 {
            continue;
        }
        if draw {
            // (The draw is part of the time to the next one; the shot is worth the same.)
            let cost = f64::from(d.special.cost).min(q.floor());
            let share = if d.special.count > 1 {
                (cost / f64::from(d.special.count)).min(1.0)
            } else {
                1.0
            };
            let lands = play.special_lands * share;
            out.damage += mult * power * lands;
            out.hits += play.accuracy * lands;
            out.heavy += play.accuracy;
            q -= cost;
            busy = f64::from(p.weapon.cooldown.max(d.draw_secs));
        } else {
            let last = p.weapon.combo > 1 && q < 2.0;
            let finisher = if last {
                f64::from(p.weapon.finisher_pct) / 100.0
            } else {
                1.0
            };
            out.damage += mult * finisher * f64::from(d.min_power_pct) / 100.0;
            out.hits += play.accuracy;
            q -= 1.0;
            busy = f64::from(p.weapon.cooldown);
        }
        q += play.accuracy * play.sweet * f64::from(d.bounce_refund);
        since = 0.0;
        if q < 1.0 {
            waiting = true;
        }
    }
    Volley {
        damage: out.damage / SECS,
        hits: out.hits / SECS,
        heavy: out.heavy / SECS,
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
    let pogo = if c.wielded().is_some_and(WeaponClass::is_ranged) {
        0.0
    } else {
        POGO * f64::from(k.per_pogo + r.pogo_kindle as f32)
    };
    let mut kindle = (o.hits * (f64::from(k.per_hit) + pogo)
        + o.heavy * f64::from(k.per_heavy - k.per_hit))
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
