//! Snapshots, test saves, export and import.

use super::Command;
use crate::logic::dev::Names;
use crate::nodes::game::Game;

pub(super) const COMMANDS: &[Command] = &[];

pub(super) fn names(_g: &Game, _n: &mut Names) {}

#[derive(Default)]
pub(in crate::nodes::game) struct DevSave {}

impl Game {
    /// Writes the automatic backup; its snapshot name.
    pub(super) fn dev_backup(&mut self) -> Result<String, String> {
        Err("not written yet".into())
    }
}
