"""Light and atmosphere textures (`assets/lights/`), used by `nodes/lighting.rs` and the backdrop.

- `light_s.png` / `light_m.png` / `light_l.png`: white radial light falloffs for PointLight2D
  (96 / 160 / 256 px across, drawn at scale 1). The falloff is quantised into a few bands with an
  ordered (Bayer) dither between them, so light pools look like pixel art instead of a smooth
  airbrush.
- `light_glint.png`: a tight 32 px hot core (emissive props, projectiles).
- `fog_<biome>.png`: 640x120 low-lying haze band, horizontally tileable (semi-transparent).
- `shaft.png`: a 64x240 slanted light shaft (god ray), additive, dithered edges.

Everything is deterministic and white/neutral; colour comes from the light/sprite in-engine.
"""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image


BAYER4 = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]], float) / 16.0

LIGHT_SIZES = {"light_s": 96, "light_m": 160, "light_l": 256, "light_glint": 32}


def _falloff(d):
    """Smooth falloff for normalised distance d (0 centre .. 1 edge)."""
    d = np.clip(d, 0.0, 1.0)
    return (1.0 - d) ** 1.15


def light_texture(size, levels=6, cell=2, edge=0.3):
    """Radial light in `levels` flat bands; only a narrow strip (`edge` of a band) at each band
    boundary is Bayer-dithered, `cell` px per dither cell (2 = chunky at 1x)."""
    c = (size - 1) / 2.0
    ys, xs = np.mgrid[0:size, 0:size].astype(float)
    d = np.hypot(xs - c, ys - c) / (size / 2.0)
    q = _falloff(d) * levels
    base = np.floor(q)
    f = q - base
    th = BAYER4[(ys // cell).astype(int) % 4, (xs // cell).astype(int) % 4]
    up = ((f - (1.0 - edge)) / edge) > th
    out = np.minimum(base + up, levels) / levels
    a = np.zeros((size, size, 4), np.uint8)
    a[..., 0:3] = 255
    # White, falloff in alpha (Godot multiplies the light by the texture's alpha).
    a[..., 3] = np.clip(out * 255.0, 0, 255).astype(np.uint8)
    return a


def fog_texture(biome, w=640, h=120):
    """A low haze band: dense at the bottom, wispy at the top, with slow horizontal swells.
    Periodic in x (tiles). Alpha only; RGB carries the biome's haze colour."""
    col = {"ruins": (150, 140, 190), "crystal": (120, 170, 220), "foundry": (200, 120, 90),
           "gale": (170, 205, 210), "tide": (70, 118, 98)}[biome]
    xs = np.arange(w)
    ys = np.arange(h)[:, None]
    # periodic swells
    sw = (0.5 + 0.25 * np.sin(xs / w * 2 * math.pi * 3 + 0.7) + 0.15 * np.sin(xs / w * 2 * math.pi * 7 + 2.1)
          + 0.1 * np.sin(xs / w * 2 * math.pi * 13))
    top = h * (0.25 + 0.35 * (1 - sw))           # where the fog begins, per column
    t = np.clip((ys - top) / np.maximum(h - top, 1), 0, 1)
    dens = t ** 1.3 * 0.55
    th = BAYER4[(ys // 2).astype(int) % 4, (xs[None, :] // 2) % 4]
    q = np.floor(dens * 6 + th) / 6.0           # banded + dithered alpha
    a = np.zeros((h, w, 4), np.uint8)
    a[..., 0], a[..., 1], a[..., 2] = col
    a[..., 3] = np.clip(q * 255, 0, 160).astype(np.uint8)
    return a


def shaft_texture(w=64, h=240):
    """A slanted god ray: bright at the top, fading down; dithered soft edges."""
    a = np.zeros((h, w, 4), np.uint8)
    a[..., 0:3] = 255
    for y in range(h):
        cx = 18 + (w - 36) * (y / h)            # leans to the right going down
        half = 7 + 9 * (y / h)
        fade = (1 - y / h) ** 1.2
        for x in range(w):
            e = 1 - abs(x - cx) / half
            if e <= 0:
                continue
            v = min(1.0, e * 1.6) * fade * 0.5
            th = BAYER4[(y // 2) % 4, (x // 2) % 4]
            v = math.floor(v * 5 + th) / 5.0
            a[y, x, 3] = int(np.clip(v * 255, 0, 255))
    return a


def build(out_root):
    d = os.path.join(out_root, "lights")
    os.makedirs(d, exist_ok=True)
    meta = {"lights": {}, "fog": {}, "shaft": "res://assets/lights/shaft.png"}
    for name, size in LIGHT_SIZES.items():
        glint = name == "light_glint"
        Image.fromarray(light_texture(size, 4 if glint else 6, 1 if glint else 2), "RGBA").save(
            os.path.join(d, f"{name}.png"))
        meta["lights"][name] = {"path": f"res://assets/lights/{name}.png", "radius": size // 2}
    for b in ("ruins", "crystal", "foundry", "gale", "tide"):
        Image.fromarray(fog_texture(b), "RGBA").save(os.path.join(d, f"fog_{b}.png"))
        meta["fog"][b] = f"res://assets/lights/fog_{b}.png"
    Image.fromarray(shaft_texture(), "RGBA").save(os.path.join(d, "shaft.png"))
    with open(os.path.join(d, "lights.json"), "w") as f:
        json.dump(meta, f, indent=2)


if __name__ == "__main__":
    import sys
    build(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "..", "godot", "assets"))
