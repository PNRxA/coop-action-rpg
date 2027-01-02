//! **Chimer** (Quarterjack): a clock's iron bellman. All of them strike together.
//!
//! - **Strike**: on the shared clock, every [`BEAT`] s, with somebody within `range`: arms up for the last
//!   [`RAISE`] s before the beat (`Windup`), then the hammer comes down in front (`strike` box) and a ring of
//!   sound runs along the floor both ways from it: jump it.
//! - **Shoulder**: between two strokes it marches up and shoves whoever is close (`strike_over` box), if that
//!   is over before its arms go up.
//! - Learn the beat, and the whole hall is safe at once. So a stroke comes on the beat or not at all, and
//!   never within the warning's length of the moment its arms went up, on the zone's own time, whatever holds
//!   it up, quickens it or moves the clock.

use super::super::math::{V2, approach};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// They strike this often (s), whenever the shared clock is a multiple of it.
pub const BEAT: f64 = 4.0;
/// Arms up this long before it.
pub const RAISE: f32 = 0.9;
/// A tick or two late is still in time; later it skips the stroke.
const LATE: f64 = 0.12;
/// The hammer hurts for this long from the stroke on.
const LANDS: f32 = 0.2;
/// The ring leaves the hammer this far in front of it.
const HAMMER: f32 = 34.0;

/// Seconds until the next beat.
pub fn until_beat(clock: f64) -> f64 {
    BEAT - clock.rem_euclid(BEAT)
}

/// The stroke it has its arms up for: when the clock says it falls, and since when (the zone's own seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stroke {
    at: f64,
    from: f64,
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match (b.mode, b.n) {
        (Mode::Windup, AttackId::Strike) => {
            raised(b, s);
            return brake;
        }
        (Mode::Windup, _) => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.bash_time;
            }
            return brake;
        }
        (Mode::Attack, n) => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = if n == AttackId::Strike {
                    ap.recover_time
                } else {
                    ap.combo_gap
                } / fast;
                return Drive::ground(0.0);
            }
            return if n == AttackId::Shoulder && !b.blocked_ahead(s) {
                Drive::ground(f32::from(b.facing) * ap.bash_speed)
            } else {
                Drive::ground(0.0)
            };
        }
        _ => {}
    }
    let target = b.nearest(s, b.sight(), 110.0);
    b.aggro = target.is_some();
    // Whatever else it was at: the beat comes first. (Too late for its whole warning: not this time.)
    let left = until_beat(s.clock);
    let whole = f64::from(RAISE * b.windup_mul);
    if (whole..=whole + LATE).contains(&left)
        && let Some(t) = target.filter(|t| (t.x - s.pos.x).abs() <= ap.range)
    {
        b.face_toward(t.x, s.pos.x);
        b.begin_windup(AttackId::Strike, left as f32 / b.windup_mul, t);
        b.stroke = Some(Stroke {
            at: s.clock + left,
            from: s.time,
        });
        return brake;
    }
    if b.mode == Mode::Recover {
        b.t -= dt;
        if b.t <= 0.0 {
            b.mode = Mode::Idle;
            b.cd = ap.cooldown / fast;
        }
        return brake;
    }
    let Some(t) = target else {
        b.mode = Mode::Idle;
        return b.patrol(s);
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, s.pos.x);
    let d = t - s.pos;
    let shove = ap.over_windup * b.windup_mul + ap.bash_time + 0.1;
    if b.cd <= 0.0
        && d.x.abs() <= ap.sweep_range
        && d.y.abs() < 40.0
        && left > whole + f64::from(shove)
    {
        b.begin_windup(AttackId::Shoulder, ap.over_windup, t);
        return brake;
    }
    if b.blocked_ahead(s) || d.x.abs() < ap.sweep_range * 0.8 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

/// Arms up: down on the beat.
fn raised(b: &mut EnemyBrain, s: &Sense) {
    let whole = f64::from(RAISE * b.stretch);
    // (One taken up in the middle has only `t`: as if its arms had gone up that long ago.)
    let left = f64::from(b.t);
    let k = *b.stroke.get_or_insert(Stroke {
        at: s.clock + left,
        from: s.time - (whole - left),
    });
    let left = (k.at - s.clock).max(whole - (s.time - k.from));
    let off = s.clock - k.at;
    // The clock was set back, or it was held up beyond the beat: this one doesn't come.
    if left > whole + LATE || left <= 0.0 && off > LATE {
        b.stroke = None;
        b.mode = Mode::Recover;
        b.t = 0.3;
        return;
    }
    b.t = left.max(0.0) as f32;
    if left > 0.0 {
        return;
    }
    b.stroke = None;
    b.mode = Mode::Attack;
    let ap = &b.def.ai;
    b.t = ap.attack_time;
    let hammer = s.pos.x + f32::from(b.facing) * HAMMER;
    for dir in [-1.0f32, 1.0] {
        b.events.push(BrainEvent::Fire {
            kind: ap.projectile,
            pos: V2::new(hammer + dir * 6.0, s.pos.y),
            vel: V2::new(dir * ap.shove_speed, 0.0),
            delay: 0.0,
        });
    }
}

/// The hammer is on its way down or on the floor.
pub(super) fn lands(b: &EnemyBrain) -> bool {
    b.t > b.def.ai.attack_time - LANDS
}
