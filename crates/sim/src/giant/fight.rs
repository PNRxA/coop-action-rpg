//! The course of the fight. The zone tells it who is where and how its parts stand ([`Now`]), moves it on
//! ([`Fight::tick`]) and does what it asks for ([`Did`]).
//!
//! Everything a player sees is in [`GiantSnap`]; what is only kept here (when a hand moves next, how fast a part gives) is made up
//! anew when a zone goes on from a snapshot.

use super::crew;
use super::pose::{self, FARTHEST, Hand, NEAREST, sign};
use super::{Act, Does, Ground, LAMP_REACH, Looks, Part, SLACK, Stage, TAKE_REACH, WINCH_REACH};
use crate::math::{V2, between};
use coop_protocol::{GiantHand, GiantLantern, GiantSnap, PlayerId};

/// Time to come down here once it was called, and once the bell was rung (s).
pub const COMING: f32 = 120.0;
pub const RUNG: f32 = 6.0;
/// How long the stages without a fight take (s).
pub const RISING: f32 = 8.5;
pub const LETS_GO: f32 = 17.0;
pub const GOES: f32 = 9.0;
/// The parts of the fight should take so long; past it everything counts for more. And however well it holds on, it is
/// over after [`LONGEST`].
const PAR: [f32; 3] = [170.0, 150.0, 170.0];
pub const LONGEST: f32 = 15.0 * 60.0;
/// It holds still for so long at the beginning of a part (it rises).
const SETTLES: f32 = pose::RISES + 0.4;
/// Its hands lie open after their knots come undone, after a flare, after a winch is home (s).
const OPEN: f32 = 11.0;
pub const FLARE: f32 = 9.0;
const SLIPPED: f32 = 8.0;
/// The speed of a sweep (px/s).
const SWEEPS: f32 = 400.0;
/// With everybody down for so long it goes; with nobody out on the landing for so long, too.
const ALL_DOWN: f32 = 3.0;
const NOBODY_OUT: f32 = 40.0;
/// Somebody who was out on the landing counts for the crew this long (s).
const COUNTS: f32 = 30.0;
/// How long back the pace at which a part comes undone is looked at (s).
pub const RATE_WINDOW: f32 = 4.0;
/// Between two warnings of its at least this long, so that nobody has to look two ways in one moment (s).
const APART: f32 = 0.75;
/// A hand over the lamp takes so much of its flame a second.
const COVER_TAKES: f32 = 4.0;
const COVERS: f32 = 5.0;
const REACHES: f32 = 3.6;
/// A hand comes out for the lamp this often in the last part (s).
const REACH_EVERY: f32 = 30.0;

/// Somebody at the landing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct One {
    pub id: PlayerId,
    pub feet: V2,
    pub stands: bool,
}

/// What the zone knows at a step.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub people: &'a [One],
    /// What is left of each part, 0 to 1 (0: undone, or not there).
    pub left: [f32; 6],
    /// Ravels that are up.
    pub ravels: usize,
}

/// What it asks of the zone.
#[derive(Debug, Clone, PartialEq)]
pub enum Did {
    /// The part is there now, whole.
    Up(Part),
    /// It is gone, though nobody undid it.
    Gone(Part),
    /// So many ravels climb out, at these places on the floor.
    Ravels(Vec<V2>),
    /// All of them fold up.
    RavelsGone,
    /// A bit of masonry flicked at somebody, from there.
    Flicked {
        side: usize,
        from: V2,
        at: V2,
    },
    /// Masonry falls on these spots of the floor (the last ones later).
    Shed(Vec<V2>),
    /// Everybody has to know at once.
    Say,
    /// The world hears how it stands.
    Tell,
    Log(String),
}

/// Kept for each part.
#[derive(Debug, Clone, Copy, Default)]
struct Pace {
    was: f32,
    /// The same, for its windings.
    before: f32,
    /// Share of its health it loses a second, lately.
    rate: f32,
}

#[derive(Debug, Clone)]
pub struct Fight {
    pub s: GiantSnap,
    pub g: Ground,
    crew: f32,
    flame: f32,
    winch: [f32; 2],
    flare: f32,
    /// Who turns which winch.
    turns: Vec<(PlayerId, usize)>,
    /// When each was last seen out on the landing (seconds of the fight's own clock).
    out: Vec<(PlayerId, f32)>,
    clock: f32,
    rest: [f32; 2],
    head_rest: f32,
    /// No warning before this.
    quiet: f32,
    reach_t: f32,
    drop_t: f32,
    ravel_t: f32,
    down_t: f32,
    alone_t: f32,
    pace: [Pace; 6],
    /// Seconds each part can't be got at yet.
    shut: [f32; 6],
    /// What each part gives now (percent): what the zone puts on its foe.
    pub gives: [f32; 6],
    next_lantern: u8,
    /// Whom each hand went for last, so that it isn't always the same one.
    last: [Option<PlayerId>; 2],
    dice: u32,
    /// Its warnings take so much longer (an option of whoever is alone here).
    pub windups: f32,
    /// How much lighter it is to undo: 1, but in tests that can't wait.
    pub light: f32,
}

fn low(up: f32) -> bool {
    (-8.0..64.0).contains(&up)
}

impl Fight {
    pub fn new(g: Ground, seed: u32) -> Self {
        Self::from(GiantSnap::default(), g, seed)
    }

