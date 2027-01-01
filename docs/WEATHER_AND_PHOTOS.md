# Weather and photos

## The weather underground

Rain off the roofs, spores, falling ash, rolling mist, glass dust, draughts. It comes and goes with the world's clock, so everybody
in a world sees the same at the same time. Looks and sound only: no combat rule knows of it, and nothing is sent or saved.

| Kind | What it is | At home in |
| --- | --- | --- |
| Rain | drops from real roofs to real floors, heavier in curtains; splashes, rings on water, wet steps | the ruins, the Slackwater, some of Glimmerdeep |
| Spores | soft clumps that turn and glow a little | the ruins, now and then the Slackwater |
| Ash | grey-brown flakes, a few with a glowing edge, in drifts; a line of it on the floors | the Cinderworks |
| Mist | banks that roll through, high up and along the floors | everywhere but most of the Cinderworks |
| Glass | small slivers that turn and take the lamps' colours | Glimmerdeep, the Plumbless |
| Draught | torn streaks, dust along the floors; plants and hanging lamps lean. Always one way in a zone | the Galewell, the Cinderworks, the Plumbless |

Each also tints its region a little, so that a zone in weather looks different at a glance. The numbers are held down by the
contrast check: behind who is to be seen there is no room for a paler distance.

### Which one, when

`logic/weather.rs`, a pure function of the world's code, the zone and the shared clock (`econ::cycle_clock`):

