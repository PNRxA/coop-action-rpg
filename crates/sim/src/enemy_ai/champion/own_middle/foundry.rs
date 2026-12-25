//! Cinderworks: Foreman Grist, the Slagwife, Wheeze, the Strongbox, Old Gantry.

use super::super::super::super::math::{Rect, V2};
use super::super::super::defs::{MoveDef, Pattern};
use super::super::super::pose::Clip;
use super::super::super::{AttackId, Drive, EnemyBrain, Mode, Sense, projectile_id};
use super::super::own::Hooks;
use super::super::reach::{bolts, in_sight, level};
use super::super::{self as champion, Danger};

fn own_live(b: &EnemyBrain) -> bool {
    b.mode == Mode::Attack && champion::current(b).is_some_and(|m| m.pattern == Pattern::Own)
}

/// Foreman Grist. `meter`: blows since it last let off steam.
pub(super) struct Pressure;

/// With this many blows behind it, it can only let off steam.
const FULL: u8 = 3;

/// How far his boiler is up, 0..1.
pub fn pressure(b: &EnemyBrain) -> f32 {
    f32::from(b.meter.min(FULL)) / f32::from(FULL)
}

impl Hooks for Pressure {
    fn for_itself(&self) -> bool {
        true
    }
    fn may(&self, b: &EnemyBrain, _s: &Sense, i: usize, _t: V2) -> bool {
        let lets_off = b
            .def
            .ai
            .mini
            .as_ref()
            .is_some_and(|m| m.moves.get(i).is_some_and(|m| m.pattern == Pattern::Own));
        // (With nobody near his burst for so long he goes for whom he can get at.)
        lets_off == (b.meter >= FULL) || !lets_off && champion::warded(b)
    }
    fn windup_mul(&self, b: &EnemyBrain) -> f32 {
        match b.meter {
            1 => 0.85,
            2 => 0.7,
            _ => 1.0,
        }
    }
    fn finish(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef) {
        b.meter = if m.pattern == Pattern::Own {
            0
        } else {
            (b.meter + 1).min(FULL)
        };
    }
    fn burst_radius(&self, _b: &EnemyBrain, m: &MoveDef) -> Option<f32> {
        Some(m.radius)
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        if b.mode == Mode::Windup {
            vec![Danger::Circle(champion::middle(b, feet), m.radius)]
        } else {
            Vec::new()
        }
    }
}

/// The Slagwife. `r`: pools still in her ladle (set as she lifts it); `mini.spots` (simulation): the
/// pools that lie there, as (x, seconds left).
pub(super) struct Pools;

/// Most pools at once.
const POOLS: usize = 4;
/// A pool burns this long (the projectile's own life).
pub const POOL_LIFE: f32 = 7.0;
/// The nearest pool lies this far in front of her, the next one this much further.
const POOL_AT: f32 = 40.0;
const POOL_STEP: f32 = 60.0;
const POUR_GAP: f32 = 0.25;
/// Poured, it takes this long to light up.
const POUR_DELAY: f32 = 0.3;

/// How wide a pool still burns (px) `age` s after it lit: whole for a while, then it cools from
/// the edges in.
pub fn pool_width(full: f32, age: f32) -> f32 {
    let k = (age - POOL_LIFE * 0.35) / (POOL_LIFE * 0.65);
    full * (1.0 - 0.85 * k.clamp(0.0, 1.0))
}

fn pool_x(b: &EnemyBrain, feet: V2, i: u8) -> f32 {
    feet.x + f32::from(b.facing) * (POOL_AT + POOL_STEP * f32::from(i))
}

impl Pools {
    fn load(b: &mut EnemyBrain, m: &MoveDef) {
        b.r = m.shots.min((POOLS - b.mini.spots.len().min(POOLS)) as u8);
    }
}

