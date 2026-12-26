"""Dark shapes that pass close to the camera, in front of the play (`assets/atmosphere/front_<biome>_top.png` hangs
from the upper edge of the screen, `_bottom.png` stands on the lower one).

Every strip is 1280 wide and wraps. Three hard tones: BODY (near black), PLANE (the face turned to the light) and
a few RIM pixels on the edge towards the light, upper right. Nothing is random: shapes are hand-placed points, the
breaks in the rim come from a fixed sine. Wide gaps, nothing in the bottom strips taller than `LOW` px."""
from __future__ import annotations

import functools
import math

import numpy as np
from PIL import Image, ImageDraw

import artkit as kit
from artkit import cos, hx, sin

W, S = 1280, 4          # S: shapes are cut at four times the size, then reduced to hard pixels
TOP, BOTTOM = 110, 80   # heights of the strips
LOW = 60                # the tallest thing in a bottom strip

TONES = {               # body, plane, rim
    "ruins": ("0c0914", "1a1528", "3a3a5c"),
    "crystal": ("060816", "101938", "2d4d76"),
    "foundry": ("0b0912", "1a1827", "3c4059"),
    "gale": ("080d15", "13202c", "2e4957"),
    "tide": ("020807", "08191a", "1d4842"),
    "dusk": ("07040d", "180f27", "433566"),
    "eaves": ("0e0915", "211826", "574a58"),
}


def curve(pts, closed=False, steps=12):
    """Catmull-Rom through the points; extra values per point (widths) are carried along."""
    p = [np.array(q, float) for q in pts]
    n = len(p)
    out = []
    for i in range(n if closed else n - 1):
        g = (lambda k: p[k % n]) if closed else (lambda k: p[min(max(k, 0), n - 1)])
        a, b, c, d = g(i - 1), g(i), g(i + 1), g(i + 2)
        for s in range(steps):
            t = s / steps
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    if not closed:
        out.append(p[-1])
    return out


def length(d):
    return round(math.sqrt(float(d[0] * d[0] + d[1] * d[1])), 9)


def shift(m, dx, dy):
    """m moved by dx, dy. Sideways it wraps; past the upper and lower edge it continues as it was."""
    o = np.roll(m, dx, axis=1)
    if dy > 0:
        o = np.vstack([np.repeat(o[:1], dy, 0), o[:-dy]])
    elif dy < 0:
        o = np.vstack([o[-dy:], np.repeat(o[-1:], -dy, 0)])
    return o


def grow(m):
    return m | shift(m, 1, 0) | shift(m, -1, 0) | shift(m, 0, 1) | shift(m, 0, -1)


class Strip:
    def __init__(self, biome, h):
        self.h, self.hangs = h, h != BOTTOM
        self.tone = [hx(c) for c in TONES[biome]]
        self.a = np.zeros((h, W, 4), np.uint8)
        self.y, self.x = np.mgrid[0:h, 0:W]

    # --- shapes ----------------------------------------------------------------------------
    def cut(self, draw):
        img = Image.new("L", (3 * W * S, self.h * S))
        draw(ImageDraw.Draw(img), lambda x, y: ((x + W) * S, y * S))
        a = np.asarray(img.reduce(S))
        a = np.maximum(np.maximum(a[:, :W], a[:, W:2 * W]), a[:, 2 * W:])
        return a >= 120

    def poly(self, *pts):
        return self.cut(lambda d, f: d.polygon([f(x, y) for x, y in pts], fill=255))

    def blob(self, *pts):
        return self.poly(*[tuple(q) for q in curve(pts, True)])

    def box(self, x0, y0, x1, y1):
        """Whole pixels, both ends included."""
        return self.poly((x0, y0), (x1 + 1, y0), (x1 + 1, y1 + 1), (x0, y1 + 1))

    def oval(self, cx, cy, rx, ry=None):
        ry = ry or rx
        return self.cut(lambda d, f: d.ellipse([f(cx - rx, cy - ry), f(cx + rx, cy + ry)], fill=255))

    def stroke(self, *pts, smooth=True):
        """Points (x, y, width). A tapered limb with round joints."""
        p = curve(pts) if smooth else [np.array(q, float) for q in pts]

        def draw(d, f):
            for a, b in zip(p, p[1:]):
                n = max(1, int(max(abs(b[0] - a[0]), abs(b[1] - a[1])) * 2))
                for s in range(n + 1):
                    x, y, w = a + (b - a) * s / n
                    r = max(w, 1.3) / 2
                    d.ellipse([f(x - r, y - r), f(x + r, y + r)], fill=255)
        return self.cut(draw)

    # --- painting --------------------------------------------------------------------------
    def put(self, m, t):
        self.a[m] = self.tone[t]

    def paint(self, m, lit=None, rim=0.5, ph=0.0, part=False):
        """m in BODY, the plane `lit` inside it, then broken rim light on edges facing up and right.
        part: a body-toned seam is cut round m first, so it stands off from what is behind it."""
        if part:
            self.put(grow(m) & (self.a[..., 3] > 0), 0)
        clear = shift(self.a[..., 3] == 0, -1, 1)       # nothing up and to the right of this pixel yet
        self.put(m, 0)
        if lit is not None:
            self.put(m & lit, 1)
        if rim:
            edge = m & ~shift(m, -1, 1) & (clear | part)
            wave = kit.nsin(self.x * 0.21 + self.y * 0.27 + ph) + 0.5 * kit.nsin(self.x * 0.09 - self.y * 0.13 + 2 * ph)
            e = edge & (wave > 1.3 - 2.6 * rim)
            # no single specks: a rim pixel needs a neighbour
            near = sum(np.roll(np.roll(e, i, 1), j, 0).astype(int) for i in (-1, 0, 1) for j in (-1, 0, 1)) - e
            self.put(e & (near >= 1), 2)

    def limb(self, *pts, rim=0.45, ph=0.0, lit=0.42, part=False):
        """A round limb: the plane towards the light is a slimmer stroke pushed to the right side."""
        m = self.stroke(*pts)
        inner = [(x + w * 0.30, y - w * 0.12, w * lit) for x, y, w in pts]
        self.paint(m, self.stroke(*inner) if lit else None, rim, ph, part)
        return m

    def lip(self, pts, ph=0.0, rim=0.3, round=True):
        """The low edge a cluster grows out of: (x, thickness) points, thin at both ends."""
        if round:
            pts = [(x, max(t, 0)) for x, t in curve(pts, steps=6)]
        base = -4 if self.hangs else self.h + 4
        at = (lambda t: t) if self.hangs else (lambda t: self.h - t)
        p = [(x, at(t)) for x, t in pts]
        m = self.poly((pts[0][0], base), *p, (pts[-1][0], base))
        self.paint(m, None, rim, ph)
        return m


# --- things several regions share -----------------------------------------------------------
def chain(c, x, y, n, ph=0.0, s=1.0, swing=0.0):
    """Big links, square on and edge on by turns. Returns the end point."""
    long, step = 13 * s, 9.5 * s
    for i in range(n):
        cx = x + swing * i
        cy = y + step * i + long / 2
        if i % 2 == 0:
            m = c.oval(cx, cy, 4.6 * s, long / 2) & ~c.oval(cx, cy, 1.9 * s, long / 2 - 2.8 * s)
            c.paint(m, c.poly((cx + 1, 0), (cx + 9, 0), (cx + 9, c.h), (cx + 1, c.h)), 0.55, ph + i)
        else:
            m = c.stroke((cx, cy - long / 2 + 1.5, 3.2 * s), (cx, cy + long / 2 - 1.5, 3.2 * s))
            c.paint(m, None, 0.0)
    return x + swing * (n - 1), y + step * (n - 1) + long


