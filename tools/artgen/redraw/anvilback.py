"""Anvilback (48x48): a squat, bull-necked beast with an anvil grown out of its back, carrying a riveted
furnace door on its tusks.

A pose is a hip, a shoulder, a head and a slab, each a point with an own angle, and four foot targets. The
body lives in the frame of the hip-shoulder line, so it can rear, stretch and buckle; the anvil rides on that
frame, the slab hangs on the tusks and follows a beat late. The rear is bare, light flesh: hit it there.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw import cinder_kit as C
from redraw.stonehorn import T, add, step

CELL = 48
G = K.ramp("24142c", "432139", "693040", "99504a", "c17b5c", "d6a27c")      # raw red-brown hide
I, A, B = C.IRON, C.BRASS, K.BONE
E = K.EMBER[:5] + [K.hx("fff09e")]     # lightest tone kept yellow enough for the emissive overlay


def leg(s, top, foot, near, hind, toe=0.0):
    """A short trunk of a leg with a broad three-clawed foot; `foot` is the bottom centre."""
    ank = T(foot, toe, (-0.4, -3.0))[0]
    mid = ((top[0] + ank[0]) / 2 + (-0.8 if hind else 0.8), (top[1] + ank[1]) / 2)
    m = s.limb([top, mid, ank], 4.0 if near else 3.6, 2.9 if near else 2.7)
    pad = s.poly(T(foot, toe, (-3.6, 0), (-3.5, -2.4), (-2.4, -4), (2.2, -4), (3.9, -2.2), (4.2, 0)))
    m |= pad
    add(s, m, G[0])
    base = (3 if hind else 2) if near else 1
    s.put(m, G[base])
    if near:
        s.put(m & ~R.shift(m, 2, 0), G[base - 1])
        claws = s.poly(T(foot, toe, (-0.6, 0.2), (-0.4, -1.9), (5.2, -1.9), (5.4, 0.2))) & pad
        s.put(claws, B[2])
        if toe >= 0:
            s.put(s.line(*T(foot, toe, (1.6, -2.2), (1.6, 0))) & claws, G[0])


def trim(m):
    """Takes off the one-pixel nubs a rotated corner leaves behind."""
    n = sum(R.shift(m, x, y).astype(int) for x, y in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    return m & (n > 1)


def anvil(s, at, deg):
    """Flat face, waist, spread foot and a short horn that points back. `at` is the middle of the foot."""
    p = lambda *q: T(at, deg, *q)
    m = trim(s.poly(p((7.4, -9.0), (-5.0, -9.0), (-5.0, -8.0), (-8.0, -7.6), (-11.4, -6.0), (-8.0, -4.4), (-4.0, -4.0), (-2.6, -3.0), (-3.2, -1.4),
                      (-6.4, -0.6), (-6.8, 2.0), (7.4, 2.0), (7.0, -0.6), (4.4, -1.4), (3.4, -3.0), (7.4, -4.6))))
    add(s, m)
    s.put(m, I[2])
    s.put(m & s.poly(p((-20, -20), (12, -20), (12, -7.0), (-5.0, -7.0), (-9, -6.0), (-20, -5.4))), I[4])
    s.put(m & s.poly(p((-4, -4.2), (9, -4.2), (6, -1.0), (-4, -1.0))), I[1])
    s.put(m & s.poly(p((-9, -1.0), (9, -1.0), (9, 0.4), (-9, 0.4))), I[3])
    s.put(m & s.line(*p((-5.0, -6.6), (-5.0, -4.4))), I[1])
    return m


DOOR = ((-4.5, -15), (0.5, -15), (0.5, -14), (3.5, -14), (3.5, -12), (5.5, -12), (5.5, 14), (0.5, 14), (0.5, 15), (-4.5, 15))


def slab(s, at, deg):
    """The furnace door, upright, three quarters: dark near edge, riveted iron face, worn brass rim."""
    p = lambda *q: T(at, deg, *q)
    m = s.poly(p(*DOOR)) if not deg else trim(s.poly(p((-4.5, -15), (3.6, -13.8), (5.5, -11.8), (5.5, 13.8), (-4.5, 15))))
    add(s, m)
    s.put(m, I[3])
    s.put(m & s.poly(p((-9, 2.0), (9, -3.0), (9, 20), (-9, 20))), I[2])
    rim = m & ~R.erode(m)
    s.put(rim, A[3])
    s.put(rim & s.poly(p((-9, 9), (9, 6), (9, 20), (-9, 20))), A[2])
    s.put(m & s.poly(p((-6, -20), (-2.8, -20), (-2.8, 20), (-6, 20))), A[2])
    s.put(m & s.poly(p((-6, -20), (-2.8, -20), (-2.8, -6), (-6, -6))), A[3])
    s.put(rim & s.poly(p((3, -5), (9, -5), (9, 0.4), (3, 0.4))), I[1])                      # worn through
    for y in (-11.0, -4.0, 3.0, 10.6):
        (cx, cy), = p((-1.0, y))
        cx, cy = math.floor(cx), math.floor(cy)
        s.put(s.rect(cx, cy, cx + 1, cy + 2) & m, I[1])
        s.put(s.rect(cx, cy, cx + 1, cy + 1) & m, A[4])
    dent = s.poly(p((1.5, -9), (3.6, -9), (3.6, -4), (2.5, -4), (2.5, -6), (1.5, -6))) & m & ~rim
    s.put(dent, I[1])
    s.put(R.shift(dent, 0, 1) & ~dent & m & ~rim, I[4])
    return m


def tusk(s, p):
    """Thick bone hook out of the lower jaw."""
    c = K.spline([(1.8, 4.6), (6.4, 5.4), (9.8, 2.4), (10.0, -2.4)], closed=False, steps=4)
    m = s.limb(p(*c), 1.9, 0.7)
    add(s, m)
    s.put(m, B[3])
    s.put(m & ~R.shift(m, 0, -1), B[2])


def head(s, at, deg, eye="open", jaw=0.0, over=None):
    """Low wedge skull under a heavy brow. `over` draws what the tusks hold, before the near tusk."""
    p = lambda *q: T(at, deg, *q)
    if jaw:
        gap = s.poly(p((-1, 2), (8, 3), (7.4, 5.0 + jaw), (0, 4 + jaw)))
        j = s.blob(p((-4, 2), (0.0, 4.0 + jaw), (6.8, 4.4 + jaw), (7.0, 7.4 + jaw), (0.6, 8.0 + jaw), (-4.4, 5.6)))
        add(s, j | gap, G[0])
        s.put(gap, G[0])
        s.put(s.poly(p((1.0, 3.2 + jaw), (6.4, 2.8 + jaw), (9.0, 4.4 + jaw), (6.0, 5.2 + jaw), (1.0, 5.0 + jaw))), G[4])     # tongue
        s.put(j, G[2])
        s.put(j & ~R.shift(j, 0, -2), G[1])
    m = s.blob(p((-6.4, 0.4), (-4.8, -4.8), (0.0, -6.0), (4.4, -4.4), (8.2, -1.0), (8.8, 3.0), (6.0, 5.0), (-2.0, 5.6)))
    add(s, m, G[0])
    s.put(m, G[2])
    s.put(m & s.poly(p((-5, -9), (6, -9), (12, 0), (8.4, 0.8), (3.2, -2.2), (-4.0, -3.0))), G[3])
    s.put(m & s.poly(p((-8, 3.4), (12, 3.2), (12, 9), (-8, 9))), G[1])
    s.put(s.px(*p((7.0, 0.8), (6.0, 0.8))) & m, G[0])
    if over:
        over()
    tusk(s, p if not jaw else lambda *q: p(*[(x, y - 1.4) for x, y in q]))
    ex, ey = (math.floor(v) for v in p((1.6, -0.6))[0])
    brow = ((-2, -2), (-1, -2), (-2, -1), (-1, -1), (0, -1), (1, -1), (2, -1))
    if eye == "open":
        s.put(s.px(*[(ex + x, ey + y) for x, y in brow]), K.INK)
        s.put(s.rect(ex, ey, ex + 1, ey + 1), E[3])
        s.put(s.px((ex, ey), (ex + 1, ey)), E[4])
        s.put(s.px((ex - 1, ey), (ex - 1, ey + 1)), K.INK)
    elif eye == "blaze":
        s.put(s.px(*[(ex + x, ey + y) for x, y in brow]), K.INK)
        s.put(s.rect(ex - 1, ey, ex + 2, ey + 1), E[4])
        s.put(s.rect(ex, ey, ex + 1, ey + 1), E[5])
    elif eye == "tired":
        s.put(s.rect(ex - 1, ey - 1, ex + 2, ey), G[1])
        s.put(s.rect(ex - 1, ey, ex + 2, ey), K.INK)
        s.put(s.rect(ex, ey + 1, ex + 1, ey + 1), E[3])
    elif eye == "shut":
        s.put(s.px((ex - 2, ey - 1), (ex - 1, ey), (ex, ey), (ex + 1, ey), (ex + 2, ey), (ex + 3, ey - 1), (ex + 2, ey - 2)), K.INK)
    elif eye == "x":
        s.put(s.px((ex - 1, ey - 1), (ex, ey), (ex + 1, ey + 1), (ex + 1, ey - 1), (ex - 1, ey + 1)), K.INK)


def flat(s, at, deg, h=9.6):
    """The door dropped on its face: we look on its back, with the grip bar, over a thick brass edge."""
    p = lambda *q: T(at, deg, *q)
    m = trim(s.poly(p((-h, 0), (-h + 4.4, -4.8), (h + 1.6, -4.8), (h - 1.0, 0), (h - 1.0, 2.8), (-h, 2.8))))
    add(s, m)
    s.put(m, I[3])
    s.put(m & s.poly(p((-h + 2, -5.8), (h + 3, -5.8), (h + 3, -3.8), (-h + 2, -3.8))), I[4])
    s.put(m & s.poly(p((-h - 2, 0), (h + 3, 0), (h + 3, 6), (-h - 2, 6))), A[2])
    s.put(m & s.poly(p((-h - 2, 0), (h + 3, 0), (h + 3, 1.1), (-h - 2, 1.1))), A[3])
    s.put(m & s.poly(p((-3.0, -3.0), (4.6, -3.0), (3.8, -1.2), (-3.8, -1.2))), I[1])
    return m


def beast(hip=(16.0, 35.6), sh=(25.2, 35.3), hd=(25.8, 34.8), hdeg=8.0, nh=(13.2, 47), nf=(25.8, 47), fh=(15.4, 47), ff=(28.0, 47),
          toes=(0, 0, 0, 0), door=(33.5, 31.0, 0.0), low=None, av=(0, 0, 0), eye="open", jaw=0.0, tail=0.0, grip=False, fx=None):
    s = K.Spr(CELL)
    dx, dy = sh[0] - hip[0], sh[1] - hip[1]
    a, k = math.degrees(math.atan2(dy, dx)), math.hypot(dx, dy) / 10
    mid = ((hip[0] + sh[0]) / 2, (hip[1] + sh[1]) / 2)
    f = lambda *q: T(mid, a, *q, sx=k, sy=1 / math.sqrt(k))
    nh, nf, fh, ff = [(x, y - 0.01) for x, y in (nh, nf, fh, ff)]
    leg(s, f((-3.0, 3.0))[0], fh, False, True, toes[2])
    leg(s, f((6.6, 3.0))[0], ff, False, False, toes[3])
    t = s.limb([f((-8.4, -3))[0], f((-10.8, -0.6 - tail))[0], f((-11.6, 3.0 - tail * 2))[0]], 2.0, 1.0)
    add(s, t)
    s.put(t, G[2])
    m = s.blob(f((-11.0, 1.0), (-10.4, -3.6), (-7.0, -5.6), (-1.0, -5.0), (5.0, -8.0), (9.8, -7.4), (12.0, -1.0), (10.4, 5.0),
                 (4.0, 5.6), (-4.0, 5.4), (-9.0, 5.4)))
    add(s, m)
    s.put(m, G[2])
    s.put(m & s.poly(f((-20, 3.8), (20, 2.0), (20, 20), (-20, 20))), G[1])
    x, y = f((-1.8, -5.0))[0]
    anvil(s, (x + av[0], y + av[1]), a + av[2])
    leg(s, f((-5.4, 2.4))[0], nh, True, True, toes[0])
    q = s.blob(f((-10.2, 1.4), (-9.4, -3.0), (-5.4, -4.6), (-0.8, -2.8), (0.4, 1.4), (-1.6, 6.0), (-6.0, 7.4), (-9.4, 5.4)))
    s.put(q & s.alpha, G[3])
    s.put(q & s.poly(f((-14, -9), (2, -9), (0, -0.8), (-4.0, -2.0), (-8.6, 0.4), (-14, 1.0))), G[4])
    s.put(s.line(*f((0.8, -2.0), (0.6, 2.4), (-1.2, 6.4))) & s.alpha, G[0])
    if not grip:
        leg(s, f((4.6, 2.6))[0], nf, True, False, toes[1])
    n = s.blob(f((1.8, -1.0), (3.2, -7.0), (7.4, -8.2), (11.0, -4.0), (10.6, 3.0), (6.0, 6.4), (2.4, 4.4)))
    s.put(n & s.alpha, G[2])
    s.put(n & s.alpha & s.poly(f((0, -12), (12, -12), (13, -3), (7.6, -5.0), (2.6, -3.4))), G[3])

    def held():
        if low:
            flat(s, low[:2], low[2])
        elif door:
            slab(s, door[:2], door[2])
        if grip:
            leg(s, f((6.0, 2.6))[0], nf, True, False, toes[1])
    head(s, hd, hdeg, eye, jaw, held)
    if fx:
        fx(s)
    return s


def dust(*items):
    """Chunks of kicked-up soot: (x, y, radius)."""
    def fx(s):
        for x, y, r in items:
            m = s.blob([(x - r, y + r * 0.7), (x - r * 0.8, y - r * 0.3), (x, y - r), (x + r * 0.8, y - r * 0.4), (x + r, y + r * 0.7)])
            m &= ~s.alpha
            s.put(m, C.ASH[2])
            s.put(m & ~R.shift(m, 0, 1), C.ASH[3])
    return fx


def walk_frame(i):
    u = i / 6.0
    ph = (u, u + 0.25, u + 0.5, u + 0.75)
    st = [step(q, reach=4.9, lift=3.4) for q in ph]
    feet = [(x + d[0], 47 + d[1]) for x, d in zip((13.8, 25.4, 16.4, 28.0), st)]
    beat = lambda q: K.cos(4 * math.pi * (q - 0.10))
    hy, sy, lag = beat(ph[0]) * 0.8, beat(ph[1]) * 0.9, beat(ph[1] - 0.17)
    roll = K.sin(2 * math.pi * (u - 0.2))
    return beast(hip=(16.0, 35.6 + hy), sh=(25.2, 35.3 + sy), hd=(25.8, 34.8 + lag * 0.9), hdeg=8 + lag * 3, nh=feet[0], nf=feet[1],
                 fh=feet[2], ff=feet[3], toes=[q[2] * 0.6 for q in st], door=(33.5 + round(0.8 * roll), 31.0 + round(lag * 0.6), 0.0 if abs(roll) < 0.6 else math.copysign(3.0, roll)),
                 av=(0, (sy - lag) * 0.4, roll * 1.5), tail=roll * 0.6)


def heap(top, x0, door, block, skull):
    """The hide gone slack: a low mound, the anvil slid off behind, the door on top."""
    s = K.Spr(CELL)
    m = s.blob([(x0, 47.5), (x0 + 1, 47 - top * 0.5), (x0 + 6, 47 - top * 0.9), (20, 47 - top), (29, 47 - top * 0.8), (35, 47 - top * 0.4), (37, 47.5)])
    m &= s.rect(1, 0, 46, 46)
    add(s, m)
    s.put(m, G[2])
    s.put(m & s.poly([(0, 0), (22, 0), (18, 40), (17, 48), (0, 48)]), G[3])
    s.put(m & ~R.shift(m, 0, 3) & s.rect(5, 0, 19, 47), G[4 if x0 < 8 else 3])
    s.put(m & s.rect(20, 45, 47, 47), G[1])
    anvil(s, block[:2], block[2])
    head(s, skull[:2], skull[2], "x")
    flat(s, door[:2], door[2])
    return s


def deaths():
    a = beast(hip=(15.4, 35.4), sh=(24.4, 38.4), hd=(27.4, 39.6), hdeg=16, nf=(28, 47), ff=(31, 47), eye="x", door=(36.6, 32.0, 12), av=(1, -1, 4))
    b = beast(hip=(15.4, 38.6), sh=(25.0, 39.6), hd=(27.6, 36.4), hdeg=10, eye="x", jaw=1.0, nf=(29, 47), low=(35.0, 43.0, 18), av=(-3, -2.0, -28),
              fx=dust((43, 45, 2.4)))
    c = heap(14, 5, door=(32.0, 35.6, 16), block=(13.6, 38.0, -44), skull=(32.4, 41.2, 10))
    dust((43.4, 45, 2.0))(c)
    d = heap(11, 8, door=(31.6, 34.6, 0), block=(13.6, 43.0, -28), skull=(33.0, 41.4, 10))
    e = heap(10, 12, door=(30.6, 36.6, 5), block=(13.0, 45.0, -9), skull=(33.0, 41.6, 12))
    return [a, b, c, d, e]


def frames():
    idle = [beast(), beast(sh=(25.2, 35.7), hd=(25.8, 35.2), av=(0, 0, 0.5), tail=0.4),
            beast(hip=(16.0, 36.0), sh=(25.2, 36.2), hd=(25.8, 35.8), hdeg=9, door=(33.5, 32.0, 0.0), tail=0.8),
            beast(hip=(16.0, 35.9), sh=(25.2, 35.8), hd=(25.8, 35.4), hdeg=9, door=(33.5, 32.0, 0.0), tail=0.4)]
    windup = [beast(hip=(16.4, 36.6), sh=(24.8, 32.4), hd=(27.4, 31.0), hdeg=-4, door=(34.4, 28.8, -4), nf=(26, 45), ff=(29, 46), toes=(0, 14, 0, 0)),
              beast(hip=(17.0, 37.0), sh=(23.6, 29.4), hd=(27.6, 26.0), hdeg=-14, door=(35.0, 26.6, -9), nh=(15.4, 47), fh=(21, 47), nf=(32, 39), ff=(30, 41),
                    toes=(0, -20, 0, -10), grip=True),
              beast(hip=(17.6, 37.4), sh=(22.6, 28.0), hd=(26.6, 23.0), hdeg=-20, door=(34.8, 23.4, -14), nh=(16.0, 47), fh=(22.6, 47), nf=(33.6, 35.6),
                    ff=(29, 38), toes=(0, -40, 0, -30), eye="blaze", grip=True)]
    lunge = dict(eye="blaze", toes=(16, 0, 16, 0))
    bash = [beast(hip=(14.4, 35.4), sh=(26.0, 35.6), hd=(28.6, 35.0), hdeg=8, door=(36.6, 31.6, 12), nh=(9.0, 45.9), fh=(12.4, 45.9), nf=(27, 47), ff=(33, 46), **lunge),
            beast(hip=(14.0, 36.2), sh=(26.4, 36.2), hd=(29.6, 35.6), hdeg=10, door=(38.0, 31.8, 17), nh=(7.0, 45.9), fh=(11.0, 45.9), nf=(30, 47), ff=(34, 47),
                  **lunge)]
    pant = lambda y, deg, jaw: beast(hip=(15.6, 34.2), sh=(24.2, 36.4 + y * 0.6), hd=(30.0, 28.8 + y), hdeg=deg, low=(36.0, 43.8, 4), eye="tired", jaw=jaw,
                                     nf=(24.6, 47), ff=(28, 47), av=(0.4, 0.4 + y * 0.4, 0))
    recover = [pant(2.0, 8, 1.6), pant(0, -4, 3.4), pant(1.0, 2, 2.2)]
    hurt = [beast(hip=(16.4, 36.4), sh=(24.0, 32.6), hd=(26.0, 28.6), hdeg=-30, eye="shut", jaw=1.4, door=(36.4, 32.4, 15), av=(-0.6, -1, -6), nf=(26, 46))]
    return {"idle": idle, "walk": [walk_frame(i) for i in range(6)], "windup": windup, "bash": bash, "recover": recover,
            "hurt": hurt, "death": deaths()}


ENEMIES = {"anvilback": frames}
