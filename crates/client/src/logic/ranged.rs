//! Ranged weapon families (bow, arbalest, sling): their data (`godot/data/ranged.json`), the
//! quiver, aiming and the flight every client simulates. Rules: docs/RANGED.md.
//! Engine-free; the session glue is `nodes/game/ranged.rs`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::access::AimAssist;
use super::math::{Rect, V2};
use super::stats::{CombatProfile, WeaponClass};
use coop_protocol::AnimState;

pub const RANGED_EMBEDDED: &str = include_str!("../../../../godot/data/ranged.json");

/// The full-draw special of a family.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SpecialShot {
    /// Shots loosed at once, `spread_deg` apart.
    pub count: u8,
    pub spread_deg: f32,
    /// Shots it takes from the quiver (as many as there are, at least one).
    pub cost: u8,
    /// Foes each shot goes through before it stops.
    pub pierce: u8,
    pub speed_pct: f32,
    /// Shards thrown where it ends.
    #[serde(default)]
    pub burst_shards: u8,
}

/// How one family draws, shoots and refills.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RangedDef {
    /// Holding attack this long is a full draw (the special).
    pub draw_secs: f32,
    /// Looses when attack is let go, by the draw so far; false: looses on the press.
    pub draw_to_loose: bool,
    /// Damage of a shot loosed without any draw, percent (100 at a full draw).
    pub min_power_pct: i32,
    /// Running speed while drawing, percent.
    pub draw_move_pct: f32,
    /// Launch speed without / at a full draw.
    pub speed: [f32; 2],
    pub gravity: f32,
    pub radius: f32,
    /// Length of the flight path.
    pub range: f32,
    /// Closer than `near`: `near_pct` damage.
    pub near: f32,
    pub near_pct: i32,
    /// From `far` to `range` damage falls to `far_pct`.
    pub far: f32,
    pub far_pct: i32,
    /// From `sweet_from` on: `sweet_pct` damage (0 = no such spot).
    #[serde(default)]
    pub sweet_from: f32,
    #[serde(default)]
    pub sweet_pct: i32,
    pub bounces: u8,
    /// Damage added per bounce, percent.
    pub bounce_damage_pct: i32,
    /// Speed kept by a bounce, percent.
    pub bounce_keep_pct: f32,
    /// Foes an ordinary shot goes through before it stops.
    pub pierce: u8,
    /// Seconds per shot coming back, starting `refill_delay` after the last one left.
    pub refill_secs: f32,
    pub refill_delay: f32,
    /// Half angle of the aim assist's cone.
    pub assist_deg: f32,
    /// A level shot aimed with the keys leaves this much upwards (lobbed stones).
    #[serde(default)]
    pub loft_deg: f32,
    /// Extra damage in the air and for `fleet_secs` after a dash, percent.
    pub fleet_pct: i32,
    pub fleet_secs: f32,
    /// Shots a dash hands back.
    pub dash_refund: u8,
    /// Faster refill while standing still, percent.
    pub still_refill_pct: i32,
    /// Shots a hit after a bounce hands back.
    pub bounce_refund: u8,
    /// What one of its hits counts towards a boss's stagger, percent of a melee blow.
    pub stagger_pct: u8,
    pub special: SpecialShot,
}

static CATALOG: OnceLock<BTreeMap<WeaponClass, RangedDef>> = OnceLock::new();

pub fn parse(text: &str) -> Result<BTreeMap<WeaponClass, RangedDef>, String> {
    let mut raw: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).map_err(|e| format!("ranged.json: {e}"))?;
    WeaponClass::RANGED
        .iter()
        .map(|c| {
            let key = super::skills::data::class_key(*c);
            let v = raw
                .remove(key)
                .ok_or_else(|| format!("ranged.json: no {key}"))?;
            let d = serde_json::from_value(v).map_err(|e| format!("ranged.json {key}: {e}"))?;
            Ok((*c, d))
        })
        .collect()
}

/// Installs the data read from `res://` (once at startup, before [`ranged`]).
pub fn install(text: &str) -> Result<(), String> {
    let _ = CATALOG.set(parse(text)?);
    Ok(())
}

/// A family's data; `None` for melee classes.
pub fn ranged(c: WeaponClass) -> Option<&'static RangedDef> {
    CATALOG
        .get_or_init(|| parse(RANGED_EMBEDDED).expect("embedded ranged.json parses"))
        .get(&c)
}

// ---------------------------------------------------------------------------------------------
// Aiming
// ---------------------------------------------------------------------------------------------

/// `v` turned by `deg` degrees (positive: clockwise on screen, y grows downward).
pub fn turned(v: V2, deg: f32) -> V2 {
    let (s, c) = deg.to_radians().sin_cos();
    V2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Angle between two directions, in degrees.
pub fn angle_between(a: V2, b: V2) -> f32 {
    let (a, b) = (a.normalized(), b.normalized());
    (a.x * b.x + a.y * b.y).clamp(-1.0, 1.0).acos().to_degrees()
}

/// One of eight directions from the movement keys / left stick (unit vector). Neutral is the way
/// the character faces; on the ground straight down means down ahead (there is only floor below).
pub fn keys_aim(x: f32, up: bool, down: bool, on_floor: bool, facing: i8) -> V2 {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let sideways = x.abs() > 0.2;
    let side = if sideways {
        x.signum()
    } else {
        f32::from(facing.signum())
    };
    let side = if side == 0.0 { 1.0 } else { side };
    match (up, down) {
        (true, false) if sideways => V2::new(side * D, -D),
        (true, false) => V2::new(0.0, -1.0),
        (false, true) if sideways || on_floor => V2::new(side * D, D),
        (false, true) => V2::new(0.0, 1.0),
        _ => V2::new(side, 0.0),
    }
}

/// A gamepad stick as an aim: pushed past `ON`, and until it falls back under `OFF`.
pub fn stick_aim(raw: V2, was: bool) -> Option<V2> {
    const ON: f32 = 0.55;
    const OFF: f32 = 0.35;
    let l = raw.length();
    (l.is_finite() && l >= if was { OFF } else { ON }).then(|| raw.normalized())
}

/// Phases of the aiming pose (`PlayerState::aim`, bits 3-4).
pub mod phase {
    pub const RAISE: u8 = 0;
    pub const FULL: u8 = 1;
    pub const LOOSE: u8 = 2;
    pub const FOLLOW: u8 = 3;
}

pub const POSE_THROW: u8 = 1 << 5;

/// The aiming pose for a direction (docs/RANGED.md, "Network").
pub fn pose(dir: V2, phase: u8, class: WeaponClass) -> u8 {
    let up = (-dir.y).atan2(dir.x.abs()).to_degrees();
    let d = if up > 67.5 {
        3
    } else if up > 22.5 {
        2
    } else if up >= -22.5 {
        1
    } else if up >= -67.5 {
        4
    } else {
        5
    };
    let throw = if matches!(class, WeaponClass::Sling | WeaponClass::Censer) {
        POSE_THROW
    } else {
        0
    };
    d | (phase & 3) << 3 | throw
}

/// Where a shot leaves the drawn weapon, from the feet, for an aim direction (the grip in the
/// doll's aim rows). `facing` decides the side when aiming straight up or down.
pub fn muzzle(dir: V2, facing: i8) -> V2 {
    let (x, y) = match pose(dir, 0, WeaponClass::Bow) {
        2 => (11.0, -24.0),
        3 => (6.0, -26.0),
        4 => (11.0, -10.0),
        5 => (9.0, -7.0),
        _ => (12.0, -15.0),
    };
    let side = if dir.x.abs() > 0.05 {
        dir.x.signum()
    } else {
        f32::from(facing.signum())
    };
    V2::new(x * side, y)
}

/// The family an aiming pose tells of, as far as it does (their weapon's look is hidden): a
/// throw is a sling's, the rest counts as the lightest.
pub fn pose_class(aim: u8) -> WeaponClass {
    if aim & POSE_THROW != 0 {
        WeaponClass::Sling
    } else {
        WeaponClass::Bow
    }
}

/// The doll row (and its frame, `None` = by time) an aiming pose shows over `anim`; `None`: the
/// pose has no say (dashing, hurt, down). `slash`: the row to use while the first one has no art.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoseRow {
    pub row: &'static str,
    pub slash: &'static str,
    pub frame: Option<u32>,
}

