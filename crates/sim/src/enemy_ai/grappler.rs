//! **Grappler** (Reelhook): a squat line-thrower that drags you into its jaws.
//!
//! - Patrols; with a player in range it keeps a middling distance.
//! - **Hook**: `Windup` (a line from its arm to your chest), then it throws a barbed hook
//!   (`gale_hook` projectile, strikable: slash it out of the air). A hooked player is reeled
//!   toward it (the victim's client applies the pull: the projectile's `pull`). It braces while
//!   the line is out (`Attack`, `n` = Hook).
//! - **Bite**: anyone within `bite_range` afterwards (or who walks up to it) gets a quick
//!   telegraphed snap (`Windup` / `Attack`, `n` = Bite, a short lunge). Dash away from the
//!   pull, or hit it first: it isn't poised, a hit cancels either attack.
//! - `Recover` after a bite: the opening.

use super::super::math::{V2, approach};
use super::defs::projectile_def;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    // Within its ordinary sight up and down.
    let level = |t: V2| (t.y - s.pos.y).abs() < 72.0;
    let target = b.nearest(s, b.sight(), b.sight_y(72.0));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                if b.n == AttackId::Hook {
                    throw(b, s.pos);
                    b.t = ap.reel_time;
                } else {
                    b.t = ap.lunge_time;
                }
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.n == AttackId::Bite {
                if b.t <= 0.0 || b.blocked_ahead(s) {
                    b.mode = Mode::Recover;
                    b.t = ap.recover_time / fast;
                    return Drive::ground(0.0);
                }
                return Drive::ground(f32::from(b.facing) * ap.lunge_speed);
            }
            if b.t <= 0.0 {
                // Line reeled in: snap at whoever it dragged close.
                if let Some(t) = target
                    && (t.x - s.pos.x).abs() <= ap.bite_range * 1.4
                    && level(t)
                {
                    b.face_toward(t.x, s.pos.x);
                    b.begin_windup(AttackId::Bite, ap.bite_windup, t);
                } else {
                    b.mode = Mode::Recover;
                    b.t = ap.recover_time * 0.6 / fast;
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
    if dx <= ap.bite_range && level(t) && b.cd <= ap.cooldown * 0.5 {
        b.begin_windup(AttackId::Bite, ap.bite_windup, t);
        return brake;
    }
    // (Roused: as far as the line goes, up to a ledge too.)
    let far = b.roused() && (t - s.pos).length() <= b.reach();
    if b.cd <= 0.0 && ((dx <= ap.range && level(t)) || far) {
        b.begin_windup(AttackId::Hook, ap.windup, t - V2::new(0.0, 12.0));
        return brake;
    }
    // Close in to throwing range (never right up to you).
    if dx > ap.range * 0.8 && !blocked {
        return Drive::ground((t.x - s.pos.x).signum() * b.chase_speed() * fast);
    }
    brake
}

fn throw(b: &mut EnemyBrain, feet: V2) {
    let ap = &b.def.ai;
    if projectile_def(ap.projectile).is_none() {
        return;
    }
    let from = b.muzzle(feet);
    let dir = (b.aim - from).normalized();
    b.events.push(BrainEvent::Fire {
        kind: ap.projectile,
        pos: from,
        vel: dir * ap.hook_speed,
        delay: 0.0,
    });
}
