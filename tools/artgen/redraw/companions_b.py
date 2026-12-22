"""Pets that keep to the ground: pot-lid crab, moss sprite, pebble snail, ember newt; and the two
that drift low over it: breath wisp and fathom ray. Stamps and keys as in companions_a.py.
"""
from __future__ import annotations

from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, STEEL, STONE, TEAL, WOOD, hx
from redraw.companions_kit import Species, pet, tones, worn

# --- pot-lid crab: wears a dented lid with a brass knob ---------------------------------------------
def crab_key(lid, knob, shell):
    return {"K": INK, **tones("1234", *lid), **tones("gh", *knob), **tones("abcd", *shell), "w": BONE[5]}


CRABS = [
    crab_key(STEEL[1:5], GOLD[2:4], CRIMSON[1:5]),
    crab_key(("4a2434", "7c4038", "b06c4a", "e0a474"), ("a48f86", "f1e8c8"), ("232c50", "3c5074", "6484a4", "a0c4cc")),
    crab_key(("6d5a68", "a48f86", "d3c3a2", "f1e8c8"), ("98303e", "e06a4c"), ("1c4438", "36683c", "649a40", "acd05c")),
    crab_key(("74402c", "b3712c", "e3a83c", "f9d96c"), ("93a5b2", "ecf4f0"), ("2a1a3c", "48305c", "705084", "a47cac")),
]

LID = ["...hh....",
       "...gg....",
       "..23344..",
       ".2233334.",
       "222333334",
       "111111111"]
LID_BACK = [".hh......",           # tipped backwards, then forwards: it rattles on the shell
            ".gg......",
            ".233344..",
            "22333334.",
            "112233333",
            "..1111111"]
LID_FRONT = [".....hh..",
             ".....gg..",
             "..223344.",
             ".22333344",
             "222333311",
             "1111111.."]
CRAB_BODY = [".bccwcwc.", "bbccKcKcc", ".abbbbbb."]
CRAB_BLINK = [".bcccccc.", "bbccKcKcc", ".abbbbbb."]
CLAW_UP = [".d..", "Kd.d", "KcdK", "Kccd", ".Kc.", "..c."]
CLAW_SHUT = ["....", ".dd.", "Kcdd", "Kccd", ".Kc.", "..c."]
CLAW_LOW = ["....", "....", "Kd.d", "KcdK", "Kccd", ".cc."]
CLAW_FAR = {"rest": ["b..", "bb.", ".bb"], "low": ["...", "bb.", "bbb"]}
CRAB_LEGS = {"stand": [".bb....cc.", "b..b..c..c", "a..a..b..b"],
             "in": ["..bb..cc..", ".b.b..c.c.", ".a..aa..b."],
             "out": [".bb....cc.", "b.b....c.c", "a..a....bb"],
             "swap": [".bbb..cc..", "b..b..cc..", "aa..a.b.b."]}


def crab(lid, ly, by, legs, claw=CLAW_UP, cy=4, far="rest", body=CRAB_BODY):
    return pet([(CRAB_LEGS[legs], 2, 12), (CLAW_FAR[far], 2, by - 1), (body, 3, by), (lid, 2, ly),
                (claw, 10, cy)])


CRAB_JOY = ["..wc.wcd.", ".bwKcwKc.", "bbcccccdd", ".abKKKbb."]
CLAW_FAR["up"] = ["c.c", "cb.", ".b.", ".bb", "..b"]
CLAW_FAR["snap"] = ["...", ".cc", "cb.", ".bb", "..b"]


def crab_cheer(lid, ly, up, legs):
    """Both claws in the air, snapping in turn, and the lid thrown up and caught."""
    return pet([(CRAB_LEGS[legs], 2, 12), (CLAW_FAR["up" if up else "snap"], 2, 5), (CRAB_JOY, 3, 8), (lid, 2, ly),
                (CLAW_SHUT if up else CLAW_UP, 10, 3)])


