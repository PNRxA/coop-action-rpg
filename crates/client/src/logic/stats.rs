//! Character statistics: the stat set, attributes (where level-up points go), weapon classes and
//! the combat profile that turns all of it into numbers the movement/combat code uses.
//!
//! Every stat has a gameplay effect:
//!
//! | Stat | Effect |
//! | --- | --- |
//! | Max HP | health pool |
//! | Attack | damage per hit (scaled by the weapon class) |
//! | Defence | reduces contact damage taken (`raw * 20 / (20 + def)`) |
//! | Move speed | run speed, percent (capped) |
//! | Crit chance | chance for a double-damage hit, percent (capped) |
//! | Dash cooldown | reduction of the dash cooldown, percent (capped) |

use std::ops::{Add, AddAssign};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stat {
    MaxHp,
    Attack,
    Defence,
    MoveSpeed,
    Crit,
    DashCooldown,
}

impl Stat {
    pub const ALL: [Stat; 6] = [
        Stat::MaxHp,
        Stat::Attack,
        Stat::Defence,
        Stat::MoveSpeed,
        Stat::Crit,
        Stat::DashCooldown,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn name(self) -> &'static str {
        match self {
            Stat::MaxHp => "Max HP",
            Stat::Attack => "Attack",
            Stat::Defence => "Defence",
            Stat::MoveSpeed => "Move speed",
            Stat::Crit => "Crit chance",
            Stat::DashCooldown => "Dash cooldown",
        }
    }

    /// Whether the value is a percentage.
    pub const fn is_percent(self) -> bool {
        matches!(self, Stat::MoveSpeed | Stat::Crit | Stat::DashCooldown)
    }

    /// Word used in front of an item name when this is its strongest rolled affix.
    pub const fn affix_word(self) -> &'static str {
        match self {
            Stat::MaxHp => "Hale",
            Stat::Attack => "Brutal",
            Stat::Defence => "Warded",
            Stat::MoveSpeed => "Fleet",
            Stat::Crit => "Keen",
            Stat::DashCooldown => "Restless",
        }
    }

    /// Item-modifier style text, e.g. `+5 Attack`, `+3% Crit chance`, `-8% Dash cooldown`.
    pub fn format_mod(self, v: i32) -> String {
        match self {
            // Dash cooldown bonuses are reductions: show them as negative.
            Stat::DashCooldown => format!("{:+}% {}", -v, self.name()),
            s if s.is_percent() => format!("{v:+}% {}", s.name()),
            s => format!("{v:+} {}", s.name()),
        }
    }
}

/// One value per [`Stat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StatBlock(pub [i32; 6]);

impl StatBlock {
    pub fn of(pairs: &[(Stat, i32)]) -> Self {
        let mut b = Self::default();
        for &(s, v) in pairs {
            b.add_stat(s, v);
        }
        b
    }

    pub fn get(&self, s: Stat) -> i32 {
        self.0[s.index()]
    }

    pub fn add_stat(&mut self, s: Stat, v: i32) {
        self.0[s.index()] += v;
    }

    /// Scales every value by `percent / 100`, rounding to nearest, keeping non-zero values
    /// non-zero.
    pub fn scaled(self, percent: i32) -> Self {
        Self(self.0.map(|v| {
            if v == 0 {
                0
            } else {
                let s = (v * percent + 50 * v.signum()) / 100;
                if s == 0 { v.signum() } else { s }
            }
        }))
    }

    pub fn iter(&self) -> impl Iterator<Item = (Stat, i32)> + '_ {
        Stat::ALL.into_iter().map(|s| (s, self.get(s)))
    }

    pub fn nonzero(&self) -> impl Iterator<Item = (Stat, i32)> + '_ {
        self.iter().filter(|(_, v)| *v != 0)
    }
}

impl Add for StatBlock {
    type Output = StatBlock;
    fn add(mut self, o: StatBlock) -> StatBlock {
        for i in 0..self.0.len() {
            self.0[i] += o.0[i];
        }
        self
    }
}

impl AddAssign for StatBlock {
    fn add_assign(&mut self, o: StatBlock) {
        *self = *self + o;
    }
}

/// Where level-up points go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Attribute {
    /// +2 Attack per point.
    Might,
    /// +6 Max HP per point, +1 Defence per 2 points.
    Vigor,
    /// +1% crit, +1% move speed, +2% dash cooldown reduction per point.
    Agility,
}

impl Attribute {
    pub const ALL: [Attribute; 3] = [Attribute::Might, Attribute::Vigor, Attribute::Agility];

