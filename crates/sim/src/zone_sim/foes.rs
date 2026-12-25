//! The foes: what they see, how they move, what they do.

use super::ZoneSim;
use crate::body::Body;
use crate::enemy_ai::{Elite, EnemyBrain};
use crate::math::V2;
use crate::status::StatusSet;
use coop_protocol::EntityId;

/// How an enemy spawner was set up (from the zone file + level).
#[derive(Debug, Clone, Copy, Default)]
pub struct SpawnInfo {
    pub level: u16,
    /// Feet position while hanging from the ceiling found above the spawner (droppers).
    pub ceiling: Option<V2>,
    pub forced_elite: bool,
    pub summon_only: bool,
    /// Percent of its harm (0: all of it).
    pub harm_pct: i32,
}

pub struct Foe {
    pub brain: EnemyBrain,
    pub body: Body,
    pub statuses: StatusSet,
}

impl Foe {
    pub fn alive(&self) -> bool {
        self.brain.alive()
    }

    pub fn feet(&self) -> V2 {
        self.body.feet
    }

    pub fn is_boss(&self) -> bool {
        self.brain.def.is_boss()
    }

    pub fn activate(&mut self, _at: V2) {}

    pub fn despawn(&mut self) {}

    pub fn stand_at(&mut self, _at: V2) {}

    pub fn set_home(&mut self, home: V2) {
        self.brain.home = home;
    }

    pub fn set_elite(&mut self, e: Elite) -> bool {
        self.brain.set_elite(e)
    }

    pub fn rescale(&mut self, new_max: i32) {
        self.brain.rescale(new_max);
    }
}

impl ZoneSim {
    pub(super) fn foe_add(
        &mut self,
        _id: EntityId,
        _kind: u16,
        _home: V2,
        _info: SpawnInfo,
        _bounds: (f32, f32),
    ) {
    }

    pub(super) fn foes_tick(&mut self, _dt: f32) {}
}
