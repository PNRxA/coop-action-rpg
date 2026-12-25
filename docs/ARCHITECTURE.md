# Architecture

## Goals that shape it

- **Seamless drop-in/drop-out co-op**, no lobby, no player cap: join a running world at any time.
- **Cheating is not a concern**: the server is a relay, not a referee. This keeps it tiny, cheap to
  host, and free of game logic (gameplay changes hardly ever require server changes).
- **The world stays while nobody is there**: the server keeps each world's shared state on its
  disk ([WORLD_STORE.md](WORLD_STORE.md)). Fights are still simulated by the players' machines, and
  characters stay in the players' own saves.
- **Combat feel first**: your own character must never wait on the network. Every client simulates
  its own character locally with zero input latency.

## Crates

| Crate | Kind | Role |
| --- | --- | --- |
| `coop-protocol` | lib | Message enums, ids, `Appearance`, items/stats, postcard codec, `PROTOCOL_VERSION` |
| `coop-sim` | lib | What a zone is and does, without an engine, a network or a clock: `level`, `zone`, `world`, `enemy_ai`, `projectile`, `trials`, `sounding`, `world_events`, and the parts of `coop`, `dusk`, `minis`, `balance` a zone needs. Data of one zone is handed in (`enemy_ai::Rules`); levels and numbers are compiled in (`content`) |
| `coop-server` | lib + bin | tokio + tokio-tungstenite relay; `serve(listener, shutdown)` is reusable in tests, `serve_entrances` in the game. What only the binary needs (`clap`, `tracing-subscriber`) is behind the default feature `cli` |
| `coop-client` | cdylib + rlib | gdext extension. `logic/`, `net.rs`, `host.rs` and `tunnel.rs` are engine-free and unit-tested (`logic/` re-exports `coop-sim`, so `logic::zone` and the like are its modules); `nodes/` are thin Godot classes |

## Transport and encoding

- WebSocket (binary frames) over TCP; one message per frame, encoded with **postcard** (a player
  snapshot is ~30 bytes). WebSocket keeps the door open for a browser build later.
