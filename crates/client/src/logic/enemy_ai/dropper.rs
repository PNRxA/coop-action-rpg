//! **Dropper** (Driplurk): hangs from a ceiling (`Idle` with a ceiling: hidden, harmless body).
//! When a player passes below it shivers (`Windup` with `n = Drop`, telegraph) and drops
//! (`Fall`). On the ground it hunts (`Prowl`): winds up (`Windup`, `n = Pounce`) and pounces in an
//! arc (`Attack`) a few times; when it has used its pounces or lost its target it walks back
//! under its spot and climbs up (`Climb`, `k = 1` while rising) to hang again. Without a ceiling
//! above its spawner it simply prowls.

use super::super::math::{V2, approach};
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    match b.mode {
        Mode::Idle | Mode::Chase if b.has_ceiling => {
            b.mode = Mode::Idle;
            let below = s.targets.iter().copied().find(|t| {
                (t.x - s.pos.x).abs() < ap.drop_range_x
                    && t.y > s.pos.y
                    && t.y - s.pos.y < ap.drop_range_y
            });
            b.aggro = below.is_some();
            if let Some(t) = below {
                b.face_toward(t.x, s.pos.x);
                b.begin_windup(AttackId::Drop, ap.drop_windup, t);
            }
            return hang(b);
        }
        Mode::Windup if b.n == AttackId::Drop => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Fall;
                b.n = AttackId::Drop;
                return Drive {
                    vy: Some(40.0),
                    ..Drive::ground(0.0)
                };
            }
            return hang(b);
        }
        Mode::Fall => {
            if s.on_floor {
                b.mode = Mode::Prowl;
                b.k = ap.pounces;
                b.t = ap.give_up;
                b.cd = 0.25;
            }
            return Drive::ground(0.0);
        }
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Pounce;
                b.t = 0.15;
                return Drive {
                    vy: Some(-ap.pounce_jump),
                    ..Drive::ground(f32::from(b.facing) * ap.pounce_speed_x)
                };
            }
            return Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 && s.on_floor {
                b.mode = Mode::Prowl;
                b.k = b.k.saturating_sub(1);
                b.cd = ap.cooldown / fast;
                b.t = ap.give_up;
                return Drive::ground(0.0);
            }
            return Drive::ground(f32::from(b.facing) * ap.pounce_speed_x);
        }
        Mode::Climb => return climb(b, s),
        _ => {}
    }
    // Prowl (also the default without a ceiling).
    b.mode = Mode::Prowl;
    let blocked = b.blocked_ahead(s);
    let target = b.nearest(s, def.aggro, 56.0);
    b.aggro = target.is_some();
    if let Some(t) = target {
        b.t = ap.give_up;
        b.face_toward(t.x, s.pos.x);
        let dx = (t.x - s.pos.x).abs();
        if b.cd <= 0.0 && dx < 110.0 && (b.k > 0 || !b.has_ceiling) && s.on_floor {
            b.begin_windup(AttackId::Pounce, ap.windup, t);
            return Drive::ground(0.0);
        }
        let v = if dx > 20.0 && !blocked {
            f32::from(b.facing) * def.chase_speed * fast
        } else {
            0.0
        };
        if b.k == 0 && b.has_ceiling {
            b.mode = Mode::Climb;
            b.k = 0;
        }
        return Drive::ground(v);
    }
    b.t -= dt;
    if b.has_ceiling && (b.t <= 0.0 || b.k == 0) {
        b.mode = Mode::Climb;
        b.k = 0;
        return Drive::ground(0.0);
    }
    // Wander around home.
    if blocked {
        b.facing = -b.facing;
    } else if (s.pos.x - b.home.x).abs() > 48.0 {
        b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
    }
    Drive::ground(f32::from(b.facing) * def.speed * 0.6 * fast)
}

fn hang(b: &mut EnemyBrain) -> Drive {
    Drive {
        snap: Some(b.home),
        ..Drive::hold()
    }
}

/// Walk back under the ceiling spot, then rise on a thread.
fn climb(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let def = b.def;
    let ap = &def.ai;
    let dx = b.home.x - s.pos.x;
    if b.k == 0 {
        if dx.abs() > 2.0 {
            b.facing = if dx > 0.0 { 1 } else { -1 };
            // Blocked by a wall on the way back: give up and just rise from here.
            if s.wall != 0 && s.wall == b.facing {
                b.k = 1;
            }
            let v = f32::from(b.facing) * def.speed.max(20.0) * b.speed_mul();
            return Drive::ground(if dx.abs() < v.abs() * s.dt {
                dx / s.dt
            } else {
                v
            });
        }
        b.k = 1;
    }
    // Rising.
    if s.pos.y <= b.home.y + 0.5 || s.on_ceiling {
        b.mode = Mode::Idle;
        b.k = 0;
        b.cd = 0.6;
        return hang(b);
    }
    let vy = -(ap.climb_speed.min((s.pos.y - b.home.y) / s.dt.max(1e-3)));
    Drive::fly(V2::new(dx.clamp(-1.0, 1.0) * 20.0, vy))
}
