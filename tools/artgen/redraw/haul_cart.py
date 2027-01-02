"""Patience, the lamp cart of the Dead Mile (docs/LAMP_CART.md): an old hand cart, painted once, with a lamp as tall as a door. She is
put together by the engine: far wheels, body, near wheels, lamp, bell. Everything here is drawn round the road between her wheels:
anchor (OX, OY)."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from artkit import CRIMSON, EMBER, GOLD, INK, LEATHER, STEEL, WOOD

W, H = 120, 104
OX, OY = 58, 99
BIG, SMALL = (37, 84, 14), (80, 88, 10)     # wheels: middle and radius
LAMP = (60, 47)                             # the middle of the flame
BELL = (95, 46)                             # where the bell hangs
OAK = K.ramp("20152a", "3c2636", "5c3a3a", "7f5440", "a8764e", "cfa267")
RED = K.ramp("2a1230", "51203a", "7c2f3c", "a5483f", "c9714c", "e6a468")
BRASS = K.ramp("321a2e", "66382e", "9c6230", "cf943a", "f0c65a", "fff0b0")
GLASS = K.ramp("15132a", "26233f", "3a3a58", "545a76", "8792a0", "c3cbd0")


def wheel(r, k, far=False):
    """A spoked wheel, turned by `k` quarters of the way from one spoke to the next. Cell 2r+6, middle in the middle."""
    n = 2 * r + 6
    s = K.Spr(n)
    c = n / 2
    wood = (0, 1, 2) if far else (1, 2, 3, 4)
    rim = s.ell(c, c, r, r) & ~s.ell(c, c, r - 3.2, r - 3.2)
    s.put(s.ell(c, c, r + 1, r + 1) & ~s.ell(c, c, r - 4.2, r - 4.2), INK)
    s.solid(rim, OAK, tones=wood, outline=None, radius=3)
    tyre = s.ell(c, c, r, r) & ~s.ell(c, c, r - 1.1, r - 1.1)
    gx, gy = R.grid(n, n)
    s.put(tyre, STEEL[1])
    if not far:
        s.put(tyre & (gy < c - r * 0.25) & (gx > c - r * 0.5), STEEL[3])
    for i in range(8):
        a = i * 45 + k * 45 / 4 - 90
        p0, p1 = K.polar(c, c, 2.5, a), K.polar(c, c, r - 2.6, a)
        m = s.limb([p0, p1], 1.25, 0.95)
        s.put(R.dilate(m) & ~m & s.ell(c, c, r - 3.2, r - 3.2) & ~rim, INK)
    for i in range(8):
        a = i * 45 + k * 45 / 4 - 90
        p0, p1 = K.polar(c, c, 2.5, a), K.polar(c, c, r - 2.6, a)
        m = s.limb([p0, p1], 1.25, 0.95)
        up = K.sin(np.deg2rad(a)) < 0.2
        s.put(m & ~rim, OAK[1 if far else 3 if up else 2])
    hub = s.ell(c, c, 3.6, 3.6)
    s.put(R.dilate(hub) & ~hub, INK)
    s.solid(hub, BRASS, tones=(1, 1, 2) if far else (1, 2, 3, 4), outline=None, radius=4)
    return s


def body(deg=0.0):
    """Bed, keg, post and bar; `deg` tips her (up in front: below zero)."""
    s = K.Spr(W, H)
    piv = (BIG[0], BIG[1])
    q = lambda *p: K.xform(p, piv, deg, pivot=piv)  # noqa: E731
    at = lambda x, y: K.xform([(x, y)], piv, deg, pivot=piv)[0]  # noqa: E731
    # the bar one pushes at: two shafts and a grip wound with cord
    for dy, t in ((-3, (0, 1, 2)), (0, (1, 2, 3, 4))):
        m = s.limb(q((34, 78 + dy), (18, 79 + dy), (9, 75 + dy)), 1.9, 1.6)
        s.solid(m, OAK, tones=t, radius=3)
    m = s.limb(q((8.5, 69), (8.5, 79)), 2.2)
    s.solid(m, LEATHER, tones=(1, 2, 3, 4), radius=3)
    for y in (71, 74, 77):
        x, yy = at(7, y)
        s.put(s.rect(int(x), int(yy), int(x) + 2, int(yy)), LEATHER[1])
    # the keg of oil, lying across behind the lamp
    keg = s.poly(q((21, 55), (24, 50), (43, 50), (46, 55), (46, 62), (43, 67), (24, 67), (21, 62)))
    s.solid(keg, OAK, tones=(1, 2, 3, 4), radius=9, cuts=(0.25, 0.55, 0.86))
    for y in (55, 60):
        s.put(s.line(*q((22, y), (45, y))) & keg, OAK[2])
    for x in (26, 40):
        m = s.poly(q((x, 50), (x + 3, 50), (x + 3, 67), (x, 67))) & keg
        s.put(m, BRASS[2])
        s.put(m & (R.grid(W, H)[1] < at(x, 56)[1]), BRASS[3])
        s.put(m & (R.grid(W, H)[1] >= at(x, 63)[1]), BRASS[1])
    # a pipe from the keg to the lamp
    m = s.limb(q((44, 63), (49, 65), (52, 61)), 1.1)
    s.solid(m, BRASS, tones=(2, 3), cuts=(0.5,), radius=2)
    # the bell's post: a swan neck out over the front
    neck = s.limb(q((88, 68), (88, 50), (89, 43), (93, 40), (95, 43)), 1.7, 1.1)
    s.solid(neck, BRASS, tones=(1, 2, 3, 4), radius=2)
    # bundle on the front of the bed: a rolled blanket under a strap
    roll = s.ell(*at(78, 62), 7.5, 5.5, deg)
    s.solid(roll, K.NAVY, tones=(1, 2, 3), radius=6)
    swirl = s.ell(*at(78, 62), 3.4, 2.4, deg)
    s.put(swirl, K.NAVY[1])
    s.put(s.ell(*at(78, 62), 1.6, 1.0, deg), K.NAVY[3])
    # the bed: three planks that were red once, cream at the edge, and a beam under them
    beam = s.poly(q((26, 76), (92, 76), (96, 73), (97, 76), (92, 81), (26, 81)))
    s.solid(beam, OAK, tones=(0, 1, 2, 3), cuts=(0.15, 0.45, 0.8), radius=4)
    side = s.poly(q((22, 65), (94, 65), (98, 62), (96, 76), (25, 76)))
    s.put(R.dilate(side) & ~side, INK)
    gy = R.grid(W, H)[1]
    gx = R.grid(W, H)[0]
    s.put(side, RED[3])
    for x0, x1, t in ((22, 40, 2), (58, 66, 2), (82, 90, 4)):    # the paint wore off unevenly
        s.put(s.poly(q((x0, 65), (x1, 65), (x1 + 2, 76), (x0 + 1, 76))) & side, RED[t])
    for y in (68.4, 72.2):
        s.put(s.line(*q((22, y), (97, y))) & side, RED[1])
    s.put(s.poly(q((22, 73), (97, 73), (97, 77), (22, 77))) & side & ~s.line(*q((22, 72.2), (97, 72.2))), RED[2])
    top = s.line(*q((22, 65), (94, 65), (98, 62)))
    s.put(top, RED[5])
    for x, w in ((47, 5), (70, 4), (33, 3)):                     # bare wood where hands and crates have been
        s.put(s.poly(q((x, 66), (x + w, 66), (x + w - 1, 68), (x + 1, 68))) & side, OAK[4])
    # brass corners, the plate with her name
    for x0, x1 in ((22, 27), (91, 97)):
        m = s.poly(q((x0, 65), (x1, 65 if x0 < 50 else 63.5), (x1 - (0 if x0 < 50 else 1), 76), (x0 + 1, 76))) & side
        s.put(m, BRASS[3])
        s.put(m & ~R.shift(m, 1, 0), BRASS[2])
        s.put(m & ~R.shift(m, 0, 1), BRASS[5])
        s.put(s.px(at(x0 + 3, 68), at(x0 + 3, 73)), BRASS[1])
    plate = s.poly(q((51, 68), (71, 68), (71, 74), (51, 74)))
    s.put(R.dilate(plate) & ~plate, RED[0])
    s.put(plate, BRASS[4])
    s.put(plate & (gy > at(60, 72.4)[1]), BRASS[3])
    for i, h in enumerate((2, 2, 1, 2, 1, 2, 2, 2)):             # "PATIENCE", as well as it can still be read
        x, y = at(53 + i * 2.2, 70)
        s.put(s.rect(int(x), int(y), int(x), int(y) + h - 1), BRASS[0])
    # a tin cup on a hook
    x, y = (int(round(v)) for v in at(74, 78))
    s.stamp([".K..", "KabK", "KabKK", "KabK.", ".KK.."], x, y, {"K": INK, "a": STEEL[2], "b": STEEL[4]})
    # axle blocks over the wheels
    for cx, cy, _ in (BIG, SMALL):
        x, y = at(cx, cy)
        m = s.poly([(x - 5, y - 7), (x + 5, y - 7), (x + 3, y), (x - 3, y)])
        s.solid(m, OAK, tones=(0, 1, 2), cuts=(0.3, 0.7), radius=4)
    return s


def _flame(s, level, f, clip):
    """The lamp's fire in front of its glass: another shape for each strength."""
    x, y = LAMP[0], LAMP[1] + 11
    sway = (0, 1, -1)[f]
    w, h = {1: (3.2, 7), 2: (5.2, 14), 3: (7.4, 20)}[level]
    h += (0, 1, -1)[f] * (1 if level < 3 else 1.5)
    outer = s.blob([(x - w, y - h * 0.18), (x - w * 0.72, y - h * 0.55), (x + sway, y - h), (x + w * 0.62, y - h * 0.55), (x + w, y - h * 0.18), (x, y + 1)]) & clip
    inner = s.blob([(x - w * 0.6, y - h * 0.12), (x - w * 0.4, y - h * 0.40), (x + sway * 0.6, y - h * 0.66), (x + w * 0.42, y - h * 0.36), (x + w * 0.6, y - h * 0.1), (x, y + 0.6)]) & clip
    core = s.ell(x, y - h * 0.16, w * 0.36, h * 0.16) & clip
    s.put(outer, EMBER[3] if level > 1 else EMBER[2])
    s.put(inner, EMBER[4] if level > 1 else EMBER[3])
    s.put(core, EMBER[5] if level > 1 else EMBER[4])


