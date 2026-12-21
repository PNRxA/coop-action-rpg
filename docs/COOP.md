# Co-op

Everything that makes playing together more than playing side by side. Networking basics
(relay, zones, authority, downed / revive) are in [ARCHITECTURE.md](ARCHITECTURE.md); quests'
co-op rules in [QUESTS.md](QUESTS.md#co-op-rules).

Code: `crates/client/src/nodes/game/coop.rs` (party HUD extras, pings, Party window, travel,
synergies), `coop_trade.rs` (trade window), `coop_event.rs` (world events); pure rules with unit
tests in `logic/party.rs`, `logic/trade.rs`, `logic/world_events.rs`; relay side in
`crates/server/src/interest.rs`. Protocol v13.

## What was there before

Drop-in joins, a per-zone enemy authority with hand-over, victim-authoritative damage, enemy
scaling by players in the zone, downed / bleed-out / hold-to-revive (Kinship + Tending XP), a
party list (name, Combat level, HP; other zones by name), a single "look here" ping, travel to
an ally from shrine / waypoint menus, emotes, chat, inspect, nameplates, group photos, shared
camp-fire feasts, co-op side quests, shared kill XP. Those are unchanged; the features below
extend them.

## Party HUD

- Party list rows (top right) also show the **Kindle** meter (thin orange bar; replicated in
  `PlayerState::kindle`, 5 % steps) and, for players in your zone, a **bearing** (`->12m`,
  8-way arrow and distance in tiles; nothing when they are right next to you). Downed / dead
  players are red.
- **Edge markers**: a party member in your zone who is off screen gets an arrow and their name
  at the screen edge (red with `DOWN` when downed). Live pings off screen do the same.

## Pings

Tap **Ping** (G / LB) for "here" ("help" while downed); hold it for the **ping wheel**: here
(up), help (right), loot (down), danger (left) by direction or 1-4, release to send. Pings are
`GameEvent::Ping { pos, kind }` (kinds 3 / 4 are new; unknown kinds show as "here"), relayed in
the zone: a coloured marker with the sender's name for 6 s, an edge marker when off screen, and
a sound per kind. One ping per 0.6 s per player.

## Party window and travel to player

**P** (or Pause menu -> Party online) opens the Party window over the world map: every party
member, where they are, and what you can do:

- **Travel to** a member in another zone: a 3 s channel (stand still; moving, being hurt or
  going down breaks it), then you arrive next to them like the waypoint menu's "travel to ally".
  Rules (`logic::party::can_travel`): online only, not while down, not within 5 s of fighting,
  not out of a sealed boss arena, a 20 s cooldown. Travelling *into* a boss fight is allowed
  (late join is supported). The existing shrine / waypoint "travel to ally" stays.
- **Trade** with a member standing next to you (within 72 px).

## Trading

Ask from the Party window; the other player gets an invitation (Jump accept, Dash decline;
20 s). Each side builds an offer (up to 8 bag stacks and coins), then presses **Ready**, which
locks that offer. When both sides are ready on exactly the same pair of offers (`rev` numbers),
each client **commits its own half** at once: takes what it gave out of the bag, puts what it got
in, adjusts coins, saves. Any change of the other side's offer withdraws your readiness.

- From each player's point of view a trade happens completely or not at all (one in-memory
  change, then one atomic save). Readiness is checked against the bag (still holding what you
  offered, room for what you get); anything that still doesn't fit pops out at your feet.
- Cheating is out of scope (a modified client can always give itself items). If a connection
  drops between the two commits, one side may have traded and the other not; nobody loses
  anything they didn't agree to give.
- Kinship XP for the first trade with each partner per session only (no back-and-forth farming;
  `logic/exploits.rs` test). Coins and items are conserved.

## World events

One event every **15 minutes** on the server's clock (`Welcome::server_time`; the local clock
solo): kind, zone and start offset (0-4 min into the slot) are a pure function of the slot
number (`logic::world_events::event_of_slot`), so every client on the server agrees without any
message. Every client announces it a minute ahead and when it begins ("Anyone can join"), and
shows a tracker line (top centre) with what, where and how long.

| Event | Zones | Goal (1 player, +each extra up to 8) | Lasts |
| --- | --- | --- | --- |
| Lantern Vigil: waves of the zone's own creatures | combat zones | 10 kills, +5 | 3 min |
| Elite Hunt: a shielded elite (x5 HP) with an escort | combat zones | bring it down | 4 min |
| Glowfall: every node of the zone grows back and is rich | gathering zones | 8 items, +4 | 2.5 min |

- **Running it**: only while someone is in the zone. Combat zones get 12 dormant extra copies of
  their own creatures (ids 900-911, built identically on every client like boss minions); the
  zone's authority wakes them, makes the hunt's quarry, counts kills and sends
  `WorldEventState` every 2 s and on every change. Gatherers send `WorldEventPoints` for the
  items they gather from their own node copies. A late joiner gets the state within a second
  (the authority sends it when someone enters the zone); a new authority continues from the last
  state it heard (progress only goes up, `Progress::merge`).
- **Scaling**: the goal and the number of creatures awake at once grow with the most players
  seen in the zone (capped at 8 for scaling, any number can join); the goal never shrinks when
  someone leaves. Enemy HP / damage also scale as usual.
