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

import parts as P
import parts_extra as PX
import rig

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


def render_sheet(layer, vi, frames=None):
    """(sheet RGBA, dye mask RGBA or None) for one variant."""
    frames = frames or _frames()
    sheet = np.zeros((SHEET_H, SHEET_W, 4), dtype=np.uint8)
    mask = np.zeros((SHEET_H, SHEET_W, 4), dtype=np.uint8)
    for row, col, sk, bcv in frames:
        cv = P.render_part(layer, vi, sk, bcv)
        y, x = row * rig.CELL, col * rig.CELL
        sheet[y:y + rig.CELL, x:x + rig.CELL] = cv.rgba
        opaque = cv.rgba[..., 3] > 0
        m = np.zeros((rig.CELL, rig.CELL, 4), dtype=np.uint8)
        m[..., :3] = cv.dye
        anchor = sk.head if layer == "headgear" else sk.hip
        if layer in PATTERNED:
            m[..., 3] = _pattern_codes(cv, anchor)
        m[~opaque] = 0
        mask[y:y + rig.CELL, x:x + rig.CELL] = m
    if not mask.any():
        mask = None
    return sheet, mask


# Headgear that sits on the hair instead of over it (bands, circlets, crowns, goggles): the
# hair stays whole. Every other hat gets a hair mask (`headgear_NN_hair.png`).
HAIR_KEEP = {"Headband", "Silver Circlet", "Leaf Crown", "Delver Goggles", "Flower Crown",
             "Geode Circlet", "Emberlore Circlet", "Barkhide Antler Crown", "Paper Party Crown",
             "Seal-Bearer's Circlet", "Beacon Crown"}


def hair_cut_sheet(sheet, frames):
    """Per-hat hair mask (alpha 255 = hide hair / hair_back there), frame by frame, from the
    hat's own pixels: in every column the hat covers, hair above the hat's lowest pixel is
    under (or poking through) it; near the head, hair rising above the hat's top is cut too.
    Only around the head and only while the hat is on it (a hat knocked off in the death row
    cuts nothing)."""
    out = np.zeros_like(sheet)
    C = rig.CELL
    for row, col, sk, _ in frames:
        y0, x0 = row * C, col * C
        hat = sheet[y0:y0 + C, x0:x0 + C, 3] > 0
        if not hat.any():
            continue
        hx_, hy_ = sk.head
        ys, xs = np.nonzero(hat)
        if abs(xs.mean() - hx_) > 9 or abs(ys.mean() - hy_) > 11:
            continue                       # knocked off: lying away from the head
        cut = np.zeros((C, C), dtype=bool)
        near = np.zeros((C, C), dtype=bool)
        near[max(0, int(hy_) - 18):min(C, int(hy_) + 10), max(0, int(hx_) - 13):min(C, int(hx_) + 14)] = True
        top = ys.min()
        for x in np.unique(xs):
            bottom = ys[xs == x].max()
            cut[:bottom + 1, x] = True
        cut[:top, :] |= True
        cut &= near & ~hat
        m = np.zeros((C, C, 4), dtype=np.uint8)
        m[cut] = (255, 255, 255, 255)
        out[y0:y0 + C, x0:x0 + C] = m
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
        if layer == "headgear" and P.VARIANTS[layer][vi][0] not in HAIR_KEEP:
            cut = hair_cut_sheet(sheet, frames)
            if cut is not None:
                cpath = os.path.join(d, stem + "_hair.png")
                Image.fromarray(cut, "RGBA").save(cpath)
                write_image_import(cpath)
                written.add(cpath)
    return written


def build(out_root, written=None):
    """All sheets and manifests. `written`: the sheets are already drawn (`generate.py -j`)."""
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
            if layer in PX.RARITY and i < len(PX.RARITY[layer]):
                item["rarity"] = PX.RARITY[layer][i]
                item["icon"] = {"sheet": "res://assets/ui/icons.png", "id": item["id"]}
            if layer == "weapon" and i < len(PX.WEAPON_INFO):
                cls, reach, feel = PX.WEAPON_INFO[i]
                item["weapon_class"] = cls
                item["reach_px"] = reach
                item["feel"] = feel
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
