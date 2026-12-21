# Common tasks. Install `just` (https://github.com/casey/just) or run the commands by hand.
# Set GODOT to your Godot 4.7+ binary if it isn't on PATH as `godot`.

godot := env_var_or_default("GODOT", "godot")
port := env_var_or_default("COOP_PORT", "7777")

default:
    @just --list

# Format, lint, test (what CI runs).
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

fmt:
    cargo fmt --all

# Build the GDExtension (debug) so Godot can load it.
client:
    cargo build -p coop-client

# Build the GDExtension in release mode.
client-release:
    cargo build -p coop-client --release

# Package the game for PLATFORM (linux-x86_64 | windows-x86_64 | macos-universal) into dist/.
# Needs Godot export templates and that platform's release library in target/release.
package PLATFORM="linux-x86_64":
    cargo build --release -p coop-client -p coop-server
    GODOT={{godot}} ./scripts/export.sh {{PLATFORM}}

# Build the relay server Docker image.
docker:
    docker build -t coop-action-rpg-server .

# Run the relay server.
server *ARGS:
    cargo run -p coop-server -- --port {{port}} {{ARGS}}

# Open the Godot editor on the project.
editor: client
    {{godot}} --path godot --editor

# Run the game (menu).
play *ARGS: client
    {{godot}} --path godot -- {{ARGS}}

# Run the game straight into a solo session.
solo: client
    {{godot}} --path godot -- --solo

# Re-import assets headlessly (needed once after cloning / after adding art).
import: client
    {{godot}} --headless --path godot --import

# Validate every zone file in godot/levels and the exit graph.
levels:
    cargo run -q -p coop-client --bin validate-levels

# Screenshot every zone + the world map into DIR (needs a display; e.g. under xvfb-run).
world-shots DIR: client
    {{godot}} --rendering-driver opengl3 --path godot -- --solo --world-shots={{DIR}}

# Headless end-to-end stages (scripts/smoke.sh --list; e.g. `just smoke core`).
smoke *STAGES:
    GODOT={{godot}} ./scripts/smoke.sh {{STAGES}}
