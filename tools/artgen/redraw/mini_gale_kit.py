"""What the Galewell's mini-bosses and rare foes share: ramps for the painter of redraw/dusk_foes_kit.py,
lantern light, cloth that knows the wind, wind arcs, deaths and the glow overlay.

The family: wind-worn bone, saffron and rose cloth, storm-blue iron, tarnished brass. The light in them is
lantern amber (the ordinary foes of the well have teal eyes), so a wind-up always goes from amber to
white-hot. Every exact tone of `GLOWING` goes into the emissive overlay and nothing else does.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from palette import hx

from . import gale_kit as kit
from .dusk_foes_kit import D, fade, local, rows, shatter   # noqa: F401  (the kinds take them from here)
from .tide_foes import bez, ik, ramp   # noqa: F401

INK = K.INK
# painter ramps: 1 the seam, 2..6 the shades
PAPER = ramp("3c2a44", "7a6070", "b59a90", "dcc8a4", "f1e6c8", "fdf8e6")
BONE = ramp("35263f", "6a5464", "9c8580", "cbb797", "e9dcb8", "fbf4da")
OCHRE = ramp("2c1630", "56303a", "8a5038", "bb7a40", "daa45a", "f0cc88")       # the abbot's saffron, sun-bleached
ROSE = ramp("260f2e", "501a44", "8a3054", "bd5266", "e08482", "f7bca4")
STORM = ramp("171230", "28254c", "41446e", "616e98", "8ea2bc", "c6d6d6")       # blue robe of the choir
IRON = ramp("141226", "26263e", "42465e", "666f82", "97a3a8", "d0d6cc")        # wrought iron, wind-polished
BRASS = ramp("2a1530", "553038", "8a5a3a", "b98a48", "dcb868", "f2e0a0")       # tarnished, never glows
SAND = ramp("241b35", "4a3a4e", "7a6462", "a88e7a", "cdb48e", "eedcb4")
SKIN = ramp("341a3a", "6e3c50", "a4685e", "cf9874", "e8c096", "f8e2bc")        # the Held Breath's hide
WOOD = ramp("20142c", "3f2a3a", "664640", "92684c", "bb9060", "dcbc84")
GRASS = ramp("162a38", "28494f", "4c7262", "7da074", "b2c886", "e2eab4")       # bent grass, frosted
VOID = hx("0d0818")
VOID2 = hx("24143a")

A_D = hx("7c4a3c")            # a light gone out
A_M, A_C, A_W = hx("f29a3a"), hx("fccb62"), hx("fff4c4")
GLOWING = (A_M, A_C, A_W)
WIND, WIND_D = hx("cfeee2"), hx("7fb4b0")      # torn air: strokes, never danger by itself


def glow_overlay(sheet):
    """Emissive overlay: exactly the lantern tones of a sheet, frame for frame."""
    out = np.zeros_like(sheet)
    m = np.zeros(sheet.shape[:2], bool)
    for c in GLOWING:
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    out[m] = sheet[m]
    return out


def pol(o, deg, r):
    """The point at distance r in screen direction deg (0 = right, 90 = down)."""
    return K.polar(o[0], o[1], r, deg)


def chain(o, step, *degs):
    """Points of a chain of links of length `step`, one per direction."""
    pts = [o]
    for a in degs:
        pts.append(pol(pts[-1], a, step))
    return pts


class G(D):
    seam = hx("1f1130")
    keep = (*GLOWING, WIND, PAPER[6], BRASS[6], IRON[6])

    def dull(self):
        for c, d in ((A_M, A_D), (A_C, A_D), (A_W, BRASS[4])):
            self.rgba[np.all(self.rgba == np.array(c, np.uint8), axis=-1)] = d

    def pixels_(self, dull=False):
        p = G(self.w, self.h)
        p.rgba = self.rgba.copy()
        if dull:
            p.dull()
        return p.rgba

    def flat(self, mask, rmp, t=4, outline=True):
        if outline:
            self.ring(mask, rmp[1])
        self.put(mask, rmp[t])
        return mask

    def cloth(self, mask, rmp, bias=0.0, folds=(), radius=5, cuts=(0.26, 0.47, 0.74, 0.97), lit=True):
        """Hanging cloth: soft edges, flat middle, hand-placed folds ((a, b), ...) as dark creases with a
        lit ridge on their right."""
        m = self.form(mask, rmp, bias, radius=radius, cuts=cuts)
        inner = m & R.erode(m)
        k = 2 if bias < -0.12 else 3
        for f in folds:
            ln = np.zeros_like(m)
            for a, b in zip(f, f[1:]):
                ln |= self.line(a, b)
            self.put(R.shift(ln, 1, 0) & inner, rmp[min(6, k + 2)] if lit else rmp[k])
            self.put(ln & inner, rmp[k - 1 if k > 2 else 2])
        return m

    def strip(self, o, step, degs, w0, w1, rmp, fork=0.0, bias=0.0, tones=(3, 4, 5)):
        """A cloth band held at `o`: links that run down-wind catch the light, links that hang are darker."""
        pts = chain(o, step, *degs)
        n = len(degs)
        up, lo = [], []
        for i, q in enumerate(pts):
            a = degs[max(i - 1, 0)] if i in (0, n) else (degs[i - 1] + degs[i]) / 2
            w = w0 + (w1 - w0) * i / n
            up.append(pol(q, a - 90, w))
            lo.append(pol(q, a + 90, w))
        end = [pol(pts[-1], degs[-1], -fork)] if fork else []
        m = self.poly(up + end + lo[::-1])
        self.ring(m, rmp[1])
        d = -1 if bias < -0.1 else 0
        self.put(m, rmp[max(2, tones[1] + d)])
        for i in range(n):
            q = self.poly([up[i], up[i + 1], lo[i + 1], lo[i]]) & m
            turn = degs[i] - degs[i - 1] if i else 0
            t = tones[1] if abs(turn) < 9 else tones[2] if turn < 0 else tones[0]
            self.put(q, rmp[max(2, t + d)])
        return pts

    def slip(self, x, y, deg, l=6.0, w=2.0, rmp=PAPER, mark=True, t=5):
        """A prayer slip hanging from (x, y) in direction deg."""
        q = local((x, y), deg - 90)
        m = self.poly(q((-w, 0), (w, 0), (w, l), (-w, l - 1)))
        self.flat(m, rmp, t)
        self.put(m & ~R.shift(m, 1, 0) & ~self.poly(q((-w, 0), (w, 0), (w, 1.5), (-w, 1.5))), rmp[t - 1])
        if mark and l >= 5:
            self.put(self.line(*q((0.2, 2), (0.2, l - 2.4))) & m, ROSE[3])
        return m

    def lamp(self, mask, hot=0.0):
        """An opening with light in it: a dark hole that fills with amber, then white."""
        self.ring(mask, INK)
        self.put(mask, VOID if hot <= 0.05 else A_M)
        if hot > 0.3:
            self.put(R.erode(mask), A_C)
        if hot >= 1:
            self.put(R.erode(mask), A_W)

    def eye(self, x, y, hot=0.0, w=2, h=2, shut=False):
        x, y = math.floor(x), math.floor(y)
        if shut:
            self.put(self.rect(x, y + h - 1, x + w - 1, y + h - 1), A_D)
            return
        if hot >= 1:
            self.put(self.rect(x - 1, y, x + w, y + h - 1) | self.rect(x, y - 1, x + w - 1, y + h), A_C)
        self.put(self.rect(x, y, x + w - 1, y + h - 1), A_W if hot >= 1 else A_C if hot > 0.3 else A_M)

    def arc(self, c, rx, ry, a0, a1, w=2.0, col=WIND, behind=True, n=24, tail=0.0):
        """A tapering stroke of torn air along an ellipse from a0 (thin) to a1 (thick), degrees."""
        m = R.empty(self.w, self.h)
        up, lo = [], []
        for i in range(n + 1):
            t = i / n
            a = math.radians(a0 + (a1 - a0) * t)
            k = w * (tail + (1 - tail) * t)
            up.append((c[0] + (rx + k * 0.3) * K.cos(a), c[1] + (ry + k * 0.3) * K.sin(a)))
            lo.append((c[0] + (rx - k) * K.cos(a), c[1] + (ry - k) * K.sin(a)))
        m = self.poly(up + lo[::-1])
        if behind:
            self.under(m, col)
        else:
            self.put(m, col)
        return m

    def puff(self, x, y, r, col=None):
        """Dust on the floor."""
        self.under(self.ell(x, y, r, r * 0.75), col or SAND[5])


def crumbs(p, least=12):
    """Bits smaller than `least` pixels go: a heap is made of chunks."""
    todo = p.rgba[..., 3] > 0
    while todo.any():
        y, x = (int(v[0]) for v in np.nonzero(todo))
        m = p.px(x, y)
        while True:
            g = R.dilate(m, diag=True) & todo
            if (g == m).all():
                break
            m = g
        if m.sum() < least:
            p.rgba[m] = 0
        todo &= ~m


def broken(src, seeds, floor, ground=True, tag="", steps=(0.38, 0.74, 1.0), dull_from=1, extra=None):
    """The last frames of a death: breaking, falling, a settled heap with its light gone."""
    out = []
    for k, t in enumerate(steps):
        p = G(src.w, src.h)
        shatter(p, src.pixels_(dull=k >= dull_from), seeds, t, floor)
        crumbs(p)
        if extra:
            extra(p, k)
        out.append(p.done(ground, f"{tag}.{k}"))
    return out


def by_name(fn):
    """{animation: frames} of a function that returns {animation: [G]}."""
    from . import pixels
    return lambda: {name: [pixels(f) for f in frames] for name, frames in fn().items()}
