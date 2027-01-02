//! Daylight on dust (the Eaves, act 7): where a light falls, dust bears whoever stands on it. Pure rules;
//! the zone's simulation runs the lamps (`zone_sim/daylight.rs`), every game draws the lights and
//! stands its own player on the dust (`nodes/daylight.rs`).
//!
//! - A **shaft** (`shaft <w> <h> [period] [phase] [on]`) is a rectangle of tiles from the object's cell (its
//!   bottom-left): always there, or there for `on` seconds of every `period`. A **sweeping** one
//!   (`shaft <w> <h> sweep <dx> <period> [phase]`) walks `dx` tiles to the side and back, and rests for
//!   [`REST`] s at both ends. Functions of the shared clock: nothing is sent.
//! - A **wakelamp** (`wakelamp <dx> <dy> <w> <h> [burn]`) burns while a player is beside it and `burn`
//!   seconds after; its light has its bottom-left cell `dx`,`dy` from the lamp's. A foe can put a cap on it.
//!   "Seconds after" is memory, so the zone keeps it and tells every change as the lamp's prop state
//!   ([`Lamp::word`]); newcomers get that with the zone's other props.
//! - **`dust`** is a cell of ledge, its surface the cell's top. It bears while any light covers its
//!   middle. [`WARN`] s before the last light on it goes, it crumbles at the edges.
//!
//! What a game draws as firm and what bears its player is one number, [`Daylight::left`]. A word from the
//! zone never cuts it off: whatever is taken away early still has [`GRACE`] s to go.

use super::math::{Rect, V2};
use super::zone::{ObjKind, TILE, ZoneDef};

/// Dust crumbles this long before its light goes (seconds).
pub const WARN: f32 = 1.6;
/// Dust whose light is taken away unforeseen (a cap, a word that comes early) bears this long yet.
pub const GRACE: f32 = 0.8;
/// How long a wakelamp burns on, if its zone doesn't say.
pub const BURN: f32 = 8.0;
pub const BURN_RANGE: (f32, f32) = (4.0, 15.0);
/// From the lamp to firm ground an ordinary run may take this share of the burn.
pub const BURN_SHARE: f32 = 0.65;
/// A shaft is open at least this long, and shut at least [`MIN_OFF`].
pub const MIN_ON: f32 = 5.0;
pub const MIN_OFF: f32 = 2.0;
/// A sweeping shaft rests this long at each end, and is no faster than this (px/s).
pub const REST: f64 = 2.0;
pub const MAX_SWEEP: f32 = 44.0;
/// Of a sweeping shaft so much must be firm beside the part that crumbles behind it (px).
const FIRM: f32 = 3.0 * TILE;
/// How near a player wakes a lamp: to either side of its feet, above and below. And how much farther one
/// may be without letting go of it.
pub const WAKE: V2 = V2::new(26.0, 40.0);
const WAKE_BELOW: f32 = 12.0;
const LET_GO: f32 = 8.0;
/// The most lights a zone can have.
pub const MOST_LIGHTS: usize = 64;

/// What a sweep does with the clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    /// It is always there.
    Still,
    /// Open for the first `on` seconds of every period.
    Clocked { period: f64, phase: f64, on: f64 },
    /// `dx` px to the side and back in one period.
    Sweeping { dx: f32, period: f64, phase: f64 },
    /// The light of this lamp (an index of [`Daylight::lamps`]).
    Lamp(usize),
}

/// A light placed in a zone, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// Where it is (a sweeping one: where it starts).
    pub area: Rect,
    pub way: Way,
}

impl Light {
    /// How far a sweeping one has gone to the side.
    pub fn shift(&self, clock: f64) -> f32 {
        let Way::Sweeping { dx, period, phase } = self.way else {
            return 0.0;
        };
        let t = (clock + phase).rem_euclid(period);
        let walk = period / 2.0 - REST;
        let k = if t < REST {
            0.0
        } else if t < period / 2.0 {
            (t - REST) / walk
        } else if t < period / 2.0 + REST {
            1.0
        } else {
            1.0 - (t - period / 2.0 - REST) / walk
        };
        dx * k as f32
    }

    pub fn area_at(&self, clock: f64) -> Rect {
        let mut a = self.area;
        a.pos.x += self.shift(clock);
        a
    }

    /// How fast it walks at `clock` (px/s, to the right).
    pub fn speed(&self, clock: f64) -> f32 {
        ((self.shift(clock + 0.05) - self.shift(clock)) / 0.05).clamp(-MAX_SWEEP, MAX_SWEEP)
    }

    /// Whether it can ever cover `p`.
    pub fn ever(&self, p: V2) -> bool {
        let mut a = self.area;
        if let Way::Sweeping { dx, .. } = self.way {
            a.pos.x += dx.min(0.0);
            a.size.x += dx.abs();
        }
        a.contains(p)
    }

