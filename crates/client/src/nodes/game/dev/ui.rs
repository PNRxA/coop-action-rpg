//! The dev menu (F1), the console (~) and the HUD's DEV marker.

use crate::nodes::game::Game;

#[derive(Default)]
pub(in crate::nodes::game) struct DevUi {
    menu: Option<()>,
}

impl Game {
    pub(super) fn dev_ui_install(&mut self) {}
    pub(super) fn dev_ui_tick(&mut self, _dt: f32) {}
    pub(super) fn dev_menu_open(&self) -> bool {
        self.dev.ui.menu.is_some()
    }
}
