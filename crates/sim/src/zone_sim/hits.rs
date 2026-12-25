//! Blows on foes, deaths, harm over time.

use super::ZoneSim;

#[derive(Default)]
pub struct Hits {}

impl ZoneSim {
    pub(super) fn hits_tick(&mut self, _dt: f32) {}
}
