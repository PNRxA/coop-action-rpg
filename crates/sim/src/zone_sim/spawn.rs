//! What stands in the zone to begin with, and what comes back: its foes, elites, mini-bosses and rare
//! ones; and foes' life by the number of players.

use super::foes::SpawnInfo;
use super::{Foe, ZoneSim};
use crate::balance::zone_level;
use crate::coop::{kind_max_hp, scaled_max_hp};
use crate::dusk::{DARKEST, foe_level_at, stray};
use crate::enemy_ai::defs::{elite_roll, online_elite_seed};
use crate::enemy_ai::{Archetype, Elite, EnemyDef, Rules, catalog, champion, enemy_def, kind_id};
use crate::math::V2;
use crate::minis::{MINI_ID, Spot, place_near, rare_roll, rare_seed, recast};
use crate::world_events::is_pool;
use crate::zone::{GateTrigger, ObjKind, room_cleared};
use coop_protocol::{EntityId, GameEvent, is_run_zone};

/// Below this level a zone has rare foes only for players past the opening quests, which count kills
/// there.
const CALM_BELOW: u16 = 5;

impl ZoneSim {
    /// The zone's own foes, its mini-boss asleep in its place.
    pub(super) fn spawn_all(&mut self) {
        for i in 0..self.ground.spawners.len() {
            let id = EntityId(i as u32);
            match self.ordinary(id) {
                Some(kind) => {
                    self.recast(id, kind);
                }
                None => {
                    let kind = &self.ground.spawners[i].0.kind;
                    let line = format!(
                        "[zone] {}: unknown enemy kind `{kind}`; skipped",
                        self.zone.id
                    );
                    self.log(line);
                }
            }
        }
        self.mini_place();
    }

    /// The kind the zone puts at spawner `id`. `None`: not a spawner's id.
    pub(super) fn ordinary(&self, id: EntityId) -> Option<u16> {
        let (spawn, _) = self.ground.spawners.get(id.0 as usize)?;
        // Test hook: every (non-minion) spawner spawns that kind.
        let kind = match &self.hooks.enemies {
            Some(k) if !spawn.summon => k,
            _ => &spawn.kind,
        };
        kind_id(kind)
    }

    /// Builds spawner `id`'s foe anew as `kind`, whole and in its place.
    pub(super) fn recast(&mut self, id: EntityId, kind: u16) -> bool {
        let Some((spawn, home)) = self.ground.spawners.get(id.0 as usize) else {
            return false;
        };
        let level = foe_level_at(&self.zone.id, self.dusk);
        let (info, home) = (SpawnInfo::of(&self.zone, spawn, kind, *home, level), *home);
        self.foe_add(id, kind, home, info, self.foe_bounds());
        true
    }

    /// The zone's mini-boss (docs/MINIBOSSES.md), or the one asked for by the test hook on the first good
    /// floor near where one enters.
    fn mini_place(&mut self) {
        let calm = self.zone.start || is_run_zone(&self.zone.id);
        let forced = self.hooks.mini.as_deref().filter(|_| !calm);
        let forced = forced
            .and_then(|k| catalog().by_name(k))
            .filter(|d| d.is_mini())
            .and_then(|d| Some((d.id, place_near(&self.zone, self.zone.spawn)?)));
        let own = || {
            let (kind, home) = self.zone.miniboss.as_ref()?;
            Some((kind_id(kind)?, *home))
        };
        let Some((kind, home)) = forced.or_else(own) else {
            return;
        };
        let info = SpawnInfo {
            level: foe_level_at(&self.zone.id, self.dusk),
            ..Default::default()
        };
        self.foe_add(EntityId(MINI_ID), kind, home, info, self.foe_bounds());
    }

    /// One that was built anew while people are here: its health is for as many as they are.
    pub(super) fn foe_for_party(&mut self, id: EntityId) {
        let n = u32::from(self.scale.max(1));
        if let Some(f) = self.foes.get_mut(&id) {
            let base = f.brain.base_max_hp();
            f.rescale(kind_max_hp(f.brain.def, base, n, &self.content.tuning.coop));
        }
    }

