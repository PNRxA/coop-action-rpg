"""Builds paper-doll layer sheets + anim/parts manifests.

Per layer variant: `characters/<layer>/<layer>_NN.png` (greyscale or own-colour art, 48x48 cells,
6 columns x one row per animation) and, when the part uses dye channels, glow or patterns,
`<layer>_NN_dye.png` of the same size:

    R  secondary-dye weight (0..255; gradients such as hair tips use the steps between)
    G  trim-dye weight
    B  255 = emissive (stays lit in the dark: drawn again on the unshaded glow overlay)
    A  pattern coordinate: 0 = no pattern here, else 128 + (u % 8) + 8 * (v % 8), where (u, v)
       is the pixel relative to the part's anchor (hips; the head for headgear), so a pattern
       overlay moves with the body instead of swimming over it.

The attacks of the weapon classes that move their own way are in `characters/moves/<class>.pack`
(`moves.py`), in the same format.

Both are imported as Godot `Image` resources (not textures): the game composes every character
into one texture on the CPU (`logic/compose.rs`). `hair_back_NN` uses the number of the hair
style it belongs to.
"""
from __future__ import annotations

import json
import os
import re

import numpy as np
from PIL import Image

import moves
import parts as P
import rig
from redraw import doll_ranged

SLOT = {"body": "appearance", "face": "appearance", "hair": "appearance", "hair_back": "appearance",
        "mouth": "appearance", "brows": "appearance", "face_acc": "appearance", "hip": "appearance",
        "headgear": "head", "top": "chest", "bottom": "legs", "cape": "back", "weapon": "main_hand"}

SHEET_W = rig.COLS * rig.CELL
SHEET_H = len(rig.ANIMS) * rig.CELL


def _frames():
    out = []
    for row, col, name, fi, sk in rig.all_frames():
        out.append((row, col, sk, P.body_slot_map(sk)))
    return out


def file_number(layer, vi):
    """Variant number in the file name (hair_back: the hair style's number)."""
    if layer == "hair_back":
        return P.VARIANTS["hair_back"][vi][2]
    return vi + 1


def layer_files():
    """[(layer, file_stem, vidx)]"""
    res = []
    for layer in P.LAYERS:
        for i, _ in enumerate(P.VARIANTS[layer]):
            res.append((layer, f"{layer}_{file_number(layer, i):02d}", i))
    return res


def _pattern_codes(cv, anchor):
    ys, xs = np.nonzero(cv.pat)
    out = np.zeros((rig.CELL, rig.CELL), dtype=np.uint8)
    ax, ay = int(round(anchor[0])), int(round(anchor[1]))
    out[ys, xs] = 128 + ((xs - ax) & 7) + 8 * ((ys - ay) & 7)
    return out


PATTERNED = ("top", "bottom", "cape", "headgear", "hip", "face_acc")


def render_cell(layer, vi, sk, bcv=None):
    """(RGBA, dye mask) of one frame."""
    cv = P.render_part(layer, vi, sk, bcv)
    m = np.zeros((rig.CELL, rig.CELL, 4), dtype=np.uint8)
    m[..., :3] = cv.dye
    if layer in PATTERNED:
        m[..., 3] = _pattern_codes(cv, sk.head if layer == "headgear" else sk.hip)
    m[~cv.drawn] = 0
    return cv.rgba, m


def render_sheet(layer, vi, frames=None, height=SHEET_H):
    """(sheet RGBA, dye mask RGBA or None) for one variant."""
    frames = frames or _frames()
    sheet = np.zeros((height, SHEET_W, 4), dtype=np.uint8)
    mask = np.zeros((height, SHEET_W, 4), dtype=np.uint8)
    for row, col, sk, bcv in frames:
        y, x = row * rig.CELL, col * rig.CELL
        sheet[y:y + rig.CELL, x:x + rig.CELL], mask[y:y + rig.CELL, x:x + rig.CELL] = render_cell(layer, vi, sk, bcv)
    return sheet, mask if mask.any() else None


