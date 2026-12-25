//! Blows on foes, deaths, harm over time.

use std::collections::BTreeMap;

use super::people::place;
use super::{Out, ZoneSim};
use crate::enemy_ai::defs::mix;
use crate::enemy_ai::{Elite, HitResult, catalog, projectile_id};
use crate::foe::sway;
use crate::inbound::Answers;
use crate::limn::{STRUCK, brighter, limn_def};
use crate::math::V2;
use crate::status::{StatusKind, statuses};
use coop_protocol::{EntityId, GameEvent, Hit, HitStatus, Limn, PlayerId, Shooter};

/// Most damage of one hit: many times what anything has, and small enough for every sum.
const MAX_DAMAGE: i32 = 4_000_000;
/// The hardest push (px/s) and the strongest status, the longest one (s).
const MAX_PUSH: f32 = 2000.0;
const MAX_POWER: i32 = 100_000;
const MAX_STATUS_SECS: f32 = 30.0;
const MAX_STACKS: u8 = 15;
/// What relics may add to the blow that strikes a light out (percent).
const MAX_MORE: u8 = 150;

pub struct Hits {
    answers: Answers,
    /// How often each foe has fallen.
    kills: BTreeMap<EntityId, u32>,
    first_kill: u32,
    dice: u32,
    harm: Vec<(EntityId, Option<PlayerId>, i32)>,
    over: Vec<(EntityId, u8)>,
}

impl Hits {
    pub fn new(seed: u64, unix: u64) -> Self {
        Self {
            answers: Answers::hits(),
            kills: BTreeMap::new(),
            first_kill: 0,
            dice: mix(seed as u32 ^ mix((seed >> 32) as u32 ^ unix as u32)),
            harm: Vec::new(),
            over: Vec::new(),
        }
    }

    /// Whoever is in a zone that is made again in the middle counts kills on from before: from `unix`
    /// seconds on, no number comes twice.
    pub fn count_from(&mut self, unix: u64) {
        self.first_kill = unix as u32;
    }

    /// The next number nobody foresees.
    pub fn dice(&mut self) -> u32 {
        self.dice = self.dice.wrapping_add(0x9e37_79b9);
        mix(self.dice)
    }

    fn kill_no(&mut self, id: EntityId) -> u32 {
        let first = self.first_kill;
        let n = self.kills.entry(id).or_insert(first);
        *n = n.wrapping_add(1);
        *n
    }
}

/// Which of somebody's blows were settled already: the last ones by number, for they come in order, or
/// nearly (a blow may cause another one that is sent first).
#[derive(Debug, Clone, Default)]
pub struct Seen {
    high: u32,
    /// Bit `n` of all: `high - n` was settled.
    last: [u64; 8],
}

impl Seen {
    const SPAN: u32 = 512;

    /// Whether `seq` is new; it isn't any more then.
    fn take(&mut self, seq: u32) -> bool {
        if seq > self.high {
            let by = seq - self.high;
            self.shift(by);
            self.high = seq;
        }
        let back = self.high - seq;
        if back >= Self::SPAN {
            return false;
        }
        let (word, bit) = ((back / 64) as usize, 1u64 << (back % 64));
        let new = self.last[word] & bit == 0;
        self.last[word] |= bit;
        new
    }

    fn shift(&mut self, by: u32) {
        if by >= Self::SPAN {
            self.last = [0; 8];
            return;
        }
        let (words, bits) = ((by / 64) as usize, by % 64);
        for i in (0..self.last.len()).rev() {
            let at = |j: Option<usize>| j.map_or(0, |j| self.last[j]);
            let low = at(i.checked_sub(words));
            let under = at(i.checked_sub(words + 1));
            self.last[i] = low << bits | if bits > 0 { under >> (64 - bits) } else { 0 };
        }
    }
}

