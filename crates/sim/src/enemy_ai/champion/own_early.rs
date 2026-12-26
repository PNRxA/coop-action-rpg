//! What only the mini-bosses of the Mossy Ruins and the Crystal Caverns have (docs/MINIBOSSES.md, "Only its own").
//! What `meter` and `spot` mean for each is said at its type: a puppet draws and tests from those.

use super::super::super::math::{Rect, V2, approach};
use super::super::defs::{MoveDef, Own, Pattern, mix};
use super::super::pose::Clip;
use super::super::roller::from_above;
use super::super::{AttackId, Drive, EnemyBrain, Mode, Sense, projectile_id};
use super::own::Hooks;
use super::reach::{homeward, level};
use super::{Danger, MARKED, fire, floor_under, into, nearest, still, topple};

pub(super) fn hooks(own: Own) -> Option<&'static dyn Hooks> {
    Some(match own {
        Own::Toll => &Toll,
        Own::Drink => &Drink,
        Own::Ring => &Ring,
        Own::Draught => &Draught,
        Own::Listen => &Listen,
        Own::Thread => &Thread,
        Own::Mirrors => &Mirrors,
        Own::Echo => &Echo,
        Own::Shell => &Shell,
        Own::Dark => &Dark,
        _ => return None,
    })
}

/// Its own move is live.
fn at_it(b: &EnemyBrain) -> bool {
    b.alive() && b.mode == Mode::Attack && b.n == AttackId::Own
}

// ---------------------------------------------------------------------------------------------
// Old Tollbar
// ---------------------------------------------------------------------------------------------

/// The smash itself is an ordinary blow; the coins are every client's own affair
/// (`nodes/game/minis/early.rs`).
struct Toll;
impl Hooks for Toll {}

/// A blow of this one takes toll right now.
pub fn takes_toll(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Toll && at_it(b)
}

/// What one blow takes out of a purse of `coins`.
pub fn toll(coins: u32, zone_level: u16) -> u32 {
    (coins.div_ceil(50)).min(4 * u32::from(zone_level))
}

// ---------------------------------------------------------------------------------------------
// Mother Tangle
// ---------------------------------------------------------------------------------------------

/// `meter`: blows that have landed while she drinks.
struct Drink;
/// Blows that choke her.
pub const CHOKE: u8 = 3;
/// She gets this much of her Max HP back at a draught, one every [`GULP`] s.
const GULP_PCT: u8 = 4;
const GULP: f32 = 0.5;
const CHOKED: f32 = 2.6;

pub fn drinking(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Drink && at_it(b)
}

impl Hooks for Drink {
    fn for_itself(&self) -> bool {
        true
    }
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        Some(false)
    }
    fn may(&self, b: &EnemyBrain, _s: &Sense, i: usize, _t: V2) -> bool {
        // (Whole, she isn't thirsty.)
        super::params(b).moves[i].pattern != Pattern::Own || b.hp < b.max_hp
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, _m: &MoveDef, _foes: &[V2]) {
        b.meter = 0;
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let gulps = |t: f32| (t / GULP) as u32;
        let before = gulps(into(b, m));
        b.t -= s.dt;
        if gulps(into(b, m)) > before {
            b.heal(GULP_PCT);
        }
        if b.t <= 0.0 {
            super::finish(b, s, m);
        }
        still(b, s)
    }
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, _m: &MoveDef) {
        b.meter = 0;
    }
    fn on_hit(&self, b: &mut EnemyBrain, _knock: V2) {
        if drinking(b) {
            b.meter += 1;
            if b.meter >= CHOKE {
                b.meter = 0;
                topple(b, CHOKED);
            }
        }
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 3))
    }
}

// ---------------------------------------------------------------------------------------------
// The Cracked Bell
// ---------------------------------------------------------------------------------------------

/// `meter`: seconds until its crown can be rung again.
struct Ring;
const RUNG: f32 = 2.2;
const RING_AGAIN: u8 = 7;
/// Percent of a blow its bronze lets through.
const BRONZE_PCT: i32 = 40;
/// It spins across the floor this fast.
const SPIN: f32 = 165.0;

