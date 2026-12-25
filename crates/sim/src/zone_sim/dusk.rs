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

#[cfg(test)]
mod tests {
    use super::super::scene::*;
    use super::*;
    use crate::coop::Arena;
    use crate::zone_sim::{Out, ZoneSim};
    use coop_protocol::GameEvent;

    fn shots(out: &[Out], kind: &str) -> Vec<(u32, V2)> {
        heard(out)
            .filter_map(|e| match e {
                GameEvent::ProjectileFired {
                    owner,
                    kind: k,
                    pos,
                    ..
                } if *k == projectile_id(kind) => Some((owner.0, V2::from_arr(*pos))),
                _ => None,
            })
            .collect()
    }

    fn elite(z: &mut ZoneSim, id: u32, e: Elite) {
        let f = z.foes.get_mut(&EntityId(id)).unwrap();
        f.set_elite(e);
        f.brain.mode = Mode::Windup;
    }

    #[test]
    fn wards_cover_whoever_stands_near() {
        for step in 0..=dusk::DARKEST {
            let mut z = fresh("rootwound", step, 0, None);
            party(&mut z, 1);
            elite(&mut z, 0, Elite::Warding);
            let at = z.foes[&EntityId(0)].feet();
            let foe = |z: &mut ZoneSim, id: u32, dx: f32| {
                let f = z.foes.get_mut(&EntityId(id)).unwrap();
                f.stand_at(at + V2::new(dx, 0.0));
            };
            foe(&mut z, 1, 50.0);
            foe(&mut z, 2, dusk::WARD_RADIUS + 5.0);
            z.dusk_tick(DT);
            let warded = |z: &ZoneSim| [0, 1, 2].map(|i| z.foes[&EntityId(i)].brain.warded);
            assert_eq!(warded(&z), [false, step > 0, false], "step {step}");
            // It falls, or the world is lit again.
            if step % 2 == 0 {
                z.foes.get_mut(&EntityId(0)).unwrap().brain.mark_dead();
            } else {
                z.dusk = 0;
            }
            z.dusk_tick(DT);
            assert_eq!(warded(&z), [false; 3]);
        }
    }

    #[test]
    fn smouldering_foes_burn_the_floor_they_walk_on() {
        for step in 0..=dusk::DARKEST {
            let mut z = fresh("rootwound", step, 0, None);
            party(&mut z, 1);
            elite(&mut z, 3, Elite::Smouldering);
            z.take_out();
            let at = z.foes[&EntityId(3)].feet();
            for i in 0..120 {
                let f = z.foes.get_mut(&EntityId(3)).unwrap();
                f.stand_at(at + V2::new(i as f32, 0.0));
                z.dusk_tick(DT);
            }
            let out = z.take_out();
            let lit = shots(&out, "ember_trail");
            assert_eq!(lit.len(), if step > 0 { 4 } else { 0 });
            assert_eq!(
                logged(&out, "[dusk] e=3 burns the floor"),
                usize::from(step > 0)
            );
            assert!(lit.iter().all(|(e, p)| *e == 3 && p.y == at.y - 6.0));
            // Asleep it burns nothing.
            z.foes.get_mut(&EntityId(3)).unwrap().brain.mode = Mode::Idle;
            z.dusk_tick(DT);
            assert!(z.take_out().is_empty());
        }
    }

    #[test]
    fn the_dark_falls_on_who_fights_a_boss() {
        for (step, falls) in [(0, 0), (1, 1), (2, 2), (3, 3)] {
            let mut z = fresh("sough_arena", step, 0, None);
            party(&mut z, 4);
            let is_boss = |f: &super::super::Foe| f.is_boss();
            let boss = z.foes.iter().find(|(_, f)| is_boss(f)).map(|(id, _)| *id);
            let boss = boss.expect("a boss");
            for _ in 0..(20.0 / DT) as u32 {
                z.dusk_tick(DT);
            }
            assert_eq!(shots(&z.take_out(), "dusk_fall"), [], "nobody fights");

            z.foes.get_mut(&boss).unwrap().brain.phase = 1;
            // One lies there, one waits outside, one is nowhere.
            z.gates.sealed = Some(Arena {
                gate_x: 500.0,
                side: 1.0,
            });
            let inside = V2::new(700.0, 100.0);
            stands(&mut z, 1, inside);
            stands(&mut z, 2, inside);
            super::super::scene::falls(&mut z, 2);
            stands(&mut z, 3, V2::new(300.0, 100.0));
            leaves(&mut z, 4);
            enters(&mut z, 4, Default::default());
            stands(&mut z, 4, V2::new(f32::NAN, f32::NAN));
            for _ in 0..(16.0 / DT) as u32 {
                z.dusk_tick(DT);
            }
            let out = z.take_out();
            let marks = shots(&out, "dusk_fall");
            assert_eq!(marks, vec![(boss.0, inside - V2::new(0.0, 14.0)); falls]);
            assert_eq!(logged(&out, "[dusk] the dark falls on 1 mark(s)"), falls);
        }
    }

    #[test]
    fn a_run_knows_no_dark() {
        let id = crate::trials::RunId::new(crate::trials::TrialKind::Lantern, 1, 20, 0).zone_id();
        let mut z = fresh(&id, 3, 0, None);
        party(&mut z, 1);
        z.take_out();
        elite(&mut z, 0, Elite::Smouldering);
        z.dusk_tick(1.0);
        assert!(z.take_out().is_empty());
    }
}
