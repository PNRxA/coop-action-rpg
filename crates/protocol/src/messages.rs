//! Network messages in both directions.
//!
//! Delivery classes (the server decides, based on the variant):
//! - **State** (`ClientMsg::State`, `ServerMsg::EntityStates`): high-frequency snapshots.
//!   Latest-wins: if a recipient is slow, older undelivered snapshots are replaced.
//! - **Reliable** (everything else): delivered in order, never dropped.

use serde::{Deserialize, Serialize};

use crate::appearance::Appearance;
use crate::items::Rarity;
use crate::lamps::{Lamp, LampAct, LampLine, LampNo};
use crate::market::{ChestLine, MarketNews, MarketView};
use crate::secure::HostProof;
use crate::store::{
    Delivery, Held, Identity, Place, Proof, PublicId, StoreAnswer, StoreInfo, StoreReq, WorldPage,
    WorldPassword,
};

/// Server-assigned player id, unique for the lifetime of the server process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u32);

impl PlayerId {
    /// Whoever simulates the zone, as the sender of what its foes do. No player ever has this id.
    pub const ZONE: PlayerId = PlayerId(u32::MAX);
}

/// Id of a world entity (enemy, pickup...). Allocated by the zone's simulation.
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
    /// Down but revivable (co-op only): on the ground, waiting for a teammate.
    Downed,
    // ---- Protocol v12 (cosmetics): emote poses and profession poses. Append only. ----
    Sit,
    Lean,
    Cheer,
    Wave,
    Dance,
    /// Swinging a pick at a node.
    Mine,
    /// Crouched, picking plants / rummaging.
    Forage,
    /// Holding a rod out.
    Fish,
    /// Hammering / stirring at a station.
    Craft,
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
    /// Combat level (derived from the player's weapon, toughness and kindle skills; v8).
    pub level: u16,
    // ---- Protocol v5: abilities and statuses ----
    /// Active status effects, one bit per client-side status id (`statuses.json` `num`).
    pub status: u16,
    // ---- Protocol v8: skills ----
    /// Total level (sum of every skill level).
    pub total_level: u16,
    /// Auras the player projects on allies near them (client-side bits: damage, defence,
    /// regen, empowered); each ally applies them to itself.
    pub aura: u8,
    // ---- Protocol v13: co-op ----
    /// Kindle meter, in percent of its maximum (party list).
    pub kindle: u8,
    // ---- Protocol v18: ranged combat ----
    /// Aiming pose over `anim` (0 = none): bits 0-2 direction (1 side, 2 up-diagonal, 3 up,
    /// 4 down-diagonal, 5 down), bits 3-4 phase (0 raising, 1 full draw, 2 loose,
    /// 3 follow-through), bit 5 a throw (sling).
    pub aim: u8,
    // ---- Protocol v24: magic ----
    /// Glow of the wielded focus in percent (0-100); 255 = guttered.
    pub glow: u8,
    /// Where the sender's wisp flies, px from `pos` (none = it is in its lamp).
    pub wisp: Option<[i16; 2]>,
    // ---- Protocol v31: the server simulates the zones ----
    /// What foes have to know besides ([`state_flags`]).
    pub flags: u8,
}

/// Bits of [`PlayerState::flags`].
pub mod state_flags {
    /// In the air (jumping, falling, dashing up there).
    pub const AIR: u8 = 1;
    /// Foes leave them alone (in a duel).
    pub const SPARED: u8 = 2;
    /// Small foes go for their wisp.
    pub const LURES: u8 = 4;
}

/// What a zone has to know of a player's game besides their state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Visitor {
    /// Still in the opening quests: no rare foes for them.
    pub novice: bool,
    /// No world event starts around them (they learn the game, alone).
    pub spared: bool,
    /// The assist option's factor on foes' wind-ups; heeded only while they are alone in the zone.
    pub windups: f32,
}

impl Default for Visitor {
    fn default() -> Self {
        Self {
            novice: false,
            spared: false,
            windups: 1.0,
        }
    }
}

/// State of one world entity, as the zone's simulation has it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EntityState {
    pub id: EntityId,
    /// Entity kind id in the client-side catalogue (e.g. which enemy type).
    pub kind: u16,
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub facing: i8,
    pub hp: i32,
    pub anim: AnimState,
    // ---- Protocol v4: enemy roster ----
    /// Current max HP (kind, level, elite and player-count scaling applied).
    pub max_hp: i32,
    /// AI state machine, so games animate/telegraph it and a zone taken up again continues it.
    pub ai: EnemyAi,
    /// Elite modifier (0 = normal; client-side catalogue).
    pub elite: u8,
    /// Remaining elite shield hits.
    pub shield: u8,
    // ---- Protocol v5: abilities and statuses ----
    /// Active status effects, one bit per client-side status id (`statuses.json` `num`).
    pub status: u16,
    // ---- Protocol v11: status durations ----
    /// Seconds left of each active status, in tenths (index = status `num`, saturating at
    /// 25.5 s), so a zone taken up again continues its statuses instead of restarting them as
    /// short tails.
    pub status_secs: [u8; 8],
    /// Strength of each active status (damage per tick x stacks, or percent).
    pub status_power: [u16; 8],
    // ---- Protocol v31 ----
    /// It has noticed somebody.
    pub aggro: bool,
}

/// Replicated AI state of one enemy (client-side meaning per AI archetype). Carries everything
/// the state machine needs to continue seamlessly where a zone is taken up again: after a lost
/// connection, a restart, an empty hour.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EnemyAi {
    /// State id (`coop_client::logic::enemy_ai::Mode`).
    pub mode: u8,
    /// Time left in the state (seconds).
    pub t: f32,
    /// Attack cooldown left (seconds).
    pub cd: f32,
    /// Locked aim / direction / anchor point of the current attack.
    pub aim: [f32; 2],
    /// Attack id of the current windup/attack.
    pub n: u8,
    /// Per-state counter (shots left in a volley, pounces left, slams left...). While dead:
    /// [`EnemyAi::RESTED`] if a rest already called this enemy back and it only waits to be
    /// out of every player's sight.
    pub k: u8,
    /// Pattern position (which attack comes next).
    pub r: u8,
    /// Boss phase (0 = not engaged).
    pub phase: u8,
    /// Boss stagger meter (hits taken towards the next stagger).
    pub meter: u8,
    // ---- Protocol v25: mini-bosses ----
    /// Mini-bosses: a second counter (which move comes next).
    pub w: u8,
    /// Mini-bosses: the place of something of theirs that stays (a planted banner, an anchor...).
    pub spot: Option<[f32; 2]>,
}

