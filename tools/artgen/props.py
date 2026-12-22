"""World props: writes props/*.png + props.json. They are drawn in redraw/; cells, rows and frame counts are
in layout.json."""
from __future__ import annotations

import json
import os

from PIL import Image

import artkit
import layout
import redraw


def build(out_root):
    d = os.path.join(out_root, "props")
    os.makedirs(d, exist_ok=True)
    new, frozen = redraw.tables()["PROPS"], layout.load()["props"]
    meta = {}
    for key in frozen:
        entry = dict(frozen[key])
        sheet = artkit.sheet_for(entry, new[key]())
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        meta[key] = entry
    with open(os.path.join(d, "props.json"), "w") as f:
        json.dump(meta, f, indent=2)
