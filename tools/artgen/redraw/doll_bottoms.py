"""Bottoms: trousers, skirts, boots.

A leg is measured by t: 0 the hip, 1 the knee, 2 the ankle. `Leg` draws tubes (t, radius), square
plates and boots along it; `Skirt` hangs cloth over both legs, so it follows every stride."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from redraw import doll_kit as D
from redraw.doll_kit import PRIMARY, SECONDARY, TRIM, edge, lerp

GROUND = 46.0


def clump(m):
    """Drops the pixels of m that touch no other pixel of it: no lone specks on slanted edges."""
    return m & (R.shift(m, 1, 0) | R.shift(m, -1, 0) | R.shift(m, 0, 1) | R.shift(m, 0, -1))


def unit(x, y):
    l = math.hypot(x, y) or 1.0
    return x / l, y / l


# --- legs ------------------------------------------------------------------------------------
class Leg:
    """One leg of one frame. Near leg tones centre on 4, far leg tones on 3."""

    def __init__(self, sk, cv, front):
        self.cv, self.near, self.slot = cv, front, 2 if front else 0
        self.hp, self.kn, self.an, self.to = D.leg(sk, front)
        self.base = 4 if front else 3

    def at(self, t, out=0.0):
        """Point at t, `out` px towards the front of the leg."""
        a, b, k = (self.hp, self.kn, t) if t < 1 else (self.kn, self.an, t - 1)
        d = unit(b[0] - a[0], b[1] - a[1])
        p = lerp(a, b, k)
        return p[0] + d[1] * out, p[1] - d[0] * out

    def tube(self, *knots):
        """Round cloth through knots (t, radius)."""
        m = D.none()
        for (t0, r0), (t1, r1) in zip(knots, knots[1:]):
            if t0 < 1 < t1:
                r = r0 + (r1 - r0) * (1 - t0) / (t1 - t0)
                m |= self.tube((t0, r0), (1, r), (t1, r1))
            else:
                m |= D.taper(self.at(t0), self.at(t1), r0, r1)
        return m

    def plate(self, t0, t1, back, front, back1=None, front1=None):
        """A square-cut piece across the leg from t0 to t1 (both on the thigh or both on the shin),
        reaching `back` px behind and `front` px before the bone (`back1`, `front1` at t1)."""
        back1, front1 = back if back1 is None else back1, front if front1 is None else front1
        a, b = (self.hp, self.kn) if t0 < 0.97 else (self.kn, self.an)
        d = unit(b[0] - a[0], b[1] - a[1])
        k = 0 if t0 < 0.97 else 1
        p, q = lerp(a, b, t0 - k), lerp(a, b, t1 - k)

        def c(o, s):
            return o[0] + d[1] * s, o[1] - d[0] * s
        return D.poly([c(p, -back), c(p, front), c(q, front1), c(q, -back1)])

    def block(self, t, back, front, up, down):
        """A square around the point at t, turned half way between thigh and shin: knee plates."""
        o = self.at(t)
        a, b = unit(self.kn[0] - self.hp[0], self.kn[1] - self.hp[1]), unit(self.an[0] - self.kn[0], self.an[1] - self.kn[1])
        d = unit(a[0] + b[0], a[1] + b[1])

        def c(x, y):
            return o[0] + d[1] * x + d[0] * y, o[1] - d[0] * x + d[1] * y
        return D.poly([c(-back, -up), c(front, -up), c(front, down), c(-back, down)])

    def check(self, gap=4):
        """The lines of a windowpane check woven along thigh and shin."""
        out = D.none()
        for a, b in ((self.hp, self.kn), (self.kn, self.an)):
            d = unit(b[0] - a[0], b[1] - a[1])
            X, Y = R.grid(D.W, D.H)
            x, y = X - self.kn[0], Y - self.kn[1]
            u, v = np.round(x * d[1] - y * d[0] + 0.5, 6), np.round(x * d[0] + y * d[1], 6)
            out |= ((np.floor(u) % gap == 0) | (np.floor(v) % gap == 0)) & ((v < 0) if b is self.kn else (v >= 0))
        return out

    def piece(self, m, ch=PRIMARY, up=0, planes=(), glow=False, soft=2):
        """Draws a shape lit from the front. up: tones lighter or darker than the leg."""
        b = max(2, min(6, self.base + up))
        hi, lo = min(6, b + (1 if self.near else 0)), max(2, b - 1)
        with self.cv.channel(ch, glow=glow):
            self.cv.part(m, self.slot, b, [(clump(edge(m, 1, -1)), hi), (clump(edge(m, -1, 1)), lo), *planes], soft=soft)
        return m

    def tone(self, m, t, ch=PRIMARY, glow=False):
        """Repaints cloth of this leg; the far leg is a tone darker (glow is not)."""
        self.cv.tone(m & (self.cv.slot == self.slot), t if self.near or glow else max(2, t - 1), ch=ch, glow=glow)

    def boot(self, start=1.55, r=1.95, ankle=1.7, toe=1.5, reach=0.0, ch=SECONDARY, up=-1, cuff=5):
        """Boot from t `start`, with a dark sole. toe: radius of the toe; reach: a longer toe."""
        d = unit(self.to[0] - self.an[0], self.to[1] - self.an[1])
        tip = (self.to[0] + d[0] * reach, self.to[1] + d[1] * reach)
        m = D.taper(self.an, tip, max(1.75, ankle), toe)
        if start < 2:
            m |= self.tube((start, r), (2, ankle))
        X, Y = R.grid(D.W, D.H)
        sole = np.round((Y - self.an[1]) * d[0] - (X - self.an[0]) * d[1], 6) > 0.6
        self.piece(m, ch, up, [(sole, 2 if self.near else 1)])
        if cuff:
            self.tone(self.plate(start - 0.12, start + 0.16, r + 1, r + 1) & m, cuff, ch)
        return m

    def sandal(self, straps=(1.55, 1.85), ch=TRIM):
        """A sole and an ankle strap on the bare foot, thongs round the shin."""
        d = unit(self.to[0] - self.an[0], self.to[1] - self.an[1])
        n = (-d[1], d[0])
        a = (self.an[0] - d[0] * 1.4 + n[0] * 0.9, self.an[1] - d[1] * 1.4 + n[1] * 0.9)
        b = (self.to[0] + d[0] * 1.3 + n[0] * 0.9, self.to[1] + d[1] * 1.3 + n[1] * 0.9)
        self.piece(D.cap(a, b, 0.6), SECONDARY)
        c = self.an
        a = (c[0] - d[0] * 1.2 + n[0] * 0.4, c[1] - d[1] * 1.2 + n[1] * 0.4)
        self.piece(D.cap(a, (c[0] + d[0] * 1.4, c[1] + d[1] * 1.4), 0.6), SECONDARY, 1)
        for t in straps:
            self.tone(self.plate(t - 0.09, t + 0.12, 3, 3), 5, ch)


def legs(sk, cv):
    """Far leg, then near leg."""
    return Leg(sk, cv, False), Leg(sk, cv, True)


def hips(sk, cv, grow=0.4):
    F = D.torso_frame(sk)
    m = F.poly([(-3.3 - grow, -2.6), (3.0 + grow, -2.6), (3.2 + grow, 2.0), (-3.3 - grow, 2.0)])
    cv.part(m, 3, 4, [(edge(m, -1, 0), 3), (F.band(-2.4, -1.5), 2)], inner=D.flesh(sk) | cv.fill)


def belt(sk, cv, ch=TRIM, tone=3, buckle=6):
    F = D.torso_frame(sk)
    cv.tone(F.band(-2.6, -1.0) & (cv.slot == 3), tone, ch=ch)
    if buckle:
        cv.tone(F.px((1.4, -1.8), (2.4, -1.8)) & (cv.slot == 3), buckle, ch=ch)


def hip_pouch(sk, cv, ch=SECONDARY):
    """A flat pouch on the back hip."""
    F = D.torso_frame(sk)
    with cv.channel(ch):
        m = F.poly([(-5.2, -0.6), (-1.8, -0.6), (-1.8, 3.4), (-5.0, 3.4)])
        cv.part(m, 3, 4, [(F.band(-1, 0.9), 5), (edge(m, 0, 1), 3)])


# --- skirts ----------------------------------------------------------------------------------
def hull(pts):
    """Convex hull, as a mask."""
    pts = sorted((round(x, 6), round(y, 6)) for x, y in pts)

    def half(seq):
        out = []
        for p in seq:
            while len(out) > 1 and ((out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                                    - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]
    return D.poly(half(pts) + half(pts[::-1]))


class Skirt:
    """Cloth from the waist over both legs down to t `length`. The hem hangs between the legs and
    trails the pose's cloth motion. flare: extra width at the hem; hem(k): k 0 back, 1 front."""

    def __init__(self, sk, cv, length, flare=1.0, drop=0.6, sag=0.5, trail=1.0):
        self.cv, self.F = cv, D.torso_frame(sk)
        p, F = sk.pose, self.F
        a, b = legs(sk, cv)
        ends = sorted((l.at(length) for l in (a, b)))
        mid = lerp(*ends, 0.5)
        d = unit(mid[0] - sk.hip[0], mid[1] - sk.hip[1])
        self.down = d = unit(d[0] * 0.6, d[1] * 0.6 + 0.4)
        r = 2.0 + flare
        sway = p.cape * (0.8 + 1.5 * length) * trail

        def low(q):
            return q[0], min(GROUND, q[1])
        self.b = low((ends[0][0] - r * max(0.4, d[1]) - sway, ends[0][1] + drop - max(0.0, p.cape_lift) * length * 1.6 * trail))
        self.f = low((ends[1][0] + r * max(0.4, d[1]) - sway * 0.25, ends[1][1] + drop))
        self.m = low((lerp(self.b, self.f, 0.5)[0], lerp(self.b, self.f, 0.5)[1] + sag))
        pts = [F.p(-3.5, -2.6), F.p(3.3, -2.6), F.p(-3.7, 0.6), F.p(3.6, 0.6), self.b, self.m, self.f]
        for l in (a, b):
            for t in ((length,) if length <= 1 else (1, length)):
                c = l.at(t)
                pts += [(c[0] + x * 2.2, min(GROUND, c[1] + y * 1.8)) for x, y in ((1, 0), (-1, 0), (0, -1), (0.7, 0.7), (-0.7, 0.7))]
        self.mask = R.clean(hull(pts))
        self.waist = lambda k: F.p(-3.4 + 6.8 * k, -1.0)
        self.flow = (-p.cape * 0.9 * trail, -max(0.0, p.cape_lift) * 0.7)

    def hem(self, k):
        return lerp(self.b, self.m, k * 2) if k < 0.5 else lerp(self.m, self.f, k * 2 - 1)

    def panel(self, k0, k1, l0=0.0, l1=1.6):
        """The cloth between k0 and k1 across and l0 to l1 along its length."""
        w0, w1, h0, h1 = self.waist(k0), self.waist(k1), self.hem(k0), self.hem(k1)
        return D.poly([lerp(w0, h0, l0), lerp(w1, h1, l0), lerp(w1, h1, l1), lerp(w0, h0, l1)])

    def fold(self, k, l0=0.25, l1=1.2):
        return D.line(lerp(self.waist(k), self.hem(k), l0), lerp(self.waist(k), self.hem(k), l1))

    def rim(self, rows=1):
        """The lowest rows of the cloth."""
        m = e = edge(self.mask, 0, 1)
        for _ in range(rows - 1):
            m = m | R.shift(m, 0, -1)
        return m & self.mask if rows > 1 else e

    def strip(self, k, length, r0=1.2, r1=0.6, curl=0.0, glow=0.0):
        """A loose end hanging from the hem at k: (mask, mask of its tip)."""
        h = self.hem(k)
        dx, dy = unit(self.down[0] + self.flow[0], self.down[1] + self.flow[1])
        a = (h[0] - dx * 1.5, h[1] - dy * 1.5)
        b = (h[0] + dx * length * 0.55, min(GROUND - 0.6, h[1] + dy * length * 0.55))
        c = (h[0] + dx * length - curl, min(GROUND - 0.6, h[1] + dy * length))
        r = (r0 + r1) / 2
        return D.taper(a, b, r0, r) | D.taper(b, c, r, r1), D.taper(lerp(b, c, glow), c, r, r1)

    def draw(self, planes=(), extra=None, base=4):
        m = self.mask if extra is None else self.mask | extra
        self.cv.part(m, 3, base, [(self.panel(-1.5, 0.24, -0.5, 2.5), base - 1), (self.panel(0.74, 1.6, 0.1, 2.5), base + 1),
                                  *planes, (self.F.band(-2.4, -1.5), 2)], inner=self.cv.fill)
        return m


