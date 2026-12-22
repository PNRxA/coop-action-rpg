"""Shellgrub (32x32): a lilac grub hauling a mossy block of ruin stone with an amber growth.

The body is two gripping ends (`xr` tail, `xf` head foot) with an arch between them. The shell
rides on the arch in its own frame (position + tilt), the growth, sprout and eye stalks follow
with one frame of lag.
"""
from __future__ import annotations

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit as K  # noqa: E402
import raster as R  # noqa: E402

CELL = 32
F, S, M = K.FLESH, K.STONE, K.MOSS
E = K.EMBER[:5] + [K.hx("fff09e")]     # lightest tone kept yellow enough for the emissive overlay

EYE_NEAR = (".yw.", "oykw", "oyky", ".oo.")
EYE_FAR = ("oyw", "oky", "aoo")
LID_NEAR = ("lkll", "llkl", "lkll", ".mm.")
LID_FAR = ("kll", "lkl", "kmm")
EYE_KEY = {"o": E[3], "y": E[4], "w": E[5], "a": E[2], "k": K.INK, "l": F[4], "m": F[3]}


class Frame:
    """A local frame: origin, tilt (clockwise degrees) and scale."""

    def __init__(self, x, y, deg=0.0, sx=1.0, sy=1.0):
        self.o, self.deg, self.sx, self.sy = (x, y), deg, sx, sy

    def __call__(self, *pts):
        return K.xform(pts, self.o, self.deg, self.sx, self.sy)

    def one(self, x, y):
        return self(((x), (y)))[0]


def quad(a, b, c, n=5):
    return [tuple((1 - t) ** 2 * a[i] + 2 * t * (1 - t) * b[i] + t * t * c[i] for i in (0, 1))
            for t in (k / n for k in range(n + 1))]


def crystal(s, foot, tip, w, tones, cut=0.42):
    """A blunt amber prism from `foot` to `tip`: dark side, face, lit side and a slanted cap."""
    dx, dy = tip[0] - foot[0], tip[1] - foot[1]
    n = math.hypot(dx, dy) or 1.0
    ux, uy = dx / n, dy / n
    if uy > 0.3:
        px, py = uy, -ux
    else:
        px, py = -uy, ux
    def at(t, o):
        return (foot[0] + dx * t + px * o * w, foot[1] + dy * t + py * o * w)
    m = s.poly([at(0, -0.8), at(1 - cut, -1), at(1, -0.1), at(1, 0.15), at(1 - cut * 0.7, 1), at(0, 0.8)])
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, E[tones[1]])
    s.put(m & s.poly([at(-0.2, -2), at(1 - cut, -2), at(1 - cut, -0.25), at(-0.2, -0.25)]), E[tones[0]])
    s.put(m & s.poly([at(1 - cut * 1.1, -0.3), at(1.2, -0.5), at(1.2, 2), at(1 - cut * 1.1, 2)]), E[tones[2]])


def growth(s, T, lean=0.0):
    """The amber growth on the back of the shell: one big prism and a stub on each side."""
    crystal(s, T.one(-5.0, -7.0), T.one(-6.4 + lean, -11.6), 1.5, (1, 2, 3))
    crystal(s, T.one(0.9, -8.6), T.one(2.4 + lean, -12.6), 1.5, (2, 3, 4))
    crystal(s, T.one(-2.0, -7.6), T.one(-2.2 + lean, -15.6), 2.2, (3, 4, 5))


def shell_stone(s, T):
    """The ruin block: hard planes, a carved rim, two joints."""
    out = s.blob(T((-7.0, 3.6), (-9.3, 1.2), (-9.0, -2.0), (-7.0, -5.8), (-3.2, -8.8), (1.0, -9.6), (5.0, -8.0),
                   (7.8, -4.4), (9.2, -0.4), (8.8, 2.0), (7.0, 3.6))) & s.poly(T((-20, 3.2), (-20, -20), (20, -20), (20, 3.2)))
    m = out
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, S[3])
    s.put(m & s.poly(T((-14, 4), (-14, -7), (-6.6, -7), (-5.6, 4))), S[2])
    s.put(m & s.poly(T((3.6, -10), (12, -8), (12, -2.8), (7.0, -2.8), (3.6, -5.4))), S[4])
    # carved rim: dark groove, lit lip
    s.put(m & s.poly(T((-14, -0.4), (14, -0.4), (14, 0.6), (-14, 0.6))), S[1])
    s.put(m & s.poly(T((-14, 0.6), (14, 0.6), (14, 1.7), (-14, 1.7))), S[3])
    s.put(m & s.poly(T((-4.6, 0.6), (14, 0.6), (14, 1.7), (-4.6, 1.7))), S[4])
    s.put(m & s.poly(T((-14, 1.7), (14, 1.7), (14, 4), (-14, 4))), S[2])
    # joints between the blocks
    a = s.line(T.one(-1.6, -5.0), T.one(-1.6, -0.6)) | s.line(T.one(4.4, -4.6), T.one(4.4, -0.6))
    s.put(m & a, S[1])
    return m


