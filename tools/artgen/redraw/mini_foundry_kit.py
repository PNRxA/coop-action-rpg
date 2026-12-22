"""What the Cinderworks' mini-bosses and rare foes share: ramps, the painter, fire, steam, deaths.

Soot, riveted iron and worn brass, with fire only where it burns: the tones of `E` 4..6 are the only ones
the automatic glow overlay takes. Built on the painter of redraw/tide_foes.py (tones cut from a light value,
rotated local coordinates).
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from palette import hx

from . import cinder_kit as C
from . import pixels
from . import tide_foes as T
from .tide_foes import ik, pol   # noqa: F401  (the kinds take them from here)

INK = K.INK


def shared(r):
    """A six-tone ramp as the painter wants it: 1 the seam, 2..6 the shades."""
    return dict(zip(range(1, 7), r))


SOOT, IRON, BRASS, CLAY, ASH, CLOTH, E, BONE, HIDE = (
    shared(r) for r in (C.SOOT, C.IRON, C.BRASS, C.CLAY, C.ASH, C.CLOTH, K.EMBER, K.BONE, K.LEATHER))
COAL = shared(K.ramp("120e1c", "1e1929", "2f283a", "463d4d", "675a62", "94847e"))      # coal and black fur
OUT_E = hx("3b2030")          # an ember gone out


def dim(r, k=1):
    """The same material further back: every tone k steps darker."""
    return {i: r[max(1, i - k)] for i in range(1, 7)}


def local(o, deg=0.0, sx=1.0, sy=1.0):
    """Points given around (0, 0), y down, as sheet points: scaled, turned clockwise, moved to `o`."""
    return lambda *pts: K.xform(pts, o, deg, sx, sy)


class F(T.Q):
    ink = INK
    seam = hx("1a1024")
    keep = (E[4], E[5], E[6], BRASS[6], IRON[6])

    def plate(self, pts, r, t=4, lit=1, low=1, seam=None, bound=None):
        """A flat plate: one tone, a lit run on its upper and right edge, a dark one underneath."""
        m = self.poly(pts) if isinstance(pts, (list, tuple)) else pts
        if bound is not None:
            m = m & bound
        if not m.any():
            return m
        self.ring(m, seam or r[1])
        self.put(m, r[t])
        if low:
            self.put(m & ~R.shift(m, 0, -1), r[max(2, t - low)])
        if lit:
            self.put(m & ~R.shift(m, 0, 1), r[min(6, t + lit)])
        return m

    def fire(self, m, heat=1.0, f=0, outline=None):
        """Burning coals behind a hole: brightest low and in the middle. 0 = out, 1 = a good fire, 2 = white."""
        if not m.any():
            return m
        if outline is not None:
            self.ring(m, outline)
        ys, xs = np.nonzero(m)
        X, Y = R.grid(self.w, self.h)
        h = max(1.0, ys.max() - ys.min() + 1.0)
        d = K.depth_in(m)
        v = d / max(1.0, d.max()) * 0.6 + (Y - ys.min()) / h * 0.4 + 0.08 * K.nsin(X * 1.3 + f * 1.571)
        v = v + heat * 0.8 - 0.8
        cols = (E[1], E[2], E[3], E[4], E[5], E[6])
        k = np.digitize(np.round(v, 6), (-0.45, 0.0, 0.32, 0.62, 1.15))
        k = K.merge_specks(k, m, 2)
        for i in range(6):
            self.put(m & (k == i), cols[i])
        return m

    def steam(self, x, y, r, soft=False):
        """One round puff, flat, lit from above; no ink, it is only air."""
        m = self.ell(x, y, r, r * 0.86)
        self.put(m, ASH[4 if soft else 5])
        self.put(m & ~self.ell(x + r * 0.3, y - r * 0.35, r * 0.95, r * 0.8), ASH[3 if soft else 4])
        return m

    def rivets(self, pts, r, t=6):
        """Two-pixel rivets: a lit head and its shadow."""
        for x, y in pts:
            x, y = math.floor(x), math.floor(y)
            self.put(self.px(x, y) & (self.rgba[..., 3] > 0), r[t])
            self.put(self.px(x, y + 1) & (self.rgba[..., 3] > 0), r[2])

    def cold(self):
        """Every fire in the picture goes out."""
        for a, b in ((E[6], ASH[4]), (E[5], CLAY[4]), (E[4], CLAY[3]), (E[3], CLAY[2]), (E[2], OUT_E)):
            self.rgba[np.all(self.rgba == np.array(a, np.uint8), axis=-1)] = b

    def copy_(self, cold=False):
        p = F(self.w, self.h)
        p.rgba = self.rgba.copy()
        if cold:
            p.cold()
        return p


def _bulk(m):
    """The big pieces of a mask: scraps under a quarter of the largest go."""
    left, found = m.copy(), []
    while left.any():
        y, x = (int(v[0]) for v in np.nonzero(left))
        k = np.zeros_like(m)
        k[y, x] = True
        while True:
            n = R.dilate(k, diag=True) & left
            if n.sum() == k.sum():
                break
            k = n
        found.append(k)
        left &= ~k
    top = max((int(k.sum()) for k in found), default=0)
    out = np.zeros_like(m)
    for k in found:
        if 4 * int(k.sum()) >= top:
            out |= k
    return out


def fall_apart(src, parts, floor, steps=(0.3, 0.62, 0.88, 1.0), cold_from=2, ground=True, tag="", extra=None):
    """The last frames of a death: whole parts come off, fall and settle, then the fire goes out.

    parts: (region, drift, turn in degrees, height it finally lies above the floor), back first; region is a mask or
    (x, y, r) and takes what the parts after it leave. A region of None takes the rest."""
    a = src.rgba[..., 3] > 0
    rim = np.all(src.rgba == np.array(INK, np.uint8), axis=-1) & R.dilate(~a, diag=True)
    left, own = a & ~rim, {}
    for i in range(len(parts) - 1, -1, -1):
        g = parts[i][0]
        if g is not None:
            own[i] = left & (src.ell(g[0], g[1], g[2], g[2]) if isinstance(g, tuple) else g)
            left &= ~own[i]
    own.update({i: left for i, q in enumerate(parts) if q[0] is None})
    own = {i: _bulk(m) for i, m in own.items()}
    X, Y = R.grid(src.w, src.h)
    out = []
    for k, t in enumerate(steps):
        p, art = F(src.w, src.h), src.copy_(k >= cold_from).rgba
        for i, (_, drift, turn, rest) in enumerate(parts):
            m = own[i]
            if m.sum() < 4:
                continue
            ys, xs = np.nonzero(m)
            cx, cy = round((xs.min() + xs.max() + 1) / 2 * 2) / 2, round((ys.min() + ys.max() + 1) / 2 * 2) / 2
            g = math.radians(turn * t)
            c, s = K.cos(g), K.sin(g)
            low = ((xs + 0.5 - cx) * s + (ys + 0.5 - cy) * c).max()
            nx = round(cx + drift * (1 - (1 - t) ** 1.6) - cx) + cx
            end = floor - rest - low
            ny = round(min(cy + (end - cy) * t ** 1.8 - (6.0 * K.sin(math.pi * min(1.0, t * 1.1)) if drift else 0), floor - low) - cy) + cy
            dx, dy = X - nx, Y - ny
            ux, uy = np.floor(cx + dx * c + dy * s).astype(int), np.floor(cy - dx * s + dy * c).astype(int)
            ok = (ux >= 0) & (ux < p.w) & (uy >= 0) & (uy < p.h)
            ux, uy = np.clip(ux, 0, p.w - 1), np.clip(uy, 0, p.h - 1)
            hit = ok & m[uy, ux]
            p.put(R.dilate(hit) & ~hit, INK)
            p.rgba[hit] = art[uy, ux][hit]
        if extra:
            extra(p, k)
        out.append(p.done(ground, f"{tag}.death{k + 2}"))
    return out


def rows(fn):
    """{animation: frames} of a function that returns the same with painters."""
    return lambda: {name: [pixels(getattr(f, "rgba", f)) for f in frames] for name, frames in fn().items()}


BEAT = (0, 1, 1, 0)
