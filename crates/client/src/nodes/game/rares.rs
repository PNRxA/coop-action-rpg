//! Rare foes and test mini-bosses in a play session (docs/MINIBOSSES.md; the rules in
//! `logic/minis.rs`).
//!
//! The zone's authority decides, once when it starts the zone afresh and once per rest, whether a rare
//! foe stands in for one of the ordinary ones. The decision is nothing but the kind of that spawner's
//! foe, which travels in every snapshot (`EntityState::kind`): the others, late joiners, the next
//! authority and the zone's memory have it from there ([`Game::rare_adopt`]). A rest changes the kind
//! while the foe still lies dead, so whoever is the authority when it comes back brings back the same.

use coop_protocol::{EntityId, EntityState};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::balance::balance;
use crate::logic::dusk;
use crate::logic::enemy_ai::{EnemyDef, catalog, enemy_def, kind_id};
use crate::logic::math::V2;
use crate::logic::minis::{self, Spot};
use crate::logic::zone::ZoneDef;

/// Below this level a zone has rare foes only for characters past the opening quests, which count
/// kills there.
const CALM_BELOW: u16 = 5;

impl Game {
    /// Seed of this zone's rare roll: from the number the zone's elites are rolled from (shared, and
    /// kept with the zone), and another one after every rest.
    pub(super) fn rare_seed(s: &mut Session) -> u32 {
        let zone = Self::enc_zone_elite_seed(s);
        minis::rare_seed(zone, &s.zone.zone_id, s.enc.rests)
    }

    /// Whether this zone can have a rare foe at all now.
    fn rare_zone(&self, s: &Session) -> bool {
        let id = &s.zone.zone_id;
        let story = !coop_protocol::is_run_zone(id) && !crate::logic::lodging::is_lodge(id);
        let quests = &self.character.quests;
        let opening = !quests.started
            || crate::logic::quests::quests()
                .quests
                .iter()
                .any(|(k, q)| q.onboarding && quests.is_active(k));
        story && (balance().zone_level(id) >= CALM_BELOW || !opening || self.opts.rare.is_some())
    }

    /// The zone's spawners as the roll sees them; `back`: which of them come back now.
    fn rare_spots(&self, s: &Session, back: impl Fn(&EnemyNodeRef) -> bool) -> Vec<Spot> {
        let open = if self.rare_zone(s) {
            minis::may_stand_in(s.zone.zone())
        } else {
            Vec::new()
        };
        s.enemies
            .iter()
            .filter_map(|(id, e)| {
                Some(Spot {
                    id: id.0,
                    kind: e.bind().kind(),
                    ordinary: self.ordinary(s, *id)?.0,
                    open: open.contains(&id.0),
                    back: back(&e.bind()),
                })
            })
            .collect()
    }

    /// What the zone puts at spawner `id` (kind, where it stands); `None`: not a spawner's id.
    fn ordinary(
        &self,
        s: &Session,
        id: EntityId,
    ) -> Option<(u16, crate::logic::zone::EnemySpawn, V2)> {
        let (spawn, home) = s
            .zone
            .zone()
            .enemy_spawners()
            .into_iter()
            .nth(id.0 as usize)?;
        let kind = match &self.opts.enemies {
            Some(k) if !spawn.summon => k.as_str(),
            _ => spawn.kind.as_str(),
        };
        Some((kind_id(kind)?, spawn, home))
    }

    /// The real roll (none for test bots that didn't ask for one, nor with `--rare=off`).
    fn rare_dice(&self, s: &mut Session, open: &[u32]) -> Option<(u32, &'static EnemyDef)> {
        let off = match self.opts.rare.as_deref() {
            Some(asked) => asked == "off",
            None => self.opts.bot,
        };
        if off {
            return None;
        }
        minis::rare_roll(Self::rare_seed(s), open, s.zone.zone().biome.id())
    }

    /// Authority: the zone starts afresh.
    pub(super) fn rare_afresh(&mut self, s: &mut Session) {
        let spots = self.rare_spots(s, |_| true);
        let forced = self.opts.rare.as_deref().and_then(|k| catalog().by_name(k));
        let seed = Self::rare_seed(s);
        let changes = minis::recast(
            &spots,
            |open| match forced {
                Some(k) if k.is_rare() => open.first().map(|at| (*at, k)),
                _ => self.rare_dice(s, open),
            },
            |p| dusk::stray(dusk::now(), seed, p.id, p.ordinary),
        );
        self.rare_apply(s, changes);
    }