def crab_rows():
    idle, move, happy = (
        [crab(LID, 3, 9, "stand", cy=5), crab(LID, 2, 9, "stand", cy=4),
         crab(LID, 2, 9, "stand", CLAW_SHUT, 4, "low"),
         crab(LID, 3, 9, "stand", CLAW_LOW, 5, "low", CRAB_BLINK)],
        [crab(LID, 3, 9, "in", CLAW_UP, 5), crab(LID_BACK, 2, 9, "out", CLAW_LOW, 4, "low"),
         crab(LID, 2, 9, "swap", CLAW_SHUT, 5), crab(LID_FRONT, 2, 9, "out", CLAW_UP, 4, "low")],
        [crab(LID, 3, 9, "out", CLAW_LOW, 5, "low", CRAB_BLINK), crab_cheer(LID, 1, True, "stand"),
         crab_cheer(LID_BACK, 1, False, "in"), crab_cheer(LID_FRONT, 2, True, "stand")])
    return (worn(idle, [6] * 4, [(7, 11)] * 4),
            worn(move, [6, 4, 6, 8], [(7, 11)] * 4),
            worn(happy, [6, 6, 4, 8], [(7, 11)] * 4))


# --- moss sprite: a ball of moss with a face in it and three lit sprouts ------------------------------
def sprite_key(moss, sprout, hollow, eyes, feet):
    """n is the hollow its face looks out of; asleep only a glimmer (k) is left of the eyes (t T)."""
    return {**tones("12345", *moss), "w": hx(sprout), **tones("Kn", *hollow), **tones("ktT", *eyes), **tones("pq", *feet)}


SPRITES = [
    sprite_key(MOSS[1:], "f2ffc4", ("10202a", "1a3338"), (TEAL[2], TEAL[4], TEAL[5]), WOOD[2:4]),
    sprite_key(("4a1e2c", "8a3a2c", "c4682e", "eca440", "ffdc80"), "fff6c0", ("200c1c", "3a1626"),
               ("8c4a2c", "fcb450", "fff0a8"), ("3f4362", "5c6680")),
    sprite_key(("33285a", "553c86", "845eb0", "b88cd4", "ecc4f0"), "ffeafa", ("120c2a", "20163e"),
               ("5c4a8c", "c898f4", "f6e4ff"), ("6e3b34", "9c5e3c")),
    sprite_key(("3c5078", "6888a8", "9cc0d0", "d4ecec", "f2fffc"), "ffffff", ("14203c", "223458"),
               ("3c78a0", "7cd0f0", "e0faff"), ("4a4470", "706c98")),
]

MOSS_BALL = ["...3344...",
             ".23334444.",
             "2233334443",
             "22nnnnnnn3",
             "12nnTnnTn3",
             "12nntnntn2",
             ".12nnnnn2.",
             "..122222.."]
MOSS_BLINK = MOSS_BALL[:4] + ["12nnnnnnn3", "12nttnttn2"] + MOSS_BALL[6:]
MOSS_FLAT = ["...33344....",
             ".2233344444.",
             "222333344433",
             "22nnnnnnnnn3",
             "12nTTnnTTnn2",
             ".12nnnnnnn2.",
             "..12222222.."]
MOSS_TALL = ["..3344..",
             ".233444.",
             "22333443",
             "22333443",
             "2nnnnnn3",
             "2nnTnTn3",
             "2nntntn3",
             "12nnnn2.",
             ".122222."]
SPROUTS = {
    "up": ["....5...", "5...w..5", "w...3..w", ".3..3.3."],
    "right": [".....5..", ".5...w..5", ".w..3...w", "..3.3.33"],
    "back": ["...5....", "5..w...5.", "w...3.w", ".33.3.3."],
    "flat": ["5...5....5", "w3..w...3w", "..3.3.33.."],
    "swept": ["5...5...", "w3..w..5", "..3..3.w", "...3.33."],
}
FEET = {"stand": ["qq..qq"], "tuck": ["pp.qq."], "wide": ["qq....qq"], "off": ["p...q."]}


def sprite(ball, x, y, sprouts, sx, sy, feet, fx, fy=14):
    return pet([(SPROUTS[sprouts], sx, sy), (FEET[feet], fx, fy), (ball, x, y)])


