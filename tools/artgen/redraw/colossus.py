"""The first boss, the Lantern Colossus, and its two effect sheets.

The golem is a rig of hand-shaped masonry blocks. Every block is a polygon in the coordinates of
its body part; `Rig.block` cuts it into a face and bevelled edge planes and lights each plane by
its direction, once from the sky and once from the lantern in the chest. All frames, the falling
blocks of the death and the final heap included, are the same blocks in other places.

Screen layout (facing right, chest turned a little to the viewer): the near arm hangs at the
left of the cell, the far arm at the right, in slate shadow. Pixel (48, 95) is the ground point.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
from artkit import EMBER, GOLD, INK, MOSS, SLATE, STONE

R = K.R
S = 96
# Stone lit by the lantern. Red stays under 220, so lit stone never counts as an emitter.
WARM = K.ramp("33203a", "5b2f40", "8f4a42", "bd7046", "d6995a", "dab878")
IRON = K.ramp("1d1528", "3b2632", "694038", "a06a3c", "cf9c4e", "dbc487")


def cos_sin(deg):
    a = math.radians(deg)
    return K.cos(a), K.sin(a)


def down(deg, length):
    """Bone vector: 0 hangs down, 90 points forward (right), 180 up, negative angles go back."""
    a = math.radians(deg)
    return K.sin(a) * length, K.cos(a) * length


class Rig:
    def __init__(self, light=(46, 46), power=1.0, w=S, h=S):
        self.s = K.Spr(w, h)
        self.light, self.power = light, power
        self.floor = h - 1

    # -- masonry ------------------------------------------------------------------------------
    def block(self, pts, ramp=STONE, base=3, bevel=2.0, ring=None, crest=True, warm=None):
        """One dressed stone: flat face, bevelled edges, a dark gap all round. Only the stones that
        frame the window are lit by it (`warm`) until it blazes: then all of them are."""
        if warm is None:
            warm = 1.0 if self.power >= 1.6 else 0
        s = self.s
        m = s.poly(pts)
        if not m.any():
            return m
        s.put(R.dilate(m) & ~m, ramp[0] if ring is None else ring)
        X, Y = R.grid(s.w, s.h)
        area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))
        sgn = 1 if area > 0 else -1
        best = np.full(m.shape, 1e9)
        idx = np.full(m.shape, base)
        hot = np.zeros(m.shape, int)
        lx, ly = self.light
        for (ax, ay), (bx, by) in zip(pts, pts[1:] + pts[:1]):
            ll = math.hypot(bx - ax, by - ay)
            if ll < 0.5:
                continue
            nx, ny = (by - ay) / ll * sgn, -(bx - ax) / ll * sgn
            sky = -0.88 * ny + 0.34 * nx
            if sky > 0.55:
                w, tone = bevel, base + 1
            elif sky > 0.12:
                w, tone = max(1.1, bevel * 0.5), base + 1
            elif sky > -0.5:
                w, tone = bevel * 0.9, base - 1
            else:
                w, tone = bevel * 0.9, base - 2
            t = np.clip(((X - ax) * (bx - ax) + (Y - ay) * (by - ay)) / (ll * ll), 0, 1)
            d = np.hypot(X - ax - t * (bx - ax), Y - ay - t * (by - ay))
            mx, my = lx - (ax + bx) / 2, ly - (ay + by) / 2
            far = math.hypot(mx, my) + 1e-6
            facing = (mx * nx + my * ny) / far
            reach = (15 + 11 * self.power) * warm
            glow = facing * (1.25 - far / max(reach, 1)) * min(self.power, 1.6) if warm and far < reach else 0
            near = m & (d < best)
            best[near] = d[near]
            here = near & (d < w)
            idx[near] = base
            hot[near] = 0
            idx[here] = tone
            if crest and sky > 0.75:
                idx[near & (d < 1.0)] = base + 2
            if glow > 0.2 and facing > 0.5:
                ww = max(1.6, w) + (1.0 if self.power > 1.4 else 0)
                lit = near & (d < ww)
                hot[lit] = 2 if glow < 0.45 else 3
                hot[near & (d < 1.05)] = 2 if glow < 0.3 else 3 if glow < 0.6 else 4 if glow < 1.0 else 5
        idx = K.merge_specks(np.clip(idx, 1, 5), m)
        hot = K.merge_specks(hot, m)
        for t in range(1, 6):
            s.put(m & (idx == t) & (hot == 0), ramp[t])
            s.put(m & (hot == t), WARM[t])
        return m

    def cut(self, mask, pts, ramp=STONE, tone=1, lip=None):
        """A carved or cracked line on a block, with an optional lit lower lip."""
        ln = self.s.line(*pts) & mask
        if lip is not None:
            self.s.put(R.shift(ln, 0, 1) & mask, ramp[lip])
        self.s.put(ln, ramp[tone])

    def shaft(self, a, b, r0, r1, ramp=STONE, base=3):
        """Fluted column drum between two points, shaded as a cylinder."""
        s = self.s
        ll = math.hypot(b[0] - a[0], b[1] - a[1]) + 1e-6
        ux, uy = (b[0] - a[0]) / ll, (b[1] - a[1]) / ll
        px, py = -uy, ux
        if px < 0 or (abs(px) < 0.2 and py > 0):
            px, py = -px, -py
        m = s.poly([(a[0] + px * r0, a[1] + py * r0), (b[0] + px * r1, b[1] + py * r1),
                    (b[0] - px * r1, b[1] - py * r1), (a[0] - px * r0, a[1] - py * r0)])
        s.put(R.dilate(m) & ~m, ramp[0])
        X, Y = R.grid(s.w, s.h)
        t = np.clip(((X - a[0]) * ux + (Y - a[1]) * uy) / ll, 0, 1)
        u = ((X - a[0]) * px + (Y - a[1]) * py) / (r0 + (r1 - r0) * t)
        # A lit rib, a groove, darker towards the back and the underside.
        lift = (0.34 * px - 0.88 * py)
        lift = 0.34 if abs(lift) < 0.34 else lift
        v = u * (1 if lift > 0 else -1)
        idx = np.digitize(v, (-0.55, 0.0, 0.62, 2)) + base - 2
        idx[(v > 0.62)] = base
        idx[(v > 0.08) & (v <= 0.62)] = base + 1
        idx[np.abs(u + 0.2) < 0.5 / max(r0, 1)] = base - 2                  # one flute, not a comb
        s_idx = np.clip(idx, 1, 5)
        for k in range(1, 6):
            s.put(m & (s_idx == k), ramp[k])
        # The side that looks at the lantern.
        lx, ly = self.light
        cx, cy = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        side = (lx - cx) * px + (ly - cy) * py
        far = math.hypot(lx - cx, ly - cy)
        if self.power >= 1.6 and far < 24 + 13 * self.power and abs(side) > far * 0.35:
            uu = u * (1 if side > 0 else -1)
            s.put(m & (uu > 1 - 3.2 / r0), WARM[2])
            s.put(m & (uu > 1 - 2.2 / r0), WARM[4])
        return m

    # -- moss ---------------------------------------------------------------------------------
    def moss(self, mask, pts, light=True):
        """Draped moss: a spline patch on a block, lit along its upper edge."""
        s = self.s
        m = s.blob(pts) & R.dilate(mask)
        s.put(R.dilate(m) & ~s.alpha, INK)
        s.put(m, MOSS[2])
        s.put(m & ~R.shift(m, 0, -1), MOSS[1])
        s.put(m & R.shift(m, 0, -2) & R.shift(m, 0, 2) & R.shift(m, 1, 0) & ~R.shift(m, 0, 4), MOSS[3])
        if light:
            s.put(m & ~R.shift(m, 0, 1), MOSS[4])
        return m

    def strand(self, x, y, n, sway, tone=2):
        """A hanging strand; `sway` is how far its tip trails sideways."""
        s = self.s
        for k in range(n):
            t = k / max(n - 1, 1)
            xx = x + sway * t * t
            wide = 2 if k < n * 0.6 else 1
            for j in range(wide):
                s.put(s.px((xx + j, y + k)), MOSS[tone - (1 if j == 0 or k > n - 3 else 0)])

    # -- lantern ------------------------------------------------------------------------------
    def lantern(self, x, y, level, door=False, broken=False):
        """Round glazed window with a cross frame. level 0 (out) .. 4 (blinding)."""
        s = self.s
        x, y = round(x), round(y)
        outer, glass = s.ell(x, y, 9.1, 9.1), s.ell(x, y, 6.6, 6.6)
        s.put(R.dilate(outer) & ~outer, STONE[0])
        rim = outer & ~glass
        X, Y = R.grid(s.w, s.h)
        s.put(rim, IRON[2])
        s.put(rim & (Y - y + (x - X) * 0.4 < -4.5), IRON[4])
        s.put(rim & (Y - y + (x - X) * 0.4 > 4.5), IRON[1])
        lip = R.dilate(glass) & ~glass & rim
        s.put(lip, IRON[1])
        if level:
            s.put(lip & (Y > y), IRON[4 if level > 1 else 3])
        for dx, dy in ((-8, -1), (7, -1), (-1, -8), (-1, 7)):            # rivet plates
            s.put(s.rect(x + dx, y + dy, x + dx + 1, y + dy + 1) & outer, IRON[4 if dy < 4 else 3])
        tones = {0: (0, 0, 1), 1: (3, 4, 5), 2: (3, 4, 5), 3: (4, 5, 5), 4: (5, 5, 5)}[level]
        s.put(glass, EMBER[tones[0]] if level else IRON[0])
        s.put(s.ell(x, y + 0.6, 5.3, 5.0) & glass, EMBER[tones[1]] if level else IRON[1])
        s.put(s.ell(x, y + 1.2, 3.4, 3.2) & glass, EMBER[tones[2]] if level else IRON[1])
        if level >= 3:
            s.put(s.ell(x, y + 0.6, 2.6 + level * 0.5, 2.4 + level * 0.5) & glass, K.hx("ffffff"))
        if not door:
            c = IRON[1] if level < 3 else IRON[2]
            s.put((s.rect(x - 1, y - 7, x, y + 7) | s.rect(x - 7, y - 1, x + 7, y)) & glass, c)
        else:                                                           # both shutters thrown open
            for sd, w in ((-1, 7), (1, 6)):
                q = lambda pts: [(x + sd * u - (sd < 0), y + v) for u, v in pts]
                d = s.poly(q([(9, -8), (9 + w, -11), (9 + w, 11), (9, 8)]))
                s.put(R.dilate(d) & ~d & ~outer, STONE[0])
                s.put(d, IRON[3])
                s.put(d & s.rect(0, 0, s.w, y - 1), IRON[4])
                s.put(d & s.poly(q([(9, -9), (10.6, -9), (10.6, 9), (9, 9)])), IRON[5])
                s.put(d & s.rect(0, y - 1, s.w, y), IRON[2])
        if broken:
            s.put((s.line((x + 2, y - 6), (x + 3, y - 3)) | s.line((x + 3, y - 3), (x + 6, y - 2))
                   | s.line((x - 5, y + 2), (x - 2, y + 6))) & glass, IRON[1])

    def finish(self):
        """Dark gaps that border the outside become the ink outline."""
        s = self.s
        a = np.pad(s.alpha, 1)
        edge = (a & ~(R.shift(a, 1, 0) & R.shift(a, -1, 0) & R.shift(a, 0, 1) & R.shift(a, 0, -1)))[1:-1, 1:-1]
        gap = np.zeros(edge.shape, bool)
        for c in (STONE[0], SLATE[0], IRON[0]):
            gap |= np.all(s.rgba[..., :3] == np.array(c[:3]), axis=-1)
        s.put(edge & gap, INK)
        return s


# --- the blocks -----------------------------------------------------------------------------------
# name: (outline in torso coordinates, ramp, base tone, bevel, light from the window). The torso
# origin is the hip.
TORSO = {
    "belly": ([(-14, -15), (13, -15), (10, -4), (-11, -4)], STONE, 3, 2.2, 0.8),
    "collar": ([(-11, -46), (12, -46), (10, -36), (-11, -36)], STONE, 3, 2.0, 0),
    "far_slab": ([(8, -44), (16, -42), (19, -30), (14, -16), (7, -17)], STONE, 3, 2.4, 0),
    "near_slab": ([(-19, -42), (-11, -44), (-11, -17), (-16, -16), (-20, -29)], STONE, 2, 2.4, 0),
}
PELVIS = [(-12, -3), (11, -3), (11, 2), (5, 7), (-5, 7), (-12, 3)]
UPPER, FORE = 11.0, 21.0
NEAR, FAR = 1.1, 1.02                       # arm scale
VISOR = {"idle": (EMBER[4], EMBER[5], EMBER[3]), "hot": (EMBER[3], K.hx("ffffff"), EMBER[2]),
         "dim": (EMBER[2], EMBER[2], EMBER[1]), "out": (INK, INK, STONE[1])}


def drum(r, at, deg, near, squash=1.0):
    """Forearm: elbow capital, fluted column drum, carved wrist band."""
    ramp, base, k = (STONE, 3, NEAR) if near else (SLATE, 2, FAR)

    def P(pts):
        return K.xform([(x * k, y * k) for x, y in pts], at, deg)

    q = squash
    a, b = P([(0, 0), (0, 16 * q)])
    r.shaft(a, b, 6.3 * k, 7.2 * k, ramp, base)
    r.block(P([(-7, -5), (6, -5), (8, -2), (7.5, 2), (-7.5, 2), (-8, -2)]), ramp, base, 2.0)
    r.block(P([(-8.5, 11.5 * q), (8.5, 11.5 * q), (8.5, 15.5 * q), (-8.5, 15.5 * q)]), ramp, base, 1.2)


def fist(r, at, deg, near):
    """One block, cut into three fingers; the origin is the wrist."""
    ramp, base, k = (STONE, 3, NEAR) if near else (SLATE, 2, FAR)

    def P(pts):
        return K.xform([(x * k, y * k) for x, y in pts], at, deg)

    m = r.block(P([(-8, -1), (7.5, -2), (9.5, 2), (9.2, 11), (7.4, 13), (-7.6, 13), (-9.5, 11), (-9.5, 2)]), ramp, base, 2.4,
                warm=0)
    for x in (-3.2, 3.2):                                               # three fingers
        r.cut(m, P([(x, 5.4), (x, 13)]), ramp, 0)
    r.cut(m, P([(-8.4, 5.2), (8.4, 5.0)]), ramp, base - 1, base + 1)


def arm(r, sh, up, fo, near, squash=1.0):
    """up / fo: bone angles, see `down`. squash shortens a forearm that points at the viewer."""
    ramp, base = (STONE, 2) if near else (SLATE, 2)
    d = down(up, UPPER)
    el = (sh[0] + d[0], sh[1] + d[1])
    d = down(fo, FORE * squash)
    r.block(K.xform([(-6, -4), (5, -4), (6, 12), (-5, 13)], sh, -up), ramp, base, 1.8, warm=0)
    drum(r, el, -fo, near, squash)
    fist(r, (el[0] + d[0], el[1] + d[1]), -fo, near)


def foot(r, x, y, deg, near):
    ramp, base = (STONE, 3) if near else (SLATE, 2)
    P = lambda pts: K.xform(pts, (x, y), deg)
    m = r.block(P([(-7, -14), (6, -14), (7.5, -7), (11, -4.5), (11.5, 0), (-9.5, 0), (-9, -7)]), ramp, base, 2.2, warm=0)
    r.cut(m, P([(-9, -6), (8, -6)]), ramp, 1, base + 1)


def leg(r, hip, x, near):
    ramp, base = (STONE, 2) if near else (SLATE, 2)
    kx, ky = hip[0] * 0.45 + x * 0.55, (hip[1] + r.floor) / 2 - 1
    d = math.degrees(math.atan2(hip[0] - kx, max(ky - hip[1], 1)))
    r.block(K.xform([(-7, -3), (6, -3), (7, 10), (-7, 10)], hip, d * 0.6), ramp, base, 2.0, warm=0)
    foot(r, x, r.floor, 0, near)


def head(r, at, deg, eye):
    H = lambda pts: K.xform(pts, at, deg)
    s = r.s
    # broken battlement: two whole merlons and a sheared one
    for pts in ([(-10.5, -13), (-5, -13), (-5, -6), (-10.5, -6)],
                [(-2.6, -6), (-2.6, -13), (0, -14), (3, -13), (3, -6)],
                [(5.4, -6), (5.4, -9.4), (8, -11), (11, -9), (11, -6)]):
        r.block(H(pts), STONE, 3, 1.4, warm=0)
    r.block(H([(-8, 1), (8, 1), (8.6, 5), (6, 8.4), (-4, 8.4), (-8, 6)]), STONE, 2, 2.0, warm=1.3)     # jaw
    m = r.block(H([(-10.5, -7.5), (11, -7.5), (12, -3), (10.6, 0.5), (-10, 0.5)]), STONE, 3, 2.4, warm=0)  # brow
    r.cut(m, H([(-4, -7), (-3, -4), (-5, 0)]), STONE, 1)
    slit = s.poly(H([(-1, 0.4), (10, 0.4), (9.4, 3.4), (0, 3.4)]))
    a, b, c = VISOR[eye]
    s.put(R.dilate(slit) & ~slit & s.alpha, STONE[0])
    s.put(slit, a)
    s.put(slit & ~R.shift(slit, 0, -1), c)
    s.put(slit & s.poly(H([(4, 0), (8.4, 0), (8.4, 2.4), (4, 2.4)])), b)
    if eye == "hot":                                                    # flame licking out of the slit
        s.put(s.poly(H([(8.5, 0.4), (14, -4), (11.6, 1), (10, 3.4)])), EMBER[3])
        s.put(s.poly(H([(8.4, 0.4), (11.6, -0.8), (10, 2.6)])), EMBER[5])


def near_shoulder(r, at, deg, sway=0.0, lower=True):
    q = lambda pts: K.xform(pts, at, deg, 0.86, 0.92)
    if lower:
        r.block(q([(-13, 0), (11, -1), (9, 9), (-9, 10), (-14, 6)]), STONE, 2, 2.0)
    m = r.block(q([(-11, -13), (-4, -18), (6, -18), (13, -12), (15, -2), (-15, -1), (-14, -8)]), STONE, 3, 3.0)
    r.cut(m, q([(5, -17), (6, -11), (4, -7), (5, -2)]), STONE, 1)
    r.moss(m, q([(-16, -5), (-12, -15), (-3, -20), (7, -19), (13, -12), (11, -11), (6, -14), (3, -11),
                 (0, -13), (-3, -12), (-6, -6), (-8, -9), (-11, -3), (-14, -2)]))
    if sway is not None:
        for (x, y), n, k in ((q([(-12, -4)])[0], 11, 1.0), (q([(-5, -7)])[0], 7, 0.7), (q([(3, -10)])[0], 5, 0.5)):
            r.strand(x, y, n, sway * k, 3)


def far_shoulder(r, at, deg, sway=0.0):
    q = lambda pts: K.xform(pts, at, deg, 0.9, 0.95)
    m = r.block(q([(-9, -9), (3, -11), (10, -6), (12, 1), (9, 8), (-6, 8), (-10, 2)]), SLATE, 3, 2.4)
    r.cut(m, q([(-9, 2), (1, 1), (11, 2)]), SLATE, 1, 4)
    p = q([(0, -11), (4, -13), (10, -8), (13, -1), (10, -1), (8, -5), (6, -3), (4, -7)])
    r.moss(m, p, light=False)
    if sway is not None:
        x, y = q([(9, -2)])[0]
        r.strand(x, y, 6, sway * 0.6, 2)


def leak(r, *lines):
    """Cracks with the lantern's light behind them: wide where they start, a hair at the end."""
    s = r.s
    for pts in lines:
        n = len(pts) - 1
        for i in range(n):
            w = 2.6 - 1.4 * i / n
            (ax, ay), (bx, by) = pts[i], pts[i + 1]
            m = R.tapered(s.w, s.h, (ax, ay), (bx, by), w, w - 1.4 / n) & s.alpha
            s.put(m, STONE[0])
    for pts in lines:
        n = len(pts) - 1
        for i in range(n):
            w = 1.4 - 0.7 * i / n
            m = (R.tapered(s.w, s.h, pts[i], pts[i + 1], w, w - 0.6 / n) | s.line(pts[i], pts[i + 1])) & s.alpha
            s.put(m, EMBER[4])
            if i == 0:
                s.put(R.tapered(s.w, s.h, pts[0], pts[1], 0.8, 0.5) & s.alpha, EMBER[5])


