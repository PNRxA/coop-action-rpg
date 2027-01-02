//! **Rare foes** (docs/MINIBOSSES.md): one that flees, one that hides, one that calls others. None of
//! them hunts anybody; what they have in common is that they are worth stopping for.
//!
//! State on the wire, per way:
//!
//! - **flee**: `Idle` ambles round its place; `Intro` startled; `Chase` runs away; `Fall` a hop (`aim`:
//!   where it lands, `t` the flight left); `Recover` out of breath (open); `Burrow` gone (a puff, then
//!   nothing). `cd` is the breath it has left, `meter` how long it has been chased (tenths of a second).
//! - **hide**: `Idle` shut; `Chase` peeks (`t` left, the first moment still opening); `Windup` / `Attack`
//!   the one bite of a prodded one; `Recover` open after it. `cd`: until it next wants to peek.
//! - **call**: `Idle` / `Chase` walks up and down, or keeps its distance; `Windup` ([`AttackId::Call`]) the
//!   call, `Attack` its last note. `cd`: until it may call again.
//!
//! All of them find home again: one that ended up somewhere else walks back when it is left alone, and is
//! back in its place when that doesn't work and nobody is near to see it.

use super::super::math::{Rect, V2, approach};
use super::super::zone::{ObjKind, TILE, ZoneDef, ZoneObject};
use super::defs::RareWay;
use super::{
    Archetype, AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense, rouse, rouse::GRAVITY,
};

/// Seconds it runs before it has to catch its breath.
pub const BREATH: f32 = 4.0;
/// Seconds of being chased until it is gone.
pub const PATIENCE: f32 = 25.0;
/// It goes this far from its place at most.
const RANGE: f32 = 420.0;
/// Highest ledge it hops up and deepest it hops down (alike, so every hop leads back too).
const HOP: f32 = 52.0;
const HOP_FAR: f32 = 96.0;
const HOP_SPEED: f32 = 240.0;
/// Once cornered it runs past whoever chased it, for this long at most.
const PAST: f32 = 2.5;
/// Seconds between being gone and not being there.
const PUFF: f32 = 0.5;

pub(super) const PEEK: f32 = 1.4;
const OPENING: f32 = 0.25;
/// Nobody may be this close in front of it when it peeks, nor this close at all while it is open.
const IN_FRONT: f32 = 70.0;
const CLOSE: f32 = 48.0;
/// Someone who came closer faster than this (px/s) dashed: too quick for it to shut.
const DASHED: f32 = 190.0;
pub(super) const BITE_WINDUP: f32 = 0.55;
pub(super) const BITE: f32 = 0.2;
const BITE_BOX: [f32; 4] = [-8.0, -18.0, 32.0, 18.0];
pub(super) const AFTER_BITE: f32 = 1.5;
/// Percent of a blow a shut one takes.
const SHUT_PCT: i32 = 10;

/// How far its call carries.
pub const CALL_RANGE: f32 = 400.0;
pub(super) const CALL_WINDUP: f32 = 0.6;
const CALL_EVERY: f32 = 9.0;
const KEEP: [f32; 2] = [100.0, 150.0];

/// Left alone this long somewhere else, with nobody this close, it is back in its place.
const ASTRAY: f32 = 20.0;
const UNSEEN: f32 = 380.0;

/// The spikes on the floors of a zone.
pub fn spikes(zone: &ZoneDef) -> Vec<Rect> {
    let cell = |o: &ZoneObject| {
        let (x, y) = (o.cell.0 as f32 * TILE, o.cell.1 as f32 * TILE);
        matches!(o.kind, ObjKind::Spikes { ceiling: false }).then(|| Rect::new(x, y, TILE, TILE))
    };
    zone.objects.iter().filter_map(cell).collect()
}

fn way(b: &EnemyBrain) -> Option<RareWay> {
    b.def.ai.rare.as_ref().map(|r| r.way)
}

