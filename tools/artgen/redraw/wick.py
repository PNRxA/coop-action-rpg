"""Wick Amberly, lamplighter of Lanternrest: npcs/wick.png and his portrait.

A stooped old man under a wide, flat oilskin hat with candle stubs tucked into the band. Big white
walrus moustache and side whiskers on a bare chin (no wizard's beard, no pointed hat), mustard
coat with a turned-up collar, and the lighting pole: a brass crook with a small caged lamp.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.TAN
WHITE = P.WHITE_HAIR
COAT = kit.ramp("33182e", "5e332e", "8e5a2a", "bd8630", "e0b04a", "f7db84")
FELT = kit.ramp("22132a", "3a1f2e", "5c3032", "845036", "b07846", "dca862")
POLE = kit.ramp("2a1830", "4e2c36", "7e4a38", "b07648")
BRASS = kit.ramp("3a1c2c", "74402c", "a8682c", "d29a44", "eccb7c", "fff6bc")
WAX = kit.ramp("8a6a5c", "cdb596", "f1e8c8")
BOOT = kit.ramp("1b1424", "2e2233", "4a3640", "6a5048")


# --- portrait --------------------------------------------------------------------------------
def _pole(d):
    """The crook at the right edge with its caged lamp: the light on his face comes from it."""
    s = d.s
    s.put(s.ell(40, 13, 8.4, 9), kit.hx("6e4a2c"))
    s.put(s.ell(40, 13, 5.6, 6.4), kit.hx("946030"))
    s.put(s.rect(42, 4, 45, 47), INK)
    s.put(s.rect(43, 5, 43, 46), POLE[3])
    s.put(s.rect(44, 5, 44, 46), POLE[2])
    s.stamp(["..kkkkk", ".kaabbk", "kabkkbk", "kakk.kk", "kbk....", ".k....."], 37, 2, {"k": INK, "a": BRASS[4], "b": BRASS[3]})
    lamp = ["..kkk..", ".kabbk.", "kaabbck", "kyoyook", "kywyyok" if d.talk else "kyyyook", "kywwyok", "koywyok", "kaabbck", ".kkkkk."]
    s.stamp(lamp, 35, 7, {"k": INK, "a": BRASS[4], "b": BRASS[3], "c": BRASS[1], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]})


def _fist(d):
    s = d.s
    d.shape(s.poly([(34, 47), (35, 43), (46, 43), (46, 47)]), COAT[3], [(s.rect(30, 45, 47, 47), COAT[2])])
    s.stamp([".kkkkkk.", "kccsssdk", "kdcccdbk", "kccssdbk", "kdcccdbk", "kccssbbk", ".kkkkkk."], 39, 37,
            {"k": INK, "s": SKIN[4], "c": SKIN[3], "d": SKIN[2], "b": SKIN[1]})


def portrait(talk):
    d = P.Bust(talk, kit.hx("54402c"))
    _pole(d)
    P.neck(d, SKIN)
    # round shoulders, scarf-high collar
    coat = d.b((-2, 50), (0, 41), (5, 36), (13, 33.4), (27, 35), (35, 39), (39, 44), (40, 50), (20, 54))
    d.shape(coat, COAT[2], [(d.b((-3, 52), (-1, 38), (5, 33), (9, 35), (6, 42), (6, 52)), COAT[1]),
                            (d.b((29, 37), (35, 38), (41, 44), (41, 52), (31, 52), (32, 44)), COAT[3])])
    # white hair behind the ear
    d.shape(d.h((13, 14), (10, 20), (8, 26), (9.6, 31), (13, 34), (17, 32), (17, 15)), WHITE[2],
            [(d.h((13, 13), (9, 18), (6, 26), (9, 35), (13, 33), (11.6, 26), (13, 18)), WHITE[1])])
    face = P.face(d, SKIN, "old", blush=kit.hx("e08a62"))
    P.ear(d, SKIN)
    collar = d.b((6, 42), (6.6, 36), (10, 34), (14, 38.6), (22, 43), (31, 40.6), (35.6, 41), (35.6, 46), (27, 49), (13, 48))
    d.shape(collar, COAT[3], [(d.b((4, 45), (5, 34), (10, 33), (13, 39), (14, 51), (5, 51)), COAT[2]),
                              (d.b((21, 44.4), (31, 41), (37, 40.4), (36, 43.4), (27, 47)), COAT[4]),
                              (d.b((12, 46.4), (22, 48), (34, 46), (34, 51), (12, 51)), COAT[2])], COAT[0])
    P.nose(d, SKIN, "bulb")
    P.eyes(d, SKIN, (kit.hx("a8683a"), kit.hx("6b3a34")), "soft")
    # side whiskers and the walrus moustache; under it the mouth and a bare chin
    whisk = d.h((14.6, 22), (17.4, 23), (18.2, 27), (20.6, 31), (19, 34), (15, 33.4), (12.6, 29))
    d.s.put(whisk, WHITE[3])
    d.s.put(whisk & d.h((14, 21), (15.8, 26), (17, 31), (19, 36), (12, 35), (11, 27)), WHITE[2])
    if talk:
        P.mouth(d, SKIN, open_="talk", x=25, y=32)
    m = d.h((30.8, 29.4), (25, 28.4), (20.4, 30.6), (18, 33.4), (16.8, 36.4), (19.6, 37.2), (23.4, 34.8), (27, 33.4), (30.8, 32.4),
            (33.6, 33), (36, 35.4), (37.8, 34), (37.4, 31), (34.6, 29.4))
    s = d.s
    s.put(R.dilate(m) & ~m & ~face & ~whisk, INK)
    s.put(R.shift(m, 0, 1) & ~m & (face | whisk), SKIN[1])
    chin = d.h((25, 35), (32, 34), (33, 37), (29, 39.6), (25, 38.6)) & face & ~whisk
    s.put(chin & (s.rgba[..., 0] == SKIN[2][0]), SKIN[3])
    s.put(m, WHITE[4])
    s.put(m & d.h((16, 40), (17, 34), (21, 34.4), (26, 32.6), (31, 31.6), (34, 32.4), (38, 35), (36, 39), (31, 35), (20, 41)), WHITE[3])
    s.put(m & d.h((15, 41), (16.4, 35), (19, 35), (20, 37.6), (19, 41)), WHITE[2])
    P.brows(d, (WHITE[3], WHITE[4]), *P.BROW_THICK, lift=1.6)
    # hat: low crown, three candle stubs in the band, a wide brim that droops behind
    crown = d.h((8.6, 14), (7.4, 9), (10, 5.6), (17, 4), (24, 5), (29.6, 8.6), (32, 13), (20, 15))
    d.shape(crown, FELT[2], [(d.h((6, 14), (6, 4), (13, 3.4), (12.6, 8), (13.4, 16)), FELT[1]),
                             (d.h((18, 3), (28, 4), (34, 10), (34, 14), (27, 13), (24.4, 8)), FELT[3])])
    s.put(crown & d.h((8, 11.6), (20, 12.4), (34, 10.4), (35, 16), (8, 16)), FELT[0])
    wax = {"k": INK, "a": WAX[0], "b": WAX[1], "c": WAX[2], "s": FELT[0]}
    d.stamp(["..s..", ".ksk.", "kbcck", "kabck", "kbbck", "kabck", "kabck", "kabbk", "kabbk"], 14, 3, wax)
    d.stamp([".s..", "kskk", "kbck", "kbck", "kabk", "kabk"], 19, 6, wax)
    brim = d.h((2.6, 20.6), (3.4, 16.4), (8, 13), (18, 12.8), (27, 12), (33, 12.4), (37.6, 14.8), (38.6, 17.4), (35, 17.4), (30, 16.8), (24, 17.2),
               (13, 17.8), (9, 20), (5.6, 23))
    d.shape(brim, FELT[3], [(d.h((1, 25), (2, 13), (9, 11), (13, 14), (12, 21)), FELT[2]),
                            (d.h((4, 25), (9, 17.6), (20, 16.2), (29, 15.4), (35, 16), (40, 18.6), (34, 21), (20, 21)), FELT[1]),
                            (d.h((26, 11), (33, 10), (39, 14.6), (36, 15.6), (31, 13.8)), FELT[4])])
    _fist(d)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAT = [".......w............",
       "....aacwbb.ccw......",
       "...aabcwbbccbwdd....",
       "...aabcwbbccbwddd...",
       "...kkkkkkkkkkkkkk...",
       "..bbbbbccccccccddddd",
       ".bbbbbbcccccccccddd.",
       "abbbaaaaaaaaaaaaa...",
       "abb.................",
       "aa.................."]
HAT_KEY = {"k": FELT[0], "a": FELT[1], "b": FELT[2], "c": FELT[3], "d": FELT[4], "w": WAX[2]}
FACE = ["hhmmmmmmmm.",
        "hhmmmssssl.",
        "hhmssssllll",
        "ghdmsssllll",
        "ghdmsssllLL",
        "ghhmsssllLL",
        "ghhhmsssllL",
        ".ghhhmssll.",
        "..ghhmmss..",
        "....mmmm..."]
STACHE = ["...wwwwww", ".wwwWWWWWw", "wwwWWw.wWW", "ww......ww"]
FLAME = [["oyo", "ywy", "ywy"], ["yoo", "ywy", "wwy"], ["ooy", "yyw", "ywy"], ["oyo", "yyy", "wwy"]]


def _pole_sprite(s, f, sway):
    s.put(s.rect(9, 6, 12, 46), INK)
    s.put(s.rect(10, 7, 10, 45), POLE[3])
    s.put(s.rect(11, 7, 11, 45), POLE[1])
    s.stamp([".kkkkk.", "kbaaabk", "kbkkkak", "kbkkkbk"], 9, 2, {"k": INK, "a": BRASS[4], "b": BRASS[3]})
    x = 12 + sway
    s.stamp([".kkk.", "kbabk", "k...k", "k...k", "k...k", "kbbck", ".kkk."], x, 6,
            {"k": INK, "a": BRASS[4], "b": BRASS[3], "c": BRASS[1]})
    s.stamp(FLAME[f], x + 1, 8, {"o": EMBER[3], "y": EMBER[4], "w": EMBER[5]})


def _coat(s, dx, dy, lag):
    """Stooped, knee-long coat, open at the front, with the satchel of wicks on his hip."""
    body = s.blob([(24 + dx, 25 + dy), (19 + dx, 26 + dy), (16 + dx, 30 + dy), (16, 36), (15 + lag, 41), (22 + lag, 42),
                   (30 + lag, 41), (30, 36), (31.4 + dx, 31 + dy), (29.4 + dx, 26.4 + dy)])
    P.shape(s, body, COAT[2], [
        (s.blob([(12 + dx, 26 + dy), (18 + dx, 26 + dy), (18.6 + dx, 32 + dy), (19.6, 38), (19 + lag, 44), (12, 44)]), COAT[1]),
        (s.blob([(25 + dx, 27 + dy), (30 + dx, 25 + dy), (34, 32), (33, 44), (26 + lag, 44), (26, 36)]), COAT[3]),
        (s.poly([(24, 34), (25.4, 34), (25.4 + lag, 43), (23.4 + lag, 43)]), COAT[0]),
        (s.rect(0, 41, 47, 42), COAT[1])])
    s.stamp([".kkkkkk.", "kccccddk", "kbcccckk", "kbbyybbk", "kabbbbbk", ".kkkkkk."], 25 + lag, 34 + dy,
            {"k": INK, "a": FELT[1], "b": FELT[2], "c": FELT[3], "d": FELT[4], "y": BRASS[3]})


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    far, pose, elbow = ((33 + dx, 36 + dy), "rest", (32, 33)) if not talk else (
        ((36, 34), "palm", (33, 36)), ((37, 28), "up", (34, 34)), ((39, 31), "wide", (34, 35)), ((37, 35), "palm", (33, 36)))[f]
    P.sleeve(s, [(28 + dx, 30 + dy), elbow, far], COAT, far=True)
    P.hand(s, *far, pose, SKIN)
    P.boots(s, BOOT, (19, 25), top=40)
    _coat(s, dx, dy, b["lag"])
    _pole_sprite(s, f, b["sway"] if not talk else 0)
    x, y = 20 + hx, 17 + hy
    key = {"g": WHITE[1], "h": WHITE[2], "w": WHITE[3], "W": WHITE[4], "d": SKIN[1], "m": SKIN[2], "s": SKIN[3], "l": SKIN[4], "L": SKIN[4]}
    P.layer(s, lambda p: p.stamp(["cccccccc", "bccccccccd", ".bccccccdd"], x, y + 9, {"b": COAT[2], "c": COAT[3], "d": COAT[4]}))
    P.layer(s, lambda p: p.stamp(FACE, x, y, key))
    eyes = [(x + 6, y + 4), (x + 9, y + 4)]
    s.put(s.px(*eyes), SKIN[1] if b["blink"] else INK)
    s.put(s.px(*[(a, c - 1) for a, c in eyes]), SKIN[3] if b["blink"] else INK)
    s.put(s.rect(x + 5, y + 1 - b["brow"], x + 7, y + 1 - b["brow"]) | s.rect(x + 9, y + 1 - b["brow"], x + 10, y + 1 - b["brow"]), WHITE[4])
    if b["mouth"]:
        s.put(s.rect(x + 7, y + 8, x + 8, y + 7 + b["mouth"]), P.MOUTH)
    st = Spr(48)
    st.stamp(STACHE, x + 1, y + 5, key)
    s.put(R.shift(st.alpha, 0, 1) & ~st.alpha & s.rect(x + 3, y, x + 11, y + 9), SKIN[1])
    s.put(R.dilate(st.alpha) & ~s.alpha, INK)
    s.over(st)
    P.layer(s, lambda p: p.stamp(HAT, x - 5, y - 7, HAT_KEY))
    P.sleeve(s, [(20 + dx, 29.5 + dy), (17 + dx, 34 + dy), (13.5, 33)], COAT)
    P.hand(s, 11, 33, "grip", SKIN)
    return s


FILES = {"npcs/wick.png": lambda: P.sheet(frame)}
