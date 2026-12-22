//! **Duelist** (Drowned Oarsman, and the Ferrymaster, its elite captain): a reader's fight.
//!
//! Two clearly posed attacks, picked by distance and habit ([`choose`]; never the same three
//! times running, `r` = its last two):
//!
//! - **Sweep** (oar held low and back): a long cut just over the floor. Jump it.
//! - **Overhead** (oar raised): a smash in front plus a short wave along the floor
//!   (`oar_wave`). Step well back or dash through it.
//! - **Throw** (the Ferrymaster: `ai.lamp` set): from afar he slings his ferry lamp in an arc.
//!   Strike it down, or deflect it back at him.
//!
//! After two attacks (`k`) it leans on its oar (`Recover`): the opening. Poised: you can't
//! interrupt it, only read it.

use super::super::math::{V2, approach};
use super::super::projectile::lob_velocity;
use super::defs::{AiParams, projectile_def};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

fn code(a: AttackId) -> u8 {
    match a {
        AttackId::Sweep => 1,
        AttackId::Overhead => 2,
        AttackId::Throw => 3,
        _ => 0,
    }
}

/// The attack for a target `dx` px away with the habit `r` (last attack in the low 2 bits, the
/// one before in the next 2), or `None` when it is out of reach.
pub(super) fn choose(ap: &AiParams, dx: f32, r: u8) -> Option<AttackId> {
    let (last, before) = (r & 3, (r >> 2) & 3);
    let worn = |a: AttackId| last == code(a) && before == code(a);
    if dx <= ap.sweep_range {
        return Some(if worn(AttackId::Sweep) {
            AttackId::Overhead
        } else {
            AttackId::Sweep
        });
    }
    if dx <= ap.over_range {
        return Some(if worn(AttackId::Overhead) {
            AttackId::Sweep
        } else {
            AttackId::Overhead
        });
    }
    (ap.lamp != 0 && dx <= ap.range && last != code(AttackId::Throw)).then_some(AttackId::Throw)
}

/// Seconds out of reach (after the cooldown) before the lamp may be thrown again.
const THROW_AGAIN: f32 = 2.5;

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
                b.t = ap.attack_time;
                match b.n {
                    AttackId::Overhead => wave(b, s.pos),
                    AttackId::Throw => throw(b, s.pos),
                    _ => {}
                }
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.r = ((b.r << 2) | code(b.n)) & 0xF;
                b.k += 1;
                if b.k >= 2 {
                    b.k = 0;
                    b.mode = Mode::Recover;
                    b.t = ap.recover_time / fast;
                } else {
                    b.mode = Mode::Idle;
                    b.cd = ap.combo_gap / fast;
                }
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
    let target = b.nearest(s, b.sight(), b.sight_y(56.0));
    b.aggro = target.is_some();
    let blocked = b.blocked_ahead(s);
    let Some(t) = target else {
        b.mode = Mode::Idle;
        b.k = 0;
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
    // Two throws never follow each other at once, but a player who keeps away gets another
    // after a while (`t` runs below zero as the wait).
    if b.r & 3 == code(AttackId::Throw) && b.cd <= 0.0 {
        b.t = b.t.min(0.0) - dt;
        if b.t <= -THROW_AGAIN {
            b.r = 0;
            b.t = 0.0;
        }
    }
    // Out of his oar's reach up on a ledge, or shot from afar: only the lamp gets there.
    let level = (t.y - s.pos.y).abs() < 56.0;
    let a = choose(ap, if level { dx } else { f32::INFINITY }, b.r).or_else(|| {
        (b.roused()
            && ap.lamp != 0
            && (!level || dx > ap.over_range)
            && (t - s.pos).length() <= b.reach())
        .then_some(AttackId::Throw)
    });
    if b.cd <= 0.0
        && let Some(a) = a
    {
        let w = match a {
            AttackId::Overhead => ap.over_windup,
            AttackId::Throw => ap.throw_windup,
            _ => ap.windup,
        };
        b.begin_windup(a, w, t);
        return brake;
    }
    // Walk up to where the sweep reaches.
    if dx > ap.sweep_range * 0.8 && !b.blocked_ahead(s) {
        return Drive::ground(f32::from(b.facing) * b.chase_speed() * fast);
    }
    brake
}

/// The overhead's short wave along the floor.
fn wave(b: &mut EnemyBrain, feet: V2) {
    let ap = &b.def.ai;
    let f = f32::from(b.facing);
    b.events.push(BrainEvent::Fire {
        kind: ap.projectile,
        pos: V2::new(feet.x + f * 40.0, feet.y),
        vel: V2::new(f * ap.shove_speed, 0.0),
        delay: 0.0,
    });
}

fn throw(b: &mut EnemyBrain, feet: V2) {
    let ap = &b.def.ai;
    let Some(p) = projectile_def(ap.lamp) else {
        return;
    };
    let from = b.muzzle(feet);
    let vel = lob_velocity(
        from,
        b.aim - V2::new(0.0, 8.0),
        p.gravity,
        ap.pace,
        ap.flight_min,
        ap.flight_max,
    );
    b.events.push(BrainEvent::Fire {
        kind: ap.lamp,
        pos: from,
        vel,
        delay: 0.0,
    });
}
