//! What the mini-bosses of the Cinderworks and the Galewell do to our player: Wheeze's wind, the
//! Slagwife's pools.

use super::super::{Game, Session};
use crate::logic::enemy_ai::champion::own_middle::{blow, pool_width};
use crate::logic::enemy_ai::defs::Own;
use crate::logic::enemy_ai::{EnemyBrain, projectile_def, projectile_id};
use crate::logic::math::V2;
use crate::logic::wind::AirCurrent;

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
    pub(super) fn minis_middle_tick(&mut self, s: &mut Session, _dt: f32) {
        // The pools cool from the edges in.
        let pool = projectile_id("slagwife_pool");
        let full = projectile_def(pool).map_or(0.0, |d| d.size[0]);
        for key in s.enc.shots.keys() {
            if let Some(shot) = s.enc.shots.get_mut(&key).filter(|x| x.p.kind == pool) {
                shot.set_width(pool_width(full, shot.p.age), full);
            }
        }
    }

    pub(super) fn minis_middle_hurt(&mut self, _s: &mut Session, _key: &str, _amount: i32) {}
}