pub fn pose_row(anim: AnimState, aim: u8) -> Option<PoseRow> {
    let dir = aim & 7;
    if !(1..=5).contains(&dir) {
        return None;
    }
    let slash = match dir {
        2 | 3 => "slash_up",
        5 => "slash_down",
        _ => "slash_side",
    };
    let frame = u32::from(aim >> 3 & 3);
    let throwing = aim & POSE_THROW != 0;
    // (Winding up is one frame of the slash, the throw the other three.)
    let throw_frame = frame.saturating_sub(1) + u32::from(frame == 3);
    let row = |row| {
        Some(PoseRow {
            row: if throwing { slash } else { row },
            slash,
            frame: Some(if throwing { throw_frame } else { frame }),
        })
    };
    match anim {
        AnimState::Dash
        | AnimState::Hurt
        | AnimState::Dead
        | AnimState::Downed
        | AnimState::AttackSide
        | AnimState::AttackUp
        | AnimState::AttackDown => None,
        AnimState::Run if !throwing => Some(PoseRow {
            row: if matches!(dir, 2 | 3) {
                "run_aim_up"
            } else {
                "run_aim"
            },
            slash,
            frame: None,
        }),
        AnimState::Jump | AnimState::Fall | AnimState::WallSlide => row(match dir {
            2 => "air_up",
            3 => "air_high",
            4 => "air_down",
            5 => "air_low",
            _ => "air_side",
        }),
        _ => row(match dir {
            2 => "aim_up",
            3 => "aim_high",
            4 | 5 => "aim_down",
            _ => "aim_side",
        }),
    }
}

/// A foe the aim may bend to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub id: u32,
    pub center: V2,
    pub vel: V2,
}

/// An assisted aim: launch this way (unit vector) to hit `id` at `at`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assist {
    pub id: u32,
    pub dir: V2,
    pub at: V2,
}

/// Launch directions (flat arc, steep arc) that carry a shot from `from` through `to`.
pub fn ballistic(from: V2, to: V2, speed: f32, gravity: f32) -> Option<[V2; 2]> {
    let d = to - from;
    let (x, y) = (d.x.abs(), -d.y);
    let side = if d.x < 0.0 { -1.0 } else { 1.0 };
    if x < 1.0 || gravity <= 0.0 {
        // Straight up and down (or no arc at all).
        let reach = speed * speed / (2.0 * gravity.max(1e-3));
        return (d.y >= 0.0 || y <= reach).then_some([d.normalized(); 2]);
    }
    let v2 = speed * speed;
    let root = v2 * v2 - gravity * (gravity * x * x + 2.0 * y * v2);
    if root < 0.0 {
        return None;
    }
    let root = root.sqrt();
    Some([v2 - root, v2 + root].map(|n| {
        let a = n.atan2(gravity * x);
        V2::new(side * a.cos(), -a.sin())
    }))
}

/// Bends `dir` to the nearest foe inside the family's cone that a shot at `speed` would reach
/// without meeting anything solid. `help`: the player's option (how wide the cone is).
pub fn assist(
    shot: &Flight,
    dir: V2,
    targets: &[Target],
    solids: &[Rect],
    help: AimAssist,
) -> Option<Assist> {
    let deg = ranged(shot.class)?.assist_deg;
    assist_in(shot, dir, deg, targets, solids, help)
}

/// [`assist`] with a cone of `deg` to either side (as wide as the option says).
pub fn assist_in(
    shot: &Flight,
    dir: V2,
    deg: f32,
    targets: &[Target],
    solids: &[Rect],
    help: AimAssist,
) -> Option<Assist> {
    let cone = super::assist::aim_cone(help, deg)?;
    let speed = shot.vel.length();
    let from = shot.pos;
    // A lobbed stone is thrown above what it is aimed at.
    let bend = cone + if shot.gravity > 300.0 { 30.0 } else { 6.0 };
    let mut best: Option<(f32, Assist)> = None;
    for t in targets {
        let dist = (t.center - from).length();
        if dist > shot.range || best.is_some_and(|(d, _)| d <= dist) {
            continue;
        }
        let at = t.center + t.vel * (dist / speed.max(1.0)).min(0.4);
        if dist > 14.0
            && angle_between(dir, at - from) > cone
            && angle_between(dir, t.center - from) > cone
        {
            continue;
        }
        let Some(ways) = ballistic(from, at, speed, shot.gravity) else {
            continue;
        };
        let clear = ways.into_iter().find(|w| {
            angle_between(dir, *w) <= bend.max(if dist <= 14.0 { 180.0 } else { 0.0 })
                && reaches(shot, *w, at, solids)
        });
        if let Some(w) = clear {
            best = Some((
                dist,
                Assist {
                    id: t.id,
                    dir: w,
                    at,
                },
            ));
        }
    }
    best.map(|(_, a)| a)
}

