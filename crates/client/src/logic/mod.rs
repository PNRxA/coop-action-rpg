//! Engine-independent game logic. Nothing in here touches Godot, so it is unit-testable with a
//! plain `cargo test`.

pub mod account;
pub mod audio;
pub mod autotile;
pub mod balance;
pub mod balance_model;
#[cfg(test)]
mod balance_sim;
#[cfg(test)]
mod barriers;
pub mod bindings;
pub mod bounties;
pub mod captions;
pub mod character;
pub mod companion;
pub mod compendium;
pub mod compose;
pub mod coop;
pub mod cosmetic_catalog;
pub mod cosmetics;
pub mod crafting;
pub mod custody;
pub mod detail;
pub mod dev;
pub mod display;
pub mod econ;
pub mod enemy_ai;
pub mod exploits;
pub mod feel;
pub mod first_look;
pub mod gift;
pub mod hints;
pub mod identity;
pub mod input_script;
pub mod interact;
pub mod interp;
pub mod inventory;
pub mod items;
pub mod kit;
pub mod level;
pub mod lodging;
pub mod loot;
pub mod market;
pub mod math;
pub mod mini_gear;
#[cfg(test)]
mod mini_places;
pub mod minis;
pub mod monkey;
pub mod movement;
pub mod music;
pub mod nameplates;
pub mod options;
pub mod outfit;
pub mod paperdoll;
pub mod party;
pub mod perf;
pub mod pickups;
pub mod pilot;
pub mod prefs;
pub mod prof;
pub mod profiles;
pub mod projectile;
pub mod quests;
pub mod ranged;
pub mod ranged_build;
pub mod reach;
pub mod rest;
#[cfg(test)]
mod rest_walk;
pub mod savefile;
pub mod sheet;
pub mod shop;
pub mod skills;
pub mod social;
#[cfg(test)]
mod soft_light;
pub mod sounding;
pub mod stats;
pub mod stuck;
pub mod telegraph_look;
pub mod text_lint;
pub mod tide;
pub mod trade;
pub mod trials;
pub mod tuning;
pub mod vfx;
#[cfg(test)]
mod way_out;
pub mod weight;
pub mod wind;
pub mod world;
pub mod world_events;
pub mod world_page;
pub mod zone;