    /// Goes on from how it stood.
    pub fn from(mut s: GiantSnap, g: Ground, seed: u32) -> Self {
        sane(&mut s, &g);
        let crew = f32::from(s.crew) / 10.0;
        Self {
            crew: crew.max(1.0),
            flame: f32::from(s.flame),
            winch: s.winch.map(f32::from),
            flare: f32::from(s.flare) / 10.0,
            turns: Vec::new(),
            out: Vec::new(),
            clock: 0.0,
            rest: [1.5, 2.5],
            head_rest: 5.0,
            quiet: 1.0,
            reach_t: 12.0,
            drop_t: 6.0,
            ravel_t: 2.0,
            down_t: 0.0,
            alone_t: 0.0,
            pace: [Pace {
                was: -1.0,
                ..Pace::default()
            }; 6],
            shut: std::array::from_fn(|n| {
                if s.shut & (1 << n) == 0 {
                    0.0
                } else {
                    crew::SHUT
                }
            }),
            gives: [100.0; 6],
            next_lantern: s.lanterns.iter().map(|l| l.id).max().unwrap_or(0),
            last: [None; 2],
            dice: seed | 1,
            windups: 1.0,
            light: 1.0,
            s,
            g,
        }
    }

    pub fn stage(&self) -> Stage {
        Stage::from_num(self.s.stage)
    }

    /// For how many players it is scaled.
    pub fn crew(&self) -> f32 {
        self.crew
    }

    /// Whether somebody turns a winch or carries a lantern: ravels go for those first.
    pub fn busy(&self, id: PlayerId) -> bool {
        self.turns.iter().any(|(p, _)| *p == id) || self.carries(id).is_some()
    }

    pub fn carries(&self, id: PlayerId) -> Option<u8> {
        let mine = |l: &&GiantLantern| l.by == Some(id);
        self.s.lanterns.iter().find(mine).map(|l| l.id)
    }

    fn roll(&mut self, n: usize) -> usize {
        self.dice = crate::enemy_ai::defs::mix(self.dice.wrapping_add(0x9e37_79b9));
        self.dice as usize % n.max(1)
    }

    /// Between 0 and 1.
    fn chance(&mut self) -> f32 {
        self.roll(4096) as f32 / 4096.0
    }

    /// Nobody has called it, as before the first time.
    fn anew(&mut self) {
        let (slot, dice) = (self.s.slot, self.dice);
        *self = Self::new(self.g, dice);
        self.s.slot = slot;
    }

    // ---- What players ask for ----------------------------------------------------------------------

    /// It is called at `unix`, by somebody or by the clock.
    pub fn call(&mut self, unix: u64, by: Option<PlayerId>, did: &mut Vec<Did>) -> bool {
        if self.stage() != Stage::Calm {
            return false;
        }
        self.anew();
        self.s.fight = unix.max(1);
        self.s.by = by;
        self.s.stage = Stage::Coming.num();
        self.s.t = COMING;
        let how = if by.is_none() {
            "by the clock"
        } else {
            "called"
        };
        did.push(Did::Log(format!("[giant] fight {unix}: it comes, {how}")));
        did.extend([Did::Say, Did::Tell]);
        true
    }

    /// `one` asks for `act`. True if that changed anything.
    pub fn act(&mut self, one: One, act: Act, arg: u32, did: &mut Vec<Did>) -> bool {
        if !one.stands {
            return false;
        }
        let near = |p: V2, reach: f32| (one.feet - p).length() <= reach + SLACK;
        let fights = self.stage().fights();
        let done = match act {
            // (The zone does: it knows the time.)
            Act::Call => false,
            Act::Ring => {
                let waits = self.stage() == Stage::Coming && self.s.t > RUNG;
                if waits {
                    self.s.t = RUNG;
                    did.push(Did::Log("[giant] the bell: it comes now".to_owned()));
                }
                waits
            }
            Act::Take => {
                let free = self.carries(one.id).is_none();
                let l = self.s.lanterns.iter_mut().find(|l| u32::from(l.id) == arg);
                match l {
                    Some(l) if free && l.by.is_none() && near(V2::from_arr(l.at), TAKE_REACH) => {
                        l.by = Some(one.id);
                        self.turns.retain(|(p, _)| *p != one.id);
                        true
                    }
                    _ => false,
                }
            }
            Act::Drop => self.drop_lantern(one.id, one.feet),
            Act::Bring => {
                let has = self.carries(one.id).is_some();
                let ok = fights && has && near(self.g.lamp(), LAMP_REACH);
                if ok {
                    self.s.lanterns.retain(|l| l.by != Some(one.id));
                    self.fed(did);
                }
                ok
            }
            Act::Turn => {
                let side = arg as usize & 1;
                let ok = self.stage() == Stage::Haul
                    && self.winch[side] < 100.0
                    && self.carries(one.id).is_none()
                    && near(self.g.winches[side], WINCH_REACH);
                let known = self.turns.contains(&(one.id, side));
                if ok && !known {
                    self.turns.retain(|(p, _)| *p != one.id);
                    self.turns.push((one.id, side));
                }
                ok && !known
            }
            Act::Rest => {
                let n = self.turns.len();
                self.turns.retain(|(p, _)| *p != one.id);
                self.turns.len() != n
            }
        };
        if done {
            did.push(Did::Say);
        }
        done
    }

