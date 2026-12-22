//! The debug view, free camera, HUD, screenshots, the engine's log in the console.

use super::Command;
use crate::logic::dev::Names;
use crate::nodes::game::Game;

pub(super) const COMMANDS: &[Command] = &[];

pub(super) fn names(_g: &Game, _n: &mut Names) {}

pub(super) fn view(_g: &Game, _v: &mut crate::logic::dev::menu::View) {}
#[derive(Default)]
pub(in crate::nodes::game) struct DevDebug {}

impl Game {
    pub(super) fn dev_debug_install(&mut self) {}
    pub(super) fn dev_debug_tick(&mut self, _dt: f32) {}
}
