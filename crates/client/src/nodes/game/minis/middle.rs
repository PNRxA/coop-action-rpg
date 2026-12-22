//! What the mini-bosses of the Cinderworks and the Galewell do to our player: Wheeze's wind, the
//! Slagwife's pools; and (authority) a hand of Saint Nobody that somebody struck.

use coop_protocol::EntityId;

use super::super::{Game, Session};
use crate::logic::enemy_ai::champion::own_middle::{blow, pool_width};
use crate::logic::enemy_ai::defs::Own;
use crate::logic::enemy_ai::{EnemyBrain, projectile_def, projectile_id};
use crate::logic::math::V2;
use crate::logic::projectile::FRIENDLY_BIT;
use crate::logic::wind::AirCurrent;

/// Whoever stays in a pool is burnt again after this long.
const BURN_AGAIN: f32 = 0.8;

#[derive(Default)]
pub struct State {
    burn_t: f32,
}

pub fn air(b: &EnemyBrain, feet: V2, player: V2) -> AirCurrent {
    if b.def.own() != Own::Blow {
        return AirCurrent::default();
    }
    AirCurrent {
        push: blow(b, feet, player),
        lift: 0.0,
    }
}

impl Game {
    pub(super) fn minis_middle_tick(&mut self, s: &mut Session, dt: f32) {
        // The pools cool from the edges in, and go on burning.
        let pool = projectile_id("slagwife_pool");
        let full = projectile_def(pool).map_or(0.0, |d| d.size[0]);
        s.minis.middle.burn_t += dt;
        let again = s.minis.middle.burn_t >= BURN_AGAIN;
        if again {
            s.minis.middle.burn_t = 0.0;
        }
        for key in s.enc.shots.keys() {
            if let Some(shot) = s.enc.shots.get_mut(&key).filter(|x| x.p.kind == pool) {
                shot.set_width(pool_width(full, shot.p.age), full);
                shot.hit_me &= !again;
            }
        }
    }

    pub(super) fn minis_middle_hurt(&mut self, _s: &mut Session, _key: &str, _amount: i32) {}

    /// Authority: somebody struck a shot of `owner` out of the air.
    pub(in crate::nodes::game) fn minis_shot_struck(s: &mut Session, owner: EntityId, kind: u8) {
        if !s.is_authority() || kind & FRIENDLY_BIT != 0 {
            return;
        }
        if let (Some(e), Some(d)) = (s.enemies.get_mut(&owner), projectile_def(kind)) {
            e.bind_mut().shot_struck(&d.key);
        }
    }
}
