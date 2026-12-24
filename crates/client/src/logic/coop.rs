//! Shared co-op combat rules, engine-free: enemy scaling with player count, the hit ledger that
//! makes authority migration lossless, kill numbering (no duplicated kills), the downed/revive
//! life cycle and the revive channel.
//!
//! See docs/ARCHITECTURE.md ("Shared combat") for the message flow these support.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use coop_protocol::{EntityId, PlayerId};

use super::inbound::Answers;
use super::math::V2;
use super::stats::WeaponClass;
use super::tuning::CoopTuning;

// ---------------------------------------------------------------------------------------------
// Scaling
// ---------------------------------------------------------------------------------------------

fn effective_players(players: u32, t: &CoopTuning) -> f32 {
    players.clamp(1, t.max_scaled_players.max(1)) as f32
}

/// Enemy max HP for `players` players in the world.
pub fn scaled_max_hp(base: i32, players: u32, t: &CoopTuning) -> i32 {
    let mul = 1.0 + t.hp_per_player * (effective_players(players, t) - 1.0);
    ((base as f32 * mul).round() as i32).max(1)
}

/// Enemy damage for `players` players in the world.
pub fn scaled_damage(base: i32, players: u32, t: &CoopTuning) -> i32 {
    let mul = 1.0 + t.damage_per_player * (effective_players(players, t) - 1.0);
    ((base as f32 * mul).round() as i32).max(1)
}

/// Keeps the HP *fraction* when max HP changes. Living enemies stay alive (≥ 1), dead stay dead.
pub fn rescale_hp(hp: i32, old_max: i32, new_max: i32) -> i32 {
    if hp <= 0 {
        return 0;
    }
    if old_max <= 0 {
        return new_max;
    }
    let v = (i64::from(hp) * i64::from(new_max) + i64::from(old_max) - 1) / i64::from(old_max);
    (v as i32).clamp(1, new_max.max(1))
}

// ---------------------------------------------------------------------------------------------
// Hits, acknowledgements and migration replay
// ---------------------------------------------------------------------------------------------

/// Identifies one hit: the attacker and their per-attacker sequence number.
pub type HitKey = (PlayerId, u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingHit {
    pub attacker: PlayerId,
    pub seq: u32,
    pub entity: EntityId,
    pub damage: i32,
    pub crit: bool,
    pub knockback: [f32; 2],
    /// Status the hit applies (`EntityHitStatus`), replayed with it.
    pub status: Option<HitStatus>,
    /// Local time it was sent/received.
    pub t: f64,
}

/// The status part of an `EntityHitStatus`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitStatus {
    pub status: u8,
    pub secs: f32,
    pub power: i32,
    pub stacks: u8,
}

/// Every non-authority client remembers each hit it has sent or seen until the authority
/// acknowledges it with `HitResolved`. Reliable messages from one sender arrive in order, and a
/// leaving authority's last messages arrive before the server's `AuthorityChanged`, so at the
/// moment a client becomes authority the ledger holds exactly the hits the old authority never
/// processed. The new authority replays those — nothing lost, nothing applied twice.
#[derive(Debug, Clone, Default)]
pub struct HitLedger {
    pending: BTreeMap<HitKey, PendingHit>,
    /// Hits this client has applied as authority (bounded; guards against double application).
    applied: HashSet<HitKey>,
    applied_order: VecDeque<HitKey>,
}

const APPLIED_MEMORY: usize = 4096;

impl HitLedger {
    pub fn record(&mut self, hit: PendingHit) {
        let key = (hit.attacker, hit.seq);
        if !self.applied.contains(&key) {
            self.pending.insert(key, hit);
        }
    }

    pub fn ack(&mut self, key: HitKey) {
        self.pending.remove(&key);
        self.remember_applied(key);
    }

