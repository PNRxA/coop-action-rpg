//! **Boss, keeper style** (the Caretaker): somebody told it to put away what nobody uses. It shares the boss
//! framework in `boss.rs` (dormant until a player is near, intro, HP-threshold phases, stagger meter, wipe
//! reset, player scaling). Its arena has wakelamps ([`super::super::daylight`]). Its moves (the phase's pattern):
//!
//! - **Broom** (its Sweep): drawn back along the floor, then a long low sweep in front (`swing_box`) and a roll of
//!   dust that runs on: jump both, or be behind.
//! - **Beat**: the broom held up over a marked spot (`Windup`, `aim` = the spot), then down (`pan_box`, as high
//!   as the broom was: a ledge over the spot is no shelter): waves both ways.
//! - **Reach** (its Cap): it walks up to a lamp, a ring closes round it (`aim` = the lamp, `w` = which, counted from
//!   1), and the cone is on it, for `cap_secs` or `cap_blows` blows. Two at a time from phase 2 (`k` = those left).
//!   Never the last one, and if it can one that leaves everybody another within reach.
//! - **Cover**: it takes the great sheet by two corners and holds it up (`Windup`, 2.6 s, in phase 3 2.0), and it
//!   falls over the whole room ([`falls`]): no jumping it. Whoever stands in the light of a burning lamp is
//!   spared ([`covers`]). As the sheet goes up it lets go of any cap that keeps somebody from getting to a lamp in time.
//!   Then it stands tangled in it (`Recover`, `n` = Cover): open, its night-light showing ([`light_box`]).
//! - **Shake** (phase 2+): mothballs out of a cloth, one player after another (`k` = shakes left, `cd` = time to
//!   the next). Strikable.
//! - **Turn Out** (phase 2+): wakes what sleeps in the wainscot.
//! - **Spring Clean** (phase 3): folded low behind its broom it runs the whole room and back (`k` = ends still to
//!   come): jump it, or be on a ledge.

use super::super::daylight::Daylight;
use super::super::math::{Rect, V2, approach};
use super::super::projectile::lob_velocity;
use super::boss::{self, pattern_attack, per_phase, phase_speed, start_fight};
use super::defs::{projectile_def, projectile_id};
use super::{AttackId, BrainEvent, Cue, Drive, EnemyBrain, Mode, Sense, rouse};

/// Shortest telegraph the phase speed-ups may produce.
const MIN_WINDUP: f32 = 0.45;
/// How far above its home the arena reaches.
const ARENA_HEIGHT: f32 = 400.0;
/// Someone standing higher than this over the floor is on a ledge.
const LEDGE: f32 = 30.0;
/// It covers and turns out only within this share of `arena_half` of its middle.
const MIDDLE: f32 = 0.5;
/// The box that hurts, and the one that can be hit, while it runs behind its broom.
const CLEAN_HURTS: V2 = V2::new(62.0, 36.0);
const CLEAN_BODY: V2 = V2::new(92.0, 46.0);
/// It turns round at an end of the room in this long.
const TURNS: f32 = 0.22;
/// Beat and Reach keep this far from the arena's walls.
const ROOM: f32 = 24.0;
/// This near to where it wants to stand is there.
const THERE: f32 = 9.0;
/// Somebody needs so long to see what comes (s): what is left of Cover's warning has to be enough for a run.
const SEES: f32 = 0.5;
/// How long the sheet hurts from the moment it is down (s).
const LANDS: f32 = 0.2;
/// Half the box of its night-light.
const LIGHT_HALF: V2 = V2::new(15.0, 17.0);
/// It strides to a lamp, or to where a blow gets at somebody, this much faster than it walks.
const HURRY: f32 = 3.2;
/// The most lamps it looks after.
const LAMPS: u8 = 8;

pub fn is(b: &EnemyBrain) -> bool {
    b.def.is_boss() && b.def.ai.boss.style == "keeper"
}

