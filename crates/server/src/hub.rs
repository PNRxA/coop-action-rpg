//! World membership, zones, snapshots, routing and authority migration.
//!
//! A **world** (keyed by join code) is split into **zones**. Every member is in exactly one zone
//! (`""` until its first `SetZone`). Zone-scoped traffic — player/entity snapshots, gameplay
//! events, joins/leaves, enemy authority, shared prop state — only flows inside a zone; the
//! party roster (who is in which zone) goes to the whole world. Each zone has its own enemy
//! authority (the first player to enter it; on leave, the oldest remaining player in the zone).
//! **Zone memory** (v7): an empty zone keeps its last enemy snapshot and when it emptied; the
//! next player in gets both and continues from them. `GameEvent::WorldRested` (world-wide)
//! makes every empty zone start fresh; the fallen of an occupied zone are marked as called back
//! (`EnemyAi::RESTED`) and its authority returns them out of the players' sight.
//!
//! A single mutex guards all worlds. Critical sections only touch in-memory maps and push
//! pre-encoded frames into outboxes (no I/O, no awaits), so this is fine for a relay. If it ever
//! shows up in profiles, shard by world.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coop_protocol::{
    Appearance, ClientMsg, EnemyAi, EntityId, EntityState, GameEvent, PartyMember, PlayerId,
    PlayerInfo, ServerMsg, Welcome, ZoneWelcome, is_run_zone, normalize_zone,
};
use tokio_tungstenite::tungstenite::Bytes;
use tracing::info;

use crate::interest::{self, Relayed};
use crate::outbox::Outbox;

/// Max shared prop states remembered per zone (ids are short level-defined strings).
const MAX_PROPS_PER_ZONE: usize = 1024;
const MAX_PROP_ID_LEN: usize = 64;
/// The prop that holds which of a zone's enemies are elites (its id is this and the seed in hex;
/// the client's `defs::ELITE_SEED_PROP`). Unlike gates and levers it goes with the enemies: a
/// rest that makes an empty zone start fresh drops it. Everything else keeps it.
const ELITE_SEED_PROP: &str = "@elite/";
/// An empty zone's snapshot is kept this long (zone memory); after that it starts fresh.
const ZONE_MEMORY: Duration = Duration::from_secs(60 * 60);

struct Member {
    info: PlayerInfo,
    outbox: Arc<Outbox>,
    zone: String,
    /// Interest management (v13): the last state of each zone mate relayed to this member.
    relayed: HashMap<PlayerId, Relayed>,
    /// Enemies that were within this member's range at the last snapshot (v14): one that
    /// comes into range gets its remembered state at once, even dead / dormant ones the
    /// authority only sends in its full snapshots.
    in_range: HashSet<EntityId>,
}

#[derive(Default)]
struct Zone {
    authority: Option<PlayerId>,
    /// Last entity snapshot from the zone's authority (handed to newcomers / a new authority).
    /// Kept while the zone is empty (zone memory), with the time it emptied.
    entities: Vec<EntityState>,
    emptied_at: Option<Instant>,
    /// Shared prop states (`GameEvent::PropChanged`); kept for the world's lifetime.
    props: BTreeMap<String, u8>,
}

#[derive(Default)]
struct World {
    /// Ordered by id, i.e. by join order (ids are monotonically increasing).
    members: BTreeMap<PlayerId, Member>,
    zones: HashMap<String, Zone>,
}

