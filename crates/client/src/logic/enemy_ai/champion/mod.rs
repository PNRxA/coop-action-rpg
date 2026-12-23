//! **Champion**: the named mini-bosses (docs/MINIBOSSES.md). Each has two or three moves from a
//! shared set of patterns ([`Pattern`], data in `ai.mini.moves`) and one thing that is only its own
//! ([`Own`]: hooks in [`own`], one file per pair of biomes).
//!
//! State on the wire: `phase` 0 asleep / 1 awake, `k` the move being made (index into `moves`), `n` its
//! pattern, `t`, `cd`, `aim` (the locked target or spot, fixed when the wind-up starts), `r` shots or
//! waves left, `w` which move's turn comes next, `meter` and `spot` belong to its own thing.
//!
//! - Asleep (`Idle`, `phase` 0): harmless, sees nobody. A blow wakes it (or someone within `wakes_at`).
//! - `Intro`: rises with a roar; blows ring off it.
//! - `Chase`: walks up (hovers, if it flies) until a move's range fits, taking its moves in turn.
//! - `Windup` / `Attack` / `Recover`: the move. In `Recover` it is open.
//! - `Stunned`: its own thing has gone wrong for it: open for longer.
//! - Nobody standing within `leash` of its place for [`WAITS`] s ([`LONELY`] if nobody stands at all): it goes home, sleeps, and is whole.

pub mod own;

pub mod own_deep;
pub mod own_early;
pub mod own_middle;

use super::super::math::{Rect, V2, approach};
use super::defs::{MiniParams, MoveDef, Own, Pattern};
use super::{
    Archetype, AttackId, BrainEvent, Cue, Drive, EnemyBrain, EnemyDef, Mode, Sense, pose::Clip,
    projectile_def, projectile_id, rouse::GRAVITY,
};
use crate::logic::projectile::lob_velocity;

/// Rising from sleep takes this long.
const WAKE: f32 = 1.1;
/// It gives up this long after the last of its opponents has fallen or left the zone...
const LONELY: f32 = 3.0;
/// ... or after this long while someone still stands somewhere (off its shelf, on the way back up).
const WAITS: f32 = 8.0;
/// ... and wards itself after this long without anyone in reach of its moves.
const PATIENCE: f32 = 4.0;
/// Further up or down than this a blow by hand doesn't reach.
const REACH_Y: f32 = 52.0;
/// Its shots do.
const SHOT_Y: f32 = 190.0;
/// Those that fly keep this far over the floor between their moves.
const HOVER: f32 = 74.0;
/// Two waves of one blow follow each other after this long.
const WAVE_GAP: f32 = 0.4;
const WAVE_SPEED: f32 = 150.0;
/// A leaper steers this fast at most.
const MAX_VX: f32 = 320.0;

/// What only the authority keeps between ticks (a new one starts afresh).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Local {
    /// Seconds until each move may be used again.
    pub ready: [f32; 3],
    /// Free for its own thing.
    pub a: f32,
    pub b: f32,
    pub spots: Vec<V2>,
    /// Things that are still to come: seconds left, where.
    pub due: Vec<(f32, V2)>,
}

/// The wire id of a pattern.
pub fn attack_id(p: Pattern) -> AttackId {
    match p {
        Pattern::Cleave => AttackId::Cleave,
        Pattern::Quake => AttackId::Quake,
        Pattern::Rush => AttackId::Rush,
        Pattern::Vault => AttackId::Vault,
        Pattern::Hail => AttackId::Hail,
        Pattern::Barrage => AttackId::Barrage,
        Pattern::Nova => AttackId::Nova,
        Pattern::Downpour => AttackId::Downpour,
        Pattern::Plunge => AttackId::Plunge,
        Pattern::Own => AttackId::Own,
    }
}

pub(super) fn params(b: &EnemyBrain) -> &'static MiniParams {
    b.def
        .ai
        .mini
        .as_ref()
        .expect("checked when the roster loads")
}

/// The move it is making (or made last).
pub fn current(b: &EnemyBrain) -> Option<&'static MoveDef> {
    if b.def.archetype != Archetype::Champion {
        return None;
    }
    params(b).moves.get(usize::from(b.k))
}

