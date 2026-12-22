//! Characters for trying things (`testsave`): built from the game's own code or kept as files
//! of older builds. Each gets its own slot, reused every time.

use crate::logic::character::Character;
use crate::logic::pilot::preset;
use crate::logic::world::WorldProgress;

pub struct TestSave {
    pub id: &'static str,
    pub about: &'static str,
    /// The character's name.
    pub name: &'static str,
    /// The slot's file. The `_` keeps it apart from every slot a player can make
    /// (`profiles::slug` never writes one).
    pub slot: &'static str,
}

pub const TESTS: &[TestSave] = &[
    TestSave {
        id: "fresh",
        about: "A new character, before the first quest",
        name: "Dev Fresh",
        slot: "dev_fresh",
    },
    TestSave {
        id: "mid",
        about: "Level 20, past the first boss",
        name: "Dev Mid",
        slot: "dev_mid",
    },
    TestSave {
        id: "veteran",
        about: "A save an older build wrote",
        name: "Dev Veteran",
        slot: "dev_veteran",
    },
];

/// Is this the slot of a test character (not one of the player's own)?
pub fn is_test_slot(id: &str) -> bool {
    TESTS.iter().any(|t| t.slot == id)
}

const VETERAN: &str = include_str!("../../../tests/fixtures/saves/a836e30/character.json");
const VETERAN_WORLD: &str = include_str!("../../../tests/fixtures/saves/a836e30/world.json");

/// The character and world progress of a test save.
pub fn build(t: &TestSave) -> Result<(Character, WorldProgress), String> {
    let mut world = WorldProgress::default();
    let mut c = match t.id {
        "fresh" => Character::new(t.name),
        "mid" => {
            let mut c = Character::new(t.name);
            preset::typical(&mut c, 20);
            c.record_boss_defeat("colossus");
            c.coins = 1500;
            c
        }
        _ => {
            world = WorldProgress::from_json(VETERAN_WORLD);
            Character::from_json(VETERAN).map_err(|e| e.to_string())?
        }
    };
    c.name = t.name.to_owned();
    Ok((c, world))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_saves_load_and_never_share_a_players_slot() {
        for t in TESTS {
            let (c, w) = build(t).unwrap();
            assert_eq!(c.name, t.name);
            let back = Character::from_json(&c.to_json()).unwrap();
            assert_eq!(back.combat_level(), c.combat_level());
            assert_eq!(WorldProgress::from_json(&w.to_json()), w);
            assert_ne!(crate::logic::profiles::slug(t.name), t.slot);
            assert!(t.slot.contains('_'));
            assert!(is_test_slot(t.slot) && !is_test_slot(&crate::logic::profiles::slug(t.name)));
        }
        let level = |i: usize| build(&TESTS[i]).unwrap().0.combat_level();
        assert_eq!(level(0), 1);
        assert!(level(1) >= 18);
        assert!(build(&TESTS[2]).unwrap().1.last_zone.is_some());
    }
}