def lamp(level=3, f=0):
    """The great lamp, standing on the bed. level: 0 out, 1 low, 2 good, 3 bright."""
    s = K.Spr(W, H)
    cx = LAMP[0]
    gx, gy = R.grid(W, H)
    # foot: a turned stand in the bed
    m = s.poly([(cx - 10, 65), (cx - 8, 61), (cx + 8, 61), (cx + 10, 65)])
    s.solid(m, BRASS, tones=(1, 2, 3, 4), radius=4)
    # glass: wide below, narrow on top
    glass = s.poly([(cx - 11, 35), (cx + 11, 35), (cx + 14, 47), (cx + 12, 59), (cx - 12, 59), (cx - 14, 47)])
    s.put(R.dilate(glass) & ~glass, INK)
    back = {0: GLASS[1], 1: K.hx("3a1c34"), 2: EMBER[1], 3: EMBER[2]}[level]
    s.put(glass, back)
    if level == 0:
        s.put(s.poly([(cx + 3, 35), (cx + 8, 35), (cx - 1, 59), (cx - 7, 59)]) & glass, GLASS[2])
        # the wick, and a thread of soot
        s.put(s.rect(cx - 1, 52, cx, 58), GLASS[0])
        s.put(s.px((cx, 50), (cx - 1, 48), (cx, 46)), GLASS[3])
    else:
        r = {1: 7, 2: 11, 3: 15}[level] + (0, 0.6, -0.6)[f]
        s.put(s.ell(cx, LAMP[1] + 4, r, r) & glass, {1: EMBER[1], 2: EMBER[2], 3: EMBER[3]}[level])
        _flame(s, level, f, glass)
    # cage: six ribs, one band, lit from inside
    lit = level >= 2
    for x0, xm, x1, t in ((-11, -14, -12, 2), (-5, -6.4, -5.5, 1), (5, 6.4, 5.5, 3), (11, 14, 12, 4)):
        m = s.line((cx + x0, 35), (cx + xm, 47), (cx + x1, 59))
        if abs(x0) > 6:
            m |= R.shift(m, 1 if x0 < 0 else -1, 0)
        s.put(m, BRASS[min(5, t + (1 if lit and abs(x0) < 6 else 0))])
    band = s.poly([(cx - 14, 46), (cx + 14, 46), (cx + 14, 48), (cx - 14, 48)]) & R.dilate(glass)
    s.put(band & (np.abs(gx - cx) > 7), BRASS[3])
    s.put(band & (np.abs(gx - cx) > 7) & (gy < 47), BRASS[4])
    # dish
    dish = s.poly([(cx - 15, 58), (cx + 15, 58), (cx + 12, 62), (cx - 12, 62)])
    s.solid(dish, BRASS, tones=(1, 2, 3, 4), radius=3)
    s.put(s.rect(cx - 14, 58, cx + 13, 58), BRASS[5])
    # roof: a bell of beaten copper with a smoke hat and a ring
    roof = s.blob([(cx - 16, 36), (cx - 15, 32.5), (cx - 8, 29), (cx - 5, 23), (cx, 21.5), (cx + 5, 23), (cx + 8, 29), (cx + 15, 32.5), (cx + 16, 36), (cx, 36.5)])
    s.solid(roof, BRASS, tones=(1, 2, 3, 4), radius=8, cuts=(0.28, 0.6, 0.9))
    s.put(s.rect(cx - 15, 35, cx + 14, 35), BRASS[1])
    for x0, x1 in ((-8, -5), (8, 5)):
        s.put(s.line((cx + x0 * 1.5, 34), (cx + x1, 25)) & roof, BRASS[1 if x0 < 0 else 2])
    hat = s.poly([(cx - 6, 21), (cx + 6, 21), (cx + 4, 17), (cx - 4, 17)])
    s.solid(hat, BRASS, tones=(1, 2, 3, 4), radius=3)
    if lit:
        s.put(s.rect(cx - 3, 20, cx + 2, 20), EMBER[4])
    ring = s.ell(cx, 13.5, 3.6, 3.6) & ~s.ell(cx, 13.5, 2.0, 2.0)
    s.put(R.dilate(ring) & ~s.alpha, INK)
    s.put(ring, BRASS[3])
    s.put(ring & (gy < 12), BRASS[5])
    return s


