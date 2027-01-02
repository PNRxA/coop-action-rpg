//! Mini-bosses in a play session (docs/MINIBOSSES.md): what they do to *our* player. Like every effect
//! on a player each client works it out for its own from the replicated state: a pull or a push of air,
//! more weight, what a blow brings with it. One file per pair of biomes.

mod deep;
mod early;
mod eaves;
mod middle;

use std::collections::BTreeMap;

use coop_protocol::EntityId;

use super::{Game, Session};
use crate::logic::enemy_ai::champion;
use crate::logic::math::V2;
use crate::logic::wind::AirCurrent;

/// What the mini-boss effects remember about our player (one per session; cleared on a zone change).
#[derive(Default)]
pub(super) struct Minis {
    pub early: early::State,
    pub deep: deep::State,
    pub eaves: eaves::State,
    /// Where each living mini-boss was a tick ago.
    stood: BTreeMap<EntityId, V2>,
}

/// Further than this in one tick it was put back in its place (px).
const PUT_BACK: f32 = 24.0;

impl Game {
    /// Every tick, on every client, after the foes moved.
    pub(super) fn minis_tick(&mut self, s: &mut Session, dt: f32) {
        Self::minis_put_back(s);
        self.minis_early_tick(s, dt);
        self.minis_middle_tick(s, dt);
        self.minis_deep_tick(s, dt);
        self.minis_eaves_tick(s, dt);
    }

    /// One that couldn't get home from where it was is there all at once: a puff where it was, and one
    /// where it is now.
    fn minis_put_back(s: &mut Session) {
        let mut puffs = Vec::new();
        let was = std::mem::take(&mut s.minis.stood);
        for (id, e) in &s.enemies {
            let e = e.bind();
            let b = e.brain();
            if !champion::is(b) || !b.alive() {
                continue;
            }
            let feet = e.feet();
            s.minis.stood.insert(*id, feet);
            let Some(from) = was.get(id) else {
                continue;
            };
            let home = (feet - b.home).length() < 12.0;
            if home && !b.attacking() && (feet - *from).length() > PUT_BACK {
                puffs.extend([*from, feet].map(|p| champion::middle(b, p)));
            }
        }
        for at in puffs {
            s.combat.fx.bind_mut().play("death_poof", "", at, 1.0);
        }
    }

    /// Air on our player standing at `feet` from a mini-boss that draws or blows.
    pub(super) fn minis_air(&self, s: &Session, feet: V2) -> AirCurrent {
        let mut air = AirCurrent::default();
        for e in s.enemies.values() {
            let e = e.bind();
            if champion::engaged(e.brain()) {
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