MOSS_JOY = MOSS_BALL[:4] + ["12nTnnnTn3", "12TnTnTnT2"] + MOSS_BALL[6:]
MOSS_JOY_TALL = MOSS_TALL[:4] + ["2nnnnnn3", "2nTnnTn3", "2TnTTnT3"] + MOSS_TALL[7:]
SPROUTS["bloom"] = [".5....5..", "5w5..5w5.", ".5.5..5..", ".35w5.3..", "..353.3.."]      # it flowers for joy
SPROUTS["bloom wide"] = [".5......5.", "5w5.5..5w5", ".5.5w5..5.", "..3.5.33.."]


def sprite_rows():
    idle, move, happy = (
        [sprite(MOSS_BALL, 3, 6, "up", 4, 3, "stand", 5), sprite(MOSS_FLAT, 2, 7, "right", 4, 4, "stand", 5),
         sprite(MOSS_BALL, 3, 6, "back", 4, 3, "stand", 5), sprite(MOSS_BLINK, 3, 6, "up", 4, 3, "stand", 5)],
        [sprite(MOSS_FLAT, 2, 7, "flat", 3, 5, "wide", 4), sprite(MOSS_TALL, 4, 5, "swept", 3, 2, "off", 5, 14),
         sprite(MOSS_BALL, 3, 4, "swept", 3, 2, "tuck", 5, 12), sprite(MOSS_BALL, 3, 6, "up", 4, 2, "stand", 5)],
        [sprite(MOSS_FLAT, 2, 7, "flat", 3, 5, "wide", 4), sprite(MOSS_JOY_TALL, 4, 5, "bloom", 4, 1, "off", 5, 14),
         sprite(MOSS_JOY, 3, 4, "bloom", 4, 1, "tuck", 5, 12), sprite(MOSS_JOY, 3, 6, "bloom wide", 3, 3, "wide", 4)])
    return (worn(idle, [(8, 5), (8, 6), (8, 5), (8, 5)], [(8, 12)] * 4),
            worn(move, [(8, 6), (8, 4), (8, 3), (8, 5)], [(8, 12), (8, 12), (8, 10), (8, 12)]),
            worn(happy, [(8, 6), (8, 4), (8, 3), (8, 5)], [(8, 12), (8, 12), (8, 10), (8, 12)]))


# --- pebble snail: a river stone with a spiral, and somebody inside ------------------------------------
def snail_key(shell, body, pupil):
    return {"K": INK, **tones("12345", *shell), **tones("bcde", *body), "w": BONE[5], "v": hx(pupil)}


SNAILS = [
    snail_key(STONE[1:], ("8f6a5e", *BONE[2:5]), "6a4a8e"),
    snail_key(("6a2c4c", "a4586c", "d08c94", "f0c0b8", "feece0"), ("4c4468", "76709a", "a4a4c4", "d4d4e0"), "8c3460"),
    snail_key(("0c3034", "14564a", "288058", "5cb878", "b8e8a4"), ("48343a", "745c50", "a4886c", "d4b890"), "1c5c48"),
    snail_key(("6a3830", "985e3a", "c89450", "ecc480", "fdeebc"), ("283654", "446078", "7090a0", "a4c0c0"), "2c4a78"),
]

SHELL = ["..3444..",
         ".334455.",
         "33111444",
         "23122144",
         "23131134",
         "22133313",
         "12211133",
         ".122222."]

# neck, eyes on stalks and foot; the shell sits on top
SNAIL_BODY = {
    "rest": ["........w.ww", "........v.wv", "........c.d.", "........c.d.", "........cdd.", "........cdde",
             "........cddd", "........cdbd", "........cdd.", "........cdd.", ".cccccccddd.", "bbbbbbbbccc."],
    "wink": ["..........ww", "..........wv", "..........d.", "........w.d.", "........vdd.", "........cdde",
             "........cddd", "........cdbd", "........cdd.", "........cdd.", ".cccccccddd.", "bbbbbbbbccc."],
    "sway": [".......w.ww.", ".......v.wv.", "........c.d.", "........c.d.", "........cdd.", "........cdde",
             "........cddd", "........cdbd", "........cdd.", "........cdd.", ".cccccccddd.", "bbbbbbbbccc."],
    "graze": ["........w.ww", "........v.wv", "........c.d.", "........cdd.", "........cdde", "........cddd",
              "........cdbd", ".cccccccddd.", "bbbbbbbbccc."],
    "reach": [".......w.ww.", ".......v.wv.", "........c.d.", "........cdde", "ccccccccdddd", "bbbbbbbbbccb"],
    "pull": ["......w.ww..", "......v.wv..", ".......c.d..", ".......c.d..", ".......cdd..", ".......cdde.",
             ".......cddd.", "..cccccddbd.", ".ccc..cddd..", "bcc....bccc.", "bb......bbb."],
    "gather": ["........w.ww", "........v.wv", "........c.d.", "........c.d.", "........cdd.", "........cdde",
               "........cddd", ".......ccdbd", "..ccccccddd.", "..cc..bcdd..", "..bb..bbccc."],
}


