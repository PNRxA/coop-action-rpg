//! Somebody rested: the fallen return (rules: [`crate::rest`]).

use super::{Foe, ZoneSim};
use crate::rest::out_of_sight;
use coop_protocol::{EntityId, PlayerId};

impl ZoneSim {
    /// Somebody in the world rested: `by`, in this zone, or (`None`) elsewhere. The zone's fallen are
    /// called back: all at once if whoever rested is alone here, else out of everybody's sight. (Not besides
    /// [`Self::hears`] of the same `WorldRested`: that is this.)
    pub fn rests(&mut self, by: Option<PlayerId>) {
        // Those it brings back here roll anew.
        self.rests = self.rests.wrapping_add(1);
        let called = self.foes.values_mut().map(|f| usize::from(f.brain.rest()));
        let n: usize = called.sum();
        self.rare_rested();
        self.urgent = true;
        let alone = self.people.len() == 1 && by.is_some_and(|by| self.people.contains_key(&by));
        let now = if alone {
            self.raise(|f| f.brain.rest_pending())
        } else {
            self.rest_tick()
        };
        self.log(format!(
            "[zone] {n} fallen enemies return in {}: {now} now, {} once out of sight",
            self.zone.id,
            n.saturating_sub(now)
        ));
    }

    /// Every fallen regular enemy that `is` returns on the next tick, in sight or not. How many.
    pub(super) fn raise(&mut self, is: impl Fn(&Foe) -> bool) -> usize {
        let foes = self.foes.values_mut().filter(|f| is(f));
        foes.map(|f| usize::from(f.brain.return_now())).sum()
    }

    /// Enemies a rest called back return once no player here can see their home. How many do now.
    pub(super) fn rest_tick(&mut self) -> usize {
        let mut n = 0;
        let mut back: Vec<(EntityId, f32)> = Vec::new();
        for (id, f) in &mut self.foes {
            // (Not one already on its way.)
            if !f.brain.rest_pending() || f.brain.respawn_in() <= 0.0 {
                continue;
            }
            let home = f.brain.home;
            // Everyone, downed and dead players too: they still have a screen.
            let players = self.people.values().map(|p| p.st.map(|_| p.feet));
            let cam = &self.content.tuning.camera;
            if out_of_sight(home, players, self.ground.size, cam) && f.brain.return_now() {
                let all = self.people.values().map(|p| (p.feet - home).length());
                back.push((*id, all.fold(f32::INFINITY, f32::min)));
                n += 1;
            }
        }
        for (id, near) in back {
            self.log(format!(
                "[zone] e={} returns out of sight (nearest player {near:.0} px)",
                id.0
            ));
        }
        n
    }
}
