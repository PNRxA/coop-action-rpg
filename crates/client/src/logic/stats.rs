//! Character statistics: the stat set, attributes (where level-up points go), weapon classes and
//! the combat profile that turns all of it into numbers the movement/combat code uses.
//!
//! Every stat has a gameplay effect:
//!
//! | Stat | Effect |
//! | --- | --- |
//! | Max HP | health pool |
//! | Attack | damage per hit (scaled by the weapon class) |
//! | Defence | reduces the damage of a hit, never by more than 60% ([`mitigation`]) |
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

/// No item gives more than this of any stat (the best there is gives a few hundred).
pub const STAT_LIMIT: i32 = 100_000;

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
        let x = &mut self.0[s.index()];
        *x = x.saturating_add(v);
    }

    /// Scales every value by `percent / 100`, rounding to nearest, keeping non-zero values
    /// non-zero.
    pub fn scaled(self, percent: i32) -> Self {
        self.scaled_ratio(percent, 100)
    }

    /// [`Self::scaled`] by `num / den`.
    pub fn scaled_ratio(self, num: i32, den: i32) -> Self {
        Self(self.0.map(|v| {
            if v == 0 {
                0
            } else {
                let (wide, num, den) = (i64::from(v), i64::from(num), i64::from(den));
                let s = (wide * num + den / 2 * wide.signum()) / den;
                let s = s.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                if s == 0 { v.signum() } else { s }
            }
        }))
    }

    /// Every value within [`STAT_LIMIT`], so that nothing reckoned from them can overflow.
    pub fn bounded(self) -> Self {
        Self(self.0.map(|v| v.clamp(-STAT_LIMIT, STAT_LIMIT)))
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
            self.0[i] = self.0[i].saturating_add(o.0[i]);
        }
        self
    }
}

impl AddAssign for StatBlock {
    fn add_assign(&mut self, o: StatBlock) {
        *self = *self + o;
    }
}

/// Highest skill level (see `logic::skills`; the data's `max_level` must not exceed it).
pub const MAX_LEVEL: u16 = 50;

/// A character's own stats before equipment and skill trees (there is no automatic growth:
/// power comes from gear and the skill trees).
pub fn base_stats() -> StatBlock {
    StatBlock::of(&[(Stat::MaxHp, 30), (Stat::Attack, 5), (Stat::Crit, 5)])
}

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

pub const UNARMED: WeaponParams = WeaponParams {
    damage_pct: 60,
    reach: 0.75,
    cooldown: 0.30,
    knockback: 0.6,
    combo: 2,
    finisher_pct: 120,
};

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

pub const BASE_DASH_COOLDOWN: f32 = 0.45;
pub const MAX_SPEED_BONUS: i32 = 60;
pub const MAX_DASH_REDUCTION: i32 = 60;
pub const MAX_CRIT: i32 = 75;

/// Defence up to here works in full; more of it has diminishing returns.
pub const DEFENCE_KNEE: i32 = 10;
/// Share of a hit no amount of Defence goes beyond.
pub const MAX_MITIGATION: f32 = 0.6;

