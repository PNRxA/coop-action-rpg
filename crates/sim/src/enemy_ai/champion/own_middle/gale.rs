//! Galewell: the Kite-Abbot, the Weathercock, Cantor Nine, the Last Standard, the Held Breath,
//! Saint Nobody.

use super::super::super::super::math::{V2, between};
use super::super::super::defs::{MoveDef, Own, Pattern, mix};
use super::super::super::pose::Clip;
use super::super::super::{AttackId, Drive, EnemyBrain, Mode, Sense, projectile_id};
use super::super::own::Hooks;
use super::super::reach::in_sight;
use super::super::{self as champion, Danger};

fn own_move(b: &EnemyBrain) -> bool {
    champion::current(b).is_some_and(|m| m.pattern == Pattern::Own)
}

/// The Kite-Abbot, on its string.
pub(super) struct Tether;

/// How long the string is (px).
pub const STRING: f32 = 170.0;
/// Between its moves it keeps this far inside.
const SLACK: f32 = 24.0;
/// Tangled for this long, the first moment of it jerked back.
const TANGLED: f32 = 3.0;
const JERK: f32 = 0.25;
/// What hangs from it below its feet.
const TAIL: f32 = 17.0;
/// Its feet at the bottom of a sweep are this far over the floor: low enough to hit, and to jump.
const SWEEP_LOW: f32 = 5.0;
const SWEEP_HIGH: f32 = 80.0;
const SWEEP_HALF: f32 = 120.0;

/// It hovers this far beside whom it goes for.
const SIDE: f32 = 56.0;

/// The peg it sleeps on, over its head as it hangs there.
pub fn peg(b: &EnemyBrain) -> V2 {
    b.home - V2::new(0.0, 38.0)
}

/// Where a sweep through `aim` has its feet at `x`.
fn sweep_y(aim: V2, x: f32) -> f32 {
    let k = ((x - aim.x) / SWEEP_HALF).clamp(-1.0, 1.0);
    aim.y - SWEEP_LOW - SWEEP_HIGH * k * k
}