pub(super) fn windup_for(b: &EnemyBrain, attack: AttackId) -> f32 {
    let bp = &b.def.ai.boss;
    let w = match attack {
        AttackId::Broom => bp.swing_windup,
        AttackId::Beat => bp.pan_windup,
        AttackId::Summon | AttackId::TurnOut => bp.summon_windup,
        // (Always the same: what is heard of them is made to their length.)
        AttackId::Reach => return bp.reach_windup,
        AttackId::Cover => return per_phase(&bp.cover_windup, b.phase),
        AttackId::SpringClean => return bp.whirl_windup,
        _ => return bp.weight_windup,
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
// The great sheet
// ---------------------------------------------------------------------------------------------

/// How the great sheet hangs, on every client from the replicated state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sheet {
    /// It goes up in its hands: so much of the warning is over (0..1).
    Up(f32),
    /// It falls: 0 at the top, 1 on the floor.
    Falls(f32),
    /// It lies over everything: so much of that time is over (0..1).
    Lies(f32),
}

pub fn sheet(b: &EnemyBrain) -> Option<Sheet> {
    if !is(b) || !b.alive() || b.n != AttackId::Cover {
        return None;
    }
    let bp = &b.def.ai.boss;
    Some(match b.mode {
        Mode::Windup => {
            let whole = windup_for(b, AttackId::Cover) * b.stretch;
            Sheet::Up((1.0 - b.t / whole.max(0.1)).clamp(0.0, 1.0))
        }
        Mode::Attack => {
            let since = bp.cover_time - b.t;
            if since < bp.cover_fall {
                Sheet::Falls((since / bp.cover_fall.max(0.05)).clamp(0.0, 1.0))
            } else {
                Sheet::Lies(0.0)
            }
        }
        Mode::Recover => Sheet::Lies((1.0 - b.t / bp.tangled_time.max(0.1)).clamp(0.0, 1.0)),
        _ => return None,
    })
}

/// The sheet comes down on the floor right now: whoever isn't in a light is struck.
pub fn falls(b: &EnemyBrain) -> bool {
    let bp = &b.def.ai.boss;
    let since = bp.cover_time - b.t;
    is(b)
        && b.alive()
        && b.mode == Mode::Attack
        && b.n == AttackId::Cover
        && (bp.cover_fall..bp.cover_fall + LANDS).contains(&since)
}

/// Whether the falling sheet strikes somebody who stands at `feet`: the whole room, up to its roof, but for
/// the lights of burning lamps.
pub fn covers(b: &EnemyBrain, day: Option<&Daylight>, feet: V2) -> bool {
    falls(b) && in_arena(b, feet) && !day.is_some_and(|d| d.lights_up(feet))
}

/// What it does to somebody with so much life at most (the boss's `cover_damage` with everything on it is
/// `dealt`): never all of it at full health.
pub fn cover_harm(b: &EnemyBrain, dealt: i32, max_hp: i32) -> i32 {
    dealt
        .min(max_hp * b.def.ai.boss.cover_most_pct / 100)
        .max(1)
}

/// How long somebody has to run once the sheet goes up (s).
pub fn run_secs(b: &EnemyBrain, phase: u8) -> f32 {
    let bp = &b.def.ai.boss;
    per_phase(&bp.cover_windup, phase) + bp.cover_fall - SEES
}

/// It holds the sheet or lets it fall: nobody may put out a lamp any more ([`super::super::zone_sim`]).
pub fn covering(b: &EnemyBrain) -> bool {
    matches!(sheet(b), Some(Sheet::Up(_) | Sheet::Falls(_)))
}

/// It stands tangled in its own sheet: open.
pub fn tangled(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.mode == Mode::Recover && b.n == AttackId::Cover
}

/// Its night-light for a boss standing at `feet` (every phase and pose holds it elsewhere; in the first
/// two the sheet hides it but for a glimmer).
pub fn light(b: &EnemyBrain, feet: V2) -> V2 {
    let bp = &b.def.ai.boss;
    let o = match b.n {
        AttackId::Cover if b.mode == Mode::Recover => per_phase(&bp.eye_tip, b.phase),
        AttackId::SpringClean if b.mode == Mode::Attack => bp.eye_whirl,
        _ if b.phase == 0 => bp.eye_rest,
        _ => per_phase(&bp.eye, b.phase),
    };
    V2::new(feet.x + o[0] * f32::from(b.facing), feet.y + o[1])
}

/// The box of the light while it can be struck.
pub fn light_box(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    tangled(b).then(|| {
        let l = light(b, feet) - LIGHT_HALF;
        Rect::new(l.x, l.y, 2.0 * LIGHT_HALF.x, 2.0 * LIGHT_HALF.y)
    })
}

// ---------------------------------------------------------------------------------------------
// Boxes
// ---------------------------------------------------------------------------------------------

/// Running the room behind its broom.
pub fn cleaning(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.mode == Mode::Attack && b.n == AttackId::SpringClean
}

pub(super) fn contact_rect(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    cleaning(b).then(|| Rect::from_feet(feet, CLEAN_HURTS.x, CLEAN_HURTS.y))
}

pub(super) fn hurt_rect(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    if cleaning(b) {
        return Some(Rect::from_feet(feet, CLEAN_BODY.x, CLEAN_BODY.y));
    }
    let l = light_box(b, feet)?;
    let s = b.size();
    Some(super::union(&Rect::from_feet(feet, s.x, s.y), &l))
}

/// While it wakes and between two phases nothing gets through to it (harm over time does).
pub(super) fn ringing(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && matches!(b.mode, Mode::PhaseShift | Mode::Intro)
}

/// Its body doesn't hurt: from the moment the sheet goes up until it is out of it again. (The way to a lamp
/// leads past it.)
pub(super) fn harmless(b: &EnemyBrain) -> bool {
    is(b) && b.n == AttackId::Cover && (b.attacking() || b.mode == Mode::Recover)
}

/// What the broom hits on its marked spot while it is live.
pub(super) fn beat_rect(b: &EnemyBrain) -> Option<Rect> {
    let bp = &b.def.ai.boss;
    let since = bp.pan_time - b.t;
    let live = bp.pan_impact..bp.pan_impact + bp.pan_live;
    (is(b) && b.n == AttackId::Beat && live.contains(&since))
        .then(|| Rect::from_feet(b.aim, bp.pan_box[2], bp.pan_box[3]))
}

/// The box of the sweep while it is live.
pub(super) fn broom_box(b: &EnemyBrain) -> Option<[f32; 4]> {
    let bp = &b.def.ai.boss;
    let since = bp.swing_time - b.t;
    (bp.swing_from..bp.swing_from + bp.swing_live)
        .contains(&since)
        .then_some(bp.swing_box)
}

/// The spot under the raised broom (its warning, on every client).
pub fn marked(b: &EnemyBrain) -> Option<V2> {
    (is(b) && b.n == AttackId::Beat && (b.winding_up() || super::pose::pre_impact(b)))
        .then_some(b.aim)
}

/// The feet of the lamp it is about to cap, and how much of the warning is over (0..1).
pub fn capping(b: &EnemyBrain) -> Option<(V2, f32)> {
    (is(b) && b.winding_up() && b.n == AttackId::Reach).then(|| {
        let whole = b.def.ai.boss.reach_windup * b.stretch;
        (b.aim, (1.0 - b.t / whole.max(0.01)).clamp(0.0, 1.0))
    })
}

/// How fast it runs the room.
pub fn clean_speed(b: &EnemyBrain) -> f32 {
    b.def.ai.boss.whirl_speed
}

// ---------------------------------------------------------------------------------------------
// The fight
// ---------------------------------------------------------------------------------------------

/// After damage was applied (alive): the framework's wake-up, phases and stagger.
pub(super) fn on_hit(b: &mut EnemyBrain, blow: u8) {
    let before = b.mode;
    // (With the sheet in its hands, falling or over its head nothing adds to its stagger: the opening is there.)
    let covers = b.n == AttackId::Cover && (b.attacking() || b.mode == Mode::Recover);
    boss::on_hit(b, if covers { 0 } else { blow });
    if b.mode != before && matches!(b.mode, Mode::Stunned | Mode::PhaseShift) {
        (b.k, b.w) = (0, 0);
        b.n = AttackId::None;
    }
}

/// Nobody is left, or it is: its cones come off the lamps.
fn let_go(b: &mut EnemyBrain) {
    for lamp in 0..LAMPS {
        b.events.push(BrainEvent::UncapLamp { lamp });
    }
}

pub(super) fn on_death(b: &mut EnemyBrain) {
    let_go(b);
}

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
        if b.lonely_t >= bp.reset_after {
            b.hp = b.max_hp;
            b.reset_state();
            let_go(b);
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
                begin_attack(b);
            }
            stop
        }
        Mode::Attack => attack(b, s),
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.n = AttackId::None;
                let per = (1.0 - bp.cooldown_per_player * b.players.saturating_sub(1) as f32)
                    .clamp(0.6, 1.0);
                b.cd = def.ai.cooldown / sp * per;
            }
            stop
        }
        _ => {
            b.mode = Mode::Idle;
            match near {
                Some(t) => decide(b, s, t),
                None => stop,
            }
        }
    }
}

