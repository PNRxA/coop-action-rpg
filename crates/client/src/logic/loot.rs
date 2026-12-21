//! Instanced loot: every player rolls their own drops when an enemy dies (or a chest opens), so
//! there is nothing to contest or synchronise.

use coop_protocol::Rarity;

use super::items::{
    CRAWLER_SHELL, EMBER_ELIXIR, GLIMMER_DUST, HEARTY_DRAUGHT, ITEM_DB, Item, ItemKind, RED_TONIC,
    roll_affixes,
};

/// Small deterministic xorshift RNG (no external dependency; reproducible in tests).
#[derive(Debug, Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform-ish in `0..n` (n > 0).
    pub fn below(&mut self, n: u32) -> u32 {
        self.next_u32() % n.max(1)
    }

    /// True with `percent`% probability.
    pub fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    /// Uniform float in `lo..hi`.
    pub fn range_f(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.below(10_000) as f32 / 10_000.0) * (hi - lo)
    }
}

/// One thing that pops out into the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drop {
    Coins(u32),
    Item(Item),
}

/// Rarity roll; `bonus` (per mille) shifts the odds upward (chests).
pub fn roll_rarity(rng: &mut Rng, bonus: u32) -> Rarity {
    let r = rng.below(1000).saturating_sub(bonus.min(999));
    match r {
        0..=29 => Rarity::Epic,
        30..=139 => Rarity::Rare,
        140..=419 => Rarity::Uncommon,
        _ => Rarity::Common,
    }
}

/// A random piece of equipment suitable for `level` (requirement at most `level + 1`).
pub fn roll_equipment(rng: &mut Rng, level: u16, min_rarity: Rarity, bonus: u32) -> Item {
    let pool: Vec<_> = ITEM_DB
        .iter()
        .filter(|d| {
            matches!(d.kind, ItemKind::Equip { .. }) && d.level_req <= level + 1 && !d.is_starter()
        })
        .collect();
    let def = pool[rng.below(pool.len() as u32) as usize];
    let rarity = roll_rarity(rng, bonus).max(min_rarity);
    let ilvl = (level + rng.below(3) as u16)
        .saturating_sub(1)
        .max(def.level_req)
        .max(1);
    let affixes = roll_affixes(rarity, ilvl, |n| rng.below(n));
    Item {
        def: def.id,
        rarity,
        ilvl,
        affixes,
        count: 1,
        upgrades: 0,
    }
}

fn coin_piles(total: u32) -> Vec<Drop> {
    // Split into a few piles so they burst out nicely.
    let piles = (total / 6).clamp(1, 4);
    let mut out = Vec::new();
    let mut left = total;
    for i in 0..piles {
        let n = if i + 1 == piles {
            left
        } else {
            (left / (piles - i)).max(1)
        };
        left -= n;
        if n > 0 {
            out.push(Drop::Coins(n));
        }
    }
    out
}

/// Drops for killing an enemy of `enemy_level`. Loot scales to the stronger of the enemy and
/// the player so every level keeps finding usable gear.
pub fn roll_kill(rng: &mut Rng, enemy_level: u16, player_level: u16) -> Vec<Drop> {
    let mut out = roll_kill_common(rng, enemy_level, player_level);
    if rng.chance(25) {
        let def = if rng.chance(80) {
            CRAWLER_SHELL
        } else {
            GLIMMER_DUST
        };
        out.push(Drop::Item(Item::new(def, 1)));
    }
    out
}

/// Coins, gear and potions of a kill.
fn roll_kill_common(rng: &mut Rng, enemy_level: u16, player_level: u16) -> Vec<Drop> {
    let level = enemy_level.max(player_level).max(1);
    let coins = 2 + rng.below(4 + u32::from(level) * 2);
    let mut out = coin_piles(coins);
    if rng.chance(35) {
        out.push(Drop::Item(roll_equipment(rng, level, Rarity::Common, 0)));
    }
    if rng.chance(18) {
        let def = match rng.below(10) {
            0..=6 => RED_TONIC,
            7..=8 => HEARTY_DRAUGHT,
            _ => EMBER_ELIXIR,
        };
        out.push(Drop::Item(Item::new(def, 1)));
    }
    out
}

/// Where a kill happened, for material tables (`data/balance.json` `loot`).
#[derive(Debug, Clone, Copy, Default)]
pub struct KillCtx<'a> {
    /// Enemy kind id from `enemies.json` (e.g. `shellgrub`).
    pub kind: Option<&'a str>,
    /// Zone biome (`ruins`, `crystal`).
    pub biome: Option<&'a str>,
    /// Zone level (`balance::zone_level`); also raises the loot level.
    pub zone_level: u16,
    /// Elite enemy: loot two levels higher, better rarity odds, materials roll twice.
    pub elite: bool,
}

