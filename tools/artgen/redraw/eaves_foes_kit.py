"""What the foes of the Eaves (act 7) share: ramps, the painter, daylight, cloth.

The family: things of the house. Walnut, dull tin, linen, dust; plum velvet and hyacinth ticking as the accents;
butter-yellow daylight only in eyes, flames and cores. The air up there is pale, so a foe is mostly the two or three
darkest shades of its material inside an ink line. Built on the painter of redraw/dusk_foes_kit.py. Every exact tone of
`GLOWING` goes into the emissive overlay and nothing else does.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from . import dusk_foes_kit as DK
from . import eaves_kit as kit
from .dusk_foes_kit import INK, bez, fade, fall_apart, ik, local, pol, ramp, rows, shared, shatter   # noqa: F401  (the kinds take them from here)

WALNUT, DUST, LINEN, TICK, BONE, TIN = (shared(r) for r in (kit.WALNUT, kit.DUST, kit.LINEN, kit.TICK, kit.BONE, kit.TIN))
WOOL = ramp("191222", "2a2136", "43374c", "61525f", "857679", "aea098")      # dust packed hard
SHEET = LINEN                                                                # the same cloth as the sheeted furniture: a Swathe is one of them
WASHED = ramp("241b32", "3f344b", "62556a", "8a7c8a", "b0a19f", "d6cab9")    # linen washed too often: the great sheet
SOOT = ramp("0f0b18", "191224", "251c31", "372b42", "4f4058", "6f5f72")      # the dark under a cone or a sheet
IRON = ramp("15111e", "262233", "3f3a4a", "5f5a66", "868188", "b8b1ae")      # clockwork: darker than tin
VELVET = ramp("1b0f22", "341a38", "542c50", "7c4870", "a87490", "d8aeb4")    # moth-eaten plum upholstery

HIDE = ramp("1b1020", "341e30", "573444", "7d5159", "a67d77", "d2b3a4")      # old wine-brown leather
COAT = ramp("16132c", "232142", "37355f", "54527f", "7e7ca4", "b0aec8")      # hyacinth paint gone dull on iron

DY_D = kit.DAY[2]             # a light gone out
DY_M, DY_C, DY_W = kit.DAY[3:]
GLOWING = (DY_M, DY_C, DY_W)
BEAT = (0, 1, 2, 1)


def cw(c, deg, r):
    """The point at distance r from c, degrees clockwise on the sheet (0 = right, 90 = down), as `local` turns."""
    return pol(c, -deg, r)


def glow_overlay(sheet):
    """Emissive overlay: exactly the daylight tones of a sheet, frame for frame."""
    out = np.zeros_like(sheet)
    m = np.zeros(sheet.shape[:2], bool)
    for c in GLOWING:
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    out[m] = sheet[m]
    return out


class E(DK.D):
    seam = DK.hx("1a1024")
    keep = (*GLOWING, TIN[6], BONE[6], BONE[5], TICK[5], LINEN[6])
    lights = (DY_D, DY_M, DY_C, DY_W)
    out = ((DY_M, DY_D), (DY_C, DY_D), (DY_W, BONE[5]))

    def box(self, m=2, floor=1):
        """The cell without its border: dust and smears stay inside it."""
        return self.rect(m, m, self.w - 1 - m, self.h - 1 - floor)

    def drape(self, m, rmp, folds, base=0.56, side=0.20, top=0.10, bias=0.0, outline=True, th=(0.18, 0.38, 0.62, 0.86), hem=True):
        """Hanging cloth: long folds that follow the shape. A fold is (u, width, v0, depth): where across the cloth
        it lies (0 left .. 1 right), how wide it is, from what height (0 top .. 1 hem) it opens, how deep it is.
        Dark in the crease, light on the ridge to its right."""
        if not m.any():
            return m
        ys, xs = np.nonzero(m)
        y0, y1 = ys.min(), ys.max()
        lo, hi = np.zeros(self.h), np.ones(self.h)
        for y in range(y0, y1 + 1):
            r = np.nonzero(m[y])[0]
            lo[y], hi[y] = (r[0], r[-1] + 1) if len(r) else (lo[y - 1], hi[y - 1])
        k = np.ones(5) / 5
        for e in (lo, hi):                                       # (the outline may be ragged, the folds are not)
            pad = np.concatenate([[e[y0]] * 2, e[y0:y1 + 1], [e[y1]] * 2])
            e[y0:y1 + 1] = np.convolve(pad, k, "valid")
        X, Y = R.grid(self.w, self.h)
        wide = np.maximum(hi - lo, 1.0)
        yi = np.floor(Y).astype(int)
        u = (X - lo[yi]) / wide[yi]
        v = (Y - y0) / max(y1 - y0, 1)
        t = base + side * (u - 0.5) + top * (1 - v) + bias
        for fu, fw, v0, dp in folds:
            on = np.clip((v - v0) / max(0.30, 1 - v0) * 1.7, 0, 1)
            d = (u - fu) / max(fw, 0.02)
            t = t - dp * on * np.clip(1 - np.abs(d) * 1.6, 0, 1) + dp * 0.72 * on * np.clip(1 - np.abs(d - 0.95) * 1.5, 0, 1)
        self.tone(m, rmp, np.round(t, 6), outline, th=th)
        if hem:                                                  # a stitched hem: one lighter line above the edge
            low = m & ~R.shift(m, 0, -1)
            self.put(R.shift(low, 0, -2) & m & (v > 0.6), rmp[3])
        return m

    def puffs(self, x, floor, dust, f=0, n=8, spread=8.0, rmp=DUST):
        """Dust kicked up both ways along the floor; `dust` 0..1 is how far it has gone."""
        if dust <= 0:
            return
        for k in range(n):
            a = -1 if k % 2 else 1
            xx = x + a * (spread * 0.6 + dust * spread + (k // 2) * 3.0)
            r = (3.2 - dust * 1.4) * (0.7 + 0.5 * R.hash01(k, f, 3))
            m = self.ell(xx, floor - r * 0.5 - dust * 4 * R.hash01(k, 5), r, r * 0.8) & self.box()
            self.under(R.dilate(m) & self.box() & ~m, rmp[2])
            self.put(m & np.all(self.rgba == np.array(rmp[2], np.uint8), axis=-1), rmp[5])
            self.under(m, rmp[5 if k % 3 else 4])

    def button(self, x, y, r=2.2):
        """A bone button sewn on."""
        m = self.ell(x, y, r, r)
        self.ring(m, BONE[1])
        self.put(m, BONE[4])
        self.put(m & R.shift(m, 0, 1) & R.shift(m, -1, 0) & ~self.ell(x - 0.4, y + 0.6, r * 0.8, r * 0.8), BONE[5])
        self.put(self.px(x, y), BONE[1])

    def castor(self, x, y, r=3.2, turn=0.0, far=False):
        """A small wheel in its fork, standing at height y (its hub)."""
        rm = IRON if far else TIN
        m = self.ell(x, y, r, r)
        self.ring(m)
        self.put(m, rm[2 if far else 3])
        self.put(self.ell(x, y, r - 1, r - 1), rm[3 if far else 5])
        for k in range(2):
            a, b = cw((x, y), turn + k * 90, r - 1), cw((x, y), turn + k * 90 + 180, r - 1)
            self.put(self.line(a, b) & m, rm[2])
        self.put(self.px(x, y), rm[4 if far else 6])