impl World {
    fn in_zone<'a>(&'a self, zone: &'a str) -> impl Iterator<Item = (&'a PlayerId, &'a Member)> {
        self.members.iter().filter(move |(_, m)| m.zone == zone)
    }

    fn broadcast_zone(&self, zone: &str, except: Option<PlayerId>, bytes: &Bytes) {
        for (id, m) in self.in_zone(zone) {
            if Some(*id) != except {
                m.outbox.push_reliable(bytes.clone());
            }
        }
    }

    fn broadcast_all(&self, bytes: &Bytes) {
        for m in self.members.values() {
            m.outbox.push_reliable(bytes.clone());
        }
    }

    /// Sends the party roster (everyone's zone) to the whole world.
    fn send_party(&self) {
        let members = self
            .members
            .values()
            .map(|m| PartyMember {
                id: m.info.id,
                name: m.info.name.clone(),
                zone: m.zone.clone(),
            })
            .collect();
        if let Some(b) = frame(&ServerMsg::Party { members }) {
            self.broadcast_all(&b);
        }
    }

    /// `id` (already removed from the zone's member set, or moved elsewhere) left `zone`: tell
    /// the zone, purge its pending snapshots, and migrate the zone's authority if it was `id`.
    fn left_zone(&mut self, world_code: &str, zone: &str, id: PlayerId) {
        for m in self.members.values_mut().filter(|m| m.zone == zone) {
            m.outbox.forget_player(id);
            m.relayed.remove(&id);
        }
        if let Some(b) = frame(&ServerMsg::PlayerLeft { id }) {
            self.broadcast_zone(zone, None, &b);
        }
        let next = self.in_zone(zone).map(|(id, _)| *id).next();
        let Some(z) = self.zones.get_mut(zone) else {
            return;
        };
        match next {
            None => {
                // Nobody left to simulate it: keep its last snapshot (zone memory) and when it
                // emptied; the next authority continues from it. Prop state stays too.
                z.authority = None;
                z.emptied_at = Some(Instant::now());
            }
            Some(next) if z.authority == Some(id) || z.authority.is_none() => {
                z.authority = Some(next);
                // The new authority continues from what it displays, and interest management
                // (v13) only sent it the enemies near it: first the whole remembered zone
                // (reliable, so it is applied before the hand-over below), or far enemies
                // would come back with stale HP / positions, dead ones alive.
                if !z.entities.is_empty()
                    && let Some(m) = self.members.get(&next)
                    && let Some(b) = frame(&ServerMsg::EntityStates {
                        from: id,
                        states: z.entities.clone(),
                    })
                {
                    m.outbox.push_reliable(b);
                }
                info!(
                    world = world_code,
                    zone,
                    authority = next.0,
                    "zone authority migrated"
                );
                if let Some(b) = frame(&ServerMsg::AuthorityChanged { authority: next }) {
                    self.broadcast_zone(zone, None, &b);
                }
            }
            Some(_) => {}
        }
    }

    /// Puts `id` into `zone` (it must already be a member with `zone` set) and returns the
    /// zone's authority. Announces it to the zone's other members.
    fn entered_zone(&mut self, zone: &str, id: PlayerId) -> PlayerId {
        let authority = *self
            .zones
            .entry(zone.to_owned())
            .or_default()
            .authority
            .get_or_insert(id);
        if let Some(m) = self.members.get(&id)
            && let Some(b) = frame(&ServerMsg::PlayerJoined(m.info.clone()))
        {
            self.broadcast_zone(zone, Some(id), &b);
        }
        authority
    }

    fn others_in_zone(&self, zone: &str, me: PlayerId) -> Vec<PlayerInfo> {
        self.in_zone(zone)
            .filter(|(id, _)| **id != me)
            .map(|(_, m)| m.info.clone())
            .collect()
    }
}

/// Replaces the stored state of every entity in `states` (by id) and appends new ones.
fn merge_entities(stored: &mut Vec<EntityState>, states: Vec<EntityState>) {
    if stored.is_empty() {
        *stored = states;
        return;
    }
    for st in states {
        match stored.iter_mut().find(|e| e.id == st.id) {
            Some(e) => *e = st,
            None => stored.push(st),
        }
    }
}

/// All worlds on this server.
pub struct Hub {
    worlds: Mutex<HashMap<String, World>>,
    next_id: AtomicU32,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            worlds: Mutex::new(HashMap::new()),
            next_id: AtomicU32::new(1),
        }
    }
}

fn frame(msg: &ServerMsg) -> Option<Bytes> {
    crate::encode_server(msg).map(Bytes::from)
}

impl Hub {
    fn with_worlds<R>(&self, f: impl FnOnce(&mut HashMap<String, World>) -> R) -> R {
        let mut guard = self.worlds.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Adds a player to `world` (creating it) in the default zone `""`, queues the `Welcome`
    /// snapshot of that zone on their outbox, announces them, and sends the party roster.
    pub(crate) fn join(
        &self,
        world_code: &str,
        name: String,
        appearance: Appearance,
        outbox: Arc<Outbox>,
    ) -> PlayerId {
        let id = PlayerId(self.next_id.fetch_add(1, Ordering::Relaxed));
        self.with_worlds(|worlds| {
            let world = worlds.entry(world_code.to_owned()).or_default();
            let info = PlayerInfo {
                id,
                name,
                appearance,
                state: None,
            };
            let players = world.others_in_zone("", id);
            world.members.insert(
                id,
                Member {
                    info,
                    outbox: outbox.clone(),
                    zone: String::new(),
                    relayed: HashMap::new(),
                    in_range: HashSet::new(),
                },
            );
            let authority = *world
                .zones
                .entry(String::new())
                .or_default()
                .authority
                .get_or_insert(id);
            let welcome = ServerMsg::Welcome(Welcome {
                your_id: id,
                world: world_code.to_owned(),
                authority,
                players,
                entities: world.zones[""].entities.clone(),
                server_time: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs()),
            });
            if let Some(b) = frame(&welcome) {
                outbox.push_reliable(b);
            }
            world.entered_zone("", id);
            world.send_party();
        });
        id
    }