    // ---- Elites ---------------------------------------------------------------------------------

    /// The number elites are rolled from. A trial and a Sounding dive are the same for everyone who plays
    /// them (records, the featured trial, the week's rooms): none of their own.
    fn elite_seed(&self) -> u32 {
        if is_run_zone(&self.zone.id) || self.hooks.elite_seed == Some(0) {
            return 0;
        }
        online_elite_seed(self.seed)
    }

    /// A room's gate counts on whoever has its home there. All of them have to fall, also for somebody alone: an
    /// elite stands among them only where the zone's file says so.
    fn a_gate_waits_for(&self, home: V2) -> bool {
        self.zone.objects.iter().any(|o| match o.kind {
            ObjKind::Gate(GateTrigger::Room(n) | GateTrigger::RoomLatch(n)) => {
                room_cleared(o.feet(), n, &[(home, false)])
            }
            _ => false,
        })
    }

    /// A (re)spawned enemy: rolls its elite modifier and scales it.
    pub(super) fn foe_renewed(&mut self, id: EntityId) {
        let players = u32::from(self.scale.max(1));
        let (seed, zone) = (self.elite_seed(), self.zone.seed);
        let all = self.hooks.all_elite;
        let trial = self.room.respawn.is_some() || is_run_zone(&self.zone.id);
        let trial = trial && !crate::sounding::is_room(&self.zone.id);
        // (The first zone of the story rolls none; a trial goes by its own level.)
        let calm = !trial && !catalog().elite.rolls_at(zone_level(&self.zone.id));
        // The Sounding's Elite Tide: every third spawner is an elite.
        let tide = self.room.elite_third && id.0.is_multiple_of(3);
        let dusk = if self.darkens() { self.dusk } else { 0 };
        let waited_for = (self.foes.get(&id)).is_some_and(|f| self.a_gate_waits_for(f.brain.home));
        let Some(f) = self.foes.get_mut(&id) else {
            return;
        };
        f.rolled = true;
        if f.is_boss() || !f.alive() {
            return;
        }
        let b = &f.brain;
        // (`forced` on a summoned one: the developer tools' `spawn ... elite`. Mini-bosses and rare foes
        // are none, whatever the dice say.)
        let own_kind = matches!(
            b.def.archetype,
            Archetype::Champion | Archetype::Rare | Archetype::Part
        );
        let none = b.summon_only || (calm || waited_for) && !all;
        let elite = if own_kind || none && !b.forced_elite {
            Elite::None
        } else {
            let roll = elite_roll(seed, zone, id.0, b.lives);
            let forced = b.forced_elite || all || tide;
            catalog().elite.roll(roll, players, forced, dusk)
        };
        f.set_elite(elite);
        let max = scaled_max_hp(f.brain.base_max_hp(), players, &self.content.tuning.coop);
        f.rescale(max);
        if elite.is_elite() {
            let key = f.brain.def.key.as_str();
            let line = format!(
                "[enemies] elite e={} {} {key} hp={max}",
                id.0,
                elite.label()
            );
            self.log(line);
        }
    }

    /// Rolls every foe nobody knows anything about yet: in a fresh zone that is all of them.
    pub(super) fn roll_new(&mut self, novice: bool) {
        // (Those of a zone taken up again are what they are.)
        if self.foes.values().all(|f| !f.rolled) {
            self.rare_afresh(novice);
        }
        let new = self.foes.iter().filter(|(_, f)| !f.rolled);
        let new: Vec<EntityId> = new.map(|(id, _)| *id).collect();
        let mut n = 0;
        for id in new {
            self.foe_renewed(id);
            // (Sleeping minions, event creatures and the zone's mini-boss have nothing to roll.)
            let own = |f: &Foe| !f.brain.summon_only && !champion::is(&f.brain);
            n += usize::from(self.foes.get(&id).is_some_and(own));
        }
        let elites = self.foes.iter().filter(|(_, f)| f.brain.elite.is_elite());
        let list: Vec<String> = elites
            .map(|(id, f)| format!("{}:{}", id.0, f.brain.elite.label()))
            .collect();
        self.log(format!(
            "[enemies] elites in {}: [{}] seed={:08x} (we run it, {n} rolled)",
            self.zone.id,
            list.join(" "),
            self.elite_seed()
        ));
    }

