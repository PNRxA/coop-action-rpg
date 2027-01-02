# Development

## Prerequisites

- Rust stable, 1.94 or newer (`rust-version` in `Cargo.toml`); `rustup` picks up
  `rust-toolchain.toml`.
- Godot 4.7.x, standard build (not .NET). The extension is built against the 4.7 API (`godot`
  crate 0.5 via [gdext](https://github.com/godot-rust/gdext)) and declares
  `compatibility_minimum = 4.7`.
- Optional: [`just`](https://github.com/casey/just). Set `GODOT` to your Godot binary if it is
  not on `PATH` as `godot`, and `COOP_PORT` to change the server port `just server` uses.

## Build and run

```sh
# 1. Build the extension (Godot loads target/debug/libcoop_client.{so,dll,dylib})
cargo build -p coop-client                 # just client

# 2. First time only: let Godot import the project
godot --headless --path godot --import     # just import

# 3a. Play: title screen -> new character (the first time) or character select -> Solo, or Host /
#     Join a world by code
godot --path godot                         # just play

# 3b. Run a server (defaults 0.0.0.0:7777; env COOP_BIND / COOP_PORT also work)
cargo run -p coop-server -- --port 7777    # just server
```

`just editor` opens the project in the Godot editor; `just solo` goes straight into a solo
session. Release extension: `cargo build -p coop-client --release` (`just client-release`);
`godot/coop_client.gdextension` maps release export templates to `target/release`.

**Keeping `target/` small.** One build of all tests from nothing (`cargo test --workspace`) takes 18 GB. Cargo keeps every incremental state of every kind of build (check, clippy, tests, debug, each for all
crates); after some days of work `target/debug/incremental` holds up to 17 GB. It is only a cache:

- `rm -rf target/debug/incremental` at any time; the next build is a full one of our own crates (2 to 4 minutes);
- `CARGO_INCREMENTAL=0` (what CI does) writes none. A change to the client then rebuilds the whole crate: about 80 s for
  the game and three minutes for its tests, on four cores. Good for a machine short of disk, or for a last run before a push;
- `cargo clean -p coop-client` drops the old test binaries too (`target/debug/deps`, some 800 MB each).

Server flags, Docker and TLS: [HOSTING.md](HOSTING.md).

## Launch flags

Game options go after `--`: `godot --path godot -- --solo`, or `just play --solo`.
Flags that start a session (`--solo`, `--connect=`, `--customise`, the self-tests) skip the
menus and the accessibility step of a fresh install. With no character saved they play a ready-made one, called `Wanderer` or as `--name=` says.
`--name=` alone makes it too and opens the title: an input script then finds the character select
(Enter, Enter, Enter = Play, the character, Solo). With neither, the first Play makes a character
(`nodes/game/creator.rs`), and its name and look are different every time (`--seed=` does not change
that).

### Sessions

| Flag | Effect |
| --- | --- |
| `--solo` | Straight into a solo session. |
| `--connect=ws://host:7777 --world=friends --name=Ada` | Join a world directly; if that fails, the connect screen (a bot waits there too). |
| `--customise` | Open the character creator. |
| `--profile=alt` | Separate saves and settings (`characters_alt/`, `settings_alt.json`). |
| `--zone=glimmer_hall` | Start in a given zone. |
| `--host-online` | Host our world for friends at once ([HOST_ONLINE.md](HOST_ONLINE.md)). Needs a Lilypad server, see [below](#hosting-online-on-one-computer). |
| `--join-code=CODE` | Join a friend's world at once. (`--world=CODE` names the world if the server has many.) |
| `--join-code-file=PATH` | The same with the code in this file, as soon as it is there (two minutes at most). |
| `--host-code-file=PATH` | With `--host-online`: writes the code there, and every new one. The code is never logged, so this is how tests hand it on. |
| `--no-access-step` | A fresh profile goes straight to the title, without the accessibility step ([SETTINGS.md](SETTINGS.md#access)). Give it to every script that starts at the title; `scripts/smoke.sh` does. |

### Bots and self-tests

| Flag | Effect |
| --- | --- |
| `--bot` | Scripted input, for headless tests. |
| `--bot --fight` | Bot seeks and fights enemies, revives allies. |
| `--bot --route=2,1` | Bot walks to exit 2, then exit 1. `--route=` stays put. |
| `--route-planned` | The route bot plans its way with the pilot's navigation (starting movement only) in every zone, not just those with water: jumps, planks, but no moving platforms. |
| `--bot --route= --exit-tour` | Walk through every exit of every zone. |
| `--waypoint-tour=hub,cinder_gate` | Light and fast-travel between waypoints. |
| `--travel-to-ally` | After its route, bot uses the shrine menu to travel to an ally in another zone. |
| `--travel-to-player=N` | After N s, travel to a party member in another zone through the Party window's channel. |
| `--ping-test` / `--trade-test` | Send every ping kind / trade with the nearest player (both bots pass it). |
| `--duel-test=ask,...` `--duel-test=accept,...` `--duel-shots=DIR` | Two bots fight a friendly duel by the presses of a player. `ask` (`with:NAME`: only that one; `wait`: once the file of `--go=` is there; `times:N`), `accept`, `no`, `mute`; the rules asked for: `hits` / `light`, `one` / `three`, `even` / `gear`; `deflect`, `dodge`, `meek` (strikes nobody); `leave:SECS`, `giveup:SECS` into the fight. Screenshots of the card, countdown, fight and end, also of a client that only watches. Logs `[duel] ...` ([DUELS.md](DUELS.md#tests)). |
| `--assist-log` | How long each foe's wind-up was set to be and took on this screen (`[assist] windup`, [GAMEPLAY.md](GAMEPLAY.md#assist-options)). |
| `--world-page[=SECS]` `--world-page=sample` `--world-page-shots=DIR` | Open the World page N seconds after joining (default 1) and log what it says (`[world]`); 60 made-up players instead, also solo; a screenshot of it. |
| `--trade-crash=prepared\|committed` | Exit right after saving that step of a trade: our half in the journal, or the goods we got ([COOP.md](COOP.md#trading)). |
| `--market-sell=ITEM:COUNT:PRICE,...` `--market-buy=N` `--market-collect` `--market-coins=N` `--chest-put=ITEM:COUNT` `--chest-take=N` `--chest-gift=NAME:ITEM:COUNT` `--market-crash=asked\|saved` | Put things (given first) up at the market, buy the N cheapest of others, fetch the coins, with N coins more in the purse; put into and take from the friends' chest, leave a gift; exit right after a request was sent / a delivery was saved ([MARKET.md](MARKET.md#tests)). |
| `--many-items=5000` `--bag-measure` | At the start the bag and the stash hold so many stacks each, of every kind; open, scroll, sort, store, pick up and save with them, log how long each held the game up and quit. Smoke stages `bag-keys`, `bag-pad`. |
| `--stash-do=TAB:ROW:BUTTON` `--stash-stop=before\|account\|character\|both` `--stash-churn=SEED` `--stash-go=FILE` | At the stash: press that button of the first row whose name holds ROW (`0:Crawler Shell:Deposit all`), but go no further than before the two saves, after the account's (made first then), after the character's, after both, and wait there to be killed; press at random without pause; TAB `shelf` is the glint shelf, `--stash-do=owed` the first challenge that is paid; not before FILE exists ([ARCHITECTURE.md](ARCHITECTURE.md#two-files-one-move)). Smoke stages `glint-kill` and `stash-kill`; `STASH_ROUNDS=2000` with `--timeout-mul=6` for a long one. |
| `--interp-log` | Every 5 s, how smoothly each remote player moved on screen (`[interp]`: jumps, stalls, delay), and the longest time nothing was heard of the zone's foes (`[foes]`; one that is suddenly somewhere else is logged at once). |
| `--feel-log` | How a fight feels on this screen: from a warning to its strike, from a blow to what the foe shows of it (`[feel]`; `scripts/feel.sh`). |
| `--overcount=N` | Our own count takes every blow for N times what it does, so foes go down by it that get up again (stage `wrong-downs`). |
| `--block-after=SECS:FOR` | SECS into the session the game's main thread stands still for FOR seconds. |
| `--walk-to=SECS:X` | The fight bot stops fighting after SECS and walks to x = X. |
| `--world-event=vigil@mossgate_walk:60:50` | Test schedule for world events: kind, zone, period, duration ([COOP.md](COOP.md#tests)). |
| `--party-shots=DIR` | Screenshots of the party HUD, pings, Party window, trade window, travel channel. |
| `--perf-log` | Session tick times every 5 s. Online sessions also log `[net] traffic` every 10 s. |
| `--enter-zone-after=40:rootwound` | Bot changes to a zone after N seconds. |
| `--zone-hop-after=12` | Walk out through the zone's first exit after N seconds (once); with `--wait-for-party` counted from when the party is there, as `--pull-levers-after` is. |
| `--pull-levers-after=5` | Pull every lever in the zone after N seconds (once). |
| `--kit-bot` | Bot casts its bar, Hearthmend and charged heavies. |
| `--skill-bot` | Bot buys skill-tree nodes. |
| `--quest-bot` (with `--bot --fight`) | Plays the tutorial quests through dialogue ([QUESTS.md](QUESTS.md#tests)). |
| `--quest-ff` | Fast-forwards the main chain (real travel and dialogue). |
| `--quest-play=candle_ends` | Plays one side quest, from asking its giver for it (the dialogue choices that lead to it) to the end, then quits. |
| `--quest-start=a,b` `--quest-done=a,b` `--quest-flags=a,b` `--quest-give=961:2` `--quest-talk=jory@20` `--quest-at=x,y` `--quest-shots=DIR` | Quest test set-up and screenshots. |
| `--rpg-selftest` | Scripted RPG-layer end-to-end check. |
| `--econ-selftest --zone=hub` | Economy end-to-end check. |
| `--frontend-test --profile=t` | Scripted menu flow test. |
| `--social-test` | Emote, chat and inspect test (with `--connect=`, `--bot`). |
| `--cosmetics-test=coop-a\|coop-b\|codes\|migrate\|crowd=N[,pets]\|compose-check` `--layered-rig` | Cosmetics checks and the crowd benchmark ([COSMETICS.md](COSMETICS.md#tests)). |
| `--prof-test` / `--prof-test=coop [--prof-feast]` / `--prof-test=gather` | Professions check: work every node of the zone, cook / brew / smelt, eat, coat, throw (see [PROFESSIONS.md](PROFESSIONS.md)). |
| `--prof-bot` | The bot plays any professions skill check that's started. |
| `--chart-give=crooked[:zone[:x:y]]` (or `scraps`) `--chart-bot` | A treasure chart of that grade at the start; a bot that goes where the chart in hand leads, digs and takes its share ([CHARTS.md](CHARTS.md#tests)). |
| `--trial-bot` `--trial-open=l,p,k` `--trial-join` `--trial-wait=N` `--trial-bearer` `--trial-leave` `--trial-buy` `--trial-quit` `--trial-board` `--trial-shots=DIR` | Lantern Trials test hooks: open trials at the Trial Gate (`f` = the featured one), join a friend's from the board, play any trial (bell once N players are in, the lantern, plates, tethers), leave, buy from the shop, quit, screenshots ([TRIALS.md](TRIALS.md#tests)). `--zone=trial-l-1-5-0` starts inside a run. |
| `--haul-open[=SEED]` `--haul-join[=SECS]` `--haul-back` `--haul-wait=N` `--haul-leave=SECS` `--haul-leave-can` `--haul-go=SECS` `--haul-idle` `--haul-quit` `--haul-shots=DIR`; for the zone `--haul-stop=N` `--haul-hurry=X` | The Dead Mile with `--pilot`: opens a road, goes after a friend or back to the journey it left, goes away in the middle, pictures of every place; begins at a later stop, runs faster ([LAMP_CART.md](LAMP_CART.md#tests); all flags in `game/haul_bot.rs`). |
| `--giant-bot[=0..1]` `--giant-go` `--giant-call` `--giant-wait=N` `--giant-level=N` `--giant-in=SECS` `--giant-hold=X` `--giant-every=SECS` `--giant-shots=DIR` ... | Old Fathom: a bot that fights it, how soon it comes and how weak it is, pictures of every part ([OLD_FATHOM.md](OLD_FATHOM.md#tests); all flags in `game/giant_bot.rs`). |
| `--lodge-give=key:n,...` `--lodge-home` `--lodge-decorate=sparse\|themed\|full` `--lodge-quit` `--lodge-check` `--lodge-door=open\|party\|closed` `--lodge-wait=N` `--lodge-edits=N` `--lodge-leave-after=SECS` `--lodge-hostile` `--lodge-visit[=Name]` `--lodge-sign=TEXT` `--lodge-admire` `--lodge-shots=DIR` | Lodgings test hooks: pieces into storage, go home, decorate a plan, check the saved room, door setting, live edits once N are in, walk out, hostile layouts, knock on a door, sign, admire, screenshots ([LODGINGS.md](LODGINGS.md#tests)). |
| `--slow-start=MS` | The first tick of a session comes that much later (a slow machine: everybody's answers are waiting already). |
| `--test-panic=SECS,SECS[,SECS]` | A message that comes after that long panics (skipped, the game goes on), then the tick itself (the session ends, saved). A third: photo mode, once it is open. |
| `--slow-zone=MS` | The first position after entering a zone is said that much later (a slow machine). |
| `--music-bot=lute` `--music-give` `--music-beat=N` `--music-log` ... | Instruments test hooks: a bot that plays by real key events, everything owned, timing logs ([INSTRUMENTS.md](INSTRUMENTS.md#tests)). |
| `--dev-hostile` | Developer tools test hook: on entering a zone with others in it, sends them console lines no honest client sends (smoke stage `dev-coop`, [DEVTOOLS.md](DEVTOOLS.md)). |
| `--challenge-day=N` | The day (UTC day number) challenges use instead of the clock's; it stays that day. |
| `--challenge-turn=SECS` | That day (or today) ends SECS after the session began and the next one starts. |
| `--challenge-set=kind/shellgrub:3,air:20,craft/hearthcraft:2` | The first dailies of the day the session starts on, instead of the picked ones: up to three goals as the log names them, `:N` for how many (`style/thornblade`, `unhurt`, `ability`, `visit`, `reach/<zone>`, `gather/<skill>`, `trials`, `trial/<key>`, `fathoms`, `events`, `bounties`, `tunes`, `elites`, `band/<biome>`, `boss/<kind>`). A restart with the same ones goes on with them. |
| `--challenge-glints=N` | The account's purse holds N glints at session start. |
| `--sounding-seed=2963:1` | The Sounding dive's week and run instead of the clock's (reproducible rooms). |
| `--sounding-bot=6` | Start a Sounding dive at the well and go deeper whenever a fathom is clear (landings: vote the first offer) until that fathom ([ENDGAME.md](ENDGAME.md)); steps next to the nearest standing foe every 4 s. |
| `--pilot[=competent\|good\|novice]` `--pilot-level=N` `--pilot-gear=forged` `--pilot-seed=N` `--pilot-solo-minded` `--pilot-wait=N` `--pilot-limit=SECS` `--pilot-quit` `--pilot-sweep=SECS` `--pilot-while=FILE` `--pilot-debug` | The human-like player bot (`logic/pilot`): plays through real key events (input map), normal damage and vulnerability, no teleports; plans jumps with the real movement controller, reacts late, misjudges range, dodges some telegraphs, drinks potions, casts its bar, revives friends. `--pilot-level`: the typical character of that Combat level; `--pilot-gear=forged`: in a full set of that level's best forged tier instead of typical gear; `--pilot-gear=mixed`: typical gear with an affix of its own on each piece (without it all four have the same one, which goes by the level: 4 x Attack at 30, 62, 70 and 76, 4 x Move Speed at 42, 50, 58, 66, 68 and 74); in a trial it plays the trial (with or without teamwork); `--pilot-sweep`: hunt the zone's foes for SECS (or until its boss falls), then report and quit; `--pilot-while=FILE`: it has the keys only while that file is there (an input script walks and hands over for a fight; with a sweep it then hunts, and the game goes on when nothing is left). With `--weapon=bow\|arbalest\|sling` it is the typical character who plays that weapon and fights from a distance (`logic/pilot/archer.rs`); `--pilot-afar`: from as far off as its shots carry; `--pilot-perch=X,Y`: it fights a boss from that one standing place. Logs `[pilot] ...` ([TRIALS.md](TRIALS.md#measured)). |
| `--pilot-mini[=SECS]` | With `--pilot`: goes to the zone's mini-boss, wakes it with a blow and fights it until it falls or SECS (300) are over, then quits. It answers the marks every player sees on the ground (`logic/pilot/mini.rs`) and knows nothing else about any of them; after a fall it walks back from the shrine, and when it is stuck on the way for 40 s it uses the pause menu's *I'm stuck*. `--pilot-mini-near`: set down beside it each time instead, to measure only the fight. Logs `[mini] engaged\|reset\|beaten key= secs= falls=`. |
| `--pilot-story[=SECS]` `--pilot-until=<quest>` `--story-side=a,b` `--story-gift=bow` `--story-shots=DIR` | The pilot plays the main quests like a new player: reads dialogue, follows the tracker on foot, fights, rests, looks into the menu; logs `[story]`, `[notice]` and `[story-ui]` (layout findings). It is helped on where it can't climb (`helped on to`). `--story-gift=` takes that kind (`bow`, `hammer`...) off Wick's rack, else it declines; `--weapon=` starts with one ([FIRST_HOUR.md](FIRST_HOUR.md)). |
| `--seed=N` | The same dice (loot, crits, drops, elites) in every session, instead of the clock's. |
| `--elite-seed=N` | Which foes roll elite: the number this session draws a zone's elite seed from ([ARCHITECTURE.md](ARCHITECTURE.md)), over `--seed`; online the server's seed of the zone decides, except for `0`. `0` = the fixed roll (the same in every session, rests included), which `scripts/smoke.sh` and `scripts/perf.sh` give every launch without the flag; anything but a number = the clock's. `SMOKE_ELITE_SEED=clock` lets the smoke stages vary. A zone's rare foe is rolled from the same number. `0` = the fixed roll (the same in every session, rests included), which `scripts/smoke.sh` and `scripts/perf.sh` give every launch without the flag; anything but a number = the clock's. `SMOKE_ELITE_SEED=clock` lets the smoke stages vary. |
| `--shop-day=N` | The shop and the bounty board show the stock and notices of this day (days since 1970). |
| `--notice-log` | Log every message on screen with its game time (`[notice] 40.8 tip \| ...`). |
| `--monkey=SECS` `--monkey-seed=N` | Soak test: random keys, menus, dialogue and stations through the real input map for SECS of game time, then save and quit; logs `[monkey] BAD ...` for a stuck player or a bad number (`logic/monkey.rs`). |
| `--stay` `--beside=Alpha` | The player never leaves the zone, by no doorway and no fall; is always next to Alpha while they share it. For stages that need two bots together. |
| `--go=FILE` | The console's `waitfor go` waits until this file is there: a stage tells a client's script when to go on. |
| `--wait-for-party=N` | The bot stands still, and stays in a talk it began, until N players share its zone (boss co-op stages). |
| `--soak-hop=SECS` | With `--monkey`: every SECS travel to the next zone of a fixed tour, every other time in a new outfit (`scripts/soak.sh`). |
| `--perf-harness=NAME` `--perf-warmup=N` `--perf-frames=N` `--perf-out=FILE` `--perf-quit` | Perf harness: per-system timing on, after N warm-up frames record N frames, print `[perf-summary] {json}` ([PERFORMANCE.md](PERFORMANCE.md)). |
| `--perf-overlay` (or F3 in game) `--perf-soak=SECS` `--perf-shot=FILE` | The debug overlay; `[perf-soak]` memory / node lines every SECS; a screenshot when the harness finishes. |

### Hosting online on one computer

Builds made at home know no Lilypad server, and tests must never ask a real one. Start one here:

```sh
cargo build -p coop-client && cargo build -p coop-client --example lily_server
rm -f /tmp/lily/address /tmp/lily/code                             # those of the last time lead nowhere
target/debug/examples/lily_server /tmp/lily &                      # writes its address to /tmp/lily/address
until [ -s /tmp/lily/address ]; do sleep 0.2; done
export LILYPAD_SERVER=$(cat /tmp/lily/address)
godot --path godot -- --profile=ada --name=Ada --host-online --host-code-file=/tmp/lily/code &
godot --path godot -- --profile=bryn --name=Bryn --join-code-file=/tmp/lily/code
```

In play the console command `online` ([DEVTOOLS.md](DEVTOOLS.md)) says how it stands. `crates/client/tests/online.rs` has the Rust
tests: our server, real tunnels and the game's client over such a server in the test's process. Don't reload the extension
in the editor while hosting: Lilypad keeps it loaded until the process ends.

### Test hooks

| Flag | Effect |
| --- | --- |
| `--hit-mul=6` | Multiply your damage. |
| `--wear=1701,1727` | Wear these items (ids) from the start, `:N` for their item level (named gear: 1701-1732). |
| `--named-luck` | Every source of named gear brings a piece at the next try. |
| `--dusk=2` | The solo world is this dark (0-3, [DUSK.md](DUSK.md)). |
| `--dusk-ask=2@5` | After 5 seconds asks for the world to be this dark, as the page does, story or not. |
| `--weapon=bow` | Wield the simplest weapon of a class (`bow`, `arbalest`, `sling`, `wisplamp`, `spindle`, `censer`, `hammer`...) or an item id, `:N` for its item level. |
| `--companion=wickling:Pip:2:bow:7` | This companion is met and out from the start: id, then name, colour (0-3 or its name), accessory and bond level, each of which may be left out or empty (it stays as it was). A colour or accessory it isn't close enough for brings the bond it takes ([COMPANIONS.md](COMPANIONS.md)). |
| `--shot-storm=96` | Keep about that many shots of all three ranged families in the air (perf scene `ranged-storm`). |
| `--invulnerable` | Take no damage. |
| `--max-hp=6` | Cap max HP. |
| `--down-after=14` | Drop to 0 HP once (co-op): after N seconds the fight bot walks to an ally and drops once the two stand on the same floor a few steps apart, 10 s later at the latest. |
| `--hurt-self=6` | Drop to 40% HP N seconds in (tests heals, Hearthmend). |
| `--enemies=stonehorn` | Every spawner spawns that kind. |
| `--all-elite` | Every enemy is an elite. |
| `--foe-physics[=zone,zone]` | Our own foe bodies (`crates/sim/src/body.rs`, `crates/sim/src/terrain.rs`) beside the engine's in every zone (or those with this in their id): single steps from the same state, and every foe chasing the same scripted player for 40 s on both sides. Logs `[physics]` lines, ends with `[physics] ok` or `[physics] FAILED n` and quits (smoke stage `foe-physics`). |
| `--mini=tollbar` | That mini-boss sleeps near the start of every zone one enters (not the hub); the fight bot goes for it (it leaves sleeping ones alone otherwise). Every client of a test needs the flag. |
| `--rare=cutpurse` | The first roll of every zone puts that rare foe in; the rolls after a rest are real ones. `--rare=off`: none at all, `--rare=any`: only real rolls. `--bot` games have none without the flag, and the smoke stages turn them off. |
| `--respawn=12` | Regular enemies respawn after N seconds (without it: only when someone rests). |
| `--rest-after=30` | Rest (the world's fallen enemies return) after N seconds. |
| `--learn-all` | Every ability and both movement unlocks. |
| `--bar=cinder_bolt,rootquake,spore_veil` | Set the ability bar. |
| `--relics=venom_gland` | Wear these relics. |
| `--kindle-full` | The kindle meter never empties. |
| `--skill-xp=stride:470` | Grant skill XP at session start (`id:xp,id:xp`). |
| `--skill-auto` | Spend every tree's points in default order at session start. |

### Screenshots (need a display, e.g. under `xvfb-run`)

| Flag | Effect |
| --- | --- |
| `--shots=/tmp/shots` | PNGs from the self-tests or the fight bot. |
| `--shot-every=1` | Seconds between fight-bot screenshots (default 0.45). |
| `--world-shots=/tmp/w` | PNG of every zone and the world map, then quit (`just world-shots DIR`). |
| `--world-shots-detail` | Also capture 1:1 tiles of every zone. |
| `--world-shots-zones=a,b` | Only these zones. |
| `--contrast-shots=/tmp/c` `--contrast-zones=a,b` | Everything one has to see (foes, shots, marks, spikes, chests, ways out...) in every zone or in these, with the air between the lamps and without, then quit; for `scripts/contrast_check.py` ([below](#does-the-air-hide-anything)). |
| `--menu-shot=/tmp/m` | PNG of the Kit tab (use with `--learn-all`). |
| `--skills-shot=/tmp/s` | PNGs of the skills list, trees, level-up toast and HUD. |
| `--prof-shots=/tmp/p` | With `--prof-test`: PNGs of the skill checks, station screens and the focus hit. |
| `--ui-tour[=DIR]` | Every screen reachable solo, each run through the layout check, PNGs into DIR; quits with `[ui-tour] total N issue(s)`. `--ui-tour-pad`: gamepad prompts; `--ui-tour-scale=N`: capture the whole window ([UI.md](UI.md#checking-a-layout)). |
| `--ui-check` | With any shot flag: the layout check on each capture. |
| `--ui-tour-ui=125\|150` `--ui-tour-large-text` `--ui-tour-contrast` | With `--ui-tour`: the tour at that UI scale, with larger text, with high contrast ([SETTINGS.md](SETTINGS.md)). |
| `--ui-tour-only=a,b` | With `--ui-tour`: only these screens (names as in `game/ui_tour.rs`, e.g. `map_world_full`), plus the steps they need. |
| `--photo-dir=DIR` | Photo mode saves its pictures there instead of the system's pictures folder ([WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md#photo-mode)). |
| `--graphics=low\|medium\|high` | A graphics preset for this run, not saved (perf scenes). |
| `--atmosphere=off\|reduced\|full` | The atmosphere for this run, not saved, over the preset's. None without lighting (`--graphics=low`), at most `reduced` with the calm picture. |
| `--weather=KIND[:STRENGTH]` `--weather-slot=SECONDS` `--weather-picture=...` | That weather for this run (`rain`, `mist:0.5`, `clear`...), also with `--contrast-shots`; shorter weathers; `--weather-picture=KIND[:STRENGTH]`: as photo mode chooses it, whatever the settings ([WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md)). |

Example ability bot, as the smoke test runs it:

```sh
godot --path godot -- --solo --bot --fight --kit-bot --learn-all --kindle-full \
  --bar=cinder_bolt,rootquake,spore_veil --relics=venom_gland --zone=rootwound
```

## Tests

```sh
just check     # cargo fmt --all --check; cargo clippy --workspace --all-targets -- -D warnings;
               # cargo test --workspace (includes a real server + WebSocket clients test)
just levels    # cargo run -p coop-client --bin validate-levels: zone files + exit graph
just smoke     # GODOT=/path/to/godot ./scripts/smoke.sh
```

The dedicated server that can be joined by a code ([HOSTING.md](HOSTING.md#5-friends-join-by-a-code)) is the
cargo feature `lilypad` of `coop-server` (`crates/server/src/by_code.rs`). It is off by default; of the above only
`smoke.sh` builds it. `cargo test -p coop-server --features lilypad-tests` does, and runs `tests/by_code.rs`: the
binary with a real Lilypad server on 127.0.0.1. (`lilypad-tests` adds only that server; a dev-dependency can't
be optional.) Afterwards `target/debug/coop-server` is the one with the feature, until the next `cargo build`.

`scripts/smoke.sh` is a runner of named, independent end-to-end stages (headless Godot
clients, against a real server where a stage needs one):

```sh
scripts/smoke.sh --list                 # every stage, its group(s), timeout and what it covers
scripts/smoke.sh core                   # the per-push subset (~2 min on 4 cores)
scripts/smoke.sh nightly                # the soak stages (monkey solo + four clients)
scripts/smoke.sh perf                   # release perf budgets (not in full; run it alone)
scripts/smoke.sh                        # everything ("full")
scripts/smoke.sh boss-coop exits -j2    # chosen stages, two at a time
scripts/smoke.sh --exported=dist/.../coop-action-rpg.x86_64 export   # a packaged build
```

Each stage runs in its own process group with its own user-data directory (`XDG_*`), log
directory and server/port, so stages run in parallel (`-j`, default 3) and never share
state with each other or with other runs on the machine; cleanup only signals the script's
own process groups. A stage that overruns its timeout is stopped; a failing stage prints the
reason and the tail of its logs. `--shard=I/N` splits a suite over runners (CI nightly);
`SMOKE_LOGS=dir` keeps logs in a chosen place.

Stages about hosting online start an online server of their own (`examples/lily_server.rs`, on 127.0.0.1) and give its address to
their clients; every other stage has `LILYPAD_SERVER=off`. With `--no-build` build it first: `cargo build -p coop-client --example lily_server`; the stage
`code-many-worlds` needs the server with its feature: `cargo build -p coop-client -p coop-server --features coop-server/lilypad`.

Pacing: single-client stages run with Godot's `--fixed-fps 60` (every frame is exactly 1/60 s
of game time, as fast as the CPU allows), so frame budgets mean the same game time on an idle
or a busy machine. Stages with a server stay real time and wait on log events, not fixed
sleeps.

Play-testing with real input: `--input-script=<file>` (`logic/input_script.rs`) feeds key,
gamepad-button, axis, mouse (move, click, click a control by its text, wheel) and text events
through Godot's input pipeline and can take screenshots,
log the focused control or the game's state (`state`: player, HP, swings, foes and moving things in view, open screen and developer
tool), wait until something is on screen (`waitfor TEXT`: better than a fixed wait where a network or another
player is waited for) or until a file is there (`waitfile PATH`: the test outside says when to go on), switch window modes and log window sizes. `scripts/input/*.txt` are
the scripts the smoke stages use; run one windowed under `xvfb-run -a godot
--rendering-driver opengl3 --path godot -- --input-script=... --input-shots=/tmp/shots`.
With `--input-follow` the game stays open after the last step and plays every line added to the file, so one can play by
looking: `echo 'key D 1' >> steps`, then `shot`, or `words` (every text on screen, in the log), then the next step.

Ranged weapons against melee: `scripts/ranged_measure.sh` plays zones, bosses and trials with
the pilot and every weapon (`PLACES`, `WEAPONS`, `RUNS`; a TSV line per run),
`scripts/ranged_report.py table runs.tsv` makes tables of it. `EXTRA=--pilot-afar` makes the
pilot keep as far off as its shots carry. How to retune from it: [RANGED.md](RANGED.md#measuring-again).

Focuses: the smoke stages `magic-wisplamp`, `magic-spindle`, `magic-censer`, `magic-gate` and `magic-coop`
([MAGIC.md](MAGIC.md#code-and-tests)); `--bot --fight --weapon=censer` watches the bot cast.

Trial measurements: `scripts/trial_measure.sh` runs the trials with the pilot (solo with
`--fixed-fps`, parties against their own relay) and writes one line per run;
`scripts/trial_report.py runs.tsv` makes the tables in [TRIALS.md](TRIALS.md#measured).

(Known: at the second lock of Borrowed Light two pilots may not get on. One that falls into the pit tries the dust four tiles over the
plank instead of the floor two tiles beside it. People climb out at once.)

Boss measurements: `scripts/boss_measure.sh` does the same for the boss fights (attempts to the
win, length of the winning fight; typical gear with an affix of its own on each piece unless told otherwise, `GEAR=alike` for the same on all four as in the older tables, `GEAR=forged` for forged sets (`GEAR=best`: Epic and +10; `WEAR=ids`: named gear in their place), `SETTINGS=<file>` for a player with those settings), `scripts/boss_report.py --table
runs.tsv` makes the tables in [GAMEPLAY.md](GAMEPLAY.md#bosses-measured). Alone, the same seed plays out the same blow for blow, so a change of one
number can be compared run by run, and as many runs as there are cores don't change each other. Six seeds show a boss that misses its mark by far, sixteen give the
median to half a minute; the tries a win stay rough (a boss lost half of the time: give or take a half). Put the gear beside every table. A roster to try out needs no build for
solo runs: copy `godot/` and `scripts/` somewhere with a link to `target/` beside them and change `godot/data/enemies.json` there (a server has the roster built in).

`scripts/mini_measure.sh`, `ranged_measure.sh` and `trial_measure.sh` take the same `GEAR` (default `mixed`); what in [MINIBOSSES.md](MINIBOSSES.md), [RANGED.md](RANGED.md),
[MAGIC.md](MAGIC.md) and [TRIALS.md](TRIALS.md) is still from gear with the same affix on all four pieces says so (`GEAR=alike`).

**What fast runs can't measure**: whatever goes by the wall clock (platforms, gusts, tides, turning hollows, the quarterjacks' beat, Half-Past). It all but stands still in a run with `--fixed-fps`, which plays some
twenty-five times as fast, and no two such runs are quite the same. The scripts play Sluicejaw, Half-Past and Borrowed Light in real time; for a zone with such things use
`REALTIME=1 scripts/ranged_measure.sh`. In real time a run takes a tenth of a core: leave the machine half idle, or the foes' clock runs away from the game's.

Deeds log `[deed] ...`: `session` (nothing new) or `done <id>/<step> coins=N begun=false` for what the save showed when the
session began, `count <id> N`, `done ... begun=true`, `told` (the feed's lines), `friend`, `tracker`. Smoke stages: `deeds*`.

### Does the air hide anything?

Players, foes, shots, wind-up signs, loot, spikes, vents, chests, levers and ways out must be as easy to see with
the mist and shade between the lamps as without. To measure it over all zones, arenas and trial rooms:

```sh
just contrast /tmp/contrast                              # or, with only some zones:
xvfb-run -a -s "-screen 0 1280x720x24" godot --rendering-driver opengl3 --path godot --resolution 640x360 --fixed-fps 60 \
  -- --solo --invulnerable --rare=off --elite-seed=0 --contrast-shots=/tmp/contrast --contrast-zones=hub,rootwound
python3 scripts/contrast_check.py /tmp/contrast --csv=/tmp/contrast.csv --worst=40 --zones
```

The game stands still in every zone, puts a few shots, marks, wind-up signs and loot there and takes six pictures of
every view: air full, reduced and off, with those things and without (`nodes/game/contrast.rs`). The script compares each
thing with what is behind and around it, as ordinary and as colour-blind eyes see it, and fails if one lost more than its
docstring allows. Its table also says why: the thing itself changed (`self`), what is behind it did (`behind`), or something
in front hides it (`covered`). All zones take about two minutes.

In the six arenas the boss is woken after that and its fight pictured in its first and its last phase, once something flies
and something is marked (at the latest after half a minute of play): the boss, whom it called, the player, its shots and
marks, in the light of the fight. They have a table of their own (`fight`).

A foe that hides (Driplurk, Wicklure, Slagworm, Mosswink) must not be given away: a view with one gets a seventh picture with
full air, for which it was taken out of the zone. Its surroundings must be the same, and so must be what the air is told of
bodies. The Mosswink stands in no zone by itself; one is put into the first of the ruins.

`difference` in the output is how far the look is from the one without air, in Lab and by region.

`data/atmosphere.json` and the shaders are read from the project, so numbers can be tried without building. Vents and water
stand as the clock has them, so what is on the edge may pass once and fail once. The mist is seen at one moment of its
drift, the shapes in front where they come to rest. Not looked at: gusts, updrafts, tides, hollows, a trial's lamp and plates. What stands behind a
secret wall is listed as not seen. Smoke stage: `contrast` (a zone of each region and an arena; three zones in mist).

The weather is left out unless `--weather=` asks for one. `scripts/contrast_weather.sh` goes through every zone with every kind
`data/weather.json` can give it, at full strength, two runs at a time (`KINDS="mist ash"`: only these).

Challenges log `[challenge] ...`: `session` (day, glints, what is owed), `rolled`, `still open`
(yesterday's or last week's), `step`, `run over`, `done`, `paid`, `refused` (the slot was paid to
another character), `held` (the account can't be written), `bought`, `not bought`. Slots read
`daily <day>/<index>` or `weekly <week>/<index>`. Smoke stages: `challenges-*`.
Mini-boss measurements: `scripts/mini_measure.sh` sends the pilot to the named mini-bosses
([MINIBOSSES.md](MINIBOSSES.md)): `MINIS=tollbar,clapper RUNS=3 WEAPON=bow`, `PLAYERS=2` for a party
over its own relay, `GEAR=forged`, `NEAR=1` to skip the walk there, `JOBS=2` runs at a time; levels are the zones', 50 at most.
`scripts/mini_report.py --table runs.tsv` makes a table of the runs, `--places` lists who lives where,
`--hurts LOG...` what hurt the pilot.

A test client that joins with a key uses `coop_protocol::secure::Joining` and tags its frames (see
`crates/server/examples/soak.rs`); one without a key needs neither.

Unit tests are built with `opt-level = 1` (`[profile.test]` in `Cargo.toml`, all checks on): they walk every zone with the real
movement controller and play out thousands of fights, which took 7 minutes unoptimised and takes 80 s now on four
cores (building them: 3 to 4 minutes from nothing). A new test that needs what every zone or every character level gives takes it from
what is shared (`reach::tests::world`, `balance_sim::boss_shares`, `balance_model::once`) and does not work it out again.
To see which are slow: `RUSTC_BOOTSTRAP=1 cargo test -p coop-client --lib -- -Zunstable-options --report-time`.

Save compatibility: `cargo test -p coop-client --test save_compat` loads the golden saves of
seven older builds, release 0.1.0 among them (`crates/client/tests/fixtures/saves/`, how they were made in its README).

Wind-ups: every client logs `[pose] e=<id> k=<kind> now|late <attack>: row <row> <clip>`
once per wind-up (`now`: from its own simulation, `late`: from the server, shown a little in the past); the `boss*` and `kind-*` stages fail if one rests in an idle or walk row.

Other checks: `cargo test -p coop-client --lib reach` walks every zone with the real movement
controller (no double jump, no wall jump) and fails if an exit, chest, shrine, waypoint, lever,
station, resource node or NPC can't be reached; `quest_objectives_npcs_and_node_tiers_are_reachable`
also checks every quest objective's place, every NPC placement and that each gathering skill
has a reachable node of every tier (`REACH_ZONE=<id> cargo test -p coop-client --lib
dbg_map -- --ignored --nocapture` prints a zone with its reachable spots). `--lib rest_walk --
--nocapture` prints how far it is between rest points along the main quests, and fails when a
stretch gets too long ([LEVELS.md](LEVELS.md#rest-points)).
`--lib mini_places` checks where the mini-bosses live: off every way, with room to fight, reached and
left with starting movement ([LEVELS.md](LEVELS.md#mini-bosses-places)).
`--lib way_out` checks that a new character gets out of every place anyone can get into
([LEVELS.md](LEVELS.md#ways-out)).
`cargo run --release -p coop-server --example soak -- ws://127.0.0.1:<port> 100 4 30 <pid>`
runs 100 fake clients against a server and reports its CPU and peak memory;
`cargo run --release -p coop-server --example crowd -- ws://127.0.0.1:<port> 30 20 <pid>` puts
N fake players into one zone and reports bandwidth per client ([COOP.md](COOP.md#scale)).

`cargo test -p coop-client balance_sim -- --nocapture` plays out income per zone (levels 1-58),
time to kill with typical skill trees (ordinary, elite, boss), the skill progression pace and
the idle caps (the typical character's gear is rolled piece by piece, and every figure is the median over 201 rolls), and fails if a number leaves the bounds in the `sim` block of
`crates/client/data/balance.json` ([SKILLS.md](SKILLS.md#balance)).

## CI and downloadable builds

- `.github/workflows/ci.yml` (pushes to `main` and pull requests, docs-only changes skipped):
  licences of all crates ([below](#licences-of-others)), fmt, clippy and tests (then the server's feature `lilypad`), and in parallel the `core` smoke stages; nightly and on manual runs the
  full smoke suite in two shards. The Godot binary and import cache are cached.
- `.github/workflows/build.yml` (every push to `main`, manual runs and `v*` tags): builds the
  release extension and `coop-server` natively on Linux and Windows, and on tags and manual runs
  also on macOS (a universal library; left out of pushes because its runners are scarce), exports
  every platform from Linux, smoke-tests the exported Linux build (smoke stage `export`), and
  uploads `coop-action-rpg-<platform>.zip` and `coop-server-<platform>.zip` as artifacts. Tags and
  manual runs also run the tests (`ci.yml`, as on a push) and check the zips. Platforms:
  `linux-x86_64`, `windows-x86_64`, `macos-universal`. Nothing is signed. The least macOS is 11.0 for both
  processors: `MACOSX_DEPLOYMENT_TARGET` there and `min_macos_version_*` in the export preset.

**The online server's address** (hosting from inside the game, [HOST_ONLINE.md](HOST_ONLINE.md#the-address-of-the-lilypad-server))
is compiled into the packaged game from `LILYPAD_SERVER`. `build.yml` takes the repository variable of that name (*Settings*,
*Secrets and variables*, *Actions*, *Variables*), else the address written there: the only place in the
repository where it may stand (`scripts/test_release.py` checks that). It has to be `HOST:PORT/KEY`, or the build fails; only
the step that compiles the game's library gets it, the server's does not. Changed, it reaches players with the next
release. A build made at home has no address unless you set the variable for `cargo build`.
`scripts/smoke.sh` sets `LILYPAD_SERVER=off` for every stage, so no test asks a real server, not even with a packaged build.

## Releasing

The version is `version` under `[workspace.package]` in `Cargo.toml`. The title screen, the server
(`--version` and its first log line) and the tag `vX.Y.Z` take it from there; the `.app` and the
`.exe` get theirs from `config/version` in `godot/project.godot` (the version fields in
`export_presets.cfg` stay empty). Every Build run fails if they disagree.

1. Raise the version, on `main`: `scripts/release.py set 0.2.0` changes `Cargo.toml`, `Cargo.lock`
   and `project.godot`, and what [CHANGELOG.md](../CHANGELOG.md) has under *Unreleased* becomes the section
   of that version; read it over, commit and push them. Only plain `X.Y.Z` works.
2. GitHub, *Actions*, *Build*, *Run workflow*: branch `main`, tick *Publish this version as a
   release*, *Run workflow*. Without the tick it is a trial: everything but the release.
3. The release appears on the Releases page as soon as the tests and the Windows and Linux builds
   have passed, with their four zips and `SHA256SUMS`. The two macOS zips are added later in the same run, and the
   release's text then says so. A green run means that everything is there.

The section of the version stands at the top of the release's text (`scripts/release.py changes` prints it),
unless you fill in the *What's new* field beside the tick: that text (Markdown) then stands there instead, and
`CHANGELOG.md` stays as it is. The field has one line; write `\n` where a new one starts. For longer notes, from a file:
`gh workflow run build.yml --ref main -f publish=true -F notes=@notes.md`. A trial run shows the finished text in its
*check packages* job. So
whatever players notice gets a line under *Unreleased* in the commit that makes it.

It refuses at once if the run is not on `main`, if neither `CHANGELOG.md` nor that field says what is new, or if the tag or the release exists already, and
publishes nothing unless every test and the Windows and Linux builds succeeded.

- **Only macOS failed**: the release is out and stays as it is, the run is red. *Re-run failed jobs*
  tries macOS alone. It may also come after a newer release: the files go to their own version, and
  "latest" stays where it is. A published zip is never replaced, only missing ones are added.
- **Another job failed or never got a runner**: *Re-run failed jobs* on the run's page goes on from there
  (within 14 days, while the finished zips are kept). GitHub offers it once the run has ended: if
  macOS is still waiting, *Cancel workflow* first; the cancelled jobs are run again too. A real bug needs a fix on `main` and a new run.
- **"Resource not accessible by integration"** in the last job: GitHub does not let a workflow tag a
  commit that changes `.github/workflows/` once `main` has moved past it. Start a new run on the
  newer `main`, or push the tag by hand.
- **By hand**: pushing a tag `vX.Y.Z`, or creating a release with a new one on GitHub, runs the same
  tests and builds and then attaches the zips, macOS last. The tag has to match the version, and `CHANGELOG.md`
  needs its section (a release that has a text already keeps it).
- A change of `PROTOCOL_VERSION` means that all players and the server update together; the
  release notes say which protocol a release speaks (`scripts/release.py`, `notes`).

macOS is built on `macos-15-intel`, with the Apple Silicon half cross-compiled: `macos-latest`
(arm64) often had no runner to give. Nothing else waits for it. GitHub ends that image in autumn 2027.

## Packaging locally

`godot/export_presets.cfg` has Linux, Windows and macOS (universal) presets. With Godot 4.7.2
export templates installed (editor: *Editor -> Manage Export Templates*):

```sh
just package linux-x86_64
# or by hand:
cargo build --release -p coop-client -p coop-server
GODOT=/path/to/godot scripts/export.sh linux-x86_64   # -> dist/coop-action-rpg-linux-x86_64.zip
```

Exporting copies the extension library for the target platform from `target/release`, so build
that platform's library first (Windows: `coop_client.dll`; macOS: a universal
`libcoop_client.dylib` made with `lipo`). Data files read at runtime (`*.json`,
`levels/*.zone`) are in the presets' include filter. Logs go to `dist/logs/`. The text files
shipped next to the game are `scripts/dist-readme.txt` and `THIRD_PARTY.txt`.

The server's Docker image: `just docker`, or `docker compose up -d` ([HOSTING.md](HOSTING.md)).

## Licences of others

Every package has a `THIRD_PARTY.txt` with the licence texts of what is in it: all Rust crates of that platform, Rust's
standard library and, for the game, Godot with its fonts and libraries (in the `.app` too, under `Contents/Resources`).
`scripts/third_party.py` makes it from `cargo metadata`, the crates' own files, the Rust toolchain and the Godot program;
`export.sh` and `build.yml` run it. Our art and sound need no notice.

`python3 scripts/third_party.py check` looks at all packages and platforms without making anything. CI runs it on every push, so
a new crate can fail there:

- *"is not allowed"*: read the licence. If its terms let us ship it and the text is all it wants, add it to `ALLOWED`; else don't use the crate.
- *"has no file with that licence's text"*: the crate was published without it. Take the file from its repository into
  `scripts/licences/` and name it in `FROM_REPOSITORY`. (Apache-2.0 and MPL-2.0 are the same for everybody and there already.)

## Art and audio

- `tools/artgen/`: procedural pixel art for every sprite, tile and UI element, plus the app
  icon ([its README](../tools/artgen/README.md)). Style rules: [ART_STYLE.md](ART_STYLE.md); what
  the art pass has done and what is left: [ART_PASS.md](ART_PASS.md). `python3
  tools/artgen/verify.py --reproduce` checks the sheets and that a full generate gives the
  committed files byte for byte (CI runs it; Pillow and numpy are pinned in `requirements.txt`).
- `tools/audiogen/`: regenerates sound effects and music from prompts
  ([its README](../tools/audiogen/README.md)).
- The asset specification is [ASSETS.md](ASSETS.md).
