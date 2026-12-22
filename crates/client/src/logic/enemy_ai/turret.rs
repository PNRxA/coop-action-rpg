//! **Turret** (Bloomspitter): rooted. With a player in range and the cooldown ready it locks the
//! player's position and winds up (`Windup`, telegraph), then plays its spit (`Attack`) and lobs
//! a glob onto the locked point at the frame its mouth opens. The glob flies a fixed, readable
//! arc (flight time from distance): step out of the spot, jump it, or slash it down.

use super::super::projectile::lob_velocity;
use super::defs::projectile_def;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};
use crate::logic::math::V2;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let target = s
        .targets
        .iter()
        .copied()
        .filter(|t| (*t - s.pos).length() < b.reach() && (t.y - s.pos.y).abs() < b.sight_y(140.0))
        .min_by(|a, c| (*a - s.pos).length().total_cmp(&(*c - s.pos).length()));
    b.aggro = target.is_some();
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Spit;
                b.t = ap.attack_time;
                b.k = if b.elite == super::Elite::Fast { 2 } else { 1 };
            }
        }
        Mode::Attack => {
            let before = ap.attack_time - b.t;
            b.t -= dt;
            let elapsed = ap.attack_time - b.t;
            // Fire on the mouth-open frame (a fast elite spits a second glob a beat later).
            let shots_due = |at: f32| before < at && elapsed >= at;
            let second = ap.fire_at + 0.14;
            if (b.k >= 1 && shots_due(ap.fire_at)) || (b.k >= 2 && shots_due(second)) {
                fire(
                    b,
                    s.pos,
                    ap.projectile,
                    ap,
                    if shots_due(second) { 18.0 } else { 0.0 },
                );
            }
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.k = 0;
                b.cd = ap.cooldown / fast;
            }
        }
        _ => {
            b.mode = Mode::Idle;
            if let Some(t) = target {
                b.face_toward(t.x, s.pos.x);
                if b.cd <= 0.0 {
                    b.begin_windup(AttackId::Spit, ap.windup, t);
                }
            }
        }
    }
    Drive::ground(0.0)
}

fn fire(b: &mut EnemyBrain, feet: V2, kind: u8, ap: &super::defs::AiParams, spread: f32) {
    let Some(def) = projectile_def(kind) else {
        return;
    };
    let from = b.muzzle(feet);
    // Land just above the locked feet position (the body), a bit further for the 2nd glob.
    let to = b.aim - V2::new(-spread * f32::from(b.facing), 6.0);
    let vel = lob_velocity(from, to, def.gravity, ap.pace, ap.flight_min, ap.flight_max);
    b.events.push(BrainEvent::Fire {
        kind,
        pos: from,
        vel,
        delay: 0.0,
    });
}
