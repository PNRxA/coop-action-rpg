//! The focuses (wisplamp, spindle, censer): their data (`godot/data/magic.json`), the glow, the
//! casts and the lights they leave. Rules: docs/MAGIC.md.
//! Engine-free; the session glue is `nodes/game/magic.rs`.

use std::sync::OnceLock;

use serde::Deserialize;

use super::access::AimAssist;
use super::enemy_ai::footing::segment_hits;
use super::hands::{Body, LOOSE_AT};
use super::math::{Rect, V2};
use super::ranged::{Flight, Step, angle_between, turned};
use super::stats::{CombatProfile, WeaponClass};

pub const MAGIC_EMBEDDED: &str = include_str!("../../../../godot/data/magic.json");

/// The meter's top: here the focus gutters.
pub const MAX_GLOW: f32 = 100.0;
/// `PlayerState::glow` of a guttered focus.
pub const GUTTERED: u8 = 255;

/// The glow, the same for every family.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct GlowDef {
    /// Points lost per second, from `cool_delay` after the last cast on.
    pub cool: f32,
    pub cool_delay: f32,
    /// From here on every cast does `bright_pct` more.
    pub bright_from: f32,
    pub bright_pct: i32,
    /// How long a focus that reached the top stays dark.
    pub gutter_secs: f32,
    /// What casting an ability draws off, and a light of ours being struck out.
    pub ability_vent: f32,
    pub strike_vent: f32,
    /// Strength of a special poured from an empty glow, percent (100 from a full one).
    pub special_floor_pct: f32,
}

/// The mark a focus's hits leave (`statuses.json` `limned`: how much more the blow does).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct LimnDef {
    pub secs: f32,
    /// A foe whose light was struck out can't be limned again for this long.
    pub again_secs: f32,
}

/// One family.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct FocusDef {
    /// Glow of one cast, and per second while the wisp is out.
    pub glow: f32,
    pub glow_per_sec: f32,
    /// Holding attack this long charges the special (0: the family has another way).
    pub charge_secs: f32,
    /// Damage of the cast's own hit, percent.
    pub cast_pct: i32,
    pub speed: f32,
    pub gravity: f32,
    pub radius: f32,
    /// How far a needle flies, a wisp strays from its lamp; a coal's path.
    pub range: f32,
    pub assist_deg: f32,
    /// A level throw leaves this much upwards.
    pub loft_deg: f32,
    /// Wisp: how fast it turns, how soon it can strike the same foe again, its shortest trip.
    pub turn_deg: f32,
    pub again_secs: f32,
    pub least_secs: f32,
    /// How long a knot or a smoulder lasts.
    pub light_secs: f32,
    /// Knots: the share of a needle's damage every other knotted foe takes.
    pub echo_pct: i32,
    /// Smoulders: half their width, time between bites, damage of a bite, what each further
    /// smoulder under the same foe adds.
    pub light_radius: f32,
    pub tick_secs: f32,
    pub tick_pct: i32,
    pub more_pct: i32,
    /// What one of its hits counts towards a boss's stagger, percent of a melee blow.
    pub stagger_pct: u8,
}

/// A family with the glow and the mark: what `magic_build::tuned` hands out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagicDef {
    pub glow: GlowDef,
    pub limn: LimnDef,
    pub focus: FocusDef,
}

#[derive(Deserialize)]
struct MagicFile {
    glow: GlowDef,
    limn: LimnDef,
    wisplamp: FocusDef,
    spindle: FocusDef,
    censer: FocusDef,
}

pub fn parse(text: &str) -> Result<[MagicDef; 3], String> {
    let f: MagicFile = serde_json::from_str(text).map_err(|e| format!("magic.json: {e}"))?;
    Ok([f.wisplamp, f.spindle, f.censer].map(|focus| MagicDef {
        glow: f.glow,
        limn: f.limn,
        focus,
    }))
}

/// A family's data; `None` for classes that aren't focuses.
pub fn magic(c: WeaponClass) -> Option<&'static MagicDef> {
    static CATALOG: OnceLock<[MagicDef; 3]> = OnceLock::new();
    let i = WeaponClass::MAGIC.iter().position(|m| *m == c)?;
    Some(&CATALOG.get_or_init(|| parse(MAGIC_EMBEDDED).expect("embedded magic.json parses"))[i])
}

// ---------------------------------------------------------------------------------------------
// The mark, on the wire
// ---------------------------------------------------------------------------------------------

/// Flags in the status byte of a hit (`EntityHitStatus::status`): it limns the foe / it strikes
/// its light out. The low bits are the status it carries itself, [`NO_STATUS`] for none.
pub const LIMNS: u8 = 0x80;
pub const STRIKES: u8 = 0x40;
pub const NO_STATUS: u8 = 0x3f;

/// (the status it carries, limns, strikes) of a hit's status byte.
pub fn split_status(b: u8) -> (Option<u8>, bool, bool) {
    let st = b & NO_STATUS;
    (
        (st != NO_STATUS).then_some(st),
        b & LIMNS != 0,
        b & STRIKES != 0,
    )
}

// ---------------------------------------------------------------------------------------------
// Glow
// ---------------------------------------------------------------------------------------------

/// How hot the focus is. Casting heats it; near the top it is bright (more damage), at the top
/// it goes out for a while.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Glow {
    pub cur: f32,
    /// Seconds until it can cast again.
    pub dark: f32,
    delay: f32,
}

impl Glow {
    pub fn out(&self) -> bool {
        self.dark > 0.0
    }