/// Walks up to somebody, or to where its next move is made from, and makes it.
fn decide(b: &mut EnemyBrain, s: &Sense, t: V2) -> Drive {
    let bp = &b.def.ai.boss;
    let sp = phase_speed(b);
    let stop = Drive::ground(approach(s.vel.x, 0.0, 900.0 * s.dt));
    let walk = b.def.speed * sp;
    if b.cd > 0.0 {
        b.face_toward(t.x, s.pos.x);
        let dx = t.x - s.pos.x;
        return if dx.abs() > bp.near && s.wall != b.facing {
            Drive::ground(dx.signum() * walk * b.haste)
        } else {
            stop
        };
    }
    let mut a = rouse::boss_answer(b, pattern_attack(bp, b.phase, b.r), t);
    let up = on_ledge(b, s, t);
    let lamps = s.light.filter(|d| d.lamps().iter().any(|l| !l.capped()));
    match a {
        // (No lamp to run to, no sheet.)
        AttackId::Cover if lamps.is_none() => a = AttackId::Beat,
        AttackId::Broom if up => a = AttackId::Beat,
        AttackId::SpringClean if up && b.phase >= 2 => a = AttackId::Shake,
        AttackId::Reach => {
            let i = lamp_to_cap(b, s, t);
            b.w = i.map_or(0, |i| i as u8 + 1);
            if i.is_none() {
                a = AttackId::Beat;
            }
        }
        _ => {}
    }
    // Where it has to stand for that, if not here.
    let stand = match a {
        AttackId::Cover | AttackId::TurnOut => {
            let most = bp.arena_half * MIDDLE;
            Some(s.pos.x.clamp(b.home.x - most, b.home.x + most))
        }
        AttackId::Reach => s
            .light
            .and_then(|d| d.lamps().get(usize::from(b.w) - 1))
            .map(|l| beside(b, s.pos.x, l.at.x, bp.reach_at)),
        // Under a ledge it comes near enough for the broom to come down on whoever is up there.
        AttackId::Beat if up => Some(beside(b, s.pos.x, t.x, bp.pan_at)),
        // By a wall a few steps back, so that the waves have room.
        AttackId::Beat => {
            b.face_toward(t.x, s.pos.x);
            let most = bp.arena_half - ROOM;
            let at = s.pos.x + f32::from(b.facing) * bp.pan_at - b.home.x;
            Some(s.pos.x - (at - at.clamp(-most, most)))
        }
        _ => None,
    };
    if let Some(x) = stand
        && (x - s.pos.x).abs() > THERE
    {
        b.face_toward(x, s.pos.x);
        return Drive::ground((x - s.pos.x).signum() * walk * HURRY);
    }
    let aim = match a {
        AttackId::Reach => {
            let l = s
                .light
                .and_then(|d| d.lamps().get(usize::from(b.w) - 1))
                .map_or(t, |l| l.at);
            b.face_toward(l.x, s.pos.x);
            l
        }
        AttackId::Beat => {
            b.face_toward(t.x, s.pos.x);
            let most = bp.arena_half - ROOM;
            let at = s.pos.x + f32::from(b.facing) * bp.pan_at - b.home.x;
            V2::new(b.home.x + at.clamp(-most, most), b.home.y)
        }
        _ => {
            b.face_toward(t.x, s.pos.x);
            t
        }
    };
    if a == AttackId::Cover {
        free_lamps(b, s);
    }
    // (Two caps count as one move of its pattern.)
    if a == AttackId::Reach && b.k == 0 {
        b.k = per_phase(&bp.cap_count, b.phase).max(1);
    }
    if a == AttackId::Reach && b.k > 1 {
        b.k -= 1;
    } else {
        b.k = 0;
        b.r = b.r.wrapping_add(1);
    }
    let w = windup_for(b, a);
    b.begin_windup(a, w, aim);
    stop
}

