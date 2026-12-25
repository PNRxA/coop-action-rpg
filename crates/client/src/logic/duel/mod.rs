//! Friendly duels (docs/DUELS.md): what two players agree on, how rounds are won, and how both
//! clients come to the same end whatever is said late or at the same moment. Pure; the glue is
//! `nodes/game/duel.rs`.
//!
//! Each fighter owns a *duel light* of [`FULL`] points. Only its owner takes from it, so nobody can
//! be told that they were hit. A round is over for a fighter when their light is out, they were too
//! long outside the ring, its time is up, or the other one says that it is over for them: then they
//! give their **word**, the light they had. The two words of a round decide it ([`standing`]), and
//! as both sides hear both words, both come to the same result without asking each other. Two who
//! put each other out at the same moment both say 0: a drawn round.

use std::cmp::Ordering;

use coop_protocol::{DUEL_MAX_ROUNDS, DuelRing, DuelRules, DuelSnap, PlayerId};

pub mod ask;
pub mod bot;
pub mod ring;
#[cfg(test)]
mod sim;
#[cfg(test)]
mod tests;
pub mod watch;
pub mod weights;

/// A whole light.
pub const FULL: u16 = 1000;
/// Blows to land in a duel to hits: the flames one has.
pub const HITS: u16 = 12;
/// What one of them takes (rounded up: twelve put any light out).
pub const PER_HIT: u16 = FULL.div_ceil(HITS);
/// A round lasts this long at most.
pub const ROUND_SECS: f32 = 90.0;
/// The countdown, and the pause between two rounds.
pub const COUNT_SECS: f32 = 3.0;
pub const REST_SECS: f32 = 3.0;
/// Whoever isn't at their place after this long begins where they stand.
pub const PLACES_SECS: f32 = 8.0;
/// Outside the ring for this long, and the round is lost.
pub const OUTSIDE_SECS: f32 = 3.0;
/// Nothing heard of the other one for this long: broken off.
pub const SILENCE_SECS: f32 = 6.0;
/// How it stands is said again this often.
pub const SAY_EVERY: f32 = 1.0;

/// How long "Go" stays over the ring, and how long of that it fades.
const GO_SECS: f32 = 0.9;
const GO_FADE: f32 = 0.25;

/// The sign over the middle of the ring in a phase (its number) with `left` seconds to go: which (0 to
/// 2: 3, 2, 1; 3: Go), and how solid. The same for the two and for all who watch.
pub fn sign(phase: u8, left: f32) -> Option<(u32, f32)> {
    match phase {
        COUNTING | RESTING if left > 0.0 => {
            let n = left.ceil().min(3.0) as u32;
            Some((3 - n, 1.0))
        }
        FIGHTING => {
            let more = GO_SECS - (ROUND_SECS - left);
            (more > 0.0).then_some((3, (more / GO_FADE).min(1.0)))
        }
        _ => None,
    }
}

/// What a light shows: 0..=100, never 0 while there is some.
pub fn shown(light: u16) -> u16 {
    light.min(FULL).div_ceil(FULL / 100)
}

/// Blows that are still left of a light in a duel to hits.
pub fn hits_left(light: u16) -> u16 {
    halves_left(light).div_ceil(2)
}

/// The same in halves: a hard blow can take one flame and a half.
pub fn halves_left(light: u16) -> u16 {
    (u32::from(light.min(FULL)) * u32::from(HITS) * 2).div_ceil(u32::from(FULL)) as u16
}

pub fn default_rules() -> DuelRules {
    DuelRules {
        hits: false,
        best_of: 3,
        even: true,
    }
}

/// Rules as they came, made sense of.
pub fn sane_rules(r: DuelRules) -> DuelRules {
    DuelRules {
        best_of: if r.best_of >= 3 { 3 } else { 1 },
        ..r
    }
}

/// The rules in words, for the card and the feed: "first to 12 hits, best of 3, even footing".
pub fn rules_text(r: DuelRules) -> String {
    format!(
        "{}, {}, {}",
        if r.hits {
            "first to 12 hits"
        } else {
            "to the last light"
        },
        if r.best_of >= 3 {
            "best of 3"
        } else {
            "one round"
        },
        if r.even {
            "even footing"
        } else {
            "gear counts"
        }
    )
}

/// Duels of one character (saved with it): nothing else ever comes of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tally {
    pub fought: u32,
    pub won: u32,
}

