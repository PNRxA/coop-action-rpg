# Performance

How the game is measured, what was found and fixed, the budgets that guard it, and what can
only be checked on a machine with a real GPU.

## Method

Everything below is a **release** build of the extension (`cargo build --release -p
coop-client`, what the exported game ships), run by the Godot 4.7.2 **editor** binary (export
templates are not needed: the editor always loads `linux.debug.*` from the `.gdextension`, so
`scripts/perf.sh` runs a mirror of `godot/` in `target/perf-project-release` whose
`.gdextension` points at `target/release/libcoop_client.so`). The engine part is therefore the
editor build of Godot, a little slower than the export template: engine numbers are upper
bounds.

- **CPU side (measured well).** Headless scenes run with `--fixed-fps 60`: every frame is
  1/60 s of game time and runs as fast as the CPU allows, so the frame interval *is* the CPU
  cost of a frame (game tick + engine work; the dummy renderer draws nothing). The game tick is
  split into per-system spans (`logic/perf.rs`: net, player, zone, lighting, enemies,
  encounter, kit, remotes, post, coop, hud, quests, prof, compose, save, zone load). A counting
  global allocator gives Rust allocations per frame (and per system). One-off costs (a look
  composed, a zone built, a save written) are recorded as events.
- **GPU side (only bounded here).** The machine has no GPU. Windowed scenes run under
  `xvfb-run` with `--rendering-driver opengl3` (Mesa llvmpipe, software): they give **draw
  calls, objects, primitives, texture memory and light counts** exactly, but their frame times
  are the software rasteriser's and say nothing about a real GPU.
- Every scene runs 3 times; tables show the median (`[min-max]` in the harness output). The
  machine is a shared 4-core box with other jobs running, so single-digit-percent differences
  are noise; only the large effects below are claimed.

### Running the harness

```sh
scripts/perf.sh                          # headless scenes, 3 runs each, median table
scripts/perf.sh windowed                 # xvfb + software GL: draw calls, texture memory
scripts/perf.sh net                      # 30 relayed players / 8 real clients (relay server)
scripts/perf.sh hub-crowd30 --reps=5     # chosen scenes; --list shows them all
scripts/perf.sh --check budget           # the budgets (smoke stage `perf`)
PERF_LIB=/path/to/old/libcoop_client.so scripts/perf.sh ...   # compare another build
```

Scenes: `title`; `hub-idle`; `hub-crowd8` / `hub-crowd30` (8 / 30 dressed puppets with
companions arriving at once, `--cosmetics-test=crowd=N,pets`); `combat-solo` (Breathing Hall,
fight bot, respawning foes) and `combat-elite`; `boss1..3`; `event` (a vigil world event);
`sounding` (a dive measured from fathom ~5 on, with a voted modifier); `zone-hop` (the exit
tour through all 54 links); `net-crowd30` (one game client among 30 relayed players, the
`crowd` example); `net-coop8` (eight real clients fighting: the authority P1 and a viewer P8);
`w-*` are the windowed variants. Each run prints one `[perf-summary] {json}` line and writes
`summary.json` (frame time avg/p50/p95/p99/max, per-system ms, allocations, draw calls,
nodes, orphans, lights, remotes, texture / static / RSS memory, net KB/s, startup ms, and the
compose / zone-load / save event distributions). Frames over 50 ms log `[perf] hitch` with the
engine time before and after the game tick and the top systems.

Flags (any session): `--perf-harness=NAME --perf-warmup=N --perf-frames=N --perf-out=FILE
--perf-quit`, `--perf-soak=SECS` (memory / node lines), `--perf-overlay`, `--perf-shot=FILE`.

## Findings and fixes

Release build, headless, median of 3 (before -> after):

