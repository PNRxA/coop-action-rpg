"""Builds paper-doll layer sheets + anim/parts manifests."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import parts as P
import parts_extra as PX
import rig

SLOT = {"body": "appearance", "face": "appearance", "hair": "appearance", "hair_back": "appearance",
        "headgear": "head", "top": "chest", "bottom": "legs", "cape": "back", "weapon": "main_hand"}

SHEET_W = rig.COLS * rig.CELL
SHEET_H = len(rig.ANIMS) * rig.CELL


def _frames():
    out = []
    for row, col, name, fi, sk in rig.all_frames():
        out.append((row, col, sk, P.body_slot_map(sk)))
    return out


def layer_files():
    """[(layer, file_stem, vidx)]"""
    res = []
    for layer in P.LAYERS:
        for i, _ in enumerate(P.VARIANTS[layer]):
            res.append((layer, f"{layer}_{i + 1:02d}", i))
    return res


def build(out_root):
    croot = os.path.join(out_root, "characters")
    frames = _frames()
    sheets = {}
    for layer, stem, vi in layer_files():
        sheet = np.zeros((SHEET_H, SHEET_W, 4), dtype=np.uint8)
        for row, col, sk, bcv in frames:
            cv = P.render_part(layer, vi, sk, bcv)
            y, x = row * rig.CELL, col * rig.CELL
            sheet[y:y + rig.CELL, x:x + rig.CELL] = cv.rgba
        d = os.path.join(croot, layer)
        os.makedirs(d, exist_ok=True)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, stem + ".png"))
        sheets[stem] = sheet

    anim = {
        "cell": [rig.CELL, rig.CELL],
        "anchor": list(rig.ANCHOR),
        "anchor_note": "feet bottom-centre; lowest opaque pixel row of standing frames is y=46",
        "facing": "right",
        "columns": rig.COLS,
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
            item = {"id": f"{layer}_{i + 1:02d}", "name": entry[0],
                    "path": f"res://assets/characters/{layer}/{layer}_{i + 1:02d}.png"}
            if layer == "hair_back":
                item["pairs_with_hair"] = f"hair_{entry[2]:02d}"
            if layer == "hair":
                pair = [f"hair_back_{k + 1:02d}" for k, e in enumerate(P.VARIANTS["hair_back"]) if e[2] == i + 1]
                item["hair_back"] = pair[0] if pair else None
            item["slot"] = SLOT[layer]
            if layer in PX.RARITY:
                item["rarity"] = PX.RARITY[layer][i]
                item["icon"] = {"sheet": "res://assets/ui/icons.png", "id": item["id"]}
            if layer == "weapon":
                cls, reach, feel = PX.WEAPON_INFO[i]
                item["weapon_class"] = cls
                item["reach_px"] = reach
                item["feel"] = feel
            lst.append(item)
        parts["layers"][layer] = {
            "tintable": P.TINTED[layer] is not None,
            "tint_channel": P.TINTED[layer],
            "optional": layer not in ("body", "face"),
            "variants": lst,
        }
    parts["tint_note"] = ("Greyscale layers are multiply-tinted. tint_channel groups layers that "
                          "normally share a colour: skin (body), hair (hair + hair_back), cloth "
                          "(each clothing item gets its own dye colour). face and weapon carry "
                          "their own colours - draw untinted.")
    parts["rarity_tiers"] = ["common", "uncommon", "rare", "epic"]
    parts["slot_note"] = ("slot 'appearance' = character-creator choice (not loot); other slots are equippable "
                          "gear with a matching 16x16 icon in ui/icons.png (same id)")
    parts["hair_back_rule"] = "Show hair_back_NN only when the paired hair style is equipped."
    with open(os.path.join(croot, "parts.json"), "w") as f:
        json.dump(parts, f, indent=2)
    return sheets
