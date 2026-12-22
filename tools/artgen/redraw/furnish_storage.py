"""Furnishings of the player rooms, second part: storage, shelves on the wall, rugs and curios.

Built from the timbers and cloths of furnish_seating.py. Rugs lie nearly edge-on: three rows of
weave between two ink lines at the foot of their cell.
"""
from __future__ import annotations

from artkit import CRIMSON, EARTH, GOLD, INK, NAVY, STEEL, STONE, TEAL, WOOD, Spr
from redraw.furnish_seating import CLOTHS, DARK, OAK, PINE, board, dyed, leg, ring, table_top
from redraw.hub_stations import KEY, PADLOCK, PAPER, PLUM, STASH_KEY, slab


# --- storage ---------------------------------------------------------------------------------
def pine_crate():
    """A nailed crate with a brace; straw packing sticks out of the gap below it."""
    s = Spr(16, 16)
    s.stamp([
        "KKKKKKKKKKKKKKKK",
        "KttsKqqqqqqKttsK",
        "KttsuuqqqqqKttsK",
        "KttsttuuqqqKttsK",
        "KttsrrttuuqKttsK",
        "KttsqqrrttuuttsK",
        "KttsqqqqrrttttsK",
        "KttsqhqqqqrrttsK",
        "KttshhhgqqqqttsK",
        "KuuuuuuuuuuuuuuK",
        "KsssssssssssssrK",
        "KKKKKKKKKKKKKKKK"], 0, 4, KEY)
    s.stamp(["ff"], 1, 13, {"f": WOOD[2]})
    s.stamp(["ff"], 12, 13, {"f": WOOD[2]})
    table_top(s, PINE, ((3, 5),))
    return s


BOOK = {"a": "red", "b": "blue", "c": "green", "d": "plum", "e": "cream", "f": "gold", "g": "teal", "h": "rose"}


def books(s, x, base, row):
    """Spines standing on row `base`: (cloth letter, width, height, band row or 0)."""
    for c, w, h, band in row:
        ramp = CLOTHS[BOOK[c]]
        y = base - h + 1
        ring(s, s.rect(x, y, x + w - 1, base))
        s.put(s.rect(x, y, x + w - 1, base), ramp[3 if c != "e" else 2])
        s.put(s.rect(x, y, x, base), ramp[2 if c != "e" else 1])
        if w > 2:
            s.put(s.rect(x + w - 1, y, x + w - 1, base), ramp[4 if c != "e" else 3])
        if band:
            s.put(s.rect(x, y + band, x + w - 1, y + band), GOLD[3] if c not in "fe" else GOLD[1])
        x += w + 1


def tall_bookcase():
    """Four full shelves; a gilt lantern on the thickest spine, a real one on the shelf above."""
    s = Spr(32, 48)
    s.put(s.rect(1, 2, 30, 47), INK)
    s.put(s.rect(4, 5, 27, 44), EARTH[0])
    rows = {
        13: (("a", 3, 7, 2), ("b", 2, 6, 0), ("e", 2, 7, 0), ("c", 3, 6, 2), ("a", 2, 7, 0), ("f", 3, 5, 0),
             ("g", 2, 7, 2)),
        23: (("d", 3, 7, 2), ("d", 3, 7, 2)),
        33: (("c", 2, 7, 0), ("b", 5, 7, 0), ("h", 2, 6, 2), ("e", 3, 7, 2)),
        43: (("f", 2, 6, 0), ("a", 3, 7, 2), ("a", 3, 7, 2), ("g", 3, 6, 0), ("b", 2, 7, 2), ("d", 2, 6, 0),
             ("e", 2, 5, 0)),
    }
    for base, row in rows.items():
        books(s, 5, base, row)
    s.stamp([".h.", "hih", "hih", ".h."], 9, 28, KEY)
    # one leans, two lie flat; a brass lantern lives between them
    s.stamp([".KKK....", "KCDEK...", "KBCDEK..", ".KBCDEK.", "..KBCDEK", "...KBCDK", "....KBCK"], 20, 27, KEY)
    s.stamp(["..K..", ".KhK.", "KghhK", "KoywK", "KywyK", "KghhK", ".KKK."], 14, 17, KEY)
    s.stamp(["KKKKKKK.", "KUUUVVK.", "KKKKKKKK", "KTDDDEEK", "KCCCDDDK"], 20, 19,
            {**KEY, "U": TEAL[2], "V": TEAL[3], "T": KEY["B"]})
    for y in (14, 24, 34, 44):
        board(s, 4, y, 27, y + 1, DARK)
    for x in (2, 28):
        leg(s, x, 5, x + 1, 46, DARK)
    s.put(s.rect(4, 45, 27, 46), DARK[2])
    s.put(s.rect(9, 46, 22, 46), INK)
    ring(s, s.rect(1, 2, 30, 3))
    ring(s, s.rect(7, 1, 24, 1))
    s.put(s.rect(1, 2, 30, 2) | s.rect(7, 1, 24, 1), DARK[0])
    s.put(s.rect(1, 3, 30, 3) | s.rect(9, 2, 22, 2), DARK[2])
    s.stamp([".hh.", "ghhg"], 14, 1, KEY)
    return s


