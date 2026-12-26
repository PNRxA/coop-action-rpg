# Weather and photos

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
