"""Packs the item icon atlas (names and cells: `icon_names.py`, drawings: `redraw/icons_*.py`) and writes
`ui/ui.json`, which also lists the interface's nine-slices (`redraw/ui_frames.py`)."""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import redraw
from icon_names import ICONS
from redraw import ui_frames, ui_glow, ui_quiver


def build(out_root):
    d = os.path.join(out_root, "ui")
    os.makedirs(d, exist_ok=True)
    cols = 8
    rows = math.ceil(len(ICONS) / cols)
    sheet = np.zeros((rows * 16, cols * 16, 4), dtype=np.uint8)
    meta = {"icons": {"sheet": "res://assets/ui/icons.png", "cell": [16, 16], "columns": cols, "items": []}}
    new = redraw.tables()["ICONS"]
    assert set(new) == {k for k, _ in ICONS}, f"icon_names.py and redraw/icons_*.py differ: {sorted(set(new) ^ {k for k, _ in ICONS})}"
    for i, (key, name) in enumerate(ICONS):
        r, c = divmod(i, cols)
        sheet[r * 16:(r + 1) * 16, c * 16:(c + 1) * 16] = redraw.pixels(new[key]())
        meta["icons"]["items"].append({"id": key, "name": name, "atlas": [c, r]})
    Image.fromarray(sheet, "RGBA").save(os.path.join(d, "icons.png"))
    meta["nine_slice"] = ui_frames.nine_slice(kit=False)
    meta["misc"] = {"health_pip_full": "12x12", "health_pip_empty": "12x12", "slot": "20x20 inventory slot",
                    "slot_selected": "20x20", "selector_0/1": "24x24 pulse frames, centre on slot",
                    "pointer": "16x16 mouse cursor, hotspot (1,1)"}
    meta["slots"] = {"placeholders": {k: f"res://assets/ui/slot_placeholder_{k}.png" for k in
                                      ("headgear", "top", "bottom", "cape", "weapon", "accessory")},
                     "rarity_frames": {r: f"res://assets/ui/slot_{r}.png" for r in ui_frames.RARITY},
                     "rarity_colours": {r: "#%02x%02x%02x" % c[1][:3] for r, c in ui_frames.RARITY.items()}}
    meta["bars"] = {"frame": "res://assets/ui/bar_frame.png",
                    "fills": {k: f"res://assets/ui/bar_fill_{k}.png" for k in ui_frames.FILLS}, "fill_tile": [8, 4]}
    meta["party_frame"] = {"path": "res://assets/ui/party_frame.png", "size": [80, 24], "portrait_rect": [3, 3, 18, 18],
                           "name_rect": [24, 4, 52, 6], "hp_rect": [24, 12, 52, 4], "mana_rect": [24, 17, 52, 4]}
    meta["hud_quiver"] = ui_quiver.manifest()
    meta["hud_glow"] = ui_glow.manifest()
    meta["menu_background"] = {"path": "res://assets/ui/menu_background.png", "size": [640, 360],
                               "note": "left ~260px kept dark for the menu; both side edges end in the same dark, so it tiles; no logo"}
    meta["icon_note"] = "Icons are full colour in a default dye; engine may modulate cloth items to match dye."
    with open(os.path.join(d, "ui.json"), "w") as f:
        json.dump(meta, f, indent=2)
