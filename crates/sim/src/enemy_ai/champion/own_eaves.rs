//! What only the mini-bosses of the Eaves have (docs/MINIBOSSES.md, "Only its own"). Which replicated field each
//! of them uses for it stands at its own section.

use super::super::super::math::{Rect, V2, approach};
use super::super::defs::{MoveDef, Own, Pattern};
use super::super::pose::Clip;
use super::super::{AttackId, Drive, EnemyBrain, Mode, Sense, projectile_id, roller};
use super::own::Hooks;
use super::own_deep::{arc_at, at_it};
use super::reach::{bolts, homeward};
use super::{
    Danger, attack_id, finish, fire, floor_under, mark, middle, nearest, params, still, topple,
};

pub(super) fn hooks(own: Own) -> Option<&'static dyn Hooks> {
    Some(match own {
        Own::Pull => &Pull,
        Own::Scoop => &Scoop,
        Own::Nest => &Nest,
        Own::Drawers => &Drawers,
        Own::Halves => &Halves,
        _ => return None,
    })
}

fn winding(b: &EnemyBrain) -> bool {
    b.mode == Mode::Windup && b.n == AttackId::Own
}

fn stage(b: &mut EnemyBrain, r: u8, secs: f32) {
    b.r = r;
    b.t = secs;
}

fn opened_by(b: &EnemyBrain, n: AttackId) -> bool {
    b.mode == Mode::Recover && b.n == n
}

/// Flies straight to `to`, `speed` px/s at most, there when it is there.
fn glide(s: &Sense, to: V2, speed: f32) -> Drive {
    let d = to - s.pos;
    let v = (d.length() / s.dt.max(0.001)).min(speed);
    Drive::fly(d.normalized() * v)
}

// ---------------------------------------------------------------------------------------------
// Old Bellpull: it wants pulling
// ---------------------------------------------------------------------------------------------

/// `meter`: how often it was pulled. `aim` (own): where on the floor it lets its fringe fly. (`mini.b`: it was
/// pulled in this opening.)
struct Pull;

const PULLS: u8 = 3;
/// Stunned by its own bell.
const RUNG: f32 = 3.2;

/// It hangs low and limp: the next blow is a pull.
pub fn hangs_low(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Pull
        && b.alive()
        && (opened_by(b, AttackId::Plunge) || opened_by(b, AttackId::Own))
}

impl Hooks for Pull {
    /// Out of easy reach.
    fn hover(&self, _b: &EnemyBrain) -> Option<f32> {
        Some(62.0)
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        (super::current(b)?.pattern == Pattern::Own).then(|| {
            let x = s.pos.x + (t.x - s.pos.x).clamp(-28.0, 28.0);
            V2::new(x, floor_under(s, V2::new(x, t.y)).unwrap_or(t.y))
        })
    }
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, t: V2) -> bool {
        params(b).moves[i].pattern != Pattern::Own
            || floor_under(s, t).is_some_and(|y| homeward(b, s, V2::new(s.pos.x, y)))
    }
    fn reaches(&self, _b: &EnemyBrain, s: &Sense, m: &MoveDef, at: V2) -> Option<bool> {
        let y = floor_under(s, at)?;
        Some(y - at.y < -m.hit[1] && (at.x - s.pos.x).abs() < 60.0)
    }
    /// It comes down as it wrings itself.
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        if !winding(b) {
            return None;
        }
        b.t -= s.dt;
        if b.t <= 0.0 {
            super::begin(b, s, foes);
        }
        Some(glide(s, b.aim, 190.0))
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 {
            finish(b, s, m);
        }
        glide(s, b.aim, 190.0)
    }
    fn strike(&self, b: &EnemyBrain, _feet: V2, m: &MoveDef) -> Option<Rect> {
        Some(b.front_box(m.hit, b.aim))
    }
    fn danger(&self, b: &EnemyBrain, _feet: V2, m: &MoveDef) -> Vec<Danger> {
        vec![Danger::Box(b.front_box(m.hit, b.aim))]
    }
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, _m: &MoveDef) {
        b.mini.b = 0.0;
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if knock == V2::ZERO || !hangs_low(b) || b.mini.b > 0.0 {
            return;
        }
        b.mini.b = 1.0;
        b.meter += if roller::from_above(knock) { 2 } else { 1 };
        if b.meter >= PULLS {
            b.meter = 0;
            topple(b, RUNG);
        }
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (b.mode == Mode::Stunned).then_some("rung")
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then_some(Clip::Loop(0, 3))
    }
}

