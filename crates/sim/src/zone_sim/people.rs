//! The players in the zone, as far as it has to know them.

use super::ZoneSim;
use crate::lure::{COME_RADIUS, Decoy};
use crate::math::V2;
use coop_protocol::{AnimState, PlayerId, PlayerState, Visitor, state_flags};

/// Farthest place and highest speed anybody can have: far beyond the widest level.
pub(super) const FAR: f32 = 1e5;
/// Decoys of one player that stand at once, how far one is heard and how long it stands at most.
const DECOYS: usize = 8;
const DECOY_RADIUS: f32 = 2000.0;
const DECOY_SECS: f32 = 60.0;

/// `p` if it is a place somebody can be at.
pub(super) fn place(p: [f32; 2]) -> Option<V2> {
    // (Also false for what is no number.)
    let near = p.iter().all(|x| x.abs() <= FAR);
    near.then(|| V2::from_arr(p))
}

#[derive(Debug, Clone, Default)]
pub struct Person {
    pub visitor: Visitor,
    pub st: Option<PlayerState>,
    /// Where they stand (once there is a state).
    pub feet: V2,
    pub down: bool,
    /// Decoys of theirs that stand.
    pub(super) decoys: Vec<Decoy>,
    pub(super) blows: super::hits::Seen,
}

impl Person {
    /// Here, alive and on their feet.
    pub fn stands(&self) -> bool {
        !self.down && self.st.is_some_and(|s| up(&s))
    }

    /// On the move by their own steps.
    pub fn walks(&self) -> bool {
        use AnimState::{Dash, Jump, Run, WallSlide};
        let moves = |a| matches!(a, Run | Jump | Dash | WallSlide);
        self.stands() && self.st.is_some_and(|s| moves(s.anim))
    }

    /// Their weapon is swung.
    pub fn strikes(&self) -> bool {
        use AnimState::{AttackDown, AttackSide, AttackUp};
        let swings = |a| matches!(a, AttackSide | AttackUp | AttackDown);
        self.stands() && self.st.is_some_and(|s| swings(s.anim))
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

    /// Their wisp, if it draws foes.
    pub(super) fn wisp(&self) -> Option<Decoy> {
        let w = self.st?.wisp.filter(|_| self.flag(state_flags::LURES))?;
        Some(Decoy {
            pos: self.feet + V2::new(f32::from(w[0]), f32::from(w[1])),
            secs: 1.0,
            radius: COME_RADIUS,
            small: true,
        })
    }
}

fn up(s: &PlayerState) -> bool {
    s.hp > 0 && !matches!(s.anim, AnimState::Downed | AnimState::Dead)
}

fn sane(mut v: Visitor) -> Visitor {
    v.windups = if v.windups.is_finite() {
        v.windups.clamp(1.0, 2.0)
    } else {
        1.0
    };
    v
}

impl ZoneSim {
    pub(super) fn players(&self) -> u32 {
        (self.people.len() as u32).max(1)
    }

    pub(super) fn person_enters(&mut self, id: PlayerId, v: Visitor) {
        if id == PlayerId::ZONE {
            return;
        }
        if let Some(p) = self.people.get_mut(&id) {
            p.visitor = sane(v);
            return;
        }
        let p = Person {
            visitor: sane(v),
            ..Default::default()
        };
        self.people.insert(id, p);
        self.trial_enters(id);
        self.event_enters(id);
        self.giant_enters(id);
        self.haul_enters(id);
    }

    pub(super) fn person_visits(&mut self, id: PlayerId, v: Visitor) {
        if let Some(p) = self.people.get_mut(&id) {
            p.visitor = sane(v);
        }
    }

    pub(super) fn person_down(&mut self, id: PlayerId, down: bool) {
        if let Some(p) = self.people.get_mut(&id) {
            p.down = down;
        }
    }

    pub(super) fn person_state(&mut self, id: PlayerId, st: &PlayerState) {
        let (Some(p), Some(feet)) = (self.people.get_mut(&id), place(st.pos)) else {
            return;
        };
        if place(st.vel).is_none() {
            return;
        }
        p.feet = feet;
        // (On their feet by their own word, whatever was heard of a fall before.)
        p.down &= !up(st);
        p.st = Some(*st);
    }

    pub(super) fn person_lures(
        &mut self,
        id: PlayerId,
        pos: [f32; 2],
        radius: f32,
        secs: f32,
        small: bool,
    ) {
        let (Some(p), Some(pos)) = (self.people.get_mut(&id), place(pos)) else {
            return;
        };
        if !(radius > 0.0 && secs > 0.0) {
            return;
        }
        if p.decoys.len() >= DECOYS {
            p.decoys.remove(0);
        }
        p.decoys.push(Decoy {
            pos,
            secs: secs.min(DECOY_SECS),
            radius: radius.min(DECOY_RADIUS),
            small,
        });
    }

    pub(super) fn people_tick(&mut self, dt: f32) {
        for p in self.people.values_mut() {
            p.decoys.retain_mut(|d| d.step(dt));
        }
    }

    /// How much longer foes wind up: as the only player here wants it.
    pub(super) fn windups(&self) -> f32 {
        match self.people.len() {
            1 => self
                .people
                .values()
                .next()
                .map_or(1.0, |p| p.visitor.windups),
            _ => 1.0,
        }
    }
}
