//! Mini-bosses and rare foes, the rules that need no engine (docs/MINIBOSSES.md): the entity id of a
//! zone's mini-boss, which ordinary foe a rare one stands in for, and what they are worth.

use super::enemy_ai::defs::mix;
use super::enemy_ai::{EnemyDef, catalog};

/// Entity id of a zone's mini-boss (its spawners count up from 0, world events use 900-911, the
/// developer tools 5000 on).
pub const MINI_ID: u32 = 920;

/// Chance (percent) that a zone holds a rare foe when it starts afresh or after a rest.
pub const RARE_PCT: u32 = 12;

/// Which spawner's foe is a rare one this time, and which: `spots` are the candidates (entity ids of
/// ordinary foes that stand on a floor), `biome` the zone's. `seed` must differ from session to
/// session and from rest to rest. Only the zone's authority rolls; the others see the kind.
pub fn rare_roll(seed: u32, spots: &[u32], biome: &str) -> Option<(u32, &'static EnemyDef)> {
    let kinds: Vec<&EnemyDef> = catalog()
        .kinds
        .iter()
        .filter(|k| k.ai.rare.as_ref().is_some_and(|r| r.biome == biome))
        .collect();
    let h = mix(seed);
    if spots.is_empty() || kinds.is_empty() || h % 100 >= RARE_PCT {
        return None;
    }
    let at = spots[mix(h ^ 0x51ed) as usize % spots.len()];
    Some((at, kinds[mix(h ^ 0xa11c) as usize % kinds.len()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_foes_come_now_and_then_and_every_kind_does() {
        for biome in ["ruins", "crystal", "foundry", "gale", "tide", "dusk"] {
            let hits: Vec<_> = (0..4000u32)
                .filter_map(|s| rare_roll(s, &[2, 5, 9], biome))
                .collect();
            let pct = hits.len() * 100 / 4000;
            assert!((10..=14).contains(&pct), "{biome}: {pct} %");
            let mut kinds: Vec<u16> = hits.iter().map(|(_, k)| k.id).collect();
            kinds.sort_unstable();
            kinds.dedup();
            assert_eq!(kinds.len(), 3, "{biome}");
        }
        assert!((0..500).all(|s| rare_roll(s, &[], "ruins").is_none()));
    }
}
