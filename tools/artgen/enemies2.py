"""Helpers and ramps the act 3 and act 4 enemies still share (enemies3.py, enemies4.py): dissolve,
shift. The first biome's enemies are in redraw/; this file goes when the last old kind does."""
from __future__ import annotations

import numpy as np

import raster as R
from painter import ramp
from palette import *  # noqa: F401,F403
from enemies import STONE_R, MOSS_R, FLESH_R, AMBER_R, FUR_R, WING_R, EYE_R  # noqa: F401

EMBER_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)


def _noise(w, h, seed):
    X, Y = R.grid(w, h)
    return np.vectorize(lambda x, y: R.hash01(int(x), int(y), seed))(X, Y)


def _fade(p, amt, seed=3, spark=None):
    if amt <= 0:
        return
    alive = p.rgba[..., 3] > 0
    n = _noise(p.w, p.h, seed)
    p.rgba[alive & (n < amt)] = 0
    if spark is not None:
        p.rgba[alive & (n >= amt) & (n < amt + 0.06)] = spark


def _shift(p, dx, dy=0):
    p.rgba = np.roll(np.roll(p.rgba, dy, axis=0), dx, axis=1)
    if dx > 0:
        p.rgba[:, :dx] = 0
    elif dx < 0:
        p.rgba[:, dx:] = 0
    if dy > 0:
        p.rgba[:dy] = 0
    elif dy < 0:
        p.rgba[dy:] = 0
