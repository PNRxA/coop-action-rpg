//! Engine-independent game logic. Nothing in here touches Godot, so it is unit-testable with a
//! plain `cargo test`.

pub mod account;
pub mod audio;
pub mod autotile;
pub mod balance;
#[cfg(test)]
mod balance_sim;
pub mod bindings;
pub mod bounties;
pub mod character;
pub mod compendium;
pub mod coop;
pub mod cosmetics;
pub mod crafting;
pub mod detail;
pub mod econ;
pub mod enemy_ai;
pub mod feel;
pub mod input_script;
pub mod interact;
pub mod interp;
pub mod inventory;
pub mod items;
pub mod kit;
pub mod level;
pub mod loot;
pub mod math;
pub mod movement;
pub mod options;
pub mod paperdoll;
pub mod pickups;
pub mod prefs;
pub mod prof;
pub mod profiles;
pub mod projectile;
pub mod quests;
pub mod reach;
pub mod savefile;
pub mod sheet;
pub mod shop;
pub mod skills;
pub mod social;
pub mod stats;
pub mod tuning;
pub mod vfx;
pub mod world;
pub mod zone;