def hose(l, up=-1, r=1.8, end=1.7):
    """Plain cloth on the leg below a skirt."""
    l.piece(l.tube((0, 2.1), (1, r), (end, r - 0.1)), up=up)


# --- plain trousers --------------------------------------------------------------------------
def trousers(sk, cv):
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.4), (1, 2.1), (1.6, 1.95)))
        l.boot()
    hips(sk, cv)


def shorts(sk, cv):
    """Wide short legs, bare knees, tall boots with a broad turned top."""
    for l in legs(sk, cv):
        l.boot(1.5, 2.0, 1.75, 1.6, up=0, cuff=None)
        l.piece(l.plate(1.44, 1.62, 2.3, 2.3), SECONDARY, 1)
        m = l.piece(l.plate(0, 0.5, 2.3, 2.4, 2.8, 2.9))
        l.tone(edge(m, 0, 1), 3)
    hips(sk, cv)


def wrapped(sk, cv):
    """Loose cloth gathered at the knee, shins bound with bandage."""
    for l in legs(sk, cv):
        l.boot(1.95, 1.6, 1.7, 1.4, up=-2, cuff=None)
        m = l.piece(l.tube((1.0, 1.7), (1.95, 1.6)), SECONDARY, 1)
        for t in (1.4, 1.74):
            l.tone(l.plate(t, t + 0.16, 3, 3) & m, 3, SECONDARY)
        m = l.piece(l.tube((0, 2.4), (0.7, 2.8), (0.85, 2.7)))
        l.tone(edge(m, 0, 1), 3)
    hips(sk, cv, 0.6)


