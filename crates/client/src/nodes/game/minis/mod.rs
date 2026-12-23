//! Mini-bosses in a play session (docs/MINIBOSSES.md): what they do to *our* player. Like every effect
//! on a player each client works it out for its own from the replicated state: a pull or a push of air,
//! more weight, what a blow brings with it. One file per pair of biomes.

mod deep;
mod early;
mod middle;

use super::{Game, Session};
use crate::logic::math::V2;
use crate::logic::wind::AirCurrent;

/// What the mini-boss effects remember about our player (one per session; cleared on a zone change).
#[derive(Default)]
pub(super) struct Minis {
    pub early: early::State,
    pub middle: middle::State,
    pub deep: deep::State,
}

impl Game {
    /// Every tick, on every client, after the foes moved.
    pub(super) fn minis_tick(&mut self, s: &mut Session, dt: f32) {
        self.minis_early_tick(s, dt);
        self.minis_middle_tick(s, dt);
        self.minis_deep_tick(s, dt);
    }

    /// Air on our player standing at `feet` from a mini-boss that draws or blows.
    pub(super) fn minis_air(&self, s: &Session, feet: V2) -> AirCurrent {
        let mut air = AirCurrent::default();
        for e in s.enemies.values() {
            let e = e.bind();
            if crate::logic::enemy_ai::champion::engaged(e.brain()) {
                air.add(early::air(e.brain(), e.feet(), feet));
                air.add(middle::air(e.brain(), e.feet(), feet));
                air.add(deep::air(e.brain(), e.feet(), feet));
            }
        }
        air
    }

    /// Weight a mini-boss's blow has put on our player (0: none; 1.6: as in a heavy hollow; under 1:
    /// light).
    pub(super) fn minis_weight(&self, s: &Session) -> f32 {
        deep::weight(&s.minis)
    }

    /// A blow of a foe landed on our player: `key` is the foe's kind (its body or swing) or the
    /// projectile's key.
    pub(super) fn minis_hurt_by(&mut self, s: &mut Session, key: &str, amount: i32) {
        self.minis_early_hurt(s, key, amount);
        self.minis_middle_hurt(s, key, amount);
        self.minis_deep_hurt(s, key, amount);
    }

    /// We leave the zone (or the game).
    pub(super) fn minis_zone_reset(&mut self, s: &mut Session) {
        self.minis_early_leave(s);
        s.minis = Minis::default();
    }
}
