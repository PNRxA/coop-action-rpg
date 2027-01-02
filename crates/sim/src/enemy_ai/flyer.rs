//! **Flyer** (Gloam Moth): no gravity. `Idle` hovers along a lazy figure-eight above its home
//! (or drifts above a player it is waiting on); with the cooldown ready and a player in range it
//! locks the player's position and winds up (`Windup`, telegraph: it pulls back), then dives in a
//! straight line (`Attack`) until it reaches the floor/a wall or the dive time runs out, then
//! slowly rises back (`Recover`, the punish window).

use super::super::math::V2;
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

fn hover_point(b: &EnemyBrain, anchor: V2) -> V2 {
    let def = b.def;
    let ap = &def.ai;
    let c = b.clock;
    V2::new(
        anchor.x + ap.patrol_radius * (c * 0.55).sin(),
        anchor.y - ap.hover_height + ap.hover_amp * (c * 2.1).sin(),
    )
}

/// The row of a dive this way: it is drawn pointing where it goes.
pub(super) fn dive_row(way: V2) -> &'static str {
    let (along, down) = (way.x.abs(), way.y);
    if down < along * 0.4 {
        "dive_flat"
    } else if down > along * 1.15 {
        "dive_steep"
    } else {
        "dive"
    }
}

fn steer(from: V2, to: V2, max: f32) -> V2 {
    let d = to - from;
    let v = d * 2.5;
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            let dir = (b.aim - s.pos).normalized();
            if b.t <= 0.0 {
                let dist = (b.aim - s.pos).length();
                b.mode = Mode::Attack;
                b.n = AttackId::Dive;
                // Through the target point and a little beyond.
                b.t = (dist / ap.dive_speed + 0.2).min(ap.dive_time);
                b.aim = dir;
                return Drive::fly(dir * ap.dive_speed);
            }
            // Telegraph: rear back.
            return Drive::fly(dir * -22.0);
        }
        Mode::Attack => {
            b.t -= dt;
            let blocked = s.on_floor || s.wall != 0 || (s.on_ceiling && b.aim.y < 0.0);
            if b.t <= 0.0 || blocked {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                return Drive::fly(V2::ZERO);
            }
            return Drive::fly(b.aim * ap.dive_speed);
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            let to = hover_point(b, V2::new(s.pos.x, b.home.y));
            return Drive::fly(steer(s.pos, to, ap.rise_speed * fast));
        }
        _ => {}
    }
    let target = s
        .targets
        .iter()
        .copied()
        .filter(|t| {
            (*t - s.pos).length() < b.sight() && t.y > s.pos.y - 24.0f32.max(b.sight_y(0.0))
        })
        .min_by(|a, c| (*a - s.pos).length().total_cmp(&(*c - s.pos).length()));
    b.aggro = target.is_some();
    match target {
        Some(t) => {
            b.face_toward(t.x, s.pos.x);
            if b.cd <= 0.0 && (t - s.pos).length() < b.def.aggro {
                // Aim at the chest.
                let aim = t - V2::new(0.0, 12.0);
                b.begin_windup(AttackId::Dive, ap.windup, aim);
                return Drive::fly(V2::ZERO);
            }
            b.mode = Mode::Chase;
            let to = V2::new(t.x - f32::from(b.facing) * 30.0, t.y - ap.hover_height)
                + V2::new(0.0, ap.hover_amp * (b.clock * 2.1).sin());
            Drive::fly(steer(s.pos, to, b.chase_speed() * fast))
        }
        None => {
            b.mode = Mode::Idle;
            let to = hover_point(b, b.home);
            let v = steer(s.pos, to, b.def.speed * fast);
            if v.x.abs() > 2.0 {
                b.facing = if v.x > 0.0 { 1 } else { -1 };
            }
            Drive::fly(v)
        }
    }
}
