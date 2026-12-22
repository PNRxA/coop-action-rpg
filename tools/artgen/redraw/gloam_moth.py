"""Gloam Moth (32x32): a fuzzy cave moth that is mostly one big glowing eye between eyespot wings.

The near wings spread to the left, the far ones peek out dark on the right, so every phase of the
beat has its own outline (V, spread, A). Wings are hand-placed membranes per phase: on the way
down the tips bend up, on the way up they droop. The body moves against the beat.
"""
from __future__ import annotations

import artkit as K
import raster as R

CELL = 32
T = K.TEAL
FUR = K.ramp("1e1238", "38264f", "5a4272", "836a98", "b59fbe", "e4d4de")
C = K.hx("8cf4e4")      # the cold glow: bright enough for enemies.glow_overlay
W = T[5]
E = K.EMBER[:5] + [K.hx("fff09e")]

# (fore wing, hind wing, eyespot) relative to the wing root; the first four fore points are the
# leading edge from the root to the tip
UP = (((0, 0), (-2.5, -5.5), (-6.5, -10.5), (-12.0, -12.0), (-13.5, -8.5), (-11.0, -3.5), (-5.5, 0.5)),
      ((0, 0), (-6.0, -1.5), (-11.0, -1.0), (-11.0, 2.8), (-7.0, 5.0), (-1.0, 4.0)), (-8.8, -6.8))
FALL = (((0, 0), (-5.0, -4.5), (-9.5, -5.5), (-14.0, -8.5), (-14.0, -3.0), (-10.5, 1.0), (-4.0, 2.0)),
        ((0, 1), (-6.0, 1.5), (-10.5, 2.5), (-9.5, 6.5), (-5.5, 7.5), (0.0, 5.0)), (-9.4, -2.4))
DOWN = (((0, 0), (-5.0, -2.0), (-10.5, 1.0), (-13.5, 7.0), (-10.5, 10.5), (-6.0, 8.5), (-1.0, 4.0)),
        ((0, 2), (-4.0, 6.0), (-7.0, 10.0), (-4.5, 12.5), (-0.5, 10.0), (1.0, 5.0)), (-8.4, 4.4))
RISE = (((0, 0), (-3.5, -5.0), (-8.5, -6.0), (-13.5, -1.5), (-13.0, 2.0), (-8.5, 1.5), (-3.0, 2.5)),
        ((0, 1), (-5.0, 3.0), (-8.5, 6.0), (-7.0, 9.5), (-3.0, 9.0), (0.5, 5.0)), (-8.4, -1.8))
FOLD = (((1.5, -1.0), (-3.0, -3.8), (-9.0, -4.4), (-16.0, -2.0), (-14.0, 0.4), (-8.0, 1.8), (-1.0, 2.0)), (-8.4, -1.2))
LIMP = (((0, 0), (-4.5, -1.5), (-7.0, 2.0), (-8.0, 7.0), (-5.5, 9.5), (-3.0, 7.0), (0.0, 3.5)),
        ((0, 1), (-2.5, 5.0), (-3.0, 9.0), (-0.5, 10.0), (1.5, 7.0), (1.5, 3.0)), (-5.0, 3.6))

EYE = ("..CCC..", ".CCCCC.", "CCwwkkC", "CwwwkkC", "CCwwkkC", ".CCCCC.", "..CCC..")
EYE_HOT = ("k.....", "kkko..", "oykkko", "yywkwy", "oyykyo", ".oooo.")
EYE_WIDE = ("..yyy..", ".yyyyy.", "yywwkyy", "ywwwkyy", "yywwkyy", ".oyyyo.", "..ooo..")
EYE_SHUT = ("k....k", ".kk.k.", "...k..", ".kk.k.", "k....k")
EYE_KEY = {"C": C, "w": W, "k": K.INK, "o": E[3], "y": E[4]}
HOT_KEY = dict(EYE_KEY, w=E[5])


class At:
    """A local frame: origin, tilt (clockwise degrees), scale."""

    def __init__(self, x, y, deg=0.0, sx=1.0, sy=1.0):
        self.o, self.deg, self.sx, self.sy = (x, y), deg, sx, sy

    def __call__(self, *pts):
        return K.xform(pts, self.o, self.deg, self.sx, self.sy)

    def one(self, x, y):
        return self((x, y))[0]


def ring(s, m, col=K.INK):
    s.put(R.dilate(m) & ~m, col)