/// Where to stand so that `x` is `far` in front of it: on the nearer side of it, if there is room.
fn beside(b: &EnemyBrain, from: f32, x: f32, far: f32) -> f32 {
    let most = b.def.ai.boss.arena_half - ROOM;
    let fits = |at: f32| (at - b.home.x).abs() <= most;
    let mut at = [x - far, x + far];
    if (from - at[1]).abs() < (from - at[0]).abs() {
        at.swap(0, 1);
    }
    at.into_iter()
        .find(|a| fits(*a))
        .unwrap_or(at[0])
        .clamp(b.home.x - most, b.home.x + most)
}

/// Whether `t` stands up on something (not just jumping).
fn on_ledge(b: &EnemyBrain, s: &Sense, t: V2) -> bool {
    let i = s.targets.iter().position(|p| *p == t);
    let jumps = i.and_then(|i| s.airborne.get(i)).is_some_and(|a| *a);
    b.home.y - t.y > LEDGE && !jumps
}

/// The lamp to cap next: the one nearest to `t` that leaves everybody another to run to.
fn lamp_to_cap(b: &EnemyBrain, s: &Sense, t: V2) -> Option<usize> {
    let d = s.light?;
    let secs = run_secs(b, b.phase);
    let left = d.lamps().iter().filter(|l| !l.capped()).count();
    if left < 2 {
        return None;
    }
    let near = |i: &usize| (d.lamps()[*i].at.x - t.x).abs();
    let all = 0..d.lamps().len().min(usize::from(LAMPS));
    // (One it is on its way to already stays the one.)
    let kept = usize::from(b.w).checked_sub(1);
    // (With people everywhere it takes any: Cover lets go of it again if it has to.)
    all.filter(|i| !d.lamps()[*i].capped()).min_by(|i, j| {
        let first = |i: &usize| (Some(*i) != kept, !d.may_cap(*i, s.targets, secs));
        (first(i), near(i))
            .partial_cmp(&(first(j), near(j)))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// The sheet goes up: every cap comes off that keeps somebody from getting to a lamp before it falls.
fn free_lamps(b: &mut EnemyBrain, s: &Sense) {
    let Some(d) = s.light else {
        return;
    };
    let secs = run_secs(b, b.phase);
    for p in s.targets {
        if !in_arena(b, *p) || d.in_reach(&[*p], secs, None) {
            continue;
        }
        let capped = d.lamps().iter().enumerate().filter(|(_, l)| l.capped());
        let near =
            capped.min_by(|(_, l), (_, m)| (l.at.x - p.x).abs().total_cmp(&(m.at.x - p.x).abs()));
        if let Some((i, _)) = near {
            let ev = BrainEvent::UncapLamp { lamp: i as u8 };
            if !b.events.contains(&ev) {
                b.events.push(ev);
            }
        }
    }
}

fn recover(b: &mut EnemyBrain, secs: f32) {
    b.mode = Mode::Recover;
    b.t = secs;
}

fn wave(b: &mut EnemyBrain, key: &str, x: f32, dir: f32) {
    let speed = b.def.ai.boss.wave_speed * phase_speed(b).sqrt();
    b.events.push(BrainEvent::Fire {
        kind: projectile_id(key),
        pos: V2::new(x, b.home.y),
        vel: V2::new(dir * speed, 0.0),
        delay: 0.0,
    });
}

fn begin_attack(b: &mut EnemyBrain) {
    let bp = &b.def.ai.boss;
    b.mode = Mode::Attack;
    match b.n {
        AttackId::Broom => b.t = bp.swing_time,
        AttackId::Beat => b.t = bp.pan_time,
        AttackId::Reach => {
            b.events.push(BrainEvent::CapLamp {
                lamp: b.w.saturating_sub(1),
                secs: bp.cap_secs,
                blows: bp.cap_blows,
            });
            b.w = 0;
            b.t = 0.5;
        }
        AttackId::Cover => b.t = bp.cover_time,
        AttackId::TurnOut => {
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
        AttackId::SpringClean => {
            b.k = 2;
            b.cd = 0.0;
            b.t = 4.0 * bp.arena_half / clean_speed(b) + 1.0;
        }
        _ => {
            b.n = AttackId::Shake;
            b.k = per_phase(&bp.weight_count, b.phase).max(1);
            b.cd = 0.0;
            b.t = f32::from(b.k) * bp.weight_gap + 0.3;
        }
    }
}

fn attack(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let bp = &b.def.ai.boss;
    let stop = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    let before = b.t;
    b.t -= dt;
    let passes = |at: f32| before > at && b.t <= at;
    match b.n {
        AttackId::Broom => {
            if passes(bp.swing_time - bp.swing_from) {
                let f = f32::from(b.facing);
                wave(b, "dust_roll", s.pos.x + f * bp.swing_range, f);
            }
        }
        AttackId::Beat => {
            if passes(bp.pan_time - bp.pan_impact) {
                let x = b.aim.x;
                for dir in [-1.0f32, 1.0] {
                    wave(b, "beat_wave", x + dir * 8.0, dir);
                }
            }
        }
        AttackId::Cover => {
            if b.t <= 0.0 {
                recover(b, bp.tangled_time);
            }
            return stop;
        }
        AttackId::SpringClean => return clean(b, s),
        AttackId::Shake => {
            if b.k > 0 && b.cd <= 0.0 {
                shake(b, s);
                b.k -= 1;
                b.cd = bp.weight_gap;
            }
            if b.t <= 0.0 && b.k == 0 {
                recover(b, bp.recover_time);
            }
            return stop;
        }
        _ => {}
    }
    if b.t <= 0.0 {
        // (A second cap follows at once.)
        let secs = if b.n == AttackId::Reach {
            0.3
        } else {
            bp.recover_time
        };
        let more = b.n == AttackId::Reach && b.k > 0;
        recover(b, secs);
        if more {
            b.mode = Mode::Idle;
            b.n = AttackId::None;
            b.cd = 0.0;
        }
    }
    stop
}

fn clean(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let bp = &b.def.ai.boss;
    let f = f32::from(b.facing);
    // (Turning round: `cd` runs down in `EnemyBrain::tick`.)
    if b.cd > 0.0 {
        return Drive::ground(0.0);
    }
    let edge = (s.pos.x - b.home.x) * f >= bp.arena_half - CLEAN_HURTS.x / 2.0 - 8.0;
    if b.t <= 0.0 || edge || s.wall != 0 && s.wall == b.facing {
        b.k = b.k.saturating_sub(1);
        if b.k == 0 || b.t <= 0.0 {
            recover(b, bp.recover_time * 1.3);
        } else {
            b.facing = -b.facing;
            b.cd = TURNS;
        }
        return Drive::ground(0.0);
    }
    Drive::ground(f * clean_speed(b))
}

/// One shake of the cloth: a mothball for the next player in turn (`k` counts), for every third one more.
fn shake(b: &mut EnemyBrain, s: &Sense) {
    let kind = projectile_id("mothball");
    let Some(def) = projectile_def(kind) else {
        return;
    };
    let n = s.targets.len().max(1);
    let from = b.muzzle(s.pos);
    let each = n.div_ceil(3);
    for i in 0..each {
        let turn = usize::from(b.k) * each + i;
        let target = s.targets.get(turn % n).copied().unwrap_or(b.aim);
        let to = target - V2::new(0.0, 8.0);
        let vel = lob_velocity(from, to, def.gravity, b.def.ai.boss.orb_pace, 0.75, 1.5);
        b.events.push(BrainEvent::Fire {
            kind,
            pos: from,
            vel,
            delay: 0.0,
        });
    }
}

/// Sheet rows per pose, by phase (1..3).
pub const PHASE_ROWS: [[&str; 3]; 18] = [
    ["idle", "idle_2", "idle_3"],
    ["walk", "walk_2", "walk_3"],
    ["sweep_windup", "sweep_windup_2", "sweep_windup_3"],
    ["sweep", "sweep_2", "sweep_3"],
    ["beat_windup", "beat_windup_2", "beat_windup_3"],
    ["beat", "beat_2", "beat_3"],
    ["cap_windup", "cap_windup_2", "cap_windup_3"],
    ["cap", "cap_2", "cap_3"],
    ["cover_windup", "cover_windup_2", "cover_windup_3"],
    ["cover", "cover_2", "cover_3"],
    ["tangled", "tangled_2", "tangled_3"],
    ["hurt", "hurt_2", "hurt_3"],
    // (Poses of the later phases; what an earlier one never does has a near one.)
    ["beat_windup", "shake_windup_2", "shake_windup_3"],
    ["beat", "shake_2", "shake_3"],
    ["cap_windup", "turnout_windup_2", "turnout_windup_3"],
    ["cap", "turnout_2", "turnout_3"],
    ["sweep_windup", "sweep_windup_2", "clean_windup_3"],
    ["sweep", "sweep_2", "clean_3"],
];

/// The drawn anticipation of an attack.
pub(super) fn windup_row(n: AttackId, phase: u8) -> &'static str {
    let row = match n {
        AttackId::Broom => 2,
        AttackId::Beat => 4,
        AttackId::Reach => 6,
        AttackId::Cover => 8,
        AttackId::TurnOut => 14,
        AttackId::SpringClean => 16,
        _ => 12,
    };
    PHASE_ROWS[row][usize::from(phase.clamp(1, 3) - 1)]
}

pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    let row = match (b.mode, b.n) {
        // The sheet comes off for good.
        (Mode::PhaseShift, _) if b.phase == 3 => return "unveil",
        (Mode::Stunned | Mode::PhaseShift, _) => 11,
        (Mode::Intro, _) => return "roar",
        (Mode::Idle, _) if b.phase == 0 => return "rest",
        (Mode::Windup, n) => return windup_row(n, b.phase),
        (Mode::Attack, AttackId::Broom) => 3,
        (Mode::Attack, AttackId::Beat) => 5,
        (Mode::Attack, AttackId::Reach) => 7,
        (Mode::Attack, AttackId::Cover) => 9,
        (Mode::Attack, AttackId::TurnOut) => 15,
        (Mode::Attack, AttackId::SpringClean) => 17,
        (Mode::Attack, _) => 13,
        (Mode::Recover, AttackId::Cover) => 10,
        _ if moving => 1,
        _ => 0,
    };
    PHASE_ROWS[row][usize::from(b.phase.clamp(1, 3) - 1)]
}