/// A blow as the zone settles it: a player's, or the harm of a status.
struct Blow {
    /// `None`: whoever put the status there is not known any more.
    by: Option<PlayerId>,
    /// 0: harm of a status.
    seq: u32,
    entity: EntityId,
    damage: i32,
    crit: bool,
    knock: V2,
    hold: f32,
    /// Where they stand who shot, and what the shot counts towards a stagger (percent).
    shooter: Option<(V2, u8)>,
    status: Option<HitStatus>,
    limn: Option<Limn>,
    strikes: bool,
}

impl Blow {
    /// With everything in it that can be, whatever was sent.
    fn of(by: PlayerId, h: &Hit) -> Self {
        let push = |v: f32| v.clamp(-MAX_PUSH, MAX_PUSH);
        let knock = place(h.knockback).map_or(V2::ZERO, |k| V2::new(push(k.x), push(k.y)));
        let shot = |s: Shooter| Some((place(s.from)?, s.stagger_pct.min(100)));
        let secs = |t: f32| if t > 0.0 { t.min(MAX_STATUS_SECS) } else { 0.0 };
        Self {
            by: Some(by),
            seq: h.seq,
            entity: h.entity,
            damage: h.damage.clamp(0, MAX_DAMAGE),
            crit: h.crit,
            knock,
            hold: f32::from(h.hold_ms) / 1000.0,
            shooter: h.shooter.and_then(shot),
            status: h.status.map(|s| HitStatus {
                status: s.status,
                secs: secs(s.secs),
                power: s.power.clamp(0, MAX_POWER),
                stacks: s.stacks.clamp(1, MAX_STACKS),
            }),
            limn: h.limn.map(|l| Limn {
                secs: secs(l.secs),
                more: l.more.min(MAX_MORE),
            }),
            strikes: h.strikes,
        }
    }

    fn who(&self) -> String {
        self.by.map_or_else(|| "?".to_owned(), |p| p.0.to_string())
    }
}

fn status_name(num: u8) -> String {
    let d = statuses().status_by_num(num);
    d.map_or_else(|| format!("status{num}"), |d| d.id.clone())
}

impl ZoneSim {
    /// A player struck a foe. Settled once for each of their numbers.
    pub(super) fn hit_heard(&mut self, by: PlayerId, h: &Hit) {
        let now = self.time as f32;
        let Some(p) = self.people.get_mut(&by) else {
            return;
        };
        // (One that is refused is as if it had never come: nobody remembers it.)
        if h.seq == 0 || !self.hits.answers.to(by, now) || !p.blows.take(h.seq) {
            return;
        }
        self.strike(Blow::of(by, h));
    }

    /// A blow of nobody's making but `by`'s, through the path of every blow (developer tools).
    pub(super) fn strike_plain(&mut self, by: PlayerId, entity: EntityId, damage: i32, knock: V2) {
        self.strike(Blow {
            by: Some(by),
            seq: 0,
            entity,
            damage: damage.clamp(0, MAX_DAMAGE),
            crit: false,
            knock,
            hold: 0.0,
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
        });
    }

