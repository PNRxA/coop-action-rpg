"""Stonehorn (48x48): a low-headed quadruped brute with a shoulder hump, roof slabs and one big horn.

A pose is a hip point, a shoulder point, a head point with an angle and four foot targets. Legs
are two-segment limbs that bend when the body comes down, the slabs ride the spine with an own
offset so they can lag, bounce and finally slide off.
"""
from __future__ import annotations

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit as K  # noqa: E402
import raster as R  # noqa: E402

CELL = 48
GROUND = 47            # first row below the drawn feet (the outline lies on it)
H, S, M, B = K.HIDE, K.STONE, K.MOSS, K.BONE
E = K.EMBER[:5] + [K.hx("fff09e")]     # lightest tone kept yellow enough for the emissive overlay


def T(origin, deg, *pts, sx=1.0, sy=1.0):
    return K.xform(pts, origin, deg, sx, sy)


def add(s, mask, seam=None):
    """Outline ring for a new part: ink against the background, a dark seam over the body."""
    ring = R.dilate(mask) & ~mask
    old = s.alpha
    s.put(ring & ~old, K.INK)
    if seam is not None:
        s.put(ring & old, seam)


def leg(s, top, foot, hind, near, r0=3.7, r1=2.9, length=13.0, toe=0.0):
    """Upper joint, knee / hock, fetlock and a stone hoof standing on `foot` (bottom centre)."""
    ax, ay = foot[0] - 0.6 - toe * 0.05, foot[1] - 3.6
    dx, dy = ax - top[0], ay - top[1]
    d = math.hypot(dx, dy) or 1.0
    bend = math.sqrt(max(0.0, length * length - d * d)) * 0.42 + 0.4
    side = -1 if hind else 1
    kx, ky = (top[0] + ax) / 2 + side * bend * dy / d, (top[1] + ay) / 2 - side * bend * dx / d
    m = s.limb([top, (kx, ky)], r0, r1 + 0.3) | s.limb([(kx, ky), (ax, ay)], r1 + 0.3, r1 - 0.2)
    hoof = s.poly(T((foot[0], foot[1]), toe, (-3.2, 0), (-2.8, -3.0), (-1.6, -4.2), (1.8, -4.2), (3.4, -2.2), (4.2, 0)))
    m &= ~hoof
    add(s, m | hoof, H[0] if near else K.INK)
    if near:
        s.put(m, H[2])
        s.put(m & ~R.shift(m, -2, 0) & ~R.shift(m, -1, 1), H[3])
        s.put(m & ~R.shift(m, 1, 0), H[1])
        cuff = T(foot, toe, (-3.4, -4.2), (-2.6, -6.6), (-1.4, -5.4), (-0.2, -7.0), (1.0, -5.4), (2.4, -6.4), (2.8, -4.2))
        s.put(s.poly(cuff) & (m | hoof), H[1])
        s.put(hoof, S[2])
        s.put(hoof & s.poly(T(foot, toe, (-0.6, -5), (2.2, -5), (5, 0.5), (0.8, 0.5))), S[3])
        s.put(hoof & ~R.shift(hoof, 0, 1), S[4])
        s.put(hoof & ~R.shift(hoof, 1, 0), S[1])
    else:
        s.put(m, H[1])
        s.put(m & ~R.shift(m, 1, 0), H[0])
        s.put(hoof, S[1])
        s.put(hoof & ~R.shift(hoof, 0, 1), S[2])