    /// Moves `id` to `zone` within its world (in place, same connection).
    fn set_zone(world: &mut World, world_code: &str, id: PlayerId, zone: &str) {
        let Some(m) = world.members.get_mut(&id) else {
            return;
        };
        let old = std::mem::replace(&mut m.zone, zone.to_owned());
        // A position from the old zone means nothing in the new one.
        m.info.state = None;
        m.relayed.clear();
        m.in_range.clear();
        let outbox = m.outbox.clone();
        // Party first: when the old zone hears `PlayerLeft`, the roster already says where they
        // went (so clients can tell "moved on" from "left the world").
        world.send_party();
        world.left_zone(world_code, &old, id);
        let empty_secs = world.zones.get_mut(zone).map_or(0.0, |z| {
            let secs = z
                .emptied_at
                .take()
                .map_or(0.0, |t| t.elapsed().as_secs_f32());
            if secs > ZONE_MEMORY.as_secs_f32() {
                z.entities.clear();
                0.0
            } else {
                secs
            }
        });
        let authority = world.entered_zone(zone, id);
        let z = &world.zones[zone];
        let welcome = ServerMsg::ZoneWelcome(ZoneWelcome {
            zone: zone.to_owned(),
            authority,
            players: world.others_in_zone(zone, id),
            entities: z.entities.clone(),
            props: z.props.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            empty_secs,
        });
        if let Some(b) = frame(&welcome) {
            outbox.reset_states_then_push(b);
        }
        info!(world = world_code, player = id.0, from = %old, to = zone, "zone change");
    }