impl Tally {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn add(&mut self, won: bool) {
        self.fought = self.fought.saturating_add(1);
        self.won = self.won.saturating_add(u32::from(won)).min(self.fought);
    }

    /// "Duels: 4 won of 7"; nothing for somebody who never fought one.
    pub fn text(&self) -> Option<String> {
        (self.fought > 0).then(|| {
            format!(
                "Duels: {} won of {}",
                self.won.min(self.fought),
                self.fought
            )
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Who has won what
// ---------------------------------------------------------------------------------------------

/// How a duel stands after the rounds both have given their word on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Standing {
    pub mine: u8,
    pub theirs: u8,
    /// Rounds both are done with; also the number (from 0) of the one that is next or on.
    pub rounds: u8,
    /// The last of them was drawn.
    pub drawn: bool,
    /// A drawn round is played again, once in a duel.
    pub again: bool,
    /// Decided: `Greater` = for us, `Equal` = nobody's.
    pub over: Option<Ordering>,
}

pub fn standing(best_of: u8, mine: &[u16], theirs: &[u16]) -> Standing {
    let mut s = Standing::default();
    let (mut counted, mut replayed) = (0, false);
    for (a, b) in mine.iter().zip(theirs) {
        if s.over.is_some() {
            break;
        }
        s.rounds += 1;
        (s.drawn, s.again) = (a == b, false);
        match a.cmp(b) {
            Ordering::Greater => s.mine += 1,
            Ordering::Less => s.theirs += 1,
            Ordering::Equal if !replayed => {
                (replayed, s.again) = (true, true);
                continue;
            }
            Ordering::Equal => {}
        }
        counted += 1;
        let need = best_of / 2 + 1;
        if s.mine >= need || s.theirs >= need || counted >= best_of {
            s.over = Some(s.mine.cmp(&s.theirs));
        }
    }
    s
}

// ---------------------------------------------------------------------------------------------
// One fighter's side
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// Walking to one's place; whether we are there (or have had long enough).
    Places {
        ready: bool,
    },
    /// 3, 2, 1.
    Count,
    Fight,
    /// Our word is given, theirs is on its way.
    Word,
    /// Between two rounds, counted down as well.
    Rest,
    Over(End),
}

impl Phase {
    pub fn num(self) -> u8 {
        match self {
            Phase::Places { ready } => u8::from(ready),
            Phase::Count => 2,
            Phase::Fight => 3,
            Phase::Word => 4,
            Phase::Rest => 5,
            Phase::Over(_) => 6,
        }
    }
}

/// Numbers of [`DuelSnap::phase`].
pub const AT_PLACE: u8 = 1;
pub const COUNTING: u8 = 2;
pub const FIGHTING: u8 = 3;
pub const RESTING: u8 = 5;
pub const DONE: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Won,
    Lost,
    Drawn,
    Off(Why),
}

impl End {
    /// It counts for the tally: broken off is as if it had never been.
    pub fn counts(self) -> bool {
        !matches!(self, End::Off(_))
    }
}

/// Why a duel was broken off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The connection to them (or ours) is gone, or a game was closed.
    Gone,
    /// They are there and say nothing.
    Silent,
    /// Something real hurt one of the two.
    Harm,
    /// The two don't agree that there is a duel.
    Stale,
}

impl Why {
    pub fn num(self) -> u8 {
        match self {
            Why::Gone => 0,
            Why::Silent => 1,
            Why::Harm => 2,
            Why::Stale => 3,
        }
    }

    pub fn from_num(n: u8) -> Self {
        match n {
            0 => Why::Gone,
            1 => Why::Silent,
            2 => Why::Harm,
            _ => Why::Stale,
        }
    }

    /// "The duel is off: ..."
    pub fn text(self) -> &'static str {
        match self {
            Why::Gone => "the connection was lost",
            Why::Silent => "no word for too long",
            Why::Harm => "something else joined in",
            Why::Stale => "it never got going",
        }
    }
}

/// What the world around says, each tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// Standing at our place.
    pub at_place: bool,
    pub inside: bool,
    /// So far from the ring that nobody can mean to come back ([`ring::FAR`]).
    pub far: bool,
}

/// What a tick or a message brought about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ev {
    /// The countdown shows this number now.
    Count(u8),
    /// Blows count from here.
    Begin,
    /// Whose round it was (`Equal`: nobody's).
    Round(Ordering),
    /// A fresh round: everything is filled up again.
    Fresh,
    Ended(End),
}

