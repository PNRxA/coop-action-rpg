"""Furnishings of the player rooms, third part: stove, oven, crockery, food, and the still's glass.

Same set as furnish_seating.py and the hub's kitchen: iron, clay, copper and cream crockery; fire is
the hottest thing in the room.
"""
from __future__ import annotations

from artkit import CRIMSON, EMBER, GOLD, INK, SLATE, STEEL, STONE, Spr
from redraw.furnish_seating import CLOTHS, PINE, board, dyed, ring
from redraw.hub_furniture import ROSE
from redraw.hub_stations import CLAY, KEY, SOOT, fire, slab


# --- stove and oven --------------------------------------------------------------------------
def pot_stove():
    """A round iron belly with a glowing grate, brass feet and somebody's socks drying on the rail."""
    s = Spr(24, 32)
    k = {**KEY, "1": SLATE[1], "2": SLATE[2], "3": SLATE[3], "4": SLATE[4], "A": CRIMSON[3], "F": CRIMSON[2]}
    s.stamp([
        ".......KKKKKKK..........",
        ".......K23334K..........",
        ".......KKKKKKK..........",
        "........K234K...........",
        "........K234K...........",
        "........K234K...........",
        "........K234K...........",
        ".....KKKKKKKKKKK........",
        "....K23333344444K.......",
        "...KKKKKKKKKKKKKKK......",
        "...K1223333344433K......",
        "....KKKKKKKKKKKKK.......",
        "...K1222333334433K......",
        "..K122233333344433K.....",
        ".K12223333333444333K....",
        ".K122KKKKKKKKKKK333K....",
        "K122KEEEEEEEEEEEK333K...",
        "K122KEKKKKKKKKKEK433K...",
        "K122KEKoyKwKyoKDK433K...",
        "K122KEKyyKwKyyKDK433K...",
        "K122KEKyyKwKyyKDK433K...",
        "K122KEKowKwKwoKDK333K...",
        ".K12KEKKKKKKKKKDK33K....",
        ".K112KDDDDDDDDDK233K....",
        "..K112KKKKKKKKK2233K....",
        "...KK1112222222233K.....",
        "..KghhhhhhhhhhiiihgK....",
        "..KKKKKKKKKKKKKKKKKK....",
        "..KghK........KghK......",
        ".KghK..........KghK.....",
        ".KgK............KgK.....",
        ".KKK............KKK....."], 1, 0, k)
    s.stamp(["KAAKAAK", "KNNKNNK", "KFAKFAK", "KFAAKFAAK", "KKKKKKKKK"], 9, 27, k)
    return s


def hearth_oven():
    """A clay dome on a stone hearth; firewood below, a loaf keeps warm on the ledge."""
    s = Spr(32, 32)
    # stone base with the wood store
    s.put(s.rect(0, 20, 31, 31), INK)
    for x0, x1 in ((1, 6), (25, 30)):
        slab(s, x0, 24, x1, 26)
        slab(s, x0, 27, x1, 30)
    s.put(s.rect(8, 24, 23, 30), SOOT)
    log = [".KKKK.", "KsuusK", "KsttsK", ".KKKK."]
    for x, y in ((8, 27), (13, 27), (18, 27), (10, 24), (16, 24)):
        s.stamp(log, x, y, KEY)
    s.put(s.rect(8, 31, 23, 31), INK)
    # dome
    s.stamp([
        "..........KKKKKKK...........",
        "..........K23334K...........",
        "..........KKKKKKK...........",
        "........KKCDDDDEEKK.........",
        "......KKCDDDDDDEEEEKK.......",
        ".....KCDDDDDDDDDDEEEEK......",
        "....KCCDDDDDDDDDDDDEEEK.....",
        "...KCCDDDDDDDDDDDDDDEEEK....",
        "..KCCDDDDDDDDDDDDDDDDDEEK...",
        "..KCCDDDDDDDDDDDDDDDDDDEK...",
        ".KBCCDDDDDDDDDDDDDDDDDDDEK..",
        ".KBCCDDDDDDDDDDDDDDDDDDDDK..",
        ".KBCCCDDDDDDDDDDDDDDDDDDDK..",
        "KBBCCCDDDDDDDDDDDDDDDDDDDDK.",
        "KBBCCCCDDDDDDDDDDDDDDDDDDDK.",
        "KBBBCCCCDDDDDDDDDDDDDDDDDCK.",
        "KBBBCCCCCDDDDDDDDDDDDDDDCCK.",
        "KBBBBCCCCCCDDDDDDDDDDDCCCCK.",
        "KBBBBBCCCCCCCCCCCCCCCCCCCBK."], 2, 0, {**KEY, "2": STONE[2], "3": STONE[3], "4": STONE[4]})
    arch = s.rect(9, 13, 21, 19) | s.rect(10, 11, 20, 12) | s.rect(12, 10, 18, 10)
    hole = s.rect(11, 14, 19, 19) | s.rect(12, 12, 18, 13)
    ring(s, arch)
    s.put(arch, STONE[2])
    s.put(arch & (s.rect(12, 10, 18, 10) | s.rect(20, 13, 21, 19) | s.rect(19, 11, 20, 12)), STONE[3])
    for x0, y0, x1, y1 in ((9, 16, 10, 16), (20, 16, 21, 16), (13, 10, 13, 11), (17, 10, 17, 11)):
        s.put(s.rect(x0, y0, x1, y1), STONE[0])
    ring(s, hole)
    s.put(hole, EMBER[1])
    fire(s, 15.5, 19, 4.6, 8.0, 0, clip=hole)
    # ledge and loaf
    ring(s, s.rect(1, 20, 30, 22))
    s.put(s.rect(1, 20, 30, 20), STONE[4])
    s.put(s.rect(1, 21, 30, 21), STONE[3])
    s.put(s.rect(1, 22, 30, 22), STONE[1])
    s.put(s.px((10, 21), (10, 22), (22, 21), (22, 22)), STONE[1])
    s.stamp([".KKKKKK.", "KDEEYEEK", "KDDEDEDK", "KCCDDDCK", ".KKKKKK."], 23, 16, KEY)
    return s