def rays(r, at, wedges, tones=(3, 4)):
    """Hard-edged light bursting out: wedges of (angle, start, length, half width)."""
    s = r.s
    for deg, a, n, w in wedges:
        c, sn = cos_sin(deg)
        P = lambda u, v: (at[0] + u * c - v * sn, at[1] + u * sn + v * c)
        s.put(s.poly([P(a, -w), P(a + n, 0), P(a, w)]), EMBER[tones[0]])
        s.put(s.poly([P(a, -w * 0.5), P(a + n * 0.6, 0), P(a, w * 0.5)]), EMBER[tones[1]])


def chunk(r, x, y, z, deg, base=3):
    """Loose rubble: a small dressed block."""
    r.block(K.xform([(-1, -0.8), (0.5, -1), (1, -0.2), (0.8, 0.9), (-0.8, 1)], (x, y), deg, z, z), STONE, base,
            1.3, crest=z > 2.5)


def colossus(hip=(48, 71), lean=0.0, near=(-12, 6), far=(14, 2), sh_near=(0, 0), sh_far=(0, 0),
             nod=(0, 0, 0), eye="idle", lamp=1, power=1.0, door=False, sway=0.0, feet=(35, 62), crack=0,
             squash=1.0, swell=0.0, before=None, after=None, raised=False):
    c, sn = cos_sin(lean)
    ox, oy = hip

    def T(x, y):
        return ox + x * c - y * sn, oy + x * sn + y * c

    core = T(-2, -25)
    r = Rig(core, power)
    s = r.s
    if before:
        before(r, core)
    fs, ns = T(17, -36), T(-19, -36)
    fs = (fs[0] + sh_far[0], fs[1] + sh_far[1])
    ns = (ns[0] + sh_near[0], ns[1] + sh_near[1])
    arm(r, fs, far[0], far[1], False, squash)
    leg(r, (ox + 9, oy + 3), feet[1], False)
    leg(r, (ox - 9, oy + 3), feet[0], True)
    r.block(K.xform(PELVIS, hip, lean * 0.4), STONE, 2, 2.0, warm=0)
    # torso: a dark core, then the dressed blocks round the window
    s.put(s.poly([T(*p) for p in ((-17, -43), (15, -43), (17, -28), (12, -11), (-13, -11), (-18, -28))]), STONE[0])
    for name, (pts, ramp, base, bevel, warm) in TORSO.items():
        if swell and name != "belly":
            pts = [(x + math.copysign(swell, x) * (abs(x) > 13), y - swell * (y < -40)) for x, y in pts]
        r.block([T(*p) for p in pts], ramp, base, bevel, warm=warm or None)
    if crack:
        leak(r, [T(6, -31), T(12, -35), T(14, -41), T(17, -43)], [T(-8, -18), T(-11, -13), T(-7, -9), T(-8, -4)])
    if crack > 1:
        leak(r, [T(5, -18), T(9, -13), T(6, -8), T(9, -2), T(6, 4)], [T(-10, -28), T(-16, -31), T(-20, -29)])
    r.lantern(core[0], core[1], lamp, door, broken=crack > 1)
    far_shoulder(r, fs, lean * 0.6, sway)
    h = T(5, -46)
    head(r, (round(h[0] + nod[0]), round(h[1] + nod[1])), nod[2], eye)
    if raised:
        near_shoulder(r, ns, lean * 0.6, sway)
    arm(r, ns, near[0], near[1], True, squash)
    if not raised:
        near_shoulder(r, ns, lean * 0.6, sway)
    if crack:
        q = lambda pts: K.xform(pts, ns, lean * 0.6)
        leak(r, q([(9, 0), (6, -5), (8, -10), (5, -14)]))
    if after:
        after(r, core)
    return r.finish()


