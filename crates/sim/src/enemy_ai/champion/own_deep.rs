//! What only the mini-bosses of the Slackwater and the Plumbless have (docs/MINIBOSSES.md, "Only its own").
//! Which replicated field each of them uses for it stands at its own section.

use super::super::super::math::{Rect, V2};
use super::super::defs::{MoveDef, Own, Pattern};
use super::super::pose::Clip;
use super::super::{AttackId, Drive, EnemyBrain, Mode, Sense, projectile_id};
use super::own::Hooks;
use super::reach::{homeward, in_sight, level, runs_into};
use super::{Danger, Posture, finish, fire, floor_under, mark, nearest, still, topple};

pub(super) fn hooks(own: Own) -> Option<&'static dyn Hooks> {
    Some(match own {
        Own::Statues => &Statues,
        Own::Tide => &Tide,
        Own::Anchor => &Anchor,
        Own::Bubble => &Bubble,
        Own::Mortar => &Mortar,
        Own::Ceiling => &Ceiling,
        Own::Balance => &Balance,
        Own::Pendulum => &Pendulum,
        _ => return None,
    })
}

/// Its own move is live.
pub fn at_it(b: &EnemyBrain) -> bool {
    b.mode == Mode::Attack && b.n == AttackId::Own
}

fn winding(b: &EnemyBrain) -> bool {
    b.mode == Mode::Windup && b.n == AttackId::Own
}

fn move_def(b: &EnemyBrain, i: usize) -> &'static MoveDef {
    &super::params(b).moves[i]
}

fn stage(b: &mut EnemyBrain, r: u8, secs: f32) {
    b.r = r;
    b.t = secs;
}

// ---------------------------------------------------------------------------------------------
// The Salt Widow: statues of herself
// ---------------------------------------------------------------------------------------------

/// `meter`: which of the three stand (bits). `spot`: where, packed ([`pack`]). `aim`: the one she is
/// about to leave by. `r` 1: she has stepped out.
struct Statues;

const STATUES: usize = 3;
/// Closer together than this they would be one lump.
const APART: f32 = 40.0;

/// Three places round `home`, 16 bits each (2 px to the side, 8 px up and down), as two whole
/// numbers below 2^24, which a pair of floats carries exactly.
fn pack(home: V2, at: &[V2; STATUES]) -> V2 {
    let mut bits = 0u64;
    for (i, p) in at.iter().enumerate() {
        let x = ((p.x - home.x) / 2.0).round().clamp(-256.0, 255.0) + 256.0;
        let y = ((p.y - home.y) / 8.0).round().clamp(-64.0, 63.0) + 64.0;
        bits |= (x as u64 | (y as u64) << 9) << (16 * i);
    }
    V2::new((bits & 0xff_ffff) as f32, (bits >> 24) as f32)
}

fn unpack(home: V2, v: V2) -> [V2; STATUES] {
    let bits = v.x as u64 | (v.y as u64) << 24;
    std::array::from_fn(|i| {
        let w = bits >> (16 * i) & 0xffff;
        V2::new(
            home.x + ((w & 0x1ff) as f32 - 256.0) * 2.0,
            home.y + ((w >> 9) as f32 - 64.0) * 8.0,
        )
    })
}

/// The statues that stand, by slot.
pub fn statues(b: &EnemyBrain) -> [Option<V2>; STATUES] {
    let at = unpack(b.home, b.spot.unwrap_or(V2::ZERO));
    std::array::from_fn(|i| (b.def.own() == Own::Statues && b.meter & 1 << i != 0).then(|| at[i]))
}

fn set_statue(b: &mut EnemyBrain, i: usize, p: Option<V2>) {
    let mut at = unpack(b.home, b.spot.unwrap_or(pack(b.home, &[b.home; STATUES])));
    match p {
        Some(p) => {
            at[i] = p;
            b.meter |= 1 << i;
        }
        None => b.meter &= !(1 << i),
    }
    b.spot = Some(pack(b.home, &at));
}

