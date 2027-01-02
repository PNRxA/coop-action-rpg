//! **Boss, scales style** (the Counterpoise): the Underways' own balance, a pillar that walks on its
//! plinth with a beam for shoulders, a pan on chains for each hand and one white eye at the pivot.
//! It shares the boss framework in `boss.rs` (dormant until a player is near, intro, HP-threshold
//! phases, stagger meter, wipe reset, player scaling). Its moves (the phase's pattern):
//!
//! - **Pan**: one pan is hauled up over a marked spot in front (`Windup`, `aim` = the spot), then
//!   dropped (`Attack`, the `pan_box` strike on its impact): waves leave the spot both ways along
//!   the floor. Phase 3 drops them twice (`k` = drops left).
//! - **Swing**: both chains drawn back, then a low sweep in front (`swing_box`): jump it, or be
//!   behind. Too far away for it, it lobs weights instead.
//! - **Tip**: the beam tilts and holds (`Windup`, the tell; the low pan is on the side it faces),
//!   then the arena tips with it (`Attack`): the side of the low pan is heavy, the other light
//!   ([`tilt`], read by `weight.rs`; nothing is sent for it). Its eye is open ([`eye`]): from
//!   the light side a jump reaches it, a shot from anywhere. Its body is harmless meanwhile, so the
//!   way past it is free. From phase 2 it lobs a weight now and then. As the beam swings level again
//!   a wave leaves both ways.
//! - **Weights**: lobs `k` counterweights at the players one by one (`cd` = time to the next).
//!   Strikable.
//! - **Summon** (phase 2+): wakes the arena's dormant minions.
//! - **Plumbfall** (phase 2+): bobs drop on marked spots around every player.
//! - **Whirl** (phase 3): off its plinth it spins across the arena, low enough to jump.
//!
//! A stagger, a phase change or its death in the middle of a tip lets the beam swing back over that
//! pause: how far it was tipped at that moment (signed) is kept in `aim.x` with `n` = Tip, so
//! [`tilt`] never jumps, on any client.

use super::super::math::{Rect, V2, approach};
use super::super::projectile::lob_velocity;
use super::super::weight::Tilt;
use super::boss::{self, pattern_attack, per_phase, phase_speed, start_fight};
use super::defs::{projectile_def, projectile_id};
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense, afterlit, rouse};

/// Shortest telegraph the phase speed-ups may produce.
const MIN_WINDUP: f32 = 0.45;
/// The tip left when it dies swings back in this long.
const DEATH_LEVEL: f32 = 1.2;
/// How far above its home the arena reaches.
const ARENA_HEIGHT: f32 = 400.0;
/// Half the open eye's box: its glow is wide, but no ordinary blade is long enough from below.
const EYE_HALF: V2 = V2::new(13.0, 9.0);
/// Someone standing higher than this over the floor is out of reach of pan, sweep and whirl.
const LEDGE: f32 = 40.0;
/// Weights during a tip come this far apart.
const TIP_LOB_GAP: f32 = 1.7;
/// It tips the arena only within this share of `arena_half` of its middle: neither side is ever a
/// corner.
const TIP_WITHIN: f32 = 0.4;
/// The box that hurts, and the one that can be hit, while it whirls. (Its pans reach 84 px out, but
/// at this height and speed that much could not be jumped: they are light, the drum is what hits.)
const WHIRL_HURTS: V2 = V2::new(60.0, 38.0);
const WHIRL_BODY: V2 = V2::new(88.0, 44.0);
/// A pan comes down at least this far from the arena's walls (half a pan, and its wave).
const PAN_ROOM: f32 = 24.0;
/// It steps back from a wall until the spot is about under the drawn pan.
const PAN_OFF: f32 = 10.0;
/// Waves leave the beam's middle this far out.
const WAVE_AT: f32 = 40.0;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn is(b: &EnemyBrain) -> bool {
    b.def.is_boss() && b.def.ai.boss.style == "scales"
}

pub(super) fn windup_for(b: &EnemyBrain, attack: AttackId) -> f32 {
    let bp = &b.def.ai.boss;
    let w = match attack {
        AttackId::Pan => bp.pan_windup,
        AttackId::Swing => bp.swing_windup,
        // (Always the same: its clunk falls on the moment the arena goes.)
        AttackId::Tip => return bp.tip_windup,
        AttackId::Summon => bp.summon_windup,
        AttackId::Plumbfall => bp.plumb_windup,
        AttackId::Whirl => bp.whirl_windup,
        _ => bp.weight_windup,
    };
    (w / phase_speed(b).sqrt()).max(MIN_WINDUP)
}

