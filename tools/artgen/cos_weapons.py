"""Round-3 weapon skins: three themed skins per weapon class (Mossbound, Geode, Cinderforged),
appearance-only, unlocked by weapon-skill milestones. A skin is the class's base shape
re-materialled (palette swap) plus an accent; the Geode and Cinder edges glow in the dark.

Variant numbers: 9 + theme * 8 + class index (class index = base variant - 1), so
`(variant - 1) % 8` is always the weapon class (see `logic/cosmetics.rs`).
"""
from __future__ import annotations

import numpy as np

import raster as R
import parts as P
from palette import (STEEL_RAMP, GOLD_RAMP, WOOD_RAMP, LEATHER_RAMP, CRYSTAL_RAMP, INK, WHITE, hx)

W = H = P.W

MOSS_BLADE = {1: INK, 2: hx("2c4a3c"), 3: hx("2c4a3c"), 4: hx("5a8a5c"), 5: hx("9cc48a"), 6: hx("d8f0b0")}
MOSS_GRIP = {1: INK, 2: hx("2a2a1e"), 3: hx("3c3a26"), 4: hx("5c5634"), 5: hx("7c7448"), 6: hx("7c7448")}
GEODE_BLADE = CRYSTAL_RAMP
GEODE_GRIP = {1: INK, 2: hx("2c2838"), 3: hx("454055"), 4: hx("615a72"), 5: hx("837a92"), 6: hx("c8bccf")}
CINDER_BLADE = {1: INK, 2: hx("1e1a22"), 3: hx("2c2832"), 4: hx("454048"), 5: hx("6a6068"), 6: hx("ffb060")}
CINDER_GRIP = {1: INK, 2: hx("5a2632"), 3: hx("7a3a2c"), 4: hx("a85a32"), 5: hx("d49a3a"), 6: hx("f5d27a")}

THEMES = [
    ("Mossbound", MOSS_BLADE, GOLD_RAMP, MOSS_GRIP, False),
    ("Geode", GEODE_BLADE, GEODE_GRIP, GEODE_GRIP, True),
    ("Cinderforged", CINDER_BLADE, CINDER_GRIP, CINDER_GRIP, True),
]


def _remap(cv, src, dst):
    for k in range(2, 7):
        c = np.array(src[k], dtype=np.uint8)
        m = np.all(cv.rgba == c, axis=-1)
        cv.rgba[m] = dst[k]


def skin(base_fn, blade, accent, grip, glow, theme):
    def draw(sk, cv, v):
        base_fn(sk, cv, v)
        # blade first (STEEL_RAMP and CRYSTAL_RAMP share their highlight colour)
        edge = np.all(cv.rgba == np.array(WHITE, dtype=np.uint8), axis=-1)
        _remap(cv, STEEL_RAMP, blade)
        _remap(cv, CRYSTAL_RAMP, blade)
        _remap(cv, GOLD_RAMP, accent)
        _remap(cv, WOOD_RAMP, grip)
        _remap(cv, LEATHER_RAMP, grip)
        if glow:
            cv.rgba[edge] = blade[6]
            cv.paint(edge, ch=P.TRIM, glow=True)
        if theme == "Mossbound":
            # a tuft of moss on the guard / head
            hd = sk.hand_f
            d = R.angdir(sk.weapon_dir)
            p = (hd[0] + d[0] * 2.0, hd[1] + d[1] * 2.0)
            m = R.ellipse(W, H, p[0], p[1] - 0.6, 1.2, 0.8) & ~(cv.rgba[..., 3] > 0)
            cv.put(m, hx("8cc25a"), 6)
    return draw


def register(V):
    base = [V["weapon"][i] for i in range(8)]
    for name, blade, accent, grip, glow in THEMES:
        for (bname, fn) in base:
            V["weapon"].append((f"{name} {bname}", skin(fn, blade, accent, grip, glow, name)))
