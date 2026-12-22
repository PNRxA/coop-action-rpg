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
        let one =
            f64::from(p.hit_damage(false)) * (1.0 - crit) + f64::from(p.hit_damage(true)) * crit;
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

/// Assumptions about the person shooting. One target at a time: what an arrow pierces, a
/// fan's outer arrows or splinters add on others is not counted, and nobody plays the
/// family's habit all the time.
struct Play {
    /// Share of loosed shots that land.
    accuracy: f64,
    /// Shots of a full Fantail that find the same target.
    fan_lands: f64,
    /// Share of missed Shatterstones whose burst still catches the target.
    burst_catches: f64,
    /// Where the targets are: (share of shots, distance flown).
    distances: &'static [(f64, f32)],
    /// Share of shots loosed fleet (in the air, just out of a dash).
    fleet: f64,
    /// Share of landed shots that skipped (once) on the way.
    skipped: f64,
    /// Seconds between dashes (each also breaks a draw, so they fall between the shots).
    dash_every: f64,
    /// Share of the time spent standing still.
    still: f64,
    /// Share of shots loosed in the air (the relics' airborne damage).
    airborne: f64,
}

impl Play {
    fn of(class: WeaponClass, stance: Stance) -> Self {
        let safe = stance == Stance::Safe;
        match class {
            // Straight and quick; most dashes are for the legs, not the quiver. From safety
            // every arrow flies deep into its falloff, but dodging keeps you fleet. (`Safe`
            // is for bosses: wide targets, hence no family misses very much more.)
            WeaponClass::Bow => Self {
                accuracy: if safe { 0.68 } else { 0.72 },
                fan_lands: if safe { 1.0 } else { 1.7 },
                burst_catches: 0.0,
                distances: if safe {
                    &[(1.0, 190.0)]
                } else {
                    &[(0.6, 80.0), (0.25, 140.0), (0.15, 180.0)]
                },
                fleet: if safe { 0.6 } else { 0.45 },
                skipped: 0.0,
                dash_every: 3.5,
                still: 0.2,
                airborne: AIRBORNE,
            },
            // Aimed shots; rooms are rarely long enough for the far mark. A safe player has
            // it nearly always, but hurries: shots are pushed or put off by what flies back.
            WeaponClass::Arbalest => Self {
                accuracy: if safe { 0.64 } else { 0.78 },
                fan_lands: 1.0,
                burst_catches: 0.0,
                distances: if safe {
                    &[(0.2, 120.0), (0.8, 280.0)]
                } else {
                    &[(0.2, 45.0), (0.5, 110.0), (0.3, 190.0)]
                },
                fleet: 0.0,
                skipped: 0.0,
                dash_every: if safe { 3.0 } else { 4.0 },
                still: if safe { 0.25 } else { 0.4 },
                airborne: 0.1,
            },
            // Arcs miss more, and a stone that skips first is half luck.
            _ => Self {
                accuracy: if safe { 0.58 } else { 0.64 },
                fan_lands: 1.0,
                burst_catches: 0.25,
                distances: &[(1.0, 120.0)],
                fleet: 0.0,
                skipped: if safe { 0.35 } else { 0.4 },
                dash_every: 4.0,
                still: 0.2,
                airborne: 0.2,
            },
        }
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
                share * mix(self.fleet, fleet, plain)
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

/// Sustained shooting: a minute with the game's own quiver and draw (`ranged::Shooter`), the
/// best of the simple habits: tap or full draw, as soon as there is a shot or in volleys from
/// a full quiver.
fn shooting(
    class: WeaponClass,
    p: &super::stats::CombatProfile,
    r: &Bonuses,
    stance: Stance,
) -> Volley {
    let mut best = Volley::default();
    for draw in [false, true] {
        for volleys in [false, true] {
            let v = habit(class, p, r, stance, draw, volleys);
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
    volleys: bool,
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
        holding = if draw {
            (holding || pressed) && !s.full(&d)
        } else {
            false
        };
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
            shooting = !volleys;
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
        damage: out.damage / secs,
        hits: out.hits / secs,
        heavy: out.heavy / secs,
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
