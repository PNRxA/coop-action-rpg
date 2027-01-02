//! The levels and numbers a simulation runs on: the game's own, compiled in, or what whoever hosts has.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use super::giant;
use super::haul::{HaulId, Road};
use super::sounding::{RoomId, build_room};
use super::trials::{RunId, TrialKind, build_run};
use super::tuning::Tuning;
use super::world::WorldDef;
use super::zone::ZoneDef;

/// `godot/levels/**/*.zone`: (path from there, text), sorted.
const LEVELS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/levels.rs"));
const TUNING: &str = include_str!("../../../godot/data/tuning.json");

#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    pub world: WorldDef,
    pub tuning: Tuning,
    /// The hand-made rooms of the trials (`levels/trials`), by id. They are no places of the world.
    pub trial_rooms: BTreeMap<String, ZoneDef>,
    /// The giant's landing (`levels/landing`). Nor is this.
    pub landing: Arc<ZoneDef>,
}

impl Content {
    /// `world` and `tuning`, with the trials' rooms as compiled in.
    pub fn new(world: WorldDef, tuning: Tuning) -> Self {
        let rooms = LEVELS
            .iter()
            .filter(|(name, _)| name.starts_with("trials/"));
        let parse =
            |name: &str, src: &str| ZoneDef::parse(src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let trial_rooms = rooms
            .map(|(name, src)| parse(name, src))
            .map(|z| (z.id.clone(), z))
            .collect();
        let landing = LEVELS
            .iter()
            .find(|(name, _)| name.starts_with("landing/"))
            .map(|(name, src)| parse(name, src))
            .expect("levels/landing");
        Self {
            world,
            tuning,
            trial_rooms,
            landing: Arc::new(landing),
        }
    }

    /// The game as it was built.
    pub fn built_in() -> Arc<Self> {
        static BUILT_IN: OnceLock<Arc<Content>> = OnceLock::new();
        let make = || {
            let world = LEVELS
                .iter()
                .filter(|(name, _)| !name.contains('/'))
                .copied();
            let world = WorldDef::from_sources(world)
                .unwrap_or_else(|e| panic!("the levels: {}", e.join("; ")));
            let tuning = Tuning::from_json(TUNING).expect("tuning.json is valid");
            Arc::new(Self::new(world, tuning))
        };
        BUILT_IN.get_or_init(make).clone()
    }

    /// The zone called `id`: a level, the giant's landing, or one made from its id (a dive's room, a trial's, the lamp cart's road). `None` for one
    /// that doesn't exist, and for lodgings, where there is nothing to simulate.
    pub fn zone(&self, id: &str) -> Option<Arc<ZoneDef>> {
        if giant::is_landing(id) {
            return Some(self.landing.clone());
        }
        let made = || {
            if let Some(r) = RoomId::parse(id) {
                return Some(build_room(self.world.zone(r.base_zone())?, &r));
            }
            if let Some(r) = HaulId::parse(id) {
                return Some(Road::build(&r).zone);
            }
            let r = RunId::parse(id)?;
            Some(build_run(self.trial_room(r.kind)?, &r))
        };
        self.world.zone(id).cloned().or_else(made).map(Arc::new)
    }

    fn trial_room(&self, kind: TrialKind) -> Option<&ZoneDef> {
        self.trial_rooms.get(kind.base_zone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_is_compiled_in() {
        let c = Content::built_in();
        for id in coop_protocol::LEVELS {
            assert_eq!(c.zone(id).expect(id).id, *id);
        }
        assert_eq!(c.world.zones.len(), coop_protocol::LEVELS.len());
        assert_eq!(c.world.start, "hub");
        // What the game reads from its folder is the same world.
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let read = WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        assert!(c.world == read);
        assert!(Arc::ptr_eq(&c, &Content::built_in()));
    }

    #[test]
    fn rooms_are_built_from_their_ids() {
        let c = Content::built_in();
        assert_eq!(c.trial_rooms.len(), TrialKind::ALL.len());
        for kind in TrialKind::ALL {
            let id = RunId::new(kind, 7, 20, 0).zone_id();
            let z = c.zone(&id).expect("a trial");
            assert_eq!(z.id, id);
            assert!(!z.enemy_spawners().is_empty());
        }
        let mut r = RoomId::first(3, 1);
        for _ in 0..12 {
            let z = c.zone(&r.zone_id()).expect("a room of a dive");
            assert_eq!(z.id, r.zone_id());
            assert_eq!(z.enemy_spawners().is_empty(), r.is_landing());
            r = r.next(r.offers().first().copied().filter(|_| r.is_landing()));
        }
        for id in ["lodge-0", "nowhere", "", "trial-", "sounding-x"] {
            assert!(c.zone(id).is_none(), "{id}");
        }
    }
}
