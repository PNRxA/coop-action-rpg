# Asset specification

**Status: art style decided — pixel art.** The character / paper-doll section is final and the
code depends on it. Sections marked *suggested* (tiles, enemies, VFX, UI, audio) are the current
plan and may be refined as content is made.

Generated art is produced by a script under `tools/artgen/` (Python + Pillow) and committed into
`godot/assets/`. Audio is generated with the scripts under `tools/audiogen/` and exported to the
paths below.

**Art pass.** The game is being redrawn in one style: the rules are in [ART_STYLE.md](ART_STYLE.md),
the state of every sheet in [ART_PASS.md](ART_PASS.md). Redrawn sheets live in
`tools/artgen/redraw/` and keep the sizes, rows and frame counts described here
(`tools/artgen/layout.json`). Done so far: hub, Mossy Ruins, their six enemies and the Lantern
Colossus.

## Global rendering setup (in `godot/project.godot`)

- Base viewport **640×360**, stretch mode `viewport`, scale mode `integer` (window 1280×720 by
  default → 2×).
- Default canvas texture filter **Nearest**; 2D transform and vertex **pixel snap on**.
- Tiles are **16×16**.
- Import PNGs as plain 2D textures (no mipmaps, no compression beyond lossless). Godot creates a
  `.import` file next to each asset; commit those.

## Folder layout

```
godot/assets/
  characters/
    anim.json                 animation manifest (rows, frame counts, fps, loop)
    cape/cape_01.png …
    hair_back/hair_back_01.png …
    body/body_01.png …
    bottom/bottom_01.png …
    top/top_01.png …
    face/face_01.png …
    hair/hair_01.png …
    headgear/headgear_01.png …
    weapon/weapon_01.png …
  enemies/                    one sheet per enemy kind, e.g. crawler.png
  tiles/                      tilesets (16×16)
  vfx/                        slash arcs, hit sparks, dust, pickups
  ui/                         HUD, item icons, cursors, fonts
  audio/
    sfx/                      short effects (.wav or .ogg)
    music/                    loops (.ogg)
```

