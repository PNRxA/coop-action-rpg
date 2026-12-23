"""Pixel fonts for the engine (ASCII 32-126): metrics, `fonts.json` and the importer's settings.

The letters and the sheets are drawn in `redraw/ui_font.py`. Godot reads each sheet as an image
font (importer `font_data_image`): white glyphs in a 16 x 6 grid that the engine can tint, with
the spacing and kerning in the sheet's `.import` file. This step writes those two lines there and
leaves the rest of the file alone.
"""
from __future__ import annotations

import json
import os
import re

import numpy as np

from redraw import ui_font
from redraw.ui_font import CHARS, COLUMNS, STYLES

# (ascent, descent) per style.
METRICS = {"regular": (7, 1), "bold": (7, 1), "outline": (8, 2), "large": (10, 2),
           "large_outline": (11, 2), "largest": (13, 2)}
ROWS = -(-len(CHARS) // COLUMNS)


def glyph(ch, style="regular"):
    """Ink mask of a character in the middle of the full letter width (5, bold 6), for art with
    lettering in it. 7 rows, 8 with a descender."""
    g = ui_font.table(style)[ch]
    room = max(0, STYLES[style][0] - 1 - g.shape[1])
    g = np.pad(g, ((0, 0), (room // 2, room - room // 2)))
    return g if g[7:].any() else g[:7]


def lift(style):
    """Godot hangs an image glyph half its height above the baseline instead of its ascent, which drew
    all text 3 or 4 px too low (into the lip of a button, out of a tight box). This puts it back."""
    return STYLES[style][1] // 2 - METRICS[style][0]


def character_ranges(style):
    """Neighbours in the sheet with the same advance share an entry: "first-last extra x y"."""
    adv, runs = ui_font.advances(style), []
    for ch in CHARS:
        extra = adv[ch] - STYLES[style][0]
        if runs and runs[-1][2] == extra:
            runs[-1][1] = ord(ch)
        else:
            runs.append([ord(ch), ord(ch), extra])
    # Always with both ends: Godot 4.7 misreads the short form "33 -4 0 0".
    return [f"{a}-{b} {extra} 0 {lift(style)}" for a, b, extra in runs]


def kerning_pairs(style):
    """"left characters, right characters, offset", grouped by left character."""
    groups = {}
    for (a, b), n in sorted(ui_font.kerning(style).items()):
        groups.setdefault((a, n), []).append(b)
    return [f"{a} {''.join(bs)} {n}" for (a, n), bs in groups.items()]


def import_text(style, text):
    """The `.import` file `text` with this font's spacing in it."""
    for key, values in (("character_ranges", character_ranges(style)), ("kerning_pairs", kerning_pairs(style))):
        # Backslash and both quotes are escaped as Godot writes them, so an import changes nothing.
        quoted = ", ".join('"' + re.sub(r"""([\\"'])""", r"\\\1", v) + '"' for v in values)
        line = f"{key}=PackedStringArray({quoted})"
        text, n = re.subn(rf"^{key}=.*$", lambda _: line, text, flags=re.M)
        assert n == 1, f"{key}: {n} lines"
    return text


def build(out_root):
    d = os.path.join(out_root, "fonts")
    os.makedirs(d, exist_ok=True)
    meta = {}
    for style, (cw, ch) in STYLES.items():
        name = f"pixel_font_{style}"
        path = os.path.join(d, name + ".png.import")
        # A clean output folder (reproduce.py) has no import files.
        if os.path.exists(path):
            with open(path) as f:
                old = f.read()
            new = import_text(style, old)
            if new != old:
                with open(path, "w") as f:
                    f.write(new)
        adv = ui_font.advances(style)
        meta[name] = {"path": f"res://assets/fonts/{name}.png", "cell": [cw, ch], "columns": COLUMNS, "rows": ROWS,
                      "first_char": 32, "last_char": 126, "char_order": CHARS,
                      "advances": [adv[c] for c in CHARS],
                      "godot_import": {"importer": "font_data_image", "columns": COLUMNS, "rows": ROWS,
                                       "character_ranges": character_ranges(style),
                                       "kerning_pairs": kerning_pairs(style),
                                       "character_margin": [0, 0, 0, 0]},
                      "ascent": METRICS[style][0], "descent": METRICS[style][1],
                      "colour": "white (modulate in engine)" + ("; dark outline baked in" if "outline" in style else "")}
    with open(os.path.join(d, "fonts.json"), "w") as f:
        json.dump(meta, f, indent=2)