def frond(c, pts, leaf, n, ph=0.0, tone=0, up=1):
    """Fern: a bent spine with paired leaflets, long in the middle, none at the foot."""
    p = curve([(*q, 0) for q in pts], steps=20)
    m = c.stroke(*[(x, y, 3.4 - 2.0 * i / (len(pts) - 1)) for i, (x, y) in enumerate(pts)])
    tips = np.zeros_like(m)
    for i in range(n):
        t = 0.24 + 0.70 * i / (n - 1)
        k = min(int(t * (len(p) - 1)), len(p) - 2)
        q, d = p[k][:2], p[k + 1][:2] - p[k][:2]
        d = d / (length(d) or 1)
        ln = leaf * sin(math.pi * min(1, 0.27 + 0.68 * (t - 0.24) / 0.70)) + 1
        for sd in (-1, 1):
            nrm = np.array([-d[1], d[0]]) * sd
            v = nrm * 0.86 + d * 0.62
            e = q + v * ln + np.array([0, 0.12 * ln])
            mid = q + v * ln * 0.5
            lf = c.stroke((*q, 2.0), (*mid, min(4.6, 1.4 + ln * 0.3)), (*e, 1.3))
            m |= lf
            if nrm[1] < 0:
                tips |= lf
    if tone:
        c.put(m, tone)
    else:
        c.paint(m, tips, 0.28, ph)
    return m


def grass(c, x, blades, ph=0.0):
    """Blades (tip dx, height, foot dx, width) bent over by one wind."""
    for i, (dx, hh, fx, w) in enumerate(blades):
        b = c.h + 2
        m = c.stroke((x + fx, b, w), (x + fx + dx * 0.22, b - hh * 0.62, w * 0.9), (x + fx + dx, b - hh, 1.2))
        c.paint(m, None, 0.35, ph + i)


# --- ruins ----------------------------------------------------------------------------------
def ruins_top(c):
    # a knot of roots through the vault: one long, thick at the top, forked low down
    c.lip([(52, 0), (74, 3), (92, 9), (112, 15), (140, 19), (166, 15), (186, 8), (214, 3), (236, 0)], 0.4)
    c.limb((176, -4, 13), (182, 10, 10), (192, 22, 7), (189, 34, 5), (196, 44, 2), ph=1.0)
    c.limb((100, -4, 14), (97, 12, 11), (86, 24, 8), (87, 38, 5), (80, 50, 2), ph=2.0)
    c.limb((90, 20, 6), (100, 32, 4), (99, 42, 2), ph=0.5, lit=0)
    c.limb((146, 44, 7), (158, 56, 5), (156, 70, 2), ph=3.0, lit=0)
    c.limb((134, -4, 24), (133, 14, 18), (143, 32, 13), (140, 50, 10), (131, 66, 7), (134, 84, 4), (128, 101, 2), ph=0.0, part=True)
    c.limb((150, -4, 12), (153, 10, 10), (147, 24, 7), (134, 34, 6), (126, 46, 4), (120, 56, 2), ph=4.0, part=True)
    # the springing of a broken arch: one ring of dressed stones, the last one slipped
    c.lip([(536, 0), (556, 7), (580, 11), (612, 9), (640, 7), (668, 4), (690, 0)], 1.2)
    cx, cy, r0, r1 = 662, 52, 56, 86
    q = lambda a, r, dx=0, dy=0: (cx + dx + r * cos(math.radians(a)), cy + dy - r * sin(math.radians(a)))

    def ring(a0, a1, ra, rb, dx=0, dy=0):
        n = 8
        return c.poly(*[q(a0 + (a1 - a0) * i / n, rb, dx, dy) for i in range(n + 1)],
                      *[q(a1 + (a0 - a1) * i / n, ra, dx, dy) for i in range(n + 1)])
    bite = c.poly((566, 90), (566, 52), (575, 47), (581, 55), (589, 50), (596, 60), (603, 55), (620, 60), (620, 90))
    arch = ring(86, 196, r0, r1) & ~bite
    c.paint(arch, None, 0.0)
    for k, (a0, a1) in enumerate(((106, 119), (121.5, 135), (137.5, 150), (152.5, 165), (167.5, 190))):
        c.put(arch & ring(a0, a1, r0 + 1, r0 + 13), 1)
        c.put(arch & ring(a0, a1, r1 - 6, r1 - 4), 1)
        if k < 4:
            c.put(arch & ~shift(arch, -1, 0) & ring(a0 + 2, a1 - 3 - k % 2 * 3, r0 - 1, r0 + 3), 2)
    c.limb((560, 4, 8), (553, 18, 6), (558, 32, 4), (552, 44, 2), ph=2.0, lit=0)
    # chain with a dead lantern
    c.lip([(874, 0), (890, 4), (906, 8), (924, 7), (938, 3), (952, 0)], 2.0)
    x, y = chain(c, 912, 0, 5, 0.3)
    lantern(c, x, y - 2)
    # a short stub of roots so that the gaps are uneven
    c.lip([(1094, 0), (1108, 5), (1126, 9), (1144, 6), (1158, 0)], 0.0)
    c.limb((1128, -3, 13), (1131, 9, 10), (1124, 21, 6), (1127, 33, 2), ph=1.6)
    c.limb((1112, -3, 9), (1108, 9, 6), (1111, 20, 2), ph=2.6, lit=0)


def lantern(c, x, y):
    """Cage lamp with the flame gone, one pane broken out: 23 wide, 36 high."""
    c.paint(c.oval(x, y + 3, 4.5, 4) & ~c.oval(x, y + 3, 2, 1.7), None, 0.5, 1.0)
    roof = c.poly((x - 3, y + 6), (x + 3, y + 6), (x + 7, y + 11), (x + 13, y + 14), (x + 13, y + 17), (x - 13, y + 17), (x - 13, y + 14), (x - 7, y + 11))
    c.paint(roof, c.poly((x + 1, y + 6), (x + 3, y + 6), (x + 13, y + 14), (x + 13, y + 16), (x + 3, y + 16)), 0.9, 0.0)
    body = c.poly((x - 11, y + 17), (x + 11, y + 17), (x + 8, y + 33), (x - 8, y + 33))
    pane = c.poly((x - 7, y + 19), (x - 2, y + 19), (x - 2, y + 26), (x - 4, y + 28), (x - 3, y + 31), (x - 6, y + 31))
    pane2 = c.poly((x + 1, y + 19), (x + 8, y + 19), (x + 6, y + 31), (x + 1, y + 31))
    c.paint(body & ~pane, pane2, 0.6, 0.6)
    c.paint(c.poly((x - 10, y + 32), (x + 10, y + 32), (x + 10, y + 35), (x + 4, y + 38), (x - 4, y + 38), (x - 10, y + 35)), None, 0.7, 2.0)


def shroom(c, x, h, r, lean=0, ph=0.0):
    b = c.h + 2
    t = c.h - h
    c.limb((x - lean, b, r * 0.62), (x - lean * 0.3, (b + t) / 2, r * 0.42), (x, t + 4, r * 0.46), rim=0.3, ph=ph)
    d = r * 0.82
    cap = c.poly(*[tuple(q) for q in curve([(x - r, t + d * 0.86), (x - r * 0.86, t + d * 0.36), (x - r * 0.3, t), (x + r * 0.34, t + 1),
                                             (x + r * 0.88, t + d * 0.42), (x + r, t + d * 0.9), (x + r * 0.5, t + d * 1.06), (x - r * 0.45, t + d * 1.1)], True)])
    lit = c.blob((x + r * 0.05, t - 2), (x + r * 0.8, t + d * 0.15), (x + r * 1.1, t + d * 0.8), (x + r * 0.55, t + d * 0.66), (x + r * 0.25, t + d * 0.28))
    c.paint(cap, lit, 0.55, ph, part=True)


