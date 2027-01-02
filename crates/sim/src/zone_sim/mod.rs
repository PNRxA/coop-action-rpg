//! One zone with everything in it that players share: its foes, their shots, gates, trials, world
//! events. It runs in the server for a shared world and in the game for one who plays alone.
//!
//! It is told what players do ([`ZoneSim::hears`], [`ZoneSim::state`]), moved on in fixed steps
//! ([`ZoneSim::tick`]) and says what came of it ([`ZoneSim::take_out`], [`ZoneSim::states`]). It reads no
//! clock, no environment and no static that changes, and prints nothing: the same calls give the same
//! zone. What players say is never trusted to make sense, and never makes it panic.

pub mod afterlight;
pub mod daylight;
pub mod dev;
mod dig;
mod dusk;
mod event;
mod foes;
mod gates;
mod giant;
mod haul;
mod hits;
mod kept;
mod people;
mod posts;
mod rest;
#[cfg(test)]
mod scene;
mod shots;
mod spawn;
#[cfg(test)]
mod tests;
mod trial;

use std::collections::BTreeMap;
use std::sync::Arc;

use coop_protocol::{
    EntityId, EntityState, EventSnap, GameEvent, GiantSnap, HaulSnap, PlayerId, PlayerState,
    ShotSnap, TrialSnap, Visitor,
};

use super::content::Content;
use super::daylight::Daylight;
use super::digs::Said;
use super::dusk::{DARKEST, reaches};
use super::enemy_ai::{Rules, rare};
use super::haul::HaulId;
use super::lamps::work::Act;
use super::level::Level;
use super::math::{Rect, V2};
use super::sounding::{RoomId, Scaling};
use super::terrain::Terrain;
use super::tide::{Tide, tides};
use super::trials::RunId;
use super::world_events::ScheduleCfg;
use super::zone::{EnemySpawn, ZoneDef};

pub use foes::{Foe, SpawnInfo};
pub use people::Person;

/// The time, as everybody in the world has it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Clock {
    /// Seconds on which everything that comes round runs (platforms, tides).
    pub cycle: f64,
    /// Unix seconds (world events).
    pub unix: u64,
}

/// Options of whoever runs the zone, for tests: the game's `--flags`. All off by default.
#[derive(Debug, Clone, Default)]
pub struct Hooks {
    pub enemies: Option<String>,
    pub all_elite: bool,
    pub respawn: Option<f32>,
    pub mini: Option<String>,
    pub rare: Option<String>,
    pub elite_seed: Option<u32>,
    pub event: Option<ScheduleCfg>,
    /// No rare foe turns up by itself (bots).
    pub no_rares: bool,
    /// The afterlight burns from the beginning and never goes out.
    pub afterlit: bool,
    /// The giant: it comes by the clock every so many seconds, is here so many seconds after it was called, and
    /// has so much of its hold.
    pub giant_every: Option<u64>,
    pub giant_in: Option<f32>,
    pub giant_hold: Option<f32>,
    /// The lamp cart: everything on its road goes so much faster, and it begins at this stop.
    pub haul_hurry: Option<f32>,
    pub haul_stop: Option<usize>,
}

impl Hooks {
    /// From the flags the game is started with. What it doesn't know is none of its business.
    pub fn parse<'a>(args: impl Iterator<Item = &'a str>) -> Self {
        let mut h = Self::default();
        for a in args {
            let (key, val) = match a.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (a, None),
            };
            let num = || {
                val.and_then(|v| v.parse().ok())
                    .filter(|v: &f32| v.is_finite())
            };
            let text = || val.filter(|v| !v.is_empty()).map(str::to_owned);
            match key {
                "--enemies" => h.enemies = text(),
                "--all-elite" => h.all_elite = true,
                "--respawn" => h.respawn = num(),
                "--mini" => h.mini = text(),
                "--rare" => h.rare = text(),
                "--elite-seed" => h.elite_seed = val.and_then(|v| v.parse().ok()),
                "--world-event" => h.event = val.and_then(ScheduleCfg::from_flag),
                "--giant-every" => h.giant_every = val.and_then(|v| v.parse().ok()),
                "--giant-in" => h.giant_in = num().filter(|v| *v >= 0.0),
                "--giant-hold" => h.giant_hold = num().filter(|v| *v > 0.0),
                "--haul-hurry" => h.haul_hurry = num().filter(|v| (0.1..=20.0).contains(v)),
                "--haul-stop" => h.haul_stop = val.and_then(|v| v.parse().ok()),
                "--bot" => h.no_rares = true,
                "--afterlit" => h.afterlit = true,
                _ => {}
            }
        }
        h
    }
}

