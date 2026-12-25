//! **Jetter** (Inkcuttle): a cuttle that shoots from range and leaves in a cloud.
//!
//! - Swims at about `keep_away` px from its target, a little above it.
//! - **InkSpit**: `Windup` (aim locked), then `shots` straight ink bolts in a short burst
//!   (`Attack`, `k` = bolts left, `cd` = time to the next). Strikable: slash them.
//! - **Jet**: when a player gets within `bite_range`, or hits it, it cringes (`Windup`) and
//!   jets away backward (`Attack`, `aim` = where to), leaving a lingering ink cloud where it
//!   was (hurts and chills). It has to spit again before it can jet again (`r` = 1: spent), so
//!   chase it down after a jet.

use super::super::math::{V2, approach};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

const CHEST: f32 = 14.0;
/// How far over its target it likes to swim.
const ABOVE: f32 = 26.0;
/// The cloud shows this long before it hurts.
const CLOUD_DELAY: f32 = 0.35;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let center = s.pos - V2::new(0.0, b.size().y / 2.0);
    let calm = Drive::fly(V2::new(
        approach(s.vel.x, 0.0, 500.0 * dt),
        approach(s.vel.y, 0.0, 500.0 * dt),
    ));
    let target = s
        .targets
        .iter()
        .map(|t| *t - V2::new(0.0, CHEST))
        .filter(|t| (*t - center).length() <= b.sight())
        .min_by(|a, c| (*a - center).length().total_cmp(&(*c - center).length()));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t > 0.0 {
                return calm;
            }
            b.mode = Mode::Attack;
            if b.n == AttackId::Jet {
                b.t = ap.dash_time;
                b.r = 1;
                // Straight away from whoever is closest, a little upward.
                let from = target.map_or(-f32::from(b.facing), |t| {
                    if center.x >= t.x { 1.0 } else { -1.0 }
                });
                b.facing = if from > 0.0 { -1 } else { 1 };
                b.aim = center + V2::new(from * 100.0, -30.0);
                b.events.push(BrainEvent::Fire {
                    kind: ap.cloud,
                    pos: center,
                    vel: V2::ZERO,
                    delay: CLOUD_DELAY,
                });
            } else {
                b.k = ap.shots.max(1);
                b.cd = 0.0;
                b.t = f32::from(b.k) * ap.shot_gap + 0.1;
            }
            return calm;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.n == AttackId::Jet {
                if b.t <= 0.0 {
                    b.mode = Mode::Idle;
                    b.cd = ap.cooldown * 0.5 / fast;
                }
                let u = (b.t / ap.dash_time.max(0.05)).clamp(0.0, 1.0);
                let dir = V2::new(-f32::from(b.facing) * 0.96, -0.28);
                return Drive::fly(dir * (ap.dart_speed * (0.35 + 0.65 * u)));
            }
            if b.k > 0 && b.cd <= 0.0 {
                b.k -= 1;
                b.cd = ap.shot_gap;
                spit(b, s.pos);
            }
            if b.t <= 0.0 && b.k == 0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                b.r = 0;
            }
            return calm;
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return calm;
        }
        _ => {}
    }
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        let sway = V2::new(
            (b.clock * 0.8).sin() * ap.patrol_radius,
            (b.clock * 1.9).sin() * ap.hover_amp,
        );
        let v = b.home + sway - s.pos;
        let l = v.length();
        if v.x.abs() > 6.0 {
            b.facing = if v.x > 0.0 { 1 } else { -1 };
        }
        return Drive::fly(if l > def.speed {
            v * (def.speed / l)
        } else {
            v
        });
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, center.x);
    let d = t - center;
    if d.length() <= ap.bite_range && b.r == 0 {
        start_jet(b, s.pos);
        return calm;
    }
    if b.cd <= 0.0 && d.length() <= b.reach() {
        b.begin_windup(AttackId::InkSpit, ap.windup, t);
        return calm;
    }
    // Hold the distance, a little above the target.
    let side = if d.x > 0.0 { -1.0 } else { 1.0 };
    let want = t + V2::new(side * ap.keep_away, -ABOVE);
    let v = want - center;
    let l = v.length();
    let max = b.chase_speed() * fast;
    Drive::fly(if l > 8.0 {
        v * (max.min(l * 2.0) / l)
    } else {
        V2::ZERO
    })
}

fn start_jet(b: &mut EnemyBrain, at: V2) {
    let w = b.def.ai.bite_windup;
    b.begin_windup(AttackId::Jet, w, at);
}

fn spit(b: &mut EnemyBrain, feet: V2) {
    let ap = &b.def.ai;
    let from = b.muzzle(feet);
    let dir = (b.aim - from).normalized();
    b.events.push(BrainEvent::Fire {
        kind: ap.projectile,
        pos: from,
        vel: dir * ap.bolt_speed,
        delay: 0.0,
    });
}

/// A hit landed (alive): it jets away if it still can. Returns false if the hit just stuns it.
pub(super) fn on_hit(b: &mut EnemyBrain) -> bool {
    if b.n == AttackId::Jet && matches!(b.mode, Mode::Windup | Mode::Attack) {
        return true;
    }
    if b.r != 0 {
        return false;
    }
    let at = b.home;
    start_jet(b, at);
    true
}
