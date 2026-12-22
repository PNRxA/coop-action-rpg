//! **Boss, beacon style** (the Falselight): a hermit leviathan wearing a drowned lighthouse. It
//! shares the boss framework in `boss.rs` (dormant until a player is near, intro, HP-threshold
//! phases, stagger meter, wipe reset, player scaling) and fights on the harbour floor. Its
//! moves (the phase's pattern):
//!
//! - **Pincer**: a claw raised, then a lunging snap in front (`Windup`, `Attack` with the
//!   `pincer_box` strike). From too far away it lobs barnacles instead.
//! - **Beam**: the lamp swings to a locked point (`Windup`, >= 0.9 s, a thin line), then a
//!   bright beam (`Attack`) that sweeps *away* from the boss: run in under the lamp, or dash
//!   through it. Nothing is sent for it: [`beam`] is a function of the replicated state, every
//!   client draws it and checks its own player. Phase 3 fires twice (`k` = beams left).
//! - **Barnacles**: lobs `k` lit barnacles at the players one by one (`cd` = time to the next).
//!   Strikable, and they can be deflected at it.
//! - **Surge**: bellows (`Windup`), then the harbour floods ([`flood`], `Attack`): the water
//!   rises, stands for a while and ebbs. Players float up to its lamp, which is open
//!   ([`lamp_open`]): extra damage, and the lamp can be hit. From phase 2 it lobs a barnacle now
//!   and then meanwhile. When the water is gone a wave rolls out both ways (jump it).
//! - **Summon** (phase 2+): wakes the arena's dormant minions.
//! - **Scuttle** (phase 3): out of its shell it dashes sideways across the arena, low enough to
//!   jump over.
//! - **Flares** (phase 3): falling lights on marked spots around every player.
//!
//! A stagger or a phase change in the middle of a surge lets the water run off over that pause:
//! the level at that moment is kept in `aim.x` (with `n` = Surge), so [`flood`] never jumps, on
//! any client.

use super::super::math::{Rect, V2, approach};
use super::super::projectile::lob_velocity;
use super::boss::{self, pattern_attack, per_phase, phase_speed, start_fight};
use super::defs::{projectile_def, projectile_id};
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense, rouse};

/// Shortest telegraph the phase speed-ups may produce, and the beam's.
const MIN_WINDUP: f32 = 0.45;
pub const MIN_BEAM_WINDUP: f32 = 0.9;
/// The beam never points steeper than this far in front of the lamp (px on the floor): the
/// boss's own feet are always safe.
const BEAM_NEAR: f32 = 80.0;
/// It may point this far above the horizontal (rad), at players up on something.
const BEAM_UP: f32 = 0.2;
/// The beam aims this high over the target's feet.
const CHEST: f32 = 12.0;
/// The water left when it dies runs off in this long.
const DEATH_EBB: f32 = 1.6;
/// How far above its home the arena reaches.
const ARENA_HEIGHT: f32 = 400.0;
/// Barnacles during a surge come this far apart.
const SURGE_LOB_GAP: f32 = 1.7;
/// Body height that hurts while it scuttles (a plain jump clears it).
const SCUTTLE_HEIGHT: f32 = 38.0;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn is(b: &EnemyBrain) -> bool {
    b.def.is_boss() && b.def.ai.boss.style == "beacon"
}

fn windup_for(b: &EnemyBrain, attack: AttackId) -> f32 {
    let bp = &b.def.ai.boss;
    let sp = phase_speed(b).sqrt();
    let w = match attack {
        AttackId::Pincer => bp.pincer_windup,
        AttackId::Beam => return (bp.beam_windup / sp).max(MIN_BEAM_WINDUP),
        AttackId::Surge => bp.surge_windup,
        AttackId::Summon => bp.summon_windup,
        AttackId::Scuttle => bp.scuttle_windup,
        AttackId::Flares => bp.flare_windup,
        _ => bp.barnacle_windup,
    };
    (w / sp).max(MIN_WINDUP)
}

fn in_arena(b: &EnemyBrain, t: V2) -> bool {
    (t.x - b.home.x).abs() < b.def.ai.boss.arena_half + 40.0
        && t.y > b.home.y - ARENA_HEIGHT
        && t.y < b.home.y + 60.0
}

// ---------------------------------------------------------------------------------------------
// The lamp and its beam
// ---------------------------------------------------------------------------------------------