# --- animations -----------------------------------------------------------------------------------
def idle():
    """Breathing: shoulders and lantern swell on frame 2, the fists follow a frame later."""
    return [colossus(),
            colossus(hip=(48, 71), sh_near=(0, -1), sh_far=(0, -1), nod=(0, -1, 0), swell=0.5, power=1.15, sway=-1,
                     near=(-12, 6), far=(14, 2)),
            colossus(hip=(48, 71), sh_near=(-1, -2), sh_far=(1, -2), nod=(0, -1, 0), swell=1, lamp=2, power=1.4,
                     near=(-14, 7), far=(17, 1), sway=0),
            colossus(hip=(48, 71), sh_near=(0, 0), sh_far=(0, 0), nod=(0, 0, 0), swell=0.5, power=1.15,
                     near=(-14, 8), far=(17, 0), sway=2)]


def slam():
    def boom(r, core):
        for a in ((7, 72, 4.2, 20), (9, 54, 3.0, 50), (90, 49, 3.2, 60),
                  (83, 32, 2.8, 15), (38, 22, 2.8, 0)):
            chunk(r, *a)

    def settle(r, core):
        for a in ((6, 88, 3.8, 40), (90, 88, 3.8, 60)):
            chunk(r, *a)

    return [colossus(hip=(47, 75), lean=-3, near=(-50, 60), far=(40, -30), sh_near=(0, -2), sh_far=(0, -2),
                     nod=(0, 2, 0), eye="idle", lamp=1, sway=-1, squash=0.8),
            # held through the whole wind-up: a crouch, both fists one hammer above the head
            colossus(hip=(47, 80), lean=-4, near=(-162, 134), far=(160, -136), sh_near=(1, -5), sh_far=(0, -5),
                     nod=(-1, 4, -6), eye="hot", lamp=3, power=1.6, sway=2, squash=0.68, raised=True, feet=(32, 66)),
            colossus(hip=(48, 68), lean=5, near=(-58, -24), far=(50, 14), nod=(2, 0, 6), eye="hot", lamp=2, power=1.4,
                     sh_near=(2, -2), sway=-6, squash=0.72),
            colossus(hip=(50, 84), lean=10, near=(-20, 4), far=(30, -4), sh_near=(-6, 5), sh_far=(1, -1),
                     nod=(3, 7, 8), eye="hot", lamp=4, power=2, sway=-3, squash=0.88, after=boom),
            colossus(hip=(50, 82), lean=8, near=(-14, 2), far=(24, -2), sh_near=(-7, 5), sh_far=(1, -1),
                     nod=(2, 5, 6), eye="hot", lamp=2, power=1.4, sway=3, squash=0.95, after=settle),
            colossus(hip=(49, 75), lean=3, near=(-16, 4), far=(20, 6), sh_near=(-2, 1), nod=(1, 2, 2), sway=1)]


