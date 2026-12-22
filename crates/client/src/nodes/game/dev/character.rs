//! Character commands: levels, skills, cheats, coins.

use super::Command;
use crate::logic::dev::Names;
use crate::nodes::game::Game;

pub(super) const COMMANDS: &[Command] = &[];

pub(super) fn names(_g: &Game, _n: &mut Names) {}

pub(super) fn view(_g: &Game, _v: &mut crate::logic::dev::menu::View) {}
impl Game {
    pub(super) fn dev_character_tick(&mut self, _s: &mut crate::nodes::game::Session, _dt: f32) {}
}