    fn strike(&mut self, b: Blow) {
        let id = b.entity;
        let Some(f) = self.foes.get_mut(&id) else {
            return;
        };
        let light = f.statuses.get(StatusKind::Limned).map(|s| s.power);
        let struck = light.filter(|_| b.strikes);
        let damage = struck.map_or(b.damage, |more| brighter(b.damage, more).min(MAX_DAMAGE));
        let (result, damage) = f.struck(damage, b.knock, b.shooter);
        let events = std::mem::take(&mut f.brain.events);
        let (hp, max_hp, feet) = (f.brain.hp, f.brain.max_hp, f.feet());
        let applied = result != HitResult::Ignored;
        let killed = result == HitResult::Killed;
        if applied {
            f.hold.add(b.hold);
        }
        let (kind, key, xp) = (f.brain.def.id, f.brain.def.key.as_str(), f.brain.def.xp);
        let kill_no = if killed { self.hits.kill_no(id) } else { 0 };
        // (Harm nobody knows the maker of shows in the next snapshot.)
        if let Some(by) = b.by.filter(|_| applied || b.seq > 0) {
            let ev = GameEvent::HitResolved {
                attacker: by,
                seq: b.seq,
                entity: id,
                applied,
                damage,
                crit: b.crit,
                knockback: b.knock.arr(),
                hp,
                max_hp,
                killed,
                kill_no,
            };
            self.out.push(if b.seq > 0 {
                Out::Answer(by, ev)
            } else {
                Out::Event(ev)
            });
        }
        if !applied {
            return;
        }
        // Hits can trigger boss moments (stagger, next phase).
        self.foe_events(id, events);
        self.log(format!(
            "[combat] hit e={} by=#{}:{} dmg={damage} hp={hp}/{max_hp} auth=zone",
            id.0,
            b.who(),
            b.seq
        ));
        if struck.is_some() && matches!(result, HitResult::Damaged | HitResult::Killed) {
            self.light_out(id, &b);
        }
        if !killed {
            if result == HitResult::Damaged {
                self.light_on(&b);
            }
            self.status_on(&b);
            return;
        }
        self.log(format!(
            "[combat] kill e={} n={kill_no} by=#{} max={max_hp} k={key} auth=zone",
            id.0,
            b.who()
        ));
        let seed = self.hits.dice();
        self.say(GameEvent::EntityDied {
            entity: id,
            pos: feet.arr(),
            xp,
            seed,
            kind,
        });
        self.foe_fell(id);
    }

    /// The light on a foe is struck out, and it takes no new one for a moment.
    fn light_out(&mut self, id: EntityId, b: &Blow) {
        let Some(f) = self.foes.get_mut(&id) else {
            return;
        };
        f.statuses.remove(StatusKind::Limned);
        f.unlit = limn_def().again_secs;
        let pos = f.center().arr();
        self.log(format!(
            "[magic] light of e={} struck out by #{}",
            id.0,
            b.who()
        ));
        self.say(GameEvent::FocusLit {
            seq: 0,
            pos,
            entity: Some(id),
            how: STRUCK,
        });
    }

    /// The mark a focus's hit leaves.
    fn light_on(&mut self, b: &Blow) {
        let (Some(l), Some(f)) = (b.limn, self.foes.get_mut(&b.entity)) else {
            return;
        };
        let Some(d) = statuses().status_by_kind(StatusKind::Limned) else {
            return;
        };
        let power = d.magnitude + i32::from(l.more);
        if f.unlit <= 0.0 && f.statuses.apply(d, l.secs, power, false) {
            self.log(format!("[effect] e={} +limned by #{}", b.entity.0, b.who()));
        }
    }

    /// The status a blow brings.
    fn status_on(&mut self, b: &Blow) {
        let (Some(st), Some(f)) = (b.status, self.foes.get_mut(&b.entity)) else {
            return;
        };
        // (A light is only ever lit by the mark, never sent as a status.)
        let Some(d) = statuses().status_by_num(st.status) else {
            return;
        };
        if d.kind == StatusKind::Limned || !f.alive() {
            return;
        }
        let boss = f.is_boss();
        // Its harm is whoever's who makes it as strong as it is.
        if let Some(by) = b.by.filter(|_| f.statuses.outdone(d.num, st.power)) {
            f.owners.retain(|(n, _)| *n != d.num);
            f.owners.push((d.num, by));
        }
        let mut fresh = false;
        for _ in 0..st.stacks {
            fresh |= f.statuses.apply(d, st.secs, st.power, boss);
        }
        if d.kind == StatusKind::Stagger && !boss {
            f.hold.add(st.secs);
        }
        self.log(format!(
            "[effect] e={} +{} by #{}{}",
            b.entity.0,
            d.id,
            b.who(),
            if fresh { "" } else { " (refresh)" }
        ));
    }

