"""The second boss, the Kilnwraith, and its two effect sheets: a burnt-out kiln that learnt to walk.

The body is a sleeve of fired plates over scorched cloth, bent along a spine. Everything on it (plates,
the split down the front, the torn hem) is drawn in sleeve coordinates: u runs across from the back
(-1) to the front (1), v along the spine from the shoulders (0) to the hem (1). A pose bends the spine
and the whole mantle follows. Mask, horns, arms and claws are hand-shaped polygons in bone coordinates;
crown and tail are tongues of fire that lag behind the body.

Screen layout (facing right, turned three quarters): the near arm hangs at the left of the cell, the
far arm at the right, dimmer and cooler. Pixel corner (48, 95) is the ground point.
"""
from __future__ import annotations

import contextlib
import math

import numpy as np

import artkit as K
from artkit import EMBER, INK
from redraw.cinder_kit import AIR, CLAY, CLOTH, IRON, SOOT

R = K.R
S = 96
WHITE = K.hx("ffffff")
# Planes that look into the furnace. Red stays under 220, so a lit plate never counts as an emitter.
WARM = K.ramp("3a1628", "6e2a33", "a3442f", "cf6a30", "da9445", "dbb668")


def far(ramp_, k=0.42):
    """The same material on the far side: darker, sunk into the slate air."""
    return [tuple(int(round(a + (b - a) * k)) for a, b in zip(c, d)) for c, d in zip(ramp_, AIR)]


FAR_IRON, FAR_SOOT, FAR_CLAY, FAR_CLOTH = far(IRON, 0.46), far(SOOT, 0.42), far(CLAY, 0.45), far(CLOTH, 0.4)
GAPS = tuple(r[0] for r in (IRON, SOOT, CLAY, CLOTH, FAR_IRON, FAR_SOOT, FAR_CLAY, FAR_CLOTH))


# The hurtbox is a slim column (x 30-65, y 31-94), so the figure is squeezed towards the ground point:
# poses are written on a roomier sheet and `at` puts them into the cell.
PART, HEAD = 0.8, 0.9


# A roomier cell for the afterlit one (redraw/afterlit_kilnwraith.py): how far the old one lies inside it.
DX = DY = 0
WHOLE = False


@contextlib.contextmanager
def roomy(size, dx, dy, **swap):
    """Draws into a `size` cell, the ground point moved by (dx, dy); `swap`: other ramps for the same parts."""
    g = globals()
    new = dict(S=size, DX=dx, DY=dy, WHOLE=True, **swap)
    old = {k: g[k] for k in new}
    g.update(new)
    try:
        yield
    finally:
        g.update(old)


def at(p):
    return 50 + (p[0] - 48) * 0.76 + DX, 95 - (95 - p[1]) * 0.94 + DY


def moved(*pts):
    """Places given in px of the old cell."""
    return [(x + DX, y + DY) for x, y in pts]


def down(deg, length):
    """Bone vector: 0 hangs down, 90 points forward (right), 180 up, negative angles go back."""
    a = math.radians(deg)
    return K.sin(a) * length, K.cos(a) * length


def taper(pts, radii, steps=6):
    """Outline of a curved horn, talon or tongue: a spline centre line with a radius at every point."""
    c = K.spline(pts, closed=False, steps=steps)
    n = len(c) - 1
    left, right = [], []
    for i, (x, y) in enumerate(c):
        ax, ay = c[max(i - 1, 0)]
        bx, by = c[min(i + 1, n)]
        d = math.hypot(bx - ax, by - ay) + 1e-9
        t = i / n * (len(radii) - 1)
        k = min(int(t), len(radii) - 2)
        r = radii[k] + (radii[k + 1] - radii[k]) * (t - k)
        nx, ny = (by - ay) / d * r, -(bx - ax) / d * r
        left.append((x + nx, y + ny))
        right.append((x - nx, y - ny))
    return left + right[::-1]


