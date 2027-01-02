//! **Boss** (Lantern Colossus).
//!
//! - Dormant (`Idle`, `phase == 0`) until a living player comes within `trigger_range`; then
//!   `Intro` (roar, the arena seals, boss music) and phase 1.
//! - Fighting (`Idle`, `phase >= 1`): walks toward the nearest player; when the cooldown is ready
//!   it takes the next attack of the phase's pattern (`patterns[phase - 1]`, position `r`):
//!   - **Slam**: `Windup` (ground warning), `Attack` — on the impact frame shockwaves run along
//!     the floor both ways (jump them) and the area around its fists is hit; from phase 2 it
//!     slams twice (`k` = slams left), each with its own telegraph.
//!   - **Volley**: `Windup` (core glows), `Attack` — lobs `k` orbs at the players one by one
//!     (`cd` = time to the next orb); dodge or slash them down.
//!   - **Summon**: wakes dormant minions (the arena's `summon` spawners).
//!   - **Shards**: crystal shards fall from above at marked spots (each marker = telegraph).
//!
//!   then `Recover` (the opening) and the cooldown.
//! - Taking enough hits **staggers** it (`Stunned`: no attacks, extra damage). Crossing an HP
//!   threshold starts the next phase (`PhaseShift`): faster, longer patterns.
//! - With no living player left for `reset_after` seconds the fight resets (dormant, full HP,
//!   back home). More players: more orbs/shards, a shorter cooldown, a longer stagger meter
//!   (HP scales through the usual player-count scaling).

use super::super::math::{V2, approach};
use super::super::projectile::lob_velocity;
use super::defs::{BossParams, projectile_def, projectile_id};
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense, afterlit, rouse};

/// The Colossus's. Telegraphs stay readable: they shrink less than the rest of the fight speeds up.
pub(super) fn windup_for(b: &EnemyBrain, attack: AttackId) -> f32 {
    let bp = &b.def.ai.boss;
    let w = match attack {
        AttackId::Volley => bp.volley_windup,
        AttackId::Summon => bp.summon_windup,
        AttackId::Shards => bp.shards_windup,
        _ => bp.slam_windup,
    };
    w / phase_speed(b).sqrt()
}

pub(super) fn phase_speed(b: &EnemyBrain) -> f32 {
    let bp = &b.def.ai.boss;
    let i = usize::from(b.phase.max(1) - 1);
    bp.phase_speed
        .get(i)
        .or(bp.phase_speed.last())
        .copied()
        .unwrap_or(1.0)
        .max(0.1)
}

pub(super) fn per_phase<T: Copy + Default>(v: &[T], phase: u8) -> T {
    let i = usize::from(phase.max(1) - 1);
    v.get(i).or(v.last()).copied().unwrap_or_default()
}

/// Phase for an HP fraction: 1 + thresholds crossed.
pub fn phase_for(bp: &BossParams, frac: f32) -> u8 {
    1 + bp.phase_thresholds.iter().filter(|t| frac <= **t).count() as u8
}

/// Hits needed to stagger it with `players` in the fight.
pub fn stagger_hits(bp: &BossParams, players: u32) -> u8 {
    let extra = u32::from(bp.stagger_hits_per_player) * players.saturating_sub(1);
    (u32::from(bp.stagger_hits) + extra).min(250) as u8
}

/// The attack at position `r` of the phase's pattern.
pub fn pattern_attack(bp: &BossParams, phase: u8, r: u8) -> AttackId {
    let i = usize::from(phase.max(1) - 1);
    let Some(p) = bp.patterns.get(i).or(bp.patterns.last()) else {
        return AttackId::Slam;
    };
    if p.is_empty() {
        return AttackId::Slam;
    }
    AttackId::from_name(&p[usize::from(r) % p.len()])
}

pub(super) fn start_fight(b: &mut EnemyBrain) {
    let bp = &b.def.ai.boss;
    b.phase = 1;
    b.mode = Mode::Intro;
    b.t = bp.intro_time;
    b.r = 0;
    b.meter = 0;
    b.events.push(BrainEvent::Cue {
        cue: Cue::Intro,
        arg: 1,
    });
}

