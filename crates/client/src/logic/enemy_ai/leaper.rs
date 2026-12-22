//! **Leaper** (Thudkin): a squat plumb-bob on two stone feet.
//!
//! - Patrols, waddles after a player.
//! - **Bound**: squats and marks a spot (`Windup`, `aim` = the spot, fixed), then springs onto it
//!   in an arc (`Attack`, `t` = flight left: it steers so as to come down exactly there). Where it
//!   lands a short thud wave leaves both ways: be off the mark, and jump the wave.
//! - `Recover`: stuck in the floor by its point: harmless, extra damage.
//! - A hit while it squats (or in the air) knocks it out of the bound.

use super::super::math::{V2, approach};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense, rouse::GRAVITY};

/// It bounds at someone at most this far above it (a shooter further up: [`super::rouse`]).
const UP: f32 = 56.0;
const DOWN: f32 = 80.0;
/// Someone in the air is marked on the floor this far under them at most.
const FLOOR: f32 = 140.0;
/// The waves start this far from where it lands.
const WAVE_AT: f32 = 12.0;
/// Steering this fast at most.
const MAX_VX: f32 = 300.0;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t > 0.0 {
                return brake;
            }
            let d = b.aim - s.pos;
            let vy = (2.0 * GRAVITY * ((-d.y).max(0.0) + ap.arc)).sqrt();
            let fall = ap.arc + d.y.max(0.0);
            b.mode = Mode::Attack;
            b.t = vy / GRAVITY + (2.0 * fall / GRAVITY).sqrt();
            return Drive {
                vy: Some(-vy),
                ..steer(b, s)
            };
        }
        Mode::Attack => {
            b.t -= dt;
            if s.on_floor && s.vel.y >= 0.0 {
                for dir in [-1.0f32, 1.0] {
                    b.events.push(BrainEvent::Fire {
                        kind: ap.projectile,
                        pos: V2::new(s.pos.x + dir * WAVE_AT, s.pos.y),
                        vel: V2::new(dir * ap.shove_speed, 0.0),
                        delay: 0.0,
                    });
                }
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                return Drive::ground(0.0);
            }
            if b.t < -1.0 {
                // Fell past its mark: nothing to land on for a while.
                b.mode = Mode::Idle;
                b.cd = ap.cooldown;
            }
            return steer(b, s);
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
    let target = b.nearest(s, b.sight(), 96.0);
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
    let dx = (t.x - s.pos.x).abs();
    if b.cd <= 0.0
        && s.on_floor
        && dx <= b.reach()
        && let Some(mark) = mark(s, t)
    {
        b.begin_windup(AttackId::Bound, ap.windup, mark);
        return brake;
    }
    if blocked || dx < 20.0 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

/// Where a bound at `t` comes down: the floor under them, if it can get up there.
fn mark(s: &Sense, t: V2) -> Option<V2> {
    let y = match &s.footing {
        Some(f) => f.floor_below(t - V2::new(0.0, 1.0), FLOOR)?,
        None => t.y,
    };
    (-UP..=DOWN)
        .contains(&(y - s.pos.y))
        .then_some(V2::new(t.x, y))
}

/// Toward the mark, there when the flight is over.
fn steer(b: &EnemyBrain, s: &Sense) -> Drive {
    let vx = (b.aim.x - s.pos.x) / b.t.max(s.dt).max(0.02);
    Drive::ground(vx.clamp(-MAX_VX, MAX_VX))
}

/// The spot it is about to land on (its warning, on every client).
pub fn marked(b: &EnemyBrain) -> Option<V2> {
    (b.attacking() && b.n == AttackId::Bound).then_some(b.aim)
}
