//! Runs the zones that have players in them: one [`ZoneSim`] each, on two to four threads of their own.
//!
//! Three locks, never held together but in this order: the hub's, then a zone's inbox or the queue.
//! - **In**: the hub, which routes under its lock anyway, puts what a player says into the zone's
//!   [`Live::push`] in the same step in which it passes it on.
//! - **On**: a zone waits in the queue until its next step is due. The thread that takes it out has it alone:
//!   it empties the inbox and ticks without any lock.
//! - **Out**: what came of it is encoded, then handed to the players in one go under the hub's lock
//!   (`hub/live.rs`). How the zone stands after it is left there too: for who comes in, for the disk, and to
//!   make the zone again from if it panics or hangs.
//!
//! A zone that panics falls alone ([`Falls`]). One that hangs keeps its thread; the zone gets a new one
//! ([`Pool::watch`]).

use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use coop_protocol::{
    EntityState, GameEvent, PlayerId, PlayerState, ServerMsg, ShotSnap, TrialSnap, Visitor,
};
use coop_sim::content::Content;
use coop_sim::daylight::is_lamp;
use coop_sim::sounding::RoomId;
use coop_sim::trials::RunId;
use coop_sim::zone::{GateTrigger, ObjKind};
use coop_sim::zone_sim::{Clock, Hooks, Kept, Out, Setup, ZoneSim, dev};
use tokio_tungstenite::tungstenite::Bytes;
use tracing::{Level, debug, error, warn};

use crate::hub::Worlds;
use crate::hub::live::{self, Begin, Origin};
use crate::limits::Rarely;

/// Threads: one for each core, but no more than this...
const THREADS: usize = 4;
/// ...and no fewer: while one hangs, the other has the zones that don't.
const LEAST_THREADS: usize = 2;
/// Steps a second, and how many of them are made up for at once. What is later than that is left out: the
/// zone goes on from now.
const STEPS_PER_SEC: u64 = 60;
const STEP: Duration = Duration::from_nanos(1_000_000_000 / STEPS_PER_SEC);
const MOST_STEPS: u32 = 5;
/// Steps between two snapshots of the foes (15 a second), and every how many of them has the dead too.
const SNAPSHOT_STEPS: u32 = 4;
const FULL_EVERY: u32 = 15;

/// What one player may have waiting in a zone's inbox, and all of them together. A whirl among forty foes is
/// 400 blows in half a second, and the inbox is emptied sixty times a second. When it is full there is
/// still room for a few from each: nobody's blows wait for somebody else's.
const INBOX_EACH: usize = 1024;
const INBOX_ALL: usize = 8192;
const INBOX_ALWAYS: usize = 64;
/// Longest name of a prop, and longest line of a console, that a zone looks at.
const LONGEST_ID: usize = 64;
const LONGEST_LINE: usize = 200;

/// How often a zone may fall within [`FALLS_WITHIN`] and still be taken up where it was.
const FALLS: usize = 3;
const FALLS_WITHIN: Duration = Duration::from_secs(60);
/// Looks (one a second) at a thread that is still at the same turn before it is given up.
const HANGS: u32 = 3;
/// Threads that hang at once before only [`LEAST_THREADS`] are at work besides: each may go on using a core.
const LOST_THREADS: usize = 8;
/// Threads that hang in one zone before it isn't simulated until one of them comes back.
const LOST_EACH: usize = 2;
/// What a zone was last told, for the log when it can't be taken up.
const LAST_WORDS: usize = 64;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // (What is behind these locks is whole between any two statements.)
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether there is anything to simulate in a zone of this name. Cheap, also for names somebody made up.
pub(crate) fn is_simulated(content: &Content, zone: &str) -> bool {
    content.world.zone(zone).is_some()
        || RoomId::parse(zone).is_some()
        || RunId::parse(zone).is_some()
        || coop_sim::giant::is_landing(zone)
        || coop_sim::haul::HaulId::parse(zone).is_some()
}

/// Whom something a player says is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum For {
    Others,
    Zone,
    Both,
    /// Only a zone itself may say it.
    Nobody,
}

pub(crate) fn meant_for(ev: &GameEvent) -> For {
    use GameEvent::*;
    match ev {
        Hit(_)
        | Lure { .. }
        | Visits(_)
        | TrialAct { .. }
        | GiantAct { .. }
        | HaulAct { .. }
        | WorldEventPoints { .. }
        | Dev { .. } => For::Zone,
        PropChanged { .. }
        | HazardTriggered { .. }
        | ProjectileGone { .. }
        | PlayerDowned { .. }
        | PlayerDied
        | PlayerRespawned
        | PlayerRevived { .. }
        | WorldRested
        // (What a friend does about a post: the can in their hands is seen.)
        | LampWork { .. } => For::Both,
        HitResolved { .. }
        | EntityDied { .. }
        | EnemyScale { .. }
        | EnemyTelegraph { .. }
        | EnemyCue { .. }
        | ProjectileFired { .. }
        | WorldEventState { .. }
        | TrialState(_)
        | TrialNotice { .. }
        | GiantState(_)
        | GiantNotice { .. }
        | HaulState(_)
        | HaulNotice { .. } => For::Nobody,
        _ => For::Others,
    }
}

