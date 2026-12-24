//! Godot GDExtension for coop-action-rpg.
//!
//! - [`logic`], [`net`], [`host`], [`tunnel`], [`hosting`] and [`broken_pipe`]: plain Rust, unit-tested without the engine.
//! - [`nodes`]: thin Godot classes that wire logic, input, physics, rendering and networking.

pub mod broken_pipe;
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
    use godot::init::InitStage;
    use godot::prelude::*;

    struct CoopExtension;

    #[gdextension]
    unsafe impl ExtensionLibrary for CoopExtension {
        fn on_stage_init(stage: InitStage) {
            // (The first stage gdext calls us for, long before any connection.)
            if stage == InitStage::Scene {
                crate::broken_pipe::survive();
            }
        }
    }
}
