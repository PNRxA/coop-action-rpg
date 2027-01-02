//! What a zone is and does, without an engine, a network or a clock: levels, foes, shots, trials, world
//! events. The game and the server both build on it; `client/src/logic` re-exports it.
//!
//! What is particular to one zone (how dark its world is, a run's numbers) is handed in and held by what it
//! concerns ([`enemy_ai::Rules`]): one process may run many zones.

pub mod autotile;
pub mod balance;
pub mod body;
pub mod content;
pub mod coop;
pub mod daylight;
pub mod digs;
pub mod dusk;
pub mod enemy_ai;
pub mod foe;
pub mod giant;
pub mod haul;
pub mod hitstop;
pub mod inbound;
pub mod lamps;
pub mod level;
pub mod limn;
pub mod lodge;
pub mod lure;
pub mod math;
pub mod minis;
pub mod places;
pub mod projectile;
pub mod rest;
pub mod sheet;
pub mod sounding;
pub mod status;
pub mod terrain;
#[cfg(test)]
pub(crate) mod testing;
pub mod tide;
pub mod trials;
pub mod tuning;
pub mod view;
pub mod weapon;
pub mod weight;
pub mod wind;
pub mod world;
pub mod world_events;
pub mod zone;
pub mod zone_sim;
