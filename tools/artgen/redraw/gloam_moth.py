"""Gloam Moth (40x40): a fuzzy cave moth that is mostly one big glowing eye between eyespot wings.

The near wings spread to the left, the far ones peek out dark on the right, so every phase of the
beat has its own outline (V, spread, A). Wings are hand-placed membranes per phase: on the way
down the tips bend up, on the way up they droop. The body moves against the beat.

How it moves: it weighs nothing and is all eye. Everything about it follows that eye: it looks first, the
wings go after it, and fur and feelers come last. It dives with the whole of itself and is dizzy afterwards.

Poses are written in the pixels of a 32x32 cell (hurtbox's foot at 18, 24); the sheet's has 4 px more all round.
"""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.foe_kit import mirrored, mix, streaks

SPR = canvas(40, 40, 4, 4)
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
FOLDED = (((0, 0), (-4.0, -2.0), (-9.0, -1.0), (-14.0, 2.0), (-12.0, 4.5), (-7.0, 4.0), (-1.0, 3.0)),
          ((0, 1), (-4.0, 4.0), (-8.0, 6.0), (-6.0, 8.0), (-2.5, 7.5), (0.5, 5.0)), (-8.6, 1.2))
LIMP = (((0, 0), (-4.5, -1.5), (-7.0, 2.0), (-8.0, 7.0), (-5.5, 9.5), (-3.0, 7.0), (0.0, 3.5)),
        ((0, 1), (-2.5, 5.0), (-3.0, 9.0), (-0.5, 10.0), (1.5, 7.0), (1.5, 3.0)), (-5.0, 3.6))

EYE = ("..CCC..", ".CCCCC.", "CCwwkkC", "CwwwkkC", "CCwwkkC", ".CCCCC.", "..CCC..")
EYE_HOT = ("k.....", "kkko..", "oykkko", "yywkwy", "oyykyo", ".oooo.")
EYE_WIDE = ("..yyy..", ".yyyyy.", "yywwkyy", "ywwwkyy", "yywwkyy", ".oyyyo.", "..ooo..")
EYE_SHUT = ("k....k", ".kk.k.", "...k..", ".kk.k.", "k....k")
# looking back over a wing; half shut, and rolling after a dive that ended too soon
EYE_BACK = ("..CCC..", ".CCCCC.", "CkkwwCC", "CkkwwwC", "CkkwwCC", ".CCCCC.", "..CCC..")
EYE_HALF = (".......", ".33333.", "3333333", "CwwwkkC", "CCwwkkC", ".CCCCC.", "..CCC..")
EYE_LID = (".......", ".33333.", "3333333", "3333333", "kkkkkkk", ".22222.", ".......")
EYE_START = ("..CCC..", ".CwwwC.", "CwwwwwC", "CwwkkwC", "CwwkkwC", ".CwwwC.", "..CCC..")
EYE_TURN = ("..yyy..", ".CCCyy.", "CCwwkkC", "CwwwkkC", "CCwwkkC", ".CCCCC.", "..CCC..")
EYE_HOTTEST = ("..yyy..", ".ywwwy.", "ywwwwwy", "ywwkkwy", "ywwwwwy", ".ywwwy.", "..yyy..")
DIZZY = ("..CCC..", ".CkkkC.", "CkCCCkC", "CkCkCkC", "CCCkCkC", ".CkkCC.", "..CCC..")
EYE_KEY = {"2": FUR[2], "3": FUR[3], "C": C, "w": W, "k": K.INK, "o": E[3], "y": E[4]}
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
    m = R.empty(s.w, s.h)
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


def moth(pose, body, root=(-2.6, -1.0), deg=0.0, art=EYE, key=EYE_KEY, ants=0.0, curl=0.0, wdeg=0.0, far=None, lag=0.0,
         at=(1.6, -1.0), stretch=1.0, over=False):
    """`far`: another shape for the far wings. `lag`: how far the tips of the feelers trail. `over`: the near wing
    lies in front of the eye (it is last either way)."""
    s = SPR()
    p = At(*body, deg)
    rx, ry = p.one(*root)
    fx, fy = p.one(2.6, root[1] - 1.0)
    antenna(s, p((3.0, -4.6), (5.6, -8.0 + ants * 0.5), (9.0 - lag, -9.0 + ants)), False)
    wings(s, At(fx, fy, -wdeg, -0.62, 0.92), far or pose, False)
    fur(s, p, curl, stretch)
    antenna(s, p((0.6, -4.8), (2.0 - lag * 0.3, -9.0 + ants * 0.5), (5.0 - lag, -11.0 + ants)), True)
    eye(s, p, art, key, at)
    wings(s, At(rx, ry, wdeg), pose, True)
    return s


