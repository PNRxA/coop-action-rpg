//! **Guard** (Anvilback): a slow walker behind a riveted iron slab.
//!
//! - Its shield turns aside every sideways hit from the side it faces (`EnemyBrain::blocks`):
//!   get behind it, or hit it from above/below (pogo, up-slash).
//! - It turns toward a player behind it only after `turn_time` (`Chase`, `t` = turn progress):
//!   the window to dash past and strike its back.
//! - In reach it raises the slab (`Windup`, telegraph), bashes forward (`Attack`, heavy
//!   knockback), then lowers its guard (`Recover`): the punish window, hits land from any side.

use super::super::math::approach;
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
                b.n = AttackId::Bash;
                b.t = ap.bash_time;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 || b.blocked_ahead(s) {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                return Drive::ground(0.0);
            }
            return Drive::ground(f32::from(b.facing) * ap.bash_speed);
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return brake;
        }
        _ => {}
    }
    let blocked = b.blocked_ahead(s);
    let target = b.nearest(s, def.aggro, 40.0);
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        b.t = 0.0;
        if blocked {
            b.facing = -b.facing;
        } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
            b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
        }
        return Drive::ground(f32::from(b.facing) * def.speed * fast);
    };
    let dx = t.x - s.pos.x;
    if dx * f32::from(b.facing) < 0.0 && dx.abs() > 2.0 {
        // Behind it: brace, then turn around (slowly).
        if b.mode != Mode::Chase {
            b.t = 0.0;
        }
        b.mode = Mode::Chase;
        b.t += dt * fast;
        if b.t >= ap.turn_time {
            b.facing = -b.facing;
            b.t = 0.0;
        }
        return brake;
    }
    b.mode = Mode::Chase;
    b.t = 0.0;
    if dx.abs() <= ap.range && b.cd <= 0.0 {
        b.begin_windup(AttackId::Bash, ap.windup, t);
        return brake;
    }
    let v = if dx.abs() > ap.range * 0.7 && !blocked {
        f32::from(b.facing) * def.chase_speed * fast
    } else {
        0.0
    };
    Drive::ground(v)
}
