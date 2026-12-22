"""Fast look at the paper doll while drawing: composes outfits straight from the part functions
(no generate needed), exactly like the game.

    python3 tools/artgen/doll_look.py OUT.png [--rows idle,run] [--scale 4] LOOK [LOOK ...]

LOOK = layer=name or number, comma separated, e.g. "hair=Bob,headgear=2,top=Mystic Robe". Layers not
named take the plain default outfit; `layer=0` leaves one off; `layer=*` draws every variant of it.
A dye triple can follow a colon: "top=4:b0483f/e8c26a/3f6fb0". skin=7a4a35 sets the skin tone.
"""
from __future__ import annotations

import os
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import characters as CH  # noqa: E402
import cos_preview as C  # noqa: E402
import parts as P  # noqa: E402
import rig  # noqa: E402
from palette import hx  # noqa: E402

BG = (43, 34, 57, 255)
WHITE = (255, 255, 255)
SKIN = (224, 172, 130)
DYES = {"hair": ("6b4630", "a8704a", "d49a3a"), "headgear": ("c49a3d", "8a4a3a", "d2533e"),
        "top": ("3c6eaa", "c9b48a", "a8704a"), "bottom": ("6b5a5c", "7a4c36", "c49a3d"),
        "cape": ("b0483f", "d8b070", "8ff0e0"), "hip": ("a8704a", "e8c26a", "d49a3a"),
        "face_acc": ("5a7a8a", "d8b070", "e8c26a"), "face": ("ffffff", "3c96be", "c49a3d"),
        "mouth": ("ffffff", "6b4630", "d49a3a"), "brows": ("4a3020",) * 3, "weapon": ("ffffff",) * 3,
        "body": ("e0ac82", "e8dcc8", "e8dcc8")}
DEFAULT = {"body": 1, "face": 1, "mouth": 1, "brows": 1, "hair": 1, "top": 1, "bottom": 1, "weapon": 2}
FRAMES = [(r, c, name, i, sk) for r, c, name, i, sk in rig.all_frames()]
_bodies, _cells = {}, {}


def number(layer, v):
    if str(v).isdigit():
        return int(v)
    names = [e[0].lower() for e in P.VARIANTS[layer]]
    hits = [i for i, n in enumerate(names) if n == v.lower()] or [i for i, n in enumerate(names) if v.lower() in n]
    assert hits, f"no {layer} named {v}: {names}"
    return hits[0] + 1


def cell(layer, num, r, c, sk):
    """(rgba, mask) of one frame of `<layer>_<num>`, or None when there is no such part."""
    key = (layer, num, r, c)
    if key not in _cells:
        if (r, c) not in _bodies:
            _bodies[r, c] = P.body_slot_map(sk)
        idx = num - 1
        if layer == "hair_back":
            idx = next((i for i, e in enumerate(P.VARIANTS[layer]) if e[2] == num), None)
        _cells[key] = None if idx is None or idx >= len(P.VARIANTS[layer]) else CH.render_cell(layer, idx, sk, _bodies[r, c])
    return _cells[key]


def compose(look, r, c, sk):
    """One frame (48x48 RGBA, glow added) of look = {layer: (number, dyes or None, pattern)}."""
    out, glow = np.zeros((48, 48, 4), np.uint8), np.zeros((48, 48, 4), np.uint8)
    look = dict(look)
    if look.get("hair"):
        look["hair_back"] = look["hair"]
    cut = None
    hat = look.get("headgear")
    if hat:
        cut = CH.hair_cut(P.VARIANTS["headgear"][hat[0] - 1], cell("headgear", hat[0], r, c, sk)[0], sk)
    for layer in P.LAYERS:
        if not look.get(layer):
            continue
        num, dyes, pattern = (tuple(look[layer]) + (None, 0))[:3]
        got = cell(layer, num, r, c, sk)
        if got is None:
            continue
        dyes = dyes or [hx(d)[:3] for d in DYES["hair" if layer == "hair_back" else layer]]
        rgba, g = C.tint_layer(got[0], got[1], *dyes, pattern)
        if cut is not None and layer in ("hair", "hair_back"):
            rgba, g = rgba.copy(), g.copy()
            rgba[cut], g[cut] = 0, 0
        out = C.over(out, rgba)
        glow[rgba[..., 3] > 0] = 0
        glow = C.over(glow, g)
    return C.over(out, glow)


def parse(text):
    """[(label, look)]: more than one if a layer is '*'."""
    look, every = {k: (v, None, 0) for k, v in DEFAULT.items()}, None
    label = []
    for bit in filter(None, text.split(",")):
        layer, v = bit.split("=")
        if layer == "skin":
            look["body"] = (look["body"][0], [hx(v)[:3], hx("e8dcc8")[:3], hx("e8dcc8")[:3]], 0)
            continue
        v, _, dyes = v.partition(":")
        dyes = [hx(d)[:3] for d in dyes.split("/")] if dyes else None
        if dyes:
            dyes = (dyes * 3)[:3]
        if v == "*":
            every = (layer, dyes)
            continue
        n = number(layer, v)
        look[layer] = (n, dyes, 0) if n else None
        label.append(f"{layer} {P.VARIANTS[layer][n - 1][0]}" if n else f"no {layer}")
    if every:
        layer, dyes = every
        return [(f"{i + 1} {e[0]}", {**look, layer: (i + 1, dyes, 0)}) for i, e in enumerate(P.VARIANTS[layer])]
    return [(", ".join(label) or "default", look)]


def sheet(path, looks, rows=None, scale=4, frames=None, per_row=1, bg=BG):
    """rows: animation names (all their frames); frames: [(name, i)] instead; per_row: looks side by side."""
    pick = [f for f in FRAMES if (frames is None and (rows is None or f[2] in rows)) or (frames and (f[2], f[3]) in frames)]
    if frames:
        pick.sort(key=lambda f: frames.index((f[2], f[3])))
    wrap = rows is None and frames is None
    lines = []
    for name, _, _, _ in rig.ANIMS if wrap else ():
        lines.append([f for f in pick if f[2] == name])
    lines = lines or [pick]
    lab, cw = 12, 48 * scale
    w = max(len(l) for l in lines) * cw + 8
    h = len(lines) * cw + lab
    n = (len(looks) + per_row - 1) // per_row
    img = Image.new("RGBA", (w * per_row, h * n), bg)
    d = ImageDraw.Draw(img)
    for k, (label, look) in enumerate(looks):
        x0, y0 = (k % per_row) * w, (k // per_row) * h
        for j, fs in enumerate(lines):
            for i, (r, c, name, fi, sk) in enumerate(fs):
                a = Image.fromarray(compose(look, r, c, sk), "RGBA").resize((cw, cw), Image.NEAREST)
                img.alpha_composite(a, (x0 + i * cw, y0 + lab + j * cw))
        d.text((x0 + 3, y0), label, fill=(249, 217, 108, 255))
    img.convert("RGB").save(path)


def main(args):
    opts = {}
    while any(a.startswith("--") for a in args):
        i = next(i for i, a in enumerate(args) if a.startswith("--"))
        opts[args[i][2:]] = args[i + 1]
        del args[i:i + 2]
    looks = [x for t in args[1:] or [""] for x in parse(t)]
    frames = [(f.split(":")[0], int(f.split(":")[1])) for f in opts["frames"].split(",")] if "frames" in opts else None
    sheet(args[0], looks, opts["rows"].split(",") if "rows" in opts else None, int(opts.get("scale", 4)), frames,
          int(opts.get("per-row", 1)))


if __name__ == "__main__":
    main(sys.argv[1:])