// ---- What a zone is told ----------------------------------------------------------------------------

#[derive(Debug)]
pub(crate) enum In {
    /// With the number of this visit: they get their welcome when the zone knows them.
    Enters(PlayerId, Visitor, u64),
    Leaves(PlayerId),
    State(PlayerId, PlayerState),
    Hears(PlayerId, GameEvent),
    /// Somebody rested elsewhere in the world.
    Rests,
    /// The world was as dark as `was`, and is as dark as `now`.
    Dusk {
        was: u8,
        now: u8,
    },
    /// Who is in the world, and where, has changed.
    Roster,
    /// They may not use the developer tools any more.
    DevEnds(PlayerId),
}

#[derive(Default)]
struct Theirs {
    waiting: usize,
    /// Where their last state lies.
    state: Option<usize>,
}

#[derive(Default)]
struct Inbox {
    list: Vec<In>,
    by: HashMap<PlayerId, Theirs>,
    /// Events in `list`.
    events: usize,
    rests: bool,
    roster: bool,
    left_out: u32,
    says: Rarely,
}

impl Inbox {
    fn push(&mut self, what: In) {
        match &what {
            In::Enters(id, ..) | In::Leaves(id) => {
                self.by.entry(*id).or_default().state = None;
            }
            In::State(id, _) => {
                let at = &mut self.by.entry(*id).or_default().state;
                // (Only the newest counts, in the place of the first: what else they said may rest on it.)
                if let Some(old) = at.and_then(|n| self.list.get_mut(n)) {
                    *old = what;
                    return;
                }
                *at = Some(self.list.len());
            }
            In::Hears(id, ev) => {
                let too_long = match ev {
                    GameEvent::PropChanged { id, .. } | GameEvent::HazardTriggered { id } => {
                        id.len() > LONGEST_ID
                    }
                    GameEvent::Dev { line } => line.len() > LONGEST_LINE,
                    _ => false,
                };
                let theirs = &mut self.by.entry(*id).or_default().waiting;
                let full =
                    *theirs >= INBOX_EACH || self.events >= INBOX_ALL && *theirs >= INBOX_ALWAYS;
                if too_long || full {
                    self.left_out += u32::from(full);
                    return;
                }
                *theirs += 1;
                self.events += 1;
            }
            In::Rests if std::mem::replace(&mut self.rests, true) => return,
            In::Roster if std::mem::replace(&mut self.roster, true) => return,
            In::Rests | In::Roster | In::Dusk { .. } | In::DevEnds(_) => {}
        }
        self.list.push(what);
    }

    fn take(&mut self) -> Vec<In> {
        self.by.clear();
        self.events = 0;
        (self.rests, self.roster) = (false, false);
        std::mem::take(&mut self.list)
    }
}

/// When a zone fell lately.
#[derive(Default)]
struct Falls {
    at: VecDeque<Instant>,
    /// When it was last begun anew for it.
    anew: Option<Instant>,
}

/// How a zone is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// From how it stands in the hub.
    AsItIs,
    /// That can't be simulated, it seems: foes whole and at home, the dead dead, gates open.
    Anew,
    /// Not at all: players are only passed on to each other there.
    Relay,
}

impl Falls {
    /// It fell (`hung`: and took a thread with it). What to do now.
    fn another(&mut self, now: Instant, hung: bool) -> Way {
        let lately = |t: &Instant| now.saturating_duration_since(*t) < FALLS_WITHIN;
        self.at.retain(lately);
        self.at.push_back(now);
        if self.at.len() <= FALLS && !hung {
            return Way::AsItIs;
        }
        if self.anew.as_ref().is_some_and(lately) {
            return Way::Relay;
        }
        self.anew = Some(now);
        Way::Anew
    }
}

/// A zone that runs, as the hub knows it.
pub(crate) struct Live {
    pub world: String,
    pub zone: String,
    /// Counted up when it is taken from a thread that hangs: what that one still says is not heard.
    pub turn_of: AtomicU64,
    inbox: Mutex<Inbox>,
    falls: Mutex<Falls>,
}

impl Live {
    /// (Under the hub's lock, so that everybody's words are in one order.)
    pub fn push(&self, what: In) {
        lock(&self.inbox).push(what);
    }

    /// Leaves out who came and went and stood where: whoever makes the zone asks the hub who is there.
    pub fn forget_visits(&self) {
        let mut inbox = lock(&self.inbox);
        let old = inbox.take().into_iter();
        let kept = old.filter(|w| !matches!(w, In::Enters(..) | In::Leaves(_) | In::State(..)));
        kept.for_each(|w| inbox.push(w));
    }

    /// How dark the world was before the first change of that which the zone hasn't heard of yet.
    pub fn dusk_before(&self) -> Option<u8> {
        let inbox = lock(&self.inbox);
        inbox.list.iter().find_map(|w| match w {
            In::Dusk { was, .. } => Some(*was),
            _ => None,
        })
    }

