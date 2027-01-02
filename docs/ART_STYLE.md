# Art style

The rules that make separately drawn parts look like one game. Read this before drawing anything;
the tools are in `tools/artgen/` (`artkit.py`, `redraw/`), the inventory of what is left is
[ART_PASS.md](ART_PASS.md), sizes and file formats are in [ASSETS.md](ASSETS.md).

The look in one line: **a dark, buried world lit by small warm lights; chunky hand-cut shapes with
few, flat, hue-shifted tones; quiet surfaces and loud edges.** The game renders 640x360 with 16x16
tiles, nearest filtering, whole-number scaling. Every pixel is seen, so every pixel is decided.

All art is original. Never copy or imitate a character, enemy, logo or look of another game.

## 1. Silhouette first

- Fill the sprite solid black at 1x. If you can't tell what it is and which way it faces, stop and
  change the shape; shading will not save it.
- One big shape, one or two medium ones, then small accents. Exaggerate the one feature that
  names the thing (the Stonehorn's horn, the Shellgrub's shell, the Colossus's fists).
- No perfect ellipses, ruler boxes or parallel tangents. Build outlines from `Spr.blob()` with
  hand-placed points, or place pixels by hand. Edge runs change length gradually (1, 2, 3, 5, 3,
  2, 1), never 1, 4, 1, 3.

![Sizes](art/sizes.png)

## 2. Palette

Colours come from the ramps in `artkit.py`, dark to light, six tones each.

![Ramps](art/ramps.png)

- **Hue shift**: shadows lean to indigo and violet, lights lean to lantern yellow. Never build a
  shade by only darkening the base colour. Every material shares the same darkest family, which
  is what ties the set together.
- **3 or 4 tones** per material on a sprite, 5 on a boss. At most about five materials per sprite:
  one dominant (60 %), one secondary (30 %), one accent (10 %).
- **Accents**: `EMBER` / `GOLD` (lantern warm) and `TEAL` (crystal, magic). Save the hottest tones
  for eyes, cores, things the player must look at or can use.
- A new material is a new ramp: six tones, luminance strictly rising, same shadow family. Biome
  ramps belong in the biome's module; add one to `artkit.py` only when two groups need it.
  Existing ramps don't change: every sheet depends on them.
- Paper-doll parts are drawn in `GREY` and multiplied by the player's dye: keep most of a part on
  the two middle tones, so pale and dark dyes both work.

| Biome | Dominant | Lit edge | Air | Accent |
| --- | --- | --- | --- | --- |
| Mossy Ruins | aubergine earth, violet stone | saturated moss green | slate blue | lantern amber |
| Crystal Caverns | ink blue facets | cyan frost | deep blue violet | teal, a little rose |
| Cinderworks | soot black, warm brown brick | brass plate | cool slate | ember orange |
| Galewell | pale bone sandstone | frosted sage | dawn teal | rose cloth |
| Slackwater | coral red limestone | salt crust, cream | green black | drowned light, lime gold |
| Plumbless | night-blue dressed slate | silver-lilac, thin and even | orchid and plum dusk | starlight primrose, a little oxblood |
| Eaves | plum-brown walnut, end grain | settled dust, pale oat grey, soft and uneven | dusty morning: mauve-grey to warm haze, bright | butter-yellow daylight, a little hyacinth blue |

## 3. Light

- The light is **above and a little in front**: `artkit.LIGHT`, upper right for a sprite that
  faces right. Tops are light, undersides and the back are dark.
- Shade the **form**, not the outline: `Spr.solid()` cuts the brightness of the inflated shape
  into flat tones. No bands that hug the outline all the way round (pillow shading).
- Far limbs sit in shadow (`bias=-0.2` to `-0.35`, the two or three darkest tones). Near and far
  must separate by value, not by a line.
- The engine adds light on top. A sprite must keep its ramp beside a lantern, so the lightest tone
  covers small planes only (under about 10 % of the sprite).
- Things that carry their own light (the Colossus's chest, a furnace) paint it on themselves: warm
  tones on the planes that face the source, cut hard, no blur.

## 4. Outline and anti-aliasing

- One pixel of `INK` around characters, enemies, props, pickups. Not on tiles (their outer edges
  have their own dark tones), backdrops or effects.
- **Inside** a sprite, parts of the same thing are separated by that ramp's darkest tone, not by
  ink. Ink inside only where one thing overlaps a different one (a hand over a coat).
- On the lit top edge the outline may turn into the ramp's dark tone (`selout`); never lighter
  than that, or the sprite dissolves on pale backdrops.
- Hard alpha only: a pixel is there or not. No semi-transparent edges on sprites. Effects may use
  alpha for smears.
- Hand anti-aliasing (a middle tone in the corner of a step) only inside big shapes of 64 px and
  up. Never against the background.

## 5. Clusters, noise and dithering

![Do and don't](art/do_dont.png)

- A tone cluster is at least 2 pixels, better 4. The only single pixels allowed are deliberate:
  an eye, a metal glint, a spark. `artkit.strays()` counts them. Guide: **under 15 per 1000**
  opaque pixels on props and enemies, under 5 on tiles.
- Texture is a few big quiet shapes, not speckle. If a surface looks empty, make one crack, slab
  or fold, off centre, and leave the rest flat.
- **Dithering never on sprites, props or tiles.** Only in wide soft transitions of backdrops,
  fog and light pools (`artkit.dither`, ordered 4x4).

## 6. Proportions

| Class | Cell | Drawn height, outline included | Notes |
| --- | --- | --- | --- |
| Player, human NPCs | 48x48 | 30-34 px with hair | head about a third of the height, hands and boots big, hitbox 10x26 |
| Tiny (motes, mites) | 16x16 | 7-11 px | one shape, one glow, no limbs |
| Small (Shellgrub, Gloam Moth) | 32x32 | 20-28 px | 2-3 features; reads by outline and one accent |
| Large (Stonehorn, Anvilback) | 40-48 | 32-42 px | mass in the shoulders, small head, legs under the weight |
| Boss | 96-160 | 80-130 px | three times the player's mass; built from big parts that move against each other |
| Interactive prop | 16-48 | as high as the player's chest or more | brighter and warmer than scenery |
| Portrait | 48x48 | bust | drawn natively, never an enlarged sprite |

Feet stand on the sheet's anchor row. Art may overhang the hurtbox by a few pixels (horns, moss,
cloth), but the **solid mass must match it**, and an attack must not hurt where nothing is drawn.

## 7. Readable at 1x

- Judge at 1x on a dark violet (`#2b2239`) and a mid grey-blue (`#3a4050`) background, then in
  the game, in the darkest zone where the thing appears.
- Colour is never the only signal: state also changes shape or pose (a lever leans the other
  way, a lit shrine has a flame).
- Interactive things are brighter, warmer and outlined; scenery is dull and quiet. If a decoration
  looks like it can be picked up, calm it down.
- Only a thing that knows a direction may be shaped like an arrow (a conveyor: the engine mirrors it).
  A signpost carries text, not a direction: a notice square to the reader, no arrow tip, no tail.

## 8. Depth: play layer and backdrop

![Value separation](art/values.png)

| Layer | Mean luminance (0-255) | Contrast | Hue |
| --- | --- | --- | --- |
| Far backdrop | 45-55 | lowest: 3-4 close tones | the biome's air colour |
| Mid backdrop | 35-42 | low; detail only on edges | air colour, darker |
| Rock fill of tiles | 30-45 | almost flat | the dominant material |
| Rock edges, platforms | 60-150 | high | material + lit edge |
| Characters, enemies, pickups | full ramps | highest, ink outline | any |
| Near layer (in front) | under 25 | silhouettes only | ink |

- Things further back lose contrast and saturation and move towards the air colour. Nothing in a
  backdrop is lighter than about 90, except small lit windows.
- Backdrops tile every 640 px and scroll at 0.15 / 0.4 / 1.25. Big structures sit at uneven
  distances so the repeat is not counted.
- **The Eaves are the exception: bright air.** One region is a loft on a dusty morning, so its backdrop stands far above the
  table: far layer 105-120 on average (its slits of daylight up to 230, small), mid layer 85-100, cloth there up to 150; the
  haze gets *lighter* and warmer with distance and what is near is dark. It works because everything one plays with keeps the
  other side: rock fill 45-60 and ink outlines stand dark on it, and what light makes (dust ledges, 210 and more, with
  a dark foot under them) stands brighter than any large plane behind it. Painted beams are one step of the air, no more; dust lying on a
  floor stays under 205, a tone below a ledge. Foes and props there need their ink ring all the way round (no `selout` lighter than tone 1). Check
  new art of the region in grey against both its far haze (`bcae9f`) and its back wall (`4b4156`). No other region does this.
- **Tiles**: the fill is one flat tone up to every shared border, so no feature repeats on the
  16 px grid. Contrast sits on the outer edges: a lit lip on top, facing stones at the sides, a
  dark chipped underside. The walkable line must be the clearest horizontal in the picture.
- Decorations hide the grid: they hang over edges and differ in height.

## 9. Animation

The frame counts are fixed (`layout.json`), so every frame has to do work. Ordinary foes also have rows for what lies
between the blows: a turn, a start, a settling, a look round ([ASSETS.md](ASSETS.md#enemies-suggested)). Each kind in its own way:
what is soft goes first, what is heavy comes late, and what frightens one makes another bold.

- **Anticipate, strike, follow through, settle.** Wind-up: mass moves away from the target
  (squash). Strike: fastest, stretched, the longest silhouette of the row. After it: overshoot,
  then settle.
- Move **mass**, not only limbs: hips and shoulders first, head one beat later, cloth, moss, hair
  and antennae one frame after that (`artkit.lag`).
- Heavy things start slowly and stop late (`ease_in`); light things start at once.
- Loops close (`artkit.wave`) and never bob everything by the same pixel. Breathing is 1 px, with
  parts out of step.
- Feet stay on the anchor row and don't slide while they carry weight.
- Move by whole pixels and redraw; don't rotate or rescale finished pixels.
- **Every weapon class moves its own way** (`tools/artgen/moves_poses.py`): what the body does says how heavy the thing in
  its hands is. The spear drives straight lines, the dagger barely winds up, the hammer takes the whole body down with it
  and is slow to lift, the scythe is set down far out and pulled home. Poses are given by the hands (`hold`): both stay on
  the shaft, the elbows follow. A raised arm goes past the face, not across it. Same blow, other legs in the air.
- **Death** is a staged event: hit, buckle, break into readable chunks, settle as a heap. Never a
  dissolve into noise.

![A wind-up, strike and collapse](art/motion.png)

## 10. Telegraphs

- Every attack that hurts has a pose that says so, held for the whole wind-up. The engine holds
  the wind-up row (or the anticipation frame of the attack row) and draws a pulsing **rim** and a
  weak tint; it does not flood the sprite. So the pose has to say what comes: fists up = slam,
  head down and hoof scraping = charge, chest open and glowing = shot.
- The wind-up silhouette differs clearly from idle: at least a quarter of the outline moves.
- Eyes and cores go from amber to white-hot in the last wind-up frame.
- Ground telegraphs are warm (`EMBER`) shapes on the floor line, as wide as the danger, brightest
  at the edges. Teal and green never mean danger.
- Don't draw the red warning rim into the sheet: the engine owns it (`logic/telegraph_look.rs`:
  red for a wind-up, gold for an opening, and the colour-blind, reduced-flash and high-contrast
  versions). It recolours the outline and adds 1-2 px outside, so leave 2 px free around a wind-up
  pose inside its cell. It stays on until the blow lands, not just until the strike starts.
- Which row and frames are held is decided in `crates/sim/src/enemy_ai/pose.rs` (`windup`, `clip`): a
  `windup`-type row plays once and holds its last frame; an attack row without one holds its
  frame 0 or 1 and the strike goes on from there. A test walks every kind and attack: add new
  ones there.
- Every kind's `death` row is played (the body falls to the floor if it died in the air).

## 11. Glow

`enemies.glow_overlay` copies the emissive pixels of an enemy sheet to `<kind>_glow.png`, which the
game draws unlit, so they stay bright in the dark. It picks

- hot: r >= 220, g >= 120, b <= 170, r - b >= 90 (`EMBER[3..4]`, `GOLD[3..4]`),
- cold: g >= 200, b >= 200, r <= 170,
- cream and white, when at least half of the pixels around the cluster are emissive.

So keep `EMBER` / `GOLD` top tones **off** things that must not glow (brass in shadow uses
`GOLD[1..2]`), and give a glowing heart a hot rim. Props are lit by the engine's light sources
instead. Glow shapes are flat tones; halos are drawn by the engine.

## 12. Effects

Shared helpers and ramps: `redraw/fx_kit.py`. An effect has about a third of a second in a
four-player fight, so it is one clear shape that ends quickly.

- **Whose is it?** Read by shape before colour. *Friendly*: smooth tapered curves, hollow in the
  middle, a pale core line, four-point glints. *Hostile*: angular shards pointing outwards, a dark
  edge, solid in the middle. A foe arriving (`enemy_spawn`) never uses the heal.
- **The bright edge is the hit edge.** Sheets are drawn at their real size and never scaled; the
  shape reaches the hit boundary in its strongest frame and does not promise more.
- **Behind the characters**: areas, waves and channels are drawn under players and foes
  (`nodes/kit_fx.rs`); only slashes, sparks, shots and marks lie on top. After two frames the middle of
  an area is open.
- Strike in the first two frames, then thin out and break into chunks of 2-5 px. No noise dissolve,
  no dither, no confetti. Alpha in three steps (solid, 150, 80). No ink ring, except on objects and
  marks (loot, pings, status marks, the lure).
- **No flash**: at most 220 near-white pixels in a frame (`verify.py` counts them), so no sheet
  depends on the Flashes setting to be safe.

## 13. People

`redraw/people_kit.py` holds what all named people share; one module per person draws the rest
(`wick.py` and `bran.py` are the ones to copy from).

- **One idea per person**, readable in solid black: the smith's iron shoulder, the trader's pack,
  the keeper's hair knot. Nobody is a stock wizard, knight or witch: hats, armour and tools are
  made of this world's things (candle stubs, boiler plate, lamp housings, jars).
- **Portrait**: 48x48 bust in three-quarter view, facing right. Eyes at y 21-24, chin at y 34-39, the
  shoulders cut by the frame, one signature item in view. The panel is one hue in three flat steps; the
  brass frame is the same for everyone. Skin shadows go to plum, never to grey.
- **Talking cell**: open mouth, brows up, a tilt of 3 degrees. Body and item stand still, because
  the game swaps the two cells several times a second.
- **Sprite**: the player's proportions (head 11 px wide, two dark 1x2 eyes, big hands and boots).
  `idle` breathes by 1 px with the head a beat late (`beat`), `talk` has a gesture of its own.
- People use `fx::person_material()`: the hit-flash shader lifts them out of the dark, and they take
  only a share of the lamps around them (`lamp_share`), or the hub's overlapping lights bleach
  them. Still keep most of a person in the middle tones.
- Where a whole fight stands round one great lamp, everybody takes less of it (`lamp_part`, set by zone), and a
  body as large as Old Fathom has a lower ceiling (`giant_material()`): eight lanterns must not bleach a face.

## 14. How to draw and ship a sheet

1. `pip install -r tools/artgen/requirements.txt` (pinned: the art is compared byte for byte).
2. Add a module to `tools/artgen/redraw/` that fills one of the tables described in its
   `__init__.py`. No list to edit: modules are found by themselves. Sheet sizes, rows, frame counts
   and anchors come from `layout.json`; the build stops if they don't fit.
3. Draw with `artkit.Spr`: masks (`blob`, `limb`, `ell`, `poly`, `px`) -> `solid()` for the form ->
   `put()` / `stamp()` for planes and hand-placed details -> `outline()`.
4. `python3 tools/artgen/generate.py enemies` (or `props`, `tiles`, ...), then look at it:
   `python3 tools/artgen/compare.py enemies:shellgrub --out /tmp/cmp` writes "current | redrawn"
   sheets at 1x and 4x and GIFs. Redraw at least once after looking.
5. Delete the old drawing code, run `python3 tools/artgen/verify.py --reproduce` and
   `python3 tools/artgen/inventory.py` (updates ART_PASS.md).

Determinism: use `artkit.sin` / `cos` / `polar` instead of `math`, `raster.hash01` instead of a
random generator, sorted lists instead of sets, and round before comparing.

## 15. Icons

Every cell of `ui/icons.png` (16x16) is a hand-placed stamp drawn through `tools/artgen/icon_kit.py`;
one module per family, `redraw/icons_*.py`. They are seen at 1x on a dark slot 20 px wide, forty
at a time, so an icon is a *sign* first and a picture second.

- **One thing, big, whole.** The body fills most of the middle 14x14 (long side 12-14 px); rows and
  columns 0 and 15 belong to the ink ring. No scenes, no scattered bits, no second object unless
  the pair is the sign (blade + drop = coating).
- **The outline names the thing.** Two items of a family never share a silhouette with other
  colours in it: another bottle, another fish, another cut of stone. Colour comes second (keep the
  item's key colour: players know it).
- **Light from the upper right**, always. Tools and weapons lie on the diagonal, grip lower left,
  head upper right. Bottles, armour, plants stand upright.
- **Tones**: 3-4 of a ramp plus at most one glint of 1-2 px. The edge pixels carry the icon on a
  dark slot: on the shadow side use the ramp's tone 2 (tone 1 only here and there); tones 0 and 1
  are for creases and holes *inside*. Things that are black by nature (soot, iron) get a lit rim.
- Two to three materials. No dither, no speckle, no gradient of single-pixel stripes. Straight
  diagonals step 1:1; curves change run length gradually.
- **Ink** only around the whole and where two different things overlap.
- **Backed icons** say what kind of thing they are by the plate: abilities a round medallion with
  a lit rim, skills a square plate with an ember notch, tree nodes a small stud. The subject stays
  inside the rim, about 9-10 px, in two bright materials at most, and contrasts with its plate.
- **Status marks** (`status_*`) have no plate and are shown at 12x12 in the HUD (pixel rows and
  columns 1, 5, 9 and 13 are dropped) and at 8x8 over heads (only the odd ones are kept): nothing
  thinner than 2 px may matter.
- State and kind never by hue alone: check the grey and colour-blind columns of the sheet.

`python3 tools/artgen/icon_sheet.py out.png potion_ tonic_` shows old and new, silhouettes, every slot
frame, grey, colour-blind and 12x12. `python3 tools/artgen/icon_check.py` looks for twins and lost
edges; `verify.py` runs it.

## Checklist

- [ ] Silhouette reads in black at 1x and in the game's darkest zone
- [ ] Light from above and in front, shadows violet, lights yellow
- [ ] No stray pixels, no pillow shading, no dither
- [ ] Wind-up can't be mistaken for idle; death falls apart in chunks
- [ ] Only what should glow is in the glow overlay
- [ ] Solid mass matches the hurtbox
- [ ] Looks like it belongs beside the Stonehorn, the ruins tiles and the shrine
