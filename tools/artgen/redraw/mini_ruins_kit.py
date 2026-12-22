"""What the mini-bosses and rare foes of the Mossy Ruins share: ramps, the painter with its lantern
fire, deaths that end in a heap.

The family: weathered wood, stained bronze, damp cloth and moss over violet shadows; lantern amber only
where something is alive in there. Built on the painter of redraw/tide_foes.py (tone shading, rotated
local coordinates). The light tones of the materials stay clear of what `enemies.glow_overlay` takes for
fire (r >= 220 and r - b >= 90), so the automatic overlay picks the amber and nothing else.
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
BEAT = (0, 1, 2, 1)

WOOD = ramp("20142c", "3f2434", "68403c", "936047", "ba8a5c", "d8b88a")       # an old post, silvered by rain
ROOT = ramp("1e1430", "38223a", "5b3944", "80564a", "a67c58", "c8a67a")       # wet root, redder
BRONZE = ramp("1c1833", "38304a", "655046", "94713f", "bd9850", "dcc898")
VERD = ramp("162436", "244650", "3a6a62", "5c9478", "8fbe94", "cfe2bc")       # what rain makes of bronze
IRON = ramp("1a1730", "302c48", "4b4a64", "6e7084", "989ca4", "ccd0c8")
STONE = ramp("231c36", "3a3250", "564c6c", "7a7088", "a59c9f", "d6cdb8")
MOSS = ramp("142a30", "1f4a3a", "3a6e3c", "659a3c", "a3c84a", "c6dc6c")
CREAM = ramp("3a2c44", "6d5a68", "a08c88", "cdbfa8", "e6dec4", "f6f2dc")
RED = ramp("2e1230", "521c38", "862c3e", "b64444", "d06a54", "e09a7a")
LILAC = ramp("2a1d42", "4a3363", "755085", "a37b9f", "cfaeb4", "ecdcd0")
LEECH = ramp("191a34", "2a3150", "425566", "66806f", "98a87c", "ccd2a4")      # pond skin
CLOTH = ramp("1b1533", "2e2650", "473a6c", "655488", "8b7ba2", "b8a8ba")      # damp dusk cloth
PETAL = ramp("2a1440", "562660", "8e4482", "c0709c", "dc9cb0", "eeccc4")
WATER = ramp("101f38", "173f56", "1f6e78", "36a79c", "7fdcb8", "dcfbdc")

F_D = hx("7a4a3a")            # a light gone out
F_R, F_M, F_C, F_W = K.EMBER[2:]        # coal red, orange, amber, white-hot
FIRE = (F_M, F_C, F_W)
GOLD = K.GOLD


class M(T.Q):
    ink = INK
    seam = hx("1f1430")
    keep = (*FIRE, F_R, GOLD[3], GOLD[4], GOLD[5], CREAM[6], CREAM[5], IRON[6], WATER[5], WATER[6])

    def dull(self):
        """The fire in the picture goes out."""
        for c, d in ((F_R, RED[2]), (F_M, F_D), (F_C, F_D), (F_W, WOOD[5])):
            self.rgba[np.all(self.rgba == np.array(c, np.uint8), axis=-1)] = d

    def pixels_(self, dull=False):
        p = M(self.w, self.h)
        p.rgba = self.rgba.copy()
        if dull:
            p.dull()
        return p.rgba

    def eye(self, x, y, hot=0.0, w=2, h=2, shut=False, dead=False):
        """A lantern eye of w x h pixels; hot >= 1 burns white in a flat amber halo."""
        x, y = math.floor(x), math.floor(y)
        if dead:
            c = F_D
            self.put(self.line((x - 1, y - 1), (x + 1, y + 1)) | self.line((x - 1, y + 1), (x + 1, y - 1)), c)
            return
        if shut:
            self.put(self.rect(x, y + h - 1, x + w - 1, y + h - 1), F_D)
            return
        if hot >= 1:
            self.put(self.rect(x - 1, y, x + w, y + h - 1) | self.rect(x, y - 1, x + w - 1, y + h), F_C)
        self.put(self.rect(x, y, x + w - 1, y + h - 1), F_W if hot >= 1 else F_C if hot > 0.3 else F_M)

    def lit(self, mask, rmp, tone=6):
        """A one-pixel lit lip along the top of a mask."""
        self.put(mask & ~R.shift(mask, 0, 1), rmp[tone])

    def slab(self, pts, rmp, bias=0.0, radius=3, lip=6, cuts=(0.24, 0.45, 0.70, 0.96)):
        m = self.form(self.poly(pts), rmp, bias, radius=radius, cuts=cuts)
        if lip:
            self.lit(m, rmp, lip)
        return m

    def moss(self, pts, bias=0.05):
        """A cushion of moss with a lit top."""
        m = self.form(self.blob(pts), MOSS, bias, cuts=(0.24, 0.45, 0.68, 0.95))
        return m

    def dust(self, x, fl, w, t, f=0, n=8, rmp=STONE, h=5.0):
        """Puffs thrown out along the floor: t 0 .. 1."""
        if t <= 0:
            return
        for k in range(n):
            a = -1 if k % 2 else 1
            xx = x + a * w * (0.45 + 0.55 * (k // 2 + 1) / (n // 2)) * (0.7 + 0.3 * t)
            r = (3.2 - t * 1.6) * (0.7 + 0.5 * R.hash01(k, f, 3))
            m = self.ell(xx, fl - r * 0.6 - t * h * R.hash01(k, 5), r, r * 0.8) & self.rect(2, 2, self.w - 3, self.h - 2)
            self.under(m, rmp[4 if k % 3 else 5])

    def coin(self, x, y, r=2.0, turn=0):
        """A toll coin; turn 1 = seen from the side."""
        m = self.ell(x, y, r * (0.45 if turn else 1), r)
        self.ring(m)
        self.put(m, GOLD[3])
        self.put(m & ~R.shift(m, 1, 0), GOLD[1 + 1])
        self.put(self.px(x + (0 if turn else 0.6), y - r * 0.4), GOLD[5])


def local(o, deg=0.0, sx=1.0, sy=1.0):
    """Points given around (0, 0), y down, as sheet points: scaled, turned clockwise, moved to `o`."""
    return lambda *pts: K.xform(pts, o, deg, sx, sy)


def fall_apart(src, seeds, floor, ground=True, tag="", dull_from=1, steps=(0.38, 0.74, 1.0), extra=None):
    """The last frames of a death: breaking, falling, a settled heap with its light gone."""
    out = []
    for k, t in enumerate(steps):
        p = M(src.w, src.h)
        shatter(p, src.pixels_(dull=k >= dull_from), seeds, t, floor)
        if extra:
            extra(p, k)
        out.append(p.done(ground, f"{tag}.{k}"))
    return out


def fade(c, a):
    return (c[0], c[1], c[2], a)


def rows(fn):
    """{animation: frames} of a function that returns [(animation, frames)]."""
    from . import pixels
    return lambda: {name: [pixels(f).copy() for f in frames] for name, frames in fn()}