    /// Something waits here that makes a zone nobody is in start over: a rest, or another darkness.
    pub fn is_to_start_over(&self) -> bool {
        let is = |w: &In| {
            matches!(
                w,
                In::Rests | In::Dusk { .. } | In::Hears(_, GameEvent::WorldRested)
            )
        };
        lock(&self.inbox).list.iter().any(is)
    }

    pub fn is_told_something(&self) -> bool {
        !lock(&self.inbox).list.is_empty()
    }

    fn take(&self) -> Vec<In> {
        let mut inbox = lock(&self.inbox);
        let left_out = std::mem::take(&mut inbox.left_out);
        if left_out > 0
            && let Some(times) = inbox.says.count(Instant::now())
        {
            let zone = &self.zone;
            warn!(world = %self.world, zone, left_out, times, "more is said to a zone than it listens to");
        }
        inbox.take()
    }
}

// ---- What a zone says ---------------------------------------------------------------------------------

/// Who hears something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum To {
    Zone,
    /// Everybody in the zone; this player can cause as many as they like.
    Answer(PlayerId),
    /// The whole world, for this player.
    World(PlayerId),
    One(PlayerId),
}

/// How a zone stands.
#[derive(Debug, Clone, Default)]
pub(crate) struct Stands {
    pub kept: Kept,
    pub trial: Option<TrialSnap>,
    pub shots: Vec<ShotSnap>,
    pub scale: u8,
    pub stale: bool,
}

/// What came of a turn.
pub(crate) struct News {
    pub said: Vec<(To, Bytes)>,
    /// How it stands after that.
    pub stands: Stands,
    /// The players' screens get it too: the living alone, or all.
    pub snapshot: Option<Vec<EntityState>>,
    /// Visits the zone knows of since.
    pub entered: Vec<u64>,
    /// Props only the zone itself speaks for. (Once.)
    pub owns: Option<HashSet<String>>,
}

pub(crate) fn event_from(from: PlayerId, event: GameEvent) -> Option<Bytes> {
    crate::encode_server(&ServerMsg::Event { from, event }).map(Bytes::from)
}

// ---- A zone on a thread ---------------------------------------------------------------------------------

/// A zone between two turns: whoever holds this runs it.
struct Run {
    live: Arc<Live>,
    turn_of: u64,
    way: Way,
    /// `None`: to be made first.
    sim: Option<Box<ZoneSim>>,
    due: Instant,
    since_snapshot: u32,
    snapshots: u32,
    last: VecDeque<In>,
}

enum After {
    GoesOn,
    /// Nobody is in it, or it isn't ours any more.
    Over,
}

/// Wall clock now, in seconds.
fn unix() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

impl Run {
    fn new(live: Arc<Live>, way: Way, due: Instant) -> Box<Self> {
        Box::new(Self {
            turn_of: live.turn_of.load(Ordering::Acquire),
            live,
            way,
            sim: None,
            due,
            since_snapshot: 0,
            snapshots: 0,
            last: VecDeque::new(),
        })
    }

    /// Makes the zone, with everybody in it who is there.
    fn make(&mut self, pool: &Pool, news: &mut News) -> Option<Box<ZoneSim>> {
        let Begin {
            stands,
            origin,
            dusk,
            people,
        } = live::begin(&pool.worlds, &self.live, self.turn_of)?;
        let zone = self.live.zone.as_str();
        let kept = if self.way == Way::Anew {
            self.report(&stands, dusk);
            let kept = anew(&pool.content, zone, &stands.kept);
            // (They see the gates as they were.)
            for (id, state) in &kept.props {
                if stands.kept.props.get(id) != Some(state) {
                    let (id, state) = (id.clone(), *state);
                    let b = event_from(PlayerId::ZONE, GameEvent::PropChanged { id, state });
                    news.said.extend(b.map(|b| (To::Zone, b)));
                }
            }
            kept
        } else {
            stands.kept
        };
        use coop_sim::zone_sim::From;
        let from = match origin {
            _ if self.way == Way::Anew => From::Memory {
                kept: &kept,
                empty_secs: 0.0,
            },
            Origin::New => From::Fresh,
            Origin::Left(empty_secs) => From::Memory {
                kept: &kept,
                empty_secs,
            },
            Origin::Going => From::Going {
                kept: &kept,
                trial: stands.trial.as_ref(),
                event: kept.event.as_ref(),
                scale: stands.scale,
            },
        };
        let now = unix();
        pool.trip(zone);
        let sim = ZoneSim::new(
            &pool.content,
            Setup {
                zone,
                dusk,
                seed: kept.seed,
                from,
                clock: Clock {
                    cycle: now,
                    unix: now as u64,
                },
                hooks: &pool.hooks,
                first: people.first().map(|p| p.visitor).unwrap_or_default(),
            },
        );
        let Some(mut sim) = sim else {
            // (Not as a rule: `is_simulated` said there was one.)
            live::only_relay(pool, &self.live, self.turn_of);
            return None;
        };
        if self.way == Way::AsItIs && origin == Origin::Going {
            sim.resume_shots(&stands.shots);
        }
        for p in people {
            sim.enters(p.id, p.visitor);
            if let Some(st) = &p.state {
                sim.state(p.id, st);
            }
            news.entered.extend(p.visit);
        }
        news.owns = Some(sim.own_props().into_iter().collect());
        self.way = Way::AsItIs;
        self.due = Instant::now();
        Some(Box::new(sim))
    }

