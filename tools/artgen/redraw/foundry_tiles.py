"""Cinderworks: the 8x8 tile sheet, drop-in for tiles/foundry_tiles.png.

The rock is a mass of soot-black fired brick: one flat warm dark up to every shared tile border, a few
soft brick faces inside, never a course that could be counted. All contrast sits on the edges: a worn
brass plate bent over the top with slag that ran down and set, burnt brick ends at the sides, a chipped
sooty soldier course underneath. Built like ruins_tiles.py: pixel stamps over the fill, corners last.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import EMBER, INK, Spr, hx

from .cinder_kit import ASH, BRASS, IRON, SOOT
from .ruins_tiles import blade, lay, settle

T = 16
R = kit.R
FILL = hx("332427")
KEY = {
    "K": INK, "1": hx("1c1319"), "2": hx("281b20"), "3": FILL,
    "p": hx("3b292b"), "q": hx("4c3431"), "r": hx("6a4a3a"), "t": hx("86603f"),     # burnt brick
    "A": BRASS[0], "a": BRASS[1], "b": BRASS[2], "g": hx("9f6a38"), "c": BRASS[3], "d": hx("c69749"), "e": BRASS[4],
}

# --- terrain edges ---------------------------------------------------------------------------
# '0' cuts the pixel out, '.' leaves the fill.
LIP = [                             # lit edge, flat front with two bolts, dark fold; set slag under it
    "eeeeeeeeeeeeeeee",
    "ddddddcdddddddcc",
    "ccddccccccccddcc",
    "ggbbggggggggbbgg",
    "bbaabbbbbbbbbabb",
    "AAAAAAAAAAAAAAAA",
    "qqqqqrrqqqqqrrqq",
    "1qq1qqrq1qq1qrqq",
    "1qq1.1qq1111qqq1",
    ".11..1qq1..11111",
    "......11........",
]
LIP_L = [
    "00cdeeee",
    "0cddddcd",
    "acdccccc",
    "acdcgggg",
    "agccbbba",
    "agcbAAAA",
    "agcb111.",
    "addb1...",
    "aaab1...",
    "agcb1...",
    "abba1...",
    "KAAA1...",
    "K111....",
]
LIP_R = [
    "eeeedc00",
    "ddcdddc0",
    "cccccdda",
    "ggggccda",
    "abbbgcda",
    "AAAAbcda",
    ".111bcda",
    "...1bddA",
    "...1baaA",
    "...1bcdA",
    "...1abcK",
    "...1AAAK",
    "....111K",
]
FACE_L = [
    "Kqrrrq1.",
    "Kpqqqq1.",
    "Kpqqqq1.",
    "Kppppp1.",
    "K1111112",
    "Kprrq1..",
    "Kpqqq1..",
    "Kpqqq1..",
    "Kppqp1..",
    "Kpppp1..",
    "K111112.",
    "Kqrrrrq1",
    "Kpqqqqq1",
    "Kpqqqqp1",
    "Kpppppp1",
    "K111111.",
]
FACE_R = [
    ".1qrrttK",
    ".1qqqqrK",
    ".1pqqqqK",
    ".1pppppK",
    "2111111K",
    "1qrrrttK",
    "1qqqqqrK",
    "1pqqqqqK",
    "1ppppppK",
    ".211111K",
    "..1rrttK",
    "..1qqqrK",
    "..1qqqqK",
    "..1pqqqK",
    "..1ppppK",
    ".211111K",
]
UNDER = [                           # rows 10..15: the last course, knocked ragged and hung with soot
    "................",
    "1111111111111111",
    "qqqqqq1qqqqqqqqq",
    "ppppp11pppppp11p",
    "1pp11K11pppp1K11",
    "KKKKK00KKKKKK00K",
]
CORNER_BL = ["Kpq1", "Kpp1", "0K11", "00KK"]
CORNER_BR = ["1qrK", "1ppK", "11K0", "KK00"]
INNER_TL = ["eedb1.", "dcda1.", "ccda1.", "ggcb1.", "bbba1.", "AAAA1.", "11111."]
INNER_TR = [".1cdee", ".1addc", ".1adcc", ".1bcgg", ".1abbb", ".1AAAA", ".11111"]
INNER_BL = [".....", "111..", "qq1..", "pp1..", "1p1..", "KK1.."]
INNER_BR = [".....", "..111", "..1qq", "..1pp", "..1p1", "..1KK"]

# Brick faces inside the mass: barely off the fill, one per cell, each at its own height.
DEEP = {**KEY, "1": hx("2a1d22"), "f": hx("2f2125"), "p": hx("36272a"), "q": hx("3a2a2c"), "r": hx("41302f"),
        "t": hx("4a3835"), "G": hx("5e302c"), "H": hx("80442e")}
FILLS = {
    0: (0, 0, []),
    3: (2, 9, ["...qqqq....",           # a flush brick, one corner still sharp
               ".qqqqqqqqq.",
               ".pqqqqqqqq.",
               "..ppppqq..."]),
    4: (1, 2, ["....fffff.....",        # soaked with soot
               ".ffffffffffff.",
               "ffffffffffffff",
               "..ffffffffffff",
               "....fffffff..."]),
    1: (2, 3, [".rrrrrr1.....",         # three faces of an older wall
               ".qqqqqq1rrr..",
               ".qqqqqp1qqqq.",
               ".pppppp1qqqq.",
               "1111111111111",
               "...1rrrrrr1..",
               "...1qqqqqq1..",
               "...1qqqppp1..",
               "....111111..."]),
    2: (5, 7, ["..1111..",              # a lost nut
               ".1trrr1.",
               "1tr11rr1",
               "1rq11qr1",
               ".1qqqq1.",
               "..1111.."]),
    5: (1, 2, ["11...........",         # a crack
               ".111.........",
               "..q111.......",
               "....qq11.....",
               "......111....",
               ".......q11...",
               "......11q111.",
               "......1...q11"]),
    6: (3, 2, ["rrrrrr1....",           # two faces, one sunk
               "qqqqqqq1...",
               "qqqqqpp1...",
               "1ppppp11...",
               ".1111111ff.",
               "...ffffffff",
               "....ffffff."]),
    7: (4, 8, [".rrrrrrr..",            # one half brick
               "1qqqqqqqq.",
               "1qqqqqqpp1",
               "1ppppppp1.",
               ".1111111.."]),
    8: (3, 5, ["..ff......",            # a clinker that never went quite cold
               ".fffffff..",
               "fffGGfffff",
               "ffGHHGffff",
               ".fffGGfff.",
               "...ffff..."]),
}


def fill(variant=0):
    px = np.zeros((T, T, 4), np.uint8)
    px[...] = FILL
    x, y, art = FILLS[variant]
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
        lay(px, [("." * 8 if not w else r[:8]) + ("." * 8 if not e else r[8:]) for r in LIP], 0, 0, KEY)
        if not w:
            lay(px, LIP_L if s else LIP_L[:10], 0, 0, KEY)
        if not e:
            lay(px, LIP_R if s else LIP_R[:10], 8, 0, KEY)
    if n and w and "NW" not in solid:
        lay(px, INNER_TL, 0, 0, KEY)
    if n and e and "NE" not in solid:
        lay(px, INNER_TR, 10, 0, KEY)
    if s and w and "SW" not in solid:
        lay(px, INNER_BL, 0, 10, KEY)
    if s and e and "SE" not in solid:
        lay(px, INNER_BR, 11, 10, KEY)
    return px


# --- platforms -------------------------------------------------------------------------------
PK = {"K": INK, "a": BRASS[1], "b": BRASS[2], "c": BRASS[3], "d": hx("c69749"), "e": BRASS[4],
      "h": IRON[1], "i": IRON[2], "j": IRON[3], "k": IRON[4]}
GRATE = [                           # brass lip, a slotted iron grate you see through, a thin rail
    "eeeeeeeeeeeeeeee",
    "cccbccccccccbccc",
    "KKKKKKKKKKKKKKKK",
    "jiK0jiK0jiK0jiK0",
    "iiiiiiiiiiiiiiii",
    "KKKKKKKKKKKKKKKK",
]


def platform(kind):
    s = Spr(T)
    s.stamp([r.replace("0", ".") for r in GRATE], 0, 0, PK)
    if kind == "m":                 # a stirrup under the joint
        s.stamp(["KjiK", "KihK", ".KK."], 6, 5, PK)
    if kind in ("l", "single"):
        s.rgba[0:6, 0] = 0
        s.stamp(["K", "K", "K", "K", "K"], 0, 0, PK)
        s.stamp(["dee", "cdc", "bcb", "bcK", "abK", "KKK"], 1, 0, PK)
        s.stamp(["KjihK", "KjihK", "KihK.", "KiK..", ".K..."], 2, 5, PK)
    if kind in ("r", "single"):
        s.rgba[0:6, 15] = 0
        s.stamp(["K", "K", "K", "K", "K"], 15, 0, PK)
        s.stamp(["eed", "cdc", "bcb", "Kcb", "Kba", "KKK"], 12, 0, PK)
        s.stamp(["KijkK", "KijkK", ".KijK", "..KiK", "...K."], 9, 5, PK)
    return s.rgba


# --- decorations -----------------------------------------------------------------------------
def grass(k):
    s = Spr(T)
    dry = [SOOT[1], SOOT[2], SOOT[3]]
    pale = [SOOT[2], SOOT[3], hx("82664f")]
    ash = {"1": ASH[1], "2": hx("544a57"), "3": ASH[2]}
    if k == 1:                      # dead cinder weeds
        for a in ((4, 6, -2), (12, 7, 2)):
            blade(s, *a, dry)
        for a in ((6, 9, -2.5), (9, 10, 1.5), (13, 4, 1.5)):
            blade(s, *a, pale)
        s.stamp(["..3333....", ".32222233.", "3222211222"], 3, 13, ash)
    elif k == 2:                    # an ash tuft
        for a in ((5, 5, -2.5), (9, 6, 1), (12, 5, 2)):
            blade(s, *a, dry)
        s.stamp(["....33......", "..332223.33.", ".32222223222", "322211222112"], 2, 12, ash)
    else:                           # wire that burst out of the plate and curled over
        s.stamp([
            "....hijj......",
            "...hi..jj.....",
            "..hi....ij....",
            "..hi....hi....",
            "..hi...hi.....",
            "..hi..........",
            "...hi....hii..",
            "...hi...hi.ij.",
            "...hi..hi...i.",
            "..33i3hi......",
            ".22233333332..",
            "22222222222222"], 1, 4, {**ash, "h": IRON[1], "i": hx("454960"), "j": hx("5f667c")})
    return s.rgba


SLAG = {"K": INK, "1": SOOT[1], "2": SOOT[2], "3": SOOT[3], "4": SOOT[4], "5": hx("9d8574"), "v": IRON[1], "w": IRON[2]}


def rocks(k):
    s = Spr(T)
    if k == 1:                      # a poured lump, the last wave of it folded over
        s.stamp(["...KKKKKK.....",
                 "..K344444KK...",
                 ".K23333344K...",
                 ".K122222333KK.",
                 "K1KK122222K34K",
                 "K123K1112K233K",
                 "K11222111K122K",
                 "KK1111111KK11K"], 1, 8, SLAG)
    else:                           # a clinker with a glassy break
        s.stamp(["......KKKK....",
                 "....KK444K....",
                 "...K33344K....",
                 "..K2233wwvK...",
                 "..K223wwwvK...",
                 ".K1222wwvvKK..",
                 ".K1122vvv133K.",
                 "K1112211112334",
                 "K11K22111122K.",
                 "K111K1111112K.",
                 "KK11111KK111K."], 1, 5, {**SLAG, "4": SLAG["4"]})
        s.rgba[12, 14] = INK
    return s.rgba


CHAIN = {"K": IRON[0], "h": IRON[1], "i": hx("454960"), "j": hx("5f667c")}
LINKS = [                           # 16-periodic: open links, the ones seen edge-on between them
    ".iiij.",
    "ii..jj",
    "hi..ij",
    "hi..ij",
    "ii..jj",
    ".hiii.",
    "..ij..",
    "..ij..",
    ".hiij.",
    "hi..ij",
    "hi..ij",
    "hi..ij",
    "hi..ij",
    ".hiii.",
    "..ij..",
    "..ij..",
]


def vine(part):
    """A hanging chain; the parts share its line at x 4..9."""
    s = Spr(T)
    s.stamp(LINKS[:8] if part == "end" else LINKS, 4, 0, CHAIN)
    if part == "top":               # the bracket, and a second chain that tore off
        s.stamp(["..ij.", "..ij.", ".hii.", "hi.ij", "hi.ij", "hi.ij", ".hii.", "..i..", ".hi..", ".h..."], 10, 0, CHAIN)
        s.stamp(["KhiiiiiiiihK", ".KKKKKKKKKK."], 3, 0, CHAIN)
    elif part == "end":
        s.stamp(["..hij..",
                 "...ij..",
                 "...hij.",
                 "h...ij.",
                 "ih..ij.",
                 "ii.hij.",
                 "hiiiij.",
                 ".hhii.."], 4, 8, CHAIN)
    return s.rgba


def roots():
    """A pipe that ends in the air, its last drip gone hard."""
    s = Spr(T)
    s.stamp([
        "..KihhK..KhK....",
        "..KjihK..KhK....",
        ".KKKKKKK.KiK....",
        ".KgggbaK.KhK....",
        ".KKKKKKK.KK.....",
        "..KjihK.........",
        "..KjihhKKK......",
        "..KjiihhhhKK....",
        "...KjiiiihhK....",
        "....KKKjihhK....",
        "......KKKKKKK...",
        "......KggbbaK...",
        "......KKKKKKK...",
        "........23K.....",
        "........12......",
        "........1......."], 1, 0,
            {"K": INK, "h": IRON[1], "i": IRON[2], "j": IRON[3], "g": BRASS[2], "b": hx("6e4430"), "a": BRASS[1],
             "1": SOOT[2], "2": SOOT[2], "3": SOOT[3]})
    return s.rgba


HOT = {"K": INK, "1": SOOT[1], "2": SOOT[2], "3": SOOT[3], "4": SOOT[4], "m": EMBER[1], "n": EMBER[2], "o": EMBER[3],
       "y": EMBER[4], "w": EMBER[5]}


def lantern():
    s = Spr(T)
    s.stamp([
        "......KjK.......",
        "......KiK.......",
        "....KKKjKKK.....",
        "...KjjiiihhK....",
        "..KjiiiiihhhK...",
        "..KKKKKKKKKKK...",
        "...KnoKoKonK....",
        "...KoyKyKyoK....",
        "...KowKwKyoK....",
        "...KoyKyKyoK....",
        "...KnoKoKonK....",
        "..KKKKKKKKKKK...",
        "..KbccccbbbaK...",
        "...KKbbbaKK.....",
        ".....KKKK......."], 0, 0,
            {**HOT, "h": IRON[1], "i": IRON[2], "j": IRON[3], "a": BRASS[1], "b": BRASS[2], "c": BRASS[3]})
    return s.rgba


def mushrooms():
    """Slag blisters: crusted domes that burst open at the top and still glow inside."""
    s = Spr(T)
    s.stamp([
        "......KKKK......",
        "....KK3344KK....",
        "...K3nooon34K...",
        "...K2noyyon3K...",
        "..K22mnoon233K..",
        "..K122mnm2223K..",
        ".KK1122n12222KK.",
        "K34K112n1122K44K",
        "K2onK111m11Kno3K",
        "K1mn2K11111K2n2K"], 0, 6, HOT)
    return s.rgba


def crystal():
    """Clinker grown into blunt ember prisms."""
    s = Spr(T)
    s.stamp([
        "........KKK.....",
        ".......KoyyK....",
        "......KnoyyK....",
        "......KnoyoK....",
        "..KKK.KnooK.....",
        ".KooyKmnooK.KKK.",
        ".KnooKmnooKKoyyK",
        ".KmnooKnooKnooyK",
        "..KmnoKnoKKnooK.",
        "..KmnoKnoKmnooK.",
        "...KmnKnoKmnoK..",
        "..KKmnKnnKmnK...",
        ".K3KKmKmnKmKKKK.",
        "K2333KKmmK3344K.",
        "K11222233322223K"], 0, 1, HOT)
    return s.rgba


def gear(s, cx, cy, r0, r1, r2, teeth, turn, gone=()):
    """Mask of a toothed ring: root radius r1, tip radius r2, hole r0."""
    m = s.ell(cx, cy, r1, r1)
    for i in range(teeth):
        if i in gone:
            continue
        a = turn + 360 * i / teeth
        w = 360 / teeth * 0.27
        m |= s.poly([kit.polar(cx, cy, r1 - 1.5, a - w * 1.2), kit.polar(cx, cy, r2, a - w * 0.8),
                     kit.polar(cx, cy, r2, a + w * 0.8), kit.polar(cx, cy, r1 - 1.5, a + w * 1.2)])
    return m & ~s.ell(cx, cy, r0, r0)


def skull():
    """A broken cog, standing in the ash."""
    s = Spr(T)
    s.stamp([
        "......KKKK......",
        "..KKK.KjjK.KK...",
        ".KjjiKKjiKKiiK..",
        ".KijjjjjiiiiiK..",
        "..KjjiiiiiihK...",
        "KKKjiiKKKiihKK..",
        "KjjiiKhhhKiiK...",
        "KiiihKh.hKhK....",
        "KKKihK..KKK..KK.",
        "..KihK...KKKKjiK",
        "..KhhK..KhiiihhK"], 0, 5, {"K": INK, "h": IRON[1], "i": IRON[2], "j": hx("67606a")})
    s.rgba[12:16, 6:9] = 0
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                      # two fallen bricks and a rivet
        s.stamp([
            "....KKKKKK....",
            "...K444443K...",
            "...K222222KKK.",
            "..KKKKK111K34K",
            ".K44443KKKK22K",
            "K122222K.KKKKK",
            "K111111K.KwvK."], 1, 9, SLAG)
    else:                           # a bent length of pipe on some cinders
        s.stamp([
            "KKKK..........",
            "KwwvKKKK......",
            "KvvwwwwvKKKK..",
            ".KKKvvwwwwwvK.",
            "..K33KKvvvwvK.",
            ".K12233KKKKK..",
            "K1111122KK233K"], 1, 9, SLAG)
    return s.rgba


def foreground(k):
    """In front of the characters: scrap wire and cinders, only just off black."""
    s = Spr(T)
    lo, mid = hx("1e1620"), hx("30232a")
    if k == 1:
        s.put(s.blob([(1, 16), (4, 13.5), (8, 12.5), (12, 14), (15, 16)]), lo)
        s.put(s.limb([(6, 15), (4, 11), (5, 7.5), (8, 7)], 1.1, 0.7), lo)
        s.put(s.limb([(9, 15), (11, 11), (14, 10)], 1.1, 0.7), lo)
        s.put(s.line((5, 13), (8, 12), (10, 13)), mid)
    else:
        s.put(s.blob([(0, 16), (3, 14), (7, 14.5), (10, 12), (13, 13.5), (15, 16)]), lo)
        s.put(s.poly([(2, 15), (4, 8), (7, 9), (6, 15)]), lo)
        s.put(s.line((4, 8), (6, 9)) | s.line((9, 13), (11, 12)), mid)
    return s.rgba


# --- interior detail -------------------------------------------------------------------------
def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*hx("120c14")[:3], (0, 80, 135, 185)[level])
    return out


BACK = {"b": hx("1b1c2c"), "s": hx("171827"), "l": hx("1f2133"), "d": hx("191a29")}


def backwall(level):
    """Old slate brick under soot: single faces a shade off, no joint that runs on into the next tile."""
    s = Spr(T)
    s.put(s.rect(0, 0, 15, 15), BACK["b"])
    s.stamp([
        "................",
        ".llllllll.......",
        ".llllllll.......",
        ".lllllll........",
        ".llllll....ddd..",
        ".sssss...ddddddd",
        "dd.......ddddddd",
        "ddd........ddddd",
        "................",
        "......llllll....",
        "......lllllll...",
        "......lllllll...",
        "........lllll...",
        ".......sssss....",
        ".dddd...........",
        "dddddd.........."], 0, 0, BACK)
    if level == 2:
        s.rgba[..., 3] = 100
    return s.rgba


def inlay(which):
    s = Spr(32 if which in "ab" else 16)
    rim = KEY["1"]
    ir = [hx("22202d"), hx("302f3e"), hx("404152"), hx("565968")]
    br = [hx("33222a"), hx("4c322e"), hx("6e4a35"), hx("8a623e")]
    if which == "a":                # a dead gear wheel, cracked through, two teeth gone
        cx, cy = 15.5, 15.5
        ring = gear(s, cx, cy, 6.6, 10.6, 14.2, 9, -78, gone=(3, 6))
        spokes = R.empty(32, 32)
        for a in (-60, 60, 180):
            spokes |= s.limb([(cx, cy), kit.polar(cx, cy, 8, a)], 1.6)
        hub = s.ell(cx, cy, 3.4, 3.4)
        m = ring | spokes | hub
        s.put(R.dilate(m) & ~m, rim)
        s.put(m, ir[1])
        s.put(m & ~R.shift(m, 0, 1), ir[3])
        s.put(m & ~R.shift(m, 0, 2) & R.shift(m, 0, 1), ir[2])
        s.put(m & ~R.shift(m, 0, -1), ir[0])
        s.put(hub, br[1])
        s.put(hub & ~R.shift(hub, 0, 1), br[2])
        s.put(s.rect(15, 15, 16, 16), rim)
        s.put(s.line((22, 6), (20, 9), (22, 11)) & m, rim)
    elif which == "b":              # a bricked-up furnace mouth; behind the bricks something still glows
        cx, cy = 16, 17
        for i in range(9):
            a0, a1 = 180 + i * 20 + 1.5, 180 + (i + 1) * 20 - 1.5
            r1 = 13.4 - (i % 3 == 1) * 0.8
            m = s.poly([kit.polar(cx, cy, 8.4, a0), kit.polar(cx, cy, r1, a0), kit.polar(cx, cy, r1, a1), kit.polar(cx, cy, 8.4, a1)])
            s.put(R.dilate(m) & ~m & ~s.alpha, rim)
            s.put(m, br[1])
            s.put(m & ~R.shift(m, 0, 1), br[2])
        mouth = s.rect(8, 17, 23, 27) | (s.ell(cx, cy, 7.8, 7.8) & s.rect(0, 0, 31, 17))
        s.put(R.dilate(mouth) & ~mouth & ~s.alpha, rim)
        s.put(mouth, rim)
        for x0, x1, y in ((12, 16, 11), (18, 20, 11), (9, 12, 15), (14, 19, 15), (21, 22, 15), (8, 10, 19), (18, 22, 19),
                          (9, 13, 23), (15, 19, 23), (21, 23, 23)):
            b = s.rect(x0, y, x1, y + 2)
            s.put(b, hx("3f2b2e"))
            s.put(b & s.rect(0, y, 31, y), hx("523731"))
        s.stamp([".GG...", "GHHHG.", "GHJJHG", ".GHHG."], 12, 18, {"G": hx("5e2a2a"), "H": hx("9a4a2c"), "J": hx("c8743a")})
        for x in (4, 24):
            m = s.rect(x, 19, x + 3, 27)
            s.put(R.dilate(m) & ~m & ~s.alpha, rim)
            s.put(m, br[1])
            s.put(s.rect(x, 19, x + 3, 19) | s.rect(x, 24, x + 3, 24), br[2])
            s.put(s.rect(x, 23, x + 3, 23), rim)
    elif which == "c":              # a pressure gauge, its needle dropped, on a stub of pipe
        s.stamp(["...11111...",
                 "..1bbbba1..",
                 ".1buuuuua1.",
                 "1buuttuuua1",
                 "1buutttuua1",
                 "1buuu11uua1",
                 "1buuu111ua1",
                 "1auuuuu11a1",
                 ".1auuuuua1.",
                 "..1aaaaa1..",
                 "...1ji1....",
                 "...1ji111..",
                 "...1jiii1..",
                 "....11111.."], 2, 1, {"1": rim, "a": br[1], "b": br[2], "u": hx("443d42"), "t": hx("524a4d"),
                                         "i": ir[1], "j": ir[2]})
    else:                           # a casting ladle, the slag gone hard in it
        s.stamp(["..........11..",
                 ".........1ji1.",
                 ".........1i1i1",
                 "........1ji111",
                 ".......1ji1...",
                 ".......1i1....",
                 ".11111111i1...",
                 "1jrrrrrrji1...",
                 "1jjrrqqjii1...",
                 "1jiiiiiiih1...",
                 ".1iiiiihh1....",
                 ".1iiihhhh1....",
                 "..1hhhhh1.....",
                 "...11111......"], 1, 1, {"1": rim, "h": ir[0], "i": ir[1], "j": ir[2], "q": br[0], "r": br[1]})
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


TILES = {"foundry": cell}
