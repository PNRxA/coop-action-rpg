//! The journey itself: cart, oil, cold, works, what is carried, waves. Told who stands where ([`Run::tick`]) and what they ask
//! ([`Run::act`]); says what the zone has to do about it ([`Did`]).

use super::road::{Kind, Road, Span, SpanKind, Stop, What, WorkKind};
use super::*;
use crate::enemy_ai::defs::mix;
use crate::zone::TILE;
use coop_protocol::{HaulLoad, HaulSnap, PlayerId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Stage {
    #[default]
    Waits = 0,
    Rolls = 1,
    There = 2,
    Lost = 3,
}

impl Stage {
    pub fn from_num(n: u8) -> Self {
        match n {
            1 => Self::Rolls,
            2 => Self::There,
            3 => Self::Lost,
            _ => Self::Waits,
        }
    }

    pub fn over(self) -> bool {
        matches!(self, Self::There | Self::Lost)
    }
}

/// What is carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Load {
    Can = 1,
    Plank = 2,
}

impl Load {
    pub fn from_num(n: u8) -> Option<Self> {
        match n {
            1 => Some(Self::Can),
            2 => Some(Self::Plank),
            _ => None,
        }
    }
}

/// What players ask the zone for (`HaulAct::act`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Act {
    /// Shoulder to the cart; asked again now and then as long as they stay.
    Push = 1,
    /// Hand on work `arg`; the same.
    Turn = 2,
    /// Lets go of either.
    Rest = 3,
    /// Takes one from place `arg`, or ([`LYING`] and more) load `arg - LYING` that lies somewhere.
    Take = 4,
    Drop = 5,
    /// Lights waylamp `arg` with the can they carry.
    Light = 6,
    /// At the rest: on we go.
    Ring = 7,
}

impl Act {
    pub fn from_num(n: u8) -> Option<Self> {
        Some(match n {
            1 => Self::Push,
            2 => Self::Turn,
            3 => Self::Rest,
            4 => Self::Take,
            5 => Self::Drop,
            6 => Self::Light,
            7 => Self::Ring,
            _ => return None,
        })
    }
}

/// From here on `Take` means something that lies on the road, by its id.
pub const LYING: u32 = 1000;

/// How near one has to be: to what is turned, taken or lit; to the cart for pushing; for pouring (px).
pub const REACH: f32 = 30.0;
pub const PUSH_REACH: f32 = 64.0;
pub const POUR_REACH: f32 = 46.0;
pub const PLANK_REACH: f32 = 56.0;
/// A foe this near hangs on to the cart.
const HANG: f32 = 40.0;
/// A hand or shoulder nobody has heard of for so long is gone (s).
const LETS_GO: f32 = 3.5;
/// Things lying about, at most.
const LOADS: usize = 24;
/// From an empty lamp to a full cold (s), and how fast that goes again (a second).
pub const COLD: f32 = 70.0;
const THAWS: f32 = 6.0;
/// The dark has to get hold of her first (s), then it drags (px/s).
const GRIPS: f32 = 3.0;
const DRAGS: f32 = 9.0;
/// Downhill: how fast she gets, what each shoulder holds back, what is too fast at the bottom, and what it costs.
pub const RUNAWAY: f32 = 76.0;
const HELD_BACK: f32 = 26.0;
pub const TOO_FAST: f32 = 52.0;
const SPILLS: f32 = 20.0;
/// The hall lets go of the wheels by itself after so long (s): a foe nobody can get at doesn't end a journey.
const HALL_ENDS: f32 = 80.0;
/// How many of the hall's foes come, for each player's wave of them.
const HALL: f32 = 1.6;
/// The lamp doesn't go out while the start still teaches.
const TEACHES: f32 = 14.0;

/// Somebody on the road.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct One {
    pub id: PlayerId,
    pub feet: V2,
    pub stands: bool,
}

/// What the zone knows in this step.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub people: &'a [One],
    /// Foes about: where.
    pub foes: &'a [V2],
}

/// Somewhere a foe may come from: on foot or in the air.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comes {
    pub at: V2,
    pub flies: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Did {
    /// Something has changed that everybody has to know at once.
    Say,
    /// The world has to know, too.
    Tell,
    Foes(Vec<Comes>),
    /// The road is calm: those that are left go.
    Calm,
    Log(String),
}

