# Art bake-off: is a full redraw worth it?

**Short answer: yes for the world, the bosses, the big enemies and the portraits. Partly for the player. Not as a priority for the UI frames.** Start with a few cheap engine changes, because the game currently hides some of the best new frames.

Look at these first:

1. `ingame/compare_walk_2x.png`: the first biome, same moment, current and redrawn (real game captures)
2. `ingame/compare_hub_2x.png`: the hub and Wick's dialogue
3. `gifs/colossus_slam.gif`, `gifs/stonehorn_attack.gif`, `gifs/player_run.gif`

## What is here

| Path | Content |
| --- | --- |
| `sheets/` | "current \| redrawn" sheets, same frames in the same order, at 1x and 4x. The parallax layers are whole at 1x and cropped at 4x |
| `gifs/` | 4x GIFs, current left, redrawn right |
| `ingame/` | 640x360 captures of the real game with both sets of art, and 2x side-by-sides. `sheets/7_ui_mock_*` is the only mock-up |
| `player_compat.png` | eight outfits of *existing* cosmetics on the new body and poses |
| `assets/` | the 58 redrawn files, same paths and sizes as in `godot/assets` |

Code: `tools/artgen/bakeoff/` (`generate.py` rebuilds everything in about 15 s; `ingame/capture.sh` makes the captures; `STYLE.md` is the style guide). It writes only into `previews-tmp/`.

Notes on the GIFs: they hold some frames (wind-up, last frame) longer than the game does, equally on both sides. The Shellgrub has no attack row, in either version, so it has walk, idle and death GIFs only.

## Verdict per group

| # | Group | Better version | How much |
| --- | --- | --- | --- |
| 1 | Player | redrawn | moderate |
| 2a | Shellgrub (small) | redrawn in motion, about even standing still | small to moderate |
| 2b | Stonehorn (large) | redrawn | large |
| 3 | Lantern Colossus | redrawn | very large |
| 4 | Tiles and parallax | redrawn | very large |
| 4 | Six props | redrawn for chest and breakables, about even for the rest | moderate |
| 5 | Wick's portrait | redrawn | very large |
| 5 | Wick's sprite | redrawn | large, with a design question |
| 6 | Icons | redrawn | moderate (the current set is already good) |
| 7 | UI frames and bars | mostly taste | small |

### 1. Player
Better: the face reads at 1x, the cap has a crown, bill and feather, the cloak has folds and lag, the run has a real stride, the side slash coils and lunges, the pick looks like a pick.
Not better: the figure is about 3 px taller and more top-heavy; hair clumps vanish in dark hair tints; cheer, wave and dance are still cramped because the arms are short; the longblade still reaches only about 22 px of the 30 px hitbox. The sheathed blade got a navy scabbard, a small redesign. At 1x a player will notice the gain, but it is not dramatic.

### 2. Enemies
**Stonehorn**: shoulder mass, low head, real wind-up (rears, then coils and scrapes), a gallop, and a collapse into slabs instead of a noise dissolve. The build drifts towards bear or boar, and the current one's four separate legs are easier to read at rest. It is about 4 px taller at idle.
**Shellgrub**: the inchworm walk is far livelier than the current one-pixel bob. But the crystal is big and competes with the eyes, and the current round shell is a calmer, simpler shape.

### 3. Lantern Colossus
The largest single gain among the sprites: masonry with mass, lantern light on the stone, both fists overhead, a death in blocks. Weak points: busy at the waist, volley arms spread less than now, a faint smear in the slam. Its idle is 75 px wide against 63, so more arm sits outside the hurtbox.

### 4. First biome
**Parallax**: the clearest improvement in the whole test. A flat violet haze becomes a buried city with depth. It is a little brighter (mean luminance 49 against 43.5) and has more detail, so it competes slightly more with the action. The near layer gains least.
**Tiles**: the noisy, gridded rock becomes calm, and the thick moss lip makes the floor line obvious. The lip is saturated and still repeats every 16 px, and buried slabs can line up in rows.
**Props**: the chest and the breaking pot and crate are clearly better. The current shrine and waypoint say "active" louder thanks to their halo. The current signpost is slightly clearer at 1x. By a simple count, the redrawn props have *more* isolated pixels than the current ones (signpost 56 per 1000 against 9), so a real pass should calm them down.

### 5. Wick
The current portraits are game sprites enlarged about three times; a native 48x48 portrait is a different class. Beside the ten old portraits it looks like another game, so portraits must be redone as a set. The sprite now has a face, a beard, a satchel and a clear talking gesture. He is stockier than the player, his coat is browner, and he leans towards a stock wizard: a design pass should pull him back to "lamplighter". His body also moved behind the pole, so a player standing by him overlaps him more.

### 6. Icons
The current atlas is good, so the gain is smaller. Best: fish, moss, crystal, maul, ore, potions with different shapes, Cinder Bolt, Gyre Cut. About even: the swords, amber (a bit egg-like), Lantern Pulse. Weak: Rootquake reads partly as a plant, Rime Thistle is still a star.

### 7. UI
The current violet set is clean and works. The new brown and brass set ties in with the lantern theme and has a stronger hover state and red bar, but it is a change of taste more than of quality. It also clashes with everything not redrawn (`slot_<rarity>`, `ui/kit/*`, key caps), so it is all or nothing. The old portrait frame is cleaner than the new one.

## The engine hides some of the art

Seen in the captures, and true of both sets:

