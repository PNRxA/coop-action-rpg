//! Engine-independent game logic. Nothing in here touches Godot, so it is unit-testable with a
//! plain `cargo test`.

pub mod character;
pub mod enemy_ai;
pub mod interp;
pub mod level;
pub mod loot;
pub mod math;
pub mod movement;
pub mod options;
pub mod paperdoll;
