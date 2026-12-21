//! The Sounding (the endgame) in play: see `logic/sounding.rs` and docs/ENDGAME.md.

use super::{Game, Session};
use crate::logic::math::V2;

impl Game {
    /// Up at the Sounding well.
    pub(super) fn sounding_open(&mut self, _s: &mut Session, pos: V2) {
        godot::prelude::godot_print!("[sounding] well used at {:?}", pos);
    }
}
