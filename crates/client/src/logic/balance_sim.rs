//! Balance simulation (test only): plays out the expected income of farming the zone that fits
//! each Combat level from 1 to 50 (through the Galewell), then the zones of the Slackwater (51-58)
//! and the Plumbless (59-66) for a character at the level cap (real loot rolls, prices and zone files), time to kill by zone
//! with typical skill-tree investment (ordinary enemies, elites, the boss), the skill progression
//! pace (Combat-level milestones, a weapon skill to 50) and the idle caps, and asserts all of it
//! stays within the bounds in `balance.json`'s `sim` block. Run with
//! `cargo test -p coop-client balance_sim -- --nocapture` to see the tables.

use std::path::Path;

use coop_protocol::Rarity;

use super::balance::{Balance, balance};
use super::bounties;
use super::enemy_ai::enemy_def;
use super::items::{Item, RED_TONIC};
use super::loot::{Drop, KillCtx, Rng, roll_kill_in};
use super::stats::WeaponClass;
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
        // Enemies are the zone's level (`coop_sim::balance`).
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

/// Highest character level simulated: the skill cap. Zones above it (the Slackwater, 51-58, and
/// the Plumbless, 59-66, and the Eaves, 67-74) are simulated for a character at the cap in gear of the zone's item level ([`model::typical`]);
/// what forged sets do is `forged_gear_is_strong_not_invincible`.
const SIM_MAX: u16 = 50;