impl EnemyAi {
    /// `k` of a dead enemy that returns as soon as nobody in its zone can see its home.
    pub const RESTED: u8 = 1;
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

/// Gameplay events, reliable. What a player says goes to the others in the zone, to the zone's
/// simulation or to both (some of it world-wide); the rest only the zone itself says
/// ([`PlayerId::ZONE`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GameEvent {
    /// A player started a slash. `dir` is (x, y) in -1..=1, used for remote VFX.
    Attack {
        dir: [i8; 2],
    },
    /// The zone: an entity died at `pos`; every client rolls its own loot.
    EntityDied {
        entity: EntityId,
        pos: [f32; 2],
        xp: u32,
        /// Seed so effects/loot tables can be deterministic per kill if desired.
        seed: u32,
        /// What it was: it may have become another kind out of the recipient's sight.
        kind: u16,
    },
    /// Cosmetic: a player picked up loot (for a toast/VFX on other screens).
    LootFound {
        rarity: Rarity,
        name: String,
    },
    Chat {
        text: String,
    },
    // ---- Shared combat (protocol v2). Append new variants below; never reorder. ----
    /// A player started a swing. `dir` is (x, y) in -1..=1; `weapon` is a client-side weapon
    /// class id (see `coop_client::logic::coop::weapon_class`), used for remote VFX/SFX.
    AttackStarted {
        dir: [i8; 2],
        weapon: u8,
    },
    /// The zone: outcome of one [`Hit`] of `attacker`'s. Doubles as the acknowledgement of
    /// `(attacker, seq)`. `applied == false` means the hit was ignored
    /// (target already dead); `kill_no` counts deaths of this entity and identifies a kill.
    HitResolved {
        attacker: PlayerId,
        seq: u32,
        entity: EntityId,
        applied: bool,
        damage: i32,
        crit: bool,
        knockback: [f32; 2],
        hp: i32,
        max_hp: i32,
        killed: bool,
        kill_no: u32,
    },
    /// The zone: the number of players enemy HP/damage are currently scaled for.
    EnemyScale {
        players: u8,
    },
    /// Victim-authoritative: the sender's character took damage. `source` is the enemy, if any.
    PlayerHurt {
        amount: i32,
        hp: i32,
        source: Option<EntityId>,
    },
    /// The sender is down (co-op) and can be revived until the bleed-out timer ends.
    PlayerDowned {
        bleed_out: f32,
    },
    /// The sender fully died (bled out, or solo death); respawns at the spawn point.
    PlayerDied,
    /// The sender respawned at the spawn point.
    PlayerRespawned,
    /// The sender started (`active`) or stopped reviving `target`.
    Reviving {
        target: PlayerId,
        active: bool,
    },
    /// The sender finished channelling a revive on `target`; `target`'s own client applies it.
    ReviveRequest {
        target: PlayerId,
    },
    /// The sender was revived by `by`, back up with `hp`.
    PlayerRevived {
        by: PlayerId,
        hp: i32,
    },
    /// Quick ping / emote at a world position (`kind` 0 = "look here", 1 = "help", 2 = "go";
    /// v13 ping wheel: 3 = "loot", 4 = "danger"; unknown kinds show as "look here").
    Ping {
        pos: [f32; 2],
        kind: u8,
    },
    // ---- Zones (protocol v3). Append new variants below; never reorder. ----
    /// Shared state of a prop in the sender's zone (gates, levers, "zone cleared"). The server
    /// keeps the latest state per id for the zone and hands it to newcomers in `ZoneWelcome`.
    /// Chests and loot stay per player and are never sent.
    PropChanged {
        id: String,
        state: u8,
    },
    // ---- Enemy roster (protocol v4). Append new variants below; never reorder. ----
    /// The zone: an enemy started a telegraphed attack (`attack` is a client-side attack id;
    /// `secs` the telegraph length; `aim` the locked target point, if any).
    EnemyTelegraph {
        entity: EntityId,
        attack: u8,
        secs: f32,
        aim: [f32; 2],
    },
    /// The zone: an enemy launched a projectile. Every client simulates it from these initial
    /// conditions; `(sender, seq)` identifies it. `delay` holds it (telegraphed) before it moves.
    ProjectileFired {
        seq: u32,
        owner: EntityId,
        kind: u8,
        pos: [f32; 2],
        vel: [f32; 2],
        delay: f32,
    },
    /// A projectile was destroyed (struck down by a slash, or it hit the sender). `by` is the
    /// sender of the `ProjectileFired` that created it.
    ProjectileGone {
        by: PlayerId,
        seq: u32,
        struck: bool,
    },
    /// The zone: a one-off moment of an enemy's fight (boss intro, phase change, stagger,
    /// summon, reset...). `cue` is a client-side id, `arg` its parameter (e.g. the new phase).
    EnemyCue {
        entity: EntityId,
        cue: u8,
        arg: u8,
    },
    // ---- Abilities and statuses (protocol v5). Append new variants below; never reorder. ----
    /// The sender started an ability (client-side ability id; 0 = the channelled self-heal,
    /// 200+ = weapon-class specials). Everyone shows its telegraph for `windup` seconds, then
    /// replays its effect cosmetically from `pos` / `dir`. Hits ([`Hit`]) and decoys enemies chase
    /// (`Lure`) are sent separately.
    AbilityCast {
        ability: u8,
        pos: [f32; 2],
        dir: [f32; 2],
        windup: f32,
    },
    /// The sender's channel/cast was broken (damage, stagger).
    AbilityCancelled {
        ability: u8,
    },
    /// A support ability (party heal, party buff) went off at `pos`. Every player within
    /// `radius` (as their own client sees it) applies it to themselves (victim-authoritative):
    /// `heal_pct` of their Max HP (+`heal_bonus_pct`), and the status if `status != 255`.
    SupportPulse {
        ability: u8,
        pos: [f32; 2],
        radius: f32,
        heal_pct: i32,
        heal_bonus_pct: i32,
        status: u8,
        secs: f32,
        power: i32,
    },
    /// The sender was healed by `amount` (now at `hp`); `by` is the healer (none = self).
    PlayerHealed {
        amount: i32,
        hp: i32,
        by: Option<PlayerId>,
    },
    // ---- Social (protocol v6). Append new variants below; never reorder. ----
    /// The sender plays an emote (a bubble above their head; `id` is a client-side emote id,
    /// see `coop_client::logic::social::EMOTES`; unknown ids are ignored).
    Emote {
        id: u8,
    },
    /// The sender's public profile for nameplates and the inspect panel: level, chosen title
    /// (`""` = none) and a summary of the equipped gear. Sent on entering a zone, when someone
    /// joins the zone and whenever it changes.
    Profile(PlayerProfile),
    // ---- Zone hazards and world memory (protocol v7). Append new variants below. ----
    /// A shared zone hazard was set off (e.g. a crumbling ledge, by its prop id). Relayed in
    /// the zone, not remembered (hazards reset on their own).
    HazardTriggered {
        id: String,
    },
    /// A party member rested at a shrine/waypoint: every zone's dead enemies come back. Relayed
    /// to the whole world; the server also forgets the snapshots of empty zones.
    WorldRested,
    // ---- Skills (protocol v8). Append new variants below; never reorder. ----
    /// The sender's skill `skill` (client-side skill `num`) reached `level`; their Combat and
    /// Total level after it. Cosmetic: a flourish over the player and a toast.
    SkillLevelUp {
        skill: u8,
        level: u16,
        combat: u16,
        total: u16,
    },
    // ---- Professions (protocol v9). Append new variants below; never reorder. ----
    /// The sender started (`active`) or stopped working resource node `node` (zone object id,
    /// e.g. `hub/node0`); `skill` = the gathering skill's client-side `num`. Every player
    /// harvests their own copy of a node, so this is cosmetic: others animate the gatherer.
    Gathering {
        node: String,
        skill: u8,
        active: bool,
    },
    /// The sender finished a harvest at `node`: `item` x `count` (a small loot pop over them on
    /// other screens), from a rich node or not.
    Gathered {
        node: String,
        item: u16,
        count: u16,
        rich: bool,
    },
    /// A camp-fire feast was cooked at `pos`: every player within `radius` (as their own client
    /// sees it) eats it themselves (victim-authoritative, like `SupportPulse`): consumable
    /// `feast` for `secs` seconds at `power` percent.
    CampFeast {
        feast: u16,
        pos: [f32; 2],
        radius: f32,
        secs: f32,
        power: i32,
    },
    // ---- Quests (protocol v10). Append new variants below; never reorder. ----
    /// The sender opened (`true`) or closed a dialogue with an NPC. Cosmetic: a small
    /// "talking" bubble over them (the world never pauses for it).
    Talking {
        active: bool,
    },
    // ---- Cosmetics (protocol v12). Append new variants below; never reorder. ----
    /// The sender calls a group photo at `pos`: everyone within `radius` (as their own client
    /// sees it) strikes a pose for `secs`; the caller's client saves a screenshot.
    GroupPhoto {
        pos: [f32; 2],
        radius: f32,
        secs: f32,
    },
    // ---- Co-op (protocol v13). Append new variants below; never reorder. ----
    /// Face-to-face trade between the sender and `to` (everyone else ignores it). Each side's
    /// own client moves its own items (see `TradeStep`). Since v14 the relay delivers it to
    /// `to` alone, in whichever zone of the world they are (journal resolution).
    Trade {
        to: PlayerId,
        step: TradeStep,
    },
    /// The zone: state of the world event running in it (sent every couple of seconds and on
    /// every change). `slot` identifies the event (server-clock schedule); `kind` is a client-side id.
    WorldEventState {
        slot: u64,
        kind: u8,
        progress: u16,
        goal: u16,
        participants: u16,
        done: bool,
    },
    /// A participant's progress the zone can't see itself (items gathered from their own copies
    /// of resource nodes during a gathering rush). The zone adds it.
    WorldEventPoints {
        slot: u64,
        amount: u16,
    },
    // ---- Lantern Trials (protocol v15). Append new variants below; never reorder. ----
    /// The trial zone: the shared state of its trial run (sent every couple of seconds, on every
    /// change and when someone enters the zone).
    TrialState(TrialSnap),
    /// A player in a trial zone asks the zone for something only it decides
    /// (`act` is a client-side id: begin the run, take or set down the lantern, ...; `arg` its
    /// parameter, `pos` where the sender stands).
    TrialAct {
        act: u8,
        arg: u32,
        pos: [f32; 2],
    },
    /// A trial run's public notice for the whole world (the hub lists open trials): its zone,
    /// client-side kind and phase, how many are inside. Relayed to every zone, like chat.
    TrialNotice {
        zone: String,
        kind: u8,
        phase: u8,
        players: u8,
    },
    // ---- Lodgings (protocol v16). Append new variants below; never reorder. ----
    /// Personal rooms (docs/LODGINGS.md). With `to` the relay delivers it to that player alone,
    /// in whichever zone of the world they are (like `Trade`): a knock on a door, an answer, a
    /// guest-book note, an admire. Without `to` it is relayed in the sender's zone (the owner's
    /// live layout to everyone in the room). The relay does not look inside; receivers bound
    /// and validate everything (`coop_client::logic::lodging::wire`).
    Lodging {
        to: Option<PlayerId>,
        msg: LodgingMsg,
    },
    // ---- Developer tools (protocol v17). Append new variants below; never reorder. ----
    /// A console command for the sender's zone (spawn an enemy, start a world event;
    /// docs/DEVTOOLS.md): one short line of the few commands about the zone. Refused if the
    /// sender may not use the developer tools. From the zone: what became of it.
    Dev {
        line: String,
    },
    // ---- Ranged combat (protocol v18). Append new variants below; never reorder. ----
    /// The sender loosed a shot. Every client in the zone flies the same shot from these initial
    /// conditions (`coop_client::logic::ranged`); only the sender's client tests it against foes
    /// (its hits follow as [`Hit`]). `seq` counts the sender's shots.
    /// `shot`: weapon class id as in `AttackStarted`, top bit = a full-draw special. `aim` is the
    /// pose (`PlayerState::aim`) it was loosed in.
    ShotLoosed {
        seq: u32,
        shot: u8,
        pos: [f32; 2],
        vel: [f32; 2],
        aim: u8,
    },
    /// One of the sender's shots ended before its flight would have (it struck a foe, a shield, an
    /// enemy projectile...), at `pos`. `how`: client-side id of what it met.
    ShotEnded {
        seq: u32,
        pos: [f32; 2],
        how: u8,
    },
    // ---- Companions (protocol v19). Append new variants below; never reorder. ----
    /// The sender's companion does something others can't tell from the sender's own state
    /// (`act`: client-side id, `coop_client::logic::companion::Act`: petted, called...).
    /// Cosmetic; relayed in the zone. Who it is and what it looks like is in the sender's
    /// `Appearance::style`.
    Companion {
        act: u8,
    },
    // ---- Instruments (protocol v21). Append new variants below; never reorder. ----
    /// Playing music (`docs/INSTRUMENTS.md`). With `to` it is delivered to that player alone, in
    /// any zone (a tune given); without, to the sender's zone. The relay looks at nothing else.
    Music {
        to: Option<PlayerId>,
        msg: MusicMsg,
    },
    // ---- Magic (protocol v24). Append new variants below; never reorder. ----
    /// The sender cast with a focus (`coop_client::logic::magic`, docs/MAGIC.md). `cast`: weapon
    /// class id as in `AttackStarted`; top bit = the special (everything they had lit goes up;
    /// `vel[0]` = its strength 0..1). Otherwise a needle or a coal leaves `pos` with `vel`: every
    /// client flies it, only the sender's tests it against foes. `seq` counts the sender's casts.
    FocusCast {
        seq: u32,
        cast: u8,
        pos: [f32; 2],
        vel: [f32; 2],
    },
    /// What became of the sender's cast `seq`, at `pos`, on `entity` if any (`how`: client-side
    /// id: gone, a smoulder on the ground, a knot on a foe...).
    FocusLit {
        seq: u32,
        pos: [f32; 2],
        entity: Option<EntityId>,
        how: u8,
    },
    // ---- Deeds (protocol v30). Append new variants below; never reorder. ----
    /// The sender finished a step of one of the game's big deeds (docs/DEEDS.md; `deed`: its number,
    /// `step` from 0). Relayed world-wide, like chat. News only: the receiver has the name and says
    /// nothing for a number it doesn't know, a small deed, or too many in a minute.
    DeedDone {
        deed: u16,
        step: u8,
    },
    // ---- Duels (protocol v30). Append new variants below; never reorder. ----
    /// A friendly duel (docs/DUELS.md). With `to` it is delivered to that player alone, in any zone
    /// (asking, answering); without, to the sender's zone (the two fighters' state and blows, which
    /// everybody watching sees).
    Duel {
        to: Option<PlayerId>,
        msg: crate::duel::DuelMsg,
    },
    // ---- The server simulates the zones (protocol v31). Append new variants below. ----
    /// A blow of the sender's on a foe, for whoever simulates the zone.
    Hit(Hit),
    /// A decoy of the sender's stands now: foes within `radius` go for it.
    Lure {
        pos: [f32; 2],
        radius: f32,
        secs: f32,
        /// Only ordinary foes heed it.
        small: bool,
    },
    /// What the zone has to know of the sender's game has changed.
    Visits(Visitor),
    // ---- Old Fathom (protocol v32, docs/OLD_FATHOM.md). Append new variants below; never reorder. ----
    /// The landing's zone: how the fight with the giant stands (on every change of what it does, every couple
    /// of seconds, and when somebody comes).
    GiantState(Box<GiantSnap>),
    /// A player at the landing asks its zone for something only it decides (`act`: client-side id: call it,
    /// ring the bell, take, set down or bring a lantern, turn a winch; `arg` its parameter, `pos` where
    /// the sender stands).
    GiantAct {
        act: u8,
        arg: u32,
        pos: [f32; 2],
    },
    /// The giant was called, or a fight with it goes on or is over: told to the whole world, like chat.
    /// `stage` as in [`GiantSnap`], `secs` until it comes, or how long the fight has gone on; `players` at the landing,
    /// `slot` as in [`GiantSnap`].
    GiantNotice {
        stage: u8,
        secs: u16,
        players: u8,
        slot: u64,
    },
    // ---- The Dead Mile (protocol v33, docs/LAMP_CART.md). Append new variants below; never reorder. ----
    /// The road's zone: how the journey with the lamp cart stands (on every change, every second, and when somebody
    /// comes).
    HaulState(Box<HaulSnap>),
    /// A player on the road asks its zone for something only it decides (`act`: client-side id: push, turn, take, set down, let
    /// go, ring the cart's bell; `arg` its parameter, `pos` where the sender stands).
    HaulAct {
        act: u8,
        arg: u32,
        pos: [f32; 2],
    },
    /// A journey is under way or over: told to the whole world, like chat. Its zone, `stage` as in [`HaulSnap`], how much of the road
    /// is behind it (percent), and how many are on it.
    HaulNotice {
        zone: String,
        stage: u8,
        way: u8,
        players: u8,
    },
    // ---- Lamps of one's own (protocol v33, docs/OWN_LAMPS.md). Append new variants below; never reorder. ----
    /// The sender does something about the dead lamp post `post` (`what`: client-side id: pour, strike, cut, sit, rouse,
    /// clear, name; carry, which only the others' screens care for; `arg` its parameter). How it stands is the prop `lamp/<post>`.
    LampWork {
        post: u8,
        what: u8,
        arg: u8,
    },
}

