"""The second dozen, second half: geode urchin, little bearer, rivet beetle and thistle wren. Stamps and
keys as in companions_a.py; their sleeping frames are in companions_naps.py.
"""
from __future__ import annotations

from artkit import EMBER, GOLD, INK
from redraw.companions_kit import Species, pet, tones, worn

# --- geode urchin: a rough shell broken open on a face full of crystals, more crystals for spines ----------


def geode_key(rind, crystal):
    return {"K": INK, **tones("123", *rind), **tones("abcde", *crystal)}


GEODES = [
    geode_key(("2a2036", "463a50", "6e606c"), ("3a2060", "6e3ca4", "a468d4", "d8a4f8", "fbeaff")),
    geode_key(("20283c", "384458", "5e6c78"), ("7c3c28", "c87c28", "f4b83c", "ffe47c", "fffcdc")),
    geode_key(("4a3440", "745450", "a88470"), ("104858", "1c8490", "44c4bc", "9cf4e4", "f0fffa")),
    geode_key(("4c4658", "7c7684", "b4aca8"), ("4c1030", "98203c", "dc4450", "ff8c84", "ffe8dc")),
]

GEODE = {
    "rest": ["......d.....",
             "..d..c...d..",
             "..c..c..c...",
             "...23333c..d",
             "d.22233bc.c.",
             ".b223bdddc..",
             ".122bdeeeddc",
             "d.2bcKdedKdc",
             ".b1bcKdddKd.",
             "..1bbcdddec.",
             "...11bbccc..",
             "...22..23..."],
}
GEODE["blink"] = [*GEODE["rest"][:7], "d.2bcdddddd.", ".b1bKKddKKd.", *GEODE["rest"][9:]]
GEODE["bristle"] = ["..d...d...d.",
                    "..c...c..c..",
                    "...b..c.c..d",
                    "d..23333c.c.",
                    ".b22233bcc..",
                    "..223bdddc..",
                    "d122bdeeeddc",
                    ".b2bcKdedKdc",
                    "..1bcKdddKd.",
                    "d.1bbcdddec.",
                    ".b.11bbccc..",
                    "...22..23..."]
GEODE["joy"] = [*GEODE["bristle"][:6],
                "d12bdeeeeddc",
                ".b2bKKdeKKdc",
                "..1bcddddde.",
                "d.1bbcaaddc.",
                ".b.11bbccc..",
                "...22..23..."]
# rolling: a ball of spines, the open face going round with it
ROLL = [["....d...d...",
         ".d..c..c..d.",
         "..c.3333.c..",
         "...233bcc...",
         "d.23bdddec.d",
         ".b2bdKeeKdc.",
         "..2bcKddKd..",
         "d.12bcddec.d",
         ".b112bcdcc..",
         "...1111b..c.",
         "..b...b...d.",
         "..d...d....."],
        [".....d...d..",
         "..d..c..c...",
         "...c333...d.",
         "d.233333.c..",
         ".b2233333...",
         "..2bcddc32cd",
         "dbbdeeeedc..",
         "..cKdddKdc..",
         "..bKdddKd.d.",
         ".b.bcddec.c.",
         "d...bbbc..d.",
         "....d..d...."],
        ["...d...d....",
         ".d.c..c...d.",
         "..c.3333.c..",
         "...cddc33...",
         "d.cdeeedc3cd",
         ".bdKeeKdc2..",
         "..dKddKdc2..",
         "db.cddecb2cd",
         "...bbbb21...",
         "..b.1111.c..",
         ".d...b..b.d.",
         "....d...d..."],
        ["....d..d....",
         ".d..c..c..d.",
         "..c.cddc.c..",
         "...cdeeddc..",
         "db.dKeeKdc.d",
         "..2cKddKdc..",
         "..22cddec3c.",
         "d.1222333.cd",
         ".b1122233...",
         "...11122..c.",
         "..b..b..b.d.",
         ".d...d..d..."]]


def geode(art, y, x=2):
    return pet([(GEODE[art], x, y)])


