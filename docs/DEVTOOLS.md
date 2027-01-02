# Developer tools

Two ways to the same commands: a menu to pick from and a console to type into. Everything the
menu does is a command line it shows, so what was found by clicking can be typed, bound to a key
or put in a script. **Settings -> Gameplay -> Developer tools** switches both off (On by default);
`--no-dev-tools` does so for one run. Switching them off while playing also ends what they hold:
cheats, `pause`, `timescale`, `week`, the free camera, `hud off`, the debug view, `netsim`, bots and
waiting scripts.

| | Keyboard | Gamepad |
| --- | --- | --- |
| Dev menu | F1 | Pause menu -> Developer tools |
| Console | ~ (the key left of 1), F2 | Y in the dev menu |

Both keys can be changed in Settings -> Controls. They work on the title screen too. Pressing a
tool's key again, or Esc / B, closes it; the other tool's key switches over.

While either is open the game gets no input at all: no key, stick or click moves the character
or opens another screen, and what was held is let go. It takes input again once the key that
closed the tools is up. While any cheat is on, the HUD says so above the quick bar (`DEV god,
time x0.5`).

## Dev menu

Tabs by subject, a search field, a list of rows and a box with the exact command line the focused
row runs, what that command does and who it affects in co-op. The line under the list is the last
thing a command said. Solo the world stands still while the menu is open; online it goes on.

| | Keyboard | Gamepad | Mouse |
| --- | --- | --- | --- |
| Move | Up / Down, PgUp / PgDn, Home / End | D-pad or left stick, LT / RT for a page | point, wheel, scroll bar |
| Run the row | Enter | A | click |
| Change its value | Left / Right (Shift: ten steps) | D-pad left / right | `<` `>` |
| Section | Tab / Shift+Tab | LB / RB | click |
| Search | type | - | - |
| Copy the command line | Ctrl+C | - | - |

