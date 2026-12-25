//! What a darker world adds to the zone (rules: [`crate::dusk`]): wards, burning floor, falling dark.

use super::ZoneSim;
use crate::dusk::{self, FALL_WARNS, Falls, Flames};
use crate::enemy_ai::{Elite, Mode, projectile_id};
use crate::math::V2;
use coop_protocol::EntityId;

/// The ground shows for this long where a flame comes up.
const FLAME_WARNS: f32 = 0.35;

#[derive(Default)]
pub struct Dark {
    flames: Flames,
    falls: Falls,
    /// Filled anew every tick.
    spots: Vec<(EntityId, V2)>,
    lit: Vec<(EntityId, V2)>,
    new: Vec<EntityId>,
    feet: Vec<V2>,
}

impl ZoneSim {
    pub(super) fn dusk_tick(&mut self, dt: f32) {
        if self.dusk == 0 || !dusk::reaches(&self.zone.id) {
            // (An event's creatures outlast a world that is lit again.)
            for f in self.foes.values_mut() {
                f.brain.warded = false;
            }
            return;
        }
        self.dusk_wards();
        self.dusk_flames(dt);
        self.dusk_falls(dt);
    }

    /// Who stands near a Warding elite. (Every client finds that out for itself, to show it.)
    fn dusk_wards(&mut self) {
        let wards = &mut self.dark.spots;
        wards.clear();
        let up = (self.foes.iter()).filter(|(_, f)| f.alive() && f.brain.elite == Elite::Warding);
        wards.extend(up.map(|(id, f)| (*id, f.feet())));
        for (id, f) in &mut self.foes {
            let plain = !f.brain.def.is_boss() && !f.brain.def.is_mini();
            f.brain.warded = plain && dusk::covered(*id, f.feet(), wards);
        }
    }

    fn dusk_flames(&mut self, dt: f32) {
        let d = &mut self.dark;
        d.spots.clear();
        d.lit.clear();
        d.new.clear();
        let hot = self.foes.iter().filter(|(_, f)| {
            f.alive() && f.brain.elite == Elite::Smouldering && f.brain.mode != Mode::Idle
        });
        d.spots.extend(hot.map(|(id, f)| (*id, f.feet())));
        d.flames.tick(dt, &d.spots, &mut d.lit, &mut d.new);
        for i in 0..self.dark.new.len() {
            let id = self.dark.new[i];
            self.log(format!("[dusk] e={} burns the floor", id.0));
        }
        for i in 0..self.dark.lit.len() {
            let (id, at) = self.dark.lit[i];
            let at = at - V2::new(0.0, 6.0);
            let kind = projectile_id("ember_trail");
            self.fire(id, kind, at, V2::ZERO, FLAME_WARNS);
        }
    }

    fn dusk_falls(&mut self, dt: f32) {
        let fights = |f: &super::Foe| f.brain.def.is_boss() && f.alive() && f.brain.fight_active();
        let Some(boss) = self.foes.iter().find(|(_, f)| fights(f)).map(|(id, _)| *id) else {
            self.dark.falls = Falls::default();
            return;
        };
        // (Whoever waits outside the gate is left alone.)
        let arena = self.arena();
        let up = self.people.values().filter(|p| p.stands());
        let up = up
            .map(|p| p.feet)
            .filter(|p| p.x.is_finite() && p.y.is_finite() && arena.is_none_or(|a| a.inside(*p)));
        self.dark.feet.clear();
        self.dark.feet.extend(up);
        let marks = self.dark.falls.tick(dt, self.dusk, &self.dark.feet);
        if !marks.is_empty() {
            self.log(format!("[dusk] the dark falls on {} mark(s)", marks.len()));
        }
        let kind = projectile_id("dusk_fall");
        for at in marks {
            let at = at - V2::new(0.0, 14.0);
            self.fire(boss, kind, at, V2::ZERO, FALL_WARNS);
        }
    }
}