/// A zone put down for later: what the world store keeps of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub entities: Vec<EntityState>,
    pub props: BTreeMap<String, u8>,
    pub seed: u64,
    /// The world event that ran in it. (Dropped when its time is up by then.)
    pub event: Option<EventSnap>,
    /// The giant, at its landing. (A fight nobody has been at for a while is over.)
    pub giant: Option<GiantSnap>,
    /// The lamp cart, on its road. (The same.)
    pub haul: Option<HaulSnap>,
}

/// What a zone starts from.
#[derive(Debug, Clone, Copy)]
pub enum From<'a> {
    Fresh,
    /// Everybody had left it, this many seconds ago.
    Memory {
        kept: &'a Kept,
        empty_secs: f32,
    },
    /// It goes on in the middle: foes stand where they are, statuses run on.
    Going {
        kept: &'a Kept,
        trial: Option<&'a TrialSnap>,
        event: Option<&'a EventSnap>,
        scale: u8,
    },
}

/// The longest step it takes at once (s). A game that hung goes on from there, slower than the clock.
const LONGEST: f32 = 0.1;

#[derive(Debug, Clone, Copy)]
pub struct Setup<'a> {
    pub zone: &'a str,
    pub dusk: u8,
    pub seed: u64,
    pub from: From<'a>,
    pub clock: Clock,
    pub hooks: &'a Hooks,
    /// Whoever it is made for.
    pub first: Visitor,
}

/// What a zone says, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// To everybody in the zone.
    Event(GameEvent),
    /// The same, but this player can cause as many as they like.
    Answer(PlayerId, GameEvent),
    /// To the whole world, on behalf of this player.
    World(PlayerId, GameEvent),
    /// To one player: what became of their developer command.
    Tell(PlayerId, String),
    /// For the log of whoever runs the zone.
    Log(String),
}

/// What its rules ask of the zone's ground all the time.
struct Ground {
    level: Level,
    size: V2,
    tides: Vec<Tide>,
    spikes: Vec<Rect>,
    /// By entity id.
    spawners: Vec<(EnemySpawn, V2)>,
    /// Those a rare foe or a stray may stand in at.
    open: Vec<u32>,
}

impl Ground {
    fn new(zone: &ZoneDef) -> Self {
        let level = Level::from_zone(zone);
        Self {
            size: level.pixel_size(),
            level,
            tides: tides(zone),
            spikes: rare::spikes(zone),
            spawners: zone.enemy_spawners(),
            open: super::minis::may_stand_in(zone),
        }
    }
}

pub struct ZoneSim {
    content: Arc<Content>,
    zone: Arc<ZoneDef>,
    ground: Ground,
    hooks: Hooks,
    dusk: u8,
    seed: u64,
    clock: Clock,
    /// Seconds it has run.
    time: f64,
    rules: Rules,
    /// A run's numbers (none elsewhere).
    room: Scaling,
    people: BTreeMap<PlayerId, Person>,
    foes: BTreeMap<EntityId, Foe>,
    terrain: Terrain,
    lights: daylight::Lights,
    /// State of the zone's props as told to everybody.
    props: BTreeMap<String, u8>,
    /// Foes' life is scaled for this many players.
    scale: u8,
    urgent: bool,
    stale: bool,
    out: Vec<Out>,
    senses: foes::Senses,
    hits: hits::Hits,
    shots: shots::Shots,
    gates: gates::Gates,
    rests: u32,
    dev: dev::Dev,
    digs: dig::Digs,
    dark: dusk::Dark,
    trial: Option<trial::Trial>,
    event: event::Events,
    giant: Option<giant::Giant>,
    haul: Option<haul::Haul>,
    posts: posts::Posts,
}