`instruments/` holds what players play ([INSTRUMENTS.md](INSTRUMENTS.md)): `held*.png` and `hands.png` (48x48
cells on the doll's anchor, a row per instrument, shown over an existing row of the doll as
`instruments.json` says; hands in the skin's colour), `icons.png`, `notes.png`. Samples:
`audio/instruments/`.

## Paper-doll characters (final)

### Sheet layout

- One PNG **per layer variant**. Each sheet is a grid of **48×48** cells, **6 columns × 33 rows =
  288×1584 px** (the 11 rows below, 11 cosmetic rows: stances, emotes, profession poses, see
  [COSMETICS.md](COSMETICS.md), and 11 ranged rows, see [RANGED.md](RANGED.md)). Unused cells are fully transparent. Character sheets (and their
  `_dye.png` masks) are imported as `Image` resources: the game composes looks on the CPU.
- **Feet anchor** (the character's ground contact point) is pixel **(24, 46)** of every cell.
  Every layer of the same frame must align to that anchor.
- Characters **face right**; the game mirrors horizontally for left.
- Rows are animations in this fixed order (columns = frames, left to right):

| Row | Name | Frames | Default fps | Loops |
| --- | --- | --- | --- | --- |
| 0 | `idle` | 4 | 6 | yes |
| 1 | `run` | 6 | 12 | yes |
| 2 | `jump` | 2 | 10 | no |
| 3 | `fall` | 2 | 10 | yes |
| 4 | `dash` | 2 | 16 | no |
| 5 | `slash_side` | 4 | 16 | no |
| 6 | `slash_up` | 4 | 16 | no |
| 7 | `slash_down` | 4 | 16 | no |
| 8 | `hurt` | 1 | – | no |
| 9 | `death` | 4 | 8 | no (holds last frame) |
| 10 | `wall_slide` | 1 | – | yes |
| 11-21 | `idle_b`, `idle_c`, `sit`, `lean`, `cheer`, `wave`, `dance` (6), `mine`, `forage`, `fish`, `craft` | 4 | 3-10 | yes |
| 22-25 | `aim_side`, `aim_up`, `aim_high`, `aim_down` | 4 | by phase | no |
| 26-30 | `air_side`, `air_up`, `air_high`, `air_down`, `air_low` | 4 | by phase | no |
| 31-32 | `run_aim`, `run_aim_up` | 6 | 12 | yes |

In rows 22-30 the frame is the phase of the shot: 0 raising, 1 full draw (held), 2 loose,
3 follow-through. The far hand holds the bow out along the aim, the near one draws.

Rows 5-7 are the plain slashes: for bare hands, slings and censers, and for any weapon class without moves of its own.

### Weapon moves

A melee class has attack animations of its own in `characters/moves/<class>.pack` (`tools/artgen/moves.py`): one file with
the cells of every layer's variants for that class (the weapons': only its own), each a PNG of 6 columns of 48x48 cells
with the same anchor, `_dye` and `_hair` masks as the base sheets. `anim.json` → `moves` says what is played:

| Row | When |
| --- | --- |
| `side`, `side_b` | the swings of a combo in turn (`side_b` with `back`: from below, the arc is drawn upside down) |
| `finish` | the last swing of a combo and the charged one (without it: the two above go on) |
| `up`, `down` | up- and down-slash |
| `air_side`, `air_side_b`, `air_finish`, `air_up` | the same off the ground (without them: the ground's) |

Each frame has its own time (`secs`); `strike` is the frame of the blow. The simulation hits from the press for 0.12 s, so
the striking frame must show within 0.056 s, as the plain slash's does; frames after the 0.26 s of a swing are only seen
by whoever stands still (a hammer is slow to lift again). When a blow lands earlier, the game jumps to that frame and the
hit-stop holds it. The swing's effect starts with that frame, never before, and goes along with the character
while the blow is live; `lead` is how much of it has happened by then, `off` puts a thrust's in line with the hand. `moves.py` refuses rows that break this and a unit test checks it (`logic/moves.rs`).

A look is composed with the moves of the one class it shows, below the base rows: 4 rows of cells more. Nothing of it
is sent: the receiving game knows the animation state, the weapon shown and each `AttackStarted`, and counts the combo.

To add or change moves: poses in `moves_poses.py`, `moves_preview.py sheet|gif` to look at them, `doll_check.py
--moves=<class>` until nothing shows through, `moves.py <class>` to write the pack. **New outfit parts** are drawn into the
packs by `generate.py characters` like the base sheets; `verify.py` names a part that is missing from one (the game then
shows the plain slashes for that look).

The slash rows draw only the character's pose (arm/weapon); the slash arc itself is a separate
VFX sprite. The attack is active for ~0.12 s of a 0.26 s swing, so the impact pose should be
frames 1–2.

### Layers (back to front)

Round 3 added `hip` (after `top`), split `face` into `face` (eyes), `mouth` and `brows`, and added
`face_acc` (before `hair`); per-variant `_dye.png` masks add secondary / trim dye channels, glow and
pattern coordinates. The table below is the original set; [COSMETICS.md](COSMETICS.md) has the
current format and counts.

| # | Layer | Folder | Driven by | Tint |
| --- | --- | --- | --- | --- |
| 1 | cape | `cape/` | Cape slot / back equipment | cape dye |
| 2 | hair_back | `hair_back/` | Hair slot (same variant number as `hair`) | hair dye |
| 3 | body | `body/` | Body slot | skin tone |
| 4 | bottom | `bottom/` | Bottom slot / leg equipment | bottom dye |
| 5 | top | `top/` | Top slot / body equipment | top dye |
| 6 | face | `face/` | Face slot (eyes, mouth) | face tint (default white = untinted) |
| 7 | hair | `hair/` | Hair slot | hair dye |
| 8 | headgear | `headgear/` | Headgear slot / head equipment | headgear dye |
| 9 | weapon | `weapon/` | Weapon slot / weapon equipment | weapon dye |

- Parts are drawn in **greyscale** (use the full value range; keep a light base so tints read)
  and tinted in-game by **multiplying** with the chosen colour (`self_modulate`). Pixels that must
  keep their own colour (eye whites, metal glints) are a future "detail" layer; avoid them for now.
- `hair_back` is optional per variant: if `hair_back/hair_back_NN.png` doesn't exist, nothing is
  drawn behind the body for that hairstyle.
- Variant files are numbered from **01** with two digits: `<layer>/<layer>_NN.png`. Appearance ids
  in the save/protocol are these numbers (id 1 → `_01`). Ids 0 means "none" for optional slots
  (cape, headgear, hair, top, bottom, weapon). The creator offers every consecutive variant it
  finds on disk.
- Equipment items reference variants by number (see `ITEM_DB` in
  `crates/client/src/logic/items.rs`; item id = slot base + variant, e.g. weapon variant 3 is item
  103). There is one item per planned variant: headgear 1–10, top 1–10, bottom 1–8, cape 1–5,
  weapon 1–8. Weapon variants map to classes: 1 short blade, 2 long blade, 3 hammer, 4 spear,
  5 dagger, 6 axe, 7 staff, 8 scythe, over and over up to 32; from 33 on bow, arbalest, sling — draw
  them to read as that class. Keep variant numbers
  stable once used.
- **Hitbox reference:** the physics body is 10×26 px standing on the anchor; the side slash
  hitbox reaches ~30 px in front, up-slash ~30 px above the head, down-slash ~28 px below the feet.
  Keep the silhouette roughly within those bounds so hits read correctly.

### Minimum set for a first playable look

- body ×2, face ×3, hair ×4 (+ matching hair_back where the style needs it), top ×3, bottom ×3,
  headgear ×3, cape ×3, weapon ×3. These counts match the placeholder catalogue, so the creator
  works identically before and after the art lands.

### `anim.json`

Optional; the game uses the table above if the file is missing. Shape:

```json
{
  "cell": [48, 48],
  "anchor": [24, 46],
  "columns": 6,
  "rows": 11,
  "animations": [
    { "name": "idle", "row": 0, "frames": 4, "fps": 6, "loop": true },
    { "name": "run",  "row": 1, "frames": 6, "fps": 12, "loop": true }
  ]
}
```

`animations` may also be an object keyed by name (`{"idle": {"row": 0, ...}}`). Missing fields
fall back to the table above. Names must match the table.

## Enemies (suggested)

- One sheet per kind at `enemies/<kind>.png`, same convention as characters (cells sized to the
  enemy, rows = `idle`, `move`, `hurt`, `death`, optional `attack`), feet anchor bottom-centre,
  facing right.
- First kind: **crawler** — small ground walker, physics box 20×14 px, suggested cell 32×32,
  anchor (16, 30).
- In game: each kind in `godot/data/enemies.json` names its sheet key (`sprite`) in
  `assets/enemies/enemies.json` and the sheet pixel that sits on the hurtbox's bottom-centre
  (`sprite_feet`; droppers also `sprite_feet_hanging` for the upside-down ceiling rows), so a
  sprite always lines up with its hitbox whatever the sheet's anchor. Animation names per
  archetype: crawler `idle`/`walk`/`windup`/`lunge`/`hurt`/`death`; flyer `hover`/`dive`; turret `idle`/`attack`;
  brute `idle`/`walk`/`windup`/`charge`/`stun`; dropper `cling`/`crawl`/`drop`/`pounce`; boss
  `idle`/`slam`/`volley`/`hurt`/`death`. Effect sheets nested under an entry's `fx` (globs, orbs,
  the slam telegraph/shockwave) are addressable by their own key.
- **Life between the blows** (`crates/sim/src/enemy_ai/life.rs`): rows any foe's sheet may have besides those, shown from
  the replicated state on every screen and never in the way of a wind-up, a blow, an opening or a death: `turn` (drawn
  facing the new way: its first frames look back), `notice`, `settle` (after a blow that leads straight back to walking),
  `<row>_look` (now and then instead of one round of `idle`, `walk`, `hover`..., not in the calm picture), `hurt_back`
  (struck from behind), `flinch` (struck, for those no blow interrupts). A wind-up row with `"last": 0.09` keeps its last
  frame for its last 0.09 s, however long the wind-up is. Sheets redrawn for it are packed (`col`), and keep body, feet
  and box; where a cell grew, `anchor` and `sprite_feet` moved with it:

  | Kind | Cell | Rows (frames) |
  | --- | --- | --- |
  | `shellgrub` | 48x40 | `idle` 6, `walk` 8, `idle_look` 10 (into its shell, out again), `walk_look` 8, `turn` 4, `notice` 4, `windup` 5 (coiled, stone cocked), `lunge` 4, `settle` 4, `hurt` 3, `hurt_back` 3, `death` 8 |
  | `gloam_moth` | 40x40 | `hover` 8, `hover_look` 10 (wipes its eye), `turn` 4, `notice` 4, `windup` 6 (reared, eye on fire), `dive` 4 (by where it goes), `dive_steep` 4, `dive_flat` 4, `recover` 9 (dizzy), `hurt` 3, `hurt_back` 3, `death` 8 |
  | `bloomspitter` | 48x40 | `idle` 8, `idle_look` 11 (a gnat), `turn` 4, `notice` 4, `windup` 6 (throat full), `attack` 9 (the mouth opens on frame 3), `flinch` 3, `death` 9 |
  | `stonehorn` | 64x56 | `idle` 6, `idle_look` 8, `walk` 8, `walk_look` 8 (sniffs), `turn` 5, `notice` 4, `windup` 8 (rears, comes down, scrapes), `charge` 8 (2 to be off in, then a loop of 6), `recover` 6 (skids), `stun` 9 (3 into the wall, then a loop of 6), `shake` 5 (comes to itself), `flinch` 3, `death` 10 |
  | `driplurk` | 48x40 | `cling` 8, `cling_look` 8, `drop_windup` 5 (hanging), `drop` 3 (falling), `settle` 4 (also after a fall), `idle` 5, `walk` 8, `turn` 4, `notice` 4, `windup` 5, `pounce` 4, `climb` 6 (on its thread), `hurt` 3, `hurt_back` 3, `death` 8 |
  | `sparkmite` | 24x24 | `fly` 8, `fly_look` 8 (blows on its coal), `turn` 3, `notice` 4, `windup` 5, `dart` 4 (by where it goes, 1 to be off in, then a loop of 3), `dart_down` 4, `dart_up` 4, `recover` 5 (burnt out), `hurt` 3, `hurt_back` 3, `death` 8 |
  | `hushmote` | 24x24 | `fly` 8, `fly_look` 8 (goes out, all but), `turn` 3, `notice` 4, `windup` 5, `dart` 4 (as the Sparkmite), `dart_down` 4, `dart_up` 4, `recover` 5 (out of breath), `hurt` 3, `hurt_back` 3, `death` 7 |
  | `wicklure` | 72x56 | `disguise` 8, `disguise_look` 9 (peeks both ways), `windup` 7 (creaks back, jaws open), `snap` 5, `recover` 7 (3 to lie down in, then it heaves), `fold` 5 (a lamp again), `hurt` 3, `hurt_back` 3, `death` 10 |
  | `inkcuttle` | 64x56 | `swim` 8, `swim_look` 8 (a wave of colour, tidies its arms), `turn` 4, `notice` 4, `aim` 6, `spit` 7 (a shot every other frame), `recover` 6 (pale, out of breath), `jet_windup` 4, `jet` 4 (1 to be off in, then a loop of 3), `settle` 3 (after the jet), `hurt` 3, `hurt_back` 3, `death` 9 (only the bone is left) |
  | `anvilback` | 64x56 | `idle` 6, `idle_look` 8 (looks round its door), `walk` 8, `walk_look` 8 (over it), `brace` 5 (by how far it has turned), `turn` 3, `notice` 4, `windup` 7 (door and all on its hind legs), `bash` 4, `recover` 8 (the door lies flat), `flinch` 3 (iron rings), `death` 9 |
  | `slagworm` | 64x56 | `burrow` 8, `burrow_look` 8 (breathes out), `rumble` 7 (the mound opens), `erupt` 6, `exposed` 8 (2 to slap down in, then it heaves), `exposed_hit` 2 (struck while it lies there), `dive` 6, `death` 9 (goes cold from the floor up) |
  | `cinderpot` | 48x40 | `idle` 6, `idle_look` 9 (the lid will not keep still), `walk` 8, `turn` 4, `notice` 4, `windup` 6, `attack` 8 (a shot every other frame), `recover` 6 (empty), `hurt` 3, `hurt_back` 3, `death` 9 |
  | `galeshrike` | 64x56 | `glide` 12, `glide_look` 11 (peers down and cries), `turn` 4, `notice` 4, `windup` 6, `rake` 5 (1 to be off in, then it trembles), `recover` 12 (stalls, rows itself up), `hurt` 3, `hurt_back` 3, `death` 9 (the mask falls after it) |
  | `reelhook` | 56x48 | `idle` 6, `idle_look` 9 (tries the point of its hook), `walk` 8, `turn` 4, `notice` 4, `windup` 7 (round its head), `reel` 6 (thrown, then hand over hand), `snap_windup` 5, `bite` 4, `recover` 7, `hurt` 3, `hurt_back` 3, `death` 9 (the line runs out) |
  | `cairnwarden` | 64x56 | `idle` 6, `idle_look` 9 (sets its top stone right), `walk` 8, `brace` 5 (by how far it has turned), `turn` 4, `notice` 4, `windup` 7, `shove` 5, `recover` 7, `recover_hit` 2 (struck while it is open), `flinch` 3, `death` 10 (a cairn again) |
  | `hushpiper` | 56x48 | `idle` 6, `idle_look` 9 (one quiet note), `walk` 8, `turn` 4, `notice` 4, `play_windup` 8 (the notes gather), `play` 4 (and go out), `hush_windup` 5 (the pipe overhead), `hush` 5, `recover` 7, `hurt` 3, `hurt_back` 3, `death` 9 (a last breath through the pipe) |
  | `ballastback` | 56x48 | `idle` 6, `idle_look` 9 (a foot out, sniffing), `walk` 8, `turn` 4, `notice` 4, `tuck` 8, `roll` 6 (2 to be off in, then it spins), `dizzy` 9 (3 to land on its back in, then it paddles), `dizzy_hit` 2, `shake` 5 (back on its feet), `flinch` 3, `death` 9 |
  | `knelljelly` | 56x56 | `drift` 8, `drift_look` 8, `stroke` 8 (one per stroke it swims, by its clock), `turn` 4, `notice` 4, `charge` 8 (fills from the tentacles up), `toll` 5, `recover` 9, `recover_hit` 2, `flinch` 3, `death` 9 |
  | `oarsman` | 76x68 | `idle` 6, `idle_look` 9 (water runs out of him), `walk` 8, `turn` 4, `notice` 4, `sweep_windup` 6, `sweep` 5, `over_windup` 7, `overhead` 5, `settle` 3, `recover` 9 (leans on the oar), `recover_hit` 2, `flinch` 3, `death` 9 (the coat empties) |
  | `ferrymaster` | 76x68 | `idle` 6, `idle_look` 9 (lifts his lamp to look at it), `walk` 8, `turn` 4, `notice` 4, `sweep_windup` 6, `sweep` 5, `over_windup` 7, `overhead` 5, `settle` 3, `recover` 9, `recover_hit` 2, `flinch` 3, `death` 9, `throw_windup` 6, `throw` 4 |
  | `brinechoir` | 64x56 | `idle` 8, `idle_look` 10 (the small one has a tune of its own), `walk` 8, `turn` 4, `notice` 4, `chant` 13 (one after the other comes in), `sing` 6, `puff_windup` 5, `puff` 5, `recover` 6, `hurt` 3, `hurt_back` 3, `death` 9 (they stop one after the other) |
  | `thudkin` | 56x48 | `idle` 6, `idle_look` 10 (tries whether it hangs true), `walk` 8, `turn` 4, `notice` 4, `windup` 6, `leap` 7 (the last frame is the dive), `recover` 11 (stuck by its point, kicks, and is out), `hurt` 3, `hurt_back` 3, `death` 9 (spins like a top) |
  | `glintwing` | 60x56 | `glide` 8, `glide_look` 9 (draws itself out and looks), `turn` 4, `notice` 4, `windup` 9 (click by click), `shoot` 4, `recover` 10 (2 to sink in, then it pants), `hurt` 3, `hurt_back` 3, `death` 9 (falls out of itself, the feathers last) |
  | `lacuna` | 64x56 | `idle` 8, `idle_look` 10 (looks at one of its lights), `walk` 8, `turn` 4 (folds shut and opens the other way), `notice` 4, `fade` 7, `appear` 6, `windup` 6, `reave` 4, `recover` 9, `hurt` 3, `hurt_back` 3, `death` 9 (the hole closes, the lights go up) |
  | `assayer` | 84x76 | `idle` 8, `idle_look` 11 (weighs), `walk` 8, `turn` 4, `notice` 4, `fade` 7, `appear` 6, `windup` 6, `reave` 4, `throw_windup` 8 (the weight once round over its hat), `throw` 5 (the weight leaves on the 3rd), `recover` 9, `recover_hit` 2, `flinch` 3, `death` 10 (what it carried is left) |
  | `lintelhob` | 64x60 | `idle` 6, `idle_look` 9 (heaves the stone higher), `walk` 8, `brace` 5 (by how far it has turned), `turn` 4, `notice` 4, `windup` 7, `stoop` 4, `recover` 11 (the stone slides off and is put back), `recover_hit` 2, `flinch` 3, `death` 9 (the stone stands behind it) |
  | `lodehulk` | 84x76 | `idle` 8, `idle_look` 10 (a fist on its heart), `walk` 8, `turn` 4, `notice` 4, `windup` 9, `press` 5, `recover` 10 (until the heart glows again), `recover_hit` 2, `flinch` 3, `death` 9 (runs down and sets) |
  | `splicer` | 56x52 | `idle` 6, `idle_look` 9 (threads its needle), `walk` 8, `turn` 4, `notice` 4, `windup` 8 (the loop grows), `splice` 5, `settle` 3 (a tug at the line), `recover` 10 (tangled in its own thread), `hurt` 3, `hurt_back` 3, `death` 9 (unwinds) |
  | `cutpurse` | 44x40 | `idle` 8, `idle_look` 9 (bites on a coin), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8 (over its purse), `spent_hit` 2, `gone` 5 (dives into it), `flinch` 3, `death` 8 |
  | `mosswink` | 44x40 | `hidden` 8, `hidden_look` 9 (a crack, both ways), `peek` 4, `idle` 8 (peeking), `act` 6, `bite` 4, `spent` 10 (something in its eye), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 9 (a flower) |
  | `crumbcaller` | 44x40 | `idle` 8, `idle_look` 10 (tries its crust), `walk` 8, `turn` 4, `notice` 4, `act` 6, `call` 5, `settle` 3, `flinch` 3, `death` 9 (the whistle has one note left) |
  | `glasshare` | 44x40 | `idle` 8, `idle_look` 9 (flicks an ear and listens), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8, `spent_hit` 2, `gone` 5 (turns edge on), `flinch` 3, `death` 9 (a line, then all of it) |
  | `stillshard` | 44x40 | `hidden` 8, `hidden_look` 9, `peek` 4, `idle` 8 (peeking), `act` 6 (pulls its spikes wide), `bite` 4, `spent` 10 (pinched its fingers), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 9 (the spikes fall from it) |
  | `tuningtoad` | 44x40 | `idle` 8, `idle_look` 9 (compares), `walk` 8, `turn` 4, `notice` 4, `act` 6, `call` 5, `settle` 3, `flinch` 3, `death` 9 (the fork goes on humming) |
  | `cinderstoat` | 44x40 | `idle` 8, `idle_look` 9 (throws its cog up), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8 (flat out, every breath glowing), `spent_hit` 2, `gone` 5 (rolls up and burns away), `flinch` 3, `death` 9 (the embers go out from the tail on) |
  | `coldcoal` | 44x40 | `hidden` 8 (it sighs), `hidden_look` 9, `peek` 4, `idle` 8 (peeking), `act` 6, `bite` 4, `spent` 10 (coughs), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 9 (falls open) |
  | `ratchethen` | 44x40 | `idle` 8, `idle_look` 9 (runs down and slips on), `walk` 8, `turn` 4, `notice` 4, `act` 6, `call` 5 (an egg with it), `settle` 3, `flinch` 3, `death` 10 (one more egg) |
  | `windhopper` | 44x40 | `idle` 8, `idle_look` 9 (no wind, it fans some), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8 (under its sail), `spent_hit` 2, `gone` 5 (the wind takes it), `flinch` 3, `death` 9 (the sail comes down last) |
  | `prayerleaf` | 44x40 | `hidden` 8, `hidden_look` 9, `peek` 4, `idle` 8 (peeking), `act` 6 (folds itself small), `bite` 4, `spent` 10 (can not get smooth), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 9 (the wind turns a page) |
  | `loftling` | 44x40 | `idle` 8, `idle_look` 9 (looks into its horn), `walk` 8, `turn` 4, `notice` 4, `act` 6, `call` 5, `settle` 3, `flinch` 3, `death` 10 (the horn outlives it) |
  | `brassshrimp` | 44x40 | `idle` 8, `idle_look` 9 (opens its purse, looks, shuts it), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8, `spent_hit` 2, `gone` 5 (backwards, bubbles), `flinch` 3, `death` 9 |
  | `mockpearl` | 44x40 | `hidden` 8, `hidden_look` 9 (the tip of a tongue goes along the crack), `peek` 4, `idle` 8 (peeking), `act` 6, `bite` 4, `spent` 10 (has bitten it), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 9 (the pearl rolls away) |
  | `shoalmother` | 44x40 | `idle` 8, `idle_look` 9 (counts), `walk` 8, `turn` 4, `notice` 4, `act` 6 (the bell laid right back), `call` 5, `settle` 3, `flinch` 3, `death` 9 (the bell, of its own accord) |
  | `strayounce` | 44x40 | `idle` 8, `idle_look` 9 (makes itself heavy), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8 (weighs its ounce again), `spent_hit` 2, `gone` 5 (too light), `flinch` 3, `death` 9 (rings and rolls) |
  | `keyhole` | 44x40 | `hidden` 8, `hidden_look` 9, `peek` 4, `idle` 8 (peeking), `act` 6, `bite` 4, `spent` 10 (holds on until the ringing stops), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 9 (the hands let go) |
  | `threadbare` | 44x40 | `idle` 8, `idle_look` 9 (pulls a thread, sews it up), `walk` 8, `turn` 4, `notice` 4, `act` 6 (winds it round its hand), `call` 5, `settle` 3, `flinch` 3, `death` 9 (comes undone from below) |
  | `silverfish` | 48x32 | `idle` 8, `idle_look` 9 (reads what is in its mouth), `walk` 8, `run` 8, `turn` 4, `startle` 4, `hop` 4, `spent` 8 (flat as a ribbon), `spent_hit` 2, `gone` 5 (down a crack), `flinch` 3, `death` 10 (its page covers it up) |
  | `buttonjar` | 40x40 | `hidden` 8, `hidden_look` 9 (counts), `peek` 4, `idle` 8, `act` 6, `bite` 4, `spent` 10 (one has gone down the wrong way), `spent_hit` 2, `shut` 3, `flinch` 3, `death` 10 (they all roll out) |
  | `dinnergong` | 40x40 | `idle` 8, `idle_look` 9 (tries how it sounds), `walk` 8, `turn` 4, `notice` 4, `act` 6, `call` 5, `settle` 3, `flinch` 3, `death` 13 (spins itself flat; the beater falls on it) |
  | `tollbar` | 80x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `tangle` | 96x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `clapper` | 64x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 11, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `siphon` | 80x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 10 |
  | `eavesdrop` | 64x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `wickweaver` | 64x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 4, `flinch` 3, `death` 13 |
  | `sevenfold` | 64x64 | `rest` 4, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 3, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `echoheron` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 13 |
  | `clutchstone` | 80x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `bare` 8, `flinch` 3, `death` 12 |
  | `snuffer` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `grist` | 80x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `slagwife` | 80x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `wheeze` | 80x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `strongbox` | 64x64 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `gantry` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `kiteabbot` | 80x64 | `rest` 4, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `weathercock` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `cantor` | 64x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 13 |
  | `standard` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `heldbreath` | 96x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 4, `flinch` 3, `death` 11 |
  | `saintnobody` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 14 |
  | `saltwidow` | 64x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `sluicejaw` | 96x64 | `rest` 4, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `bare` 8, `flinch` 3, `death` 13 |
  | `figurehead` | 96x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 11 |
  | `divernought` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `stairwright` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 6, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `upstairs` | 64x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 3, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `linewalker` | 96x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `lean` 8, `flinch` 3, `death` 12 |
  | `deadweight` | 80x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 13 |
  | `tallboy` | 112x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `open` 8, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 13 |
  | `bellpull` | 80x88 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `rung` 4, `flinch` 3, `death` 13 |
  | `wingchair` | 120x80 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `walk` 8, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `shut` 8, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `housemartlet` | 104x88 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 12 |
  | `halfpast` | 96x88 | `rest` 8, `wake` 5, `idle` 8, `idle_look` 9, `turn` 4, `a_windup` 7, `a` 5, `b_windup` 7, `b` 5, `c_windup` 7, `c` 4, `tired` 8, `tired_hit` 2, `rise` 3, `flinch` 3, `death` 13 |

- `enemies/driplurk_glow.png` (added through `tools/artgen/redraw/driplurk.py`, `driplurk_glow` under
  the Driplurk's `fx`): a cyan rim + bright eyes overlay, frame-for-frame with `driplurk.png` (and cut like all of them).
  Any kind gets such an overlay drawn on top automatically if a `<sprite>_glow` sheet exists.
- Act 3 (`tools/artgen/redraw/anvilback.py`, `slagworm.py`, `cinderpot.py`, `sparkmite.py`,
  `kilnwraith.py`): `anvilback` (48x48: `idle`, `walk`, `windup` reared up, slab hauled high,
  `bash`, `recover` slab flat on the floor, `hurt`, `death`), `slagworm` (48x48: `burrow` travelling
  ridge, `rumble` cracking mound, `erupt`, `exposed` on its back, `dive`, `hurt`, `death`),
  `cinderpot` (32x32: `idle`, `walk`, `windup`, `attack`, `hurt`, `death`; fx `cinderpot_bomb`),
  `sparkmite` (16x16, centred: `fly`, `windup`, `dart`, `hurt`, `death`), `kilnwraith` (96x96 boss:
  `idle`, `run`, `crouch`, `dash`, `rise`, `dive`, `perch`, `cast`, `roar`, `hurt`, `death`; fx
  `kilnwraith_bolt`, `kilnwraith_flame` (ground: `shockwave`)). They share the ramps of
  `redraw/cinder_kit.py`. `python3 tools/artgen/boxes.py <kind>` measures how much of a sheet lies
  outside its hurtbox and how much of the box is drawn.
- Act 4 (one module per kind in `tools/artgen/redraw/`): `galeshrike` (48x48: `glide`, `windup`, `rake`,
  `recover`, `hurt`, `death`), `reelhook` (40x40: `idle`, `walk`, `windup`, `reel`, `snap_windup`,
  `bite`, `recover`, `hurt`, `death`; fx `reelhook_hook`), `cairnwarden` (48x48: `idle`, `walk`,
  `windup`, `shove`, `recover`, `hurt`, `death`; fx `cairnwarden_gust` (ground: `roll`)),
  `hushpiper` (40x40: `idle`, `walk`, `play`, `hush`, `recover`, `hurt`, `death`), `hushmote`
  (16x16: `fly`, `windup`, `dart`, `hurt`, `death`), `soughmother` (160x160 boss, anchor (76,
  104), a **packed** sheet (frames row-major in 6 columns, animations carry
  `col` and may wrap rows): per phase (`_2`, `_3` suffixes for phases 2 and 3: whole; torn wings
  and a cracked back; shredded wings, a split belly on a blazing core, orbiting shards) `glide`,
  `bank` / `swoop`, `draw` / `inhale`, `rear` / `beat`, `gather` / `cast` (each attack's telegraph
  row, held on its last frame, then its attack row), `hurt`; plus `rest`, `roar` and an
  8-frame `death` that a boss now plays out before it vanishes (`nodes/enemy.rs`); fx
  `soughmother_lance`, `soughmother_debris`, `soughmother_wave` (ground: `shockwave`)). The
  Galewell look: storm-blue, sandstone and rose bodies with bone and lamp-light accents in front of
  quiet teal air; dark middle tones, because lanterns bleach pale ones.
- Act 5 (`tools/artgen/redraw/tide_foes.py` with the shared kit `artkit.py`; cells may be non-square;
  the last frame of every windup row is meant to be held; deaths end in a settled heap): `wicklure`
  (its `disguise` copies `props/harbour_lamp.png` pixel for pixel in `LAMP_ROWS`), `ballastback`,
  `knelljelly` (centred; fx `knelljelly_ring`), `inkcuttle` (centred; fx `inkcuttle_bolt`,
  `inkcuttle_cloud`), `oarsman` and `ferrymaster` (the same strokes; fx `oarsman_wave`,
  `ferrymaster_lamp`), `brinechoir` (fx `brinechoir_note`, `brinechoir_puff`): cells and rows in
  the table "Life between the blows" above; `falselight` (192x160 boss,
  feet (96, 159), packed in 8 columns: per phase `idle`, `walk`, `pincer_windup` / `pincer`,
  `beam_windup` / `beam`, `hunch` / `lob`, `bellow` / `surge`, `hurt`, phase 3 also
  `scuttle_windup` / `scuttle`, `gather` / `cast`; plus `rest`, `roar`, 8-frame `death`; fx
  `falselight_barnacle` (`fly`, `burst`), `_flare`, `_wave`, `_beam_flash`). Its entry's
  `meta.points` holds the sheet pixel of the lamp per phase (`lamp`, `lamp_2`, `lamp_3`) and for
  the poses that move it (`lamp_beam*`, `lamp_surge*`, `lamp_cast_3`, `lamp_rest`). The look:
  salt-cream shell, verdigris brass, wine shadows, lime-gold drowned light; the glow overlay is
  exactly the three `tide_foes.LIGHT` tones.
- Act 6 (`tools/artgen/redraw/dusk_foes.py`, the boss in `dusk_foes_counterpoise.py`, what they share in
  `dusk_foes_kit.py` on the ramps of `dusk_kit.py`; names, sizes and rules in [PLUMBLESS.md](PLUMBLESS.md); the last
  frame of every windup row is meant to be held): `thudkin` (fx `thudkin_wave`
  (ground: `roll`)), `glintwing` (centred; fx `glintwing_bolt` (`fly`)), `lacuna` (fx `lacuna_ring` (`ring`, on the floor)),
  `assayer` (fx `assayer_weight` (`fly`)), `lintelhob`, `lodehulk` (fx `lodehulk_ring` (`press`, 128 px across, its rim is the
  reach)), `splicer`: cells and rows in the table "Life between the blows" above; `counterpoise` (192x160 boss,
  feet (96, 159), packed in 8 columns: per phase `idle`, `walk`, `pan_windup` / `pan`, `swing_windup` / `swing`,
  `tip_windup` / `tip` (low pan on the facing side), `heave` / `lob`, `hurt`; phases 2 and 3 `gather` / `cast`; phase 3
  `whirl_windup` / `whirl`, folded to under half its height; plus `rest`, `roar`, 8-frame `death`; fx `counterpoise_weight`
  (`fly`, `burst`), `counterpoise_plumb` (`fall`, anchored at its point), `counterpoise_wave` (ground: `shockwave`)). Its
  `meta.points` holds the sheet pixel of the eye: `eye`, `eye_tip` (with `_2`, `_3`), `eye_whirl_3`, `eye_rest`. The look:
  pewter, lead and night slate with plum shadows, one oxblood accent, primrose starlight; the glow overlay is exactly the
  tones in `dusk_foes_kit.GLOWING` (the starlight, and the lit edge of a Lacuna).
- Act 7 (`tools/artgen/redraw/eaves_foes.py`, `eaves_foes_works.py`, the boss in `eaves_foes_caretaker.py`, effects in `eaves_foes_fx.py`, what they share
  in `eaves_foes_kit.py`): `dustkin`, `douser`, `swathe`, `castor`, `pincushion`, `quarterjack`, `caretaker` (192x176). Cells, rows, effect sheets and points are
  tabled in [EAVES.md](EAVES.md#sheets). The look: things of the house in walnut, tin and linen, mostly their two or three darkest tones, because the air is pale; the glow
  overlay is exactly the daylight tones in `eaves_foes_kit.GLOWING`.
- What can be struck of **Old Fathom** ([OLD_FATHOM.md](OLD_FATHOM.md), `tools/artgen/redraw/fathom_foes.py`): `fathom_knot` (64x64), `fathom_snag`
  (64x80, drawn for the right temple: mirror it for the left), `fathom_keeping` (112x96), `fathom_line` (64x64), each with `idle`, `idle_2`,
  `idle_1` (that many windings hold), `hurt`, `death`; and `ravel` (32x32: `idle`, `walk`, `windup`, `hurt`, `death`). Projectiles under
  `fathom_knot`: `fathom_stone` (`fly`, `burst`), `fathom_wreck` (`fly` a chimney pot, `fly_2` a door, `fly_3` a tread, `burst`), `fathom_wave`
  (ground: `shockwave`). The giant itself is no enemy sheet: see "The giant" below.
- The **Kilnwraith** is drawn at boss scale: 96x96 cells, anchor (48, 95), same rows as above
  (`sprite_feet` [48, 95] in `godot/data/enemies.json`; its hurtbox there is 36x64).
- **Emissive overlays**: `enemies.build` derives a `<kind>_glow.png` for every kind without a
  hand-made one (its hot amber/orange and bright cyan pixels, plus cream and white hearts
  surrounded by them, frame-for-frame, listed
  under the kind's `fx`). The game draws it unshaded over the enemy, so eyes, cores and flames
  stay bright under the lighting model. Frames with nothing hot in them may be empty.
  In the file each frame is cut to what is lit and the same picture is kept once (`tools/artgen/glow.py`; 233 MB of
  them had become 34); which piece goes where stands in the entry's `cut`. The game draws a piece on the whole cell,
  with the same corners as the body (`show_frame`, `glow_map.gdshader`), so it falls on the same pixels at any size.

## Lighting and atmosphere (`tools/artgen/redraw/lights.py`, `assets/lights/`)

- `light_s|m|l.png` (96 / 160 / 256 px) and `light_glint.png` (32 px): white radial falloffs
  (alpha) in flat bands with a narrow Bayer-dithered strip at each band edge, drawn at scale 1
  by `PointLight2D`, so light pools read as pixel art. Also used, additive, for light halos and
  the title screen glows.
- `fog_<biome>.png` (640x120, tiles horizontally): the low haze band of the backdrop.
- `shaft.png` (64x240): a slanted god ray, additive, in the backdrop and on the title screen.
- How the game uses them: `crates/client/src/nodes/lighting.rs` (see README, *Lighting*).
- `assets/atmosphere/` (`redraw/atmosphere.py`, `atmosphere_front.py`, `atmosphere_frame.py`, `atmosphere_lamps.py`):
  - `mist.png` (256x128, wraps both ways; data): R wide low fog banks, G small torn wisps. Every
    value is equally common, so a cut at `t` leaves the share `1 - t` of the picture standing.
  - `mist_banks.png` (512x256, wraps both ways; data, values spread like `mist.png`): R big billowing
    banks with clear air between them, G long streaks for storms, torn by a wind to the right.
  - `shafts.png` (512x2, wraps sideways; data, sample rows with nearest): row 0 the profile across
    five light shafts (255 core, 128 edge, 0 dark), row 1 the phase of the nearest shaft, 0-255 = one turn.
  - `front_<biome>_top.png` (1280x110) and `_bottom.png` (1280x80, shapes at most 60 px high): dark
    shapes close to the camera, in front of the play; wrap sideways.
  - `frame_<biome>.png` (640x200): two dark masses of 320x200, left the one for the upper left corner of
    the view, right the one for the upper right; gone 280 px along the top and 180 px down the side.
  - `ash.png`: three 8x8 frames of a tumbling flake. `dust.png`: the same cells, wisps of fluff that sink (the Eaves).
  - `weather.png` (`redraw/atmosphere_weather.py`; 48x108, cells of 12x12, four frames a row; grey, the game tints it): three clumps of
    spores, two flakes of ash, two slivers of glass (much smaller than a pickup), a torn leaf, and plain
    white, from which single pixels are drawn: one texture is one draw call.
  - `weather_far.png` (256x256, wraps both ways; data): what falls far behind the rock. R rain, G flakes and specks, B slivers.
  - `insects.png`: four 8x8 frames of a moth (wings up, half, down, half).
  - `lamps.png` (32x224): cells of 16x32, column 0 hanging (anchor top middle, flame 14 px below it),
    column 1 standing (foot at the bottom middle, flame 20 px above it); rows ruins, crystal, foundry,
    gale, tide, dusk, eaves. Drawn unshaded. Every flame sits in a frame, so it can't pass for a shot or a pickup.
- **Soft light**: lit art has a material with a `light()` function
  (`godot/shaders/soft_light.gdshaderinc`) and the lights use the MIX blend: a light takes a pixel
  towards a ceiling below white, with a shoulder for bright tones, however many lights overlap.
  So draw the full ramp; don't darken art to survive a lantern. The Low graphics preset has no
  lights and shows the sheet's own colours.
- **Rule for new lit sprites in the world**: they need `lighting::soft_material()`
  (`SheetSprite` and the tile layers set it; `lighting::soften(root)` gives it to a whole
  subtree) or the hit-flash shader. With Godot's default material a weak light can darken what a
  stronger one lit. Emissive things use `unshaded_material()` / `additive_material()`.

## Tiles and props (in use)

- `tiles/<biome>_tiles.json` drives the TileSets, collision and autotiling; `props/props.json`
  drives every prop (see [LEVELS.md](LEVELS.md)). `props/lever.png` (floor switch: `off`,
  `pull`, `on`) is the switch of lever-operated gates.
- **Doors** (`redraw/doors.py`): a gate uses `gate_<biome>.png` if props.json has it, else `gate.png`
  (ruins); same cell, rows and collision. `door_surround.png` is the piece of wall behind a door, one
  row per biome (gates) plus `trial` and `lodge` (the hub's doors): scenery without collision, behind
  the terrain, in back wall values. A biome without a row gets none.
- **Signposts, waypoints and shrines** (`redraw/markers.py`): `signpost_<biome>.png` (32x32: `idle`),
  `waypoint_<biome>.png` (32x48: `dormant`, `lit`) and `checkpoint_shrine_<biome>.png` (32x48: `inactive`, `active`)
  for `crystal`, `foundry`, `gale`, `tide`, `dusk` and `eaves`, else the plain sheet (ruins, `redraw/ruins_props.py`); same cell,
  rows, frames and anchor. What must stay in each: the notice, square to the reader, with a few lines of writing
  (no arrow tip, no tail: a sign carries text, not a direction); the cage with the flame in the same place (the light sits there) and the eye rune; the wide bowl of teal fire on two stones, cup rune over eye.
  Crystal: quartz, frost, shards; foundry: iron, brass, soot and ash; gale: worn sandstone, bleached wood, rose cloth (limp until the waypoint or shrine is lit); tide: coral, tarred wood, salt, barnacles, weed;
  dusk: dressed blocks, pewter, a street lamp turned over, plumb bobs that lie slack until the thing is lit;
  eaves: walnut, folded linen, books, a cloth over the lantern that is tied back once it burns. The light
  of a shrine and the gold that swells in a rest lean to the biome: `shrine_glow`, `rest_glow` in `nodes/lighting.rs`.
- **Players' market** (`market_stall.png`, 48x48, `idle` 6 frames, `redraw/hub_furniture.py`): a tarred cabinet of
  lockers with price tags on strings, a great price tag on top, a brass scale on the counter and a lantern on an
  arm. Its light is small and sits at the lantern (`PropLight::Market`): the forge below already lights the boards.
- **Friends' chest** (`friends_chest.png`, 48x40, `closed` 4 frames, `open` 1, `redraw/hub_furniture.py`): a long, low
  sea chest with rope handles and four ribbons in four colours round the lid, each with a name tag. The lid stands
  open while you are at it, like the stash's.
- **Biomes**: `ruins` (Mossy Ruins), `crystal` (Crystal Caverns), `foundry` (Cinderworks:
  soot-black brick under a brass edge plate, slotted iron gratings; decorations as ash tufts and bent
  wire, chains with hooks, slag lumps, furnace lamps, slag blisters, clinker, drip pipes, broken cogs), `gale` (the
  Galewell: plum-grey rock under a bone slab with a frosted sage lip, wind-cut beds at the sides, a dark
  teal back wall; decorations as wind-bent grass, prayer-flag strings, cap rocks,
  teal wind-chime lanterns, rose lichen, wind-glass, frayed ropes, a bird skull; backdrop
  `gale_bg_*` (a wind-carved shaft with daylight from far above, arches, spires, bell towers and rope
  bridges; ink overhangs in front) and props `gust_vane`, `gust_streak`, `updraft_grate`, `updraft_column`,
  `sounding_well`, `windbanner`, `chime_post`, `rope_post` from `tools/artgen/redraw/gale_props.py`), `tide`
  (the Slackwater: calm wine-red coral limestone under a thick dripping lip of cream salt, coral
  heads down the walls, a cold green-black back wall, tarred deck-plank platforms with brass
  ends; decorations as salt-reeds and sea-lavender, hanging kelp, a glass net-float holding a
  drowned light, glowing anemones, cubes of halite, net rags, a fish skull, shells), `dusk` (the Plumbless:
  night-blue masonry in dead straight 8 px courses under a thin even silver-lilac edge, quoins down the
  sides, a cornice of dentils under every ceiling, a plum back wall in the same courses, polished slate slabs in
  pewter shoes as platforms; decorations as sedge that stands bolt upright, plumb lines instead of vines, a slack
  line between staples instead of roots, a pewter star lamp, oxblood wax stubs with pale flames, a splinter of
  star, a stone that floats, trade weights, a carved face lying head-down), `eaves` (the Eaves: walnut beams with a board
  under each, round end grain down the sides, a boarded underside with bent nails, grey dust lying unevenly on every floor,
  bleached upright boarding as the back wall, a plank in two loops of cord as platform; decorations as fluff, a feather, a brush, blind-cords
  with a rag of ticking and a wooden acorn, a cobweb, a candle in a jam jar, birthday candles, a chandelier drop, toy blocks, a thimble, a reel,
  a hobby horse's head).
  All seven share the 8x8 atlas layout (`tools/artgen/tiles.py`); rows 6-7 and the last cells of row 5 are
  the **detail tiles** (`kind: "detail"`, `role`: `shade` levels 1-3, `inlay` with
  `group`/`part`/`depth` for 2x2 and 1x1 buried features, `backwall` levels 1-2, `foreground`)
  plus `debris_1/2` floor clutter.
- **Rock materials**: the redrawn biomes (`redraw/ruins_tiles.py`, `redraw/crystal_tiles.py`,
  `redraw/foundry_tiles.py`) use one flat fill up to every tile border and put the contrast on the edges
  (moss lip, frost lip, worn brass edge plate). The Galewell still comes from `tiles._material`
  (wind-carved strata). The foundry's back wall is
  cool slate so the warm rock and brass read in front of it. `shade_1-3` are flat translucent
  ink (alpha 80/135/185), not dither, so big masses get a dark core and keep their material. `verify.py` checks every biome's sheet, seams, centre
  variants and that each inlay group is complete.
- **Backgrounds**: `backgrounds/foundry_bg_{far,mid,near}.png` from `tools/artgen/redraw/foundry_bg.py`,
  in cool slate: a cavern full of dead kilns and stacks with one thin slag pour as its only light
  (far), a crane, half a blast furnace and a split bellows (mid), black scrap at the edges (near), so
  the warm playfield and enemies pop. Backdrop layers are drawn unshaded and unlit (their values are
  authored); the scene mood tints them.
- **Slackwater drawing**: made to the redraw's standard with the shared `artkit.py` and `backdrop_kit.py` (form
  shading in flat hue-shifted tones, one light from the upper right, the 640-periodic parallax
  canvas). `redraw/tide_tiles.py` draws the tileset; its sheet has a ninth row (`t_alt1-3`, `b_alt1`,
  `l_alt1`, `r_alt1`, `c_alt9-10`): variants with the same neighbours as `t`, `b`, `l`, `r` and
  `c`, which the autotiler picks at random by `centre_weight`, so the lip does not repeat every
  tile. `redraw/tide_backdrop.py` draws `tide_bg_*`: three cave mouths opening on a black sea with a
  drowned harbour's lights; a wreck, a jetty and a leaning lighthouse; nets and kelp.
- **Slackwater props (`tools/artgen/redraw/tide_props.py`)**: `water_surface` (16x8, 6 frames, seamless in
  x; row 2 of the cell is the surface height, repeat it across a basin and fill below it with
  (31,82,70,140) fading to (14,47,42,180)), `water_bubble` (8x8, `rise`), `tide_gauge` (16x64:
  `low`, `turning`, `high`; the light in its tube stands at the foot, climbs, or stands at the
  top), `tide_bell` (16x32, anchor on its post at x 2: `idle`, `ring`), `drowned_light` (16x16),
  decorative `ferry_boat` (96x48), `harbour_lamp` (16x48; the Wicklure's disguise copies it),
  `wreck_rib` and `diving_bell` (48x64), `mooring_post` (16x32), `net_rack` (32x48) and
  `lock_gate_wheel` (32x32: `idle`, `turn`). Resource node rows `pearlstone`, `saltlavender`,
  `black` and `hull` sit below `spent` on their sheets, so older rows never move.
- **Plumbless drawing**: ramps and shared shapes (plumb line, bob, chain, wax seal, star) are in
  `redraw/dusk_kit.py`. `redraw/dusk_tiles.py` draws the tileset, with a ninth row of variants like the
  Slackwater's. Its fill is not flat: bed joints on rows 7 and 15 of every tile, upright joints only inside a tile
  and elsewhere in each variant. `redraw/dusk_bg.py` draws `dusk_bg_*`: an evening that is darkest overhead and has
  its lights below, head-down towns, a bell tower, a stair and a winch-house on lines. Undersides are the
  lit sides there. `fog_dusk` is in `redraw/lights.py`.
- **Plumbless props (`tools/artgen/redraw/dusk_props.py`)**. These hang, like `chain_hoist`: place them in the air
  cell under a ceiling (anchor y 16, the top of the sheet is the top of that cell): `plumb_line` (16x64: `light` slack
  with the lead lolling, `turning` trembling, `heavy` dead straight and longer), `hung_lamp` (16x48, lamp at
  (8,35)), `inverted_door` (32x48), `scale_pan` (48x64), `slab_chain` (16x48, repeats downwards every 48 px). These stand
  on the floor: `turn_chime` (16x32: `idle`, `ring`), `rigger_winch` (48x48), `lead_stack` (32x32), `star_jar` (16x16, star at
  (8,10)). Lamps shine in `fbf2c4`. Resource node rows `starlead`, `duskbell`, `dusk` and `counterweight`
  (`redraw/dusk_nodes.py`) follow the Slackwater's on each sheet.
- **Eaves drawing**: ramps and shared shapes (grain, end grain, pegs, settled dust, folds, buttons, stitches, ticking) are in
  `redraw/eaves_kit.py`. `redraw/eaves_tiles.py` draws the tileset, with a ninth row of variants. Its beams (rows 0-9) and boards
  (11-14) have seams on rows 10 and 15 and one line of grain that crosses every tile border on row 4. `redraw/eaves_bg.py` draws
  `eaves_bg_*`: trusses one behind another to a round window in the far gable, slits of daylight, sheeted furniture as hills, lights
  of the world below between the floorboards; an armchair, washing and a wardrobe on a joist; dark timbers in front. It is the one
  bright backdrop (ART_STYLE.md section 8). Six zones have a middle and a near layer of their own, `eaves_bg_{mid,near}_<zone>.png` from
  `redraw/eaves_rooms_bg.py` (a landmark each: the stairs' balustrade, the rope's drum, collar beams with cages and a nest, trunks and a
  rocking horse, the clock's wheels, the shutter), and see the far roof from elsewhere (`SEEN_FROM` in `nodes/zone_view.rs`). `fog_eaves` is in `redraw/lights.py`.
- **Eaves props (`tools/artgen/redraw/eaves_props.py`)**. `dust_ledge` (16x16, anchor (8,0) = the walk surface, collision the top 6 px):
  the four **columns are parts**, left end, middle, right end, single; the rows are `unlit` (dotted outline), `solid`, `crumble_1` to
  `crumble_4` (the last 1.6 s; backwards the gathering); every stage has an outline of its own. `wakelamp` (24x40, flame at (12,13), light
  `f8e8ac`): `cold`, `lit`, `gutter`, `capped`. `spikes_eaves` has the cell, rows and anchor of `spikes`. On the floor: `sheeted_armchair` (64x64),
  `sheeted_table` (96x48), `hat_stand` (32x64), `loft_trunk` (48x32), `book_stack`, `linen_pile` (32x32), `loft_ladder` (32x96), `great_reel` (48x64),
  `button_pile` (32x16), `jar_of_buttons` (16x24), `broken_toy` (32x24). On a wall: `stopped_clock` (32x48, it says nine), `slatted_hatch` (48x32),
  `nailed_note` (16x16). These hang, like `plumb_line`: `hung_coat` (32x48), `clock_weight` (16x64), `great_rope` (16x48, repeats downwards every 48 px), `pendulum` (32x96), `cobweb_corner` (48x48, the
  left corner; flip it for the right one). Resource node rows `heartwood_beam`, `beeswort`, `rain_bath` and `button_tin`
  (`redraw/eaves_nodes.py`) are the last row of each sheet.
- **Props of the Cinderworks (`tools/artgen/redraw/foundry_props.py`) and its round**: `waypoint` (32x48: `dormant`, `lit`),
  `steam_vent` (16x16: `idle`, `warn`, `blast`) + `steam_column` (16x64, stretched to the vent
  height), `crumble_ledge` (16x16, anchor = walk surface: `solid`, `shake`, `fall`, `gone`,
  `reform`), `conveyor` (16x16 belt in the top half, `run`; flipped for left), decorative
  `furnace` (48x48), `anvil_stack`, `crucible`, `pipe_valve` (32x32) and `chain_hoist` (32x48,
  hangs from the ceiling: the top of the sheet is the top of its cell).

## The giant (`assets/giant/`, `tools/artgen/giant_art.py`)

Old Fathom ([OLD_FATHOM.md](OLD_FATHOM.md)) is a cut-out figure: every piece is a sheet of its own, set on whole pixels, never turned or scaled.
The drawings are `tools/artgen/redraw/fathom_*.py`, the manifest is `giant/giant.json`:

- `pieces`: `file`, `cell`, `anchor` (where the piece's point lies in its cell), `frames`, `cols`, `names`, `glow` (the starlight of it, drawn unlit, or null).
- `points`: places on the head, counted from the point between its eyes (`chin` 105 px below); `walks`, the pale edges one can stand on, left end and width; `strands` of
  the beard with what hangs in them (five frames each, blown aside by `drift`); `hands`, for every frame its sheet, the wrist, the way the forearm runs and where the knot
  lies; `arm`, the drawn angles (clockwise, 0 = right) with their piece and frame, the lengths, and the steps in the sleeve.
- `does` and `looks`: which frames belong to what a hand or the head does (`Does`, `Looks` in `crates/sim/src/giant/mod.rs`).

The arm is set backwards: wrist, forearm (nearest drawn angle), elbow, upper arm, shoulder; what is left over lies in the dusk under the landing.
Heights and widths belong to `crates/sim/src/giant/pose.rs`: change both. `verify.py` holds all of it under 20 MB of textures.
Its props (`low_lamp`, `landing_winch`, `landing_bell`, `low_line`, `lost_lantern`) are in `props.json`; `ui/giant_marks.png` has two 16x16 signs, its hand and a lost lantern.

## Lamps of one's own (`assets/lamps/`, `tools/artgen/own_lamps_art.py`)

Drawn in `redraw/own_lamps.py`, each part so that it fits every other. `feet` (36x50 each, floor on the last row), `heads` (48x48, a row for each
head: dark, then three frames for each of the eight lights) with `heads_glow` (the same, the glass alone), `hung` (16x23, a row of four frames for each thing, its first
row on the hook), `bar` (66x6, for one to four things), `dead` (52x72, a row for each region: one column for each reason, then the mended post), `knot`, `left`, `moth`,
`pool` (192x120, white, the light on ground and wall) and `icons` (24x24, half as large, a row for each cell of the strip).
`lamps.json` has their order, which is that of `logic/lamps/parts.rs` (**append only**: worlds and saves keep the places), the socket of each foot, the flame of each head, the hooks
and the colour each light throws. Glass is drawn in six tones of no colour and dyed once for each light.

## The Dead Mile (`assets/haul/`, `tools/artgen/haul_art.py`)

Patience, the lamp cart ([LAMP_CART.md](LAMP_CART.md)), is put together like the giant: far wheels, body (`rest`, `strain`, `nod`: she tips), near wheels (four frames from one
spoke to the next, by the way rolled), lamp (`out`, `low`, `good`, `bright`, three frames each), bell. The drawings are `redraw/haul_cart.py`; what stands along the road, the cage of the hoist, the
lamp at Mile's End and the hands of the dark are `redraw/haul_props.py`. `haul/haul.json` has the `pieces` in the giant's format, and `points`: wheels, bell, lamp and flame, from the road between her
wheels. `shaders/haul_dark.gdshader` is the dark itself, its edge where the rule has it (`coop_sim::haul::lights`).

## Tiles (original suggestion)

- `tiles/` 16×16 tilesets for Godot `TileMapLayer` with terrain autotiling (47-tile blob or
  3×3 minimal set): solid ground, one-way platform (top 4 px collide), background wall, decoration.
- One or two parallax background layers per biome at 640×360 (or wider, tileable horizontally).

## VFX

`vfx/vfx.json` maps an effect name to its sheet (`<name>.png` unless `path` is given): `cell`
size, `anchor` (pivot in a cell; default centre), `frames`, `fps`, `loop`, optional named `rows`,
and for glyph sheets `glyphs` + `advance` (parsed by `crates/client/src/logic/vfx.rs`; a bad entry
is skipped with a warning). The drawings are the `VFX` tables of `tools/artgen/redraw/fx_*.py`; rules in
[ART_STYLE.md](ART_STYLE.md#12-effects). Every sheet is drawn at its own size on whole pixels.

| Sheets | Used for |
| --- | --- |
| `slash_<class>` (8), `slash_arc` (unarmed) | swings; rows `side` / `up` / `down` and `*_heavy`, anchored at the chest, as long as the class's hitbox |
| `hit_sparks` (`blade`, `blunt`, `pierce`, `crit`, `clank`), `hit_spark` | our blows landing or turned aside; the small star for tools, bombs and allies' hits |
| `dash_puff`, `land_dust`, `jump_dust`, `wall_dust` | movement |
| `ability_*`, `special_*`, `brim_wave`, `cast_gather`, `barkward_shell`, `mend_channel` | abilities, class specials, casts (`nodes/kit_fx.rs`, table `ART`); area cells are as wide as the hit circle |
| `heal_aura`, `rest` (someone rests at a shrine), `revive`, `level_up` (every tenth level), `skill_up`, `charge_ready`, `kindred_strike`, `discovery`, `glint_rich` | one-shots (`FxLayer::play`) |
| `projectile_impact`, `hostile_impact` | a shot ends: ours, theirs |
| `enemy_spawn`, `hostile_blast`, `hostile_slam` (`fuse`, `burst`), `landing_mark`, `warn_mark` | foes: arriving, area hits, falling rocks, the alert mark (tinted by the telegraph colour) |
| `status_marks`, `hunt_mark`, `ping_marks` | marks over heads and places: one silhouette per kind |
| `loot_drop`, `loot_beam`, `pickup_sparkle` | drops (`nodes/loot_visuals.rs`; coins and potions use the props) |
| `shot_arrow`, `shot_bolt` and their `_full` (rows `a0 a22 a45 a67 a90`), `shot_stone`, `_hot`, `_full`, `shot_shard` | the players' shots ([RANGED.md](RANGED.md), `redraw/fx_ranged.py`); anchor = middle of the hit circle, never rotated, only mirrored |
| `loose_bow`, `loose_arbalest`, `loose_sling` (rows `a0 a45 a90`), `sling_whirl` | release at the weapon (cell centre = weapon); the cord winding up (anchor = raised hand) |
| `shot_hit` (`flesh`, `stone`, `shield`), `shot_stuck` (`arrow`, `bolt`), `stone_skip` (`one`, `two`, `three`), `stone_burst` | where a shot ends (drawn for one flying right; the stuck shaft's anchor is the hole), a bounce, the Shatterstone's 26 px circle |
| `aim_dot` (`line`, `end`, `lock`) | flight preview, the 24 px bracket on an assisted target |
| `wisp` (`calm`, `bright`), `wisp_trail`, `wisp_burst`, `wisp_out` | the wisplamp's light ([MAGIC.md](MAGIC.md), `redraw/fx_magic.py`), what it leaves, Wispburst (40 px circle), going out |
| `needle` (rows `a0 a22 a45 a67 a90`), `knot` (`calm`, `bright`), `knot_snap` | the spindle: the shot (mirrored like the arrows), the knot on a foe, Drawtight |
| `coal`, `smoulder` (`fresh`, `low`), `smoulder_light`, `smoulder_out`, `smoulder_flare` | the censer: the lobbed coal, the 52 px patch it leaves, its start and end, Flare-up (36 px circle). Anchor of the patch and of the flare = the middle of the patch on the ground, which is also the middle of the circle |
| `cast_focus` (`wisplamp`, `spindle`, `censer`), `glow_bright`, `glow_gutter`, `limn_mark`, `limn_strike` | at the focus: a cast, the gold band, guttering; over a foe: limned, and struck out |
| `tether_bead`, `plate_latch` | trials (`nodes/bead_line.rs`, `game/trials.rs`) |
| `damage_digits` | numbers: rows `damage`, `crit`, `heal`, `player_hurt`, `mana` |

The act 4 relics, Sough Vortex and the Galeborn gear have their own icons
(gear icons through the `icon` field of `professions.json` gear), and so do the mini-bosses' rewards
(`relic_<id>`, `gear_mini_<mini-boss key>`, `redraw/icons_minis.py`; [MINIBOSSES.md](MINIBOSSES.md));
so do the Slackwater's (act 5) materials, goods, meals, tonic, bomb, relics and Tidewrought gear.
Bows, arbalests and slings, wisplamps, spindles and censers have one icon per look instead (`weapon_33`-`weapon_56`,
`redraw/icons_ranged.py`, `icons_dusk.py`; `weapon_57`-`weapon_80`, `icons_magic.py`), all
tiers included, so their gear entries need no `icon` field.

Shaders (`godot/shaders/`): `hit_flash.gdshader` (white/red flash on enemies and characters, one
material per object with children inheriting it; it also applies the readability lift of the
lighting model through the global uniform `lantern_lift`, declared in `project.godot`
`[shader_globals]`; `keep_lines` holds the flash off a sprite's dark tones: every boss, too large to go
all white), `enemy_rim.gdshader` (the telegraph / stun outline, a copy of the enemy's
frame above its glow; parameters from `logic/telegraph_look.rs`), `soft_light.gdshader` (lit tiles
and props, see *Lighting*) and `low_health_vignette.gdshader`. Every VFX sheet is drawn unshaded
(emissive) under the lighting.

## UI

All UI styling is in `crates/client/src/nodes/theme.rs`; these files are picked up automatically
when present (missing ones fall back to flat colours):

- `ui/theme.tres` — a complete Godot Theme; if present it replaces the generated one entirely.
- `ui/font.fnt` / `font.ttf` / `font.otf` — pixel font, used at 8/10/16 px; otherwise the
  generated `fonts/pixel_font_regular.png` is used (imported as an image font through its
  `.import` file: importer `font_data_image`, 16x6 cells, chars 32-126, integer scaling).
- The nine-slices (windows, buttons, tabs, slots, `ui/kit/*`): drawn in `redraw/ui_frames.py`, margins in
  `ui/ui.json` and `ui/kit/kit.json`, listed with their use in [UI.md](UI.md#the-kit).
- `ui/items/item_<id>.png` — 16×16 item icons by item id (e.g. `item_103.png`), else the cell
  of `ui/icons.png` named in `ui.json` (gear by its look `<slot>_<NN>`, potions/materials by
  name). The atlas: list of cells `tools/artgen/icon_names.py`, drawings `redraw/icons_*.py`, rules
  [ART_STYLE.md](ART_STYLE.md) section 15.
- `ui/hud_quiver.png` (`redraw/ui_quiver.py`, `ui.json` entry `hud_quiver` with `cell`, `rows`, `columns`): the
  quiver of the ranged weapons, 8x12 cells, rows `arrow bolt stone`, columns `full empty last filling`.
- `ui/hud_glow.png` (`redraw/ui_glow.py`, `ui.json` entry `hud_glow`): the glow meter of the focuses, 56x10. `rects` are the
  cells `frame fill fill_bright fill_out`, `inner` the fill's place inside a cell (cut it to the glow's width), `gold_band` the
  part of it that is bright; `lights.rects.<wisp|knot|coal>.<on|off>` are 8x8.
- HUD bars: `bar_frame.png` (9-slice, margins 3) with tiled `bar_fill_hp|xp|mana|kindle.png`
  (theme variations `HudHpBar`, `HudXpBar`, `HudResBar`, `HudKindleBar`); the older flat `HpBar`/`XpBar`/`CdBar`
  styles remain for the party list and menus.
- Front end / HUD art (`tools/artgen/frontend_art.py`, described in `ui/frontend.json`, checked by
  `verify.py`): `keycap.png` (9-slice key cap, the key name is drawn in-engine),
  `pad_glyphs.png` (14x14 gamepad glyphs: A B X Y Back Home Start L3 R3 LB RB D-pad x4 LT RT LS
  RS), `hud_portrait.png` + `hud_portrait_back.png` (player frame; the portrait is the live
  paper-doll rig clipped to 22x22), `level_badge.png`, `hud_plate.png`, `ability_slot.png` +
  `cooldown_mask.png` (radial sweep), `status_frame.png`, `hud_icons.png` (10x10: coin, points,
  fury, solo, online, connecting, host, zone, offline, chat, potion), `emotes.png` (18x18 speech
  bubbles, index = emote id in `logic/social.rs`), `chat_bubble.png` + `chat_tail.png`,
  `wheel_slot(_active).png`, `card(_selected).png` (save slots), `title_logo.png`
  (236x84 wordmark, `redraw/ui_title.py`). Every front-end screen and the letterbox border use
  `menu_background.png` (same file; left 260 px dark for the menu, light spots mirrored in
  `nodes/title_fx.rs`).
- Fonts: `pixel_font_bold.png` and `pixel_font_outline.png` are imported as image fonts too
  (`font_data_image`, like the regular one). Spacing and kerning are the `character_ranges` and
  `kerning_pairs` lines of the `.import` files; `generate.py font` writes them, so change the
  letters or pairs in `tools/artgen/redraw/ui_font.py`, not in the import dock.
- Kit icons in the atlas: `ability_<id>` badges (one per
  `abilities.json` entry, plus `ability_hearthmend`), `status_<id>` marks (also drawn 8×8 over
  heads in the world, so keep the silhouettes bold), `relic_<id>`, `lorestone`,
  `unlock_wall_jump`, `unlock_double_jump`. `verify.py` checks that every ability, relic and
  status in the data has its icon.
- Rarity colours: common light grey, uncommon green, rare blue, epic purple.

## Audio

Generated audio lives in `audio/sfx/` (78 files) and `audio/music/` (6 loops), each with a
`manifest.json` (`tools/audiogen/`). Round 2 added: music `exploration_caverns`,
`exploration_foundry` (per-biome exploration themes; ruins keeps `exploration_ruins`) and
`boss_kilnwraith` (second boss); ambience beds `ambience_crystal_loop`, `ambience_foundry_loop`
(`world/`, events `ambience_crystal` / `ambience_foundry`; the ruins keep `ambience_cave`);
footsteps per surface `footstep_moss_*`, `footstep_crystal_*`, `footstep_metal_*` (stone keeps
`player_footstep`); hazards `steam_vent`, `vent_warning`, `platform_crumble`, `conveyor_loop`;
`waypoint_activate`, `waypoint_travel`, `rest`, `rest_far` (someone rested here / elsewhere); enemies `bulwark_bash`/`bulwark_block` (Anvilback),
`burrower_dig`/`burrower_erupt`, `lobber_launch`/`lobber_burst`, `swarm_buzz`/`swarm_dart`,
`kilnwraith_roar`/`_dash`/`_dive`/`_fan`. Round 3 (act 4, about 4,900 ElevenLabs credits):
music `exploration_gale` (the Galewell) and `boss_soughmother` (third boss), the ambience bed
`ambience_gale_loop` (event `ambience_gale`), hazards `gust` / `gust_warning` (events
`hazard_gust` / `hazard_gust_warning`), `sounding_descend`, and enemies `shrike_rake` /
`shrike_cry`, `reelhook_throw` / `reelhook_snap`, `warden_shove` / `warden_block`, `piper_tune` /
`piper_hush`, `mote_pop`, `sough_roar` / `_swoop` / `_lances` / `_inhale` / `_squall` /
`_death`. Polish round (about 110 credits; measured with `measure.py`, not auditioned): act 4
deaths `shrike_death`, `reelhook_death`, `warden_death`, `piper_death` (they used the
Shellgrub's), `mote_dart` (was the Sparkmite's dart), `sough_summon` / `sough_shards` (the summon
and the falling roof had borrowed the roar and the lances); co-op `trade_open` (was the dialogue
sound), `trade_ready`, `event_fail` (a lost world event played the quest jingle); UI `ui_tab`
(tab switch), `ui_locked` (not enough seals); the Sounding `sounding_clear` (was the waypoint
chime), `sounding_vote`; Lantern Trials `trial_bell`, `trial_lantern`, `trial_lock` (locks and
gates), `trial_tether_snap`, `trial_plate` (generated, not hooked up: no clean press event). Round 4 (act 5, the Slackwater: 4,667 ElevenLabs credits; measured with `measure.py`, not auditioned):
music `exploration_tide` and `boss_falselight`, the bed `ambience_tide_loop`, world `tide_bell`,
`tide_rise`, `water_splash`, `water_kick`, and enemies `wicklure_*`, `ballast_*`, `knell_*`,
`cuttle_*`, `oar_*` / `oarsman_death`, `choir_*`, `ferrymaster_throw`, `false_*` (the Falselight).
Round 5 (act 6, the Plumbless, [PLUMBLESS.md](PLUMBLESS.md): about 3,700 ElevenLabs credits; measured with
`measure.py` and spectrograms, not auditioned): music `exploration_dusk` and `boss_counterpoise`, the bed
`ambience_dusk_loop` (event `ambience_dusk`), world `hollow_turn` (captioned), `hollow_light`, `hollow_heavy`, and enemies
`thudkin_*`, `glintwing_*`, `lacuna_*`, `lintelhob_*`, `lodehulk_*`, `splicer_*`, `assayer_*`, `poise_*` (the
Counterpoise); `thudkin_land` and `glintwing_shot` have two takes. Three hold wind-up and blow in one file, with the
blow at a fixed time: `poise_pan` 0.78 s, `poise_tip` 1.32 s, `poise_swing` about 0.65 s. Several are layered from takes
(`tools/audiogen/README.md`).
Ranged combat (31 files in `player/`, 14 events, names in [RANGED.md](RANGED.md); 637 ElevenLabs credits;
measured with `measure.py`, not auditioned): `bow_draw` (2), `bow_loose` (3), `arbalest_crank` (2),
`arbalest_ready`, `arbalest_loose` (3), `sling_whirl_loop` (event `sling_whirl`), `sling_throw` (3), `stone_skip` (3),
`stone_shatter` (2), `shot_hit_flesh` (3), `shot_hit_stone` (3), `shot_hit_shield` (2), `quiver_empty`,
`quiver_refill` (2). Captioned: arbalest ready, quiver empty, a shot turned aside.
Magic (19 files in `player/`, 14 events, [MAGIC.md](MAGIC.md); 1,056 ElevenLabs credits; measured with
`measure.py` and spectrograms, not auditioned): `wisp_out`, `wisp_hum_loop` (event `wisp_hum`), `wisp_home`, `wisp_burst`,
`needle_throw` (3), `knot_tie` (2), `threads_snap`, `coal_lob` (2), `smoulder_light`, `smoulder_flare`, `cast_hit` (2),
`glow_bright`, `glow_gutter`, `limn_strike`. Captioned: `glow_bright`, `glow_gutter`; a dark focus clicks with `quiver_empty`.
Companions (7 files, about 400 ElevenLabs credits; measured with `measure.py`, not auditioned): `world/`
`companion_chirp_small` (2), `companion_chirp_mid` (2), `companion_pet`, `companion_nose` (something hidden is
near; captioned), and `ui/companion_found`. `companion_chirp` (event `companion_idle`) stays.
Mini-bosses and rare foes ([MINIBOSSES.md](MINIBOSSES.md); 102 files in `enemies/`, 1,254 ElevenLabs credits; measured with `measure.py`
and spectrograms, not auditioned; layered by `tools/audiogen/build_minis.py`): per mini-boss `<key>_wake` (captioned
"<Name> wakes") and `<key>_own` (its own thing starting), per rare foe `<key>_idle` (what gives it away; captioned without naming it), per
biome `mini_<biome>_swing` / `_fall` and `rare_<biome>_act` / `_fall`, and `mini_reward`, `rare_glint`.
Old Fathom ([OLD_FATHOM.md](OLD_FATHOM.md); 34 files in `enemies/`, 33 events; 459 ElevenLabs credits; measured with `measure.py`
and spectrograms, not auditioned; layered by `tools/audiogen/build_fathom.py`): `fathom_*` for the giant, its winches and the
Low Lamp, `ravel_hop` / `ravel_undone` / `ravel_idle`. `fathom_winch` is a loop of 1.2 s (`edit/loop_mode=2`), `fathom_drum` has two takes.
Its theme `boss_fathom` (`Track::Fathom`) is an ElevenLabs track like the others (2,500 credits), a loop of 56 bars cut from one take, chosen by ear from three.
The afterlit bosses ([REMATCHES.md](REMATCHES.md); 4 files in `enemies/`, 31 ElevenLabs credits; measured with `measure.py`, not
auditioned; layered by `tools/audiogen/build_afterlit.py`): `false_foghorn`, `false_landfall`, `poise_lend`,
`poise_settle` (these two from sounds the game had), their blows timed to the moves'.
The Eaves ([EAVES.md](EAVES.md); 60 files, 58 events, and two pieces of music; 4,558 ElevenLabs credits, 4,212 of them the music; measured with `measure.py` and
spectrograms, not auditioned; built by `tools/audiogen/build_eaves.py`): `world/` `light_on`, `light_going`, `lamp_*`, `ambience_eaves_loop`; `player/`
`footstep_wood` (3); `enemies/` the six foes, `keeper_*` (the Caretaker), the mini-bosses and rare foes as above, and
`bellpull_rung`, `housemartlet_drop`, `halfpast_tock`. The manifest's `when` says what moment each is for and when its blow falls
(`keeper_sweep` 0.70 s, `keeper_beat` 0.85 s, `keeper_shake` 0.50 s, `keeper_clean` 0.55 s, `douser_drop` 0.55 s). Music `boss_caretaker` and `exploration_eaves`, both generated.
The weather ([WEATHER_AND_PHOTOS.md](WEATHER_AND_PHOTOS.md); 6 loops in `world/`; 1,869 ElevenLabs credits; layered by
`tools/audiogen/build_weather.py`, measured with `measure.py`, not auditioned): `weather_rain`, `weather_ash`, `weather_glass`,
`weather_draught`, `weather_mist`, `weather_spores`, over the bed of the region and as loud as the weather is strong (`loop=true`).
The director picks music and ambience by the zone's
biome (`audio::biome`), crossfading both; footsteps follow the surface under the player (town
paving in the hub, planks/grating on one-way platforms, else the biome's ground). The `Audio` autoload reads the SFX manifest at startup and
groups files by their `event` name, so variants (`_01/_02/_03`) are picked at random (never the
same twice in a row). Per-event volume, jitter, polyphony, cooldown and audible distance live in
`event_mix` (`crates/client/src/logic/audio.rs`); new events get category defaults. Music loop
ends come from the manifest's `suggested_loop_end_s` (the director crossfades back to the start,
or to `loop_start_s` past a quiet intro, before the fade-out; `measure.py` simulates that seam
and fails on a dip). Import settings that matter, committed in the `.import` files: music and
the `ambience_*_loop.ogg` / `cave_ambience_loop.ogg` beds have `loop=true`; `wall_slide_loop.wav` has `edit/loop_mode=2`
(forward). Buses: `godot/default_bus_layout.tres` (Master, Music, SFX, UI, Ambience).

Ability and movement sounds (`audio/sfx/abilities/`, generated in world round 2): casts per
ability kind `ability_bolt_cast`, `ability_blink`, `ability_boomerang`, `ability_slam`,
`ability_frost`, `ability_spin`, `ability_shell`, `ability_pulse`, `ability_chime`,
`ability_lure`, `ability_spores`; `class_special` (2 variants, charged heavies),
`mend_complete`, status applications on enemies `status_burn_tick`, `status_poison_tick`,
`status_chill_apply`, `status_stagger`, and `double_jump`, `wall_jump` — all wired. Generated but
not hooked up yet (no clean hook in the kit code): `ability_bolt_impact`, `shell_break`,
`kindle_full`, `relic_equip`. Heals still use `player_heal`.

Headless runs use Godot's dummy driver: the director then routes and counts every playback
request (logged as `[audio] ... played: event=count`) and decodes every stream once at startup,
but starts no playback (a stream still playing when the engine quits is reported as a leak).

### What sounds tell

Nothing in the game is told by sound alone. `crates/client/src/logic/sounds.rs` puts every event of the SFX
manifest and of `audio::ev` on one of two lists, and the test `every_sound_is_classified_once` fails
for one that is on neither:

- `TELLS`: a hearing player learns something from it. The row says what it tells, what **shows** the
  same, and its caption: `Always` (captions on), `All` (captions on All), `Unseen` (All, and only
  while its source is off screen), `WindUp` (whoever plays it says who and what) or `Words` (the
  game says it in words at that moment, and where). `warn(...)` rows are dangers and calls for
  help: they are on the **Warnings** bus and need a sign in `logic/sound_signs.rs`.
- `PLAIN`: feedback on what the player is looking at, or mood, by reason.

A new sound: add the file and its manifest entry, a mix in `logic/audio.rs` if the default of its
category does not fit, then its row here. A sound that is used for something else than its name says
(or by a foe with a name) is played with `audio::play_untold` and captioned by the caller
(`captions::always`, `captions::tell`, `captions::wind_up`).

Signs: `ui/sound_signs.png` (`redraw/ui_signs.py`), 24x24 cells, one column per kind (boss, friend, foe,
shot, bell, hazard; each its own picture and plate) and one row per direction, clockwise from the right.

## NPCs and quest audio

- `npcs/` (`tools/artgen/redraw/<name>.py` on `redraw/people_kit.py`; the manifest and marks: `npc_art.py`): one sheet per NPC (48x48, Mott 48x64: rows `idle` 4 and
  `talk` 4, feet at the anchor), `portraits.png` (48x48, one row per NPC: neutral, talking),
  `stalls.png` (32x32 hub furniture of rescued NPCs), `marks.png` (12x12 quest markers and the
  "talking" bubble). NPC sprites and the merchant use `fx::person_material()` (the hit-flash
  shader, lifted out of the biome darkness like players, taking less lamp light); NPCs carry a small warm light; marks, bubbles and barks are unshaded.
- Audio: `sfx/dialogue/` blips per voice group (`dialogue_blip_low|mid|high|chirp|player`,
  trimmed to ~0.13 s), `dialogue_open`; `sfx/ui/` `quest_accepted`, `quest_updated`,
  `quest_complete`, `skill_level_up` (the skill jingle) and `skill_node_learned` (a tree rank);
  music `exploration_hub` (Lanternrest's own theme; the director picks it for the start zone).

## Lodgings (`tools/artgen/lodgings_art.py`, `redraw/furnish_*.py`, `redraw/lodge_*.py`)

`lodgings/furnishings.png`: an atlas of 96 furnishings drawn at their grid size (8 px cells), packed
in catalogue order; rectangles in `data/furnishings.json`. The catalogue is `lodgings_art.py`, the
drawings are the `FURNISH` tables. Around them: `shell.png` (768x368: ceiling, walls and foundation
over the zone's rock), `trim.png` (skirting, cornice, posts on the wallpaper), `walls.png` (six 32x32
tileable styles in a row), `floors.png` (six 32x16), `trophy_board.png`, `trophies.png` (16x16
plaques per trophy kind, each its own silhouette), `naps.png` (16x16: two breathing frames per
companion in its first colour, one row each in catalogue order; the same drawings are the `sleep` row of the companions' own
sheets, `companions/<id>.png`: format in [COSMETICS.md](COSMETICS.md#art-and-format)), `edit.png` (the decorating cursor: three 24x24 nine-patches for
free / fits / refused) and `edit_badges.png`; prop `lodge_ledger`. The mannequin is a dress form: the
game draws an outfit's clothes on it without body, face or hair. `verify.py` checks the atlas against
the catalogue and all sizes; `python tools/artgen/lodgings_art.py --sheet OUT.png` writes a contact sheet. Sounds (ElevenLabs, measured with `measure.py`, not auditioned):
`ui/lodge_place`, `lodge_pickup`, `lodge_flip`, `lodge_store` (edit mode) and `world/lodge_door`
(going in and out); the music box plays the existing music tracks.

## Licensing

The repository is under the [MIT licence](../LICENSE), except the sounds and music in `godot/assets/audio/`, which it does not cover.

Only commit assets we have the rights to ship (generated in-house, or permissive licences such as
CC0/OFL with attribution recorded in `godot/assets/CREDITS.md`).
