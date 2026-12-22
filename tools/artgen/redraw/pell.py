"""Pell, the Wandering Moth: props/merchant.png (idle only) and their portrait.

A moth-person with a shop on their back: round pale lilac face with two huge dark eyes, a thick
ruff of fuzz, feathery antennae that twitch one after the other, a blue hood and robe with a pale
sash of pouches. Their own wings hang folded behind like a patterned cloak (cream and rose eye
spots) between the robe and the brown trunk-pack. The lantern on the crooked staff is the light.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, Spr
from redraw import people_kit as P

R = kit.R
FUZZ = kit.ramp("3a2a5c", "6c5890", "a08cba", "cfc0da", "eee4ea", "fffaf0")
ROBE = kit.ramp("1a1a4a", "26347a", "3558a8", "4c80c8", "82b0dc")
WING = kit.ramp("16163c", "20285e", "2e4486", "4468a6", "74a0c4")
CREAM = kit.ramp("8a5a78", "d08c94", "f0dcc0")
TRUNK = kit.ramp("26162c", "4a2a34", "74443a", "9c643e", "c08c58")
ROLL = kit.ramp("241440", "442a66", "684690", "9070b4")
SASH = kit.ramp("5c5a88", "94a0c0", "ccd8dc")
IRON = kit.ramp("201d38", "4a5068", "7c8896", "b4c0c0")
WOOD = kit.ramp("2a1830", "583432", "8c563a", "bc8448")
EYE = (INK, kit.hx("2c1c4c"), kit.hx("54408c"))            # compound eye: dark, facets, rim light


# --- portrait --------------------------------------------------------------------------------
def _antenna(d, stem, teeth, far=False):
    """A comb-feather: a curved stem with two-pixel teeth on its lower side, [(root, tip), ...]."""
    s = d.s
    m = s.limb(d.pts(kit.spline(stem, closed=False)), 1.0, 0.8)
    comb = R.empty(48, 48)
    for a, b in teeth:
        a, b = d.pts([a, b])
        comb |= s.line(a, b) | s.line((a[0] + 1, a[1]), (b[0] + 1, b[1]))
    s.put(R.dilate(m | comb) & ~(m | comb), INK)
    s.put(comb, FUZZ[1] if far else FUZZ[2])
    s.put(m, FUZZ[2] if far else FUZZ[4])


def portrait(talk):
    d = P.Bust(talk, kit.hx("28365a"))
    s = d.s
    up = 1.6 if talk else 0
    # trunk behind the back shoulder, bedroll on it
    d.shape(s.rect(0, 21, 9, 47), TRUNK[2], [(s.rect(0, 21, 4, 47), TRUNK[1]), (s.rect(0, 21, 9, 23), TRUNK[3]),
            (s.rect(0, 33, 9, 34), TRUNK[0])])
    d.shape(s.blob([(-3, 20), (-3, 12), (4, 10.6), (9, 12), (10.6, 16), (8, 20)]), ROLL[2],
            [(s.rect(0, 17, 12, 22), ROLL[1]), (s.rect(0, 10, 12, 12), ROLL[3]),
                                                                                            (s.rect(5, 10, 6, 21), ROLL[0])])
    # wing cloak with its eye spot on the near shoulder, robe in front
    robe = d.b((8, 52), (12, 40), (20, 37), (32, 38), (41, 43), (46, 52))
    d.shape(robe, ROBE[2], [(d.b((32, 37), (44, 42), (48, 52), (34, 52)), ROBE[3])])
    wing = d.b((-2, 52), (0, 42), (5, 36), (12, 35), (17, 40), (20, 52))
    d.shape(wing, WING[2], [(d.b((-3, 52), (-2, 42), (4, 35), (6, 38), (3, 44), (3, 52)), WING[1]),
            (d.b((8, 35), (13, 34), (18, 40), (20, 52), (16, 52), (14, 41)), WING[3])])
    s.put(wing & (s.ell(9, 43.4, 4.6, 4.2)), CREAM[2])
    s.put(wing & (s.ell(9, 43.4, 3, 2.8)), CREAM[1])
    s.put(wing & (s.ell(9.4, 43.4, 1.6, 1.6)), WING[0])
    # hood: wraps the head, open to the front
    hood = d.h((16, 40), (9, 34), (7.6, 24), (9.4, 14), (15, 7.6), (23, 5.4), (31, 7.4), (36, 12), (37.6, 18), (34, 36),
            (28, 41))
    d.shape(hood, ROBE[2], [(d.h((17, 42), (7, 35), (5, 24), (8, 12), (13, 8), (12, 20), (13, 30), (18, 38)), ROBE[1]),
                            (d.h((19, 8), (25, 4), (33, 7), (38, 14), (33, 12), (26, 9.4)), ROBE[4]),
                            (d.h((14, 12), (20, 7), (33, 9), (38, 18), (30, 14), (22, 13), (16, 18)), ROBE[3])])
    s.put(hood & d.h((17, 14), (24, 11), (32, 12), (37, 18), (36, 38), (20, 38), (14, 30), (13.6, 21)), ROBE[0])
    # face: a round of fuzz, edge in chunky steps
    face = d.poly((16.4, 18), (19, 17), (19.6, 14.4), (23, 14.6), (25, 12.4), (28, 13.6), (31, 12.8), (32.6, 15), (35, 16),
            (35.6, 19), (37, 22), (36.4, 25),
                  (37.4, 28), (35.4, 30), (35, 33), (31, 34), (28, 36.4), (24, 35), (20, 35.4), (18.6, 32.4),
                          (15.4, 31), (15.6, 27.6), (13.8, 25), (15.4, 22))
    d.shape(face, FUZZ[3], [(d.poly((12, 12), (24, 12), (20, 18), (17.6, 24), (19, 30), (22, 33), (25, 38), (12, 38)), FUZZ[2]),
                            (d.poly((28.6, 24), (30, 27), (37, 28), (38, 31), (35, 34), (28, 34), (25, 31), (27, 28)),
                                    FUZZ[4])], FUZZ[0])
    # a lick of darker fuzz down the brow, and rose cheeks
    s.put(face & d.poly((26, 11), (31, 11), (31, 15), (30, 19), (28.6, 22), (27.4, 18), (26, 15)), FUZZ[2])
    # two huge compound eyes: facets in shadow, one big glint
    for pts, gx, gy in (([(17.6, 24), (18.6, 20.4), (21.6, 18.8), (25, 20), (26.6, 23.6), (25.4, 27.6), (22, 29),
            (18.8, 27.4)], 22, 21),
                        ([(30.4, 24), (31, 20.4), (33.4, 19), (35.8, 21), (36.4, 24.6), (35.4, 27.8), (33, 28.6), (31, 27)],
                                33, 21)):
        if talk:                                              # eyes widen
            cx, cy = sum(x for x, _ in pts) / 8, sum(y for _, y in pts) / 8
            pts = [(cx + (x - cx) * 1.1, cy + (y - cy) * 1.14) for x, y in pts]
        eye = d.h(*pts)
        s.put(R.dilate(eye) & ~eye & face, FUZZ[1])
        s.put(eye, EYE[0])
        s.put(eye & ~R.shift(eye, -1, -5), EYE[1])
        s.put(eye & ~R.shift(eye, -1, -2), EYE[2])
        d.stamp(["gg", "gg"], gx, gy, {"g": P.GLINT})
    d.stamp([".rrr", "rrrr"], 19, 30, {"r": CREAM[1]})
    d.stamp(["rr", "rr"], 34, 30, {"r": CREAM[1]})
    if talk:
        d.stamp([".kkk.", "koook", "kottk", ".kkk."], 27, 29, {"k": FUZZ[0], "o": P.MOUTH, "t": P.TONGUE})
    else:
        d.stamp(["k..k", ".kk."], 28, 30, {"k": FUZZ[0]})
    # antennae grow from the brow, over the hood, and bend under the top of the frame
    _antenna(d, [(32, 13), (34, 8 - up), (38.6, 5 - up), (45, 5.6 - up)],
             [((37, 6 - up), (38, 11 - up)), ((40, 5 - up), (42, 10.6 - up)), ((43, 5 - up), (45, 9 - up))], True)
    _antenna(d, [(24, 14), (21.6, 8 - up), (16, 4.4 - up), (9, 4 - up), (4, 6.6 - up)],
             [((20, 8 - up), (17, 13 - up)), ((16.6, 6 - up), (13.4, 12 - up)), ((13, 5 - up), (10, 11 - up)),
                     ((9.4, 5 - up), (7, 9.6 - up))])
    # ruff: tufts in three tones round the chin
    ruff = s.poly([(10, 37), (13, 35), (15, 33.6), (18, 36), (22, 36), (25, 37.6), (29, 36), (33, 36.4), (36, 34), (38, 37),
            (41, 38), (39, 41), (40, 44), (36, 43.4),
                   (34, 46), (30, 44), (27, 47), (23, 44.4), (19, 46.4), (17, 43), (12.6, 43.6), (13, 40)])
    d.shape(ruff, FUZZ[3], [(s.poly([(8, 34), (17, 34), (18, 39), (22, 42), (22, 48), (8, 48)]), FUZZ[2]),
                            (s.poly([(27, 37), (31, 36), (37, 33), (42, 38), (38, 40), (33, 41), (28, 40)]), FUZZ[4])])
    for x, y in ((18, 39), (24, 41), (31, 41)):
        s.stamp(["a..", "aa.", ".aa"], x, y, {"a": FUZZ[2 if x > 20 else 1]})
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HOOD = ["....bbccc....",
        "..bbccccdd...",
        ".bbcccccddd..",
        ".bbccaafaaa..",
        "bbccaefffffa.",
        "bbccaeffffffl",
        "bbcaeefffffll",
        "bbcaeefffffll",
        "bbcaeefffffll",
        "bbbaerrfffrr.",
        ".bbbaeeefffl.",
        ".bbbbaeeeff..",
        "...bbb......."]
RUFF = ["..ee.ff.ll..", "eeeffffflll.", ".eeefffffll.", "..ee.ff.ff.."]
FEATHER = {     # the near and far antenna, at rest and flicked
    "near": (["ll.l.l...", ".llll.l..", "...lllll.", "....l.ll.", ".......ll", "........l"],
            ["..l.l.l..", "..llll.l.", ".ll.llll.", ".....lll.", ".......ll", "........l"]),
    "far": (["..m.m.mm", ".m.mmmm.", ".mmmm...", "mm.m....", "m......."],
            [".m.m.m..", ".mmmmmm.", ".mmm.mmm", "mm......", "m......."])}
SPOT = [".ccc.", "crrrc", "crkrc", "crrrc", ".ccc."]


def _pack(s, dy, sway):
    P.shape(s, s.rect(3, 13 + dy, 14, 35 + dy) | s.rect(2, 15 + dy, 14, 33 + dy), TRUNK[2], [
        (s.rect(2, 13 + dy, 5, 35 + dy) | s.rect(2, 34 + dy, 14, 35 + dy), TRUNK[1]), (s.rect(5, 13 + dy, 14, 14 + dy),
                TRUNK[4]),
        (s.rect(6, 15 + dy, 14, 19 + dy), TRUNK[3]), (s.rect(2, 20 + dy, 14, 20 + dy) | s.rect(2, 28 + dy, 14, 28 + dy),
                TRUNK[0])])
    s.put(s.rect(8, 19 + dy, 9, 21 + dy), CREAM[1])
    P.shape(s, s.rect(3, 7 + dy, 15, 11 + dy) | s.rect(2, 8 + dy, 16, 10 + dy), ROLL[2], [
        (s.rect(3, 7 + dy, 15, 7 + dy), ROLL[3]), (s.rect(2, 10 + dy, 16, 11 + dy) | s.rect(2, 7, 3, 12 + dy),
                ROLL[1]), (s.rect(7, 7 + dy, 7, 11 + dy), ROLL[0])])
    P.layer(s, lambda p: p.stamp(["b...b", "bbbbb", "abbcd", "abbcd", ".abb."], 2 + sway, 29 + dy,
            {"a": IRON[1], "b": IRON[2], "c": IRON[2], "d": IRON[3]}))


def _wings(s, dy, lag):
    """Two folded wings hanging to the calves, the near one with an eye spot and a scalloped hem."""
    wing = s.poly([(21, 23 + dy), (16, 25 + dy), (12, 31 + dy), (9 - lag, 40), (11 - lag, 42), (13 - lag, 41), (15 - lag, 43),
            (18, 42), (20, 43), (24, 40), (25, 26 + dy)])
    P.shape(s, wing, WING[2], [(s.poly([(20, 23), (15, 25), (6, 42), (12 - lag, 44), (14, 34), (18, 27)]), WING[1]),
                               (s.poly([(19, 26), (26, 26), (24, 44), (20, 44), (21, 34)]), WING[3])])
    s.put(wing & R.shift(~wing, 0, -1) & s.rect(0, 38, 47, 47), CREAM[1])
    s.stamp(SPOT, 13 - lag, 34 + dy, {"c": CREAM[2], "r": CREAM[1], "k": WING[0]})


def _staff(s, f, sway):
    s.put(s.line((37, 45), (37, 34), (38, 30), (38, 20), (37, 17), (38, 14), (41, 13)), WOOD[2])
    m = s.line((37, 45), (37, 34), (38, 30), (38, 20), (37, 17), (38, 14), (41, 13))
    m |= R.shift(m, 1, 0)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, WOOD[1])
    s.put(m & ~R.shift(m, 1, 0), WOOD[3])
    x = 39 + sway
    s.stamp(["..kkk..", ".kbbbk.", "kaabbbk", "koyyyok", "koywyok", "kywwyyk", "koywwok", "kaabbbk",
            ".kkkkk."] if f % 2 == 0 else
            ["..kkk..", ".kbbbk.", "kaabbbk", "koyyyok", "koywyok", "kyywwyk", "kowwyok", "kaabbbk", ".kkkkk."], x, 13,
            {"k": INK, "a": TRUNK[2], "b": TRUNK[4], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]})


def frame(kind, f):
    b = P.beat("idle", f)
    dy, hy = b["body"][1], b["head"][1]
    s = Spr(48)
    _pack(s, dy, b["sway"])
    P.boots(s, TRUNK, (22, 28), top=40)
    _wings(s, dy, b["lag"])
    _staff(s, f, 0)
    robe = s.blob([(26, 25 + dy), (22, 27 + dy), (20.6, 33), (19, 41), (26, 42), (34, 41), (33.4, 33), (32, 27 + dy)])
    P.shape(s, robe, ROBE[2], [(s.blob([(18, 26), (23, 26), (23.6, 34), (23, 43), (17, 43)]), ROBE[1]),
            (s.blob([(29, 26), (36, 26), (36, 43), (30, 43), (29.6, 34)]), ROBE[3])])
    s.put(robe & s.rect(18, 35 + dy, 36, 36 + dy), SASH[1])
    s.put(robe & s.rect(24, 35 + dy, 36, 35 + dy), SASH[2])
    for x in (22, 27):                                        # pouches on the sash
        P.shape(s, s.rect(x, 37 + dy, x + 3, 39 + dy), TRUNK[2], [(s.rect(x, 37 + dy, x + 3, 37 + dy), TRUNK[4])], TRUNK[0])
    # head: hood, face, eyes, ruff
    x, y = 21, 11 + hy
    key = {"a": ROBE[0], "b": ROBE[1], "c": ROBE[2], "d": ROBE[4], "e": FUZZ[2], "f": FUZZ[3], "l": FUZZ[4], "m": FUZZ[2],
            "r": CREAM[1]}
    near, far = FEATHER["near"][f == 1], FEATHER["far"][f == 2]
    P.layer(s, lambda p: p.stamp(far, x + 8, y - 5, key))
    P.layer(s, lambda p: p.stamp(HOOD, x, y, key))
    P.layer(s, lambda p: p.stamp(near, x - 3, y - 5, key))
    for ex, w in ((x + 5, 3), (x + 10, 2)):
        if f == 3:
            s.put(s.rect(ex, y + 8, ex + w - 1, y + 8), FUZZ[0])
        else:
            s.put(s.rect(ex, y + 5, ex + w - 1, y + 8), INK)
            s.put(s.rect(ex, y + 8, ex + w - 1, y + 8), EYE[2])
            s.put(s.rect(ex + w - 2, y + 5, ex + w - 1, y + 5) if w == 3 else s.rect(ex + 1, y + 5, ex + 1, y + 5), P.GLINT)
    s.put(s.rect(x + 8, y + 10, x + 9, y + 10), FUZZ[1])
    P.layer(s, lambda p: p.stamp(RUFF, x, y + 12 + dy - hy, key))
    # near arm to the staff
    P.sleeve(s, [(24, 29 + dy), (29, 32 + dy), (35, 29)], ROBE, r0=2.2, r1=1.6)
    s.stamp([".kkkk.", "kllffk", "keeefk", "kllffk", ".kkkk."], 35, 26, {"k": INK, "l": FUZZ[4], "f": FUZZ[3], "e": FUZZ[2]})
    return s


PROPS = {"merchant": lambda: {"idle": [frame("idle", f) for f in range(4)]}}
