"""Pets that fly beside the head: glow-moth, spark, lantern jelly, ink bat.

Each creature is two or three stamps per frame (wings, body, feelers). Digits run dark to light
within the main material; the other letters are named in the creature's KEY.
"""
from __future__ import annotations

from artkit import BONE, EMBER, GOLD, INK, TEAL, VIOLET, hx
from redraw.companions_kit import files, pet

# --- glow-moth: pale wings, a fluffy ruff, a lamp for a tail ----------------------------------------
MOTH = {"K": INK, "1": hx("6f5a8c"), "2": hx("a08bb4"), "3": hx("d3c4d6"), "4": hx("f6efe6"),
        "a": BONE[1], "b": BONE[2], "c": BONE[3], "d": BONE[4], "f": GOLD[2], "s": EMBER[2],
        "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]}

MOTH_IDLE = [
    ["33..........",
     "2443......ff",
     "24443...ff..",
     "234s43..f...",
     ".23443.cddd.",
     "..2344cddddd",
     "...22.cdd1Kd",
     "......cddKKd",
     "..ss.abcddd.",
     ".oyyoabbcd..",
     ".oywys.bb...",
     "..oyo......."],
    ["............",
     ".333......ff",
     "24443...ff..",
     "244s443.f...",
     ".234444cddd.",
     "..22334ddddd",
     "...22.cdd1Kd",
     "......cddKKd",
     "..oo.abcddd.",
     ".yywoabbcd..",
     ".ywwyo.bb...",
     "..yyo......."],
    [".33.........",
     "2443.....ff.",
     "24443...f..f",
     "234s43..f.f.",
     ".23443.cddd.",
     "..2344cddddd",
     "...22.cddddd",
     "......cddKKd",
     "..oo.abcddd.",
     ".yywoabbcd..",
     ".ywwyo.bb...",
     "..yyo......."],
    ["............",
     "...........f",
     ".3333...fff.",
     "2444443.f...",
     "24s4444cddd.",
     ".2334444dddd",
     "..222.cdd1Kd",
     "......cddKKd",
     "..ss.abcddd.",
     ".oyyoabbcd..",
     ".oywys.bb...",
     "..oyo......."],
]
MOTH_MOVE = [
    [".33.........",
     "2443..ff....",
     "24443..ff...",
     "244443..f...",
     "234s43.cddd.",
     ".23443cddddd",
     "..2344cdd1Kd",
     "...22.cddKKd",
     ".oyo.abcddd.",
     "oywys.bbcd..",
     ".oyo........",
     "............"],
    ["............",
     "......ff....",
     ".......ff...",
     "........f...",
     "2333...cddd.",
     "24444433dddd",
     ".244s444d1Kd",
     "..22333cdKKd",
     ".oyo.abcddd.",
     "oywys.bbcd..",
     ".oyo........",
     "............"],
    [".......ff...",
     "........ff..",
     "........f...",
     ".......cddd.",
     "......cddddd",
     ".yyo..cdd1Kd",
     "ywwyo33ddKKd",
     ".yyo3444ddd.",
     "...3444433..",
     "..34s443....",
     "..24443.....",
     "...222......"],
    ["............",
     ".......ff...",
     "........ff..",
     "........f...",
     ".......cddd.",
     ".3334..ddddd",
     "2444444dd1Kd",
     ".24s4433dKKd",
     ".y2233bcddd.",
     "yywo..bbcd..",
     ".yyo........",
     "............"],
]


def moth_rows():
    return [[pet([(art, 2, 3 if row is MOTH_IDLE else 2)], MOTH) for art in row] for row in (MOTH_IDLE, MOTH_MOVE)]


# --- spark: a live cinder, one hot crack across it, loose sparks circling ------------------------------
SPARK = {"1": hx("2a1f33"), "2": hx("44364a"), "3": hx("65525e"), "4": hx("8f7672"),
         "r": EMBER[2], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]}

CINDER = {
    "calm": [
        "...344...",
        ".233344..",
        "22333344.",
        "223333r34",
        "1rroyyor4",
        "11royrr33",
        ".12r22333",
        ".112223..",
        "...11...."],
    "wide": [
        "...344...",
        ".233344..",
        "223333r4.",
        "22rroyo34",
        "1royywyo4",
        "11royyor3",
        ".12rr2333",
        ".112223..",
        "...11...."],
    "dim": [
        "...344...",
        ".233344..",
        "22333344.",
        "223333334",
        "12rrror34",
        "112223r33",
        ".12222333",
        ".112223..",
        "...11...."],
}
# tumbling: the crack goes round with the lump
CINDER_ROLL = [
    [".334....",
     "2333444.",
     "223333r4",
     "22royyo4",
     "1royorr3",
     "11r22233",
     ".112223.",
     "...11..."],
    ["...344..",
     ".23r344.",
     "233or34.",
     "223oyr34",
     "122ryo34",
     "1122yor3",
     ".1122r3.",
     "..111..."],
    ["..3344..",
     ".233r34.",
     "2233or34",
     "223ryo34",
     "122oyr33",
     "112oy23.",
     ".11r223.",
     "...112.."],
    ["....34..",
     ".233344.",
     "22333r34",
     "2233oyr4",
     "122oyr33",
     "1royr233",
     ".1r2223.",
     "..111..."],
]
# loose sparks: (x, y) of each, two pixels long
ORBIT = [((12, 4), (2, 6), (9, 13)), ((13, 8), (3, 3), (5, 13)), ((11, 12), (7, 1), (1, 9)),
         ((3, 12), (11, 2), (13, 10))]