    // ---- Rare foes, strays ----------------------------------------------------------------------

    /// Whether this zone can have a rare foe at all now.
    fn rare_zone(&self, novice: bool) -> bool {
        self.darkens()
            && (zone_level(&self.zone.id) >= CALM_BELOW || !novice || self.hooks.rare.is_some())
    }

    /// The zone's spawners as the roll sees them; `back`: which of them come back now.
    fn rare_spots(&self, novice: bool, back: impl Fn(&Foe) -> bool) -> Vec<Spot> {
        let rare = self.rare_zone(novice);
        let spot = |(id, f): (&EntityId, &Foe)| {
            Some(Spot {
                id: id.0,
                kind: f.brain.def.id,
                ordinary: self.ordinary(*id)?,
                open: rare && self.ground.open.contains(&id.0),
                back: back(f),
            })
        };
        self.foes.iter().filter_map(spot).collect()
    }

    fn rare_dice(&self, seed: u32, open: &[u32]) -> Option<(u32, &'static EnemyDef)> {
        let off = match self.hooks.rare.as_deref() {
            Some(asked) => asked == "off",
            None => self.hooks.no_rares,
        };
        if off {
            return None;
        }
        rare_roll(seed, open, self.zone.biome.id())
    }

    fn rare_seed(&self) -> u32 {
        rare_seed(self.elite_seed(), &self.zone.id, self.rests)
    }

    /// The zone starts afresh: one of its foes may be a rare one.
    fn rare_afresh(&mut self, novice: bool) {
        let spots = self.rare_spots(novice, |_| true);
        let forced = self.hooks.rare.as_deref();
        let forced = forced.and_then(|k| catalog().by_name(k));
        let (seed, dusk) = (self.rare_seed(), self.dusk);
        let changes = recast(
            &spots,
            |open| match forced {
                Some(k) if k.is_rare() => open.first().map(|at| (*at, k)),
                _ => self.rare_dice(seed, open),
            },
            |p| stray(dusk, seed, p.id, p.ordinary),
        );
        self.rare_apply(changes);
    }

    /// A rest has called the zone's fallen back (none has returned yet).
    pub(super) fn rare_rested(&mut self) {
        let novice = self.people.values().any(|p| p.visitor.novice);
        let spots = self.rare_spots(novice, |f| f.brain.rest_pending());
        let (seed, dusk) = (self.rare_seed(), self.dusk);
        let changes = recast(
            &spots,
            |open| self.rare_dice(seed, open),
            |p| stray(dusk, seed, p.id, p.ordinary),
        );
        self.log(format!(
            "[rare] rest {} in {}: {} change(s)",
            self.rests,
            self.zone.id,
            changes.len()
        ));
        self.rare_apply(changes);
    }

    fn rare_apply(&mut self, changes: Vec<(u32, u16)>) {
        for (id, kind) in changes {
            let id = EntityId(id);
            let dead = self.foes.get(&id).is_some_and(|f| !f.alive());
            if !self.recast(id, kind) {
                continue;
            }
            if dead && let Some(f) = self.foes.get_mut(&id) {
                f.despawn();
                f.brain.rest();
            }
            let def = enemy_def(kind);
            self.log(if def.is_rare() {
                format!("[rare] {} stands in at e={}", def.key, id.0)
            } else if self.ordinary(id).is_some_and(|k| k != kind) {
                format!("[dusk] a stray {} at e={}", def.key, id.0)
            } else {
                format!("[rare] e={} is a {} again", id.0, def.key)
            });
        }
    }

