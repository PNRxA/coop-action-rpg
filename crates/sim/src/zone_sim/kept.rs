//! How the zone stands, for snapshots and for later; and taking it up from there.

use super::dev::{is_dev, room_for_one};
use super::foes::SpawnInfo;
use super::people::place;
use super::{Foe, Kept, ZoneSim};
use crate::balance::zone_level;
use crate::coop::{in_snapshot, scaled_max_hp};
use crate::dusk::may_stray;
use crate::enemy_ai::defs::mix;
use crate::enemy_ai::{Elite, catalog};
use crate::math::V2;
use crate::minis::starts_over;
use crate::status::StatusSet;
use crate::world_events::is_pool;
use coop_protocol::{EntityId, EntityState};

/// The longest a timer of a foe that was put down can be (s).
const LONG: f32 = 1e5;

impl Foe {
    fn state(&self, id: EntityId) -> EntityState {
        let (status_secs, status_power) = self.statuses.wire();
        let b = &self.brain;
        EntityState {
            id,
            kind: b.def.id,
            pos: self.body.feet.arr(),
            vel: self.body.vel.arr(),
            facing: b.facing,
            hp: b.hp,
            anim: b.anim(self.body.vel.x),
            max_hp: b.max_hp,
            ai: b.wire(),
            elite: b.elite as u8,
            shield: b.shield,
            status: self.statuses.mask(),
            status_secs,
            status_power,
            aggro: b.aggro,
        }
    }

    /// Its life, its mind and what ails it are as `s` says; not where it stands.
    fn take(&mut self, s: &EntityState) {
        self.set_elite(Elite::from_u8(s.elite));
        let b = &mut self.brain;
        b.shield = s.shield;
        if s.max_hp > 0 {
            b.max_hp = s.max_hp;
        }
        b.facing = if s.facing < 0 { -1 } else { 1 };
        b.aggro = s.aggro && s.hp > 0;
        if s.hp > 0 {
            b.hp = s.hp.min(b.max_hp);
            b.restore(&s.ai);
        } else {
            b.mark_dead();
            // (A regular one has no countdown of its own, whatever is written there.)
            if s.ai.t >= 0.0 && b.respawn_secs().is_finite() {
                b.set_respawn_in(s.ai.t);
            }
            b.set_rested(&s.ai);
        }
        let dot = (b.max_hp / 60).max(1);
        let (secs, power) = (&s.status_secs, &s.status_power);
        self.statuses = StatusSet::from_wire(s.status, secs, power, 1.0, dot);
        self.owners.clear();
        self.seen = b.alive();
        self.rolled = true;
    }
}

/// `s` without what no foe can be; `None`: it is nowhere.
fn sane(s: &EntityState) -> Option<EntityState> {
    let mut s = *s;
    place(s.pos).and(place(s.vel))?;
    for t in [&mut s.ai.t, &mut s.ai.cd] {
        if t.is_nan() || t.abs() > LONG {
            *t = 0.0;
        }
    }
    let all = |p: &[f32; 2]| p.iter().all(|x| x.is_finite());
    if !all(&s.ai.aim) {
        s.ai.aim = s.pos;
    }
    s.ai.spot = s.ai.spot.filter(all);
    Some(s)
}

impl ZoneSim {
    /// Its foes as they are now. Without `all` only the living.
    pub fn states(&self, all: bool) -> Vec<EntityState> {
        let n = u32::from(!all);
        let foes = self.foes.iter().filter(|(_, f)| in_snapshot(f.alive(), n));
        foes.map(|(id, f)| f.state(*id)).collect()
    }

    /// The zone, to be put down and taken up again.
    pub fn kept(&self) -> Kept {
        let mut props = self.props.clone();
        props.extend(self.lamp_props());
        Kept {
            entities: self.states(true),
            props,
            seed: self.seed_from_here(),
            event: self.event(),
            giant: self.giant(),
            haul: self.haul(),
        }
    }

    /// Whoever takes the zone up counts its rests from none again: the seed stands for them.
    fn seed_from_here(&self) -> u64 {
        if self.rests == 0 {
            return self.seed;
        }
        let half = |n: u32| u64::from(mix(n ^ mix(self.rests)));
        (half((self.seed >> 32) as u32) << 32 | half(self.seed as u32)).max(1)
    }

