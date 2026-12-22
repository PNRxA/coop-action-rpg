//! **Boss, gale style** (the Soughmother): a vast wind-ray that swims the Galewell's air. It
//! shares the boss framework in `boss.rs` (dormant until a player is near, intro, HP-threshold
//! phases, stagger meter, wipe reset, player scaling) and fights *above* the players: between
//! moves it glides at `hover` px over the floor, just in reach of a jump + up-slash, and the
//! arena's updrafts carry players up to it. Its moves (the phase's pattern):
//!
//! - **Swoop**: banks out to one side (`Windup`, a line along its path), then sweeps down
//!   across the arena through the target's height and back up (`Attack`, body hits).
//! - **Lances**: per-player targeting: a wind-lance marked on every player (one more per phase),
//!   falling a moment later (`gale_lance` projectiles with a delay; each marker = telegraph).
//! - **Inhale**: sinks low and draws breath (`Windup`), then *inhales* (`Attack`): every player
//!   is pulled toward its mouth (each client applies it to its own player from the replicated
//!   state, `logic/wind.rs` `inhale_pull`) while its gills are open — it takes extra damage
//!   (`EnemyBrain::vulnerable`) but its mouth bites hard. It ends with an exhale: a gust wave
//!   rolling out both ways along the floor (jump it).
//! - **Squall**: lands with a beat of its wings (`Windup`), then sends `squall_waves` gust waves
//!   along the floor, alternating sides (`k` = waves left; jump them). It stays on the floor
//!   a moment after: the easiest opening.
//! - **Summon** (phase 2+): wakes the arena's dormant minions (`summon` spawners: galeshrikes and
//!   hushmotes), more with more players.
//! - **Shards** (phase 3, "the roof gives"): debris falls on marked spots around every player.
//!
//! After each move it `Recover`s (rising back to its glide), then the cooldown.

use super::super::math::{V2, approach};
use super::boss::{pattern_attack, per_phase, phase_speed, start_fight};
use super::defs::projectile_id;
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense};

/// Shortest telegraph the phase speed-ups may produce.
const MIN_WINDUP: f32 = 0.45;
/// Swoop: how far beyond the target it starts and ends.
const SWOOP_LEAD: f32 = 170.0;

fn windup_for(b: &EnemyBrain, attack: AttackId, sp: f32) -> f32 {
    let bp = &b.def.ai.boss;
    let w = match attack {
        AttackId::Swoop => bp.swoop_windup,
        AttackId::Lances => bp.lance_windup,
        AttackId::Inhale => bp.inhale_windup,
        AttackId::Squall => bp.squall_windup,
        AttackId::Summon => bp.summon_windup,
        _ => bp.shards_windup,
    };
    (w / sp.sqrt()).max(MIN_WINDUP)
}

/// Glides toward `to`, arriving in about `t` seconds (capped speed).
fn glide(s: &Sense, to: V2, t: f32, max: f32) -> Drive {
    let v = (to - s.pos) * (1.0 / t.max(0.05));
    let l = v.length();
    Drive::fly(if l > max { v * (max / l) } else { v })
}

/// Its gliding height (feet) over the arena floor.
fn glide_y(b: &EnemyBrain) -> f32 {
    b.home.y - b.def.ai.boss.hover + 6.0 * (b.clock * 1.3).sin()
}

/// Her arena is tall (updrafts carry players to its ceiling, ~380 px above her home): anyone
/// up there is still in the fight. (It only counted players within 260 px of her home, so a
/// party lifted to the top made her reset to full health mid-fight: the doubled phase-2 cue
/// and the kill-numbering failures of `boss3-coop`.)
pub(super) fn in_arena(b: &EnemyBrain, t: V2) -> bool {
    (t.x - b.home.x).abs() < b.def.ai.boss.arena_half + 40.0
        && t.y > b.home.y - ARENA_HEIGHT
        && t.y < b.home.y + 60.0
}