def torso(s, hip, sh, sag=0.0, squash=0.0):
    """Barrel, rump and the shoulder hump as one silhouette, then the big muscle masses."""
    a = math.degrees(math.atan2(sh[1] - hip[1] + 3.0, sh[0] - hip[0]))      # 0 in the idle pose
    h = lambda *p: T(hip, a * 0.7, *p, sy=1 - squash)
    f = lambda *p: T(sh, a * 0.7, *p, sy=1 - squash)
    mid = ((hip[0] + sh[0]) / 2, (hip[1] + sh[1]) / 2)
    out = (h((-8.2, 2.4), (-8.0, -2.8), (-4.6, -6.8), (1.0, -7.8)) + f((-4.8, -10.0), (0.4, -11.2), (5.8, -9.4),
           (9.6, -4.0), (10.0, 2.0), (7.0, 6.8), (1.6, 8.0)) + [(mid[0], mid[1] + 7.2 + sag)]
           + h((2.0, 6.4), (-4.6, 6.4)))
    m = s.blob(out)
    add(s, m)
    s.put(m, H[2])
    low = s.poly(h((-20, 4.0), (0, 4.0)) + [(mid[0], mid[1] + 3.6 + sag)] + f((0, 4.6), (20, 4), (20, 30))
                 + h((-20, 30)))
    s.put(m & low, H[1])
    # rump: lit top plane and a dark back edge
    s.put(m & s.poly(h((-6.6, -8), (2.6, -10), (4.6, -3.0), (0.0, -1.4), (-4.4, -2.8))), H[3])
    s.put(m & s.poly(h((-12, -8), (-6.4, -5), (-6.8, 0), (-5.6, 9), (-12, 9))), H[1])
    return m, a, h, f


def masses(s, m, h, f, shoulder=True):
    """Haunch and shoulder muscles drawn over the tops of the near legs."""
    ha = s.blob(h((-6.0, 1.0), (-4.4, -3.6), (0.4, -4.6), (4.4, -1.6), (4.2, 3.4), (1.2, 7.6), (-3.4, 7.8), (-6.2, 4.6)))
    sa = s.blob(f((-6.0, 1.6), (-5.0, -4.4), (-0.6, -7.4), (4.4, -5.4), (6.2, 0.0), (4.6, 5.4), (2.6, 9.6), (-2.6, 9.4), (-5.2, 5.6)))
    for q, hi, core in ((ha, h((-3.6, -5), (2.0, -6), (4.4, -1.2), (1.6, 1.4), (-2.6, 0.4)), None),
                        (sa, f((-3.4, -7), (2.6, -9), (6.4, -2.4), (3.0, 1.4), (-2.0, 0.6)),
                         f((-0.6, -7), (3.4, -7.4), (5.4, -3.0), (2.4, -1.8)))):
        ring = R.dilate(q) & ~q & s.alpha
        s.put(ring & ~R.shift(q, 0, 1), H[1])
        s.put(q, H[2])
        s.put(q & s.poly(hi), H[3])
        if core:
            s.put(q & s.poly(core), H[4])
    # shadow behind the elbow and the stifle, one fold across the shoulder
    s.put(sa & s.poly(f((-7, 1.0), (-3.4, 2.4), (-1.6, 6.2), (-1.8, 11), (-7, 11))), H[1])
    s.put(ha & s.poly(h((1.0, 3.4), (5.4, 1.0), (5.4, 9), (0.4, 9))), H[1])
    s.put(s.line(*f((0.6, 3.0), (3.0, 4.2))) & sa | s.line(*f((3.0, 4.2), (4.6, 3.6))) & sa, H[1])
    return ha, sa


def mane(s, f, sway=0.0):
    """Dark shag from the nape down the chest: gives the neck its mass and separates the head."""
    pts = f((1.4, -10.6), (6.4, -10.0), (10.6, -5.0), (12.4, 1.0), (11.6 + sway, 6.0), (10.0 + sway, 5.0), (9.2 + sway, 9.0),
            (7.4 + sway, 6.8), (5.4 + sway, 10.2), (4.8, 5.8), (5.6, 0.6), (4.0, -4.0))
    m = s.poly(pts)
    add(s, m)
    s.put(m, H[1])
    s.put(m & s.poly(f((2.0, -11), (7.0, -10.6), (10.4, -4.4), (8.6, -2.6), (6.6, -6.0))), H[2])
    for x, y in ((8.0, -1.0), (7.0, 3.6)):
        a, b = f((x, y), (x + 0.6 + sway * 0.5, y + 3.2))
        s.put(s.line(a, b) & m, H[2])


