//! **Summoner** (Hushpiper): a gaunt piper that calls the chasm's hushmotes to fight for it.
//!
//! - Keeps its distance like the Cinderpot (backs away from players closer than `keep_away`).
//! - **Conjure**: with a player in range and the cooldown ready it raises its pipe and plays
//!   (`Windup`, telegraph), then wakes up to `summons` dormant minions placed near it in the
//!   zone (`enemy hushmote summon` spawners; `BrainEvent::Summon`), one more per two extra
//!   players. They burst out of its pipe. Kill the piper and no more come.
//! - **Hush**: cornered (a player within `bite_range`), it slams the pipe down: a telegraphed
//!   burst around it (`hush_pulse` projectile).
//! - Fragile and not poised: a hit cancels its tune.

use super::super::math::{V2, approach};
use super::defs::projectile_def;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// Minions a conjure wakes with `players` in the zone.
pub fn summon_count(base: u8, players: u32) -> u8 {
    (u32::from(base.max(1)) + players.saturating_sub(1) / 2).min(4) as u8
}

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
                b.t = ap.attack_time;
                if b.n == AttackId::Conjure {
                    b.events.push(BrainEvent::Summon {
                        count: summon_count(ap.summons, b.players),
                    });
                } else if projectile_def(ap.projectile).is_some() {
                    b.events.push(BrainEvent::Fire {
                        kind: ap.projectile,
                        pos: s.pos - V2::new(0.0, 10.0),
                        vel: V2::ZERO,
                        delay: 0.0,
                    });
                }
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
    let target = b.nearest(s, b.sight(), b.sight_y(96.0));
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
    if dx.abs() <= ap.bite_range && (t.y - s.pos.y).abs() < 96.0 && b.k == 0 {
        // Cornered: the hush (once per approach; `k` re-arms when you back off).
        b.face_toward(t.x, s.pos.x);
        b.k = 1;
        b.begin_windup(AttackId::Hush, ap.bite_windup, s.pos);
        return brake;
    }
    if dx.abs() > ap.bite_range * 1.8 {
        b.k = 0;
    }
    if b.cd <= 0.0 && dx.abs() <= b.reach() {
        b.face_toward(t.x, s.pos.x);
        b.begin_windup(AttackId::Conjure, ap.windup, t);
        return brake;
    }
    if dx.abs() < ap.keep_away {
        let away: i8 = if dx > 0.0 { -1 } else { 1 };
        b.facing = away;
        if !b.blocked_ahead(s) {
            return Drive::ground(f32::from(away) * b.chase_speed() * fast);
        }
    }
    b.face_toward(t.x, s.pos.x);
    brake
}