def hair_cut(entry, hat, sk):
    """Where the hat of table row `entry` hides the hair in one frame (bool mask, or None): `hat` is
    its RGBA cell. How a hat treats the hair is the row's third field:

    - "press" (default): the hat sits on the hair. Hair above the hat's lower edge is hidden, also
      beside a small hat, where the edge is carried on level.
    - "keep": bands, circlets, crowns, goggles: the hair stays whole.
    - "tuck": hoods and closed helms: all hair is inside, except what shows in the face opening.

    A hat knocked off the head cuts nothing."""
    mode = entry[2] if len(entry) > 2 else "press"
    a = hat[..., 3] > 0
    if mode == "keep" or sk.pose.hat is not None or not a.any():
        return None
    C = rig.CELL
    hx_, hy_ = int(sk.head[0]), int(sk.head[1])
    ys, xs = np.nonzero(a)
    cut = np.zeros((C, C), dtype=bool)
    if mode == "tuck":
        cut[:] = True
        for y in range(hy_ - 5, min(C, hy_ + 6)):         # the opening: in front of the hat's edge
            row = np.nonzero(a[y, :hx_ + 6])[0]
            row = row[row <= hx_ + 3]
            if len(row):
                cut[y, row.max() + 1:] = a[:y, row.max() + 1:].sum(axis=0) == 0
        return cut
    edge = {int(x): int(ys[xs == x].max()) for x in np.unique(xs)}
    left, right = min(edge), max(edge)
    for x in range(C):
        if x < left or x > right:                         # beside the hat: its lower edge near there
            near = [v for k, v in edge.items() if abs(k - min(max(x, left), right)) <= 3]
        else:
            near = [edge[min(edge, key=lambda k: (abs(k - x), k))]]
        cut[:max(near) + 1, x] = True
    return cut


def hair_cut_sheet(entry, sheet, frames):
    out = np.zeros_like(sheet)
    C = rig.CELL
    for row, col, sk, _ in frames:
        box = np.s_[row * C:(row + 1) * C, col * C:(col + 1) * C]
        cut = hair_cut(entry, sheet[box], sk)
        if cut is not None:
            out[box][cut] = 255
    return out if out[..., 3].any() else None


IMPORT_TEMPLATE = """[remap]

importer="image"
type="Image"
{uid}"""


def write_image_import(png_path):
    """Makes Godot import `png_path` as an `Image` resource (keeps an existing uid). Godot fills
    in the rest of the file on its next import."""
    imp = png_path + ".import"
    uid = ""
    if os.path.exists(imp):
        old = open(imp).read()
        if 'importer="image"' in old:
            return
        m = re.search(r'^uid="[^"]*"', old, re.M)
        if m:
            uid = m.group(0) + "\n"
    with open(imp, "w") as f:
        f.write(IMPORT_TEMPLATE.format(uid=uid))


def write_sheets(out_root, only=None, frames=None):
    """Renders the sheets (and masks) of `layer_files()[i]` for i in `only`; returns the paths."""
    croot = os.path.join(out_root, "characters")
    frames = frames or _frames()
    written = set()
    files = layer_files()
    for layer, stem, vi in files if only is None else [files[i] for i in only]:
        sheet, mask = render_sheet(layer, vi, frames)
        d = os.path.join(croot, layer)
        os.makedirs(d, exist_ok=True)
        path = os.path.join(d, stem + ".png")
        Image.fromarray(sheet, "RGBA").save(path)
        write_image_import(path)
        written.add(path)
        if mask is not None:
            mpath = os.path.join(d, stem + "_dye.png")
            Image.fromarray(mask, "RGBA").save(mpath)
            write_image_import(mpath)
            written.add(mpath)
        if layer == "headgear":
            cut = hair_cut_sheet(P.VARIANTS[layer][vi], sheet, frames)
            if cut is not None:
                cpath = os.path.join(d, stem + "_hair.png")
                Image.fromarray(cut, "RGBA").save(cpath)
                write_image_import(cpath)
                written.add(cpath)
    return written


def move_jobs():
    """[(weapon class, layer_files() entry)] that the move packs are made of."""
    return [(cls, f) for cls in moves.table() for f in layer_files()
            if f[0] != "weapon" or P.weapon_class(f[2] + 1) == cls]


def move_art(jobs):
    """{class: {stem: PNG}} of some `move_jobs()`: art, `_dye` and `_hair` like the base sheets."""
    out, cells = {}, {}
    for cls, (layer, stem, vi) in jobs:
        if cls not in cells:
            cells[cls] = [(r, c, sk, P.body_slot_map(sk)) for r, c, _, sk in moves.frames(cls)]
        sheet, mask = render_sheet(layer, vi, cells[cls], moves.height(cls) * rig.CELL)
        cut = hair_cut_sheet(P.VARIANTS[layer][vi], sheet, cells[cls]) if layer == "headgear" else None
        files = out.setdefault(cls, {})
        for end, a in (("", sheet), ("_dye", mask), ("_hair", cut)):
            if a is not None:
                files[stem + end] = moves.png(a)
    return out