impl Hooks for Pools {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        // (On her own floor, in front of her.)
        let dx = (at.x - s.pos.x).abs();
        let far = POOL_AT + POOL_STEP * 2.0;
        let there = (at.y - s.pos.y).abs() < 12.0 && (POOL_AT - 24.0..far + 24.0).contains(&dx);
        Some(there && s.sees(champion::middle(b, s.pos), at - V2::new(0.0, 13.0)))
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, _foes: &[V2]) -> Option<Drive> {
        for p in &mut b.mini.spots {
            p.y -= s.dt;
        }
        b.mini.spots.retain(|p| p.y > 0.0);
        None
    }
    fn may(&self, b: &EnemyBrain, _s: &Sense, i: usize, _t: V2) -> bool {
        i != 2 || b.mini.spots.len() < POOLS
    }
    fn windup(&self, b: &mut EnemyBrain, _s: &Sense, _foes: &[V2]) {
        if let Some(m) = champion::current(b).filter(|m| m.pattern == Pattern::Own) {
            Self::load(b, m);
        }
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            Self::load(b, m);
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let before = champion::into(b, m);
        b.t -= s.dt;
        let poured = m.shots.saturating_sub(b.r);
        // (From the furthest in, so the last one lies at her feet.)
        if b.r > 0 && before >= f32::from(poured) * POUR_GAP {
            b.r -= 1;
            let at = V2::new(pool_x(b, s.pos, b.r), s.pos.y);
            let up = V2::new(0.0, 10.0);
            if s.sees(s.pos - up, at - up) {
                champion::mark(b, s, &m.proj, at, POUR_DELAY);
                b.mini.spots.push(V2::new(at.x, POOL_LIFE + POUR_DELAY));
            }
        }
        if b.t <= 0.0 && b.r == 0 {
            champion::finish(b, s, m);
        }
        champion::still(b, s)
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        (0..b.r)
            .map(|i| {
                Danger::Box(Rect::from_feet(
                    V2::new(pool_x(b, feet, i), feet.y),
                    42.0,
                    8.0,
                ))
            })
            .collect()
    }
}

/// Wheeze. `r`: sparks still to come.
pub(super) struct Blow;

/// Its wind reaches this far in front of it (px), this high.
pub const BLOW_REACH: f32 = 240.0;
const BLOW_HIGH: f32 = 56.0;
/// Less than a run on the floor, more than one in the air: brace and walk, or dash.
const BLOW_PUSH: f32 = 150.0;
const SPARKS: u8 = 4;
const SPARK_GAP: f32 = 0.38;
const SPARK_SPEED: f32 = 200.0;

/// Its wind on a player at `p` (px/s, negative: to the left).
pub fn blow(b: &EnemyBrain, feet: V2, p: V2) -> f32 {
    let ahead = (p.x - feet.x) * f32::from(b.facing);
    if own_live(b)
        && (0.0..BLOW_REACH).contains(&ahead)
        && (feet.y - BLOW_HIGH..feet.y + 24.0).contains(&p.y)
    {
        f32::from(b.facing) * BLOW_PUSH
    } else {
        0.0
    }
}

impl Hooks for Blow {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        // (As high as its sparks fly.)
        let muzzle = b.def.ai.muzzle;
        let sparks = [0.0, muzzle[1] - 22.0, BLOW_REACH, 35.0];
        Some(level(b, s, sparks, at) && in_sight(b, s, muzzle, at))
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.r = SPARKS;
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let before = champion::into(b, m);
        b.t -= s.dt;
        let sent = SPARKS.saturating_sub(b.r);
        if b.r > 0 && before >= f32::from(sent) * SPARK_GAP {
            b.r -= 1;
            // At the chest, along the floor, over the head.
            let dy = [0.0, 11.0, -20.0, 0.0][usize::from(sent) % 4];
            let from = b.muzzle(s.pos) + V2::new(0.0, dy);
            let v = V2::new(f32::from(b.facing) * SPARK_SPEED, 0.0);
            champion::fire(b, projectile_id("wheeze_spark"), from, v, 0.0);
        }
        if b.t <= 0.0 {
            champion::finish(b, s, m);
        }
        champion::still(b, s)
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if b.mode != Mode::Windup {
            return Vec::new();
        }
        let from = b.def.size[0] * 0.5;
        vec![Danger::Box(b.front_box(
            [from, -BLOW_HIGH, BLOW_REACH - from, BLOW_HIGH],
            feet,
        ))]
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        let m = champion::current(b)?;
        // The bellows go down as the breath goes out.
        let k = (champion::into(b, m) / m.time).clamp(0.0, 0.99);
        Some(Clip::Hold((k * 3.5) as u32))
    }
}

