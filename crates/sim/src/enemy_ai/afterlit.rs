//! **Afterlit** bosses (docs/REMATCHES.md): a region's boss as its hall remembers it, fought again by choice.
//!
//! In the roster one is a kind of its own that [`EnemyDef::remembers`] the ordinary one: everything it does
//! not say is as there. It keeps that one's brain, and has besides:
//!
//! - **Own moves** (`ai.boss.own`, [`OwnMove`]), named in the patterns like the others. Each has a wind-up row
//!   `<name>_windup` and a strike row `<name>`, whose frames begin at the move's `beats`, so that a blow is
//!   drawn when it lands. What hurts is a box in front of the body (`hits`) or shots and marked spots
//!   (`fires`), both by the seconds since the strike began.
//! - **Chains**: a pattern's entry that ends in `+` goes over into the next without the usual pause.
//!
//! An older game in the same zone knows neither the kind nor the moves: it shows the ordinary boss and
//! none of them hurts its player.

use super::super::math::{Rect, V2, approach};
use super::defs::{EnemyDef, projectile_id};
use super::pose::Clip;
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};
use serde::Deserialize;

/// The pause after a chained move (s): long enough for the next wind-up to be seen as one of its own.
const CHAINED: f32 = 0.12;
/// With more players than this each gets one spot and not all of a move's: the floor would be full of them.
const CROWD: usize = 3;
/// Wind-ups of own moves are never shorter, however fast the phase (s).
const MIN_WINDUP: f32 = 0.6;

/// A box in front of the body that hurts from `from` to `to`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Span {
    pub from: f32,
    pub to: f32,
    /// x, y, w, h from the feet, facing right.
    pub rect: [f32; 4],
}

/// Who a [`Fire`]'s places are counted from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    /// Its feet, the way it faces.
    #[default]
    Body,
    /// The middle of its hall.
    Home,
    /// Where it is, in the air too.
    Here,
    /// The spot it locked on when it began.
    Aim,
    /// Each player where they stand now.
    Players,
}

/// Shots or marked spots that go at `at`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct Fire {
    pub at: f32,
    pub proj: String,
    pub on: From,
    /// Px to the side, one for each.
    pub xs: Vec<f32>,
    /// Px over the floor.
    pub up: f32,
    /// Also the same to the other side.
    pub both: bool,
    /// Px/s, the way it faces (the other side's the other way).
    pub vel: [f32; 2],
    /// How long each is only marked, and how much longer the next one than the one before it.
    pub delay: f32,
    pub step: f32,
    /// Only from this phase on.
    pub phase: u8,
}

impl Default for Fire {
    fn default() -> Self {
        Self {
            at: 0.0,
            proj: String::new(),
            on: From::Body,
            xs: vec![0.0],
            up: 0.0,
            both: false,
            vel: [0.0; 2],
            delay: 0.0,
            step: 0.0,
            phase: 1,
        }
    }
}

/// A move only an afterlit boss has.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct OwnMove {
    /// Of the attack ([`AttackId::name`]) and its rows.
    pub name: String,
    /// The wind-up's row (from the name).
    #[serde(skip)]
    pub wound: String,
    pub windup: f32,
    /// From the strike's first frame to the last one's end.
    pub time: f32,
    pub recover: f32,
    /// When each frame of the strike's row begins.
    pub beats: Vec<f32>,
    pub hits: Vec<Span>,
    pub fires: Vec<Fire>,
    /// (from, to, px/s the way it faces, px/s down): how it moves. It goes nowhere else.
    pub go: Vec<[f32; 4]>,
    /// (from, to, px over its hall's floor): it is at that height by then, whether it flies or is hauled up.
    pub sink: Vec<[f32; 3]>,
    /// The strip of floor marked while it winds up (x, width from the feet, facing right).
    pub warn: Option<[f32; 2]>,
    /// Nobody nearer than this: it does `instead`.
    pub reach: Option<f32>,
    pub instead: String,
}