    pub const fn name(self) -> &'static str {
        match self {
            Attribute::Might => "Might",
            Attribute::Vigor => "Vigor",
            Attribute::Agility => "Agility",
        }
    }

    pub const fn blurb(self) -> &'static str {
        match self {
            Attribute::Might => "+2 Attack",
            Attribute::Vigor => "+6 Max HP, +1 Defence / 2 pts",
            Attribute::Agility => "+1% Crit, +1% Speed, +2% Dash",
        }
    }
}

pub const POINTS_PER_LEVEL: u16 = 3;
pub const MAX_LEVEL: u16 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Attributes {
    pub might: u16,
    pub vigor: u16,
    pub agility: u16,
}

impl Attributes {
    pub fn get(&self, a: Attribute) -> u16 {
        match a {
            Attribute::Might => self.might,
            Attribute::Vigor => self.vigor,
            Attribute::Agility => self.agility,
        }
    }

    pub fn get_mut(&mut self, a: Attribute) -> &mut u16 {
        match a {
            Attribute::Might => &mut self.might,
            Attribute::Vigor => &mut self.vigor,
            Attribute::Agility => &mut self.agility,
        }
    }

    pub fn total(&self) -> u16 {
        self.might + self.vigor + self.agility
    }
}

/// Stats from level and attributes alone (before equipment).
pub fn base_stats(level: u16, attrs: &Attributes) -> StatBlock {
    let l = i32::from(level.max(1)) - 1;
    let (m, v, a) = (
        i32::from(attrs.might),
        i32::from(attrs.vigor),
        i32::from(attrs.agility),
    );
    StatBlock::of(&[
        (Stat::MaxHp, 30 + 3 * l + 6 * v),
        (Stat::Attack, 5 + l / 2 + 2 * m),
        (Stat::Defence, v / 2),
        (Stat::MoveSpeed, a),
        (Stat::Crit, 5 + a),
        (Stat::DashCooldown, 2 * a),
    ])
}

/// Melee weapon families. The class decides reach, swing speed, damage, knockback, combo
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

pub const UNARMED: WeaponParams = WeaponParams {
    damage_pct: 60,
    reach: 0.75,
    cooldown: 0.30,
    knockback: 0.6,
    combo: 2,
    finisher_pct: 120,
};

impl WeaponClass {
    pub const ALL: [WeaponClass; 8] = [
        WeaponClass::ShortBlade,
        WeaponClass::LongBlade,
        WeaponClass::Hammer,
        WeaponClass::Spear,
        WeaponClass::Dagger,
        WeaponClass::Axe,
        WeaponClass::Staff,
        WeaponClass::Scythe,
    ];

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

pub const BASE_DASH_COOLDOWN: f32 = 0.45;
pub const MAX_SPEED_BONUS: i32 = 60;
pub const MAX_DASH_REDUCTION: i32 = 60;
pub const MAX_CRIT: i32 = 75;

/// Everything combat/movement needs, derived from stats + weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatProfile {
    pub max_hp: i32,
    pub attack: i32,
    pub defence: i32,
    pub crit_pct: u32,
    pub speed_mul: f32,
    pub dash_cooldown: f32,
    pub weapon: WeaponParams,
    /// Total swing duration (the active window is the first ~half).
    pub attack_time: f32,
}

impl CombatProfile {
    pub fn new(stats: &StatBlock, weapon: Option<WeaponClass>) -> Self {
        let weapon = weapon.map_or(UNARMED, WeaponClass::params);
        let speed = stats.get(Stat::MoveSpeed).clamp(-50, MAX_SPEED_BONUS);
        let dash = stats.get(Stat::DashCooldown).clamp(0, MAX_DASH_REDUCTION);
        Self {
            max_hp: stats.get(Stat::MaxHp).max(1),
            attack: stats.get(Stat::Attack).max(1),
            defence: stats.get(Stat::Defence).max(0),
            crit_pct: stats.get(Stat::Crit).clamp(0, MAX_CRIT) as u32,
            speed_mul: 1.0 + speed as f32 / 100.0,
            dash_cooldown: BASE_DASH_COOLDOWN * (1.0 - dash as f32 / 100.0),
            weapon,
            attack_time: (weapon.cooldown * 0.76).clamp(0.16, 0.45),
        }
    }

    /// Damage of one hit.
    pub fn hit_damage(&self, crit: bool) -> i32 {
        let d = (self.attack * self.weapon.damage_pct / 100).max(1);
        if crit { d * 2 } else { d }
    }

    /// Damage of a basic swing at combo position `step` (0-based): the last swing of the combo
    /// is the finisher.
    pub fn combo_damage(&self, crit: bool, step: u8) -> i32 {
        let d = self.hit_damage(crit);
        if self.is_finisher(step) {
            (d * self.weapon.finisher_pct / 100).max(1)
        } else {
            d
        }
    }

