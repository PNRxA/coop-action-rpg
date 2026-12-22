"""Reelhook (40x40): a squat line-thrower under overlapping sandstone plates, with a big rope drum on
its back, a jaw like a trap and one long arm that throws a steel hook. Plus the hook in flight.

A pose is a body centre and tilt, a head (point, angle, how far the jaws gape), the arm (elbow and
hand), four foot targets and the drum (how much rope is on it, how far it has turned).
Most of the body stays on the middle tones: lantern light close by lifts them all.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw import gale_kit as G

CELL = 40
GROUND = 39         # first row below the feet; the outline lies on it
Z, PIVOT = 0.86, (19.0, 39.0)
H = K.ramp("221630", "3c2a40", "5a4050", "7c5c60", "a07c70", "c8a88c")     # dusky hide under the plates
S, B, L, W = G.SAND, K.BONE, G.ROPE, K.LEATHER
E = K.EMBER[:5] + [K.hx("fff09e")]      # lightest tone still yellow enough for the glow overlay


class Canvas(K.Spr):
    """Shapes come in pose units and are rasterised `Z` times as big around `PIVOT`; `rect` and `px`
    stay in cell pixels (eyes keep their size)."""

    def __init__(self):
        super().__init__(CELL)

    def at(self, x, y):
        return PIVOT[0] + (x - PIVOT[0]) * Z, PIVOT[1] + (y - PIVOT[1]) * Z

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
          line=None, claw=None, bared=False):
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
    return s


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


def walk_frame(i):
    u = i / 6
    st = [step(u + o) for o in (0.0, 0.5, 0.5, 0.0)]
    home = (11.0, 23.0, 16.0, 27.0)
    x = [home[k] + st[k][0] for k in range(4)]
    bob = K.cos(4 * math.pi * (u - 0.1)) * 0.7
    return resting(dy=bob, dh=K.cos(4 * math.pi * (u - 0.27)) * 0.6, swing=K.wave(i, 6, 0.2), near=x[:2], far=x[2:],
                   lifts=[q[1] for q in st], reel=(-4.0 + K.wave(i, 6, 0.1, 0.6), -12.4 - bob * 0.4), rdeg=3 * bob)


def floor_hook(s, x, deg=-90):
    hook(s, (x, 36.0), deg)


def mound(s, top, x0=4, x1=36):
    """The hide sinking into itself."""
    m = s.blob([(x0, 40), (x0 + 1, 39 - top * 0.5), (x0 + 8, 39 - top), (22, 39 - top), (x1 - 5, 39 - top * 0.6),
                (x1, 40)])
    m &= s.rect(1, 0, 38, GROUND - 1)
    G.add(s, m, K.INK)
    s.put(m, H[1])
    s.put(m & ~R.shift(m, 0, 3), H[2])


def deaths():
    a = beast(at=(16.6, 28.6), deg=-14, hd=(6.0, -4.4), hdeg=-24, gape=30, eye="x", elbow=(7.4, 2.0), hand=(13.4, 1.0),
              reel=(-5.0, -15.6), rdeg=-14, near=(10.0, 23.6), lift=1.4, claw=((30.6, 31.0), -64))
    # the legs give way, the drum tears off its saddle
    b = beast(at=(18.4, 33.0), deg=6, hd=(6.0, -0.8), hdeg=12, gape=12, eye="x", elbow=(6.0, 4.0), hand=(13.4, 3.4),
              reel=(-6.4, -19.4), rdeg=-44, lift=2.0, near=(10.0, 26.0), far=(15.0, 29.0), line=[(10, 18), (17, 17),
                                                                                                 (20, 26)])
    # it rolls down behind while plates and jaw drop
    c = Canvas()
    drum(c, (11.4, 25.4), 0.8, 0, -66)
    mound(c, 11, 6)
    plate(c, (14.0, 30.0), -30)
    plate(c, (21.0, 26.4), 10, 1.0, 1.05)
    head(c, (24.0, 33.6), 14, 4.0, "x")
    plate(c, (17.0, 35.0), -8, 0.95, 0.9)
    floor_hook(c, 30.0)
    d = Canvas()
    heap(d, 30.0, -96, 1.0)
    e = Canvas()
    heap(e, 31.0, -90, 0.0)
    return [a, b, *(clip(s) for s in (c, d, e))]


def heap(s, drum_y, deg, up):
    drum(s, (9.8, drum_y), 0.7, 0, deg)
    mound(s, 6 + up, 8)
    plate(s, (20.4, 31.4 - up * 2), 8, 1.0, 1.0)
    head(s, (23.4, 34.0 - up * 0.4), 12, 0.0, "x")
    plate(s, (16.6, 35.0), -14, 0.95, 0.9)
    rope(s, [(9, 38), (13, 36), (18, 38), (24, 37), (29, 38)])


def clip(s):
    """Nothing below the floor; its row carries the outline."""
    s.put(s.alpha & s.rect(0, GROUND, CELL, GROUND), K.INK)
    return s


def tidy(s):
    """A lone pixel (no neighbour of its colour) takes the commonest colour around it; ink and the
    glowing eye stay."""
    keep = {tuple(K.INK)} | {tuple(c) for c in E}
    src = s.rgba.copy()
    for y in range(1, CELL - 1):
        for x in range(1, CELL - 1):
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
    idle = [resting(), resting(dy=0.4, dh=0.4), resting(dy=1.0, dh=0.6, swing=-0.6, turn=0, lift=0.3),
            resting(dy=0.6, dh=0.0, swing=0.4)]
    # hook: the arm swings down and back, up, and holds with the hook whirling overhead
    windup = [beast(at=(18.0, 29.6), deg=4, hd=(6.0, -1.6), elbow=(-5.0, 2.0), hand=(-11.4, 0.0), turn=1,
                    claw=((6.4, 30.4), 16)),
              beast(at=(17.6, 29.4), deg=-4, hd=(6.0, -2.4), elbow=(-6.0, -6.0), hand=(-11.0, -12.0), full=0.7, turn=2,
                    line=[(6.6, 15), (4.6, 12), (6, 9)], claw=((6.6, 9.0), -80)),
              beast(at=(17.0, 29.4), deg=-10, hd=(6.4, -2.0), hdeg=-4, elbow=(-7.0, -8.0), hand=(-10.4, -16.6),
                    eye="hot",
                    reel=(-1.6, -12.4), full=0.2, turn=0, near=(10.0, 24.0), line=[(7, 11), (11, 7), (18, 8)],
                    claw=((19.6, 8.6), -80))]
    reel = [beast(at=(17.0, 29.6), deg=-4, hd=(5.4, 1.0), hdeg=6, elbow=(7.4, -6.6), hand=(15.0, -4.8),
                  full=0.35, turn=0,
                  near=(10.0, 24.4), line=[(14, 14), (22, 17), (32, 24.6), (38, 25)]),
            beast(at=(15.8, 30.0), deg=-9, hd=(5.4, 1.0), hdeg=3, elbow=(5.4, -7.0), hand=(12.6, -5.2),
                  full=0.65, turn=1,
                  near=(10.0, 24.4), line=[(13, 14), (20, 17), (28, 24.8), (38, 25)])]
    # bite: the head draws back into the shell and the trap opens
    back = dict(elbow=(-4.6, 5.0), hand=(-9.0, 7.0))
    snap = [beast(at=(16.6, 29.4), hd=(5.0, -2.0), hdeg=-4, gape=26, **back),
            beast(at=(15.8, 30.0), deg=-4, hd=(5.0, -0.8), hdeg=-10, gape=62, near=(10.0, 22.4), **back),
            beast(at=(15.4, 30.4), deg=-8, hd=(5.0, 0.2), hdeg=-20, gape=88, eye="hot", near=(10.0, 22.0), far=(14, 26),
                  reel=(-4.8, -12.0), **back)]
    lunge = dict(elbow=(-6.0, 2.0), hand=(-10.4, -1.6), far=(17.0, 30.0))
    bite = [beast(at=(20.4, 29.6), deg=8, hd=(6.4, -1.0), hdeg=4, eye="hot", bared=True, near=(9.0, 27.0),
                  reel=(-6.6, -11.6), **lunge),
            beast(at=(19.8, 30.0), deg=5, hd=(6.2, -0.6), hdeg=7, bared=True, near=(10.0, 26.4), reel=(-4.6, -12.0),
                  **lunge)]
    recover = [beast(at=(18.4, 31.4), deg=6, hd=(6.0, 0.0), hdeg=14, gape=16, eye="tired", elbow=(3.0, 4.4),
                     hand=(9.4, 5.4),
                     reel=(-4.0, -12.6), claw=((29.6, 36.4), -90)),
               beast(at=(18.0, 30.6), deg=4, hd=(6.0, -0.4), hdeg=9, gape=12, eye="tired", elbow=(2.4, 5.0),
                     hand=(8.0, 6.0),
                     claw=((28.0, 36.4), -84)),
               resting(dy=0.6, dh=0.6, hdeg=4, eye="tired")]
    hurt = beast(at=(16.4, 29.4), deg=-10, hd=(5.0, -3.4), hdeg=-18, gape=22, eye="x", elbow=(3.0, 6.0),
                 hand=(9.0, 3.4),
                 reel=(-5.4, -13.0), lift=1.0, rdeg=-8, near=(10.0, 23.6), claw=((28.0, 33.0), -50))
    return {"idle": idle, "walk": [walk_frame(i) for i in range(6)], "windup": windup, "reel": reel,
            "snap_windup": snap,
            "bite": bite, "recover": recover, "hurt": [hurt], "death": deaths()}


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
