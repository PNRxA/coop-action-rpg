# Settings

Every option of **Settings** (title screen, or the pause menu in play), what it does, where it is
stored and how it is checked. All of them apply at once, are saved to `user://settings.json`
(`settings_<profile>.json` with `--profile=`), load with defaults from older files (every field
is `#[serde(default)]`; `logic/prefs.rs` tests and `tests/save_compat.rs` cover old files),
work with keyboard, gamepad and mouse, appear in the UI tour (`--ui-tour`) and are set with
real input and checked after a restart by the smoke stage `options` (`comfort-settings` for
the older Gameplay options).

Code: `logic/prefs.rs` (the settings, engine-free), `nodes/prefs.rs` (load, apply, save),
`nodes/game/settings.rs` (the screen), `logic/access.rs` + `nodes/game/access_page.rs` (Access), `nodes/display.rs` + `logic/display.rs` (window, world
view, UI scale), `nodes/theme.rs` (larger text, high contrast), `nodes/captions.rs`.

## Video (`video`)

| Option | Values | Notes |
| --- | --- | --- |
| Window mode | Windowed / Fullscreen (borderless) / Exclusive | Asks "Keep these display settings?" and reverts after 10 s without an answer. |
| Screen | Where the window is / Screen 1..N | Only shown with more than one screen. A screen that is gone keeps the current one. Reverts like the mode. |
| Window size | 1x..6x of 640x360 | Windowed only, limited to the screen's usable area. Reverts like the mode. |
| Scaling | Whole pixels / Fit the screen | Whole pixels: the 640x360 world at the largest whole multiple, a border around it. Fit: the largest size that fits, any factor. Reverts like the mode. |
| Fit filter | Sharp bilinear (default) / Nearest | Fit only. Nearest is sharp with uneven pixels; sharp bilinear scales by a whole number, then smooths the remainder (even pixels, a soft one-pixel seam). |
| Vsync | On / Off | `DisplayServer.window_set_vsync_mode`; the log says what the driver accepted. |
| Frame cap | 30 / 60 / 120 / 144 fps / Uncapped | `Engine.max_fps` (works headless too). |
| UI scale | 100 / 125 / 150 % | Needs a window of at least 1280x720 (at 640x360 a non-whole scale turns the 5x7 font to mush); see below. |
| Other players' companions | Show / Hide | Hides them with their names, voices and lights (saved as `gameplay.others_companions`). |

**How the picture is built** (`nodes/display.rs`). The play world is drawn into a 640x360
sub-viewport that shares the root's `World2D` (same physics, same canvas), exactly as Godot's
`viewport` stretch mode drew it before; its texture is shown at a whole-number scale (or fit,
through the filter). Everything else (menus, HUD, windows, prompts) is drawn by the root at the
window's own resolution (`content_scale_factor`), so a grown UI still lands on screen pixels.
16:10, ultrawide and odd sizes keep the world and the UI 16:9 in the middle with a border
(the menu backdrop, darkened, and a panel frame): never stretched. In fit mode the UI keeps to
the largest whole multiple inside the world, so its pixels stay even.

