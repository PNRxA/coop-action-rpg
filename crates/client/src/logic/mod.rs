//! Engine-independent game logic. Nothing in here touches Godot, so it is unit-testable with a
//! plain `cargo test`.

pub mod autotile;
pub mod character;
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
pub mod stats;
pub mod world;
pub mod zone;
