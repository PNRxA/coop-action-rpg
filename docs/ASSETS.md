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

## Paper-doll characters (final)

### Sheet layout

- One PNG **per layer variant**. Each sheet is a grid of **48×48** cells, **6 columns × 22 rows =
  288×1056 px** (the 11 rows below plus 11 cosmetic rows: stances, emotes, profession poses; see
  [COSMETICS.md](COSMETICS.md)). Unused cells are fully transparent. Character sheets (and their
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
  5 dagger, 6 axe, 7 staff, 8 scythe — draw them to read as that class. Keep variant numbers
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
  archetype: crawler `idle`/`walk`/`hurt`/`death`; flyer `hover`/`dive`; turret `idle`/`attack`;
  brute `idle`/`walk`/`windup`/`charge`/`stun`; dropper `cling`/`crawl`/`drop`/`pounce`; boss
  `idle`/`slam`/`volley`/`hurt`/`death`. Effect sheets nested under an entry's `fx` (globs, orbs,
  the slam telegraph/shockwave) are addressable by their own key.
- `enemies/driplurk_glow.png` (added through `tools/artgen/redraw/driplurk.py`, `driplurk_glow` under
  the Driplurk's `fx`): a cyan rim + bright eyes overlay, frame-for-frame with `driplurk.png`.
  Any kind gets such an overlay drawn on top automatically if a `<sprite>_glow` sheet exists.
- Act 3 (`tools/artgen/enemies3.py`): `anvilback` (48x48: `idle`, `walk`, `windup` slab raised,
  `bash`, `recover` slab lowered, `hurt`, `death`), `slagworm` (48x48: `burrow` ash trail,
  `rumble` telegraph mound, `erupt`, `exposed`, `dive`, `hurt`, `death`), `cinderpot` (32x32:
  `idle`, `walk`, `windup`, `attack`, `hurt`, `death`; fx `cinderpot_bomb`), `sparkmite`
  (16x16, centred: `fly`, `windup`, `dart`, `hurt`, `death`), `kilnwraith` (64x64 boss: `idle`,
  `run`, `crouch`, `dash`, `rise`, `dive`, `perch`, `cast`, `roar`, `hurt`, `death`; fx
  `kilnwraith_bolt`, `kilnwraith_flame` (ground: `shockwave`)). Each has a bright accent
  (amber eyes, ember cores) to read against dark foundry rock.
- Act 4 (`tools/artgen/enemies4.py`): `galeshrike` (48x48: `glide`, `windup`, `rake`,
  `recover`, `hurt`, `death`), `reelhook` (40x40: `idle`, `walk`, `windup`, `reel`, `snap_windup`,
  `bite`, `recover`, `hurt`, `death`; fx `reelhook_hook`), `cairnwarden` (48x48: `idle`, `walk`,
  `windup`, `shove`, `recover`, `hurt`, `death`; fx `cairnwarden_gust` (ground: `roll`)),
  `hushpiper` (40x40: `idle`, `walk`, `play`, `hush`, `recover`, `hurt`, `death`), `hushmote`
  (16x16: `fly`, `windup`, `dart`, `hurt`, `death`), `soughmother` (160x160 boss, anchor (76,
  104), a **packed** sheet (`enemies4.PACKED`: frames row-major in 6 columns, animations carry
  `col` and may wrap rows): per phase (`_2`, `_3` suffixes for phases 2 and 3: whole; torn wings
  and a cracked back; shredded wings, a split belly on a blazing core, orbiting shards) `glide`,
  `bank` / `swoop`, `draw` / `inhale`, `rear` / `beat`, `gather` / `cast` (each attack's telegraph
  row, held on its last frame, then its attack row), `hurt`; plus `rest`, `roar` and an
  8-frame `death` that a boss now plays out before it vanishes (`nodes/enemy.rs`); fx
  `soughmother_lance`, `soughmother_debris`, `soughmother_wave` (ground: `shockwave`)). The
  Galewell look: pale bone and slate bodies, rose cloth streamers and teal eyes / gills (kept
  bright by the glow overlays), read by value and silhouette against the pale chasm.
- Act 5 (`tools/artgen/redraw/tide_foes.py` with the shared kit `artkit.py`; cells may be non-square;
  the last frame of every windup row is meant to be held; deaths end in a settled heap): `wicklure` (64x48, post at x = 18;
  its `disguise` copies `props/harbour_lamp.png` pixel for pixel in `LAMP_ROWS`:
  `disguise`, `windup`, `snap`, `recover`, `hurt`, `death`), `ballastback` (40x40: `idle`, `walk`,
  `tuck`, `roll`, `dizzy`, `hurt`, `death`), `knelljelly` (40x40, centred: `drift`, `charge`, `toll`,
  `recover`, `hurt`, `death`; fx `knelljelly_ring`), `inkcuttle` (48x48, centred: `swim`, `aim`,
  `spit`, `jet`, `hurt`, `death`; fx `inkcuttle_bolt`, `inkcuttle_cloud`), `oarsman` and
  `ferrymaster` (64x64, standing at x = 26: `idle`, `walk`, `sweep_windup`, `sweep`, `over_windup`,
  `overhead`, `recover`, `hurt`, `death`; the Ferrymaster also `throw_windup`, `throw`; fx
  `oarsman_wave`, `ferrymaster_lamp`), `brinechoir` (48x48: `idle`, `walk`, `chant`, `sing`, `puff`,
  `recover`, `hurt`, `death`; fx `brinechoir_note`, `brinechoir_puff`), `falselight` (192x160 boss,
  feet (96, 159), packed in 8 columns: per phase `idle`, `walk`, `pincer_windup` / `pincer`,
  `beam_windup` / `beam`, `hunch` / `lob`, `bellow` / `surge`, `hurt`, phase 3 also
  `scuttle_windup` / `scuttle`, `gather` / `cast`; plus `rest`, `roar`, 8-frame `death`; fx
  `falselight_barnacle` (`fly`, `burst`), `_flare`, `_wave`, `_beam_flash`). Its entry's
  `meta.points` holds the sheet pixel of the lamp per phase (`lamp`, `lamp_2`, `lamp_3`) and for
  the poses that move it (`lamp_beam*`, `lamp_surge*`, `lamp_cast_3`, `lamp_rest`). The look:
  salt-cream shell, verdigris brass, wine shadows, lime-gold drowned light; the glow overlay is
  exactly the three `tide_foes.LIGHT` tones.
- The **Kilnwraith** is drawn at boss scale: 96x96 cells, anchor (48, 95), same rows as above
  (`sprite_feet` [48, 95] in `godot/data/enemies.json`; its hurtbox is unchanged, 26x40).
- **Emissive overlays**: `enemies.build` derives a `<kind>_glow.png` for every kind without a
  hand-made one (its hot amber/orange and bright cyan pixels, plus cream and white hearts
  surrounded by them, frame-for-frame, listed
  under the kind's `fx`). The game draws it unshaded over the enemy, so eyes, cores and flames
  stay bright under the lighting model. Frames with nothing hot in them may be empty.

## Lighting and atmosphere (`tools/artgen/lighting_art.py`, `assets/lights/`)

- `light_s|m|l.png` (96 / 160 / 256 px) and `light_glint.png` (32 px): white radial falloffs
  (alpha) in flat bands with a narrow Bayer-dithered strip at each band edge, drawn at scale 1
  by `PointLight2D`, so light pools read as pixel art. Also used, additive, for light halos and
  the title screen glows.
- `fog_<biome>.png` (640x120, tiles horizontally): the low haze band of the backdrop.
- `shaft.png` (64x240): a slanted god ray, additive, in the backdrop and on the title screen.
- How the game uses them: `crates/client/src/nodes/lighting.rs` (see README, *Lighting*).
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
- **Biomes**: `ruins` (Mossy Ruins), `crystal` (Crystal Caverns), `foundry` (Cinderworks:
  soot-black iron with brass edging and ember glints; decorations re-drawn as ash tufts, chains,
  slag lumps, furnace lamps, slag puddles, ember crystals, drip pipes, broken cogs), `gale` (the
  Galewell: pale wind-carved sandstone in undulating layers under a frosted sage lip, a deep
  slate-blue back wall; decorations as wind-bent grass, prayer-flag strings, polished pebbles,
  teal wind-chime lanterns, rose lichen, wind-glass, frayed ropes, a bird skull; backdrop
  `gale_bg_*` (a cold sky-glow, distant spires, arches and rope bridges hung with flags, frayed
  overhangs) and props `gust_vane`, `gust_streak`, `updraft_grate`, `updraft_column`,
  `sounding_well`, `windbanner`, `chime_post`, `rope_post` from `tools/artgen/gale_art.py`), `tide`
  (the Slackwater: calm wine-red coral limestone under a thick dripping lip of cream salt, coral
  heads down the walls, a cold green-black back wall, tarred deck-plank platforms with brass
  ends; decorations as salt-reeds and sea-lavender, hanging kelp, a glass net-float holding a
  drowned light, glowing anemones, cubes of halite, net rags, a fish skull, shells).
  All five share the 8x8 atlas layout (`tools/artgen/tiles.py`); rows 6-7 and the last cells of row 5 are
  the **detail tiles** (`kind: "detail"`, `role`: `shade` levels 1-3, `inlay` with
  `group`/`part`/`depth` for 2x2 and 1x1 buried features, `backwall` levels 1-2, `foreground`)
  plus `debris_1/2` floor clutter.
- **Rock materials**: the redrawn biomes (`redraw/ruins_tiles.py`, `redraw/crystal_tiles.py`) use one
  flat fill up to every tile border and put the contrast on the edges (moss lip, frost lip). The others
  still come from `tiles._material`: soot-brick courses (foundry), wind-carved strata (gale). The foundry's top
  surface is a brass edge plate with rivets and slag drips (`lip: "plate"`); its back wall is
  cool slate so the warm rock and brass read in front of it. `shade_1-3` are flat translucent
  ink (alpha 80/135/185), not dither, so big masses get a dark core and keep their material. `verify.py` checks every biome's sheet, seams, centre
  variants and that each inlay group is complete.
- **Backgrounds**: `backgrounds/foundry_bg_{far,mid,near}.png` from
  `tools/artgen/world2_art.py`, in cool slate darks with hot accents (value steps: hazy far
  halls with sawtooth roofs, lit windows and ember-mouthed stacks over a warm horizon glow;
  darker mid gantries, pipes, a cog and molten ladles; black near layer), so the warm playfield
  and enemies pop. Backdrop layers are drawn unshaded and unlit (their values are authored);
  the scene mood tints them.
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
- **Props (round 2, `tools/artgen/world2_art.py`)**: `waypoint` (32x48: `dormant`, `lit`),
  `steam_vent` (16x16: `idle`, `warn`, `blast`) + `steam_column` (16x64, stretched to the vent
  height), `crumble_ledge` (16x16, anchor = walk surface: `solid`, `shake`, `fall`, `gone`,
  `reform`), `conveyor` (16x16 belt in the top half, `run`; flipped for left), decorative
  `furnace` (48x48), `anvil_stack`, `crucible`, `pipe_valve` (32x32) and `chain_hoist` (32x48,
  hangs from the ceiling: anchor 16 px above its cell).

## Tiles (original suggestion)

- `tiles/` 16×16 tilesets for Godot `TileMapLayer` with terrain autotiling (47-tile blob or
  3×3 minimal set): solid ground, one-way platform (top 4 px collide), background wall, decoration.
- One or two parallax background layers per biome at 640×360 (or wider, tileable horizontally).

## VFX

`vfx/vfx.json` maps an effect name to its sheet (`<name>.png` unless `path` is given): `cell`
size, `anchor` (pivot in a cell; default centre), `frames`, `fps`, `loop`, optional named `rows`,
and for glyph sheets `glyphs` + `advance` (parsed by `crates/client/src/logic/vfx.rs`; a bad entry
is skipped with a warning). Combat uses: `slash_arc` (rows `side`/`up`/`down`, anchored at the
chest, mirrored for left), `hit_spark`, `land_dust` (land + jump), `dash_puff`, `death_poof`,
`heal_aura` (revive/respawn/tonic), `level_up`, `damage_digits` (rows `damage`/`crit`/
`player_hurt`). Any missing sheet falls back to a generated placeholder (polygons /
`CPUParticles2D`). Sheets are white/neutral and tinted in-game where needed.

The three Galewell abilities have their own effect sheets (`tools/artgen/vfx.py`
`build_gale_abilities`): `ability_gale_lance` (32x16, turned along its flight),
`ability_sough_vortex` and `ability_updraft_whirl` (48x48, scaled to the area); `KitFx` draws
them instead of its generic ball / cloud / ring (`nodes/kit_fx.rs` `ABILITY_ART`). The act 4
relics, Sough Vortex and the Galeborn gear have their own icons (gear icons through the `icon` field of `professions.json` gear);
so do the Slackwater's (act 5) materials, goods, meals, tonic, bomb, relics and Tidewrought gear.

Shaders (`godot/shaders/`): `hit_flash.gdshader` (white/red flash on enemies and characters, one
material per object with children inheriting it; it also applies the readability lift of the
lighting model through the global uniform `lantern_lift`, declared in `project.godot`
`[shader_globals]`), `enemy_rim.gdshader` (the telegraph / stun outline, a copy of the enemy's
frame above its glow; parameters from `logic/telegraph_look.rs`), `soft_light.gdshader` (lit tiles
and props, see *Lighting*) and `low_health_vignette.gdshader`. Every VFX sheet is drawn unshaded
(emissive) under the lighting; `slash_arc` frames 1-2 carry a translucent motion smear.

## UI (suggested)

All UI styling is in `crates/client/src/nodes/theme.rs`; these files are picked up automatically
when present (missing ones fall back to flat colours):

- `ui/theme.tres` — a complete Godot Theme; if present it replaces the generated one entirely.
- `ui/font.fnt` / `font.ttf` / `font.otf` — pixel font, used at 8/10/16 px; otherwise the
  generated `fonts/pixel_font_regular.png` is used (imported as an image font through its
  `.import` file: importer `font_data_image`, 16x6 cells, chars 32-126, integer scaling).
- `ui/panel.png` (6 px margins), `ui/button_normal|hover|pressed.png` (5 px), `ui/slot.png` —
  9-slice textures. Rarity slot frames: `ui/slot_<rarity>.png` when present, else `slot.png`
  tinted with the rarity colour.
- `ui/items/item_<id>.png` — 16×16 item icons by item id (e.g. `item_103.png`), else the cell
  of `ui/icons.png` named in `ui.json` (gear by its look `<slot>_<NN>`, potions/materials by
  name). The atlas: list of cells `tools/artgen/icon_names.py`, drawings `redraw/icons_*.py`, rules
  [ART_STYLE.md](ART_STYLE.md) section 13.
- HUD bars: `bar_frame.png` (9-slice, margins 3) with tiled `bar_fill_hp|xp|mana.png`
  (theme variations `HudHpBar`, `HudXpBar`, `HudResBar`); the older flat `HpBar`/`XpBar`/`CdBar`
  styles remain for the party list and menus.
- Front end / HUD art (`tools/artgen/frontend_art.py`, described in `ui/frontend.json`, checked by
  `verify.py`): `keycap.png` (9-slice key cap, the key name is drawn in-engine),
  `pad_glyphs.png` (14x14 gamepad glyphs: A B X Y Back Home Start L3 R3 LB RB D-pad x4 LT RT LS
  RS), `hud_portrait.png` + `hud_portrait_back.png` (player frame; the portrait is the live
  paper-doll rig clipped to 22x22), `level_badge.png`, `hud_plate.png`, `ability_slot.png` +
  `cooldown_mask.png` (radial sweep), `status_frame.png`, `hud_icons.png` (10x10: coin, points,
  fury, solo, online, connecting, host, zone, offline, chat, potion), `emotes.png` (18x18 speech
  bubbles, index = emote id in `logic/social.rs`), `chat_bubble.png` + `chat_tail.png`,
  `wheel_slot(_active).png`, `card(_selected).png` (save slots), `title_emblem.png`,
  `title_divider.png`. The title screen and character select reuse `menu_background.png`.
- Fonts: `pixel_font_bold.png` and `pixel_font_outline.png` are imported as image fonts too
  (`font_data_image`, like the regular one).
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
`waypoint_activate`, `waypoint_travel`; enemies `bulwark_bash`/`bulwark_block` (Anvilback),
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
The director picks music and ambience by the zone's
biome (`audio::biome`), crossfading both; footsteps follow the surface under the player (town
paving in the hub, planks/grating on one-way platforms, else the biome's ground). The `Audio` autoload reads the SFX manifest at startup and
groups files by their `event` name, so variants (`_01/_02/_03`) are picked at random (never the
same twice in a row). Per-event volume, jitter, polyphony, cooldown and audible distance live in
`event_mix` (`crates/client/src/logic/audio.rs`); new events get category defaults. Music loop
ends come from the manifest's `suggested_loop_end_s` (the director crossfades back to the start,
or to `loop_start_s` past a quiet intro, before the fade-out; `measure.py` simulates that seam
and fails on a dip). Import settings that matter, committed in the `.import` files: music and
`cave_ambience_loop.ogg` have `loop=true`; `wall_slide_loop.wav` has `edit/loop_mode=2`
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

## NPCs and quest audio

- `npcs/` (`tools/artgen/npc_art.py`): one sheet per NPC (48x48, Mott 48x64: rows `idle` 4 and
  `talk` 4, feet at the anchor; humanoids are composed from the paper-doll parts with fixed tints
  plus a hand-drawn accessory), `portraits.png` (48x48, one row per NPC: neutral, talking),
  `stalls.png` (32x32 hub furniture of rescued NPCs), `marks.png` (12x12 quest markers and the
  "talking" bubble). NPC sprites use the hit-flash shader (lifted out of the biome darkness like
  players) and carry a small warm light; marks, bubbles and barks are unshaded.
- Audio: `sfx/dialogue/` blips per voice group (`dialogue_blip_low|mid|high|chirp|player`,
  trimmed to ~0.13 s), `dialogue_open`; `sfx/ui/` `quest_accepted`, `quest_updated`,
  `quest_complete`, `skill_level_up` (the skill jingle) and `skill_node_learned` (a tree rank);
  music `exploration_hub` (Lanternrest's own theme; the director picks it for the start zone).

## Lodgings (`tools/artgen/lodgings_art.py`)

`lodgings/furnishings.png` (an atlas of 83 furnishings drawn at their grid size, 8 px cells,
packed in catalogue order; rectangles in `data/furnishings.json`), `walls.png` (six 32x32
tileable wall styles in a row), `floors.png` (six 32x16 floor styles), `trophies.png` (16x16
plaques per trophy kind), `trophy_board.png`; props `lodge_door`, `lodge_cart`, `lodge_ledger`.
`verify.py` checks the atlas against the catalogue; `python tools/artgen/lodgings_art.py --sheet
OUT.png` writes a contact sheet. Sounds (ElevenLabs, measured with `measure.py`, not auditioned):
`ui/lodge_place`, `lodge_pickup`, `lodge_flip`, `lodge_store` (edit mode) and `world/lodge_door`
(going in and out); the music box plays the existing music tracks.

## Licensing

Only commit assets we have the rights to ship (generated in-house, or permissive licences such as
CC0/OFL with attribution recorded in `godot/assets/CREDITS.md`).