def greaves(sk, cv):
    """Bright shin plates over dark cloth, each knee drawn out to a point."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.3), (1, 2.0), (1.9, 1.9)), SECONDARY, -1)
        l.piece(D.taper(l.an, l.to, 1.8, 1.2))
        l.piece(l.plate(1.3, 1.92, 1.0, 2.5, 1.0, 1.9))
        m = l.block(1.0, 2.2, 2.2, 1.6, 1.4)
        l.piece(m | D.poly([l.at(0.7, 1.5), l.at(0.86, 4.6), l.at(1.24, 1.5)]), up=1)
    hips(sk, cv, 0.5)


def leggings(sk, cv):
    """Skin-tight, with ankle shoes and ribbed cuffs."""
    for l in legs(sk, cv):
        l.boot(1.95, 1.6, 1.6, 1.35, up=0, cuff=None)
        l.piece(l.tube((0, 2.1), (1, 1.7), (1.9, 1.35)))
        l.piece(l.plate(1.66, 1.9, 1.8, 1.8), SECONDARY, 1)
    hips(sk, cv, 0.2)


def sash_pants(sk, cv):
    """Balloon legs tied at the ankle, a bright sash with a long flying tail."""
    F, p = D.torso_frame(sk), sk.pose
    for l in legs(sk, cv):
        l.boot(1.95, 1.5, 1.5, 1.0, 1.2, cuff=None)
        m = l.piece(l.tube((0, 2.3), (0.9, 2.8), (1.45, 3.0), (1.75, 1.8)))
        l.tone(D.line(l.at(0.7), l.at(1.5, 0.2)) | D.line(l.at(1.0, -1.5), l.at(1.5, -1.4)), 3)
        l.piece(l.plate(1.76, 1.94, 1.8, 1.8), SECONDARY, 0)
    hips(sk, cv, 0.6)
    a = F.p(-3.4, -1.0)
    d1, d2 = D.direction(-14 - 50 * p.cape - 40 * p.cape_lift), D.direction(-4 - 74 * p.cape - 50 * p.cape_lift)
    b = (a[0] + d1[0] * 4, a[1] + d1[1] * 4)
    c = (b[0] + d2[0] * 4, min(45.0, b[1] + d2[1] * 4))
    with cv.channel(SECONDARY):
        m = D.taper(a, b, 1.0, 1.3) | D.taper(b, c, 1.3, 1.6)
        cv.part(m, 3, 4, [(edge(m, -1, -1), 5), (D.disc(c, 1.2), 3)])
        s = F.poly([(-4.4, -2.6), (4.0, -2.6), (4.2, 0.2), (-4.4, 0.8)])
        cv.part(s, 3, 4, [(edge(s, 0, -1), 5), (edge(s, 0, 1), 3)])


def cargo(sk, cv):
    """Straight wide legs, a big flapped pocket standing off the side of the near one."""
    for l in legs(sk, cv):
        l.boot(1.6, 2.0, 1.8, 1.7)
        l.piece(l.tube((0, 2.4), (1, 2.3), (1.5, 2.2)), up=-1 if l.near else 0)
        if l.near:
            l.piece(l.block(1.14, 3.4, 0.4, 1.6, 1.6))
            l.piece(l.block(0.9, 3.8, 0.8, 0.8, 0.6), up=1)
    hips(sk, cv, 0.6)
    belt(sk, cv)


def breeches(sk, cv):
    """Two round puffs over tight stockings and buckled shoes."""
    for l in legs(sk, cv):
        l.boot(1.95, 1.6, 1.6, 1.5, cuff=None)
        l.cv.tone(D.disc(lerp(l.an, l.to, 0.6), 0.9) & (cv.slot == l.slot), 6 if l.near else 4, ch=TRIM)
        l.piece(l.tube((0.9, 1.7), (1.8, 1.4)), TRIM, 1)
        m = l.piece(l.tube((0, 2.4), (0.5, 2.9), (0.8, 2.9)))
        l.tone(D.disc(l.at(0.72, 1.0), 1.5) & m, 5)
        l.piece(l.block(1.28, 1.7, 1.7, 0.5, 0.5), up=-1)
    hips(sk, cv, 0.8)


def riding(sk, cv, flare=4.8):
    """Thighs that flare out behind, tight knees in tall cuffed boots."""
    for l in legs(sk, cv):
        l.boot(1.4, 1.8, 1.7, 1.45, 0.3, up=0, cuff=None)
        wing = D.poly([l.at(0, -2.2), l.at(0.45, -flare), l.at(0.9, -flare), l.at(1.3, -1.5), l.at(0.9), l.at(0)])
        l.piece(l.tube((0, 2.3), (1, 1.9), (1.3, 1.7)) | wing)
        l.tone(l.plate(0.4, 0.96, -0.2, 3), 5)
        l.piece(l.plate(1.36, 1.54, 2.2, 2.2), SECONDARY, 1)
    hips(sk, cv, 0.5)


def sandalled(sk, cv):
    """Tights cut off at the ankle, sandal thongs wound up the shin."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.2), (1, 1.95), (1.85, 1.7)))
        l.sandal(())
        for t in (1.06, 1.5):
            l.tone(D.poly([l.at(t + 0.16, -2.4), l.at(t, 2.4), l.at(t + 0.2, 2.4), l.at(t + 0.36, -2.4)]), 5, TRIM)
    hips(sk, cv, 0.3)


