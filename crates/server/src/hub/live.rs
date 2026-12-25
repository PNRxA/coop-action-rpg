//! Between the hub and the zones that run ([`crate::zones`]): what a zone is made from, and how what it says
//! reaches the players. Every function here takes the hub's lock once.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use coop_protocol::{EntityState, PlayerId, PlayerState, ServerMsg, Visitor, ZoneWelcome};
use tokio_tungstenite::tungstenite::Bytes;
use tracing::warn;

use super::{Member, World, Worlds, Zone, frame, with};
use crate::interest;
use crate::outbox::{Cause, Sender};
use crate::zones::{Live, News, Stands, To};

/// What the state a zone has in the hub is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Origin {
    /// Nobody has ever been there.
    #[default]
    New,
    /// Everybody left it so, this many seconds ago.
    Left(f32),
    /// It runs.
    Going,
}

/// Somebody who is in a zone that is made.
pub(crate) struct Here {
    pub id: PlayerId,
    pub visitor: Visitor,
    pub state: Option<PlayerState>,
    /// They wait for their welcome.
    pub visit: Option<u64>,
}

/// What a zone is made from.
pub(crate) struct Begin {
    pub stands: Stands,
    pub origin: Origin,
    pub dusk: u8,
    pub people: Vec<Here>,
}

/// Somebody on their way into a zone: they hear nothing of it before its welcome.
pub(super) struct Arriving {
    /// The number of this visit.
    pub visit: u64,
    /// What others in the zone have said since.
    pub held: Vec<(Sender, Bytes)>,
}

/// As much is held for somebody on their way (a zone is made within milliseconds).
const MAX_HELD: usize = 1024;

impl Arriving {
    pub fn hold(&mut self, sender: Sender, b: Bytes) {
        if self.held.len() < MAX_HELD {
            self.held.push((sender, b));
        }
    }
}

impl Zone {
    fn runs_as(&self, live: &Arc<Live>, turn_of: u64) -> bool {
        self.live.as_ref().is_some_and(|l| Arc::ptr_eq(l, live))
            && live.turn_of.load(Ordering::Acquire) == turn_of
    }

    fn stands(&self) -> Stands {
        Stands {
            kept: coop_sim::zone_sim::Kept {
                entities: self.entities.clone(),
                props: self.props.clone(),
                seed: self.seed,
                event: self.event,
            },
            trial: self.trial.clone(),
            shots: self.shots.clone(),
            scale: self.scale,
            stale: self.stale,
        }
    }

    fn set(&mut self, s: Stands) {
        (self.entities, self.props) = (s.kept.entities, s.kept.props);
        (self.seed, self.event) = (s.kept.seed, s.kept.event);
        (self.trial, self.shots) = (s.trial, s.shots);
        (self.scale, self.stale) = (s.scale, s.stale);
    }
}

/// The zone of `live`, if it is still the one that runs there.
fn find<'a>(world: &'a mut World, live: &Arc<Live>, turn_of: u64) -> Option<&'a mut Zone> {
    let z = world.zones.get_mut(&live.zone);
    z.filter(|z| z.runs_as(live, turn_of))
}

/// What to make a zone from. `None`: nobody waits for it.
pub(crate) fn begin(worlds: &Worlds, live: &Arc<Live>, turn_of: u64) -> Option<Begin> {
    with(worlds, |worlds| {
        let world = worlds.get_mut(&live.world)?;
        let people: Vec<Here> = world
            .in_zone(&live.zone)
            .map(|(id, m)| Here {
                id: *id,
                visitor: m.visitor,
                state: m.info.state,
                visit: m.arriving.as_ref().map(|a| a.visit),
            })
            .collect();
        let dusk = world.dusk();
        let zone = find(world, live, turn_of)?;
        if people.is_empty() {
            zone.live = None;
            return None;
        }
        live.forget_visits();
        Some(Begin {
            stands: zone.stands(),
            origin: zone.origin,
            dusk,
            people,
        })
    })
}

/// Everything somebody has to know who comes into `zone`.
fn welcome(world: &World, zone: &str, id: PlayerId) -> Option<Bytes> {
    let z = world.zones.get(zone)?;
    frame(&ServerMsg::ZoneWelcome(ZoneWelcome {
        zone: zone.to_owned(),
        authority: PlayerId::ZONE,
        players: world.others_in_zone(zone, id),
        entities: z.entities.clone(),
        props: z.props.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        empty_secs: 0.0,
        seed: z.seed,
        memos: Vec::new(),
        scale: z.scale.max(1),
        shots: z.shots.clone(),
        trial: z.trial.clone(),
        event: z.event,
        stale: z.stale,
    }))
}

impl World {
    /// Lets those into `zone` who have come (`is`: which visits), with what they missed on the way.
    pub(super) fn let_in(&mut self, zone: &str, is: impl Fn(u64) -> bool) {
        let here = self.in_zone(zone);
        let coming = here.filter(|(_, m)| m.arriving.as_ref().is_some_and(|a| is(a.visit)));
        let ids: Vec<PlayerId> = coming.map(|(id, _)| *id).collect();
        let mut flooders = Vec::new();
        for id in ids {
            let b = welcome(self, zone, id);
            let Some(m) = self.members.get_mut(&id) else {
                continue;
            };
            let held = m.arriving.take().map(|a| a.held).unwrap_or_default();
            if let Some(b) = b {
                m.outbox.push_reliable(b);
            }
            for (sender, b) in held {
                flooders.extend(m.outbox.push_from(sender, b));
            }
        }
        self.kick(flooders);
    }