    /// Authority: a rest has called the zone's fallen back (none has returned yet).
    pub(super) fn rare_rested(&mut self, s: &mut Session) {
        let spots = self.rare_spots(s, |e| e.brain().rest_pending());
        let seed = Self::rare_seed(s);
        let stray = |p: &Spot| dusk::stray(dusk::now(), seed, p.id, p.ordinary);
        let changes = minis::recast(&spots, |open| self.rare_dice(s, open), stray);
        godot_print!(
            "[rare] rest {} in {}: {} change(s)",
            s.enc.rests,
            s.zone.zone_id,
            changes.len()
        );
        self.rare_apply(s, changes);
    }

    fn rare_apply(&mut self, s: &mut Session, changes: Vec<(u32, u16)>) {
        for (id, kind) in changes {
            let id = EntityId(id);
            let dead = s.enemies.get(&id).is_some_and(|e| !e.bind().alive());
            if !self.rare_recast(s, id, kind) {
                continue;
            }
            if dead && let Some(e) = s.enemies.get_mut(&id) {
                let mut e = e.bind_mut();
                e.despawn();
                e.rest();
            }
            if enemy_def(kind).is_rare() {
                godot_print!("[rare] {} stands in at e={}", enemy_def(kind).key, id.0);
            } else if self.ordinary(s, id).is_some_and(|(k, ..)| k != kind) {
                godot_print!("[dusk] a stray {} at e={}", enemy_def(kind).key, id.0);
            } else {
                godot_print!("[rare] e={} is a {} again", id.0, enemy_def(kind).key);
            }
        }
    }

    /// Builds spawner `id`'s foe anew as `kind`, whole and in its place.
    fn rare_recast(&mut self, s: &mut Session, id: EntityId, kind: u16) -> bool {
        let Some((_, spawn, home)) = self.ordinary(s, id) else {
            return false;
        };
        let Some(mut root) = s.zone.root.clone() else {
            return false;
        };
        let level = dusk::foe_level(&s.zone.zone_id);
        let e =
            super::travel::spawner_enemy(s.zone.zone(), &mut root, level, id, kind, &spawn, home);
        if let Some(mut old) = s.enemies.insert(id, e) {
            old.queue_free();
        }
        true
    }

    /// Every foe of the zone is built anew, whole and in its place, as strong as the world is now
    /// (docs/DUSK.md). Nobody has told us of any of them, as in a fresh zone.
    pub(super) fn rare_all_anew(&mut self, s: &mut Session) {
        let zone = s.zone.zone().clone();
        for i in 0..zone.enemy_spawners().len() {
            let id = EntityId(i as u32);
            if let Some((kind, ..)) = self.ordinary(s, id) {
                self.rare_recast(s, id, kind);
            }
        }
        let Some(mut root) = s.zone.root.clone() else {
            return;
        };
        if let Some(mut old) = s.enemies.remove(&EntityId(minis::MINI_ID)) {
            old.queue_free();
        }
        self.mini_place(s, &zone, &mut root);
        // World events have a pool of their own; one under way keeps its foes.
        let pool: Vec<EntityId> = s
            .enemies
            .keys()
            .copied()
            .filter(|id| super::coop_event::is_pool_id(*id))
            .collect();
        if pool.iter().all(|id| !s.enemies[id].bind().alive()) {
            for id in pool {
                if let Some(mut old) = s.enemies.remove(&id) {
                    old.queue_free();
                }
            }
            if let Some((mut old, _)) = s.coop.wev.beacon.take() {
                old.queue_free();
            }
            self.wev_build_pool(s, &mut root);
        }
    }

    /// The zone's mini-boss, asleep in its place (docs/MINIBOSSES.md).
    pub(super) fn mini_place(&mut self, s: &mut Session, zone: &ZoneDef, root: &mut Gd<Node2D>) {
        let forced = self.mini_forced(zone);
        if let Some((kind, home)) = forced.as_ref().or(zone.miniboss.as_ref())
            && let Some(kind_id) = kind_id(kind)
        {
            let mut e = crate::nodes::enemy::EnemyNode::new_alloc();
            root.add_child(&e);
            let eid = EntityId(minis::MINI_ID);
            let info = crate::nodes::enemy::SpawnInfo {
                level: dusk::foe_level(&zone.id),
                ..Default::default()
            };
            e.bind_mut().setup(eid, kind_id, *home, info);
            e.bind_mut().set_bounds(16.0, zone.pixel_size().x - 16.0);
            s.enemies.insert(eid, e);
        }
    }