    /// Everything somebody needs who wants to see for themselves why it can't go on.
    fn report(&self, was: &Stands, dusk: u8) {
        let record = crate::store::ZoneRecord {
            zone: self.live.zone.clone(),
            seed: was.kept.seed,
            entities: was.kept.entities.clone(),
            props: was.kept.props.clone(),
            ..Default::default()
        };
        let foes = serde_json::to_string(&record).unwrap_or_else(|e| e.to_string());
        error!(
            world = %self.live.world,
            zone = %self.live.zone,
            dusk,
            seed = was.kept.seed,
            scale = was.scale,
            trial = ?was.trial,
            event = ?was.kept.event,
            snapshot = %foes,
            last_heard = ?self.last,
            "a zone can't be taken up where it was; its foes start over"
        );
    }

    /// One turn: everything that was said, then the steps that are due.
    fn turn(&mut self, pool: &Pool) -> After {
        let mut news = News {
            said: Vec::new(),
            stands: Stands::default(),
            snapshot: None,
            entered: Vec::new(),
            owns: None,
        };
        if self.sim.is_none() {
            if self.way == Way::Relay {
                live::only_relay(pool, &self.live, self.turn_of);
                return After::Over;
            }
            self.sim = self.make(pool, &mut news);
        }
        let Some(sim) = &mut self.sim else {
            return After::Over;
        };
        let mut left = false;
        for what in self.live.take() {
            match &what {
                In::Enters(id, visitor, visit) => {
                    sim.enters(*id, *visitor);
                    news.entered.push(*visit);
                }
                In::Leaves(id) => {
                    sim.leaves(*id);
                    left = true;
                }
                In::State(id, st) => sim.state(*id, st),
                In::Hears(id, ev) => sim.hears(*id, ev),
                In::Rests => sim.rests(None),
                In::Dusk { now, .. } => sim.set_dusk(*now),
                In::Roster => sim.trial_roster(),
                In::DevEnds(id) => sim.dev_ends(*id),
            }
            if self.last.len() >= LAST_WORDS {
                self.last.pop_front();
            }
            self.last.push_back(what);
        }
        // (By when they are due, not by when they are done: what comes round does so evenly.)
        let (now, wall) = (Instant::now(), unix());
        let late = now.saturating_duration_since(self.due);
        let due = (late.as_nanos() / STEP.as_nanos()) as u32 + 1;
        let steps = due.min(MOST_STEPS);
        if due > steps {
            self.due += STEP * (due - steps);
            pool.left_out(&self.live, due - steps);
        }
        for _ in 0..steps {
            pool.trip(&self.live.zone);
            let ahead = self.due.saturating_duration_since(now).as_secs_f64();
            let behind = now.saturating_duration_since(self.due).as_secs_f64();
            let cycle = wall + ahead - behind;
            let clock = Clock {
                cycle,
                unix: cycle as u64,
            };
            sim.tick(STEP.as_secs_f32(), clock);
            self.due += STEP;
        }
        pool.took(now.elapsed(), steps);
        let zone = self.live.zone.as_str();
        for out in sim.take_out() {
            let (to, from, ev) = match out {
                Out::Event(ev) => (To::Zone, PlayerId::ZONE, ev),
                Out::Answer(id, ev) => (To::Answer(id), PlayerId::ZONE, ev),
                Out::World(id, ev) => (To::World(id), id, ev),
                Out::Tell(id, line) => (To::One(id), PlayerId::ZONE, GameEvent::Dev { line }),
                Out::Log(line) => {
                    debug!(target: "zone", world = %self.live.world, zone, "{line}");
                    continue;
                }
            };
            news.said.extend(event_from(from, ev).map(|b| (to, b)));
        }
        self.since_snapshot += steps;
        if sim.urgent() {
            self.snapshots = 0;
            self.since_snapshot = SNAPSHOT_STEPS;
        }
        if self.since_snapshot >= SNAPSHOT_STEPS {
            self.since_snapshot = 0;
            let full = self.snapshots.is_multiple_of(FULL_EVERY);
            self.snapshots = self.snapshots.wrapping_add(1);
            news.snapshot = Some(sim.states(full));
        }
        let nothing = news.said.is_empty() && news.snapshot.is_none() && news.entered.is_empty();
        if nothing && !left {
            return After::GoesOn;
        }
        news.stands = Stands {
            kept: sim.kept(),
            trial: sim.trial(),
            shots: sim.shots(),
            scale: sim.scale(),
            stale: sim.stale(),
        };
        if live::hand_out(&pool.worlds, &self.live, self.turn_of, news) {
            After::GoesOn
        } else {
            After::Over
        }
    }
}

/// Opens every gate of a zone but a trial's. Which weren't open.
pub(crate) fn open_gates(
    content: &Content,
    zone: &str,
    props: &mut BTreeMap<String, u8>,
) -> Vec<String> {
    let mut opened = Vec::new();
    for o in content.zone(zone).iter().flat_map(|z| &z.objects) {
        if matches!(&o.kind, ObjKind::Gate(t) if !matches!(t, GateTrigger::Trial(_)))
            && props.insert(o.id.clone(), 1) != Some(1)
        {
            opened.push(o.id.clone());
        }
    }
    opened
}