impl ZoneSim {
    /// The zone `s.zone`. `None`: there is none of that name, or nothing in it to simulate (a lodging).
    pub fn new(content: &Arc<Content>, s: Setup) -> Option<Self> {
        let zone = content.zone(s.zone)?;
        let dusk = s.dusk.min(DARKEST);
        let (kept, trial, event) = match s.from {
            From::Fresh => (None, None, None),
            From::Memory { kept, .. } => (Some(kept), None, kept.event.as_ref()),
            From::Going {
                kept, trial, event, ..
            } => (Some(kept), trial, event.or(kept.event.as_ref())),
        };
        let seed = kept.map_or(s.seed, |k| k.seed);
        let room = RoomId::parse(&zone.id).map(|r| r.scaling());
        let room = room.or_else(|| RunId::parse(&zone.id).map(|r| r.scaling()));
        let room = room.or_else(|| HaulId::parse(&zone.id).map(|r| r.scaling()));
        let mut z = Self {
            content: content.clone(),
            ground: Ground::new(&zone),
            hooks: s.hooks.clone(),
            dusk,
            seed,
            clock: s.clock,
            time: 0.0,
            rules: Rules::of_zone(&zone.id, dusk, room.as_ref(), s.hooks.respawn),
            room: room.unwrap_or(Scaling::NONE),
            people: BTreeMap::new(),
            foes: BTreeMap::new(),
            terrain: Terrain::new(&zone),
            lights: daylight::Lights::new(Daylight::new(&zone)),
            props: BTreeMap::new(),
            scale: 1,
            urgent: true,
            stale: false,
            out: Vec::new(),
            senses: Default::default(),
            hits: hits::Hits::new(seed, s.clock.unix),
            shots: shots::Shots::new(s.clock.unix),
            gates: gates::Gates::new(&zone),
            rests: 0,
            dev: Default::default(),
            digs: Default::default(),
            dark: Default::default(),
            trial: None,
            event: Default::default(),
            giant: None,
            haul: None,
            posts: Default::default(),
            zone,
        };
        z.terrain.tick(0.0, s.clock.cycle);
        z.spawn_all();
        z.event_new(event);
        z.giant_new(&s.from);
        match s.from {
            From::Fresh => {}
            From::Memory { kept, empty_secs } => {
                z.gates_from(&kept.props, false);
                z.posts_from(&kept.props);
                z.afterlight_out();
                z.remember(kept, empty_secs);
            }
            From::Going { kept, scale, .. } => {
                z.gates_from(&kept.props, true);
                z.posts_from(&kept.props);
                z.lamps_from(&kept.props, true);
                z.resume(kept, scale);
            }
        }
        z.giant_begins();
        z.afterlight_new();
        z.arena_look();
        if !matches!(s.from, From::Going { .. }) {
            z.foes.values_mut().for_each(|f| f.turns = true);
        }
        z.roll_new(s.first.novice);
        z.trial_new(trial);
        z.haul_new(&s.from);
        Some(z)
    }

    /// Somebody comes into the zone.
    pub fn enters(&mut self, id: PlayerId, v: Visitor) {
        self.person_enters(id, v);
    }

    /// They are gone from it: into another zone, or for good.
    pub fn leaves(&mut self, id: PlayerId) {
        let Some(p) = self.people.remove(&id) else {
            return;
        };
        self.trial_leaves(id, p.st.map(|_| p.feet));
        self.giant_leaves(id, p.feet);
        self.haul_leaves(id, p.feet);
        self.dev_ends(id);
    }