def bell(f=None):
    """The small bell at her front. None: still; else 0..3, swinging."""
    s = K.Spr(28, 24)
    deg = 0 if f is None else (16, 26, -16, -26)[f]
    piv = (14, 4)
    q = lambda *p: K.xform(p, piv, deg, pivot=piv)  # noqa: E731
    clap = K.xform([(14, 16.5)], piv, -deg * 0.5, pivot=piv)[0]
    m = s.ell(*clap, 1.7, 1.7)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, STEEL[3])
    b = s.poly(q((12, 5), (16, 5), (18.4, 9), (18.6, 12), (20.4, 15), (7.6, 15), (9.4, 12), (9.6, 9)))
    s.solid(b, BRASS, tones=(1, 2, 3, 4), radius=5, cuts=(0.2, 0.5, 0.84))
    s.put(s.line(*q((8, 14.4), (20, 14.4))) & b, BRASS[2])
    s.put(s.line(*q((9.6, 11.6), (18.4, 11.6))) & b, BRASS[5])
    s.put(s.ell(14, 4, 1.6, 1.6), BRASS[2])
    return s


TIPS = {"rest": 0.0, "strain": -3.4, "nod": 2.2}


def points():
    """Where her parts are, from the road between her wheels: wheels, and what moves with the bed when it tips."""
    def tipped(p, deg):
        x, y = K.xform([p], (BIG[0], BIG[1]), deg, pivot=(BIG[0], BIG[1]))[0]
        return [round(x) - OX, round(y) - OY]
    return {"big": [BIG[0] - OX, BIG[1] - OY], "small": [SMALL[0] - OX, SMALL[1] - OY],
            "bell": {n: tipped(BELL, d) for n, d in TIPS.items()}, "lamp": {n: [a - b for a, b in zip(tipped(LAMP, d), tipped(LAMP, 0))] for n, d in TIPS.items()},
            "flame": [LAMP[0] - OX, LAMP[1] - OY], "radius": [BIG[2], SMALL[2]]}


