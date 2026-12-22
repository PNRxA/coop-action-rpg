"""What the foes of the Plumbless (act 6) share: ramps, the painter, starlight, the glow overlay, deaths.

The family: pewter, lead and night slate with plum shadows; primrose starlight only where it glows.
Built on the painter of redraw/tide_foes.py (tone shading, rotated local coordinates). Every exact tone
of `GLOWING` goes into the emissive overlay and nothing else does.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from palette import hx

from . import tide_foes as T
from .tide_foes import bez, ik, pol, ramp, shatter   # noqa: F401  (the kinds take them from here)

INK = K.INK

PEWTER = ramp("1f1833", "372d4c", "5a5270", "878199", "b8b3bf", "e6e1d8")
LEAD = ramp("17132b", "282440", "3e3c5c", "5b5c7c", "8486a0", "b3b6c2")
NIGHT = ramp("12102a", "201d40", "31315c", "484c7e", "6d75a4", "a3a9cc")
PLUM = ramp("1e0f2a", "3b1c44", "602f60", "8d4c7c", "bb7898", "e2b0b6")
STONE = ramp("1d1834", "322c50", "4f4a72", "787498", "aaa6c0", "dcd8e4")     # dressed blocks, silver-lilac lip
CORD = ramp("2a1f38", "4d4058", "7a6a7c", "a8979c", "d2c4b8", "efe6d2")
OXBLOOD = ramp("2a0a1e", "520f28", "861c30", "b83a3c", "dc6a54", "f2ac88")
VOID = ramp("07050f", "0c0918", "120e24", "1b1534", "281f4a", "3a2d62")

S_D = hx("8d7c86")            # a light gone out
S_M = hx("ecd98c")
S_C = hx("fff3b4")
S_W = hx("fffcea")
RIM = hx("cdb8f6")            # the edge of a hole in the dusk, lit
RIM_D = hx("7a63ae")          # and in shadow
STAR = (S_M, S_C, S_W)
GLOWING = (*STAR, RIM)


def glow_overlay(sheet):
    """Emissive overlay: exactly the starlight tones of a sheet, frame for frame."""
    out = np.zeros_like(sheet)
    m = np.zeros(sheet.shape[:2], bool)
    for c in GLOWING:
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    out[m] = sheet[m]
    return out


class D(T.Q):
    ink = INK
    seam = hx("1d1230")
    keep = (*GLOWING, RIM_D, PEWTER[6], STONE[6], OXBLOOD[5])

    def dull(self):
        """All starlight in the picture goes out."""
        for c, d in ((S_M, S_D), (S_C, S_D), (S_W, CORD[5]), (RIM, RIM_D)):
            self.rgba[np.all(self.rgba == np.array(c, np.uint8), axis=-1)] = d

    def pixels_(self, dull=False):
        """A copy of the picture, with its lights out if `dull`."""
        p = D(self.w, self.h)
        p.rgba = self.rgba.copy()
        if dull:
            p.dull()
        return p.rgba

    def eye(self, x, y, hot=0.0, w=2, h=2, shut=False):
        """A star eye of w x h pixels; `hot` >= 1 burns white with a halo of flat tones."""
        x, y = math.floor(x), math.floor(y)
        if shut:
            self.put(self.rect(x, y + h - 1, x + w - 1, y + h - 1), S_D)
            return
        if hot >= 1:
            self.put(self.rect(x - 1, y, x + w, y + h - 1) | self.rect(x, y - 1, x + w - 1, y + h), S_C)
        self.put(self.rect(x, y, x + w - 1, y + h - 1), S_W if hot >= 1 else S_C if hot > 0.3 else S_M)

    def star(self, x, y, r=1, col=S_C, arm=S_M):
        """A far light: a point, or with r >= 1 a small four-armed star."""
        if r >= 1:
            for k in range(1, r + 1):
                self.put(self.px(x - k, y) | self.px(x + k, y) | self.px(x, y - k) | self.px(x, y + k), arm)
        self.put(self.px(x, y), col)

    def mote(self, x, y, r=1.6):
        """A freed light rising, with a short tail."""
        self.under(self.line((x, y + r), (x, y + r + 3)), S_D)
        self.put(self.ell(x, y, r, r * 1.15), S_M)
        self.put(self.ell(x, y, r * 0.6, r * 0.7), S_W)

    def block(self, pts, rmp, lip=True, bias=0.0, radius=3, cuts=(0.24, 0.45, 0.70, 0.96)):
        """A dressed stone: flat faces, a thin even lit lip on its upper edge."""
        m = self.form(self.poly(pts), rmp, bias, radius=radius, cuts=cuts)
        if lip:
            self.put(m & ~R.shift(m, 0, 1), rmp[6 if bias > -0.1 else 4])
        return m

    def cord(self, pts, rmp=CORD, w=0.0, outline=True, tone=5):
        """A line or thread through points, 1 px (w = 0) or thicker, lit from above."""
        m = np.zeros((self.h, self.w), bool)
        for a, b in zip(pts, pts[1:]):
            m |= self.cap(a, b, w) if w else self.line(a, b)
        if outline:
            self.under(R.dilate(m) & ~m, INK)
        self.put(m, rmp[tone])
        if w:
            self.put(m & ~R.shift(m, 0, -1), rmp[tone - 2])
        return m

    def chain(self, a, b, rmp=PEWTER, slack=0.0, big=False, k=0):
        """Links along a -> b, `slack` px of sag."""
        d = math.hypot(b[0] - a[0], b[1] - a[1])
        n = max(2, int(d))
        pts = [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n + slack * K.sin(math.pi * i / n)) for i in range(n + 1)]
        m = np.zeros((self.h, self.w), bool)
        for p, q in zip(pts, pts[1:]):
            m |= self.cap(p, q, 1.05) if big else self.line(p, q)
        self.under(R.dilate(m) & ~m, INK)
        self.put(m, rmp[4])
        X, Y = R.grid(self.w, self.h)
        s = ((X - a[0]) * (b[0] - a[0]) + (Y - a[1]) * (b[1] - a[1])) / max(d, 1)
        self.put(m & (((s + k) % 4) < 2), rmp[5 if not big else 6])
        self.put(m & (((s + k) % 4) >= 3), rmp[2])
        return m


def local(o, deg=0.0, sx=1.0, sy=1.0):
    """Points given around (0, 0), y down, as sheet points: scaled, turned clockwise, moved to `o`."""
    return lambda *pts: K.xform(pts, o, deg, sx, sy)


def fall_apart(src, seeds, floor, ground=True, tag="", motes=(), dull_from=1, steps=(0.38, 0.74, 1.0), extra=None):
    """The last frames of a death: breaking, falling, a settled heap with its light gone."""
    out = []
    for k, t in enumerate(steps):
        p = D(src.w, src.h)
        s = src.pixels_(dull=k >= dull_from)
        shatter(p, s, seeds, t, floor)
        if extra:
            extra(p, k)
        p.done(ground, f"{tag}.{k}")
        for x, y in motes[k] if k < len(motes) else ():
            p.mote(x, y)
        out.append(p)
    return out


def fade(c, a):
    return (c[0], c[1], c[2], a)


def rows(fn):
    """{animation: frames} of a function that returns [(animation, frames)]."""
    from . import pixels
    return lambda: {name: [pixels(getattr(f, "rgba", f)) for f in frames] for name, frames in fn()}
