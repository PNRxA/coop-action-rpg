# artgen — procedural pixel-art generator

Every game sprite in `godot/assets/` is drawn pixel-by-pixel from code here, so the
whole set is regenerable and consistent. Original designs only.

```
pip install -r tools/artgen/requirements.txt
python tools/artgen/generate.py              # rebuild all assets (deterministic, one process per core)
python tools/artgen/generate.py characters   # one module (characters|enemies|tiles|backgrounds|vfx|ui|frontend_art|props|font)
python tools/artgen/generate.py --preview    # + contact sheets / GIFs / mock scene in preview/
python tools/artgen/verify.py                # mechanical checks (sizes, cell bounds, alpha, seams)
python tools/artgen/verify.py --reproduce    # + a full generate must give the committed bytes (CI runs this)
python tools/artgen/compare.py enemies:stonehorn props:chest   # "current | redrawn" sheets and GIFs against a git ref
python tools/artgen/icon_sheet.py out.png potion_ tonic_       # icons old and new on every slot frame, in grey, colour-blind
python tools/artgen/icon_check.py            # near-duplicate icons and icons that get lost on a slot (verify.py runs it)
python tools/artgen/scene.py hub out.png --view 20,6           # a zone as a picture, without the game
python tools/artgen/inventory.py             # refresh the tables of docs/ART_PASS.md
python tools/artgen/icon.py                  # app icon -> godot/icon.png (project + exports)
```

The art pass: rules in [docs/ART_STYLE.md](../../docs/ART_STYLE.md), what is left in
[docs/ART_PASS.md](../../docs/ART_PASS.md). New and redrawn art goes into `redraw/`, drawn with
`artkit.py`; the older modules below keep the assets nobody has redrawn yet.

## Modules
| file | what |
|---|---|
| `artkit.py`, `backdrop_kit.py` | **the shared kit**: ramps, form shading, clusters, outline, dither, animation helpers; 640-periodic backdrop canvas |
| `redraw/` | redrawn sheets, one module per subject, found by themselves (tables in `redraw/__init__.py`) |
| `icon_kit.py`, `icon_names.py`, `icon_check.py`, `icon_sheet.py` | the icon atlas: stamps and plates, the list of cells, the checks, the look-at-it sheet; the drawings are `redraw/icons_*.py` |
| `layout.py`, `layout.json` | the frozen cells / rows / frame counts of every enemy and prop sheet |
| `poses.py` | the pose table of the paper doll: 128 frames |
| `compare.py`, `scene.py`, `style_refs.py`, `inventory.py` | comparison sheets, zone stills, the images of ART_STYLE.md, the tracker |
| `boxes.py` | how much of an enemy sheet lies outside its hurtbox, how much of the box is drawn |
| `reproduce.py`, `test_artkit.py` | byte-for-byte check, unit tests (both through `verify.py`) |
| `palette.py` | master palette + greyscale ramp for tintable parts + suggested tints |
| `painter.py` | the painter under the Slackwater's foes and props (`redraw/tide_*.py`) |
| `raster.py` | mask primitives (ellipse/capsule/polygon/line), outline, auto-shading |
| `rig.py` | character skeleton (FK arms, IK legs); `ANIMS` = row order |
| `parts.py` | paper-doll layers: the `VARIANTS` registry, occlusion, item data (rarity, weapon class) |
| `characters.py` | writes `characters/<layer>/<layer>_NN.png`, `anim.json`, `parts.json` |
| `redraw/doll_kit.py`, `redraw/doll_*.py` | the paper doll: canvas, depth slots, hand-placed `Art` grids; then one module per kind of part (body, face, hair, hats, tops, bottoms, capes, hip, face accessories, weapons), each with its table of variants |
| `doll_look.py`, `doll_check.py` | outfits straight from the part functions as a picture; the alignment check (every hat x every hair style, garments, a sample of outfits; also run by `verify.py`) |
| `companions_data.py`, `companions_art.py`, `companions_preview.py`; `redraw/companions_*.py` | the companions: their table (colours, accessories, perks); the manifest with the anchors; a contact sheet of all of them; the drawings (`_kit` frames as letters painted with one key per colour, `_a _b _tide _c _d _dusk _giant` the species, `_naps` asleep, `_wear` the accessories, `_sheets` the layout) |
| `cos_catalog.py`, `cos_preview.py` | the cosmetics catalogue `godot/data/cosmetics.json` (sets, sources), thumbnails, badges, the hub mirror; contact sheets composed like the game |
| `enemies.py` | builds the enemy sheets, glow overlays and `enemies.json`; the kinds are in `redraw/` |
| `giant_art.py`, `redraw/fathom_*.py` | Old Fathom, the giant: packs its pieces and writes `giant/giant.json`; the drawings: `_kit` the painter (parts modelled as a relief, lit once, cut into flat tones), `_head`, `_crown`, `_beard`, `_hands` (one rig, a pose is a table of joints), `_arms`, `_props`, `_foes` |
| `tiles.py` | biome tilesets (`BIOMES`): one atlas layout + JSON schema; the tiles are in `redraw/<biome>_tiles.py` |
| `backgrounds.py` | builds the 3 parallax layers per biome, 640-periodic (drawn in `redraw/<biome>_bg.py`) |
| `moves.py`, `moves_poses.py` | the weapon classes' own attacks: poses and times, and the packs `characters/moves/<class>.pack` (docs/ASSETS.md, Weapon moves); `moves.py hammer` writes one class again |
| `moves_preview.py` | a class's rows as a sheet, or a GIF at real speed beside the plain slashes, without writing anything |
| `props.py` | builds the prop sheets and `props.json`; the drawings are in `redraw/` |
| `vfx.py` | lays out the effect sheets and `vfx.json`; drawings: `redraw/fx_*.py` (tables `VFX`) |
| `font.py`, `redraw/ui_font.py` | ASCII pixel fonts (5x7 regular / bold / outline, 7x10 large): the letters as text, and their spacing and kerning, written into the sheets' `.import` files |
| `redraw/atmosphere.py`, `atmosphere_front.py`, `atmosphere_frame.py`, `atmosphere_lamps.py`, `atmosphere_weather.py` | the air in front of the play (`assets/atmosphere/`): mist, light shafts, insects, ash; the dark shapes close to the camera and the masses in the upper corners; the regions' lamps; what the weather lets fall |
| `ui.py` | packs the item icon atlas (`redraw/icons_*.py`) and writes `ui/ui.json` |
| `ui_kit.py`, `frontend_art.py` | the manifests `ui/kit/kit.json` and `ui/frontend.json` |
| `redraw/ui_*.py` | the interface (docs/art/UI_STYLE.md): `ui_frames` every nine-slice, bar and fitting, `ui_font` the letters, `ui_glyphs` gamepad buttons, `ui_icons` HUD icons and emotes, `ui_marks` quest marks and badges, `ui_small` cursor, bubbles and slot silhouettes, `ui_title` title screen and logo, `ui_map` the world map, `ui_quiver` the ranged weapons' quiver, `ui_glow` the focuses' glow meter, `ui_signs` the signs for sounds |
| `ui_sheet.py` | all frames at a realistic size on one sheet (`docs/art/ui_pieces.png`) |
| `npc_art.py` | manifest of the named people (`npcs/npcs.json`) with the stalls and quest marks; the people themselves: `redraw/people_kit.py`, `redraw/portraits.py` and one module per person |
| `instruments_art.py`, `redraw/instruments_*.py`, `redraw/furnish_music.py` | the playable instruments: manifest with the doll rows each one uses, cells held over the doll, notes, icons, lodging stands; run it for the look-at sheet `docs/art/instruments.png` |
| `icon.py` | application icon (hanging lantern in an arch, 32x32 scaled 8x to 256x256); standalone |
| `compose.py`, `preview.py`, `preview_all.py` | tinting/stacking helpers + preview output |