    /// Routes one message from `from`.
    pub(crate) fn handle(&self, world_code: &str, from: PlayerId, msg: ClientMsg) {
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
                return;
            };
            let Some(zone) = world.members.get(&from).map(|m| m.zone.clone()) else {
                return;
            };
            match msg {
                ClientMsg::State(state) => {
                    if let Some(m) = world.members.get_mut(&from) {
                        m.info.state = Some(state);
                    }
                    let Some(b) = frame(&ServerMsg::PlayerState { id: from, state }) else {
                        return;
                    };
                    // Interest management: full rate nearby, less for far / idle players.
                    let now = Instant::now();
                    for (id, m) in world.members.iter_mut() {
                        if *id == from || m.zone != zone {
                            continue;
                        }
                        let viewer = m.info.state.map(|s| s.pos);
                        if crate::plain_relay()
                            || interest::relay_player(&state, viewer, m.relayed.get(&from), now)
                        {
                            m.relayed.insert(from, Relayed { at: now, state });
                            m.outbox.set_player_state(from, b.clone());
                        }
                    }
                }
                ClientMsg::EntityStates(states) => {
                    // Routing, not validation: only the zone authority's view is relayed, so a
                    // client that just lost authority cannot fight the new one.
                    let Some(z) = world.zones.get_mut(&zone) else {
                        return;
                    };
                    if z.authority != Some(from) {
                        return;
                    }
                    // Merged by id (v13): snapshots between full ones leave out the dead /
                    // dormant, whose last state stays remembered.
                    merge_entities(&mut z.entities, states.clone());
                    let World { members, zones } = world;
                    let stored = &zones[&zone].entities;
                    // Each recipient gets the enemies near it (v13), plus the remembered state
                    // of any that just came into its range (v14); the stored snapshot (zone
                    // memory, newcomers) stays complete.
                    let mut full = None;
                    for (id, m) in members.iter_mut() {
                        if *id == from || m.zone != zone {
                            continue;
                        }
                        let viewer = m.info.state.map(|s| s.pos);
                        let near = if crate::plain_relay() {
                            None
                        } else {
                            interest::entities_for_member(&states, stored, viewer, &mut m.in_range)
                        };
                        let b = match near {
                            None => full
                                .get_or_insert_with(|| {
                                    frame(&ServerMsg::EntityStates {
                                        from,
                                        states: states.clone(),
                                    })
                                })
                                .clone(),
                            Some(near) if near.is_empty() => continue,
                            Some(near) => frame(&ServerMsg::EntityStates { from, states: near }),
                        };
                        if let Some(b) = b {
                            m.outbox.set_entity_states(b);
                        }
                    }
                }
                ClientMsg::Event(event) => {
                    if let GameEvent::PropChanged { id, state } = &event {
                        // Remembered for newcomers (bounded; ids are level-defined).
                        let z = world.zones.entry(zone.clone()).or_default();
                        if id.len() <= MAX_PROP_ID_LEN
                            && (z.props.len() < MAX_PROPS_PER_ZONE || z.props.contains_key(id))
                        {
                            z.props.insert(id.clone(), *state);
                        }
                    }
                    if matches!(event, GameEvent::WorldRested) {
                        // Every empty zone starts fresh; in occupied ones the authority brings
                        // the fallen back out of the players' sight when it hears this. The
                        // remembered snapshot is marked too, so the rest isn't lost if that
                        // authority drops out before it does.
                        let occupied: std::collections::HashSet<String> =
                            world.members.values().map(|m| m.zone.clone()).collect();
                        for (name, z) in &mut world.zones {
                            // (A dive's or a trial's fallen don't answer a rest.)
                            if is_run_zone(name) {
                                continue;
                            }
                            if !occupied.contains(name) {
                                z.entities.clear();
                                z.props.retain(|id, _| !id.starts_with(ELITE_SEED_PROP));
                                z.emptied_at = None;
                            } else {
                                for e in z.entities.iter_mut().filter(|e| e.hp <= 0) {
                                    e.ai.k = EnemyAi::RESTED;
                                }
                            }
                        }
                    }
                    // Trades (v14) go to their partner alone, in any zone (a trade left
                    // half-done by a dropped connection is resolved wherever they meet).
                    // Lodging messages with a `to` (v16: knocks, answers, notes) likewise.
                    let direct = match &event {
                        GameEvent::Trade { to, .. } => Some(*to),
                        GameEvent::Lodging { to: Some(to), .. } => Some(*to),
                        GameEvent::Music { to: Some(to), .. } => Some(*to),
                        _ => None,
                    };
                    if let Some(to) = direct {
                        if to != from
                            && let Some(m) = world.members.get(&to)
                            && let Some(b) = frame(&ServerMsg::Event { from, event })
                        {
                            m.outbox.push_reliable(b);
                        }
                        return;
                    }
                    // Chat, rests and trial notices (v15) are party-wide; everything else stays
                    // in the zone.
                    let world_wide = matches!(
                        event,
                        GameEvent::Chat { .. }
                            | GameEvent::WorldRested
                            | GameEvent::TrialNotice { .. }
                    );
                    if let Some(b) = frame(&ServerMsg::Event { from, event }) {
                        if world_wide {
                            for (id, m) in &world.members {
                                if *id != from {
                                    m.outbox.push_reliable(b.clone());
                                }
                            }
                        } else {
                            world.broadcast_zone(&zone, Some(from), &b);
                        }
                    }
                }
                ClientMsg::SetAppearance(mut appearance) => {
                    appearance.sanitize();
                    if let Some(m) = world.members.get_mut(&from) {
                        m.info.appearance = appearance.clone();
                    }
                    if let Some(b) = frame(&ServerMsg::AppearanceChanged {
                        id: from,
                        appearance,
                    }) {
                        world.broadcast_zone(&zone, Some(from), &b);
                    }
                }
                ClientMsg::SetZone { zone: to } => {
                    let to = normalize_zone(&to);
                    Self::set_zone(world, world_code, from, &to);
                }
                ClientMsg::Clock { sent } => {
                    let answer = ServerMsg::Clock {
                        sent,
                        server_ms: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_millis() as u64),
                    };
                    if let (Some(m), Some(b)) = (world.members.get(&from), frame(&answer)) {
                        m.outbox.push_reliable(b);
                    }
                }
                ClientMsg::Hello { .. } | ClientMsg::Leave => {}
            }
        });
    }

    /// Removes a player, tells their zone and the world, and migrates the zone's authority.
    pub(crate) fn leave(&self, world_code: &str, id: PlayerId) {
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
                return;
            };
            let Some(m) = world.members.remove(&id) else {
                return;
            };
            if world.members.is_empty() {
                worlds.remove(world_code);
                info!(world = world_code, "world empty; removed");
                return;
            }
            world.send_party();
            world.left_zone(world_code, &m.zone, id);
        });
    }

    /// Number of players across all worlds (diagnostics / tests).
    pub fn player_count(&self) -> usize {
        self.with_worlds(|w| w.values().map(|w| w.members.len()).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coop_protocol::EntityId;

    #[test]
    fn partial_snapshots_merge_into_the_zone_memory() {
        let e = |id: u32, hp: i32| EntityState {
            id: EntityId(id),
            hp,
            ..Default::default()
        };
        let mut stored = Vec::new();
        merge_entities(&mut stored, vec![e(0, 5), e(1, 0), e(2, 7)]);
        // A partial snapshot (only the living) keeps the dead one's last state.
        merge_entities(&mut stored, vec![e(0, 3), e(2, 7)]);
        assert_eq!(stored, vec![e(0, 3), e(1, 0), e(2, 7)]);
        merge_entities(&mut stored, vec![e(9, 1)]);
        assert_eq!(stored.len(), 4);
    }
}