/// `shot` launched along `dir` comes by `at` before it meets anything solid.
fn reaches(shot: &Flight, dir: V2, at: V2, solids: &[Rect]) -> bool {
    let mut f = shot.clone();
    f.vel = dir * shot.vel.length();
    let max = (shot.range / shot.vel.length().max(1.0) / STEP) as u32 + 1;
    for _ in 0..max.min(1200) {
        if (f.pos - at).length() <= 6.0 {
            return true;
        }
        if f.step(solids) != Step::Fly {
            return false;
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------
// The quiver and the draw
// ---------------------------------------------------------------------------------------------

/// The wielder's numbers a family scales with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tune {
    /// Quiver size.
    pub capacity: u8,
    /// Shortest gap between two shots.
    pub cooldown: f32,
    /// How much faster than the plain weapon it draws and refills.
    pub rate: f32,
    /// Range multiplier.
    pub reach: f32,
    /// How long an early press waits for the weapon.
    pub buffer: f32,
}

impl Tune {
    /// `slow`: the cadence multiplier of statuses (`Controller::attack_time_mul`).
    pub fn new(class: WeaponClass, p: &CombatProfile, slow: f32, buffer: f32) -> Self {
        let base = class.params();
        let cooldown = (p.weapon.cooldown * slow.clamp(0.4, 2.5)).max(0.05);
        Self {
            capacity: p.weapon.combo.max(1),
            cooldown,
            rate: base.cooldown / cooldown,
            reach: p.weapon.reach / base.reach,
            buffer,
        }
    }
}

/// The shots at hand. It refills by itself; nothing is bought or carried.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Quiver {
    pub cur: u8,
    pub cap: u8,
    /// 0..1 of the next shot coming back.
    pub progress: f32,
    /// It has been full since it was last empty: its last shot is the finisher. (Shooting each
    /// arrow as it comes back never earns one.)
    pub armed: bool,
    delay: f32,
}

impl Quiver {
    pub fn full(cap: u8) -> Self {
        Self {
            cur: cap,
            cap,
            progress: 0.0,
            armed: true,
            delay: 0.0,
        }
    }

    /// Takes up to `n` shots; returns how many there were.
    pub fn take(&mut self, n: u8, def: &RangedDef) -> u8 {
        let n = n.min(self.cur);
        self.cur -= n;
        self.armed &= self.cur > 0;
        self.delay = def.refill_delay;
        n
    }

    /// Hands back `n` shots; returns how many fitted.
    pub fn give(&mut self, n: u8) -> u8 {
        let n = n.min(self.cap - self.cur);
        self.cur += n;
        self.armed |= self.cur == self.cap;
        n
    }

    /// Refills; true when a shot came back.
    fn step(&mut self, def: &RangedDef, tune: &Tune, still: bool, dt: f32) -> bool {
        self.cap = tune.capacity;
        self.cur = self.cur.min(self.cap);
        self.delay = (self.delay - dt).max(0.0);
        if self.cur == self.cap {
            self.progress = 0.0;
            self.armed |= self.cap > 0;
            return false;
        }
        if self.delay > 0.0 {
            return false;
        }
        let bonus = if still { def.still_refill_pct } else { 0 };
        self.progress += dt * tune.rate * (100 + bonus) as f32 / 100.0 / def.refill_secs.max(0.05);
        if self.progress < 1.0 {
            return false;
        }
        self.progress = 0.0;
        self.cur += 1;
        self.armed |= self.cur == self.cap;
        true
    }
}

/// What the shooter is asked to do this tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Trigger {
    /// The button (or a stick) went down this tick / is down.
    pub pressed: bool,
    pub held: bool,
    /// Shoot whenever ready (a stick held over: it has no taps).
    pub rapid: bool,
    /// Free to act: not hurt, staggered, dashing, channelling, in a menu.
    pub free: bool,
    pub dashed: bool,
    /// Standing still on the ground.
    pub still: bool,
}

/// One attack leaving the weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loose {
    /// 0..1 of a full draw (1 for weapons that need none).
    pub draw: f32,
    /// The full-draw special.
    pub full: bool,
    /// Shots in it.
    pub count: u8,
    /// The last shot of a quiver that was full (the finisher, [`Quiver::armed`]).
    pub last: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShooterEvents {
    pub loose: Option<Loose>,
    /// The draw began / is complete / was broken off.
    pub began: bool,
    pub ready: bool,
    pub broke: bool,
    /// Pressed with nothing to shoot.
    pub empty: bool,
    /// A shot came back.
    pub refilled: bool,
}

/// Turns presses into shots: cadence, draw, quiver.
///
/// - Weapons that loose on the press (bow): every press is an arrow, a press a little early
///   waits its turn; keep holding to draw the special, let go to loose it.
/// - Weapons that are drawn (arbalest, sling): hold to draw, let go to loose with the power so
///   far; a full draw is the special. A tap is the weakest shot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shooter {
    pub quiver: Quiver,
    cooldown: f32,
    buffer: f32,
    drawing: bool,
    drawn: f32,
}

impl Shooter {
    pub fn new(capacity: u8) -> Self {
        Self {
            quiver: Quiver::full(capacity),
            ..Self::default()
        }
    }

    /// 0..1 while a draw is under way.
    pub fn draw(&self, def: &RangedDef) -> Option<f32> {
        self.drawing
            .then(|| (self.drawn / def.draw_secs.max(0.05)).min(1.0))
    }

    pub fn full(&self, def: &RangedDef) -> bool {
        self.draw(def) == Some(1.0)
    }

    /// A shot can still come of what was pressed before: a draw is on, or an early press waits.
    pub fn due(&self) -> bool {
        self.drawing || self.buffer > 0.0
    }

    /// Ready to loose at a press.
    pub fn ready(&self) -> bool {
        self.cooldown <= 0.0 && self.quiver.cur > 0
    }

    /// What was pressed is off, also a press that still waits.
    pub fn let_down(&mut self) {
        self.drop_draw();
        self.buffer = 0.0;
    }

    fn drop_draw(&mut self) -> bool {
        self.drawn = 0.0;
        std::mem::take(&mut self.drawing)
    }

    fn loose(&mut self, def: &RangedDef, tune: &Tune, draw: f32, full: bool) -> Loose {
        let want = if full { def.special.cost.max(1) } else { 1 };
        let last = !full && self.quiver.cap > 1 && self.quiver.cur == 1 && self.quiver.armed;
        let took = self.quiver.take(want, def);
        self.cooldown = tune.cooldown;
        self.buffer = 0.0;
        self.drop_draw();
        Loose {
            draw,
            full,
            count: if full && def.special.count > 1 {
                def.special.count.min(took).max(1)
            } else {
                1
            },
            last,
        }
    }

    pub fn step(&mut self, def: &RangedDef, tune: &Tune, t: Trigger, dt: f32) -> ShooterEvents {
        // Hands that draw don't crank or reach into the pouch: nothing comes back meanwhile (a
        // second bolt in the rack is a quicker volley, not twice the bolts).
        let winding = self.drawing && def.draw_to_loose;
        let mut ev = ShooterEvents {
            refilled: !winding && self.quiver.step(def, tune, t.still, dt),
            ..ShooterEvents::default()
        };
        if t.dashed && self.quiver.give(def.dash_refund) > 0 {
            ev.refilled = true;
        }
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.buffer = (self.buffer - dt).max(0.0);
        if t.pressed {
            self.buffer = tune.buffer.max(dt);
            ev.empty = t.free && self.quiver.cur == 0;
        }
        if !t.free {
            ev.broke = self.drop_draw();
            return ev;
        }
        let before = self.full(def);
        if def.draw_to_loose {
            if self.drawing && !t.held {
                let draw = self.draw(def).unwrap_or(0.0);
                ev.loose = Some(self.loose(def, tune, draw, draw >= 1.0));
                return ev;
            }
            if !self.drawing && self.ready() {
                if t.held {
                    self.drawing = true;
                    self.drawn = 0.0;
                    ev.began = true;
                } else if self.buffer > 0.0 {
                    // Tapped and let go before the weapon was ready.
                    ev.loose = Some(self.loose(def, tune, 0.0, false));
                    return ev;
                }
            }
        } else {
            if !t.held && before {
                ev.loose = Some(self.loose(def, tune, 1.0, true));
                return ev;
            }
            let press = self.buffer > 0.0 || t.rapid;
            if press && self.ready() {
                ev.loose = Some(self.loose(def, tune, 1.0, false));
            }
            let draws = t.held && !t.rapid && self.quiver.cur > 0;
            if !draws {
                self.drop_draw();
            } else if !self.drawing {
                self.drawing = true;
                ev.began = ev.loose.is_none();
            }
        }
        if self.drawing {
            self.drawn += dt * tune.rate;
            ev.ready = !before && self.full(def);
        }
        ev
    }
}