pub fn is(b: &EnemyBrain) -> bool {
    b.def.archetype == Archetype::Champion
}

/// Awake and alive: its bar shows.
pub fn engaged(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.phase > 0
}

/// It found nobody it could get at for so long that it wards itself against far shots (`Chase`: `t`
/// counts the seconds since its last move).
pub fn warded(b: &EnemyBrain) -> bool {
    engaged(b) && b.mode == Mode::Chase && b.t >= PATIENCE
}

/// Someone at `from` stands further from its place than it ever goes.
pub fn out_of_reach(b: &EnemyBrain, from: V2) -> bool {
    is(b) && {
        let (d, leash) = (from - b.home, params(b).leash);
        d.x.abs() >= leash || d.y.abs() >= leash
    }
}

pub fn asleep(b: &EnemyBrain) -> bool {
    is(b) && b.alive() && b.phase == 0
}

// ---------------------------------------------------------------------------------------------
// The shared fight
// ---------------------------------------------------------------------------------------------

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let mp = params(b);
    let dt = s.dt;
    for r in &mut b.mini.ready {
        *r = (*r - dt).max(0.0);
    }
    if b.phase == 0 {
        b.aggro = false;
        b.mode = Mode::Idle;
        let near = |t: &V2| (*t - s.pos).length() < mp.wakes_at;
        if mp.wakes_at > 0.0 && s.targets.iter().any(near) {
            wake(b);
        }
        return go_home(b, s).unwrap_or_else(|| still(b, s));
    }
    // Who is still in the fight.
    let foes: Vec<V2> = s
        .targets
        .iter()
        .copied()
        .filter(|t| (t.x - b.home.x).abs() < mp.leash && (t.y - b.home.y).abs() < mp.leash)
        .collect();
    b.aggro = !foes.is_empty();
    if foes.is_empty() {
        b.lonely_t += dt;
        let patience = if s.targets.is_empty() { LONELY } else { WAITS };
        if b.lonely_t >= patience && !matches!(b.mode, Mode::Attack) {
            fall_asleep(b);
            return still(b, s);
        }
    } else {
        b.lonely_t = 0.0;
    }
    if let Some(d) = own::tick(b, s, &foes) {
        return d;
    }
    match b.mode {
        Mode::Intro => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
                b.t = 0.0;
                b.cd = 0.3;
            }
            still(b, s)
        }
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                begin(b, s, &foes);
            }
            still(b, s)
        }
        Mode::Attack => attack(b, s, &foes),
        Mode::Recover | Mode::Stunned => {
            b.t -= dt;
            if b.t <= 0.0 {
                own::recovered(b, s);
                b.mode = Mode::Chase;
                b.t = 0.0;
                b.cd = b.def.ai.cooldown;
            }
            sunk(b, s)
        }
        _ => chase(b, s, &foes),
    }
}

/// It rises (struck, or someone came too close).
fn wake(b: &mut EnemyBrain) {
    b.phase = 1;
    b.mode = Mode::Intro;
    b.t = WAKE;
    b.w = 0;
    b.lonely_t = 0.0;
    b.mini = Local::default();
    own::wake(b);
    b.events.push(BrainEvent::Cue {
        cue: Cue::Intro,
        arg: 1,
    });
}

/// Everyone has gone: whole again, and asleep once it is home.
fn fall_asleep(b: &mut EnemyBrain) {
    b.hp = b.max_hp;
    b.phase = 0;
    b.meter = 0;
    b.w = 0;
    b.r = 0;
    b.spot = None;
    b.n = AttackId::None;
    b.mode = Mode::Idle;
    b.mini = Local::default();
    b.events.push(BrainEvent::Cue {
        cue: Cue::Reset,
        arg: 0,
    });
}

fn go_home(b: &mut EnemyBrain, s: &Sense) -> Option<Drive> {
    let mp = params(b);
    if mp.flies {
        let d = b.home - s.pos;
        return (d.length() > 3.0).then(|| Drive::fly(d.normalized() * 70.0));
    }
    if mp.rooted {
        return None;
    }
    b.walk_to(s, b.home.x)
}