    pub fn bright(&self, d: &GlowDef) -> bool {
        !self.out() && self.cur >= d.bright_from
    }

    /// Damage of a cast made now, percent.
    pub fn damage_pct(&self, d: &GlowDef) -> i32 {
        100 + if self.bright(d) { d.bright_pct } else { 0 }
    }

    /// Strength of a special poured out now, 0..1.
    pub fn strength(&self, d: &GlowDef) -> f32 {
        let floor = d.special_floor_pct / 100.0;
        floor + (1.0 - floor) * (self.cur / MAX_GLOW).clamp(0.0, 1.0)
    }

    /// Heats it; true when that puts it out.
    pub fn add(&mut self, n: f32, d: &GlowDef) -> bool {
        if self.out() || n <= 0.0 {
            return false;
        }
        self.cur += n;
        self.delay = d.cool_delay;
        if self.cur < MAX_GLOW {
            return false;
        }
        self.cur = MAX_GLOW;
        self.dark = d.gutter_secs.max(0.1);
        true
    }

    /// Sets it (UI tour): this much, dark for so long; it doesn't cool for a good while.
    pub fn pretend(&mut self, cur: f32, dark: f32) {
        (self.cur, self.dark, self.delay) = (cur, dark, 60.0);
    }

    /// Draws some of it off. (A dark focus has nothing to give.)
    pub fn vent(&mut self, n: f32) {
        if !self.out() {
            self.cur = (self.cur - n).max(0.0);
        }
    }

    pub fn step(&mut self, d: &GlowDef, dt: f32) {
        if self.out() {
            self.dark = (self.dark - dt).max(0.0);
            // (The meter runs down with the darkness, so it says how long it lasts.)
            self.cur = MAX_GLOW * (self.dark / d.gutter_secs.max(0.1)).min(1.0);
            return;
        }
        self.delay -= dt;
        if self.delay <= 0.0 {
            self.cur = (self.cur - d.cool * dt).max(0.0);
        }
    }

