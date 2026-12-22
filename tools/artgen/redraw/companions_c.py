"""The second dozen, first half: wickling, crumb mouse, lily hopper and vigil owlet. Stamps and keys as in
companions_a.py; their sleeping frames are in companions_naps.py.
"""
from __future__ import annotations

from artkit import BONE, EMBER, GOLD, INK, MOSS, hx
from redraw.companions_kit import Species, pet, tones, worn

# --- wickling: a candle end on two waxy feet, its flame for a tuft ------------------------------------


def wick_key(wax, cheek, wick, flame):
    """5 is the wax the flame shines through."""
    return {"K": INK, **tones("12345", *wax), **tones("pk", cheek, wick), **tones("xXoyw", *flame)}


WICKS = [
    wick_key(("6d5a68", "a48f86", "d3c3a2", "f1e8c8", "fff6c0"), "e08a6c", "3a2c44", EMBER[1:]),
    wick_key(("5c2c34", "98502c", "d08c34", "f0bc54", "ffe88c"), "c8483c", "2a1a30", EMBER[1:]),
    wick_key(("54284c", "94486c", "cc7890", "f0acb0", "ffdcd0"), "b03468", "30143c",
             ("7a1c50", "c03468", "ff6c8c", "ffb0b0", "fff2e0")),
    wick_key(("1e2c58", "34548c", "5888bc", "94c0dc", "d0f0f4"), "8c78c8", "141430",
             ("1c4ca0", "2c7cdc", "5cb8ff", "ace4ff", "f6ffff")),
]

STUB = ["...5554...",             # a narrow stub that has run over: one long drip, one short, a skirt of wax
        "..345554..",
        "..3444454.",
        ".33444434.",
        ".334K44K4.",
        ".233K44K4.",
        "..2p344p4.",
        ".22333334.",
        "2223333344"]
STUB_BLINK = [*STUB[:4], ".33444444.", ".23KK4KK4.", *STUB[6:]]
STUB_JOY = [*STUB[:4], ".33KK4KK4.", ".2p3444p4.", "..23KK34..", *STUB[7:]]
STUB_FLAT = ["...55554...",
             "..34555544.",
             ".3344444434",
             ".334K444K44",
             ".233K444K4.",
             ".22p3444p4.",
             "22233333344"]
STUB_FLAT_JOY = [*STUB_FLAT[:3], ".33KK444KK4", ".23p3444p4.", ".22334444..", STUB_FLAT[6]]
STUB_TALL = ["..5554..",
             ".345554.",
             ".344444.",
             ".3444444",
             ".3KK4KK4",
             ".2p444p4",
             ".23KK34.",
             ".233344.",
             ".223334.",
             "22333344"]
TUFT = {
    "up": ["..o.", ".oy.", ".yyo", "oywo", ".wk."],
    "left": [".o..", ".oy.", "oyyo", "oywo", ".wk."],
    "right": ["...o", "..yo", ".yyo", "oywo", ".wk."],
    "low": [".oo.", "oyyo", "oywo", ".wk."],
    "swept": ["o...", "oy..", ".yyo", ".ywo", "..k."],
    "blaze": ["..o...", ".oy..o", ".oyyoo", "oyywyo", "oywwyo", ".oywo.", "..k..."],
}
# stubby waxen arms, only out when it is moved
ARMS = {"none": ([], []), "up": (["3..", "33.", ".33"], ["..4", ".44", "34."])}
STUB_FEET = {"stand": ["22..33"], "wide": ["22....33"], "left": ["22...."], "right": ["....33"], "tuck": [".2.3."]}