    /// From `clock` on it covers `p` for so many seconds without a break (0: it doesn't now). `lamps`
    /// says how long a lamp's light has left.
    fn stays(&self, p: V2, clock: f64, lamps: &[Lamp]) -> f64 {
        let a = &self.area;
        match self.way {
            _ if !self.ever(p) => 0.0,
            Way::Still => f64::INFINITY,
            Way::Lamp(i) => lamps.get(i).map_or(0.0, |l| f64::from(l.left)),
            Way::Clocked { period, phase, on } => {
                (on - (clock + phase).rem_euclid(period)).max(0.0)
            }
            Way::Sweeping { dx, .. } => {
                if !self.area_at(clock).contains(p) {
                    return 0.0;
                }
                // Covered while the shift is in (r - w, r]; both ends of its way in there: always.
                let r = p.x - a.pos.x;
                let inside = |s: f32| s > r - a.size.x && s <= r;
                if inside(0.0) && inside(dx) {
                    return f64::INFINITY;
                }
                self.leaves(clock, inside)
            }
        }
    }

    /// Seconds from `clock` until the shift of a sweeping one is no longer `inside`.
    fn leaves(&self, clock: f64, inside: impl Fn(f32) -> bool) -> f64 {
        let Way::Sweeping { period, phase, .. } = self.way else {
            return f64::INFINITY;
        };
        let half = period / 2.0;
        let t0 = (clock + phase).rem_euclid(period);
        // Straight pieces: rest, walk, rest, walk. The first whose far end is outside is where it ends.
        let ends = [REST, half, half + REST, period];
        let mut t = t0;
        for i in 0..8 {
            let end = ends[i % 4] + period * (i / 4) as f64;
            if end <= t {
                continue;
            }
            // (`REST` and `half` hold the same place as the next piece begins with.)
            if inside(self.shift(end - phase)) {
                t = end;
                continue;
            }
            // Inside at `t`, outside at `end`, and moving evenly: halve it.
            let (mut lo, mut hi) = (t, end);
            for _ in 0..24 {
                let mid = (lo + hi) / 2.0;
                if inside(self.shift(mid - phase)) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return lo - t0;
        }
        f64::INFINITY
    }

    /// When between `from` and `to` the clock has it cover `p`: (first, last) in order. A lamp's never.
    pub fn times(&self, p: V2, from: f64, to: f64) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        if !self.ever(p) || matches!(self.way, Way::Lamp(_)) {
            return out;
        }
        let mut t = from;
        while t < to {
            let stays = self.stays(p, t, &[]);
            if stays <= 0.0 {
                // (Fine enough: planners leave more room than that.)
                t += 0.05;
                continue;
            }
            out.push((t, t + stays));
            t += stays + 0.05;
        }
        out
    }
}

