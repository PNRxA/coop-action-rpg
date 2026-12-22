"""The Galewell: the 8x8 tile sheet, drop-in for tiles/gale_tiles.png.

Sandstone that lies in beds. The fill is one flat plum-grey tone up to every shared border. At the open
sides the wind has cut the soft beds back, so the hard ones stand out as pale tongues that run into the
rock and die away; on top lies one thick bone slab under sage frost, undercut along its whole length;
below, the beds have come off in long flakes. Bridges are planks on a rope, decorations lean with the
wind (left to right).
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import INK, STEEL, TEAL, Spr, hx

from .gale_kit import ROPE, ROSE, SAND
from .ruins_tiles import blade, lay, settle

T = 16
FILL = hx("30283a")
# frost F..S (light to dark), stone 6..1 (light to dark), 0 cuts the pixel out, '.' leaves the fill.
# The lantern of a player multiplies these: a lighter lip burns out to a white bar at their feet.
KEY = {
    "K": hx("17121f"), "1": hx("271f30"), "2": hx("41343f"), "3": hx("5c4a50"), "4": hx("7a665e"), "5": hx("97826b"),
    "6": hx("b09b7a"), "F": hx("a4b99b"), "f": hx("89a489"), "g": hx("68897b"), "s": hx("456b62"), "S": hx("2d4c4e"),
}

# --- terrain edges ---------------------------------------------------------------------------
LIP = [
    "ffffffffFFFfffff",
    "ffggffffffgggfff",
    "gg55ggggg5555ggg",
    "6666666666666666",
    "5555555555555555",
    "5554444455555544",
    "4444444444444444",
    "3333333344433333",
    "KKKK333333KKKKKK",
    "111KKKKKK1111111",
    ".....111........",
]
LIP_L = [
    "00ffFfff",
    "0ffggfff",
    "gfgg55gg",
    "gg666666",
    "55555555",
    "45554444",
    "44444444",
    "03333333",
    "0KKK3333",
    "00K1KKKK",
]
LIP_R = [
    "ffffff00",
    "ffggfff0",
    "5555ggfg",
    "666666gg",
    "55555555",
    "55555444",
    "44444444",
    "44333330",
    "33KKKKK0",
    "K1111K00",
]
FACE_L = [                          # hard beds: 10-5 with a seam at 13, a soft one cut back at 6-9
    "33333332",
    "33333322",
    "33333221",
    "2333222.",
    "22222211",
    "2222211.",
    "0K1111..",
    "0K22221.",
    "0K22111.",
    "K111....",
    "44444333",
    "33333322",
    "3333322.",
    "2222221.",
    "33333332",
    "33333332",
]
FACE_R = [                          # hard beds: 11-6 with seams at 14 and 2, a soft one at 7-10
    "23333333",
    "22333333",
    ".1222222",
    ".1233333",
    ".2233333",
    ".1223332",
    "..122222",
    "...111K0",
    ".12222K0",
    "..1112K0",
    "...1111K",
    ".2344444",
    "22333333",
    ".1233333",
    "..122222",
    "23333333",
]
UNDER = [                          # rows 10..15
    "................",
    ".....11111111...",
    "1111122222222111",
    "2222233333322222",
    "3333222222223333",
    "0KKKKKKK00KKKKK0",
]
CORNER_BL = ["0K22", "0K23", "00K3", "000K"]
CORNER_BR = ["22K0", "32K0", "3K00", "K000"]
INNER_TL = ["fg433332", "g5433322", "554332..", "66432...", "5542....", "5432....", "443.....", "332.....", "K1......"]
INNER_TR = ["23333455", "2233345g", "..233455", "...23466", "....2455", "....2345", ".....344", ".....233", "......1K"]
INNER_BL = ["1....", "221..", "2221.", "33221", "33332"]
INNER_BR = ["....1", "..122", ".1222", "12233", "22333"]

# Inside the rock: lenses of slightly other sand, one tone apart. The common variants (0, 3, 4) are bare.
DEEP = {"a": hx("2b2334"), "b": hx("352c3f"), "c": hx("3b3144"), "d": hx("443949"), "e": hx("483c4b"),
        "t": hx("2e3341"),
        "u": hx("31424f")}
FILLS = {
    0: (0, 0, []),
    3: (2, 10, ["...bbbbb....",
                "bbbbbbbbbbb.",
                "..bbbbb....."]),
    4: (1, 2, ["....aaaaaa....",
               ".aaaaaaaaaaaa.",
               "aaaaaaaaaaaaaa",
               "..aaaaaaaaa..."]),
    1: (2, 4, ["aaaaaaa.....",         # two steps of a buried stair
               "acdddda.....",
               "accccca.....",
               "acccccaaaaaa",
               "aaaaaacdddda",
               ".....accccca",
               ".....abbbbba",
               ".....aaaaaaa"]),
    2: (3, 4, ["........ee",           # a hollow bone, cut into a pipe
               "......ddea",
               "....adda..",
               "..eada....",
               ".eda......",
               ".ea......."]),
    5: (1, 5, ["bbb...........",       # a bed that dips
               ".bbbbbb.......",
               "...aabbbbb....",
               "......aabbbbb.",
               ".........aabbb",
               "............aa"]),
    6: (3, 2, ["..bbbbbb..",           # a hard lens with its shadow
               "bbccccccbb",
               "bccccccccb",
               ".aabbbbbaa",
               "...aaaaa.."]),
    7: (2, 7, ["....bbb.....",         # rolled pebbles
               "...bcccb....",
               "...bccca.bb.",
               "....aaa.bcca",
               ".bb......aa.",
               ".aa........."]),
    8: (3, 3, ["......tt..",           # wind magic caught in the stone
               "....ttut..",
               "..ttuutt..",
               ".tuutt....",
               "tttt......"]),
}


def fill(variant=0):
    px = np.zeros((T, T, 4), np.uint8)
    px[...] = FILL
    x, y, art = FILLS[variant]
    lay(px, art, x, y, DEEP)
    return px


def terrain(solid, variant=0):
    n, e, s, w = (d in solid for d in "NESW")
    px = fill(variant if n and e and s and w else 0)
    if not w:
        lay(px, FACE_L, 0, 0, KEY)
    if not e:
        lay(px, FACE_R, 8, 0, KEY)
    if not s:
        lay(px, [(("...." if not w else r[:4]) + r[4:12] + ("...." if not e else r[12:])) for r in UNDER], 0, 10, KEY)
        if not w:
            lay(px, CORNER_BL, 0, 12, KEY)
        if not e:
            lay(px, CORNER_BR, 12, 12, KEY)
    if not n:
        lay(px, [(LIP_L[j] if not w and j < len(LIP_L) else "." * 8 if not w else r[:8])
                 + (LIP_R[j] if not e and j < len(LIP_R) else "." * 8 if not e else r[8:]) for j, r in enumerate(LIP)],
            0, 0, KEY)
    if n and w and "NW" not in solid:
        lay(px, INNER_TL, 0, 0, KEY)
    if n and e and "NE" not in solid:
        lay(px, INNER_TR, 8, 0, KEY)
    if s and w and "SW" not in solid:
        lay(px, INNER_BL, 0, 11, KEY)
    if s and e and "SE" not in solid:
        lay(px, INNER_BR, 11, 11, KEY)
    return px


# --- bridges ---------------------------------------------------------------------------------
PK = {"K": INK, "1": hx("35263a"), "2": hx("5b4348"), "3": hx("84675a"), "4": hx("ab8862"), "5": hx("c9a87a"),
      "6": hx("dcc08e"),
      "r": ROPE[2], "q": ROPE[1], "R": ROPE[3]}
PLANKS = [                          # four boards seen from the end, on one rope
    "66655K66555K6655",
    "55555K55555K5555",
    "44443K44443K4443",
    "33332K33332K3332",
    "KKKKKKKKKKKKKKKK",
    "RrrRrrRRrrRrrRrr",
    "KKKKKKKKKKKKKKKK",
]


def platform(kind):
    s = Spr(T)
    s.stamp(PLANKS, 0, 0, PK)
    if kind == "m":                 # a lashing round the rope
        s.stamp(["KRrK", "KRrK", "KrqK", ".KK."], 5, 4, PK)
    if kind in ("l", "single"):     # the rope is knotted round the end board and hangs free
        s.rgba[0:7, 0] = 0
        s.stamp(["K", "K", "K", "K"], 0, 0, PK)
        s.stamp([".KRRK.", "KRrRrK", "KrRrqK", ".KrqK.", ".KRqK.", ".KrqK.", ".KRrqK", "..KqK.", "...K.."], 1, 4, PK)
    if kind in ("r", "single"):
        s.rgba[0:7, 15] = 0
        s.stamp(["K", "K", "K", "K"], 15, 0, PK)
        s.stamp([".KRRK.", "KRrRrK", "KrRrqK", ".KrqK.", ".KRqK.", "..KrqK", "...KK."], 9, 4, PK)
    return s.rgba


# --- decorations: everything leans with the wind ---------------------------------------------
GRASS = [hx("24404a"), hx("3f6460"), hx("5f8674"), hx("86a886"), hx("b0c79c")]


def grass(k):
    s = Spr(T)
    back, mid, top = [GRASS[0], GRASS[0], GRASS[1]], [GRASS[0], GRASS[1], GRASS[2]], [GRASS[1], GRASS[2], GRASS[3]]
    if k == 1:
        for a in ((2, 6, 4), (6, 8, 5), (11, 4, 4)):
            blade(s, *a, back)
        for a in ((4, 8, 4.5), (9, 6, 5)):
            blade(s, *a, mid)
        for a in ((3, 4, 3.5), (6.5, 10, 4), (8, 4, 4)):
            blade(s, *a, top)
    elif k == 2:
        for a in ((1, 4, 3.5), (8, 6, 5)):
            blade(s, *a, back)
        for a in ((3, 5, 5), (10, 4, 4.5)):
            blade(s, *a, mid)
        for a in ((5, 7, 5), (8, 4, 4)):
            blade(s, *a, top)
    else:                           # two seed heads
        for a in ((3, 5, 4), (9, 4, 4)):
            blade(s, *a, mid)
        s.put(s.line((5, 15), (6, 10), (8, 6), (10, 4)), GRASS[2])
        s.put(s.line((8, 15), (9, 11), (11, 9)), GRASS[1])
        blade(s, 6, 4, 3.5, top)
        key = {"1": SAND[2], "2": SAND[3], "3": SAND[4]}
        s.stamp(["..33.", ".2332", "2221.", "11..."], 9, 2, key)
        s.stamp([".22.", "2221", "11.."], 11, 7, key)
    return s.rgba


ROCK = {"K": INK, "1": SAND[1], "2": hx("574650"), "3": hx("7b6862"), "4": hx("a08a76"), "5": hx("c0aa88"),
        "f": KEY["f"],
        "g": KEY["g"], "s": KEY["s"]}


def rocks(k):
    s = Spr(T)
    if k == 1:                      # two stones with a wind keel
        s.stamp(["......KKKK....",
                 "...KKK4454K...",
                 ".KK34444443K..",
                 "K222333333KKK.",
                 "K1112222KK344K",
                 "KK11111K222233",
                 ".KKKKKKK11112K"], 1, 9, {**ROCK})
        s.put(s.px((14, 14)), INK)
    else:                           # a cap rock on a thin neck
        s.stamp([".....KKKKK....",
                 "..KKKffgffKK..",
                 ".K4ggf44gg44K.",
                 "K34444444443K.",
                 "K2333333332K..",
                 ".KK2222KKKK...",
                 "...K122K......",
                 "...K133K......",
                 "..K1223KKK....",
                 "..K12233344K..",
                 ".K1111222233K."], 1, 5, ROCK)
    return s.rgba


CLOTH = {"rose": {"a": ROSE[1], "b": hx("7a2f4c"), "c": hx("9a4458"), "d": hx("b45f64")},
         "saff": {"a": hx("5c3430"), "b": hx("7e5234"), "c": hx("9e7242"), "d": hx("b88f56")},
         "linen": {"a": hx("4c3e4c"), "b": hx("6e5d60"), "c": hx("958070"), "d": hx("b29c80")}}
CLOTHS = (["ddc....", "cddccb.", "bccdddc", "abbbccb", ".aa.bb."],
          ["dc.....", "cddcc..", "bbcdddc", ".aabbcb", "....ab."],
          ["ddc..", "bcddc", "abbcb", ".aa.b"])


def vine(part):
    """A cord with prayer cloths, 16-periodic from top to middle to end."""
    s = Spr(T)
    cord = {"1": ROPE[1], "2": hx("6a5050"), "3": hx("8c705c")}
    n = 11 if part == "end" else 16
    for y in range(n):
        x = 5 + (3 <= y <= 11)
        s.put(s.px((x, y)), cord["3"] if y % 4 < 2 else cord["2"])
        s.put(s.px((x - 1, y)), cord["1"])
    spots = {"top": [(7, 0, "rose")], "mid": [(1, 2, "linen"), (9, 1, "saff")], "end": [(3, 0, "rose")]}[part]
    for y, i, col in spots:
        s.stamp(CLOTHS[i], 7 if 3 <= y <= 11 else 6, y, CLOTH[col])
    if part == "top":
        s.stamp(["..1233321..", "...12321..."], 0, 0, cord)
    if part == "end":
        s.stamp(["232", "121", "3.2", "2.1"], 4, 11, cord)
    return s.rgba


def roots():
    """Ropes that once carried something: cut, knotted, frayed."""
    s = Spr(T)
    dark, mid, lit = ROPE[1], hx("6a5050"), hx("8c705c")
    for pts, knot in (([(4, 0), (4.4, 5), (3.6, 10)], 6), ([(9, 0), (8.6, 6), (9.8, 13)], 9),
                      ([(13, 0), (13.3, 4)], 2)):
        m = s.limb(pts, 1.0, 0.9)
        s.put(m, mid)
        s.put(m & ~kit.R.shift(m, 1, 0), dark)
        x, y = pts[-1]
        s.stamp(["23.", "123", ".12"], pts[1][0] - 1, knot, {"1": dark, "2": mid, "3": lit})
        s.stamp(["1213", "1.23", "1..2"], x - 1.4, y, {"1": dark, "2": mid, "3": lit})
    s.stamp(["1233321.12321123"], 0, 0, {"1": dark, "2": mid, "3": lit})
    return s.rgba


def lantern():
    """A chime lantern: bone cap, wind light behind glass, three tubes."""
    s = Spr(T)
    s.stamp([
        "......KrK.......",
        "......KqK.......",
        ".....KKrKK......",
        "...KK45554KK....",
        "..K3444445 4K....".replace(" ", ""),
        "..KKKKKKKKKKK...",
        "...K4tuut3K.....".replace("tuut", "tuuut"),
        "...K4uwwwu3K....",
        "...K4uwwwu3K....",
        "...K4uwwwu3K....",
        "...K3tuuut2K....",
        "..KKKKKKKKKKK...",
        "..K5K.K5K.K5K...",
        "..K4K.K4K.K4K...",
        "..KKK.K4K.K3K...",
        "......KKK.KKK..."], 0, 0,
            {"K": INK, "q": ROPE[1], "r": ROPE[3], "2": SAND[2], "3": SAND[3], "4": SAND[4], "5": SAND[5], "t": TEAL[3],
             "u": TEAL[4], "w": TEAL[5]})
    return s.rgba


def mushrooms():
    """Rose lichen: cups that hold a little light."""
    s = Spr(T)
    s.stamp([
        "......KKKKK.....",
        "....KKdeeedKK...",
        "...KcdewwwedcK..",
        "...KbcdeeedcbK..",
        "....KbbcccbbK...",
        ".KKK.KKbbbKK....",
        "KdedKK.KabK.KKK.",
        "ewwecK.KabKKdedK",
        "KdedbK.KabKcewwe",
        ".KbbKKKKaabKcddK",
        "..KabbbaabbaKbK.",
        "...KKKKKKKKKKK.."], 0, 4,
            {"K": INK, "a": ROSE[1], "b": ROSE[2], "c": ROSE[3], "d": ROSE[4], "e": hx("f8bca6"), "w": hx("ffe9d2")})
    return s.rgba


def crystal():
    """Wind glass: shards that grew in the draught, all bent the same way."""
    s = Spr(T)
    s.stamp([
        "............KK..",
        "..........KK5K..",
        ".........K455K..",
        "........K4554K..",
        ".....KKKK4553K..",
        "...KK5KK3454K.KK",
        "..K45K.K3452KK5K",
        "..K45KK3452KK45K",
        ".K345KK3442K454K",
        ".K34K.K342KK34K.",
        ".K34KKK342K344K.",
        "..K33KK332K23K..",
        ".KKK23KK32KK2KK.",
        "KrqqKKKK2KKKrrqK",
        "KpqqqpKKKKppqqpK"], 0, 1,
            {"K": INK, "1": TEAL[1], "2": TEAL[2], "3": TEAL[3], "4": hx("8fdccb"), "5": TEAL[5], "p": SAND[1],
             "q": SAND[2],
             "r": SAND[3]})
    return s.rgba


def skull():
    """A great bird, long dead."""
    s = Spr(T)
    s.stamp([
        "....KKKKK.......",
        "..KK45555KK.....",
        ".K4455555544K...",
        ".K344KKK45554K..",
        "K3334KKK4445554K",
        "K23333K33444455K",
        ".K2233332KKK344K",
        "..KK2222K...K34K",
        "gg.KKKKK..g..K4K",
        "sgg.......sgg.K."], 0, 6,
            {"K": INK, "2": hx("6d5a62"), "3": hx("9a8478"), "4": hx("c2ae92"), "5": hx("dfd0ae"), "g": GRASS[2],
             "s": GRASS[1]})
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                      # a flake off the wall, broken in two
        s.stamp(["..KKKKKKK......",
                 ".K44545444K.KK.",
                 "K333334433KK4K.",
                 "KK222222KKK333K",
                 "..KKKKKKKK1222K"], 0, 11, ROCK)
    else:                           # a coil of rope and a board of the bridge
        s.stamp(["....KKKKK.......",
                 "..KK34R34KK.....",
                 ".K3RKKKKK3RK....",
                 ".KR34R34R43KKKK.",
                 ".K2RrRrRrR2K443K",
                 "..KKrrrrrKK3322K",
                 "....KKKKKKKKKKKK"], 0, 9, {**ROCK, "R": ROPE[2], "r": ROPE[1], "3": hx("9a7a62"), "4": hx("b89874")})
    return s.rgba


def foreground(k):
    """Dark blades in front of the characters."""
    s = Spr(T)
    dark, mid = [hx("14262f"), hx("1c343c"), hx("243f44")], [hx("1c343c"), hx("28474a"), hx("335650")]
    for a, tones in ((((1, 6, 4), dark), ((8, 6, 5.5), dark), ((4, 9, 5), dark), ((3, 5, 4.5), mid),
                      ((6.5, 7, 4), mid)) if k == 1 else (((4, 5, 5), dark), ((9, 7, 4), dark), ((6, 7, 5.5), mid),
                                                          ((10, 4, 4.5), mid))):
        blade(s, *a, tones, 1.5)
    return s.rgba


# --- interior detail -------------------------------------------------------------------------
def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*hx("151120")[:3], (0, 52, 100, 150)[level])
    return out


def backwall(level):
    """The far side of a hollow: cold, scoured in long shallow grooves. Level 2 fades into the haze."""
    s = Spr(T)
    s.stamp(["bbbbbbbbbbbbbbbb",
             "bbbbbllllllbbbbb",
             "lllllllllllllbbb",
             "bbbllbbbbbllllll",
             "bbbbbbbbbbbbbbbb",
             "bbbbbbbbbbbbbbbb",
             "dddbbbbbbbbbdddd",
             "sssddddddddddsss",
             "bbssssssssssssbb",
             "bbbbbbssssbbbbbb",
             "lbbbbbbbbbbbblll",
             "llllbbbbbbllllll",
             "bblllllllllbbbbb",
             "bbbbbbbbbbbbbbbb",
             "bbbbbbbddddddbbb",
             "bbbbbddddddddddb"], 0, 0, {"b": hx("1b2431"), "l": hx("202b39"), "d": hx("18202c"), "s": hx("141a26")})
    if level == 2:
        s.rgba[..., 3] = 100
    return s.rgba


OLD = [hx("241c2d"), hx("40354a"), hx("574a56"), hx("736364"), hx("8e7c74")]


def inlay(which):
    s = Spr(32 if which in "ab" else 16)
    rim, dim, mid, lit, top = OLD
    if which == "a":                # the ribs of a great flyer under its spine
        ribs = [s.limb(kit.spline(p, closed=False), 1.3, 0.6) for p in (
            [(6, 12), (3, 18), (5, 24)], [(11, 9), (7, 18), (10, 27)], [(16, 7), (13, 17), (16, 28)],
            [(21, 6), (20, 15), (22, 24)], [(26, 6), (26, 12), (27, 18)])]
        spine = s.limb(kit.spline([(2, 15), (8, 10), (17, 6), (29, 5)], closed=False), 1.4, 2.0)
        for m, tones in [(r, (mid, dim)) for r in ribs] + [(spine, (lit, mid))]:
            s.put(kit.R.dilate(m) & ~m & ~s.alpha, rim)
            s.put(m, tones[0])
            s.put(m & ~kit.R.shift(m, -1, 0) if tones[1] == dim else m & ~kit.R.shift(m, 0, -1), tones[1])
        for x in (7, 12, 17, 22):
            s.put(s.rect(x, 0, x, 11) & spine, dim)
    elif which == "b":              # a bell in its niche under a wind-worn arch
        arch = s.blob([(3, 28), (4, 15), (9, 6), (17, 3), (25, 7), (28, 16), (29, 28)])
        hole = s.blob([(9, 28), (9, 17), (12, 11), (17, 9), (22, 12), (23, 18), (23, 28)])
        rock = arch & ~hole & s.rect(0, 0, 31, 27)
        s.put(hole & s.rect(0, 0, 31, 27), hx("1a1524"))
        s.put(rock, dim)
        for y0, y1 in ((6, 9), (14, 17), (22, 24)):
            s.put(rock & s.rect(0, y0, 31, y1), mid)
        s.put(rock & ~kit.R.shift(rock, 0, 1) & s.rect(0, 0, 31, 12), lit)
        s.put(kit.R.dilate(arch) & ~arch & s.rect(0, 0, 31, 28), rim)
        s.stamp(["..rr..", "..rr..", "..33..", ".3344.", ".2334.", ".2334.", "223344", "222333", "..kk..", "..kk.."],
                13, 10, {"r": dim, "2": mid, "3": lit, "4": top, "k": hx("36616a")})
    elif which == "c":              # three chime tubes on their bar
        s.stamp([".1111111111.",
                 "123333333321",
                 "111111111111",
                 ".14114114 1.".replace(" ", "1"),
                 ".1311311311.",
                 ".1311311311.",
                 ".1311211311.",
                 ".1211211211.",
                 ".1211111211.",
                 ".111...1211.",
                 "........111."], 2, 2, dict(zip("1234", (rim, mid, lit, top))))
    else:                           # the print of a feather
        s.stamp([".........11.",
                 ".......11331",
                 ".....1133321",
                 "...11332341.",
                 "..13323421..",
                 ".133234321..",
                 ".1323423 1...".replace(" ", ""),
                 "13234221....",
                 "1234111.....",
                 "1241........",
                 "141.........",
                 "11.........."], 2, 2, dict(zip("1234", (rim, dim, mid, lit))))
    return s.rgba


# --- the sheet -------------------------------------------------------------------------------
def cell(t):
    return settle(draw(t))


def draw(t):
    name = t["name"]
    if t["kind"] == "terrain":
        return terrain(set(t["solid_neighbours"]), int(name[5:]) if name.startswith("c_alt") else 0)
    if t["kind"] == "one_way_platform":
        return platform(name.split("_")[1])
    head, _, tail = name.partition("_")
    if head == "inlay":
        x, y = t["part"]
        return inlay(tail[0])[y * T:y * T + T, x * T:x * T + T]
    many = {"shade": shade, "backwall": backwall, "fg": foreground, "grass": grass, "rocks": rocks, "debris": debris}
    if head in many:
        return many[head](int(tail))
    if head == "vine":
        return vine(tail)
    return {"lantern": lantern, "mushrooms": mushrooms, "crystal": crystal, "roots": roots, "skull": skull}[head]()


TILES = {"gale": cell}
