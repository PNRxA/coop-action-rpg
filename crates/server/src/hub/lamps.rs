//! Lamps of one's own (docs/OWN_LAMPS.md): who keeps which is in the world's record (`Core::lamps`); the rules are
//! `coop_sim::lamps::book`. A world that isn't kept has none.

use std::sync::Arc;

use coop_protocol::{Lamp, LampAct, LampNo, PlayerId, PublicId, ServerMsg};
use coop_sim::lamps::book::{Seen, Who};
use tracing::info;

use super::{Hub, Keeping, Member, World, frame};
use crate::store::{self, core::Core};

const DAY: u64 = 86_400;

/// How long ago `who` was here last, as the world remembers it.
fn seen(core: &Core, who: PublicId, now: u64) -> Option<Seen> {
    let (first, last) = match (core.players.get(&who), core.left.get(&who)) {
        (Some(p), _) => (p.first_seen, p.last_seen),
        (_, Some(l)) => (l.first_seen, l.last_seen),
        _ => return None,
    };
    Some(Seen {
        days_ago: (now.saturating_sub(last) / DAY) as u32,
        looked_in: last.saturating_sub(first) < DAY,
    })
}

impl World {
    /// The lamps of `zone`, for somebody who comes in.
    pub(super) fn lamps_in(&self, zone: &str) -> Vec<Lamp> {
        let Keeping::Kept(k) = &self.keeping else {
            return Vec::new();
        };
        let now = store::now();
        k.core.lamps.lamps_in(zone, |who| {
            let here = self.members.values().any(|m| m.who.player == who);
            let s = seen(&k.core, who, now)?;
            let days_ago = if here { 0 } else { s.days_ago };
            Some(Seen { days_ago, ..s })
        })
    }
}

impl Hub {
    /// Somebody asks for something at a post of their zone.
    pub(super) fn lamp(
        &self,
        world: &mut World,
        code: &str,
        from: PlayerId,
        post: u8,
        mut act: LampAct,
    ) {
        let Some(m) = world.members.get_mut(&from) else {
            return;
        };
        if !m.may_ask() {
            return;
        }
        let (zone, me, name) = (m.zone.clone(), m.who.player, m.info.name.clone());
        let online: Vec<PublicId> = world.members.values().map(|m| m.who.player).collect();
        // (One is asked face to face.)
        let here: Vec<PublicId> = world.in_zone(&zone).map(|(_, m)| m.who.player).collect();
        match &mut act {
            LampAct::Light { with, .. } => with.retain(|w| here.contains(w)),
            LampAct::Ask(who) if !here.contains(who) => return,
            _ => {}
        }
        let quiet = matches!(act, LampAct::Bring { .. });
        let done = match world.kept() {
            None => Err(LampNo::Nobody),
            Some(k) => {
                let now = store::now();
                let who = Who {
                    id: me,
                    name: &name,
                    founder: !me.is_none() && k.core.founder == me,
                };
                // (Checked on a copy of the zone's lamps alone: a refusal costs the record nothing.)
                let mut book = k.core.lamps.only(&zone);
                let when = (now / DAY) as u32;
                let seen = |p: PublicId| {
                    let s = seen(&k.core, p, now)?;
                    let days_ago = if online.contains(&p) { 0 } else { s.days_ago };
                    Some(Seen { days_ago, ..s })
                };
                let done = book.act((&zone, post), who, act.clone(), when, seen);
                done.map(|()| {
                    let lamp = book.lamp(&zone, post).cloned();
                    Arc::make_mut(&mut k.core).lamps.set(&zone, book);
                    lamp
                })
            }
        };
        match done {
            Ok(lamp) => {
                info!(
                    world = code,
                    zone,
                    post,
                    player = from.0,
                    burns = lamp.is_some(),
                    "lamp"
                );
                world.keep_core(self.store(), code, Vec::new());
                let by = from;
                if let Some(b) = frame(&ServerMsg::LampNow { post, lamp, by }) {
                    for (_, m) in world.in_zone(&zone) {
                        m.outbox.push_reliable(b.clone());
                    }
                }
            }
            Err(_) if quiet => {}
            Err(why) => {
                if let Some(m) = world.members.get(&from)
                    && let Some(b) = frame(&ServerMsg::LampNo { post, why })
                {
                    m.outbox.push_reliable(b);
                }
            }
        }
    }

    pub(super) fn my_lamps(world: &mut World, from: PlayerId) {
        if !world.members.get_mut(&from).is_some_and(Member::may_ask) {
            return;
        }
        let me = world.members[&from].who.player;
        let lamps = match world.kept() {
            Some(k) if !me.is_none() => k.core.lamps.lines_of(me),
            _ => Vec::new(),
        };
        if let Some(b) = frame(&ServerMsg::MyLamps { lamps }) {
            world.members[&from].outbox.push_reliable(b);
        }
    }
}