/// One blow on a foe: what only the attacker's game knows. Answered by `HitResolved`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    /// The attacker's count, from 1. (0 in a `HitResolved`: harm over time of a status they put there.)
    pub seq: u32,
    pub entity: EntityId,
    pub damage: i32,
    pub crit: bool,
    pub knockback: [f32; 2],
    /// Milliseconds the foe is held still (hit-stop).
    pub hold_ms: u8,
    /// Struck from afar.
    pub shooter: Option<Shooter>,
    pub status: Option<HitStatus>,
    pub limn: Option<Limn>,
    /// It takes a limning off the foe.
    pub strikes: bool,
}

/// Where somebody stands who fights from afar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shooter {
    pub from: [f32; 2],
    pub stagger_pct: u8,
}

/// A status a blow leaves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HitStatus {
    pub status: u8,
    pub secs: f32,
    pub power: i32,
    pub stacks: u8,
}

/// A blow leaves the foe limned.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Limn {
    pub secs: f32,
    /// Percent more, from relics.
    pub more: u8,
}

/// A foe's shot in the air, for whoever comes in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShotSnap {
    pub seq: u32,
    pub owner: EntityId,
    pub kind: u8,
    /// As it was fired.
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub delay: f32,
    /// Seconds since then.
    pub age: f32,
}

