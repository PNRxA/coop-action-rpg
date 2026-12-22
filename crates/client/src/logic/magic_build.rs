//! What skills and relics make of a focus: `magic.json`'s numbers with the wielder's [`Bonuses`]
//! folded in ([`tuned`]), and the words for them (item tooltip, character sheet). The game casts
//! with the tuned numbers and the balance model judges the same ones.

use super::kit::relic::Bonuses;
use super::magic::{MagicDef, magic};
use super::stats::WeaponClass;

/// The family's numbers for a wielder with these bonuses; `None` for classes that aren't
/// focuses. Damage, cadence, how many lights and special power are
/// `CombatProfile::with_bonuses`, as for melee; `swing_speed_pct` and `reach_pct` act through
/// `magic::Tune`.
///
/// - `glow_cool_pct`: glow cools that much faster;
/// - `bright_pct`, `bright_early`: more damage while bright, bright sooner;
/// - `light_secs_pct`: knots and smoulders last longer; a wisp's lamp heats that much slower;
/// - `gutter_pct`: shorter darkness;
/// - `limn_pct` is read where a light is struck out (`game/magic.rs`): more glow drawn off.
pub fn tuned(class: WeaponClass, b: &Bonuses) -> Option<MagicDef> {
    let mut d = *magic(class)?;
    d.glow.cool *= 1.0 + b.glow_cool_pct as f32 / 100.0;
    d.glow.bright_pct += b.bright_pct;
    d.glow.bright_from -= b.bright_early as f32;
    d.glow.gutter_secs *= 1.0 - b.gutter_pct as f32 / 100.0;
    let longer = 1.0 + b.light_secs_pct as f32 / 100.0;
    d.focus.light_secs *= longer;
    d.focus.glow_per_sec /= longer;
    Some(d)
}

/// The numbers line of a focus's tooltip and the line on how it is played, in place of melee's
/// reach and swing speed.
pub fn describe(class: WeaponClass) -> Option<[String; 2]> {
    let d = magic(class)?;
    let p = class.params();
    let (lights, habit) = match class {
        WeaponClass::Wisplamp => (
            String::new(),
            "Hold and steer the wisp; let go in the gold to burst it",
        ),
        WeaponClass::Spindle => (
            format!("  Knots {}", p.combo),
            "Needles tie knots; hold, let go to pull them tight",
        ),
        _ => (
            format!("  Smoulders {}", p.combo),
            "Coals burn where they land; hold, let go to flare them",
        ),
    };
    let heat = if d.focus.glow > 0.0 {
        format!("Glow {:.0}", d.focus.glow)
    } else {
        format!("Glow {:.0}/s", d.focus.glow_per_sec)
    };
    let speed = if class == WeaponClass::Wisplamp {
        String::new()
    } else {
        format!("  Cast {:.2}s", p.cooldown)
    };
    Some([
        format!("Dmg {}%{lights}{speed}  {heat}", p.damage_pct),
        habit.to_owned(),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonuses_do_what_their_words_say() {
        let b = Bonuses {
            glow_cool_pct: 20,
            bright_pct: 5,
            bright_early: 10,
            light_secs_pct: 25,
            gutter_pct: 50,
            ..Default::default()
        };
        for c in WeaponClass::ALL {
            let (Some(base), Some(t)) = (magic(c), tuned(c, &b)) else {
                assert!(!c.is_magic() && tuned(c, &b).is_none());
                continue;
            };
            assert_eq!(tuned(c, &Bonuses::default()).unwrap(), *base, "{c:?}");
            assert!(t.glow.cool > base.glow.cool);
            assert_eq!(t.glow.bright_pct, base.glow.bright_pct + 5);
            assert_eq!(t.glow.bright_from, base.glow.bright_from - 10.0);
            assert_eq!(t.glow.gutter_secs, base.glow.gutter_secs * 0.5);
            assert!(t.focus.light_secs >= base.focus.light_secs);
            assert!(t.focus.glow_per_sec <= base.focus.glow_per_sec);
            assert!(describe(c).is_some());
        }
    }
}
