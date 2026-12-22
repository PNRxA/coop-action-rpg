"""Lodgings (docs/LODGINGS.md): every furnishing a character can place in their room, the wall and
floor styles, the trophy plaques, the room's fixtures and Lanternrest's lodging door and
furnisher's cart.

Writes
- `godot/data/furnishings.json`: the furnishing catalogue (ids are saved and sent: append
  only), with each piece's grid size, mount, budget cost, light, function, source and price,
  and its rectangle in the atlas;
- `godot/assets/lodgings/furnishings.png`: the atlas (pieces packed in shelves, 1 px apart);
- `godot/assets/lodgings/walls.png` (32x32 tileable wall styles in a row),
  `floors.png` (32x16 floor styles in a row), `trophies.png` (16x16 plaques in a row),
  `trophy_board.png` (the trophy wall's board);
- props (through props.PROPS): `lodge_door` (the hub door and the room's way out),
  `lodge_cart` (the furnisher's cart), `lodge_ledger` (the room ledger and guest book).

Look: the hub's warm lantern-lit wood and brass, cloth in muted dye colours; everything has the
ink outline of the other props and reads at 1x against a dark wall. A grid cell is 8 px; a piece
of w x h cells is drawn in a (8w) x (8h) image standing on its bottom row (wall pieces hang,
ceiling pieces touch the top).

`python tools/artgen/lodgings_art.py --sheet OUT.png` writes a contact sheet of every piece.
"""
from __future__ import annotations

import json
import math
import os
import sys

import numpy as np
from PIL import Image

from painter import Painter, ramp
from palette import *  # noqa: F401,F403

CELL = 8
OUT = INK

# --- ramps --------------------------------------------------------------------------------------
OAK = ramp(WOOD_D, WOOD, WOOD_L, hx("c89a6a"), hx("e0b888"))
PINE = ramp(hx("6b4a2a"), hx("9a6a3a"), hx("c08a4a"), hx("dcae6a"), hx("f0d090"))
DARKWOOD = ramp(hx("24161c"), EARTH_D, EARTH, EARTH_L, WOOD_L)
IRON = ramp(NIGHT, STONE_D, STEEL_D, STEEL, STEEL_L)
BRASS = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
COPPER = ramp(hx("5a2a1e"), hx("8a4a2e"), hx("b8683a"), hx("e09a5a"), hx("f8c88a"))
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
GLASS = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
LEAFR = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
STRAW = ramp(hx("7a5a2a"), hx("a8823a"), hx("d0aa5a"), hx("ecd088"), CREAM)
BONE_R = ramp(hx("8a7a6a"), hx("b0a090"), hx("d8ccbc"), BONE, WHITE)
CLOTH = {
    "red": ramp(EMBER_D, RUST, RED, hx("e8806a"), hx("f4b0a0")),
    "blue": ramp(hx("1c2850"), hx("2c4280"), hx("3f6fb0"), hx("78a2d8"), hx("b8d0f0")),
    "green": ramp(MOSS_D, hx("2f5a3f"), hx("4f8a4a"), hx("80b870"), hx("b8e0a0")),
    "plum": ramp(NIGHT, PLUM, MAUVE, LILAC, MIST),
    "cream": ramp(hx("8a7a5a"), hx("b8a880"), hx("e0d4b0"), hx("f4ecd4"), WHITE),
    "gold": ramp(GOLD_D, hx("a87a2a"), GOLD, GOLD_L, CREAM),
    "teal": ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE),
    "rose": ramp(hx("5a2a3a"), hx("8a4a5a"), hx("c07a8a"), hx("e8a8b4"), hx("f8d8e0")),
    "slate": ramp(NIGHT, STONE_D, STONE, STONE_L, STONE_LL),
}
FLAME = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
WARM = (245, 196, 90)
COOL = (143, 240, 224)


def _p(w, h):
    return Painter(w * CELL, h * CELL)


def box(p, x0, y0, x1, y1, r, top=1, bottom=1, back=1, details=(), outline=True):
    p.seg(p.rect(x0, y0, x1, y1), r, top=top, bottom=bottom, back=back, outline=outline,
          outline_color=OUT, details=details)


def flame(p, cx, base, h=4, s=1.0):
    m = p.poly([(cx - 1.6 * s, base), (cx, base - h), (cx + 1.6 * s, base)]) | p.ell(cx, base - 0.5, 1.6 * s, 1.2 * s)
    p.seg(m, FLAME, top=0, bottom=0, back=0, outline=False)
    p.put(p.px(cx, base - 1), CREAM)


def candle(p, cx, base, h=5, color="cream"):
    box(p, cx - 1, base - h, cx + 1, base, CLOTH[color], top=1, bottom=0, back=1)
    p.put(p.px(cx, base - h - 1), OUT)
    flame(p, cx, base - h - 2, 4, 0.9)


def legs(p, xs, y0, y1, r, wide=1):
    for x in xs:
        box(p, x, y0, x + wide, y1, r, top=0, bottom=0, back=1)


def halo(p, cx, cy, rad, color, alpha=60):
    clear = p.rgba[..., 3] == 0
    inside = p.rect(1, 1, p.w - 2, p.h - 2)
    p.put(p.ell(cx, cy, rad, rad) & clear & inside, (*color, alpha))


def lantern(p, cx, top, size=1.0, glass=None):
    s = size
    p.put(p.line((cx, top), (cx, top + 2)), IRON[2])
    box(p, cx - 3 * s, top + 3, cx + 3 * s, top + 3 + 8 * s, ramp(hx("8a4a28"), hx("b26630"), hx("e2964a"), hx("f8c070"), CREAM),
        top=0, bottom=0, back=0)
    if glass:
        p.put(p.rect(cx - 2 * s, top + 4, cx + 2 * s, top + 2 + 8 * s), glass)
    flame(p, cx, top + 2 + 7 * s, 3 + s, 0.8 * s)
    box(p, cx - 3 * s - 1, top + 2, cx + 3 * s + 1, top + 3, BRASS, top=1, bottom=0, back=0)
    box(p, cx - 3 * s - 1, top + 3 + 8 * s, cx + 3 * s + 1, top + 4 + 8 * s, BRASS, top=1, bottom=0, back=0)


# --- builders (each returns a Painter's RGBA) --------------------------------------------------
def bed(w, h, frame=OAK, cloth="red", head=True, cot=False):
    p = _p(w, h)
    W, H = p.w, p.h
    if cot:
        box(p, 2, H - 9, W - 3, H - 6, STRAW, details=[(p.line((4, H - 8), (W - 5, H - 8)), 5)])
        legs(p, [3, W - 5], H - 5, H - 2, frame)
        box(p, 3, H - 12, 12, H - 9, CLOTH["cream"])
        return p.rgba
    hb = H - 22 if head else H - 12
    box(p, 2, hb, 6, H - 2, frame, details=[(p.line((3, hb + 3), (5, hb + 3)), 5)])
    box(p, W - 6, H - 15, W - 3, H - 2, frame)
    box(p, 6, H - 10, W - 6, H - 6, frame)
    box(p, 7, H - 14, W - 7, H - 10, CLOTH["cream"], details=[(p.line((8, H - 13), (W - 9, H - 13)), 5)])
    box(p, 18, H - 15, W - 7, H - 10, CLOTH[cloth], details=[(p.line((20, H - 13), (W - 9, H - 13)), 5),
                                                             (p.line((24, H - 15), (24, H - 10)), 3)])
    box(p, 8, H - 17, 16, H - 13, CLOTH["cream"], top=2)
    return p.rgba


def stool(w, h, r=OAK, cushion=None):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, H - 9, W - 3, H - 7, r, top=1)
    legs(p, [3, W - 5], H - 6, H - 2, r)
    if cushion:
        box(p, 3, H - 11, W - 4, H - 10, CLOTH[cushion], top=1, bottom=0)
    return p.rgba


def chair(w, h, r=OAK, cushion="red", arm=False):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 3, 5, H - 2, r, details=[(p.line((3, 8), (4, 8)), 5)])
    box(p, 4, H - 11, W - 3, H - 8, r)
    legs(p, [W - 5], H - 7, H - 2, r)
    if cushion:
        box(p, 5, H - 13, W - 4, H - 12, CLOTH[cushion], top=1, bottom=0)
        box(p, 6, 6, 6, H - 14, CLOTH[cushion], top=0, bottom=0, back=0)
    if arm:
        box(p, 4, H - 17, W - 3, H - 15, r)
        box(p, W - 5, H - 15, W - 4, H - 12, r, top=0, bottom=0)
    return p.rgba


def armchair(w, h, cloth="green"):
    p = _p(w, h)
    W, H = p.w, p.h
    c = CLOTH[cloth]
    box(p, 2, 4, 8, H - 4, c, details=[(p.line((4, 7), (4, H - 8)), 5)])
    box(p, 6, H - 12, W - 3, H - 5, c, top=2)
    box(p, W - 7, H - 16, W - 3, H - 6, c, top=1)
    legs(p, [3, W - 5], H - 3, H - 2, DARKWOOD)
    return p.rgba