fn in_arena(b: &EnemyBrain, t: V2) -> bool {
    (t.x - b.home.x).abs() < b.def.ai.boss.arena_half + 40.0
        && t.y > b.home.y - ARENA_HEIGHT
        && t.y < b.home.y + 60.0
}

fn nearest(b: &EnemyBrain, s: &Sense) -> Option<V2> {
    s.targets
        .iter()
        .copied()
        .filter(|t| in_arena(b, *t))
        .min_by(|a, c| (a.x - s.pos.x).abs().total_cmp(&(c.x - s.pos.x).abs()))
}

// ---------------------------------------------------------------------------------------------
// The tip and the eye
// ---------------------------------------------------------------------------------------------

/// How long the arena stands tipped, from level to level.
pub fn tip_secs(b: &EnemyBrain) -> f32 {
    let bp = &b.def.ai.boss;
    bp.tip_rise + bp.tip_hold + bp.tip_level
}

/// How far the beam has tipped the arena: -1 (left side heavy) to 1 (right side heavy).
/// Continuous over every transition (a stagger, a phase change, its death) and derived only from
/// replicated state.
pub fn tipped(b: &EnemyBrain) -> f32 {
    if !is(b) {
        return 0.0;
    }
    let kept = b.aim.x.clamp(-1.0, 1.0);
    if !b.alive() {
        let gone = b.respawn_secs() - b.respawn_in();
        return kept * smooth(1.0 - gone / DEATH_LEVEL);
    }
    if b.n != AttackId::Tip {
        return 0.0;
    }
    let bp = &b.def.ai.boss;
    match b.mode {
        Mode::Attack => {
            let since = tip_secs(b) - b.t;
            let k = smooth(since / bp.tip_rise.max(0.1)).min(smooth(b.t / bp.tip_level.max(0.1)));
            k * f32::from(b.facing)
        }
        Mode::Stunned => kept * smooth(b.t / bp.stagger_time.max(0.1)),
        Mode::PhaseShift => kept * smooth(b.t / bp.phase_shift_time.max(0.1)),
        _ => 0.0,
    }
}

/// How it tips its arena for a boss standing at `feet` (`None`: level).
pub fn tilt(b: &EnemyBrain, feet: V2) -> Option<Tilt> {
    let amount = tipped(b);
    (amount != 0.0).then_some(Tilt { x: feet.x, amount })
}

/// The eye is open (the arena stands tipped): a hit on it does more.
pub fn eye_open(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.mode == Mode::Attack && b.n == AttackId::Tip && tipped(b).abs() > 0.5
}

/// The eye's centre for a boss standing at `feet` (every phase and pose holds it elsewhere).
pub fn eye(b: &EnemyBrain, feet: V2) -> V2 {
    let bp = &b.def.ai.boss;
    let o = match b.n {
        _ if b.phase == 0 => bp.eye_rest,
        AttackId::Tip if b.attacking() => per_phase(&bp.eye_tip, b.phase),
        AttackId::Whirl if b.mode == Mode::Attack => bp.eye_whirl,
        _ => per_phase(&bp.eye, b.phase),
    };
    V2::new(feet.x + o[0] * f32::from(b.facing), feet.y + o[1])
}

/// The open eye's box.
pub fn eye_box(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    eye_open(b).then(|| {
        let e = eye(b, feet);
        Rect::new(
            e.x - EYE_HALF.x,
            e.y - EYE_HALF.y,
            2.0 * EYE_HALF.x,
            2.0 * EYE_HALF.y,
        )
    })
}

/// Keeps how far it was tipped when it died (called before its state is cleared).
pub(super) fn on_death(b: &mut EnemyBrain) {
    b.aim = V2::new(tipped(b), 0.0);
}

/// After damage was applied (alive): the framework's wake-up, phases and stagger.
pub(super) fn on_hit(b: &mut EnemyBrain, blow: u8) {
    let kept = tipped(b);
    let before = b.mode;
    // (While its eye is open that is what every blow is for: nothing adds to its stagger.)
    let blow = if eye_open(b) { 0 } else { blow };
    boss::on_hit(b, blow);
    if b.mode != before && matches!(b.mode, Mode::Stunned | Mode::PhaseShift) {
        b.k = 0;
        b.n = if kept != 0.0 {
            AttackId::Tip
        } else {
            AttackId::None
        };
        b.aim = V2::new(kept, 0.0);
    }
}

