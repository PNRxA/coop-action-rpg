//! **Boss, agile style** (Kilnwraith): a fast fire spirit that never stands still, in contrast
//! to the Lantern Colossus's slow slams. Shares the boss framework in `boss.rs` (dormant until a
//! player is near, intro, HP-threshold phases, stagger meter, wipe reset, player scaling) and
//! adds its own moves, picked from the phase's pattern (`ai.boss.patterns`):
//!
//! - **Dash**: crouches (`Windup`), then streaks across the arena (`Attack`), leaving a trail of
//!   flames on the floor; from phase 3 it dashes back again (`k` = dashes left). Jump it.
//! - **Leap**: rises above the locked spot while a marker glows on the floor (`Windup`), then
//!   dives onto it (`Attack`): a burst and two fire waves along the floor.
//! - **Fan**: a fan of ember bolts at a player (more bolts per phase / extra player).
//! - **Perch**: springs to a wall high up (`Windup`) and shoots bolts down one by one.
//!
//! After each move it lands and recovers (`Recover`, the opening). Between moves it keeps a
//! little distance from its target, inside the arena (`arena_half` around home).

use super::super::math::{V2, approach};
use super::boss::{pattern_attack, per_phase, phase_speed, start_fight};
use super::defs::projectile_id;
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense, afterlit, rouse};

/// Shortest telegraph the speed-ups may produce.
const MIN_WINDUP: f32 = 0.4;

/// `k` of a leap onto someone who shoots from up on a ledge (else 1).
const HIGH_LEAP: u8 = 2;

/// The height a leap comes down on: the arena's floor, or the ledge of a shooter up there.
pub fn leap_ground(b: &EnemyBrain) -> f32 {
    if b.n == AttackId::Leap && b.k == HIGH_LEAP {
        b.aim.y
    } else {
        b.home.y
    }
}

pub(super) fn windup_for(b: &EnemyBrain, attack: AttackId, sp: f32) -> f32 {
    let bp = &b.def.ai.boss;
    let w = match attack {
        AttackId::Dash => bp.dash_windup,
        AttackId::Leap => bp.leap_windup,
        AttackId::Perch => bp.perch_windup,
        _ => bp.fan_windup,
    };
    (w / sp.sqrt()).max(MIN_WINDUP)
}

fn fall(s: &Sense, dt: f32) -> Drive {
    Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt))
}