fn is(b: &EnemyBrain, w: RareWay) -> bool {
    way(b) == Some(w)
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    b.aggro = false;
    b.rouse_t = (b.rouse_t - s.dt).max(0.0);
    if let Some(d) = come_home(b, s) {
        return d;
    }
    match way(b) {
        Some(RareWay::Flee) => flee(b, s),
        Some(RareWay::Hide) => hide(b, s),
        Some(RareWay::Call) => call(b, s),
        None => amble(b, s),
    }
}

// ---------------------------------------------------------------------------------------------
// What they share
// ---------------------------------------------------------------------------------------------

fn halt(s: &Sense) -> Drive {
    Drive::ground(approach(s.vel.x, 0.0, 900.0 * s.dt))
}

/// Whoever is closest within `range` and in its sight (one that is shot at sees further:
/// [`EnemyBrain::sight`]).
fn threat(b: &EnemyBrain, s: &Sense, range: f32) -> Option<V2> {
    let eye = |p: V2| p - V2::new(0.0, b.def.size[1] * 0.6);
    s.targets
        .iter()
        .copied()
        .filter(|t| (*t - s.pos).length() < range && s.sees(eye(s.pos), eye(*t)))
        .min_by(|a, c| (*a - s.pos).length().total_cmp(&(*c - s.pos).length()))
}

/// Lost (fallen down a hole, or left somewhere it can't walk back from): home it is.
fn come_home(b: &mut EnemyBrain, s: &Sense) -> Option<Drive> {
    let calm = matches!(b.mode, Mode::Idle);
    let away = (s.pos - b.home).length() > b.def.ai.patrol_radius + 40.0;
    let seen = s.targets.iter().any(|t| (*t - s.pos).length() < UNSEEN);
    b.mini.b = if calm && away && !seen {
        b.mini.b + s.dt
    } else {
        0.0
    };
    let fallen = !s.on_floor && s.pos.y - b.home.y > 240.0;
    if !fallen && b.mini.b < ASTRAY {
        return None;
    }
    b.mini.b = 0.0;
    b.mode = Mode::Idle;
    Some(Drive {
        snap: Some(b.home),
        ..Drive::hold()
    })
}

/// Up and down round its place, never over spikes.
fn amble(b: &mut EnemyBrain, s: &Sense) -> Drive {
    if spikes_ahead(b, s) {
        b.facing = -b.facing;
        return halt(s);
    }
    b.patrol(s)
}

fn spikes_ahead(b: &EnemyBrain, s: &Sense) -> bool {
    let half = b.def.size[0] * 0.5;
    let x = if b.facing > 0 { half } else { -half - 14.0 };
    let ahead = Rect::new(s.pos.x + x, s.pos.y - 12.0, 14.0, 12.0);
    s.hazards.iter().any(|h| h.intersects(&ahead))
}

/// Runs the way it faces at `speed`, hopping over what it can. `None`: there is no way on.
fn run(b: &mut EnemyBrain, s: &Sense, speed: f32) -> Option<Drive> {
    let out = (s.pos.x - b.home.x) * f32::from(b.facing);
    if out > RANGE {
        return None;
    }
    if b.blocked_ahead(s) || spikes_ahead(b, s) {
        let to = landing(b, s)?;
        return Some(hop(b, s, to));
    }
    Some(Drive::ground(f32::from(b.facing) * speed * b.speed_mul()))
}

/// How high over the higher end of a hop its arc goes, and how long it takes.
fn arc(from: V2, to: V2) -> (f32, f32) {
    let over = 14.0 + (to.x - from.x).abs() * 0.2;
    let up = (from.y - to.y).max(0.0) + over;
    let down = (to.y - from.y).max(0.0) + over;
    (
        up,
        ((2.0 * up).sqrt() + (2.0 * down).sqrt()) / GRAVITY.sqrt(),
    )
}