// ---------------------------------------------------------------------------------------------
// Boxes
// ---------------------------------------------------------------------------------------------

fn whirling(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.mode == Mode::Attack && b.n == AttackId::Whirl
}

/// The body box that hurts on touch when it differs from the usual one (whirling: low and wide).
pub(super) fn contact_rect(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    whirling(b).then(|| Rect::from_feet(feet, WHIRL_HURTS.x, WHIRL_HURTS.y))
}

/// What can be hit when it differs from the usual body: folded low in a whirl, up to the open
/// eye in a tip.
pub(super) fn hurt_rect(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    if whirling(b) {
        return Some(Rect::from_feet(feet, WHIRL_BODY.x, WHIRL_BODY.y));
    }
    let e = eye_box(b, feet)?;
    let s = b.size();
    Some(super::union(&Rect::from_feet(feet, s.x, s.y), &e))
}

/// While it wakes and between two phases nothing gets through to it (harm over time does).
pub(super) fn ringing(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && matches!(b.mode, Mode::PhaseShift | Mode::Intro)
}

/// Its body doesn't hurt: from the tell of a tip until it is level again, also when a stagger or a
/// phase change ends it (`n` stays Tip only while there is something to level out).
pub(super) fn harmless(b: &EnemyBrain) -> bool {
    is(b)
        && b.n == AttackId::Tip
        && (b.attacking() || matches!(b.mode, Mode::Stunned | Mode::PhaseShift))
}

/// What the dropped pan hits while it is live: the marked spot (`aim`), wherever that is.
pub(super) fn pan_rect(b: &EnemyBrain) -> Option<Rect> {
    let bp = &b.def.ai.boss;
    let since = bp.pan_time - b.t;
    let live = bp.pan_impact..bp.pan_impact + bp.pan_live;
    (is(b) && b.n == AttackId::Pan && live.contains(&since))
        .then(|| Rect::from_feet(b.aim, bp.pan_box[2], bp.pan_box[3]))
}

/// The box of the sweep while it is live.
pub(super) fn swing_box(b: &EnemyBrain) -> Option<[f32; 4]> {
    let bp = &b.def.ai.boss;
    let since = bp.swing_time - b.t;
    (bp.swing_from..bp.swing_from + bp.swing_live)
        .contains(&since)
        .then_some(bp.swing_box)
}

/// Where a pan would come down, and how far (px) beyond the last place that leaves its waves room.
fn pan_spot(b: &EnemyBrain, x: f32) -> (f32, f32) {
    let bp = &b.def.ai.boss;
    let at = x + f32::from(b.facing) * bp.pan_at - b.home.x;
    let most = bp.arena_half - PAN_ROOM;
    (b.home.x + at.clamp(-most, most), (at.abs() - most).max(0.0))
}

/// The spot under the hauled-up pan (its warning, on every client).
pub fn marked(b: &EnemyBrain) -> Option<V2> {
    (is(b) && b.n == AttackId::Pan && (b.winding_up() || super::pose::pre_impact(b)))
        .then_some(b.aim)
}

