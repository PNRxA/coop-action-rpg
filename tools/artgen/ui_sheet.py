"""Every frame of the interface stretched to a realistic size, on a dark and a mid background:
the sheet in docs/art/UI_STYLE.md.

    python3 tools/artgen/ui_sheet.py [out.png]      # default docs/art/ui_pieces.png
"""
from __future__ import annotations

import os
import sys

import numpy as np
from PIL import Image

from redraw import ui_frames as F, ui_font

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "..", "docs", "art", "ui_pieces.png")
W, H, SCALE = 640, 222, 2
DARK, MID = (43, 34, 57, 255), (58, 64, 80, 255)


def text(im, x, y, s, col, style="regular"):
    """A line of the game's own font."""
    adv, kern = ui_font.advances(style), ui_font.kerning(style)
    glyphs = ui_font.table(style)
    for i, ch in enumerate(s):
        g = glyphs[ch]
        for gy, gx in zip(*np.nonzero(g)):
            im.putpixel((x + int(gx), y + int(gy)), F.tone(col))
        x += adv[ch] + kern.get((ch, s[i + 1]), 0) if i + 1 < len(s) else 0


def sheet():
    from artkit import UI_TEXT as T
    im = Image.new("RGBA", (W, H), MID)
    im.paste(DARK, (0, 0, W // 2, H))

    def put(name, x, y, w=None, h=None):
        fn, margins, _ = F.PIECES[name]
        a = F.stretch(fn(), margins, w, h) if margins and w else fn().rgba
        im.alpha_composite(Image.fromarray(a, "RGBA"), (x, y))
        return a.shape[1]

    # a window with its boxes, the states of a button, the tabs and the rows
    put("panel", 6, 6, 200, 122)
    for i, (state, col) in enumerate((("normal", "text"), ("hover", "text"), ("pressed", "accent"), ("disabled", "dim"))):
        put(f"button_{state}", 14, 14 + i * 20, 62, 16)
        text(im, 20, 18 + i * 20 + (state == "pressed"), state.capitalize(), T[col])
    put("button_normal", 14, 94, 62, 16)
    text(im, 20, 98, "Focus", T["accent"])
    put("kit/focus", 11, 91, 68, 22)
    for i, (state, name, col) in enumerate((("active", "Open", "accent"), ("inactive", "Closed", "dim"), ("hover", "Hover", "text"))):
        put(f"tab_{state}", 84 + i * 38, 14, 37, 14)
        text(im, 89 + i * 38, 17 + 2 * (i > 0), name, T[col])
    put("kit/inset", 84, 32, 114, 84)
    for i, (state, col) in enumerate((("normal", "text"), ("hover", "text"), ("selected", "accent"))):
        put(f"kit/row_{state}", 90, 38 + i * 17, 102, 14)
        text(im, 98, 41 + i * 17, f"Row, {state}", T[col])
    text(im, 90, 92, "Body text 4.5:1", T["text"])
    text(im, 90, 102, "Dim text 3:1", T["dim"])
    # slots
    for i, name in enumerate(("slot", "slot_hover", "slot_selected", *(f"slot_{r}" for r in F.RARITY))):
        put(name, 216 + 27 * i, 8, 24, 24)
    # the player frame
    put("hud_plate", 216, 40, 170, 46)
    put("hud_portrait_back", 222, 46)
    put("hud_portrait", 218, 42)
    put("level_badge", 221, 67, 24, 11)
    for y, h, kind, part in ((52, 10, "hp", 0.7), (63, 7, "kindle", 0.5), (71, 5, "xp", 0.8), (77, 7, "mana", 0.6)):
        put("bar_frame", 252, y, 124, h)
        fill = np.tile(F.bar_fill(kind).rgba, (1, 16, 1))[:, :int(120 * part)]
        fill = fill[[i * 4 // (h - 4) for i in range(h - 4)]]
        im.alpha_composite(Image.fromarray(fill, "RGBA"), (254, y + 2))
    # boxes over the world
    for name, x, y, w, h, line, col in (("kit/toast", 400, 40, 120, 20, "This happened", "accent"),
                                        ("kit/hint", 400, 66, 150, 26, "Learn this", "hint"),
                                        ("tooltip", 560, 40, 70, 20, "Tooltip", "text"),
                                        ("kit/prompt", 560, 68, 70, 14, "Prompt", "accent"),
                                        ("kit/hud_strip", 216, 96, 100, 14, "HUD strip", "text"),
                                        ("nameplate", 326, 96, 60, 14, "Name", "text")):
        put(name, x, y, w, h)
        text(im, x + 8, y + (h - 7) // 2, line, T[col])
    x = 400
    for name in ("ability_slot", "status_frame", "kit/check_off", "kit/check_on", "kit/arrow", "kit/pip_on", "kit/pip_off"):
        x += put(name, x, 102) + 6
    put("kit/boss_frame", 520, 100, 110, 12)
    # small fittings and text fields
    put("kit/slider", 10, 143, 120, 6)
    put("kit/slider_fill", 10, 143, 70, 6)
    put("kit/slider_grabber", 75, 139)
    put("keycap", 146, 139, 12, 14)
    put("keycap", 164, 139, 34, 14)
    text(im, 149, 141, "W", F.INK)
    text(im, 168, 141, "Space", F.INK)
    for i, (name, line) in enumerate((("kit/edit", "Text field"), ("kit/edit_focus", "Typing"))):
        put(name, 216 + 90 * i, 138, 82, 16)
        text(im, 222 + 90 * i, 142, line, T["text"])
    put("kit/scroll_track", 400, 130, 6, 30)
    put("kit/scroll_grabber", 400, 134, 6, 14)
    put("kit/scroll_grabber_hover", 412, 134, 6, 14)
    for i, (name, col) in enumerate((("card", "text"), ("card_selected", "accent"))):
        put(name, 6 + 150 * i, 172, 142, 34)
        text(im, 16 + 150 * i, 180, "Save slot" + (", chosen" if i else ""), T[col])
    return im.resize((W * SCALE, H * SCALE), Image.NEAREST).convert("RGB")


if __name__ == "__main__":
    sheet().save(sys.argv[1] if len(sys.argv) > 1 else OUT)