/// What the move `n` is, if it is one of `def`'s own.
pub fn own(def: &'static EnemyDef, n: AttackId) -> Option<&'static OwnMove> {
    let list = &def.ai.boss.own;
    list.iter().find(|m| m.name == n.name())
}

/// Seconds since the strike began.
fn since(b: &EnemyBrain, m: &OwnMove) -> f32 {
    m.time - b.t
}

/// The own move whose strike is under way, and for how long it has been.
pub fn striking(b: &EnemyBrain) -> Option<(&'static OwnMove, f32)> {
    if !b.alive() || b.mode != Mode::Attack {
        return None;
    }
    own(b.def, b.n).map(|m| (m, since(b, m)))
}

pub fn windup_row(def: &'static EnemyDef, n: AttackId) -> Option<&'static str> {
    own(def, n).map(|m| m.wound.as_str())
}

/// The frame of the strike's row that is due.
pub(super) fn clip(b: &EnemyBrain) -> Option<Clip> {
    let (m, t) = striking(b)?;
    let due = m.beats.iter().filter(|at| **at <= t + 1e-3).count();
    Some(Clip::Hold(due.saturating_sub(1) as u32))
}

/// Nothing has been dealt yet of a strike that has begun.
pub(super) fn before_blow(b: &EnemyBrain) -> bool {
    striking(b).is_some_and(|(m, t)| m.hits.first().is_some_and(|h| t < h.from))
}

/// The box that hurts now (from the feet, facing right).
pub(super) fn strike_box(b: &EnemyBrain) -> Option<[f32; 4]> {
    let (m, t) = striking(b)?;
    let live = m.hits.iter().find(|h| (h.from..h.to).contains(&t));
    live.map(|h| h.rect)
}

/// Its body does as much as a blow while it throws itself somewhere.
pub(super) fn charging(b: &EnemyBrain) -> bool {
    striking(b).is_some_and(|(m, t)| {
        m.go.iter()
            .any(|g| (g[0]..g[1]).contains(&t) && g[2].abs() > 150.0)
    })
}

/// The strip of floor its wind-up marks: middle (from the feet) and width.
pub fn marked(b: &EnemyBrain) -> Option<(f32, f32)> {
    let early = b.alive() && (b.mode == Mode::Windup || before_blow(b));
    let m = own(b.def, b.n).filter(|_| early)?;
    let [x, w] = m.warn?;
    Some(((x + w / 2.0) * f32::from(b.facing), w))
}

/// The floor its marks lie on, when it stands or hangs at `feet`.
pub fn floor(b: &EnemyBrain, feet: V2) -> f32 {
    let up = flies(b.def) || own(b.def, b.n).is_some_and(|m| !m.sink.is_empty());
    if up { b.home.y } else { feet.y }
}

/// How long it waits after the move it has just made: `usual`, or hardly if that one is chained to the next.
pub(super) fn pause(b: &EnemyBrain, usual: f32) -> f32 {
    let p = &b.def.ai.boss.patterns;
    let i = usize::from(b.phase.max(1) - 1);
    let Some(p) = p.get(i).or(p.last()).filter(|p| !p.is_empty()) else {
        return usual;
    };
    let last = usize::from(b.r.wrapping_sub(1)) % p.len();
    if p[last].ends_with('+') {
        CHAINED.min(usual)
    } else {
        usual
    }
}

/// Its turn: if the pattern says one of its own moves, it winds up for that.
pub(super) fn choose(b: &mut EnemyBrain, t: V2, at: V2, sp: f32) -> bool {
    if b.def.ai.boss.own.is_empty() {
        return false;
    }
    let n = super::boss::pattern_attack(&b.def.ai.boss, b.phase, b.r);
    let Some(mut m) = own(b.def, n) else {
        return false;
    };
    if m.reach.is_some_and(|r| (t.x - at.x).abs() > r) {
        match own(b.def, AttackId::from_name(&m.instead)) {
            Some(other) => m = other,
            None => return false,
        }
    }
    b.r = b.r.wrapping_add(1);
    b.k = 1;
    let secs = (m.windup / sp.sqrt()).max(MIN_WINDUP.min(m.windup));
    b.begin_windup(AttackId::from_name(&m.name), secs, t);
    true
}

/// The wind-up or strike of one of its own moves (`None`: it is at something else).
pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Option<Drive> {
    let m = own(b.def, b.n)?;
    let def = b.def;
    let still = || {
        let v = approach(s.vel.x, 0.0, 900.0 * s.dt);
        if flies(def) {
            Drive::fly(V2::new(v, approach(s.vel.y, 0.0, 4000.0 * s.dt)))
        } else {
            Drive::ground(v)
        }
    };
    match b.mode {
        Mode::Windup => {
            b.t -= s.dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = m.time;
                fire(b, m, s, -1.0, 0.0);
            }
            Some(still())
        }
        Mode::Attack => {
            let before = since(b, m);
            b.t -= s.dt;
            let now = since(b, m);
            fire(b, m, s, before, now);
            let go = m.go.iter().find(|g| (g[0]..g[1]).contains(&now));
            let mut d = match go {
                Some([_, _, vx, vy]) => {
                    let vx = vx * f32::from(b.facing);
                    if flies(b.def) {
                        Drive::fly(V2::new(vx, *vy))
                    } else {
                        Drive::ground(vx)
                    }
                }
                None => still(),
            };
            if let Some([_, to, up]) = m.sink.iter().find(|k| (k[0]..k[1]).contains(&now)) {
                d.vy = Some((b.home.y - up - s.pos.y) / (to - now).max(s.dt));
            }
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = m.recover;
            }
            Some(d)
        }
        _ => None,
    }
}

