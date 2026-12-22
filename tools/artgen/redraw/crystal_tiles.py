"""Crystal Caverns: the 8x8 tile sheet, drop-in for tiles/crystal_tiles.png.

Ink-blue rock, one flat tone up to every shared tile border; inside it a few big facet planes, barely
off the fill. The contrast sits on the edges: a frost crust on top (hand-placed, 16-periodic) that hangs
down in cut points, tall split facets at the sides, a dark broken underside. Every edge is a pixel stamp
laid over the fill, corners last.
"""
from __future__ import annotations

import artkit as kit
import numpy as np
from artkit import BONE, INK, STEEL, VIOLET, Spr, hx

from .crystal_palette import BACK, FROST, QUARTZ, ROCK, ROSE, SEAM
from .ruins_tiles import lay, settle

T = 16
FILL = ROCK[2]
KEY = {"K": ROCK[0], "1": ROCK[1], "2": SEAM[0], "3": FILL, "4": ROCK[3], "5": ROCK[4], "6": hx("425589"),
       "a": FROST[0], "b": FROST[1], "c": FROST[2], "d": FROST[3], "g": hx("6cc8d3"), "e": FROST[4]}

# --- terrain edges ---------------------------------------------------------------------------
# '0' cuts the pixel out, '.' leaves the fill.
LIP = [                             # an unbroken bright line, then a crust that hangs down in one long point
    "gggggggggggggggg",
    "dddddddddddddddd",
    "dddddddddddddddd",
    "ddcccddddddddccd",
    "cccccccddddccccc",
    "bbcccbccddcbbccc",
    "1bbcb1bccdcb1bbb",
    "11bb111bccb111b1",
    "..1b1..1bccb1.1.",
    "...1....1bcb1...",
    ".........1bb1...",
    "..........11....",
]
LIP_L = [
    "000eeegg",
    "00eggddd",
    "0eggdddd",
    "aggddccd",
    "agdcccbc",
    "abdccbbb",
    "abcccb11",
    "0abccb1.",
    "0abbcb1.",
    "K1abb1..",
    "K41ab1..",
    "K541b1..",
    "K5541...",
]
LIP_R = [
    "gggeee00",
    "ddddgge0",
    "ddddddge",
    "dcccddga",
    "ccbccdca",
    "cb1bccda",
    "b1.1bcba",
    "1..1bcb0",
    "...1bba0",
    "....1b1K",
    "...1516K",
    "..14556K",
    "..14455K",
]
FACE_L = [                          # one upright ridge that wanders: long planes, no joints, no courses
    "K55444..",
    "K55444..",
    "K55544..",
    "K55544..",
    "K555544.",
    "K555544.",
    "K555554.",
    "K555544.",
    "K155544.",
    "K415544.",
    "K441544.",
    "K44444..",
    "K54444..",
    "K55444..",
    "K55444..",
    "K55444..",
]
FACE_R = [
    "..44556K",
    "..44556K",
    ".444556K",
    ".445566K",
    ".445566K",
    ".455666K",
    ".445566K",
    ".445566K",
    ".444556K",
    "..44556K",
    "..44455K",
    "..44451K",
    "..44515K",
    "..44155K",
    "..44555K",
    "..44556K",
]
UNDER = [                           # rows 10..15
    "................",
    ".....2222.......",
    "2222222112222222",
    "1144122114441122",
    "K1441K1K114441KK",
    "0KKKK0K0KKKKKK00",
]
CORNER_BL = ["K44.", "K14.", "0K11", "00KK"]
CORNER_BR = [".45K", ".41K", "11K0", "KK00"]
INNER_TL = ["dddcb1", "ddcb1.", "dcb1..", "cb1...", "b1....", "1....."]
INNER_TR = ["1bcddd", ".1bcdd", "..1bcd", "...1bc", "....1b", ".....1"]
INNER_BL = [".....", "1....", "41...", "541..", "K41.."]
INNER_BR = [".....", "....1", "...14", "..146", "..15K"]


def buried(px, planes):
    """Facet planes inside the rock: [(points, colour)]. They stay clear of the outer ring."""
    s = Spr(T)
    s.rgba = px
    inside = s.rect(1, 1, 14, 14)
    for pts, col in planes:
        s.put(s.poly(pts) & inside, col)


