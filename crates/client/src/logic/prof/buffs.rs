//! Timed buffs from consumables: one meal (or camp-fire feast) and one weapon coating at a time.
//! Attack bonuses from consumables don't stack with each other (the strongest applies, the
//! Ember Elixir / Wrath Tincture included), which keeps buffed fights in the tuned range.

use super::data::{BuffEffects, ConsumableDef, ConsumableKind, prof};
use crate::logic::items::DefId;
use crate::logic::stats::CombatProfile;

/// Seconds between regen ticks of a meal.
pub const REGEN_EVERY: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MealBuff {
    pub id: DefId,
    pub effects: BuffEffects,
    pub left: f32,
    /// Came from someone else's camp-fire feast.
    pub shared: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coating {
    pub id: DefId,
    pub status: u8,
    pub chance: u32,
    pub left: f32,
    /// Strength of a fine coating, percent.
    pub power_pct: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActiveBuffs {
    pub meal: Option<MealBuff>,
    pub coating: Option<Coating>,
    regen_t: f32,
}

/// Duration and effects of consumable `c` made fine (`fine`), with the maker's tree bonuses.
pub fn potency(c: &ConsumableDef, fine: bool, power_pct: i32, secs_pct: i32) -> (BuffEffects, f32) {
    let fine_pct = if fine { 20 } else { 0 };
    let effects = c.effects.scaled(power_pct + fine_pct);
    let secs = c.secs * (100 + secs_pct.clamp(0, 100) + fine_pct) as f32 / 100.0;
    (effects, secs)
}

impl ActiveBuffs {
    /// Eats a meal (replaces the current one).
    pub fn eat(&mut self, id: DefId, effects: BuffEffects, secs: f32, shared: bool) {
        self.meal = Some(MealBuff {
            id,
            effects,
            left: secs,
            shared,
        });
        self.regen_t = 0.0;
    }

    pub fn coat(&mut self, c: Coating) {
        self.coating = Some(c);
    }

    /// Advances timers; returns the Max HP percent to heal this tick (meal regen).
    pub fn tick(&mut self, dt: f32) -> i32 {
        let mut heal = 0;
        if let Some(m) = &mut self.meal {
            m.left -= dt;
            if m.effects.regen_pct > 0 {
                self.regen_t += dt;
                if self.regen_t >= REGEN_EVERY {
                    self.regen_t -= REGEN_EVERY;
                    heal = m.effects.regen_pct;
                }
            }
            if m.left <= 0.0 {
                self.meal = None;
            }
        }
        if let Some(c) = &mut self.coating {
            c.left -= dt;
            if c.left <= 0.0 {
                self.coating = None;
            }
        }
        heal
    }

    pub fn effects(&self) -> BuffEffects {
        self.meal.map(|m| m.effects).unwrap_or_default()
    }

    /// Attack bonus of the meal (combined with other consumable Attack buffs by taking the
    /// highest, see [`attack_pct`]).
    pub fn meal_attack_pct(&self) -> i32 {
        self.effects().attack_pct
    }

    /// The combat profile with the meal's Max HP / Defence / speed / crit.
    pub fn apply(&self, mut p: CombatProfile) -> CombatProfile {
        let e = self.effects();
        p.max_hp = (p.max_hp * (100 + e.max_hp_pct.clamp(0, 50)) / 100).max(1);
        p.defence = p.defence * (100 + e.defence_pct.clamp(0, 50)) / 100;
        p.speed_mul *= (100 + e.speed_pct.clamp(0, 20)) as f32 / 100.0;
        p.crit_pct = (p.crit_pct as i32 + e.crit_pct.clamp(0, 20)).clamp(0, 75) as u32;
        p
    }

    /// Hazard / heat damage after the meal's ward.
    pub fn warded(&self, damage: i32) -> i32 {
        damage * (100 - self.effects().ward_pct.clamp(0, 80)) / 100
    }

    pub fn gather_xp_pct(&self) -> i32 {
        self.effects().gather_xp_pct
    }

    /// HUD lines: (icon key, seconds left).
    pub fn hud(&self) -> Vec<(String, f32)> {
        let p = prof();
        let mut v = Vec::new();
        if let Some(m) = &self.meal
            && let Some(c) = p.consumable(m.id)
        {
            v.push((c.icon.clone(), m.left));
        }
        if let Some(c) = &self.coating
            && let Some(d) = p.consumable(c.id)
        {
            v.push((d.icon.clone(), c.left));
        }
        v
    }
}

/// Consumable Attack buffs don't stack: the strongest applies.
pub fn attack_pct(fury_pct: i32, meal_pct: i32) -> i32 {
    fury_pct.max(meal_pct).max(0)
}

/// How far the pins of a bomb fly, and how many of them one foe can catch.
pub const PIN_REACH: f32 = 130.0;
pub const PINS_EACH: u32 = 3;

/// Who a bomb's `pins` find (index into `foes`, distances from the burst; and how many pins): one
/// each, nearest first, then round again. What nobody is near enough for is lost.
pub fn pins_fly(pins: u32, foes: &[f32]) -> Vec<(usize, u32)> {
    let mut near: Vec<usize> = (0..foes.len()).filter(|i| foes[*i] <= PIN_REACH).collect();
    near.sort_by(|a, b| foes[*a].total_cmp(&foes[*b]));
    let n = near.len() as u32;
    near.into_iter()
        .zip(0u32..)
        .map(|(i, k)| (i, (pins / n + u32::from(k < pins % n)).min(PINS_EACH)))
        .filter(|(_, got)| *got > 0)
        .collect()
}

/// The kinds that go through `PotionEffect::Prof` when used from the bag.
pub fn is_usable(kind: ConsumableKind) -> bool {
    matches!(
        kind,
        ConsumableKind::Meal
            | ConsumableKind::Coating
            | ConsumableKind::Bomb
            | ConsumableKind::Note
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::stats::{StatBlock, WeaponClass};

    #[test]
    fn meals_tick_regen_and_expire() {
        let mut b = ActiveBuffs::default();
        let e = BuffEffects {
            max_hp_pct: 10,
            regen_pct: 2,
            ..Default::default()
        };
        b.eat(1202, e, 7.0, false);
        let mut healed = 0;
        for _ in 0..(8 * 60) {
            healed += b.tick(1.0 / 60.0);
        }
        assert_eq!(healed, 4, "two regen ticks in 7 s");
        assert!(b.meal.is_none(), "expired");
    }

    #[test]
    fn pins_go_round() {
        assert_eq!(pins_fly(8, &[]), []);
        assert_eq!(pins_fly(8, &[PIN_REACH + 1.0]), []);
        assert_eq!(
            pins_fly(8, &[20.0]),
            [(0, PINS_EACH)],
            "one foe, a few pins"
        );
        assert_eq!(
            pins_fly(8, &[90.0, 500.0, 10.0, 60.0]),
            [(2, 3), (3, 3), (0, 2)]
        );
        let crowd: Vec<f32> = (0..12).map(|i| i as f32).collect();
        let hit = pins_fly(8, &crowd);
        assert_eq!(hit.len(), 8);
        assert!(hit.iter().all(|(i, n)| *i < 8 && *n == 1));
    }

    #[test]
    fn apply_and_caps() {
        let mut b = ActiveBuffs::default();
        b.eat(
            1201,
            BuffEffects {
                max_hp_pct: 200,
                crit_pct: 5,
                ward_pct: 99,
                ..Default::default()
            },
            60.0,
            false,
        );
        let base = CombatProfile::new(&StatBlock::default(), Some(WeaponClass::ShortBlade));
        let p = b.apply(base);
        assert_eq!(p.max_hp, base.max_hp * 150 / 100, "Max HP capped at +50%");
        assert_eq!(p.crit_pct, base.crit_pct + 5);
        assert_eq!(b.warded(100), 20, "ward capped at 80%");
        assert_eq!(attack_pct(50, 10), 50);
        assert_eq!(attack_pct(0, 8), 8);
    }

    #[test]
    fn potency_scales() {
        let c = prof().consumable(1203).unwrap();
        let (e0, s0) = potency(c, false, 0, 0);
        let (e1, s1) = potency(c, true, 10, 20);
        assert!(e1.attack_pct >= e0.attack_pct && s1 > s0);
    }
}