# --- skirts ----------------------------------------------------------------------------------
def kilt(sk, cv):
    """Knee-long, narrow, one broad woven stripe, a sporran in front."""
    for l in legs(sk, cv):
        hose(l)
        l.boot(1.6, 1.95)
    s = Skirt(sk, cv, 1.12, 0.3, drop=0.7, sag=0.2, trail=0.7)
    m = s.draw([(s.fold(0.3, 0.1), 3), (s.fold(0.55, 0.1), 3)])
    cv.tone(s.rim(3) & ~s.rim(1) & m, 5, ch=TRIM)
    with cv.channel(SECONDARY):
        a, b = lerp(s.waist(0.82), s.hem(0.82), 0.5), lerp(s.waist(0.82), s.hem(0.82), 0.74)
        cv.part(D.taper(a, b, 0.9, 1.3), 3, 5)


def long_skirt(sk, cv):
    """A wide bell to the ankles with deep folds."""
    for l in legs(sk, cv):
        l.boot(1.7, 1.7, 1.6, 1.4, cuff=None)
    s = Skirt(sk, cv, 1.68, 1.5, drop=0.6)
    s.draw([(s.fold(0.36, 0.3), 2), (s.fold(0.60, 0.4), 3), (s.fold(0.18, 0.5), 2), (s.panel(0.40, 0.56, 0.5, 2), 5)])


