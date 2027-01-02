"""Slagworm (64x56): a short, thick grub of molten slag under broken basalt shingles, with a drill maw.

The body is one tapering tube. A pose is a spine (tail -> neck) and a head angle; every pixel of the tube
knows its place `t` along the spine and `v` across it (1 = back, -1 = belly), so crust plates, seams and
belly folds are painted in the worm's own space and bend with it. The head is a set of polygons: a skull
plate, a far jaw, two hooked jaws and a near one around the molten throat.

Under the floor (burrow, rumble) only the floor itself is drawn: slabs, ash and the light between them.

How it moves: it is a swimmer, and the floor is its water. Down there it is quick and sure; up in the air it has only
one idea, and when that is over it lies there like a fish until it finds the floor again. What glows is alive.

Poses are written in the pixels of a 48x48 cell with the floor under row 47; the sheet's has 8 px more on either side
and above.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.cinder_kit import ASH, CLAY, IRON, SOOT
from redraw.foe_kit import mix, streaks

SPR = canvas(64, 56, 8, 8)
OX, OY = SPR.at
FLOOR = 47              # first row below the drawn feet
E = K.EMBER[:5] + [K.hx("fff09e")]                                       # lightest tone still counts as hot
BAS = K.ramp("1c1424", "33283a", "4e4252", "74646c", "a3938a", "cdbfa6")  # basalt crust, warm violet grey
FOLD = K.hx("604249")
COLD = K.ramp("1c1826", "302b3a", "4a4552", "6a656c", "8b8585", "aaa49c")  # the same crust, gone out

PLATES = (-0.05, 0.20, 0.39, 0.62, 0.86, 1.25)       # uneven shingles, tail -> neck
HANG = (0.0, -0.22, 0.0, -0.34, -0.12)                # how far down the flank each one hangs
SPIKES = ((0.31, 3.4, 2.0), (0.52, 5.2, 2.6), (0.75, 6.0, 3.0))     # t, height, half width


def T(origin, deg, *pts, sx=1.0, sy=1.0):
    return K.xform(pts, origin, deg, sx, sy)


def width(t):
    return np.interp(t, (0.0, 0.16, 0.36, 0.60, 0.82, 1.0), (0.18, 0.40, 0.68, 0.94, 1.0, 0.94))


class Skin:
    """Tones of one state of the worm. hot: 0 = dead, 1 = idle glow, 2 = flaring."""

    def __init__(self, hot=1.0, cold=False):
        self.crust = COLD if cold else BAS
        self.belly = [ASH[0], ASH[1], ASH[2], ASH[3]] if cold else [CLAY[1], ASH[2], ASH[3], ASH[4]]
        self.fold = ASH[0] if cold else FOLD
        self.seam = {0: (BAS[0], BAS[0]), 0.5: (E[1], E[2]), 1: (E[2], E[3]), 1.5: (E[3], E[4]), 2: (E[4], E[5])}[hot]
        self.throat = {0: (BAS[0], ASH[0], ASH[1]), 0.5: (E[0], E[1], E[2]), 1: (E[1], E[3], E[4]),
                       1.5: (E[2], E[3], E[4]), 2: (E[3], E[4], E[5])}[hot]
        self.hot = hot


def spine(pts):
    c = np.array(K.spline(pts, closed=False, steps=24))
    seg = np.hypot(*(c[1:] - c[:-1]).T)
    s = np.concatenate([[0], np.cumsum(seg)])
    n = 120
    u = np.linspace(0, s[-1], n)
    c = np.stack([np.interp(u, s, c[:, 0]), np.interp(u, s, c[:, 1])], 1)
    d = np.gradient(c, axis=0)
    d /= np.maximum(np.hypot(d[:, 0], d[:, 1]), 1e-6)[:, None]
    return c, d, s[-1]


def tube(s, pts, r, skin, t0=0.0, t1=1.0, roll=0.0, spikes=True, ring=K.INK, clip=None, flip=1):
    """The body along `pts`. t0..t1: which part of the worm this is (death breaks it up).
    roll > 0 turns the belly towards the viewer."""
    c, d, length = spine(pts)
    n = len(c)
    ts = t0 + (t1 - t0) * np.arange(n) / (n - 1)
    rad = width(ts) * r
    nx, ny = d[:, 1] * flip, -d[:, 0] * flip                                  # towards the back
    Y, X = np.mgrid[0:s.h, 0:s.w] + 0.5
    X, Y = X - OX, Y - OY
    dx, dy = X[..., None] - c[:, 0], Y[..., None] - c[:, 1]
    q = np.round(np.hypot(dx, dy) / rad, 6)
    k = q.argmin(-1)
    take = lambda a: np.take_along_axis(a, k[..., None], -1)[..., 0]
    q = take(q)
    v = np.round((take(dx) * nx[k] + take(dy) * ny[k]) / rad[k], 6)
    t = ts[k]
    b = np.array(PLATES)
    # jagged plate borders
    edge = t + 0.022 * np.where(v > 0.45, 1, np.where(v > 0.05, -1, 0.6))
    p = np.clip(np.digitize(edge, b) - 1, 0, len(b) - 2)
    u = (edge - b[p]) / (b[p + 1] - b[p])
    # shingles stand off the back: thickest at their free rear edge
    bump = 1 + np.where(v > 0.25, 0.20 * (1 - u) * min(1.0, 1.2 - roll), 0)
    m = q <= bump
    if clip is not None:
        m &= clip
    if spikes:
        for st, h, w in SPIKES:
            if t0 <= st <= t1:
                i = int((st - t0) / (t1 - t0) * (n - 1))
                spike(s, c[i], (nx[i], ny[i]), d[i], rad[i] * (1.0 - 0.7 * roll), h, w, skin, ring, clip)
    old = s.alpha
    rim = R.dilate(m) & ~m
    if clip is not None:
        rim &= clip
    s.put(rim & ~old, K.INK)
    s.put(rim & old, ring)
    # light on the surface: outward direction against the lamp above and in front
    lit = np.round(v * (nx[k] * 0.42 - ny[k] * 0.9), 6)
    hang = np.array(HANG)[p] + roll
    crust = v > hang
    tone = np.where(lit > 0.62, 3, np.where(lit > 0.02, 2, 1))
    bel = np.where(lit > 0.35, 3, np.where(lit > -0.45, 2, 1))
    bel = np.where(v < -0.82, np.minimum(bel, 1), bel)
    # borders between neighbouring plates are one pixel wide, however sharp the bend
    differs = lambda a: (a != R.shift(a, 1, 0)) & R.shift(m, 1, 0) | (a != R.shift(a, 0, 1)) & R.shift(m, 0, 1)
    seam = differs(p) & m & (rad[k] > 2.6)
    foldline = differs(2 * p + (u > 0.5)) & m & (rad[k] > 4.0)
    idx = np.where(crust, tone, 4 + bel)
    idx = K.merge_specks(idx, m, 3)
    for i in range(1, 5):
        s.put(m & (idx == i), skin.crust[i])
    for i in range(4):
        s.put(m & (idx == 4 + i), skin.belly[i])
    isc = m & (idx < 4)
    s.put(m & ~isc & foldline, skin.fold)
    s.put(isc & (R.shift(m & ~isc, 0, 1) | R.shift(m & ~isc, 0, -1) | R.shift(m & ~isc, 1, 0) | R.shift(m & ~isc, -1, 0)),
          skin.crust[0])
    sm = isc & seam
    s.put(isc & R.dilate(sm) & ~sm & (u < 0.5), skin.crust[1])
    s.put(sm, skin.seam[0])
    s.put(sm & (v < 0.7) & (v > hang + 0.1), skin.seam[1])
    return c, d


def spike(s, c, nrm, d, r, h, w, skin, ring, clip):
    p = lambda a, o: (c[0] + d[0] * a + nrm[0] * o, c[1] + d[1] * a + nrm[1] * o)
    m = s.poly([p(-w, r - 1.5), p(-w * 1.1 - 0.6, r + h), p(w * 0.2, r + h * 0.55), p(w, r - 1.5)])
    lit = s.poly([p(-w * 0.2, r - 1.5), p(-w * 1.1 - 0.6, r + h + 1), p(w * 0.2, r + h * 0.55 + 1), p(w + 1, r - 1.5)])
    rim = R.dilate(m) & ~m
    if clip is not None:
        m, rim = m & clip, rim & clip
    s.put(rim, K.INK)
    s.put(m, skin.crust[2])
    s.put(m & lit, skin.crust[4])


def head(s, at, deg, skin, maw=0.5, size=1.0, eye="slit", clip=None, slack=0.0, flip=1):
    """`at` = middle of the skull, deg 0 = looking right. maw 0 closed .. 1 gaping. A cup of crust seen a little
    from the front: its mouth is a wide ring around the molten pit, with four iron hooks that curl inwards."""
    p = lambda *q: T(at, deg, *q, sx=size, sy=size * flip)
    full = R.empty(s.w, s.h) | True if clip is None else clip

    def part(pts, blob=False, ring=K.INK):
        m = (s.blob(pts) if blob else s.poly(pts)) & full
        s.put(R.dilate(m) & ~m & full, ring)
        return m

    def hook(side, light):
        ang = 24 - 47 * maw - (slack if side > 0 else 0)
        j = lambda *q: p(*K.xform([(x, y * side) for x, y in q], (1.0, 6.0 * side), -ang * side))
        m = part(j((-1.6, -1.6), (-1.2, 2.0), (2.6, 2.6), (6.6, 1.8), (9.6, -1.2), (10.6, -5.6), (7.6, -2.8), (4.6, -1.3), (1.8, -1.4)))
        s.put(m, IRON[2])
        s.put(m & s.poly(j((-2, 3), (3, 4), (8, 3), (11, 0), (11.6, -6), (8.8, -2.4), (6.0, 0.2), (3, 0.9), (-2, 0.4))), IRON[light])

    ring = lambda x, rx, ry: s.blob(p(*[(x + rx * a, ry * b) for a, b in
                                        ((-1, 0), (-0.7, -0.72), (0, -1), (0.7, -0.72), (1, 0), (0.7, 0.72), (0, 1), (-0.7, 0.72))])) & full
    ry = 5.4 + 1.6 * maw
    for y in (-2.6, 2.4):       # the far hooks, in shadow
        m = part(p((5.0, y - 1.8), (8.2, y * 1.1 - 1.0), (9.6, y * 0.6), (8.0, y * 0.8 + 1.0), (5.0, y + 1.8)))
        s.put(m, IRON[1])
    lip = ring(3.6, 4.6, ry + 1.4)
    s.put(R.dilate(lip) & ~lip & full, K.INK)
    s.put(lip, skin.crust[1])
    cup = part(p((-6.8, -5.2), (-3.4, -7.4), (1.4, -ry - 1.6), (3.2, -ry - 1.2), (0.8, -3.0), (0.2, 0.2), (0.8, 3.2), (3.2, ry + 1.2),
                 (1.0, ry + 1.4), (-3.2, 6.4), (-6.4, 4.8), (-7.6, 0.0)), ring=skin.crust[0])
    s.put(R.dilate(cup) & ~cup & ~lip & full, K.INK)
    s.put(cup, skin.crust[2])
    s.put(cup & s.poly(p((-9, 2.6), (4, 1.8), (4, 12), (-9, 12))), skin.crust[1 if flip > 0 else 3])
    s.put(cup & s.poly(p((-9, -12), (4, -12), (4, -5.0), (0.2, -4.6), (-6.8, -4.2))), skin.crust[3 if flip > 0 else 1])
    s.put(ring(3.8, 3.6, ry), skin.throat[0])
    s.put(ring(3.6, 2.9, ry - 1.2), skin.throat[1])
    s.put(ring(3.2, 1.8, ry - 3.0), skin.throat[2])
    hook(-1, 4 if flip > 0 else 3)
    hook(1, 3)
    n = part(p((-1.8, 0.2), (0.6, -0.6), (3.6, 0.2), (6.2, 2.8), (3.0, 2.4), (0.6, 3.0), (-1.8, 2.8)))      # the near hook
    s.put(n, IRON[2])
    s.put(n & s.poly(p((-3, -2), (3, -2), (7, 3.2), (3.0, 1.2), (-3, 1.4))), IRON[4])
    if eye == "slit" and skin.hot:
        ln = s.line(p((-4.4, -3.4))[0], p((-2.4, -2.4))[0]) & full
        s.put(R.dilate(ln) & cup, skin.crust[0])
        s.put(ln, E[4])


def worm(pts, deg, r=8.0, maw=0.5, skin=None, roll=0.0, size=1.0, eye="slit", under=None, over=None, off=(0, 0), clip=None,
         slack=0.0, flip=1, spikes=True):
    s = SPR()
    skin = skin or Skin()
    if under:
        under(s)
    c, d = tube(s, pts, r, skin, roll=roll, clip=clip, flip=flip, spikes=spikes)
    head(s, (c[-1][0] + off[0], c[-1][1] + off[1]), deg, skin, maw, size, eye, clip, slack, flip)
    if over:
        over(s)
    s.rgba[FLOOR + OY:] = 0
    return s


# --- the floor --------------------------------------------------------------------------------
def slab(s, x, y, w, h, deg, tone=2, mat=SOOT, ink=True):
    """A broken floor plate: lit top face, dark front edge. (x, y) = middle of its top."""
    p = lambda *q: T((x, y), deg, *q)
    m = s.poly(p((-w * 0.5, 0.4), (-w * 0.36, -0.6), (w * 0.44, -0.4), (w * 0.52, h * 0.5), (w * 0.3, h), (-w * 0.4, h * 0.9)))
    m &= s.rect(-7, -7, 54, FLOOR - 1)
    rim = R.dilate(m) & ~m & s.rect(-8, -8, 55, FLOOR - 1)
    s.put(rim if ink else rim & ~s.alpha, K.INK)
    s.put(m, mat[tone])
    s.put(m & s.poly(p((-w, -3), (w, -3), (w, h * 0.32), (-w, h * 0.38))), mat[tone + 2])
    return m


def chunk(s, x, y, w=3, h=3, tone=2, hot=False):
    m = s.rect(x, y, x + w - 1, y + h - 1)
    if w > 2:
        m &= ~s.px((x, y), (x + w - 1, y + h - 1))
    s.put(R.dilate(m) & ~m, K.INK)
    s.put(m, E[3] if hot else SOOT[tone])
    s.put(m & ~R.shift(m, 0, 1), E[4] if hot else SOOT[tone + 2])


def puff(s, x, y, r, tone=2):
    """Ash thrown up: a chunk of it, no outline."""
    m = s.blob([(x - r, y + r * 0.7), (x - r * 0.8, y - r * 0.3), (x, y - r), (x + r * 0.8, y - r * 0.4), (x + r, y + r * 0.7)]) & ~s.alpha
    s.put(m, ASH[tone])
    s.put(m & ~R.shift(m, 0, 1), ASH[tone + 1])


def burrow(i, blow=0.0, sink=0.0):
    """A low ridge of lifted floor plates. The plates stay put on the ground, so they slide back under the crest.
    blow: how hard it breathes out through the crest (0..1), sink: how far the spike is down."""
    s = SPR()
    env = lambda x: max(0.0, 1 - abs((x - 26.0) / (11.0 if x > 26 else 17.0)) ** 1.5) * (1.0 + 0.5 * blow)
    floor = s.rect(0, 0, 47, 46)
    m = s.poly([(8, 48)] + [(x, FLOOR - 0.6 - 3.6 * env(x)) for x in range(9, 38)] + [(38, 48)]) & floor
    s.put(R.dilate(m) & ~m & floor, K.INK)
    s.put(m, E[1])
    s.put(m & s.rect(16, 0, 32, 47), E[3])
    s.put(m & s.rect(22, 0, 29, 47), E[4])
    for k in range(6):
        x = 41.5 - 8 * k - i
        if 10 < x < 37:
            e = env(x)
            slab(s, x, FLOOR - 1.6 - 2.6 * e, 6.6, 3.0, (-24 if x < 26 else 26) * (1.0 - 0.5 * e), 2, ink=False)
    # the tip of a back spike cuts through between them
    art = ("44...", "3443.", ".3443", ".2344", ".2234")
    y = 40 + (0, 0, 1, 1, 1, 0, 0, 0)[i] + int(round(sink))
    sp = s.px(*[(22 + a, y + b) for b, row in enumerate(art) for a, ch in enumerate(row) if ch != "."])
    s.put(R.dilate(sp) & ~sp & s.rect(0, 0, 47, y + 4), K.INK)
    s.stamp(art, 22, y, {c: BAS[int(c)] for c in "234"}, s.rect(0, 0, 47, 46))
    return s


DOME = (((-1.0, 0.0), (-0.88, 0.40), (-0.38, 0.36), (-0.55, 0.0)),              # unit slabs of the bulge: x -1..1, height 0..1
        ((0.44, 0.40), (0.82, 0.52), (1.0, 0.0), (0.52, 0.0)),
        ((-0.55, 0.0), (-0.38, 0.36), (0.14, 0.50), (-0.10, 0.0)),
        ((-0.10, 0.0), (0.14, 0.50), (0.44, 0.40), (0.52, 0.0)),
        ((-0.88, 0.40), (-0.56, 0.82), (-0.10, 0.98), (0.14, 0.50), (-0.38, 0.36)),
        ((-0.10, 0.98), (0.30, 1.0), (0.62, 0.82), (0.82, 0.52), (0.44, 0.40), (0.14, 0.50)))


def rumble(i):
    """The floor bulges, its slabs drift apart and tilt; the last frame is about to burst."""
    s = SPR()
    h = (5.0, 7.6, 9.4, 10.4, 11.4, 12.6, 14.6)[i]
    a = (0.2, 0.5, 0.8, 1.2, 1.7, 2.3, 3.0)[i]
    w = (11.0, 12.0, 12.6, 12.8, 13.2, 13.4, 13.8)[i]
    floor = s.rect(0, 0, 47, 46)
    at = lambda x, y: (24 + x * w, FLOOR - y * h)
    m = s.poly([at(x, y) for x, y in ((-0.95, -0.3), (-0.86, 0.4), (-0.52, 0.8), (-0.1, 0.98), (0.3, 1), (0.62, 0.8), (0.8, 0.5), (0.96, -0.3))]) & floor
    s.put(R.dilate(m) & ~m & floor, K.INK)
    s.put(m, E[(1, 2, 2, 3, 3, 4, 5)[i]])
    s.put(m & s.ell(25, 47 - h * 0.5, w * (0.32 + 0.06 * i), h * (0.36 + 0.05 * i)), E[(2, 3, 3, 4, 4, 5, 5)[i]])
    tilt = (-5, 7, -2, 3, -6, 9)
    for k, q in enumerate(DOME):
        cx, cy = sum(x for x, _ in q) / len(q), sum(y for _, y in q) / len(q)
        low = k < 4
        ox, oy = 24 + cx * w + cx * a * 1.3, FLOOR - cy * h - (0.3 if low else 1.2) * a
        pts = T((ox, oy), tilt[k] * a, *[((x - cx) * w * 0.94, -(y - cy) * h * 0.94) for x, y in q])
        g = s.poly(pts) & floor & s.rect(1, 0, 46, 46)
        s.put(R.dilate(g) & ~g & ~s.alpha & floor, K.INK)
        s.put(g, SOOT[3])
        s.put(g & ~R.shift(g, 0, -2), SOOT[2])
        s.put(g & ~R.shift(g, 0, 1 if low else 2), SOOT[4])
    # small stones hop, each at its own time; in the end they hang in the air
    for k, (x, high, size, hot) in enumerate(((9, 12, 3, False), (26, 18, 2, True), (35, 13, 3, False), (15, 9, 2, False), (39, 7, 2, False))):
        u = (i * 0.37 + k * 0.29) % 1.0 if i < 5 else 0.5
        y = 44 - (high * (0.5 + 0.1 * i) + (6 if i == 6 else 0)) * 4 * u * (1 - u) - (2 if i > 2 else 0)
        if y < 41:
            chunk(s, x + (i // 2) * (1 if x > 24 else -1), int(round(y)), size, size, hot=hot)
    return s


def rubble(*items):
    def fx(s):
        for it in items:
            slab(s, *it) if isinstance(it[2], float) else chunk(s, *it)
    return fx


def piece(s, pts, t0, t1, skin, r=8.0, **kw):
    tube(s, pts, r, skin, t0, t1, **kw)


def deaths():
    """It comes up once more to its full height, and the heat goes out of it from the floor upwards: a column of cold
    crust with a last glow in its throat. Then that is out as well, and a column it was."""
    a = worm([(11, 38), (12.6, 42.4), (18, 42), (22, 36.4), (24.6, 31)], -40, 7.8, 1.0, Skin(2), eye="none", size=0.88)
    REAR = [(15, 45), (19, 44), (23, 40), (25, 34), (23.6, 27), (21, 20)]

    def column(below, throat, hot=2, **kw):
        lit = worm(REAR, -112, 7.8, 1.0, Skin(hot), eye="none", size=0.9, **kw)
        grey = worm(REAR, -112, 7.8, 1.0, Skin(throat, cold=True), eye="none", size=0.9, **kw)
        m = lit.rect(-8, below, 55, 55)
        lit.rgba[m] = grey.rgba[m]
        edge = lit.rect(-8, below - 1, 55, below) & lit.alpha & (lit.rgba[..., :3] != K.INK[:3]).any(-1)
        if throat and below > 12:
            lit.put(edge, E[3])
        return lit
    c1, c2, c3 = column(44, 0.5), column(33, 0.5, 1.5), column(0, 0.5)
    puff(c2, 11, 44, 2.0)
    puff(c3, 9, 43, 2.4)
    puff(c3, 31, 44.6, 1.8)
    for path in (((20, 30), (23, 32), (22, 35), (26, 37)), ((17, 41), (20, 39), (23, 42))):
        c3.put(c3.line(*path) & R.erode(c3.alpha), COLD[0])
    dead, cold = Skin(0, cold=True), Skin(0.5, cold=True)
    b = SPR()                                       # it breaks where it was thinnest
    piece(b, [(9, 43), (12.6, 44), (17, 42.6)], 0.0, 0.36, dead, 7.6)
    piece(b, [(20, 39), (22.6, 35), (22.4, 30)], 0.42, 0.76, cold, 7.4)
    head(b, (18.6, 20.6), -140, cold, 0.9, 0.88, "none", slack=8)
    chunk(b, 29, 27, 3, 3)
    chunk(b, 12, 31, 2, 2)
    puff(b, 30, 44.4, 2.6)
    c = SPR()
    head(c, (33.4, 38.4), 36, cold, 0.5, 0.88, "none", slack=6)
    piece(c, [(7, 44.4), (10, 44), (13, 43.4)], 0.0, 0.36, dead, 7.4)
    piece(c, [(17.6, 42), (21, 39.8), (25.4, 40.4)], 0.42, 0.76, cold, 7.4)
    slab(c, 13.4, 36.4, 9.0, 4.4, -34, 1, COLD)
    puff(c, 43, 44, 2.8)
    puff(c, 1, 44.6, 2.0)
    out = [a, c1, c2, c3, b, c]
    for k, y in enumerate((0.0, 1.0, 1.0)):         # a heap of dull crust round one last seam, and then not even that
        d = SPR()
        head(d, (33.6, 41.8 + y), 46, dead, 0.3, 0.84, "none")
        piece(d, [(8, 45), (11, 44.6), (14, 44.4)], 0.0, 0.34, dead, 7.0)
        piece(d, [(17.4, 43.6 + y), (21.4, 42 + y), (26, 43 + y)], 0.42, 0.76, cold if k < 2 else dead, 6.8)
        slab(d, 13.6 - y, 39.0 + y, 9.0, 4.4, -24, 1, COLD)
        slab(d, 29.6, 43.4 + 0.4 * y, 7.4, 4.0, 14, 1, COLD)
        for x, yy, q in (((22, 30, 2.0),), ((23, 25, 1.8), (21, 32, 1.2)), ((24, 19, 1.4), (22, 27, 1.0)))[k]:
            puff(d, x, yy, q, 1)
        out.append(d)
    for f in out:
        f.rgba[FLOOR + OY:] = 0
    return out


def frames():
    above = SPR().rect(-8, -8, 55, FLOOR - 1)
    hot = Skin(1.5)
    ridge = [burrow(i) for i in range(8)]
    # It comes up for air without coming up: the crest lifts, sparks and steam go out of it, the spike ducks.
    air = [burrow(i, blow, sink) for i, (blow, sink) in enumerate(((0.0, 0), (0.2, 1), (0.5, 2), (1.0, 3), (0.9, 3), (0.5, 2), (0.2, 1), (0.0, 0)))]
    for i, items in ((2, ((25, 38, 1.6),)), (3, ((24, 33, 2.4), (29, 36, 1.6))), (4, ((22, 29, 2.6), (28, 32, 1.8))), (5, ((20, 26, 2.0), (26, 28, 1.4))), (6, ((18, 23, 1.4),))):
        for x, y, q in items:
            puff(air[i], x, y, q, 3)
    for i, x, y in ((3, 31, 31), (4, 33, 27), (5, 34, 29), (3, 20, 32), (4, 17, 30)):
        air[i].put(air[i].px((x, y), (x + 1, y)), E[3 if i < 5 else 2])
    UP = [(23, 52), (23.4, 46), (23.8, 39), (24, 32), (24, 25), (24, 18)]
    TURN = [(15.5, 46), (18.4, 43.4), (22.8, 39.4), (25, 34.4), (24.6, 30), (24, 26.4)]
    LASH = [(31.6, 45), (28, 43.4), (24, 40), (22.4, 35.6), (22.8, 31), (24.6, 26.8)]
    FALL = [(15.5, 30.5), (13.6, 35), (15.4, 40.4), (20.6, 41.6), (24.6, 36), (26.6, 32.4)]
    shaft = ((15, 46, 15, 34, E[2]), (33, 46, 33, 30, E[2]), (12, 46, 12, 40, ASH[2]), (36, 46, 36, 38, ASH[2]))
    erupt = [worm(UP, -90, 7.4, 1.0, Skin(2), clip=above, size=0.92, under=rubble((13.6, 39.0, 7.0, 4.6, -66), (34.6, 39.0, 7.0, 4.6, 64)),
                  over=lambda s: (rubble((15.0, 43.0, 8.0, 4.6, -34), (33.6, 43.2, 8.0, 4.6, 32), (6, 26, 3, 3), (39, 23, 3, 3), (10, 15, 2, 2), (35, 12, 2, 2, 2, True))(s),
                                  streaks(s, *shaft))),
             worm(mix(UP, TURN, 0.5), -91, 7.6, 1.0, hot, size=0.88, over=rubble((1, 30, 3, 3), (44, 28, 3, 3), (7, 11, 2, 2))),
             worm(TURN, -92, 7.6, 1.0, hot, size=0.84), worm(mix(TURN, LASH, 0.5), -86, 7.5, 0.5, hot, size=0.84),
             worm(LASH, -78, 7.4, 1.0, hot, size=0.84), worm(FALL, -36, 7.6, 0.6, Skin(1), size=0.88)]
    lying = lambda b, maw, sk, slack, dy=0.0, **kw: worm(
        [(12.6, 38 - 1.8 * b), (13, 42), (16, 41.4 - 0.4 * b), (19.6, 36 - b * 0.6 + dy), (24.6, 34.4 - b * 0.5 + dy), (28, 39 + b * 0.3)], 22, 7.8, maw, Skin(sk), roll=0.15,
        slack=slack, size=0.82, flip=-1, spikes=False, **kw)
    # It slaps down on its back. There it heaves and snaps at nothing, and every breath is a little dimmer.
    splat = [worm([(8, 41), (11, 43.6), (16, 42.6), (21, 40.4), (26.4, 40), (31, 42)], 14, 7.4, 1.0, Skin(1), roll=0.15, slack=12, size=0.82, flip=-1, spikes=False,
                  over=lambda s: [puff(s, *q) for q in ((1, 44.4, 2.6), (44, 44.4, 2.8), (48, 45.4, 1.6))]),
             lying(2.6, 0.4, 1, 2, -1.6)]
    heave = []
    for i in range(6):
        b = 1 - K.cos(2 * math.pi * i / 6)
        heave.append(lying(b, 0.55 + 0.25 * b, 0.5 if i != 3 else 1, 4 + 3 * b))
    struck = [worm([(10.4, 36), (12, 41), (16, 42), (20.6, 38.4), (25.4, 37.6), (30, 40.6)], 34, 7.8, 1.0, Skin(2), roll=0.15, slack=14, size=0.82, flip=-1, spikes=False),
              lying(2.4, 0.9, 1.5, 9, -1.0)]
    D0 = [(12.4, 32), (13, 38), (17.6, 39), (22, 34), (27, 35), (28.6, 41)]
    D1 = [(14, 24), (18, 27), (22, 32), (25, 40), (26.4, 48), (27, 60)]
    D2 = [(18, 34), (21, 36), (23.6, 39.4), (25, 46), (26, 56), (27, 66)]
    D3 = [(22, 42), (23, 43.6), (24.6, 46), (25.4, 52), (26, 60), (27, 70)]
    dive = [worm(mix([(12.6, 36), (13, 42), (16, 41), (19.6, 35), (24.6, 33.4), (28, 39)], D0, 0.5), 50, 7.7, 0.8, Skin(1), size=0.86, clip=above),
            worm(D0, 80, 7.6, 0.3, clip=above, size=0.88, over=rubble((36.0, 43.6, 6.0, 4.0, 22), (20.0, 44.2, 6.0, 4.0, -18))),
            worm(mix(D0, D1, 0.6), 86, 7.7, 0.3, clip=above, over=rubble((17.0, 43.6, 7.0, 4.0, -30), (36.0, 43.0, 7.0, 4.0, 28), (40, 34, 3, 3), (9, 36, 2, 2))),
            worm(D1, 90, 7.8, 0.3, clip=above, over=rubble((17.0, 43.6, 7.0, 4.0, -24), (35.0, 43.6, 7.0, 4.0, 20), (43, 37, 3, 3), (6, 40, 2, 2))),
            worm(D2, 90, 7.8, 0.3, clip=above, over=rubble((18.0, 43.6, 8.0, 4.0, -24), (33.0, 43.4, 8.0, 4.0, 20))),
            worm(D3, 90, 7.4, 0.3, clip=above, over=rubble((19.0, 44.2, 8.0, 4.0, -12), (31.0, 44.0, 8.0, 4.0, 10)))]
    return dict(burrow=ridge, burrow_look=air, rumble=[rumble(i) for i in range(7)], erupt=erupt, exposed=splat + heave, exposed_hit=struck, dive=dive,
                death=deaths())


ENEMIES = {"slagworm": frames}
