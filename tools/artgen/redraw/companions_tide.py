"""The two pets of the Slackwater: a drowned light asleep in a bubble of dark water, and a crab that carries
a skiff with one drowned light for a passenger. Stamps as in companions_a.py; the crab walks like the
pot-lid crab (companions_b.py). Their sleeping frames are the last rows of companions_naps.py.
"""
from __future__ import annotations

from artkit import EMBER, INK, hx
from redraw.companions_b import CLAW_FAR, CLAW_LOW, CLAW_SHUT, CLAW_UP, CRAB_BLINK, CRAB_BODY, CRAB_LEGS
from redraw.companions_kit import Species, pet, tones, worn
from redraw.tide_tiles import CORAL, GLASS, LIGHT, SALT, TAR, VERD


def lit_key(light, eye):
    """A drowned light: x X (turned down for the night), f F H; its eyes e."""
    return {**tones("xXfFH", *light), "e": hx(eye)}


DROWNED_LIGHTS = [
    lit_key(LIGHT[1:], "35501c"),
    lit_key(("1c3c84", "2c64b8", "44a0f0", "98e0ff", "f0fdff"), "143c70"),
    lit_key(("7a1c30", "b42c34", "f0443c", "ff9470", "fff0d0"), "6a1420"),
    lit_key(("5c5088", "8478b0", "b8acdc", "ece4ff", "ffffff"), "54447c"),
]


# --- drowned wisp -----------------------------------------------------------------------------------
def wisp_key(glass, light):
    return {"K": INK, **tones("12345W", *glass), **light}


WISPS = [wisp_key(glass, light) for glass, light in zip((
    GLASS,
    ("0c1838", "142c5c", "244c8c", "4c80bc", "90c0e4", "e8f8ff"),
    ("2c0e20", "4c1a2c", "80343c", "bc5c50", "f0a488", "ffece0"),
    ("282444", "403c60", "68648c", "a098bc", "d4cce0", "fffaff")), DROWNED_LIGHTS)]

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
    return pet([(ball, 2, y), (art, 4, y + len(ball) - 1 - len(art))], [(BEAD, x, by) for x, by in beads])


FLAME["joy"] = ["...f...", "..fFf..", ".fFFff.", ".fFHFf.", "fFHHHFf", "feeHeef", "fFHHHFf", ".fFFFf."]
FLAME["joy low"] = ["..f.f..", ".fFfFf.", "fFHHHFf", "feeHeef", "fFHHHFf", ".fFFFf."]
BUBBLE_TALL = ["...344...",
               ".3322244.",
               ".3222W24.",
               "32222W224",
               "322222224",
               "322222224",
               "322222224",
               "322222223",
               "322222223",
               "312222223",
               ".3122223.",
               ".3311233.",
               "...333..."]


def wisp_hop(ball, x, y, flame, up, beads):
    """The flame jumps inside its bubble, `up` pixels off the bottom."""
    art = FLAME[flame]
    return pet([(ball, x, y), (art, 4, y + len(ball) - 1 - len(art) - up)], [(BEAD, bx, by) for bx, by in beads])


def wisp_rows():
    idle, move, happy = (
        [wisp(3, "up", [(13, 3)]), wisp(2, "right", [(14, 1)]), wisp(2, "up"), wisp(3, "left", [(1, 4)])],
        [wisp(3, "left", [(1, 11)]), wisp(4, "low", [(0, 10)], True), wisp(3, "left", [(1, 5)]),
         wisp(2, "up", [(0, 12)])],
        [wisp_hop(BUBBLE_WIDE, 2, 5, "joy low", 0, [(3, 2), (11, 3)]),
         wisp_hop(BUBBLE_TALL, 3, 1, "joy", 3, [(1, 3), (13, 5), (1, 9)]),
         wisp_hop(BUBBLE, 2, 2, "joy", 1, [(1, 1), (13, 1), (14, 9), (0, 9)]),
         wisp_hop(BUBBLE_WIDE, 2, 5, "joy low", 1, [(1, 3), (7, 1), (13, 3)])])
    return (worn(idle, [8] * 4, [8] * 4),
            worn(move, [8] * 4, [8] * 4),
            worn(happy, [8] * 4, [8] * 4))


# --- ferry crab -------------------------------------------------------------------------------------
def ferry_key(shell, wood, stripe, light, eye=SALT[5]):
    return {"K": INK, **tones("abcd", *shell), "w": eye, **tones("stuv", *wood), **tones("gG", *stripe), **light}


FERRIES = [
    ferry_key(CORAL[2:], TAR[2:], VERD[3:5], DROWNED_LIGHTS[0]),
    ferry_key(("1c3054", "2c5c80", "4c94ac", "94d0cc"), ("503c48", "84685c", "bca07c", "e8d8b0"), ("a84c4a", "e08468"),
              DROWNED_LIGHTS[1]),
    ferry_key(("1f1628", "38283a", "5a444c", "907064"), ("4c1a2a", "86302e", "c0543c", "f09458"), ("c4a878", "f4e8c6"),
              lit_key(EMBER[1:], "6a2c18")),
    ferry_key(("4c7c7c", "80b8a0", "b4e0bc", "e8f8dc"), ("2b1c34", "44304c", "6a4c6c", "9c7898"), ("d07a62", "f4bc8c"),
              lit_key(("1c5c48", "2c8c64", "54d090", "a8ffd0", "f4fff8"), "145040")),
]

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
                (rider, rx, low - len(rider) + 1), (skiff, 2, sy), (claw, 10, cy)])


FERRY_JOY = [".bwKcwKc.", "bbcccccdd", ".abKKKbb."]
RIDER_JOY = [".f.f.", "fFFFf", "fHHHf", ".fff."]


def ferry_cheer(skiff, sy, legs, up, ry, rx):
    """The passenger jumps for joy and is caught again, both claws up to help."""
    return pet([(CRAB_LEGS[legs], 2, 12), (CLAW_FAR["up" if up else "snap"], 2, 5 if up else 6), (FERRY_JOY, 3, 9),
                (RIDER_JOY, rx, ry), (skiff, 2, sy), (CLAW_UP if up else CLAW_SHUT, 10, 4)])


def ferry_rows():
    idle, move, happy = (
        [ferry(SKIFF, 5, "stand"), ferry(SKIFF, 5, "stand", rider=RIDER_TALL),
         ferry(SKIFF, 5, "stand", CLAW_SHUT, 5, "low"), ferry(SKIFF, 5, "stand", CLAW_LOW, 5, "low", CRAB_BLINK)],
        [ferry(SKIFF, 5, "in"), ferry(SKIFF_BACK, 4, "out", CLAW_LOW, 5, "low", rx=4),
         ferry(SKIFF, 5, "swap", CLAW_SHUT, 5), ferry(SKIFF_FRONT, 4, "out", CLAW_UP, 5, "low", rx=6)],
        [ferry(SKIFF, 5, "out", CLAW_LOW, 5, "low", CRAB_BLINK), ferry_cheer(SKIFF_BACK, 3, "stand", True, 0, 4),
         ferry_cheer(SKIFF, 5, "in", False, 0, 5), ferry_cheer(SKIFF_FRONT, 3, "stand", True, 1, 6)])
    return (worn(idle, [4] * 4, [(7, 11)] * 4, "fFH"),
            worn(move, [4] * 4, [(7, 11)] * 4, "fFH"),
            worn(happy, [4] * 4, [(7, 11)] * 4, "fFH"))


PETS = {"drowned_wisp": Species(wisp_rows, WISPS, "XfFH"),
        "ferry_crab": Species(ferry_rows, FERRIES, "XfFH")}