def snail(body, sx, sy):
    art = SNAIL_BODY[body]
    return pet([(art, 2, 15 - len(art)), (SHELL, sx, sy)])


# gone into the shell with a start, then up on tiptoe with both eyes as far apart as they go
SNAIL_BODY["hide"] = ["..........w.", "........w.v.", "........vcd.", "........cddd", ".cccccccdddd", "bbbbbbbbbccb"]
SNAIL_BODY["wide"] = ["......ww..ww", "......wv..wv", ".......c..d.", ".......c..d.", "........cdd.", "........cddd",
                      "........ddde", "........dbdb", "........cbbd", "........cdd.", "........cdd.", ".cccccccddd.",
                      "bbbbbbbbccc."]
SNAIL_BODY["back"] = ["....ww..ww..", "....wv..wv..", ".....c..d...", "......c.d...", ".......cdd..", "........cddd",
                       "........ddde", "........dbdb", "........cbbd", "........cdd.", "........cdd.", "..ccccccddd.",
                       "bbb..bbbccc."]


def snail_rows():
    idle, move, happy = (
        [snail("rest", 2, 6), snail("sway", 2, 5), snail("wink", 2, 6), snail("graze", 2, 6)],
        [snail("rest", 2, 6), snail("reach", 2, 6), snail("pull", 2, 5), snail("gather", 2, 5)],
        [snail("hide", 2, 6), snail("wide", 2, 5), snail("back", 2, 4), snail("wide", 2, 6)])
    return (worn(idle, [11] * 4, [(11, 11), (11, 11), (11, 11), (10, 12)], "wv"),
            worn(move, [11, 11, 10, 11], [(11, 11), (10, 12), (10, 12), (11, 11)], "wv"),
            worn(happy, [11, 11, 10, 11], [(10, 12), (11, 11), (11, 11), (11, 11)], "wv"))


# --- ember newt: a flat soot-black salamander, seen a little from above so all four legs splay ---------
def newt_key(skin, heat):
    return {"K": INK, **tones("1234", *skin), **tones("croy", *heat)}


NEWTS = [
    newt_key(("2a2036", "43384c", "63566a", "8c7e88"), EMBER[1:5]),
    newt_key(("1a2046", "2c3a6e", "4a68a0", "84acd0"), ("2c4cc0", "3c84f0", "7cd0ff", "e0f8ff")),
    newt_key(("421c2c", "7c382e", "b4623a", "e8a05c"), ("b04a1c", "f08420", "ffd450", "fff8c0")),
    newt_key(("5c5068", "948896", "c4bab8", "f0e8d8"), ("8c1c48", "d43058", "ff5c70", "ffb8b0")),
]