    /// A foe fell.
    fn foe_fell(&mut self, id: EntityId) {
        self.urgent = true;
        self.event_kill(id);
        let Some(f) = self.foes.get(&id) else {
            return;
        };
        let (volatile, boss, at) = (f.brain.elite == Elite::Volatile, f.is_boss(), f.center());
        // Volatile elites, and every foe under the Sounding's Volatile Deep.
        if volatile || self.room.volatile && !boss {
            let fuse = catalog().elite.blast_delay;
            self.fire(id, projectile_id("blast"), at, V2::ZERO, fuse);
        }
        if boss {
            self.minions_away();
        }
    }

    /// Statuses run on, and what they do to whoever has them.
    pub(super) fn hits_tick(&mut self, dt: f32) {
        let mut harm = std::mem::take(&mut self.hits.harm);
        let mut over = std::mem::take(&mut self.hits.over);
        for (id, f) in &mut self.foes {
            f.unlit = (f.unlit - dt).max(0.0);
            if f.statuses.is_empty() {
                continue;
            }
            if !f.alive() {
                f.statuses.clear();
                f.owners.clear();
                continue;
            }
            let (first, owners) = (harm.len(), &f.owners);
            let t = f.statuses.tick_each(dt, |num, dot| {
                let by = owners.iter().find(|(n, _)| *n == num).map(|(_, p)| *p);
                // (All of one player's in one blow.)
                match harm[first..].iter_mut().find(|(_, p, _)| *p == by) {
                    Some(h) => h.2 = h.2.saturating_add(dot),
                    None => harm.push((*id, by, dot)),
                }
            });
            for num in t.expired {
                f.owners.retain(|(n, _)| *n != num);
                over.push((*id, num));
            }
        }
        for (id, num) in over.drain(..) {
            self.log(format!("[effect] e={} -{}", id.0, status_name(num)));
        }
        for (entity, by, dot) in harm.drain(..).filter(|(.., dot)| *dot > 0) {
            self.log(format!("[effect] dot e={} dmg={dot}", entity.0));
            self.strike(Blow {
                by,
                seq: 0,
                entity,
                damage: dot.min(MAX_DAMAGE),
                crit: false,
                knock: V2::ZERO,
                hold: 0.0,
                shooter: None,
                status: None,
                limn: None,
                strikes: false,
            });
        }
        self.hits.harm = harm;
        self.hits.over = over;
    }
}

impl super::Foe {
    /// A blow lands: what came of it, and what it was worth (less behind a guard).
    fn struck(&mut self, damage: i32, knock: V2, shooter: Option<(V2, u8)>) -> (HitResult, i32) {
        let feet = self.feet();
        let b = &mut self.brain;
        // On its way to a far shooter: arrows don't push it back.
        let steady = b.roused() && shooter.is_some_and(|(p, _)| b.far_from(feet, p));
        let (result, worth) = match shooter {
            Some((from, pct)) => {
                b.blow_pct = pct;
                let worth = b.worth(b.shot_damage(damage, feet, from), knock);
                (b.take_shot(damage, knock, feet, from), worth)
            }
            None => {
                // (What a splicer's line or a mini-boss's shell takes off it, as it stands now.)
                let worth = b.worth(damage, knock);
                (b.take_hit_from(damage, knock), worth)
            }
        };
        if matches!(
            result,
            HitResult::Damaged | HitResult::Killed | HitResult::Shielded
        ) {
            let k = sway(&self.brain, steady);
            self.pushed(knock * k);
        }
        (result, worth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blow_counts_once_whatever_order_they_come_in() {
        let mut s = Seen::default();
        assert!(s.take(1) && !s.take(1));
        assert!(s.take(3) && s.take(2) && !s.take(3) && !s.take(2));
        // Far ahead (a new session of theirs), and back into what is remembered.
        assert!(s.take(700) && s.take(699) && s.take(189));
        assert!(!s.take(188), "too long ago to know");
        assert!(!s.take(189) && !s.take(700));
        assert!(s.take(764) && !s.take(700) && !s.take(699) && s.take(701));
        assert!(s.take(u32::MAX) && !s.take(u32::MAX) && !s.take(764));
        assert!(s.take(u32::MAX - 511) && !s.take(u32::MAX - 512));
    }
}