/// How a world event stands (the fields of `GameEvent::WorldEventState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventSnap {
    pub slot: u64,
    pub kind: u8,
    pub progress: u16,
    pub goal: u16,
    pub participants: u16,
    pub done: bool,
}

/// Most notes one [`MusicMsg::Notes`] carries.
pub const MUSIC_MAX_NOTES: usize = 32;
/// Most presses and releases of a tune given away.
pub const MUSIC_MAX_TUNE: usize = 400;

/// What musicians tell each other (`GameEvent::Music`). Append only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MusicMsg {
    /// The instrument in the sender's hands (client-side number; 0: put away, every note ends).
    /// Said on every change, and again when someone comes into the zone.
    Hold { instrument: u8 },
    /// What the sender played since the last batch (at most every 80 ms). `at`: the low 32 bits
    /// of the server's clock (ms) when this was sent. `beat`: the tempo it was played to
    /// (0 = none): then everyone hears it exactly one bar later, else after a short fixed delay.
    Notes {
        at: u32,
        beat: u8,
        notes: Vec<MusicNote>,
    },
    /// The zone's beat as the sender knows it: tempo (0 = off), when it was set (as `at`) and by
    /// whom. The newest wins.
    Beat { tempo: u8, set: u32, by: PlayerId },
    /// The written tune the sender plays to the beat (client-side number; 0 = none any more) and
    /// the bar it began at (counted from the server clock's zero at that tempo), so others can
    /// join in at the same place.
    Tune { tune: u16, bar: u32 },
    /// A tune of the sender's own, for `to` to keep.
    Give(MusicTune),
}

