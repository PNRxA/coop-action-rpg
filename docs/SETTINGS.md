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
| Atmosphere (mist, light shafts, shade between the lamps, drifting shapes, swaying plants) | Off | Reduced | Full |
| Weather (rain, spores, ash, rolling mist, glass dust, draughts) | Off | Light | Full |

Changing any one makes the preset *Custom*. All apply live (lights and ambient particles on the
next frame, the backdrop and rock detail by hiding their layers, particles on the next burst).
Lights cast no shadows and there are no post effects (bloom, glow) in the game, so there is no
option for them. Screen shake (0-150 %) stays on the Gameplay tab with the other comfort
options; presets do not touch it. Costs per preset: [PERFORMANCE.md](PERFORMANCE.md#graphics-presets).
`--graphics=low|medium|high` sets a preset for one run without saving (perf scenes),
`--atmosphere=off|reduced|full` the atmosphere alone.

**Atmosphere.** Off: the look without it. Reduced: colours and lamps, no moving mist, dust or insects.
In effect (`prefs::atmosphere()`) it is Off without lighting and at most Reduced with the calm picture;
without ambient effects or with the calm picture all of it stands still (`prefs::atmosphere_moves()`).
Its default is the value the presets have with the lighting in use. In a file from before it, it is that of the preset.
The same setting is on the Access page.

**Weather** ([WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md)). Light: single drops and flakes and a tint. Off: none, and silent. In effect
(`prefs::weather()`) it is Off without atmosphere and at most Light with a reduced one; what falls or drifts goes with ambient effects and the
calm picture, tint and sound stay. A file from before it has its preset's, or Off where the atmosphere was off. Also on the Access page.

## Gameplay (`gameplay`)

Screen shake, hit-stop, flashes, damage numbers, chat bubbles, button prompts, quest tracker,
first-time hints (see [UI.md](UI.md)).
*Requests from players* (`trade_requests`, `duel_requests`; Trades and duels / Only trades / Only duels / None, default the first): what friends may ask you
face to face. Who asks for something else reads that you don't want to, and nothing shows on your screen ([DUELS.md](DUELS.md)).

**Playing with friends** (`online`, [HOST_ONLINE.md](HOST_ONLINE.md)):

| Option | Values | Notes |
| --- | --- | --- |
| Words on others' lamps (`hide_lamp_words`) | Shown / Hidden | What other players wrote on [their lamps](OWN_LAMPS.md). One player's words and name can be hidden at any lamp of theirs (`hidden_keepers`); *Players hidden on lamps* shows them again. |
| Hide code (`hide_code`) | Off / On | The code of the world you host is shown as `****-****` everywhere; copying gives it all the same. Also a button in the host's window; here it can be set before there is a code. Not there without an online server. |
| Online server (`server`) | text | Empty: the one the build was given. `off`: none, then hosting online and joining with a code are not offered. `LILYPAD_SERVER` in the environment comes first. |

Elsewhere: *Hide my IP address (slower)*, a box on the page *Host online* (`hide_hosting`) and another one on *Join with code* (`hide_joining`), both off; a file with the older `hide_address` on counts for both. In the host's window: friends at most (`seats`, 7, 1 to 31). Not options: `goods_told`, `servers` (codes of dedicated servers with the servers' keys, to notice another one; the last 50). The rows are on the
Gameplay page and not in the table of the Access page, for they are not about access. Smoke stages `relayed`, `hide-address`, `hide-rejoin`, `online-unset`.

**Developer tools** (`dev.tools`, On / Off, default On): the developer menu (F1) and console (~),
[DEVTOOLS.md](DEVTOOLS.md). Off: their keys do nothing, the pause menu has no entry for them and
commands are refused. `--no-dev-tools` turns them off for one run whatever this says. Set with
real input by the smoke stage `dev-ui`.

## Audio (`audio`, `music`)

