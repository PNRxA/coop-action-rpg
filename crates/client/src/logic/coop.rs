//! Shared co-op combat rules, engine-free: the hit ledger that makes authority migration lossless,
//! the downed/revive life cycle and the revive channel. (What a zone needs of them, scaling and kill
//! numbers, is in `coop_sim::coop`.)
//!
//! See docs/ARCHITECTURE.md ("Shared combat") for the message flow these support.

use std::collections::{BTreeMap, HashSet, VecDeque};

use coop_protocol::{EntityId, PlayerId};

pub use coop_sim::coop::*;

use super::inbound::Answers;
use super::math::V2;
use super::tuning::CoopTuning;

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

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> CoopTuning {
        CoopTuning::default()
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
