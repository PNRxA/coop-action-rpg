//! Between the hub and the zones that run ([`crate::zones`]): what a zone is made from, and how what it says
//! reaches the players. Every function here takes the hub's lock once.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use coop_protocol::{
    EntityState, GameEvent, PlayerId, PlayerState, ServerMsg, TrialSnap, Visitor, ZoneWelcome,
};
use coop_sim::content::Content;
use coop_sim::trials::{Phase, RunId};
use tokio_tungstenite::tungstenite::Bytes;
use tracing::warn;

use super::{Member, World, Worlds, Zone, frame, with};
use crate::interest;
use crate::outbox::{Cause, Sender};
use crate::zones::{self, Live, News, Pool, Stands, To};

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
                giant: self.giant.clone(),
                haul: self.haul.clone(),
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
        self.giant = s.kept.giant;
        self.haul = s.kept.haul;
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
        // (Its foes are of the old darkness: then it hears of the new one like any zone that runs.)
        let dusk = live.dusk_before().unwrap_or_else(|| world.dusk());
        let zone = find(world, live, turn_of)?;
        if people.is_empty() {
            zone.let_go(&live.zone);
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
        players: world.others_in_zone(zone, id),
        entities: z.entities.clone(),
        props: z.props.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        seed: z.seed,
        scale: z.scale.max(1),
        shots: z.shots.clone(),
        trial: z.trial.clone(),
        event: z.event,
        stale: z.stale,
        giant: z.giant.clone().map(Box::new),
        haul: z.haul.clone().map(Box::new),
        lamps: world.lamps_in(zone),
    }))
}

/// Players know a trial that can't go on by the welcome into its room (`stale`), and leave it: so those who
/// are there get another one. Not if it was done before.
fn is_done(trial: Option<&TrialSnap>) -> bool {
    trial.is_some_and(|t| t.phase == Phase::Done.num())
}

impl World {
    fn lamps_in(&self, zone: &str) -> Vec<coop_protocol::Lamp> {
        match &self.keeping {
            super::Keeping::Kept(k) => k.core.lamps.lamps_in(zone),
            _ => Vec::new(),
        }
    }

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

    /// Everybody in `zone` is welcomed there again.
    fn welcome_again(&self, zone: &str) {
        for (id, m) in self.in_zone(zone).filter(|(_, m)| m.arriving.is_none()) {
            if let Some(b) = welcome(self, zone, *id) {
                m.outbox.push_reliable(b);
            }
        }
    }

    /// Nothing simulates `zone` until everybody has left it. No gate stays shut on anybody there: nothing
    /// would open it any more.
    pub(super) fn let_be(&mut self, zone: &str, content: &Content) {
        let Some(z) = self.zones.get_mut(zone) else {
            return;
        };
        z.let_go(zone);
        z.only_relay = true;
        z.shots.clear();
        // (Stale already: they have been told, or it was done before.)
        let over = RunId::parse(zone).is_some() && !z.stale && !is_done(z.trial.as_ref());
        if over {
            (z.trial, z.stale) = (None, true);
        }
        // (Nor does the giant come up again: they see it by their second welcome.)
        let gone = z.giant.as_ref().is_some_and(|g| g.stage != 0);
        z.giant = z.giant.as_ref().map(coop_sim::giant::quiet);
        // (A journey is over where it was: they are paid for the way they came.)
        let gone = gone || z.haul.is_some();
        z.haul = z.haul.as_ref().map(coop_sim::haul::broken_off);
        for id in zones::open_gates(content, zone, &mut z.props) {
            let opened = GameEvent::PropChanged { id, state: 1 };
            if let Some(b) = zones::event_from(PlayerId::ZONE, opened) {
                self.broadcast_zone(zone, None, &b);
            }
        }
        if over || gone {
            self.welcome_again(zone);
        }
        self.let_in(zone, |_| true);
    }

