"""Tamsin Quell, cartographer: npcs/tamsin.png and her portrait.

A walker who never quite stands still: a huge springy red ponytail that trails one beat behind
her, brass surveying goggles on the forehead, a short teal jacket with a turned collar and long
cream map rolls slung across her back. A pencil waits behind the ear.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.TAN
HAIR = kit.ramp("3a1233", "741f3a", "b2303a", "de5238", "f48650")
JACKET = kit.ramp("14203c", "1c4257", "27697a", "3f9793", "7cc4ac")
PAPER = kit.ramp("5c4258", "a58a80", "d8c39c", "f3e6c0")
BRASS = kit.ramp("3a1c2c", "6b4030", "9c6c3a", "c79a56", "e2c386")
GLASS = kit.ramp("173f56", "2a7480", "58ab9f", "a6dcc0")
CLOTH = kit.ramp("2a1830", "5c3a40", "8c6450", "b08a62")
BOOT = kit.ramp("1f1428", "3a2230", "633c3a", "8c5a42")
STRAP = kit.ramp("2e1830", "5a3036", "8a4f3c", "b87a4c")
PENCIL = kit.hx("d9a441")
OCT = ((-1, 0), (-.7, -.76), (0, -1), (.7, -.76), (1, 0), (.7, .76), (0, 1), (-.7, .76))   # round goggle cups


# --- portrait --------------------------------------------------------------------------------
def _rolls(d):
    """Two fat rolls behind the far shoulder, their open ends towards the light."""
    s = d.s
    for x0, y0, x1, y1 in ((43, 13, 40, 50), (40, 29, 34, 50)):
        tube = s.limb([(x0, y0 + 1), (x1, y1)], 3.4)
        d.shape(tube, PAPER[2], [(~R.shift(tube, 2, 0), PAPER[1]), (~R.shift(tube, -2, 0), PAPER[3])])
        s.stamp(["..kkkkk..", ".kccccck.", "kcaaaacck", "kcaccaack", "kcaaccack", ".kccccck.", "..kkkkk.."], x0 - 4, y0 - 4,
                {"k": INK, "a": PAPER[1], "c": PAPER[3]})
        dx = x0 - 43
        band = s.poly([(30 + dx, y0 + 9), (50 + dx, y0 + 11), (50 + dx, y0 + 14), (30 + dx, y0 + 12)])
        s.put(band & tube, STRAP[2])
        s.put(band & tube & ~R.shift(tube, 2, 0), STRAP[1])


def portrait(talk):
    d = P.Bust(talk, kit.hx("234450"))
    s = d.s
    _rolls(d)
    # the ponytail: up from the tie, over, and down to the shoulder; body and tail stay still
    tail = d.b((13, 9), (10, 3.6), (4, 2), (-3, 5), (-3, 27), (1, 31), (5, 34.4), (5.4, 31), (9.4, 32), (8.6, 28), (12, 25),
        (12.6, 17))
    d.shape(tail, HAIR[2], [
        (d.b((-4, 12), (0, 12), (1.6, 22), (5, 28), (6, 36), (-4, 36)), HAIR[1]),
        (d.b((12, 13), (9.4, 18), (9, 26), (8, 34), (14, 30), (15, 13)), HAIR[1]),
        (d.b((10, 7), (6, 4), (2, 7), (3, 14), (6, 20), (7, 15), (6, 10)), HAIR[3]),
        (d.b((8, 6), (5, 5), (3.6, 8), (4.6, 11.6), (6, 8.4)), HAIR[4])])
    P.neck(d, SKIN, -0.6)
    # jacket: narrow shoulders, collar turned up, strap of the map bundle
    coat = d.b((1, 52), (2, 43), (7, 38.6), (14, 37), (22, 42), (29, 38), (36, 40), (41, 45), (42, 52))
    d.shape(coat, JACKET[2], [(d.b((0, 53), (1, 41), (8, 37), (10, 42), (9, 53)), JACKET[1]),
                              (d.b((30, 38), (37, 40), (43, 46), (43, 53), (33, 53)), JACKET[3])])
    shirt = d.poly((16, 37), (28, 38), (26, 44), (22, 48), (18, 43))
    d.shape(shirt & s.rect(0, 38, 47, 47), PAPER[2], [(d.b((14, 36), (30, 36), (28, 40.6), (17, 41)), PAPER[1])], JACKET[0])
    near = s.poly([(8, 36), (13, 33), (16, 38), (22, 46), (18, 48), (11, 43)])
    far = s.poly([(28, 37), (32, 35), (35, 39), (31, 45), (24, 47), (26, 42)])
    d.shape(near, JACKET[3], [(s.poly([(7, 35), (11, 34), (13, 41), (18, 49), (8, 49)]), JACKET[2])], JACKET[0])
    d.shape(far, JACKET[4], [(s.poly([(28, 42), (35, 39), (32, 49), (22, 49)]), JACKET[3])], JACKET[0])
    # skull hair, swept back to the tie
    cap = d.h((34.4, 17), (34, 11), (31, 6.4), (25, 3.8), (17, 4), (11.6, 8), (10, 15), (11.4, 23), (16, 26))
    d.shape(cap, HAIR[2], [(d.h((9, 12), (13, 11), (16, 18), (16, 28), (9, 26)), HAIR[1]),
                           (d.h((14, 9), (18, 5), (26, 4), (33, 7), (30, 9), (22, 7)), HAIR[3])])
    face = P.face(d, SKIN, "slim", blush=kit.hx("d97e58"))
    P.hairline(d, face, [
        (d.h((10, 5), (10, 24), (14, 27), (16.6, 25), (16.2, 20), (18.6, 16), (25, 13.4), (34, 12.6), (36, 13), (36, 5)),
            HAIR[2]),
        (d.h((9, 16), (9, 24), (12.6, 28), (14, 26), (13, 20)), HAIR[1])])
    P.ear(d, SKIN)
    # pencil behind the ear
    pen = d.poly((8.4, 21), (18, 17), (18.6, 18.8), (9, 23))
    d.shape(pen, PENCIL, [(d.poly((6, 24), (6, 18), (10.4, 18), (11, 24)), HAIR[4]),
                          (d.poly((16.6, 15), (22, 15), (22, 21), (16.6, 21)), PAPER[3])])
    x, y = d.at(18.6, 17)
    s.put(s.rect(x, y, x + 1, y), INK)
    P.nose(d, SKIN)
    P.eyes(d, SKIN, (kit.hx("4fa089"), kit.hx("2a5a5e")), "lash")
    P.mouth(d, SKIN, "smirk", "grin", 24.6, 30)
    P.brows(d, (HAIR[0], HAIR[1]), *P.BROW_THIN)
    for x, y in ((22, 26), (25, 27)):                              # freckles
        x, y = d.at(x, y)
        s.put(s.rect(x, y, x + 1, y), SKIN[2])
    # goggles: strap round the skull, two cups with a bridge
    strap = d.h((9.6, 13.4), (14, 10.4), (21, 8), (21, 10.6), (15, 13), (10, 16))
    d.shape(strap, STRAP[2], [(d.h((8, 10), (13, 9), (14, 17), (8, 18)), STRAP[1])])
    for cx, rx in ((32.6, 3.6), (24, 4.8)):
        cup, lens = (d.h(*[(cx + a * r, 9 + c * k) for a, c in OCT]) for r, k in ((rx, 5.2), (rx - 1.7, 3.3)))
        d.shape(cup, BRASS[2], [(d.h((cx - 1, 3), (cx + 7, 2), (cx + 7, 9), (cx + 1, 7)), BRASS[3]),
                                (d.h((cx - 7, 9), (cx, 12.4), (cx + 6, 12), (cx, 16), (cx - 7, 15)), BRASS[1])])
        s.put(lens, GLASS[1])
        s.put(lens & d.h((cx, 4), (cx + 6, 4), (cx + 6, 9), (cx, 9)), GLASS[2])
        s.put(lens & d.h((cx - .6, 5.6), (cx + 1.6, 5.6), (cx + 1.6, 7.4), (cx - .6, 7.4)), GLASS[3])
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = ["...bcccddd...",
            ".bbcccccddd..",
            "bbbccccccddd.",
            "abbbccccccccc",
            "abbbcc.......",
            "abbb.........",
            ".abb.........",
            "..ab........."]
GOGGLES = ["......kkkkkkkk", ".kkkkkkBCkkBCk", "krrrRRkbgGkbGk", ".kkkkkkbggkbgk", "......kkkkkkkk"]
GOG_KEY = {"k": INK, "r": STRAP[1], "R": STRAP[2], "b": BRASS[2], "B": BRASS[3], "C": BRASS[4], "g": GLASS[1], "G": GLASS[3]}


def _tail(s, x, y, k, up):
    """The big ponytail from the tie at (x, y); k pushes the tip back, `up` lifts it."""
    m = s.blob([(x + 1, y - 1), (x - 3, y - 5), (x - 9, y - 5 - up), (x - 14 - k, y - 1 - up), (x - 15 - k, y + 4 - up),
        (x - 13 - k, y + 7 - up),
                (x - 14 - k, y + 10 - up), (x - 17 - k, y + 12 - up), (x - 11 - k, y + 12 - up), (x - 7, y + 9), (x - 5,
                    y + 6), (x - 2, y + 4), (x + 1, y + 3)])
    P.shape(s, m, HAIR[2], [
        (s.blob([(x - 16, y - up), (x - 11 - k, y + 1), (x - 9 - k, y + 7), (x - 8, y + 16), (x - 17, y + 16)]), HAIR[1]),
        (s.blob([(x + 2, y + 1), (x - 3, y + 2), (x - 6, y + 9), (x - 5, y + 14), (x + 2, y + 8)]), HAIR[1]),
        (s.blob([(x - 2, y - 3), (x - 8, y - 5 - up), (x - 11, y - 1 - up), (x - 9, y + 4), (x - 7, y), (x - 3, y)]), HAIR[3])])


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    talk = kind == "talk"
    s = Spr(48)
    x, y = 20 + hx, 14 + hy
    # map rolls across the back
    for i, (ax, ay, bx, by) in enumerate(((8, 28, 17, 33.2), (11, 25, 20, 30.2))):
        tube = s.limb([(ax + dx, ay + dy), (bx + dx, by + dy)], 1.9)
        P.shape(s, tube, PAPER[2 + i], [(~R.shift(tube, 1, -1), PAPER[1 + i])])
        s.put(s.rect(ax + dx - 1, ay + dy, ax + dx - 1, ay + 1 + dy), PAPER[0])
        s.put(tube & s.rect(ax + dx + 4, 0, ax + dx + 5, 47), STRAP[2])
    # far arm: hand on the hip strap; talking she points into the distance, then measures with the thumb
    far, pose, elbow = ((33 + dx, 34 + dy), "rest", (32 + dx, 31 + dy)) if not talk else (
        ((37, 29), "point", (33, 31)), ((41, 24), "point", (35, 27)), ((40, 24), "thumb", (35, 27)), ((38, 28), "point",
            (34, 31)))[f]
    P.sleeve(s, [(28 + dx, 27 + dy), elbow, far], JACKET, far=True)
    if pose == "thumb":
        s.stamp([".kk..", ".ksk.", "ksskk", "kllsk", "kmssk", ".kkk."], far[0] - 1, far[1] - 4,
            {"k": INK, "s": SKIN[3], "l": SKIN[4], "m": SKIN[2]})
    else:
        P.hand(s, *far, pose, SKIN)
    P.boots(s, BOOT, (18, 25), top=36, trousers=CLOTH)
    # fitted jacket with a flared hem, belt
    coat = s.blob([(23 + dx, 24 + dy), (19 + dx, 25 + dy), (17 + dx, 28 + dy), (19, 32), (17, 36), (23, 37), (30, 36),
        (28.6, 32), (30 + dx, 28 + dy),
                   (28 + dx, 25 + dy)])
    P.shape(s, coat, JACKET[2], [(s.blob([(15, 24), (19 + dx, 25), (21, 32), (20, 40), (14, 40)]), JACKET[1]),
                                 (s.blob([(26 + dx, 25), (32, 25), (32, 40), (27, 40), (26, 33)]), JACKET[3])])
    s.put(coat & s.rect(16, 32, 32, 33), STRAP[1])
    s.put(s.rect(25, 32, 26, 33), BRASS[3])
    sling = s.poly([(18 + dx, 26 + dy), (20 + dx, 25 + dy), (29, 32), (28, 34)])
    s.put(coat & sling, STRAP[2])
    # head
    P.head(s, x, y, SKIN, b["mouth"], b["blink"], brow=HAIR[1], lift=b["brow"])
    lagx = b["lag"] if not talk else (0, 2, 1, 1)[f]
    _tail(s, x + 1 - (hx if talk and f == 1 else 0), y + 1, lagx, b["sway"])
    P.layer(s, lambda p: p.stamp(HAIR_ART, x - 2, y - 4, {"a": HAIR[1], "b": HAIR[1], "c": HAIR[2], "d": HAIR[3]}))
    s.stamp(GOGGLES, x - 2, y - 3, GOG_KEY)
    P.layer(s, lambda p: p.stamp(["cc...dd", "cccddd.", ".cccc.."], x + 1, y + 9, {"c": JACKET[3], "d": JACKET[4]}))
    # near arm: thumb hooked in the belt
    P.sleeve(s, [(20 + dx, 28 + dy), (16.6 + dx, 31 + dy), (20, 33)], JACKET)
    P.hand(s, 21, 33, "fist", SKIN)
    return s


FILES = {"npcs/tamsin.png": lambda: P.sheet(frame)}
