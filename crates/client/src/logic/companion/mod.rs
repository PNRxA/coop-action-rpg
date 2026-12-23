//! Companions (docs/COMPANIONS.md): small creatures that keep a player company. Engine-free.
//!
//! - [`follow`]: how one moves: trails its owner, keeps back in a fight, runs small errands,
//!   sleeps, cheers.
//! - [`bond`]: how well one knows you: the levels, what each brings, and the record the account
//!   keeps of every companion (name, colour, accessory).
//! - [`perk`]: the one small thing each does for its owner. Never damage, never healing.
//! - [`view`]: what the menus say about one.
//!
//! Who there is, where they come from and what they may wear is the catalogue's
//! (`cosmetic_catalog`, written by `tools/artgen/companions_data.py`).

pub mod bond;
pub mod follow;
pub mod perk;
pub mod view;

pub use bond::{Bond, Deed};
pub use follow::{Follow, Mood, Row};
pub use perk::Perk;

/// Longest an Up press may last and still be a petting.
pub const TAP_SECS: f32 = 0.25;

/// Tells a tap of Up (pet the companion) from Up held to aim or to slash upwards: nothing happens
/// on the press, only when it is let go soon and no weapon was touched meanwhile.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tap(Option<f32>);

impl Tap {
    /// One tick. `pressed`: Up went down with the companion as its target; `held`: it still is;
    /// `weapon`: attack or aim is down, or a shot or swing is under way. `longest`: how long a tap
    /// may last ([`TAP_SECS`] times the player's timing option). True once per tap.
    pub fn tick(&mut self, pressed: bool, held: bool, weapon: bool, longest: f32, dt: f32) -> bool {
        if weapon {
            self.0 = None;
            return false;
        }
        if pressed {
            self.0 = Some(0.0);
        }
        let Some(t) = self.0 else { return false };
        let t = t + dt;
        self.0 = (held && t <= longest).then_some(t);
        !held && t <= longest + dt
    }
}

/// What a companion does that other players can't tell from its owner (`GameEvent::Companion`).
/// The numbers go on the wire: append only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Act {
    /// Its owner petted it.
    Petted = 1,
    /// Its owner called it over.
    Called = 2,
    /// Something good happened to its owner (a new companion, a bond level).
    Cheer = 3,
}

impl Act {
    pub fn from_wire(n: u8) -> Option<Self> {
        [Act::Petted, Act::Called, Act::Cheer]
            .into_iter()
            .find(|a| *a as u8 == n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_tap_of_up_pets() {
        const DT: f32 = 1.0 / 60.0;
        // (held for so many ticks, the weapon touched at that tick) -> pettings
        let within = |hold: usize, weapon: Option<usize>, longest: f32| {
            let mut tap = Tap::default();
            (0..60)
                .filter(|i| tap.tick(*i == 0, *i < hold, weapon == Some(*i), longest, DT))
                .count()
        };
        let run = |hold, weapon| within(hold, weapon, TAP_SECS);
        assert_eq!(run(5, None), 1, "a tap");
        assert_eq!(run(1, None), 1, "a quick one");
        assert_eq!(run(40, None), 0, "held: aiming up");
        assert_eq!(
            within(40, None, TAP_SECS * 3.0),
            1,
            "a slow tap, if asked for"
        );
        assert_eq!(run(5, Some(0)), 0, "with the attack: a slash upwards");
        assert_eq!(run(5, Some(3)), 0, "the attack a moment later");
        let mut idle = Tap::default();
        assert!(!idle.tick(false, false, false, TAP_SECS, DT));
    }
}