/// A zone nothing can be taken up from but this: the zone's own dead are dead, everybody else is whole and at
/// home, and no gate shuts anybody in.
fn anew(content: &Content, zone: &str, was: &Kept) -> Kept {
    let mut props = was.props.clone();
    open_gates(content, zone, &mut props);
    // (Its wakelamps are cold: that has to be told, too.)
    let lamps = props.iter_mut().filter(|p| is_lamp(p.0));
    lamps.for_each(|p| *p.1 = 0);
    let dead = |e: &&EntityState| {
        e.hp <= 0 && !dev::is_dev(e.id) && !coop_sim::world_events::is_pool(e.id)
    };
    let dead = was.entities.iter().filter(dead).map(|e| {
        let mut d = EntityState {
            id: e.id,
            kind: e.kind,
            max_hp: e.max_hp,
            ..Default::default()
        };
        d.ai.k = e.ai.k;
        d.ai.t = if e.ai.t.is_finite() { e.ai.t } else { -1.0 };
        d
    });
    Kept {
        entities: dead.collect(),
        props,
        seed: was.seed,
        event: None,
        // (A fight that can't be taken up is over. Whoever paid for it has the next one free; by the clock it has been.)
        giant: was.giant.as_ref().map(coop_sim::giant::quiet),
        // (A journey is over where it was: everybody is paid for the way they came.)
        haul: was.haul.as_ref().map(coop_sim::haul::broken_off),
    }
}

// ---- The threads -------------------------------------------------------------------------------------------

/// Threads for a machine with so many cores.
fn threads(cores: usize) -> usize {
    cores.clamp(LEAST_THREADS, THREADS)
}

struct Job(Box<Run>);

impl PartialEq for Job {
    fn eq(&self, o: &Self) -> bool {
        self.0.due == o.0.due
    }
}
impl Eq for Job {}
impl PartialOrd for Job {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Job {
    /// The greatest is the one due first.
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.due.cmp(&self.0.due)
    }
}

#[derive(Default)]
struct Queue {
    jobs: BinaryHeap<Job>,
    /// One thread waits for the first job's time, the others for a word from it.
    watched: bool,
    closing: bool,
}

/// One thread.
#[derive(Default)]
struct Worker {
    /// The zone it is at.
    at: Mutex<Option<Arc<Live>>>,
    turns: AtomicU64,
    /// Given up: whatever it holds is somebody else's now.
    lost: AtomicBool,
}

#[derive(Default)]
struct Crew {
    here: Vec<Watched>,
    /// Given up and not back yet, and the zone each hangs in.
    lost: Vec<(Arc<Worker>, Arc<Live>)>,
}

impl Crew {
    /// As many threads as may hang in this zone do.
    fn has_enough_of(&self, world: &str, zone: &str) -> bool {
        let lost = self.lost.iter();
        lost.filter(|(_, l)| l.world == world && l.zone == zone)
            .count()
            >= LOST_EACH
    }
}

struct Watched {
    worker: Arc<Worker>,
    /// The turn it was at when last looked at, and how many looks ago that began.
    seen: (u64, u32),
}

/// Something done to a zone on purpose, by tests ([`crate::Control::trip_zone`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trip {
    /// It panics in each of its next so many steps (its making counts as one). 0: no more trips.
    Panic(u32),
    /// Its next step takes this long.
    Hang(Duration),
    /// Every step takes this much longer.
    Slow(Duration),
}

#[derive(Default)]
pub(crate) struct Trips {
    any: AtomicBool,
    list: Mutex<Vec<Tripped>>,
}

struct Tripped {
    /// The zone's name, or how it begins and a `*`.
    zone: String,
    trip: Trip,
    /// Steps before that.
    after: u32,
}

impl Tripped {
    fn is(&self, zone: &str) -> bool {
        let start = self.zone.strip_suffix('*');
        start.map_or(self.zone == zone, |s| zone.starts_with(s))
    }
}

impl Trips {
    pub fn set(&self, zone: &str, trip: Trip, after: Duration) {
        let mut list = lock(&self.list);
        list.retain(|t| t.zone != zone);
        if trip != Trip::Panic(0) {
            let after = after.as_secs_f64() * STEPS_PER_SEC as f64;
            list.push(Tripped {
                zone: zone.to_owned(),
                trip,
                after: after as u32,
            });
        }
        self.any.store(true, Ordering::Release);
    }

    fn step(&self, zone: &str) {
        if !self.any.load(Ordering::Acquire) {
            return;
        }
        let mut list = lock(&self.list);
        let Some(n) = list.iter().position(|t| t.is(zone)) else {
            return;
        };
        if list[n].after > 0 {
            list[n].after -= 1;
            return;
        }
        let trip = list[n].trip;
        match trip {
            Trip::Panic(1) | Trip::Hang(_) => {
                list.swap_remove(n);
            }
            Trip::Panic(left) => list[n].trip = Trip::Panic(left.saturating_sub(1)),
            Trip::Slow(_) => {}
        }
        drop(list);
        match trip {
            Trip::Panic(_) => panic!("tripped by a test"),
            Trip::Hang(t) | Trip::Slow(t) => std::thread::sleep(t),
        }
    }
}

