//! Engine-independent game logic. Nothing in here touches Godot, so it is unit-testable with a
//! plain `cargo test`.

// What a zone's simulation needs has its own crate (`crates/sim`); its paths here stay.
pub use coop_sim::{
    autotile, body, daylight, enemy_ai, foe, level, math, projectile, rest, sheet, sounding,
    terrain, tide, trials, tuning, weight, wind, world, world_events, zone,
};

pub mod access;
pub mod account;
pub mod afterlight;
pub mod aim;
pub mod answer;
pub mod assist;
pub mod atmosphere;
pub mod audio;
pub mod balance;
pub mod balance_model;
#[cfg(test)]
mod balance_sim;
pub mod banners;
#[cfg(test)]
mod barriers;
pub mod bestiary;
pub mod bindings;
pub mod bounties;
pub mod captions;
pub mod challenges;
pub mod character;
pub mod charts;
pub mod companion;
pub mod compendium;
pub mod compose;
pub mod contrast;
pub mod coop;
pub mod cosmetic_catalog;
pub mod cosmetics;
pub mod crafting;
pub mod custody;
pub mod deeds;
pub mod detail;
pub mod dev;
pub mod display;
pub mod duel;
pub mod dusk;
pub mod econ;
pub mod exploits;
pub mod feel;
pub mod first_look;
pub mod flash;
#[cfg(test)]
mod foes_dodged;
pub mod giant;
pub mod gift;
pub mod hands;
pub mod haul;
pub mod hints;
pub mod identity;
pub mod inbound;
pub mod input_script;
pub mod interact;
pub mod interp;
pub mod inventory;
pub mod items;
pub mod kit;
pub mod lamps;
pub mod ledger;
pub mod lend;
pub mod lodging;
pub mod loot;
pub mod magic;
pub mod magic_build;
pub mod marker;
pub mod market;
pub mod mini_gear;
#[cfg(test)]
mod mini_places;
pub mod minis;
pub mod monkey;
pub mod movement;
pub mod moves;
pub mod music;
pub mod named;
pub mod nameplates;
pub mod online;
pub mod online_page;
pub mod options;
pub mod osk;
pub mod outfit;
pub mod own_hits;
pub mod paperdoll;
pub mod party;
pub mod perf;
pub mod photo;
pub mod pickups;
pub mod pilot;
pub mod pins;
pub mod plausible;
pub mod prefs;
pub mod prof;
pub mod profiles;
pub mod quests;
pub mod ranged;
pub mod ranged_build;
pub mod reach;
#[cfg(test)]
mod rest_walk;
pub mod rules;
pub mod savefile;
pub mod sheet_budget;
pub mod shop;
pub mod skills;
pub mod social;
#[cfg(test)]
mod soft_light;
pub mod sound_signs;
pub mod sounds;
pub mod speech;
pub mod stats;
pub mod stuck;
pub mod telegraph_look;
pub mod text_lint;
pub mod trade;
pub mod typeface;
pub mod vfx;
#[cfg(test)]
mod walked_rooms;
pub mod warned;
pub mod way;
#[cfg(test)]
mod way_out;
pub mod weather;
pub mod world_page;