def volley():
    def flare(k):                                                       # mostly forwards, where the orb goes
        return lambda r, core: rays(r, core, [(-4, 6, 24 * k, 4.6), (-48, 6, 10 * k, 2.8), (44, 6, 11 * k, 2.8)])

    wide = dict(eye="hot", door=True, feet=(32, 66))
    return [colossus(hip=(48, 74), lean=3, near=(-30, 50), far=(30, -40), nod=(0, 2, 4), eye="hot", lamp=1, squash=0.8,
                     sway=1),
            # held through the wind-up: arms thrown wide, both shutters open, no orb yet
            colossus(hip=(48, 73), lean=-5, near=(-84, -5), far=(84, 12), sh_near=(1, -2), sh_far=(1, -1), nod=(0, -1, -8),
                     lamp=3, power=1.7, sway=3, squash=0.76, **wide),
            colossus(hip=(47, 74), lean=-9, near=(-80, -3), far=(88, 16), sh_near=(3, -2), sh_far=(0, -1), nod=(0, 0, -8),
                     lamp=4, power=2, sway=4, squash=0.76, after=flare(1), **wide),
            colossus(hip=(48, 73), lean=-7, near=(-82, -3), far=(86, 14), sh_near=(2, -2), sh_far=(0, -1), nod=(0, 0, -6),
                     lamp=4, power=2, sway=1, squash=0.76, after=flare(0.75), **wide),
            colossus(hip=(48, 73), lean=-5, near=(-82, -4), far=(84, 12), sh_near=(1, -1), sh_far=(1, 0), nod=(0, 0, -5),
                     lamp=3, power=1.7, sway=-1, squash=0.78, **wide),
            # the game holds this frame while the later orbs leave, so the window stays open and bright
            colossus(hip=(48, 72), lean=-4, near=(-76, -2), far=(76, 8), sh_near=(0, 0), nod=(0, 0, -3),
                     lamp=3, power=1.7, squash=0.82, **wide)]


