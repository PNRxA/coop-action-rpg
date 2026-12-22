"""The Galewell's own materials and a few helpers shared by its modules (tiles, backdrop, props,
enemies, the Soughmother). No art in here.

The biome in one line: a pale, wind-cut sandstone throat in cold dawn light, frosted sage on every
ledge, rose prayer cloth on ropes. The air is teal and quiet; whatever matters in play is warm
(bone, rose, lamp light) or outlined in ink, so it stands off the teal.
"""
from __future__ import annotations

import artkit as K
import raster as R

SAND = K.ramp("241b35", "43344a", "6c5760", "9c8274", "cbb08c", "eedcb4")     # wind-worn bone sandstone
SAGE = K.ramp("162a38", "28494f", "467066", "749a7c", "adc79a", "dfe9c2")     # frosted lichen and grass
ROSE = K.ramp("2e1234", "5e2048", "98385a", "c95e6c", "e9948a", "fbd0b0")     # prayer cloth
PLUME = K.ramp("1b1534", "2e2a56", "464a7e", "6a78a4", "9db0c6", "dbe6dc")    # storm-blue feather and hide
ROPE = K.ramp("261a30", "4a3440", "785a50", "a88662", "d2b684", "f0deb0")
AIR = K.ramp("101c2b", "162a39", "1d3a48", "284b57", "355f68", "4a7a7d")      # backdrop only: dawn teal
SAFFRON = K.GOLD                                                              # second cloth colour, sparingly
WISP = K.TEAL                                                                 # eyes, wards, wind magic


def add(s, mask, seam=None):
    """Outline ring for a new part: ink against the background, a dark seam where it crosses what
    is already drawn. Paint the part itself afterwards (`s.solid(..., outline=None)`)."""
    ring = R.dilate(mask) & ~mask
    old = s.alpha
    s.put(ring & ~old, K.INK)
    if seam is not None:
        s.put(ring & old, seam)


def part(s, mask, ramp, seam=None, **kw):
    """`add` and `solid` in one: a shaded part with ink outside and `seam` (default: the ramp's
    darkest tone) inside the sprite."""
    if mask.any():
        add(s, mask, ramp[0] if seam is None else seam)
        s.solid(mask, ramp, outline=None, **kw)
