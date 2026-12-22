"""Galeshrike (48x48): a stocky wind raptor with a bone mask, storm-blue plumage, heavy talons and
two rose prayer ribbons tied to its tail.

A pose is a body centre and tilt, a head (offset, angle, eye, beak), a wing phase, two feet and the
ribbons' course. A wing phase is an arm (elbow, wrist) and hand-placed feather tips, leading
primary first; the far wing is the same phase mirrored, smaller and dark.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw import gale_kit as G

CELL = 48
FLOOR = 27          # first row below the feet
Z, PIVOT = 0.86, (23.5, 21.0)
P, B, C = G.PLUME, K.BONE, G.ROSE
E = K.EMBER[:5] + [K.hx("fff09e")]      # lightest tone still yellow enough for the glow overlay

# (elbow, wrist, feather tips) relative to the shoulder
UP = ((-4.0, -3.4), (-2.4, -7.6), ((-3.4, -13.2), (-8.6, -13.2), (-13.0, -10.8), (-15.2, -7.0), (-14.4, -2.8),
                                   (-10.0, 0.4)))
FALL = ((-4.6, -3.4), (-8.0, -5.4), ((-16.4, -10.4), (-19.0, -6.6), (-19.0, -2.4), (-16.0, 1.0), (-11.8, 3.0),
                                     (-6.8, 3.6)))
FLAT = ((-4.6, -2.4), (-8.4, -3.4), ((-18.8, -5.0), (-19.6, -1.4), (-18.2, 2.2), (-14.8, 5.0), (-10.4, 6.4),
                                     (-6.0, 5.8)))
DOWN = ((-3.6, 2.6), (-2.4, 7.2), ((1.8, 18.6), (-2.6, 19.4), (-7.0, 17.8), (-10.4, 14.4), (-11.4, 10.6), (-9.6, 6.6)))
FOLD = ((-5.6, -1.0), (0.4, -4.6), ((-14.6, 6.8), (-13.4, 8.6), (-11.0, 9.4), (-8.4, 8.6), (-6.0, 7.0), (-4.0, 5.0)))
RISE = ((-4.4, -4.4), (-1.2, -8.2), ((-13.8, -7.4), (-16.0, -3.4), (-15.4, 0.6), (-12.4, 3.6), (-8.4, 4.8),
                                     (-5.0, 4.6)))
BACK = ((-3.4, -4.6), (-6.4, -9.0), ((-11.4, -16.4), (-15.8, -15.0), (-18.4, -11.0), (-18.8, -6.4), (-16.6, -2.0),
                                     (-11.4, 0.6)))
DART = ((-3.4, -2.6), (2.0, -3.6), ((-19.4, -2.6), (-17.0, -0.6), (-14.4, 0.8), (-11.2, 1.8), (-8.0, 2.2), (-4.0, 2.4)))
LIMP = ((-4.4, -1.6), (-7.0, 3.4), ((-10.4, 18.0), (-13.8, 15.4), (-15.4, 11.0), (-14.4, 6.8), (-11.0, 3.8),
                                    (-7.0, 2.4)))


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


def lerp(a, b, t):
    return a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t


def wing(s, p, phase, near=True, size=1.0):
    """Feathers from the innermost out to the leading primary, then the feathered arm on top."""
    elbow, wrist, tips = phase
    root = (0.0, 0.0)
    tone, tip_tone, arm, lead = (P[3], P[1], P[3], P[4]) if near else (P[2], P[1], P[1], P[2])
    base = (wrist, wrist, lerp(wrist, elbow, 0.35), lerp(wrist, elbow, 0.8), lerp(elbow, root, 0.3),
            lerp(elbow, root, 0.7))
    web = s.poly(p(root, elbow, wrist, *[lerp(b, t, 0.62) for b, t in zip(base, tips)]))
    G.add(s, web, P[0])
    s.put(web, tone)
    for b, t in list(zip(base, tips))[::-1]:
        m = s.limb(p(b, t), 1.6 * size, 1.0 * size)
        G.add(s, m, P[1] if near else P[0])
        s.put(m, tone)
        s.put(m & s.limb(p(lerp(b, t, 0.97), lerp(b, t, 1.6)), 3.0), tip_tone)
    m = s.limb(p(root, elbow, wrist), 2.7 * size, 1.9 * size)
    G.add(s, m, P[1] if near else P[0])
    s.put(m, arm)
    s.put(m & ~R.shift(m, 0, 2), lead)


def ribbon(s, pts, near=True):
    """A strip of rose cloth, two pixels thick, forked at the end."""
    c = K.spline(pts, closed=False, steps=5)
    m = s.limb(c, 1.1, 1.0)
    G.add(s, m, C[0])
    s.put(m, C[3] if near else C[2])
    s.put(m & ~R.shift(m, 0, -1), C[2] if near else C[1])


def foot(s, hip, at, deg=0.0, near=True, open_=1.0, size=0.8):
    """Feathered thigh, bare shank and a claw of three hooked toes, spread by `open_`."""
    thigh = s.limb([hip, lerp(hip, at, 0.62)], 2.6, 1.5)
    G.add(s, thigh, P[0])
    s.put(thigh, P[2] if near else P[1])
    p = At(*at, deg, size, size)
    k = open_
    shank = s.limb([lerp(hip, at, 0.55), at], 1.0)
    claws = R.empty(CELL, CELL)
    for a, b, c in (((2.6, -2.8 * k), (5.2, -2.6 * k), (6.6, -0.4 * k)), ((3.4, 0.2), (5.6, 1.4), (6.0, 3.8)),
                    ((1.0, 2.4 * k), (2.6, 4.4 * k), (1.6, 6.4 * k))):
        shank |= s.limb(p((0, 0), a), 1.0, 0.8)
        claws |= s.limb(p(a, b, c), 0.8, 0.5)
    G.add(s, shank | claws, K.INK)
    s.put(shank, G.ROPE[3] if near else G.ROPE[1])
    if near:
        s.put(shank & ~R.shift(shank, 0, -1), G.ROPE[2])
    s.put(claws, B[4] if near else B[1])


def body(s, p, stretch=1.0):
    """Tail fan, then the deep-chested trunk: lit back, pale breast bib, dark belly."""
    w = lambda *q: p(*[(x * stretch, y) for x, y in q])
    t = s.poly(w((-7.0, -3.4), (-13.0, -3.0), (-15.6, -1.2), (-14.0, 0.6), (-15.0, 2.4), (-12.4, 3.4), (-7.0, 3.6)))
    G.add(s, t, P[0])
    s.put(t, P[1])
    s.put(t & s.poly(w((-6, -5), (-17, -5), (-17, -0.6), (-6, -0.2))), P[2])
    m = s.blob(w((-10.4, -0.6), (-8.0, -4.4), (-3.0, -6.2), (3.0, -6.8), (8.0, -5.6), (10.6, -1.0), (9.4, 3.8),
                 (5.0, 6.6),
                 (-1.0, 6.4), (-6.4, 4.4)))
    G.add(s, m, P[0])
    s.put(m, P[2])
    s.put(m & s.poly(w((-14, -9), (12, -9), (12, -3.0), (2, -3.4), (-6, -2.2), (-14, 0.6))), P[3])
    s.put(m & s.poly(w((-14, 3.4), (-4, 3.6), (2, 4.8), (12, 4.6), (12, 9), (-14, 9))), P[1])
    s.put(m & s.poly(w((5.0, -4), (12, -4), (12, 3.4), (8.6, 5.2), (7.2, 3.0), (5.6, 3.4), (4.4, 0.6))), P[4])
    return m


def band(s, p, stretch=1.0):
    """The prayer cloth knotted round the tail root."""
    m = s.poly(p((-10.8 * stretch, -4.2), (-8.4 * stretch, -4.6), (-8.0 * stretch, 4.0),
                 (-10.4 * stretch, 3.8))) & s.alpha
    s.put(m, C[3])
    s.put(m & s.poly(p((-20, 0.8), (0, 0.8), (0, 9), (-20, 9))), C[2])


def head(s, at, deg, eye="open", beak=0.0):
    """Dark hood with a swept crest and the bone mask: brow, one eye, hooked beak."""
    p = At(*at, deg)
    crest = (s.poly(p((-1, -4.6), (-6.0, -7.4), (-10.0, -7.2), (-6.4, -4.2), (-3, -1)))
             | s.poly(p((-2, -3.0), (-7.0, -3.8), (-10.4, -2.4), (-6.4, -0.8), (-2, 1))))
    G.add(s, crest, P[0])
    s.put(crest, P[2])
    hood = s.blob(p((-5.0, 0.4), (-4.0, -4.0), (0.6, -5.8), (4.6, -4.0), (5.0, 1.4), (2.0, 5.0), (-3.0, 4.4)))
    G.add(s, hood, P[0])
    s.put(hood, P[2])
    s.put(hood & s.poly(p((-7, -8), (2, -8), (-1, -2.6), (-7, -1.6))), P[3])
    if beak:
        q = At(*p.one(2.6, 2.4), deg + beak)
        low = s.poly(q((-1.0, -0.6), (4.6, -0.6), (6.2, 0.6), (3.0, 2.2), (-1.0, 2.2)))
        G.add(s, low, K.INK)
        s.put(low, B[1])
        gape = s.poly([p.one(2.0, 1.6), p.one(7.4, 1.6), q.one(5.0, -0.6), q.one(0.0, -0.4)])
        s.put(gape, K.CRIMSON[1])
    m = s.poly(p((-2.2, -4.0), (0.6, -5.8), (4.2, -5.0), (6.0, -2.6), (8.8, -1.8), (10.6, 0.4), (10.8, 4.2), (9.2, 4.4),
                 (8.2, 2.4), (4.6, 2.6), (2.2, 4.6), (-0.8, 3.6), (-2.6, 0.0)))
    G.add(s, m, K.INK)
    s.put(m, B[3])
    s.put(m & s.poly(p((-5, 1.4), (5.6, 1.0), (7.0, 0.8), (12, 2.0), (12, 7), (-5, 7))), B[2])
    s.put(m & s.poly(p((-1.4, -7), (3.6, -7), (6.4, -2.6), (3.6, -3.4), (0.0, -3.2))), B[4])
    s.put(m & s.poly(p((5.6, 0.9), (12, 0.9), (12, 7), (5.6, 7))), B[1])
    x, y = (int(math.floor(v + 0.5)) for v in s.at(*p.one(2.0, -1.2)))
    sock = s.rect(x - 1, y - 1, x + 1, y + 1)
    if eye in ("open", "hot"):       # the brow ridge scowls
        s.put(s.px((x - 2, y - 2), (x - 1, y - 2), (x + 2, y - 1)), K.INK)
    if eye == "open":
        s.put(sock, K.INK)
        s.stamp(("yy", "oy"), x, y, {"y": E[4], "o": E[3]})
    elif eye == "hot":
        s.put(sock | s.rect(x - 2, y - 2, x, y), K.INK)
        s.stamp(("yy..", "ywwy", ".yyo"), x - 1, y - 1, {"y": E[4], "o": E[3], "w": E[5]})
    elif eye == "tired":
        s.put(sock, B[1])
        s.put(s.rect(x - 1, y, x + 2, y), K.INK)
        s.put(s.rect(x, y + 1, x + 1, y + 1), E[3])
    else:
        s.put(s.px((x - 1, y - 1), (x, y), (x + 1, y + 1), (x + 1, y - 1), (x - 1, y + 1)), K.INK)


def tail_ribbons(s, p, pose, stretch=1.0):
    """pose: two courses, points relative to the tail knot."""
    x, y = p.one(-9.6 * stretch, 0.4)
    for k in (1, 0):
        ribbon(s, [(x, y)] + [(x + a, y + b) for a, b in pose[k]], k == 0)


def shrike(phase, at=(23.0, 20.0), deg=0.0, hd=(7.6, -3.2), hdeg=0.0, eye="open", beak=0.0, feet=None, ribbons=None,
           wdeg=0.0, fdeg=0.0, stretch=1.0, far=None, root=(1.4, -3.6)):
    s = Canvas()
    p = At(*at, deg)
    tail_ribbons(s, p, ribbons or TRAIL[0], stretch)
    fx, fy = p.one(root[0] + 5.0, root[1] - 0.8)
    wing(s, At(fx, fy, -fdeg, -0.54, 0.8), far or phase, False, 0.9)
    near, back = feet or (((-2.6, 5.4), 168.0, 0.2), ((2.6, 5.6), 168.0, 0.2))
    foot(s, p.one(4.0, 3.4), p.one(*back[0]), deg + back[1], False, back[2])
    body(s, p, stretch)
    band(s, p, stretch)
    foot(s, p.one(1.0, 3.6), p.one(*near[0]), deg + near[1], True, near[2])
    head(s, p.one(*hd), hdeg, eye, beak)
    wing(s, At(*p.one(*root), wdeg, 0.94, 0.94), phase, True)
    return s


def course(i, n=6, drop=(3.0, 8.6), reach=(8.6, 7.4), amp=1.9):
    """Two ribbon courses at frame i: a wave that runs down the cloth, the second one later."""
    out = []
    for k in (0, 1):
        d = math.hypot(reach[k], drop[k])
        nx, ny = drop[k] / d, reach[k] / d
        pts = []
        for j in (1, 2, 3, 4):
            w = K.wave(i, n, j * 0.2 + k * 0.4, amp * (0.4 + j / 6))
            pts.append((-reach[k] * j / 4 + w * nx, drop[k] * (j / 4) ** 1.4 + w * ny))
        out.append(pts)
    return out


TRAIL = [course(i) for i in range(6)]


def feather(s, at, deg, near=True):
    """A loose flight feather."""
    p = At(*at, deg)
    m = s.poly(p((-4.4, 0.8), (-2.0, -1.6), (2.6, -1.4), (5.0, 0.6), (1.4, 1.2), (-2.4, 1.8)))
    G.add(s, m, P[0])
    s.put(m, P[3] if near else P[2])
    s.put(m & s.poly(p((-6, -4), (0, -4), (-1.0, 4), (-6, 4))), P[2] if near else P[1])


def clip(s):
    """Nothing below the feet row: the wreck lies on the floor. Row FLOOR carries the outline."""
    s.rgba[FLOOR + 1:] = 0
    s.put(s.alpha & s.rect(0, FLOOR, CELL, FLOOR), K.INK)
    return s


def glide():
    row = []
    for i, (ph, dy, tilt) in enumerate(((FLAT, 0.0, 0), (RISE, 0.6, 2), (UP, 0.8, 3), (FALL, 0.4, 0), (DOWN, -0.8, -3),
                                        (FOLD, -0.6, -1))):
        row.append(shrike(ph, at=(23.0, 20.0 + dy), deg=tilt, hd=(7.6, -3.2 - dy * 0.6), ribbons=TRAIL[i]))
    return row


def windups():
    a = shrike(DOWN, at=(23.4, 19.6), deg=-6, ribbons=TRAIL[4], feet=(((3.0, 8.0), 60, 0.6), ((7.0, 7.6), 60, 0.6)))
    b = shrike(UP, at=(24.0, 21.0), deg=-16, hdeg=4, ribbons=course(1, drop=(6.0, 9.4), reach=(8.0, 4.4)),
               feet=(((5.6, 7.4), 30, 0.8), ((9.4, 5.6), 30, 0.8)))
    c = shrike(BACK, at=(24.4, 24.4), deg=-26, hd=(8.4, -4.0), hdeg=6, eye="hot", far=UP, fdeg=-14,
               ribbons=course(2, drop=(6.0, 9.0), reach=(7.4, 4.0), amp=2.0),
               feet=(((5.0, 9.6), 34, 1.1), ((9.4, 8.6), 28, 1.1)))
    return [a, b, c]


def rakes():
    out = []
    for i in (0, 1):
        out.append(shrike(DART, at=(22.0, 20.0), deg=3, hd=(9.4, -3.8), hdeg=8, eye="hot", stretch=1.08,
                          wdeg=-3 + 5 * i,
                          fdeg=4, ribbons=course(i, 2, drop=(1.8, 5.6), reach=(7.0, 6.4), amp=1.6),
                          feet=(((12.0, 4.6), -8 + 6 * i, 0.9), ((13.6, 1.6), -14 + 6 * i, 0.9))))
    return out


def recovers():
    row = []
    for i, (ph, wd, dy, tilt) in enumerate(((RISE, 6, 1.4, -14), (FALL, -4, 0.6, -18), (DOWN, 10, -0.6, -22),
                                            (LIMP, 0, 0.4, -18))):
        lag = K.wave(i, 4, 0.25)
        row.append(shrike(ph, at=(22.6, 20.4 + dy), deg=tilt, wdeg=wd, fdeg=wd, hd=(9.4, -1.6 + lag * 0.6),
                          hdeg=16 + lag * 5,
                          eye="tired", beak=20 + 6 * lag, ribbons=course(i, 4, drop=(8.0, 11.0), reach=(5.4, 1.6),
                                                                         amp=1.6),
                          feet=(((-1.6 + lag, 9.0), 60 - tilt, 0.7), ((4.4 + lag, 9.4), 60 - tilt, 0.7))))
    return row


def deaths():
    a = shrike(UP, at=(22.6, 21.6), deg=-30, hd=(6.6, -6.0), hdeg=-44, eye="x", beak=26, wdeg=24, fdeg=20,
               ribbons=course(0, drop=(2.0, 12.0), reach=(9.0, 6.0)),
               feet=(((8.0, 8.0), 0, 1.2), ((11.0, 4.0), -10, 1.2)))
    feather(a, (6.0, 8.0), 40)
    # it tumbles over backwards, legs in the air
    b = Canvas()
    p = At(24.0, 20.0, 168)
    ribbon(b, [p.one(-9, 0), (36, 11), (40, 15), (42, 11)], False)
    ribbon(b, [p.one(-9, 0), (38, 18), (42, 21), (44, 26)])
    wing(b, At(24, 20, 60, -0.6, 0.8), LIMP, False)
    foot(b, p.one(3, 3), (19, 9), -110, False, 1.2)
    body(b, p)
    band(b, p)
    foot(b, p.one(-1, 3.6), (27, 9), -80, True, 1.2)
    head(b, p.one(9.4, -3.0), 130, "x", 20)
    wing(b, At(22, 21, 84, 0.8, 0.8), FALL)
    feather(b, (7.0, 9.0), -30)
    # it hits the floor on its breast, the wings follow
    c = Canvas()
    p = At(23.0, 20.4, 10, 1.0, 0.9)
    ribbon(c, [p.one(-9, 0), (9, 13), (6, 9), (4, 11)], False)
    ribbon(c, [p.one(-9, 0), (10, 19), (5, 17), (2, 20)])
    wing(c, At(27, 17, 30, -0.7, 0.8), FALL, False)
    body(c, p)
    band(c, p)
    head(c, (34.0, 20.0), 24, "x", 14)
    wing(c, At(22.0, 17.6, 16, 0.86, 0.86), FALL)
    feather(c, (40.0, 7.0), 30)
    feather(c, (12.0, 5.0), -40, False)
    # the wreck flattens: wing over body, mask on its side
    d = heap(3.0)
    feather(d, (41.4, 14.0), 10)
    feather(d, (6.0, 11.0), -24, False)
    e = heap(0.0)
    feather(e, (41.6, 24.6), 8)
    feather(e, (6.6, 24.0), -12, False)
    return [a, b, clip(c), clip(d), clip(e)]


def heap(up):
    """Body, folded wing, mask and ribbons on the floor; `up`: how far it still has to sink."""
    s = Canvas()
    p = At(23.0, 23.4 - up * 0.6, 4, 1.05, 0.62 + up * 0.05)
    foot(s, p.one(-6, -2), (12.0, 17.0 - up), -120, False, 0.8)
    body(s, p)
    wing(s, At(24.0, 21.0 - up, 6, 0.86, 0.62), FALL)
    ribbon(s, [(17, 19 - up), (12, 23 - up), (9, 25.4), (4, 25.4 - up * 0.6)])
    ribbon(s, [(18, 20 - up), (20, 24), (25, 25.6), (29, 25.2)], False)
    head(s, (33.0, 22.0 - up * 0.4), 18, "x")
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
    hurt = shrike(FALL, at=(22.0, 21.4), deg=-22, hd=(7.0, -5.6), hdeg=-26, eye="x", beak=24, wdeg=20, fdeg=16,
                  ribbons=course(3, drop=(9.0, 14.0), reach=(8.0, 3.0)),
                  feet=(((5.0, 9.6), 20, 1.1), ((9.0, 7.6), 10, 1.1)))
    return {"glide": glide(), "windup": windups(), "rake": rakes(), "recover": recovers(),
            "hurt": [hurt], "death": deaths()}


ENEMIES = {"galeshrike": lambda: {row: [tidy(f) for f in fs] for row, fs in frames().items()}}
