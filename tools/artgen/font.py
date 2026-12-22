"""Pixel bitmap fonts drawn from code (ASCII 32-126).

regular : 5x7 glyphs in 6x8 cells
bold    : 6x7 glyphs (horizontal 1px thicken) in 7x8 cells
outline : bold glyph + 1px dark outline in 9x10 cells (for text over busy art / damage numbers)
large   : 7x10 glyphs in 8x12 cells (Settings -> Access -> Text size: Large), grown from the
          5x7 ones by doubling the rows / columns that only lengthen a stroke (see `grow`)
large_outline : large glyph + 1px dark outline in 10x13 cells
White glyphs so the engine can modulate the colour. 16 columns x 6 rows, char order = ASCII 32..126.
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

from palette import INK

CHARS = "".join(chr(c) for c in range(32, 127))
_HEX = """
00 00 00 00 00 00 00|04 04 04 04 04 00 04|0A 0A 00 00 00 00 00|0A 0A 1F 0A 1F 0A 0A|04 0F 14 0E 05 1E 04
18 19 02 04 08 13 03|0C 12 14 08 15 12 0D|04 04 00 00 00 00 00|02 04 08 08 08 04 02|08 04 02 02 02 04 08
00 04 15 0E 15 04 00|00 04 04 1F 04 04 00|00 00 00 00 0C 04 08|00 00 00 1F 00 00 00|00 00 00 00 00 0C 0C
00 01 02 04 08 10 00|0E 11 13 15 19 11 0E|04 0C 04 04 04 04 0E|0E 11 01 02 04 08 1F|1F 02 04 02 01 11 0E
02 06 0A 12 1F 02 02|1F 10 1E 01 01 11 0E|06 08 10 1E 11 11 0E|1F 01 02 04 08 08 08|0E 11 11 0E 11 11 0E
0E 11 11 0F 01 02 0C|00 0C 0C 00 0C 0C 00|00 0C 0C 00 0C 04 08|02 04 08 10 08 04 02|00 00 1F 00 1F 00 00
08 04 02 01 02 04 08|0E 11 01 02 04 00 04|0E 11 01 0D 15 15 0E|0E 11 11 11 1F 11 11|1E 11 11 1E 11 11 1E
0E 11 10 10 10 11 0E|1C 12 11 11 11 12 1C|1F 10 10 1E 10 10 1F|1F 10 10 1E 10 10 10|0E 11 10 17 11 11 0F
11 11 11 1F 11 11 11|0E 04 04 04 04 04 0E|07 02 02 02 02 12 0C|11 12 14 18 14 12 11|10 10 10 10 10 10 1F
11 1B 15 15 11 11 11|11 11 19 15 13 11 11|0E 11 11 11 11 11 0E|1E 11 11 1E 10 10 10|0E 11 11 11 15 12 0D
1E 11 11 1E 14 12 11|0F 10 10 0E 01 01 1E|1F 04 04 04 04 04 04|11 11 11 11 11 11 0E|11 11 11 11 11 0A 04
11 11 11 15 15 15 0A|11 11 0A 04 0A 11 11|11 11 11 0A 04 04 04|1F 01 02 04 08 10 1F|0E 08 08 08 08 08 0E
00 10 08 04 02 01 00|0E 02 02 02 02 02 0E|04 0A 11 00 00 00 00|00 00 00 00 00 00 1F|08 04 02 00 00 00 00
00 00 0E 01 0F 11 0F|10 10 16 19 11 11 1E|00 00 0E 10 10 11 0E|01 01 0D 13 11 11 0F|00 00 0E 11 1F 10 0E
06 09 08 1C 08 08 08|00 0F 11 11 0F 01 0E|10 10 16 19 11 11 11|04 00 0C 04 04 04 0E|02 00 06 02 02 12 0C
10 10 12 14 18 14 12|0C 04 04 04 04 04 0E|00 00 1A 15 15 11 11|00 00 16 19 11 11 11|00 00 0E 11 11 11 0E
00 00 1E 11 1E 10 10|00 00 0D 13 0F 01 01|00 00 16 19 10 10 10|00 00 0E 10 0E 01 1E|08 08 1C 08 08 09 06
00 00 11 11 11 13 0D|00 00 11 11 11 0A 04|00 00 11 11 15 15 0A|00 00 11 0A 04 0A 11|00 00 11 11 0F 01 0E
00 00 1F 02 04 08 1F|02 04 04 08 04 04 02|04 04 04 04 04 04 04|08 04 04 02 04 04 08|00 00 08 15 02 00 00
"""
GLYPHS = {}
_rows = [g for line in _HEX.strip().splitlines() for g in line.split("|")]
assert len(_rows) == 95, len(_rows)
for ch, g in zip(CHARS, _rows):
    bits = [int(b, 16) for b in g.split()]
    GLYPHS[ch] = np.array([[(v >> (4 - x)) & 1 for x in range(5)] for v in bits], dtype=bool)


def glyph(ch, style="regular"):
    g = GLYPHS[ch]
    if style == "regular":
        return g
    b = np.zeros((7, 6), dtype=bool)
    b[:, :5] |= g
    b[:, 1:] |= g
    return b


def _dup_cost(g, i, axis):
    """Cost of doubling row (axis 0) / column (axis 1) `i`: its pixels that are not part of
    a run across that line (they would turn into a two-pixel-thick stroke)."""
    m = g if axis == 0 else g.T
    line = m[i]
    before = m[i - 1] if i > 0 else np.zeros_like(line)
    after = m[i + 1] if i + 1 < len(m) else np.zeros_like(line)
    return int((line & ~before & ~after).sum())


def _pick(g, axis, groups):
    """Lines to double: `groups` = [(candidate lines, how many)]; cheapest first, ties go
    to the line nearest the middle of its group (keeps letters balanced)."""
    out = []
    for cands, n in groups:
        mid = (cands[0] + cands[-1]) / 2
        order = sorted(cands, key=lambda i: (_dup_cost(g, i, axis), abs(i - mid), i))
        out += order[:n]
    return sorted(out)


def grow(g):
    """5x7 -> 7x10: one of rows 0-1 and two of rows 2-6 doubled (so the cap line, the
    x-height and the baseline land on the same rows in every glyph), two of the five columns
    doubled; each glyph picks the lines whose doubling only lengthens strokes."""
    rows = _pick(g, 0, [([0, 1], 1), ([2, 3, 4, 5, 6], 2)])
    cols = _pick(g, 1, [([0, 1, 2, 3, 4], 2)])
    r_idx = [r for r in range(7) for _ in range(2 if r in rows else 1)]
    c_idx = [c for c in range(5) for _ in range(2 if c in cols else 1)]
    return g[np.ix_(r_idx, c_idx)]


def render_glyph(ch, style, color=(255, 255, 255, 255), outline=INK):
    if style in ("large", "large_outline"):
        g = grow(GLYPHS[ch])
        if style == "large":
            cell = np.zeros((12, 8, 4), dtype=np.uint8)
            cell[:10, :7][g] = color
            return cell
        cell = np.zeros((13, 10, 4), dtype=np.uint8)
        m = np.zeros((13, 10), dtype=bool)
        m[1:11, 1:8] = g
        o = np.zeros_like(m)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                o |= np.roll(np.roll(m, dy, 0), dx, 1)
        cell[o & ~m] = outline
        cell[m] = color
        return cell
    if style == "outline":
        g = glyph(ch, "bold")
        cell = np.zeros((10, 9, 4), dtype=np.uint8)
        m = np.zeros((10, 9), dtype=bool)
        m[1:8, 1:7] = g
        o = np.zeros_like(m)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                o |= np.roll(np.roll(m, dy, 0), dx, 1)
        cell[o & ~m] = outline
        cell[m] = color
        return cell
    g = glyph(ch, style)
    h, w = (8, 6) if style == "regular" else (8, 7)
    cell = np.zeros((h, w, 4), dtype=np.uint8)
    cell[:7, :g.shape[1]][g] = color
    return cell


STYLES = {"regular": (6, 8), "bold": (7, 8), "outline": (9, 10), "large": (8, 12),
          "large_outline": (10, 13)}
# (ascent, descent) per style.
METRICS = {"regular": (7, 1), "bold": (7, 1), "outline": (8, 2), "large": (10, 2),
           "large_outline": (11, 2)}


def build(out_root):
    d = os.path.join(out_root, "fonts")
    os.makedirs(d, exist_ok=True)
    meta = {}
    for style, (cw, ch) in STYLES.items():
        cols, rows = 16, 6
        sheet = np.zeros((rows * ch, cols * cw, 4), dtype=np.uint8)
        for i, c in enumerate(CHARS):
            r, k = divmod(i, cols)
            sheet[r * ch:(r + 1) * ch, k * cw:(k + 1) * cw] = render_glyph(c, style)
        name = f"pixel_font_{style}"
        Image.fromarray(sheet, "RGBA").save(os.path.join(d, name + ".png"))
        meta[name] = {"path": f"res://assets/fonts/{name}.png", "cell": [cw, ch], "columns": cols, "rows": rows,
                      "first_char": 32, "last_char": 126, "char_order": CHARS,
                      "godot_import": {"importer": "font_data_image", "columns": cols, "rows": rows,
                                       "character_ranges": ["32-126"], "character_margin": [0, 0, 0, 0]},
                      "ascent": METRICS[style][0], "descent": METRICS[style][1],
                      "colour": "white (modulate in engine)" + ("; dark outline baked in" if "outline" in style else "")}
    with open(os.path.join(d, "fonts.json"), "w") as f:
        json.dump(meta, f, indent=2)