impl Hooks for Tether {
    /// Beyond its string a dive only tangles it: it is tempted to that while its slips get there too.
    fn may(&self, b: &EnemyBrain, s: &Sense, i: usize, t: V2) -> bool {
        let moves = &champion::params(b).moves;
        let floor = champion::floor_under(s, t).unwrap_or(t.y);
        let to = V2::new(t.x, floor - TAIL) - peg(b);
        to.length() <= STRING
            || moves[i].pattern == Pattern::Barrage
            || (t.x - s.pos.x).abs() >= 40.0 && in_sight(b, s, b.def.ai.muzzle, t)
    }
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        let low = V2::new(at.x, at.y - SWEEP_LOW);
        let near = (at.y - s.pos.y).abs() <= champion::SHOT_Y;
        Some(near && s.footing.is_none_or(|f| f.flies(s.pos, low, b.size())))
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        let from = s.pos - peg(b);
        match b.mode {
            Mode::Chase => {
                let t = champion::nearest(s.pos, foes)?;
                b.face_toward(t.x, s.pos.x);
                if b.cd <= 0.0 && champion::choose(b, s, foes).is_some() {
                    return None;
                }
                let floor = champion::floor_under(s, t).unwrap_or(t.y);
                // (On their far side, if the string lets it: so its sweeps come home.)
                let side = if t.x >= b.home.x { SIDE } else { -SIDE };
                let to = V2::new(t.x + side, floor - 74.0) - peg(b);
                let to = to * ((STRING - SLACK) / to.length().max(1.0)).min(1.0);
                // (Behind rock it waits by its peg.)
                champion::fly_to(b, s, peg(b) + to)
                    .or_else(|| champion::go_home(b, s))
                    .or_else(|| Some(champion::still(b, s)))
            }
            // Before a sweep it draws back.
            Mode::Windup if own_move(b) && b.t > s.dt => {
                b.t -= s.dt;
                let back = V2::new(-f32::from(b.facing) * 90.0, -20.0);
                let next = from + back * s.dt;
                Some(if next.length() < STRING - 8.0 {
                    Drive::fly(back)
                } else {
                    Drive::hold()
                })
            }
            // Past the end: the string snaps taut.
            Mode::Attack if from.length() > STRING => {
                champion::topple(b, TANGLED);
                Some(Drive::fly(from.normalized() * -260.0))
            }
            Mode::Stunned if b.t > TANGLED - JERK => {
                b.t -= s.dt;
                Some(Drive::fly(from.normalized() * -260.0))
            }
            // Spent: in reach, its tail just over the floor.
            Mode::Recover | Mode::Stunned if b.t > s.dt => {
                b.t -= s.dt;
                let floor = match &s.footing {
                    Some(f) => f.floor_below(s.pos - V2::new(0.0, 1.0), 300.0),
                    None => champion::nearest(s.pos, foes).map(|t| t.y),
                }
                .unwrap_or(s.pos.y + TAIL);
                let vy = ((floor - TAIL - s.pos.y) * 7.0).clamp(-150.0, 150.0);
                Some(Drive::fly(V2::new(0.0, vy)))
            }
            _ => None,
        }
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        (b.k == 2).then(|| V2::new(t.x, champion::floor_under(s, t).unwrap_or(t.y)))
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        let vx = f32::from(b.facing) * m.speed;
        let past = (s.pos.x - b.aim.x) * f32::from(b.facing) > SWEEP_HALF;
        if b.t <= 0.0 || past || s.wall != 0 && s.wall == b.facing {
            champion::finish(b, s, m);
            return Drive::hold();
        }
        let y = sweep_y(b.aim, s.pos.x + vx * s.dt);
        let vy = ((y - s.pos.y) / s.dt.max(0.001)).clamp(-330.0, 330.0);
        Drive::fly(V2::new(vx, vy))
    }
    fn body_hurts(&self, _b: &EnemyBrain) -> bool {
        true
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if b.mode != Mode::Windup {
            return Vec::new();
        }
        let dir = f32::from(b.facing);
        let at = |k: f32| {
            let x = b.aim.x + dir * SWEEP_HALF * k;
            V2::new(x, sweep_y(b.aim, x) - 6.0)
        };
        vec![
            Danger::Line(feet, at(-0.3)),
            Danger::Line(at(-0.3), at(0.3)),
            Danger::Line(at(0.3), at(0.7)),
            Danger::Line(at(0.7), at(1.0)),
        ]
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 2))
    }
}

/// The Weathercock. `meter`: bit 7 set: the wind blows to the right; the rest: tenths of a second
/// until it turns. `mini.a` (simulation): the part of a tenth.
pub(super) struct Vane;

/// The wind turns this often (tenths of a second).
const WIND_TENTHS: u8 = 50;
const RIGHT: u8 = 0x80;
/// Percent of a blow against the wind-side plumage.
const PLUMAGE_PCT: i32 = 15;

/// The Weathercock's wind: which way it blows (1 right, -1 left) and how long until it turns (s).
pub fn wind(b: &EnemyBrain) -> Option<(f32, f32)> {
    (b.def.own() == Own::Vane && champion::engaged(b)).then(|| {
        let dir = if b.meter & RIGHT != 0 { 1.0 } else { -1.0 };
        (dir, f32::from(b.meter & !RIGHT) / 10.0)
    })
}

impl Hooks for Vane {
    fn wake(&self, b: &mut EnemyBrain) {
        // (It starts with its back to the wind, so the first blow shows what it is about.)
        b.meter = WIND_TENTHS | if b.facing > 0 { 0 } else { RIGHT };
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        b.mini.a += s.dt;
        while b.mini.a >= 0.1 {
            b.mini.a -= 0.1;
            b.meter = match b.meter & !RIGHT {
                0 | 1 => (b.meter & RIGHT ^ RIGHT) | WIND_TENTHS,
                left => b.meter & RIGHT | (left - 1),
            };
        }
        None
    }
    fn damage_pct(&self, b: &EnemyBrain, knock: V2) -> i32 {
        // A blow from the side the wind comes from pushes the way the wind blows.
        let side = knock.x.abs() > knock.y.abs();
        match wind(b) {
            Some((dir, _)) if side && knock.x * dir > 0.0 => PLUMAGE_PCT,
            _ => 100,
        }
    }
}

