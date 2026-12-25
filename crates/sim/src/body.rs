//! Moves a box through a [`Terrain`] as the engine's `CharacterBody2D::move_and_slide` does (4.7.2,
//! grounded, everything at its default), for foes that are simulated where there is no engine. It
//! goes the engine's way step by step (`GodotSpace2D::test_body_motion`, the separating axes of
//! `godot_collision_solver_2d_sat.cpp`, `CharacterBody2D::_move_and_slide_grounded`), so margins,
//! corners and the place where something comes to rest are the same; `scripts/smoke.sh foe-physics`
//! compares the two. Left out is what a level box between level boxes never needs: slopes, rays,
//! ceilings that come down.
//!
//! Nothing here allocates.

use super::math::V2;
use super::terrain::{Part, Terrain};

/// The gap kept to everything (`safe_margin`).
const MARGIN: f32 = 0.08;
/// Whoever walks off something this low stays on the floor (`floor_snap_length`).
const SNAP: f32 = 1.0;
const MAX_SLIDES: usize = 4;
/// Contacts may stay this deep in the margin.
const REST_DEPTH: f32 = MARGIN * 0.05;
/// How deep in a one-way ledge one may be and is still lifted onto it.
const LEDGE_DEPTH: f32 = 1.0;
/// `contact_max_allowed_penetration`.
const PENETRATION: f32 = 0.3;
const EPS: f32 = 1e-5;
/// Cosine of 45 degrees and a bit: up to there it is a floor, or a ceiling.
const FLOOR_COS: f32 = 0.7;
/// This close to an axis, a side touches, not a corner.
const FLAT: f32 = 0.99998;
const UP: V2 = V2::new(0.0, -1.0);

fn dot(a: V2, b: V2) -> f32 {
    a.x * b.x + a.y * b.y
}

fn neg(a: V2) -> V2 {
    V2::new(-a.x, -a.y)
}

fn unit(a: V2) -> V2 {
    let l = dot(a, a);
    if l == 0.0 {
        V2::ZERO
    } else {
        let l = l.sqrt();
        V2::new(a.x / l, a.y / l)
    }
}

fn orthogonal(a: V2) -> V2 {
    V2::new(a.y, -a.x)
}

/// What is left of `v` along the surface with normal `n`.
fn along(v: V2, n: V2) -> V2 {
    v - n * dot(v, n)
}

fn nearly_zero(v: V2) -> bool {
    v.x.abs() < EPS && v.y.abs() < EPS
}

/// A few things without the heap; what is over the brim is dropped, as in the engine.
struct Few<T, const N: usize> {
    all: [T; N],
    n: usize,
}

impl<T: Copy, const N: usize> Few<T, N> {
    fn new(empty: T) -> Self {
        Self {
            all: [empty; N],
            n: 0,
        }
    }

    fn push(&mut self, t: T) {
        if self.n < N {
            self.all[self.n] = t;
            self.n += 1;
        }
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.all[..self.n].iter()
    }
}

/// The moving box: its middle and half its size.
#[derive(Clone, Copy)]
struct Shape {
    mid: V2,
    half: V2,
}

impl Shape {
    fn standing(feet: V2, size: V2) -> Self {
        Self {
            mid: feet + V2::new(0.0, -size.y / 2.0),
            half: V2::new(size.x * 0.5, size.y * 0.5),
        }
    }

    fn lo(&self) -> V2 {
        self.mid - self.half
    }

    fn hi(&self) -> V2 {
        self.mid + self.half
    }

    fn moved(&self, by: V2) -> Self {
        Self {
            mid: self.mid + by,
            half: self.half,
        }
    }

    /// From where to where it reaches along `axis` while it sweeps along `cast`.
    fn sweep(&self, cast: V2, axis: V2) -> (f32, f32) {
        let there = self.moved(cast);
        let (a, b) = reach(self.lo(), self.hi(), axis);
        let (c, d) = reach(there.lo(), there.hi(), axis);
        (a.min(c), b.max(d))
    }
}

/// From where to where a rectangle reaches along `axis`.
fn reach(lo: V2, hi: V2, axis: V2) -> (f32, f32) {
    let (a, b) = (lo.x * axis.x, hi.x * axis.x);
    let (c, d) = (lo.y * axis.y, hi.y * axis.y);
    (a.min(b) + c.min(d), a.max(b) + c.max(d))
}

/// How deep `a` and `b` lie in each other along an axis, and which way out is shorter for `a`
/// (1: along the axis). `None`: they don't touch.
fn depth(a: (f32, f32), b: (f32, f32)) -> Option<(f32, f32)> {
    let half = (a.1 - a.0) * 0.5;
    let mid = (a.0 + a.1) * 0.5;
    let (dmin, dmax) = (b.0 - half - mid, b.1 + half - mid);
    if dmin > 0.0 || dmax < 0.0 {
        return None;
    }
    let dmin = dmin.abs();
    Some(if dmax < dmin {
        (dmax, 1.0)
    } else {
        (dmin, -1.0)
    })
}