/// How long steps take, for the log.
#[derive(Default)]
struct Took {
    /// Microseconds for each step.
    steps: Vec<u32>,
    left_out: u64,
    since: Option<Instant>,
}

pub(crate) struct Pool {
    pub content: Arc<Content>,
    hooks: Hooks,
    pub worlds: Arc<Worlds>,
    trips: Arc<Trips>,
    queue: Mutex<Queue>,
    work: Condvar,
    crew: Mutex<Crew>,
    /// As many as there should be.
    threads: usize,
    late: Mutex<Rarely>,
    took: Mutex<Took>,
}

impl Pool {
    pub fn new(
        content: Arc<Content>,
        hooks: Hooks,
        worlds: Arc<Worlds>,
        trips: Arc<Trips>,
    ) -> Arc<Self> {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        Arc::new(Self {
            content,
            hooks,
            worlds,
            trips,
            queue: Mutex::default(),
            work: Condvar::new(),
            crew: Mutex::default(),
            threads: threads(cores),
            late: Mutex::default(),
            took: Mutex::default(),
        })
    }

    /// A zone somebody comes into who is its first. `None`: it can't run.
    pub fn start(self: &Arc<Self>, world: &str, zone: &str, due: Instant) -> Option<Arc<Live>> {
        {
            let mut crew = lock(&self.crew);
            if crew.has_enough_of(world, zone) {
                error!(
                    world,
                    zone, "threads still hang in this zone; it is only passed on"
                );
                return None;
            }
            // (All at the first zone. They cost nothing while they wait.)
            self.fill(&mut crew);
            if crew.here.is_empty() {
                error!(zone, "no thread to run a zone on; it is only passed on");
                return None;
            }
        }
        let live = Arc::new(Live {
            world: world.to_owned(),
            zone: zone.to_owned(),
            turn_of: AtomicU64::new(0),
            inbox: Mutex::default(),
            falls: Mutex::default(),
        });
        self.put(Run::new(live.clone(), Way::AsItIs, due));
        Some(live)
    }

    /// Starts the threads that are missing. (Never none, whatever hangs: the other zones need them.)
    fn fill(self: &Arc<Self>, crew: &mut Crew) {
        let many = crew.lost.len() >= LOST_THREADS;
        let threads = if many { LEAST_THREADS } else { self.threads };
        while crew.here.len() < threads {
            let Some(w) = self.hire() else { break };
            crew.here.push(w);
        }
    }

    fn hire(self: &Arc<Self>) -> Option<Watched> {
        let worker = Arc::new(Worker::default());
        let (pool, me) = (self.clone(), worker.clone());
        let thread = std::thread::Builder::new().name("zones".into());
        match thread.spawn(move || pool.work(&me)) {
            Ok(_) => Some(Watched {
                worker,
                seen: (0, 0),
            }),
            Err(e) => {
                error!("can't start a thread for the zones: {e}");
                None
            }
        }
    }

    fn work(self: &Arc<Self>, me: &Arc<Worker>) {
        while let Some(mut run) = self.next() {
            *lock(&me.at) = Some(run.live.clone());
            me.turns.fetch_add(1, Ordering::AcqRel);
            let after = catch_unwind(AssertUnwindSafe(|| run.turn(self)));
            *lock(&me.at) = None;
            let taken = run.live.turn_of.load(Ordering::Acquire) != run.turn_of;
            match after {
                Ok(After::GoesOn) if !taken => self.put(run),
                Err(panic) if !taken => {
                    let why = panic.downcast_ref::<String>().map(String::as_str);
                    let why = why.or_else(|| panic.downcast_ref::<&str>().copied());
                    self.fell(run, why.unwrap_or("?"));
                }
                // (The zone may be in any state: letting go of it may panic too.)
                _ => drop(catch_unwind(AssertUnwindSafe(|| drop(run)))),
            }
            if me.lost.load(Ordering::Acquire) {
                // (It has a successor.)
                let mut crew = lock(&self.crew);
                crew.lost.retain(|(w, _)| !Arc::ptr_eq(w, me));
                return;
            }
        }
    }

    /// The next zone whose time has come. `None`: the server ends.
    fn next(&self) -> Option<Box<Run>> {
        let mut q = lock(&self.queue);
        loop {
            if q.closing {
                return None;
            }
            let now = Instant::now();
            match q.jobs.peek().map(|j| j.0.due) {
                Some(due) if due <= now => {
                    let run = q.jobs.pop().map(|j| j.0);
                    if !q.watched && !q.jobs.is_empty() {
                        self.work.notify_one();
                    }
                    return run;
                }
                Some(due) if !q.watched => {
                    q.watched = true;
                    let wait = self.work.wait_timeout(q, due - now);
                    q = wait.unwrap_or_else(PoisonError::into_inner).0;
                    q.watched = false;
                }
                _ => q = self.work.wait(q).unwrap_or_else(PoisonError::into_inner),
            }
        }
    }

