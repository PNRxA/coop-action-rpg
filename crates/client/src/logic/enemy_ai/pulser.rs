//! **Pulser** (Knelljelly): a drifting bell that tolls.
//!
//! - Drifts around its home; with a player in range it comes closer in slow strokes (`Chase`:
//!   `t` = time left of the stroke, `aim` = where it is headed).
//! - **Toll**: within `range` it stops, swells and brightens (`Windup`, long), then tolls
//!   (`Attack`): a ring bursts around it (`knell_ring` projectile). Get out of the ring, or
//!   finish it first (poised: hits don't silence it).
//! - `Recover`: it hangs limp and sinks a little: the opening.

use super::super::math::V2;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// Chest height over a target's feet.
const CHEST: f32 = 14.0;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let center = s.pos - V2::new(0.0, b.size().y / 2.0);
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
                b.events.push(BrainEvent::Fire {
                    kind: ap.projectile,
                    pos: center,
                    vel: V2::ZERO,
                    delay: 0.0,
                });
            }
            return Drive::hold();
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
            }
            return Drive::hold();
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.t = 0.0;
                b.cd = ap.cooldown / fast;
            }
            return Drive::fly(V2::new(0.0, 8.0));
        }
        _ => {}
    }
    let target = s
        .targets
        .iter()
        .map(|t| *t - V2::new(0.0, CHEST))
        .filter(|t| (*t - center).length() <= def.aggro)
        .min_by(|a, c| (*a - center).length().total_cmp(&(*c - center).length()));
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        // Bob around home.
        let sway = V2::new(
            (b.clock * 0.6).sin() * ap.patrol_radius,
            (b.clock * 1.5).sin() * ap.hover_amp,
        );
        let v = b.home + sway - s.pos;
        let l = v.length();
        return Drive::fly(if l > def.speed {
            v * (def.speed / l)
        } else {
            v
        });
    };
    if b.mode != Mode::Chase {
        b.mode = Mode::Chase;
        b.t = 0.0;
    }
    b.face_toward(t.x, center.x);
    if b.cd <= 0.0 && (t - center).length() <= ap.range {
        b.begin_windup(AttackId::Toll, ap.windup, center);
        return Drive::hold();
    }
    b.t -= dt;
    if b.t <= 0.0 {
        b.t = ap.stroke_time;
        b.aim = t;
    }
    // A stroke: a push that dies away.
    let push = (b.t / ap.stroke_time.max(0.05)).clamp(0.0, 1.0);
    let to = b.aim - center;
    if to.length() < 12.0 {
        return Drive::hold();
    }
    Drive::fly(to.normalized() * (def.chase_speed * 2.0 * push * push * fast))
}
