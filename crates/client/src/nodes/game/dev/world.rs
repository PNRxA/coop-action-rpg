//! World commands: spawning, bosses, events, trials, time.

use super::Command;
use crate::logic::dev::Names;
use crate::nodes::game::Game;

pub(super) const COMMANDS: &[Command] = &[];

pub(super) fn names(_g: &Game, _n: &mut Names) {}

pub(super) fn view(_g: &Game, _v: &mut crate::logic::dev::menu::View) {}
/// World-side state of the developer tools.
#[derive(Default)]
pub(in crate::nodes::game) struct DevWorld {}

impl Game {
    pub(super) fn dev_world_tick(&mut self, _s: &mut crate::nodes::game::Session, _dt: f32) {}
    /// Someone entered our zone: tell them what they can't know.
    pub(super) fn dev_world_joined(&mut self, _s: &mut crate::nodes::game::Session) {}
    pub(super) fn dev_world_ended(&mut self) {}
}