def pine_cupboard():
    """Two panelled doors held shut with a rope round the knobs; a blue sleeve is caught in the gap."""
    s = Spr(32, 40)
    s.put(s.rect(1, 4, 30, 39), INK)
    s.put(s.rect(2, 5, 29, 36), PINE[1])
    s.put(s.rect(2, 5, 3, 36), PINE[2])
    s.put(s.rect(2, 5, 29, 5), PINE[3])
    s.put(s.rect(2, 36, 29, 36), PINE[3])
    for x in (2, 25):
        s.stamp(["KsttsK", "KrsstK", "KKKKKK"], x - 1, 37, KEY)
    for x0 in (4, 17):
        x1 = x0 + 10
        s.put(s.rect(x0 - 1, 7, x1 + 1, 35), PINE[3])
        s.put(s.rect(x0, 7, x1, 34), PINE[1])
        s.put(s.rect(x0, 7, x1, 7), PINE[0])
        for y0, y1 in ((10, 18), (24, 32)):
            s.put(s.rect(x0 + 2, y0, x1 - 2, y1), PINE[2])
            s.put(s.rect(x0 + 2, y0, x1 - 2, y0) | s.rect(x0 + 2, y0, x0 + 2, y1), PINE[3])
            s.put(s.rect(x0 + 3, y1, x1 - 2, y1), PINE[0])
        s.stamp(["qtq", "ttt", "qtq"], x0 + 4, 13, KEY)
    s.put(s.rect(15, 7, 16, 35), INK)
    # knobs and rope
    s.stamp([
        ".KK......KK.",
        "KhiNq..qNhiK",
        "KghNOqqONghK",
        ".KKqNOONqKK.",
        "...qNQQNq...",
        "..qNQqqQNq..",
        "..qNq..qNq..",
        "...q....q..."], 10, 18, KEY)
    k = dyed("blue")
    s.stamp(["K44K", "K34K", "K345K", "K334K", "KNOOK", ".KKK."], 14, 30, k)
    table_top(s, PINE, ((5, 6), (19, 8)), 1, 30)
    return s


def oak_chest():
    """A flat lid, two iron straps and a big lock without a key; somebody has tried a knife on it."""
    s = Spr(24, 16)
    s.stamp([
        "KqqqSSqqqqqqqqqqqqSSqqqK",
        "KsssSTttttttttttttSTtttK",
        "KrssSTssssssssssssSTsssK",
        "KrssSTssssssssssssSTsssK",
        "KqqqSSqqqqqqqqqqqqSSqqqK",
        "KsttTUttttttttttttTUtttK",
        "KrssSTsssssssssuusSTsssK",
        "KrssSTssssssssssusSTsssK",
        "KrrrSTrrrrrrrrrrrrSTrrrK",
        "KKKKKKKKKKKKKKKKKKKKKKKK",
        "KrssK..............KrssK",
        "KKKKK..............KKKKK"], 0, 4, KEY)
    s.stamp([".KKKK.", "KTUVVK", "KTKKVK", "KTKKUK", "KSTTUK", ".KKKK."], 9, 4, KEY)
    table_top(s, OAK, ((8, 4), (14, 3)), 1, 22)
    for x in (4, 18):
        s.put(s.rect(x, 1, x + 1, 2), STEEL[3])
        s.put(s.rect(x, 3, x + 1, 3), STEEL[1])
    return s