fn roll_table(rng: &mut Rng, t: &super::balance::DropTable, out: &mut Vec<Drop>) {
    if !rng.chance(t.chance_pct) {
        return;
    }
    let total: u32 = t.table.iter().map(|(_, w)| *w).sum();
    let mut r = rng.below(total.max(1));
    let def = t
        .table
        .iter()
        .find(|(_, w)| {
            if r < *w {
                true
            } else {
                r -= *w;
                false
            }
        })
        .map(|(d, _)| *d);
    let (lo, hi) = t.count;
    let n = lo + rng.below(u32::from(hi.saturating_sub(lo)) + 1) as u16;
    if let Some(def) = def {
        out.push(Drop::Item(Item::new(def, n.max(1))));
    }
}

/// Drops for a kill with zone context: coins, gear and potions as [`roll_kill`] (at the zone's
/// level if higher), plus materials from the enemy kind's table, the biome's table and a small
/// gem chance that grows with the zone level.
pub fn roll_kill_in(
    rng: &mut Rng,
    enemy_level: u16,
    player_level: u16,
    ctx: &KillCtx,
) -> Vec<Drop> {
    let b = super::balance::balance();
    let level = enemy_level.max(ctx.zone_level) + if ctx.elite { 2 } else { 0 };
    let mut out = roll_kill_common(rng, level, player_level);
    if ctx.elite {
        out.push(Drop::Item(roll_equipment(
            rng,
            level,
            Rarity::Uncommon,
            200,
        )));
    }
    let tables = if ctx.elite { 2 } else { 1 };
    for _ in 0..tables {
        if let Some(t) = ctx.kind.and_then(|k| b.loot.kinds.get(k)) {
            roll_table(rng, t, &mut out);
        }
    }
    if let Some(t) = ctx.biome.and_then(|k| b.loot.biomes.get(k)) {
        roll_table(rng, t, &mut out);
    }
    if !b.loot.gems.is_empty() && rng.below(1000) < b.gem_per_mille(ctx.zone_level.max(1)) {
        let g = b.loot.gems[rng.below(b.loot.gems.len() as u32) as usize];
        out.push(Drop::Item(Item::new(g, 1)));
    }
    out
}

/// Skill-tree finds on top of a kill's drops (`bonuses`: Gleaning and friends):
/// `material_find_pct` chance of one more material from the kind's table, `gear_find_pct`
/// tenths-of-a-percent chance of an extra piece of gear, `gem_find_pct` more gem chance.
pub fn find_bonus(
    rng: &mut Rng,
    out: &mut Vec<Drop>,
    bonuses: &super::kit::relic::Bonuses,
    ctx: &KillCtx,
    enemy_level: u16,
) {
    let b = super::balance::balance();
    if bonuses.material_find_pct > 0
        && rng.chance(bonuses.material_find_pct.clamp(0, 100) as u32)
        && let Some(t) = ctx.kind.and_then(|k| b.loot.kinds.get(k))
    {
        let mut forced = t.clone();
        forced.chance_pct = 100;
        roll_table(rng, &forced, out);
    }
    if bonuses.gear_find_pct > 0 && rng.below(1000) < bonuses.gear_find_pct.clamp(0, 500) as u32 {
        let level = enemy_level.max(ctx.zone_level).max(1);
        out.push(Drop::Item(roll_equipment(rng, level, Rarity::Common, 80)));
    }
    if bonuses.gem_find_pct > 0 && !b.loot.gems.is_empty() {
        let per_mille = b.gem_per_mille(ctx.zone_level.max(1))
            * bonuses.gem_find_pct.clamp(0, 300) as u32
            / 100;
        if rng.below(1000) < per_mille {
            let g = b.loot.gems[rng.below(b.loot.gems.len() as u32) as usize];
            out.push(Drop::Item(Item::new(g, 1)));
        }
    }
}

/// Skill-tree finds in a chest: more coins (`coin_pct`) and a chance of extra gear.
pub fn chest_bonus(
    rng: &mut Rng,
    out: &mut Vec<Drop>,
    bonuses: &super::kit::relic::Bonuses,
    level: u16,
) {
    if bonuses.gear_find_pct > 0 && rng.chance(bonuses.gear_find_pct.clamp(0, 100) as u32) {
        out.push(Drop::Item(roll_equipment(
            rng,
            level.max(1),
            Rarity::Uncommon,
            150,
        )));
    }
}

