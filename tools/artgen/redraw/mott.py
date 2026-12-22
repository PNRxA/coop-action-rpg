"""Mott, the Jarkeeper: npcs/mott.png (48x64 cells) and his portrait.

He walks on lashed wooden stilts above the damp and keeps small lights in jars, each one asleep.
Tall, narrow and gentle: a very long bone-pale face with sunken teal eyes, a dented stovepipe hat
that leans, with a moth resting on its brim, a long slate coat, thin arms with big careful hands.
Soles of the stilts on row 61. The jars on his belt brighten one after another.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, TEAL, Spr
from redraw import people_kit as P

R = kit.R
CELL = (48, 64)
PALE = kit.ramp("2c2446", "5c5676", "9896a4", "ccccbc", "e9e8d2", "fafae6")
COAT = kit.ramp("15142e", "222a4a", "324464", "4a6480", "7090a2")
FELT = kit.ramp("17132c", "2a2744", "403e60", "5e6080", "8488a0")
WOOD = kit.ramp("2a1830", "553034", "885038", "ba8048")
ROPE = kit.ramp("5a4048", "a48a6c", "d8c496")
MOTH = kit.ramp("4e4060", "a08a94", "dccab4")
BOOT = kit.ramp("1b1428", "302640", "4c4058", "6a5a6c")
# the lights: (rim, glow, core)
LIGHTS = ((EMBER[2], EMBER[3], EMBER[4]), (TEAL[2], TEAL[3], TEAL[4]), tuple(kit.ramp("3c7040", "78b050", "c4e884")),
          tuple(kit.ramp("8c7480", "d0b890", "fbf0c8")))


# --- portrait --------------------------------------------------------------------------------
def _face(d):
    """Longer than anyone's: hollow cheek, sunken sockets, the jar's teal light on the lit side."""
    s, dy = d.s, 1.0 if d.talk else 0
    face = d.h((14.6, 12), (14, 20), (15, 27), (17.4, 33), (20.6, 39 + dy), (25, 41.8 + dy), (29.6, 41 + dy), (32.4, 36.4),
            (34, 29), (34.6, 21), (34, 12))
    d.shape(face, PALE[3], [
        (d.h((11, 10), (11, 30), (17, 42), (24, 44), (20.6, 36), (17.6, 27), (18.2, 20), (20, 10)), PALE[2]),
        (d.h((11, 8), (11, 17), (24, 17), (37, 16), (37, 8)), PALE[2]),
        (d.h((19, 25), (23, 25), (28, 27), (25.6, 29.4), (21, 29)), PALE[4]),                      # cheekbone
        (d.h((17, 29), (21, 30.6), (24.6, 31.6), (23.6, 35), (24, 39), (20, 38)), PALE[2]),        # hollow under it
        (d.h((23.6, 38 + dy), (28, 37.4 + dy), (30.6, 38 + dy), (28.4, 40.4 + dy), (25, 40.4 + dy)), PALE[4])])
    # teal light from the jar: two flat planes, cut hard
    s.put(face & d.poly((30.4, 43), (29.4, 38), (31.6, 33), (31.4, 28.6), (36, 27), (37, 43)), kit.hx("86c8b4"))
    s.put(face & d.poly((32.2, 40), (32, 35), (33, 30), (37, 29), (37, 40)), kit.hx("b8ecd0"))
    return face


def _jar(d):
    """The jar at the lower right, held up from below; its light leaves two rings on the panel."""
    s = d.s
    d.shape(s.rect(38, 27, 45, 29), FELT[3], [(s.rect(38, 27, 45, 27), FELT[4]), (s.rect(38, 27, 39, 29), FELT[1])])
    glass = s.blob([(39, 31), (37, 33), (37, 42), (39, 45), (45, 45), (47, 42), (47, 33), (45, 31)])
    d.shape(glass, TEAL[2], [(s.ell(42, 38, 4.4, 5), TEAL[3]), (s.ell(42, 38.4, 2.9, 3.4), TEAL[4]),
            (s.rect(41, 37, 42, 39), TEAL[5]),
                             (s.rect(38, 33, 38, 36), TEAL[4])])
    # the hand that cups it from below: thumb up the side, two long fingers round the front
    s.stamp([".kk.........", "kcdk........", "kcdtk.......", "kcddk..kkk..", "kcddkkkdddkk", "kbcddddkkkdd", "kbccdddddkkk",
            "kbbccccccddd", ".kbbbccccccc"],
            34, 38, {"k": INK, "b": PALE[2], "c": PALE[3], "d": PALE[4], "t": kit.hx("b8ecd0")})


def _hat(d):
    """Stovepipe cut by the frame: it leans back, is dented in front, and has a moth on the brim."""
    s = d.s
    crown = d.poly((12, 13), (10.4, 4), (8, -5), (32, -8), (31.4, -1), (29.6, 2.4), (31.6, 6), (32.6, 12))
    d.shape(crown, FELT[2], [(d.poly((6, 14), (4, -8), (14, -8), (15.6, 4), (17, 14)), FELT[1]),
                             (d.poly((25, 12), (24, 4), (26, -8), (36, -8), (36, 12)), FELT[3])])
    s.put(crown & d.poly((26, 2), (33, 0), (33, 4), (28, 4)), FELT[1])
    band = crown & d.h((8, 6.6), (20, 7.4), (35, 5.4), (36, 14), (8, 15))
    s.put(band, TEAL[2])
    s.put(band & d.poly((24, 0), (40, 0), (40, 16), (25, 16)), TEAL[3])
    s.put(band & d.poly((0, 0), (15.6, 0), (16.6, 16), (0, 16)), TEAL[1])
    s.put(crown & R.dilate(band) & ~band, FELT[0])
    brim = d.h((4.6, 17.6), (6, 14.4), (12, 13), (22, 12.6), (32, 11), (38, 9.6), (40, 11.4), (36, 14.4), (28, 16.2),
            (17, 17.4), (9, 18.6))
    d.shape(brim, FELT[3], [(d.h((2, 20), (4, 12), (12, 11), (14, 14.6), (12, 20)), FELT[2]),
                            (d.h((4, 21), (12, 16.6), (24, 15.2), (34, 12.6), (42, 11.4), (38, 18), (20, 21)), FELT[1]),
                            (d.h((28, 11), (38, 8), (41, 10.4), (36, 12), (29, 13)), FELT[4])])
    d.stamp(["kkk..k.k..kkk", "kcckk.k.kkcck", "kbccckakcccbk", ".kbcccaccccbk", "..kbbcaccbbk.", "..kccbabcck..",
            "..kbck.kcbk..", "...kk...kk..."], 14, 4,
            {"k": INK, "a": MOTH[0], "b": MOTH[1], "c": MOTH[2]})


def portrait(talk):
    d = P.Bust(talk, kit.hx("1f2f3c"), tilt=-2.0)
    s = d.s
    s.put(s.ell(41, 36, 15, 15), kit.hx("214650"))
    s.put(s.ell(41, 36, 10.6, 11), kit.hx("2a6464"))
    P.neck(d, PALE, -1)
    body = d.b((-2, 52), (0, 44), (6, 39), (14, 37), (30, 41), (36, 45), (38, 52))
    d.shape(body, COAT[2], [(d.b((-3, 52), (-2, 42), (6, 37), (10, 40), (8, 52)), COAT[1]),
            (d.b((30, 40), (40, 46), (40, 52), (30, 52)), COAT[3])])
    # lank hair behind the ear
    d.shape(d.poly((13, 14), (10, 18), (9, 27), (9.6, 34), (8, 38), (12, 37), (13, 40), (17, 36), (17, 14)), FELT[3],
            [(d.poly((12, 12), (8, 18), (7, 40), (11.6, 39), (12, 28), (13.6, 18)), FELT[2])])
    _face(d)
    P.ear(d, PALE, 13)
    # standing collar, open in front of the long chin
    d.shape(d.b((5, 50), (6, 41), (9, 35), (13, 37), (18, 43), (24, 48), (24, 52)), COAT[3],
            [(d.b((3, 50), (4, 38), (9, 34), (11.6, 40), (15, 50)), COAT[2]),
                    (d.poly((9, 34), (12, 35), (18, 42), (25, 48), (22, 48), (15, 42)), COAT[4])], COAT[0])
    # sunken sockets, then the eyes
    s.put(d.h((17.6, 21), (20.6, 18.6), (25.4, 18.8), (28, 21.6), (26, 25.4), (21, 25.6)), PALE[2])
    s.put(d.h((30.6, 21), (33, 18.8), (34.6, 20), (34.4, 25), (31.6, 25)), PALE[2])
    P.nose(d, PALE, "long")
    P.eyes(d, PALE, (TEAL[3], TEAL[2]), "wide" if talk else "soft", white=kit.hx("cfeee0"))
    d.stamp(["mm...mm", ".mmmmm."], 19, 25, {"m": PALE[1]})
    P.mouth(d, PALE, "grim", "small", 25, 33)
    P.brows(d, (PALE[1], PALE[1]), [(18, 20.4), (21, 18.4), (26, 15.8), (27.6, 16.6), (24, 18.6), (20, 20.4)],
            [(31, 16.4), (32.4, 16), (35, 18.6), (34.6, 19.6), (32.6, 18)], lift=1.0)
    _hat(d)
    _jar(d)
    return d.done()


# --- sprite ----------------------------------------------------------------------------------
HEAD = ["..mmmmmmm..",
        ".mmmmmssss.",
        "mmmmsssslll",
        "mmmaassaass",
        "mmsaassaass",
        "mmsssslllss",
        "ddmsslllLLs",
        ".dmmssllLL.",
        ".ddmmsslll.",
        "..dmmsslll.",
        "..dmmsslls.",
        "...dmmsss..",
        "....dmms..."]
HAIR = ["bb..", "bbc.", "abc.", "abc.", "abb.", "ab..", "ab..", "a..."]
HAT = ["...bbcccdddd......",
       "...bbccccddd......",
       "...bbbcccddd......",
       "....bbccccaa......",
       "....bbcccddd......",
       "....bbccccddd.....",
       "....uutttTTTT.....",
       "....uutttTTTT.....",
       ".bbbbcccccccdddddd",
       "bbbaaaaaaaaaaadd..",
       "bb................"]
MOTH_ART = ["MM.a.MM", ".MMaMM.", ".mM.Mm."]
FINGER = [".kk...", "ksk...", "kskkk.", "kslssk", "kmsssk", ".kkkk."]
BIGHAND = {"hang": ["kkkkk", "ksslk", "ksslk", "kmslk", "kmksk", ".k.k."],
        "tap": [".kkkk.", "kmsslk", "kmsslk", "kskslk", ".kkkk."]}


def _belt_jar(s, x, y, light, bright):
    """A 2x5 jar with an ink ring; the one that is awake shows its core."""
    rim, glow, core = light
    s.put(s.rect(x - 1, y - 1, x + 2, y + 5), INK)
    s.put(s.rect(x, y, x + 1, y), FELT[4])
    s.put(s.rect(x, y + 1, x + 1, y + 4), glow if bright else rim)
    s.put(s.rect(x, y + 2, x + 1, y + 3), core if bright else glow)


def _held_jar(s, x, y, bright):
    """The jar he is looking at, resting on the open hand at (x, y)."""
    art = [".kkkkk.", "kfFFFFk", ".kkkkk.", "krggggk", "kggccgk", "kggccgk", "krgggrk", ".kkkkk."]
    s.stamp(art, x - 2, y - 8, {"k": INK, "f": FELT[2], "F": FELT[4], "r": TEAL[2], "g": TEAL[3],
            "c": TEAL[5] if bright else TEAL[4]})


def _stilt(s, x, near):
    """A long pole with a foot-block near the top, and his boot standing on the block."""
    a, b, c = (WOOD[3], WOOD[2], BOOT[1:4]) if near else (WOOD[2], WOOD[1], BOOT[0:3])
    P.shape(s, s.rect(x, 44, x + 1, 61), b, [(s.rect(x + 1, 44, x + 1, 59), a), (s.rect(x, 60, x + 1, 61), WOOD[int(near)])])
    P.shape(s, s.rect(x, 48, x + 4, 48), b, [(s.rect(x + 1, 48, x + 4, 48), a)])
    P.shape(s, s.rect(x, 42, x + 2, 46) | s.rect(x, 45, x + 4, 46), c[1],
            [(s.rect(x, 42, x, 46), c[0]), (s.rect(x + 2, 45, x + 4, 45), c[2])])
    r0, r1 = (ROPE[1], ROPE[0]) if near else (ROPE[0], WOOD[0])
    for y in (50, 53):                                        # two rope lashings
        s.put(s.rect(x - 1, y, x + 2, y), r0)
        s.put(s.rect(x, y + 1, x + 1, y + 1), r1)


def frame(kind, f):
    b = P.beat(kind, f)
    (dx, dy), (hx, hy) = b["body"], b["head"]
    s = Spr(*CELL)
    talk = kind == "talk"
    skin = {"k": INK, "d": PALE[1], "m": PALE[2], "s": PALE[3], "l": PALE[4], "L": PALE[4], "a": PALE[1]}
    _stilt(s, 25, False)
    _stilt(s, 17, True)
    # far arm: hangs long; talking it lifts a jar to his eyes
    if talk:
        x, y = ((36, 35), (37, 29), (37, 28), (36, 33))[f]
        P.sleeve(s, [(26 + dx, 30 + dy), (30, 37 if f in (0, 3) else 35), (x - 2, y + 1)], COAT, far=True, r0=1.7, r1=1.3)
        _held_jar(s, x, y, f in (1, 2))
        P.hand(s, x - 1, y + 1, "palm", PALE)
    else:
        P.sleeve(s, [(26 + dx, 30 + dy), (30, 35 + dy), (30, 38 + dy)], COAT, far=True, r0=1.7, r1=1.3)
        s.stamp(BIGHAND["hang"], 28, 39 + dy, skin)
    # long narrow coat, hem swinging late
    lag = b["lag"]
    coat = s.blob([(22 + dx, 26 + dy), (18.4 + dx, 27 + dy), (16.4 + dx, 31 + dy), (16.6, 37), (14.6 + lag, 43.6),
            (22 + lag, 44.6), (29 + lag, 43.6), (27, 37),
                   (28 + dx, 31 + dy), (26 + dx, 27 + dy)])
    P.shape(s, coat, COAT[2], [(s.blob([(12, 26), (19 + dx, 26), (19.4, 36), (19 + lag, 49), (11, 49)]), COAT[1]),
                               (s.blob([(25 + dx, 26), (33, 26), (33, 49), (25 + lag, 49), (25, 36)]), COAT[3]),
                               (s.poly([(23, 32), (24, 32), (24 + lag, 48), (22.6 + lag, 48)]), COAT[0])])
    for i in range(4):
        _belt_jar(s, 16 + 3 * i, 36 + dy + i % 2, LIGHTS[i], i == f)
    # head: hair, face, eyes
    x, y = 17 + hx, 13 + hy
    P.layer(s, lambda p: p.stamp(HAIR, x - 1, y + 4, {"a": FELT[1], "b": FELT[2], "c": FELT[3]}))
    P.layer(s, lambda p: p.stamp(["cccccccc", "bccccccd", ".bbcccd."], x + 1, y + 12,
            {"b": COAT[1], "c": COAT[3], "d": COAT[4]}))
    P.layer(s, lambda p: p.stamp(HEAD, x, y, skin))
    eyes = [(x + 4, y + 4), (x + 8, y + 4)]
    s.put(s.px(*[(a, c - 1) for a, c in eyes], *eyes), INK)
    s.put(s.px(*[(a, c) for a, c in eyes]), PALE[0] if b["blink"] else TEAL[4])
    s.put(s.rect(x + 6, y + 9, x + 8, y + 9 + (b["mouth"] == 2)), P.MOUTH if b["mouth"] else PALE[1])
    if talk and f in (1, 2):                                  # the jar's light on his cheek
        s.put(s.rect(x + 9, y + 5, x + 9, y + 8), kit.hx("b8ecd0"))
    hat = {"a": FELT[0], "b": FELT[1], "c": FELT[2], "d": FELT[3], "u": TEAL[1], "t": TEAL[2], "T": TEAL[3]}
    P.layer(s, lambda p: p.stamp(HAT, x - 4, y - 9, hat))
    P.layer(s, lambda p: p.stamp(MOTH_ART, x - 2, y - 4, {"a": MOTH[0], "m": MOTH[1], "M": MOTH[2]}))
    # near arm: rests a hand on a jar lid; "Shh" puts a finger to his lips
    if talk and f == 3:
        P.sleeve(s, [(18 + dx, 30 + dy), (17, 35), (26, 31)], COAT, r0=1.7, r1=1.3)
        s.stamp(FINGER, x + 7, y + 9, skin)
    elif talk:
        P.sleeve(s, [(18 + dx, 30 + dy), (17, 35), (24, 33)], COAT, r0=1.7, r1=1.3)
        s.stamp(BIGHAND["tap"], 24, 31, skin)
    else:
        P.sleeve(s, [(18 + dx, 30 + dy), (14.6, 33 + dy), (17, 34 + dy)], COAT, r0=1.7, r1=1.3)
        s.stamp(BIGHAND["tap"], 15, 32 + dy, skin)
    return s


FILES = {"npcs/mott.png": lambda: P.sheet(frame, CELL)}
