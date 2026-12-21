//! Balance simulation (test only): plays out the expected income and XP of farming the zone
//! that fits each character level from 1 to 44 (through the Cinderworks, act 3), using the real loot rolls, prices, XP curve and
//! the real zone files, and asserts the curves stay within the bounds in `balance.json`'s `sim`
//! block. Run with `cargo test -p coop-client balance_sim -- --nocapture` to see the table.

use std::path::Path;

use coop_protocol::Rarity;

use super::balance::{Balance, balance};
use super::bounties;
use super::enemy_ai::enemy_def;
use super::items::{Item, RED_TONIC};
use super::loot::{Drop, KillCtx, Rng, roll_kill_in};
use super::world::WorldDef;
use crate::nodes::sheet_sprite::enemy_kind_id as kind_id_for_key;

/// One farmable zone.
struct Farm {
    id: String,
    level: u16,
    biome: &'static str,
    kinds: Vec<String>,
}

/// Expected numbers for a character of one level.
#[derive(Debug)]
struct Row {
    level: u16,
    zone: String,
    xp_per_kill: f64,
    kills_to_level: f64,
    coins_per_kill: f64,
    kills_per_clear: f64,
}

impl Row {
    fn income_per_clear(&self) -> f64 {
        self.coins_per_kill * self.kills_per_clear
    }
}

fn farms() -> Vec<Farm> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let w = WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")));
    let b = balance();
    let mut out: Vec<Farm> = w
        .zones
        .values()
        .filter_map(|z| {
            // Boss arenas are not farms (one long fight, its own loot burst).
            let kinds: Vec<String> = z
                .enemy_spawns()
                .into_iter()
                .map(|(k, _)| k)
                .filter(|k| kind_id_for_key(k).is_none_or(|id| !enemy_def(id).is_boss()))
                .collect();
            // A single guard over a treasure nook is not a farm either.
            (kinds.len() >= 2).then(|| Farm {
                id: z.id.clone(),
                level: b.zone_level(&z.id),
                biome: z.biome.id(),
                kinds,
            })
        })
        .collect();
    out.sort_by_key(|f| f.level);
    out
}

/// Expected coin value of a kill: coins + what the drops sell for.
fn coins_per_kill(b: &Balance, rng: &mut Rng, farm: &Farm, level: u16, kills: u32) -> f64 {
    let mut total = 0u64;
    for n in 0..kills {
        let kind = &farm.kinds[n as usize % farm.kinds.len()];
        // Enemies are the zone's level (`balance.json` `zone_levels`).
        let enemy_level = farm.level;
        let ctx = KillCtx {
            kind: Some(kind),
            biome: Some(farm.biome),
            zone_level: farm.level,
            elite: false,
        };
        for d in roll_kill_in(rng, enemy_level, level, &ctx) {
            total += u64::from(match d {
                Drop::Coins(c) => c,
                Drop::Item(it) => b.sell_price(&it),
            });
        }
    }
    total as f64 / f64::from(kills)
}

/// Highest character level simulated (the act-3 zones go up to level 42).
const SIM_MAX: u16 = 44;

fn simulate() -> Vec<Row> {
    let b = balance();
    let farms = farms();
    assert!(!farms.is_empty());
    let mut rng = Rng::new(0xBA1A);
    (1..=SIM_MAX)
        .map(|level| {
            let farm = farms
                .iter()
                .rev()
                .find(|f| f.level <= level)
                .unwrap_or(&farms[0]);
            let base_xp: f64 = farm
                .kinds
                .iter()
                .map(|k| f64::from(kind_id_for_key(k).map_or(12, |id| enemy_def(id).xp)))
                .sum::<f64>()
                / farm.kinds.len() as f64;
            let xp_per_kill = f64::from(b.kill_xp(base_xp as u32, farm.level));
            Row {
                level,
                zone: farm.id.clone(),
                xp_per_kill,
                kills_to_level: f64::from(b.xp_to_next(level)) / xp_per_kill,
                coins_per_kill: coins_per_kill(b, &mut rng, farm, level, 3_000),
                kills_per_clear: farm.kinds.len() as f64,
            }
        })
        .collect()
}

fn full_upgrade_coins(b: &Balance, ilvl: u16) -> u32 {
    let mut it = Item::new(101, 1);
    it.ilvl = ilvl;
    let mut total = 0;
    while let Some(c) = b.upgrade_cost(&it) {
        total += c.coins;
        // Materials, at their shop value.
        total += c
            .items
            .iter()
            .map(|(d, n)| b.material_value(*d) * u32::from(*n))
            .sum::<u32>();
        it.upgrades += 1;
        it.ilvl += 1;
    }
    total
}

