//! What a mini-boss can get at, and where it may go: a move is only made if its danger can touch
//! someone who stands where the target does, and nothing takes it where it can't come back from. All
//! of it asks the terrain ([`Sense::footing`]); without any, everything is open floor.

use super::super::super::math::V2;
use super::super::defs::{MoveDef, Pattern};
use super::super::{EnemyBrain, Sense, projectile_def, projectile_id};
use super::{SHOT_Y, fanned, floor_under, middle, own, params, shots};
use crate::logic::projectile::{ballistic_at, lob_velocity};

/// Somebody's body: half its width, its height.
const BODY: V2 = V2 { x: 5.0, y: 26.0 };
/// A jump goes this high: whoever is no higher over a floor comes down on it again.
const JUMP: f32 = 56.0;
/// Its own floor is looked for this far under its place.
const HANGS: f32 = 400.0;

/// The floor of its place; `None`: unknown.
fn home_floor(b: &EnemyBrain, s: &Sense) -> Option<f32> {
    let f = s.footing.as_ref()?;
    f.floor_below(b.home - V2::new(0.0, 1.0), HANGS)
}

/// It can get home from `p`: along its own level floor, or, for those that fly, through the air.
pub fn homeward(b: &EnemyBrain, s: &Sense, p: V2) -> bool {
    let Some(f) = &s.footing else {
        return true;
    };
    if params(b).flies {
        return fly_way(b, s, b.home, p).is_some();
    }
    // (Without a floor of its own it can only be where it is.)
    home_floor(b, s)
        .is_none_or(|y| (p.y - y).abs() < 4.0 && f.walks(V2::new(p.x, y), b.home.x, b.size()))
}

/// Where to fly first on the way from `a` to `to`: straight there, or by one corner.
pub fn fly_way(b: &EnemyBrain, s: &Sense, a: V2, to: V2) -> Option<V2> {
    let Some(f) = &s.footing else {
        return Some(to);
    };
    let size = b.size();
    if f.flies(a, to, size) {
        return Some(to);
    }
    let (over, under) = (V2::new(a.x, to.y), V2::new(to.x, a.y));
    // (Up before across, across before down.)
    let corners = if to.y < a.y {
        [over, under]
    } else {
        [under, over]
    };
    corners
        .into_iter()
        .find(|c| f.flies(a, *c, size) && f.flies(*c, to, size))
}

/// Where somebody at `t` is or will be in a moment: there, and on the floor under a jump.
fn stands(s: &Sense, t: V2) -> [V2; 2] {
    let y = floor_under(s, t).filter(|y| y - t.y <= JUMP);
    [t, V2::new(t.x, y.unwrap_or(t.y))]
}

/// The box `hit` (from its feet) meets a body at `at`, however far to the side.
pub fn level(b: &EnemyBrain, s: &Sense, hit: [f32; 4], at: V2) -> bool {
    let r = b.front_box(hit, s.pos);
    at.y > r.pos.y + 1.0 && at.y - BODY.y < r.pos.y + r.size.y
}

/// Nothing solid between where it shoots from and a chest at `at`.
pub fn in_sight(b: &EnemyBrain, s: &Sense, from: [f32; 2], at: V2) -> bool {
    let dir = if at.x >= s.pos.x { 1.0 } else { -1.0 };
    let from = s.pos + V2::new(from[0] * dir, from[1]);
    (at.y - s.pos.y).abs() <= SHOT_Y && s.sees(from, at - V2::new(0.0, 13.0))
        // (Its muzzle is no window into the next room.)
        && s.sees(middle(b, s.pos), from)
}

/// A run along the floor meets a body at `at`.
pub fn runs_into(b: &EnemyBrain, s: &Sense, at: V2) -> bool {
    let size = b.size();
    let dir = if at.x >= s.pos.x { 1.0 } else { -1.0 };
    let stop = at.x - dir * (size.x * 0.5 + BODY.x);
    let there = (stop - s.pos.x) * dir <= 0.0;
    at.y > s.pos.y - size.y
        && at.y - BODY.y < s.pos.y
        && (there || s.footing.is_none_or(|f| f.walks(s.pos, stop, size)))
}

/// A ring of `radius` round it touches a body at `at`; `aside`: if they come no closer sideways.
fn rings(b: &EnemyBrain, s: &Sense, radius: f32, at: V2, aside: bool) -> bool {
    let c = middle(b, s.pos);
    let dx = if aside {
        ((at.x - c.x).abs() - BODY.x).max(0.0)
    } else {
        0.0
    };
    let dy = (c.y - at.y).max(at.y - BODY.y - c.y).max(0.0);
    V2::new(dx, dy).length() < radius
}

/// A lobbed shot gets to `at` without meeting rock.
fn lobs(b: &EnemyBrain, s: &Sense, m: &MoveDef, at: V2) -> bool {
    let ap = &b.def.ai;
    let g = projectile_def(projectile_id(&m.proj)).map_or(420.0, |p| p.gravity);
    let g = g.max(120.0);
    let dir = if at.x >= s.pos.x { 1.0 } else { -1.0 };
    let from = s.pos + V2::new(ap.muzzle[0] * dir, ap.muzzle[1]);
    let to = at - V2::new(0.0, 8.0);
    let v = lob_velocity(from, to, g, ap.pace, ap.flight_min, ap.flight_max);
    let mut p = from;
    for i in 1..60 {
        let q = ballistic_at(from, v, g, i as f32 * 0.05);
        let there = (q - to).length() < 16.0;
        if there || !s.sees(p, q) {
            // (Into the floor at their feet is a hit too.)
            return there || (p - to).length() < 24.0;
        }
        p = q;
    }
    false
}

