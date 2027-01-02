"""Melee arcs: one sheet per kind of weapon, all friendly shapes (fx_kit.py).

Every blow is drawn once, facing right, in "blow space": u = distance in front of the attacker's chest,
v = across the blow, the weapon travelling from -v to +v. `aim` turns the finished frame: up and down
blows run from the front over (or under) the attacker to the back, like the body poses do.

Frames: 0 the sweep starts and already reaches out, 1 the full arc, 2 its trailing half, smeared,
3 thin broken remains. Heavy blows reach 1.35 times as far and carry a second, golden rim.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import GOLD, TEAL, VIOLET, Spr
from redraw.fx_kit import DUST, ROSE, SMEAR, STEELY, WIND, a, glint, mote

R = kit.R
HEAVY = 1.35
PALE = WIND[4]                  # the light body tone: just under the near-white limit
# near edge, length per reach, middle and half width of the hit box (blow space)
BOX = {"side": (2, 30, -2, 12), "up": (12, 30, 0, 15), "down": (12, 28, 0, 13)}
ROWS = ("side", "up", "down")
# part of the sweep that is drawn (from, to), thickness, where it is thickest
KEYS = ((0.0, 0.60, 0.85, 0.80), (0.0, 1.0, 1.0, 0.62), (0.42, 1.0, 0.62, 0.62))


def aim(s, row):
    """The blow-space frame turned to its row (a lossless quarter turn)."""
    if row == "up":
        s.rgba = np.rot90(s.rgba, 1)[:, ::-1].copy()
    elif row == "down":
        s.rgba = np.rot90(s.rgba, -1).copy()
    return s


class Sweep:
    """The path of a weapon's edge: part of an ellipse whose front touches the end of the hit box."""

    def __init__(self, s, row, k, wide=5, a0=-112, a1=92, back=8):
        near, per, self.mid, half = BOX[row]
        self.s, self.o = s, s.w // 2
        self.far = min(near + per * k, self.o - 1)
        self.cu = max(near, back) + (self.far - max(near, back)) * 0.2      # middle of the ellipse
        self.ru, self.rv = self.far - self.cu, half + wide
        while row == "side" and self.cu + self.ru * kit.cos(np.radians(a0)) < back + 1:       # not across the body
            a0 += 2
        self.a0, self.a1 = a0, a1

    def at(self, t, depth=0.0):
        """Point at t (0 start .. 1 end of the sweep), `depth` px inside the edge."""
        c, d = kit.polar(0, 0, 1, self.a0 + (self.a1 - self.a0) * t)
        return (self.o + self.cu + (self.ru - depth) * c, self.o + self.mid + (self.rv - depth) * d)

    def beside(self, t, depth, ahead):
        """Point at t, `depth` px inside the edge and `ahead` px further along the way of the weapon."""
        (x0, y0), (x1, y1) = self.at(t - 0.01), self.at(t + 0.01)
        n = max(float(np.hypot(x1 - x0, y1 - y0)), 1e-6)
        dx, dy = (x1 - x0) / n, (y1 - y0) / n
        x, y = self.at(t)
        return x + dx * ahead - dy * depth, y + dy * ahead + dx * depth

    def band(self, t0, t1, outer, inner, n=48):
        """Mask between two depths, each a function of the place 0..1 along the band."""
        us = [i / n for i in range(n + 1)]
        ts = [t0 + (t1 - t0) * u for u in us]
        return self.s.poly([self.at(t, outer(u)) for t, u in zip(ts, us)]
                           + [self.at(t, inner(u)) for t, u in zip(reversed(ts), reversed(us))])

    def line(self, t0, t1, depth, thick, lead=0.6):
        """A tapered line that runs along the sweep at a depth."""
        w = swell(lead, 0.7, 0.8)
        return self.band(t0, t1, lambda u: depth, lambda u: depth + 0.6 + (thick - 0.6) * w(u))


def swell(lead, p=0.8, q=0.7):
    """Thickness 0..1 along a stroke: grows to `lead`, then tapers."""
    return lambda u: max(0.0, min(1.0, (u / lead) if u < lead else (1 - u) / (1 - lead))) ** (p if u < lead else q)