fn within(v: f64, (lo, hi): (f64, f64), what: &str, level: u16) {
    assert!(
        (lo..=hi).contains(&v),
        "level {level}: {what} = {v:.2}, expected {lo}..={hi} (tune data/balance.json)"
    );
}

#[test]
fn balance_curves_stay_sane() {
    let b = balance();
    let s = &b.sim;
    let rows = simulate();
    let mut seconds = 0.0;
    eprintln!("lvl zone              xp/kill kills/lvl coins/kill clear$  unc$  upg$  bounty$");
    for r in &rows {
        let unc = {
            let mut it = Item::new(101, 1);
            it.ilvl = r.level;
            it.rarity = Rarity::Uncommon;
            f64::from(b.buy_price(&it, r.level))
        };
        let upgrade = f64::from(full_upgrade_coins(b, r.level));
        let bounty = f64::from(b.bounty_reward(r.level).0);
        let tonic = f64::from(b.buy_price(&Item::new(RED_TONIC, 1), r.level));
        eprintln!(
            "{:>3} {:<17} {:>7.1} {:>9.1} {:>10.1} {:>6.0} {:>5.0} {:>5.0} {:>7.0}",
            r.level,
            r.zone,
            r.xp_per_kill,
            r.kills_to_level,
            r.coins_per_kill,
            r.income_per_clear(),
            unc,
            upgrade,
            bounty
        );
        if r.level < SIM_MAX {
            within(
                r.kills_to_level,
                (s.min_kills_per_level, s.max_kills_per_level),
                "kills per level",
                r.level,
            );
        }
        if r.level < 30 {
            seconds += r.kills_to_level * s.kill_seconds;
        }
        let clear = r.income_per_clear();
        within(
            unc / clear,
            s.uncommon_price_clears,
            "uncommon gear price in clears",
            r.level,
        );
        within(
            tonic / r.coins_per_kill,
            s.tonic_price_kills,
            "tonic price in kills",
            r.level,
        );
        within(
            upgrade / clear,
            s.full_upgrade_clears,
            "full +N upgrade in clears",
            r.level,
        );
        within(
            bounty / clear,
            s.bounty_reward_clears,
            "bounty reward in clears",
            r.level,
        );
    }
    // Every act-3 kind is farmed somewhere in the simulated range.
    for k in ["anvilback", "slagworm", "cinderpot", "sparkmite"] {
        assert!(
            farms()
                .iter()
                .any(|f| f.level < SIM_MAX && f.kinds.iter().any(|x| x == k)),
            "{k} is not in any simulated farm"
        );
    }
    let hours = seconds / 3600.0;
    eprintln!("time to level 30: {hours:.1} h of steady killing");
    assert!(hours <= s.max_hours_to_30, "{hours:.1} h to reach level 30");
    assert!(hours >= 0.5, "levelling is too fast ({hours:.1} h)");
}

