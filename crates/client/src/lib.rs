//! Godot GDExtension for coop-action-rpg.
//!
//! - [`logic`], [`net`], [`host`], [`tunnel`] and [`hosting`]: plain Rust, unit-tested without the engine.
//! - [`nodes`]: thin Godot classes that wire logic, input, physics, rendering and networking.

pub mod host;
pub mod hosting;
pub mod logic;
pub mod net;
pub mod nodes;
pub mod tunnel;

/// Counts Rust allocations for the perf harness (`logic/perf.rs`); forwards to the system
/// allocator.
#[global_allocator]
static ALLOC: logic::perf::CountingAlloc = logic::perf::CountingAlloc;

// gdext's entry point is an `unsafe impl`; confine the lint exception to this module.
#[allow(unsafe_code)]
mod entry {
    use godot::prelude::*;

    struct CoopExtension;

    #[gdextension]
    unsafe impl ExtensionLibrary for CoopExtension {}
}