def crescent(w, f, thick, tint, shape=None, core=0.42):
    """Frames 0-2 of a bladed sweep: dark inner edge in the class colour, steel body, pale edge."""
    s = w.s
    t0, t1, k, lead = KEYS[f]
    p = shape or swell(lead)
    n = thick * k
    s.put(w.band(t0, t1, lambda u: 0, lambda u: n * p(u) * 1.25 + 0.6), a(tint[2], SMEAR) if f == 2 else tint[2])
    if f == 2:
        s.put(w.band(t0 + 0.06, t1, lambda u: 0, lambda u: n * p(u) * 0.8 + 0.4), STEELY[2])
        s.put(w.band(t0 + 0.2, t1 - 0.03, lambda u: 0, lambda u: n * p(u) * 0.5 + 0.3), STEELY[3])
        return
    s.put(w.band(t0 + 0.02, t1, lambda u: 0, lambda u: n * p(u) + 0.3), STEELY[3])
    s.put(w.band(t0 + 0.12, t1 - 0.01, lambda u: 0, lambda u: n * p(u) * 0.7), PALE)
    s.put(w.band(t0 + (t1 - t0) * 0.35, t1 - 0.03, lambda u: 0.9, lambda u: 0.9 + n * p(u) * core), STEELY[5])


def remains(w, parts, ramp=STEELY):
    """Frame 3: a few thin pieces of the edge, drifting apart. parts: (from, to, depth, thickness, tone)."""
    for t0, t1, depth, thick, tone in parts:
        w.s.put(w.line(t0, t1, depth, thick, 0.5), ramp[tone])


BROKEN = ((0.46, 0.63, 0.0, 2.2, 3), (0.68, 0.80, 1.5, 2.4, 2), (0.84, 0.97, 0.6, 2.0, 3))


def rim(w, f):
    """The heavy blow's golden second edge, a pixel outside the blade's own."""
    t0, t1, k, _ = KEYS[f] if f < 3 else (0.5, 0.74, 0.7, 0)
    w.s.put(w.line(t0 + 0.08, t1 - 0.02, 0, 3 * (k if f != 2 else 0.8), 0.7), GOLD[4] if f < 2 else GOLD[3])


# --- the weapons -----------------------------------------------------------------------------
def palm(w, f, heavy):
    """A bare hand: short and soft, one faint trail inside."""
    s = w.s
    if f == 3:
        remains(w, ((0.48, 0.66, 1, 2.6, 3), (0.74, 0.92, 1, 2.6, 3)), DUST)
        return
    t0, t1, k, lead = KEYS[f]
    s.put(w.line(t0 + 0.18, t1 - 0.16, 7.5, 2.6 * k, 0.7), a(DUST[3], SMEAR))
    s.put(w.line(t0, t1, 0, 5.5 * k, 0.6), a(DUST[3], SMEAR) if f == 2 else DUST[3])
    s.put(w.line(t0 + 0.14, t1 - 0.05, 0, 3.6 * k, 0.6), DUST[4 if f == 2 else 5])


def short_blade(w, f, heavy):
    if f == 3:
        remains(w, BROKEN)
    else:
        crescent(w, f, 7.5, STEELY)


def long_blade(w, f, heavy):
    """Wide and slender, two lines streaming after it."""
    if f == 3:
        remains(w, BROKEN + ((0.52, 0.72, 8, 1.9, 2),))
        return
    crescent(w, f, 6.5, STEELY)
    for t0, t1, depth, tone in (((0.05, 0.50, 8, 3), (0.14, 0.42, 12, 2)), ((0.06, 0.80, 9.5, 3), (0.12, 0.62, 13.5,
                                                                                                   2)),
                                ((0.45, 0.88, 8, 2), (0.42, 0.70, 12, 1)))[f]:
        w.s.put(w.line(t0, t1, depth, 2.3, 0.6), STEELY[tone])


CHUNK = ("..##.", ".####", "#####", "xx##.", ".xx..")
CRUMB = (".##", "###", "xx.")