| scene | frame avg ms | frame p99 | worst frame | game tick avg | allocs / frame (p50) |
|---|---|---|---|---|---|
| title | 0.01 -> 0.01 | 0.04 -> 0.02 | 0.14 -> 0.09 | 0 | 0 |
| hub idle | 0.25 -> 0.31 | 1.04 -> 1.39 | 5.8 -> 6.2 | 0.14 -> 0.13 | 118 -> 32 |
| hub, 8 dressed players arrive | 0.86 -> 0.47 | 2.0 -> 3.9 | **396 -> 8** | 0.57 -> 0.23 | 136 -> 49 |
| hub, 30 dressed players arrive | 1.68 -> 0.72 | 1.7 -> 5.2 | **1310 -> 17** | 1.43 -> 0.41 | 180 -> 93 |
| combat solo (21 foes) | 0.66 -> 0.64 | 2.0 -> 2.4 | 7.0 -> 7.0 | 0.43 -> 0.38 | 36 -> 37 |
| combat, all elite | 0.70 -> 0.61 | 2.2 -> 1.8 | 6.9 -> 4.7 | 0.42 -> 0.37 | 37 -> 38 |
| boss 1 / 2 / 3 | 0.38 / 0.30 / 0.25 -> 0.33 / 0.31 / 0.24 | ~1.5 -> ~1.4 | 5-7 -> 4-7 | 0.15-0.20 -> 0.13-0.15 | 33 -> 34 |
| world event | 0.53 -> 0.42 | 2.4 -> 1.6 | 14.8 -> 11.0 | 0.30 -> 0.25 | 35 -> 36 |
| the Sounding | 0.50 -> 0.52 | 2.2 -> 2.8 | 52 -> 46 | 0.26 -> 0.28 | 31 -> 34 |
| zone hopping | 3.8 -> 2.9 | 55 -> 40 | 63 -> 59 | 1.06 -> 1.01 | 35 -> 35 |
| 30 relayed players (real time) | - | 15.7 -> 11.0 | 20 -> 14 | 0.91 -> 0.65 | - |
| 8 clients fighting, authority (real time) | - | 26 -> 19 | 52 -> 43 | 1.20 -> 0.76 | - |

(Real-time scenes' frame intervals include the engine's idle time; compare the tick. The
"before" crowd frames include the arrival frame; hub idle's allocations were mostly the route
test bot copying the zone every frame.)

One-off costs (ms, median of the per-run maximum / median):

| | before | after |
|---|---|---|
| composing one look on the main thread | 28-36 (one look), 62-75 (in a crowd) | 0 for other players: ~2 ms of file reads + upload per look, spread at <= ~3 ms a frame; ~15 for the local player's first look |
| 30 players arriving (`spawn_ms`) | 1310 | 16 |
| zone build in the tick, zone-hop p50 / worst | 10 / 27 (one run 75) | 10 / 26 (same work) |
| frames of the zone-hop tour, p95 / p99 | 42 / 55 | 31 / 40 (less engine time after the build) |
| character save on the main thread | 1-6 typical, up to 47-119 under load (fsync) | 0.5-1 (serialising; the write is on a background thread) |
| startup to first frame (title / session) | 250 / 300-350 | 200 / 250 |

What the measurements showed, in order of impact:

1. **Look composition blocked the frame** (`nodes/appearance_rig.rs`). A new look decodes a
   dozen 288x1056 layer sheets and their dye masks (PNG, through Godot's loader: ~2 ms each)
   and dyes them on the CPU: 30-35 ms per look in a release build, so 30 players arriving at
   once froze the game for 1.3 s (8: 0.4 s), and every outfit change was a 30 ms hitch. Now
   other players' looks (and any change of a look already shown) are composed on two worker
   threads: the main thread reads the layers' imported `.image` files (Godot's `GDIM` wrapper
   around the PNG) a few per frame, the workers decode them (Rust `png`, ~2x faster than the
   engine's loader) and compose, and finished looks become textures within ~3 ms per frame. A
   rig keeps its previous look until the new one is ready. The local player's first look is
   still composed at once (~15 ms, at session start). **Pixel identity** is proven by
   `--cosmetics-test=compose-check` (smoke stage `cosmetics-crowd`): 24 random looks composed
   from Godot's decoder and from the pipeline must match byte for byte; unit tests cover the
   PNG conversion rules and job == direct composition on any thread.
2. **Allocator memory after a burst of compositions.** Freed multi-MB buffers stayed resident
   (glibc raises its mmap threshold): +75 MB RSS after 30 arrivals. `malloc_trim` once the
   burst is done brings RSS back to the old 265 MB.
   The look cache also kept every look ever composed (40, each 1.2-2.4 MB of texture memory):
   in a 60-minute soak with an outfit change every 90 s Godot's memory climbed by ~100 MB.
   Now at most 8 looks nobody wears are kept (`UNUSED_LOOKS`), plus whatever is on screen.
3. **Saves wrote and fsynced on the main thread** on every kill, pickup, level-up and harvest
   (1-6 ms, spikes to 119 ms on a busy disk). These now go through a background writer
   (`logic/savefile.rs::write_atomic_soon`): same atomic temp + fsync + rename + `.bak`, one
   queue so writes keep their order, a queued write only replaced by a newer write of the same
   file queued right behind it (the files on disk always match a state the synchronous sequence
   would have passed through). Every synchronous save (trades, menus, quitting) and every load
   waits for the queue first, so trade journal steps are on disk before the peer is told, as
   before (smoke `trade-crash` kills the process right after them). Exiting flushes. Unit test:
   order, coalescing and sync-after-async.
4. **Zone changes** cost ~50-60 ms frames (under the fade to black): ~10-25 ms building the
   zone (tiles 4-7, backdrop, props, enemies) and ~30 ms of engine time after it (old zone
   teardown, tile layer updates, physics shapes). The rock margin drawn around every map (24 x
   14 cells each side) was more than half of all terrain cells, each with a collision shape;
   only the 2 cells next to the map collide now (`zone_view::MARGIN_SOLID`), the rest is drawn
   by a layer without collision (same tiles, same z). Zone-hop p95 41.7 -> 30.6 ms.
5. **Per-frame allocations.** The route bot (tests) cloned the whole zone every frame; the
   real game makes ~35 small allocations a frame (HUD data strings, party list, candidates),
   which cost microseconds: left alone, guarded by a budget.

Checked and found cheap (no change): enemy AI (21 foes: 0.2 ms; dormant world-event creatures
are not ticked), lighting assignment (0.01 ms, allocation-free), HUD (change-detected; 0.01-0.14
ms), network decode (on the network thread; 30 players: 0.04 ms to drain, 0.06 ms to
interpolate), remote players at 30 (combat post 0.26 ms), JSON data (each file parsed once and
cached), the relay server (below).

## Stability and leaks

- **Monkey solo, 60 min of game time** (`scripts/soak.sh solo 3600`: random input plus a zone
  hop every 45 s and a new outfit every other hop) and **four co-op monkeys for 30 min of real
  time** (`scripts/soak.sh coop 1800`: hops, outfits, a vigil world event every 2 min, a trade)
  — results in the table below.
- **Relay churn** (`scripts/soak.sh churn 3000`, `crates/server/examples/churn.rs`): 3000
  join/leave cycles, 24 at once, a third leaving cleanly, a third dropping the TCP connection,
  a third sending half a frame, three residents keeping the worlds alive: server RSS 4.7 MiB at
  the start, 6.1 after 700 cycles, 6.2-6.3 after 3000 (flat), 4.7 % of one core, 0 failures.
- **Clean shutdown**: no `ObjectDB instances leaked` / `resources still in use` at exit in any
  harness or soak run; the save writer is flushed in `Game::exit_tree`.

SOAK_TABLE

## Budgets

`scripts/perf-budgets.txt`, checked by `scripts/perf.sh --check budget` (smoke stage `perf`,
group `perf`, not part of `core` or `full`; it wants the machine to itself) and nightly in CI
(job `perf budgets`). Only CPU-side numbers that are stable on a busy machine, each several
times the measured value: game tick averages, the worst frame when 8 / 30 players arrive (was
0.4 / 1.3 s), main-thread composition time per look, allocations per frame, node counts, zero
orphan nodes, zone build p50 / worst.

## Debug overlay

F3 in any session (or `--perf-overlay`) shows a frame-time graph (green under 17.5 ms, yellow,
red over 33 ms, guides at 16.7 / 33.3 ms), average / worst frame and FPS, draw calls and
objects, nodes, lights on, remote players, enemies, network in/out KB/s, RSS, texture memory
and Rust allocations per frame. Screenshots: `coop-action-rpg-previews/perf/`.

## What only a real GPU can tell

Please report these with the overlay (F3) on real hardware, ideally a low-end laptop GPU and
an integrated GPU, at 1x and fullscreen:

- **Frame time and FPS** in the hub (19 lights in view), a dense combat zone, a boss, and with
  many players (8 / 30). Here the frame time under software GL is 15-35 ms, all of it the
  rasteriser.
- **Lighting cost**: Settings -> Lighting High (up to 20 pooled `PointLight2D`) vs Low (8) vs
  Off; the light count is on the overlay. Every lit canvas item is shaded per light in view.
- **Renderer**: the project does not set `rendering_method`, so desktop builds use Forward+
  (Vulkan). For a 2D game the Compatibility renderer usually starts faster and runs on more
  GPUs; compare `--rendering-method gl_compatibility` before changing the project default
  (visuals may differ slightly).
- **Draw calls** (exact here): ~90-100 in normal scenes, 320 with 30 dressed players (each
  player: look + glow sprites, nameplate, title, health bar, badge, companion).
- **Texture memory** (exact here): 11-23 MB in normal scenes; every distinct look on screen
  adds 1.2 MB (sheet) + 1.2 MB if it glows, so 30 distinct players add ~90 MB (101 MB total);
  at most 40 looks are cached.
- **Overdraw**: ambient particles (`CpuParticles2D`, 1-2 emitters per biome), the parallax
  backdrop and light halos are additive full-screen-ish layers; worth a look on fill-rate
  limited GPUs.

Quality settings beyond the existing Lighting Off/Low/High were not added: on the CPU side
lighting, particles and companions cost hundredths of a millisecond, and the GPU side could
not be measured here; the overlay numbers above are what would justify them.