    fn drop_lantern(&mut self, id: PlayerId, feet: V2) -> bool {
        let (g, floor) = (self.g, self.g.floor);
        let Some(l) = self.s.lanterns.iter_mut().find(|l| l.by == Some(id)) else {
            return false;
        };
        l.by = None;
        // (It slides down to the floor, out where it can be got.)
        l.at = [between(feet.x, g.left + 24.0, g.right - 24.0), floor];
        true
    }

    fn fed(&mut self, did: &mut Vec<Did>) {
        self.s.fed = self.s.fed.saturating_add(1);
        self.flame = (self.flame + crew::lantern_gives(self.crew)).min(100.0);
        if self.s.fed < self.s.need {
            did.push(Did::Log(format!(
                "[giant] a lantern for the lamp: {} of {}",
                self.s.fed, self.s.need
            )));
            return;
        }
        self.flares(did);
    }

    /// The Low Lamp has had enough: it blazes up.
    pub fn flares(&mut self, did: &mut Vec<Did>) {
        self.s.fed = 0;
        self.flame = (self.flame + crew::FLARE_GIVES).min(100.0);
        self.flare = FLARE;
        did.push(Did::Log(
            "[giant] the lamp flares: it is dazzled".to_owned(),
        ));
        self.looks(Looks::Dazzled, FLARE);
        for side in 0..2 {
            match self.hand(side).does {
                Does::Haul => {
                    self.winch[side] = (self.winch[side] + 20.0).min(100.0);
                    if self.winch[side] >= 100.0 {
                        self.winch_home(side, did);
                    }
                }
                Does::Away | Does::Rise => {}
                // (In the air: it comes down first.)
                _ => self.lies_open(side, FLARE, did),
            }
        }
    }

    /// Somebody falls.
    pub fn fell(&mut self, id: PlayerId, feet: V2, did: &mut Vec<Did>) {
        self.turns.retain(|(p, _)| *p != id);
        self.drop_lantern(id, feet);
        if self.stage().fights() {
            self.flame = (self.flame - crew::fall_costs(self.crew)).max(0.0);
            did.push(Did::Log(format!(
                "[giant] #{} fell: the lamp burns at {:.0}",
                id.0, self.flame
            )));
        }
        did.push(Did::Say);
    }

    pub fn left(&mut self, id: PlayerId, feet: V2, did: &mut Vec<Did>) {
        self.turns.retain(|(p, _)| *p != id);
        self.out.retain(|(p, _)| *p != id);
        if self.drop_lantern(id, feet) {
            did.push(Did::Say);
        }
    }

    // ---- What it does ------------------------------------------------------------------------------

    pub fn hand(&self, side: usize) -> Hand {
        pose::hand(side, &self.s.hands[side])
    }

    fn moves(&mut self, side: usize, does: Does, len: f32, to: f32) {
        let from = self.hand(side).x;
        let h = &mut self.s.hands[side];
        *h = GiantHand {
            does: does.num(),
            no: h.no.wrapping_add(1),
            t: 0.0,
            len,
            from,
            to,
        };
    }

    fn looks(&mut self, l: Looks, len: f32) {
        let len = if l.warns() { len * self.windups } else { len };
        let h = &mut self.s.head;
        h.does = l.num();
        h.no = h.no.wrapping_add(1);
        (h.t, h.len) = (0.0, len);
    }

    fn goes_to(&mut self, stage: Stage, did: &mut Vec<Did>) {
        let was = self.stage();
        // (Where its chin was, for a head that goes from there.)
        self.s.head.from = pose::chin(&self.s);
        self.s.stage = stage.num();
        self.s.t = 0.0;
        did.push(Did::Log(format!(
            "[giant] {was:?} -> {stage:?} after {:.0} s, crew {:.1}, flame {:.0}",
            self.s.secs, self.crew, self.flame
        )));
        did.extend([Did::Say, Did::Tell]);
    }

    /// A hand's place is this far to its side at least and at most.
    fn within(&self, side: usize, x: f32) -> f32 {
        pose::within(&self.g, side, x)
    }

    fn undone(now: &Now, p: Part) -> bool {
        now.left[p as usize] <= 0.0
    }

    /// Moves everything on by `dt`.
    pub fn tick(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        self.clock += dt;
        let before = self.s.clone();
        match self.stage() {
            Stage::Calm => return,
            Stage::Coming => {
                self.s.t -= dt;
                if self.s.t <= 0.0 {
                    self.begins(now, did);
                }
                return;
            }
            Stage::Rising => {
                self.s.t += dt;
                self.hands_run(dt);
                self.rises(did);
            }
            Stage::LetsGo | Stage::Goes => {
                self.s.t += dt;
                self.hands_run(dt);
                self.ends(did);
            }
            Stage::Hands | Stage::Haul | Stage::Over => {
                self.s.t += dt;
                self.s.secs += dt;
                self.hands_run(dt);
                self.counts(dt, now);
                self.paces(dt, now);
                self.windings(dt, now, did);
                self.lanterns(dt, now, did);
                self.winches(dt, did);
                self.ravels(dt, now, did);
                self.fights(dt, now, did);
                self.looks_about(dt, now, did);
                self.goes_on(dt, now, did);
            }
        }
        self.s.crew = (self.crew * 10.0).round() as u16;
        self.s.flame = self.flame.ceil() as u8;
        self.s.flare = (self.flare * 10.0).ceil() as u8;
        self.s.winch = self.winch.map(|w| w.floor() as u8);
        let turning = |side: usize| self.turns.iter().filter(|(_, s)| *s == side).count();
        self.s.turning = [turning(0) as u8, turning(1) as u8];
        let moved = |a: &GiantSnap, b: &GiantSnap| {
            a.hands[0].no != b.hands[0].no
                || a.hands[1].no != b.hands[1].no
                || a.head.no != b.head.no
                || a.lanterns != b.lanterns
                || a.turning != b.turning
                || a.shut != b.shut
        };
        if moved(&before, &self.s) && !did.contains(&Did::Say) {
            did.push(Did::Say);
        }
    }