/// The wielded ranged weapon as a bot sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wielded {
    pub class: WeaponClass,
    pub quiver: u8,
    pub capacity: u8,
    /// 0..1 while drawing; 1 = the special is ready, let go to loose it.
    pub draw: Option<f32>,
    /// A press would shoot (or begin to draw) now.
    pub ready: bool,
}

// ---------------------------------------------------------------------------------------------
// Flight
// ---------------------------------------------------------------------------------------------

/// Length of one step of a flight. Every client flies a shot in the same fixed steps, whatever
/// its frame rate, so it takes the same path everywhere; a step is under 3 px at top speed, so
/// nothing is thin enough to be skipped.
pub const STEP: f32 = 1.0 / 240.0;
/// No flight lasts longer.
pub const MAX_SECS: f32 = 6.0;
/// Fastest shot accepted from another client.
pub const MAX_SPEED: f32 = 1200.0;
/// How much further than its plain range a friend's shot may fly before it is dropped (their
/// reach bonus; the real end arrives as `ShotEnded`).
const REMOTE_REACH: f32 = 1.7;
/// The most bounces a build adds (`ranged_build::tuned`).
pub const MAX_BOUNCE_EXTRA: u8 = 3;
const SHARD_SPEED: f32 = 230.0;
const SHARD_RANGE: f32 = 62.0;
/// Damage of a splinter, percent of the Shatterstone's.
pub const SHARD_PCT: i32 = 35;

/// What one step of a flight did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Fly,
    /// Turned back by something solid (see `bounces`).
    Bounce,
    /// Stopped by something solid.
    Hit,
    /// Flew its range.
    Spent,
}

/// A shot in the air.
#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    pub class: WeaponClass,
    /// The full-draw special's shot.
    pub full: bool,
    /// A splinter of the Shatterstone.
    pub shard: bool,
    pub pos: V2,
    pub vel: V2,
    pub gravity: f32,
    pub radius: f32,
    pub range: f32,
    pub max_bounces: u8,
    keep: f32,
    /// Path length so far, bounces so far, seconds so far.
    pub travelled: f32,
    pub bounces: u8,
    pub age: f32,
    /// Time not yet flown (less than a step).
    left: f32,
}

impl Flight {
    /// A shot of `class` leaving `pos` with `vel`; `reach` scales its range.
    pub fn new(class: WeaponClass, full: bool, pos: V2, vel: V2, reach: f32) -> Option<Self> {
        let def = ranged(class)?;
        Some(Self {
            class,
            full,
            shard: false,
            pos,
            vel,
            gravity: def.gravity,
            radius: def.radius,
            range: def.range * reach,
            max_bounces: def.bounces,
            keep: def.bounce_keep_pct / 100.0,
            travelled: 0.0,
            bounces: 0,
            age: 0.0,
            left: 0.0,
        })
    }

    /// Something else that flies like a shot (`logic/magic.rs`): never bounces.
    pub fn plain(
        class: WeaponClass,
        pos: V2,
        vel: V2,
        gravity: f32,
        radius: f32,
        range: f32,
    ) -> Self {
        Self {
            class,
            full: false,
            shard: false,
            pos,
            vel,
            gravity,
            radius,
            range,
            max_bounces: 0,
            keep: 0.0,
            travelled: 0.0,
            bounces: 0,
            age: 0.0,
            left: 0.0,
        }
    }

    /// Another client's shot; `None` for anything no honest client sends.
    pub fn remote(shot: u8, pos: [f32; 2], vel: [f32; 2]) -> Option<Self> {
        let class = super::coop::weapon_from_id(shot & 0x7f).filter(|c| c.is_ranged())?;
        let sane = |v: [f32; 2], max: f32| v.iter().all(|c| c.is_finite() && c.abs() <= max);
        if !sane(pos, 1.0e5) || !sane(vel, MAX_SPEED) {
            return None;
        }
        let (pos, vel) = (V2::from_arr(pos), V2::from_arr(vel));
        if !(20.0..=MAX_SPEED).contains(&vel.length()) {
            return None;
        }
        let mut f = Self::new(class, shot & 0x80 != 0, pos, vel, REMOTE_REACH)?;
        // (How often their stones skip is theirs to know: `ShotEnded` says when it is over.)
        if f.max_bounces > 0 {
            f.max_bounces += MAX_BOUNCE_EXTRA;
        }
        Some(f)
    }

    /// Splinter `i` of `n` of a Shatterstone that ended at `at`: a fan opening upwards, the
    /// same on every client.
    pub fn splinter(at: V2, i: u8, n: u8) -> Option<Self> {
        let k = f32::from(i) / f32::from(n.max(2) - 1);
        let dir = turned(V2::new(0.0, -1.0), -80.0 + 160.0 * k);
        let mut f = Self::new(WeaponClass::Sling, false, at, dir * SHARD_SPEED, 1.0)?;
        f.shard = true;
        f.radius = 2.5;
        f.range = SHARD_RANGE;
        f.max_bounces = 0;
        Some(f)
    }

    /// The hit circle's box.
    pub fn rect(&self) -> Rect {
        let r = self.radius;
        Rect::new(self.pos.x - r, self.pos.y - r, r * 2.0, r * 2.0)
    }

    /// The part that meets walls: smaller, so a corner is grazed rather than hit.
    fn core(&self, pos: V2) -> Rect {
        let r = self.radius * 0.7;
        Rect::new(pos.x - r, pos.y - r, r * 2.0, r * 2.0)
    }

    pub fn touches(&self, solids: &[Rect]) -> bool {
        let c = self.core(self.pos);
        solids.iter().any(|s| s.intersects(&c))
    }

    /// Adds a frame's time; [`Self::due`] says how many steps to fly.
    pub fn add_time(&mut self, dt: f32) {
        self.left += dt.clamp(0.0, 0.25);
    }

    /// Takes the next due step out of the time added.
    pub fn due(&mut self) -> bool {
        // (A hair under, or 1/60 s would be three steps one frame and five the next.)
        if self.left < STEP * 0.999 {
            return false;
        }
        self.left -= STEP;
        true
    }