def hurt():
    return [colossus(hip=(47, 73), lean=-10, near=(-34, 24), far=(50, 30), nod=(-2, 1, -12), eye="dim", lamp=3,
                     power=1.7, crack=1, sway=4, squash=0.9),
            colossus(hip=(47, 76), lean=5, near=(-4, 4), far=(8, 2), sh_near=(0, 1), nod=(2, 5, 9), eye="dim", lamp=2,
                     power=1.4, crack=1, sway=-1)]


def pieces(light, power, items, under=None, over=None, lamp=2, rig=None, own=None):
    """The same blocks lying loose. items: (name, x, y, deg) of each block's middle, back first. rig: another
    canvas; own: {name: fn(rig, x, y, deg)} for blocks that look different there."""
    r = rig or Rig(light, power)
    if under:
        under(r)

    def org(x, y, deg, px, py):
        return K.xform([(-px, -py)], (x, y), deg)[0]

    for name, x, y, deg in items:
        near = name.startswith("near")
        if own and name in own:
            own[name](r, x, y, deg)
        elif name in TORSO or name == "pelvis":
            pts, ramp, base, bevel, _ = TORSO.get(name) or (PELVIS, STONE, 2, 2.0, 0)
            mx = (min(p[0] for p in pts) + max(p[0] for p in pts)) / 2
            my = (min(p[1] for p in pts) + max(p[1] for p in pts)) / 2
            r.block(K.xform(pts, (x, y), deg, pivot=(mx, my)), ramp, base, bevel)
        elif name.endswith("drum"):
            drum(r, org(x, y, deg, 0, 7 * NEAR), deg, near)
        elif name.endswith("fist"):
            fist(r, org(x, y, deg, 0, 6 * NEAR), deg, near)
        elif name.endswith("foot"):
            foot(r, *org(x, y, deg, 0, -7), deg, near)
        elif name == "near_cap":
            near_shoulder(r, org(x, y, deg, 0, -9), deg, None, lower=False)
        elif name == "far_cap":
            far_shoulder(r, org(x, y, deg, 0, -1), deg, None)
        elif name == "head":
            head(r, (x, y), deg, "out")
        elif name == "lantern":
            r.lantern(x, y, lamp, broken=True)
    if over:
        over(r)
    return r.finish()


