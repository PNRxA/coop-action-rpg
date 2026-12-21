//! `--pilot-level=N`: the character a measurement run plays, the same "typical character of
//! Combat level N" the balance simulation assumes (`logic/balance_sim.rs`): core skills at N,
//! the others at half, every skill tree spent in its default order, uncommon gear of item
//! level N (short blade, helm, coat, boots), the abilities found by then on its bar, and a
//! few healing potions.

use coop_protocol::{EquipSlot, Rarity};

use super::super::character::Character;
use super::super::items::{Item, RED_TONIC, roll_affixes};
use super::super::skills::migrate::{Legacy, migrate};
use super::super::stats::WeaponClass;

/// Healing potions a typical player carries into a trial.
pub const POTIONS: u16 = 4;

/// Turns `c` into the typical character of Combat level `level` (name and look kept).
pub fn typical(c: &mut Character, level: u16) {
    c.skills = migrate(&Legacy {
        level,
        weapon: Some(WeaponClass::ShortBlade),
        ..Default::default()
    });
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
    // Abilities a player of that level has found by then (Lorestones along the story).
    for (from, id) in [(4u16, "cinder_bolt"), (12, "gyre_cut"), (24, "rootquake")] {
        if level >= from {
            c.kit.learn(id);
        }
    }
    let have = c.healing_potions();
    if have < u32::from(POTIONS) {
        let _ = c.bag.add(Item::new(RED_TONIC, POTIONS - have as u16));
    }
    c.sync_kit();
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
}
