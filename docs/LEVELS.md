# Levels: zones, the world graph and props

The world is a set of **zones** (rooms a few screens large) in `godot/levels/*.zone`, connected
by exits. Each zone is a small, readable text file; the game builds tile maps, collision,
decorations, props and enemy spawners from it at load time. Pure parsing/validation lives in
`crates/client/src/logic/{zone,world,autotile}.rs` (unit-tested); the Godot side is
`nodes/zone_view.rs` (tiles + backdrop), `nodes/props.rs` and `nodes/game/travel.rs`.

```sh
just levels          # or: cargo run -p coop-client --bin validate-levels
```

checks that every zone parses, every exit leads to an exit that leads back (on the opposite
edge), the world-map rectangles don't overlap and every zone is reachable from the start zone.
`cargo test` runs the same check (`game_levels_are_valid`).

## Zone file format

```text
// Comments start with // (only in the header; `#` is solid rock in the grid).
zone mossgate_walk           id: [a-z0-9_], must match the file name
name Mossgate Walk           shown on the zone banner and world map
biome ruins                  tileset + backdrop: ruins | crystal | foundry | gale | tide | dusk | eaves
map -250 -164                top-left of the zone in world tiles (world map layout)
start                        exactly one zone: where new players arrive (the hub)
seed 7                       optional: decoration randomness (defaults to a hash of the id)
decor none                   optional: turn off automatic grass/rocks/vines (default auto)
exit 1 sunken_belfry 2       cells '1' lead to exit '2' of zone sunken_belfry
exit 2 hub 1
resume 2 until rootwound     optional: see "Barriers" below
legend g gate lever=L        bind a grid char to an object (see the table below)
legend a sign Mossgate Walk.\nThe scaffold climbs to the Sunken Belfry.
grid
#####################.....##########
2..................................#
2...a......L.......g...........P...#
####################################
end
```

One grid char = one 16x16 tile. All rows must be the same width.

### Terrain and exits

| Char | Meaning |
| --- | --- |
| `#` | solid rock (autotiled; the map edge counts as rock) |
| `=` | one-way platform (jump up through it, stand on it) |
| `.` | air |
| `1`-`9` | exit cells (air). An exit's cells must touch exactly one map edge. |

Exits pair up two-way: `exit 1 b 2` in zone `a` needs `exit 2 a 1` in zone `b`, on the opposite
edge (left <-> right, top <-> bottom). Walking into the exit cells (body centre) fades to the
other zone. The arrival point is computed: two tiles in from a side exit, standing on the floor;
just below a top exit (you fall in); on the nearest ledge beside a bottom exit (you jumped up
through it). The validator fails if no floor is found.

### Objects (built-in chars; `legend` adds or overrides)

