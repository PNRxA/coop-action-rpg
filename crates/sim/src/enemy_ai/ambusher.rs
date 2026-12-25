//! **Ambusher** (Wicklure): a harbour lantern that isn't one.
//!
//! - `Idle` = the **disguise**: rooted on its post, harmless to touch, no aggro (no fight
//!   music). Spot it and hit it first: it isn't poised.
//! - **Snap**: with a player within `range` its flame gutters white (`Windup`, the target is
//!   locked), then the neck whips forward, low and long (`Attack`, the `strike` box in front).
//!   Hop over it or step back.
//! - `Recover`: it lies stretched out over the floor. Its neck can be hit too
//!   (`EnemyBrain::hurt_rect`) and it takes extra damage: the opening. Then it folds back into
//!   its disguise for `cooldown` seconds.

use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
            }
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
            }
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
        }
        _ => {
            b.mode = Mode::Idle;
            b.aggro = false;
            if b.cd <= 0.0
                && let Some(t) = b.nearest(s, ap.range, 40.0)
            {
                b.aggro = true;
                b.face_toward(t.x, s.pos.x);
                b.begin_windup(AttackId::Snap, ap.windup, t);
            }
        }
    }
    Drive::ground(0.0)
}

/// Folded up as a lantern (nothing gives it away but a flicker).
pub fn disguised(b: &EnemyBrain) -> bool {
    b.alive() && b.mode == Mode::Idle
}
