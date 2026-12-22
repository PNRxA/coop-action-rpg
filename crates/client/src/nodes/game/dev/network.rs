//! Network test: simulated latency, reconnect, local bots.

use super::Command;
use crate::nodes::game::Game;

pub(super) const COMMANDS: &[Command] = &[];

pub(super) fn view(_g: &Game, _v: &mut crate::logic::dev::menu::View) {}
#[derive(Default)]
pub(in crate::nodes::game) struct DevNet {}

impl Game {
    pub(super) fn dev_net_tick(&mut self, _dt: f32) {}
}