/// Cantor Nine. `r`: notes of the phrase still to be sung; where and in which order they fall
/// follows from `aim`.
pub(super) struct Sequence;

/// The spots lie this far from each other (their middles).
const NOTE_STEP: f32 = 52.0;
/// The middle of a note is this high over the floor.
const NOTE_UP: f32 = 18.0;
/// The three orders of a phrase's spots that make one walk (never the same way twice in a row).
const PHRASES: [[f32; 3]; 4] = [
    [0.0, 1.0, -1.0],
    [0.0, -1.0, 1.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
];

/// Where the `i`-th note of the phrase falls.
fn note(b: &EnemyBrain, i: u8) -> V2 {
    let h = mix(b.aim.x.to_bits()) as usize;
    let k = PHRASES[h % PHRASES.len()][usize::from(i) % 3];
    V2::new(b.aim.x + k * NOTE_STEP, b.aim.y)
}

impl Hooks for Sequence {
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.r = m.shots;
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let before = champion::into(b, m);
        b.t -= s.dt;
        let sung = m.shots.saturating_sub(b.r);
        if b.r > 0 && before >= f32::from(sung) * m.gap {
            b.r -= 1;
            let at = note(b, sung);
            let y = champion::floor_under(s, at).unwrap_or(at.y);
            // They burst in the order they lit, the last as the phrase ends.
            let delay = m.time - f32::from(m.shots.saturating_sub(1)) * m.gap;
            let at = V2::new(at.x, y - NOTE_UP);
            champion::fire(b, projectile_id(&m.proj), at, V2::ZERO, delay);
        }
        if b.t <= 0.0 {
            champion::finish(b, s, m);
        }
        champion::still(b, s)
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 2))
    }
}

/// The Last Standard. `spot`: the foot of its planted banner; `meter`: bit 7: it stands by it, the
/// rest: blows it took there.
pub(super) struct Banner;

/// By its banner: this close (px).
pub const WARD: f32 = 80.0;
const NEAR: u8 = 0x80;
const WARD_PCT: i32 = 30;
/// This many blows by the banner make it take it up again.
const WARD_HITS: u8 = 8;
/// ... and it doesn't plant it again for so long.
const TAKEN_UP: f32 = 8.0;
/// Where the drawn banner stands, from its feet.
const PLANT_AT: f32 = 21.0;
/// On the second half of the move its hands are empty.
const PLANT_FROM: f32 = 0.2;

/// It stands by its planted banner.
pub fn by_banner(b: &EnemyBrain) -> bool {
    b.def.own() == Own::Banner && b.spot.is_some() && b.meter & NEAR != 0
}

/// The foot of its banner, and how loose it is by now (0..1); `None` while it carries it.
pub fn planted(b: &EnemyBrain) -> Option<(V2, f32)> {
    let still_held = b.mode == Mode::Attack
        && champion::current(b)
            .is_some_and(|m| m.pattern == Pattern::Own && champion::into(b, m) < PLANT_FROM);
    let loose = f32::from(b.meter & !NEAR) / f32::from(WARD_HITS);
    b.spot.filter(|_| !still_held).map(|p| (p, loose))
}

