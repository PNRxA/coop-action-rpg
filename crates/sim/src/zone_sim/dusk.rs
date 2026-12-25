//! What a darker world adds: wards, burning floor, falling dark.

use super::ZoneSim;

#[derive(Default)]
pub struct Dark {}

impl ZoneSim {
    pub(super) fn dusk_tick(&mut self, _dt: f32) {}
}
