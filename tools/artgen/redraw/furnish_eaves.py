"""What the Eaves bring into a lodging: a chair under its sheet, and the light on the landing that the Caretaker leaves
on now, on a bedside table of its own with the note beside it. In the biome's materials (eaves_kit.py)."""
from __future__ import annotations

import artkit as K
from artkit import EMBER, INK, Spr
from redraw.eaves_kit import BONE, DAY, DUST, LINEN, TICK, TIN, WALNUT

R = K.R
KEY = {"K": INK, "a": WALNUT[1], "b": WALNUT[2], "c": WALNUT[3], "d": WALNUT[4], "e": WALNUT[5], "p": BONE[2], "q": BONE[3], "r": BONE[4], "s": BONE[5],
       "i": TIN[1], "j": TIN[2], "k": TIN[3], "l": TIN[4], "L": TIN[5], "T": TICK[3], "U": TICK[4],
       "g": DAY[2], "G": DAY[3], "h": DAY[4], "H": DAY[5], "o": EMBER[3], "y": EMBER[4]}


def sheeted_chair():
    """A dining chair, or so they say: a high back, a seat, long folds, and one clawed foot that has got out."""
    s = Spr(24, 32)
    for x, art in ((4, ["KbcK", "KbcK", "KKKK"]), (16, ["KcdK", "KcdeK", "KKKKK"])):
        s.stamp(art, x, 29, KEY)
    m = s.blob([(3, 29), (2.4, 20), (3, 9), (4.6, 3.4), (9, 2), (12.4, 3.4), (13.4, 9), (13.6, 15), (18, 15.4), (21, 17.6), (21.4, 24), (22.4, 29.4), (19, 28.4), (16, 30), (12.6, 28.4), (9, 30), (6, 28.4)])
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, LINEN[3])
    s.put(m & s.blob([(1, 31), (1, 8), (4, 2), (6.4, 5), (6, 16), (7, 31)]), LINEN[2])
    s.put(m & s.blob([(9, 3), (12, 3), (14, 9), (14, 15), (11.4, 15), (11, 8)]), LINEN[4])
    s.put(m & s.poly([(12, 14.6), (19, 15), (22, 18), (12, 18)]), LINEN[5])
    s.put(m & s.blob([(19, 18), (22, 18), (23, 30), (20, 29)]), LINEN[4])
    s.put(m & s.rect(6, 2, 11, 3), LINEN[5])
    for pts in (((8, 6), (8, 14), (9, 24)), ((12, 17), (12, 22), (11, 28)), ((16, 18), (17, 23), (16, 28)), ((5, 12), (5, 20), (4, 27))):
        for a, b in zip(pts, pts[1:]):
            s.put(s.line(a, b) & R.erode(m), LINEN[1])
    hem = m & ~R.shift(R.shift(m, 0, -1), 0, -1) & R.shift(m, 0, -1)
    s.put(hem & s.rect(0, 26, 23, 31), TICK[3])
    s.put(m & s.rect(7, 2, 10, 2), DUST[4])
    s.put(s.rect(14, 15, 18, 15) & m, DUST[5])
    return s


def landing_light():
    """A night-light with a pierced tin shade on a small walnut table; the note leans on it."""
    s = Spr(24, 40)
    s.stamp([
        ".........KKKK...........",
        ".........KlLK...........",
        "........KlKKLK..........",
        "........KkKKlK..........",
        ".......KKKKKKKK.........",
        "......KijjkkllLK........",
        ".....KijjkkkkllLK.......",
        "....KijGjkkGkklGLK......",
        "...KijjjkkkkkkllllK.....",
        "...KKKKKKKKKKKKKKKK.....",
        "....KgGhHHHHHHhhGK......",
        "....KgGhHHyyHHHhGK......",
        "....KgGhHyyyyHHhGK......",
        "....KgGhHyHHyHHhGK......",
        "....KgGhHyHHoHHhGK......",
        "....KggGhHoKHHhGGK......",
        "....KgggGhqrsHhGGK......",
        "...KKKKKKKqrsKKKKKK.....",
        "...KijjjkkkkkklllLKKKKK.",
        "....KKijjkkkkkllKKsrsqK.",
        "......KKKKKKKKKK.KrTTrqK",
        "..KKKKKKKKKKKKKKKKKsrrqK",
        ".KdddddddeeeeeeeeeKTTTrK",
        ".KcccccccddddddddKsrrqK.",
        ".KKKKKKKKKKKKKKKKKKKKKK.",
    ], 0, 0, KEY)
    s.stamp([
        "..KbcccccccccccccccddK..",
        "..KbKKKKKKKKKKKKKKKcdK..",
        "..KbKccccccccccccdKcdK..",
        "..KbKbccccqscccccdKcdK..",
        "..KbKbbccccccccccdKcdK..",
        "..KbKKKKKKKKKKKKKKKcdK..",
        "..KbbcccccccccccccccdK..",
        "..KKKKKKKKKKKKKKKKKKKK..",
        "...KbcK..........KcdK...",
        "...KbcK..........KcdK...",
        "...KabK..........KcdK...",
        "....KbK..........KdK....",
        "....KabK........KcdK....",
        "....KbcK........KcdK....",
        "....KKKK........KKKK....",
    ], 0, 25, KEY)
    return s


FURNISH = {"sheeted_chair": sheeted_chair, "landing_light": landing_light}