/// Whether the box, swept along `cast`, touches the part anywhere.
fn touches(s: &Shape, cast: V2, p: &Part) -> bool {
    let (lo, hi) = (s.lo(), s.hi());
    let there = s.moved(cast);
    let (to, end) = (there.lo(), there.hi());
    if depth((lo.x.min(to.x), hi.x.max(end.x)), (p.lo.x, p.hi.x)).is_none()
        || depth((lo.y.min(to.y), hi.y.max(end.y)), (p.lo.y, p.hi.y)).is_none()
    {
        return false;
    }
    if cast.x == 0.0 || cast.y == 0.0 {
        return true;
    }
    let side = orthogonal(unit(cast));
    depth(s.sweep(cast, side), reach(p.lo, p.hi, side)).is_some()
}

/// The way out of a touch: the axis (towards where the box has to go) and how deep it is.
struct Best {
    axis: V2,
    depth: f32,
}

impl Best {
    fn new() -> Self {
        Self {
            axis: V2::ZERO,
            depth: 1e15,
        }
    }

    /// False: apart along this axis, so they don't touch.
    fn test(&mut self, axis: V2, a: (f32, f32), b: (f32, f32)) -> bool {
        let Some((d, way)) = depth(a, b) else {
            return false;
        };
        if d < self.depth {
            self.depth = d;
            self.axis = axis * way;
        }
        true
    }
}

/// Corner or side of a rectangle that is furthest along `n`.
fn support(lo: V2, hi: V2, n: V2) -> ([V2; 2], usize) {
    if n.x.abs() > FLAT {
        let x = if n.x > 0.0 { hi.x } else { lo.x };
        return ([V2::new(x, hi.y), V2::new(x, lo.y)], 2);
    }
    if n.y.abs() > FLAT {
        let y = if n.y > 0.0 { hi.y } else { lo.y };
        return ([V2::new(hi.x, y), V2::new(lo.x, y)], 2);
    }
    let x = if n.x < 0.0 { lo.x } else { hi.x };
    let y = if n.y < 0.0 { lo.y } else { hi.y };
    ([V2::new(x, y); 2], 1)
}

/// The point of the line through `s` nearest to `p`.
fn on_line(p: V2, s: &[V2; 2]) -> V2 {
    let n = s[1] - s[0];
    let l = dot(n, n);
    if l < 1e-20 {
        return s[0];
    }
    s[0] + n * (dot(n, p - s[0]) / l)
}

/// Where the two touch: pairs of a point of the box in the other, and one of the other in the box.
fn contacts(
    (a, n_a): ([V2; 2], usize),
    (b, n_b): ([V2; 2], usize),
    axis: V2,
    mut f: impl FnMut(V2, V2),
) {
    match (n_a, n_b) {
        (1, 1) => f(a[0], b[0]),
        (1, _) => f(a[0], on_line(a[0], &b)),
        (_, 1) => f(on_line(b[0], &a), b[0]),
        _ => {
            let t = orthogonal(axis);
            let (d_a, d_b) = (dot(axis, a[0]), dot(axis, b[0]));
            let mut ends = [
                (dot(t, a[0]), true, a[0]),
                (dot(t, a[1]), true, a[1]),
                (dot(t, b[0]), false, b[0]),
                (dot(t, b[1]), false, b[1]),
            ];
            ends.sort_unstable_by(|x, y| x.0.total_cmp(&y.0));
            // (The middle two bound what they share.)
            for (_, of_a, p) in &ends[1..3] {
                let (pa, pb) = if *of_a {
                    (*p, *p - axis * (dot(axis, *p) - d_b))
                } else {
                    (*p - axis * (dot(axis, *p) - d_a), *p)
                };
                if dot(axis, pa) <= dot(axis, pb) - EPS {
                    f(pa, pb);
                }
            }
        }
    }
}

