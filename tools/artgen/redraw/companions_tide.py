"""The two pets of the Slackwater: a drowned light asleep in a bubble of dark water, and a crab that carries
a skiff with one drowned light for a passenger. Stamps as in companions_a.py; the crab walks like the
pot-lid crab (companions_b.py). Their sleeping frames are the last rows of companions_naps.py.
"""
from __future__ import annotations

from artkit import INK, hx
from redraw.companions_b import CLAW_FAR, CLAW_LOW, CLAW_SHUT, CLAW_UP, CRAB_BLINK, CRAB_BODY, CRAB_LEGS
from redraw.companions_kit import files, pet
from redraw.tide_tiles import CORAL, GLASS, LIGHT, SALT, TAR, VERD

LIT = {"f": LIGHT[3], "F": LIGHT[4], "H": LIGHT[5], "e": hx("35501c")}

# --- drowned wisp -----------------------------------------------------------------------------------
WISP = {"K": INK, "1": GLASS[0], "2": GLASS[1], "3": GLASS[2], "4": GLASS[3], "5": GLASS[4], "W": GLASS[5], **LIT}

BUBBLE = ["...33444...",
          ".332222244.",
          ".3222222W4.",
          "322222222W4",
          "32222222224",
          "32222222224",
          "32222222223",
          "31222222223",
          ".312222223.",
          ".331112233.",
          "...33333..."]
BUBBLE_WIDE = ["...334444...",
               ".3322222244.",
               "32222222W244",
               "322222222W24",
               "322222222224",
               "322222222223",
               "312222222223",
               ".3112222223.",
               "..33333333.."]
FLAME = {
    "up": ["...f...", "...ff..", "..fFf..", ".fFFff.", ".fFHFf.", "fFHHHFf", "fFeHeFf", ".fFFFf."],
    "left": [".f.....", ".ff....", ".fFf...", ".fFFff.", ".fFHFf.", "fFHHHFf", "fFeHeFf", ".fFFFf."],
    "right": [".....f.", "....ff.", "...fFf.", ".ffFFf.", ".fFHFf.", "fFHHHFf", "fFeHeFf", ".fFFFf."],
    "low": ["...f...", "..fFf..", ".fFHFf.", "fFHHHFf", "fFeHeFf", ".fFFFf."],
}
BEAD = ["5"]                                  # air on its way up


def wisp(y, flame, beads=(), wide=False):
    ball = BUBBLE_WIDE if wide else BUBBLE
    art = FLAME[flame]
    return pet([(ball, 2, y), (art, 4, y + len(ball) - 1 - len(art))], WISP, [(BEAD, x, by) for x, by in beads])


def wisp_rows():
    return ([wisp(3, "up", [(13, 3)]), wisp(2, "right", [(14, 1)]), wisp(2, "up"), wisp(3, "left", [(1, 4)])],
            [wisp(3, "left", [(1, 11)]), wisp(4, "low", [(0, 10)], True), wisp(3, "left", [(1, 5)]),
             wisp(2, "up", [(0, 12)])])


# --- ferry crab -------------------------------------------------------------------------------------
FERRY = {"K": INK, "a": CORAL[2], "b": CORAL[3], "c": CORAL[4], "d": CORAL[5], "w": SALT[5],
         "s": TAR[2], "t": TAR[3], "u": TAR[4], "v": TAR[5], "g": VERD[3], "G": VERD[4], **LIT}

SKIFF = ["u........v",
         "tuuuuuuuvv",
         ".tggggGGu.",
         "..sttttt.."]
SKIFF_BACK = ["........v.",             # stern down, then bow down: it rides the shell like a swell
              "u....uuvv.",
              "tuuuugGGu.",
              ".tgggttt..",
              "..stt....."]
SKIFF_FRONT = [".u........",
               ".tuuu....v",
               ".tgguuuuvv",
               "..ttggGGu.",
               ".....ttt.."]
RIDER = [".f.", "fFf", "FHF", "FHF"]
RIDER_TALL = [".f.", ".f.", "fFf", "FHF", "FHF"]


def ferry(skiff, sy, legs, claw=CLAW_UP, cy=5, far="rest", body=CRAB_BODY, rider=RIDER, rx=5):
    low = sy + len(skiff) - 3
    return pet([(CRAB_LEGS[legs], 2, 12), (CLAW_FAR[far], 2, 8), (body, 3, 9),
                (rider, rx, low - len(rider) + 1), (skiff, 2, sy), (claw, 10, cy)], FERRY)


def ferry_rows():
    return ([ferry(SKIFF, 5, "stand"), ferry(SKIFF, 5, "stand", rider=RIDER_TALL),
             ferry(SKIFF, 5, "stand", CLAW_SHUT, 5, "low"), ferry(SKIFF, 5, "stand", CLAW_LOW, 5, "low", CRAB_BLINK)],
            [ferry(SKIFF, 5, "in"), ferry(SKIFF_BACK, 4, "out", CLAW_LOW, 5, "low", rx=4),
             ferry(SKIFF, 5, "swap", CLAW_SHUT, 5), ferry(SKIFF_FRONT, 4, "out", CLAW_UP, 5, "low", rx=6)])


FILES = {**files("drowned_wisp", wisp_rows, LIGHT[3:]), **files("ferry_crab", ferry_rows, LIGHT[3:])}
