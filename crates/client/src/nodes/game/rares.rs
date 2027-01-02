//! Rare foes, strays and test mini-bosses in a play session (docs/MINIBOSSES.md; the rules in
//! `logic/minis.rs`).
//!
//! The zone decides which foe stands in for an ordinary one, once when it starts afresh and once per rest.
//! The decision is nothing but the kind of that spawner's foe, which travels in every snapshot
//! (`EntityState::kind`): everybody has it from there ([`Game::rare_adopt`]).

use coop_protocol::{EntityId, EntityState};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::dusk;
use crate::logic::enemy_ai::{EnemyDef, catalog, kind_id};
use crate::logic::math::V2;
use crate::logic::minis;
use crate::logic::zone::ZoneDef;

impl Game {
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
    /// (docs/DUSK.md), until the zone says more of them.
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
        let own = self.ordinary(s, id).and_then(|(k, ..)| catalog().kind(k));
        let may = own.is_some_and(|k| k.id == kind || def.remembers.as_ref() == Some(&k.key))
            || def.is_rare()
            || dusk::may_stray(def);
        let anew = may && self.rare_recast(s, id, kind);
        if anew && s.online() {
            godot_print!("[rare] e={} is a {} (seen)", id.0, def.key);
        }
        anew
    }

    /// The zone says that `id` fell and what it was. Snapshots only come from foes near us, so ours
    /// may still be what stood there before a rest: it becomes what fell, lying dead, before anyone is
    /// paid for it.
    pub(super) fn rare_fell(&mut self, s: &mut Session, id: EntityId, kind: u16) {
        if self.rare_adopt_kind(s, id, kind)
            && let Some(e) = s.enemies.get_mut(&id)
        {
            e.bind_mut().fell_unseen();
        }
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
