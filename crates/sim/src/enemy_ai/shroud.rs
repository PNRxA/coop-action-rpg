//! **Shroud** (Swathe): one more piece of furniture under a sheet, until somebody is near.
//!
//! - `Idle` = hidden: rooted, harmless, no aggro (no fight music); the sheet breathes once in a while. A
//!   blow finds it out, from however far.
//! - Somebody within `range`, or a blow: it gets up (`Intro`, harmless yet) and walks after them.
//! - **Billow**: the sheet goes up (`Windup`), then comes down wide (`Attack`: the `strike` box to both
//!   sides, from `fire_at` on, when the cloth is on the floor): walk out from under it, or dash through.
//! - `Recover`: it lies flat, open: harmless, extra damage.
//! - With nobody about for `give_up` seconds it goes home and hides again.

use super::super::math::approach;
use super::{Archetype, AttackId, Drive, EnemyBrain, Mode, Sense};

/// Getting up takes this long (its `rise` row).
pub const RISE: f32 = 0.38;
/// How far above or below it somebody finds it out.
const LEVEL: f32 = 44.0;

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Intro => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
                b.t = 0.0;
            }
            return brake;
        }
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
            }
            return brake;
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
                b.t = 0.0;
                b.cd = ap.cooldown / fast;
            }
            return brake;
        }
        // (Roused by a shot from afar it is up, whatever it was.)
        Mode::Idle if !b.roused() => {
            b.aggro = false;
            if let Some(t) = b.nearest(s, ap.range, LEVEL) {
                b.face_toward(t.x, s.pos.x);
                rise(b);
            }
            return brake;
        }
        _ => {}
    }
    if b.mode == Mode::Idle {
        rise(b);
        return brake;
    }
    // Up and about: `t` counts how long nobody has been there.
    let target = b.nearest(s, b.sight(), 72.0);
    b.aggro = target.is_some();
    b.mode = Mode::Chase;
    let Some(t) = target else {
        b.t += dt;
        if b.t < ap.give_up {
            return brake;
        }
        // (Where it can't get home from, there it stands.)
        let on = b.walk_to(s, b.home.x);
        if on.is_none() || b.blocked_ahead(s) && b.t > ap.give_up * 2.0 {
            b.mode = Mode::Idle;
            b.t = 0.0;
            return brake;
        }
        return on.unwrap_or(brake);
    };
    b.t = 0.0;
    b.face_toward(t.x, s.pos.x);
    let dx = (t.x - s.pos.x).abs();
    if b.cd <= 0.0 && s.on_floor && dx <= ap.bite_range {
        b.begin_windup(AttackId::Billow, ap.windup, t);
        return brake;
    }
    if b.blocked_ahead(s) || dx < ap.bite_range * 0.6 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

fn rise(b: &mut EnemyBrain) {
    b.mode = Mode::Intro;
    b.n = AttackId::None;
    b.t = RISE;
}

/// Found out.
pub(super) fn on_hit(b: &mut EnemyBrain) {
    if b.mode == Mode::Idle {
        rise(b);
    }
}

/// Standing there as furniture. (Nothing gives it away but its breath.)
pub fn hidden(b: &EnemyBrain) -> bool {
    b.def.archetype == Archetype::Shroud && b.alive() && b.mode == Mode::Idle
}

/// The sheet is on the floor and not yet settled: it strikes.
pub(super) fn strikes(b: &EnemyBrain) -> bool {
    b.t <= b.def.ai.attack_time - b.def.ai.fire_at
}
