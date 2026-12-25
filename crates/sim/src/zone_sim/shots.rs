//! What foes have shot.

use super::ZoneSim;
use crate::math::V2;
use coop_protocol::{EntityId, ShotSnap};

#[derive(Default)]
pub struct Shots {}

impl Shots {
    pub fn snaps(&self) -> Vec<ShotSnap> {
        Vec::new()
    }
}

impl ZoneSim {
    pub(super) fn fire(&mut self, _owner: EntityId, _kind: u8, _pos: V2, _vel: V2, _delay: f32) {}

    pub(super) fn shots_tick(&mut self, _dt: f32) {}
}
