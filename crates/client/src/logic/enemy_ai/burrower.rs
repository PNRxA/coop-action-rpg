//! **Burrower** (Slagworm): lives under the floor.
//!
//! - `Idle` / `Chase`: swims under the floor (only a trail of ash shows; it can't be hit) toward
//!   the nearest player on its level.
//! - `Windup` (telegraph, a rumbling mound): it tunnels to the spot it locked (`aim`) — step
//!   off the mound!
//! - `Attack`: erupts upward out of the floor (heavy hit, knocks players up).
//! - `Recover`: lies exposed on the surface (the punish window), then `Burrow` (dives back).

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
                b.n = AttackId::Erupt;
                b.t = ap.erupt_time;
                return Drive {
                    vx: 0.0,
                    vy: Some(-ap.erupt_jump),
                    gravity: true,
                    snap: None,
                };
            }
            let dx = b.aim.x - s.pos.x;
            if dx.abs() < 2.0 || b.blocked_ahead(s) && dx * f32::from(b.facing) > 0.0 {
                return Drive::ground(0.0);
            }
            b.face_toward(b.aim.x, s.pos.x);
            return Drive::ground(dx.signum() * ap.tunnel_speed * fast);
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 && s.on_floor {
                b.mode = Mode::Recover;
                b.t = ap.exposed_time / fast;
            }
            return Drive::ground(0.0);
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Burrow;
                b.t = ap.dive_time_burrow;
            }
            return brake;
        }
        Mode::Burrow => {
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
    let target = b.nearest(s, b.sight(), 40.0);
    b.aggro = target.is_some();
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
    let dx = t.x - s.pos.x;
    if dx.abs() <= ap.range && b.cd <= 0.0 {
        b.begin_windup(AttackId::Erupt, ap.windup, t);
        return Drive::ground(0.0);
    }
    if blocked || dx.abs() < 6.0 {
        return brake;
    }
    Drive::ground(dx.signum() * b.chase_speed() * fast)
}
