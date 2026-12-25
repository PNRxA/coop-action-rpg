//! World events on the zone's ground.

use super::ZoneSim;
use coop_protocol::{EntityId, EventSnap, PlayerId};

#[derive(Default)]
pub struct Events {}

impl ZoneSim {
    pub(super) fn event_new(&mut self, _from: Option<&EventSnap>) {}

    pub(super) fn event_hears(&mut self, _from: PlayerId, _slot: u64, _n: u16) {}

    pub(super) fn event_kill(&mut self, _id: EntityId) {}

    pub(super) fn event_enters(&mut self, _id: PlayerId) {}

    pub(super) fn event_tick(&mut self, _dt: f32) {}

    pub(super) fn event_dev(&mut self, _by: PlayerId, _args: &[&str]) -> Result<String, String> {
        Err("no event".to_owned())
    }

    /// How the event here stands.
    pub fn event(&self) -> Option<EventSnap> {
        None
    }
}
