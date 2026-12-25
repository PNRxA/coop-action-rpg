//! What a blow is worth in a duel: a share of a whole light, by the weapon's class and the kind of
//! blow. Damage, crits, skill trees and Defence have no say in it. The numbers come from playing all
//! pairs of classes against each other (`sim.rs`; the table is in docs/DUELS.md).

use super::PER_HIT;
use crate::logic::stats::{CombatProfile, WeaponClass};

/// The heaviest blow there is.
pub const MOST: u16 = 250;
/// How far gear can shift a blow when it counts.
pub const RATIO_MIN: f32 = 0.6;
pub const RATIO_MAX: f32 = 1.7;
/// What a small blow's weight takes of a light counted in hits: six or seven bites of burning
/// ground make one.
pub const SMALL_TO_HIT: f32 = 1.5;
/// What the hardest blow takes there: two flames.
pub const HARDEST_HIT: u16 = 2 * PER_HIT;

/// Kinds of blows (`DuelMsg::Blow::kind`). Append only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Swing = 0,
    Heavy = 1,
    /// A slash straight down that bounces off.
    Down = 2,
    /// What a heavy swing throws or stirs up besides the blade.
    Special = 3,
    Shot = 4,
    /// The full draw's special.
    FullShot = 5,
    /// A splinter of a stone.
    Shard = 6,
    Cast = 7,
    /// Everything lit goes up at once.
    Burst = 8,
    /// A bite of burning ground.
    Ground = 9,
    Ability = 10,
    /// One beat of something that lies about (spores, a whirl of wind).
    Beat = 11,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Swing,
        Kind::Heavy,
        Kind::Down,
        Kind::Special,
        Kind::Shot,
        Kind::FullShot,
        Kind::Shard,
        Kind::Cast,
        Kind::Burst,
        Kind::Ground,
        Kind::Ability,
        Kind::Beat,
    ];

    pub fn num(self) -> u8 {
        self as u8
    }

    pub fn from_num(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n)).copied()
    }

    /// Too little to shake anybody: no knock-back, no moment of safety after it, and no slash turns
    /// it aside.
    pub fn small(self) -> bool {
        matches!(self, Kind::Shard | Kind::Ground | Kind::Beat)
    }

    /// The attacker's own arm feels it when it is turned aside.
    pub fn by_hand(self) -> bool {
        matches!(self, Kind::Swing | Kind::Heavy | Kind::Down)
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Swing => "swing",
            Kind::Heavy => "heavy",
            Kind::Down => "down-slash",
            Kind::Special => "special",
            Kind::Shot => "shot",
            Kind::FullShot => "full shot",
            Kind::Shard => "splinter",
            Kind::Cast => "cast",
            Kind::Burst => "burst",
            Kind::Ground => "burning ground",
            Kind::Ability => "ability",
            Kind::Beat => "beat",
        }
    }
}

/// An ordinary blow and the charged or fully drawn one, of 1000. (Reach and speed land more of them,
/// so they weigh less; what takes long to draw weighs more.)
pub const fn table(class: WeaponClass) -> (u16, u16) {
    match class {
        WeaponClass::ShortBlade => (40, 65),
        WeaponClass::LongBlade => (34, 55),
        WeaponClass::Hammer => (74, 112),
        WeaponClass::Spear => (29, 47),
        WeaponClass::Dagger => (53, 86),
        WeaponClass::Axe => (50, 79),
        WeaponClass::Staff => (35, 58),
        WeaponClass::Scythe => (28, 45),
        WeaponClass::Bow => (32, 51),
        WeaponClass::Arbalest => (124, 178),
        WeaponClass::Sling => (86, 128),
        WeaponClass::Wisplamp => (50, 124),
        WeaponClass::Spindle => (32, 54),
        WeaponClass::Censer => (28, 53),
    }
}

/// Bare hands.
const UNARMED: (u16, u16) = (42, 68);

/// The weight of a weapon's blow. `share`: how well it was done (draw, distance, bounces, a bright
/// focus), 1 = as usual.
pub fn blow(class: Option<WeaponClass>, kind: Kind, share: f32) -> u16 {
    let (light, heavy) = class.map_or(UNARMED, table);
    let base = match kind {
        Kind::Heavy | Kind::FullShot | Kind::Burst => heavy,
        // (The blade itself is worth more than what flies off it.)
        Kind::Special => heavy * 3 / 4,
        Kind::Shard => light / 4,
        Kind::Ground => light * 3 / 10,
        _ => light,
    };
    let share = if share.is_finite() { share } else { 1.0 };
    ((f32::from(base) * share.clamp(0.4, 1.5)).round() as u16).clamp(1, MOST)
}