/// Share of a hit Defence takes away: `def / (def + 20)` up to [`DEFENCE_KNEE`] (a third), then
/// the same slope bending towards [`MAX_MITIGATION`] (20: 45%, 40: 52%, 70: 56%).
pub fn mitigation(defence: i32) -> f32 {
    let knee = DEFENCE_KNEE as f32;
    let full = |d: f32| d / (d + 20.0);
    let d = defence.max(0) as f32;
    if d <= knee {
        return full(d);
    }
    let room = MAX_MITIGATION - full(knee);
    // The curve's slope at the knee is 20 / (knee + 20)^2: carry on with it.
    let k = room * (knee + 20.0).powi(2) / 20.0;
    let over = d - knee;
    full(knee) + room * over / (over + k)
}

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
    /// Crit damage, percent of a normal hit (200 = double).
    pub crit_mult_pct: i32,
    /// Charged-special damage, percent.
    pub special_pct: i32,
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
            crit_mult_pct: 200,
            special_pct: 100,
        }
    }

    /// Applies weapon-tree bonuses (damage, combo, reach, swing speed, knockback, crit damage,
    /// special power); see `logic::skills::effects`.
    pub fn with_bonuses(mut self, b: &crate::logic::kit::relic::Bonuses) -> Self {
        let w = &mut self.weapon;
        w.damage_pct = w.damage_pct * (100 + b.weapon_damage_pct.max(0)) / 100;
        w.combo = (i32::from(w.combo) + b.combo_extra.clamp(0, 2)).clamp(1, 6) as u8;
        w.reach *= 1.0 + b.reach_pct.clamp(0, 60) as f32 / 100.0;
        w.cooldown *= 1.0 - b.swing_speed_pct.clamp(0, 40) as f32 / 100.0;
        w.knockback *= 1.0 + b.knockback_pct.clamp(0, 100) as f32 / 100.0;
        self.attack_time = (w.cooldown * 0.76).clamp(0.16, 0.45);
        self.crit_mult_pct = 200 + b.crit_damage_pct.clamp(0, 150);
        self.special_pct = 100 + b.special_power_pct.clamp(0, 200);
        self
    }

    /// Damage of one hit.
    pub fn hit_damage(&self, crit: bool) -> i32 {
        let d = (self.attack * self.weapon.damage_pct / 100).max(1);
        if crit {
            (d * self.crit_mult_pct / 100).max(d + 1)
        } else {
            d
        }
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
        // (A focus's `combo` counts its lights: none of them finishes anything.)
        self.weapon.finisher_pct > 100 && self.weapon.combo > 1 && step + 1 == self.weapon.combo
    }

    /// Damage actually taken from a raw hit, after defence.
    pub fn damage_taken(&self, raw: i32) -> i32 {
        if raw <= 0 {
            return 0;
        }
        ((raw as f32 * (1.0 - mitigation(self.defence))).round() as i32).max(1)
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
    fn tree_bonuses_shape_the_weapon() {
        let s = base_stats();
        let plain = CombatProfile::new(&s, Some(WeaponClass::Hammer));
        let b = crate::logic::kit::relic::Bonuses {
            weapon_damage_pct: 50,
            combo_extra: 1,
            reach_pct: 10,
            swing_speed_pct: 10,
            crit_damage_pct: 50,
            special_power_pct: 40,
            ..Default::default()
        };
        let p = plain.with_bonuses(&b);
        assert!(p.hit_damage(false) > plain.hit_damage(false));
        assert_eq!(p.weapon.combo, 2);
        assert!(p.weapon.reach > plain.weapon.reach);
        assert!(p.weapon.cooldown < plain.weapon.cooldown);
        assert_eq!(p.hit_damage(true), p.hit_damage(false) * 5 / 2);
        assert_eq!(p.special_pct, 140);
    }

    #[test]
    fn weapon_classes_differ() {
        let s = base_stats();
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
        let s = base_stats();
        let mut seen = std::collections::BTreeSet::new();
        for c in WeaponClass::ALL {
            let p = c.params();
            assert!((1..=5).contains(&p.combo), "{c:?}");
            // (reach, speed, combo, knockback) differ for every class.
            let key = (
                (p.reach * 100.0) as i32,
                (p.cooldown * 100.0) as i32,
                p.combo,
                (p.knockback * 100.0) as i32,
            );
            assert!(seen.insert(key), "{c:?} feels like another class");
            let prof = CombatProfile::new(&s, Some(c));
            if c.is_magic() {
                // (Its `combo` is how many lights it keeps: every cast is worth the same.)
                for step in 0..p.combo {
                    assert!(!prof.is_finisher(step), "{c:?}");
                    assert_eq!(prof.combo_damage(false, step), prof.combo_damage(false, 0));
                }
            } else if p.combo > 1 {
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
            (Stat::Defence, 10),
        ]);
        let p = CombatProfile::new(&s, None);
        assert!((p.speed_mul - 1.6).abs() < 1e-4);
        assert!(p.dash_cooldown > 0.1);
        assert_eq!(p.crit_pct, 75);
        assert_eq!(p.damage_taken(9), 6);
        assert_eq!(p.damage_taken(1), 1);
        let naked = CombatProfile::new(&StatBlock::default(), None);
        assert_eq!(naked.damage_taken(4), 4);
    }

    /// Defence: as it always was while there is little of it, never a wall however much.
    #[test]
    fn defence_has_a_ceiling() {
        let taken = |def: i32, raw: i32| {
            CombatProfile::new(&StatBlock::of(&[(Stat::Defence, def)]), None).damage_taken(raw)
        };
        for d in 0..=DEFENCE_KNEE {
            assert_eq!(taken(d, 100), (100 * 20 + (20 + d) / 2) / (20 + d), "{d}");
        }
        // More is always better, each point is worth less than the last, no step at the knee.
        for d in 0..400 {
            let (a, b, c) = (mitigation(d), mitigation(d + 1), mitigation(d + 2));
            assert!(b > a && c - b <= b - a + 1e-6, "{d}: {a} {b} {c}");
        }
        assert!((mitigation(20) - 0.454).abs() < 0.01, "{}", mitigation(20));
        assert!(mitigation(100_000) <= MAX_MITIGATION);
        assert!(taken(100_000, 100) >= 40);
    }

    #[test]
    fn formatting() {
        assert_eq!(Stat::Attack.format_mod(5), "+5 Attack");
        assert_eq!(Stat::Crit.format_mod(3), "+3% Crit chance");
        assert_eq!(Stat::DashCooldown.format_mod(8), "-8% Dash cooldown");
    }
}