    /// Forgets hits older than `ttl` (e.g. sent to an authority that ignored them long ago).
    pub fn expire(&mut self, now: f64, ttl: f64) {
        self.pending.retain(|_, h| now - h.t <= ttl);
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// On becoming authority: the unacknowledged hits, oldest first. Clears them.
    pub fn take_for_replay(&mut self) -> Vec<PendingHit> {
        let mut v: Vec<PendingHit> = std::mem::take(&mut self.pending).into_values().collect();
        v.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.seq.cmp(&b.seq)));
        v
    }

    /// Authority: returns false if this hit was already applied (never apply twice).
    pub fn begin_apply(&mut self, key: HitKey) -> bool {
        self.pending.remove(&key);
        if self.applied.contains(&key) {
            return false;
        }
        self.remember_applied(key);
        true
    }

    /// Authority: whether to settle a hit now, `now` seconds into the session: not one of before
    /// ([`Self::begin_apply`]), nor more of one player's than anybody lands (`answers`; `None`: our
    /// own). One that is refused is as if it had never come: not applied, not answered and not
    /// remembered, so whoever has the zone next may still settle it, and nobody twice.
    pub fn admit(&mut self, key: HitKey, answers: Option<&mut Answers>, now: f32) -> bool {
        answers.is_none_or(|a| a.to(key.0, now)) && self.begin_apply(key)
    }

    fn remember_applied(&mut self, key: HitKey) {
        if self.applied.insert(key) {
            self.applied_order.push_back(key);
            while self.applied_order.len() > APPLIED_MEMORY {
                if let Some(old) = self.applied_order.pop_front() {
                    self.applied.remove(&old);
                }
            }
        }
    }
}

/// Kill numbering per entity. The authority numbers each death of an entity (1, 2, ...); every
/// client records the numbers it has seen, so a kill is counted exactly once everywhere and a
/// new authority continues the sequence.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KillBook {
    last: HashMap<EntityId, u32>,
    pub total: u32,
}

impl KillBook {
    /// Authority: number for a new kill of `entity`.
    pub fn next(&mut self, entity: EntityId) -> u32 {
        let n = self.last.get(&entity).copied().unwrap_or(0) + 1;
        self.last.insert(entity, n);
        self.total += 1;
        n
    }

    /// Any client: records a kill reported by the authority. Returns false for a duplicate.
    pub fn observe(&mut self, entity: EntityId, kill_no: u32) -> bool {
        let last = self.last.entry(entity).or_insert(0);
        if kill_no <= *last {
            return false;
        }
        *last = kill_no;
        self.total += 1;
        true
    }

    pub fn kills_of(&self, entity: EntityId) -> u32 {
        self.last.get(&entity).copied().unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------------------------
// Downed / revive / respawn
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Life {
    Alive,
    /// Co-op only: on the ground, revivable for `remaining` seconds.
    Downed {
        remaining: f32,
    },
    /// Fully dead; respawns at the spawn point in `respawn_in` seconds.
    Dead {
        respawn_in: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeEvent {
    Downed,
    Died,
    Respawned,
    Revived,
}

/// The local player's life cycle. Each client runs its own (victim-authoritative).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vitals {
    pub life: Life,
    /// Boss fight running in the zone: a downed player is never written off by the bleed-out
    /// (only an ally can bring them back); when the fight ends they die and respawn as usual.
    pub hold_bleed: bool,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            life: Life::Alive,
            hold_bleed: false,
        }
    }
}

impl Vitals {
    pub fn is_alive(&self) -> bool {
        self.life == Life::Alive
    }

    pub fn is_downed(&self) -> bool {
        matches!(self.life, Life::Downed { .. })
    }

    /// HP reached zero. With teammates around you go down; alone you die.
    pub fn on_lethal(&mut self, allies_present: bool, t: &CoopTuning) -> Option<LifeEvent> {
        if !self.is_alive() {
            return None;
        }
        if allies_present {
            self.life = Life::Downed {
                remaining: t.bleed_out,
            };
            Some(LifeEvent::Downed)
        } else {
            self.life = Life::Dead {
                respawn_in: t.respawn_delay,
            };
            Some(LifeEvent::Died)
        }
    }

    pub fn tick(&mut self, dt: f32, allies_present: bool, t: &CoopTuning) -> Option<LifeEvent> {
        match &mut self.life {
            Life::Alive => None,
            Life::Downed { remaining } => {
                *remaining -= dt;
                if self.hold_bleed && allies_present {
                    *remaining = remaining.max(0.0);
                    return None;
                }
                // Bleeding out, or nobody left who could revive you.
                if *remaining <= 0.0 || !allies_present {
                    self.life = Life::Dead {
                        respawn_in: t.respawn_delay,
                    };
                    Some(LifeEvent::Died)
                } else {
                    None
                }
            }
            Life::Dead { respawn_in } => {
                *respawn_in -= dt;
                if *respawn_in <= 0.0 {
                    self.life = Life::Alive;
                    Some(LifeEvent::Respawned)
                } else {
                    None
                }
            }
        }
    }

