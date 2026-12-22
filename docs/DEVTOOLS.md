# Developer tools

Two ways to the same commands: a menu to pick from and a console to type into. Everything the
menu does is a command line it shows, so what was found by clicking can be typed, bound to a key
or put in a script. **Settings -> Gameplay -> Developer tools** switches both off (On by default);
`--no-dev-tools` does so for one run.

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

## Commands

<!-- commands: generated, do not edit -->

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