/// One press or release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicNote {
    /// Milliseconds before the batch was sent.
    pub ago: u8,
    /// Semitones above the instrument's lowest note (a drum: its stroke); bit 7: released.
    pub key: u8,
}

/// A recorded tune.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MusicTune {
    pub name: String,
    /// Who made it.
    pub by: String,
    pub instrument: u8,
    /// (Hundredths of a second from its start, key as in [`MusicNote`]).
    pub notes: Vec<(u16, u8)>,
}

/// Most furnishings a layout carries (`LodgingLayout::items`); receivers drop the rest.
pub const LODGING_MAX_ITEMS: usize = 64;
/// Most trophies a layout carries.
pub const LODGING_MAX_TROPHIES: usize = 96;
/// Most item ids one display furnishing (weapon rack, relic shelf) shows.
pub const LODGING_MAX_SHOWN: usize = 4;
/// Longest text a furnishing carries (a mannequin's outfit code), in bytes.
pub const LODGING_MAX_TEXT: usize = 96;
/// Longest guest-book note, in characters.
pub const LODGING_MAX_NOTE: usize = 80;

/// One message about a lodging (`GameEvent::Lodging`, protocol v16). Append only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LodgingMsg {
    /// A visitor asks to come in (to the owner). The owner answers `Layout` or `Refused`.
    Knock,
    /// The owner's room as arranged: to a knocker, to the room on every change (rate-limited)
    /// and when someone enters it.
    Layout(LodgingLayout),
    /// The owner's door is not open to the knocker (client-side reason id: closed, party only).
    Refused { reason: u8 },
    /// A visitor signs the owner's guest book (to the owner).
    Note { text: String },
    /// A visitor admires the room (to the owner); `day` is the visitor's day number.
    Admire { day: u32 },
    /// The owner's answer to `Admire`: counted (both get the reward) or not (already today).
    Admired { ok: bool },
}

/// A lodging as its owner arranged it (`LodgingMsg::Layout`). Everything is a client-side id;
/// receivers clamp counts and positions and skip what they don't know.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LodgingLayout {
    /// Counts the owner's changes (newer wins).
    pub rev: u32,
    /// Door setting: 0 open, 1 party only, 2 closed.
    pub door: u8,
    /// Wall style, floor style, lighting mood, music-box track (0 = none).
    pub wall: u8,
    pub floor: u8,
    pub mood: u8,
    pub music: u8,
    /// The owner's companion (resting on a companion bed), 0 = none.
    pub companion: u8,
    pub items: Vec<LodgingItem>,
    /// Trophies the owner has earned (client-side ids).
    pub trophies: Vec<u16>,
}

/// One placed furnishing: catalogue id, grid cell of its bottom-left corner, flags (bit 0
/// flipped, bit 1 turned), item ids it displays, text it shows (a mannequin's outfit code).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LodgingItem {
    pub id: u16,
    pub x: u8,
    pub y: u8,
    pub flags: u8,
    pub shown: Vec<u16>,
    pub text: String,
}

/// What one hand of the giant does ([`GiantSnap`]).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct GiantHand {
    /// Client-side id of the move.
    pub does: u8,
    /// Counts its moves: another number is another move, begun `t` seconds ago, that takes `len`.
    pub no: u16,
    pub t: f32,
    pub len: f32,
    /// Where it was when the move began, and where it goes (world px).
    pub from: f32,
    pub to: f32,
}

/// A lost lantern at the landing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GiantLantern {
    pub id: u8,
    /// Its feet, while nobody carries it.
    pub at: [f32; 2],
    pub by: Option<PlayerId>,
}

/// How the fight with the giant stands (`GameEvent::GiantState`, protocol v32; rules: `coop_sim::giant`). The health of
/// its parts is in the snapshots of the zone's foes, like any foe's.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GiantSnap {
    /// 0 = nobody has called it, 1 = it is on its way, 2 = it comes up, 3 to 5 = the parts of the fight,
    /// 6 = it lets go, 7 = it goes without that.
    pub stage: u8,
    /// Seconds in the stage (1: until it is here), and of the whole fight.
    pub t: f32,
    pub secs: f32,
    /// This fight's number: Unix seconds of when it was called. What a game was paid for goes by it.
    pub fight: u64,
    /// Who called it: they have paid (`None`: it came by the clock); and the last of its times by the clock at which it did.
    pub by: Option<PlayerId>,
    pub slot: u64,
    /// For how many players it is scaled, in tenths.
    pub crew: u16,
    /// The Low Lamp: its flame (0 to 100), lanterns brought since it last flared, how many it takes, and
    /// tenths of a second it still flares.
    pub flame: u8,
    pub fed: u8,
    pub need: u8,
    pub flare: u8,
    /// Left and right.
    pub hands: [GiantHand; 2],
    pub head: GiantHand,
    /// How far each winch is home (percent), and how many turn it.
    pub winch: [u8; 2],
    pub turning: [u8; 2],
    /// Bit mask of its parts that can't be got at for a moment.
    pub shut: u8,
    pub lanterns: Vec<GiantLantern>,
}

/// Something on the road that is carried, or lies where somebody let go of it ([`HaulSnap`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HaulLoad {
    pub id: u8,
    /// Client-side id: a can of oil, a plank.
    pub kind: u8,
    /// Its feet, while nobody carries it (else where the zone last saw its bearer).
    pub at: [f32; 2],
    pub by: Option<PlayerId>,
}