/// The Strongbox. `r`: embers left to spit.
pub(super) struct Locked;

/// Percent of a blow that gets through iron.
const IRON_PCT: i32 = 10;

/// Its door stands open: as it snaps or spits, and as it catches its breath after either.
pub fn door_open(b: &EnemyBrain) -> bool {
    b.alive()
        && b.phase > 0
        && match b.mode {
            Mode::Attack | Mode::Recover => {
                champion::current(b).is_some_and(|m| m.pattern != Pattern::Vault)
            }
            Mode::Stunned => true,
            _ => false,
        }
}

impl Hooks for Locked {
    fn reaches(&self, b: &EnemyBrain, s: &Sense, m: &MoveDef, at: V2) -> Option<bool> {
        Some(bolts(b, s, m, at))
    }
    fn aim(&self, b: &EnemyBrain, _s: &Sense, t: V2) -> Option<V2> {
        (b.k == 2).then(|| t - V2::new(0.0, 13.0))
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.r = m.shots;
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let before = champion::into(b, m);
        b.t -= s.dt;
        let sent = m.shots.saturating_sub(b.r);
        if b.r > 0 && before >= f32::from(sent) * m.gap {
            b.r -= 1;
            champion::bolt(b, s, m, sent, m.shots);
        }
        if b.t <= 0.0 {
            champion::finish(b, s, m);
        }
        champion::still(b, s)
    }
    fn damage_pct(&self, b: &EnemyBrain, _knock: V2) -> i32 {
        // (The blow that wakes it finds the door ajar.)
        if door_open(b) || b.phase == 0 {
            100
        } else {
            IRON_PCT
        }
    }
    fn open(&self, b: &EnemyBrain) -> bool {
        door_open(b)
    }
    fn shut(&self, b: &EnemyBrain) -> bool {
        !door_open(b)
    }
    fn danger(&self, b: &EnemyBrain, feet: V2, _m: &MoveDef) -> Vec<Danger> {
        if b.mode != Mode::Windup {
            return Vec::new();
        }
        let from = b.muzzle(feet);
        vec![Danger::Line(from, from + (b.aim - from) * 1.4)]
    }
    fn row(&self, b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        (b.mode == Mode::Recover && !door_open(b)).then_some("idle")
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 2))
    }
}

/// Old Gantry. `spot.y`: how high its rail runs. `r`: ingots left to drop.
pub(super) struct Rail;

/// Without a roof to hang from, this far over the floor.
const RAIL_LOW: f32 = 92.0;
const RAIL_HIGH: f32 = 150.0;
/// Px/s sideways between its moves.
const TROLLEY: f32 = 90.0;
/// ... and back from where a run has taken it.
const TROLLEY_FAR: f32 = 210.0;
/// It starts its run this far to one side of whom it is after, so it passes right over them.
const RUN_UP: f32 = 200.0;
/// An ingot's mark shows this long before it lands.
const INGOT_MARK: f32 = 0.75;

impl Rail {
    /// Along the rail to `x` in `secs`, and up onto it.
    fn ride(rail: f32, s: &Sense, x: f32, top: f32, secs: f32) -> Drive {
        let vx = ((x - s.pos.x) / secs).clamp(-top, top);
        let vy = ((rail - s.pos.y) * 5.0).clamp(-190.0, 190.0);
        Drive::fly(V2::new(vx, vy))
    }