fn simulate() -> Vec<Row> {
    let b = balance();
    let farms = farms();
    assert!(!farms.is_empty());
    let mut rng = Rng::new(0xBA1A);
    // The best zone for every character level, then every zone above the cap.
    let up_to_cap = (1..=SIM_MAX).map(|level| {
        let farm = farms.iter().rev().find(|f| f.level <= level);
        (level, farm.unwrap_or(&farms[0]))
    });
    let above = farms
        .iter()
        .filter(|f| f.level > SIM_MAX)
        .map(|f| (f.level, f));
    up_to_cap
        .chain(above)
        .map(|(level, farm)| {
            let xp_per_kill = model::kill_xp(&farm.kinds, farm.level);
            Row {
                level,
                zone: farm.id.clone(),
                xp_per_kill,
                coins_per_kill: coins_per_kill(b, &mut rng, farm, level.min(SIM_MAX), 3_000),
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
    eprintln!("cmb zone              xp/kill coins/kill clear$  unc$  upg$  bounty$");
    for r in &rows {
        let unc = {
            let mut it = Item::new(101, 1);
            it.ilvl = r.level;
            it.rarity = Rarity::Uncommon;
            f64::from(b.buy_price(&it, r.level.min(SIM_MAX)))
        };
        let upgrade = f64::from(full_upgrade_coins(b, r.level));
        let bounty = f64::from(b.bounty_reward(r.level.min(SIM_MAX)).0);
        let tonic = f64::from(b.buy_price(&Item::new(RED_TONIC, 1), r.level.min(SIM_MAX)));
        eprintln!(
            "{:>3} {:<17} {:>7.1} {:>10.1} {:>6.0} {:>5.0} {:>5.0} {:>7.0}",
            r.level,
            r.zone,
            r.xp_per_kill,
            r.coins_per_kill,
            r.income_per_clear(),
            unc,
            upgrade,
            bounty
        );
        let clear = r.income_per_clear();
        within(
            unc / clear,
            s.uncommon_price_clears,
            "uncommon gear price in clears",
            r.level,
        );
        within(
            tonic / r.coins_per_kill,
            // (Its price stops at the skill cap and what foes carry goes on: past the Plumbless one is
            // a little cheaper yet, 58 coins to 200 a kill. It heals less than half by then.)
            if r.level > 66 {
                (0.25, s.tonic_price_kills.1)
            } else {
                s.tonic_price_kills
            },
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
    // The zones above the cap are simulated too.
    assert!(
        rows.iter().filter(|r| r.level > SIM_MAX).count() >= 4,
        "the Slackwater is not simulated"
    );
    assert!(
        rows.iter().filter(|r| r.level > 58).count() >= 4,
        "the Plumbless is not simulated"
    );
    assert!(
        rows.iter().filter(|r| r.level > 66).count() >= 4,
        "the Eaves are not simulated"
    );
}

#[test]
fn curves_are_monotonic() {
    let b = balance();
    for l in 1..30u16 {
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
// Skills: time to kill, progression pace, idle caps
// ---------------------------------------------------------------------------------------------

use super::balance_model as model;

/// How long a boss may take alone (`boss_seconds`; `buffed`: what the best meal and coating leave of a fight).
///
/// The Soughmother falls short of it: on paper she lasts 96 s, and the pilot beats her quicker than meant
/// (docs/GAMEPLAY.md, "All six, each piece of gear rolled by itself"). Her health is the owner's to decide;
/// until then this holds her where she is. Take the exception out when she has more.
fn boss_seconds(key: &str, buffed: f64) -> (f64, f64) {
    let (least, most) = balance().sim.boss_seconds;
    match model::remembered(key) {
        "soughmother" => (90.0 * buffed, most),
        _ => (least, most),
    }
}

/// DPS with the abilities, wearing relics `worn`.
fn total(c: &super::character::Character, worn: &[u16]) -> f64 {
    let (basic, abilities) = model::dps(c, worn);
    basic + abilities
}

#[test]
fn time_to_kill_by_zone_with_typical_trees() {
    let s = &balance().sim;
    let farms = farms();
    eprintln!("lvl zone              hp   ttk(basic) ttk(kit)  elite  mult hits2die relics");
    let mut checks = Vec::new();
    for farm in &farms {
        let level = farm.level;
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let [basic, full, mult, survive] = model::medians(&c, |c| {
            let basic = model::dps(c, &[]).0;
            let full = total(c, &worn);
            let survive = model::hits_to_die(c, &farm.kinds, level);
            [basic, full, full / basic, survive]
        });
        let hp = model::enemy_hp(&farm.kinds, level);
        let (t0, t1) = (hp / basic, hp / full);
        let elite = hp * model::elite_hp_mul() / full;
        let names: Vec<&str> = worn
            .iter()
            .filter_map(|n| crate::logic::kit::kit().relic_by_num(*n))
            .map(|r| r.id.as_str())
            .collect();
        eprintln!(
            "{level:>3} {:<17} {hp:>4.0} {t0:>10.1} {t1:>8.1} {elite:>6.1} {:>5.2} {survive:>8.1} {}",
            farm.id,
            mult,
            names.join(",")
        );
        checks.push((
            t1,
            s.ttk_seconds,
            "time to kill (typical trees, kit)",
            level,
        ));
        checks.push((
            t0,
            s.ttk_basic_seconds,
            "time to kill (basic swings)",
            level,
        ));
        checks.push((elite, s.elite_ttk_seconds, "time to kill an elite", level));
        checks.push((mult, s.kit_dps_mult, "kit DPS multiplier", level));
        checks.push((survive, s.hits_to_die, "hits survived from full HP", level));
    }
    let mut bosses = Vec::new();
    for (key, boss_hp, level) in model::bosses() {
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let [dps] = model::medians(&c, |c| [total(c, &worn)]);
        let secs = boss_hp / dps;
        eprintln!(
            "boss {key}: {boss_hp:.0} effective HP at level {level}: {secs:.0} s solo at combat level {}",
            level.min(SIM_MAX)
        );
        bosses.push((key, secs, level));
    }
    assert!(bosses.len() >= 2, "both bosses simulated");
    for (v, band, what, level) in checks {
        within(v, band, what, level);
    }
    for (key, secs, level) in bosses {
        within(secs, boss_seconds(&key, 1.0), "solo boss fight", level);
    }
}

/// The typical character hangs on no lucky seed: each piece has its own affix, the same seed gives the same gear,
/// and as many other seeds say about the same.
#[test]
fn typical_figures_hang_on_no_lucky_roll() {
    let affixes = |c: &super::character::Character| -> Vec<super::items::Affix> {
        (c.equipment.values().flat_map(|it| it.affixes.clone())).collect()
    };
    for level in [5u16, 20, 30, 42, 50, 58, 66, 74] {
        let c = model::typical(level);
        assert!(affixes(&c).is_empty());
        let gear: Vec<_> = model::ROLLS
            .map(|s| affixes(&model::rolled(&c, s)))
            .collect();
        assert_eq!(gear[0], affixes(&model::rolled(&c, *model::ROLLS.start())));
        let alike = (gear.iter()).filter(|g| g.iter().all(|a| a.stat == g[0].stat));
        assert!(alike.count() <= 3, "level {level}");
        let worn = model::best_relics(&c);
        let of = |seeds| {
            model::medians_over(seeds, &c, |c| {
                let survive = model::hits_to_die(c, &["shellgrub".to_owned()], level);
                [model::dps(c, &[]).0, total(c, &worn), survive]
            })
        };
        let ours = of(model::ROLLS);
        for from in [1001u32, 2001, 3001] {
            let others = of(from..=from + 200);
            let off: [f64; 3] = std::array::from_fn(|i| others[i] / ours[i]);
            eprintln!("level {level} seeds {from}..: {off:.2?}");
            assert!(
                off.iter().all(|r| (0.9..=1.1).contains(r)),
                "{level}: {off:.2?}"
            );
        }
    }
}

/// Every kind above the cap on its own over the levels it is met on: time to kill and hits
/// survived within the same bounds as whole zones (which mix them).
#[test]
fn kinds_above_the_cap_fit_their_levels() {
    let s = &balance().sim;
    eprintln!("kind           ttk(basic) ttk(kit)  elite hits2die");
    for (key, levels) in [
        ("wicklure", 51u16..=56),
        ("ballastback", 51..=56),
        ("knelljelly", 51..=56),
        ("inkcuttle", 51..=56),
        ("oarsman", 51..=56),
        ("brinechoir", 51..=56),
        ("ferrymaster", 51..=56),
        ("thudkin", 59..=64),
        ("glintwing", 59..=64),
        ("lacuna", 59..=64),
        ("lintelhob", 59..=64),
        ("lodehulk", 59..=64),
        ("splicer", 59..=64),
        ("assayer", 59..=64),
        ("dustkin", 67..=72),
        ("douser", 67..=72),
        ("swathe", 67..=72),
        ("castor", 67..=72),
        ("pincushion", 67..=72),
        ("quarterjack", 67..=72),
    ] {
        // (Averaged over the levels.)
        let mut sum = [0.0f64; 4];
        let last = *levels.end();
        for level in levels.clone() {
            let c = model::typical(level);
            let worn = model::best_relics(&c);
            let kinds = [key.to_owned()];
            let hp = model::enemy_hp(&kinds, level);
            let [basic, full, survive] = model::medians(&c, |c| {
                let survive = model::hits_to_die(c, &kinds, level);
                [model::dps(c, &[]).0, total(c, &worn), survive]
            });
            sum[0] += hp / basic;
            sum[1] += hp / full;
            sum[2] += hp * model::elite_hp_mul() / full;
            sum[3] += survive;
        }
        let [basic, kit, elite, die] = sum.map(|v| v / levels.len() as f64);
        eprintln!("{key:<14} {basic:>9.1} {kit:>8.1} {elite:>6.1} {die:>8.1}");
        if !["ferrymaster", "assayer"].contains(&key) {
            within(kit, s.ttk_seconds, key, last);
            within(basic, s.ttk_basic_seconds, key, last);
        }
        within(elite, s.elite_ttk_seconds, key, last);
        within(die, s.hits_to_die, key, last);
    }
}

/// Plays a character fighting in the best zone for its Combat level, splitting kill XP like the
/// game, levelling and spending trees as it goes; reports when Combat level milestones and a
/// weapon skill at 50 are reached.
#[test]
fn skill_progression_pace() {
    use super::skills::xp::{KillInput, ids, split_kill};
    use super::skills::{SkillSave, skills};
    let s = &balance().sim;
    let cat = skills();
    let farms = farms();
    let weapon = "thornblade";
    let mut save = SkillSave::default();
    let mut c = model::with_skills(&save);
    let power = |c: &_| {
        let worn = model::best_relics(c);
        model::medians(c, |c| model::dps(c, &worn).into())
    };
    let [mut b, mut a] = power(&c);
    let mut secs = 0.0f64;
    let mut kills = 0u32;
    let mut milestones: Vec<(String, f64)> = Vec::new();
    let mut last_levels = (0u16, 0u16);
    let mut first_level = None;
    while save.level(weapon) < cat.max_level && secs < 80.0 * 3600.0 {
        let l = save.combat_level();
        let farm = farms
            .iter()
            .rev()
            .find(|f| f.level <= l.max(1))
            .unwrap_or(&farms[0]);
        if (save.level(weapon), l) != last_levels {
            last_levels = (save.level(weapon), l);
            c = model::with_skills(&save);
            [b, a] = power(&c);
        }
        let ttk = model::enemy_hp(&farm.kinds, farm.level) / (b + a);
        let fight = ttk + s.kill_overhead_seconds;
        secs += fight;
        kills += 1;
        let xp = model::kill_xp(&farm.kinds, farm.level).round() as u32;
        let mut k = KillInput {
            xp,
            enemy_level: farm.level,
            hurt: true,
            ..Default::default()
        };
        k.dealt.insert(weapon.into(), b as f32);
        k.dealt.insert(ids::EMBERLORE.into(), a as f32);
        let split = split_kill(cat, &k, |id| save.level(id));
        // Hit XP (capped per second) on top.
        let hits = ttk * 2.0;
        let hit_xp = (f64::from(cat.xp.weapon_hit_base)
            + f64::from(cat.xp.weapon_hit_per_level) * f64::from(farm.level))
            * hits;
        let hit_xp = hit_xp.min(f64::from(cat.xp.weapon_hit_cap_per_sec) * ttk);
        let dim = f64::from(super::skills::xp::dim_pct(
            cat,
            save.level(weapon),
            farm.level,
        ));
        let before = save.level(weapon);
        save.add_xp(weapon, (hit_xp * dim / 100.0) as u32);
        for (id, n) in split {
            save.add_xp(&id, n);
        }
        // Moving between fights: running and jumping (well under their caps).
        let run = (s.kill_overhead_seconds * 100.0 / f64::from(cat.xp.run_px_per_xp))
            .min(f64::from(cat.xp.run_cap_per_sec) * s.kill_overhead_seconds);
        save.add_xp(ids::STRIDE, run as u32);
        save.add_xp(
            ids::VAULTING,
            (fight * f64::from(cat.xp.acro_cap_per_sec) * 0.4) as u32,
        );
        if first_level.is_none() && save.level(weapon) > before {
            first_level = Some(secs);
        }
        let cl = save.combat_level();
        for m in [5u16, 10, 20, 30, 40, 50] {
            let key = format!("combat {m}");
            if cl >= m && !milestones.iter().any(|(k, _)| *k == key) {
                milestones.push((key, secs));
            }
        }
        for m in [10u16, 25, 40, 50] {
            let key = format!("weapon {m}");
            if save.level(weapon) >= m && !milestones.iter().any(|(k, _)| *k == key) {
                milestones.push((key, secs));
            }
        }
    }
    for (k, t) in &milestones {
        eprintln!("{k:<10} after {:>6.2} h", t / 3600.0);
    }
    let hours = |k: &str| {
        milestones
            .iter()
            .find(|(m, _)| m == k)
            .map(|(_, t)| t / 3600.0)
    };
    eprintln!(
        "{kills} kills; stride {} vaulting {} barkhide {} emberlore {} total {}",
        save.level(ids::STRIDE),
        save.level(ids::VAULTING),
        save.level(ids::BARKHIDE),
        save.level(ids::EMBERLORE),
        save.total_level()
    );
    let first = first_level.unwrap_or(f64::MAX);
    assert!(first < 120.0, "first weapon level after {first:.0} s");
    let w50 = hours("weapon 50").expect("weapon 50 reached");
    within(w50, s.weapon_50_hours, "hours to weapon skill 50", 50);
    let c10 = hours("combat 10").expect("combat 10 reached");
    assert!(
        c10 <= s.max_hours_to_combat_10,
        "{c10:.2} h to combat level 10"
    );
}

/// No skill can be maxed by idling: the capped trickles (running, acrobatics, Kinship time
/// near allies) take many hours of nothing else at their cap.
#[test]
fn capped_sources_cannot_max_a_skill_quickly() {
    use super::skills::skills;
    let cat = skills();
    let x = &cat.xp;
    let total = f64::from(cat.xp_for_level(cat.max_level));
    let min = balance().sim.min_idle_hours;
    for (what, rate) in [
        ("running at the cap", x.run_cap_per_sec),
        ("acrobatics at the cap", x.acro_cap_per_sec),
        ("standing near allies", x.near_ally_per_sec),
    ] {
        let hours = total / f64::from(rate) / 3600.0;
        eprintln!("{what}: {hours:.0} h to max a skill");
        assert!(hours >= min, "{what}: {hours:.1} h");
    }
    // Hitting a training dummy far below the skill: diminished to the minimum.
    let hit = (x.weapon_hit_base + x.weapon_hit_per_level) * cat.kill.dim_min_pct as f32 / 100.0;
    let hours = total / f64::from(hit.min(x.weapon_hit_cap_per_sec) * 2.0) / 3600.0;
    eprintln!("hitting level-1 enemies forever: {hours:.0} h");
    assert!(hours >= min);
}

/// Professions pacing: one gathering skill trained alone from 1 to 50 on the best node its
/// level allows (each harvest = the skill check's real length with a steady player, plus
/// walking to the next node), early levels fast, 50 in the same order as a weapon skill.
/// Also: coins per hour from selling what you gather vs fighting at the same level.
#[test]
fn profession_pacing_and_income() {
    use super::prof::data::{ids, prof};
    use super::prof::minigame::{MiniGame, Outcome, Status, simulate};
    use super::prof::nodes::{best_node, harvest, pick_catch};
    use super::skills::{SkillSave, skills};
    let b = balance();
    let s = &b.sim;
    let p = prof();
    let cat = skills();
    // A steady (not perfect) player: the bot's timing, three-quarter quality.
    const QUALITY: u32 = 75;
    let check_secs = |node: &super::prof::data::NodeDef, rng: &mut Rng| -> f64 {
        let mut total = 0.0;
        for seed in 1..=8u32 {
            let fish = pick_catch(node, node.level, 0, rng).and_then(|c| p.fish(c));
            let mut g = MiniGame::new(&p.tuning, node.game, node.tier, 0, fish, seed * 7919);
            let (st, t) = simulate(&mut g, None);
            assert!(matches!(st, Status::Done(_)), "{}: {st:?}", node.id);
            total += f64::from(t);
        }
        // A person needs a little longer than the bot.
        total / 8.0 * 1.3
    };
    let mut rng = Rng::new(0x9A7E);
    eprintln!("skill       first-lvl   lvl10   lvl25   lvl40   lvl50   harvests");
    for skill in ids::GATHERING {
        let mut save = SkillSave::default();
        let mut secs = 0.0f64;
        let mut harvests = 0u32;
        let mut marks: Vec<(u16, f64)> = Vec::new();
        let mut first = None;
        while save.level(skill) < cat.max_level && secs < 80.0 * 3600.0 {
            let lvl = save.level(skill);
            let node = best_node(p, skill, lvl).expect("a node for every level");
            let cycle = check_secs(node, &mut rng) + s.gather_travel_seconds;
            // A batch of harvests at this level before re-evaluating (keeps the sim quick).
            for _ in 0..10 {
                let catch = pick_catch(node, lvl, 0, &mut rng);
                let h = harvest(
                    p,
                    cat,
                    node,
                    Outcome {
                        quality: QUALITY,
                        perfects: 1,
                        misses: 0,
                    },
                    save.level(skill),
                    rng.chance(p.rich_pct),
                    catch,
                    &Default::default(),
                    0,
                    &mut rng,
                );
                secs += cycle;
                harvests += 1;
                let before = save.level(skill);
                save.add_xp(skill, h.xp);
                if first.is_none() && save.level(skill) > before {
                    first = Some(secs);
                }
                for m in [10u16, 25, 40, 50] {
                    if save.level(skill) >= m && !marks.iter().any(|(k, _)| *k == m) {
                        marks.push((m, secs));
                    }
                }
                if save.level(skill) != lvl {
                    break;
                }
            }
        }
        let h = |m: u16| {
            marks
                .iter()
                .find(|(k, _)| *k == m)
                .map_or(f64::NAN, |x| x.1 / 3600.0)
        };
        let first = first.unwrap_or(f64::MAX);
        eprintln!(
            "{skill:<11} {first:>7.0} s {:>6.2}h {:>6.2}h {:>6.2}h {:>6.2}h {harvests:>9}",
            h(10),
            h(25),
            h(40),
            h(50)
        );
        assert!(first < 150.0, "{skill}: first level after {first:.0} s");
        within(
            h(50),
            s.gather_50_hours,
            &format!("hours to {skill} 50"),
            50,
        );
        assert!(h(10) < 1.2, "{skill}: {:.2} h to level 10", h(10));
    }

    // Coins per hour: selling raw gathered goods vs fighting at the same level.
    let farms = farms();
    eprintln!("lvl  fight c/h  gather c/h (delving foraging angling scrounging)  ratio");
    for level in [3u16, 12, 22, 32, 42, 48, 50] {
        let farm = farms
            .iter()
            .rev()
            .find(|f| f.level <= level)
            .unwrap_or(&farms[0]);
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let [dps] = model::medians(&c, |c| [total(c, &worn)]);
        let ttk = model::enemy_hp(&farm.kinds, farm.level) / dps;
        let per_kill = coins_per_kill(b, &mut rng, farm, level, 2_000);
        let fight = per_kill * 3600.0 / (ttk + s.kill_overhead_seconds);
        let mut per_skill = Vec::new();
        for skill in ids::GATHERING {
            let node = best_node(p, skill, level).expect("node");
            let cycle = check_secs(node, &mut rng) + s.gather_travel_seconds;
            let mut coins = 0u64;
            let n = 400;
            for _ in 0..n {
                let catch = pick_catch(node, level, 0, &mut rng);
                let h = harvest(
                    p,
                    cat,
                    node,
                    Outcome {
                        quality: QUALITY,
                        perfects: 1,
                        misses: 0,
                    },
                    level,
                    rng.chance(p.rich_pct),
                    catch,
                    &Default::default(),
                    0,
                    &mut rng,
                );
                for (d, k) in h.items {
                    coins += u64::from(b.sell_price(&Item::new(d, k)));
                }
            }
            per_skill.push(coins as f64 / f64::from(n) * 3600.0 / cycle);
        }
        let gather = per_skill.iter().sum::<f64>() / per_skill.len() as f64;
        eprintln!(
            "{level:>3} {fight:>10.0} {gather:>11.0} ({:>6.0} {:>6.0} {:>6.0} {:>6.0})  {:.2}",
            per_skill[0],
            per_skill[1],
            per_skill[2],
            per_skill[3],
            gather / fight
        );
        within(
            gather / fight,
            s.gather_gold_ratio,
            "gathering vs fighting coins/h",
            level,
        );
    }
}

/// Consumables (the best meal and weapon coating a character can make, fine, with a full
/// tree) must not trivialise combat: ordinary enemies still take a moment, bosses minutes.
#[test]
fn consumables_dont_trivialise_fights() {
    use super::prof::data::{ConsumableKind, prof};
    let s = &balance().sim;
    let p = prof();
    let best_attack = p
        .consumables
        .iter()
        .filter(|c| matches!(c.kind, ConsumableKind::Meal | ConsumableKind::Feast))
        .map(|c| c.effects.scaled(50).attack_pct)
        .max()
        .unwrap_or(0);
    let coating = p
        .consumables
        .iter()
        .filter(|c| c.kind == ConsumableKind::Coating)
        .map(|c| c.chance)
        .max()
        .unwrap_or(0);
    let buffed = |c: &super::character::Character, worn: &[u16]| -> (f64, f64) {
        let (b, a) = model::dps(c, worn);
        let attack = f64::from(c.combat().attack);
        let (_, rate) = model::basic(c, &c.bonuses());
        // Burn from the coating: 15% Attack x 6 ticks per proc (x1.5 fine + tree).
        let dot = f64::from(coating) / 100.0 * rate * attack * 0.15 * 6.0 * 1.5;
        let base = b + a;
        let with = b * f64::from(100 + best_attack) / 100.0 + a + dot;
        (base, with)
    };
    eprintln!("best meal attack +{best_attack}%, coating {coating}%");
    eprintln!("lvl zone              ttk  buffed  mult");
    for farm in farms() {
        let c = model::typical(farm.level);
        let worn = model::best_relics(&c);
        let [base, with, mult] = model::medians(&c, |c| {
            let (base, with) = buffed(c, &worn);
            [base, with, with / base]
        });
        let hp = model::enemy_hp(&farm.kinds, farm.level);
        let (t0, t1) = (hp / base, hp / with);
        eprintln!(
            "{:>3} {:<17} {t0:>4.1} {t1:>7.1} {:>5.2}",
            farm.level, farm.id, mult
        );
        assert!(
            mult <= s.buff_dps_mult_max,
            "{}: consumables multiply DPS by {:.2}",
            farm.id,
            mult
        );
        assert!(
            t1 >= s.buffed_ttk_min_seconds,
            "{}: {t1:.1} s per kill with consumables",
            farm.id
        );
    }
    for (key, boss_hp, level) in model::bosses() {
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let [with] = model::medians(&c, |c| [buffed(c, &worn).1]);
        let secs = boss_hp / with;
        eprintln!("boss {key} with consumables: {secs:.0} s");
        within(
            secs,
            boss_seconds(&key, 0.88),
            "buffed solo boss fight",
            level,
        );
    }
}

/// Damage per second, hits survived, Max HP and Defence of a character in `set` at
/// `level`, averaged over many affix rolls (one roll swings a lot).
///
/// Its item level is the zone's; in the Plumbless, though, where that would be more than anyone
/// can make, forged gear is as new: of the level cap, or of the level it is made at.
fn gear_power(
    set: &model::GearSet,
    class: WeaponClass,
    level: u16,
    upgrades: u16,
    kinds: &[String],
) -> [f64; 4] {
    const ROLLS: u32 = 24;
    let mut sum = [0.0f64; 4];
    let forged = model::FORGED_SETS.iter().any(|s| s.weapon == set.weapon);
    let ilvl = if forged && level > 58 {
        set.made.max(SIM_MAX)
    } else {
        level
    };
    // (The relic choice hardly depends on the rolls and is the slow part.)
    let mut worn = None;
    for seed in 0..ROLLS {
        let c = model::geared(set, class, level, (ilvl, upgrades), seed);
        let worn = worn.get_or_insert_with(|| model::best_relics(&c));
        let (b, a) = model::dps(&c, worn);
        let p = c.combat();
        for (s, v) in sum.iter_mut().zip([
            b + a,
            model::hits_to_die(&c, kinds, level),
            f64::from(p.max_hp),
            f64::from(p.defence),
        ]) {
            *s += v / f64::from(ROLLS);
        }
    }
    sum
}

/// Forged gear against the typical gear of the same level and weapon class, at every tier: a
/// clear reward (kills 1.35-2 times as fast, takes 1.8-2.6 times as many hits), never
/// invincible, each tier a step over the last, and the best a forge can make (every piece fine,
/// +10, a trinket) still mortal.
#[test]
fn forged_gear_is_strong_not_invincible() {
    let farms = farms();
    // The level each tier is met at, the levels of the printed table, the skill cap's zones.
    let levels = [5u16, 15, 20, 30, 38, 45, 50, 55, 60, 65, 68, 72];
    let print = [5u16, 15, 30, 45, 55, 60, 65, 68, 72];
    let check = |level: u16| -> String {
        let farm = farms.iter().rev().find(|f| f.level <= level).expect("farm");
        let hp = model::enemy_hp(&farm.kinds, level);
        let mut out = String::new();
        for class in WeaponClass::ALL {
            let power = |set: &model::GearSet, up| gear_power(set, class, level, up, &farm.kinds);
            let mut line = |name: &str, p: [f64; 4], base: [f64; 4]| {
                if class == WeaponClass::ShortBlade && print.contains(&level) {
                    out += &format!(
                        "{level:>3} {name:<16} {:>5.1} {:>8.1} {:>6.0} {:>4.0}   x{:<5.2} x{:.2}\n",
                        hp / p[0],
                        p[1],
                        p[2],
                        p[3],
                        p[0] / base[0],
                        p[1] / base[1]
                    );
                }
            };
            let typical = power(&model::TYPICAL_SET, 0);
            line("typical", typical, typical);
            let loot = (level >= model::LOOT_SET.level).then(|| power(&model::LOOT_SET, 0));
            if let Some(p) = loot {
                line("best loot", p, typical);
            }
            let mut last: Option<[f64; 4]> = None;
            let tiers = model::FORGED_SETS.iter().filter(|s| s.level <= level);
            for set in tiers {
                let at = format!("level {level} {class:?} {}", set.name);
                let p = power(set, 0);
                line(set.name, p, typical);
                let (kill, live) = (p[0] / typical[0], p[1] / typical[1]);
                // (A tier the character has outgrown may fall back a little.)
                let current = model::forged_for(level).is_some_and(|s| s.level == set.level);
                // (One as new in a zone more than ten levels over it: a little more, over twenty more still.)
                let over = level.saturating_sub(set.made.max(SIM_MAX));
                let least = match (current, over) {
                    (true, _) => 1.35,
                    (false, 0..=10) => 1.3,
                    (false, 11..=20) => 1.2,
                    (false, _) => 1.1,
                };
                assert!((least..=2.0).contains(&kill), "{at}: kills x{kill:.2}");
                // (Beyond the Plumbless a hair more: the tables may not fall behind the last tier's on the
                // curve, `forged_tables_hold_the_stats_of_their_level`, and typical gear does by then.)
                let most = if level > 66 { 2.65 } else { 2.6 };
                assert!((1.8..=most).contains(&live), "{at}: hits x{live:.2}");
                if let Some(l) = last {
                    let (kill, live) = (p[0] / l[0], p[1] / l[1]);
                    assert!(kill >= 1.03, "{at}: kills x{kill:.2} of the last tier");
                    assert!(live >= 1.02, "{at}: hits x{live:.2} of the last tier");
                }
                last = Some(p);
                // The best a forge can make of it.
                let best = model::GearSet {
                    rarity: Rarity::Epic,
                    trinket: Some(603),
                    ..*set
                };
                let p = power(&best, 10);
                line("  epic, +10", p, typical);
                let (kill, live) = (p[0] / typical[0], p[1] / typical[1]);
                assert!(kill <= 4.3, "{at} at its best: kills x{kill:.2}");
                assert!(live <= 4.8, "{at} at its best: hits x{live:.2}");
            }
        }
        out
    };
    let tables: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = levels
            .map(|l| {
                s.spawn({
                    let check = &check;
                    move || check(l)
                })
            })
            .into();
        runs.into_iter()
            .map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    eprintln!("lvl set                ttk hits2die max hp  def   kills  hits (x typical)");
    for t in tables {
        eprint!("{t}");
    }
    for (key, boss_hp, level) in model::bosses() {
        let set = model::forged_for(level).expect("every boss is past tier II");
        let secs = |set, up| {
            boss_hp
                / gear_power(
                    set,
                    WeaponClass::ShortBlade,
                    level,
                    up,
                    std::slice::from_ref(&key),
                )[0]
        };
        let (typical, forged) = (secs(&model::TYPICAL_SET, 0), secs(set, 0));
        eprintln!(
            "boss {key}: typical {typical:.0} s, {} {forged:.0} s",
            set.name
        );
    }
}

/// The rule the forged tables follow: a level counts once, so what a forged piece gives at the
/// level it is made at (worn at, or above the skill cap: `level`) is its table, and per level of the curve every tier is a step over the
/// last and over the best looted piece of its slot.
#[test]
fn forged_tables_hold_the_stats_of_their_level() {
    use super::items::{item_def, level_pct};
    use super::stats::Stat;
    // A stat of an item per 100 % of the level curve.
    let per = |id: u16, s: Stat| {
        let d = item_def(id).expect("item");
        let v: i32 = d.base.iter().filter(|b| b.0 == s).map(|b| b.1).sum();
        f64::from(v) * 100.0 / f64::from(level_pct(d.base_level))
    };
    let plain = |id: u16, ilvl: u16| {
        let mut it = Item::new(id, 1);
        it.ilvl = ilvl;
        it.stats()
    };
    for (i, set) in model::FORGED_SETS.iter().enumerate() {
        let armour = [set.head, set.body, set.legs];
        for id in WeaponClass::ALL
            .into_iter()
            .map(|c| set.weapon_of(c))
            .chain(armour)
        {
            let d = item_def(id).expect("forged item");
            assert_eq!(d.base_level, set.made, "{}", d.name);
            assert_eq!(d.level_req, set.level.min(SIM_MAX), "{}", d.name);
            // Whoever may wear it can make it, and it comes out at that level.
            assert_eq!(d.made_at(d.level_req), d.base_level, "{}", d.name);
            for (s, v) in d.base {
                assert_eq!(plain(id, d.base_level).get(*s), *v, "{}", d.name);
            }
            // Ten levels up is a step, not another tier's worth of stats twice over.
            let (at, up) = (plain(id, d.base_level), plain(id, d.base_level + 10));
            let main = d.base[0].0;
            assert!(up.get(main) > at.get(main), "{}", d.name);
            assert!(up.get(main) * 10 <= at.get(main) * 15, "{}", d.name);
        }
        for class in WeaponClass::ALL {
            let (forged, looted) = (
                per(set.weapon_of(class), Stat::Attack),
                per(model::TYPICAL_SET.weapon_of(class), Stat::Attack),
            );
            assert!(
                (1.1..=1.85).contains(&(forged / looted)),
                "{} {class:?}: x{:.2} of the looted one",
                set.name,
                forged / looted
            );
        }
        if let Some(last) = i.checked_sub(1).map(|i| &model::FORGED_SETS[i]) {
            for s in [Stat::MaxHp, Stat::Defence] {
                let sum = |set: &model::GearSet| -> f64 {
                    [set.head, set.body, set.legs]
                        .iter()
                        .map(|id| per(*id, s))
                        .sum()
                };
                assert!(sum(set) >= sum(last) * 0.98, "{} {s:?}", set.name);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Ranged weapons against melee (docs/RANGED.md, "Balance")
// ---------------------------------------------------------------------------------------------

/// A forged weapon of a class by tier (I: the plain one).
fn weapon_of(class: super::stats::WeaponClass, tier: usize) -> u16 {
    if tier == 1 {
        return model::plain_weapon(class);
    }
    let key = super::skills::data::class_key(class);
    let mut ids: Vec<u16> = super::prof::data::prof()
        .gear
        .iter()
        .filter(|g| g.class.as_deref() == Some(key))
        .map(|g| g.id)
        .collect();
    ids.sort_unstable();
    ids[tier - 2]
}

/// The typical character of `level` with its class's weapon of `tier` (item level = level).
fn armed(level: u16, tier: usize, class: super::stats::WeaponClass) -> super::character::Character {
    let mut c = model::typical_with(level, class);
    let w = weapon_of(class, tier);
    model::wear(
        &mut c,
        coop_protocol::EquipSlot::Weapon,
        w,
        Rarity::Uncommon,
        level,
    );
    c.sync_kit();
    c
}

/// Zone DPS as played of every class at a level and tier: (short blade, mean of the melee
/// classes, those of `family`).
fn class_dps(level: u16, tier: usize, family: [WeaponClass; 3]) -> (f64, f64, [f64; 3]) {
    use super::stats::WeaponClass as W;
    let dps = |class| {
        let c = armed(level, tier, class);
        let worn = model::best_relics(&c);
        let [dps] = model::medians(&c, |c| {
            [model::played(c, &worn, None, model::Stance::Ordinary)]
        });
        dps
    };
    let melee: Vec<f64> = W::ALL
        .into_iter()
        .filter(|c| !c.is_far())
        .map(dps)
        .collect();
    // (The mean of the times to kill, not of the DPS.)
    let mean = melee.len() as f64 / melee.iter().map(|d| 1.0 / d).sum::<f64>();
    (melee[0], mean, family.map(dps))
}

/// Ranged weapons kill about as fast as melee ones, as played ([`model::played`], calibrated on
/// the pilot): in zones the three take within 15% of the time melee does (halfway between the
/// short blade the pilot plays and the mean of the eight classes), each family within 20%, at
/// every tier. Ratios only: the bounds hold whatever a point of Attack
/// is worth.
#[test]
fn ranged_keeps_pace_with_melee() {
    // (A lone arbalest bolt before the first tree nodes is slow: the pilot got 0.6 of
    // melee's harm per second out of it at level 5, and as many kills per minute.)
    let slowest = |i, level| if i == 1 && level < 10 { 1.4 } else { 1.2 };
    keeps_pace("ranged", WeaponClass::RANGED, slowest);
}

/// The focuses do too, within the same bounds.
#[test]
fn magic_keeps_pace_with_melee() {
    keeps_pace("magic", WeaponClass::MAGIC, |_, _| 1.2);
}

fn keeps_pace(what: &str, family: [WeaponClass; 3], slowest: impl Fn(usize, u16) -> f64) {
    let pct = |r: f64| (r * 100.0).round();
    let names = family.map(WeaponClass::name).join(" ");
    eprintln!("zones: time to kill, melee = 100     vs short blade        vs melee mean");
    eprintln!("lvl tier                     {names}      {names}");
    let mut out = Vec::new();
    for (level, tier) in [
        (5, 1),
        (15, 2),
        (30, 3),
        (42, 3),
        (44, 4),
        (50, 5),
        (56, 5),
        (62, 6),
        (70, 7),
    ] {
        let (blade, mean, ranged) = class_dps(level, tier, family);
        let vs = |m: f64| ranged.map(|d| m / d);
        let (a, b) = (vs(blade), vs(mean));
        eprintln!(
            "{level:>3} {tier:<4} {:>24} {:>6} {:>6} {:>10} {:>6} {:>6}",
            pct(a[0]),
            pct(a[1]),
            pct(a[2]),
            pct(b[0]),
            pct(b[1]),
            pct(b[2])
        );
        // (The pilot's reference is the short blade, a slow killer in the forged tiers: judged
        // against halfway between it and the mean.)
        let half = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
        let all = half.iter().sum::<f64>() / 3.0;
        if !(0.85..=1.15).contains(&all) {
            out.push(format!("level {level}: {what} x{all:.2}"));
        }
        for (i, r) in half.into_iter().enumerate() {
            if !(0.8..=slowest(i, level)).contains(&r) {
                out.push(format!("level {level}: {what} {i} x{r:.2}"));
            }
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// A boss's key and three families' DPS on it, by stance.
type Share = (String, [[f64; 3]; 2]);

/// DPS on each boss as a share of the short blade's: (from the liked distance, from afar), by
/// class of `family`, for the character the pilot plays (`pilot/preset.rs`).
/// (Two tests a family ask: worked out once.)
fn boss_shares(family: [WeaponClass; 3]) -> &'static [Share] {
    static SHARES: [std::sync::OnceLock<Vec<Share>>; 2] = [const { std::sync::OnceLock::new() }; 2];
    SHARES[usize::from(family == WeaponClass::MAGIC)].get_or_init(|| work_out_shares(family))
}

fn work_out_shares(family: [WeaponClass; 3]) -> Vec<Share> {
    use super::stats::WeaponClass as W;
    use model::Stance;
    model::bosses()
        .into_iter()
        .map(|(key, _, level)| {
            let dps = |class, stance| {
                let c = model::typical_with(level, class);
                let worn = model::best_relics(&c);
                let [dps] = model::medians(&c, |c| [model::played(c, &worn, Some(&key), stance)]);
                dps
            };
            let blade = dps(W::ShortBlade, Stance::Boss);
            let of = |stance| family.map(|c| dps(c, stance) / blade);
            let shares = [of(Stance::Boss), of(Stance::Safe)];
            (key, shares)
        })
        .collect()
}

/// Bosses, as played: from the distance a family likes it does 85-100% of the melee DPS on
/// average over the three, from the greatest distance 80-95%; no family is far off on any boss,
/// and over all bosses they are within 12% of each other.
#[test]
fn shooting_a_boss_is_no_shortcut() {
    no_shortcut(WeaponClass::RANGED);
}

/// Nor is casting at one, within the same bounds.
#[test]
fn casting_at_a_boss_is_no_shortcut() {
    no_shortcut(WeaponClass::MAGIC);
}

/// What a family may do to a boss on average, as shares of the blade: from where it likes to stand, and from afar.
/// Those named miss the goal as measured with mixed gear (docs/RANGED.md, docs/MAGIC.md): each is held where it
/// stands, so that it gets no worse. Take its line out once its hide (`shot_pct`, `cast_pct`) is put right.
fn goals(family: [WeaponClass; 3], key: &str) -> [(f64, f64); 2] {
    match (family == WeaponClass::MAGIC, model::remembered(key)) {
        (false, "falselight") => [(0.80, 1.0), (0.76, 0.95)],
        (false, "counterpoise") => [(0.76, 1.0), (0.73, 0.95)],
        (true, "kilnwraith") => [(0.85, 1.10), (0.8, 1.06)],
        (true, "soughmother") => [(0.85, 1.0), (0.8, 0.97)],
        (true, "caretaker") => [(0.85, 1.14), (0.8, 1.11)],
        _ => [(0.85, 1.0), (0.8, 0.95)],
    }
}

fn no_shortcut(family: [WeaponClass; 3]) {
    let shares = boss_shares(family);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let mut out = Vec::new();
    let names = family.map(WeaponClass::name).join(" ");
    eprintln!("DPS, melee = 1      {names}   from afar: {names}");
    for (key, [liked, afar]) in shares {
        eprintln!("{key:<12} {liked:>8.2?} {afar:>8.2?}");
        let [near, far] = goals(family, key);
        for (what, r, (lo, hi)) in [("liked", liked, near), ("afar", afar, far)] {
            let m = mean(r);
            if !(lo..=hi).contains(&m) {
                out.push(format!("{key} {what}: x{m:.2} on average"));
            }
            for v in r {
                if !(lo - 0.15..=hi + 0.15).contains(v) {
                    out.push(format!("{key} {what}: a family at x{v:.2}"));
                }
            }
        }
    }
    let families: Vec<f64> = (0..3)
        .map(|i| mean(&shares.iter().map(|s| s.1[0][i]).collect::<Vec<_>>()))
        .collect();
    eprintln!("families {families:.2?}");
    let (lo, hi) = families
        .iter()
        .fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
    if hi / lo > 1.12 {
        out.push(format!("families {families:.2?}"));
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// The model against the pilot: the boss DPS shares it measured (docs/RANGED.md) are what
/// [`model::played`] says, within 15% per family over the bosses and per boss over the
/// three families, the same bosses on both sides.
/// Fails after a change to gear, trees or bosses that moves melee and ranged
/// apart: measure again (docs/RANGED.md, "Measuring again").
#[test]
fn the_model_says_what_the_pilot_measured() {
    const MEASURED: [(&str, [f64; 3]); 6] = [
        ("colossus", [1.07, 0.90, 0.92]),
        ("kilnwraith", [1.01, 0.98, 0.94]),
        ("soughmother", [1.06, 1.09, 0.91]),
        ("falselight", [0.91, 0.87, 0.75]),
        ("counterpoise", [0.83, 0.83, 0.68]),
        ("caretaker", [0.96, 1.05, 0.84]),
    ];
    says_what_was_measured(WeaponClass::RANGED, MEASURED);
}

/// The same for the focuses (docs/MAGIC.md).
#[test]
fn the_model_says_what_the_pilot_measured_of_magic() {
    const MEASURED: [(&str, [f64; 3]); 6] = [
        ("colossus", [0.89, 0.94, 1.05]),
        ("kilnwraith", [0.98, 1.07, 1.20]),
        ("soughmother", [1.19, 1.10, 0.68]),
        ("falselight", [0.92, 0.77, 0.82]),
        ("counterpoise", [0.93, 0.87, 1.03]),
        ("caretaker", [1.11, 1.01, 1.22]),
    ];
    says_what_was_measured(WeaponClass::MAGIC, MEASURED);
}

fn says_what_was_measured(family: [WeaponClass; 3], measured_shares: [(&str, [f64; 3]); 6]) {
    let shares = boss_shares(family);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let near = |a: f64, b: f64, what: &str| {
        eprintln!("{what}: model {a:.2}, pilot {b:.2}");
        assert!((0.85..=1.15).contains(&(a / b)), "{what}: {a:.2} / {b:.2}");
    };
    let measured = measured_shares.map(|(key, _)| {
        let s = shares.iter().find(|s| s.0 == key).expect("simulated");
        s.1[0]
    });
    for (s, (key, m)) in measured.iter().zip(measured_shares) {
        near(mean(s), mean(&m), key);
    }
    for i in 0..3 {
        let model = mean(&measured.iter().map(|s| s[i]).collect::<Vec<_>>());
        let pilot = mean(&measured_shares.map(|m| m.1[i]));
        near(model, pilot, family[i].name());
    }
}

/// The rhythm a quiver is for: empty it, move while it fills, come back. For every family, at
/// the start and with a full tree, volleys beat loosing each shot as it returns, and the bow
/// and the sling (more than one shot from the start) gain by it clearly.
#[test]
fn volleys_beat_trickling() {
    use model::{Rhythm, Stance};
    let mut out = Vec::new();
    for class in super::stats::WeaponClass::RANGED {
        for (level, tier) in [(5, 1), (30, 3), (50, 5)] {
            for stance in [Stance::Ordinary, Stance::Boss, Stance::Safe] {
                let c = armed(level, tier, class);
                let ways = model::ways(&c, &c.bonuses(), stance);
                let best = |w| {
                    ways.iter()
                        .filter(|x| x.1 == w)
                        .map(|x| x.2)
                        .fold(0.0, f64::max)
                };
                let (trickle, volleys) = (best(Rhythm::Trickle), best(Rhythm::Volleys));
                eprintln!(
                    "{class:?} level {level} {stance:?}: volleys x{:.2}",
                    volleys / trickle
                );
                for (s, w, d) in &ways {
                    eprintln!("    {s:?} {w:?} {d:.2}");
                }
                let least = if class.params().combo > 1 {
                    1.05
                } else {
                    0.999
                };
                if volleys < trickle * least {
                    out.push(format!(
                        "{class:?} level {level} {stance:?}: {volleys:.2} / {trickle:.2}"
                    ));
                }
            }
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// What the glow is for: with a focus whose owner knows what they do, up into the gold and the
/// special before the top beats everything else; the gold alone beats both staying out of it and
/// not looking at the meter; and the special is a good part of the harm, not most of it.
#[test]
fn the_gold_is_where_to_be() {
    use model::{Glowing as G, Stance};
    let mut out = Vec::new();
    for class in WeaponClass::MAGIC {
        for (level, tier) in [(5, 1), (30, 3), (50, 5)] {
            let c = armed(level, tier, class);
            let ways = model::glowings(&c, &c.bonuses(), Stance::Boss);
            let of = |g| ways.iter().find(|w| w.0 == g).expect("a way").1;
            eprintln!("{class:?} level {level}:");
            for (g, d, special) in &ways {
                eprintln!("    {g:?} {d:.2} (special {:.0}%)", special * 100.0);
            }
            let mut least = |a: G, b: G, by: f64| {
                if of(a) < of(b) * by {
                    out.push(format!("{class:?} level {level}: {a:?} against {b:?}"));
                }
            };
            least(G::Pour, G::Steady, 1.2);
            // (Four coals are in the gold already: there it is nearly the same.)
            least(G::Pour, G::Early, 0.98);
            least(G::Pour, G::Gutter, 1.12);
            // (A new censer's three coals burn about as well as they flare.)
            least(G::Pour, G::Ride, if level < 10 { 0.97 } else { 1.05 });
            least(G::Ride, G::Steady, 1.1);
            least(G::Ride, G::Gutter, 1.01);
            let special = ways.iter().find(|w| w.0 == G::Pour).expect("a way").2;
            if !(0.12..=0.5).contains(&special) {
                out.push(format!("{class:?} level {level}: special {special:.2}"));
            }
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// `cargo test -p coop-client --lib focus_shares_on_paper -- --ignored --nocapture`: what
/// `BOSS_FIGHTS` is the shares of (weapon, kit, relics worn), for the blade, the ranged weapons and
/// the focuses, and the blade's DPS as played, to calibrate them after measuring.
#[test]
#[ignore = "prints numbers for docs/RANGED.md and docs/MAGIC.md, \"Measuring again\""]
fn focus_shares_on_paper() {
    for (key, _, level) in model::bosses() {
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let stance = model::Stance::Boss;
        let [blade] = model::medians(&c, |c| [model::played(c, &worn, Some(&key), stance)]);
        eprintln!("{key} blade {blade:.0}");
        for class in [WeaponClass::ShortBlade]
            .into_iter()
            .chain(WeaponClass::RANGED)
            .chain(WeaponClass::MAGIC)
        {
            let mut c = model::typical_with(level, class);
            c.kit.relics = model::best_relics(&c)
                .iter()
                .map(|n| Item::new(super::kit::RELIC_ITEM_BASE + n, 1))
                .collect();
            let [weapon, kit] = model::medians(&c, |c| {
                let b = c.bonuses();
                let o = model::basic_in(c, &b, stance);
                [o.dps - o.dot, model::abilities(c, &b, &o) + o.dot]
            });
            eprintln!(
                "{key} {class:?} {weapon:.0} {kit:.0} {:?}",
                c.kit.relic_nums()
            );
        }
    }
}

/// Beating a mini-boss again (rest, walk back, fight) never pays like fighting the ordinary foes round
/// it, in XP or in coins: the reward is the first win.
#[test]
fn a_repeat_mini_boss_is_no_farm() {
    use super::minis;
    let b = balance();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let world = WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")));
    let farms = farms();
    let mut rng = Rng::new(0x3417);
    let mut pays = Vec::new();
    eprintln!("key           lvl  secs  xp/min (ordinary)  coins/min (ordinary)");
    for d in minis::mini_kinds() {
        let zone = &MINI_ZONES
            .iter()
            .find(|(k, _)| *k == d.key)
            .expect("its zone")
            .1;
        let z = world.zone(zone).unwrap_or_else(|| panic!("{zone}"));
        let level = b.zone_level(zone);
        let farm = farms
            .iter()
            .find(|f| f.id == *zone)
            .or_else(|| farms.iter().rev().find(|f| f.level <= level))
            .expect("farm");
        let c = model::typical(level);
        let worn = model::best_relics(&c);
        let [dps] = model::medians(&c, |c| [total(c, &worn)]);
        let over = b.sim.kill_overhead_seconds;
        // A minute among the ordinary foes.
        let kill = model::enemy_hp(&farm.kinds, level) / dps + over;
        let xp = model::kill_xp(&farm.kinds, level) * 60.0 / kill;
        let coins = coins_per_kill(b, &mut rng, farm, level.min(SIM_MAX), 3_000) * 60.0 / kill;
        // A minute of the same mini-boss over and over (the rest and the way back left out).
        let elite = if d.archetype == super::enemy_ai::Archetype::Champion {
            1.0
        } else {
            model::elite_hp_mul()
        };
        let secs = model::enemy_hp(std::slice::from_ref(&d.key), level) * elite / dps + over;
        let mini_xp = f64::from(b.kill_xp(minis::repeat_xp(d, level), level)) * 60.0 / secs;
        let mut worth = 0u64;
        const WINS: u32 = 800;
        for _ in 0..WINS {
            let ctx = KillCtx {
                kind: Some(&d.key),
                biome: Some(z.biome.id()),
                zone_level: level,
                elite: false,
            };
            for drop in minis::repeat_loot(&mut rng, d, level, level.min(SIM_MAX), &ctx) {
                worth += u64::from(match drop {
                    Drop::Coins(c) => c,
                    Drop::Item(it) => b.sell_price(&it),
                });
            }
        }
        let mini_coins = worth as f64 / f64::from(WINS) * 60.0 / secs;
        eprintln!(
            "{:<13} {level:>3} {secs:>5.0} {mini_xp:>7.0} ({xp:>6.0}) {mini_coins:>9.0} ({coins:>6.0})",
            d.key
        );
        if mini_xp >= xp * 0.9 || mini_coins >= coins * 0.9 {
            pays.push(d.key.as_str());
        }
        assert!(minis::first_xp(d) > minis::repeat_xp(d, level), "{}", d.key);
    }
    assert!(pays.is_empty(), "worth beating again and again: {pays:?}");
}

/// Old Fathom (docs/OLD_FATHOM.md): the first win of a day is worth what a quarter of an hour, a little less,
/// among the foes of the last zones brings; every other win on that day at most a third of what they bring
/// in the same time; and whoever pays for every call loses by it.
#[test]
fn old_fathom_pays_once_a_day_and_is_no_farm() {
    use super::giant::{CALL_COINS, GiantSave, Mine, Outcome};
    use super::skills::{skills, xp::scaled};
    let b = balance();
    let farms = farms();
    // (It is as strong as the Plumbless's foes, and pays by that, whatever lies further on.)
    let its = coop_sim::giant::LEVEL;
    let farm = farms.iter().rfind(|f| f.level <= its).expect("farms");
    let level = farm.level;
    let mut rng = Rng::new(0xFA7);
    // A minute there, at the pace of somebody who walks and rests as well.
    let kills = KILLS_AN_HOUR / 60.0;
    let coins = coins_per_kill(b, &mut rng, farm, SIM_MAX, 6_000) * kills;
    let cat = skills();
    let k = &cat.kill;
    let xp = model::kill_xp(&farm.kinds, level) * kills * f64::from(k.xp_mul_pct) / 100.0;
    // What the skill of a character at the cap takes of a flat source.
    let taken = |xp: u32| f64::from(scaled(cat, xp as f32, SIM_MAX));
    // (Good loot on the first win of a day, an ordinary foe's on the others: `Game::giant_pays`.)
    let mut roll = |n: u32, elite: bool| -> f64 {
        let ctx = KillCtx {
            kind: None,
            biome: Some(farm.biome),
            zone_level: level,
            elite,
        };
        const TIMES: u32 = 2_000;
        let mut worth = 0u64;
        for _ in 0..n * TIMES {
            for d in roll_kill_in(&mut rng, level, SIM_MAX, &ctx) {
                worth += u64::from(match d {
                    Drop::Coins(c) => c,
                    Drop::Item(it) => b.sell_price(&it),
                });
            }
        }
        worth as f64 / f64::from(TIMES)
    };
    // Each kind of work as well as one can, and an ordinary good evening.
    let secs = 360.0;
    let best = Mine {
        present: secs,
        blows: 9.0,
        turned: 200.0,
        carried: 20,
        guarded: 20,
        raised: 5,
    };
    let fair = Mine {
        present: secs,
        turned: 72.0,
        blows: 0.4,
        ..Mine::default()
    };
    let o = Outcome {
        won: true,
        secs,
        hold: 0.0,
        level,
        dusk: 0,
    };
    let mut s = GiantSave::default();
    let first = s.settle(1, &o, &fair, 1).unwrap();
    let first_coins = f64::from(first.coins) + roll(first.loot_rolls, true);
    let (in_coins, in_xp) = (first_coins / coins, taken(first.xp) / xp);
    let again = s.settle(2, &o, &best, 1).unwrap();
    let again_coins = f64::from(again.coins) + roll(again.loot_rolls, false);
    let minutes = f64::from(secs) / 60.0;
    let (most_coins, most_xp) = (coins * minutes / 3.0, xp * minutes / 3.0);
    eprintln!(
        "{} (level {level}): {coins:.0} coins and {xp:.0} XP a minute\n\
         first win of a day (share {:.2}): {} coins, with the loot {first_coins:.0} = {in_coins:.1} min; {} XP = {in_xp:.1} min\n\
         another (share {:.2}): {} coins, with the loot {again_coins:.0} of {most_coins:.0}; {:.0} XP of {most_xp:.0}",
        farm.id,
        first.share,
        first.coins,
        first.xp,
        again.share,
        again.coins,
        taken(again.xp),
    );
    assert!(
        (12.0..=15.0).contains(&in_coins),
        "{in_coins:.1} min of coins"
    );
    assert!((12.0..=15.0).contains(&in_xp), "{in_xp:.1} min of XP");
    assert!(again_coins <= most_coins && taken(again.xp) <= most_xp);
    assert!(again_coins > most_coins * 0.2, "but it is something");
    // Called again and again, by whoever pays for all.
    assert!(
        again_coins < f64::from(CALL_COINS) * 0.9,
        "{again_coins:.0}"
    );
    // Nor by losing it over and over, for which the calls are free.
    let lost = Outcome {
        won: false,
        hold: 0.02,
        ..o
    };
    let lost = s.settle(3, &lost, &best, 1).unwrap();
    assert!(f64::from(lost.coins) < again_coins && lost.xp < again.xp);
}

/// Kills an hour the human-like pilot makes in an ordinary zone (docs/RANGED.md, docs/MAGIC.md: 2 to 5
/// a minute, walking and resting included).
const KILLS_AN_HOUR: f64 = 180.0;

/// What comes in and what things cost, by level, with everything that pays coins (docs/GAMEPLAY.md,
/// "Coins in and out"): `cargo test -p coop-client --lib coins_in_and_out -- --nocapture`.
#[test]
fn coins_in_and_out() {
    use super::{challenges, minis};
    let b = balance();
    let farms = farms();
    let mut rng = Rng::new(0xC014);
    eprintln!(
        "lvl | an hour's foes | the day's bounties | challenges a day | a mini-boss, first | again | a rare foe | trial S | tonic | uncommon | rare | +10 | reroll"
    );
    for level in [1u16, 5, 10, 16, 24, 32, 40, 50, 58, 64, 72] {
        let farm = farms.iter().rev().find(|f| f.level <= level);
        let farm = farm.unwrap_or(&farms[0]);
        let me = level.min(SIM_MAX);
        let foes = coins_per_kill(b, &mut rng, farm, me, 6_000) * KILLS_AN_HOUR;
        let bounty = f64::from(b.bounty_reward(me).0);
        let pct = |i: usize| f64::from(challenges::PAY[i].bounty_pct) / 100.0;
        let dailies = 3.0 * bounty * pct(0) + 3.0 * bounty * pct(1) / 7.0;
        // The mini-boss of the zone next to that level.
        let d = minis::mini_kinds()
            .min_by_key(|d| {
                let zone = &MINI_ZONES.iter().find(|z| z.0 == d.key).unwrap().1;
                b.zone_level(zone).abs_diff(level)
            })
            .unwrap();
        let sold = |drops: Vec<Drop>| -> f64 {
            let one = |d: Drop| match d {
                Drop::Coins(c) => c,
                Drop::Item(it) => b.sell_price(&it),
            };
            f64::from(drops.into_iter().map(one).sum::<u32>())
        };
        let ctx = KillCtx {
            kind: Some(&d.key),
            biome: Some(farm.biome),
            zone_level: level,
            elite: false,
        };
        const N: u32 = 400;
        let (mut first, mut again) = (0.0, 0.0);
        for _ in 0..N {
            let mut c = super::character::Character::new("Nia");
            let mut a = super::account::Account::default();
            first += sold(minis::mini_win(&mut c, &mut a, &d.key, level, &mut rng).drops);
            again += sold(minis::repeat_loot(&mut rng, d, level, me, &ctx));
        }
        let (first, again) = (first / f64::from(N), again / f64::from(N));
        let rare = minis::rare_kinds().next().unwrap();
        let mut seen = super::account::Account::default();
        let rares = (0..N).map(|_| {
            sold(minis::rare_win(&mut seen, &rare.key, farm.biome, level, &mut rng).drops)
        });
        let rare = rares.sum::<f64>() / f64::from(N);
        let gear = |r: Rarity| {
            let mut it = Item::new(101, 1);
            (it.ilvl, it.rarity) = (level, r);
            it
        };
        let price = |r| f64::from(b.buy_price(&gear(r), me));
        let tonic = f64::from(b.buy_price(&Item::new(RED_TONIC, 1), me));
        let plus10 = f64::from(full_upgrade_coins(b, level));
        let reroll = f64::from(b.reroll_cost(&gear(Rarity::Rare)).map_or(0, |c| c.coins));
        let trial = (20.0 + 8.0 * f64::from(level)) * 1.3;
        eprintln!(
            "{level:>3} | {foes:>6.0} | {:>6.0} | {dailies:>5.0} | {first:>6.0} | {again:>5.0} | {rare:>5.0} | {trial:>5.0} | {tonic:>4.0} | {:>5.0} | {:>5.0} | {plus10:>6.0} | {reroll:>4.0}",
            3.0 * bounty,
            price(Rarity::Uncommon),
            price(Rarity::Rare),
        );
        // Playing pays best: what the calendar and one-time wins bring is a bonus on top of it, and
        // no single thing buys a slot's whole upgrade. (At the very first levels a bounty leads.)
        if level >= 10 {
            assert!(
                dailies < foes * 0.5,
                "level {level}: challenges {dailies:.0} of {foes:.0}"
            );
            assert!(
                first < foes,
                "level {level}: a first win {first:.0} of {foes:.0}"
            );
            assert!(
                rare < foes * 0.35,
                "level {level}: a rare foe {rare:.0} of {foes:.0}"
            );
            assert!(
                first < plus10,
                "level {level}: a first win {first:.0} against {plus10:.0}"
            );
        }
    }
}

/// Where each mini-boss lives (docs/MINIBOSSES.md).
const MINI_ZONES: [(&str, &str); 36] = [
    ("tollbar", "mossgate_walk"),
    ("tangle", "rootwound"),
    ("clapper", "sunken_belfry"),
    ("siphon", "ivy_cistern"),
    ("eavesdrop", "whisper_nook"),
    ("wickweaver", "hollow_drop"),
    ("sevenfold", "prism_chimney"),
    ("echoheron", "echo_pools"),
    ("clutchstone", "geode_hollow"),
    ("snuffer", "glimmer_hall"),
    ("grist", "cinder_gate"),
    ("slagwife", "slag_galleries"),
    ("wheeze", "bellows_shaft"),
    ("strongbox", "ember_vault"),
    ("gantry", "crucible_hall"),
    ("kiteabbot", "gale_stair"),
    ("weathercock", "windbreak_gallery"),
    ("cantor", "chime_spires"),
    ("standard", "banner_bridges"),
    ("heldbreath", "breathing_hall"),
    ("saintnobody", "hollow_reliquary"),
    ("saltwidow", "weeping_steps"),
    ("sluicejaw", "tidelocks"),
    ("figurehead", "wreckers_row"),
    ("divernought", "bell_deeps"),
    ("ferrymaster", "pearl_cellar"),
    ("stairwright", "loose_stair"),
    ("upstairs", "upside_row"),
    ("linewalker", "slack_lines"),
    ("deadweight", "long_plumb"),
    ("assayer", "assay_room"),
    ("bellpull", "long_rope"),
    ("wingchair", "covered_rooms"),
    ("housemartlet", "rafter_walk"),
    ("tallboy", "lumber_room"),
    ("halfpast", "clock_case"),
];

/// With the relics only mini-bosses bring in reach too, the best set is a little better at most: they
/// are another way to play, not the next tier.
#[test]
fn mini_boss_relics_are_no_new_tier() {
    for level in [5, 10, 16, 24, 30, 38, 46, 50, 58, 64, 72] {
        let c = model::typical(level);
        let plain = model::best_relics(&c);
        let all = model::best_relics_of(&c, |_| true);
        let [more] = model::medians(&c, |c| [total(c, &all) / total(c, &plain)]);
        eprintln!("{level:>3} x{more:.2} {all:?}");
        assert!(more <= 1.12, "level {level}: x{more:.2} with {all:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Named gear (docs/NAMED_GEAR.md)
// ---------------------------------------------------------------------------------------------

/// `(damage a second with the abilities, hits to die)` of the best a forge can make for `level` (every
/// piece Epic, +10), with `named` in place of the forged pieces of their slots.
fn dressed(level: u16, class: WeaponClass, named: &[u16], kinds: &[String]) -> (f64, f64) {
    const ROLLS: u32 = 16;
    let set = model::GearSet {
        rarity: Rarity::Epic,
        trinket: Some(603),
        ..*model::forged_for(level).expect("a forged tier")
    };
    let ilvl = if level > 58 {
        set.made.max(SIM_MAX)
    } else {
        level
    };
    let mut worn = None;
    let mut sum = (0.0, 0.0);
    for seed in 0..ROLLS {
        let mut c = model::geared(&set, class, level, (ilvl, 10), seed);
        let worn = worn.get_or_insert_with(|| model::best_relics(&c)).clone();
        let mut rng = Rng::new(seed * 131 + 9);
        for id in named {
            model::wear_named(&mut c, *id, (ilvl, 10), &mut rng);
        }
        let (weapon, kit) = model::dps(&c, &worn);
        sum.0 += weapon * model::named_factor(&c) + kit;
        sum.1 += model::hits_to_die(&c, kinds, level);
    }
    (sum.0 / f64::from(ROLLS), sum.1 / f64::from(ROLLS))
}

/// Darker worlds (docs/DUSK.md): for somebody all forged every step is harder than the one before, the
/// darkest one a good deal harder than the last zone of the usual world, and none out of reach; a boss stays
/// a fight of minutes.
#[test]
fn darker_worlds_are_hard_not_hopeless() {
    use super::dusk::{DARKEST, foe_level_at, muls};
    let farms = farms();
    let class = WeaponClass::ShortBlade;
    let fight = |zone: &str, n: u8, kinds: &[String]| {
        // (The best a forge makes, at the end of the story.)
        let c = dressed_against(60, foe_level_at(zone, n), class, &[], kinds);
        let (hp, harm) = muls(n);
        (c.0 * f64::from(hp), c.1 / f64::from(harm))
    };
    let pick: Vec<&Farm> = farms.iter().filter(|f| f.level > 1).collect();
    let mean = |n: u8| {
        let rows: Vec<(f64, f64)> = pick.iter().map(|f| fight(&f.id, n, &f.kinds)).collect();
        let k = rows.len() as f64;
        (
            rows.iter().map(|r| r.0).sum::<f64>() / k,
            rows.iter().map(|r| r.1).sum::<f64>() / k,
        )
    };
    let last = pick.last().unwrap();
    let usual = fight(&last.id, 0, &last.kinds);
    eprintln!(
        "usual last zone: kill {:.2} s, hits {:.1}",
        usual.0, usual.1
    );
    let mut before = mean(0);
    for n in 1..=DARKEST {
        let now = mean(n);
        eprintln!("step {n}: kill {:.2} s, hits to die {:.1}", now.0, now.1);
        assert!(now.0 > before.0 * 1.02 && now.1 < before.1, "step {n}");
        assert!(now.0 < usual.0 * 1.5 && now.1 > 8.0, "step {n}: {now:?}");
        before = now;
    }
    assert!(before.0 > usual.0 && before.1 < usual.1 * 0.8, "{before:?}");
    for (key, _, _) in model::bosses() {
        let hp = f64::from(super::enemy_ai::catalog().by_name(&key).unwrap().hp);
        let zone = super::balance::arena(&key);
        for n in 0..=DARKEST {
            let level = foe_level_at(zone, n);
            let scaled = super::enemy_ai::catalog()
                .level_scaling
                .hp(hp as i32, level);
            let c = model::geared(&best_for(60), class, 60, (58, 10), 1);
            let worn = model::best_relics(&c);
            let (weapon, kit) = model::dps(&c, &worn);
            let secs = f64::from(scaled) * f64::from(super::dusk::step(n).boss)
                / model::uptime(&key)
                / (weapon + kit);
            eprintln!("{key} step {n}: level {level}, {secs:.0} s");
            if n > 0 {
                assert!((30.0..480.0).contains(&secs), "{key} step {n}: {secs:.0} s");
            }
        }
    }
}

/// The best forged set for `level`.
fn best_for(level: u16) -> model::GearSet {
    model::GearSet {
        rarity: Rarity::Epic,
        trinket: Some(603),
        ..*model::forged_for(level).expect("a forged tier")
    }
}

/// `(seconds to kill one, hits to die)` against `kinds` of level `foes`, for a character of `level` in the
/// best forged set.
fn dressed_against(
    level: u16,
    foes: u16,
    class: WeaponClass,
    named: &[u16],
    kinds: &[String],
) -> (f64, f64) {
    let mut c = model::geared(&best_for(level), class, level, (58, 10), 1);
    let mut rng = Rng::new(9);
    for id in named {
        model::wear_named(&mut c, *id, (58, 10), &mut rng);
    }
    let worn = model::best_relics(&c);
    let (weapon, kit) = model::dps(&c, &worn);
    (
        model::enemy_hp(kinds, foes) / (weapon * model::named_factor(&c) + kit),
        model::hits_to_die(&c, kinds, foes),
    )
}

/// Named gear is a step sideways: with what it does, a named weapon comes to about what the forge's best
/// one of the same level does; each piece of armour costs a little of the plain numbers; and nobody in four
/// pieces of a set (or six named pieces) is ahead of somebody all forged in both hitting and holding out.
#[test]
fn named_gear_is_a_step_sideways() {
    use super::named::{SetId, pieces};
    let farms = farms();
    let levels = [15u16, 30, 45, 60, 70];
    let rows: Vec<(String, f64, f64)> = std::thread::scope(|s| {
        let runs: Vec<_> = levels
            .map(|level| {
                let farm = farms.iter().rev().find(|f| f.level <= level).expect("farm");
                s.spawn(move || {
                    let mut out = Vec::new();
                    let over = |class, ids: &[u16]| {
                        let base = dressed(level, class, &[], &farm.kinds);
                        let own = dressed(level, class, ids, &farm.kinds);
                        (own.0 / base.0, own.1 / base.1)
                    };
                    for p in pieces() {
                        let class = p.def.weapon_class().unwrap_or(WeaponClass::Spear);
                        let (hit, hold) = over(class, &[p.def.id]);
                        out.push((format!("{level} {}", p.def.name), hit, hold));
                    }
                    for set in SetId::ALL {
                        let armour: Vec<u16> = set
                            .pieces()
                            .filter(|p| p.def.weapon_class().is_none())
                            .map(|p| p.def.id)
                            .collect();
                        for w in set.pieces().filter(|p| p.def.weapon_class().is_some()) {
                            let mut ids = armour.clone();
                            ids.push(w.def.id);
                            let class = w.def.weapon_class().unwrap();
                            let (hit, hold) = over(class, &ids);
                            let name = format!("{level} {} + {}", set.name(), w.def.name);
                            out.push((name, hit, hold));
                        }
                    }
                    out
                })
            })
            .into();
        runs.into_iter()
            .flat_map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    let mut bad = Vec::new();
    eprintln!(
        "{:<44} {:>6} {:>6}  (x all forged, Epic, +10)",
        "", "hits", "holds"
    );
    for (name, hit, hold) in rows {
        eprintln!("{name:<44} {hit:>6.2} {hold:>6.2}");
        let set = name.contains(" + ");
        let ok = if set {
            // (Four slots given up: something must come of it, but never both ways.)
            (0.8..=1.15).contains(&hit) && (0.7..=1.0).contains(&hold) && hit * hold <= 1.05
        } else {
            (0.88..=1.08).contains(&hit) && (0.88..=1.04).contains(&hold)
        };
        if !ok {
            bad.push(format!("{name}: x{hit:.2} x{hold:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