/// How the journey with the lamp cart stands (`GameEvent::HaulState`, protocol v33; rules: `coop_sim::haul`). The road itself
/// follows from the zone's id.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HaulSnap {
    /// 0 = she waits at the start, 1 = on the way, 2 = there, 3 = lost.
    pub stage: u8,
    /// Seconds on the way (those at the rest don't count).
    pub secs: f32,
    /// The cart: how far along the road (world px), how fast (px/s), and how high its cage hangs (px over the pit).
    pub x: f32,
    pub v: f32,
    pub lift: f32,
    /// Oil in the lamp, and the cold on it, 0 to 100 each.
    pub oil: f32,
    pub cold: f32,
    /// Stops of the road that are done with: the next one to keep the cart is number `stop`.
    pub stop: u8,
    /// How far what the next stop wants has come, in its own count (planks laid, cans poured, foes of its wave that stand yet).
    pub count: u8,
    /// By the road's numbering: how far each winch is home (percent), or how many tenths of a second a shutter stays shut.
    pub works: Vec<u16>,
    /// The same, for each place things are taken from: seconds until there is another one.
    pub spots: Vec<u8>,
    /// Bit mask of the waylamps that burn.
    pub lamps: u32,
    pub loads: Vec<HaulLoad>,
    /// Who has a shoulder to the cart; who turns which work.
    pub push: Vec<PlayerId>,
    pub turn: Vec<(PlayerId, u8)>,
    /// Foes that hang on to the cart.
    pub hang: u8,
    pub falls: u16,
    /// Most players there were at once.
    pub party: u8,
}

/// Shared state of a Lantern Trial run (`GameEvent::TrialState`, protocol v15), owned by the
/// trial zone's simulation. One shape for every trial kind; fields a kind doesn't use stay at
/// their defaults (see `coop_client::logic::trials`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TrialSnap {
    /// Client-side trial kind id.
    pub kind: u8,
    /// 0 = waiting in the antechamber, 1 = counting down, 2 = running, 3 = done.
    pub phase: u8,
    /// Seconds: countdown left (phase 1), run time so far (2), final run time (3).
    pub secs: f32,
    /// Times a party member went down or died during the run.
    pub falls: u16,
    /// Most players seen in the trial zone during the run.
    pub party: u8,
    /// Who carries the trial's lantern (lantern trial), if anyone.
    pub carrier: Option<PlayerId>,
    /// Where the lantern rests when nobody carries it (feet, world px).
    pub item: [f32; 2],
    /// The lantern's flame, 0..=100 (lantern trial).
    pub meter: u8,
    /// Bit mask: locks opened (plates), groups cleared (linked foes), lantern delivered.
    pub open: u32,
    /// Per-mechanic timers in milliseconds (plate latches, linked-group windows).
    pub timers: Vec<u16>,
    /// Stage of the run (the wave of the linked-foes trial).
    pub stage: u8,
    /// Players the current stage was built for (linked foes: tether size and count).
    pub size: u8,
    /// Run time (s) at which the current stage starts (linked foes: the next wave).
    pub stage_at: f32,
    /// Mechanic mistakes so far (plate latches that ran out, linked foes that rose again).
    pub misses: u16,
}

/// One step of a face-to-face trade (`GameEvent::Trade`, protocol v13). Append only.
///
/// Flow: `Request` -> `Accept` opens both windows; each side sends `Offer` whenever its
/// offer changes (`rev` counts its changes); `Ready { rev, peer_rev }` locks the sender's
/// offer and agrees to exactly that pair of offers; a client that holds its own and the
/// peer's matching `Ready` commits its half at once (removes what it gave, adds what it
/// got, saves) and sends `Done`. `Cancel` (or leaving the zone) ends it uncommitted.
/// (Since v14 the commit goes through `Prepared` / `Sync`, or, in a world the server keeps,
/// through the server: `ReadyByServer`.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TradeStep {
    Request,
    Accept,
    Decline,
    /// The sender's whole offer: items (client-side item JSON, at most 8) and coins.
    Offer {
        rev: u16,
        items: Vec<String>,
        coins: u32,
    },
    Ready {
        rev: u16,
        peer_rev: u16,
    },
    Cancel,
    Done,
    // ---- Protocol v14: crash-safe commit (`logic/trade.rs` journal). Append below. ----
    /// The sender moved what it gives into its persisted trade journal (escrow) for the agreed
    /// offers; `nonce` names its journal entry. A side commits (takes what it gets) only once
    /// it is prepared itself and has heard the peer is prepared (or committed).
    Prepared {
        nonce: u64,
    },
    /// Journal state of the sender's entry `mine` for the trade whose peer entry is `yours`
    /// (0 = unknown): 0 = no such trade (never prepared / aborted / finished), 1 = prepared,
    /// 2 = committed. Sent after committing and to resolve trades a dropped connection left
    /// half-done (`reply` = answer to a `Sync`, never answered itself). Routed to `to` in any
    /// zone of the world.
    Sync {
        mine: u64,
        yours: u64,
        state: u8,
        reply: bool,
    },
    // ---- Protocol v22: trades settled by a server that keeps the world. Append below. ----
    /// `Ready`, and more: the sender can hand its half to the server (`StoreOp::Trade`). When
    /// both sides' last word for the agreed offers is this one, both do, and the two `nonce`s
    /// (new with every message) make the trade's number. Otherwise `Prepared` / `Sync` it is.
    ReadyByServer {
        rev: u16,
        peer_rev: u16,
        nonce: u64,
    },
}

/// Public profile of a player (`GameEvent::Profile`, protocol v6). Cosmetic only.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlayerProfile {
    /// Combat level.
    pub level: u16,
    /// Display title under the nameplate (`""` = none).
    pub title: String,
    pub gear: Vec<GearInfo>,
    // ---- Protocol v8: skills ----
    /// Total level (sum of every skill level).
    pub total_level: u16,
    /// Highest skills: (client-side skill `num`, level), best first (a few).
    pub top_skills: Vec<(u8, u16)>,
    // ---- Protocol v30: friendly duels ----
    /// Duels fought to an end, and how many of them were won.
    pub duels: u32,
    pub duels_won: u32,
}

/// One equipped item as shown on the inspect panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GearInfo {
    pub slot: crate::items::EquipSlot,
    /// Client-side item definition id (icons).
    pub def: u16,
    pub rarity: Rarity,
    pub level: u16,
    /// Display name with affixes / upgrades, as the owner sees it.
    pub name: String,
}

/// One player's presence in a world: which zone they are in. Sent to everyone in the world
/// (all zones) for the party list, the world map and "travel to ally".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyMember {
    pub id: PlayerId,
    pub name: String,
    /// Normalised zone id (`""` until the client sent its first `SetZone`).
    pub zone: String,
    // ---- Protocol v22: stored worlds ----
    /// Who they are across visits ([`PublicId::NONE`]: a client that sent no key).
    pub who: PublicId,
}

