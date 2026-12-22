//! **Blinker** (Lacuna, and the Assayer, its elite): a person-shaped hole that punishes distance.
//!
//! - **Step**: from afar it folds away (`Windup`, `aim` = the feet of the spot beside its target
//!   where a ring shows), then steps out there (`Attack`). Folded it can't be touched
//!   ([`folded`]); a hit before that keeps it here. It only steps where it can see and stand
//!   ([`spot`], from [`Sense::footing`]): never into rock, over a pit or through a closed gate, and
//!   the spot is looked at again the moment it steps.
//! - **Reave**: beside someone one posed cut (`Windup`, `Attack` with the `strike` box). Then it is
//!   solid and open (`Recover`: harmless, extra damage).
//! - The Assayer steps `steps` times (`k` = steps left) and every other time slings a weight
//!   instead (**Throw**, `r` = 1: that is next).

use super::super::math::{V2, approach};
use super::super::projectile::lob_velocity;
use super::defs::projectile_def;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

const CHEST: f32 = 14.0;
/// Folding takes this long: from then on it isn't there.
const FOLD: f32 = 0.3;
/// Stepping out: solid again this long before the end of it.
const SOLID: f32 = 0.12;
/// Someone in the air is met on the floor this far under them at most.
const FLOOR: f32 = 150.0;
/// On its level: it can cut them.
const LEVEL: f32 = 26.0;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    let center = s.pos - V2::new(0.0, b.size().y / 2.0);
    let near = s
        .targets
        .iter()
        .copied()
        .min_by(|p, q| (*p - s.pos).length().total_cmp(&(*q - s.pos).length()));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t > 0.0 {
                return brake;
            }
            b.mode = Mode::Attack;
            match b.n {
                AttackId::Step => {
                    b.t = ap.step_time;
                    // (A gate may have closed, a ledge may be gone.)
                    if s.footing.is_some_and(|f| f.holds(b.aim, b.size())) {
                        if let Some(t) = near {
                            b.face_toward(t.x, b.aim.x);
                        }
                        return Drive {
                            snap: Some(b.aim),
                            ..Drive::ground(0.0)
                        };
                    }
                    b.k = 0;
                }
                _ => b.t = ap.attack_time,
            }
            return brake;
        }
        Mode::Attack => {
            let before = b.t;
            b.t -= dt;
            // (The weight leaves its hand a moment into the throw.)
            let release = ap.attack_time - ap.fire_at;
            if b.n == AttackId::Throw && before > release && b.t <= release {
                throw(b, s.pos);
            }
            if b.t > 0.0 {
                return brake;
            }
            match b.n {
                AttackId::Step => {
                    b.r = u8::from(ap.lamp != 0);
                    b.k = b.k.saturating_sub(1);
                    if b.k > 0
                        && let Some(at) = near.and_then(|t| spot(b, s, t))
                    {
                        b.begin_windup(AttackId::Step, ap.step_windup, at);
                        return brake;
                    }
                    b.k = 0;
                    match near {
                        Some(t) if (t - s.pos).length() < ap.keep_away => {
                            b.face_toward(t.x, s.pos.x);
                            b.begin_windup(AttackId::Reave, ap.windup, t);
                        }
                        // Nobody there any more: open for a moment all the same.
                        _ => recover(b, 0.6 / fast),
                    }
                }
                AttackId::Throw => {
                    b.r = 0;
                    recover(b, 0.5 * ap.recover_time / fast);
                }
                _ => recover(b, ap.recover_time / fast),
            }
            return brake;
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
    let (sight, tall) = (b.sight(), b.sight_y(110.0));
    let target = near.filter(|t| {
        (*t - s.pos).length() <= sight
            && (t.y - s.pos.y).abs() <= tall
            && s.sees(center, *t - V2::new(0.0, CHEST))
    });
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
    let level = (t.y - s.pos.y).abs() <= LEVEL;
    if b.cd <= 0.0 && s.on_floor {
        if level && dx <= ap.range {
            b.begin_windup(AttackId::Reave, ap.windup, t);
            return brake;
        }
        if !level || dx >= ap.keep_away {
            let slings = ap.lamp != 0 && (t - s.pos).length() <= b.reach().max(ap.throw_range);
            let at = spot(b, s, t);
            if slings && (b.r == 1 || at.is_none()) {
                b.begin_windup(AttackId::Throw, ap.throw_windup, t);
                return brake;
            }
            if let Some(at) = at {
                b.k = ap.steps.max(1);
                b.begin_windup(AttackId::Step, ap.step_windup, at);
                return brake;
            }
        }
    }
    if blocked || dx < ap.range * 0.8 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

fn recover(b: &mut EnemyBrain, secs: f32) {
    b.mode = Mode::Recover;
    b.t = secs;
}

/// Where it steps out beside `t`: behind them if it can, on the floor they are over, with a clear
/// line to them. `None`: nowhere (or it doesn't know the ground).
fn spot(b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
    let f = s.footing?;
    let chest = t - V2::new(0.0, CHEST);
    let center = s.pos - V2::new(0.0, b.size().y / 2.0);
    if !f.clear(center, chest) {
        return None;
    }
    let y = f.floor_below(t - V2::new(0.0, 1.0), FLOOR)?;
    let side = if t.x >= s.pos.x { 1.0 } else { -1.0 };
    let d = b.def.ai.step_beside;
    [d, -d, d + 10.0, -d - 10.0, d - 8.0, 8.0 - d]
        .iter()
        .map(|o| V2::new(t.x + side * o, y))
        .find(|p| f.holds(*p, b.size()) && f.clear(*p - V2::new(0.0, CHEST), chest))
}

/// Roused by a shooter at `t`: whether it has a way to answer him (every other kind: yes).
pub(super) fn gets_to(b: &EnemyBrain, s: &Sense, t: V2) -> bool {
    b.def.archetype != super::Archetype::Blinker || b.def.ai.lamp != 0 || spot(b, s, t).is_some()
}

fn throw(b: &mut EnemyBrain, feet: V2) {
    let ap = &b.def.ai;
    let Some(p) = projectile_def(ap.lamp) else {
        return;
    };
    let from = b.muzzle(feet);
    let to = b.aim - V2::new(0.0, 8.0);
    let vel = lob_velocity(from, to, p.gravity, ap.pace, ap.flight_min, ap.flight_max);
    b.events.push(BrainEvent::Fire {
        kind: ap.lamp,
        pos: from,
        vel,
        delay: 0.0,
    });
}

fn stepping(b: &EnemyBrain) -> bool {
    b.alive() && b.def.archetype == super::Archetype::Blinker && b.n == AttackId::Step
}

/// Not there right now (between two places): nothing touches it.
pub fn folded(b: &EnemyBrain) -> bool {
    let ap = &b.def.ai;
    stepping(b)
        && match b.mode {
            Mode::Windup => b.t < ap.step_windup - FOLD,
            Mode::Attack => b.t > SOLID,
            _ => false,
        }
}

/// Where it is about to step out (its ring, on every client).
pub fn marked(b: &EnemyBrain) -> Option<V2> {
    (stepping(b) && b.mode == Mode::Windup).then_some(b.aim)
}
