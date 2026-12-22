"""The manifest of the companions (`companions/companions.json`): 16x16 cells, anchor (8, 15) (feet /
the bottom of a hovering body), facing right. A sheet (`<id>.png`, and `<id>_glow.png` with the pixels
that stay lit in the dark) is 4 columns x 16 rows: for each of the four colours the rows idle, move,
happy, sleep (row = colour * 4 + the animation's row).

`accessory` and `anchors` say where a worn thing goes: its cell of `accessories.png` (a row per accessory
in `num` order, 4 frames) is laid with the pivot of its place ("head" or "neck") on the companion's anchor
of that frame; 16 anchors per place, idle 0-3, move 0-3, happy 0-3, sleep 0-3. The drawings and their
anchors are in `redraw/companions_*.py`, laid out by `companions_sheets.py`; `companions_preview.py`
shows them all.
"""
from __future__ import annotations

import json
import os

from companions_data import COLOURS, ROWS

CELL = 16


def manifest():
    from redraw import companions_sheets, companions_wear
    return {"cell": [CELL, CELL], "anchor": [8, 15], "animations": {
        name: {"row": r, "frames": n, "fps": fps, "loop": True} for r, (name, n, fps) in enumerate(ROWS)},
        "colours": COLOURS,
        "accessory": {"cell": [companions_wear.CELL] * 2, "pivot": {k: list(v) for k, v in companions_wear.PIVOT.items()}},
        "anchors": companions_sheets.anchors()}


def build(out_root):
    with open(os.path.join(out_root, "companions", "companions.json"), "w") as f:
        f.write(dumps(manifest()) + "\n")


def dumps(m):
    """JSON with one line per entry and per list of anchors."""
    lines = [f' "{k}": {json.dumps(v)}' for k, v in m.items() if k not in ("animations", "anchors")]
    for key in ("animations", "anchors"):
        lines.append(f' "{key}": {{\n' + ",\n".join(f'  "{k}": {json.dumps(v)}' for k, v in m[key].items()) + "\n }")
    return "{\n" + ",\n".join(lines) + "\n}"
