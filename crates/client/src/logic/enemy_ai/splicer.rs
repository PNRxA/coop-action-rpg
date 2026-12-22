//! **Splicer**: a walking bobbin of red thread that fights through its friends.
//!
//! - Hides behind the nearest foe it can tie to as seen from its target ([`Sense::allies`]), or
//!   keeps its distance when it is alone.
//! - **Splice**: whirls its thread (`Windup`), then ties it to that foe (`Attack`). While the line
//!   holds (`r` = 1, the friend's entity id in `aim`: [`link`]) every hit on that foe does only
//!   [`TIED_PCT`] %. Each client works out who is tied from this replicated state, the authority
//!   applies it ([`EnemyBrain::tied`]).
//! - **Any** hit on the splicer (one an elite's shield absorbs too), or more than `snap_range` px
//!   between the two, snaps it: it stands there tangled (`Recover`). Bosses and other splicers are
//!   never tied ([`can_tie`]).

use super::super::math::{V2, approach};
use super::defs::{Archetype, EnemyDef};
use super::{AttackId, Drive, EnemyBrain, Mode, Sense};

/// What a hit on a tied foe is worth, percent.
pub const TIED_PCT: i32 = 30;

/// Whether a splicer ties itself to this kind.
pub fn can_tie(d: &EnemyDef) -> bool {
    !d.is_boss() && d.archetype != Archetype::Splicer
}

/// An entity id in the two numbers of `aim` (each exact as f32).
fn code(id: u32) -> V2 {
    V2::new((id & 0xffff) as f32, (id >> 16) as f32)
}

fn decode(aim: V2) -> u32 {
    (aim.x.clamp(0.0, 65535.0) as u32) | ((aim.y.clamp(0.0, 65535.0) as u32) << 16)
}

/// The foe it is tied to (an entity id), on every client.
pub fn link(b: &EnemyBrain) -> Option<u32> {
    (b.alive() && b.def.archetype == Archetype::Splicer && b.r == 1).then(|| decode(b.aim))
}

/// The foe it is about to tie to, and how far it is with it (0..1).
pub fn tying(b: &EnemyBrain) -> Option<(u32, f32)> {
    (b.def.archetype == Archetype::Splicer && b.winding_up()).then(|| {
        (
            decode(b.aim),
            (1.0 - b.t / b.def.ai.windup.max(0.05)).clamp(0.0, 1.0),
        )
    })
}

/// It has its thread free and a friend in reach.
pub(super) fn wants(b: &EnemyBrain, s: &Sense) -> bool {
    b.def.archetype == Archetype::Splicer && b.r == 0 && b.cd <= 0.0 && friend(b, s).is_some()
}

/// The nearest foe within reach of its thread.
fn friend(b: &EnemyBrain, s: &Sense) -> Option<(u32, V2)> {
    s.allies
        .iter()
        .copied()
        .filter(|(_, p)| (*p - s.pos).length() <= b.def.ai.link_range)
        .min_by(|a, c| (a.1 - s.pos).length().total_cmp(&(c.1 - s.pos).length()))
}

fn where_is(b: &EnemyBrain, s: &Sense) -> Option<V2> {
    let id = decode(b.aim);
    s.allies.iter().find(|(i, _)| *i == id).map(|(_, p)| *p)
}

/// Before anything else each tick: does the line still hold?
pub(super) fn keep(b: &mut EnemyBrain, s: &Sense) {
    if b.r != 1 {
        return;
    }
    match where_is(b, s) {
        None => {
            // Its friend fell: the thread drops, no harm done.
            b.r = 0;
            b.cd = b.cd.max(b.def.ai.cooldown * 0.5);
        }
        Some(p) if (p - s.pos).length() > b.def.ai.snap_range => snap(b),
        Some(_) => {}
    }
}

fn snap(b: &mut EnemyBrain) {
    b.r = 0;
    b.mode = Mode::Recover;
    b.n = AttackId::Splice;
    b.t = b.def.ai.recover_time;
}

/// Any hit snaps the line, or stops it being tied.
pub(super) fn on_hit(b: &mut EnemyBrain) {
    if b.r == 1 || matches!(b.mode, Mode::Windup | Mode::Attack) {
        snap(b);
    }
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if where_is(b, s).is_none_or(|p| (p - s.pos).length() > ap.snap_range) {
                b.mode = Mode::Idle;
                b.cd = 0.6;
            } else if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
                b.r = 1;
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
            }
            return brake;
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                b.cd = ap.cooldown / fast;
            }
            return brake;
        }
        _ => {}
    }
    let target = b.nearest(s, b.sight(), b.sight_y(110.0));
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        let to = if b.r == 1 { where_is(b, s) } else { None };
        if b.blocked_ahead(s) {
            b.facing = -b.facing;
        } else if let Some(p) = to.filter(|p| (p.x - s.pos.x).abs() > 60.0) {
            // It keeps up with whoever it is tied to.
            b.face_toward(p.x, s.pos.x);
        } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
            b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
        }
        return Drive::ground(f32::from(b.facing) * def.speed * fast);
    };
    b.mode = Mode::Chase;
    let dx = t.x - s.pos.x;
    if b.r == 0
        && b.cd <= 0.0
        && let Some((id, p)) = friend(b, s)
    {
        b.face_toward(p.x, s.pos.x);
        b.begin_windup(AttackId::Splice, ap.windup, code(id));
        return brake;
    }
    let shelter = if b.r == 1 {
        where_is(b, s)
    } else {
        s.allies
            .iter()
            .map(|(_, p)| *p)
            .filter(|p| (*p - s.pos).length() < def.aggro)
            .min_by(|a, c| (*a - s.pos).length().total_cmp(&(*c - s.pos).length()))
    };
    let to = match shelter {
        Some(p) => {
            let behind = if p.x >= t.x { 1.0 } else { -1.0 };
            p.x + behind * ap.keep_away * 0.5
        }
        None if dx.abs() < ap.keep_away => s.pos.x - dx.signum() * 40.0,
        None => s.pos.x,
    };
    if (to - s.pos.x).abs() > 8.0 {
        b.facing = if to > s.pos.x { 1 } else { -1 };
        if !b.blocked_ahead(s) {
            return Drive::ground(f32::from(b.facing) * b.chase_speed() * fast);
        }
    }
    b.face_toward(t.x, s.pos.x);
    brake
}