def ruins_bottom(c):
    b = c.h
    # the big fern: tall, thin, see-through
    c.lip([(168, 0), (190, 3), (208, 7), (238, 8), (262, 4), (286, 0)], 0.7)
    frond(c, [(222, b), (216, b - 24), (198, b - 42), (170, b - 42)], 13, 7, 0.0)
    frond(c, [(230, b), (250, b - 22), (274, b - 27), (296, b - 14)], 12, 7, 1.0)
    frond(c, [(226, b), (226, b - 29), (238, b - 48), (263, b - 54)], 13, 8, 2.0)
    # root knuckles: a root as thick as an arm that dips in and out of the earth, mushrooms on its back
    c.lip([(560, 0), (580, 4), (606, 7), (650, 5), (690, 6), (716, 3), (738, 0)], 1.4)
    c.limb((640, b + 5, 13), (652, b - 9, 12), (668, b - 17, 11), (684, b - 10, 10), (694, b + 5, 9), rim=0.6, ph=0.6)
    c.limb((692, b + 3, 7), (704, b - 7, 7), (718, b - 5, 5), (730, b + 4, 4), rim=0.5, ph=2.2, lit=0)
    c.limb((576, b + 6, 15), (588, b - 10, 16), (608, b - 21, 16), (630, b - 15, 14), (644, b + 6, 13), rim=0.6, ph=0.0, part=True)
    c.limb((604, b - 20, 8), (598, b - 4, 7), (590, b + 5, 6), rim=0.0, lit=0)
    # mushrooms
    c.lip([(938, 0), (954, 4), (980, 7), (1010, 5), (1030, 0)], 2.4)
    shroom(c, 1006, 17, 9, 3, 1.5)
    shroom(c, 958, 22, 11, -4, 3.0)
    shroom(c, 981, 38, 17, 3, 0.2)
    # a fallen block, half sunk
    m = c.poly((1146, b + 2), (1141, b - 11), (1147, b - 17), (1180, b - 24), (1186, b - 20), (1192, b + 2))
    c.lip([(1120, 0), (1136, 4), (1196, 5), (1216, 0)], 0.2)
    c.paint(m, c.poly((1184, b - 21), (1190, b + 2), (1172, b + 2), (1168, b - 17)), 0.75, 1.0)


# --- crystal --------------------------------------------------------------------------------
def shard(c, x, y, tilt, ln, w, ph=0.0, split=0.12, broken=False, part=True):
    """A long prism from (x, y), tilt in degrees off straight down (top) or straight up (bottom).
    Two flat faces meet in a ridge; the right one is lit, its long edge carries the rim."""
    s = 1 if c.hangs else -1
    t = math.radians(tilt)
    ax = np.array([sin(t), s * cos(t)])
    nr = np.array([cos(t), -s * sin(t)])
    at = lambda u, v: tuple(np.array([x, y]) + ax * u * ln + nr * v * w)
    if broken:
        tip = [at(0.90, 0.5), at(1.0, 0.30), at(0.93, 0.05), at(0.97, -0.2), at(0.86, -0.5)]
    else:
        tip = [at(0.80, 0.5), at(1.0, split), at(0.88 - w / ln * 0.55, -0.5)]
    m = c.poly(at(-0.15, -0.36), at(-0.15, 0.36), *tip)
    lit = c.poly(at(-0.2, split), at(-0.2, 0.6), at(0.80, 0.56), at(1.02, split + 0.02), at(0.72, split))
    c.paint(m, lit, 0.0, ph, part)
    edge = m & ~shift(m, -1, 1)
    lo, hi = sorted((at(0.28, 0)[1], at(0.72, 0)[1]))
    c.put(edge & lit & (c.y >= lo) & (c.y <= hi), 2)


def crystal_top(c):
    c.lip([(70, 0), (92, 5), (110, 13), (138, 16), (166, 12), (188, 5), (210, 0)], 0.3)
    shard(c, 104, 2, -24, 46, 14, 1)
    shard(c, 172, 2, 27, 42, 13, 2)
    shard(c, 122, 0, -9, 64, 17, 3)
    shard(c, 155, 0, 13, 58, 16, 4)
    shard(c, 140, -4, 3, 109, 23, 0)
    # a geode split open in the vault: thick rind, teeth turned inwards
    c.lip([(520, 0), (540, 6), (640, 7), (662, 0)], 1.0)
    shell = c.blob((534, -14), (536, 20), (551, 41), (572, 51), (590, 50), (610, 44), (632, 32), (644, 10), (642, -14))
    hole = c.blob((556, -12), (554, 12), (564, 28), (580, 36), (594, 35), (612, 27), (624, 12), (622, -12))
    crack = c.poly((596, 30), (604, 26), (606, 38), (600, 44), (606, 58), (598, 58), (594, 44), (599, 38))
    rind = shell & ~hole & ~crack
    c.paint(rind, c.poly((606, 60), (606, 30), (622, 22), (632, 2), (648, 0), (648, 60)), 0.6, 0.7)
    for x, y, tx, ty, w in ((556, 6, 570, 10, 8), (560, 20, 574, 19, 9), (571, 31, 579, 19, 9), (585, 36, 587, 20, 9),
                            (612, 26, 602, 15, 9), (621, 14, 607, 8, 8), (557, -6, 572, 0, 8), (623, 2, 610, -2, 7)):
        d = np.array([tx - x, ty - y], float)
        n = np.array([-d[1], d[0]]) / length(d) * w / 2
        o = np.array([x, y]) - d * 0.35
        k = o + d * 0.85
        m = c.poly(o - n, o + n, k + n, (tx, ty), k - n)
        c.paint(m, c.poly(o, o + n * 1.2, k + n * 1.2, (tx, ty)) if n[0] > 0 else c.poly(o, o - n * 1.2, k - n * 1.2, (tx, ty)), 0.0)
        c.put(grow(m) & rind, 0)
    # one lone shard, broken off
    c.lip([(872, 0), (890, 6), (908, 10), (926, 6), (944, 0)], 2.0)
    shard(c, 916, 0, 16, 30, 11, 1)
    shard(c, 904, -4, -7, 58, 19, 1, broken=True)
    # low teeth
    c.lip([(1086, 0), (1104, 5), (1126, 9), (1150, 6), (1172, 0)], 0.0)
    shard(c, 1112, 0, -14, 22, 10, 2)
    shard(c, 1146, 0, 18, 20, 9, 2)
    shard(c, 1129, -2, 3, 40, 14, 3)


def crystal_bottom(c):
    b = c.h
    c.lip([(140, 0), (160, 5), (184, 9), (212, 8), (238, 4), (258, 0)], 0.6)
    shard(c, 170, b, -34, 32, 11, 1)
    shard(c, 224, b, 36, 34, 11, 2)
    shard(c, 182, b, -13, 35, 12, 3)
    shard(c, 210, b, 17, 39, 12, 4)
    shard(c, 196, b + 2, 3, 61, 13, 0)
    # cracked geode lying open like a bowl
    c.lip([(556, 0), (580, 4), (664, 5), (694, 0)], 1.5)
    back = c.blob((580, b - 14), (592, b - 28), (616, b - 33), (644, b - 31), (662, b - 22), (666, b - 10), (624, b - 4))
    c.paint(back, back & shift(back, -3, 4) & shift(back, 3, 4), 0.8, 0.9)
    for x, tilt, ln, w in ((594, -22, 22, 10), (608, -9, 28, 11), (642, 13, 28, 11), (625, 2, 38, 13)):
        shard(c, x, b - 5, tilt, ln, w)
    bowl = c.poly((572, b - 17), (580, b - 21), (588, b - 14), (598, b - 17), (606, b - 11), (618, b - 14), (626, b - 8), (638, b - 13),
                  (648, b - 11), (660, b - 18), (672, b - 20), (676, b - 9), (668, b + 3), (582, b + 3), (574, b - 6))
    c.paint(bowl, c.poly((652, b - 16), (672, b - 22), (678, b - 8), (668, b + 3), (650, b + 3), (656, b - 6)), 0.5, 2.0, part=True)
    c.put(c.stroke((618, b - 13, 2), (622, b - 7, 2), (617, b - 3, 2), (621, b + 1, 2), smooth=False), 1)
    # leaning pair and a chip
    c.lip([(976, 0), (996, 4), (1020, 7), (1046, 4), (1064, 0)], 2.2)
    shard(c, 1012, b, -30, 26, 12, 1, broken=True)
    shard(c, 1024, b + 1, 24, 35, 13, 2)
    c.lip([(1168, 0), (1180, 4), (1200, 5), (1216, 0)], 0.0)
    shard(c, 1192, b, 12, 21, 9, 1)