    /// `PlayerState::glow`.
    pub fn wire(&self) -> u8 {
        if self.out() {
            GUTTERED
        } else {
            self.cur.clamp(0.0, 100.0) as u8
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Presses to casts
// ---------------------------------------------------------------------------------------------

/// The wielder's numbers a focus scales with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tune {
    /// Lights kept at once.
    pub lights: u8,
    pub cooldown: f32,
    /// How much faster than the plain focus it casts, charges, flies.
    pub rate: f32,
    pub reach: f32,
    /// How long an early press waits.
    pub buffer: f32,
    /// A wisp nobody steers makes for foes within this many px.
    pub nose: f32,
}

impl Tune {
    /// `slow`: the cadence multiplier of statuses (`Controller::attack_time_mul`).
    pub fn new(class: WeaponClass, p: &CombatProfile, slow: f32, buffer: f32) -> Self {
        let base = class.params();
        let cooldown = (p.weapon.cooldown * slow.clamp(0.4, 2.5)).max(0.05);
        Self {
            lights: p.weapon.combo.max(1),
            cooldown,
            rate: base.cooldown / cooldown,
            reach: p.weapon.reach / base.reach,
            buffer,
            nose: SNIFF,
        }
    }

    /// The player's option for help with aiming: a wisp smells foes from farther off.
    pub fn with_help(mut self, help: AimAssist) -> Self {
        if help == AimAssist::Strong {
            self.nose = SNIFF * 2.0;
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Trigger {
    /// The button (or a stick) went down this tick / is down.
    pub pressed: bool,
    pub held: bool,
    /// Cast whenever ready (a stick held over: it has no taps).
    pub rapid: bool,
    /// Free to act: not hurt, staggered, dashing, channelling, in a menu.
    pub free: bool,
    /// Something of ours is lit, so the special has something to work on.
    pub lit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FocusEvents {
    /// A needle or a coal leaves; the wisp leaves its lamp.
    pub cast: bool,
    /// The special, with this strength (0..1), and whether it was poured bright.
    pub special: Option<(f32, bool)>,
    /// The wisp is called home.
    pub recall: bool,
    /// The special is charged and waits for the release.
    pub ready: bool,
    /// The focus just became bright / just went out.
    pub bright: bool,
    pub guttered: bool,
    /// Pressed while it is dark, or a special with nothing lit.
    pub empty: bool,
}

/// Turns presses into casts: cadence, charge, glow.
///
/// - Wisplamp: the wisp is out while attack is held and heats the lamp all the time; let go
///   while it is bright and it bursts, before that it comes home.
/// - Spindle, censer: every press is a cast; keep holding to charge the special, let go.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Focus {
    pub glow: Glow,
    cooldown: f32,
    buffer: f32,
    /// Seconds attack has been held towards the special.
    charge: Option<f32>,
    /// Seconds the wisp has been out.
    out: Option<f32>,
}

impl Focus {
    /// 0..1 while the special is charged.
    pub fn charge(&self, d: &FocusDef) -> Option<f32> {
        self.charge.map(|c| (c / d.charge_secs.max(0.05)).min(1.0))
    }

    pub fn charged(&self, d: &FocusDef) -> bool {
        self.charge(d) == Some(1.0)
    }

    pub fn wisp_out(&self) -> bool {
        self.out.is_some()
    }

    /// A press would cast now.
    pub fn ready(&self) -> bool {
        self.cooldown <= 0.0 && !self.glow.out() && self.out.is_none()
    }

    /// What the options for the hands (`logic/hands.rs`) need to know. A wisplamp is a weapon that
    /// is drawn and let go: the glow is its draw, so held on by itself it bursts in the gold and
    /// never goes dark.
    pub fn in_hand(&self, class: WeaponClass, d: &MagicDef, body: Body) -> Body {
        let lamp = class == WeaponClass::Wisplamp;
        let draw = (lamp && self.wisp_out()).then_some(self.glow.cur / MAX_GLOW);
        Body {
            ready: self.ready(),
            charged: if lamp {
                draw.is_some_and(|d| d >= LOOSE_AT)
            } else {
                self.charged(&d.focus)
            },
            ranged: true,
            draws: lamp,
            draw,
            ..body
        }
    }

    /// An ability was cast, or a light struck out: glow is drawn off.
    pub fn vent(&mut self, n: f32) {
        self.glow.vent(n);
    }

    /// The wisp ended without being called home (too far from its lamp, or what it ate was too
    /// much): the lamp is empty-handed and stops heating; still held, the next one leaves.
    pub fn wisp_lost(&mut self, tune: &Tune) {
        self.out = None;
        self.cooldown = tune.cooldown;
    }

    fn pour(&mut self, d: &GlowDef) -> (f32, bool) {
        let out = (self.glow.strength(d), self.glow.bright(d));
        self.glow.cur = 0.0;
        out
    }

    pub fn step(
        &mut self,
        class: WeaponClass,
        d: &MagicDef,
        tune: &Tune,
        t: Trigger,
        dt: f32,
    ) -> FocusEvents {
        let mut ev = FocusEvents::default();
        let was_bright = self.glow.bright(&d.glow);
        self.glow.step(&d.glow, dt);
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.buffer = (self.buffer - dt).max(0.0);
        if t.pressed {
            self.buffer = tune.buffer.max(dt);
            ev.empty = t.free && self.glow.out();
        }
        if class == WeaponClass::Wisplamp {
            self.lamp(d, tune, t, dt, &mut ev);
        } else {
            self.thrower(d, tune, t, dt, &mut ev);
        }
        ev.bright = !was_bright && self.glow.bright(&d.glow);
        ev
    }

    fn lamp(&mut self, d: &MagicDef, tune: &Tune, t: Trigger, dt: f32, ev: &mut FocusEvents) {
        let f = &d.focus;
        if let Some(secs) = &mut self.out {
            *secs += dt;
            let secs = *secs;
            // (`light_secs_pct` makes a lamp heat slower: `magic_build`.)
            if self.glow.add(f.glow_per_sec * dt, &d.glow) {
                self.out = None;
                self.cooldown = tune.cooldown;
                ev.guttered = true;
            } else if !t.free || (!t.held && secs >= f.least_secs) {
                self.out = None;
                self.cooldown = tune.cooldown;
                // (Knocked out of our hands it only comes home.)
                if t.free && self.glow.bright(&d.glow) {
                    ev.special = Some(self.pour(&d.glow));
                } else {
                    ev.recall = true;
                }
            }
            return;
        }
        if t.free && (t.held || self.buffer > 0.0) && self.ready() {
            self.buffer = 0.0;
            self.out = Some(0.0);
            ev.cast = true;
        }
    }

    fn thrower(&mut self, d: &MagicDef, tune: &Tune, t: Trigger, dt: f32, ev: &mut FocusEvents) {
        let f = &d.focus;
        if !t.free {
            self.charge = None;
            return;
        }
        let was = self.charged(f);
        if !t.held {
            let full = was;
            self.charge = None;
            if full {
                // (Out is out: there is nothing left to pour.)
                if t.lit && !self.glow.out() {
                    ev.special = Some(self.pour(&d.glow));
                    self.cooldown = tune.cooldown;
                    self.buffer = 0.0;
                } else {
                    ev.empty = true;
                }
                return;
            }
        }
        if (self.buffer > 0.0 || t.rapid) && self.ready() {
            self.buffer = 0.0;
            self.cooldown = tune.cooldown;
            ev.cast = true;
            // (The cast that puts it out still leaves.)
            ev.guttered = self.glow.add(f.glow, &d.glow);
        }
        if t.held && !t.rapid {
            let c = self.charge.get_or_insert(0.0);
            *c += dt * tune.rate;
            ev.ready = !was && self.charged(f);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The wisp
// ---------------------------------------------------------------------------------------------

/// The light a wisplamp lets out. Only its caster's client flies it; friends see where it is
/// (`PlayerState::wisp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Wisp {
    pub pos: V2,
    pub vel: V2,
    /// On its way back: straight to the lamp, through everything.
    pub home: bool,
    /// On its way back it went through rock: it can only be let out anew from the lamp.
    pub through: bool,
    pub age: f32,
    /// Foes it struck lately and can't strike yet: (id, seconds).
    tired: Vec<(u32, f32)>,
}

/// Nobody within this many px of the wisp: it flies on.
const SNIFF: f32 = 96.0;
const HOME_SPEED: f32 = 1.7;

impl Wisp {
    pub fn new(pos: V2, dir: V2, d: &FocusDef, tune: &Tune) -> Self {
        Self {
            pos,
            vel: dir.normalized() * (d.speed * tune.rate),
            home: false,
            through: false,
            age: 0.0,
            tired: Vec::new(),
        }
    }

    pub fn rect(&self, d: &FocusDef) -> Rect {
        let r = d.radius;
        Rect::new(self.pos.x - r, self.pos.y - r, r * 2.0, r * 2.0)
    }

    /// Strikes foe `id` unless it just did.
    pub fn strike(&mut self, id: u32, d: &FocusDef, tune: &Tune) -> bool {
        if self.tired.iter().any(|(t, _)| *t == id) {
            return false;
        }
        self.tired.push((id, d.again_secs / tune.rate.max(0.1)));
        true
    }

    /// One tick. `aim`: where it is steered, `None` = by its own nose: to the nearest of `foes`.
    /// False: it is back in the lamp.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        aim: Option<V2>,
        lamp: V2,
        foes: &[V2],
        solids: &[Rect],
        d: &FocusDef,
        tune: &Tune,
        dt: f32,
    ) -> bool {
        self.age += dt;
        self.tired.retain_mut(|(_, t)| {
            *t -= dt;
            *t > 0.0
        });
        let speed = d.speed * tune.rate;
        let back = lamp - self.pos;
        if self.home {
            let step = speed * HOME_SPEED * dt;
            if back.length() <= step + 4.0 {
                return false;
            }
            self.vel = back.normalized() * (speed * HOME_SPEED);
            self.pos += self.vel * dt;
            self.through |= solids.iter().any(|r| r.contains(self.pos));
            return true;
        }
        let mut want = aim.map(V2::normalized).or_else(|| {
            foes.iter()
                .map(|f| *f - self.pos)
                .filter(|v| v.length() < tune.nose)
                .min_by(|a, b| a.length().total_cmp(&b.length()))
                .map(V2::normalized)
        });
        // The leash: at its end only the way back is open.
        let leash = d.range * tune.reach;
        if back.length() > leash {
            let out = want.unwrap_or(self.vel.normalized());
            let b = back.normalized();
            if out.x * b.x + out.y * b.y <= 0.0 {
                want = Some((out + b * 1.6).normalized());
            }
        }
        if let Some(w) = want {
            let turn = d.turn_deg * tune.rate * dt;
            let now = self.vel.normalized();
            let off = angle_between(now, w);
            let dir = if off <= turn {
                w
            } else {
                let side = if now.x * w.y - now.y * w.x < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                turned(now, turn * side)
            };
            self.vel = dir * speed;
        } else if self.vel != V2::ZERO {
            // (A wall took some of its way, never of its speed for good.)
            self.vel = self.vel.normalized() * speed;
        }
        // Walls turn it along themselves, one axis at a time.
        let hit = |p: V2| {
            let r = d.radius * 0.6;
            let c = Rect::new(p.x - r, p.y - r, r * 2.0, r * 2.0);
            solids.iter().any(|s| s.intersects(&c))
        };
        let step = self.vel * dt;
        for s in [V2::new(step.x, 0.0), V2::new(0.0, step.y)] {
            if !hit(self.pos + s) {
                self.pos += s;
            } else if s.x != 0.0 {
                self.vel.x = -self.vel.x * 0.5;
            } else {
                self.vel.y = -self.vel.y * 0.5;
            }
        }
        // (However far it was carried from its lamp, a dash or a fall, it is never lost.)
        if back.length() > leash * 1.6 {
            self.home = true;
        }
        true
    }
}

// ---------------------------------------------------------------------------------------------
// Needles and coals
// ---------------------------------------------------------------------------------------------

/// A needle or a coal in the air. Every client flies it the same way.
#[derive(Debug, Clone, PartialEq)]
pub struct Bolt {
    pub class: WeaponClass,
    pub f: Flight,
    /// A coal that met a wall or a foe: it only falls now.
    pub falling: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoltStep {
    Fly,
    /// A coal came to rest: a smoulder starts here (on the ground).
    Rest(V2),
    /// Stopped by something solid, or flew its range.
    Hit,
    Spent,
}

/// How much further than its plain range a friend's needle may fly.
const REMOTE_REACH: f32 = 1.7;

/// How fast a needle or a coal leaves. A coal goes as far as its arc, so reach is in its throw
/// (distance grows with the square of the speed); a needle's is in its range.
pub fn throw_speed(class: WeaponClass, d: &FocusDef, reach: f32) -> f32 {
    if class == WeaponClass::Censer {
        d.speed * reach.clamp(0.5, 2.0).sqrt()
    } else {
        d.speed
    }
}

impl Bolt {
    pub fn new(class: WeaponClass, pos: V2, vel: V2, reach: f32) -> Option<Self> {
        let d = magic(class)
            .filter(|_| class != WeaponClass::Wisplamp)?
            .focus;
        Some(Self {
            class,
            f: Flight::plain(class, pos, vel, d.gravity, d.radius, d.range * reach),
            falling: false,
        })
    }

    /// Another client's; `None` for anything no honest client sends.
    pub fn remote(class: WeaponClass, pos: [f32; 2], vel: [f32; 2]) -> Option<Self> {
        let sane = |v: [f32; 2], max: f32| v.iter().all(|c| c.is_finite() && c.abs() <= max);
        if !sane(pos, 1.0e5) || !sane(vel, super::ranged::MAX_SPEED) {
            return None;
        }
        let vel = V2::from_arr(vel);
        if vel.length() < 20.0 {
            return None;
        }
        Self::new(class, V2::from_arr(pos), vel, REMOTE_REACH)
    }

    /// It struck a foe: a coal drops at its feet.
    pub fn drop_down(&mut self) {
        self.falling = true;
        self.f.vel = V2::new(0.0, self.f.vel.y.clamp(0.0, 60.0));
    }

    /// One step of `ranged::STEP`. `ledges`: one-way platforms, which only a coal coming down
    /// rests on.
    pub fn step(&mut self, solids: &[Rect], ledges: &[Rect]) -> BoltStep {
        let from = self.f.pos;
        let step = self.f.step(solids);
        if self.class != WeaponClass::Censer {
            return match step {
                Step::Fly | Step::Bounce => BoltStep::Fly,
                Step::Hit => BoltStep::Hit,
                Step::Spent => BoltStep::Spent,
            };
        }
        let r = self.f.radius;
        match step {
            Step::Spent => return BoltStep::Spent,
            Step::Fly | Step::Bounce => {
                if self.f.vel.y <= 0.0 {
                    return BoltStep::Fly;
                }
                let (a, b) = (from.y + r, self.f.pos.y + r);
                let top = ledges
                    .iter()
                    .filter(|l| {
                        let x = self.f.pos.x;
                        x >= l.pos.x && x <= l.pos.x + l.size.x && a <= l.pos.y && b >= l.pos.y
                    })
                    .map(|l| l.pos.y)
                    .min_by(f32::total_cmp);
                return top.map_or(BoltStep::Fly, |y| BoltStep::Rest(V2::new(self.f.pos.x, y)));
            }
            Step::Hit => {}
        }
        // Down on a floor it rests; from a wall or a ceiling it falls.
        if self.f.vel.y > 0.0 {
            let floor = solids
                .iter()
                .filter(|s| {
                    let x = self.f.pos.x;
                    x + r * 0.6 > s.pos.x
                        && x - r * 0.6 < s.pos.x + s.size.x
                        && s.pos.y >= self.f.pos.y
                        && s.pos.y - self.f.pos.y <= r + 6.0
                })
                .map(|s| s.pos.y)
                .min_by(f32::total_cmp);
            if let Some(y) = floor {
                return BoltStep::Rest(V2::new(self.f.pos.x, y));
            }
        }
        if self.falling && self.f.vel.x == 0.0 && self.f.vel.y > 0.0 {
            // (Wedged in a corner nothing can rest on.)
            return BoltStep::Hit;
        }
        self.falling = true;
        self.f.vel = V2::ZERO;
        BoltStep::Fly
    }
}

// ---------------------------------------------------------------------------------------------
// Lights: knots and smoulders
// ---------------------------------------------------------------------------------------------

/// A knot of a spindle's thread, tied to a foe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Knot {
    pub foe: u32,
    pub left: f32,
}

/// Knots whose foe is further than this from the spindle come loose.
pub const THREAD: f32 = 340.0;

/// Ties one more knot to `foe`; at `cap` the oldest is untied for it. A new stitch holds the
/// whole thread anew.
pub fn tie(knots: &mut Vec<Knot>, foe: u32, cap: u8, secs: f32) {
    while knots.len() >= usize::from(cap.max(1)) {
        knots.remove(0);
    }
    knots.push(Knot { foe, left: secs });
    for k in knots {
        k.left = secs;
    }
}

/// (foe, how many knots) in the order they were first tied.
pub fn knotted(knots: &[Knot]) -> Vec<(u32, u8)> {
    let mut out: Vec<(u32, u8)> = Vec::new();
    for k in knots {
        match out.iter_mut().find(|(f, _)| *f == k.foe) {
            Some((_, n)) => *n += 1,
            None => out.push((k.foe, 1)),
        }
    }
    out
}

/// Damage of a Drawtight on a foe with `n` knots while `foes` are tied together, percent of the
/// special's own.
pub fn pull_pct(n: u8, foes: usize) -> i32 {
    i32::from(n) * (100 + 15 * (foes.max(1) as i32 - 1).min(3))
}

/// A patch of burning ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smoulder {
    /// On the ground, its middle.
    pub pos: V2,
    pub left: f32,
}

/// How high a smoulder bites.
const FLAME: f32 = 30.0;

impl Smoulder {
    pub fn rect(&self, radius: f32) -> Rect {
        Rect::new(
            self.pos.x - radius,
            self.pos.y - FLAME,
            radius * 2.0,
            FLAME + 2.0,
        )
    }

    /// A body in its flames, with nothing solid in between.
    pub fn bites(&self, body: &Rect, radius: f32, solids: &[Rect]) -> bool {
        self.rect(radius).intersects(body) && self.sees(body, solids)
    }

    /// Whether the way from its flame to the nearest part of a body is free.
    pub fn sees(&self, body: &Rect, solids: &[Rect]) -> bool {
        let from = self.pos - V2::new(0.0, 8.0);
        sees(from, body, solids)
    }
}

/// The straight way from `from` to the nearest point of `body` meets nothing solid.
pub fn sees(from: V2, body: &Rect, solids: &[Rect]) -> bool {
    let to = body.nearest(from);
    !solids.iter().any(|s| segment_hits(from, to, -0.5, s))
}

/// Damage of `n` smoulders under one foe, percent of one's.
pub fn stacked_pct(n: u8, d: &FocusDef) -> i32 {
    100 + d.more_pct * (i32::from(n.max(1)) - 1)
}

/// What became of a cast (`GameEvent::FocusLit::how`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lit {
    /// Gone: into a wall, out of its range, turned by a guard.
    Gone,
    /// A coal came to rest and smoulders.
    Smoulder,
    /// A needle tied a knot.
    Knot,
    /// Turned aside by a guard.
    Turned,
    /// A smoulder went out.
    Out,
    /// The authority: the light on a limned foe was struck out.
    Struck,
}

impl Lit {
    /// (The high half of the byte is how many lights the caster keeps, with a knot.)
    pub fn from_u8(v: u8) -> Self {
        match v & 15 {
            1 => Lit::Smoulder,
            2 => Lit::Knot,
            3 => Lit::Turned,
            4 => Lit::Out,
            5 => Lit::Struck,
            _ => Lit::Gone,
        }
    }
}

/// The wielded focus as a bot sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Wielded {
    pub class: WeaponClass,
    pub glow: f32,
    pub bright_from: f32,
    pub dark: bool,
    /// 0..1 while charging the special.
    pub charge: Option<f32>,
    pub ready: bool,
    pub lights: u8,
    pub capacity: u8,
    pub wisp: Option<V2>,
    /// Foes with a knot; places that smoulder.
    pub knots: Vec<Knot>,
    pub smoulders: Vec<Smoulder>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::hands::{Hands, Opts};
    use crate::logic::movement::MoveInput;

    const DT: f32 = 1.0 / 60.0;

    fn tune(c: WeaponClass) -> Tune {
        let p = CombatProfile::new(&super::super::stats::base_stats(), Some(c));
        Tune::new(c, &p, 1.0, 0.12)
    }

    fn held() -> Trigger {
        Trigger {
            held: true,
            free: true,
            lit: true,
            ..Trigger::default()
        }
    }

    #[test]
    fn every_focus_has_its_data() {
        for c in WeaponClass::ALL {
            assert_eq!(magic(c).is_some(), c.is_magic(), "{c:?}");
        }
        let g = magic(WeaponClass::Censer).unwrap().glow;
        assert!(g.bright_from < MAX_GLOW && g.special_floor_pct < 100.0);
    }

    #[test]
    fn glow_brightens_gutters_and_comes_back() {
        let d = magic(WeaponClass::Spindle).unwrap().glow;
        let mut g = Glow::default();
        assert_eq!(g.damage_pct(&d), 100);
        assert!(!g.add(d.bright_from, &d));
        assert!(g.bright(&d) && g.damage_pct(&d) > 100);
        assert!(g.strength(&d) < 1.0);
        assert!(g.add(60.0, &d), "over the top");
        assert!(g.out() && !g.bright(&d));
        assert_eq!(g.wire(), GUTTERED);
        assert!(!g.add(50.0, &d), "nothing heats it while dark");
        let mut t = 0.0;
        while g.out() {
            g.step(&d, DT);
            t += DT;
        }
        assert!((t - d.gutter_secs).abs() < 0.05);
        assert_eq!(g.cur, 0.0);
    }

    #[test]
    fn a_lamp_bursts_in_the_gold_and_calls_home_before_it() {
        let c = WeaponClass::Wisplamp;
        let (d, tu) = (magic(c).unwrap(), tune(c));
        let mut f = Focus::default();
        assert!(f.step(c, d, &tu, held(), DT).cast);
        for _ in 0..60 {
            f.step(c, d, &tu, held(), DT);
        }
        let let_go = Trigger {
            held: false,
            ..held()
        };
        assert!(
            f.step(c, d, &tu, let_go, DT).recall,
            "one second is not bright"
        );
        let mut f = Focus::default();
        let mut bright = 0;
        while !f.glow.bright(&d.glow) {
            bright += u8::from(f.step(c, d, &tu, held(), DT).bright);
        }
        assert_eq!(bright, 1);
        let e = f.step(c, d, &tu, let_go, DT);
        assert!(e.special.is_some_and(|(s, b)| s > 0.6 && b));
        assert_eq!(f.glow.cur, 0.0);
        // Held too long it goes out; knocked about it comes home, bright or not.
        let mut f = Focus::default();
        assert!((0..60 * 8).any(|_| f.step(c, d, &tu, held(), DT).guttered));
        let mut f = Focus::default();
        while !f.glow.bright(&d.glow) {
            f.step(c, d, &tu, held(), DT);
        }
        let hurt = Trigger {
            free: false,
            ..held()
        };
        let e = f.step(c, d, &tu, hurt, DT);
        assert!(e.recall && e.special.is_none());
    }

    /// `secs` of play through the options for the hands: casts, specials (bright ones), gutters.
    fn by_hands(c: WeaponClass, o: Opts, held: bool, charge: bool, secs: f32) -> [u32; 4] {
        let (d, tu) = (magic(c).unwrap(), tune(c));
        let (mut f, mut h) = (Focus::default(), Hands::default());
        let mut n = [0; 4];
        for i in 0..(secs / DT) as u32 {
            let raw = MoveInput {
                attack_pressed: held && i == 0,
                attack_held: held,
                ..MoveInput::default()
            };
            let body = f.in_hand(c, d, Body::default());
            let m = h.step(o, raw, charge && i == 0, body, DT);
            let t = Trigger {
                pressed: m.attack_pressed,
                held: m.attack_held || m.attack_pressed,
                free: true,
                lit: true,
                ..Trigger::default()
            };
            let e = f.step(c, d, &tu, t, DT);
            n[0] += u32::from(e.cast);
            n[1] += u32::from(e.special.is_some());
            n[2] += u32::from(e.special.is_some_and(|(_, bright)| bright));
            n[3] += u32::from(e.guttered);
        }
        n
    }

    #[test]
    fn a_focus_can_be_played_without_holds_and_without_mashing() {
        let auto = Opts {
            hold_attack: true,
            ..Opts::default()
        };
        let lamp = WeaponClass::Wisplamp;
        // "Hold to keep attacking": wisp after wisp, each burst in the gold, never dark.
        let [casts, specials, bright, dark] = by_hands(lamp, auto, true, false, 15.0);
        assert!(casts >= 3 && specials >= 3, "{casts} {specials}");
        assert_eq!((specials, dark), (bright, 0));
        assert_eq!(by_hands(lamp, Opts::default(), true, false, 15.0)[1], 0);
        // One press of "Charged attack": one wisp that bursts by itself.
        assert_eq!(
            by_hands(lamp, Opts::default(), false, true, 15.0),
            [1, 1, 1, 0]
        );
        for c in [WeaponClass::Spindle, WeaponClass::Censer] {
            let [casts, specials, ..] = by_hands(c, auto, true, false, 2.0);
            assert!(casts >= 4 && specials == 0, "{c:?}: {casts} {specials}");
            assert_eq!(by_hands(c, Opts::default(), true, false, 2.0)[0], 1);
            let [casts, specials, ..] = by_hands(c, Opts::default(), false, true, 5.0);
            assert_eq!((casts, specials), (0, 1), "{c:?}");
        }
    }

    #[test]
    fn a_wisp_smells_farther_with_strong_aim_help() {
        let c = WeaponClass::Wisplamp;
        let d = magic(c).unwrap();
        let foe = V2::new(20.0, -140.0);
        let ends = |help| {
            let tu = tune(c).with_help(help);
            let mut w = Wisp::new(V2::ZERO, V2::new(1.0, 0.0), &d.focus, &tu);
            (0..60).any(|_| {
                w.step(None, V2::ZERO, &[foe], &[], &d.focus, &tu, DT);
                (foe - w.pos).length() < 12.0
            })
        };
        assert!(ends(AimAssist::Strong));
        assert!(!ends(AimAssist::Normal));
        assert!(!ends(AimAssist::Off));
    }

    #[test]
    fn presses_cast_and_a_hold_charges_the_special() {
        for c in [WeaponClass::Spindle, WeaponClass::Censer] {
            let (d, tu) = (magic(c).unwrap(), tune(c));
            let mut f = Focus::default();
            let press = Trigger {
                pressed: true,
                ..held()
            };
            assert!(f.step(c, d, &tu, press, DT).cast, "{c:?}");
            let mut ready = 0;
            for _ in 0..60 {
                let e = f.step(c, d, &tu, held(), DT);
                assert!(!e.cast, "holding never repeats");
                ready += u8::from(e.ready);
            }
            assert_eq!(ready, 1);
            let e = f.step(
                c,
                d,
                &tu,
                Trigger {
                    held: false,
                    ..held()
                },
                DT,
            );
            assert!(e.special.is_some(), "{c:?}");
            // With nothing lit it clicks and keeps its glow.
            f.step(c, d, &tu, press, DT);
            for _ in 0..40 {
                f.step(c, d, &tu, held(), DT);
            }
            let dark = Trigger {
                held: false,
                lit: false,
                ..held()
            };
            let e = f.step(c, d, &tu, dark, DT);
            assert!(e.empty && e.special.is_none());
        }
    }

    #[test]
    fn a_cast_that_puts_it_out_takes_the_special_with_it() {
        for c in [WeaponClass::Spindle, WeaponClass::Censer] {
            let (d, tu) = (magic(c).unwrap(), tune(c));
            let mut f = Focus::default();
            f.glow.cur = 95.0;
            let press = Trigger {
                pressed: true,
                ..held()
            };
            assert!(f.step(c, d, &tu, press, DT).guttered, "{c:?}");
            for _ in 0..40 {
                f.step(c, d, &tu, held(), DT);
            }
            let let_go = Trigger {
                held: false,
                ..held()
            };
            let e = f.step(c, d, &tu, let_go, DT);
            assert!(e.empty && e.special.is_none() && f.glow.out(), "{c:?}");
        }
    }

    #[test]
    fn hammering_the_button_puts_it_out_but_a_measured_hand_does_not() {
        for c in [WeaponClass::Spindle, WeaponClass::Censer] {
            let (d, tu) = (magic(c).unwrap(), tune(c));
            let run = |every: u32| {
                let mut f = Focus::default();
                (0..60 * 20).any(|i| {
                    let t = Trigger {
                        pressed: i % every == 0,
                        ..held()
                    };
                    let t = Trigger {
                        held: t.pressed,
                        ..t
                    };
                    f.step(c, d, &tu, t, DT).guttered
                })
            };
            assert!(run(4), "{c:?}");
            assert!(!run(75), "{c:?}");
        }
    }

    #[test]
    fn the_wisp_is_steered_stays_out_of_rock_and_comes_home() {
        let c = WeaponClass::Wisplamp;
        let (d, tu) = (magic(c).unwrap().focus, tune(c));
        let wall = [Rect::new(100.0, -200.0, 20.0, 400.0)];
        let mut w = Wisp::new(V2::ZERO, V2::new(1.0, 0.0), &d, &tu);
        for i in 0..240 {
            let aim = [V2::new(1.0, 0.0), V2::new(0.0, -1.0), V2::new(1.0, 1.0)][i / 80];
            assert!(w.step(Some(aim), V2::ZERO, &[], &wall, &d, &tu, DT));
            assert!(w.pos.x < 100.0, "{:?}", w.pos);
            assert!(w.pos.length() < d.range * 1.6, "{:?}", w.pos);
        }
        // By itself it goes round and round a foe.
        let foe = V2::new(-60.0, 0.0);
        let mut near = 0;
        let mut w = Wisp::new(V2::ZERO, V2::new(-1.0, 0.0), &d, &tu);
        for _ in 0..240 {
            w.step(None, V2::ZERO, &[foe], &[], &d, &tu, DT);
            if (w.pos - foe).length() < 14.0 && w.strike(7, &d, &tu) {
                near += 1;
            }
        }
        assert!((3..=10).contains(&near), "{near}");
        // Turned loose between two walls it keeps its speed.
        let walls = [
            Rect::new(40.0, -50.0, 16.0, 100.0),
            Rect::new(-56.0, -50.0, 16.0, 100.0),
        ];
        let mut loose = Wisp::new(V2::ZERO, V2::new(1.0, 0.0), &d, &tu);
        for _ in 0..300 {
            loose.step(None, V2::ZERO, &[], &walls, &d, &tu, DT);
        }
        assert!(loose.vel.length() >= d.speed * 0.45, "{:?}", loose.vel);
        w.home = true;
        assert!((0..120).any(|_| !w.step(None, V2::ZERO, &[], &wall, &d, &tu, DT)));
    }

    #[test]
    fn a_lamp_whose_wisp_is_gone_stops_heating() {
        let c = WeaponClass::Wisplamp;
        let (d, t) = (magic(c).unwrap(), tune(c));
        let mut f = Focus::default();
        assert!(f.step(c, d, &t, held(), DT).cast);
        for _ in 0..60 {
            f.step(c, d, &t, held(), DT);
        }
        let hot = f.glow.cur;
        assert!(hot > 10.0);
        f.wisp_lost(&t);
        assert!(!f.wisp_out());
        let e = f.step(c, d, &t, held(), DT);
        assert!(!e.cast && !e.recall && e.special.is_none());
        assert!(f.glow.cur <= hot);
        // Held on, another one leaves once the lamp is ready.
        assert!((0..60).any(|_| f.step(c, d, &t, held(), DT).cast));
    }

    #[test]
    fn coals_come_to_rest_on_floors_and_ledges() {
        let c = WeaponClass::Censer;
        let floor = [
            Rect::new(-400.0, 100.0, 800.0, 32.0),
            Rect::new(60.0, 0.0, 16.0, 100.0),
        ];
        let fly = |vel: V2, ledges: &[Rect]| {
            let mut b = Bolt::new(c, V2::ZERO, vel, 1.0).unwrap();
            for _ in 0..2400 {
                match b.step(&floor, ledges) {
                    BoltStep::Fly => {}
                    s => return s,
                }
            }
            panic!("never came down");
        };
        assert!(matches!(fly(V2::new(-150.0, -100.0), &[]), BoltStep::Rest(p) if p.y == 100.0));
        // Off a wall it falls straight down.
        let BoltStep::Rest(p) = fly(V2::new(300.0, 0.0), &[]) else {
            panic!("no rest");
        };
        assert!(p.y == 100.0 && p.x < 60.0 && p.x > 40.0, "{p:?}");
        let ledge = [Rect::new(-200.0, 40.0, 200.0, 4.0)];
        assert!(matches!(fly(V2::new(-60.0, -50.0), &ledge), BoltStep::Rest(p) if p.y == 40.0));
        assert!(Bolt::new(WeaponClass::Wisplamp, V2::ZERO, V2::ZERO, 1.0).is_none());
        assert!(Bolt::remote(c, [f32::NAN, 0.0], [100.0, 0.0]).is_none());
        assert!(Bolt::remote(c, [0.0, 0.0], [9000.0, 0.0]).is_none());
    }

    #[test]
    fn reach_throws_coals_and_needles_further() {
        let far = |c: WeaponClass, reach: f32| {
            let d = &magic(c).unwrap().focus;
            let dir = turned(V2::new(1.0, 0.0), -d.loft_deg);
            let v = dir * throw_speed(c, d, reach);
            let mut b = Bolt::new(c, V2::new(0.0, -15.0), v, reach).unwrap();
            let floor = [Rect::new(-50.0, 0.0, 2000.0, 32.0)];
            while b.step(&floor, &[]) == BoltStep::Fly {}
            b.f.pos.x
        };
        for c in [WeaponClass::Spindle, WeaponClass::Censer] {
            let more = far(c, 1.2) / far(c, 1.0);
            assert!((1.12..1.25).contains(&more), "{c:?}: x{more}");
        }
    }

    #[test]
    fn smoulders_do_not_bite_through_rock() {
        let s = Smoulder {
            pos: V2::new(0.0, 100.0),
            left: 1.0,
        };
        let foe = Rect::new(12.0, 80.0, 16.0, 20.0);
        assert!(s.bites(&foe, 26.0, &[]));
        assert!(!s.bites(&foe, 26.0, &[Rect::new(5.0, 0.0, 4.0, 100.0)]));
        assert!(!s.bites(&Rect::new(40.0, 80.0, 16.0, 20.0), 26.0, &[]));
    }

    #[test]
    fn knots_move_to_the_newest_foe() {
        let mut k = Vec::new();
        for foe in [1, 1, 2, 3] {
            tie(&mut k, foe, 3, 6.0);
        }
        assert_eq!(knotted(&k), vec![(1, 1), (2, 1), (3, 1)]);
        assert!(pull_pct(2, 1) > pull_pct(1, 1));
        assert!(pull_pct(1, 3) > pull_pct(1, 1));
    }

    #[test]
    fn status_bytes_keep_the_status_and_the_flags_apart() {
        for st in 0..=6 {
            assert_eq!(split_status(st), (Some(st), false, false));
            assert_eq!(split_status(st | LIMNS), (Some(st), true, false));
        }
        assert_eq!(split_status(NO_STATUS | STRIKES), (None, false, true));
    }

    #[test]
    fn a_body_at_no_place_is_looked_for_without_a_panic() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let body = Rect::from_feet(V2::new(bad, bad), 10.0, 20.0);
            sees(V2::ZERO, &body, &[body]);
        }
    }
}
