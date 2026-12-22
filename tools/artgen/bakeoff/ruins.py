"""Mossy Ruins: the 8x8 tile sheet, drop-in for tiles/ruins_tiles.png (props: ruins_props.py).

Terrain is packed earth: one flat dark tone right up to every shared tile border, so no feature
repeats on the 16 px grid, and a few large quiet shapes inside. All contrast sits on the edges:
a moss lip on top (hand-placed clumps, 16-periodic), facing stones at the sides, a dark chipped
underside. Every edge is a pixel stamp that is laid over the fill, corners last.
"""
from __future__ import annotations

import json
import math
import os

import numpy as np

import kit
from kit import BONE, EARTH, EMBER, GOLD, INK, MOSS, STEEL, STONE, TEAL, WOOD, Spr, hx

T = 16
FILL = hx("36242e")
GRASS_HI = hx("c2dc62")             # brightest moss, below the emissive threshold
KEY = {
    "K": INK, "1": hx("1d1423"), "2": hx("2d1d29"), "3": FILL, "4": hx("462f36"), "5": hx("654440"),
    "p": hx("292338"), "q": hx("3d3550"), "r": hx("544a68"), "t": hx("766c84"), "u": hx("9a9096"),
    "a": MOSS[1], "A": MOSS[0], "b": MOSS[2], "c": hx("5a8f3b"), "d": hx("8fbb45"), "e": GRASS_HI,
}

# --- terrain edges ---------------------------------------------------------------------------
# '0' cuts the pixel out, '.' leaves the fill.
LIP = [
    "cddddccbbccddccb",
    "ddeedddccddeedcc",
    "deeedddccddddccd",
    "ddddcdccbccddccd",
    "cddccdcbbbcccbbc",
    "bccbccdbabbccbab",
    "abcbbcdba1abb1a1",
    "1ab1acdb1.1ab1..",
    ".1a1.bcb...1a...",
    "..1..abb....1...",
    ".....1ba........",
    "......a1........",
]
LIP_L = [                           # drapes over the left corner
    "00aaccdd",
    "0acddeed",
    "acdeeedd",
    "acddddcc",
    "abccdccb",
    "abccccbb",
    "aabccba1",
    "0abccb1.",
    "0abbca1.",
    "0aabb1..",
    "K1abb1..",
    "K.1ab1..",
    "K..1a1..",
    "K...1...",
]
LIP_R = [
    "dcddca00",
    "eedcdca0",
    "deeedccb",
    "cddddccb",
    "ccdccccb",
    "bbccbccb",
    "1abcbbca",
    "11bcba0a",
    ".1abba00",
    "..1abbK0",
    "...1ab1K",
    "....1a1K",
    ".....11K",
]
FACE_L = [
    "K2......",
    "K2......",
    "0K1.....",
    "0Kqq1...",
    "Kqrrrq1.",
    "Kqqrqq1.",
    "Kpqqqp1.",
    "K11111..",
    "K22.....",
    "K222....",
    "K22.....",
    "K1111...",
    "Kqrrq1..",
    "Kpqqp1..",
    "K1111...",
    "K22.....",
]
FACE_R = [
    "......4K",
    ".....55K",
    "..11111K",
    ".1qrrttK",
    ".1qqrrtK",
    ".1pqqrrK",
    "..1pqqqK",
    "...1111K",
    ".....44K",
    "....45K0",
    "....11K0",
    "...1rtK0",
    "...1qrtK",
    "...1pqrK",
    "....111K",
    ".....44K",
]
UNDER = [                           # rows 10..15
    "................",
    "..222......222..",
    "2222111222221122",
    "221qqqq12211rr11",
    "11pqqpp1K11qqqp1",
    "KKKKKKKK0KKKKKKK",
]
CORNER_BL = ["K1..", "K11.", "0K11", "00KK"]
CORNER_BR = ["..1K", ".11K", "11K0", "KK00"]
INNER_TL = ["cdcb1.", "ddcba1", "ccbb1.", "bcba1.", "bba1..", "aa1...", "a1....", "1....."]
INNER_TR = [".1bcdd", "1abcde", ".1bcdc", ".1abcc", "..1abb", "...1ab", "...11a", ".....1"]
INNER_BL = [".....", "2....", "211..", "111..", "K2..."]
INNER_BR = [".....", "....2", "..112", "..111", "...4K"]