- Time is cut into slots of five minutes, with a phase for each zone. A hash of its own (the same on every machine, not
  std's) draws one kind for each from the region's mix in `godot/data/weather.json`.
- A kind drawn twice running makes a pause: the second slot is clear. With that it is still and clear about half the time.
- Six seconds to go, six to come: at a change there is nothing for a moment. A clock a second off is hardly seen. Where a server's
  welcome comes late it eases in over a second and a half.
- Always calm: zones with a boss of their own, Trials, the lowest landing, lodgings. Rooms of the Sounding have their region's mix.
- While a boss or a mini-boss fights, less than a third of it is left.

`weather.json` names mixes per region, per zone where one differs, and a `default` for every other region: a new one works
without an entry. `kinds` holds what each does to the air of its region (`Push`: so much more mist, haze, shade; factors on tones).

### How it is drawn

- What it does to mist, haze and colours goes into the passes the air has anyway ([ATMOSPHERE.md](ATMOSPHERE.md)); far drops
  and flakes are one more texture in the pass behind the rock. No pass is added.
- What falls near by is `nodes/weather.rs` (`WeatherLife`): pixels and small flat shapes behind the characters, worked out each
  frame from the air's clock and from places in the world. Nothing is kept, nothing outside the view is worked on, nothing falls through rock
  or shows in a secret place.
- It stays off the roofs, for what hangs there may hide, and the air must not clear for it.
- It thins out round whatever the air clears for: players, foes that show themselves, shots, loot, thorns, chests. "Dim the background" and
  high contrast thin it further, darkness puts it out.
- Its tones come from the region's look, so it suits a new one.

### Settings

*Graphics > Weather*, also on *Access > Seeing* ([SETTINGS.md](SETTINGS.md)): **Full**; **Light**: single drops and flakes and the
tint, no mist that rolls, no shapes; **Off**: none, and silent. It needs the atmosphere: none without it, at most Light with a
reduced one. With the calm picture or without ambient effects nothing falls or drifts; a part of the tint (`light`) and the sound stay.

### Sound

A loop for each kind over the region's bed, as loud as the weather is strong, on the Ambience volume; mist is a low breath, spores a shimmer that is hardly there.
They are made with ElevenLabs and layered by `tools/audiogen/build_weather.py` ([ASSETS.md](ASSETS.md)). It tells nothing, so there is no caption.

### Trying it

- `--weather=rain` or `--weather=mist:0.5`: that one for this run, in every zone but the Trials; `--weather-slot=SECONDS`: shorter slots.
- Console: `weather`, `weather ash 0.7`, `weather setting`; `atmosphere reload` reads `weather.json` anew too.
- Log: `[weather] zone=rootwound kind=rain next=clear in=143 level=Full` on entering a zone and at a change. The world's code is never in it: it lets people in.
  `[weather] now kind=rain show=Light strength=1.00 loops=[rain] paused` whenever what is shown and heard has changed (`paused`: behind a menu that
  stops a solo game, where a changed setting is followed at once).
- `scripts/contrast_weather.sh`: whether anything is harder to see, in every zone with every kind it can have, at full strength
  ([DEVELOPMENT.md](DEVELOPMENT.md#does-the-air-hide-anything)). Run it after any change to the numbers.
- Smoke stages `weather`, `weather-coop`, `contrast`. Cost: [PERFORMANCE.md](PERFORMANCE.md#the-weather).

## Photo mode

A free camera and a few choices for a picture, which is saved as it is seen. **H**, or *Photo mode* beside *Help* in the
pause menu. Keys, gamepad and mouse: [CONTROLS.md](CONTROLS.md#photo-mode).

Alone, the game stands still as it does behind the pause menu; the air, the lights and the weather go on. In a shared
world everything goes on ("The world keeps running!"), one's own character stands, and photo mode closes by itself, with one
line saying why, when they are hit or fall, a friend goes down, somebody asks for a trade or a duel, a boss fight begins,
a Lantern Trial begins, the zone changes or the connection breaks. It doesn't open while down, in a duel, on the way to another zone,
in talk, a trade or another window, with a trial's lantern in hand, in a shared world while a Lantern Trial runs (for everybody in it: nobody scouts
the course for the others), within 6 s of a blow, or with the developer tools'
free camera or debug view on (`hud off` stays off afterwards).

### What can be chosen

| Row | Values |
| --- | --- |
| Look | Plain, Lamplight, Cold deep, Faded print, Ink, Dusk rose, Old copper, Open sky: each colour toned by itself, no blur and no grain |
| Frame | None, Thin line, Wide bars, Paper card and Punched ticket (with the place's name), Lantern corners |
| Size | 640 x 360, 1920 x 1080 (at first), 3840 x 2160 |
| Pose, Moment | As you stand; the emotes' poses, aiming (with a ranged weapon or a focus), striking, running...; which picture of it |
| Facing, Emote | left or right; one of the emotes over the head |
| Weather, Strength | as it is, or any kind there is, at 25 to 100 % |
| Names, marks | names, health bars, quest marks, pings, the marker over you; hidden at first |
| Others, Companion | other players with all that is theirs (only if somebody is there); one's own companion |
| Zoom | 1x to 4x |

Look, frame and size are remembered (`photo` in the settings file). Damage numbers, bubbles, prompts, the HUD and the page are in
no photo. Without the others their shots, casts, wisps, notes, pings and
the light of their blows go too; what isn't kept by owner stays: status marks on foes, a foe's own death, rings and posts of a duel.
All of it is on one's own screen only; friends see a pose if it is one of the emotes', as if it had been chosen on the wheel.

### The picture

The world's view (640x360) goes through the look's shader (`godot/shaders/photo.gdshader`) into a view of its own, with the frame over it
(`nodes/photo.rs`). The screen shows that view in place of the world, and the file is what is in it, each pixel enlarged to 1x1, 3x3 or
6x6: what one sees is what is saved. Zoom enlarges the middle of the view by a whole number, so a pixel of the game is always a block of whole pixels.

The file is `lanterns_below_<date>_<time>.png` (`_2`, `_3`... in the same second; no file is ever written over) in *Lanterns Below* in the system's
pictures folder, else in `photos` in the game's data folder; the page says which folder and file (*Saved: Pictures / Lanterns Below / ...*, read aloud without the file's name), and *Open folder* shows it. It has no text and no names in it but those one can see.
The log has the file's name and the kind of folder, not the path. It is packed on a thread of its own. How it went is said wherever
the player is by then, a failure on the title screen too; quitting waits 10 s at most for it.

### What it doesn't show

The middle of the picture stays within 240 x 135 px of the usual view's, and the picture inside the zone. Pockets of open air in reach of
the camera that have no way to the player through open air (closed gates and secret walls are walls), and of which nothing was in the
usual view, are drawn as solid rock, with their light and whoever stands in them (`logic/photo/veil.rs`,
`zone_view::lay_veil`). Tested on every zone.

### In the code

Rules: `logic/photo/` (`mod.rs` choices, camera, opening and closing; `keys.rs`; `veil.rs`; `frames.rs`; `file.rs`). The mode: `nodes/game/photo.rs`, its page:
`photo_page.rs`. It hardly changes anything: the world view leaves out parts by the bits in `display::part`, the rig holds the pose
(`AppearanceRig::set_photo`), the weather is `weather::set_picture`. `Game::photo_close` takes all of it back, whatever ends it.

- **The keys** are read by themselves (`hands::is_down`), and no action is heard meanwhile (`prefs::blank_for_photo`, the same blank input
  map as under the developer tools): whatever asks for an action, now or later, gets nothing. The game has its input back when the
  keys that did something here are up, after 1 s at the latest.
- **A panic** in the middle of it leaves nothing behind: what needs no session is put back by `Open`'s `Drop`.
- **A new name or mark in the world** gets `set_visibility_layer(part::NAMES)`; a number or bubble that belongs in no photo `part::NEVER`; what hangs
  on another player's node goes with it. An effect that another player starts is made while `fx::by_other(true)` lives
  (events from players do that by themselves), what is refilled every tick asks `display::shows_others()`.
- **A new look** is a row in `GRADES`, **a new frame** a case of `Frame::paint` (whole pixels, the middle free), **a new pose** a row in `POSES`.

Tests: smoke stages `photo`, `photo-pad`, `photo-folder`, `photo-coop` (they compare the log's `[photo] before` and `[photo] after`), the UI tour's `photo_*`.