def build(out_root, written=None, packed=None):
    """All sheets, move packs and manifests. `written`, `packed`: already drawn (`generate.py -j`)."""
    croot = os.path.join(out_root, "characters")
    if written is None:
        written = write_sheets(out_root)
    # stale files (renumbered hair_back, masks of parts that lost their channels)
    for layer in P.LAYERS:
        d = os.path.join(croot, layer)
        if not os.path.isdir(d):
            continue
        for fn in os.listdir(d):
            p = os.path.join(d, fn)
            if fn.endswith(".png") and p not in written:
                os.remove(p)
                if os.path.exists(p + ".import"):
                    os.remove(p + ".import")

    packs = {cls: {} for cls in moves.table()}
    for part in packed if packed is not None else [move_art(move_jobs())]:
        for cls, files in part.items():
            packs[cls].update(files)
    d = os.path.join(croot, "moves")
    for fn in os.listdir(d) if os.path.isdir(d) else ():
        if fn.removesuffix(".pack") not in packs:
            os.remove(os.path.join(d, fn))
    for cls, files in packs.items():
        moves.pack(os.path.join(d, cls + ".pack"), moves.height(cls), files)

    anim = {
        "cell": [rig.CELL, rig.CELL],
        "anchor": list(rig.ANCHOR),
        "anchor_note": "feet bottom-centre; lowest opaque pixel row of standing frames is y=46",
        "facing": "right",
        "columns": rig.COLS,
        "rows": len(rig.ANIMS),
        "layer_order": P.LAYERS,
        "animations": {
            name: {"row": r, "frames": n, "fps": fps, "loop": loop}
            for r, (name, n, fps, loop) in enumerate(rig.ANIMS)
        },
        "moves": moves.manifest(),
    }
    with open(os.path.join(croot, "anim.json"), "w") as f:
        json.dump(anim, f, indent=2)

    parts = {"layers": {}}
    for layer in P.LAYERS:
        lst = []
        for i, entry in enumerate(P.VARIANTS[layer]):
            num = file_number(layer, i)
            item = {"id": f"{layer}_{num:02d}", "name": entry[0],
                    "path": f"res://assets/characters/{layer}/{layer}_{num:02d}.png"}
            if layer == "hair_back":
                item["pairs_with_hair"] = f"hair_{entry[2]:02d}"
            if layer == "hair":
                backs = {e[2] for e in P.VARIANTS["hair_back"]}
                item["hair_back"] = f"hair_back_{i + 1:02d}" if i + 1 in backs else None
            item["slot"] = SLOT[layer]
            ranged = layer == "weapon" and num >= doll_ranged.FIRST
            rarity = P.RANGED_RARITY.get(num) if ranged else dict(enumerate(P.RARITY.get(layer, []))).get(i)
            if rarity:
                item["rarity"] = rarity
                item["icon"] = {"sheet": "res://assets/ui/icons.png", "id": item["id"]}
            if layer == "weapon" and i < len(P.WEAPON_INFO):
                cls, reach, feel = P.WEAPON_INFO[i]
                item["weapon_class"] = cls
                item["reach_px"] = reach
                item["feel"] = feel
            if ranged:
                item["weapon_class"] = P.weapon_class(num)
                item["reach_px"], item["feel"] = P.CLASS_INFO[item["weapon_class"]]
            lst.append(item)
        parts["layers"][layer] = {
            "tintable": P.TINTED[layer] is not None,
            "tint_channel": P.TINTED[layer],
            "optional": layer not in ("body", "face", "mouth"),
            "variants": lst,
        }
    parts["tint_note"] = ("Greyscale layers are multiply-tinted. tint_channel groups layers that "
                          "normally share a colour: skin (body), hair (hair + hair_back + brows), "
                          "cloth (each clothing item gets its own dye colour). face, mouth and "
                          "weapon carry their own colours. <stem>_dye.png masks add secondary / "
                          "trim channels, glow and pattern coordinates (see characters.py).")
    parts["rarity_tiers"] = ["common", "uncommon", "rare", "epic"]
    parts["slot_note"] = ("slot 'appearance' = cosmetic choice (not loot); other slots are equippable "
                          "gear (variants 1-10 have items and icons in ui/icons.png; later variants are "
                          "appearance-only, see data/cosmetics.json)")
    parts["hair_back_rule"] = "hair_back_NN belongs to hair_NN and is shown only with it."
    with open(os.path.join(croot, "parts.json"), "w") as f:
        json.dump(parts, f, indent=2)