def death():
    def beams(r, core):
        rays(r, core, [(-28, 8, 34, 3.2), (24, 8, 30, 2.6), (152, 8, 26, 2.6), (-118, 8, 30, 3.0), (78, 8, 26, 2.6)])

    def burst(r):
        s = r.s
        s.put(s.poly([(24, 48), (44, 40), (66, 46), (72, 62), (58, 80), (36, 80), (24, 66)]), EMBER[3])
        s.put(s.poly([(30, 52), (46, 45), (62, 52), (62, 66), (50, 76), (38, 74), (30, 64)]), EMBER[5])

    def flying(r):
        for a in ((8, 60, 2.6, 20), (88, 52, 2.8, 50), (36, 40, 2.4, 10), (64, 38, 2.2, 60)):
            chunk(r, *a)

    def ember(r):
        s = r.s
        s.put(s.px((47, 60), (48, 60), (47, 59), (52, 54), (52, 53)), EMBER[4])

    def last(r):                                                        # one coal left in the dead lantern
        s = r.s
        s.put(s.poly([(43, 86), (45, 82), (48, 81), (51, 84), (52, 86)]), EMBER[2])
        s.put(s.poly([(45, 86), (47, 83), (50, 86)]), EMBER[4])

    f2 = pieces((47, 62), 2, [
        ("far_drum", 80, 66, -14), ("far_fist", 83, 84, -8), ("far_foot", 64, 88, 0), ("near_foot", 32, 88, 0),
        ("pelvis", 49, 85, 8), ("belly", 53, 77, -14), ("near_slab", 29, 52, -12), ("far_slab", 66, 50, 14), ("collar", 49, 45, 7), ("lantern", 46, 61, 0), ("far_cap", 77, 48, 22), ("head", 57, 36, 16), ("near_drum", 15, 66, 14),
        ("near_fist", 14, 84, 10), ("near_cap", 19, 46, -16)], under=burst, lamp=3)
    f3 = pieces((46, 74), 1.6, [
        ("far_drum", 82, 78, -52), ("far_foot", 68, 87, 12), ("near_foot", 28, 87, -8), ("pelvis", 48, 89, 0),
        ("collar", 38, 58, -38), ("far_slab", 62, 62, 40), ("belly", 58, 80, -24),
        ("lantern", 46, 74, 0), ("far_cap", 80, 60, 50), ("near_drum", 17, 77, 50), ("near_fist", 17, 83, 72),
        ("head", 62, 50, 52), ("near_cap", 20, 62, -34)], over=flying, lamp=2)
    f4 = pieces((48, 80), 1.3, [
        ("far_drum", 64, 78, -70), ("near_foot", 25, 85, -90), ("collar", 40, 71, -16), ("far_foot", 79, 84, 90),
        ("near_cap", 25, 74, -14), ("far_cap", 68, 81, 16), ("near_fist", 15, 83, 86), 
        ("lantern", 47, 80, 0), ("pelvis", 34, 88, 5), ("belly", 51, 91, -2), ("head", 79, 82, 10)],
        over=ember, lamp=1)
    f5 = pieces((48, 82), 0.8, [
        ("far_drum", 64, 80, -74), ("near_foot", 25, 85, -90), ("collar", 40, 74, -9), ("far_foot", 79, 84, 90),
        ("near_cap", 25, 77, -9), ("far_cap", 68, 84, 20), ("near_fist", 15, 83, 90), 
        ("lantern", 47, 82, 0), ("pelvis", 34, 89, 3), ("belly", 51, 91, 0), ("head", 79, 84, 14)], over=last, lamp=0)
    return [colossus(hip=(46, 73), lean=-9, near=(-34, 14), far=(44, 20), nod=(-1, 1, -12), eye="hot", lamp=4, power=2,
                     crack=2, sway=3, squash=0.9, after=beams),
            colossus(hip=(48, 85), lean=7, near=(-16, 2), far=(26, 0), sh_near=(-5, 3), nod=(2, 7, 14), eye="dim",
                     lamp=3, power=1.7, crack=2, sway=-3, squash=0.84, feet=(30, 66)),
            f2, f3, f4, f5]


