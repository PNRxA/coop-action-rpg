//! World membership, snapshots, routing and authority migration.
//!
//! A single mutex guards all worlds. Critical sections only touch in-memory maps and push
//! pre-encoded frames into outboxes (no I/O, no awaits), so this is fine for a relay. If it ever
//! shows up in profiles, shard by world.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use coop_protocol::{Appearance, ClientMsg, EntityState, PlayerId, PlayerInfo, ServerMsg, Welcome};
use tokio_tungstenite::tungstenite::Bytes;
use tracing::info;

use crate::outbox::Outbox;

struct Member {
    info: PlayerInfo,
    outbox: Arc<Outbox>,
}

#[derive(Default)]
struct World {
    /// Ordered by id, i.e. by join order (ids are monotonically increasing).
    members: BTreeMap<PlayerId, Member>,
    authority: Option<PlayerId>,
    /// Last entity snapshot from the authority, handed to newcomers and to a new authority.
    entities: Vec<EntityState>,
}

impl World {
    fn broadcast_reliable(&self, except: Option<PlayerId>, bytes: &Bytes) {
        for (id, m) in &self.members {
            if Some(*id) != except {
                m.outbox.push_reliable(bytes.clone());
            }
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

    /// Adds a player to `world` (creating it), queues the `Welcome` snapshot on their outbox and
    /// announces them to everyone else. The first player in a world becomes its authority.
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
            let authority = *world.authority.get_or_insert(id);
            let welcome = ServerMsg::Welcome(Welcome {
                your_id: id,
                world: world_code.to_owned(),
                authority,
                players: world.members.values().map(|m| m.info.clone()).collect(),
                entities: world.entities.clone(),
            });
            if let Some(b) = frame(&welcome) {
                outbox.push_reliable(b);
            }
            let info = PlayerInfo {
                id,
                name,
                appearance,
                state: None,
            };
            if let Some(b) = frame(&ServerMsg::PlayerJoined(info.clone())) {
                world.broadcast_reliable(None, &b);
            }
            world.members.insert(id, Member { info, outbox });
        });
        id
    }

    /// Routes one message from `from`.
    pub(crate) fn handle(&self, world_code: &str, from: PlayerId, msg: ClientMsg) {
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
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
                    for (id, m) in &world.members {
                        if *id != from {
                            m.outbox.set_player_state(from, b.clone());
                        }
                    }
                }
                ClientMsg::EntityStates(states) => {
                    // Routing, not validation: only the current authority's view is relayed, so a
                    // client that just lost authority cannot fight the new one.
                    if world.authority != Some(from) {
                        return;
                    }
                    world.entities = states.clone();
                    let Some(b) = frame(&ServerMsg::EntityStates { from, states }) else {
                        return;
                    };
                    for (id, m) in &world.members {
                        if *id != from {
                            m.outbox.set_entity_states(b.clone());
                        }
                    }
                }
                ClientMsg::Event(event) => {
                    if let Some(b) = frame(&ServerMsg::Event { from, event }) {
                        world.broadcast_reliable(Some(from), &b);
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
                        world.broadcast_reliable(Some(from), &b);
                    }
                }
                ClientMsg::Hello { .. } | ClientMsg::Leave => {}
            }
        });
    }

    /// Removes a player, tells the others, and migrates authority if needed.
    pub(crate) fn leave(&self, world_code: &str, id: PlayerId) {
        self.with_worlds(|worlds| {
            let Some(world) = worlds.get_mut(world_code) else {
                return;
            };
            if world.members.remove(&id).is_none() {
                return;
            }
            for m in world.members.values() {
                m.outbox.forget_player(id);
            }
            if let Some(b) = frame(&ServerMsg::PlayerLeft { id }) {
                world.broadcast_reliable(None, &b);
            }
            if world.members.is_empty() {
                worlds.remove(world_code);
                info!(world = world_code, "world empty; removed");
                return;
            }
            if world.authority == Some(id) {
                // Oldest remaining member takes over.
                let next = *world.members.keys().next().expect("non-empty");
                world.authority = Some(next);
                info!(world = world_code, authority = next.0, "authority migrated");
                if let Some(b) = frame(&ServerMsg::AuthorityChanged { authority: next }) {
                    world.broadcast_reliable(None, &b);
                }
            }
        });
    }

    /// Number of players across all worlds (diagnostics / tests).
    pub fn player_count(&self) -> usize {
        self.with_worlds(|w| w.values().map(|w| w.members.len()).sum())
    }
}
