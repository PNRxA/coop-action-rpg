//! One zone with everything in it that players share: its foes, their shots, gates, trials, world
//! events. It runs in the server for a shared world and in the game for one who plays alone.
//!
//! It is told what players do ([`ZoneSim::hears`], [`ZoneSim::state`]), moved on in fixed steps
//! ([`ZoneSim::tick`]) and says what came of it ([`ZoneSim::take_out`], [`ZoneSim::states`]). It reads no
//! clock, no environment and no static that changes, and prints nothing: the same calls give the same
//! zone. What players say is never trusted to make sense, and never makes it panic.

mod dev;
mod dusk;
mod event;
mod foes;
mod gates;
mod hits;
mod people;
mod rest;
mod shots;
mod spawn;
#[cfg(test)]
mod tests;
mod trial;

use std::collections::BTreeMap;
use std::sync::Arc;

use coop_protocol::{
    EntityId, EntityState, EventSnap, GameEvent, PlayerId, PlayerState, ShotSnap, TrialSnap,
    Visitor,
};

use super::content::Content;
use super::enemy_ai::Rules;
use super::terrain::Terrain;
use super::world_events::ScheduleCfg;
use super::zone::ZoneDef;

pub use foes::Foe;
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
    pub no_rares: bool,
}

/// A zone put down for later: what the world store keeps of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub entities: Vec<EntityState>,
    pub props: BTreeMap<String, u8>,
    pub seed: u64,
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

pub struct ZoneSim {
    content: Arc<Content>,
    zone: Arc<ZoneDef>,
    hooks: Hooks,
    dusk: u8,
    seed: u64,
    clock: Clock,
    rules: Rules,
    people: BTreeMap<PlayerId, Person>,
    foes: BTreeMap<EntityId, Foe>,
    terrain: Terrain,
    /// State of the zone's props as told to everybody.
    props: BTreeMap<String, u8>,
    /// Foes' life is scaled for this many players.
    scale: u8,
    urgent: bool,
    stale: bool,
    out: Vec<Out>,
    hits: hits::Hits,
    shots: shots::Shots,
    gates: gates::Gates,
    spots: spawn::Spots,
    rests: rest::Rests,
    dark: dusk::Dark,
    trial: Option<trial::Trial>,
    event: event::Events,
}

impl ZoneSim {
    fn log(&mut self, line: impl Into<String>) {
        self.out.push(Out::Log(line.into()));
    }

    fn say(&mut self, ev: GameEvent) {
        self.out.push(Out::Event(ev));
    }

    /// Moves the zone on by `dt` seconds.
    pub fn tick(&mut self, dt: f32, clock: Clock) {
        self.clock = clock;
        self.terrain.tick(dt, clock.cycle);
        self.people_tick(dt);
        self.trial_tick(dt);
        self.rest_tick(dt);
        self.scale_tick();
        self.foes_tick(dt);
        self.shots_tick(dt);
        self.gates_tick(dt);
        self.spots_tick(dt);
        self.dusk_tick(dt);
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
        self.scale
    }

    /// An abandoned trial: it can't go on.
    pub fn stale(&self) -> bool {
        self.stale
    }
}

/// Used by the server: a state somebody sent.
impl ZoneSim {
    pub fn state(&mut self, id: PlayerId, st: &PlayerState) {
        self.person_state(id, st);
    }

    pub fn shots(&self) -> Vec<ShotSnap> {
        self.shots.snaps()
    }
}
