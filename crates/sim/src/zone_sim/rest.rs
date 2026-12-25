//! Somebody rested: the fallen return.

use super::ZoneSim;

#[derive(Default)]
pub struct Rests {}

impl ZoneSim {
    pub(super) fn rest_tick(&mut self, _dt: f32) {}
}