def front(pose, body, art=EYE, ants=0.0):
    """Face on, for the middle of a turn: both pairs of wings edge on, the eye right before one."""
    s = SPR()
    p = At(*body)
    for side in (-1, 1):
        wings(s, At(*p.one(2.0 * side, -2.0), 0, 0.5 * -side, 0.95), pose, side < 0)
    antenna(s, p((-1.4, -4.8), (-3.0, -8.4 + ants * 0.5), (-5.0, -10.0 + ants)), True)
    antenna(s, p((1.4, -4.8), (3.0, -8.4 + ants * 0.5), (5.0, -10.0 + ants)), True)
    fur(s, At(*body, 0, 0.9), 0.0)
    eye(s, p, art, at=(0.0, -1.0))
    return s


def dart(body, deg, flutter=0.0, stretch=1.0, trail=0, art=EYE_HOT):
    """The dive: a narrow arrow. Local x runs along the flight. `trail`: how much of a smear it draws."""
    s = SPR()
    p = At(*body, deg)
    w = lambda q: tuple((x * stretch if x < -2 else x, y + (flutter if x < -10 else 0)) for x, y in q)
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
    antenna(s, p((4.0, -4.0), (0.0, -7.6), (-6.0, -8.6 - flutter * 0.5)), True)
    x, y = p.one(3.4, -0.4)
    eye(s, At(x, y), art, HOT_KEY, (0, 0))
    membrane(s, At(*p.one(-2.6, 0.8), deg), w(fore), True, (spot[0] * stretch, spot[1]))
    if trail:
        lines = ((-9, -6, 9, T[3]), (-15, 3, 8, T[2]), (-8, 6, 7, FUR[2]), (1, -7, 10, E[2]))
        runs = [(*p.one(x0, y0), *p.one(x0 - n * trail, y0), c) for x0, y0, n, c in lines]
        streaks(s, *runs)
    return s


def dust(s, *at):
    """Scales off its wings: two pixels each, pale, falling."""
    for x, y, c in at:
        s.put(s.px((x, y), (x + 1, y)) & ~s.alpha, T[c])


def beats(n, height, art=EYE, key=EYE_KEY, x=18.6, ants=(0.6, 1.0, 1.2, 0.6, 0.0, -0.6, -0.6, 0.0), deg=0.0, curl=0.0):
    """`n` of the eight steps of a beat: quick down, slower up, the body carried against it, the feelers a step late."""
    shapes = (UP, mix(UP, FALL, 0.5), FALL, mix(FALL, DOWN, 0.6), DOWN, mix(DOWN, RISE, 0.5), RISE, mix(RISE, UP, 0.55))
    lift = (1.0, 0.9, 0.2, -1.0, -1.8, -1.4, -0.6, 0.4)
    swing = (0.0, 0.4, 0.8, 0.6, 0.0, -0.6, -0.8, -0.4)
    return [moth(shapes[i % 8], (x, height + lift[i % 8]), art=art, key=key, ants=ants[i % 8], deg=deg,
                 curl=curl + swing[i % 8], lag=swing[(i - 2) % 8]) for i in n]


def heap(s, x, y, wing=None, dim=False):
    p = At(x, y, -96)
    fur(s, p, 0.0, heap=True)
    eye(s, p, EYE_SHUT, at=(1.0, 0.0))
    if wing:
        membrane(s, At(*wing), FALL[0], True, None if dim else FALL[2])
    return s


def deaths():
    """The eye goes out first. The body drops like a stone, and the wings, which never weighed anything, come
    sailing down after it and lie over it."""
    a = moth(RISE, (17.4, 15.0), deg=-24, art=EYE_START, ants=2.0, curl=-2.0, wdeg=16)
    b = moth(mix(RISE, DOWN, 0.5), (18.0, 14.4), deg=-50, art=EYE_LID, ants=2.4, curl=-2.6, wdeg=30)
    c = SPR()                                       # over it goes, and a wing stays behind
    wings(c, At(22, 15, -120, 0.5, 0.7), LIMP, False)
    fur(c, At(19.0, 16.6, 150), 1.0)
    eye(c, At(19.0, 16.6, 150), EYE_SHUT)
    membrane(c, At(13.0, 9.0, 24, 0.85, 0.85), FALL[0], True, FALL[2])
    d = heap(SPR(), 17.6, 18.0)
    membrane(d, At(24.0, 6.4, 100, 0.55, 0.55), UP[0], False)
    membrane(d, At(14.0, 6.0, -14, 0.8, 0.75), FALL[0], True, FALL[2])
    dust(d, (22, 11, 4), (9, 12, 3))
    e = heap(SPR(), 17.6, 18.8)                     # (it bounces, a little)
    membrane(e, At(27.0, 9.4, 80, 0.55, 0.55), UP[0], False)
    membrane(e, At(18.0, 8.0, 16, 0.8, 0.7), FALL[0], True, FALL[2])
    dust(e, (23, 15, 4), (10, 15, 3))
    f = heap(SPR(), 17.6, 18.4)
    membrane(f, At(25.4, 14.0, 110, 0.55, 0.5), UP[0], False)
    membrane(f, At(15.6, 13.0, -10, 0.8, 0.7), FALL[0], True, FALL[2])
    dust(f, (22, 12, 3))
    g = heap(SPR(), 17.6, 18.4, (17.0, 20.0, 4, 0.85, 0.65))
    membrane(g, At(21.0, 21.4, -150, 0.6, 0.4), UP[0], False)
    h = heap(SPR(), 17.6, 18.6, (16.6, 22.0, 0, 0.9, 0.6), dim=True)
    membrane(h, At(20.6, 21.8, -160, 0.6, 0.35), UP[0], False)
    out = [a, b, c, d, e, f, g, h]
    for x in out[3:]:                               # it lies on the floor, not in it
        low = 24 + 4
        x.rgba[low:] = 0
        x.rgba[low][x.rgba[low - 1, :, 3] > 0] = K.INK
    return out


