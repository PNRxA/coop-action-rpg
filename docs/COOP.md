# Co-op

Everything that makes playing together more than playing side by side. Networking basics
(relay, zones, authority, downed / revive) are in [ARCHITECTURE.md](ARCHITECTURE.md); quests'
co-op rules in [QUESTS.md](QUESTS.md#co-op-rules).

Code: `crates/client/src/nodes/game/coop.rs` (party HUD extras, pings, Party window, travel,
synergies), `coop_trade.rs` (trade window), `coop_event.rs` (world events), `trials.rs` (Lantern
Trials); pure rules with unit tests in `logic/party.rs`, `logic/trade.rs`,
`logic/world_events.rs`, `logic/trials.rs`; relay side in `crates/server/src/interest.rs`.
Protocol v15 (v13 added the co-op layer; v14 hardened it: journaled trades, trades routed to
their partner in any zone; v15 the trials' state, requests and world-wide notices).

## What was there before

Drop-in joins, a per-zone enemy authority with hand-over, victim-authoritative damage, enemy
scaling by players in the zone, downed / bleed-out / hold-to-revive (Kinship + Tending XP), a
party list (name, Combat level, HP; other zones by name), a single "look here" ping, travel to
an ally from shrine / waypoint menus, emotes, chat, inspect, nameplates, group photos, shared
camp-fire feasts, co-op side quests, shared kill XP. Those are unchanged; the features below
extend them.

## The world goes on

The server keeps the world: a zone is as it was left when somebody comes back, days later or after a
restart ([WORLD_STORE.md](WORLD_STORE.md)).

## Resting together

Fallen enemies return only when someone rests at a shrine or waypoint, and one player's rest
counts for the whole world (everyone reads who rested
and hears it: the bell itself nearby, a distant one elsewhere). It never drops foes on top of anyone: in
a zone with other players in it, only the fallen off everyone's screen come back at once; the
others return once nobody can see the spot, or when the zone has emptied. Details:
[LEVELS.md](LEVELS.md). Smoke stages: `rest-rule`, `rest-coop`, `memory`.

Everyone in a zone sees the same elites: its authority rolls them, the relay remembers them and
the seed they came from for late joiners, the next authority and whoever comes back (stage
`elite-session`). A rest brings other elites to the zones nobody is in; when the last player leaves
the world all of it is forgotten, and the next session draws its own. The bounty board's
notices are the same for the whole party except for hunts, which go by the places each character
has been (stage `bounty-board`).

## Party HUD

- Party list rows (top right) also show the **Kindle** meter (thin orange bar; replicated in
  `PlayerState::kindle`, 5 % steps) and, for players in your zone, a **bearing** (`->12m`,
  8-way arrow and distance in tiles; nothing when they are right next to you). Downed / dead
  players are red.
- **Edge markers**: a party member in your zone who is off screen gets an arrow and their name
  at the screen edge (red with `DOWN` when downed). Live pings off screen do the same, and so
  does a running world event's objective (beacon, quarry or nearest glowing node, with its
  distance). Markers sit on a dark plate edged in their colour, are measured with the font's
  metrics (always fully on screen) and stack instead of overlapping.
- Long names are cut to fit (`~`): party rows show `Name C12` (Combat level) and the bearing;
  the top-right line cuts the world code, or the name of the friend whose world it is, to 12 characters.

## Companions

Everyone sees everyone's companion with its name, colours and accessory, late joiners included (it is
part of the appearance the relay hands out). Perks act on their owner's own drops and harvests only,
so nothing is counted twice. Names show with their owner's nameplate; Settings -> Video can hide other
players' companions. Details: [COMPANIONS.md](COMPANIONS.md#co-op).

## Pings

