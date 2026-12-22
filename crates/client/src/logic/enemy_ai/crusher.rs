//! **Crusher** (Lodehulk): a giant of slumped lead that punishes hugging it.
//!
//! - Trudges after a player. Whoever is within `heft` px of its middle is heavy ([`weight_near`]:
//!   every client asks for its own player, from the replicated body alone; nothing is sent).
//! - **Press**: with someone close it raises both fists (`Windup`, long), then brings them down
//!   (`Attack`): a round burst (`press_ring`) on the ground and in the air. Hit, then step out.
//! - `Recover`: fists on the floor, the opening. Poised: hits don't stop it.

use super::super::math::{V2, approach};
use super::super::weight::HEAVY;
use super::{Archetype, AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

const CHEST: f32 = 13.0;
/// The pull grows to its full strength over this many px from its edge inward.
const EDGE: f32 = 8.0;

fn middle(b: &EnemyBrain, feet: V2) -> V2 {
    feet - V2::new(0.0, b.size().y / 2.0)
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    let mid = middle(b, s.pos);
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
                b.events.push(BrainEvent::Fire {
                    kind: ap.projectile,
                    pos: mid,
                    vel: V2::ZERO,
                    delay: 0.0,
                });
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
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return brake;
        }
        _ => {}
    }
    let target = b.nearest(s, b.sight(), 72.0);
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
    let close = s
        .targets
        .iter()
        .any(|t| (*t - V2::new(0.0, CHEST) - mid).length() <= ap.range);
    if b.cd <= 0.0 && close {
        b.begin_windup(AttackId::Press, ap.windup, mid);
        return brake;
    }
    if blocked || (t.x - s.pos.x).abs() < 26.0 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

/// The weight it (standing at `feet`) gives a player at `at`: 1 (none) to [`HEAVY`].
pub fn weight_near(b: &EnemyBrain, feet: V2, at: V2) -> f32 {
    if b.def.archetype != Archetype::Crusher || !b.alive() {
        return 1.0;
    }
    let d = (at - V2::new(0.0, CHEST) - middle(b, feet)).length();
    let k = ((b.def.ai.heft - d) / EDGE).clamp(0.0, 1.0);
    1.0 + (HEAVY - 1.0) * k
}
