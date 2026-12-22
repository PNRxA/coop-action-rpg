"""World props: writes props/*.png + props.json. The shared props (chest, shrine, gate, spikes, drops ...
and the merchant) are drawn in redraw/; here the props of the other modules are collected."""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import artkit
import layout
import redraw

PROPS = {}

import world2_art as _w2  # noqa: E402
PROPS.update(_w2.PROPS)
import gale_art as _gale  # noqa: E402
PROPS.update(_gale.PROPS)
import trials_art as _trials  # noqa: E402
PROPS.update(_trials.PROPS)
import lodgings_art as _lodgings  # noqa: E402
PROPS.update(_lodgings.PROPS)


def _legacy(key, spec):
    rows = spec["rows"]()
    entry = {"sheet": f"res://assets/props/{key}.png", "cell": list(spec["cell"]),
             "columns": max(len(fr) for _, fr, _, _ in rows), "anchor": spec["anchor"],
             "collision": spec["collision"],
             "animations": {n: {"row": i, "frames": len(fr), "fps": fps, "loop": loop}
                            for i, (n, fr, fps, loop) in enumerate(rows)}}
    if "note" in spec:
        entry["note"] = spec["note"]
    return artkit.sheet_for(entry, {n: fr for n, fr, _, _ in rows}), entry


def build(out_root):
    d = os.path.join(out_root, "props")
    os.makedirs(d, exist_ok=True)
    new, frozen = redraw.tables()["PROPS"], layout.load()["props"]
    meta = {}
    for key in dict.fromkeys([*frozen, *PROPS]):
        if key in new:
            entry = dict(frozen[key])
            sheet = artkit.sheet_for(entry, new[key]())
        elif key in PROPS:
            sheet, entry = _legacy(key, PROPS[key])
        else:
            continue            # drawn elsewhere
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{key}.png"))
        meta[key] = entry
    with open(os.path.join(d, "props.json"), "w") as f:
        json.dump(meta, f, indent=2)
