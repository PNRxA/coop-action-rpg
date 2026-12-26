//! Darker worlds (docs/DUSK.md): how dark the world we are in is, and what that means for its foes.
//!
//! The world's founder sets it, the server keeps it (`Welcome::dusk`) and tells everyone
//! (`ServerMsg::Dusk`); a world of one's own has it in the character's save. Everything here follows from
//! that one number, so all clients in a zone agree without another message. Trials, dives and lodgings
//! don't know it.

use std::sync::atomic::{AtomicU8, Ordering};

pub use coop_sim::dusk::*;

use super::character::Character;
use super::stats::MAX_LEVEL;

/// The step of the world this client is in (set by the session: one at a time).
static NOW: AtomicU8 = AtomicU8::new(0);

pub fn set(step: u8) {
    NOW.store(step.min(DARKEST), Ordering::Relaxed);
}

pub fn now() -> u8 {
    NOW.load(Ordering::Relaxed)
}

/// The level of `zone`'s foes in the world as dark as it is now.
pub fn foe_level(zone: &str) -> u16 {
    foe_level_at(zone, now())
}

/// The level of what they leave behind ([`loot_level_at`]).
pub fn loot_level(zone: &str) -> u16 {
    loot_level_at(zone, now())
}

/// How somebody compares with a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strength {
    pub combat: u16,
    /// Mean item level over the six slots, an empty one counting nothing.
    pub gear: u16,
}

impl Strength {
    pub fn of(c: &Character) -> Self {
        let sum: u32 = c.equipment.values().map(|it| u32::from(it.ilvl)).sum();
        Self {
            combat: c.combat_level(),
            gear: (sum / 6) as u16,
        }
    }

    pub fn ready(self, n: u8) -> bool {
        let s = step(n);
        n == 0 || self.combat >= s.combat.min(MAX_LEVEL) && self.gear >= s.gear
    }

    /// The darkest world they are ready for.
    pub fn most(self) -> u8 {
        (0..=DARKEST)
            .rev()
            .find(|n| self.ready(*n))
            .unwrap_or_default()
    }
}

/// What somebody who isn't ready for a world is told before they enter.
pub fn warning(n: u8, who: Strength) -> String {
    let s = step(n);
    format!(
        "This world is dark now: {}. Its foes are of level {} and up; you are Combat {}, in gear of level {}. \
         You lose nothing if you fall there. Join once more to go in all the same.",
        s.name, s.floor, who.combat, who.gear
    )
}

/// What a step changes, a line each, for whoever sets it.
pub fn says(n: u8) -> Vec<String> {
    let s = step(n);
    if n == 0 {
        return vec!["The world as it always was.".to_owned()];
    }
    vec![
        format!(
            "Foes of level {} and up, tougher than their level ({}% more health, {}% more harm). Combat {} \
             and gear of level {} are advised.",
            s.floor,
            ((s.hp - 1.0) * 100.0).round(),
            ((s.harm - 1.0) * 100.0).round(),
            s.combat,
            s.gear
        ),
        "More elites, two new kinds among them: Smouldering ones leave fire, Warding ones cover the foes \
         round them."
            .to_owned(),
        "Foes from elsewhere among the usual ones, and the dark itself falls in every boss's arena."
            .to_owned(),
        format!(
            "Named gear {} times as often. Bosses may bring what is only found from {} on.",
            f64::from(s.luck) / 100.0,
            s.name
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_not_ready_is_told() {
        let new = Character::new("A");
        let s = Strength::of(&new);
        assert!(s.ready(0) && !s.ready(1) && s.most() == 0);
        let w = warning(2, s);
        assert!(w.contains("Nightfall") && w.contains("lose nothing"), "{w}");
        let full = Strength {
            combat: MAX_LEVEL,
            gear: 58,
        };
        assert_eq!(full.most(), 2);
        assert_eq!(
            Strength { gear: 68, ..full }.most(),
            3,
            "a fully forged set opens all"
        );
        assert!(says(3).len() == 4 && says(0).len() == 1);
    }
}
