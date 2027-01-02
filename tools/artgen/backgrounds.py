"""Writes the parallax backgrounds (640x360, horizontally tileable) and their manifest. The layers are
drawn in redraw/*_bg.py."""
from __future__ import annotations

import json
import os

from PIL import Image

import redraw

BW, BH = 640, 360


def build(out_root):
    d = os.path.join(out_root, "backgrounds")
    os.makedirs(d, exist_ok=True)
    meta = {"size": [BW, BH], "tile_x": True, "layers": []}
    table = redraw.tables()["BACKGROUNDS"]
    scale = {"far": 0.15, "mid": 0.4, "near": 1.25}
    for biome in ("ruins", "crystal", "foundry", "gale", "tide", "dusk", "eaves"):
        # (A zone may have layers of its own: `<biome>_bg_<layer>_<zone>`.)
        own = [n for n in table if n.startswith(f"{biome}_bg_") and n.count("_") > 2]
        for name in [f"{biome}_bg_{part}" for part in scale] + own:
            f = scale[name.split("_")[2]]
            fn = table[name]
            Image.fromarray(redraw.pixels(fn()), "RGBA").save(os.path.join(d, name + ".png"))
            meta["layers"].append({"name": name, "biome": biome, "path": f"res://assets/backgrounds/{name}.png",
                                   "suggested_motion_scale": f,
                                   "note": "draw in front of gameplay" if f > 1 else "behind gameplay"})
    with open(os.path.join(d, "backgrounds.json"), "w") as fh:
        json.dump(meta, fh, indent=2)
