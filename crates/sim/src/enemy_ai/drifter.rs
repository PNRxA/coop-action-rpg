//! **Drifter** (Dustkin): a ball of fluff that drifts along the floor. Hit it when it is thick.
//!
//! - Loose, a blow goes half through it ([`LOOSE_PCT`] % of its harm). In a light it is always thick.
//! - **Tumble**: it gathers itself (`Windup`, dark, eyes), then rolls (`Attack`) until its time is up or a
//!   wall or an edge stops it: jump it. `Recover`: it shakes loose again.
//! - From the gathering until it has shaken loose it takes everything. A blow that knocks it out of the
//!   roll leaves it shaking itself, thick yet.

use super::super::math::approach;
use super::{Archetype, AttackId, Drive, EnemyBrain, Mode, Sense};

/// What a blow does to it while it is loose, percent.
pub const LOOSE_PCT: i32 = 40;

/// Thick: a blow does all it can.
pub fn thick(b: &EnemyBrain) -> bool {
    b.in_light || matches!(b.mode, Mode::Windup | Mode::Attack | Mode::Recover)
}

/// Drawn (and struck) as the pale loose thing.
pub fn loose(b: &EnemyBrain) -> bool {
    b.def.archetype == Archetype::Drifter && b.alive() && !thick(b)
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let ap = &b.def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 700.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.charge_time;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 || b.blocked_ahead(s) {
                shake(b);
                return Drive::ground(0.0);
            }
            return Drive::ground(f32::from(b.facing) * ap.charge_speed);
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
        b.begin_windup(AttackId::Tumble, ap.windup, t);
        return brake;
    }
    if b.blocked_ahead(s) || dx < 22.0 {
        return brake;
    }
    Drive::ground(f32::from(b.facing) * b.chase_speed() * fast)
}

/// Shaking itself loose, whatever ended its roll.
pub(super) fn shake(b: &mut EnemyBrain) {
    b.mode = Mode::Recover;
    b.t = b.def.ai.recover_time;
}
