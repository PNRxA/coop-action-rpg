//! NPCs, dialogue and quests (engine-free, unit-tested).
//!
//! - [`data`]: the catalogue (`godot/data/{npcs,dialogue,quests}.json`, compiled-in fallback;
//!   quest XP rates in `skills.json` `quest_xp`)
//! - [`state`]: the per-character save and the quest engine (events, state objectives,
//!   steps, chains, the first-session bootstrap for new and returning characters)
//! - [`dialogue`]: running a dialogue (lines, conditional text, choices, effects)
//! - [`places`]: where a quest sends the player (world map, companions)
//! - [`text`]: objective / reward text for the log and the tracker
//!
//! Formats and how to add an NPC or a quest: `docs/QUESTS.md`.

pub mod data;
pub mod dialogue;
pub mod places;
pub mod state;
pub mod text;

#[cfg(test)]
mod tests;

pub use data::{QuestCatalog, quests};
pub use state::{Note, QuestEvent, QuestSave, QuestWorld};
