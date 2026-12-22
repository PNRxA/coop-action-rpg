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


def far_layer():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    # banded vertical gradient (dithered bands, pixel-art style)
    stops = [(0, NIGHT), (0.35, DUSK), (0.62, hx("3d3356")), (0.8, DUSK), (1.0, NIGHT)]
    for y in range(BH):
        t = y / (BH - 1)
        for i in range(len(stops) - 1):
            if stops[i][0] <= t <= stops[i + 1][0]:
                a, b = stops[i], stops[i + 1]
                f = (t - a[0]) / (b[0] - a[0])
                break
        # quantise into bands with ordered dither between them
        for x in range(BW):
            thr = ((x % 2) * 2 + (y % 2)) / 4.0 + 0.125
            img[y, x] = b[1] if f > thr * 0.9 + 0.05 else a[1]
    # light shafts from cracks in the ceiling (lighter tone, dithered)
    shaft = hx("463a62")
    for sx in (90, 300, 470):
        for y in range(0, 250):
            w = 10 + y * 0.12
            cx = sx + y * 0.35
            for x in range(int(cx - w), int(cx + w)):
                xx = x % BW
                edge = abs(x - cx) / w
                if (edge < 0.6 or (edge < 0.95 and (x + y) % 2 == 0)) and y < 240 - (x % 7):
                    if (y > 200 and (x + y) % 2) or y <= 200:
                        img[y, xx] = shaft
    # distant ruined towers / arches silhouette
    sil = hx("2b2340")
    sil2 = hx("231c36")
    for x in range(BW):
        hgt = 230 + 22 * periodic(x, 3)
        img[int(hgt):, x] = sil
    towers = [(40, 120, 24), (150, 150, 16), (230, 95, 30), (380, 135, 20), (520, 105, 26), (600, 160, 14)]
    for tx, ty, tw in towers:
        _wrap_poly(img, [(tx - tw / 2, 260), (tx - tw / 2, ty + 8), (tx - tw / 2 + 3, ty),
                         (tx + tw / 2 - 3, ty), (tx + tw / 2, ty + 8), (tx + tw / 2, 260)], sil)
        # windows glow
        for k in range(2):
            wy = ty + 14 + k * 22
            col = hx("6e5a7e") if (tx + k) % 3 else AMBER
            _wrap_poly(img, [(tx - 2, wy + 6), (tx - 2, wy + 1), (tx, wy), (tx + 2, wy + 1), (tx + 2, wy + 6)], col)
        # crumbling battlement notches
        for k in range(-1, 2):
            _wrap_poly(img, [(tx + k * 7 - 2, ty), (tx + k * 7 - 2, ty - 4), (tx + k * 7 + 2, ty - 4),
                             (tx + k * 7 + 2, ty)], sil)
    # arch bridge between two towers
    for x in range(230, 380):
        y_top = 175 + 20 * (1 - math.sin(math.pi * (x - 230) / 150))
        img[175:185, x % BW] = sil
        if 238 < x < 372:
            under = 185 + 40 * math.sin(math.pi * (x - 238) / 134)
            img[185:int(under), x % BW] = sil
    for x in range(BW):
        hgt = 290 + 14 * periodic(x, 9)
        img[int(hgt):, x] = sil2
    # stalactites from ceiling
    for i in range(28):
        sx = R.hash01(i, 1) * BW
        ln = 20 + R.hash01(i, 2) * 70
        w = 4 + R.hash01(i, 3) * 9
        _wrap_poly(img, [(sx - w, 0), (sx + w, 0), (sx + w * 0.3, ln * 0.7), (sx, ln)], sil2)
    # glowing crystals specks
    for i in range(70):
        x = int(R.hash01(i, 21) * BW)
        y = int(60 + R.hash01(i, 22) * 280)
        c = CYAN if R.hash01(i, 23) > 0.3 else AQUA
        if R.hash01(i, 24) > 0.85:
            img[max(0, y - 1):y + 2, x] = c
            img[y, (x - 1) % BW] = c
            img[y, (x + 1) % BW] = c
        else:
            img[y, x] = c if R.hash01(i, 25) > 0.5 else TEAL
    img[..., 3] = 255
    return img


