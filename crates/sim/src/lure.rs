//! What foes go for instead of the players: decoys, and a wisp that calls them.

use super::math::V2;

/// How far a wisp that calls small foes is heard (px).
pub const COME_RADIUS: f32 = 96.0;

/// Lure decoy: enemies near it chase it until it gutters out (then it bursts).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoy {
    pub pos: V2,
    pub secs: f32,
    pub radius: f32,
    /// Bosses and mini-bosses don't fall for it.
    pub small: bool,
}

impl Decoy {
    pub fn step(&mut self, dt: f32) -> bool {
        self.secs -= dt;
        self.secs > 0.0
    }

    /// The decoy pulls this enemy (by its position).
    pub fn pulls(&self, enemy: V2) -> bool {
        (enemy - self.pos).length() <= self.radius
    }
}