/// How far above her home the arena reaches (with a margin).
pub(super) const ARENA_HEIGHT: f32 = 440.0;

fn clamp_x(b: &EnemyBrain, x: f32) -> f32 {
    let half = b.def.ai.boss.arena_half - 40.0;
    x.clamp(b.home.x - half, b.home.x + half)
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
        .filter(|t| in_arena(b, *t))
        .min_by(|a, c| (a.x - s.pos.x).abs().total_cmp(&(c.x - s.pos.x).abs()));
    b.aggro = nearest.is_some();

    if b.phase == 0 {
        b.mode = Mode::Idle;
        if let Some(t) = nearest
            && (t.x - b.home.x).abs() < bp.trigger_range
        {
            b.face_toward(t.x, s.pos.x);
            start_fight(b);
        }
        // Folded on the floor of its throat.
        return Drive::ground(0.0);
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
    let hover = V2::new(clamp_x(b, s.pos.x), glide_y(b));

    match b.mode {
        Mode::Intro | Mode::PhaseShift => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = 0.6 / sp;
            }
            glide(s, hover, 0.6, 140.0)
        }
        Mode::Stunned => {
            // Staggered: it drops to the floor, wings spread.
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
            }
            Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt))
        }
        Mode::Windup => windup(b, s, sp),
        Mode::Attack => attack(b, s, sp),
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                let per = (1.0 - bp.cooldown_per_player * b.players.saturating_sub(1) as f32)
                    .clamp(0.6, 1.0);
                b.cd = def.ai.cooldown / sp * per;
            }
            glide(s, hover, 0.5, 160.0)
        }
        _ => {
            b.mode = Mode::Idle;
            let Some(t) = nearest else {
                return glide(s, hover, 0.6, 120.0);
            };
            b.face_toward(t.x, s.pos.x);
            if b.cd <= 0.0 {
                let attack = match pattern_attack(bp, b.phase, b.r) {
                    AttackId::None => AttackId::Swoop,
                    a => a,
                };
                let attack = super::rouse::boss_answer(b, attack, t);
                b.r = b.r.wrapping_add(1);
                b.k = match attack {
                    AttackId::Squall => per_phase(&bp.squall_waves, b.phase).max(1),
                    _ => 1,
                };
                let w = windup_for(b, attack, sp);
                b.begin_windup(attack, w, t);
                return glide(s, hover, 0.5, 120.0);
            }
            // Drift over the nearest player, a little ahead of it.
            let to = V2::new(
                clamp_x(b, t.x - f32::from(b.facing) * bp.keep_away),
                hover.y,
            );
            glide(s, to, 0.9, def.speed * sp)
        }
    }
}

fn windup(b: &mut EnemyBrain, s: &Sense, sp: f32) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    b.t -= dt;
    let done = b.t <= 0.0;
    match b.n {
        AttackId::Swoop => {
            // Bank out to the side it is on, high up.
            let side = if s.pos.x <= b.aim.x { -1.0 } else { 1.0 };
            let start = V2::new(
                clamp_x(b, b.aim.x + side * SWOOP_LEAD),
                b.home.y - bp.hover - 40.0,
            );
            if done {
                b.mode = Mode::Attack;
                b.facing = if side < 0.0 { 1 } else { -1 };
                b.t = 2.0 * SWOOP_LEAD / (bp.swoop_speed * sp.sqrt()) + 0.3;
                return Drive::fly(V2::new(f32::from(b.facing) * bp.swoop_speed, 60.0));
            }
            glide(s, start, b.t, 420.0)
        }
        AttackId::Inhale => {
            if done {
                b.mode = Mode::Attack;
                b.t = bp.inhale_time;
            }
            // Sink low over the floor, mouth open.
            let low = V2::new(clamp_x(b, s.pos.x), b.home.y - bp.hover * 0.45);
            glide(s, low, b.t.max(0.2), 200.0)
        }
        AttackId::Squall => {
            if done {
                b.mode = Mode::Attack;
                b.cd = 0.0;
                b.t = f32::from(b.k) * bp.squall_gap + 0.4;
            }
            // Down onto the floor.
            Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt))
        }
        _ => {
            if done {
                b.mode = Mode::Attack;
                b.t = 0.5;
                match b.n {
                    AttackId::Lances => lances(b, s),
                    AttackId::Shards => debris(b, s),
                    AttackId::Summon => {
                        let n = per_phase(&bp.summon_count, b.phase);
                        let count = (u32::from(n) + b.players.saturating_sub(1) / 2).min(8) as u8;
                        if count > 0 {
                            b.events.push(BrainEvent::Summon { count });
                            b.events.push(BrainEvent::Cue {
                                cue: Cue::Summon,
                                arg: count,
                            });
                        }
                    }
                    _ => {}
                }
            }
            glide(
                s,
                V2::new(clamp_x(b, s.pos.x), glide_y(b) - 24.0),
                0.4,
                120.0,
            )
        }
    }
}