impl Hooks for Banner {
    fn for_itself(&self) -> bool {
        true
    }
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        Some(false)
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        let p = b.spot?;
        let near = (s.pos.x - p.x).abs() < WARD && (s.pos.y - p.y).abs() < WARD;
        b.meter = b.meter & !NEAR | if near { NEAR } else { 0 };
        if b.mode != Mode::Chase {
            return None;
        }
        let t = champion::nearest(s.pos, foes)?;
        if b.cd <= 0.0 && s.on_floor && champion::choose(b, s, foes).is_some() {
            return None;
        }
        // It stands its ground: as far towards them as the banner allows, or back to it.
        let reach = WARD - 24.0;
        let x = between(t.x, p.x - reach, p.x + reach);
        let close = near && (t.x - s.pos.x).abs() < 30.0;
        if !close && let Some(d) = b.walk_to(s, x) {
            return Some(d);
        }
        b.face_toward(t.x, s.pos.x);
        Some(champion::still(b, s))
    }
    fn may(&self, b: &EnemyBrain, _s: &Sense, i: usize, _t: V2) -> bool {
        i != 2 || b.spot.is_none()
    }
    fn begin(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.spot = Some(s.pos + V2::new(f32::from(b.facing) * PLANT_AT, 0.0));
            b.meter = NEAR;
        }
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if !by_banner(b) || knock == V2::ZERO {
            return;
        }
        b.meter += 1;
        if b.meter & !NEAR >= WARD_HITS {
            b.meter = 0;
            b.spot = None;
            b.mini.ready[2] = b.mini.ready[2].max(TAKEN_UP);
        }
    }
    fn damage_pct(&self, b: &EnemyBrain, _knock: V2) -> i32 {
        if by_banner(b) { WARD_PCT } else { 100 }
    }
    fn shut(&self, b: &EnemyBrain) -> bool {
        by_banner(b)
    }
}

/// The Held Breath. `meter`: how full it is, percent; `mini.a` (simulation): the part of one.
pub(super) struct Breath;

/// Percent a second it takes in.
const INHALE: f32 = 10.0;
/// Percent a blow lets out.
const LET_OUT: u8 = 8;
/// Its burst, empty (the move's own radius) and with this much more when full.
const BURST_MORE: f32 = 76.0;
/// How big it is, empty and full.
const SCALE: [f32; 2] = [0.8, 1.35];

impl Breath {
    fn full(b: &EnemyBrain) -> f32 {
        f32::from(b.meter.min(100)) / 100.0
    }
    fn radius(b: &EnemyBrain, m: &MoveDef) -> f32 {
        m.radius + BURST_MORE * Self::full(b)
    }
}

impl Hooks for Breath {
    fn for_itself(&self) -> bool {
        true
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        let bursting = b.mode == Mode::Attack && own_move(b);
        if matches!(b.mode, Mode::Recover | Mode::Stunned) || bursting {
            return None;
        }
        b.mini.a += INHALE * s.dt;
        let whole = b.mini.a.floor();
        b.mini.a -= whole;
        b.meter = (b.meter + whole as u8).min(100);
        None
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        if knock != V2::ZERO {
            b.meter = b.meter.saturating_sub(LET_OUT);
        }
    }
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef) {
        if m.pattern == Pattern::Own {
            b.meter = 0;
        }
    }
    fn burst_radius(&self, b: &EnemyBrain, m: &MoveDef) -> Option<f32> {
        Some(Self::radius(b, m))
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        if b.mode == Mode::Windup {
            vec![Danger::Circle(
                champion::middle(b, feet),
                Self::radius(b, m),
            )]
        } else {
            Vec::new()
        }
    }
    fn scale(&self, b: &EnemyBrain) -> f32 {
        SCALE[0] + (SCALE[1] - SCALE[0]) * Self::full(b)
    }
}

/// Saint Nobody. `meter`: low half: hands that float round it; high half: hands lost for good.
/// `r`: hands of this throw still to go. `mini.a` (simulation) 1: it has knelt and not made a move since;
/// till then it doesn't let go of its last hand, so it gets one in between any two kneels.
pub(super) struct Hands;

pub const HANDS: u8 = 6;
/// It always gets this many back, however many were struck away.
const KEPT: u8 = 2;
/// It kneels this long until its hands come back.
const KNEELS: f32 = 4.0;
/// Seconds between two hands of the great throw, and how they fan out: every third one straight
/// at them, the others past.
const THROW_GAP: f32 = 0.25;
const THROW_FAN: [f32; 3] = [0.0, 0.5, 0.24];
const THROW_SPEED: f32 = 190.0;

fn hands(b: &EnemyBrain) -> u8 {
    b.meter & 0x0f
}
fn lost(b: &EnemyBrain) -> u8 {
    b.meter >> 4
}
fn set_hands(b: &mut EnemyBrain, n: u8) {
    b.meter = b.meter & 0xf0 | n.min(HANDS.saturating_sub(lost(b)));
}

