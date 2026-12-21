# Architecture

## Goals that shape it

- **Seamless drop-in/drop-out co-op**, no lobby, no player cap: join a running world at any time.
- **Cheating is not a concern**: the server is a relay, not a referee. This keeps it tiny, cheap to
  host, and game-logic-free (gameplay changes never require server changes).
- **Combat feel first**: your own character must never wait on the network. Every client simulates
  its own character locally with zero input latency.

## Crates

| Crate | Kind | Role |
| --- | --- | --- |
| `coop-protocol` | lib | Message enums, ids, `Appearance`, items/stats, postcard codec, `PROTOCOL_VERSION` |
| `coop-server` | lib + bin | tokio + tokio-tungstenite relay; `serve(listener, shutdown)` is reusable in tests |
| `coop-client` | cdylib + rlib | gdext extension. `logic/` and `net.rs` are engine-free and unit-tested; `nodes/` are thin Godot classes |

## Transport and encoding

- WebSocket (binary frames) over TCP; one message per frame, encoded with **postcard** (a player
  snapshot is ~30 bytes). WebSocket keeps the door open for a browser build later.
- First client message must be `Hello { version, name, world, appearance }`. A version mismatch
  gets `Rejected(VersionMismatch)` and the socket is closed. Bump `PROTOCOL_VERSION` on any
  incompatible wire change.

### Two delivery classes on one socket

TCP is reliable and ordered, so "unreliable" traffic is emulated by **coalescing**:

- **Reliable** (joins/leaves, events, appearance, authority changes): queued in order, never
  dropped. A client whose reliable backlog exceeds 8192 frames is disconnected.
- **State** (`PlayerState`, `EntityStates`): stored per recipient in a latest-wins slot keyed by
  source player (plus one slot for the entity snapshot). If a recipient is slow, older undelivered
  snapshots are overwritten, so lag never accumulates. Reliable frames are flushed before state
  frames in each write batch, so e.g. a `PlayerJoined` always precedes that player's first state.

The client mirrors this: reliable messages go through an unbounded queue; own state and entity
snapshots go through `tokio::sync::watch` channels (latest-wins).

Send rates: player state 20 Hz, entity snapshot 15 Hz (authority only). Remote characters and
non-authority enemies are rendered ~100 ms in the past and interpolated
(`logic::interp::InterpBuffer`), with short extrapolation when packets are late.

## Worlds and drop-in

- A **world** is keyed by a normalised join code (`"My World!"` → `my-world`; empty → `public`).
  It is created on first join and dropped when the last player leaves.
- On join the server, under one lock:
  1. assigns a fresh `PlayerId` (monotonic, never reused while the server runs);
  2. sends the newcomer `Welcome { your_id, world, authority, players, entities }`, where `players`
     holds each present player's name, appearance and **last reported state**, and `entities` is
     the last enemy snapshot from the authority, so the newcomer sees everyone in place on the
     first frame;
  3. broadcasts `PlayerJoined` to everyone else.
- Leaving (clean `Leave` or socket drop): the player is removed, any undelivered snapshot from
  them is purged from other outboxes, and `PlayerLeft` is broadcast.
- The client's character (look, level, bag, equipment) is **saved locally** and sent on join, so
  a character moves freely between worlds and servers.
- **Zones are relay worlds.** The game world is split into zones (`godot/levels/*.zone`); the
  client joins the relay world `<world code>__<zone id>` for the zone it is in and reconnects
  when it walks through an exit (the protocol has no in-place leave/join). So drop-in, the
  `Welcome` snapshot and enemy authority all work per zone with no server changes. A second
  connection to `<world code>__party` carries zone presence for the world map and "travel to
  ally". Details and what a protocol-level version would look like:
  [LEVELS.md](LEVELS.md#co-op).

## Authority model

| Thing | Simulated by | Replicated how |
| --- | --- | --- |
| Your character (movement, HP, i-frames, death/respawn) | you | `State` (latest-wins) |
| Your appearance / equipment visuals | you | `SetAppearance` (reliable) |
| Enemies / world entities | the world's **authority** client | `EntityStates` (latest-wins) |
| Damage to enemies | attacker detects the hit, authority applies it | `Event::HitEntity` → authority |
| Enemy deaths | authority | `Event::EntityDied` (reliable) |
| Damage to players | each victim, locally, from what they see | — |
| Loot | each player rolls their own (instanced) on `EntityDied`, spawns local pickups | optional `Event::LootFound` toast |
| XP | every player grants itself the kill's XP on `EntityDied` (shared) | — |
| Chests, checkpoints | each player, locally (a chest opens once per player) | — |

- The server makes the **first player in a world the authority**. When the authority leaves, the
  **oldest remaining player** (lowest id) becomes authority and everyone gets `AuthorityChanged`.
  The new authority simply starts simulating enemies from the state it was displaying, so the
  hand-over is seamless.
- The server only relays `EntityStates` from the current authority. That is routing, not
  validation: it stops a client that just lost authority from fighting the new one.
- Offline/solo play, and a client that loses its connection, act as their own authority, so the
  game keeps running when the connection drops ("drop-out" is seamless locally too).
- Instant feedback: a non-authority client flashes an enemy locally on hit and recoils/pogos
  immediately; only the HP change waits for the authority (~1 RTT).

## Threading (client)

Godot objects are only touched on the main thread. `NetClient::connect` spawns a dedicated
thread running a current-thread tokio runtime for the socket. The game thread:

- drains `NetEvent`s with a non-blocking `poll()` at the start of every physics tick;
- sends via channel handles (`send`, `send_state`, `send_entities`).

Dropping the `NetClient` sends `Leave` and ends the network thread.

## Game loop (client)

`Game` (root node of `scenes/main.tscn`) owns everything and runs one ordered pass per physics
tick (60 Hz): network events → input → local player (`PlayerAvatar::tick`) → hits/damage → enemies
(simulate if authority, else puppet) → remote puppets → outgoing snapshots → HUD. Having a single
driver avoids cross-node borrow conflicts in gdext and keeps ordering explicit.

Pure logic lives in `crates/client/src/logic/` (movement state machine, combat rects, enemy brain,
stats/items/inventory/save + migration, profiles, loot RNG, pickup physics, interpolation, level
parsing, paper-doll layout) and is covered by `cargo test` without Godot.

The RPG layer's Godot side is split out of `game.rs` into child modules of `game`
(`game/rpg.rs` session loot/chests/potions/death, `game/menus.rs` character menu + character
select, `game/characters.rs` profiles, `game/selftest.rs`), plus `nodes/hud.rs`,
`nodes/loot_visuals.rs` and `nodes/theme.rs` (the single place that styles the UI; it picks up
`assets/ui/` art automatically). Menus are rebuilt on every change and grab focus *deferred*,
because `focus_entered` handlers need `&mut Game`, which is bound while a screen is built.

### Character save

`{"version": 2, "character": {...}}`, written atomically. Loading is tolerant: missing fields
take defaults, unknown fields are ignored, unknown item ids are dropped, and version-1 saves
(the pre-RPG format) are migrated. A save from a newer game version is refused rather than
truncated.

## Scaling notes / future work

- The hub uses one mutex for all worlds; critical sections are short and I/O-free. Shard by world
  if it ever shows in profiles.
- Interest management (only relay nearby players) becomes relevant with very large worlds/player
  counts; `PlayerState` already carries position for that.
- Persistence of world state (placed blocks, chests) would need either the authority to upload
  snapshots or a server-side store; deliberately out of scope for a relay.
- No auth/accounts; names are free text. Add a lightweight token if public servers appear.