def wrap_skirt(sk, cv):
    """A cloth wrapped once round: the front edge climbs to a knot on the hip, one leg bare."""
    for l in legs(sk, cv):
        l.sandal(())
    s = Skirt(sk, cv, 1.2, 0.7, drop=0.4)
    h, f = s.hem(0.46), s.f
    cutaway = D.poly([lerp(s.waist(0.92), s.hem(0.92), 0.42), h, (h[0], h[1] + 4), (f[0] + 6, f[1] + 4), (f[0] + 6, f[1] - 8),
                      lerp(s.waist(1.1), s.hem(1.1), 0.3)])
    s.mask = R.clean(s.mask & ~cutaway)
    m = s.draw([(s.fold(0.25), 3), (s.fold(0.42), 3)])
    cv.paint((edge(m, 0, 1) | edge(m, 1, 1)) & D.R.dilate(cutaway | R.shift(edge(m, 0, 1), 0, 1)) & (cv.slot == 3), ch=TRIM)
    k = D.torso_frame(sk).p(2.4, 0.4)
    with cv.channel(TRIM):
        cv.part(D.disc(k, 1.3), 3, 5)


def pleated(sk, cv):
    """Short and very wide, knife pleats that open into a zigzag hem."""
    for l in legs(sk, cv):
        hose(l)
        l.boot(1.4, 1.95)
    s = Skirt(sk, cv, 0.9, 2.2, drop=0.6)
    teeth, planes = D.none(), []
    for k, light in ((0.1, 4), (0.36, 5), (0.62, 5), (0.88, 5)):
        teeth |= s.strip(k, 1.4, 1.5, 0.8)[0]
        planes += [(s.panel(k - 0.13, k - 0.02, 0.2, 2.2), 3), (s.panel(k - 0.02, k + 0.1, 0.2, 2.2), light)]
    m = s.draw(planes, teeth)
    cv.tone(edge(m, 0, 1), 5, ch=TRIM)


def mender_skirt(sk, cv):
    """Two tiers: a short overskirt on a straight long one, a broad band at the hem."""
    for l in legs(sk, cv):
        l.boot(1.8, 1.7, 1.6, 1.4, cuff=None)
    s = Skirt(sk, cv, 1.72, 0.5, drop=0.5, trail=0.8)
    m = s.draw([(s.fold(0.42, 0.5), 3)])
    cv.tone(s.rim(2) & m, 5, ch=TRIM)
    o = Skirt(sk, cv, 1.0, 1.5, drop=0.6, sag=1.2, trail=0.9)
    o.draw([(o.fold(0.4, 0.3), 3), (o.rim(), 5)])