/// Whether it is what `rung` shows: stunned by the bell.
pub fn rung(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Pull && b.alive() && b.mode == Mode::Stunned
}

// ---------------------------------------------------------------------------------------------
// The Good Chair: nobody was allowed to sit in it
// ---------------------------------------------------------------------------------------------

/// `r`: 0 it lunges, 1 its wings are shut round somebody (`spot`: where they stood when it had them, `meter`: blows
/// on it since, `t`: until it lets go by itself). What it does to whoever sits in it is up to their own game
/// (`nodes/game/minis/eaves.rs`).
struct Scoop;

const LUNGE: f32 = 0.2;
const LUNGES: f32 = 300.0;
pub const SHUT: f32 = 2.4;
pub const PINCH: f32 = 0.8;
const FREES: u8 = 3;
/// Whoever is this near to what it scoops at is in it.
const LAP: V2 = V2::new(5.0, 26.0);

/// Its wings are shut round whoever stood there.
pub fn holds(b: &EnemyBrain) -> Option<V2> {
    (b.def.own() == Own::Scoop && b.alive() && at_it(b) && b.r == 1)
        .then_some(b.spot)
        .flatten()
}

/// How often it has pinched whoever is in it.
pub fn pinched(b: &EnemyBrain) -> u8 {
    if holds(b).is_some() {
        ((SHUT - b.t) / PINCH) as u8
    } else {
        0
    }
}

impl Hooks for Scoop {
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.meter = 0;
            b.spot = None;
            stage(b, 0, LUNGE);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.r == 1 {
            if b.t <= 0.0 {
                b.spot = None;
                finish(b, s, m);
            }
            return still(b, s);
        }
        let lap = b.front_box(m.hit, s.pos);
        let sits = |t: &V2| lap.intersects(&Rect::from_feet(*t, 2.0 * LAP.x, LAP.y));
        let caught: Vec<V2> = foes.iter().copied().filter(sits).collect();
        if let Some(t) = nearest(s.pos, &caught) {
            b.spot = Some(t);
            stage(b, 1, SHUT);
            return Drive::ground(0.0);
        }
        if b.t <= 0.0 || b.blocked_ahead(s) {
            finish(b, s, m);
            // (Sprung, and nobody in it.)
            b.t *= 2.0;
            return Drive::ground(0.0);
        }
        Drive::ground(f32::from(b.facing) * LUNGES)
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if knock == V2::ZERO || holds(b).is_none() {
            return;
        }
        b.meter += 1;
        if b.meter >= FREES {
            b.meter = 0;
            b.spot = None;
            let secs = super::current(b).map_or(1.5, |m| m.recover);
            topple(b, secs);
        }
    }
    /// From behind blows ring on its frame.
    fn damage_pct(&self, b: &EnemyBrain, knock: V2) -> i32 {
        let sideways = knock.x.abs() > knock.y.abs();
        let behind = sideways && knock.x * f32::from(b.facing) > 0.0;
        let open = matches!(b.mode, Mode::Recover | Mode::Stunned) || holds(b).is_some();
        if behind && !open && b.phase > 0 {
            25
        } else {
            100
        }
    }
    fn strike(&self, _b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Option<Rect> {
        None
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        if at_it(b) && b.r == 1 {
            return Vec::new();
        }
        let mut r = b.front_box(m.hit, feet);
        let left = if at_it(b) { b.t.max(0.0) } else { LUNGE };
        let on = LUNGES * left;
        if b.facing < 0 {
            r.pos.x -= on;
        }
        r.size.x += on;
        vec![Danger::Box(r)]
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        holds(b).is_some().then_some("shut")
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        (at_it(b) && b.r == 0).then_some(Clip::Hold(0))
    }
}

// ---------------------------------------------------------------------------------------------
// The Lodger: a nest of what it took
// ---------------------------------------------------------------------------------------------

/// `spot`: its nest, on the floor. `meter`: blows it has had in the air (low half), and those the nest still takes
/// (high half). `r` (own): 0 it flies there, 1 it sits in it and mends. The nest is a shot of its own that stands
/// still, so that anyone can strike it; that reaches its brain through [`Hooks::struck`]. (`mini.a`: until that
/// shot is made anew, `mini.b`: a nest is due where it is.)
struct Nest;

