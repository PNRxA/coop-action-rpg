//! **Bearer** (Lintelhob): carries an arch's keystone on its back, and turns it to you if you let it.
//!
//! - The stone turns aside what comes from behind and from above ([`turns_aside`]): slashes at its
//!   back, down-slashes, lobbed shots. Its front (and its belly, from below) is soft.
//! - It keeps its face to its target, turning only after `turn_time` (`Chase`, `t` = turn progress).
//! - **Stoop**: in reach it rocks back (`Windup`), then butts (`Attack`: the short heavy `strike`
//!   box, half a step forward). Then the stone has slipped (`Recover`): open all round.

use super::super::math::{V2, approach};
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    let blocked = b.blocked_ahead(s);
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.bash_time;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                return Drive::ground(0.0);
            }
            return if blocked {
                Drive::ground(0.0)
            } else {
                Drive::ground(f32::from(b.facing) * ap.bash_speed)
            };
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
    let target = b.nearest(s, b.sight(), 44.0);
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
    if b.mode != Mode::Chase {
        b.mode = Mode::Chase;
        b.t = 0.0;
    }
    let dx = t.x - s.pos.x;
    if dx * f32::from(b.facing) < 0.0 && dx.abs() > 2.0 {
        // Behind it: it takes a moment to come round with that load.
        b.t += dt * fast;
        if b.t >= ap.turn_time {
            b.facing = -b.facing;
            b.t = 0.0;
        }
        return brake;
    }
    b.t = 0.0;
    if dx.abs() <= ap.range && b.cd <= 0.0 {
        b.begin_windup(AttackId::Stoop, ap.windup, t);
        return brake;
    }
    if dx.abs() > ap.range * 0.7 && !blocked {
        return Drive::ground(f32::from(b.facing) * b.chase_speed() * fast);
    }
    brake
}

/// Whether the stone turns aside a hit that pushes it by `knock` (it faces `facing`): from behind,
/// or coming down on it. Harm over time (no direction) gets through.
pub(super) fn turns_aside(facing: i8, knock: V2) -> bool {
    if knock.y > 0.0 && knock.y >= knock.x.abs() {
        return true;
    }
    knock.x.abs() > knock.y.abs() && knock.x * f32::from(facing) > 0.0
}
