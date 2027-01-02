//! What a treasure chart's dig wakes (docs/CHARTS.md#guards): foes of the zone's own kinds come up around
//! whoever dug, and the cache lies open once they are down. Everything else about charts is the players'.

use std::collections::VecDeque;

use super::dev::{FIRST_ID, IDS, room_for_one};
use super::foes::SpawnInfo;
use super::{Out, ZoneSim};
use crate::coop::scaled_max_hp;
use crate::digs::{MAX_GUARDS, Said};
use crate::dusk::foe_level_at;
use crate::enemy_ai::{Archetype, EnemyDef, enemy_def, kind_id};
use crate::math::V2;
use crate::places::spots;
use crate::zone::cell_feet;
use coop_protocol::{EntityId, GameEvent, PlayerId};

/// Digs with guards that go on at once.
const MOST: usize = 4;
/// Open ones a zone remembers.
const REMEMBERED: usize = 64;
/// Guards nobody has beaten go back to sleep after this long.
const PATIENCE: f32 = 240.0;

/// A dig whose guards are up.
struct Dig {
    id: u32,
    guards: Vec<EntityId>,
    t: f32,
}

#[derive(Default)]
pub struct Digs {
    now: Vec<Dig>,
    /// The last ones that lie open: whoever digs there too wakes nothing more.
    open: VecDeque<u32>,
    used: u32,
}

/// Fights by itself wherever it is set down.
fn guards(def: &EnemyDef) -> bool {
    !def.is_boss()
        && !def.is_mini()
        && !matches!(
            def.archetype,
            Archetype::Turret
                | Archetype::Dropper
                | Archetype::Burrower
                | Archetype::Ambusher
                | Archetype::Warden
                | Archetype::Summoner
                | Archetype::Mender
                | Archetype::Sniper
                | Archetype::Splicer
        )
}

impl ZoneSim {
    /// Somebody says something about a dig.
    pub(super) fn dig_heard(&mut self, from: PlayerId, said: Said) {
        let Said::Dug { id, cell, guards } = said else {
            return;
        };
        if self.digs.now.iter().any(|d| d.id == id) {
            // (Two who dug at once, or one who fell and has come back.)
            self.dig_say(Said::Guarded { id });
            return;
        }
        if self.digs.open.contains(&id) {
            self.dig_say(Said::Open { id });
            return;
        }
        let at = cell_feet(cell.0, cell.1);
        let up = self.dig_guards(at, guards.min(MAX_GUARDS));
        self.log(format!(
            "[chart] #{} dug up {id:x} at {cell:?}: {} guards",
            from.0,
            up.len()
        ));
        if up.is_empty() {
            self.dig_open(id);
            return;
        }
        self.digs.now.push(Dig {
            id,
            guards: up,
            t: 0.0,
        });
        self.urgent = true;
        self.dig_say(Said::Guarded { id });
    }

    fn dig_open(&mut self, id: u32) {
        self.digs.open.push_back(id);
        if self.digs.open.len() > REMEMBERED {
            self.digs.open.pop_front();
        }
        self.dig_say(Said::Open { id });
    }

    fn dig_say(&mut self, said: Said) {
        self.out
            .push(Out::Event(GameEvent::HazardTriggered { id: said.word() }));
    }

    /// `n` guards around `at`, and one more for every second player. None where the zone has no foes that
    /// could, or too much is going on.
    pub(super) fn dig_guards(&mut self, at: V2, n: u8) -> Vec<EntityId> {
        let mut kinds: Vec<u16> = Vec::new();
        for (spawn, _) in &self.ground.spawners {
            let kind = kind_id(&spawn.kind).filter(|k| !spawn.summon && guards(enemy_def(*k)));
            if let Some(k) = kind.filter(|k| !kinds.contains(k)) {
                kinds.push(k);
            }
        }
        if n == 0 || kinds.is_empty() || self.digs.now.len() >= MOST {
            return Vec::new();
        }
        let players = u32::from(self.scale.max(1));
        let n = usize::from(n) + (players as usize / 2).min(4);
        let level = foe_level_at(&self.zone.id, self.dusk);
        let mut up = Vec::new();
        for i in 0..n {
            let kind = kinds[i % kinds.len()];
            let def = enemy_def(kind);
            let info = SpawnInfo {
                level,
                summon_only: true,
                ..Default::default()
            };
            // (A little apart: to either side of whoever dug, never on top of them.)
            let places = spots(&self.zone, at, 14, def.size_v(), def.flies());
            let side = |p: &&V2| (p.x - at.x).abs() >= 40.0;
            let mut far: Vec<V2> = places.iter().filter(side).copied().collect();
            if far.is_empty() {
                far = places;
            }
            let pos = far[i % far.len()];
            if !room_for_one(&self.foes) {
                break;
            }
            let used = self.digs.used;
            let free = |k: &u32| !self.foes.contains_key(&EntityId(FIRST_ID + IDS - 1 - k));
            let Some(k) = (0..IDS).map(|i| (used + i) % IDS).find(free) else {
                break;
            };
            self.digs.used = k + 1;
            let id = EntityId(FIRST_ID + IDS - 1 - k);
            self.foe_add(id, kind, pos, info, self.foe_bounds());
            if let Some(f) = self.foes.get_mut(&id) {
                f.rescale(scaled_max_hp(
                    f.brain.base_max_hp(),
                    players,
                    &self.content.tuning.coop,
                ));
                f.activate(pos);
            }
            up.push(id);
        }
        up
    }

