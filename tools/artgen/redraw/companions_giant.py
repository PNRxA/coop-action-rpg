"""Ravel, the pet out of Old Fathom's beard: a ball of line with one button eye and legs of thread. When it runs it
pays a little of itself out behind. Stamps as in companions_a.py; its nap is the last row of companions_naps.py.
"""
from __future__ import annotations

from artkit import INK
from redraw.companions_kit import Species, pet, tones, worn
from redraw.dusk_kit import BLOOD, EDGE, NIGHT, PEWTER


def ravel_key(line, button, hole=INK):
    """line: the ball 1-5, dark to light; button: its shade, face and rim r R W; k the holes in it."""
    return {"K": INK, "k": hole, **tones("12345", *line), **tones("rRW", *button)}


RAVELS = [
    ravel_key(("54485e", "7c7084", "a69a9e", "cfc3b8", "ebe0cc"), BLOOD[2:5]),
    ravel_key(("241c2c", "3a2f3c", "54464e", "7a6866", "a08a7e"), ("8a6a3c", "c89c50", "f0d488")),
    ravel_key(("3e1026", "661a34", "8c2c40", "b85252", "dc8a7a"), (EDGE[2], EDGE[4], EDGE[5])),
    ravel_key(("262452", "3c3c7c", "565ca4", "7e88cc", "b0bcec"), (PEWTER[2], PEWTER[4], PEWTER[5])),
]

# Wound in turns that lie across each other. The button has two holes and looks where it is going.
BALL = {
    "open": ["..44255..",
             ".4424455.",
             "44244.RW5",
             "4244RkRW5",
             "2443rRkR4",
             "2433.rr42",
             "333444423",
             ".2222233.",
             "..13333.."],
    "turn": ["..42455..",
             ".4244255.",
             "42442.RW5",
             "2442RkRW5",
             "2424rRkR4",
             "2343.rr42",
             "334444423",
             ".2222233.",
             "..13333.."],
    "shut": ["..44255..",
             ".4424455.",
             "442444555",
             "4244KKKK5",
             "2443rRRW4",
             "243344442",
             "333444423",
             ".2222233.",
             "..13333.."],
    "squat": [".4442555..",
              "4442444555",
              "44244.RW55",
              "2443RkRW54",
              "2433rRkR42",
              "13334rr423",
              ".12222233."],
    # fewer turns on it: some of it is out behind
    "thin": ["..4255.",
             ".424.RW",
             "424RkRW",
             "243rRkR",
             "3344rr4",
             ".222223",
             "..133.."]}
BALL = {k: [row.replace(".RW", "4RW") if ".RW" in row else row.replace(".rr", "2rr") for row in v] for k, v in BALL.items()}
LEGS = {"stand": [".2...3.", ".2...3.", "22..33."], "left": [".2..3..", "2....3.", "2....33"], "right": ["..23...", "..23...", ".2233.."],
        "up": ["2.....3", ".2...3."], "short": [".2...3.", "22..33."]}
END = {"rest": ["2....", ".3...", "..33."], "lift": [".2...", "2.3..", "...3."],
       "out": ["..22...", "33..22.", "......3"], "out2": ["22...", "..33.2", "....2."],
       "curl": [".33.", "3..3", "3.2.", ".2.."]}
BIT = ["4"]


def ravel(ball, x, y, legs, end, ex, ey, lx=5, loose=()):
    height = len(LEGS[legs])
    return pet([(END[end], ex, ey), (LEGS[legs], lx, 15 - height), (BALL[ball], x, y)], loose)


def ravel_rows():
    idle = [ravel("open", 4, 3, "stand", "rest", 1, 11), ravel("turn", 4, 3, "stand", "lift", 1, 11),
            ravel("shut", 4, 4, "short", "rest", 1, 11), ravel("turn", 4, 4, "short", "lift", 1, 11)]
    move = [ravel("thin", 7, 5, "left", "out", 1, 9, 7), ravel("thin", 7, 4, "right", "out2", 2, 9, 7),
            ravel("thin", 7, 5, "left", "out2", 2, 10, 7), ravel("thin", 7, 4, "right", "out", 1, 10, 7)]
    happy = [ravel("squat", 3, 6, "short", "rest", 1, 11), pet([(END["curl"], 1, 8), (LEGS["up"], 5, 11), (BALL["open"], 4, 2)], [(BIT, 2, 3), (BIT, 14, 2)]),
             pet([(END["curl"], 1, 7), (LEGS["up"], 5, 10), (BALL["shut"], 4, 1)], [(BIT, 1, 4), (BIT, 14, 11)]),
             ravel("open", 4, 3, "stand", "lift", 1, 11, loose=[(BIT, 2, 5), (BIT, 14, 3)])]
    return (worn(idle, [8] * 4, [(9, 11), (9, 11), (9, 12), (9, 12)]), worn(move, [10] * 4, [(11, 11), (11, 10)] * 2),
            worn(happy, [8] * 4, [(9, 12), (9, 10), (9, 9), (9, 11)]))


PETS = {"ravel": Species(ravel_rows, RAVELS)}
