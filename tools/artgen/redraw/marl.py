"""Hesper Marl, ferrykeeper of Lantern Quay: npcs/marl.png and her portrait.

Old, upright and in no hurry: one long straight line of tarred coat under a storm collar, beside a
ferry pole taller than she is. From its brass crook hangs a drowned light, a net float that still
glows teal. Small pinned bun low at the nape, half-moon spectacles she never looks through.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, TEAL, Spr
from redraw import people_kit as P

R = kit.R
SKIN = kit.ramp("4b2342", "83484c", "b87660", "dda27a", "f3cc9c", "ffecc4")
HAIR = kit.ramp("37325a", "6c6c8e", "a0a4b6", "cfd2d0", "f0ecd8")
COAT = kit.ramp("191324", "2e2632", "483c42", "67585a", "978680")
SCARF = kit.ramp("4a1f3a", "88404a", "bf6a5c", "de9478", "f2bf9c")
BRASS = kit.ramp("3a1c2c", "74402c", "a8682c", "d29a44", "eccb7c")
POLE = kit.ramp("2a1830", "4e3440", "7a5850", "a88468")
BOOT = kit.ramp("16182a", "28333e", "42545a", "6c8480")
LIP = kit.hx("b0605a")


# --- portrait --------------------------------------------------------------------------------
def _pole(d):
    """Behind her: the ringed pole, the crook and the glass float, whose glow sits on the panel."""
    s = d.s
    s.put(s.ell(9, 10, 10.5, 11), kit.hx("1f5650"))
    s.put(s.ell(9, 10, 7.6, 8), kit.hx("2b7a70"))
    s.put(s.rect(2, 2, 6, 47), INK)
    s.put(s.rect(3, 2, 3, 47), POLE[1])
    s.put(s.rect(4, 2, 5, 47), POLE[2])
    for y in (36,):
        s.put(s.rect(2, y - 1, 6, y + 3), INK)
        s.put(s.rect(3, y, 5, y + 2), BRASS[2])
        s.put(s.rect(4, y, 5, y), BRASS[4])
    s.stamp(["kaaaaaaakk", "kbbbbbbbak", "kbbkkkkbbk", "kbbk..kbbk"], 2, 2, {"k": INK, "a": BRASS[4], "b": BRASS[3]})
    s.stamp(["..kkkkk..", ".kttTTtk.", "ktTTWWTtk", "ktTWWWTtk", "ktTTWWTtk", "kutTTTTtk", ".kuttttk.", "..kkkkk.."], 5, 6,
            {"k": INK, "u": TEAL[2], "t": TEAL[3], "T": TEAL[4], "W": TEAL[5]})


def _bun(d):
    """Small and tight, low at the nape, one brass pin through it."""
    s = d.s
    d.stamp([".kkk.", "kbaak", "kcbbk", ".kbk.", ".kbk."], 7, 17, {"k": INK, "a": BRASS[4], "b": BRASS[3], "c": BRASS[2]})
    bun = d.h((3.6, 27), (5, 22.6), (9, 21), (13.4, 22.4), (15.6, 27), (13.6, 32), (9, 33.4), (5, 31.6))
    d.shape(bun, HAIR[2], [(d.h((2, 25), (5, 26), (8, 30), (14, 31), (13, 36), (2, 35)), HAIR[1]),
                           (d.h((7, 22), (11, 21), (14, 24), (13, 26.6), (9, 24.6)), HAIR[3])])
    s.put(bun & s.line(*[d.at(*p) for p in ((6, 25), (9, 27), (12, 28.4))]), HAIR[1])


def portrait(talk):
    d = P.Bust(talk, kit.hx("1a3630"))
    s = d.s
    _pole(d)
    _bun(d)
    P.neck(d, SKIN, -1)
    coat = d.b((1, 53), (3, 44), (8, 39.6), (15, 37), (28, 37), (36, 40), (41.6, 45), (43, 53))
    d.shape(coat, COAT[2], [(d.b((0, 54), (1, 42), (9, 38), (12, 43), (12, 54)), COAT[1]),
                            (d.b((31, 38), (37, 40), (44, 47), (44, 54), (37, 54), (36, 45)), COAT[3])])
    # storm collar standing up behind the jaw
    back = d.poly((9, 43), (8, 33), (11, 30.6), (15, 33), (18, 42))
    d.shape(back, COAT[2], [(d.poly((6, 44), (6, 29), (10.4, 29), (12, 44)), COAT[1])])
    face = P.face(d, SKIN, "slim", blush=kit.hx("e08e70"))
    P.hairline(d, face, [
        (d.h((9, 5), (9, 22), (13, 26), (15.6, 24), (16, 19), (18.6, 15.6), (25, 13), (32, 12.6), (36, 13.6), (36, 4)), HAIR[2]),
        (d.h((18, 13), (24, 10), (32, 10), (36, 12), (36, 4), (18, 4)), HAIR[3])])
    # hair combed flat to the nape
    cap = d.h((11, 24), (10.6, 16), (13, 9.6), (18.6, 6), (26, 5), (32, 8), (34.8, 13.8), (29, 12.6), (22.6, 13.6), (18, 17),
            (15.8, 23.4), (14, 26))
    d.shape(cap, HAIR[2], [(d.h((9, 26), (9, 14), (13, 11), (14, 16), (13.6, 27)), HAIR[1]),
                           (d.h((16, 10), (21, 6.6), (27, 5), (33, 8), (35.6, 14), (28, 11.6), (20, 12)), HAIR[3]),
                           (d.h((23, 7.6), (28, 6.6), (32, 9.4), (27, 9.6)), HAIR[4])], None)
    for pts, c in ((((13, 21), (15.4, 15.6), (20, 12)), 1), (((14, 13), (18, 9.4), (23, 8)), 2), (((22, 13), (27, 11),
            (33, 12)), 2)):
        s.put(cap & s.line(*[d.at(*p) for p in pts]), HAIR[c])
    P.ear(d, SKIN)
    # faded scarf, then the open front of the collar
    wrap = d.b((12, 42), (12.6, 36), (15.6, 34), (21, 38), (28, 38.4), (32, 36.4), (34, 40), (31, 44), (23, 46), (15, 45))
    d.shape(wrap, SCARF[2], [(d.b((10, 46), (11, 34), (15, 33), (17, 40), (20, 48)), SCARF[1]),
                             (d.b((24, 40), (31, 37), (35, 38), (32, 42), (26, 43)), SCARF[3])], SCARF[0])
    s.put(wrap & s.line((15, 40), (21, 43), (31, 42)), SCARF[1])
    near = s.poly([(8, 37), (12, 38), (18, 43), (24, 50), (12, 50), (8, 45)])
    far = s.poly([(33, 36), (36, 38), (38, 43), (33, 50), (24, 50), (31, 43)])
    d.shape(near, COAT[3], [(s.poly([(6, 36), (10, 36), (14, 43), (19, 51), (6, 51)]), COAT[2])], COAT[0])
    d.shape(far, COAT[4], [(s.poly([(31, 44), (38, 40), (39, 50), (24, 51)]), COAT[3])], COAT[0])
    for x in (12, 37):
        s.stamp([".kk.", "kabk", "kbck", ".kk."], x, 43, {"k": COAT[0], "a": BRASS[4], "b": BRASS[3], "c": BRASS[2]})
    P.nose(d, SKIN, "long")
    P.eyes(d, SKIN, (kit.hx("5f9a90"), kit.hx("33605f")), "soft", y=19.6)
    if talk:
        P.mouth(d, SKIN, open_="small", x=25, y=31)
    else:                                                          # amused, one corner up
        d.stamp(["......d", "d....k.", ".kkkk..", "..mm..."], 25, 30, {"k": SKIN[0], "d": SKIN[1], "m": LIP})
    P.brows(d, (HAIR[1], HAIR[2]), [(18.6, 18.6), (21, 16.8), (25.4, 16.4), (27.4, 17.8), (25, 18), (21, 18.4)],
            [(31, 16.8), (33.2, 15.4), (35.2, 16.6), (33.2, 17.2)], lift=0.8)
    s.put(face & s.line(d.at(17, 26), d.at(18.6, 25.4)), SKIN[2])
    s.put(face & d.poly((22, 30), (23.4, 29.6), (24, 32.6), (23, 33)), SKIN[2])
    # half-moon spectacles, low: flat top rim, lens below the eye
    rim = {"a": BRASS[4], "b": BRASS[1], "s": SKIN[4], "g": SKIN[5]}
    d.stamp(["aaaaaaaaa", "bggssssgb", ".bgsssgb.", "..bbbbb.."], 19, 25, rim)
    d.stamp(["aaaaa", "bsgsb", ".bbb."], 31, 25, rim)
    d.stamp(["bbb"], 28, 24, rim)
    d.stamp(["bbbb"], 16, 24, rim)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = [".......ccccdd..",
            ".....bccccccdd.",
            "....bbcccccccdd",
            "....bbbcccc....",
            "....bbbcc......",
            "....abb........",
            "B..babb........",
            "bBccbb.........",
            "bcccbb.........",
            "bbbcb..........",
            ".aab..........."]
HAIR_KEY = {"a": HAIR[1], "b": HAIR[2], "c": HAIR[3], "d": HAIR[4], "B": BRASS[3]}
FLOAT = [".kkkkk.", "kttTTtk", "ktTWWTk", "ktTWWTk", "kuttTtk", ".kkkkk."]


def _pole_sprite(s, sway):
    """Ringed pole with the crook to the front, the float swinging under it on a short line."""
    s.put(s.rect(35, 3, 38, 46), INK)
    s.put(s.rect(36, 4, 36, 45), POLE[2])
    s.put(s.rect(37, 4, 37, 45), POLE[3])
    s.stamp(["kkkkkkkk.", "kaaaaaaak", "kbbkkkkbk", "kbbk..kbk"], 35, 2, {"k": INK, "a": BRASS[4], "b": BRASS[3]})
    for y in (16, 34, 44):
        s.put(s.rect(35, y - 1, 38, y + 2), INK)
        s.put(s.rect(36, y, 37, y + 1), BRASS[3])
    s.stamp(FLOAT, 39 + sway, 6, {"k": INK, "u": TEAL[2], "t": TEAL[3], "T": TEAL[4], "W": TEAL[5]})


def _coat(s, dx, dy, lag):
    """One long line from shoulder to ankle, buttoned to the hip, split below."""
    body = s.poly([(18 + dx, 24 + dy), (26 + dx, 24 + dy), (28.6 + dx, 27 + dy), (28, 34), (29.4, 42), (15 - lag, 42),
            (17, 34), (16 + dx, 27 + dy)])
    P.shape(s, body, COAT[2], [
        (s.poly([(12, 24), (18 + dx, 24), (19 + dx, 34), (18 - lag, 43), (10, 43)]), COAT[1]),
        (s.poly([(25 + dx, 23), (34, 23), (34, 43), (26, 43), (25, 34)]), COAT[3]),
        (s.rect(24, 36, 24, 43), COAT[0]), (s.rect(10, 41, 24, 42), COAT[1])])
    for y in (28, 31, 34):
        s.put(s.rect(26 + dx, y + dy, 27 + dx, y + dy), BRASS[3])


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(48)
    talk = kind == "talk"
    # far hand on the pole
    P.sleeve(s, [(27 + dx, 27 + dy), (31, 30 + dy), (35, 27)], COAT, far=True)
    _pole_sprite(s, b["sway"] if not talk else 0)
    P.hand(s, 37, 27, "grip", SKIN)
    P.boots(s, BOOT, (17, 24), top=40)
    _coat(s, dx, dy, b["lag"])
    x, y = 18 + hx, 11 + hy
    # collar standing at the nape, scarf in front of it
    P.layer(s, lambda p: p.stamp(["bb.......", "bbb......", "bbbc...dd", ".bbcccddd", "..bbcccd."], x, y + 8, {"b": COAT[1],
            "c": COAT[2], "d": COAT[3]}))
    P.layer(s, lambda p: p.stamp([".bccccdd", "bbcccddd", ".bbccccd", "..bccc..", "..bcc...", "..bcc...", "..bcc...",
            "..bcc..."], x + 2, y + 9, {"b": SCARF[1], "c": SCARF[2], "d": SCARF[3]}))
    P.head(s, x, y, SKIN, b["mouth"], b["blink"], brow=HAIR[2], lift=b["brow"])
    s.put(s.rect(x + 5, y + 6, x + 7, y + 6) | s.rect(x + 9, y + 6, x + 10, y + 6), BRASS[3])
    P.hair(s, HAIR_ART, x - 4, y - 2, HAIR_KEY)
    # near arm: at rest down the coat; talking, a slow open hand
    pts, pose = ([(18.6 + dx, 27 + dy), (17 + dx, 32 + dy), (18, 36 + dy)], "rest") if not talk else (
        ([(18.6, 27), (19, 33), (25, 33)], "palm"), ([(18.6, 27), (20, 32), (26, 29)], "up"),
        ([(19.6, 27), (20, 33), (27, 31)], "wide"), ([(18.6, 27), (19, 33), (25, 33)], "palm"))[f]
    P.sleeve(s, pts, COAT, tones=(1, 2, 4))
    P.hand(s, int(pts[-1][0]) + (1 if talk else 0), pts[-1][1] + (0 if talk else 1), pose, SKIN)
    return s


# Not wired yet: the fifth biome that brings Marl is on its own branch. When npcs/marl.png exists, add
# FILES = {"npcs/marl.png": lambda: P.sheet(frame)} here and "marl" at the end of P.PORTRAIT_ROWS.