# --- plates and work clothes -------------------------------------------------------------------
def kneepads(sk, cv):
    """Round padded knee cups as big as fists, a pouch at the back."""
    for l in legs(sk, cv):
        l.boot(1.6, 2.0, 1.8, 1.7)
        l.piece(l.tube((0, 2.4), (1, 2.0), (1.6, 1.95)))
        l.tone(l.plate(1.0, 1.2, 3, 3), 2, TRIM)
        c = l.at(1.02, 1.1)
        l.piece(D.disc(c, 2.5, 2.3), TRIM, 1)
        l.tone(D.disc(l.at(1.02, 1.5), 1.2), 6 if l.near else 5, TRIM)
    hips(sk, cv)
    hip_pouch(sk, cv)


def waders(sk, cv):
    """Rubber tubes over the knee: straight, wide, big round toes, a thick rolled top."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.4), (0.8, 2.2)))
        l.boot(0.75, 2.5, 2.2, 1.9, 0.3, up=0, cuff=None)
        l.tone(l.plate(1.3, 1.9, -0.4, 0.8), 6 if l.near else 5, SECONDARY)
        l.piece(l.plate(0.74, 0.95, 3.2, 3.2), SECONDARY, 1)
    hips(sk, cv, 0.5)
    belt(sk, cv)


def patched(sk, cv):
    """Baggy hand-me-downs: the near leg rolled high, the far one ragged; big sewn patches."""
    for l in legs(sk, cv):
        l.boot(1.6, 1.8, 1.7, 1.6, cuff=None)
        if l.near:
            l.piece(l.tube((0, 2.5), (1, 2.5)))
            l.piece(l.block(1.42, 3.0, 3.0, 0.7, 0.6), up=1)
        else:
            l.piece(l.tube((0, 2.5), (1, 2.6), (1.4, 2.4)) | D.taper(l.at(1.4, -1.4), l.at(1.9, -1.8), 1.1, 0.5))
        m = l.piece(l.block(0.92, 0.6, 2.4, 1.6, 1.0), SECONDARY)
        l.tone(m, 5, SECONDARY)
    hips(sk, cv, 0.6)
    hip_pouch(sk, cv)


def checked(sk, cv):
    """Straight wide kitchen trousers with a bold check, over clogs."""
    for l in legs(sk, cv):
        l.boot(1.9, 1.7, 1.8, 1.75, cuff=None)
        m = l.piece(l.tube((0, 2.5), (1, 2.4), (1.75, 2.35)))
        l.tone(l.check() & m, 5, TRIM)
    hips(sk, cv, 0.5)


def acrobat(sk, cv):
    """Skin tights with a lozenge on each shin, stirrups over bare feet."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.1), (1, 1.8), (1.95, 1.5)))
        l.tone(D.poly([l.at(0.72), l.at(1.2, 2.2), l.at(1.68), l.at(1.2, -2.2)]), 5, TRIM)
    hips(sk, cv, 0.2)
    belt(sk, cv)


def warden(sk, cv):
    """Overlapping lames from the belt to a pointed toe, a peaked knee."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.3), (1, 2.1), (1.3, 1.9)))
        l.boot(1.25, 2.0, 1.75, 1.1, 1.3, cuff=None)
        l.tone(l.plate(1.62, 1.78, 3, 3), 5, SECONDARY)
        l.piece(l.plate(0.1, 0.8, 2.4, 2.6, 3.0, 3.0), TRIM, 0)
        m = l.block(1.0, 2.2, 2.2, 1.0, 1.6)
        l.piece(m | D.poly([l.at(0.8, 1.5), l.at(0.96, 4.6), l.at(1.24, 1.5)]), TRIM, 1)
    hips(sk, cv, 0.6)
    belt(sk, cv)


def lamplighter(sk, cv):
    """Bucket-top boots with a big buckled strap, a piped trouser seam."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.4), (1, 2.0), (1.2, 1.9)))
        l.tone(l.plate(0.1, 0.96, 0.4, 0.8), 5, TRIM)
        m = l.boot(1.2, 1.9, 1.75, 1.6, 0.3, up=0, cuff=None)
        l.tone(l.plate(1.66, 1.84, 3, 3) & m, 4, TRIM)
        l.tone(l.plate(1.52, 1.86, -0.2, 1.4) & m, 6, TRIM)
        l.piece(l.plate(1.04, 1.4, 3.3, 3.3, 2.4, 2.4), SECONDARY, 1)
    hips(sk, cv, 0.5)