/// The lamp's centre for a boss standing at `feet` (every phase and pose holds it elsewhere).
pub fn lamp(b: &EnemyBrain, feet: V2) -> V2 {
    let bp = &b.def.ai.boss;
    let o = match b.n {
        _ if b.phase == 0 => bp.lamp_rest,
        AttackId::Beam if b.attacking() => per_phase(&bp.lamp_beam, b.phase),
        AttackId::Surge if b.attacking() => per_phase(&bp.lamp_surge, b.phase),
        _ => per_phase(&bp.lamp, b.phase),
    };
    V2::new(feet.x + o[0] * f32::from(b.facing), feet.y + o[1])
}

/// The beam as every client sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beam {
    pub origin: V2,
    pub end: V2,
    /// Where the sweep will end (telegraph drawing).
    pub sweep_to: V2,
    pub half_width: f32,
    /// Burning now (else: the telegraph line).
    pub live: bool,
    /// Progress of the telegraph, or of the sweep (0..1).
    pub progress: f32,
}

impl Beam {
    /// Whether the live beam touches `r`.
    pub fn hits(&self, r: &Rect) -> bool {
        self.live && segment_hits(self.origin, self.end, self.half_width, r)
    }
}

/// Segment `a`-`b` thickened by `half` against a rectangle (slab test on the grown rectangle).
fn segment_hits(a: V2, b: V2, half: f32, r: &Rect) -> bool {
    let (lo, hi) = (
        [r.pos.x - half, r.pos.y - half],
        [r.pos.x + r.size.x + half, r.pos.y + r.size.y + half],
    );
    let (o, d) = ([a.x, a.y], [b.x - a.x, b.y - a.y]);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..2 {
        if d[i].abs() < 1e-5 {
            if o[i] < lo[i] || o[i] > hi[i] {
                return false;
            }
            continue;
        }
        let (n, f) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        t0 = t0.max(n.min(f));
        t1 = t1.min(n.max(f));
    }
    t0 <= t1
}

/// Seconds a beam sweeps.
fn beam_secs(b: &EnemyBrain) -> f32 {
    b.def.ai.boss.beam_time / phase_speed(b).sqrt()
}

/// The angle it locked on (rad, 0 = level, positive = down).
fn beam_angle(b: &EnemyBrain, from: V2) -> f32 {
    let height = (b.home.y - from.y).max(20.0);
    let ahead = (b.aim.x - from.x) * f32::from(b.facing);
    let down = b.aim.y - CHEST - from.y;
    let steepest = height.atan2(BEAM_NEAR);
    if ahead <= 1.0 {
        return steepest;
    }
    down.atan2(ahead).clamp(-BEAM_UP, steepest)
}

/// Where a ray from the lamp at angle `a` ends: the harbour floor or the arena's edge.
fn beam_end(b: &EnemyBrain, from: V2, a: f32) -> V2 {
    let f = f32::from(b.facing);
    let (dx, dy) = (a.cos(), a.sin());
    let wall = b.home.x + f * b.def.ai.boss.arena_half;
    let mut len = ((wall - from.x) * f).max(20.0) / dx.max(0.05);
    if dy > 1e-3 {
        len = len.min((b.home.y - from.y).max(20.0) / dy);
    }
    V2::new(from.x + f * dx * len, from.y + dy * len)
}

/// The lamp's beam right now for a boss standing at `feet`: its telegraph line while the lamp
/// swings (`live` = false), then the sweep. Derived only from replicated state.
pub fn beam(b: &EnemyBrain, feet: V2) -> Option<Beam> {
    if !is(b) || !b.alive() || b.n != AttackId::Beam {
        return None;
    }
    let bp = &b.def.ai.boss;
    let (live, total) = match b.mode {
        Mode::Windup => (false, windup_for(b, AttackId::Beam) * b.stretch),
        Mode::Attack => (true, beam_secs(b)),
        _ => return None,
    };
    let progress = (1.0 - b.t / total.max(0.05)).clamp(0.0, 1.0);
    let origin = lamp(b, feet);
    let a0 = beam_angle(b, origin);
    let arc = per_phase(&bp.beam_arc, b.phase);
    let a = if live { a0 - arc * progress } else { a0 };
    Some(Beam {
        origin,
        end: beam_end(b, origin, a),
        sweep_to: beam_end(b, origin, a0 - arc),
        half_width: bp.beam_half,
        live,
        progress,
    })
}