class Sleeve:
    """Maps (u, v) to the cell. `spine`: points from the shoulders to the hem; `width`: half widths at
    even steps of v; `sway`: how far cloth that hangs past v = 0.6 trails, in px; `flip` -1 when the
    hem is above the shoulders."""

    def __init__(self, spine, width, sway=(0, 0), flip=1):
        self.c = K.spline(spine, closed=False, steps=12)
        self.len = [0.0]
        for a, b in zip(self.c, self.c[1:]):
            self.len.append(self.len[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
        self.width, self.sway, self.flip = width, sway, flip

    def at(self, v):
        """(x, y, tangent x, tangent y) on the spine; past the ends it goes straight on."""
        c, ln = self.c, self.len
        d = v * ln[-1]
        i = 0
        while i < len(c) - 2 and ln[i + 1] < d:
            i += 1
        (ax, ay), (bx, by) = c[i], c[i + 1]
        seg = ln[i + 1] - ln[i] + 1e-9
        t = (d - ln[i]) / seg
        # smooth tangent, so plates don't kink
        j, k = max(i - 3, 0), min(i + 4, len(c) - 1)
        tx, ty = c[k][0] - c[j][0], c[k][1] - c[j][1]
        n = math.hypot(tx, ty) + 1e-9
        return ax + (bx - ax) * t, ay + (by - ay) * t, tx / n, ty / n

    def __call__(self, u, v):
        x, y, tx, ty = self.at(v)
        w = self.width
        u *= self.flip
        t = min(max(v, 0), 1) * (len(w) - 1)
        k = min(int(t), len(w) - 2)
        r = w[k] + (w[k + 1] - w[k]) * (t - k)
        q = max(v - 0.6, 0) ** 2 * 2.2
        return x + ty * u * r + self.sway[0] * q, y - tx * u * r + self.sway[1] * q

    def pts(self, uv):
        return [self(u, v) for u, v in uv]


class Rig:
    def __init__(self, core, heat=1.0):
        self.s = K.Spr(S)
        self.core, self.heat = core, heat
        self.fire = R.empty(S, S)                                       # what is flame, not body

    def plate(self, pts, ramp=SOOT, base=2, bevel=1.6, warm=0.0, smooth=False, ring=None, crest=True, lip=False,
              clip=None):
        """One shard: a flat face, edge planes lit from the sky, a dark gap round it. `warm`: how far
        (px) the furnace reaches the edges that face it. `lip`: the lower edge bulges out and
        catches light, for plates that hang over one another."""
        s = self.s
        if smooth:
            pts = K.spline(pts, steps=4)
        m = s.poly(pts)
        if clip is not None:
            m &= clip
        if not m.any():
            return m
        s.put(R.dilate(m) & ~m & (clip if clip is not None else True), ramp[0] if ring is None else ring)
        X, Y = R.grid(S, S)
        area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(pts, pts[1:] + pts[:1]))
        sgn = 1 if area > 0 else -1
        best = np.full(m.shape, 1e9)
        idx = np.full(m.shape, base)
        hot = np.zeros(m.shape, int)
        lx, ly = self.core
        warm = warm * self.heat
        for (ax, ay), (bx, by) in zip(pts, pts[1:] + pts[:1]):
            ll = math.hypot(bx - ax, by - ay)
            if ll < 0.3:
                continue
            nx, ny = (by - ay) / ll * sgn, -(bx - ax) / ll * sgn
            sky = -0.88 * ny + 0.34 * nx
            if sky > 0.5:
                w, tone = bevel, base + 1
            elif sky > -0.35:
                w, tone = 0, base
            else:
                w, tone = bevel, base - 1
                if lip:
                    w, tone = 1.1, base + 1
            t = np.clip(((X - ax) * (bx - ax) + (Y - ay) * (by - ay)) / (ll * ll), 0, 1)
            d = np.round(np.hypot(X - ax - t * (bx - ax), Y - ay - t * (by - ay)), 6)
            near = m & (d < best)
            best[near] = d[near]
            idx[near] = base
            hot[near] = 0
            idx[near & (d < w)] = tone
            if crest and sky > 0.7:
                idx[near & (d < 1.0)] = base + 2
            mx, my = lx - (ax + bx) / 2, ly - (ay + by) / 2
            dist = math.hypot(mx, my) + 1e-6
            facing = (mx * nx + my * ny) / dist
            if warm and dist < warm and facing > 0.35:
                g = 1 - dist / warm
                hot[near & (d < (2.4 if g > 0.45 else 1.7))] = 2
                hot[near & (d < 1.1)] = 3 if g < 0.4 else 4
        idx = K.merge_specks(np.clip(idx, 1, 5), m, 3)
        hot = K.merge_specks(hot, m, 3)
        for t in range(1, 6):
            s.put(m & (idx == t) & (hot == 0), ramp[t])
            s.put(m & (hot == t), WARM[t])
        self.fire &= ~R.dilate(m)
        return m

    def cut(self, mask, pts, col):
        self.s.put(self.s.line(*pts) & mask, col)

    # -- fire ---------------------------------------------------------------------------------
    def flames(self, tongues, tones=(1, 2, 3, 4), rim=EMBER[0]):
        """Tongues of one fire: [(points root to tip, root radius)]. All outer shapes merge first, then
        the hotter hearts, so it reads as one body of flame with several tips."""
        s = self.s
        shells = ((1.0, 1.0), (0.84, 0.92), (0.58, 0.74), (0.28, 0.46))
        tongues = [([at(p) for p in pts], r * 0.86) for pts, r in tongues]
        for tone, (kr, kl) in zip(tones, shells):
            m = R.empty(S, S)
            for pts, r in tongues:
                c = K.spline(pts, closed=False, steps=8)
                c = c[:max(int(len(c) * kl), 3)]
                r0 = 0.8 if pts[0][1] >= 93.1 + DY else 0.3                    # only the floor cuts a flame off flat
                a = taper([c[0], c[len(c) // 4], c[len(c) * 2 // 3], c[-1]], (r * kr * r0, r * kr, r * kr * 0.62, 0.2))
                m |= s.poly(a)
            if tone == tones[0]:
                s.put(R.dilate(m) & ~m & ~s.alpha, rim)
                self.fire |= R.dilate(m) & ~s.alpha | m
            s.put(m, EMBER[tone])

    def finish(self):
        """Outer edge: ink round the body, dark ember round the fire."""
        s = self.s
        a = s.alpha
        ring = R.dilate(a) & ~a
        a2 = np.pad(a, 1)
        edge = (a2 & ~(R.shift(a2, 1, 0) & R.shift(a2, -1, 0) & R.shift(a2, 0, 1) & R.shift(a2, 0, -1)))[1:-1, 1:-1]
        gap = R.empty(S, S)
        for c in GAPS:
            gap |= np.all(s.rgba[..., :3] == np.array(c[:3]), axis=-1)
        s.put(edge & gap, INK)
        body = a & ~self.fire & ~(edge & gap)
        s.put(ring & R.dilate(body), INK)
        return s


# --- mask and horns ---------------------------------------------------------------------------------
EYES = {"idle": (EMBER[3], EMBER[4]), "hot": (EMBER[4], WHITE), "dim": (EMBER[1], EMBER[2]), "out": (INK, INK)}


def horn(r, H, pts, radii, ramp, base, rings=(), hollow=None):
    """A bent chimney: a tapering clay pipe with bands and an open, chipped mouth."""
    r.plate(taper(H(pts), radii), ramp, base, 1.4)
    c = K.spline(H(pts), closed=False, steps=6)
    n = len(c) - 1
    for t in rings:
        i = min(int(t * n), n - 1)
        (ax, ay), (bx, by) = c[max(i - 1, 0)], c[i + 1]
        d = math.hypot(bx - ax, by - ay)
        k = t * (len(radii) - 1)
        j = min(int(k), len(radii) - 2)
        w = radii[j] + (radii[j + 1] - radii[j]) * (k - j) + 0.9
        ux, uy = (bx - ax) / d, (by - ay) / d
        x, y = c[i]
        q = [(x + uy * w - ux, y - ux * w - uy), (x + uy * w + ux, y - ux * w + uy),
             (x - uy * w + ux, y + ux * w + uy), (x - uy * w - ux, y + ux * w - uy)]
        r.plate(q, ramp, min(base + 1, 3), 0.8)
    if hollow is not None:
        (ax, ay), (bx, by) = c[-3], c[-1]
        d = math.hypot(bx - ax, by - ay)
        w = radii[-1]
        ux, uy = (bx - ax) / d, (by - ay) / d
        r.s.put(r.s.line((bx + uy * (w - 0.8), by - ux * (w - 0.8)), (bx - uy * (w - 0.8), by + ux * (w - 0.8))), hollow)


def mask(r, org, deg, eye="idle", mouth=2, cracked=False):
    H = lambda pts: K.xform(pts, org, deg, HEAD, HEAD)
    s = r.s
    hollow = {"out": INK, "dim": INK}.get(eye, EMBER[3])
    # far horn: short, broken off
    if WHOLE:
        horn(r, H, [(6, -10), (14, -14), (19, -22), (16, -33)], (3.2, 2.8, 2.3, 1.9), far(SOOT, 0.25), 3, (0.3, 0.7), hollow)
    else:
        horn(r, H, [(6, -10), (12, -14), (15, -20), (13, -27)], (2.9, 2.5, 2.1, 1.9), far(SOOT, 0.25), 3, (0.6,), hollow)
    # the face: a kiln front, long and narrowing to the stoking mouth
    face = r.plate(H([(-6, -14), (3, -15), (9, -11), (11, -4), (10, 4), (8, 12), (5, 15), (-3, 15), (-7, 8), (-10, -1), (-10, -9)]),
                   CLAY, 3, 1.6)
    s.put(face & s.poly(H([(-12, -8), (-6, -4), (-3, 5), (-2, 17), (-12, 17)])), CLAY[2])   # near cheek turns away
    s.put(face & s.line(*H([(-6, 0), (-3.4, 6), (-2.6, 14)])), CLAY[4])
    a, b = EYES[eye]
    for q, spot in (([(-7, -4.4), (1.6, 0.2), (1.2, 2.4), (-2, 1.8), (-5.6, -0.8)], [(-3.4, -1.6), (1.6, 0.6), (1, 2), (-2, 0.8)]),
                    ([(5, 0.2), (10.8, -4), (10, -1), (8, 1.4), (5.2, 2.4)], [(5, 0.6), (8.8, -1.8), (8, 0.4), (5, 2)])):
        m = s.poly(H(q))
        s.put(R.dilate(m) & face, CLAY[0])
        s.put(m, a)
        s.put(s.poly(H(spot)) & m, b)
    # brow: a visor plate, driven down to a point between the eyes
    r.plate(H([(-11, -9), (-6, -14.6), (3, -15.6), (10, -11), (11.6, -5.4), (4.6, -0.4), (3, 3), (1.6, -0.4), (-8.4, -5.4)]), CLAY, 3, 1.8)
    # the dome above it is black with soot
    r.plate(H([(-11, -8.4), (-6, -14.6), (3, -15.8), (10, -11), (11.4, -7), (6, -8.6), (3, -7), (-3, -9.4)]), SOOT, 3, 1.6)
    # stoking mouth: three slots in an iron plate, narrower towards the sill
    m = r.plate(H([(-3, 5.4), (8.6, 5.4), (7.4, 15.4), (5, 17), (0, 17), (-1.8, 15.4)]), IRON, 2, 1.2)
    for y, x0, x1 in ((7, -1.4, 7.4), (10, -0.8, 7), (13, 0, 6.4)):
        k = s.poly(H([(x0, y), (x1, y), (x1 - 0.2, y + 2), (x0 + 0.2, y + 2)])) & m
        s.put(R.dilate(k) & m, IRON[0])
        s.put(k, EMBER[min(mouth + 1, 5)] if mouth else INK)
    if cracked:
        s.put(s.line(*H([(-1, -15), (0, -10), (-4, -6), (-2, 1), (-5, 5), (-4, 11)])) & R.dilate(face), INK)
    # near horn: long, swept back and up
    horn(r, H, [(-6, -10), (-13, -14), (-18, -22), (-14, -32)], (3.6, 3.1, 2.4, 2.0), SOOT, 3, (0.3, 0.7), hollow)


# --- arms ---------------------------------------------------------------------------------------------
def claw(r, org, deg, near, spread=0.5):
    """A smith's tongs grown into a hand: three talons against a thumb. spread 0 closed .. 1 open."""
    ramp, base = (IRON, 3) if near else (FAR_IRON, 3)
    k = 1.0 if near else 0.94
    P = lambda pts: K.xform([(x * k * PART, y * k * PART) for x, y in pts], org, deg)
    q = spread * 5
    r.plate(taper(P([(-3, 2), (-5 - q, 6), (-5.4 - q, 12), (-3.6 - q, 18)]), (2.3, 2.0, 1.5, 0.3)), ramp, base - 1, 1.2)
    r.plate(taper(P([(3.4, 2), (5.4 + q, 7), (6 + q, 14), (4.4 + q, 22)]), (2.5, 2.2, 1.6, 0.3)), ramp, base - 1, 1.2)
    r.plate(taper(P([(0, 2), (1.6 + q * 0.3, 8), (1.8 + q * 0.3, 15), (-0.6, 22)]), (2.7, 2.4, 1.8, 0.3)), ramp, base, 1.3)
    r.plate(P([(-4.6, -2), (4.6, -2), (5.6, 2), (3.4, 5), (-3.4, 5), (-5.4, 2)]), ramp, base, 1.4)


def open_claw(r, org, deg):
    """The far hand turned to the viewer: three prongs spread wide beside the fire."""
    P = lambda pts: K.xform(pts, org, deg)
    for pts in ([(0, 1), (1.2, 7), (0, 15)], [(-3, 0), (-9, 2), (-13, 7), (-12, 15)], [(3, 0), (9, 2), (13, 7), (12, 15)]):
        r.plate(taper(P(pts), (2.5, 2.5, 2.1, 0.3)), far(IRON, 0.25), 3, 1.2)
    r.plate(P([(-4.4, -3), (4.4, -3), (5, 1), (2.6, 4), (-2.6, 4), (-5, 1)]), FAR_IRON, 3, 1.4)


UPPER, FORE = 15.0 * PART, 21.0 * PART


def arm(r, sh, up, fo, near, wrist=0.0, spread=0.5, squash=1.0):
    """up / fo / wrist: bone angles, see `down`; the wrist adds to the forearm."""
    cloth = CLOTH if near else FAR_CLOTH
    d = down(up, UPPER)
    el = (sh[0] + d[0], sh[1] + d[1])
    d = down(fo, FORE * squash)
    wr = (el[0] + d[0], el[1] + d[1])
    q = squash
    r.plate(K.xform([(-5, -4), (5, -4), (5.6, 8), (4, 17), (-4, 17), (-6, 8)], sh, -up, PART, PART), cloth, 2, 1.6, smooth=True)
    if spread is None:
        open_claw(r, wr, -fo - wrist)
    else:
        claw(r, wr, -fo - wrist, near, spread)
    gauntlet(r, el, -fo, near, q)


def gauntlet(r, org, deg, near, q=1.0):
    iron, soot = (IRON, SOOT) if near else (FAR_IRON, FAR_SOOT)
    P = lambda pts: K.xform([(x, y * q) for x, y in pts], org, deg, PART, PART)
    r.plate(P([(-4.6, 6), (4.8, 6), (4.4, 21), (-4.2, 21)]), soot, 2, 1.4, warm=26)
    r.plate(P([(-5.8, 14), (6, 14), (5.4, 20), (-5.2, 20)]), iron, 3, 1.3, warm=26)
    # elbow guard: a flared shard that runs to a spur behind the joint
    r.plate(P([(-4, -9), (3.4, -4), (7, 2), (6.4, 12), (1, 15), (-6, 12), (-7.4, 3)]), soot, 3, 1.8, warm=26)


def dome(r, org, deg):
    """Near shoulder: shards of the kiln's brick dome, one over the other."""
    q = lambda pts: K.xform(pts, org, deg, PART, PART)
    r.plate(q([(-8, 1), (9, 0), (9, 6), (4, 7), (2, 12), (-4, 10), (-8, 11)]), SOOT, 2, 1.8, warm=27, lip=True)
    r.plate(q([(-11, -3), (-9, -8), (0, -10), (9, -8), (12, -2), (9, 5), (4, 4), (2, 7), (-6, 5), (-10, 6)]), SOOT, 3, 1.8, lip=True)
    m = r.plate(q([(-9, -6), (-7, -13), (-2, -13), (-1, -16), (6, -16), (12, -10), (12, -5), (6, -4), (4, -1), (-3, -4), (-8, -3)]),
                CLAY, 2, 2.0, lip=True)
    for a, b in (((-9, -9), (12, -10)), ((-2, -9), (-2, -4)), ((5, -15), (5, -10)), ((8, -10), (8, -5))):    # brick joints
        r.cut(m, q([a, b]), CLAY[1])


# --- the mantle ----------------------------------------------------------------------------------------
def tongue(u0, u1, v0, tip, lean=0.0):
    """One torn strip of the hem: broad at v0, a ragged point at `tip`."""
    m = (u0 + u1) / 2 + lean
    w = (u1 - u0) / 2
    return [(u0, v0), (u1, v0), (u1 + lean * 0.4, (v0 + tip) / 2), (m + w * 0.25, tip - 0.05), (m - w * 0.1, tip),
            (m - w * 0.35, tip - 0.1), (u0 + lean * 0.4 - w * 0.1, (v0 + tip) / 2 + 0.04)]


def wraith(spine=((46, 34), (45, 56), (47, 77)), width=(16, 19, 18, 17, 19), sway=(0, 0), split=0.5, heat=1.0, level=3,
           near=(-28, 36, -10), far_=(26, 34, -20), claws=(0.45, 0.5), squash=(1, 1), sh_near=(0, 0), sh_far=(0, 0),
           nod=(0, 0, 0), eye="idle", mouth=2, crown=(), tail=(), front=(), cracked=False, before=None, after=None,
           arm_back=False, flip=1, cowl=None, cap=None, far_front=False, hot_tail=False):
    M = Sleeve([at(p) for p in spine], [w * 0.74 for w in width], (sway[0] * 0.8, sway[1] * 0.9), flip)
    core = M(0.28, 0.62)
    r = Rig(core, heat)
    s = r.s
    if before:
        before(r)
    neck = M(0.15, -0.02)
    head = (neck[0] + 6.5 + nod[0] * 0.8, neck[1] + 10 + nod[1] * 0.9)
    _, _, tx, ty = M.at(0.1)
    tilt = math.degrees(math.atan2(-tx, ty)) if flip > 0 else 0.0
    cowl = tilt * 0.6 + nod[2] * 0.2 if cowl is None else cowl
    cap = tilt * 0.7 if cap is None else cap
    ns, fs = M(-0.82, 0.2), M(0.86, 0.2)
    ns = (ns[0] + sh_near[0], ns[1] + sh_near[1])
    fs = (fs[0] + sh_far[0], fs[1] + sh_far[1])
    near, far_ = (a(sh) if callable(a) else a for a, sh in ((near, ns), (far_, fs)))
    if crown:
        r.flames(crown, (2, 3, 4, 5) if level else (1, 2, 3, 4))
    if tail:
        r.flames(tail, (2, 3, 4, 5) if hot_tail else (1, 2, 3, 4))
    arm(r, fs, *far_[:2], False, far_[2], claws[1], squash[1])
    if arm_back:
        arm(r, ns, *near[:2], True, near[2], claws[0], squash[0])
    # back of the mantle, seen under the torn hem
    for t in (tongue(-0.55, 0.0, 0.8, 1.16, -0.1), tongue(0.35, 0.95, 0.8, 1.2, 0.05)):
        r.plate(M.pts(t), far(CLOTH, 0.45), 1, 1, smooth=True)
    # the furnace: a hot hollow behind three ribs of grate
    a, b = 0.2 - split * 0.42, 0.34 + split * 0.62
    hole = s.poly(K.spline(M.pts([(0.1, 0.2), (0.5, 0.2), (b + 0.1, 0.45), (b + 0.12, 0.75), (b, 1.02), (a, 1.02), (a - 0.12, 0.7),
                                  (a - 0.08, 0.42)])))
    s.put(hole, EMBER[0])
    r.fire &= ~hole
    if level:
        mid = (a + b) / 2
        for k, tone in ((1.0, level - 2), (0.8, level - 1), (0.56, level), (0.3, level + 1)):
            q = [(mid + (u - mid) * k, 0.64 + (v - 0.64) * k) for u, v in
                 ((mid, 0.24), (b, 0.44), (b + 0.05, 0.7), (mid, 1.04), (a - 0.05, 0.72), (a, 0.44))]
            if 0 < tone:
                s.put(s.poly(K.spline(M.pts(q))) & hole, WHITE if tone > 5 else EMBER[tone])
    for v in (0.47, 0.66, 0.85):
        ln = K.spline(M.pts([(a - 0.12, v - 0.04), ((a + b) / 2, v + 0.05), (b + 0.12, v - 0.05)]), closed=False)
        for (p, q) in zip(ln, ln[1:]):
            s.put(s.line(p, q) & hole, SOOT[1])
            s.put(s.line((p[0], p[1] + 1), (q[0], q[1] + 1)) & hole, EMBER[1])
    W = 34
    # far flap
    e = b
    r.plate(M.pts([(e, 0.2), (1.0, 0.2), (1.02, 0.6), (1.0, 0.95), (1.05, 1.1), (0.86, 1.24), (0.74, 1.05), (e + 0.06, 0.95),
                   (e + 0.1, 0.6)]), FAR_CLOTH, 2, 1.4, warm=W)
    r.plate(M.pts([(e + 0.08, 0.6), (1.04, 0.56), (1.06, 0.84), (0.84, 0.98), (e + 0.06, 0.9)]), FAR_SOOT, 3, 1.4, warm=W, lip=True)
    r.plate(M.pts([(e + 0.04, 0.26), (1.06, 0.22), (1.1, 0.5), (0.86, 0.68), (e + 0.1, 0.6)]), FAR_SOOT, 3, 1.4, warm=W, lip=True)
    # near flap: cloth strips, then three courses of plates, the upper ones over the lower ones
    r.plate(M.pts(tongue(-0.42, a, 0.7, 1.22, 0.1)), CLOTH, 2, 1.4, warm=W, smooth=True)
    r.plate(M.pts(tongue(-1.04, -0.4, 0.7, 1.42, -0.2)), CLOTH, 2, 1.4, smooth=True)
    r.plate(M.pts([(-0.36, 0.66), (a, 0.62), (a - 0.02, 0.9), (-0.16, 1.02), (-0.38, 0.92)]), SOOT, 2, 1.4, warm=W, lip=True)
    r.plate(M.pts([(-1.06, 0.62), (-0.34, 0.66), (-0.36, 0.92), (-0.72, 1.08), (-1.08, 0.94)]), SOOT, 2, 1.6, lip=True)
    r.plate(M.pts([(-0.62, 0.42), (a - 0.06, 0.4), (a - 0.08, 0.68), (-0.3, 0.8), (-0.6, 0.72)]), CLAY, 2, 1.6, warm=W, lip=True)
    r.plate(M.pts([(-1.04, 0.36), (-0.58, 0.42), (-0.58, 0.7), (-0.84, 0.8), (-1.06, 0.68)]), SOOT, 2, 1.6, lip=True)
    r.plate(M.pts([(-0.8, 0.14), (0.16, 0.16), (a, 0.44), (-0.3, 0.54), (-0.8, 0.46)]), SOOT, 3, 1.6, warm=W, lip=True)
    # far shoulder
    q = lambda pts: K.xform(pts, fs, cap, PART, PART)
    r.plate(q([(-9, -8), (-2, -11), (5, -8), (8, -1), (7, 5), (1, 3), (-7, 4)]), FAR_CLAY, 3, 2.0)
    # hood: a cowl of cloth, its peak pulled backwards, dark inside
    N = lambda pts: K.xform(pts, neck, cowl, PART, PART)
    m = r.plate(N([(-15, 10), (-16, 0), (-14, -9), (-17, -15), (-7, -14), (2, -12), (10, -6), (15, 2), (15, 12), (4, 20), (-6, 18)]), CLOTH, 2, 2.0, smooth=True)
    for a, b in (((-9, 12), (-4, 17)), ((-2, 8), (3, 18)), ((-13, 5), (-11, 14))):                          # folds
        s.put(s.line(*N([a, b])) & m, CLOTH[1])
    s.put(s.line(*N([(-6, 9), (-1, 17)])) & m, CLOTH[3])
    r.plate(N([(-14, -1), (-12, -8), (-5, -11), (3, -9), (1, -3), (-6, 1), (-9, 9), (-14, 8)]), SOOT, 2, 1.8, lip=True)
    if far_front:
        arm(r, fs, *far_[:2], False, far_[2], claws[1], squash[1])
    if not arm_back:
        arm(r, ns, *near[:2], True, near[2], claws[0], squash[0])
    dome(r, ns, cap)
    mask(r, head, nod[2], eye, mouth, cracked)
    if front:
        r.flames(front)
    if after:
        after(r, core)
    return r.finish()


# --- fire that follows ----------------------------------------------------------------------------------
def crown_at(x, y, f, n=4, back=1.0, size=1.0, lift=1.0):
    """Four tongues out of the hood at (x, y), licking backwards. `back`: how far the wind lays them down."""
    out = []
    for dx, ex, ey, r, ph in ((-1, 19, 5, 3.4, 0.0), (1, 15, 14, 4.4, 0.4), (6, 7, 18, 4.4, 0.75), (10, -1, 13, 3.4, 0.2)):
        k = size * (1 + 0.18 * K.wave(f, n, ph))
        w = K.wave(f, n, ph + 0.25, 2.4)
        tx, ty = -ex * k * back, -ey * k * lift
        out.append(([(x + dx, y + 3), (x + dx + tx * 0.1 + 1 + w * 0.5, y + ty * 0.35), (x + dx + tx * 0.5 - w * 0.6, y + ty * 0.75),
                     (x + dx + tx + w * 0.4, y + ty)], r * (0.6 + 0.4 * size)))
    return out


def stand(x, y, f, n=4, drift=0.0, size=1.0):
    """The column it stands on: a twisted foot of flame between the hem (x, y) and the floor, with a lick
    curling up on each side."""
    out = []
    for dx, foot, r, ph in ((0, 0, 10, 0.0), (-9, -10, 5.4, 0.3), (9, 10, 5.4, 0.8)):
        w = K.wave(f, n, ph, 2.0)
        out.append(([(x + foot + drift, 95.0), (x + dx * 0.9 + w * 0.6 + drift * 0.4, 88), (x + dx * 0.7 - w, 80), (x + dx * 0.5, y - 8)], r * size))
    for sd, ph in ((-1, 0.15), (1, 0.65)):
        w = K.wave(f, n, ph, 1.0)
        out.append(([(x + sd * 6 + drift, 93.4), (x + sd * 13 + drift, 93), (x + sd * (17 + w) + drift, 89), (x + sd * (15.5 - w) + drift, 83 - 2 * w)], 3.6 * size))
    return out


# --- animations -------------------------------------------------------------------------------------------
def stream(root, tip, f, n=4, count=4, spread=10.0, r=6.0, phase=0.0, bend=3.0, tip_spread=1.0):
    """Fire pulled along by speed: tongues from round `root` to round `tip`."""
    dx, dy = tip[0] - root[0], tip[1] - root[1]
    d = math.hypot(dx, dy)
    nx, ny = -dy / d, dx / d
    out = []
    for i in range(count):
        o = (i / max(count - 1, 1) - 0.5) * spread
        ph = phase + i * 0.37
        k = 0.84 + 0.14 * K.wave(f, n, ph) - 0.2 * (i % 2)
        w = K.wave(f, n, ph + 0.3, bend)
        P = lambda t, side: (root[0] + dx * (t * k + 0.5 * abs(o) / d * (1 - t)) + nx * (o * (1 - t + t * tip_spread) + side), root[1] + dy * t * k + ny * (o * (1 - t + t * tip_spread) + side))
        out.append(([P(0, 0), P(0.35, w * 0.6), P(0.7, -w), P(1, w * 0.5)], r * (1 if i % 2 else 0.8)))
    return out


def ball(r, x, y, size, f=0):
    """Fire gathering at the muzzle: a burning lump with three licks turning round it."""
    s = r.s
    m = s.ell(x, y, size, size)
    for k in range(3):
        m |= s.poly(taper(K.xform([(-0.6 * size, 0), (-0.2 * size, -size), (1.1 * size, -1.5 * size)], (x, y), f * 30 + k * 120),
                          (size * 0.5, size * 0.36, 0.2)))
    s.put(R.dilate(m, diag=True), EMBER[1])
    s.put(m, EMBER[3])
    s.put(s.ell(x, y, size * 0.8, size * 0.8), EMBER[4])
    s.put(s.ell(x, y, size * 0.5, size * 0.5), WHITE)


def embers(f, *paths):
    """Two-pixel chunks that break off and drift up: a path has one place per frame, None = gone."""
    def draw(r, core):
        for path in paths:
            if path[f]:
                x, y = path[f][0] + DX, path[f][1] + DY
                r.s.put(r.s.rect(x, y, x + 1, y + (f + 1) % 2), EMBER[3 if f < 2 else 2])
    return draw


def idle():
    out = []
    for f in range(4):
        b = (0, -1, -1, 0)[f]                                            # breath: shoulders first, claws a frame later
        out.append(wraith(spine=((46, 34 + b), (45, 56), (47, 77)), crown=crown_at(35, 25 + b, f), tail=stand(50, 78, f),
                          sway=(-6 + K.wave(f, 4, 0.25, 4), 0), heat=(1, 1.15, 1.25, 1.1)[f], claws=(0.6, 0.7), split=0.6,
                          near=(-28, 24 + K.wave(f, 4, 0.2, 3), 4), far_=(12, 32 + K.wave(f, 4, 0.3, 5), -20),
                          nod=(0, (-1, -1, 0, 0)[f], 0),
                          after=embers(f, ((22, 30), (20, 25), (19, 20), None), (None, (77, 46), (78, 41), (76, 36)))))
    return out


def run():
    """A prowling glide: claws take turns, the mantle and the fire trail behind."""
    out = []
    for f in range(6):
        w, b = K.wave(f, 6), K.wave(f, 3, 0, 1.0)
        x = 48 + round(w)
        out.append(wraith(spine=((x, 38 + b), (45, 56), (42, 75 - b)), crown=crown_at(x - 10, 28 + b, f, 6, 1.1, 1.0, 0.8),
                          tail=stand(45, 76, f, 6, -4), sway=(-9 + K.wave(f, 6, 0.3, 5), -3 + K.wave(f, 6, 0.4, 3)), heat=1.1,
                          near=(-10 - 22 * w, 36 - 34 * w, 0), far_=(12 + 20 * w, 26 + 26 * w, -14), claws=(0.6, 0.7),
                          nod=(2, 1, 8 + 2 * b), split=0.6))
    return out


def crouch():
    """Wind-up of the dash. The last frame is held: coiled, claws dug in, white-hot eyes."""
    return [wraith(spine=((46, 42), (39, 58), (38, 78)), crown=crown_at(33, 32, 0, 4, 1.0, 1.0, 0.8), tail=stand(42, 80, 0), sway=(-10, 0),
                   near=(0, 34, 24), far_=(40, 16, 24), claws=(0.7, 0.8), nod=(3, 2, 10), heat=1.1, split=0.6),
            wraith(spine=((56, 50), (46, 42), (36, 54), (35, 80)), width=(16, 20, 20, 18, 18), crown=stream((38, 42), (-9, 47), 1, 4, 3, 9, 6),
                   tail=squat(1, 0.75), sway=(-7, 2), near=(-54, -74, -30), far_=(50, 30, 10), claws=(1.0, 0.9), nod=(3, -4, 34),
                   eye="hot", heat=1.4, sh_near=(-8, 6), sh_far=(8, 0), squash=(0.7, 0.95), split=0.7, mouth=3),
            wraith(spine=((58, 56), (48, 42), (34, 51), (32, 81)), width=(17, 21, 21, 19, 18), crown=stream((36, 50), (-17, 58), 3, 4, 3, 10, 6, bend=2),
                   tail=squat(2, 1.0), sway=(-6, 3), near=(-102, -134, 24), far_=(50, 36, 6), claws=(1.2, 1.0), nod=(1, -7, 52),
                   eye="hot", heat=1.7, level=4, mouth=3, sh_near=(-17, 6), sh_far=(12, 3), squash=(0.95, 1), split=0.8)]


def squat(f, wide):
    """The foot of flame pressed flat under the coiled body, licking out along the floor."""
    out = [([(44 + dx * wide, 95.0), (44 + dx * 1.05 * wide, 90), (44 + dx * 1.15 * wide, 85 - up)], r)
           for dx, up, r in ((-14, 2, 8), (2, 12, 12), (13, 6 + 2 * f, 8))]
    for sd in (-1, 1):
        w = K.wave(f, 4, 0.3 * sd)
        out.append(([(44 + sd * 14 * wide, 94), (44 + sd * 27 * wide, 93.6), (44 + sd * (36 + w) * wide, 89)], 4.5))
    return out


def dash():
    """One spear of fire along the floor: claws and horns are the point, and the hem burns out into
    long tongues that whip the ground behind it."""
    out = []
    for f in range(4):
        w = K.wave(f, 4)
        a, b, c = (K.wave(f, 4, ph) for ph in (0.0, 0.35, 0.7))
        lick = (54, 44, 34, 60)[f]                                       # a lick that touches the floor and is left behind
        fire = [([(50, 70), (34, 74 + 2 * a), (14, 72 - 4 * a), (-8 + 8 * b, 78 + 5 * a)], 12),
                ([(60, 76), (46, 84 - b), (28, 86 + 4 * b), (6 + 11 * c, 91 - 2 * b)], 10),
                ([(34, 60), (20, 60 - 2 * c), (4, 58 + 4 * c), (-1 + 8 * a, 56 - 4 * c)], 7),
                ([(lick + 8, 78), (lick + 4, 88), (lick - 4, 94), (lick - 14, 96)], 6)]
        out.append(wraith(spine=((46, 59), (31, 53 + w), (17, 47 - w)), width=(16, 19, 18, 14, 11), sway=(4, 5 * w),
                          crown=stream((46, 44), (-9, 34), f, count=4, spread=9, r=5.5, bend=2.5), tail=fire,
                          near=(88, 112, -20), far_=(52, 86, 0), claws=(0.3, 0.6), nod=(5, -11, 46), eye="hot", heat=1.5, level=4, mouth=3,
                          sh_near=(-3, 6), squash=(0.75, 0.75), arm_back=True, split=0.8, cap=50, cowl=46, hot_tail=True))
    return out


def rise():
    """Wind-up of the dive: the mantle shuts, both claws go up, fire pours out below."""
    out = []
    for f, (near, fr, y, wd) in enumerate((((-46, 10, 20), (46, -10, -20), 42, (16, 18, 17, 15, 14)),
                                           ((-94, 182, -10), (84, 166, 10), 42, (15, 17, 14, 10, 8)),
                                           ((-116, 170, -26), (108, 188, 24), 42, (15, 17, 13, 8, 5)))):
        out.append(wraith(spine=((46, y), (47, 56), (48, 72 - 2 * f)), width=wd, split=(0.4, 0.15, 0.05)[f], sway=(0, 2),
                          crown=crown_at(36, y - 9, f, 4, 0.8, 1.0, 0.8), near=near, far_=fr, claws=(0.8, 1.0),
                          tail=stream((48, 66), (48, 98), f, count=5, spread=(20, 20, 22)[f], r=(7, 8, 8.5)[f], bend=2, tip_spread=(1.1, 0.9, 0.75)[f]),
                          squash=(1, 1) if not f else (0.8, 0.8), nod=(0, -2, (0, -10, -16)[f]), eye="hot" if f else "idle", mouth=3, heat=1.4))
    return out


def dive():
    """Straight down: claws and mask first, mantle and fire stream up."""
    out = []
    for f in range(3):
        w = K.wave(f, 3)
        out.append(wraith(spine=((48, 56), (46, 41), (46 + w, 22)), width=(16, 20, 19, 16, 13), flip=-1, sway=(3 * w, -4),
                          crown=stream((56, 54), (62, 16), f, 3, 3, 11, 6, bend=2.5), tail=stream((46, 40), (45, 3), f, 3, 5, 24, 7, bend=2.5, tip_spread=0.9),
                          near=(-34, 10, 4), far_=(40, -4, -4), claws=(0.6, 0.7), squash=(0.9, 0.95), nod=(1, 3, 36), eye="hot", heat=1.5,
                          level=4, mouth=3, cowl=60, cap=0))
    return out


def cast():
    """Furnace thrown open between both claws, fire gathering at the muzzle (58, 67)."""
    out = []
    for f in range(4):
        w = K.wave(f, 4)
        out.append(wraith(spine=((40, 34), (48, 56), (44, 78)), width=(16, 20, 20, 19, 20), split=1.05, heat=1.7 + 0.1 * w, level=4, mouth=4,
                          crown=crown_at(31, 26, f, 4, 0.8, 1.1, 0.95), tail=stand(48, 79, f), sway=(-9 + 3 * w, 0),
                          near=(-30, 20 + 3 * w, 62), far_=(34, 58 - 3 * w, 30 + 3 * w), squash=(1, 0.7), far_front=True, claws=(0.9, None), nod=(0, -5, -18), eye="hot",
                          after=lambda r, core, f=f: ball(r, 58 + DX, 67 + DY, (3.6, 4.6, 5.4, 4.6)[f], f)))
    return out


def perch():
    """Hangs from the wall behind it by the back claw, furnace turned down and forwards."""
    out = []
    for f in range(4):
        w = K.wave(f, 4)
        out.append(wraith(spine=((52, 38), (45, 56), (36, 74)), width=(16, 19, 19, 18, 18), split=0.95, heat=1.5, level=4 if f in (1, 2) else 3,
                          crown=crown_at(41, 29, f, 4, 0.7, 1.0, 0.95), sway=(3 + 3 * w, 4),
                          tail=stream((40, 70), (40, 99), f, count=5, spread=24, r=6.5, bend=3, tip_spread=0.7),
                          near=(-106, -172, 24), sh_near=(2, 0), far_=(34 + 4 * w, 4 + 4 * w, 6), claws=(0.7, 0.9), nod=(3, 2, 18 + w), eye="hot", mouth=3,
                          squash=(0.62, 0.7)))
    return out


def roar():
    out = []
    for f in range(4):
        w = K.wave(f, 4)
        out.append(wraith(spine=((44, 36), (50, 57), (47, 78)), width=(16, 20, 19, 18, 20), split=0.95, heat=1.5, level=4, mouth=4,
                          crown=crown_at(37, 25, f, 4, 0.9, 1.3, 0.92), tail=stand(49, 79, f, size=1.05), sway=(3 * w, 0),
                          near=(-70 - 3 * w, -152, 14), sh_far=(-2, 0), far_=(56 + 3 * w, 156, 2), claws=(1.0, 0.8), nod=(1, -5 - (f in (1, 2)), -22 + 3 * w), eye="hot",
                          squash=(0.9, 0.85)))
    return out


def gutter(x, y, f):
    return [([(x - 6, y), (x - 7, y - 4), (x - 5, y - 7 - f)], 2.6), ([(x + 5, y), (x + 7, y - 4), (x + 4 + f, y - 9 + 2 * f)], 3.0)]


def hurt():
    """The fire gutters and the shell sags to the floor: hit it now."""
    return [wraith(spine=((50, 48), (43, 64), (45, 84)), width=(16, 19, 19, 19, 21), split=0.6, level=1, heat=0, eye="dim", mouth=0,
                   near=(-16, 4, 4), far_=(18, 0, 0), claws=(0.4, 0.4), squash=(0.8, 0.8), nod=(2, 3, 24), cracked=True, crown=gutter(38, 42, 0), sway=(-4, -6)),
            wraith(spine=((52, 52), (42, 66), (45, 86)), width=(16, 20, 20, 20, 22), split=0.7, level=2, heat=0.4, eye="dim", mouth=0,
                   near=(-8, 0, 4), far_=(12, -8, 0), claws=(0.3, 0.3), squash=(0.72, 0.6), nod=(2, 6, 34), cracked=True, crown=gutter(39, 47, 1), sway=(-2, -8))]


# --- the end ------------------------------------------------------------------------------------------------
def rays(r, at, wedges):
    """Hard-edged light bursting out: wedges of (angle, start, length, half width)."""
    s = r.s
    for deg, a, n, w in wedges:
        P = lambda pts: K.xform(pts, at, deg)
        s.put(s.poly(P([(a, -w), (a + n, 0), (a, w)])), EMBER[3])
        s.put(s.poly(P([(a, -w * 0.5), (a + n * 0.65, 0), (a, w * 0.5)])), EMBER[5])


def leak(r, *lines):
    """Cracks with the furnace behind them."""
    s = r.s
    body = s.alpha
    for pts in lines:
        m = R.empty(S, S)
        for a, b in zip(pts, pts[1:]):
            m |= s.line(a, b)
        s.put(R.dilate(m) & body, INK)
        s.put((m | R.shift(m, 1, 0)) & body, EMBER[4])


SHARDS = {                                                               # loose pieces of the mantle, middle at (0, 0)
    "flap": [([(-12, -12), (6, -13), (11, -4), (7, 5), (-3, 9), (-13, 4)], SOOT, 3), ([(-9, 0), (8, -2), (10, 9), (2, 14), (-8, 11)], CLAY, 2)],
    "plate": [([(-9, -7), (5, -9), (10, -2), (7, 6), (-3, 9), (-10, 3)], SOOT, 2)],
    "brick": [([(-7, -5), (6, -6), (8, 2), (2, 6), (-7, 5)], CLAY, 2)],
    "far": [([(-7, -10), (6, -9), (8, 3), (1, 11), (-6, 6)], FAR_SOOT, 3)],
    "bit": [([(-3, -2), (2, -3), (3, 1), (-1, 3)], SOOT, 3)],
    "cloth": [([(-16, -5), (-4, -8), (10, -6), (17, 1), (12, 6), (2, 4), (-7, 7), (-18, 5)], CLOTH, 2)],
}


def pieces(core, heat, items, under=None, over=None):
    """The same parts lying loose: (name, x, y, deg) of each middle, back first."""
    r = Rig(core, heat)
    if under:
        under(r)
    for name, x, y, deg in items:
        x, y = at((x, y))
        if name in SHARDS:
            for pts, ramp, base in SHARDS[name]:
                r.plate(K.xform(pts, (x, y), deg, PART, PART), ramp, base, 1.8, warm=30, lip=name != "cloth", smooth=name == "cloth")
        elif name == "dome":
            dome(r, (x, y), deg)
        elif name.startswith("claw"):                                    # the origin is the wrist
            near = name == "claw"
            claw(r, (x, y), deg, near, 0.5)
            gauntlet(r, K.xform([(0, -20 * PART)], (x, y), deg)[0], deg, near)
        elif name == "mask":
            mask(r, (x, y), deg, "out", 0, True)
    if over:
        over(r)
    return r.finish()


def death():
    def beams(r, core):
        rays(r, core, [(-24, 5, 34, 4.0), (28, 5, 34, 3.4), (150, 5, 34, 3.4), (-112, 5, 36, 3.6), (84, 5, 26, 3.2)])

    def cracks(r, core):
        x, y = core
        leak(r, [(x - 6, y - 4), (x - 12, y - 9), (x - 13, y - 16), (x - 19, y - 21)], [(x - 7, y + 5), (x - 14, y + 6), (x - 18, y + 12)],
             [(x + 8, y - 2), (x + 13, y - 7), (x + 12, y - 12)])

    def burst(r):
        r.flames([(p, w) for p, w in (([(48, 80), (46, 62), (50, 46), (44, 26)], 15), ([(44, 78), (30, 66), (22, 56), (10, 52)], 9),
                                      ([(52, 78), (66, 64), (76, 58), (88, 48)], 9))], (2, 3, 4, 5))

    def low(r):
        r.flames([([(48, 90), (47, 78), (50, 66), (46, 54)], 11), ([(38, 90), (30, 80), (26, 70)], 6), ([(60, 90), (68, 80), (70, 68)], 6)])

    def ember(r):
        s = r.s
        s.put(s.poly(moved((33, 82), (37, 78), (42, 80), (43, 85), (36, 87))), EMBER[2])
        s.put(s.poly(moved((35, 83), (38, 80), (41, 82), (40, 85))), EMBER[4])
        s.put(s.rect(36 + DX, 70 + DY, 37 + DX, 71 + DY) | s.rect(33 + DX, 64 + DY, 33 + DX, 65 + DY), EMBER[3])

    def last(r):
        s = r.s
        s.put(s.poly(moved((34, 84), (37, 81), (41, 82), (42, 86), (36, 87))), EMBER[1])
        s.put(s.rect(37 + DX, 83 + DY, 39 + DX, 84 + DY), EMBER[3])

    return [wraith(spine=((42, 38), (49, 58), (45, 80)), width=(16, 20, 20, 19, 20), split=1.0, heat=2, level=5, mouth=0, eye="dim", cracked=True,
                   crown=crown_at(35, 28, 0, 4, 0.7, 1.2), tail=stand(48, 81, 0), sway=(-6, -4), near=(-66, -20, 0), far_=(56, 34, 0),
                   claws=(1.0, 1.0), nod=(-2, -4, -24), after=beams),
            wraith(spine=((52, 48), (43, 64), (46, 84)), width=(17, 21, 21, 20, 22), split=0.9, heat=1.8, level=3, mouth=0, eye="out", cracked=True,
                   crown=gutter(38, 42, 1), near=(-20, 10, 0), far_=(20, 0, 0), claws=(0.6, 0.6), nod=(1, 5, 26), sway=(-4, -6), after=cracks),
            pieces((48, 60), 2, [("far", 72, 56, 30), ("claw_far", 80, 72, -40), ("cloth", 50, 84, -10), ("far", 60, 78, -20), ("plate", 32, 80, 20),
                                 ("flap", 22, 62, -24), ("brick", 40, 42, -30), ("bit", 12, 40, 0), ("bit", 88, 38, 40), ("bit", 66, 34, 80),
                                 ("dome", 20, 44, -30), ("claw", 19, 74, 16), ("mask", 58, 38, 22)], burst),
            pieces((48, 76), 1.5, [("far", 78, 74, 70), ("claw_far", 76, 82, -56), ("cloth", 48, 88, 0), ("plate", 62, 84, 30), ("flap", 24, 78, -50),
                                   ("brick", 36, 68, -60), ("bit", 8, 66, 30), ("bit", 88, 58, 80), ("dome", 18, 74, -44), ("claw", 30, 87, 62),
                                   ("mask", 56, 58, 40)], low),
            pieces((40, 82), 1.0, [("far", 74, 85, 80), ("claw_far", 72, 88, -80), ("flap", 58, 82, 14), ("cloth", 46, 90, 2), ("dome", 23, 86, -24),
                                   ("plate", 40, 87, 8), ("claw", 30, 89, 78), ("brick", 66, 90, 6), ("mask", 58, 72, 30)], over=ember),
            pieces((40, 84), 0.7, [("far", 75, 87, 86), ("claw_far", 72, 89, -83), ("flap", 58, 85, 14), ("cloth", 46, 91, 2), ("dome", 22, 88, -28),
                                   ("plate", 40, 88, 10), ("claw", 30, 90, 82), ("brick", 66, 91, 4), ("mask", 58, 77, 36)], over=last)]


# --- effects ----------------------------------------------------------------------------------------------
def bolt():
    """A lump of slag flying right: crusted, with a white-hot face and a short torn tail."""
    fly, burst = [], []
    for f in range(4):
        s = K.Spr(16)
        w = (0, 1, 0, -1)[f]
        tail = s.poly(taper([(9, 8), (5, 8 + w * 0.6), (2.2, 8 - w * 1.4)], (4.6, 3.2, 0.3)))
        tail |= s.poly(taper([(8, 6), (4.5, 5 - w * 0.4), (3 - w * 0.6, 3.8 + w * 0.6)], (2.6, 1.8, 0.3)))
        tail |= s.poly(taper([(8, 10.4), (5, 11.2 - w * 0.4), (3 + w * 0.6, 12.4 + w * 0.6)], (2.6, 1.8, 0.3)))
        head = s.blob([(6, 4), (10, 3), (13.6, 5.4), (14, 9), (11.6, 12.6), (7, 12.4), (5, 8)])
        s.put(R.dilate(tail | head), EMBER[0])
        s.put(tail, EMBER[2])
        s.put(tail & s.poly(taper([(9, 8), (5, 8 + w * 0.6), (2.6, 8 - w)], (3.2, 2, 0.3))), EMBER[3])
        s.put(head, EMBER[3])
        s.put(s.ell(10.4, 7.8, 3.3, 3.3) & head, EMBER[4])
        s.put(s.ell(11.2, 7.8, 1.9, 2.0) & head, WHITE)
        crust = (((6, 5), (7, 5), (7, 4), (8, 4)), ((6, 9), (6, 10), (7, 10), (7, 11)), ((8, 11), (9, 11), (9, 12), (10, 12)), ((9, 3), (10, 3), (10, 4), (11, 4)))[f]
        s.put(s.px(*crust) & head, EMBER[1])
        fly.append(s)
    for f in range(4):
        s = K.Spr(16)
        if f == 0:
            s.put(s.ell(8, 8, 6.2, 6.2), EMBER[3])
            s.put(s.ell(8, 8, 5.0, 5.0), EMBER[4])
            s.put(s.ell(8, 8, 3.4, 3.4), WHITE)
        elif f == 1:
            s.put(s.ell(8, 8, 6.6, 6.6), EMBER[3])
            s.put(s.ell(8.6, 7.6, 4.8, 4.8), EMBER[4])
            s.rgba[s.ell(9, 7.4, 2.8, 2.8)] = 0
        for k in range(5):                                               # crumbs of slag
            d = k * 72 + 20
            a, n, w = ((3, 4.6, 2.0), (5, 2.8, 1.8), (3.8, 2.6, 1.7), (4.6, 1.6, 1.2))[f]
            m = s.poly(K.xform([(a, -w), (a + n, -0.4), (a + n * 0.7, w * 0.8), (a, w)], (8, 8), d))
            if f > 1:
                s.put(R.dilate(m), EMBER[0])
            s.put(m, (EMBER[3], EMBER[3], EMBER[3], EMBER[2])[f])
            if f == 2:
                s.put(m & s.ell(8, 8, 6, 6), EMBER[4])
        burst.append(s)
    return [fly, burst]


def floor_flame():
    """The fire it leaves on the floor: 14 px wide, 12 high, a crooked tip above that."""
    out = []
    # tongues as (root x, tip x, tip y, root radius), left to right
    shapes = (((3.6, 2.6, 6.4, 2.9), (7.4, 6.4, 0.6, 3.8), (11.6, 12.6, 5.0, 3.2)),
              ((3.8, 2.2, 4.4, 3.2), (8.2, 9.4, 1.4, 3.8), (12, 13.4, 7.0, 2.8)),
              ((3.8, 4.4, 6.6, 3.0), (8.6, 7.4, 2.4, 3.8), (12, 12.4, 3.8, 2.9)),
              ((3.6, 2.4, 5.2, 3.0), (7.4, 8.8, 0.8, 3.6), (11.8, 13.4, 6.0, 3.1)))
    for f in range(4):
        s = K.Spr(16)
        for tone, kr, kl in ((1, 1.0, 1.0), (2, 0.78, 0.82), (3, 0.6, 0.62), (4, 0.34, 0.42)):
            m = R.empty(16, 16)
            for x, tx, ty, r in shapes[f]:
                top = 16 - (16 - ty) * kl
                bend = 0.9 if tx < x else -0.9
                m |= s.poly(taper([(x, 16), (x + bend * kl, (16 + top) / 2 + 1), (x + (tx - x) * kl, top)], (r * kr, r * kr * 0.8, 0.45)))
            s.put(m & s.rect(1, 0, 14, 15), EMBER[tone])
        s.put(s.rect(1, 14, 14, 15), EMBER[1])                           # bed of coals
        s.put(s.rect(1, 15, 14, 15), EMBER[0])
        x = (3, 6, 9, 5)[f]
        s.put(s.rect(x, 14, x + 2, 14) | s.rect((x + 6) % 10 + 2, 14, (x + 6) % 10 + 3, 14), EMBER[3])
        out.append(s)
    return [out]


def glow(sheet):
    """Everything that burns, whole: the general rule drops pale eyes and slots framed by dark iron."""
    m = np.zeros(sheet.shape[:2], bool)
    for c in (*EMBER[2:], WHITE):
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


ROWS = ("idle", "run", "crouch", "dash", "rise", "dive", "perch", "cast", "roar", "hurt", "death")
ENEMIES = {"kilnwraith": lambda: {name: globals()[name]() for name in ROWS}}
ENEMY_GLOW = {"kilnwraith": glow}
ENEMY_FX = {"kilnwraith_bolt": lambda: dict(zip(("fly", "burst"), bolt())),
            "kilnwraith_flame": lambda: dict(zip(("shockwave",), floor_flame()))}
