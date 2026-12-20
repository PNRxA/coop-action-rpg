# coop-action-rpg

*(Working title.)* An original 2D side-view **co-op action RPG**: tight melee-platformer combat
(precise jumps, dash, directional slashes with recoil and pogo-bounce), an RPG layer (loot,
equipment, levels) and deep paper-doll character customisation. Players drop in and out of each
other's worlds at any time, with no lobby and no player cap.

Built with **Godot 4.7** and **Rust** through [gdext](https://github.com/godot-rust/gdext)
(`godot` crate 0.5).

## Repository layout

```
crates/
  protocol/   shared wire protocol: messages, ids, appearance/item/stat types, postcard codec
  server/     tokio WebSocket relay (worlds, snapshots, relay, entity-authority migration)
  client/     the GDExtension (cdylib) loaded by Godot
    src/logic/  engine-free game logic (movement, combat, stats, inventory, loot, interp...)
    src/net.rs  WebSocket client on a background thread, channels to the main thread
    src/nodes/  thin Godot classes (Game, PlayerAvatar, EnemyNode, RemotePlayer, AppearanceRig)
godot/        the Godot project (project.godot, .gdextension, scenes, assets)
docs/         ARCHITECTURE.md (networking/authority), ASSETS.md (art & audio spec)
scripts/      smoke.sh: headless end-to-end test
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

# 3a. Play (menu: server address, world code, name; or Play solo / Customise)
godot --path godot

# 3b. Run a relay server (defaults: 0.0.0.0:7777; env COOP_BIND / COOP_PORT also work)
cargo run -p coop-server -- --port 7777
```

Open `godot/` in the Godot editor to work on scenes (`just editor`). Release builds:
`cargo build -p coop-client --release` (the `.gdextension` file maps release export templates to
`target/release`).

### Controls

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move | A/D or ←/→ | Left stick / D-pad |
| Aim slash up / down | W/S or ↑/↓ | Left stick / D-pad |
| Jump (hold for higher) | Space or Z | A / Cross |
| Slash | J or X | X / Square |
| Dash | K, C or Shift | RB / RT |
| Back to menu | Esc | Start |

Down-slash only works in the air; landing it on an enemy bounces you up (pogo).

### Command-line options (after `--`)

```sh
godot --path godot -- --solo                       # straight into a solo session
godot --path godot -- --connect=ws://host:7777 --world=friends --name=Ada
godot --path godot -- --customise                  # open the character creator
godot --path godot -- --profile=alt                # separate save file (character_alt.json)
godot --path godot -- --solo --bot                 # scripted input, for headless tests
```

The character (look, level, XP, bag, equipment) is saved client-side in Godot's `user://`
directory and travels with the player to any world.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace          # includes a real server + WebSocket clients integration test
GODOT=/path/to/godot ./scripts/smoke.sh   # headless: solo, creator, 2-client co-op + migration
```

CI (`.github/workflows/ci.yml`) runs all of these on Linux, including the Godot smoke test.

## Architecture in one paragraph

The server is a **relay**: it groups connections into worlds by join code, sends each newcomer a
snapshot of who is there (and the last enemy snapshot), relays player snapshots latest-wins and
gameplay events reliably, and never validates gameplay. Each client simulates its own character.
One client per world is the **entity authority** (runs enemy AI/physics and broadcasts enemy
snapshots); when it leaves, the server hands the role to the oldest remaining player. Hits on
enemies are sent to the authority as events; kills are broadcast, and every player rolls their own
loot. Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Art/audio spec:
[docs/ASSETS.md](docs/ASSETS.md).

## Status

Early scaffold: one placeholder test level (ASCII map), one enemy type, a placeholder item table,
placeholder shapes for every paper-doll layer (sprite sheets are picked up automatically when they
exist under `godot/assets/characters/`).