    /// A teammate finished reviving us. Only a downed player can be revived.
    pub fn revive(&mut self) -> Option<LifeEvent> {
        if self.is_downed() {
            self.life = Life::Alive;
            Some(LifeEvent::Revived)
        } else {
            None
        }
    }
}

/// Where a turn in our player's life sends them: `Respawned`, they get up at their `checkpoint`,
/// also in another zone than `here`. (Not out of a Lantern Trial: that is in its antechamber, from
/// where they walk back in.) Revived by a teammate, they stay where they lay.
pub fn life_travels(
    ev: LifeEvent,
    checkpoint: Option<&(String, [f32; 2])>,
    here: &str,
) -> Option<(String, [f32; 2])> {
    (ev == LifeEvent::Respawned && !super::trials::is_trial(here))
        .then_some(checkpoint)?
        .filter(|(zone, _)| zone != here)
        .cloned()
}

/// HP a revive restores.
pub fn revive_hp(max_hp: i32, t: &CoopTuning) -> i32 {
    ((max_hp as f32 * t.revive_hp).round() as i32).clamp(1, max_hp.max(1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviveUpdate {
    Started(PlayerId),
    Cancelled(PlayerId),
    Completed(PlayerId),
}

/// The reviver's side: hold interact near a downed teammate for `revive_time`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ReviveChannel {
    pub target: Option<PlayerId>,
    pub progress: f32,
}

impl ReviveChannel {
    pub fn update(
        &mut self,
        dt: f32,
        holding: bool,
        candidate: Option<PlayerId>,
        revive_time: f32,
    ) -> Option<ReviveUpdate> {
        match (self.target, holding.then_some(candidate).flatten()) {
            (Some(cur), Some(c)) if cur == c => {
                self.progress += dt;
                if self.progress >= revive_time {
                    *self = Self::default();
                    return Some(ReviveUpdate::Completed(c));
                }
                None
            }
            (Some(cur), _) => {
                *self = Self::default();
                Some(ReviveUpdate::Cancelled(cur))
            }
            (None, Some(c)) => {
                self.target = Some(c);
                self.progress = 0.0;
                Some(ReviveUpdate::Started(c))
            }
            (None, None) => None,
        }
    }

    pub fn fraction(&self, revive_time: f32) -> f32 {
        (self.progress / revive_time.max(1e-3)).clamp(0.0, 1.0)
    }
}

/// The closest downed teammate within `radius` of `me`.
pub fn revive_candidate(
    me: V2,
    downed: impl IntoIterator<Item = (PlayerId, V2)>,
    radius: f32,
) -> Option<PlayerId> {
    downed
        .into_iter()
        .map(|(id, p)| (id, (p - me).length()))
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Whether any living enemy near the player should drive the combat music.
pub fn threat_nearby(me: V2, enemies: impl IntoIterator<Item = V2>, radius: f32) -> bool {
    enemies
        .into_iter()
        .any(|e| (e.x - me.x).abs() <= radius && (e.y - me.y).abs() <= radius * 0.6)
}

/// Weapon class id sent with `AttackStarted`: 0 = unarmed, else 1 + index in
/// [`WeaponClass::ALL`].
pub fn weapon_class(class: Option<WeaponClass>) -> u8 {
    class
        .and_then(|c| WeaponClass::ALL.iter().position(|x| *x == c))
        .map_or(0, |i| i as u8 + 1)
}

/// Inverse of [`weapon_class`].
pub fn weapon_from_id(id: u8) -> Option<WeaponClass> {
    WeaponClass::ALL
        .get(usize::from(id).checked_sub(1)?)
        .copied()
}

/// Every this many enemy snapshots (15 Hz) one is complete; the others carry only living
/// enemies (protocol v13: the relay merges snapshots by id). Dead enemies change nothing
/// puppets need between deaths (they count respawns down from the death they saw), and
/// dormant event / boss minions are the bulk of many zones' rosters.
pub const FULL_EVERY: u32 = 15;

/// Whether an enemy goes into snapshot number `send_no`.
pub fn in_snapshot(alive: bool, send_no: u32) -> bool {
    alive || send_no.is_multiple_of(FULL_EVERY)
}

/// A boss arena behind its sealed gate: which side of the gate is inside (where the boss
/// lives). Enemies inside it only see players inside (`Game::combat_enemies`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arena {
    pub gate_x: f32,
    /// -1: the arena is west of the gate, 1: east.
    pub side: f32,
}

impl Arena {
    pub fn new(gate_x: f32, boss_home_x: f32) -> Self {
        Self {
            gate_x,
            side: if boss_home_x < gate_x { -1.0 } else { 1.0 },
        }
    }

    /// On the arena's side of the gate (standing on the gate's own column counts as inside:
    /// the rock over a gate is part of the arena's wall).
    pub fn inside(&self, p: V2) -> bool {
        (p.x - self.gate_x) * self.side > -12.0
    }
}

#[cfg(test)]
mod tests {
    /// Every boss arena is shut while its gate is (nothing gets over it), with the boss on one
    /// side and the way in on the other.
    #[test]
    fn boss_gates_leave_no_gap() {
        use crate::logic::world::WorldDef;
        use crate::logic::zone::{GateTrigger, ObjKind, TILE};
        let mut arenas = 0;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
        let world = WorldDef::load_dir(std::path::Path::new(dir)).unwrap();
        for z in world.zones.values() {
            for g in &z.objects {
                if !matches!(g.kind, ObjKind::Gate(GateTrigger::Boss)) {
                    continue;
                }
                arenas += 1;
                let (x, y) = g.cell;
                let is_boss = |k: &str| {
                    crate::nodes::sheet_sprite::enemy_kind_id(k)
                        .is_some_and(|id| crate::logic::enemy_ai::enemy_def(id).is_boss())
                };
                let (_, boss) = z
                    .enemy_spawners()
                    .into_iter()
                    .find(|(e, _)| is_boss(&e.kind))
                    .expect("a boss behind the gate");
                let a = super::Arena::new(g.feet().x, boss.x);
                assert!(a.inside(boss) && !a.inside(z.spawn), "{}", z.id);
                // Every cell open to the boss with the gate's three cells shut.
                let cell = |p: V2| ((p.x / TILE) as i32, ((p.y - 1.0) / TILE) as i32);
                let mut open = vec![cell(boss)];
                let mut seen: std::collections::BTreeSet<_> = open.iter().copied().collect();
                while let Some((cx, cy)) = open.pop() {
                    for n in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
                        let gate = n.0 == x && (y - 2..=y).contains(&n.1);
                        if !gate && !z.solid(n.0, n.1) && seen.insert(n) {
                            open.push(n);
                        }
                    }
                }
                assert!(
                    !seen.contains(&cell(z.spawn)),
                    "{}: a way round the gate",
                    z.id
                );
            }
        }
        assert_eq!(arenas, 5);
    }

    #[test]
    fn dead_enemies_only_in_full_snapshots() {
        use super::{FULL_EVERY, in_snapshot};
        assert!(in_snapshot(true, 3));
        assert!(!in_snapshot(false, 3));
        assert!(in_snapshot(false, 0) && in_snapshot(false, FULL_EVERY * 4));
    }

    use super::*;

    fn t() -> CoopTuning {
        CoopTuning::default()
    }

    #[test]
    fn scaling_grows_with_players_and_caps() {
        let t = t();
        assert_eq!(scaled_max_hp(24, 1, &t), 24);
        assert_eq!(scaled_max_hp(24, 0, &t), 24, "0 players treated as 1");
        assert_eq!(scaled_max_hp(24, 2, &t), 38);
        assert_eq!(scaled_max_hp(24, 3, &t), 53);
        assert_eq!(
            scaled_max_hp(24, 100, &t),
            scaled_max_hp(24, t.max_scaled_players, &t)
        );
        assert_eq!(scaled_damage(4, 1, &t), 4);
        assert_eq!(scaled_damage(4, 2, &t), 5);
        assert_eq!(scaled_damage(4, 4, &t), 6);
        assert!(scaled_damage(1, 1, &t) >= 1);
    }

    #[test]
    fn rescale_keeps_fraction_and_life() {
        assert_eq!(rescale_hp(12, 24, 48), 24);
        assert_eq!(rescale_hp(24, 24, 38), 38);
        assert_eq!(rescale_hp(1, 53, 24), 1, "never kills");
        assert_eq!(rescale_hp(0, 24, 48), 0, "never revives");
        assert_eq!(rescale_hp(5, 0, 10), 10);
        // Round trip up and down lands close to where it started.
        let up = rescale_hp(17, 24, 38);
        assert!((rescale_hp(up, 38, 24) - 17).abs() <= 1);
    }

    fn hit(attacker: u32, seq: u32, t: f64) -> PendingHit {
        PendingHit {
            attacker: PlayerId(attacker),
            seq,
            entity: EntityId(1),
            damage: 5,
            crit: false,
            knockback: [0.0, 0.0],
            status: None,
            t,
        }
    }

    #[test]
    fn ledger_replays_only_unacked_hits_in_order() {
        let mut l = HitLedger::default();
        l.record(hit(2, 1, 1.0));
        l.record(hit(3, 1, 0.5));
        l.record(hit(2, 2, 1.5));
        l.ack((PlayerId(2), 1));
        let replay = l.take_for_replay();
        assert_eq!(
            replay
                .iter()
                .map(|h| (h.attacker.0, h.seq))
                .collect::<Vec<_>>(),
            vec![(3, 1), (2, 2)]
        );
        assert_eq!(l.pending_len(), 0);
    }

    #[test]
    fn ledger_never_applies_twice() {
        let mut l = HitLedger::default();
        assert!(l.begin_apply((PlayerId(2), 1)));
        assert!(!l.begin_apply((PlayerId(2), 1)));
        // A late duplicate of an acked hit isn't recorded for replay.
        l.ack((PlayerId(4), 9));
        l.record(hit(4, 9, 0.0));
        assert_eq!(l.pending_len(), 0);
        assert!(!l.begin_apply((PlayerId(4), 9)));
    }

    #[test]
    fn ledger_expires_stale_hits() {
        let mut l = HitLedger::default();
        l.record(hit(2, 1, 0.0));
        l.record(hit(2, 2, 9.0));
        l.expire(10.0, 4.0);
        assert_eq!(l.pending_len(), 1);
    }

    /// The full hand-over: authority A leaves while B and C have hits in flight.
    #[test]
    fn migration_handover_is_lossless_and_duplicate_free() {
        let (a, b, c) = (PlayerId(1), PlayerId(2), PlayerId(3));
        let e = EntityId(0);
        let mut hp = 30; // authority's enemy HP as seen by everyone via HitResolved
        let mut kills_b = KillBook::default();
        let mut ledger_b = HitLedger::default();

        // C's hit #1 reached A, was applied and acknowledged before A left.
        ledger_b.record(PendingHit {
            attacker: c,
            entity: e,
            damage: 10,
            ..hit(3, 1, 0.0)
        });
        hp -= 10;
        ledger_b.ack((c, 1));
        // B's own hit #1 and C's hit #2 were sent but A left before processing them.
        ledger_b.record(PendingHit {
            attacker: b,
            entity: e,
            damage: 10,
            ..hit(2, 1, 0.1)
        });
        ledger_b.record(PendingHit {
            attacker: c,
            entity: e,
            damage: 10,
            ..hit(3, 2, 0.2)
        });
        let _ = a;

        // B becomes authority and replays.
        let replay = ledger_b.take_for_replay();
        assert_eq!(replay.len(), 2);
        let mut killed = 0;
        for h in replay {
            assert!(ledger_b.begin_apply((h.attacker, h.seq)));
            if hp > 0 {
                hp -= h.damage;
                if hp <= 0 {
                    killed += 1;
                    let n = kills_b.next(h.entity);
                    assert_eq!(n, 1);
                }
            }
        }
        assert_eq!((hp, killed), (0, 1), "exactly one kill, none lost");
        // C's hit #2 arriving again (it can't over TCP, but be safe) is not re-applied.
        assert!(!ledger_b.begin_apply((c, 2)));
    }

    #[test]
    fn kill_book_counts_each_kill_once() {
        let mut auth = KillBook::default();
        let mut peer = KillBook::default();
        let e = EntityId(3);
        let n1 = auth.next(e);
        let n2 = auth.next(e);
        assert_eq!((n1, n2), (1, 2));
        assert!(peer.observe(e, 1));
        assert!(!peer.observe(e, 1), "duplicate");
        assert!(peer.observe(e, 2));
        assert_eq!(peer.total, 2);
        // A peer that becomes authority continues the numbering.
        assert_eq!(peer.next(e), 3);
    }

    #[test]
    fn solo_death_respawns_coop_death_downs() {
        let t = t();
        let mut v = Vitals::default();
        assert_eq!(v.on_lethal(false, &t), Some(LifeEvent::Died));
        assert_eq!(v.on_lethal(false, &t), None, "already dead");
        let mut ev = None;
        for _ in 0..(60.0 * (t.respawn_delay + 0.1)) as i32 {
            ev = ev.or(v.tick(1.0 / 60.0, false, &t));
        }
        assert_eq!(ev, Some(LifeEvent::Respawned));
        assert!(v.is_alive());

        assert_eq!(v.on_lethal(true, &t), Some(LifeEvent::Downed));
        assert!(v.is_downed());
        assert_eq!(v.tick(1.0, true, &t), None);
        assert_eq!(v.revive(), Some(LifeEvent::Revived));
        assert_eq!(v.revive(), None);
    }

    #[test]
    fn only_a_respawn_goes_to_the_checkpoint() {
        let t = t();
        let far = ("hub".to_owned(), [440.0, 400.0]);
        let go = |ev, here| life_travels(ev, Some(&far), here);
        // Down, and up again with a teammate's help: nowhere.
        let mut v = Vitals::default();
        let down = v.on_lethal(true, &t).unwrap();
        assert_eq!(go(down, "rootwound"), None);
        assert_eq!(go(v.revive().unwrap(), "rootwound"), None);
        // Bled out, and dead alone: to the checkpoint, once the wait is over.
        for allies in [true, false] {
            let mut v = Vitals::default();
            let mut evs = vec![v.on_lethal(allies, &t).unwrap()];
            for _ in 0..60 * 20 {
                evs.extend(v.tick(1.0 / 60.0, allies, &t));
            }
            let went: Vec<_> = evs.iter().filter_map(|e| go(*e, "rootwound")).collect();
            assert_eq!(went, std::slice::from_ref(&far), "{evs:?}");
        }
        // In the zone of the checkpoint they are there already; a trial has a place of its own.
        assert_eq!(go(LifeEvent::Respawned, "hub"), None);
        let trial = format!("{}lantern", crate::logic::trials::PREFIX);
        assert_eq!(go(LifeEvent::Respawned, &trial), None);
        assert_eq!(life_travels(LifeEvent::Respawned, None, "rootwound"), None);
    }

    #[test]
    fn bleeding_out_or_losing_allies_kills() {
        let t = t();
        let mut v = Vitals::default();
        v.on_lethal(true, &t);
        assert_eq!(v.tick(t.bleed_out + 0.1, true, &t), Some(LifeEvent::Died));
        assert_eq!(v.revive(), None, "too late");

        let mut v = Vitals::default();
        v.on_lethal(true, &t);
        assert_eq!(
            v.tick(0.1, false, &t),
            Some(LifeEvent::Died),
            "last ally left"
        );
    }

    #[test]
    fn boss_fight_holds_the_bleed_out_until_it_ends() {
        let t = t();
        let mut v = Vitals {
            hold_bleed: true,
            ..Vitals::default()
        };
        v.on_lethal(true, &t);
        assert_eq!(v.tick(t.bleed_out * 3.0, true, &t), None);
        assert!(v.is_downed(), "only an ally can bring them back");
        assert_eq!(v.revive(), Some(LifeEvent::Revived));
        v.on_lethal(true, &t);
        v.tick(t.bleed_out * 3.0, true, &t);
        // The fight ended (won or wiped): the held bleed-out runs out at once.
        v.hold_bleed = false;
        assert_eq!(v.tick(0.016, true, &t), Some(LifeEvent::Died));
        // Nobody left to revive: dies even during the fight.
        let mut v = Vitals {
            hold_bleed: true,
            ..Vitals::default()
        };
        v.on_lethal(true, &t);
        assert_eq!(v.tick(0.1, false, &t), Some(LifeEvent::Died));
    }

    #[test]
    fn revive_channel() {
        let p = PlayerId(5);
        let q = PlayerId(6);
        let mut ch = ReviveChannel::default();
        assert_eq!(ch.update(0.1, false, Some(p), 1.0), None);
        assert_eq!(
            ch.update(0.1, true, Some(p), 1.0),
            Some(ReviveUpdate::Started(p))
        );
        for _ in 0..5 {
            assert_eq!(ch.update(0.1, true, Some(p), 1.0), None);
        }
        assert!((ch.fraction(1.0) - 0.5).abs() < 1e-3);
        assert_eq!(
            ch.update(0.1, false, Some(p), 1.0),
            Some(ReviveUpdate::Cancelled(p))
        );
        assert_eq!(ch.progress, 0.0, "letting go resets");
        ch.update(0.1, true, Some(p), 1.0);
        assert_eq!(
            ch.update(0.1, true, Some(q), 1.0),
            Some(ReviveUpdate::Cancelled(p))
        );
        assert_eq!(
            ch.update(0.1, true, Some(q), 1.0),
            Some(ReviveUpdate::Started(q))
        );
        let mut done = None;
        for _ in 0..12 {
            done = done.or(ch.update(0.1, true, Some(q), 1.0));
        }
        assert_eq!(done, Some(ReviveUpdate::Completed(q)));
        assert_eq!(revive_hp(10, &t()), 4);
        assert_eq!(revive_hp(1, &t()), 1);
    }

    #[test]
    fn candidates_and_threats() {
        let me = V2::new(0.0, 0.0);
        let downed = [
            (PlayerId(1), V2::new(25.0, 0.0)),
            (PlayerId(2), V2::new(10.0, 0.0)),
            (PlayerId(3), V2::new(100.0, 0.0)),
        ];
        assert_eq!(revive_candidate(me, downed, 30.0), Some(PlayerId(2)));
        assert_eq!(revive_candidate(me, [], 30.0), None);
        assert!(threat_nearby(me, [V2::new(100.0, 20.0)], 150.0));
        assert!(!threat_nearby(me, [V2::new(400.0, 0.0)], 150.0));
        assert!(
            !threat_nearby(me, [V2::new(0.0, 200.0)], 150.0),
            "other floor"
        );
        assert_eq!(weapon_class(None), 0);
        for c in WeaponClass::ALL {
            assert_eq!(weapon_from_id(weapon_class(Some(c))), Some(c));
        }
        assert_eq!(weapon_from_id(0), None);
        assert_eq!(weapon_from_id(200), None);
    }

    /// B hits without end while C fights as fast as anybody can; then the authority goes. Nothing
    /// is settled twice, everything of C's once, and B has got only so many answers.
    #[test]
    fn a_stream_of_hits_is_not_answered_and_the_ledger_stays_right() {
        let (b, c) = (PlayerId(2), PlayerId(3));
        let (mut old, mut new) = (HitLedger::default(), HitLedger::default());
        let (mut old_answers, mut new_answers) = (Answers::hits(), Answers::hits());
        let mut settled: BTreeMap<HitKey, u32> = BTreeMap::new();
        let mut sent = [0, 0];
        let ms = 20_000;
        for t in 0..ms {
            let now = t as f32 / 1000.0;
            // (B five a millisecond; C forty foes every 0.1 s for half a second out of two.)
            let whirl = t % 100 == 0 && t % 2000 < 500;
            let hits = [(b, 5), (c, if whirl { 40 } else { 0 })];
            for (who, n) in hits {
                for _ in 0..n {
                    let seq = &mut sent[usize::from(who == c)];
                    *seq += 1;
                    let key = (who, *seq);
                    new.record(PendingHit {
                        attacker: who,
                        ..hit(who.0, *seq, f64::from(now))
                    });
                    // (The authority goes in the middle of a whirl, with hits on their way.)
                    if t < ms - 1900 && old.admit(key, Some(&mut old_answers), now) {
                        *settled.entry(key).or_default() += 1;
                        new.ack(key);
                    }
                }
            }
            // (Once a frame, as the game does.)
            if t % 16 == 0 {
                new.expire(f64::from(now), 4.0);
            }
        }
        let of = |s: &BTreeMap<HitKey, u32>, p| s.keys().filter(|k| k.0 == p).count();
        let secs = (ms / 1000) as usize;
        assert!(of(&settled, b) <= 2000 + 400 * secs);
        let end = ms as f32 / 1000.0;
        for h in new.take_for_replay() {
            let key = (h.attacker, h.seq);
            if new.admit(key, Some(&mut new_answers), end) {
                *settled.entry(key).or_default() += 1;
            }
        }
        assert!(of(&settled, b) <= 2 * 2000 + 400 * secs);
        assert_eq!(of(&settled, c), sent[1] as usize, "none of C's is lost");
        assert!(settled.values().all(|n| *n == 1), "and none counts twice");
        // Our own are never refused.
        let mine = (0..50_000).filter(|i| old.admit((PlayerId(1), *i), None, end));
        assert_eq!(mine.count(), 50_000);
    }
}