/// Flies toward `to`, arriving in about `t` seconds.
fn glide(s: &Sense, to: V2, t: f32) -> Drive {
    let v = (to - s.pos) * (1.0 / t.max(s.dt).max(0.016));
    let l = v.length();
    Drive::fly(if l > 900.0 { v * (900.0 / l) } else { v })
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let bp = &def.ai.boss;
    let sp = phase_speed(b);
    let nearest = s
        .targets
        .iter()
        .copied()
        .filter(|t| (t.y - s.pos.y).abs() < b.boss_sight_y(220.0))
        .min_by(|a, c| (a.x - s.pos.x).abs().total_cmp(&(c.x - s.pos.x).abs()));
    b.aggro = nearest.is_some();
    let stop = fall(s, dt);

    if b.phase == 0 {
        b.mode = Mode::Idle;
        if let Some(t) = nearest
            && (t.x - b.home.x).abs() < bp.trigger_range
        {
            b.face_toward(t.x, s.pos.x);
            start_fight(b);
        }
        return stop;
    }
    if nearest.is_none() {
        b.lonely_t += dt;
        if b.lonely_t >= bp.reset_after {
            b.hp = b.max_hp;
            b.reset_state();
            b.events.push(BrainEvent::Cue {
                cue: Cue::Reset,
                arg: 0,
            });
            return Drive {
                snap: Some(b.home),
                ..Drive::ground(0.0)
            };
        }
    } else {
        b.lonely_t = 0.0;
    }
    if let Some(d) = afterlit::tick(b, s) {
        return d;
    }

    match b.mode {
        Mode::Intro | Mode::PhaseShift | Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = 0.5 / sp;
            }
            stop
        }
        Mode::Windup => windup(b, s, sp),
        Mode::Attack => attack(b, s, sp),
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 && s.on_floor {
                b.mode = Mode::Idle;
                let per = (1.0 - bp.cooldown_per_player * b.players.saturating_sub(1) as f32)
                    .clamp(0.6, 1.0);
                b.cd = afterlit::pause(b, def.ai.cooldown / sp * per);
            }
            stop
        }
        _ => {
            b.mode = Mode::Idle;
            let Some(t) = nearest else {
                return stop;
            };
            b.face_toward(t.x, s.pos.x);
            if b.cd <= 0.0 && s.on_floor {
                if afterlit::choose(b, t, s.pos, sp) {
                    return Drive::ground(0.0);
                }
                let attack = match pattern_attack(bp, b.phase, b.r) {
                    AttackId::None => AttackId::Dash,
                    a => a,
                };
                let attack = rouse::boss_answer(b, attack, t);
                b.r = b.r.wrapping_add(1);
                b.k = match attack {
                    AttackId::Dash if b.phase >= 3 => 2,
                    AttackId::Leap if rouse::out_of_reach(b, t) => HIGH_LEAP,
                    AttackId::Perch => bp.perch_shots + (b.players.saturating_sub(1)).min(3) as u8,
                    _ => 1,
                };
                let w = windup_for(b, attack, sp);
                let aim = match attack {
                    // The wall farther from the target.
                    AttackId::Perch => {
                        let side = if t.x > b.home.x { -1.0 } else { 1.0 };
                        V2::new(
                            b.home.x + side * (bp.arena_half - 14.0),
                            b.home.y - bp.perch_height,
                        )
                    }
                    _ => t,
                };
                b.begin_windup(attack, w, aim);
                return Drive::ground(0.0);
            }
            // Keep a little distance, inside the arena.
            let dx = t.x - s.pos.x;
            let lo = b.home.x - bp.arena_half + 24.0;
            let hi = b.home.x + bp.arena_half - 24.0;
            let want = if dx.abs() < bp.keep_away {
                -dx.signum()
            } else if dx.abs() > bp.keep_away * 2.2 {
                dx.signum()
            } else {
                0.0
            };
            let next = s.pos.x + want * 8.0;
            if want != 0.0 && next > lo && next < hi {
                Drive::ground(want * def.speed * sp)
            } else {
                stop
            }
        }
    }
}

fn windup(b: &mut EnemyBrain, s: &Sense, sp: f32) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    b.t -= dt;
    let done = b.t <= 0.0;
    match b.n {
        AttackId::Leap => {
            let over = V2::new(b.aim.x, leap_ground(b) - bp.leap_height);
            if done {
                b.mode = Mode::Attack;
                b.t = 1.4;
                // Dive exactly onto the marked spot.
                let snap = ((s.pos - over).length() < 24.0).then_some(V2::new(over.x, s.pos.y));
                return Drive {
                    snap,
                    ..Drive::fly(V2::new(0.0, bp.dive_speed))
                };
            }
            glide(s, over, b.t)
        }
        AttackId::Perch => {
            if done {
                b.mode = Mode::Attack;
                b.cd = 0.15;
                b.t = f32::from(b.k) * bp.perch_gap / sp.sqrt() + 0.4;
                b.facing = if b.aim.x > b.home.x { -1 } else { 1 };
                return Drive::fly(V2::ZERO);
            }
            glide(s, b.aim, b.t)
        }
        AttackId::Dash => {
            if done {
                b.mode = Mode::Attack;
                b.t = bp.dash_time;
                // `aim.x` now tracks where the last flame was dropped.
                b.aim = s.pos;
            }
            fall(s, dt)
        }
        _ => {
            if done {
                b.mode = Mode::Attack;
                fan(b, s.pos, sp);
                b.t = 0.35;
            }
            fall(s, dt)
        }
    }
}