def keepers_chest():
    """The little sister of Lanternrest's stash: plum planks, brass, the same teal lock."""
    s = Spr(24, 16)
    s.stamp([
        "..KKKKKKKKKKKKKKKKKKKK..",
        ".KhhhhhhhhhhhhhhhhhhhhK.",
        "Kghh5555555555555555hhgK",
        "K3gg4444444444444444ghhK",
        "KhhhhhhhhhhhhhhhhhhhhhhK",
        "KffffffffffffffffffffffK",
        "K2gh3444444444444443ghfK",
        "K2gh3333333333333333ghfK",
        "K1gg2222222222222222ggfK",
        "K2gh3444444444444443ghfK",
        "K2gh3333333333333333ghfK",
        "K1gg2222222222222222gg1K",
        "KggggggggggggggggggggggK",
        "KKKKKKKKKKKKKKKKKKKKKKKK",
        "KggK................KggK",
        "KKKK................KKKK"], 0, 0, STASH_KEY)
    s.stamp(PADLOCK, 8, 3, STASH_KEY)
    return s


# --- shelves on the wall ---------------------------------------------------------------------
def wall_board(s, y, wood):
    """A shelf from side to side on two scrolled brackets."""
    for x in (4, s.w - 8):
        ring(s, s.rect(x, y + 2, x + 3, y + 3) | s.rect(x + 1, y + 4, x + 2, y + 4))
        s.put(s.rect(x, y + 2, x + 3, y + 3) | s.rect(x + 1, y + 4, x + 2, y + 4), wood[2])
        s.put(s.rect(x + 3, y + 2, x + 3, y + 3), wood[1])
    board(s, 1, y, s.w - 2, y + 1, wood)


def book_nook():
    """A short row of well-thumbed books, one with its ribbon out, and a cup that was forgotten."""
    s = Spr(32, 16)
    books(s, 2, 9, (("a", 3, 8, 2), ("b", 2, 7, 0), ("e", 3, 8, 2), ("c", 2, 6, 0), ("d", 3, 8, 2)))
    s.stamp([
        "..KKKKKK..",
        "..KNNOOKK.",
        "..KQNNOKOK",
        "..KQNNNKK.",
        ".KKKKKKKK.",
        ".KghhhhNK.",
        "KKKKKKKKKK",
        "KIJJJJJJNK"], 20, 1, KEY)
    wall_board(s, 10, OAK)
    s.stamp(["33", "33", "3."], 9, 10, {"3": CRIMSON[3]})
    return s


def flask(s, art, x, base, liquid):
    """A stoppered bottle standing on row `base`; digits 2-5 are its liquid."""
    key = {**KEY, **{str(i): c for i, c in enumerate(liquid)}, "z": WOOD[3], "l": KEY["U"], "m": KEY["V"]}
    s.stamp(art, x, base - len(art) + 1, key)


ROUND = ["..KKK..", "..KzK..", "..KmK..", ".KKmKK.", "KlllmmK", "K344mmK", "K23344K", "K22334K", ".KKKKK."]
TALL = [".KKK.", ".KzK.", ".KmK.", "KllmK", "KllmK", "K34mK", "K234K", "K234K", "K223K", "KKKKK"]
CONE = ["..KKK..", "..KzK..", "..KmK..", "..KmK..", ".KllmK.", ".K34mK.", "K3344mK", "K22334K", ".KKKKK."]


def potion_shelf():
    """Four bottles, four shapes, four colours, lined up to catch the light."""
    s = Spr(32, 16)
    flask(s, ROUND, 1, 10, CRIMSON)
    flask(s, TALL, 9, 10, TEAL)
    flask(s, CONE, 15, 10, GOLD)
    flask(s, ROUND, 23, 10, PLUM)
    wall_board(s, 11, DARK)
    return s


# --- rugs ------------------------------------------------------------------------------------
def rug_base(w, ramp, tones=(4, 3, 2)):
    """Three rows of weave, a little narrower at the back, with a cream fringe at both ends."""
    s = Spr(w, 8)
    s.put(s.rect(2, 3, w - 3, 3) | s.rect(1, 4, w - 2, 4) | s.rect(0, 5, w - 1, 7), INK)
    s.put(s.rect(2, 4, w - 3, 4), ramp[tones[0]])
    s.put(s.rect(1, 5, w - 2, 5), ramp[tones[1]])
    s.put(s.rect(1, 6, w - 2, 6), ramp[tones[2]])
    s.stamp([".OOK", "NNNK", "QKNK"], 0, 4, KEY)
    s.stamp(["KOO.", "KNNN", "KNKQ"], w - 4, 4, KEY)
    return s


