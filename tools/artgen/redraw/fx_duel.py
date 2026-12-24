"""Friendly duels (docs/DUELS.md): the two lantern posts at the ends of the ring, the chalk between them,
the place one is asked to stand at, and the breath of air where a blow was dodged.

The light of a duel is pale lilac here as on the HUD: it is nobody's health."""
from __future__ import annotations

import artkit as kit
from artkit import BONE, GOLD, INK, WOOD
from redraw import fx_kit as fx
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
    s.put(s.poly([(8, 13), (0, 15 + dip), (3, 18 + dip), (1, 21 + dip), (8, 21)]), CLOTH[3])
    s.put(s.poly([(8, 18), (3, 19 + dip), (1, 21 + dip), (8, 21)]), CLOTH[2])
    s.outline(INK)


CHALK = (
    ["................", ".55555.44444455.", "..44.....5554...", "................"],
    ["................", "555544.....55555", "..54444..4554...", "................"],
    ["................", "..5555555.4444..", "....45..55544...", "................"],
    ["................", "5544..55555..455", "....4554...444..", "................"],
)


def chalk(s, f):
    s.stamp(CHALK[f], 0, 0, {"4": fx.a(BONE[3], fx.SMEAR), "5": BONE[4]})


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


VFX = {
    "duel_post": entry((24, 48), (10, 46), 4, 5, True,
                       "stands at each end of a duel's ring; anchor = its foot; mirrored on the right", post),
    "duel_chalk": entry((16, 4), (8, 0), 4, 1, True, "one tile of the line between the posts: a frame is a variant", chalk),
    "duel_place": entry((32, 40), (16, 33), 4, 6, True, "where a fighter is asked to stand", place),
    "duel_dodge": entry((32, 32), (16, 16), 4, 14, False, "a blow that met nobody", dodge),
}