- **Wind-ups are flooded with flat red** (stun with flat yellow) in `nodes/enemy.rs`. The drawn telegraph disappears under it (`ingame/compare_brute_2x.png`, `compare_boss_2x.png`). A red rim, or a much weaker pulse, would show it.
- **The Colossus stands in `idle` during the slam wind-up.** The fists-overhead frame flashes by for about 0.1 s after it. Holding slam frame 1 during the wind-up needs a small client change.
- **Lanterns overexpose sprites near them.** Skin, beards and yellow cloth clip to one flat tone. No palette fully fixes that.
- **`enemies.glow_overlay` drops cream and white**, which leaves dark holes in bright lanterns. The new Colossus ships its own overlay.

These would improve today's art too, at a fraction of the cost of a redraw.

## What a full pass involves

Counted from the generators and manifests:

| Category | Amount | Done here |
| --- | --- | --- |
| Paper-doll parts | 317 variants on 80 frames each: 44 tops, 44 headgear, 34 hair + 15 back pieces, 32 weapons, 30 bottoms, 26 capes, 21 eyes, 20 mouths, 17 face accessories, 14 hip, 10 brows, 10 bodies. Plus 258 dye masks and 34 hair masks, which are derived | 11 variants |
| Enemies | 17 kinds, 473 frames (Soughmother alone 122 frames of 160x160), 11 effect sheets | 3 kinds, 66 frames, 2 effect sheets |
| Tilesets | 4 biomes x 64 tiles | 1 biome |
| Parallax | 12 layers | 3 |
| Props | 49 sheets, 337 frames | 6 sheets |
| NPCs | 10 sprites, 22 portrait cells, stalls, quest marks | 1 sprite, 2 cells |
| Icons | 252 atlas cells | 18 |
| UI | 65 files including the kit, frames, glyphs, emotes and 20 badges | 20 files |
| Other | 14 effect sheets, 10 companions, 80 furnishings, 6 walls, 6 floors | none |

### Size of the work

The unit is one **run**: one artist agent on one brief, like the seven here (each took 6 to 10 minutes and 155,000 to 245,000 tokens, plus review). This is an extrapolation from seven samples, not a measurement, and it assumes one round of drawing.

| Category | Runs | Note |
| --- | --- | --- |
| Portraits and NPCs | 6-8 | 10 more portraits, 9 more sprites |
| Three more biomes (tiles + parallax) | 6-8 | most visible result per run |
| Regular enemies | 6-8 | 12 more kinds, about two per run |
| Two more bosses | 3-5 | Soughmother is the big one |
| Props | 5-7 | 43 more sheets |
| Icons | 7-10 | 234 more cells |
| Paper doll | 15-20 | about 20 variants per run |
| UI, glyphs, badges | 2-4 | all or nothing |
| Effects, companions, lodgings | 5-7 | |
| **Total** | **55-77** | allow the same again for corrections and joining it up |

Drawing can run in parallel. The slow part is a person looking at each batch and deciding.

## Proposed order

1. **Engine fixes** listed above.
2. **Finish the ruins** from this slice: fix the notes above, the remaining enemies (Gloam Moth, Bloomspitter, Driplurk) and the props seen there. Ship it as a unit, so the first hour of the game is consistent.
3. **All portraits, then the NPC sprites.** Small, high impact, low risk.
4. **Caverns, Cinderworks, Galewell**: each biome with its tiles, backdrop, props and enemies together, then its boss.
5. **Paper doll**: new poses, body and face first. The existing cosmetics regenerate on the new poses by themselves (`player_compat.png`), so this can stop at any point. Then the default gear, then sets.
6. **Icons and UI** last, and the UI only if the owner prefers the brass look.

**A smaller option:** steps 1 to 3 plus the parallax layers of the other biomes, about 15-20 runs, gives most of the visible gain.

## Risks

- **Mixed styles** while the pass is under way. This is the biggest risk. Ship by biome or by complete set, never by single asset.
- **Paper-doll alignment.** New poses only work if all 317 variants are regenerated together. Eight existing outfits fit with no visible misalignment; that is a sample. The new hair pokes out behind the Horned Helm.
- **Hair masks** are cut from each hat's own pixels, so they follow automatically, but every new hat and hair needs looking at together (34 masks x 34 styles).
- **Look composition.** `compose-check` compares two composition paths over the same sheets; it holds no stored picture, so new art does not break it. It passed with the redrawn slice (24 of 24 looks identical). I found no other golden image test.
- **`verify.py`** has one failure on the redrawn tree: 9 uncovered torso pixels under `top_01`. It measures with the old poses; with the new ones the count is 0. The pose table must move into `rig.py` first.
- **Reproducibility.** The redrawn modules produce identical bytes on a second run. The kit uses more floating-point shading than the current code, so another numpy or CPU could in principle move a pixel: pin the versions, or check in CI.
- **Import files.** Same names and sizes mean `.import` files and ids stay. New sheets (for example a glow overlay) need new ones.
- **Texture memory** does not change: canvases are identical. Bigger cells would cost: the character folder is already about 740 MB if every sheet were unpacked at once, which is why it is composed on demand.
- **Hitboxes.** The Colossus and Stonehorn are bigger than before, so play-test reach and fairness.

## Checks

- `python3 tools/artgen/verify.py` passes and a full `generate.py` leaves `godot/assets` unchanged.
- All 58 files have the size of the file they replace.
- The game ran with the redrawn slice in the hub, Mossgate Walk and the Colossus arena. I did not play it by hand, test multiplayer, or view it on a real screen.
- Every tint shown is the default look or the sheet's fixed tints; other dyes and skin tones were not reviewed.
