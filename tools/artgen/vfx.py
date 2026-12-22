"""Effect sheets (`assets/vfx/`) and their manifest `vfx.json` (docs/ASSETS.md, "VFX").

The drawings are the VFX tables of `redraw/fx_*.py`; the shape language they share is in
`redraw/fx_kit.py`. Row names, frame counts and speeds in the manifest come from the tables.
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import redraw


def lay_out(name, entry, rows):
    """The sheet of one effect: a row of cells per named row."""
    cw, ch = entry["cell"]
    n = len(next(iter(rows.values())))
    sheet = np.zeros((ch * len(rows), cw * n, 4), dtype=np.uint8)
    for r, (row, frames) in enumerate(rows.items()):
        assert len(frames) == n, f"{name}/{row}: {len(frames)} frames, not {n}"
        for c, f in enumerate(frames):
            f = redraw.pixels(f)
            assert f.shape == (ch, cw, 4), f"{name}/{row}/{c}: {f.shape[1]}x{f.shape[0]}, cell {cw}x{ch}"
            sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = f
    return sheet, n


def build(out_root):
    d = os.path.join(out_root, "vfx")
    os.makedirs(d, exist_ok=True)
    meta = {}
    for name, e in sorted(redraw.tables()["VFX"].items()):
        art = e["draw"]()
        named = isinstance(art, dict)
        rows = art if named else {"": art}
        sheet, n = lay_out(name, e, rows)
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, name + ".png"))
        meta[name] = {"cell": list(e["cell"]), "anchor": list(e["anchor"]), "frames": n, "fps": e["fps"],
                      "loop": e["loop"]}
        if named:
            meta[name]["rows"] = {row: r for r, row in enumerate(rows)}
        meta[name] |= {k: e[k] for k in ("glyphs", "advance", "note") if k in e}
    with open(os.path.join(d, "vfx.json"), "w") as f:
        json.dump(meta, f, indent=2)