#[derive(Debug, Clone)]
pub struct Run {
    pub s: HaulSnap,
    /// Exact values of what the state has in whole numbers.
    works: Vec<f32>,
    spots: Vec<f32>,
    /// Seconds since each was heard of: by player.
    heard: Vec<(PlayerId, f32)>,
    wave_t: f32,
    out_t: f32,
    hall_t: f32,
    /// The hall's foes are there.
    hall: bool,
    /// Where each was when they last did something, and how long ago that is (s).
    busy: Vec<(PlayerId, V2, f32)>,
    /// How long the cage has hung with one person at it (s).
    hung_t: f32,
    dice: u32,
    next_load: u8,
    /// Numbers of the last step, for whoever asks.
    pub n: usize,
    /// Test hook: everything goes so much faster.
    pub hurry: f32,
    /// Her oil lasts so much longer: for one alone who wants more time (docs/GAMEPLAY.md, "Assist options").
    pub lasts: f32,
}

fn near(a: V2, b: V2, x: f32, y: f32) -> bool {
    (a.x - b.x).abs() <= x && (a.y - b.y).abs() <= y
}

impl Run {
    pub fn new(road: &Road, seed: u32) -> Self {
        Self::from(
            HaulSnap {
                x: road.from,
                oil: 40.0,
                works: vec![0; road.works.len()],
                spots: vec![0; road.spots.len()],
                ..Default::default()
            },
            road,
            seed,
        )
    }

    /// Goes on from `s`.
    pub fn from(mut s: HaulSnap, road: &Road, seed: u32) -> Self {
        tame(&mut s);
        s.works.resize(road.works.len(), 0);
        s.spots.resize(road.spots.len(), 0);
        s.stop = s.stop.min(road.stops.len() as u8);
        s.x = s.x.clamp(road.from, road.stops.last().map_or(s.x, |e| e.x));
        let works = s.works.iter().enumerate().map(|(i, v)| {
            let k = if road.works[i].kind == WorkKind::Shutter {
                10.0
            } else {
                1.0
            };
            f32::from(*v) / k
        });
        let next = s.loads.iter().map(|l| l.id).max().unwrap_or(0);
        Self {
            works: works.collect(),
            spots: s.spots.iter().map(|v| f32::from(*v)).collect(),
            heard: s
                .push
                .iter()
                .chain(s.turn.iter().map(|t| &t.0))
                .map(|p| (*p, 0.0))
                .collect(),
            wave_t: 20.0,
            out_t: 0.0,
            hall_t: 0.0,
            hall: false,
            busy: Vec::new(),
            hung_t: 0.0,
            dice: mix(seed ^ 0x0dd5_eed5),
            next_load: next.wrapping_add(1),
            n: 1,
            hurry: 1.0,
            lasts: 1.0,
            s,
        }
    }

    pub fn stage(&self) -> Stage {
        Stage::from_num(self.s.stage)
    }

