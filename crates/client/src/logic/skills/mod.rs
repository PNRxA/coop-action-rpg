//! Use-based skills: everything the player does trains a skill (each weapon class, running,
//! acrobatics, toughness, abilities, healing, the forge, scavenging, trading, exploring,
//! fighting together). Every skill levels 1..50 on its own XP and has its own small tree of
//! passive and unlock nodes, bought with that skill's points. Two derived numbers stand in where
//! one level is still needed: Total level (the sum) and Combat level (weapon/toughness/kindle).
//!
//! - [`data`]: the catalogue (`godot/data/skills.json`, compiled-in fallback)
//! - [`progress`]: the saved part (XP, bought ranks) and the tree rules
//! - [`effects`]: bought nodes -> the shared bonus aggregate; effect text and icons
//! - [`xp`]: XP sources, caps, diminishing returns, the kill-XP split
//! - [`migrate`]: pre-skills saves -> skills

pub mod data;
pub mod effects;
pub mod migrate;
pub mod progress;
pub mod xp;

pub use data::skills;
pub use progress::{BuyError, LevelUp, SkillSave};