/// It can't come any closer to somebody at `t` than it is. (Those that fly are over them as soon as they
/// can be: what doesn't get there from where they hang never does.)
fn stuck(b: &EnemyBrain, s: &Sense, t: V2) -> bool {
    let mp = params(b);
    let dir = if t.x >= s.pos.x { 1.0 } else { -1.0 };
    let next = s.pos.x + dir * 8.0;
    // (Pressed against a wall it is felt only every other tick: look.)
    let step = s.footing.is_none_or(|f| f.walks(s.pos, next, b.size()));
    mp.rooted || mp.flies || !step || f32::from(b.facing) == dir && b.blocked_ahead(s)
}

/// At least one of the shots `m` fans out at a chest at `at` meets the body there, and no rock before.
pub fn bolts(b: &EnemyBrain, s: &Sense, m: &MoveDef, at: V2) -> bool {
    if !in_sight(b, s, b.def.ai.muzzle, at) {
        return false;
    }
    let half = projectile_def(projectile_id(&m.proj)).map_or(2.0, |p| p.size[1] * 0.5);
    let dir = if at.x >= s.pos.x { 1.0 } else { -1.0 };
    let [x, y] = b.def.ai.muzzle;
    let from = s.pos + V2::new(x * dir, y);
    let to = at - V2::new(0.0, 13.0) - from;
    let n = shots(b, m);
    (0..n).any(|i| {
        let a = to.y.atan2(to.x) + fanned(m, i, n);
        // Where it is as it passes them.
        let p = from + V2::new(a.cos(), a.sin()) * to.length();
        let off = p - (from + to);
        off.x.abs() < BODY.x + half
            && off.y.abs() < BODY.y * 0.5 + half
            && s.footing.is_none_or(|f| f.clear_for(from, p, half * 0.5))
    })
}

/// The danger of `m` can touch somebody who stands where `t` is. (Those still walking up make their
/// blows a little early, as their ranges say; one that is stuck only what gets there from here.)
pub fn reaches(b: &EnemyBrain, s: &Sense, m: &MoveDef, t: V2) -> bool {
    let here = stuck(b, s, t);
    let swings = |at: V2| {
        let far = (m.hit[0] + m.hit[2]) * b.visual_scale() + BODY.x;
        level(b, s, m.hit, at) && (!here || (at.x - s.pos.x).abs() < far)
    };
    let near_y = |at: V2| (at.y - s.pos.y).abs() <= SHOT_Y;
    stands(s, t).into_iter().any(|at| match m.pattern {
        Pattern::Cleave => swings(at),
        // (The waves run on along its floor.)
        Pattern::Quake => {
            swings(at) || m.waves > 0 && (at.y - s.pos.y).abs() < 6.0 && runs_into(b, s, at)
        }
        Pattern::Rush => runs_into(b, s, at),
        Pattern::Nova => rings(b, s, m.radius, at, here),
        Pattern::Vault | Pattern::Plunge => landing(b, s, m, t).is_some(),
        Pattern::Hail => near_y(at) && lobs(b, s, m, at),
        Pattern::Barrage => bolts(b, s, m, at),
        // Steps out of its own floor, or marks under everyone.
        Pattern::Downpour if m.line => {
            (at.y - s.pos.y).abs() < 12.0 && s.sees(middle(b, s.pos), at - V2::new(0.0, 13.0))
        }
        Pattern::Downpour => near_y(at) && floor_under(s, at).is_some(),
        Pattern::Own => own::reaches(b, s, m, at).unwrap_or_else(|| {
            if m.hit[2] > 0.0 {
                swings(at)
            } else if let Some(r) = own::burst_radius(b, m) {
                rings(b, s, r, at, true)
            } else {
                near_y(at)
            }
        }),
    })
}

/// Where a leap or a plunge at somebody at `t` comes down: on the floor under them, or just beside
/// them where a wall leaves no room, and only where it can get home from.
pub fn landing(b: &EnemyBrain, s: &Sense, m: &MoveDef, t: V2) -> Option<V2> {
    let y = floor_under(s, t).or_else(|| s.footing.is_none().then_some(t.y))?;
    let up = (y - s.pos.y).abs();
    let leash = params(b).leash;
    let free = |to: &V2| {
        let there = match m.pattern {
            Pattern::Vault => up <= 70.0,
            _ => up <= SHOT_Y && s.footing.is_none_or(|f| f.flies(s.pos, *to, b.size())),
        };
        there
            && (to.x - b.home.x).abs() < leash
            && (to.y - b.home.y).abs() < leash
            && homeward(b, s, *to)
    };
    let side = if s.pos.x < t.x { -1.0 } else { 1.0 };
    [0.0, 8.0, 16.0, 22.0, -8.0, -16.0, -22.0]
        .map(|dx| V2::new(t.x + side * dx, y))
        .into_iter()
        .find(free)
}