def geode_rows():
    idle, move, happy = (
        [geode("rest", 3), geode("bristle", 3), geode("rest", 3), geode("blink", 3)],
        [pet([(art, 2, y)]) for art, y in zip(ROLL, (3, 2, 3, 2))],
        [geode("blink", 3), geode("joy", 1), pet([(ROLL[2], 2, 1)]), geode("joy", 3)])
    return (worn(idle, [(7, 5)] * 4, [(9, 13)] * 4),
            worn(move, [(7, 4), (7, 4), (7, 4), (7, 3)], [(8, 12), (8, 12), (8, 12), (8, 11)]),
            worn(happy, [(7, 5), (7, 3), (7, 2), (7, 5)], [(9, 13), (9, 11), (8, 10), (9, 13)]))


# --- little bearer: three stacked stones with a small lamp for a head, two pebbles for fists ---------------


def bearer_key(stone, iron, lamp):
    return {"K": INK, **tones("01234", *stone), **tones("gG", *iron), **tones("xXoyw", *lamp)}


BEARERS = [
    bearer_key(("33263e", "5a4a58", "8a7870", "bcaa8c", "e8dcb0"), GOLD[1:3], EMBER[1:]),
    bearer_key(("120e20", "241e34", "3c3648", "5a5260", "887c80"), ("7c3430", "b8603c"),
               ("6c1c2c", "b83c2c", "f47430", "ffb45c", "fff0bc")),
    bearer_key(("14303a", "20504c", "38805c", "68b47c", "b4e4a4"), ("5c3c50", "a47c6c"),
               ("1c6a4c", "34a468", "78e090", "c8ffac", "fbffe4")),
    bearer_key(("4c4c74", "8088ac", "b4bccc", "e0e4e4", "fffff8"), ("38407c", "5c74b8"),
               ("2c4ca8", "4c84e0", "88c0ff", "c8e8ff", "ffffff")),
]

HOUSE = {                     # the lamp: a ring, a cap, and a flame that looks out through the glass
    "rest": ["..GG..", ".gGGG.", "gywwyG", "gKwwKG", "goyyoG"],
    "blink": ["..GG..", ".gGGG.", "goyyoG", "gyyyyG", "gKyyKG"],
    "bright": ["..GG..", ".gGGG.", "gwwwwG", "gKwwKG", "gywwyG"],
    "joy": ["..GG..", ".gGGG.", "ywwwwy", "wKwwKw", "ywKKwy"],
}
NECK_STONE = [".23344.", "1223334"]
CHEST_STONE = [".2333344.", "122333334", "011222223"]
FEET = {"stand": ["2333.344", "1222.233"], "left": ["2333.344", "1222...."], "right": ["2333.344", ".....233"],
        "air": [".233.34.", ".122.23."]}
FIST = {"near": ["344", "233", "122"], "far": ["122", "112", "011"]}


def bearer(lamp, y=1, lean=(0, 0, 0), fists=((0, 10), (13, 10)), feet="stand", fy=13, chest=9):
    """lean: how far lamp, neck and chest slide sideways; y: the top of the lamp, which stands on the neck."""
    a, b, c = lean
    f = pet([(FIST["far"], *fists[1])], over=[
        ((FEET[feet], 4, fy),), ((CHEST_STONE, 4 + c, chest),), ((NECK_STONE, 5 + b, y + 5),), ((HOUSE[lamp], 5 + a, y),),
        ((FIST["near"], *fists[0]),)])
    f.head, f.neck = (8 + a, y - 1), (8 + b, y + 5)
    return f


def bearer_rows():
    return ([bearer("rest"), bearer("bright", fists=((0, 11), (13, 11))), bearer("rest"),
             bearer("blink", 2, chest=10, fists=((0, 11), (13, 11)))],
            [bearer("rest", lean=(-1, 0, 0), feet="left", fists=((2, 11), (13, 8))),
             bearer("rest", 2, chest=10, lean=(0, 1, 0), fists=((0, 11), (13, 11))),
             bearer("rest", lean=(1, 0, 0), feet="right", fists=((0, 8), (11, 11))),
             bearer("rest", 2, chest=10, lean=(0, -1, 0), fists=((0, 11), (13, 11)))],
            [bearer("blink", 2, chest=10, fists=((0, 12), (13, 12))), bearer("joy", 1, feet="air", fy=12, fists=((1, 3), (12, 3))),
             bearer("joy", 1, lean=(1, 0, 0), fists=((1, 5), (12, 2))), bearer("joy", 1, lean=(-1, 0, 0), fists=((1, 2), (12, 5)))])