- After the join of a player with a key every binary frame ends in a 16-byte tag, one per frame in either
  direction (a bundle has one), checked before anything is decoded: nobody on the way can add, change, repeat
  or leave out a frame. The server adds it in the connection's writer task, since a frame that goes to many
  is shared until there. It hides nothing (`wss://` does). Specification: the top of
  `crates/protocol/src/secure.rs`; what it is for: [WORLD_STORE.md](WORLD_STORE.md#who-is-who).
- First client message must be `Hello { version, name, world, appearance, who }`. A version mismatch
  (read before the rest, which another version may shape differently) gets `Rejected(VersionMismatch)` and the socket is closed. Bump `PROTOCOL_VERSION` on any
  incompatible wire change, and on a change of what every client works out for itself from an id
  (the Sounding's rooms: v20 was the sixth act's, with no message changed).

- Before the `Hello` a client that has only a join code may ask once `WhichWorld { version }`. The answer
  `TheWorld { code, host }` has no tag; an empty `code` means that there are many worlds: name one. The
  `Hello` follows on the same connection. Its version is read first too, and stands where it always will.

### Entrances

`serve_entrances(Serving { entrances, limits, store, only, control }, shutdown)` puts any number of listeners
on the same worlds; every other `serve_*` is this with one. An `Entrance` has rules of its own:

| | By address (`Entrance::by_address`) | For guests of a hosted world (`guests: true`) | For the game the server runs in (`Entrance::own`) |
| --- | --- | --- | --- |
| `way`: the `Binding` a `Hello` must name, asked for each | none | the tunnel's host key of the moment; `None`: nobody comes in (`Rejected(WrongWay)`) | a secret made for this start (`OWN_GAME`) |
| `who`: the address a connection counts for | the peer's, if it is public | what the tunnel knows about the peer | not counted |
| Connections | `Limits::{max_connections, connections_per_address}`, shared by all such entrances | 64 in all, 4 for each `who`, apart from the others (`limits::{GUESTS, PER_GUEST}`) | 8 of its own (`limits::OWN`) |
| Without a player key | yes | yes | refused |
| `WhichWorld` | answered | answered | refused |
| `web`: requests with an `Origin` header, which only browsers send | yes | refused (403) | refused (403) |
| Plain HTTP | `/health`, 426 for the rest | closed without an answer | closed without an answer |
| Dropped when silent | `Limits::silence` | `Limits::silence` | never (a computer that slept) |
| Seats, removal, developer lines | no such rules | by `Control` | no such rules |

The entrance for join codes of a dedicated server is one by address with the tunnel's `way` and `who`, and without `web`.

- **`only: Some(OnlyWorld)`**: the server has this one world. Any other code gets `Rejected(NotJoined)` at every
  entrance, before the proof is asked for and before anything is looked up, so the answer tells nothing.
  `owner` (the hash of the host's key) is the founder from the moment the world is made, also if a
  guest comes first.
- **`Control`** is for whoever runs the server in the same process; no message reaches it. `guests()` lists
  who is in. `set_seats(n)` counts guests by key: the same key coming back always gets in and its older connection is
  closed, whichever character it is; everybody without a key has a seat of their own; one too many gets `Rejected(ServerFull)`.
  `remove(id)` says `Rejected(Removed)` (in the session, so with a tag), closes, and refuses that key until the
  server ends. `ban(id)` does so for whoever came as `id`, also if they have left or are back under another id. `allow_dev(true)` passes on `GameEvent::Dev` of guests, which is dropped otherwise.
- On `shutdown` a guest who doesn't read has a second to hear the goodbye, others 4; then the worlds are written.

#### Hosting online and joining with a code, in the client

What it is for and how it looks to players: [HOST_ONLINE.md](HOST_ONLINE.md).

| Where | |
| --- | --- |
| `host.rs` | `Hosted`: our server on a thread of its own with both entrances, the world's random code (`hosted.json` in the folder; if the file is lost, the world in the folder is taken) |
| `tunnel.rs` | The only file that names Lilypad: `Tunnels` (one per program), `Hosting`, `Joining`, and the `Doorkeeper`, which the guest entrance asks for `way` and `who` |
| `hosting.rs` | Removing somebody, stopping and quitting in the right order, for `nodes/game/online.rs` and the tests |
| `logic/online.rs` | Address lookup, reading a code, `Target` (own world, address, code), and the words for every state |
| `net.rs` | `NetClient::connect_by_code`: `WhichWorld`, then the `Hello` for that world on the same connection. It also pings once a second, so that a silent host is told from a quiet world (`unheard`) |
| `nodes/game/online.rs`, `joining.rs` | When what starts and ends |

- **Starting**: folder and entrances (off the main thread) → the host's own join → with its `Welcome`, the tunnel. So the
  host is in before anybody can have a code.
- **Ending**: the character is saved, the host's own connection closed, the server stopped, then the tunnel dropped, on a
  closing thread; hosting again waits for it. Quitting waits for the same with limits (`QUIT_SERVER`, `quit_tunnels`).
- **A lost connection**: the tunnel has up to 2 s to say why (`online::verdict`): removed, closed, or only lost, where a
  Reconnect takes the same tunnel again. After the end of the tunnel it is *Join again*, from the start.
- **Without a host key nothing is said**: `Joining::way_in` gives the address only together with the binding.
- **Logs**: a code or a tunnel's address is in no log. `Target` prints without them, a feed line with a code goes through
  `Hud::private_message`, and the reasons `net.rs` gives name "the friend's game" or "our own server".

### Two delivery classes on one socket

TCP is reliable and ordered, so "unreliable" traffic is emulated by **coalescing**:

- **Reliable** (joins/leaves, events, appearance, authority changes): queued in order, never
  dropped. Each remembers whose doing it is. When a client's backlog exceeds 32768 frames or
  8 MiB, those who flooded it (more than 1000 frames or 64 KiB a second each since it last took
  something) are disconnected and their frames dropped. If nobody did alone but all of them together
  were over that rate, the frames of the largest senders are dropped, but not those of the zone's
  authority, and nobody is disconnected; otherwise the client itself is (a dead line).
  Answers a game gives by itself, and frames for one player (`outbox::Cause::Answer`: `HitResolved`,
  trades, lodgings...), never get their sender disconnected, or whoever asks a thousand times a second
  could have them thrown out: over the rate they are left out for that recipient. A new event that others can
  provoke at will belongs into `hub::cause_of`.
  Lists that are always sent whole (a container, the market, the chest's log, the world page, the roster after
  somebody came or left) replace an older one still waiting. What the server reads from a connection has a rate
  ([HOSTING.md](HOSTING.md#limits)); beyond it that connection is read more slowly.
- **State** (`PlayerState`, `EntityStates`): stored per recipient in a latest-wins slot keyed by
  source player (plus one slot for the entity snapshot). If a recipient is slow, older undelivered
  snapshots are overwritten, so lag never accumulates. Reliable frames are flushed before state
  frames in each write batch, so e.g. a `PlayerJoined` always precedes that player's first state.

What arrives at a client is cut to size first ([WORLD_STORE.md](WORLD_STORE.md#what-a-client-accepts)).
The client mirrors this: reliable messages go through an unbounded queue; own state and entity
snapshots go through `tokio::sync::watch` channels (latest-wins).

Send rates: player state 20 Hz, entity snapshot 15 Hz (authority only). Remote characters and
non-authority enemies are rendered ~100 ms in the past and interpolated
(`logic::interp::InterpBuffer`), with short extrapolation when packets are late.

## Worlds and drop-in

- A **world** is keyed by a normalised join code (`"My World!"` → `my-world`; empty → `public`).
  It is created on first join (a server makes only so many within an hour:
  `RejectReason::NewWorlds`) and kept on the server's disk ([WORLD_STORE.md](WORLD_STORE.md));
  with `--no-store` it is dropped when the last player leaves.
- On join the server, under one lock:
  1. assigns a fresh `PlayerId` (monotonic, never reused while the server runs);
  2. sends the newcomer `Welcome { your_id, world, authority, players, entities }`, where `players`
     holds each present player's name, appearance and **last reported state**, and `entities` is
     the last enemy snapshot from the authority, so the newcomer sees everyone in place on the
     first frame;
  3. broadcasts `PlayerJoined` to everyone else.
- Leaving (clean `Leave`, socket drop, or a minute without even the answer to a ping): the player is removed, any undelivered snapshot from
  them is purged from other outboxes, and `PlayerLeft` is broadcast.
- The client's character (look, skills, bag, equipment) is **saved locally** and sent on join, so
  a character moves freely between worlds and servers.
- With their key the server knows a returning player ([WORLD_STORE.md](WORLD_STORE.md#who-is-who)).
- **Zones inside a world** (protocol v3). The game world is split into zones
  (`godot/levels/*.zone`). One connection per player: after `Hello` the client sends
  `SetZone { zone }` (and again on every exit). The server keeps each member's zone, relays
  zone-scoped traffic (snapshots, events, joins/leaves, appearance) only inside the zone, keeps
  an enemy authority, the last entity snapshot and shared prop states **per zone**, answers
  `SetZone` with `ZoneWelcome`, and broadcasts the world roster (`Party`) to every zone. A
  client starts in zone `""`, so a v3 client that never sends `SetZone` sees the world as one
  zone. Details: [LEVELS.md](LEVELS.md#co-op).

## Authority model

| Thing | Simulated by | Replicated how |
| --- | --- | --- |
| Your character (movement, HP, i-frames, downed/death/respawn) | you | `State` (latest-wins; `AnimState::Downed`) + events below |
| Your appearance / equipment visuals | you | `SetAppearance` (reliable) |
| Enemies / world entities | the zone's **authority** client | `EntityStates` (latest-wins) |
| Swings | attacker | `Event::AttackStarted` (dir, weapon class) |
| Damage to enemies | attacker detects the hit, authority applies it | `Event::EntityHit` → authority → `Event::HitResolved` |
| Enemy deaths | authority | `HitResolved { killed, kill_no }` + `Event::EntityDied` (rewards) |
| Enemy HP/damage scaling | authority | `Event::EnemyScale { players }` |
| Enemy AI state (mode, timers, aim, boss phase/pattern/stagger), elite, shield | authority | `EntityStates` (`EntityState::ai/elite/shield/max_hp`, v4) |
| Enemy attacks (telegraph) | authority | `Event::EnemyTelegraph` (v4; `EnemyAttack` before) |
| Players' shots (bow, arbalest, sling) | the shooter alone tests them against foes; every client flies them | `Event::ShotLoosed`; `Event::ShotEnded` from the shooter; hits as `EntityHit` ([RANGED.md](RANGED.md)) |
| Players' casts (wisplamp, spindle, censer) | the caster alone tests them against foes; every client flies needles and coals and sees friends' wisps | `Event::FocusCast`, `Event::FocusLit`, `PlayerState::{glow, wisp}`; hits as `EntityHit` ([MAGIC.md](MAGIC.md)) |
| A limned foe's light | caster's and striker's hits say so (flags in the status byte), authority decides | `EntityHitStatus::status`, `EntityState::status` |
| Enemy projectiles | authority fires, every client simulates | `Event::ProjectileFired`; `Event::ProjectileGone` from whoever struck/was hit by it |
| Boss moments (intro, phase, stagger, summon, reset) | authority | `Event::EnemyCue` |
| Boss arena gate | authority (follows the fight) | `Event::PropChanged` state 2 sealed / 1 open |
| Boss defeated flag, first-kill reward | each participant, locally (character save) | — |
| Damage to players | each victim, locally, from what they see | `Event::PlayerHurt` (cosmetic for others) |
| Downed / death / respawn / revive | the victim | `PlayerDowned`, `PlayerDied`, `PlayerRespawned`, `PlayerRevived`; reviver sends `Reviving`, `ReviveRequest` |
| Pings | anyone | `Event::Ping` |
| Emotes | anyone | `Event::Emote { id }` (v6, zone) |
| Chat | anyone | `Event::Chat` (world-wide; bubbles over heads in the zone) |
| A big [deed](DEEDS.md) done | the player whose account it is | `Event::DeedDone` (v30, world-wide; news only) |
| Level, title, equipped gear (nameplates, inspect) | each player | `Event::Profile(PlayerProfile)` (v6, zone; re-sent on change, on zone entry and when someone joins the zone) |
| Loot | each player rolls their own (instanced) on `EntityDied`, spawns local pickups | optional `Event::LootFound` toast |
| Skill XP | every player splits the kill's XP on `EntityDied` over the skills it used in that fight (its own hit ledger; allies get a share in skills used recently); all other skill XP is local | `PlayerState::{level (Combat), total_level, aura}` (v8), `SkillLevelUp` (v8) |
| Skill auras | each player applies allies' aura bits to itself when near them | `PlayerState::aura` |
| Resource nodes (harvest state, respawn, rich roll), gathering checks, crafting, buffs | each player, locally (every player has their own copy of each node) | `Gathering`, `Gathered` (v9, cosmetic: animation, loot pop) |
| Camp-fire feasts | each player in range applies it to itself (victim-authoritative) | `CampFeast` (v9) |
| Chests, checkpoints | each player, locally (a chest opens once per player) | — |
| Gates, levers ("zone cleared") | whoever opens them first | `Event::PropChanged` (stored per zone, in `ZoneWelcome`) |
| Which foes of a zone are elites (its elite seed) | the server gives every zone a seed | `ZoneWelcome::seed` (stored with the zone; a rest gives empty zones another) |
| Zone memory (an empty zone's enemies) | the last authority's snapshot, kept by the server | `ZoneWelcome { entities, empty_secs }` (v7) |
| Crumbling ledges | whoever stands on one | `Event::HazardTriggered { id }` (v7, not stored) |
| Steam vents, moving platforms, conveyors | nobody (wall clock / static) | — |
| Rest (world's dead enemies return) | the player resting; each zone's authority returns its own, out of the players' sight | `Event::WorldRested` (v7, world-wide; the server forgets empty zones' snapshots) |
| Waypoints lit, world progress | each player, locally (world progress file) | — |
| Quests, story flags, rescued NPCs, dialogue choices | each player, locally (character save `quests`) | — |
| Quest kill objectives | every client counts the kills it sees in its zone | `EntityDied` (existing) |
| Talking to an NPC | the talker (the world never pauses) | `Event::Talking { active }` (v9, cosmetic bubble) |
| Zone presence | the server (from `SetZone`) | `ServerMsg::Party` to the whole world |
| Ability casts (telegraph + effect visuals) | caster | `Event::AbilityCast` (v5); everyone replays it cosmetically |
| Ability / special hits on enemies | caster detects, authority applies | `EntityHit`, or `EntityHitStatus` with a status (v5) → `HitResolved` |
| Statuses on enemies (DoT, chill, stagger) | the zone's authority | `EntityState::status` mask (v5); DoT ticks are the authority's own hits |
| Statuses on players, Kindle, Hearthmend | each player, locally | `PlayerState::status` mask (v5); `AbilityCast`/`AbilityCancelled` for the channel |
| Party heals / buffs | each receiving player applies them to itself | `Event::SupportPulse` → `Event::PlayerHealed` (v5) |
| Lure decoys | whoever simulates the enemies honours them | from `AbilityCast` |
| Ping wheel (here / help / loot / danger) | anyone | `Event::Ping { kind }` (kinds 3/4 in v13) |
| Trades | in a world the server keeps: the server swaps both halves (v22, [COOP.md](COOP.md#trading)). Else each side moves only its own items: escrow in its saved journal when both are ready on the same offers, takes its half once the peer is prepared too; resolved after a dropped connection | `Event::Trade { to, step }` (v13; `Prepared` / `Sync` and delivery to `to` in any zone, v14; `ReadyByServer`, `StoreOp::Trade`, v22) |
| Friendly duels ([DUELS.md](DUELS.md)) | each fighter's own light and what becomes of a blow: the victim; a round: both, from both sides' last word | `Event::Duel` (v30): asking and answers to the other one in any zone, `State` / `Blow` / `Met` / `Off` in the zone |
| The market (listings, sales, coins waiting), the friends' chest and its log | the server ([MARKET.md](MARKET.md)) | requests `ClientMsg::Store`; `ServerMsg::{Market, MarketNews, Shelf, ChestLog}` (v23) |
| World event schedule | nobody: a function of the server clock (`Welcome::server_time`) | — |
| World event progress (waves, the hunt elite) | the zone's authority | `Event::WorldEventState` (v13), gatherers' `WorldEventPoints` |
| World event contribution and rewards | each player, locally (paid once per event, saved) | — |
| Kindle (party list) | each player | `PlayerState::kindle` (v13) |
| Lantern Trial run (phase, clocks, the lantern's bearer, plates, tether waves, falls) | the trial zone's authority | `Event::TrialState` (v15); requests `Event::TrialAct`; world-wide `Event::TrialNotice` |
| Trial score, records, rewards | each player, locally (paid once per run, saved) | — |
| Notes, the instrument in hand, the zone's beat | the player; the newest beat wins | `Event::Music` (v21) |
| A lodging's layout, door, guest book | its owner (character save) | `Event::Lodging` (v16): `Layout` to knockers, arrivals and the room; `Knock` / `Note` / `Admire` to the owner in any zone |

- The server makes the **first player in a zone its authority**. When the authority leaves the
  zone (walks into another zone or leaves the world), the **oldest remaining player in the
  zone** (lowest id) becomes authority and the zone gets `AuthorityChanged`. The new authority
  simply starts simulating enemies from the state it was displaying, so the hand-over is
  seamless.
- The server only relays `EntityStates` from the current authority. That is routing, not
  validation: it stops a client that just lost authority from fighting the new one.
- Offline/solo play, and a client that loses its connection, act as their own authority, so the
  game keeps running when the connection drops ("drop-out" is seamless locally too).
- Instant feedback: a non-authority client flashes an enemy locally on hit and recoils/pogos
  immediately; only the HP change waits for the authority (~1 RTT).

## Shared combat (protocol v2)

All combat events are ordinary reliable `GameEvent`s (appended in v2), relayed inside the
sender's zone; the server does not interpret them — `crates/server/tests/relay.rs` checks the
delivery order this design relies on, including an authority walking into another zone). Client side: `nodes/game/combat.rs` (glue) and `logic/coop.rs` (pure, unit-tested).

**Swings and hits.** A swing sends `AttackStarted { dir, weapon }`; every client draws the arc
and plays the swing positionally. When a swing overlaps an enemy, the attacker computes damage
from its own RPG stats (Attack × weapon class, crit, buffs) and knockback (tuning × weapon
class), shows the hit at once (flash, hit-stop, sparks, number, sound, shake), and:

- if it is the authority: applies it directly;
- otherwise: sends `EntityHit { seq, entity, damage, crit, knockback }` (`seq` is per attacker)
  and records it in its **hit ledger**.

The authority applies each `(attacker, seq)` at most once and broadcasts
`HitResolved { attacker, seq, entity, applied, damage, crit, knockback, hp, max_hp, killed,
kill_no }` for every hit it processes (also ignored ones, `applied: false`). That message is the
HP update (applied immediately on puppets; snapshot HP is ignored for 0.4 s after it so a stale
latest-wins snapshot can't roll the bar back), the cosmetic trigger on other clients, the kill
announcement, and the **acknowledgement**: every client removes `(attacker, seq)` from its ledger.

**Kills** are numbered per entity by the authority (`kill_no` 1, 2, ...); every client records the
numbers it has seen (`KillBook`), so a kill is counted once everywhere, and a new authority
continues the sequence. `EntityDied` is still sent for the RPG layer's shared XP and loot.

**Migration hand-over.** Every non-authority client keeps the hits it sent or saw until they are
acknowledged. Reliable messages from one sender are delivered in order, and the server queues a
leaving authority's last messages before `PlayerLeft`/`AuthorityChanged` (it processes the
socket's frames before the disconnect). So when a client becomes authority, its ledger holds
exactly the hits the old authority never processed: it replays them (oldest first) — nothing
lost, nothing applied twice (the applied-set guards duplicates). Enemies keep their displayed
position, replicated velocity, HP and, if dead, whether a rest called them back (and a boss's
rematch countdown), so nothing teleports, resets or comes back early. A client that loses its
connection does the same and continues solo.

**Scaling.** Enemy max HP and contact damage scale with the number of players in the zone
(`scaled_max_hp` / `scaled_damage`, +60% HP and +20% damage per extra player by default, capped at
8 players). The authority re-evaluates whenever someone enters/leaves the zone (and after taking over), rescales each
enemy keeping its HP fraction, and announces `EnemyScale { players }`; other clients use it for
health bars and for the damage they apply to themselves.

**Players are victim-authoritative.** Each client checks its own character against the enemies it
displays, applies damage (after its Defence) and tells others with `PlayerHurt` (number, flash,
sound). At 0 HP with teammates present it is **downed** (`PlayerDowned`, `AnimState::Downed`,
enemies ignore it) for a 15 s bleed-out; alone, or when the bleed-out ends or the last teammate
leaves, it **dies** (`PlayerDied`): the RPG death penalty applies and it respawns at the last
shrine (`PlayerRespawned`), travelling there if that is in another zone. A teammate standing within 30 px and holding interact channels for
1.5 s (`Reviving { active }` shows progress to everyone), then sends `ReviveRequest`; only the
downed player's own client applies it (if still downed) and broadcasts `PlayerRevived { by, hp }`:
it gets up where it lay, wherever its last shrine is (`coop::life_travels`).

**Foes stay in their zone** (`crates/sim/src/enemy_ai/keep.rs`). Exits in the floor are open shafts. No foe on foot
gets over one, by its legs or by a blow, unless its own leap comes down on a floor beyond. Whoever is outside
all the same is put back at its home by the zone's authority at once (bosses after 2 s), and an ordinary foe
that can't walk home and has nobody to fight after 20 s (40 s in sight). It keeps its health and is no kill,
comes back beside a player who stands there, and shows the puff of a foe that appears. Tests: `tests_keep.rs`, smoke stage `foe-falls`.

**A foe's body** (`crates/sim/src/foe.rs`): speed asked for, gravity, blows, rims and the zone's edges are one function for
whoever slides the box: the engine's `CharacterBody2D`, or `crates/sim/src/body.rs` in a `crates/sim/src/terrain.rs` where there is no
engine. Those go the engine's way step by step (margin 0.08, four slides, snapping, one-way ledges, riding what
moves). Where they differ:

- Rock is asked by cell, and nothing catches where two cells meet. The engine joins the tiles of 16 x 16 cells and
  cuts that into convex pieces; at their seams it now and then sees a wall that isn't there.
- Whoever is inside rock gets out at its nearest side; the engine pushes out of its pieces. Squeezed between two
  sides (as high as its passage, in a gate that shuts) the engine's tree
  decides which has the last word; here it is always the same, and there is a floor under it.
- A shaking ledge doesn't move to and fro.

`--foe-physics` compares the two in every zone ([DEVELOPMENT.md](DEVELOPMENT.md#test-hooks)).

**Hit-stop** never pauses the game: it freezes the local attacker's avatar and the struck enemy
(on the authority that delays its simulation; elsewhere only the display) for 55–110 ms, and other
clients freeze the remote attacker's puppet cosmetically.

## Enemy roster and boss fights (protocol v4)

Enemy kinds are data (`godot/data/enemies.json`: stats, AI archetype + parameters, hurtbox,
sprite feet, damage, XP, loot rolls, sounds; projectile kinds; elite and level scaling) and
each archetype is a small state machine in `crates/sim/src/enemy_ai/` (crawler,
flyer, turret, brute, dropper, boss; unit-tested without Godot). Only the zone's authority
ticks them; the **whole state machine is in the snapshot** (`EntityState::ai`: mode, time
left, cooldown, locked aim, attack id, counters, boss phase/pattern position/stagger meter),
so puppets animate and telegraph from it and a client that takes over authority simply
continues it — a hand-over mid-windup, mid-charge or mid-boss-phase doesn't reset anything.
Ordinary foes use `phase` and `meter` for being roused by a far shot (stage, tenths of a second
left; `enemy_ai/rouse.rs`, [RANGED.md](RANGED.md)).

- **Telegraphs**: every attack starts with a windup (>= 0.35 s; the boss's slam 0.9 s plus
  its arm raise) shown as a red pulse, a warning mark and a shiver, plus the boss's ground
  warning. `EnemyTelegraph` starts it at once on other screens.
- **Projectiles** (glob, orb, shockwave, falling shard, blast, slam area): the authority sends
  `ProjectileFired { seq, owner, kind, pos, vel, delay }`; every client runs the same flight
  (`crates/sim/src/projectile.rs`). Each client checks only its own character (victim-authoritative,
  like contact damage) and announces `ProjectileGone` when one hits it; any player can strike
  a strikable one down with a slash (down-slashes pogo off it), and a slash early in its swing
  (`tuning.json` `combat.parry_window`) deflects it: the deflected shot is the deflector's
  (`kind | 0x80`, harmless to players) and its hits go through the normal `EntityHit` path.
- **Elites**: rolled by the zone's authority on every (re)spawn (`defs::elite_roll`: the zone's
  elite seed, its own seed, spawner and life count; chance grows with the player count; `elite`
  spawners always). Nobody else rolls: the outcome is replicated in `EntityState::elite` and kept
  in the relay's snapshot of the zone. A new authority rolls only enemies nobody ever told it
  about (`EnemyNode::known`: the last one left before its first snapshot, or the connection was
  lost). Bigger, tougher, one modifier (shield hits, faster, a fused death blast), better loot
  through the economy's kill hooks.
- **Elite seed**: one number per zone. On a server it comes from the seed the server keeps with
  the zone (`ZoneWelcome::seed`, `defs::online_elite_seed`): the same for everyone in it and across
  restarts; a rest gives a zone nobody is in another one, in an occupied zone it stays. Alone it
  sits in the zone's memory, drawn (`defs::draw_elite_seed`) from the session's number,
  `--elite-seed` / `--seed` / the clock, and the rests since. Seed 0 is the fixed roll;
  `--elite-seed=0` means it online too. Run zones (trials, Sounding) always roll with 0: they are the
  same for everybody.
- **Boss** (`archetype: boss`): dormant until a living player is in range, then intro (roar,
  boss music, the arena's `gate boss` seals: the authority sends `PropChanged` state 2 and
  newcomers get it in `ZoneWelcome`, a player outside is pulled in), phases at HP thresholds
  (faster, longer patterns: slam + shockwaves, orb volley, summons of the arena's dormant
  minions, falling shards), stagger after enough hits, `EnemyCue` for every moment. HP
  scales with players like every enemy; orbs/shards/cooldowns/stagger meter scale with them
  too. A downed player isn't written off while the fight runs (only allies can revive them);
  when nobody is left standing the boss resets (cue `Reset`, gate opens) and the downed die
  and respawn as usual. Victory: gate opens, every participant gets the kill through the
  economy hooks plus extra loot rolls, records the defeat in their character save
  (`bosses_defeated`) and, the first time, a guaranteed epic + coins. The boss respawns
  dormant (`respawn` seconds) and can be fought again.
- **Slackwater kinds** (act 5; no new messages): *ambusher* (a lantern until you are near, then
  a long low snap), *roller* (hits glance off the rolling shell, a down-slash stops it), *pulser*
  (tolls a ring), *jetter* (ink bolts; jets away once per spit, leaving a cloud), *duelist* (a
  sweep to jump, an overhead to step back from; the Ferrymaster also throws his lamp) and
  *mender* (a chant any hit breaks heals its allies: `BrainEvent::Heal`, applied by the
  authority, never to bosses or other choirs). Melee swings are boxes in the roster
  (`EnemyBrain::strike`) that each client checks against its own player from the replicated
  state, like the body.
- **The Falselight** (`style: "beacon"`, `enemy_ai/beacon.rs`): its beam (`beacon::beam`) and
  the flood of its harbour (`beacon::flood`, `Game::enc_boss_flood`) are functions of the
  replicated boss state. Every client draws the beam and checks its own player (once per
  sweep, i-frames count); puppets run the boss's timer on between snapshots so both stay
  smooth. A stagger, a phase change or its death in the middle of a surge lets the water run
  off instead of vanishing.
- **Plumbless kinds** (act 6; no new messages): *leaper*, *sniper*, *blinker*, *bearer*, *crusher*,
  *splicer*. The kinds that look around get the terrain in `Sense::footing` (lines of sight, places to
  stand, closed gates). A splicer carries its friend's entity id in `aim`; every client marks tied
  foes from that (`Game::enc_links`), the authority takes the damage off. A lodehulk's pull
  (`crusher::weight_near`) is asked for by each client for its own player. Sounds of landings, shots
  and snaps come from changes of the replicated state (`enemy_ai/cues.rs`).
- **The Counterpoise** (`style: "scales"`, `enemy_ai/scales.rs`): how far it tips the arena
  (`scales::tilt`, `Game::enc_boss_tilt`) is a function of the replicated state like the flood. Its open
  eye is a weak spot the attacker's client tests (`EnemyBrain::weak_spot`): the bonus is in the
  damage it sends, since the authority doesn't know where on a body a hit landed.

## Abilities, relics and statuses (protocol v5)

Data: `godot/data/{abilities,relics,statuses}.json` (loaded at startup from `res://data/`, the
build embeds the same files as fallback; `logic/kit/data.rs`). Pure logic in `logic/kit/`
(`kindle` resource + Hearthmend channel, `ability` cast rules / effect maths / projectile and
area simulations, `relic` stacking + bonuses, `status` sets, `drops`, `progress` = the saved
kit); the session glue is `nodes/game/kit.rs`, the Skills tab `nodes/game/kit_menu.rs`,
drawing `nodes/kit_fx.rs`, the small HUD `nodes/ability_hud.rs`.

- **Casts** are announced with `AbilityCast { ability, pos, dir, windup }` when the telegraph
  starts. The caster simulates the effect (projectiles, areas, blink, decoy) and detects hits
  against the enemies it displays; each hit goes through the normal ledger path, as
  `EntityHitStatus` when it carries a status (`PendingHit::status` is replayed with it after
  an authority migration). Everyone else replays the effect cosmetically from the event.
  Weapon specials (charged heavies) and the full-HP relic wave use the same event (ids 200+
  and 199). Hearthmend is `AbilityCast { ability: 0, windup: channel }`, broken by
  `AbilityCancelled`. Named gear ([NAMED_GEAR.md](NAMED_GEAR.md)) shows by the same event, ids 100-139
  (`logic/named/fight.rs`, `sign`); what a friend wears is known from their profile (`GearInfo::def`), and what
  their pieces do for us our own client works out from that.
- **Statuses on enemies** live on the zone's authority (`EnemyNode::statuses`): it applies the
  status from the hit, slows chilled enemies' simulation, freezes staggered ones (bosses are
  immune to stagger and resist durations), and applies damage over time as its own hits
  (`HitResolved` like any hit, so HP stays consistent everywhere). Others see the
  `EntityState::status` mask; since protocol v11 the snapshot also carries each status's
  remaining time and strength (`status_secs`, `status_power`), so a new authority continues
  them where they were.
- **Statuses on players**, Kindle and Hearthmend are victim-local like HP; the mask rides on
  `PlayerState::status`. Enemy attacks listed in `statuses.json` `enemy_sources` inflict
  statuses on the player they hit (checked by the victim).
- **Support** (Lantern Pulse, Quickening Chime) is victim-authoritative: the caster heals /
  buffs itself and sends `SupportPulse { pos, radius, heal_pct, status… }`; every client whose
  own character is within `radius` applies it to itself and announces `PlayerHealed { amount,
  hp, by }` (green number on every screen).
- **Lures**: the decoy from an `AbilityCast` is honoured by whichever client simulates the
  enemies (enemies within its radius target it instead of players).
- **Relics** are items (`700 + num`, Lorestones `800 + num`, movement unlocks `851/852`) and
  only change the wearer's own numbers (damage, kindle, cooldowns, shells, revive speed...).
## World round 2 (protocol v7)

- **Zone memory**: `ZoneWelcome` gained `empty_secs` (how long the zone sat empty). The server
  no longer clears a zone's entity snapshot when its last player leaves; it records when it
  emptied and hands both to the next player in (who becomes the authority). Enemy snapshots of
  dead enemies carry the countdown of those that have one in `EnemyAi::t` (bosses, `--respawn`;
  negative: none, dead until a rest) and in `EnemyAi::k` whether a rest called them back
  ([LEVELS.md](LEVELS.md)). This is the only server change besides relaying the two new
  events.
- **New events** (appended): `HazardTriggered { id }` (relayed in the zone, not stored) and
  `WorldRested` (relayed to the whole world like chat; on receipt the server drops the
  snapshots of zones nobody is in and marks the fallen in the others as called back).
- **Second boss** (`archetype: boss` with `ai.boss.style: "wraith"`): same framework (dormant,
  intro, phases at HP thresholds, stagger, wipe reset, player scaling, arena gate, `EnemyCue`s,
  replicated AI state so a hand-over mid-dash or mid-dive continues), its own move set in
  `crates/sim/src/enemy_ai/wraith.rs`; it flies during leaps/perches (`Drive::fly`).
- **New archetypes**: `guard` (blocks side hits from the front: `EnemyBrain::blocks(knock)`
  uses the hit's knockback direction, so the attacker's prediction and the authority's verdict
  agree; a blocked hit is `HitResolved { applied: true }` with unchanged HP), `burrower`
  (untouchable while under the floor: hits are `Ignored`), `lobber`, `swarm`.

## Social (protocol v6)

Two `GameEvent` variants were appended: `Emote { id }` (client-side catalogue
`logic/social.rs::EMOTES`, index into `assets/ui/emotes.png`) and `Profile(PlayerProfile {
level, title, gear: Vec<GearInfo> })`. Both are cosmetic and relayed in the sender's zone like
every event; the server does not look at them. A profile is sent when it changes (checked once a
second), when the sender enters a zone (`ZoneWelcome`) and when someone joins its zone
(`PlayerJoined`), so newcomers learn titles and gear without any server-side state. Chat stays
world-wide (`GameEvent::Chat`). Client side: `nodes/game/social.rs` (wheel, bubbles, chat input,
inspect panel, `--social-test`).

## Front end, settings, HUD (client)

- `nodes/game/frontend.rs`: title -> character select (save slots on top of
  `logic/profiles.rs`) -> play menu (`nodes/game/play_menu.rs`: solo, host online, join with a code or by address); `nodes/game/creator.rs`: a new character's name and look
  (offered by `logic/first_look.rs`, saved only at the end); `nodes/game/joining.rs`: the wait for a
  server's `Welcome`, before the session is built (it then gets the open connection and what was
  said on it), and the way back to the page one set out from; `nodes/game/online.rs` and `host_window.rs`: hosting from inside the game ([HOST_ONLINE.md](HOST_ONLINE.md)); `nodes/game/pause.rs`: the in-game system menu (pauses only
  solo, like every menu: `Game::sim_paused`); `nodes/game/settings.rs`: the settings screen;
  `nodes/game/frontend_selftest.rs`: `--frontend-test`.
- Settings are `logic/prefs.rs::Settings` (pure, unit-tested, tolerant JSON) owned at runtime by
  `nodes/prefs.rs` (thread-local like the audio director): applies bindings to the `InputMap`,
  the window mode/size/scaling, and exposes shake / hit-stop / damage-number switches to the
  camera, `load_tuning` and the FX layer. `settings.json` is shared with the audio director (it
  owns the `audio` key; each side merges only its own keys).
- Bindings are `logic/bindings.rs`: the table of rebindable actions (`ACTIONS`, defaults mirror
  `project.godot`), slot rules (conflicts swap, required actions keep a binding, Esc is reserved
  for the pause menu), tolerant loading. **New actions** (e.g. ability slots) are added to
  `ACTIONS`; saved settings without them get the defaults.
- `nodes/prefs.rs::InputWatcher` sees every input event first: it tracks the last used device
  (prompts follow it via `prefs::epoch()`) and performs the rebinding capture.
- `nodes/glyphs.rs` draws prompts: key caps (with the key name in the 5x7 font) or gamepad button
  glyphs from `assets/ui/pad_glyphs.png`.
- `nodes/hud.rs` is the in-game HUD (layout in its module docs). It reserves three named host
  containers — `HudResourceHost` (under the HP bar), `HudAbilityHost` (quick bar) and
  `HudStatusHost` (status row) — that the kit's `nodes/ability_hud.rs` (`set_resource`,
  `set_ability`, `set_statuses`, driven by `game/kit.rs`) mounts its Kindle meter, ability /
  Hearthmend slots (`hud::QuickSlot`: frame, icon, radial cooldown sweep, seconds badge, glyph of
  `ability_<n>` / `mend`) and status marks into on first use.
- Ability inputs (`ability_1..3`, `mend`, the pad modifier `ability_mod` = LT) are in the
  bindings table, so they are rebindable; while the chat line or the emote wheel is open no
  gameplay input (abilities included) is read.
- Canvas layers: zone banner / fades / world map 5, combat HUD (party list, revive status) 5,
  boss bar 6, HUD + menus + pause + settings 10, hub stations 20.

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

Pure logic lives in `crates/client/src/logic/` (movement state machine, combat rects,
stats/items/inventory/save + migration, profiles, loot RNG, pickup physics, interpolation,
paper-doll layout) and `crates/sim` (enemy brain, level parsing) and is covered by `cargo test` without Godot.

Game feel and shared combat follow the same pattern: `game/combat.rs` (hooks called from the
tick), `game/settings.rs` (volume screen), `nodes/audio.rs` (the `Audio` autoload),
`nodes/fx.rs` (VFX + hit-flash material), `nodes/camera.rs`, `nodes/combat_hud.rs` (party list,
vignette, revive status); pure logic in `logic/{audio,feel,coop,tuning,vfx}.rs`.

The RPG layer's Godot side is split out of `game.rs` into child modules of `game`
(`game/rpg.rs` session loot/chests/potions/death, `game/menus.rs` character menu + character
select, `game/characters.rs` profiles, `game/selftest.rs`), plus `nodes/hud.rs`,
`nodes/loot_visuals.rs` and `nodes/theme.rs` (the single place that styles the UI; it picks up
`assets/ui/` art automatically). Menus are rebuilt on every change and grab focus *deferred*,
because `focus_entered` handlers need `&mut Game`, which is bound while a screen is built.

### Quests (protocol v9)

`GameEvent::Talking { active }` was appended (cosmetic: a "..." bubble over a player in a
dialogue). Everything else about quests is client-side and per character: see
[QUESTS.md](QUESTS.md) for the co-op rules.

### Character save

`{"version": 5, "character": {...}}`, written atomically. Loading is tolerant: missing fields
take defaults, unknown fields are ignored, unknown item ids are dropped, version-1 saves (the
pre-RPG format) are migrated, v3 added `econ` (title, bounties, buy-back, today's shop
purchases) and item `upgrades`, v4 added `kit` (learned abilities, the ability bar, worn relics,
movement unlocks), and v5 replaced the single level, XP and attributes with `skills`; v1-v4
saves are converted on load ([SKILLS.md](SKILLS.md#old-saves)). Within v5, `quests` (active
quests, story flags, the tracked quest, last talk per NPC) was added with a default; a save
without it is placed in the story on its first session ([QUESTS.md](QUESTS.md)). A save from a newer game
version is refused rather than truncated.

### Account save and economy

`<profile dir>.account.json` (`{"version": 1, "account": {...}}`, same tolerance rules; an
unreadable file is renamed `.broken` instead of overwritten) holds what all characters of a
player share: stash items + coin vault, compendium, unlocked dyes / looks / titles and claimed
milestones (`logic/account.rs`). The economy rules are plain Rust in `logic/` (`balance`,
`shop`, `crafting`, `bounties`, `compendium`, `cosmetics`, `econ`); data in
`crates/client/data/{balance,recipes}.json` (compiled in). Shop stock and bounty notices are
seeded from the world code + the day on the server's clock (`Welcome::server_time`, v11; the
local clock solo), so co-op friends agree even across midnight or with wrong clocks. Hunts go by
the character's visited zones (`bounties::hunts`: kinds from the zone files' spawners, summoned
minions left out; `bounties::board`: the day's draw if its kind is open, else the first open one
in the slot's own order of kinds), the rest of the board is the same for all. The
Godot side is `game/econ.rs` (account, kill/chest/zone hooks, milestones, audio via
`ui_event`) and `game/station.rs` (all station screens, on their own canvas layer).

### Two files, one move

Storing something changes the character's save and the account's, and so does buying a dye, a
milestone or a deed that pays coins, a paid challenge or a piece from the glint shelf. A crash can come between the two writes, so both files keep a log (`ledger`) of
the last 32 such moves with both sides of each (`logic/ledger.rs`; the account's also keeps the last 16 of
every character). `Game::with_account` does the change and writes the log, `save_both` saves,
the character first. When the account is loaded, `Game::stash_settle` reads every character beside it, and
whichever file is behind does what the other already did. Log lines: `[stash]`.

| File | What happens |
| --- | --- |
| character older (a crash, its `.bak`) | gets its side of the moves it lacks; what finds no room in the bag waits in `coop.custody.owed` |
| account older | gets its side from the characters' logs, in order; a full stash grows for it |
| character older by more than the log | what the log still has is done, and the player is told (gear it still holds is not given twice; stacks and coins stored before the gap and taken out after it can double) |
| account older, and some of the moves are in no file any more | before the last gap only what was taken out is done (a deposit could double), after it everything, and the player is told |
| account lost, unreadable without a backup, or from before the log | nothing is done again, the player is told, the logs start anew |
| character from another computer, or put back beside another account | the same, for that character |
| character's file copied | the one furthest on goes on, the copy gets a log of its own |
| character unreadable | left out; when it is back, of what the others' moves went past only what was taken out is done, and the player is told |
| account from a newer version | nothing can be stored, taken or bought into it |

New things that change both files go through `with_account`, and what they change must be in `ledger::Move`
(`save_both_or_undo`: all or nothing if a file can't be written). What a move did to the character beyond bag and
coins (XP, seals, a quest's state) is not in the log: that is why its file is saved first.

Kill rewards: `Game::grant_kill_rewards_for(s, xp, kind, enemy_level, elite, pos)` (kind =
`enemies.json` id or `None` for "the enemy nearest `pos`") scales XP by zone level and elite,
rolls `loot::roll_kill_in(rng, enemy_level, player_level, &KillCtx { kind, biome, zone_level,
elite })` and counts the kill for bounties and the compendium.

## Co-op layer and interest management (protocol v13)

Party HUD, pings, travel to player, trading, world events and synergies are client-side
(`nodes/game/coop*.rs`, rules in `logic/{party,trade,world_events}.rs`); see
[COOP.md](COOP.md). The relay changed in three routing-only ways (`crates/server/src/interest.rs`):
player states go at full rate only between players near each other (far: 5 Hz, unchanged: 2 Hz
keep-alive; vitals at once), each recipient gets only the enemies near it, and the snapshots of
one flush go out as one `ServerMsg::Bundle`. The authority sends dead / dormant enemies only in
every 15th enemy snapshot, so the relay merges snapshots by id into its zone memory.
`--plain-relay` turns the first three off for measurements.

Protocol v14 closes the gaps partial snapshots opened (still routing only): a zone's new
authority first gets the whole remembered zone as a reliable `EntityStates` (before
`AuthorityChanged`), a recipient gets the remembered state of any enemy that comes into its
range (dead / dormant ones between full snapshots included), and `GameEvent::Trade` goes to its
`to` alone in any zone of the world (journaled trades are resolved wherever the two meet).
Remote players interpolate with an adaptive delay that follows the 5 / 20 Hz rates
([COOP.md](COOP.md#scale)).

## Lantern Trials (protocol v15)

Three events were appended: `TrialState(TrialSnap)` (the run's state from the trial zone's
authority), `TrialAct { act, arg, pos }` (a player's request to it) and `TrialNotice { zone,
kind, phase, players }`, which the relay passes to the whole world like chat (the only relay
change: routing). Runs are instanced zones built from their id like the Sounding's rooms; see
[TRIALS.md](TRIALS.md#co-op-and-the-netcode-protocol-v15).

## Lodgings (protocol v16)

One event was appended: `Lodging { to, msg: LodgingMsg }`. With `to` the relay delivers it to
that player alone in any zone of the world (the `Trade` routing); without, in the sender's zone.
Rooms are instanced zones built from their id (`lodge-<owner id>`); the owner's client is the
authority for the layout, and receivers validate every layout. See
[LODGINGS.md](LODGINGS.md#networking-and-saves-protocol-v16).

## Developer tools (protocol v17)

One event was appended: `Dev { line }`, a console command for the zone's enemy authority or for
everyone in the sender's zone. The relay routes it like any zone event. Receivers accept one short
line, only of the world commands, and only with their developer tools on. See
[DEVTOOLS.md](DEVTOOLS.md#playing-with-friends).

## Magic (protocol v24)

Two fields were appended to `PlayerState` (`glow`, `wisp`) and two events: `FocusCast { seq, cast, pos, vel }` and
`FocusLit { seq, pos, entity, how }`, relayed in the zone like any zone event. The status byte of a hit got two flags on top
(it limns, it strikes a light out). See [MAGIC.md](MAGIC.md#network-protocol-v24).

## Companions (protocol v19)

Three fields were appended to `Style` (the end of `Appearance`): the companion's colour, accessory and
bond level, and one event: `Companion { act }` (petted, called, cheer), relayed in the zone. A v18
message is a prefix of its v19 form, but as with every version the server only takes clients of its
own. What a companion does otherwise follows from its owner's replicated animation. See
[COMPANIONS.md](COMPANIONS.md#co-op).

## Instruments (protocol v21)

One event was appended, `Music { to, msg }` (routed like `Lodging`), and `ClientMsg::Clock` /
`ServerMsg::Clock`: the server answers with its time in milliseconds, so clients share a beat without
sending one. Notes travel in batches with their timing and are played a fixed time later. See
[INSTRUMENTS.md](INSTRUMENTS.md#playing-together).

## Scaling notes / future work

- The hub uses one mutex for all worlds; critical sections are short and I/O-free. Shard by world
  if it ever shows in profiles.
- No accounts; names are free text. A player is known by the key their machine made, a world can
  have a password.