NEWT_IDLE = [
    ["............",
     "...2...2....",
     "....2..2444.",
     "...33o33yK44",
     "cr233o33o334",
     "rc.11222.333",
     "...3....3...",
     "..33...33..."],
    ["............",
     "...2...2....",
     "....333.444.",
     "..233oo3yK44",
     "rr233o33o334",
     "rr.11222.333",
     "...3....3...",
     "..33...33..."],
    ["............",
     "...2...2....",
     "....333.444.",
     "...33oo3yK44",
     "..233o33o334",
     "rr211222.333",
     "cr.3....3...",
     "..33...33..."],
    ["............",
     "...2...2....",
     "....2..2444.",
     "...33o334444",
     "..233o33oKK4",
     "cr211222.333",
     "rc.3....3...",
     "..33...33..."],
]
# the crawl: legs pull in diagonal pairs, chest and tail bend to opposite sides
NEWT_MOVE = [
    ["............",
     "..2......2..",
     "...2..224444",
     "...33o33yK44",
     "..233o33o334",
     "cr21122..33.",
     "rc...3.3....",
     ".....33.3..."],
    ["............",
     "...2...2444.",
     "...22.33yK44",
     "..233o33o334",
     "cr2333o3.33.",
     "rc.1122.....",
     "...3....3...",
     "...33...33.."],
    ["............",
     "....2.2.....",
     "cr..2..2444.",
     "rc333o33yK44",
     "..233o33o334",
     "...11222.333",
     "..3.....3...",
     ".33.....33.."],
    ["............",
     "...2...2....",
     "...2..2.....",
     "cr233o3.444.",
     "rc333o33yK44",
     "...1122oo334",
     "..3....3.333",
     ".33...33...."],
]


NEWT_HAPPY = [                # a crouch, then up on its hind legs, waving, its tail alight
    ["............",
     "............",
     "............",
     "............",
     "............",
     "............",
     "....333.444.",
     "...33oo34444",
     "r.233o33KKK4",
     "crr22222.333",
     ".r.33...33..",
     "............"],
    ["............",
     "......444...",
     ".....34444..",
     ".....3KK444.",
     "...3.33333..",
     "...333o3.3..",
     ".....2oo333.",
     ".o...23o3...",
     "ry...223....",
     "rr..2233....",
     ".rr222233...",
     "...33..33..."],
    ["............",
     "..3...444...",
     "..3..34444.3",
     "...3.3KK4443",
     "...333333.3.",
     ".....3oo33..",
     "o....2oo3...",
     "yo...23o3...",
     "oyr..223....",
     ".rr.2233....",
     "..r222233...",
     "...33..33..."],
    ["............",
     ".......444..",
     "......34444.",
     "...3..3KK444",
     "...33333333.",
     ".....33o3.3.",
     ".....2oo333.",
     "o....23o3...",
     "yo..2233....",
     "or..2233....",
     ".rr222233...",
     "...33..33..."],
]


def newt_rows():
    idle, move, happy = ([pet([(art, 2, y)]) for art, y in zip(row, ys)]
                         for row, ys in ((NEWT_IDLE, [7] * 4), (NEWT_MOVE, [7] * 4), (NEWT_HAPPY, [4, 3, 3, 3])))
    return (worn(idle, [11] * 4, [(9, 10)] * 4),
            worn(move, [11] * 4, [(9, 10), (9, 10), (9, 10), (9, 11)]),
            worn(happy, [11, 9, 9, 10], [(9, 11), (8, 8), (8, 8), (8, 8)]))


# --- breath wisp: a curl of pale breath with gill-lights --------------------------------------------------
def wisp_key(breath, night, eye, gills):
    """night: the lightest tone it keeps in its sleep (6)."""
    return {**tones("12345", *breath), "6": hx(night), **tones("n", eye), **tones("tTU", *gills)}


WISPS = [
    wisp_key(("4a5676", "7f95b0", "b4cbd6", "e2f0ee", "f4fbf2"), "cbdfe2", TEAL[1], TEAL[3:]),
    wisp_key(("33285c", "5a4a92", "8c7ac4", "bcaae8", "e4d8fc"), "a898d8", "1c1040", ("b04ca8", "f090d4", "ffd8f4")),
    wisp_key(("6c3a48", "ac6c54", "e0a474", "f8d49c", "fff2cc"), "ecbe88", "5a2430", ("d4602c", "ff9c40", "ffe08c")),
    wisp_key(("16203e", "263a64", "3e5c8c", "6488b4", "94b8d4"), "50749f", "0a1028", ("c08c28", "ffd860", "fffbc8")),
]

WISP_HEAD = ["...3444...",
             ".33445555.",
             "2334455555",
             "2334nn5nn5",
             "2334tT5tT4",
             "2233445544",
             ".22334444.",
             "...22333.."]