/// Where the box with its margin touches the part. `f` is told besides whether the way out is a side of
/// the part itself. (A cell whose nearest side lies against more rock has no say as long as one at the
/// surface is touched; if none is, the way is to the end of the rock.)
fn rest_contacts(s: &Shape, p: &Part, mut f: impl FnMut(V2, V2, bool)) {
    const X: V2 = V2::new(1.0, 0.0);
    const Y: V2 = V2::new(0.0, 1.0);
    let (lo, hi) = (s.lo(), s.hi());
    let (x, y) = (
        (lo.x - MARGIN, hi.x + MARGIN),
        (lo.y - MARGIN, hi.y + MARGIN),
    );
    let mut best = Best::new();
    if !best.test(X, x, (p.lo.x, p.hi.x)) || !best.test(Y, y, (p.lo.y, p.hi.y)) {
        return;
    }
    let (right, below) = (lo.x > p.hi.x, lo.y > p.hi.y);
    if (right || hi.x < p.lo.x) && (below || hi.y < p.lo.y) {
        // Past a corner: the margin is round there. (Between two cells of rock there is no corner.)
        let side = |far: bool, lo: f32, hi: f32| if far { hi } else { lo };
        let corner = V2::new(side(right, p.lo.x, p.hi.x), side(below, p.lo.y, p.hi.y));
        if corner.x == side(right, p.out_lo.x, p.out_hi.x)
            && corner.y == side(below, p.out_lo.y, p.out_hi.y)
        {
            let own = V2::new(side(!right, lo.x, hi.x), side(!below, lo.y, hi.y));
            let axis = unit(own - corner);
            let a = reach(lo, hi, axis);
            let b = reach(p.lo, p.hi, axis);
            if !best.test(axis, (a.0 - MARGIN, a.1 + MARGIN), b) {
                return;
            }
        }
    }
    let own = (best.axis.x >= 0.0 || p.lo.x == p.out_lo.x)
        && (best.axis.x <= 0.0 || p.hi.x == p.out_hi.x)
        && (best.axis.y >= 0.0 || p.lo.y == p.out_lo.y)
        && (best.axis.y <= 0.0 || p.hi.y == p.out_hi.y);
    if !own {
        best = Best::new();
        best.test(X, x, (p.out_lo.x, p.out_hi.x));
        best.test(Y, y, (p.out_lo.y, p.out_hi.y));
    }
    let (mut a, n) = support(lo, hi, neg(best.axis));
    for c in &mut a {
        *c += neg(best.axis) * MARGIN;
    }
    let b = support(p.out_lo, p.out_hi, best.axis);
    contacts((a, n), b, best.axis, |a, b| f(a, b, own));
}

/// The box comes to a one-way ledge on its way along `cast`: does it land on it?
fn lands(s: &Shape, cast: V2, dir: V2, p: &Part) -> bool {
    let (lo, hi) = (s.lo(), s.hi());
    let mut best = Best::new();
    let way = unit(cast);
    let axes = [
        dir,
        way,
        orthogonal(way),
        V2::new(1.0, 0.0),
        V2::new(0.0, 1.0),
    ];
    for axis in axes {
        // (The engine's way with an axis that is none.)
        let axis = if nearly_zero(axis) { neg(UP) } else { axis };
        if !best.test(axis, s.sweep(cast, axis), reach(p.lo, p.hi, axis)) {
            return false;
        }
    }
    let n = neg(best.axis);
    let (mut a, mut count) = support(lo, hi, n);
    if dot(n, way).abs() < (1.0 - FLAT * FLAT).sqrt() {
        // Along the way: the side it sweeps over.
        if count == 1 {
            count = 2;
            a[1] = a[0] + cast;
        } else if dot(a[1] - a[0], cast) > 0.0 {
            a[1] += cast;
        } else {
            a[0] += cast;
        }
    } else if dot(cast, n) > 0.0 {
        a = a.map(|p| p + cast);
    }
    let mut any = false;
    contacts(
        (a, count),
        support(p.lo, p.hi, best.axis),
        best.axis,
        |a, b| {
            let rel = a - b;
            any |= dot(rel, rel) == 0.0 || unit(rel).y >= EPS;
        },
    );
    any
}

/// What came of a motion.
#[derive(Clone, Copy, Default)]
struct Motion {
    travel: V2,
    remainder: V2,
    /// What it ran into (none: nothing).
    hit: Option<Hit>,
    safe: f32,
    hindered: f32,
}

#[derive(Clone, Copy)]
struct Hit {
    normal: V2,
    depth: f32,
    block: Option<u16>,
}