def chunks(s, spots):
    """Stone bits knocked loose: (x, y, big)."""
    for x, y, big in spots:
        art = CHUNK if big else CRUMB
        s.stamp(art, round(x) - len(art) // 2, round(y) - len(art) // 2, {"#": DUST[4], "x": DUST[2]})


def hammer(w, f, heavy):
    """A blunt mass: as thick at its end as in the middle, the square head in front, stone flying off."""
    s = w.s
    blunt = lambda u: min(1.0, u / 0.6) ** 0.75
    if f == 3:
        remains(w, ((0.55, 0.72, 2, 3.4, 2), (0.78, 0.92, 4, 3.4, 2)), DUST)
        chunks(s, [(*w.at(0.98, 1), False), (*w.at(0.70, 9), False)])
        return
    t0, t1, k = ((0, 0.62, 0.95), (0, 0.94, 1), (0.5, 0.94, 0.7))[f]
    n = 12 * k
    if f == 2:
        s.put(w.band(t0, t1, lambda u: 0, lambda u: n * blunt(u)), a(DUST[2], SMEAR))
        s.put(w.band(t0 + 0.1, t1, lambda u: 0, lambda u: n * 0.6 * blunt(u)), DUST[3])
        chunks(s, [(*w.at(1.02, 3), True), (*w.at(0.86, 13), False), (*w.at(0.62, 11), False)])
        return
    s.put(w.band(t0, t1, lambda u: 0, lambda u: n * blunt(u)), DUST[2])
    s.put(w.band(t0 + 0.04, t1, lambda u: 0, lambda u: n * 0.78 * blunt(u)), DUST[3])
    s.put(w.band(t0 + 0.12, t1, lambda u: 0, lambda u: n * 0.52 * blunt(u)), DUST[5])
    head = lambda b0, b1, d0, d1: s.poly([w.beside(t1, d0, b0), w.beside(t1, d0, b1), w.beside(t1, d1, b1),
                                          w.beside(t1, d1, b0)])
    s.put(head(-7, 1.6, 0, n + 3), STEELY[1])                        # the square head itself
    s.put(head(-6, 1.6, 1, n + 2), STEELY[3])
    s.put(head(-2, 1.6, 0, n + 3), STEELY[5])
    if f == 1:
        chunks(s, [(*w.beside(t1, 2, 6), False), (*w.beside(t1, 21, -4), True)])


def spear(w, f, heavy):
    """A thrust: a long lance of light, a bow wave where the point stops."""
    s, o, m = w.s, w.o, w.o + w.mid
    far = w.far
    near = 9 if w.mid else 16
    L = far - near
    X = lambda q: o + near + L * q

    def lance(q0, q1, half, belly=0.72):
        b = q0 + (q1 - q0) * belly
        edge = [(X(q0), 0.4), (X(q0 + (b - q0) * 0.5), half * 0.62), (X(b), half),
                (X(b + (q1 - b) * 0.5), half * 0.72), (X(q1), 0.5)]
        edge = kit.spline(edge, False)
        return s.poly([(x, m - v) for x, v in edge] + [(x, m + v) for x, v in edge[::-1]])

    def wave(q, size, thick, col):
        """Two wings swept back from the point."""
        for d in (-1, 1):
            s.put(s.poly(kit.spline([(X(q), m), (X(q) - size * 0.35, m + d * size * 0.6),
                                     (X(q) - size * 1.15, m + d * size)], False)
                         + kit.spline([(X(q) - size * 1.15, m + d * size),
                                       (X(q) - size * 0.4 - thick, m + d * size * 0.45),
                                       (X(q) - thick * 1.6, m)], False)), col)

    bow = GOLD if heavy else STEELY                     # the heavy blow's second edge is its bow wave
    if f == 0:
        if heavy:
            wave(0.88, 9, 2.6, GOLD[4])
        s.put(lance(0, 0.86, 4.6), STEELY[2])
        s.put(lance(0.12, 0.86, 3.2), STEELY[3])
        s.put(lance(0.35, 0.86, 2), STEELY[5])
    elif f == 1:
        wave(0.93, 11.5, 3, STEELY[2])
        wave(0.99, 10, 2.8, bow[4 if heavy else 3])
        s.put(lance(0, 1, 5.4, 0.78), STEELY[2])
        s.put(lance(0.08, 1, 4, 0.78), STEELY[3])
        s.put(lance(0.25, 1, 2.8, 0.78), PALE)
        s.put(lance(0.45, 1, 1.7, 0.75), STEELY[5])
    elif f == 2:
        wave(0.98, 13, 2.6, bow[3 if heavy else 2])
        s.put(lance(0.2, 0.92, 3.6, 0.7), a(STEELY[2], SMEAR))
        s.put(lance(0.42, 0.95, 2.2, 0.7), STEELY[3])
        for d in (-1, 1):
            s.put(s.rect(X(0.12), m + d * 6, X(0.42), m + d * 6 + 1), a(STEELY[2], SMEAR))
    else:
        for q0, q1, dy, tone in ((0.34, 0.52, 0, 2), (0.62, 0.84, -1, 3), (0.90, 0.98, 0, 3)):
            s.put(lance(q0, q1, 1.7, 0.6), STEELY[tone])
        for d in (-1, 1):
            s.put(s.rect(X(0.80), m + d * 12, X(0.80) + 4, m + d * 12 + 1), STEELY[2])


def dagger(w, f, heavy):
    """A stab: a needle of light, gone before one has seen it. A charged one is two cuts that cross."""
    if heavy:
        crossed(w, f)
        return
    s, m = w.s, w.o + w.mid
    near = 8 if w.mid else 14
    L = w.far - near
    X = lambda q: w.o + near + L * q

    def needle(q0, q1, half, dy=0):
        edge = kit.spline([(X(q0), 0.3), (X(q0 + (q1 - q0) * 0.66), half), (X(q1), 0.4)], False)
        return s.poly([(x, m + dy - v) for x, v in edge] + [(x, m + dy + v) for x, v in edge[::-1]])

    def burst(q, size, col):
        """Two short strokes swept back from where the point stops."""
        for d in (-1, 1):
            s.put(s.poly([(X(q), m + d * 2), (X(q) - size, m + d * (2 + size * 0.9)), (X(q) - size - 2.5, m + d * (2 + size * 0.9)),
                          (X(q) - 3.5, m + d * 2)]), col)

    if f == 0:
        s.put(needle(0, 0.9, 3.8), TEAL[3])
        s.put(needle(0.2, 0.9, 1.9), STEELY[5])
    elif f == 1:
        burst(0.94, 9, TEAL[3])
        s.put(needle(0, 1, 4.4), TEAL[3])
        s.put(needle(0.15, 1, 2.8), PALE)
        s.put(needle(0.35, 1, 1.5), STEELY[5])
    elif f == 2:
        burst(0.97, 11, TEAL[2])
        s.put(needle(0.35, 0.98, 2.6), a(TEAL[2], SMEAR))
        s.put(needle(0.5, 1, 1.5), STEELY[3])
    else:
        s.put(needle(0.55, 0.72, 1.4), TEAL[2])
        s.put(needle(0.8, 0.96, 1.4), STEELY[3])


def crossed(w, f):
    """Two quick thin cuts that cross, each with a golden second edge."""
    s, o = w.s, w.o
    near = 9 if w.mid else 13
    top, low = w.mid - w.rv, w.mid + w.rv
    P = lambda q, v: (o + near + (w.far - near) * q, o + v)

    def cut(p0, p1, bend, thick, col, u0=0.0, u1=1.0):
        """A curved stroke from p0 to p1, thickest past the middle; `bend` pushes its middle forwards."""
        def at(u):
            return p0[0] + (p1[0] - p0[0]) * u + bend * 4 * u * (1 - u), p0[1] + (p1[1] - p0[1]) * u
        width = swell(0.62, 0.9, 0.9)
        us = [u0 + (u1 - u0) * i / 24 for i in range(25)]
        back = [(at(u)[0] - thick * width((u - u0) / (u1 - u0)) - 0.3, at(u)[1]) for u in us]
        s.put(s.poly([at(u) for u in us] + back[::-1]), col)

    one = (P(0.0, top), P(0.94, low - 2), (w.far - near) * 0.12)
    two = (P(0.0, low), P(0.98, top + 2), (w.far - near) * 0.12)
    if f < 3:                                           # golden second edge in front of the later cut
        cut(*[(x + 3, y) for x, y in (one if f == 0 else two)[:2]],
            two[2], 2.6, GOLD[4 if f < 2 else 3], 0.3, 0.86)
    if f == 0:
        cut(*one, 5.5, TEAL[3], 0.05, 0.95)
        cut(*one, 3.4, STEELY[5], 0.15, 0.93)
    elif f == 1:
        cut(*one, 5, TEAL[3], 0.06, 0.97)
        cut(*one, 3, PALE, 0.1, 0.96)
        cut(*two, 5.5, TEAL[3], 0.06, 0.99)
        cut(*two, 3.2, STEELY[5], 0.1, 0.97)
    elif f == 2:
        cut(*one, 3, a(TEAL[2], SMEAR), 0.35, 1)
        cut(*two, 4, TEAL[2], 0.3, 1)
        cut(*two, 2.4, STEELY[3], 0.45, 1)
    else:
        cut(*one, 2.4, TEAL[2], 0.7, 0.98)
        cut(*two, 2.6, TEAL[3], 0.5, 0.70)
        cut(*two, 2.6, STEELY[3], 0.80, 0.98)


def axe(w, f, heavy):
    """A deep belly and a hooked leading horn, like the bit of the axe itself."""
    if f == 3:
        remains(w, ((0.48, 0.66, 1, 3.4, 2), (0.72, 0.84, 3, 3, 2), (0.86, 0.98, 0, 2.4, 3)))
        w.s.put(w.line(0.60, 0.74, 8, 2.4), ROSE[3])
        return
    t0, t1, k, _ = KEYS[f]
    n = 13 * k
    s = w.s
    belly = swell(0.66, 1.3, 0.5)
    hook = w.band(t1 - 0.17, t1 - 0.02, lambda u: 0.4 * n * u ** 2, lambda u: n * (0.8 + 0.7 * u ** 2))
    tones = ((ROSE[3], 1.0), (STEELY[3], 0.80), (PALE, 0.55), (STEELY[5], 0.32)) if f < 2 else \
        ((a(ROSE[2], SMEAR), 1.1), (STEELY[2], 0.75), (STEELY[3], 0.45))
    s.put(hook | w.band(t0, t1, lambda u: 0, lambda u: n * tones[0][1] * belly(u) + 0.4), tones[0][0])
    s.put(R.erode(hook), tones[1][0])
    for i, (col, q) in enumerate(tones[1:], 1):
        s.put(w.band(t0 + 0.05 * i, t1 - 0.015 * i, lambda u: 0, lambda u: n * q * belly(u) + 0.4), col)


def staff(w, f, heavy):
    """A round ribbon that turns over once on its way, golden glints at its end."""
    s = w.s
    if f == 3:
        remains(w, ((0.50, 0.64, 2, 2.6, 2), (0.70, 0.86, 1, 2.6, 3)))
        glint(s, *w.at(0.97, 4), 1)
        mote(s, *w.at(0.62, 9), GOLD, 3)
        return
    t0, t1 = ((0, 0.62), (0, 1), (0.45, 1))[f]
    turn = t0 + (t1 - t0) * (0.42 if f < 2 else 0.3)
    width = 8 * (1, 1, 0.75)[f]
    belly = swell(0.55, 0.7, 0.7)
    face = lambda k: ((lambda u: 4.5 - width / 2 * k * belly(u)), (lambda u: 4.5 + width / 2 * k * belly(u)))
    s.put(w.band(t0, turn + 0.03, *face(0.75)), STEELY[2] if f < 2 else a(STEELY[2], SMEAR))
    s.put(w.band(t0 + 0.04, turn, *face(0.3)), STEELY[3] if f < 2 else STEELY[2])
    s.put(w.band(turn - 0.02, t1, *face(1.12)), STEELY[2])
    s.put(w.band(turn, t1 - 0.01, *face(0.95)), STEELY[3])
    if f < 2:
        s.put(w.band(turn + 0.05, t1 - 0.03, *face(0.5)), STEELY[5])
        glint(s, *w.at(t1 - 0.02, 5), 3 + (f == 1))
        glint(s, *w.at(t1 - 0.17, 12), 1)
    else:
        glint(s, *w.at(0.98, 4), 2)
        mote(s, *w.at(0.76, 12), GOLD, 4)


def scythe(w, f, heavy):
    """A long thin sickle: its end curls back towards the reaper, a violet echo follows inside."""
    s = w.s
    curl = lambda u: 11 * max(0.0, (u - 0.72) / 0.28) ** 1.8
    if f == 3:
        remains(w, ((0.46, 0.64, 0, 2.2, 3), (0.70, 0.84, 1, 2.2, 2)))
        s.put(w.line(0.56, 0.78, 8, 2, 0.5), VIOLET[3])
        return
    t0, t1, k, _ = KEYS[f]
    body = swell(0.66, 0.9, 0.75)
    n = 7 * k
    for i, (col, q) in enumerate(((VIOLET[3], 1.2), (STEELY[3], 0.85), (STEELY[5], 0.5)) if f < 2 else
                                 ((a(VIOLET[3], SMEAR), 1.3), (STEELY[3], 0.6))):
        s.put(w.band(t0 + 0.07 * i, t1, curl, lambda u: curl(u) + n * q * body(u) + 0.5), col)
    s.put(w.line(t0 + 0.12, t1 - 0.22, 10.5, 3 * k, 0.6), VIOLET[4 if f < 2 else 2])


# name: (cell, reach, drawing, path options)
CLASSES = {
    "slash_short_blade": (112, 1.0, short_blade, {}),
    "slash_long_blade": (132, 1.25, long_blade, dict(wide=7)),
    "slash_hammer": (112, 1.0, hammer, dict(a1=80)),
    "slash_spear": (156, 1.55, spear, {}),
    "slash_dagger": (96, 0.8, dagger, dict(wide=4)),
    "slash_axe": (116, 1.05, axe, dict(wide=6)),
    "slash_staff": (140, 1.35, staff, dict(wide=7, a0=-118, a1=100)),
    "slash_scythe": (148, 1.45, scythe, dict(wide=7, a0=-120, a1=104)),
}


def tidy(s, least=4):
    """Drops crumbs under `least` pixels: thin ends of a taper that broke off."""
    left = {(int(x), int(y)) for y, x in zip(*np.nonzero(s.alpha))}
    for start in sorted(left):
        if start not in left:
            continue
        left.discard(start)
        piece = [start]
        for x, y in piece:
            for near in ((x + i, y + j) for j in (-1, 0, 1) for i in (-1, 0, 1)):
                if near in left:
                    left.discard(near)
                    piece.append(near)
        if len(piece) < least:
            s.put(s.px(*piece), (0, 0, 0, 0))
    return s


def sheet(cell, k, blow, path, rows=("", "_heavy")):
    out = {}
    for kind in rows:
        for row in ROWS:
            frames = []
            for f in range(4):
                s = Spr(cell)
                heavy = bool(kind)
                w = Sweep(s, row, k * (HEAVY if heavy else 1), **path)
                if heavy and blow not in (spear, dagger):
                    rim(w, f)
                    w.ru, w.rv = w.ru - 4, w.rv - 4
                blow(w, f, heavy)
                frames.append(aim(tidy(s), row))
            out[row + kind] = frames
    return out


VFX = {"slash_arc": dict(cell=(64, 64), anchor=(32, 32), fps=18, loop=False,
                         note="unarmed swipe; anchor = attacker's chest",
                         draw=lambda: sheet(64, 0.75, palm, dict(wide=3), ("",)))}
VFX.update({n: dict(cell=(c, c), anchor=(c // 2, c // 2), fps=18, loop=False, note="anchor = attacker's chest",
                    draw=lambda c=c, k=k, b=b, p=p: sheet(c, k, b, p)) for n, (c, k, b, p) in CLASSES.items()})