    /// Developer tools: a rare foe (`None`: one of the biome's) stands in for the foe nearest to `at` that
    /// lets one, here and now. Its name, or why not.
    pub(super) fn rare_here(&mut self, at: V2, kind: Option<&str>) -> Result<String, String> {
        let biome = self.zone.biome.id();
        let own: Vec<&'static EnemyDef> = catalog()
            .kinds
            .iter()
            .filter(|k| match kind {
                Some(want) => k.key == want && k.is_rare(),
                None => k.ai.rare.as_ref().is_some_and(|r| r.biome == biome),
            })
            .collect();
        let turn = self.hits.dice() as usize % own.len().max(1);
        let Some(def) = own.get(turn).copied() else {
            return Err("rare: no such rare foe".to_owned());
        };
        let open = self.foes.iter();
        let open = open.filter(|(id, _)| self.ground.open.contains(&id.0));
        let near = open
            .map(|(id, f)| (*id, (f.brain.home - at).length()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or("rare: no foe here that one could stand in for")?
            .0;
        // (One in a zone: another one goes.)
        let spots = self.rare_spots(false, |_| false);
        let others = spots
            .iter()
            .filter(|p| p.kind != p.ordinary && p.id != near.0);
        let mut changes: Vec<(u32, u16)> = others.map(|p| (p.id, p.ordinary)).collect();
        changes.push((near.0, def.id));
        for (id, kind) in changes {
            self.recast(EntityId(id), kind);
            self.foe_renewed(EntityId(id));
        }
        self.urgent = true;
        Ok(def.name.clone())
    }

    // ---- The world changes ----------------------------------------------------------------------

    /// The world is as dark as `step` now: every foe is made anew, as strong as that makes it.
    pub fn set_dusk(&mut self, step: u8) {
        let step = step.min(DARKEST);
        if self.dusk == step {
            return;
        }
        self.dusk = step;
        self.log(format!("[dusk] step {step} now"));
        self.dark = Default::default();
        if !self.darkens() {
            return;
        }
        self.rules = Rules::of_zone(&self.zone.id, step, None, self.hooks.respawn);
        // (Most are built anew below; those of an event under way fight on by the new rules, with the health
        // they have until the next scaling.)
        for f in self.foes.values_mut() {
            f.brain.rules = self.rules;
        }
        self.shots.clear();
        self.giant_darker();
        self.foes.remove(&EntityId(MINI_ID));
        self.spawn_all();
        // World events have a pool of their own; one under way keeps its foes.
        let mut pool = self.foes.iter().filter(|(id, _)| is_pool(**id));
        if pool.all(|(_, f)| !f.alive()) {
            let goes_on = self.event();
            self.event_new(goes_on.as_ref());
        }
        self.scale = 0;
        let novice = self.people.values().any(|p| p.visitor.novice);
        // (As in a fresh zone, even if an event's foes are known.)
        if self.foes.values().any(|f| f.rolled) {
            self.rare_afresh(novice);
        }
        self.roll_new(novice);
        self.urgent = true;
    }

    /// Foes' life follows the number of players; each keeps its share of it.
    pub(super) fn scale_tick(&mut self) {
        let n = self.people.len().min(255) as u8;
        // (Along the Dead Mile a party meets more of them.)
        let n = if self.haul.is_some() {
            crate::haul::grown(n)
        } else {
            n
        };
        if n == 0 || n == self.scale {
            return;
        }
        if self.giant.is_some() {
            // (The giant grows by itself; its ravels are more, not stronger.)
            self.scale = 1;
            return;
        }
        let old = std::mem::replace(&mut self.scale, n);
        for f in self.foes.values_mut() {
            let base = f.brain.base_max_hp();
            let max = kind_max_hp(f.brain.def, base, n.into(), &self.content.tuning.coop);
            f.rescale(max);
        }
        self.say(GameEvent::EnemyScale { players: n });
        self.log(format!(
            "[combat] enemies scaled for {n} players (was {old})"
        ));
    }
}