/// Its crown can be rung.
pub fn crown_ready(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Ring && b.meter == 0 && b.mode != Mode::Stunned
}

impl Hooks for Ring {
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        if b.meter > 0 {
            b.mini.a += s.dt;
            if b.mini.a >= 1.0 {
                b.mini.a -= 1.0;
                b.meter -= 1;
            }
        }
        None
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if from_above(knock) && crown_ready(b) {
            b.meter = RING_AGAIN;
            b.mini.a = 0.0;
            topple(b, RUNG);
        }
    }
    fn damage_pct(&self, b: &EnemyBrain, knock: V2) -> i32 {
        // (Burns and poison have no side; ringing or out of breath it is open.)
        let open = matches!(b.mode, Mode::Recover | Mode::Stunned);
        if open || knock == V2::ZERO || from_above(knock) {
            100
        } else {
            BRONZE_PCT
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 {
            super::finish(b, s, m);
        } else if !b.blocked_ahead(s) {
            return Drive::ground(f32::from(b.facing) * SPIN);
        }
        still(b, s)
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        // As far as it will still go.
        let left = if b.mode == Mode::Windup { m.time } else { b.t };
        let mut r = b.front_box(m.hit, feet);
        let way = SPIN * left.max(0.0);
        if b.facing < 0 {
            r.pos.x -= way;
        }
        r.size.x += way;
        vec![Danger::Box(r)]
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 3))
    }
}

// ---------------------------------------------------------------------------------------------
// Old Siphon
// ---------------------------------------------------------------------------------------------

/// Its own move is the pull (`time` s), then the bite.
struct Draught;
const BITE: f32 = 0.25;
/// Its belly is full of air for so long.
const BREATH: f32 = 7.0;
/// It pulls from this far.
pub const DRAUGHT_REACH: f32 = 190.0;
/// And this fast at its mouth, px/s: a run (120) gets away from it, slowly.
const DRAUGHT_PULL: f32 = 88.0;

/// It sucks in air.
pub fn drawing(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Draught && at_it(b) && b.t > BITE
}

/// What the draught does to somebody standing at `at`: px/s to the side.
pub fn draught_pull(b: &EnemyBrain, feet: V2, at: V2) -> f32 {
    let ahead = (at.x - feet.x) * f32::from(b.facing);
    let level = (at.y - feet.y).abs() < 64.0;
    if !drawing(b) || !level || !(4.0..DRAUGHT_REACH).contains(&ahead) {
        return 0.0;
    }
    -f32::from(b.facing) * DRAUGHT_PULL * (1.0 - 0.45 * ahead / DRAUGHT_REACH)
}

impl Hooks for Draught {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, m: &MoveDef, at: V2) -> Option<bool> {
        // (It draws along its own floor, and bites what gets there.)
        let clear = s.sees(super::middle(b, s.pos), at - V2::new(0.0, 13.0));
        Some(clear && level(b, s, m.hit, at))
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.t = m.time + BITE;
        }
    }
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef) {
        if m.pattern == Pattern::Own {
            b.mini.ready[usize::from(b.k)] = BREATH;
        }
    }
    fn strike(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Option<Rect> {
        (b.t <= BITE).then(|| b.front_box(m.hit, feet))
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        if b.mode == Mode::Windup || drawing(b) {
            vec![Danger::Box(b.front_box(m.hit, feet))]
        } else {
            Vec::new()
        }
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        let shown = if b.t > BITE {
            Clip::Loop(0, 2)
        } else {
            Clip::Hold(3)
        };
        Some(shown)
    }
}

// ---------------------------------------------------------------------------------------------
// The Eavesdropper
// ---------------------------------------------------------------------------------------------