/// Treasure chest contents: a pile of coins, guaranteed uncommon+ gear, and a potion.
pub fn roll_chest(rng: &mut Rng, level: u16) -> Vec<Drop> {
    let level = level.max(1);
    let coins = 15 + rng.below(10 + 5 * u32::from(level));
    let mut out = coin_piles(coins);
    out.push(Drop::Item(roll_equipment(
        rng,
        level,
        Rarity::Uncommon,
        150,
    )));
    if rng.chance(40) {
        out.push(Drop::Item(roll_equipment(rng, level, Rarity::Common, 150)));
    }
    out.push(Drop::Item(Item::new(
        if rng.chance(70) {
            RED_TONIC
        } else {
            HEARTY_DRAUGHT
        },
        1,
    )));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_finds_add_drops() {
        let none = super::super::kit::relic::Bonuses::default();
        let rich = super::super::kit::relic::Bonuses {
            material_find_pct: 100,
            gear_find_pct: 500,
            gem_find_pct: 300,
            ..Default::default()
        };
        let ctx = KillCtx {
            kind: Some("shellgrub"),
            biome: Some("ruins"),
            zone_level: 10,
            elite: false,
        };
        let (mut a, mut b) = (0, 0);
        let mut rng = Rng::new(9);
        for _ in 0..400 {
            let mut v = Vec::new();
            find_bonus(&mut rng, &mut v, &none, &ctx, 10);
            a += v.len();
            let mut v = Vec::new();
            find_bonus(&mut rng, &mut v, &rich, &ctx, 10);
            b += v.len();
        }
        assert_eq!(a, 0);
        assert!(b > 400, "{b}");
    }

    #[test]
    fn deterministic_for_seed() {
        let a = roll_kill(&mut Rng::new(7), 3, 1);
        let b = roll_kill(&mut Rng::new(7), 3, 1);
        assert_eq!(a, b);
    }

    #[test]
    fn kills_always_drop_coins_and_sometimes_gear() {
        let mut rng = Rng::new(12345);
        let (mut gear, mut common, mut epic) = (0, 0, 0);
        for _ in 0..5_000 {
            let drops = roll_kill(&mut rng, 1, 1);
            assert!(drops.iter().any(|d| matches!(d, Drop::Coins(n) if *n > 0)));
            for d in drops {
                if let Drop::Item(it) = d {
                    assert!(it.is_valid());
                    if it.def().unwrap().equip_slot().is_some() {
                        gear += 1;
                        assert!(it.level_req() <= 2);
                        assert_eq!(
                            it.affixes.len(),
                            crate::logic::items::affix_count(it.rarity)
                        );
                        match it.rarity {
                            Rarity::Common => common += 1,
                            Rarity::Epic => epic += 1,
                            _ => {}
                        }
                    }
                }
            }
        }
        assert!((1_500..2_000).contains(&gear), "gear={gear}");
        assert!(common * 2 > gear, "common should be most frequent");
        assert!(epic > 0 && epic < gear / 10);
    }

    #[test]
    fn kill_materials_follow_kind_and_biome() {
        use crate::logic::items::{PRISM_SHARD, STARSTEEL_ORE};
        let count = |kind: &str, biome: &str, zl: u16, def: u16| {
            let mut rng = Rng::new(42);
            let ctx = KillCtx {
                kind: Some(kind),
                biome: Some(biome),
                zone_level: zl,
                elite: false,
            };
            (0..4_000)
                .flat_map(|_| roll_kill_in(&mut rng, 1, 1, &ctx))
                .filter(|d| matches!(d, Drop::Item(it) if it.def == def))
                .count()
        };
        assert!(count("shellgrub", "ruins", 1, CRAWLER_SHELL) > 400);
        assert_eq!(count("stonehorn", "ruins", 1, CRAWLER_SHELL), 0);
        assert!(count("shellgrub", "crystal", 5, PRISM_SHARD) > 150);
        assert_eq!(count("shellgrub", "ruins", 5, PRISM_SHARD), 0);
        assert!(count("colossus", "crystal", 30, STARSTEEL_ORE) > 1_000);
        // Zone level raises the loot level.
        let mut rng = Rng::new(9);
        let ctx = KillCtx {
            zone_level: 20,
            ..Default::default()
        };
        let elite = KillCtx {
            kind: Some("shellgrub"),
            elite: true,
            ..Default::default()
        };
        assert!(
            roll_kill_in(&mut Rng::new(4), 1, 1, &elite)
                .iter()
                .any(|d| matches!(d, Drop::Item(it) if it.rarity >= Rarity::Uncommon)),
            "elites always drop uncommon+ gear"
        );
        let max_ilvl = (0..500)
            .flat_map(|_| roll_kill_in(&mut rng, 1, 1, &ctx))
            .filter_map(|d| match d {
                Drop::Item(it) if it.def().unwrap().equip_slot().is_some() => Some(it.ilvl),
                _ => None,
            })
            .max()
            .unwrap();
        assert!(max_ilvl >= 19);
    }

    #[test]
    fn higher_levels_unlock_more_items() {
        let mut rng = Rng::new(99);
        let max_req = (0..2_000)
            .map(|_| roll_equipment(&mut rng, 12, Rarity::Common, 0).level_req())
            .max()
            .unwrap();
        assert!(max_req >= 11);
    }

    #[test]
    fn chests_are_generous() {
        let mut rng = Rng::new(5);
        for _ in 0..200 {
            let drops = roll_chest(&mut rng, 2);
            let coins: u32 = drops
                .iter()
                .map(|d| if let Drop::Coins(n) = d { *n } else { 0 })
                .sum();
            assert!(coins >= 15);
            assert!(drops.iter().any(
                |d| matches!(d, Drop::Item(it) if it.rarity >= Rarity::Uncommon && it.def().unwrap().equip_slot().is_some())
            ));
        }
    }
}