def bench(w, h, r=PINE, back=False):
    p = _p(w, h)
    W, H = p.w, p.h
    if back:
        box(p, 2, H - 18, W - 3, H - 15, r)
        legs(p, [3, W - 5], H - 15, H - 11, r)
    box(p, 2, H - 10, W - 3, H - 8, r, details=[(p.line((6, H - 9), (W - 7, H - 9)), 3)])
    legs(p, [4, W // 2 - 1, W - 6], H - 7, H - 2, r)
    return p.rgba


def table(w, h, r=OAK, cloth=None, round_top=False):
    p = _p(w, h)
    W, H = p.w, p.h
    top = 1
    if round_top:
        p.seg(p.ell(W / 2, top + 2, W / 2 - 2, 2.2), r, outline_color=OUT)
    else:
        box(p, 2, top, W - 3, top + 3, r, details=[(p.line((3, top + 1), (W - 4, top + 1)), 5)])
    if cloth:
        box(p, 3, top + 3, W - 4, top + 6, CLOTH[cloth], top=0)
    if round_top:
        box(p, W // 2 - 1, top + 4, W // 2 + 1, H - 3, r, top=0)
        box(p, W // 2 - 4, H - 3, W // 2 + 4, H - 2, r)
    else:
        legs(p, [3, W - 5], top + 4, H - 2, r)
        if W >= 40:
            legs(p, [W // 2 - 1], top + 4, H - 2, r)
    return p.rgba


def desk(w, h, r=DARKWOOD):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 8, W - 3, 11, r, details=[(p.line((3, 9), (W - 4, 9)), 5)])
    box(p, W - 14, 12, W - 3, H - 2, r, details=[(p.line((W - 13, 17), (W - 4, 17)), 2)])
    p.put(p.rect(W - 9, 14, W - 8, 14) | p.rect(W - 9, 19, W - 8, 19), BRASS[5])
    legs(p, [3], 12, H - 2, r)
    box(p, 5, 5, 11, 7, CLOTH["cream"], top=1, bottom=0)
    p.put(p.line((14, 7), (17, 4)), BONE)
    candle(p, W - 8, 7, 3)
    return p.rgba


def shelf(w, h, r=OAK, rows=3, things="books", back=True):
    p = _p(w, h)
    W, H = p.w, p.h
    if back:
        box(p, 2, 2, W - 3, H - 2, r, details=[(p.rect(4, 4, W - 5, H - 4), 2)])
    step = (H - 4) // rows
    palette_books = ["red", "blue", "green", "plum", "gold", "teal", "cream", "rose"]
    k = 0
    for i in range(rows):
        y = 2 + step * (i + 1)
        box(p, 2, y - 1, W - 3, y, r, top=1, bottom=0, back=0)
        x = 5
        while x < W - 6:
            if things == "books":
                bh = step - 4 - (k % 3)
                bw = 2 + (k % 2)
                box(p, x, y - 2 - bh, x + bw - 1, y - 2, CLOTH[palette_books[k % 8]], top=0, bottom=0, back=1)
                x += bw + 2
            elif things == "jars":
                c = ["teal", "rose", "gold", "green"][k % 4]
                box(p, x, y - 7, x + 3, y - 2, CLOTH[c], top=1, bottom=0)
                p.put(p.rect(x + 1, y - 9, x + 2, y - 8), CLOTH["cream"][5])
                x += 7
            elif things == "plates":
                p.seg(p.ell(x + 2, y - 5, 2.5, 3.5), CLOTH["cream"], outline_color=OUT)
                x += 7
            k += 1
    return p.rgba


def cupboard(w, h, r=PINE):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 3, W - 3, H - 3, r, details=[(p.line((W // 2, 5), (W // 2, H - 5)), 2),
                                           (p.rect(4, 5, W - 5, 6), 5)])
    box(p, 1, 1, W - 2, 3, r)
    p.put(p.rect(W // 2 - 2, H // 2, W // 2 - 2, H // 2 + 1) | p.rect(W // 2 + 2, H // 2, W // 2 + 2, H // 2 + 1),
          BRASS[5])
    legs(p, [3, W - 5], H - 2, H - 2, r)
    return p.rgba


def chest(w, h, r=OAK, band=BRASS, glow=False):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 5, W - 3, H - 2, r, details=[(p.line((3, 8), (W - 4, 8)), 2)])
    p.seg(p.ell(W / 2, 6, W / 2 - 2, 3) & p.rect(0, 0, W, 6), r, outline_color=OUT)
    for x in (4, W - 6):
        box(p, x, 4, x + 1, H - 2, band, top=0, bottom=0, back=0)
    box(p, W // 2 - 1, 8, W // 2 + 1, 10, band)
    if glow:
        p.put(p.rect(W // 2, 9, W // 2, 9), (*COOL, 255))
    return p.rgba


def crate(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 2, W - 3, H - 2, PINE, details=[(p.line((3, 3), (W - 4, H - 3)), 3), (p.line((3, H // 2), (W - 4, H // 2)), 2)])
    return p.rgba


def lamp_floor(w, h, r=IRON, shade="cream", candelabra=False):
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W // 2
    box(p, cx - 3, H - 3, cx + 3, H - 2, r)
    box(p, cx - 1, 9, cx, H - 4, r, top=0, bottom=0)
    if candelabra:
        p.put(p.line((cx - 5, 10), (cx + 5, 10)), r[4])
        p.put(p.line((cx - 5, 10), (cx - 5, 8)) | p.line((cx + 5, 10), (cx + 5, 8)), r[4])
        for x in (cx - 5, cx, cx + 5):
            candle(p, x, 7 if x != cx else 6, 3)
        halo(p, cx, 5, 6, WARM, 40)
    else:
        p.seg(p.poly([(cx - 5, 9), (cx - 3, 2), (cx + 3, 2), (cx + 5, 9)]), CLOTH[shade], outline_color=OUT)
        p.put(p.rect(cx - 3, 9, cx + 2, 9), (*WARM, 255))
        halo(p, cx, 10, 5, WARM, 45)
    return p.rgba


def candles(w, h, n=2, color="cream"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, H - 3, W - 2, H - 2, BRASS)
    xs = [W // 2] if n == 1 else [3, W - 4]
    for i, x in enumerate(xs):
        candle(p, x, H - 4, 4 + i, color)
    return p.rgba


def tallow_lamp(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    p.seg(p.ell(W / 2, H - 4, 3, 2.2), STONE_R, outline_color=OUT)
    flame(p, W // 2, H - 6, 4, 0.8)
    halo(p, W / 2, H - 9, 3.5, WARM, 50)
    return p.rgba


def chandelier(w, h, r=BRASS, n=3, crystal=False, iron=False):
    p = _p(w, h)
    W, H = p.w, p.h
    rr = IRON if iron else r
    p.put(p.line((W // 2, 0), (W // 2, H - 10)), rr[2])
    box(p, 3, H - 8, W - 4, H - 7, rr, top=1, bottom=0)
    p.put(p.line((3, H - 7), (W // 2, H - 11)) | p.line((W - 4, H - 7), (W // 2, H - 11)), rr[3])
    xs = [3 + (W - 7) * i / (n - 1) for i in range(n)]
    for x in xs:
        x = int(round(x))
        candle(p, x, H - 9, 2)
        if crystal:
            p.put(p.px(x, H - 5) | p.px(x, H - 4), (*COOL, 255))
            p.put(p.px(x, H - 3), AQUA)
    return p.rgba


def lantern_string(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    pts = [(1 + (W - 3) * t / 20, 3 * math.sin(math.pi * t / 20)) for t in range(21)]
    for a, b in zip(pts, pts[1:]):
        p.put(p.line(a, b), IRON[3])
    cols = ["red", "gold", "teal", "rose", "green", "plum"]
    for i, t in enumerate(range(2, 20, 4)):
        x, y = pts[t]
        p.seg(p.ell(x, y + 5, 2.6, 3.2), CLOTH[cols[i % 6]], outline_color=OUT)
        p.put(p.px(x, y + 5), CREAM)
    return p.rgba


def hanging_lantern(w, h, glass=None):
    p = _p(w, h)
    W, H = p.w, p.h
    p.put(p.line((W // 2, 0), (W // 2, H - 14)), IRON[2])
    lantern(p, W // 2, H - 14, 1.0, glass)
    halo(p, W / 2, H - 6, 4, WARM, 45)
    return p.rgba


def rug(w, h, base="red", trim="gold", pattern="diamond"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, H - 4, W - 2, H - 2, CLOTH[base], top=1, bottom=0, back=0)
    p.put(p.line((2, H - 3), (W - 3, H - 3)), CLOTH[trim][4])
    for x in range(4, W - 4, 6):
        if pattern == "diamond":
            p.put(p.px(x, H - 4) | p.px(x + 1, H - 3) | p.px(x - 1, H - 3), CLOTH[trim][5])
        elif pattern == "stripe":
            p.put(p.rect(x, H - 4, x + 1, H - 2), CLOTH[trim][3])
        elif pattern == "dots":
            p.put(p.px(x, H - 3), CLOTH["cream"][5])
    for x in range(1, W - 1, 2):
        p.put(p.px(x, H - 1), CLOTH[trim][3])
    return p.rgba


def plant(w, h, pot=COPPER, leaves=LEAFR, kind="fern"):
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W // 2
    pot_top = H - 6
    p.seg(p.poly([(cx - 4, pot_top), (cx + 4, pot_top), (cx + 3, H - 2), (cx - 3, H - 2)]), pot, outline_color=OUT)
    box(p, cx - 4, pot_top - 1, cx + 4, pot_top, pot, top=1, bottom=0, back=0)
    if kind == "fern":
        for a in (-60, -30, 0, 30, 60):
            r_ = math.radians(a - 90)
            tip = (cx + math.cos(r_) * (pot_top - 2) * 0.9, pot_top - 1 + math.sin(r_) * (pot_top - 2) * 0.9)
            p.seg(p.taper((cx, pot_top - 1), tip, 1.6, 0.4), leaves, outline_color=OUT)
    elif kind == "bellcap":
        for i, x in enumerate((cx - 3, cx + 1, cx + 3)):
            top = pot_top - 5 - 3 * (i % 2)
            box(p, x, top, x, pot_top - 1, CLOTH["cream"], top=0, bottom=0)
            p.seg(p.ell(x, top - 1, 2.4, 1.8), CLOTH["teal" if i % 2 else "plum"], outline_color=OUT)
    elif kind == "flower":
        p.put(p.line((cx, pot_top - 1), (cx, 4)), LEAF)
        for k in range(5):
            a = k * 2 * math.pi / 5
            p.put(p.ell(cx + 2 * math.cos(a), 4 + 2 * math.sin(a), 1.3, 1.3), CLOTH["rose"][4])
        p.put(p.px(cx, 4), AMBER)
    elif kind == "tree":
        p.put(p.line((cx, pot_top - 1), (cx, 8)), WOOD)
        p.seg(p.ell(cx, 7, W / 2 - 2, 5.5), leaves, outline_color=OUT)
    elif kind == "glow":
        for i, x in enumerate((cx - 2, cx + 2)):
            p.put(p.line((x, pot_top - 1), (x, pot_top - 6 - i * 2)), LEAF)
            p.seg(p.ell(x, pot_top - 7 - i * 2, 1.8, 1.4), CLOTH["teal"], outline=False)
        halo(p, cx, pot_top - 8, 4, COOL, 50)
    return p.rgba


def vase(w, h, c="blue"):
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W / 2
    p.seg(p.ell(cx, H - 6, 2.6, 3.6) | p.rect(cx - 1, H - 12, cx, H - 8), CLOTH[c], outline_color=OUT)
    p.put(p.px(cx - 2, H - 14) | p.px(cx + 1, H - 15) | p.px(cx, H - 13), CLOTH["rose"][4])
    return p.rgba


def frame(w, h, r=BRASS, scene="landscape"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, 1, W - 2, H - 2, r)
    inner = p.rect(3, 3, W - 4, H - 4)
    if scene == "landscape":
        p.put(inner, hx("2c4060"))
        p.put(inner & p.rect(0, H // 2, W, H), hx("3a6a48"))
        p.put(p.ell(W - 8, 7, 2, 2) & inner, AMBER)
        p.put(p.poly([(4, H // 2), (10, H // 2 - 5), (16, H // 2)]) & inner, STONE_LL)
    elif scene == "map":
        p.put(inner, hx("d8c8a0"))
        for k in range(3):
            p.put(p.line((5 + k * 6, 5), (8 + k * 5, H - 5)) & inner, hx("8a6a4a"))
        p.put(p.px(W // 2, H // 2) | p.px(W // 2 + 1, H // 2 + 1), RED)
    elif scene == "portrait":
        p.put(inner, hx("3a2a3a"))
        p.seg(p.ell(W / 2, H / 2 - 1, 3, 3.5), ramp(hx("8a5a4a"), hx("b87a5a"), hx("e2a77f"), hx("f6d2b4")), outline=False)
        p.put(p.rect(W // 2 - 4, H - 6, W // 2 + 3, H - 4) & inner, CLOTH["blue"][4])
    elif scene == "chart":
        p.put(inner, hx("1c2840"))
        for k in range(4):
            p.put(p.ell(W / 2, H / 2, 2 + 3 * k, 2 + 2 * k) & inner & ~p.ell(W / 2, H / 2, 1.5 + 3 * k, 1.5 + 2 * k), hx("3a6a90"))
        p.put(p.px(W // 2, H // 2), AQUA)
    return p.rgba


def tapestry(w, h, base="plum", emblem="moth"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, 1, W - 2, 2, DARKWOOD)
    body = p.poly([(2, 3), (W - 3, 3), (W - 3, H - 5), (W // 2, H - 2), (2, H - 5)])
    p.seg(body, CLOTH[base], outline_color=OUT)
    cx, cy = W / 2, H / 2
    if emblem == "moth":
        p.put(p.ell(cx - 3, cy, 3, 4) | p.ell(cx + 3, cy, 3, 4), CLOTH["cream"][4])
        p.put(p.rect(cx - 0.5, cy - 4, cx + 0.5, cy + 4), INK)
    elif emblem == "seal":
        p.put(p.ell(cx, cy, 4, 4), CLOTH["teal"][4])
        p.put(p.ell(cx, cy, 2, 2), CLOTH["cream"][5])
    elif emblem == "lantern":
        lantern(p, int(cx), int(cy) - 6, 0.8)
    elif emblem == "feather":
        p.seg(p.taper((cx - 3, cy + 6), (cx + 3, cy - 7), 2.4, 0.5), CLOTH["rose"], outline=False)
    p.put(p.line((3, H - 6), (W - 4, H - 6)), CLOTH["gold"][4])
    return p.rgba


def curtains(w, h, c="red"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, 1, W - 2, 2, BRASS)
    p.put(p.rect(4, 4, W - 5, H - 3), hx("1c2840"))
    p.put(p.ell(W - 9, 9, 2, 2), MIST)
    p.put(p.rect(W // 2 - 1, 4, W // 2, H - 3), DARKWOOD[3])
    for x0, x1 in ((2, W // 2 - 6), (W // 2 + 5, W - 3)):
        p.seg(p.rect(x0, 3, x1, H - 2), CLOTH[c], outline_color=OUT,
              details=[(p.line((x0 + 2, 4), (x0 + 2, H - 3)), 3), (p.line((x1 - 2, 4), (x1 - 2, H - 3)), 5)])
    return p.rgba


def clock(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 2, W - 3, H - 3, DARKWOOD)
    p.seg(p.ell(W / 2, 8, 4.5, 4.5), CLOTH["cream"], outline_color=OUT)
    p.put(p.line((W / 2, 8), (W / 2, 5)) | p.line((W / 2, 8), (W / 2 + 2, 9)), INK)
    p.put(p.line((W / 2, 14), (W / 2, H - 7)), BRASS[3])
    p.seg(p.ell(W / 2, H - 6, 1.8, 1.8), BRASS, outline=False)
    return p.rgba


def banner(w, h, c="teal", emblem="seal"):
    return tapestry(w, h, c, emblem)


def stove(w, h, r=IRON, oven=False):
    p = _p(w, h)
    W, H = p.w, p.h
    if oven:
        p.seg(p.poly([(2, H - 2), (2, 10), (W // 2, 2), (W - 3, 10), (W - 3, H - 2)]), STONE_R, outline_color=OUT,
              details=[(p.line((3, 18), (W - 4, 18)), 3)])
        p.seg(p.ell(W / 2, H - 9, 6, 5) & p.rect(0, 0, W, H - 6), ramp(EMBER_D, RUST, ORANGE, AMBER, CREAM), outline_color=OUT)
        flame(p, W // 2, H - 7, 5, 1.2)
    else:
        box(p, 3, 10, W - 4, H - 3, r, details=[(p.rect(6, 15, W - 7, H - 7), 2)])
        p.put(p.rect(8, 17, W - 9, H - 9), ORANGE)
        flame(p, W // 2, H - 9, 3, 1.0)
        box(p, W // 2 - 1, 2, W // 2 + 1, 9, r, top=0)
        box(p, 2, 8, W - 3, 9, r)
    halo(p, W / 2, H - 10, 6, WARM, 45)
    return p.rgba


def anvil(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 6, H - 6, W - 7, H - 2, DARKWOOD)
    p.seg(p.poly([(2, 4), (W - 6, 4), (W - 3, 6), (W - 8, 8), (W - 10, 10), (9, 10), (8, 8), (4, 6)]), IRON, outline_color=OUT)
    box(p, 10, 11, W - 12, H - 7, IRON)
    return p.rgba


def kettle(w, h, r=COPPER):
    p = _p(w, h)
    W, H = p.w, p.h
    p.seg(p.ell(W / 2, H - 4, 3, 2.5), r, outline_color=OUT)
    p.put(p.line((W / 2 + 3, H - 5), (W - 1, H - 7)), r[3])
    p.put(p.px(W / 2, H - 7), r[5])
    return p.rgba


def tea_set(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, H - 2, W - 2, H - 2, PINE, top=0, bottom=0)
    p.seg(p.ell(5, H - 5, 3, 2.5), CLOTH["cream"], outline_color=OUT)
    p.put(p.line((8, H - 6), (9, H - 7)), CLOTH["cream"][3])
    for x in (12,):
        box(p, x, H - 5, x + 2, H - 3, CLOTH["blue"], top=1, bottom=0)
    return p.rgba


def pie(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, H - 2, W - 2, H - 2, CLOTH["cream"], top=0, bottom=0)
    p.seg(p.ell(W / 2, H - 4, W / 2 - 2, 2.5) & p.rect(0, 0, W, H - 3), ramp(hx("8a5a2a"), hx("b8803a"), hx("dca85a"), hx("f0cc88"), CREAM), outline_color=OUT)
    for x in range(4, W - 4, 3):
        p.put(p.px(x, H - 5), RUST)
    return p.rgba


def bread(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    p.seg(p.rect(1, H - 4, W - 2, H - 2), STRAW, outline_color=OUT)
    p.seg(p.ell(W / 2, H - 5, 2.6, 1.6), ramp(hx("8a5a2a"), hx("b8803a"), hx("dca85a"), hx("f0cc88")), outline=False)
    return p.rgba


def rack(w, h, r=DARKWOOD, pegs=4):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 3, W - 3, 6, r, details=[(p.line((3, 4), (W - 4, 4)), 5)])
    box(p, 2, H - 6, W - 3, H - 3, r)
    for i in range(pegs):
        x = int(6 + (W - 13) * i / max(1, pegs - 1))
        box(p, x, 7, x + 1, 8, BRASS, top=0, bottom=0)
        box(p, x, H - 8, x + 1, H - 7, BRASS, top=0, bottom=0)
    return p.rgba


def relic_shelf(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, H - 5, W - 2, H - 3, DARKWOOD, details=[(p.line((2, H - 4), (W - 3, H - 4)), 5)])
    for x in (3, W - 5):
        p.seg(p.poly([(x, H - 2), (x + 2, H - 2), (x + 1, H - 1)]), BRASS, outline=False)
    for i in range(4):
        x = 6 + (W - 12) * i // 3
        p.put(p.ell(x, H - 6, 2, 0.8), CLOTH["plum"][4])
    return p.rgba


def mannequin(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W // 2
    box(p, cx - 5, H - 3, cx + 4, H - 2, OAK)
    box(p, cx - 1, H - 14, cx, H - 4, OAK, top=0, bottom=0)
    p.seg(p.ell(cx, H - 22, 5, 7), CLOTH["cream"], outline_color=OUT, details=[(p.line((cx, H - 28), (cx, H - 16)), 3)])
    p.seg(p.ell(cx, H - 32, 2.5, 2.5), OAK, outline_color=OUT)
    return p.rgba


def mirror(w, h, r=BRASS):
    p = _p(w, h)
    W, H = p.w, p.h
    p.seg(p.ell(W / 2, H / 2 - 2, W / 2 - 2, H / 2 - 5), r, outline_color=OUT)
    p.put(p.ell(W / 2, H / 2 - 2, W / 2 - 4, H / 2 - 7), hx("7aa0b8"))
    p.put(p.line((W / 2 - 3, H / 2 - 8), (W / 2 + 1, H / 2 - 12)), hx("d8eef8"))
    box(p, 3, H - 4, W - 4, H - 2, r)
    return p.rgba


def pet_bed(w, h, c="blue"):
    p = _p(w, h)
    W, H = p.w, p.h
    p.seg(p.ell(W / 2, H - 4, W / 2 - 2, 3.5) & p.rect(0, 0, W, H - 2), CLOTH[c], outline_color=OUT)
    p.put(p.ell(W / 2, H - 5, W / 2 - 5, 1.6), CLOTH["cream"][4])
    return p.rgba


def music_box(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, H - 6, W - 3, H - 2, DARKWOOD, details=[(p.line((3, H - 4), (W - 4, H - 4)), 5)])
    p.seg(p.poly([(2, H - 7), (W - 3, H - 7), (W - 5, H - 10), (4, H - 10)]), DARKWOOD, outline_color=OUT)
    p.put(p.px(W - 2, H - 4) | p.px(W - 1, H - 5), BRASS[5])
    p.put(p.px(W // 2, H - 9) | p.px(W // 2 + 2, H - 11), CREAM)
    return p.rgba


def statue(w, h, r=STONE_R, kind="colossus"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, H - 4, W - 3, H - 2, DARKWOOD)
    cx = W / 2
    if kind == "colossus":
        p.seg(p.ell(cx, H - 10, W / 2 - 3, 6) | p.rect(cx - 2, H - 18, cx + 1, H - 12), r, outline_color=OUT)
        p.put(p.ell(cx, H - 10, 1.5, 1.5), AMBER)
    elif kind == "bell":
        p.seg(p.poly([(cx - 5, H - 5), (cx - 3, H - 16), (cx + 2, H - 16), (cx + 4, H - 5)]), BRASS, outline_color=OUT)
        p.put(p.ell(cx, H - 5, 1.2, 1.2), BRASS[2])
    elif kind == "altar":
        box(p, 4, H - 12, W - 5, H - 5, STONE_R)
        p.seg(p.ell(cx, H - 15, 3, 2.4), GLASS, outline_color=OUT)
        halo(p, cx, H - 15, 5, COOL, 50)
    elif kind == "beacon":
        box(p, cx - 2, H - 20, cx + 1, H - 5, IRON, top=0)
        p.seg(p.ell(cx, H - 23, 3.5, 3.5), FLAME, outline_color=OUT)
        halo(p, cx, H - 23, 6, WARM, 55)
    elif kind == "well":
        p.seg(p.rect(3, H - 12, W - 4, H - 5), STONE_R, outline_color=OUT, details=[(p.line((4, H - 9), (W - 5, H - 9)), 3)])
        p.put(p.line((4, H - 20), (W - 5, H - 20)), OAK[3])
        p.put(p.line((5, H - 20), (5, H - 12)) | p.line((W - 6, H - 20), (W - 6, H - 12)), OAK[2])
        box(p, int(cx) - 2, H - 17, int(cx) + 1, H - 14, OAK)
    elif kind == "brazier":
        p.seg(p.poly([(cx - 5, H - 14), (cx + 5, H - 14), (cx + 2, H - 8), (cx - 2, H - 8)]), IRON, outline_color=OUT)
        box(p, int(cx) - 1, H - 7, int(cx), H - 5, IRON, top=0, bottom=0)
        flame(p, int(cx), H - 15, 5, 1.4)
        halo(p, cx, H - 17, 6, WARM, 50)
    elif kind == "dyevats":
        for i, c in enumerate(("red", "blue", "gold")):
            x = 3 + i * (W - 6) // 3
            p.seg(p.rect(x, H - 11, x + (W - 6) // 3 - 2, H - 5), OAK, outline_color=OUT)
            p.put(p.rect(x + 1, H - 11, x + (W - 6) // 3 - 3, H - 10), CLOTH[c][4])
    elif kind == "alembic":
        p.seg(p.ell(cx - 2, H - 8, 3.5, 3.5), GLASS, outline_color=OUT)
        p.put(p.line((cx - 1, H - 12), (cx + 4, H - 18)), GLASS[3])
        p.seg(p.ell(cx + 4, H - 18, 1.5, 1.5), GLASS, outline=False)
        flame(p, int(cx) - 2, H - 4, 2, 0.6)
    elif kind == "terrarium":
        p.seg(p.ell(cx, H - 8, W / 2 - 2, 5), GLASS, outline_color=OUT)
        p.put(p.ell(cx, H - 6, W / 2 - 4, 2.5), LEAFR[4])
        p.put(p.px(cx, H - 9) | p.px(cx - 2, H - 8), CLOTH["teal"][5])
        halo(p, cx, H - 10, 3, COOL, 40)
    elif kind == "chime":
        p.put(p.line((cx, 0), (cx, 6)), IRON[2])
        box(p, 2, 6, W - 3, 7, DARKWOOD)
        for i, x in enumerate(range(4, W - 3, 3)):
            p.put(p.line((x, 8), (x, 12 + 3 * (i % 3))), CLOTH["teal"][4])
    return p.rgba


def mask(w, h, kind="wraith"):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, 2, W - 3, H - 3, DARKWOOD)
    cx, cy = W / 2, H / 2
    if kind == "wraith":
        p.seg(p.ell(cx, cy, 5, 6.5), ramp(EMBER_D, RUST, ORANGE, AMBER, CREAM), outline_color=OUT)
        p.put(p.ell(cx - 2, cy - 1, 1, 1.3) | p.ell(cx + 2, cy - 1, 1, 1.3), INK)
        p.put(p.line((cx - 2, cy + 3), (cx + 2, cy + 3)), INK)
    elif kind == "hunt":
        p.seg(p.ell(cx, cy + 1, 5, 4), STONE_R, outline_color=OUT)
        p.seg(p.poly([(cx - 4, cy - 2), (cx - 9, cy - 8), (cx - 3, cy - 5)]) | p.poly([(cx + 4, cy - 2), (cx + 9, cy - 8), (cx + 3, cy - 5)]), BONE_R, outline_color=OUT)
        p.put(p.px(cx - 2, cy) | p.px(cx + 2, cy), AMBER)
    elif kind == "fan":
        for a in range(-60, 61, 20):
            r_ = math.radians(a - 90)
            p.seg(p.taper((cx, H - 5), (cx + math.cos(r_) * (H - 9), H - 5 + math.sin(r_) * (H - 9)), 1.4, 0.6),
                  CLOTH["rose"] if a % 40 else CLOTH["cream"], outline=False)
    return p.rgba


def plate_rug(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 1, H - 4, W - 2, H - 2, STONE_R, top=1, bottom=0)
    for x in range(4, W - 3, 8):
        p.put(p.rect(x, H - 3, x + 3, H - 3), (*COOL, 255))
    return p.rgba


def planter(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    box(p, 2, H - 7, W - 3, H - 2, OAK)
    for i, x in enumerate(range(4, W - 3, 4)):
        p.put(p.line((x, H - 8), (x, H - 11 - (i % 2) * 2)), LEAF)
        p.put(p.ell(x, H - 12 - (i % 2) * 2, 1.3, 1.3), AQUA if i % 2 else AMBER)
    halo(p, W / 2, H - 12, 5, COOL, 35)
    return p.rgba


def deep_lantern(w, h):
    return hanging_lantern(w, h, glass=(60, 140, 160, 255))


def spice_rack(w, h):
    return shelf(w, h, PINE, rows=1, things="jars", back=False)


def potion_shelf(w, h):
    return shelf(w, h, DARKWOOD, rows=1, things="jars", back=False)


def plate_shelf(w, h):
    return shelf(w, h, PINE, rows=1, things="plates", back=False)


def wall_shelf(w, h):
    return shelf(w, h, OAK, rows=1, things="books", back=False)


# --- the Slackwater (act 5) ---------------------------------------------------------------------
CORAL = ramp(hx("3a1822"), hx("6e2c38"), hx("a84c4a"), hx("d07a62"), hx("f0b090"))
SALT = ramp(hx("7a5c50"), hx("b89c7a"), hx("dcc8a0"), hx("efe2c4"), hx("fff6de"))
VERDIGRIS = ramp(hx("16362f"), hx("2f6a5a"), hx("5aa78a"), hx("9ad4b0"), hx("e0f6d8"))
DROWNED = (230, 255, 128)


def _drowned_flame(p, cx, cy, rx, ry):
    """A drowned light behind glass: lime at the edge, lime-gold inside, a pale heart."""
    p.put(p.ell(cx, cy, rx, ry), hx("b8e04a"))
    p.put(p.ell(cx, cy, rx - 0.9, ry - 0.9), hx("e6ff80"))
    p.put(p.ell(cx, cy, max(0.8, rx - 2.2), max(0.8, ry - 2.0)), hx("fbffe0"))


def falselight_lamp(w, h):
    """The top of the lighthouse the Falselight wore, set down on its lump of reef and still lit."""
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W / 2
    p.seg(p.poly([(1.5, H - 1), (3, H - 5), (7, H - 8), (17, H - 8), (20, H - 6), (22.5, H - 1)]), CORAL,
          top=2, outline_color=OUT)
    for x, y in ((4, H - 4), (18, H - 5), (20, H - 3)):   # barnacles
        p.put(p.ell(x + 0.5, y + 0.5, 1.5, 1.5), SALT[5])
        p.put(p.px(x, y), CORAL[2])
    tower = p.poly([(7, H - 6), (17, H - 6), (16, H - 16), (8, H - 16)])
    p.seg(tower, SALT, outline_color=OUT, details=[(p.line((14, H - 14), (13, H - 9)), 2)])
    p.put(p.rect(0, H - 11, W, H - 9) & tower, CORAL[4])
    p.put(p.rect(0, H - 9, W, H - 9) & tower, CORAL[3])
    box(p, 5, H - 18, 18, H - 17, VERDIGRIS, bottom=0, back=0)   # the gallery
    box(p, 8, H - 26, 15, H - 19, VERDIGRIS, top=0, bottom=0, back=0)
    p.put(p.rect(8, H - 26, 15, H - 19), hx("6c9a2c"))
    _drowned_flame(p, cx, H - 22, 3.6, 3.6)
    p.put(p.rect(8, H - 26, 8, H - 19) | p.rect(15, H - 26, 15, H - 19), VERDIGRIS[3])
    p.seg(p.poly([(6, H - 26), (18, H - 26), (14, H - 30), (10, H - 30)]), CORAL, outline_color=OUT)
    p.put(p.rect(11, H - 31, 12, H - 31), VERDIGRIS[5])
    halo(p, cx, H - 22, 10, DROWNED, 45)
    return p.rgba


def ferry_lantern(w, h):
    """A ferry's prow lamp on its chain: green brass, a drowned light, a glass float for a weight."""
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W // 2
    p.put(p.rect(cx, 0, cx, 4), BRASS[4])
    p.put(p.px(cx, 1) | p.px(cx, 3), BRASS[2])
    p.seg(p.poly([(cx - 5, 10), (cx + 5.6, 10), (cx + 2.4, 5.4), (cx - 1.6, 5.4)]), VERDIGRIS, outline_color=OUT)
    glass = p.rect(cx - 4, 10, cx + 4, 17)
    p.seg(glass, VERDIGRIS, top=0, bottom=0, back=0, outline_color=OUT)
    p.put(p.rect(cx - 3, 10, cx + 3, 17), hx("6c9a2c"))
    _drowned_flame(p, cx + 0.5, 14, 3.0, 3.4)
    box(p, cx - 5, 18, cx + 5, 18, VERDIGRIS, bottom=0, back=0)
    p.put(p.rect(cx, 19, cx, 20), BRASS[4])
    p.seg(p.ell(cx + 0.5, 21, 1.5, 1.5), CORAL, outline_color=OUT)
    halo(p, cx + 0.5, 14, 7.4, DROWNED, 45)
    return p.rgba


def tide_clock(w, h):
    """A brass dial with one hand and no hours: the water in it stands as high as the Slackwater."""
    p = _p(w, h)
    W, H = p.w, p.h
    c = W / 2
    p.seg(p.ell(c, c, 9.8, 9.8), BRASS, outline_color=OUT)
    face = p.ell(c, c, 7.8, 7.8)
    p.put(face, hx("14352e"))
    p.put(p.ell(c, c, 7.8, 7.8) & ~p.ell(c, c + 0.8, 7.8, 7.8), hx("0a201d"))
    p.put(p.ell(c - 3.2, c - 3.4, 1.8, 1.8), SALT[6])             # a pearl of a moon
    sea = face & p.rect(0, int(c) + 1, W, H)
    p.put(sea, hx("2f6e5c"))
    p.put(face & p.rect(0, int(c) + 5, W, H), hx("1c4a40"))
    for x in range(4, W - 4):
        p.put(p.px(x, int(c) + (0 if (x // 2) % 2 else 1)) & face, hx("dff5d8"))
    p.put(p.line((c, c), (c + 4, c - 5)), SALT[6])                # the one hand
    p.put(p.line((c + 1, c), (c + 5, c - 5)) & face, SALT[4])
    p.put(p.ell(c + 0.5, c + 0.5, 1.3, 1.3), BRASS[5])
    for a in range(8):                                            # marks, not hours
        x, y = c + 8.8 * math.cos(a * math.pi / 4), c + 8.8 * math.sin(a * math.pi / 4)
        p.put(p.px(x, y), OUT)
    p.put(p.px(c + 5, c + 4) | p.px(c - 5, c + 3), hx("e6ff80"))
    p.seg(p.poly([(c - 5, H - 2), (c - 3, H - 6), (c + 3, H - 6), (c + 5, H - 2)]), CORAL, outline_color=OUT,
          details=[(p.line((c - 1, H - 6), (c - 2, H - 2)) | p.line((c + 1, H - 6), (c + 2, H - 2)), 5)])
    return p.rgba


def stash_chest(w, h):
    return chest(w, h, DARKWOOD, BRASS, glow=True)


def armour_stand(w, h):
    p = _p(w, h)
    W, H = p.w, p.h
    cx = W // 2
    box(p, cx - 5, H - 3, cx + 4, H - 2, IRON)
    box(p, cx - 1, 10, cx, H - 4, IRON, top=0, bottom=0)
    p.seg(p.poly([(cx - 6, 14), (cx + 5, 14), (cx + 4, 26), (cx - 5, 26)]), IRON, outline_color=OUT,
          details=[(p.line((cx - 4, 18), (cx + 3, 18)), 5)])
    p.seg(p.ell(cx, 9, 3.5, 3.5), IRON, outline_color=OUT)
    return p.rgba


# --- the catalogue ------------------------------------------------------------------------------
# (key, name, cat, w, h, mount, cost, func, light, source, price, blurb, draw)
#   mount: floor (stands on the floor), small (on the floor or on a surface), wall, ceiling, rug
#   func: seat, surface, bed, mannequin, weapon_rack, relic_shelf, mirror, companion_bed,
#         music_box, stash, or None
#   light: (r, g, b, size) size 1 small .. 3 large; costs budget like any piece
#   source: starter | quest:<id> | vendor | seals | craft:<skill>:<station>:<level>:[[item,n],...]:coins
#           | boss:<kind> | event:<kind> | sounding:<depth>
V, S, Q = "vendor", "seals", "quest:a_place_of_your_own"


def C(skill, station, level, inputs, coins):
    return {"kind": "craft", "skill": skill, "station": station, "level": level, "in": inputs, "coins": coins}


FURNISHINGS = [
    # Starter set: every character owns these.
    ("straw_cot", "Straw Cot", "Beds", 5, 2, "floor", 3, "bed", None, "starter", 0,
     "A lumpy cot. Better than the floor, mostly.", lambda: bed(5, 2, cot=True)),
    ("plain_stool", "Plain Stool", "Seating", 2, 2, "floor", 1, "seat", None, "starter", 0,
     "Three legs, all of them honest.", lambda: stool(2, 2)),
    ("tallow_lamp", "Tallow Lamp", "Lights", 1, 2, "small", 2, None, (255, 200, 120, 1), "starter", 0,
     "Smells of mutton, glows like home.", lambda: tallow_lamp(1, 2)),
    ("pine_crate", "Pine Crate", "Storage", 2, 2, "floor", 1, "surface", None, "starter", 0,
     "Holds things. Things can stand on it.", lambda: crate(2, 2)),
    # Odile's quest (A Place of Your Own).
    ("oak_table", "Oak Table", "Tables", 5, 2, "floor", 2, "surface", None, Q, 0,
     "Solid oak; a good place for a lamp and a story.", lambda: table(5, 2)),
    ("cushioned_chair", "Cushioned Chair", "Seating", 2, 4, "floor", 2, "seat", None, Q, 0,
     "Odile swears it was her grandmother's.", lambda: chair(2, 4)),
    ("patchwork_rug", "Patchwork Rug", "Rugs", 6, 1, "rug", 1, None, None, Q, 0,
     "Squares of every colour Lanternrest ever dyed.", lambda: rug(6, 1, "plum", "gold", "dots")),
    ("hanging_lantern", "Hanging Lantern", "Lights", 1, 4, "ceiling", 2, None, (255, 196, 110, 2), Q, 0,
     "Wick's spare. He'll want it back. He won't get it.", lambda: hanging_lantern(1, 4)),
    ("book_nook", "Book Nook", "Wall", 4, 2, "wall", 2, None, None, Q, 0,
     "A short shelf of well-thumbed books.", lambda: wall_shelf(4, 2)),
    # Bram's cart (coins).
    ("pine_bed", "Pine Bed", "Beds", 6, 3, "floor", 3, "bed", None, V, 260,
     "Sturdy, plain, and long enough for your feet.", lambda: bed(6, 3, PINE, "blue")),
    ("quilted_bed", "Quilted Bed", "Beds", 6, 3, "floor", 3, "bed", None, V, 520,
     "A quilt in Lanternrest red over a carved frame.", lambda: bed(6, 3, DARKWOOD, "red")),
    ("pine_bench", "Pine Bench", "Seating", 5, 2, "floor", 2, "seat", None, V, 140,
     "Room for two, or one who sprawls.", lambda: bench(5, 2)),
    ("garden_bench", "High-Backed Bench", "Seating", 5, 3, "floor", 2, "seat", None, V, 240,
     "A bench with ideas above its station.", lambda: bench(5, 3, OAK, back=True)),
    ("green_armchair", "Mossy Armchair", "Seating", 3, 3, "floor", 2, "seat", None, V, 380,
     "Deep, green and impossible to leave.", lambda: armchair(3, 3, "green")),
    ("plum_armchair", "Plum Armchair", "Seating", 3, 3, "floor", 2, "seat", None, V, 380,
     "The colour of dusk in the Hollow.", lambda: armchair(3, 3, "plum")),
    ("round_table", "Round Table", "Tables", 4, 2, "floor", 2, "surface", None, V, 180,
     "For tea, dice and arguments.", lambda: table(4, 2, PINE, round_top=True)),
    ("long_table", "Long Table", "Tables", 8, 2, "floor", 3, "surface", None, V, 320,
     "Seats a party of eight, if they like each other.", lambda: table(8, 2, OAK, cloth="cream")),
    ("writing_desk", "Writing Desk", "Tables", 5, 3, "floor", 2, "surface", None, V, 300,
     "Ink, a quill and one unfinished letter.", lambda: desk(5, 3)),
    ("tall_bookcase", "Tall Bookcase", "Storage", 4, 6, "floor", 3, None, None, V, 420,
     "Every book on it is about lanterns. Mostly.", lambda: shelf(4, 6, DARKWOOD, rows=4)),
    ("pine_cupboard", "Pine Cupboard", "Storage", 4, 5, "floor", 2, "surface", None, V, 260,
     "Whatever is in it is staying in it.", lambda: cupboard(4, 5)),
    ("potted_fern", "Potted Fern", "Plants", 2, 3, "small", 1, None, None, V, 60,
     "Thrives on neglect. Relatable.", lambda: plant(2, 3, kind="fern")),
    ("potted_bellcaps", "Potted Bellcaps", "Plants", 2, 3, "small", 1, None, None, V, 90,
     "Cave mushrooms that ring very faintly at night.", lambda: plant(2, 3, kind="bellcap")),
    ("blue_vase", "Blue Vase", "Curios", 1, 3, "small", 1, None, None, V, 70,
     "Holds three flowers and one coin you forgot.", lambda: vase(1, 3, "blue")),
    ("candle_pair", "Pair of Candles", "Lights", 2, 2, "small", 2, None, (255, 190, 110, 1), V, 80,
     "Two small flames keeping each other company.", lambda: candles(2, 2)),
    ("standing_lamp", "Standing Lamp", "Lights", 2, 5, "floor", 2, None, (255, 210, 140, 2), V, 220,
     "A tall lamp with a cream shade.", lambda: lamp_floor(2, 5)),
    ("wall_clock", "Wall Clock", "Wall", 2, 4, "wall", 1, None, None, V, 200,
     "It is always a little after supper.", lambda: clock(2, 4)),
    ("old_map", "Framed Map", "Wall", 4, 3, "wall", 1, None, None, V, 160,
     "The ruins as someone hoped they were.", lambda: frame(4, 3, OAK, "map")),
    ("landscape_painting", "Landscape Painting", "Wall", 4, 3, "wall", 1, None, None, V, 240,
     "Sky! Grass! Places with a sun!", lambda: frame(4, 3, BRASS, "landscape")),
    ("portrait_frame", "Small Portrait", "Wall", 2, 3, "wall", 1, None, None, V, 150,
     "Nobody remembers who it is. Everyone likes them.", lambda: frame(2, 3, BRASS, "portrait")),
    ("moth_tapestry", "Moth Tapestry", "Wall", 3, 6, "wall", 2, None, None, V, 340,
     "A great pale moth on plum wool.", lambda: tapestry(3, 6, "plum", "moth")),
    ("red_curtains", "Curtained Window", "Wall", 5, 5, "wall", 2, None, None, V, 300,
     "A painted night sky behind real curtains.", lambda: curtains(5, 5, "red")),
    ("woven_rug", "Woven Rug", "Rugs", 7, 1, "rug", 1, None, None, V, 120,
     "Red and gold diamonds, warm underfoot.", lambda: rug(7, 1, "red", "gold", "diamond")),
    ("blue_runner", "Blue Runner", "Rugs", 8, 1, "rug", 1, None, None, V, 140,
     "A long striped runner for a long room.", lambda: rug(8, 1, "blue", "cream", "stripe")),
    ("brass_chandelier", "Brass Chandelier", "Lights", 5, 4, "ceiling", 3, None, (255, 205, 130, 3), V, 640,
     "Five candles on a ring of brass.", lambda: chandelier(5, 4, n=5)),
    ("lantern_string", "Lantern String", "Lights", 6, 2, "ceiling", 2, None, (255, 190, 140, 2), V, 260,
     "Paper lanterns in every dye.", lambda: lantern_string(6, 2)),
    ("dressing_mirror", "Dressing Mirror", "Functional", 3, 6, "floor", 2, "mirror", None, V, 450,
     "Up: dress up, like at the hub's mirror.", lambda: mirror(3, 6)),
    ("mannequin", "Mannequin", "Functional", 3, 6, "floor", 3, "mannequin", None, V, 400,
     "Shows one of your saved outfits.", lambda: mannequin(3, 6)),
    ("weapon_rack", "Weapon Rack", "Functional", 5, 4, "wall", 2, "weapon_rack", None, V, 360,
     "Shows up to four weapons you own (they stay yours).", lambda: rack(5, 4)),
    ("relic_shelf", "Relic Shelf", "Functional", 5, 2, "wall", 2, "relic_shelf", None, V, 360,
     "Shows up to four relics you own.", lambda: relic_shelf(5, 2)),
    ("companion_bed", "Companion Bed", "Functional", 3, 1, "floor", 1, "companion_bed", None, V, 180,
     "Your companion naps here while you are home.", lambda: pet_bed(3, 1)),
    ("music_box", "Music Box", "Functional", 2, 2, "small", 2, "music_box", None, V, 500,
     "Plays a tune of your choice for everyone in the room.", lambda: music_box(2, 2)),
    ("keepers_chest", "Keeper's Chest", "Functional", 3, 2, "floor", 2, "stash", None, V, 600,
     "Opens your account stash (the same one Odile keeps).", lambda: stash_chest(3, 2)),
    # Crafted: Anvilwork at the forge.
    ("iron_candelabra", "Iron Candelabra", "Lights", 2, 4, "floor", 2, None, (255, 196, 110, 2),
     C("anvilwork", "forge", 8, [[1102, 2], [953, 2]], 30), 0, "Three candles on a forged stem.",
     lambda: lamp_floor(2, 4, IRON, candelabra=True)),
    ("ring_chandelier", "Iron Ring Chandelier", "Lights", 5, 4, "ceiling", 3, None, (255, 190, 110, 3),
     C("anvilwork", "forge", 16, [[1102, 4], [1101, 2]], 60), 0, "Black iron, three fat candles.",
     lambda: chandelier(5, 4, n=3, iron=True)),
    ("display_anvil", "Display Anvil", "Curios", 4, 3, "floor", 2, "surface",
     None, C("anvilwork", "forge", 12, [[1102, 3], [1031, 2]], 40), 0, "Polished and never struck. Almost never.",
     lambda: anvil(4, 3)),
    ("pot_stove", "Pot-Bellied Stove", "Kitchen", 3, 4, "floor", 3, None, (255, 150, 80, 2),
     C("anvilwork", "forge", 20, [[1102, 4], [1033, 2]], 80), 0, "Warms the room and anyone's feet.",
     lambda: stove(3, 4)),
    ("armour_stand", "Armour Stand", "Curios", 3, 5, "floor", 2, None, None,
     C("anvilwork", "forge", 24, [[1103, 2], [1105, 2]], 90), 0, "An empty suit that stands guard.",
     lambda: armour_stand(3, 5)),
    ("copper_kettle", "Copper Kettle", "Kitchen", 2, 1, "small", 1, None, None,
     C("anvilwork", "forge", 4, [[1101, 1]], 15), 0, "Whistles at the worst moments.",
     lambda: kettle(2, 1)),
    # Crafted: Hearthcraft at the kitchen.
    ("berry_pie", "Berry Pie", "Kitchen", 2, 1, "small", 1, None, None,
     C("hearthcraft", "kitchen", 3, [[1011, 2], [1021, 1]], 10), 0, "For display. Mostly.",
     lambda: pie(2, 1)),
    ("tea_set", "Tea Set", "Kitchen", 2, 1, "small", 1, None, None,
     C("hearthcraft", "kitchen", 10, [[1011, 2], [1101, 1]], 25), 0, "A pot and a cup, always one cup short.",
     lambda: tea_set(2, 1)),
    ("spice_rack", "Spice Rack", "Kitchen", 4, 2, "wall", 1, None, None,
     C("hearthcraft", "kitchen", 14, [[1012, 3], [1031, 2]], 30), 0, "Jars of everything Fen ever dried.",
     lambda: spice_rack(4, 2)),
    ("bread_basket", "Bread Basket", "Kitchen", 1, 1, "small", 1, None, None,
     C("hearthcraft", "kitchen", 6, [[1011, 1], [954, 1]], 12), 0, "A warm loaf under a cloth.",
     lambda: bread(1, 1)),
    ("hearth_oven", "Hearth Oven", "Kitchen", 4, 4, "floor", 3, None, (255, 140, 70, 2),
     C("hearthcraft", "kitchen", 22, [[1031, 6], [956, 4], [1013, 2]], 90), 0, "Stone, clay and a fire that never sulks.",
     lambda: stove(4, 4, oven=True)),
    ("plate_shelf", "Plate Shelf", "Kitchen", 4, 2, "wall", 1, None, None,
     C("hearthcraft", "kitchen", 18, [[1031, 3], [1101, 1]], 35), 0, "Painted plates nobody eats from.",
     lambda: plate_shelf(4, 2)),
    # Crafted: Stillwork at the still.
    ("potion_shelf", "Potion Shelf", "Curios", 4, 2, "wall", 1, None, None,
     C("stillwork", "still", 8, [[953, 3], [1031, 2]], 25), 0, "Coloured bottles catching the light.",
     lambda: potion_shelf(4, 2)),
    ("terrarium", "Glow Terrarium", "Plants", 2, 2, "small", 1, None, (140, 240, 220, 1),
     C("stillwork", "still", 14, [[1013, 2], [1001, 1]], 40), 0, "A tiny cave garden under glass.",
     lambda: statue(2, 2, kind="terrarium")),
    ("alembic", "Display Alembic", "Curios", 2, 3, "small", 1, None, None,
     C("stillwork", "still", 20, [[1001, 2], [1101, 2]], 55), 0, "It distils nothing, beautifully.",
     lambda: statue(2, 3, kind="alembic")),
    ("dye_vats", "Dye Vats", "Curios", 4, 2, "floor", 2, None, None,
     C("stillwork", "still", 12, [[1031, 4], [953, 2]], 35), 0, "Red, blue and gold, never mixed.",
     lambda: statue(4, 2, kind="dyevats")),
    ("glowcap_pot", "Glowcap Pot", "Plants", 2, 3, "small", 1, None, (140, 240, 220, 1),
     C("stillwork", "still", 26, [[1013, 3], [1109, 1]], 60), 0, "Mushrooms that glow teal at dusk.",
     lambda: plant(2, 3, COPPER, kind="glow")),
    # The trial shop (seals).
    ("seal_banner", "Seal Banner", "Wall", 3, 6, "wall", 2, None, None, S, 30,
     "The teal seal of the Lantern Trials.", lambda: banner(3, 6, "teal", "seal")),
    ("bell_replica", "Bell Replica", "Curios", 2, 3, "small", 1, None, None, S, 25,
     "A trial bell the size of your hand. Do not ring indoors.", lambda: statue(2, 3, kind="bell")),
    ("altar_replica", "Altar Replica", "Curios", 3, 3, "floor", 2, None, (140, 240, 220, 2), S, 40,
     "The Gloam Crossing's altar, lit for good.", lambda: statue(3, 3, kind="altar")),
    ("plate_rug", "Twinlock Mat", "Rugs", 5, 1, "rug", 1, None, None, S, 20,
     "Pressure plates that press nothing.", lambda: plate_rug(5, 1)),
    # Bosses: the first victory over each (and older characters who already won).
    ("colossus_core", "Colossus Core Lamp", "Trophies", 3, 3, "floor", 2, None, (255, 200, 110, 2),
     "boss:colossus", 0, "The Colossus's heart, still warm.", lambda: statue(3, 3, kind="colossus")),
    ("kiln_mask", "Kilnwraith Mask", "Trophies", 3, 3, "wall", 1, None, None, "boss:kilnwraith", 0,
     "The wraith's face, cooled at last.", lambda: mask(3, 3, "wraith")),
    ("sough_fan", "Soughmother Fan", "Trophies", 4, 3, "wall", 1, None, None, "boss:soughmother", 0,
     "Feathers from the wind's own mother.", lambda: mask(4, 3, "fan")),
    # World events: the first one completed of each kind.
    ("vigil_beacon", "Vigil Beacon", "Trophies", 2, 4, "floor", 2, None, (255, 200, 110, 2), "event:vigil", 0,
     "A beacon from a vigil you held.", lambda: statue(2, 4, kind="beacon")),
    ("hunt_trophy", "Hunt Trophy", "Trophies", 4, 3, "wall", 1, None, None, "event:hunt", 0,
     "The quarry's horns, mounted.", lambda: mask(4, 3, "hunt")),
    ("glowfall_planter", "Glowfall Planter", "Plants", 4, 2, "floor", 2, None, (140, 240, 220, 1), "event:glowfall", 0,
     "Cuttings from a glowfall, still shining.", lambda: planter(4, 2)),
    # The Sounding: depth milestones.
    ("well_bucket", "Sounding Well", "Trophies", 4, 3, "floor", 2, None, None, "sounding:5", 0,
     "A little well. It is not as deep as the real one.", lambda: statue(4, 3, kind="well")),
    ("deep_lantern", "Deep Lantern", "Lights", 1, 4, "ceiling", 2, None, (120, 220, 230, 2), "sounding:10", 0,
     "A lantern that remembers the dark.", lambda: deep_lantern(1, 4)),
    ("sounding_chart", "Sounding Chart", "Trophies", 4, 3, "wall", 1, None, None, "sounding:15", 0,
     "Rings and rings of fathoms, the deepest marked.", lambda: frame(4, 3, DARKWOOD, "chart")),
    # More from the cart, added last (ids are append-only).
    ("ember_brazier", "Ember Brazier", "Lights", 2, 3, "floor", 2, None, (255, 150, 80, 2), V, 280,
     "Coals in an iron bowl.", lambda: statue(2, 3, kind="brazier")),
    ("wind_chime", "Wind Chime", "Curios", 2, 3, "ceiling", 1, None, None, V, 120,
     "Rings when a door opens. Or when you sigh.", lambda: statue(2, 3, kind="chime")),
    ("flower_pot", "Flower Pot", "Plants", 1, 3, "small", 1, None, None, V, 50,
     "One brave rose.", lambda: plant(1, 3, kind="flower")),
    ("little_tree", "Little Tree", "Plants", 3, 4, "floor", 1, None, None, V, 200,
     "A potted tree that will never be big.", lambda: plant(3, 4, kind="tree")),
    ("lantern_tapestry", "Lantern Tapestry", "Wall", 3, 6, "wall", 2, None, None, V, 340,
     "Lanternrest's lamp on deep blue.", lambda: tapestry(3, 6, "blue", "lantern")),
    ("feather_banner", "Feather Banner", "Wall", 3, 5, "wall", 2, None, None, V, 300,
     "A single rose feather on cream.", lambda: tapestry(3, 5, "cream", "feather")),
    ("oak_chest", "Oak Chest", "Storage", 3, 2, "floor", 1, "surface", None, V, 160,
     "Locked. The key is lost. It's fine.", lambda: chest(3, 2)),
    ("plum_curtains", "Plum Curtains", "Wall", 5, 5, "wall", 2, None, None, V, 300,
     "Heavy plum velvet and a painted moon.", lambda: curtains(5, 5, "plum")),
    # The Slackwater (act 5).
    ("falselight_lamp", "Falselight Lamp", "Trophies", 3, 4, "floor", 2, None, (230, 255, 128, 2),
     "boss:falselight", 0, "It only tells the truth now. Mostly it says: here is the floor.",
     lambda: falselight_lamp(3, 4)),
    ("ferry_lantern", "Ferry Lantern", "Lights", 2, 3, "ceiling", 2, None, (230, 255, 128, 2),
     C("anvilwork", "forge", 48, [[1112, 1], [1036, 3], [1004, 1]], 160), 0,
     "Lit for the crossing. Doubles as a night light.", lambda: ferry_lantern(2, 3)),
    ("tide_clock", "Tide Clock", "Wall", 3, 3, "wall", 1, None, None,
     C("anvilwork", "forge", 48, [[1112, 1], [1036, 2], [1004, 2]], 160), 0,
     "Two times on it: in and out.", lambda: tide_clock(3, 3)),
]

WALL_STYLES = ["Lamplit Plaster", "Oak Panelling", "Blue Stripe Paper", "Old Stone", "Moss Damask", "Plum Velvet"]
FLOOR_STYLES = ["Oak Boards", "Pine Planks", "Flagstones", "Checker Tiles", "Red Carpet", "Moss Matting"]
# Plaques of the trophy wall (trophy kinds; logic/lodging/trophies.rs picks the icon by kind).
PLAQUES = ["boss", "trial", "sounding", "compendium", "skill", "profession", "coop", "total"]


def _check():
    keys = [f[0] for f in FURNISHINGS]
    assert len(keys) == len(set(keys)), "duplicate furnishing key"
    for f in FURNISHINGS:
        assert f[5] in ("floor", "small", "wall", "ceiling", "rug"), f[0]
        assert 1 <= f[3] <= 10 and 1 <= f[4] <= 8, f[0]


def wall_tile(i):
    p = Painter(32, 32)
    a = p.rgba
    if i == 0:  # plaster with lamp-warm blotches
        a[...] = (*hx("6e5a52")[:3], 255)
        for y in range(32):
            for x in range(32):
                if (x * 7 + y * 13) % 29 == 0:
                    a[y, x, :3] = hx("7e6a60")[:3]
                elif (x * 11 + y * 5) % 37 == 0:
                    a[y, x, :3] = hx("5e4c46")[:3]
    elif i == 1:  # oak panels
        a[...] = (*WOOD[:3], 255)
        for x in range(0, 32, 8):
            a[:, x, :3] = WOOD_D[:3]
            a[:, x + 1, :3] = WOOD_L[:3]
        for y in (0, 16):
            a[y, :, :3] = WOOD_D[:3]
            a[y + 1, :, :3] = hx("8a5c40")[:3]
        for y in range(32):
            for x in range(32):
                if (x * 3 + y * 17) % 23 == 0 and x % 8 > 1:
                    a[y, x, :3] = hx("6a4230")[:3]
    elif i == 2:  # blue stripes
        a[...] = (*hx("2c3a5e")[:3], 255)
        for x in range(32):
            if x % 8 in (0, 1):
                a[:, x, :3] = hx("3c5280")[:3]
            if x % 8 == 4:
                a[:, x, :3] = hx("c8b070")[:3]
    elif i == 3:  # stone blocks
        a[...] = (*STONE[:3], 255)
        for y in range(0, 32, 8):
            a[y, :, :3] = STONE_D[:3]
            off = 8 if (y // 8) % 2 else 0
            for x in range(off, 32, 16):
                a[y:y + 8, x, :3] = STONE_D[:3]
            a[y + 1, :, :3] = STONE_L[:3]
    elif i == 4:  # green damask
        a[...] = (*hx("24402e")[:3], 255)
        for cy in (8, 24):
            for cx in (8, 24):
                ox = 8 if cy == 24 else 0
                m = p.ell((cx + ox) % 32, cy, 3, 5) | p.ell((cx + ox) % 32 - 32, cy, 3, 5)
                a[m, :3] = hx("3a6046")[:3]
                a[p.px((cx + ox) % 32, cy), :3] = hx("6a9a5a")[:3]
    elif i == 5:  # plum velvet with gold dots
        a[...] = (*hx("3a2a48")[:3], 255)
        for y in range(32):
            for x in range(32):
                if (x + y) % 16 == 0 and x % 8 == 0:
                    a[y, x, :3] = GOLD[:3]
                elif (x * 5 + y * 3) % 31 == 0:
                    a[y, x, :3] = hx("4a3a5a")[:3]
    return a


def floor_tile(i):
    p = Painter(32, 16)
    a = p.rgba
    if i == 0:
        a[...] = (*WOOD[:3], 255)
        for y in (0, 5, 10):
            a[y, :, :3] = WOOD_D[:3]
        for y, x in ((1, 12), (6, 26), (11, 4)):
            a[y:y + 4, x, :3] = WOOD_D[:3]
        a[1, :, :3] = WOOD_L[:3]
    elif i == 1:
        a[...] = (*hx("b8844a")[:3], 255)
        for y in (0, 4, 8, 12):
            a[y, :, :3] = hx("7a5230")[:3]
        for y, x in ((1, 20), (5, 6), (9, 28), (13, 14)):
            a[y:y + 3, x, :3] = hx("7a5230")[:3]
    elif i == 2:
        a[...] = (*STONE_L[:3], 255)
        a[0, :, :3] = STONE_D[:3]
        a[8, :, :3] = STONE_D[:3]
        a[0:8, 10, :3] = STONE_D[:3]
        a[8:16, 26, :3] = STONE_D[:3]
        a[1, :, :3] = STONE_LL[:3]
    elif i == 3:
        for y in range(16):
            for x in range(32):
                c = BONE if ((x // 4) + (y // 4)) % 2 == 0 else STONE_D
                a[y, x] = c
    elif i == 4:
        a[...] = (*RUST[:3], 255)
        a[0, :, :3] = GOLD_D[:3]
        a[1, :, :3] = GOLD[:3]
        for x in range(2, 32, 6):
            a[6:8, x, :3] = RED[:3]
    elif i == 5:
        a[...] = (*MOSS[:3], 255)
        for y in range(16):
            for x in range(32):
                if (x * 7 + y * 3) % 5 == 0:
                    a[y, x, :3] = LEAF[:3]
        a[0, :, :3] = MOSS_D[:3]
    return a


def plaque(kind):
    p = Painter(16, 16)
    p.seg(p.poly([(2, 2), (13, 2), (13, 10), (7.5, 14), (2, 10)]), DARKWOOD, outline_color=OUT)
    cx, cy = 7.5, 7
    if kind == "boss":
        p.seg(p.ell(cx, cy, 3, 3), BONE_R, outline=False)
        p.put(p.px(6, 7) | p.px(9, 7), INK)
    elif kind == "trial":
        p.seg(p.ell(cx, cy, 3.2, 3.2), BRASS, outline=False)
        p.put(p.ell(cx, cy, 1.2, 1.2), (*COOL, 255))
    elif kind == "sounding":
        p.put(p.line((7, 4), (7, 10)) | p.line((8, 4), (8, 10)), STEEL_L)
        p.put(p.line((5, 9), (7, 11)) | p.line((10, 9), (8, 11)) | p.line((5, 5), (10, 5)), STEEL_L)
    elif kind == "compendium":
        p.seg(p.rect(5, 4, 10, 10), CLOTH["red"], outline=False)
        p.put(p.line((7, 4), (7, 10)), CREAM)
    elif kind == "skill":
        for k in range(5):
            a_ = -math.pi / 2 + k * 2 * math.pi / 5
            p.put(p.line((cx, cy), (cx + 3.4 * math.cos(a_), cy + 3.4 * math.sin(a_))), GOLD_L)
    elif kind == "profession":
        p.put(p.line((5, 10), (10, 5)), WOOD_L)
        p.seg(p.rect(8, 3, 11, 6), IRON, outline=False)
    elif kind == "coop":
        p.put(p.ell(6, 7, 1.8, 1.8) | p.ell(9.5, 7, 1.8, 1.8), AMBER)
        p.put(p.px(6, 7) | p.px(9, 7), CREAM)
    elif kind == "total":
        p.put(p.poly([(4, 9), (4, 5), (6, 7), (7.5, 4), (9, 7), (11, 5), (11, 9)]), GOLD)
    return p.rgba


def trophy_board():
    W, H = 128, 184
    p = Painter(W, H)
    box(p, 1, 1, W - 2, H - 2, DARKWOOD, details=[(p.rect(4, 12, W - 5, H - 5), 2)])
    box(p, 0, 0, W - 1, 9, OAK, details=[(p.line((2, 2), (W - 3, 2)), 5)])
    lantern(p, W // 2, 1, 0.7)
    for x in (6, W - 7):
        p.put(p.ell(x, 5, 1.5, 1.5), BRASS[5])
    return p.rgba


def lodge_door(f=0):
    """32x48: an arched oak door in a stone frame, a little lantern and a house sign."""
    p = Painter(32, 48)
    arch = p.rect(3, 12, 28, 47) | p.ell(15.5, 13, 12.5, 11)
    p.seg(arch, STONE_R, top=1, bottom=0, back=1, outline_color=OUT)
    door = p.rect(7, 16, 24, 47) | p.ell(15.5, 16, 8.5, 8)
    p.seg(door, OAK, top=1, bottom=0, back=1, outline_color=OUT,
          details=[(p.line((12, 9), (12, 46)), 3), (p.line((19, 9), (19, 46)), 3)])
    for y in (22, 38):
        box(p, 8, y, 23, y + 1, IRON, top=0, bottom=0, back=0)
    p.put(p.ell(21, 31, 1.2, 1.2), BRASS[5])
    lantern(p, 27, 4, 0.6)
    flick = [0, 1, 0, -1][f % 4]
    p.put(p.px(27, 10 + flick * 0) & (p.rgba[..., 3] > 0), CREAM)
    # house sign: a small roof shape over the arch
    p.seg(p.poly([(9, 5), (15.5, 2), (22, 5), (22, 8), (9, 8)]), CLOTH["red"], outline_color=OUT)
    return p.rgba


def lodge_cart(f=0):
    """48x40: the furnisher's cart: wheels, a striped awning, a chair and a lamp for sale."""
    p = Painter(48, 40)
    box(p, 4, 20, 43, 30, PINE, details=[(p.line((5, 22), (42, 22)), 5)])
    for x in (12, 36):
        p.seg(p.ell(x, 33, 5, 5), DARKWOOD, outline_color=OUT)
        p.put(p.ell(x, 33, 1.3, 1.3), BRASS[5])
    for x in (5, 42):
        box(p, x, 6, x + 1, 19, OAK, top=0, bottom=0)
    aw = p.poly([(2, 7), (46, 7), (44, 12), (4, 12)])
    p.seg(aw, CLOTH["cream"], outline_color=OUT)
    for x in range(4, 44, 6):
        p.put(aw & p.rect(x, 7, x + 2, 12), CLOTH["red"][4])
    # wares: a chair, a lamp, a rolled rug
    box(p, 9, 13, 10, 19, OAK, top=0, bottom=0)
    box(p, 9, 16, 15, 17, OAK)
    box(p, 26, 15, 27, 19, IRON, top=0, bottom=0)
    p.seg(p.poly([(23, 15), (24, 12), (29, 12), (30, 15)]), CLOTH["gold"], outline_color=OUT)
    p.seg(p.ell(37, 17, 4, 2), CLOTH["blue"], outline_color=OUT)
    p.put(p.px(26, 15 + (f % 2)), CREAM)
    return p.rgba


def lodge_ledger(f=0):
    """32x32: a lectern holding the room ledger and guest book, a quill in a pot."""
    p = Painter(32, 32)
    box(p, 14, 14, 17, 29, DARKWOOD, top=0, bottom=0)
    box(p, 9, 29, 22, 30, DARKWOOD)
    p.seg(p.poly([(7, 14), (24, 9), (25, 12), (8, 17)]), DARKWOOD, outline_color=OUT)
    p.seg(p.poly([(9, 12), (23, 8), (24, 10), (10, 14)]), CLOTH["cream"], outline=False)
    p.put(p.line((16, 10), (17, 12)), CLOTH["cream"][2])
    p.put(p.line((21, 5), (23, 9)), BONE)
    p.put(p.px(20, 4 + (f % 2)), BONE)
    return p.rgba


PROPS = {
    "lodge_door": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("idle", [lodge_door(f) for f in range(4)], 4, True)],
        note="a lodging door: in the hub Up = your lodging / visit; in a room Up = leave"),
    "lodge_cart": dict(cell=(48, 40), anchor=[24, 39], collision=None, rows=lambda: [
        ("idle", [lodge_cart(f) for f in range(2)], 2, True)],
        note="the furnisher's cart (Lanternrest): Up = buy furnishings"),
    "lodge_ledger": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [lodge_ledger(f) for f in range(2)], 1, True)],
        note="a lodging's ledger: decorate, styles, the door, the guest book"),
}
EDGE_OK = {k: ("bottom",) for k in PROPS}


def _pack(images, width=512):
    """Shelf packing in catalogue order (deterministic): returns rects and the atlas height."""
    x = y = 1
    shelf_h = 0
    rects = []
    for im in images:
        h, w = im.shape[:2]
        if x + w + 1 > width:
            x = 1
            y += shelf_h + 1
            shelf_h = 0
        rects.append([x, y, w, h])
        x += w + 1
        shelf_h = max(shelf_h, h)
    return rects, y + shelf_h + 1


def source_of(src):
    if isinstance(src, dict):
        return src
    kind, _, rest = src.partition(":")
    out = {"kind": kind}
    if kind == "quest":
        out["quest"] = rest
    elif kind == "boss":
        out["boss"] = rest
    elif kind == "event":
        out["event"] = rest
    elif kind == "sounding":
        out["depth"] = int(rest)
    return out


def build(out_root):
    _check()
    d = os.path.join(out_root, "lodgings")
    os.makedirs(d, exist_ok=True)
    images = []
    for f in FURNISHINGS:
        im = f[12]()
        assert im.shape[:2] == (f[4] * CELL, f[3] * CELL), f"{f[0]}: size {im.shape} for {f[3]}x{f[4]}"
        images.append(im)
    rects, h = _pack(images)
    atlas = np.zeros((h, 512, 4), dtype=np.uint8)
    for im, (x, y, w, hh) in zip(images, rects):
        atlas[y:y + hh, x:x + w] = im
    Image.fromarray(atlas, "RGBA").save(os.path.join(d, "furnishings.png"))
    walls = np.concatenate([wall_tile(i) for i in range(len(WALL_STYLES))], axis=1)
    Image.fromarray(walls, "RGBA").save(os.path.join(d, "walls.png"))
    floors = np.concatenate([floor_tile(i) for i in range(len(FLOOR_STYLES))], axis=1)
    Image.fromarray(floors, "RGBA").save(os.path.join(d, "floors.png"))
    plaques = np.concatenate([plaque(k) for k in PLAQUES], axis=1)
    Image.fromarray(plaques, "RGBA").save(os.path.join(d, "trophies.png"))
    Image.fromarray(trophy_board(), "RGBA").save(os.path.join(d, "trophy_board.png"))
    cat = []
    for i, (f, r) in enumerate(zip(FURNISHINGS, rects)):
        key, name, group, w, hh, mount, cost, func, light, src, price, blurb, _ = f
        cat.append({"id": i + 1, "key": key, "name": name, "cat": group, "w": w, "h": hh, "mount": mount,
                    "cost": cost, "func": func, "light": list(light) if light else None,
                    "source": source_of(src), "price": price, "blurb": blurb, "atlas": r})
    doc = ("Lodging furnishings (docs/LODGINGS.md), generated by tools/artgen/lodgings_art.py with the "
           "atlas assets/lodgings/furnishings.png. Ids are saved and sent: append only. w/h are 8 px grid "
           "cells; mount floor|small|wall|ceiling|rug; cost counts against the room's budget.")
    data = {"_doc": doc, "atlas": "res://assets/lodgings/furnishings.png",
            "walls": WALL_STYLES, "floors": FLOOR_STYLES, "plaques": PLAQUES, "furnishings": cat}
    root = os.path.abspath(os.path.join(out_root, "..", "data"))
    with open(os.path.join(root, "furnishings.json"), "w") as fh:
        json.dump(data, fh, indent=1)
        fh.write("\n")


def contact_sheet(path, scale=2):
    """Every furnishing on a dark wall with its name, at `scale` (the previews)."""
    from PIL import ImageDraw
    images = [f[12]() for f in FURNISHINGS]
    cols = 8
    cw, ch = 88, 72
    rows = (len(images) + cols - 1) // cols
    sheet = Image.new("RGBA", (cols * cw, rows * ch), (36, 28, 48, 255))
    dr = ImageDraw.Draw(sheet)
    for i, (f, im) in enumerate(zip(FURNISHINGS, images)):
        cx, cy = (i % cols) * cw, (i // cols) * ch
        img = Image.fromarray(im, "RGBA")
        sheet.alpha_composite(img, (cx + (cw - img.width) // 2, cy + 54 - img.height))
        dr.line([(cx + 4, cy + 55), (cx + cw - 4, cy + 55)], fill=(90, 70, 60, 255))
        dr.text((cx + 3, cy + 58), f[1][:15], fill=(240, 228, 200, 255))
    sheet = sheet.resize((sheet.width * scale, sheet.height * scale), Image.NEAREST)
    sheet.save(path)


if __name__ == "__main__":
    if "--sheet" in sys.argv:
        contact_sheet(sys.argv[sys.argv.index("--sheet") + 1])
    else:
        HERE = os.path.dirname(os.path.abspath(__file__))
        build(os.path.join(HERE, "..", "..", "godot", "assets"))
