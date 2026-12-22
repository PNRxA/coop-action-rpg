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

def keycap():
    """12x13 9-slice key cap (margins 4,4,4,5): light top face, darker front lip."""
    p = Painter(12, 13)
    body = rounded(p, 1, 1, 10, 11)
    p.put(R.dilate(body) & ~body, INK)
    p.put(body, STONE_L)
    face = rounded(p, 2, 1, 9, 9)
    p.put(face, STONE_LL)
    p.put(p.rect(3, 1, 8, 1), MIST)
    p.put(p.rect(2, 10, 9, 11), STONE)
    for (x, y) in ((0, 0), (11, 0), (0, 12), (11, 12)):
        p.rgba[y, x] = 0
    return p.rgba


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

def hud_portrait():
    """30x30 portrait frame; interior (4..25) left transparent for the live paper-doll head."""
    p = Painter(30, 30)
    outer = rounded(p, 1, 1, 28, 28)
    inner = p.rect(4, 4, 25, 25)
    ring = outer & ~inner
    p.put(R.dilate(outer) & ~outer, INK)
    p.put(ring, GOLD_D)
    p.put(ring & ~R.shift(ring, 0, 1), GOLD_L)          # top highlight
    p.put(ring & ~R.shift(ring, 1, 0), GOLD)            # left light
    p.put(R.dilate(inner) & ~inner, INK)                 # inner bevel
    for (x, y) in ((2, 2), (27, 2), (2, 27), (27, 27)):
        p.put(p.px(x, y), CREAM)
    for (x, y) in ((0, 0), (29, 0), (0, 29), (29, 29)):
        p.rgba[y, x] = 0
    return p.rgba


def hud_portrait_back():
    """22x22 backdrop drawn behind the portrait (night sky with a lantern glow)."""
    p = Painter(22, 22)
    p.put(p.rect(0, 0, 21, 21), NIGHT)
    p.put(p.ell(11, 14, 10, 8), DUSK)
    p.put(p.ell(11, 15, 6, 5), PLUM)
    p.put(p.rect(0, 19, 21, 21), STONE_D)
    return p.rgba


def level_badge():
    """16x10 9-slice level badge (margins 4)."""
    p = Painter(16, 10)
    b = rounded(p, 1, 1, 14, 8)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, EMBER_D)
    p.put(b & ~R.shift(b, 0, 1), RUST)
    p.put(p.rect(2, 8, 13, 8), hx("3a1820"))
    for (x, y) in ((0, 0), (15, 0), (0, 9), (15, 9)):
        p.rgba[y, x] = 0
    return p.rgba


def hud_plate():
    """24x24 9-slice backing plate for HUD clusters (margins 6): dark, gold-trimmed."""
    p = Painter(24, 24)
    b = rounded(p, 1, 1, 22, 22)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("191325"))
    edge = b & ~R.erode(b)
    p.put(edge, DUSK)
    p.put(edge & ~R.shift(edge, 0, 1), PLUM)
    p.put(p.rect(3, 1, 20, 1), GOLD_D)
    for (x, y) in ((0, 0), (23, 0), (0, 23), (23, 23)):
        p.rgba[y, x] = 0
    return p.rgba


def ability_slot():
    """22x22 quick-slot frame; 16x16 icon area at (3,3)."""
    p = Painter(22, 22)
    outer = rounded(p, 1, 1, 20, 20)
    inner = p.rect(3, 3, 18, 18)
    p.put(R.dilate(outer) & ~outer, INK)
    p.put(outer & ~inner, STONE)
    p.put((outer & ~inner) & ~R.shift(outer, 0, 1), STONE_LL)
    p.put(inner, hx("120e1c"))
    p.put(p.rect(3, 3, 18, 3), NIGHT)
    for (x, y) in ((0, 0), (21, 0), (0, 21), (21, 21)):
        p.rgba[y, x] = 0
    return p.rgba