/// One more, if there is a place for it here.
fn leave_statue(b: &mut EnemyBrain, p: V2) {
    let all = statues(b);
    let crowded = all.iter().flatten().any(|q| (*q - p).length() < APART);
    if let Some(i) = all.iter().position(Option::is_none)
        && !crowded
    {
        set_statue(b, i, Some(p));
    }
}

/// The one closest to `t` that isn't where she stands.
fn way_out(b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
    let away: Vec<V2> = statues(b)
        .into_iter()
        .flatten()
        .filter(|p| (*p - s.pos).length() >= APART)
        .collect();
    nearest(t, &away)
}

impl Hooks for Statues {
    fn for_itself(&self) -> bool {
        true
    }
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        Some(false)
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        // Two stand there as soon as she has risen: she was never alone.
        if b.mode == Mode::Intro && b.meter == 0 {
            for dx in [-88.0, 88.0] {
                let p = V2::new(s.pos.x + dx, s.pos.y - 40.0);
                let y = floor_under(s, p)
                    .map_or(s.pos.y, |y| if s.footing.is_some() { y } else { s.pos.y });
                let p = V2::new(p.x, y);
                if s.footing.is_none_or(|f| f.holds(p, b.size())) && homeward(b, s, p) {
                    leave_statue(b, p);
                }
            }
        }
        None
    }
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, t: V2) -> bool {
        move_def(b, i).pattern != Pattern::Own || way_out(b, s, t).is_some()
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        (super::current(b)?.pattern == Pattern::Own)
            .then(|| way_out(b, s, t))
            .flatten()
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        if b.r == 0 {
            stage(b, 1, m.time);
            let gone = statues(b).iter().position(|p| *p == Some(b.aim));
            if let Some(i) = gone {
                set_statue(b, i, None);
            }
            leave_statue(b, s.pos);
            if let Some(t) = nearest(b.aim, foes) {
                b.face_toward(t.x, b.aim.x);
            }
            return Drive {
                snap: Some(b.aim),
                ..Drive::ground(0.0)
            };
        }
        b.t -= s.dt;
        if b.t <= 0.0 {
            finish(b, s, m);
        }
        still(b, s)
    }
    fn finish(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef) {
        if m.pattern != Pattern::Own && s.on_floor {
            leave_statue(b, s.pos);
        }
    }
    fn strike(&self, b: &EnemyBrain, _feet: V2, m: &MoveDef) -> Option<Rect> {
        (b.r == 1).then(|| b.front_box(m.hit, b.aim))
    }
    fn danger(&self, b: &EnemyBrain, _feet: V2, m: &MoveDef) -> Vec<Danger> {
        if winding(b) || b.r == 0 {
            vec![Danger::Box(b.front_box(m.hit, b.aim))]
        } else {
            Vec::new()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sluicejaw: the tide
// ---------------------------------------------------------------------------------------------

/// `meter`: the water round it, 0 low .. 100 high. (`mini.a`: its own tide's clock, without a basin.)
struct Tide;

const LOW: u8 = 50;
/// Its own tide: a full turn, and the shares of it after which it rises, stands high, ebbs.
const TURN: f32 = 18.0;
const RISE_AT: f32 = 0.4;
const HIGH_AT: f32 = 0.55;
const EBB_AT: f32 = 0.9;

fn own_tide(clock: f32) -> f32 {
    let u = (clock / TURN).fract();
    if u < RISE_AT {
        0.0
    } else if u < HIGH_AT {
        (u - RISE_AT) / (HIGH_AT - RISE_AT)
    } else if u < EBB_AT {
        1.0
    } else {
        (1.0 - u) / (1.0 - EBB_AT)
    }
}

/// How high the water round it stands (0..1), for what is drawn.
pub fn tide(b: &EnemyBrain) -> f32 {
    f32::from(b.meter) / 100.0
}

/// Its gates are open: stranded at low water, or riding out.
pub fn gates_open(b: &EnemyBrain) -> bool {
    b.meter < LOW || at_it(b)
}

impl Hooks for Tide {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        Some(runs_into(b, s, at))
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        let k = s.water.unwrap_or_else(|| {
            // (Made again, the zone goes on from the middle of the flood it finds.)
            if b.mini.a == 0.0 && b.meter >= LOW {
                b.mini.a = HIGH_AT * TURN;
            }
            b.mini.a += s.dt;
            own_tide(b.mini.a)
        });
        b.meter = (k.clamp(0.0, 1.0) * 100.0).round() as u8;
        None
    }
    fn speed_mul(&self, b: &EnemyBrain) -> f32 {
        0.4 + 1.6 * tide(b)
    }
    fn windup_mul(&self, b: &EnemyBrain) -> f32 {
        if b.meter < LOW { 1.2 } else { 0.86 }
    }
    fn open(&self, b: &EnemyBrain) -> bool {
        gates_open(b)
    }
    fn damage_pct(&self, b: &EnemyBrain, _knock: V2) -> i32 {
        if b.phase == 0 {
            100
        } else if gates_open(b) {
            // (Being open is worth 1.3 by itself: 150 % in all.)
            115
        } else if matches!(b.mode, Mode::Recover | Mode::Stunned) {
            100
        } else {
            60
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 || b.blocked_ahead(s) {
            finish(b, s, m);
            return still(b, s);
        }
        Drive::ground(f32::from(b.facing) * m.speed)
    }
    fn body_hurts(&self, _b: &EnemyBrain) -> bool {
        true
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        ride(b, feet, m, 6.0)
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then_some(Clip::Loop(0, 2))
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (b.meter < LOW && matches!(b.mode, Mode::Chase | Mode::Idle)).then_some("bare")
    }
}

/// The stretch of floor a rush along it covers, while it winds up.
fn ride(b: &EnemyBrain, feet: V2, m: &MoveDef, up: f32) -> Vec<Danger> {
    if b.mode != Mode::Windup {
        return Vec::new();
    }
    let y = feet.y - up;
    let to = feet.x + f32::from(b.facing) * m.speed * m.time;
    vec![Danger::Line(V2::new(feet.x, y), V2::new(to, y))]
}

// ---------------------------------------------------------------------------------------------
// The Figurehead: anchor and chain
// ---------------------------------------------------------------------------------------------

/// `aim`: where the anchor bites. `r`: 0 it flies, 1 it is stuck and the chain goes taut, 2 she hauls
/// herself along it (`t`: what is left of each). The anchor itself is a shot of hers, so that anyone
/// can strike it; that reaches her brain through [`Hooks::struck`].
struct Anchor;

pub const ANCHOR: &str = "figurehead_anchor";
const TAUT: f32 = 0.5;
const HAUL: f32 = 300.0;
const HAUL_BOX: [f32; 4] = [-22.0, -30.0, 44.0, 30.0];
/// On her face.
const TRIPPED: f32 = 2.4;

fn throw_secs(b: &EnemyBrain, feet: V2, speed: f32) -> f32 {
    (b.aim - b.muzzle(feet)).length() / speed.max(100.0)
}

/// Where the thrown anchor is.
pub fn anchor(b: &EnemyBrain, feet: V2) -> Option<V2> {
    if b.def.own() != Own::Anchor || !at_it(b) {
        return None;
    }
    let bite = b.aim - V2::new(0.0, 6.0);
    if b.r > 0 {
        return Some(bite);
    }
    let speed = super::current(b)?.speed;
    let left = (b.t / throw_secs(b, feet, speed).max(0.01)).clamp(0.0, 1.0);
    Some(bite + (b.muzzle(feet) - bite) * left)
}

impl Hooks for Anchor {
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, t: V2) -> bool {
        move_def(b, i).pattern != Pattern::Own
            || floor_under(s, t).is_some_and(|y| {
                (y - s.pos.y).abs() < 40.0
                    && s.sees(
                        s.pos - V2::new(0.0, 27.0),
                        V2::new(t.x, y.min(s.pos.y) - 10.0),
                    )
            })
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        (super::current(b)?.pattern == Pattern::Own)
            .then(|| V2::new(t.x, floor_under(s, t).unwrap_or(t.y)))
    }
    fn begin(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            stage(b, 0, throw_secs(b, s.pos, m.speed));
            let from = b.muzzle(s.pos);
            let v = (b.aim - V2::new(0.0, 6.0) - from).normalized() * m.speed;
            fire(b, projectile_id(&m.proj), from, v, 0.0);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.r == 2 {
            let dx = b.aim.x - s.pos.x;
            if b.t <= 0.0 || dx * f32::from(b.facing) < 10.0 || b.blocked_ahead(s) {
                finish(b, s, m);
                return still(b, s);
            }
            return Drive::ground(f32::from(b.facing) * HAUL);
        }
        if b.t <= 0.0 {
            if b.r == 0 {
                stage(b, 1, TAUT);
                let at = b.aim - V2::new(0.0, 6.0);
                fire(b, projectile_id(&m.proj), at, V2::ZERO, 0.0);
            } else {
                b.face_toward(b.aim.x, s.pos.x);
                stage(b, 2, (b.aim.x - s.pos.x).abs() / HAUL + 0.4);
            }
        }
        still(b, s)
    }
    fn struck(&self, b: &mut EnemyBrain, key: &str) {
        if key == ANCHOR && at_it(b) {
            topple(b, TRIPPED);
        }
    }
    fn strike(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Option<Rect> {
        (b.r == 2).then(|| b.front_box(HAUL_BOX, feet))
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if b.r == 2 && at_it(b) {
            return Vec::new();
        }
        let up = V2::new(0.0, 6.0);
        vec![Danger::Spot(b.aim), Danger::Line(feet - up, b.aim - up)]
    }
}

// ---------------------------------------------------------------------------------------------
// Diver Nought: bubbles
// ---------------------------------------------------------------------------------------------

/// `r`: bubbles left to let go, `t`: until the next. What a bubble does to whoever it touches is up to
/// their own client (`nodes/game/minis/deep.rs`).
struct Bubble;

pub const BUBBLE: &str = "divernought_bubble";
/// Where they leave the helmet (px from the feet).
const HELMET: [f32; 2] = [26.0, -39.0];

impl Hooks for Bubble {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        Some(in_sight(b, s, HELMET, at))
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            let n = u32::from(m.shots.max(1)) + b.players.min(4) / 2;
            stage(b, n as u8, 0.0);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 {
            if b.r == 0 {
                finish(b, s, m);
                return still(b, s);
            }
            b.r -= 1;
            b.t = m.gap;
            let i = usize::from(b.r);
            if let Some(t) = foes.get(i % foes.len().max(1)) {
                let from = s.pos + V2::new(HELMET[0] * f32::from(b.facing), HELMET[1]);
                let d = *t - V2::new(0.0, 14.0) - from;
                // One straight at them, the others a little over it.
                let up = [0.0, 0.3, 0.6][i % 3] * -d.x.signum();
                let a = d.y.atan2(d.x) + up;
                let v = V2::new(a.cos(), a.sin()) * m.speed;
                fire(b, projectile_id(&m.proj), from, v, 0.0);
            }
        }
        still(b, s)
    }
    fn danger(&self, _b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Vec<Danger> {
        Vec::new()
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then_some(Clip::Loop(0, 3))
    }
}

// ---------------------------------------------------------------------------------------------
// The Stairwright: mortar
// ---------------------------------------------------------------------------------------------

/// The weight is up to the client of whoever it hits (`nodes/game/minis/deep.rs`); here only: after the
/// trowel come the steps.
struct Mortar;

impl Hooks for Mortar {
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef) {
        let steps = |m: &MoveDef| m.pattern == Pattern::Downpour;
        if m.pattern == Pattern::Own
            && let Some(i) = super::params(b).moves.iter().position(steps)
        {
            b.w = i as u8;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The Upstairs Neighbour: the ceiling
// ---------------------------------------------------------------------------------------------

/// `r`: 0 it falls up, 1-3 it stamps about overhead, 4 it stands over the spot it will come down on
/// (`aim`), 5 it falls down. `t`: what is left of each.
struct Ceiling;

/// A ceiling higher than this over the floor is none it can reach (9 tiles: a jump and an up-slash
/// still reach it there).
const REACH_UP: f32 = 144.0;
/// Room it needs under it when it hangs there.
const ROOM: f32 = 40.0;
const STAMP: f32 = 0.95;
const STAMPS: u8 = 3;
const ABOVE: f32 = 0.8;
const DROP_BOX: [f32; 4] = [-18.0, -36.0, 36.0, 38.0];
const KNOCKED_DOWN: f32 = 2.6;

/// The underside of the rock over a body `size` at `feet`. Without knowledge of the terrain: a room of
/// seven tiles.
fn ceiling(b: &EnemyBrain, s: &Sense, x: f32) -> Option<f32> {
    let size = b.size();
    let Some(f) = &s.footing else {
        return Some(b.home.y - 112.0);
    };
    let over = |x: f32| {
        f.solids
            .iter()
            .filter(|r| x >= r.pos.x && x < r.pos.x + r.size.x)
            .map(|r| r.pos.y + r.size.y)
            .filter(|y| *y <= s.pos.y - size.y + 6.0)
            .max_by(f32::total_cmp)
    };
    let half = size.x * 0.5 - 1.0;
    let ys = [over(x - half)?, over(x)?, over(x + half)?];
    // (Level over its whole width, or it can't stand there.)
    (ys[0] == ys[1] && ys[1] == ys[2]).then_some(ys[1])
}

/// Up there (head down).
pub fn overhead(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Ceiling && at_it(b) && (1..=4).contains(&b.r)
}

/// Walks along the ceiling towards `x`.
fn along(b: &mut EnemyBrain, s: &Sense, x: f32, speed: f32) -> Drive {
    let dx = x - s.pos.x;
    let top = s.pos.y - b.size().y;
    let here = ceiling(b, s, s.pos.x);
    let next = ceiling(b, s, s.pos.x + dx.signum() * 6.0);
    let near = here.is_none_or(|c| top <= c + 2.0);
    // (Never over a gap or another floor: down there it has to get home again.)
    let below = floor_under(s, V2::new(s.pos.x + dx.signum() * 6.0, s.pos.y));
    let safe = s.footing.is_none()
        || below.is_some_and(|y| homeward(b, s, V2::new(s.pos.x + dx.signum() * 6.0, y)));
    // (Pressed against it, so that a ledge in the rock can't leave it hanging in the air.)
    let vy = if near { 0.0 } else { -90.0 };
    if dx.abs() < 4.0 || next != here || !safe {
        return Drive::fly(V2::new(0.0, vy));
    }
    b.face_toward(x, s.pos.x);
    Drive::fly(V2::new((dx * 6.0).clamp(-speed, speed), vy))
}

impl Hooks for Ceiling {
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, _t: V2) -> bool {
        move_def(b, i).pattern != Pattern::Own
            || ceiling(b, s, s.pos.x)
                .is_some_and(|c| (b.size().y + ROOM..=REACH_UP).contains(&(s.pos.y - c)))
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            stage(b, 0, 1.0);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        b.t -= s.dt;
        let foe = nearest(V2::new(s.pos.x, s.pos.y + REACH_UP), foes);
        match b.r {
            0 => {
                let up = ceiling(b, s, s.pos.x).is_some_and(|c| s.pos.y - b.size().y <= c + 6.0);
                if up || s.on_ceiling {
                    stage(b, 1, STAMP);
                } else if b.t <= 0.0 {
                    b.aim = V2::new(s.pos.x, b.home.y);
                    stage(b, 5, 1.2);
                }
                Drive::fly(V2::new(0.0, -300.0))
            }
            1..=STAMPS => {
                if b.t <= 0.0 {
                    if let Some(t) = foe {
                        // Down it comes, on them and to one side, the other side next time.
                        let side = if b.r == 2 { -1.0 } else { 1.0 };
                        for dx in [0.0, side * 44.0] {
                            mark(
                                b,
                                s,
                                "upstairs_plaster",
                                t + V2::new(dx, 0.0),
                                super::MARKED,
                            );
                        }
                    }
                    let r = b.r + 1;
                    stage(b, r, if r > STAMPS { ABOVE } else { STAMP });
                    if r > STAMPS {
                        // Beside them, where the way down is free.
                        let t = foe.unwrap_or(b.home);
                        let side = if s.pos.x < t.x { -24.0 } else { 24.0 };
                        let here = ceiling(b, s, s.pos.x);
                        let x = [t.x + side, t.x, s.pos.x]
                            .into_iter()
                            .find(|x| ceiling(b, s, *x) == here)
                            .unwrap_or(s.pos.x);
                        let y = floor_under(s, V2::new(x, t.y)).unwrap_or(t.y);
                        b.aim = V2::new(x, y);
                    }
                }
                let x = foe.map_or(s.pos.x, |t| t.x);
                along(b, s, x, b.def.chase_speed * 1.8)
            }
            4 => {
                if b.t <= 0.0 {
                    // (It falls where it stands, should it not have got there.)
                    b.aim.x = s.pos.x;
                    stage(b, 5, 1.2);
                }
                along(b, s, b.aim.x, 220.0)
            }
            _ => {
                if s.on_floor || b.t <= 0.0 {
                    finish(b, s, m);
                    return Drive::ground(0.0);
                }
                Drive::fly(V2::new(0.0, 380.0))
            }
        }
    }
    /// (Damage over time and thorns come from nowhere: they knock nobody down.)
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if knock != V2::ZERO && at_it(b) && b.r <= 4 {
            topple(b, KNOCKED_DOWN);
        }
    }
    fn strike(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Option<Rect> {
        (b.r == 5).then(|| b.front_box(DROP_BOX, feet))
    }
    fn danger(&self, b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if at_it(b) && b.r >= 4 {
            vec![Danger::Spot(b.aim)]
        } else {
            Vec::new()
        }
    }
    fn posture(&self, b: &EnemyBrain) -> Posture {
        Posture {
            turned: overhead(b),
            ..Posture::default()
        }
    }
    fn row(&self, b: &EnemyBrain, moving: bool) -> Option<&'static str> {
        if !at_it(b) {
            return None;
        }
        Some(match b.r {
            // A slipper raised, then down it comes.
            1..=STAMPS if b.t < 0.35 => "b_windup",
            1..=STAMPS if moving => "walk",
            1..=STAMPS => "idle",
            5 => "c",
            _ => "c_windup",
        })
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then_some(match b.r {
            5 => Clip::Hold(0),
            // (Crouched as its wind-up left it, until it lets go of the floor.)
            0 | 6.. => Clip::Hold(2),
            _ => Clip::Row,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// The Linewalker: balance
// ---------------------------------------------------------------------------------------------

/// `meter`: how far it leans, as a signed number (blows from the left less those from the right).
struct Balance;

const TIPS_AT: i8 = 5;
const DOWN: f32 = 3.5;
/// From here on it fights for its balance (row `lean`).
const SWAYS: i8 = 3;
const POLE_BOX: [f32; 4] = [-46.0, -28.0, 92.0, 20.0];

/// How far it leans, to the right.
pub fn lean(b: &EnemyBrain) -> i8 {
    if b.def.own() == Own::Balance {
        b.meter as i8
    } else {
        0
    }
}

fn sways(b: &EnemyBrain) -> bool {
    lean(b).abs() >= SWAYS && matches!(b.mode, Mode::Chase | Mode::Idle)
}

impl Hooks for Balance {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        Some(level(b, s, POLE_BOX, at) && runs_into(b, s, at))
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        // (What comes from straight above or below tips nobody.)
        if matches!(b.mode, Mode::Intro | Mode::Stunned) || knock.x.abs() <= knock.y.abs() {
            return;
        }
        let l = lean(b) + knock.x.signum() as i8;
        b.meter = l as u8;
        if l.abs() >= TIPS_AT {
            topple(b, DOWN);
        }
    }
    fn recovered(&self, b: &mut EnemyBrain, _s: &Sense) {
        if lean(b).abs() >= TIPS_AT {
            b.meter = 0;
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 || b.blocked_ahead(s) {
            finish(b, s, m);
            return still(b, s);
        }
        Drive::ground(f32::from(b.facing) * m.speed)
    }
    /// The whirling pole, at knee height.
    fn strike(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Option<Rect> {
        Some(b.front_box(POLE_BOX, feet))
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        ride(b, feet, m, 16.0)
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then_some(Clip::Loop(0, 3))
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        sways(b).then_some("lean")
    }
    fn posture(&self, b: &EnemyBrain) -> Posture {
        let l = lean(b);
        if b.mode == Mode::Stunned {
            return Posture::default();
        }
        if sways(b) {
            // (Drawn leaning the way it faces.)
            return Posture {
                side: l.signum(),
                tilt: f32::from(l - l.signum() * SWAYS) * 0.08,
                ..Posture::default()
            };
        }
        Posture {
            tilt: f32::from(l) * 0.06,
            ..Posture::default()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Deadweight: the pendulum
// ---------------------------------------------------------------------------------------------

/// `aim`: the lowest point of the swing, `spot`: what it swings from, `meter`: how far to each side,
/// `facing`: the way this pass goes, `r`: 0 it is hoisted to the end it starts from, 1-3 the pass, `t`:
/// what is left of it.
struct Pendulum;

const PASSES: u8 = 3;
const PASS: f32 = 1.2;
/// Of each pass; the rest it hangs still at the end.
const SWING: f32 = 0.95;
const HOIST: f32 = 0.5;
/// Its line is at least this long, however low the ceiling (it goes on into the rock).
const LINE: f32 = 170.0;
const WIDEST: i32 = 120;
const NARROWEST: i32 = 48;
/// Over the floor at its lowest.
const CLEAR: f32 = 3.0;
const WEIGHT_BOX: [f32; 4] = [-18.0, -36.0, 36.0, 34.0];

/// Its feet at `x` px beside the middle of the swing.
fn on_arc(b: &EnemyBrain, x: f32) -> V2 {
    let pivot = b.spot.unwrap_or(b.aim - V2::new(0.0, LINE));
    arc_at(pivot, b.aim, x)
}

pub(super) fn arc_at(pivot: V2, low: V2, x: f32) -> V2 {
    let l = low.y - CLEAR - pivot.y;
    V2::new(low.x + x, pivot.y + (l * l - x * x).max(0.0).sqrt())
}

/// How far through the swing of this pass it is, 0..1.
fn swung(b: &EnemyBrain) -> f32 {
    ((PASS - b.t) / SWING).clamp(0.0, 1.0)
}

/// Swinging fast enough to hurt; else it hangs still at an end.
fn swinging(b: &EnemyBrain) -> bool {
    at_it(b) && b.r >= 1 && (0.1..0.9).contains(&swung(b))
}

/// What it hangs from while it swings.
pub fn pivot(b: &EnemyBrain) -> Option<V2> {
    (b.def.own() == Own::Pendulum && at_it(b))
        .then_some(b.spot)
        .flatten()
}

/// Where a swing at `t` would hang from and how wide it can be.
fn room(b: &EnemyBrain, s: &Sense, t: V2) -> Option<(V2, V2, i32)> {
    let low = V2::new(t.x, floor_under(s, t)?);
    let top = s.footing.as_ref().and_then(|f| {
        f.solids
            .iter()
            .filter(|r| t.x >= r.pos.x && t.x < r.pos.x + r.size.x)
            .map(|r| r.pos.y + r.size.y)
            .filter(|y| *y < low.y - b.size().y)
            .max_by(f32::total_cmp)
    });
    let pivot = V2::new(t.x, top.unwrap_or(f32::MAX).min(low.y - LINE));
    let body = b.size() + V2::new(4.0, 0.0);
    // (Its whole body, all along the arc: a step in the floor is in the way of it too.)
    let free = |a: i32| {
        s.footing.is_none_or(|f| {
            (-a / 8..=a / 8).all(|i| f.fits(arc_at(pivot, low, (i * 8) as f32), body))
        })
    };
    let wide = (NARROWEST / 8..=WIDEST / 8)
        .rev()
        .map(|a| a * 8)
        .find(|a| free(*a))?;
    // It has to get up there, and home again.
    let end = if s.pos.x <= low.x { -wide } else { wide };
    let end = arc_at(pivot, low, end as f32);
    let hoisted = s.footing.is_none_or(|f| f.flies(s.pos, end, b.size()));
    (hoisted && homeward(b, s, end)).then_some((low, pivot, wide))
}

impl Hooks for Pendulum {
    /// Low enough for its burst to meet who stands beside it.
    fn hover(&self, _b: &EnemyBrain) -> Option<f32> {
        Some(60.0)
    }
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, t: V2) -> bool {
        move_def(b, i).pattern != Pattern::Own || room(b, s, t).is_some()
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        (super::current(b)?.pattern == Pattern::Own)
            .then(|| room(b, s, t).map(|(low, ..)| low))
            .flatten()
    }
    fn windup(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) {
        if winding(b) {
            let (pivot, wide) =
                room(b, s, b.aim).map_or((b.aim - V2::new(0.0, LINE), NARROWEST), |r| (r.1, r.2));
            b.spot = Some(pivot);
            b.meter = wide as u8;
            // It starts from the end it is closer to.
            b.facing = if s.pos.x <= b.aim.x { 1 } else { -1 };
        }
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            stage(b, 0, HOIST);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 {
            if b.r == PASSES {
                finish(b, s, m);
                return still(b, s);
            }
            if b.r > 0 {
                b.facing = -b.facing;
            }
            let r = b.r + 1;
            stage(b, r, PASS);
        }
        let far = f32::from(b.meter) * f32::from(b.facing);
        let u = if b.r == 0 { 0.0 } else { swung(b) };
        let to = on_arc(b, -far * (u * std::f32::consts::PI).cos());
        let v = (to - s.pos) * (1.0 / s.dt.max(0.001));
        let most = if b.r == 0 { 460.0 } else { 600.0 };
        Drive::fly(v.normalized() * v.length().min(most))
    }
    fn open(&self, b: &EnemyBrain) -> bool {
        at_it(b) && b.r >= 1 && !swinging(b)
    }
    fn strike(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Option<Rect> {
        swinging(b).then(|| b.front_box(WEIGHT_BOX, feet))
    }
    /// The way it will swing, until it does.
    fn danger(&self, b: &EnemyBrain, _feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if !winding(b) && b.r > 0 {
            return Vec::new();
        }
        let far = f32::from(b.meter);
        let at = |k: f32| on_arc(b, far * k) - V2::new(0.0, 14.0);
        [(-1.0, -0.5), (-0.5, 0.0), (0.0, 0.5), (0.5, 1.0)]
            .map(|(p, q)| Danger::Line(at(p), at(q)))
            .to_vec()
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        at_it(b).then(|| {
            if swinging(b) {
                Clip::Loop(1, 2)
            } else {
                Clip::Hold(3)
            }
        })
    }
}