    fn hands_run(&mut self, dt: f32) {
        for h in &mut self.s.hands {
            h.t += dt;
        }
        self.s.head.t += dt;
    }

    fn begins(&mut self, now: &Now, did: &mut Vec<Did>) {
        self.crew = (now.people.len() as f32).clamp(1.0, crew::MOST);
        self.flame = 100.0;
        self.s.need = crew::need(self.crew);
        self.goes_to(Stage::Rising, did);
        for side in 0..2 {
            let x = self.g.mid + sign(side) * [262.0, 238.0][side];
            self.s.hands[side] = GiantHand {
                does: Does::Away.num(),
                no: 1,
                t: 0.0,
                len: [1.2, 2.6][side],
                from: x,
                to: x,
            };
        }
    }

    fn rises(&mut self, did: &mut Vec<Did>) {
        for side in 0..2 {
            let h = self.hand(side);
            if h.does == Does::Away && h.k >= 1.0 {
                self.moves(side, Does::Rise, 1.7, h.x);
            } else if h.does == Does::Rise && h.k >= 1.0 {
                self.moves(side, Does::Grip, 6.0, h.x);
            }
        }
        if self.s.t >= RISING {
            self.goes_to(Stage::Hands, did);
            for p in [
                Part::KnotLeft,
                Part::KnotRight,
                Part::SnagLeft,
                Part::SnagRight,
            ] {
                did.push(Did::Up(p));
            }
            self.rest = [1.2, 2.6];
            self.head_rest = 14.0;
            self.quiet = 0.8;
        }
    }

    fn ends(&mut self, did: &mut Vec<Did>) {
        let t = self.s.t;
        let content = self.stage() == Stage::LetsGo;
        // Its hands: it puts something down with the right one, lets go with the left, then with the right, and waves.
        let plan: [&[(f32, Does, f32)]; 2] = if content {
            [
                &[(0.0, Does::Grip, 9.0), (8.0, Does::Sink, 2.2)],
                &[
                    (0.4, Does::Shift, 1.6),
                    (2.0, Does::Give, 4.2),
                    (6.2, Does::Shift, 1.2),
                    (7.4, Does::Grip, 2.6),
                    (9.8, Does::Sink, 1.8),
                    (12.0, Does::Wave, 5.0),
                ],
            ]
        } else {
            [&[(1.0, Does::Sink, 2.0)], &[(2.0, Does::Sink, 2.0)]]
        };
        for (side, plan) in plan.iter().enumerate() {
            let Some((_, does, len)) = plan.iter().rev().find(|(at, ..)| t >= *at) else {
                continue;
            };
            let h = self.hand(side);
            if h.does != *does && h.does != Does::Away {
                let x = match does {
                    Does::Shift if t < 3.0 => self.g.mid + 150.0,
                    Does::Shift => self.g.mid + 230.0,
                    Does::Sink => self.g.mid + sign(side) * 170.0,
                    Does::Wave => self.g.mid + 180.0,
                    _ => h.x,
                };
                self.moves(side, *does, *len, x);
                did.push(Did::Say);
            }
        }
        if t >= if content { LETS_GO } else { GOES } {
            did.push(Did::Log(format!(
                "[giant] gone: {}",
                if content { "content" } else { "withdrawn" }
            )));
            self.anew();
            did.extend([Did::Say, Did::Tell]);
        }
    }

    /// Who takes part, and how strong that makes it.
    fn counts(&mut self, dt: f32, now: &Now) {
        for p in now.people.iter().filter(|p| self.g.out(p.feet)) {
            match self.out.iter_mut().find(|(id, _)| *id == p.id) {
                Some(o) => o.1 = self.clock,
                None => self.out.push((p.id, self.clock)),
            }
        }
        let clock = self.clock;
        self.out.retain(|(_, t)| clock - t < COUNTS);
        self.crew = crew::toward(self.crew, self.out.len() as u32, dt);
        self.s.need = crew::need(self.crew).max(self.s.fed + 1);
    }

    /// A winding of a part comes loose: a lantern falls, and the part is out of reach for a moment.
    fn windings(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        for p in Part::ALL {
            let n = p as usize;
            self.shut[n] = (self.shut[n] - dt).max(0.0);
            let (was, left) = (self.pace[n].before, now.left[n]);
            self.pace[n].before = left;
            // (A hand that is after the lamp is struck away all at once.)
            let due = p.stage() == self.stage() || p.stage() == Stage::Haul;
            if !due || left <= 0.0 || was <= 0.0 || crew::tight(p, left) >= crew::tight(p, was) {
                continue;
            }
            did.push(Did::Log(format!(
                "[giant] {p:?}: a winding is loose, {} left",
                crew::tight(p, left)
            )));
            self.sheds_lantern(did);
            match p {
                Part::KnotLeft | Part::KnotRight => {
                    let h = self.hand(n);
                    let to = h.x + sign(n) * if self.chance() < 0.5 { -130.0 } else { 130.0 };
                    let x = self.within(n, to);
                    self.moves(n, Does::Flinch, 1.3, x);
                    self.rest[n] = 1.2;
                }
                _ => self.shut[n] = crew::SHUT,
            }
            did.push(Did::Say);
        }
        let bit = |n: usize| u8::from(self.shut[n] > 0.0) << n;
        self.s.shut = (0..6).map(bit).sum();
    }

