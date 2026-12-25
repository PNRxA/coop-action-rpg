//! The weapon families: every foe, relic and number that asks what somebody fights with asks here.

use serde::{Deserialize, Serialize};

/// Weapon families. The class decides reach, swing speed, damage, knockback, combo
/// length and the charged-heavy special (`abilities.json` `weapon_specials`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WeaponClass {
    ShortBlade,
    LongBlade,
    Hammer,
    Spear,
    Dagger,
    Axe,
    Staff,
    Scythe,
    // Ranged (`logic/ranged.rs`, docs/RANGED.md): `combo` is the quiver, the finisher its last
    // shot. Append only: `class as u8` is on the wire (`AbilityCast` 200 + class).
    Bow,
    Arbalest,
    Sling,
    // Focuses (`logic/magic.rs`, docs/MAGIC.md): `combo` is how many lights they keep (knots,
    // smoulders), never a finisher.
    Wisplamp,
    Spindle,
    Censer,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponParams {
    /// Damage multiplier on Attack, percent.
    pub damage_pct: i32,
    /// Hitbox reach multiplier (1.0 = base slash).
    pub reach: f32,
    /// Seconds between swings.
    pub cooldown: f32,
    /// Knockback multiplier.
    pub knockback: f32,
    /// Swings in a combo (chained within the combo window); the last one is the finisher.
    pub combo: u8,
    /// Damage of the combo finisher, percent of a normal swing (knockback scales too).
    pub finisher_pct: i32,
}

impl WeaponClass {
    pub const ALL: [WeaponClass; 14] = [
        WeaponClass::ShortBlade,
        WeaponClass::LongBlade,
        WeaponClass::Hammer,
        WeaponClass::Spear,
        WeaponClass::Dagger,
        WeaponClass::Axe,
        WeaponClass::Staff,
        WeaponClass::Scythe,
        WeaponClass::Bow,
        WeaponClass::Arbalest,
        WeaponClass::Sling,
        WeaponClass::Wisplamp,
        WeaponClass::Spindle,
        WeaponClass::Censer,
    ];

    /// The families that shoot (`logic/ranged.rs`).
    pub const RANGED: [WeaponClass; 3] =
        [WeaponClass::Bow, WeaponClass::Arbalest, WeaponClass::Sling];

    /// The focuses (`logic/magic.rs`).
    pub const MAGIC: [WeaponClass; 3] = [
        WeaponClass::Wisplamp,
        WeaponClass::Spindle,
        WeaponClass::Censer,
    ];

    pub const fn is_magic(self) -> bool {
        matches!(
            self,
            WeaponClass::Wisplamp | WeaponClass::Spindle | WeaponClass::Censer
        )
    }

    /// Fights from a distance: it doesn't swing, and foes it hits from afar are roused.
    pub const fn is_far(self) -> bool {
        self.is_ranged() || self.is_magic()
    }

    pub const fn is_ranged(self) -> bool {
        matches!(
            self,
            WeaponClass::Bow | WeaponClass::Arbalest | WeaponClass::Sling
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            WeaponClass::ShortBlade => "Short blade",
            WeaponClass::LongBlade => "Long blade",
            WeaponClass::Hammer => "Hammer",
            WeaponClass::Spear => "Spear",
            WeaponClass::Dagger => "Dagger",
            WeaponClass::Axe => "Axe",
            WeaponClass::Staff => "Staff",
            WeaponClass::Scythe => "Scythe",
            WeaponClass::Bow => "Bow",
            WeaponClass::Arbalest => "Arbalest",
            WeaponClass::Sling => "Sling",
            WeaponClass::Wisplamp => "Wisplamp",
            WeaponClass::Spindle => "Spindle",
            WeaponClass::Censer => "Censer",
        }
    }

    pub const fn params(self) -> WeaponParams {
        let (damage_pct, reach, cooldown, knockback, combo, finisher_pct) = match self {
            WeaponClass::ShortBlade => (100, 1.0, 0.34, 1.0, 3, 150),
            WeaponClass::LongBlade => (120, 1.25, 0.42, 1.1, 2, 150),
            WeaponClass::Hammer => (165, 1.0, 0.58, 1.9, 1, 100),
            WeaponClass::Spear => (105, 1.55, 0.44, 1.2, 2, 135),
            WeaponClass::Dagger => (70, 0.8, 0.22, 0.7, 4, 170),
            WeaponClass::Axe => (135, 1.05, 0.46, 1.3, 3, 145),
            WeaponClass::Staff => (90, 1.35, 0.36, 1.5, 2, 130),
            WeaponClass::Scythe => (125, 1.45, 0.50, 1.0, 2, 145),
            // Reach scales the range; the cooldown is the shortest gap between two shots (how
            // often there is one to shoot: the quiver, `ranged.json`).
            WeaponClass::Bow => (140, 1.0, 0.30, 0.6, 5, 150),
            WeaponClass::Arbalest => (203, 1.0, 0.30, 1.7, 1, 100),
            WeaponClass::Sling => (174, 1.0, 0.26, 1.1, 3, 135),
            // A focus: damage of an ordinary cast (a wisp's pass, a needle, a coal's strike);
            // cooldown between two casts; `combo` = lights kept at once. Glow: `magic.json`.
            WeaponClass::Wisplamp => (84, 1.0, 0.45, 0.6, 1, 100),
            WeaponClass::Spindle => (116, 1.0, 0.34, 0.6, 4, 100),
            WeaponClass::Censer => (92, 1.0, 0.50, 0.9, 3, 100),
        };
        WeaponParams {
            damage_pct,
            reach,
            cooldown,
            knockback,
            combo,
            finisher_pct,
        }
    }
}
