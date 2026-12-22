"""Pets that keep to the ground: pot-lid crab, moss sprite, pebble snail, ember newt; and the two
that drift low over it: breath wisp and fathom ray. Stamps as in companions_a.py.
"""
from __future__ import annotations

from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, STEEL, STONE, TEAL, WOOD, hx
from redraw.companions_kit import files, pet

# --- pot-lid crab: wears a dented lid with a brass knob ---------------------------------------------
CRAB = {"K": INK, "1": STEEL[1], "2": STEEL[2], "3": STEEL[3], "4": STEEL[4], "g": GOLD[2], "h": GOLD[3],
        "a": CRIMSON[1], "b": CRIMSON[2], "c": CRIMSON[3], "d": CRIMSON[4], "w": BONE[5]}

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
                (claw, 10, cy)], CRAB)


def crab_rows():
    return ([crab(LID, 3, 9, "stand", cy=5), crab(LID, 2, 9, "stand", cy=4),
             crab(LID, 2, 9, "stand", CLAW_SHUT, 4, "low"),
             crab(LID, 3, 9, "stand", CLAW_LOW, 5, "low", CRAB_BLINK)],
            [crab(LID, 3, 9, "in", CLAW_UP, 5), crab(LID_BACK, 2, 9, "out", CLAW_LOW, 4, "low"),
             crab(LID, 2, 9, "swap", CLAW_SHUT, 5), crab(LID_FRONT, 2, 9, "out", CLAW_UP, 4, "low")])


# --- moss sprite: a ball of moss with a face in it and three lit sprouts ------------------------------
SPRITE = {"K": hx("10202a"), "1": MOSS[1], "2": MOSS[2], "3": MOSS[3], "4": MOSS[4], "5": MOSS[5],
          "t": TEAL[4], "T": TEAL[5], "p": WOOD[2], "q": WOOD[3], "n": hx("1a3338"), "w": hx("f2ffc4")}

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
    return pet([(SPROUTS[sprouts], sx, sy), (FEET[feet], fx, fy), (ball, x, y)], SPRITE)


def sprite_rows():
    return ([sprite(MOSS_BALL, 3, 6, "up", 4, 3, "stand", 5), sprite(MOSS_FLAT, 2, 7, "right", 4, 4, "stand", 5),
             sprite(MOSS_BALL, 3, 6, "back", 4, 3, "stand", 5), sprite(MOSS_BLINK, 3, 6, "up", 4, 3, "stand", 5)],
            [sprite(MOSS_FLAT, 2, 7, "flat", 3, 5, "wide", 4), sprite(MOSS_TALL, 4, 5, "swept", 3, 2, "off", 5, 14),
             sprite(MOSS_BALL, 3, 4, "swept", 3, 2, "tuck", 5, 12), sprite(MOSS_BALL, 3, 6, "up", 4, 2, "stand", 5)])


# --- pebble snail: a river stone with a spiral, and somebody inside ------------------------------------
SNAIL = {"K": INK, "1": STONE[1], "2": STONE[2], "3": STONE[3], "4": STONE[4], "5": STONE[5],
         "b": hx("8f6a5e"), "c": BONE[2], "d": BONE[3], "e": BONE[4], "w": BONE[5],
         "v": hx("6a4a8e")}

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
    return pet([(art, 2, 15 - len(art)), (SHELL, sx, sy)], SNAIL)


def snail_rows():
    return ([snail("rest", 2, 6), snail("sway", 2, 5), snail("wink", 2, 6), snail("graze", 2, 6)],
            [snail("rest", 2, 6), snail("reach", 2, 6), snail("pull", 2, 5), snail("gather", 2, 5)])


# --- ember newt: a flat soot-black salamander, seen a little from above so all four legs splay ---------
NEWT = {"K": INK, "1": hx("2a2036"), "2": hx("43384c"), "3": hx("63566a"), "4": hx("8c7e88"),
        "c": EMBER[1], "r": EMBER[2], "o": EMBER[3], "y": EMBER[4]}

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


def newt_rows():
    return [[pet([(art, 2, 7)], NEWT) for art in row] for row in (NEWT_IDLE, NEWT_MOVE)]


# --- breath wisp: a curl of pale breath with gill-lights --------------------------------------------------
WISP = {"n": TEAL[1], "1": hx("4a5676"), "2": hx("7f95b0"), "3": hx("b4cbd6"), "4": hx("e2f0ee"), "5": hx("f4fbf2"),
        "t": TEAL[3], "T": TEAL[4], "U": TEAL[5]}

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
                (GILLS[gills], gx, y + 3)], WISP)


def wisp_rows():
    return ([wisp(WISP_HEAD, 3, 4, "right", 6, "a", 12), wisp(WISP_HEAD, 3, 4, "up", 6, "b", 12, "flare"),
             wisp(WISP_HEAD, 3, 4, "left", 6, "c", 12, "flare"), wisp(WISP_BLINK, 3, 4, "up", 6, "b", 12)],
            [wisp(WISP_FAST, 6, 5, "left", 8, "hook up", 5, "fast"), wisp(WISP_FAST, 6, 4, "left", 7, "out", 7, "fast"),
             wisp(WISP_FAST, 6, 4, "up", 8, "hook down", 8, "fast"), wisp(WISP_FAST, 6, 5, "left", 7, "in", 7, "fast")])


# --- fathom ray: a lantern-ray from the deep, wings rippling, a lamp in the breast ----------------------------
RAY = {"K": INK, "1": hx("2c3358"), "2": hx("4a5f88"), "3": hx("6f92ae"), "4": hx("a9cdd2"),
       "p": hx("8c4668"), "q": hx("c9687c"), "o": EMBER[3], "y": EMBER[4], "w": EMBER[5], "T": TEAL[5]}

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
    return pet([(RAY_TAIL[tail], 2, mid - 2 if up else mid), (art, 2, y)], RAY)


def ray_rows():
    return ([ray("half", 3, "up"), ray("span", 2, "s"), ray("half", 3, "down"), ray("curl", 3, "z")],
            [ray("span", 2, "up"), ray("half", 3, "s"), ray("cup", 5, "down"), ray("curl", 3, "z")])


FILES = {**files("potlid_crab", crab_rows, [BONE[5]]),
         **files("moss_sprite", sprite_rows, [MOSS[5], SPRITE["w"], TEAL[4], TEAL[5]]),
         **files("pebble_snail", snail_rows, [BONE[5]]),
         **files("ember_newt", newt_rows, EMBER[2:]),
         **files("breath_wisp", wisp_rows, TEAL[4:]),
         **files("fathom_ray", ray_rows, [*EMBER[3:], TEAL[5]])}
