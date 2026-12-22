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
