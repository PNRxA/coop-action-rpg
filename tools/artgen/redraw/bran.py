"""Bran Ironsides, the smith: npcs/bran.png and his portrait.

Built like an anvil: the widest shoulders in town, a riveted boiler plate strapped over the near
one (his "iron side"), a black shock of hair standing up from the heat, a square beard bound with
a copper ring, leather apron, bare forearms and the big hammer resting on its head.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, STEEL, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.BROWN
HAIR = kit.ramp("17122a", "262040", "3c345c", "5c5480", "8078a0")
APRON = kit.ramp("2a1630", "4e2a32", "7a4438", "a4643e", "c98d50")
SHIRT = kit.ramp("281a36", "44304a", "66485a", "8a6468", "ae8878")
IRON = kit.ramp("201f38", "39405e", "5a6684", "8292a4", "b4c4c6", "e6eee4")
COPPER = kit.ramp("3a1c2c", "7a3c30", "b4623c", "dc9458", "f0c088")
BOOT = kit.ramp("1c1a30", "30304a", "4c5068", "72788c")
WOOD = kit.ramp("2a1830", "553034", "8a5238", "c08448")


# --- portrait --------------------------------------------------------------------------------
def portrait(talk):
    d = P.Bust(talk, kit.hx("5c3028"))
    s = d.s
    # forge glow low on the panel, hammer head over the far shoulder
    s.put(d.b((34, 50), (36, 30), (44, 24), (50, 26), (50, 50)), kit.hx("8a4030"))
    s.put(s.rect(40, 26, 43, 46), INK)
    s.put(s.rect(41, 26, 42, 46), WOOD[2])
    s.put(s.rect(41, 26, 41, 46), WOOD[3])
    d.shape(s.rect(36, 17, 47, 26), IRON[2], [(s.rect(36, 17, 47, 18), IRON[4]), (s.rect(36, 25, 47, 26), IRON[1]),
                                              (s.rect(36, 17, 37, 26), IRON[3])])
    # hair: a shock standing up and back
    hair = d.poly((12, 26), (7, 25), (10, 21), (4, 18), (9.6, 15.4), (5, 9), (12, 10), (12, 3.4), (18, 7.4), (22, 2.6), (25, 7.4), (31, 4),
                  (31.6, 9), (36.6, 9.6), (34, 15), (35, 18), (15, 26))
    d.shape(hair, HAIR[1], [(d.poly((12, 12), (13, 5), (18, 9), (22, 4), (25, 9), (31, 5), (31, 10), (36, 10), (33, 16), (18, 15)), HAIR[2]),
                            (d.poly((21, 9), (22.4, 5), (25, 10), (30.4, 6), (30, 11), (34, 11), (31, 14), (24, 13)), HAIR[3])])
    P.neck(d, SKIN, 1.5)
    # shoulders: shirt, apron bib, the iron plate on the near side
    body = d.b((-3, 52), (-2, 40), (6, 35.4), (14, 36), (22, 42), (30, 38), (40, 40.6), (44, 46), (44, 52))
    d.shape(body, SHIRT[2], [(d.b((30, 36), (44, 40), (48, 52), (32, 52)), SHIRT[3])])
    bib = d.b((14, 52), (15, 43), (22, 44), (30, 42.4), (33, 52))
    d.shape(bib, APRON[3], [(d.b((12, 54), (13, 42), (18, 43), (19, 54)), APRON[2])], APRON[0])
    plate = d.b((-3, 52), (-3, 39), (4, 34), (11, 34.6), (15.4, 39), (16, 45), (13, 52))
    d.shape(plate, IRON[2], [(d.b((-4, 54), (-4, 42), (2, 40), (5, 46), (5, 54)), IRON[1]),
                             (d.b((1, 37), (5, 34), (11, 34), (15, 39), (10, 38.4), (5, 38)), IRON[4]),
                             (d.b((9, 40), (14, 40), (16, 46), (13, 50), (10, 46)), IRON[3])])
    for y0 in (38.6, 43.6):                                   # two overlapping lames
        edge = kit.spline([(-3, y0 + 1.6), (4, y0 - 0.6), (11, y0 + 0.4), (17, y0 + 3.4)], closed=False)
        s.put(plate & s.line(*edge), IRON[0])
        s.put(plate & R.shift(s.line(*edge), 0, 1), IRON[4] if y0 < 40 else IRON[3])
    s.put(s.rect(12, 41, 13, 42) | s.rect(11, 46, 12, 46), COPPER[3])
    face = P.face(d, SKIN, "broad")
    # hairline and sideburn
    P.hairline(d, face, [
        (d.poly((10, 8), (10, 27), (14.6, 28), (15.4, 19), (17, 16), (19, 15), (21, 16.4), (24, 14), (27, 15.6), (30, 14), (33, 15), (37, 13), (37, 8)), HAIR[1]),
        (d.poly((20, 14), (22, 12), (25, 13), (28, 11.4), (31, 13), (37, 11), (37, 7), (19, 7)), HAIR[2])])
    P.ear(d, SKIN, 13)
    # beard: a square block, bound with a ring
    dy = 1.6 if talk else 0
    beard = d.h((14.4, 26), (17, 29.4), (21, 30.6), (24, 28.8), (30, 28.8), (33, 30), (35.4, 27.4), (35, 33), (33, 37 + dy), (31, 41 + dy),
                (25, 42 + dy), (20, 40.6 + dy), (16, 35 + dy))
    s.put(R.dilate(beard) & ~beard & ~face, INK)
    s.put(beard, HAIR[1])
    s.put(beard & d.h((22, 35 + dy), (27, 34 + dy), (34, 30 + dy), (34, 37 + dy), (30, 42 + dy), (25, 42 + dy)), HAIR[2])
    s.put(beard & d.h((28, 36 + dy), (32, 33 + dy), (34, 35 + dy), (31, 40 + dy), (28, 40 + dy)), HAIR[3])
    s.put(R.shift(beard, 0, -1) & face & ~beard, SKIN[1])
    d.stamp(["kkkkkkk", "kcbbbak", "kkkkkkk"], 23, 40 + dy, {"k": INK, "a": COPPER[1], "b": COPPER[2], "c": COPPER[3]})
    d.stamp([".bccccb.", "bccccccb", "cc....cc"], 25, 29, {"b": HAIR[1], "c": HAIR[2]})
    P.nose(d, SKIN, "broad")
    P.eyes(d, SKIN, (kit.hx("c07a3a"), kit.hx("6b3a34")), "soft")
    P.mouth(d, SKIN, "flat", "talk", 25, 32 if talk else 31)
    P.brows(d, (HAIR[0], HAIR[1]), *P.BROW_THICK)
    # soot over the cheekbone
    s.put(face & d.poly((20, 26), (24, 27), (24, 28), (20, 27)), SKIN[2])
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = ["..b...c...cc.c..",
            "..bb.bcc.ccdcc..",
            ".b.bbbbcccccccd.",
            "..bbbbbccbccccc.",
            ".abbbbbbbbcccbb.",
            "..abbbbbbb......",
            ".aabbbb.........",
            "..aabbb.........",
            "...abbb.........",
            "....ab.........."]
BEARD = ["b........", "bb.......", "abb..bbcb", "abbbbcccc", ".abbbccc.", ".aabbccc.", "...rrRr..", "...abbb.."]


def _hammer(s, x, dy=0):
    """The big hammer standing on its head."""
    s.put(s.rect(x - 1, 23 + dy, x + 2, 40), INK)
    s.put(s.rect(x, 24 + dy, x, 39), WOOD[3])
    s.put(s.rect(x + 1, 24 + dy, x + 1, 39), WOOD[1])
    h = s.rect(x - 4, 38, x + 5, 45)
    P.shape(s, h, IRON[2], [(s.rect(x - 4, 38, x + 5, 38), IRON[4]), (s.rect(x + 3, 39, x + 5, 44), IRON[3]),
                            (s.rect(x - 4, 45, x + 5, 45), IRON[1]), (s.rect(x - 1, 39, x + 2, 44), IRON[1])])


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    # far arm: rests on the hammer; talking it opens or thumps the fist
    if talk:
        far, pose, elbow = (((38, 31), "palm", (34, 34)), ((38, 25), "fist", (35, 31)), ((40, 29), "wide", (35, 33)), ((38, 32), "palm", (34, 35)))[f]
        _hammer(s, 36)
        P.sleeve(s, [(30 + dx, 27 + dy), elbow, far], SKIN, far=True, r0=2.6, r1=2.0)
        P.hand(s, *far, pose, SKIN)
    else:
        _hammer(s, 36)
        P.sleeve(s, [(30 + dx, 27 + dy), (34, 29 + dy), (36, 25 + dy)], SKIN, far=True, r0=2.6, r1=2.0)
        P.hand(s, 37, 24 + dy, "fist", SKIN)
    P.boots(s, BOOT, (17, 25), top=38, trousers=SHIRT)
    # torso: a wedge, broad above and narrow at the belt
    body = s.blob([(23 + dx, 23.4 + dy), (16 + dx, 24 + dy), (13.4 + dx, 28 + dy), (16, 35), (17, 39), (30, 39), (30.6, 35), (33 + dx, 29 + dy), (31 + dx, 24.6 + dy)])
    P.shape(s, body, SHIRT[2], [(s.blob([(12, 24), (17, 24), (18, 32), (18, 41), (12, 41)]), SHIRT[1]), (s.rect(29, 24, 36, 40), SHIRT[3])])
    lag = b["lag"]
    apron = s.poly([(20 + dx, 27 + dy), (29 + dx, 26 + dy), (31, 34), (31 + lag, 42), (18 + lag, 42), (19, 34)])
    P.shape(s, apron, APRON[2], [(s.poly([(25, 25), (32, 25), (33, 43), (26 + lag, 43)]), APRON[3]), (s.rect(17, 41, 33, 42), APRON[1]),
                                 (s.rect(17, 34, 33, 35), APRON[0]), (s.rect(25, 34, 26, 35), COPPER[3])], APRON[0])
    # head
    x, y = 20 + hx, 13 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    key = {"a": HAIR[0], "b": HAIR[1], "c": HAIR[2], "d": HAIR[3], "r": COPPER[2], "R": COPPER[3]}
    s.put(s.rect(x + 6, y + 3 - b["brow"], x + 7, y + 3 - b["brow"]) | s.rect(x + 9, y + 3 - b["brow"], x + 10, y + 3 - b["brow"]), HAIR[1])
    P.layer(s, lambda p: p.stamp(HAIR_ART, x - 4, y - 6, key))
    bd = Spr(48)
    bd.stamp(BEARD, x + 2, y + 5 + (1 if b["mouth"] == 2 else 0), key)
    s.put(R.dilate(bd.alpha) & ~s.alpha, INK)
    s.over(bd)
    if b["mouth"]:
        s.put(s.rect(x + 7, y + 8, x + 8, y + 7 + b["mouth"]), P.MOUTH)
    # near arm on the hip under the iron plate
    P.sleeve(s, [(16 + dx, 28 + dy), (12.6 + dx, 33 + dy), (17, 36)], SKIN, r0=2.8, r1=2.0)
    P.hand(s, 18, 36, "fist", SKIN)
    plate = s.blob([(17 + dx, 22.4 + dy), (12.6 + dx, 23.4 + dy), (10 + dx, 27 + dy), (10.6 + dx, 31 + dy), (15 + dx, 31.6 + dy), (20 + dx, 29.6 + dy), (20.6 + dx, 25 + dy)])
    P.shape(s, plate, IRON[2], [(s.rect(8, 28 + dy, 21, 33 + dy), IRON[1]), (s.blob([(12 + dx, 24 + dy), (17 + dx, 21 + dy), (21 + dx, 24 + dy), (20 + dx, 26 + dy), (15 + dx, 26 + dy)]), IRON[4]),
                                (s.line((9 + dx, 28 + dy), (15 + dx, 27 + dy), (22 + dx, 28 + dy)), IRON[0]), (s.line((9 + dx, 29 + dy), (15 + dx, 28 + dy), (22 + dx, 29 + dy)), IRON[3]),
                                (s.rect(18 + dx, 25 + dy, 18 + dx, 26 + dy), COPPER[3])])
    return s


FILES = {"npcs/bran.png": lambda: P.sheet(frame)}