/// How a lamp stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LampState {
    Cold,
    /// It burns: for so many seconds yet, or as long as somebody stays with it.
    Burning {
        left: f32,
        held: bool,
    },
    /// Something sits on it: so many blows knock it off.
    Capped {
        blows: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Cap {
    /// Seconds until it falls off by itself.
    left: f32,
    blows: u8,
}

/// A wakelamp.
#[derive(Debug, Clone, PartialEq)]
pub struct Lamp {
    /// The prop's id.
    pub id: String,
    /// Its feet.
    pub at: V2,
    /// Where its light falls.
    pub light: Rect,
    pub burn: f32,
    /// Its light bears for so long yet (also a moment under a cap).
    left: f32,
    /// Somebody is beside it.
    near: bool,
    /// Somebody else is, as the zone says.
    held: bool,
    cap: Option<Cap>,
}

/// The prop state of a lamp, as it is sent: cold, tenths of a second left, held, capped (+ blows).
const COLD: u8 = 0;
const MOST_TENTHS: u8 = 200;
const HELD: u8 = 201;
const CAPPED: u8 = 210;
const MOST_BLOWS: u8 = 9;
/// No cap stays longer than this (s): a game that hears nothing more of one takes it for gone.
pub const MOST_CAPPED: f32 = 20.0;

/// Whether `id` is a wakelamp's.
pub fn is_lamp(id: &str) -> bool {
    id.split_once('/')
        .and_then(|(_, o)| o.strip_prefix("wakelamp"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

impl Lamp {
    /// Whether whoever stands at `feet` is beside it.
    pub fn wakes(&self, feet: V2) -> bool {
        self.beside(feet, if self.near { LET_GO } else { 0.0 })
    }

    fn beside(&self, feet: V2, more: f32) -> bool {
        let d = feet - self.at;
        d.x.abs() <= WAKE.x + more && d.y >= -WAKE.y - more && d.y <= WAKE_BELOW + more
    }

    pub fn state(&self) -> LampState {
        match self.cap {
            Some(c) => LampState::Capped { blows: c.blows },
            None if self.left > 0.0 => LampState::Burning {
                left: self.left,
                held: self.near || self.held,
            },
            None => LampState::Cold,
        }
    }

    pub fn burns(&self) -> bool {
        matches!(self.state(), LampState::Burning { .. })
    }

    pub fn capped(&self) -> bool {
        self.cap.is_some()
    }

    /// Seconds its light still bears.
    pub fn left(&self) -> f32 {
        self.left
    }

    /// Where a blow strikes the cap.
    pub fn head(&self) -> Rect {
        Rect::from_feet(self.at, 18.0, 34.0)
    }

    /// Moves it on. `near`: somebody is beside it.
    pub fn tick(&mut self, dt: f32, near: bool) {
        if let Some(c) = &mut self.cap {
            c.left -= dt;
            if c.left <= 0.0 {
                self.cap = None;
            }
        }
        self.near = near;
        if self.cap.is_none() && (near || self.held) {
            self.left = self.burn;
        } else {
            self.left = (self.left - dt).max(0.0);
        }
    }

    fn darkens(&mut self) {
        self.held = false;
        self.left = self.left.min(GRACE);
    }

    /// Something is put on it for `secs`, or until it has been struck `blows` times.
    pub fn put_cap(&mut self, secs: f32, blows: u8) {
        let blows = blows.clamp(1, MOST_BLOWS);
        let left = secs.clamp(0.0, MOST_CAPPED);
        self.cap = Some(Cap { left, blows });
        self.darkens();
    }

    pub fn take_cap(&mut self) {
        self.cap = None;
    }

    /// Somebody struck it. `true`: that knocked its cap off.
    pub fn strike(&mut self) -> bool {
        let Some(c) = &mut self.cap else {
            return false;
        };
        c.blows = c.blows.saturating_sub(1);
        let off = c.blows == 0;
        if off {
            self.cap = None;
        }
        off
    }

    /// How it stands, as a prop's state: what the zone sends when it changes, and whoever comes gets.
    pub fn word(&self) -> u8 {
        match self.state() {
            LampState::Cold => COLD,
            LampState::Burning { held: true, .. } => HELD,
            LampState::Burning { left, .. } => ((left * 10.0).round() as u8).clamp(1, MOST_TENTHS),
            LampState::Capped { blows } => CAPPED + blows,
        }
    }

    /// The zone said so. (What it takes away goes by the warning first.)
    pub fn hears(&mut self, word: u8) {
        if word >= CAPPED {
            // (Until the zone says otherwise.)
            self.put_cap(MOST_CAPPED, word - CAPPED);
            return;
        }
        self.cap = None;
        match word {
            COLD => self.darkens(),
            1..=MOST_TENTHS => {
                self.held = false;
                let told = (f32::from(word) / 10.0).min(self.burn);
                self.left = told.max(self.left.min(GRACE));
            }
            _ => {
                self.held = true;
                self.left = self.burn;
            }
        }
    }

    /// The zone takes it up in the middle: whoever held it may be gone, so it burns on from now. And nobody
    /// knows any more how long a cap was to stay.
    pub fn goes_on(&mut self) {
        self.held = false;
        if let Some(c) = &mut self.cap {
            c.left = 6.0;
        }
    }
}

/// A cell of dust.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dust {
    pub cell: (i32, i32),
    /// The lights that can fall on it (bits).
    lights: u64,
}

impl Dust {
    /// The point a light has to cover.
    pub fn mid(&self) -> V2 {
        cell_mid(self.cell)
    }
}

fn cell_mid(c: (i32, i32)) -> V2 {
    V2::new((c.0 as f32 + 0.5) * TILE, (c.1 as f32 + 0.5) * TILE)
}

/// The lights and the dust of a zone, as they are now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Daylight {
    lights: Vec<Light>,
    lamps: Vec<Lamp>,
    /// By row, then column.
    dust: Vec<Dust>,
    clock: f64,
}

/// The light a shaft makes, if `o` is one.
fn shaft_of(o: &super::zone::ZoneObject) -> Option<Light> {
    let ObjKind::Shaft {
        w,
        h,
        dx,
        period,
        phase,
        on,
    } = o.kind
    else {
        return None;
    };
    let (period, phase) = (f64::from(period), f64::from(phase));
    Some(Light {
        area: area(o.cell, w, h),
        way: if period <= 0.0 {
            Way::Still
        } else if dx != 0.0 {
            Way::Sweeping {
                dx: dx * TILE,
                period,
                phase,
            }
        } else {
            Way::Clocked {
                period,
                phase,
                on: f64::from(on),
            }
        },
    })
}

fn area(cell: (i32, i32), w: f32, h: f32) -> Rect {
    let (x, y) = (cell.0 as f32 * TILE, (cell.1 + 1) as f32 * TILE);
    Rect::new(x, y - h * TILE, w * TILE, h * TILE)
}

impl Daylight {
    pub fn new(z: &ZoneDef) -> Self {
        let mut d = Self::default();
        for o in &z.objects {
            if let Some(l) = shaft_of(o) {
                d.lights.push(l);
            } else if let ObjKind::Wakelamp { dx, dy, w, h, burn } = o.kind {
                let light = area((o.cell.0 + dx, o.cell.1 + dy), w, h);
                d.lights.push(Light {
                    area: light,
                    way: Way::Lamp(d.lamps.len()),
                });
                d.lamps.push(Lamp {
                    id: o.id.clone(),
                    at: o.feet(),
                    light,
                    burn,
                    left: 0.0,
                    near: false,
                    held: false,
                    cap: None,
                });
            }
        }
        d.lights.truncate(MOST_LIGHTS);
        for o in z.objects.iter().filter(|o| o.kind == ObjKind::Dust) {
            let on = d.lights.iter().enumerate();
            let on = on.filter(|(_, l)| l.ever(cell_mid(o.cell)));
            d.dust.push(Dust {
                cell: o.cell,
                lights: on.fold(0, |a, (i, _)| a | 1 << i),
            });
        }
        d.dust.sort_by_key(|c| (c.cell.1, c.cell.0));
        d
    }

    /// Nothing of the kind in this zone.
    pub fn is_empty(&self) -> bool {
        self.lights.is_empty() && self.dust.is_empty()
    }

    pub fn lights(&self) -> &[Light] {
        &self.lights
    }

    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    pub fn lamps_mut(&mut self) -> &mut [Lamp] {
        &mut self.lamps
    }

    pub fn lamp(&self, id: &str) -> Option<usize> {
        self.lamps.iter().position(|l| l.id == id)
    }

    pub fn dust(&self) -> &[Dust] {
        &self.dust
    }

    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// The shared clock now; lamps are moved on one by one ([`Lamp::tick`]).
    pub fn set_clock(&mut self, clock: f64) {
        self.clock = clock;
    }

    /// One step: `near` says whether somebody is beside a lamp.
    pub fn tick(&mut self, dt: f32, clock: f64, near: impl Fn(&Lamp) -> bool) {
        self.clock = clock;
        for l in &mut self.lamps {
            let by = near(l);
            l.tick(dt, by);
        }
    }

    /// How long light `i` is still there (0: it isn't).
    pub fn light_left(&self, i: usize) -> f32 {
        let Some(l) = self.lights.get(i) else {
            return 0.0;
        };
        match l.way {
            Way::Still | Way::Sweeping { .. } => f32::INFINITY,
            Way::Lamp(n) => self.lamps.get(n).map_or(0.0, |l| l.left),
            Way::Clocked { .. } => l.stays(l.area.center(), self.clock, &[]) as f32,
        }
    }

    /// Dust `c` bears for so many seconds yet, one light after another (0: it is only dust now; from
    /// [`WARN`] on nobody needs to know exactly).
    pub fn left(&self, c: &Dust) -> f32 {
        let p = c.mid();
        let mut left = 0.0f64;
        // (A light may take over from another: from the end of one on, look again.)
        for _ in 0..4 {
            let was = left;
            let mut bits = c.lights;
            while bits != 0 {
                let l = &self.lights[bits.trailing_zeros() as usize];
                bits &= bits - 1;
                left = match l.way {
                    Way::Lamp(_) => left.max(l.stays(p, self.clock, &self.lamps)),
                    // (Only what is still ahead of where the others end.)
                    _ => left.max(left + l.stays(p, self.clock + left, &[])),
                };
            }
            if left <= was || left > f64::from(WARN) {
                break;
            }
        }
        left as f32
    }

    /// Whether dust `c` bears at any time, whoever is where.
    pub fn always(&self, c: &Dust) -> bool {
        let mut on = self.lights.iter().enumerate();
        on.any(|(i, l)| {
            let falls = c.lights & 1 << i != 0 && !matches!(l.way, Way::Lamp(_));
            falls && l.stays(c.mid(), 0.0, &[]) == f64::INFINITY
        })
    }

    /// The lights that can fall on cell `i` of [`Self::dust`].
    pub fn lights_on(&self, i: usize) -> impl Iterator<Item = &Light> {
        let bits = self.dust[i].lights;
        let on = self.lights.iter().enumerate();
        on.filter(move |(n, _)| bits & 1 << n != 0).map(|(_, l)| l)
    }

    /// The cell of dust under whoever stands at `feet`.
    pub fn dust_at(&self, feet: V2) -> Option<&Dust> {
        self.dust_index(feet).map(|i| &self.dust[i])
    }

    /// Its index.
    pub fn dust_index(&self, feet: V2) -> Option<usize> {
        let row = (feet.y / TILE).round();
        if (feet.y - row * TILE).abs() > 3.0 {
            return None;
        }
        let key = (row as i32, (feet.x / TILE).floor() as i32);
        let i = self
            .dust
            .binary_search_by_key(&key, |c| (c.cell.1, c.cell.0));
        i.ok()
    }

    /// How long the dust under `feet` bears yet; `None`: there is none, or it doesn't.
    pub fn bears(&self, feet: V2) -> Option<f32> {
        let left = self.left(self.dust_at(feet)?);
        (left > 0.0).then_some(left)
    }

    /// Whether the dust under `feet` bears by lamps alone, and others stay beside one of them, not we.
    pub fn minded_by_others(&self, feet: V2) -> bool {
        let Some(c) = self.dust_at(feet) else {
            return false;
        };
        let falls = |i: &usize| c.lights >> i & 1 == 1;
        let mut minded = false;
        for i in (0..self.lights.len()).filter(falls) {
            let Way::Lamp(n) = self.lights[i].way else {
                return false;
            };
            let l = &self.lamps[n];
            let held = matches!(l.state(), LampState::Burning { held: true, .. });
            minded |= held && !l.wakes(feet);
        }
        minded
    }

    /// Whether `p` is in a light: a shaft that is open, a lamp that burns (not one that is capped).
    pub fn lit(&self, p: V2) -> bool {
        self.lights.iter().any(|l| match l.way {
            Way::Lamp(n) => l.area.contains(p) && self.lamps[n].burns(),
            Way::Sweeping { .. } => l.area_at(self.clock).contains(p),
            _ => l.stays(p, self.clock, &[]) > 0.0,
        })
    }

    /// Whether somebody who stands at `feet` is in a light (by their middle).
    pub fn lights_up(&self, feet: V2) -> bool {
        self.lit(feet - V2::new(0.0, 12.0))
    }

    /// Whether everybody of `people` can be at a lamp without a cap within `secs` at an ordinary run over
    /// level ground, `but` that one, and so in its light.
    pub fn in_reach(&self, people: &[V2], secs: f32, but: Option<usize>) -> bool {
        let far = RUN * secs + WAKE.x;
        let free = |(i, l): &(usize, &Lamp)| Some(*i) != but && !l.capped();
        people.iter().all(|p| {
            let mut free = self.lamps.iter().enumerate().filter(free);
            free.any(|(_, l)| (l.at.x - p.x).abs() <= far)
        })
    }

    /// The feet of the lamp without a cap nearest to somebody at `p`.
    pub fn nearest_free(&self, p: V2) -> Option<V2> {
        let free = self.lamps.iter().filter(|l| !l.capped()).map(|l| l.at);
        free.min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length()))
    }

    /// Whether a foe may cap lamp `i` and leave everybody of `people` another within `secs` (what its
    /// next blow warns). Never the last one that is free.
    pub fn may_cap(&self, i: usize, people: &[V2], secs: f32) -> bool {
        let others = self.lamps.iter().enumerate();
        let mut others = others.filter(|(n, l)| *n != i && !l.capped());
        self.lamps.get(i).is_some_and(|l| !l.capped())
            && others.next().is_some()
            && self.in_reach(people, secs, Some(i))
    }
}