/// Developer tools: puts a boss just before phase `n`, so that the next hit starts it with all
/// its cues (`1`: asleep at full health, the hit starts the fight). `n` must exist.
pub(super) fn before_phase(b: &mut EnemyBrain, n: u8) {
    b.reset_state();
    b.hp = b.max_hp;
    if n >= 2 {
        let t = &b.def.ai.boss.phase_thresholds;
        let frac = t.get(usize::from(n) - 2).copied().unwrap_or(1.0);
        b.phase = n - 1;
        b.hp = ((b.max_hp as f32 * frac).floor() as i32).max(3);
    }
}

/// After damage was applied (alive): wake up, stagger meter, phase changes. `blow`: what the
/// hit counts towards the stagger, percent.
pub(super) fn on_hit(b: &mut EnemyBrain, blow: u8) {
    let def = b.def;
    let bp = &def.ai.boss;
    if b.phase == 0 {
        start_fight(b);
        return;
    }
    let frac = b.hp as f32 / b.max_hp.max(1) as f32;
    let next = phase_for(bp, frac);
    if next > b.phase {
        b.phase = next;
        b.mode = Mode::PhaseShift;
        b.t = bp.phase_shift_time;
        b.r = 0;
        b.meter = 0;
        b.events.push(BrainEvent::Cue {
            cue: Cue::Phase,
            arg: next,
        });
        return;
    }
    if matches!(b.mode, Mode::Stunned | Mode::PhaseShift | Mode::Intro) {
        return;
    }
    b.meter_part += u16::from(blow);
    b.meter = b.meter.saturating_add((b.meter_part / 100) as u8);
    b.meter_part %= 100;
    if b.meter >= stagger_hits(bp, b.players) {
        b.meter = 0;
        b.mode = Mode::Stunned;
        b.t = bp.stagger_time;
        b.events.push(BrainEvent::Cue {
            cue: Cue::Stagger,
            arg: b.phase,
        });
    }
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
        .filter(|t| (t.y - s.pos.y).abs() < b.boss_sight_y(160.0))
        .min_by(|a, c| (a.x - s.pos.x).abs().total_cmp(&(c.x - s.pos.x).abs()));
    b.aggro = nearest.is_some();
    let stop = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));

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

    // Wipe: nobody left standing.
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
        Mode::Intro | Mode::PhaseShift => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = 0.5;
            }
            stop
        }
        Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = 0.5 / sp;
            }
            stop
        }
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                begin_attack(b, s, sp);
            }
            stop
        }
        Mode::Attack => {
            attack(b, s, sp);
            stop
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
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
            if b.cd <= 0.0 {
                if afterlit::choose(b, t, s.pos, sp) {
                    return stop;
                }
                let mut attack = pattern_attack(bp, b.phase, b.r);
                b.r = b.r.wrapping_add(1);
                if attack == AttackId::Summon && per_phase(&bp.summon_count, b.phase) == 0 {
                    attack = pattern_attack(bp, b.phase, b.r);
                    b.r = b.r.wrapping_add(1);
                }
                let attack = rouse::boss_answer(b, attack, t);
                let windup = windup_for(b, attack);
                b.k = match attack {
                    AttackId::Slam if b.phase >= 2 => 2,
                    _ => 1,
                };
                b.begin_windup(attack, windup, t);
                return stop;
            }
            let dx = t.x - s.pos.x;
            if dx.abs() > bp.near {
                Drive::ground(dx.signum() * def.speed * sp * b.haste)
            } else {
                stop
            }
        }
    }
}

