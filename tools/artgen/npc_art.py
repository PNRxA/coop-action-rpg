"""The manifest of the people, the stalls and the quest marks (`npcs/npcs.json`).

The people themselves are drawn in `redraw/` (one module per person on `redraw/people_kit.py`,
their portraits joined by `redraw/portraits.py`), the stalls in `redraw/hub_furniture.py`,
the quest marks in `redraw/ui_marks.py`; those sheets are written by `redraw.write_files`. The manifest has
the props.json format: <id> (48x48, Mott 48x64, rows `idle` 4 and `talk` 4), `portraits` (48x48, one row per
person: neutral, talking), `stalls`, `marks` (12x12: available "!", turn-in "?", pending hourglass, talking "...").
"""
from __future__ import annotations

import json
import os

from redraw.people_kit import PORTRAIT_ROWS

MARKS = ("available", "turn_in", "pending", "talking")      # rows of marks.png
# World sprites: id -> (cell, anchor = feet). Everyone has idle and talk, 4 frames each.
PEOPLE = {k: ((48, 48), [24, 46]) for k in ("wick", "bran", "odile", "hask", "tamsin", "fen", "jory", "nell", "corra",
                                            "marl", "dregs", "edda", "farthing", "nan", "whisk", "hob")}
PEOPLE["mott"] = ((48, 64), [24, 62])


def build(out_root):
    d = os.path.join(out_root, "npcs")
    os.makedirs(d, exist_ok=True)
    meta = {}

    def entry(key, cell, cols, anchor, anims, note=None):
        meta[key] = {"sheet": f"res://assets/npcs/{key}.png", "cell": list(cell), "columns": cols,
                     "anchor": anchor, "animations": anims}
        if note:
            meta[key]["note"] = note

    for key, (cell, anchor) in PEOPLE.items():
        entry(key, cell, 4, anchor,
              {"idle": {"row": 0, "frames": 4, "fps": 5, "loop": True},
               "talk": {"row": 1, "frames": 4, "fps": 8, "loop": True}},
              "Mott the Jarkeeper: stilts and a tall hat, taller than the rig" if key == "mott" else None)
    entry("portraits", (48, 48), 2, [24, 24],
          {k: {"row": i, "frames": 2, "fps": 6, "loop": True} for i, k in enumerate(PORTRAIT_ROWS)},
          "dialogue portraits: one row per NPC, frame 0 neutral, frame 1 talking")
    entry("stalls", (32, 32), 2, [16, 31],
          {k: {"row": i, "frames": 2, "fps": 2, "loop": True}
           for i, k in enumerate(("fen_stall", "nell_stall", "tamsin_stall", "nan_stall", "whisk_stall", "whisk_sheet"))},
          "furniture of the people, drawn beside them (whisk_sheet: what Whisk hides under)")
    entry("marks", (12, 12), 4, [6, 11],
          {k: {"row": i, "frames": 4, "fps": 4, "loop": True} for i, k in enumerate(MARKS)},
          "quest markers over NPCs; `talking` = someone is in a dialogue")
    # Sheet keys for npcs.json `sprite` / `stall` / `portrait`.
    with open(os.path.join(d, "npcs.json"), "w") as f:
        json.dump(meta, f, indent=2)
