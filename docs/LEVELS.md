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
biome ruins                  tileset + backdrop: ruins | crystal
map -80 4                    top-left of the zone in world tiles (world map layout)
start                        exactly one zone: where new players arrive (the hub)
seed 7                       optional: decoration randomness (defaults to a hash of the id)
decor none                   optional: turn off automatic grass/rocks/vines (default auto)
exit 1 sunken_belfry 2       cells '1' lead to exit '2' of zone sunken_belfry
exit 2 hub 1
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
| `G` | gate, opens when every enemy in the zone is down | `gate clear` / `gate room=<tiles>` / `gate lever=<char>` / `gate boss` |
| `L` | lever (Up or a slash pulls it; opens gates bound to its char) | `lever` |
| `o` / `x` | breakable pot / crate (slash it) | `pot` / `crate` |
| `^` | floor spikes (damage + knockback) | `spikes` / `spikes down` (ceiling) |
| `$` | merchant NPC (Up = talk; opens the shop) | `merchant` |
| `&` / `%` / `!` | forge / stash chest / bounty board (Up = open the station screen) | `forge` / `stash` / `board` |
| — | moving platform: travels `dx`,`dy` tiles and back | `platform <dx> <dy> [speed px/s]` |
| — | signpost with text (`\n` = new line) | `sign <text>` |
| `"` `,` `v` `l` `m` `*` `r` `k` | decorations: grass, rocks, vine, lantern, mushrooms, crystal, roots, skull | `deco <name>` |

Objects sit in an air cell; floor props stand on the bottom of their cell. Moving platforms put
their top surface on the bottom of their cell. Enemy entity ids are the spawner's index in
row-major grid order (boss minions included), so keep spawners stable once a zone is live.

### Enemies, gates and the boss arena

- **Kinds** (`godot/data/enemies.json`): `shellgrub` (crawler), `gloam_moth` (flyer: place it
  in the air where it should hover), `bloomspitter` (rooted turret: on a floor), `stonehorn`
  (charging brute: give it room to charge and a wall to stun itself on), `driplurk` (put the
  spawner right under a ceiling - it hangs there and drops on players below; with no solid
  ceiling within 6 tiles above it just prowls the ground), `colossus` (the boss).
- **Flags**: `elite` always spawns an elite (tinted, bigger, tougher, one modifier, better
  loot) - use it for chest guards; everything else rolls elites by chance (more likely with
  more players). `summon` makes a boss minion: dormant (and not counted anywhere) until the
  zone's boss summons it.
- **Level**: enemies are the zone's level (`crates/client/data/balance.json` `zone_levels`):
  HP, damage, XP and loot scale with it (`level_scaling` in `enemies.json`).
- **Gates**: `gate clear` opens when every enemy in the zone is down at once; `gate room=N`
  when every enemy spawning within N tiles (N/2 vertically) is down - a "clear the room"
  encounter; `gate boss` is a boss arena gate: open, sealed while the zone's boss fight runs
  (players outside are pulled in), open again after victory or a wipe. Put it between the
  entrance (exit, shrine) and the arena so late joiners and respawns arrive outside the fight.
- **Encounter design** (difficulty rises with the zone level, away from the hub):
  Mossgate Walk (3) crawlers + spitter + moth, an elite crawler in the lever alcove; Rootwound
  Terrace (5) adds a stonehorn and a room gate (crawler + spitter), elite spitter on the chest
  ledge; Sunken Belfry (8) driplurks under the overhangs, an elite moth at the chest; Whisper
  Nook (11) an elite driplurk over the chest; Hollow Drop (14) moths in the shaft, a driplurk
  at the bottom; Prism Chimney (18) moths and a driplurk; Echoing Pools (22) stonehorn,
  spitter, moths, driplurk, elite moth at the chest; Glimmerdeep Hall (26) a room-gated east
  corridor (stonehorn, spitter, moth) and an elite stonehorn on the chest structure;
  Shardcrown Arena (30) the Lantern Colossus with three dormant moths.

Object ids are stable strings `<zone>/<kind><n>` (n = row-major index per kind), e.g.
`hub/chest0`; `chest <id>` sets an explicit id.

## Adding a zone