/// `spot`: where it heard the last sound; `meter` 1: it cups its ears. Only in the zone: `mini.a` the
/// seconds of silence, `mini.b` the side a blow came from, `mini.spots` where everyone stood a tick
/// ago, `mini.due` the sounds of the last half second (and how old they are).
struct Listen;
/// Slower than this somebody stands still (px/s).
const FOOTFALL: f32 = 18.0;
/// After this much silence it has lost whom it heard: it is left with a sound of [`STALE`] s before.
const LOST: f32 = 0.6;
const STALE: f32 = 0.5;
/// After this much it cups its ears, for this long at most.
const CUP: f32 = 1.2;
const LEAN: f32 = 2.6;

pub fn listening(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Listen && b.alive() && b.mode == Mode::Chase && b.meter == 1
}

/// Who made a sound since the last tick: the nearest of those who moved or struck.
fn heard(b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<V2> {
    let was = std::mem::replace(&mut b.mini.spots, foes.to_vec());
    let side = std::mem::take(&mut b.mini.b);
    if side != 0.0 {
        let from = |f: &&V2| (f.x - s.pos.x) * side >= 0.0;
        let there: Vec<V2> = foes.iter().filter(from).copied().collect();
        return nearest(s.pos, &there).or_else(|| nearest(s.pos, foes));
    }
    let moved = |f: &&V2| {
        let d = nearest(**f, &was).map_or(0.0, |p| (**f - p).length());
        d > FOOTFALL * s.dt
    };
    let loud: Vec<V2> = foes.iter().filter(moved).copied().collect();
    nearest(s.pos, &loud)
}

impl Hooks for Listen {
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        for d in &mut b.mini.due {
            d.0 += s.dt;
        }
        if let Some(at) = heard(b, s, foes) {
            b.spot = Some(at);
            b.mini.a = 0.0;
            b.mini.due.retain(|d| d.0 <= STALE);
            b.mini.due.push((0.0, at));
            if std::mem::take(&mut b.meter) == 1 {
                b.cd = b.cd.max(0.2);
            }
            return None;
        }
        if b.meter == 1 {
            // (Made again, the zone goes on from here.)
            b.mini.a = b.mini.a.max(CUP);
        }
        let was = b.mini.a;
        b.mini.a += s.dt;
        if was < LOST && b.mini.a >= LOST {
            if let Some((_, old)) = b.mini.due.first() {
                b.spot = Some(*old);
            }
            b.mini.due.clear();
        }
        if b.mode != Mode::Chase || b.mini.a < CUP {
            return None;
        }
        if b.mini.a < CUP + LEAN && !super::warded(b) {
            b.meter = 1;
            return Some(still(b, s));
        }
        // Enough: it strikes out at the last thing it heard.
        b.meter = 0;
        b.mini.a = 0.0;
        b.cd = 0.0;
        None
    }
    fn target(&self, b: &EnemyBrain, _s: &Sense, _foes: &[V2]) -> Option<V2> {
        b.spot
    }
    fn feels(&self, b: &mut EnemyBrain, knock: V2) {
        if knock.x != 0.0 {
            b.mini.b = -knock.x.signum();
        } else if knock != V2::ZERO {
            b.mini.b = f32::from(b.facing);
        }
    }
    fn open(&self, b: &EnemyBrain) -> bool {
        listening(b)
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        listening(b).then_some("tired")
    }
}

// ---------------------------------------------------------------------------------------------
// Wickweaver
// ---------------------------------------------------------------------------------------------

/// `meter`: blows landed since it came down. Stunned: the thread is cut.
struct Thread;
/// Blows that cut the thread.
pub const CUTS: u8 = 3;
const CUT: f32 = 3.0;
/// Its legs hang this far below its feet: that much air a plunge leaves.
const LEGS: f32 = 18.0;
/// Lower than this it climbs.
const CLIMB: f32 = 58.0;
/// How far it swings to each side, and how much it rises there.
const SWING: f32 = 66.0;
const RISE: f32 = 12.0;
/// The swing passes this high over the floor.
const PASS: f32 = 74.0;
/// It drips at these points of the swing (parts of its time, of its width).
const DRIPS: [(f32, f32); 4] = [(0.25, 1.0), (0.5, 0.0), (0.75, -1.0), (0.98, 0.0)];