    /// One step against `solids` (walls, floors, closed gates; one-way platforms are not in it,
    /// shots pass them). A bounce turns the axis that was blocked; the shot stays outside.
    pub fn step(&mut self, solids: &[Rect]) -> Step {
        self.age += STEP;
        if self.travelled >= self.range || self.age >= MAX_SECS {
            return Step::Spent;
        }
        self.vel.y += self.gravity * STEP;
        let d = self.vel * STEP;
        self.travelled += d.length();
        let hits = |p: V2| {
            let c = self.core(p);
            solids.iter().any(|s| s.intersects(&c))
        };
        let to = self.pos + d;
        if !hits(to) {
            self.pos = to;
            return Step::Fly;
        }
        if self.bounces >= self.max_bounces {
            return Step::Hit;
        }
        // Which side was it? The move along one axis alone that is free is the one it keeps; a
        // corner met head on turns both.
        let (x_free, y_free) = (
            !hits(self.pos + V2::new(d.x, 0.0)),
            !hits(self.pos + V2::new(0.0, d.y)),
        );
        let flip = match (x_free, y_free) {
            (true, false) => (false, true),
            (false, true) => (true, false),
            _ => (true, true),
        };
        if flip.0 {
            self.vel.x = -self.vel.x;
        }
        if flip.1 {
            self.vel.y = -self.vel.y;
        }
        self.vel = self.vel * self.keep;
        self.bounces += 1;
        Step::Bounce
    }

    /// Everything solid the next `secs` of flight could meet (saves testing a whole zone in
    /// every step).
    pub fn nearby(&self, secs: f32, solids: &[Rect], out: &mut Vec<Rect>) {
        out.clear();
        let m = (self.vel.length() + self.gravity * secs) * secs + self.radius + 4.0;
        let area = Rect::new(self.pos.x - m, self.pos.y - m, m * 2.0, m * 2.0);
        out.extend(solids.iter().filter(|s| s.intersects(&area)));
    }
}

/// Launch speed at a draw of 0..1.
pub fn launch_speed(def: &RangedDef, draw: f32, full: bool) -> f32 {
    let v = def.speed[0] + (def.speed[1] - def.speed[0]) * draw.clamp(0.0, 1.0);
    if full {
        v * def.special.speed_pct / 100.0
    } else {
        v
    }
}

/// Damage of a hit, percent of the weapon's own (special power comes on top): how far it was
/// drawn, how far it flew (`reach` stretches the distances as it does the range), its bounces,
/// and whether it was loosed in the air or out of a dash.
pub fn damage_pct(
    def: &RangedDef,
    draw: f32,
    fleet: bool,
    reach: f32,
    travelled: f32,
    bounces: u8,
) -> i32 {
    let mut pct =
        def.min_power_pct as f32 + (100 - def.min_power_pct) as f32 * draw.clamp(0.0, 1.0);
    let (far, range) = (def.far * reach, def.range * reach);
    if travelled < def.near {
        pct *= def.near_pct as f32 / 100.0;
    } else if travelled > far && range > far {
        let k = ((travelled - far) / (range - far)).min(1.0);
        pct *= 1.0 - k * (100 - def.far_pct) as f32 / 100.0;
    }
    if def.sweet_pct > 0 && travelled >= def.sweet_from {
        pct *= def.sweet_pct as f32 / 100.0;
    }
    pct *= 1.0 + f32::from(bounces) * def.bounce_damage_pct as f32 / 100.0;
    if fleet {
        pct *= 1.0 + def.fleet_pct as f32 / 100.0;
    }
    pct.round() as i32
}

/// How a shot ended (`GameEvent::ShotEnded::how`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum End {
    /// Flew its range (or its shooter put the weapon away).
    Spent = 0,
    /// Rock, floor, a closed gate.
    Solid = 1,
    Foe = 2,
    /// Turned by a guard.
    Shield = 3,
    /// Met an enemy projectile: both gone.
    Projectile = 4,
}

impl End {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => End::Solid,
            2 => End::Foe,
            3 => End::Shield,
            4 => End::Projectile,
            _ => End::Spent,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            End::Spent => "spent",
            End::Solid => "solid",
            End::Foe => "foe",
            End::Shield => "shield",
            End::Projectile => "projectile",
        }
    }
}

