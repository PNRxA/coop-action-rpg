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

## Access (`access`; status colours and revive stay in `gameplay` for old files)

| Option | Values | Notes |
| --- | --- | --- |
| High contrast | Off / On | Opaque dark panels, HUD strips, toasts, hints and name plates; white body text, brighter secondary text and status colours; a thick gold focus ring; panel borders a step below the text so they never read as text; the wind-up and stun rims of enemies are wider and steady, with a dark edge. Fixed text colours set in code are swapped as controls are created (`theme::adapt_tree`). |
| Text size | Normal / Large / Largest | The 7x10 pixel font (`tools/artgen/redraw/ui_font.py`, `pixel_font_large*`; Largest: 9x13) for body text: dialogue, the quest tracker, toasts, hints, captions, the feed, tooltips and every description box. Dense rows (inventory slots, the controls table, station lists, the map) keep the 5x7 font; the feed keeps to a lower box. |
| Status colours | Green / red, Blue / orange | Every good / bad state; also the lodgings edit ghost and cursor. States always carry a word or shape too (`OK` / `NO`, `DOWN`, thicker urgent tethers in the Tethered Hall). |
| Sound captions | Off / On | Subtitle lines for important cues (`logic/captions.rs`): a boss winding up (`[The Lantern Colossus winds up: slam]`), boss roars, a friend going down or calling for help, the trial bell, tethers snapping, world event horns and results, the low-health heartbeat, players joining / leaving, trade requests; `<` / `>` when the sound is off to one side. Three lines at most, 3 s each, above the interaction prompt. |
| Revive | Hold / Tap to toggle | Prompts and toasts say "Tap" or "Hold" to match. |
| Fishing reel | Hold / Tap to toggle | Tap Slash to start reeling, tap again to stop; the prompt says so. |

Hold-and-mash audit: nothing in the game needs mashing. Held inputs: reviving (toggle above),
the fishing reel (toggle above), the ping wheel (a tap pings without it), jump height and the
charged class special (held by design: the hold is the skill). Hearthmend starts with a tap.

### Seeing, motion and light: what each option does

| Option | Values | Notes |
| --- | --- | --- |
| Calm picture (`calm`) | Off / On | Shake, hit-stop and hit flashes 0, no light pops, no ambient motes, lamp flicker, water ripple, drifting fog or title motes, the far backdrop only. Everything that blinks or pulses is steady: low-health edge, charge and status tints, the hurt character (half see-through instead of blinking), aim lines, wards, gust streaks, level-up lines, tethers. Slash arcs, hit stars and deaths are pale. Whatever a blink said is still said: by a tint, a line, a word. |
| Limit flashing (`flash_limit`) | Off / On | Hit flashes, light pops and large bursts ask `logic/flash.rs`: two bursts in any second over the view, what lights up within 50 ms is one. Later ones keep 12 % of their strength (bursts of abilities 35 %, so that their reach shows). |
| Flashes at 0 %, Screen shake at 0 % | | The same steady marks as the calm picture for all that blinks, and for all that shivers. |
| Outlines (`outline_me`, `outline_foes`, `outline_hazards`) | Off / six colours | One pixel of colour and a dark one around it (`nodes/outline.rs`, the rim shader); two of colour with high contrast. Foes: also bosses, summons, their shots and blasts, the edge of a beam. Hazards: spikes, thorns, steam vents and their steam. During a wind-up or a stun the red or gold rim takes the outline's place. Other players and townspeople get none. |
| Dim the background (`dim_background`) | 0 / 25 / 50 / 75 % | Backdrop, fog, light shafts and back walls; nothing one can stand on, meet or pick up. |
| Show where I am (`marker`) | Off / On | An arrow over the character in the colour of *Outline: you* (else white), over everything in the world and always inside the view; at the top edge it stands under the feet and points up. |
| Text size: Largest (`largest_text`) | | 9x13 letters for body text, tooltips and descriptions. Rows, buttons, names and the map stay. Hint cards keep the large letters when the UI scale is over 100 %. |
| Plain typeface (`plain_font`) | Off / On | The engine's own smooth font (Open Sans) for the whole UI, cut to the room of the pixel font (`logic/typeface.rs`), at the window's resolution. Under 1280x720 the pixel fonts stay; so do names and numbers in the world, which is drawn at 640x360. |

High contrast reaches the world too: outlines that are off are white (you), orange (foes) and magenta
(hazards), the background is dimmed by at least 50 %, water is brighter, banners get a dark band.

**Flashes, measured** (`scripts/flash_check.py`, after WCAG 2.3.1: at most 3 a second over a quarter
of any 341x256 window; 45 to 65 s of a fight bot that casts all it has, alone, 30 fps). The 10 %
column is no limit: it also counts moving bodies and scrolling, but it shows the difference.

| Fight | Setting | Worst second, 25 % | Worst second, 10 % | A minute, 10 % |
| --- | --- | --- | --- | --- |
| Lantern Colossus | default / limit / calm | 0.5 / 0.5 / 1.0 | 5.5 / 5.0 / 5.0 | 163 / 121 / 68 |
| Kilnwraith | default / limit / calm | 1.0 / 1.0 / 0.0 | 6.5 / 6.5 / 4.5 | 94 / 73 / 35 |
| Elites, dagger, three area abilities | default / limit / calm | 0.0 / 0.0 / 0.0 | 2.5 / 2.0 / 1.0 | 31 / 22 / 9 |

The default game stays under the limit in all of them. Not measured: a party on one boss. The runs are
not the same fight frame by frame. The check is an approximation, not a certified test.

Checked by the smoke stages `look` (each option in effect, nothing changed by default), `look-flashes`
(the measurement, where there is xvfb) and `ui-audit` (layouts), and `scripts/test_checks.py`.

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
