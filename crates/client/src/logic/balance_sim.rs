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
