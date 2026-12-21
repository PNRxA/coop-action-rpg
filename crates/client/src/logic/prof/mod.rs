//! Gathering and production professions (engine-free, unit-tested).
//!
//! Gathering skills (Delving, Foraging, Angling, Scrounging) work resource nodes placed in zone
//! files with a short skill check each; production skills (Hearthcraft, Stillwork and the
//! forge's Anvilwork) turn the materials into meals, tonics, coatings, bombs, dyes, bars, gear
//! and relics at stations. See `docs/PROFESSIONS.md`.
//!
//! - [`data`]: the catalogue (`godot/data/professions.json`, compiled-in fallback), item defs
//! - [`minigame`]: the skill checks (strike / cut / reel / pry, the crafting focus hit) + bots
//! - [`nodes`]: per-player node state (respawn, rich roll), harvest rolls and XP, the save part
//! - [`buffs`]: meal / feast / coating timers and their effect on the combat profile
//! - [`bonus`]: per-skill tree effects (yield, windows, rare finds...)
//! - [`craft`]: batch crafting, fine results, recipe discovery
//! - [`find`]: "where to find" tooltip hints

pub mod bonus;
pub mod buffs;
pub mod craft;
pub mod data;
pub mod find;
#[cfg(test)]
mod lint;
pub mod minigame;
pub mod nodes;

pub use data::{prof, prof_item_def};
pub use nodes::ProfSave;
