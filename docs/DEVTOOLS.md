# Developer tools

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

## Snapshots and backups

A snapshot is a copy of your save files, byte for byte: the character, the account (stash and
unlocks, shared by all your characters) and the character's map. They are folders in
`dev_snapshots/` in the game's user folder, each with a small `meta.json`.

- `snapshot save <name>` writes over a snapshot of that name; without a name it uses the time.
- `snapshot load <name>` replaces **the character you are playing**, the account and the map,
  then starts the session again: solo in place, online by reconnecting. You start where the map
  says you were last (a zone, its checkpoint), not on the exact spot. Cheats on you stay on.
- **Automatic backups** (`auto-<time>`): the first command that changes a character in a run of
  the game saves one first, and says so. The newest 10 are kept; snapshots you named are never
  cleaned up.
- `export <name> [file]` writes one JSON file, `import <file> [name]` reads it, also on another
  machine. A file this build can't load (damaged, too large, from a newer version) is refused
  before anything is written. Importing only adds a snapshot; loading it is up to you.
- `testsave fresh|mid|veteran` plays a ready-made character in a slot of its own ("Dev Fresh"...),
  which starts over each time. Your characters are not touched; the account is shared, as always.
- `reset confirm` starts the character over, keeping name and look.

<!-- commands: generated, do not edit -->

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
| `infinite [on\|off]` | Kindle and consumables never run out | local: only you |
| `onehit [on\|off]` | Every hit of yours that lands kills. Shields and guards still stop a hit; a boss can't be hit during its intro. | local: only you |
| `nocooldown [on\|off]` | Abilities and tonics are always ready | local: only you |
| `noclip [on\|off]` | Fly through walls with the move keys. Nothing hurts you meanwhile and Up uses nothing; exits still take you along. Off inside a wall, you come out at the nearest free place. `speed` makes it faster. | local: only you |
| `speed <x>` | Multiplies your move speed (1 = normal) | local: only you |
| `cheats [off]` | Lists the cheats that are on, or turns them all off | local: only you |

### Items

| Command | What it does | Co-op |
| --- | --- | --- |
| `give <item> [n] [common\|uncommon\|rare\|epic\|legendary] [level]` | Puts items in your bag, or furnishings in your lodging's storage. Gear is rolled at your level or the zone's (the higher), unless you give one. What the bag can't hold isn't given. | local: only you |
| `equip <item> [common\|uncommon\|rare\|epic\|legendary] [level]` | Gives a piece of gear and puts it on, whatever level it asks for. What you wore there goes to the bag. Relics: `relic`. | local: only you |
| `take <item> [n]` | Takes items out of your bag (all of them if no number is given) | local: only you |
| `empty_bag` | Empties your bag (what you wear stays) | local: only you |
| `unlock <what\|all\|cosmetics\|recipes\|compendium\|map\|abilities\|titles>` | Unlocks a cosmetic, or everything of a kind. All but map and abilities are shared by every character of the account. The compendium pays its milestones. | local: only you |
| `kit [level]` | Makes you a typical player of the zone's level: skills, gear, tonics. Name and look stay; skills and the weapon, head, body and leg slots are replaced. In town: your own level. | local: only you |

### Quests

| Command | What it does | Co-op |
| --- | --- | --- |
| `quests` | Lists every quest and where you are in it | local: only you |
| `quest <quest> <none\|active\|done> [step]` | Puts a quest into a state, with the story before it to match. What the story has before it is finished, what comes later in the main story is undone, and who stands where follows at once. No rewards. A step whose goals are already met moves on by itself. | local: only you |
| `flag [name] [on\|off]` | Sets or clears a story flag; without a name, lists the ones set | local: only you |
| `hint <hint\|all>` | Shows a hint card again and forgets it was seen, or forgets all of them | local: only you |
| `talk <npc>` | Talks to someone wherever they are, as if you had never met | local: only you |

### Save

| Command | What it does | Co-op |
| --- | --- | --- |
| `snapshot <save\|load\|delete\|list> [name]` | Keeps or brings back your character, account and map. save without a name uses the time, and writes over the name you give. load replaces this character, the account all your characters share and the map, then starts the session again where they were saved (online: reconnects). | local: only you |
| `testsave <save>` | Plays a ready-made character in a slot of its own. Your characters stay as they are; the slot starts over every time. The account (stash, unlocks) is the one you have. | local: only you |
| `export <name> [file]` | Writes a snapshot into one file, to read on another machine. Without a file: <name>.snapshot.json in the game's user folder. | local: only you |
| `import <file> [name]` | Reads an exported file as a snapshot (`snapshot load` plays it). A path, or a file in the game's user folder. A file this build can't load is refused. | local: only you |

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
| `waitfor <clear\|boss\|noboss\|alive\|welcome> [seconds]` | In a script: waits until something is so. clear: no enemy stands; boss / noboss: a boss fight runs / doesn't; alive: you do; welcome: the server answered. Gives up after 30 s unless told otherwise. | local: only you |

<!-- /commands -->
