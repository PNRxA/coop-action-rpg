"""Writes the parallax backgrounds (640x360, horizontally tileable) and their manifest. The layers are
drawn in redraw/*_bg.py, world2_art.py and gale_art.py."""
from __future__ import annotations

import json
import os

from PIL import Image

import redraw

BW, BH = 640, 360


def build(out_root):
    d = os.path.join(out_root, "backgrounds")
    os.makedirs(d, exist_ok=True)
    sets = [("ruins", [("ruins_bg_far", None, 0.15), ("ruins_bg_mid", None, 0.4),   # redraw/ruins_bg.py
                       ("ruins_bg_near", None, 1.25)]),
            ("crystal", [("crystal_bg_far", None, 0.15), ("crystal_bg_mid", None, 0.4),   # redraw/crystal_bg.py
                         ("crystal_bg_near", None, 1.25)])]
    import world2_art
    sets.append(world2_art.BACKGROUNDS)
    import gale_art
    sets.append(gale_art.BACKGROUNDS)
    sets.append(("tide", [("tide_bg_far", None, 0.15), ("tide_bg_mid", None, 0.4),   # redraw/tide_backdrop.py
                          ("tide_bg_near", None, 1.25)]))
    meta = {"size": [BW, BH], "tile_x": True, "layers": []}
    for biome, layers in sets:
        for name, fn, f in layers:
            fn = redraw.tables()["BACKGROUNDS"].get(name, fn)
            Image.fromarray(redraw.pixels(fn()), "RGBA").save(os.path.join(d, name + ".png"))
            meta["layers"].append({"name": name, "biome": biome, "path": f"res://assets/backgrounds/{name}.png",
                                   "suggested_motion_scale": f,
                                   "note": "draw in front of gameplay" if f > 1 else "behind gameplay"})
    with open(os.path.join(d, "backgrounds.json"), "w") as fh:
        json.dump(meta, fh, indent=2)