// ---------------------------------------------------------------------------------------------
// The flood
// ---------------------------------------------------------------------------------------------

/// How long a surge lasts, rise to dry.
pub fn surge_secs(b: &EnemyBrain) -> f32 {
    let bp = &b.def.ai.boss;
    bp.surge_rise + bp.surge_hold + bp.surge_ebb
}

/// How high the harbour stands, 0 (dry) to 1. Continuous over every transition (a stagger, a
/// phase change, its death) and derived only from replicated state.
pub fn flood(b: &EnemyBrain) -> f32 {
    if !is(b) {
        return 0.0;
    }
    if !b.alive() {
        // Beaten in the middle of a surge: what stood then runs off.
        let gone = b.respawn_secs() - b.respawn_in();
        return b.aim.x.clamp(0.0, 1.0) * smooth(1.0 - gone / DEATH_EBB);
    }
    if b.n != AttackId::Surge {
        return 0.0;
    }
    let bp = &b.def.ai.boss;
    match b.mode {
        Mode::Attack => {
            let since = surge_secs(b) - b.t;
            smooth(since / bp.surge_rise.max(0.1)).min(smooth(b.t / bp.surge_ebb.max(0.1)))
        }
        // Interrupted: the kept level runs off over the pause.
        Mode::Stunned => b.aim.x.clamp(0.0, 1.0) * smooth(b.t / bp.stagger_time.max(0.1)),
        Mode::PhaseShift => b.aim.x.clamp(0.0, 1.0) * smooth(b.t / bp.phase_shift_time.max(0.1)),
        _ => 0.0,
    }
}

/// The lamp is open (the harbour stands high): extra damage, and it can be hit up there.
pub fn lamp_open(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.mode == Mode::Attack && b.n == AttackId::Surge && flood(b) > 0.5
}

/// Keeps the level it dies at (called before its state is cleared).
pub(super) fn on_death(b: &mut EnemyBrain) {
    b.aim = V2::new(flood(b), 0.0);
}

/// After damage was applied (alive): the framework's wake-up, phases and stagger.
pub(super) fn on_hit(b: &mut EnemyBrain, blow: u8) {
    let level = flood(b);
    let before = b.mode;
    boss::on_hit(b, blow);
    if b.mode != before && matches!(b.mode, Mode::Stunned | Mode::PhaseShift) {
        b.k = 0;
        b.n = if level > 0.0 {
            AttackId::Surge
        } else {
            AttackId::None
        };
        b.aim = V2::new(level, 0.0);
    }
}

// ---------------------------------------------------------------------------------------------
// Boxes
// ---------------------------------------------------------------------------------------------

/// The body box that hurts on touch when it differs from the usual one (scuttling: low).
pub(super) fn contact_rect(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    (is(b) && b.mode == Mode::Attack && b.n == AttackId::Scuttle).then(|| {
        let w = b.size().x - 2.0 * b.def.contact_inset;
        Rect::from_feet(feet, w, SCUTTLE_HEIGHT)
    })
}

// ---------------------------------------------------------------------------------------------
// The fight
// ---------------------------------------------------------------------------------------------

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
    if nearest.is_none() {
        b.lonely_t += dt;
        // (A surge runs off first: the water never vanishes.)
        if b.lonely_t >= bp.reset_after && flood(b) <= 0.0 {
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

    match b.mode {
        Mode::Intro | Mode::PhaseShift | Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.n = AttackId::None;
                b.cd = 0.5 / sp;
            }
            stop
        }
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                begin_attack(b, s);
            }
            stop
        }
        Mode::Attack => attack(b, s),
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                let per = (1.0 - bp.cooldown_per_player * b.players.saturating_sub(1) as f32)
                    .clamp(0.6, 1.0);
                b.cd = def.ai.cooldown / sp * per;
            }
            stop
        }
        _ => {
            b.mode = Mode::Idle;
            let Some(t) = nearest else {
                return stop;
            };
            b.face_toward(t.x, s.pos.x);
            let dx = t.x - s.pos.x;
            if b.cd <= 0.0 {
                let mut a = pattern_attack(bp, b.phase, b.r);
                b.r = b.r.wrapping_add(1);
                if a == AttackId::Pincer && dx.abs() > bp.pincer_range || a == AttackId::None {
                    a = AttackId::Barnacles;
                }
                let a = rouse::boss_answer(b, a, t);
                b.k = match a {
                    AttackId::Beam => per_phase(&bp.beam_count, b.phase).max(1),
                    _ => 1,
                };
                let w = windup_for(b, a);
                b.begin_windup(a, w, t);
                return stop;
            }
            if dx.abs() > bp.near && s.wall != b.facing {
                Drive::ground(dx.signum() * def.speed * sp * b.haste)
            } else {
                stop
            }
        }
    }
}

