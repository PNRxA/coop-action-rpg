"""Sister Fen, healer: npcs/fen.png and her portrait.

Not quite human: pale green skin, straight cream hair to the waist and, instead of a hat, a broad
shelf fungus grown over with moss that has lived on her head for longer than the town. A narrow
sage robe to the floor under the wide cap; the root staff carries a small teal crystal.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, TEAL, Spr
from redraw import people_kit as P

R = kit.R
SKIN = kit.ramp("26303f", "3f5a58", "6f9480", "a5cba6", "cfe8c0", "eff8da")
HAIR = kit.ramp("463c5c", "82789a", "b8aeb4", "e2d8c4", "f6eed2")
MOSS = kit.ramp("152c33", "20503c", "3a7a3e", "68a43e", "a4c94e")
SHELF = kit.ramp("2c1a38", "4c2f48", "7c5454", "b48a6c", "dcbc90")     # rim and gills of the fungus
ROBE = kit.ramp("26293f", "46505c", "6d7d78", "98a894", "c4cdb0")
ROOT = kit.ramp("2a1830", "553034", "8a5238", "b98352")
BAG = kit.ramp("2a1830", "5c3338", "8e5640", "bc8252")


def _palm(s, x, y, leaf=None):
    """An open hand, palm up; a leaf may float over it."""
    s.stamp([".k...kk.", "ksk.kslk", "kllllssk", ".kmssmk.", "..kkkk.."], x - 3, y - 2,
        {"k": INK, "s": SKIN[3], "l": SKIN[4], "m": SKIN[2]})
    if leaf:
        s.stamp(["..kkk", ".kbbk", "kabbk", "kaak.", ".kk.."], x + leaf[0], y + leaf[1], {"k": INK, "a": MOSS[3], "b": MOSS[4]})


# --- portrait --------------------------------------------------------------------------------
def _staff(d):
    s = d.s
    s.put(s.ell(41.6, 28, 6.4, 8), kit.hx("2c5a50"))
    root = s.limb([(43, 50), (42, 42), (43, 36)], 1.5)
    d.shape(root, ROOT[2], [(~R.shift(root, -1, 0), ROOT[3])])
    for pts in ([(43, 37), (39, 34), (38, 29)], [(43, 37), (45.4, 33), (45, 28)]):
        arm = s.limb(pts, 1.1, .8)
        d.shape(arm, ROOT[2])
    s.stamp(["..kk..", ".kddk.", "kbcddk", "kbbcdk", "kbbcdk", "kabbck", "kabbck", ".kabk.", "..kk.."], 39, 24,
            {"k": INK, "a": TEAL[2], "b": TEAL[3], "c": TEAL[4], "d": TEAL[5]})


def portrait(talk):
    d = P.Bust(talk, kit.hx("2a4434"), tilt=-2.4)
    s = d.s
    _staff(d)
    # long hair behind the neck, both sides, cut by the frame
    d.shape(d.b((9, 14), (6, 24), (4.6, 36), (3, 52), (17, 52), (17, 16)), HAIR[2],
            [(d.b((8, 12), (3, 26), (0, 53), (7, 53), (9, 36), (11, 20)), HAIR[1])])
    d.shape(d.b((30, 18), (36.6, 22), (37, 32), (37, 42), (30, 44)), HAIR[2])
    P.neck(d, SKIN, -1.6)
    robe = d.b((-1, 53), (2, 45), (9, 40.6), (16, 39), (23, 43), (29, 39.6), (36, 42), (41, 47), (42, 53))
    d.shape(robe, ROBE[2], [(d.b((-2, 54), (1, 43), (10, 39), (11, 54)), ROBE[1]),
        (d.b((30, 40), (37, 42), (43, 48), (42, 54), (32, 54)), ROBE[3])])
    collar = d.b((13, 41), (15, 37), (22, 40.4), (29, 37.6), (31.6, 40), (28, 44), (22, 46), (16, 44.6))
    d.shape(collar, ROBE[3], [(d.b((11, 42), (14, 36), (19, 41), (19, 48)), ROBE[2]),
        (d.b((24, 41), (30, 37), (33, 40), (27, 44)), ROBE[4])], ROBE[0])
    face = P.face(d, SKIN, "slim", blush=None)
    P.nose(d, SKIN, "small")
    P.eyes(d, SKIN, (kit.hx("c39a48"), kit.hx("7a5a40")), "soft", white=kit.hx("f4f2dc"))
    P.mouth(d, SKIN, "smile", "small", 25, 30.4, lip=kit.hx("7d8a78"))
    P.brows(d, (HAIR[1], HAIR[2]), *P.BROW_THIN)
    # hair in front: a straight curtain before the ear and a thin lock on the far cheek
    lock = d.h((12, 12), (11, 24), (9.4, 36), (8, 50), (15, 51), (17, 40), (17.6, 30), (17.4, 22), (20, 15), (24, 12))
    d.shape(lock, HAIR[3], [(d.h((10, 12), (9, 26), (6, 52), (10.6, 52), (13, 36), (13.6, 22), (14, 12)), HAIR[2]),
                            (d.h((16, 20), (15, 30), (13.6, 44), (16, 44), (17.6, 32), (17.6, 22), (20, 15)), HAIR[4])], HAIR[0])
    far = d.h((35.6, 12), (36, 18), (36, 26), (35, 38), (37.4, 39.4), (39.4, 27), (39, 12))
    d.shape(far, HAIR[3], [], HAIR[0])
    # the cap: gills below, pale rim, moss on top, ferns hanging
    under = d.h((2, 13), (24, 10), (44, 10), (41, 14), (35, 17), (25, 18.4), (14, 19.6), (6, 18.4))
    d.shape(under, SHELF[2], [(d.h((0, 10), (0, 22), (16, 22), (12, 10)), SHELF[1])])
    for x in (5, 9, 13, 17, 21, 25, 29, 33, 37, 41):              # gills run to the stem in the middle
        s.put(under & s.line(d.at(x, 12), d.at(24 + (x - 24) * .84, 20)), SHELF[0])
    top = d.h((1.6, 15), (2, 10), (6.6, 6), (12, 4.6), (16, 2.6), (25, 1.8), (33, 3.4), (37, 5.6), (42, 7), (45.4, 11),
        (43, 13.4), (33, 13.4),
              (22, 14.8), (10, 16.6), (4, 17.4))
    d.shape(top, SHELF[3], [(d.h((0, 19), (0, 12), (12, 12), (14, 19)), SHELF[2]),
        (d.h((27, 11), (46, 9), (46, 14.4), (27, 15)), SHELF[4])], SHELF[0])
    s.put(R.dilate(top) & ~top & ~under & ~d.h((8, 14), (40, 12), (40, 24), (8, 24)), INK)
    moss = top & d.h((1, 12), (2, 8), (8, 4), (16, 0), (34, 1), (42, 5), (45, 8.6), (41, 9), (38.6, 11.6), (35, 9.2), (30, 9.6),
        (27, 12.8), (23, 13),
                     (20, 10.4), (15, 11.4), (12, 14.8), (8.6, 14.4), (6.6, 12), (4, 13.4))
    s.put(R.shift(moss, 0, 1) & top & ~moss, SHELF[1])
    s.put(moss, MOSS[2])
    s.put(moss & d.h((0, 16), (1, 6), (8, 5), (9, 10), (14, 16)), MOSS[1])
    s.put(moss & d.h((16, 6.4), (18, 3.4), (24, 1.4), (34, 2.6), (43, 6), (43, 8.6), (37, 8), (33, 6), (28, 8.6), (24, 6.4),
        (20, 8)), MOSS[3])
    s.put(moss & d.h((25, 3.4), (31, 3), (35, 4.8), (33, 5.6), (28, 5.6)), MOSS[4])
    fern = {"k": INK, "a": MOSS[1], "b": MOSS[2], "c": MOSS[3]}
    d.stamp(["kbbk..", "kabbk.", "kbakk.", "kabbk.", ".kabk.", ".kbak.", "..kk.."], 4, 16, fern)
    d.stamp(["kbck", "kbck", "kcbk", "kbck", ".kk."], 38, 13, fern)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
CAP = ["........bbcccc...........",
       ".....bbbbccccddddc.......",
       "...abbbbbccccccdddcc.....",
       "..aabbbbbbbccccccccccc...",
       ".aaabbbbbbbbbbccccccccc..",
       ".aabrrabbbrrbbbbrrccbcRR.",
       ".rrrrrrrrrrrrrrRRRRRRRR..",
       "..ggwwggwwggwwggwwggww...",
       ".aa..gggggggggggggg..b...",
       ".ab..................b...",
       "..b......................"]
CAP_KEY = {"a": MOSS[1], "b": MOSS[2], "c": MOSS[3], "d": MOSS[4], "r": SHELF[2], "R": SHELF[3], "g": SHELF[0], "w": SHELF[2]}


def _staff_sprite(s, x):
    """Gnarled root with a forked tip that holds the crystal."""
    pole = s.line((x + 1, 45), (x + 1, 39), (x, 38), (x, 31), (x + 1, 30), (x + 1, 24))
    pole |= R.shift(pole, 1, 0)
    fork = s.px((x - 1, 23), (x - 1, 22), (x - 2, 21), (x - 2, 20), (x + 3, 23), (x + 3, 22), (x + 4, 21),
        (x + 4, 20)) | s.rect(x, 23, x + 2, 24)
    s.put(R.dilate(pole | fork) & ~(pole | fork), INK)
    s.put(pole | fork, ROOT[2])
    s.put(pole & R.shift(pole, 1, 0), ROOT[1])
    s.stamp([".kk.", "kddk", "kcdk", "kbck", "kbck", "kabk", ".kk."], x - 1, 16,
        {"k": INK, "a": TEAL[2], "b": TEAL[3], "c": TEAL[4], "d": TEAL[5]})


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    talk = kind == "talk"
    lag = b["lag"]
    s = Spr(48)
    x, y = 18 + hx, 15 + hy
    # hair down the back
    back = s.blob([(x + 1, y + 3), (x - 2, y + 8), (x - 3, y + 14), (14 - lag, 36), (17 - lag, 38), (22, 36), (24, 26),
        (x + 6, y + 6)])
    P.shape(s, back, HAIR[2], [(s.blob([(x - 5, y + 2), (x, y + 4), (x - 1, y + 14), (16 - lag, 40), (10, 40)]), HAIR[1])])
    # far arm holds the staff out in front
    _staff_sprite(s, 39)
    P.sleeve(s, [(26 + dx, 28 + dy), (32, 32 + dy), (37, 31)], ROBE, far=True)
    P.hand(s, 40, 31, "grip", SKIN)
    # narrow robe to the floor
    robe = s.blob([(23 + dx, 25 + dy), (19 + dx, 26 + dy), (17.6 + dx, 30 + dy), (18, 37), (16 - lag, 43), (15.6, 45.6),
        (23, 46), (31.4, 45.6), (30 + lag, 42),
                   (28, 36), (28 + dx, 30 + dy), (27 + dx, 26 + dy)]) & s.rect(0, 0, 47, 45)
    P.shape(s, robe, ROBE[2], [(s.blob([(14, 25), (19, 26), (20, 35), (19 - lag, 47), (12, 47)]), ROBE[1]),
                               (s.blob([(25, 26), (30, 25), (34, 47), (27 + lag, 47), (25, 36)]), ROBE[3]),
                               (s.poly([(23, 38), (24, 38), (24 + lag, 46), (22 + lag, 46)]), ROBE[1]),
                               (s.rect(12, 45, 36, 45), ROBE[1])])
    P.layer(s, lambda p: p.stamp(["bccdd", "bbccdd"], 21 + dx, 25 + dy, {"b": ROBE[2], "c": ROBE[3], "d": ROBE[4]}))
    # herb satchel
    s.stamp(["..gg.gg.", ".kkggkk.", "kcccccdk", "kbccccck", "kabbbbbk", ".kkkkkk."], 14, 34 + dy,
        {"k": INK, "a": BAG[1], "b": BAG[2], "c": BAG[2], "d": BAG[3], "g": MOSS[3]})
    # head, hair in front of the ear, cap
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    if not b["blink"]:                                             # half-closed lids
        s.put(s.px((x + 7, y + 4), (x + 9, y + 4)), SKIN[1])
        s.put(s.px((x + 7, y + 5), (x + 9, y + 5)), INK)
    front = s.blob([(x, y + 1), (x + 5, y + 1), (x + 4.4, y + 6), (x + 4, y + 13), (x + 2.6, y + 19 + b["sway"]),
        (x - 1, y + 18 + b["sway"]), (x - 1.4, y + 9)])
    P.shape(s, front, HAIR[3], [(s.rect(0, 0, x, 47), HAIR[2]), (s.rect(x + 3, y, x + 4, y + 12), HAIR[4])], HAIR[0])
    P.layer(s, lambda p: p.stamp(CAP, x - 7, y - 7, CAP_KEY))
    # near arm: folded; talking it opens a palm with two leaves
    if talk:
        wrist, leaf = (((30, 33), None), ((31, 32), (0, -8)), ((31, 32), (0, -9)), ((31, 33), (0, -7)))[f]
        P.sleeve(s, [(21 + dx, 29 + dy), (24, 34), (wrist[0] - 3, wrist[1] + 1)], ROBE, r0=2.4, r1=2.4)
        _palm(s, *wrist, leaf)
    else:
        P.sleeve(s, [(21 + dx, 29 + dy), (21, 34 + dy), (26, 34 + dy)], ROBE, r0=2.4, r1=2.4)
        P.hand(s, 28, 34 + dy, "rest", SKIN)
    return s


FILES = {"npcs/fen.png": lambda: P.sheet(frame)}
