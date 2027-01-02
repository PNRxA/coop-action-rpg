"""Hob Tallow, carter of the Dead Mile: npcs/hob.png and his portrait.

Round as his own oil can: a knitted cap the colour of lamplight pulled over the ears, a walrus moustache that does most of the talking, a
cream jumper under an oilskin waistcoat, one knee bandaged. The can with the small flame at its spout never leaves his hand.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, Spr
from redraw import people_kit as P
from redraw.haul_cart import BRASS

R = kit.R
SKIN = kit.ramp("4a2036", "8a4544", "c0705a", "e49c74", "f6c798", "ffe8c0")
HAIR = kit.ramp("3a3048", "7a7080", "b0a8a8", "dcd6c8", "f6f0dc")
CAP = kit.ramp("3e1c2c", "7c4428", "b87830", "dca444", "f0cc74")
JUMPER = kit.ramp("3c2c44", "7c6a6c", "b4a290", "d8cab0", "f0e6cc")
OILSKIN = kit.ramp("16152a", "26304a", "3a4c5e", "587080", "8aa0a4")
TROUSER = kit.ramp("241830", "44303c", "664a48", "886a58")
BOOT = kit.ramp("1e1626", "3c2a34", "5e443e", "86684e")


def portrait(talk):
    d = P.Bust(talk, kit.hx("5a3a22"))
    s = d.s
    # his lamp-light behind him
    s.put(s.ell(40, 12, 12, 12), kit.hx("7e5428"))
    s.put(s.ell(40, 12, 7.5, 7.5), kit.hx("a8742e"))
    P.neck(d, SKIN, 2)
    body = d.b((-4, 54), (-3, 43), (5, 38), (15, 36.4), (30, 36.4), (40, 39), (47, 45), (48, 54))
    d.shape(body, JUMPER[3], [(d.b((-5, 54), (-5, 40), (9, 37), (14, 54)), JUMPER[2]), (d.b((34, 38), (44, 42), (48, 54), (38, 54)), JUMPER[4])])
    for x in (16, 20, 24, 28, 32):                                 # ribs of the knitting
        s.put(body & s.line((x, 41), (x - 1, 50)), JUMPER[2])
    near = s.poly([(-4, 41), (6, 37), (12, 39), (17, 50), (-4, 50)])
    far = s.poly([(33, 38), (39, 38.6), (48, 46), (48, 50), (31, 50)])
    d.shape(near, OILSKIN[2], [(s.poly([(-4, 40), (3, 38), (6, 50), (-4, 50)]), OILSKIN[1]), (s.poly([(10, 38), (13, 40), (18, 51), (14, 51)]), OILSKIN[3])], OILSKIN[0])
    d.shape(far, OILSKIN[3], [(s.poly([(33, 38), (36, 38), (34, 50), (30, 50)]), OILSKIN[4]), (s.poly([(40, 47), (48, 47), (48, 51), (39, 51)]), OILSKIN[2])], OILSKIN[0])
    roll = d.b((11, 41), (13, 36), (19, 34.6), (29, 34.6), (34, 36.6), (34, 41), (28, 43), (18, 43.4))
    d.shape(roll, JUMPER[3], [(d.b((10, 43), (11, 36), (16, 35), (17, 44)), JUMPER[2]), (d.b((27, 36), (33, 37), (33, 40), (28, 41)), JUMPER[4])])
    for x in (17, 21, 25, 29):
        s.put(roll & s.line((x, 36), (x, 42)), JUMPER[2])
    face = P.face(d, SKIN, "broad", blush=kit.hx("dc7c60"))
    P.ear(d, SKIN, 12.8, 20.4)
    tuft = d.h((11, 18), (15.4, 17), (16.4, 22), (14.4, 27), (11, 25), (9.4, 21))
    d.shape(tuft, HAIR[2], [(d.h((9, 18), (12, 18), (12, 28), (9, 28)), HAIR[1])], None)
    # cap: a dome, a rolled brim, one darn
    dome = d.h((11, 15), (11.6, 8), (16, 3.6), (23, 1.8), (31, 3), (36, 8), (37, 14), (24, 15))
    d.shape(dome, CAP[2], [(d.h((9, 16), (10, 7), (15, 3), (17, 9), (15, 16)), CAP[1]), (d.h((24, 4), (30, 3.6), (35, 8), (36, 13), (29, 12), (26, 7)), CAP[3])])
    for a, b in (((16, 12), (18, 5)), ((21, 12), (22, 4)), ((26, 12), (26.6, 4)), ((31, 12), (30.6, 5))):
        s.put(dome & s.line(d.at(*a), d.at(*b)), CAP[1])
    brim = d.h((9.6, 18), (10, 13.6), (16, 12), (25, 11), (34, 11), (38, 12.6), (38, 16.4), (31, 15.6), (22, 16), (15, 18.6))
    d.shape(brim, CAP[3], [(d.h((9, 20), (9, 13), (14, 12.6), (15, 19)), CAP[2]), (d.h((26, 11.6), (34, 11), (38, 13), (33, 14), (26, 13.6)), CAP[4])])
    for x in (14, 18, 22, 26, 30, 34):
        s.put(brim & s.line(d.at(x, 11), d.at(x - 0.6, 18)), CAP[1])
    d.stamp(["abab", "baba", "abab"], 28, 6, {"a": OILSKIN[3], "b": OILSKIN[2]})
    P.nose(d, SKIN, "bulb")
    P.eyes(d, SKIN, (kit.hx("6a8a9a"), kit.hx("3c5468")), "smile" if talk else "soft", y=19.8)
    P.brows(d, (HAIR[1], HAIR[3]), *P.BROW_THICK, y=-0.4)
    # the moustache: two great wings under the nose
    dy = 1 if talk else 0
    if talk:
        s.put(d.h((23, 33), (30, 33), (30, 37), (26, 38.4), (23, 36.6)), P.MOUTH)
        s.put(d.h((24.6, 36), (29, 36), (27, 38)), P.TONGUE)
    wing = d.h((28, 29 - dy), (23, 28.8 - dy), (18, 31 - dy), (14.6, 35), (13.6, 39), (17, 38), (22, 36 - dy), (27, 34.6 - dy), (30, 32.6 - dy),
               (32, 34.4 - dy), (35, 36 - dy), (37.6, 39), (38, 35), (35.6, 31.4 - dy), (32, 29.4 - dy))
    d.shape(wing, HAIR[3], [(d.h((13, 40), (14, 34), (19, 32), (18, 37)), HAIR[2]), (d.h((24, 29 - dy), (30, 29 - dy), (34, 31 - dy), (30, 32 - dy), (24, 32 - dy)), HAIR[4])], HAIR[0])
    for a, b in (((26, 31), (19, 35)), ((25, 33), (20, 37)), ((32, 31), (36, 35))):
        s.put(wing & s.line(d.at(*a), d.at(*b)), HAIR[2])
    return d.done()


CAP_ART = ["....bcc....",
           "..bbbcccd..",
           ".bbbcbccdd.",
           ".bbcbccbcd.",
           "bccbcdcdcdd",
           "bbccdccddcd"]
CAP_KEY = {"b": CAP[1], "c": CAP[2], "d": CAP[3]}
WHISKERS = [".bcccc.", "bccccdd", "bcc.ccd", "b.....c"]


def _can(s, x, y, f):
    """His can, a little flame at the spout."""
    s.stamp([".kkkk....",
             "k....k..k",
             ".kkkkkkgk",
             "kcddddkgk",
             "kccdddgk.",
             "kbcccck..",
             "kbbccck..",
             "kkkkkkk.."], x, y, {"k": INK, "b": BRASS[1], "c": BRASS[3], "d": BRASS[4], "g": BRASS[3]})
    s.put(s.px((x + 8, y - 1 - (f % 2)), (x + 8, y - 1)), EMBER[4])
    s.put(s.px((x + 8, y)), EMBER[3])


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    P.sleeve(s, [(30 + dx, 27 + dy), (34, 31 + dy), (36, 34 + dy)], JUMPER, far=True)
    _can(s, 33, 34 + dy, f)
    P.hand(s, 36, 33 + dy, "fist", SKIN)
    P.boots(s, BOOT, (17, 25), top=38, trousers=TROUSER)
    s.put(s.rect(25, 38, 28, 40), JUMPER[3])                      # the knee
    s.put(s.rect(25, 39, 28, 39), JUMPER[2])
    body = s.blob([(23 + dx, 23.6 + dy), (16.6 + dx, 24.6 + dy), (13.6 + dx, 30 + dy), (13.8, 36), (17, 39.6), (29, 39.6), (32.4, 36), (32.6 + dx, 30 + dy), (30 + dx, 24.8 + dy)])
    P.shape(s, body, JUMPER[3], [(s.rect(23, 24, 24, 41), JUMPER[2]), (s.rect(28, 24, 34, 41), JUMPER[4])])
    w = s.blob([(21 + dx, 23.6 + dy), (16 + dx, 24.6 + dy), (13 + dx, 30 + dy), (13.4, 36), (16.6, 40), (20.4, 40), (21.4, 32)])
    P.shape(s, w, OILSKIN[2], [(s.blob([(12, 24), (17, 24), (16, 33), (17, 41), (11, 41)]), OILSKIN[1])], OILSKIN[0])
    w = s.blob([(29 + dx, 24 + dy), (31.6 + dx, 26 + dy), (33.4 + dx, 31 + dy), (33, 36), (30, 40), (27.6, 40), (28.4, 32)])
    P.shape(s, w, OILSKIN[3], [(s.rect(26, 37, 34, 41), OILSKIN[2])], OILSKIN[0])
    x, y = 19 + hx, 13 + hy
    P.layer(s, lambda p: p.stamp([".bbccccdd", "bbccccddd", ".bbccccd."], x + 1, y + 9, {"b": JUMPER[1], "c": JUMPER[2], "d": JUMPER[3]}))
    P.head(s, x, y, SKIN, 0, b["blink"])
    s.put(s.rect(x + 1, y + 4, x + 2, y + 7), HAIR[2])
    P.hair(s, CAP_ART, x, y - 3, CAP_KEY)
    p = Spr(48)
    p.stamp(WHISKERS, x + 5, y + 6 - (1 if b["mouth"] == 2 else 0), {"b": HAIR[2], "c": HAIR[3], "d": HAIR[4]})
    s.put(R.dilate(p.alpha) & ~s.alpha, INK)
    s.over(p)
    s.put(s.rect(x + 11, y + 5, x + 12, y + 6), SKIN[4])          # the nose
    if b["mouth"]:
        s.put(s.rect(x + 8, y + 8, x + 9, y + 7 + b["mouth"]), P.MOUTH)
    pts, pose = ([(17 + dx, 27 + dy), (14.6 + dx, 32 + dy), (16, 36 + dy)], "rest") if not talk else (
        ([(17, 27), (17, 33), (23, 33)], "palm"), ([(17, 27), (18, 32), (24, 28)], "up"),
        ([(18, 27), (18, 33), (25, 31)], "wide"), ([(17, 27), (17, 33), (23, 33)], "palm"))[f]
    P.sleeve(s, pts, JUMPER, tones=(1, 3, 4))
    P.hand(s, int(pts[-1][0]) + (1 if talk else 0), pts[-1][1] + (0 if talk else 1), pose, SKIN)
    return s


FILES = {"npcs/hob.png": lambda: P.sheet(frame)}
