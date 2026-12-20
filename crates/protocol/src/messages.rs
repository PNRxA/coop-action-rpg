//! Network messages in both directions.
//!
//! Delivery classes (the server decides, based on the variant):
//! - **State** (`ClientMsg::State`, `ClientMsg::EntityStates`): high-frequency snapshots.
//!   Latest-wins: if a recipient is slow, older undelivered snapshots are replaced.
//! - **Reliable** (everything else): delivered in order, never dropped.

use serde::{Deserialize, Serialize};

use crate::appearance::Appearance;
use crate::items::Rarity;

/// Server-assigned player id, unique for the lifetime of the server process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u32);

/// Id of a world entity (enemy, pickup...). Allocated by the world's authority client.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub struct EntityId(pub u32);

/// Coarse animation state, enough for remote puppets to pick an animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AnimState {
    #[default]
    Idle,
    Run,
    Jump,
    Fall,
    Dash,
    AttackSide,
    AttackUp,
    AttackDown,
    Hurt,
    Dead,
    WallSlide,
}

/// A player's self-reported character state. Each client is authoritative over its own.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct PlayerState {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    /// -1 = facing left, 1 = facing right.
    pub facing: i8,
    pub anim: AnimState,
    pub hp: i32,
    pub max_hp: i32,
    pub level: u16,
}

/// State of one world entity, simulated by the world's authority client.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct EntityState {
    pub id: EntityId,
    /// Entity kind id in the client-side catalogue (e.g. which enemy type).
    pub kind: u16,
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub facing: i8,
    pub hp: i32,
    pub anim: AnimState,
}

/// Public information about a player in a world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub id: PlayerId,
    pub name: String,
    pub appearance: Appearance,
    /// Last state the player reported, if any yet.
    pub state: Option<PlayerState>,
}

/// Gameplay events, relayed reliably to everyone else in the world. The server does not
/// interpret them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GameEvent {
    /// A player started a slash. `dir` is (x, y) in -1..=1, used for remote VFX.
    Attack {
        dir: [i8; 2],
    },
    /// A player hit an entity. The authority client applies the damage.
    HitEntity {
        entity: EntityId,
        damage: i32,
        knockback: [f32; 2],
    },
    /// The authority reports an entity died at `pos`; every client rolls its own loot.
    EntityDied {
        entity: EntityId,
        pos: [f32; 2],
        xp: u32,
        /// Seed so effects/loot tables can be deterministic per kill if desired.
        seed: u32,
    },
    /// Cosmetic: a player picked up loot (for a toast/VFX on other screens).
    LootFound {
        rarity: Rarity,
        name: String,
    },
    Chat {
        text: String,
    },
}

/// Server's answer to a successful `Hello`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub your_id: PlayerId,
    /// Normalised world code actually joined.
    pub world: String,
    /// Client currently simulating world entities (may be `your_id`).
    pub authority: PlayerId,
    /// Everyone already present (excluding you).
    pub players: Vec<PlayerInfo>,
    /// Last entity snapshot the authority sent, so newcomers see enemies immediately.
    pub entities: Vec<EntityState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    VersionMismatch { server: u16 },
    NotJoined,
}

/// Client → server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMsg {
    /// First message on a connection. Joins (creating if needed) `world`.
    Hello {
        version: u16,
        name: String,
        world: String,
        appearance: Appearance,
    },
    /// Own character snapshot (latest-wins).
    State(PlayerState),
    /// Entity snapshot; only relayed when sent by the world's authority (latest-wins).
    EntityStates(Vec<EntityState>),
    /// Reliable gameplay event for everyone else in the world.
    Event(GameEvent),
    /// Appearance/equipment changed (reliable).
    SetAppearance(Appearance),
    /// Clean leave. Closing the socket has the same effect.
    Leave,
}

/// Server → client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome(Welcome),
    Rejected(RejectReason),
    PlayerJoined(PlayerInfo),
    PlayerLeft {
        id: PlayerId,
    },
    PlayerState {
        id: PlayerId,
        state: PlayerState,
    },
    AppearanceChanged {
        id: PlayerId,
        appearance: Appearance,
    },
    EntityStates {
        from: PlayerId,
        states: Vec<EntityState>,
    },
    Event {
        from: PlayerId,
        event: GameEvent,
    },
    /// The world's entity authority changed (previous authority left).
    AuthorityChanged {
        authority: PlayerId,
    },
}

impl ClientMsg {
    /// Whether the server may coalesce this message (latest-wins) instead of queueing it.
    pub fn is_state(&self) -> bool {
        matches!(self, ClientMsg::State(_) | ClientMsg::EntityStates(_))
    }
}