def lay(px, art, x, y, key=KEY):
    for j, row in enumerate(art):
        for i, ch in enumerate(row):
            if ch == "0":
                px[y + j, x + i] = 0
            elif ch != ".":
                px[y + j, x + i] = key[ch]


# Buried stone inside the earth: barely lighter than the fill, so nothing in there pops.
DEEP = {**KEY, "1": hx("2a1a27"), "p": hx("332535"), "q": hx("3e2f3e"), "r": hx("4a3947"), "t": hx("5a4852"),
        "f": hx("32202b"), "5": hx("573a3b"), "4": hx("422c35")}
FILLS = {
    0: (1, 2, ["......ffffff.",
               "....fffffffff",
               "...ffffffff..",
               ".....ffff...."]),
    3: (2, 9, ["......44....",
               "..4444444...",
               "....444....."]),
    4: (1, 1, ["...fffff......",
               ".ffffffffff...",
               "fffffffffffff.",
               "ffffffffffffff",
               ".fffffffffffff",
               "...ffffffffff.",
               ".....fffff....",
               "..............",
               "......44......",
               "....44444....."]),
    1: (1, 2, ["....11111111..",       # courses of a buried wall
               "...1rrrrr1rr1.",
               "...1qqqqq1qqq1",
               "...1qqqpp1qpp1",
               ".111111111111.",
               "1rrrr1rrrrrr1.",
               "1qqqq1qqqqqqq1",
               "1qqpp1qqqqppp1",
               ".111111111111.",
               "...1qqqqq1....",
               "...1ppppp1....",
               "....11111....."]),
    6: (1, 3, ["..11111111111.",       # one worked slab, a corner broken off
               ".1rrrrrrrrrrr1",
               "1rqqqqqqqqqqp1",
               "1rqqqqqqqqqqp1",
               "1rqqqqqqq1qqp1",
               "1rqqqqqq1qqqp1",
               "1rqqqqqqq1pp1.",
               "1rqqqqqqqp11..",
               "1ppppppppp1...",
               ".111111111...."]),
    7: (2, 3, ["......1111..",         # stones of clearly different size
               "....11qrrq1.",
               "...1qqqqqqq1",
               "...1qqqqqpp1",
               "....1pppp11.",
               ".11..1111...",
               "1qq1........",
               "1pp1........",
               ".11........."]),
    5: (1, 4, ["44............",       # an old root
               ".5444.........",
               "..15544....44.",
               "....11554444..",
               ".......1551...",
               "........154...",
               ".........1544.",
               "...........11."]),
    2: (2, 5, [".......1tt1.",         # a bone
               ".......1rtt1",
               "...11111rr1.",
               ".11rrrrr11..",
               "1rrr1111....",
               "1ttr1.......",
               ".111........"]),
    8: (2, 3, ["....fffff...",         # a trace of lantern dust
               "..fffffffff.",
               ".ffffGffffff",
               "ffffGHffffff",
               ".fffffffGfff",
               "...fffffffff",
               ".....ffff..."]),
}
DEEP.update(G=hx("74402c"), H=hx("a4622c"))


def fill(variant=0):
    """Centre fill. Shapes stay one pixel clear of the border: all variants share a flat ring."""
    px = np.zeros((T, T, 4), np.uint8)
    px[...] = FILL
    x, y, art = FILLS[variant]
    lay(px, art, x, y, DEEP)
    return px