/// The nearest place ahead where it can come down safely, on a ledge or behind a gap.
fn landing(b: &EnemyBrain, s: &Sense) -> Option<V2> {
    let f = s.footing.as_ref()?;
    let size = b.size();
    (2..=(HOP_FAR / 8.0) as i32).find_map(|i| {
        let x = s.pos.x + f32::from(b.facing) * i as f32 * 8.0;
        let y = f.floor_below(V2::new(x, s.pos.y - HOP), HOP * 2.0)?;
        let to = V2::new(x, y);
        let body = Rect::from_feet(to, size.x + 6.0, size.y);
        let (up, secs) = arc(s.pos, to);
        let top = s.pos.y - up - size.y;
        let free = f.holds(to, size)
            && !s.hazards.iter().any(|h| h.intersects(&body))
            && (to.x - s.pos.x).abs() / secs <= HOP_SPEED
            && f.clear(s.pos - V2::new(0.0, 6.0), V2::new(s.pos.x, top))
            && f.clear(V2::new(s.pos.x, top), V2::new(x, top))
            && f.clear(V2::new(x, top), to - V2::new(0.0, 6.0));
        free.then_some(to)
    })
}

fn hop(b: &mut EnemyBrain, s: &Sense, to: V2) -> Drive {
    if !s.on_floor {
        return halt(s);
    }
    let (up, secs) = arc(s.pos, to);
    b.mode = Mode::Fall;
    b.aim = to;
    b.t = secs;
    Drive {
        vy: Some(-(2.0 * GRAVITY * up).sqrt()),
        ..Drive::ground((to.x - s.pos.x) / secs)
    }
}

/// In the air: steers for its landing (`None` once it is down).
fn flying(b: &mut EnemyBrain, s: &Sense) -> Option<Drive> {
    b.t -= s.dt;
    if s.on_floor && s.vel.y >= 0.0 || b.t < -0.8 {
        return None;
    }
    let vx = (b.aim.x - s.pos.x) / b.t.max(0.05);
    Some(Drive::ground(vx.clamp(-HOP_SPEED, HOP_SPEED)))
}

// ---------------------------------------------------------------------------------------------
// Flee
// ---------------------------------------------------------------------------------------------

fn flee(b: &mut EnemyBrain, s: &Sense) -> Drive {
    if b.mode == Mode::Burrow {
        b.t -= s.dt;
        if b.t <= 0.0 {
            b.despawn();
        }
        return Drive::hold();
    }
    let running = b.mode != Mode::Idle;
    let near = threat(
        b,
        s,
        b.sight().max(b.def.aggro * if running { 1.5 } else { 1.0 }),
    );
    if running && near.is_some() {
        // (Made again, the zone goes on from what the wire says.)
        b.mini.a = b.mini.a.max(f32::from(b.meter) / 10.0) + s.dt;
        b.meter = (b.mini.a * 10.0).min(250.0) as u8;
        if b.mini.a >= PATIENCE {
            b.mode = Mode::Burrow;
            b.t = PUFF;
            return Drive::hold();
        }
    }
    let past = &mut b.mini.ready[0];
    *past = (*past - s.dt).max(0.0);
    match b.mode {
        Mode::Fall => flying(b, s).unwrap_or_else(|| {
            b.mode = Mode::Chase;
            halt(s)
        }),
        Mode::Intro => {
            b.t -= s.dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
                b.cd = BREATH;
            }
            halt(s)
        }
        Mode::Recover => {
            b.t -= s.dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
                b.cd = BREATH;
            }
            halt(s)
        }
        Mode::Chase => {
            let Some(t) = near else {
                b.mode = Mode::Idle;
                return halt(s);
            };
            if b.cd <= 0.0 && s.on_floor {
                b.mode = Mode::Recover;
                b.t = b.def.ai.recover_time;
                return halt(s);
            }
            let toward = (t.x - s.pos.x) * f32::from(b.facing) > 0.0;
            if !toward {
                b.mini.ready[0] = 0.0;
            } else if b.mini.ready[0] <= 0.0 {
                // (What it senses ahead is still the other side: it goes on the next tick.)
                b.facing = -b.facing;
                return halt(s);
            }
            run(b, s, b.def.chase_speed).unwrap_or_else(|| {
                b.facing = -b.facing;
                b.mini.ready[0] = PAST;
                halt(s)
            })
        }
        _ => {
            if let Some(t) = near {
                b.face_toward(t.x, s.pos.x);
                b.mode = Mode::Intro;
                b.t = 0.25;
                return halt(s);
            }
            wander(b, s)
        }
    }
}

