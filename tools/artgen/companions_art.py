"""The manifest of the companions (`companions/companions.json`): 16x16 cells, anchor (8, 15) (feet /
the bottom of a hovering body), facing right; rows `idle` and `move` of 4 frames. The sheets
(`<id>.png`, and `<id>_glow.png` with the pixels that stay lit in the dark) are drawn in
`redraw/companions_*.py`, with their sleeping frames in `lodgings/naps.png`.
"""
from __future__ import annotations

import json
import os

CELL = 16
ROWS = [("idle", 4, 6), ("move", 4, 10)]


def build(out_root):
    manifest = {"cell": [CELL, CELL], "anchor": [8, 15], "animations": {
        name: {"row": r, "frames": n, "fps": fps, "loop": True} for r, (name, n, fps) in enumerate(ROWS)}}
    with open(os.path.join(out_root, "companions", "companions.json"), "w") as f:
        json.dump(manifest, f, indent=2)