/// A duel of ours.
#[derive(Debug, Clone, PartialEq)]
pub struct Duel {
    pub id: u32,
    pub them: PlayerId,
    pub rules: DuelRules,
    pub ring: DuelRing,
    pub phase: Phase,
    /// Seconds in this phase.
    pub t: f32,
    pub light: u16,
    /// How strong our character is ([`weights::soft_ratio`]).
    pub might: u32,
    mine: Vec<u16>,
    theirs: Vec<u16>,
    /// Their last word on how it stands for them.
    pub seen: Option<DuelSnap>,
    /// Seconds since anything was heard of them.
    silent: f32,
    /// Seconds spent outside the ring.
    pub outside: f32,
    gave_up: bool,
    /// The first round has begun, for us or for them.
    began: bool,
    /// Something to say, and since when nothing was said.
    say: bool,
    said: f32,
}

impl Duel {
    pub fn new(id: u32, them: PlayerId, rules: DuelRules, ring: DuelRing, might: u32) -> Self {
        Self {
            id,
            them,
            rules: sane_rules(rules),
            ring,
            phase: Phase::Places { ready: false },
            t: 0.0,
            light: FULL,
            might,
            mine: Vec::new(),
            theirs: Vec::new(),
            seen: None,
            silent: 0.0,
            outside: 0.0,
            gave_up: false,
            began: false,
            say: true,
            said: 0.0,
        }
    }

    pub fn standing(&self) -> Standing {
        standing(self.rules.best_of, &self.mine, &self.theirs)
    }

    /// The round that is on, from 0.
    pub fn round(&self) -> u8 {
        self.mine.len().min(self.theirs.len()) as u8
    }

    pub fn over(&self) -> Option<End> {
        match self.phase {
            Phase::Over(e) => Some(e),
            _ => None,
        }
    }

    pub fn fighting(&self) -> bool {
        self.phase == Phase::Fight
    }

    /// Seconds this phase still lasts.
    pub fn left(&self) -> f32 {
        let all = match self.phase {
            Phase::Places { .. } => PLACES_SECS,
            Phase::Count => COUNT_SECS,
            Phase::Fight => ROUND_SECS,
            Phase::Rest => REST_SECS,
            Phase::Word | Phase::Over(_) => 0.0,
        };
        (all - self.t).max(0.0)
    }

    /// What is left of their light, as they last said it.
    pub fn their_light(&self) -> u16 {
        self.seen.as_ref().map_or(FULL, |s| s.light.min(FULL))
    }

    fn go(&mut self, phase: Phase) {
        self.phase = phase;
        self.t = 0.0;
        self.say = true;
    }

    fn end(&mut self, e: End, out: &mut Vec<Ev>) {
        if self.over().is_none() {
            self.go(Phase::Over(e));
            out.push(Ev::Ended(e));
        }
    }

    /// Our word on the round that is on: our light as it is.
    fn give_word(&mut self, light: u16, out: &mut Vec<Ev>) {
        if self.mine.len() > self.theirs.len() || self.over().is_some() {
            return;
        }
        self.light = light;
        self.mine.push(light);
        self.go(Phase::Word);
        self.settle(out);
    }

    /// Both words are there: whose round it was, and what comes next.
    fn settle(&mut self, out: &mut Vec<Ev>) {
        if self.phase != Phase::Word || self.mine.len() > self.theirs.len() {
            return;
        }
        let i = self.mine.len() - 1;
        out.push(Ev::Round(self.mine[i].cmp(&self.theirs[i])));
        match self.standing().over {
            Some(Ordering::Greater) => self.end(End::Won, out),
            Some(Ordering::Less) => self.end(End::Lost, out),
            Some(Ordering::Equal) => self.end(End::Drawn, out),
            None => self.go(Phase::Rest),
        }
    }

    /// A blow takes `cost` of our light. False: no round is on.
    pub fn hurt(&mut self, cost: u16, out: &mut Vec<Ev>) -> bool {
        if !self.fighting() {
            return false;
        }
        self.light = self.light.saturating_sub(cost);
        self.say = true;
        if self.light == 0 {
            self.give_word(0, out);
        }
        true
    }

