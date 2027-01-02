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
scripts/perf.sh net                      # 30 other players / 8 real clients (with a server)
scripts/perf.sh hub-crowd30 --reps=5     # chosen scenes; --list shows them all
scripts/perf.sh --check budget           # the budgets (smoke stage `perf`)
PERF_LIB=/path/to/old/libcoop_client.so scripts/perf.sh ...   # compare another build
```

Scenes: `title`; `hub-idle`; `hub-crowd8` / `hub-crowd30` (8 / 30 dressed puppets with
companions arriving at once, `--cosmetics-test=crowd=N,pets`); `combat-solo` (Breathing Hall,
fight bot, respawning foes) and `combat-elite`; `ranged-storm` (the same fight with a sling and
96 shots of all three ranged families in the air throughout, `--shot-storm=96`); `boss1..3`; `event` (a vigil world event);
`sounding` (a dive measured from fathom ~5 on, with a voted modifier); `zone-hop` (the exit
tour through all 54 links); `net-crowd30` (one game client among 30 relayed players, the
`crowd` example); `net-coop8` (eight real clients fighting: P1, who came first, and P8);
`combat-magic`, `town-band` and `boss5-party` ([With everything on](#with-everything-on));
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
| title | 0.01 -> 0.01 | 0.04 -> 0.02 | 0.14 -> 0.07 | 0 | 0 |
| hub idle | 0.25 -> 0.36 | 1.04 -> 1.05 | 5.8 -> 2.2 | 0.14 -> 0.16 | 118 -> 42 |
| hub, 8 dressed players arrive | 0.86 -> 0.44 | 2.0 -> 1.7 | **396 -> 7** | 0.57 -> 0.23 | 136 -> 59 |
| hub, 30 dressed players arrive | 1.68 -> 0.68 | 1.7 -> 4.5 | **1310 -> 15** | 1.43 -> 0.40 | 180 -> 103 |
| combat solo (21 foes) | 0.66 -> 0.64 | 2.0 -> 1.7 | 7.0 -> 5.3 | 0.43 -> 0.39 | 36 -> 50 |
| combat, all elite | 0.70 -> 0.63 | 2.2 -> 1.8 | 6.9 -> 4.1 | 0.42 -> 0.38 | 37 -> 48 |
| boss 1 / 2 / 3 | 0.38 / 0.30 / 0.25 -> 0.36 / 0.36 / 0.26 | 1.9 / 1.6 / 1.5 -> 1.4 / 1.4 / 1.3 | 7.0 / 4.8 / 6.5 -> 3.7 / 4.2 / 3.1 | 0.15-0.20 -> 0.15-0.17 | 33 -> 44 |
| world event | 0.53 -> 0.49 | 2.4 -> 1.6 | 14.8 -> 5.0 | 0.30 -> 0.26 | 35 -> 46 |
| the Sounding | 0.50 -> 0.52 | 2.2 -> 1.8 | 52 -> 40 | 0.26 -> 0.29 | 31 -> 44 |
| zone hopping | 3.8 -> 2.7 | 55 -> 38 | 63 -> 50 | 1.06 -> 0.96 | 35 -> 43 |
| 30 relayed players (real time) | - | 15.7 -> 11.0 | 20 -> 14 | 0.91 -> 0.65 | - |
| 8 clients fighting, the one that ran the foes (real time) | - | 26 -> 19 | 52 -> 43 | 1.20 -> 0.76 | - |

(Real-time scenes' frame intervals include the engine's idle time; compare the tick. Both
crowd columns include the arrival frame. Hub idle's allocations were mostly the route test bot
copying the zone every frame. The ~10 extra allocations a frame in most "after" scenes came
with the merged UI work (the world-event tracker in `coop`): its schedule is now reused between
slot boundaries and its text rebuilt only when what it shows changes (whole seconds, counts,
whole percents), so a running event allocates nothing per frame there. Allocations per frame (p50, release,
`smoke perf` after that change): hub idle 42 -> 29, 30 players 103 -> 90, combat 50 -> 34,
boss 1 44 -> 31, event 46 -> 42, the Sounding 44 -> 31, zone hop 43 -> 32.)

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
   dozen 288x1584 layer sheets and their dye masks (PNG, through Godot's loader: ~2 ms each)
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
cached), the server (below).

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

| run | RSS first / peak / last (MB) | Godot static memory (MB) | nodes | orphan nodes | at exit |
|---|---|---|---|---|---|
| solo 60 min, before | 147 / 305 / 305, still climbing | 46 -> 147, climbing | 306-560 | 1 at the end | 1 `HBoxContainer` + 1 RID leaked |
| solo 60 min, after | 148 / 262 / 247, flat over the second half | 46 -> 85-92, flat | 291-650 | 0 | clean |
| 4 clients 30 min, before | 148 / 273-289 / 273-289 (+18-29 in the second half) | 46 -> 113-132 | 304-734 | 0-2 | - |
| 4 clients 30 min, after | 149 / 250-261 / 247-250, flat over the second half | 46 -> 88-90, flat | 312-743 | 0-1 | one client: 1 orphan `CanvasItem` after a fishing check interrupted by a hit just before quitting (not reproduced since: `--prof-test=interrupt` in smoke `prof` checks that case solo, see below) |

The interrupted-fishing leak could not be reproduced in isolation (solo and with two clients on
a relay, with and without the reel held, with `--verbose`): orphan count unchanged, nothing
leaked at exit. Smoke `prof` now runs that case (`--prof-test=interrupt`) and fails on an orphan
or a leak; the original soak conditions (monkey input, real enemy hits, 30 min) were not re-run.

Leaks found and fixed: every composed look stayed cached (see 2 above); the dressing room left
its sub-tab row orphaned (never added, never freed) each time a single-slot tab was rebuilt,
which showed up as an orphan node and `ObjectDB instances leaked` at exit after the hour-long
soak. Monkeys: 0 problems (stuck player / bad numbers), 0 errors, saves load.

### Stages that failed only under load

These smoke stages failed in full runs (load > 12) and passed alone; each time it was the test,
not the game:

- `coop-eight` ("remote players jumped"): the jump metric divided a remote player's on-screen
  step by the *observer's* physics step (1/60 s) while the interpolation follows the wall
  clock, so every late frame of the watching client counted as a jump of every remote player.
  It now divides by the wall time between displayed frames (`remote_player.rs`).
- `boss-coop` / `boss2-coop` / `boss3-coop` ("Bravo did not see the intro"): Bravo got a fixed
  1 s head start on Alpha walking into the boss; a slow start lost the race. Alpha now waits at
  the door until Bravo is in the zone (`--wait-for-party=2`), and Bravo starts once Alpha's
  welcome is logged.
- `world-event-hunt` ("the quarry did not roam"): judged from one client's status samples (a
  slow client could take them all inside one 18 s roam leg). The zone logs each roam
  leg it sets (`[event] quarry roams leg=...`); the stage requires two different targets and
  takes the quarry's positions from all the clients.
- `world-event-hunt` again ("why=time": 728 of 1029 damage in its 150 s): the window follows the
  wall clock, the fight slows down with the machine, and the escort, which keeps coming, draws
  the bots' blows. The window is now 600 s, and the stage picks the schedule's period so that a
  hunt starts seconds after launch instead of up to a whole period later.
- `dev-character` ("nothing hit the bot without god mode"; chance, not load): a fight bot's blows
  stagger its foe, so in 25 s it was bitten once or never, and one-hit kills left god mode
  nothing to prove. God mode is now judged on a player standing still among four grubs, bitten
  before and after it; one-hit kills keep a fight of their own.
- `ranged-pilot` ("the sweep never ended"; chance, not load): Up aims a bow, and talks beside a
  townsperson. The pilot opened Jory's talk, its jump chose "Let's trade" and it stood in the shop
  until the frames ran out. It now leaves a talk or a station it has opened.
- `boss3` ("missing summoned", 2 of 27 runs; chance, not load): the bot felled the Soughmother in
  some 35 blows, now and then before she had summoned in any fight. Its blows are weaker now
  (`--hit-mul` 25 instead of 90) and the run longer: 2 to 11 summons in each of eight runs.

## Budgets

`scripts/perf-budgets.txt`, checked by `scripts/perf.sh --check budget` (smoke stage `perf`,
group `perf`, not part of `core` or `full`; it wants the machine to itself) and nightly in CI
(job `perf budgets`). Only CPU-side numbers that are stable on a busy machine, each several
times the measured value: game tick averages, the worst frame when 8 / 30 players arrive (was
0.4 / 1.3 s), main-thread composition time per look, allocations per frame, node counts, zero
orphan nodes, zone build p50 / worst. Scene `lodge-full` is a lodging at the furnishing budget
(48 pieces, 8 lights): its tick, allocations, nodes and orphans have budgets too (debug build:
0.7 ms tick, 339 nodes).

### Ranged combat

Release build, headless, median of 3; `main` = the build before ranged weapons with its own art,
same machine, back to back (busy: single-digit percents are noise):

| | tick avg ms | frame avg ms | allocs / frame p50 | nodes | RSS MB |
|---|---|---|---|---|---|
| combat solo, `main` -> now | 0.35 -> 0.31 | 0.57 -> 0.51 | 43 -> 42 | 581 -> 577 | 162 -> 170 |
| 8 dressed players, `main` -> now | 0.18 -> 0.17 | 0.41 -> 0.40 | 49 -> 48 | 448 -> 453 | 219 -> 259 |
| 30 dressed players, `main` -> now | 0.36 -> 0.36 | 0.68 -> 0.76 | 93 -> 92 | 749 -> 752 | 273 -> 340 |
| `ranged-storm` (96 shots) | 0.51 | 0.85 | 64 | 714 | 177 |

All shots, marks and previews are one canvas item, so a volley adds no nodes; what a flight is
tested against (solids near it, gates, foes, strikable projectiles) lives in buffers that are
reused, and friends who don't whirl a sling cost nothing. The doll sheets grew by half (288x1056 ->
288x1584, the aiming rows): the local player's first look takes 12-16 -> 17-19 ms, a friend's look on the
main thread 1.3 -> 1.2 ms at the median (p95 3.9 -> 6.3), and each distinct look on screen
0.6 MB more video memory plus its copy.

### Weapon moves

Every melee class has 18-23 attack cells of its own ([ASSETS.md](ASSETS.md#weapon-moves)). Had they gone into the base
sheets, every look would carry eight classes' (more than twice the texture). They are in one pack per class instead, of
which a look reads and composes only its own: 4 rows more on a sheet of 33. The same release build with and without the
`moves` of `anim.json`, two runs each, 30 dressed players in the hub:

| | without | with |
|---|---|---|
| one look's sheet (as much again if it glows) | 1.82 MB | 2.05 MB |
| texture memory, whole scene | 170 MB | 174 MB |
| longest composition (the local player's first look) | 17 ms | 20-25 ms |
| tick avg (headless) | 0.44 ms | 0.48 ms |
| RSS (headless) | 364 MB | 333 MB (noise) |
| start to first frame | 350 ms | 370-500 ms |
| files | 13.9 MB of sheets | + 8.7 MB of packs |

The packs' PNGs have palettes (a third of the size of RGBA).

### With everything on

After the market, challenges, instruments, access options, magic and mini-bosses (release build, headless, one run each on a quiet 4-core machine;
all 77 budgets held, the new scenes have their own since):

| | tick avg / p99 ms | frame avg / worst ms | allocs / frame p50 | nodes | RSS MB |
|---|---|---|---|---|---|
| hub idle | 0.20 / 0.38 | 0.45 / 1.5 | 37 | 373 | 176 |
| 30 dressed players arrive | 0.45 / 3.7 | 0.77 / 24 | 102 | 841 | 351 |
| combat, a blade | 0.64 / 1.1 | 0.96 / 6.3 | 48 | 657 | 190 |
| `combat-magic`: the same with a censer | 0.61 / 1.1 | 0.93 / 6.5 | 70 | 675 | 200 |
| `ranged-storm` (96 shots) | 0.78 / 2.0 | 1.25 / 8.7 | 75 | 761 | 198 |
| `town-band`: 30 puppets, five players making music | 0.35 / 1.2 | real time | 1 | 996 | 358 |
| `boss5-party`: a blade and three focuses at the Counterpoise | 0.31 / 1.4 | real time | 0 | 503 | 250 |

A zone now takes 21 ms to build at the median and 59 at worst (10 and 26 in the first table; 13 of them are its tiles, the worst are foes seen for the first time), and the engine 25 to 80 ms after it: more art
and more things in every zone. It happens under the fade to black and is within its budget (60 / 200), but it is the
next thing to look at.

## Debug overlay

F3 in any session (or `--perf-overlay`) shows, on the left edge between the quest tracker and
the feed (it covers no HUD piece), a frame-time graph (green under 17.5 ms, yellow,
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
  adds 1.2 MB (sheet; 1.8 MB since the 11 ranged rows) + as much again if it glows, so 30 distinct players add ~90 MB (101 MB total);
  at most 40 looks are cached.
- **What the foes' sheets hold**: uncompressed, all of them (bodies, effects, glow maps, every boss) are 342 MB (271
  before the Eaves; the Caretaker alone is 44). It would be 200 more with glow maps as large as the bodies; they are cut
  to what is lit (`tools/artgen/glow.py`). The client kept every sheet it had shown until it exited. It now lets go of
  some (`logic/sheet_budget.rs`, `nodes/sheet_sprite.rs`): as it comes into a zone, while the screen is still dark, those
  asked for the longest ago go until **150 MB** are left. Never one that something still shows (textures count who holds
  them: a foe, its remains, a page of the Bestiary), and none that the zone or one next to it needs. Who stays within
  two or three regions never gets that far. Measured on a tour of all 47 zones and back to the hub, twice, 4 s and a
  fight in each (release build, software GL):

  | limit | sheets kept, most / at the end | texture memory, most / at the end | RSS at the end | zone entry p50 / worst, second round |
  |---|---|---|---|---|
  | none | 229 / 229 MB | 380 / 380 MB | 836 MB | 26 / 48 ms |
  | 150 MB | 163 / 149 MB | 292 / 277 MB | 735 MB (shorter stays, 0.5 s) | 32 / 86-98 ms (the Caretaker's hall) |
  | 100 MB | 124 / 99 MB | 240 / 211 MB | - | - |

  A sheet that comes back costs what it cost the first time, so no entry is slower than the first one was (33 / 92 ms),
  and all of it lies in the dark of the fade. Headless, where no software GL hides it, the two are the same: frames p99
  6.5 and 6.6 ms, longest 126 and 125-134 ms, zone entry p50 25 and 27 ms, longest 71-74 ms. Letting go itself takes 1 to 7 ms.
  `--perf-soak=SECS` prints `sheets_mb` and `sheets_shown_mb`; `--sheet-budget=MB` sets another limit (0: nothing stays
  that isn't shown or near).
  Texture memory in a fight: Breathing Hall 35.8 MB, Bell Deeps 39.6, the Long Plumb 39.3.
- **Overdraw**: ambient particles (`CpuParticles2D`, 1-2 emitters per biome), the parallax
  backdrop and light halos are additive full-screen-ish layers; worth a look on fill-rate
  limited GPUs.

## Graphics presets

Settings -> Graphics ([SETTINGS.md](SETTINGS.md#graphics-graphics-plus-videolighting)):
Low / Medium / High presets over lighting, particles, parallax, ambient effects, rock
detail and atmosphere. Scenes `*-low`, `*-medium` (`scripts/perf.sh presets`, `--graphics=`); High is the
default scene. Release build, median of 3; windowed = xvfb + software GL at 1280x720 (draw
calls, lights and texture memory exact; frame times are the software rasteriser's, only the
relative order means anything, and one shared-machine run in three is noisy).

| scene | preset | draw calls | lights | texture MB | sw-GL frame ms | nodes | tick ms (headless) | allocs/frame |
|---|---|---|---|---|---|---|---|---|
| hub idle | High | 90.8 | 19 | 19.7 | 16.3 | 332 | 0.13 | 29 |
| hub idle | Medium | 90.7 | 8 | 19.7 | 15-21 | 332 | - | 29 |
| hub idle | **Low** | **71.3** | **0** | 18.9 | **10.9** | 332 | 0.11 | 29 |
| combat (21 foes) | High | 96.6 | 5-7 | 22.2 | 15.0 | 543-558 | 0.36 | 34 |
| combat | Medium | 96.8 | 6 | 21.9 | 19-21 | 541 | - | 34 |
| combat | **Low** | **76.7** | **0** | 20.9 | 14.6 | 546-557 | 0.34 | 34-37 |

What this says: Low draws a fifth fewer calls, lights nothing (on a GPU every lit sprite is
shaded once per light in view: 19 lights in the hub is the largest 2D cost the game has) and
took a third less software-rasteriser time in the hub. The CPU side is the same for every
preset (hidden layers and emitters are kept, not freed, so switching back is instant; node
counts do not change). Medium differs from High only by the light pool (8 instead of 20) and
half the particles: the same draw calls; it pays off only where many lights are in view.
Budgets: `scripts/perf-budgets.txt` checks that Low lights nothing (`lights_max <= 0`) and that
its tick, nodes and orphans stay within High's budgets.

**The display pipeline itself** (world view + UI at screen resolution, `nodes/display.rs`),
against the previous build (`PERF_LIB=` main's library, same machine, back to back): headless
frame / tick / allocations unchanged after removing a per-frame settings copy (hub 0.30 vs
0.32 ms, 29 vs 29 allocations; combat 0.64 vs 0.62 ms, 34 vs 34); windowed draw calls 91.5 ->
90.8 (hub) and 96.9 -> 96.6 (combat); texture memory +8 MB (the world view's 640x360 target
and the root drawn at the window's size: 1280x720 here, 3.5 MB per million pixels, so ~30 MB at
4K). Drawing the UI at screen resolution makes full-view UI effects four (2x) to nine (3x) times
more pixels: the low-health vignette (a full-view shader) and the zone fade are now hidden
while they show nothing (the combat scene's software-GL frame went from 27.7 to 15.0 ms with
that change, base 13.0).

Quality settings beyond these were not added: lights cast no shadows and there are no post
effects to turn down.

## The air between the lamps

[ATMOSPHERE.md](ATMOSPHERE.md). Release build, two runs (Reduced: one) on a quiet machine; windowed = software GL, where only the
order means anything (`PERF_EXTRA=--atmosphere=off scripts/perf.sh hub-idle w-hub-idle ...`):

| scene | | Off | Reduced | Full |
|---|---|---|---|---|
| hub idle, windowed | frame ms | 20-21 | 24 | 30 |
| hub, 30 players, windowed | frame ms | 30-32 | 37 | 41 |
| combat (22 foes), windowed | frame ms | 23-25 | 27 | 32 |
| hub, 30 players, windowed | game tick ms | 2.0-2.2 | 3.2 | 3.1 |
| hub, 30 players, windowed | draw calls, nodes | 476, 844 | 482, 858 | 486, 862 |
| any, headless | tick, nodes, allocations | as without it | the same | the same |

The first draft, with six passes that each worked out every lamp for every pixel, took twice the frame of Off. What a GPU
makes of the two passes has not been measured; they cover 640x360 pixels at any window size.

## The weather

[WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md). The hub at full atmosphere with each kind at full strength (`scripts/perf.sh weather`), release build,
windowed = software GL; median of four rounds, all scenes by turns, on a machine that was also doing other work. The four runs of one scene lie 3 to 6 ms
apart, more than any two kinds do: what weather costs a frame is lost in that, and not known more exactly.

| | Off / clear | rain | spores | ash | mist | glass | draught |
|---|---|---|---|---|---|---|---|
| frame ms | 24.5 | 24.5 | 25.1 | 24.1 | 23.7 | 24.3 | 24.2 |
| lowest and highest run | 21-27 | 23-26 | 24-26 | 23-26 | 22-27 | 24-28 | 24-28 |
| game tick ms | 1.0 | 0.9 | 1.0 | 0.8 | 0.9 | 0.9 | 0.9 |
| draw calls | 100 | 101 | 101 | 101 | 100 | 101 | 101 |

A fight against 20 respawning foes (Breathing Hall, median of three rounds):

| | clear | rain | mist | draught |
|---|---|---|---|---|
| frame ms (lowest to highest run) | 22.4 (21-24) | 23.2 (23-24) | 22.6 (22-25) | 22.3 (22-23) |
| game tick ms | 1.0 | 1.1 | 1.0 | 1.0 |
| allocations a frame, p50 | 49 | 54 | 49 | 51 |

Without a window (`combat-weather`): 46 allocations a frame, as `combat-solo` (it was 55 while the zone was asked about its foes every frame; the budget
of 50 would show that).

It adds no pass, one node and one draw call. The first draft took 340 to 410 calls with spores and ash, for pixels and shapes came by turns out of two
textures, and 200 KB of new memory a frame; single pixels now come out of the shapes' own sheet, and buffers are kept. The back wall that goes out
softly (`shaders/backwall.gdshader`): 24.5 against 23.4 ms with the plain material, four runs each, within the same scatter. Without a window
there is only the choice of the kind: scene `combat-weather` has budgets.

## The server, keeping worlds

Before and after worlds were kept ([WORLD_STORE.md](WORLD_STORE.md)), release builds on the same quiet
4-core machine, every fight changing the zone so that it is written every second. (From when the server only passed
fights on; what running the zones costs: [HOSTING.md](HOSTING.md#what-it-costs).) "Goods": every player
also hands the server a parcel each second, and waits until it is on the disk.

| | before | kept | `--no-store` | kept, goods |
| --- | --- | --- | --- | --- |
| 30 players in one zone: an event reaches the others, p50 / p99 | 0.7 / 11.7 ms | 0.6 / 11.3 ms | 0.5 / 11.0 ms | 0.5 / 11.8 ms |
| CPU (one core) | 12 % | 11 % | 9 % | 10 % |
| received per player | 22.7 KB/s | 22.7 KB/s | 22.7 KB/s | 22.7 KB/s |
| the server's answer to a parcel, p50 / p99 | | | | 1.6 / 13.1 ms |
| peak memory | 6.1 MiB | 7.6 MiB | 7.2 MiB | 8.4 MiB |
| 400 players in 50 worlds: CPU (two runs) | 58, 56 % | 61, 60 % | | |
| peak memory | 16 MiB | 18 MiB | | |

```sh
cargo build --release -p coop-server --bins --examples
target/release/coop-server --port 7791 --data /tmp/worlds &
target/release/examples/crowd ws://127.0.0.1:7791 30 10 $! goods   # latency, one zone
target/release/examples/soak ws://127.0.0.1:7791 400 8 10 $!       # many worlds
```

All players of a benchmark run in one process and send at the same moments, so its p99 says how long
their burst takes, not what one player on a network sees; compare columns only. Nothing the disk does
happens under the hub's lock: the writer has its own thread.

**The tag on every frame** (`crates/protocol/src/secure.rs`) is 16 bytes. That is half of a lone
position (33 -> 49 bytes) and little of a bundle (7 players: 240 -> 256, 29 players: 988 -> 1004).
Four runs each, before and after, by turns (CPU of single runs scatters by several points):

| | received per player | CPU (one core), mean |
| --- | --- | --- |
| 8 players in one zone | 14.8 -> 16.6 KB/s (110 messages/s) | 3.2 -> 3.2 % |
| 30 players in one zone | 23.2 -> 28.4 KB/s (326 messages/s) | 9.8 -> 11.5 % |
| 100 players in 25 worlds | 70 messages/s, +1.1 KB/s | 21.8 -> 23.8 % |

Bundles save less than one might think: most messages of a crowd are events, 40 to 70 bytes each and one
frame each. Making a tag takes 0.2 us for a position and 0.8 us for 1000 bytes (with the
processor's SHA instructions); a join costs each side about 0.1 ms more.

## Fights, before and after the zones moved to the server

The rules of the foes were moved, not changed ([ARCHITECTURE.md](ARCHITECTURE.md)). Whether fights still play the same was measured with
the same test player (`--pilot`) in builds from before and after, by turns: the simulation as it was a few fixes before it was finished.

| Shift of the mean, before to after | runs a side | shift | a shift would show from about |
| --- | --- | --- | --- |
| 5 bosses alone: boss health taken a minute | 24 each | +0.1 % | 2 % |
| damage to the player a minute | | -0.4 % | 5 % |
| won | 120 in all | 92 -> 93 | 18 |
| 8 mini-bosses alone: time to the win | 24-56 each | +1.4 % | 2 % |
| 7 zones swept alone: kills | 9 each | -5.5 % (chance: p 0.16) | 11 % |
| Story path alone, 30 zones: kills | 5 each | -4 % (chance: p 0.27) | 11 % |
| 6 trials alone: blows taken | 21-51 each | +5 % (95 %: -3 to +14) | 12 % |
| 2 bosses with two players: time to the win | 24 each | **-4.5 %** (p < 0.001) | 3 % |
| damage to the players a minute | | -4.5 % (chance: p 0.38) | 15 % |

- **Two players win about 5 % sooner.** The one whose game used to run the foes fights as before; the guest swung 6-7 % less often
  and now swings as often. What held a guest back wasn't found: that it never knew which foes were awake explains little of it.
- **Trials are not settled.** With the ticks of burns and poison counted as blows, the shift is +9 % (p 0.035), mostly in the plates trial, where a few
  more bombs hit. Rules, warnings and their timing are the same, and in zones with nothing but bomb throwers as many hit as before.
- **Not measured:** more than two players, a real connection, bows, slings and focuses, dark worlds, the Sounding, world events; and
  whether people, not the test player, feel a difference.

`scripts/boss_measure.sh`, `scripts/trial_measure.sh` and `--pilot-sweep`, `--pilot-mini`, `--pilot-story` ([DEVELOPMENT.md](DEVELOPMENT.md)) make such runs.
