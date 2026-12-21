//! Ground walkers.
//!
//! **Crawler** (Shellgrub): patrols around home, chases a player in aggro range, and in reach
//! winds up (`Windup`, telegraph) then lunges (`Attack`) and cools down.
//!
//! **Brute** (Stonehorn): patrols; a player level with it in sight makes it wind up (`Windup`),
//! then charge (`Attack`) until it hits a wall — `Stunned` (the punish window, extra damage) —
//! or runs out of steam and skids (`Recover`). Poised: hits don't stop it. Heavy knockback.

use super::super::math::approach;
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick_crawler(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Lunge;
                b.t = ap.lunge_time;
            }
            return Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 || b.blocked_ahead(s) {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return Drive::ground(f32::from(b.facing) * ap.lunge_speed);
        }
        _ => {}
    }
    let blocked = b.blocked_ahead(s);
    let target = b.nearest(s, b.def.aggro, 40.0);
    b.aggro = target.is_some();
    if let Some(t) = target
        && (t.x - s.pos.x).abs() <= ap.range
        && b.cd <= 0.0
    {
        b.face_toward(t.x, s.pos.x);
        let w = ap.windup;
        b.begin_windup(AttackId::Lunge, w, t);
        return Drive::ground(0.0);
    }
    let speed = match target {
        Some(t) if (t.x - s.pos.x).abs() > 4.0 => {
            b.mode = Mode::Chase;
            b.face_toward(t.x, s.pos.x);
            b.def.chase_speed
        }
        Some(_) => 0.0,
        None => {
            b.mode = Mode::Idle;
            if !blocked && (s.pos.x - b.home.x).abs() > 64.0 {
                b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
            }
            b.def.speed
        }
    };
    if blocked {
        if target.is_some() {
            // Waits at the edge for the player to come back.
            return Drive::ground(0.0);
        }
        b.facing = -b.facing;
    }
    Drive::ground(f32::from(b.facing) * speed * fast)
}

pub(super) fn tick_brute(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Charge;
                b.t = ap.charge_time;
            }
            return Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
        }
        Mode::Attack => {
            b.t -= dt;
            if s.wall != 0 && s.wall == b.facing {
                b.mode = Mode::Stunned;
                b.t = ap.stun_time;
                b.events.push(BrainEvent::Cue {
                    cue: Cue::WallStun,
                    arg: 0,
                });
                return Drive::ground(0.0);
            }
            if s.on_floor && s.ledge {
                // Digs its hooves in at the edge rather than charging into a pit.
                b.mode = Mode::Recover;
                b.t = ap.skid_time;
                return Drive::ground(0.0);
            }
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.skid_time;
            }
            return Drive::ground(f32::from(b.facing) * ap.charge_speed * fast);
        }
        Mode::Recover => {
            b.t -= dt;
            let decel = ap.charge_speed / ap.skid_time.max(0.05);
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return Drive::ground(approach(s.vel.x, 0.0, decel * dt));
        }
        Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown * 0.5 / fast;
            }
            return Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
        }
        _ => {}
    }
    let blocked = b.blocked_ahead(s);
    let target = b.nearest(s, b.def.aggro, 36.0);
    b.aggro = target.is_some();
    if let Some(t) = target {
        b.face_toward(t.x, s.pos.x);
        if b.cd <= 0.0 {
            b.begin_windup(AttackId::Charge, ap.windup, t);
            return Drive::ground(0.0);
        }
        b.mode = Mode::Chase;
        // Keep a little distance while recovering its breath.
        let dx = t.x - s.pos.x;
        let v = if dx.abs() > 60.0 && !blocked {
            f32::from(b.facing) * b.def.chase_speed * fast
        } else {
            0.0
        };
        return Drive::ground(v);
    }
    b.mode = Mode::Idle;
    if blocked {
        b.facing = -b.facing;
    } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
        b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
    }
    Drive::ground(f32::from(b.facing) * b.def.speed * fast)
}