    pub fn tick(&mut self, dt: f32, ground: Ground) -> Vec<Ev> {
        let mut out = Vec::new();
        let before = self.left();
        self.t += dt;
        self.said += dt;
        self.silent += dt;
        if self.said >= SAY_EVERY {
            self.say = true;
        }
        if self.over().is_some() {
            return out;
        }
        if self.silent >= SILENCE_SECS {
            self.end(End::Off(Why::Silent), &mut out);
            return out;
        }
        if ground.far {
            return self.give_up();
        }
        let left = self.left();
        match self.phase {
            Phase::Places { ready } => {
                if !ready && (ground.at_place || left <= 0.0) {
                    self.phase = Phase::Places { ready: true };
                    self.say = true;
                }
                self.start(&mut out);
            }
            Phase::Count | Phase::Rest => {
                if left <= 0.0 {
                    if self.phase == Phase::Rest {
                        self.light = FULL;
                        out.push(Ev::Fresh);
                    }
                    self.outside = 0.0;
                    self.began = true;
                    self.go(Phase::Fight);
                    out.push(Ev::Begin);
                } else if left.ceil() < before.ceil() {
                    out.push(Ev::Count(left.ceil() as u8));
                }
            }
            Phase::Fight => {
                // (Out and in again gains nothing: the time comes back as slowly as it went.)
                self.outside = if ground.inside {
                    (self.outside - dt).max(0.0)
                } else {
                    self.outside + dt
                };
                if self.outside >= OUTSIDE_SECS {
                    self.give_word(0, &mut out);
                } else if left <= 0.0 {
                    self.give_word(self.light, &mut out);
                }
            }
            Phase::Word | Phase::Over(_) => {}
        }
        out
    }

    /// Both at their places: the countdown.
    fn start(&mut self, out: &mut Vec<Ev>) {
        let they = self.seen.as_ref().is_some_and(|s| s.phase >= AT_PLACE);
        if self.phase == (Phase::Places { ready: true }) && they {
            self.go(Phase::Count);
            out.push(Ev::Count(COUNT_SECS as u8));
        }
    }

    /// Anything at all came from them.
    pub fn heard(&mut self) {
        self.silent = 0.0;
    }

    /// They said how it stands for them.
    pub fn on_snap(&mut self, s: &DuelSnap) -> Vec<Ev> {
        let mut out = Vec::new();
        if s.id != self.id {
            return out;
        }
        self.heard();
        // (Words are only ever added.)
        let known = self.theirs.len();
        if s.ends.len() > known {
            let more = s.ends.iter().take(DUEL_MAX_ROUNDS).skip(known);
            self.theirs.extend(more.map(|l| (*l).min(FULL)));
        }
        self.seen = Some(s.clone());
        self.began |= s.phase >= FIGHTING;
        if self.over().is_some() {
            return out;
        }
        if s.gave_up {
            self.end(End::Won, &mut out);
            return out;
        }
        self.start(&mut out);
        if self.theirs.len() > self.mine.len() {
            // It is over for them: for us too, with what we have.
            self.give_word(self.light, &mut out);
        } else {
            self.settle(&mut out);
        }
        out
    }

    /// They (or their connection, or our own) broke it off.
    pub fn off(&mut self, why: Why) -> Vec<Ev> {
        let mut out = Vec::new();
        self.end(End::Off(why), &mut out);
        out
    }

    /// Down a hole beside the ring: the round is lost at once.
    pub fn fell(&mut self) -> Vec<Ev> {
        let mut out = Vec::new();
        if self.fighting() {
            self.give_word(0, &mut out);
        }
        out
    }

    /// We give the whole duel up. Before the first round it never got going, and nobody wins it.
    pub fn give_up(&mut self) -> Vec<Ev> {
        let mut out = Vec::new();
        if !self.began {
            return self.off(Why::Stale);
        }
        if self.over().is_none() {
            self.gave_up = true;
            self.end(End::Lost, &mut out);
        }
        out
    }

    /// They walked out of the zone.
    pub fn they_left(&mut self) -> Vec<Ev> {
        if !self.began {
            return self.off(Why::Stale);
        }
        let mut out = Vec::new();
        self.end(End::Won, &mut out);
        out
    }

    pub fn snap(&self) -> DuelSnap {
        DuelSnap {
            id: self.id,
            foe: self.them,
            rules: self.rules,
            ring: self.ring,
            phase: self.phase.num(),
            left: self.left(),
            light: self.light,
            ends: self.mine.clone(),
            gave_up: self.gave_up,
            might: self.might,
        }
    }