**UI scale.** Each HUD piece, toast, prompt, tracker and non-modal panel is scaled about the
point of the view it hugs (a corner, an edge's middle, the centre), so pieces stacked against
the same edge keep their arrangement; pieces that would collide step down (to the next even
step, at worst 100 %) until nothing that was apart at 100 % overlaps (`logic/display.rs`,
`plan`). Windows of modal screens (menus, stations, settings, map) grow only as far as the
view allows: the full-size ones stay at 100 %, small dialogs (pause, trial bell, door) grow.
125 % at 2x and 150 % at 3x land between screen pixels (some UI pixels a screen pixel wider);
150 % at 2x and 4x, 125 % at 4x are even.

## Graphics (`graphics`, plus `video.lighting`)

| Option | Low | Medium | High (default) |
| --- | --- | --- | --- |
| Lighting (`video.lighting`) | Off (flat, no darkening) | Low (8 lights, no flicker) | High (20 lights) |
| Particles (hits, dust, sparks, title motes) | 25 % | 50 % | 100 % |
| Parallax | far layer only | full | full |
| Ambient effects (biome motes, light flicker) | off | on | on |
| Rock detail (shading, buried features, back walls, floor accents) | off | on | on |

Changing any one makes the preset *Custom*. All apply live (lights and ambient particles on the
next frame, the backdrop and rock detail by hiding their layers, particles on the next burst).
Lights cast no shadows and there are no post effects (bloom, glow) in the game, so there is no
option for them. Screen shake (0-150 %) stays on the Gameplay tab with the other comfort
options; presets do not touch it. Costs per preset: [PERFORMANCE.md](PERFORMANCE.md#graphics-presets).
`--graphics=low|medium|high` sets a preset for one run without saving (perf scenes).

## Gameplay (`gameplay`)

Screen shake, hit-stop, flashes, damage numbers, chat bubbles, button prompts, quest tracker,
first-time hints (see [UI.md](UI.md)).

**Developer tools** (`dev.tools`, On / Off, default On): the developer menu (F1) and console (~),
[DEVTOOLS.md](DEVTOOLS.md). Off: their keys do nothing, the pause menu has no entry for them and
commands are refused. `--no-dev-tools` turns them off for one run whatever this says. Set with
real input by the smoke stage `dev-ui`.

## Access

"Accessibility" on the title screen and in the pause menu opens this page (Back returns to that
button). It is drawn from one table, `logic/access.rs`: `OPTIONS` (id, section, words, help line,
values), `PRESETS` and `Group`; `nodes/game/access_page.rs` draws it. An option added to the table is
on the page, in the log line `[access] in effect: ...` at session start and in the tests; the stage
`access-options` lists what it expects of each and has to be told its value.

The sections stand on the left; the focused one is open. The box under the rows says what the
focused or hovered row does and what its default is. "Reset page" puts the open section back (asks
once). All of it is body text. Seeing has a small scene (you, a foe, spikes) with the outlines, the
dimming and the marker, Hearing a caption, Reading a message that stays as long as messages do.

Saved in `access`, but for: text size and UI scale (`video`), status colours, revive, shake, flashes
and hit-stop (`gameplay`). Options that are on another page too (UI scale on Video; shake, flashes,
hit-stop on Gameplay; the layouts on Controls) are the same setting shown twice.

### Quick start

| Preset | Turns on |
| --- | --- |
| Easier to see | High contrast, text size Large, blue / orange, outlines (you white, foes orange, hazards magenta), background 50 % darker, the marker |
| Playing without sound | Captions for all, sounds as signs |
| Easier to read | Text size Large, plain typeface, messages 200 % |
| Read to me | Read aloud, messages 200 % |
| Easier on the hands | Hold to keep attacking, keep running, full jumps, tap in place of every hold |
| More time to react | Damage and hazards 50 %, timing 200 %, wind-ups 150 %, aim help Strong |
| Calm picture | Calm picture, limit flashing |

A preset reads On when all of its options are as it sets them. Off puts them back to their defaults,
but for those another preset that is on wants too.

### Every option

| Option | Values (default first) | Notes |
| --- | --- | --- |
| **Seeing** | | |
| High contrast | Off / On | Opaque dark panels, HUD strips, toasts, hints and name plates; white body text, brighter secondary text and status colours; a thick gold focus ring; panel borders a step below the text so they never read as text; the wind-up and stun rims of enemies are wider and steady, with a dark edge. Fixed text colours set in code are swapped as controls are created (`theme::adapt_tree`). |
| Text size | Normal / Large / Largest | Body text: dialogue, the quest tracker, toasts, hints, captions, the feed, tooltips, every description box, this page. Dense rows (inventory slots, the controls table, station lists, the map) keep the small font; the feed keeps to a lower box. Also under Reading. |
| UI scale | 100 / 125 / 150 % | As on [Video](#video-video). |
| Status colours | Green / red, Blue / orange | Every good / bad state, the rims of foes winding up or stunned, the lodgings edit ghost and cursor. States always carry a word or shape too (`OK` / `NO`, `DOWN`). |
| Outline: you, foes, hazards | Off / White / Yellow / Cyan / Magenta / Orange / Green | A line around each. |
| Dim the background | 0 / 25 / 50 / 75 % | The scenery behind the ground. |
| Show where I am | Off / On | An arrow over your character. |
| **Hearing** | | |
| Sound captions | Off / Important / All | Lines for important cues (`logic/captions.rs`), with `<` / `>` when the sound is off to one side; All: also what ordinary foes do. |
| Sounds as signs | Off / On | A sign at the edge of the view for dangers out of sight. |
| Mono sound | Off / On | The same in both ears. |
| **Reading** | | |
| Plain typeface | Off / On | Smooth letters in place of the pixel ones; needs 1280x720. |
| Messages stay | 100 / 150 / 200 / 300 % | Everything that goes by itself: feed, chat and bubbles, toasts, quest, boss and zone banners, tips, barks, event and trial results, captions, and the time until the quest tracker folds (`notices::secs`). |
| Read aloud, Reading speed | Off / On, 50 to 300 % (100 %) | The system's voice; *Listen* says one sentence. |
| **Hands** | | In full: [CONTROLS.md](CONTROLS.md#taps-in-place-of-holds). |
| Layout of the keys, of the pad | Standard / Left hand / Right hand (pad: left half, right half) | Sets every binding of that device ([CONTROLS.md](CONTROLS.md#playing-with-one-hand)) and turns on what "Easier on the hands" does. Bindings of your own stay among the choices ("Your own") until the game is closed; "Reset page" leaves them alone. |
| Hold to keep attacking | Off / On | Attack repeats while held; the special is on *Charged attack* then. |
| Keep running | Off / On | A tap of a direction runs on until the next one, Down, a blow or spikes right ahead. |
| Jump | Hold for higher / Always full | |
| Aim, Ability modifier, Ping wheel, Revive, Fishing reel | Hold / Tap to toggle | Prompts and toasts say "Tap" or "Hold" to match. |
| **Assist** | | Only you; rewards stay the same; nobody is told. In full: [GAMEPLAY.md](GAMEPLAY.md#assist-options). |
| Damage taken | 100 / 75 / 50 / 25 / 10 % | What blows cost you. |
| Hazards and falls | 100 / 50 / 0 % | At 0 % you are still put back on safe ground. |
| Time to react | 100 / 150 / 200 / 300 % | Your own dodge and deflect windows, late jumps, the checks of the trades. |
| Foes' wind-ups | 100 / 125 / 150 % | While nobody else is in the zone. |
| Aim help | Normal / Strong / Off | How far shots are drawn to the foe aimed at. |
| **Motion, light** | | |
| Calm picture | Off / On | No shake, hit-stop, flashes, pulsing, flicker or drift (`prefs::calm()`). |
| Limit flashing | Off / On | At most two flashes in any second (`logic/flash.rs`). |
| Screen shake | 100 % (0 to 150 %) | As on Gameplay. |
| Flashes, Hit-stop | 100 % (0 to 100 %) | As on Gameplay. |

Nothing in the game needs mashing, and every hold has a tap in its place (the charged attack has a
button of its own, *Charged attack*). Hearthmend starts with a tap.

**First launch.** A fresh install (no settings file) shows the presets once before the title, in large
letters: *Continue* has the focus, so one press (or Esc / B) leaves; *More options* opens this page.
Then `access.asked` is saved. Files from before the option count as asked. The flags that start a
session or a test, and `--no-access-step`, skip it; `scripts/smoke.sh` passes that flag to every client
but those of the stage `first-launch`.

## Controls (`input`, `controls`)

| Option | Values | Notes |
| --- | --- | --- |
| Stick dead zone | 5-60 % (default 30 %) | Every stick action's dead zone in the input map. |
| Vibration | 0-100 % (default 60 %) | Rumble on every camera kick (hits taken, big impacts); a short buzz when the slider moves. |
| Layout of the keys, of the pad | see [Access](#every-option) | One for each device; the same setting as under Hands. |
| Bindings | three keys, two pad inputs per action | Every gameplay action; conflicts swap; reset one or all ([CONTROLS.md](CONTROLS.md#rebinding)). |

Prompts show the current binding everywhere (`prefs::key_label`, `glyphs::prompt_row`); the
world map's close line, the menu footers' close key and the Hearthmend line of the kit summary
now do too; on a gamepad the bar and Hearthmend read as the ability modifier plus a face
button (`[LT+X]`). Menu navigation (arrows / Enter / Esc, D-pad / A / B, Page Up / Down, LB /
RB) always works; a one-handed layout adds the keys and buttons in its reach
([CONTROLS.md](CONTROLS.md#menus)).

## What could not be checked here

The build machine has no GPU and no display: fullscreen and exclusive modes, vsync, screen
choice and real frame pacing are applied defensively (only screens that exist, windowed
before moving screens, the log line `[settings] video applied: ...` says what the display
server reports back) but were only exercised headless (the values are logged and the frame
cap read back) and under xvfb with software OpenGL (windowed sizes, letterbox, fit filters,
UI scale: screenshots in `coop-action-rpg-previews/options/`).