/// Hanging low, in reach of a blade: from its plunge until it climbs again.
pub fn hangs_low(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Thread
        && b.alive()
        && b.n == AttackId::Plunge
        && matches!(b.mode, Mode::Attack | Mode::Recover)
}

impl Hooks for Thread {
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        // Up its thread first, out of reach, before it does anything else.
        let t = nearest(s.pos, foes)?;
        let low = floor_under(s, t).unwrap_or(t.y) - s.pos.y < CLIMB;
        // (Under a ledge it first has to get out from there, as it flies up to anybody.)
        let up = s.pos - V2::new(0.0, 8.0);
        let roof = s.on_ceiling || s.footing.is_some_and(|f| !f.flies(s.pos, up, b.size()));
        (b.mode == Mode::Chase && low && !roof).then(|| {
            b.cd = b.cd.max(0.2);
            Drive::fly(V2::new(approach(s.vel.x, 0.0, 700.0 * s.dt), -150.0))
        })
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        match super::current(b)?.pattern {
            Pattern::Plunge => Some(V2::new(t.x, floor_under(s, t).unwrap_or(t.y) - LEGS)),
            // It swings about where it hangs; the drops fall on the floor under it.
            Pattern::Own => Some(V2::new(s.pos.x, floor_under(s, s.pos).unwrap_or(t.y))),
            _ => None,
        }
    }
    fn reaches(&self, _b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        // (Wax falls straight down along its swing.)
        let over = V2::new(at.x, s.pos.y);
        let under = at.y > s.pos.y && (at.x - s.pos.x).abs() < SWING + 8.0;
        Some(under && s.sees(s.pos, over) && s.sees(over, at - V2::new(0.0, 13.0)))
    }
    fn lands(&self, b: &EnemyBrain) -> V2 {
        b.aim + V2::new(0.0, LEGS)
    }
    fn windup(&self, b: &mut EnemyBrain, _s: &Sense, _foes: &[V2]) {
        b.meter = 0;
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.r = m.shots.max(1) + u8::from(b.players > 1);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        let k = into(b, m) / m.time;
        let total = m.shots.max(1) + u8::from(b.players > 1);
        let next = usize::from(total.saturating_sub(b.r));
        if b.r > 0
            && let Some((at, x)) = DRIPS.get(next)
            && k >= *at
        {
            b.r -= 1;
            let from = V2::new(b.aim.x + x * SWING, s.pos.y);
            // (Not through a wall it was stopped by.)
            if s.sees(s.pos, from) {
                fire(b, projectile_id(&m.proj), from, V2::ZERO, 0.0);
            }
        }
        if b.t <= 0.0 {
            super::finish(b, s, m);
            return still(b, s);
        }
        let side = (k * std::f32::consts::TAU).sin();
        let want = V2::new(b.aim.x + SWING * side, b.aim.y - PASS - RISE * side * side);
        let v = (want - s.pos) * (1.0 / s.dt.max(0.001));
        Drive::fly(v.normalized() * v.length().min(380.0))
    }
    fn recovered(&self, b: &mut EnemyBrain, _s: &Sense) {
        b.meter = 0;
    }
    fn on_hit(&self, b: &mut EnemyBrain, _knock: V2) {
        if hangs_low(b) {
            b.meter += 1;
            if b.meter >= CUTS {
                b.meter = 0;
                topple(b, CUT);
            }
        }
    }
    fn sinks(&self, b: &EnemyBrain) -> bool {
        b.mode == Mode::Stunned
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        // (`tired` lies on its back: that is for when the thread is cut.)
        (b.mode == Mode::Recover).then_some("idle")
    }
    fn danger(&self, b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Vec<Danger> {
        let spot = |x: f32| Danger::Spot(V2::new(b.aim.x + x * SWING, b.aim.y));
        [-1.0, 0.0, 1.0].map(spot).to_vec()
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        let m = super::current(b)?;
        // The row tilts right, straight, left, straight.
        let k = into(b, m) / m.time;
        Some(Clip::Hold(match (k * 8.0) as u32 {
            1 | 2 => 0,
            5 | 6 => 2,
            _ => 1,
        }))
    }
}