def mid_layer():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    pillar = hx("3a3150")
    pillar_l = hx("4b3f63")
    pillar_d = hx("2a223c")
    moss = MOSS_D
    # broken colonnade
    for i, (px, top) in enumerate(((60, 120), (250, 70), (330, 170), (500, 100))):
        w = 26
        for ox in (-BW, 0, BW):
            m = R.rect(BW, BH, px - w // 2 + ox, top, px + w // 2 + ox, BH)
            img[m] = pillar
            img[R.rect(BW, BH, px - w // 2 + ox, top, px - w // 2 + 2 + ox, BH)] = pillar_l
            img[R.rect(BW, BH, px + w // 2 - 3 + ox, top, px + w // 2 + ox, BH)] = pillar_d
            # capital + flutes
            img[R.rect(BW, BH, px - w // 2 - 4 + ox, top, px + w // 2 + 4 + ox, top + 6)] = pillar_l
            img[R.rect(BW, BH, px - w // 2 - 4 + ox, top + 6, px + w // 2 + 4 + ox, top + 7)] = pillar_d
            for fx in (-6, 0, 6):
                img[R.rect(BW, BH, px + fx + ox, top + 10, px + fx + ox, BH)] = pillar_d
        # broken jagged top
        for k in range(w + 8):
            x = px - w // 2 - 4 + k
            d = int(R.hash01(i, k, 5) * 5)
            img[top:top + d, x % BW] = 0
        # moss drape on capital
        for k in range(w + 8):
            x = px - w // 2 - 4 + k
            ln = int(R.hash01(i, k, 6) * 14 * (R.hash01(i, k, 7) > 0.4))
            img[top + 5:top + 5 + ln, x % BW] = moss
    # hanging vines from top
    for i in range(18):
        vx = R.hash01(i, 31) * BW
        ln = 40 + R.hash01(i, 32) * 120
        for y in range(int(ln)):
            x = int(vx + 3 * math.sin(y * 0.08 + i)) % BW
            img[y, x] = moss
            if y % 9 == 0:
                img[y, (x + 1) % BW] = MOSS
                img[y + 1, (x - 1) % BW] = MOSS
    # ground rubble silhouette
    for x in range(BW):
        hgt = 312 + 8 * periodic(x, 41) + 4 * periodic(x, 42, ((17, 1.0), (29, 0.5)))
        img[int(hgt):, x] = pillar_d
        img[int(hgt), x] = pillar
    # fallen arch fragment
    for x in range(380, 470):
        t = (x - 380) / 90
        y = 300 - 30 * math.sin(math.pi * t)
        img[int(y):int(y) + 9, x % BW] = pillar
        img[int(y), x % BW] = pillar_l
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


def near_layer():
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    dark = hx("120e1c")
    leaf = hx("1b2a2a")
    # ceiling roots/stalactites
    for x in range(BW):
        hgt = 14 + 10 * periodic(x, 51)
        img[:max(0, int(hgt)), x] = dark
    for i in range(14):
        sx = R.hash01(i, 61) * BW
        ln = 30 + R.hash01(i, 62) * 50
        w = 5 + R.hash01(i, 63) * 6
        _wrap_poly(img, [(sx - w, 0), (sx + w, 0), (sx + 1, ln)], dark)
    # foreground ferns at bottom (broad fronds)
    for x in range(BW):
        hgt = 344 + 8 * periodic(x, 71)
        img[int(hgt):, x] = dark
    for i in range(12):
        fx = (i + R.hash01(i, 81)) * BW / 12
        for j in range(4):
            ang = math.radians(-60 + j * 40 + (R.hash01(i, j, 84) - 0.5) * 20)
            ln = 26 + R.hash01(i, j, 82) * 26
            for k in range(int(ln)):
                t = k / ln
                bend = 10 * t * t * (1 if math.sin(ang) >= 0 else -1)
                x = fx + math.sin(ang) * k + bend
                y = 362 - math.cos(ang) * k + 8 * t * t
                wdt = 3.5 * math.sin(math.pi * min(1, t * 1.2 + 0.1))
                for dx in range(-int(wdt), int(wdt) + 1):
                    for dy in (0, 1):
                        yy = int(y) + dy
                        if 0 <= yy < BH:
                            img[yy, math.floor(x + dx) % BW] = leaf if dx > 0 and t < 0.8 else dark
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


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
    sets = [("ruins", [("ruins_bg_far", far_layer, 0.15), ("ruins_bg_mid", mid_layer, 0.4),
                       ("ruins_bg_near", near_layer, 1.25)]),
            ("crystal", [("crystal_bg_far", crystal_far, 0.15), ("crystal_bg_mid", crystal_mid, 0.4),
                         ("crystal_bg_near", crystal_near, 1.25)])]
    import world2_art
    sets.append(world2_art.BACKGROUNDS)
    import gale_art
    sets.append(gale_art.BACKGROUNDS)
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
