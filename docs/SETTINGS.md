# Settings

Every option of **Settings** (title screen, or the pause menu in play), what it does, where it is
stored and how it is checked. All of them apply at once, are saved to `user://settings.json`
(`settings_<profile>.json` with `--profile=`), load with defaults from older files (every field
is `#[serde(default)]`; `logic/prefs.rs` tests and `tests/save_compat.rs` cover old files),
work with keyboard, gamepad and mouse, appear in the UI tour (`--ui-tour`) and are set with
real input and checked after a restart by the smoke stage `options` (`comfort-settings` for
the older Gameplay options).

Code: `logic/prefs.rs` (the settings, engine-free), `nodes/prefs.rs` (load, apply, save),
`nodes/game/settings.rs` (the screen), `nodes/display.rs` + `logic/display.rs` (window, world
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
first-time hints (unchanged; see [UI.md](UI.md)).

**Developer tools** (`dev.tools`, On / Off, default On): the developer menu (F1) and console (~),
[DEVTOOLS.md](DEVTOOLS.md). Off: their keys do nothing, the pause menu has no entry for them and
commands are refused. `--no-dev-tools` turns them off for one run whatever this says. Set with
real input by the smoke stage `dev-ui`.

## Audio (`audio`, `music`)

A volume per bus; *Players' music* is other players' instruments. **Others' instruments** (On / Off), **Beat
pulse** (On / Off: the knock of the shared beat, the lamps stay) and the muted players are
`music.others`, `music.pulse`, `music.muted` ([INSTRUMENTS.md](INSTRUMENTS.md#courtesy)).

## Access (`access`; status colours and revive stay in `gameplay` for old files)

| Option | Values | Notes |
| --- | --- | --- |
| High contrast | Off / On | Opaque dark panels, HUD strips, toasts, hints and name plates; white body text, brighter secondary text and status colours; a thick gold focus ring; panel borders a step below the text so they never read as text; the wind-up and stun rims of enemies are wider and steady, with a dark edge. Fixed text colours set in code are swapped as controls are created (`theme::adapt_tree`). |
| Text size | Normal / Large | The 7x10 pixel font (`tools/artgen/redraw/ui_font.py`, `pixel_font_large*`) for body text: dialogue, the quest tracker, toasts, hints, captions, the feed, tooltips and every description box. Dense rows (inventory slots, the controls table, station lists, the map) keep the 5x7 font; the feed keeps to a lower box. |
| Status colours | Green / red, Blue / orange | Every good / bad state; also the lodgings edit ghost and cursor. States always carry a word or shape too (`OK` / `NO`, `DOWN`, thicker urgent tethers in the Tethered Hall). |
| Sound captions | Off / On | Subtitle lines for important cues (`logic/captions.rs`): a boss winding up (`[The Lantern Colossus winds up: slam]`), boss roars, a friend going down or calling for help, the trial bell, tethers snapping, world event horns and results, the low-health heartbeat, players joining / leaving, trade requests; `<` / `>` when the sound is off to one side. Three lines at most, 3 s each, above the interaction prompt. |
| Revive | Hold / Tap to toggle | Prompts and toasts say "Tap" or "Hold" to match. |
| Fishing reel | Hold / Tap to toggle | Tap Slash to start reeling, tap again to stop; the prompt says so. |

Hold-and-mash audit: nothing in the game needs mashing. Held inputs: reviving (toggle above),
the fishing reel (toggle above), the ping wheel (a tap pings without it), jump height and the
charged class special (held by design: the hold is the skill). Hearthmend starts with a tap.

## Controls (`input`, `controls`)

| Option | Values | Notes |
| --- | --- | --- |
| Stick dead zone | 5-60 % (default 30 %) | Every stick action's dead zone in the input map. |
| Vibration | 0-100 % (default 60 %) | Rumble on every camera kick (hits taken, big impacts); a short buzz when the slider moves. |
| Bindings | three keys, two pad inputs per action | Every gameplay action; conflicts swap; reset one or all ([CONTROLS.md](CONTROLS.md#rebinding)). |

Prompts show the current binding everywhere (`prefs::key_label`, `glyphs::prompt_row`); the
world map's close line, the menu footers' close key and the Hearthmend line of the kit summary
now do too; on a gamepad the bar and Hearthmend read as the ability modifier plus a face
button (`[LT+X]`). Menu navigation (arrows / Enter / Esc, D-pad / A / B, Page Up / Down, LB /
RB) is fixed.

## What could not be checked here

The build machine has no GPU and no display: fullscreen and exclusive modes, vsync, screen
choice and real frame pacing are applied defensively (only screens that exist, windowed
before moving screens, the log line `[settings] video applied: ...` says what the display
server reports back) but were only exercised headless (the values are logged and the frame
cap read back) and under xvfb with software OpenGL (windowed sizes, letterbox, fit filters,
UI scale: screenshots in `coop-action-rpg-previews/options/`).
