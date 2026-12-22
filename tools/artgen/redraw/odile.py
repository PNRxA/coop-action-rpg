"""Odile Fairweather, Keeper of the Stash: npcs/odile.png and her portrait.

A tall, dry, exact woman drawn as one long narrow bell: a violet gown buttoned to the jaw, and on top of
it an enormous double knot of lilac-grey hair, locked with a brass key as a hairpin. Round brass
spectacles, a ring of keys at the belt, and the red ledger nobody else may read.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.FAIR
HAIR = kit.ramp("33264e", "5f5078", "8d7e9e", "b8adbe", "ddd3d2", "f6eedc")
GOWN = kit.ramp("22143c", "3d2360", "5d3a86", "8459a8", "b387c6")
BRASS = kit.ramp("3a1c2c", "74402c", "a8682c", "d29a44", "eccb7c")
BOOK = kit.ramp("3a1230", "7a2436", "b23c3e", "d9654e")
PAGE = kit.ramp("8a6a5c", "cdb596", "f1e8c8")
SHOE = kit.ramp("1b1424", "2e2233", "4a3640", "6a5048")
WOOD = kit.ramp("4a2a30", "b07648")


# --- portrait --------------------------------------------------------------------------------
def _knot(d):
    """The double knot, leaning back, and the key pushed through it: the bit behind, the bow in front."""
    s = d.s
    key = {"k": INK, "a": BRASS[4], "b": BRASS[3], "c": BRASS[2]}
    low = d.h((2, 16), (4, 10), (10, 8), (18, 9), (21, 14), (18, 22), (11, 25), (4.6, 22))
    d.shape(low, HAIR[2], [(d.h((0, 16), (3, 11), (6, 14), (8, 20), (15, 23), (13, 28), (3, 26)), HAIR[1]),
                           (d.h((8, 9), (14, 8), (19, 11), (19, 15), (14, 12)), HAIR[3])])
    s.put(low & s.line(*[d.at(*p) for p in ((5, 15), (9, 13.4), (13, 15.4), (15, 19))]), HAIR[0])
    d.stamp(["kkkkkkkkk", "kaaaaaaaa", "kbbkbbkbb", "kbbkbbkkk", "kkkkkkk.."], 4 if d.talk else 3, 3, key)
    d.stamp(["......kkkkk.", ".kk..kbaaabk", "kbbkkbakkkbk", "aaaaabk...kb", "bbbbbck...kb", "kcckkbckkkck", ".kk..kcbbbck",
             "......kkkkk."],
            27, 2, key)
    top = d.h((10, 7), (11.6, 2.4), (18, 0), (26, 0.6), (29.4, 5), (28, 10), (22, 13), (14, 12))
    d.shape(top, HAIR[3], [(d.h((8, 6), (11, 1), (15, 3), (15, 8), (21, 11), (20, 15), (9, 13)), HAIR[2]),
                           (d.h((19, 1), (26, 1), (30, 5), (27, 8), (24, 5)), HAIR[4])])
    s.put(top & s.line(*[d.at(*p) for p in ((13, 7), (17, 5), (21, 6), (23, 10))]), HAIR[1])


def _ledger(d):
    s = d.s
    d.shape(s.poly([(28, 41), (43, 36.4), (48, 37), (48, 50), (30, 50)]), BOOK[2],
            [(s.poly([(28, 41), (32, 40), (34, 50), (28, 50)]), BOOK[1]), (s.poly([(36, 43), (48, 39.4), (48, 41),
                                                                                   (36, 44.6)]), BOOK[3])])
    d.shape(s.poly([(29, 40), (43, 35), (47, 35), (47, 37), (43, 37.4), (30, 42)]), PAGE[2],
            [(s.poly([(29, 42), (43, 37), (47, 36.4), (47, 39), (30, 44)]), PAGE[1])])
    # her fingers over the cover
    s.stamp([".kkkkk..", "klllsskk", "kmsssssk", ".kkkkmsk", "klllsssk", "kmssssmk", ".kkkkkk."], 25, 40,
            {"k": INK, "l": SKIN[4], "s": SKIN[3], "m": SKIN[2]})


def portrait(talk):
    d = P.Bust(talk, kit.hx("3f3050"))
    s = d.s
    _knot(d)
    P.neck(d, SKIN)
    gown = d.b((3, 52), (4, 44), (9, 39.6), (16, 38), (28, 38.6), (36, 41), (40, 46), (41, 52))
    d.shape(gown, GOWN[2], [(d.b((1, 54), (2, 41), (9, 38), (12, 42), (11, 54)), GOWN[1]),
                            (d.b((28, 38), (36, 40), (42, 47), (42, 54), (34, 54), (33, 44)), GOWN[3])])
    collar = d.b((12.6, 41), (12.6, 32), (16, 31), (22, 35.4), (29, 35), (30, 40.6), (24, 43.6), (17, 43.6))
    d.shape(collar, GOWN[2], [(d.b((11, 44), (11, 30), (15, 30), (17, 36), (17, 46), (12, 46)), GOWN[1]),
                              (d.b((25, 36), (31, 34), (32, 41), (26, 44)), GOWN[3])], GOWN[0])
    face = P.face(d, SKIN, "slim", blush=kit.hx("eca28c"))
    P.hairline(d, face, [
        (d.poly((9, 4), (9, 24), (14.4, 28), (16, 22), (17.4, 17.6), (22, 15.6), (28, 14.6), (36, 15.6), (36, 4)), HAIR[2]),
        (d.poly((9, 14), (9, 26), (14.4, 28), (15.4, 22), (14, 15)), HAIR[1]),
        (d.poly((18, 14), (22, 10), (30, 9), (36, 12), (36, 15), (28, 12)), HAIR[3])])
    cap = d.h((12, 21), (12, 13), (17, 8.4), (25, 7), (32, 9), (35, 14), (28, 13), (21, 14.6), (17, 18), (15, 26))
    d.shape(cap, HAIR[2], [(d.h((10, 24), (11, 12), (15, 11), (15, 17), (15, 27)), HAIR[1]),
                           (d.h((20, 10), (26, 8), (32, 9), (36, 15), (29, 12)), HAIR[3]),
                           (d.h((25, 9), (30, 8.6), (33, 11), (28, 10.6)), HAIR[4])], None)
    P.ear(d, SKIN)
    P.nose(d, SKIN, "long")
    P.eyes(d, SKIN, (kit.hx("7a6a9c"), kit.hx("4a3a6a")), "soft", y=20.2)
    P.mouth(d, SKIN, "flat", "small", 24 if talk else 25, 31 if talk else 30, lip=kit.hx("b85a5c"))
    s.put(face & d.poly((21, 29), (22.6, 28.6), (23.6, 31), (22.6, 31.4)), SKIN[2])
    P.brows(d, (HAIR[0], HAIR[1]), [(19, 18.8), (21.4, 17), (25.6, 16.6), (27.6, 18), (25, 18.2), (21.4, 18.6)],
            [(31, 18), (33.2, 16.6), (35, 17.8), (33.2, 18.4)], lift=0.8)
    # spectacles: a brass ring round each eye, lit on top
    rim = {"a": BRASS[2], "b": BRASS[1]}
    d.stamp(["...aaaa..", ".aa....a.", ".a......a", "b.......a", "b.......b", ".b.....b.", "..bbbbb.."], 18, 19, rim)
    d.stamp([".aaa", "a..a", "a..a", "a..b", "b..b", "b..b", ".bb."], 31.4, 19, rim)
    d.stamp(["aaa"], 27.4, 21, rim)
    d.stamp(["bb"], 16.4, 21.6, rim)
    _ledger(d)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = [".....bcccccc....",
            "....bbccccddd...",
            "...bbbcccccddcBB",
            ".BBabbcccccccB.B",
            ".B.abbbcccccc.BB",
            ".bbbaabbbbbb....",
            "bbcccbaaaaa.....",
            "bccccccbccccc...",
            "bbccccbbccccddc.",
            "abbcccabbcccccc.",
            "aabbbaabbbb.....",
            ".aaaaabbbaa.....",
            ".....aabb.......",
            ".....aab........",
            ".....aa........."]


def _gown(s, dx, dy, lag):
    body = s.poly([(20 + dx, 28 + dy), (27 + dx, 28 + dy), (30 + dx, 31 + dy), (28.6 + dx, 35 + dy), (30, 39), (33 + lag, 44),
                   (15 + lag, 44),
                   (18, 39), (19.4 + dx, 35 + dy), (18 + dx, 31 + dy)])
    P.shape(s, body, GOWN[2], [
        (s.poly([(14 + dx, 28 + dy), (21 + dx, 28 + dy), (21 + dx, 35 + dy), (19.4 + lag, 45), (12, 45)]), GOWN[1]),
        (s.poly([(27 + dx, 28 + dy), (34, 28), (36, 45), (30 + lag, 45), (26.4 + dx, 35 + dy)]), GOWN[3]),
        (s.poly([(24, 37), (25, 37), (26 + lag, 45), (24 + lag, 45)]), GOWN[1]),
        (s.rect(10, 35 + dy, 40, 35 + dy), GOWN[0])])


def _hair(s, art, x, y):
    """Hair on the head: ink only on the outside, so no line cuts it off from the face."""
    p = Spr(48)
    p.stamp(art, x, y, {"a": HAIR[1], "b": HAIR[2], "c": HAIR[3], "d": HAIR[4], "B": BRASS[3]})
    s.put(R.dilate(p.alpha) & ~s.alpha, INK)
    s.over(p)


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    for x, c in ((21, 1), (28, 2)):                 # only the shoe tips show
        P.fill(s, s.rect(x, 44, x + 5, 45), SHOE[c])
    _gown(s, dx, dy, b["lag"])
    # keys on a ring at the belt
    k = b["sway"]
    s.stamp(["kkkk.", "kabk.", "kbak.", "kakbk", "kakak", ".k.k."], 17 + k, 37 + dy,
            {"k": GOWN[0], "a": BRASS[3], "b": BRASS[2]})
    x, y = 19 + hx, 17 + hy
    P.layer(s, lambda p: p.stamp([".bbccdd.", "bbbccddd", "bbbcccdd"], x + 1, y + 9,
                                 {"b": GOWN[1], "c": GOWN[2], "d": GOWN[3]}))
    P.head(s, x, y, SKIN, b["mouth"], b["blink"], lip=kit.hx("b85a5c"))
    s.put(s.rect(x + 4, y + 4, x + 6, y + 4) | s.px((x + 8, y + 4)), BRASS[2])
    _hair(s, HAIR_ART, x - 5, y - 10)
    # ledger against her chest; talking the far hand lifts a pencil or a finger
    if talk:
        far, pose, elbow = (((36, 30), "point", (32, 34)), ((36, 25), "up", (33, 33)), ((36, 26), "up", (33, 33)),
                            ((35, 31), "point", (32, 34)))[f]
        P.sleeve(s, [(28 + dx, 30 + dy), elbow, far], GOWN, far=True, r0=2.2, r1=1.6)
        P.hand(s, *far, pose, SKIN)
    bx, by = 24 + dx, 29 + dy
    s.stamp([".kkkkkkkk", "kppppppqk", "krRRRRRqk", "krRrrrRqk", "krRrrrRqk", "krRRRRRqk", "krrrrrrqk", ".kkkkkkkk"], bx, by,
            {"k": INK, "p": PAGE[2], "q": PAGE[1], "r": BOOK[1], "R": BOOK[2]})
    P.sleeve(s, [(20 + dx, 30.4 + dy), (19.6 + dx, 35 + dy), (24 + dx, 35 + dy)], GOWN, r0=2.2, r1=1.6)
    P.hand(s, 26 + dx, 35 + dy, "fist", SKIN)
    return s


FILES = {"npcs/odile.png": lambda: P.sheet(frame)}