/// Half flames an ordinary blow takes in a duel to hits: a hit is worth more where hits are harder to
/// land (`sim.rs`). A charged one, a full draw or an ability always takes two flames.
pub const fn halves(class: Option<WeaponClass>) -> u16 {
    match class {
        Some(
            WeaponClass::LongBlade
            | WeaponClass::Spear
            | WeaponClass::Staff
            | WeaponClass::Scythe
            | WeaponClass::Censer,
        ) => 2,
        Some(
            WeaponClass::ShortBlade
            | WeaponClass::Axe
            | WeaponClass::Bow
            | WeaponClass::Wisplamp
            | WeaponClass::Spindle,
        )
        | None => 3,
        Some(
            WeaponClass::Hammer | WeaponClass::Dagger | WeaponClass::Arbalest | WeaponClass::Sling,
        ) => 4,
    }
}

/// The weight of a blow in a duel to hits (not of a small one: that keeps its own).
pub fn hit(class: Option<WeaponClass>, kind: Kind) -> u16 {
    let halves = match kind {
        Kind::Heavy | Kind::FullShot | Kind::Burst | Kind::Ability => 4,
        _ => halves(class),
    };
    (halves * super::FULL).div_ceil(2 * super::HITS)
}

/// How far a blow throws somebody back, 1 = as any hit in the game. (A quick shot hardly does: who is
/// shot at must be able to come closer.)
pub fn knock(class: Option<WeaponClass>, kind: Kind) -> f32 {
    let own = 0.2 + 0.7 * class.map_or(1.0, |c| c.params().knockback);
    let k = match kind {
        Kind::Shot | Kind::Cast => own * 0.7,
        Kind::Heavy | Kind::FullShot | Kind::Burst => own * 1.35,
        Kind::Ability | Kind::Special => 1.0,
        _ => own,
    };
    k.clamp(0.4, 1.7)
}

/// The weight of an ability of `power` (percent of Attack, `abilities.json`). `beats`: it lies there
/// and strikes again and again.
pub fn ability(power: i32, beats: bool) -> u16 {
    let p = power.clamp(0, 300) as f32;
    let w = if beats { p * 0.45 } else { 26.0 + p * 0.28 };
    (w.round() as u16).clamp(1, 120)
}

/// How strong a character is with what they wear: what they deal, times what they stand.
pub fn might(p: &CombatProfile) -> u32 {
    let crit = f64::from(p.crit_pct) / 100.0 * (f64::from(p.crit_mult_pct) / 100.0 - 1.0);
    // (Per blow of the plain weapon, so that a class is no stronger for hitting harder.)
    let deals = f64::from(p.attack) * (1.0 + crit);
    let stands =
        f64::from(p.max_hp) / f64::from(1.0 - crate::logic::stats::mitigation(p.defence)).max(0.1);
    (deals * stands).clamp(1.0, f64::from(u32::MAX)) as u32
}

/// How much a blow of somebody `theirs` strong is worth against somebody `ours` strong: the fourth
/// root, so that four times the attack and four times the health make a blow worth twice as much and
/// no more.
pub fn soft_ratio(theirs: u32, ours: u32) -> f32 {
    let r = f64::from(theirs.max(1)) / f64::from(ours.max(1));
    (r.powf(0.25) as f32).clamp(RATIO_MIN, RATIO_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_keep_their_numbers() {
        for (i, k) in Kind::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(k.num()), i);
            assert_eq!(Kind::from_num(k.num()), Some(k));
        }
        assert_eq!(Kind::from_num(12), None);
    }

    #[test]
    fn a_blow_is_never_more_than_a_quarter_of_a_light() {
        for c in WeaponClass::ALL.into_iter().map(Some).chain([None]) {
            for k in Kind::ALL {
                for share in [0.0, 0.5, 1.0, 9.0, f32::NAN] {
                    let w = blow(c, k, share);
                    assert!((1..=MOST).contains(&w), "{c:?} {k:?} {share}: {w}");
                }
            }
            assert!(blow(c, Kind::Heavy, 1.0) > blow(c, Kind::Swing, 1.0));
        }
        assert!(ability(9999, false) <= MOST);
        assert!(ability(20, true) < ability(120, false));
    }

    #[test]
    fn gear_shifts_a_blow_softly() {
        assert_eq!(soft_ratio(500, 500), 1.0);
        assert!((soft_ratio(1600, 100) - 1.7).abs() < 1e-3, "capped");
        assert!((soft_ratio(400, 100) * soft_ratio(100, 400) - 1.0).abs() < 1e-3);
        assert_eq!(soft_ratio(0, u32::MAX), RATIO_MIN);
    }
}
