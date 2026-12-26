"""The two pets of the Eaves: a footstool that follows feet about, and the night-light the whole small world was hung
under, out for a walk. Stamps as in companions_a.py; their naps are the last rows of companions_naps.py.
"""
from __future__ import annotations

from artkit import INK
from redraw.companions_kit import Species, pet, tones, worn
from redraw.eaves_kit import BONE, TICK, WALNUT

GILT_FRINGE = ("9a7458", "d4b27c")


# --- tuffet -----------------------------------------------------------------------------------------
def stool_key(cloth, stripe, fringe, legs, button):
    """cloth 3 4 5, light last; stripe s; fringe q r; legs b c; button B."""
    return {"K": INK, **tones("345", *cloth), "s": tones("s", stripe)["s"], **tones("qr", *fringe), **tones("bc", *legs), "B": tones("B", button)["B"]}


LEGS = (WALNUT[2], WALNUT[4])
STOOLS = [
    stool_key(("a99aa0", "d8c8bc", "f2e6d2"), TICK[3], GILT_FRINGE, LEGS, BONE[4]),
    stool_key(("7c3b54", "b0606c", "da9890"), "8a4660", GILT_FRINGE, LEGS, BONE[4]),
    stool_key(("3c5a4c", "5c8460", "90ac78"), "4a6c54", ("8a5c40", "c49460"), LEGS, "e8c878"),
    stool_key(("38303e", "5a4c58", "84727a"), "2a2432", ("a89684", "dccaa6"), LEGS, "cc6460"),
]

SEAT = {"up": ["....5555....",
               "..44sB44s5..",
               ".34s444s445.",
               "34s4444s4445",
               "3s3KK3KK4s44",
               "3s3KK3KK4s44",
               "qrqrqrrqrrrr"],
        "shut": ["....5555....",
                 "..44sB44s5..",
                 ".34s444s445.",
                 "34s4444s4445",
                 "3s333s3344s4",
                 "3s3KK3KK4s44",
                 "qrqrqrrqrrrr"],
        "low": [".4445B5555..",
                "34s4444s4455",
                "3s33333344s4",
                "3s3KK3KK4s44",
                "3s3KK3KK4s44",
                "qrqrqrrqrrrr"],
        "glad": ["....5555....",
                 "..44sB44s5..",
                 ".34s444s445.",
                 "34s4444s4445",
                 "3s3K33K344s4",
                 "3sK3KK3K4s44",
                 "qrqrqrrqrrrr"]}
# two of its four legs; the others are behind them, as with all furniture
FEET = {"stand": [".bb....cc.", ".bb....cc."], "a": [".bb.....cc", "bb......cc"], "b": ["..bb..cc..", "..bb..cc.."], "in": [".bb....cc."], "kick": ["bb......cc", "b........c"]}


def stool(seat="up", feet="stand", up=0, x=2, loose=()):
    f, art = FEET[feet], SEAT[seat]
    y = 15 - up - len(f)
    return pet([(f, x + 1, y), (art, x, y - len(art))], loose)


def stool_rows():
    puff = ["q"]
    idle = [stool(), stool("shut"), stool("low", "in"), stool()]
    move = [stool(feet="a"), stool(feet="b", up=1), stool(feet="a", x=2), stool("low", "b", up=1)]
    happy = [stool("low", "in"), stool("glad", "kick", up=3, loose=[(puff, 1, 13), (puff, 14, 12)]), stool("glad", "kick", up=2, loose=[(puff, 0, 14), (puff, 15, 13)]), stool("low", "in")]
    return worn(idle, [9] * 4, [(12, y) for y in (10, 10, 12, 10)]), worn(move, [9] * 4, [(12, y) for y in (10, 9, 10, 10)]), worn(happy, [9] * 4, [(12, y) for y in (12, 7, 8, 12)])


# --- nightlight -------------------------------------------------------------------------------------
def glim_key(glass, tin, feet, flame=("c88838", "f8c860", "fff6d0")):
    """glass g h H, lit from inside; tin p q r t; feet b c; flame o y w; x X the same turned down."""
    return {"K": INK, **tones("ghH", *glass), **tones("pqrt", *tin), **tones("bc", *feet), **tones("oyw", *flame), **tones("xX", "7a5c5c", "a8866c")}


