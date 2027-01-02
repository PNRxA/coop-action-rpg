"""The last boss, the Soughmother: a vast wind-ray that swallowed a procession's lanterns.

A rig of hand-shaped parts in cell pixels, facing right: whip tail, far wing, hanging lamps, body
disc with bone back plates and a windowed belly, gills, jaw, head with two cephalic horns, near
wing. The body, the head and the tail root fill the hurtbox (columns 21-130, rows 64-103).

A wing is a membrane over bone spars. A pose names the spot of every spar tip (leading edge
first), so each key pose is composed by hand; loops run through such key poses with the trailing
spars a little late. A panel between two spars has coordinates (u across, v along the spars), in
which its shading, its rips and its burning rags are written: they stay put through all poses.

Three states: 1 whole, small ember windows; 2 ripped wings, the back split open on hot light; 3
burning rags on bare spars, the belly open on a blazing core, bone shards circling her.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
from artkit import EMBER, INK, TEAL
from redraw import gale_kit as G

R = K.R
S = 160
FLOOR = 103                                 # the last row she may touch when she lies on the floor
MID = (76, 84)                              # middle of the hurtbox: the body turns about it
WHITE = K.hx("ffffff")
# The party's lanterns shine on her from close by and lift every tone two- or threefold: the hide lives
# on its three darkest tones, the skin on saturated middle ones, and only thin planes of bone are pale.
HIDE = K.ramp("150f2c", "221848", "33265f", "483a80", "6f5eaa", "a596d2")       # deep indigo
BELLY = K.ramp("26183a", "46305a", "674766", "8e6a7c", "b8948f", "dcc0ac")      # duskier, ribbed underside
VEIL = K.ramp("2c0e3a", "5a1850", "8f2860", "c0406c", "e0708a", "f4b0a8")       # wing membrane
CHAR = K.ramp("24102e", "3c1438", "5e1f44", "833048", "a84c52", "cc7a70")       # the same, scorched
OSS = K.ramp("33263f", "5c4958", "8c7674", "bca68c", "e4d5b2", "fbf3da")        # old bone: spars, plates, ribs
IRON = K.ramp("1d1528", "3b2632", "694038", "a06a3c", "cf9c4e", "dbc487")


CANVAS = lambda: K.Spr(S)  # noqa: E731


def capsule(s, a, b, r0, r1):
    """`raster.tapered` on a plain canvas, or on one that has its own origin."""
    return s.tapered(a, b, r0, r1) if hasattr(s, "tapered") else R.tapered(s.w, s.h, a, b, r0, r1)


def lerp(a, b, t):
    return a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t


def mix(p, q, t):
    """Between two lists of points."""
    return [lerp(a, b, t) for a, b in zip(p, q)]


class Rig:
    """The canvas with her body transform. Nothing is drawn on the cell's outer 2 px or, for
    `floor` poses, under the floor line."""

    def __init__(self, dx=0, dy=0, rot=0.0, sx=1.0, sy=1.0, floor=False, phase=1, f=0):
        self.s = CANVAS()
        self.t = (dx, dy, rot, sx, sy)
        self.phase, self.f, self.floor = phase, f, floor
        self.clip = self.s.rect(3, 3, S - 4, FLOOR - 1 if floor else S - 4)
        self.ring = self.s.rect(2, 2, S - 3, FLOOR if floor else S - 3)
        if hasattr(self.s, "whole"):                    # a roomier canvas (redraw/afterlit_kit.py)
            self.ring = self.s.whole() & (self.s.rect(-999, -999, 999, FLOOR) if floor else True)
            self.clip = R.erode(self.ring)

    def B(self, *pts):
        """Body coordinates (her glide pose in the cell) -> cell."""
        dx, dy, rot, sx, sy = self.t
        return K.xform(pts, (MID[0] + dx, MID[1] + dy), rot, sx, sy, MID)

    def part(self, m, ramp, seam=None, **kw):
        m = m & self.clip
        if not m.any():
            return m
        s = self.s
        edge = R.dilate(m) & ~m & self.ring
        old = s.alpha
        s.put(edge & ~old, INK)
        s.put(edge & old, ramp[0] if seam is None else seam)
        s.solid(m, ramp, outline=None, **kw)
        return m

    def flat(self, m, col, ink=True):
        m = m & self.clip
        s = self.s
        if ink:
            s.put(R.dilate(m) & ~m & ~s.alpha & self.ring, INK)
        s.put(m, col)
        return m


# --- wings ----------------------------------------------------------------------------------------
# where the spars leave the body, leading edge first; the last point is where the skin ends
NEAR_ROOT = [(83, 71), (77, 72), (70, 74), (62, 77), (53, 80), (32, 88)]
FAR_ROOT = [(100, 66), (90, 64), (80, 63), (69, 63), (46, 67)]
# rips of state 2: {panel: polygons in (u, v)}; v > 1 cuts through the trailing edge
RIPS_NEAR = {0: [[(0.3, 1.1), (0.42, 0.72), (0.34, 0.5), (0.58, 0.6), (0.64, 0.84), (0.9, 1.1)]],
             1: [[(0.34, 1.1), (0.5, 0.74), (0.42, 0.56), (0.74, 0.5), (0.8, 0.34), (1.1, 0.42), (1.1, 1.1)]],
             2: [[(-0.1, 1.1), (-0.1, 0.4), (0.2, 0.3), (0.3, 0.52), (0.56, 0.6), (0.5, 0.8), (0.78, 1.1)]],
             3: [[(0.36, 0.44), (0.62, 0.36), (0.72, 0.56), (0.5, 0.7)]]}
RIPS_FAR = {0: [[(0.2, 1.1), (0.36, 0.66), (0.3, 0.46), (0.6, 0.3), (0.66, 0.6), (0.9, 1.1)]],
            1: [[(0.4, 1.1), (0.52, 0.7), (1.1, 0.46), (1.1, 1.1)]],
            2: [[(-0.1, 1.1), (-0.1, 0.44), (0.3, 0.62), (0.44, 1.1)]]}
BROKEN = {2: 0.5}                           # and the spar that went with them
# rags of state 3: what is left of a panel
RAGS = ([(0, 0), (1, 0), (1, 0.62), (0.86, 0.4), (0.7, 0.56), (0.52, 0.24), (0.36, 0.46), (0.2, 0.34), (0.1, 0.7),
         (0, 0.98)],
        [(0, 0), (1, 0), (1, 0.9), (0.84, 0.66), (0.76, 0.36), (0.58, 0.5), (0.4, 0.2), (0.22, 0.5), (0, 0.42)],
        [(0, 0), (1, 0), (1, 0.44), (0.8, 0.56), (0.6, 0.26), (0.42, 0.62), (0.3, 0.4), (0.16, 0.84), (0, 0.72)],
        [(0, 0), (1, 0), (1, 0.8), (0.8, 0.5), (0.6, 0.62), (0.4, 0.3), (0.2, 0.52), (0, 0.6)])


class Wing:
    def __init__(self, r, tips, bow, near, scallop=0.16, snap=None):
        """tips: spar ends in the cell; bow: how far each spar bends to its left (px at the middle,
        one number or one per spar); snap: {spar: length left} for broken ones."""
        self.r, self.near, self.scallop, self.snap = r, near, scallop, snap or (BROKEN if r.phase == 2 else {})
        root = r.B(*(NEAR_ROOT if near else FAR_ROOT))
        n = len(tips)
        bow = bow if isinstance(bow, (list, tuple)) else [bow * (1 - 0.13 * i) for i in range(n)]
        self.spars = []
        for a, b, w in zip(root, tips, bow):
            ll = math.hypot(b[0] - a[0], b[1] - a[1]) + 1e-6
            nx, ny = (b[1] - a[1]) / ll, -(b[0] - a[0]) / ll
            c = ((a[0] * 0.55 + b[0] * 0.45) + nx * 2 * w, (a[1] * 0.55 + b[1] * 0.45) + ny * 2 * w)
            self.spars.append([lerp(lerp(a, c, t / 14), lerp(c, b, t / 14), t / 14) for t in range(15)])
        # the skin's rear seam runs along the body
        a, b = root[n - 1], root[n]
        self.lines = self.spars + [[lerp(a, b, t / 14) for t in range(15)]]

    def at(self, i, v):
        ln = self.lines[i]
        v = min(max(v, 0), 1.12) * 14
        k = min(int(v), 13)
        return lerp(ln[k], ln[k + 1], v - k)

    def P(self, i, pts):
        return [lerp(self.at(i, v), self.at(i + 1, v), u) for u, v in pts]

    def edge(self, u):
        return 0.97 - self.scallop * 4 * u * (1 - u)

    def dense(self, pts):
        """Points along the straight (u, v) edges, so they follow the curved spars."""
        out = []
        for a, b in zip(pts, pts[1:] + pts[:1]):
            out += [lerp(a, b, k / 5) for k in range(5)]
        return out

    def draw(self):
        r, s, ph = self.r, self.r.s, self.r.phase
        ramp = CHAR if ph == 3 else VEIL
        lo = 0 if self.near else -1
        us = [k / 10 for k in range(11)]
        vs = [k / 10 for k in range(10)]
        for i in reversed(range(len(self.spars))):
            full = s.poly(self.P(i, [(0, v) for v in vs] + [(u, self.edge(u)) for u in us]
                                 + [(1, v) for v in reversed(vs)])) & r.clip
            mem = full
            if ph == 2:
                for rip in (RIPS_NEAR if self.near else RIPS_FAR).get(i, ()):
                    mem = mem & ~s.poly(self.P(i, self.dense(rip)))
            elif ph == 3:
                rag = RAGS[(i + (0 if self.near else 2)) % 4]
                rag = [(u, v + (0.03 * ((r.f + k) % 3 - 1) if 0 < u < 1 and v else 0)) for k, (u, v) in enumerate(rag)]
                mem = mem & s.poly(self.P(i, self.dense(rag)))
            cut = min(self.snap.get(i, 1), self.snap.get(i + 1, 1))
            if cut < 1 and ph == 3:
                mem = mem & s.poly(self.P(i, self.dense([(0, 0), (1, 0), (1, cut), (0, cut)])))
            if not mem.any():
                continue
            old = s.alpha
            ring = R.dilate(mem) & ~mem & r.ring
            s.put(ring & ~old, INK)
            s.put(ring & old, ramp[0])
            s.put(mem, ramp[2 + lo])
            # each panel is a trough: dark behind its leading spar, light where it rises to the next
            s.put(mem & s.poly(self.P(i, self.dense([(0, 0), (0.34, 0.12), (0.26, 0.6), (0.36, 1.1), (0, 1.1)]))),
                  ramp[1 + lo])
            s.put(mem & s.poly(self.P(i, self.dense([(1, 0.3), (0.74, 0.55), (0.62, 1.1), (1, 1.1)]))), ramp[3 + lo])
            if ph < 3:                                                  # pale hem on the trailing edge
                hem = mem & ~s.poly(self.P(i, [(0, 0), (0, 0.9)] + [(u, self.edge(u) - 0.075) for u in us]
                                           + [(1, 0.9), (1, 0)]))
                s.put(hem, ramp[(4 if self.near else 2)])
            else:                                                       # the rags burn from their hems
                gone = full & ~mem
                burn = mem & R.dilate(gone | ~(full | R.dilate(mem) & old), diag=True) & R.dilate(gone)
                s.put(mem & R.dilate(R.dilate(gone)), EMBER[1 if not self.near else 2])
                s.put(burn, EMBER[3 if self.near else 2])
        self.bones()

    def bones(self):
        r, s = self.r, self.r.s
        for i in reversed(range(len(self.spars))):
            tone = (4 if i == 0 else 3, 3 if i == 0 else 2, 1) if self.near else (2, 2, 1)
            ln = self.spars[i]
            keep = self.snap.get(i, 1.0)
            ln = ln[:max(2, round(14 * keep) + 1)]
            w0, w1 = ((2.1, 1.0) if i == 0 else (1.5, 0.75)) if self.near else ((1.6, 0.8) if i == 0 else (1.1, 0.7))
            m = s.limb(ln, w0, w1) | s.line(*ln)
            m |= s.ell(*ln[min(6, len(ln) - 1)], w0 + 0.7, w0 + 0.7)            # knuckle
            m &= r.clip
            ring = R.dilate(m) & ~m & r.ring
            old = s.alpha
            s.put(ring & ~old, INK)
            s.put(ring & old & ~R.shift(m, 0, -1), (VEIL if r.phase < 3 else CHAR)[0 if self.near else 0])
            s.put(m, OSS[tone[1]])
            s.put(m & ~R.shift(m, 0, 1) & R.shift(m, 0, -1), OSS[tone[0]])
            s.put(m & ~R.shift(m, 0, -1) & R.shift(m, 0, 1) & R.shift(m, 0, 2), OSS[tone[2]])

    def flames(self, which):
        """State 3: spar ends that burn."""
        r, s = self.r, self.r.s
        for n, i in enumerate(which):
            if self.snap.get(i, 1) < 1:
                continue
            x, y = self.spars[i][-1]
            h = 6 + (r.f + n) % 3
            r.flat(s.poly([(x - 2.5, y + 1), (x - 2.2, y - h * 0.5), (x + 0.6, y - h), (x + 2.6, y - h * 0.4),
                           (x + 2, y + 2)]),
                   EMBER[3], ink=False)
            r.flat(s.poly([(x - 1.2, y + 1), (x, y - h * 0.5), (x + 1.6, y + 1)]), EMBER[5], ink=False)


# --- body parts -----------------------------------------------------------------------------------
BODY = [(20, 87), (23, 76), (33, 68), (47, 62.5), (66, 60), (86, 60), (102, 62), (113, 67), (117, 80), (114, 95),
        (104, 101.5), (86, 104), (64, 104), (43, 102.5), (28, 97)]
UNDER = [(18, 91), (34, 91), (54, 88), (78, 88), (98, 86), (120, 84), (120, 110), (18, 110)]
# back plates: (x of the front foot, foot y, length, height), rear one first
PLATES = [(39, 67, 10, 6), (51, 63, 12, 8), (64, 61, 13, 10), (78, 60.5, 14, 11), (92, 61, 14, 10)]
PLATES_LEFT = {1: (1, 1, 1, 1, 1), 2: (1, 0.45, 1, 0.5, 0), 3: (0, 0.4, 0, 0.45, 0)}      # height kept


def plates(r):
    s = r.s
    for (x, y, w, h), k in zip(PLATES, PLATES_LEFT[r.phase]):
        if not k:
            continue
        if k == 1:
            pts = [(x, y + 3), (x - 1, y - h * 0.35), (x - w * 0.55, y - h), (x - w - 3, y - h * 0.95),
                   (x - w - 1, y - h * 0.3), (x - w, y + 3)]
        else:                                                           # sheared off
            pts = [(x, y + 3), (x - 1, y - h * k), (x - w * 0.3, y - h * k * 0.5), (x - w * 0.5, y - h * k * 1.2),
                   (x - w * 0.8, y - h * k * 0.3), (x - w, y + 3)]
        r.part(s.poly(r.B(*pts)), OSS, tones=(1, 2, 3, 4), radius=4)


def windows(r, lit):
    """The swallowed lamps behind the belly skin, between bone ribs."""
    s = r.s
    a, b, c = {0: (1, 1, 2), 1: (2, 3, 4), 2: (3, 4, 5)}[lit]
    for k, x in enumerate((33, 45, 57, 69, 81)):
        y = (95.5, 96, 96, 95.5, 94.5)[k]
        w, h = ((4.2, 3.4), (4.2, 3.4), (5.0, 4.4))[lit]
        pts = r.B((x - w, y), (x - w * 0.4, y - h), (x + w * 0.5, y - h * 0.9), (x + w, y), (x + w * 0.4, y + h),
                  (x - w * 0.5, y + h * 0.9))
        m = s.poly(pts) & r.clip
        s.put(R.dilate(m) & r.clip, BELLY[0])
        s.put(m, EMBER[a])
        x0, y0 = r.B((x + 0.4, y + 0.4))[0]
        s.put(s.ell(x0, y0, w * 0.62, h * 0.62) & m, EMBER[b])
        s.put(s.ell(x0, y0 + 0.4, w * 0.32, h * 0.36) & m, EMBER[c])


def core(r, k=1.0):
    """State 3: the belly has split open on the blaze. k: size of the opening."""
    s = r.s
    f = r.f % 3

    def hole(z, j):
        base = [(30, 93), (38, 86), (45, 88), (53, 82), (62, 85), (72, 80), (80, 85), (90, 83), (98, 91), (91, 97),
                (82, 101), (70, 99), (58, 102.4), (46, 99), (37, 99)]
        return s.poly(r.B(*[(65 + (x - 65) * z * (1 + 0.02 * ((i + j) % 3 - 1)), 92 + (y - 92) * z)
                            for i, (x, y) in enumerate(base)])) & r.clip

    m = hole(k, 0)
    s.put(R.dilate(R.dilate(m)) & s.alpha & r.clip, BELLY[0])
    s.put(m, EMBER[2])
    s.put(hole(k * 0.86, f), EMBER[3])
    s.put(hole(k * 0.66, f + 1), EMBER[4])
    x, y = r.B((66, 92))[0]
    s.put(s.ell(x, y, 13 * k + f, 5.5 * k) & m, EMBER[5])
    s.put(s.ell(x + 1, y, 8 * k + f, 3.6 * k) & m, WHITE)
    for x0, b in ((44, -1), (55, -0.5), (78, 0.6), (88, 1)):             # ribs before the fire
        rib = s.limb(r.B((x0 - b * 3, 79), (x0 + b, 91), (x0 - b * 2, 103)), 1.5, 1.0) & R.dilate(m)
        s.put(rib, OSS[0])
        s.put(rib & R.shift(rib, 1 if b > 0 else -1, 0), OSS[1])


def split_back(r):
    """State 2: the back is cracked open between the plates, light stands out of it."""
    s = r.s
    f = r.f % 2
    ends = r.B((88, 64), (79, 66), (72, 72), (62, 67), (55, 73), (45, 71))
    ends2 = r.B((94, 66), (90, 74), (94, 81))
    crack = s.limb(ends, 2.0, 0.8) | s.limb(ends2, 1.6, 0.8)
    m = s.poly(r.B((81, 56), (85, 64), (84, 68), (91, 67), (97, 70),
               (98, 64), (104, 57))) & r.clip | crack & s.alpha & r.clip
    s.put(R.dilate(R.dilate(m)) & s.alpha & r.clip, HIDE[0])
    s.put(s.poly(r.B((82, 62), (80, 54 - f), (85, 57), (87, 46 + 2 * f), (91, 53), (96, 40 + 3 * f), (98, 54),
                     (103, 49 - f), (102, 62)))
          & r.clip, EMBER[3])
    s.put(m, EMBER[3])
    s.put((s.limb(ends[:4], 1.0, 0.5) | s.line(*ends[:4])) & m, EMBER[5])
    s.put(s.poly(r.B((85, 60), (88, 52 + f), (91, 56), (95, 47 + f),
          (97, 57), (100, 58), (96, 67), (87, 66))) & r.clip, EMBER[4])
    s.put(s.poly(r.B((88, 60), (91, 58), (94, 53), (96, 60), (94, 65), (89, 65))) & r.clip, WHITE)


def gills(r, open_):
    s = r.s
    for k in range(4):
        x = 98.5 - 8.5 * open_ - (3 - k) * (4.4 + 1.7 * open_)
        h, w = (7, 9, 9, 7)[k] * (1 + 0.3 * open_), 0.7 + 1.5 * open_
        ln = r.B((x + 1.5, 79 - h), (x + 0.2, 79), (x - 2.5, 79 + h))
        m = s.limb(ln[:2], w * 0.7, w) | s.limb(ln[1:], w, w * 0.6)
        m &= r.clip
        s.put(R.dilate(m) & r.clip, HIDE[0])
        s.put(m, TEAL[1 if open_ < 0.25 else 2 if open_ < 0.6 else 4])       # they shine only when open
        if open_ >= 0.7:
            s.put(m & R.erode(m), TEAL[5])


HORNS = {"rest": [(3, -14), (13, -25), (26, -27), (36, -21), (38, -12)],
         "fwd": [(4, -13), (17, -18), (31, -18), (42, -13), (50, -5)],
         "up": [(3, -14), (4, -29), (13, -39), (26, -41), (36, -35)],
         "flare": [(1, -14), (4, -28), (13, -38), (25, -41), (34, -36)],
         "limp": [(4, -13), (17, -19), (29, -14), (36, -5), (35, 2)]}


def horn(r, H, pose, near):
    s = r.s
    pts = HORNS[pose] if isinstance(pose, str) else pose
    if not near:
        pts = [(x - 8, y - 6) for x, y in pts[:-1]]
    ln = K.spline(H(pts), closed=False, steps=6)
    n = len(ln)
    m = R.empty(r.s.w, r.s.h)
    for i in range(n - 1):
        a, b = i / n, (i + 1) / n
        m |= capsule(r.s, ln[i], ln[i + 1], 4.2 * (1 - a) + 1.0, 4.2 * (1 - b) + 1.0)
    r.part(m, HIDE, tones=(1, 2, 3, 4) if near else (0, 1, 2), radius=4, bias=0 if near else -0.15)
    tip = R.empty(r.s.w, r.s.h)
    for i in range(int(n * 0.55), n - 1):
        a, b = i / n, (i + 1) / n
        tip |= capsule(r.s, ln[i], ln[i + 1], 4.2 * (1 - a) + 1.0, 4.2 * (1 - b) + 1.0)
    tip &= m & r.clip
    s.put(tip, OSS[3 if near else 2])
    s.put(tip & ~R.shift(tip, 0, -1), OSS[2 if near else 1])
    if near:
        s.put(tip & ~R.shift(tip, 0, 1), OSS[4])


def head(r, at, deg, jaw=0.0, pose="rest", eye="idle", size=1.0, throat=1, layer="front"):
    """at: the neck joint; jaw: opening in degrees (the skull lifts by a third of it)."""
    s = r.s
    H = lambda pts: K.xform(pts, at, deg - jaw * 0.36, size, size)
    if layer == "back":
        horn(r, H, pose, False)
        return
    J = lambda pts: K.xform(pts, K.xform([(-6, 7)], at, deg, size, size)[0], deg + jaw * 0.7, size, size)
    if jaw > 6:                                                         # the maw: its far rim, then the throat
        up, lo = H([(25, 1)])[0], J([(29, 0)])[0]
        mid = lerp(lerp(up, lo, 0.5), H([(-2, 5)])[0], 0.42)
        maw = s.blob([up, lerp(lerp(up, mid, 0.55), lo, 0.12), mid, lerp(lerp(lo, mid, 0.55), up, 0.12), lo,
                      *J([(12, 6), (-4, 6)]),
                      *H([(-6, 2), (8, 0)])]) & r.clip
        s.put(R.dilate(maw) & ~s.alpha & r.ring, INK)
        s.put(maw, VEIL[1])
        gape = maw & R.shift(maw, 3, 0) & R.shift(maw, -3, 0)
        s.put(gape, K.hx("1c0a26"))
        x, y = lerp(mid, H([(0, 6)])[0], 0.42)
        k = min(jaw / 40, 1.3)
        if throat:
            for z, c in ((1.0, 1), (0.74, 2), (0.5, 3 if throat == 1 else 4), (0.26, 3 if throat == 1 else 5)):
                s.put(s.ell(x - 2 + 2 * z, y, 10 * k * z, 9 * k * z) & gape, EMBER[c])
    r.part(s.blob(J([(-4, -5), (9, -2), (24, -3), (31, -2), (30, 3), (20, 9), (7, 12), (-3, 10), (-8, 3)])), BELLY,
           tones=(1, 2, 3), radius=6)
    lip = s.limb(J([(2, -1.6), (16, -2.4), (30, -1.2)]), 1.0, 0.8) & r.clip
    s.put(lip, BELLY[4])
    r.part(s.blob(H([(-7, -15.5), (3, -18), (13, -15.5), (22, -9), (27.5, -1), (26, 4), (12, 6), (0, 9), (-7, 10),
                     (-12, 3), (-12, -8)])), HIDE,
           tones=(1, 2, 3, 4), radius=9)
    if jaw > 20:                                                        # baleen
        for i in range(4):
            a, b = H([(8.5 + i * 4.4, 5.4 - i * 0.7), (11 + i * 4.4, 5.0 - i * 0.8)])
            c = J([(12 + i * 4.4, 0)])[0]
            r.flat(s.poly([a, b, lerp(b, c, 0.36 - 0.03 * i)]), OSS[3])
    ridge = s.poly(H([(-9, -16), (6, -15.5), (18, -10), (26, -3), (22, -4),
                   (13, -8), (3, -9), (-7, -10)]))      # bone brow
    r.part(ridge, OSS, tones=(2, 3, 4), radius=3)
    E = H([(4, -7.4), (11, -6.6), (16, -2.6), (10, -1.4), (5, -3.4)])
    sock = s.poly(E) & r.clip
    s.put(R.dilate(sock) & r.clip & s.alpha, INK)
    a, b = {"idle": (EMBER[3], EMBER[4]), "hot": (EMBER[4], WHITE), "dim": (EMBER[1], EMBER[2]),
            "shut": (HIDE[1], HIDE[1]), "out": (INK, INK)}[eye]
    s.put(sock, a)
    s.put(sock & s.poly(H([(8, -8), (14, -6), (13, -2), (8, -2)])), b)
    if eye == "shut":
        s.put(s.line(*H([(5, -3), (10, -2), (15, -3)])) & r.clip, HIDE[4])
    horn(r, H, pose, True)


def tail(r, pts, k=1.0):
    s = r.s
    ln = K.spline(r.B((40, 85), (28, 87)) + list(pts), closed=False, steps=5)
    n = len(ln)
    m = R.empty(r.s.w, r.s.h)
    w = lambda i: 9.0 * (1 - i / n) ** 1.5 + 1.1
    for i in range(n - 1):
        m |= capsule(r.s, ln[i], ln[i + 1], w(i), w(i + 1))
    r.part(m, HIDE, tones=(1, 2, 3), radius=4)
    for i in range(int(n * 0.45), n - 2, 4):                                # bone knots
        r.flat(s.ell(*ln[i], w(i) * 0.45 + 0.7, w(i) * 0.45 + 0.7) & r.clip, OSS[3], ink=False)
    (ax, ay), (bx, by) = ln[-4], ln[-1]                                 # barb
    ll = math.hypot(bx - ax, by - ay) + 1e-6
    ux, uy = (bx - ax) / ll, (by - ay) / ll
    r.flat(s.poly([(bx - uy * 3 - ux * 2, by + ux * 3 - uy * 2), (bx + ux * 8, by + uy * 8),
                   (bx + uy * 3 - ux * 2, by - ux * 3 - uy * 2)]), OSS[4])


LAMP = ("..iii..",
        ".iIIIi.",
        "iabbbai",
        "iabcbai",
        "iabcbai",
        "iabbbai",
        ".iIIIi.",
        "...i...")


def lamp(r, x, y, lit=1):
    """One swallowed procession lantern; (x, y) is its ring."""
    s = r.s
    x, y = round(x) - 3, round(y)
    a, b, c = {0: (0, 1, 1), 1: (2, 3, 4), 2: (3, 4, 5)}[lit]
    m = R.empty(r.s.w, r.s.h)
    for j, row in enumerate(LAMP):
        m |= s.px(*[(x + i, y + j) for i, ch in enumerate(row) if ch != "."])
    r.flat(m, IRON[2])
    s.stamp(LAMP, x, y, {"i": IRON[3], "I": IRON[4], "a": EMBER[a], "b": EMBER[b], "c": EMBER[c]}, clip=r.clip)


def lamps(r, sway=0.0):
    """Lamps on cords under the belly; torn cords later on."""
    s, ph = r.s, r.phase
    if r.floor:
        return
    for k, (x, ln) in enumerate(((44, 10), (60, 17), (77, 11))):
        a = r.B((x, 100))[0]
        sw = sway * (0.7 + 0.2 * k)
        whole = ph == 1 or (ph == 2 and k != 1) or (ph == 3 and k == 0)
        n = ln if whole else 9
        pts = [a, (a[0] + sw * 0.4, a[1] + n * 0.6), (a[0] + sw, a[1] + n + 2)]
        m = s.line(*pts) & r.clip
        s.put(R.dilate(m) & ~s.alpha & r.ring, INK)
        s.put(m, G.ROPE[3])
        if whole:
            lamp(r, a[0] + sw, a[1] + n + 2, 1 if ph == 1 else 2)
        else:
            x0, y0 = pts[-1]
            r.flat(s.poly([(x0 - 2, y0 - 1), (x0 + 2, y0 - 1), (x0 + 1, y0 + 3), (x0 - 2, y0 + 2)]),
                   EMBER[3] if ph == 3 else G.ROPE[2])


def shards(r, t, front):
    """State 3: her broken plates circle her. t in turns; five of them, so a fifth closes a loop."""
    s = r.s
    for k in range(5):
        a = 360 * (k / 5 + t / 5)
        x, y = 76 + 70 * K.cos(math.radians(a)), 37 + 13 * K.sin(math.radians(a))
        if (K.sin(math.radians(a)) > 0) != front:
            continue
        z = 6.4 if front else 5
        x = min(max(x, 9), 150)
        r.part(s.poly(K.xform([(-1.2, 0.5), (-0.8, -0.7), (0.2, -0.9), (1.1, -0.2), (0.7, 0.6)], (x, y), a * 2, z,
                              z)), OSS,
               tones=(2, 3, 4) if front else (1, 2, 3), radius=2)


def tidy(s):
    """Specks off the body go; lone pixels take the most common colour around them."""
    todo = s.alpha
    for y0, x0 in zip(*np.nonzero(todo)):
        if not todo[y0, x0]:
            continue
        todo[y0, x0] = False
        cells = [(y0, x0)]
        for y, x in cells:
            for yy in range(max(y - 1, 0), min(y + 2, s.h)):
                for xx in range(max(x - 1, 0), min(x + 2, s.w)):
                    if todo[yy, xx]:
                        todo[yy, xx] = False
                        cells.append((yy, xx))
        if len(cells) < 12:
            for y, x in cells:
                s.rgba[y, x] = 0
    for _ in range(2):
        a = s.rgba
        v = a.astype(np.int64)
        v = (v[..., 0] << 24) | (v[..., 1] << 16) | (v[..., 2] << 8) | v[..., 3]
        p = np.pad(v, 1, constant_values=-1)
        same = np.zeros(v.shape, bool)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                if dx or dy:
                    same |= p[1 + dy:s.h + 1 + dy, 1 + dx:s.w + 1 + dx] == v
        for y, x in zip(*np.nonzero((a[..., 3] > 0) & ~same)):
            near = [int(p[y + 1 + dy, x + 1 + dx]) for dy, dx in ((-1, 0), (0, -1), (0, 1), (1, 0))]
            near = [n for n in near if n & 255] or [int(v[y, x])]
            best = max(near, key=near.count)
            a[y, x] = [(best >> 24) & 255, (best >> 16) & 255, (best >> 8) & 255, 255]
    return s


# --- the whole beast ------------------------------------------------------------------------------
TAIL = [(14, 92), (7, 102), (6, 114), (14, 122)]


def mother(near, far, ph=1, f=0, n=6, body=(0, 0, 0), sx=1.0, sy=1.0, floor=False, bow=-8, fbow=-6, neck=(0, 0, 0),
           jaw=0, horns="rest", eye="idle", size=1.0, gill=0.3, tl=None, sway=0.0, lit=None, before=None, after=None,
           over_head=False, snap=None, fsnap=None, throat=1, scallop=0.16, open_=1.0, ring=True):
    r = Rig(*body, sx, sy, floor, ph, f)
    s = r.s
    if before:
        before(r)
    ring = ring and ph == 3
    if ring:
        shards(r, f / n, False)
    at = r.B((106, 81))[0]
    at = (at[0] + neck[0], at[1] + neck[1])
    deg = body[2] + neck[2]
    head(r, at, deg, jaw, horns, size=size, layer="back")
    tail(r, tl or TAIL)
    w = Wing(r, far, fbow, False, scallop, fsnap)
    w.draw()
    if ph == 3:
        w.flames((0, 2))
    lamps(r, sway)
    m = r.part(s.blob(r.B(*BODY)), HIDE, tones=(2, 2), cuts=(0.5,))
    s.put(m & s.blob(r.B((10, 90), (22, 84), (40, 86), (70, 83), (95, 80), (125, 76), (125, 110), (10, 110))), HIDE[1])
    s.put(m & s.blob(r.B((26, 74), (40, 67), (60, 64), (84, 63),
          (108, 66), (118, 70), (118, 50), (60, 40), (20, 55))), HIDE[3])
    under = s.poly(r.B(*UNDER)) & m
    s.put(R.dilate(under) & m & ~under, HIDE[0])
    s.solid(under, BELLY, tones=(1, 2, 3), outline=None, radius=6, cuts=(0.42, 0.72))
    for x in (27, 39, 51, 63, 75, 87, 96):                       # rib folds
        s.put(s.line(*r.B((x, 88), (x - 2, 96), (x + 1, 104))) & under, BELLY[1])
    plates(r)
    if ph < 3:
        windows(r, {1: 1, 2: 2}[ph] if lit is None else lit)
    else:
        core(r, open_)
    if ph == 2:
        split_back(r)
    if gill < 0.6:
        gills(r, gill)
    w = Wing(r, near, bow, True, scallop, snap)
    if over_head:
        head(r, at, deg, jaw, horns, eye, size, throat)
    w.draw()
    if ph == 3:
        w.flames((1, 3))
    if gill >= 0.6:
        gills(r, gill)
    if not over_head:
        head(r, at, deg, jaw, horns, eye, size, throat)
    if ring:
        shards(r, f / n, True)
    if after:
        after(r)
    return tidy(s)


# --- key poses: spar tips, leading edge first -------------------------------------------------------
N_GLIDE = ([(30, 10), (14, 24), (6, 41), (7, 58), (19, 74)],
           [(9, 32), (4, 47), (6, 63), (14, 77), (28, 87)],
           [(4, 74), (8, 89), (17, 101), (30, 108), (44, 109)],
           [(36, 146), (22, 137), (14, 124), (15, 110), (27, 101)],
           [(5, 90), (11, 104), (22, 113), (35, 116), (48, 112)],
           [(4, 64), (6, 81), (14, 95), (27, 104), (41, 106)])
F_GLIDE = ([(116, 13), (97, 8), (78, 14), (62, 30)], [(98, 22), (80, 20), (64, 28), (52, 42)],
           [(76, 40), (62, 40), (52, 45), (44, 53)], [(98, 130), (84, 126), (70, 118), (58, 108)],
           [(88, 112), (76, 114), (66, 111), (57, 106)], [(80, 36), (65, 34), (52, 40), (43, 51)])
GLIDE_BOW = (-9, -12, -9, 8, 9, -4)


def drift(f, n, k=1.0, pts=None):
    """The tail as a loop: the wave runs down to the barb."""
    return [(x + K.wave(f, n, 0.15 * i, i * k), y + K.wave(f, n, 0.15 * i, (1.5 + 1.5 * i) * k))
            for i, (x, y) in enumerate(pts or TAIL)]


def off(pts, dx, dy):
    return [(x + dx, y + dy) for x, y in pts]


def glide(ph):
    out = []
    for f in range(6):
        up = (1, 0, -1, -2, -1, 0)[f]
        out.append(mother(off(N_GLIDE[f], 0, up), off(F_GLIDE[f], 0, up), ph, f, body=(0, up, 0), bow=GLIDE_BOW[f],
                          fbow=(-7, 0, 5, 4, 3, 2)[f], neck=(0, (0, 0, 1, 1, 0, 0)[f], K.wave(f, 6, 0.3, 3)),
                          sway=K.wave(f, 6, 0.3, 4), tl=drift(f, 6)))
    return out


def bank(ph):
    """Swoop wind-up: she stands on one wing, a blade across the sky, nose down the path."""
    a = dict(ph=ph, n=3, sway=3)
    far = [(102, 3), (84, 4), (67, 12), (54, 29)]
    near = [(66, 156), (47, 151), (32, 140), (24, 125), (28, 110)]
    return [mother(N_GLIDE[1], F_GLIDE[0], f=0, body=(-1, -1, -5), neck=(0, -1, -4), tl=off(TAIL, 0, 2), **a),
            mother(mix(N_GLIDE[3], near, 0.4), mix(F_GLIDE[0], far, 0.5), f=1, body=(0, 0, 9), bow=5, neck=(0, 0, 5),
                   horns="fwd", eye="idle", tl=[(12, 74), (6, 64), (6, 52), (14, 44)], **a),
            mother(near, far, f=2, body=(0, 0, 17), bow=9, fbow=-5, neck=(1, 1, 8), horns="fwd", eye="hot", gill=0.5,
                   tl=[(12, 66), (6, 54), (9, 42), (18, 36)], **a)]


def swoop(ph):
    """Stretched flat, everything swept back."""
    out = []
    for f in range(4):
        k = (0, 2, 0, -2)[f]
        near = [(3, 73 + k), (4, 83 + k), (9, 92), (20, 98 - k), (34, 100)]
        far = [(5, 40 - k), (11, 49 - k), (21, 56), (34, 62)]

        out.append(mother(near, far, ph, f, 4, body=(1, 0, 1), sx=1.04, sy=0.98, bow=-6, fbow=-5, neck=(3, 1, 0),
                          horns="fwd", eye="hot", gill=0.5, tl=[(12, 88 + k), (8, 92 + k), (5, 95), (4, 98 - k)],
                          sway=-6,
                          scallop=0.1))
    return out


N_TUCK = [(7, 64), (4, 78), (8, 91), (18, 101), (32, 104)]


def draw(ph):
    """Inhale wind-up: she arches, the maw drops open wider than a door, the gills flare."""
    a = dict(ph=ph, n=3, fbow=6)
    far = [(62, 42), (50, 44), (42, 50), (38, 57)]
    return [mother(N_GLIDE[5], F_GLIDE[5], f=0, body=(-1, 1, -2), jaw=14, gill=0.4, neck=(-2, 0, 0), **a),
            mother(mix(N_GLIDE[5], N_TUCK, 0.7), far, f=1, body=(-3, 1, -5), jaw=36, horns="flare", gill=0.7,
                   neck=(-4, 1, 2), size=1.06, throat=1, tl=[(13, 98), (9, 108), (13, 117), (22, 120)], **a),
            mother(N_TUCK, far, f=2, body=(-4, 2, -7), jaw=60, horns="flare", eye="hot", gill=1, neck=(-5, 2, 4),
                   size=1.14,
                   throat=2, tl=[(12, 100), (10, 110), (18, 118), (28, 118)], **a)]


def inhale(ph):
    """The maw stands open, the air runs into it; the gills are the way in for a blade."""
    out = []
    for f in range(4):
        k = (0, 1, 0, -1)[f]

        def suck(r, f=f):
            for j, (y, y1) in enumerate(((52, 66), (72, 78), (108, 99), (126, 108))):
                t = ((f + j * 1.5) % 4) / 4
                a, b = lerp((156, y), (134, y1), t), lerp((156, y), (134, y1), min(t + 0.45, 1.1))
                r.flat(r.s.poly([a, (b[0], b[1] - 1.2), (b[0] - 1, b[1] + 1.2)]), OSS[4], ink=False)

        out.append(mother(off(N_TUCK, k, k), off([(60, 44), (48, 46), (41, 51), (37, 58)], k, 0), ph, f, 4,
                          body=(-4, 2, -7), jaw=60 + 4 * k, horns="flare", eye="hot", gill=(1, 0.75, 1, 0.75)[f],
                          neck=(-5 + (f % 2), 2, 4), size=1.14, throat=2, fbow=6, sway=5,
                          tl=drift(f, 4, 0.6, [(12, 100), (10, 110), (18, 118), (28, 118)]), before=suck))
    return out


CREST_N = [(42, 3), (22, 6), (9, 18), (7, 36), (12, 56)]
CREST_F = [(150, 5), (130, 3), (110, 6), (92, 20)]
FLOOR_TAIL = [(13, 92), (6, 86), (5, 75), (12, 68)]


def rear(ph):
    """Squall wind-up, on the floor: both wings thrown straight up, a great V over her back."""
    a = dict(ph=ph, n=3, floor=True)
    return [mother(N_TUCK[:2] + [(8, 88), (17, 97), (31, 100)], F_GLIDE[5], f=0, body=(0, 2, 0), sy=0.95,
                   neck=(0, 2, 4),
                   tl=FLOOR_TAIL, fbow=2, **a),
            mother(N_GLIDE[0], [(128, 14), (110, 8), (92, 12), (76, 26)], f=1, body=(0, 1, 1), sy=0.98, neck=(0, 3, 6),
                   tl=FLOOR_TAIL, jaw=8, **a),
            mother(CREST_N, CREST_F, f=2, body=(0, 1, 2), bow=-7, fbow=-6, neck=(0, 4, 9), eye="hot", jaw=10,
                   horns="fwd",
                   gill=0.5, tl=off(FLOOR_TAIL, 0, 4), **a)]


def gusts(f):
    """Air and dust thrown out along the floor on both sides."""
    def art(r):
        s = r.s
        for sd in (-1, 1):
            P = lambda pts: [(79.5 + sd * x, y) for x, y in pts]
            for x, h, w in (((66, 25, 15), (52, 12, 11)), ((71, 17, 11),))[f]:
                m = s.poly(P([(x - w, 104), (x - w * 0.3, 104 - h * 0.7), (x + w * 0.35, 104 - h),
                              (x + w * 0.1, 104 - h * 0.6),
                              (x + w * 0.7, 104 - h * 0.45), (x + w * 0.45, 104 - h * 0.2), (x + w * 0.8, 104)]))
                m = r.flat(m, OSS[2])
                s.put(m & ~R.shift(m, sd, 2), OSS[4])
    return art


SLAM_N = [(98, 101), (76, 102), (51, 102), (27, 102), (4, 101)]
SLAM_F = [(156, 101), (147, 102), (136, 102), (124, 102)]


def beat(ph):
    """Both wings come down flat on the floor; the squall leaves on the second frame."""
    a = dict(ph=ph, n=4, floor=True, eye="hot", horns="fwd", tl=FLOOR_TAIL)
    return [mother([(10, 26), (4, 41), (4, 58), (9, 75), (21, 90)], [(155, 40), (142, 26), (124, 20), (106, 26)], f=0,
                   body=(0, 0, 1), bow=-12, fbow=12, neck=(0, 1, 2), jaw=14, **a),
            mother(SLAM_N, SLAM_F, f=1, body=(0, 4, 0), sy=0.92, sx=1.03, bow=[4, 0, -6, -10, -12], fbow=17,
                   neck=(1, 3, 3), jaw=18, sway=-3,
                   after=gusts(0), **a),
            mother(off(SLAM_N, 0, 1), off(SLAM_F, 0, 1), f=2, body=(0, 4, 0), sy=0.92, sx=1.03,
                   bow=[5, 1, -4, -8, -9], fbow=14,
                   neck=(1, 3, 2), jaw=10, after=gusts(1), **a),
            mother([(4, 72), (6, 84), (14, 92), (26, 97), (40, 99)], [(150, 66), (139, 62), (126, 62), (112, 66)], f=3,
                   body=(0, 2, 0), sy=0.96, bow=-13, fbow=13, neck=(0, 2, 0), jaw=8, **a)]


CUP_N = [(153, 33), (138, 10), (108, 3), (80, 5), (52, 19)]
CUP_F = [(155, 96), (146, 109), (131, 116), (113, 116)]


def orb(k, rays=0.0, at=(144, 56)):
    """The light she gathers between the horns."""
    def art(r):
        s = r.s
        x, y = at
        if rays:
            for d, q in ((-92, 1.1), (-140, 0.9), (-40, 0.55), (188, 0.6), (96, 0.8), (38, 0.4)):
                d, n = d + 8 * r.f, rays * q
                p = lambda u, v: K.xform([(u, v)], (x, y), d)[0]
                r.flat(s.poly([p(5 * k, -4), p(5 * k + n, 0), p(5 * k, 4)]), EMBER[4], ink=False)
        r.flat(s.ell(x, y, 7.5 * k, 7.5 * k), EMBER[3])
        s.put(s.ell(x + 0.3, y, 5.4 * k, 5.4 * k) & r.clip, EMBER[4])
        s.put(s.ell(x + 0.5, y, 3.6 * k, 3.6 * k) & r.clip, WHITE)
    return art


def gather(ph):
    """Lances, summons and shards: head up, both wings curled forward round a gathered light."""
    a = dict(ph=ph, n=3)
    return [mother(N_GLIDE[0], F_GLIDE[4], f=0, body=(-1, 1, -3), neck=(-1, 0, -6), horns="up", after=orb(0.4), **a),
            mother(mix(N_GLIDE[0], CUP_N, 0.62), mix(F_GLIDE[4], CUP_F, 0.6), f=1, body=(-2, 1, -5), bow=16, fbow=6,
                   neck=(-2, -1, -11), horns="up", gill=0.4, after=orb(0.8), **a),
            mother(CUP_N, CUP_F, f=2, body=(-3, 1, -7), bow=17, fbow=12, neck=(-3, -1, -15), horns="up", eye="hot",
                   gill=0.5,
                   jaw=6, after=orb(1.35), **a)]


def cast(ph):
    """The cup is flung open and the light goes up."""
    out = []
    n0 = [(70, 3), (48, 3), (28, 11), (13, 26), (10, 46)]
    f0 = [(142, 116), (128, 122), (112, 120), (98, 112)]
    for f in range(4):
        out.append(mother(mix(CUP_N, n0, (0.75, 1, 0.92, 0.8)[f]), mix(CUP_F, f0, (0.8, 1, 0.9, 0.7)[f]), ph, f, 4,
                          body=(-2, 0, -7), bow=(14, 8, 9, 11)[f], fbow=(10, 5, 6, 8)[f],
                          neck=(-2, -1, -14), horns="up", eye="hot", jaw=(26, 30, 24, 14)[f], gill=0.6,
                          sway=(5, -3, 2, 3)[f],
                          after=orb((1.4, 1.1, 0.8, 0.9)[f], (26, 18, 9, 0)[f])))
    return out


def hurt(ph):
    """Down: chin on the floor, wings crumpled. An opening."""
    a = dict(ph=ph, n=2, floor=True, gill=0.12, eye="dim", horns="limp", lit=0 if ph == 1 else None)
    return [mother([(14, 52), (6, 66), (9, 80), (20, 92), (36, 98)], [(132, 40), (116, 32), (98, 34), (80, 44)], f=0,
                   body=(0, 1, -4), bow=-12, fbow=8, neck=(-1, -1, -10), jaw=30, tl=FLOOR_TAIL, **a),
            mother([(70, 101), (52, 102), (34, 102), (17, 101), (8, 96)], [(38, 48), (28, 58), (24, 68), (28, 76)], f=1,
                   body=(0, 4, 2), sy=0.93, bow=[-13, -11, -9, -8, -5], fbow=-9, neck=(1, 5, 9), jaw=12,
                   tl=[(13, 96), (8, 99), (5, 100), (4, 101)], **a)]


def rest():
    """Asleep on the floor, the wing drawn over her like a blanket."""
    return [mother([(104, 101 - b), (84, 102), (62, 102), (40, 102), (20, 101)],
                   [(28, 52 - b), (20, 62), (17, 72), (22, 80)],
                   1, b, 2, body=(0, 4 - b, 1), sy=0.93, floor=True, bow=[12, 6, 0, -4, -8], fbow=-12,
                   neck=(0, 5 - b, 10),
                   horns="limp", eye="shut", gill=0.05, lit=0, tl=[(14, 95), (7, 97), (4, 91), (7, 84)], scallop=0.1)
            for b in (0, 1)]


def roar():
    out = []
    for f in range(4):
        k = (0, 2, 1, -1)[f]

        out.append(mother(off([(32, 8), (14, 18), (7, 36), (7, 56), (16, 74)], 2 * k, 2 * k),
                          off([(122, 7), (102, 5), (82, 9), (65, 25)], -2 * k, k),
                          1, f, 4, body=(-2, 2, -9), neck=(-3, 0 + f % 2, -13), jaw=50 + 4 * k, horns="flare",
                          eye="hot",
                          gill=0.8, size=1.06, throat=2, lit=2, sway=k * 2, tl=drift(f, 4)))
    return out


# --- death ----------------------------------------------------------------------------------------
def rays(r, at, wedges):
    s = r.s
    for deg, n, w in wedges:
        for k, c in ((1, EMBER[3]), (0.62, EMBER[4]), (0.32, WHITE)):
            r.flat(s.poly(K.xform([(0, -w * k), (n * k, 0), (0, w * k)], at, deg)), c, ink=False)


def bone(r, x, y, deg, n, w=1.6, col=3):
    """A loose length of spar."""
    a, b = K.xform([(-n / 2, 0), (n / 2, 0)], (x, y), deg)
    m = r.flat(r.s.limb([a, b], w, w * 0.6), OSS[col])
    r.s.put(m & ~R.shift(m, 0, 1), OSS[4])


def scrap(r, x, y, deg, z, glowing=True):
    """A torn piece of membrane."""
    s = r.s
    m = r.part(s.poly(K.xform([(-1, -0.6), (0.1, -0.9), (1, -0.4), (0.5, 0), (0.8, 0.7), (0, 0.4), (-0.5, 0.9),
                               (-0.6, 0.1)],
                              (x, y), deg, z, z)), CHAR, tones=(1, 2, 3), radius=3)
    if glowing:
        s.put(m & ~R.shift(m, 0, -1), EMBER[3])


def wreck(k):
    """Frames 6 to 8: hide and ribs settle into a mound, spars stand in it, one lamp still burns."""
    r = Rig(0, 0, 0, 1, 1, True, 3, k)
    s = r.s
    y = (0, 4, 6)[k]
    for x, x1, y1 in ((42, 24, 58), (54, 45, 50), (66, 70, 56), (90, 104, 62)):      # spars that still stand
        a, b = (x, 100), (x1 + (x1 - x) * 0.1 * k, y1 + y * 1.5)
        c = lerp(a, b, 0.5)
        rag = s.poly([lerp(a, b, 0.96), (b[0] + 5, b[1] + 9), (c[0] + 9, c[1] + \
                     2 + k * 2), (c[0] + 7, c[1] + 12), (x + 12, 100), a])
        r.part(rag, CHAR, tones=(1, 2, 3), radius=5)
        m = r.flat(s.limb([a, (c[0] - 3, c[1]), b], 1.8, 1.0), OSS[3])
        s.put(m & ~R.shift(m, 1, 0), OSS[2])
    tail(r, [(13, 97), (8, 99), (5, 100), (4, 101)])
    m = r.part(s.blob([(18, 104), (22, 92 + y * 0.4), (36, 80 + y), (52, 75 + y), (68, 79 + y), (80, 77 + y),
                       (94, 83 + y), (106, 92),
                       (112, 104)]), HIDE, tones=(1, 2, 3), radius=14)
    hole = s.poly([(38, 104), (42, 93 + k), (50, 88 + y * 0.6), (60, 90 + y * 0.6),
                  (70, 86 + y * 0.6), (82, 92 + y * 0.4), (88, 104)]) & r.clip
    s.put(R.dilate(hole) & m, HIDE[0])
    s.put(hole, BELLY[0])
    s.put(s.poly([(44, 104), (50, 97 + k), (60, 94 + k * 3), (72, 96 + k * 2), (80, 104)]) & r.clip,
          EMBER[(3, 2, 1)[k]])
    s.put(s.poly([(52, 104), (60, 98 + k * 2), (70, 104)]) & r.clip, EMBER[(5, 4, 2)[k]])
    for x, x1 in ((45, 38), (55, 51), (65, 65), (76, 80)):                 # ribs over the dying core
        ln = K.spline([(x, 103), (x1 - 2, 95), (x1 + 2, 83 + y), (x1 + 8, 79 + y)], closed=False, steps=4)
        q = s.limb(ln, 1.7, 1.0) & r.clip
        s.put(R.dilate(q) & r.ring & s.alpha & ~q, OSS[0])
        r.flat(q, OSS[3])
        s.put(q & ~R.shift(q, 1, 0), OSS[4])
    for x, yy, z, d in ((30, 88 + y, 6, -20), (90, 86 + y, 6, 25)):          # the last back plates
        r.part(s.poly(K.xform([(-1, 0.5), (-0.7, -0.8), (0.2, -1), (1, 0.4)],
               (x, yy), d, z, z)), OSS, tones=(1, 2, 3), radius=3)
    head(r, (108, 93 + k), 12, 5, "limp", "out", 0.94, 0)
    if k == 0:
        scrap(r, 20, 70, 20, 7)
        scrap(r, 128, 60, 80, 6)
        for x, yy in ((8, 98), (150, 99)):
            r.flat(s.ell(x, yy, 6, 4), OSS[2])
    if k == 1:
        scrap(r, 142, 92, 60, 6)
    scrap(r, 12 + k, 98, 10, 6, k < 2)
    x, y1 = 71, 57 + y * 1.5                                             # the last lamp, caught on a broken spar
    r.flat(s.line((x, y1), (x + 4, y1 + 1), (x + 7, y1 + 5)), G.ROPE[3])
    lamp(r, x + 7, y1 + 6, 2)
    return tidy(s)


def death():
    a = dict(ph=3, eye="dim", horns="flare", ring=False)
    f1 = lambda r: rays(r, r.B((66, 90))[0], [(-118, 62, 5), (-64, 58, 5), (24, 50, 4), (150, 48, 4), (84, 44, 5)])
    f2 = lambda r: rays(r, r.B((66, 90))[0], [(-138, 74, 7), (-92, 80, 8), (-42, 78, 7), (10, 70, 6), (52, 62, 7),
                                              (110, 62, 7),
                                              (164, 66, 6)])

    def snapping(r):
        for q in ((28, 28, -50, 20), (12, 54, 20, 16), (122, 22, 60, 18), (74, 12, -10, 14)):
            bone(r, *q)
        for q in ((44, 20, 20, 8), (140, 40, 70, 7), (20, 40, 0, 6)):
            scrap(r, *q)

    def falling(r):
        for q in ((14, 62, 70, 22), (30, 44, -30, 14), (140, 46, -60, 20), (112, 34, 20, 14)):
            bone(r, *q)
        for q in ((24, 74, 40, 10), (128, 58, 10, 9), (90, 40, 60, 6), (148, 74, 30, 6)):
            scrap(r, *q)

    def crash(r):
        s = r.s
        for x, y, z in ((12, 98, 9), (26, 100, 7), (146, 97, 10), (134, 100, 7)):
            m = r.flat(s.ell(x, y, z, z * 0.7), OSS[2])
            s.put(m & ~R.shift(m, 0, 2), OSS[3])

    def bits(r):
        for q in ((40, 40, 50, 16), (118, 48, -30, 14)):
            bone(r, *q)
        scrap(r, 66, 34, 30, 7)

    short = {0: 0.5, 1: 0.62, 3: 0.45}
    return [mother([(24, 8), (8, 20), (3, 40), (8, 60), (20, 78)], [(128, 8), (108, 4), (88, 9), (70, 24)], f=0, n=8,
                   body=(-4, -1, -11), neck=(-3, -1, -12), jaw=44, throat=2, gill=0.6, **{**a, "eye": "hot"}, after=f1),
            mother([(16, 20), (5, 34), (4, 52), (12, 70), (26, 84)], [(138, 18), (120, 8), (98, 9), (76, 22)], f=1, n=8,
                   body=(-1, 0, 4), neck=(0, 0, 6), jaw=30, throat=2, gill=0.4, open_=1.18, after=f2, **a),
            mother(N_GLIDE[0], F_GLIDE[0], f=2, n=8, body=(0, 1, 7), neck=(1, 2, 10), jaw=20, gill=0.1, open_=1.1,
                   snap=short,
                   fsnap={0: 0.55, 2: 0.5}, after=snapping, **a),
            mother(N_GLIDE[1], F_GLIDE[1], f=3, n=8, body=(0, 2, 11), neck=(2, 4, 14), jaw=14, gill=0.1,
                   snap={0: 0.32, 1: 0.4, 2: 0.6, 3: 0.3, 4: 0.5}, fsnap={0: 0.4, 1: 0.5, 2: 0.3, 3: 0.5},
                   after=falling, **a),
            mother([(5, 78), (6, 88), (14, 95), (26, 99), (40, 100)], F_GLIDE[1], f=4, n=8, body=(0, 5, 3), sy=0.9,
                   floor=True,
                   neck=(2, 6, 12), jaw=10, gill=0.05, snap={0: 0.7, 1: 0.6, 3: 0.7},
                   fsnap={0: 0.45, 1: 0.6, 2: 0.4, 3: 0.6},
                   tl=[(13, 97), (8, 99), (5, 100), (4, 101)], before=crash, after=bits, **{**a, "horns": "limp"}),
            wreck(0), wreck(1), wreck(2)]


PHASED = {"glide": glide, "bank": bank, "swoop": swoop, "draw": draw, "inhale": inhale, "rear": rear, "beat": beat,
          "gather": gather, "cast": cast, "hurt": hurt}


def frames():
    out = {}
    for ph in (1, 2, 3):
        out.update({k if ph == 1 else f"{k}_{ph}": fn(ph) for k, fn in PHASED.items()})
    return {**out, "rest": rest(), "roar": roar(), "death": death()}


def glow(sheet):
    """Only her own lights: eyes, lamps, fire and open gills, by their exact tones."""
    m = np.zeros(sheet.shape[:2], bool)
    for c in (*EMBER[2:], *TEAL[3:], WHITE):
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


ENEMIES = {"soughmother": frames}
ENEMY_GLOW = {"soughmother": glow}


# --- effects ----------------------------------------------------------------------------------------
def lance():
    """16x32, falls: a barbed bone spar, two rags of her skin beating behind it. Hits rows 5-26."""
    out = []
    for f in range(4):
        s = K.Spr(16, 32)
        for sd in (1, -1):                                              # the rags lash in turn
            w = K.wave(f, 4, 0.0 if sd > 0 else 0.5, 1.6)
            P = lambda pts: [(8 + sd * x, y) for x, y in pts]
            m = s.poly(P([(0.5, 14), (4 + w * 0.5, 11), (4.4 - w, 6),
                       (6 + w, 2.6), (2.6 + w, 3.6), (1.6 - w * 0.5, 7), (0.5, 9)]))
            s.put(m, VEIL[3 if sd > 0 else 2])
            s.put(m & ~R.shift(m, -1, 0), VEIL[4 if sd > 0 else 3])
        s.put(s.rect(7, 2, 8, 16), OSS[3])
        s.put(s.rect(7, 2, 7, 16), OSS[2])
        barb = s.poly([(8, 31), (4.8, 24), (2, 13), (5.4, 17), (8, 14), (10.6, 17), (14, 13), (11.2, 24)])
        s.put(barb, OSS[3])
        s.put(barb & s.rect(8, 0, 15, 31), OSS[5])
        s.put(s.rect(7, 18, 8, 25 + f % 2), VEIL[3])                    # blood groove
        s.outline(INK)
        out.append(s)
    return out


def debris():
    """16x16: a tumbling slab of the roof, and the same slab bursting. Hits 14x14."""
    fly, burst = [], []
    for f in range(4):
        s = K.Spr(16)
        m = s.poly(K.xform([(-6.8, -3.4), (-1, -6.6), (6.4, -4.6), (5, 0.6),
                   (6.4, 4.8), (-0.6, 6.6), (-5.6, 3.6)], (8, 8), f * 90 + 8))
        m &= s.rect(2, 2, 13, 13)
        G.part(s, m, G.SAND, tones=(2, 3, 4), radius=2.6, cuts=(0.42, 0.72))
        a, b, c = K.xform([(-3, -5), (0, 0), (-2, 5)], (8, 8), f * 90 + 8)
        s.put((s.line(a, b) | s.line(b, c)) & m, G.SAND[1])
        s.put(R.dilate(s.line(b, c)) & m & ~s.line(b, c) & s.rect(int(b[0]), 0, 15, 15), VEIL[3])
        fly.append(s)
    for f in range(4):
        s = K.Spr(16)
        if f == 0:
            s.put(s.blob([(1, 8), (4, 3), (8, 1), (12, 3), (15, 8), (12, 13), (8, 15), (4, 12)]), G.SAND[5])
            s.put(s.blob([(4, 8), (6, 5), (9, 4), (12, 8), (9, 12), (6, 11)]), WHITE)
        else:
            z, d = (0, 3.0, 2.4, 1.6)[f], (0, 3.4, 4.6, 5.2)[f]
            for k in range(5):
                x, y = K.polar(8, 8, d, k * 72 + 20)
                m = s.poly(K.xform([(-1, -0.5), (0.3, -1), (1, 0.2), (-0.2, 1)], (x, y), k * 50 + f * 30, z, z))
                s.put(m, G.SAND[4 if k % 2 else 3])
                s.put(m & ~R.shift(m, 0, -1), G.SAND[2])
        burst.append(s)
    return {"fly": fly, "burst": burst}


def squall():
    """32x24, runs right along the floor: a breaking roll of dust and torn rose rags. The game draws
    it at 0.8 x 0.85 (`ground_look` in nodes/projectiles.rs): 30 px are the 24 that hurt."""
    out = []

    def P(pts):
        return [(2 + x * 0.87, 24 + (y - 24) * 0.92) for x, y in pts]

    for f in range(4):
        s = K.Spr(32, 24)
        b = (0, 1, 2, 1)[f]
        body = s.poly(P([(0, 24), (1, 19), (6, 17 - b), (10, 10), (16, 4), (23, 1 + b), (30, 4), (31.6, 10), (28, 8.6),
                       (24, 10),
                       (23, 15), (26, 19), (32, 21), (32, 24)]))
        s.put(body, OSS[2])
        s.put(body & s.poly(P([(3, 24), (8, 17), (13, 10), (19, 6),
              (26, 5), (21, 9), (20, 16), (24, 21), (30, 24)])), VEIL[2])
        for k in range(3):                                              # rags rolled up in it
            x = 6 + (k * 7 + f * 2) % 14
            s.put(body & s.poly(P([(x, 24), (x + 2, 17), (x + 8, 11), (x + 6, 17), (x + 6, 24)])), VEIL[3 if k % 2 else 1])
        s.put(body & ~R.shift(body, 0, 2), OSS[4])
        s.put(body & ~R.shift(body, 0, 1) | body & ~R.shift(body, -1, 0) & s.rect(23, 0, 31, 23), OSS[5])
        s.put(R.dilate(body) & ~body, INK)
        out.append(s)
    return out


ENEMY_FX = {"soughmother_lance": lambda: {"fly": lance()}, "soughmother_debris": debris,
            "soughmother_wave": lambda: {"shockwave": squall()}}