    /// Hands somebody in a zone its foes: those near them, as far as `states` has news of them.
    fn show(
        m: &mut Member,
        states: &[EntityState],
        stored: &[EntityState],
        all: &mut Option<Bytes>,
    ) {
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
                    *all = frame(&ServerMsg::EntityStates { states });
                }
                all.clone()
            }
            Some(near) if near.is_empty() => None,
            Some(states) => frame(&ServerMsg::EntityStates { states }),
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
        let over = news.stands.stale && !zone.stale && !is_done(zone.trial.as_ref());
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
                if !states.is_empty()
                    && let Some(b) = frame(&ServerMsg::EntityStates { states })
                {
                    m.outbox.push_reliable(b);
                }
            }
            if let Some(states) = &news.snapshot {
                World::show(m, states, stored, &mut all);
            }
        }
        world.kick(flooders);
        if over {
            world.welcome_again(&live.zone);
        }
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
pub(crate) fn only_relay(pool: &Pool, live: &Arc<Live>, turn_of: u64) {
    with(&pool.worlds, |worlds| {
        let Some(world) = worlds.get_mut(&live.world) else {
            return;
        };
        if find(world, live, turn_of).is_none() {
            return;
        }
        warn!(world = %live.world, zone = %live.zone, "nobody simulates this zone until everybody has left it");
        world.let_be(&live.zone, &pool.content);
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

#[cfg(test)]
mod tests {
    use super::super::{DoorKind, Hub, MAX_PROPS_PER_ZONE, Newcomer};
    use super::*;
    use crate::outbox::Outbox;
    use crate::zones::Trip;
    use coop_protocol::{Appearance, ClientMsg, EnemyAi, LEVELS};
    use coop_sim::trials::TrialKind;
    use coop_sim::zone::ObjKind;
    use std::time::{Duration, Instant};

    const FIELD: &str = "rootwound";
    const FOREVER: Trip = Trip::Hang(Duration::from_secs(3600));

    fn join(hub: &Hub) -> (PlayerId, Arc<Outbox>) {
        join_as(hub, None)
    }

    fn join_as(hub: &Hub, key_hash: Option<[u8; 32]>) -> (PlayerId, Arc<Outbox>) {
        let who = Newcomer {
            name: "P".into(),
            appearance: Appearance::default(),
            key_hash,
            character: 0,
            transcript: None,
            door: DoorKind::Open,
            dusk: 0,
        };
        let outbox = Arc::new(Outbox::default());
        let id = hub.join("w", who, outbox.clone(), None, None).unwrap();
        (id, outbox)
    }

    fn go(hub: &Hub, id: PlayerId, zone: &str) {
        let (zone, visitor) = (zone.to_owned(), Visitor::default());
        hub.handle("w", id, ClientMsg::SetZone { zone, visitor });
    }

    fn says(hub: &Hub, id: PlayerId, ev: GameEvent) {
        hub.handle("w", id, ClientMsg::Event(ev));
    }

    /// Looks at zone `name`.
    fn see<R>(hub: &Hub, name: &str, f: impl FnOnce(&Zone) -> R) -> R {
        hub.with_worlds(|w| f(&w["w"].zones[name]))
    }

    #[track_caller]
    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "never came: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Until `id` has got their welcome.
    #[track_caller]
    fn is_in(hub: &Hub, id: PlayerId) {
        wait("the welcome", || {
            hub.with_worlds(|w| w["w"].members[&id].arriving.is_none())
        });
    }

    /// `id` goes to `zone`, whose next step never ends, until that thread is given up.
    #[track_caller]
    fn hangs(hub: &Hub, id: PlayerId, zone: &str) {
        let before = hub.pool.hanging();
        hub.control.trip_zone(zone, FOREVER);
        go(hub, id, zone);
        given_up(hub, before + 1);
    }

    #[track_caller]
    fn given_up(hub: &Hub, threads: usize) {
        wait("the thread is given up", || {
            std::thread::sleep(Duration::from_millis(100));
            hub.watch();
            hub.pool.hanging() >= threads
        });
    }

    fn fallen(z: &Zone) -> usize {
        z.entities
            .iter()
            .filter(|e| e.id.0 < 7 && e.hp <= 0)
            .count()
    }

    /// Everybody has left [`FIELD`], and seven lie there. `id` goes there, and it takes a moment to be made.
    fn comes_back_to_the_fallen(hub: &Hub, id: PlayerId) {
        go(hub, id, FIELD);
        is_in(hub, id);
        go(hub, id, "hub");
        wait("it is put down", || see(hub, FIELD, |z| z.live.is_none()));
        is_in(hub, id);
        hub.with_worlds(|w| {
            let w = w.get_mut("w").unwrap();
            let z = w.zones.get_mut(FIELD).unwrap();
            for e in z.entities.iter_mut().filter(|e| e.id.0 < 7) {
                (e.hp, e.ai) = (0, Default::default());
                e.ai.t = -1.0;
            }
            assert_eq!(fallen(z), 7);
            w.members.get_mut(&id).unwrap().next_zone = Instant::now() + Duration::from_secs(1);
        });
        go(hub, id, FIELD);
    }

    /// Until the next step of `zone` hangs.
    fn hang(hub: &Hub, zone: &str) {
        hub.control.trip_zone(zone, FOREVER);
        std::thread::sleep(Duration::from_millis(300));
    }

    /// Somebody rests and pulls a lever in a zone that hangs, and is gone before it is made again.
    #[test]
    fn what_was_done_in_a_zone_that_hung_counts_though_they_left() {
        let hub = Hub::new(None);
        let (a, _) = join(&hub);
        let (b, _) = join(&hub);
        comes_back_to_the_fallen(&hub, a);
        go(&hub, b, FIELD);
        // (It hangs as it is made.)
        hub.control.trip_zone(FIELD, FOREVER);
        std::thread::sleep(Duration::from_millis(1300));
        says(&hub, a, GameEvent::WorldRested);
        let (id, state) = ("rootwound/lever9".to_owned(), 1);
        says(&hub, a, GameEvent::PropChanged { id, state });
        go(&hub, a, "hub");
        given_up(&hub, 1);
        is_in(&hub, b);
        see(&hub, FIELD, |z| {
            let dead = |e: &&EntityState| e.id.0 < 7 && e.hp <= 0;
            let mut dead = z.entities.iter().filter(dead);
            // (Out of sight they are up again already, else they wait for that.)
            assert!(dead.all(|e| e.ai.k == EnemyAi::RESTED), "nobody rested");
            assert_eq!(z.props.get("rootwound/lever9"), Some(&1));
        });
    }

    /// A rest or another darkness that a zone hasn't heard of when it is given up for good.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_zone_that_is_let_be_starts_over_after_a_rest() {
        for (n, what) in ["a rest here", "a rest elsewhere", "darkness"]
            .into_iter()
            .enumerate()
        {
            let root = crate::store::test_dir(&format!("let-be-{n}"));
            let store = crate::store::Store::open(crate::store::Config::new(&root)).unwrap();
            let hub = Arc::new(Hub::new(Some(Arc::new(store))));
            hub.open("w").await;
            let (a, _) = join_as(&hub, Some([7; 32]));
            let (b, _) = join(&hub);
            hangs(&hub, a, FIELD);
            is_in(&hub, a);
            hang(&hub, FIELD);
            assert!(see(&hub, FIELD, |z| z.live.is_some()));
            match n {
                0 => says(&hub, a, GameEvent::WorldRested),
                1 => says(&hub, b, GameEvent::WorldRested),
                _ => {
                    hub.handle("w", a, ClientMsg::SetDusk { step: 2 });
                }
            }
            assert!(!see(&hub, FIELD, |z| z.entities.is_empty()));
            given_up(&hub, 2);
            wait("it is let be", || see(&hub, FIELD, |z| z.only_relay));
            go(&hub, a, "hub");
            assert!(see(&hub, FIELD, |z| z.entities.is_empty()), "{what}");
            drop(hub);
            std::fs::remove_dir_all(&root).ok();
        }
    }

    /// Somebody rests while a zone is still to be made for one who has walked on by then.
    #[test]
    fn a_rest_reaches_a_zone_that_is_still_to_be_made() {
        for elsewhere in [true, false] {
            let hub = Hub::new(None);
            let (a, _) = join(&hub);
            let (b, _) = join(&hub);
            comes_back_to_the_fallen(&hub, a);
            says(&hub, if elsewhere { b } else { a }, GameEvent::WorldRested);
            go(&hub, a, "hub");
            assert_eq!(see(&hub, FIELD, fallen), 7, "it is made already");
            wait("nobody waits for it", || {
                see(&hub, FIELD, |z| z.live.is_none())
            });
            go(&hub, a, FIELD);
            is_in(&hub, a);
            assert_eq!(see(&hub, FIELD, fallen), 0);
        }
    }

    /// The same for another darkness, whether or not they wait for the zone.
    #[tokio::test(flavor = "multi_thread")]
    async fn another_darkness_reaches_a_zone_that_is_still_to_be_made() {
        for stays in [true, false] {
            let root = crate::store::test_dir(&format!("dusk-{stays}"));
            let store = crate::store::Store::open(crate::store::Config::new(&root)).unwrap();
            let hub = Arc::new(Hub::new(Some(Arc::new(store))));
            hub.open("w").await;
            let (a, _) = join_as(&hub, Some([7; 32]));
            comes_back_to_the_fallen(&hub, a);
            hub.handle("w", a, ClientMsg::SetDusk { step: 2 });
            if !stays {
                go(&hub, a, "hub");
            }
            assert_eq!(see(&hub, FIELD, fallen), 7, "it is made already");
            if !stays {
                wait("nobody waits for it", || {
                    see(&hub, FIELD, |z| z.live.is_none())
                });
                go(&hub, a, FIELD);
            }
            is_in(&hub, a);
            assert_eq!(hub.with_worlds(|w| w.get_mut("w").unwrap().dusk()), 2);
            assert_eq!(see(&hub, FIELD, fallen), 0, "stays: {stays}");
            drop(hub);
            std::fs::remove_dir_all(&root).ok();
        }
    }

    /// Names somebody made up don't keep a zone that is only passed on from remembering its levers.
    #[test]
    fn invented_props_leave_room_for_the_levers() {
        let hub = Hub::new(None);
        let lever = |zone: &&&str| {
            let z = hub.pool.content.zone(zone)?;
            let o = z.objects.iter().find(|o| o.kind == ObjKind::Lever)?;
            Some(o.id.clone())
        };
        let zone = LEVELS.iter().find(|z| lever(z).is_some()).unwrap();
        let lever = lever(&zone).unwrap();
        let (a, _) = join(&hub);
        hub.control.trip_zone(zone, Trip::Panic(u32::MAX));
        go(&hub, a, zone);
        wait("it is let be", || see(&hub, zone, |z| z.only_relay));
        for n in 0..2000 {
            let id = format!("x{n}");
            says(&hub, a, GameEvent::PropChanged { id, state: 1 });
        }
        let (id, state) = (lever.clone(), 1);
        says(&hub, a, GameEvent::PropChanged { id, state });
        let props = see(&hub, zone, |z| z.props.clone());
        assert_eq!(props.len(), MAX_PROPS_PER_ZONE + 1);
        assert_eq!(props.get(&lever), Some(&1));
    }

    /// Whoever is in a trial that was done before its zone broke is not told that it was given up.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_trial_that_is_done_is_not_given_up() {
        for (phase, welcomes) in [(Phase::Running, 2), (Phase::Done, 1)] {
            let hub = Hub::new(None);
            let (a, outbox) = join(&hub);
            let zone = RunId::new(TrialKind::Lantern, 7, 20, 0).zone_id();
            go(&hub, a, &zone);
            is_in(&hub, a);
            hub.with_worlds(|w| {
                let w = w.get_mut("w").unwrap();
                let phase = phase.num();
                w.zones.get_mut(&zone).unwrap().trial = Some(TrialSnap {
                    phase,
                    ..Default::default()
                });
                w.let_be(&zone, &hub.pool.content);
            });
            let mut out = Vec::new();
            outbox.drain_into(&mut out).await;
            let all = out.iter().map(|b| coop_protocol::decode(b).unwrap());
            let all = all.filter(|m| matches!(m, ServerMsg::ZoneWelcome(_)));
            assert_eq!(all.count(), welcomes, "{phase:?}");
        }
    }

    /// Whoever is there is told once that a trial is over, however often its zone falls: never, if it was done.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_trial_is_given_up_once() {
        for (phase, given) in [(Phase::Running, 1), (Phase::Done, 0)] {
            let hub = Hub::new(None);
            let (a, outbox) = join(&hub);
            let zone = RunId::new(TrialKind::Lantern, 7, 20, 0).zone_id();
            go(&hub, a, &zone);
            is_in(&hub, a);
            hang(&hub, &zone);
            hub.with_worlds(|w| {
                let z = w.get_mut("w").unwrap().zones.get_mut(&zone).unwrap();
                z.props.insert(format!("{zone}/gate0"), 1);
                z.trial = Some(TrialSnap {
                    phase: phase.num(),
                    ..Default::default()
                });
            });
            given_up(&hub, 1);
            wait("it is begun anew", || see(&hub, &zone, |z| z.stale));
            hub.control.trip_zone(&zone, FOREVER);
            given_up(&hub, 2);
            wait("it is let be", || see(&hub, &zone, |z| z.only_relay));
            assert!(see(&hub, &zone, |z| z.stale && z.trial.is_none()));
            let mut out = Vec::new();
            outbox.drain_into(&mut out).await;
            let all = out.iter().map(|b| coop_protocol::decode(b).unwrap());
            let stale = all.filter(|m| matches!(m, ServerMsg::ZoneWelcome(z) if z.stale));
            assert_eq!(stale.count(), given, "{phase:?}");
        }
    }

    /// However many threads hang for good: zones run and people get in.
    #[test]
    fn zones_that_hang_never_take_the_last_thread() {
        let hub = Hub::new(None);
        let (a, _) = join(&hub);
        let (b, _) = join(&hub);
        go(&hub, b, FIELD);
        for zone in LEVELS.iter().filter(|z| **z != FIELD).take(12) {
            hangs(&hub, a, zone);
            is_in(&hub, a);
        }
        assert!(hub.pool.hanging() >= 12);
        go(&hub, a, "hub");
        is_in(&hub, a);
        assert!(see(&hub, "hub", |z| z.live.is_some()));
        // The one that ran all the while still hears.
        says(&hub, b, GameEvent::WorldRested);
        let heard = || {
            see(&hub, FIELD, |z| {
                !z.live.as_ref().unwrap().is_told_something()
            })
        };
        wait("somebody listens", heard);
    }

    /// A zone that hangs whenever somebody comes costs two threads, not two for each visit. When one has
    /// come back it is tried again.
    #[test]
    fn a_zone_known_to_hang_costs_no_more_threads() {
        let hub = Hub::new(None);
        let (a, _) = join(&hub);
        let (b, _) = join(&hub);
        go(&hub, b, FIELD);
        hangs(&hub, a, "hub");
        // (Begun anew, it hangs again: for a while.)
        hub.control
            .trip_zone("hub", Trip::Hang(Duration::from_secs(8)));
        given_up(&hub, 2);
        is_in(&hub, a);
        for _ in 0..3 {
            go(&hub, a, FIELD);
            wait("it is put down", || see(&hub, "hub", |z| !z.only_relay));
            go(&hub, a, "hub");
            is_in(&hub, a);
            assert!(see(&hub, "hub", |z| z.only_relay && z.live.is_none()));
        }
        assert_eq!(hub.pool.hanging(), 2);
        wait("it comes back", || hub.pool.hanging() == 1);
        go(&hub, a, FIELD);
        go(&hub, a, "hub");
        is_in(&hub, a);
        assert!(see(&hub, "hub", |z| z.live.is_some()));
    }
}