    fn rail(b: &mut EnemyBrain, s: &Sense, t: V2) -> f32 {
        if let Some(p) = b.spot {
            return p.y;
        }
        let floor = match &s.footing {
            Some(f) => f.floor_below(b.home, 400.0),
            None => Some(t.y),
        }
        .unwrap_or(t.y);
        let y = if b.home.y < floor - 60.0 {
            b.home.y.max(floor - RAIL_HIGH)
        } else {
            floor - RAIL_LOW
        };
        b.spot = Some(V2::new(b.home.x, y));
        y
    }
}

impl Hooks for Rail {
    fn reaches(&self, _b: &EnemyBrain, s: &Sense, _m: &MoveDef, at: V2) -> Option<bool> {
        let below = (0.0..=champion::SHOT_Y).contains(&(at.y - s.pos.y));
        Some(below && champion::floor_under(s, at).is_some())
    }
    fn tick(&self, b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
        let t = champion::nearest(s.pos, foes)?;
        let rail = Self::rail(b, s, t);
        match b.mode {
            Mode::Chase => {
                b.face_toward(t.x, s.pos.x);
                let up = (s.pos.y - rail).abs() < 10.0;
                if up && b.cd <= 0.0 && champion::choose(b, s, foes).is_some() {
                    return None;
                }
                // Pulled down: straight up first, or it slides in under a floor.
                let x = if s.pos.y > rail + 10.0 { s.pos.x } else { t.x };
                let far = (x - s.pos.x).abs() > 90.0;
                let top = if far { TROLLEY_FAR } else { TROLLEY };
                Some(Self::ride(rail, s, x, top, 0.4))
            }
            // The claw goes straight down: it rolls over its mark first.
            Mode::Windup if b.k == 0 && b.t > s.dt => {
                b.t -= s.dt;
                let secs = (b.t - 0.2).max(0.08);
                Some(Self::ride(rail, s, b.aim.x, 420.0, secs))
            }
            Mode::Windup if b.k == 2 && b.t > s.dt => {
                b.t -= s.dt;
                let x = b.aim.x - f32::from(b.facing) * RUN_UP;
                Some(Self::ride(rail, s, x, 340.0, 0.15))
            }
            _ => None,
        }
    }
    fn aim(&self, b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
        (b.k == 2).then(|| V2::new(t.x, champion::floor_under(s, t).unwrap_or(t.y)))
    }
    fn begin(&self, b: &mut EnemyBrain, _s: &Sense, m: &MoveDef, _foes: &[V2]) {
        if m.pattern == Pattern::Own {
            b.r = m.shots;
        }
    }
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        let before = champion::into(b, m);
        b.t -= s.dt;
        let dir = f32::from(b.facing);
        let gap = (m.time - INGOT_MARK) / f32::from(m.shots.max(1));
        let sent = m.shots.saturating_sub(b.r);
        if b.r > 0 && before >= f32::from(sent) * gap {
            b.r -= 1;
            // Where it will be itself when the ingot lands.
            let at = V2::new(s.pos.x + dir * m.speed * INGOT_MARK, b.aim.y);
            champion::mark(b, s, &m.proj, at, INGOT_MARK);
        }
        if b.t <= 0.0 {
            champion::finish(b, s, m);
        }
        let end = s.wall == b.facing
            || (s.pos.x - b.home.x) * dir > champion::params(b).leash
            || champion::roams(b, s.pos.x + dir - b.home.x) != s.pos.x + dir - b.home.x;
        Drive::fly(V2::new(if end { 0.0 } else { dir * m.speed }, 0.0))
    }
    fn danger(&self, b: &EnemyBrain, _feet: V2, m: &MoveDef) -> Vec<Danger> {
        if b.mode != Mode::Windup {
            return Vec::new();
        }
        let dir = f32::from(b.facing);
        let (x, y) = (b.aim.x - dir * RUN_UP, b.aim.y - 2.0);
        let reach = |secs: f32| V2::new(x + dir * m.speed * secs, y);
        vec![Danger::Line(reach(INGOT_MARK * 0.9), reach(m.time - 0.2))]
    }
    fn clip(&self, b: &EnemyBrain) -> Option<Clip> {
        if b.n != AttackId::Own {
            return None;
        }
        Some(Clip::Loop(0, 3))
    }
}
