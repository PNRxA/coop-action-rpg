//! Setting a character's levels: exact skill and Combat levels, trees kept valid.

use crate::logic::character::Character;
use crate::logic::skills::skills;
use crate::logic::stats::WeaponClass;

/// Sets one skill (`None`: all) to `level`. A tree that cost more points than the level gives
/// is refunded.
pub fn set_skill(c: &mut Character, id: Option<&str>, level: u16) {
    let xp = skills().xp_for_level(level);
    for s in &skills().skills {
        if id.is_none_or(|i| i == s.id) {
            c.skills.xp.insert(s.id.clone(), xp);
        }
    }
    c.skills.sanitize();
    c.sync_kit();
}

/// Sets the skills Combat level is made of (the wielded weapon's, the toughness and kindle
/// ones) so it is `level`; the other weapon skills only come down if they are above it.
/// Returns the Combat level reached.
pub fn set_combat_level(c: &mut Character, level: u16) -> u16 {
    let cat = skills();
    let level = level.clamp(1, cat.max_level);
    let weapon = &cat
        .weapon_skill(c.wielded().unwrap_or(WeaponClass::ShortBlade))
        .id;
    let xp = cat.xp_for_level(level);
    for s in &cat.skills {
        let core = &s.id == weapon || cat.combat.terms.contains_key(&s.id);
        if core || (s.class.is_some() && c.skills.level(&s.id) > level) {
            c.skills.xp.insert(s.id.clone(), xp);
        }
    }
    // The weights are data: if they no longer average out, the weapon makes up the rest.
    if c.combat_level() != level
        && let Some(l) = (1..=cat.max_level).find(|l| {
            c.skills.xp.insert(weapon.clone(), cat.xp_for_level(*l));
            c.combat_level() >= level
        })
    {
        c.skills.xp.insert(weapon.clone(), cat.xp_for_level(l));
    }
    c.skills.sanitize();
    c.sync_kit();
    c.combat_level()
}

/// Spends the points of a tree (`None`: of all) in its default order; ranks bought.
pub fn spend(c: &mut Character, id: Option<&str>) -> u32 {
    let n = skills()
        .skills
        .iter()
        .filter(|s| id.is_none_or(|i| i == s.id))
        .map(|s| c.skills.auto_spend(&s.id))
        .sum();
    c.sync_kit();
    n
}

/// Takes the points of a tree (`None`: of all) back; how many.
pub fn respec(c: &mut Character, id: Option<&str>) -> u32 {
    skills()
        .skills
        .iter()
        .filter(|s| id.is_none_or(|i| i == s.id))
        .map(|s| c.respec(&s.id))
        .sum()
}

/// The level `kit` aims for: the zone's, except where that says nothing (the hub, a room).
pub fn typical_level(zone_level: u16, combat_level: u16) -> u16 {
    if zone_level > 1 {
        zone_level
    } else {
        combat_level
    }
}

/// A new character with this one's name and look.
pub fn fresh(c: &Character) -> Character {
    let mut n = Character::new(c.name.clone());
    n.appearance = c.appearance.clone();
    n.dyes = c.dyes.clone();
    n.dye_ext = c.dye_ext.clone();
    n.sanitize();
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::Item;

    #[test]
    fn combat_levels_are_exact_with_any_weapon_and_history() {
        let max = skills().max_level;
        for weapon in [101, 108, 107, 131, 132, 133, 141, 142, 143] {
            let mut c = Character::new("L");
            c.equipment
                .insert(coop_protocol::EquipSlot::Weapon, Item::new(weapon, 1));
            for l in (1..=max).chain((1..=max).rev()) {
                assert_eq!(set_combat_level(&mut c, l), l, "weapon {weapon}");
                spend(&mut c, None);
                let mut again = c.clone();
                again.sanitize();
                assert_eq!(again.skills, c.skills, "level {l}: a valid save");
            }
            assert_eq!(
                c.wielded(),
                Item::new(weapon, 1).def().unwrap().weapon_class()
            );
        }
        // A better weapon skill than the target comes down with it.
        let mut c = Character::new("L");
        set_skill(&mut c, Some("hewing"), 40);
        assert_eq!(set_combat_level(&mut c, 12), 12);
        assert_eq!(c.skill_level("hewing"), 12);
    }

    #[test]
    fn skills_stop_at_their_bounds_and_trees_stay_valid() {
        let max = skills().max_level;
        let mut c = Character::new("S");
        set_skill(&mut c, None, max);
        assert!(skills().skills.iter().all(|s| c.skill_level(&s.id) == max));
        assert!(spend(&mut c, None) > 0);
        set_skill(&mut c, Some("stride"), 3);
        assert_eq!(c.skill_level("stride"), 3);
        assert!(c.skills.points_spent("stride") <= 2);
        set_skill(&mut c, None, 1);
        assert_eq!(c.total_level(), skills().min_total());
        assert_eq!(c.skills.unspent_total(), 0);
        assert!(c.skills.trees.is_empty());
        set_skill(&mut c, None, 999);
        assert_eq!(c.skill_level("stride"), max);
        assert_eq!(respec(&mut c, None), 0);
    }

    #[test]
    fn a_fresh_character_keeps_only_name_and_look() {
        let mut c = Character::new("Ada");
        c.appearance.skin = coop_protocol::Rgba8::rgb(1, 2, 3);
        c.set_tint(
            coop_protocol::Slot::Cape,
            coop_protocol::Rgba8::rgb(9, 9, 9),
        );
        set_combat_level(&mut c, 30);
        c.coins = 500;
        c.quests.flags.insert("x".into());
        let f = fresh(&c);
        assert_eq!((f.name.as_str(), &f.appearance), ("Ada", &c.appearance));
        assert_eq!(f.dyes, c.dyes);
        assert_eq!((f.combat_level(), f.coins), (1, 0));
        assert!(f.quests.flags.is_empty());
    }

    #[test]
    fn kits_follow_the_zone_or_the_character() {
        assert_eq!(typical_level(26, 3), 26);
        assert_eq!(typical_level(1, 14), 14);
    }
}