/// Nobody near: home, hopping back over what it came over, then up and down there.
fn wander(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dx = b.home.x - s.pos.x;
    if dx.abs() <= b.def.ai.patrol_radius {
        return amble(b, s);
    }
    let way = if dx > 0.0 { 1 } else { -1 };
    if b.facing != way {
        b.facing = way;
        return halt(s);
    }
    run(b, s, b.def.chase_speed * 0.4).unwrap_or_else(|| halt(s))
}

// ---------------------------------------------------------------------------------------------
// Hide
// ---------------------------------------------------------------------------------------------

/// `mini.a`: how far the nearest one was a tick ago. `r`: someone dashed in, too quick for it.
fn hide(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dist = |t: &V2| (*t - s.pos).length();
    let gap = s.targets.iter().map(dist).fold(f32::MAX, f32::min);
    let quick = b.mini.a > 0.0 && (b.mini.a - gap) / s.dt.max(0.001) > DASHED;
    b.mini.a = gap;
    b.t = (b.t - s.dt).max(0.0);
    match b.mode {
        Mode::Windup => {
            // Prodded: it looks who that was, then keeps to it.
            if b.r == 0 {
                b.r = 1;
                if let Some(t) = s.targets.iter().min_by(|a, c| dist(a).total_cmp(&dist(c))) {
                    b.face_toward(t.x, s.pos.x);
                }
            }
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = BITE;
            }
        }
        Mode::Attack if b.t <= 0.0 => {
            b.mode = Mode::Recover;
            b.t = AFTER_BITE;
        }
        Mode::Recover if b.t <= 0.0 => shut(b),
        Mode::Chase => {
            if quick && gap < IN_FRONT {
                b.r = 1;
            }
            if b.t <= 0.0 || gap < CLOSE && b.r == 0 {
                shut(b);
            }
        }
        Mode::Idle if b.cd <= 0.0 => {
            // It looks one way, then the other, whichever is clear. (Shut, it doesn't stir.)
            let clear = |side: &i8| {
                let ahead = |t: &V2| {
                    (t.x - s.pos.x) * f32::from(*side) > 0.0
                        && dist(t) < IN_FRONT
                        && (t.y - s.pos.y).abs() < 48.0
                };
                !s.targets.iter().any(ahead)
            };
            match [-b.facing, b.facing].into_iter().find(clear) {
                Some(side) if gap >= CLOSE => {
                    b.facing = side;
                    b.mode = Mode::Chase;
                    b.t = PEEK + OPENING;
                    b.r = 0;
                }
                _ => b.cd = 0.4,
            }
        }
        _ => {}
    }
    halt(s)
}

fn shut(b: &mut EnemyBrain) {
    b.mode = Mode::Idle;
    b.n = AttackId::None;
    b.r = 0;
    // (2.5 to 4.5 s, different every time.)
    b.cd = 2.5 + (super::defs::mix(b.clock.to_bits()) % 21) as f32 / 10.0;
}

/// Shut: it takes next to nothing, and looks like what it stands among.
pub fn hidden(b: &EnemyBrain) -> bool {
    is(b, RareWay::Hide) && b.alive() && b.mode == Mode::Idle
}

// ---------------------------------------------------------------------------------------------
// Call
// ---------------------------------------------------------------------------------------------

