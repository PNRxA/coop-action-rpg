"""How well an enemy sheet fills the boxes the game really uses (godot/data/enemies.json).

    python3 tools/artgen/boxes.py kilnwraith anvilback [--frames]

Per row: `outside` = share of the drawn pixels that lie outside the hurtbox (you see it, but can't hit
it), `solid` = the same without glowing pixels and parts thinner than 5 px (flames, horns, claws),
`filled` = share of the hurtbox that is drawn (an empty part of the box is hit by thin air).
"""
from __future__ import annotations

import json
import os
import sys

import numpy as np
from PIL import Image

import enemies
import raster as R

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))


def erode(m, n):
    for _ in range(n):
        p = np.pad(m, 1)
        m = m & p[:-2, 1:-1] & p[2:, 1:-1] & p[1:-1, :-2] & p[1:-1, 2:]
    return m


def core(cell):
    """The solid mass: no glow, no thin parts."""
    a = cell[..., 3] > 0
    a &= enemies.glow_overlay(cell)[..., 3] == 0
    m = erode(a, 2)
    for _ in range(2):
        m = R.dilate(m, diag=True)
    return m & a


def rows(kind):
    """[(animation, frame, outside, solid outside, filled)] in percent."""
    data = json.load(open(os.path.join(ROOT, "godot", "data", "enemies.json"), encoding="utf-8"))
    d = next(k for k in data["kinds"] if k["sprite"] == kind)
    e = json.load(open(os.path.join(ROOT, "godot", "assets", "enemies", "enemies.json"), encoding="utf-8"))[kind]
    sheet = np.asarray(Image.open(os.path.join(ROOT, "godot", "assets", "enemies", f"{kind}.png")).convert("RGBA"))
    cw, ch = e["cell"]
    (fx, fy), (w, h) = d["sprite_feet"], d["size"]
    X, Y = np.meshgrid(np.arange(cw), np.arange(ch))
    # the engine puts the pixel corner (fx, fy) on the feet
    box = (X >= fx - w / 2) & (X < fx + w / 2) & (Y >= fy - h) & (Y < fy)
    out = []
    for name, a in e["animations"].items():
        for i in range(a["frames"]):
            r, c = divmod(a["row"] * e["columns"] + a.get("col", 0) + i, e["columns"])
            cell = sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw]
            m, s = cell[..., 3] > 0, core(cell)
            share = [100 * (k & ~box).sum() / max(k.sum(), 1) for k in (m, s)]
            out.append((name, i, *share, 100 * (m & box).sum() / box.sum()))
    return out


def main(args):
    each = "--frames" in args
    for kind in (a for a in args if not a.startswith("-")):
        print(f"{kind}\n  {'row':14} outside  solid  filled")
        got = rows(kind)
        for name in dict.fromkeys(r[0] for r in got):
            fr = [r for r in got if r[0] == name]
            for r in fr if each else [(name, "", *(sum(v) / len(fr) for v in list(zip(*fr))[2:]))]:
                print(f"  {name + ' ' + str(r[1]):14} {r[2]:6.0f}% {r[3]:5.0f}% {r[4]:6.0f}%")


if __name__ == "__main__":
    main(sys.argv[1:])