def runners(sk, cv):
    """Tight running legs, thick-soled shoes with a glowing feathered wing at the heel."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.1), (1, 1.75), (1.85, 1.5)))
        l.tone(l.plate(0.1, 0.96, 0.9, -0.1) | l.plate(1.0, 1.75, 0.9, -0.1), 5, TRIM)
        l.boot(1.85, 1.75, 1.8, 1.7, 0.4, up=0, cuff=None)
        w = D.none()
        for t, q, b in ((1.78, 1.25, 4.4), (1.95, 1.7, 4.0)):
            w |= D.taper(l.at(t, -1.0), l.at(q, -b), 1.0, 0.55)
        l.piece(w, TRIM, 1, glow=True)
    hips(sk, cv, 0.2)


# --- the themed sets ---------------------------------------------------------------------------
def mossbound(sk, cv):
    """Shins of twisted root that claw the ground, moss hanging over the knee, glowing buds."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.3), (1, 2.1), (2, 1.8)), up=-1)
        l.piece(D.taper(l.an, l.to, 1.9, 1.2) | D.taper(l.an, l.at(2.0, -3.2), 1.4, 0.6), SECONDARY, -1)
        l.piece(D.taper(l.at(1.1, 1.6), l.at(1.9, -0.9), 1.2, 1.5), SECONDARY)
        m = l.tube((0.55, 2.6), (0.98, 2.4))
        for t, o in ((1.55, -2.2), (1.3, 0.2)):
            m |= D.taper(l.at(0.95, o), l.at(t, o), 1.2, 0.6)
        l.piece(m)
        l.piece(D.disc(l.at(1.05, 2.3), 1.6), TRIM, 1, glow=True)
        l.tone(l.plate(1.56, 1.84, 0.9, 0.9), 5, TRIM, glow=True)
    hips(sk, cv, 0.5)


def geode(sk, cv):
    """Tall stone boots split open by big glowing crystals that jut forward from the near knee, back from the far calf."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.3), (1, 2.0), (1.2, 1.9)))
        l.boot(1.05, 2.3, 2.0, 1.6, up=0, cuff=None)
        for t, o, q, b, w in ((1.3, -0.4, 0.95, 5.0, 1.6) if l.near else (1.4, 0.4, 0.9, -4.4, 1.5),):
            p, e = l.at(t, o), l.at(q, b)
            d = unit(e[0] - p[0], e[1] - p[1])
            n = (-d[1] * w, d[0] * w) if b < 0 else (d[1] * w, -d[0] * w)
            k = lerp(p, e, 0.5)
            m = D.poly([(p[0] + n[0], p[1] + n[1]), (k[0] + n[0], k[1] + n[1]), e, (k[0] - n[0], k[1] - n[1]), (p[0] - n[0], p[1] - n[1])])
            lit = D.poly([p, e, (e[0] + n[0] * 3, e[1] + n[1] * 3), (p[0] + n[0] * 3, p[1] + n[1] * 3)])
            l.piece(m, TRIM, 0, [(m, 4), (lit, 6)], glow=True)
    hips(sk, cv, 0.5)


def cinderforged(sk, cv):
    """Soot-dark work legs with a square furnace door on each knee, fire behind it."""
    for l in legs(sk, cv):
        l.boot(1.55, 2.3, 2.0, 2.0, 0.2)
        l.piece(l.tube((0, 2.5), (1, 2.3), (1.45, 2.2)))
        l.piece(l.block(1.06, 2.0, 3.2, 2.6, 2.6), TRIM, -1)
        cv.tone(l.block(1.06, 0.4, 2.0, 1.5, 1.5) & (cv.slot == l.slot), 5, ch=TRIM, glow=True)
        cv.tone(l.block(1.06, 0.4, 2.0, 1.5, -0.4) & (cv.slot == l.slot), 6, ch=TRIM, glow=True)
    hips(sk, cv, 0.6)
    belt(sk, cv)


def colossus(sk, cv):
    """Pillar legs: huge square boots, a lantern window in each knee slab."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.4), (1, 2.2), (1.3, 2.2)))
        l.piece(l.plate(0.0, 0.7, 2.6, 2.8, 2.8, 3.0), TRIM, -1)
        l.piece(D.taper(l.an, l.to, 2.4, 2.1), SECONDARY, -1)
        l.piece(l.plate(1.3, 1.9, 2.6, 2.6, 3.2, 3.0), SECONDARY)
        l.piece(l.block(1.1, 2.6, 3.2, 2.2, 1.4), TRIM, 0)
        cv.tone(l.block(1.1, 0.0, 2.0, 1.2, 0.8) & (cv.slot == l.slot), 6, ch=TRIM, glow=True)
        l.piece(l.block(1.5, 3.3, 3.3, 0.6, 0.5), SECONDARY, 1)
    hips(sk, cv, 0.8)
    belt(sk, cv)