// ---------------------------------------------------------------------------------------------
// The fight
// ---------------------------------------------------------------------------------------------

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let bp = &def.ai.boss;
    let sp = phase_speed(b);
    let near = nearest(b, s);
    b.aggro = near.is_some();
    let stop = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));

    if b.phase == 0 {
        b.mode = Mode::Idle;
        if let Some(t) = near
            && (t.x - b.home.x).abs() < bp.trigger_range
        {
            b.face_toward(t.x, s.pos.x);
            start_fight(b);
        }
        return stop;
    }
    if near.is_none() {
        b.lonely_t += dt;
        // (A tip ends first: nobody's weight changes at a stroke.)
        if b.lonely_t >= bp.reset_after && tipped(b) == 0.0 {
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
                b.cd = afterlit::pause(b, def.ai.cooldown / sp * per);
            }
            stop
        }
        _ => {
            b.mode = Mode::Idle;
            let Some(t) = near else {
                return stop;
            };
            let dx = t.x - s.pos.x;
            if b.cd <= 0.0 {
                b.face_toward(t.x, s.pos.x);
                if afterlit::choose(b, t, s.pos, sp) {
                    return stop;
                }
                let mut a = pattern_attack(bp, b.phase, b.r);
                let off = b.home.x - s.pos.x;
                if a == AttackId::Tip && off.abs() > bp.arena_half * TIP_WITHIN {
                    // Back toward the middle first.
                    b.face_toward(b.home.x, s.pos.x);
                    return Drive::ground(off.signum() * def.speed * sp * 2.0);
                }
                b.face_toward(t.x, s.pos.x);
                if a == AttackId::Pan && pan_spot(b, s.pos.x).1 > PAN_OFF {
                    // Too close to a wall: a few steps back, still facing him.
                    let back = (b.home.x - s.pos.x).signum();
                    return Drive::ground(back * def.speed * sp * 2.0);
                }
                b.r = b.r.wrapping_add(1);
                if a == AttackId::Swing && dx.abs() > bp.swing_range || a == AttackId::None {
                    a = AttackId::Weights;
                }
                let mut a = rouse::boss_answer(b, a, t);
                if on_ledge(b, s, t)
                    && matches!(a, AttackId::Pan | AttackId::Swing | AttackId::Whirl)
                {
                    a = AttackId::Weights;
                }
                b.k = match a {
                    AttackId::Pan => per_phase(&bp.pan_drops, b.phase).max(1),
                    _ => 1,
                };
                start(b, s, a, t);
                return stop;
            }
            b.face_toward(t.x, s.pos.x);
            if dx.abs() > bp.near && s.wall != b.facing {
                Drive::ground(dx.signum() * def.speed * sp * b.haste)
            } else {
                stop
            }
        }
    }
}

/// Whether `t` stands up on something (not just jumping).
fn on_ledge(b: &EnemyBrain, s: &Sense, t: V2) -> bool {
    let i = s.targets.iter().position(|p| *p == t);
    let jumps = i.and_then(|i| s.airborne.get(i)).is_some_and(|a| *a);
    b.home.y - t.y > LEDGE && !jumps
}

fn start(b: &mut EnemyBrain, s: &Sense, a: AttackId, t: V2) {
    let aim = if a == AttackId::Pan {
        V2::new(pan_spot(b, s.pos.x).0, b.home.y)
    } else {
        t
    };
    let w = windup_for(b, a);
    b.begin_windup(a, w, aim);
}

/// How fast it spins across the arena.
pub fn whirl_speed(b: &EnemyBrain) -> f32 {
    b.def.ai.boss.whirl_speed * phase_speed(b).sqrt()
}

fn recover(b: &mut EnemyBrain, mul: f32) {
    b.mode = Mode::Recover;
    b.t = b.def.ai.boss.recover_time * mul;
}

fn waves(b: &mut EnemyBrain, x: f32, out: f32) {
    let bp = &b.def.ai.boss;
    let speed = bp.wave_speed * phase_speed(b).sqrt();
    for dir in [-1.0f32, 1.0] {
        b.events.push(BrainEvent::Fire {
            kind: projectile_id("pan_wave"),
            pos: V2::new(x + dir * out, b.home.y),
            vel: V2::new(dir * speed, 0.0),
            delay: 0.0,
        });
    }
}

