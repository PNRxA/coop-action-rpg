"""What the mini-bosses and rare foes of the Eaves share (mini_eaves.py, rare_eaves.py): the painter of the Plumbless's
foes in the loft's materials, daylight for eyes, and deaths that come apart. Ramps: redraw/eaves_kit.py; only the
upholstery and the tarnished fittings are added here.

Every exact tone of `GLOWING` goes into the emissive overlay and nothing else does.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from . import eaves_kit as kit
from .dusk_foes_kit import INK, D, ik, local, pol, rows, shared  # noqa: F401  (the kinds take them from here)

WALNUT, DUST, LINEN, TICK, BONE, TIN = (shared(r) for r in (kit.WALNUT, kit.DUST, kit.LINEN, kit.TICK, kit.BONE, kit.TIN))
ROSE = shared(K.ramp("2b1430", "50233f", "7c3b54", "a75d6b", "cf8f8c", "efc6b2"))      # sat-out damask
GILT = shared(K.ramp("2e1a30", "573642", "8a6150", "b98f66", "d9bd8a", "f0e2b8"))      # tarnished brass, dull on purpose
L_D = kit.DAY[1]
L_M, L_C, L_W = kit.DAY[3:]
GLOWING = (L_M, L_C, L_W)
EMBER = K.EMBER
BEAT = (0, 1, 2, 1)


def glow_overlay(sheet):
    """Emissive overlay: exactly the daylight tones of a sheet, frame for frame."""
    out = np.zeros_like(sheet)
    m = np.zeros(sheet.shape[:2], bool)
    for c in GLOWING:
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    out[m] = sheet[m]
    return out


class E(D):
    seam = K.hx("21142c")
    keep = (*GLOWING, L_D, BONE[6], LINEN[6], DUST[6], GILT[6], TIN[6])

    def dull(self):
        """All daylight in the picture goes out."""
        for c, d in ((L_M, L_D), (L_C, L_D), (L_W, kit.DAY[2])):
            self.rgba[np.all(self.rgba == np.array(c, np.uint8), axis=-1)] = d

    def eye(self, x, y, hot=0.0, w=2, h=3, shut=False, col=None):
        """An eye of w x h pixels lit from inside; `hot` >= 1 burns white with a flat rim."""
        x, y = math.floor(x), math.floor(y)
        if shut:
            self.put(self.rect(x, y + h - 1, x + w - 1, y + h - 1), col or L_D)
            return
        if hot >= 1:
            self.put(self.rect(x - 1, y, x + w, y + h - 1) | self.rect(x, y - 1, x + w - 1, y + h), L_M)
        self.put(self.rect(x, y, x + w - 1, y + h - 1), L_W if hot >= 1 else L_C if hot > 0.3 else L_M)

    def cross(self, x, y, col, r=1):
        x, y = math.floor(x), math.floor(y)
        self.put(self.line((x - r, y - r), (x + r, y + r)) | self.line((x - r, y + r), (x + r, y - r)), col)

    def mote(self, x, y, r=1.6):
        """A speck of dust that a light has caught, going up."""
        self.under(self.line((x, y + r), (x, y + r + 3)), DUST[3])
        self.put(self.ell(x, y, r, r * 1.1), L_M)
        self.put(self.ell(x, y, r * 0.6, r * 0.7), L_W)

    def fluff(self, x, y, r, tones=(4, 5), solid=False):
        """A puff of dust: a soft lump, lit above."""
        m = self.ell(x, y, r, r * 0.85) & self.rect(2, 2, self.w - 3, self.h - 1)
        (self.put if solid else self.under)(m, DUST[tones[0]])
        self.put(m & self.ell(x + r * 0.2, y - r * 0.35, r * 0.7, r * 0.5) & (self.rgba == np.array(DUST[tones[0]], np.uint8)).all(-1), DUST[tones[1]])

    def lines(self, pts, col, clip=None):
        """A thin mark through points, inside `clip`."""
        for a, b in zip(pts, pts[1:]):
            m = self.line(a, b)
            self.put(m if clip is None else m & clip, col)


def tumble(w, h, pieces, tag, motes=(), steps=(0.35, 0.72, 1.0), before=None, ground=True, dull_from=1):
    """The last frames of a death from whole parts: pieces = [(draw(p, origin, deg, k), start (x, y, deg), end (x, y, deg), hop)],
    back first. Each flies off by `hop` px and lies still at the end; k = the frame."""
    out = []
    for k, t in enumerate(steps):
        p = E(w, h)
        if before:
            before(p, k)
        for draw, a, b, hop in pieces:
            u = 1 - (1 - t) ** 1.5
            draw(p, (a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * t ** 1.6 - hop * K.sin(math.pi * min(1.0, t))), a[2] + (b[2] - a[2]) * u, k)
        if k >= dull_from:
            p.dull()
        for m in motes[k] if k < len(motes) else ():
            p.mote(*m)
        out.append(p.done(ground, tag))
    return out


def warm(p, cx, fl, half, k, n):
    """A warm mark on the floor, as wide as the danger, brightest at its ends; it closes in as k -> n - 1."""
    g = k / max(1, n - 1)
    p.put(p.rect(cx - half, fl - 1, cx + half - 1, fl), EMBER[2])
    p.put(p.rect(cx - half, fl - 1, cx + half - 1, fl - 1), EMBER[3])
    for s in (-1, 1):
        x = cx + s * half - (1 if s > 0 else 0)
        w = 2 + round(2 * g)
        p.put(p.rect(min(x, x - s * w), fl - 3 - round(3 * g), max(x, x - s * w), fl) & p.rect(min(x, x - s), 0, max(x, x - s), fl), EMBER[4])
        p.put(p.rect(min(x, x - s * w), fl - 1, max(x, x - s * w), fl), EMBER[5])


def puffs(p, x, fl, spread, r, k, both=True):
    """Dust driven out along the floor."""
    for i in range(6):
        a = -1 if i % 2 and both else 1
        rr = r * (0.7 + 0.5 * R.hash01(i, k, 3))
        if rr > 0.8:
            p.fluff(x + a * (spread + (i // 2) * 3.4), fl - rr * 0.6 - (i // 2) * k * 0.8, rr)
    return p


def lies(p, top, heights, x0=0, clip=None):
    """Settled dust on a row of the sheet: `top` = {x: y} of the surface, heights per column from x0 on."""
    for i, h in enumerate(heights):
        x = x0 + i
        y = top(x) if callable(top) else top
        for k in range(h):
            yy = int(y) - 1 - k
            if 0 <= yy < p.h and 0 <= x < p.w and (clip is None or clip[yy, x]):
                p.rgba[yy, x] = DUST[5 if k == h - 1 else 4]
