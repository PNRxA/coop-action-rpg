"""Edda Trice, the last rigger: npcs/edda.png and the portrait.

Small, wiry, sixty, and never wrong about a vertical: a coil of line as big as the whole torso slung over
the shoulder, and a pewter bob on a cord held out at arm's length. Everything else moves; the bob does not.
Cropped silver hair, a pencil stub behind the ear, one eyebrow that never comes down.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw import people_kit as P
from redraw.dusk_kit import BLOOD, LINE, PEWTER

R = kit.R
SKIN = kit.ramp("40203e", "77414a", "aa6a5a", "d2976f", "ecc296", "fde4bc")
HAIR = kit.ramp("322c50", "625e84", "9793ac", "cac6cc", "f0ebe2")
VEST = kit.ramp("15132c", "272a4c", "3d446e", "5c678e", "8a94ae")       # slate-blue waistcoat
SHIRT = kit.ramp("2c2038", "5a4a62", "8c7a88", "bcaaa8", "e2d4c4")
TROUSER = kit.ramp("1c1428", "38283e", "58425a", "7c6076")
BOOT = kit.ramp("17131f", "322a38", "54464e", "7e6c6a")
CORD = LINE
SCARF = BLOOD
PENCIL = kit.hx("a8465a")


# --- portrait --------------------------------------------------------------------------------
def _coil(d):
    """Six turns of line over the near shoulder, cut by the frame, two frappings of red thread."""
    s = d.s
    m = s.blob([(-2, 52), (-1, 42), (3, 36.6), (8, 34.4), (13, 36.4), (17, 43), (19.6, 52)])
    inner = s.blob([(6.4, 53), (6.6, 47), (9, 45), (11.6, 48), (12.4, 53)])
    ring = m & ~inner
    d.shape(ring, CORD[3], [], INK)
    for k, c in ((1.6, 1), (3.4, 4), (5.2, 1), (7.0, 4)):               # the turns follow the bend
        lane = s.blob([(-2 + k, 53), (-1 + k, 43), (3 + k * 0.7, 37 + k), (8, 34.6 + k), (13 - k * 0.6, 37 + k), (17 - k, 44), (19.4 - k, 53)])
        s.put(ring & lane & ~R.erode(lane), CORD[c])
    s.put(ring & s.blob([(-3, 53), (-2, 40), (3, 36), (3.6, 44), (2.6, 53)]) & (s.rgba[..., 0] == CORD[3][0]), CORD[2])
    for a, b in (((3, 35), (6, 45)), ((13.6, 36), (10.6, 46))):
        band = s.limb([a, b], 0.9) & ring
        s.put(R.dilate(band) & ~band & ring, CORD[0])
        s.put(band, BLOOD[3])
        s.put(band & ~R.shift(band, -1, 0), BLOOD[4])


def _bob(d):
    """In front, at the lit side: a fist, a cord, the lead. It hangs by the frame, whatever the head does."""
    s = d.s
    s.put(s.rect(40, 27, 42, 32), INK)
    s.put(s.rect(41, 27, 41, 32), CORD[4])
    m = s.poly([(39.4, 32), (43.6, 32), (46, 35), (45.4, 38.4), (42.2, 45.6), (40.8, 45.6), (37.6, 38.4), (37, 35)])
    d.shape(m, PEWTER[2], [(s.poly([(36, 32), (39.6, 32), (39.6, 46), (36, 40)]), PEWTER[1]),
                           (s.poly([(42, 31), (47, 31), (47, 38), (42.6, 45)]), PEWTER[3]),
                           (s.rect(42, 32, 45, 34), PEWTER[4])])
    s.put(m & s.rect(36, 36, 47, 36), BLOOD[3])
    fist = s.blob([(36.6, 24), (37.4, 19.6), (41, 18), (45, 19.4), (46.4, 23), (45, 27), (40.4, 28), (37.4, 27)])
    d.shape(fist, SKIN[3], [(s.blob([(35, 22), (38.4, 21), (39, 28), (35, 29)]), SKIN[2]),
                            (s.blob([(41, 17), (47, 18), (46.6, 21.6), (41.6, 20.4)]), SKIN[4])])
    for y in (22, 25):
        s.put(fist & s.line((40, y), (45, y)), SKIN[1])


def portrait(talk):
    d = P.Bust(talk, kit.hx("4a2c50"))
    s = d.s
    P.neck(d, SKIN, -2)
    shirt = d.b((4, 53), (5, 43), (10, 39), (17, 37), (27, 37.4), (34, 40.4), (38, 45), (39, 53))
    d.shape(shirt, SHIRT[3], [(d.b((2, 54), (3, 42), (10, 38), (14, 44), (13, 54)), SHIRT[2]),
                              (d.b((30, 38), (36, 41), (40, 47), (40, 54), (34, 54)), SHIRT[4])])
    vest = s.poly([(11, 40), (16, 38), (23, 48), (30, 38.6), (34, 41), (35, 48), (10, 48)])
    d.shape(vest, VEST[2], [(s.poly([(9, 38), (15, 38), (18, 48), (9, 48)]), VEST[1]),
                            (s.poly([(29, 39), (36, 40), (36, 48), (27, 48)]), VEST[3])], VEST[0])
    knot = d.b((14.6, 38), (16, 35.6), (22, 39), (28, 36.4), (30, 38.6), (26, 42), (23, 43.4), (18, 42))
    d.shape(knot, SCARF[3], [(d.b((13, 38), (16, 35), (19, 41), (17, 43)), SCARF[2]), (d.b((24, 39), (29, 36), (31, 39), (26, 41)), SCARF[4])],
            SCARF[0])
    # the crop behind the face
    back = d.h((10.4, 24), (9.4, 16), (11.4, 9), (17, 5), (25, 3.6), (32, 5.4), (35.6, 10), (34, 14), (20, 14), (16, 26), (12.6, 28))
    d.shape(back, HAIR[2], [(d.h((8, 28), (8, 12), (12, 8), (13.4, 16), (14, 29)), HAIR[1])])
    face = P.face(d, SKIN, "slim", blush=kit.hx("d88a70"))
    P.hairline(d, face, [
        (d.h((9, 4), (9, 26), (13, 28), (15.4, 26), (15.4, 18), (17.4, 12), (22, 10.4), (24, 12), (28, 10.6), (31, 11.8), (34, 10.6), (37, 13), (37, 2)), HAIR[2]),
        (d.h((18, 12), (23, 9), (29, 9), (33, 9), (37, 12), (37, 2), (18, 2)), HAIR[3])])
    top = d.h((12, 14), (12.6, 9), (16.4, 5.4), (20, 5.4), (21.6, 2.6), (25.4, 3.8), (29, 2.4), (31, 4.8), (34.4, 5.4), (35.8, 10), (33, 11.6),
              (28, 9.8), (23, 10.8), (17.6, 12.4))
    d.shape(top, HAIR[3], [(d.h((10, 14), (12, 7), (17, 5), (17, 10), (14.6, 15)), HAIR[2]),
                           (d.h((22, 5), (28, 3.4), (34, 6), (34.6, 8.6), (28, 6.8), (23, 8)), HAIR[4])], None)
    for a, b in (((19, 12), (22, 7)), ((26, 10), (28, 6))):                  # tufts, cut with the wrong shears
        s.put(top & s.line(d.at(*a), d.at(*b)), HAIR[2])
    P.ear(d, SKIN)
    pencil = d.poly((7, 14.6), (8.2, 13), (18.4, 17.6), (17.6, 19.2))
    d.shape(pencil, PENCIL, [(d.poly((7, 12), (19, 17), (19, 18), (7, 13.8)), kit.hx("d27a80"))])
    s.put(pencil & d.poly((6, 12), (9.6, 13), (9, 16), (6, 15)), CORD[4])
    P.nose(d, SKIN, "long")
    P.eyes(d, SKIN, (kit.hx("7d86a8"), kit.hx("454a74")), "stern", y=20.2)
    # the eyebrow: the near one is up, and stays up
    up = -0.8 if talk else 0
    for pts in ([(17.4, 17.6 + up), (19.6, 14.4 + up), (24.4, 13.6 + up), (27.8, 16 + up), (26.6, 17.2 + up), (23.6, 15.8 + up), (20.4, 16.8 + up)],
                [(30.8, 19.6), (33.8, 18), (35.6, 18.6), (34.6, 19.8), (32, 20.6)]):
        m = d.h(*pts)
        s.put(m, HAIR[1])
        s.put(m & ~R.shift(m, 0, -1), HAIR[0])
    if talk:
        P.mouth(d, SKIN, open_="small", x=25, y=31)
    else:
        P.mouth(d, SKIN, shut="smirk", x=25, y=30)
    s.put(face & s.line(d.at(17, 26.4), d.at(19, 25.6)), SKIN[2])            # lines of squinting along edges
    s.put(face & s.line(d.at(17, 24.4), d.at(18.4, 24.2)), SKIN[2])
    s.put(face & d.poly((21.6, 29.6), (23, 29), (23.8, 32.4), (22.6, 33)), SKIN[2])
    _coil(d)
    _bob(d)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HAIR_ART = ["....cd.dd.d..",
            "...cccccddddd",
            "..bbccccccddd",
            "..bbccc.c....",
            "..bbcc.......",
            "..bbc........",
            "..bb.........",
            "...b........."]
HAIR_KEY = {"a": HAIR[1], "b": HAIR[1], "c": HAIR[2], "d": HAIR[3]}


def _coil_sprite(s, dx, dy):
    """The coil: a ring from the shoulder to the hip, turns drawn as lanes, tied twice."""
    cx, cy = 20.5 + dx, 32.6 + dy
    outer = s.ell(cx, cy, 7.4, 8.4)
    ring = outer & ~s.ell(cx + 0.4, cy + 0.6, 3.0, 4.0)
    s.put((R.dilate(outer) & ~outer) | (R.dilate(~ring) & outer & ~ring), INK)
    s.put(ring, CORD[4])
    s.put(ring & ~s.ell(cx + 1.4, cy - 1.4, 7.4, 8.4), CORD[3])
    s.put(ring & s.ell(cx + 0.2, cy + 0.2, 6.4, 7.4) & ~s.ell(cx + 0.2, cy + 0.2, 5.4, 6.4), CORD[2])
    s.put(ring & s.ell(cx + 0.2, cy + 0.2, 4.4, 5.4) & ~s.ell(cx + 0.3, cy + 0.4, 3.6, 4.6), CORD[2])
    for y in (-7, 5):
        m = s.rect(int(cx) - 1, int(cy + y) - 1, int(cx) + 1, int(cy + y) + 3) & ring
        s.put(m, BLOOD[3])


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    talk = kind == "talk"
    s = Spr(48)
    P.boots(s, BOOT, (18, 25), top=36, trousers=TROUSER)
    # far arm, stretched out; the cord falls from the fist and the bob keeps still
    fist = (35, 25) if not talk else ((35, 25), (35, 23), (36, 21), (35, 23))[f]
    drop = 34 if not talk else (34, 34, 33, 34)[f]
    P.sleeve(s, [(26 + dx, 27 + dy), (30, 27 + dy), (fist[0] - 2, fist[1] + 1)], SHIRT, far=True, r0=2.1, r1=1.6)
    s.put(s.rect(fist[0] - 1, fist[1], fist[0] + 1, drop), INK)
    s.put(s.rect(fist[0], fist[1], fist[0], drop), CORD[4])
    lead = s.poly([(fist[0] - 1, drop), (fist[0] + 2, drop), (fist[0] + 3.4, drop + 2), (fist[0] + 3, drop + 4), (fist[0] + 1, drop + 9),
                   (fist[0], drop + 9), (fist[0] - 2, drop + 4), (fist[0] - 2.4, drop + 2)])
    P.shape(s, lead, PEWTER[2], [(s.rect(0, 0, fist[0] - 1, 47), PEWTER[1]), (s.rect(fist[0] + 1, 0, 47, 47), PEWTER[3]),
                                 (s.rect(fist[0], drop, 47, drop + 1), PEWTER[4])])
    s.put(lead & s.rect(0, drop + 3, 47, drop + 3), BLOOD[3])
    P.hand(s, *fist, "fist", SKIN)
    # body: waistcoat over rolled shirt
    body = s.poly([(19 + dx, 25 + dy), (27 + dx, 25 + dy), (28.6 + dx, 28 + dy), (28, 38), (18, 38), (17.4 + dx, 28 + dy)])
    P.shape(s, body, VEST[2], [(s.poly([(14, 24), (20 + dx, 24), (21, 39), (14, 39)]), VEST[1]),
                               (s.poly([(26 + dx, 24), (31, 24), (31, 39), (26, 39)]), VEST[3])])
    s.put(s.rect(18, 36, 28, 37) & body, TROUSER[0])
    s.put(s.rect(25, 36, 26, 37), PEWTER[4])
    P.layer(s, lambda p: p.stamp([".bcccd.", "bbcccdd", ".abbcc.", "...bb.."], 20 + dx, 23 + dy, {"a": SCARF[1], "b": SCARF[2], "c": SCARF[3], "d": SCARF[4]}))
    _coil_sprite(s, dx, dy)
    x, y = 19 + hx, 14 + hy
    P.head(s, x, y, SKIN, b["mouth"], b["blink"])
    s.put(s.px((x + 9, y + 3), (x + 10, y + 3)), HAIR[1])                    # the low brow, the high one
    s.put(s.px((x + 6, y + 2), (x + 7, y + 1), (x + 8, y + 1)), HAIR[1])
    P.hair(s, HAIR_ART, x - 2, y - 3, HAIR_KEY)
    s.stamp(["ww....", "krrr..", "..rrrr"], x - 1, y + 2, {"w": CORD[4], "k": INK, "r": PENCIL})
    # near arm: thumb hooked in the coil; talking, it draws a true horizontal in the air
    if not talk:
        P.sleeve(s, [(20 + dx, 28 + dy), (15.6 + dx, 31 + dy), (17 + dx, 35 + dy)], SHIRT, r0=2.1, r1=1.6, tones=(1, 2, 3))
        P.hand(s, 18 + dx, 35 + dy, "rest", SKIN)
    else:
        pts, pose = (([(20, 28), (20, 33), (25, 33)], "palm"), ([(20, 28), (21, 33), (27, 32)], "palm"), ([(21, 28), (22, 33), (29, 32)], "palm"),
                     ([(20, 28), (21, 33), (27, 32)], "palm"))[f]
        P.sleeve(s, pts, SHIRT, r0=2.1, r1=1.6, tones=(1, 2, 3))
        P.hand(s, int(pts[-1][0]) + 1, pts[-1][1], pose, SKIN)
    return s


FILES = {"npcs/edda.png": lambda: P.sheet(frame)}