/// (`mini.a`: the way it was backing off when it was cornered, `mini.ready[1]`: where.)
fn call(b: &mut EnemyBrain, s: &Sense) -> Drive {
    match b.mode {
        Mode::Windup => {
            b.t -= s.dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = 0.3;
                b.cd = CALL_EVERY;
                b.events.push(BrainEvent::Call { range: CALL_RANGE });
            }
            return halt(s);
        }
        Mode::Attack => {
            b.t -= s.dt;
            if b.t <= 0.0 {
                b.mode = Mode::Chase;
            }
            return halt(s);
        }
        _ => {}
    }
    let Some(t) = threat(b, s, b.sight()) else {
        b.mode = Mode::Idle;
        return wander(b, s);
    };
    b.aggro = true;
    b.mode = Mode::Chase;
    let d = (t.x - s.pos.x).abs();
    if b.cd <= 0.0 && s.on_floor {
        b.face_toward(t.x, s.pos.x);
        b.begin_windup(AttackId::Call, CALL_WINDUP, t);
        return halt(s);
    }
    // Backs away from who comes close, follows who goes: always somebody else in between.
    let out = (t.x - s.pos.x).signum();
    let go = if d < KEEP[0] {
        -out
    } else if d > KEEP[1] {
        out
    } else {
        b.face_toward(t.x, s.pos.x);
        return halt(s);
    };
    // Cornered here already: it keeps looking at who comes, until it stands elsewhere or they come
    // from the other side.
    let back = go == -out;
    if back && b.mini.a == go && (s.pos.x - b.mini.ready[1]).abs() < 8.0 {
        b.face_toward(t.x, s.pos.x);
        return halt(s);
    }
    let turned = f32::from(b.facing) != go;
    b.facing = go as i8;
    let far = (s.pos.x - b.home.x) * go > RANGE;
    if turned || far || b.blocked_ahead(s) || spikes_ahead(b, s) {
        // Nowhere to go: it looks at who comes.
        if !turned {
            if back {
                (b.mini.a, b.mini.ready[1]) = (go, s.pos.x);
            }
            b.face_toward(t.x, s.pos.x);
        }
        return halt(s);
    }
    Drive::ground(go * b.def.chase_speed * b.speed_mul())
}

// ---------------------------------------------------------------------------------------------
// What the rest of the brain asks
// ---------------------------------------------------------------------------------------------

/// Struck (it still stands).
pub(super) fn on_hit(b: &mut EnemyBrain) {
    match way(b) {
        Some(RareWay::Flee) if b.mode == Mode::Idle => {
            b.mode = Mode::Intro;
            b.t = 0.1;
        }
        // (Shot at from afar it only stays shut: nobody is there to bite.)
        Some(RareWay::Hide) if b.mode == Mode::Idle && b.mini.a < rouse::FAR => {
            b.r = 0;
            b.begin_windup(AttackId::Bite, BITE_WINDUP, b.home);
        }
        Some(RareWay::Call) if b.mode == Mode::Windup => {
            // The breath goes out of it.
            b.mode = Mode::Chase;
            b.cd = CALL_EVERY * 0.5;
        }
        _ => {}
    }
}

/// Its body hurts nobody.
pub(super) fn contact(_b: &EnemyBrain) -> i32 {
    0
}

/// The bite of a prodded one.
pub(super) fn strike(b: &EnemyBrain, feet: V2) -> Option<Rect> {
    (b.n == AttackId::Bite).then(|| b.front_box(BITE_BOX, feet))
}

/// Percent of a blow it takes.
pub(super) fn damage_pct(b: &EnemyBrain) -> i32 {
    if hidden(b) { SHUT_PCT } else { 100 }
}

/// Out of breath.
pub(super) fn open(b: &EnemyBrain) -> bool {
    is(b, RareWay::Flee) && b.mode == Mode::Recover
}

/// It has got away: a puff where it was.
pub fn gone(b: &EnemyBrain) -> bool {
    b.def.archetype == Archetype::Rare && b.mode == Mode::Burrow
}

/// Thinks itself alone: its sound and its glint give it away.
pub fn unaware(b: &EnemyBrain) -> bool {
    b.def.archetype == Archetype::Rare && b.alive() && b.mode == Mode::Idle
}

pub(super) fn sprite_anim(b: &EnemyBrain, moving: bool) -> &'static str {
    match (way(b), b.mode) {
        (_, Mode::Windup) => "act",
        (Some(RareWay::Hide), Mode::Attack) => "bite",
        (_, Mode::Attack) => "call",
        (_, Mode::Intro) => "startle",
        (_, Mode::Fall) => "hop",
        (_, Mode::Recover) => "spent",
        (_, Mode::Burrow) => "gone",
        (Some(RareWay::Hide), Mode::Idle) => "hidden",
        (Some(RareWay::Hide), Mode::Chase) if b.t > PEEK => "peek",
        (Some(RareWay::Flee), Mode::Chase) if moving => "run",
        _ if moving => "walk",
        _ => "idle",
    }
}
