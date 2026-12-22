"""Parallax backgrounds, 640x360, horizontally tileable (all features use
640-periodic functions / wrap-around placement)."""
from __future__ import annotations

import math
import os

import numpy as np
from PIL import Image

import raster as R
import redraw
from palette import *  # noqa: F401,F403

BW, BH = 640, 360


def _c(c):
    return np.array(c[:3], dtype=np.float32)


def periodic(x, seed, terms=((1, 1.0), (2, 0.5), (3, 0.35), (5, 0.2), (8, 0.12), (13, 0.06))):
    v = 0.0
    for k, a in terms:
        ph = R.hash01(seed, k) * 2 * math.pi
        v += a * math.sin(2 * math.pi * k * x / BW + ph)
    return v


def _wrap_ell(img, cx, cy, rx, ry, col, rot=0.0):
    for ox in (-BW, 0, BW):
        m = R.ellipse(BW, BH, cx + ox, cy, rx, ry, rot)
        img[m] = col


def _wrap_poly(img, pts, col):
    for ox in (-BW, 0, BW):
        m = R.polygon(BW, BH, [(x + ox, y) for x, y in pts])
        img[m] = col


def crystal_far():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    stops = [(0, hx("080b1c")), (0.45, hx("141a3a")), (0.7, hx("1d2650")), (1.0, hx("0d1128"))]
    for y in range(BH):
        t = y / (BH - 1)
        for i in range(len(stops) - 1):
            if stops[i][0] <= t <= stops[i + 1][0]:
                a, b = stops[i], stops[i + 1]
                f = (t - a[0]) / (b[0] - a[0])
                break
        for x in range(BW):
            thr = ((x % 2) * 2 + (y % 2)) / 4.0 + 0.125
            img[y, x] = b[1] if f > thr * 0.9 + 0.05 else a[1]
    # distant giant crystal spires (wrap-placed)
    sil, sil_l, glow = hx("1a2148"), hx("26306a"), hx("3a4a8a")
    for i in range(9):
        cx = (i + R.hash01(i, 301)) * BW / 9
        hgt = 120 + R.hash01(i, 302) * 150
        w = 10 + R.hash01(i, 303) * 16
        lean = (R.hash01(i, 304) - 0.5) * 30
        base = 300
        pts = [(cx - w, base), (cx - w * 0.7 + lean * 0.6, base - hgt * 0.7), (cx + lean, base - hgt),
               (cx + w * 0.7 + lean * 0.6, base - hgt * 0.7), (cx + w, base)]
        _wrap_poly(img, pts, sil)
        _wrap_poly(img, [(cx, base), (cx + lean * 0.95, base - hgt * 0.95), (cx + w * 0.6 + lean * 0.6, base - hgt * 0.7),
                         (cx + w, base)], sil_l)
        _wrap_poly(img, [(cx + lean * 0.5 - 1, base - hgt * 0.5), (cx + lean * 0.9, base - hgt * 0.92),
                         (cx + lean * 0.5 + 1, base - hgt * 0.5)], glow)
    for x in range(BW):
        hgt = 280 + 16 * periodic(x, 311)
        img[int(hgt):, x] = hx("10142e")
    # stalactites + glowing motes
    for i in range(24):
        sx = R.hash01(i, 321) * BW
        ln = 20 + R.hash01(i, 322) * 80
        w = 4 + R.hash01(i, 323) * 8
        _wrap_poly(img, [(sx - w, 0), (sx + w, 0), (sx, ln)], hx("0b0e22"))
    for i in range(90):
        x = int(R.hash01(i, 331) * BW)
        y = int(40 + R.hash01(i, 332) * 300)
        c = (hx("ff7ad8") if R.hash01(i, 333) > 0.75 else AQUA) if R.hash01(i, 334) > 0.4 else hx("4fb8d8")
        img[y, x] = c
        if R.hash01(i, 335) > 0.85:
            img[y, (x + 1) % BW] = c
            img[max(0, y - 1), x] = c
    img[..., 3] = 255
    return img


