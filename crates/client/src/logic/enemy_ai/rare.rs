//! **Rare foes** (docs/MINIBOSSES.md): one that flees, one that hides, one that calls others.

use super::{Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    b.aggro = false;
    b.patrol(s)
}

pub(super) fn on_hit(_b: &mut EnemyBrain) {}

pub(super) fn contact(_b: &EnemyBrain) -> i32 {
    0
}

/// Percent of a blow it takes.
pub(super) fn damage_pct(_b: &EnemyBrain) -> i32 {
    100
}

pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    match b.mode {
        Mode::Attack | Mode::Windup => "act",
        _ if moving => "move",
        _ => "idle",
    }
}
