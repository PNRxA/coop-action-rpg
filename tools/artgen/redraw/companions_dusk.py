"""The two pets of the Plumbless: a scale the size of a boot that walks about weighing things, and a paper kite that
came loose with its line still on. Stamps as in companions_a.py; their naps are the last rows of companions_naps.py.
"""
from __future__ import annotations

from artkit import INK
from redraw.companions_kit import Species, pet, tones, worn
from redraw.dusk_kit import BLOOD, EDGE, LINE, NIGHT, STAR

LIGHT = ("8c7a68", "b3a284", "f2dc94", "fff6c8")                    # x X (turned down), f F


# --- pennyweight ------------------------------------------------------------------------------------
def penny_key(body, beam, pan, cord, light=LIGHT):
    return {"K": INK, **tones("12345", *body), **tones("bcd", *beam), **tones("tuv", *pan), "q": tones("q", cord)["q"],
            **tones("xXfF", *light)}


PENNIES = [
    penny_key(("45424f", "6c6976", "98959c", "c2bfbc", "e6e3d8"), EDGE[2:5], EDGE[2:5], BLOOD[4]),
    penny_key(("262c50", "3a456e", "566aa0", "8094c8", "b4c4e8"), (BLOOD[2], BLOOD[3], BLOOD[4]), EDGE[2:5], EDGE[3]),
    penny_key(("3e1026", "6a1a32", "9a2e3c", "c25250", "e29080"), LINE[2:5], (STAR[1], STAR[2], "dcc89c"), LINE[3]),
    penny_key(("7b769e", "a29dbe", "c4c0d8", "e0dcec", "f8f6f8"), NIGHT[2:5], NIGHT[2:5], BLOOD[3],
              ("6a5c94", "9a88c4", "d4b4f4", "f8ecff")),
]

BEAM = {"level": ["bbbbbcccccdddd"],
        "back": [".........ddddd", "....ccccc.....", "bbbb.........."],          # the pan behind is down
        "front": ["bbbb..........", "....ccccc.....", ".........ddddd"]}
KNOB = [".F.", "fFf"]
PAN = [".q.", "q.q", "q.q", "tuv"]
PAN_SHORT = [".q.", "q.q", "tuv"]
FACE = {"open": ["..34..", ".2344.", "223444", "23K3K4", "23K3K4", "223334", "112233"],
        "shut": ["..34..", ".2344.", "223444", "233334", "23K3K4", "223334", "112233"],
        "glad": ["..34..", ".2344.", "22K4K4", "2K3K3K", "233334", "223334", "112233"],
        "squat": [".2344.", "223444", "23K3K4", "23K3K4", "223334", "112233"]}
FEET = {"stand": [".2..3.", "22.33."], "left": ["2...3.", "22..33"], "right": ["..23..", ".2233."], "up": [".2..3.", ".22.33"]}


def penny(tilt="level", face="open", feet="stand", up=0, loose=(), pans=(PAN, PAN)):
    """up: pixels off the floor. The knob, beam, pans and body all hang on the row under the pivot."""
    body = FACE[face]
    y = 13 - up - len(body)                                          # row of the body's neck
    beam = BEAM[tilt]
    top = y - 1 - len(beam) // 2
    back, front = {"level": (0, 0), "back": (1, -1), "front": (-1, 1)}[tilt]
    return pet([(FEET[feet], 5, 13 - up), (pans[0], 1, y + back), (pans[1], 12, y + front), (body, 5, y), (beam, 1, top),
                (KNOB, 7, y - 3)], loose)


COIN = ["f"]


def penny_rows():
    idle = [penny(), penny("back"), penny(face="shut"), penny("front")]
    move = [penny("back", feet="left"), penny(feet="right", up=1), penny("front", feet="left"), penny(feet="right", up=1)]
    short = (PAN_SHORT, PAN_SHORT)
    happy = [penny(face="squat"), penny("back", "glad", "up", 2, [(COIN, 13, 1), (COIN, 2, 3)], short),
             penny("level", "glad", "stand", 0, [(COIN, 1, 4), (COIN, 14, 2), (COIN, 4, 2)]),
             penny("front", "glad", "up", 2, [(COIN, 2, 1), (COIN, 14, 5)], short)]
    return tuple(worn(row, [(8, f - 9 + (row is happy and k == 0)) for k, f in enumerate(necks)], [(8, f) for f in necks])
                 for row, necks in ((idle, (12, 12, 12, 12)), (move, (12, 11, 12, 11)), (happy, (12, 10, 12, 10))))