fn begin_attack(b: &mut EnemyBrain, s: &Sense, sp: f32) {
    let def = b.def;
    let bp = &def.ai.boss;
    b.mode = Mode::Attack;
    match b.n {
        AttackId::Volley => {
            let orbs = per_phase(&bp.volley_orbs, b.phase).max(1);
            b.k = (u32::from(orbs) + b.players.saturating_sub(1)).min(9) as u8;
            b.cd = 0.0;
            b.t = f32::from(b.k) * bp.volley_gap / sp + 0.35;
        }
        AttackId::Summon => {
            let count = per_phase(&bp.summon_count, b.phase);
            b.events.push(BrainEvent::Summon { count });
            b.events.push(BrainEvent::Cue {
                cue: Cue::Summon,
                arg: count,
            });
            b.t = 0.8;
        }
        AttackId::Shards => {
            shards(b, s);
            b.t = 0.8;
        }
        _ => {
            b.n = AttackId::Slam;
            b.t = bp.slam_time;
        }
    }
}

fn attack(b: &mut EnemyBrain, s: &Sense, sp: f32) {
    let dt = s.dt;
    let def = b.def;
    let bp = &def.ai.boss;
    let before = b.t;
    b.t -= dt;
    match b.n {
        AttackId::Slam => {
            let impact = bp.slam_time - bp.slam_impact_at;
            if before > impact && b.t <= impact {
                slam_impact(b, s.pos, sp);
            }
            if b.t <= 0.0 {
                if b.k > 1 {
                    b.k -= 1;
                    let aim = b.aim;
                    b.begin_windup(AttackId::Slam, bp.slam_windup / sp.sqrt(), aim);
                } else {
                    b.mode = Mode::Recover;
                    b.t = bp.recover_time;
                }
            }
        }
        AttackId::Volley => {
            if b.k > 0 && b.cd <= 0.0 {
                let n = s.targets.len().max(1);
                let target = s
                    .targets
                    .get(usize::from(b.k) % n)
                    .copied()
                    .unwrap_or(b.aim);
                fire_orb(b, s.pos, target);
                b.k -= 1;
                b.cd = bp.volley_gap / sp;
            }
            if b.t <= 0.0 && b.k == 0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
            }
        }
        _ => {
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
            }
        }
    }
}

fn slam_impact(b: &mut EnemyBrain, feet: V2, sp: f32) {
    let bp = &b.def.ai.boss;
    let wave = projectile_id("shockwave");
    for dir in [-1.0f32, 1.0] {
        b.events.push(BrainEvent::Fire {
            kind: wave,
            pos: V2::new(feet.x + dir * bp.wave_offset, feet.y),
            vel: V2::new(dir * bp.wave_speed * sp.sqrt(), 0.0),
            delay: 0.0,
        });
    }
    b.events.push(BrainEvent::Fire {
        kind: projectile_id("slam"),
        pos: feet,
        vel: V2::ZERO,
        delay: 0.0,
    });
}

fn fire_orb(b: &mut EnemyBrain, feet: V2, target: V2) {
    let kind = projectile_id("orb");
    let Some(def) = projectile_def(kind) else {
        return;
    };
    let bp = &b.def.ai.boss;
    let from = b.muzzle(feet);
    let vel = lob_velocity(
        from,
        target - V2::new(0.0, 8.0),
        def.gravity,
        bp.orb_pace,
        0.6,
        1.4,
    );
    b.events.push(BrainEvent::Fire {
        kind,
        pos: from,
        vel,
        delay: 0.0,
    });
}

fn shards(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let kind = projectile_id("shard");
    let count = (u32::from(bp.shard_count) + b.players.saturating_sub(1)).min(12) as usize;
    let targets: Vec<V2> = if s.targets.is_empty() {
        vec![b.aim]
    } else {
        s.targets.to_vec()
    };
    for i in 0..count {
        let t = targets[i % targets.len()];
        // One right on each player, the rest fanned out around them, alternating sides.
        let ring = (i / targets.len()) as f32;
        let side = if (i / targets.len()).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let x = t.x + side * ((ring + 1.0) / 2.0).floor() * bp.shard_spread;
        b.events.push(BrainEvent::Fire {
            kind,
            pos: V2::new(x, rouse::drop_from(b, s.pos.y - bp.shard_height, t)),
            vel: V2::ZERO,
            delay: bp.shard_delay + i as f32 * 0.07,
        });
    }
}