def frames():
    return [idle(), slam(), volley(), hurt(), death()]


# --- effects ----------------------------------------------------------------------------------------
def orb():
    """Lantern fire, 16x16: a ball with three curling tongues turning inside a soft halo."""
    fly, burst = [], []
    for f in range(4):
        s = K.Spr(16)
        s.put(s.ell(8, 8, 6.9, 6.9), (252, 198, 88, 60))
        s.put(s.ell(8, 8, 5.7, 5.7), (242, 138, 52, 110))
        body = s.ell(8, 8, 4.5, 4.5)
        for k in range(3):
            body |= s.blob(K.xform([(-3, -2), (-2.6, -5), (0.4, -6.4), (3.6, -5.8), (2.4, -4.4), (2.4, -2)], (8, 8),
                                   f * 30 + k * 120))
        s.put(body, EMBER[3])
        s.put(body & ~s.ell(8, 8, 5.2, 5.2), EMBER[2])
        s.put(s.ell(8.2, 7.6, 3.1, 3.0), EMBER[4])
        s.put(s.ell(8.4, 7.4, 1.9, 1.9), K.hx("ffffff"))
        fly.append(s)
    for f in range(4):
        s = K.Spr(16)
        if f == 0:
            s.put(s.ell(8, 8, 5.6, 5.6), EMBER[4])
            s.put(s.ell(8, 8, 4.2, 4.2), K.hx("ffffff"))
        if f == 1:
            s.put(s.ell(8, 8, 6.8, 6.8), EMBER[3])
            s.put(s.ell(8, 8, 5.7, 5.7), EMBER[5])
            s.rgba[s.ell(8, 8, 2.6, 2.6)] = 0
        for k in range(6):                                              # flying shards of the ring
            d = k * 60 + 15
            a, n, w = ((0, 0, 0), (5, 2.9, 1.6), (4.2, 3.2, 1.6), (5.4, 2.0, 1.1))[f]
            if f > 1:
                P = lambda u, v: K.xform([(u, v)], (8, 8), d)[0]
                s.put(s.poly([P(a, -w), P(a + n, 0), P(a, w), P(a - 1, 0)]),
                      (EMBER[4], EMBER[4], EMBER[4] if k % 2 else EMBER[3], (242, 138, 52, 170))[f])
        burst.append(s)
    return [fly, burst]