| Char | Object | `legend` form |
| --- | --- | --- |
| `P` | player spawn (exactly one per zone) | `spawn` |
| `E` | enemy spawner, Shellgrub crawler | `enemy <kind> [elite] [summon]` (kind key from `data/enemies.json`) |
| `S` | checkpoint shrine (respawn point, heals; Up = rest / travel to ally) | `shrine` |
| `C` | treasure chest (Up opens; loot via the chest hook) | `chest [id]` |
| `G` | gate, opens when every enemy in the zone is down | `gate clear` / `gate room=<tiles> [latch]` / `gate lever=<char>` / `gate boss` / `gate trial=<n>` (a trial's start gate 0 / lock n) |
| `L` | lever (Up or a slash pulls it; opens gates bound to its char) | `lever` |
| `o` / `x` | breakable pot / crate (slash it) | `pot` / `crate` |
| `^` | floor spikes (damage + knockback) | `spikes` / `spikes down` (ceiling) |
| `$` | merchant NPC (Up = talk; opens the shop) | `merchant` |
| `W` | waypoint (lit per character when touched; Up = rest / fast travel / travel to ally) | `waypoint` |
| `V` | steam vent in the floor: hisses 0.8 s, then a scalding column `height` tiles tall for 1 s, every `period` s (offset `phase`) | `vent [period] [phase] [height]` (defaults 3.2 0 4) |
| `~` | crumbling ledge (one tile, surface on the cell's top): shakes 0.5 s under whoever stands on it, falls, re-forms 3.5 s later; shared in the zone | `crumble` |
| `<` / `>` | conveyor belt segment (solid, top half of its cell — put it in the floor row): carries what stands on it left / right at 50 px/s | `conveyor left\|right\|<speed>` |
| — | gust lane (Galewell): `w` x `h` tiles from this cell (its bottom-left); a pennant flutters 0.9 s, then it shoves players `left`/`right` for `on` s every `period` s (offset `phase`); wall clock, shared for free; a dash cuts through | `gust left\|right <w> <h> [period] [phase] [on]` (defaults 5 0 1.8) |
| — | updraft (Galewell): a column two tiles wide rising `h` tiles from this cell that lifts players (Down sinks out); with a `period` it runs `on` s of every period, sputtering before it stops (0 = always on) | `updraft <h> [period] [phase] [on]` |
| — | tide (Slackwater): a basin of water `w` tiles wide whose floor is the bottom of this cell (its bottom-left), the surface `low`..`high` tiles over it on the wall clock: low, a bell and bubbles for 1.6 s, rise, high, ebb. `period` 0 = still water at `high` | `tide <w> <low> <high> [period] [phase]` (default period 24) |
| — | flood (boss arenas): a dry basin the zone's boss fills to `high` (`enc_boss_flood`) | `flood <w> <high>` |
| — | hollow (the Plumbless): `w` x `h` tiles from this cell (its bottom-left) in which players weigh 0.42 times (`light`: a full jump is 7.9 tiles) or 1.6 times (`heavy`: 2 tiles) the usual; `turn` is light for half of `period` and heavy for the other half on the wall clock, with a chime and trembling lines 1.6 s before each change. Foes, shots and loot don't care. Where two overlap, the stronger pull counts | `hollow <w> <h> light\|heavy\|turn [period] [phase]` (default period 16, at least 10) |
| — | scale (boss arenas): a hollow the zone's boss tips, one side heavy, the other light (`enc_boss_tilt`) | `hollow <w> <h> scale` |
| — | shaft of light (the Eaves): `w` x `h` tiles from this cell (its bottom-left) in which `dust` bears. Without `period` always there; with one open for `on` s of every `period` s (default half of it), at least 5 s, and shut for 2 at least | `shaft <w> <h> [period] [phase] [on]` |
| — | sweeping shaft: the same, but it walks `dx` tiles (negative: left) and back in one `period`, resting 2 s at each end | `shaft <w> <h> sweep <dx> <period> [phase]` |
| — | wakelamp (the Eaves), on a floor: burns while a player is beside it (26 px) and `burn` s after. Its light is `w` x `h` tiles; `dx` `dy` is the light's bottom-left cell from the lamp's, as in `platform` (`dy` negative = up, 1 = the row of the floor it stands on) | `wakelamp <dx> <dy> <w> <h> [burn]` (default 8, 4 to 15) |
| — | dust: a cell of one-way ledge, surface on the cell's top, there while any light covers the cell's middle; dotted otherwise. Players only: foes, shots and loot go through it | `dust` |
| — | the Sounding well (the endgame's entrance; Up = start or join a dive, [ENDGAME.md](ENDGAME.md)) | `sounding` |
| — | Lantern Trials ([TRIALS.md](TRIALS.md)): the Trial Gate (hub; `place` allowed), a trial room's bell, its lantern's start and altar, a pressure plate of lock n | `trials` / `trial_bell` / `trial_lantern` / `trial_altar` / `plate <n>` |
| `?` | secret wall: drawn as rock (autotiled with it), but you can walk through it; turns see-through while you're inside | `hidden` |
| — | decorative prop from `props/props.json` (e.g. `furnace`, `anvil_stack`, `crucible`, `pipe_valve`, `chain_hoist` — the hoist hangs from the ceiling, so its cell is the air cell right under the rock) | `prop <sheet>` |
| `&` / `%` / `!` | forge / stash chest / bounty board (Up = open the station screen) | `forge` / `stash` / `board` |
| — | the players' market / the friends' chest (hub; `place` allowed; Up = its screen) | `market` / `friends_chest` |
| — | moving platform: travels `dx`,`dy` tiles and back | `platform <dx> <dy> [speed px/s]` |
| — | resource node (`professions.json` `nodes`): every player harvests their own copy; `rich` = always rich | `node <kind> [rich]` |
| — | production station: `kitchen`, `still` or `campfire` (Up = its station screen) | `station <id>` |
| — | signpost with text (`\n` = new line); it is drawn as a plain notice that points nowhere, so name the way in the text | `sign <text>` |
| — | named NPC (`data/npcs.json` id), standing on the bottom of its cell; shown when its `appear` condition for this zone holds for the character (rescued NPCs move into the hub); Up = talk ([QUESTS.md](QUESTS.md)) | `npc <id>` (usually `place <x> <y> npc <id>`) |
| — | the zone's named mini-boss ([MINIBOSSES.md](MINIBOSSES.md)), its feet on the bottom of the cell (one that flies hangs there); at most one per zone, no spawner: gates, quests and enemy ids don't know it. See [Mini-bosses' places](#mini-bosses-places) | `place <x> <y> miniboss <key>` |
| `"` `,` `v` `l` `m` `*` `r` `k` | decorations: grass, rocks, vine, lantern, mushrooms, crystal, roots, skull | `deco <name>` |

**Designing with water.** From the surface a jump is a full jump, but a floating body hangs
1.25 tiles deep: a ledge is reachable up to **one tile above high water** (plan for that, not
for 3). Leave a way out at low water too, or make sure the wait is short (periods up to 24 s;
the tide may not move faster than 120 px/s). A basin is a rectangle: it also covers rock and side
rooms inside its x range below its surface, so line it up with the walls. Water over your head
lifts you off the bed unless you hold Down; ceilings with `spikes down` over a drowned passage
make "low water only" without ever locking anyone in. `prop tide_bell` / `prop tide_gauge` follow
the nearest moving basin; `prop ferry_boat` / `prop drowned_light` placed inside a basin ride its
surface.

**Designing with weight.** `cargo test -p coop-client --lib reach` plays the real jumps, waiting
allowed. For routes, plan with less than the limit:

| | rise | flat gap, lip to lip | with the air dash |
| --- | --- | --- | --- |
| ordinary | 3 | 5 | 8 |
| light | 6 (7 at most) | 11 (13 at most) | 13 (15 at most) |
| heavy | 1 | 2 | 4 |

- Every tile of drop on the way adds about one more tile of float in a light hollow.
- A light hollow needs its height: seven tiles over the *highest* take-off, or the jump leaves it and
  the player falls as ever. Hanging blocks may reach into it, not over the middle of a leap.
- The ledges one leaps from stand in the hollow, two tiles or more: who takes off outside it rises five tiles, not seven (test
  `nobody_has_to_leap_from_the_tip_of_a_ledge_into_a_hollow`).
- A light shaft is the cheapest way up and down: ledges on alternate sides, up to 6 tiles apart, and a
  free column between them. Falling in one takes 6 s for 60 tiles, so give the eye something on the way.
- A heavy hollow never holds the only way on unless steps of 1 tile do it. Use it to keep someone on
  the ground: under a low ceiling, or with a foe whose blows are jumped elsewhere.
- In a turning one a player can always wait, so its ledges may be 6 apart too. Periods of 14 to
  18 s: half of it is enough for three or four leaps. Two in sight of each other get phases half a
  period apart, never the same one. Put a `prop plumb_line` where the jump is decided and a
  `prop turn_chime` on the floor there; both follow the nearest hollow (a chime: the nearest that
  turns).
- Whoever falls must get back up: let the hollow over a gap reach down to its floor, with ledges in it.
- The dotted edge is drawn along open cells only: end a hollow at a wall, or a few tiles before one,
  so its edge can be seen.
- `plumb_line`, `hung_lamp`, `slab_chain`, `scale_pan` and `inverted_door` hang: their cell is the air
  cell right under the rock.

**Designing with daylight.** `cargo test -p coop-client --lib lamp_spans -- --nocapture` runs each lamp's span
(`LAMP_ZONE=<id>` one zone, no rebuild) and prints how much of the burn it takes; the same planner tells `reach`, `way_out`
and the rest what light is worth. A player is always taken to be alone. What a level must keep:

| | Limit | Who checks |
| --- | --- | --- |
| dust | some light falls on it at some time | parser |
| wakelamp | rock or a plank under it; from beside it every ledge that only it lights, and firm ground beyond, within 65 % of its burn at an ordinary run | parser; `lamp_spans` |
| its span | at the usual 8 s: 32 tiles of ledge without gaps, 24 with gaps; about 3 tiles more for each second of burn | `lamp_spans` |
| shaft with a period | open 5 s or more, shut 2 s or more | parser |
| sweeping shaft | at most 44 px/s: `period` >= 4 + 0.73 x tiles of way; wide enough that 3 tiles stay firm beside what crumbles behind it (8 tiles do at any speed) | parser |
| an edge of rock one jumps to out of timed light | nobody's home within 5 tiles of it: they come to the edge, and one bump costs the climb and the wait for the light | `cargo test -p coop-sim daylight` |
| where a sweeping shaft lets one off | nobody's home within 5 tiles of the edge, and no castor's anywhere on the far shore: they would push one back into the gap as the light goes | `cargo test -p coop-sim daylight` |
| between ledges | 3 tiles up, 4 across (a full jump is 3 and 5) | `reach` |

- **Under every span a floor** with a way back up to both sides: planks 3 tiles apart, two tiles of the pit left open. Nobody
  waits longer for the way back than for one round of a light.
- Lights may overlap: dust goes only when the last of them does, and doesn't warn while another one takes over.
- The end of a lamp's span is firm ground, with the next lamp there if the way goes on: nothing counts that needs two lamps at once,
  or a friend. A lamp at *both* ends of a span lets one go back.
- Put a lamp where the run begins: the burn runs from the moment one leaves its side. Line the first ledge up with the floor.
- A shaft lies over anything, so set it with `place <x> <y> shaft ...` (any cell, rock too) where its corner is taken.
- Beams lean to the right by up to 7 px at top and bottom; where they fall is exactly the rectangle. Let there be ten tiles of air over a
  shaft or a ceiling near by: it is seen to come from there.
- A light one only stands in (a boss's arena, a landing) needs no dust.

**Placing without the grid.** `place <x> <y> <legend spec>` (header line) puts a `node`,
`station`, `npc` or `wakelamp` at cell (x, y) without editing the grid (it must be a free air cell with something to
stand on below; a `shaft` goes anywhere). Their ids are `<zone>/node<n>` / `<zone>/station<n>` (own counters, so other
object ids never move). Keep nodes 3+ cells and stations 4+ cells from other interactables
(signs, chests, shrines, waypoints, levers): `cargo test` checks it, along with known kinds,
camp-fires only at rest waypoints, and every gathering skill having nodes in every biome. Put a
few plant nodes on high ledges (wall-jump / double-jump reach). Pools are 3 tiles wide: a
3-cell solid floor under them.

Objects sit in an air cell; floor props stand on the bottom of their cell. Moving platforms put
their top surface on the bottom of their cell. Enemy entity ids are the spawner's index in
row-major grid order (boss minions included), so keep spawners stable once a zone is live.

### Enemies, gates and the boss arena

- **Kinds** (`godot/data/enemies.json`): `shellgrub` (crawler), `gloam_moth` (flyer: place it
  in the air where it should hover), `bloomspitter` (rooted turret: on a floor), `stonehorn`
  (charging brute: give it room to charge and a wall to stun itself on), `driplurk` (put the
  spawner right under a ceiling - it hangs there and drops on players below; with no solid
  ceiling within 6 tiles above it just prowls the ground), `colossus` (the boss); act 3:
  `anvilback` (shield-bearer: give it room to be jumped over — 4+ tiles of headroom — since its
  front is shielded), `slagworm` (burrower: put it on a long floor; it tunnels under players),
  `cinderpot` (lobber: it backs away, so leave it floor behind it), `sparkmite` (swarm: place 2-4
  close together in the air), `kilnwraith` (the second boss: a wide flat kiln with walls on both
  sides; `ai.boss.arena_half` in `enemies.json` must match the arena's half width, the walls it
  perches on); act 4: `galeshrike` (anti-air skimmer: place it in the air; give it width to rake
  across), `reelhook` (grappler: a floor with a few tiles of run-up), `cairnwarden` (place two
  within ~6 tiles of each other so they link), `hushpiper` (summoner: put two `hushmote summon`
  spawners next to it, it wakes the dormant ones nearest it), `soughmother` (the third boss: a
  long arena with headroom; `arena_half` = the arena's half width; updrafts near its ends help
  players reach her); act 6: `thudkin` (leaper: 4+ tiles of headroom for its arc), `glintwing`
  (sniper: place it in the air about 5 tiles over the floor, with a long clear view; it needs a line
  of sight, so pillars are cover), `lacuna` (blinker: it steps only to floor it can see, never over a
  pit or through a closed gate; any room will do), `lintelhob` (bearer: room to back out of its butt),
  `lodehulk` (crusher: 5+ tiles of floor on either side to step out to, no low steps to hop up under
  its pull), `splicer` (place it within ~8 tiles of a tough friend, never alone), `assayer` (the
  elite lacuna: one, for the Assay), `counterpoise` (the fifth boss: a flat floor under one
  `hollow ... scale`, `arena_half` = the walls' distance from the spawner, which stands in the middle;
  `glintwing summon` and `thudkin summon` spawners for its helpers).
- **Flags**: `elite` always spawns an elite (tinted, bigger, tougher, one modifier, better
  loot) - use it for chest guards; everything else rolls elites by chance (more likely with
  more players; others in every session), but none in story zones below level 5 (`enemies.json`
  `elite.min_zone_level`). So any ordinary spawner, also one a `gate room=N` counts, can turn out
  4.2 times as tough: don't put a room a new character has to clear in a tight corner. A quest
  that asks for elites needs placed ones (a unit test checks). `summon` makes a boss minion: dormant (and not counted anywhere) until the
  zone's boss summons it.
- **Bounties**: a kind in `balance.json` `bounties.kill_kinds` is posted for characters whose
  visited zones hold at least two spawners of it that aren't `summon`; every such kind needs that
  many in the world (a unit test checks).
- **Level**: enemies are the zone's level (`crates/sim/data/zone_levels.json`):
  HP, damage, XP and loot scale with it (`level_scaling` in `enemies.json`).
- **Gates**: `gate clear` opens when every enemy in the zone is down at once; `gate room=N`
  when every enemy spawning within N tiles (N/2 vertically) is down - a "clear the room"
  encounter; `gate boss` is a boss arena gate: open, sealed while the zone's boss fight runs
  (players outside are pulled in), open again after victory or a wipe. Put it between the
  entrance (exit, shrine) and the arena so late joiners and respawns arrive outside the fight.
  `gate room=N latch` also opens for a player standing at it on the side away from its foes: always use
  it when a shrine or an exit lies behind the gate (gates shut again in a new session).
  `gate clear` in a boss's zone starts open for a character who has beaten that boss.
  Every gate needs rock from the ceiling down to its top: see [Barriers](#barriers).
- **Encounter design** (difficulty rises with the zone level, away from the hub):
  Mossgate Walk (3) crawlers + spitter + moth, an elite crawler in the lever alcove; Rootwound
  Terrace (5) adds a stonehorn and a room gate (crawler + spitter), elite spitter on the chest
  ledge; Sunken Belfry (8) driplurks under the overhangs, an elite moth at the chest; Whisper
  Nook (11) an elite driplurk over the chest; Hollow Drop (14) moths in the shaft, a driplurk
  at the bottom; Prism Chimney (18) moths and a driplurk; Echoing Pools (22) stonehorn,
  spitter, moths, driplurk, elite moth at the chest; Glimmerdeep Hall (26) a room-gated east
  corridor (stonehorn, spitter, moth) and an elite stonehorn on the chest structure;
  Shardcrown Arena (30) the Lantern Colossus with three dormant moths (its west door is a
  `gate clear`: it opens once the Colossus is down and leads to the Cinderworks).
  Round 2: Ivy Cistern (10) shellgrubs, moths, a bloomspitter on the walkway, a driplurk under
  it, a stonehorn by the gauge room; Geode Hollow (24) an elite stonehorn on the floor, moths
  in the cavity, a driplurk under a rib, spitter and crawlers; Cinderworks Gate (32) cinderpots
  between the vents and on the gallery, sparkmites over the chest, an anvilback on the floor;
  Slag Galleries (34) slagworms in the ash beds, an anvilback on the shelf, cinderpots,
  sparkmites by the loft; Bellows Shaft (36) slagworms at the bottom, an anvilback on a ledge,
  a shrine a few ledges over it, cinderpots and sparkmites up the flue; Ember Vault (38) an elite cinderpot; Crucible Hall (38)
  a room gate east (anvilbacks, slagworm, cinderpots, sparkmites); The Great Kiln (42) the
  Kilnwraith; Cinder Lift (40) a rest stop (waypoint, shrine), no enemies, whose floor shaft
  leads down to act 4.
  Round 3, the Galewell: Sighing Stair (44) galeshrikes over the shelves, a reelhook, a gust
  lane and an updraft to teach both; Windbreak Gallery (45, the rest stop: waypoint, shrine,
  camp-fire, Corra, the Sounding well) a hushpiper with motes on the walkway, a reelhook, a
  galeshrike; Chime Spires (46) a vertical climb on both sides of a central spire (an updraft
  that breathes on the east side), galeshrikes, a hushpiper, a reelhook, a rotten-plank bridge
  over the top with a shrine at its east end, and a secret wall to the Hushed Reliquary (49, an elite cairnwarden, two
  chests); Banner Bridges (47) three spans with gust lanes and rotten planks, a cairnwarden pair
  on the middle span, reelhooks, galeshrikes, updrafts back up out of the chasm; Breathing Hall
  (48) two room-gated rooms (wardens, a hushpiper with motes, reelhooks, a galeshrike, a
  breathing updraft by the door, a long floor gust); the Soughing Throat (50) the Soughmother,
  two updrafts, five dormant minions (galeshrikes, hushmotes).
  Round 4, the Slackwater: Weeping Steps (51) a still pool that teaches floating, a tide that
  lifts you over a wall, wicklures among the harbour lamps, ballastbacks on the long shelves, a shrine half-way
  (on the ledge past that tide);
  Lantern Quay (52, the rest stop: waypoint, shrine, camp-fire, Marl) no fights; the Tidelocks
  (53) two lock-shafts on different phases, knelljellies and inkcuttles in the shafts, a lever
  gate; Wreckers' Row (54) a shrine on the shore by the east door, then three hulks in a shallow tidal basin, oarsmen and a brinechoir on the
  middle deck, a secret wall down to the Pearl Cellar (55, the Ferrymaster, two chests); Bell
  Deeps (56) two room-gated halls around a tide, a galeshrike in the gallery over them, a
  shrine before the boss; the False Harbour (58) the Falselight, a flood basin over the whole
  arena, five dormant minions.
  Round 5, the Plumbless (it leads back east, under the acts before it): the Loose Stair (59) a light
  hollow over a missing step and a gap, a heavy one on flat ground with a thudkin, a turning one with
  its lines and chime in view, two thudkins under a glintwing in the hall below, a secret room; Riggers'
  Rest (60, the rest stop: waypoint, shrine, camp-fire, Edda) no fights; Upside Row (61) a road under
  hanging houses, a light well, the upper street with a sill only a light hollow reaches, a turning
  well down: lacunas and thudkins in the open, a splicer beside each of two groups, a heavy low cellar
  with a chest; the Slack Lines (62) a shrine on the first pier, three spans (turning, turning half a
  period later, light) between piers held by lintelhobs with splicers behind them, two thudkins,
  glintwings over the gaps, ledges in every span back up from the nets, a secret wall to the Assay (63, the Assayer, two
  chests); the Long Plumb (64) a shaft down past five great beads (light, then turning), a shrine at
  its foot, two room-gated halls (a lodehulk under a hung tower in a heavy strip; a turning hollow in
  the second); the Great Balance (66) the Counterpoise, the whole arena a `scale` hollow, six dormant
  minions, a shrine by the light shaft outside.
  Round 6, the Eaves (it lies over everything): the Long Rope (67) five floors one over the other with the rope
  through all of them; a still shaft, one by the clock, a wakelamp over a pit five deep, two shafts that take turns, a
  relay of lamps; dustkins from the start, dousers from the third floor on, a shrine there; the Landing (68, the rest stop:
  waypoint, shrine, camp-fire, Nan) no fights; the Covered Rooms (69) an armchair, a dining table and a bed, each as big as a house with a
  lamp in its hollow: swathes among the sheeted things, dustkins, a pincushion on the table and one on the bed; the Rafter Walk (70) a shrine at
  its near end, then a sweeping shaft, three lamps on pegs (over them an old high road by the clock, with a chest) and two shafts that meet in the middle, castors on the beams, dousers by
  the last lamp, nets under every gap, and at the foot of the third beam's post a secret wall to the Lumber Room (71, two
  chests on its shelves); the Clock Case (72) up the inside of a clock: by the clock, by lamp, up along with a shaft that swings, a
  shrine behind the dial, then two room-gated halls of works with quarterjacks in pairs, and a cupboard behind a false board; the Last Shutter
  (74) the Caretaker, three wakelamps in the arena, a shrine outside.

### Rest points

Fallen foes return only when someone rests, and a rest is the only free heal, so the walk from one
shrine or waypoint to the next is one breath of the game. `cargo test -p coop-client --lib
rest_walk -- --nocapture` walks the main quests in order (errands and the way back included) with
the player bot's planner, i.e. the real movement controller without double or wall jump, shut
lever gates solid until their lever is pulled, and prints the table below (`--include-ignored`
adds the side zones).

- **Tiles**: every hop as a straight line, up and down included. Waiting for a tide isn't in it.
- **Foes**: regular enemies whose aggro range the way crosses with no rock between, and those a
  room gate waits for; each once per stretch, since they stay down until the next rest.
- A rest point up to 24 tiles there and back off the way counts as on it.

**The rule**: a stretch gets a shrine when it is more than about half as long again as the longest
one that plays well without (Glimmerdeep Hall to the Geode Hollow, 206 tiles): **310 tiles**, or
when it has more foes than the busiest of those (**14**, the Banner Bridges). The test fails past
either. Mossgate Walk stays as it is: 152 tiles and 7 foes to the belfry's shrine. Put a shrine
where no foe's aggro range reaches from its rounds (the test checks this too), on a ledge off the
fight floor. `travel to ally` arrives there in a zone without a waypoint, and whoever falls comes
back there, so mind on which side of a gate it stands (none of the four below shares its zone with
one; the lever gates before the Bellows Shaft and Wreckers' Row open from that side too).

Four shrines came from it: Bellows Shaft (23,66), Chime Spires (23,7), Weeping Steps (7,16) and
Wreckers' Row (130,31). Stretches under 100 tiles are left out:

| Stretch | Before: tiles / foes | After: tiles / foes |
| --- | --- | --- |
| Lanternrest, Mott in the belfry and back | 132 / 2 | 152 / 2 (a cellar under the belfry since) |
| Lanternrest to the Sunken Belfry | 145 / 7 | 152 / 7 |
| Glimmerdeep Hall, Sister Fen, Geode Hollow | 206 / 14 | same |
| Cinderworks Gate, Slag Galleries (lever), Bellows Shaft, Ember Vault and back | 643 / 16 | 309 / 11 + 135 / 3 + 199 / 5 |
| Cinderworks Gate, Slag Galleries, Bellows Shaft, Crucible Hall, Great Kiln | 452 / 19 | 222 / 7 + 230 / 12 |
| Windbreak Gallery, over the Chime Spires' bridge and back | 310 / 5 | 156 / 5 + 176 / 5 |
| Windbreak Gallery, Chime Spires, Hushed Reliquary and back | 388 / 6 | 156 / 5 + 54 / 1 + 178 / 5 |
| Banner Bridges to the Breathing Hall | 184 / 14 | same |
| Soughing Throat, Weeping Steps, Lantern Quay | 365 / 8 | 151 / 2 + 230 / 6 |
| Lantern Quay, Tidelocks (lever), Dregs in Wreckers' Row and back | 503 / 10 | 227 / 7 + 277 / 8 |
| Lantern Quay, Tidelocks, Wreckers' Row, Bell Deeps | 431 / 18 | 162 / 5 + 268 / 13 |
| False Harbour, Loose Stair, Riggers' Rest | - | 262 / 4 |
| Riggers' Rest, Farthing in Upside Row and back | - | 301 / 4 |
| Riggers' Rest, Upside Row, Slack Lines | - | 186 / 7 |
| Slack Lines, Long Plumb | - | 227 / 11 |
| Long Plumb, Great Balance | - | 176 / 13 |
| Great Balance, the far door, half-way up the Long Rope | - | 294 / 6 |
| Long Rope to the Landing | - | 190 / 4 |
| The Landing, Whisk in the Covered Rooms and back | - | 267 / 2 |
| The Landing, Covered Rooms, Rafter Walk | - | 245 / 6 |
| The Rafter Walk's lamps and back | - | 213 / 4 |
| Rafter Walk, Clock Case (up to the dial) | - | 304 / 8 |
| Clock Case, Last Shutter | - | 182 / 9 |

Side zones, which no main quest needs:

| Stretch | Before: tiles / foes | After: tiles / foes |
| --- | --- | --- |
| Lanternrest, Rootwound, Prism Chimney | 106 / 7 | same |
| Prism Chimney, Echoing Pools, Geode Hollow | 137 / 9 | same |
| Lantern Quay, Tidelocks, Wreckers' Row, Pearl Cellar, back up, Bell Deeps | 558 / 18 | 162 / 5 + 396 / 13 |
| Slack Lines, the Assay and back | - | 366 / 4 |
| Rafter Walk, the Lumber Room and back | - | 434 / 6 |

(The Pearl Cellar, Assay and Lumber Room trips are optional and stay long. The Ember
Vault and the Hushed Reliquary are on the main quests, so they are in the first table. The Ivy
Cistern has its own waypoint.)

### Mini-bosses' places

Every zone of the story where ordinary foes fight has one named mini-boss, and nobody has to pass it:
it sleeps in a side room or on a shelf of its own until somebody strikes it. `cargo test -p
coop-client --lib mini_places -- --nocapture` takes the zones from the data (any with foes and no main
boss), checks each place and prints the table below:

- **Off the way**: its body is at least **80 px** (5 tiles) from every way through the zone, planned
  as for [Rest points](#rest-points): from each entrance to every exit, quest objective, NPC,
  station, node, lever, shrine and waypoint, and from each of those to every exit. Chests are no
  such goal: some lie beside one.
- **Room to fight**: at least 14 tiles of level floor (18 for one that rushes), 5 tiles of height
  over all of it (7 for one that flies, more for a high leaper), and nobody else's spawner within
  96 px. One that hangs is at most 72 px over the floor: a jump and a slash wake it.
- **There and back**: reached from every entrance with starting movement, and left again (`way_out`
  covers every cell of it too).
- **No shrine or waypoint within its leash** (300 px): whoever falls gets up there, and by the time
  they are back it has gone home and is whole.

A new shelf must not become a short cut: the planner takes it, and the way then leads past the sleeper.
A dead end does it (a wall behind, one way up), and steps on the side the ways don't come from. Leave no
plank over the fight floor (a leaper lands on it and stays there), and give a high shelf a step of one
tile about three from its open end (room to land outside it), so that nobody is knocked off.
`MINI_ZONE=<id> cargo test -p coop-client --lib dbg_ways -- --ignored --nocapture` draws a zone with its
ways and says how far each level floor is from them.

| Zone (level) | Mini-boss | Cell | Where | Level floor (tiles) | From the ways (px) |
| --- | --- | --- | --- | --- | --- |
| Mossgate Walk (3) | Old Tollbar | (5,11) | the old high road over the west end; up from the scaffold | 14 | 262 |
| Rootwound Terrace (5) | Mother Tangle | (76,12) | behind the chest ledge | 14 | 140 |
| Sunken Belfry (8) | The Cracked Bell | (25,53) | the cellar under the tower, off the shaft down | 14 | 120 |
| Ivy Cistern (10) | Old Siphon | (28,31) | the sump under the gauge room | 20 | 190 |
| Whisper Nook (11) | The Eavesdropper | (18,19) | a cellar under the nook | 20 | 108 |
| Hollow Drop (14) | Wickweaver | (3,47) | a ledge half-way down, west | 14 | 128 |
| Prism Chimney (18) | Sevenfold | (3,21) | the pocket under the top ledge, west | 15 | 107 |
| Echoing Pools (22) | The Twice-Heard | (7,14) | the terrace over the pools, west | 15 | 134 |
| Geode Hollow (24) | Clutchstone | (6,11) | a shelf under the roof, west | 18 | 154 |
| Glimmerdeep Hall (26) | The Snuffer | (91,10) | the lamp loft over the east door | 14 | 86 |
| Cinderworks Gate (32) | Foreman Grist | (51,8) | the catwalk under the roof | 15 | 86 |
| Slag Galleries (34) | The Slagwife | (97,10) | the pouring shelf, top east | 14 | 104 |
| Bellows Shaft (36) | Wheeze | (4,64) | a ledge beside the flue, west | 14 | 116 |
| Crucible Hall (38) | Old Gantry | (94,12) | the crane shed, up the east wall | 14 | 246 |
| Ember Vault (38) | The Strongbox | (18,21) | the vault under the vault | 21 | 104 |
| The Sighing Stair (44) | The Kite-Abbot | (40,12) | a cell in the cliff, east | 29 | 237 |
| Windbreak Gallery (45) | The Weathercock | (88,10) | the high sill, east | 14 | 214 |
| The Chime Spires (46) | Cantor Nine | (15,69) | the crypt under the spires | 22 | 94 |
| Banner Bridges (47) | The Last Standard | (6,11) | the bridgehead, top west | 14 | 166 |
| The Breathing Hall (48) | The Held Breath | (82,13) | a shelf over the second room, east | 18 | 198 |
| The Hushed Reliquary (49) | Saint Nobody | (41,13) | the niche behind the chest | 21 | 288 |
| The Weeping Steps (51) | The Salt Widow | (51,40) | the dry cellar beside the drying loft's chest | 14 | 88 |
| The Tidelocks (53) | Sluicejaw | (16,56) | the deep end of the lock basin | 23 | 88 |
| Wreckers' Row (54) | The Figurehead | (6,12) | the cliff over the west shore | 14 | 86 |
| The Pearl Cellar (55) | The Ferrymaster | (24,35) | the cellar itself | 36 | its own room |
| The Bell Deeps (56) | Diver Nought | (99,12) | the diving-loft over the gallery | 14 | 86 |
| The Loose Stair (59) | The Stairwright | (61,33) | a landing off the west cave | 15 | 262 |
| Upside Row (61) | The Upstairs Neighbour | (126,13) | the attic at the end of the upper street | 15 | 361 |
| The Slack Lines (62) | The Linewalker | (9,51) | the practice cellar, west | 26 | 351 |
| The Assay (63) | The Assayer | (45,33) | the hall itself | 51 | its own room |
| The Long Plumb (64) | Deadweight | (56,14) | the winding room off the first shaft | 21 | 325 |
| The Long Rope (67) | Old Bellpull | (26,19) | the top floor, at the end of its own rope | 59 | 174 |
| The Covered Rooms (69) | The Good Chair | (77,65) | the parlour under the rooms | 37 | 113 |
| The Rafter Walk (70) | The Lodger | (134,12) | a nest over the east beams | 23 | 246 |
| The Lumber Room (71) | The Tallboy | (50,33) | the room itself, at the far end | 68 | 471 |
| The Clock Case (72) | Half-Past | (76,109) | under the works, where the pendulum hangs | 37 | 456 |

(The Ferrymaster and the Assayer are the ordinary foes of rooms made for them.)

NPC placements (`npc`): Lanternrest has Wick by the shrine, Hask / Odile / Bran beside their
stations, and spots for Tamsin, Fen, Nell and Mott that fill as the story goes. The players' market
stands on the ledge over the forge (up by the Trial Gate's ledge, then back west), the friends'
chest on the next ledge west of it. Tamsin waits in
the Whisper Nook, Fen in the Echoing Pools, Nell in the Bellows Shaft, Jory in Rootwound (later
the Cinderworks Gate), Mott in the Sunken Belfry, the Shardcrown Arena and the Crucible Hall.

Object ids are stable strings `<zone>/<kind><n>` (n = row-major index per kind), e.g.
`hub/chest0`; `chest <id>` sets an explicit id.

## Barriers

A shut gate is the only way through, whatever a character has unlocked. One wall is enough to
climb any height (wall jump), so a gate never relies on being tall: rock hangs from the ceiling
down to its top. The gate is 42 px tall and a body 26 px, so one open tile over the gate's three
cells is still tight; two are a hole. `cargo test -p coop-client --lib barriers` floods every
level file with each gate shut and prints the way round if there is one; it also walks the world
from the hub, boss by boss, and checks that no act opens early, and which side each lever can be
worked from (a swing reaches a lever through rock and shut gates: up to 83 px sideways, 109 up
and 72 down for the longest heavy swing). A way round that is meant to be there is marked in the
level's header with `// barrier-ok: <gate id> <reason>`. There are none today.

| Zone | Gate (cell) | Opens with | Protects |
| --- | --- | --- | --- |
| Mossgate Walk | `g` (11,20) | the lever over the road | the alcove's chest |
| Ivy Cistern | `G` (36,8) | the lever on the walkway | the gauge room's chest |
| Rootwound | `G` (66,22) | room clear, or from its east side | the way down to the Prism Chimney |
| Glimmerdeep Hall | `G` (83,22) | room clear, or from its east side | the Echoing Pools (from the west) |
| Shardcrown Arena | `g` (44,22) boss | open but for the fight | seals the Colossus's arena |
| Shardcrown Arena | `G` (4,22) | the Colossus down | the Cinderworks (act 3) |
| Slag Galleries | `G` (8,28) | the lever on the loft; a second one behind it | the Bellows Shaft |
| Crucible Hall | `G` (90,29) | room clear, or from its east side | the Great Kiln |
| The Great Kiln | `g` (12,25) boss | open but for the fight | seals the Kilnwraith's arena |
| The Great Kiln | `G` (57,25) | the Kilnwraith down | the Cinder Lift and act 4 |
| Cinder Lift | `G` (8,11) | the lever half-way up the shaft | the lift, the Cinderworks and act 4, from the hub |
| Breathing Hall | `G` (88,27) | from its east side, or room clear | the way back east, until the first room is clear |
| Breathing Hall | `q` (26,27) | room clear, or from its west side | the Soughing Throat |
| Soughing Throat | `g` (50,29) boss | open but for the fight | seals the Soughmother's arena |
| Soughing Throat | `G` (4,29) | the Soughmother down | the Slackwater (act 5) |
| Tidelocks | `h` (12,26) | a lever on either side | Wreckers' Row |
| Bell Deeps | `f` (72,39), `t` (24,51) | room clear, or from their far side | the second hall; the False Harbour |
| False Harbour | `Y` (48,29) boss | open but for the fight | seals the Falselight's arena |
| False Harbour | `D` (4,29) | the Falselight down | the Plumbless (act 6) |
| Long Plumb | `gate0` (88,84), `gate1` (32,108) | room clear, or from their far side | the second hall; the Great Balance |
| Great Balance | `gate0` (27,35) boss | open but for the fight | seals the Counterpoise's arena |
| Great Balance | `gate1` (73,35) | the Counterpoise down | the Long Rope (act 7) |
| Clock Case | `gate0` (83,34), `gate1` (57,60) | room clear, or from their far side | the second hall; the Last Shutter |
| Last Shutter | `gate0` (27,35) boss | open but for the fight | seals the Caretaker's arena |
| Trial rooms | `gate trial=<n>` | 0: the run starts; n: lock n | the run's next stretch |

Gates, levers included, shut again in a new session. So each one also opens from its far side (a
`latch`, a second lever), or whoever starts a session past it would be shut in: the test checks
that too. Only the Cinder Lift's stays shut from the hub's side, and the boss doors (open from the
start for a character who has beaten that boss; the zones behind them have waypoints).

**Resuming.** A session starts at the character's checkpoint, or at the zone's `P` without one
there. Where an exit arrives on the locked side of a barrier with `P` on the other, quitting there
would cross it: `resume <exit> until <zone>` starts such a session at that exit instead, until the
character has been to `<zone>`, which must lie past the barrier (the Cinder Lift: at the landing,
until they have been down to the Sighing Stair).

**Meant to cross barriers**: travelling to an ally (shrine, waypoint, Party window: drop-in co-op
has no level or story check, so a new character can stand next to a friend anywhere, and lights
that zone's waypoint by touching it), fast travel to waypoints the character has lit, a quest
reward's waypoint (each is granted in the act it stands in or later), the developer tools. Trials
and lodgings start and end in the hub, a Sounding dive at the Windbreak Gallery's well; world
events have no travel of their own. No exit is locked by level or quest.

## Ways out

Whoever gets into a place gets out of it again, with what every character starts with.
`cargo test -p coop-client --lib way_out` (`logic/way_out.rs`) checks every level file, trials,
lodgings and the Sounding's rooms included.

**What a player is sure to have.** Nothing in the story hands out movement: wall jump and double
jump are picks in the Vaulting tree or boss drops, and may be left lying. So the sure set is the
same all the way, also for a new character who travels to a friend in the last act:

| Act | Sure to have | May have by then |
| --- | --- | --- |
| 1-2: up to the Shardcrown Arena | run, jump (3 tiles up, about 5 across), one air dash, slash, pogo | wall jump (Vaulting 1), double jump (Vaulting 10), Gale Plume (second air dash) |
| 3: Cinderworks | the same | also Mossgrip Claws and Updraft Plume, by luck of the bosses |
| 4: Galewell | the same; updrafts are part of the place | the same, Stormcrest Quill (another second air dash) |
| 5: Slackwater | the same; everyone floats and rides the tide | the same |
| 6: the Plumbless | the same; a light hollow carries everyone 7 tiles up, a turning one does so by turns, a heavy one makes it 2 | the same |
| 7: the Eaves | the same; dust holds everyone while a light is on it, and a lamp burns long enough for one alone | the same |
| Co-op travel, any zone | the same | nothing: it may be a character minutes old |
| Trials, lodgings, the Sounding | the same | nothing |

**What the test does.** *Into* a place counts however it happened: every floor in the space the body
fits in, the same flood as for [Barriers](#barriers), so also by a friend, a blow, a gust, a double
jump. *Out* counts only by the real movement controller with that sure set (8 % slower, as
with a Rampart Stone; whoever wears more weight can take it off), over floors, planks, moving platforms, tides, updrafts and hollows (a turning one can be waited for; a boss's `scale` counts as ordinary weight). There is no dropping
through a plank. A gate is shut wherever one can be with it shut, and opens only if its lever or its
foes are reached from in there; a boss is no key. *Out* is an exit, a shrine or a waypoint; in a
trial its bell, altar or last plates, in a lodging the door, in a Sounding room the line. More tests:

- `every_entrance_leads_home`: following the exits, every arrival, shrine and `P` comes to a waypoint.
- `every_way_can_be_walked_back`: from every entrance to every other exit of the zone. The only ones
  that can't are the boss doors of the Shardcrown Arena, the Great Kiln, the Soughing Throat, the False Harbour and the Great Balance, and
  the Cinder Lift's gate from the hub's side.

A failure names the zone, a cell of the pocket, how far one gets and the gates that stay shut.
`STUCK_ZONE=<id>` checks one zone (levels are read at run time: no rebuild);
`STUCK_ZONE=<id> STUCK_FROM=<x>,<y> cargo test -p coop-client --lib dbg_from -- --ignored
--nocapture` draws all one gets to from a cell.

**What it doesn't prove.** That a jump is comfortable: one that lands by its last pixel counts. Foes
in the way are ignored, spikes only hurt, a moving platform is taken to be wherever it passes, and
crumbling ledges to hold for one jump. What it can't see, *I'm stuck* below is for.

**Exceptions.** A pocket that is meant to hold somebody is marked in the level's header by one of its
cells, `// stuck-ok: <zone> <x>,<y> <reason>`. There are none today.

**Making a way out**: a 4-tile rise needs a step. Put a 3-tile plank two rows *under* the next ledge,
at its near end: one hop across, one straight up. (A full jump that rises 2 tiles carries 4-5
across, so steps in the gap between are jumped over.) A plank that closes a hole over its whole
width, or sits in a shaft from wall to wall, is a floor: leave two tiles open.

Found and fixed when the test was made (starting movement; smoke stage `way-out` walks them):

| Where | What was wrong | Now |
| --- | --- | --- |
| Ivy Cistern, floor under the entrance | 4 tiles below the ledge with the waypoint and the only exit | a plank half-way |
| Ivy Cistern, right side | 4-tile wall back to the platform | a plank against it |
| Ivy Cistern, bramble pit | 5 tiles deep: only death led out | a ledge at both ends |
| Bell Deeps, the gallery with the chest | closed off by a plank over the whole hole: nobody got out, whatever their unlocks | three tiles open |
| Bellows Shaft, from the Crucible Hall | arrivals stood boxed in on a plank in the shaft: no way back down, so no waypoint from the Crucible Hall and the Great Kiln | the plank leaves two tiles open |
| Glimmerdeep Hall, from the Echoing Pools | 5-tile pillar between the east corridor and the hall | a plank against it |
| Hollow Drop, Prism Chimney, Glimmerdeep's top exit | ledges 4 and more apart: down only | climbable both ways; exits 3-5 cells deep |
| Sounding rooms made of those zones | the same pockets; in those of the Hollow Drop and the Prism Chimney the line was out of reach once one had dropped down | the same fixes; the line stands on the floor one lands on |

## Getting unstuck

Pause menu, **I'm stuck** (`logic/stuck.rs`, `nodes/game/stuck.rs`) takes the player back to their
last rest point, in whatever zone it is, alone or online. Without one, or within three tiles of it
(it may lie in the dead end itself), it takes them home to Lanternrest's spawn, which is their rest
point from then on (or it would be a free trip to town and back). It is no rest and no
death: no healing, no XP, nothing lost, and the fallen stay down. A trial and a Sounding dive are
left the way their bell or line does it, because a player may be unable to get back to that. On the
Dead Mile it leads to the cart, and from beside her off the road. The
line under the row says where it leads, or why not now: within 6 s of a blow dealt or taken, while
down, during a boss fight, a trade, a travel or a quest's race, and in a lodging (its door leads
out). Smoke stages `stuck` and `stuck-coop`.

## Adding a zone

1. Write `godot/levels/<id>.zone` (copy a similar zone). Pick a free `map` rectangle
   with room for the name around it ([UI.md](UI.md), "World map").
2. Add the matching `exit` line on the zone you connect to, and exit cells on both grids.
3. `just levels`, then `godot --path godot -- --solo --zone=<id>` to walk it.
4. Screenshots of every zone (needs a display; under CI use `xvfb-run` +
   `--rendering-driver opengl3`):
   `godot --path godot -- --solo --world-shots=/tmp/shots [--world-shots-detail]`.

Movement budget for layouts: a full jump clears 3 tiles up, a running jump ~5 tiles across,
dash + air dash adds ~3 more each; the character needs 2 tiles of headroom. Wall jump and
double jump are skill-tree unlocks (Vaulting), so required routes (every exit, chest, shrine,
waypoint, lever, station and resource node) must not need them: climbs use one-way platforms and
ledges at most 3 tiles apart. Rises of 3 tiles leave little margin: keep a free column above
the take-off. A top exit should be 2-3 cells deep, and never put a one-way platform inside a
shaft under a top exit that leaves less than two tiles open (arrivals land on it, boxed in by rock). `cargo test -p coop-client
--lib reach` checks all of this with the real movement controller (see DEVELOPMENT.md).

Walk every exit for real: `godot --path godot -- --solo --bot --route= --exit-tour` enters
each zone, steps into each exit and checks it arrives in the named zone, standing on air
(the smoke test runs it).

## Tiles and rendering

- `tiles/<biome>_tiles.json` (from `tools/artgen/tiles.py`) lists every atlas cell. The game
  builds a Godot `TileSet` from it at load time: full-tile collision for terrain, a one-way
  strip for platforms, no collision for decorations, terrain peering bits (terrain set 0,
  "Match Corners and Sides") and centre-variant probabilities, so the TileSet also works with
  the editor's terrain painter.
- Autotiling is our own resolver (`crates/sim/src/autotile.rs`): blob-reduced 8-neighbour masks matched
  against the JSON's `solid_neighbours`, weighted random among centre variants (seeded per
  cell, deterministic), closest-match fallback for shapes the minimal set doesn't cover.
- A rock margin is drawn outside the map (open straight out of exits), and zones smaller than
  the screen are centred, so the void never shows.
- Backdrop: the biome's far/mid layers behind the world and the near layer in front (55%
  opacity), scrolling horizontally at the manifest's motion scales, locked to the screen
  vertically.
  A fog band (`lights/fog_<biome>.png`) drifts between the mid layer and the world, and three
  light shafts scroll at 0.55. Light sources come from the zone itself: `lantern`, `crystal` and
  `mushrooms` decorations (tile JSON `light: true`), shrines and waypoints (dim until
  activated), the forge, the merchant, steam vents and `furnace` / `crucible` props.
- **Interior-detail pass** (every zone, automatic; `logic/detail.rs`, tiles with `kind:
  "detail"` in the tile JSON): rock is shaded by its distance to open air (translucent ink,
  three steps from 2 cells in, so walls keep a lit rim and big masses get a dark core); large features
  (2x2: fallen columns and arches / geodes and crystal veins / pipe junctions and cogs; 1x1
  fossils, shards, plates) are buried sparsely in deep rock inside the map; a darker back wall
  is drawn behind open air within 2 cells of terrain (the second ring dithered); small
  foreground accents (grass, crystals, scrap) stand on free floor cells in front of characters.
  Secret walls get their own layers (one per connected group) so each fades on its own.
- Each biome has extra floor clutter (`debris_1/2`) in the automatic decoration mix.

## Co-op

- **One connection, zones inside the world** (protocol v3). The client joins the world with
  `Hello` and immediately sends `ClientMsg::SetZone { zone }`; walking through an exit sends
  another `SetZone` (fade only, no reconnect). The server tracks every member's zone and answers
  with `ServerMsg::ZoneWelcome { zone, players, entities, props, .. }`. Player/entity
  snapshots, gameplay events, joins/leaves and appearance changes only reach players in the
  same zone. Until the `ZoneWelcome` arrives the client drops zone-scoped messages still in
  flight from the zone it left (entity ids repeat across zones).
- **The zone simulates itself** on the server ([SIMULATION.md](SIMULATION.md)). Enemy HP/damage scale with the number of
  players *in the zone*.
- **Zone memory** (protocol v7). A zone nobody is in is kept as it was left (for good; an hour with `--no-store`), and goes on
  from there for the next player in — wounded enemies stay wounded, the dead stay dead. Offline,
  the same memory is kept locally per zone, for the session. It is all still so
  after everyone has left and after a restart of the server ([WORLD_STORE.md](WORLD_STORE.md)). Gates
  and levers persist too (shared prop state, below); chests stay per player for the session. A boss
  everyone left in mid-fight is whole and at home again, its arena open.
  The zone's own foes are back at their homes; a world event's creatures stand where they were left (their
  built place can be a ledge nobody climbs). Smoke stage: `world-event-left`.
- **Who comes back, and when.** Regular enemies have no timer: they stay dead until someone
  **rests** at a shrine or waypoint (dying, zone changes and empty zones don't count). A rest
  sends `GameEvent::WorldRested` to the whole world. The server forgets the snapshots of empty
  zones, so they start fresh. An occupied zone marks its fallen as called back
  and returns them (`crates/sim/src/rest.rs`): if the player who rested is alone
  there, all at once; else each one as soon as its home is outside every player's possible view
  (screen, camera look-ahead and 96 px around, clamped to the zone like the camera). Downed and
  dead players count as looking. Homes in sight from everywhere in a small zone (all of Ivy
  Cistern) wait until the zone has emptied: whoever enters next finds them back. The mark rides
  in the snapshot (`EnemyAi::k` = `EnemyAi::RESTED` while dead), so it outlives the zone's simulation.
- **What has its own rule.** Bosses: `respawn` in `enemies.json` (30 s; only bosses may have it),
  then dormant in the arena; a rest doesn't hurry them in an occupied arena. Boss and piper
  minions, world-event creatures, Tethered Hall foes and the dev menu's `spawn`: woken only by
  their owner, never by a rest. Sounding and trial rooms: the fallen stay down (Pack Hunters:
  25 s), and a rest elsewhere in the world changes nothing in there. `--respawn=<s>` (test hook):
  regular enemies get a timer, sent as `EnemyAi::t` while dead (negative: none) and running on
  while the zone is empty.
- **What a rest leaves alone.** Resource nodes (own timers per player), chests (one per player and
  session), levers and lit shrines, things lying on the floor. A gate once open stays open (alone: for the session),
  room gates too, though the room's foes return: a rest never shuts anyone in. Pots and crates are whole
  again whenever you re-enter the zone, rest or not.
- **Party roster**: `ServerMsg::Party { members: [{ id, name, zone }] }` goes to the whole world
  whenever someone joins, leaves or changes zone. It feeds the party panel (members elsewhere
  are listed with their zone), the world map and the shrine's *travel to ally*. Chat is
  world-wide.
- **Shared prop state**: levers and gates (including "zone cleared" gates) are shared per zone:
  whoever pulls a lever sends `GameEvent::PropChanged { id, state: 1 }`; the zone opens its gates by itself. The server
  tells everybody in the zone and remembers it for good, and newcomers get the zone's
  states in their `ZoneWelcome`. Chests (and loot) stay per player; pots/crates, shrines and
  signs are local.
- Hazards (spikes) use the same victim-authoritative damage path as enemy hits (defence,
  `PlayerHurt`, downed/death). A downed player can't use exits or shrines.
- Moving platforms and steam vents run on the wall clock, so they line up across clients
  without traffic. Crumbling ledges are set off by whoever stands on them: that client sends
  `GameEvent::HazardTriggered { id }` (v7) and every client in the zone starts the same
  shake / fall / re-form cycle (not stored: they reset on their own). Conveyors are static
  (`StaticBody2D` constant velocity), the same for everyone.

## Hooks for other systems

`World/ZoneEvents` (class `ZoneEvents`) emits `chest_opened(chest_id, position)`,
`merchant_interact(position)`, `zone_entered(zone_id)` and
`checkpoint_activated(zone_id, position)`. Chest loot is already wired to the RPG layer
(`Game::chest_loot`).

## World progress

`user://world_progress/<profile dir>_<character>.json` keeps the last zone (a rejoining player
starts there), the last checkpoint (zone + position; death respawns there, travelling back if
needed), discovered zones (world map) and lit waypoints (`waypoints`, a new field: older files
load with none lit). `--zone=<id>` overrides the entry zone.

## Waypoints and fast travel

A zone may have one `waypoint` (`W`). Touching it lights it for this character (saved) and
sets the checkpoint there. Up at a waypoint opens a menu over the world map: **Rest** (health and
kindle, respawn point, and `WorldRested`: the world's fallen enemies return, see above), **Travel: <zone>** for
every lit waypoint (the start zone's is always lit), and **Travel to <ally> (<zone>)** for party
members in other zones — you arrive at that zone's waypoint (or shrine) and, once the
`ZoneWelcome` tells where they stand, right next to them. Shrines offer Rest and the ally
travel. A zone has one shrine at most: arriving at an ally, quests and the rest itself look for
*the* shrine of the zone. Current waypoints: Lanternrest, Glimmerdeep Hall, Ivy Cistern, Geode Hollow,
Cinderworks Gate, Cinder Lift, Windbreak Gallery, Lantern Quay, Riggers' Rest, the Landing.

Exploration moments — first visit to a zone, a secret wall found, a waypoint lit, a lever
pulled — each go through one call site, `Game::on_discovery(Discovery::…, id)` in
`nodes/game/travel.rs` (it only logs `[zone] discovery …` today): the hook for exploration
rewards. Nothing in the levels is gated on the player's level; enemies, bosses and loot use the
zone's level (`crates/sim/data/zone_levels.json`).

## Dead lamp posts

They are not in the `.zone` files but in `crates/sim/data/lamp_posts.txt` ([OWN_LAMPS.md](OWN_LAMPS.md#limits)). If a change to a level breaks one (something stands there now, nobody gets there),
`cargo test -p coop-client --lib lamps::place` says which; the head of `logic/lamps/place.rs` says how to find it another place. Its number stays: worlds and saves keep it.
