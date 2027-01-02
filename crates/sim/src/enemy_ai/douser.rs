//! **Douser** (Douser): a candle-snuffer on two thin legs that puts out lamps nobody minds.
//!
//! - **Cap**: a burning wakelamp with nobody beside it, on its floor and in its sight, comes before any
//!   player: it walks there, holds its cone out (`Windup`, `aim` = the lamp, a ring closes round it) and
//!   puts it on. The lamp stays out until somebody strikes the cone off or `cap_secs` have passed.
//!   Whoever strikes it meanwhile saves the lamp.
//! - **Drop**: with no lamp to go for it hops onto a marked spot under a player (`Windup`, `aim` = the
//!   spot, fixed; `Attack`, `k` = 1 once it is down: only then the rim hurts to either side).
//! - After either it is tired for a moment (`Recover`; after a hop stuck under its own cone, open).

use super::super::daylight::{Daylight, LampState};
use super::super::math::{V2, approach};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense, rouse::GRAVITY};

/// How near it goes to a lamp to cap it (its middle to the lamp's), and how far off its level one may be.
const AT_LAMP: f32 = 16.0;
const LEVEL: f32 = 20.0;
/// It hops at someone at most this far above or below it; someone in the air is marked on the floor this
/// far under them.
const UP: f32 = 48.0;
const DOWN: f32 = 64.0;
const FLOOR: f32 = 140.0;
const MAX_VX: f32 = 260.0;
/// Its cone is down: the rim hurts for so long (s).
const RIM: f32 = 0.12;
/// It sits on the lamp for this long before it goes on.
const SITS: f32 = 0.5;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match (b.mode, b.n) {
        (Mode::Windup, AttackId::Cap) => {
            // (Gone out by itself, or somebody else was quicker.)
            let lamp = burning(s.light, usize::from(b.w));
            if lamp.is_none() {
                b.mode = Mode::Idle;
                b.cd = 0.4;
                return brake;
            }
            b.t -= dt;
            if b.t <= 0.0 {
                b.events.push(BrainEvent::CapLamp {
                    lamp: b.w,
                    secs: ap.cap_secs,
                    blows: 1,
                });
                b.mode = Mode::Attack;
                b.t = SITS;
            }
            return brake;
        }
        (Mode::Windup, _) => {
            b.t -= dt;
            if b.t > 0.0 {
                return brake;
            }
            let d = b.aim - s.pos;
            let vy = (2.0 * GRAVITY * ((-d.y).max(0.0) + ap.arc)).sqrt();
            let fall = ap.arc + d.y.max(0.0);
            b.mode = Mode::Attack;
            b.k = 0;
            b.t = vy / GRAVITY + (2.0 * fall / GRAVITY).sqrt();
            return Drive {
                vy: Some(-vy),
                ..steer(b, s)
            };
        }
        (Mode::Attack, AttackId::Cap) => {
            b.t -= dt;
            if b.t <= 0.0 {
                tired(b);
            }
            return brake;
        }
        (Mode::Attack, _) => {
            b.t -= dt;
            if b.k == 1 {
                if b.t <= 0.0 {
                    b.k = 0;
                    tired(b);
                }
                return Drive::ground(0.0);
            }
            if s.on_floor && s.vel.y >= 0.0 {
                b.k = 1;
                b.t = RIM;
                return Drive::ground(0.0);
            }
            if b.t < -1.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown;
            }
            return steer(b, s);
        }
        (Mode::Recover, _) => {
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
    if let Some((i, at)) = lamp(b, s) {
        b.mode = Mode::Chase;
        b.face_toward(at.x, s.pos.x);
        if (at.x - s.pos.x).abs() > AT_LAMP {
            return if b.blocked_ahead(s) {
                brake
            } else {
                Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
            };
        }
        if b.cd <= 0.0 && s.on_floor {
            b.w = i as u8;
            b.begin_windup(AttackId::Cap, ap.cap_windup, at);
        }
        return brake;
    }
    let Some(t) = target else {
        b.mode = Mode::Idle;
        return b.patrol(s);
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, s.pos.x);
    let dx = (t.x - s.pos.x).abs();
    if b.cd <= 0.0
        && s.on_floor
        && dx <= b.reach()
        && let Some(mark) = mark(s, t)
    {
        b.begin_windup(AttackId::Snuff, ap.windup, mark);
        return brake;
    }
    if b.blocked_ahead(s) || dx < 24.0 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

fn burning(day: Option<&Daylight>, i: usize) -> Option<(V2, bool)> {
    let l = day?.lamps().get(i)?;
    match l.state() {
        LampState::Burning { held, .. } => Some((l.at, held)),
        _ => None,
    }
}

/// The nearest burning lamp nobody is beside that it can walk to.
fn lamp(b: &EnemyBrain, s: &Sense) -> Option<(usize, V2)> {
    let all = s.light?.lamps().len();
    (0..all)
        .filter_map(|i| Some((i, burning(s.light, i)?)))
        .filter(|(_, (_, held))| !held)
        .map(|(i, (at, _))| (i, at))
        .filter(|(_, at)| {
            (at.x - s.pos.x).abs() <= b.def.ai.lamp_sight && (at.y - s.pos.y).abs() <= LEVEL
        })
        .filter(|(_, at)| s.footing.is_none_or(|f| f.walks(s.pos, at.x, b.size())))
        .min_by(|a, c| (a.1.x - s.pos.x).abs().total_cmp(&(c.1.x - s.pos.x).abs()))
}

fn tired(b: &mut EnemyBrain) {
    b.mode = Mode::Recover;
    b.t = b.def.ai.recover_time / b.speed_mul();
}

/// Where a hop at `t` comes down: the floor under them, if it gets there.
fn mark(s: &Sense, t: V2) -> Option<V2> {
    let y = match &s.footing {
        Some(f) => f.floor_below(t - V2::new(0.0, 1.0), FLOOR)?,
        None => t.y,
    };
    (-UP..=DOWN)
        .contains(&(y - s.pos.y))
        .then_some(V2::new(t.x, y))
}

fn steer(b: &EnemyBrain, s: &Sense) -> Drive {
    let vx = (b.aim.x - s.pos.x) / b.t.max(s.dt).max(0.02);
    Drive::ground(vx.clamp(-MAX_VX, MAX_VX))
}

/// The spot it is about to drop on (its warning, on every client).
pub fn marked(b: &EnemyBrain) -> Option<V2> {
    (b.attacking() && b.n == AttackId::Snuff && b.k == 0 && b.phase != super::rouse::LEAP)
        .then_some(b.aim)
}

/// The feet of the lamp it is about to cap, and how much of its warning is over (0..1).
pub fn capping(b: &EnemyBrain) -> Option<(V2, f32)> {
    (b.winding_up() && b.n == AttackId::Cap).then(|| {
        let whole = b.def.ai.cap_windup * b.stretch;
        (b.aim, (1.0 - b.t / whole.max(0.01)).clamp(0.0, 1.0))
    })
}
