"""Jory Pocketts, wandering trader: npcs/jory.png and his portrait.

"Everything's for sale except the hat." A round, sly man under a frayed straw hat, with a bush of
brown curls, a red shirt that is mostly pockets, and a pack taller than himself: bedroll on top,
frying pan, spare boot and a small candle lantern (the only thing that glows) swinging off it.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.TAN
HAIR = kit.ramp("24142a", "46242e", "6e3a30", "965436", "bd7a48")
STRAW = kit.ramp("4a2432", "82502e", "b8862e", "dcb244", "f0d272")
SHIRT = kit.ramp("331232", "67203a", "9c3440", "c4504a", "de7a5a")
PACK = kit.ramp("26162c", "482a34", "70443a", "966244", "b88656")
ROLL = kit.ramp("16283a", "23484c", "38705c", "639a6c")
IRON = kit.ramp("1e1b34", "343852", "545e78", "8794a4", "b8c4c4")
BLUE = kit.ramp("1a1836", "2a2e58", "3c4c80", "5874a4")
BOOT = kit.ramp("1e1426", "3a2430", "5e3c38", "84583e")


# --- portrait --------------------------------------------------------------------------------
def _pack(d):
    """The pack fills the panel behind his back shoulder, the frying pan stuck in at the top."""
    s = d.s
    d.shape(d.b((-4, 50), (-4, 15), (4, 13), (15, 14), (19, 24), (17, 50)), PACK[2],
            [(d.b((-4, 50), (-4, 28), (2, 30), (4, 38), (4, 50)), PACK[1]),
                    (d.b((3, 13), (16, 13), (19, 23), (12, 27), (6, 24)), PACK[3])])
    s.put(s.rect(2, 31, 12, 32), PACK[0])
    s.put(s.rect(6, 22, 8, 34), PACK[0])
    s.put(s.rect(6, 29, 8, 31), STRAW[2])
    s.stamp(["...kkkkkk..", ".kkccddddkk", "kcccaaaaddk", "kccaaaaaadk", "kbaaaaaaadk", "kbaaaaaaack", "kbaaaaaaack",
            "kbbeaaaaack", "kbbeeaaaack",
             ".kbbeeaacck", "..kkbbbbkk.", "...kbbck...", "...kbbck..."], 2, 2,
            {"k": INK, "a": IRON[0], "b": IRON[2], "c": IRON[3], "d": IRON[4], "e": IRON[1]})


def portrait(talk):
    d = P.Bust(talk, kit.hx("54431f"))
    s = d.s
    _pack(d)
    P.neck(d, SKIN, 1)
    # round shoulders, open collar, pockets
    body = d.b((3, 52), (4, 43), (9, 37.6), (16, 36), (28, 37), (36, 38.4), (42, 42), (45, 52))
    d.shape(body, SHIRT[2], [(d.b((0, 52), (2, 40), (8, 36), (12, 39), (10, 52)), SHIRT[1]),
                             (d.b((32, 36), (40, 39), (48, 50), (36, 52)), SHIRT[3])])
    strap = d.poly((9, 36), (14, 35), (15.6, 48), (10, 48)) if not talk else s.poly([(9, 36), (14, 35), (15.6, 48), (10, 48)])
    d.shape(strap & body, PACK[3], [(s.rect(9, 36, 11, 47), PACK[2])], SHIRT[0])
    # chest pocket with things in it
    s.stamp(["...kk.k...", "..kabkbk..", "kkkabkbkkk", "krrrrrrrrk", "kRRRyyRRRk", "krrrrrrrrk"], 31, 40,
            {"k": SHIRT[0], "a": P.WHITE_HAIR[3], "b": IRON[3], "r": SHIRT[3], "R": SHIRT[4], "y": STRAW[2]})
    # curls behind the head
    back = d.poly((14, 14), (10, 17), (9, 20), (10, 22), (7, 24), (6.6, 27), (8.6, 29.4), (6.6, 32), (8, 35), (11.6, 36),
            (13, 39), (18, 39), (18, 14))
    d.shape(back, HAIR[2], [(d.h((9, 14), (5, 22), (5, 38), (15, 42), (12.6, 34), (11, 30), (12.6, 24), (12, 18)), HAIR[1])])
    face = P.face(d, SKIN, "round", blush=kit.hx("d9785a"))
    P.hairline(d, face, [(d.poly((11, 12), (12, 28), (16.6, 28), (17.6, 23), (16.4, 20), (19, 17), (22, 18), (22, 10)),
            HAIR[2])])
    P.ear(d, SKIN, 12.6)
    # beard: a bush of curls from ear to ear, cheeks and mouth free
    dy = 1.4 if talk else 0
    beard = d.poly((13.6, 26), (17, 27.4), (19.6, 31), (22, 30), (24, 27.8), (30, 27.8), (33.6, 29), (35.6, 26.6), (38, 28),
            (38.6, 30.6), (37, 32.6),
                   (39, 35 + dy), (37.6, 38 + dy), (34.4, 38.4 + dy), (33.4, 41.4 + dy), (29.6, 42.4 + dy), (27.4,
                           41 + dy), (24, 43.6 + dy), (20.6, 42.4 + dy),
                   (19, 40 + dy), (15, 41 + dy), (12, 38.6), (12.6, 35.6), (10.6, 33), (11.6, 29.6))
    s.put(R.dilate(beard) & ~beard & ~face & ~back, INK)
    s.put(beard, HAIR[2])
    s.put(beard & d.h((9, 25), (15, 27), (17, 32), (20, 36), (18.6, 40), (22, 45), (9, 45)), HAIR[1])
    s.put(beard & d.h((26.6, 35 + dy), (31, 34 + dy), (34, 30), (39, 27), (40, 32), (35.6, 34 + dy), (37, 37 + dy),
            (31.6, 37.6 + dy), (30, 40.4 + dy), (26.6, 39 + dy)), HAIR[3])
    for x, y in ((22, 36), (19, 34), (30, 39)):                 # curls: short hooks of shadow
        d.stamp([".aaa", "a..a", "...a", ".aa."], x, y + dy, {"a": HAIR[1]})
    s.put(R.shift(beard, 0, -1) & face & ~beard, SKIN[2])
    P.nose(d, SKIN, "bulb")
    P.eyes(d, SKIN, (kit.hx("6e8a4a"), kit.hx("3c4a3c")), "soft")
    # moustache curls round a crooked grin
    d.stamp(["..cccc.cccc..", ".cccccccccccc", "cc.........cc"], 21, 28, {"c": HAIR[3]})
    P.mouth(d, SKIN, "grin", "grin", 24, 31)
    P.brows(d, (HAIR[0], HAIR[1]), P.BROW_THICK[0], [(x, y - 1) for x, y in P.BROW_THICK[1]])
    _hat(d)
    return d.done()


def _hat(d):
    """Straw hat: a dented crown, a dark band, a wide brim with broken ends, one patch."""
    s = d.s
    crown = d.h((12, 14), (12.6, 8), (15.6, 4), (20, 3), (22.6, 5.4), (27, 3.6), (31, 6), (32.6, 13), (20, 15))
    d.shape(crown, STRAW[2], [(d.h((9, 14), (10, 3), (17, 3), (16, 8), (16.6, 16)), STRAW[1]),
                              (d.h((22, 4.6), (27, 2), (33, 7), (33, 13), (26, 11)), STRAW[3])])
    s.put(crown & d.h((8, 10.6), (20, 11.6), (33, 9.6), (34, 16), (8, 16)), SHIRT[1])
    d.stamp(["bbbbbb", "bccccb", "bccccb", "bbbbbb"], 18, 6, {"b": PACK[1], "c": PACK[3]})
    brim = d.poly((1.6, 20), (3.6, 17.4), (3, 15.6), (8, 13), (18, 12.4), (28, 11.6), (35, 12), (40.6, 13), (39.6, 14.6),
            (42.6, 15.4), (40, 16.6), (41, 18),
                  (36, 17.8), (34.6, 19), (32, 17.2), (24, 17.4), (19, 18.4), (17.6, 17.8), (13, 18.4), (10.6, 21),
                          (9.6, 19.6), (6, 22.6), (5.6, 20.6))
    d.shape(brim, STRAW[3], [(d.poly((0, 24), (0, 12), (9, 11), (12, 14), (10, 24)), STRAW[2]),
                             (d.h((4, 25), (9, 18), (20, 16), (30, 15.2), (37, 16), (43, 19), (34, 22), (20, 21)), STRAW[1]),
                             (d.h((24, 12), (33, 11), (41, 13), (39, 15), (31, 13.6)), STRAW[4])])
    # broken ends of straw sticking out of the brim, and a split in it
    key = {"k": INK, "a": STRAW[1], "b": STRAW[2], "c": STRAW[3], "d": STRAW[4]}
    d.stamp(["kkk...", "dddkk.", "kccddk", "bbkkk.", "kbbk..", ".kkk.."], 38, 13, key)
    d.stamp(["..bbk", ".abbk", "kaak.", "kak..", ".k..."], 4, 20, key)
    d.stamp(["ccbb", "..aa", "...a"], 25, 13, key)


# --- sprite ----------------------------------------------------------------------------------
HAT = ["......bccd...........",
       ".....bbccccd.ccd.....",
       ".....bbcccccccddd....",
       ".....rrrrrrrrrrrr....",
       "..bbbbcccccccccdddd..",
       "bbbbbcccccccccccddddd",
       ".bbaaaaaaaaaaaaaaadd.",
       "bb.a..............a.."]
CURLS = ["bbb...", "bbcb..", "bbcb..", "abb...", "bbbc..", "abb...", ".abb.."]
BEARD = ["b.........", "bbb..cccc.", "bbbccccccd", "abbbccccdd", ".bbbbcccdd", ".abbbbccc.", "..aa.bbb.."]


def _swing(s, x, y, off, art, key):
    """A thing on a two-pixel cord; the lower part hangs `off` pixels to the side."""
    s.put(s.rect(x, y, x, y + 1), PACK[0])
    P.layer(s, lambda p: p.stamp(art, x + off - len(art[0]) // 2, y + 2, key))


def _pack_sprite(s, f, dy, sway):
    pack = R.shift(s.blob([(11, 10), (8.4, 13), (9.6, 18), (6.6, 23), (6.6, 30), (10, 35.4), (20, 36), (25, 34), (25, 12),
            (19, 9)]), 0, dy)
    P.shape(s, pack, PACK[2], [
        (R.shift(s.blob([(4, 10), (10, 10), (10, 24), (12, 31), (24, 33), (24, 40), (4, 40)]), 0, dy), PACK[1]),
        (R.shift(s.blob([(11, 10), (24, 9), (26, 17), (19, 19), (11, 17)]), 0, dy), PACK[3])])
    s.put(pack & R.shift(s.line((6, 18), (12, 20), (24, 19)), 0, dy), PACK[0])
    s.put(s.rect(14, 11 + dy, 15, 24 + dy), PACK[0])
    s.put(s.rect(14, 22 + dy, 15, 23 + dy), STRAW[2])
    P.shape(s, s.rect(16, 26 + dy, 23, 32 + dy), PACK[2], [(s.rect(16, 26 + dy, 23, 27 + dy), PACK[3])],
            PACK[0])      # side pocket
    roll = s.blob([(5, 6 + dy), (8, 3 + dy), (15, 4 + dy), (22, 2.6 + dy), (25, 5 + dy), (24, 8.4 + dy), (15, 9.4 + dy),
            (7, 9.4 + dy)])
    P.shape(s, roll, ROLL[2], [(s.rect(4, 1, 26, 4 + dy), ROLL[3]), (s.rect(4, 8 + dy, 26, 11 + dy) | s.rect(4, 1, 6, 11 + dy),
            ROLL[1]),
                               (s.rect(10, 2, 10, 10 + dy) | s.rect(18, 2, 18, 10 + dy), PACK[0])])
    iron = {"a": IRON[0], "b": IRON[2], "c": IRON[3], "d": IRON[4]}
    _swing(s, 4 + sway, 8 + dy, 0, [".cc.", "oyyo", "oywo", "oywo", "accc"],
            {"c": STRAW[1], "a": STRAW[0], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]})
    _swing(s, 6, 19 + dy, sway, ["...bc..", "...bc..", ".bbccc.", "bbaaacd", "baaaaad", "baaaaac", "bbaaacc", ".bbbcc."], iron)
    _swing(s, 13, 35 + dy, -sway, ["aabb...", "abbc...", "abbcc..", "abbbccc", "aabbbbc"],
            {"a": BLUE[0], "b": BLUE[1], "c": BLUE[2]})


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    _pack_sprite(s, f, dy, b["lag"])
    far, pose, elbow = ((37 + dx, 37 + dy), "rest", (36, 34)) if not talk else (
        ((39, 34), "palm", (35, 36)), ((41, 28), "up", (37, 34)), ((42, 31), "wide", (37, 35)), ((40, 35), "palm", (36, 36)))[f]
    P.sleeve(s, [(32 + dx, 30 + dy), elbow, far], SHIRT, far=True)
    P.hand(s, *far, pose, SKIN)
    P.boots(s, BOOT, (22, 29), top=39, trousers=BLUE)
    body = s.blob([(27 + dx, 26 + dy), (22 + dx, 28 + dy), (19.6 + dx, 33 + dy), (20, 38), (23, 41), (32, 41), (35.4, 38),
            (36 + dx, 33 + dy), (33 + dx, 28 + dy)])
    P.shape(s, body, SHIRT[2], [(s.blob([(18, 26), (23, 27), (22.6, 34), (25, 42), (18, 42)]), SHIRT[1]),
            (s.blob([(31, 26), (38, 28), (38, 38), (32, 38)]), SHIRT[3])])
    s.put(body & s.rect(18, 39, 38, 41), BLUE[1])
    s.put(body & s.rect(29, 39, 38, 41), BLUE[2])
    pocket = {"k": SHIRT[0], "l": SHIRT[4], "m": SHIRT[2], "y": STRAW[3], "w": P.WHITE_HAIR[3]}
    s.stamp([".w..", "llll", "myym", "kkkk"], 30 + dx, 29 + dy, pocket)
    s.stamp(["lllll", "mmyym", "kkkkk"], 30 + dx, 35 + dy, pocket)
    x, y = 24 + hx, 17 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    key = {"a": HAIR[0], "b": HAIR[1], "c": HAIR[2], "d": HAIR[3]}
    P.layer(s, lambda p: p.stamp(CURLS, x - 2, y + 2, key))
    bd = Spr(48)
    bd.stamp(BEARD, x + 1, y + 5 + (1 if b["mouth"] == 2 else 0), key)
    s.put(R.dilate(bd.alpha) & ~s.alpha, INK)
    s.over(bd)
    s.put(s.rect(x + 7, y + 7, x + 9, y + 7 + max(b["mouth"] - 1, 0)), P.MOUTH if b["mouth"] else P.WHITE_HAIR[4])
    P.layer(s, lambda p: p.stamp(HAT, x - 5, y - 5, {"r": SHIRT[1], "a": STRAW[1], "b": STRAW[2], "c": STRAW[3],
            "d": STRAW[4]}))
    P.sleeve(s, [(23 + dx, 30 + dy), (21 + dx, 35 + dy), (26 + dx, 35 + dy)], SHIRT)
    P.hand(s, 27 + dx, 35 + dy, "fist", SKIN)
    return s


FILES = {"npcs/jory.png": lambda: P.sheet(frame)}