    fn put(&self, run: Box<Run>) {
        let mut q = lock(&self.queue);
        let first = q.jobs.peek().is_none_or(|j| run.due < j.0.due);
        let now = run.due <= Instant::now();
        let watched = q.watched;
        q.jobs.push(Job(run));
        drop(q);
        if now {
            self.work.notify_one();
        } else if first {
            // (Whoever waits for the first one's time has to look again, and only they know who it is.)
            if watched {
                self.work.notify_all();
            } else {
                self.work.notify_one();
            }
        }
    }

    /// Zone `run` panicked: it is made again, with everybody in it.
    fn fell(self: &Arc<Self>, mut run: Box<Run>, why: &str) {
        let now = Instant::now();
        let way = lock(&run.live.falls).another(now, false);
        error!(world = %run.live.world, zone = %run.live.zone, ?way, "a zone panicked: {why}");
        let sim = run.sim.take();
        drop(catch_unwind(AssertUnwindSafe(|| drop(sim))));
        run.way = way;
        run.due = now;
        (run.since_snapshot, run.snapshots) = (0, 0);
        self.put(run);
    }

    /// Once a second: gives up a thread that has been at one turn for seconds, and starts another in its
    /// place. The zone it is at begins anew there.
    pub fn watch(self: &Arc<Self>) {
        self.tell();
        let mut hanging = Vec::new();
        let waiting = !lock(&self.queue).jobs.is_empty();
        {
            let mut crew = lock(&self.crew);
            let Crew { here, lost } = &mut *crew;
            here.retain_mut(|w| {
                let turn = w.worker.turns.load(Ordering::Acquire);
                let at = lock(&w.worker.at).clone();
                let Some(live) = at.filter(|_| w.seen.0 == turn) else {
                    w.seen = (turn, 0);
                    return true;
                };
                // (Looks and not seconds: a computer that slept, or a stopped process, hangs nowhere.)
                w.seen.1 += 1;
                if w.seen.1 < HANGS {
                    return true;
                }
                w.worker.lost.store(true, Ordering::Release);
                lost.push((w.worker.clone(), live.clone()));
                hanging.push((live, false));
                false
            });
            for (live, enough) in &mut hanging {
                *enough = crew.has_enough_of(&live.world, &live.zone);
            }
            // (Also when a thread couldn't be started before.)
            if waiting || !hanging.is_empty() {
                self.fill(&mut crew);
            }
        }
        for (live, enough) in hanging {
            let now = Instant::now();
            let way = match lock(&live.falls).another(now, true) {
                _ if enough => Way::Relay,
                way => way,
            };
            error!(world = %live.world, zone = %live.zone, ?way, "a zone hangs; its thread is given up");
            live::taken_back(&self.worlds, &live);
            self.put(Run::new(live, way, now));
        }
    }

    /// Threads given up and not back yet.
    #[cfg(test)]
    pub fn hanging(&self) -> usize {
        lock(&self.crew).lost.len()
    }

    /// Wakes every thread to end. One that hangs is not waited for.
    pub fn close(&self) {
        let mut q = lock(&self.queue);
        q.closing = true;
        q.jobs.clear();
        drop(q);
        self.work.notify_all();
    }

    fn trip(&self, zone: &str) {
        self.trips.step(zone);
    }

    fn left_out(&self, live: &Live, steps: u32) {
        if tracing::enabled!(target: "zones", Level::DEBUG) {
            lock(&self.took).left_out += u64::from(steps);
        }
        if let Some(times) = lock(&self.late).count(Instant::now()) {
            let (zone, ms) = (&live.zone, (STEP * steps).as_millis() as u64);
            warn!(
                zone,
                ms, times, "zones can't keep up with the clock; time is left out"
            );
        }
    }

    fn took(&self, all: Duration, steps: u32) {
        if tracing::enabled!(target: "zones", Level::DEBUG) {
            let each = (all.as_micros() / u128::from(steps.max(1))) as u32;
            let mut t = lock(&self.took);
            t.since.get_or_insert_with(Instant::now);
            if t.steps.len() < 1_000_000 {
                t.steps.extend((0..steps).map(|_| each));
            }
        }
    }