fn attack(b: &mut EnemyBrain, s: &Sense, sp: f32) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    b.t -= dt;
    match b.n {
        AttackId::Dash => {
            if (s.pos.x - b.aim.x).abs() >= bp.trail_gap {
                b.aim = s.pos;
                flame(b, s.pos, 0.0);
            }
            let hit_wall = s.wall != 0 && s.wall == b.facing;
            let lo = b.home.x - bp.arena_half + 10.0;
            let hi = b.home.x + bp.arena_half - 10.0;
            let out = (b.facing < 0 && s.pos.x <= lo) || (b.facing > 0 && s.pos.x >= hi);
            if b.t <= 0.0 || hit_wall || out {
                if b.k > 1 {
                    b.k -= 1;
                    b.facing = -b.facing;
                    let w = windup_for(b, AttackId::Dash, sp) * 0.8;
                    let aim = s.pos;
                    b.begin_windup(AttackId::Dash, w.max(MIN_WINDUP), aim);
                } else {
                    b.mode = Mode::Recover;
                    b.t = bp.recover_time;
                }
                return Drive::ground(0.0);
            }
            Drive::ground(f32::from(b.facing) * bp.dash_speed * sp.sqrt())
        }
        AttackId::Leap => {
            if s.on_floor || b.t <= 0.0 {
                // Impact: a burst where it lands and a fire wave each way.
                b.events.push(BrainEvent::Fire {
                    kind: projectile_id("slam"),
                    pos: s.pos,
                    vel: V2::ZERO,
                    delay: 0.0,
                });
                for dir in [-1.0f32, 1.0] {
                    flame(
                        b,
                        s.pos + V2::new(dir * 20.0, 0.0),
                        dir * bp.wave_speed * sp.sqrt(),
                    );
                }
                b.mode = Mode::Recover;
                b.t = bp.recover_time * 1.3;
                return Drive::ground(0.0);
            }
            // Dive onto the marked spot even if the rise fell short.
            let vx = ((b.aim.x - s.pos.x) / 0.2).clamp(-450.0, 450.0);
            Drive::fly(V2::new(vx, bp.dive_speed))
        }
        AttackId::Perch => {
            b.cd -= dt;
            if b.k > 0 && b.cd <= 0.0 {
                let n = s.targets.len().max(1);
                let target = s.targets.get(usize::from(b.k) % n).copied();
                if let Some(t) = target {
                    let from = b.muzzle(s.pos);
                    let dir = (t - V2::new(0.0, 12.0) - from).normalized();
                    bolt(b, from, dir * bp.bolt_speed * 1.2);
                }
                b.k -= 1;
                b.cd = bp.perch_gap / sp.sqrt();
            }
            if b.k == 0 && b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
                return fall(s, dt);
            }
            Drive::fly(V2::ZERO)
        }
        _ => {
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
            }
            fall(s, dt)
        }
    }
}

fn fan(b: &mut EnemyBrain, feet: V2, sp: f32) {
    let bp = &b.def.ai.boss;
    let n =
        (u32::from(per_phase(&bp.fan_bolts, b.phase).max(1)) + b.players.saturating_sub(1)).min(9);
    let from = b.muzzle(feet);
    let base = (b.aim - V2::new(0.0, 12.0) - from).normalized();
    let a0 = base.y.atan2(base.x);
    for i in 0..n {
        let f = if n == 1 {
            0.0
        } else {
            i as f32 / (n - 1) as f32 - 0.5
        };
        let a = a0 + f * bp.fan_spread;
        let v = V2::new(a.cos(), a.sin()) * bp.bolt_speed * sp.sqrt();
        bolt(b, from, v);
    }
}

#[cfg(test)]
pub(super) fn test_fan(b: &mut EnemyBrain, feet: V2) {
    fan(b, feet, 1.0);
}

fn bolt(b: &mut EnemyBrain, from: V2, vel: V2) {
    b.events.push(BrainEvent::Fire {
        kind: projectile_id("ember_bolt"),
        pos: from,
        vel,
        delay: 0.0,
    });
}

fn flame(b: &mut EnemyBrain, at: V2, vx: f32) {
    b.events.push(BrainEvent::Fire {
        kind: projectile_id("ember_trail"),
        pos: at,
        vel: V2::new(vx, 0.0),
        delay: 0.0,
    });
}

/// Sheet animation for the wraith's state (wind-ups: `pose.rs`).
pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    match (b.mode, b.n) {
        (Mode::Stunned | Mode::PhaseShift, _) => "hurt",
        (Mode::Intro, _) => "roar",
        (Mode::Attack, AttackId::Dash) => "dash",
        (Mode::Attack, AttackId::Leap) => "dive",
        (Mode::Attack, AttackId::Perch) => "perch",
        (Mode::Attack, _) => "cast",
        _ if moving => "run",
        _ => "idle",
    }
}
