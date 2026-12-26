"""The weather underground (`assets/atmosphere/`): `weather.png`, what drifts and falls near by, and `weather_far.png`,
what does so far behind the rock.

weather.png is grey: the game tints it with the region's own tones (docs/WEATHER_AND_PHOTOS.md)."""
from __future__ import annotations

import numpy as np

import artkit as kit
import raster as R
from artkit import hx

CELL, FRAMES = 12, 4
# Lightest to darkest: what faces the light, the body, its shaded side.
TONES = {"a": hx("ffffff"), "b": hx("c8c8d2"), "c": hx("8c8c9c")}

# A row each: four frames of one thing turning. Every row keeps its middle, so nothing jumps.
ROWS = (
    # spores: clumps of soft balls, a big one, a long one, a small one
    (("..bb....", ".baab.b.", ".baaabab", "..babaab", ".b.bbab.", "bab.c...", ".c......"),
     ("...b....", "..bab.b.", ".baabbab", ".baaab.c", "bbaabb..", ".c.bab..", "....c..."),
     ("..b.....", ".bab.bb.", "..bbaaab", "b.baaab.", "abbaabc.", "b...c...", "........"),
     ("....b...", ".b.bab..", "babbaab.", ".baaabb.", "..baab.b", "..bcb.ba", "......c.")),
    (("........", "bb......", "babb....", ".baabb..", "..cbaab.", "....cbb.", "........"),
     ("...b....", "..bab...", "..bab...", "..baab..", "...bab..", "...cac..", "....c..."),
     ("........", ".....bb.", "...bbab.", ".bbaab..", "baabc...", ".bc.....", "........"),
     ("....b...", "...bab..", "..baab..", "..bab...", ".baab...", ".cab....", "..c.....")),
    (("........", "..b.....", ".bab....", ".babb...", "..cab...", "...c....", "........"),
     ("........", "...b....", "..bab...", ".baab...", ".bbc....", "..c.....", "........"),
     ("........", "..bb....", ".baab...", "..bab...", "..cbc...", "........", "........"),
     ("........", ".bb.....", ".baab...", "..bab...", "...bc...", "........", "........")),
    # ash: a big flake and a middling one
    (("........", "..aab...", ".aabbb..", "aabbbcb.", ".bbcbb..", "..cb....", "........"),
     ("........", "........", ".aab....", "aabbbb..", "..bbccb.", ".....c..", "........"),
     ("........", "........", "........", "aabbabb.", ".cccbcc.", "........", "........"),
     ("........", ".....ab.", "...abbb.", ".aabbc..", "abbcc...", ".c......", "........")),
    (("........", "........", "..aab...", ".abbb...", "..bcb...", "........", "........"),
     ("........", "........", ".aa.....", "..bbb...", "...ccb..", "........", "........"),
     ("........", "........", "........", ".aabbb..", "..ccc...", "........", "........"),
     ("........", "........", "....ab..", "..abb...", ".bcc....", "........", "........")),
    # glass: a long sliver and a short one, from the flat of it to its edge (much smaller than anything one picks up)
    (("........", "...a....", "..ab....", "..abc...", "...bc...", "...c....", "........"),
     ("........", "...a....", "...ab...", "..ab....", "..bc....", "...c....", "........"),
     ("........", "...a....", "...a....", "...a....", "...b....", "...c....", "........"),
     ("........", "...a....", "..ba....", "...ba...", "...cb...", "...c....", "........")),
    (("........", "........", "...a....", "..ab....", "...c....", "........", "........"),
     ("........", "........", "...a....", "...b....", "..c.....", "........", "........"),
     ("........", "........", "...a....", "...a....", "...b....", "........", "........"),
     ("........", "........", "...a....", "...ba...", "...c....", "........", "........")),
    # what a draught carries: a torn leaf
    (("........", "........", "..ab....", ".aabbc..", "..bbb.c.", "........", "........"),
     ("........", "....a...", "...ab...", "...bb...", "..bc....", "..c.....", "........"),
     ("........", "........", ".c.aa...", "..cabb..", "....bc..", "........", "........"),
     ("........", "..a.....", "..ab....", "...bb...", "...cb...", "....c...", "........")),
    # plain: single pixels are drawn out of it, so that all of it is one texture and one draw call
    (("aaaaaaaa",) * 7,) * 4,
)


def weather():
    s = kit.Spr(CELL * FRAMES, CELL * len(ROWS))
    for r, row in enumerate(ROWS):
        for c, art in enumerate(row):
            s.stamp(art, c * CELL + 2, r * CELL + 2, TONES)
    return s


FAR = 256


def far():
    """R: rain, G: flakes and specks, B: slivers. 0 to 255: how bright; wraps both ways."""
    out = np.zeros((FAR, FAR, 4), np.uint8)
    out[..., 3] = 255

    def put(x, y, ch, v):
        p = out[y % FAR, x % FAR]
        p[ch] = max(p[ch], v)

    for k in range(230):
        x, y = int(R.hash01(k, 1, 311) * FAR), int(R.hash01(k, 2, 311) * FAR)
        n, v = 5 + int(9 * R.hash01(k, 3, 311)), 90 + int(165 * R.hash01(k, 4, 311))
        for i in range(n):
            # (Its head is the bright end.)
            put(x, y + i, 0, v if 3 * i >= n else v * 5 // 9)
    for k in range(210):
        x, y = int(R.hash01(k, 1, 313) * FAR), int(R.hash01(k, 2, 313) * FAR)
        v, big = 110 + int(145 * R.hash01(k, 4, 313)), R.hash01(k, 3, 313)
        for dx, dy in ((0, 0), (1, 0), (0, 1), (1, 1))[:1 if big < 0.5 else 2 if big < 0.8 else 4]:
            put(x + dx, y + dy, 1, v)
    for k in range(120):
        x, y = int(R.hash01(k, 1, 317) * FAR), int(R.hash01(k, 2, 317) * FAR)
        v, lean = 110 + int(145 * R.hash01(k, 4, 317)), 1 if R.hash01(k, 3, 317) < 0.5 else -1
        for i in range(2 + k % 3):
            put(x + lean * (i // 2), y + i, 2, v)
    return out


FILES = {
    "atmosphere/weather.png": weather,
    "atmosphere/weather_far.png": far,
}
