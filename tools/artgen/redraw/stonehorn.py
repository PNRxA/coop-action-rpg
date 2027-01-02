"""Stonehorn (64x56): a long, low quadruped with a back of roof slabs, four stone pillar legs and one
big horn on a heavy low head.

A pose is a hip point, a shoulder point, a head point with an angle and four foot targets. Legs
are two-segment limbs that bend when the body comes down, the slabs ride the spine with an own
offset so they can lag, bounce and finally slide off.

How it moves: it is old, short of sight and made of a roof. It starts slowly and stops late; the head decides,
the shoulders follow, and the slabs on its back clatter after them and go on for a moment when it has stopped.

Poses are written in the pixels of a 48x48 cell with the floor under row 47; the sheet's has 8 px more on either
side and above.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.foe_kit import mirrored, mix, streaks

SPR = canvas(64, 56, 8, 8)
GROUND = 47            # first row below the drawn feet (the outline lies on it)
H = K.ramp("251830", "3f2c42", "62464e", "87635a", "ab8670", "cfb091")     # dusty umber hide, duller than K.HIDE
S, M, B = K.STONE, K.MOSS, K.BONE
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


def leg(s, top, foot, hind, near, r0=3.4, r1=2.8, length=12.0, toe=0.0):
    """A thigh of hide and a stone pillar from the knee down, standing on `foot` (bottom centre)."""
    ax, ay = foot[0] - toe * 0.05, foot[1] - 2.4
    dx, dy = ax - top[0], ay - top[1]
    d = math.hypot(dx, dy) or 1.0
    bend = math.sqrt(max(0.0, length * length - d * d)) * 0.4
    side = -1 if hind else 1
    kx, ky = (top[0] + ax) / 2 + side * bend * dy / d, (top[1] + ay) / 2 - side * bend * dx / d
    up = s.limb([top, (kx, ky)], r0, r1)
    a = math.degrees(math.atan2(ay - ky, ax - kx)) - 90
    h = max(3.0, math.hypot(ax - kx, ay - ky) + 1.0)
    low = s.poly(T((ax, ay), a, (-3.0, 0.6), (-3.1, -h), (-1.6, -h - 1.4), (2.0, -h - 1.0), (3.2, -h + 0.8), (3.0, 0.6)))
    low |= s.poly(T(foot, toe, (-3.8, 0), (-3.4, -2.6), (3.4, -2.6), (4.4, -1.4), (4.6, 0)))
    m = up & ~low
    add(s, up | low, H[0] if near else K.INK)
    s.put(m, H[2 if near else 1])
    s.put(low, S[3 if near else 1])
    s.put(low & ~R.shift(low, 2, 0), S[2 if near else 1])
    s.put(R.dilate(low) & m, H[0])
    if near:
        s.put(low & ~R.shift(low, 0, 1) & R.shift(low, 1, 0), S[4])
        s.put(low & ~R.shift(low, 0, -1), S[2])


def torso(s, hip, sh, sag=0.0, squash=0.0):
    """Barrel, rump and the shoulder hump as one silhouette, then the big muscle masses."""
    a = math.degrees(math.atan2(sh[1] - hip[1] + 3.0, sh[0] - hip[0]))      # 0 in the idle pose
    h = lambda *p: T(hip, a * 0.7, *p, sy=1 - squash)
    f = lambda *p: T(sh, a * 0.7, *p, sy=1 - squash)
    mid = ((hip[0] + sh[0]) / 2, (hip[1] + sh[1]) / 2)
    out = (h((-8.0, 4.0), (-8.4, -1.6), (-5.4, -6.0), (1.0, -7.0)) + f((-4.0, -7.6), (2.0, -7.8), (7.0, -5.0),
           (9.2, 0.0), (7.4, 6.6), (2.0, 8.4)) + [(mid[0], mid[1] + 7.4 + sag)] + h((2.4, 7.4), (-4.6, 7.4)))
    m = s.blob(out)
    add(s, m)
    s.put(m, H[2])
    low = s.poly(h((-20, 4.6), (0, 4.6)) + [(mid[0], mid[1] + 3.8 + sag)] + f((2, 4.8), (20, 4), (20, 30))
                 + h((-20, 30)))
    s.put(m & low, H[1])
    return m, a, h, f


def masses(s, m, h, f):
    """Haunch and shoulder: two calm lit planes over the tops of the near legs, no more facets."""
    for q, edge in ((s.blob(h((-5.6, 1.0), (-4.0, -4.0), (1.0, -4.4), (4.0, -0.4), (3.0, 5.4), (-1.0, 7.6), (-4.6, 6.0))),
                     h((4.0, -1.0), (3.4, 4.0), (0.6, 8.0))),
                    (s.blob(f((-5.4, 0.4), (-3.4, -5.4), (2.0, -6.4), (6.0, -2.6), (5.8, 3.4), (3.0, 7.8), (-2.4, 7.6))),
                     f((-5.4, 0.0), (-4.6, 4.6), (-2.6, 8.0)))):
        s.put(q, H[3])
        s.put(q & ~R.shift(q, 0, -2) & ~R.shift(q, 0, -1), H[2])
        s.put(s.line(*edge) & s.alpha, H[1])


def mane(s, f, sway=0.0):
    """Thick dark neck: puts the head apart from the shoulder."""
    m = s.poly(f((2.4, -7.6), (6.6, -6.6), (10.4, -2.4), (11.4 + sway * 0.5, 4.0), (8.4 + sway, 8.0), (5.6, 5.4), (5.8, -0.4)))
    add(s, m)
    s.put(m, H[1])
    s.put(m & s.poly(f((2.0, -9), (7.0, -8), (11.0, -2.0), (8.6, -0.4), (6.4, -3.4))), H[2])


SLAB = ((-7.2, 2.6), (-7.0, -1.0), (-4.4, -2.8), (2.4, -3.2), (6.6, -1.8), (7.6, 1.0), (6.8, 3.8), (1.4, 3.2), (0.0, 4.4), (-4.6, 4.2))


def slab(s, at, deg, sx=1.0, sy=1.0, moss=0, clip=None):
    """A chipped roof slab: pale top face, mid front edge, dark underside."""
    p = lambda *q: T(at, deg, *q, sx=sx, sy=sy)
    m = s.poly(p(*SLAB))
    if clip is not None:
        m &= clip
    add(s, m, K.INK)
    s.put(m, S[3])
    s.put(m & s.poly(p((-9, 1.4), (9, 1.2), (9, 7), (-9, 7))), S[2])
    s.put(m & s.poly(p((-6.4, -5), (4.2, -5), (7.4, -0.6), (4.0, -1.0), (-5.6, -1.0))), S[4])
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
    m = s.blob(p((-5.0, 0.0), (-3.6, -4.8), (1.0, -5.6), (5.6, -3.8), (9.4, -1.2), (10.2, 2.4), (9.0, 5.6),
                 (4.0, 6.2), (-2.0, 5.0)))
    add(s, m, H[0])
    s.put(m, H[2])
    s.put(m & s.poly(p((-3, -7), (6, -7), (13, 0), (12, 1.8), (5.0, 1.6), (-1.0, -1.6))), H[3])
    s.put(m & s.poly(p((-6, 3.6), (5, 3.4), (12, 3.8), (12, 9), (-6, 9))), H[1])
    # muzzle: nostril and mouth
    a, b = p((7.8, 1.0), (8.8, 1.0))
    s.put(s.px(a, b), H[0])
    s.put(s.line(*p((5.4, 4.0), (10.6, 3.6))) & m, H[0])
    horn(s, p)
    # a small round ear, laid back over the neck (`ear` slides it back and down)
    x, y = p((-4.8 + ear * 0.4, -3.4 + ear * 0.6))[0]
    s.stamp(("33.", "133", ".11"), round(x) - 1, round(y) - 1, {"1": H[1], "3": H[3]}, s.alpha)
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
    s = SPR()
    hip, sh = (hip[0] + 2.6, hip[1] + 0.6), (sh[0] + 3.0, sh[1] + 1.6)
    nh, nf, fh, ff = [(x + d, y - 0.01) for (x, y), d in ((nh, 2.0), (nf, 6.0), (fh, 1.4), (ff, -4.4))]
    leg(s, (hip[0] + 2.0, hip[1] + 4.0), fh, True, False, 3.0, 2.4, toe=toes[2])
    leg(s, (sh[0] - 1.0, sh[1] + 5.4), ff, False, False, 3.0, 2.4, toe=toes[3])
    # tail
    tm = s.limb([(hip[0] - 6.6, hip[1] - 3), (hip[0] - 8.6, hip[1] + 0.6 - tail), (hip[0] - 8.6 - tail * 0.2, hip[1] + 4.6 - tail * 2)],
                1.0, 1.5)
    add(s, tm)
    s.put(tm, H[1])
    m, a, h, f = torso(s, hip, sh, sag, squash)
    leg(s, h((-0.8, 4.4))[0], nh, True, True, toe=toes[0])
    leg(s, f((1.8, 5.0))[0], nf, False, True, toe=toes[1])
    masses(s, m, h, f)
    mane(s, f, sway)
    # slabs: rump, middle, shoulder - each overlaps the one behind it
    place = (h((-3.4, -4.6))[0], h((5.0, -6.8))[0], f((1.6, -7.6))[0])
    base = (-26, -6, 8)
    size = ((0.9, 1.0), (1.0, 1.05), (1.0, 1.1))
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
    return -reach + 2 * reach * v, -lift * K.sin(math.pi * v), 32 * (1 - v) ** 1.5


def walk_frame(i, n=8, **more):
    u = i / n
    ph = (u, u + 0.25, u + 0.5, u + 0.75)            # near hind, near front, far hind, far front
    home = (10.4, 23.6, 16.6, 29.6)
    st = [step(q) for q in ph]
    feet = [(home[k] + st[k][0], 47 + st[k][1]) for k in range(4)]
    beat = lambda q: K.cos(4 * math.pi * (q - 0.10))        # lowest just after each contact
    hy, sy, lag = beat(ph[0]) * 0.9, beat(ph[1]) * 1.2, beat(ph[1] - 0.17) * 1.1
    roll = K.sin(2 * math.pi * u)
    at = dict(hip=(13.4 + 0.3 * roll, 31.2 + hy), sh=(24.4 - 0.3 * roll, 28.2 + sy), hd=(32.6, 32.4 + lag * 1.2),
              hdeg=7 + lag * 4, nh=feet[0], nf=feet[1], fh=feet[2], ff=feet[3], toes=[q[2] for q in st],
              slabs=((0, -hy * 0.3, hy * 3), (0, -sy * 0.3, -sy * 3), (0, (lag - sy) * 0.5, lag * 3)),
              sway=-roll, ear=lag * 0.6, tail=roll * 0.8)
    head_by = more.pop("head_by", None)
    if head_by:
        dx, dy, dg = head_by
        at.update(hd=(at["hd"][0] + dx, at["hd"][1] + dy), hdeg=at["hdeg"] + dg)
    at.update(more)
    return brute(**at)


STAND = dict(hip=(13.4, 31.0), sh=(24.4, 28.0), hd=(33.6, 32.0), hdeg=6.0, nh=(10.4, 47), nf=(24.4, 47), fh=(16.6, 47),
             ff=(30.6, 47), toes=(0, 0, 0, 0), slabs=((0, 0, 0), (0, 0, 0), (0, 0, 0)), sway=0.0, jaw=0.0, ear=0.0,
             sag=0.0, squash=0.0, tail=0.0)


def between(a, b, t, **more):
    """A pose `t` of the way from one to another; what `more` says holds as it is."""
    a, b = dict(STAND, **a), dict(STAND, **b)
    out = {k: mix(a[k], b[k], t) for k in STAND}
    out.update({k: b[k] for k in ("eye", "fx") if k in b})
    out.update(more)
    return out


def sprig(s, x, y, grown):
    """What comes up where it lies: a stalk, two leaves, a pale flower."""
    s.put(s.line((x, y), (x, y - 2 - grown)) & ~s.alpha, M[3])
    if grown > 1:
        s.put(s.px((x - 2, y - 2), (x - 1, y - 2), (x + 1, y - 3), (x + 2, y - 3)) & ~s.alpha, M[4])
    if grown > 2:
        s.put(s.rect(x - 1, y - 4 - grown, x + 1, y - 2 - grown) & ~s.px((x - 1, y - 4 - grown), (x + 1, y - 2 - grown)), B[4])
        s.put(s.px((x, y - 3 - grown)), K.GOLD[2])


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
    s = SPR()
    m = s.blob([(x0, 48), (x0 + 1, 47 - top * 0.45), (x0 + 8, 47 - top * 0.95), (20, 47 - top), (30, 47 - top * 0.85),
                (x1 - 4, 47 - top * 0.45), (x1, 48)]) & s.rect(1, 0, 46, 46)
    add(s, m)
    s.put(m, H[tone])
    s.put(m & ~R.shift(m, 0, 4) & s.rect(12, 0, 40, 47), H[tone + 1])
    s.put(m & s.rect(0, 44, 47, 47), H[1])
    return s


def deaths():
    """A roof comes down: the forelegs go, then the haunches, the slabs slide off one by one; and what lies there is
    one more piece of ruin, with something already growing on it."""
    BUCKLE = dict(hip=(13.4, 31.6), sh=(24.6, 34.0), hd=(30.2, 38.2), hdeg=20, nf=(21.6, 47), ff=(29.0, 47), nh=(9.4, 47),
                  fh=(15.6, 47), toes=(0, 38, 0, 38), jaw=1.0, ear=1.0, sway=1.0,
                  slabs=((0, -1, -4), (0, -1.6, -6), (1.0, -1.6, 10)))
    DOWN = dict(hip=(13.6, 37.6), sh=(24.6, 37.4), hd=(32.8, 40.6), hdeg=12, nf=(29.6, 47), ff=(33.6, 47), nh=(14.4, 47),
                fh=(18.6, 47), jaw=0.6, ear=2.0, sway=1.2, squash=0.12, slabs=((-1.0, -4.0, -16), (0, -6.4, -12), (2.6, -5.4, 18)))
    z = brute(hip=(12.6, 32.4), sh=(22.4, 26.6), hd=(30.6, 27.6), hdeg=-20, nf=(27.0, 45), ff=(31.6, 47), nh=(8.6, 47),
              fh=(15.0, 47), toes=(0, 12, 0, 0), eye="x", jaw=2.0, ear=2.0, sway=2.0, tail=2.5,
              slabs=((-0.6, -2.0, -8), (-0.8, -3.0, -6), (-1.0, -3.6, -12)))
    a = brute(eye="x", **dict(BUCKLE, fx=dust(("p", 42.0, 45, 2.6), ("p", 18.0, 45.4, 1.8))))
    m = brute(**between(BUCKLE, DOWN, 0.5, eye="x", slabs=((-0.6, -2.0, -10), (-0.4, -2.6, -4), (2.0, -2.0, 12)),
                        fx=dust(("p", 44.0, 44.6, 2.0), ("p", 7.0, 45.0, 2.0))))
    b = brute(eye="x", fx=dust(("p", 5.0, 44.8, 2.6), ("p", 43.0, 44.6, 2.6), ("c", 20, 20, 2, 3), ("c", 36, 24, 2, 2)), **DOWN)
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
    dust(("p", 46.0, 45.6, 1.6), ("p", 1.0, 45.6, 1.4))(d)
    out = [z, a, m, b, c, d]
    for grown in (0, 1, 2, 3):
        e = heap(5)
        slab(e, (9.0, 44.4), -8, 0.9, 1.0)
        loose_horn(e, (29.4, 47.0), 24)
        slab(e, (19.4, 42.0), 5, 1.0, 1.1, moss=0.8)
        slab(e, (30.2, 43.4), 12, 1.1, 1.15, moss=1.0)
        chip(e, 42, 45, 2, 3)
        chip(e, 14, 45, 2, 2)
        if grown:
            sprig(e, 20, 37, grown)
        out.append(e)
    return out


def loose_horn(s, at, deg):
    horn(s, lambda *q: T(at, deg, *q))


def frames():
    still = [brute(),
             brute(sh=(24.4, 28.2), hd=(33.6, 32.4), hdeg=6.5, sway=0.2, slabs=((0, 0, 0), (0, 0, 0), (0, 0, 1)), tail=0.3),
             brute(sh=(24.4, 28.6), hd=(33.6, 33.0), hdeg=7.5, sway=0.5, slabs=((0, 0, 0), (0, 0, 0), (0, 0, 1)), tail=0.8),
             brute(hip=(13.4, 31.4), sh=(24.4, 29.0), hd=(33.4, 33.6), hdeg=9, sway=0.8, sag=0.6,
                   slabs=((0, 0, 0), (0, 0.2, 0), (0, 0.4, 0)), tail=1.2),
             brute(hip=(13.4, 31.3), sh=(24.4, 28.8), hd=(33.4, 33.4), hdeg=8.5, sway=0.6, sag=0.5, tail=0.8, ear=1.0),
             brute(hip=(13.4, 31.2), sh=(24.4, 28.4), hd=(33.4, 32.8), hdeg=7.5, sway=0.3, sag=0.3, tail=0.4, ear=0.4)]
    # It shakes itself: shoulders one way, slabs the other, and out of them comes what has fallen in since yesterday.
    idle_look = []
    for i, (w, up) in enumerate(((0, 1.4), (1, -0.6), (-1, -0.8), (1, -1.0), (-1, -0.8), (0.6, -0.4), (-0.3, 0.2), (0, 0))):
        grit = (("c", 6, 21, 2, 2), ("c", 20, 15, 2, 3), ("c", 30, 13, 2, 3), ("c", 1, 27, 2, 2), ("c", 14, 17, 2, 3), ("c", 36, 18, 2, 2))
        fall = [("c", x + (x - 20) // 8 * (i - 2), y + (i - 2) ** 2 * 2, n, t) for _, x, y, n, t in grit] if 2 <= i <= 5 else []
        idle_look.append(brute(hip=(13.4 - w * 0.4, 31.2 + up * 0.5), sh=(24.4 + w * 0.8, 28.2 + up), hd=(33.2 + w * 1.0, 32.6 + up + abs(w)),
                               hdeg=8 + 9 * w, eye="shut" if w else "angry", sway=-w * 2, ear=w * 1.6, tail=1.5 - w * 2,
                               slabs=((w * 0.4, -abs(w) * 0.8, -w * 8), (-w * 0.8, -abs(w) * 1.2, w * 7), (w * 0.8, -abs(w) * 1.0, -w * 8)),
                               fx=dust(*[f for f in fall if f[2] < 45]) if fall else None))
    walk = [walk_frame(i) for i in range(8)]
    # Head down to the ground: it smells better than it sees.
    sniff = ((-0.2, 0.8, 3), (-0.6, 3.0, 9), (-1.0, 5.4, 15), (-0.4, 6.2, 17), (-1.0, 5.6, 14), (-0.4, 6.0, 17), (-0.8, 4.0, 10), (-0.2, 1.6, 4))
    walk_look = [walk_frame(i, head_by=h, ear=(0, 0, 1.4, 0, 1.4, 0, 0, 0)[i]) for i, h in enumerate(sniff)]
    # The head is round long before the rest. Then the shoulders, then the haunches, and the roof last of all.
    turn = [mirrored(brute(hip=(14.4, 31.4), sh=(23.0, 28.6), hd=(29.0, 34.0), hdeg=18, sway=-1.5, ear=1.0), 33),
            mirrored(brute(hip=(17.0, 31.6), sh=(21.6, 29.4), hd=(24.4, 34.6), hdeg=24, nh=(14.0, 47), fh=(18.0, 46), nf=(22.0, 45.6),
                           ff=(26.0, 47), toes=(0, 20, 10, 0), eye="shut", sway=-2.0, slabs=((1.6, 0, 6), (0, -0.6, 4), (-1.4, 0.4, -6))), 33),
            brute(hip=(17.0, 32.0), sh=(21.6, 29.6), hd=(25.6, 34.6), hdeg=20, nh=(14.0, 46), fh=(18.0, 47), nf=(23.0, 47),
                  ff=(26.0, 45), toes=(20, 0, 0, 10), sway=-1.0, slabs=((2.0, 0.2, 10), (1.0, -0.6, 2), (-2.0, 0.4, -10))),
            brute(hip=(14.4, 31.6), sh=(23.8, 28.8), hd=(33.0, 33.2), hdeg=10, nh=(11.6, 47), sway=0.6, tail=2.0,
                  slabs=((-1.0, -0.8, -8), (-1.0, -0.6, -4), (-1.6, -0.4, -6))),
            brute(sh=(24.4, 28.6), hd=(33.8, 32.6), hdeg=7, tail=1.0, slabs=((0.4, 0.2, 3), (0.2, 0.2, 2), (0.6, 0.2, 4)))]
    notice = [brute(sh=(24.4, 29.0), hd=(33.0, 34.4), hdeg=12, ear=1.0, sway=0.6),
              brute(hip=(13.4, 31.6), sh=(23.8, 26.4), hd=(32.4, 27.0), hdeg=-12, ear=-1.4, sway=-1.4, tail=2.6, jaw=0.6,
                    slabs=((0, 0.2, 0), (-0.4, -0.8, 2), (-0.8, -1.4, -6))),
              brute(hip=(13.4, 31.6), sh=(23.8, 26.8), hd=(32.6, 27.4), hdeg=-9, ear=-1.4, sway=-1.2, tail=2.2, jaw=1.2,
                    slabs=((0, 0.2, 0), (0, 0.2, 0), (-0.2, 0.2, 0)), fx=dust(("p", 45.4, 31.0, 1.8), ("p", 48.6, 29.4, 1.2))),
              brute(sh=(24.4, 28.6), hd=(33.4, 32.4), hdeg=10, sway=0.4, tail=0.6, fx=dust(("p", 49.0, 29.6, 1.4)))]
    DIP = dict(hip=(12.6, 32.4), sh=(23.4, 29.6), hd=(31.4, 34.4), hdeg=14, sway=0.6, ear=1.0, slabs=((0, 0.4, 2), (0, 0.4, 2), (0, 0.6, 4)))
    LIFT = dict(hip=(13.0, 32.8), sh=(23.6, 25.8), hd=(31.4, 28.6), hdeg=-6, nf=(27.6, 42), ff=(32.4, 45), nh=(9.4, 47), fh=(15.6, 47),
                toes=(0, 24, 0, 10), sway=-1.0, ear=-0.6, tail=1.5, slabs=((0, 0.4, 2), (0, 0.4, 2), (-0.6, 0.4, -4)))
    REAR = dict(hip=(14.4, 34.4), sh=(22.6, 22.4), hd=(29.6, 22.6), hdeg=-14, nf=(29.4, 35.6), ff=(35.0, 37.6), nh=(9.0, 47), fh=(16.2, 47),
                toes=(0, 40, 0, 48), sway=-1.6, ear=-1.0, jaw=1.6, tail=3, slabs=((-0.6, 0.6, 2), (-1.0, 0.8, 4), (-1.4, 0.6, -8)))
    PAW = dict(hip=(12.0, 29.4), sh=(20.6, 32.4), hd=(27.6, 33.0), hdeg=31, nf=(27.4, 47), ff=(24.6, 47), nh=(6.4, 47), fh=(11.6, 47),
               toes=(0, -6, 0, 0), sway=1.0, ear=1.0, tail=2.5, slabs=((0, -0.6, -4), (0.4, -0.6, -2), (0.6, -0.8, 4)))
    # Up on its haunches, down with all its weight, and then it scrapes: horn level, eyes white.
    windup = [brute(**DIP), brute(**LIFT), brute(**REAR),
              brute(**between(REAR, REAR, 0, hd=(30.2, 21.8), hdeg=-18, jaw=2.2, nf=(30.4, 33.6), ff=(36.0, 36.0), tail=4)),
              brute(**between(REAR, PAW, 1.0, hip=(12.4, 30.6), sh=(21.4, 34.0), hd=(28.6, 36.4), hdeg=36, squash=0.08, eye="blaze",
                              slabs=((0, -2.6, -8), (0.4, -3.4, -4), (1.0, -3.2, 10)),
                              fx=dust(("p", 41.0, 44.8, 2.8), ("p", 2.0, 45.4, 2.0), ("c", 40, 37, 2, 3), ("c", 17, 17, 2, 2)))),
              brute(**between(PAW, PAW, 0, nf=(30.6, 44.6), toes=(0, 16, 0, 0), eye="blaze", fx=dust(("p", 42.6, 45.2, 2.0)))),
              brute(**between(PAW, PAW, 0, hip=(11.4, 29.2), nf=(23.0, 47), toes=(0, 20, 0, 0), hd=(27.0, 33.6), hdeg=33, eye="blaze",
                              fx=dust(("p", 15.6, 45.0, 2.4), ("c", 13, 39, 2, 3), ("c", 9, 42, 2, 2)))),
              brute(**between(PAW, PAW, 0, hip=(10.4, 28.8), sh=(19.4, 33.0), hd=(26.0, 34.6), hdeg=36, nf=(26.0, 47), sway=1.6, tail=4,
                              squash=0.06, eye="blaze", fx=dust(("p", 15.0, 45.4, 2.0), ("p", 11.0, 45.6, 1.4))))]
    trail = lambda k: (("p", 4.0 + k % 2, 45.0 - k % 2, 2.4), ("p", 9.4 - k % 2 * 2, 45.6, 1.6), ("p", -3.0 - k % 3, 45.4, 1.5),
                       ("c", (2, 4, 3, 3, 1, 4)[k], (38, 36, 40, 35, 41, 38)[k], 2, 2))

    def rush(k, lines=()):
        def fx(s):
            dust(*trail(k))(s)
            streaks(s, *lines)
        return fx
    lo = dict(eye="blaze", ear=-0.4)
    GATHER = dict(hip=(12.6, 29.6), sh=(21.4, 29.8), hd=(28.4, 34.4), hdeg=33, nh=(19.0, 47), fh=(23.0, 46), nf=(28.0, 41.6),
                  ff=(31.6, 40.6), toes=(0, 30, 0, 24), sag=-1.6, sway=-1.0, tail=2, slabs=((0, 0, 4), (0, -0.4, 0), (0, 0, 0)))
    PUSH = dict(hip=(11.6, 31.0), sh=(22.0, 28.0), hd=(29.0, 30.6), hdeg=29, nh=(7.6, 47), fh=(11.2, 47), nf=(32.6, 42.0), ff=(36.6, 43.4),
                toes=(14, -8, 20, -8), sway=-2.0, tail=3, squash=0.04, slabs=((-0.4, 0.6, 0), (-0.4, 0.4, 0), (-0.6, 0.6, -4)))
    REACH = dict(hip=(12.2, 30.6), sh=(22.6, 30.0), hd=(28.2, 32.4), hdeg=34, nh=(6.6, 43.4), fh=(9.2, 41.6), nf=(33.6, 45.6), ff=(30.0, 47),
                 toes=(48, 0, 56, 0), sway=-1.4, tail=3.5, squash=0.08, slabs=((-0.4, -0.6, -2), (-0.4, -0.8, 0), (-0.4, -1.0, 0)))
    LAND = dict(hip=(12.6, 28.8), sh=(22.0, 32.0), hd=(27.6, 35.4), hdeg=38, nh=(12.8, 43.0), fh=(17.0, 42.4), nf=(24.8, 47), ff=(21.4, 47),
                toes=(26, 0, 20, 0), sway=0.6, tail=1.5, sag=-0.8, slabs=((0, -1.2, -6), (0, -1.0, -2), (0.4, -0.4, 4)))
    # Two frames to be off in, longer than it ever is again; then the gallop, over and over.
    off = ((-7, 20, 2, 20, S[2]), (-6, 27, 1, 27, H[2]), (-7, 34, 0, 34, S[1]), (16, 15, 23, 14, M[2]))
    charge = [brute(**between(PUSH, PUSH, 0, hip=(8.6, 32.0), sh=(22.6, 29.6), hd=(33.0, 31.6), hdeg=31, nh=(1.6, 46.4), fh=(5.0, 46),
                              nf=(36.0, 42.4), ff=(39.6, 44.0), toes=(40, -10, 44, -10), tail=4, squash=0.1,
                              slabs=((-2.0, 0.4, 2), (-3.0, 0.6, 2), (-4.0, 1.0, -8)), fx=rush(0, off), **lo)),
              brute(**between(REACH, LAND, 0.4, hip=(10.4, 30.6), sh=(22.6, 30.6), hd=(30.8, 33.6), slabs=((-1.0, -0.6, -2), (-1.6, -0.8, 0), (-2.4, -0.6, -4)),
                              fx=rush(1, off[:3]), **lo)),
              brute(**dict(LAND, fx=rush(2)), **lo),
              brute(**between(GATHER, GATHER, 0, fx=rush(3), **lo)),
              brute(**between(GATHER, PUSH, 0.55, fx=rush(4), **lo)),
              brute(**dict(PUSH, fx=rush(5)), **lo),
              brute(**dict(REACH, fx=rush(0)), **lo),
              brute(**between(REACH, LAND, 0.5, fx=rush(1), **lo))]
    # Out of breath: it sits back on its haunches and ploughs, the roof slides up its neck and slams home again.
    SKID = dict(hip=(14.0, 35.0), sh=(22.4, 29.0), hd=(29.8, 30.0), hdeg=-4, nh=(16.6, 47), fh=(20.0, 47), nf=(33.0, 47), ff=(36.6, 47),
                toes=(-10, -16, -10, -16), sway=-1.6, jaw=1.6, ear=-1.0, tail=3.0)
    plough = lambda n: dust(("p", 47.0, 44.6, 2.6 * n), ("p", 51.0, 45.4, 1.8 * n), ("p", 27.0, 45.4, 1.8 * n), ("c", 48, 37, 2, 3))
    recover = [brute(**dict(SKID, slabs=((1.0, -1.6, 6), (2.0, -2.4, 10), (3.4, -2.6, 16)), fx=plough(1.0))),
               brute(**dict(SKID, hd=(30.4, 31.4), hdeg=2, slabs=((1.6, -1.0, 8), (2.6, -1.4, 10), (4.0, -1.0, 20)), fx=plough(1.1))),
               brute(**between(SKID, {}, 0.3, hd=(31.6, 34.0), hdeg=14, slabs=((0.6, -0.4, 2), (1.0, -0.6, 4), (2.0, -0.6, 10)), fx=plough(0.7))),
               brute(**between(SKID, {}, 0.6, hd=(32.6, 36.0), hdeg=18, jaw=1.8, eye="shut", slabs=((-0.6, 0.2, -2), (-1.0, 0.2, -2), (-1.2, 0.6, -4)),
                               fx=dust(("p", 49.0, 45.6, 1.5)))),
               brute(**between(SKID, {}, 0.85, hd=(33.0, 34.8), hdeg=13, jaw=1.2, sag=0.6)),
               brute(hd=(33.4, 33.4), hdeg=9, jaw=0.4, sag=0.4, sway=0.4)]
    # Into the wall: everything it carries goes on. Then it stands there.
    crash = [brute(hip=(15.4, 30.0), sh=(25.4, 31.0), hd=(30.6, 33.6), hdeg=-10, nf=(29.0, 47), ff=(33.6, 47), nh=(13.0, 42), fh=(18.0, 41),
                   toes=(40, 0, 44, 0), eye="shut", jaw=0.8, sway=-3.0, squash=-0.06, tail=-2.0,
                   slabs=((3.0, -3.0, 14), (4.0, -4.4, 12), (5.0, -4.4, 22)),
                   fx=dust(("c", 45, 20, 2, 3), ("c", 42, 14, 2, 2), ("c", 47, 28, 2, 4), ("p", 46.6, 34.0, 2.4), ("p", 44.0, 45.0, 2.0))),
             brute(hip=(13.0, 32.0), sh=(22.6, 27.0), hd=(29.4, 27.4), hdeg=-24, nf=(26.6, 46), ff=(31.6, 47), nh=(8.6, 47), fh=(16.0, 47),
                   toes=(0, 14, 0, 0), eye="daze", jaw=2.2, sway=2.0, tail=2.0, ear=2.4,
                   slabs=((0.0, -4.0, -10), (-0.6, -5.4, -8), (0.0, -5.0, -14)),
                   fx=dust(("c", 49, 24, 2, 3), ("c", 44, 19, 2, 2), ("c", 50, 36, 2, 3), ("p", 47.6, 44.6, 2.4))),
             brute(hip=(12.4, 34.4), sh=(22.4, 32.6), hd=(30.0, 38.6), hdeg=26, nf=(27.4, 47), ff=(33.4, 47), nh=(7.6, 47), fh=(17.6, 47),
                   eye="daze", jaw=2.0, sag=1.4, sway=1.6, squash=0.1, ear=2.4, slabs=((0, 0.6, 2), (0, 1.0, 2), (0, 1.4, 8)),
                   fx=dust(("c", 46, 45, 2, 3), ("c", 51, 45, 2, 2), ("p", 5.0, 45.4, 1.8)))]
    stun = []
    for i in range(6):
        u = i / 6
        x, y, dg = 32.2 + 1.5 * K.sin(2 * math.pi * u), 35.6 - 1.1 * K.sin(2 * math.pi * u), 10 - 10 * K.sin(2 * math.pi * u)

        def ring(s, u=u):
            pos = [(34.0 + 9.0 * K.cos(q), 14.6 + 3.2 * K.sin(q), K.sin(q))
                   for q in (2 * math.pi * ((k + u) / 3) for k in range(3))]
            for px, py, z in sorted(pos, key=lambda q: q[2]):
                star(s, px, py, z > -0.35)
        lean = 0.6 + 0.6 * K.sin(2 * math.pi * (u - 0.12))
        late = K.sin(2 * math.pi * (u - 0.25))
        stun.append(brute(hip=(12.6 + lean * 0.5, 33.6), sh=(22.8 + lean, 30.4 - 0.5 * late), hd=(x, y), hdeg=dg,
                          nf=(27.4, 47), ff=(33.4, 47), nh=(7.6, 47), fh=(17.6, 47), eye="daze", jaw=1.8, sag=0.8,
                          sway=-1.3 * late, ear=2.4, slabs=((0, 0, late * 2), (0, 0.4, -late * 3), (0, 0.4, -late * 6)), fx=ring))
    shake = [brute(hip=(12.8, 33.0), sh=(23.4, 31.0), hd=(32.0, 37.4), hdeg=22, eye="shut", jaw=0.8, ear=2.0, sag=0.6)]
    for w in (1, -1, 0.7):
        shake.append(brute(hip=(13.0, 32.0), sh=(24.0 + w * 0.6, 29.0), hd=(32.8 + w * 1.4, 32.4), hdeg=6 + 14 * w, eye="shut", ear=-w * 2, sway=-w * 2.4,
                           tail=w * 2, slabs=((0, 0, w * 4), (-w * 0.6, -0.8, -w * 5), (-w * 1.0, -1.2, w * 6))))
    shake.append(brute(hd=(33.4, 31.6), hdeg=3, slabs=((0, 0, 0), (0, 0.2, 0), (0, 0.2, 3)), fx=dust(("p", 46.4, 36.0, 1.6))))
    # No blow moves it far, but the roof rattles.
    flinch = [brute(hip=(12.4, 32.6), sh=(22.4, 26.8), hd=(30.6, 28.6), hdeg=-15, nf=(27.0, 45.6), ff=(31.6, 47), nh=(8.6, 47),
                    fh=(15.0, 47), toes=(0, 12, 0, 0), eye="shut", jaw=1.4, ear=2.0, sway=2.0, tail=2.5,
                    slabs=((-0.6, -1.4, -8), (-0.8, -2.2, -6), (-1.0, -2.6, -10))),
              brute(hip=(12.8, 32.0), sh=(23.2, 28.2), hd=(31.6, 31.0), hdeg=-4, eye="shut", jaw=0.6, ear=1.4, sway=0.6, tail=1.0,
                    slabs=((0.0, -0.6, 4), (0.2, -0.6, 6), (0.4, -0.8, 6))),
              brute(sh=(24.6, 29.0), hd=(33.8, 33.6), hdeg=11, sway=-0.4, slabs=((0, 0.2, -2), (0, 0.3, -2), (0, 0.4, -3)))]
    return {"idle": still, "idle_look": idle_look, "walk": walk, "walk_look": walk_look, "turn": turn, "notice": notice,
            "windup": windup, "charge": charge, "recover": recover, "stun": crash + stun, "shake": shake, "flinch": flinch,
            "death": deaths()}


ENEMIES = {"stonehorn": frames}
