"""Pets that fly beside the head: glow-moth, spark, lantern jelly, ink bat.

Each creature is two or three stamps per frame (wings, body, feelers). Digits run dark to light
within the main material; the other letters are named in the creature's keys: a `<name>_key` builds
one colour from its ramps, `<NAME>S` holds the four, in the order of companions_data.py.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, EMBER, GOLD, INK, TEAL, VIOLET, hx
from redraw.companions_kit import Species, pet, tones, worn

# --- glow-moth: pale wings, a fluffy ruff, a lamp for a tail ----------------------------------------
def moth_key(wing, fur, feeler, spot, lamp):
    return {"K": INK, **tones("1234", *wing), **tones("abcd", *fur), **tones("fs", feeler, spot), **tones("xXoyw", *lamp)}


MOTHS = [
    moth_key(("6f5a8c", "a08bb4", "d3c4d6", "f6efe6"), BONE[1:5], GOLD[2], EMBER[2], EMBER[1:]),
    moth_key(("35265e", "5a4590", "8a72bc", "beaae4"), ("40345e", "6a5a8a", "a094be", "d6cee8"), "c87cb8", "f0a0d8",
             ("4a2a78", "7a48ac", "b480e8", "dcb4ff", "f8ecff")),
    moth_key(("174248", "2c7468", "5cb090", "a4dcb4"), ("4e2834", "844838", "b8784c", "e0b078"), "d8a060", "f4d490",
             ("1f6e5c", "2f9c7c", "58d09c", "a0f4c8", "ecfff0")),
    moth_key(("2c1830", "562434", "8e3638", "c65e3c"), ("241c30", "423444", "6a5862", "a08e8c"), "c86038", "ffc060",
             ("5a1c30", "a83030", "f0602c", "ff9c4c", "ffe4a4")),
]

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


MOTH_HAPPY = [                # both wings clapped overhead, thrown wide, clapped again; eye shut, the lamp swinging
    ["............",
     ".33.........",
     "2443....ff..",
     "24443..f....",
     "234s43.f....",
     ".23443cddd..",
     "..234cddddd.",
     ".....cddddd.",
     ".oo..cdKKKd.",
     "oyyoabcdss..",
     "oywo.bbcd...",
     ".oo..bbb...."],
    ["..33...33...",
     ".2443.3443..",
     ".24443444f..",
     ".24s434s4.f.",
     "..244444.f..",
     "..2344cddd..",
     "....2cddddd.",
     ".....cdKKKd.",
     ".....cKddsK.",
     "..oyyabcdd..",
     "..ywwybbb...",
     "..oyyo......"],
    ["............",
     "........ff..",
     ".......f....",
     ".......f....",
     "33....cddd..",
     "24433cddddd.",
     "2s4444dKKKd4",
     ".24444KddsK4",
     "..222abcddd.",
     ".....bbbcoo.",
     ".......oywyo",
     "........oyo."],
    ["....33..33..",
     "...2443.343.",
     "...24443344f",
     "...24s434s.f",
     "....24444.f.",
     "....234cddd.",
     "......cddddd",
     "......cdKKKd",
     ".oyo..cKddsK",
     "oywyoabbcdd.",
     ".oyo..bbb...",
     "............"],
]


def moth_rows():
    idle, move, happy = ([pet([(art, 2, y)]) for art in row]
                         for row, y in ((MOTH_IDLE, 3), (MOTH_MOVE, 2), (MOTH_HAPPY, 2)))
    return (worn(idle, [11] * 4, [(10, 12)] * 4, "f"), worn(move, [11] * 4, [(10, 11), (10, 11), (10, 10), (10, 11)], "f"),
            worn(happy, [10, (10, 6), 10, (11, 6)], [(9, 12), (8, 12), (8, 11), (9, 12)], "f"))


# --- spark: a live cinder, one hot crack across it, loose sparks circling ------------------------------
def spark_key(coal, heat):
    """The hot crack runs r o y w; asleep it burns x X r in a heap of ash (a b c)."""
    return {**tones("1234", *coal), **tones("xroyw", *heat), "X": heat[1], "a": hx("5a5062"), "b": hx("8a7f8c"),
            "c": hx("b5aaae")}


SPARKS = [
    spark_key(("2a1f33", "44364a", "65525e", "8f7672"), EMBER[1:]),
    spark_key(("181c3a", "283458", "405478", "6c86a8"), kit.ramp("243a94", "2f66e0", "58a8f8", "a4e0ff", "f0fdff")),
    spark_key(("18242a", "2a3a2e", "4a5c3c", "7e8c5c"), kit.ramp("1f5a34", "3a9a34", "78d648", "c4f880", "f8ffd8")),
    spark_key(("4a3858", "786680", "a698a8", "dacdc8"), kit.ramp("781c50", "c02a68", "f45890", "ffa4bc", "fff0ec")),
]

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
    return pet([(art, x, y)], [(mote, mx, my) for mote, (mx, my) in zip(MOTES, spots)])


CINDER_JOY = [                # it swallows its breath, blazes up, bursts into a ring of sparks and glows on
    ["...3344...",
     ".22333344.",
     "2233333344",
     "22r3333r34",
     "12rooooo33",
     "1112222333",
     "..111222.."],
    ["....o.....",
     "...oy..o..",
     ".o.oyooy..",
     ".oyoyyyyo.",
     "..3oywyo4.",
     ".2royywyo4",
     ".1roywwyo4",
     ".1rroyyor3",
     ".11rrorr33",
     "..112223..",
     "....11...."],
    ["...344...",
     ".23r3r44.",
     "22royor34",
     "2roywyor4",
     "1oywwwyo4",
     "1roywyor3",
     "11royor33",
     ".11r2r3..",
     "...11...."],
    ["...344...",
     ".233344..",
     "223r3r34.",
     "22ryryr34",
     "1rrrrrrr4",
     "11royor33",
     ".12rrr333",
     ".112223..",
     "...11...."],
]
BURST = [(), ((1, 6), (13, 4), (12, 12)),
         ((7, 0), (12, 1), (14, 7), (12, 13), (7, 14), (2, 13), (0, 7), (2, 1)), ((1, 2), (13, 2), (13, 12), (2, 12))]


def spark_rows():
    idle = (("calm", 4), ("wide", 3), ("calm", 3), ("dim", 4))
    idle, move, happy = (
        [cinder(CINDER[c], 4, y, ORBIT[f]) for f, (c, y) in enumerate(idle)],
        [cinder(art, 6, (4, 3, 4, 5)[f], STREAM[f]) for f, art in enumerate(CINDER_ROLL)],
        [pet([(art, x, y)], [(MOTES[k % 2], *at) for k, at in enumerate(spots)])
         for art, x, y, spots in zip(CINDER_JOY, (3, 3, 4, 4), (6, 2, 3, 3), BURST)])
    return (worn(idle, [8] * 4, [(8, 10), (8, 9), (8, 9), (8, 10)]),
            worn(move, [10] * 4, [(10, 10), (10, 9), (10, 10), (10, 11)]),
            worn(happy, [8, (8, 4), 8, 8], [(8, 11), (8, 10), (8, 9), (8, 9)]))


# --- lantern jelly: a glass bell with a lamp in it ---------------------------------------------------
def jelly_key(glass, lamp):
    return {**tones("12345", *glass), **tones("xXoyw", *lamp)}


JELLIES = [
    jelly_key(TEAL[1:], EMBER[1:]),
    jelly_key(("2a1a50", "4e2e84", "7e50bc", "b688e4", "ecd8ff"), ("5a2468", "a03c8c", "f078a8", "ffc0c4", "fff6e4")),
    jelly_key(("542634", "94502c", "d08c30", "f6cc5c", "fff6bc"), ("5c1c30", "a83028", "e84c28", "ff8c3c", "ffe890")),
    jelly_key(("4c1c40", "94365c", "d8647c", "fcacac", "ffe8dc"), ("7a3038", "b85c34", "f0a03c", "ffe078", "fffbd0")),
]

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
    return pet([(ARMS[arms], ax, ay), (BELL[bell], x, y)])


BELL["joy"] = [
    "...4444...",
    ".34wwww55.",
    ".4wwyyww5.",
    "34wyooyw44",
    "334wyyw444",
    "2334ww4443",
    "2222333333",
    ".12.12.12."]
# the twirl: the arms fly out like a skirt
ARMS["skirt"] = ["33..3..4..33", ".33.3..4.33.", "3...3...4..3", "....2...3..."]
ARMS["skirt back"] = ["33..4..3..33", "3.3.4..3.3.3", "...4...3....", "...3...2...."]


def jelly_rows():
    idle, move, happy = (
        [jelly("rest", 3, 2, "a", 4, 10), jelly("wide", 2, 3, "b", 4, 10),
         jelly("rest", 3, 2, "c", 4, 10), jelly("dim", 3, 2, "b", 4, 10)],
        [jelly("wide", 2, 4, "flick", 4, 11), jelly("rest", 3, 3, "trail", 3, 10),
         jelly("tall", 5, 2, "drawn", 6, 11), jelly("rest", 3, 2, "gather", 4, 10)],
        [jelly("wide", 2, 5, "flick", 4, 11), jelly("tall", 5, 1, "drawn", 6, 10),
         jelly("joy", 3, 2, "skirt", 2, 10), jelly("joy", 3, 3, "skirt back", 2, 11)])
    return (worn(idle, [8] * 4, [(8, 9)] * 4),
            worn(move, [8, 8, 9, 8], [(8, 10), (8, 10), (9, 10), (8, 9)]),
            worn(happy, [8, 9, 8, 8], [(8, 11), (9, 9), (8, 9), (8, 10)]))


# --- ink bat: more ears than bat, wingtips that drip --------------------------------------------------
def bat_key(fur, ear, eye, tooth=BONE[5]):
    return {"K": INK, **tones("1234", *fur), **tones("pywt", ear, *eye, tooth)}


BATS = [
    bat_key((hx("33215a"), *VIOLET[2:5]), "d98a9c", GOLD[4:]),
    bat_key(("40384c", "70667a", "a89ca4", "dcd0c4"), "e09a8c", ("ff9458", "ffe0a0")),
    bat_key(("42162c", "7e2c30", "b8522e", "e8964c"), "f8c08c", ("fff0a0", "fffbe0")),
    bat_key(("0a2438", "104a54", "1a7878", "48b0a0"), "f09c84", ("ffd880", "fff8d0")),
]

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
    return pet([(left, 6 - len(left[0]), wy), (right, 10, wy), (head, 5, hy)])


BAT_JOY = [*BAT_HEAD[:4], "2K33K4", "K2KK3K", "p3333p", ".1tt2.", "..12.."]
BAT_BACK = ["2....3", "23..34", "223334", "223334", "223334", "122334", "122333", ".1222.", "..12.."]
BAT_WINGS["wrap"] = (["3.", "33", "32", "32", "22", ".1"], [".4", "44", "24", "24", "23", "1."])


def bat_rows():
    idle, move, happy = (
        [bat("level", 8, 4), bat("down", 7, 3), bat("level", 8, 4, BAT_TWITCH), bat("fold", 7, 5, BAT_BLINK)],
        [bat("up", 2, 5), bat("level", 7, 4), bat("down", 8, 3), bat("level", 6, 4)],
        [bat("up", 2, 5, BAT_JOY), bat("wrap", 6, 4, BAT_JOY),       # a pirouette, wings wrapped and flung out
         bat("level", 7, 3, BAT_BACK), bat("down", 7, 3, BAT_JOY)])
    return (worn(idle, [8] * 4, [(8, 12), (8, 11), (8, 12), (8, 13)]),
            worn(move, [8] * 4, [(8, 13), (8, 12), (8, 11), (8, 12)]),
            worn(happy, [8] * 4, [(8, 13), (8, 12), (8, 11), (8, 11)]))


PETS = {"glow_moth": Species(moth_rows, MOTHS, "Xoyw"),
        "spark": Species(spark_rows, SPARKS, "royw"),
        "lantern_jelly": Species(jelly_rows, JELLIES, "45Xoyw"),
        "ink_bat": Species(bat_rows, BATS, "yw")}
