"""Front-end and HUD art: key caps, the player frame, ability slots + cooldown mask, save-slot cards
and the title emblem (gamepad glyphs, HUD icons, emotes, bubbles and wheel sockets are drawn in
redraw/ui_*.py; their manifest entries and cell orders are here). Everything lands in ``godot/assets/ui/`` and is described in ``ui/frontend.json``
(read by ``crates/client/src/nodes/theme.rs``; every piece has a flat-colour fallback in code).

Original designs only; palette from ``palette.py``.
"""
from __future__ import annotations

import json
import os

from PIL import Image

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

GOLD_R = ramp(GOLD_D, GOLD, GOLD_L, CREAM, WHITE)
TEAL_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
LEAF_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)


def rounded(p, x0, y0, x1, y1):
    b = p.rect(x0, y0, x1, y1)
    for (x, y) in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
        b[y, x] = False
    return b


# ---------------------------------------------------------------------------
# Input glyphs
# ---------------------------------------------------------------------------

# Pieces that only have their manifest entry here; they are drawn in redraw/ui_*.py (FILES).
PAD_GLYPHS = ["a", "b", "x", "y", "back", "home", "start", "l3", "r3", "lb", "rb", "dup", "ddown", "dleft", "dright",
              "lt", "rt", "ls", "rs"]
PAD_CELL = 14
HUD_ICONS = ["coin", "points", "fury", "solo", "online", "connecting", "host", "zone", "offline", "chat", "potion"]
EMOTE_ART = ["wave", "heart", "laugh", "cheer", "thumbs", "question", "alert", "sad", "angry", "sleepy",
             # round 3: emotes that pose the body (sit, lean, dance) and the group photo
             "sit", "lean", "dance", "photo"]
EMOTE_CELL = 18


# ---------------------------------------------------------------------------
# HUD
# ---------------------------------------------------------------------------

# ---------------------------------------------------------------------------
# Front-end
# ---------------------------------------------------------------------------

def title_emblem():
    """48x40 emblem above the title: a hanging lantern between two moss-hung crystal shards."""
    p = Painter(48, 40)
    # shards
    for (x, lean) in ((9, -1), (39, 1)):
        s = p.poly([(x - 4, 38), (x + 4, 38), (x + 2 + lean * 2, 14), (x + lean * 3, 6),
                    (x - 2 + lean * 2, 14)])
        p.seg(s, TEAL_R, top=1, bottom=1, back=1, back_dir=-lean)
        p.put(p.line((x + lean, 12), (x + lean * 2, 30)) & s, AQUA)
        moss = p.ell(x, 37, 5, 2.5)
        p.seg(moss, LEAF_R, top=1, bottom=0, back=0)
    # chain + lantern
    p.put(p.rect(23, 0, 24, 7), STEEL_D)
    for y in (1, 4):
        p.put(p.px(23, y) | p.px(24, y + 1), STEEL_L)
    cap = p.poly([(17, 13), (31, 13), (27, 8), (21, 8)])
    p.seg(cap, GOLD_R, top=1, bottom=0, back=1)
    glass = p.rect(18, 14, 29, 28)
    p.put(R.dilate(glass) & ~glass, INK)
    p.put(glass, AMBER)
    p.put(p.ell(23.5, 22, 4.5, 6), CREAM)
    p.put(p.ell(23.5, 23, 2, 3), WHITE)
    for x in (18, 29):
        p.put(p.rect(x, 14, x, 28), GOLD_D)
    p.put(p.rect(23, 14, 24, 28) & ~p.ell(23.5, 22, 4.5, 6), GOLD)
    base = p.rect(16, 29, 31, 31)
    p.seg(base, GOLD_R, top=1, bottom=1, back=1)
    p.put(p.rect(21, 32, 26, 33), GOLD_D)
    return p.rgba


def divider():
    """64x5 ornamental rule under the title."""
    p = Painter(64, 5)
    line = p.rect(2, 2, 61, 2)
    p.put(line, GOLD_D)
    p.put(p.rect(10, 2, 53, 2), GOLD)
    d = p.poly([(32, 0), (34.5, 2.5), (32, 5), (29.5, 2.5)])
    p.put(R.dilate(d) & ~d & p.rect(0, 0, 63, 4), INK)
    p.put(d, AMBER)
    for x in (2, 61):
        p.put(p.px(x, 1) | p.px(x, 3), GOLD_D)
    return p.rgba


def build(out_root):
    d = os.path.join(out_root, "ui")
    os.makedirs(d, exist_ok=True)

    def save(name, rgba):
        Image.fromarray(rgba, "RGBA").save(os.path.join(d, name + ".png"))

    meta = {"note": "Front-end / HUD art (tools/artgen/frontend_art.py). Read by nodes/theme.rs."}
    meta["keycap"] = {"path": "res://assets/ui/keycap.png", "margins": [4, 4, 4, 5],
                      "note": "key label drawn by the engine with the 5x7 font, dark ink"}

    meta["pad_glyphs"] = {"path": "res://assets/ui/pad_glyphs.png", "cell": [PAD_CELL, PAD_CELL],
                          "order": PAD_GLYPHS}

    singles = {
        "chat_bubble": (12, 12), "chat_tail": (7, 5),      # sizes: drawn in redraw/ui_small.py
        "wheel_slot": (24, 24), "wheel_slot_active": (24, 24),
        "title_emblem": title_emblem(), "title_divider": divider(),
    }
    for k, v in singles.items():
        if not isinstance(v, tuple):
            save(k, v)
    meta["singles"] = {k: {"path": f"res://assets/ui/{k}.png", "size": list(v) if isinstance(v, tuple) else [v.shape[1], v.shape[0]]}
                       for k, v in singles.items()}
    # The frames of the interface are in ui.json and kit/kit.json (redraw/ui_frames.py).
    meta["nine_slice"] = {
        "chat_bubble": {"path": "res://assets/ui/chat_bubble.png", "margins": [4, 4, 4, 4]},
    }

    meta["hud_icons"] = {"path": "res://assets/ui/hud_icons.png", "cell": [10, 10],
                         "order": HUD_ICONS}

    meta["emotes"] = {"path": "res://assets/ui/emotes.png", "cell": [EMOTE_CELL, EMOTE_CELL],
                      "anchor": [8, 17], "order": EMOTE_ART,
                      "note": "index = emote id (crates/client/src/logic/social.rs EMOTES)"}
    with open(os.path.join(d, "frontend.json"), "w") as f:
        json.dump(meta, f, indent=2)