# The common variants (0, 3, 4) are bare rock or one faint plane; every shape sits at its own height.
FILLS = {
    0: [],
    3: [([(2, 11), (9, 7), (13, 9), (6, 13)], SEAM[1])],
    4: [([(2, 7), (6, 1), (13, 4), (14, 11), (9, 14)], hx("1a203f"))],
    6: [([(2, 3), (8, 1.5), (13, 6), (10, 13), (5, 10)], SEAM[1]), ([(8, 1.5), (13, 6), (10, 13)], hx("222c50"))],
    7: [([(1, 9), (4, 6), (7, 10), (4, 14)], SEAM[1]), ([(4, 6), (7, 10), (4, 14)], hx("222c50"))],
    5: [], 1: [], 2: [], 8: []}
ART = {
    5: (2, 3, ["a..........", ".aa........", "...ab....a.", "....1aaaa..", "......1a...", ".......ba..", "........1a."]),
    1: (3, 2, ["......11.", ".....151.", "..1.1551.", ".1511551.", ".1551541.", "..15511..", "..1541...",   # shards, sunk askew
               "...11...."]),
    2: (4, 5, ["......11", "....11r1", "..11rR1.", ".1rrR1..", "1qrr1...", "1qq1....", ".11....."]),
    8: (3, 3, ["..ss.......", ".ssass.....", "sssabs.sss.", ".ssass.sas.", "..sss..sss.", "....ssss...", "...ssass...",
               "....sss...."]),
}
DEEP = {**KEY, "1": SEAM[0], "4": hx("202a4c"), "5": hx("252f54"), "a": hx("1c2d4e"), "b": hx("1f3c5e"), "s": SEAM[1],
        "q": hx("2a2348"), "r": hx("382850"), "R": hx("49305c")}


def fill(variant=0):
    px = np.zeros((T, T, 4), np.uint8)
    px[...] = FILL
    buried(px, FILLS[variant])
    if variant in ART:
        x, y, art = ART[variant]
        lay(px, art, x, y, DEEP)
    return px


def terrain(solid, variant=0):
    px = fill(variant)
    n, e, s, w = (d in solid for d in "NESW")
    if not w:
        lay(px, FACE_L, 0, 0, KEY)
    if not e:
        lay(px, FACE_R, 8, 0, KEY)
    if not s:
        lay(px, UNDER, 0, 10, KEY)
        if not w:
            lay(px, CORNER_BL, 0, 12, KEY)
        if not e:
            lay(px, CORNER_BR, 12, 12, KEY)
    if not n:
        half = [("." * 8 if not w else r[:8]) + ("." * 8 if not e else r[8:]) for r in LIP]
        lay(px, half, 0, 0, KEY)
        if not w:
            lay(px, LIP_L if s else LIP_L[:10], 0, 0, KEY)
        if not e:
            lay(px, LIP_R if s else LIP_R[:10], 8, 0, KEY)
    if n and w and "NW" not in solid:
        lay(px, INNER_TL, 0, 0, KEY)
    if n and e and "NE" not in solid:
        lay(px, INNER_TR, 10, 0, KEY)
    if s and w and "SW" not in solid:
        lay(px, INNER_BL, 0, 11, KEY)
    if s and e and "SE" not in solid:
        lay(px, INNER_BR, 11, 11, KEY)
    return px


# --- platforms -------------------------------------------------------------------------------
# milky quartz, warmer and paler than all rock and ice: the caverns' blue ambient takes half of it away
# and the slab must still stand off the blue air when no lantern is near
PK = {"K": INK, "1": QUARTZ[0], "2": QUARTZ[1], "3": hx("8583a8"), "4": hx("bdb4c0"), "5": hx("e2d8cc"), "6": hx("f8f0dc"),
      "r": ROCK[1], "s": ROCK[3], "t": ROCK[4], "u": ROCK[5], "c": FROST[2], "d": FROST[3]}
SLABS = [                           # 16-periodic: two slabs of different length, split on the slant
    "6666656666666666",
    "5555525555555555",
    "4444255444445544",
    "3343244334443333",
    "2222132222222222",
    "KKKKKKKKKKKKKKKK",
]
SPUR = ["KsttuK", "KsttuK", "KrstuK", ".KstK.", ".KrtK.", "..KsK.", "..KK.."]