STREAM = [((3, 5), (1, 8), (3, 11)), ((1, 5), (3, 8), (1, 12)), ((3, 4), (1, 7), (4, 13)), ((1, 4), (3, 7), (2, 11))]
MOTES = [["y", "o"], ["oy"], ["ro"]]


def cinder(art, x, y, spots):
    return pet([(art, x, y)], SPARK, [(mote, mx, my) for mote, (mx, my) in zip(MOTES, spots)])


def spark_rows():
    idle = (("calm", 4), ("wide", 3), ("calm", 3), ("dim", 4))
    return ([cinder(CINDER[c], 4, y, ORBIT[f]) for f, (c, y) in enumerate(idle)],
            [cinder(art, 6, (4, 3, 4, 5)[f], STREAM[f]) for f, art in enumerate(CINDER_ROLL)])


# --- lantern jelly: a glass bell with a lamp in it ---------------------------------------------------
JELLY = {"1": TEAL[1], "2": TEAL[2], "3": TEAL[3], "4": TEAL[4], "5": TEAL[5],
         "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]}

BELL = {
    "rest": [
        "...3444...",
        ".334ww455.",
        ".34wyyw55.",
        "334oyy4444",
        "2334444444",
        "2233444433",
        "2222333333",
        ".12.12.12."],
    "wide": [
        "....4444....",
        "..34ww4455..",
        ".34wyyw4455.",
        "2334oy444444",
        "223344444443",
        ".2233333333.",
        "..12.12.12.."],
    "tall": [
        "...44...",
        "..3ww5..",
        ".3wyyw5.",
        ".34yy45.",
        ".33oo444",
        ".3344444",
        ".2234443",
        ".2233333",
        "..12.12."],
    "dim": [
        "...3444...",
        ".334yy455.",
        ".34yooy55.",
        "334ooo4444",
        "2334444444",
        "2233444433",
        "2222333333",
        ".12.12.12."],
}
ARMS = {
    "a": ["3...4...3", "3...4...3", ".3...4..3", ".2...3.2.", "....3...."],
    "b": ["3...4...3", "3...4..3.", "3..4...3.", ".2.3....2", "..3......"],
    "c": [".3..4...3", "3...4...3", "3...4..3.", ".2...3.2.", ".....3..."],
    "trail": ["..3..4..3", ".3..4..3.", ".3..4..3.", "2..3..2..", "...3....."],
    "flick": [".3..4..3.", "3...4...3", "2...4...2", "...3....."],
    "gather": ["3...4...3", ".3..4..3.", ".3...4.3.", "..2..3.2."],
    "drawn": [".3.4.3", ".3.4.3", "3.4.3.", "2.3.2."],
}


def jelly(bell, x, y, arms, ax, ay):
    return pet([(ARMS[arms], ax, ay), (BELL[bell], x, y)], JELLY)


def jelly_rows():
    return ([jelly("rest", 3, 2, "a", 4, 10), jelly("wide", 2, 3, "b", 4, 10),
             jelly("rest", 3, 2, "c", 4, 10), jelly("dim", 3, 2, "b", 4, 10)],
            [jelly("wide", 2, 4, "flick", 4, 11), jelly("rest", 3, 3, "trail", 3, 10),
             jelly("tall", 5, 2, "drawn", 6, 11), jelly("rest", 3, 2, "gather", 4, 10)])


# --- ink bat: more ears than bat, wingtips that drip --------------------------------------------------
BAT = {"K": INK, "1": hx("33215a"), "2": VIOLET[2], "3": VIOLET[3], "4": VIOLET[4],
       "p": hx("d98a9c"), "y": GOLD[4], "w": GOLD[5], "t": BONE[5]}

BAT_HEAD = [
    "2....3",
    "23..34",
    "2p23p4",
    "233344",
    "2yK3yK",
    "2yK3yK",
    "123332",
    ".12t2.",
    "..12..",
]
BAT_BLINK = [
    "2....3",
    "23..34",
    "2p23p4",
    "233344",
    "233334",
    "2KK3KK",
    "123332",
    ".12t2.",
    "..12..",
]
BAT_TWITCH = [".....3", "22..34", "232.p4", *BAT_HEAD[3:]]
# left and right wing of each beat
BAT_WINGS = {
    "up": (["3..", "33.", "323", "322", "322", ".22", "..1"],
           ["...4", "..44", ".424", ".324", ".224", ".22.", ".1.."]),
    "level": (["2333", "3222", "2122", "1..1"], ["3344", "3224", "2212", "1..1"]),
    "down": (["..33", ".322", ".322", "3222", "2.21", "1.1."],
             ["34..", "324.", "224.", "2224", "12.3", ".1.2"]),
    "fold": ([".33", "322", "322", "222", ".21", ".1."], [".34.", ".224", ".224", ".223", ".12.", ".1.."]),
}


def bat(wings, wy, hy, head=BAT_HEAD):
    left, right = BAT_WINGS[wings]
    return pet([(left, 6 - len(left[0]), wy), (right, 10, wy), (head, 5, hy)], BAT)


def bat_rows():
    return ([bat("level", 8, 4), bat("down", 7, 3), bat("level", 8, 4, BAT_TWITCH), bat("fold", 7, 5, BAT_BLINK)],
            [bat("up", 2, 5), bat("level", 7, 4), bat("down", 8, 3), bat("level", 6, 4)])


FILES = {**files("glow_moth", moth_rows, EMBER[3:]),
         **files("spark", spark_rows, EMBER[2:]),
         **files("lantern_jelly", jelly_rows, [TEAL[4], TEAL[5], *EMBER[3:]]),
         **files("ink_bat", bat_rows, GOLD[4:])}
