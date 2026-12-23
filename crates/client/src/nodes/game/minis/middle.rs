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
        // Her brain is told of those that burn: a new authority finds some another one poured.
        if !s.is_authority() {
            return;
        }
        for (id, e) in &mut s.enemies {
            if e.bind().brain().def.own() != Own::Pools {
                continue;
            }
            let shots = s.enc.shots.keys().into_iter();
            let spots = shots
                .filter_map(|k| s.enc.shots.get(&k))
                .filter(|x| x.p.kind == pool && x.owner == *id)
                .map(|x| V2::new(x.p.pos.x, x.p.delay.max(0.0) + x.p.life - x.p.age))
                .collect();
            e.bind_mut().set_spots(spots);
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
