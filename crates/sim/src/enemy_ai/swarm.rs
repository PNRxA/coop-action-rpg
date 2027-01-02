//! **Swarm** (Sparkmite): tiny, fragile flyers placed in groups.
//!
//! - `Idle`: buzzes around its home. With a player in range (`Chase`) every mite circles the
//!   player on its own phase (spread by its home position), so a group surrounds you.
//! - Each mite darts on its own (jittered) cooldown: a short shiver (`Windup`, telegraph), a
//!   straight dart at the locked spot (`Attack`), then it drifts back (`Recover`).
//! - One hit kills one; their threat is the number.

use super::super::math::V2;
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

fn phase(b: &EnemyBrain) -> f32 {
    let h = super::defs::mix((b.home.x as i32 as u32).wrapping_mul(31) ^ (b.home.y as i32 as u32));
    (h % 1000) as f32 / 1000.0
}

/// The row of a dart this way: it is drawn pointing where it goes.
pub(super) fn dart_row(way: V2) -> &'static str {
    if way.y.abs() < way.x.abs() * 0.5 {
        "dart"
    } else if way.y > 0.0 {
        "dart_down"
    } else {
        "dart_up"
    }
}

fn steer(from: V2, to: V2, max: f32) -> V2 {
    let v = (to - from) * 3.0;
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let ph = phase(b);
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                let dir = (b.aim - s.pos).normalized();
                b.mode = Mode::Attack;
                b.n = AttackId::Dart;
                b.t = ap.dart_time;
                b.aim = dir;
                return Drive::fly(dir * ap.dart_speed);
            }
            // Shiver back a little.
            return Drive::fly((s.pos - b.aim).normalized() * 14.0);
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 || s.wall != 0 || s.on_floor || s.on_ceiling {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                return Drive::fly(V2::ZERO);
            }
            return Drive::fly(b.aim * ap.dart_speed);
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
                b.cd = ap.cooldown * (0.7 + 0.6 * ph) / fast;
            }
            return Drive::fly(s.vel * 0.9);
        }
        _ => {}
    }
    let target = s
        .targets
        .iter()
        .copied()
        .filter(|t| (*t - s.pos).length() < b.sight())
        .min_by(|a, c| (*a - s.pos).length().total_cmp(&(*c - s.pos).length()));
    b.aggro = target.is_some();
    let ang = b.clock * ap.orbit_speed + ph * std::f32::consts::TAU;
    match target {
        Some(t) => {
            if b.mode != Mode::Chase {
                // Just noticed you: don't all dart at once.
                b.mode = Mode::Chase;
                b.cd = b.cd.max(0.4 + 1.6 * ph);
            }
            b.face_toward(t.x, s.pos.x);
            let chest = t - V2::new(0.0, 14.0);
            if b.cd <= 0.0 && (t - s.pos).length() < def.aggro {
                b.begin_windup(AttackId::Dart, ap.windup, chest);
                return Drive::fly(V2::ZERO);
            }
            let to = chest
                + V2::new(
                    ang.cos() * ap.orbit_radius,
                    ang.sin() * ap.orbit_radius * 0.6 - 8.0,
                );
            Drive::fly(steer(s.pos, to, b.chase_speed() * fast))
        }
        None => {
            b.mode = Mode::Idle;
            let to = b.home
                + V2::new(
                    ang.cos() * ap.orbit_radius * 0.5,
                    ang.sin() * ap.orbit_radius * 0.3 - 20.0,
                );
            let v = steer(s.pos, to, def.speed * fast);
            if v.x.abs() > 2.0 {
                b.facing = if v.x > 0.0 { 1 } else { -1 };
            }
            Drive::fly(v)
        }
    }
}
