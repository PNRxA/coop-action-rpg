//! **Sniper** (Glintwing): a winged spyglass that punishes standing far away.
//!
//! - Hangs high (`hover_height` over its target), and looks at the **farthest** player it can see
//!   ([`target`]). Nobody closer than `keep_away` is ever shot: get under it and it is helpless.
//! - **Glint**: a thin line follows its target (`Windup`, `aim`), stands still for the last
//!   [`LOCK`] s, then one fast star-bolt flies along it (`Attack`). Strikable. If its spot has
//!   become point blank by then, it doesn't shoot.
//! - `Recover`: spent, it sinks to head height: hit it now. A hit while it aims does the same.

use super::super::math::{V2, approach};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// The line stands still this long before the bolt.
pub const LOCK: f32 = 0.45;
const CHEST: f32 = 14.0;
/// Spent, it hangs this far over the floor.
const LOW: f32 = 22.0;

/// Whom it aims at from `from` (its lens): the farthest chest in sight, never one within
/// `keep_away`.
fn target(b: &EnemyBrain, s: &Sense, from: V2, reach: f32) -> Option<V2> {
    s.targets
        .iter()
        .map(|t| *t - V2::new(0.0, CHEST))
        .filter(|c| {
            let d = (*c - from).length();
            d >= b.def.ai.keep_away && d <= reach && s.sees(from, *c)
        })
        .max_by(|a, c| (*a - from).length().total_cmp(&(*c - from).length()))
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let center = s.pos - V2::new(0.0, b.size().y / 2.0);
    let calm = Drive::fly(V2::new(
        approach(s.vel.x, 0.0, 400.0 * dt),
        approach(s.vel.y, 0.0, 400.0 * dt),
    ));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t > LOCK {
                // Whoever is on the line stays on it; it doesn't look elsewhere.
                let on = s
                    .targets
                    .iter()
                    .map(|t| *t - V2::new(0.0, CHEST))
                    .min_by(|p, q| (*p - b.aim).length().total_cmp(&(*q - b.aim).length()));
                if let Some(c) = on.filter(|c| (*c - b.aim).length() < 60.0) {
                    b.aim = c;
                    b.face_toward(c.x, center.x);
                }
            }
            if b.t > 0.0 {
                return calm;
            }
            if (b.aim - center).length() < ap.keep_away * 0.75 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown * 0.5;
                return calm;
            }
            b.mode = Mode::Attack;
            b.t = ap.attack_time;
            let from = b.muzzle(s.pos);
            b.events.push(BrainEvent::Fire {
                kind: ap.projectile,
                pos: from,
                vel: (b.aim - from).normalized() * ap.bolt_speed,
                delay: 0.0,
            });
            return calm;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
            }
            return calm;
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            let low = floor(s) - LOW;
            let vy = ((low - s.pos.y) * 4.0).clamp(-ap.rise_speed, ap.sink_speed);
            return Drive::fly(V2::new(approach(s.vel.x, 0.0, 200.0 * dt), vy));
        }
        _ => {}
    }
    let sight = b.sight();
    let seen = s
        .targets
        .iter()
        .copied()
        .filter(|t| (*t - s.pos).length() <= sight && s.sees(center, *t - V2::new(0.0, CHEST)));
    let near = seen.min_by(|p, q| (*p - s.pos).length().total_cmp(&(*q - s.pos).length()));
    b.aggro = near.is_some();
    let Some(near) = near else {
        b.mode = Mode::Idle;
        let sway = V2::new(
            (b.clock * 0.5).sin() * ap.patrol_radius,
            (b.clock * 1.6).sin() * ap.hover_amp,
        );
        let v = fly_to(b.home + sway - s.pos, def.speed);
        if v.x.abs() > 4.0 {
            b.facing = if v.x > 0.0 { 1 } else { -1 };
        }
        return Drive::fly(v);
    };
    b.mode = Mode::Chase;
    let far = target(b, s, center, b.reach().max(sight));
    let look = far.unwrap_or(near);
    b.face_toward(look.x, center.x);
    if b.cd <= 0.0
        && let Some(c) = target(b, s, center, b.reach())
    {
        b.begin_windup(AttackId::Glint, ap.windup, c);
        return calm;
    }
    // Over everyone's heads, away from whoever is close, nearer to whoever is out of reach.
    let dx = near.x - s.pos.x;
    let away = if dx > 0.0 { -1.0 } else { 1.0 };
    let x = if dx.abs() < ap.keep_away {
        s.pos.x + away * 40.0
    } else if far.is_some_and(|c| (c - center).length() > b.reach() * 0.9) {
        look.x
    } else {
        s.pos.x
    };
    let y = near.y - ap.hover_height + ap.hover_amp * (b.clock * 1.6).sin();
    Drive::fly(fly_to(V2::new(x, y) - s.pos, b.chase_speed() * fast))
}

fn fly_to(d: V2, max: f32) -> V2 {
    let v = d * 2.0;
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}

/// The floor it sinks toward: the one under it, else where the nearest player stands.
fn floor(s: &Sense) -> f32 {
    s.footing
        .and_then(|f| f.floor_below(s.pos, 400.0))
        .or_else(|| {
            s.targets
                .iter()
                .min_by(|a, b| (a.x - s.pos.x).abs().total_cmp(&(b.x - s.pos.x).abs()))
                .map(|t| t.y)
        })
        .unwrap_or(s.pos.y + LOW)
}