    /// Hands somebody in a zone its foes: those near them, as far as `states` has news of them.
    fn show(
        m: &mut Member,
        states: &[EntityState],
        stored: &[EntityState],
        all: &mut Option<Bytes>,
    ) {
        let from = PlayerId::ZONE;
        let viewer = m.info.state.map(|s| s.pos);
        let near = if crate::plain_relay() {
            None
        } else {
            interest::entities_for_member(states, stored, viewer, &mut m.in_range)
        };
        let b = match near {
            None => {
                if all.is_none() {
                    let states = states.to_vec();
                    *all = frame(&ServerMsg::EntityStates { from, states });
                }
                all.clone()
            }
            Some(near) if near.is_empty() => None,
            Some(states) => frame(&ServerMsg::EntityStates { from, states }),
        };
        if let Some(b) = b {
            m.outbox.set_entity_states(b);
        }
    }
}

/// Hands out what a zone had to say, and leaves here how it stands. `false`: nobody is in it any more, and it
/// is put down.
pub(crate) fn hand_out(worlds: &Worlds, live: &Arc<Live>, turn_of: u64, news: News) -> bool {
    // (Let go of only after the lock.)
    let mut old = Stands::default();
    with(worlds, |worlds| {
        let Some(world) = worlds.get_mut(&live.world) else {
            return false;
        };
        let players = world.members.len();
        let Some(zone) = find(world, live, turn_of) else {
            return false;
        };
        let risen = interest::returned(&zone.entities, &news.stands.kept.entities);
        std::mem::swap(&mut old.kept.entities, &mut zone.entities);
        std::mem::swap(&mut old.kept.props, &mut zone.props);
        zone.set(news.stands);
        zone.origin = Origin::Going;
        if news.owns.is_some() {
            zone.owns = news.owns;
        }
        let mut flooders = Vec::new();
        for (to, b) in news.said {
            let by = |id| Sender {
                from: id,
                cause: Cause::Answer,
                players,
            };
            // (Whoever is on their way finds it in their welcome.)
            let here = |m: &&Member| m.zone == live.zone && m.arriving.is_none();
            match to {
                To::Zone => {
                    for m in world.members.values().filter(here) {
                        m.outbox.push_reliable(b.clone());
                    }
                }
                To::Answer(id) => {
                    for m in world.members.values().filter(here) {
                        flooders.extend(m.outbox.push_from(by(id), b.clone()));
                    }
                }
                To::World(id) => {
                    for m in world.members.values() {
                        flooders.extend(m.outbox.push_from(by(id), b.clone()));
                    }
                }
                To::One(id) => {
                    if let Some(m) = world.members.get(&id) {
                        flooders.extend(m.outbox.push_from(by(id), b));
                    }
                }
            }
        }
        let World { members, zones, .. } = world;
        let stored: &[EntityState] = zones.get(&live.zone).map_or(&[], |z| &z.entities);
        let mut all = None;
        let here = |m: &&mut Member| m.zone == live.zone && m.arriving.is_none();
        for m in members.values_mut().filter(here) {
            // A foe that came back to life out of their range: said once, and not dropped for a newer
            // snapshot (which doesn't have it).
            if !risen.is_empty() && !crate::plain_relay() {
                let viewer = m.info.state.map(|s| s.pos);
                let states = interest::out_of_range(&risen, viewer);
                let from = PlayerId::ZONE;
                if !states.is_empty()
                    && let Some(b) = frame(&ServerMsg::EntityStates { from, states })
                {
                    m.outbox.push_reliable(b);
                }
            }
            if let Some(states) = &news.snapshot {
                World::show(m, states, stored, &mut all);
            }
        }
        world.kick(flooders);
        world.let_in(&live.zone, |visit| news.entered.contains(&visit));
        if world.in_zone(&live.zone).next().is_some() || live.is_told_something() {
            return true;
        }
        if let Some(z) = world.zones.get_mut(&live.zone) {
            z.put_down(&live.zone);
        }
        false
    })
}

/// Zone `live` can't be simulated: from here on its players are only passed on to each other.
pub(crate) fn only_relay(worlds: &Worlds, live: &Arc<Live>, turn_of: u64) {
    with(worlds, |worlds| {
        let Some(world) = worlds.get_mut(&live.world) else {
            return;
        };
        let Some(zone) = find(world, live, turn_of) else {
            return;
        };
        warn!(world = %live.world, zone = %live.zone, "nobody simulates this zone until everybody has left it");
        zone.live = None;
        zone.only_relay = true;
        zone.shots.clear();
        world.let_in(&live.zone, |_| true);
        if world.in_zone(&live.zone).next().is_none()
            && let Some(z) = world.zones.get_mut(&live.zone)
        {
            z.put_down(&live.zone);
        }
    });
}

/// Takes a zone from the thread that has it: nothing that one still says is heard.
pub(crate) fn taken_back(worlds: &Worlds, live: &Live) {
    with(worlds, |_| live.turn_of.fetch_add(1, Ordering::AcqRel));
}
