"""The shared language of every effect sheet (fx_*.py). Rules: docs/ART_STYLE.md, "Effects".

Whose effect it is has to be read without its colour:

- **Friendly** (players, abilities, healing, pickups): smooth tapered curves, hollow in the middle, a pale
  core line inside a coloured body, four-point glints. `arc`, `glint`, `mote`.
- **Hostile** (enemy shots, blasts, spawns): angular shards with straight edges, points outwards, warm
  body with a dark `INK` or `CRIMSON[0]` edge, solid in the middle. `shard`, `burst`.

Flat tones, hard edges. Alpha comes in three steps only: SOLID, SMEAR (motion smear, body of a cloud) and
VEIL (the widest, thinnest part). No outline ring, no dither, no noise dissolve: an effect ends by thinning,
breaking into 2-5 px chunks and drifting apart.

**Limits** (checked by verify.py): at most `WHITE_MAX` near-white pixels in a frame, so no sheet can flash
the screen even when eight play at once; and the middle of an area effect stays open after its first two
frames, so players and wind-up poses inside it stay visible.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import CRIMSON, EMBER, GOLD, INK, MOSS, NAVY, STEEL, TEAL, VIOLET, Spr, hx

R = kit.R
SOLID, SMEAR, VEIL = 255, 150, 80
WHITE_MAX = 220                 # near-white (luminance >= 235), opaque pixels per frame
ROSE = kit.ramp("35173c", "68294c", "a0415a", "cf6a68", "eda287", "fbd9b4")
WIND = kit.ramp("16283e", "27566a", "4a94a0", "86cfc8", "c4f0e2", "f6fff4")      # Galewell breath
FROST = kit.ramp("1a2348", "2f4a80", "4f86bc", "86c0e0", "c2ecf4", "f8ffff")
SPORE = kit.ramp("1c2a38", "35503c", "5f8038", "94b440", "cadc6a", "f4f8b8")
BARK = kit.ramp("26162a", "4a2f33", "7c5038", "ae7c46", "d8b068", "f6e2a0")
STEELY = kit.ramp("23304e", "3d6078", "6a9cae", "a6d2d4", "dff4ea", "ffffff")      # blades in motion
DUST = kit.ramp("2b2440", "4b4160", "746a86", "a0979f", "cdc3b6", "ece2cc")


def a(col, alpha):
    """`col` at one of the three alpha steps."""
    assert alpha in (SOLID, SMEAR, VEIL)
    return (col[0], col[1], col[2], alpha)


def field(s, cx, cy):
    """(angle in degrees -180..180 with 0 = right and 90 = down, distance) of every pixel centre."""
    X, Y = R.grid(s.w, s.h)
    return np.round(np.degrees(np.arctan2(Y - cy, X - cx)), 6), np.round(np.hypot(X - cx, Y - cy), 6)


def arc(s, cx, cy, r, a0, a1, thick, lead=0.7, squash=1.0):
    """A tapered crescent from angle a0 to a1 (clockwise on screen when a1 > a0) with its outer edge at
    radius r. `lead` (0..1) is where along the sweep it is thickest: towards 1 = a blade's leading end.
    `squash` < 1 flattens it into a tilted ring. Returns the mask."""
    X, Y = R.grid(s.w, s.h)
    dx, dy = X - cx, (Y - cy) / squash
    ang = np.round(np.degrees(np.arctan2(dy, dx)), 6)
    d = np.round(np.hypot(dx, dy), 6)
    lo, hi = min(a0, a1), max(a0, a1)
    t = np.mod(ang - lo, 360.0) / max(hi - lo, 1e-6)
    inside = t <= 1.0
    if a1 < a0:
        t = 1.0 - t
    w = np.where(t < lead, t / max(lead, 1e-6), (1 - t) / max(1 - lead, 1e-6))
    w = np.round(np.clip(w, 0, 1) ** 0.6, 6) * thick
    return inside & (d <= r) & (d >= r - w) & (w >= 0.6)


def shell(mask, dx=0, dy=0, n=1):
    """The mask shrunk by n pixels and shifted: the inner core line of an arc."""
    m = mask
    for _ in range(n):
        m = R.erode(m)
    return R.shift(m, dx, dy) & mask


def glint(s, x, y, size, ramp=GOLD, core=5):
    """A four-point star: size 0 = one 2x2 mote, 1 = a plus, 2 = a plus with long arms, 3 = big."""
    x, y = int(x), int(y)
    if size <= 0:
        s.put(s.rect(x, y, x + 1, y + 1), ramp[4])
        return
    n = size
    s.put(s.rect(x - n, y, x + n, y) | s.rect(x, y - n, x, y + n), ramp[4])
    if n > 1:
        s.put(s.rect(x - 1, y - 1, x + 1, y + 1), ramp[3])
        s.put(s.rect(x - n + 1, y, x + n - 1, y) | s.rect(x, y - n + 1, x, y + n - 1), ramp[core])
    s.put(s.px((x, y)), ramp[core])


def mote(s, x, y, ramp=GOLD, tone=4, tall=False):
    """A drifting 2x2 (or 2x3) light."""
    s.put(s.rect(int(x), int(y), int(x) + 1, int(y) + (2 if tall else 1)), ramp[tone])


def shard(cx, cy, deg, r0, r1, width):
    """Points of a hostile spike from radius r0 to its tip at r1: a kite with straight edges."""
    base, tip = kit.polar(cx, cy, r0, deg), kit.polar(cx, cy, r1, deg)
    mid = kit.polar(cx, cy, r0 + (r1 - r0) * 0.3, deg)
    side = kit.polar(0, 0, width / 2, deg + 90)
    return [base, (mid[0] + side[0], mid[1] + side[1]), tip, (mid[0] - side[0], mid[1] - side[1])]


def edged(s, mask, body, edge=INK):
    """A hostile shape: `body` with a one pixel dark edge outside."""
    s.put(R.dilate(mask) & ~mask & ~s.alpha, edge)
    s.put(mask, body)


def near_white(rgba):
    """Opaque near-white pixels: what counts against WHITE_MAX."""
    c = rgba[..., :3].astype(np.int64)
    lum = (c[..., 0] * 299 + c[..., 1] * 587 + c[..., 2] * 114) // 1000
    return int(((rgba[..., 3] >= 200) & (lum >= 235)).sum())