# --- rivet beetle: riveted plates, a seam with the fire behind it, and a key that goes round ------------------


def beetle_key(plate, brass, seam, body):
    return {"K": INK, **tones("12345", *plate), **tones("gG", *brass), **tones("xXoyw", *seam), **tones("abc", *body)}


BEETLES = [
    beetle_key(("2c2a44", "46506c", "6c7c94", "a0b0b8", "e0e8e0"), ("b3712c", "f0c050"), EMBER[1:], ("3a2434", "7c4c4c", "c08c74")),
    beetle_key(("5c2c30", "8c5028", "c48830", "ecc050", "fff0ac"), ("5c6888", "b0c4cc"), EMBER[1:], ("2c2040", "5c4870", "9c88a8")),
    beetle_key(("141a48", "20347c", "3058b4", "5c90e0", "b8dcfc"), ("a0785c", "f0d8a0"),
               ("2048a8", "2c7ce4", "58b8ff", "acecff", "f8ffff"), ("20203c", "4c587c", "8ca0b8")),
    beetle_key(("4c142c", "8c2430", "c83c30", "f07048", "ffc894"), ("404868", "8c9cb0"),
               ("902428", "d84c28", "ff9434", "ffd868", "fffbd0"), ("1c182c", "443c58", "84788c")),
]

DOME = {
    "rest": ["...23344..",
             "..2354454.",
             ".223333444",
             "2253333354",
             "1222333333",
             "XooyywyyoX"],
    "open": ["...23344..",            # the plates lift and the fire shows
             "..2354454.",
             ".223333444",
             "2253333354",
             "1222333333",
             "ooyywwwyyo",
             ".XooyyooX."],
}
BEETLE_HEAD = {"rest": [".b..b", ".b.b.", ".ccc.", "bcywc", "bcoyc", ".bbb."],
               "blink": [".b..b", ".b.b.", ".ccc.", "bcccc", "bcKKc", ".bbb."],
               "low": [".....", "b.bb.", ".ccc.", "bcywc", "bcoyc", ".bbb."],
               "joy": ["b...b", ".b.b.", ".ccc.", "bKKKc", "bcccc", ".bbb."]}
KEY_TURN = [["gG.GG", "g.G.G", "gG.GG", "..g.."],            # broad, half, edge on, half
            ["gGGG", "g.GG", ".gG.", ".gg."],
            [".GG", ".gG", ".gG", ".gg"],
            ["GGGg", "GG.g", ".Gg.", ".gg."]]
BEETLE_LEGS = {"stand": ["bb..bb..bb", "b...b...b."], "in": [".bb.bb.bb.", "..b.b..b.."], "out": ["bb..bb..bb", "b....b...b"],
               "swap": ["bb..bb..bb", ".b..b...b."]}


def beetle(turn, legs, head="rest", y=6, dome="rest", hy=7, ly=13):
    art = KEY_TURN[turn]
    kx = 4 - (len(art[0]) - 3) // 2 - (1 if turn == 0 else 0)
    f = pet([(art, kx, y - 3), (BEETLE_LEGS[legs], 2, ly), (["1" * 9], 2, y + len(DOME[dome])), (DOME[dome], 1, y),
                (BEETLE_HEAD[head], 10, hy)])
    f.head, f.neck = (12, hy + 1), (9, hy + 4)
    return f


def beetle_rows():
    return ([beetle(0, "stand"), beetle(1, "stand"), beetle(2, "stand", "low"), beetle(3, "stand", "blink")],
            [beetle(0, "in", y=6), beetle(1, "out", "low", y=5, hy=6), beetle(2, "swap"), beetle(3, "out", "low", y=5, hy=6)],
            [beetle(2, "stand", "joy"), beetle(0, "in", "joy", 4, "open", 5, 12), beetle(1, "out", "joy", 3, "open", 4, 11),
             beetle(0, "stand", "joy", 5, "open", 6)])


# --- thistle wren: all puff, with its tail stuck up and a thistle on its head ----------------------------------


def wren_key(feather, breast, beak, down):
    return {"K": INK, **tones("1234", *feather), **tones("bc", *breast), **tones("e", beak), **tones("pqr", *down)}


