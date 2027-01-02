//! **Rebounder** (Castor): a footstool on wheels. It comes back.
//!
//! - **Run**: digs in (`Windup`), then charges (`Attack`). A wall, a gate or the end of its beam throws it
//!   back (`cd` = what is left of the bounce) and it comes again a little slower, `bounces` times (`k` = those
//!   left). Jump it; blows don't stop it.
//! - At the last one, when its time is up, or under a down-slash it tips over (`Stunned`): wheels in the
//!   air, harmless, extra damage.

use super::super::math::{V2, approach};
use super::{Archetype, AttackId, Drive, EnemyBrain, Mode, Sense, roller::from_above};

/// A bounce: against the wall, then thrown back (s).
pub const BOUNCE: f32 = 0.6;
/// (Long enough to come down from the hop over it and hop again: `every_move_of_the_eaves_is_answered`.)
const SQUASHED: f32 = 0.4;
/// Each time it is this much slower.
const SLOWER: f32 = 0.84;

/// Charging right now, or thrown back from a wall.
pub fn running(b: &EnemyBrain) -> bool {
    b.def.archetype == Archetype::Rebounder
        && b.alive()
        && b.mode == Mode::Attack
        && b.n == AttackId::Run
}

pub fn bouncing(b: &EnemyBrain) -> bool {
    running(b) && b.cd > 0.0
}

/// How fast it runs after the bounces it has had.
pub fn speed(b: &EnemyBrain) -> f32 {
    let had = b.def.ai.bounces.saturating_sub(b.k);
    b.def.ai.charge_speed * SLOWER.powi(i32::from(had))
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.k = ap.bounces;
                b.cd = 0.0;
                b.t = ap.charge_time;
            }
            return brake;
        }
        Mode::Attack => return run(b, s),
        Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return brake;
        }
        _ => {}
    }
    let target = b.nearest(s, b.sight(), 48.0);
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        return b.patrol(s);
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, s.pos.x);
    let dx = (t.x - s.pos.x).abs();
    if b.cd <= 0.0 && s.on_floor && dx <= b.reach() {
        b.begin_windup(AttackId::Run, ap.windup, t);
        return brake;
    }
    if b.blocked_ahead(s) || dx < 30.0 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

fn run(b: &mut EnemyBrain, s: &Sense) -> Drive {
    b.t -= s.dt;
    let on = |b: &EnemyBrain| Drive::ground(f32::from(b.facing) * speed(b));
    if b.cd > 0.0 {
        // (`cd` runs down in `EnemyBrain::tick`.) Squashed against it first; it was turned round when it struck.
        return if b.cd > BOUNCE - SQUASHED {
            Drive::ground(0.0)
        } else {
            on(b)
        };
    }
    let hit = b.blocked_ahead(s);
    if b.t <= 0.0 || hit && b.k == 0 {
        tip(b);
        return Drive::ground(0.0);
    }
    if hit {
        b.k -= 1;
        b.cd = BOUNCE;
        b.facing = -b.facing;
        return Drive::ground(0.0);
    }
    on(b)
}

/// Over it goes.
fn tip(b: &mut EnemyBrain) {
    b.mode = Mode::Stunned;
    b.k = 0;
    b.cd = 0.0;
    b.t = b.def.ai.stun_time;
}

pub(super) fn on_hit(b: &mut EnemyBrain, knock: V2) {
    if running(b) && from_above(knock) {
        tip(b);
    }
}
