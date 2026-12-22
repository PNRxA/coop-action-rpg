"""Shellgrub (32x32): a soft lilac grub under a mossy dome of ruin stone, with amber eyes on stalks.

Calm on purpose: it is the first enemy of the game. One big shape (the shell: three slabs under one
moss cap), one medium one (the grub) and one accent (the eyes; the amber growth is only an echo).

The shell and the head are hand-placed pixels. They tilt by shifting whole columns, so their tone
clusters stay clean. The body is a tube drawn column by column between a gripping tail and a
gripping head foot; the inchworm walk lifts its middle, and only there it shows its segments.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

CELL = 32
FLOOR = 29              # last row of the body; the outline lies on row 30, the anchor on 31
F, S, M = K.FLESH, K.STONE, K.MOSS
E = K.EMBER[:5] + [K.hx("fff09e")]     # lightest tone kept yellow enough for the emissive overlay

KEY = {"1": S[1], "2": S[2], "3": S[3], "4": S[4], "g": M[2], "G": M[3], "L": M[4]}
SHELL = ("......GGLLLL......",
         "....GGGGLLLLLL....",
         "...gGGGGGLLLLGG...",
         "..ggGGGGGGGGGGG...",
         ".gggGGGGGGGGGGG33.",
         ".ggggGGg33GGGGg44.",
         "2ggg2ggg333gGg1444",
         "22gg21333333g31344",
         "222221333333313334",
         "222221333333313333",
         "122221133333213332",
         ".11111122222212221")
CRACK = (9, 9, 10, 9, 8, 8, 9, 10, 10, 9, 8, 9)       # column of the break, per shell row
GROWTH = (".yy..", ".yoa.", ".yoa.", "oyoao", "ooaao")
GROWTH_KEY = {"y": E[4], "o": E[3], "a": E[2]}

HEAD = ("..3444...",
        ".3444444.",
        "334444444",
        "333444444",
        "333344444",
        "333333334",
        "233333333",
        "223333332",
        ".2222222.")
HEAD_KEY = {"2": F[2], "3": F[3], "4": F[4]}
EYE = (".yyw.", "yykww", "oykky", "oykky", ".ooy.")
EYE_FAR = (".y.", "yky", "oko", ".o.")
LID = (".333.", "33333", "kkkkk", "22222", ".222.")
EYE_KEY = {"o": E[3], "y": E[4], "w": E[5], "a": E[2], "k": K.INK, "3": F[4], "2": F[3]}


def paste(s, art, key, x, y, tilt=0.0, side=0, ring=K.INK):
    """Pixels with an outline ring. tilt = rows the right end sinks below the left one.
    side: -1 / 1 = only the part left / right of the crack, with a dark broken face."""
    w = len(art[0])
    cells = []
    for i in range(w):
        dy = int(math.floor((i / (w - 1) - 0.5) * tilt + 0.5))
        for j, row in enumerate(art):
            c = CRACK[j + len(CRACK) - len(art)] if side else 0
            if row[i] != "." and (i - c + (side > 0)) * side >= 0 + (side > 0):
                cells.append((x + i, y + j + dy, "1" if side and i in ((c, c - 1) if side < 0 else (c,)) else row[i]))
    m = s.px(*[(cx, cy) for cx, cy, _ in cells])
    s.put(R.dilate(m) & ~m, ring)
    for cx, cy, ch in cells:
        if 0 <= cx < s.w and 0 <= cy < s.h:
            s.rgba[cy, cx] = key[ch]
    return m


def shell(s, x, y, tilt=0.0, grow=0):
    """(x, y) = left end and bottom row of the dome. The growth sits in the moss on its back."""
    gx, gy = x + 3, y - len(SHELL) - 2 + (-1 if tilt > 2 else 0) + grow
    paste(s, GROWTH, GROWTH_KEY, gx, gy)
    return paste(s, SHELL, KEY, x, y - len(SHELL) + 1, tilt)


def body(s, xr, xf, arch):
    """The tube between the tail tip `xr` and the front foot `xf`, its middle lifted by `arch`."""
    n = xf - xr
    m = R.empty(CELL, CELL)
    lit, low, crease, notch = m.copy(), m.copy(), m.copy(), m.copy()
    folds = [xr + int(round(t * n)) for t in ((0.27, 0.5, 0.73) if arch >= 2 else (0.27, 0.54))]
    for x in range(xr, xf + 1):
        t = (x - xr) / n
        u = min(1.0, max(0.0, (min(t, 1 - t) - 0.14) / 0.30))
        up = int(math.floor(arch * K.ease(u) + 0.5))
        bot = FLOOR - up
        top = bot - 6 + {0: 4, 1: 3, 2: 2, 3: 1, 4: 1}.get(x - xr, 0)
        m[top:bot + 1, x] = True
        lit[top:bot - (3 if arch >= 2 else 4), x] = True
        low[bot - 1:bot + 1, x] = True
        if x in folds:
            crease[top if arch >= 2 else bot - 3:bot, x] = True
            notch[bot, x] = arch < 1
    m &= ~notch
    m[FLOOR, xr] = False
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[3])
    s.put(m & lit, F[4] if arch >= 2 else F[2])        # flat on the floor its back lies in the shade of the shell
    s.put(m & low, F[2])
    s.put(m & crease, F[1] if arch >= 2 else F[2])


def stalk(s, foot, tip, near, shut=False):
    pts = s.line(foot, tip)
    if near:
        pts |= R.shift(pts, 1, 0)
    s.put(R.dilate(pts) & ~pts, K.INK)
    s.put(pts, F[3] if near else F[2])
    art = (LID if shut else EYE) if near else EYE_FAR
    paste(s, art, EYE_KEY, tip[0] - (2 if near else 1), tip[1] - len(art) + 1)


def head(s, x, y, look=(0, 0), shut=False):
    """(x, y) = left column and bottom row of the head; `look` moves the eyes (they lag)."""
    dx, dy = look
    if not shut:                # a flinching grub pulls the far eye in
        stalk(s, (x + 2, y - 7), (x + 1 + dx, y - 14 + dy), False)
    skin = np.all(s.rgba[..., :3] == F[3][:3], axis=-1) | np.all(s.rgba[..., :3] == F[2][:3], axis=-1)
    skin |= np.all(s.rgba[..., :3] == F[4][:3], axis=-1)
    m = paste(s, HEAD, HEAD_KEY, x, y - 8)
    s.put(R.dilate(m) & ~m & skin, F[1])                       # a fold, not a line, towards the body
    s.put(s.px((x + 5, y - 2), (x + 6, y - 2), (x + 7, y - 3)), F[1])          # mouth
    stalk(s, (x + 5, y - 8), (x + 6 + dx, y - 12 + dy), True, shut)


def grub(xr=2, xf=25, arch=1.0, sh=(2, 23, 0.0), hd=(20, 29), look=(0, 0), shut=False, grow=0):
    s = K.Spr(CELL)
    body(s, xr, xf, arch)
    shell(s, *sh, grow=grow)
    head(s, *hd, look=look, shut=shut)
    return s


def flat(s, x0, x1, h):
    """The body gone limp."""
    m = s.blob([(x0, FLOOR + 1), (x0 + 1, FLOOR + 1 - h * 0.7), (x0 + 5, FLOOR + 1 - h), (x1 - 5, FLOOR + 1 - h),
                (x1 - 1, FLOOR + 1 - h * 0.7), (x1, FLOOR + 1)]) & s.rect(1, 0, 30, FLOOR)
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[3])
    s.put(m & ~R.shift(m, 0, -1), F[2])


def deaths():
    # the blow: everything is pressed flat, the dome cracks
    a = K.Spr(CELL)
    flat(a, 3, 27, 4.6)
    m = shell(a, 2, 26, 1.0)
    for j, c in enumerate(CRACK):
        a.put(a.px((2 + c, 15 + j), (3 + c, 15 + j)) & R.erode(m), K.INK)
    head(a, 20, 29, look=(0, 4), shut=True)
    # it bursts: the halves jump apart, the growth flies off
    b = K.Spr(CELL)
    flat(b, 5, 27, 4.6)
    paste(b, SHELL, KEY, 2, 14, -5, -1)
    paste(b, SHELL, KEY, 11, 13, 5, 1)
    paste(b, GROWTH, GROWTH_KEY, 13, 7)
    # they land and tip outwards
    d = K.Spr(CELL)
    flat(d, 6, 26, 3.0)
    paste(d, SHELL, KEY, 2, 17, -3, -1)
    paste(d, SHELL, KEY, 11, 16, 5, 1)
    paste(d, GROWTH, GROWTH_KEY, 13, 23)
    # a small heap
    e = K.Spr(CELL)
    paste(e, SHELL[2:], KEY, 2, 20, -3, -1)
    paste(e, SHELL[4:], KEY, 11, 21, 4, 1)
    paste(e, (".yyo.", "yooaa"), GROWTH_KEY, 13, 28)
    for f in (a, b, d, e):
        f.rgba[FLOOR + 1:] = 0
        f.rgba[FLOOR + 1][f.rgba[FLOOR, :, 3] > 0] = K.INK
    return [a, b, d, e]


def frames():
    idle = [grub(),
            grub(look=(0, 1)),
            grub(sh=(2, 24, 0), look=(0, 1)),
            grub(sh=(2, 24, 0))]
    # 0-2: the head foot grips, the tail is hauled in and the back humps up;
    # 3-5: the tail grips, the head shoots forward and the shell drops after it
    walk = [grub(2, 25, 0.0, (2, 24, 0.0), (20, 29), (0, 1)),
            grub(4, 25, 2.4, (2, 22, 1.6), (20, 29), (0, 0)),
            grub(6, 24, 4.6, (3, 20, 0.0), (19, 29), (0, -1)),
            grub(6, 24, 4.0, (3, 20, -2.4), (20, 28), (-1, -1)),
            grub(4, 25, 2.0, (3, 22, -2.4), (21, 28), (-1, 0)),
            grub(3, 25, 0.0, (3, 24, 0.0), (21, 29), (0, 1))]
    hurt = [grub(5, 23, 2.0, (2, 22, -3.0), (18, 29), (0, 4), True)]
    return {"idle": idle, "walk": walk, "hurt": hurt, "death": deaths()}


ENEMIES = {"shellgrub": frames}