    /// How fast its parts come undone, and what a blow on them counts for by that.
    fn paces(&mut self, dt: f32, now: &Now) {
        self.flare = (self.flare - dt).max(0.0);
        let n = (self.stage().num() - Stage::Hands.num()) as usize;
        let tired = crew::tired(self.s.t, PAR[n]);
        let dazzled = self.flare > 0.0;
        let over = self.stage() == Stage::Over;
        for p in Part::ALL {
            let (left, pace) = (now.left[p as usize], &mut self.pace[p as usize]);
            let took = if pace.was >= 0.0 && left > 0.0 {
                (pace.was - left).max(0.0)
            } else {
                0.0
            };
            pace.was = left;
            pace.rate += (took / dt - pace.rate) * (dt / RATE_WINDOW).min(1.0);
            self.gives[p as usize] = crew::giving(
                crew::least_secs(p, over),
                pace.rate / tired / self.light,
                dazzled,
            ) * tired;
        }
    }

    // ---- The lamp, the lanterns, the winches ----------------------------------------------------------

    fn lanterns(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        // (One whose bearer is gone or down lies where they were.)
        let gone: Vec<PlayerId> = (self.s.lanterns.iter())
            .filter_map(|l| l.by)
            .filter(|by| !now.people.iter().any(|p| p.id == *by && p.stands))
            .collect();
        for id in gone {
            let at = now.people.iter().find(|p| p.id == id).map(|p| p.feet);
            let last = self.s.lanterns.iter().find(|l| l.by == Some(id));
            let at = at.or(last.map(|l| V2::from_arr(l.at)));
            self.drop_lantern(id, at.unwrap_or(self.g.lamp()));
        }
        for l in &mut self.s.lanterns {
            if let Some(p) = l.by.and_then(|by| now.people.iter().find(|p| p.id == by)) {
                // (Not told for it: everybody sees where they go.)
                l.at = [p.feet.x.round(), p.feet.y.round()];
            }
        }
        self.drop_t -= dt;
        if self.drop_t <= 0.0 && self.s.t > SETTLES {
            self.drop_t = crew::lantern_every(self.crew);
            self.sheds_lantern(did);
        }
    }

    /// A lost lantern falls out of its beard.
    fn sheds_lantern(&mut self, did: &mut Vec<Did>) {
        if self.s.lanterns.len() >= crew::lanterns_at_once(self.crew) {
            return;
        }
        let far = 90.0 + 300.0 * self.chance();
        let side = if self.chance() < 0.5 { -1.0 } else { 1.0 };
        let x = between(
            self.g.mid + side * far,
            self.g.left + 32.0,
            self.g.right - 32.0,
        );
        let used: Vec<u8> = self.s.lanterns.iter().map(|l| l.id).collect();
        loop {
            self.next_lantern = self.next_lantern.wrapping_add(1);
            if !used.contains(&self.next_lantern) {
                break;
            }
        }
        self.s.lanterns.push(GiantLantern {
            id: self.next_lantern,
            at: [x.round(), self.g.floor],
            by: None,
        });
        did.push(Did::Say);
    }

    fn winches(&mut self, dt: f32, did: &mut Vec<Did>) {
        if self.stage() != Stage::Haul {
            self.turns.clear();
            return;
        }
        let tired = crew::tired(self.s.t, PAR[1]);
        for side in 0..2 {
            let was = self.winch[side];
            if was >= 100.0 {
                continue;
            }
            let n = self.turns.iter().filter(|(_, s)| *s == side).count() as u8;
            let turns = crew::turners(n) * 100.0 / crew::winch_secs(self.crew) * tired * self.light;
            // (It runs back slowly, but not past a quarter it had reached: a pawl holds there.)
            let pawl = (was / 25.0).floor() * 25.0;
            let now = if n > 0 {
                was + turns * dt
            } else {
                (was - 1.5 * dt).max(pawl)
            };
            self.winch[side] = now.min(100.0);
            if now >= 100.0 {
                self.winch_home(side, did);
            }
        }
    }

    /// The line is back: its hand slips off, and lies open for a while.
    fn winch_home(&mut self, side: usize, did: &mut Vec<Did>) {
        self.turns.retain(|(_, s)| *s != side);
        did.push(Did::Log(format!("[giant] winch {side} is home")));
        let x = self.within(side, self.g.mid + sign(side) * 270.0);
        self.moves(side, Does::Open, SLIPPED, x);
        did.push(Did::Say);
    }

    fn ravels(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        let want = match self.stage() {
            Stage::Haul => crew::ravels(self.crew),
            Stage::Over => crew::ravels(self.crew) / 2,
            _ => 0,
        };
        self.ravel_t -= dt;
        if self.ravel_t > 0.0 || self.s.t < SETTLES || now.ravels >= want {
            return;
        }
        self.ravel_t = 10.0 / (1.0 + 0.15 * (self.crew - 1.0));
        let n = (want - now.ravels).min(1 + self.crew as usize / 3);
        let at = (0..n).map(|i| {
            let side = if (i + self.s.secs as usize).is_multiple_of(2) {
                -1.0
            } else {
                1.0
            };
            V2::new(
                self.g.mid + side * (34.0 + 26.0 * (i / 2) as f32),
                self.g.floor,
            )
        });
        did.push(Did::Ravels(at.collect()));
    }