Tap **Ping** (G / LB) for "here" ("help" while downed); hold it for the **ping wheel**: here
(up), help (right), loot (down), danger (left) by direction or 1-4, release to send. Pings are
`GameEvent::Ping { pos, kind }` (kinds 3 / 4 are new; unknown kinds show as "here"), relayed in
the zone: a coloured marker with the sender's name for 6 s, an edge marker when off screen, and
its own sound per kind (`ping_here` / `ping_help` / `ping_loot` / `ping_danger`). One ping per
0.6 s per player.

## Party window and travel to player

**P** (keyboard), **(R3) world map then (Y)** (gamepad: every button is taken, so the world map
offers it), or Pause menu -> Party opens the Party window: the world map on the left (the
selected member's zone lit) and every party member on the right as a button with what you can
do. Keyboard / gamepad move the focus (Up/Down, D-pad) and confirm (Enter, Jump, (A)); the mouse
hovers and clicks; Esc / (B) / Dash / P close it (without also opening the pause menu). It
lives on its own canvas layer above the HUD, so the quest tracker and player frame never print
over it and mouse clicks reach it. Its hint line follows the device you used last.

- **Travel to** a member in another zone: a 3 s channel (stand still; moving, being hurt or
  going down breaks it; a soft hum plays meanwhile), then you arrive next to them like the
  waypoint menu's "travel to ally". Rules (`logic::party::can_travel`): online only, not while
  down, not within 5 s of fighting, not out of a sealed boss arena, a 20 s cooldown. Travelling
  *into* a boss fight is allowed (late join is supported). The existing shrine / waypoint
  "travel to ally" stays.
- You land next to them (`logic::party::JoinAlly`). If they came only just before you and have not
  said yet where they stand, you wait up to 4 s for it at the waypoint; the wish ends when you
  move, are hurt or busy, they leave, or the arena seals.
- What is said once must be said again to a newcomer (`*_on_player_joined`), and to a new
  authority (`*_on_new_authority`): events of the past are not kept by the server.
- **Trade** with a member standing next to you (within 72 px). You can also walk up to a
  player and press **Up** ("Up: Ada"), which opens a small menu (trade, or a [friendly duel](DUELS.md)): players are candidates of the interaction
  arbiter, but only win when no NPC, station, prop or node is in reach. Not during a running
  Lantern Trial, a boss encounter or within 5 s of a blow given or taken
  (`logic::party::trade_wait`): no prompt, Up does nothing to them, and the Party window's
  Trade says "Trade after the trial" / "Trade after the fight".

## Trading

Ask from the Party window or with Up next to them, then *Trade*; the other player gets an invitation (a chime
and a card for 20 s (longer with the Access options *Messages stay* and *Time to react*; meanwhile the one who asked can ask somebody else, which withdraws it): Jump held for 0.6 s accepts, Dash held declines, or click). The card never holds anybody up: a tap of the two
is a jump or a dash as ever, and a hold (it fills the button) answers only when it began standing still for a third of a second with
nothing pressed; any other press takes it back (`logic/answer.rs`, the same for duels). With Settings -> Access -> Revive on *Tap to
toggle* (the one-handed layouts have that) it is two taps: the first fills the button in a second, the second one after that answers. It
waits while they are down, in a
fight, a trial, a menu or a dialogue, or playing an instrument (which is put away when a trade you
asked for opens). If you ask each other, the trade opens.

The window (`nodes/game/trade_window.rs`) has your bag on the left, both offers in the middle and
the details of the row in focus on the right, for their goods too: stats, the difference to what
you wear, what it sells for. On **Ready** the details list all that changes hands. Pick a bag row
to give it, again to take it back (up to 8 stacks). On the coins Left / Right give by 10, faster
when held; Confirm (or a click) on them changes the step (10, 100, 1000, 10000, 1), so that large sums
need no holding; Ctrl / LT is ten times the step. The mouse has `-10` / `+10`. Esc / B / Start cancels;
Dash does not. Read aloud says the invitation with its keys, what the other side offers once it has
stood for 0.8 s, and that they are ready. **Ready** locks your offer. A change of the other side's offer withdraws your readiness, and
Ready waits a second after one.

A bag that changes under an offer (a pickup lands on an offered stack, coins are lost) is offered
again as it is now, and you are told. The trade ends when somebody goes down, a fight or a trial
begins, or the two are more than twice the asking distance apart.

**Settled by the server (v22).** In a world the server keeps
([WORLD_STORE.md](WORLD_STORE.md#custody)) nobody has to wait for the other player:

1. A side that can use the server gets ready with `TradeStep::ReadyByServer { rev, peer_rev,
   nonce }` instead of `Ready`: the server keeps the world, and both players are known to it.
   Only if both sides said so for the agreed offers does the server settle the trade. Both
   sides decide by these two messages alone, so they decide alike.
2. Each side moves its offer into its saved custody journal and sends it as `StoreOp::Trade`,
   with the other's offer, exactly as it came, as what it wants. The two nonces make the trade's
   number, so it is the same on both sides and new for every trade.
3. The server swaps both halves, or gives each back its own: when they don't match, when
   somebody cancels in time, or when the other half doesn't come within 30 s.

Neither side can offer or agree to something the game can't have made (`logic/plausible.rs`,
[WORLD_STORE.md](WORLD_STORE.md#what-a-client-accepts)): the window says so.

The window says "Settling with the server..." meanwhile. It can be cancelled (`TradeCancel`; too
late if the trade has happened), and closes by itself when no answer can come now. The goods don't
depend on the window: a player who lost the connection or closed the game gets the outcome with
the next join, and the other one has theirs without them. A side that can't send its half after
all sends `Cancel`, and the other calls its half off.

The news ("Traded with ...", quest, Kinship XP) come once, with the server's answer and the other's
goods. After a restart in between they come with the answer.

**Without a store: a journal between the two (v14).** On a server that keeps nothing, and with a
player the server doesn't know, the two clients settle it themselves, as do trades still open in
older saves. When both sides are ready on exactly the same pair of
offers (`rev` numbers), each side first **prepares**: it moves what it gives out of the bag into
a `PendingTrade` saved with the character (`Character::coop.trades`, escrow) and sends
`TradeStep::Prepared { nonce }`. A side **commits** (takes what it gets, saves, a "trade done"
sound) only once it is prepared itself and has heard the other side is prepared or committed,
and then sends `Sync { state: committed }`. Entries are deleted once both sides are known to be
done. A dropped connection or a crash between the halves leaves the journal entries in the
saves; the next time both characters are online in the same world (any zone: since v14 the
relay delivers `GameEvent::Trade` to its `to` alone, wherever they are) each side tells the
other what its entry says (`Sync`), every 5 s until resolved:

| me \ the peer says | none (never prepared / aborted / finished) | prepared | committed |
| --- | --- | --- | --- |
| prepared | abort: escrow back to the bag | commit | commit, forget |
| committed | forget (the peer finished) | keep, tell them | forget |

A side commits only after hearing the peer's nonce from a prepared or committed peer, so both
end up committed or both aborted, never one of each: nothing is duplicated and nothing lost
(`logic/trade.rs` kills a client after every delivered message, both sides, both orders, also with
a third player of the peer's name around, and checks this; smoke stage `trade-crash` kills a real client after saving its escrow and after
committing). Escrowed items are out of the bag while a trade is pending (they can't be sold or
used), and come back if it aborts. Readiness is checked against the bag (still holding what you
offered, room for what you get); anything that still doesn't fit is kept in
your save (`custody.owed`) and goes into the bag when there is room.

- An entry knows its peer by name and by the character's id (`PendingTrade::peer_uid`, from the player's public id and the name; 0 =
  unknown: older saves). With an id only that character is asked and believed; without one the
  name counts, and with two players of that name here nobody is asked until one leaves.
- Cheating is out of scope (a modified client can always give itself items).
- Kinship XP for the first trade with each partner per session only (no back-and-forth farming;
  `logic/exploits.rs` test). Coins and items are conserved.
- Without a store, a peer who never comes back leaves your escrow pending (a toast says so once a
  session, resolved when they return); there is deliberately no time-out, since giving up
  unilaterally could duplicate.

## Friendly duels (protocol v30)

Up next to a player, *Friendly duel...*: a ring, a countdown, up to three rounds with a light of its own instead of health. It costs
nobody anything and leaves only a tally. Everybody in the zone can watch; foes leave the two alone. Rules, weights, netcode:
[DUELS.md](DUELS.md).

## The market and the friends' chest

The players of a world sell to each other at the market stall in the hub, and share a chest beside it.
The server holds both, so nobody has to be online for them: [MARKET.md](MARKET.md).

## World events

One event every **15 minutes** on the server's clock (`Welcome::server_time`; the local clock
solo): kind, zone and start offset (0-4 min into the slot) are a pure function of the slot
number (`logic::world_events::event_of_slot`), so every client on the server agrees without any
message. Every client announces it a minute ahead (a distant horn) and when it begins ("Anyone
can join", a drum-and-brass sting), to those who can get there: not during the tutorial, and to
somebody alone only for zones they have been to. Alone in the tutorial, none starts around you.

| Event | Zones | Goal (1 player, +each extra up to 8) | Lasts |
| --- | --- | --- | --- |
| Lantern Vigil: waves of the zone's own creatures converge on a beacon | combat zones | 10 kills, +5 | 3 min |
| Elite Hunt: a shielded elite quarry (x3 HP) roams the event ground with an escort | combat zones | bring it down | 4 min |
| Glowfall: every node of the zone grows back and is rich | gathering zones | 8 items, +4 | 2.5 min |

- **The event ground** (`logic::world_events::site`, the same on every client): a beacon on the
  longest open floor next to a landmark players know (shrine, then waypoint, spawn, arrivals,
  then the zone's own creature homes), away from gates and exits. Every host zone has one that
  a fresh character can reach (unit test with the movement simulation). Event creatures appear
  at the ends of that floor (flyers above it) and **converge on the beacon** (the authority sets
  their home every tick: homes are not replicated, so a new authority continues the same way).
- **The hunt's quarry** is a walking creature of the zone (crawler / brute / guard / lobber),
  made a shielded elite with x3 HP on top of the usual player scaling. It **roams the event
  ground** between its ends and the beacon, a new point every 18 s on the server clock (the
  same for any authority), its escort following it. It stays within its zone: zones have
  separate authorities, and carrying its HP across a zone change would need state the relay
  doesn't keep, so it doesn't change zones.
- **Readable**: a lantern beacon (lit while it runs, bright when won), a tracker panel (top,
  right of the player frame): name and time left, the goal and progress (the hunt shows the
  quarry's health), a bar, and your own part; from another zone it says where and how to get
  there (waypoint, or travel to a friend there). The objective has an off-screen edge marker
  with its distance. At the end a **results panel** (with a fanfare when completed) shows the
  result, your part, share and rewards; any confirm / back closes it, or it fades after 9 s.
- **Running it**: only while someone is in the zone. Combat zones get 12 dormant extra copies of
  their own creatures (ids 900-911, built identically on every client like boss minions); the
  zone's authority wakes them, makes the hunt's quarry, counts kills and sends
  `WorldEventState` every 2 s and on every change. Gatherers send `WorldEventPoints` for the
  items they gather from their own node copies. A late joiner gets the state within a second
  (the authority sends it when someone enters the zone); a new authority continues from the last
  state it heard (progress only goes up, `Progress::merge`). When the goal is reached, pay-out
  waits 0.75 s so the kill that ended it (its `EntityDied` may arrive after the state) still
  counts for whoever landed it.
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
  there to be paid.
- **Paid once per event per character** (v14, saved in `Character::coop.events`: the last 32
  events by schedule period and slot). Your contribution is saved every 5 s while it changes,
  so a reconnect or a restart mid-event resumes it (`[event] joined ... resumed points=N`), and
  a character already paid isn't paid again by reconnecting (`[event] slot=N already paid`).
  Leaving the zone keeps what you did: if the event ends while you are away you are paid from
  it with the last progress you saw.

## Co-op synergies (Kinship)

- **Kindred Strike**: hitting an enemy that carries a harmful status (burn, chill, poison,
  stagger) someone else put on it does +15 % damage; Kinship XP at most every 3 s per enemy,
  with its own chime. The damage number you see is the boosted one on every client (it used to
  show the un-boosted number unless you were the zone's authority).
- **Shared Hearth**: standing within 48 px of an ally channelling Hearthmend heals you 4 % of
  Max HP per second and trains Kinship; a warm loop plays while it does.
- Eating a camp-fire feast someone else cooked trains Kinship; finishing a world event with
  others too; reviving already did. In the Lantern Trials: opening a lock together, felling a
  tethered foe together, escorting the lantern ([TRIALS.md](TRIALS.md#rewards-no-farm)).
- Side quests: Hask's **Many Lanterns** (complete a world event with a friend) and **Kindred
  Strikes** (5 combos), Pell's **Fair Exchange** (trade with a friend).
- [Challenges](CHALLENGES.md) done at least half with a friend in your zone pay half as many glints
  again. All of them can be done alone.

## Joining, and losing, a server

- The world is built after the server's `Welcome` (`nodes/game/joining.rs`); until then the player sees
  "Connecting..." with a way out. So nobody plays, or earns anything, in a world that is then taken
  away. Refused, unknown name, no address, silence (10 s from the first try to the welcome,
  `net::CONNECT_TIMEOUT`), closed early, another version: back to the page one set out from (`game/play_menu.rs`) with what went
  wrong and what to try (`net::join_failure`), the address and world code kept, and *Play solo
  instead* with the same character. `--connect=` does the same. A cancelled attempt never says hello.
- A connection lost in play goes on solo in the same world at once, with a message.
- The pause menu's *Reconnect* builds the session first, as it always did, and connects behind it: if
  that fails the player had been playing, so the game goes on solo and *Reconnect* is still there.
  Only a refusal (the server was updated meanwhile) leads to the connect screen.

Smoke stages: `join-fails`, `version-mismatch`, `reconnect`.

**With a code** ([HOST_ONLINE.md](HOST_ONLINE.md)): a world hosted from inside a game. The same rules, but the texts name whose world it is, the pause
menu offers what still makes sense (*Reconnect*, *Join again*, *Host again*, or nothing after being removed), and "NAME joined your world" is said in every zone. Host and
guest learn of each other in the host's window and the HUD's corner. Code: `game/play_menu.rs`, `game/host_window.rs`, `game/online.rs`. Smoke stages: `host-online`,
`join-code-fails`, `remove-guest`, `host-quits`, `relayed`, `lily-away`, `lily-hangs`, `full-party`, `host-retry`, `code-many-worlds`, `online-unset`.

## Late join

- **Mid-boss**: the boss state is in the enemy snapshot and the gate in the zone props (stage
  `boss-coop`).
- **Mid-event**: the authority sends the event state when someone enters (stage `world-event`).
- **Mid-dialogue**: a player in a dialogue re-sends `Talking` when someone joins their zone, so
  the newcomer sees the bubble (stage `coop-party`).
- **Mid-trial**: the trial zone's authority sends the run's state when someone enters (stage
  `trials-latejoin`).

## Lantern Trials (protocol v15)

Challenge rooms designed around cooperation: carry a lantern a friend must guard, hold paired
plates on split paths at once, fell tethered foes within seconds of each other. Each run is an
instanced zone (`trial-<kind>-<run>-<level>-<mods>`) whose shared state belongs to the zone's
authority (`GameEvent::TrialState`); players ask it with `TrialAct`, and the whole world hears
`TrialNotice` (the hub's trial board lists open runs). Hand-over, late joiners and a bearer who
disconnects mid-carry (the lantern drops where they were last seen) are covered by the smoke
stages `trials-handover`, `trials-latejoin` and `trials-eight`. Kinship trains on the trials'
co-op moments. Everything else: [TRIALS.md](TRIALS.md).

## Lodgings (protocol v16)

Every character has a room friends can visit: knock at Lanternrest's lodging door (or travel to
a friend who is home from the Party window), see the room as its owner arranged it, live while
they edit, sign the guest book and admire it once a day (Kinship for both). The owner's door is
open, party only (players who shared a zone with them this session) or closed. Details:
[LODGINGS.md](LODGINGS.md).

## Music (protocol v21)

Players hear each other's instruments in time: a fixed quarter second late, or exactly a bar late to a
beat the zone shares. Tunes can be recorded and given. [INSTRUMENTS.md](INSTRUMENTS.md#playing-together).

## Ranged weapons (protocol v18)

`ShotLoosed` starts the same flight on every screen in the zone; only the shooter tests it against
foes (`EntityHit`, like a slash) and says with `ShotEnded` where it stopped. No friendly fire. Someone
shooting from afar rouses foes, someone in melee keeps a boss to its normal pattern. Limits, wire
format: [RANGED.md](RANGED.md#network-protocol-v18).

## Focuses (protocol v24)

`FocusCast` and `FocusLit` show a friend's needles, coals, knots and burning ground, `PlayerState::wisp` their wisp. No
friendly fire. Foes they hit are **limned**: your next blow, shot or ability on such a foe does 60 % more, strikes the light out and cools
the caster's focus, so a caster and a friend who hits hard feed each other. Wire format, limits:
[MAGIC.md](MAGIC.md#network-protocol-v24).

## The Galewell and the Sounding (act 4)

- Gusts and updrafts run on the wall clock like the vents: every client sees the same cycle and
  moves its own player; enemies ignore the wind. The Soughmother's inhale pulls each player
  toward her mouth on that player's own client, from her replicated state (no messages).
- Galeshrikes rake *airborne* players: the authority infers "airborne" for remote players from
  their animation (jump, fall, dash, down-slash, wall slide). Cairnwardens link with the
  nearest other warden on the authority's side; the link (`r`) is in the wire state, so every
  client shows the ward ring and a new authority continues it.
- The Soughmother's lances are per player (one on each, more per phase; the second volley from
  phase 2 is marked on everyone anew), her second swoop goes for whoever is nearest then (passes
  and volleys left are in the wire state, so a new authority finishes them), her summons and
  stagger meter scale with the party like the other bosses; the arena takes late joiners and
  hand-over exactly as the Kilnwraith's (smoke `boss3-coop`).
- **The Sounding** needs no protocol change: a room's zone id carries its week, run, depth and
  modifiers, so drop-in mid-run is travel-to-ally into that zone; landing votes are shared prop
  state. Details: [ENDGAME.md](ENDGAME.md).

## The Slackwater (act 5)

- Tides run on the wall clock: every client sees the same water without a message and floats its
  own player. The Falselight's flood and its beam are functions of its replicated state, so late
  joiners and a new authority see the same water and the same light; each client checks the beam
  against its own player.
- A Brinechoir's chord is applied by the zone's authority; the HP reaches the others in the
  snapshots. The Falselight throws more barnacles and flares and calls more helpers with more
  players, and its stagger meter grows (smoke `boss4-coop`).

## Scale

**Fights.** Foes gain 60 % HP and 20 % damage per further player, for up to eight. Mixed parties of pilots (blade, bow, wisplamp, spindle,
censer, arbalest, blade, sling in that order; one run each) beat the bosses at the first try with nobody down, a little faster the
more they are:

| Boss (level) | 2 players | 4 | 8 |
| --- | --- | --- | --- |
| Lantern Colossus (30) | 163 s | 141 s | 121 s |
| Counterpoise (66) | 238 s | 222 s | 188 s |

**The network.** Measured on the shared 4-core development machine (debug game builds, release relay).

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

**Interest management, made safe (v14).** Partial snapshots had three gaps, now closed in the
relay (routing only): a **new authority** first gets the whole remembered zone (reliable, before
`AuthorityChanged`), so far enemies don't come back with stale HP or dead ones alive; an enemy
that **comes into a recipient's range** (it walked there, the enemy moved, or it teleported to a
checkpoint) gets its remembered state at once, dead / dormant ones included; and a **late
joiner** gets the merged zone memory. On the client, **remote players** use an adaptive
interpolation delay (the longest of the last few gaps between moving samples +10 % + 30 ms,
0.1-0.4 s, changing at most 0.4 s per second), samples are spaced at the sender's 20 Hz even when
they arrive together, and hit-stop pauses the puppet's clock instead of making it catch up.
Measured: a runner at 5 Hz with 30 ms jitter showed 24 visible jumps in 18 s with the old fixed
0.1 s delay (worst 27 px in a frame) and none with the new one (`logic::interp` tests); smoke
`net-interest` (a far client watching a fighter cross the near / far boundary in Slag
Galleries): 0 jumps, worst 607 px/s on screen, 0.31 s delay while far; `coop-eight` (8 real
clients fighting): at most 2 frames faster than real movement per run (pogo bounces).

What changed: the relay's interest management and bundling (`crates/server/src/interest.rs`,
see [ARCHITECTURE.md](ARCHITECTURE.md#co-op-layer-and-interest-management-protocol-v13)) and the
lighter enemy snapshots. The smoke stage `coop-crowd` runs 30 fake players plus 2 game clients
in one zone.

## Tests

- Unit tests: `logic::world_events` (schedule, scaling, contribution and reward maths, every host
  zone has reachable event ground, paid once and contribution saved), `logic::trade` (state
  machine, commit, no loss, a client killed at every step of the journal, save round trip, both
  sides choosing the same way), `logic::custody` (trades by the server, anyone killed at any step),
  `logic::party` (markers, travel rules, combos), `logic::interp` (5 Hz smoothness, bursts,
  hit-stop), `logic::interact` (players only when nothing else is in reach), `logic::exploits`
  (trading mints nothing), `interest` and `hub` in the relay, relay tests for the hand-over
  snapshot, range entry and trades routed across zones.
- Smoke stages: `coop-party` (pings, mid-dialogue late join, a saved trade), `coop-travel`,
  `revive-far` (a revive never takes anyone to their last shrine, a bleed-out does),
  `ally-late` (the ally's position comes late), `talk-quit` (someone leaves mid-dialogue),
  `world-event` (a vigil to its goal with late joiners; a client killed mid-event resumes and is
  paid once; a paid client that restarts isn't paid again), `world-event-hunt` (the quarry
  roams; the authority quits mid-hunt), `world-event-rush` (Glowfall with three gatherers),
  `world-event-solo` (each kind completed alone), `trade-crash` (no store), `trade-server` (a client dies
  before its half is sent, while it waits at the server, and with the goods just saved),
  `net-interest`, `coop-eight`,
  `trade-music` (no note answers an invitation), `market-one-hand` (trade and market with one hand), `coop-input` (real keyboard, mouse and gamepad on the co-op screens), `coop-crowd`; plus the
  existing `boss-coop`, and for act 4 `boss3-coop` and `sounding-coop` (a third player drops
  into a running dive).
- `--world-event=<kind>[@zone][:period[:duration]]` replaces the schedule (every client of a test
  passes the same value): e.g. `vigil@mossgate_walk:60:50`. `--prof-test=gather` is a gatherer
  bot; `--trade-crash=prepared|committed` exits right after saving that trade step;
  `--interp-log` logs on-screen smoothness of remote players; `--walk-to=SECS:X` sends the fight
  bot somewhere.