def moss_cap(s, T, clip, lag=0.0):
    cap = s.blob(T((-9.4, -2.6), (-7.6, -6.4), (-3.4, -9.8), (1.2, -10.6), (5.4, -8.8), (7.8, -5.2), (0, -5.0)))
    cap |= s.poly(T((-9.6, -5), (-4.0, -5.4), (-4.4 + lag, -2.6), (-5.4 + lag, -1.4), (-7.0 + lag, -1.4), (-8.4, -3.0)))
    cap |= s.poly(T((0.2, -5.6), (5.0, -5.8), (3.6 + lag, -3.0), (1.4 + lag, -3.0)))
    cap &= ~s.poly(T((-4.0, -5.2), (-3.0, -6.0), (-0.6, -6.0), (0.4, -5.2), (0.4, 0), (-4, 0)))
    cap &= R.dilate(clip)
    s.put(R.shift(cap, 0, 1) & clip & ~cap, S[1])
    s.put(cap, M[2])
    s.put(cap & s.poly(T((-6.8, -12), (8, -12), (7.6, -6.2), (3.0, -6.6), (-1, -7.2), (-5.4, -6.0), (-6.4, -4))), M[3])
    s.put(cap & s.poly(T((1.0, -12), (6.4, -12), (6.4, -7.2), (3.2, -8.2), (1.0, -8.6))), M[4])


def sprout(s, T, sway=0.0, droop=0.0):
    a, b = T.one(5.2, -7.6), T.one(6.0 + sway * 0.4, -10.6 + droop)
    c = T.one(8.0 + sway, -11.6 + droop * 1.8)
    stem = s.line(a, b) | s.line(b, c)
    tip = s.px(c, (c[0] + 1, c[1]), (c[0] + 1, c[1] + 1), (c[0], c[1] + 1))
    m = stem | tip
    s.put(R.dilate(m) & ~m & ~s.alpha, K.INK)
    s.put(stem, M[3])
    s.put(tip, M[4])


def stalk(s, base, length, bend, back, near, eyes):
    """An eye stalk; `bend` moves the tip sideways, the middle trails behind it."""
    tip = (base[0] + bend, base[1] - length)
    mid = (base[0] + bend * back, base[1] - length * 0.62)
    pts = quad(base, mid, tip)
    m = R.empty(s.w, s.h)
    for p, q in zip(pts, pts[1:]):
        m |= s.line(p, q)
    if near:
        m |= R.shift(m, 1, 0)
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[3 if near else 2])
    if near:
        s.put(m & ~R.shift(m, 1, 0), F[2])
    x, y = int(round(tip[0])), int(round(tip[1]))
    art = (EYE_NEAR if near else EYE_FAR) if eyes == "open" else (LID_NEAR if near else LID_FAR)
    x, y = x - (1 if near else 0), y - len(art) + 1
    e = s.px(*[(x + i, y + j) for j, row in enumerate(art) for i, ch in enumerate(row) if ch != "."])
    s.put(R.dilate(e) & ~e, K.INK)
    s.stamp(art, x, y, EYE_KEY)


def body(s, xr, xf, arch, head, ground=30.0, pulse=None):
    """The soft body: returns nothing, draws tail, arch, prolegs and head."""
    mid = (xr + xf) / 2
    hx, hy = head
    top = 22.0 - arch
    und = ground - 0.6 - arch * 1.25
    m = s.blob([(xr - 3.4, ground - 0.8), (xr - 2.2, ground - 3.6), (xr + 1.5, top + 1.2), (mid, top - 0.4),
                (xf - 2, top + 0.6), (hx + 1.0, hy - 3.4), (hx + 3.9, hy - 0.8), (hx + 3.4, hy + 2.6),
                (xf + 2.6, ground - 1.2), (xf + 1.2, ground), (xf - 3.0, ground), (xf - 5.0, ground - 0.8 - arch * 0.5),
                (mid, und), (xr + 4.6, ground - 0.8 - arch * 0.5), (xr + 2.6, ground), (xr - 2.0, ground)])
    m &= s.rect(1, 0, 30, int(ground) - 1)
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[2])
    # underside: the pleated foot, darker, with pale grip pads
    low = m & ~R.shift(m, 0, -2)
    s.put(low, F[1])
    # ribs: soft bulges between creases, following the arch
    n = 5
    for k in range(n):
        t = (k + 0.5) / n
        x = xr + (xf - xr) * t
        y = 25.4 - arch * 1.05 * math.sin(math.pi * t)
        lit = 0 if pulse is None else (1 if k == pulse else 0)
        w = (xf - xr) / n * 0.36
        s.put(m & ~low & s.ell(x + 0.2, y + 0.4, w + 0.3, 1.9), F[3 + lit])
    for x0 in (xr - 0.4, xr + 2.4, xf - 2.4, xf + 0.6):
        s.put(m & s.rect(round(x0), int(ground) - 2, round(x0), int(ground) - 1), F[3])
    # head: its own ball, lit from the front
    h = s.ell(hx, hy, 4.4, 4.2)
    h &= s.rect(1, 0, 30, int(ground) - 1)
    s.put(R.dilate(h) & ~h & ~m, K.INK)
    s.put(R.dilate(h) & ~h & m & s.rect(0, 0, int(hx) - 1, 31), F[1])
    s.solid(h, F, tones=(2, 3, 4), cuts=(0.40, 0.80), outline=None)
    return m | h