    // ---- Its hands -----------------------------------------------------------------------------------

    fn lies_open(&mut self, side: usize, secs: f32, did: &mut Vec<Did>) {
        let h = self.hand(side);
        let x = self.within(side, h.x);
        if matches!(h.does, Does::Reach | Does::Cover) {
            did.push(Did::Gone(Part::knot(side)));
        }
        self.moves(side, Does::Open, secs, x);
        self.rest[side] = 0.8;
    }

    /// Seconds a hand lies before its next move. The fewer snags hold its hair back, the slower it is; a hand without its knot
    /// is tired; more players have it act sooner.
    fn rests(&self, now: &Now, side: usize) -> f32 {
        let stage = self.stage();
        let snags = [Part::SnagLeft, Part::SnagRight];
        let loose = snags.iter().filter(|p| Self::undone(now, **p)).count();
        let mut secs = match stage {
            Stage::Hands => 2.7,
            Stage::Haul => 4.5,
            _ => 2.4,
        };
        if stage == Stage::Hands {
            secs *= 1.0 + 0.2 * loose as f32;
            if Self::undone(now, Part::knot(side)) {
                secs *= 2.0;
            }
        }
        secs * (1.0 - 0.03 * (self.crew - 1.0)).max(0.6)
    }

    fn fights(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        self.quiet = (self.quiet - dt).max(0.0);
        self.reach_t -= dt;
        for side in 0..2 {
            let h = self.hand(side);
            let over = h.k >= 1.0;
            let knot = Part::knot(side);
            match h.does {
                Does::Rise | Does::Shift | Does::Open | Does::Flick | Does::Drum | Does::Flinch
                    if over =>
                {
                    self.grips(side, now);
                }
                Does::Slap if over => {
                    // (In the last part it often strikes twice.)
                    let twice =
                        self.stage() == Stage::Over && h.k >= 1.0 && self.s.hands[side].len < 1.0;
                    if twice {
                        let x = self.aims(side, now).unwrap_or(h.x);
                        self.warns(side, Does::Lift, 0.95, x);
                    } else {
                        self.grips(side, now);
                    }
                }
                Does::Lift if over => {
                    let again = self.stage() == Stage::Over && self.chance() < 0.4;
                    self.moves(side, Does::Slap, if again { 0.7 } else { 3.0 }, h.x);
                }
                Does::Draw if over => {
                    let to = pose::sweep_to(&self.g, side, h.x);
                    let len = (to - h.x).abs() / SWEEPS + 0.15;
                    self.moves(side, Does::Sweep, len, to);
                }
                Does::Sweep if over => self.grips(side, now),
                Does::Tap if over => self.moves(side, Does::Drum, 1.5, h.x),
                Does::Cock if over => {
                    self.moves(side, Does::Flick, 0.7, h.x);
                    self.flicks(side, now, did);
                }
                Does::Reach => {
                    if Self::undone(now, knot) && h.k > 0.05 {
                        self.flinches(side, did);
                    } else if over {
                        self.moves(side, Does::Cover, COVERS, self.g.mid);
                        did.push(Did::Log("[giant] a hand closes over the lamp".to_owned()));
                    }
                }
                Does::Cover => {
                    self.flame = (self.flame - COVER_TAKES * dt).max(0.0);
                    if Self::undone(now, knot) {
                        self.flinches(side, did);
                    } else if over {
                        did.push(Did::Gone(knot));
                        let x = self.within(side, self.g.mid + sign(side) * 220.0);
                        self.moves(side, Does::Shift, 1.0, x);
                    }
                }
                Does::Grip => self.lies(dt, side, now, did),
                // (Let go of while the lines were hauled at: it falls onto the landing.)
                Does::Haul if self.stage() != Stage::Haul => self.grips(side, now),
                Does::Away => {
                    let x = self.within(side, h.x);
                    self.moves(side, Does::Rise, 1.7, x);
                }
                _ => {}
            }
        }
    }

    fn flinches(&mut self, side: usize, did: &mut Vec<Did>) {
        let x = self.within(side, self.g.mid + sign(side) * 260.0);
        self.moves(side, Does::Flinch, 1.1, x);
        self.rest[side] = 2.0;
        did.push(Did::Log("[giant] struck away from the lamp".to_owned()));
    }

    fn grips(&mut self, side: usize, now: &Now) {
        let x = self.within(side, self.hand(side).x);
        self.rest[side] = self.rests(now, side);
        self.moves(side, Does::Grip, 60.0, x);
    }

    /// A warning: the other hand and the head wait a moment after it.
    fn warns(&mut self, side: usize, does: Does, len: f32, to: f32) {
        self.moves(side, does, len * self.windups, to);
        self.quiet = APART;
    }

    /// Whom hand `side` can get at on the floor: where they are. Not the same one again if there is somebody else.
    fn aims(&mut self, side: usize, now: &Now) -> Option<f32> {
        let (g, s) = (self.g, sign(side));
        let ok = |p: &&One| {
            let d = (p.feet.x - g.mid) * s;
            let up = g.floor - p.feet.y;
            p.stands && g.out(p.feet) && low(up) && d > NEAREST - 50.0 && d < FARTHEST + 40.0
        };
        let mut can: Vec<&One> = now.people.iter().filter(ok).collect();
        if can.len() > 1 {
            can.retain(|p| Some(p.id) != self.last[side]);
        }
        if can.is_empty() {
            return None;
        }
        let p = can[self.roll(can.len())];
        self.last[side] = Some(p.id);
        Some(self.within(side, p.feet.x))
    }

