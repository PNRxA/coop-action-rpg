"""The manifest of the people (`npcs/npcs.json`) and the quest marks.

The people themselves are drawn in `redraw/` (one module per person on `redraw/people_kit.py`,
their portraits joined by `redraw/portraits.py`), the stalls in `redraw/hub_furniture.py`; those
sheets are written by `redraw.write_files`. Writes, under godot/assets/npcs/:

- marks.png         12x12 quest markers (available "!", turn-in "?" in a gold badge, pending
                    hourglass, talking "...")
- npcs.json         sheet manifest (props.json format): <id> (48x48, Mott 48x64, rows `idle` 4 and
                    `talk` 4), `portraits` (48x48, one row per person: neutral, talking), `stalls`, `marks`
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from redraw.people_kit import PORTRAIT_ROWS

# World sprites: id -> (cell, anchor = feet). Everyone has idle and talk, 4 frames each.
PEOPLE = {k: ((48, 48), [24, 46]) for k in ("wick", "bran", "odile", "hask", "tamsin", "fen", "jory", "nell", "corra")}
PEOPLE["mott"] = ((48, 64), [24, 62])


# --- quest marks ---
def mark(kind, f):
    p = Painter(12, 12)
    bob = [0, 0, -1, -1][f]
    if kind == "talking":
        bubble = p.rect(1, 2, 10, 8)
        p.seg(bubble, ramp(hx("b8b0c8"), MIST, BONE, WHITE), top=1, bottom=0, back=0)
        p.put(p.px(3, 9) | p.px(4, 9) | p.px(3, 10), INK)
        p.put(p.px(4, 9), BONE)
        for k, x in enumerate((3, 5, 7)):
            if k <= f % 4 or f == 3:
                p.put(p.px(x + 0.5, 5), INK)
        return p.rgba
    # Shapes differ, not just colours: available = "!" on its own, turn-in = "?" in a round
    # gold badge, pending (talk to them later) = a grey hourglass.
    if kind == "available":
        r = ramp(GOLD_D, GOLD, AMBER, CREAM)
        glyph = p.rect(5, 1 + bob, 6, 6 + bob) | p.rect(5, 8 + bob, 6, 9 + bob)
        p.seg(glyph, r, top=1, bottom=0, back=0, diag=True)
        if f in (1, 2):
            p.put(p.px(8, 2 + bob), CREAM)
    elif kind == "turn_in":
        disc = p.ell(5.5, 6.0 + bob, 4.6, 4.6)
        p.seg(disc, ramp(GOLD_D, GOLD, AMBER, CREAM), top=1, bottom=1, back=0, diag=True)
        q = (p.rect(4, 3 + bob, 6, 3 + bob) | p.rect(7, 4 + bob, 7, 5 + bob)
             | p.rect(6, 6 + bob, 6, 6 + bob) | p.rect(5, 7 + bob, 5, 7 + bob)
             | p.rect(5, 9 + bob, 5, 9 + bob))
        p.put(q, INK)
        if f in (1, 2):
            p.put(p.px(3, 3 + bob), CREAM)
    else:
        r = ramp(STONE_D, STONE_L, STONE_LL, MIST)
        caps = p.rect(2, 1 + bob, 9, 1 + bob) | p.rect(2, 10 + bob, 9, 10 + bob)
        glass = (p.poly([(3, 2 + bob), (9, 2 + bob), (6.5, 6 + bob), (5.5, 6 + bob)])
                 | p.poly([(5.5, 6 + bob), (6.5, 6 + bob), (9, 10 + bob), (3, 10 + bob)]))
        p.seg(glass, ramp(STONE_LL, MIST, MIST, MIST), top=0, bottom=0, back=0, diag=True)
        p.seg(caps, r, top=1, bottom=0, back=0)
        # sand: a pile below and a trickle that blinks
        p.put(p.rect(4, 9 + bob, 7, 9 + bob) | p.rect(5, 8 + bob, 6, 8 + bob), AMBER)
        if f % 2 == 0:
            p.put(p.px(5, 6 + bob) | p.px(6, 7 + bob), AMBER)
    return p.rgba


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
           for i, k in enumerate(("fen_stall", "nell_stall", "tamsin_stall"))},
          "hub furniture of rescued NPCs, drawn beside them")
    kinds = ["available", "turn_in", "pending", "talking"]
    sheet = np.concatenate([np.concatenate([mark(k, f) for f in range(4)], axis=1) for k in kinds])
    Image.fromarray(sheet, "RGBA").save(os.path.join(d, "marks.png"))
    entry("marks", (12, 12), 4, [6, 11],
          {k: {"row": i, "frames": 4, "fps": 4, "loop": True} for i, k in enumerate(kinds)},
          "quest markers over NPCs; `talking` = someone is in a dialogue")
    # Sheet keys for npcs.json `sprite` / `stall` / `portrait`.
    with open(os.path.join(d, "npcs.json"), "w") as f:
        json.dump(meta, f, indent=2)