fn begin_attack(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let sp = phase_speed(b);
    b.mode = Mode::Attack;
    match b.n {
        AttackId::Pan => b.t = bp.pan_time,
        AttackId::Swing => b.t = bp.swing_time,
        AttackId::Tip => {
            b.t = tip_secs(b);
            b.cd = bp.tip_rise + 0.4;
            b.k = 0;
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
        AttackId::Plumbfall => {
            plumbs(b, s);
            b.t = 0.6;
        }
        AttackId::Whirl => {
            b.t = 2.0 * bp.arena_half / whirl_speed(b) + 0.2;
        }
        _ => {
            b.n = AttackId::Weights;
            let n = per_phase(&bp.weight_count, b.phase).max(1);
            b.k = (u32::from(n) + b.players.saturating_sub(1)).min(10) as u8;
            b.cd = 0.0;
            b.t = f32::from(b.k) * bp.weight_gap / sp + 0.35;
        }
    }
}

fn attack(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    let sp = phase_speed(b);
    let stop = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    let before = b.t;
    b.t -= dt;
    match b.n {
        AttackId::Pan => {
            let impact = bp.pan_time - bp.pan_impact;
            if before > impact && b.t <= impact {
                let x = b.aim.x;
                waves(b, x, 6.0);
            }
            if b.t <= 0.0 {
                match nearest(b, s) {
                    Some(t) if b.k > 1 => {
                        b.k -= 1;
                        b.face_toward(t.x, s.pos.x);
                        start(b, s, AttackId::Pan, t);
                    }
                    _ => recover(b, 1.0),
                }
            }
            stop
        }
        AttackId::Tip => {
            if b.phase >= 2 && b.cd <= 0.0 && b.t > bp.tip_level {
                b.cd = TIP_LOB_GAP;
                b.k = b.k.wrapping_add(1);
                lob(b, s);
            }
            if b.t <= 0.0 {
                waves(b, s.pos.x, WAVE_AT);
                recover(b, 1.0);
            }
            stop
        }
        AttackId::Whirl => {
            let f = f32::from(b.facing);
            let edge = (s.pos.x - b.home.x) * f >= bp.arena_half - WHIRL_HURTS.x / 2.0 - 8.0;
            if b.t <= 0.0 || edge || (s.wall != 0 && s.wall == b.facing) {
                recover(b, 1.3);
                return Drive::ground(0.0);
            }
            Drive::ground(f * whirl_speed(b))
        }
        AttackId::Weights => {
            if b.k > 0 && b.cd <= 0.0 {
                lob(b, s);
                b.k -= 1;
                b.cd = bp.weight_gap / sp;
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

/// One counterweight, at each player in turn (`k` counts).
fn lob(b: &mut EnemyBrain, s: &Sense) {
    let kind = projectile_id("counterweight");
    let Some(def) = projectile_def(kind) else {
        return;
    };
    let n = s.targets.len().max(1);
    let target = s
        .targets
        .get(usize::from(b.k) % n)
        .copied()
        .unwrap_or(b.aim);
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

/// Falling bobs: one marked on every player, the rest fanned out around them.
fn plumbs(b: &mut EnemyBrain, s: &Sense) {
    let bp = &b.def.ai.boss;
    let kind = projectile_id("plumb_fall");
    let targets: Vec<V2> = if s.targets.is_empty() {
        vec![b.aim]
    } else {
        s.targets.iter().take(8).copied().collect()
    };
    let half = bp.arena_half - 12.0;
    let mut i = 0;
    for t in &targets {
        for j in 0..usize::from(bp.plumb_count.max(1)) {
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

/// Sheet rows per pose, by phase (1..3). Gathering and casting are poses of phases 2 and 3, the
/// whirl of phase 3; earlier phases use a near one.
pub const PHASE_ROWS: [[&str; 3]; 15] = [
    ["idle", "idle_2", "idle_3"],
    ["walk", "walk_2", "walk_3"],
    ["pan_windup", "pan_windup_2", "pan_windup_3"],
    ["pan", "pan_2", "pan_3"],
    ["swing_windup", "swing_windup_2", "swing_windup_3"],
    ["swing", "swing_2", "swing_3"],
    ["tip_windup", "tip_windup_2", "tip_windup_3"],
    ["tip", "tip_2", "tip_3"],
    ["heave", "heave_2", "heave_3"],
    ["lob", "lob_2", "lob_3"],
    ["heave", "gather_2", "gather_3"],
    ["lob", "cast_2", "cast_3"],
    ["swing_windup", "swing_windup_2", "whirl_windup_3"],
    ["swing", "swing_2", "whirl_3"],
    ["hurt", "hurt_2", "hurt_3"],
];

/// The drawn anticipation of an attack.
pub(super) fn windup_row(n: AttackId, phase: u8) -> &'static str {
    let row = match n {
        AttackId::Pan => 2,
        AttackId::Swing => 4,
        AttackId::Tip => 6,
        AttackId::Weights => 8,
        AttackId::Whirl => 12,
        _ => 10,
    };
    PHASE_ROWS[row][usize::from(phase.clamp(1, 3) - 1)]
}

pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    let row = match (b.mode, b.n) {
        (Mode::Stunned | Mode::PhaseShift, _) => 14,
        (Mode::Intro, _) => return "roar",
        (Mode::Idle, _) if b.phase == 0 => return "rest",
        (Mode::Windup, n) => return windup_row(n, b.phase),
        (Mode::Attack, AttackId::Pan) => 3,
        (Mode::Attack, AttackId::Swing) => 5,
        (Mode::Attack, AttackId::Tip) => 7,
        (Mode::Attack, AttackId::Weights) => 9,
        (Mode::Attack, AttackId::Whirl) => 13,
        (Mode::Attack, _) => 11,
        _ if moving => 1,
        _ => 0,
    };
    PHASE_ROWS[row][usize::from(b.phase.clamp(1, 3) - 1)]
}
