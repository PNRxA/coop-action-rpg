"""What the mini-bosses and rare foes of the Crystal Caverns share: ramps, cut glass, glowing tones, deaths.

Built on the painter of redraw/tide_foes.py. Glass and crystal are not inflated solids here but *cut*:
`C.shard` splits a blade along its spine into a lit and a dark plane with a bright point. Every exact
tone of `GLOWING` goes into the emissive overlay and nothing else does."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from palette import hx

from . import crystal_palette as P
from . import pixels
from . import tide_foes as T
from .tide_foes import ik, pol, ramp, shatter   # noqa: F401  (the kinds take them from here)

INK = K.INK


def shared(r):
    """A ramp of six as this painter wants it: 1 the seam, 2..6 the shades."""
    return dict(zip(range(1, 7), r))


ROCK, FROST, QUARTZ, ROSE = (shared(r) for r in (P.ROCK, P.FROST, P.QUARTZ, P.ROSE))
BLUE = ramp("12183a", "1d2c5c", "2b4b86", "4078b0", "6cb2d2", "c2eeea")       # deep clear crystal
FAR = ramp("10142f", "182046", "223462", "2f5080", "457299", "6a9ab4")        # the same glass behind the rest
GREY = ramp("1b1a30", "33324a", "504f66", "767486", "a3a0a6", "d2cdc4")       # the plain outside of a geode
BRASS = ramp("2e1a2e", "5a3432", "8a5832", "b98540", "dcb45e", "f4dc98")      # old brass, never glowing
WAX = ramp("3a2c44", "675466", "9c8580", "cbb698", "ebdcb8", "fbf4dc")        # drips of a thousand candles
DARK = ramp("0c0a1a", "15132a", "211d3c", "302b50", "453f68", "625b84")       # poles, wicks, insides

# light: hot (eyes, hearts, warnings), cold (sound, glass that rings), rose (the geode's teeth)
E_D, E_M, E_C, E_W = hx("a04a3a"), hx("f28c35"), hx("fdc75a"), hx("fff4b8")
G_D, G_M, G_C, G_W = hx("2c7f92"), hx("4fd0d6"), hx("a2f4e6"), hx("edfff4")
R_M, R_C = hx("e8679c"), hx("ffaebc")
EMBERS, COLD = (E_D, E_M, E_C, E_W), (G_D, G_M, G_C, G_W)
GLOWING = (E_M, E_C, E_W, G_M, G_C, G_W, R_M, R_C)
BEAT = (0, 1, 2, 1)


def _is(rgba, c):
    return np.all(rgba == np.array(c, np.uint8), axis=-1)


def glow_overlay(sheet):
    """Emissive overlay: exactly the glowing tones of a sheet, frame for frame."""
    m = np.zeros(sheet.shape[:2], bool)
    for c in GLOWING:
        m |= _is(sheet, c)
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


def local(o, deg=0.0, sx=1.0, sy=1.0):
    """Points given around (0, 0), y down, as sheet points: scaled, turned clockwise, moved to `o`."""
    return lambda *pts: K.xform(pts, o, deg, sx, sy)


def fade(c, a):
    return (c[0], c[1], c[2], a)


def rows(fn):
    """{animation: frames} of a function that returns [(animation, frames)]."""
    return lambda: {name: [pixels(getattr(f, "rgba", f)) for f in frames] for name, frames in fn()}


class C(T.Q):
    ink = INK
    seam = hx("16143a")
    keep = (*GLOWING, FROST[6], QUARTZ[6], WAX[6], BRASS[6], ROSE[5], ROSE[6], BLUE[6])

    def spine(self, a, b, ws, bow=0.0, lean=0.0, n=12):
        """The two edges and the ridge of a blade from a to b: half-widths `ws` along it (or pairs
        (left, right)), bowed sideways by `bow`; lean moves the ridge towards one edge."""
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy) or 1.0
        nx, ny = dy / d, -dx / d
        up, lo, mid = [], [], []
        m = len(ws) - 1
        for i in range(n + 1):
            t = i / n
            k = min(int(t * m), m - 1)
            w = ws[k] + (ws[k + 1] - ws[k]) * (t * m - k)
            c = bow * K.sin(math.pi * t)
            x, y = a[0] + dx * t + nx * c, a[1] + dy * t + ny * c
            up.append((x + nx * w, y + ny * w))
            lo.append((x - nx * w, y - ny * w))
            mid.append((x + nx * w * lean, y + ny * w * lean))
        return up, lo, mid, (nx, ny)

    def shard(self, a, b, ws, rmp, bow=0.0, lean=0.0, bias=0.0, glint=0.22, cut=None, outline=True):
        """A blade of cut glass from a to its point b: a lit plane, a dark plane, a bright tip.
        cut: (t, width) of one slanted facet across it."""
        up, lo, mid, (nx, ny) = self.spine(a, b, ws, bow, lean)
        lit = nx * K.LIGHT[0] + ny * K.LIGHT[1] > 0
        body = self.poly(up + lo[::-1]) | self.line(mid[-2], mid[-1])
        A = self.poly((up if lit else lo) + mid[::-1])
        t = np.where(A, 0.72, 0.30)
        X, Y = R.grid(self.w, self.h)
        d2 = (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2 or 1.0
        s = ((X - a[0]) * (b[0] - a[0]) + (Y - a[1]) * (b[1] - a[1])) / d2
        if cut:
            q = ((X - a[0]) * nx + (Y - a[1]) * ny) / 10
            z = np.abs(s + q * 0.8 - cut[0]) < cut[1] / 2
            t = t + np.where(z, np.where(A, 0.20, 0.22), 0)
        t = t + np.where((s > 1 - glint) & A, 0.22, 0) - np.where(s < 0.14, 0.12, 0)
        return self.tone(body, rmp, t + bias, outline)

    def plane(self, pts, rmp, k, outline=False):
        """One flat facet of tone k."""
        m = self.poly(pts)
        if outline:
            self.ring(m, rmp[1])
        self.put(m, rmp[k])
        return m

    def eye(self, x, y, hot=0.0, w=1, h=2, cols=EMBERS, shut=False):
        """An eye of w x h pixels: out, amber, bright, and with `hot` >= 1 white with a flat halo."""
        x, y = math.floor(x), math.floor(y)
        if shut:
            self.put(self.rect(x, y + h - 1, x + w - 1, y + h - 1), cols[0])
            return
        if hot >= 1:
            self.put(self.rect(x - 1, y, x + w, y + h - 1) | self.rect(x, y - 1, x + w - 1, y + h), cols[1])
        self.put(self.rect(x, y, x + w - 1, y + h - 1), cols[3 if hot >= 1 else 2 if hot > 0.3 else 1])

    def sound(self, cx, cy, r, a0, a1, col, w=1.1):
        """A piece of a ring of sound, from angle a0 to a1 (0 = right, 90 = up)."""
        X, Y = R.grid(self.w, self.h)
        d = np.hypot(X - cx, Y - cy)
        an = np.degrees(np.arctan2(cy - Y, X - cx))
        m = (np.abs(d - r) <= w / 2) & (((an - a0) % 360) <= ((a1 - a0) % 360 or 360)) & self.rect(1, 1, self.w - 2, self.h - 2)
        self.under(m, col)
        return m

    def chips(self, x, y, n, spread, high, rmp, seed=0, r=1.8):
        """Splinters thrown up from (x, y)."""
        for k in range(n):
            u = (k + 0.5) / n * 2 - 1
            cx = x + u * spread
            cy = y - high * (0.35 + 0.65 * R.hash01(k, seed, 7)) * (1 - 0.45 * abs(u))
            q = local((cx, cy), 360 * R.hash01(k, seed, 9))
            s = r * (0.75 + 0.6 * R.hash01(k, seed, 5))
            m = self.poly(q((-s, 0), (0, -s * 1.3), (s, 0), (0, s * 1.3))) & self.rect(2, 2, self.w - 3, self.h - 2)
            self.under(R.dilate(m) & ~m, INK)
            self.put(m, rmp[4 + k % 2])

    def crackle(self, *pts, col=None):
        for a, b in zip(pts, pts[1:]):
            m = self.line(a, b) & (self.rgba[..., 3] > 0)
            self.put(m, col or QUARTZ[6])

    def out(self):
        """All light in the picture goes out."""
        for c, d in ((E_M, E_D), (E_C, E_D), (E_W, ROSE[3]), (G_M, G_D), (G_C, G_D), (G_W, FROST[4]), (R_M, ROSE[3]), (R_C, ROSE[4])):
            self.rgba[_is(self.rgba, c)] = d
        return self

    def mote(self, x, y, cols=EMBERS, r=1.6):
        """A freed light rising, with a short tail."""
        self.under(self.line((x, y + r), (x, y + r + 3)), cols[0])
        self.put(self.ell(x, y, r, r * 1.15), cols[1])
        self.put(self.ell(x, y, r * 0.6, r * 0.7), cols[3])


def fall_apart(src, seeds, floor, tag="", motes=(), out_from=1, steps=(0.34, 0.66, 0.88, 1.0), extra=None, cols=EMBERS):
    """The last frames of a death: breaking, falling, a settled heap with its light gone."""
    got = []
    for k, t in enumerate(steps):
        s = C(src.w, src.h)
        s.rgba = src.rgba.copy()
        if k >= out_from:
            s.out()
        p = C(src.w, src.h)
        shatter(p, s.rgba, seeds, t, floor)
        if extra:
            extra(p, k)
        p.done(True, f"{tag}.{k}")
        for x, y in motes[k] if k < len(motes) else ():
            p.mote(x, y, cols)
        got.append(p)
    return got