/// Hands that would be there if none were thrown or struck away for now.
pub fn hands_there(b: &EnemyBrain) -> u8 {
    HANDS.saturating_sub(lost(b))
}

/// Hands that float round it right now, those of a throw that haven't left yet included.
pub fn hands_shown(b: &EnemyBrain) -> u8 {
    if b.phase == 0 {
        return HANDS;
    }
    let throws = b.mode == Mode::Attack
        && champion::current(b)
            .is_some_and(|m| matches!(m.pattern, Pattern::Barrage | Pattern::Own));
    hands(b) + if throws { b.r } else { 0 }
}

/// Bare: it kneels (unless none is left to come back).
fn kneel(b: &mut EnemyBrain) {
    if hands(b) == 0 && hands_there(b) > 0 {
        champion::topple(b, KNEELS);
    }
}

impl Hooks for Hands {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        Some(in_sight(b, s, b.def.ai.muzzle, at))
    }
    fn wake(&self, b: &mut EnemyBrain) {
        b.meter = HANDS;
    }
    fn may(&self, b: &EnemyBrain, _s: &Sense, i: usize, _t: V2) -> bool {
        i == 0 || hands(b) > 0
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        b.mini.a = 0.0;
        match m.pattern {
            Pattern::Barrage => b.r = b.r.min(hands(b)),
            Pattern::Own => {
                b.r = hands(b);
                b.t = m.time - f32::from(m.shots.saturating_sub(b.r)) * THROW_GAP;
            }
            _ => return,
        }
        set_hands(b, hands(b) - b.r);
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
        let before = champion::into(b, m);
        b.t -= s.dt;
        let sent = m.shots.saturating_sub(b.r);
        if b.r > 0 && before >= f32::from(sent) * THROW_GAP {
            b.r -= 1;
            if let Some(t) = champion::nearest(s.pos, foes) {
                b.aim = t - V2::new(0.0, 13.0);
            }
            b.face_toward(b.aim.x, s.pos.x);
            let from = b.muzzle(s.pos);
            let d = b.aim - from;
            // (Always past over their heads: under them is only floor.)
            let up = THROW_FAN[usize::from(sent) % 3] * f32::from(b.facing);
            let a = d.y.atan2(d.x) - up;
            let v = V2::new(a.cos(), a.sin()) * THROW_SPEED;
            champion::fire(b, projectile_id(&m.proj), from, v, 0.0);
        }
        if b.t <= 0.0 && b.r == 0 {
            champion::finish(b, s, m);
        }
        champion::still(b, s)
    }
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, _m: &MoveDef) {
        kneel(b);
    }
    fn recovered(&self, b: &mut EnemyBrain, _s: &Sense) {
        if hands(b) == 0 {
            set_hands(b, HANDS);
            b.mini.a = 1.0;
        }
    }
    fn on_hit(&self, b: &mut EnemyBrain, knock: V2) {
        let holds_on = hands(b) == 1 && b.mini.a > 0.0;
        if hands(b) > 0 && knock != V2::ZERO && !holds_on {
            set_hands(b, hands(b) - 1);
            kneel(b);
        }
    }
    fn struck(&self, b: &mut EnemyBrain, shot: &str) {
        if shot == "saintnobody_hand" && lost(b) < HANDS - KEPT {
            b.meter += 0x10;
            set_hands(b, hands(b));
        }
    }
    fn damage_pct(&self, b: &EnemyBrain, knock: V2) -> i32 {
        // (Fire and poison don't ask a hand first.)
        if hands(b) > 0 && knock != V2::ZERO {
            0
        } else {
            100
        }
    }
    fn shut(&self, b: &EnemyBrain) -> bool {
        hands(b) > 0
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (b.mode == Mode::Recover && hands(b) > 0).then_some("idle")
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if b.mode != Mode::Windup {
            return Vec::new();
        }
        let from = b.muzzle(feet);
        let to = b.aim - V2::new(0.0, 13.0);
        vec![Danger::Line(from, from + (to - from) * 1.4)]
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 2))
    }
}