WRENS = [
    wren_key(("3c2a3c", "6a4c4c", "9c7860", "c8a884"), ("dcc8a4", "fff4d8"), "e8a040", ("6a3a98", "a868cc", "e4b0f0")),
    wren_key(("6c4430", "a87838", "dcb050", "f8dc88"), ("fcecb4", "fffce4"), "c86434", ("4c7038", "84a848", "ccdc80")),
    wren_key(("1c2240", "303c60", "4c6084", "7c98b0"), ("a8c0c8", "e0ecec"), "f0b050", ("3c6cb0", "74b0e0", "c8f0fc")),
    wren_key(("34182c", "5c2840", "8c4058", "c07080"), ("ecb0a4", "ffe4d0"), "f4c868", ("c0487c", "f488a8", "ffdce0")),
]

WREN = {
    "rest": ["...3344....",
             "..3334444..",
             ".33334cKc..",
             ".33334cKcee",
             "333334bccc.",
             "33334bbccc.",
             ".3333bbcc..",
             "..33bbbb..."],
    "blink": ["...3344....",
              "..3334444..",
              ".333344cc..",
              ".33334KKcee",
              "333334bccc.",
              "33334bbccc.",
              ".3333bbcc..",
              "..33bbbb..."],
    "puff": ["..333444...",
             ".33334444..",
             "333334cKc..",
             "333334cKcee",
             "333334bcccc",
             "33334bbcccc",
             "33333bbcccc",
             ".333bbbbbc."],
    "scold": ["...3344....",
              "..3334444..",
              ".33334cKcee",
              ".33334cKc..",
              "333334bccee",
              "33334bbccc.",
              ".3333bbcc..",
              "..33bbbb..."],
    "joy": ["...3344....",
            "..3334444..",
            ".333344cc..",
            ".33334KKcee",
            "333334bccee",
            "33334bbccc.",
            ".3333bbcc..",
            "..33bbbb..."],
}
CREST = {"up": ["q..r..r", ".q.q.r.", ".pqqqr.", "..pqq.."], "back": ["q.r....", ".q.r..r", "ppqq.r.", "..pqqq."],
         "wide": ["q..r..r", "q..q..r", ".pqqqr.", "..pqq.."], "swept": [".......", "qq.rr..", "ppqqqrr", "..ppqq."]}
WREN_TAIL = {"up": ["23.", "23.", "123", ".12"], "back": ["23..", "123.", ".122"], "flick": [".23", ".23", "123", ".12"],
             "fan": ["2.3", "233", "123", ".12"]}
WREN_WING = {"fold": ["2222.", "12222", ".1122", "...1."], "up": ["12...", "122..", "1222.", ".1222"],
             "down": ["2222.", "1222.", ".122.", ".112.", "..1.."], "level": ["222222", ".11222"]}


def wren(body, y, crest, tail, ty, wing, wx, wy, x=4):
    f = pet([(WREN_TAIL[tail], x - 2, ty), (CREST[crest], x + 2, y - 3), (WREN[body], x, y),
                (WREN_WING[wing], wx, wy)])
    f.head, f.neck = (10, y - 1), (9, y + 5)
    return f


def wren_rows():
    return ([wren("rest", 6, "up", "up", 4, "fold", 4, 9), wren("puff", 6, "wide", "flick", 4, "level", 3, 9),
             wren("rest", 5, "up", "up", 3, "down", 4, 8), wren("blink", 6, "back", "up", 5, "level", 3, 9)],
            [wren("rest", 6, "swept", "back", 7, "up", 4, 5), wren("rest", 5, "swept", "back", 6, "level", 3, 8),
             wren("rest", 4, "swept", "back", 6, "down", 4, 7), wren("rest", 5, "swept", "back", 7, "level", 3, 8)],
            [wren("scold", 6, "wide", "fan", 3, "fold", 4, 9), wren("joy", 4, "wide", "fan", 2, "up", 4, 3),
             wren("joy", 5, "up", "flick", 3, "down", 4, 8), wren("joy", 4, "wide", "fan", 2, "up", 4, 3)])


PETS = {"geode_urchin": Species(geode_rows, GEODES, "de"),
        "lamp_bearer": Species(bearer_rows, BEARERS, "Xoyw"),
        "rivet_beetle": Species(beetle_rows, BEETLES, "Xoyw"),
        "thistle_wren": Species(wren_rows, WRENS)}