# --- on the table ----------------------------------------------------------------------------
def copper_kettle():
    """A squat copper kettle with a brass handle and its lid knocked open by the last whistle."""
    s = Spr(16, 8)
    s.stamp([
        "....KKKKKK......",
        "...KghhhhiK.KKK.",
        "..KKKKhgKKKKzZK.",
        "..KXzzzZZZKXzK..",
        ".KXXzzzzYZZzK...",
        ".KxXXzzzzZzK....",
        ".KxxXXXXzXXK....",
        "..KKKKKKKKK....."], 0, 0, KEY)
    return s


def berry_pie():
    """A lattice crust over dark berries, crimped at the rim; one slice is already gone."""
    s = Spr(16, 8)
    s.stamp([
        "...KKKKKKK......",
        ".KKuAAuuAAKK....",
        "KuuuuAAuuAAuKK..",
        "KAAuuuuAAuuuKFK.",
        "KuttuuttuuttKAFK",
        "KKssttssttssKAAK",
        "KVVVVVVVVVVVVOOK",
        ".KKKKKKKKKKKKKK."], 0, 0, {**KEY, "A": ROSE[2], "F": ROSE[1]})
    return s


def tea_set():
    """A round pot with a blue band and the one cup that is left."""
    s = Spr(16, 8)
    s.stamp([
        ".....KK.........",
        "...KKNOKK.......",
        ".KKQNNOOOKKK....",
        "KNKQNNNOOKNK....",
        "KNK334444NKKKK..",
        ".KKQNNNNNKNNOKK.",
        "...KQQNNKK344OOK",
        "....KKKK..KKKKK."], 0, 0, dyed("blue"))
    return s


def bread_basket():
    """A warm scored loaf tucked into a wicker basket with a red cloth."""
    s = Spr(8, 8)
    s.stamp([
        "..KKKK..",
        ".KEYEEK.",
        "KDEDEYEK",
        "KDDEDEDK",
        "KRRCRRRK",
        "KststtuK",
        "KrtrsrtK",
        ".KKKKKK."], 0, 0, {**KEY, "R": CRIMSON[3], "C": CRIMSON[2]})
    return s


# --- on the wall -----------------------------------------------------------------------------
def jar(s, x, base, h, ramp):
    """A round-shouldered glass jar with a cork lid; the glass is a strip of light on the right."""
    ring(s, s.rect(x, base - h + 1, x + 4, base))
    ring(s, s.rect(x + 1, base - h, x + 3, base - h))
    s.put(s.rect(x, base - h + 1, x + 4, base), ramp[3])
    s.put(s.rect(x, base - h + 1, x + 1, base) | s.rect(x, base, x + 4, base), ramp[2])
    s.put(s.rect(x, base - h + 1, x + 4, base - h + 1), STEEL[3])
    s.put(s.rect(x + 3, base - h + 2, x + 3, base - 2), ramp[4])
    s.put(s.rect(x + 1, base - h, x + 3, base - h), KEY["t"])


def spice_rack():
    """Four jars behind a little rail; bundles of drying herbs hang from the pegs below."""
    s = Spr(32, 16)
    for x, h, ramp in ((2, 7, CRIMSON), (9, 6, GOLD), (17, 7, CLOTHS["green"]), (24, 6, CLAY)):
        jar(s, x + 1, 8, h, ramp)
    board(s, 1, 9, 30, 10, PINE)
    s.put(s.rect(2, 6, 29, 6), PINE[0])
    s.put(s.rect(2, 7, 29, 7), PINE[3])
    for x in (0, 30):
        s.stamp(["KK", "tK", "tK", "sK", "sK"] if x else ["KK", "Kt", "Kt", "Ks", "Ks"], x, 5, KEY)
    for x, art in ((3, [".KhK.", "KbcdK", "KbccK", ".KbK.", "..K.."]),
                   (13, [".KhK.", "KFAAK", "KFFAK", "KKFKK", "..K.."]),
                   (24, [".KhK.", "KbcdK", "KbbcK", ".KbK.", "..K.."])):
        s.stamp(art, x, 11, {**KEY, "A": ROSE[3], "F": ROSE[2]})
    return s


