"""The manifest of the front-end and HUD art (`godot/assets/ui/frontend.json`): cells, orders and
sizes of the glyph, icon and emote sheets. The drawings are in `redraw/ui_*.py`; the frames of the
interface are listed in `ui.json` and `kit/kit.json` (`redraw/ui_frames.py`)."""
from __future__ import annotations

import json
import os

PAD_GLYPHS = ["a", "b", "x", "y", "back", "home", "start", "l3", "r3", "lb", "rb", "dup", "ddown", "dleft", "dright",
              "lt", "rt", "ls", "rs"]
PAD_CELL = 14
HUD_ICONS = ["coin", "points", "fury", "solo", "online", "connecting", "host", "zone", "offline", "chat", "potion"]
EMOTE_ART = ["wave", "heart", "laugh", "cheer", "thumbs", "question", "alert", "sad", "angry", "sleepy",
             # round 3: emotes that pose the body (sit, lean, dance) and the group photo
             "sit", "lean", "dance", "photo",
             # companions: call yours over
             "call"]
EMOTE_CELL = 18
SINGLES = {"chat_bubble": [12, 12], "chat_tail": [7, 5], "wheel_slot": [24, 24], "wheel_slot_active": [24, 24],
           "title_logo": [236, 84]}


def path(name):
    return f"res://assets/ui/{name}.png"


def build(out_root):
    d = os.path.join(out_root, "ui")
    os.makedirs(d, exist_ok=True)
    meta = {
        "note": "Front-end / HUD art (tools/artgen/frontend_art.py). Read by nodes/theme.rs.",
        "keycap": {"path": path("keycap"), "margins": [4, 4, 4, 5],
                   "note": "key label drawn by the engine with the 5x7 font, dark ink"},
        "pad_glyphs": {"path": path("pad_glyphs"), "cell": [PAD_CELL, PAD_CELL], "order": PAD_GLYPHS},
        "singles": {k: {"path": path(k), "size": v} for k, v in SINGLES.items()},
        "nine_slice": {"chat_bubble": {"path": path("chat_bubble"), "margins": [4, 4, 4, 4]}},
        "hud_icons": {"path": path("hud_icons"), "cell": [10, 10], "order": HUD_ICONS},
        "emotes": {"path": path("emotes"), "cell": [EMOTE_CELL, EMOTE_CELL], "anchor": [8, 17], "order": EMOTE_ART,
                   "note": "index = emote id (crates/client/src/logic/social.rs EMOTES)"},
    }
    with open(os.path.join(d, "frontend.json"), "w") as f:
        json.dump(meta, f, indent=2)