    pub fn is_finisher(&self, step: u8) -> bool {
        self.weapon.combo > 1 && step + 1 == self.weapon.combo
    }

    /// Damage actually taken from a raw hit, after defence.
    pub fn damage_taken(&self, raw: i32) -> i32 {
        if raw <= 0 {
            return 0;
        }
        ((raw * 20 + (20 + self.defence) / 2) / (20 + self.defence)).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_math() {
        let a = StatBlock::of(&[(Stat::Attack, 4), (Stat::MaxHp, 10)]);
        let b = StatBlock::of(&[(Stat::Attack, 1)]);
        assert_eq!((a + b).get(Stat::Attack), 5);
        assert_eq!(a.scaled(150).get(Stat::MaxHp), 15);
        // Small values never round away to nothing.
        assert_eq!(
            StatBlock::of(&[(Stat::Crit, 1)]).scaled(40).get(Stat::Crit),
            1
        );
        assert_eq!(a.nonzero().count(), 2);
    }

    #[test]
    fn attributes_feed_stats() {
        let none = base_stats(1, &Attributes::default());
        let mighty = base_stats(
            1,
            &Attributes {
                might: 3,
                ..Default::default()
            },
        );
        assert_eq!(mighty.get(Stat::Attack) - none.get(Stat::Attack), 6);
        let agile = base_stats(
            1,
            &Attributes {
                agility: 5,
                ..Default::default()
            },
        );
        assert!(agile.get(Stat::Crit) > none.get(Stat::Crit));
        assert!(agile.get(Stat::DashCooldown) > 0);
        assert!(base_stats(10, &Attributes::default()).get(Stat::MaxHp) > none.get(Stat::MaxHp));
    }

    #[test]
    fn weapon_classes_differ() {
        let s = base_stats(1, &Attributes::default());
        let hammer = CombatProfile::new(&s, Some(WeaponClass::Hammer));
        let dagger = CombatProfile::new(&s, Some(WeaponClass::Dagger));
        let spear = CombatProfile::new(&s, Some(WeaponClass::Spear));
        assert!(hammer.hit_damage(false) > dagger.hit_damage(false));
        assert!(hammer.weapon.cooldown > dagger.weapon.cooldown);
        assert!(hammer.weapon.knockback > dagger.weapon.knockback);
        assert!(spear.weapon.reach > dagger.weapon.reach);
        assert!(dagger.attack_time < hammer.attack_time);
        assert_eq!(hammer.hit_damage(true), hammer.hit_damage(false) * 2);
    }

    #[test]
    fn every_class_has_its_own_feel() {
        let s = base_stats(1, &Attributes::default());
        let mut seen = std::collections::BTreeSet::new();
        for c in WeaponClass::ALL {
            let p = c.params();
            assert!((1..=4).contains(&p.combo), "{c:?}");
            // (reach, speed, combo, knockback) differ for every class.
            let key = (
                (p.reach * 100.0) as i32,
                (p.cooldown * 100.0) as i32,
                p.combo,
                (p.knockback * 100.0) as i32,
            );
            assert!(seen.insert(key), "{c:?} feels like another class");
            let prof = CombatProfile::new(&s, Some(c));
            if p.combo > 1 {
                assert!(prof.combo_damage(false, p.combo - 1) > prof.combo_damage(false, 0));
                assert!(!prof.is_finisher(0));
            } else {
                assert!(
                    !prof.is_finisher(0),
                    "single-swing classes have no finisher"
                );
            }
        }
        // Daggers chain the longest combos, hammers hit once and hard.
        assert!(WeaponClass::Dagger.params().combo > WeaponClass::Hammer.params().combo);
    }

    #[test]
    fn caps_and_mitigation() {
        let s = StatBlock::of(&[
            (Stat::MoveSpeed, 500),
            (Stat::DashCooldown, 500),
            (Stat::Crit, 500),
            (Stat::Defence, 20),
        ]);
        let p = CombatProfile::new(&s, None);
        assert!((p.speed_mul - 1.6).abs() < 1e-4);
        assert!(p.dash_cooldown > 0.1);
        assert_eq!(p.crit_pct, 75);
        assert_eq!(p.damage_taken(10), 5);
        assert_eq!(p.damage_taken(1), 1);
        let naked = CombatProfile::new(&StatBlock::default(), None);
        assert_eq!(naked.damage_taken(4), 4);
    }

    #[test]
    fn formatting() {
        assert_eq!(Stat::Attack.format_mod(5), "+5 Attack");
        assert_eq!(Stat::Crit.format_mod(3), "+3% Crit chance");
        assert_eq!(Stat::DashCooldown.format_mod(8), "-8% Dash cooldown");
    }
}