/// `body_test_motion`: gets the box clear of what it is in, moves it as far as it goes, and finds
/// what stopped it. `pushed`: being pushed clear counts as running into something. `but`: a prop's
/// body it passes through.
fn motion(t: &Terrain, feet: V2, size: V2, way: V2, pushed: bool, but: Option<u16>) -> Motion {
    let mut s = Shape::standing(feet, size);
    let margin = V2::new(MARGIN, MARGIN);
    let mut at = feet;
    let mut recovered = false;
    // One-way ledges it passes through this time.
    let mut open: Few<u32, 32> = Few::new(0);
    let skip = |p: &Part| but.is_some() && p.block == but;

    // 1: out of what it is stuck in.
    let mut found: Few<(V2, V2), 32> = Few::new((V2::ZERO, V2::ZERO));
    let mut inner: Few<(V2, V2), 8> = Few::new((V2::ZERO, V2::ZERO));
    for _ in 0..4 {
        (found.n, inner.n, open.n) = (0, 0, 0);
        t.near(s.lo() - margin, s.hi() + margin, |p| {
            if skip(p) {
                return;
            }
            let (mut held, mut let_by) = (false, false);
            let deepest = LEDGE_DEPTH + p.risen;
            rest_contacts(&s, p, |a, b, own| {
                if !own {
                    inner.push((a, b));
                    return;
                }
                if p.one_way {
                    let rel = a - b;
                    let l = dot(rel, rel);
                    if l > deepest * deepest || (l > EPS && unit(rel).y < EPS) {
                        let_by = true;
                        return;
                    }
                }
                held = true;
                // (Neighbouring cells of rock are one body: they push once.)
                if p.block.is_some() || p.one_way || !found.iter().any(|f| *f == (a, b)) {
                    found.push((a, b));
                }
            });
            if let_by && !held {
                open.push(p.id);
            }
        });
        if found.n == 0 {
            for f in inner.iter() {
                found.push(*f);
            }
        }
        if found.n == 0 {
            break;
        }
        recovered = true;
        let mut push = V2::ZERO;
        for (a, b) in found.iter() {
            let n = unit(*a - *b);
            let deep = dot(n, *a + push) - dot(n, *b);
            if deep > REST_DEPTH + EPS {
                push = push - n * ((deep - REST_DEPTH) * 0.4);
            }
        }
        if push == V2::ZERO {
            break;
        }
        at += push;
        s = Shape::standing(at, size);
    }
    let clear = at - feet;
    let skip = |p: &Part| skip(p) || p.one_way && open.iter().any(|o| *o == p.id);

    // 2: as far as it goes.
    let length = way.length();
    let dir = V2::new(way.x / length, way.y / length);
    let (mut safe, mut hindered, mut stuck) = (1.0f32, 1.0f32, false);
    let lo = s.lo() - margin + V2::new(way.x.min(0.0), way.y.min(0.0));
    let hi = s.hi() + margin + V2::new(way.x.max(0.0), way.y.max(0.0));
    t.near(lo, hi, |p| {
        if stuck || skip(p) || !touches(&s, way, p) {
            return;
        }
        if touches(&s, V2::ZERO, p) {
            // (Standing still has no direction: then it is stuck.)
            stuck = !(p.one_way && dir.y < 0.0);
            return;
        }
        if safe < 1.0 && !touches(&s, way * safe, p) {
            // (Something else is nearer.)
            return;
        }
        let (mut low, mut high, mut step) = (0.0f32, 1.0f32, 0.5f32);
        for k in 0..8 {
            let part = low + (high - low) * step;
            if touches(&s, way * part, p) {
                high = part;
                step = if k == 0 || low > 0.0 { 0.5 } else { 0.25 };
            } else {
                low = part;
                step = if k == 0 || high < 1.0 { 0.5 } else { 0.75 };
            }
        }
        if p.one_way && !lands(&s, way * (high + PENETRATION), dir, p) {
            return;
        }
        if low < safe {
            (safe, hindered) = (low, high);
        }
    });
    if stuck {
        (safe, hindered) = (0.0, 0.0);
    }

    // 3: what it touches there, the deepest of it.
    let mut out = Motion {
        travel: way + clear,
        ..Motion::default()
    };
    if !(pushed && recovered) && safe >= 1.0 {
        return out;
    }
    let there = Shape::standing(at + way * hindered, size);
    let least = length.min(REST_DEPTH);
    let (mut hit, mut inner): (Option<Hit>, Option<Hit>) = (None, None);
    t.near(there.lo() - margin, there.hi() + margin, |p| {
        if skip(p) {
            return;
        }
        rest_contacts(&there, p, |a, b, own| {
            let hit = if own { &mut hit } else { &mut inner };
            let rel = b - a;
            let depth = rel.length();
            if depth < least || depth <= hit.map_or(0.0, |h| h.depth) {
                return;
            }
            let normal = V2::new(rel.x / depth, rel.y / depth);
            if p.one_way && (depth > LEDGE_DEPTH + p.risen || normal.y > -EPS) {
                return;
            }
            *hit = Some(Hit {
                normal,
                depth,
                block: p.block,
            });
        });
    });
    let hit = hit.or(inner);
    if hit.is_some() {
        out.travel = way * safe + clear;
        out.remainder = way - way * safe;
        (out.hit, out.safe, out.hindered) = (hit, safe, hindered);
    }
    out
}

/// `move_and_collide`'s part after that: with `straight`, being pushed clear doesn't turn the way.
fn collide(t: &Terrain, feet: V2, size: V2, way: V2, straight: bool, but: Option<u16>) -> Motion {
    let mut m = motion(t, feet, size, way, true, but);
    if !straight {
        return m;
    }
    let length = way.length();
    let mut precision = 0.001;
    if let Some(h) = &m.hit {
        precision += length * (m.hindered - m.safe);
        if h.depth > MARGIN + precision {
            return m;
        }
    }
    let dir = if length > EPS {
        V2::new(way.x / length, way.y / length)
    } else {
        V2::ZERO
    };
    let done = dir * dot(m.travel, dir);
    if (m.travel - done).length() < MARGIN + precision {
        m.travel = done;
        m.remainder = way - done;
    }
    m
}