def wraith(sk, cv):
    """Burnt cloth in long pointed shreds, still glowing where the fire eats them."""
    for l in legs(sk, cv):
        l.piece(l.tube((0, 2.1), (1, 1.75), (1.85, 1.5)), up=-2)
    s = Skirt(sk, cv, 1.12, 0.9, drop=0.2)
    extra, tips = D.none(), []
    for k, n, r in ((0.02, 4.6, 1.5), (0.3, 2.4, 1.3), (0.55, 4.4, 1.5), (0.78, 2.0, 1.2), (0.98, 3.8, 1.4)):
        a, b = s.strip(k, n, r, 0.6)
        extra |= a
        tips.append(b)
    m = s.draw([(s.fold(0.3, 0.3), 2), (s.fold(0.66, 0.4), 3)], extra)
    for b in tips:
        cv.tone((b | R.shift(b, 0, -1)) & m, 5, ch=TRIM, glow=True)
        cv.tone(b & edge(m, 0, 1), 6, ch=TRIM, glow=True)


def windwarden(sk, cv):
    """A wrap cut to one long wind-blown point behind, wing-topped boots, a glowing prayer charm."""
    for l in legs(sk, cv):
        hose(l, -1, 1.9, 1.3)
        l.boot(1.25, 2.0, 1.75, 1.3, 0.6, cuff=None)
        l.piece(D.poly([l.at(1.5, 2.2), l.at(1.15, 2.4), l.at(0.85, -4.0), l.at(1.5, -2.0)]), SECONDARY, 1)
    s = Skirt(sk, cv, 0.85, 0.8, drop=0.2)
    tail = s.strip(0.02, 5.8, 2.4, 0.5, 1.5)[0] | s.strip(0.3, 1.8, 2.0, 0.8)[0]
    m = s.draw([(s.fold(0.3, 0.2), 3)], tail)
    e = edge(m, 0, 1)
    cv.tone(e | R.shift(e, 0, -1), 5, ch=TRIM)
    c = lerp(s.waist(0.62), s.hem(0.62), 1.05)
    c = (c[0], min(43.0, c[1]))
    with cv.channel(TRIM, glow=True):
        cv.part(D.poly([(c[0], c[1] - 1.8), (c[0] + 1.6, c[1]), (c[0], c[1] + 2.6), (c[0] - 1.6, c[1])]), 3, 6)


def undertow(sk, cv):
    """Drowned cloth that ends in soft fin lobes and long feelers, each with a cold light."""
    for l in legs(sk, cv):
        hose(l, -2, 1.75, 1.8)
        l.sandal(())
    s = Skirt(sk, cv, 1.1, 1.7, drop=0.4, sag=0.8, trail=1.2)
    extra, lights = D.none(), []
    for k, n, r, c in ((0.04, 4.6, 1.3, 2.2), (0.36, 3.6, 1.2, 1.4), (0.64, 3.8, 1.2, 1.0), (0.94, 3.0, 1.2, -0.8)):
        a, b = s.strip(k, n, r, 1.1, c, 0.7)
        extra |= a
        lights.append(b)
    m = s.draw([(s.fold(0.2, 0.2), 3), (s.fold(0.5, 0.2), 3), (s.fold(0.8, 0.3), 4)], extra)
    for b in lights:
        cv.tone(b & m, 6, ch=TRIM, glow=True)


# (name, draw, what may be bare: "thigh shin foot")
BOTTOM = [
    ("Trousers & Boots", trousers, ""), ("Shorts & Tall Boots", shorts, "thigh"), ("Kilt", kilt, ""),
    ("Wrapped Trousers", wrapped, ""), ("Greaves", greaves, ""), ("Long Skirt", long_skirt, ""),
    ("Leggings", leggings, ""), ("Sash Pants", sash_pants, ""), ("Cargo Trousers", cargo, ""),
    ("Wrap Skirt", wrap_skirt, "thigh shin foot"), ("Puffed Breeches", breeches, ""), ("Pleated Skirt", pleated, ""),
    ("Riding Trousers", riding, ""), ("Sandalled Leggings", sandalled, "foot"), ("Mossbound Leggings", mossbound, ""),
    ("Geode Greaves", geode, ""), ("Cinderforged Trousers", cinderforged, ""), ("Colossus Greaves", colossus, ""),
    ("Wraith Tatters", wraith, "foot"), ("Delver's Knee-pads", kneepads, ""), ("Angler's Waders", waders, ""),
    ("Scrounger's Patched Trousers", patched, ""), ("Checked Kitchen Trousers", checked, ""),
    ("Warden Legplates", warden, ""), ("Mender's Long Skirt", mender_skirt, ""), ("Lamplighter Boots", lamplighter, ""),
    ("Stride Runners", runners, ""), ("Acrobat's Tights", acrobat, "foot"), ("Windwarden Leggings", windwarden, ""),
    ("Undertow Tatters", undertow, "foot"),
]