/// Row of an angled sheet (`a0`..`a90`) for flight direction `v` out of `rows` evenly spaced
/// ones, and the mirroring (x, y) that turns it the rest of the way.
pub fn angle_row(v: V2, rows: &[&'static str]) -> (&'static str, [f32; 2]) {
    let up = v.y.abs().atan2(v.x.abs()).to_degrees();
    let n = rows.len().max(2) - 1;
    let i = (up / 90.0 * n as f32).round() as usize;
    let flip = [
        if v.x < 0.0 { -1.0 } else { 1.0 },
        if v.y > 0.0 { -1.0 } else { 1.0 },
    ];
    (rows.get(i.min(n)).copied().unwrap_or(""), flip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::stats::base_stats;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn every_ranged_class_has_data() {
        for c in WeaponClass::ALL {
            assert_eq!(ranged(c).is_some(), c.is_ranged(), "{c:?}");
        }
    }

    fn tune(c: WeaponClass) -> Tune {
        Tune::new(c, &CombatProfile::new(&base_stats(), Some(c)), 1.0, 0.15)
    }

    fn rig(c: WeaponClass) -> (&'static RangedDef, Tune, Shooter) {
        let t = tune(c);
        (ranged(c).unwrap(), t, Shooter::new(t.capacity))
    }

    fn hold(pressed: bool) -> Trigger {
        Trigger {
            pressed,
            held: true,
            free: true,
            ..Trigger::default()
        }
    }

    const IDLE: Trigger = Trigger {
        pressed: false,
        held: false,
        rapid: false,
        free: true,
        dashed: false,
        still: false,
    };

    /// Holds for `secs`, then lets go: everything loosed.
    fn press_for(s: &mut Shooter, d: &RangedDef, t: &Tune, secs: f32) -> Vec<Loose> {
        let mut out = Vec::new();
        out.extend(s.step(d, t, hold(true), DT).loose);
        for _ in 0..(secs / DT) as usize {
            out.extend(s.step(d, t, hold(false), DT).loose);
        }
        out.extend(s.step(d, t, IDLE, DT).loose);
        out
    }

    #[test]
    fn the_bow_shoots_on_the_press_and_draws_when_held() {
        let (d, t, mut s) = rig(WeaponClass::Bow);
        let tap = press_for(&mut s, d, &t, 0.05);
        assert_eq!(tap.len(), 1);
        assert!(!tap[0].full && !tap[0].last && tap[0].draw == 1.0);
        for _ in 0..240 {
            s.step(d, &t, IDLE, DT);
        }
        // Held: the arrow of the press, then the Fantail on letting go.
        let held = press_for(&mut s, d, &t, d.draw_secs + 0.1);
        assert_eq!(held.len(), 2, "{held:?}");
        assert!(held[1].full && held[1].count == 3);
        // (One of five, and what the quiver handed back during the draw.)
        assert!((1..=2).contains(&s.quiver.cur));
        // With one arrow left the Fantail is one arrow.
        let more = press_for(&mut s, d, &t, 0.0);
        assert!(more.is_empty(), "still on the cooldown");
    }

    #[test]
    fn an_early_press_waits_its_turn() {
        let (d, t, mut s) = rig(WeaponClass::Bow);
        assert!(s.step(d, &t, hold(true), DT).loose.is_some());
        let mut at = Vec::new();
        for i in 1..40 {
            // Pressed again 0.1 s before the weapon is ready.
            let press = i == ((t.cooldown - 0.1) / DT) as i32;
            let tr = Trigger {
                pressed: press,
                held: press,
                ..IDLE
            };
            if s.step(d, &t, tr, DT).loose.is_some() {
                at.push(i as f32 * DT);
            }
        }
        assert_eq!(at.len(), 1);
        assert!((at[0] - t.cooldown).abs() < 0.03, "{at:?}");
    }

    #[test]
    fn a_held_stick_shoots_at_the_weapons_pace() {
        let (d, t, mut s) = rig(WeaponClass::Bow);
        let tr = Trigger {
            rapid: true,
            ..hold(false)
        };
        let n = (0..60)
            .filter(|_| s.step(d, &t, tr, DT).loose.is_some_and(|l| !l.full))
            .count();
        assert_eq!(n, 4, "one second at {} s", t.cooldown);
    }

    #[test]
    fn the_quiver_empties_clicks_and_refills() {
        let (d, t, mut s) = rig(WeaponClass::Bow);
        let mut lasts = Vec::new();
        for _ in 0..5 {
            for l in press_for(&mut s, d, &t, 0.0) {
                lasts.push(l.last);
            }
            s.cooldown = 0.0;
        }
        assert_eq!(lasts, [false, false, false, false, true]);
        assert_eq!(s.quiver.cur, 0);
        let ev = s.step(d, &t, hold(true), DT);
        assert!(ev.empty && ev.loose.is_none());
        // Nothing for the delay, then one at a time.
        let mut secs = 0.0;
        while s.quiver.cur == 0 {
            s.step(d, &t, IDLE, DT);
            secs += DT;
        }
        let want = d.refill_delay + d.refill_secs;
        assert!((secs - want).abs() < 0.1, "{secs} for {want}");
        // A dash hands one over at once.
        let ev = s.step(
            d,
            &t,
            Trigger {
                dashed: true,
                free: false,
                ..IDLE
            },
            DT,
        );
        assert!(ev.refilled);
        assert_eq!(s.quiver.cur, 2);
        for _ in 0..600 {
            s.step(d, &t, IDLE, DT);
        }
        assert_eq!((s.quiver.cur, s.quiver.progress), (5, 0.0));
        assert_eq!(s.quiver.give(3), 0, "never over the top");
    }

    #[test]
    fn only_a_quiver_that_was_full_ends_in_a_finisher() {
        let (d, t, mut s) = rig(WeaponClass::Bow);
        let shoot = |s: &mut Shooter| {
            s.cooldown = 0.0;
            press_for(s, d, &t, 0.0)[0].last
        };
        let run: Vec<bool> = (0..5).map(|_| shoot(&mut s)).collect();
        assert_eq!(run, [false, false, false, false, true]);
        // Each arrow shot as it comes back: the last one there is, but no finisher.
        for _ in 0..6 {
            while s.quiver.cur == 0 {
                s.step(d, &t, IDLE, DT);
            }
            assert!(!shoot(&mut s));
        }
        // Full again, down to one, two come back, shot again: still that quiver's last.
        while s.quiver.cur < 5 {
            s.step(d, &t, IDLE, DT);
        }
        assert!((0..4).all(|_| !shoot(&mut s)));
        s.quiver.give(2);
        assert!(!shoot(&mut s) && !shoot(&mut s) && shoot(&mut s));
        // Emptied by the Fantail: that was its end.
        s.quiver.give(5);
        assert!(s.quiver.armed);
        s.quiver.take(5, d);
        s.quiver.give(1);
        assert!(!shoot(&mut s));
        // One shot at a time has none.
        let (d, t, mut s) = rig(WeaponClass::Arbalest);
        assert!(!press_for(&mut s, d, &t, 0.0)[0].last);
    }

    #[test]
    fn standing_still_cranks_the_arbalest_faster() {
        let secs = |still: bool| {
            let (d, t, mut s) = rig(WeaponClass::Arbalest);
            press_for(&mut s, d, &t, 0.2);
            let mut n = 0;
            while s.quiver.cur == 0 {
                s.step(d, &t, Trigger { still, ..IDLE }, DT);
                n += 1;
            }
            n as f32 * DT
        };
        assert!(secs(true) < secs(false) * 0.8);
    }

    #[test]
    fn drawn_weapons_loose_on_the_release_by_their_draw() {
        for c in [WeaponClass::Arbalest, WeaponClass::Sling] {
            let (d, t, mut s) = rig(c);
            let half = press_for(&mut s, d, &t, d.draw_secs / 2.0);
            assert_eq!(half.len(), 1, "{c:?}");
            assert!(!half[0].full && (0.4..0.65).contains(&half[0].draw));
            for _ in 0..600 {
                s.step(d, &t, IDLE, DT);
            }
            let full = press_for(&mut s, d, &t, d.draw_secs + 0.05);
            assert!(full.len() == 1 && full[0].full && full[0].count == 1);
            // Held right through the refill: the next draw starts by itself.
            for _ in 0..600 {
                s.step(d, &t, IDLE, DT);
            }
            while s.quiver.cur > 0 {
                press_for(&mut s, d, &t, 0.0);
                s.cooldown = 0.0;
            }
            let mut began = false;
            for _ in 0..180 {
                began |= s.step(d, &t, hold(false), DT).began;
            }
            assert!(began, "{c:?}");
        }
    }

    #[test]
    fn a_blow_or_a_dash_breaks_the_draw_without_a_shot() {
        for c in WeaponClass::RANGED {
            let (d, t, mut s) = rig(c);
            s.step(d, &t, hold(true), DT);
            for _ in 0..60 {
                s.step(d, &t, hold(false), DT);
            }
            assert!(s.full(d), "{c:?}");
            let left = s.quiver.cur;
            let blow = Trigger {
                free: false,
                ..hold(false)
            };
            let ev = s.step(d, &t, blow, DT);
            assert!(ev.broke && ev.loose.is_none());
            assert_eq!(s.draw(d), None);
            let ev = s.step(d, &t, IDLE, DT);
            assert!(ev.loose.is_none(), "{c:?}: let go after the break");
            assert_eq!(s.quiver.cur, left);
        }
    }

    #[test]
    fn nothing_comes_back_during_a_draw() {
        for c in [WeaponClass::Arbalest, WeaponClass::Sling] {
            let (d, mut t, _) = rig(c);
            t.capacity = 3;
            let mut s = Shooter::new(3);
            press_for(&mut s, d, &t, 0.0);
            for _ in 0..600 {
                s.step(d, &t, hold(false), DT);
            }
            assert_eq!(s.quiver.cur, 2, "{c:?}: held the whole time");
            press_for(&mut s, d, &t, 0.0);
            for _ in 0..600 {
                s.step(d, &t, IDLE, DT);
            }
            assert_eq!(s.quiver.cur, 3, "{c:?}");
        }
    }

    #[test]
    fn a_bigger_quiver_and_faster_hands_come_from_the_tree() {
        let b = crate::logic::kit::relic::Bonuses {
            combo_extra: 1,
            swing_speed_pct: 20,
            reach_pct: 30,
            ..Default::default()
        };
        let c = WeaponClass::Bow;
        let p = CombatProfile::new(&base_stats(), Some(c)).with_bonuses(&b);
        let t = Tune::new(c, &p, 1.0, 0.15);
        assert_eq!(t.capacity, 6);
        assert!((t.rate - 1.25).abs() < 0.01 && (t.reach - 1.3).abs() < 0.01);
        let plain = tune(c);
        assert_eq!((plain.rate, plain.reach), (1.0, 1.0));
    }

    #[test]
    fn eight_ways_from_the_keys() {
        let a = |x, u, d, f| keys_aim(x, u, d, f, -1);
        assert_eq!(a(0.0, false, false, true), V2::new(-1.0, 0.0));
        assert_eq!(a(1.0, false, false, true), V2::new(1.0, 0.0));
        assert_eq!(a(0.0, true, false, true), V2::new(0.0, -1.0));
        assert_eq!(a(0.0, false, true, false), V2::new(0.0, 1.0));
        assert!(a(1.0, true, false, true).x > 0.7);
        // On the ground straight down is down ahead.
        let d = a(0.0, false, true, true);
        assert!(d.x < -0.7 && d.y > 0.7);
        assert_eq!(a(0.0, true, true, true), V2::new(-1.0, 0.0));
        for (dir, want) in [
            (V2::new(1.0, 0.0), 1),
            (V2::new(-0.7, -0.7), 2),
            (V2::new(0.05, -1.0), 3),
            (V2::new(0.7, 0.7), 4),
            (V2::new(0.0, 1.0), 5),
        ] {
            assert_eq!(pose(dir, 0, WeaponClass::Bow), want);
        }
        assert_eq!(pose(V2::new(1.0, 0.0), 2, WeaponClass::Sling), 0b11_0001);
    }

    #[test]
    fn poses_pick_rows_over_what_the_legs_do() {
        let bow = |d: V2, p| pose(d, p, WeaponClass::Bow);
        let up = V2::new(0.7, -0.7);
        let r = pose_row(AnimState::Idle, bow(up, phase::FULL)).unwrap();
        assert_eq!((r.row, r.frame), ("aim_up", Some(1)));
        let r = pose_row(AnimState::Fall, bow(V2::new(0.0, 1.0), phase::LOOSE)).unwrap();
        assert_eq!(
            (r.row, r.slash, r.frame),
            ("air_low", "slash_down", Some(2))
        );
        let r = pose_row(AnimState::Run, bow(up, 0)).unwrap();
        assert_eq!((r.row, r.frame), ("run_aim_up", None));
        assert_eq!(pose_row(AnimState::Hurt, bow(up, 0)), None);
        assert_eq!(pose_row(AnimState::Idle, 0), None);
        assert_eq!(pose_row(AnimState::Idle, 0xff), None, "junk from the wire");
        // A throw: one frame winding up, three throwing.
        let f: Vec<_> = (0..4)
            .map(|p| {
                let a = pose(up, p, WeaponClass::Sling);
                let r = pose_row(AnimState::Run, a).unwrap();
                assert_eq!(r.row, "slash_up");
                r.frame.unwrap()
            })
            .collect();
        assert_eq!(f, [0, 0, 1, 3]);
    }

    fn fly(f: &mut Flight, dt: f32, solids: &[Rect]) -> Step {
        for _ in 0..10_000 {
            f.add_time(dt);
            while f.due() {
                match f.step(solids) {
                    Step::Fly | Step::Bounce => {}
                    s => return s,
                }
            }
        }
        panic!("never ended");
    }

    #[test]
    fn fast_bolts_never_tunnel() {
        // The thinnest wall there is, met by the fastest shot at any phase of its steps.
        for off in 0..40 {
            let wall = [Rect::new(200.0 + off as f32 * 0.37, -40.0, 2.0, 80.0)];
            let v = V2::new(MAX_SPEED, 0.0);
            let mut f = Flight::new(WeaponClass::Arbalest, true, V2::ZERO, v, 1.0).unwrap();
            assert_eq!(fly(&mut f, 1.0 / 30.0, &wall), Step::Hit);
            assert!(f.pos.x < wall[0].pos.x && f.pos.x > wall[0].pos.x - 8.0);
        }
    }

    #[test]
    fn the_same_flight_at_any_frame_rate() {
        let solids = [
            Rect::new(-100.0, 60.0, 900.0, 32.0),
            Rect::new(240.0, -200.0, 16.0, 300.0),
        ];
        let end = |dt: f32| {
            let v = V2::new(300.0, -120.0);
            let mut f = Flight::new(WeaponClass::Sling, false, V2::ZERO, v, 1.0).unwrap();
            fly(&mut f, dt, &solids);
            (f.pos, f.bounces)
        };
        let a = end(1.0 / 60.0);
        assert_eq!(a, end(1.0 / 144.0));
        assert_eq!(a, end(1.0 / 30.0));
        assert_eq!(a.1, 3);
    }

    #[test]
    fn stones_bounce_off_the_side_they_met() {
        let stone = |pos, vel| Flight::new(WeaponClass::Sling, false, pos, vel, 1.0).unwrap();
        let bounce = |mut f: Flight, solids: &[Rect]| {
            while f.step(solids) != Step::Bounce {
                assert!(f.age < 2.0);
            }
            f
        };
        // A floor laid from tiles: the seams between them don't count as walls.
        let floor: Vec<Rect> = (0..20)
            .map(|i| Rect::new(i as f32 * 16.0, 40.0, 16.0, 16.0))
            .collect();
        for x in 0..32 {
            let f = bounce(
                stone(V2::new(20.0 + x as f32, 20.0), V2::new(260.0, 60.0)),
                &floor,
            );
            assert!(f.vel.x > 0.0 && f.vel.y < 0.0, "{x}: {:?}", f.vel);
        }
        let wall = [Rect::new(80.0, -100.0, 16.0, 200.0)];
        let f = bounce(stone(V2::ZERO, V2::new(260.0, 10.0)), &wall);
        assert!(f.vel.x < 0.0 && f.vel.y > 0.0);
        assert!(!f.touches(&wall), "stays outside");
        // Speed kept: 78 %.
        assert!((f.vel.x + 260.0 * 0.78).abs() < 0.5);
    }

    #[test]
    fn arrows_drop_off_bolts_like_distance_stones_like_bounces() {
        let pct =
            |c, draw, fleet, dist, b| damage_pct(ranged(c).unwrap(), draw, fleet, 1.0, dist, b);
        use WeaponClass::{Arbalest, Bow, Sling};
        assert_eq!(pct(Bow, 1.0, false, 50.0, 0), 100);
        let (bow, arb, sling) = (
            ranged(Bow).unwrap(),
            ranged(Arbalest).unwrap(),
            ranged(Sling).unwrap(),
        );
        assert_eq!(pct(Bow, 1.0, true, 50.0, 0), 100 + bow.fleet_pct);
        assert_eq!(pct(Bow, 1.0, false, bow.range, 0), bow.far_pct);
        assert_eq!(pct(Arbalest, 1.0, false, 30.0, 0), arb.near_pct);
        assert_eq!(pct(Arbalest, 1.0, false, 100.0, 0), 100);
        assert_eq!(pct(Arbalest, 1.0, false, arb.far, 0), arb.sweet_pct);
        assert_eq!(pct(Arbalest, 0.0, false, 100.0, 0), arb.min_power_pct);
        assert_eq!(
            pct(Sling, 1.0, false, 100.0, 2),
            100 + 2 * sling.bounce_damage_pct
        );
    }

    #[test]
    fn the_aim_bends_to_the_nearest_foe_it_can_reach() {
        let t = |id, x, y| Target {
            id,
            center: V2::new(x, y),
            vel: V2::ZERO,
        };
        let side = V2::new(1.0, 0.0);
        let bow = Flight::new(WeaponClass::Bow, false, V2::ZERO, side * 430.0, 1.0).unwrap();
        let foes = [
            t(1, 180.0, 10.0),
            t(2, 120.0, 15.0),
            t(3, 60.0, 50.0),
            t(4, -50.0, 0.0),
        ];
        let a = assist(&bow, side, &foes, &[], AimAssist::Normal).unwrap();
        assert_eq!(a.id, 2, "nearest inside the cone");
        // It really arrives there.
        let mut f = bow.clone();
        f.vel = a.dir * 430.0;
        while f.pos.x < 120.0 {
            f.step(&[]);
        }
        assert!((f.pos.y - 15.0).abs() < 2.0, "{:?}", f.pos);
        // A wall in front of it: the other one, over the wall's edge, or none.
        let wall = [Rect::new(100.0, 8.5, 16.0, 40.0)];
        assert_eq!(
            assist(&bow, side, &foes, &wall, AimAssist::Normal).map(|a| a.id),
            Some(1)
        );
        let wall = [Rect::new(40.0, -80.0, 16.0, 160.0)];
        assert_eq!(assist(&bow, side, &foes, &wall, AimAssist::Normal), None);
        assert_eq!(
            assist(&bow, side, &[t(1, 400.0, 0.0)], &[], AimAssist::Normal),
            None,
            "out of range"
        );
    }

    #[test]
    fn aim_help_is_off_usual_or_wide() {
        let side = V2::new(1.0, 0.0);
        let bow = Flight::new(WeaponClass::Bow, false, V2::ZERO, side * 430.0, 1.0).unwrap();
        let bent = |x, y, help| {
            let foe = Target {
                id: 1,
                center: V2::new(x, y),
                vel: V2::ZERO,
            };
            assist(&bow, side, &[foe], &[], help).is_some()
        };
        assert!(!bent(120.0, 15.0, AimAssist::Off));
        assert!(bent(120.0, 15.0, AimAssist::Normal));
        assert!(!bent(120.0, 50.0, AimAssist::Normal));
        assert!(bent(120.0, 50.0, AimAssist::Strong));
        assert!(!bent(-120.0, 0.0, AimAssist::Strong), "never backwards");
    }

    #[test]
    fn the_sling_is_thrown_over_what_it_aims_at() {
        let side = V2::new(-1.0, 0.0);
        let foe = Target {
            id: 7,
            center: V2::new(-150.0, 8.0),
            vel: V2::ZERO,
        };
        let s = Flight::new(WeaponClass::Sling, false, V2::ZERO, side * 380.0, 1.0).unwrap();
        let a = assist(&s, side, &[foe], &[], AimAssist::Normal).unwrap();
        assert!(a.dir.y < -0.2, "lobbed: {:?}", a.dir);
        let mut f = s.clone();
        f.vel = a.dir * 380.0;
        while f.pos.x > -150.0 {
            f.step(&[]);
        }
        assert!((f.pos.y - 8.0).abs() < 3.0, "{:?}", f.pos);
        // Too weak a throw to get there: no help.
        let weak = Flight::new(WeaponClass::Sling, false, V2::ZERO, side * 210.0, 1.0).unwrap();
        assert_eq!(assist(&weak, side, &[foe], &[], AimAssist::Normal), None);
    }

    #[test]
    fn hostile_shots_are_refused() {
        let id = super::super::coop::weapon_class(Some(WeaponClass::Bow));
        assert!(Flight::remote(id, [0.0; 2], [400.0, 0.0]).is_some_and(|f| !f.full));
        assert!(Flight::remote(id | 0x80, [0.0; 2], [400.0, 0.0]).is_some_and(|f| f.full));
        for (shot, pos, vel) in [
            (id, [f32::NAN, 0.0], [400.0, 0.0]),
            (id, [0.0; 2], [f32::INFINITY, 0.0]),
            (id, [0.0; 2], [1.0e9, 0.0]),
            (id, [0.0; 2], [1100.0, 1100.0]),
            (id, [0.0; 2], [0.0, 0.0]),
            (id, [1.0e30, 0.0], [400.0, 0.0]),
            (1, [0.0; 2], [400.0, 0.0]),
            (99, [0.0; 2], [400.0, 0.0]),
        ] {
            assert!(
                Flight::remote(shot, pos, vel).is_none(),
                "{shot} {pos:?} {vel:?}"
            );
        }
        assert_eq!(End::from_u8(200), End::Spent);
    }

    #[test]
    fn splinters_fan_out_the_same_everywhere() {
        let all: Vec<_> = (0..5)
            .map(|i| Flight::splinter(V2::new(3.0, 4.0), i, 5).unwrap())
            .collect();
        assert!(all[0].vel.x < 0.0 && all[4].vel.x > 0.0);
        assert!(all.iter().all(|f| f.vel.y < 0.0 && f.shard));
    }

    #[test]
    fn angled_sheets_mirror_the_rest_of_the_circle() {
        const R: [&str; 5] = ["a0", "a22", "a45", "a67", "a90"];
        assert_eq!(angle_row(V2::new(1.0, 0.0), &R), ("a0", [1.0, 1.0]));
        assert_eq!(angle_row(V2::new(-1.0, -1.0), &R), ("a45", [-1.0, 1.0]));
        assert_eq!(angle_row(V2::new(0.0, 1.0), &R), ("a90", [1.0, -1.0]));
        assert_eq!(
            angle_row(V2::new(0.4, -1.0), &["a0", "a45", "a90"]).0,
            "a90"
        );
    }
}