WISP_BLINK = WISP_HEAD[:3] + ["2334455555", "2334nn5nn4"] + WISP_HEAD[5:]
WISP_FAST = ["...344..",
             ".334455.",
             "33445555",
             "3344nn5n",
             "2334tT5t",
             "22334554",
             ".223344.",
             "...222.."]
CURL = {"right": ["..33.", ".3..4", ".3..."], "left": [".33..", "3..4.", "...4."], "up": ["...4.", "..4..", ".34.."]}
WISP_TAIL = {
    "a": ["....2233", "2...223.", ".2222..."],
    "b": ["....2233", ".2..222.", "..222..."],
    "c": ["....2233", "2..222..", ".222...."],
    "hook up": [".33....", "3..3...", "3......", "33.....", ".333333", "..22222"],
    "out": ["33.....", "2333...", "..23333", "....222"],
    "hook down": ["..33333", ".333222", "33.....", "2......", "2..2...", ".22...."],
    "in": ["....333", "..33332", "3332...", "22....."],
}
GILLS = {"rest": ["T..", ".T.", "T.."], "flare": ["TU.", "..U", "TU."], "fast": ["T.", "UT", "T."]}


def wisp(head, x, y, curl, cx, tail, ty, gills="rest"):
    gx = 2 if x == 3 else x - 1
    return pet([(WISP_TAIL[tail], 2 if x > 3 else 4, ty), (CURL[curl], cx, y - 2), (head, x, y),
                (GILLS[gills], gx, y + 3)])


WISP_JOY = WISP_HEAD[:3] + ["23344n55n5", "2334n5nn5n", "2233T5445T"] + WISP_HEAD[6:]


def wisp_loop(head, x, y, tail, tx, ty):
    """Looping the loop: the tail draws the circle."""
    return pet([(tail, tx, ty), (head, x, y)])


LOOP_UP = ["..333....", ".3...3...", "2.....33.", "2........", "3........", "33.......", ".33......", "..333....", "....333.."]
LOOP_OVER = ["........33.", "..........3", "..........3", "..........2", ".........32", "2.......32.", "32.....33..", ".33333333..",
             "..222233..."]


def wisp_rows():
    idle, move, happy = (
        [wisp(WISP_HEAD, 3, 4, "right", 6, "a", 12), wisp(WISP_HEAD, 3, 4, "up", 6, "b", 12, "flare"),
         wisp(WISP_HEAD, 3, 4, "left", 6, "c", 12, "flare"), wisp(WISP_BLINK, 3, 4, "up", 6, "b", 12)],
        [wisp(WISP_FAST, 6, 5, "left", 8, "hook up", 5, "fast"), wisp(WISP_FAST, 6, 4, "left", 7, "out", 7, "fast"),
         wisp(WISP_FAST, 6, 4, "up", 8, "hook down", 8, "fast"), wisp(WISP_FAST, 6, 5, "left", 7, "in", 7, "fast")],
        [wisp(WISP_JOY, 3, 5, "left", 6, "b", 12, "flare"), wisp_loop(WISP_JOY, 4, 6, LOOP_UP, 1, 2),
         wisp_loop(WISP_JOY, 2, 2, LOOP_OVER, 4, 5), wisp(WISP_JOY, 3, 4, "right", 6, "a", 12, "flare")])
    return (worn(idle, [(8, 3)] * 4, [(8, 11)] * 4),
            worn(move, [(10, 4), (10, 3), (10, 3), (10, 4)], [(10, 12), (10, 11), (10, 11), (10, 12)]),
            worn(happy, [(8, 4), (9, 5), (7, 1), (8, 3)], [(8, 12), (9, 13), (7, 9), (8, 11)]))


# --- fathom ray: a lantern-ray from the deep, wings rippling, a lamp in the breast ----------------------------
def ray_key(skin, tail, lamp, eye):
    return {"K": INK, **tones("1234", *skin), **tones("pq", *tail), **tones("xXoyw", *lamp), **tones("T", eye)}