    /// It holds on, and thinks of something.
    fn lies(&mut self, dt: f32, side: usize, now: &Now, did: &mut Vec<Did>) {
        let stage = self.stage();
        if self.s.t < SETTLES {
            return;
        }
        if stage == Stage::Haul && self.winch[side] < 100.0 {
            let x = self.g.mid + sign(side) * 300.0;
            self.moves(side, Does::Haul, 1.0, x);
            return;
        }
        self.rest[side] -= dt;
        if self.rest[side] > 0.0 || self.quiet > 0.0 || self.flare > 0.0 {
            return;
        }
        let h = self.hand(side);
        let other = self.hand(1 - side);
        if stage == Stage::Over
            && self.reach_t <= 0.0
            && !matches!(other.does, Does::Reach | Does::Cover)
        {
            self.reach_t = REACH_EVERY;
            self.warns(side, Does::Reach, REACHES, self.g.mid);
            did.push(Did::Up(Part::knot(side)));
            did.push(Did::Log("[giant] a hand goes out for the lamp".to_owned()));
            return;
        }
        // Somebody right at its fingers: drum.
        let s = sign(side);
        let by = now.people.iter().any(|p| {
            let d = (p.feet.x - h.x) * s;
            p.stands && low(self.g.floor - p.feet.y) && (-80.0..70.0).contains(&d)
        });
        let dice = self.chance();
        let aim = self.aims(side, now);
        match aim {
            Some(_) if by && dice < 0.34 => self.warns(side, Does::Tap, 0.85, h.x),
            Some(x) if dice < 0.74 => {
                let len = if stage == Stage::Over { 1.1 } else { 1.25 };
                self.warns(side, Does::Lift, len, x);
            }
            Some(_) if dice < 0.9 => {
                // From the end that is nearer, over the longer way.
                let inner = self.within(side, self.g.mid);
                let outer = self.within(side, self.g.mid + s * FARTHEST);
                let from = if (h.x - inner).abs() < (h.x - outer).abs() {
                    inner
                } else {
                    outer
                };
                self.warns(side, Does::Draw, 1.15, from);
            }
            // (Nobody on its side, or for a change: somebody further off, or high up.)
            _ => self.warns(side, Does::Cock, 0.9, h.x),
        }
    }

    fn flicks(&mut self, side: usize, now: &Now, did: &mut Vec<Did>) {
        let g = self.g;
        let h = self.hand(side);
        let from = V2::new(h.x + sign(side) * -10.0, g.floor - 52.0);
        // Somebody not right beside it, if there is one.
        let ok = |p: &&One| p.stands && g.out(p.feet);
        let mut can: Vec<&One> = now.people.iter().filter(ok).collect();
        if can.iter().any(|p| (p.feet - from).length() > 120.0) {
            can.retain(|p| (p.feet - from).length() > 120.0);
        }
        if can.is_empty() {
            return;
        }
        let n = (1 + self.crew as usize / 4).min(4).min(can.len());
        let first = self.roll(can.len());
        for i in 0..n {
            let at = can[(first + i) % can.len()].feet - V2::new(0.0, 13.0);
            did.push(Did::Flicked { side, from, at });
        }
    }

    // ---- Its head ------------------------------------------------------------------------------------

    fn looks_about(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        let head = Looks::from_num(self.s.head.does);
        let over = self.s.head.t >= self.s.head.len;
        let stage = self.stage();
        match head {
            Looks::Breath if over => return self.looks(Looks::Sigh, 2.4),
            Looks::Swell if over => return self.looks(Looks::Hum, 1.6),
            Looks::Tremble if over => return self.looks(Looks::Shake, 0.8),
            Looks::Calm => {}
            _ if over => {
                self.looks(Looks::Calm, 60.0);
                self.head_rest = match stage {
                    Stage::Hands => 12.0,
                    Stage::Haul => 5.5,
                    _ => 5.0,
                };
            }
            _ => return,
        }
        self.head_rest -= dt;
        if self.head_rest > 0.0
            || self.quiet > 0.0
            || self.s.t < SETTLES
            || self.flare > 0.0
            || head != Looks::Calm
        {
            return;
        }
        let g = self.g;
        let on_top = |p: &One| p.stands && pose::shaken(&self.s, &g, p.feet);
        let climbed = now.people.iter().filter(|p| on_top(p)).count();
        self.quiet = APART;
        let dice = self.chance();
        if stage == Stage::Over && climbed > 0 && dice < 0.35 {
            return self.looks(Looks::Tremble, 1.5);
        }
        match stage {
            Stage::Hands => self.sheds(now, did),
            Stage::Haul if dice < 0.5 => self.sheds(now, did),
            Stage::Haul => self.looks(Looks::Swell, 1.1),
            _ if dice < 0.55 => self.looks(Looks::Breath, 1.2),
            _ if dice < 0.78 => self.looks(Looks::Swell, 1.0),
            _ => self.sheds(now, did),
        }
    }