// ---------------------------------------------------------------------------------------------
// Sevenfold
// ---------------------------------------------------------------------------------------------

/// `meter`: which of the three places the true one has (0 to 2, left to right).
struct Mirrors;
/// The three stand this far apart (further than a puppet glides: it is there at once).
pub const APART: f32 = 64.0;

/// Where the false ones stand, from the true one's feet.
pub fn images(b: &EnemyBrain) -> Option<[f32; 2]> {
    if b.def.own() != Own::Mirrors || !b.alive() || b.phase == 0 {
        return None;
    }
    let me = b.meter.min(2);
    let mut others = (0..3u8).filter(|i| *i != me);
    Some(std::array::from_fn(|_| {
        let i = others.next().unwrap_or(me);
        (f32::from(i) - f32::from(me)) * APART
    }))
}

impl Hooks for Mirrors {
    fn for_itself(&self) -> bool {
        true
    }
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        Some(false)
    }
    fn wake(&self, b: &mut EnemyBrain) {
        b.meter = 1;
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.r == 0 {
            // Folded shut: the three change places.
            b.r = 1;
            let me = b.meter.min(2);
            let h = mix((s.pos.x * 7.0) as i32 as u32 ^ (b.clock * 60.0) as u32);
            let first = (me + 1 + (h % 2) as u8) % 3;
            for to in [first, 3 - me - first] {
                let at = s.pos + V2::new((f32::from(to) - f32::from(me)) * APART, 0.0);
                if s.footing.is_none_or(|f| f.holds(at, b.size())) && homeward(b, s, at) {
                    b.meter = to;
                    return Drive {
                        snap: Some(at),
                        ..Drive::ground(0.0)
                    };
                }
            }
        }
        if b.t <= 0.0 {
            super::finish(b, s, m);
        }
        still(b, s)
    }
}

// ---------------------------------------------------------------------------------------------
// The Twice-Heard
// ---------------------------------------------------------------------------------------------

/// Its blows fall again as marked areas; `mini.due`: notes whose echo is still to be marked.
struct Echo;
/// So long after a blow it falls again.
pub const ECHO: f32 = 0.9;
const NOTE: &str = "echoheron_note";

/// The blow that falls in `r` falls there again after [`ECHO`] s: as many rings as fill it.
fn again(b: &mut EnemyBrain, r: Rect) {
    let kind = projectile_id(NOTE);
    let mid = r.pos + r.size * 0.5;
    for side in [-1.0, 1.0] {
        let at = V2::new(mid.x + side * r.size.x * 0.22, mid.y);
        fire(b, kind, at, V2::ZERO, ECHO);
    }
}

impl Hooks for Echo {
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        for d in &mut b.mini.due {
            d.0 -= s.dt;
        }
        let (now, later) = b.mini.due.iter().partition(|d| d.0 <= 0.0);
        let now: Vec<(f32, V2)> = now;
        b.mini.due = later;
        for (_, at) in now {
            fire(b, projectile_id(NOTE), at, V2::ZERO, ECHO);
        }
        None
    }
    fn begin(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.r = m.shots.max(1);
            b.t = 0.0;
        } else {
            again(b, b.front_box(m.hit, s.pos));
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 {
            if b.r == 0 {
                super::finish(b, s, m);
                return still(b, s);
            }
            b.r -= 1;
            b.t = m.gap;
            // One after another round them all, each heard a second time.
            if let Some(t) = foes.get(usize::from(b.r) % foes.len().max(1)) {
                let at = *t - V2::new(0.0, 14.0);
                fire(b, projectile_id(&m.proj), at, V2::ZERO, MARKED);
                b.mini.due.push((MARKED, at));
            }
        }
        still(b, s)
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 3))
    }
}

// ---------------------------------------------------------------------------------------------
// Clutchstone
// ---------------------------------------------------------------------------------------------

/// `meter`: blows its shell has taken. Stunned: it lies open.
struct Shell;
/// Blows that crack it.
pub const CRACK: u8 = 10;
const BARE: f32 = 6.0;
const SHELL_PCT: i32 = 35;