def terrain(solid, variant=0):
    px = fill(variant)
    n, e, s, w = (d in solid for d in "NESW")
    if not n and not (e and s and w) or not s or not (e and w):
        px[...] = FILL
    elif not n:
        px[...] = FILL
        lay(px, ["22222...", ".222222."], 5, 12)
    if not w:
        lay(px, FACE_L, 0, 0)
    if not e:
        lay(px, FACE_R, 8, 0)
    if not s:
        lay(px, UNDER, 0, 10)
        if not w:
            lay(px, CORNER_BL, 0, 12)
        if not e:
            lay(px, CORNER_BR, 12, 12)
    if not n:
        half = [("." * 8 if not w else r[:8]) + ("." * 8 if not e else r[8:]) for r in LIP]
        lay(px, half, 0, 0)
        if not w:
            lay(px, LIP_L if s else LIP_L[:10], 0, 0)
        if not e:
            lay(px, LIP_R if s else LIP_R[:9], 8, 0)
    if n and w and "NW" not in solid:
        lay(px, INNER_TL, 0, 0)
    if n and e and "NE" not in solid:
        lay(px, INNER_TR, 10, 0)
    if s and w and "SW" not in solid:
        lay(px, INNER_BL, 0, 11)
    if s and e and "SE" not in solid:
        lay(px, INNER_BR, 11, 11)
    return px


# --- platforms -------------------------------------------------------------------------------
PK = {"K": INK, "1": WOOD[0], "2": WOOD[1], "3": WOOD[2], "4": WOOD[3], "5": WOOD[4], "6": hx("d9ae68"),
      "a": MOSS[1], "b": MOSS[2], "c": KEY["c"], "d": KEY["d"], "i": STEEL[1], "j": STEEL[3]}
PLANKS = [                          # 16-periodic: two planks of different length
    "6666556665666655",
    "5555545255555554",
    "4444443244444443",
    "3343333233343333",
    "2222222122222222",
    "KKKKKKKKKKKKKKKK",
]


def platform(kind):
    s = Spr(T)
    s.stamp(PLANKS, 0, 0, PK)
    if kind == "m":                 # joist under the middle and a tuft in the gap
        s.stamp(["K233K", "K122K", ".KKK."], 6, 5, PK)
        s.stamp(["cd.", "bcd", "ab.", "a.."], 11, 0, PK)
    if kind in ("l", "single"):
        s.rgba[0:6, 0] = 0
        s.stamp(["K", "K", "K", "K", "K"], 0, 0, PK)
        s.stamp(["K3332K", "K2321K", "K232K.", "K22K..", "K21K..", ".KK..."], 1, 5, PK)
        s.stamp([".cdd.", "bcddc", "abccb", ".abb.", "..a..", "..a.."], 2, 0, PK)
    if kind in ("r", "single"):
        s.rgba[0:6, 15] = 0
        s.stamp(["K", "K", "K", "K", "K"], 15, 0, PK)
        s.stamp(["K2333K", "K1232K", ".K232K", "..K22K", "..K12K", "...KK."], 9, 5, PK)
        s.stamp(["i", "j"], 13, 2, PK)
    return s.rgba


# --- decorations -----------------------------------------------------------------------------
def blade(s, x, h, lean, ramp_, w=1.3):
    """One curved grass blade rooted at (x, 16): dark back edge, body, light tip."""
    pts = [(x, 16), (x + lean * 0.25, 16 - h * 0.5), (x + lean, 16 - h)]
    m = s.limb(pts, w, 0.45)
    s.put(m, ramp_[1])
    s.put(m & kit.R.shift(m, -1, 0), ramp_[0])
    up = np.zeros_like(m)
    up[:max(0, int(16 - h * 0.5))] = True
    s.put(m & up, ramp_[2])