    /// Masonry on marked spots: where some of them stand, and beside.
    fn sheds(&mut self, now: &Now, did: &mut Vec<Did>) {
        let g = self.g;
        let ok = |p: &&One| p.stands && g.out(p.feet);
        let can: Vec<&One> = now.people.iter().filter(ok).collect();
        self.looks(Looks::Shed, 1.8);
        if can.is_empty() {
            return;
        }
        let n = (2.0 + self.crew * 0.6).min(10.0) as usize;
        let first = self.roll(can.len());
        let spots = (0..n).map(|i| {
            let p = can[(first + i) % can.len()];
            let round = (i / can.len()) as f32;
            let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let x = p.feet.x + side * round * 46.0;
            V2::new(between(x, g.left + 16.0, g.right - 16.0), g.floor)
        });
        did.push(Did::Shed(spots.collect()));
    }

    // ---- How it goes on ------------------------------------------------------------------------------

    fn goes_on(&mut self, dt: f32, now: &Now, did: &mut Vec<Did>) {
        let g = self.g;
        let stands = now.people.iter().filter(|p| p.stands).count();
        self.down_t = if stands == 0 { self.down_t + dt } else { 0.0 };
        let out = now.people.iter().any(|p| g.out(p.feet));
        self.alone_t = if out { 0.0 } else { self.alone_t + dt };
        // (Alone, every fall is everybody's. The lamp counts those.)
        let all_down = now.people.len() > 1 && self.down_t >= ALL_DOWN;
        let why = if self.flame <= 0.0 {
            "the lamp is out"
        } else if all_down {
            "nobody stands"
        } else if self.alone_t >= NOBODY_OUT {
            "nobody is out on the landing"
        } else if self.s.secs >= LONGEST {
            "it is tired"
        } else {
            ""
        };
        if !why.is_empty() {
            did.push(Did::Log(format!("[giant] it goes: {why}")));
            return self.is_over(Stage::Goes, did);
        }
        if self.s.t < SETTLES {
            return;
        }
        let undone = |p: Part| Self::undone(now, p);
        match self.stage() {
            Stage::Hands => {
                for side in 0..2 {
                    // A knot that comes undone: the hand lies open, and lanterns fall.
                    let first = self.pace[side].rate > 0.0 && undone(Part::knot(side));
                    if first {
                        self.pace[side].rate = 0.0;
                        self.lies_open(side, OPEN, did);
                        did.push(Did::Log(format!("[giant] knot {side} is undone")));
                        self.sheds_lantern(did);
                        self.sheds_lantern(did);
                    }
                }
                let both = undone(Part::KnotLeft) && undone(Part::KnotRight);
                let open = (0..2).any(|s| {
                    let h = self.hand(s);
                    h.does == Does::Open && self.s.hands[s].t < 7.0
                });
                if both && !open {
                    self.goes_to(Stage::Haul, did);
                    self.head_rest = 6.0;
                    self.ravel_t = SETTLES + 1.0;
                    for side in 0..2 {
                        self.grips(side, now);
                    }
                }
            }
            Stage::Haul => {
                let home = self.winch.iter().all(|w| *w >= 100.0);
                if home && undone(Part::SnagLeft) && undone(Part::SnagRight) {
                    self.goes_to(Stage::Over, did);
                    for p in [Part::Keeping, Part::Line] {
                        did.push(Did::Up(p));
                    }
                    self.reach_t = 14.0;
                    self.head_rest = 6.0;
                    self.sheds_lantern(did);
                }
            }
            Stage::Over if undone(Part::Keeping) && undone(Part::Line) => {
                self.is_over(Stage::LetsGo, did);
            }
            _ => {}
        }
    }

    fn is_over(&mut self, stage: Stage, did: &mut Vec<Did>) {
        self.goes_to(stage, did);
        self.looks(Looks::Calm, 60.0);
        self.s.lanterns.clear();
        self.turns.clear();
        self.flare = 0.0;
        self.s.shut = 0;
        did.extend(Part::ALL.map(Did::Gone));
        did.push(Did::RavelsGone);
        for side in 0..2 {
            let x = self.within(side, self.hand(side).x);
            self.moves(side, Does::Shift, 0.8, x);
        }
    }

    // ---- Developer tools, tests -----------------------------------------------------------------------

    /// The winches are home.
    pub fn next(&mut self) {
        if self.stage() == Stage::Haul {
            self.winch = [99.99; 2];
            let id = PlayerId::ZONE;
            self.turns = vec![(id, 0), (id, 1)];
        }
    }

    pub fn lamp_out(&mut self) {
        self.flame = 0.0;
    }

    /// It comes at once.
    pub fn hurry(&mut self) {
        if self.stage() == Stage::Coming {
            self.s.t = self.s.t.min(0.1);
        }
    }
}

/// `s` as it can stand at this landing, whatever was sent.
fn sane(s: &mut GiantSnap, g: &Ground) {
    super::tame(s);
    for (side, h) in s.hands.iter_mut().enumerate() {
        let home = g.mid + sign(side) * 240.0;
        for x in [&mut h.from, &mut h.to] {
            // (0: it hasn't been anywhere yet.)
            let there = (*x - g.mid).abs() < g.right - g.left;
            *x = if there { *x } else { home };
        }
    }
    s.head.from = s.head.from.clamp(-400.0, 100.0);
    for l in &mut s.lanterns {
        l.at = [
            l.at[0].clamp(0.0, g.right + 64.0),
            l.at[1].clamp(0.0, g.floor + 64.0),
        ];
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