# --- foundry --------------------------------------------------------------------------------
def gear(c, cx, cy, r, teeth, a0=0.0, ph=0.0):
    pts = []
    for i in range(teeth):
        for da, rr in ((-0.34, r - 9), (-0.24, r), (0.24, r), (0.34, r - 9)):
            a = a0 + 2 * math.pi * (i + da) / teeth
            pts.append((cx + rr * cos(a), cy + rr * sin(a)))
    m = c.poly(*pts)
    ring = c.oval(cx, cy, r - 14) & ~c.oval(cx, cy, r - 20)
    void = c.oval(cx, cy, r - 22) & ~c.oval(cx, cy, r * 0.30)
    for i in range(3):
        a = a0 + 0.35 + math.pi * i / 3
        dx, dy = cos(a) * r, sin(a) * r
        void &= ~c.stroke((cx - dx, cy - dy, 8), (cx + dx, cy + dy, 8), smooth=False)
    c.paint(m & ~void, ring, 0.7, ph)


def flange(c, x0, y0, x1, y1, ph=0.0):
    m = c.poly((x0 + 1, y0), (x1, y0), (x1 + 1, y0 + 1), (x1 + 1, y1), (x1, y1 + 1), (x0 + 1, y1 + 1), (x0, y1), (x0, y0 + 1))
    if x1 - x0 > y1 - y0:
        c.paint(m, c.box(x0 + (x1 - x0) * 0.62, y0, x1 - 3, y1), 0.0, part=True)
        c.put(c.box(round(x0 + (x1 - x0) * 0.68), y0, x1 - 1, y0), 2)
    else:
        c.paint(m, c.box(x0 + 1, y0 + 2, x1 - 1, y0 + (y1 - y0) * 0.38), 0.0, part=True)
        c.put(c.box(x1, y0 + 2, x1, round(y0 + (y1 - y0) * 0.4)), 2)


def foundry_top(c):
    # a fat pipe with an elbow, its mouth torn; a thin one beside it
    c.lip([(84, 0), (92, 7), (196, 7), (206, 0)], 0.4, round=False)
    c.paint(c.box(172, -4, 181, 34), c.box(177, -4, 179, 34), 0.0)
    c.put(c.box(181, 12, 181, 22), 2)
    flange(c, 169, 24, 184, 29)
    c.paint(c.poly((172, 30), (182, 30), (182, 41), (179, 38), (176, 44), (172, 39)), c.box(177, 30, 179, 37), 0.0)
    m = c.stroke((114, -10, 25), (114, 24, 25), (118, 38, 25), (130, 45, 25), (150, 46, 25))
    torn = c.poly((152, 20), (170, 20), (170, 70), (149, 70), (153, 60), (148, 54), (154, 47), (149, 40), (155, 33))
    lit = c.stroke((121, -10, 6), (121, 22, 6), (124, 32, 6), (133, 38, 6), (156, 39, 6))
    c.paint(m & ~torn, lit, 0.5, 1.0)
    flange(c, 98, 14, 130, 21)
    flange(c, 134, 31, 140, 60)
    # hook
    c.paint(c.box(478, -4, 505, 6), c.box(494, 0, 503, 4), 0.0)
    x, y = chain(c, 492, 4, 6, 0.0)
    c.paint(c.oval(x, y + 2, 5.5) , c.oval(x + 2, y + 1, 2.5), 0.6, 0.2, part=True)
    c.limb((x, y + 6, 6), (x + 1, y + 14, 6), (x + 8, y + 20, 7), (x + 6, y + 29, 7), (x - 3, y + 31, 6), (x - 9, y + 25, 4), (x - 9, y + 19, 1.5), rim=0.7, ph=1.2)
    # the lower edge of a great gear
    gear(c, 800, -16, 68, 16, 0.12, 0.4)
    # torn girder end: two flanges and a web with round holes
    g = c.poly((1064, -3), (1140, -3), (1148, 22), (1139, 20), (1133, 25), (1127, 21), (1076, 21))
    g &= ~(c.oval(1090, 9, 5) | c.oval(1108, 9, 5) | c.oval(1126, 9, 5))
    c.paint(g, None, 0.0)
    c.put(c.poly((1077, 18), (1126, 18), (1127, 20), (1077, 20)), 1)
    c.put(c.box(1064, 0, 1140, 1), 1)
    c.limb((1084, 20, 3), (1086, 32, 2.5), (1081, 40, 2), (1084, 47, 1.5), lit=0, rim=0.3)


def foundry_bottom(c):
    b = c.h
    # slag heap: big slumped lumps
    c.lip([(92, 0), (112, 5), (222, 6), (248, 0)], 0.4)
    c.paint(c.blob((116, b + 6), (118, b - 9), (132, b - 17), (152, b - 14), (160, b + 6)), c.poly((136, b - 20), (156, b - 16), (160, b), (148, b - 4), (142, b - 12)), 0.6, 0.0)
    c.paint(c.blob((188, b + 6), (190, b - 12), (206, b - 17), (222, b - 9), (228, b + 6)), c.poly((206, b - 20), (224, b - 10), (228, b + 2), (216, b - 4), (212, b - 11)), 0.6, 1.0)
    c.paint(c.poly((142, b + 4), (146, b - 14), (154, b - 28), (168, b - 34), (181, b - 31), (193, b - 19), (202, b + 4)),
            c.poly((170, b - 36), (183, b - 32), (195, b - 18), (203, b + 4), (190, b + 4), (184, b - 12), (175, b - 20)), 0.7, 2.0, part=True)
    c.put(c.poly((154, b - 12), (162, b - 19), (168, b - 17), (163, b - 8), (156, b - 5)), 1)
    # grating, leaning, see-through
    c.lip([(520, 0), (532, 4), (612, 5), (628, 0)], 1.4)
    x0, x1, k = 536, 598, 0.24
    f = lambda x, h: (x + k * h, b - h + (x - x0) * 0.06)
    m = np.zeros((b, W), bool)
    for x in range(x0, x1 + 1, 10):
        m |= c.stroke((*f(x, -4), 3.2), (*f(x, 40), 3.2), smooth=False)
    m &= ~c.poly(f(x1 - 9, 46), f(x1 - 9, 24), f(x1 + 14, 24), f(x1 + 14, 46))
    for h in (8, 22):
        m |= c.stroke((*f(x0 - 2, h), 3), (*f(x1 + 2, h), 3), smooth=False)
    m |= c.stroke((*f(x0 - 4, 39), 5), (*f(x1 - 17, 39), 5), smooth=False)
    c.paint(m, None, 0.45, 0.2)
    # standing pipe with a valve wheel: the tall thin one
    c.lip([(842, 0), (856, 4), (896, 5), (912, 0)], 0.2)
    c.paint(c.box(873, b - 55, 879, b + 2), c.box(877, b - 55, 878, b), 0.0)
    c.put(c.box(879, b - 34, 879, b - 25), 2)
    flange(c, 869, b - 14, 883, b - 9)
    flange(c, 870, b - 59, 882, b - 55)
    wx, wy = 876, b - 43
    wheel = c.oval(wx, wy, 13, 11) & ~c.oval(wx, wy, 9.2, 7.4)
    wheel |= c.stroke((wx - 11, wy - 4, 2.4), (wx + 11, wy + 4, 2.4), smooth=False) | c.stroke((wx - 5, wy + 9, 2.4), (wx + 5, wy - 9, 2.4), smooth=False)
    c.paint(wheel, None, 0.7, 0.4, part=True)
    c.paint(c.oval(wx, wy, 3.5), None, 0.6, 0.0)
    # a sunk gear
    gear(c, 1140, b + 16, 48, 12, 0.1, 1.0)
    c.lip([(1076, 0), (1094, 4), (1190, 4), (1206, 0)], 0.2)