def platform(kind):
    s = Spr(T)
    s.stamp(SLABS, 0, 0, PK)
    if kind == "m":
        s.stamp(["KrstK", ".KsK.", "..K.."], 8, 5, PK)
    if kind in ("l", "single"):
        s.rgba[0:6, 0] = 0
        s.stamp([".K", "K6", "K4", "K3", "KK"], 0, 0, PK)
        s.rgba[0, 0] = 0
        s.stamp(SPUR, 2, 5, PK)
    if kind in ("r", "single"):
        s.rgba[0:6, 15] = 0
        s.stamp(["K.", "6K", "5K", "4K", "KK"], 14, 0, PK)
        s.rgba[0, 15] = 0
        s.stamp(SPUR, 8, 5, PK)
    return s.rgba


# --- decorations -----------------------------------------------------------------------------
def needle(s, x, h, lean, w, dark, lit, tip=None):
    """A cut glass blade standing on the floor: dark plane left, lit plane right of the ridge."""
    top = (x + lean, 16 - h)
    m = s.poly([(x - w, 16.5), top, (x + w, 16.5)]) | s.line((x, 15), top)
    s.put(m, dark)
    s.put(m & s.poly([(x, 16.5), top, (x + w + 0.6, 16.5)]), lit)
    if tip:
        s.put(m & s.rect(0, 0, 15, int(16 - h) + 1), tip)


def grass(k):
    s = Spr(T)
    f0, f1, f2, f3 = FROST[0], FROST[1], hx("2b7396"), hx("4a9db5")
    if k == 1:
        for a in ((3, 5, -2, 1.2), (12.5, 6, 2.5, 1.2)):
            needle(s, *a, f0, f1)
        for a in ((10, 9, 1.5, 1.6), (5.5, 8, -1.5, 1.6)):
            needle(s, *a, f0, f2)
        needle(s, 7.5, 12, 0.5, 1.8, f1, f2, f3)
    elif k == 2:
        for a in ((2.5, 4, -1, 1.2), (13, 4, 1.8, 1.3)):
            needle(s, *a, f0, f1)
        for a in ((5, 8, -2.2, 1.7), (8, 5, 0, 1.6)):
            needle(s, *a, f0, f2)
        needle(s, 10.5, 9, 2, 1.8, f1, f2, f3)
    else:                           # a stem that carries one rose bud
        needle(s, 4.5, 5, -2, 1.3, f0, f1)
        needle(s, 11.5, 6, 1.8, 1.4, f0, f2)
        s.put(s.line((8, 15), (7, 10), (8, 7)), FROST[1])
        s.put(s.line((9, 15), (8, 10)), FROST[0])
        s.stamp(["..K..",
                 ".KsK.",
                 "KrstK",
                 "KrstK",
                 "KqrsK",
                 ".KqK.",
                 "bbKcc"], 6, 1, {"K": ROSE[0], "q": ROSE[1], "r": ROSE[2], "s": ROSE[3], "t": ROSE[4], "b": FROST[1],
                                  "c": FROST[2]})
    return s.rgba


STONE = {"K": INK, "1": ROCK[2], "2": hx("2d3a68"), "3": hx("435389"), "4": hx("6277a8"),
         "b": FROST[1], "c": FROST[2], "d": FROST[3], "e": FROST[4]}


def rocks(k):
    s = Spr(T)
    if k == 1:
        s.stamp([".....KK.......",
                 "...KKddKK.....",
                 "..KcdddddK....",
                 ".K2ccd3ddcK...",
                 ".K22c333c4KKK.",
                 "K1222333344Kcd",
                 "K112223334K33K",
                 "KK1112233K123K"], 1, 8, STONE)
        s.rgba[13, 13:] = 0
        s.stamp(["KK.", "dcK"], 12, 12, STONE)
    else:
        s.stamp(["......KK......",
                 ".....KddK.....",
                 "....KcdddK....",
                 "....Kcdd3K....",
                 "...K2c3d34K...",
                 "...K22334cK...",
                 "..K122334dKK..",
                 "..K1223334KcK.",
                 ".K11223334K3cK",
                 ".K11122333K34K",
                 "K1111222331K3K"], 1, 5, STONE)
    return s.rgba


