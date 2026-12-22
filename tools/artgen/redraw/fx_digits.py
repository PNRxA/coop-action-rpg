"""Damage numbers: chunky digits, two tones per glyph, one pixel of ink around them.

A glyph is 7 rows high and 6 wide (M: 7), and stands 7 px from the next, so neighbours share their
outline. Two rows also differ in shape, for players who can't tell the colours apart:
`crit` is a pixel taller and leans forward, `player_hurt` sits in a heavy double outline.
"""
from __future__ import annotations

from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, NAVY, Spr

CHARS = "0123456789+-!xMIS"
GLYPHS = {
    "0": (".####.", "##..##", "##..##", "##..##", "##..##", "##..##", ".####."),
    "1": ("..##..", ".###..", "####..", "..##..", "..##..", "..##..", "######"),
    "2": ("#####.", "....##", "....##", "..###.", ".##...", "##....", "######"),
    "3": ("#####.", "....##", "....##", "..###.", "....##", "....##", "#####."),
    "4": ("...##.", "..###.", ".####.", "##.##.", "######", "...##.", "...##."),
    "5": ("######", "##....", "#####.", "....##", "....##", "....##", "#####."),
    "6": ("..###.", ".##...", "##....", "#####.", "##..##", "##..##", ".####."),
    "7": ("######", "....##", "....##", "...##.", "..##..", "..##..", "..##.."),
    "8": (".####.", "##..##", "##..##", ".####.", "##..##", "##..##", ".####."),
    "9": (".####.", "##..##", "##..##", ".#####", "....##", "...##.", ".###.."),
    "+": ("......", "..##..", "..##..", "######", "######", "..##..", "..##.."),
    "-": ("......", "......", "......", "######", "######", "......", "......"),
    "!": ("..##..", "..##..", "..##..", "..##..", "......", "..##..", "..##.."),
    "x": ("......", "......", "##..##", ".####.", "..##..", ".####.", "##..##"),
    "M": ("##...##", "###.###", "#######", "##.#.##", "##...##", "##...##", "##...##"),
    "I": (".####.", "..##..", "..##..", "..##..", "..##..", "..##..", ".####."),
    "S": (".#####", "##....", "##....", ".####.", "....##", "....##", "#####."),
}
# light top, darker lower part
TONES = {"damage": (BONE[4], BONE[3]), "crit": (GOLD[4], GOLD[3]), "heal": (MOSS[5], MOSS[4]),
         "player_hurt": (EMBER[3], CRIMSON[3]), "mana": (NAVY[5], NAVY[4])}


def glyph(ch, style):
    s = Spr(9, 10)
    rows = list(GLYPHS[ch])
    top = 2
    if style == "crit":
        rows.insert(2, rows[2 if ch not in "4" else 1])             # taller: one more row in the upper half
        rows = ["." + r if i < 4 else r for i, r in enumerate(rows)]
        top = 1
    if style == "player_hurt":
        top = 1
    s.stamp(rows, 1, top, {"#": TONES[style][1]})
    s.put(s.alpha & s.rect(0, 0, 8, top + 3), TONES[style][0])
    s.outline(INK)
    if style == "player_hurt":                                      # heavy outline: a second, blood-red ring
        s.outline(CRIMSON[1], diag=True)
    return s


VFX = {"damage_digits": dict(
    cell=(9, 10), anchor=(4.5, 5), fps=1, loop=False, glyphs=CHARS, advance=7,
    note="one glyph per cell; draw glyphs 7 px apart (outlines overlap). 'MISS' = M,I,S,S",
    draw=lambda: {style: [glyph(ch, style) for ch in CHARS] for style in TONES})}