fn flies(def: &EnemyDef) -> bool {
    def.ai.boss.style == "sough"
}

/// Everything of `m` that is due after `before` and by `now` leaves.
fn fire(b: &mut EnemyBrain, m: &'static OwnMove, s: &Sense, before: f32, now: f32) {
    let floor = floor(b, s.pos);
    let half = b.def.ai.boss.arena_half;
    let face = f32::from(b.facing);
    for f in &m.fires {
        if f.phase > b.phase || !(before < f.at && f.at <= now) {
            continue;
        }
        let kind = projectile_id(&f.proj);
        let from: Vec<(V2, f32)> = match f.on {
            From::Body => vec![(V2::new(s.pos.x, floor), face)],
            From::Here => vec![(s.pos, face)],
            From::Home => vec![(V2::new(b.home.x, floor), 1.0)],
            From::Aim => vec![(V2::new(b.aim.x, floor), 1.0)],
            From::Players if s.targets.is_empty() => vec![(V2::new(b.aim.x, floor), 1.0)],
            From::Players => s
                .targets
                .iter()
                .map(|t| (V2::new(t.x, floor), 1.0))
                .collect(),
        };
        let crowd = f.on == From::Players && from.len() > CROWD;
        let xs = &f.xs[..if crowd { f.xs.len().min(1) } else { f.xs.len() }];
        for (at, side) in from {
            let sides: &[f32] = if f.both { &[1.0, -1.0] } else { &[1.0] };
            for way in sides {
                for (i, x) in xs.iter().enumerate() {
                    let x = at.x + x * side * way;
                    // (Nothing stands up in the rock.)
                    if half > 0.0 && (x - b.home.x).abs() > half {
                        continue;
                    }
                    b.events.push(BrainEvent::Fire {
                        kind,
                        pos: V2::new(x, at.y - f.up),
                        vel: V2::new(f.vel[0] * side * way, f.vel[1]),
                        delay: f.delay + f.step * i as f32,
                    });
                }
            }
        }
    }
}

/// The box a hit of `m` covers at some time, for whoever has to judge a way out.
pub fn reach_of(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    let m = own(b.def, b.n).filter(|_| matches!(b.mode, Mode::Windup | Mode::Attack))?;
    let r = m.hits.iter().map(|h| b.front_box(h.rect, feet));
    r.reduce(|a, c| super::union(&a, &c))
}
