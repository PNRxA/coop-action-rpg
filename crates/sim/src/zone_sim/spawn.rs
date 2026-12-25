//! What stands in the zone to begin with: its foes, elites, mini-bosses and rare ones.

use super::ZoneSim;

#[derive(Default)]
pub struct Spots {}

impl ZoneSim {
    pub(super) fn spots_tick(&mut self, _dt: f32) {}

    /// Foes' life follows the number of players.
    pub(super) fn scale_tick(&mut self) {}
}