def face(s, hx, hy, mood):
    x, y = int(round(hx)), int(round(hy))
    if mood == "open":
        s.put(s.px((x + 1, y + 1), (x + 2, y + 1), (x + 3, y)), F[0])
        s.put(s.px((x - 1, y), (x - 1, y + 1)), F[2])
    else:
        s.put(s.px((x + 1, y + 1), (x + 2, y), (x + 3, y + 1), (x + 2, y + 1)), K.INK)


def grub(xr=6.0, xf=21.8, arch=0.0, shell=(0, 0, 0.0), head=(0, 0), bend=1.0, back=0.0, sway=0.0, droop=0.0,
         lean=0.0, lag=0.0, eyes="open", length=7.0, pulse=None):
    s = K.Spr(CELL)
    hx, hy = xf + 2.4 + head[0], 24.9 + head[1]
    dx, dy, deg = shell
    T = Frame(11.8 + dx, 20.4 + dy, deg)
    stalk(s, (hx + 2.2, hy - 2), length - 2.4, bend * 0.9, back, False, eyes)
    body(s, xr, xf, arch, (hx, hy), pulse=pulse)
    face(s, hx, hy, eyes)
    m = shell_stone(s, T)
    sprout(s, T, sway, droop)
    moss_cap(s, T, m, lag)
    growth(s, T, lean)
    stalk(s, (hx - 1.4, hy - 2), length, bend, back, True, eyes)
    return s


LEFT = ((-16, 8), (-16, -20), (-0.4, -20), (0.4, -7), (-1.8, -4.4), (0.2, -2), (-1.4, 0.6), (-0.6, 8))
RIGHT = ((16, 8), (16, -20), (-0.4, -20), (0.4, -7), (-1.8, -4.4), (0.2, -2), (-1.4, 0.6), (-0.6, 8))


def half(s, T, side, with_growth=False, with_sprout=False, droop=0.0):
    """One half of the split shell in its own frame, pasted with a fresh outline."""
    q = K.Spr(CELL)
    m = shell_stone(q, T)
    moss_cap(q, T, m)
    clip = q.poly(T(*side)) & (m | R.shift(m, 0, -1))
    # broken inner face: a dark band along the crack
    inner = clip & ~q.poly([(x + (-1.1 if side is LEFT else 1.1), y) for x, y in T(*side)])
    q.put(inner, S[1])
    clip &= q.alpha
    q.rgba[~clip] = 0
    q.outline()
    if with_sprout:
        sprout(q, T, 0.4, droop)
    if with_growth:
        growth(q, T, -0.6)
    s.over(q)


def flop(s, xr, xf, h, lids=True):
    """The body gone limp: a flat puddle of grub with the stalks lying forward."""
    g = 30
    m = s.blob([(xr - 2.5, g), (xr - 1.5, g - h * 0.8), (xr + 5, g - h), (xf - 4, g - h), (xf + 1, g - h * 1.15),
                (xf + 4, g - h * 0.6), (xf + 4.4, g)]) & s.rect(1, 0, 30, g - 1)
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, F[2])
    s.put(m & ~R.shift(m, 0, 1), F[3])
    s.put(m & ~R.shift(m, 0, -1), F[1])
    s.put(m & ~R.shift(m, 0, 1) & s.rect(int(xf) - 1, 0, int(xf) + 2, 31), F[4])


