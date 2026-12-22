//! **Roller** (Ballastback): an armoured crab that bowls itself at you.
//!
//! - Patrols, closes in slowly.
//! - **Roll**: tucks into its shell (`Windup`), then rolls along the floor (`Attack`),
//!   ricocheting off walls (and turning at ledges) `bounces` times (`k` = ricochets left).
//!   While it rolls every hit glances off the shell ([`EnemyBrain::blocks`]) except a
//!   **down-slash**, which stops it dead.
//! - After its last wall (or `charge_time`, or a pogo) it lies dizzy on its back (`Stunned`):
//!   harmless, extra damage.

use super::super::math::{V2, approach};
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.k = ap.bounces;
                b.t = ap.charge_time;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            let hit = b.blocked_ahead(s);
            if b.t <= 0.0 || (hit && b.k == 0) {
                dizzy(b);
                return Drive::ground(0.0);
            }
            if hit {
                b.k -= 1;
                b.facing = -b.facing;
            }
            return Drive::ground(f32::from(b.facing) * ap.charge_speed);
        }
        Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return brake;
        }
        _ => {}
    }
    let target = b.nearest(s, b.sight(), 48.0);
    b.aggro = target.is_some();
    let blocked = b.blocked_ahead(s);
    let Some(t) = target else {
        b.mode = Mode::Idle;
        if blocked {
            b.facing = -b.facing;
        } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
            b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
        }
        return Drive::ground(f32::from(b.facing) * def.speed * fast);
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, s.pos.x);
    if b.cd <= 0.0 && (t.x - s.pos.x).abs() <= b.reach() {
        b.begin_windup(AttackId::Roll, ap.windup, t);
        return brake;
    }
    if blocked || (t.x - s.pos.x).abs() < 24.0 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

/// On its back.
fn dizzy(b: &mut EnemyBrain) {
    b.mode = Mode::Stunned;
    b.k = 0;
    b.t = b.def.ai.stun_time;
}

/// Rolling right now (hits glance off).
pub fn rolling(b: &EnemyBrain) -> bool {
    b.alive() && b.mode == Mode::Attack && b.n == AttackId::Roll
}

/// A hit whose knockback goes down: a down-slash (pogo).
pub(super) fn from_above(knock: V2) -> bool {
    knock.y > 0.0 && knock.y >= knock.x.abs()
}

/// A hit got through: a pogo on the rolling shell stops it.
pub(super) fn on_hit(b: &mut EnemyBrain, knock: V2) {
    if rolling(b) && from_above(knock) {
        dizzy(b);
    }
}
