# Lanterns Below

*(Working title; repository and build names use `coop-action-rpg`.)* A 2D side-view co-op action RPG: tight melee-platformer combat with loot,
use-based skills and paper-doll characters. Friends drop in and out of each other's worlds at
any time, with no lobby and no player cap.

## Features

- Precise jumps, dash and directional slashes with recoil, pogo bounces and deflects.
- 27 use-based skills (one per weapon class, Stride, Vaulting, Barkhide, the professions and more), each with its own tree.
- Professions: mine, forage, fish and scrounge resource nodes with quick skill checks; cook, brew and smith at stations.
- Instanced loot, fourteen weapon classes (three shoot, three cast), abilities, relics and status effects.
- A hub town with a merchant, forge, shared stash, daily bounties and a compendium.
- Seventeen NPCs with dialogue, a 44-quest story in seven acts, side quests, a quest log and a skippable tutorial.
- Forty-seven zones across seven biomes, six bosses, 36 [mini-bosses](docs/MINIBOSSES.md) and rare foes, waypoints, secrets, gusts, updrafts, tides and places where weight comes loose or light bears you.
- The Sounding: a weekly-seeded endgame dive through remixed rooms with voted modifiers, solo or with friends.
- Afterlit bosses: once beaten, a boss can be fought again as its hall remembers it, with new moves ([docs/REMATCHES.md](docs/REMATCHES.md)).
- Lantern Trials: short co-op challenge rooms (carry a lantern, paired plates, tethered foes) with ranks, a weekly featured trial and a seal shop ([docs/TRIALS.md](docs/TRIALS.md)).
- Old Fathom: a giant for a group of friends, up to thirty, by the clock or whenever you call it ([docs/OLD_FATHOM.md](docs/OLD_FATHOM.md)).
- Drop-in co-op through a small server that keeps your world while nobody is online: shared combat, revives, trading, friendly duels, a player market and a shared chest, emotes and chat.
- Co-op extras: party markers and a ping wheel, travel to a friend, face-to-face trading and timed world events anyone can join.
- A dressing room with ~290 looks, dye channels, patterns, poses and shareable outfit codes, earned across the game.
- Twenty-five [companions](docs/COMPANIONS.md) to find, name, dress and grow close to.
- [Treasure charts](docs/CHARTS.md): pictures of real places to find, and something buried there for everybody who comes along.
- Six [instruments](docs/INSTRUMENTS.md) you really play, alone or in time with friends, and tunes to collect.
- Weather underground that comes and goes for a whole world at once, and a photo mode to catch it ([docs/WEATHER_AND_PHOTOS.md](docs/WEATHER_AND_PHOTOS.md)).
- Every binding can be remapped; keyboard and gamepad are both supported. Display, graphics and accessibility options: [docs/SETTINGS.md](docs/SETTINGS.md).

## Play

