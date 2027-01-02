"""Lamps of one's own (docs/OWN_LAMPS.md, docs/ASSETS.md): writes lamps/*.png + lamps/lamps.json. Drawn in redraw/own_lamps.py.

heads.png has a row for each head: dark, then three frames for each light; heads_glow.png the same with the glass alone. The order of
feet, heads, lights and hung things is that of `logic/lamps/parts.rs` (a test there compares them): append only."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import artkit as K

WHYS = ("dry", "nested", "crooked", "choked", "shy", "named")
# Each light as six tones, and what it throws on the world around it.
GLASSES = [
    ("amber", K.EMBER, (255, 200, 120)),
    ("honey", K.ramp("3a2430", "7a5238", "bd8e4c", "ecc978", "faecb4", "fffdec"), (255, 228, 176)),
    ("teal", K.TEAL, (120, 226, 206)),
    ("rose", K.ramp("2e1230", "6a2a4c", "a8506c", "dc8a92", "f6c0b4", "fff0e0"), (244, 168, 178)),
    ("violet", K.VIOLET, (186, 150, 236)),
    ("sea", K.ramp("121838", "1f3468", "2f5c9c", "4f92c8", "92cce4", "e0f8f8"), (124, 178, 244)),
    ("leaf", K.ramp("16302c", "2c5a3c", "548a48", "8cba5c", "c6e08c", "f4fad0"), (190, 226, 140)),
    ("moon", K.ramp("201f38", "3e4464", "6a7494", "9ca8c0", "ccd6e0", "f8fcff"), (206, 216, 240)),
]


def _dye(a, ramp):
    from redraw.own_lamps import GL
    a = a.copy()
    glass = np.zeros(a.shape[:2], bool)
    for g, c in zip(GL, ramp):
        m = np.all(a == np.array(g, np.uint8), axis=-1)
        a[m] = c
        glass |= m
    return a, np.where(glass[..., None], a, 0).astype(np.uint8)


def _flame(a):
    """Where a head's flame is: (x from its middle, y from its foot)."""
    from redraw.own_lamps import GL, HEAD
    y, x = np.nonzero(np.all(a == np.array(GL[5], np.uint8), axis=-1))
    return [int(round(x.mean())) - HEAD // 2, int(round(y.mean())) - HEAD]


def _hung_icon(a):
    out = np.zeros((24, 24, 4), np.uint8)
    out[:a.shape[0], 4:4 + a.shape[1]] = a
    return out


def _sheet(rows):
    return np.concatenate([np.concatenate(r, axis=1) for r in rows], axis=0).astype(np.uint8)


def build(out_root):
    from redraw import own_lamps as L
    d = os.path.join(out_root, "lamps")
    os.makedirs(d, exist_ok=True)
    out = {}
    feet = [L.raised(k, *fn()) for k, fn in L.FEET]
    out["feet"] = [[a for a, _ in feet]]
    plain, glow = [], []
    for _, fn in L.HEADS:
        row = [_dye(L.roomy(fn(0)), L.COLD)[0]]
        lit = [np.zeros_like(row[0])]
        for _, ramp, _ in GLASSES:
            for f in range(3):
                a, g = _dye(L.roomy(fn(f)), ramp)
                row.append(a)
                lit.append(g)
        plain.append(row)
        glow.append(lit)
    out["heads"], out["heads_glow"] = plain, glow
    out["hung"] = [[L.larger(k, fn(f)) for f in range(4)] for k, fn in L.HUNG]
    out["bar"] = [[L.bar(n).rgba] for n in (1, 2, 3, 4)]
    out["dead"] = [[L.shorter(L.dead(r, w)) for w in WHYS] + [L.shorter(L.dead(r, "", True))] for r in L.REGIONS]
    out["knot"] = [[L.knot().rgba]]
    out["moth"] = [[L.moth(0).rgba, L.moth(1).rgba]]
    out["left"] = [[L.left_things(k).rgba for k in range(3)]]
    out["pool"] = [[L.pool()]]
    # The strip's pictures, a row for each of its cells.
    none = np.zeros((24, 24, 4), np.uint8)
    hung = [none] + [_hung_icon(r[0]) for r in out["hung"]]
    icons = [[L.small(a) for a, _ in feet], [L.small(r[1]) for r in plain], [_dye(L.drop().rgba, c)[0] for _, c, _ in GLASSES], hung, [L.page().rgba]]
    most = max(len(r) for r in icons)
    out["icons"] = [r + [none] * (most - len(r)) for r in icons]
    for name, rows in out.items():
        Image.fromarray(_sheet(rows), "RGBA").save(os.path.join(d, f"{name}.png"))
    meta = {
        "feet": [{"key": k, "top": top - L.FOOT_H} for (k, _), (_, top) in zip(L.FEET, feet)],
        "heads": [k for k, _ in L.HEADS],
        "flames": [_flame(L.roomy(fn(0))) for _, fn in L.HEADS],
        "glasses": [{"key": k, "light": list(c)} for k, _, c in GLASSES],
        "hung": [k for k, _ in L.HUNG],
        "hooks": list(L.HOOKS),
        "regions": list(L.REGIONS),
        "whys": list(WHYS),
    }
    with open(os.path.join(d, "lamps.json"), "w") as f:
        json.dump(meta, f, indent=1)
        f.write("\n")