/// Server's answer to `SetZone`: the zone you are now in. Zone-scoped traffic (player states,
/// entity snapshots, gameplay events, joins/leaves) only flows between players in the same zone of a
/// world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneWelcome {
    pub zone: String,
    /// Everyone else in this zone.
    pub players: Vec<PlayerInfo>,
    /// Its entities as they stand.
    pub entities: Vec<EntityState>,
    /// Shared prop states of this zone (`GameEvent::PropChanged`), sorted by id.
    pub props: Vec<(String, u8)>,
    // ---- Protocol v22: stored worlds ----
    /// A random number of this zone's current population: new when the zone is first visited
    /// and when a rest renews it while empty, else the same for everyone and across restarts.
    /// Whatever a client rolls for the zone's foes (elites, rare ones) starts from it.
    pub seed: u64,
    // ---- Protocol v31: the server simulates the zones ----
    /// How many players its foes are scaled for.
    pub scale: u8,
    /// Shots of foes in the air.
    pub shots: Vec<ShotSnap>,
    pub trial: Option<TrialSnap>,
    pub event: Option<EventSnap>,
    /// An abandoned trial: it can't go on. (Whoever is in one when it breaks gets another welcome that says so.)
    pub stale: bool,
    // ---- Protocol v32 ----
    /// The giant at the landing.
    pub giant: Option<Box<GiantSnap>>,
    // ---- Protocol v33 ----
    /// The lamp cart on its road.
    pub haul: Option<Box<HaulSnap>>,
    /// The lamps players built here.
    pub lamps: Box<[Lamp]>,
}

/// Server's answer to a successful `Hello`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub your_id: PlayerId,
    /// Normalised world code actually joined.
    pub world: String,
    /// Everyone already present (excluding you).
    pub players: Vec<PlayerInfo>,
    /// Protocol v11: the server's clock (Unix seconds) when it sent this. Clients seed daily
    /// rotations (shop stock, bounties) from it, so a party agrees on "today" whatever their
    /// own clocks and time zones say.
    pub server_time: u64,
    // ---- Protocol v22: stored worlds ----
    /// Whether the server keeps this world.
    pub store: StoreInfo,
    /// Who you are in this world, to everybody else.
    pub who: PublicId,
    // ---- `secure.rs` ----
    /// Which server and which world this is, signed for this connection. `None`: nothing is kept
    /// here, or the player joined without a key.
    pub proof: Option<Box<HostProof>>,
    // ---- After protocol v28: darker worlds (docs/DUSK.md) ----
    /// How dark this world is, 0 (as usual) to [`crate::store::MAX_DUSK`].
    pub dusk: u8,
    // ---- Protocol v31 ----
    /// You may use the developer tools here (`ServerMsg::DevTools` when that changes).
    pub dev: bool,
}

/// Why a world stays as dark as it is ([`ServerMsg::DuskRefused`]). Append only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuskRefusal {
    /// Only whoever made the world may, and nobody in a world without a founder.
    NotYours,
    /// `name` is in a fight.
    Fight { name: String },
    /// The server doesn't keep this world now, so it couldn't remember.
    NotKept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    VersionMismatch {
        server: u16,
    },
    NotJoined,
    // ---- Protocol v22 ----
    /// The world has a password: none was given, or another one (`given`).
    Password {
        given: bool,
    },
    // ---- After protocol v24 ----
    /// The world doesn't exist, and the server has made as many new ones lately as it may.
    NewWorlds,
    /// `Identity::binding` isn't what this way into the server takes (`secure.rs`).
    WrongWay,
    // ---- After protocol v26: worlds hosted from inside the game ----
    /// As many guests are in the hosted world as its host lets in.
    ServerFull,
    /// The host has removed this player. Also comes in the middle of a session (with a tag, like
    /// everything then), right before the server closes the connection.
    Removed,
    // ---- After protocol v28: darker worlds ----
    /// The world is darker than the player said they would enter (`Identity::dusk`): `step`.
    Darker {
        step: u8,
    },
}

/// Client → server. `Hello`, `WhichWorld` and `Proof` keep their number for good: what another
/// version says first is understood by it. So does whatever stands before them: a message that is no
/// longer sent leaves a `GoneN` in its place (N: its number), which means nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMsg {
    /// First message on a connection. Joins (creating if needed) `world`.
    Hello {
        version: u16,
        name: String,
        world: String,
        appearance: Appearance,
        // ---- Protocol v22 ----
        who: Identity,
    },
    /// Own character snapshot (latest-wins).
    State(PlayerState),
    /// (Until v31: foes, from the player whose game ran them.)
    Gone2,
    /// Reliable gameplay event for everyone else in the world.
    Event(GameEvent),
    /// Appearance/equipment changed (reliable).
    SetAppearance(Appearance),
    /// Clean leave. Closing the socket has the same effect.
    Leave,
    // ---- Protocol v3 ----
    /// Move to another zone of the same world on this connection (in-place; no reconnect).
    /// Answered with `ServerMsg::ZoneWelcome`. Clients start in zone `""`.
    SetZone { zone: String, visitor: Visitor },
    // ---- Protocol v21 ----
    /// Asks for the server's clock (`ServerMsg::Clock`); `sent` comes back untouched.
    Clock { sent: f64 },
    // ---- Protocol v22: stored worlds (`store.rs`, docs/WORLD_STORE.md) ----
    /// Hand goods to the server, take or move them. Answered with `ServerMsg::StoreAnswer` once
    /// it is on the server's disk; not at all while the world isn't kept (ask again later).
    Store(StoreReq),
    /// The goods of these deliveries are in the sender's *saved* character. Answered with
    /// `ServerMsg::DeliveriesDone`.
    StoreConfirm { ids: Vec<u64> },
    /// Look into a place: answered with `ServerMsg::Shelf` now and, with `watch`, on every
    /// change until the next `StoreLook` for it without. (Your own waiting parcels are always
    /// watched.)
    StoreLook { place: Place, watch: bool },
    /// (Until v31: something for the player whose game would run the zone next.)
    Gone11,
    /// Your lodging as it is now, for visitors while you are away. Sent on joining and when a
    /// change has settled.
    KeepLodging(LodgingLayout),
    /// Knock at the lodging of a player who isn't here; answered with
    /// `ServerMsg::StoredLodging`.
    KnockStored { owner: PublicId },
    /// Who belongs to this world? Answered with `ServerMsg::WorldPage`.
    AskWorld,
    /// The answer to `ServerMsg::Prove`, right after the `Hello`.
    Proof(Proof),
    // ---- Protocol v23: the market and the chest (`market.rs`) ----
    /// Look at the market: answered with `ServerMsg::Market` now and, with `watch`, on every
    /// change until the next `MarketLook` without.
    MarketLook { watch: bool },
    /// Who did what at the friends' chest: answered with `ServerMsg::ChestLog`. (Its contents:
    /// `StoreLook` at [`crate::market::chest`]; who watches those also gets the log on every change.)
    ChestLook,
    // ---- Protocol v26 ----
    /// Gives this world, which its founder (the sender) made without one, a password. Not in the
    /// `Hello`: that says what was typed for the server at that address, which may have led us on
    /// to this one. Answered with a new `ServerMsg::WorldPage`.
    LockWorld { password: WorldPassword },
    // ---- After protocol v26: worlds hosted from inside the game ----
    /// Which world is here? May come once, before the `Hello`, from somebody who has only a join
    /// code. Answered without a tag by `ServerMsg::TheWorld`; the `Hello` follows on the same
    /// connection. (Like the `Hello`, never moves and has the version first: `hello_version`.)
    WhichWorld { version: u16 },
    // ---- After protocol v28: darker worlds (docs/DUSK.md) ----
    /// The world's founder: make it this dark. Answered with `ServerMsg::Dusk` to everybody, or
    /// `ServerMsg::DuskRefused` to the sender.
    SetDusk { step: u8 },
    /// The sender is in a fight now, or no longer. Sent when it changes.
    Fighting(bool),
    // ---- Protocol v31 ----
    /// The sender used the developer tools in a way that only touches their own character. (Commands
    /// for the zone are `GameEvent::Dev`; the server sees those itself.)
    DevUsed,
    // ---- Protocol v33: lamps of one's own (`lamps.rs`, docs/OWN_LAMPS.md) ----
    /// At a post of the sender's zone. Answered with `ServerMsg::LampNow` to everybody there, or
    /// `ServerMsg::LampNo` to the sender.
    Lamp { post: u8, act: LampAct },
    /// Which lamps in this world are the sender's? Answered with `ServerMsg::MyLamps`.
    MyLamps,
}

