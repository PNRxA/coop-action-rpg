//! Shared co-op combat rules, engine-free: the downed/revive life cycle and the revive channel. (What a
//! zone needs of them, scaling and kill numbers, is in `coop_sim::coop`; our own hits on their way are in
//! `own_hits`.)
//!
//! See docs/ARCHITECTURE.md ("Shared combat") for the message flow these support.

use coop_protocol::PlayerId;

pub use coop_sim::coop::*;

use super::math::V2;
use super::tuning::CoopTuning;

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
    let room = super::trials::is_trial(here)
        || coop_sim::giant::is_landing(here)
        || coop_sim::haul::is_road(here);
    (ev == LifeEvent::Respawned && !room)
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

/// The downed teammate to speak of, and whether `me` is close enough to revive them: one within
/// `radius`, else one a few steps further.
pub fn revive_near(
    me: V2,
    downed: impl IntoIterator<Item = (PlayerId, V2)>,
    radius: f32,
) -> Option<(PlayerId, bool)> {
    let all: Vec<(PlayerId, V2)> = downed.into_iter().collect();
    let within = |r: f32| revive_candidate(me, all.iter().copied(), r);
    within(radius)
        .map(|id| (id, true))
        .or_else(|| within(radius * 3.5).map(|id| (id, false)))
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

    #[test]
    fn a_step_too_far_to_revive_is_said() {
        let me = V2::new(100.0, 50.0);
        let at = |dx: f32| (PlayerId(7), V2::new(100.0 + dx, 50.0));
        assert_eq!(revive_near(me, [at(20.0)], 30.0), Some((PlayerId(7), true)));
        assert_eq!(
            revive_near(me, [at(35.0)], 30.0),
            Some((PlayerId(7), false))
        );
        assert_eq!(revive_near(me, [at(200.0)], 30.0), None);
        // Whom one can revive comes before anybody else.
        let other = (PlayerId(8), V2::new(60.0, 50.0));
        assert_eq!(
            revive_near(me, [other, at(25.0)], 30.0),
            Some((PlayerId(7), true))
        );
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
}
