"""Signs for sounds (Settings -> Access): what one could only hear, at the edge of the view.

One 24x24 cell per kind (columns) and direction (rows, in eighths of a turn clockwise from the right).
A kind is told by its picture and by the outline of its plate, never by colour alone; the pointer
stands on the side the sound comes from. The orders are fixed in `logic/sound_signs.rs`.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, CRIMSON, EMBER, GOLD, INK, IRON, TEAL, Spr

R = kit.R
CELL = (24, 24)
KINDS = ("boss", "friend", "foe", "shot", "bell", "hazard")
# The pictures: 10x10, `#` lit, `o` second tone.
ART = {
    "boss": ("#........#",                  # a horned skull
             "##......##",
             ".########.",
             ".########.",
             ".#..##..#.",
             ".#..##..#.",
             ".########.",
             "..##oo##..",
             "..#.##.#..",
             "..#.##.#.."),
    "friend": ("...####...",                # a cross: help
               "...####...",
               "...####...",
               "##########",
               "##########",
               "##########",
               "oooo##oooo",
               "...####...",
               "...####...",
               "...oooo..."),
    "foe": ("...####...",                   # an exclamation mark
            "...####...",
            "...####...",
            "...####...",
            "...####...",
            "....##....",
            "....##....",
            "..........",
            "....##....",
            "....##...."),
    "shot": ("......####",                  # a bolt with its tail
             ".....#####",
             "....######",
             "#..#######",
             ".#..#####.",
             "..#..###..",
             "o..#..#...",
             ".o..#.....",
             "..o..#....",
             "...o......"),
    "bell": ("....##....",
             "...####...",
             "..######..",
             "..######..",
             "..######..",
             "..######..",
             ".########.",
             "##########",
             "....oo....",
             "....oo...."),
    "hazard": ("....#.....",                # three spikes
               "....#.....",
               "...###....",
               "...###..#.",
               ".#.###..#.",
               ".#.###.###",
               "#######.##",
               "##########",
               "oooooooooo",
               "oooooooooo"),
}
TONES = {"boss": (BONE[5], CRIMSON[3]), "friend": (BONE[5], CRIMSON[4]), "foe": (GOLD[5], GOLD[3]),
         "shot": (EMBER[5], EMBER[3]), "bell": (TEAL[5], TEAL[3]), "hazard": (BONE[5], IRON[3])}
# The pointer: rows of a small arrowhead at the plate's right side, and at its lower right corner.
STEPS = ((1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1))


def plate(s, kind):
    """14x14 round the picture: a diamond-cut one for foes and shots, a round one for people and bells,
    a square one for bosses and hazards."""
    cut = {"boss": 0, "hazard": 1, "friend": 3, "bell": 3, "foe": 4, "shot": 4}[kind]
    m = s.rect(4, 4, 19, 19)
    for i in range(cut):
        for j in range(cut - i):
            for y in (4 + j, 19 - j):
                for x in (4 + i, 19 - i):
                    m[y, x] = False
    return m


def pointer(s, d):
    dx, dy = STEPS[d]
    pts = []
    if dx and dy:                           # a corner: a filled right angle
        cx, cy = (22 if dx > 0 else 1), (22 if dy > 0 else 1)
        pts = [(cx - dx * i, cy - dy * j) for i in range(5) for j in range(5 - i)]
    else:
        for i in range(4):                  # four steps, one wide at the tip
            for k in range(-i, i + 1):
                if dx:
                    pts.append(((23 if dx > 0 else 0) - dx * i, 11 + k))
                    pts.append(((23 if dx > 0 else 0) - dx * i, 12 + k))
                else:
                    pts.append((11 + k, (23 if dy > 0 else 0) - dy * i))
                    pts.append((12 + k, (23 if dy > 0 else 0) - dy * i))
    return s.px(*sorted(set(pts)))


def sign(kind, d):
    s = Spr(*CELL)
    lit, second = TONES[kind]
    m = plate(s, kind)
    s.put(m, lit)
    s.put(R.erode(m), INK)
    s.stamp(ART[kind], 7, 7, {"#": lit, "o": second})
    tip = pointer(s, d) & ~m
    s.put(R.dilate(tip) & ~m, INK)
    s.put(tip, lit)
    return s


def sheet():
    return kit.pack([[sign(k, d) for k in KINDS] for d in range(8)], CELL, len(KINDS))


FILES = {"ui/sound_signs.png": sheet}
