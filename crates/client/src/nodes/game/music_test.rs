//! Test hooks for instruments (docs/INSTRUMENTS.md#tests).

use coop_protocol::PlayerId;

use super::{Game, Session};
use crate::logic::music::beat::SharedClock;
use crate::logic::music::wire::Stroke;

#[derive(Default)]
pub(super) struct MusicTest {}

impl MusicTest {
    pub fn from_args() -> Self {
        Self::default()
    }
    pub fn heard(&mut self, _id: PlayerId, _k: Stroke, _now: f64, _clock: &SharedClock) {}
}

impl Game {
    pub(super) fn music_test_tick(&mut self, s: &mut Session, dt: f32) {
        let _ = (s, dt);
    }
}