RAYS = [
    ray_key(("2c3358", "4a5f88", "6f92ae", "a9cdd2"), ("8c4668", "c9687c"), EMBER[1:], TEAL[5]),
    ray_key(("5a2044", "9c3c50", "dc705c", "ffb888"), ("2f5474", "5490a8"), ("8a4a30", "c87830", "f8b03c", "ffe878", "fffcd8"),
            "fff4d8"),
    ray_key(("16343a", "2c5c40", "5c8c40", "a8cc5c"), ("6e3b34", "b87c44"), ("1c6a50", "2c9c58", "68d468", "c4fc94", "fbffe0"),
            "f0ffc8"),
    ray_key(("504e7c", "8488b4", "bcc6e0", "f0f2fa"), ("5c4a94", "9080cc"), ("40409c", "5458c8", "7c88f4", "c0d0ff", "ffffff"),
            "3c3c8c"),
]

# the wings beat towards and away from us: full span, half, cupped, and curling forward
RAY_WINGS = {
    "span": ["..23........", "..1234......", "...12344....", "....223344..", "....2233334.", "....2yo33T34",
             "....2wyo333.", "....2yo33T34", "....1222333.", "....112223..", "...11122....", "..1112......",
             "..11........"],
    "half": ["...234......", "....12344...", "....1223344.", "....2233333.", "....2yo33T34", "....2wyo333.",
             "....2yo33T34", "....1222333.", "....1112223.", "....11122...", "...111......"],
    "cup": [".....2344...", "....223344..", "...22333333.", "...22yo33T34", "...12wyo333.", "...12yo33T34",
            "....112233..", ".....1111..."],
    "curl": ["......34....", ".....2334...", "....122344..", "....2233334.", "....2yo33T34", "....2wyo333.",
             "....2yo33T34", "....1222333.", "....112223..", ".....1122...", "......11...."],
}
RAY_TAIL = {"up": ["q....", ".q...", "..qpp"], "down": ["..qpp", ".q...", "q...."], "s": [".q...", "q.q..", "...pp"],
            "z": ["...pp", "q.q..", ".q..."]}


def ray(wings, y, tail):
    art = RAY_WINGS[wings]
    mid = y + next(i for i, row in enumerate(art) if "w" in row)     # the tail grows from the lamp's row
    up = tail in ("up", "s")
    return pet([(RAY_TAIL[tail], 2, mid - 2 if up else mid), (art, 2, y)])


# the barrel roll: wings wide and the lamp blazing, on edge, belly up, on edge again
RAY_WINGS["joy"] = [*RAY_WINGS["span"][:4], "....22yo333.", "....2ywy3K34", "...oywwwy33.", "....2ywy3K34", "....12yo333.",
                    *RAY_WINGS["span"][9:]]
RAY_WINGS["edge"] = ["......3344..", "..222yy33344", "112233w33K34", "...1122y333.", ".....1122..."]
RAY_WINGS["belly"] = ["..34........", "..4444......", "...44444....", "....444444..", "....34yo444.", "....3ywy4444",
                      "....ywwwy4K4", "....3ywy4444", "....33yo444.", "....333333..", "...33333....", "..3332......",
                      "..32........"]


def ray_rows():
    idle, move, happy = (
        [ray("half", 3, "up"), ray("span", 2, "s"), ray("half", 3, "down"), ray("curl", 3, "z")],
        [ray("span", 2, "up"), ray("half", 3, "s"), ray("cup", 5, "down"), ray("curl", 3, "z")],
        [ray("joy", 2, "up"), ray("edge", 6, "down"), ray("belly", 2, "s"), ray("edge", 5, "up")])
    return (worn(idle, [11] * 4, [10] * 4),
            worn(move, [11] * 4, [10] * 4),
            worn(happy, [11] * 4, [10] * 4))


PETS = {"potlid_crab": Species(crab_rows, CRABS, "w"),
        "moss_sprite": Species(sprite_rows, SPRITES, "5wtT"),
        "pebble_snail": Species(snail_rows, SNAILS, "w"),
        "ember_newt": Species(newt_rows, NEWTS, "roy"),
        "breath_wisp": Species(wisp_rows, WISPS, "TU"),
        "fathom_ray": Species(ray_rows, RAYS, "XoywT")}