def wick(body, x, y, tuft, arms, feet, fx, fy=14, lean=0):
    left, right = ARMS[arms]
    wide, art = len(body[0]), TUFT[tuft]
    fw = 6 if tuft == "blaze" else 4
    return pet([(STUB_FEET[feet], fx, fy), (left, x - 1, y + 3), (right, x + wide - 2, y + 3), (body, x, y),
                (art, x + (wide - fw) // 2 + lean, y + 1 - len(art))])


def wick_rows():
    idle, move, happy = (
        [wick(STUB, 3, 5, "up", "none", "stand", 5), wick(STUB, 3, 5, "right", "none", "stand", 5),
         wick(STUB_FLAT, 2, 7, "up", "none", "stand", 5), wick(STUB_BLINK, 3, 5, "left", "none", "stand", 5)],
        [wick(STUB, 3, 4, "swept", "none", "left", 5), wick(STUB_FLAT, 2, 7, "left", "none", "wide", 4),
         wick(STUB, 3, 4, "swept", "none", "right", 5), wick(STUB_FLAT, 2, 7, "left", "none", "wide", 4)],
        [wick(STUB_FLAT_JOY, 2, 7, "low", "none", "wide", 4), wick(STUB_TALL, 4, 4, "low", "up", "tuck", 6),
         wick(STUB_JOY, 3, 4, "blaze", "up", "tuck", 5, 13), wick(STUB_JOY, 3, 5, "up", "up", "stand", 5)])
    return (worn(idle, [(4, 7), (4, 7), (4, 9), (4, 7)], [(8, 12), (8, 12), (8, 12), (8, 12)]),
            worn(move, [(4, 6), (4, 9), (4, 6), (4, 9)], [(8, 11), (8, 12), (8, 11), (8, 12)]),
            worn(happy, [(4, 9), (4, 6), (4, 6), (4, 7)], [(8, 12), (8, 11), (8, 11), (8, 12)]))


# --- crumb mouse: carries the heel of a loaf, scored with a cross ----------------------------------------


def mouse_key(crust, crumb, fur, pink, tail):
    return {"K": INK, **tones("1234", *crust), "5": hx(crumb), **tones("abcd", *fur), **tones("pq", pink, tail)}


MICE = [
    mouse_key(("5c3038", "94502f", "c88440", "ecb864"), "fff0c0", ("5c4c60", "8c7c84", "bcaca4", "e8dcc8"), "f0a08c", "c07870"),
    mouse_key(("2c1c30", "4c3038", "744c44", "a07858"), "e4d0a0", ("7c5440", "b07c4c", "dcac6c", "f8dca0"), "e8907c", "a86450"),
    mouse_key(("8c6c8c", "c8a0ac", "f0d0cc", "fffaf0"), "f08ca0", ("6c5488", "9c80b4", "ccb0d8", "f0dcf4"), "f490b0", "c87098"),
    mouse_key(("16122a", "28203a", "42364c", "645460"), "f08c44", ("38405c", "586884", "8498a8", "b8c8c8"), "d87c80", "8c5468"),
]

LOAF = {
    "rest": ["...3344..",
             ".2333344.",
             ".25333534",
             "223535333",
             "222353333",
             "123535333",
             "115222533",
             ".11222222"],
    "flat": ["...33344..",
             ".253333544",
             "2235335333",
             "2223553333",
             "1235335333",
             "1152222533",
             ".112222222"],
    "tall": ["..3344..",
             ".2333344",
             ".2533354",
             "22353533",
             "22235333",
             "22353533",
             "12533353",
             "11222222",
             ".1112222"],
}
MOUSE_HEAD = {
    "rest": ["ddd.cc",
             "dppdpc",
             "dppddc",
             "ccdKdd",
             "bcccdp",
             ".bbcc."],
    "blink": ["ddd.cc",
              "dppdpc",
              "dppddc",
              "ccKKdd",
              "bcccdp",
              ".bbcc."],
    "back": ["......",              # ears laid flat: running
             "cc....",
             "dppdd.",
             "cddKdd",
             "bcccdp",
             ".bbcc."],
    "joy": ["ddd.cc",
            "dppdpc",
            "dppddc",
            "ccKKdd",
            "bpccdp",
            ".bbcc."],
}
TAIL = {"curl": [".q", "q.", "q.", "qq"], "up": ["q.", ".q", "q.", "qq"], "out": ["..", "..", "q.", "qq"],
        "high": ["qq", "q.", "q.", "qq"]}
PAWS = {"stand": ["bbbbbbbb", "ab...bc."], "in": ["bbbbbbbb", "..abbc.."], "out": ["bbbbbbbb.", "ab.....bc"],
        "tuck": ["bbbbbbb.", ".ab.bc.."], "tip": [".bbbbb..", ".bbbbc..", ".ab..bc."]}


def mouse(loaf, y, head, hy, tail, ty, paws, py=13):
    return pet([(TAIL[tail], 1, ty), (PAWS[paws], 3, py), (LOAF[loaf], 2, y), (MOUSE_HEAD[head], 9, hy)])


def mouse_rows():
    idle, move, happy = (
        [mouse("rest", 5, "rest", 8, "curl", 10, "stand"), mouse("rest", 5, "rest", 7, "up", 10, "stand"),
         mouse("rest", 5, "blink", 8, "curl", 10, "stand"), mouse("flat", 6, "rest", 8, "curl", 10, "stand")],
        [mouse("rest", 5, "back", 8, "out", 10, "in"), mouse("flat", 5, "back", 7, "out", 9, "out", 12),
         mouse("rest", 4, "back", 7, "up", 9, "in"), mouse("flat", 6, "back", 8, "up", 10, "out")],
        [mouse("flat", 6, "joy", 8, "curl", 10, "stand"), mouse("tall", 3, "joy", 4, "high", 9, "tip", 12),
         mouse("tall", 2, "joy", 2, "up", 7, "tuck", 10), mouse("flat", 5, "joy", 7, "high", 9, "out", 12)])
    return (worn(idle, [12] * 4, [(8, 12), (8, 11), (8, 12), (8, 12)]),
            worn(move, [12] * 4, [(8, 12), (8, 11), (8, 11), (8, 12)]),
            worn(happy, [12] * 4, [(8, 12), (8, 9), (8, 7), (8, 11)]))


# --- lily hopper: a wide little frog under a lily pad, with the bud for a feather ------------------------


def frog_key(pad, bud, skin, mouth):
    return {"K": INK, **tones("1234", *pad), **tones("qrs", *bud), **tones("abcd", *skin), "m": hx(mouth), "w": BONE[5]}


FROGS = [
    frog_key(MOSS[1:5], ("a84468", "ee90a4", "ffe0d4"), ("2c4a5c", "4c8088", "84bca4", "c8e4b4"), "24324c"),
    frog_key(("1c3c44", "28645c", "4c9470", "90c88c"), ("b45c24", "f4a838", "fff0a0"),
             ("7a3a30", "bc6c2c", "eca840", "fcdc80"), "54242c"),
    frog_key(("3c4c30", "687c38", "a0b048", "dce080"), ("8c6cb0", "ccb0e8", "fff0ff"),
             ("3a1c4c", "643470", "94549c", "c88cc4"), "24102c"),
    frog_key(("2c4468", "44708c", "74a4ac", "b8dcc8"), ("6c80cc", "acc4f4", "f0fcff"),
             ("8c7488", "bca8ac", "e4d8cc", "fffaec"), "5c4460"),
]

PAD = {
    "rest": ["...r......",
             "..qrs.....",
             "..qrr444..",
             ".233333444",
             "2223313344",
             ".11122233."],
    "tilt": ["..r.......",
             ".qrs......",
             ".qrr344...",
             "2333333344",
             "2223313344",
             ".1112223.."],
    "up": ["....r.....",             # flung up by the jump
           "...qrs....",
           "...qrr....",
           ".23333444.",
           "2223313344",
           "1.112223.3"],
    "press": ["...r......",
              "..qrs44...",
              ".2qrr3444.",
              "2222313344",
              "1.11222..3"],
    "bloom": [".r.s.r....",
              ".qrsrq....",
              "..qrq444..",
              ".233333444",
              "2223313344",
              ".11122233."],
}
FROG = {
    "rest": [".bww...cww..",
             ".bwKc.ccwKd.",
             "bbccccccccdd",
             "bmmcccccmmdd",
             "abbmmmmmcccd",
             ".aabbcccccc.",
             "aab......ccd"],
    "gulp": [".bww...cww..",
             ".bwKc.ccwKd.",
             "bbccccccccdd",
             "bmmcccccmmdd",
             "abbmmmmmcccd",
             ".adddddddcc.",
             "aab......ccd"],
    "blink": [".bbc...ccd..",
              ".bKKc.ccKKd.",
              "bbccccccccdd",
              "bmmcccccmmdd",
              "abbmmmmmcccd",
              ".aabbcccccc.",
              "aab......ccd"],
    "crouch": [".bww...cww..",
               ".bwKcccccwKd",
               "bmmcccccccmm",
               "abbmmmmmmmcd",
               "aaabbbccccdd",
               "aab......ccd"],
    "leap": ["..bww..cww..",
             "..bwKcccwKd.",
             "..bbccccccdd",
             "..bmmcccmmd.",
             ".abbbmmmccd.",
             "aab.bbccc.d.",
             "a.........c."],
    "fall": ["..bww..cww..",
             "..bwKcccwKd.",
             "b.bbccccccdd",
             "abbmmcccmmd.",
             "..bbbmmmccd.",
             "...ab..cc...",
             "..ab....cd.."],
    "joy": [".bbc...ccd..",
            ".bKKc.ccKKd.",
            "bbccccccccdd",
            "bmccccccccmd",
            "abmmmmmmmmcd",
            ".aabqqqqccc.",
            "aab......ccd"],
    "joy leap": ["..bbc..ccd..",
                 "b.bKKcccKKdd",
                 "bbbccccccccd",
                 "..bmccccmdd.",
                 "..bbmqqmccd.",
                 ".abbbccccd..",
                 ".a.......cd."],
}


def frog(body, y, pad, px, py):
    return pet([(FROG[body], 2, y), (PAD[pad], px, py)])


def frog_rows():
    idle, move, happy = (
        [frog("rest", 8, "rest", 3, 2), frog("gulp", 8, "rest", 3, 2), frog("rest", 8, "tilt", 3, 2),
         frog("blink", 8, "rest", 3, 2)],
        [frog("crouch", 9, "press", 3, 4), frog("leap", 7, "press", 4, 2), frog("leap", 6, "up", 4, 0),
         frog("fall", 7, "up", 4, 1)],
        [frog("crouch", 9, "press", 3, 4), frog("joy leap", 7, "bloom", 4, 1), frog("joy leap", 6, "bloom", 3, 0),
         frog("joy", 8, "bloom", 3, 2)])
    return (worn(idle, [10] * 4, [(8, 12)] * 4),
            worn(move, [10] * 4, [(8, 12), (8, 12), (8, 11), (8, 12)]),
            worn(happy, [10] * 4, [(8, 12), (8, 12), (8, 11), (8, 12)]))


# --- vigil owlet: a round chick that never puts its lamp down --------------------------------------------


def owl_key(feather, face, beak, iris, brass, lamp):
    return {"K": INK, **tones("1234", *feather), **tones("cd", *face), **tones("ej", beak, iris), **tones("gG", *brass),
            **tones("xXoyw", *lamp)}


OWLS = [
    owl_key(("3c2436", "6b4148", "a06c4c", "d0a070"), ("dcc09c", "fff0cc"), "f28a34", "fcc658", GOLD[1:3], EMBER[1:]),
    owl_key(("5c6488", "94a0bc", "ccd8e0", "f8fcf8"), ("dce4ec", "ffffff"), "6c6080", "74b8f0", ("3c4468", "6c80a8"),
            ("284c94", "4484cc", "84c4fc", "c8ecff", "ffffff")),
    owl_key(("161226", "2a2238", "443850", "6c5c70"), ("7c6878", "b09c9c"), "e86c38", "ff9c4c", ("5e1c3a", "a04438"),
            ("6c1c30", "b43830", "f06c34", "ffac5c", "ffecb0")),
    owl_key(("70385c", "a85c74", "dc9490", "fcccb0"), ("fce0d0", "fffaf0"), "d86030", "e86888", ("6c4480", "a070b0"),
            ("8c3058", "d0586c", "ff9890", "ffccb8", "fffaf0")),
]

OWL = {
    "rest": [".2......4.",
             ".23333344.",
             "2dddd3dddd",
             "2djKd3djKd",
             "2dKKdedKKd",
             "22ddceecd3",
             "223cc3cc34",
             ".223c3c33."],
    "blink": [".2......4.",
              ".23333344.",
              "2dddd3dddd",
              "2dddd3dddd",
              "2dKKdedKKd",
              "22ddceecd3",
              "223cc3cc34",
              ".223c3c33."],
    "fluff": [".2......4.",
              ".23333344.",
              "2dddd3dddd",
              "2djKd3djKd",
              "2dKKdedKKd",
              "2ddcceeccd",
              "23cc3cc3c4",
              "2233c3cc34"],
    "joy": [".2......4.",
            ".23333344.",
            "2dddd3dddd",
            "2ddKd3dKdd",
            "2dKdKeKdKd",
            "22ddceecd3",
            "223cc3cc34",
            ".223c3c33."],
}
# folded at the sides, thrown up, level, beating down
OWL_WINGS = {
    "fold": (["12", "12", "12", ".1"], ["33", "32", "32", "2."]),
    "up": (["2...", "22..", "122.", "1222", ".122"], ["...4", "..44", ".443", "4433", "332."]),
    "level": (["2222", "1222", ".1.1"], ["3444", "3334", "2.2."]),
    "down": (["..22", ".122", ".122", "121.", "1..."], ["33..", "334.", "334.", ".334", "...3"]),
}
LAMP = {"still": [".gG.", "gGGG", "gywG", "goyG"], "left": [".gG.", "gGGG", "gwyG", "gyoG"],
        "bright": [".gG.", "gGGG", "ywwy", "oyyo"]}


def owl(face, y, wings, wy, lamp, lx, x=3):
    left, right = OWL_WINGS[wings]
    return pet([(["e..e"], x + 3, y + 8), (LAMP[lamp], lx, y + 9), (OWL[face], x, y), (left, 1, y + wy),
                (right, 15 - len(right[0]), y + wy)])


def owl_rows():
    idle, move, happy = (
        [owl("rest", 1, "fold", 4, "still", 6), owl("fluff", 2, "down", 4, "left", 6),
         owl("rest", 1, "fold", 4, "still", 6), owl("blink", 1, "fold", 5, "left", 7)],
        [owl("rest", 2, "up", 1, "left", 5), owl("rest", 1, "level", 4, "still", 5),
         owl("rest", 1, "down", 4, "left", 6), owl("rest", 1, "level", 4, "still", 6)],
        [owl("joy", 2, "down", 4, "still", 6), owl("joy", 1, "up", 1, "bright", 7),
         owl("joy", 2, "level", 3, "bright", 6), owl("joy", 1, "up", 1, "bright", 5)])
    return (worn(idle, [8] * 4, [(8, 7), (8, 8), (8, 7), (8, 7)]),
            worn(move, [8] * 4, [(8, 8), (8, 7), (8, 7), (8, 7)]),
            worn(happy, [8] * 4, [(8, 8), (8, 7), (8, 8), (8, 7)]))


PETS = {"wickling": Species(wick_rows, WICKS, "5Xoyw"),
        "crumb_mouse": Species(mouse_rows, MICE),
        "lily_hopper": Species(frog_rows, FROGS),
        "vigil_owl": Species(owl_rows, OWLS, "jXoyw")}
