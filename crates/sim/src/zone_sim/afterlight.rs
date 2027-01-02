//! The afterlight in a boss's hall (docs/REMATCHES.md): whether the next fight there is with the boss as it
//! is, or as the hall remembers it ([`crate::enemy_ai::afterlit`]).
//!
//! It is one prop, [`PROP`]. Somebody asks by saying how it shall stand, as with a lever; the zone answers
//! everybody with how it stands then, which a fight under way doesn't change. The boss is exchanged while it
//! sleeps. It goes out when the boss it lit falls, and when everybody has left.

use super::ZoneSim;
use super::dev::is_dev;
use crate::enemy_ai::{catalog, enemy_def};
use coop_protocol::{EntityId, GameEvent};

/// The prop's name in every boss's zone.
pub const PROP: &str = "afterlight";
/// The boss as the hall remembers it. (0: as it is.)
pub const LIT: u8 = 1;

impl ZoneSim {
    /// The zone's own boss: its spawner, what it is as it is, and what it is afterlit.
    fn afterlight_boss(&self) -> Option<(EntityId, u16, u16)> {
        let id = self
            .foes
            .iter()
            .find(|(id, f)| !is_dev(**id) && f.is_boss());
        let id = *id?.0;
        let usual = self.ordinary(id)?;
        let lit = catalog().afterlit(&enemy_def(usual).key)?.id;
        Some((id, usual, lit))
    }

    /// Whether `kind` may stand at spawner `id`, for it is the afterlit form of the one that does.
    pub(super) fn afterlit_of(&self, id: EntityId, kind: u16) -> bool {
        let lit = catalog().kind(kind).and_then(|d| d.remembers.as_deref());
        let usual = self.ordinary(id).map(enemy_def);
        lit.is_some() && lit == usual.map(|d| d.key.as_str())
    }

    fn afterlight_lit(&self) -> bool {
        self.props.get(PROP) == Some(&LIT)
    }

    /// Test hook `--afterlit`.
    pub(super) fn afterlight_new(&mut self) {
        if self.hooks.afterlit && self.afterlight_boss().is_some() {
            self.props.insert(PROP.to_owned(), LIT);
            self.afterlight_tick();
        }
    }

    /// Somebody wants it to stand so. Everybody is told how it does.
    pub(super) fn afterlight_heard(&mut self, state: u8) {
        let Some((id, ..)) = self.afterlight_boss() else {
            return;
        };
        let fights = self.foes.get(&id).is_some_and(|f| f.brain.fight_active());
        if !fights {
            self.props.insert(PROP.to_owned(), state.min(LIT));
        }
        self.afterlight_say();
    }

    fn afterlight_say(&mut self) {
        let state = u8::from(self.afterlight_lit());
        self.say(GameEvent::PropChanged {
            id: PROP.to_owned(),
            state,
        });
        self.log(format!("[afterlight] {state}"));
    }

    /// Everybody had left: it has gone out.
    pub(super) fn afterlight_out(&mut self) {
        if let Some(state) = self.props.get_mut(PROP) {
            *state = 0;
        }
    }

    /// The sleeping boss is the one that was asked for.
    pub(super) fn afterlight_tick(&mut self) {
        if !self.props.contains_key(PROP) {
            return;
        }
        let Some((id, usual, lit)) = self.afterlight_boss() else {
            return;
        };
        let Some(b) = self.foes.get(&id).map(|f| &f.brain) else {
            return;
        };
        if !b.alive() {
            // (What fell is what it was lit for.)
            if b.def.id == lit && self.afterlight_lit() && !self.hooks.afterlit {
                self.props.insert(PROP.to_owned(), 0);
                self.afterlight_say();
            }
            return;
        }
        let want = if self.afterlight_lit() { lit } else { usual };
        if b.fight_active() || b.def.id == want || !self.recast(id, want) {
            return;
        }
        self.foe_renewed(id);
        self.foe_for_party(id);
        self.urgent = true;
        self.log(format!(
            "[afterlight] e={} is {} now",
            id.0,
            enemy_def(want).key
        ));
    }
}
