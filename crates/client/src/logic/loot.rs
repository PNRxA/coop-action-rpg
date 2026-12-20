//! Instanced loot: every player rolls their own drop when an enemy dies, so there is nothing to
//! contest or synchronise.

use coop_protocol::{ItemInstance, Rarity};

use super::character::ITEMS;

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
}

fn roll_rarity(rng: &mut Rng) -> Rarity {
    match rng.below(1000) {
        0..=4 => Rarity::Legendary,
        5..=29 => Rarity::Epic,
        30..=119 => Rarity::Rare,
        120..=379 => Rarity::Uncommon,
        _ => Rarity::Common,
    }
}

/// Rolls a drop for a kill of an enemy of `enemy_level`. `drop_chance` in percent.
pub fn roll_drop(rng: &mut Rng, enemy_level: u16, drop_chance: u32) -> Option<ItemInstance> {
    if !rng.chance(drop_chance) {
        return None;
    }
    let def = ITEMS[rng.below(ITEMS.len() as u32) as usize].id;
    let spread = rng.below(3) as u16;
    Some(ItemInstance {
        def,
        rarity: roll_rarity(rng),
        level: (enemy_level + spread).saturating_sub(1).max(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_seed() {
        let a: Vec<_> = (0..20)
            .map(|_| roll_drop(&mut Rng::new(7), 3, 100))
            .collect();
        let b: Vec<_> = (0..20)
            .map(|_| roll_drop(&mut Rng::new(7), 3, 100))
            .collect();
        assert_eq!(a, b);
    }

    #[test]
    fn distribution_is_sane() {
        let mut rng = Rng::new(12345);
        let mut drops = 0;
        let mut common = 0;
        for _ in 0..10_000 {
            if let Some(it) = roll_drop(&mut rng, 1, 50) {
                drops += 1;
                assert!(it.level >= 1);
                if it.rarity == Rarity::Common {
                    common += 1;
                }
            }
        }
        assert!((4_000..6_000).contains(&drops), "drops={drops}");
        assert!(common * 2 > drops, "common should be most frequent");
    }
}