    /// What player `from` does, as they say. Only of somebody who is here.
    pub fn hears(&mut self, from: PlayerId, ev: &GameEvent) {
        // (A rest and a lever stay as they are when whoever it was has left: a zone that is made again hears of
        // them only then.)
        let stays = matches!(ev, GameEvent::WorldRested | GameEvent::PropChanged { .. });
        if !stays && !self.people.contains_key(&from) {
            return;
        }
        match ev {
            GameEvent::Hit(h) => self.hit_heard(from, h),
            GameEvent::Lure {
                pos,
                radius,
                secs,
                small,
            } => self.person_lures(from, *pos, *radius, *secs, *small),
            GameEvent::Visits(v) => self.person_visits(from, *v),
            GameEvent::PropChanged { id, state } => self.prop_heard(id, *state),
            GameEvent::HazardTriggered { id } => match Said::read(id) {
                Some(said) => self.dig_heard(from, said),
                // (Set off is set off: a ledge crumbles, a cap comes off a lamp.)
                None if self.lamp_struck(id) => {}
                None => {
                    self.terrain.trigger_hazard(id);
                }
            },
            GameEvent::ProjectileGone { by, seq, struck } => {
                self.shot_gone(*by, *seq, *struck);
            }
            GameEvent::PlayerDowned { .. } | GameEvent::PlayerDied => {
                self.person_down(from, true);
                self.trial_hears(from, ev);
                self.giant_hears(from, ev);
                self.haul_hears(from, ev);
            }
            GameEvent::PlayerRespawned | GameEvent::PlayerRevived { .. } => {
                self.person_down(from, false);
                self.trial_hears(from, ev);
                self.giant_hears(from, ev);
                self.haul_hears(from, ev);
            }
            GameEvent::TrialAct { .. } => self.trial_hears(from, ev),
            GameEvent::GiantAct { .. } => self.giant_hears(from, ev),
            GameEvent::HaulAct { .. } => self.haul_hears(from, ev),
            GameEvent::LampWork { post, what, arg } => {
                if let Some(act) = Act::read(*what, *arg) {
                    self.post_worked(from, *post, act);
                }
            }
            GameEvent::WorldEventPoints { slot, amount } => {
                self.event_hears(from, *slot, *amount);
            }
            GameEvent::Dev { line } => self.dev_heard(from, line),
            GameEvent::WorldRested => self.rests(Some(from)),
            _ => {}
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        self.out.push(Out::Log(line.into()));
    }

    fn say(&mut self, ev: GameEvent) {
        self.out.push(Out::Event(ev));
    }

    /// The world's dark reaches it: not a run's rooms.
    fn darkens(&self) -> bool {
        reaches(&self.zone.id)
    }

    /// Moves the zone on by `dt` seconds.
    pub fn tick(&mut self, dt: f32, clock: Clock) {
        // (A step of nothing, or one that is no number, would get into every speed.)
        if !(dt.is_finite() && dt > 0.0 && clock.cycle.is_finite()) {
            return;
        }
        let dt = dt.min(LONGEST);
        self.clock = clock;
        self.time += f64::from(dt);
        self.people_tick(dt);
        self.lamps_tick(dt);
        self.trial_tick(dt);
        self.giant_tick(dt);
        self.haul_tick(dt);
        self.rest_tick();
        self.scale_tick();
        self.dev_tick(dt);
        self.foes_tick(dt);
        // (Foes stand on platforms where they were: so does whoever the engine moves.)
        self.terrain.tick(dt, clock.cycle);
        self.shots_tick(dt);
        self.afterlight_tick();
        self.gates_tick();
        self.spots_tick();
        self.dusk_tick(dt);
        self.dig_tick(dt);
        self.posts_tick(dt);
        self.hits_tick(dt);
        self.event_tick(dt);
    }

    /// What it had to say since the last call, in order.
    pub fn take_out(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    /// Since the last call something happened that everybody has to see at once.
    pub fn urgent(&mut self) -> bool {
        std::mem::take(&mut self.urgent)
    }

    /// How many players its foes are scaled for.
    pub fn scale(&self) -> u8 {
        self.scale.max(1)
    }

    /// An abandoned trial, or a journey nobody came back to: it can't go on.
    pub fn stale(&self) -> bool {
        self.stale
    }

    /// What somebody says of themselves: where they are, how they stand.
    pub fn state(&mut self, id: PlayerId, st: &PlayerState) {
        self.person_state(id, st);
    }

    /// A zone that goes on in the middle ([`From::Going`]): the shots that were in the air.
    pub fn resume_shots(&mut self, shots: &[ShotSnap]) {
        self.shots.resume(shots);
    }

    /// Shots of its foes that are in the air.
    pub fn shots(&self) -> Vec<ShotSnap> {
        self.shots.snaps()
    }
}