def crystal_mid():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    body, lit, dark, gl = hx("232c5c"), hx("34448a"), hx("171d40"), hx("4fb8d8")
    # geode clusters rising from the floor
    for i in range(7):
        cx = (i + R.hash01(i, 401)) * BW / 7
        for k in range(4):
            h = 60 + R.hash01(i, k, 402) * 110
            w = 8 + R.hash01(i, k, 403) * 8
            x = cx + (k - 1.5) * 14
            lean = (R.hash01(i, k, 404) - 0.5) * 40
            pts = [(x - w, BH), (x - w * 0.6 + lean, BH - h * 0.85), (x + lean, BH - h), (x + w * 0.6 + lean, BH - h * 0.85), (x + w, BH)]
            _wrap_poly(img, pts, body)
            _wrap_poly(img, [(x, BH), (x + lean, BH - h), (x + w * 0.6 + lean, BH - h * 0.85), (x + w, BH)], lit)
            _wrap_poly(img, [(x + lean * 0.6 - 1, BH - h * 0.6), (x + lean * 0.97, BH - h * 0.97), (x + lean * 0.6 + 1, BH - h * 0.6)], gl)
    # hanging crystal chandeliers
    for i in range(6):
        cx = (i + 0.5 + R.hash01(i, 411) * 0.5) * BW / 6
        ln = 50 + R.hash01(i, 412) * 70
        _wrap_poly(img, [(cx - 9, 0), (cx + 9, 0), (cx, ln)], dark)
        _wrap_poly(img, [(cx, 0), (cx + 9, 0), (cx, ln)], body)
    for x in range(BW):
        hgt = 320 + 8 * periodic(x, 421)
        img[int(hgt):, x] = dark
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


def crystal_near():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    dark, edge = hx("070915"), hx("161c3c")
    for x in range(BW):
        hgt = 12 + 9 * periodic(x, 451)
        img[:max(0, int(hgt)), x] = dark
    for i in range(12):
        sx = R.hash01(i, 461) * BW
        ln = 26 + R.hash01(i, 462) * 46
        w = 5 + R.hash01(i, 463) * 6
        _wrap_poly(img, [(sx - w, 0), (sx + w, 0), (sx + 1, ln)], dark)
    for x in range(BW):
        hgt = 346 + 7 * periodic(x, 471)
        img[int(hgt):, x] = dark
    for i in range(14):
        cx = (i + R.hash01(i, 481)) * BW / 14
        for k in range(3):
            h = 18 + R.hash01(i, k, 482) * 38
            w = 4 + R.hash01(i, k, 483) * 4
            x = cx + (k - 1) * 8
            lean = (R.hash01(i, k, 484) - 0.5) * 24
            _wrap_poly(img, [(x - w, BH), (x + lean, BH - h), (x + w, BH)], dark)
            _wrap_poly(img, [(x + lean * 0.5, BH - h * 0.5), (x + lean, BH - h), (x + lean * 0.5 + 1.5, BH - h * 0.5)], edge)
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


def build(out_root):
    d = os.path.join(out_root, "backgrounds")
    os.makedirs(d, exist_ok=True)
    import json
    sets = [("ruins", [("ruins_bg_far", None, 0.15), ("ruins_bg_mid", None, 0.4),   # redraw/ruins_bg.py
                       ("ruins_bg_near", None, 1.25)]),
            ("crystal", [("crystal_bg_far", crystal_far, 0.15), ("crystal_bg_mid", crystal_mid, 0.4),
                         ("crystal_bg_near", crystal_near, 1.25)])]
    import world2_art
    sets.append(world2_art.BACKGROUNDS)
    import gale_art
    sets.append(gale_art.BACKGROUNDS)
    sets.append(("tide", [("tide_bg_far", None, 0.15), ("tide_bg_mid", None, 0.4),   # redraw/tide_backdrop.py
                          ("tide_bg_near", None, 1.25)]))
    meta = {"size": [BW, BH], "tile_x": True, "layers": []}
    for biome, layers in sets:
        for name, fn, f in layers:
            fn = redraw.tables()["BACKGROUNDS"].get(name, fn)
            Image.fromarray(redraw.pixels(fn()), "RGBA").save(os.path.join(d, name + ".png"))
            meta["layers"].append({"name": name, "biome": biome, "path": f"res://assets/backgrounds/{name}.png",
                                   "suggested_motion_scale": f,
                                   "note": "draw in front of gameplay" if f > 1 else "behind gameplay"})
    with open(os.path.join(d, "backgrounds.json"), "w") as fh:
        json.dump(meta, fh, indent=2)
