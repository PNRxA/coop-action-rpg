//! The tune book (instruments, sheets, own tunes, who plays here) and Jory's instruments.

use godot::classes::Control;
use godot::prelude::*;

use super::{Game, Session};

pub(super) struct Book {
    root: Gd<Control>,
}

impl Book {
    pub fn free(&mut self) {
        self.root.queue_free();
    }
}

impl Game {
    /// Opens the tune book over the strip.
    pub(super) fn music_open_book(&mut self, s: &mut Session) {
        let _ = s;
    }

    /// Jory's pack: instruments and sheets for coins.
    pub(super) fn music_open_shelf(&mut self, s: &mut Session) {
        let _ = s;
    }

    pub(super) fn music_book_tick(&mut self, s: &mut Session, dt: f32) {
        let _ = (s, dt);
    }
}