def grass(k):
    s = Spr(T)
    back = [MOSS[0], MOSS[1], MOSS[1]]
    mid = [MOSS[1], MOSS[2], KEY["c"]]
    top = [MOSS[2], KEY["c"], KEY["d"]]
    if k == 1:
        for a in ((3, 5, -2), (7, 9, -1), (12, 7, 2.5)):
            blade(s, *a, back)
        for a in ((5, 8, -2.5), (10, 9, 2), (13, 4, 1.5)):
            blade(s, *a, mid)
        for a in ((8, 11, 0.8), (6, 5, -1.5), (11, 5, 2)):
            blade(s, *a, top)
    elif k == 2:
        for a in ((2, 4, -1), (6, 6, -2), (13, 5, 1.5)):
            blade(s, *a, back)
        for a in ((4, 6, -2.5), (9, 7, -1), (12, 7, 2.5)):
            blade(s, *a, mid)
        for a in ((7, 8, 1.5), (3, 3, -1), (10, 5, 2.5)):
            blade(s, *a, top)
    else:                           # lantern-bell flower
        for a in ((5, 5, -2), (11, 5, 2)):
            blade(s, *a, mid)
        s.put(s.line((8, 15), (8, 5), (9, 3), (11, 3)), MOSS[2])
        s.put(s.line((7, 15), (7, 11)), MOSS[1])
        blade(s, 7, 6, -2.5, top)
        blade(s, 9, 4, 2, top)
        s.stamp(["..cc.",
                 ".KKK.",
                 "KopoK",
                 "KpyoK",
                 "KoppK",
                 ".K.K."], 9, 4, {"c": MOSS[2], "K": EMBER[0], "o": EMBER[2], "p": EMBER[3], "y": EMBER[4]})
    return s.rgba


ROCK = {"K": INK, "1": STONE[1], "2": STONE[2], "3": STONE[3], "4": STONE[4],
        "a": MOSS[1], "b": MOSS[2], "c": KEY["c"], "d": KEY["d"]}


def rocks(k):
    s = Spr(T)
    if k == 1:
        s.stamp(["....KKKK......",
                 "..KK3444K.....",
                 ".K2333344K....",
                 "K1222333KKKK..",
                 "K11222233K44K.",
                 "K1112222K334K.",
                 "K1111222K1222K",
                 "KK11111KK111KK"], 1, 8, ROCK)
    else:
        s.stamp(["....KKK.......",
                 "...KcddK......",
                 "..KbccddcK....",
                 ".K3abccb4K....",
                 ".K23abb344K...",
                 ".K123a3333K...",
                 "K1122233332K..",
                 "K11222K222KKK.",
                 "K1112K112K344K",
                 "K1111221K1233K",
                 "K1111111K1112K"], 1, 5, ROCK)
    return s.rgba


LEAF = [[".dc.", "dccb", ".bba"], [".cd.", "bccd", "abb."], ["cd.", "bcd", ".ba"], [".dc", "dcb", "ab."]]


def vine(part):
    """Two stems, 16-periodic from top to middle to end."""
    s = Spr(T)
    k = {"a": MOSS[1], "b": MOSS[2], "c": KEY["c"], "d": KEY["d"]}
    end = {"top": (16, 16), "mid": (16, 16), "end": (12, 8)}[part]
    for (vx, amp, ph), y1, thick in (((5, 1.3, 0.0), end[0], 2), ((11, 1.0, 2.2), end[1], 1)):
        for y in range(y1):
            x = int(round(vx + amp * math.sin(2 * math.pi * y / 16 + ph)))
            s.put(s.px((x, y)), MOSS[2] if thick == 2 else MOSS[1])
            if thick == 2:
                s.put(s.px((x - 1, y)), MOSS[1])
    spots = {"top": [(6, 2, 0), (1, 6, 1), (6, 10, 0), (11, 5, 2), (8, 12, 3)],
             "mid": [(1, 1, 1), (6, 5, 0), (1, 10, 1), (11, 8, 2), (8, 2, 3)],
             "end": [(6, 1, 0), (1, 4, 1), (5, 8, 0), (11, 3, 2), (2, 9, 3)]}[part]
    for x, y, i in spots:
        s.stamp(LEAF[i], x, y, k)
    if part == "end":
        s.stamp(["cd", "bc", "ab"], 10, 7, k)
        s.stamp(["cd", "bc", ".b"], 4, 12, k)
    if part == "top":
        s.stamp([".abbca..abbca...", "..abba...aba....", "...ab.....a....."], 0, 0, k)
    return s.rgba