/// Server → client. `Welcome`, `Rejected`, `Prove` and `TheWorld` keep their number for good, with
/// `GoneN` in the places of messages that are no more (as in [`ClientMsg`]).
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
    /// The foes of your zone.
    EntityStates {
        states: Vec<EntityState>,
    },
    Event {
        from: PlayerId,
        event: GameEvent,
    },
    /// (Until v31: another player's game runs the zone.)
    Gone8,
    // ---- Protocol v3 ----
    /// You entered a zone (answer to `SetZone`).
    ZoneWelcome(ZoneWelcome),
    /// Everyone in the world and their zone; re-sent to the whole world whenever someone joins,
    /// leaves or changes zone.
    Party {
        members: Vec<PartyMember>,
    },
    // ---- Protocol v13 ----
    /// Several encoded `ServerMsg` frames in one (the server bundles the latest-wins
    /// snapshots it flushes together: fewer WebSocket messages for big parties). Never
    /// nested; decode each frame as a `ServerMsg` in order.
    Bundle {
        frames: Vec<Vec<u8>>,
    },
    // ---- Protocol v21 ----
    /// Answer to `ClientMsg::Clock`: the server's clock (Unix milliseconds) when it answered.
    Clock {
        sent: f64,
        server_ms: u64,
    },
    // ---- Protocol v22: stored worlds (`store.rs`, docs/WORLD_STORE.md) ----
    /// The final answer to the request `id`.
    StoreAnswer {
        id: u64,
        answer: StoreAnswer,
    },
    /// Goods for you: save them, then `ClientMsg::StoreConfirm`. Comes again on every join
    /// until then.
    Delivery(Delivery),
    /// The server has forgotten these deliveries for good; so may you.
    DeliveriesDone {
        ids: Vec<u64>,
    },
    /// What lies in a place.
    Shelf {
        place: Place,
        held: Vec<Held>,
    },
    /// The state of the store changed (the disk filled up, or works again). On
    /// `StoreState::Kept`, send unanswered requests again.
    StoreChanged(StoreInfo),
    /// (Until v31: as `ClientMsg::Gone11`.)
    Gone18,
    /// The stored lodging of `owner`; `None` with the reason (as `LodgingMsg::Refused`) if its
    /// door isn't open to you, 255 if there is none.
    StoredLodging {
        owner: PublicId,
        name: String,
        layout: Option<LodgingLayout>,
        reason: u8,
    },
    WorldPage(WorldPage),
    /// To a `Hello` with a key, before anything else: sign both and send `ClientMsg::Proof`. All
    /// frames after that carry a tag (`secure.rs`). `session`: this server's key for this one
    /// connection.
    Prove {
        nonce: [u8; 32],
        session: [u8; 32],
    },
    // ---- Protocol v23: the market and the chest (`market.rs`) ----
    Market(MarketView),
    /// Something of yours was sold, or (on joining) had been sold while you were away.
    MarketNews(MarketNews),
    /// Newest first.
    ChestLog {
        lines: Vec<ChestLine>,
    },
    // ---- After protocol v26: worlds hosted from inside the game ----
    /// Answer to `ClientMsg::WhichWorld`. `code`: the only world here, or empty if there are many
    /// and the player has to name one. `host`: the name of whoever hosts it, or empty.
    TheWorld {
        code: String,
        host: String,
    },
    // ---- After protocol v28: darker worlds (docs/DUSK.md) ----
    /// `by` has made the world this dark. Every zone's foes start over.
    Dusk {
        step: u8,
        by: String,
    },
    DuskRefused(DuskRefusal),
    // ---- Protocol v31 ----
    /// You may use the developer tools in this world from now on, or no longer.
    DevTools {
        allowed: bool,
    },
    /// Somebody uses the developer tools. Once for each player and a while.
    DevUsed {
        id: PlayerId,
        name: String,
    },
    // ---- Protocol v33: lamps of one's own (`lamps.rs`, docs/OWN_LAMPS.md) ----
    /// What stands at a post of your zone now (`None`: nothing burns there any more). `by`: who saw to it.
    LampNow {
        post: u8,
        lamp: Option<Lamp>,
        by: PlayerId,
    },
    /// What you asked for at a post can't be.
    LampNo {
        post: u8,
        why: LampNo,
    },
    /// Your lamps in this world.
    MyLamps {
        lamps: Vec<LampLine>,
    },
}

impl ClientMsg {
    /// Whether the server may coalesce this message (latest-wins) instead of queueing it.
    pub fn is_state(&self) -> bool {
        matches!(self, ClientMsg::State(_))
    }
}