Download the game for Windows, Linux or macOS from
[Releases](https://github.com/PNRxA/coop-action-rpg/releases) (tagged versions), or the newest Windows and Linux
builds from the latest [Build workflow](https://github.com/PNRxA/coop-action-rpg/actions/workflows/build.yml) run.
The builds are not signed; see [docs/PLAYING.md](docs/PLAYING.md) for how to open them. macOS has to be 11 or later.
`THIRD_PARTY.txt` in each download has the licences of the software of others in it.

To play with friends: **Play**, **Host online**, **Start hosting**, and give them the code (**Join with code**); no server needed. Or with a server of your own:

1. One person runs the relay server (`coop-server-<platform>.zip`, port 7777), or you use a hosted one.
2. Everyone enters the same server address (e.g. `ws://203.0.113.7:7777`) and world code.
3. Join and leave at any time. **Solo** needs no server.

Details: [docs/PLAYING.md](docs/PLAYING.md), controls: [docs/CONTROLS.md](docs/CONTROLS.md),
running a server: [docs/HOSTING.md](docs/HOSTING.md).

## Build and run from source

Prerequisites: Rust stable 1.94+ (`rust-toolchain.toml` selects it), Godot 4.7.x (standard
build, not .NET), and optionally [`just`](https://github.com/casey/just).
Set `GODOT` if Godot is not on `PATH` as `godot`.

```sh
just import   # build the extension and import the project (once after cloning)
just play     # build the extension and run the game
just server   # run the relay server on port 7777
just check    # fmt, clippy and tests (what CI runs)
just smoke    # headless end-to-end test
```

Without `just`: `cargo build -p coop-client`, then `godot --path godot`; the server is
`cargo run -p coop-server -- --port 7777`. Packaging, launch flags and tests:
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Repository layout

```
crates/protocol/  shared wire protocol: messages, ids, item and stat types, codec
crates/sim/       what a zone is and does, engine-free: levels, foes, shots, trials, world events
crates/server/    tokio WebSocket server (worlds, the zones that run, storage)
crates/client/    the GDExtension: engine-free logic/, net.rs, thin Godot nodes/
godot/            the Godot project: scenes, assets, data/*.json, levels/*.zone
docs/             design and reference documentation
scripts/          smoke.sh (end-to-end test), export.sh (package a platform), third_party.py (licence texts)
tools/            artgen (pixel art and app icon), audiogen (sound and music)
deploy/           Caddyfile for TLS; Dockerfile and docker-compose.yml are at the root
```

## Docs

- [CHANGELOG.md](CHANGELOG.md): what is new in each version.
- [PLAYING.md](docs/PLAYING.md): installing, joining friends, menus, settings and save files.
- [CONTROLS.md](docs/CONTROLS.md): default keyboard and gamepad bindings, rebinding.
- [FIRST_HOUR.md](docs/FIRST_HOUR.md): the opening as a new player gets it: what is said when, how it is checked, open decisions.
- [NEXT_IDEAS.md](docs/NEXT_IDEAS.md): where the game is thin, and proposals for what comes next (nothing built).
- [GAMEPLAY.md](docs/GAMEPLAY.md): RPG layer, economy, abilities, enemies, bosses and the world.
- [SKILLS.md](docs/SKILLS.md): the skill system, trees, XP sources and how to add a skill.
- [QUESTS.md](docs/QUESTS.md): NPCs, dialogue and quests: story, data formats, co-op rules.
- [REMATCHES.md](docs/REMATCHES.md): afterlit bosses: the choice, their moves, rewards, how to add one.
- [COOP.md](docs/COOP.md): party HUD, pings, travel to player, trading, world events, co-op synergies, scaling.
- [NAMED_GEAR.md](docs/NAMED_GEAR.md): named gear and sets: effects, sources, odds.
- [DUSK.md](docs/DUSK.md): darker worlds: the steps, who sets them, what they change.
- [MARKET.md](docs/MARKET.md): the market between players and the friends' chest: rules, limits, safety.
- [DUELS.md](docs/DUELS.md): friendly duels: rules, weights of all weapons, netcode.
- [OLD_FATHOM.md](docs/OLD_FATHOM.md): the giant for groups: the fight, scaling, rewards, how it is built.
- [TRIALS.md](docs/TRIALS.md): Lantern Trials, the co-op challenge rooms: mechanics, scaling, ranks, rewards, netcode.
- [CHALLENGES.md](docs/CHALLENGES.md): daily and weekly challenges: the goals, how they are picked, pay, the glint shelf.
- [BESTIARY.md](docs/BESTIARY.md): the book of every foe: what a page says when, where its words and numbers are, how to add one.
- [DEEDS.md](docs/DEEDS.md): the achievements: every deed, how it is counted, what it brings, how to add one.
- [INSTRUMENTS.md](docs/INSTRUMENTS.md): playing instruments: keys, playing together in time, tunes, adding one.
- [LODGINGS.md](docs/LODGINGS.md): every character's own decoratable room, furnishings, trophies and visiting friends.
- [PROFESSIONS.md](docs/PROFESSIONS.md): gathering nodes, skill checks, stations, recipes and the economy loop.
- [HOSTING.md](docs/HOSTING.md): running the server on a PC, VPS, Docker or behind TLS.
- [WORLD_STORE.md](docs/WORLD_STORE.md): what the server keeps of a world, and how nothing gets lost.
- [DEVTOOLS.md](docs/DEVTOOLS.md): the dev menu (F1) and console (~): travel anywhere, spawn, set levels, snapshots; every command.
- [DEVELOPMENT.md](docs/DEVELOPMENT.md): building, launch flags, tests, CI and packaging.
- [ARCHITECTURE.md](docs/ARCHITECTURE.md): networking, who decides what, and client structure.
- [LEVELS.md](docs/LEVELS.md): zone file format, world graph, props and adding a zone.
- [ASSETS.md](docs/ASSETS.md): art and audio specification.
- [COSMETICS.md](docs/COSMETICS.md): the dressing room, looks and how they are earned, the appearance format.

## Licence

[MIT](LICENSE), except the sounds and music in `godot/assets/audio/`, which it does not cover.