SLAB = ((-6.8, 1.0), (-6.6, -1.2), (-4.0, -2.4), (2.0, -3.0), (6.2, -1.8), (7.4, 0.4), (6.2, 2.0), (1.0, 2.0), (0.2, 2.8), (-4.0, 2.6))


def slab(s, at, deg, sx=1.0, sy=1.0, moss=0, clip=None):
    """A chipped roof slab: pale top face, mid front edge, dark underside."""
    p = lambda *q: T(at, deg, *q, sx=sx, sy=sy)
    m = s.poly(p(*SLAB))
    if clip is not None:
        m &= clip
    add(s, m, K.INK)
    s.put(m, S[3])
    s.put(m & s.poly(p((-7, 0.6), (7, 0.2), (7, 5), (-7, 5))), S[2])
    s.put(m & s.poly(p((-7, -5), (-3.4, -5), (-4.2, 4), (-7, 4))), S[1])
    s.put(m & s.poly(p((-3.4, -4.6), (3.2, -5), (6.4, -1.2), (2.4, -1.0), (-3.0, -1.2))), S[4])
    a, b = p((0.8, -0.6), (0.2, 2.8))
    s.put(s.line(a, b) & m, S[1])
    if moss:
        w = 4.8 * moss
        q = lambda *v: p(*[(x - 1.0, y) for x, y in v])
        c = s.blob(q((-w, -0.8), (-w + 0.8, -2.8), (-0.6, -4.0), (w - 0.6, -3.8), (w + 1.2, -1.8), (w - 0.8, -0.2),
                     (w - 2.4, -1.4), (0.6, -1.4), (-1.0, 1.6), (-2.6, 1.6), (-3.2, -1.0)))
        ring = R.dilate(c) & ~c
        s.put(ring & ~s.alpha, K.INK)
        s.put(ring & m & R.shift(c, 0, 1), S[1])
        s.put(c, M[2])
        s.put(c & s.poly(q((-w, -7), (w + 2, -7), (w + 2, -1.6), (0.6, -2.4), (-w + 1.4, -1.4))), M[3])
        s.put(c & s.poly(q((-0.4, -7), (w, -7), (w + 0.4, -3.0), (0.6, -3.6))), M[4])
    return m


