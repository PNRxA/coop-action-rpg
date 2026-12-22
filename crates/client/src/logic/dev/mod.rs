//! Developer tools: the command layer behind the dev menu (F1) and the console (~).
//!
//! Engine-free: what commands look like ([`registry`]), splitting and checking what was typed
//! ([`parse`]), tab completion ([`complete`]), the names commands accept ([`names`]), the dev
//! menu's rows (each one is a command line, [`menu`]), the cheats in effect ([`cheats`]), what
//! the console remembers ([`store`]) and the generated command list of docs/DEVTOOLS.md
//! ([`docs`]), the debug view's contents ([`debugview`]), the engine's log ([`englog`]), the
//! simulated network ([`netsim`]) and local bots ([`bots`]). What the commands do to the game is in `nodes/game/dev/`, next to each spec.

pub mod bots;
pub mod cheats;
pub mod complete;
pub mod debugview;
pub mod docs;
pub mod englog;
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
pub mod registry;
pub mod store;

pub use cheats::Cheats;
pub use names::Names;
pub use registry::{Arg, Args, Domain, Kind, Scope, Section, Spec};