    /// A snapshot of a spawner's foe of another kind than ours: ours is built anew. Called for every
    /// state, before it is applied.
    pub(super) fn rare_adopt(&mut self, s: &mut Session, st: &EntityState) {
        self.rare_adopt_kind(s, st.id, st.kind);
    }

    /// Spawner `id`'s foe is a `kind`: if ours is another, it is built anew, alive and at home (true).
    fn rare_adopt_kind(&mut self, s: &mut Session, id: EntityId, kind: u16) -> bool {
        let same = s.enemies.get(&id).is_none_or(|e| e.bind().kind() == kind);
        if same {
            return false;
        }
        let Some(def) = catalog().kind(kind) else {
            return false;
        };
        let ordinary = self.ordinary(s, id).is_some_and(|(k, ..)| k == kind);
        let anew =
            (ordinary || def.is_rare() || dusk::may_stray(def)) && self.rare_recast(s, id, kind);
        if anew {
            godot_print!("[rare] e={} is a {} (seen)", id.0, def.key);
        }
        anew
    }

    /// The authority says that `id` fell and what it was. Snapshots only come from foes near us, so ours
    /// may still be what stood there before a rest: it becomes what fell, lying dead, before anyone is
    /// paid for it.
    pub(super) fn rare_fell(&mut self, s: &mut Session, id: EntityId, kind: u16) {
        if self.rare_adopt_kind(s, id, kind)
            && let Some(e) = s.enemies.get_mut(&id)
        {
            let mut e = e.bind_mut();
            e.known = true;
            e.despawn();
        }
    }

    /// Developer tools: a rare foe (`None`: one of the biome's) stands in for the nearest foe that
    /// lets one, here and now. Its name, or why not.
    pub(super) fn rare_here(
        &mut self,
        s: &mut Session,
        kind: Option<&str>,
    ) -> Result<String, String> {
        let biome = s.zone.zone().biome.id();
        let turn = s.rng.next_u32() as usize;
        let own: Vec<&'static EnemyDef> = catalog()
            .kinds
            .iter()
            .filter(|k| match kind {
                Some(want) => k.key == want && k.is_rare(),
                None => k.ai.rare.as_ref().is_some_and(|r| r.biome == biome),
            })
            .collect();
        let Some(def) = own.get(turn % own.len().max(1)) else {
            return Err("rare: no such rare foe".to_owned());
        };
        let me = s.player.bind().feet();
        let open = minis::may_stand_in(s.zone.zone());
        let near = s
            .enemies
            .iter()
            .filter(|(id, _)| open.contains(&id.0))
            .min_by(|a, b| {
                let d =
                    |e: &Gd<crate::nodes::enemy::EnemyNode>| (e.bind().brain().home - me).length();
                d(a.1).total_cmp(&d(b.1))
            })
            .map(|(id, _)| *id)
            .ok_or("rare: no foe here that one could stand in for")?;
        // (One in a zone: another one goes.)
        let spots = self.rare_spots(s, |_| false);
        let others = spots
            .iter()
            .filter(|p| p.kind != p.ordinary && p.id != near.0);
        let mut changes: Vec<(u32, u16)> = others.map(|p| (p.id, p.ordinary)).collect();
        changes.push((near.0, def.id));
        let ids: Vec<EntityId> = changes.iter().map(|(id, _)| EntityId(*id)).collect();
        for (id, kind) in changes {
            self.rare_recast(s, EntityId(id), kind);
        }
        for id in ids {
            self.enc_on_respawn(s, id);
        }
        s.entity_sends = 0;
        Ok(def.name.clone())
    }

    /// `--mini=<key>`: that mini-boss sleeps on the first good floor near where one enters.
    pub(super) fn mini_forced(&self, zone: &ZoneDef) -> Option<(String, V2)> {
        let key = self.opts.mini.clone()?;
        let calm = zone.start || coop_protocol::is_run_zone(&zone.id);
        if calm || !catalog().by_name(&key).is_some_and(EnemyDef::is_mini) {
            return None;
        }
        let home = minis::place_near(zone, zone.spawn)?;
        Some((key, home))
    }
}

type EnemyNodeRef<'a> = godot::obj::GdRef<'a, crate::nodes::enemy::EnemyNode>;