impl Hooks for Shell {
    fn on_hit(&self, b: &mut EnemyBrain, _knock: V2) {
        if b.mode == Mode::Stunned {
            return;
        }
        b.meter += 1;
        if b.meter >= CRACK {
            b.meter = 0;
            topple(b, BARE);
        }
    }
    fn damage_pct(&self, b: &EnemyBrain, _knock: V2) -> i32 {
        if b.mode == Mode::Stunned {
            100
        } else {
            SHELL_PCT
        }
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (b.mode == Mode::Stunned).then_some("bare")
    }
}

// ---------------------------------------------------------------------------------------------
// The Snuffer
// ---------------------------------------------------------------------------------------------

/// `meter`: tenths of a second of darkness left, and [`BLOW`] more for every blow landed in it.
/// `mini.a`: the darkness to the full, `mini.b`: until it steps up to someone again.
struct Dark;
const DARK: f32 = 5.0;
const BLOW: u8 = 64;
/// Blows that bring the lights back.
pub const RELIGHT: u8 = 3;
const REELS: f32 = 2.2;
/// It steps up to whoever is further off than this, and stands this far from them.
const FAR: f32 = 84.0;
const BESIDE: f32 = 50.0;
const STEP_EVERY: f32 = 1.8;

/// Seconds of darkness left (0: the lights burn).
pub fn dark_left(b: &EnemyBrain) -> f32 {
    if b.def.own() == Own::Dark && b.alive() && b.phase > 0 {
        f32::from(b.meter % BLOW) / 10.0
    } else {
        0.0
    }
}

/// Blows landed in this darkness.
pub fn dark_blows(b: &EnemyBrain) -> u8 {
    b.meter / BLOW
}

impl Hooks for Dark {
    fn for_itself(&self) -> bool {
        true
    }
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        Some(false)
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        let shown = dark_left(b);
        if shown <= 0.0 {
            return None;
        }
        // (Made again, the zone goes on from what is shown.)
        if b.mini.a <= 0.0 {
            b.mini.a = shown;
        }
        b.mini.a -= s.dt;
        b.mini.b -= s.dt;
        let left = (b.mini.a * 10.0).ceil().max(0.0) as u8;
        b.meter = if left == 0 {
            0
        } else {
            dark_blows(b) * BLOW + left
        };
        let t = nearest(s.pos, foes)?;
        if b.mode != Mode::Chase || b.mini.b > 0.0 || (t.x - s.pos.x).abs() < FAR || !s.on_floor {
            return None;
        }
        // Out of the dark beside them, on the side it came from if there is room; never onto another
        // floor, nor through a wall.
        let from = if s.pos.x < t.x { -1.0 } else { 1.0 };
        let y = floor_under(s, t)?;
        let at = [from, -from]
            .map(|d| V2::new(t.x + d * BESIDE, y))
            .into_iter()
            .find(|p| {
                s.footing.is_none_or(|f| f.holds(*p, b.size()))
                    && (p.x - b.home.x).abs() < super::params(b).leash
                    && homeward(b, s, *p)
            })?;
        b.mini.b = STEP_EVERY;
        b.cd = b.cd.max(0.35);
        b.face_toward(t.x, at.x);
        Some(Drive {
            snap: Some(at),
            ..Drive::ground(0.0)
        })
    }
    fn may(&self, b: &EnemyBrain, _s: &Sense, i: usize, _t: V2) -> bool {
        super::params(b).moves[i].pattern != Pattern::Own || dark_left(b) <= 0.0
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.mini.a = DARK;
            b.mini.b = 1.0;
            b.meter = (DARK * 10.0) as u8;
        }
    }
    fn on_hit(&self, b: &mut EnemyBrain, _knock: V2) {
        if dark_left(b) <= 0.0 {
            return;
        }
        if dark_blows(b) + 1 >= RELIGHT {
            b.meter = 0;
            b.mini.a = 0.0;
            topple(b, REELS);
        } else {
            b.meter += BLOW;
        }
    }
}
