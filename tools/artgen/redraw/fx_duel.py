"""Friendly duels (docs/DUELS.md): the two lantern posts at the ends of the ring, the chalk between them,
the place one is asked to stand at, and the breath of air where a blow was dodged.

The light of a duel is pale lilac here as on the HUD: it is nobody's health."""
from __future__ import annotations

import math

import artkit as kit
from artkit import GOLD, INK, WOOD
from redraw.fx_ability_kit import curve, entry, stroke

LILAC = kit.ramp("251c46", "4a3c78", "7c69b0", "ae9ad6", "d8c8ee", "f8f0ff")
CLOTH = kit.ramp("33122e", "6a2440", "a03c4a", "cf6a56", "eda27c", "fbd9b4")

LANTERN = [
    "...gg...",
    "..gGGg..",
    ".gGGGGg.",
    ".g2442g.",
    ".g4554g.",
    ".g4554g.",
    ".g2442g.",
    ".gggggg.",
    "..g..g..",
]


def post(s, f):
    """A waist-high post with a lantern on a crook and a pennant that stirs."""
    key = {"g": GOLD[1], "G": GOLD[3], "2": LILAC[2], "4": LILAC[4], "5": LILAC[5]}
    if f % 2:
        key |= {"2": LILAC[3]}
    # The pole, a little out of true, with a stone at its foot.
    s.put(s.rect(9, 12, 11, 44), WOOD[2])
    s.put(s.rect(11, 12, 11, 44), WOOD[4])
    s.put(s.rect(9, 12, 9, 44), WOOD[1])
    s.put(s.rect(8, 28, 12, 29), GOLD[2])
    s.put(s.rect(7, 42, 13, 45), kit.STONE[2])
    s.put(s.rect(8, 42, 12, 42), kit.STONE[4])
    s.put(s.rect(9, 41, 11, 41), kit.STONE[3])
    # The crook.
    s.put(s.rect(9, 10, 19, 11), WOOD[3])
    s.put(s.rect(9, 10, 19, 10), WOOD[4])
    s.put(s.rect(18, 12, 18, 13), GOLD[1])
    s.stamp(LANTERN, 14, 14, key)
    # The pennant, on the ring's outer side.
    dip = (0, 1, 2, 1)[f]
    s.put(s.poly([(8, 13), (2, 15 + dip), (4, 18 + dip), (2, 21 + dip), (8, 21)]), CLOTH[3])
    s.put(s.poly([(8, 18), (4, 19 + dip), (2, 21 + dip), (8, 21)]), CLOTH[2])
    s.outline(INK)


CHALK = (
    ["..55555555......", ".5555555555..555", "1111..1111..1111", "....1111........"],
    ["55......55555555", "5555..5555555555", "1111..11111..111", "................"],
    ["....5555....5555", "..555555555.5555", "..1111111...1111", ".......1111....."],
    ["5555555....5555.", "55555555..555555", "11..1111..1111..", "................"],
)


def chalk(s, f):
    """Two pixels of chalk with a shade under them, so the line stands out on bright moss and on black stone."""
    s.stamp(CHALK[f], 0, 0, {"1": kit.STONE[1], "5": LILAC[5]})


def place(s, f):
    """A ring of chalk on the ground and a pointer that nods at it."""
    s.put(s.ell(16, 32, 13, 4) & ~s.ell(16, 32, 11, 2.6), LILAC[4])
    s.put(s.ell(16, 31.5, 13, 4) & ~s.ell(16, 32.5, 13, 4), LILAC[5])
    y = 12 + (0, 1, 2, 1)[f]
    s.put(s.poly([(10, y), (22, y), (16, y + 7)]), LILAC[4])
    s.put(s.rect(11, y, 20, y), LILAC[5])
    s.outline(INK)


def dodge(s, f):
    """Two strokes of air past the shoulder."""
    a, b = ((0, .5), (.15, .8), (.4, 1), (.7, 1))[f]
    w = (3.0, 3.2, 2.2, 1.4)[f]
    for k, path in enumerate((curve((5, 8), (13, 5), (22, 8), (28, 15), steps=14),
                              curve((4, 20), (12, 24), (20, 23), (27, 18), steps=14))):
        n = len(path)
        p = path[int(n * a):max(int(n * b), int(n * a) + 3)]
        s.put(stroke(s, p, w, .6), LILAC[3 if k else 4])
        if f < 2:
            s.put(stroke(s, p[1:-1], w * .4, .6), LILAC[5])


def _arc(cx, cy, r, a, b):
    n = int(abs(b - a) / 6) + 1
    return [(cx + r * math.cos(math.radians(a + (b - a) * i / n)), cy + r * math.sin(math.radians(a + (b - a) * i / n)))
            for i in range(n + 1)]


# (Written with a broad round brush: 3, 2, 1, Go.)
STROKES = (
    (_arc(28, 13.5, 7, 205, 450), _arc(28, 26, 7.5, 270, 515)),
    (_arc(28, 14, 7.5, 195, 400) + [(20.5, 32.5)], [(20.5, 32.5), (36, 32.5)]),
    ([(22, 11.5), (29, 7)], [(29, 7), (29, 32.5)], [(22.5, 32.5), (35.5, 32.5)]),
    (_arc(17, 20, 11, 318, 0) + [(20, 20)], _arc(44, 25.5, 7, 0, 360)),
)


def count(s, f):
    """The countdown over the ring, and Go: big, pale and with a thick dark edge, to read on any ground."""
    ink = None
    for path in STROKES[f]:
        for (x0, y0), (x1, y1) in zip(path, path[1:]):
            n = max(1, int(max(abs(x1 - x0), abs(y1 - y0)) * 2))
            for i in range(n + 1):
                dot = s.ell(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, 2.9, 2.9)
                ink = dot if ink is None else ink | dot
    light, dark = (GOLD[4], GOLD[3]) if f == 3 else (LILAC[4], LILAC[3])
    s.put(ink, light)
    s.put(ink & s.rect(0, 24, 59, 39), dark)
    s.outline(INK)
    s.outline(INK)


VFX = {
    "duel_post": entry((24, 48), (10, 46), 4, 5, True,
                       "stands at each end of a duel's ring; anchor = its foot; mirrored on the right", post),
    "duel_chalk": entry((16, 4), (8, 1), 4, 1, True, "one tile of the line between the posts: a frame is a variant", chalk),
    "duel_place": entry((32, 40), (16, 33), 4, 6, True, "where a fighter is asked to stand", place),
    "duel_dodge": entry((32, 32), (16, 16), 4, 14, False, "a blow that met nobody", dodge),
    "duel_count": entry((60, 40), (29, 38), 4, 1, True,
                        "the countdown over the middle of the ring: 3, 2, 1, Go (a frame is a sign, none moves)", count),
}