def vine(part):
    """Two threads of cave silk with drops of crystal, 16-periodic from top to middle to end."""
    s = Spr(T)
    k = {"a": FROST[0], "b": FROST[1], "c": hx("2b7396"), "d": hx("58aebf"), "e": FROST[4]}
    ends = {"top": (16, 16), "mid": (16, 16), "end": (9, 5)}[part]
    for (x, col), y1 in zip(((5, "b"), (11, "a")), ends):
        s.put(s.rect(x, 0, x, y1 - 1), k[col])
    small, drop = [".b.", "bcd", ".c."], [".b.", ".c.", "bcd", "bcd", ".c."]
    for art, x, y in {"top": [(drop, 4, 4), (small, 10, 9), (small, 4, 13)],
                      "mid": [(small, 10, 1), (drop, 4, 5), (small, 10, 11)], "end": []}[part]:
        s.stamp(art, x, y, k)
    if part == "end":
        s.stamp([".b.", "bcd", "bcd", "bcd", ".c.", ".c."], 4, 8, k)
        s.stamp([".a.", "abc", "abc", ".b."], 10, 4, k)
        s.stamp(small, 4, 2, k)
    if part == "top":
        s.stamp(["..abbba..abba...", "...aba....ab...."], 0, 0, k)
    return s.rgba


def roots():
    s = Spr(T)
    for x, w, n in ((3, 2.4, 9), (13, 2.0, 7), (8.5, 3, 14)):
        m = s.poly([(x - w, -1), (x + w, -1), (x + 0.6, n * 0.5), (x + 0.3, n), (x - 0.6, n * 0.55)]) | s.line((x, 0), (x, n))
        s.put(m, ROCK[3])
        s.put(m & ~s.rect(0, 0, int(x), 15), ROCK[4])
        s.put(m & s.rect(0, int(n * 0.55), 15, 15), FROST[1])
        s.put(m & s.rect(0, n - 2, 15, 15), FROST[2])
    s.stamp(["1441.1441441.44."], 0, 0, {"1": ROCK[1], "4": ROCK[3]})
    return s.rgba


def lantern():
    s = Spr(T)
    s.stamp([
        "......KjK.......",
        "......KiK.......",
        ".....KKjKK......",
        "....KhijjhK.....",
        "...KKKKKKKKK....",
        "...KiacdcaiK....",
        "...KiadedaiK....",
        "...KjcdwecjK....",
        "...KjcdwecjK....",
        "...KiadwecjK....",
        "...KiacedajK....",
        "...KiaacdaiK....",
        "...KKKKKKKKK....",
        "....KhiijK......",
        ".....KhiK.......",
        "......KK........"], 0, 0,
            {"K": INK, "h": STEEL[1], "i": STEEL[2], "j": STEEL[3], "a": FROST[1], "c": FROST[3], "d": FROST[4],
             "e": FROST[5], "w": hx("f6fff0")})
    return s.rgba


def mushrooms():
    s = Spr(T)
    s.stamp([
        "................",
        "................",
        "................",
        "....KKKKK.......",
        "...KrsttsK......",
        "..KqrrstttK.....",
        ".KqrrrrsssrK....",
        ".KpqqrrrrrqK....",
        "..KKpnmmpKKKK...",
        "....KnmK.KrstK..",
        "....KnmK.KqrssK.",
        "....KnmmKKpqqpK.",
        ".KKK.KnmK.KnmK..",
        "KqrsKKnmK.KnmK..",
        "KpqpKKnmK.KnmK..",
        ".KnKKnnmmKKnmK.."], 0, 0,
            {"K": INK, "p": VIOLET[1], "q": VIOLET[2], "r": hx("93569e"), "s": ROSE[3], "t": ROSE[4],
             "m": BONE[2], "n": BONE[1]})
    return s.rgba