1. Write `godot/levels/<id>.zone` (copy a similar zone). Pick a free `map` rectangle.
2. Add the matching `exit` line on the zone you connect to, and exit cells on both grids.
3. `just levels`, then `godot --path godot -- --solo --zone=<id>` to walk it.
4. Screenshots of every zone (needs a display; under CI use `xvfb-run` +
   `--rendering-driver opengl3`):
   `godot --path godot -- --solo --world-shots=/tmp/shots [--world-shots-detail]`.

Movement budget for layouts: a full jump clears 3 tiles up, a running jump ~5 tiles across,
dash + air dash adds ~3 more each; the character needs 2 tiles of headroom. There is no wall
jump (wall slide only), so climbs use one-way platforms and ledges.

## Tiles and rendering

- `tiles/<biome>_tiles.json` (from `tools/artgen/tiles.py`) lists every atlas cell. The game
  builds a Godot `TileSet` from it at load time: full-tile collision for terrain, a one-way
  strip for platforms, no collision for decorations, terrain peering bits (terrain set 0,
  "Match Corners and Sides") and centre-variant probabilities, so the TileSet also works with
  the editor's terrain painter.
- Autotiling is our own resolver (`logic/autotile.rs`): blob-reduced 8-neighbour masks matched
  against the JSON's `solid_neighbours`, weighted random among centre variants (seeded per
  cell, deterministic), closest-match fallback for shapes the minimal set doesn't cover.
- A rock margin is drawn outside the map (open straight out of exits), and zones smaller than
  the screen are centred, so the void never shows.
- Backdrop: the biome's far/mid layers behind the world and the near layer in front (55%
  opacity), scrolling horizontally at the manifest's motion scales, locked to the screen
  vertically.

## Co-op

- **One connection, zones inside the world** (protocol v3). The client joins the world with
  `Hello` and immediately sends `ClientMsg::SetZone { zone }`; walking through an exit sends
  another `SetZone` (fade only, no reconnect). The server tracks every member's zone and answers
  with `ServerMsg::ZoneWelcome { zone, authority, players, entities, props }`. Player/entity
  snapshots, gameplay events, joins/leaves and appearance changes only reach players in the
  same zone. Until the `ZoneWelcome` arrives the client drops zone-scoped messages still in
  flight from the zone it left (entity ids repeat across zones).
- **Per-zone enemy authority.** The first player to enter a zone simulates its enemies; when
  they leave the zone (another zone, or the world) the oldest remaining player in it takes over
  with `AuthorityChanged`, exactly like the world-level migration (their last messages are
  delivered first, un-acknowledged hits are replayed). A zone nobody is in forgets its enemy
  snapshot (enemies reset); enemy HP/damage scale with the number of players *in the zone*.
- **Party roster**: `ServerMsg::Party { members: [{ id, name, zone }] }` goes to the whole world
  whenever someone joins, leaves or changes zone. It feeds the party panel (members elsewhere
  are listed with their zone), the world map and the shrine's *travel to ally*. Chat is
  world-wide.
- **Shared prop state**: levers and gates (including "zone cleared" gates) are shared per zone:
  when one opens locally the client sends `GameEvent::PropChanged { id, state: 1 }`; the server
  relays it in the zone and remembers it for the world's lifetime, and newcomers get the zone's
  states in their `ZoneWelcome`. Chests (and loot) stay per player; pots/crates, shrines and
  signs are local.
- Hazards (spikes) use the same victim-authoritative damage path as enemy hits (defence,
  `PlayerHurt`, downed/death). A downed player can't use exits or shrines.
- Moving platforms run on the wall clock, so they line up across clients without traffic.

## Hooks for other systems

`World/ZoneEvents` (class `ZoneEvents`) emits `chest_opened(chest_id, position)`,
`merchant_interact(position)`, `zone_entered(zone_id)` and
`checkpoint_activated(zone_id, position)`. Chest loot is already wired to the RPG layer
(`Game::chest_loot`).

## World progress

`user://world_progress/<profile dir>_<character>.json` keeps the last zone (a rejoining player
starts there), the last checkpoint (zone + position; death respawns there, travelling back if
needed) and discovered zones (world map). `--zone=<id>` overrides the entry zone.