def patchwork_rug():
    """Squares of every colour Lanternrest ever dyed; every other one has a cream patch sewn on."""
    s = rug_base(48, PLUM)
    for i, name in enumerate(("red", "gold", "blue", "rose", "green", "plum", "teal", "gold", "red", "blue")):
        x = 4 + i * 4
        s.stamp(["4444", "3NN3" if i % 2 else "3333", "2222"], x, 4, dyed(name))
    return s


def woven_rug():
    """Red wool with a row of gold diamonds."""
    s = rug_base(56, CRIMSON)
    for x in range(5, 48, 8):
        s.stamp(["..hh..", "hhRRhh", "..gg.."], x, 4, {**KEY, "R": CRIMSON[1]})
    return s


def blue_runner():
    """A long runner: broad blue fields between cream stripes."""
    s = rug_base(64, NAVY)
    for x in range(7, 57, 8):
        s.stamp(["OO", "NN", "QQ"], x, 4, KEY)
    for x in range(11, 54, 8):
        s.stamp(["22", "11"], x, 5, dyed("blue"))
    return s


def plate_rug():
    """A stone-grey mat with sewn-on pressure plates: brass edge, teal light, no click."""
    s = rug_base(40, STONE, (3, 2, 1))
    for x in (6, 16, 26):
        s.stamp([".KhhhhK.", "KgJJJJgK", "KfIIIIfK"], x, 4, KEY)
    return s


# --- curios ----------------------------------------------------------------------------------
def display_anvil():
    """A polished anvil on a dark plinth with a brass plate; its face has never seen a hammer."""
    s = Spr(32, 24)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKKKKKKKKKKK.",
        "KVVVVVVVVVVVVVVVVVVVVVVWWWWWWVVK",
        "KSUUUUUUTSUUUUUUUUUUUUUUUVVVVVVK",
        ".KSTUUUUTSTTUUUUUUUUUUUUUUUVVVUK",
        "..KSTTTTTSTTTTTTTTTTTTUUUUUUUUUK",
        "...KKSSSSSSTTTTTTTTTTTTTTTTTTUUK",
        ".....KKKKKKSSTTTTTTTTTKKKKKKKKK.",
        "..........KSTTTTUUTTSK..........",
        "..........KSTTTTUUTTSK..........",
        ".........KSSTTTTUUUTTSK.........",
        ".......KKUUUUUUUVVVVVVVKK.......",
        "......KSTTTTTTTTTUUUUUUUTK......",
        "......KSSSSSTTTTTTTTTTTTTK......",
        "......KKKKKKKKKKKKKKKKKKKK......"], 0, 0, {**KEY, "W": STEEL[5]})
    s.put(s.rect(3, 14, 28, 23), INK)
    s.put(s.rect(4, 14, 27, 15), DARK[0])
    s.put(s.rect(5, 16, 26, 19), DARK[2])
    s.put(s.rect(5, 16, 5, 19), DARK[3])
    s.put(s.rect(25, 16, 26, 19), DARK[1])
    s.put(s.rect(5, 16, 26, 16), DARK[3])
    board(s, 3, 21, 28, 22, DARK)
    s.stamp(["KKKKKKKKKK", "KhiiihhhgK", "KghffhffgK", "KKKKKKKKKK"], 11, 16, KEY)
    return s


def armour_stand():
    """An empty suit on a post: plumed helm, brass trim, a red sash; nobody inside."""
    s = Spr(24, 40)
    k = {**KEY, "2": CRIMSON[2], "3": CRIMSON[3], "4": CRIMSON[4]}
    s.stamp([
        "..........KKKKK.........",
        ".........K34444K........",
        "........K3344444K.......",
        "........K233KKK44K......",
        "........K23KUUUKKK......",
        ".......KK2KUUVVVK.......",
        ".......KTKTUUVVVVK......",
        ".......KTTTUUUVVVK......",
        ".......KSnnnnnnnnK......",
        ".......KSTnnKnnnUK......",
        ".......KSTTUUUUVUK......",
        "........KSTTKUKUK.......",
        "........KKSTTTUKK.......",
        "...KKKKKKghhhhhhKKKKKK..",
        "..KTUUUKKKKKKKKKKUUVVVK.",
        ".KSTUUUUKTUUUUVVKTUUVVVK",
        ".KSTTUUUKTUUUVVVKTTUUUVK",
        ".KSSTTTTKTTUUVVVKSTTUUUK",
        ".KKghhhKKTTUUUVVKKghhhKK",
        "..KSTUK.KSTUUUUVK.KTUVK.",
        "..KSTUK.KSTTUUUUK.KTUUK.",
        "..KSTUK.K3TTTUUUK.KTUUK.",
        "..KKKKK.K333TTTUK.KKKKK.",
        "..KSTUK.K2333333K.KTUVK.",
        "..KSTTK.KghhhhihK.KTTUK.",
        "...KKK.KSTUKTUKUVK.KKK..",
        ".......KSTUKTUKUVK......",
        "......KSTTUKTUKUUVK.....",
        "......KSSTTKTUKTUUK.....",
        "......KKKKKKKKKKKKK....."], 0, 0, k)
    # post and foot
    s.stamp([
        "....KrstK....",
        "....KrstK....",
        "....KrstK....",
        "....KrstK....",
        "....KrstK....",
        "..KKKrstKKK..",
        ".KttttuuuuuK.",
        "KrsssssstttsK",
        "KqrrrrrrrrrrK",
        "KKKKKKKKKKKKK"], 6, 30, KEY)
    return s


