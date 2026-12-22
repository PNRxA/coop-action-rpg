//! What skills and relics make of a ranged family: `ranged.json`'s numbers with the wielder's
//! [`Bonuses`] folded in ([`tuned`]), and the words for them (item tooltip, character sheet).
//! The game shoots with the tuned numbers and the balance model judges the same ones.

use super::kit::relic::Bonuses;
use super::ranged::{RangedDef, ranged};
use super::stats::WeaponClass;

/// The family's flight, draw and refill numbers for a wielder with these bonuses; `None` for
/// melee classes. (Damage, cadence, quiver size and special power are
/// `CombatProfile::with_bonuses`, as for melee.)
///
/// - `swing_speed_pct`: shorter draw, refill and refill delay (and cadence, in the profile);
/// - `quiver_refill_pct`: shots come back that much faster on top;
/// - `reach_pct`: longer range (the falloff moves out with it); a lobbed stone is thrown harder;
/// - `sweet_spot_pct`: points added to the family's own habit: bow `fleet_pct`, arbalest
///   `sweet_pct`, sling `bounce_damage_pct`;
/// - `bounce_extra`: more bounces.
pub fn tuned(class: WeaponClass, b: &Bonuses) -> Option<RangedDef> {
    let mut d = ranged(class)?.clone();
    let quick = 1.0 - b.swing_speed_pct.clamp(0, 40) as f32 / 100.0;
    d.draw_secs *= quick;
    d.refill_delay *= quick;
    d.refill_secs *= quick / (1.0 + b.quiver_refill_pct.clamp(0, 60) as f32 / 100.0);
    let reach = 1.0 + b.reach_pct.clamp(0, 60) as f32 / 100.0;
    d.range *= reach;
    d.far *= reach;
    let sweet = b.sweet_spot_pct.clamp(0, 60);
    match class {
        WeaponClass::Bow => d.fleet_pct += sweet,
        WeaponClass::Arbalest => d.sweet_pct += sweet,
        _ => {
            d.bounce_damage_pct += sweet;
            // A thrown stone's distance goes with the square of its speed.
            d.speed = d.speed.map(|v| v * reach.sqrt());
        }
    }
    if d.bounces > 0 {
        d.bounces += b.bounce_extra.clamp(0, 3) as u8;
    }
    Some(d)
}

/// The numbers line of a ranged weapon's tooltip and the line on what the family likes, in
/// place of melee's reach and swing speed.
pub fn describe(class: WeaponClass) -> Option<[String; 2]> {
    let d = ranged(class)?;
    let p = class.params();
    let (shots, habit) = match class {
        WeaponClass::Bow => (
            "Quiver",
            format!("In the air or after a dash: +{}% damage", d.fleet_pct),
        ),
        WeaponClass::Arbalest => (
            "Rack",
            format!("Far targets: +{}% damage", d.sweet_pct - 100),
        ),
        _ => (
            "Pouch",
            format!("Each bounce: +{}% damage", d.bounce_damage_pct),
        ),
    };
    Some([
        format!(
            "Dmg {}%  {shots} {}  Shot {:.2}s  Knock {:.0}%",
            p.damage_pct,
            p.combo,
            p.cooldown,
            p.knockback * 100.0
        ),
        habit,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonuses_do_what_their_words_say() {
        let b = Bonuses {
            swing_speed_pct: 10,
            quiver_refill_pct: 20,
            reach_pct: 20,
            sweet_spot_pct: 15,
            bounce_extra: 1,
            ..Default::default()
        };
        for c in WeaponClass::ALL {
            let (Some(base), Some(t)) = (ranged(c), tuned(c, &b)) else {
                assert!(!c.is_ranged());
                assert!(tuned(c, &b).is_none());
                continue;
            };
            assert_eq!(tuned(c, &Bonuses::default()).unwrap(), *base, "{c:?}");
            assert!(t.draw_secs < base.draw_secs && t.range > base.range);
            assert!((t.refill_secs - base.refill_secs * 0.75).abs() < 1e-4);
            let gain = (t.fleet_pct - base.fleet_pct)
                + (t.sweet_pct - base.sweet_pct)
                + (t.bounce_damage_pct - base.bounce_damage_pct);
            assert_eq!(gain, 15, "{c:?}: one sweet spot each");
            assert_eq!(
                t.bounces,
                base.bounces + u8::from(c == WeaponClass::Sling),
                "only stones skip"
            );
        }
    }
}