A volume per bus; *Players' music* is other players' instruments. **Others' instruments** (On / Off), **Beat
pulse** (On / Off: the knock of the shared beat, the lamps stay) and the muted players are
`music.others`, `music.pulse`, `music.muted` ([INSTRUMENTS.md](INSTRUMENTS.md#courtesy)).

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
and hit-stop (`gameplay`), atmosphere and weather (`graphics`). Options that are on another page too (UI scale on Video; shake, flashes,
hit-stop on Gameplay; atmosphere and weather on Graphics; the layouts on Controls) are the same setting shown twice.

### Quick start

| Preset | Turns on |
| --- | --- |
| Easier to see | High contrast, text size Large, blue / orange, outlines (you white, foes orange, hazards magenta), background 50 % darker, atmosphere Off (its shade hides people and foes too), weather Off, the marker |
| Playing without sound | Captions for all, sounds as signs |
| Easier to read | Text size Large, plain typeface, messages 200 % |
| Read to me | Read aloud, messages 200 % |
| Easier on the hands | Hold to keep attacking, keep running, full jumps, tap in place of every hold |
| More time to react | Damage and hazards 50 %, timing 200 %, wind-ups 150 %, aim help Strong |
| Calm picture | Calm picture, limit flashing |

A preset reads On when all of its options are at least as strong as it sets them. On never weakens a
stronger choice (Largest text, messages 300 %, damage 10 %, an outline colour of your own). Off puts what it
set back to the defaults; a value that differs from the preset's was the player's and stays, and so does
what another preset that is on wants too. "Reset page" on Quick start puts back every option any preset sets.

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
| Atmosphere | Full / Reduced / Off | As on [Graphics](#graphics-graphics-plus-videolighting). Here because mist and shade cover what one looks for; what moves in it goes with *Calm picture*. |
| Weather | Full / Light / Off | As on Graphics: what falls and drifts before one's eyes, and its sound. |
| Show where I am | Off / On | An arrow over your character. |
| **Hearing** | | |
| Sound captions | Off / Important / All | Up to three lines that say who, what and where from the player (`[Stonehorn: charge, left]`), 3 s times *Messages stay*. Important: bosses, bells, calls, events, low health. All: also ordinary foes' wind-ups, shots from out of sight, hazards, finds, doors, the checks of the trades, and one line when somebody near starts to play an instrument (`[music: a whistle, left]`; again only after 20 s of silence or with another instrument). The same cue counts up (`x2`); a full strip drops the least important. It goes where the HUD leaves room, never in the middle of the view, and over the menus in co-op. Which sounds: `logic/sounds.rs` ([ASSETS.md](ASSETS.md#what-sounds-tell)). |
| Sounds as signs | Off / On | A sign at the edge of the view points to what is out of sight: a boss, a friend who is down or calls, a foe winding up, a shot on its way, a bell, a hazard; each a shape of its own, steady with *Calm picture*. Off, only blows and shots from out of view that are meant for oneself have theirs (everybody does) (`logic/sound_signs.rs`). |
| Warnings (under Audio) | 0 to 100 % (90 %) | The volume of dangers and calls for help, apart from the effects. With a settings file from before it, each warning follows the slider it always did (Effects, for the calls of friends UI) until this one is moved. |
| Mono sound | Off / On | The same in both ears: an effect on the Master bus that is only there while it is on. |
| **Reading** | | |
| Plain typeface | Off / On | Smooth letters in place of the pixel ones; needs 1280x720. |
| Messages stay | 100 / 150 / 200 / 300 % | Everything that goes by itself: feed, chat and bubbles, toasts, quest, boss and zone banners, tips, barks, event and trial results, captions, and the time until the quest tracker folds (`notices::secs`). |
| Read aloud, Reading speed | Off / On, 50 to 300 % (100 %) | The system's voice reads the control in focus with its value and its explanation, what an arrow changed, screen titles, dialogue and its choices, tips, messages, banners, prompts, low health, what a station answers, an invitation to trade and what the other one offers, joining a server and why it failed (`nodes/speech.rs`). Closing a dialogue or a sign ends its text. Its volume is under Audio, *Listen* says one sentence. Silent where there is no voice (Linux needs speech-dispatcher); with a screen reader running the menus are left to that. `--speech-log` writes what would be said. |
| **Hands** | | In full: [CONTROLS.md](CONTROLS.md#taps-in-place-of-holds). |
| Layout of the keys, of the pad | Standard / Left hand / Right hand (pad: left half, right half) | Sets every binding of that device ([CONTROLS.md](CONTROLS.md#playing-with-one-hand)) and turns on what "Easier on the hands" does. Bindings of your own stay among the choices ("Your own") until the game is closed; "Reset page" leaves them alone. |
| Hold to keep attacking | Off / On | Attack repeats while held; the special is on *Charged attack* then. |
| Keep running | Off / On | A tap of a direction runs on until the next one, Down, a blow or spikes right ahead. |
| Jump | Hold for higher / Always full | |
| Aim, Ability modifier, Ping wheel, Revive, Fishing reel | Hold / Tap to toggle | Prompts and toasts say "Tap" or "Hold" to match. Revive goes for invitations to trade or duel too (two taps, the second once the button is full). With Ability modifier on Tap, Sharp and the octave buttons of an instrument stay on until tapped again. |
| **Assist** | | Only you; rewards stay the same; nobody is told. In full: [GAMEPLAY.md](GAMEPLAY.md#assist-options). |
| Damage taken | 100 / 75 / 50 / 25 / 10 % | What blows cost you. |
| Hazards and falls | 100 / 50 / 0 % | At 0 % you are still put back on safe ground. |
| Time to react | 100 / 150 / 200 / 300 % | Your own dodge and deflect windows, late jumps, the checks of the trades. |
| Foes' wind-ups | 100 / 125 / 150 % | While nobody else is in the zone. |
| Aim help | Normal / Strong / Off | How far shots and casts are drawn to the foe aimed at. |
| **Motion, light** | | |
| Calm picture | Off / On | No shake, hit-stop, flashes, pulsing, flicker or drift (`prefs::calm()`). |
| Limit flashing | Off / On | At most two flashes in any second (`logic/flash.rs`); what blinks faster than twice a second holds still (`prefs::steady_fast`). |
| Screen shake | 100 % (0 to 150 %) | As on Gameplay. |
| Flashes, Hit-stop | 100 % (0 to 100 %) | As on Gameplay. |

Nothing in the game needs mashing, and every hold has a tap in its place (the charged attack has a
button of its own, *Charged attack*). Hearthmend starts with a tap.

**First launch.** A fresh install (no settings file) shows the presets once before the title, in large
letters: *Continue* has the focus, so one press (or Esc / B) leaves; *More options* opens this page.
Then `access.asked` is saved. Files from before the option count as asked. The flags that start a
session or a test, and `--no-access-step`, skip it; `scripts/smoke.sh` passes that flag to every client
but those of the stage `first-launch`.

### Seeing, motion and light: what each option does

| Option | Values | Notes |
| --- | --- | --- |
| Calm picture (`calm`) | Off / On | Shake, hit-stop and hit flashes 0, no light pops, no ambient motes, lamp flicker, water ripple, drifting fog or title motes, the far backdrop only, atmosphere at most Reduced and still. Everything that blinks or pulses is steady: low-health edge, charge and status tints, the hurt character (half see-through instead of blinking), aim lines, wards, gust streaks, level-up lines, tethers. Slash arcs, hit stars and deaths are pale. Whatever a blink said is still said: by a tint, a line, a word. |
| Limit flashing (`flash_limit`) | Off / On | Hit flashes, light pops and large bursts ask `logic/flash.rs`: two bursts in any second over the view, what lights up within 50 ms is one. Later ones keep 12 % of their strength (bursts of abilities and foes' blasts 35 %, so that their reach shows; an area that stays comes up to full strength in 0.6 s). |
| Flashes at 0 %, Screen shake at 0 % | | The same steady marks as the calm picture for all that blinks, and for all that shivers. |
| Outlines (`outline_me`, `outline_foes`, `outline_hazards`) | Off / six colours | One pixel of colour and a dark one around it (`nodes/outline.rs`, the rim shader); two of colour with high contrast. Foes: also bosses, summons, their shots and blasts, the edge of a beam. Hazards: spikes, thorns, steam vents and their steam. During a wind-up or a stun the red or gold rim takes the outline's place. Other players and townspeople get none. |
| Dim the background (`dim_background`) | 0 / 25 / 50 / 75 % | Backdrop, fog, light shafts and back walls; nothing one can stand on, meet or pick up. |
| Show where I am (`marker`) | Off / On | An arrow over the character in the colour of *Outline: you* (else white), over everything in the world and always inside the view; at the top edge it stands under the feet and points up. |
| Text size: Largest (`largest_text`) | | 9x13 letters for body text, tooltips and descriptions. Rows, buttons, names and the map stay. Hint cards keep the large letters when the UI scale is over 100 %. |
| Plain typeface (`plain_font`) | Off / On | The engine's own smooth font (Open Sans) for the whole UI, cut to the room of the pixel font (`logic/typeface.rs`), at the window's resolution. Under 1280x720 the pixel fonts stay; so do names and numbers in the world, which is drawn at 640x360. |

High contrast reaches the world too: outlines that are off are white (you), orange (foes) and magenta
(hazards), the background is dimmed by at least 50 %, water is brighter, banners get a dark band.

Elites keep their health bar up with their kind in a word over it (`Shielded`) while high contrast,
blue / orange status colours or an outline for foes is on; else the bar shows after a hit, without a word.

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
| Layout of the keys, of the pad | see [Access](#every-option) | One for each device; the same setting as under Hands. |
| Bindings | three keys, two pad inputs per action | Every gameplay action; conflicts swap; reset one or all ([CONTROLS.md](CONTROLS.md#rebinding)). |

Prompts show the current binding everywhere (`prefs::key_label`, `glyphs::prompt_row`); the
world map's close line, the menu footers' close key and the Hearthmend line of the kit summary
now do too; on a gamepad the bar and Hearthmend read as the ability modifier plus a face
button (`[LT+X]`). Menu navigation (arrows / Enter / Esc, D-pad / A / B, Page Up / Down, LB /
RB) always works; a one-handed layout adds the keys and buttons in its reach
([CONTROLS.md](CONTROLS.md#menus)).

## Photo mode (`photo`)

No page of its own: photo mode ([WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md#photo-mode)) begins with the look, the frame and the size it was
left with. `grade`, `frame` and `size` are names (`"lamplight"`, `"card"`, `"large"`); one this version doesn't know is the
default. Everything else of a photo is chosen anew each time.

## The audit

What playing the first hour and two bosses with each need in mind showed, worst first. All of it is
fixed unless the last list says otherwise.

1. A moved gamepad button took the ability cast on it along; Dash on A closed every dialogue.
2. A gamepad alone could not type: no world code, so no friend's world.
3. One hand on the keyboard could not move in menus; half a gamepad had no way to confirm or no stick.
4. High contrast stopped at the menus: spikes, water, foes and shots were as dark as before.
5. Ordinary foes' wind-ups and shots from out of sight could only be heard; captions hid under menus, told of
   sounds too far off to hear, and called a Stonehorn a boss.
6. With shake and flashes at 0, ten things still blinked or shook (the hurt player ten times a second).
7. At 150 % captions covered the player and the foe; the prompt covered the companion.
8. No help with timing (the shortest windows are 45 and 100 ms), and holds without a tap in their place.
9. Rarity, "better" and "worse" of a dash cooldown and elites' kinds were told by colour alone.
10. Messages went after 2.5 to 5 s whatever their length.
11. Nothing was spoken, and many buttons had no name; the comfort options were spread over four tabs.

Since then: over 100 % UI scale the view goes that much further down as the quick bar grows (19 px at 150 %,
`feel::room_for_bar`), so the lowest floor of a zone and its spikes stand above the bar; with many zones known
the names on the map with room beside them take larger letters (`world_map::grow_names`: about half of them with every zone known), each covering at most a third
of its own zone; an
invitation to trade waits 20 s times *Messages stay* or *Time to react*, whichever is more, and the one who
asked waits for it.

Still open: the map's marks do not grow, and in its crowded corners names stay small.

## What could not be checked here

The build machine has no GPU and no display: fullscreen and exclusive modes, vsync, screen
choice and real frame pacing are applied defensively (only screens that exist, windowed
before moving screens, the log line `[settings] video applied: ...` says what the display
server reports back) but were only exercised headless (the values are logged and the frame
cap read back) and under xvfb with software OpenGL (windowed sizes, letterbox, fit filters,
UI scale: screenshots in `coop-action-rpg-previews/options/`).

Nobody with a disability has played with these options, no real voice or screen reader was heard (the lines are
checked with `--speech-log`), no real gamepad was held, and the colour-blind pictures are simulations.
