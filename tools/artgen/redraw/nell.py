"""Nell Tinder, foundry apprentice, eleven: npcs/nell.png and her portrait.

The smallest person in town in the biggest gloves: a blunt orange bob under a steel band with
grown-up welding goggles, a leather overall handed down from someone twice her size, trouser legs
rolled twice, and a spanner as long as her own body.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, STEEL, Spr
from redraw import people_kit as P

R = kit.R
SKIN = P.FAIR
HAIR = kit.ramp("431a32", "87342e", "c75d2c", "ea8b3a", "f8bb62")
APRON = kit.ramp("281c34", "4a3842", "705a54", "98806c", "bda588")
SHIRT = kit.ramp("33203c", "6a4250", "a87468", "d6a888")
GLOVE = kit.ramp("2a1830", "5e3034", "98553a", "c88850", "e6b478")
GLASS = kit.ramp("1c2f4c", "2c5a74", "5a97a4", "aedcd0")
BOOT = kit.ramp("1c1a30", "38303c", "5c4a4c", "84706a")
SOOT = kit.hx("a47a74")
OCT = ((-1, 0), (-.7, -.76), (0, -1), (.7, -.76), (1, 0), (.7, .76), (0, 1), (-.7, .76))   # round goggle cups


# --- portrait --------------------------------------------------------------------------------
def _spanner(d):
    """In front: one huge gauntlet round the shaft of the spanner, its open jaw above."""
    s = d.s
    d.shape(s.rect(40, 24, 43, 40), STEEL[2], [(s.rect(40, 24, 40, 40), STEEL[1]), (s.rect(43, 24, 43, 40), STEEL[3])])
    jaw = s.poly([(37, 13), (39, 11), (40, 11), (40, 17), (41, 18), (43, 18), (44, 17), (44, 11), (45, 11), (46, 13), (46, 20),
        (44, 24), (40, 24), (37, 20)])
    d.shape(jaw, STEEL[2], [(s.rect(37, 10, 38, 20), STEEL[1]), (s.rect(44, 10, 47, 20), STEEL[3]),
        (s.poly([(42, 20), (47, 18), (47, 22), (44, 24)]), STEEL[3])])
    fist = s.blob([(34, 49), (34, 42), (36, 37.6), (41, 36), (46, 37), (50, 42), (49, 50)])
    d.shape(fist, GLOVE[3], [(s.blob([(32, 50), (33, 40), (36, 38), (37, 43), (37, 50)]), GLOVE[2]),
        (s.blob([(39, 36), (44, 35), (49, 39), (44, 39.6)]), GLOVE[4])])
    for y in (40, 43):                                             # curled fingers
        s.put(fist & s.line((38, y + 1), (41, y), (47, y)), GLOVE[1])


def portrait(talk):
    d = P.Bust(talk, kit.hx("4c362e"))
    s = d.s
    # the bob behind the neck: blunt ends at jaw height
    back = d.poly((13, 6), (8.6, 10), (6.4, 17), (5.4, 25), (4, 32.6), (8, 32), (9, 34.6), (13, 33), (14, 35), (20, 34), (20, 8))
    d.shape(back, HAIR[2], [(d.poly((12, 4), (7, 10), (3, 26), (2, 36), (10, 36), (11, 24), (13, 14)), HAIR[1])])
    d.shape(d.poly((31, 12), (36, 16), (37, 25), (37.4, 30.4), (35.6, 29.6), (33, 31), (30, 30)), HAIR[2],
        [(d.poly((35, 14), (40, 14), (40, 34), (35.4, 34)), HAIR[3])])
    P.neck(d, SKIN, -2.4)
    # small shoulders: striped shirt collar, the overall far too wide
    body = d.b((2, 53), (3.4, 43), (9, 38), (17, 36.6), (24, 39), (31, 37), (37, 40), (40.6, 45), (41, 53))
    d.shape(body, SHIRT[2], [(d.b((1, 54), (3, 43), (11, 39), (12, 54)), SHIRT[1]),
        (d.b((31, 39), (38, 42), (42, 48), (41, 54), (33, 54)), SHIRT[3])])
    bib = s.poly([(12, 48), (13, 41), (31, 40), (33, 48)])
    d.shape(bib, APRON[2], [(s.poly([(10, 48), (12, 40), (17, 40), (17, 48)]), APRON[1]),
        (s.poly([(26, 40), (34, 39), (34, 48), (27, 48)]), APRON[3])], APRON[0])
    for pts in ([(8, 36), (12, 36), (17, 44), (13, 45)], [(31, 36), (34, 37), (31, 44), (27, 44)]):
        d.shape(s.poly(pts), APRON[3], [], APRON[0])
        s.put(s.rect(pts[2][0] - 2, 41, pts[2][0] - 1, 42), STEEL[3])
    face = P.face(d, SKIN, "child", blush=kit.hx("ea9470"))
    P.hairline(d, face, [
        (d.poly((8, 6), (7, 30), (12, 32), (16, 29), (16.4, 21), (17.6, 17.4), (21, 18), (22, 16), (26, 17), (27, 15),
            (31, 16.6), (32, 14.6), (35, 17), (36, 6)), HAIR[2]),
        (d.poly((6, 6), (6, 34), (12.4, 34), (13, 22), (15, 12), (12, 6)), HAIR[1]),
        (d.poly((22, 16), (26, 17), (27, 15), (31, 16.6), (32, 14.6), (35, 17), (36, 9), (22, 10)), HAIR[3])])
    lock = d.poly((12, 16), (17.4, 18), (17, 26), (16.4, 31.6), (13.6, 30.4), (11, 32.6), (8.6, 31), (10, 22))
    d.shape(lock, HAIR[2], [(d.poly((14.6, 16), (18, 17), (18, 28), (15, 29)), HAIR[3])], HAIR[0])
    # soot across the cheek
    P.nose(d, SKIN, "button")
    P.eyes(d, SKIN, (kit.hx("5d8f9a"), kit.hx("35566e")), "wide")
    s.put(face & d.poly((20, 28), (24.4, 26.6), (25, 28.4), (22, 30), (20, 30)), SOOT)
    if talk:
        P.mouth(d, SKIN, open_="grin", x=25, y=29.4)
        gap = d.at(28, 30.4)
    else:
        d.stamp(["d.....d", "kkkkkkk", "kwwwwwk", ".kkkkk."], 24.6, 28.6, {"k": SKIN[0], "d": SKIN[1], "w": P.SCLERA})
        gap = d.at(28, 30.6)
    s.put(s.px(gap), P.MOUTH)
    P.brows(d, (HAIR[1], HAIR[1]), *P.BROW_THIN, lift=1, y=0.8)
    # crown of hair, steel band, goggles that are too big
    crown = d.h((8, 14), (9, 8), (15, 4), (23, 3), (30, 4.6), (34, 8), (34.4, 12), (22, 12))
    d.shape(crown, HAIR[2], [(d.h((6, 14), (8, 5), (14, 5), (13, 14)), HAIR[1]),
        (d.h((20, 5), (28, 4), (36, 8), (36, 12), (28, 8)), HAIR[3])])
    band = d.h((7.2, 14.6), (7.6, 11.4), (15, 9.4), (24, 8.4), (35, 8.4), (35, 11.6), (24, 12), (14, 13.4))
    d.shape(band, STEEL[2], [(d.h((5, 12), (13, 11), (13, 19), (5, 19)), STEEL[1])])
    for cx, rx in ((32.6, 4.2), (22.6, 5.6)):
        cup, lens = (d.h(*[(cx + a * r, 8.6 + c * k) for a, c in OCT]) for r, k in ((rx, 5.8), (rx - 2, 3.8)))
        d.shape(cup, STEEL[2], [(d.h((cx - 1, 1), (cx + 8, 1), (cx + 8, 8.6), (cx + 1, 7)), STEEL[4]),
                                (d.h((cx - 8, 9), (cx, 12), (cx + 8, 12), (cx, 17), (cx - 8, 15)), STEEL[1])])
        s.put(R.dilate(lens) & ~lens & cup, INK)
        s.put(lens, GLASS[1])
        s.put(lens & d.h((cx - 1, 3), (cx + 7, 3), (cx + 7, 9), (cx, 8)), GLASS[2])
        s.put(lens & d.h((cx, 5), (cx + 2.2, 5), (cx + 2.2, 7), (cx, 7)), GLASS[3])
    _spanner(d)
    return d.done()


# --- sprite: her own, smaller stamps ---------------------------------------------------------
HEAD = ["..mmsssss..",
        ".mmsssslll.",
        "mmmssslllll",
        "mmsssllllll",
        "mmsssllllll",
        "dmmssslllll",
        ".dmmssslll.",
        "..dmmsss..."]
BOB = ["....bccccdd...",
       "..bbccccccddd.",
       ".bbbccccccccdd",
       ".bbbccccccccdd",
       ".bbbcc........",
       "abbbcc........",
       "abbbcc........",
       "abbbcc........",
       "abbcc.........",
       "abbcb.........",
       "a.bb.........."]
GOGGLES = ["......kkkk.kkk.", "kkkkkkaabbkabbk", "ksssskagGbkagGk", "kkkkkkaggbkaggk", "......kkkk.kkk."]


def _spanner_sprite(s, x, y, deg):
    """Spanner through the fist at (x, y); deg 0 = upright, + leans forward."""
    at = lambda *pts: kit.xform(pts, (x, y), deg)
    shaft = s.poly(at((-1, 4), (-1, -8), (1, -8), (1, 4)))
    jaw = s.poly(at((-3.4, -13.6), (-1.2, -13.6), (-1.2, -10.4), (1.2, -10.4), (1.2, -13.6), (3.4, -13.6), (3.6, -9.6),
        (1.6, -6.8), (-1.6, -6.8), (-3.6, -9.6)))
    m = shaft | jaw | s.poly(at((-2, 3), (2, 3), (2, 5), (-2, 5)))
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, STEEL[3])
    s.put(m & ~R.shift(m, 1, 0), STEEL[2])
    s.put(jaw & ~R.shift(m, -1, 0), STEEL[4])


def _glove(s, x, y, far=False):
    """A gauntlet two sizes too big, cuff towards the elbow."""
    a, b, c = (GLOVE[1], GLOVE[2], GLOVE[2]) if far else (GLOVE[2], GLOVE[3], GLOVE[4])
    s.stamp([".kkkk.", "kbccck", "kbbbck", "kabbbk", "kaabbk", ".kkkk."], x - 3, y - 3, {"k": INK, "a": a, "b": b, "c": c})


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    talk = kind == "talk"
    s = Spr(48)
    fist, lean = ((33 + dx, 36 + dy), 14) if not talk else (((34, 33), 14), ((35, 29), 36), ((37, 30), 10), ((36, 31), 18))[f]
    # rolled trouser legs and boots
    P.boots(s, BOOT, (19, 25), top=40)
    for i, bx in enumerate((19, 25)):
        s.stamp(["kabbbk", "kabbbk", "kkkkkk"], bx - 1, 40, {"k": INK, "a": SHIRT[i], "b": SHIRT[1 + i]})
    _spanner_sprite(s, *fist, lean)
    P.sleeve(s, [(27 + dx, 34 + dy), (30 + dx, 36 + dy), (fist[0] - 2, fist[1] + 1)], SHIRT, far=True, r0=1.8, r1=1.6,
        tones=(1, 2, 3))
    _glove(s, *fist, far=False)
    # overall: a bell of leather
    lag = b["lag"]
    ap = s.blob([(24 + dx, 31 + dy), (20 + dx, 32 + dy), (18.6, 35), (17, 40), (23 + lag, 40.6), (31, 40), (29, 35),
        (28 + dx, 32 + dy)]) & s.rect(0, 0, 47, 39)
    P.shape(s, ap, APRON[2], [(s.poly([(14, 30), (20, 30), (20, 43), (14, 43)]), APRON[1]),
        (s.poly([(27, 30), (33, 30), (33, 43), (28, 43)]), APRON[3]),
                              (s.rect(14, 39, 33, 39), APRON[1])])
    s.stamp(["kkkkk", "kbbbk", "kbbbk", ".kkk."], 23, 35 + dy, {"k": APRON[0], "b": APRON[3]})
    # head
    x, y = 19 + hx, 23 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"], art=HEAD)
    s.put(s.rect(x + 5, y + 6, x + 6, y + 6), SOOT)
    P.layer(s, lambda p: p.stamp(BOB, x - 3, y - 3, {"a": HAIR[1], "b": HAIR[1], "c": HAIR[2], "d": HAIR[3]}))
    s.put(s.rect(x + 3, y + 1, x + 4, y + 1), HAIR[2])                # ragged fringe
    s.put(s.rect(x + 7, y + 1, x + 8, y + 1), HAIR[3])
    s.stamp(GOGGLES, x - 3, y - 4, {"k": INK, "s": STEEL[2], "a": STEEL[2], "b": STEEL[4], "g": GLASS[1], "G": GLASS[3]})
    # near arm
    P.sleeve(s, [(21 + dx, 34 + dy), (18 + dx, 36 + dy), (18, 38 + dy)], SHIRT, r0=2, r1=1.8, tones=(1, 2, 3))
    _glove(s, 18, 38 + dy if not talk else 37)
    return s


FILES = {"npcs/nell.png": lambda: P.sheet(frame)}
