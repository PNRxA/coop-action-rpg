//! What the mini-bosses of the Slackwater and the Plumbless do to our player.

use super::super::{Game, Session};
use crate::logic::enemy_ai::EnemyBrain;
use crate::logic::math::V2;
use crate::logic::wind::AirCurrent;

#[derive(Default)]
pub struct State {}

pub fn air(_b: &EnemyBrain, _feet: V2, _player: V2) -> AirCurrent {
    AirCurrent::default()
}

impl Game {
    pub(super) fn minis_deep_tick(&mut self, _s: &mut Session, _dt: f32) {}

    pub(super) fn minis_deep_hurt(&mut self, _s: &mut Session, _key: &str, _amount: i32) {}
}

pub fn weight(_m: &super::Minis) -> f32 {
    0.0
}
