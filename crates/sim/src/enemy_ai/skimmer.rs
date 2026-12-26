//! **Skimmer** (Galeshrike): a wind-riding raptor that punishes players in the air.
//!
//! - `Idle` / `Chase`: glides high above its home (or above the nearest player), out of easy
//!   reach of a grounded sword.
//! - The moment a player in range is **airborne** (jumping, falling, riding an updraft) and the
//!   cooldown is ready, it locks their altitude and swings out to the side (`Windup`, `n` =
//!   Rake: a horizontal warning line at that height), then rakes straight across at that
//!   height (`Attack`). Grounded players only draw a slower, lazier rake at head height every
//!   few cooldowns (`k` counts the skipped chances: every fourth).
//! - After a rake it sinks low and labours back up (`Recover`): the window to hit it.
//! - Hits interrupt it (not poised).

use super::super::math::V2;
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

/// How far to the side of the target the rake starts.
const LEAD: f32 = 96.0;

fn steer(from: V2, to: V2, max: f32) -> V2 {
    let v = (to - from) * 2.6;
    let l = v.length();
    if l > max { v * (max / l) } else { v }
}

fn perch(b: &EnemyBrain, anchor: V2) -> V2 {
    let ap = &b.def.ai;
    V2::new(
        anchor.x + ap.patrol_radius * (b.clock * 0.45).sin(),
        anchor.y - ap.hover_height + ap.hover_amp * (b.clock * 1.7).sin(),
    )
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            let side = if s.pos.x <= b.aim.x { -1.0 } else { 1.0 };
            let start = V2::new(b.aim.x + side * LEAD, b.aim.y);
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.n = AttackId::Rake;
                b.facing = if side < 0.0 { 1 } else { -1 };
                b.t = ap.rake_time;
                // Rake from wherever it got to, flat at the locked altitude.
                return Drive {
                    snap: ((s.pos - start).length() < 40.0).then_some(V2::new(s.pos.x, b.aim.y)),
                    ..Drive::fly(V2::new(f32::from(b.facing) * ap.rake_speed, 0.0))
                };
            }
            b.face_toward(b.aim.x, s.pos.x);
            let v = (start - s.pos) * (1.0 / b.t.max(0.12));
            let l = v.length();
            return Drive::fly(if l > 420.0 { v * (420.0 / l) } else { v });
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 || (s.wall != 0 && s.wall == b.facing) {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
                return Drive::fly(V2::new(f32::from(b.facing) * 40.0, 30.0));
            }
            return Drive::fly(V2::new(f32::from(b.facing) * ap.rake_speed, 0.0));
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown * 0.6 / fast;
            }
            // Labours back up, slowly.
            let to = perch(b, V2::new(s.pos.x, b.home.y));
            return Drive::fly(steer(s.pos, to, ap.rise_speed * fast));
        }
        _ => {}
    }
    let mut best: Option<(V2, bool)> = None;
    for (i, t) in s.targets.iter().enumerate() {
        let d = *t - s.pos;
        if d.x.abs() > b.sight() || d.y < -b.sight_y(60.0) || d.y > 220.0 {
            continue;
        }
        let air = s.airborne.get(i).copied().unwrap_or(false);
        let better = match best {
            None => true,
            // Airborne targets first, then the nearest.
            Some((p, a)) => (air && !a) || (air == a && d.length() < (p - s.pos).length()),
        };
        if better {
            best = Some((*t, air));
        }
    }
    b.aggro = best.is_some();
    let Some((t, air)) = best else {
        b.mode = Mode::Idle;
        b.k = 0;
        let to = perch(b, b.home);
        let v = steer(s.pos, to, def.speed * fast);
        if v.x.abs() > 2.0 {
            b.facing = if v.x > 0.0 { 1 } else { -1 };
        }
        return Drive::fly(v);
    };
    b.mode = Mode::Chase;
    b.face_toward(t.x, s.pos.x);
    if b.cd <= 0.0 && (t.x - s.pos.x).abs() <= def.aggro {
        // (Roused: whoever shoots at it stands out as much as a jumper.)
        if air || b.roused() {
            b.k = 0;
            b.begin_windup(AttackId::Rake, ap.windup, t - V2::new(0.0, 12.0));
            return Drive::fly(V2::ZERO);
        }
        // Grounded: only every few chances, a slower rake at head height.
        b.k = b.k.saturating_add(1);
        if b.k >= 4 {
            b.k = 0;
            b.begin_windup(AttackId::Rake, ap.windup * 1.5, t - V2::new(0.0, 20.0));
            return Drive::fly(V2::ZERO);
        }
        b.cd = ap.cooldown / fast;
    }
    // Shadow the target from above.
    let to = perch(
        b,
        V2::new(t.x - f32::from(b.facing) * 24.0, b.home.y.max(t.y)),
    );
    Drive::fly(steer(s.pos, to, b.chase_speed() * fast))
}