# --- kiteling ---------------------------------------------------------------------------------------
def kite_key(near, far, spar, bow, light=LIGHT):
    """near: the lit panels 3 4 5; far: the other two b c d; spar p P; bows r R."""
    return {"K": INK, **tones("345", *near), **tones("bcd", *far), **tones("pP", *spar), "q": tones("q", LINE[4])["q"],
            **tones("rR", *bow), **tones("xXfF", *light)}


KITES = [
    kite_key(("b8a89c", "e2d6c0", "fbf4e0"), ("7a2438", "a83c48", "cc6460"), (LINE[1], LINE[2]), (BLOOD[3], BLOOD[4])),
    kite_key(("5c4a94", "8470bc", "b4a0e0"), ("2a2c60", "40488c", "6470b4"), ("d6c8a0", "f2e4c0"), ("b3a284", "f2dc94")),
    kite_key(("c46c84", "eca0a4", "ffd0c4"), ("6c3870", "985098", "c07cba"), (LINE[1], LINE[2]), ("d6d2e4", "f6f3f4")),
    kite_key(("50545e", "787c88", "a4a8b0"), ("c8a860", "ecd088", "fbf0bc"), (LINE[1], LINE[2]), ("c4b48c", "f2dc94")),
]

SAIL = {
    "open": ["......5......",
             ".....P55.....",
             "....4P555....",
             "...34P4555...",
             "..334P44K5K..",
             ".pppppP44K5KP",
             "..bbbpcccdd..",
             "...bbpcfdd...",
             "....bpfFf....",
             ".....pcf.....",
             "......c......"],
    "blink": ["......5......",
              ".....P55.....",
              "....4P555....",
              "...34P4555...",
              "..334P44555..",
              ".pppppP4K5KKP",
              "..bbbpcccdd..",
              "...bbpcfdd...",
              "....bpfFf....",
              ".....pcf.....",
              "......c......"],
    # turned into the wind: narrow, nose first
    "lean": ["........555..",
             "......4P5555.",
             "....334P5K5K5",
             "...3334P4K5K5",
             "..ppppppPPPPP",
             "..bbbbpcccdd.",
             "...bbbpcfdd..",
             "....bbpFfd...",
             ".....bpcf....",
             "......pc....."],
    "dive": [".......5.....",
             ".....4P555...",
             "...334P5K5K..",
             "..3334P4K5K5.",
             ".ppppppPPPPPP",
             "..bbbbpcccddd",
             "....bbpcfdd..",
             "......pFf....",
             ".......c....."],
    "glad": ["......5......",
             ".....P55.....",
             "....4P555....",
             "...34P5K5K...",
             "..334PK5K5K..",
             ".pppppP44455P",
             "..bbbpcccdd..",
             "...bbpcfdd...",
             "....bpfFf....",
             ".....pcf.....",
             "......c......"]}
TAIL = {"a": ["....q", "R..q.", ".rq..", "r.R.."], "b": ["...qq", "..q..", "Rrq..", ".r..."],
        "back": ["...qq", "Rrq..", ".r..."], "back2": ["R..qq", ".rq..", "R...."],
        "loop": [".qqq.", "q..Rq", "qr.q.", ".qq.."]}


def kite(sail, x, y, tail, tx, ty, loose=()):
    return pet([(TAIL[tail], tx, ty), (SAIL[sail], x, y)], loose)


def kite_rows():
    idle = [kite("open", 2, 2, "a", 3, 11), kite("open", 2, 1, "b", 3, 11), kite("blink", 2, 1, "a", 3, 11),
            kite("open", 2, 2, "b", 3, 11)]
    move = [kite("lean", 2, 2, "back", 2, 11), kite("dive", 2, 3, "back2", 3, 10), kite("lean", 2, 3, "back2", 2, 11),
            kite("dive", 2, 2, "back", 3, 10)]
    happy = [kite("dive", 2, 4, "back", 3, 11), kite("glad", 2, 1, "loop", 2, 10, [(["f"], 1, 2), (["f"], 14, 2)]),
             kite("glad", 2, 1, "a", 3, 11, [(["f"], 2, 4), (["f"], 13, 1), (["f"], 13, 11)]),
             kite("glad", 2, 2, "b", 3, 11, [(["f"], 1, 3), (["f"], 14, 4)])]
    return (worn(idle, [8] * 4, [(9, 10), (9, 9), (9, 9), (9, 10)]), worn(move, [10, 9, 10, 9], [(9, 10), (9, 10), (9, 11), (9, 9)]),
            worn(happy, [9, 8, 8, 8], [(9, 11), (9, 9), (9, 9), (9, 10)]))


PETS = {"pennyweight": Species(penny_rows, PENNIES, "XfF"),
        "kiteling": Species(kite_rows, KITES, "XfF")}