fn attack(b: &mut EnemyBrain, s: &Sense, sp: f32) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    b.t -= dt;
    match b.n {
        AttackId::Swoop => {
            let f = f32::from(b.facing);
            let past = (s.pos.x - b.aim.x) * f;
            let hit_wall = s.wall != 0 && s.wall == b.facing;
            if b.t <= 0.0 || past > SWOOP_LEAD || hit_wall {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
                return Drive::fly(V2::new(f * 60.0, -40.0));
            }
            // A dipping arc: lowest (the target's height) right over the target.
            let u = (past / SWOOP_LEAD).clamp(-1.0, 1.0);
            let low = b.aim.y - 14.0;
            let high = b.home.y - bp.hover - 40.0;
            let want_y = low + (high - low) * u * u;
            let vy = ((want_y - s.pos.y) * 9.0).clamp(-400.0, 400.0);
            Drive::fly(V2::new(f * bp.swoop_speed * sp.sqrt(), vy))
        }
        AttackId::Inhale => {
            if b.t <= 0.0 {
                // Exhale: a gust wave rolling out both ways.
                for dir in [-1.0f32, 1.0] {
                    wave(b, V2::new(s.pos.x + dir * 30.0, b.home.y), dir, sp);
                }
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
            }
            Drive::fly(V2::new(0.0, (glide_y(b) + bp.hover * 0.55 - s.pos.y) * 2.0))
        }
        AttackId::Squall => {
            b.cd -= dt;
            if b.k > 0 && b.cd <= 0.0 {
                let dir = if b.k.is_multiple_of(2) { -1.0 } else { 1.0 };
                wave(b, V2::new(s.pos.x + dir * 34.0, b.home.y), dir, sp);
                if b.phase >= 3 {
                    wave(b, V2::new(s.pos.x - dir * 34.0, b.home.y), -dir, sp);
                }
                b.k -= 1;
                b.cd = bp.squall_gap;
            }
            if b.k == 0 && b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time * 1.6;
            }
            Drive::ground(0.0)
        }
        _ => {
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = bp.recover_time;
            }
            Drive::fly(V2::ZERO)
        }
    }
}

/// One lance per player per phase step: on each player, then fanned out around them.
fn lances(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let per = per_phase(&bp.lance_count, b.phase).max(1) as usize;
    let targets: Vec<V2> = if s.targets.is_empty() {
        vec![b.aim]
    } else {
        s.targets.iter().take(8).copied().collect()
    };
    let kind = projectile_id("gale_lance");
    let top = b.home.y - bp.shard_height;
    let mut i = 0;
    for t in &targets {
        for j in 0..per {
            let side = if j % 2 == 1 { -1.0 } else { 1.0 };
            let off = side * j.div_ceil(2) as f32 * bp.lance_spread;
            b.events.push(BrainEvent::Fire {
                kind,
                pos: V2::new(clamp_x(b, t.x + off), top),
                vel: V2::new(0.0, 0.0),
                delay: bp.lance_delay + i as f32 * 0.06,
            });
            i += 1;
        }
    }
}