    /// What to say to the zone now, if anything.
    pub fn take_say(&mut self) -> Option<DuelSnap> {
        if !std::mem::take(&mut self.say) {
            return None;
        }
        self.said = 0.0;
        Some(self.snap())
    }

    /// Somebody came in, or another client runs the zone now.
    pub fn say_again(&mut self) {
        self.say = true;
    }
}

// ---------------------------------------------------------------------------------------------
// The victim judges
// ---------------------------------------------------------------------------------------------

/// What became of a blow (`DuelMsg::Met::how`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    Taken,
    Dodged,
    Deflected,
    /// It came while the last one still shook us, or no round was on.
    Nothing,
}

impl How {
    pub fn num(self) -> u8 {
        self as u8
    }

    pub fn from_num(n: u8) -> Self {
        match n {
            0 => How::Taken,
            1 => How::Dodged,
            2 => How::Deflected,
            _ => How::Nothing,
        }
    }
}

/// Untouchable for this long after a blow. (A foe's leaves one alone for a second: too long for two
/// who only have each other.)
const SAFE_SECS: f32 = 0.5;
/// The same where blows are counted: time to part and begin anew, whoever is the quicker.
const SAFE_HITS_SECS: f32 = 1.75;

pub fn safe_secs(rules: DuelRules) -> f32 {
    if rules.hits {
        SAFE_HITS_SECS
    } else {
        SAFE_SECS
    }
}
/// A dash still counts this long after it ended: they struck at where they saw us.
pub const DODGE_GRACE: f32 = 0.1;
/// A slash turns a blow aside for this much longer than it does a foe's shot, for the same reason.
pub const DEFLECT_GRACE: f32 = 0.1;

/// Us, at the moment a blow arrives.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stance {
    /// Seconds since we were last in a dash or a blink (0: in one).
    pub since_dash: f32,
    /// Seconds since the last blow we took.
    pub since_hurt: f32,
    /// Seconds into our own slash (none for a plunging one: it can't face anything).
    pub swing: Option<f32>,
    pub facing: i8,
    pub x: f32,
}

/// `safe`: [`safe_secs`]. `window`: how long a slash turns shots aside (`tuning.json`, times the timing option unless the
/// footing is even).
pub fn judge(s: &Stance, kind: weights::Kind, from_x: f32, window: f32, safe: f32) -> How {
    if s.since_dash <= DODGE_GRACE {
        return How::Dodged;
    }
    if kind.small() {
        // (It neither shakes anybody nor waits until they are steady again.)
        return How::Taken;
    }
    if s.since_hurt < safe {
        return How::Nothing;
    }
    // (Right on top of us there is no wrong side.)
    let d = from_x - s.x;
    let faces = d.abs() < 6.0 || (d > 0.0) == (s.facing > 0);
    if faces && s.swing.is_some_and(|age| age <= window + DEFLECT_GRACE) {
        return How::Deflected;
    }
    How::Taken
}

/// What a blow of `weight` costs our light. `ratio`: how their character compares with ours (1 on
/// even footing).
pub fn cost(rules: DuelRules, kind: weights::Kind, weight: u16, ratio: f32, shell: bool) -> u16 {
    let w = f32::from(weight.min(weights::MOST)) * if shell { 0.5 } else { 1.0 };
    let c = if rules.hits {
        if kind.small() {
            // (Several bites make a hit.)
            w * weights::SMALL_TO_HIT
        } else {
            let one = weight.clamp(PER_HIT, weights::HARDEST_HIT);
            f32::from(one) * if shell { 0.5 } else { 1.0 }
        }
    } else {
        w * ratio.clamp(weights::RATIO_MIN, weights::RATIO_MAX)
    };
    (c.round() as u16).clamp(1, FULL)
}

/// Where the two are asked to stand: a quarter of the ring from its ends, whoever stands further
/// left on the left.
pub fn place(ring: &DuelRing, me_x: f32, them_x: f32, me: PlayerId, them: PlayerId) -> f32 {
    let mid = (ring.x0 + ring.x1) / 2.0;
    let off = ((ring.x1 - ring.x0) / 4.0).min(64.0);
    let left = if (me_x - them_x).abs() < 2.0 {
        me < them
    } else {
        me_x < them_x
    };
    if left { mid - off } else { mid + off }
}