FRAMES = {
    "body": (lambda: [(n, body(d)) for n, d in TIPS.items()], (OX, OY)),
    "wheel_big": (lambda: [(str(k), wheel(BIG[2], k)) for k in range(4)], (BIG[2] + 3,) * 2),
    "wheel_small": (lambda: [(str(k), wheel(SMALL[2], k)) for k in range(4)], (SMALL[2] + 3,) * 2),
    "wheel_far": (lambda: [(str(k), wheel(BIG[2] - 1, k, True)) for k in range(4)], (BIG[2] + 2,) * 2),
    "lamp": (lambda: [(f"{n}_{f}", lamp(i, f)) for i, n in enumerate(("out", "low", "good", "bright")) for f in range(3)], (OX, OY)),
    "bell": (lambda: [("still", bell())] + [(f"ring_{f}", bell(f)) for f in range(4)], (14, 4)),
}


def whole(level=3, f=0, deg=0.0, turn=0, ring=None):
    """All of her, as the engine puts her together (pictures, furnishings, icons)."""
    s = K.Spr(W, H)
    for (cx, cy, r), d in ((BIG, 7), (SMALL, 6)):
        wh = wheel(r - 1, turn, True)
        s.over(wh, cx + d - wh.w // 2, cy - 2 - wh.w // 2)
    s.over(lamp(level, f), 0, 0)
    b = body(deg)
    s.over(b)
    for cx, cy, r in (BIG, SMALL):
        wh = wheel(r, turn)
        s.over(wh, cx - wh.w // 2, cy - wh.w // 2)
    s.over(bell(ring), BELL[0] - 14, BELL[1] - 4)
    return s
