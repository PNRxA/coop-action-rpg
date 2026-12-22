//! **Lobber** (Cinderpot): a walking kiln that keeps its distance.
//!
//! - Closer than `keep_away`: turns tail and scuttles off (unless cornered); beyond `range`:
//!   walks closer; in between, with the cooldown ready: locks the player's position and stokes
//!   up (`Windup`, telegraph), then lobs `shots` bombs in a spread around that spot, one after
//!   another (`Attack`, `k` = bombs left, `cd` = time to the next): don't stay in the middle.
//! - Hits interrupt the volley (it isn't poised).

use super::super::math::{V2, approach};
use super::super::projectile::lob_velocity;
use super::defs::projectile_def;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Lob;
                b.k = ap.shots.max(1) + u8::from(b.elite == super::Elite::Fast);
                b.r = 0;
                b.cd = 0.0;
                b.t = f32::from(b.k) * ap.shot_gap + 0.25;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.k > 0 && b.cd <= 0.0 {
                // Spread: centre, then alternating sides further out.
                let i = i32::from(b.r);
                let side = if i % 2 == 1 { -1.0 } else { 1.0 };
                let off = side * ((i + 1) / 2) as f32 * ap.spread;
                fire(b, s.pos, off);
                b.k -= 1;
                b.r = b.r.wrapping_add(1);
                b.cd = ap.shot_gap;
            }
            if b.t <= 0.0 && b.k == 0 {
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
    let target = s
        .targets
        .iter()
        .copied()
        .filter(|t| (t.x - s.pos.x).abs() < b.sight() && (t.y - s.pos.y).abs() < b.sight_y(120.0))
        .min_by(|a, c| (a.x - s.pos.x).abs().total_cmp(&(c.x - s.pos.x).abs()));
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        if b.blocked_ahead(s) {
            b.facing = -b.facing;
        } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
            b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
        }
        return Drive::ground(f32::from(b.facing) * def.speed * fast);
    };
    b.mode = Mode::Chase;
    let dx = t.x - s.pos.x;
    if dx.abs() < ap.keep_away {
        // Too close: run away from the player, if there's floor to run on.
        let away: i8 = if dx > 0.0 { -1 } else { 1 };
        b.facing = away;
        if !b.blocked_ahead(s) {
            return Drive::ground(f32::from(away) * b.chase_speed() * fast);
        }
        // Cornered: fight.
    }
    b.face_toward(t.x, s.pos.x);
    if b.cd <= 0.0 && dx.abs() <= b.reach() {
        b.begin_windup(AttackId::Lob, ap.windup, t);
        return brake;
    }
    if dx.abs() > b.reach() && !b.blocked_ahead(s) {
        return Drive::ground(dx.signum() * def.speed * fast);
    }
    brake
}

fn fire(b: &mut EnemyBrain, feet: V2, offset: f32) {
    let ap = &b.def.ai;
    let Some(def) = projectile_def(ap.projectile) else {
        return;
    };
    let from = b.muzzle(feet);
    let to = b.aim + V2::new(offset, -4.0);
    let vel = lob_velocity(from, to, def.gravity, ap.pace, ap.flight_min, ap.flight_max);
    b.events.push(BrainEvent::Fire {
        kind: ap.projectile,
        pos: from,
        vel,
        delay: 0.0,
    });
}