/// An ordinary run, with a little to spare for turning round (px/s).
const RUN: f32 = 110.0;

/// What is wrong with a zone's lights and dust, if anything.
pub fn check(z: &ZoneDef) -> Result<(), String> {
    let mut lights = Vec::new();
    for o in &z.objects {
        let at = o.cell;
        if let Some(l) = shaft_of(o) {
            match l.way {
                Way::Clocked { period, on, .. } => {
                    if on < f64::from(MIN_ON) || on > period - f64::from(MIN_OFF) {
                        return Err(format!(
                            "shaft at {at:?}: open for {on} s of {period}: at least {MIN_ON} s open and \
                             {MIN_OFF} s shut (or no period: always open)"
                        ));
                    }
                }
                Way::Sweeping { dx, period, .. } => {
                    let walk = period / 2.0 - REST;
                    let speed = f64::from(dx.abs()) / walk.max(0.01);
                    if walk <= 0.0 || speed > f64::from(MAX_SWEEP) + 0.01 {
                        let least = 2.0 * (REST + f64::from(dx.abs() / MAX_SWEEP));
                        return Err(format!(
                            "shaft at {at:?}: sweeps {dx} px too fast to walk with: its period must be \
                             {least:.1} s or more ({MAX_SWEEP} px/s, {REST} s of rest at each end)"
                        ));
                    }
                    // The dust behind it crumbles already.
                    let least = speed as f32 * WARN + FIRM;
                    if l.area.size.x < least {
                        return Err(format!(
                            "shaft at {at:?}: too narrow for its speed: {:.0} tiles or more (what it \
                             leaves behind crumbles for {WARN} s)",
                            (least / TILE).ceil()
                        ));
                    }
                }
                _ => {}
            }
            lights.push(l);
        } else if let ObjKind::Wakelamp { .. } = o.kind
            && !z.standable(at.0, at.1 + 1)
        {
            return Err(format!("wakelamp at {at:?}: nothing to stand on below"));
        }
    }
    let d = Daylight::new(z);
    if lights.len() + d.lamps.len() > MOST_LIGHTS {
        return Err(format!("more than {MOST_LIGHTS} shafts and wakelamps"));
    }
    if let Some(c) = d.dust.iter().find(|c| c.lights == 0) {
        return Err(format!("dust at {:?}: no light ever falls there", c.cell));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// One of everything, for tests.
    fn room() -> ZoneDef {
        ZoneDef::parse(include_str!("../tests/data/dust_room.zone")).unwrap()
    }

    fn zone(legend: &str, row: &str) -> Result<ZoneDef, String> {
        let air = ".".repeat(row.len() - 2);
        let rock = "#".repeat(row.len());
        ZoneDef::parse(&format!(
            "zone t\nbiome eaves\nmap 0 0\nlegend d dust\n{legend}\ngrid\n{rock}\n#{air}#\n{row}\n#P{}#\n{rock}\nend\n",
            ".".repeat(row.len() - 3)
        ))
    }

    fn at(d: &Daylight, cell: (i32, i32)) -> f32 {
        let c = d.dust.iter().find(|c| c.cell == cell);
        d.left(c.unwrap_or_else(|| panic!("no dust at {cell:?}")))
    }

    #[test]
    fn a_zone_says_what_falls_where() {
        let d = Daylight::new(&room());
        assert_eq!((d.lights.len(), d.lamps.len()), (4, 1));
        assert!(d.lights.iter().any(|l| l.way == Way::Still));
        let sweep = Way::Sweeping {
            dx: 28.0 * TILE,
            period: 26.0,
            phase: 0.0,
        };
        assert!(d.lights.iter().any(|l| l.way == sweep));
        let l = &d.lamps[0];
        assert_eq!((l.id.as_str(), l.burn), ("dust_room/wakelamp0", BURN));
        assert_eq!(
            l.light,
            Rect::new(46.0 * 16.0, 10.0 * 16.0, 31.0 * 16.0, 96.0)
        );
        assert!(is_lamp(&l.id) && !is_lamp("a/lever0") && !is_lamp("a/wakelamp"));
    }

    #[test]
    fn what_cannot_be_played_is_an_error() {
        let bad = |legend: &str, row: &str, part: &str| {
            let e = zone(legend, row).expect_err(legend);
            assert!(e.contains(part), "{legend}: {e}");
        };
        let row = "#s..dd..............#";
        assert!(zone("legend s shaft 8 2", row).is_ok());
        bad("legend s shaft 3 2", row, "no light ever falls");
        bad("legend s shaft 8 2 14 0 4", row, "at least 5 s open");
        bad("legend s shaft 8 2 9 0 8", row, "2 s shut");
        assert!(zone("legend s shaft 8 2 9 0 7", row).is_ok());
        bad("legend s shaft 8 2 sweep 10 9", row, "too fast");
        bad("legend s shaft 5 2 sweep 10 12", row, "too narrow");
        assert!(zone("legend s shaft 8 2 sweep 10 12", row).is_ok());
        assert!(zone("legend s shaft 8 2 sweep -10 12", "#..dd.......s...dd..#").is_ok());
        bad("legend s shaft 8 2 sweep", row, "missing period");
        bad("legend s wakelamp 0 0 8 2", row, "nothing to stand on");
        bad("legend s wakelamp 0 0 8 2 40", row, "burns for");
        bad("legend s wakelamp 0.5 0 8 2", row, "whole number");
    }

    #[test]
    fn a_shaft_opens_and_shuts_by_the_clock_and_its_dust_warns() {
        let mut d = Daylight::new(&room());
        // `shaft 14 6 14 0 7`.
        for (t, left) in [(0.0, 7.0), (5.0, 2.0), (6.0, 1.0), (7.5, 0.0), (13.9, 0.0)] {
            d.set_clock(1_900_000_002.0 - 1_900_000_002.0 % 14.0 + t);
            assert!((at(&d, (28, 15)) - left).abs() < 1e-3, "at {t}");
            assert_eq!(d.bears(V2::new(28.5 * 16.0, 240.0)).is_some(), left > 0.0);
            assert_eq!(d.lit(V2::new(28.5 * 16.0, 230.0)), left > 0.0);
        }
        assert_eq!(at(&d, (17, 12)), f32::INFINITY, "the still one");
        assert_eq!(
            d.bears(V2::new(17.5 * 16.0, 12.0 * 16.0)),
            Some(f32::INFINITY)
        );
        assert_eq!(d.bears(V2::new(17.5 * 16.0, 12.0 * 16.0 + 8.0)), None);
        assert_eq!(d.bears(V2::new(20.5 * 16.0, 12.0 * 16.0)), None);
    }

    #[test]
    fn a_sweeping_one_can_be_walked_with() {
        let mut d = Daylight::new(&room());
        let l = *d
            .lights
            .iter()
            .find(|l| matches!(l.way, Way::Sweeping { .. }))
            .unwrap();
        // At a walk's pace, resting at both ends.
        let (mut last, mut fastest) = (l.shift(0.0), 0.0f32);
        for i in 1..=1560 {
            let s = l.shift(f64::from(i) / 60.0);
            fastest = fastest.max((s - last).abs() * 60.0);
            last = s;
        }
        assert!(fastest <= MAX_SWEEP && fastest > 30.0, "{fastest}");
        assert_eq!((l.shift(1.9), l.shift(13.5)), (0.0, 28.0 * 16.0));
        // What is told of a cell is what happens to it, and a cell never goes without its warning.
        for cell in [84, 92, 100, 111, 117] {
            let mut was: Option<f32> = None;
            for i in 0..3200 {
                d.set_clock(1e9 + f64::from(i) / 60.0);
                let now = at(&d, (cell, 15));
                let covers = l.area_at(d.clock).contains(cell_mid((cell, 15)));
                assert_eq!(now > 0.0, covers, "cell {cell} tick {i}: {now}");
                if let Some(w) = was.filter(|w| *w > DT * 1.5 && *w < WARN) {
                    assert!(
                        (now - (w - DT)).abs() < 2e-3,
                        "cell {cell} tick {i}: {w} {now}"
                    );
                }
                was = Some(now);
            }
        }
        // Somebody who walks along in the middle of it stands firm all the way.
        for i in 0..1560 {
            d.set_clock(f64::from(i) / 60.0);
            let a = l.area_at(d.clock);
            let ahead = a.pos.x + a.size.x / 2.0 + l.speed(d.clock) * 0.7;
            let cell = ((ahead / TILE).floor() as i32).clamp(84, 117);
            assert!(at(&d, (cell, 15)) > WARN, "tick {i}, cell {cell}");
        }
    }

    #[test]
    fn times_are_when_it_is_covered() {
        let d = Daylight::new(&room());
        for l in d.lights.iter().filter(|l| !matches!(l.way, Way::Lamp(_))) {
            let p = V2::new(l.area.pos.x + l.area.size.x + 8.0, l.area.pos.y + 8.0);
            let p = if matches!(l.way, Way::Sweeping { .. }) {
                p
            } else {
                l.area.center()
            };
            let times = l.times(p, 0.0, 60.0);
            for i in 0..1200 {
                let t = f64::from(i) * 0.05 + 0.01;
                let inside = times.iter().any(|(a, b)| t >= *a && t < *b);
                let near = times
                    .iter()
                    .any(|(a, b)| (t - a).abs() < 0.06 || (t - b).abs() < 0.06);
                assert!(near || inside == (l.stays(p, t, &[]) > 0.0), "{l:?} at {t}");
            }
        }
    }

    #[test]
    fn one_light_hands_over_to_the_next() {
        // Open 0..7 and 5..12 of 14 (the second one's phase 9): the dust under both never warns between.
        let z = zone(
            "legend s shaft 6 2 14 0 7\nlegend t shaft 6 2 14 9 7",
            "#st.dd..............#",
        );
        let mut d = Daylight::new(&z.unwrap());
        for (t, left) in [(1.0, 2.0), (6.0, 6.0), (11.0, 1.0), (13.0, 0.0)] {
            d.set_clock(t);
            let now = at(&d, (4, 2));
            if left > WARN {
                assert!(now > WARN, "at {t}: {now}");
            } else {
                assert!((now - left).abs() < 1e-3, "at {t}: {now}");
            }
        }
    }

    #[test]
    fn a_lamp_burns_while_somebody_is_there_and_a_while_after() {
        let mut d = Daylight::new(&room());
        let (cell, lamp) = ((50, 15), d.lamps[0].at);
        assert_eq!((d.lamps[0].state(), at(&d, cell)), (LampState::Cold, 0.0));
        assert!(!d.lamps[0].wakes(lamp + V2::new(30.0, 0.0)));
        assert!(d.lamps[0].wakes(lamp + V2::new(-25.0, -20.0)));
        for _ in 0..600 {
            d.tick(DT, 0.0, |_| true);
        }
        assert_eq!(
            d.lamps[0].state(),
            LampState::Burning {
                left: BURN,
                held: true
            }
        );
        // (It doesn't flicker for one who stands right at the edge.)
        assert!(d.lamps[0].wakes(lamp + V2::new(30.0, 0.0)));
        let mut secs = 0.0;
        while at(&d, cell) > 0.0 {
            d.tick(DT, 0.0, |_| false);
            secs += DT;
        }
        assert!((secs - BURN).abs() < 0.05, "{secs}");
        assert_eq!(d.lamps[0].state(), LampState::Cold);
    }

    #[test]
    fn a_cap_darkens_a_lamp_but_its_dust_warns_first() {
        let mut d = Daylight::new(&room());
        let (cell, p) = ((50, 15), V2::new(50.5 * 16.0, 230.0));
        d.tick(DT, 0.0, |_| true);
        assert!(d.lit(p));
        d.lamps[0].put_cap(6.0, 1);
        assert!(!d.lit(p) && at(&d, cell) == GRACE);
        // Nobody wakes it under the cap; a blow does.
        for _ in 0..120 {
            d.tick(DT, 0.0, |_| true);
        }
        assert_eq!(
            (d.lamps[0].state(), at(&d, cell)),
            (LampState::Capped { blows: 1 }, 0.0)
        );
        assert!(d.lamps[0].strike());
        d.tick(DT, 0.0, |_| true);
        assert!(d.lamps[0].burns());
        // Three blows, or its time.
        d.lamps[0].put_cap(1.0, 3);
        assert!(!d.lamps[0].strike() && !d.lamps[0].strike() && d.lamps[0].strike());
        d.lamps[0].put_cap(1.0, 3);
        for _ in 0..62 {
            d.tick(DT, 0.0, |_| false);
        }
        assert_eq!(d.lamps[0].state(), LampState::Cold);
    }

    /// Whatever the zone says, dust somebody may stand on goes no sooner than [`GRACE`] after it was firm.
    #[test]
    fn no_word_of_the_zone_cuts_the_light_off() {
        let words = [COLD, 1, 5, 80, HELD, CAPPED + 1, CAPPED + 3, 255];
        for before in [0, 30, 300, 450, 470] {
            for w in words {
                let mut l = Daylight::new(&room()).lamps[0].clone();
                l.tick(DT, true);
                for _ in 0..before {
                    l.tick(DT, false);
                }
                let was = l.left();
                l.hears(w);
                assert!(l.left() >= was.min(GRACE), "{w} at {was}: {}", l.left());
                // And it hears of itself what it said.
                if w <= CAPPED + MOST_BLOWS && w != 1 && w != 5 {
                    let mut o = Daylight::new(&room()).lamps[0].clone();
                    o.hears(w);
                    assert_eq!(o.word(), w);
                }
            }
        }
    }

    #[test]
    fn one_lamp_is_always_left_for_everybody() {
        let z = ZoneDef::parse(&format!(
            "zone t\nbiome eaves\nmap 0 0\nlegend w wakelamp -4 0 9 8\ngrid\n{0}\n#{1}#\n#{1}#\n\
             #P......w.............w.............w......#\n{0}\nend\n",
            "#".repeat(44),
            ".".repeat(42)
        ));
        let mut d = Daylight::new(&z.unwrap());
        let (left, right) = (V2::new(40.0, 64.0), V2::new(660.0, 64.0));
        assert!((0..3).all(|i| d.may_cap(i, &[left], 3.0)));
        // With one far left and one far right the outer ones are needed when there is little time.
        assert!(d.may_cap(1, &[left, right], 1.2));
        assert!(!d.may_cap(0, &[left, right], 1.2) && !d.may_cap(2, &[left, right], 1.2));
        d.lamps[1].put_cap(14.0, 3);
        assert!(!d.may_cap(1, &[left], 9.0), "it has one");
        assert!(d.may_cap(0, &[right], 2.6) && !d.may_cap(0, &[left], 2.6));
        d.lamps[0].put_cap(14.0, 3);
        assert!(!d.may_cap(2, &[right], 9.0), "never the last");
    }

    /// A light that walks sets one down where it ends, and is gone in a moment: nobody lives right there, who
    /// would only push one back into the gap. And what charges lives nowhere on that shore: it comes to the edge
    /// just as one does. (The way on goes to the right. On the near side one can wait until they are beaten.)
    #[test]
    fn nobody_lives_where_a_walking_light_lets_one_off() {
        const ROOM: i32 = 5;
        let mut seen = 0;
        for z in crate::content::Content::built_in().world.zones.values() {
            let d = Daylight::new(z);
            let sweeps = |l: &Light| matches!(l.way, Way::Sweeping { .. });
            let walks = (0..d.dust.len()).filter(|i| d.lights_on(*i).any(sweeps));
            for (x, y) in walks.map(|i| d.dust[i].cell) {
                for side in [-1, 1].into_iter().filter(|s| z.solid(x + s, y)) {
                    seen += 1;
                    for o in &z.objects {
                        let off = (o.cell.0 - x) * side;
                        let near = o.cell.1 == y - 1 && (1..=ROOM).contains(&off);
                        let ObjKind::Enemy(e) = &o.kind else {
                            continue;
                        };
                        let shore = side == 1
                            && o.cell.1 == y - 1
                            && off > 0
                            && (1..=off).all(|k| z.solid(x + k, y));
                        let charges = shore && e.kind == "castor";
                        assert!(!(near || charges), "{}: {} at {:?}", z.id, o.id, o.cell);
                    }
                }
            }
        }
        assert!(seen >= 4, "{seen}");
    }

    /// Out of light that goes by the clock one jumps at an edge of rock while it lasts: nobody lives at that edge.
    /// Whoever does stands there as soon as they see one, and one bump costs the climb and the wait for the light.
    #[test]
    fn nobody_lives_at_an_edge_that_timed_light_leads_to() {
        const ROOM: i32 = 5;
        let (mut edges, mut bad) = (0, Vec::new());
        for z in crate::content::Content::built_in().world.zones.values() {
            let d = Daylight::new(z);
            let stands = |x: i32, y: i32| z.solid(x, y) && !z.solid(x, y - 1);
            let foe = |x: i32, y: i32| {
                let at = z.objects.iter().filter(|o| o.cell == (x, y - 1));
                let mut at = at.filter(|o| matches!(&o.kind, ObjKind::Enemy(e) if !e.summon));
                at.next().map(|o| o.id.clone())
            };
            let timed = |l: &Light| matches!(l.way, Way::Clocked { .. } | Way::Sweeping { .. });
            for (x, y) in (0..d.dust.len())
                .filter(|i| d.lights_on(*i).any(timed))
                .map(|i| d.dust[i].cell)
            {
                // (As far as a jump goes, up or down.)
                for (dx, dy) in (1..=5).flat_map(|dx| (-3..=3).map(move |dy| (dx, dy))) {
                    for side in [-1, 1] {
                        let (ex, ey) = (x + dx * side, y + dy);
                        let open = |r: i32| !z.solid(ex - side, r);
                        if !stands(ex, ey) || !open(ey) || !open(ey - 1) {
                            continue;
                        }
                        edges += 1;
                        let ground = (0..=ROOM).map(|k| ex + k * side);
                        let ground = ground.take_while(|x| stands(*x, ey));
                        bad.extend(ground.filter_map(|x| foe(x, ey)));
                    }
                }
            }
        }
        bad.sort();
        bad.dedup();
        assert!(edges > 20, "{edges}");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