TINWARE = ("4a4452", "6e6872", "9a949a", "cfc8c0")
GLIMS = [
    glim_key(("d8a860", "f4d488", "fff0b8"), TINWARE, ("6d4f51", "a07c70")),
    glim_key(("c46c78", "f0a49c", "ffd8c4"), ("5e2434", "943c50", "c4606c", "eca49c"), ("6d4f51", "a07c70"), ("d87058", "ffc480", "fff6d8")),
    glim_key(("6478c0", "94ace8", "c8dcff"), ("22305c", "345090", "5a84c0", "a8c8ec"), ("4c4a6c", "7c7ca4"), ("a0b4e8", "f0ecc8", "fffdf0")),
    glim_key(("a45cb0", "d494dc", "f2ccf4"), ("481c54", "7c3488", "ac5cb4", "dca4dc"), ("5e4668", "8e6e96"), ("c890e0", "f8dcc0", "fffaf0")),
]

LAMP = {"up": ["...rt...",
               "..q..t..",
               "..qrrt..",
               ".qrrrrt.",
               "pqrrrrtt",
               ".ghyyhH.",
               "ghywwyhH",
               "ghKwwKhH",
               "ghKyyKhH",
               ".gghhhH.",
               "pqqrrrtt",
               ".pqqrrt."],
        "blink": ["...rt...",
                  "..q..t..",
                  "..qrrt..",
                  ".qrrrrt.",
                  "pqrrrrtt",
                  ".ghyyhH.",
                  "ghywwyhH",
                  "ghyyyyhH",
                  "ghKyyKhH",
                  ".gghhhH.",
                  "pqqrrrtt",
                  ".pqqrrt."],
        "low": ["..qrrt..",
                ".qrrrrt.",
                "pqrrrrtt",
                ".ghyyhH.",
                "ghywwyhH",
                "ghKwwKhH",
                "ghKyyKhH",
                "ggghhhHH",
                "pqqrrrtt",
                ".pqqrrt."],
        "glad": ["...rt...",
                 "..q..t..",
                 "..qrrt..",
                 ".qrrrrt.",
                 "pqrrrrtt",
                 ".gywwyH.",
                 "gywwwwyH",
                 "gKwKKwKH",
                 "ghwyywhH",
                 ".gghhhH.",
                 "pqqrrrtt",
                 ".pqqrrt."]}
SOLES = {"stand": ["bb..cc"], "a": ["bb...cc"], "b": [".bbcc."], "off": ["b....c"]}


def glim(lamp="up", feet="stand", up=0, x=4, loose=()):
    art = LAMP[lamp]
    y = 14 - up
    return pet([(SOLES[feet], x + 1, y), (art, x, y - len(art))], loose)


def glim_rows():
    s = ["y"]
    idle = [glim(), glim(), glim("low"), glim("blink")]
    move = [glim(feet="a", x=4), glim(feet="b", up=1, x=5), glim(feet="a", x=4), glim("blink", feet="b", up=1, x=5)]
    happy = [glim("low"), glim("glad", "off", up=1, loose=[(s, 2, 5), (s, 13, 3)]), glim("glad", "off", up=1, loose=[(s, 1, 3), (s, 14, 6), (s, 13, 1)]), glim("glad", loose=[(s, 2, 2), (s, 14, 4)])]
    hd = lambda *ys: [(8, y) for y in ys]
    return (worn(idle, [(8, 1), (8, 1), (8, 3), (8, 1)], hd(11, 11, 12, 11)), worn(move, [(8, 1), (9, 1), (8, 1), (9, 1)], [(8, 11), (9, 10), (8, 11), (9, 10)]),
            worn(happy, [(8, 3), (8, 1), (8, 1), (8, 1)], hd(12, 10, 10, 11)))


PETS = {"tuffet": Species(stool_rows, STOOLS),
        "nightlight": Species(glim_rows, GLIMS, "ghHoywX")}