/// Standing (hanging) where it is.
pub(super) fn still(b: &EnemyBrain, s: &Sense) -> Drive {
    if params(b).flies {
        Drive::fly(V2::new(
            approach(s.vel.x, 0.0, 700.0 * s.dt),
            approach(s.vel.y, 0.0, 700.0 * s.dt),
        ))
    } else {
        Drive::ground(approach(s.vel.x, 0.0, 1000.0 * s.dt))
    }
}

/// Spent: those that fly sink to the floor, in everybody's reach (unless their own thing says not).
fn sunk(b: &EnemyBrain, s: &Sense) -> Drive {
    if params(b).flies && !s.on_floor && own::sinks(b) {
        Drive::fly(V2::new(approach(s.vel.x, 0.0, 700.0 * s.dt), 150.0))
    } else {
        still(b, s)
    }
}

/// The opponent it goes for.
pub(super) fn nearest(from: V2, foes: &[V2]) -> Option<V2> {
    foes.iter()
        .copied()
        .min_by(|a, c| (*a - from).length().total_cmp(&(*c - from).length()))
}

fn chase(b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Drive {
    let mp = params(b);
    let Some(t) = own::target(b, s, foes).or_else(|| nearest(s.pos, foes)) else {
        return go_home(b, s).unwrap_or_else(|| still(b, s));
    };
    b.mode = Mode::Chase;
    b.t += s.dt;
    b.face_toward(t.x, s.pos.x);
    if b.cd <= 0.0
        && (mp.flies || s.on_floor)
        && let Some(i) = pick(b, s, t)
    {
        let m = &mp.moves[i];
        b.k = i as u8;
        b.w = ((i + 1) % mp.moves.len()) as u8;
        b.mini.ready[i] = m.cooldown;
        let aim = own::aim(b, s, t).unwrap_or_else(|| lock(m, s, t));
        let secs = (m.windup * own::windup_mul(b)).max(0.42);
        b.begin_windup(attack_id(m.pattern), secs, aim);
        own::windup(b, s, foes);
        return still(b, s);
    }
    if mp.rooted {
        return still(b, s);
    }
    if mp.flies {
        // Over them, a little to one side.
        let floor = floor_under(s, t).unwrap_or(t.y);
        let side = if s.pos.x >= t.x { 40.0 } else { -40.0 };
        let to = V2::new(t.x + side, floor - own::hover(b).unwrap_or(HOVER));
        let d = to - s.pos;
        let v = d.normalized() * (d.length() * 2.5).min(b.def.chase_speed * 2.2);
        return Drive::fly(v);
    }
    let dx = (t.x - s.pos.x).abs();
    if b.blocked_ahead(s) || dx < b.def.size[0] * 0.5 + 12.0 {
        return still(b, s);
    }
    Drive::ground(f32::from(b.facing) * b.def.chase_speed * b.speed_mul() * own::speed_mul(b))
}

/// The next move in turn that fits where `t` stands.
fn pick(b: &EnemyBrain, s: &Sense, t: V2) -> Option<usize> {
    let moves = &params(b).moves;
    let (dx, dy) = ((t.x - s.pos.x).abs(), (t.y - s.pos.y).abs());
    (0..moves.len())
        .map(|i| (usize::from(b.w) + i) % moves.len())
        .find(|i| {
            let m = &moves[*i];
            let far = match m.pattern {
                Pattern::Cleave | Pattern::Quake | Pattern::Rush => REACH_Y,
                Pattern::Nova => m.radius,
                Pattern::Vault => 70.0,
                _ => SHOT_Y,
            };
            b.mini.ready[*i] <= 0.0
                && (m.range[0]..=m.range[1]).contains(&dx)
                && dy <= far
                && own::may(b, s, *i, t)
        })
}

/// Where a move is aimed when its wind-up starts (it keeps to that).
fn lock(m: &MoveDef, s: &Sense, t: V2) -> V2 {
    match m.pattern {
        Pattern::Vault | Pattern::Plunge => V2::new(t.x, floor_under(s, t).unwrap_or(t.y)),
        Pattern::Barrage => t - V2::new(0.0, 13.0),
        _ => t,
    }
}

pub(super) fn floor_under(s: &Sense, t: V2) -> Option<f32> {
    match &s.footing {
        Some(f) => f.floor_below(t - V2::new(0.0, 1.0), 200.0),
        None => Some(t.y),
    }
}

/// Seconds since the attack went live.
pub(super) fn into(b: &EnemyBrain, m: &MoveDef) -> f32 {
    m.time - b.t
}

/// The wind-up is over.
fn begin(b: &mut EnemyBrain, s: &Sense, foes: &[V2]) {
    let Some(m) = current(b) else {
        b.mode = Mode::Chase;
        return;
    };
    b.mode = Mode::Attack;
    b.t = m.time;
    b.r = 0;
    match m.pattern {
        Pattern::Quake => b.r = m.waves.max(1),
        Pattern::Hail | Pattern::Barrage => {
            b.r = (u32::from(m.shots.max(1)) + b.players.min(4) / 2) as u8;
            b.t = 0.0;
        }
        Pattern::Downpour => {
            b.r = m.volleys.max(1);
            b.t = 0.0;
        }
        _ => {}
    }
    own::begin(b, s, m, foes);
}

/// The blow is spent.
pub(super) fn finish(b: &mut EnemyBrain, s: &Sense, m: &MoveDef) {
    b.mode = Mode::Recover;
    b.t = m.recover;
    own::finish(b, s, m);
}

/// Its own thing has gone wrong for it: down for `secs`.
pub(super) fn topple(b: &mut EnemyBrain, secs: f32) {
    b.mode = Mode::Stunned;
    b.t = secs;
    b.events.push(BrainEvent::Cue {
        cue: Cue::Stagger,
        arg: 0,
    });
}

/// Waves along the floor both ways from its feet.
pub(super) fn waves(b: &mut EnemyBrain, s: &Sense, m: &MoveDef) {
    let kind = projectile_id(&m.proj);
    if kind == 0 {
        return;
    }
    let speed = if m.pattern == Pattern::Quake && m.speed > 0.0 {
        m.speed
    } else {
        WAVE_SPEED
    };
    for dir in [-1.0f32, 1.0] {
        fire(
            b,
            kind,
            V2::new(s.pos.x + dir * (b.def.size[0] * 0.5 + 6.0), s.pos.y),
            V2::new(dir * speed, 0.0),
            0.0,
        );
    }
}

pub(super) fn fire(b: &mut EnemyBrain, kind: u8, pos: V2, vel: V2, delay: f32) {
    b.events.push(BrainEvent::Fire {
        kind,
        pos,
        vel,
        delay,
    });
}

/// A marked area of `proj` on the floor under `at`, `delay` s before it hurts.
pub(super) fn mark(b: &mut EnemyBrain, s: &Sense, proj: &str, at: V2, delay: f32) {
    let Some(y) = floor_under(s, at) else {
        return;
    };
    fire(b, projectile_id(proj), V2::new(at.x, y), V2::ZERO, delay);
}

/// Lobs one of `proj` onto `at`.
pub(super) fn lob(b: &mut EnemyBrain, s: &Sense, proj: &str, at: V2) {
    let ap = &b.def.ai;
    let kind = projectile_id(proj);
    let g = projectile_def(kind).map_or(420.0, |p| p.gravity).max(120.0);
    let from = b.muzzle(s.pos);
    let v = lob_velocity(from, at, g, ap.pace, ap.flight_min, ap.flight_max);
    fire(b, kind, from, v, 0.0);
}

/// One straight shot of a barrage: the `i`-th of `n` over the fan.
fn bolt(b: &mut EnemyBrain, s: &Sense, m: &MoveDef, i: u8, n: u8) {
    let from = b.muzzle(s.pos);
    let d = (b.aim - from).normalized();
    let k = if n > 1 {
        f32::from(i) / f32::from(n - 1) - 0.5
    } else {
        0.0
    };
    let a = d.y.atan2(d.x) + k * m.fan;
    let v = V2::new(a.cos(), a.sin()) * m.speed.max(120.0);
    fire(b, projectile_id(&m.proj), from, v, 0.0);
}

fn attack(b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Drive {
    let Some(m) = current(b) else {
        b.mode = Mode::Chase;
        return still(b, s);
    };
    let dt = s.dt;
    match m.pattern {
        Pattern::Own => own::attack(b, s, m, foes),
        Pattern::Cleave | Pattern::Nova => {
            b.t -= dt;
            if b.t <= 0.0 {
                finish(b, s, m);
            } else if m.lunge > 0.0 && !b.blocked_ahead(s) {
                return Drive::ground(f32::from(b.facing) * m.lunge);
            }
            still(b, s)
        }
        Pattern::Quake => {
            let before = into(b, m);
            b.t -= dt;
            let total = m.waves.max(1);
            let sent = total - b.r;
            if b.r > 0 && before >= f32::from(sent) * WAVE_GAP {
                b.r -= 1;
                waves(b, s, m);
            }
            if b.t <= 0.0 && b.r == 0 {
                finish(b, s, m);
            }
            still(b, s)
        }
        Pattern::Rush => {
            b.t -= dt;
            if b.t <= 0.0 || b.blocked_ahead(s) {
                finish(b, s, m);
                return still(b, s);
            }
            Drive::ground(f32::from(b.facing) * m.speed)
        }
        Pattern::Vault => vault(b, s, m),
        Pattern::Plunge => plunge(b, s, m),
        Pattern::Hail => {
            b.t -= dt;
            if b.t <= 0.0 {
                if b.r == 0 {
                    finish(b, s, m);
                    return still(b, s);
                }
                b.r -= 1;
                b.t = m.gap;
                // Round them all, the first at each on the spot, the next beside it.
                let i = usize::from(b.r);
                if let Some(t) = foes.get(i % foes.len().max(1)) {
                    let k = [0.0, 1.0, -1.0, 2.0, -2.0][i % 5];
                    lob(b, s, &m.proj, V2::new(t.x + k * m.spread, t.y - 8.0));
                }
            }
            still(b, s)
        }
        Pattern::Barrage => {
            b.t -= dt;
            let n = (u32::from(m.shots.max(1)) + b.players.min(4) / 2) as u8;
            while b.t <= 0.0 && b.r > 0 {
                b.r -= 1;
                b.t += m.gap;
                bolt(b, s, m, n.saturating_sub(1 + b.r).min(n - 1), n);
                if m.gap > 0.0 {
                    break;
                }
            }
            if b.r == 0 && b.t <= 0.0 {
                finish(b, s, m);
            }
            still(b, s)
        }
        Pattern::Downpour => {
            b.t -= dt;
            if b.t <= 0.0 {
                if b.r == 0 {
                    finish(b, s, m);
                    return still(b, s);
                }
                b.r -= 1;
                b.t = if b.r > 0 { m.gap } else { 0.25 };
                downpour(b, s, m, foes);
            }
            still(b, s)
        }
    }
}

/// The marks of a downpour show this long.
pub const MARKED: f32 = 0.75;

fn downpour(b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) {
    let n = m.shots.max(1);
    if m.line {
        let dir = f32::from(b.facing);
        for i in 0..n + 2 {
            let x = s.pos.x + dir * (b.def.size[0] * 0.5 + 18.0 + f32::from(i) * m.spread);
            let at = V2::new(x, s.pos.y);
            mark(b, s, &m.proj, at, MARKED + f32::from(i) * m.gap);
        }
        return;
    }
    for t in foes {
        for i in 0..n {
            let k = [0.0, 1.0, -1.0, 2.0, -2.0][usize::from(i) % 5];
            let at = V2::new(t.x + k * m.spread, t.y);
            mark(b, s, &m.proj, at, MARKED + 0.12 * f32::from(i));
        }
    }
}

/// Springs in an arc onto its mark (as a leaper does).
pub(super) fn vault(b: &mut EnemyBrain, s: &Sense, m: &MoveDef) -> Drive {
    let d = b.aim - s.pos;
    if b.r == 0 {
        b.r = 1;
        let up = (-d.y).max(0.0) + m.arc.max(24.0);
        let vy = (2.0 * GRAVITY * up).sqrt();
        b.t = vy / GRAVITY + (2.0 * (m.arc.max(24.0) + d.y.max(0.0)) / GRAVITY).sqrt();
        return Drive {
            vy: Some(-vy),
            ..steer(b, s)
        };
    }
    b.t -= s.dt;
    if s.on_floor && s.vel.y >= 0.0 && b.t < 0.3 {
        if m.waves > 0 {
            waves(b, s, m);
        }
        finish(b, s, m);
        return Drive::ground(0.0);
    }
    if b.t < -1.2 {
        finish(b, s, m);
    }
    steer(b, s)
}

fn steer(b: &EnemyBrain, s: &Sense) -> Drive {
    let vx = (b.aim.x - s.pos.x) / b.t.max(s.dt).max(0.02);
    Drive::ground(vx.clamp(-MAX_VX, MAX_VX))
}

/// Down onto its mark, for those that hang or fly.
pub(super) fn plunge(b: &mut EnemyBrain, s: &Sense, m: &MoveDef) -> Drive {
    let d = b.aim - s.pos;
    if b.r == 0 {
        b.r = 1;
        b.t = d.length() / m.speed.max(100.0) + 0.6;
    }
    b.t -= s.dt;
    let there = d.length() < m.speed * s.dt * 1.5 + 2.0;
    if there || s.on_floor && b.t < 0.6 || b.t <= 0.0 {
        if m.waves > 0 {
            waves(b, s, m);
        }
        finish(b, s, m);
        return Drive::hold();
    }
    Drive::fly(d.normalized() * m.speed)
}

// ---------------------------------------------------------------------------------------------
// What the rest of the brain asks
// ---------------------------------------------------------------------------------------------

/// Struck (it still stands).
pub(super) fn on_hit(b: &mut EnemyBrain, knock: V2) {
    if b.phase == 0 {
        wake(b);
        return;
    }
    let mp = params(b);
    own::on_hit(b, knock);
    if mp.stagger_hits > 0 && mp.own == Own::None {
        b.meter += 1;
        if b.meter >= mp.stagger_hits {
            b.meter = 0;
            topple(b, 2.2);
        }
    }
}

/// Percent of a blow it takes.
pub fn damage_pct(b: &EnemyBrain, knock: V2) -> i32 {
    own::damage_pct(b, knock)
}

/// A blow does nothing at all: still rising.
pub(super) fn rings_off(b: &EnemyBrain, knock: V2) -> bool {
    b.alive() && b.mode == Mode::Intro && b.phase > 0 && knock != V2::ZERO
}

/// Open to blows right now (drawn in gold, extra damage).
pub(super) fn open(b: &EnemyBrain) -> bool {
    is(b)
        && b.phase > 0
        && (matches!(b.mode, Mode::Recover | Mode::Stunned) && !own::shut(b) || own::open(b))
}

pub(super) fn untouchable(b: &EnemyBrain) -> bool {
    is(b) && own::untouchable(b)
}

/// How big it is right now (the Held Breath swells).
pub fn scale(b: &EnemyBrain) -> f32 {
    if is(b) { own::scale(b) } else { 1.0 }
}

/// Authority: somebody struck one of its shots (its key) out of the air.
pub fn struck(b: &mut EnemyBrain, shot: &str) {
    if engaged(b) {
        own::struck(b, shot);
    }
}

/// Which frames of the row its live move shows.
pub(super) fn clip(b: &EnemyBrain) -> Clip {
    own::clip(b).unwrap_or_default()
}

/// Damage of touching its body now: only as it leaps, rushes or plunges.
pub(super) fn contact(b: &EnemyBrain) -> i32 {
    let live = b.mode == Mode::Attack
        && (matches!(b.n, AttackId::Rush | AttackId::Vault | AttackId::Plunge)
            || b.n == AttackId::Own && own::body_hurts(b));
    if live { b.def.attack } else { 0 }
}

/// The live melee box of its move.
pub(super) fn strike(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    let m = current(b)?;
    match m.pattern {
        Pattern::Cleave => {}
        // (The box is the blow itself; the waves go on after it.)
        Pattern::Quake if into(b, m) < 0.2 => {}
        Pattern::Own => return own::strike(b, feet, m),
        _ => return None,
    }
    (m.hit[2] > 0.0).then(|| b.front_box(m.hit, feet))
}

/// A live burst all round: middle and radius. Every client tests its own player against it.
pub fn burst(b: &EnemyBrain, feet: V2) -> Option<(V2, f32)> {
    if !is(b) || !b.alive() || b.mode != Mode::Attack {
        return None;
    }
    let m = current(b)?;
    let r = match m.pattern {
        Pattern::Nova => m.radius,
        Pattern::Own => own::burst_radius(b, m)?,
        _ => return None,
    };
    Some((middle(b, feet), r))
}

pub fn middle(b: &EnemyBrain, feet: V2) -> V2 {
    feet - V2::new(0.0, b.def.size[1] * 0.5)
}

/// Where danger is about to be, for the marks every client draws during a wind-up (and until it is
/// over).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Danger {
    /// This box is about to be struck.
    Box(Rect),
    /// This circle.
    Circle(V2, f32),
    /// It comes down here.
    Spot(V2),
    /// Along this line.
    Line(V2, V2),
}

pub fn danger(b: &EnemyBrain, feet: V2) -> Vec<Danger> {
    if !is(b) || !b.alive() || !(b.mode == Mode::Windup || b.mode == Mode::Attack) {
        return Vec::new();
    }
    let Some(m) = current(b) else {
        return Vec::new();
    };
    let up = b.mode == Mode::Windup;
    match m.pattern {
        Pattern::Cleave | Pattern::Quake if up => {
            let mut r = b.front_box(m.hit, feet);
            // (A lunge carries the blow on.)
            let l = m.lunge * m.time;
            if b.facing < 0 {
                r.pos.x -= l;
            }
            r.size.x += l;
            vec![Danger::Box(r)]
        }
        Pattern::Nova if up => vec![Danger::Circle(middle(b, feet), m.radius)],
        Pattern::Rush if up => {
            let y = feet.y - 6.0;
            let l = f32::from(b.facing) * m.speed * m.time;
            vec![Danger::Line(V2::new(feet.x, y), V2::new(feet.x + l, y))]
        }
        Pattern::Vault | Pattern::Plunge => vec![Danger::Spot(own::lands(b))],
        Pattern::Barrage if up => {
            let from = b.muzzle(feet);
            vec![Danger::Line(from, from + (b.aim - from) * 1.4)]
        }
        Pattern::Own => own::danger(b, feet, m),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// Looks
// ---------------------------------------------------------------------------------------------

fn rows(anim: &str) -> (&'static str, &'static str) {
    match anim {
        "a" => ("a_windup", "a"),
        "b" => ("b_windup", "b"),
        _ => ("c_windup", "c"),
    }
}

/// The wind-up row of a pattern (no mini-boss uses one pattern twice).
pub(super) fn windup_row(def: &EnemyDef, attack: AttackId) -> &'static str {
    let moves = def.ai.mini.iter().flat_map(|m| &m.moves);
    let m = moves.into_iter().find(|m| attack_id(m.pattern) == attack);
    m.map_or("a_windup", |m| rows(&m.anim).0)
}

/// How its body is drawn beyond the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Posture {
    /// Head down, on the ceiling.
    pub turned: bool,
    /// Tilted about its feet by this much (radians, to the right).
    pub tilt: f32,
    /// Drawn facing this way whatever way it faces (0: as it faces).
    pub side: i8,
}

pub fn posture(b: &EnemyBrain) -> Posture {
    if is(b) && b.alive() && b.phase > 0 {
        own::posture(b)
    } else {
        Posture::default()
    }
}

pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    if b.phase == 0 {
        return if moving { "walk" } else { "rest" };
    }
    if let Some(row) = own::row(b, moving) {
        return row;
    }
    match b.mode {
        Mode::Attack => current(b).map_or("a", |m| rows(&m.anim).1),
        Mode::Recover => "tired",
        Mode::Stunned => "tired",
        _ if moving => "walk",
        _ => "idle",
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_early;

#[cfg(test)]
mod tests_deep;

#[cfg(test)]
mod tests_middle;
