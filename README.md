# coop-action-rpg

*(Working title.)* An original 2D side-view **co-op action RPG**: tight melee-platformer combat
(precise jumps, dash, directional slashes with recoil and pogo-bounce), an RPG layer (loot,
equipment, levels) and deep paper-doll character customisation. Players drop in and out of each
other's worlds at any time, with no lobby and no player cap.

Built with **Godot 4.7** and **Rust** through [gdext](https://github.com/godot-rust/gdext)
(`godot` crate 0.5).

## Play with friends

1. **Download the game** for your system from the
   [Releases page](https://github.com/PNRxA/coop-action-rpg/releases) (tagged versions), or from
   the latest run of the [Build workflow](https://github.com/PNRxA/coop-action-rpg/actions/workflows/build.yml) (Artifacts):
   `coop-action-rpg-windows-x86_64.zip`, `coop-action-rpg-linux-x86_64.zip` or
   `coop-action-rpg-macos-universal.zip`. Unzip it anywhere; keep the files together.
   - **Windows**: run `coop-action-rpg.exe`. The build is not code-signed, so SmartScreen may
     show "Windows protected your PC": click **More info → Run anyway**.
   - **macOS** (Apple Silicon and Intel): move `coop-action-rpg.app` to Applications, then
     right-click it → **Open** → **Open** (it is not notarised). If macOS says the app "is
     damaged", run `xattr -cr /Applications/coop-action-rpg.app` once in Terminal.
   - **Linux**: run `./coop-action-rpg.x86_64` (glibc 2.35+; `chmod +x` it if needed).
2. **One person runs the relay server** — download `coop-server-<platform>.zip` and run
   `coop-server` (port 7777; forward TCP 7777 on your router, or use a VPS / Docker / a TLS
   proxy; see [docs/HOSTING.md](docs/HOSTING.md)) — or everyone uses a server someone already
   hosts.
3. **Everyone enters the same server address and world code**: title screen → **Play** → pick
   or create a character → **Play** → type the server address and world code → **Join world**
   (or **Host new world**, which makes up a code to share): `ws://203.0.113.7:7777` for a plain
   server, `wss://relay.example.com` behind TLS (`host:port` alone means `ws://`). Players can
   join and leave at any time; the last address and code are remembered. **Solo** needs no
   server.

Characters and settings are saved per user (`%APPDATA%\Godot\app_userdata\coop-action-rpg`,
`~/Library/Application Support/Godot/app_userdata/coop-action-rpg`,
`~/.local/share/godot/app_userdata/coop-action-rpg`), not next to the game, so updating to a new
build keeps them.

## Repository layout

```
crates/
  protocol/   shared wire protocol: messages, ids, appearance/item/stat types, postcard codec
  server/     tokio WebSocket relay (worlds, snapshots, relay, entity-authority migration)
  client/     the GDExtension (cdylib) loaded by Godot
    src/logic/  engine-free game logic (movement, combat, stats, inventory, loot, interp...)
    src/net.rs  WebSocket client on a background thread, channels to the main thread
    src/nodes/  thin Godot classes (Game, PlayerAvatar, EnemyNode, RemotePlayer, AppearanceRig,
                zone tiles/backdrop, props, world map)
    src/bin/    validate-levels: checks every zone file and the exit graph
godot/        the Godot project (project.godot, .gdextension, scenes, assets, levels/*.zone)
docs/         ARCHITECTURE.md (networking/authority), ASSETS.md (art & audio spec),
              LEVELS.md (zone file format, world graph, props, how to add a zone)
scripts/      smoke.sh: headless end-to-end test; export.sh: package the game for a platform
deploy/       Caddyfile (TLS reverse proxy example); Dockerfile + docker-compose.yml at the root
tools/        artgen (procedural pixel art + app icon), audiogen
```

## Prerequisites

- Rust stable (1.94+); `rustup` will pick up `rust-toolchain.toml`.
- Godot **4.7.x** (standard build, not .NET). The extension is built against the 4.7 API and
  declares `compatibility_minimum = 4.7`.
- Optional: [`just`](https://github.com/casey/just) for the shortcuts below.

## Build & run

```sh
# 1. Build the extension (Godot loads target/debug/libcoop_client.{so,dll,dylib})
cargo build -p coop-client

# 2. First time only: let Godot import the project
godot --headless --path godot --import

# 3a. Play: title screen -> character select -> Solo, or Host / Join a world by code
godot --path godot

# 3b. Run a relay server (defaults: 0.0.0.0:7777; env COOP_BIND / COOP_PORT also work)
cargo run -p coop-server -- --port 7777
```

Open `godot/` in the Godot editor to work on scenes (`just editor`). Release builds:
`cargo build -p coop-client --release` (the `.gdextension` file maps release export templates to
`target/release`).

### Packaged builds

`godot/export_presets.cfg` has Linux, Windows and macOS (universal) presets. With Godot 4.7.2
export templates installed (editor: *Editor → Manage Export Templates*):

```sh
cargo build --release -p coop-client -p coop-server
GODOT=/path/to/godot scripts/export.sh linux-x86_64     # -> dist/coop-action-rpg-linux-x86_64.zip
```

Exporting copies the extension library for the target platform from `target/release`, so build
that platform's library first (Windows: `coop_client.dll`, macOS: a universal
`libcoop_client.dylib` made with `lipo`). Data files read at runtime (`*.json`, `levels/*.zone`)
are in the presets' include filter. The [Build workflow](.github/workflows/build.yml) does all of
this on GitHub: native libraries and `coop-server` on Linux, Windows and macOS (every push to `main`),
exports every platform from Linux, smoke-tests the exported Linux
build, uploads `coop-action-rpg-<platform>.zip` / `coop-server-<platform>.zip`, and attaches
them to a GitHub Release for `v*` tags. The relay server image: `docker compose up -d`
([docs/HOSTING.md](docs/HOSTING.md)).

### Controls

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move | A/D or ←/→ | Left stick / D-pad |
| Aim slash up / down | W/S or ↑/↓ | Left stick / D-pad |
| Jump (hold for higher) | Space or Z | A / Cross |
| Slash | J or X | X / Square |
| Dash | K, C or Shift | RB / RT |
| Drink a tonic (quick-use, 4 s cooldown) | Q | Y / Triangle |
| Abilities on the bar (slots 1-3) | 1 / 2 / 3 | hold LT + X / Y / B |
| Hearthmend (channelled self-heal, costs kindle) | R | hold LT + A |
| Charged class special | hold Slash, release | hold X, release |
| Inventory | Tab or I | Back / Select |
| Pause / system menu (resume, character, settings, return to title, quit) | Esc | Start |
| Emote wheel (aim + confirm, or 1-0) | T | Left stick press |
| Chat (Enter sends, Esc cancels) | Enter | - |
| Inspect the nearest player | V | - |
| Menus: move / select / back | arrows / Enter / Esc | D-pad / A / B |
| Interact: open chest, read sign, rest at shrine / waypoint (fast travel), pull lever, talk | stand at it, Up | Up |
| World map | M | Right stick press |
| Revive a downed teammate (co-op) | hold E next to them | B / Circle |
| Ping ("look here"; "help" while downed) | G | LB / L1 |

Every binding can be changed in **Settings -> Controls** (keyboard: three slots per action,
gamepad: two; binding an input that another action uses swaps the two; Backspace clears a
slot; reset per action or all). Button prompts show keyboard keys or gamepad buttons for the
device used last (or a fixed one, in Settings -> Gameplay).

Down-slash only works in the air; landing it on an enemy or a projectile bounces you up (pogo).
Slashing an enemy projectile strikes it down; catching it right at the start of a swing
**deflects** it back at the enemies.

### Command-line options (after `--`)

```sh
godot --path godot -- --solo                       # straight into a solo session
godot --path godot -- --connect=ws://host:7777 --world=friends --name=Ada
godot --path godot -- --customise                  # open the character creator
godot --path godot -- --profile=alt                # separate save file (character_alt.json)
godot --path godot -- --solo --bot                 # scripted input, for headless tests
godot --path godot -- --solo --rpg-selftest        # scripted RPG-layer end-to-end check
godot --path godot -- --solo --rpg-selftest --shots=/tmp/shots   # + PNG of every screen (not headless)
godot --path godot -- --solo --econ-selftest --zone=hub [--shots=/tmp/shots]   # economy end-to-end check
godot --path godot -- --solo --bot --fight         # bot seeks/fights enemies, revives allies
godot --path godot -- --solo --bot --fight --shots=/tmp/s  # + periodic combat screenshots
godot --path godot -- ... --down-after=14          # test hook: drop to 0 HP once, 14 s in (co-op)
godot --path godot -- ... --max-hp=6               # test hook: cap max HP
godot --path godot -- --solo --zone=glimmer_hall   # start in a given zone
godot --path godot -- --solo --world-shots=/tmp/w  # PNG of every zone + the map, then quit
godot --path godot -- --frontend-test --profile=t [--shots=/tmp/fe]  # scripted menu flow test
godot --path godot -- --connect=ws://h:7777 --world=w --name=A --bot --social-test  # emote/chat/inspect test
godot --path godot -- --solo --bot --route=2,1     # bot walks to exit 2, then exit 1 (tests)
godot --path godot -- --solo --bot --fight --zone=rootwound --enemies=stonehorn  # every spawner = that kind
godot --path godot -- ... --hit-mul=6 --invulnerable --all-elite  # test hooks (damage x6, no damage taken, elites)
godot --path godot -- --solo --bot --fight --zone=shardcrown_arena --shots=/tmp/b --shot-every=1  # boss shots
godot --path godot -- ... --respawn=12              # test hook: regular enemies respawn after 12 s
godot --path godot -- --solo --bot --zone=cinder_gate --waypoint-tour=hub,cinder_gate  # light + fast travel
godot --path godot -- ... --rest-after=30           # test hook: rest (revive the world's enemies) at 30 s
godot --path godot -- --solo --bot --route= --exit-tour   # walk through every exit of every zone
godot --path godot -- --solo --bot --fight --kit-bot --learn-all --kindle-full --bar=cinder_bolt,rootquake,spore_veil --relics=venom_gland --zone=rootwound   # ability bot
godot --path godot -- ... --hurt-self=6            # test hook: drop to 40% HP 6 s in (heals, Hearthmend)
#   --kit-bot (bot casts its bar / Hearthmend / charged heavies), --learn-all (every ability + both
#   movement unlocks), --bar=a,b,c and --relics=x,y (set them up), --kindle-full (meter never empties)
godot --path godot -- --solo --learn-all --menu-shot=/tmp/m   # PNG of the Kit tab (not headless)
godot --path godot -- --solo --skills-shot=/tmp/s  # PNGs: skills list, trees, level-up toast, HUD (not headless)
godot --path godot -- --solo --bot --fight --skill-bot --skill-xp=stride:470   # bot buys tree nodes; test XP grant
```

Launch flags that start a session (`--solo`, `--connect=`, `--customise`, the self-tests) skip
the menus. Without them the game opens on the **title screen** -> **character select** (up to 8
save slots with Combat / Total level, title and a live paper-doll preview; create -> name -> customise the
look; delete asks to confirm) -> **play menu** (Solo; Host a new world, which picks a shareable
code; Join a world by code and server address — both remembered). Esc / Start in game opens the
**pause menu** (resume, character, settings, return to title, quit); it pauses only solo play.

Characters are saved client-side in Godot's `user://characters/` directory (one versioned JSON
file per character; `--profile=x` uses `characters_x/`). A character (look, skills, coins, bag,
equipment, wardrobe) travels with the player to any world. Old saves (one level + attributes)
are converted to skills on load (`docs/SKILLS.md`).

**Settings** (title screen or pause menu) are saved to `user://settings.json`
(`--profile=x` uses `settings_x.json`): volumes per bus, window mode / window size (integer
multiples of 640x360) / integer scaling, lighting quality (Off / Low / High), screen shake and hit-stop intensity, damage numbers,
chat bubbles, button prompt style, and the key / gamepad bindings.

### HUD and social

- **HUD**: top left the player frame (live portrait, Combat level, HP bar, the Kindle meter, the
  most recently trained skill's XP bar and name), coins, unspent skill-tree points with their key
  glyph, small skill XP / level-up toasts under the top edge, buffs and status marks; top right the
  connection / party state, zone name and the party list; bottom right the quick bar (the three
  ability slots and Hearthmend, then the tonic: icons, cooldown sweeps, counts, key / button
  glyphs); bottom centre the interaction prompt; bottom left messages, pickups and chat. The kit's
  widgets (`nodes/ability_hud.rs`) mount into host containers the HUD reserves (`nodes/hud.rs`).
- **Emotes**: ten pixel bubbles (wave, heart, laugh, cheer, nice, huh?, look out!, sad, grr,
  sleepy) from the emote wheel, shown over your head on every screen in the zone.
- **Chat**: lines go to the whole world (feed) and show as bubbles over the speaker's head.
- **Titles** chosen on the character sheet show under other players' nameplates; **inspect**
  (V near a player) shows their look, Combat / Total level, HP, equipped gear and best skills.

### RPG layer

- **Skills** (`docs/SKILLS.md`, `godot/data/skills.json`): everything you do trains a skill —
  each weapon class, Stride (running), Vaulting (jumps, dashes, wall kicks, pogos), Barkhide
  (taking hits), Emberlore (abilities, kindle), Tending (healing, revives), Anvilwork (the
  forge), Gleaning (chests, materials, coins), Haggling (trading), Wayfaring (new zones,
  shrines, levers), Kinship (fighting together). Each levels 1-50 on its own XP, and each level
  gives a point for **that skill's own tree** (passives and unlocks: wall / double jump in
  Vaulting, the early abilities in Emberlore, combo swings in the weapon trees, auras in
  Kinship...; one exclusive choice and a capstone per tree; free respec). **Combat level**
  (weapon, Barkhide, Emberlore) drives enemy / loot scaling and what others see; **Total
  level** (the sum) unlocks relic slots. Character menu → Skills.
- **Stats**: Max HP, Attack, Defence, Move speed, Crit chance, Dash cooldown — from gear and
  skill trees (no automatic growth).
- **Weapons** come in 8 classes (short blade, long blade, hammer, spear, dagger, axe, staff,
  scythe) that change hitbox reach, swing speed, damage and knockback.
- **Loot** is rolled per player (instanced): kills and treasure chests pop out coins, gear,
  tonics and materials that are pulled in by a magnet. Rarity (common → epic) decides how many
  rolled affixes an item gets and how strong they are. Nothing is auto-equipped.
- **Kill XP** goes to the skills you used in that fight (weapon by damage dealt, Emberlore for
  ability damage, Barkhide if you were hurt, Kinship for assists); allies in the zone get a share
  in the skills they used recently. **Death** drops 10% of carried coins
  where you fell (go back for them); you respawn at the last checkpoint shrine.
- **Looks never cost stats**: the wardrobe can show any part you own (or hide a slot) whatever
  you wear, and hair/face/skin/dyes can be changed any time. Other players see changes live.
- Menus pause the game only in solo; in co-op the world keeps running.

### Economy and long-term goals

The hub (Lanternrest) has four stations; walk up to one and press Up. All screens are list +
details, keyboard/gamepad navigable (Esc / B backs out), and pause the game only in solo.

- **Pell's Wares** (merchant): staples (tonics, basic materials) always in stock; 8 rotating
  pieces of gear rolled from the **world code + UTC day**, so friends in the same world see the
  same stock without any network traffic (base item and item level adapt to each viewer's
  level); sell anything (a share of its value, by rarity and item level); buy back the last 6
  things you sold at the price you got; **Cosmetics**: 28 merchant dyes and every gear look as an
  appearance-only unlock, shared by all your characters (52 dyes in total — the rest come from
  forge recipes and compendium milestones).
- **Forge**: data-driven recipes (`crates/client/data/recipes.json`: brews, refined materials,
  gear made at your level, gem dyes); **upgrade** gear +1…+10 (each +1 raises the item level;
  coins + tier ore, rising cost); **reroll** one affix into a different stat; **salvage** gear
  into scrap, ore and resonant embers (rare+ asks to confirm).
- **Stash**: storage chest + coin vault shared by all characters of a profile directory
  (`user://characters.account.json`); grows by 8 slots with some milestones.
- **Bounty board**: three daily notices (defeat N of a kind — party kills count —, bring N of a
  material, open N chests), seeded like the shop; up to 3 active; rewards coins, XP, a material.
- **Compendium** (character menu → Collection): items found, gear looks and dyes, foes defeated,
  zones found, milestones with permanent rewards (dyes, titles, stash rows, coins) and **titles**
  (pick one on the character sheet; `Character::title_text()` for nameplates).
- **Materials** drop by enemy kind (`enemies.json` ids, tables for every kind incl. those not yet
  in the game), by zone biome, plus rare gems; zone levels scale kill XP and loot level.
- **Balance** lives in one file, `crates/client/data/balance.json` (prices, sell share, upgrade /
  reroll / salvage costs, zone levels, drop tables, bounty rewards; skill curves and XP rates
  are in `godot/data/skills.json`).
  `cargo test -p coop-client balance_sim -- --nocapture` plays out income per zone (levels 1–44, through the Cinderworks), time to
  kill with typical skill trees (ordinary, elite, boss), the skill progression pace and the
  idle caps, and fails if a number leaves the bounds in its `sim` block.

### Professions: gathering and production

Ore veins, herbs, pools and old machinery in every zone are worked with a short skill check
(Delving: timed strikes; Foraging: cut when it opens; Angling: two-button line tension;
Scrounging: pry in the shown direction). Every player harvests their own copy of a node, so
friends never compete; rich nodes, tiers by skill level, respawn timers, enemies still attack.
The hub kitchen, the still, camp-fires at rest waypoints and the forge turn the materials into
meals (timed buffs; camp-fire feasts feed the whole party), tonics, weapon coatings, bombs,
dyes, bars, tier II / III arms and armour and relics, with batch crafting, an optional focus hit
for fine batches and recipes found from notes and experiments. Six new skills (Delving,
Foraging, Angling, Scrounging, Hearthcraft, Stillwork) with their own trees. See
[docs/PROFESSIONS.md](docs/PROFESSIONS.md); test hooks: `--prof-test`, `--prof-test=coop
--prof-feast`, `--prof-bot`, `--prof-shots=<dir>`.

### Abilities, relics and statuses

- **Kindle** (the second resource, a warm orange meter bottom right) fills when your hits land
  (more for charged heavies, crits and pogos) and is spent on abilities and **Hearthmend**: kneel
  for 1.1 s and draw warmth from it (heals a third of your Max HP; it roots you, and taking
  damage or being staggered breaks it).
- **Abilities** (`godot/data/abilities.json`, 11 to start): Cinder Bolt (burning bolt),
  Rootquake (staggering ground burst; plunges first in the air), Wisp Step (blink with
  i-frames), Gyre Cut (spinning cut, hangs in the air), Barkward (a shell that blunts the next
  hit), Lantern Pulse (heals you and nearby allies), Moonhook (returning blade), Glare Lure
  (a decoy lantern enemies chase, bursts at the end), Quickening Chime (party haste), Rime
  Thistle (chilling burst), Spore Veil (poison cloud). Each has a kindle cost, a cooldown, a
  telegraph and scales with your stats (damage with Attack, heals with Max HP, shells with
  Defence, cooldowns with the Dash stat). Three go on the **ability bar** (character menu → Kit).
  They come from skill trees (Emberlore: Cinder Bolt, Barkward, Wisp Step, Rootquake, Glare
  Lure; Tending: Lantern Pulse; Kinship: Quickening Chime) and from **Lorestones** (elites,
  bosses, chests, Pell's Wares, the forge).
- **Weapon classes** each have their own swing feel (reach, speed, knockback, combo length 1-4
  with a stronger finisher) and a **class special** on the charged heavy swing: Riposte Flurry
  (short blade), Crescent Wave (long blade), Earthsplitter shockwaves (hammer), Lunge (spear),
  Venomed Edge (dagger), Cleaving Whirl (axe), Ember Burst (staff), Reaping Arc lifesteal
  (scythe).
- **Relics** (`godot/data/relics.json`, 25): passive equippables in relic slots that grow with
  Total level (1 at the start → 5 at Total 240): more kindle per hit, a second air dash, full-health waves,
  thorns, coin magnet, longer i-frames, crit heals, airborne damage, faster revives, on-hit
  burn/chill/poison, shells, a lethal-blow save and more. Copies stack per the relic's rule
  (unique / add / diminishing), some pairs exclude each other. They drop from elites, bosses
  and chests; some are sold by Pell or forged (Relics recipes).
- **Statuses** (`godot/data/statuses.json`): burn, chill (slow), poison (stacks), stagger,
  shielded, haste — on players and enemies, with icons over heads and on the HUD. Some enemy
  attacks inflict them (spitter globs poison, colossus orbs burn, shockwaves stagger).
- **Movement unlocks**: wall jump and double jump (Vaulting tree, or Mossgrip Claws / Updraft
  Plume from bosses), saved per character.

### Enemies and the boss

- **Roster** (`godot/data/enemies.json`, AI in `crates/client/src/logic/enemy_ai/`): Shellgrub
  (crawler: patrol, chase, telegraphed lunge), Gloam Moth (hovers, locks on and dives, rises
  back slowly), Bloomspitter (rooted, lobs a glob onto where you stood — jump it, step out or
  slash it down), Stonehorn (winds up and charges with heavy knockback; into a wall it stuns
  itself and takes extra damage), Driplurk (hides on ceilings with a faint rim glow, drops when
  you pass below, pounces, climbs back). In the Cinderworks (act 3): Anvilback (a slow
  shield-bearer: its slab turns aside side hits from the front — get behind it or strike from
  above/below; telegraphed bash, guard down while it recovers), Slagworm (swims under the floor
  where it can't be hit, surfaces under you after a rumbling telegraph, then lies exposed),
  Cinderpot (a walking kiln that keeps its distance and lobs a spread of ember bombs) and
  Sparkmites (tiny swarms that circle you and dart in one by one). Every attack is telegraphed
  (red pulse + warning mark, >= 0.35 s) with fixed timings; down-slash pogo works on all of them.
- **Elites** (tinted, larger, tougher) carry one modifier — shielded (absorbs hits), swift, or
  volatile (a fused blast where it dies) — appear more often with more players, guard chests,
  and drop better loot. Enemy level = the zone's level (HP, damage, XP, loot).
- **Lantern Colossus** (Shardcrown Arena): wakes when you cross the arena gate (roar, boss
  music, the gate seals, boss bar), three phases (slam + shockwaves you must jump, orb volleys,
  summoned moths, falling shards), staggers after enough hits; HP and patterns scale with the
  party. While it fights, downed players can only be revived by allies; if everyone falls it
  resets. Victory opens the gate, bursts loot for everyone, marks the boss defeated in each
  participant's save and gives a first-kill reward. It can be fought again.
- **Kilnwraith** (The Great Kiln, Cinderworks): an agile fire spirit instead of a slow slammer —
  dashes across the kiln leaving flames on the floor, leaps above you and dives onto a marked
  spot (fire waves both ways), fans ember bolts, springs onto the walls to shoot down; phase 3
  dashes back and forth. Same framework as the Colossus (boss bar, intro, sealed gate, co-op
  scaling, late join, authority hand-over, first-kill reward, rematch) and its own theme.

### World round 2: the Cinderworks, waypoints, zone memory

- **Cinderworks** (act 3, past the Lantern Colossus — its arena's west door opens once it is
  down): an abandoned ember-lit foundry of seven zones — the Gate, the Slag Galleries, the
  Bellows Shaft, the secret Ember Vault, the Crucible Hall, the Great Kiln (boss) and the Cinder
  Lift, a rest stop whose old lift is a shortcut back up to Lanternrest (its gate works from
  below only). Hazards: **steam vents** (hiss, then a scalding column; on the wall clock, so
  every player sees the same cycle), **crumbling ledges** (give way under whoever stands on them,
  for everyone in the zone; re-form a few seconds later) and **conveyor belts**. Also new:
  **Ivy Cistern** (ruins) off the Sunken Belfry and **Geode Hollow** (crystal) under the Echoing
  Pools, plus **secret walls** (walk into the rock; it turns see-through) and an interior-detail
  pass on every zone (rock darkens with depth, buried features, back walls, foreground accents).
- **Waypoints**: brass beacons; touching one lights it for your character (saved) and makes it a
  checkpoint. Up at a waypoint: rest, fast-travel to any lit waypoint (world map behind the
  list), or travel straight to a party member in another zone (you land next to them).
  Lanternrest's beacon is always lit.
- **Zone memory**: an empty zone is remembered (the server keeps its last enemy snapshot), so the
  next player in continues from it: the dead stay dead for their respawn countdown (2.5 minutes
  for regular enemies, counted while the zone is empty too), gates/levers stay open. Resting at a
  shrine or waypoint brings every fallen enemy in the world back (`WorldRested`).
- **Audio**: exploration themes per biome (ruins, caverns, Cinderworks) and the Kilnwraith's own
  boss theme, ambience beds per biome (crossfaded when you change biome), per-surface footsteps
  (stone, moss, crystal, iron), SFX for every new enemy, hazard, boss move and the waypoints.

### Lighting and atmosphere

The world is lit like a lantern-carrier's descent (`crates/client/src/nodes/lighting.rs`):

- **Ambient**: a `CanvasModulate` darkens the world canvas to a per-biome colour (the town a
  little brighter); HUD, toasts and menus are on canvas layers and never darkened. Boss fights
  shift it by phase (the Colossus' arena cools and dims, the Great Kiln heats up and pulses in
  the last phase) and the lights gutter for a moment when a fight begins.
- **Lights**: a fixed pool of `PointLight2D` (20 on High, 8 on Low; additive, no shadows) is
  handed out every frame: every player's lantern first (each remote player is a moving light
  too), then bosses and short light pops from hits, kills and heals, then the zone's own
  sources (lanterns, crystals, glowing mushrooms, furnaces, crucibles, the forge, the merchant,
  shrines and waypoints, which brighten once activated) by distance to the view, plus glowing
  projectiles. Sources are plain structs in reused vectors (no per-frame allocation), each
  light has an additive halo so it also reads in open air, and fire flickers subtly (High).
- **Readability**: VFX, projectiles, telegraphs, shields, loot and enemy glow overlays (eyes,
  cores, flames) are unshaded; characters and enemies partly undo the ambient through the
  hit-flash shader (`lantern_lift`), so nothing that matters goes dark. Parallax layers are
  unlit and authored for a far > mid > playfield value order, with a fog band and light shafts.
- **Ambient particles** per biome: spores and dust (ruins), crystal motes (caverns), rising
  embers and falling ash (Cinderworks). Off turns all of it off (flat, fully lit world).

Cost (debug build, software GL under xvfb, 640x360): about 3 ms per frame on top of Off, and
about the same on Low and High; on a GPU it is negligible.

### Combat feel, audio and shared co-op combat

- **Feel**: hit-stop (attacker + victim only, never a global pause), trauma-model camera shake,
  camera look-ahead with a vertical dead zone, hit-flash shader, slash arcs / hit sparks / dust /
  death poofs / heal and level-up bursts from `assets/vfx/` (generated placeholders if missing),
  sprite-digit damage numbers (crits bigger, gold, "!"), low-health vignette + heartbeat, attack
  buffering and dash i-frames. Every tunable lives in `godot/data/tuning.json`.
- **Audio**: the `Audio` autoload (`AudioDirector`) plays named events from
  `assets/audio/sfx/manifest.json` with variation, pitch/volume jitter, polyphony limits and
  cooldowns; other players' and enemies' sounds are positional. Buses Master/Music/SFX/UI/Ambience
  (`default_bus_layout.tres`), volumes in **Settings** (saved to `user://settings.json`). Music
  crossfades between exploration and combat (enemies near / recent fighting), title theme in the
  menu, looped cave ambience, wall-slide loop, footsteps synced to the run cycle.
- **Shared combat**: everyone sees and hears every swing, hit, number and kill; enemy HP/damage
  scale with the number of players present; in co-op, 0 HP means **downed** (15 s bleed-out,
  teammates revive by holding E nearby) — a full death (bleed-out, or solo) applies the death
  penalty and respawns you at the last shrine. Party list (top right), nameplates with health bars
  over other players, join/leave chimes, pings.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace          # includes a real server + WebSocket clients integration test
cargo run -p coop-client --bin validate-levels   # zone files + exit graph (`just levels`)
GODOT=/path/to/godot ./scripts/smoke.sh   # headless: solo, creator, menu flow, RPG, zone travel,
                                          # co-op, emotes/chat/inspect,
                                          # shared combat, zone change mid-fight, shared gates,
                                          # every enemy kind, elites, boss solo + co-op,
                                          # abilities solo + co-op (party heal, statuses),
                                          # second boss, every exit, waypoints, zone memory
```

CI (`.github/workflows/ci.yml`) runs all of these on Linux, including the Godot smoke test.
`.github/workflows/build.yml` builds the downloadable packages (see *Packaged builds*).

## Architecture in one paragraph

The server is a **relay**: it groups connections into worlds by join code and worlds into zones
(one connection per player; `SetZone` moves you in place), sends each newcomer a snapshot of who
is in their zone (and the last enemy snapshot and shared gate states), relays player snapshots
latest-wins and gameplay events reliably within a zone, broadcasts the party roster to the whole
world, and never validates gameplay. Each client simulates its own character. One client per
zone is the **entity authority** (runs enemy AI/physics and broadcasts enemy snapshots); when it
leaves the zone, the server hands the role to the oldest remaining player there. Hits on
enemies are sent to the authority as events; kills are broadcast, and every player rolls their own
loot. Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Art/audio spec:
[docs/ASSETS.md](docs/ASSETS.md).

## Status

Early but playable: a world of nineteen tile-based zones across three biomes (mossy ruins,
crystal caverns and the Cinderworks foundry: a hub town with merchant and signposts, branching
paths, vertical shafts, secret walls and nooks, two boss arenas, a shortcut lift) with
checkpoint shrines, waypoints (fast travel), chests, gates and levers, spikes, steam vents,
crumbling ledges, conveyors, breakables and moving platforms; zones share one connection per
player and remember their state while empty ([docs/LEVELS.md](docs/LEVELS.md)). Nine enemy
kinds plus elites, the Lantern Colossus and the Kilnwraith, a full item catalogue
(`crates/client/src/logic/items.rs`), generated pixel art for characters, enemies, tiles, props
and UI.
