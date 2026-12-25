//! A Lantern Trial in its room.

use super::ZoneSim;
use crate::math::V2;
use coop_protocol::{GameEvent, PlayerId, TrialSnap};

pub struct Trial {}

impl ZoneSim {
    pub(super) fn trial_new(&mut self, _from: Option<&TrialSnap>) {}

    pub(super) fn trial_hears(&mut self, _from: PlayerId, _ev: &GameEvent) {}

    pub(super) fn trial_enters(&mut self, _id: PlayerId) {}

    pub(super) fn trial_leaves(&mut self, _id: PlayerId, _last: Option<V2>) {}

    pub(super) fn trial_tick(&mut self, _dt: f32) {}

    /// How the trial stands.
    pub fn trial(&self) -> Option<TrialSnap> {
        None
    }
}
