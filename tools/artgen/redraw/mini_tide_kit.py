"""What the mini-bosses and rare foes of the Slackwater share: ramps, doors in perspective, smears,
the staged end of a death. The painter is `Q` of redraw/tide_foes.py; only the exact drowned-light
tones (`T.LIGHT`) go into the glow overlay."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from . import pixels
from . import tide_foes as T
from .tide_foes import L_C, L_D, L_M, L_W, Q, ramp

OUT = T.OUT
SALT = ramp("2a2044", "4e4470", "8580a6", "b9bbcb", "e6e6de", "fffdf0")      # salt crystal: lilac in the shade
MOURN = ramp("150f26", "241b3c", "3a2e58", "584a78", "7f7098", "b0a2ba")     # the widow's cloth under the crust
CANVAS = ramp("2c1a2c", "54393f", "866450", "b5946c", "d9c092", "f3e4ba")    # tarred sailcloth of the diving suit
LEAD = ramp("171329", "2c2a48", "474967", "6d728b", "9da4b0", "d3d9d2")      # soles and gloves
OAK = ramp("1c1322", "38242f", "5c3c3a", "86604a", "b18a62", "dcbf8c")       # wet timber: lock gates, hull
PAINT = ramp("2a1030", "561c3a", "8e2f40", "c4503f", "e8865a", "f9c08a")     # coral ship's paint
WEED = ramp("0f2430", "1c4438", "2f6b3e", "58943f", "93c050", "c8dc78")      # what grows on timber


def loc(o, deg=0.0, s=1.0):
    """(u right, v up) around `o`, turned clockwise by deg -> sheet point."""
    a = math.radians(deg)
    c, k = K.cos(a) * s, K.sin(a) * s
    return lambda u, v: (o[0] + c * u + k * v, o[1] + k * u - c * v)


def quad(p, tl, tr, br, bl):
    """A flat panel in perspective: (mask, u 0..1 across, v 0..1 down)."""
    a = np.array([[0, 0, 1, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 1, 0, 0],
                  [1, 0, 1, 0, 0, 0, -tr[0], 0], [0, 0, 0, 1, 0, 1, -tr[1], 0],
                  [1, 1, 1, 0, 0, 0, -br[0], -br[0]], [0, 0, 0, 1, 1, 1, -br[1], -br[1]],
                  [0, 1, 1, 0, 0, 0, 0, -bl[0]], [0, 0, 0, 0, 1, 1, 0, -bl[1]]], float)
    b = np.array([tl[0], tl[1], tr[0], tr[1], br[0], br[1], bl[0], bl[1]], float)
    h = np.append(np.linalg.solve(a, b), 1.0).reshape(3, 3)
    g = np.linalg.inv(h)
    X, Y = R.grid(p.w, p.h)
    w = g[2, 0] * X + g[2, 1] * Y + g[2, 2]
    u = np.round((g[0, 0] * X + g[0, 1] * Y + g[0, 2]) / w, 6)
    v = np.round((g[1, 0] * X + g[1, 1] * Y + g[1, 2]) / w, 6)
    return p.poly([tl, tr, br, bl]), u, v


def smear(p, c, rx, ry, a0, a1, w=0.24, cols=(T.FOAM, T.BRASS_R[4])):
    """The path of a blow, under everything: a crescent, fattest and brightest at its end."""
    T._sweep_arc(p, c, rx, ry, a0, a1, w, cols[1])
    X, Y = R.grid(p.w, p.h)
    n = 18
    pts = []
    for k in range(n + 1):
        t = k / n
        a = math.radians(a0 + (a1 - a0) * t)
        pts.append((c[0] + (rx - 0.5) * K.cos(a), c[1] - (ry - 0.5) * K.sin(a)))
    m = np.zeros((p.h, p.w), bool)
    for a, b in zip(pts[n // 3:], pts[n // 3 + 1:]):
        m |= p.cap(a, b, 0.9)
    lime = np.all(p.rgba == np.array(cols[1], np.uint8), axis=-1)
    p.put(m & lime, cols[0])


def rope(p, pts, col=T.WOOD5_R, w=0.9):
    m = np.zeros((p.h, p.w), bool)
    for a, b in zip(pts, pts[1:]):
        m |= p.cap(a, b, w)
    p.ring(m)
    p.put(m, col[4])
    X, Y = R.grid(p.w, p.h)
    p.put(m & (np.floor(X + Y) % 4 < 2), col[5])
    return m


def chain(p, a, b, slack=0.0, rmp=T.BRASS_R):
    """Links from a to b: two bright, two dark."""
    n = max(2, int(math.hypot(b[0] - a[0], b[1] - a[1])))
    pts = [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n + slack * K.sin(math.pi * i / n)) for i in range(n + 1)]
    m = np.zeros((p.h, p.w), bool)
    link = m.copy()
    for i, (q, r) in enumerate(zip(pts, pts[1:])):
        c = p.cap(q, r, 1.0)
        m |= c
        if i % 5 < 3:
            link |= c
    p.under(R.dilate(m) & ~m, OUT)
    p.put(m, rmp[3])
    p.put(link, rmp[5])


def splash(p, x, y, k, n=7, spread=9.0, cols=(T.FOAM, T.SHELL_R[5])):
    """Drops thrown up from the floor at x; k 0..1 = how far they have flown."""
    for i in range(n):
        t = (i - (n - 1) / 2) / ((n - 1) / 2)
        qx, qy = x + t * spread * (0.5 + k * 0.6), y - (1 - t * t * 0.7) * (3 + 9 * k)
        r = 1.6 - 0.6 * k
        p.put(p.ell(qx, qy, r, r), cols[i % len(cols)])


def fall(src, seeds, tag="", floor=None, lights=None, steps=(0.4, 0.78, 1.0)):
    """The last three frames of a death: breaking, falling, a settled heap; the drowned light goes up."""
    out = []
    for k, t in enumerate(steps):
        p = Q(src.w, src.h)
        T.shatter(p, src.rgba, seeds, t, (src.h - 1) if floor is None else floor)
        out.append(p.done(True, f"{tag}.fall", lights[k] if lights else None, dark=k > 0))
    return out


def rows(fn):
    """{animation: frames} of a function that returns [(animation, frames)]."""
    return lambda: {name: [pixels(getattr(f, "rgba", f)) for f in frames] for name, frames in fn()}


def fade(c, a):
    return (c[0], c[1], c[2], a)


def eye(p, x, y, w=2, h=2, hot=0.0, shut=False):
    x, y = math.floor(x), math.floor(y)
    if shut:
        p.put(p.rect(x, y + h - 1, x + w - 1, y + h - 1), L_D)
        return
    p.put(p.rect(x, y, x + w - 1, y + h - 1), L_W if hot >= 1 else L_C if hot > 0.3 else L_M)
