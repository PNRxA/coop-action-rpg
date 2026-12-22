# Developer tools

## Debug view

`view <layer>` draws a layer over the world, `view all off` clears it, `view` lists what is on.
Layers combine. The nodes that draw them exist only while a layer is on
(`nodes/game/dev/debug_view.rs`; what they show is worked out in `logic/dev/debugview.rs`).

| Layer | Shows |
| --- | --- |
| `hitboxes` | your swing (white), what hurts on touch (red), projectiles (orange, hollow while they wait; green once turned around) |
| `hurtboxes` | you (green), other players (blue), enemies (yellow; orange: takes extra damage; grey: can't be touched) |
| `tiles` | rock (blue), one-way and moving floors (green), secret walls (pink), spikes and vents (red), gates (orange), wind (yellow); hollow boxes are switched off right now |
| `ai` | per enemy: id, kind, level, state, time left, cooldown, HP; bosses also phase and stagger hits; a red line to the point an attack is locked on, else a grey one home. Orange text: it hunts someone |
| `net` | who runs the enemies and how often that changed, round trip, traffic, `netsim`, how late each player is shown |
| `reach` | where a character without unlocks can stand (`logic/reach.rs`), and exits and objects out of reach in red. Worked out in the background once per zone (1 to 10 s in a debug build); the result is also printed |
| `scene` | nodes, draw calls, lights, particles, enemies, projectiles, orphan nodes |
| `exits` | exits with where they lead, arrival points, the spawn point |
| `props` | ids of things to use; grey: used up |

`freecam` flies the camera with the move keys (or arrows), Page Up / Page Down zoom, Dash is
faster; the character stands still, the world goes on, also while paused. Lights are only placed
for the normal view, so a far zoom shows dark edges. It ends with a zone change.

`hud off` hides every HUD layer (menus still come up; names and speech over heads are part of the
world and stay). `shot [name]` saves the window to `screenshots/` in the user folder without the
dev menu and the console. For a clean picture: `hud off; shot`.

**Engine warnings and errors** appear in the console, repeats counted (`x12`); `log` lists the
last ones and names the full file. They are read from the engine's own log file twice a second
(why not Godot's `Logger` class: `logic/dev/englog.rs`). Several copies of the game sharing one
user folder take turns with that file; a copy may then miss lines or, on Windows, show another's.

New canvas layers of the tools are named `Dev...`, so `hud` and `shot` know them.

## Network test

`netsim <latency> [jitter] [loss]` puts a bad connection between this client and the server, both
ways: `netsim 150 30 5` is 150 ms plus up to 30 ms each way (a round trip takes at least 300 ms)
and 5 % loss. It acts like the real transport, one TCP stream (`logic/dev/netsim.rs`): order never
changes, a lost event is sent again and holds up what follows, a lost position is skipped for the
next one. It starts at once, stays for later connections, and is named by the DEV marker until
`netsim off`. The ping in `view net` is the real one, without it.

`disconnect` drops the connection as if it broke; `reconnect` does that and joins again, like the
pause menu's Reconnect.

`bots <n> [fight|pilot|monkey|wander]` starts up to 7 more copies of the game without a window.
They join your server and world as players `Devbot1`... in the zone you are in (they don't follow
you out of it). `bots 0` sends them home; so do the end of the session and quitting. If the game
crashes they notice (their standard input closes) and leave, as they do 5 s after losing the
server, or after two hours. Their settings, saves and logs are in `devbots/` of the user folder,
apart from yours, and are deleted with them. A bot takes about 10 % of a core (debug build).

Bots need a server. Solo, `bots` prints the command lines to start one and the bots by hand;
`serve [port]` starts `coop-server` on this computer and joins it, if the program is next to the
game (or in a folder `server` there), or built in `target/`. It stops when you quit; after a crash
it stays, and the next `serve` joins it.

Smoke stages: `dev-debug`, `dev-net`.

<!-- commands: generated, do not edit -->

### Debug

| Command | What it does | Co-op |
| --- | --- | --- |
| `view [layer\|all] [on\|off]` | Draws a layer of the debug view over the world. Without a layer, lists what is on. reach: where a character without unlocks can get to, worked out once per zone. | local: only you |
| `perf [on\|off]` | Shows the frame time overlay (F3) | local: only you |
| `hud [on\|off]` | Shows or hides the whole HUD, for clean pictures. Menus still show while they are open. | local: only you |
| `freecam [on\|off]` | Flies the camera with the move keys; your character stands still. Page Up / Page Down zoom, Dash flies faster. The world keeps running. Ends with a zone change. | local: only you |
| `shot [name]` | Saves a picture of the window, without the menu and the console. Into the folder screenshots of the game's user folder; prints the full path. | local: only you |
| `where` | Prints zone, position, tile, authority and build | local: only you |
| `log [n]` | Lists the engine's last warnings and errors, and where the full log is | local: only you |

### Network

| Command | What it does | Co-op |
| --- | --- | --- |
| `netsim [latency] [jitter] [loss]` | Simulates a bad connection on this client, both ways. Latency and jitter in ms each way (a round trip takes twice that), loss in %; `netsim off` ends it. Lost events are sent again and hold up the rest, lost positions are skipped. | local: only you |
| `disconnect` | Drops the connection as if it broke; the game plays on offline | local: only you |
| `reconnect` | Drops the connection as if it broke and joins the same world again | local: only you |
| `bots <n> [fight\|pilot\|monkey\|wander]` | Sets how many local bots play along in your zone (0: none). Each is another copy of the game without a window. fight: attacks and casts; pilot: plays like a person; monkey: random keys; wander: runs about. They need a server: solo, this prints how to start one. | local: only you |
| `serve [port]` | Starts a server on this computer and joins it, if the server program is there | local: only you |

### Console

| Command | What it does | Co-op |
| --- | --- | --- |
| `help [command]` | Lists the commands, or explains one | local: only you |
| `echo [text]` | Prints a line | local: only you |
| `clear` | Empties the console's log | local: only you |
| `alias [name] [line]` | Names a line of commands; without one, lists or removes. `alias <name>` alone removes it. What follows the alias goes to its last command. | local: only you |
| `bind [key] [line]` | Runs a line of commands when a key is pressed in play. Keys by Godot name (F5, KP 1, H). `bind <key>` alone removes it, `bind` lists them. | local: only you |
| `exec <file>` | Runs the commands of a file (one per line, # comments). A path, or a file in the game's user folder. Zone changes finish before the next command. | local: only you |
| `wait <seconds>` | In a script: waits this many seconds of game time | local: only you |
| `waitfor <what> [seconds]` | In a script: waits until something is so. clear: no enemy stands; boss / noboss: a boss fight runs / doesn't; alive: you do; welcome: the server answered; bots: every local bot is in your zone; reach: the reach check is done. Gives up after 30 s unless told otherwise. | local: only you |

<!-- /commands -->