/// Phase 3: the roof gives way: debris on marked spots around every player.
fn debris(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let kind = projectile_id("gale_debris");
    let targets: Vec<V2> = if s.targets.is_empty() {
        vec![b.aim]
    } else {
        s.targets.to_vec()
    };
    let count = (u32::from(bp.shard_count) + 2 * b.players.saturating_sub(1)).min(14) as usize;
    for i in 0..count {
        let t = targets[i % targets.len()];
        let ring = (i / targets.len()) as f32;
        let side = if (i / targets.len()).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let x = clamp_x(
            b,
            t.x + side * ((ring + 1.0) / 2.0).floor() * bp.shard_spread,
        );
        b.events.push(BrainEvent::Fire {
            kind,
            pos: V2::new(x, b.home.y - bp.shard_height),
            vel: V2::ZERO,
            delay: bp.shard_delay + i as f32 * 0.08,
        });
    }
}

fn wave(b: &mut EnemyBrain, at: V2, dir: f32, sp: f32) {
    let bp = &b.def.ai.boss;
    b.events.push(BrainEvent::Fire {
        kind: projectile_id("squall_wave"),
        pos: at,
        vel: V2::new(dir * bp.wave_speed * sp.sqrt(), 0.0),
        delay: 0.0,
    });
}

/// Sheet rows per pose, by phase (1..3): her sheet draws each fighting pose three times, whole,
/// torn and burning (`tools/artgen/redraw/soughmother.py`).
pub const PHASE_ROWS: [[&str; 3]; 10] = [
    ["glide", "glide_2", "glide_3"],
    ["bank", "bank_2", "bank_3"],
    ["swoop", "swoop_2", "swoop_3"],
    ["draw", "draw_2", "draw_3"],
    ["inhale", "inhale_2", "inhale_3"],
    ["rear", "rear_2", "rear_3"],
    ["beat", "beat_2", "beat_3"],
    ["gather", "gather_2", "gather_3"],
    ["cast", "cast_2", "cast_3"],
    ["hurt", "hurt_2", "hurt_3"],
];

/// Every attack's windup has its own telegraph row: bank for the swoop, draw for the inhale,
/// rear for the squall, gather for lances / summon / shards.
pub(super) fn windup_row(attack: AttackId, phase: u8) -> &'static str {
    let row = match attack {
        AttackId::Swoop => 1,
        AttackId::Inhale => 3,
        AttackId::Squall => 5,
        _ => 7,
    };
    PHASE_ROWS[row][usize::from(phase.clamp(1, 3) - 1)]
}

/// Sheet animation for its state (wind-ups: [`windup_row`]).
pub(super) fn sprite_anim(b: &EnemyBrain) -> &'static str {
    let row = match (b.mode, b.n) {
        (Mode::Stunned | Mode::PhaseShift, _) => 9,
        (Mode::Intro, _) => return "roar",
        (Mode::Idle, _) if b.phase == 0 => return "rest",
        (Mode::Attack, AttackId::Swoop) => 2,
        (Mode::Attack, AttackId::Inhale) => 4,
        (Mode::Attack, AttackId::Squall) => 6,
        (Mode::Attack, _) => 8,
        _ => 0,
    };
    PHASE_ROWS[row][usize::from(b.phase.clamp(1, 3) - 1)]
}

/// Whether the boss is inhaling now (players are pulled toward [`mouth`]).
pub fn inhaling(b: &EnemyBrain) -> bool {
    b.alive() && b.mode == Mode::Attack && b.n == AttackId::Inhale
}

/// Where the inhale pulls toward (feet-relative: the mouth, front-centre).
pub fn mouth(b: &EnemyBrain, feet: V2) -> V2 {
    V2::new(feet.x + f32::from(b.facing) * 30.0, feet.y - 12.0)
}

#[cfg(test)]
pub(super) fn test_lances(b: &mut EnemyBrain, s: &Sense) {
    lances(b, s);
}
