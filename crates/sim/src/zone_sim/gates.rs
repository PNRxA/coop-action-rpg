//! Gates, and the arena a boss is fought in.

use super::ZoneSim;
use crate::coop::Arena;
use coop_protocol::GameEvent;

#[derive(Default)]
pub struct Gates {}

impl ZoneSim {
    /// The arena of a boss fight whose gate is shut.
    pub(super) fn arena(&self) -> Option<Arena> {
        None
    }

    /// Gates of a trial that are open, by bit. True if that opened any.
    pub(super) fn set_trial_gates(&mut self, _open: u32) -> bool {
        false
    }

    /// Tells the whole world, in the name of somebody in the zone.
    pub(super) fn world_say(&mut self, _ev: GameEvent) {}

    pub(super) fn gates_tick(&mut self, _dt: f32) {}
}