    /// The foe of the state `s`, if it is one of the zone's: made anew if another kind stood there. `None`:
    /// the level has changed since, or nobody was that.
    fn foe_of(&mut self, s: &EntityState) -> Option<&mut Foe> {
        if is_dev(s.id) {
            if s.hp <= 0 || catalog().kind(s.kind).is_none() || !room_for_one(&self.foes) {
                return None;
            }
            let info = SpawnInfo {
                level: zone_level(&self.zone.id),
                summon_only: true,
                ..Default::default()
            };
            let bounds = self.foe_bounds();
            self.foe_add(s.id, s.kind, V2::from_arr(s.pos), info, bounds);
        } else if self.foes.get(&s.id)?.brain.def.id != s.kind {
            let def = catalog().kind(s.kind)?;
            let ordinary = self.ordinary(s.id).is_some_and(|k| k == s.kind);
            let may = ordinary || def.is_rare() || may_stray(def) || self.afterlit_of(s.id, s.kind);
            if !may || !self.recast(s.id, s.kind) {
                return None;
            }
        }
        self.foes.get_mut(&s.id)
    }

    /// Everybody had left the zone `empty_secs` ago, when it was like this. The dead stay dead (a countdown
    /// from `--respawn`, a boss's rematch or the room's rules kept running meanwhile), except those a
    /// rest called back: nobody was here to see them. The living are back at their homes.
    pub(super) fn remember(&mut self, kept: &Kept, empty_secs: f32) {
        if kept.entities.is_empty() {
            // (A rest made it anew: only its props are what they were.)
            return;
        }
        let empty = empty_secs.max(0.0);
        let empty = if empty.is_finite() { empty } else { LONG };
        let (mut dead, mut back) = (0, 0);
        let mut over = Vec::new();
        for s in kept.entities.iter().filter_map(sane) {
            let coop = self.content.tuning.coop.clone();
            let Some(f) = self.foe_of(&s) else {
                continue;
            };
            f.take(&s);
            f.body.vel = V2::from_arr(s.vel);
            f.statuses.outlast(empty);
            // A fight nobody was here for is over: mini-bosses sleep again, rare foes are calm.
            if f.alive() && starts_over(f.brain.def) {
                f.brain
                    .start_over(scaled_max_hp(f.brain.base_max_hp(), 1, &coop));
                f.statuses.clear();
                f.stand_at(f.brain.home);
            }
            let mut left = None;
            // An event's creature has no home: what it was built with is any spawner's place, a ledge
            // nobody can climb perhaps. It is where it was left.
            if is_pool(s.id) && f.alive() {
                f.stand_at(V2::from_arr(s.pos));
                left = Some(f.feet());
            }
            let b = &mut f.brain;
            if b.rest_pending() {
                b.return_now();
                back += 1;
            } else if !b.alive() {
                // (Infinite: stays so.)
                b.set_respawn_in((b.respawn_in() - empty).max(0.0));
                // (Dormant minions and event creatures aren't fallen.)
                dead += usize::from(!b.summon_only);
            } else if b.left_alone(empty) {
                f.stand_at(f.brain.home);
                over.push(s.id);
            }
            if let Some(p) = left {
                self.log(format!(
                    "[zone] event creature e={} where it was left: ({:.0},{:.0})",
                    s.id.0, p.x, p.y
                ));
            }
        }
        for id in &over {
            let line = format!("[boss] the fight nobody was left in is over: e={}", id.0);
            self.log(line);
        }
        if !over.is_empty() {
            self.minions_away();
        }
        // Their health may be that of foes for a party that left all at once: they are scaled anew for who
        // comes in.
        self.scale = 0;
        self.log(format!(
            "[zone] memory: {} enemies, {dead} still down, {back} back from a rest (empty {empty:.0}s)",
            kept.entities.len()
        ));
    }

    /// The zone goes on in the middle, as it was a moment ago.
    pub(super) fn resume(&mut self, kept: &Kept, scale: u8) {
        for s in kept.entities.iter().filter_map(sane) {
            let Some(f) = self.foe_of(&s) else {
                continue;
            };
            f.take(&s);
            f.body.feet = V2::from_arr(s.pos);
            f.body.vel = V2::from_arr(s.vel);
            let under = V2::new(0.0, 1.0);
            if let Some(f) = self.foes.get_mut(&s.id) {
                f.body.on_floor = f.body.test_move(&self.terrain, f.body.feet, under);
            }
        }
        self.scale = scale.max(1);
        self.hits.count_from(self.clock.unix);
        let up = self.foes.values().filter(|f| f.alive()).count();
        self.log(format!(
            "[zone] goes on: {} enemies, {up} up, scaled for {}",
            kept.entities.len(),
            self.scale
        ));
    }
}
