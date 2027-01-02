"""Reelhook (56x48): a squat line-thrower under overlapping sandstone plates, with a big rope drum on
its back, a jaw like a trap and one long arm that throws a steel hook. Plus the hook in flight.

A pose is a body centre and tilt, a head (point, angle, how far the jaws gape), the arm (elbow and
hand), four foot targets and the drum (how much rope is on it, how far it has turned).
Most of the body stays on the middle tones: lantern light close by lifts them all.

How it moves: it is an angler. It has a great deal of patience and one very quick wrist; the body sits, the arm works, and
the drum on its back rattles on a little after everything else has stopped.

Poses are written in the pixels of a 40x40 cell with the floor under row 39; the sheet's has 8 px more on either side
and above.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw import gale_kit as G
from redraw.foe_kit import mirrored, mix, streaks

WIDE, TALL = 56, 48
OX, OY = 8, 8
GROUND = 39         # first row below the feet; the outline lies on it
Z, PIVOT = 0.86, (19.0, 39.0)
H = K.ramp("221630", "3c2a40", "5a4050", "7c5c60", "a07c70", "c8a88c")     # dusky hide under the plates
S, B, L, W = G.SAND, K.BONE, G.ROPE, K.LEATHER
E = K.EMBER[:5] + [K.hx("fff09e")]      # lightest tone still yellow enough for the glow overlay


class Canvas(K.Spr):
    """Shapes come in pose units and are rasterised `Z` times as big around `PIVOT`; `rect` and `px`
    stay in cell pixels (eyes keep their size)."""

    def __init__(self):
        super().__init__(WIDE, TALL)

    def at(self, x, y):
        return OX + PIVOT[0] + (x - PIVOT[0]) * Z, OY + PIVOT[1] + (y - PIVOT[1]) * Z

    def blob(self, pts, closed=True):
        return super().blob([self.at(*q) for q in pts], closed)

    def poly(self, pts):
        return super().poly([self.at(*q) for q in pts])

    def ell(self, cx, cy, rx, ry, deg=0.0):
        return super().ell(*self.at(cx, cy), rx * Z, ry * Z, deg)

    def limb(self, pts, r0, r1=None):
        r1 = r0 if r1 is None else r1
        return super().limb([self.at(*q) for q in pts], max(r0 * Z, 0.7), max(r1 * Z, 0.55))

    def line(self, *pts):
        return super().line(*[self.at(*q) for q in pts])


class At:
    """A local frame: origin, tilt (clockwise degrees), scale."""

    def __init__(self, x, y, deg=0.0, sx=1.0, sy=1.0):
        self.o, self.deg, self.sx, self.sy = (x, y), deg, sx, sy

    def __call__(self, *pts):
        return K.xform(pts, self.o, self.deg, self.sx, self.sy)

    def one(self, x, y):
        return self((x, y))[0]


def rope(s, pts):
    """One pixel of rope between ink edges."""
    m = s.line(*K.spline(pts, closed=False, steps=5))
    s.put(R.dilate(m) & ~m & ~s.alpha, K.INK)
    s.put(m, L[4])


def hook(s, at, deg):
    """The steel hook: ring at `at`, shank along the angle, a deep barbed bend."""
    p = At(*at, deg)
    m = s.limb(p((0, 0), (0.2, 4.6), (1.6, 7.0), (4.2, 7.0), (5.6, 4.6)), 1.2, 1.0)
    m |= s.poly(p((4.4, 5.0), (5.4, 1.6), (7.0, 5.2)))
    G.add(s, m, K.INK)
    s.put(m, K.STEEL[4])
    s.put(m & ~R.shift(m, 0, -1), K.STEEL[3])


def drum(s, at, full=1.0, turn=0, deg=0.0):
    """The reel: a wooden spool on a cross axle, rope wound between two flanges. `full`: how much
    rope is on it, `turn`: pixels the winding has run on."""
    p = At(*at, deg, 0.8, 0.74)
    core = s.poly(p((-4.6, -2.6), (4.6, -2.6), (4.6, 2.6), (-4.6, 2.6)))
    h = 2.6 + 3.4 * full
    coil = s.blob(p((-4.8, -h + 1.0), (-2.4, -h), (2.4, -h), (4.8, -h + 1.0), (4.8, h - 1.0), (2.4, h), (-2.4, h),
                    (-4.8, h - 1.0)))
    G.add(s, core | coil, K.INK)
    s.put(core, W[1])
    s.put(coil, L[3])
    s.put(coil & s.poly(p((-6, h * 0.3), (6, h * 0.3), (6, 9), (-6, 9))), L[2])
    s.put(coil & s.poly(p((-6, -9), (6, -9), (6, -h * 0.55), (-6, -h * 0.55))), L[4])
    for k in range(-3, 4):
        x = k * 4.4 + turn * 1.45
        s.put(s.line(*p((x + 0.7, -h - 1), (x - 0.7, h + 1))) & coil, L[1])
    for x in (-6.2, 6.2):
        m = s.poly(p((x - 1.45, -7.4), (x + 1.45, -7.4), (x + 1.45, 7.4), (x - 1.45, 7.4)))
        G.add(s, m, K.INK)
        s.put(m, W[2])
        s.put(m & s.poly(p((x - 3, -9), (x + 3, -9), (x + 3, -3.4), (x - 3, -3.4))), W[3])
        s.put(m & s.poly(p((x - 3, 3.4), (x + 3, 3.4), (x + 3, 9), (x - 3, 9))), W[1])


def leg(s, hip, foot, near):
    """A stump of hide and a broad stone-shod foot."""
    x, y = foot
    m = s.limb([hip, (x - 0.4, y - 3.0)], 3.2, 2.6)
    G.add(s, m, H[0])
    s.put(m, H[2 if near else 1])
    f = s.poly([(x - 3.4, y), (x - 3.2, y - 3.0), (x + 1.2, y - 3.8), (x + 4.4, y - 1.6), (x + 4.6, y)])
    G.add(s, f, K.INK if near else H[0])
    s.put(f, S[2 if near else 1])
    if near:
        s.put(f & ~R.shift(f, 0, 1), S[3])


def trunk(s, p):
    m = s.blob(p((-9.4, 1.0), (-8.0, -5.0), (-3.0, -8.0), (3.6, -7.4), (8.0, -3.0), (8.8, 3.0), (6.0, 6.8), (-1.0, 7.8),
                 (-7.4, 6.4)))
    G.add(s, m, K.INK)
    s.put(m, H[2])
    s.put(m & s.poly(p((-12, 3.8), (12, 4.2), (12, 12), (-12, 12))), H[1])


PLATE = ((-5.2, 3.6), (-5.4, -0.6), (-2.6, -3.8), (2.6, -3.6), (5.0, -0.2), (4.8, 3.2), (2.6, 4.6), (0.4, 3.6),
         (-2.0, 5.0))


def plate(s, at, deg, sx=1.0, sy=1.0):
    """One chipped shell plate: lit top plane, mid face, dark foot."""
    p = At(*at, deg, sx, sy)
    m = s.poly(p(*PLATE))
    G.add(s, m, S[0])
    s.put(m, S[3])
    s.put(m & s.poly(p((-7, 0.8), (0, 1.4), (7, 0.2), (7, 7), (-7, 7))), S[2])
    s.put(m & s.poly(p((-2.6, -5), (3.4, -5), (2.0, -2.6), (-2.6, -2.4))), S[4])


def plates(s, p, lift=0.0):
    for x, y, d, sx, sy in ((-6.6, 0.6, -38, 0.9, 0.95), (-1.6, -2.6 - lift, -8, 1.0, 1.05),
                            (4.0, -1.6 - lift * 1.4, 22, 0.9, 1.0)):
        plate(s, p.one(x, y), p.deg + d, sx, sy)


def head(s, at, deg, gape=0.0, eye="open", bared=False):
    """Broad trap jaw. `at` is the hinge at the back; `gape` in degrees splits up and down, `bared`
    shows the clenched teeth."""
    big = 0.9 + gape * 0.002
    up, lo = At(*at, deg - gape * 0.62, big, big), At(*at, deg + gape * 0.38, big, big)
    wide = gape > 4
    if wide:            # the throat between the jaws
        m = s.poly([up.one(-1, 0), up.one(8.4, 1.0), lo.one(8.0, 3.0), lo.one(-1, 2.4)])
        G.add(s, m, K.INK)
        s.put(m, K.CRIMSON[1])
        s.put(m & s.ell(*lo.one(3.4, 2.0), 3.2, 1.8), K.CRIMSON[2])
    j = s.blob(lo((-3.6, 0.6), (3.0, 1.8), (10.6, 1.4), (12.2, 3.4), (10.2, 6.4), (4.0, 7.4), (-2.0, 5.4)))
    G.add(s, j, K.INK)
    s.put(j, S[2])
    s.put(j & s.poly(lo((-5, 4.8), (4, 5.6), (14, 4.2), (14, 12), (-5, 12))), S[1])
    fangs = ((3.0, 2.0, 2.2), (6.4, 2.0, 2.6), (10.0, 1.8, 3.6))
    for x, y, h in fangs if gape > 40 else fangs[2:]:
        t = s.poly(lo((x - 1.4, y + 0.6), (x + 0.2, y - h), (x + 1.4, y + 0.4)))
        s.put(R.dilate(t) & ~t & ~s.alpha, K.INK)
        s.put(t, B[4])
    u = s.poly(up((-5.0, 1.0), (-5.2, -3.4), (-2.4, -6.4), (2.6, -7.2), (7.0, -5.4), (10.6, -2.8), (11.6, 0.0),
                  (10.0, 1.4),
                  (3.0, 1.6), (-2.0, 2.4)))
    G.add(s, u, K.INK)
    s.put(u, S[3])
    s.put(u & s.poly(up((-1.4, -9), (3.4, -9), (8.4, -5.0), (5.6, -4.2), (2.6, -5.4), (-1.4, -4.8))), S[4])
    s.put(u & s.poly(up((-7, -0.8), (4, -0.4), (13, -0.6), (13, 4), (-7, 4))), S[2])
    if wide:
        for x, h in ((9.4, 3.8), (6.0, 2.8), (2.8, 2.2)):
            s.put(s.poly(up((x - 1.3, 0.8), (x + 0.4, 1.0 + h), (x + 1.3, 0.6))), B[4])
    if bared:
        s.put(s.limb(up((4.6, 1.8), (10.6, 1.2)), 1.3), K.INK)
        for k, x in enumerate((5.4, 7.9, 10.4)):
            s.put(s.poly(up((x - 1.2, 0.4 + k % 2 * 2.6), (x + 0.1, 3.0 - k % 2 * 2.6),
                            (x + 1.3, 0.4 + k % 2 * 2.6))), B[4])
    s.put(s.px(s.at(*up.one(9.0, -2.0))), S[0])
    x, y = (int(math.floor(v + 0.5)) for v in s.at(*up.one(3.4, -2.8)))
    if eye in ("open", "hot"):
        s.put(s.rect(x - 2, y - 1, x + 2, y + 1), K.INK)
        s.put(s.rect(x - 1, y, x + 1, y + 1), E[3])
        s.put(s.rect(x, y, x + 1, y), E[4])
        if eye == "hot":
            s.put(s.rect(x - 1, y - 1, x + 2, y + 1), E[4])
            s.put(s.rect(x, y, x + 1, y), E[5])
    elif eye == "tired":
        s.put(s.rect(x - 1, y, x + 2, y), K.INK)
        s.put(s.rect(x, y + 1, x + 1, y + 1), E[2])
    else:
        s.put(s.px((x - 1, y - 1), (x, y), (x + 1, y + 1), (x + 1, y - 1), (x - 1, y + 1)), K.INK)


def arm(s, sh, elbow, hand):
    """Long hide arm, a rose wrap at the wrist, a heavy stone fist."""
    m = s.limb([sh, elbow], 2.9, 2.2) | s.limb([elbow, hand], 2.2, 1.9)
    G.add(s, m, K.INK)
    s.put(m, H[3])
    s.put(m & ~R.shift(m, 0, -2), H[2])
    d = math.hypot(hand[0] - elbow[0], hand[1] - elbow[1]) or 1.0
    ux, uy = (hand[0] - elbow[0]) / d, (hand[1] - elbow[1]) / d
    w = s.limb([(hand[0] - ux * 5.0, hand[1] - uy * 5.0), (hand[0] - ux * 2.4, hand[1] - uy * 2.4)], 2.4)
    G.add(s, w, G.ROSE[0])
    s.put(w, G.ROSE[3])
    s.put(w & ~R.shift(w, 0, -2), G.ROSE[2])
    f = s.ell(*hand, 2.9, 2.7)
    G.add(s, f, K.INK)
    s.put(f, S[3])
    s.put(f & ~R.shift(f, 0, -2), S[2])


def beast(at=(17.6, 29.0), deg=0.0, hd=(6.0, -2.4), hdeg=0.0, gape=0.0, eye="open", elbow=(1.4, 5.8), hand=(6.4, 7.4),
          reel=(-4.0, -12.4), full=1.0, turn=0, rdeg=0.0, near=(11.0, 23.0), far=(16.0, 27.0), lifts=(0, 0, 0, 0),
          lift=0.0,
          line=None, claw=None, bared=False, fx=()):
    """hd, elbow, hand, reel: offsets from the body centre. line: rope points, claw: (point, angle)."""
    s = Canvas()
    p = At(*at, deg)
    q = lambda v: (at[0] + v[0], at[1] + v[1])
    gy = GROUND - 0.01
    leg(s, p.one(-3.0, 4.0), (far[0], gy - lifts[2]), False)
    leg(s, p.one(6.0, 4.0), (far[1], gy - lifts[3]), False)
    drum(s, q(reel), full, turn, deg * 0.6 + rdeg)
    trunk(s, p)
    leg(s, p.one(-5.0, 4.0), (near[0], gy - lifts[0]), True)
    leg(s, p.one(4.0, 4.4), (near[1], gy - lifts[1]), True)
    plates(s, p, lift)
    if line:
        rope(s, line)
    head(s, q(hd), hdeg, gape, eye, bared)
    if claw:
        hook(s, *claw)
    arm(s, p.one(1.0, 0.4), q(elbow), q(hand))
    for f in fx:
        f(s)
    return s


def whirl(x, y, rx, ry, a0, a1, tone=4):
    """The arc the hook has just been along."""
    def fx(s):
        pts = [(x + rx * K.cos(math.radians(a0 + (a1 - a0) * k / 8)), y + ry * K.sin(math.radians(a0 + (a1 - a0) * k / 8))) for k in range(9)]
        s.put(s.line(*pts) & ~s.alpha, K.STEEL[tone])
        s.put(s.line(*pts[3:]) & ~s.alpha, K.STEEL[max(2, tone - 1)])
    return fx


def puffs(*at):
    """Grit off the floor."""
    def fx(s):
        for x, y, q in at:
            m = s.blob([(x - q, y + q * 0.7), (x - q * 0.8, y - q * 0.3), (x, y - q), (x + q * 0.8, y - q * 0.4), (x + q, y + q * 0.7)]) & ~s.alpha
            s.put(m, S[2])
            s.put(m & ~R.shift(m, 0, 1), S[3])
    return fx


REST = dict(at=(17.6, 29.0), deg=0.0, hd=(6.0, -2.4), hdeg=0.0, gape=0.0, elbow=(1.4, 5.8), hand=(6.4, 7.4), reel=(-4.0, -12.4), full=1.0, rdeg=0.0,
            near=(11.0, 23.0), far=(16.0, 27.0), lifts=(0, 0, 0, 0), lift=0.0)


def between(a, b, t, **more):
    """A pose `t` of the way from one to another; what `more` says holds as it is."""
    a, b = dict(REST, **a), dict(REST, **b)
    out = {k: mix(a[k], b[k], t) for k in REST}
    out.update(more)
    return beast(**out)


def resting(dy=0.0, dh=0.0, swing=0.0, **kw):
    """The hook hangs from the fist, just off the floor."""
    x, y = kw.pop("at", (17.6, 29.0))
    a = dict(at=(x, y + dy), hd=(6.0, -2.4 + dh), claw=((x + 8.6 + swing, y + 6.0 + dy * 0.5), -64 + swing * 6))
    a.update(kw)
    return beast(**a)


def step(u, reach=4.2, lift=4.0):
    """Foot offset at phase u: planted for 60 % of the cycle."""
    u %= 1.0
    if u < 0.6:
        return reach * (1 - 2 * u / 0.6), 0.0
    v = (u - 0.6) / 0.4
    return -reach + 2 * reach * v, lift * K.sin(math.pi * v)


def walk_frame(i, n=8):
    u = i / n
    st = [step(u + o) for o in (0.0, 0.5, 0.5, 0.0)]
    home = (11.0, 23.0, 16.0, 27.0)
    x = [home[k] + st[k][0] for k in range(4)]
    bob = K.cos(4 * math.pi * (u - 0.1)) * 0.7
    return resting(dy=bob, dh=K.cos(4 * math.pi * (u - 0.27)) * 0.6, swing=K.wave(i, n, 0.2), near=x[:2], far=x[2:],
                   lifts=[q[1] for q in st], reel=(-4.0 + K.wave(i, n, 0.1, 0.6), -12.4 - bob * 0.4), rdeg=3 * bob)


def floor_hook(s, x, deg=-90):
    hook(s, (x, 36.0), deg)


def mound(s, top, x0=4, x1=36):
    """The hide sinking into itself."""
    m = s.blob([(x0, 40), (x0 + 1, 39 - top * 0.5), (x0 + 8, 39 - top), (22, 39 - top), (x1 - 5, 39 - top * 0.6),
                (x1, 40)])
    m &= s.rect(1, 0, WIDE - 2, GROUND + OY - 1)
    G.add(s, m, K.INK)
    s.put(m, H[1])
    s.put(m & ~R.shift(m, 0, 3), H[2])


def deaths():
    """The line runs out. The drum spins itself empty while it goes down, and the bare spool rolls off and falls over."""
    a = beast(at=(16.6, 28.6), deg=-14, hd=(6.0, -4.4), hdeg=-24, gape=30, eye="x", elbow=(7.4, 2.0), hand=(13.4, 1.0), reel=(-5.0, -15.6), rdeg=-14, near=(10.0, 23.6), lift=1.4,
              claw=((30.6, 31.0), -64))
    a2 = beast(at=(16.0, 29.0), deg=-20, hd=(5.6, -5.0), hdeg=-34, gape=44, eye="x", elbow=(4.0, -6.0), hand=(8.6, -13.0), reel=(-6.0, -15.6), rdeg=-20, near=(9.0, 23.0), lift=1.6, full=0.75, turn=1,
               line=[(9, 9), (4, 0), (14, -4), (22, 2), (17, 8), (26, 10), (31, 4)], claw=((31, 4), -120))
    b = beast(at=(18.0, 32.0), deg=0, hd=(6.0, -0.8), hdeg=8, gape=18, eye="x", elbow=(6.0, 3.0), hand=(13.4, 1.4), reel=(-6.4, -18.4), rdeg=-40, lift=2.0, near=(10.0, 26.0), far=(15.0, 29.0), full=0.45,
              line=[(10, 15), (16, 4), (24, 8), (18, 14), (27, 18), (35, 12), (38, 22)])
    b2 = beast(at=(18.6, 33.6), deg=8, hd=(6.0, -0.6), hdeg=14, gape=8, eye="x", elbow=(6.0, 4.0), hand=(13.4, 3.4), reel=(-9.4, -14.0), rdeg=-70, lift=2.0, near=(10.0, 26.0), far=(15.0, 29.0), full=0.2, turn=1,
               line=[(8, 21), (14, 15), (21, 20), (27, 16), (33, 24), (36, 34)], fx=(puffs((36, 37, 2.2)),))
    out = [a, a2, b, b2]
    for k, (dx, dy, dg) in enumerate(((6.4, 31.0, -100), (1.4, 33.4, -190), (-1.6, 33.6, -230), (-2.4, 34.6, -268), (-2.4, 34.6, -270))):
        c = Canvas()
        drum(c, (dx, dy), 0.0, k, dg)
        mound(c, (10, 8, 6.6, 6, 6)[k], 7)
        plate(c, (20.4, (28.0, 30.4, 31.4, 31.4, 31.4)[k]), (2, 12, 8, 8, 8)[k], 1.0, 1.0)
        head(c, (23.4, (33.0, 34.2, 34.0, 34.0, 34.0)[k]), (16, 10, 12, 12, 12)[k], (4.0, 2.0, 0, 0, 0)[k], "x")
        plate(c, (16.6, 35.0), -14, 0.95, 0.9)
        y = (4, 1.6, 0, 0, 0)[k]
        rope(c, [(dx + 5, 38 - y), (13, 35 - y * 2), (18, 38 - y), (24, 36 - y * 1.6), (30, 38), (35, 37 - y), (38, 38)])
        if k < 2:
            puffs((dx - 4, 37.4, 2.4 - k), (34, 37.6, 1.6))(c)
        out.append(clip(c))
    return out


def clip(s):
    """Nothing below the floor; its row carries the outline."""
    s.put(s.alpha & s.rect(0, GROUND + OY, WIDE, GROUND + OY), K.INK)
    return s


def tidy(s):
    """A lone pixel (no neighbour of its colour) takes the commonest colour around it; ink and the
    glowing eye stay."""
    keep = {tuple(K.INK)} | {tuple(c) for c in E}
    src = s.rgba.copy()
    for y in range(1, TALL - 1):
        for x in range(1, WIDE - 1):
            c = tuple(src[y, x])
            if not c[3] or c in keep:
                continue
            near = [tuple(q) for q in src[y - 1:y + 2, x - 1:x + 2].reshape(-1, 4)]
            if near.count(c) == 1:
                near = [q for q in near if q[3] and q not in keep and q != c]
                if near:
                    s.rgba[y, x] = max(sorted(set(near)), key=near.count)
    return s


def frames():
    idle = [resting(), resting(dy=0.3, dh=0.2, swing=0.3), resting(dy=0.7, dh=0.5, swing=0.2), resting(dy=1.0, dh=0.6, swing=-0.4, lift=0.3), resting(dy=0.7, dh=0.3, swing=-0.5, lift=0.2),
            resting(dy=0.3, dh=0.0, swing=0.0)]
    # It takes the hook up to its eye, tries the point with its tongue out, and gives the drum a quarter turn.
    UPTO = dict(at=(17.4, 29.4), deg=-3, hd=(5.0, -1.0), hdeg=-4, elbow=(6.6, 2.4), hand=(14.4, -1.6))
    idle_look = [resting(dy=0.5, dh=0.4, swing=0.6), between({}, UPTO, 0.5, claw=((29.4, 31.0), -50)), between(UPTO, UPTO, 0, claw=((32.4, 24.6), -30)),
                 between(UPTO, UPTO, 0, hand=(14.6, -3.4), hdeg=-8, gape=8, claw=((33.0, 23.0), -10), eye="tired"), between(UPTO, UPTO, 0, hand=(14.2, -3.0), hdeg=-4, gape=12, claw=((32.6, 23.4), -20)),
                 between(UPTO, {}, 0.5, claw=((29.4, 31.0), -50)), resting(dy=0.4, dh=0.8, reel=(-4.0, -13.0), rdeg=-8, turn=1), resting(dy=0.8, dh=0.4, reel=(-4.0, -12.0), rdeg=6, turn=2),
                 resting(dy=0.2, dh=0.0, rdeg=-2, turn=3, swing=-0.4)]
    turn = [mirrored(resting(at=(18.0, 29.6), hd=(4.4, -1.2), hdeg=8, swing=-1.0, elbow=(0.4, 5.6), hand=(4.0, 7.0), near=(12.0, 22.0)), 28),
            mirrored(beast(at=(18.4, 30.0), hd=(1.6, -1.0), hdeg=10, eye="tired", elbow=(-1.0, 5.0), hand=(1.4, 7.6), near=(14.0, 21.0), far=(17.0, 24.0), lifts=(2, 0, 0, 2), reel=(-1.6, -12.0)), 28),
            beast(at=(18.4, 30.0), hd=(2.6, -1.4), hdeg=4, elbow=(0.0, 5.6), hand=(3.4, 7.8), near=(14.0, 21.0), far=(17.0, 24.0), lifts=(0, 2, 2, 0), reel=(-2.4, -12.0), rdeg=8, claw=((23.0, 36.0), -70)),
            resting(at=(17.2, 29.2), dh=0.6, hd=(6.6, -2.0), hdeg=5, swing=1.4, rdeg=-9, reel=(-5.0, -12.2))]
    notice = [resting(dy=1.2, dh=1.2, hdeg=8, eye="tired"), resting(at=(16.8, 28.6), deg=-8, hd=(5.8, -5.0), hdeg=-16, gape=10, reel=(-5.0, -14.0), rdeg=-10, lift=1.4, swing=1.2),
              resting(at=(17.0, 28.8), deg=-6, hd=(6.0, -4.4), hdeg=-12, gape=6, reel=(-4.4, -12.4), rdeg=8, lift=0.8, swing=-0.8), resting(dy=0.5, dh=0.6, hdeg=3, rdeg=-4, swing=0.5)]
    DROP = dict(at=(18.0, 29.6), deg=4, hd=(6.0, -1.6), elbow=(-5.0, 2.0), hand=(-11.4, 0.0))
    OVER = dict(at=(17.6, 29.4), deg=-4, hd=(6.0, -2.4), elbow=(-6.0, -6.0), hand=(-11.0, -12.0), full=0.7)
    HIGH = dict(at=(17.0, 29.4), deg=-10, hd=(6.4, -2.0), hdeg=-4, elbow=(-7.0, -8.0), hand=(-10.4, -16.6), reel=(-1.6, -12.4), full=0.3, near=(10.0, 24.0))
    # Down and back, up, and round and round over its head, each round wider than the last.
    windup = [between({}, DROP, 0.5, claw=((16.0, 36.0), -20)), between(DROP, DROP, 0, turn=1, claw=((6.4, 30.4), 16)),
              between(OVER, OVER, 0, turn=2, line=[(6.6, 15), (4.6, 12), (6, 9)], claw=((6.6, 9.0), -80), fx=(whirl(12, 20, 15, 14, 130, 215),)),
              between(HIGH, HIGH, 0, turn=0, line=[(7, 11), (11, 7), (18, 8)], claw=((19.6, 8.6), -80), fx=(whirl(10, 7, 12, 4.6, 180, 340),)),
              between(HIGH, HIGH, 0, hand=(-10.0, -17.0), full=0.25, turn=1, line=[(7, 11), (3, 13), (-0.6, 11)], claw=((-1.4, 10.6), 80), eye="hot", fx=(whirl(10, 9, 14, 5, 0, 150),)),
              between(HIGH, HIGH, 0, hand=(-10.4, -17.0), full=0.2, turn=2, line=[(7, 11), (13, 5), (23, 7)], claw=((24.6, 7.4), -84), eye="hot", fx=(whirl(10, 8, 17, 6, 190, 345, 5),)),
              between(HIGH, HIGH, 0, at=(15.8, 30.0), deg=-15, hd=(6.6, -2.4), hdeg=-9, gape=8, hand=(-11.4, -15.4), elbow=(-8.4, -6.0), full=0.15, turn=1, line=[(4, 13), (1, 10), (-0.6, 5)], claw=((-1.0, 4.0), 140),
                      near=(8.6, 24.0), eye="hot", fx=(whirl(9, 9, 15, 7, 0, 205, 5),))]
    THROWN = dict(at=(20.0, 29.2), deg=7, hd=(5.6, 0.6), hdeg=6, elbow=(8.4, -4.0), hand=(17.4, -2.4), full=0.05, near=(9.0, 26.0))
    R0 = dict(at=(17.0, 29.6), deg=-4, hd=(5.4, 1.0), hdeg=6, elbow=(7.4, -6.6), hand=(15.0, -4.8), full=0.35, near=(10.0, 24.4))
    R1 = dict(at=(15.8, 30.0), deg=-9, hd=(5.4, 1.0), hdeg=3, elbow=(5.4, -7.0), hand=(12.6, -5.2), full=0.65, near=(10.0, 24.4))
    # Out it goes with the whole body behind it; then hand over hand, and the drum runs.
    reel = [between(THROWN, THROWN, 0, eye="hot", line=[(15, 15), (26, 21), (38, 24), (46, 25)], fx=(whirl(18, 24, 21, 20, 225, 320, 5), puffs((2, 37, 2.0)))),
            between(THROWN, R0, 0.5, eye="hot", turn=1, line=[(14.5, 14), (24, 18), (35, 25), (46, 25)]), between(R0, R0, 0, turn=2, line=[(14, 14), (22, 17), (32, 24.6), (46, 25)]),
            between(R1, R1, 0, full=0.55, turn=3, line=[(13, 14), (20, 17), (28, 24.8), (46, 25)], rdeg=4), between(R0, R0, 0, full=0.7, turn=1, hdeg=2, line=[(14, 14), (22, 17), (32, 24.6), (46, 25.4)], rdeg=-4),
            between(R1, R1, 0, full=0.9, turn=2, hdeg=-2, gape=10, line=[(13, 14), (20, 17), (28, 24.8), (42, 26)], claw=((40.6, 24.6), -150), rdeg=6)]
    back = dict(elbow=(-4.6, 5.0), hand=(-9.0, 7.0))
    B0 = dict(at=(16.6, 29.4), hd=(5.0, -2.0), hdeg=-4, gape=26, **back)
    B1 = dict(at=(15.8, 30.0), deg=-4, hd=(5.0, -0.8), hdeg=-10, gape=62, near=(10.0, 22.4), **back)
    B2 = dict(at=(15.4, 30.4), deg=-8, hd=(5.0, 0.2), hdeg=-20, gape=88, near=(10.0, 22.0), far=(14, 26), reel=(-4.8, -12.0), **back)
    snap = [between({}, B0, 0.6, gape=8), beast(**B0), beast(**B1), beast(eye="hot", **B2),
            between(B2, B2, 0, at=(14.2, 30.8), deg=-11, hd=(4.6, 0.6), hdeg=-24, gape=100, eye="hot", rdeg=-5)]
    LUNGE = dict(elbow=(-6.0, 2.0), hand=(-10.4, -1.6), far=(17.0, 30.0))
    rush = lambda s: streaks(s, *[(*s.at(x0, y), *s.at(x1, y), c) for x0, x1, y, c in ((-4, 5, 24, S[2]), (-6, 2, 29, H[2]), (-3, 6, 33, H[1]))])  # noqa: E731
    bite = [beast(at=(20.6, 29.2), deg=9, hd=(7.4, -1.6), hdeg=-4, gape=54, eye="hot", near=(8.0, 27.0), reel=(-8.0, -11.4), rdeg=-6, fx=(rush,), **LUNGE),
            beast(at=(21.4, 29.6), deg=9, hd=(7.0, -1.0), hdeg=5, eye="hot", bared=True, near=(8.6, 27.4), reel=(-7.0, -11.6), fx=(rush, puffs((35, 37.4, 2.0))), **LUNGE),
            beast(at=(20.4, 29.6), deg=8, hd=(6.4, -1.0), hdeg=4, eye="hot", bared=True, near=(9.0, 27.0), reel=(-5.0, -12.0), rdeg=6, **LUNGE),
            beast(at=(19.8, 30.0), deg=5, hd=(6.2, -0.6), hdeg=7, bared=True, near=(10.0, 26.4), reel=(-4.6, -12.0), **LUNGE)]
    # Nothing on the hook. It hangs its head, drags the line in and sits up again.
    SAG = dict(at=(18.4, 31.4), deg=6, hd=(6.0, 0.0), hdeg=14, gape=16, elbow=(3.0, 4.4), hand=(9.4, 5.4), reel=(-4.0, -12.6))
    SAT = dict(at=(18.0, 30.6), deg=4, hd=(6.0, -0.4), hdeg=9, gape=12, elbow=(2.4, 5.0), hand=(8.0, 6.0))
    recover = [between(SAG, SAG, 0, reel=(-4.0, -11.6), rdeg=6, hdeg=18, eye="tired", claw=((29.6, 36.4), -90)), between(SAG, SAG, 0, eye="tired", claw=((29.6, 36.4), -90)),
               between(SAG, SAT, 0.5, gape=20, eye="tired", claw=((29.0, 36.4), -88)), between(SAG, SAG, 0.2, gape=10, eye="tired", claw=((29.0, 36.4), -88)),
               between(SAT, SAT, 0, eye="tired", claw=((28.0, 36.4), -84)), between(SAT, {}, 0.5, gape=5, rdeg=-6, turn=1, claw=((27.0, 36.0), -74)), resting(dy=0.4, dh=0.6, hdeg=3, rdeg=5, turn=2)]
    HIT = dict(at=(16.4, 29.4), deg=-10, hd=(5.0, -3.4), hdeg=-18, gape=22, elbow=(3.0, 6.0), hand=(9.0, 3.4), reel=(-5.4, -13.0), lift=1.0, rdeg=-8, near=(10.0, 23.6))
    hurt = [between(HIT, HIT, 0, at=(15.0, 29.4), deg=-16, hdeg=-28, gape=30, hand=(11.0, 0.0), lift=1.6, rdeg=-16, reel=(-6.4, -13.0), eye="x", claw=((30.0, 27.0), -20)), between(HIT, HIT, 0, eye="x", claw=((28.0, 33.0), -50)),
            between(HIT, {}, 0.7, eye="tired", gape=4, rdeg=6, claw=((26.6, 35.0), -66))]
    BACK = dict(at=(19.6, 30.0), deg=10, hd=(6.4, -0.4), hdeg=18, gape=18, elbow=(-1.0, 6.0), hand=(3.0, 8.0), reel=(-1.6, -12.8), rdeg=14, near=(11.0, 26.0))
    hurt_back = [between(BACK, BACK, 0, lift=1.2, lifts=(3, 0, 2, 0), eye="x", claw=((23.0, 34.0), -110)), between(BACK, {}, 0.4, eye="x", claw=((24.6, 35.4), -90)),
                 between(BACK, {}, 0.85, eye="tired", gape=2, rdeg=-5, claw=((26.0, 35.0), -70))]
    return {"idle": idle, "idle_look": idle_look, "walk": [walk_frame(i) for i in range(8)], "turn": turn, "notice": notice, "windup": windup, "reel": reel, "snap_windup": snap,
            "bite": bite, "recover": recover, "hurt": hurt, "hurt_back": hurt_back, "death": deaths()}


def flying():
    """The thrown hook, spinning: two barbed claws on a rope-bound shank. The engine never mirrors
    projectiles, so it has no front; half a turn closes the loop."""
    row = []
    for i in range(4):
        s = K.Spr(16)
        m = R.empty(16, 16)
        for k in range(2):
            a = 45 * i + 180 * k
            c = K.spline([K.polar(8, 8, d, a + b) for d, b in ((0, 0), (3.4, 0), (5.2, 20), (5.3, 56),
                                                               (3.8, 88))], False, 4)
            m |= s.limb(c, 1.6, 0.7)
        m &= s.rect(2, 2, 13, 13)
        G.add(s, m)
        s.put(m, K.STEEL[4])
        s.put(m & ~R.shift(m, 0, -1), K.STEEL[3])
        s.put(s.ell(8, 8, 2.0, 2.0), L[1])
        s.put(s.ell(8, 8, 1.2, 1.2), L[4])
        row.append(s)
    return {"fly": row}


ENEMIES = {"reelhook": lambda: {row: [tidy(f) for f in fs] for row, fs in frames().items()}}
ENEMY_FX = {"reelhook_hook": flying}