fn recover(b: &mut EnemyBrain, mul: f32) {
    b.mode = Mode::Recover;
    b.t = b.def.ai.boss.recover_time * mul;
}

fn begin_attack(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let sp = phase_speed(b);
    b.mode = Mode::Attack;
    match b.n {
        AttackId::Pincer => b.t = bp.pincer_time,
        AttackId::Beam => b.t = beam_secs(b),
        AttackId::Surge => {
            b.t = surge_secs(b);
            b.cd = bp.surge_rise + 0.4;
        }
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
            b.t = 0.6;
        }
        AttackId::Scuttle => {
            b.t = 2.0 * bp.arena_half / (bp.scuttle_speed * sp.sqrt()) + 0.2;
        }
        AttackId::Flares => {
            flares(b, s);
            b.t = 0.6;
        }
        _ => {
            b.n = AttackId::Barnacles;
            let n = per_phase(&bp.barnacle_count, b.phase).max(1);
            b.k = (u32::from(n) + b.players.saturating_sub(1)).min(10) as u8;
            b.cd = 0.0;
            b.t = f32::from(b.k) * bp.barnacle_gap / sp + 0.35;
        }
    }
}

fn attack(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    let sp = phase_speed(b);
    let stop = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    b.t -= dt;
    match b.n {
        AttackId::Pincer => {
            if b.t <= 0.0 {
                recover(b, 1.0);
                return stop;
            }
            // The lunge is over in the first half; the claw stays shut a moment.
            if b.t > bp.pincer_time * 0.5 {
                Drive::ground(f32::from(b.facing) * bp.pincer_speed)
            } else {
                stop
            }
        }
        AttackId::Beam => {
            if b.t <= 0.0 {
                let again = s
                    .targets
                    .iter()
                    .copied()
                    .filter(|t| in_arena(b, *t))
                    .min_by(|a, c| (a.x - s.pos.x).abs().total_cmp(&(c.x - s.pos.x).abs()));
                match again {
                    Some(t) if b.k > 1 => {
                        b.k -= 1;
                        b.face_toward(t.x, s.pos.x);
                        let w = windup_for(b, AttackId::Beam);
                        b.begin_windup(AttackId::Beam, w, t);
                    }
                    _ => recover(b, 1.2),
                }
            }
            stop
        }
        AttackId::Surge => {
            if b.phase >= 2 && b.cd <= 0.0 && b.t > bp.surge_ebb {
                b.cd = SURGE_LOB_GAP;
                b.k = b.k.wrapping_add(1);
                lob(b, s);
            }
            if b.t <= 0.0 {
                for dir in [-1.0f32, 1.0] {
                    b.events.push(BrainEvent::Fire {
                        kind: projectile_id("harbour_wave"),
                        pos: V2::new(s.pos.x + dir * 50.0, b.home.y),
                        vel: V2::new(dir * bp.wave_speed * sp.sqrt(), 0.0),
                        delay: 0.0,
                    });
                }
                recover(b, 1.0);
            }
            stop
        }
        AttackId::Scuttle => {
            let f = f32::from(b.facing);
            let edge = (s.pos.x - b.home.x) * f >= bp.arena_half - b.size().x / 2.0 - 8.0;
            if b.t <= 0.0 || edge || (s.wall != 0 && s.wall == b.facing) {
                recover(b, 1.3);
                return Drive::ground(0.0);
            }
            Drive::ground(f * bp.scuttle_speed * sp.sqrt())
        }
        AttackId::Barnacles => {
            if b.k > 0 && b.cd <= 0.0 {
                lob(b, s);
                b.k -= 1;
                b.cd = bp.barnacle_gap / sp;
            }
            if b.t <= 0.0 && b.k == 0 {
                recover(b, 1.0);
            }
            stop
        }
        _ => {
            if b.t <= 0.0 {
                recover(b, 1.0);
            }
            stop
        }
    }
}