def cooldown_mask():
    """16x16 solid shade used as a radial TextureProgressBar over a slot icon (modulated)."""
    p = Painter(16, 16)
    p.put(p.rect(0, 0, 15, 15), WHITE)
    return p.rgba


def status_frame():
    """14x14 frame for buff/status icons."""
    p = Painter(14, 14)
    b = rounded(p, 0, 0, 13, 13)
    p.put(b, INK)
    p.put(p.rect(1, 1, 12, 12), DUSK)
    p.put(p.rect(1, 1, 12, 1), PLUM)
    return p.rgba


# ---------------------------------------------------------------------------
# Front-end
# ---------------------------------------------------------------------------

def card(selected):
    """24x24 9-slice save-slot card (margins 6)."""
    p = Painter(24, 24)
    b = rounded(p, 1, 1, 22, 22)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("1d1729") if not selected else DUSK)
    edge = b & ~R.erode(b)
    p.put(edge, GOLD if selected else PLUM)
    p.put(edge & ~R.shift(edge, 0, 1), CREAM if selected else MAUVE)
    if selected:
        for (x, y) in ((3, 3), (20, 3), (3, 20), (20, 20)):
            p.put(p.px(x, y), AMBER)
    for (x, y) in ((0, 0), (23, 0), (0, 23), (23, 23)):
        p.rgba[y, x] = 0
    return p.rgba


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
    save("keycap", keycap())
    meta["keycap"] = {"path": "res://assets/ui/keycap.png", "margins": [4, 4, 4, 5],
                      "note": "key label drawn by the engine with the 5x7 font, dark ink"}

    meta["pad_glyphs"] = {"path": "res://assets/ui/pad_glyphs.png", "cell": [PAD_CELL, PAD_CELL],
                          "order": PAD_GLYPHS}

    singles = {
        "hud_portrait": hud_portrait(), "hud_portrait_back": hud_portrait_back(),
        "level_badge": level_badge(), "hud_plate": hud_plate(), "ability_slot": ability_slot(),
        "cooldown_mask": cooldown_mask(), "status_frame": status_frame(),
        "chat_bubble": (12, 12), "chat_tail": (7, 5),      # sizes: drawn in redraw/ui_small.py
        "wheel_slot": (24, 24), "wheel_slot_active": (24, 24),
        "card": card(False), "card_selected": card(True),
        "title_emblem": title_emblem(), "title_divider": divider(),
    }
    for k, v in singles.items():
        if not isinstance(v, tuple):
            save(k, v)
    meta["singles"] = {k: {"path": f"res://assets/ui/{k}.png", "size": list(v) if isinstance(v, tuple) else [v.shape[1], v.shape[0]]}
                       for k, v in singles.items()}
    meta["nine_slice"] = {
        "level_badge": {"path": "res://assets/ui/level_badge.png", "margins": [4, 4, 4, 4]},
        "hud_plate": {"path": "res://assets/ui/hud_plate.png", "margins": [6, 6, 6, 6]},
        "chat_bubble": {"path": "res://assets/ui/chat_bubble.png", "margins": [4, 4, 4, 4]},
        "card": {"path": "res://assets/ui/card.png", "margins": [6, 6, 6, 6]},
        "card_selected": {"path": "res://assets/ui/card_selected.png", "margins": [6, 6, 6, 6]},
    }

    meta["hud_icons"] = {"path": "res://assets/ui/hud_icons.png", "cell": [10, 10],
                         "order": HUD_ICONS}

    meta["emotes"] = {"path": "res://assets/ui/emotes.png", "cell": [EMOTE_CELL, EMOTE_CELL],
                      "anchor": [8, 17], "order": EMOTE_ART,
                      "note": "index = emote id (crates/client/src/logic/social.rs EMOTES)"}
    with open(os.path.join(d, "frontend.json"), "w") as f:
        json.dump(meta, f, indent=2)