def roots():
    s = Spr(T)
    for pts, r in (([(3, 0), (4, 4), (2.5, 8), (3.5, 11)], 1.3), ([(8, 0), (7, 5), (8.6, 10), (7.8, 15)], 1.7),
                   ([(13, 0), (13.4, 3), (12, 7), (13, 9)], 1.2), ([(7.2, 6), (10, 8.5), (10.6, 11)], 0.8)):
        m = s.limb(pts, r, 0.5)
        s.put(m, EARTH[2])
        s.put(m & ~kit.R.shift(m, 1, 0) & kit.R.shift(m, -1, 0), EARTH[1])
        s.put(m & ~kit.R.shift(m, -1, 0) & kit.R.shift(m, 1, 0), EARTH[3])
    s.stamp(["221.1112211.12"], 1, 0, {"1": EARTH[1], "2": EARTH[2]})
    return s.rgba


def lantern():
    s = Spr(T)
    s.stamp([
        "......KjK.......",
        "......KiK.......",
        ".....KKjKK......",
        "....KgghhgK.....",
        "...KfggghhgK....",
        "..KKKKKKKKKKK...",
        "...KooyyyogK....",
        "...KoywwyfgK....",
        "...KoywwyfgK....",
        "...KoyyyyfgK....",
        "...KpooooggK....",
        "..KfgggghhhgK...",
        "...KKfgghgKK....",
        ".....KfgK.......",
        "......KK........"], 0, 0,
            {"K": INK, "i": STEEL[2], "j": STEEL[3], "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "p": EMBER[2],
             "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]})
    return s.rgba


def mushrooms():
    s = Spr(T)
    s.stamp([
        "................",
        "................",
        "....KKKKK.......",
        "..KK34443KK.....",
        ".K2344w4433K....",
        ".K2333444w32K...",
        ".K2w3333332K....",
        ".K112222221KKK..",
        "..KKsnmlKK344K..",
        "....KnmKK23w43K.",
        "....KnmKK12332K.",
        "....KnmlKKnmKK..",
        ".KKKKnmK.KnmK...",
        ".K3KKnmK.KnmK...",
        ".K2KsnmmKKnmmK..",
        ".KnKsnnmKKsnmK.."], 0, 0,
            {"K": INK, "1": TEAL[1], "2": TEAL[2], "3": TEAL[3], "4": TEAL[4], "w": TEAL[5], "l": BONE[4],
             "m": BONE[3], "n": BONE[2], "s": BONE[1]})
    return s.rgba


def crystal():
    s = Spr(T)
    s.stamp([
        "......KK......",
        ".....K45K.....",
        "....K4452K....",
        "....K3452K....",
        ".KK.K3452K....",
        "K45KK3452K.KK.",
        "K452K3452KK45K",
        "K352K3442K442K",
        "K342K2342K342K",
        ".K34K2342K342K",
        ".K32K2332K32K.",
        "..K3K2332K32K.",
        "..K21K232K2K..",
        ".KK31K231KKKK.",
        "KrqKK1221KKqpK"], 1, 1,
            {"K": INK, "1": TEAL[1], "2": TEAL[2], "3": TEAL[3], "4": TEAL[4], "5": TEAL[5], "p": STONE[1],
             "q": STONE[2], "r": STONE[3]})
    return s.rgba


def skull():
    s = Spr(T)
    s.stamp([
        "....KKKKKK....",
        "..KK445554K...",
        ".K344455555K..",
        ".K3444444455K.",
        "K23444444444K.",
        "K233KKK44KKKK.",
        "K232KKK44KKK4K",
        "K2223KK3K4KK3K",
        ".K2233333333K.",
        "..KK23K3K3KK..",
        ".cdK22K3K3K.cd",
        "bccdKKKKKKKbcc"], 1, 4,
            {"K": INK, "2": BONE[1], "3": BONE[2], "4": BONE[3], "5": BONE[4], "b": MOSS[2], "c": KEY["c"],
             "d": KEY["d"]})
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                      # two fallen bricks, one cracked
        s.stamp([
            ".....KKKKKK...",
            "....K333444K..",
            ".cddK122233K..",
            "bcbcbK11222KK.",
            "K2333KKKKKK34K",
            "K1122K2K3K122K",
            "KK111KKKKKK11K"], 1, 9, ROCK)
    else:                           # a broken jar
        c = {"K": INK, "1": hx("5e2a30"), "2": hx("91463a"), "3": hx("bd6a45"), "4": hx("dc9a63")}
        s.stamp([
            "...KKK........",
            "..K344K.......",
            "..K2334K..KK..",
            ".K12K333KK34K.",
            ".K12KK23K2334K",
            "K112KK12K1223K",
            "KKKKKKKKKKKKKK"], 1, 9, c)
    return s.rgba


def foreground(k):
    """Dark blades in front of the characters: a frame, so two tones darker than the lip."""
    s = Spr(T)
    dark = [MOSS[0], MOSS[1], MOSS[1]]
    mid = [MOSS[1], MOSS[1], MOSS[2]]
    if k == 1:
        for a in ((3, 7, -2), (9, 6, 2.5), (6, 9, 1)):
            blade(s, *a, dark, 1.5)
        for a in ((5, 5, -2), (8, 7, 1)):
            blade(s, *a, mid, 1.4)
    else:
        for a in ((6, 6, -2.5), (12, 7, 2), (10, 4, -1)):
            blade(s, *a, dark, 1.5)
        for a in ((8, 7, -1), (11, 5, 2.5)):
            blade(s, *a, mid, 1.4)
    return s.rgba


# --- interior detail -------------------------------------------------------------------------
def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*hx("170f1f")[:3], (0, 52, 100, 150)[level])
    return out


BACK = {"b": hx("241c36"), "s": hx("191328"), "l": hx("2d2442"), "d": hx("1f1830")}


def backwall(level):
    """Dark masonry behind open air. Level 2 is the same wall fading into the haze."""
    full = [
        "llllbbbbbslllbbb",
        "bbbbbbbbbsbbbbbb",
        "bbbbbbbbbsbbbbbb",
        "bbbbbbbbbsbbbbbb",
        "bbbbbbbddsbbbbbb",
        "bbbbbdddbsbbbbbb",
        "bbbddddddsbbbddd",
        "ssssssssssssssss",
        "lbbslllllbbbbbbl",
        "bbbsbbbbbbbbbbbb",
        "bbbsbbbbbbbbbbbb",
        "bbbsbbbbbbbbbbbb",
        "bbbsbbbbbbbbbddb",
        "bbbsbbbbbbbddddb",
        "bddsbbdddddddddd",
        "ssssssssssssssss"]
    s = Spr(T)
    s.stamp(full, 0, 0, BACK)
    if level == 2:
        s.rgba[..., 3] = 120
    return s.rgba


def inlay(which):
    n = 32 if which in "ab" else 16
    s = Spr(n)
    rim = KEY["1"]
    st = [hx("2b2438"), hx("3f3650"), hx("574c66"), hx("776c80")]
    if which == "a":                # a fallen column: three drums and the capital
        def drum(t0, t1, half, tones):
            c, d = math.cos(math.radians(-24)), math.sin(math.radians(-24))

            def q(t, o):
                return (3 + t * c - o * d, 24 + t * d + o * c)
            body = s.poly([q(t0, -half), q(t1, -half), q(t1, half), q(t0, half)])
            s.put(kit.R.dilate(body) & ~body, rim)
            s.put(body, tones[1])
            s.put(s.poly([q(t0, -half), q(t1, -half), q(t1, -half + 2), q(t0, -half + 2)]) & body, tones[2])
            s.put(s.poly([q(t0, half - 2.4), q(t1, half - 2.4), q(t1, half), q(t0, half)]) & body, tones[0])
            s.put(s.line(q(t0 + 1, 0.4), q(t1 - 1, 0.4)) & body, tones[0])
        drum(0, 8.2, 4.4, st)
        drum(9.6, 18.0, 4.4, st)
        drum(19.4, 24.5, 4.4, st)
        drum(25.0, 28.0, 6.2, st[1:] + st[3:])
    elif which == "b":              # a buried arch of cut stones round a faint lantern sign
        cx, cy = 16, 19
        for i in range(7):
            a0, a1 = math.radians(180 + i * 180 / 7 + 2), math.radians(180 + (i + 1) * 180 / 7 - 2)
            r1 = 13.2 if i == 3 else 12.2 - (i % 2) * 0.7
            m = s.poly([(cx + r * math.cos(a), cy + r * math.sin(a)) for r, a in
                        ((7.2, a0), (r1, a0), (r1 + 0.4, (a0 + a1) / 2), (r1, a1), (7.2, a1))])
            s.put(kit.R.dilate(m) & ~m & ~s.alpha, rim)
            s.put(m, st[1 + (i in (2, 3, 4))])
            hi = m & ~kit.R.shift(m, 0, 1)
            s.put(hi, st[2 + (i in (2, 3, 4))])
        for x in (4, 23):
            m = s.rect(x, 20, x + 4, 26)
            s.put(kit.R.dilate(m) & ~m, rim)
            s.put(m, st[1])
            s.put(s.rect(x, 20, x + 4, 20), st[2])
            s.put(s.rect(x, 25, x + 4, 26), st[0])
        s.put(s.rect(10, 20, 21, 27) | (s.ell(cx, cy + 1, 6.4, 6.4)), hx("1a1220"))
        s.stamp([".gg.", "g..g", "ghhg", "ghhg", ".gg."], 14, 18, {"g": GOLD[1], "h": GOLD[2]})
    elif which == "c":              # coiled shell
        s.stamp(["...11111...",
                 "..1ttuut1..",
                 ".1trrrttt1.",
                 "1rr1111rtt1",
                 "1r1rttr1rt1",
                 "1r1r1tr1rt1",
                 "1r1rr1r1rr1",
                 "1qr1111rrq1",
                 ".1qrrrrqq11",
                 "..1qqqqq1q1",
                 "...111111q1",
                 ".........1."], 2, 2, KEY)
    else:                           # small old skull
        s.stamp(["..111111..",
                 ".1tuuut1..",
                 "1rtttttu1.",
                 "1rrtttttt1",
                 "1r11tt11t1",
                 "1q11rt11r1",
                 ".1qr11rr1.",
                 "..1qrqr1..",
                 "..1q1r11..",
                 "...1.1...."], 3, 3, KEY)
    return s.rgba


def cell(t):
    name = t["name"]
    if t["kind"] == "terrain":
        variant = int(name[5:]) if name.startswith("c_alt") else 0
        return terrain(set(t["solid_neighbours"]), variant)
    if t["kind"] == "one_way_platform":
        return platform(name.split("_")[1])
    head, _, tail = name.partition("_")
    if head == "inlay":
        big = inlay(tail[0])
        x, y = t["part"]
        return big[y * T:y * T + T, x * T:x * T + T]
    f = {"shade": shade, "backwall": backwall, "fg": foreground, "grass": grass, "rocks": rocks, "debris": debris}
    if head in f:
        return f[head](int(tail))
    if head == "vine":
        return vine(tail)
    return {"lantern": lantern, "mushrooms": mushrooms, "crystal": crystal, "roots": roots, "skull": skull}[head]()


def tiles():
    meta = json.load(open(os.path.join(kit.CURRENT, "tiles", "ruins_tiles.json")))
    sheet = np.zeros((meta["rows"] * T, meta["columns"] * T, 4), np.uint8)
    for t in meta["tiles"]:
        c, r = t["atlas"]
        sheet[r * T:r * T + T, c * T:c * T + T] = cell(t)
    return sheet


def scene(tiles_path_root, **kw):
    """640x360 crop of mossgate_walk drawn with the tiles and props under `tiles_path_root`."""
    import ruins_scene
    return ruins_scene.scene(tiles_path_root, **kw)


def build():
    kit.save(tiles(), "tiles/ruins_tiles.png")
    try:
        import ruins_props
    except ImportError:
        return
    ruins_props.build()


if __name__ == "__main__":
    build()
