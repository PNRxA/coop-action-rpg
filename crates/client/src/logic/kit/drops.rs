//! Where relics, Lorestones and movement unlocks come from: elite / boss / chest drops (rolled
//! per player, like all loot) and the merchant's stock. Weights and chances are data
//! (`relics.json` `drop`, `drop_chance_pct`; `abilities.json` `unlock`).

use super::data::{LORESTONE_ITEM_BASE, RELIC_ITEM_BASE, kit};
use crate::logic::items::{DefId, Item, MOSSGRIP_CLAWS, UPDRAFT_PLUME};
use crate::logic::loot::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitSource {
    Elite,
    Boss,
    Chest,
}

/// Lorestone drop chance, percent of the relic chance (bosses: always one of each).
const LORESTONE_SHARE_PCT: u32 = 60;
/// Movement unlock items: chests may hold Mossgrip Claws, bosses an Updraft Plume.
const CLAWS_CHEST_PCT: u32 = 5;
pub const PLUME_BOSS_PCT: u32 = 40;

fn weighted<'a, T>(rng: &mut Rng, items: &[(&'a T, u32)]) -> Option<&'a T> {
    let total: u32 = items.iter().map(|(_, w)| *w).sum();
    if total == 0 {
        return None;
    }
    let mut r = rng.below(total);
    for (it, w) in items {
        if r < *w {
            return Some(it);
        }
        r -= w;
    }
    None
}

/// A random relic for a player of `level` (relics up to two levels ahead can drop).
pub fn roll_relic(rng: &mut Rng, level: u16) -> Option<Item> {
    let pool: Vec<_> = kit()
        .relics
        .iter()
        .filter(|r| r.drop > 0 && r.min_level <= level + 2)
        .map(|r| (r, r.drop))
        .collect();
    weighted(rng, &pool).map(|r| Item::new(RELIC_ITEM_BASE + r.num, 1))
}

/// A random Lorestone for a player of `level`.
pub fn roll_lorestone(rng: &mut Rng, level: u16) -> Option<Item> {
    let pool: Vec<_> = kit()
        .abilities
        .iter()
        .filter(|a| a.unlock.drop > 0 && a.unlock.min_level <= level + 2)
        .map(|a| (a, a.unlock.drop))
        .collect();
    weighted(rng, &pool).map(|a| Item::new(LORESTONE_ITEM_BASE + u16::from(a.num), 1))
}

/// Kit items from one elite kill, boss kill or chest.
pub fn roll_kit_drops(rng: &mut Rng, level: u16, source: KitSource) -> Vec<Item> {
    let c = &kit().relic_drop;
    let chance = match source {
        KitSource::Elite => c.elite,
        KitSource::Boss => c.boss,
        KitSource::Chest => c.chest,
    };
    let mut out = Vec::new();
    if rng.chance(chance) {
        out.extend(roll_relic(rng, level));
    }
    let lore = if source == KitSource::Boss {
        100
    } else {
        chance * LORESTONE_SHARE_PCT / 100
    };
    if rng.chance(lore) {
        out.extend(roll_lorestone(rng, level));
    }
    match source {
        KitSource::Chest if level >= 2 && rng.chance(CLAWS_CHEST_PCT) => {
            out.push(Item::new(MOSSGRIP_CLAWS, 1));
        }
        KitSource::Boss if rng.chance(PLUME_BOSS_PCT) => out.push(Item::new(UPDRAFT_PLUME, 1)),
        _ => {}
    }
    out
}

/// Kit items the merchant keeps in stock for a buyer of `level` (relics and Lorestones with a
/// shop price, Mossgrip Claws from level 2).
pub fn shop_stock(level: u16) -> Vec<DefId> {
    let cat = kit();
    let mut out: Vec<DefId> = cat
        .relics
        .iter()
        .filter(|r| r.shop.is_some() && r.min_level <= level)
        .map(|r| RELIC_ITEM_BASE + r.num)
        .collect();
    out.extend(
        cat.abilities
            .iter()
            .filter(|a| a.unlock.shop.is_some() && a.unlock.shop_level <= level)
            .map(|a| LORESTONE_ITEM_BASE + u16::from(a.num)),
    );
    if level >= 2 {
        out.push(MOSSGRIP_CLAWS);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::ItemKind;

    #[test]
    fn bosses_always_drop_a_relic_and_a_lorestone() {
        let mut rng = Rng::new(3);
        for _ in 0..50 {
            let d = roll_kit_drops(&mut rng, 30, KitSource::Boss);
            assert!(
                d.iter()
                    .any(|i| matches!(i.def().unwrap().kind, ItemKind::Relic(_)))
            );
            assert!(
                d.iter()
                    .any(|i| matches!(i.def().unwrap().kind, ItemKind::Lorestone(_)))
            );
        }
    }

    #[test]
    fn elite_and_chest_rates_are_rare_but_real() {
        let mut rng = Rng::new(11);
        let n = 4000;
        let mut relics = 0;
        let mut claws = 0;
        for _ in 0..n {
            for it in roll_kit_drops(&mut rng, 10, KitSource::Elite) {
                relics += usize::from(matches!(it.def().unwrap().kind, ItemKind::Relic(_)));
            }
            claws += roll_kit_drops(&mut rng, 10, KitSource::Chest)
                .iter()
                .filter(|i| i.def == MOSSGRIP_CLAWS)
                .count();
        }
        let pct = relics as f64 * 100.0 / n as f64;
        let want = f64::from(kit().relic_drop.elite);
        assert!((pct - want).abs() < 2.0, "elite relic rate {pct}");
        assert!(claws > 0);
    }

    #[test]
    fn low_levels_only_get_early_relics() {
        let mut rng = Rng::new(5);
        for _ in 0..500 {
            let r = roll_relic(&mut rng, 1).unwrap();
            let def = kit().relic_by_num(r.def - RELIC_ITEM_BASE).unwrap();
            assert!(def.min_level <= 3, "{}", def.id);
            assert_eq!(r.rarity, def.rarity);
        }
    }

    #[test]
    fn shop_stock_grows_with_level_and_has_prices() {
        let early = shop_stock(1);
        let late = shop_stock(20);
        assert!(late.len() > early.len());
        for d in late.iter().filter(|d| **d != MOSSGRIP_CLAWS) {
            assert!(crate::logic::balance::kit_shop_price(*d).is_some(), "{d}");
        }
        assert!(late.contains(&MOSSGRIP_CLAWS) && !early.contains(&MOSSGRIP_CLAWS));
    }
}
