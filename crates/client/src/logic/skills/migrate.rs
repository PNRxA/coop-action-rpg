//! Old saves (v1-v4: one character level, level XP, Might/Vigor/Agility points) become skills.
//!
//! The rule (unit-tested): the old level becomes the level of the five core skills (the
//! equipped weapon's skill, Barkhide, Emberlore, Stride, Vaulting), so Combat level equals the
//! old level; spent attribute points add a few levels where they were invested (Might to the
//! weapon, Vigor to Barkhide, Agility to Stride and Vaulting); the other skills start at half
//! the old level; the old in-level XP carries over to the weapon skill; and every tree spends
//! its points in its `auto` order, so the character is ready to play (respec is free).
//! Movement unlocks earned by level stay unlocked (the caller sets the permanent flags).

use super::data::skills;
use super::progress::SkillSave;
use super::xp::ids;
use crate::logic::stats::WeaponClass;

/// What a pre-skills save knew about progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Legacy {
    pub level: u16,
    /// XP into the current level.
    pub xp: u32,
    /// XP the old level needed (for the in-level fraction).
    pub xp_to_next: u32,
    pub might: u16,
    pub vigor: u16,
    pub agility: u16,
    /// Equipped weapon class (short blade if none).
    pub weapon: Option<WeaponClass>,
}

/// Old levels at which the movement unlocks came for free.
pub const OLD_WALL_JUMP_LEVEL: u16 = 4;
pub const OLD_DOUBLE_JUMP_LEVEL: u16 = 14;

pub fn migrate(old: &Legacy) -> SkillSave {
    let c = skills();
    let max = c.max_level;
    let l = old.level.clamp(1, max);
    let weapon = c
        .weapon_skill(old.weapon.unwrap_or(WeaponClass::ShortBlade))
        .id
        .clone();
    let mut s = SkillSave::default();
    let set = |s: &mut SkillSave, id: &str, level: u16| {
        let level = level.clamp(1, max);
        let xp = c.xp_for_level(level);
        if xp > s.xp(id) {
            s.xp.insert(id.to_owned(), xp);
        }
    };
    set(&mut s, &weapon, l + old.might / 6);
    set(&mut s, ids::BARKHIDE, l + old.vigor / 6);
    set(&mut s, ids::EMBERLORE, l);
    set(&mut s, ids::STRIDE, l + old.agility / 6);
    set(&mut s, ids::VAULTING, l + old.agility / 6);
    for id in [
        ids::TENDING,
        ids::ANVILWORK,
        ids::GLEANING,
        ids::HAGGLING,
        ids::WAYFARING,
        ids::KINSHIP,
    ] {
        set(&mut s, id, l / 2);
    }
    // The old in-level progress, as the same fraction of the weapon skill's next level.
    if old.xp_to_next > 0 && old.xp > 0 {
        let wl = s.level(&weapon);
        if wl < max {
            let need = c.xp_to_next(wl) as u64;
            let extra = (need * u64::from(old.xp.min(old.xp_to_next)) / u64::from(old.xp_to_next))
                .min(need - 1) as u32;
            *s.xp.entry(weapon.clone()).or_default() += extra;
        }
    }
    for def in &c.skills {
        s.auto_spend(&def.id);
    }
    s.last = Some(weapon);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::skills::effects::tree_bonuses;

    #[test]
    fn combat_level_matches_the_old_level() {
        for level in [1u16, 2, 4, 6, 14, 22, 30, 50] {
            let s = migrate(&Legacy {
                level,
                weapon: Some(WeaponClass::Hammer),
                ..Default::default()
            });
            assert_eq!(s.combat_level(), level, "old level {level}");
            assert_eq!(s.level("stonebreak"), level);
            assert_eq!(s.level("thornblade"), 1);
        }
    }

    #[test]
    fn relic_slots_and_unlocks_are_kept() {
        let c = skills();
        // Old relic slots by level: 1, 6 -> 2, 14 -> 3, 22 -> 4, 30 -> 5.
        for (level, slots) in [(1u16, 1usize), (5, 1), (6, 2), (14, 3), (22, 4), (30, 5)] {
            let s = migrate(&Legacy {
                level,
                ..Default::default()
            });
            assert_eq!(c.relic_slots(s.total_level()), slots, "old level {level}");
        }
        // Wall jump / double jump: the trees buy them too (the flags are set by the caller).
        let s = migrate(&Legacy {
            level: 14,
            ..Default::default()
        });
        let b = tree_bonuses(&s, None);
        assert!(b.wall_jump > 0 && b.double_jump > 0);
        assert!(b.abilities.iter().any(|a| a == "cinder_bolt"));
    }

    #[test]
    fn attribute_points_and_progress_count() {
        let base = migrate(&Legacy {
            level: 20,
            weapon: Some(WeaponClass::Axe),
            ..Default::default()
        });
        let invested = migrate(&Legacy {
            level: 20,
            might: 30,
            vigor: 12,
            agility: 18,
            xp: 50,
            xp_to_next: 100,
            weapon: Some(WeaponClass::Axe),
        });
        assert_eq!(invested.level("hewing"), 25);
        assert_eq!(invested.level("barkhide"), 22);
        assert_eq!(invested.level("stride"), 23);
        assert!(invested.xp("hewing") > skills().xp_for_level(25));
        assert!(invested.combat_level() >= base.combat_level());
        // Points are spent: nothing (or almost nothing) is left idle.
        assert!(
            invested.unspent_total() <= 18 * 3,
            "{}",
            invested.unspent_total()
        );
        assert_eq!(invested.last.as_deref(), Some("hewing"));
    }
}