- **No griefing**: nothing a player does can fail an event for others. It ends when its goal is
  reached or its time runs out (then a smaller reward by progress).
- **Contribution and rewards** (each player for themselves, `logic::world_events::reward`):
  points for kills you hit (10), items you gathered (6), revives (12) and time there (0.1/s).
  Your share compares your points to a fair share *for the time you were there*, so a late
  joiner who pulls their weight gets a full share and a healer who mostly revives still gets a
  real one (0.35-1.3). Coins and XP scale with the zone level, success, share and party size;
  a completed event adds loot rolls. With other players: Kinship XP. You need points or 15 s
  there to be paid; an event pays once per session.

## Co-op synergies (Kinship)

- **Kindred Strike**: hitting an enemy that carries a harmful status (burn, chill, poison,
  stagger) someone else put on it does +15 % damage; Kinship XP at most every 3 s per enemy.
- **Shared Hearth**: standing within 48 px of an ally channelling Hearthmend heals you 4 % of
  Max HP per second and trains Kinship.
- Eating a camp-fire feast someone else cooked trains Kinship; finishing a world event with
  others too; reviving already did.
- Side quests: Hask's **Many Lanterns** (complete a world event with a friend) and **Kindred
  Strikes** (5 combos), Pell's **Fair Exchange** (trade with a friend).

## Late join

- **Mid-boss**: the boss state is in the enemy snapshot and the gate in the zone props (stage
  `boss-coop`).
- **Mid-event**: the authority sends the event state when someone enters (stage `world-event`).
- **Mid-dialogue**: a player in a dialogue re-sends `Talking` when someone joins their zone, so
  the newcomer sees the bubble (stage `coop-party`).

## The Galewell and the Sounding (act 4)

- Gusts and updrafts run on the wall clock like the vents: every client sees the same cycle and
  moves its own player; enemies ignore the wind. The Soughmother's inhale pulls each player
  toward her mouth on that player's own client, from her replicated state (no messages).
- Galeshrikes rake *airborne* players: the authority infers "airborne" for remote players from
  their animation (jump, fall, dash, down-slash, wall slide). Cairnwardens link with the
  nearest other warden on the authority's side; the link (`r`) is in the wire state, so every
  client shows the ward ring and a new authority continues it.
- The Soughmother's lances are per player (one on each, more per phase), her summons and
  stagger meter scale with the party like the other bosses; the arena takes late joiners and
  hand-over exactly as the Kilnwraith's (smoke `boss3-coop`).
- **The Sounding** needs no protocol change: a room's zone id carries its week, run, depth and
  modifiers, so drop-in mid-run is travel-to-ally into that zone; landing votes are shared prop
  state. Details: [ENDGAME.md](ENDGAME.md).

## Scale

Measured on the shared 4-core development machine (debug game builds, release relay).

**Fake players, one zone** (`cargo run --release -p coop-server --example crowd -- URL N 15
PID`: everyone in Rootwound, two thirds running back and forth over 2400 px, one third idle,
swings and hits twice a second, an authority sending 24 enemies at 15 Hz; payload bytes received
per client, relay CPU of one core):

| Players | Before (v12 relay) | After (v13) |
| --- | --- | --- |
| 2 | 12.3 KB/s, 32 msg/s, 0.6 % | 6.3 KB/s, 28 msg/s, 0.7 % |
| 4 | 19.4 KB/s, 80 msg/s, 1.7 % | 11.0 KB/s, 61 msg/s, 1.4 % |
| 8 | 24.7 KB/s, 174 msg/s, 3.1 % | 14.4 KB/s, 101 msg/s, 1.7 % |
| 16 | 31.1 KB/s, 355 msg/s, 5.3 % | 18.0 KB/s, 185 msg/s, 4.0 % |
| 30 | 40.2 KB/s, 672 msg/s, 10.6 % | 21.9 KB/s, 302 msg/s, 8.7 % |

**Real game clients** (headless fight bots in Rootwound for a minute, average `[net] traffic`
in per client): 2 players 9.9 -> 4.2 KB/s, 4 players 15.6 -> 6.7 KB/s, 8 players 9.8 KB/s
(after). The bots crowd around the same enemies, so here the gain is the enemy snapshot
(dead / dormant enemies only once a second), not distance.

What changed: the relay's interest management and bundling (`crates/server/src/interest.rs`,
see [ARCHITECTURE.md](ARCHITECTURE.md#co-op-layer-and-interest-management-protocol-v13)) and the
lighter enemy snapshots. The smoke stage `coop-crowd` runs 30 fake players plus 2 game clients
in one zone.

## Tests

- Unit tests: `logic::world_events` (schedule, scaling, contribution and reward maths),
  `logic::trade` (state machine, commit, no loss), `logic::party` (markers, travel rules,
  combos), `logic::exploits` (trading mints nothing), `interest` and `hub` in the relay.
- Smoke stages: `coop-party` (pings, mid-dialogue late join, a saved trade), `coop-travel`,
  `world-event` (a vigil with two late joiners), `coop-crowd`; plus the existing `boss-coop`,
  and for act 4 `boss3-coop` and `sounding-coop` (a third player drops into a running dive).
- `--world-event=<kind>[@zone][:period[:duration]]` replaces the schedule (every client of a test
  passes the same value): e.g. `vigil@mossgate_walk:60:50`.