def blue_vase():
    """Three flowers and the glint of one forgotten coin."""
    s = Spr(8, 24)
    k = {**dyed("blue"), "A": KEY["a"], "B": KEY["b"], "r": CLOTHS["rose"][3], "s": CLOTHS["rose"][4]}
    s.stamp([
        "....KKK.",
        "...KssrK",
        ".KKKrisK",
        "KOOKKrrK",
        "KOhOKKK.",
        "KNOK.BK.",
        ".KBKKBK.",
        ".KBKiiK.",
        ".KBKihK.",
        "..KBBKK.",
        "..KBBBK.",
        ".KKKKKK.",
        "K34455hK",
        ".KKKKKK.",
        "..K34K..",
        ".K3445K.",
        "K334455K",
        "K334445K",
        "KNNNNNNK",
        "K233444K",
        "K223334K",
        ".K2233K.",
        ".K1223K.",
        "..KKKK.."], 0, 0, k)
    return s


def bell_replica():
    """The Trial Gate's bell, hand-sized, in a little frame on a stone foot; its clapper is tied up."""
    s = Spr(16, 24)
    s.put(s.rect(0, 19, 15, 23), INK)
    slab(s, 1, 20, 14, 22)
    s.stamp(["IJJI"], 6, 21, KEY)
    for x in (1, 12):
        leg(s, x, 3, x + 2, 19, OAK)
    board(s, 1, 1, 14, 2, OAK)
    s.stamp([
        "...KhgK...",
        "...KKKK...",
        "..KghiiK..",
        "..KghhiK..",
        "..KghhiK..",
        ".KfghhiiK.",
        ".KfghhhiK.",
        ".KfghhhiK.",
        "KfgghhhiiK",
        "KghhhhiiiK",
        "KffggggggK",
        ".KKRRRSKK.",
        "..KRKKSK..",
        "..KK..KK.."], 3, 3, {**KEY, "R": CRIMSON[3], "S": CRIMSON[4]})
    return s


def altar_replica():
    """The Gloam Crossing's altar, small enough for a room: three steps, a teal seal, the light home."""
    s = Spr(24, 24)
    s.put(s.rect(0, 20, 23, 23) | s.rect(2, 17, 21, 20) | s.rect(5, 12, 18, 17) | s.rect(3, 9, 20, 13), INK)
    slab(s, 1, 21, 22, 22)
    slab(s, 3, 18, 20, 19)
    slab(s, 6, 13, 17, 16)
    slab(s, 4, 10, 19, 12, mid=3, hi=4)
    s.stamp(["KKKKKKKK", "KIJJJJIK", "KIKKKKIK", "KHIIIIHK", "KKKKKKKK"], 8, 13, KEY)
    for x in (3, 17):
        s.stamp([".KK.", "KhiK", "KghK", "KghK", "KfgK", "KfgK"], x, 4, KEY)
    s.stamp([
        "...KKKK...",
        "..KghiiK..",
        ".KghhhiiK.",
        "KKKKKKKKKK",
        ".KRoyyoRK.",
        ".KoyywyoK.",
        ".KoywwyoK.",
        ".KyywwwyK.",
        "KghhhhiihK",
        ".KKKKKKKK."], 7, 0, KEY)
    return s


FURNISH = {fn.__name__: fn for fn in (
    pine_crate, tall_bookcase, pine_cupboard, oak_chest, keepers_chest, book_nook, potion_shelf, patchwork_rug,
    woven_rug, blue_runner, plate_rug, display_anvil, armour_stand, blue_vase, bell_replica, altar_replica)}