# --- gale -----------------------------------------------------------------------------------
def cloth(c, x, y, ln, w, blow, ph=0.0, tails=2, slack=6):
    """A strip tied at the top: it widens, folds over the wind and ends in torn tails."""
    p = curve([(x, y), (x + blow * 0.18, y + ln * 0.34), (x + blow * 0.62 + slack, y + ln * 0.62), (x + blow, y + ln)], steps=10)
    n = len(p) - 1
    half = lambda t: w * (0.28 + 0.72 * min(1, t * 3.2)) / 2 * (1 + 0.12 * sin(7 * t + ph))
    l, r, mid = [], [], []
    for i, q in enumerate(p):
        d = p[min(i + 1, n)] - p[max(i - 1, 0)]
        d = d / length(d)
        nr = np.array([d[1], -d[0]])
        h = half(i / n)
        l.append(tuple(q - nr * h)), r.append(tuple(q + nr * h)), mid.append(tuple(q + nr * h * (0.1 + 0.45 * sin(5 * i / n + ph))))
    d = p[n] - p[n - 1]
    d = d / length(d)
    end = []
    for j in range(tails * 2 + 1):
        t = j / (tails * 2)
        base = np.array(r[-1]) * (1 - t) + np.array(l[-1]) * t
        end.append(tuple(base + d * (w * (0.5 + 0.25 * sin(3 * j + ph)) if j % 2 == 0 else -w * 0.45)))
    m = c.poly(*r, *end, *l[::-1])
    lit = c.poly(*mid[n // 5:], *r[::-1][:-(n // 5)])
    c.paint(m, lit, 0.5, ph, part=True)


def horn(c, x, y, ln, w, bend, ph=0.0, rings=3):
    """Stone worn to a horn by the wind: thick foot, long tapering bow, a few cut rings."""
    s = 1 if c.hangs else -1
    pts = [(x, y - s * 6, w), (x + bend * 0.04, y + s * ln * 0.3, w * 0.80), (x + bend * 0.34, y + s * ln * 0.66, w * 0.48), (x + bend, y + s * ln, 1.6)]
    m = c.limb(*pts, rim=0.6, ph=ph, lit=0.36, part=True)
    p = curve(pts, steps=12)
    for i in range(rings):
        q = p[13 + i * 6]
        d = p[14 + i * 6][:2] - q[:2]
        d = d / length(d)
        nr = np.array([-d[1], d[0]])
        a, e = q[:2] - nr * q[2] * 0.7, q[:2] + nr * q[2] * 0.7
        bow = q[:2] + d * q[2] * 0.22
        c.put(c.stroke((*a, 1.6), (*bow, 1.6), (*e, 1.6)) & m, 0)


def gale_top(c):
    # a line of prayer cloths between two horns
    c.lip([(56, 0), (72, 6), (92, 9), (112, 5), (126, 0)], 0.4)
    c.lip([(196, 0), (212, 5), (230, 8), (246, 4), (262, 0)], 0.9)
    horn(c, 88, 0, 34, 20, -10, 1.0, 2)
    horn(c, 232, 0, 28, 17, 12, 2.0, 1)
    rope = [(88, 11), (118, 21), (152, 25), (190, 21), (230, 9)]
    for t, ln, w, blow, ph in ((108, 26, 9, 12, 0.0), (128, 38, 11, 16, 1.4), (150, 30, 10, 15, 2.6), (171, 42, 11, 18, 0.7), (194, 24, 9, 13, 3.6)):
        y = np.interp(t, [q[0] for q in curve(rope)], [q[1] for q in curve(rope)])
        cloth(c, t, y, ln, w, blow, ph, slack=3)
    c.paint(c.stroke(*[(x, y, 2.6) for x, y in rope]), None, 0.4, 0.3)
    # the long one: a single torn banner
    c.lip([(598, 0), (614, 5), (634, 8), (654, 5), (672, 0)], 1.4)
    c.limb((646, 0, 4), (649, 14, 3), (645, 26, 3), (648, 34, 2.5), lit=0, rim=0.3)
    c.paint(c.oval(648, 35, 3.4), None, 0.5)
    c.paint(c.oval(626, 9, 5, 4), None, 0.6, 1.0)
    cloth(c, 626, 10, 80, 14, 24, 0.4, tails=2, slack=-8)
    # wind-carved horns
    c.lip([(944, 0), (962, 7), (992, 12), (1024, 9), (1046, 4), (1062, 0)], 2.0)
    horn(c, 1026, 2, 36, 18, 20, 0.0, 2)
    horn(c, 984, 2, 56, 27, 26, 2.0, 3)


def gale_bottom(c):
    b = c.h
    c.lip([(96, 0), (118, 5), (150, 10), (186, 7), (212, 3), (232, 0)], 0.6)
    horn(c, 178, b - 2, 26, 16, 17, 0.4, 1)
    horn(c, 146, b - 2, 55, 20, 25, 1.8, 3)
    grass(c, 126, ((-2, 18, -6, 3.2), (14, 22, -2, 3.4), (22, 15, 3, 3.2)), 0.2)
    # dry grass, big blades laid over by the wind, two seed heads
    c.lip([(520, 0), (544, 4), (580, 7), (612, 4), (636, 0)], 1.4)
    grass(c, 572, ((14, 28, -20, 4.0), (30, 35, -10, 4.4), (44, 32, -2, 4.4), (52, 22, 6, 4.2), (50, 12, 16, 4.0), (8, 17, -28, 3.6)), 0.0)
    for dx, hh, fx in ((52, 55, -4), (34, 43, -14)):
        p = [(572 + fx, b + 2, 2.4), (572 + fx + dx * 0.2, b - hh * 0.62, 2.0), (572 + fx + dx, b - hh, 1.6)]
        c.paint(c.stroke(*p), None, 0.3, 1.0)
        x, y = p[-1][:2]
        c.limb((x - 5, y - 1, 2), (x + 4, y + 1, 5), (x + 12, y + 6, 4.4), (x + 17, y + 12, 1.4), rim=0.6, ph=0.5, lit=0.4)
    # a rope over a low stone
    c.lip([(904, 0), (920, 4), (990, 5), (1010, 0)], 2.0)
    m = c.poly((924, b + 2), (926, b - 12), (936, b - 21), (962, b - 24), (980, b - 17), (990, b + 2))
    c.paint(m, c.poly((956, b - 26), (964, b - 24), (981, b - 17), (990, b + 2), (974, b + 2), (970, b - 13)), 0.6, 0.0)
    for k in (0, 6):
        c.put(c.stroke((938 + k, b - 25, 5), (944 + k, b - 11, 5), (942 + k, b + 2, 5)) & m, 0)
        c.put(c.stroke((939 + k, b - 25, 2), (945 + k, b - 11, 2), (943 + k, b + 2, 2)) & m, 1)
    c.lip([(1136, 0), (1152, 3), (1172, 5), (1192, 0)], 0.0)
    grass(c, 1160, ((10, 20, -8, 3.6), (24, 24, -1, 3.8), (32, 14, 6, 3.6)), 1.0)


# --- tide -----------------------------------------------------------------------------------
def kelp(c, pts, ph=0.0, leaf=0, n=0):
    """A broad ribbon with a wavy edge; leaf > 0: a stalk with blades."""
    p = curve([(x, y, w) for x, y, w in pts], steps=12)
    if leaf:
        c.paint(c.stroke(*[(x, y, 2.8 - i * 0.4) for i, (x, y, _) in enumerate(pts)]), None, 0.3, ph)
        for i in range(n):
            k = int((0.2 + 0.78 * i / (n - 1)) * (len(p) - 1))
            q = p[k]
            sd = 1 if i % 2 else -1
            ln = leaf * (1 - 0.45 * i / n)
            c.limb((q[0], q[1], 2), (q[0] + sd * ln * 0.45, q[1] - ln * 0.35, 5.4), (q[0] + sd * ln * 0.95, q[1] - ln * 0.9, 1.4), rim=0.5, ph=ph + i, lit=0.4 if sd > 0 else 0)
        return
    q = [(x + 1.6 * sin(i * 0.55 + ph), y, w * (1 + 0.18 * sin(i * 0.8 + ph))) for i, (x, y, w) in enumerate(p)]
    m = c.stroke(*q[::3])
    mid = c.stroke(*[(x + w * 0.24, y, w * 0.34) for x, y, w in q[2::3]])
    c.paint(m, mid, 0.5, ph, part=True)


def coral(c, x, y, ln, a, w, depth, ph=0.0):
    """Branching coral: thick, blunt arms that fork wide."""
    e = (x + sin(a) * ln, y - cos(a) * ln)
    mid = (x + sin(a * 0.6) * ln * 0.5, y - cos(a * 0.6) * ln * 0.5)
    c.limb((x, y, w), (*mid, w * 0.86), (*e, w * 0.8), rim=0.55, ph=ph, lit=0.34)
    if depth:
        coral(c, *e, ln * 0.74, a - 0.62, w * 0.76, depth - 1, ph + 1)
        coral(c, *e, ln * 0.66, a + 0.55, w * 0.76, depth - 1, ph + 2)


def tide_top(c):
    # net with floats between two hooks
    c.lip([(70, 0), (86, 6), (100, 8), (114, 4), (126, 0)], 0.2)
    c.lip([(196, 0), (208, 5), (222, 8), (238, 4), (252, 0)], 1.2)
    hem = curve([(94, 4), (106, 30), (134, 50), (166, 53), (200, 36), (222, 4)], steps=14)
    area = c.poly(*[tuple(q) for q in hem])
    mesh = np.zeros_like(area)
    for k in range(-8, 26):
        x = 90 + k * 13
        mesh |= c.stroke((x, -4, 1.5), (x + 34, 34, 1.5), (x + 62, 62, 1.5)) | c.stroke((x, -4, 1.5), (x - 34, 34, 1.5), (x - 62, 62, 1.5))
    tear = c.blob((176, 12), (192, 8), (198, 22), (186, 32), (174, 26))
    c.put(mesh & area & ~tear, 0)
    c.paint(c.stroke((94, 3, 2.6), (128, 6, 2.6), (160, 7, 2.6), (192, 6, 2.6), (222, 3, 2.6)), None, 0.3, 1.0)     # head rope
    c.paint(c.stroke(*[(x, y, 3.2) for x, y in hem]), None, 0.35, 0.0)
    for i, r in ((13, 6), (28, 7), (43, 6.5), (57, 6)):
        x, y = hem[i]
        c.paint(c.oval(x, y + 2, r, r * 0.9), c.oval(x + r * 0.34, y + 2 - r * 0.3, r * 0.48), 0.6, i, part=True)
    # kelp ribbons, one long
    c.lip([(560, 0), (578, 7), (602, 12), (630, 9), (650, 4), (668, 0)], 0.8)
    kelp(c, [(584, 0, 8), (579, 18, 10), (586, 34, 8), (580, 50, 2)], 1.0)
    kelp(c, [(632, 0, 7), (637, 14, 9), (631, 28, 7), (636, 40, 2)], 2.0)
    kelp(c, [(606, -4, 9), (611, 20, 12), (601, 46, 12), (610, 72, 9), (603, 102, 2)], 0.0)
    # a float on a line, and limestone teeth
    c.lip([(926, 0), (946, 6), (966, 10), (1000, 12), (1022, 7), (1044, 0)], 2.0)
    for x, ln, w in ((994, 44, 20), (1016, 24, 12), (954, 20, 11)):
        m = c.poly((x - w / 2 - 3, -2), (x + w / 2 + 3, -2), (x + w * 0.34, ln * 0.4), (x + w * 0.16, ln * 0.8), (x + 1, ln), (x - w * 0.2, ln * 0.74), (x - w * 0.38, ln * 0.4))
        c.paint(m, c.poly((x + w * 0.1, -2), (x + w, -2), (x + w * 0.5, ln * 0.4), (x + 1, ln), (x + w * 0.04, ln * 0.4)), 0.6, x, part=True)
    c.paint(c.stroke((972, 6, 2.2), (974, 30, 2.2), (971, 50, 2.2)), None, 0.0)
    c.paint(c.oval(971, 57, 8.5, 8), c.oval(974, 54, 4.2, 3.8), 0.6, 0.5, part=True)
    c.put(c.box(963, 57, 979, 58) & (c.a[..., 3] > 0), 0)
    c.limb((971, 64, 2.4), (973, 71, 2), (970, 77, 1.5), lit=0, rim=0)


def tide_bottom(c):
    b = c.h
    # mooring post with rope turns and a slack line
    c.lip([(136, 0), (156, 4), (190, 7), (222, 5), (250, 0)], 0.4)
    m = c.poly((168, b + 2), (169, b - 44), (172, b - 51), (185, b - 54), (189, b - 48), (190, b + 2))
    c.paint(m, c.poly((183, b - 55), (190, b - 48), (191, b + 2), (184, b + 2)), 0.5, 0.0)
    for k in range(3):
        c.limb((166, b - 36 + k * 6, 5), (179, b - 33 + k * 6, 5), (192, b - 37 + k * 6, 5), rim=0.7, ph=k, lit=0.3, part=True)
    c.paint(c.stroke((190, b - 25, 3), (204, b - 8, 3), (226, b - 6, 3), (246, b + 2, 3)), None, 0.5, 0.0)
    # coral
    c.lip([(520, 0), (544, 5), (576, 9), (612, 6), (636, 0)], 1.0)
    coral(c, 578, b - 2, 17, 0.08, 11, 2, 0.0)
    coral(c, 552, b - 1, 12, -0.45, 9, 1, 1.0)
    coral(c, 606, b - 1, 12, 0.4, 9, 1, 2.0)
    # tall kelp stalk
    c.lip([(860, 0), (878, 4), (900, 6), (922, 3), (938, 0)], 2.0)
    kelp(c, [(896, b + 2, 3), (902, b - 18, 3), (895, b - 34, 3), (900, b - 50, 3)], 0.3, 17, 6)
    kelp(c, [(908, b + 2, 3), (914, b - 10, 3), (912, b - 23, 3)], 1.3, 12, 4)
    # a stove-in float among pebbles
    c.lip([(1116, 0), (1134, 4), (1180, 5), (1200, 0)], 0.0)
    m = c.oval(1156, b - 10, 16, 14)
    c.paint(m, c.poly((1160, b - 26), (1176, b - 20), (1176, b), (1164, b - 2), (1166, b - 14)), 0.6, 1.0)
    c.put(c.stroke((1138, b - 8, 3), (1156, b - 5, 3), (1174, b - 11, 3)) & m, 0)
    c.paint(c.oval(1150, b - 24, 4.5, 4) & ~c.oval(1150, b - 24, 2, 1.6), None, 0.4)


# --- dusk -----------------------------------------------------------------------------------
def block(c, x0, y0, x1, y1, ph=0.0, rim=True):
    """Dressed slate: a chamfered block, lit on its right face, a thin line on the upper edge."""
    m = c.poly((x0, y0 + 1), (x0 + 1, y0), (x1, y0), (x1 + 1, y0 + 1), (x1 + 1, y1), (x1, y1 + 1), (x0 + 1, y1 + 1), (x0, y1))
    w = x1 - x0
    c.paint(m, c.box(round(x1 - w * 0.34), y0 + 2, x1 - 2, y1 - 2), 0.0)
    if rim:
        c.put(c.box(x1, y0 + 2, x1, round(y0 + (y1 - y0) * 0.6)), 2)


def bob(c, x, y0, ln, s, ph=0.0):
    """Plumb bob on its line."""
    c.put(c.box(x, y0, x + (1 if s > 1 else 0), y0 + ln), 0)
    y = y0 + ln
    cx = x + (1 if s > 1 else 0.5)
    c.paint(c.box(round(cx - 2 * s), y, round(cx + 2 * s) - 1, round(y + 3 * s)), None, 0.0)
    m = c.poly((cx - 3 * s, y + 3 * s), (cx + 3 * s, y + 3 * s), (cx + 5.5 * s, y + 7 * s), (cx + 4.5 * s, y + 11 * s), (cx, y + 21 * s), (cx - 4.5 * s, y + 11 * s), (cx - 5.5 * s, y + 7 * s))
    c.paint(m, c.poly((cx + 0.6 * s, y + 3 * s), (cx + 3 * s, y + 3 * s), (cx + 6 * s, y + 7 * s), (cx + 5 * s, y + 11 * s), (cx, y + 21 * s), (cx + 1.4 * s, y + 9 * s)), 0.75, ph)


def dusk_top(c):
    # lamp post, head down: plinth on the vault, the lamp at the far end
    block(c, 112, -4, 165, 5)
    block(c, 122, 6, 155, 14)
    c.paint(c.poly((130, 15), (147, 15), (143, 23), (134, 23)), c.poly((141, 15), (147, 15), (143, 23), (140, 23)), 0.0)
    c.paint(c.box(136, 23, 141, 66), c.box(139, 23, 140, 66), 0.0)
    c.put(c.box(141, 30, 141, 46), 2)
    c.paint(c.box(133, 33, 144, 36) | c.box(133, 61, 144, 64), c.box(140, 33, 143, 36) | c.box(140, 61, 143, 64), 0.0)
    for s in (-1, 1):            # scrolled brackets
        c.paint(c.stroke((138.5 + s * 3, 48, 2.4), (138.5 + s * 11, 50, 2.4), (138.5 + s * 12, 58, 2.4), (138.5 + s * 7, 59, 2.2)), None, 0.5 if s > 0 else 0)
    c.paint(c.box(129, 66, 148, 68), None, 0.0)
    c.put(c.box(141, 66, 148, 66), 2)
    glass = c.poly((131, 69), (147, 69), (151, 86), (127, 86))
    void = c.poly((133, 71), (137, 71), (136, 84), (130, 84))
    c.paint(glass & ~void, c.poly((141, 71), (145, 71), (148, 84), (141, 84)), 0.0)
    c.put(glass & ~shift(glass, -1, 0) & (c.y > 71) & (c.y < 81), 2)
    c.paint(c.poly((124, 86), (155, 86), (155, 88), (147, 94), (142, 97), (140, 104), (138, 104), (136, 97), (131, 94), (124, 88)),
            c.poly((143, 88), (155, 88), (147, 94), (142, 97), (140, 103), (140, 95)), 0.0)
    c.put(c.box(143, 86, 154, 86), 2)
    # plumb bobs from a coping
    block(c, 470, -4, 505, 6)
    block(c, 507, -4, 530, 9)
    block(c, 532, -4, 556, 5)
    bob(c, 488, 6, 26, 1.0, 0.0)
    bob(c, 518, 9, 46, 1.6, 0.0)
    bob(c, 545, 5, 12, 1.0, 1.0)
    # the underside of a stair: it climbs down to the right
    for i in range(4):
        x = 800 + i * 19
        block(c, x, -4 if i < 3 else 14, x + 18, 14 + i * 12 - (0 if i < 3 else 2))
        c.put(c.box(x + 1, 14 + i * 12 - (0 if i < 3 else 2) + 1, x + 20, 14 + i * 12 + 2 - (0 if i < 3 else 2)), 0)
        c.put(c.box(x + 12, 14 + i * 12 + 1 - (0 if i < 3 else 2), x + 20, 14 + i * 12 + 1 - (0 if i < 3 else 2)), 1)
    # two hanging merlons
    block(c, 1098, -4, 1121, 13)
    block(c, 1124, -4, 1150, 21)
    block(c, 1153, -4, 1170, 8)


def dusk_bottom(c):
    b = c.h
    # stair edge with a railing
    for i in range(4):
        x = 140 + i * 20
        h = 7 + i * 7
        block(c, x, b - h, x + 19, b + 3, rim=False)
        c.paint(c.box(x - 2, b - h - 2, x + 20, b - h), c.box(x + 10, b - h - 2, x + 20, b - h), 0.0)
        c.put(c.box(x + 13, b - h - 2, x + 20, b - h - 2), 2)
        c.put(c.box(x + 9, b - h - 27, x + 10, b - h - 2), 0)
    c.paint(c.stroke((146, b - 33, 3), (212, b - 54, 3), smooth=False), None, 0.6, 0.0)
    c.paint(c.oval(213, b - 55, 4), c.oval(214, b - 56, 2), 0.6, 0.0)
    # dressed blocks, one set askew
    block(c, 560, b - 14, 597, b + 3)
    block(c, 600, b - 14, 626, b + 3)
    m = c.poly((572, b - 13), (577, b - 33), (608, b - 26), (604, b - 13))
    c.paint(m, c.poly((599, b - 26), (606, b - 24), (602, b - 17), (596, b - 17)), 0.8, 1.0)
    # finial: the thin tall one
    block(c, 892, b - 7, 931, b + 3)
    block(c, 899, b - 15, 924, b - 8)
    c.paint(c.poly((907, b - 14), (916, b - 14), (914, b - 43), (909, b - 43)), c.poly((912, b - 16), (915, b - 16), (913, b - 43), (912, b - 43)), 0.0)
    c.put(c.box(914, b - 38, 914, b - 29), 2)
    c.paint(c.box(904, b - 26, 919, b - 23), c.box(912, b - 26, 918, b - 24), 0.0, part=True)
    c.paint(c.poly((911.5, b - 60), (917, b - 49), (912, b - 39), (906, b - 49)), c.poly((912, b - 60), (917, b - 49), (912, b - 39)), 0.7, 0.0, part=True)
    # single block
    block(c, 1150, b - 11, 1187, b + 3)
    block(c, 1163, b - 20, 1182, b - 12)


# --- eaves ----------------------------------------------------------------------------------
def timber(c, x0, y0, x1, y1, w, ph=0.0, part=True):
    """A squared beam from end to end, its upper or right face lit; one long check in the wood."""
    d = np.array([x1 - x0, y1 - y0], float)
    d /= length(d)
    n = np.array([d[1], -d[0]])
    if n[0] - n[1] < 0:
        n = -n
    a, b = np.array([x0, y0], float), np.array([x1, y1], float)
    band = lambda u, v, s=0.0, e=0.0: c.poly(a + d * s + n * u, b - d * e + n * u, b - d * e + n * v, a + d * s + n * v)
    c.paint(band(-w / 2, w / 2), band(w / 2 - w * 0.36, w / 2 - 1), 0.55, ph, part=part)
    run = length(b - a)
    c.put(band(-w * 0.18, -w * 0.18 + 1.4, run * 0.2, run * 0.45), 1)


def drape(c, top, bottom, folds, ph=0.0, part=True):
    """A sheet hung from the points of `top` (left to right), its hem through `bottom` (right to left); folds: polylines."""
    m = c.poly(*top, *bottom)
    c.paint(m, None, 0.45, ph, part=part)
    for pts in folds:
        c.put(c.stroke(*[(x + w * 0.9, y, w) for x, y, w in pts]) & m, 1)
        c.put(c.stroke(*pts) & m, 0)
    return m


def acorn(c, x, y0, ln, ph=0.0):
    """The wooden acorn at the end of a blind-cord."""
    c.put(c.box(x, y0, x + 1, y0 + ln), 0)
    y = y0 + ln
    c.paint(c.poly((x - 4, y + 5), (x - 2, y), (x + 3, y), (x + 5, y + 5)), None, 0.0)
    c.paint(c.blob((x - 4, y + 6), (x + 5, y + 6), (x + 5, y + 12), (x + 1, y + 19), (x - 3, y + 12)), c.blob((x + 2, y + 7), (x + 5, y + 7), (x + 4, y + 13), (x + 2, y + 15)), 0.6, ph)


def eaves_top(c):
    # a line with two sheets pegged to it, one pulled half off
    c.paint(c.stroke((84, -3, 2.4), (150, 13, 2.4), (214, 14, 2.4), (292, -3, 2.4)), None, 0.3)
    drape(c, [(112, 5), (134, 10), (160, 13)], [(157, 40), (150, 62), (142, 58), (132, 66), (121, 60), (110, 64), (113, 34)],
          [((120, 8, 4), (118, 34, 5), (120, 60, 3)), ((141, 12, 5), (143, 38, 5), (138, 62, 3))], 0.2)
    drape(c, [(186, 14), (206, 14), (236, 9)], [(238, 30), (232, 44), (222, 41), (216, 56), (207, 74), (200, 84), (195, 60), (188, 40)],
          [((196, 15, 4), (199, 40, 5), (201, 76, 2)), ((218, 13, 4), (216, 36, 4), (211, 60, 2))], 1.4)
    for x, y in ((114, 4), (157, 11), (188, 12), (233, 7)):
        c.paint(c.box(x, y - 4, x + 3, y + 5), None, 0.0, part=True)
    # two blind-cords
    acorn(c, 486, -2, 52, 0.4)
    acorn(c, 509, -2, 24, 1.4)
    # a rafter's foot with its brace
    timber(c, 760, 2, 918, 2, 22, 0.3)
    timber(c, 836, 4, 884, 62, 15, 1.1)
    c.a[c.poly((872, 66), (884, 50), (898, 60), (894, 74), (878, 78))] = 0
    # a wicker cage, nobody in it
    c.put(c.box(1129, -2, 1130, 18), 0)
    cage = c.poly((1112, 64), (1112, 34), (1118, 23), (1130, 18), (1142, 23), (1148, 34), (1148, 64))
    hole = np.zeros_like(cage)
    for x in range(1115, 1146, 6):
        hole |= c.box(x, 28, x + 3, 45) | c.box(x, 48, x + 3, 61)
    hole &= c.poly((1115, 62), (1115, 36), (1121, 26), (1130, 22), (1139, 26), (1145, 36), (1145, 62))
    c.paint(cage & ~hole, c.box(1141, 20, 1148, 64), 0.5, 0.6)
    c.paint(c.box(1108, 64, 1151, 68), c.box(1130, 64, 1150, 66), 0.4)


def eaves_bottom(c):
    b = c.h
    # the back of a kitchen chair, one slat gone
    for x, top in ((150, 54), (184, 51)):
        c.paint(c.poly((x, b + 2), (x + 1, b - top), (x + 4, b - top - 4), (x + 7, b - top), (x + 7, b + 2)), c.box(x + 4, b - top, x + 5, b), 0.6, x)
    for y, h in ((44, 8), (27, 5)):
        c.paint(c.poly((156, b - y), (170, b - y - 3), (185, b - y + 1), (185, b - y + h), (170, b - y + h - 3), (156, b - y + h)), None, 0.5, y, part=True)
    c.paint(c.box(146, b - 9, 194, b + 2), c.box(172, b - 7, 192, b - 4), 0.5, 0.2, part=True)
    # a great reel of thread on its side, and what ran off it
    c.lip([(520, 0), (544, 3), (590, 5), (640, 3), (668, 0)], 0.3)
    body = c.box(560, b - 27, 606, b - 5)
    c.paint(body, c.box(562, b - 26, 604, b - 20), 0.0)
    for x in range(564, 606, 5):
        c.put(c.box(x, b - 26, x + 1, b - 6), 0)
    for x in (550, 606):
        c.paint(c.poly((x, b - 2), (x, b - 34), (x + 3, b - 37), (x + 7, b - 37), (x + 10, b - 34), (x + 10, b - 2)), c.box(x + 5, b - 34, x + 8, b - 6), 0.6, x, part=True)
    c.paint(c.stroke((600, b - 12, 2.6), (622, b - 3, 2.6), (640, b - 8, 2.6), (652, b - 2, 2.6), (672, b + 1, 2.6)), None, 0.4)
    # a bedpost and its rail
    c.paint(c.box(884, b - 38, 893, b + 2), c.box(889, b - 38, 891, b), 0.4)
    c.paint(c.oval(889, b - 49, 8.5, 8), c.oval(892, b - 52, 4), 0.7, 0.4)
    c.paint(c.box(881, b - 41, 897, b - 37) | c.box(882, b - 22, 896, b - 19), c.box(889, b - 41, 896, b - 39), 0.4, part=True)
    c.paint(c.box(894, b - 16, 962, b - 8), c.box(900, b - 15, 958, b - 13), 0.4, 1.0)
    c.a[c.poly((950, b - 20), (964, b - 20), (964, b), (954, b), (958, b - 9), (949, b - 13))] = 0
    # hat boxes
    for x0, x1, y0, y1 in ((1120, 1166, 0, 17), (1128, 1158, 17, 30)):
        c.paint(c.box(x0, b - y1, x1, b - y0 + 1), c.box(x1 - 13, b - y1 + 6, x1 - 3, b - y0 - 2), 0.4, x0)
        c.paint(c.box(x0 - 2, b - y1 - 1, x1 + 2, b - y1 + 4), c.box(x1 - 16, b - y1, x1, b - y1 + 1), 0.6, x0 + 1, part=True)


DRAW = {"ruins": (ruins_top, ruins_bottom), "crystal": (crystal_top, crystal_bottom), "foundry": (foundry_top, foundry_bottom),
        "gale": (gale_top, gale_bottom), "tide": (tide_top, tide_bottom), "dusk": (dusk_top, dusk_bottom), "eaves": (eaves_top, eaves_bottom)}


def strip(biome, k):
    c = Strip(biome, (TOP, BOTTOM)[k])
    DRAW[biome][k](c)
    assert k == 0 or not c.a[:BOTTOM - LOW, :, 3].any(), f"front_{biome}_bottom: taller than {LOW} px"
    return c.a


FILES = {f"atmosphere/front_{biome}_{part}.png": functools.partial(strip, biome, k)
         for biome in DRAW for k, part in enumerate(("top", "bottom"))}
