//! Developer tools: the command layer behind the dev menu (F1) and the console (~).
//!
//! Engine-free: what commands look like ([`registry`]), splitting and checking what was typed
//! ([`parse`]), tab completion ([`complete`]), the names commands accept ([`names`]), the dev
//! menu's rows (each one is a command line, [`menu`]) and moving about in them ([`browse`]),
//! the cheats in effect ([`cheats`]), what the console remembers ([`store`]) and the generated
//! command list of docs/DEVTOOLS.md ([`docs`]). For the commands themselves: names from the
//! game's data and giving items ([`content`]), levels ([`grow`]), quest states
//! ([`quest_setup`]), snapshots ([`snapshot`], [`test_saves`]), leaving `noclip` ([`fly`]), the debug
//! view ([`debugview`]), the engine's log ([`englog`]), the simulated network ([`netsim`]), local
//! bots ([`bots`]), companions ([`companion`]). What the commands do to the game is in `nodes/game/dev/`, next to each spec.

pub mod bots;
pub mod browse;
pub mod cheats;
pub mod companion;
pub mod complete;
pub mod content;
pub mod debugview;
pub mod docs;
pub mod englog;
pub mod fly;
pub mod grow;
pub mod menu;
mod menu_character;
mod menu_debug;
mod menu_items;
mod menu_network;
mod menu_quests;
mod menu_save;
mod menu_travel;
mod menu_world;
pub mod names;
pub mod netsim;
pub mod parse;
pub mod places;
pub mod quest_setup;
pub mod registry;
pub mod snapshot;
pub mod store;
pub mod test_saves;

pub use cheats::Cheats;
pub use names::Names;
pub use registry::{Arg, Args, Domain, Kind, Scope, Section, Spec};