pub const NEST: &str = "housemartlet_nest";
/// That shot lives this long.
const LASTS: f32 = 4.0;
const DROPS: u8 = 3;
const NEST_BLOWS: u8 = 3;
const DOWNED: f32 = 2.6;
const SITS: f32 = 3.0;
const MENDS: f32 = 0.5;
const MENDS_PCT: u8 = 3;

/// Where its nest is, and the blows it still takes.
pub fn nest(b: &EnemyBrain) -> Option<(V2, u8)> {
    (b.def.own() == Own::Nest && b.alive() && b.phase > 0)
        .then_some(b.spot)
        .flatten()
        .map(|p| (p, b.meter >> 4))
}

/// It sits in it.
pub fn nesting(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Nest && at_it(b) && b.r == 1
}

fn nest_struck(b: &mut EnemyBrain) {
    let left = (b.meter >> 4).saturating_sub(1);
    b.meter = b.meter & 0x0f | left << 4;
    b.mini.a = 0.12;
    if left == 0 {
        b.spot = None;
        if nesting(b) {
            topple(b, DOWNED);
        }
    }
}

impl Hooks for Nest {
    fn for_itself(&self) -> bool {
        true
    }
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        Some(false)
    }
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, _t: V2) -> bool {
        params(b).moves[i].pattern != Pattern::Own
            || b.hp < b.max_hp && nest(b).is_some_and(|(p, _)| homeward(b, s, p))
    }
    fn aim(&self, b: &EnemyBrain, _s: &Sense, _t: V2) -> Option<V2> {
        (super::current(b)?.pattern == Pattern::Own)
            .then_some(b.spot)
            .flatten()
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        if std::mem::take(&mut b.mini.b) > 0.0
            && b.spot.is_none()
            && let Some(y) = floor_under(s, s.pos)
        {
            b.spot = Some(V2::new(s.pos.x, y));
            b.meter = b.meter & 0x0f | NEST_BLOWS << 4;
            b.mini.a = 0.0;
        }
        if let Some(p) = b.spot {
            b.mini.a -= s.dt;
            if b.mini.a <= 0.0 {
                b.mini.a = LASTS;
                fire(b, projectile_id(NEST), p, V2::ZERO, 0.0);
            }
        }
        None
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            stage(b, 0, 1.6);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let before = b.t;
        b.t -= s.dt;
        let Some(p) = b.spot else {
            // (Scattered under its beak.)
            finish(b, s, m);
            return still(b, s);
        };
        if b.r == 0 {
            if (p - s.pos).length() < 6.0 {
                stage(b, 1, SITS);
            } else if b.t <= 0.0 {
                finish(b, s, m);
            }
            return glide(s, p, 230.0);
        }
        if (before / MENDS).ceil() > (b.t / MENDS).ceil() {
            b.heal(MENDS_PCT);
        }
        if b.t <= 0.0 {
            finish(b, s, m);
        }
        glide(s, p, 230.0)
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if knock == V2::ZERO {
            return;
        }
        if nesting(b) {
            nest_struck(b);
        } else if matches!(b.mode, Mode::Chase | Mode::Windup | Mode::Attack) {
            b.meter += 1;
            if b.meter & 0x0f >= DROPS {
                b.meter &= 0xf0;
                b.mini.b = 1.0;
                topple(b, DOWNED);
            }
        }
    }
    fn struck(&self, b: &mut EnemyBrain, key: &str) {
        if key == NEST && b.spot.is_some() {
            nest_struck(b);
        }
    }
    fn strike(&self, _b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Option<Rect> {
        None
    }
    fn danger(&self, _b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Vec<Danger> {
        Vec::new()
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (at_it(b) && b.r == 0).then_some("idle")
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if nesting(b) {
            Some(Clip::Loop(0, 3))
        } else {
            at_it(b).then_some(Clip::Row)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Tallboy: its drawers
// ---------------------------------------------------------------------------------------------

/// `r` (own): 0-2 the bottom, the middle, the top drawer comes out, 3 the top one empties itself. They stay out
/// for the opening after it (its `Recover` with `n` = Own).
struct Drawers;

const PULLS_OUT: f32 = 0.45;
const EMPTIES: f32 = 0.3;
/// Each drawer's shove hurts for this long.
const SHOVES: f32 = 0.16;
/// The drawers, from the bottom: their tops over its feet, and how far out they come from its middle.
pub const TOPS: [f32; 3] = [17.0, 29.0, 41.0];
pub const FRONT: f32 = 18.0;
pub const OUT: f32 = 46.0;
const DEEP: f32 = 12.0;
const HEAP: &str = "tallboy_heap";

/// How many of its drawers stand open.
pub fn drawers(b: &EnemyBrain) -> usize {
    if b.def.own() != Own::Drawers || !b.alive() {
        0
    } else if at_it(b) {
        usize::from(b.r + 1).min(3)
    } else if opened_by(b, AttackId::Own) {
        3
    } else {
        0
    }
}

fn drawer(b: &EnemyBrain, i: usize, feet: V2) -> Rect {
    b.front_box([FRONT, -TOPS[i], OUT - FRONT + 4.0, DEEP], feet)
}

impl Hooks for Drawers {
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            stage(b, 0, PULLS_OUT);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t > 0.0 {
            return still(b, s);
        }
        match b.r {
            0 | 1 => {
                let r = b.r + 1;
                stage(b, r, PULLS_OUT);
            }
            2 => {
                stage(b, 3, EMPTIES);
                // On whoever is nearest, and to both sides of them; one more for each of the others.
                let t = nearest(s.pos, foes).unwrap_or(s.pos);
                for dx in [0.0, -40.0, 40.0] {
                    mark(b, s, HEAP, V2::new(t.x + dx, t.y), super::MARKED);
                }
                for o in foes.iter().filter(|o| (o.x - t.x).abs() > 60.0).take(3) {
                    mark(b, s, HEAP, *o, super::MARKED);
                }
            }
            _ => finish(b, s, m),
        }
        still(b, s)
    }
    fn strike(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Option<Rect> {
        (b.r < 3 && b.t > PULLS_OUT - SHOVES).then(|| drawer(b, usize::from(b.r), feet))
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        let next = if winding(b) { 0 } else { usize::from(b.r) + 1 };
        if next > 2 {
            return Vec::new();
        }
        (next..3).map(|i| Danger::Box(drawer(b, i, feet))).collect()
    }
    /// Shut it is solid walnut; its soft place is what is in the drawers, from the front or on top of them.
    fn damage_pct(&self, b: &EnemyBrain, knock: V2) -> i32 {
        if b.phase == 0 {
            return 100;
        }
        let behind = knock.x.abs() > knock.y.abs() && knock.x * f32::from(b.facing) > 0.0;
        if opened_by(b, AttackId::Own) {
            // (Being open is worth 1.3 by itself.)
            if behind { 27 } else { 100 }
        } else {
            35
        }
    }
    fn shut(&self, b: &EnemyBrain) -> bool {
        !opened_by(b, AttackId::Own)
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        opened_by(b, AttackId::Own).then_some("open")
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then_some(Clip::Hold(u32::from(b.r)))
    }
}

// ---------------------------------------------------------------------------------------------
// Half-Past: it keeps swinging
// ---------------------------------------------------------------------------------------------

/// `spot`: what it hangs from. `meter`: how often its swing was shortened. `aim` (own): how far out this swing
/// goes, and the floor under its lowest point. The swing itself is a function of the shared clock: at one wall when
/// that is a multiple of [`BEAT`], at the other half a beat later. (`mini.a`: how far it swings now, `mini.due`: how
/// near the last turn or the next one is (s), which turn that is and the last one it was struck at.)
struct Halves;

pub const BEAT: f64 = 4.0;
const HALF: f64 = BEAT / 2.0;
/// Turns are told apart by their number in this many.
const TURNS: f64 = 1024.0;
/// A blow this near to a turn shortens the swing (s).
const ON_THE_BEAT: f32 = 0.35;
const SHORTER: f32 = 0.8;
const STOPS_AT: u8 = 5;
const STANDS: f32 = 4.0;
/// Its rod is at least this long.
const ROD: f32 = 190.0;
const WIDEST: i32 = 150;
const NARROWEST: i32 = 56;
/// It gets into its swing, and out of it, this fast (px of width a second).
const GROWS: f32 = 130.0;
/// Moving slower than its fastest by this much it hurts nobody.
const FAST: f32 = 0.45;
const FACE: [f32; 4] = [-16.0, -36.0, 32.0, 34.0];

/// How far through a swing the clock is: -1 at one wall, 1 at the other.
fn along(clock: f64) -> f32 {
    -(clock * std::f64::consts::PI / HALF).cos() as f32
}

/// Seconds until it turns.
pub fn until_turn(clock: f64) -> f32 {
    (HALF - clock.rem_euclid(HALF)) as f32
}

/// What it hangs from.
pub fn rod(b: &EnemyBrain) -> Option<V2> {
    (b.def.own() == Own::Halves && b.alive() && b.phase > 0)
        .then_some(b.spot)
        .flatten()
}

/// The floor under its place, and what it hangs from there.
fn hangs(b: &EnemyBrain, s: &Sense) -> (V2, V2) {
    let low = V2::new(b.home.x, floor_under(s, b.home).unwrap_or(b.home.y));
    let top = s.footing.as_ref().and_then(|f| {
        f.solids
            .iter()
            .filter(|r| low.x >= r.pos.x && low.x < r.pos.x + r.size.x)
            .map(|r| r.pos.y + r.size.y)
            .filter(|y| *y < low.y - b.size().y)
            .max_by(f32::total_cmp)
    });
    let pivot = V2::new(low.x, top.unwrap_or(f32::MAX).min(low.y - ROD));
    (low, pivot)
}

/// How far to each side it can swing from there.
fn widest(b: &EnemyBrain, s: &Sense, low: V2, pivot: V2) -> f32 {
    let body = b.size() + V2::new(4.0, 0.0);
    let free = |a: i32| {
        s.footing.is_none_or(|f| {
            (-a / 8..=a / 8).all(|i| f.fits(arc_at(pivot, low, (i * 8) as f32), body))
        })
    };
    let a = (NARROWEST / 8..=WIDEST / 8).rev().map(|a| a * 8);
    a.into_iter().find(|a| free(*a)).unwrap_or(0) as f32
}

/// It swings with its whole weight, and fast enough to hurt.
fn sweeps(b: &EnemyBrain) -> bool {
    let u = 1.0 - b.t / HALF as f32;
    at_it(b) && (u * std::f32::consts::PI).sin() > FAST
}

impl Halves {
    /// Its wind-up, begun now, ends as it turns.
    fn fits(b: &EnemyBrain, s: &Sense, m: &MoveDef) -> bool {
        (until_turn(s.clock) - m.windup * b.windup_mul).abs() <= s.dt * 0.75
    }

    /// The next of its moves in turn that gets at somebody from where it turns next. (Once it has waited for a
    /// while: of those whose wind-up fits right now.)
    fn next(b: &EnemyBrain, s: &Sense, end: V2, wide: f32, foes: &[V2]) -> Option<(usize, V2)> {
        let moves = &params(b).moves;
        let t = nearest(end, foes)?;
        let there = Sense { pos: end, ..*s };
        (0..moves.len())
            .map(|i| (usize::from(b.w) + i) % moves.len())
            .find(|i| {
                let m = &moves[*i];
                // (With nobody else to get at it swings at them again sooner.)
                let again = m.pattern == Pattern::Own && b.t > 1.5;
                let fits = b.t < 1.5 || Self::fits(b, s, m);
                (b.mini.ready[*i] <= 0.0 || again)
                    && fits
                    && match m.pattern {
                        Pattern::Nova => {
                            (t - V2::new(0.0, 13.0) - middle(b, end)).length() < m.radius + 12.0
                        }
                        Pattern::Own => {
                            (t.x - b.home.x).abs() < wide + 20.0 && (b.home.y - t.y).abs() < 60.0
                        }
                        _ => bolts(b, &there, m, t),
                    }
            })
            .map(|i| (i, t))
    }
}

impl Hooks for Halves {
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        if b.mode == Mode::Intro {
            return None;
        }
        let (low, pivot) = hangs(b, s);
        b.spot = Some(pivot);
        if b.mini.spots.is_empty() {
            let w = widest(b, s, low, pivot);
            b.mini.spots.push(V2::new(w, 0.0));
            // (Taken up in the middle it is where it is.)
            let now = along(s.clock);
            if now.abs() > 0.2 && (s.pos.x - low.x).abs() > 12.0 {
                b.mini.a = ((s.pos.x - low.x) / now).clamp(0.0, w);
            }
        }
        let full = b.mini.spots[0].x * SHORTER.powi(i32::from(b.meter));
        let stands = b.mode == Mode::Stunned;
        let to = if stands { 0.0 } else { full };
        b.mini.a = approach(b.mini.a, to, GROWS * s.dt * if stands { 3.0 } else { 1.0 });
        let at = |k: f32, wide: f32| arc_at(pivot, low, wide * k);
        let swing = |b: &EnemyBrain| glide(s, at(along(s.clock), b.mini.a), 620.0);

        // How near the turn is, for the blows of this tick.
        let left = until_turn(s.clock);
        let near = left.min(HALF as f32 - left);
        // (Counted round: the clock is the seconds since 1970, and a turn of those is lost in an `f32`.)
        let turn = (s.clock / HALF).round().rem_euclid(TURNS) as f32;
        let struck = b.mini.due.first().map_or(-1.0, |d| d.1.y);
        b.mini.due = vec![(near, V2::new(turn, struck))];

        match b.mode {
            Mode::Stunned => {
                b.t -= s.dt;
                if b.t <= 0.0 {
                    // Wound up again.
                    b.meter = 0;
                    b.mode = Mode::Chase;
                    b.t = 0.0;
                    b.cd = 1.0;
                }
            }
            Mode::Recover => {
                b.t -= s.dt;
                if b.t <= 0.0 {
                    b.mode = Mode::Chase;
                    b.t = 0.0;
                    b.cd = b.def.ai.cooldown;
                }
            }
            Mode::Windup => {
                b.t -= s.dt;
                if b.t <= 0.0 {
                    super::begin(b, s, foes);
                    if b.n == AttackId::Own {
                        b.t = left.max(HALF as f32 - 0.1).min(HALF as f32);
                        b.facing = if along(s.clock) < 0.0 { 1 } else { -1 };
                    }
                }
            }
            Mode::Attack if b.n == AttackId::Own => {
                b.t -= s.dt;
                if b.t <= 0.0
                    && let Some(m) = super::current(b)
                {
                    finish(b, s, m);
                }
            }
            Mode::Attack => {
                super::attack(b, s, foes);
            }
            _ => {
                b.mode = Mode::Chase;
                if b.mini.a < full * 0.9 {
                    // (Getting into its swing: nobody is out of its reach yet.)
                    b.t = 0.0;
                }
                // It turns next at the wall it is on its way to, and there its blow falls.
                let end = at(along(s.clock + f64::from(left)).signum(), full);
                if b.cd <= 0.0
                    && b.mini.a > full * 0.9
                    && let Some((i, t)) = Self::next(b, s, end, full, foes)
                {
                    let m = &params(b).moves[i];
                    if Self::fits(b, s, m) {
                        b.face_toward(t.x, end.x);
                        b.k = i as u8;
                        b.w = ((i + 1) % params(b).moves.len()) as u8;
                        b.mini.ready[i] = m.cooldown;
                        b.mini.waited = 0.0;
                        b.t = 0.0;
                        let aim = match m.pattern {
                            Pattern::Own => V2::new(full, low.y),
                            _ => t - V2::new(0.0, 13.0),
                        };
                        b.begin_windup(attack_id(m.pattern), left / b.windup_mul, aim);
                    }
                }
            }
        }
        Some(swing(b))
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        let Some((near, V2 { x: turn, y: struck })) = b.mini.due.first().copied() else {
            return;
        };
        if knock == V2::ZERO
            || near > ON_THE_BEAT
            || turn == struck
            || matches!(b.mode, Mode::Intro | Mode::Stunned)
        {
            return;
        }
        b.mini.due[0].1.y = turn;
        b.meter += 1;
        if b.meter >= STOPS_AT {
            topple(b, STANDS);
        }
    }
    fn shut(&self, b: &EnemyBrain) -> bool {
        b.mode != Mode::Stunned
    }
    fn sinks(&self, _b: &EnemyBrain) -> bool {
        false
    }
    fn strike(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Option<Rect> {
        sweeps(b).then(|| b.front_box(FACE, feet))
    }
    /// The way it will swing.
    fn danger(&self, b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Vec<Danger> {
        let (true, Some(pivot)) = (winding(b), b.spot) else {
            return Vec::new();
        };
        let low = V2::new(b.home.x, b.aim.y);
        let at = |k: f32| arc_at(pivot, low, b.aim.x * k) - V2::new(0.0, 14.0);
        [(-1.0, -0.5), (-0.5, 0.0), (0.0, 0.5), (0.5, 1.0)]
            .map(|(p, q)| Danger::Line(at(p), at(q)))
            .to_vec()
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (b.mode == Mode::Recover).then_some("idle")
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then(|| {
            let u = 1.0 - b.t / HALF as f32;
            Clip::Hold((u * 4.0).clamp(0.0, 3.0) as u32)
        })
    }
}
