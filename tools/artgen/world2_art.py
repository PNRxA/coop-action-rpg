"""What is left of the Cinderworks' first drawing (the art is in redraw/foundry_props.py and
redraw/foundry_bg.py): which sheet edges its props may touch, the order of its backdrop layers, and the
640-periodic helpers `gale_art.py` still uses.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R

EDGE_OK = {"waypoint": ("bottom",), "steam_vent": ("bottom", "top"), "steam_column": ("top", "bottom"),
           "crumble_ledge": ("top", "left", "right"), "conveyor": ("left", "right", "bottom"),
           "furnace": ("bottom",), "anvil_stack": ("bottom",), "crucible": ("bottom",),
           "chain_hoist": ("top",), "pipe_valve": ("bottom",)}


# ---------------------------------------------------------------------------
# Backgrounds (640x360, tileable horizontally)
# ---------------------------------------------------------------------------

BW, BH = 640, 360


def _periodic(x, seed, terms=((1, 1.0), (2, 0.5), (3, 0.35), (5, 0.2), (8, 0.12), (13, 0.06))):
    v = 0.0
    for k, a in terms:
        ph = R.hash01(seed, k) * 2 * math.pi
        v += a * math.sin(2 * math.pi * k * x / BW + ph)
    return v


def _wrap_poly(img, pts, col):
    for ox in (-BW, 0, BW):
        m = R.polygon(BW, BH, [(x + ox, y) for x, y in pts])
        img[m] = col


def _wrap_rect(img, x0, y0, x1, y1, col):
    for ox in (-BW, 0, BW):
        a, b = max(0, int(x0 + ox)), min(BW, int(x1 + ox))
        if a < b:
            img[max(0, int(y0)):min(BH, int(y1)), a:b] = col


def _vgrad(stops):
    """Vertical gradient image (BH x BW) from (t, colour) stops, 2x2-dithered between bands."""
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    for y in range(BH):
        t = y / (BH - 1)
        for i in range(len(stops) - 1):
            if stops[i][0] <= t <= stops[i + 1][0]:
                a, b = stops[i], stops[i + 1]
                f = (t - a[0]) / max(b[0] - a[0], 1e-6)
                break
        for x in range(BW):
            thr = ((x % 2) * 2 + (y % 2)) / 4.0 + 0.125
            img[y, x] = b[1] if f > thr * 0.9 + 0.05 else a[1]
    return img


BACKGROUNDS = ("foundry", [("foundry_bg_far", None, 0.15), ("foundry_bg_mid", None, 0.4),
                           ("foundry_bg_near", None, 1.25)])
