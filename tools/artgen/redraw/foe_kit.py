"""What the ordinary foes share to move by: tweens between hand-placed shapes, the other way round for a turn, and
the streaks of something fast. Bodies, poses and timing are each kind's own (one module a kind)."""
from __future__ import annotations

import copy

import numpy as np

import artkit as K
import raster as R


def mix(a, b, t):
    """Between two shapes of the same make (numbers, points, lists of them), `t` of the way."""
    if isinstance(a, (tuple, list)):
        return tuple(mix(x, y, t) for x, y in zip(a, b, strict=True))
    return a + (b - a) * t


def mirrored(s, ax):
    """The sprite the other way round, about the feet at column `ax` of its cell, as the game turns it."""
    o = copy.copy(s)
    o.rgba = np.zeros_like(s.rgba)
    for x in range(s.w):
        to = 2 * ax - 1 - x
        if 0 <= to < s.w:
            o.rgba[:, to] = s.rgba[:, x]
    return o


def streaks(s, *runs):
    """What the eye keeps of something fast: lines (x0, y0, x1, y1, colour) behind it, without an outline."""
    for x0, y0, x1, y1, col in runs:
        m = s.line((x0, y0), (x1, y1))
        s.put(m & ~s.alpha, col)


def under(s, mask, col):
    """Paints only where nothing is yet, with a ring of ink."""
    free = ~s.alpha
    s.put(R.dilate(mask) & ~mask & free, K.INK)
    s.put(mask & free, col)


def roomy(painter, w, h, ox, oy):
    """A canvas of a painter that knows `at`, whose poses are written from (ox, oy) on."""
    p = painter(w, h)
    p.at = (ox, oy)
    return p


def apart(fall_apart, src, seeds, floor, extra=None, **k):
    """A kit's `fall_apart` for a drawing in a roomier cell: seeds, floor and what `extra` draws stay in the pose's pixels."""
    ox, oy = src.at

    def more(p, i):
        p.at = (ox, oy)
        extra(p, i)
    return fall_apart(src, tuple((a + ox, b + oy, *c) for a, b, *c in seeds), floor=floor + oy, **({"extra": more} if extra else {}), **k)
