//! **Warden** (Cairnwarden): stone-masked wind-keepers that come in pairs.
//!
//! - Like the Anvilback its ward turns aside sideways hits from the front, but while its
//!   partner (another warden) stands within `link_range`, their wards **link** (`r` = 1, a
//!   visible tether): then sideways hits from *either* side are turned aside. Split them (lure
//!   one away; they each chase their own target), strike from above or below (pogo, up-slash),
//!   or punish the opening after a shove.
//! - Without a target it drifts back toward its partner; with one, it advances shoulder to
//!   shoulder (it won't walk out of the link to chase you).
//! - **Shove**: `Windup` (the ward raised, a gust gathering), then a short-range wall of wind
//!   rolls forward along the floor (`gust_shove` projectile: little damage, a big push),
//!   `Recover` with its guard down: hits land from any side.

use super::super::math::{V2, approach};
use super::defs::projectile_def;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// The link: a living partner close by (`r` = 1).
pub(super) fn link(b: &mut EnemyBrain, s: &Sense) -> Option<V2> {
    let range = b.def.ai.link_range;
    let partner = s
        .partner
        .filter(|p| (p.x - s.pos.x).abs() <= range && (p.y - s.pos.y).abs() < 48.0);
    b.r = u8::from(partner.is_some());
    partner
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    let partner = link(b, s);
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Shove;
                b.t = ap.attack_time;
                shove(b, s.pos);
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
    let blocked = b.blocked_ahead(s);
    let target = b.nearest(s, b.sight(), 48.0);
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        // Drift back toward the partner, else patrol.
        if let Some(p) = s.partner
            && (p.x - s.pos.x).abs() > ap.link_range * 0.6
        {
            b.face_toward(p.x, s.pos.x);
            if !blocked {
                return Drive::ground(f32::from(b.facing) * def.speed * fast);
            }
        }
        if blocked {
            b.facing = -b.facing;
        } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
            b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
        }
        return Drive::ground(f32::from(b.facing) * def.speed * 0.5 * fast);
    };
    b.mode = Mode::Chase;
    let dx = t.x - s.pos.x;
    // Turns slowly toward a target behind it (like the Anvilback): `t` = turn progress.
    if dx * f32::from(b.facing) < 0.0 && dx.abs() > 2.0 {
        b.t += dt * fast;
        if b.t >= ap.turn_time {
            b.facing = -b.facing;
            b.t = 0.0;
        }
        return brake;
    }
    b.t = 0.0;
    if dx.abs() <= ap.range && b.cd <= 0.0 {
        b.begin_windup(AttackId::Shove, ap.windup, t);
        return brake;
    }
    // Advance, but not out of the link.
    let leaving = partner.is_some_and(|p| {
        let next = s.pos.x + f32::from(b.facing) * 8.0;
        (p.x - next).abs() > ap.link_range * 0.9
    });
    if dx.abs() > ap.range * 0.7 && !blocked && !leaving {
        return Drive::ground(f32::from(b.facing) * b.chase_speed() * fast);
    }
    brake
}

fn shove(b: &mut EnemyBrain, feet: V2) {
    let ap = &b.def.ai;
    if projectile_def(ap.projectile).is_none() {
        return;
    }
    b.events.push(BrainEvent::Fire {
        kind: ap.projectile,
        pos: V2::new(feet.x + f32::from(b.facing) * 14.0, feet.y),
        vel: V2::new(f32::from(b.facing) * ap.shove_speed, 0.0),
        delay: 0.0,
    });
}