#[test]
fn curves_are_monotonic() {
    let b = balance();
    for l in 1..30u16 {
        assert!(b.xp_to_next(l + 1) > b.xp_to_next(l));
        assert!(b.gear_value(l + 1, Rarity::Common) > b.gear_value(l, Rarity::Common));
        assert!(b.bounty_reward(l + 1).0 > b.bounty_reward(l).0);
        assert!(full_upgrade_coins(b, l + 1) > full_upgrade_coins(b, l));
    }
    // Selling never pays more than buying.
    for r in [Rarity::Common, Rarity::Rare, Rarity::Legendary] {
        let mut it = Item::new(205, 1);
        it.rarity = r;
        it.ilvl = 10;
        assert!(b.sell_price(&it) * 2 < b.buy_price(&it, 10));
    }
    // Bounty boards hand out sane goals for every day.
    for d in 0..50 {
        for o in bounties::offers("sim", d) {
            assert!(o.goal.target() <= 20);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Time to kill: basic swings vs. swings + abilities + relics
// ---------------------------------------------------------------------------------------------

mod ttk {
    use coop_protocol::{EquipSlot, Rarity};

    use super::super::character::Character;
    use super::super::enemy_ai::{catalog, enemy_def};
    use super::super::items::{Item, roll_affixes};
    use super::super::kit::ability::{Caster, ability_damage, cooldown, cost};
    use super::super::kit::data::{AbilityKind, StatusKind, kit};
    use super::super::kit::relic::{RelicBonuses, bonuses, can_wear};
    use super::super::stats::{Attributes, Stat};
    use crate::nodes::sheet_sprite::enemy_kind_id as kind_id_for_key;

    /// Share of swings that connect, airborne share of hits, pogo share of hits.
    const ACCURACY: f64 = 0.65;
    const AIRBORNE: f64 = 0.3;
    const POGO: f64 = 0.15;

    /// A typical character of `level`: points split evenly, uncommon gear of its level.
    pub fn typical(level: u16) -> Character {
        let mut c = Character::new("Sim");
        c.level = level;
        let pts = (level - 1) * 3;
        c.attributes = Attributes {
            might: pts / 3 + pts % 3,
            vigor: pts / 3,
            agility: pts / 3,
        };
        for (slot, def) in [
            (EquipSlot::Weapon, 101),
            (EquipSlot::Head, 201),
            (EquipSlot::Body, 301),
            (EquipSlot::Legs, 401),
        ] {
            let mut it = Item::new(def, 1);
            it.rarity = Rarity::Uncommon;
            it.ilvl = level;
            let mut k = u32::from(level);
            it.affixes = roll_affixes(Rarity::Uncommon, level, |n| {
                k = k.wrapping_mul(2_654_435_761).wrapping_add(7);
                k % n
            });
            c.equipment.insert(slot, it);
        }
        c
    }

    /// Basic-swing DPS (expected crits, accuracy, combo finishers) and swings per second.
    pub fn basic(c: &Character, r: &RelicBonuses) -> (f64, f64) {
        let p = c.combat();
        let crit = f64::from(p.crit_pct.min(75)) / 100.0;
        let combo = f64::from(p.weapon.combo.max(1));
        let finisher = if p.weapon.combo > 1 {
            (f64::from(p.weapon.finisher_pct) / 100.0 - 1.0) / combo
        } else {
            0.0
        };
        let hit = f64::from(p.hit_damage(false)) * (1.0 + crit) * (1.0 + finisher);
        let rate = ACCURACY / f64::from(p.weapon.cooldown);
        let relic = 1.0
            + AIRBORNE * f64::from(r.airborne_damage_pct) / 100.0
            + POGO * f64::from(r.pogo_damage_pct) / 100.0;
        // Relic on-hit DoTs (burn 15% Attack x 6 ticks, poison 10% x 5).
        let attack = f64::from(p.attack);
        let dot = f64::from(r.on_hit_burn) / 100.0 * attack * 0.15 * 6.0
            + f64::from(r.on_hit_poison) / 100.0 * attack * 0.10 * 5.0;
        ((hit * relic + dot) * rate, rate)
    }

    /// Ability DPS for `c` with relics `r`: kindle income from hits spent on the most
    /// kindle-efficient damage abilities obtainable at its level (cooldowns respected).
    pub fn abilities(c: &Character, r: &RelicBonuses, swings_per_sec: f64) -> f64 {
        let p = c.combat();
        let caster = Caster {
            attack: p.attack,
            max_hp: p.max_hp,
            defence: p.defence,
            dash_pct: c.stats().get(Stat::DashCooldown),
        };
        let k = &kit().kindle;
        let mut kindle = swings_per_sec
            * (f64::from(k.per_hit) + POGO * f64::from(k.per_pogo + r.pogo_kindle as f32))
            * f64::from(100 + r.kindle_on_hit_pct)
            / 100.0;
        let mut options: Vec<(f64, f64, f64)> = kit()
            .abilities
            .iter()
            .filter(|a| a.kind.is_offensive() && a.power > 0)
            .filter(|a| {
                a.unlock.level.is_some_and(|l| l <= c.level)
                    || (a.unlock.drop > 0 && a.unlock.min_level <= c.level)
                    || (a.unlock.shop.is_some() && a.unlock.shop_level <= c.level)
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
                // Abilities hit less reliably than they're cast.
                let dmg = dmg * 0.8;
                (
                    dmg,
                    f64::from(cost(a, r)),
                    f64::from(cooldown(a, &caster, r)),
                )
            })
            .collect();
        options.sort_by(|a, b| (b.0 / b.1.max(1.0)).total_cmp(&(a.0 / a.1.max(1.0))));
        let mut dps = 0.0;
        for (dmg, cost, cd) in options.into_iter().take(3) {
            let casts = (1.0 / cd).min(kindle / cost.max(1.0));
            kindle -= casts * cost;
            dps += casts * dmg;
            // Ability hits refill a little.
            kindle += casts * f64::from(k.per_ability_hit);
        }
        dps
    }

    /// Greedy best damage relic set for `c` (respecting slots, stacking and exclusions).
    pub fn best_relics(c: &Character) -> Vec<u16> {
        let slots = kit().relic_slots_at(c.level);
        let mut worn: Vec<u16> = Vec::new();
        for _ in 0..slots {
            let mut best: Option<(f64, u16)> = None;
            for r in &kit().relics {
                if can_wear(&worn, r.num, slots, c.level).is_err() {
                    continue;
                }
                let mut set = worn.clone();
                set.push(r.num);
                let v = total(c, &bonuses(&set));
                if best.is_none_or(|(b, _)| v > b) {
                    best = Some((v, r.num));
                }
            }
            match best {
                Some((_, n)) => worn.push(n),
                None => break,
            }
        }
        worn
    }

    pub fn total(c: &Character, r: &RelicBonuses) -> f64 {
        let mut c = c.clone();
        // Stat relics count through the character's stats.
        c.kit.relics = Vec::new();
        let (b, rate) = basic_with_stats(&c, r);
        b + abilities(&c, r, rate)
    }

    fn basic_with_stats(c: &Character, r: &RelicBonuses) -> (f64, f64) {
        let mut c = c.clone();
        // Fold relic stats into the attributes' effect by temporarily wearing nothing and
        // adding the stat bonus to the crit/attack the profile sees.
        let crit = r.stats.get(Stat::Crit);
        if crit > 0 {
            c.attributes.agility += crit as u16;
        }
        basic(&c, r)
    }

    /// Average base HP of the farm's kinds at the farm level.
    pub fn enemy_hp(kinds: &[String], level: u16) -> f64 {
        let ls = &catalog().level_scaling;
        let total: f64 = kinds
            .iter()
            .map(|k| f64::from(ls.hp(kind_id_for_key(k).map_or(40, |id| enemy_def(id).hp), level)))
            .sum();
        total / kinds.len().max(1) as f64
    }
}

#[test]
fn time_to_kill_stays_sane_with_abilities_and_relics() {
    let b = balance();
    let s = &b.sim;
    let farms = farms();
    let mut hours = 0.0;
    eprintln!("lvl zone              hp   ttk(basic) ttk(kit)  mult  relics");
    for level in 1..=30u16 {
        let farm = farms
            .iter()
            .rev()
            .find(|f| f.level <= level)
            .unwrap_or(&farms[0]);
        let c = ttk::typical(level);
        let none = crate::logic::kit::relic::RelicBonuses::default();
        let (basic, _) = ttk::basic(&c, &none);
        let worn = ttk::best_relics(&c);
        let r = crate::logic::kit::relic::bonuses(&worn);
        let full = ttk::total(&c, &r);
        let hp = ttk::enemy_hp(&farm.kinds, farm.level);
        let (t0, t1) = (hp / basic, hp / full);
        let mult = full / basic;
        let names: Vec<&str> = worn
            .iter()
            .filter_map(|n| crate::logic::kit::kit().relic_by_num(*n))
            .map(|r| r.id.as_str())
            .collect();
        eprintln!(
            "{level:>3} {:<17} {hp:>4.0} {t0:>10.1} {t1:>8.1} {mult:>5.2}  {}",
            farm.id,
            names.join(",")
        );
        within(t0, s.ttk_seconds, "time to kill (basic swings)", level);
        within(
            t1,
            s.ttk_seconds,
            "time to kill (abilities + relics)",
            level,
        );
        within(mult, s.kit_dps_mult, "kit DPS multiplier", level);
        if level < 30 {
            let xp = f64::from(
                b.kill_xp(
                    (farm
                        .kinds
                        .iter()
                        .map(|k| kind_id_for_key(k).map_or(12, |id| enemy_def(id).xp))
                        .sum::<u32>() as usize
                        / farm.kinds.len()) as u32,
                    farm.level,
                ),
            );
            let kills = f64::from(b.xp_to_next(level)) / xp;
            hours += kills * (t1 + s.kill_overhead_seconds) / 3600.0;
        }
    }
    eprintln!("time to level 30 at the modelled kill speed: {hours:.1} h");
    assert!(
        (0.5..=s.max_hours_to_30).contains(&hours),
        "{hours:.1} h to level 30 at the modelled kill speed"
    );
}
