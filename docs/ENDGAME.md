# The Sounding (endgame)

The Galewell's wardens measured the deep with a lantern line. The **Sounding** is the game's
repeatable endgame: a dive, fathom by fathom, into rooms remixed from the rest of the world, for
one player or any number. Rules: `crates/sim/src/sounding.rs` (pure, unit-tested); play:
`crates/client/src/nodes/game/sounding.rs`.

## Playing it

- **The well** stands in the Windbreak Gallery (the Galewell's rest stop). Up at it: *Descend*
  starts a new dive; party members already down are listed (*Travel to Ann (The Sounding -
  Fathom 7)*, the same travel-to-ally as everywhere); your deepest fathom ever and this week.
- **A fathom** is a room built from an existing combat zone: its exits are walled up, chests,
  NPCs, nodes, gates and stations are gone, every enemy spawner is re-rolled from the fathom's
  roster (ground slots stay ground kinds, air slots air kinds; deeper fathoms mix more kinds, a
  hushpiper gets two dormant hushmotes), hazards stay. You arrive at the **lantern line** (in a
  room entered from above, it stands where you land).
- **Clear every foe** and the line glows: the fathom's reward is paid (once per run and depth),
  your records update, and Up at the line offers *Go deeper* or *Climb out* (back to the
  gallery's waypoint). Fallen foes stay down inside a run (unless Pack Hunters is on).
- **Every fifth fathom is a landing**: no foes, the line offers three modifiers for the rest of
  the run (never one already running). Everyone votes (Up, pick one; the tally shows on the
  list); the first to go deeper decides for the landing by the votes (most votes, a tie goes to
  the upper option), and everyone who follows goes to the same room.
- The HUD line under the zone name shows the fathom and the run's modifiers.
- **Death** sends you to your last checkpoint as anywhere; rejoin your party with
  travel-to-ally from the well (or any waypoint).

## Rooms and the weekly seed

A room is fully described by its zone id, `sounding-<week>-<run>-<depth>-<mods>` (hex, at most
29 characters): the week number of the **server's clock** (the local clock solo), a run number
(from the start minute and the starter's player id, so parallel parties in one world don't
share rooms), the 1-based fathom, and the bit mask of the run's modifiers. Which zone a fathom is
remixed from and its roster are a function of the **week** and the depth only, so everyone who
dives that week sees the same rooms in the same order (never the same room twice in a row) and
the same landing offers: compare depths with friends. Pool: 24 combat zones from all six biomes
(`ROOM_POOL`); landings use the Hushed Reliquary. Rooms are never sent, only their ids, so a change
of `ROOM_POOL` or of the rosters (`GROUND`, `AIR`, ...) needs a bump of `PROTOCOL_VERSION`, though no
message changes: otherwise two builds in one dive stand in different rooms.

## Modifiers (10)

| Modifier | Effect | Reward |
| --- | --- | --- |
| Thick Hide | foes +40% HP | +15% |
| Sharp Teeth | foes hit 30% harder | +15% |
| Elite Tide | every third spawner is an elite | +15% |
| Swift Foes | foes move and recover 20% faster | +15% |
| Squalls | two gust lanes sweep every room | +10% |
| Glass Lantern | you deal and take 25% more damage | +10% |
| Thin Air | healing halved | +10% |
| Volatile Deep | every foe bursts when it falls (the volatile elite's fused blast) | +15% |
| Pack Hunters | fallen foes rise again after 25 s: the room clears when all are down at once | +20% |
| Deep Pressure | depth toughens foes twice as fast | +20% |

## Scaling

- Every room is **level 50** (enemies, kill XP, loot level): the Sounding never outlevels the
  story, so it can't become a gear treadmill.
- Depth: foes +5% HP and +2.5% damage per fathom (from fathom 2), up to fathom 40; Deep
  Pressure doubles the slopes. Modifiers multiply on top.
- More players: the usual co-op scaling (HP per player in the zone, more elites, boss-style
  summon counts), recomputed as people drop in and out. Everything is applied by every client
  from the room id (`enemy_ai::set_room_rules`), so authority hand-over and late joiners need
  nothing new.

## Rewards (no power creep)

- **Per fathom cleared**, once per run and depth: `(25 + 5 x depth) x (1 + modifier bonuses)`
  coins (depth counts up to 30; at most a few hundred per room) and flat Wayfaring XP scaled the
  same way. Going back up or replaying a fathom of the same run pays nothing; a new run pays
  from the top again, about what clearing the same zones in the world pays (see
  `logic/exploits.rs`).
- **Records** per character (`SoundingSave`, a defaulted save field): deepest fathom ever,
  deepest this week.
- **Milestones** (deepest fathom ever): 5 the Fathom Cloak, 10 the Line-Walker's Lamp Hood and
  the title *Deep-Sounded*, 15 the Fathom Ray companion, 20 the Deep-Sounded Coat and the Fathom
  Line badge (cosmetics source `sounding`, `tools/artgen/cos_catalog.py`).
- Fathoms cleared also count for [challenges](CHALLENGES.md) (3 for a daily, 10 for a weekly), from
  Combat 40.

## Co-op and the netcode

- No protocol change: the room id is the zone id. Zone authority, hand-over, zone memory (a
  half-cleared room stays half-cleared for whoever comes back), interest management and
  travel-to-ally work as for any zone. Sounding rooms are never world-event zones.
- Landing votes travel as shared prop state (`GameEvent::PropChanged`): each voter's pick under
  `sounding/vote/<player id>`, the first descender's decision under `sounding/decision` (state
  255 = no modifier). The server remembers both for the zone, so late joiners at a landing see
  the votes and follow the same line.
- Rooms are built on demand by each client (`sounding::build_room`, deterministic) and inserted
  into its world when travelling or entering; they are not saved as the last zone, not
  discovered, and not drawn on the world map.
- A room is entered at its base zone's spawn, except shaft zones whose spawn can't reach every
  foe once the exits are walled (`ROOM_ENTRY`: the Hollow Drop and the Prism Chimney are
  entered from the top). Ceiling droppers' spawners take fliers from the air roster (a walker
  on a ceiling could fall into a pit no one can reach).

## Tests

- `cargo test -p coop-sim sounding`: id round trip and length, the week seed (same rooms and
  offers for everyone in a week, a new dive next week, no repeats), landings, depth and
  modifier scaling, rewards bounded and paid once per run and depth, vote tallies, room
  building (walled exits, stripped objects, re-rolled roster, the line, squalls, deterministic).
- `cargo test -p coop-client every_room_of_many_weeks_can_be_cleared`: a sweep over 360 weekly seeds, 20 fathoms each
  (the first offer voted at every landing): every room has foes and every walker, turret or
  warden lands on a floor a player without movement unlocks can reach from the room's entry.
- Smoke `sounding` (solo: three dives with fixed weekly seeds, `--sounding-seed=<week>:<run>`,
  from the well through a landing vote to a cleared fathom 6: one votes Pack Hunters into an
  eight-foe room, one dives through the Prism Chimney, one votes Squalls) and `sounding-coop`
  (two divers on a fixed seed; a third drops in mid-run through travel-to-ally and builds the
  same room). Test hook `--sounding-bot=<depth>`: start a dive at the well and go deeper as soon
  as a fathom is clear, voting the first offer at landings; every second it steps next to the
  nearest standing foe unless one is at hand (the fight bot only finds foes on its own floor).
- The old flake: the stage used the real week, the bot stopped helping at its last fathom (the
  fight bot alone had to find every foe of that week's room) and stepped to a foe only every
  4 s, so a week whose fathom 6 rolled Pack Hunters (foes rise after 25 s) into a room of seven
  or more never cleared.