PLATE = [
    "...KKKKK...",
    ".KKNOOOOKK.",
    ".KNN333OOK.",
    "KNN33433OOK",
    "KNN3444 3OOK".replace(" ", ""),
    "KNN33433OOK",
    "KQNN333NOOK",
    ".KQNNNNNOK.",
    ".KKQQNNNKK.",
]


def plate_shelf():
    """Painted plates standing on edge, too good to eat from; two cups hang below."""
    s = Spr(32, 16)
    for x, name in ((0, "blue"), (11, "red"), (21, "green")):
        s.stamp(PLATE, x, 1, dyed(name))
    board(s, 1, 9, 30, 10, PINE)
    for x in (4, 25):
        ring(s, s.rect(x, 11, x + 2, 12))
        s.put(s.rect(x, 11, x + 1, 12), PINE[2])
        s.put(s.rect(x + 2, 11, x + 2, 12), PINE[1])
    for x, name in ((10, "blue"), (17, "red")):
        s.stamp([".KhK..", "KNOOK.", "K334OK", "KQNNK.", ".KKK.."], x, 11, dyed(name))
    return s


# --- from the still --------------------------------------------------------------------------
def terrarium():
    """A cave garden under a glass dome: moss, two glowing caps and one patient pebble."""
    s = Spr(16, 16)
    s.stamp([
        "......KKKK......",
        "....KKKhiKKK....",
        "..KKHHHHIIIJKK..",
        ".KHGGGGGGGGHIJK.",
        ".KGGGGGGGGGGIJK.",
        "KHGGGGGGIJJGGJJK",
        "KHGGIJJGJJWJGIJK",
        "KHGIJJWJGNQGGGIK",
        "KHGGGNQGGNQGGGIK",
        "KHGGcNQccNQddGIK",
        "KHbccccccdddddIK",
        "KHab344bbccccbIK",
        "KKaab33aabbbbaKK",
        "KghhhhhhhhhhhihK",
        "KrsssssttttttssK",
        ".KKKKKKKKKKKKKK."], 0, 0, KEY)
    return s


def alembic():
    """Glass bulb on a brass tripod, a long beak bent down into a tiny flask. All of it for show."""
    s = Spr(16, 24)
    s.stamp([
        "....KKKKKK......",
        "...KUVVVVVKK....",
        "..KUUKKKKVVVK...",
        "..KUVK..KKUVVK..",
        "..KUVK....KUVK..",
        "..KUVK....KUVK..",
        "..KhiK.....KVK..",
        ".KKUVKK....KVK..",
        "KUUUUVVK...KVK..",
        "KUUUVVVVK..KKK..",
        "K3344445K..KzK..",
        "K3334445K..KVK..",
        "K2333444K.KUVVK.",
        "K2233334K.KQQVVK",
        ".K22333K.K44445K",
        "KKKKKKKKKK33444K",
        "KghhhhhiKK23334K",
        "KKKKKKKKKKKKKKK.",
        ".KgKRoRKgK......",
        ".KgKyywKgK......",
        ".KgKKKKKgK......",
        "KKKKKKKKKKKKKKKK",
        "KrsssttttttuuusK",
        "KKKKKKKKKKKKKKKK"], 0, 0, {**dyed("teal"), "Q": STEEL[3]})
    return s


def dye_vats():
    """Three dark tubs, brim-full of red, blue and gold; a stirring stick in the blue, none has mixed."""
    s = Spr(32, 16)
    for x, name in ((0, "red"), (11, "blue"), (22, "gold")):
        s.stamp([
            "..KKKKKK..",
            ".K444455K.",
            "K34444455K",
            "K33344444K",
            "KK333333KK",
            "KsKKKKKKtK",
            "KrssssstsK",
            "KqrrrrrssK",
            "KSSTTTTUUK",
            "KqrrrrrssK",
            ".KqrrrrsK.",
            ".KKKKKKKK."], x, 4, dyed(name))
    s.stamp(["...KKK", "...KuK", "...KtK", "..KtK.", "..KsK.", "..KsK."], 13, 0, KEY)
    return s


FURNISH = {fn.__name__: fn for fn in (
    pot_stove, hearth_oven, copper_kettle, berry_pie, tea_set, bread_basket, spice_rack, plate_shelf, terrarium,
    alembic, dye_vats)}
