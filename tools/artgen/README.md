# artgen — procedural pixel-art generator

Every game sprite in `godot/assets/` is drawn pixel-by-pixel from code here, so the
whole set is regenerable and consistent. Original designs only.

```
pip install -r tools/artgen/requirements.txt
python tools/artgen/generate.py              # rebuild all assets (deterministic)
python tools/artgen/generate.py characters   # one module (characters|enemies|tiles|backgrounds|vfx|ui|frontend_art|props|font)
python tools/artgen/generate.py --preview    # + contact sheets / GIFs / mock scene in preview/
python tools/artgen/verify.py                # mechanical checks (sizes, cell bounds, alpha, seams)
python tools/artgen/icon.py                  # app icon -> godot/icon.png (project + exports)
```

## Modules
| file | what |
|---|---|
| `palette.py` | master palette + greyscale ramp for tintable parts + suggested tints |
| `raster.py` | mask primitives (ellipse/capsule/polygon/line), outline, auto-shading |
| `rig.py` | character skeleton (FK arms, IK legs) and every animation pose; `ANIMS` = row order |
| `parts.py` | paper-doll layer drawing; `VARIANTS` registry |
| `characters.py` | writes `characters/<layer>/<layer>_NN.png`, `anim.json`, `parts.json` |
| `parts_extra.py` | round-2 variants (hair 5-10, faces 4-8, headgear 4-10, tops 4-10, bottoms 4-8, capes 3-5, weapons 4-8) + rarity/weapon metadata |
| `cos_face.py`, `cos_hair.py`, `cos_wear.py`, `cos_head.py`, `cos_back.py`, `cos_weapons.py` | round-3 cosmetics: eyes / mouths / brows / body features, hairstyles, parametric tops / bottoms / headgear, back / hip / face accessories, weapon skins (dye channels, glow, patterns; see docs/COSMETICS.md) |
| `companions_art.py`, `cos_catalog.py`, `cos_preview.py` | companion sheets; the cosmetics catalogue `godot/data/cosmetics.json` (sets, sources), thumbnails, badges, the hub mirror; contact sheets composed like the game |
| `enemies.py`, `enemies2.py` | enemies (Shellgrub, Gloam Moth / Bloomspitter, Stonehorn, Driplurk, Lantern Colossus boss + projectile/telegraph fx) |
| `tiles.py` | biome tilesets (`BIOMES`: ruins, crystal) - same atlas layout + JSON schema; add a biome = add a palette dict |
| `backgrounds.py` | 3 parallax layers per biome, 640-periodic |
| `props.py` | chest, shrine, gate, breakables, spikes, moving platform, drops, merchant NPC, signpost |
| `vfx.py` | slashes, sparks, dust, poof, heal, level-up, loot beams, impacts, damage digits |
| `font.py` | 5x7 ASCII bitmap font (regular / bold / outline) for Godot image-font import |
| `ui.py`, `ui2.py` | icons, 9-slice panels, slots, rarity frames, bars, tabs, tooltip, party frame, menu bg |
| `ui_kit.py` | the UI kit: list rows, inset panel, HUD strip, toast, hint card, scrollbar, focus ring (`ui/kit/`, see docs/UI.md) |
| `frontend_art.py` | input glyphs (key cap, gamepad buttons), HUD frame/portrait/badge, ability slot + cooldown mask, HUD icons, emote bubbles, chat bubble, save-slot cards, title emblem (`ui/frontend.json`) |
| `npc_art.py` | NPCs (composed paper-doll looks + accessories; Mott freehand), dialogue portraits, hub stalls, quest marks (`npcs/npcs.json`) |
| `icon.py` | application icon (lantern + crossed blades, 32x32 scaled 8x to 256x256); standalone |
| `compose.py`, `preview.py`, `preview_all.py` | tinting/stacking helpers + preview output |

## Character format
48x48 cells, feet anchor (24,46), facing right. Sheet = 6 cols x 22 rows (288x1056):
idle, run, jump, fall, dash, slash_side, slash_up, slash_down, hurt, death, wall_slide, then
idle_b, idle_c, sit, lean, cheer, wave, dance, mine, forage, fish, craft.
Layer order (back→front): cape, hair_back, body, bottom, top, hip, face, mouth, brows, face_acc,
hair, headgear, weapon. Masks `<stem>_dye.png`: R secondary, G trim, B glow, A pattern coordinate.
Tintable layers are greyscale — multiply by a colour in the engine (`modulate`).

### How layering stays correct
Every part is drawn from the same per-frame `Skeleton`. Each segment sits in a depth
slot (back leg 0, back arm 1, front leg 2, torso 3, head 4, front arm 5). After a layer is
drawn, its pixels are erased wherever the body has a higher slot — that is what lets the
front forearm show over a jacket while the engine just stacks PNGs in a fixed order.

### Adding a variant
Write `def top_robe(sk, cv): ...` in `parts.py` using `cv.seg(mask, slot, ...)` and the
skeleton points (`sk.hip`, `sk.neck`, `sk.sh_f`, `sk.hand_f`, `torso_frame(sk)`, `head_frame(sk)`),
append `("Robe", _wrap(top_robe))` to `VARIANTS["top"]`, regenerate. Add a matching icon in `ui.py`.
New animation: add to `rig.ANIMS` + a pose function in `POSES` (max 6 frames per row).

### Death / hats / ground
`Pose.hat` can knock headgear off (`(x, y, rot, 'air'|'ground')`); `ground_clip` keeps every layer above row 47.