/// One lit barnacle, at each player in turn (`k` counts).
fn lob(b: &mut EnemyBrain, s: &Sense) {
    let kind = projectile_id("barnacle");
    let Some(def) = projectile_def(kind) else {
        return;
    };
    let n = s.targets.len().max(1);
    let target = s
        .targets
        .get(usize::from(b.k) % n)
        .copied()
        .unwrap_or(b.aim);
    // From its back, under the lamp.
    let from = b.muzzle(s.pos);
    let vel = lob_velocity(
        from,
        target - V2::new(0.0, 8.0),
        def.gravity,
        b.def.ai.boss.orb_pace,
        0.7,
        1.5,
    );
    b.events.push(BrainEvent::Fire {
        kind,
        pos: from,
        vel,
        delay: 0.0,
    });
}

/// Falling lights: one marked on every player, the rest fanned out around them.
fn flares(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let kind = projectile_id("beacon_flare");
    let targets: Vec<V2> = if s.targets.is_empty() {
        vec![b.aim]
    } else {
        s.targets.iter().take(8).copied().collect()
    };
    let per = usize::from(bp.flare_count.max(1));
    let half = bp.arena_half - 12.0;
    let mut i = 0;
    for t in &targets {
        for j in 0..per {
            let side = if j % 2 == 1 { -1.0 } else { 1.0 };
            let off = side * j.div_ceil(2) as f32 * bp.shard_spread;
            let x = (t.x + off).clamp(b.home.x - half, b.home.x + half);
            b.events.push(BrainEvent::Fire {
                kind,
                pos: V2::new(x, rouse::drop_from(b, b.home.y - bp.shard_height, *t)),
                vel: V2::ZERO,
                delay: bp.shard_delay + i as f32 * 0.07,
            });
            i += 1;
        }
    }
}

/// Sheet rows per pose, by phase (1..3).
pub const PHASE_ROWS: [[&str; 3]; 15] = [
    ["idle", "idle_2", "idle_3"],
    ["walk", "walk_2", "walk_3"],
    ["pincer_windup", "pincer_windup_2", "pincer_windup_3"],
    ["pincer", "pincer_2", "pincer_3"],
    ["beam_windup", "beam_windup_2", "beam_windup_3"],
    ["beam", "beam_2", "beam_3"],
    ["hunch", "hunch_2", "hunch_3"],
    ["lob", "lob_2", "lob_3"],
    ["bellow", "bellow_2", "bellow_3"],
    ["surge", "surge_2", "surge_3"],
    // The scuttle, gathering and casting are phase-3 poses; earlier phases use a near one.
    ["walk", "walk_2", "scuttle_windup_3"],
    ["walk", "walk_2", "scuttle_3"],
    ["bellow", "bellow_2", "gather_3"],
    ["lob", "lob_2", "cast_3"],
    ["hurt", "hurt_2", "hurt_3"],
];

/// The drawn anticipation of an attack.
pub(super) fn windup_row(n: AttackId, phase: u8) -> &'static str {
    let row = match n {
        AttackId::Pincer => 2,
        AttackId::Beam => 4,
        AttackId::Barnacles => 6,
        AttackId::Surge => 8,
        AttackId::Scuttle => 10,
        _ => 12,
    };
    PHASE_ROWS[row][usize::from(phase.clamp(1, 3) - 1)]
}

pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    let row = match (b.mode, b.n) {
        (Mode::Stunned | Mode::PhaseShift, _) => 14,
        (Mode::Intro, _) => return "roar",
        (Mode::Idle, _) if b.phase == 0 => return "rest",
        (Mode::Windup, n) => return windup_row(n, b.phase),
        (Mode::Attack, AttackId::Pincer) => 3,
        (Mode::Attack, AttackId::Beam) => 5,
        (Mode::Attack, AttackId::Barnacles) => 7,
        (Mode::Attack, AttackId::Surge) => 9,
        (Mode::Attack, AttackId::Scuttle) => 11,
        (Mode::Attack, _) => 13,
        _ if moving => 1,
        _ => 0,
    };
    PHASE_ROWS[row][usize::from(b.phase.clamp(1, 3) - 1)]
}
