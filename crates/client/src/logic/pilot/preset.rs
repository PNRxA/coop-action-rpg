//! `--pilot-level=N`: the character a measurement run plays, the same "typical character of
//! Combat level N" the balance simulation assumes (`logic/balance_sim.rs`): core skills at N,
//! the others at half, every skill tree spent in its default order, uncommon gear of item
//! level N (short blade or the plain weapon of `typical_with`'s class, helm, coat, boots), the relics and ability bar the balance model
//! assumes for that character (`balance_model::best_relics` / `best_bar`: the best damage set
//! its relic slots allow, the three most kindle-efficient damage abilities it can have found by
//! then), and a few healing potions.

use coop_protocol::{EquipSlot, Rarity};

use super::super::character::Character;
use super::super::items::{Item, RED_TONIC, roll_affixes};
use super::super::loot::Rng;
use super::super::skills::migrate::{Legacy, migrate};
use super::super::stats::WeaponClass;

/// Healing potions a typical player carries into a trial.
pub const POTIONS: u16 = 4;

/// Turns `c` into the typical character of Combat level `level` (name and look kept).
pub fn typical(c: &mut Character, level: u16) {
    typical_with(c, level, WeaponClass::ShortBlade);
}

/// [`typical`] playing another weapon class: its skill at `level`, its plain weapon, and the
/// relics and bar that suit it.
pub fn typical_with(c: &mut Character, level: u16, class: WeaponClass) {
    c.skills = migrate(&Legacy {
        level,
        weapon: Some(class),
        ..Default::default()
    });
    for (slot, def) in [
        (
            EquipSlot::Weapon,
            super::super::balance_model::plain_weapon(class),
        ),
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
    c.sync_kit();
    // The relics and the bar the balance model's typical character of this level has.
    let worn = super::super::balance_model::best_relics(c);
    c.kit.relics = worn
        .iter()
        .map(|n| Item::new(super::super::kit::RELIC_ITEM_BASE + n, 1))
        .collect();
    let bar = super::super::balance_model::best_bar(c, &worn);
    for id in &bar {
        c.kit.learn(id);
    }
    for (slot, id) in bar.iter().enumerate() {
        c.kit.set_slot(slot, Some(id));
    }
    let have = c.healing_potions();
    if have < u32::from(POTIONS) {
        let _ = c.bag.add(Item::new(RED_TONIC, POTIONS - have as u16));
    }
    c.sync_kit();
}

/// `--pilot-gear=mixed`: the typical gear with each piece rolled by itself, as it drops. ([`typical`] begins its dice
/// anew for every piece, so that all four have the same affix: which one goes by the level, and 4 x Attack strikes
/// more than twice as hard as 4 x Move Speed.) The affixes it got.
pub fn mix(c: &mut Character, level: u16, seed: u32) -> String {
    let mut rng = Rng::new(seed.wrapping_mul(131) + u32::from(level));
    let mut got = Vec::new();
    for it in c.equipment.values_mut() {
        it.affixes = roll_affixes(it.rarity, level, |n| rng.below(n));
        got.extend((it.affixes.iter()).map(|a| format!("{:?} {}", a.stat, a.value)));
    }
    c.sync_kit();
    got.join(", ")
}

/// Upgrades of the best a forge can make.
pub const BEST: u16 = 10;

/// `--pilot-gear=forged`: swaps the gear for a full set of the best forged tier of `level`, as
/// the forge makes it (no upgrades, affixes rolled from `seed`); relics, bar and potions stay.
/// The set's name. `best` (`--pilot-gear=best`): all a forge can make of it, every piece Epic and +10.
pub fn forge(c: &mut Character, level: u16, seed: u32, best: bool) -> Option<&'static str> {
    let mut set = *super::super::balance_model::forged_for(level)?;
    if best {
        set.rarity = Rarity::Epic;
    }
    let up = if best { BEST } else { 0 };
    let mut rng = Rng::new(seed.wrapping_mul(77) + 5);
    let class = c.wielded().unwrap_or(WeaponClass::ShortBlade);
    super::super::balance_model::wear_set(c, &set, class, level, up, |n| rng.below(n));
    c.sync_kit();
    Some(set.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typical_characters_have_their_level() {
        for l in [5u16, 20, 40] {
            let mut c = Character::new("P");
            typical(&mut c, l);
            let got = c.combat_level();
            assert!(got.abs_diff(l) <= 2, "level {l}: combat {got}");
            assert!(c.healing_potions() >= u32::from(POTIONS));
        }
    }

    #[test]
    fn mixed_gear_is_rolled_piece_by_piece() {
        let attack = |seed| {
            let mut c = Character::new("P");
            typical(&mut c, 70);
            let got = mix(&mut c, 70, seed);
            (got, c.combat().attack)
        };
        assert_eq!(attack(3), attack(3));
        let all: Vec<_> = (1..=40).map(attack).collect();
        let alike = |got: &str| {
            let mut kinds: Vec<_> = got.split(", ").collect();
            kinds.dedup();
            kinds.len() == 1
        };
        assert!(all.iter().filter(|(g, _)| alike(g)).count() <= 2);
        let mean = all.iter().map(|a| a.1).sum::<i32>() / 40;
        assert!((49..=75).contains(&mean), "{mean}");
    }

    #[test]
    fn any_class_can_be_typical() {
        for class in WeaponClass::ALL {
            let mut c = Character::new("P");
            typical_with(&mut c, 30, class);
            assert_eq!(c.wielded(), Some(class));
            assert!(c.combat_level().abs_diff(30) <= 2, "{class:?}");
            let worn = c.kit.relic_nums();
            assert_eq!(worn.len(), c.relic_slots(), "{class:?}");
            c.sanitize();
            assert_eq!(c.wielded(), Some(class), "{class:?}: a valid save");
        }
    }

    #[test]
    fn typical_characters_wear_the_balance_models_kit() {
        use super::super::super::balance_model as model;
        for l in [5u16, 30, 42, 50] {
            let mut c = Character::new("P");
            typical(&mut c, l);
            let worn = c.kit.relic_nums();
            assert_eq!(worn, model::best_relics(&c), "level {l}");
            assert_eq!(
                worn.len(),
                c.relic_slots(),
                "level {l}: every relic slot filled"
            );
            let bar: Vec<String> = c.kit.bar.iter().flatten().cloned().collect();
            assert_eq!(bar, model::best_bar(&c, &worn), "level {l}");
            assert!(!bar.is_empty());
        }
    }
}
