"""The manifest of the light and atmosphere textures (`assets/lights/lights.json`), read by
`nodes/lighting.rs` and the backdrop. The textures are drawn in `redraw/lights.py` (the ruins'
and caverns' fog in `redraw/ruins_bg.py` and `redraw/crystal_bg.py`):

- `light_s.png` / `light_m.png` / `light_l.png`: white radial light falloffs for PointLight2D
  (96 / 160 / 256 px across, drawn at scale 1), the brightness in alpha.
- `light_glint.png`: a tight 32 px hot core (emissive props, projectiles).
- `fog_<biome>.png`: 640x120 low-lying haze band, horizontally tileable (semi-transparent).
- `shaft.png`: a 64x240 slanted light shaft, additive.
"""
from __future__ import annotations

import json
import os

LIGHT_SIZES = {"light_s": 96, "light_m": 160, "light_l": 256, "light_glint": 32}


def build(out_root):
    d = os.path.join(out_root, "lights")
    path = "res://assets/lights/{}.png".format
    meta = {"lights": {n: {"path": path(n), "radius": size // 2} for n, size in LIGHT_SIZES.items()},
            "fog": {b: path(f"fog_{b}") for b in ("ruins", "crystal", "foundry", "gale", "tide", "dusk", "eaves")},
            "shaft": path("shaft")}
    with open(os.path.join(d, "lights.json"), "w") as f:
        json.dump(meta, f, indent=2)