def membrane(s, p, pts, near, spot=None):
    m = s.blob(p(*pts))
    ring(s, m)
    base, edge, lead = (T[3], T[2], T[4]) if near else (T[2], T[1], T[2])
    cx = sum(x for x, _ in pts) / len(pts) * 0.72
    cy = sum(y for _, y in pts) / len(pts) * 0.72
    s.put(m, edge)
    s.put(m & s.blob(p(*[(cx + (x - cx) * 0.80, cy + (y - cy) * 0.80) for x, y in pts])), base)
    s.put(m & s.limb(p(*pts[:4]), 1.2, 0.8), lead)
    if spot:
        x, y = p.one(*spot)
        x, y = int(round(x)), int(round(y))
        if near:
            s.put(s.rect(x - 2, y - 1, x + 1, y) | s.rect(x - 1, y - 2, x, y + 1), T[0])
            s.put(s.rect(x - 1, y - 1, x, y), C)
        else:
            s.put(s.rect(x - 1, y - 1, x, y) & m, T[3])


def wings(s, p, pose, near):
    fore, hind, spot = pose
    membrane(s, p, hind, near)
    membrane(s, p, fore, near, spot)


def antenna(s, pts, near):
    m = R.empty(CELL, CELL)
    c = K.spline(pts, closed=False, steps=4)
    for a, b in zip(c, c[1:]):
        m |= s.line(a, b)
    s.put(R.dilate(m) & ~m & ~s.alpha, K.INK)
    s.put(m, FUR[4 if near else 3])


def fur(s, p, curl=0.0, stretch=1.0, heap=False):
    """Abdomen, then the fuzzy ball of head and chest with its pale ruff."""
    a = s.blob(p((-4.0, 1.0), (-5.0 - curl * 0.4, 5.5), (-4.6 - curl, 9.4 * stretch), (-2.6 - curl, 11.0 * stretch),
                 (-0.2 - curl * 0.6, 9.0), (2.6, 5.0), (3, 1)))
    ring(s, a)
    s.put(a, FUR[2])
    s.put(a & s.poly(p((-9, 6.4), (6, 5.4), (6, 7.4), (-9, 8.4))), FUR[1])
    b = s.poly(p((-5.6, 0.6), (-6.6, -1.4), (-5.2, -2.2), (-5.0, -4.8), (-3.0, -4.8), (-1.4, -6.6), (0.6, -5.6),
                 (3.0, -6.2), (4.2, -4.4), (6.0, -3.0), (6.2, 0.6), (5.6, 3.2), (4.4, 3.8), (3.6, 6.0), (1.6, 5.0),
                 (-0.4, 6.8), (-1.8, 5.0), (-4.0, 5.8), (-4.4, 3.4), (-6.4, 3.0)))
    ring(s, b)
    s.put(b, FUR[3])
    if heap:        # lying on its side: lit from above again
        s.put(b & ~R.shift(b, 0, 3), FUR[4])
        s.put(b & ~R.shift(b, 0, -3), FUR[2])
        return b
    s.put(b & s.poly(p((-8, -3), (-3.4, -3.0), (-3.6, 1.6), (-1, 3.0), (6, 2.6), (7, 9), (-8, 9))), FUR[2])
    s.put(b & s.poly(p((-3.0, 3.2), (6.4, 1.4), (6.4, 9), (-3.0, 9))), FUR[4])
    s.put(b & s.poly(p((-0.6, -8), (5, -8), (5, -4.0), (0.4, -4.2))), FUR[4])
    return b


def eye(s, p, art, key=EYE_KEY, at=(1.6, -1.0)):
    x, y = p.one(*at)
    w, h = len(art[0]), len(art)
    x, y = int(round(x - w / 2)), int(round(y - h / 2))
    if art is not EYE_SHUT:
        m = s.px(*[(x + i, y + j) for j in range(h) for i in range(w) if art[j][i] != "."])
        s.put(R.dilate(m) & ~m & s.alpha, FUR[0])
    s.stamp(art, x, y, key)


def moth(pose, body, root=(-2.6, -1.0), deg=0.0, art=EYE, key=EYE_KEY, ants=0.0, curl=0.0, wdeg=0.0):
    s = K.Spr(CELL)
    p = At(*body, deg)
    rx, ry = p.one(*root)
    fx, fy = p.one(2.6, root[1] - 1.0)
    antenna(s, p((3.0, -4.6), (5.6, -8.0 + ants * 0.5), (9.0, -9.0 + ants)), False)
    wings(s, At(fx, fy, -wdeg, -0.62, 0.92), pose, False)
    fur(s, p, curl)
    antenna(s, p((0.6, -4.8), (2.0, -9.0 + ants * 0.5), (5.0, -11.0 + ants)), True)
    eye(s, p, art, key)
    wings(s, At(rx, ry, wdeg), pose, True)
    return s