    pub(super) fn dig_tick(&mut self, dt: f32) {
        let mut over = Vec::new();
        for (i, d) in self.digs.now.iter_mut().enumerate() {
            d.t += dt;
            let up = |id: &EntityId| self.foes.get(id).is_some_and(|f| f.alive());
            if !d.guards.iter().any(up) {
                over.push((i, true));
            } else if d.t > PATIENCE {
                over.push((i, false));
            }
        }
        for (i, won) in over.into_iter().rev() {
            let d = self.digs.now.remove(i);
            if won {
                self.log(format!("[chart] the guards of {:x} are down", d.id));
                self.dig_open(d.id);
                continue;
            }
            self.log(format!("[chart] the guards of {:x} have gone", d.id));
            self.dig_say(Said::Gone { id: d.id });
            for id in d.guards {
                if let Some(f) = self.foes.get_mut(&id).filter(|f| f.alive()) {
                    f.despawn();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::scene::{fresh, heard, party, plays, stands};
    use super::*;

    fn dug(id: u32, cell: (i32, i32), guards: u8) -> GameEvent {
        GameEvent::HazardTriggered {
            id: Said::Dug { id, cell, guards }.word(),
        }
    }

    fn said(out: &[Out]) -> Vec<Said> {
        heard(out)
            .filter_map(|e| match e {
                GameEvent::HazardTriggered { id } => Said::read(id),
                _ => None,
            })
            .collect()
    }

    fn up(z: &ZoneSim) -> Vec<EntityId> {
        let all = z.foes.range(EntityId(FIRST_ID)..);
        all.filter(|(_, f)| f.alive()).map(|(id, _)| *id).collect()
    }

    const AT: (i32, i32) = (28, 20);

    #[test]
    fn a_dig_lies_open_once_its_guards_are_down() {
        let mut z = fresh("mossgate_walk", 0, 1_000, None);
        party(&mut z, 2);
        stands(&mut z, 1, cell_feet(AT.0, AT.1));
        z.hears(PlayerId(1), &dug(5, AT, 2));
        let out = plays(&mut z, 0.5);
        assert_eq!(said(&out), [Said::Guarded { id: 5 }]);
        assert_eq!(up(&z).len(), 2);
        for id in up(&z) {
            let f = &z.foes[&id];
            assert!(!f.brain.def.is_boss());
            assert!((f.feet().x - cell_feet(AT.0, 0).x).abs() < 320.0);
        }
        // A friend who was digging too, or the same one come back: no more guards, but word of those there are
        // (whoever hears nothing takes the cache to lie open).
        z.hears(PlayerId(2), &dug(5, AT, 2));
        assert_eq!(said(&plays(&mut z, 0.5)), [Said::Guarded { id: 5 }]);
        assert_eq!(up(&z).len(), 2);
        for id in up(&z) {
            z.strike_plain(PlayerId(1), id, 1_000_000, V2::new(0.0, -10.0));
        }
        assert_eq!(said(&plays(&mut z, 0.5)), [Said::Open { id: 5 }]);
        assert!(z.digs.now.is_empty());
        // A friend who was digging too finds it open, and no more guards.
        z.hears(PlayerId(1), &dug(5, AT, 2));
        assert_eq!(said(&plays(&mut z, 0.5)), [Said::Open { id: 5 }]);
        assert!(up(&z).is_empty());
    }

    #[test]
    fn without_guards_it_lies_open_at_once_and_more_come_for_a_party() {
        let mut z = fresh("mossgate_walk", 0, 1_000, None);
        party(&mut z, 6);
        z.hears(PlayerId(2), &dug(1, AT, 0));
        assert_eq!(said(&plays(&mut z, 0.1)), [Said::Open { id: 1 }]);
        plays(&mut z, 3.0);
        z.hears(PlayerId(2), &dug(2, AT, 2));
        plays(&mut z, 0.1);
        assert_eq!(up(&z).len(), 5);
        // A place without foes has none to send.
        let mut z = fresh("riggers_rest", 0, 1_000, None);
        party(&mut z, 1);
        z.hears(PlayerId(1), &dug(3, (19, 23), 6));
        assert_eq!(said(&plays(&mut z, 0.1)), [Said::Open { id: 3 }]);
    }

    #[test]
    fn whoever_runs_away_finds_the_ground_closed_again() {
        let mut z = fresh("mossgate_walk", 0, 1_000, None);
        party(&mut z, 1);
        z.hears(PlayerId(1), &dug(9, AT, 3));
        plays(&mut z, 1.0);
        z.digs.now[0].t = PATIENCE;
        let out = plays(&mut z, 0.5);
        assert_eq!(said(&out), [Said::Gone { id: 9 }]);
        assert!(z.digs.now.is_empty() && up(&z).is_empty());
    }

    #[test]
    fn nobody_floods_a_zone_with_guards() {
        let mut z = fresh("mossgate_walk", 0, 1_000, None);
        party(&mut z, 1);
        for id in 0..500 {
            z.hears(PlayerId(1), &dug(id, (4095, 4095), 255));
            z.hears(PlayerId(1), &dug(id + 1000, AT, 255));
        }
        plays(&mut z, 0.2);
        assert!(z.digs.now.len() <= MOST);
        assert!(up(&z).len() <= MOST * (usize::from(MAX_GUARDS) + 4));
    }
}