    fn roll(&mut self) -> f32 {
        self.dice = mix(self.dice ^ 0x9e37_79b9);
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The stop that keeps the cart next.
    pub fn stop<'a>(&self, road: &'a Road) -> Option<&'a Stop> {
        road.stops.get(usize::from(self.s.stop))
    }

    fn cart(&self, road: &Road) -> V2 {
        road.cart(self.s.x, self.s.lift, self.s.stop)
    }

    // ---- What players ask -----------------------------------------------------------------------------------------

    /// Lets go of cart and works.
    fn free(&mut self, who: PlayerId) -> bool {
        let n = self.s.push.len() + self.s.turn.len();
        self.s.push.retain(|p| *p != who);
        self.s.turn.retain(|t| t.0 != who);
        self.heard.retain(|h| h.0 != who);
        n != self.s.push.len() + self.s.turn.len()
    }

    /// What `who` carries lies at `at` now.
    fn sets_down(&mut self, who: PlayerId, at: V2) -> bool {
        let Some(l) = self.s.loads.iter_mut().find(|l| l.by == Some(who)) else {
            return false;
        };
        (l.by, l.at) = (None, at.arr());
        true
    }

    /// They are gone.
    pub fn left(&mut self, who: PlayerId, feet: V2, did: &mut Vec<Did>) {
        let had = self.sets_down(who, feet);
        if self.free(who) || had {
            did.push(Did::Say);
        }
        if had {
            did.push(Did::Log(format!(
                "[haul] {who:?} left: what they carried lies at ({:.0},{:.0})",
                feet.x, feet.y
            )));
        }
    }

    /// They fell: what they carried lies there, and the lamp feels it.
    pub fn fell(&mut self, who: PlayerId, feet: V2, did: &mut Vec<Did>) {
        self.sets_down(who, feet);
        self.free(who);
        if self.stage() == Stage::Rolls {
            self.s.falls = self.s.falls.saturating_add(1);
            // (A fall doesn't put her lamp out, and doesn't light it either.)
            self.s.oil = (self.s.oil - fall_costs(self.n)).max(self.s.oil.min(1.0));
            did.push(Did::Log(format!(
                "[haul] {who:?} fell (falls {}, oil {:.0})",
                self.s.falls, self.s.oil
            )));
        }
        did.push(Did::Say);
    }

    pub fn act(&mut self, one: One, act: Act, arg: u32, road: &Road, did: &mut Vec<Did>) {
        let who = one.id;
        if !one.stands || self.stage().over() {
            return;
        }
        self.stirs(who);
        let feet = one.feet;
        let hands_full = carried_by(&self.s, who).is_some();
        let again = |h: &mut Vec<(PlayerId, f32)>| {
            h.retain(|h| h.0 != who);
            h.push((who, 0.0));
        };
        match act {
            Act::Push if !hands_full => {
                if !near(feet, self.cart(road), PUSH_REACH, 40.0) {
                    return;
                }
                if !self.s.push.contains(&who) {
                    self.free(who);
                    self.s.push.push(who);
                    did.push(Did::Say);
                }
                again(&mut self.heard);
            }
            Act::Turn if !hands_full => {
                let i = arg as usize;
                let Some(at) = road.work_at(i, &self.s) else {
                    return;
                };
                if !near(feet, at, REACH + 10.0, 40.0) {
                    return;
                }
                if !self.s.turn.contains(&(who, i as u8)) {
                    self.free(who);
                    self.s.turn.push((who, i as u8));
                    did.push(Did::Say);
                }
                again(&mut self.heard);
            }
            Act::Rest => {
                if self.free(who) {
                    did.push(Did::Say);
                }
            }
            Act::Take if !hands_full => {
                if arg >= LYING {
                    let lies = |l: &&mut HaulLoad| {
                        u32::from(l.id) == arg - LYING
                            && l.by.is_none()
                            && near(feet, V2::from_arr(l.at), REACH + 10.0, 40.0)
                    };
                    if let Some(l) = self.s.loads.iter_mut().find(lies) {
                        l.by = Some(who);
                        self.free(who);
                        did.push(Did::Say);
                    }
                    return;
                }
                let i = arg as usize;
                let Some(spot) = road.spots.get(i) else {
                    return;
                };
                if self.spots[i] > 0.0 || !near(feet, spot.at, REACH + 10.0, 40.0) {
                    return;
                }
                if self.s.loads.len() >= LOADS {
                    // (The one that has been lying longest is swept away.)
                    let old = self.s.loads.iter().position(|l| l.by.is_none());
                    let Some(old) = old else {
                        return;
                    };
                    self.s.loads.remove(old);
                }
                self.spots[i] = refills(self.n);
                // (What has been lying somewhere for long keeps its number.)
                let mut id = self.next_load;
                while self.s.loads.iter().any(|l| l.id == id) {
                    id = id.wrapping_add(1);
                }
                self.next_load = id.wrapping_add(1);
                self.s.loads.push(HaulLoad {
                    id,
                    kind: spot.load as u8,
                    at: feet.arr(),
                    by: Some(who),
                });
                self.free(who);
                did.push(Did::Say);
            }
            Act::Drop => {
                if self.sets_down(who, road.lands(feet)) {
                    did.push(Did::Say);
                }
            }
            Act::Light => {
                let i = arg as usize;
                let (Some(at), Some(l)) = (road.lamps.get(i), carried_by(&self.s, who)) else {
                    return;
                };
                let can = l.kind == Load::Can as u8;
                if !can || self.s.lamps & 1 << i != 0 || !near(feet, *at, REACH + 10.0, 40.0) {
                    return;
                }
                self.s.loads.retain(|l| l.by != Some(who));
                self.s.lamps |= 1 << i;
                did.push(Did::Log(format!("[haul] waylamp {i} burns")));
                did.push(Did::Say);
            }
            Act::Ring => {
                let at = self.stop(road).filter(|s| s.what == What::Rest);
                if at.is_some_and(|s| self.s.x >= s.x - 1.0)
                    && near(feet, self.cart(road), PUSH_REACH, 40.0)
                {
                    self.passes(road, did);
                }
            }
            Act::Push | Act::Turn | Act::Take => {}
        }
    }

    /// They do something: a hand on a thing, a blow.
    pub fn stirs(&mut self, who: PlayerId) {
        if let Some(b) = self.busy.iter_mut().find(|b| b.0 == who) {
            b.2 = 0.0;
        }
    }

    /// How many have a hand in it: nothing waits for somebody who is away.
    fn hands_on(&self) -> usize {
        usize::from(self.s.hands).max(1)
    }

    /// Who walks about, and who has stood there for long. (Up and down one may be carried, by the cage.)
    fn stirred(&mut self, dt: f32, now: &Now) {
        self.busy.retain(|b| now.people.iter().any(|p| p.id == b.0));
        for p in now.people {
            match self.busy.iter_mut().find(|b| b.0 == p.id) {
                Some(b) if (b.1.x - p.feet.x).abs() > 8.0 => (b.1, b.2) = (p.feet, 0.0),
                Some(b) => b.2 += dt,
                None => self.busy.push((p.id, p.feet, 0.0)),
            }
        }
        let hands = self.busy.iter().filter(|b| b.2 < AWAY).count();
        self.s.hands = hands.clamp(1, 255) as u8;
        let wants = if self.hung_t >= HANGS {
            1
        } else {
            hoist_hands(self.hands_on())
        };
        self.s.wants = wants as u8;
    }

    // ---- The step -------------------------------------------------------------------------------------------------

    /// The next stop is done with.
    fn passes(&mut self, road: &Road, did: &mut Vec<Did>) {
        let Some(s) = self.stop(road) else {
            return;
        };
        did.push(Did::Log(format!(
            "[haul] {:?} done ({:?} {}) at {:.0}s oil={:.0} players={}",
            s.what,
            road.pieces[s.piece].kind,
            road.pieces[s.piece].shape,
            self.s.secs,
            self.s.oil,
            self.n
        )));
        if s.what == What::Rest {
            self.wave_t = 15.0;
        }
        self.s.stop += 1;
        // (What was poured before she rolled is the oil the start asks for next.)
        let early = s.what == What::Push && self.pours(road);
        self.s.count = if early { self.s.count } else { 0 };
        (self.hall, self.hall_t) = (false, 0.0);
        self.hung_t = 0.0;
        did.extend([Did::Say, Did::Tell]);
    }

    pub fn tick(&mut self, dt: f32, now: &Now, road: &Road, did: &mut Vec<Did>) {
        self.n = now.people.len().max(1);
        self.s.party = self.s.party.max(self.n.min(255) as u8);
        if self.stage().over() {
            return;
        }
        self.stirred(dt, now);
        let dt = dt * self.hurry;
        self.hands(dt, now, road, did);
        self.carried(now, road, did);
        for t in &mut self.spots {
            *t = (*t - dt).max(0.0);
        }
        self.turned(dt, road, did);
        if self.stage() == Stage::Waits {
            if self.s.push.is_empty() {
                self.shown(road);
                return;
            }
            self.s.stage = Stage::Rolls as u8;
            did.push(Did::Log(format!(
                "[haul] off she goes, with {} player(s)",
                self.n
            )));
        }
        if !self.rests(road) {
            self.s.secs += dt;
        }
        let cart = self.cart(road);
        let middle = cart - V2::new(0.0, 24.0);
        let hang = now.foes.iter().filter(|f| near(**f, middle, HANG, 44.0));
        self.s.hang = hang.count().min(255) as u8;
        self.seen_to(dt, now, road, did);
        self.burns(dt, road, did);
        self.goes(dt, road, did);
        self.waves(dt, now, road, did);
        self.shown(road);
    }

    /// At the Halfway House, as long as nobody rings.
    pub fn rests(&self, road: &Road) -> bool {
        rests(&self.s, road)
    }

    fn shown(&mut self, road: &Road) {
        for (i, w) in self.works.iter().enumerate() {
            let k = if road.works[i].kind == WorkKind::Shutter {
                10.0
            } else {
                1.0
            };
            self.s.works[i] = (w * k) as u16;
        }
        for (i, t) in self.spots.iter().enumerate() {
            self.s.spots[i] = t.ceil().min(255.0) as u8;
        }
    }

    /// Who has let go without a word: gone, fallen, thrown off, or not heard of any more.
    fn hands(&mut self, dt: f32, now: &Now, road: &Road, did: &mut Vec<Did>) {
        for h in &mut self.heard {
            h.1 += dt;
        }
        let cart = self.cart(road);
        let s = &self.s;
        let holds = |id: PlayerId| {
            let p = now.people.iter().find(|p| p.id == id && p.stands)?;
            let heard = self.heard.iter().any(|h| h.0 == id && h.1 < LETS_GO);
            heard.then_some(p.feet)
        };
        let gone: Vec<PlayerId> = (s.push.iter())
            .filter(|id| !holds(**id).is_some_and(|f| near(f, cart, PUSH_REACH + 24.0, 48.0)))
            .chain(s.turn.iter().filter_map(|(id, w)| {
                let at = road.work_at(usize::from(*w), s);
                let there = holds(*id)
                    .zip(at)
                    .is_some_and(|(f, at)| near(f, at, REACH + 24.0, 48.0));
                (!there).then_some(id)
            }))
            .copied()
            .collect();
        for id in gone {
            self.free(id);
            did.push(Did::Say);
        }
    }

    /// What is carried goes along; at the cart a can is poured, at the hole a plank is laid.
    fn carried(&mut self, now: &Now, road: &Road, did: &mut Vec<Did>) {
        let cart = self.cart(road);
        let hole = self.stop(road).filter(|s| s.what == What::Planks);
        let hole = hole.map(|s| V2::new(s.over, road.height(s.x)));
        let fits = self.s.oil <= 100.0 - CAN * 0.5 || self.pours(road);
        let (mut poured, mut laid) = (0, 0);
        let mut lost = Vec::new();
        for l in &mut self.s.loads {
            let Some(by) = l.by else {
                continue;
            };
            let Some(p) = now.people.iter().find(|p| p.id == by) else {
                lost.push(by);
                continue;
            };
            if p.feet.x.is_finite() && p.feet.y.is_finite() {
                l.at = p.feet.arr();
            }
            if !p.stands {
                lost.push(by);
                continue;
            }
            match Load::from_num(l.kind) {
                Some(Load::Can)
                    if (fits && poured == 0) && near(p.feet, cart, POUR_REACH, 60.0) =>
                {
                    poured += 1;
                    l.kind = 0;
                }
                Some(Load::Plank)
                    if hole.is_some_and(|h| near(p.feet, h, PLANK_REACH + 30.0, 56.0)) =>
                {
                    laid += 1;
                    l.kind = 0;
                }
                _ => {}
            }
        }
        for who in lost {
            let at = carried_by(&self.s, who).map_or(cart, |l| V2::from_arr(l.at));
            self.sets_down(who, at);
            did.push(Did::Say);
        }
        if poured + laid == 0 {
            return;
        }
        self.s.loads.retain(|l| l.kind != 0);
        if poured > 0 {
            self.s.oil = (self.s.oil.max(0.0) + CAN).min(100.0);
            did.push(Did::Log(format!(
                "[haul] oil poured: {:.0} at {:.0}s",
                self.s.oil, self.s.secs
            )));
            let first = self.stop(road).is_some_and(|s| s.what == What::Push);
            if first || self.pours(road) {
                self.s.count = self.s.count.saturating_add(1);
            }
        }
        if laid > 0 {
            self.s.count = self.s.count.saturating_add(laid);
            did.push(Did::Log(format!("[haul] planks laid: {}", self.s.count)));
        }
        did.push(Did::Say);
    }

    /// The next stop wants oil.
    fn pours(&self, road: &Road) -> bool {
        self.stop(road).is_some_and(|s| s.what == What::Pour)
    }

    fn turned(&mut self, dt: f32, road: &Road, did: &mut Vec<Did>) {
        let n = self.hands_on();
        for i in 0..self.works.len() {
            let hands = turners(&self.s, i).count();
            let more: f32 = [1.0, 0.5, 0.3].iter().take(hands).sum();
            let w = &mut self.works[i];
            match road.works[i].kind {
                WorkKind::Cage => {}
                WorkKind::Winch => {
                    let home = *w >= 100.0;
                    if home {
                        continue;
                    }
                    if hands > 0 {
                        *w = (*w + dt * more * 100.0 / WINCH).min(100.0);
                    } else {
                        *w = (*w - dt * slips(n)).max(0.0);
                    }
                    if *w >= 100.0 {
                        did.push(Did::Log(format!("[haul] winch {i} is home")));
                        did.push(Did::Say);
                    }
                }
                WorkKind::Shutter => {
                    let full = shut_for(self.n);
                    let was = *w > 0.0;
                    if hands > 0 {
                        *w = (*w + dt * more * full / SHUTTER).min(full);
                    } else {
                        *w = (*w - dt).max(0.0);
                    }
                    if was != (*w > 0.0) {
                        did.push(Did::Say);
                    }
                }
            }
        }
    }

    /// Whether what the next stop wants has been seen to.
    fn seen_to(&mut self, dt: f32, now: &Now, road: &Road, did: &mut Vec<Did>) {
        let Some(stop) = self.stop(road).copied() else {
            return;
        };
        let here = self.s.x >= stop.x - 1.0;
        let done = match stop.what {
            What::Push => !self.s.push.is_empty(),
            What::Pour => self.s.count > 0,
            What::Gate => {
                let all = road.works_of(stop.piece).count();
                let home = road.works_of(stop.piece);
                let home = home.filter(|i| self.works[*i] >= 100.0).count();
                home >= wanted(self.hands_on()).min(2).min(all)
            }
            What::Planks => usize::from(self.s.count) >= planks_wanted(self.hands_on()),
            What::Lamps => {
                let (lit, all) = self.lamps(road, stop.piece);
                lit >= wanted(self.hands_on()).min(all)
            }
            What::Hall if here => {
                if !self.hall {
                    self.hall = true;
                    let n = (foes(self.n) as f32 * HALL).ceil() as usize;
                    self.comes(n, now, road, did);
                    did.push(Did::Say);
                    self.hall_t = 0.0;
                    return;
                }
                self.hall_t += dt;
                self.s.count = now.foes.len().min(255) as u8;
                // (They are up in the step after this one.)
                self.hall_t > 1.0 && self.s.count == 0 || self.hall_t > HALL_ENDS
            }
            What::Hoist if here => {
                let hands = self.cage_hands(road);
                let was = self.s.lift;
                if hands == 1 && self.s.wants > 1 {
                    self.hung_t += dt;
                }
                self.s.lift =
                    (was + dt * hoists(self.hands_on(), hands, self.s.wants.into())).min(road.rise);
                if hands == 0 && self.hands_on() > 1 && self.hung_t < HANGS {
                    self.s.lift = (was - dt * 2.0).max(0.0);
                }
                self.s.lift >= road.rise
            }
            What::End if here => {
                self.s.stage = Stage::There as u8;
                self.s.v = 0.0;
                self.s.stop += 1;
                self.ends(did);
                return;
            }
            What::Hall | What::Hoist | What::End | What::Rest => false,
        };
        if done {
            self.passes(road, did);
        }
    }

    pub fn cage_hands(&self, road: &Road) -> usize {
        let cage = |i: u8| {
            let w = road.works.get(usize::from(i));
            w.is_some_and(|w| w.kind == WorkKind::Cage)
        };
        self.s.turn.iter().filter(|t| cage(t.1)).count()
    }

    /// How many lamps of a piece burn, and how many there are.
    pub fn lamps(&self, road: &Road, piece: usize) -> (usize, usize) {
        let lit = road
            .lamps_of(piece)
            .filter(|i| self.s.lamps & 1 << i != 0)
            .count();
        (lit, road.lamps_of(piece).count())
    }

    fn ends(&mut self, did: &mut Vec<Did>) {
        self.s.push.clear();
        self.s.turn.clear();
        did.push(Did::Log(format!(
            "[haul] {:?} after {:.0}s, falls={} lamps={} party={}",
            self.stage(),
            self.s.secs,
            self.s.falls,
            self.s.lamps.count_ones(),
            self.s.party
        )));
        did.extend([Did::Calm, Did::Say, Did::Tell]);
    }

    /// How much more the lamp eats here: in the wind, as far as its shutters stand open.
    pub fn draught(&self, road: &Road) -> f32 {
        let Some(s) = road.span(self.s.x, SpanKind::Draught) else {
            return 1.0;
        };
        let all = road.works_of(s.piece).count();
        let want = wanted(self.hands_on()).min(all).max(1);
        let shut = road.works_of(s.piece).filter(|i| self.works[*i] > 0.0);
        let open = 1.0 - (shut.count().min(want)) as f32 / want as f32;
        1.0 + (DRAUGHT - 1.0) * open
    }

    fn burns(&mut self, dt: f32, road: &Road, did: &mut Vec<Did>) {
        if self.rests(road) {
            (self.s.oil, self.s.cold) = ((self.s.oil + 12.0 * dt).min(100.0), 0.0);
            return;
        }
        let was = Lamp::of(self.s.oil);
        let eaten =
            eats(self.n) * self.draught(road) + held_by(self.n) * f32::from(self.s.hang.min(8));
        let eaten = eaten / self.lasts.clamp(1.0, 2.0);
        let least = if self.s.stop < 3 { TEACHES } else { 0.0 };
        self.s.oil = (self.s.oil - eaten * dt).max(least.min(self.s.oil));
        let lamp = Lamp::of(self.s.oil);
        if lamp != Lamp::Out {
            self.s.cold = (self.s.cold - THAWS * dt).max(0.0);
            self.out_t = 0.0;
        } else {
            self.out_t += dt;
            self.s.cold += dt * 100.0 / COLD;
        }
        if lamp != was {
            did.push(Did::Log(format!(
                "[haul] the lamp is {lamp:?} at {:.0}s",
                self.s.secs
            )));
            did.push(Did::Say);
        }
        if self.s.cold >= 100.0 {
            self.s.cold = 100.0;
            self.s.stage = Stage::Lost as u8;
            self.s.v = 0.0;
            self.ends(did);
        }
    }

    /// The thick of the dark keeps her: her lamp isn't bright enough for it.
    pub fn stuck(&self, road: &Road) -> bool {
        self.s.oil < bright(self.n) && road.in_span(self.s.x, SpanKind::Thick)
    }

    fn goes(&mut self, dt: f32, road: &Road, did: &mut Vec<Did>) {
        if self.stage() != Stage::Rolls {
            return;
        }
        let s = &mut self.s;
        let hands = s.push.len().min(SHOULDERS);
        let keeps = road.stops.get(usize::from(s.stop)).map_or(s.x, |s| s.x);
        if Lamp::of(s.oil) == Lamp::Out {
            // At most back to the last place that was seen to.
            let back = match usize::from(s.stop).checked_sub(1) {
                Some(i) => road.stops[i].x,
                None => road.from,
            };
            let drags = self.out_t > GRIPS && s.x > back && s.lift <= 0.0;
            s.v = if drags { -DRAGS } else { 0.0 };
            s.x = (s.x + s.v * dt).max(back.min(s.x));
            return;
        }
        let slope: Option<&Span> = road.span(s.x, SpanKind::Slope);
        let hang = (1.0 - held_by(self.n) * f32::from(s.hang)).max(0.0);
        let want = if slope.is_some() {
            (RUNAWAY - HELD_BACK * hands as f32).max(16.0)
        } else if s.oil < bright(self.n) && road.in_span(s.x, SpanKind::Thick) {
            0.0
        } else {
            let low = if Lamp::of(s.oil) == Lamp::Low {
                0.6
            } else {
                1.0
            };
            (rolls(self.n) + pushes(self.n, hands)) * low * hang
        };
        let step = if slope.is_some() && want > s.v {
            14.0
        } else {
            60.0
        } * dt;
        s.v += (want - s.v).clamp(-step, step);
        let to = s.x + s.v * dt;
        if let Some(sp) = slope
            && to >= sp.x1
            && s.v > TOO_FAST
        {
            s.oil = (s.oil - SPILLS).max(1.0);
            s.v = 4.0;
            let line = format!("[haul] she hits the bottom: oil {:.0}", s.oil);
            did.extend([Did::Log(line), Did::Say]);
        }
        s.x = to.min(keeps.max(s.x));
        if to >= keeps {
            s.v = 0.0;
        }
    }

    // ---- What comes out of the dark --------------------------------------------------------------------------------

    fn waves(&mut self, dt: f32, now: &Now, road: &Road, did: &mut Vec<Did>) {
        // (While the start teaches, and at the rest, the dark keeps to itself.)
        if self.s.stop < 3 || self.rests(road) || self.stage() != Stage::Rolls {
            return;
        }
        let what = self.stop(road).map(|s| s.what);
        if what == Some(What::End) || what == Some(What::Hall) && self.hall {
            return;
        }
        let hoist = what == Some(What::Hoist) && self.s.lift > 0.0;
        // (Near the rest nothing new comes.)
        if what == Some(What::Rest)
            && self
                .stop(road)
                .is_some_and(|s| s.x - self.s.x < 14.0 * TILE)
        {
            return;
        }
        let quick = match Lamp::of(self.s.oil) {
            Lamp::Out | Lamp::Low => 1.35,
            _ => 1.0,
        };
        self.wave_t -= dt * quick * if hoist { 1.5 } else { 1.0 };
        if self.wave_t > 0.0 {
            return;
        }
        self.wave_t = between_waves(self.n) * (0.85 + 0.3 * self.roll());
        let n = foes(self.n).saturating_sub(now.foes.len());
        self.comes(n, now, road, did);
    }

    /// `n` foes come: from where the lamp doesn't reach, ahead and behind, and not onto anybody's toes.
    fn comes(&mut self, n: usize, now: &Now, road: &Road, did: &mut Vec<Did>) {
        let cart = self.cart(road);
        let wide = road.zone.width as f32 * TILE;
        let hoist = self
            .stop(road)
            .filter(|s| s.what == What::Hoist && self.s.x >= s.x - 1.0);
        let mut out = Vec::new();
        for i in 0..n {
            let flies = if hoist.is_some() {
                i % 3 != 2
            } else {
                i % 3 == 1
            };
            let side = if (i + (self.dice & 1) as usize).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let off = shines(self.s.oil).max(90.0) + 20.0 + 90.0 * self.roll();
            let mut at = V2::new(cart.x + side * off, 0.0);
            if let Some(h) = hoist {
                // In the shaft they come in at its walls.
                at.x = h.x + side * 84.0;
                at.y = cart.y - 30.0 - 60.0 * self.roll();
            } else {
                at.x = at.x.clamp(40.0, wide - 40.0);
                at.y = road.zone_floor(at.x);
                if flies {
                    at.y -= 70.0 + 30.0 * self.roll();
                }
            }
            if now.people.iter().any(|p| near(p.feet, at, 40.0, 40.0)) {
                at.x = (at.x - side * 70.0).clamp(40.0, wide - 40.0);
            }
            out.push(Comes { at, flies });
        }
        if !out.is_empty() {
            did.push(Did::Log(format!(
                "[haul] {} come out of the dark at {:.0}s",
                out.len(),
                self.s.secs
            )));
            did.push(Did::Foes(out));
        }
    }

    /// Developer tools, tests: on to the stop `i`, everything before it seen to, with a full lamp.
    pub fn jump(&mut self, i: usize, road: &Road) {
        let i = i.min(road.stops.len() - 1);
        self.s.stage = Stage::Rolls as u8;
        self.s.stop = i as u8;
        self.s.count = 0;
        self.s.oil = 100.0;
        self.s.cold = 0.0;
        self.s.lift = 0.0;
        (self.hall, self.hall_t, self.wave_t) = (false, 0.0, 12.0);
        self.hung_t = 0.0;
        let before = |k: usize| road.stops[k].x + 2.0;
        let piece = road.pieces[road.stops[i].piece].x0 + 24.0;
        self.s.x = if i == 0 {
            road.from
        } else {
            before(i - 1).max(piece)
        };
    }
}

/// She stands at the Halfway House, and nobody has rung her bell yet.
pub fn rests(s: &HaulSnap, road: &Road) -> bool {
    let at = road.stops.get(usize::from(s.stop));
    at.is_some_and(|st| st.what == What::Rest && s.x >= st.x - 1.0)
}

/// What a journey was, for its pay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    pub won: bool,
    /// How much of the road lay behind the cart.
    pub way: f32,
    pub lamps: u32,
    pub secs: f32,
    pub falls: u16,
    pub level: u16,
}

impl Outcome {
    pub fn of(s: &HaulSnap, road: &Road, level: u16) -> Self {
        Self {
            won: s.stage == Stage::There as u8,
            way: road.way(s.x),
            lamps: s.lamps.count_ones(),
            secs: s.secs,
            falls: s.falls,
            level,
        }
    }
}

/// What the piece the cart is in is called.
pub fn place(s: &HaulSnap, road: &Road) -> Option<Kind> {
    road.piece_at(s.x).map(|(_, p)| p.kind)
}