/// A box with its feet at the bottom in the middle, and what it touched when it was last moved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Body {
    pub feet: V2,
    pub vel: V2,
    pub size: V2,
    pub on_floor: bool,
    pub on_ceiling: bool,
    /// -1 a wall on the left, 1 on the right, 0 none.
    pub wall: i8,
    /// The prop's body it stands on, if any.
    on: Option<u16>,
}

impl Body {
    pub fn new(feet: V2, size: V2) -> Self {
        Self {
            feet,
            size,
            ..Self::default()
        }
    }

    /// Whether something is in the way from `from` (feet) along `way`: `test_move`.
    pub fn test_move(&self, t: &Terrain, from: V2, way: V2) -> bool {
        motion(t, from, self.size, way, false, None).hit.is_some()
    }

    fn touch(&mut self, h: &Hit) {
        if -h.normal.y >= FLOOR_COS {
            self.on_floor = true;
            self.on = h.block;
        } else if h.normal.y >= FLOOR_COS {
            self.on_ceiling = true;
        } else {
            self.wall = if h.normal.x > 0.0 { -1 } else { 1 };
            self.on = h.block;
        }
    }

    /// `move_and_slide`: one step of `dt` with `vel`, which is then what is left of it.
    pub fn slide(&mut self, t: &Terrain, dt: f32) {
        // What it stands on takes it along. (Walls don't.)
        let ridden = self.on.filter(|_| self.on_floor);
        let mut carried = ridden.map_or(V2::ZERO, |b| t.carries(b));
        let stood = self.on_floor;
        (self.on_floor, self.on_ceiling, self.wall) = (false, false, 0);
        let mut first: Option<V2> = None;
        if !nearly_zero(carried) {
            let m = collide(t, self.feet, self.size, carried * dt, false, ridden);
            self.feet += m.travel;
            if let Some(h) = &m.hit {
                first = Some(h.normal);
                self.touch(h);
            }
        }
        self.walk(t, dt, stood, first);
        if !self.on_floor && self.wall == 0 {
            // Off a platform: its speed stays.
            carried = if ridden.is_some() { carried } else { V2::ZERO };
            self.vel += carried;
        }
    }

    fn walk(&mut self, t: &Terrain, dt: f32, stood: bool, mut first: Option<V2>) {
        let mut way = self.vel * dt;
        let level = along(way, UP);
        let rising = dot(self.vel, UP) > 0.0;
        self.on = None;
        // (The first time it goes straight, so that standing is stable.)
        let mut sliding = false;
        for _ in 0..MAX_SLIDES {
            let m = collide(t, self.feet, self.size, way, !sliding, None);
            self.feet += m.travel;
            let Some(h) = &m.hit else {
                break;
            };
            first = first.or(Some(h.normal));
            self.touch(h);
            let still = unit(self.vel) + UP;
            if self.on_floor && still.length() < 0.01 {
                if m.travel.length() <= MARGIN + EPS {
                    self.feet = self.feet - m.travel;
                }
                self.vel = V2::ZERO;
                break;
            }
            if nearly_zero(m.remainder) {
                break;
            }
            if self.wall != 0 && dot(level, h.normal) <= 0.0 {
                if stood && !self.on_floor && !rising {
                    // Against a wall on foot: it stays where it is.
                    if m.travel.length() <= MARGIN + EPS {
                        self.feet = self.feet - m.travel;
                    }
                    self.snap(t, stood, false, true);
                    self.vel = V2::ZERO;
                    break;
                }
                way = if self.on_floor {
                    m.remainder
                } else {
                    along(UP * dot(UP, m.remainder), h.normal)
                };
            } else if sliding || !self.on_floor {
                let rest = along(m.remainder, h.normal);
                way = if dot(rest, self.vel) > 0.0 {
                    rest
                } else {
                    V2::ZERO
                };
                if self.on_ceiling {
                    self.vel = if rising {
                        along(self.vel, h.normal)
                    } else {
                        UP * dot(UP, self.vel)
                    };
                }
            } else {
                way = m.remainder;
            }
            sliding = true;
            if nearly_zero(way) {
                break;
            }
        }
        self.snap(t, stood, rising, false);
        if self.wall != 0
            && !self.on_floor
            && !self.on_ceiling
            && let Some(n) = first
            && dot(level, n) < 0.0
        {
            let rest = along(self.vel, n);
            let fall = UP * dot(UP, self.vel);
            self.vel = if dot(level, rest) < 0.0 {
                fall
            } else {
                fall + along(rest, UP)
            };
        }
        if self.on_floor && !rising {
            self.vel = along(self.vel, UP);
        }
    }