## Character format
48x48 cells, feet anchor (24,46), facing right. Sheet = 6 cols x 33 rows (288x1584):
idle, run, jump, fall, dash, slash_side, slash_up, slash_down, hurt, death, wall_slide, then
idle_b, idle_c, sit, lean, cheer, wave, dance, mine, forage, fish, craft, then the ranged rows aim_side, aim_up,
aim_high, aim_down, air_side, air_up, air_high, air_down, air_low, run_aim, run_aim_up.
Layer order (back→front): cape, hair_back, body, bottom, top, hip, face, mouth, brows, face_acc,
hair, headgear, weapon. Masks `<stem>_dye.png`: R secondary, G trim, B glow, A pattern coordinate.
Tintable layers are greyscale — multiply by a colour in the engine (`modulate`).

### How layering stays correct
Every part is drawn from the same per-frame `Skeleton`. Each segment sits in a depth
slot (back leg 0, back arm 1, front leg 2, torso 3, head 4, front arm 5). After a layer is
drawn, its pixels are erased wherever the body has a higher slot — that is what lets the
front forearm show over a jacket while the engine just stacks PNGs in a fixed order.

### Adding a variant
Write `def robe(sk, cv): ...` in the part's `redraw/doll_*.py` (garments: `doll_garment.py`, cloth:
`doll_cloth.py`, head pieces: an `Art` grid in the head frame, rules in `doll_kit.py`) and append a row
to the module's table: numbers are saved, so append only. In the layers `redraw/doll_tide.py` and then `doll_dusk.py` add to
(cape, bottom, top, hip, face_acc, headgear) their `ROWS` come after the layers' own tables, and the `ROWS` of
`redraw/doll_tally.py` (the challenges' shop) after those, then `redraw/doll_named.py` (named gear, weapons
81-94 too; the pieces of a darkened world are the last rows of each layer), then `redraw/doll_deeds.py` (deeds),
then `redraw/doll_giant.py` (Old Fathom: two named pieces and a set), then `redraw/doll_eaves.py` (act 7: two sets, and
weapons 95-100): new rows go into the last module. Look at it with `doll_look.py`, run
`doll_check.py <layer>`, regenerate. Add a matching icon if it is an item: its id at the end of
`icon_names.py`, its stamp in `redraw/icons_*.py`.
New animation: add to `rig.ANIMS` + its poses in `poses.py` (max 6 frames per row).

### Ranged rows and weapons
Rows 22-32 (docs/RANGED.md) are posed by `poses._aim`: both hands on pixel centres of one line along
the aim, the far arm (`arm_b`) stretched out with the bow, the near one drawing in front of the chest
with an elbow set by hand (`Pose.fore`). `Pose.draw` is how far the string is drawn (None = an
ordinary row), `Pose.nocked` whether an arrow lies on it, `Pose.throw` the phase of a sling in the
slash rows. Bows, arbalests and slings are `redraw/doll_ranged.py` (weapon 33 and up, in threes):
the wisplamps, spindles and censers of docs/MAGIC.md are `redraw/doll_magic.py` (57 and up, in threes; lamps and
pots are hand-placed `Stamp`s); 81-94 are named gear, one per class, in `redraw/doll_named.py`; 95-100 the Daybright bow, arbalest, sling, wisplamp,
spindle and censer in `redraw/doll_eaves.py`. New weapon variants go in a module after that one, and `parts.weapon_class` has to know their classes. Strings and cords are `thread`s: outlined against
the background, not on the body.

### Death / hats / ground
`Pose.hat` can knock headgear off (`(x, y, rot, 'air'|'ground')`); `parts.trim_cell` keeps every layer above row 47.
