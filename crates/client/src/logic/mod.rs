//! Engine-independent game logic. Nothing in here touches Godot, so it is unit-testable with a
//! plain `cargo test`.

pub mod account;
pub mod autotile;
pub mod balance;
#[cfg(test)]
mod balance_sim;
pub mod bounties;
pub mod character;
pub mod compendium;
pub mod cosmetics;
pub mod crafting;
pub mod econ;
pub mod enemy_ai;
pub mod interp;
pub mod inventory;
pub mod items;
pub mod level;
pub mod loot;
pub mod math;
pub mod movement;
pub mod options;
pub mod paperdoll;
pub mod pickups;
pub mod profiles;
pub mod sheet;
pub mod shop;
pub mod stats;
pub mod world;
pub mod zone;