def crystal():
    s = Spr(T)
    s.stamp([
        ".......KK.......",
        "......KeeK......",
        "......KdeeK.....",
        ".....KcddeK.....",
        ".....KcddeK.KK..",
        "..KK.KcddeKKeeK.",
        ".KdeKKbcdeKcdeK.",
        ".KcdeKbcddKcdeK.",
        ".KbcdKbcddKcdK..",
        "..KcdKbccdKbdKK.",
        "..KbcdKbcdKbcKtK",
        "..KbcdKbcdKcKstK",
        "...KbcKbcdKcKrsK",
        "..KKKbKbccKKqrK.",
        ".K233KKKKKK33KK.",
        "K12223333422233K"], 0, 0,
            {**STONE, "b": FROST[1], "c": hx("3f97ba"), "d": hx("74c4d6"), "e": hx("b4e6e0"), "q": ROSE[1], "r": ROSE[2],
             "s": ROSE[3], "t": ROSE[4]})
    return s.rgba


def skull():
    s = Spr(T)
    s.stamp([
        "....KK..........",
        "...KdeK.........",
        "...KcdeK........",
        "...KbcdK.KK.....",
        "....KcdKKeK.....",
        "...KKbcKcdKK....",
        ".KK44KKKKK54KK..",
        "K344444445555KK.",
        "K2344KKK3444555K",
        "K2334KKK33344444",
        "K1233KK3KKKKK333",
        ".K12233K.....KKK",
        "..KKKKK........."], 0, 3,
            {"K": INK, "1": BONE[0], "2": BONE[1], "3": hx("8a7a84"), "4": hx("b5a99f"), "5": hx("d6cdb4"),
             "b": FROST[1], "c": FROST[2], "d": FROST[3], "e": FROST[4]})
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                      # splinters of a fallen pillar
        s.stamp([
            ".......KKK....",
            ".KKK..K344KK..",
            "K344KK22334dK.",
            "K1233K1122334K",
            ".K1122KK11223K",
            "..KKKKKKKKKKK."], 1, 10, STONE)
    else:                           # a rose crystal broken off its root
        s.stamp([
            "........KKK...",
            "......KKsttK..",
            "...KKKrrssK...",
            ".KKqrrrrKK.KK.",
            "K2KqqqKK.K34K.",
            "K12KKK..K1223K"], 1, 10,
                {**STONE, "q": ROSE[1], "r": ROSE[2], "s": ROSE[3], "t": ROSE[4]})
    return s.rgba


def foreground(k):
    """Dark needles in front of the characters: a frame, two tones darker than the lip."""
    s = Spr(T)
    lo, hi, edge = ROCK[1], FROST[0], hx("1c4465")
    for a in ((3.5, 6, -2, 1.7), (11, 5, 2, 1.7), (7, 10, 1, 2.1)) if k == 1 else ((6, 5, -2.2, 1.7), (13, 6, 1.4, 1.6), (9.5, 8, -0.6, 2)):
        needle(s, *a, lo, hi)
    needle(s, *((5.5, 7, -1, 1.5) if k == 1 else (11.5, 5, 1, 1.5)), hi, edge)
    return s.rgba


# --- interior detail -------------------------------------------------------------------------
def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*hx("0c0e22")[:3], (0, 52, 100, 150)[level])
    return out


def backwall(level):
    """The cave wall behind open air: three broken planes that wrap round the tile, barely one tone
    apart, a seam only here and there, so neither rows nor columns of the grid show."""
    s = Spr(T)
    s.rgba[...] = BACK[2]
    for dx in (-T, 0, T):                       # drawn over the borders, so it runs on in every direction
        for dy in (-T, 0, T):
            def at(*pts, ox=dx, oy=dy):
                return [(x + ox, y + oy) for x, y in pts]
            s.put(s.poly(at((3, -2), (12, 1), (9, 9), (1, 6))), BACK[3])
            s.put(s.poly(at((9, 9), (12, 1), (18, 7), (15, 14))), hx("151a3b"))
            s.put(s.line(*at((9, 9), (12, 2))) | s.line(*at((9, 9), (14, 13))) | s.line(*at((1, 7), (5, 8))), BACK[1])
    if level == 2:
        s.rgba[..., 3] = 100
    return s.rgba


