//! **Bristler** (Pincushion): punishes hammering away at it.
//!
//! - Left alone it waddles up and jabs (**Jab**, a short box in front).
//! - **Pins**: two blows within [`WITHIN`] s, from whoever and however far, and it swells (`Windup`, 0.6 s),
//!   then all its pins fly, a fan of [`PINS`] that comes down again: step back and the lowest go over one's
//!   head, further out they rain down one by one; each can be struck. (What hits at the same moment is one
//!   blow; harm over time is none.)
//! - Then it is bare (`Recover`, `n` = Pins): extra damage, and as many blows as one likes. Its new pins
//!   show for [`GROWS`] s before it is over.

use super::super::math::{V2, approach};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// Two blows this close together are too many (s).
pub const WITHIN: f32 = 1.0;
/// Blows closer together than this are one.
const ONE: f32 = 0.09;
pub const PINS: u8 = 8;
/// The lowest pins leave this steep (rad), the others evenly between them, from so far over its feet.
const LOWEST: f32 = 0.6;
const FROM: f32 = 13.0;
pub const GROWS: f32 = 0.55;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    b.since_blow += dt;
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
                if b.n == AttackId::Pins {
                    pins(b, s);
                }
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = if b.n == AttackId::Pins {
                    ap.exposed_time
                } else {
                    ap.recover_time / fast
                };
                return Drive::ground(0.0);
            }
            return if b.n == AttackId::Jab && !b.blocked_ahead(s) {
                Drive::ground(f32::from(b.facing) * ap.bash_speed)
            } else {
                Drive::ground(0.0)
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
    let target = b.nearest(s, b.sight(), 48.0);
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        return b.patrol(s);
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, s.pos.x);
    let dx = (t.x - s.pos.x).abs();
    // (Never longer by being roused: a jab is a jab.)
    if b.cd <= 0.0 && s.on_floor && dx <= ap.range {
        b.begin_windup(AttackId::Jab, ap.windup, t);
        return brake;
    }
    if b.blocked_ahead(s) || dx < ap.range * 0.7 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

fn pins(b: &mut EnemyBrain, s: &Sense) {
    let ap = &b.def.ai;
    let step = (std::f32::consts::PI - 2.0 * LOWEST) / f32::from(PINS - 1);
    for i in 0..PINS {
        let a = LOWEST + step * f32::from(i);
        let way = V2::new(a.cos(), -a.sin());
        b.events.push(BrainEvent::Fire {
            kind: ap.projectile,
            pos: s.pos - V2::new(0.0, FROM) + way * 9.0,
            vel: way * ap.bolt_speed,
            delay: 0.0,
        });
    }
}

/// Its pins are gone: open.
pub fn bare(b: &EnemyBrain) -> bool {
    b.mode == Mode::Recover && b.n == AttackId::Pins
}

/// A blow landed (`knock`: its push; harm over time has none).
pub(super) fn on_hit(b: &mut EnemyBrain, knock: V2) {
    if knock == V2::ZERO || bare(b) || b.n == AttackId::Pins && b.attacking() {
        return;
    }
    let since = std::mem::replace(&mut b.since_blow, 0.0);
    if since < ONE {
        // (The same moment as the last: that one counts from now.)
        return;
    }
    if since <= WITHIN {
        b.since_blow = WITHIN + 1.0;
        let aim = b.aim;
        b.begin_windup(AttackId::Pins, b.def.ai.swell_windup, aim);
    }
}