    /// Down onto the floor it has just walked off, if that is near.
    fn snap(&mut self, t: &Terrain, stood: bool, rising: bool, wall_too: bool) {
        if self.on_floor || !stood || rising {
            return;
        }
        let m = collide(t, self.feet, self.size, neg(UP) * SNAP, false, None);
        let Some(h) = &m.hit else {
            return;
        };
        if -h.normal.y >= FLOOR_COS || wall_too && h.normal.y < FLOOR_COS {
            self.on_floor = true;
            self.on = h.block;
            if m.travel.length() > MARGIN {
                self.feet += UP * dot(UP, m.travel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::math::Rect;
    use super::super::zone::ZoneDef;
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const S: V2 = V2::new(10.0, 20.0);
    /// Gravity goes on instead.
    const G: f32 = f32::INFINITY;

    fn zone(legend: &str, grid: &str) -> Terrain {
        let src = format!("{legend}zone t\nbiome ruins\nmap 0 0\ngrid\n{grid}end\n");
        Terrain::new(&ZoneDef::parse(&src).unwrap())
    }

    /// The floor is at 96, a ledge at 48 over the pit between 64 and 96, a wall from 128 to 144.
    fn room() -> Terrain {
        zone(
            "",
            "############\n#P.........#\n#..........#\n#...==.....#\n#.......#..#\n#.......#..#\n\
             ####..######\n#..........#\n############\n",
        )
    }

    /// Slides a box of `size` from `feet` with one speed after the other. What the engine made of the
    /// same: feet, speed, and what it touched (`f`loor, `c`eiling, wall on the `l`eft or `r`ight).
    fn same(t: &Terrain, size: V2, feet: [f32; 2], steps: &[([f32; 2], [f32; 4], &str)]) {
        let mut b = Body::new(V2::from_arr(feet), size);
        for (i, (vel, want, on)) in steps.iter().enumerate() {
            let vy = if vel[1] == G { b.vel.y + 15.0 } else { vel[1] };
            b.vel = V2::new(vel[0], vy);
            b.slide(t, DT);
            let got = [b.feet.x, b.feet.y, b.vel.x, b.vel.y];
            let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.002);
            assert!(near, "step {i}: {got:?}, the engine {want:?}");
            let mut touched = String::new();
            touched.push_str(if b.on_floor { "f" } else { "" });
            touched.push_str(if b.on_ceiling { "c" } else { "" });
            touched.push_str(["l", "", "r"][(b.wall + 1) as usize]);
            assert_eq!(touched, *on, "step {i}");
        }
    }

    #[test]
    fn it_lands_and_stands() {
        let t = room();
        let still = ([0.0, G], [40.0, 95.9766, 0.0, 0.0], "f");
        let fall = ([0.0, 400.0], [40.0, 95.9766, 0.0, 0.0], "f");
        same(&t, S, [40.0, 90.0], &[fall, still, still, still]);
    }

    #[test]
    fn it_walks_up_to_a_wall() {
        let t = room();
        same(
            &t,
            S,
            [40.0, 95.9253],
            &[
                ([0.0, 15.0], [40.0, 95.9253, 0.0, 0.0], "f"),
                ([60.0, G], [41.0, 95.9253, 60.0, 0.0], "f"),
                ([60.0, G], [42.0, 95.9253, 60.0, 0.0], "f"),
            ],
        );
        // (The speed goes in the step after the one that brings it there.)
        same(
            &t,
            S,
            [120.0, 95.9253],
            &[
                ([0.0, 15.0], [120.0, 95.9253, 0.0, 0.0], "f"),
                ([120.0, G], [122.0, 95.9253, 120.0, 0.0], "f"),
                ([120.0, G], [122.9998, 95.9335, 120.0, 0.0], "fr"),
                ([120.0, G], [122.9998, 95.9984, 0.0, 0.0], "fr"),
            ],
        );
    }

    #[test]
    fn walls_and_ceilings_take_the_speed_towards_them() {
        let t = room();
        same(
            &t,
            S,
            [120.0, 80.0],
            &[
                ([300.0, 100.0], [122.9251, 81.6667, 0.0, 100.0], "r"),
                ([300.0, G], [122.9252, 83.5833, 0.0, 115.0], "r"),
            ],
        );
        same(
            &t,
            S,
            [40.0, 40.0],
            &[
                ([50.0, -300.0], [40.8333, 36.0750, 50.0, 0.0], "c"),
                ([50.0, -300.0], [41.6667, 36.0748, 50.0, 0.0], "c"),
                ([50.0, G], [42.5003, 36.3249, 50.0, 15.0], ""),
            ],
        );
        // Several slides in one step: down to the floor, along it, against the wall.
        same(
            &t,
            S,
            [120.0, 93.0],
            &[
                ([400.0, 400.0], [122.924, 95.9908, 400.0, 0.0], "fr"),
                ([400.0, G], [122.924, 95.9908, 0.0, 0.0], "fr"),
            ],
        );
    }

    #[test]
    fn off_the_rim_it_falls_once_nothing_is_under_it() {
        let t = room();
        same(
            &t,
            S,
            [67.0, 95.9253],
            &[
                ([0.0, 15.0], [67.0, 95.9253, 0.0, 0.0], "f"),
                ([60.0, G], [68.0, 95.9253, 60.0, 0.0], "f"),
                ([60.0, G], [69.0, 95.9253, 60.0, 0.0], "f"),
                ([60.0, G], [69.9997, 96.1752, 60.0, 15.0], ""),
                ([60.0, G], [70.9997, 96.6752, 60.0, 30.0], ""),
            ],
        );
        // Past the rim within the margin: no floor, a wall further down.
        same(
            &t,
            S,
            [69.03, 90.0],
            &[
                ([0.0, 360.0], [69.03, 96.0, 0.0, 360.0], ""),
                ([0.0, G], [69.03, 102.25, 0.0, 375.0], "l"),
            ],
        );
    }

    #[test]
    fn a_ledge_holds_from_above_only() {
        let t = room();
        let up = |y| ([0.0, -300.0], [80.0, y, 0.0, -300.0], "");
        same(
            &t,
            S,
            [80.0, 60.0],
            &[
                up(55.0),
                up(50.0),
                up(45.0),
                up(40.0),
                ([0.0, 300.0], [80.0, 45.0, 0.0, 300.0], ""),
                ([0.0, 300.0], [80.0, 47.9883, 0.0, 0.0], "f"),
            ],
        );
        // In it by more than a pixel it falls on; by less it is lifted onto it.
        same(
            &t,
            S,
            [80.0, 51.0],
            &[
                ([0.0, 15.0], [80.0, 51.25, 0.0, 15.0], ""),
                ([0.0, G], [80.0, 51.75, 0.0, 30.0], ""),
            ],
        );
        same(
            &t,
            S,
            [80.0, 48.6],
            &[
                ([0.0, 15.0], [80.0, 47.9998, 0.0, 0.0], "f"),
                ([0.0, G], [80.0, 47.9998, 0.0, 0.0], "f"),
            ],
        );
    }

    #[test]
    fn it_is_pushed_out_of_rock() {
        let t = room();
        for (from, y) in [(96.5, 95.9991), (101.0, 96.0093)] {
            let step = ([0.0, 15.0], [40.0, y, 0.0, 0.0], "f");
            same(&t, S, [40.0, from], &[step, step]);
        }
        // Deep in it there is still a way out: up here, to the nearer side.
        let mut b = Body::new(V2::new(20.0, 150.0), S);
        for _ in 0..200 {
            b.vel = V2::ZERO;
            b.slide(&t, DT);
        }
        assert!(b.feet.x.is_finite() && b.feet.y.is_finite(), "{:?}", b.feet);
    }

    #[test]
    fn a_way_as_high_as_itself_has_a_floor() {
        // (112 to 128, and a box 16 high. The engine lifts it to either side; see `Terrain::near`.)
        let mut b = Body::new(V2::new(40.0, 128.0), V2::new(10.0, 16.0));
        b.vel = V2::new(0.0, 15.0);
        b.slide(&room(), DT);
        assert!(b.on_floor && (b.feet.y - 128.0).abs() < 0.05, "{b:?}");
    }

    #[test]
    fn walls_have_no_seams() {
        // Down a wall of many cells, pressed against it, and along a floor of many: nothing catches.
        let t = room();
        let mut b = Body::new(V2::new(122.9, 70.0), S);
        for _ in 0..200 {
            b.vel = V2::new(60.0, 30.0);
            b.slide(&t, DT);
            assert!(b.wall == 1 || b.on_floor, "{b:?}");
        }
        assert!(b.on_floor && b.feet.y > 95.9);
        let mut b = Body::new(V2::new(101.1, 95.9253), S);
        let mut x = b.feet.x;
        while b.feet.x < 122.0 {
            b.vel = V2::new(17.0, 15.0);
            b.slide(&t, DT);
            assert!(b.on_floor && b.wall == 0 && b.feet.x > x + 0.2, "{b:?}");
            x = b.feet.x;
        }
    }

    #[test]
    fn a_gate_that_closes_pushes_aside() {
        // The gate's body reaches from 45 to 67.
        let mut t = zone(
            "legend G gate clear\n",
            "########\n#......#\n#......#\n#P.G...#\n########\n",
        );
        let rest = ([0.0, G], [39.9757, 63.9992, 0.0, 0.0], "f");
        let beside = ([0.0, 15.0], [39.9757, 63.9992, 0.0, 0.0], "f");
        same(&t, S, [43.0, 63.9253], &[beside, rest]);
        // Open, it is no more there.
        t.set_gate("t/gate0", false);
        assert_eq!(t.closed_gate_rects(), []);
        same(
            &t,
            S,
            [43.0, 63.9253],
            &[([0.0, 15.0], [43.0, 63.9253, 0.0, 0.0], "f")],
        );
        // Somebody in the middle of it when it shuts: out of it in the end, and on the floor.
        t.set_gate("t/gate0", true);
        assert_eq!(t.closed_gate_rects()[0], Rect::new(48.0, 48.0, 16.0, 16.0));
        let mut b = Body::new(V2::new(50.0, 63.9253), S);
        for _ in 0..60 {
            b.vel = V2::new(0.0, b.vel.y + 15.0);
            b.slide(&t, DT);
        }
        assert!(b.on_floor && b.feet.x < 40.0 && b.feet.y < 64.1, "{b:?}");
    }

    #[test]
    fn a_belt_carries_what_stands_on_it() {
        // Belts `>` run at 50 px/s; the top of theirs is at 41.
        let t = zone("", "#########\n#P......#\n#>>>>>>>#\n#########\n");
        let mut b = Body::new(V2::new(40.0, 40.9253), S);
        for i in 0..60 {
            b.vel = V2::new(0.0, b.vel.y + 15.0);
            b.slide(&t, DT);
            // (Known from the second step on, and never its own speed.)
            let want = 40.0 + 50.0 * DT * i as f32;
            assert!(b.on_floor && (b.feet.x - want).abs() < 0.02, "{i}: {b:?}");
            assert_eq!(b.vel, V2::ZERO);
        }
    }

    #[test]
    fn a_platform_takes_its_rider_along() {
        let mut t = zone(
            "legend p platform 6 -3 60\n",
            "################\n#..............#\n#..............#\n#..............#\n#...p..........#\n\
             #..............#\n#P.............#\n################\n",
        );
        t.tick(DT, 0.0);
        let at = |t: &Terrain| t.platforms().next().map(|(_, r, v)| (r, v)).unwrap();
        let mut b = Body::new(at(&t).0.pos + V2::new(23.0, -0.0747), S);
        let mut speed = V2::ZERO;
        // (Later its head would meet the ceiling.)
        for i in 0..60 {
            b.vel = V2::new(0.0, b.vel.y + 15.0);
            b.slide(&t, DT);
            assert!(b.on_floor, "{i}: {b:?}");
            // It is where the platform was when it was moved.
            let (area, vel) = at(&t);
            assert!(
                (b.feet.x - area.pos.x - 23.0).abs() < 0.05,
                "{i}: {b:?} {area:?}"
            );
            assert!((b.feet.y - area.pos.y).abs() < 0.1, "{i}: {b:?} {area:?}");
            speed = vel;
            t.tick(DT, f64::from(i) / 60.0);
        }
        assert!(speed.x > 0.0 && speed.y <= 0.0, "{speed:?}");
        // Off it goes with the platform's speed on top of its own.
        let carried = at(&t).1;
        b.vel = V2::new(0.0, -200.0);
        b.slide(&t, DT);
        assert!(!b.on_floor);
        assert!((b.vel.x - carried.x).abs() < 0.01, "{b:?}");
        assert!((b.vel.y - (carried.y - 200.0)).abs() < 0.01, "{b:?}");
    }

    #[test]
    fn test_move_looks_for_a_floor_ahead() {
        let t = room();
        let b = Body::new(V2::new(50.0, 95.9253), S);
        let ahead = |x: f32| b.test_move(&t, V2::new(x, 93.9253), V2::new(0.0, 10.0));
        assert!(ahead(58.0) && ahead(68.9));
        assert!(!ahead(69.1) && !ahead(80.0), "over the pit");
        // From above the ledge it is one; from below nothing.
        assert!(b.test_move(&t, V2::new(80.0, 46.0), V2::new(0.0, 10.0)));
        assert!(!b.test_move(&t, V2::new(80.0, 70.0), V2::new(0.0, -20.0)));
    }

    #[test]
    fn odd_places_and_speeds_break_nothing() {
        let t = room();
        for at in [
            V2::new(-5000.0, 90.0),
            V2::new(50.0, 1e6),
            V2::new(f32::NAN, 3.0),
            V2::new(f32::INFINITY, f32::NEG_INFINITY),
        ] {
            let mut b = Body::new(at, S);
            b.vel = V2::new(1e4, 15.0);
            b.slide(&t, DT);
            b.test_move(&t, at, V2::new(0.0, 10.0));
        }
        let mut b = Body::new(V2::new(40.0, 90.0), S);
        b.vel = V2::new(f32::NAN, 0.0);
        b.slide(&t, DT);
    }
}