    /// Every ten seconds, if anybody listens (`RUST_LOG=zones=debug`; `examples/load.rs` does).
    fn tell(&self) {
        let mut t = lock(&self.took);
        let Some(secs) = t.since.map(|s| s.elapsed().as_secs_f64()) else {
            return;
        };
        if secs < 10.0 {
            return;
        }
        let mut took = std::mem::take(&mut *t);
        drop(t);
        took.steps.sort_unstable();
        let n = took.steps.len().max(1);
        let at = |p: usize| took.steps.get((n - 1) * p / 1000).copied().unwrap_or(0);
        let sum: u64 = took.steps.iter().map(|s| u64::from(*s)).sum();
        debug!(
            target: "zones",
            zones = n as f64 / secs / STEPS_PER_SEC as f64,
            steps = n,
            mean_us = sum / n as u64,
            p99_us = at(990),
            worst_us = at(1000),
            left_out = took.left_out,
            "steps"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::{EntityId, Hit};

    fn hit(seq: u32) -> GameEvent {
        GameEvent::Hit(Hit {
            seq,
            entity: EntityId(1),
            damage: 1,
            crit: false,
            knockback: [0.0; 2],
            hold_ms: 0,
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
        })
    }

    /// Several who say all they can leave room for the blows of everybody else.
    #[test]
    fn an_inbox_is_bounded_and_fair() {
        let mut i = Inbox::default();
        for id in 0..20 {
            for seq in 0..5000 {
                i.push(In::Hears(PlayerId(id), hit(seq)));
            }
        }
        assert!(i.list.len() <= INBOX_ALL + 20 * INBOX_ALWAYS);
        for seq in 0..INBOX_ALWAYS as u32 {
            i.push(In::Hears(PlayerId(99), hit(seq)));
        }
        let theirs = |w: &&In| matches!(w, In::Hears(PlayerId(99), _));
        let all = i.take();
        assert_eq!(all.iter().filter(theirs).count(), INBOX_ALWAYS);
        // Names and lines no zone would look at take no room.
        let (id, line) = ("x".repeat(65), "x".repeat(201));
        i.push(In::Hears(
            PlayerId(1),
            GameEvent::HazardTriggered { id: id.clone() },
        ));
        i.push(In::Hears(
            PlayerId(1),
            GameEvent::PropChanged { id, state: 1 },
        ));
        i.push(In::Hears(PlayerId(1), GameEvent::Dev { line }));
        for _ in 0..100 {
            i.push(In::Rests);
            i.push(In::Roster);
        }
        assert_eq!(i.take().len(), 2);
    }

    #[test]
    fn only_the_newest_state_waits_but_not_across_a_visit() {
        let mut i = Inbox::default();
        let me = PlayerId(1);
        let st = |hp| {
            let st = PlayerState {
                hp,
                ..Default::default()
            };
            In::State(me, st)
        };
        i.push(In::Enters(me, Visitor::default(), 1));
        i.push(st(1));
        i.push(In::Hears(me, hit(1)));
        i.push(st(2));
        i.push(In::Leaves(me));
        i.push(In::Enters(me, Visitor::default(), 2));
        i.push(st(3));
        let hp: Vec<i32> = i
            .take()
            .iter()
            .map(|w| match w {
                In::State(_, s) => s.hp,
                In::Hears(..) => -1,
                _ => 0,
            })
            .collect();
        assert_eq!(hp, [0, 2, -1, 0, 0, 3]);
    }

    #[test]
    fn a_zone_that_falls_again_and_again_is_begun_anew_then_let_be() {
        let mut f = Falls::default();
        let t = Instant::now();
        let s = Duration::from_secs;
        for n in 0..3 {
            assert_eq!(f.another(t + s(n), false), Way::AsItIs);
        }
        assert_eq!(f.another(t + s(4), false), Way::Anew);
        assert_eq!(f.another(t + s(5), false), Way::Relay);
        // After a quiet minute all is forgiven.
        assert_eq!(f.another(t + s(70), false), Way::AsItIs);
        // Whoever hangs is not tried the same way twice.
        let mut f = Falls::default();
        assert_eq!(f.another(t, true), Way::Anew);
        assert_eq!(f.another(t + s(9), true), Way::Relay);
    }

    #[test]
    fn a_small_machine_has_a_thread_to_spare() {
        assert_eq!([0, 1, 2, 3, 4, 64].map(threads), [2, 2, 2, 3, 4, 4]);
    }

    #[test]
    fn made_up_names_are_nothing_to_simulate() {
        let c = Content::built_in();
        for zone in ["", "lodge-abc", "cave", "sounding-x", "trial-"] {
            assert!(!is_simulated(&c, zone), "{zone}");
        }
        for zone in coop_protocol::LEVELS {
            assert!(is_simulated(&c, zone), "{zone}");
        }
    }

    /// `cargo test --release -p coop-server -- --ignored --nocapture making_a_zone`
    #[test]
    #[ignore = "a measurement"]
    fn making_a_zone() {
        let c = Content::built_in();
        let mut zones: Vec<String> = coop_protocol::LEVELS
            .iter()
            .map(|z| (*z).to_owned())
            .collect();
        zones.extend((0..12).map(|n| RoomId::first(n, 1).zone_id()));
        let kinds = coop_sim::trials::TrialKind::ALL;
        zones.extend(kinds.map(|k| RunId::new(k, 7, 20, 0).zone_id()));
        let mut all = Vec::new();
        for zone in &zones {
            let t = Instant::now();
            let sim = ZoneSim::new(
                &c,
                Setup {
                    zone,
                    dusk: 0,
                    seed: 1,
                    from: coop_sim::zone_sim::From::Fresh,
                    clock: Clock::default(),
                    hooks: &Hooks::default(),
                    first: Visitor::default(),
                },
            )
            .unwrap();
            let made = t.elapsed();
            let t = Instant::now();
            let kept = sim.kept();
            all.push((made, t.elapsed(), kept.entities.len(), zone));
        }
        all.sort();
        for (made, kept, foes, zone) in all {
            println!("{made:>10.1?} made, {kept:>8.1?} kept, {foes:>3} foes  {zone}");
        }
    }
}