def frames():
    hover = beats(range(8), 16.4)
    # It wipes its eye: the near wing comes round before its face, draws down over it twice, and it shakes the dust off.
    face = ((0, 0), (1.5, -5.0), (4.5, -8.0), (9.5, -8.5), (10.5, -4.0), (8.5, 0.0), (3.0, 2.5))
    wipe = ((0, 0), (2.5, -3.0), (6.0, -4.0), (10.5, -1.5), (10.5, 3.0), (7.5, 5.5), (2.0, 3.5))
    low = ((0, 0), (1.5, 1.0), (4.5, 3.0), (8.0, 7.5), (6.0, 11.0), (2.5, 10.0), (-1.5, 4.0))
    hind = DOWN[1]
    beat = (UP, FALL, DOWN, RISE)
    strokes = [(mix(RISE[0], face, 0.5), EYE_HALF, 0.0), (face, EYE_LID, 1.0), (wipe, EYE_LID, 2.0), (low, EYE_LID, 2.4),
               (mix(low, face, 0.6), EYE_HALF, 1.6), (wipe, EYE_LID, 1.8), (low, EYE_LID, 2.4)]
    hover_look = [moth((f, hind, (4.2, -2.0) if f is not low else (3.4, 5.2)), (18.0, 16.6 + 0.7 * (i % 2) + d * 0.4), deg=-6,
                       art=e, ants=d, far=beat[i % 4], curl=-0.6) for i, (f, e, d) in enumerate(strokes)]
    hover_look += [moth(FALL, (18.0, 17.4), deg=4, art=EYE, ants=-1.0), moth(DOWN, (19.0, 15.2), deg=-4, art=EYE, ants=1.6),
                   moth(RISE, (18.6, 15.6), art=EYE, ants=0.4)]
    for i, d in ((7, ((8, 24, 4), (14, 27, 3))), (8, ((6, 27, 3), (15, 29, 4), (25, 27, 3))), (9, ((7, 30, 3),))):
        dust(hover_look[i], *d)
    # The eye is round first, the rest is pulled after it.
    turn = [mirrored(moth(mix(UP, FALL, 0.5), (20.0, 16.6), art=EYE_BACK, ants=0.8), 22),
            mirrored(front(FALL, (18.0, 16.2), EYE_BACK, 1.0), 22),
            front(mix(FALL, DOWN, 0.5), (18.0, 15.4), EYE, 1.4),
            moth(DOWN, (17.8, 14.8), deg=-8, ants=1.4, curl=1.4, lag=2.0)]
    notice = [moth(DOWN, (18.6, 16.0), art=EYE_LID, ants=1.6),
              moth(UP, (18.2, 13.0), deg=-6, art=EYE_START, ants=-2.6, curl=0.6, lag=0.6),
              moth(mix(UP, FALL, 0.4), (18.2, 13.4), deg=-6, art=EYE_START, ants=-2.0, lag=1.0),
              moth(FALL, (18.6, 15.4), deg=6, ants=-0.4)]
    # It rears: back, up, wings closing over its head, its tail drawn under it, and the eye catches fire.
    HIGH = (((0, 0), (0.5, -6.0), (-2.0, -12.0), (-7.0, -15.5), (-10.0, -12.0), (-9.5, -6.0), (-5.0, 0.0)),
            ((0, 0), (-5.0, -3.5), (-10.0, -5.0), (-11.0, -1.0), (-7.5, 2.5), (-1.0, 3.5)), (-6.0, -9.6))
    windup = [moth(mix(FALL, DOWN, 0.5), (18.6, 15.6), deg=4, ants=1.0, lag=-1.0),
              moth(RISE, (18.0, 16.6), deg=-8, art=EYE_TURN, ants=0.6, curl=-1.0),
              moth(mix(UP, HIGH, 0.4), (17.6, 17.8), deg=-18, art=EYE_WIDE, key=HOT_KEY, ants=0.4, curl=-2.4),
              moth(HIGH, (17.2, 18.6), deg=-28, art=EYE_WIDE, key=HOT_KEY, ants=1.6, curl=-3.6, lag=1.6),
              moth(HIGH, (17.0, 18.8), deg=-32, art=EYE_WIDE, key=HOT_KEY, ants=2.0, curl=-4.0, wdeg=4, lag=2.2),
              moth(HIGH, (16.8, 19.0), deg=-34, art=EYE_HOTTEST, key=HOT_KEY, ants=2.4, curl=-4.2, wdeg=8, lag=2.6)]
    dive = [dart((21.0, 17.4), 34, 0.0, 1.25, 1.0), dart((20.6, 18.4), 34, -1.2, 1.0, 0.7), dart((20.6, 18.4), 34, 0.0, 1.05, 0.5),
            dart((20.6, 18.4), 34, 1.2, 1.0, 0.7)]
    steep = [dart((19.0, 18.0), 62, 0.0, 1.25, 1.0), dart((18.8, 18.8), 62, -1.2, 1.0, 0.7), dart((18.8, 18.8), 62, 0.0, 1.05, 0.5),
             dart((18.8, 18.8), 62, 1.2, 1.0, 0.7)]
    flat = [dart((21.0, 16.0), 8, 0.0, 1.25, 1.0), dart((20.6, 16.4), 8, -1.2, 1.0, 0.7), dart((20.6, 16.4), 8, 0.0, 1.05, 0.5),
            dart((20.6, 16.4), 8, 1.2, 1.0, 0.7)]
    # It brakes with everything it has, sees stars, and hauls itself up again beat by beat.
    BRAKE = (((0, 0), (1.0, -6.0), (-1.0, -11.5), (-5.0, -14.0), (-10.0, -10.0), (-10.0, -4.0), (-4.0, 2.0)),
             ((0, 1), (-6.0, 1.0), (-10.0, 3.0), (-9.0, 7.0), (-5.0, 8.0), (0.0, 5.0)), (-5.6, -7.4))
    recover = [moth(BRAKE, (18.6, 16.4), deg=-26, art=EYE_LID, ants=-3.0, curl=3.0, lag=-3.0),
               moth(mix(BRAKE, DOWN, 0.6), (18.4, 17.0), deg=-12, art=DIZZY, ants=2.0, curl=1.0),
               moth(LIMP, (18.4, 18.0), deg=8, art=DIZZY, ants=3.0, curl=-0.6),
               moth(mix(LIMP, RISE, 0.5), (18.6, 18.4), deg=12, art=DIZZY, ants=2.6, curl=-1.0),
               moth(RISE, (18.8, 17.6), deg=8, art=EYE_HALF, ants=1.6),
               moth(UP, (18.8, 17.4), deg=2, art=EYE_HALF, ants=1.0),
               moth(FALL, (18.6, 16.6), deg=-4, art=EYE_LID, ants=1.4),
               moth(DOWN, (18.6, 15.0), deg=-4, art=EYE_HALF, ants=1.8),
               moth(RISE, (18.6, 16.0), art=EYE, ants=-0.4)]
    hurt = [moth(mix(BRAKE, UP, 0.3), (16.0, 15.0), deg=-34, art=EYE_LID, ants=3.0, curl=3.6, lag=-3.4, wdeg=-10),
            moth(DOWN, (17.0, 15.0), deg=-20, art=EYE_LID, ants=1.6, curl=-2.0, wdeg=-14),
            moth(RISE, (18.0, 16.0), deg=-8, art=EYE_HALF, ants=0.6)]
    hurt_back = [moth(mix(DOWN, FOLDED, 0.4), (21.0, 15.4), deg=30, art=EYE_LID, ants=-2.0, curl=-3.0, lag=3.4, wdeg=16),
                 moth(mix(FALL, UP, 0.3), (20.0, 15.6), deg=18, art=EYE_LID, ants=0.0, curl=-1.6, lag=2.0),
                 moth(RISE, (19.0, 16.0), deg=6, art=EYE_HALF, ants=0.6)]
    return {"hover": hover, "hover_look": hover_look, "turn": turn, "notice": notice, "windup": windup, "dive": dive,
            "dive_steep": steep, "dive_flat": flat, "recover": recover, "hurt": hurt, "hurt_back": hurt_back,
            "death": deaths()}


ENEMIES = {"gloam_moth": frames}