- The search looks in the open tab (every word must be in a row's name, note, command or heading)
  and, below that, in all commands. A command that needs arguments opens the console with its
  name typed.
- Rows that travel close the menu. The others leave it open with the focus and the picked values
  as they were; a value the game changed since shows the new one.
- Tab, searches, focus and picked values are remembered while the game runs.

Rows come from `logic/dev/menu_<tab>.rs`, moving about in them from `logic/dev/browse.rs`, the
window from `nodes/game/dev/ui/menu.rs`.

## Console

A log and a command line over the top of the view. The game goes on, solo too (`pause` stops it).

| Key | Does |
| --- | --- |
| Enter | runs the line; several commands are separated by `;` |
| Tab / Shift+Tab | types what all options share, then walks through the options; Enter or a click takes one, Esc lets go |
| Up / Down | earlier lines that start like what is typed |
| PgUp / PgDn, wheel | scrolls the log |
| Ctrl+C, Copy | copies what is selected in the log or the line, else the whole log |

- While you type, the options for the word at the end of the line are listed below it (id, then the
  name players know) under the command's usage.
- In the log `>` marks what was run, `error:` what went wrong, `[engine]` a line of the engine.
- History, aliases and key binds are kept in `user://dev_console.json`. A bound key (`bind`) works
  while the tools are closed and no text field has the focus.
- Everything is also printed to the game's own log as `[dev] ...`. `--console="god; tp hub"` and
  `--exec=FILE` run commands from the command line.
- On a gamepad: D-pad up / down recalls lines, A runs, X completes, LB / RB scroll, Y goes back to
  the menu, B closes.

Input: `nodes/dev_input.rs` sees every event first and `nodes/prefs.rs` (`blank_input`) empties the
input map meanwhile, because the game polls actions. Smoke stage: `dev-ui`.

## Cheats

`god`, `infinite`, `onehit`, `nocooldown`, `noclip` and `speed <x>` stay on until you turn them
off (the same word again, or `cheats off`) or leave the game session. They belong to the running
game and are never saved. They act on your own character only, also online: the others see you
fly, or an enemy fall in one hit, but nothing about their game changes.

- `god` stops everything that takes HP: contact, projectiles, hazards, damage over time, the
  gloom of the trials. `hurt` and `die` still work, to see what happens then.
- `noclip` flies with the move keys (Jump also goes up). Nothing hurts you meanwhile, and Up
  opens nothing. Exits still take you to the next zone. You can't leave the level; turned off
  inside a wall, you come out at the nearest free place.
- `onehit` applies to hits that land: a guard still blocks, a warded foe is still warded, a boss
  still plays its intro.

Commands that set something (`level`, `give`, `quest`...) change the character for good and save
it. Levels, unlocks and the compendium count like earned ones, so their milestones pay out.
Skill points come from levels, one each: raise the skill to get more.

`quest <id> active <step>` finishes what the story has before that quest and undoes what the
main story has after it, with the flags that decide who stands where. It pays no rewards.

## Companions

`companion` ([COMPANIONS.md](COMPANIONS.md)) meets them, takes one out and changes the one that is
out: `companion grant all; companion out wickling; companion bond 7; companion colour 2; companion
wear bow; companion name Pip`. The Character tab has a row for each (picking it meets it and takes
it out), bond +1 and bond to the top. Bond is kept for every companion on the account; lowering it
takes back the colour and accessory that came later. `companion where` prints how far yours is from
you and what it does, the drops lying around, and everyone else's companion as you see it.
`companion pet` and `companion call` are the real things, seen by others. `drop_coins <n> [px]` lays
something out for a fetcher.

Smoke stages: `companion-quest`, `companion-travel`, `companion-coop`, `companion-fetch`,
`companion-pilot`.

## Snapshots and backups

A snapshot is a copy of your save files, byte for byte: the character, the account (stash and
unlocks, shared by all your characters) and the character's map. They are folders in
`dev_snapshots/` in the game's user folder, each with a small `meta.json`.

- `snapshot save <name>` writes over a snapshot of that name; without a name it uses the time.
- `snapshot load <name>` replaces **the character you are playing**, the account and the map,
  then starts the session again: solo in place, online by reconnecting. You start where the map
  says you were last (a zone, its checkpoint), not on the exact spot. Cheats on you stay on.
- **Automatic backups** (`auto-<time>`): the first command that changes a character in a run of
  the game saves one first, and says so. `reset confirm`, `snapshot load` and `testsave` (for the
  character you leave) make a fresh one every time. If a backup can't be written, the command does
  nothing. The newest 10 of each character are kept; snapshots you named are never cleaned up.
- `export <name> [file]` writes one JSON file, `import <file> [name]` reads it, also on another
  machine. A file this build can't load (damaged, too large, from a newer version) is refused
  before anything is written. Importing only adds a snapshot; loading it is up to you.
- `testsave fresh|mid|veteran` plays a ready-made character in a slot of its own ("Dev Fresh"...),
  which starts over each time. Your characters are not touched, but the account is shared, as
  always: what a test character unlocks, stashes or reaches counts on it, also milestones that pay
  only once. To take that back, load the automatic backup made before the switch. On the character
  screen test characters only fill the rows yours leave free.
- `reset confirm` starts the character over, keeping name and look.

## Debug view

`view <layer>` draws a layer over the world, `view all off` clears it, `view` lists what is on.
Layers combine. The nodes that draw them exist only while a layer is on
(`nodes/game/dev/debug_view.rs`; what they show is worked out in `logic/dev/debugview.rs`).

| Layer | Shows |
| --- | --- |
| `hitboxes` | your swing (white), what hurts on touch (red), projectiles (orange, hollow while they wait; green once turned around) |
| `hurtboxes` | you (green), other players (blue), enemies (yellow; orange: takes extra damage; grey: can't be touched) |
| `tiles` | rock (blue), one-way and moving floors (green), secret walls (pink), spikes and vents (red), gates (orange), wind (yellow); hollow boxes are switched off right now |
| `ai` | per enemy: id, kind, level, state, time left, cooldown, HP; bosses also phase and stagger hits; a red line to the point an attack is locked on, else a grey one home. Orange text: it hunts someone. Grey text where a fallen one returns: what it waits for (a rest, being out of sight, a timer) |
| `net` | your number, hits of yours the server hasn't answered yet, how many foes that fell by your own count got up again (of how many), round trip, traffic, `netsim`, how late each player is shown |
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

Bots need a server. In a world you host for friends they come in by your own door, as you do (what opens it is in their environment,
`COOP_OWN_DOOR`). Solo, `bots` prints the command lines to start one and the bots by hand;
`serve [port]` starts `coop-server` on this computer and joins it, if the program is next to the
game (or in a folder `server` there), or built in `target/`. It stops when you quit; after a crash
it stays, and the next `serve` joins it.

`online` says how a world you host for friends stands ([HOST_ONLINE.md](HOST_ONLINE.md)) and does what the
hosting window does: `online ban Bryn`, `online close`, `online stop`. It never prints the code; tests hand it
on with `--host-code-file=PATH` and `--join-code-file=PATH`.

Smoke stages: `dev-debug`, `dev-net`.

## Playing with friends

Every command has a co-op scope (`help <command>` and the list below say which):

- **local**: only you and your own character. Travel and `week` are local; what they
  cause (kills, pulled levers) reaches friends the way it does when you play.
- **for everybody in the zone**: the zone's simulation runs it ([SIMULATION.md](SIMULATION.md)): the server, or alone your own game. Its
  answer comes back to your console.
- **only while nobody else is in your zone**.

**Who may use them.** In a world with others the developer tools are off for everybody until the server says otherwise: all of
them, also those that only change your own character (F1 menu, console, god mode, flight, time scale, travel). A server started
with `--allow-dev` lets everybody. Whoever hosts from the game has the switch *Developer tools: Off / Only me / Everyone*, on the
page to start hosting and in the hosting window; it is remembered with that world ([HOST_ONLINE.md](HOST_ONLINE.md)). F1 or the
console key while they are off: the host is shown the switch, a guest reads one line. When they are taken away everything they did to you ends
at once. A lost connection is no way in: what was off in that world stays off until you leave it. Alone they are there as ever
(Settings -> Gameplay, or `--no-dev-tools`, turns them off).

Everybody in the world reads one dim line when somebody uses them (`ServerMsg::DevUsed`, once in five minutes for each).

The server takes one command at a time, at most 200 characters, and only those of the second kind; anything else a changed game
sends does nothing. No line touches anybody else's character, items, skills or save.

What each world command does with friends about:

| Command | Decision |
| --- | --- |
| `spawn` | The zone spawns them where *you* stand or point. Everyone sees them, tools on or off: they travel in the usual enemy snapshots. Late joiners and someone who leaves and comes back get the ones still alive. At most 200 at once; XP and loot for all, as for any kill. They never respawn (`respawn` doesn't wake them). A ceiling hanger has no ceiling and prowls. |
| `spawn` a boss | Fights anywhere, without gate and minions. Beating it gives loot, but doesn't count as beating the boss (trophies, first-victory spoils). |
| `kill` | Hits of yours, so everyone is credited as usual. Shields and burrows don't help them. |
| `freeze` | Holds until somebody ends it, or whoever gave it leaves the zone or may not use the tools any more. |
| `phase`, `respawn` | Cues, banners and health bars follow for everyone. |
| `boss` | You travel. A beaten boss is woken. |
| `event` | All clients in the zone replace their schedule by one event with the same kind, zone and start second, so they share its progress. Whoever comes in is told with the zone. It is paid once per character, like a real one, then the schedule returns and the record of it goes: real events' records stay as they were, and a scheduled event you were in goes on with what you had done. Friends in other zones don't hear of it. |
| `event ... advance` | A quarter of the goal, credited to you. |
| `trial` | A new run, open to friends as always. Its rules (`solo`, `party`) hold for that run, as long as you are in it and may use the tools. |
| `trialtime` | Everybody follows with the zone's next word (within 2 s). |
| `week` | Only you see the other week. A trial or dive you open then can be joined as usual. |
| `timescale` | Refused in company, and back to normal the moment somebody comes in, you meet somebody, or the game ends. |
| `pause`, `step` | Solo only, even if you are alone online: a paused client would not hear its server, nor who joins it. |
| `lodge` samples | A room with an owner who isn't there: friends can't see it unless they run the same command. Nothing in it is saved. |

Travel in any state: menus, dialogue, windows and a travel channel close, a downed or dead
character gets up, a trial's lantern is set down.

## Adding a command

1. A `Command` in the `COMMANDS` of the fitting file in `nodes/game/dev/`: its `Spec` (name,
   arguments, one line of help, co-op scope) beside the function that runs it. Checking the
   arguments, completion, `help`, the backup before a cheat and sending the line to the
   zone follow from the `Spec`.
2. Rules worth a test go in a plain function in `logic/dev/`. A new kind of name (what an argument
   can be) is a `Domain` filled in that file's `names()` from the game's data.
3. For the menu, a row in `logic/dev/menu_<tab>.rs` with the command line it runs. A test checks
   that every row's line parses.
4. `DEVTOOLS_WRITE=1 cargo test -p coop-client --lib the_docs_list_every_command` rewrites the
   list below; without the variable the same test fails when the list is out of date.

## Commands

<!-- commands: generated, do not edit -->

### Travel

| Command | What it does | Co-op |
| --- | --- | --- |
| `tp <zone> [entry]` | Travels to a zone, or to a place in it. Entries: spawn, an exit's digit, shrine, waypoint, an NPC, a station, chest_1... In the zone you are in, you just move. Menus close, and the fallen get up first. (also `zone`) | local: only you |
| `goto <x> <y>` | Moves you to a position in this zone (pixels). Inside a wall, you end up at the nearest free spot. `[status]` lines in the log show positions. | local: only you |
| `shrine <zone>` | Travels to a zone's shrine | local: only you |
| `boss <boss>` | Travels into a boss's arena: the fight starts at once. A beaten boss gets up again (online: for everybody). | local: only you |
| `trial <trial\|featured> [auto\|solo\|party] [modifier\|none\|featured]` | Opens a new Lantern Trial and walks in. Rules: how long plates hold, tether size and window go by the number of players. auto: who is there; solo: as if alone; party: as if two (alone, most locks are then out of reach). They hold for that run, as long as you are in it. | local: only you |
| `trial_begin` | Rings the trial's bell | local: only you |
| `trial_leave` | Leaves the trial, back to the Trial Gate | local: only you |
| `sounding <fathom> [seed]` | Dives to a fathom of the Sounding. The seed (week:run, or a run of this week) makes a dive repeatable. Each landing on the way adds the first modifier it offers. Clearing the fathom counts for your records. | local: only you |
| `lodge [home\|cosy\|sparse\|themed]` | Travels to your lodging, or to a furnished sample. Samples are shown like a friend's room: nothing in your own changes and nothing is saved. | local: only you |
| `play` | Starts a solo game with the current character | local: only you |
| `title` | Saves, ends the game and goes to the title screen | local: only you |
| `quit` | Saves and closes the game | local: only you |
| `tpall` | Visits every zone once and checks that it was entered. Prints `zone i/n <id> ok` for each: a quick check that every area loads. | local: only you |

### Character

| Command | What it does | Co-op |
| --- | --- | --- |
| `level <n>` | Sets your Combat level (weapon, toughness and kindle skills). Gear stays. Trees that no longer fit are refunded; `spend` spends the points. | local: only you |
| `skill <skill\|all> <n>` | Sets a skill's level, or every skill's | local: only you |
| `prof <profession\|all> <n>` | Sets a profession's level, or every profession's | local: only you |
| `spend [skill\|all]` | Spends a skill tree's points in its usual order (all trees if left out). Points come from levels (one each), so raise the skill for more. | local: only you |
| `respec [skill\|all]` | Takes a skill tree's points back (all trees if left out) | local: only you |
| `learn <ability\|all>` | Learns an ability, or all of them (and both movement unlocks) | local: only you |
| `relic <relic\|none>` | Wears a relic (others come off if they must), or takes all off. Relics that come off go to the bag. Slots grow with the total level. | local: only you |
| `coins <n>` | Sets your coins | local: only you |
| `seals <n>` | Sets your trial seals | local: only you |
| `heal` | Fills your HP and clears statuses | local: only you |
| `revive` | Back on your feet where you are, with full HP | local: only you |
| `refill` | HP, kindle and healing tonics full, nothing on cooldown | local: only you |
| `hurt <n>` | Takes this much HP from you (no defence, no shields) | local: only you |
| `die` | Drops you to 0 HP (downed with friends near, else you respawn) | local: only you |
| `reset <confirm>` | Starts this character over: only name and look stay. Map and quests start over too. The account (stash, unlocks) stays. | local: only you |
| `god [on\|off]` | Nothing hurts you. Enemies, projectiles, hazards, damage over time, the trials' gloom. `hurt` and `die` still work. | local: only you |
| `infinite [on\|off]` | Kindle, the quiver and consumables never run out; a focus never goes dark | local: only you |
| `onehit [on\|off]` | Every hit of yours that lands kills. Shields and guards still stop a hit; a boss can't be hit during its intro. | local: only you |
| `nocooldown [on\|off]` | Abilities and tonics are always ready | local: only you |
| `noclip [on\|off]` | Fly through walls with the move keys. Nothing hurts you meanwhile and Up uses nothing; exits still take you along. Off inside a wall, you come out at the nearest free place. `speed` makes it faster. | local: only you |
| `speed <x>` | Multiplies your move speed (1 = normal) | local: only you |
| `cheats [off]` | Lists the cheats that are on, or turns them all off | local: only you |
| `companion <action> [what]` | Meets companions, takes one out, changes its bond, name and look. grant <companion\|all>; out <companion\|none>; bond <1-10>; colour <0-3 or its name>; wear <accessory\|none>; name [text] (nothing: its species); pet; call; where: how far off yours is, what it does, and everyone else's as you see them. All but grant and out are about the one that is out. Companions are shared by every character of the account. | local: only you |

### Items

| Command | What it does | Co-op |
| --- | --- | --- |
| `give <item> [n] [common\|uncommon\|rare\|epic\|legendary] [level]` | Puts items in your bag, or furnishings in your lodging's storage. Gear is rolled at your level or the zone's (the higher), unless you give one. | local: only you |
| `equip <item> [common\|uncommon\|rare\|epic\|legendary] [level]` | Gives a piece of gear and puts it on, whatever level it asks for. What you wore there goes to the bag. Relics: `relic`. | local: only you |
| `take <item> [n]` | Takes items out of your bag (all of them if no number is given) | local: only you |
| `drop_coins <n> [px]` | Lays coins on the floor beside you, yours alone like any drop. px: how far off, negative to the left (30 if left out). For fetching companions and the magnet's reach. | local: only you |
| `empty_bag` | Empties your bag (what you wear stays) | local: only you |
| `unlock <what\|all\|cosmetics\|recipes\|compendium\|map\|abilities\|titles>` | Unlocks a cosmetic, or everything of a kind. All but map and abilities are shared by every character of the account. The compendium pays its milestones. | local: only you |
| `deed <deed> [n]` | Brings a deed on, or finishes it. n: how many more. It pays as if it had been done, once for the account. | local: only you |
| `fathom_pays [won\|lost] [days]` | Pays you as if you had fought Old Fathom to the end. days: as if it were so many days later (each first win of a day brings the next gift). | local: only you |
| `kit [level]` | Makes you a typical player of the zone's level: skills, gear, tonics. Name and look stay; skills and the weapon, head, body and leg slots are replaced. In town: your own level. | local: only you |

### World

| Command | What it does | Co-op |
| --- | --- | --- |
| `spawn <enemy> [n] [normal\|elite] [here\|cursor] [x] [y]` | Spawns enemies next to you, or at the mouse cursor. At the zone's level; at most 200 at once. They drop loot and give XP to everyone here but stay down once beaten (a spawned boss doesn't count as beating the real one). x y: an exact position. | for everybody in the zone |
| `kill [all\|near]` | Kills the zone's enemies, or those near you. Hits of yours, big enough: loot, XP and quests count as for any kill. (also `killall`) | for everybody in the zone |
| `respawn` | Wakes the zone's fallen enemies, its boss too. At once, in sight or not. In play only a rest brings regular enemies back: `rest` does what a shrine does. | for everybody in the zone |
| `rest` | Rests as at a shrine: heals you, the world's fallen enemies return. Regular enemies stay down until someone rests. Where other players are, those in anyone's sight wait until nobody can see them. | local: only you |
| `rare [kind]` | A rare foe stands in for the zone's foe nearest to you. One of the biome's, or the one named; any other rare foe here is an ordinary one again. | for everybody in the zone |
| `giant <call\|now\|next\|flare\|out>` | Old Fathom, at the Lowest Landing. call: it is on its way; now: it is here; next: what holds in this part comes undone; flare: the Low Lamp flares; out: the lamp goes out. (To go there: tp lowest_landing.) | for everybody in the zone |
| `haul <what> [value]` | The lamp cart, on the Dead Mile. A number: on to that stop of the road, with a full lamp; oil <0-100>; hurry <times>: everything on the road goes so much faster. (To go there: Hob Tallow, Cinderworks Gate.) | for everybody in the zone |
| `freeze [on\|off]` | Enemies stand still, or move again. Boss timers stop too; shots already in the air fly on, and touching an enemy still hurts. Ends when you change zones. | for everybody in the zone |
| `put <id> <x> <y>` | Sets an enemy down anywhere, over a drop too. Its feet go exactly there, in rock or out of the zone if you say so; its home stays where it was. `spawn` says an enemy's number. | for everybody in the zone |
| `phase <n>` | Skips the zone's boss to a phase (1 starts the fight over) | for everybody in the zone |
| `event <event> <start\|advance\|end> [zone] [at]` | Starts, advances or ends a world event. start: here, or in the zone named (you travel there), instead of the schedule until it is over; it pays like a real one. advance: a quarter of the goal, credited to you. end: time is up. (at: the second it starts, which is its number.) | for everybody in the zone |
| `trialtime <seconds>` | Sets the running trial's clock | for everybody in the zone |
| `week [week]` | Plays another week: the featured trial, the Sounding's rooms. A week number, +1, -1, or now for the real one. Without one, says which it is. Only for you, until the game ends; records made meanwhile count for that week. | local: only you |
| `open` | Pulls every lever and opens every gate of the zone. For everyone here, as if you had done it. Not a boss arena's gate or a trial's locks. | for everybody in the zone |
| `cap [blows]` | Puts a cap on the wakelamp nearest to you. For 14 s, or until somebody has struck it so often (3). | for everybody in the zone |
| `timescale [speed]` | Game speed: 0.05 to 4 (1 = normal). Without a number: back to normal. Online it only holds while you are alone in the zone. What runs on the real clock (vents, gusts, world events) keeps its pace. | only while nobody else is in your zone |
| `pause [on\|off]` | Stops the game, or lets it run on (solo only) | only while nobody else is in your zone |
| `step [frames]` | Runs a paused game for some frames (solo only) | only while nobody else is in your zone |

### Quests

| Command | What it does | Co-op |
| --- | --- | --- |
| `quests` | Lists every quest and where you are in it | local: only you |
| `quest <quest> <none\|active\|done> [step]` | Puts a quest into a state, with the story before it to match. What the story has before it is finished, what comes later in the main story is undone, and who stands where follows at once. No rewards. A step whose goals are already met moves on by itself. | local: only you |
| `flag [name] [on\|off]` | Sets or clears a story flag; without a name, lists the ones set | local: only you |
| `hint <hint\|all>` | Shows a hint card again and forgets it was seen, or forgets all of them | local: only you |
| `talk <npc>` | Talks to someone wherever they are, as if you had never met | local: only you |

### Debug

| Command | What it does | Co-op |
| --- | --- | --- |
| `view [layer\|all] [on\|off]` | Draws a layer of the debug view over the world. Without a layer, lists what is on. reach: where a character without unlocks can get to, worked out once per zone. | local: only you |
| `perf [on\|off]` | Shows the frame time overlay (F3) | local: only you |
| `hud [on\|off]` | Shows or hides the whole HUD, for clean pictures. Menus still show while they are open. | local: only you |
| `atmosphere [off\|reduced\|full\|setting\|reload]` | Mist, shade and lamps: the level for this run, or their file read anew. reload: `data/atmosphere.json` as it is on disk, for tuning while playing. setting: what the settings say again. | local: only you |
| `weather [kind] [strength]` | The weather: what there is, or another one for this run. Looks and sound only, and only for you. setting: the zone's own again. How much of it shows is up to Settings, Graphics, Weather. | local: only you |
| `freecam [on\|off]` | Flies the camera with the move keys; your character stands still. Page Up / Page Down zoom, Dash flies faster. The world keeps running. Ends with a zone change. | local: only you |
| `shot [name]` | Saves a picture of the window, without the menu and the console. Into the folder screenshots of the game's user folder; prints the full path. | local: only you |
| `where` | Prints zone, position, tile, who runs the zone and build | local: only you |
| `log [n]` | Lists the engine's last warnings and errors, and where the full log is | local: only you |

### Save

| Command | What it does | Co-op |
| --- | --- | --- |
| `snapshot <save\|load\|delete\|list> [name]` | Keeps or brings back your character, account and map. save without a name uses the time, and writes over the name you give. load replaces this character, the account all your characters share and the map, then starts the session again where they were saved (online: reconnects). | local: only you |
| `testsave <save>` | Plays a ready-made character in a slot of its own. Your characters stay as they are; the slot starts over every time. The account (stash, unlocks) is the one you have, and what a test character earns counts on it: your own save is backed up first. | local: only you |
| `export <name> [file]` | Writes a snapshot into one file, to read on another machine. Without a file: <name>.snapshot.json in the game's user folder. | local: only you |
| `import <file> [name]` | Reads an exported file as a snapshot (`snapshot load` plays it). A path, or a file in the game's user folder. A file this build can't load is refused. | local: only you |

### Network

| Command | What it does | Co-op |
| --- | --- | --- |
| `netsim [latency] [jitter] [loss]` | Simulates a bad connection on this client, both ways. Latency and jitter in ms each way (a round trip takes twice that), loss in %; `netsim off` ends it. Lost events are sent again and hold up the rest, lost positions are skipped. | local: only you |
| `disconnect` | Drops the connection as if it broke; the game plays on offline | local: only you |
| `reconnect` | Drops the connection as if it broke and joins the same world again | local: only you |
| `bots <n> [fight\|pilot\|monkey\|wander]` | Sets how many local bots play along in your zone (0: none). Each is another copy of the game without a window. fight: attacks and casts; pilot: plays like a person; monkey: random keys; wander: runs about. They need a server: solo, this prints how to start one. | local: only you |
| `serve [port]` | Starts a server on this computer and joins it, if the server program is there | local: only you |
| `online [do] [arg]` | Your world online for friends: how it stands, who is in, and what the hosting window can do. status; code: another one; remove NAME, ban NAME (and another code); close and open: for new guests; seats N; dev off\|host\|everyone: who may use the developer tools; retry; stop. It never prints the code. | local: only you |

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
| `waitfor <what> [seconds]` | In a script: waits until something is so. clear: no enemy stands; boss / noboss: a boss fight runs / doesn't; mini / nomini: the same of a mini-boss near you; event / noevent: a world event runs here / doesn't; alive: you do; welcome: the server answered; friend: another player is in your zone; bots: every local bot is in your zone; reach: the reach check is done; go: the file named by `--go=FILE` is there; cache: a treasure chart's cache lies open here; share: you have taken one here. Gives up after 30 s unless told otherwise. | local: only you |

<!-- /commands -->
