# Developer tools

## Playing with friends

Every command has a co-op scope (`help <command>` and the list below say which):

- **local**: only you and your own character. Travel, `kill`, `open` and `week` are local; what they
  cause (kills, pulled levers) reaches friends the way it does when you play.
- **the zone's authority runs it**: one client simulates a zone's enemies. Typed anywhere else, the
  line goes to the zone and that client runs it; its console shows who asked.
- **every client in the zone runs it**.
- **only while nobody else is in your zone**.

A client only takes lines for world commands of the second and third kind, one command at a time,
at most 200 characters and 32 waiting. Anything else a friend's client sends is dropped with
`[dev] ignored a line from #n`: no line touches your character's items, skills or save. With
developer tools off (Settings -> Gameplay, or `--no-dev-tools`) all lines are dropped. So `spawn`,
`freeze`, `phase` and events need the tools on where the enemies run.

What each world command does with friends about:

| Command | Decision |
| --- | --- |
| `spawn` | The authority spawns them where *you* stand or point. Everyone sees them, tools on or off: they travel in the usual enemy snapshots. Late joiners, the next authority and someone who leaves and comes back get the ones still alive. At most 200 at once; XP and loot for all, as for any kill. They never respawn (`respawn` doesn't wake them). A ceiling hanger has no ceiling and prowls. |
| `spawn` a boss | Fights anywhere, without gate and minions. Beating it gives loot, but doesn't count as beating the boss (trophies, first-victory spoils). |
| `kill` | Your own hits, so everyone is credited as usual. Running the enemies yourself, shields and burrows don't help them; otherwise a burrowed one may get away, and `kill` says so. |
| `freeze` | Holds while the same client runs the enemies and stays in the zone. A new authority lets them move again. |
| `phase`, `respawn` | On the authority; cues, banners and health bars follow for everyone. |
| `boss` | You travel. A beaten boss is woken on whoever runs the arena (their tools must be on). |
| `event` | All clients in the zone replace their schedule by one event with the same kind, zone and start second, so they share its progress. The authority repeats the line for whoever comes in. It is paid once per character, like a real one, then the schedule returns and the record of it goes: real events' records stay as they were, and a scheduled event you were in goes on with what you had done. Friends in other zones don't hear of it. |
| `event ... advance` | A quarter of the goal, credited to everyone present. |
| `trial` | A new run, open to friends as always. Its rules (`solo`, `party`) hold while you run its enemies; after a hand-over they go by the number of players. |
| `trialtime` | On the authority; the others follow with its next state (within 2 s). |
| `week` | Only you see the other week. A trial or dive you open then can be joined as usual. |
| `timescale` | Refused in company, and back to normal the moment somebody comes in, you meet somebody, or the game ends. |
| `pause`, `step` | Solo only, even if you are alone online: a paused client would not hear its server, nor who joins it. |
| `lodge` samples | A room with an owner who isn't there: friends can't see it unless they run the same command. Nothing in it is saved. |

Travel in any state: menus, dialogue, windows and a travel channel close, a downed or dead
character gets up, a trial's lantern is set down.

<!-- commands: generated, do not edit -->

### Travel

| Command | What it does | Co-op |
| --- | --- | --- |
| `tp <zone> [entry]` | Travels to a zone, or to a place in it. Entries: spawn, an exit's digit, shrine, waypoint, an NPC, a station, chest_1... In the zone you are in, you just move. Menus close, and the fallen get up first. (also `zone`) | local: only you |
| `goto <x> <y>` | Moves you to a position in this zone (pixels). Inside a wall, you end up at the nearest free spot. `[status]` lines in the log show positions. | local: only you |
| `shrine <zone>` | Travels to a zone's shrine | local: only you |
| `boss <boss>` | Travels into a boss's arena: the fight starts at once. A beaten boss gets up again (online: on whoever runs the arena). | local: only you |
| `trial <trial\|featured> [auto\|solo\|party] [modifier\|none\|featured]` | Opens a new Lantern Trial and walks in. Rules: how long plates hold, tether size and window go by the number of players. auto: who is there; solo: as if alone; party: as if two (alone, most locks are then out of reach). They hold while you run the room's enemies. | local: only you |
| `trial_begin` | Rings the trial's bell | local: only you |
| `trial_leave` | Leaves the trial, back to the Trial Gate | local: only you |
| `sounding <fathom> [seed]` | Dives to a fathom of the Sounding. The seed (week:run, or a run of this week) makes a dive repeatable. Each landing on the way adds the first modifier it offers. Clearing the fathom counts for your records. | local: only you |
| `lodge [home\|cosy\|sparse\|themed]` | Travels to your lodging, or to a furnished sample. Samples are shown like a friend's room: nothing in your own changes and nothing is saved. | local: only you |
| `play` | Starts a solo game with the current character | local: only you |
| `title` | Saves, ends the game and goes to the title screen | local: only you |
| `quit` | Saves and closes the game | local: only you |
| `tpall` | Visits every zone once and checks that it was entered. Prints `zone i/n <id> ok` for each: a quick check that every area loads. | local: only you |

### World

| Command | What it does | Co-op |
| --- | --- | --- |
| `spawn <enemy> [n] [normal\|elite] [here\|cursor] [x] [y]` | Spawns enemies next to you, or at the mouse cursor. At the zone's level; at most 200 at once. They drop loot and give XP to everyone here but stay down once beaten (a spawned boss doesn't count as beating the real one). x y: an exact position. | the zone's authority runs it (sent there if that isn't you) |
| `kill [all\|near]` | Kills the zone's enemies, or those near you. Your own hits, big enough: loot, XP and quests count as for any kill. If a friend runs the zone's enemies, burrowed ones may get away. (also `killall`) | local: only you |
| `respawn` | Wakes the zone's fallen enemies, its boss too | the zone's authority runs it (sent there if that isn't you) |
| `freeze [on\|off]` | Enemies stand still, or move again. Boss timers stop too; shots already in the air fly on, and touching an enemy still hurts. Ends when you change zones. | the zone's authority runs it (sent there if that isn't you) |
| `phase <n>` | Skips the zone's boss to a phase (1 starts the fight over) | the zone's authority runs it (sent there if that isn't you) |
| `event <event> <start\|advance\|end> [zone] [at]` | Starts, advances or ends a world event. start: here, or in the zone named (you travel there), instead of the schedule until it is over; it pays like a real one. advance: a quarter of the goal, credited to everyone here. end: time is up. (at: the start second friends' clients are told.) | every client in the zone runs it |
| `trialtime <seconds>` | Sets the running trial's clock | the zone's authority runs it (sent there if that isn't you) |
| `week [week]` | Plays another week: the featured trial, the Sounding's rooms. A week number, +1, -1, or now for the real one. Without one, says which it is. Only for you, until the game ends; records made meanwhile count for that week. | local: only you |
| `open` | Pulls every lever and opens every gate of the zone. For everyone here, as if you had done it. Not a boss arena's gate or a trial's locks. | local: only you |
| `timescale [speed]` | Game speed: 0.05 to 4 (1 = normal). Without a number: back to normal. Online it only holds while you are alone in the zone. What runs on the real clock (vents, gusts, world events) keeps its pace. | only while nobody else is in your zone |
| `pause [on\|off]` | Stops the game, or lets it run on (solo only) | only while nobody else is in your zone |
| `step [frames]` | Runs a paused game for some frames (solo only) | only while nobody else is in your zone |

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
| `waitfor <what> [seconds]` | In a script: waits until something is so. clear: no enemy stands; boss / noboss: a boss fight runs / doesn't; event / noevent: a world event runs here / doesn't; alive: you do; welcome: the server answered. Gives up after 30 s unless told otherwise. | local: only you |

<!-- /commands -->
