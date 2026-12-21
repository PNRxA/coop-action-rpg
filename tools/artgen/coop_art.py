"""Co-op props: the world-event beacon (a tall iron lantern post on a stone foot that the
event's creatures converge on). Registered into props.PROPS (props/event_beacon.png)."""
from __future__ import annotations

import math

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
IRON_R = ramp(NIGHT, STONE_D, STEEL_D, STEEL, STEEL_L)
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)


def beacon(state="lit", f=0):
    """32x64: stone foot, iron post with two collars, a caged lantern on top.
    state: dormant (cold, unlit), lit (flame + halo), triumph (bright, rays)."""
    p = Painter(32, 64)
    foot = p.poly([(6, 63), (8, 57), (24, 57), (26, 63)])
    p.seg(foot, STONE_R, top=1, bottom=1, back=1,
          details=[(p.line((9, 60), (23, 60)), 2)])
    post = p.rect(14, 24, 18, 57)
    p.seg(post, IRON_R, top=0, bottom=0, back=1)
    for y in (34, 47):
        collar = p.rect(12, y, 20, y + 2)
        p.seg(collar, GOLD_R, top=1, bottom=1, back=0)
    # Arms holding the cage.
    p.put(p.line((10, 24), (22, 24)) | p.line((10, 25), (22, 25)), STEEL_D)
    cage = p.poly([(9, 23), (11, 9), (21, 9), (23, 23)])
    roof = p.poly([(8, 9), (16, 2), (24, 9)])
    lit = state != "dormant"
    if lit:
        fl = [0.0, 0.7, 1.2, 0.5, -0.4, 0.3][f % 6]
        # Halo behind everything (alpha only where the sprite is still clear).
        clear = p.rgba[..., 3] == 0
        # (Within the 32 px cell: the halo may not touch its edges.)
        halo_r = (14.0 if state == "triumph" else 12.5) + (f % 3) * 0.5
        p.put(p.ell(16, 16, halo_r, halo_r) & clear & ~p.ell(16, 16, halo_r - 3, halo_r - 3), (245, 196, 90, 45))
        p.put(p.ell(16, 16, halo_r - 3, halo_r - 3) & clear, (245, 196, 90, 80))
        if state == "triumph":
            for k in range(8):
                a = k * math.pi / 4 + f * 0.13
                ray = p.line((16 + 9 * math.cos(a), 16 + 9 * math.sin(a)),
                             (16 + 14 * math.cos(a), 16 + 14 * math.sin(a)))
                p.put(ray & clear, (251, 234, 166, 200))
        glass = cage
        p.put(glass, (122, 70, 40, 255))
        p.put(p.ell(16, 17, 6, 6) & glass, (178, 102, 48, 255))
        h = 9 + fl
        outer = p.poly([(12, 21), (16 + fl * 0.6, 21 - h), (20, 21)]) | p.ell(16, 19, 4, 2.5)
        inner = p.poly([(14, 21), (16 - fl * 0.3, 21 - h * 0.6), (18, 21)]) | p.ell(16, 19.5, 2.2, 1.5)
        p.seg(outer, FLAME_R, top=0, bottom=0, back=0, outline=False, details=[(outer, 4)])
        p.put(inner, CREAM)
        p.put(p.ell(16, 19.5, 1, 0.8), WHITE)
    else:
        p.put(cage, (58, 52, 74, 255))
        p.put(p.ell(16, 20, 2, 1.2), STONE_L)
    # Cage bars over the glass.
    bars = p.line((12, 10), (11, 22)) | p.line((20, 10), (21, 22))
    p.put(bars & cage, INK)
    p.put(R.dilate(cage) & ~cage & ~roof & (p.rgba[..., 3] < 200), INK)
    p.seg(roof, IRON_R, top=1, bottom=0, back=1)
    p.put(p.ell(16, 2, 1.5, 1.5), GOLD_L if lit else STEEL)
    return p.rgba


PROPS = {
    "event_beacon": dict(cell=(32, 64), anchor=[16, 63], collision=None, rows=lambda: [
        ("dormant", [beacon("dormant")], 1, False),
        ("lit", [beacon("lit", f) for f in range(6)], 9, True),
        ("triumph", [beacon("triumph", f) for f in range(6)], 12, True)],
        note="world-event beacon (Lantern Vigil / Elite Hunt ground); creatures converge on it"),
}

# The stone foot stands on the cell's bottom row (the anchor).
EDGE_OK = {k: ("bottom",) for k in PROPS}