def shard(s, base, tip, w, lo, hi, rim):
    """A buried shard from `base` to `tip`: two planes and a dark rim."""
    (x0, y0), (x1, y1) = base, tip
    n = max(((x1 - x0) ** 2 + (y1 - y0) ** 2) ** 0.5, 0.01)
    px, py = -(y1 - y0) / n * w, (x1 - x0) / n * w
    if px < 0:
        px, py = -px, -py
    q = (x0 + (x1 - x0) * 0.72, y0 + (y1 - y0) * 0.72)
    m = s.poly([(x0 - px, y0 - py), (q[0] - px, q[1] - py), tip, (q[0] + px, q[1] + py), (x0 + px, y0 + py)])
    s.put(kit.R.dilate(m) & ~m, rim)
    s.put(m, lo)
    s.put(m & s.poly([base, tip, (q[0] + px * 1.3, q[1] + py * 1.3), (x0 + px * 1.3, y0 + py * 1.3)]), hi)


def inlay(which):
    s = Spr(32 if which in "ab" else 16)
    rim = ROCK[0]
    st = [hx("222b52"), hx("303c6a"), hx("40507f"), hx("566897")]
    ice = [hx("1f4668"), hx("2c6b8c"), hx("48949f")]
    if which == "a":                # a geode, cracked open: thick shell, hollow, crystals pointing inwards
        out = s.poly([(3, 17), (5, 9), (11, 4), (20, 3), (27, 8), (29, 16), (26, 24), (18, 28), (9, 26)])
        hole = s.poly([(7, 17), (9, 11), (14, 7.5), (20, 7.5), (24, 11), (25, 17), (22, 22), (16, 24), (10, 22)])
        s.put(kit.R.dilate(out) & ~out, rim)
        s.put(out, st[1])
        s.put(out & s.poly([(5, 9), (11, 4), (20, 3), (27, 8), (22, 9), (10, 9)]), st[2])
        s.put(out & s.poly([(3, 17), (9, 26), (18, 28), (26, 24), (18, 23), (9, 20)]), st[0])
        s.put(s.line((20, 3), (22, 8)) | s.line((3, 17), (7, 16)) | s.line((18, 28), (17, 24)), rim)
        s.put(hole, hx("0d1026"))
        for a, b, w, lo, hi in (((9.5, 23), (11.5, 14), 1.7, *ice[:2]), ((23, 21), (20.5, 14), 1.7, *ice[:2]),
                                ((13.5, 25), (15.5, 11), 2.2, hx("5a3464"), hx("7e4678")), ((19.5, 25), (18.6, 17), 1.6, *ice[:2])):
            one = Spr(32)
            shard(one, a, b, w, lo, hi, hx("0d1026"))
            m = one.alpha & hole
            s.rgba[m] = one.rgba[m]
    elif which == "b":              # a seam with a row of shards leaning one way
        for a, b, w in (((20, 25), (25, 14), 1.6), ((8, 24), (12, 11), 1.9), ((14, 26), (23, 4), 2.6), ((24, 26), (29, 20), 1.3),
                        ((5, 26), (4, 19), 1.4)):
            shard(s, a, b, w, ice[0], ice[1], rim)
        bed = s.poly([(1, 28), (4, 25), (11, 26), (15, 24), (22, 26), (26, 25), (30, 28), (22, 30), (9, 30)])
        s.put(kit.R.dilate(bed) & ~bed & ~s.alpha, rim)     # the seam they grow from
        s.put(bed, st[0])
        s.put(bed & ~kit.R.shift(bed, 0, 1), st[2])
    elif which == "c":
        s.stamp(["...111111...",
                 "..1uuutt11..",
                 ".1ttKKKtt1..",
                 "1ttKKjKKtt1.",
                 "1tKiKjkKKt1.",
                 "1tKijijKKt1.",
                 "1rtKijiKts1.",
                 ".1rtKKKts1..",
                 "..1rrrss1...",
                 "...11111...."], 2, 3, {"1": rim, "K": hx("0d1026"), "r": st[0], "s": st[1], "t": st[2], "u": st[3],
                                          "i": hx("5a3464"), "j": hx("8a4a80"), "k": hx("a86590")})
    else:
        shard(s, (4, 12), (12, 3), 1.9, ice[0], ice[1], rim)
        shard(s, (7, 13), (13, 10.5), 1.2, ice[0], ice[1], rim)
    return s.rgba


def draw(t):
    name = t["name"]
    if t["kind"] == "terrain":
        return terrain(set(t["solid_neighbours"]), int(name[5:]) if name.startswith("c_alt") else 0)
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


def cell(t):
    return settle(draw(t))


TILES = {"crystal": cell}