def slam_fx():
    """Ground effects, 96x32, ground on the bottom row. The game stretches both when it draws them
    (nodes/enemy.rs, nodes/projectiles.rs), so the danger measures here:
    warning 96x22 px / (1.25, 1.1) = columns 10-86, 20 rows; wave 26x14 / (0.6, 0.85) = columns
    27-69, 16 rows. One wave per shot, running right (the game mirrors it), last frame held."""
    tele, wave = [], []
    for f in range(4):
        s = K.Spr(96, 32)
        up, a = (0, 1, 0, 2)[f], (190, 225, 205, 255)[f]
        tone = lambda c, k=1.0: (*c[:3], int(a * k))
        s.put(s.rect(10, 27, 86, 31), tone(EMBER[0]))
        for sd in (-1, 1):
            P = lambda pts: [(48.5 + sd * x, y) for x, y in pts]
            spikes = s.poly(P([(38.4, 32), (38.4, 13 - up), (35.4, 19 - up), (33, 27), (30, 23 - up), (27, 28), (22.5, 25 - up),
                               (19, 28.4), (13, 27.4), (8, 28.6), (-2, 28.2), (-2, 32)]))
            s.put(R.dilate(spikes) & s.rect(10, 0, 86, 31) & ~spikes, tone(EMBER[0]))
            s.put(spikes, tone(EMBER[3]))
            s.put(s.poly(P([(38.4, 32), (38.4, 18 - up), (36, 23 - up), (33, 30), (22, 29.4), (12, 32)])), tone(EMBER[4]))
            s.put(s.poly(P([(38.4, 32), (38.4, 24 - up), (35, 29), (28, 31), (28, 32)])), tone(EMBER[5]))
        s.put(s.rect(43, 28, 53, 31), tone(EMBER[3]))
        for x in (23, 64):                                              # it comes down here
            art = ("##.....##", "###...###", ".###.###.", "..#####..", "...###...")
            y = (9, 11, 13, 15)[f]
            m = R.empty(96, 32)
            for j, row in enumerate(art):
                for i, ch in enumerate(row):
                    if ch == "#":
                        m |= s.px((x + i, y + j))
            s.put(R.dilate(m) & ~m, tone(EMBER[0]))
            s.put(m, tone(EMBER[4]))
        tele.append(s)
    for f in range(4):
        s = K.Spr(96, 32)
        s.put(s.poly([(27, 32), (28, 27), (40, 25), (62, 24), (69, 29), (69.6, 32)]), EMBER[2])
        # a breaking crest of floor slabs, every one leaning the way it runs
        for n, (back, tip, front, foot) in enumerate((((27.6, 31), (39, 22), (38, 27), (41, 31)),
                                                      ((36, 31), (53, 18.4), (51, 25), (55, 31)),
                                                      ((48, 31), (68.6, 16), (65, 24), (69, 31)))):
            k = ((0.8, 0.9, 1), (1, 0.85, 0.95), (0.85, 1, 0.9), (0.95, 0.95, 1))[f][n]
            up = lambda q: (q[0], 32 - (32 - q[1]) * k)
            mid = (back[0] * 0.4 + tip[0] * 0.6, 32 - (32 - (back[1] * 0.4 + tip[1] * 0.6) + 2.4) * k)
            m = s.poly([back, mid, up(tip), up(front), foot])
            s.put(R.dilate(m) & ~m & s.rect(27, 0, 69, 31), STONE[0])
            s.put(m, STONE[2])
            s.put(m & s.poly([(mid[0] - 3, mid[1] - 3), (tip[0], up(tip)[1] - 3), up(front), foot, (foot[0] - 6, 32),
                              (mid[0], mid[1] + 5)]), STONE[3])
            s.put(m & s.poly([(back[0], back[1] - 3), (mid[0], mid[1] - 3), (tip[0] + 2, up(tip)[1] - 3), up(tip),
                              (mid[0], mid[1] + 3), (back[0] + 2, back[1])]), STONE[5])
        ground = s.rect(27, 30, 69, 31)                                 # the floor splits under it
        s.put(ground, EMBER[3])
        s.put(s.rect(27, 30, 69, 30), EMBER[2])
        s.put(s.rect(46 + 2 * (f % 2), 30, 65 + f, 31), EMBER[4])
        for x, y in (((44, 12), (66, 11)), ((40, 8), (68, 7)), ((36, 11), (52, 10)), ((34, 15), (50, 12)))[f]:
            m = s.rect(x, y, x + 3, y + 2)
            s.put(R.dilate(m) & ~m & ~s.alpha, STONE[0])
            s.put(m & ~s.rect(0, y + 2, 95, y + 2), STONE[4])
            s.put(m & s.rect(0, y + 2, 95, y + 2), STONE[2])
        wave.append(s)
    return [tele, wave]


def glow(sheet):
    """The lantern's own colours, whole: the general rule drops the pale heart behind the window's
    bars and the dying red of the visor."""
    m = np.zeros(sheet.shape[:2], bool)
    for c in (*EMBER[2:], K.hx("ffffff")):
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


ENEMIES = {"colossus": lambda: dict(zip(("idle", "slam", "volley", "hurt", "death"), frames()))}
ENEMY_GLOW = {"colossus": glow}
ENEMY_FX = {"colossus_orb": lambda: dict(zip(("fly", "burst"), orb())),
            "colossus_slam_fx": lambda: dict(zip(("telegraph", "shockwave"), slam_fx()))}
