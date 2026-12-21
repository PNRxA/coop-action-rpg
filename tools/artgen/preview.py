"""Preview/contact-sheet builder (writes into preview/, not shipped to the game)."""
from __future__ import annotations

import os
import sys

import numpy as np
from PIL import Image, ImageDraw

import compose as C
import rig
from palette import SKIN_TONES, HAIR_TINTS, CLOTH_TINTS, hx

BG = (58, 52, 74, 255)

OUTFITS = [
    # face, hair, hair_back, headgear, top, bottom, cape, weapon, skin, hair tint, cloth tints (top,bottom,cape,hat)
    dict(face=1, hair=1, hair_back=None, headgear=None, top=1, bottom=1, cape=1, weapon=1,
         skin=0, hc=0, cl=(0, 6, 1, 3)),
    dict(face=3, hair=3, hair_back=1, headgear=2, top=2, bottom=3, cape=None, weapon=2,
         skin=1, hc=4, cl=(4, 6, 0, 4)),
    dict(face=2, hair=4, hair_back=2, headgear=3, top=3, bottom=2, cape=2, weapon=3,
         skin=2, hc=2, cl=(7, 6, 1, 7)),
    dict(face=1, hair=2, hair_back=None, headgear=1, top=1, bottom=2, cape=2, weapon=1,
         skin=3, hc=1, cl=(2, 3, 2, 1)),
    dict(face=3, hair=1, hair_back=None, headgear=None, top=2, bottom=1, cape=1, weapon=3,
         skin=4, hc=3, cl=(1, 6, 4, 0)),
    dict(face=6, hair=8, hair_back=None, headgear=7, top=4, bottom=6, cape=3, weapon=7,
         skin=1, hc=1, cl=(4, 3, 3, 1)),
    dict(face=5, hair=10, hair_back=4, headgear=9, top=7, bottom=5, cape=5, weapon=6,
         skin=2, hc=3, cl=(7, 7, 1, 7)),
    dict(face=8, hair=7, hair_back=3, headgear=4, top=9, bottom=7, cape=4, weapon=4,
         skin=0, hc=2, cl=(2, 6, 0, 2)),
]


def outfit_cfg(o):
    cl = [CLOTH_TINTS[i] for i in o["cl"]]
    return {
        "cape": (o["cape"], cl[2]),
        "hair_back": (o["hair_back"], HAIR_TINTS[o["hc"]]),
        "body": (1, SKIN_TONES[o["skin"]]),
        "bottom": (o["bottom"], cl[1]),
        "top": (o["top"], cl[0]),
        "face": (o["face"], None),
        "hair": (o["hair"], HAIR_TINTS[o["hc"]]),
        "headgear": (o["headgear"], cl[3]),
        "weapon": (o["weapon"], None),
    }


def on_bg(img, bg=BG):
    base = np.zeros_like(img)
    base[...] = bg
    return C.over(base, img)


def up(arr, k):
    return Image.fromarray(arr, "RGBA").resize((arr.shape[1] * k, arr.shape[0] * k), Image.NEAREST)


def character_sheets(root, out):
    os.makedirs(out, exist_ok=True)
    sheets = [C.compose(root, outfit_cfg(o)) for o in OUTFITS]
    # full anim contact sheet per outfit, stacked horizontally
    k = 3
    tiles = [up(on_bg(s), k) for s in sheets[:3]]
    W = sum(t.width for t in tiles) + 8 * (len(tiles) - 1)
    img = Image.new("RGBA", (W, tiles[0].height), (20, 18, 28, 255))
    x = 0
    for t in tiles:
        img.paste(t, (x, 0))
        x += t.width + 8
    img.save(os.path.join(out, "chars_all_anims.png"))

    # lineup: idle frame 0 of all outfits + several key frames, 6x
    keys = [("idle", 0), ("run", 1), ("run", 4), ("jump", 1), ("fall", 0), ("dash", 1),
            ("slash_side", 0), ("slash_side", 1), ("slash_side", 2), ("slash_up", 2),
            ("slash_down", 2), ("hurt", 0), ("death", 3), ("wall_slide", 0)]
    rows = {n: i for i, (n, *_r) in enumerate(rig.ANIMS)}
    c = rig.CELL
    grid = np.zeros((len(OUTFITS) * c, len(keys) * c, 4), dtype=np.uint8)
    for oi, s in enumerate(sheets):
        for ki, (n, f) in enumerate(keys):
            grid[oi * c:(oi + 1) * c, ki * c:(ki + 1) * c] = C.cell(s, rows[n], f)
    bg = on_bg(grid)
    # draw ground line + anchor
    for oi in range(len(OUTFITS)):
        bg[oi * c + 47, :, :3] = (90, 82, 110)
    up(bg, 4).save(os.path.join(out, "chars_keyframes.png"))

    # GIFs
    for name, oi in (("run", 0), ("slash_side", 1), ("idle", 2), ("run", 2), ("slash_up", 0),
                     ("slash_down", 1), ("death", 0), ("dash", 1)):
        r = rows[name]
        n, fps = rig.ANIMS[r][1], rig.ANIMS[r][2]
        frames = []
        reps = 3 if name not in ("death",) else 1
        for _ in range(reps):
            for f in range(n):
                frames.append(up(on_bg(C.cell(sheets[oi], r, f)), 6).convert("P", palette=Image.ADAPTIVE))
        frames[0].save(os.path.join(out, f"gif_{name}_{oi}.gif"), save_all=True,
                       append_images=frames[1:], duration=int(1000 / fps), loop=0, disposal=2)
    return sheets


if __name__ == "__main__":
    root = sys.argv[1] if len(sys.argv) > 1 else "godot/assets"
    out = sys.argv[2] if len(sys.argv) > 2 else "preview"
    character_sheets(root, out)


def parts_catalog(root, out, anim_row=0, frame=0, name="parts_catalog.png"):
    """Every variant of every layer on a neutral base character (idle frame)."""
    import parts as P
    base = dict(face=1, hair=1, hair_back=None, headgear=None, top=1, bottom=1, cape=None, weapon=None,
                skin=0, hc=0, cl=(0, 6, 1, 3))
    rows = []
    tints = {"hair": HAIR_TINTS[2], "headgear": CLOTH_TINTS[4], "top": CLOTH_TINTS[2],
             "bottom": CLOTH_TINTS[3], "cape": CLOTH_TINTS[1]}
    c = rig.CELL
    maxn = max(len(P.VARIANTS[l]) for l in ("hair", "face", "headgear", "top", "bottom", "cape", "weapon"))
    for layer in ("hair", "face", "headgear", "top", "bottom", "cape", "weapon"):
        cells = []
        for i in range(len(P.VARIANTS[layer])):
            o = dict(base)
            o[layer] = i + 1
            if layer == "hair":
                pair = {e[2]: k + 1 for k, e in enumerate(P.VARIANTS["hair_back"])}
                o["hair_back"] = pair.get(i + 1)
            cfg = outfit_cfg(o)
            if layer in tints:
                key = "hair" if layer == "hair" else layer
                cfg[key] = (cfg[key][0], tints[layer])
                if layer == "hair":
                    cfg["hair_back"] = (cfg["hair_back"][0], tints[layer])
            s = C.compose(root, cfg)
            cells.append(on_bg(C.cell(s, anim_row, frame)))
        while len(cells) < maxn:
            cells.append(on_bg(np.zeros((c, c, 4), np.uint8)))
        rows.append(np.concatenate(cells, axis=1))
    img = np.concatenate(rows, axis=0)
    up(img, 4).save(os.path.join(out, name))