def dart(body, deg, flutter=0.0, stretch=1.0):
    """The dive: a narrow arrow. Local x runs along the flight."""
    s = K.Spr(CELL)
    p = At(*body, deg)
    w = lambda q: tuple((x, y + (flutter if x < -10 else 0)) for x, y in q)
    fore, spot = FOLD
    membrane(s, At(*p.one(1.0, -2.6), deg + 20, 0.92, 0.9), w(fore), False)
    a = s.blob(p((0, -3.2), (-6, -2.6), (-10.0 * stretch, 0.4), (-6, 3.2), (0, 3.8)))
    ring(s, a)
    s.put(a, FUR[2])
    b = s.poly(p((-4.2, -3.6), (-2.0, -4.4), (0.4, -5.8), (2.4, -4.8), (5.6, -4.4), (7.6, -1.4), (7.8, 1.6), (6.0, 4.2),
                 (3.4, 4.8), (1.4, 6.2), (-0.4, 4.8), (-3.2, 5.2), (-3.4, 2.0), (-5.4, 0.8)))
    ring(s, b)
    s.put(b, FUR[3])
    s.put(b & s.poly(p((-8, 1.4), (1.0, 3.0), (9, 2.4), (9, 9), (-8, 9))), FUR[4])
    antenna(s, p((4.0, -4.0), (0.0, -7.6), (-6.0, -8.6)), True)
    x, y = p.one(3.4, -0.4)
    eye(s, At(x, y), EYE_HOT, HOT_KEY, (0, 0))
    membrane(s, At(*p.one(-2.6, 0.8), deg), w(fore), True, spot)
    return s


def deaths():
    # hit: thrown back, wings slammed forward
    a = moth(RISE, (18.0, 16.0), deg=-24, art=EYE_SHUT, ants=2.0, curl=-2.0, wdeg=16)
    # it tumbles head over heels: the near wing tears off
    b = K.Spr(CELL)
    p = At(19.4, 17.0, 150)
    wings(b, At(22, 17, -120, 0.5, 0.7), LIMP, False)
    fur(b, p, 1.0)
    eye(b, p, EYE_SHUT)
    membrane(b, At(14.0, 14.0, 24, 0.85, 0.85), FALL[0], True, FALL[2])
    # it drops on its side, the wings sail down after it
    d = K.Spr(CELL)
    p = At(17.4, 22.6, -96)
    fur(d, p, 0.0, heap=True)
    eye(d, p, EYE_SHUT, at=(1.0, 0.0))
    membrane(d, At(22.6, 15.0, 100, 0.55, 0.55), UP[0], False)
    membrane(d, At(13.6, 15.6, -4, 0.75, 0.75), FALL[0], True, FALL[2])
    # a fuzzy heap under its own wing
    e = K.Spr(CELL)
    p = At(17.4, 23.4, -96)
    fur(e, p, 0.0, heap=True)
    eye(e, p, EYE_SHUT, at=(1.0, 0.0))
    membrane(e, At(16.4, 27.4, 0, 0.85, 0.65), FALL[0], True, FALL[2])
    return [a, b, d, e]


def frames():
    hover = [moth(UP, (18.6, 17.4), ants=0.6),
             moth(FALL, (18.6, 16.6), ants=1.0),
             moth(DOWN, (18.6, 14.8), ants=0.0),
             moth(RISE, (18.6, 16.0), ants=-0.4)]
    dive = [moth(UP, (17.4, 17.6), deg=-14, art=EYE_WIDE, key=HOT_KEY, ants=1.4, curl=-1.6, wdeg=8),
            dart((21.0, 16.4), 12),
            dart((21.0, 19.4), 34, -1.0),
            dart((21.0, 19.4), 34, 1.0, 1.1)]
    hurt = [moth(DOWN, (17.6, 15.0), deg=-20, art=EYE_SHUT, ants=1.6, curl=-2.0, wdeg=-14)]
    return {"hover": hover, "dive": dive, "hurt": hurt, "death": deaths()}


ENEMIES = {"gloam_moth": frames}