def horn(s, p, curl=1.0):
    """The big bone horn: a tapering hook from the brow, forward and up, with growth rings."""
    c = K.spline([(2.6, -3.6), (6.6, -6.0), (9.4, -10.2), (9.0 + 0.8 * curl, -16.6)], closed=False, steps=6)
    n = len(c) - 1
    lo, hi, mid = [], [], []
    for i, (x, y) in enumerate(c):
        a, b = c[max(i - 1, 0)], c[min(i + 1, n)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy) or 1
        w = 3.0 * (1 - (i / n) ** 1.4) + 0.35
        lo.append((x - dy / d * w, y + dx / d * w))
        hi.append((x + dy / d * w, y - dx / d * w))
        mid.append((x - dy / d * w * 0.25, y + dx / d * w * 0.25))
    m = s.poly(p(*(hi + lo[::-1])))
    add(s, m, K.INK)
    s.put(m, B[3])
    s.put(m & s.poly(p(*(mid + lo[::-1]))), B[2])
    s.put(m & s.poly(p(*(hi[n // 3:] + mid[n // 3:][::-1]))), B[4])
    for i in (2, 5):
        s.put(s.line(p(hi[i])[0], p(lo[i])[0]) & m, B[1])
    s.put(m & s.poly(p(*(hi[:2] + lo[:2][::-1]))), B[1])


def head(s, at, deg, eye="angry", jaw=0.0, ear=0.0):
    """Wedge skull with a heavy brow, blunt muzzle, underbite tusk. `at` is the skull centre."""
    p = lambda *q: T(at, deg, *q)
    if jaw:
        j = s.blob(p((-1.0, 2.0), (8.6, 4.0 + jaw), (8.0, 6.4 + jaw), (2.0, 6.0 + jaw), (-2.0, 4.6)))
        add(s, j, H[0])
        s.put(j, H[1])
    m = s.blob(p((-5.0, 0.4), (-4.4, -4.4), (0.4, -6.0), (4.8, -4.2), (8.8, -1.4), (10.6, 1.6), (10.0, 4.8),
                 (6.6, 6.0), (0.6, 6.0), (-3.6, 4.8)))
    add(s, m, H[0])
    s.put(m, H[2])
    s.put(m & s.poly(p((-3, -7), (6, -6), (12, 0), (12, 3.0), (5.0, 2.6), (0, 2.0), (-1.6, -2.4), (-3.6, -2.4))), H[3])
    s.put(m & s.poly(p((5.6, -3.6), (12, -0.6), (12, 1.6), (7.4, -0.4))), H[4])
    s.put(m & s.poly(p((-6, 3.0), (0, 3.6), (4, 2.6), (12, 3.2), (12, 8), (-6, 8))), H[1])
    # muzzle: nostril and mouth
    a, b = p((8.6, 1.4), (9.4, 1.6))
    s.put(s.px(a, b), H[0])
    s.put(s.line(*p((6.4, 4.0), (10.6, 3.8))) & m, H[0])
    # tusk
    t = s.poly(p((3.0, 5.8), (3.4, 3.4), (5.6, 1.0), (6.0, 4.0), (5.0, 6.0)))
    s.put(R.dilate(t) & ~t, K.INK)
    s.put(t, B[4])
    s.put(t & ~R.shift(t, 1, 0), B[2])
    horn(s, p)
    # ear, laid back over the mane (hand-placed; `ear` slides it back and down)
    x, y = p((-5.6 + ear * 0.4, -5.4 + ear * 0.6))[0]
    s.stamp(("33...", "1333.", "01333", ".0111"), round(x) - 1, round(y) - 1, {"0": H[0], "1": H[1], "3": H[3]}, s.alpha)
    # eye under the brow ridge
    ex, ey = p((2.6, -0.2))[0]
    ex, ey = int(round(ex)), int(round(ey))
    s.put(s.px((ex - 2, ey - 2), (ex - 1, ey - 2), (ex, ey - 1), (ex - 1, ey - 1), (ex + 1, ey - 1), (ex + 2, ey - 1),
               (ex + 3, ey), (ex - 2, ey - 1)), K.INK)
    if eye == "angry":
        s.put(s.rect(ex - 1, ey, ex + 1, ey + 1), E[3])
        s.put(s.px((ex, ey), (ex, ey + 1)), E[4])
        s.put(s.px((ex + 1, ey + 1)), K.INK)
        s.put(s.px((ex + 1, ey)), H[0])
    elif eye == "blaze":
        s.put(s.rect(ex - 1, ey, ex + 2, ey + 1), E[4])
        s.put(s.rect(ex, ey, ex + 1, ey + 1), E[5])
        s.put(s.px((ex - 2, ey - 1), (ex - 3, ey - 1)), E[3])
    elif eye == "shut":
        s.put(s.rect(ex - 2, ey, ex + 2, ey + 1), H[2])
        s.put(s.px((ex - 1, ey), (ex, ey + 1), (ex + 1, ey), (ex + 2, ey)), K.INK)
    elif eye == "daze":
        s.put(s.ell(ex + 0.5, ey + 0.5, 3.9, 3.9), H[0])
        s.stamp((".www.", "wkkww", "wkwkw", "wwwkw", ".www."), ex - 2, ey - 2, {"k": K.INK, "w": B[4]})
    elif eye == "x":
        s.put(s.rect(ex - 2, ey - 1, ex + 2, ey + 2), H[2])
        s.put(s.px((ex - 1, ey - 1), (ex, ey), (ex + 1, ey + 1), (ex + 1, ey - 1), (ex - 1, ey + 1)), K.INK)


def puff(s, x, y, r, tone=3):
    """A chunk of kicked-up floor dust."""
    m = s.blob([(x - r, y + r * 0.7), (x - r * 0.8, y - r * 0.3), (x - 0.1 * r, y - r), (x + r * 0.8, y - r * 0.4),
                (x + r, y + r * 0.7)])
    m &= ~s.alpha
    s.put(m, S[tone])
    s.put(m & ~R.shift(m, 0, 1), S[tone + 1])


def chip(s, x, y, w=2, tone=3):
    m = s.rect(x, y, x + w - 1, y + 1) & ~s.alpha
    s.put(R.dilate(m) & ~m & ~s.alpha, K.INK)
    s.put(m, S[tone])
    s.put(m & s.rect(x, y, x + w - 1, y), S[min(tone + 1, 5)])


def brute(hip=(13.4, 31.0), sh=(24.4, 28.0), hd=(33.6, 32.0), hdeg=6.0, nh=(10.4, 47), nf=(24.4, 47), fh=(16.6, 47),
          ff=(30.6, 47), toes=(0, 0, 0, 0), slabs=((0, 0, 0), (0, 0, 0), (0, 0, 0)), eye="angry", sway=0.0, jaw=0.0,
          ear=0.0, sag=0.0, squash=0.0, tail=0.0, fx=None):
    s = K.Spr(CELL)
    hip = (hip[0] + 1.4, hip[1])
    nh, nf, fh, ff = [(x + d, y - 0.01) for (x, y), d in ((nh, 1.0), (nf, 0.0), (fh, 0.8), (ff, 0.0))]
    leg(s, (hip[0] + 2.0, hip[1] + 4.0), fh, True, False, 3.4, 2.6, toe=toes[2])
    leg(s, (sh[0] + 3.4, sh[1] + 5.4), ff, False, False, 3.4, 2.6, toe=toes[3])
    # tail
    tm = s.limb([(hip[0] - 6.6, hip[1] - 3), (hip[0] - 8.6, hip[1] + 0.6 - tail), (hip[0] - 8.6 - tail * 0.2, hip[1] + 4.6 - tail * 2)],
                1.0, 1.5)
    add(s, tm)
    s.put(tm, H[1])
    m, a, h, f = torso(s, hip, sh, sag, squash)
    leg(s, h((-0.8, 4.4))[0], nh, True, True, toe=toes[0])
    leg(s, f((0.6, 5.6))[0], nf, False, True, 4.0, 3.2, toe=toes[1])
    masses(s, m, h, f)
    mane(s, f, sway)
    # slabs: rump, middle, shoulder - each overlaps the one behind it
    place = (h((-4.2, -5.2))[0], h((3.6, -8.0))[0], f((1.0, -10.6))[0])
    base = (-30, -16, 8)
    size = ((0.86, 1.0), (0.98, 1.05), (1.08, 1.15))
    for i in range(3):
        dx, dy, dg = slabs[i]
        slab(s, (place[i][0] + dx, place[i][1] + dy), base[i] + a * 0.7 + dg, *size[i], moss=(0, 0.7, 0.86)[i])
    head(s, hd, hdeg, eye, jaw, ear)
    if fx:
        fx(s)
    return s


def star(s, x, y, front):
    """One orbiting daze mote: a fat four-pointed star, dull while it passes behind the horn."""
    x, y = int(round(x)), int(round(y))
    if front:
        m = s.rect(x - 1, y - 1, x + 1, y + 1) | s.px((x - 2, y), (x + 2, y), (x, y - 2), (x, y + 2))
        s.put(R.dilate(m) & ~m, K.INK)
        s.put(m, E[3])
        s.put(s.rect(x - 1, y, x + 1, y) | s.rect(x, y - 1, x, y + 1), E[4])
        s.put(s.px((x, y)), E[5])
    else:
        m = s.rect(x - 1, y, x + 1, y) | s.rect(x, y - 1, x, y + 1)
        s.put(m & ~s.alpha, E[3])


def step(u, reach=5.0, lift=4.0, stance=0.6):
    """Foot offset of a walking leg at phase u: (dx, dy, toe angle). Planted 60 % of the cycle."""
    u %= 1.0
    if u < stance:
        return reach * (1 - 2 * u / stance), 0.0, 0.0
    v = (u - stance) / (1 - stance)
    return -reach + 2 * reach * v, -lift * math.sin(math.pi * v), 32 * (1 - v) ** 1.5


def walk_frame(i):
    u = i / 6.0
    ph = (u, u + 0.25, u + 0.5, u + 0.75)            # near hind, near front, far hind, far front
    home = (10.4, 23.6, 16.6, 29.6)
    st = [step(q) for q in ph]
    feet = [(home[k] + st[k][0], 47 + st[k][1]) for k in range(4)]
    beat = lambda q: math.cos(4 * math.pi * (q - 0.10))        # lowest just after each contact
    hy, sy, lag = beat(ph[0]) * 0.9, beat(ph[1]) * 1.2, beat(ph[1] - 0.17) * 1.1
    roll = math.sin(2 * math.pi * u)
    return brute(hip=(13.4 + 0.3 * roll, 31.2 + hy), sh=(24.4 - 0.3 * roll, 28.2 + sy), hd=(32.6, 32.4 + lag * 1.2),
                 hdeg=7 + lag * 4, nh=feet[0], nf=feet[1], fh=feet[2], ff=feet[3], toes=[q[2] for q in st],
                 slabs=((0, -hy * 0.3, hy * 3), (0, -sy * 0.3, -sy * 3), (0, (lag - sy) * 0.5, lag * 3)),
                 sway=-roll, ear=lag * 0.6, tail=roll * 0.8)


def dust(*items):
    def fx(s):
        for it in items:
            if it[0] == "p":
                puff(s, *it[1:])
            else:
                chip(s, *it[1:])
    return fx


def heap(top, x0=5, x1=42, tone=1):
    """The hide settling into a low earthen mound."""
    s = K.Spr(CELL)
    m = s.blob([(x0, 48), (x0 + 1, 47 - top * 0.45), (x0 + 8, 47 - top * 0.95), (20, 47 - top), (30, 47 - top * 0.85),
                (x1 - 4, 47 - top * 0.45), (x1, 48)]) & s.rect(1, 0, 46, 46)
    add(s, m)
    s.put(m, H[tone])
    s.put(m & ~R.shift(m, 0, 4) & s.rect(12, 0, 40, 47), H[tone + 1])
    s.put(m & s.rect(0, 44, 47, 47), H[1])
    return s


def deaths():
    a = brute(hip=(13.4, 31.6), sh=(24.6, 34.0), hd=(30.2, 38.2), hdeg=20, nf=(21.6, 47), ff=(29.0, 47), nh=(9.4, 47),
              fh=(15.6, 47), toes=(0, 38, 0, 38), eye="x", jaw=1.0, ear=1.0, sway=1.0,
              slabs=((0, -1, -4), (0, -1.6, -6), (1.0, -1.6, 10)), fx=dust(("p", 42.0, 45, 2.6), ("p", 18.0, 45.4, 1.8)))
    b = brute(hip=(13.6, 37.6), sh=(24.6, 37.4), hd=(32.8, 40.6), hdeg=12, nf=(29.6, 47), ff=(33.6, 47), nh=(14.4, 47),
              fh=(18.6, 47), eye="x", jaw=0.6, ear=2.0, sway=1.2, squash=0.12,
              slabs=((-1.0, -4.0, -16), (0, -6.4, -12), (2.6, -5.4, 18)),
              fx=dust(("p", 5.0, 44.8, 2.6), ("p", 43.0, 44.6, 2.6), ("c", 20, 20, 2, 3), ("c", 36, 24, 2, 2)))
    c = heap(14, tone=2)
    slab(c, (9.0, 41.8), -38, 0.9, 1.0)
    slab(c, (18.4, 34.4), -10, 0.95, 1.0, moss=0.8)
    head(c, (32.8, 41.4), 10, "x", 0, 2.0)
    slab(c, (28.6, 36.0), 34, 1.06, 1.1, moss=1.0)
    dust(("p", 3.8, 45.4, 1.8), ("p", 43.6, 45.2, 2.0), ("c", 24, 26, 2, 3))(c)
    d = heap(9, 6)
    slab(d, (9.0, 43.8), -14, 0.9, 1.0)
    slab(d, (18.8, 39.4), 6, 0.95, 1.0, moss=0.8)
    loose_horn(d, (30.4, 46.6), 22)
    slab(d, (31.0, 42.4), 26, 1.06, 1.1, moss=1.0)
    chip(d, 41, 45, 2, 3)
    e = heap(5)
    slab(e, (9.0, 44.4), -8, 0.9, 1.0)
    loose_horn(e, (29.4, 47.0), 24)
    slab(e, (19.4, 42.0), 5, 1.0, 1.1, moss=0.8)
    slab(e, (30.2, 43.4), 12, 1.1, 1.15, moss=1.0)
    chip(e, 42, 45, 2, 3)
    chip(e, 14, 45, 2, 2)
    return [a, b, c, d, e]


def loose_horn(s, at, deg):
    horn(s, lambda *q: T(at, deg, *q))


def frames():
    still = [brute(),
             brute(sh=(24.4, 28.4), hd=(33.6, 32.8), hdeg=7, sway=0.4, slabs=((0, 0, 0), (0, 0, 0), (0, 0, 1)), tail=0.6),
             brute(hip=(13.4, 31.4), sh=(24.4, 29.0), hd=(33.4, 33.6), hdeg=9, sway=0.8, sag=0.6,
                   slabs=((0, 0, 0), (0, 0.2, 0), (0, 0.4, 0)), tail=1.2),
             brute(hip=(13.4, 31.2), sh=(24.4, 28.6), hd=(33.4, 33.2), hdeg=8, sway=0.4, sag=0.4, tail=0.4, ear=1.0)]
    windup = [brute(hip=(13.0, 32.8), sh=(23.6, 25.8), hd=(31.4, 28.6), hdeg=-6, nf=(27.6, 42), ff=(32.4, 45),
                    nh=(9.4, 47), fh=(15.6, 47), toes=(0, 24, 0, 10), sway=-1.0, ear=-0.6, tail=1.5,
                    slabs=((0, 0.4, 2), (0, 0.4, 2), (-0.6, 0.4, -4))),
              brute(hip=(14.4, 34.4), sh=(22.6, 22.4), hd=(29.6, 22.6), hdeg=-14, nf=(33.4, 33.0), ff=(35.6, 37.4),
                    nh=(9.0, 47), fh=(16.2, 47), toes=(0, 40, 0, 48), sway=-1.6, ear=-1.0, jaw=1.6, tail=3,
                    slabs=((-0.6, 0.6, 2), (-1.0, 0.8, 4), (-1.4, 0.6, -8))),
              brute(hip=(12.0, 29.4), sh=(20.6, 32.4), hd=(27.2, 33.4), hdeg=31, nf=(33.8, 47), ff=(24.6, 47), nh=(6.4, 47),
                    fh=(11.6, 47), toes=(0, -6, 0, 0), eye="blaze", sway=1.0, ear=1.0, tail=2.5,
                    slabs=((0, -0.6, -4), (0.4, -0.6, -2), (0.6, -0.8, 4)),
                    fx=dust(("p", 40.8, 45.0, 2.6), ("c", 40, 39, 2, 3), ("c", 43, 41, 2, 2)))]
    trail = lambda k: dust(("p", 4.0 + k % 2, 45.0 - k % 2, 2.4), ("p", 9.4 - k % 2 * 2, 45.6, 1.6),
                           ("c", (2, 4, 3, 3)[k], (38, 36, 40, 35)[k], 2, 2))
    lo = dict(eye="blaze", ear=-0.4)
    charge = [brute(hip=(12.6, 29.6), sh=(21.4, 29.8), hd=(28.4, 34.4), hdeg=33, nh=(19.0, 47), fh=(23.0, 46), nf=(28.0, 41.6),
                    ff=(31.6, 40.6), toes=(0, 30, 0, 24), sag=-1.6, sway=-1.0, tail=2,
                    slabs=((0, 0, 4), (0, -0.4, 0), (0, 0, 0)), fx=trail(0), **lo),
              brute(hip=(11.6, 31.0), sh=(22.0, 28.0), hd=(29.0, 30.6), hdeg=29, nh=(7.6, 47), fh=(11.2, 47), nf=(32.6, 42.0),
                    ff=(36.6, 43.4), toes=(14, -8, 20, -8), sway=-2.0, tail=3, squash=0.04,
                    slabs=((-0.4, 0.6, 0), (-0.4, 0.4, 0), (-0.6, 0.6, -4)), fx=trail(1), **lo),
              brute(hip=(12.2, 30.6), sh=(22.6, 30.0), hd=(28.2, 32.4), hdeg=34, nh=(6.6, 43.4), fh=(9.2, 41.6), nf=(33.6, 45.6),
                    ff=(30.0, 47), toes=(48, 0, 56, 0), sway=-1.4, tail=3.5, squash=0.08,
                    slabs=((-0.4, -0.6, -2), (-0.4, -0.8, 0), (-0.4, -1.0, 0)), fx=trail(2), **lo),
              brute(hip=(12.6, 28.8), sh=(22.0, 32.0), hd=(27.6, 35.4), hdeg=38, nh=(12.8, 43.0), fh=(17.0, 42.4), nf=(24.8, 47),
                    ff=(21.4, 47), toes=(26, 0, 20, 0), sway=0.6, tail=1.5, sag=-0.8,
                    slabs=((0, -1.2, -6), (0, -1.0, -2), (0.4, -0.4, 4)), fx=trail(3), **lo)]
    sway = ((30.6, 36.6, 20), (32.4, 36.0, 10), (33.4, 34.4, 0), (32.2, 35.4, 10))
    stun = []
    for i, (x, y, dg) in enumerate(sway):
        def ring(s, i=i):
            pos = [(34.0 + 9.0 * math.cos(q), 14.6 + 3.2 * math.sin(q), math.sin(q))
                   for q in (2 * math.pi * (k / 3 + i / 12) for k in range(3))]
            for px, py, z in sorted(pos, key=lambda q: q[2]):
                star(s, px, py, z > -0.35)
        lean = (0, 0.8, 1.2, 0.6)[i]
        stun.append(brute(hip=(12.6 + lean * 0.5, 33.6), sh=(22.8 + lean, 30.6 + (0.6, 0.2, -0.4, 0.2)[i]), hd=(x, y), hdeg=dg,
                          nf=(27.4, 47), ff=(33.4, 47), nh=(7.6, 47), fh=(17.6, 47), eye="daze", jaw=1.8, sag=0.8,
                          sway=(1.4, 0.4, -1.2, -0.2)[i], ear=2.4,
                          slabs=((0, 0, 0), (0, 0.4, (3, 0, -3, 0)[i]), (0, 0.4, (6, 1, -5, 0)[i])), fx=ring))
    hurt = [brute(hip=(12.4, 32.6), sh=(22.4, 26.4), hd=(30.6, 28.2), hdeg=-16, nf=(27.0, 45), ff=(31.6, 47), nh=(8.6, 47),
                  fh=(15.0, 47), toes=(0, 12, 0, 0), eye="shut", jaw=1.4, ear=2.0, sway=2.0, tail=2.5,
                  slabs=((-0.6, -1.4, -8), (-0.8, -2.2, -6), (-1.0, -2.6, -10)))]
    return [("idle", still), ("walk", [walk_frame(i) for i in range(6)]), ("windup", windup), ("charge", charge),
            ("stun", stun), ("hurt", hurt), ("death", deaths())]