def deaths():
    # 1: the blow - body crushed down, shell cracks and jumps
    a = K.Spr(CELL)
    T = Frame(12.6, 21.6, -7)
    stalk(a, (25.0, 23.0), 4.4, -1.0, 0.6, False, "shut")
    body(a, 6.6, 20.6, 0.0, (23.4, 25.6))
    face(a, 23.4, 25.6, "shut")
    m = shell_stone(a, T)
    sprout(a, T, -1.6)
    moss_cap(a, T, m, -0.6)
    growth(a, T, -1.0)
    crack = [T.one(*p) for p in LEFT[3:7]]
    c = a.line(*crack) & a.alpha
    a.put(c | (R.shift(c, 1, 0) & m), K.INK)
    stalk(a, (20.6, 23.0), 5.0, -2.6, 0.6, True, "shut")
    # 2: the shell bursts apart, the growth breaks off
    b = K.Spr(CELL)
    flop(b, 6, 23, 5.4)
    half(b, Frame(11.0, 21.6, -10), LEFT)
    half(b, Frame(16.6, 21.0, 11), RIGHT, with_sprout=True)
    crystal(b, (13.8, 11.4), (12.6, 4.0), 2.5, (3, 4, 5))
    crystal(b, (5.6, 12.0), (4.0, 8.0), 1.5, (1, 2, 3))
    crystal(b, (19.0, 10.6), (21.6, 7.0), 1.5, (2, 3, 4))
    # 3: the halves hit the floor and tip outwards
    d = K.Spr(CELL)
    flop(d, 7, 22.4, 3.4)
    half(d, Frame(11.6, 26.0, -9), LEFT)
    half(d, Frame(18.6, 25.8, 13), RIGHT, with_sprout=True, droop=1.6)
    crystal(d, (14.0, 29.6), (15.4, 21.4), 2.5, (3, 4, 5))
    crystal(d, (25.4, 28.6), (28.6, 26.8), 1.5, (2, 3, 4))
    # 4: settled
    e = K.Spr(CELL)
    half(e, Frame(11.6, 27.4, -10), LEFT)
    half(e, Frame(19.0, 27.4, 15), RIGHT, with_sprout=False)
    lying = ("..aaooy...", ".aaoooyyw.", "aaooooyyyw", "raaooooyyy")
    key = {"r": E[1], "a": E[2], "o": E[3], "y": E[4], "w": E[5]}
    m = e.px(*[(11 + i, 26 + j) for j, row in enumerate(lying) for i, ch in enumerate(row) if ch != "."])
    e.put(R.dilate(m) & ~m, K.INK)
    e.stamp(lying, 11, 26, key)
    crystal(e, (24.6, 28.8), (28.8, 28.6), 1.4, (1, 2, 3))
    for f in (a, b, d, e):
        f.rgba[31:] = 0
        f.rgba[30][~(f.rgba[29, :, 3] > 0)] = 0
        f.rgba[30][f.rgba[29, :, 3] > 0] = K.INK
    return [a, b, d, e]


def frames():
    idle = [grub(),
            grub(shell=(0, 0.4, 0), bend=1.0, back=0.2, sway=0.4, pulse=1),
            grub(shell=(0, 1, 0), head=(0, 0.6), bend=1.0, back=0.6, sway=0.6, droop=0.4, pulse=2),
            grub(shell=(0, 0.6, 0), head=(0, 0.4), bend=0.5, back=0.4, sway=0.2, pulse=3)]
    # 0-2: head end grips, tail is hauled in and the back humps; 3-5: tail grips, head shoots out
    walk = [grub(5.4, 22.2, 0.0, (0, 1, 2), (0, 0.6), 0.3, 0.2, -0.6, 0.6, -0.4, -0.4, pulse=0),
            grub(7.4, 22.0, 1.8, (0, -1, 7), (0, 0.2), 0.0, 0.9, 0.8, 0, 0.6, 0.4, pulse=1),
            grub(9.6, 20.8, 3.6, (0.6, -3, 3), (0, 0), -1.4, 0.8, 1.2, 0.6, 0.8, 0.6, pulse=2),
            grub(9.0, 21.4, 3.0, (0.6, -2.4, -5), (0.4, -1.4), -1.6, -0.4, 0.0, 0, -0.4, 0, pulse=3),
            grub(7.2, 22.2, 1.4, (0, -0.6, -6), (0.4, -1.0), 0.2, -0.8, -1.2, 0, -0.8, -0.6, pulse=4),
            grub(5.8, 22.2, 0.2, (0, 0.8, -1), (0, 0.4), 0.3, -0.4, -1.4, 0.4, -0.8, -0.6)]
    hurt = [grub(8.4, 20.2, 1.0, (1.2, -1, -8), (-0.6, 0.4), -1.4, 0.6, -2.0, 0, -1.2, -0.8, "shut", 5.6)]
    return [("idle", idle), ("walk", walk), ("hurt", hurt), ("death", deaths())]
