//! The players in the zone, as far as it has to know them.

use super::ZoneSim;
use crate::math::V2;
use coop_protocol::{AnimState, PlayerId, PlayerState, Visitor, state_flags};

#[derive(Debug, Clone, Default)]
pub struct Person {
    pub visitor: Visitor,
    pub st: Option<PlayerState>,
    /// Where they stand (once there is a state).
    pub feet: V2,
    pub down: bool,
}

impl Person {
    /// Here, alive and on their feet.
    pub fn stands(&self) -> bool {
        self.st
            .is_some_and(|s| s.hp > 0 && !matches!(s.anim, AnimState::Downed | AnimState::Dead))
    }

    fn flag(&self, bit: u8) -> bool {
        self.st.is_some_and(|s| s.flags & bit != 0)
    }

    pub fn spared(&self) -> bool {
        self.flag(state_flags::SPARED)
    }

    pub fn airborne(&self) -> bool {
        self.flag(state_flags::AIR)
    }
}

impl ZoneSim {
    pub(super) fn players(&self) -> u32 {
        (self.people.len() as u32).max(1)
    }

    pub(super) fn person_state(&mut self, _id: PlayerId, _st: &PlayerState) {}

    pub(super) fn people_tick(&mut self, _dt: f32) {}
}
