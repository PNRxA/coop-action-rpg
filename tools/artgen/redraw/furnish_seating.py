"""Furnishings of the player rooms, first part: beds, seats and tables.

Same set as the hub (hub_stations.py): ink outline, warm timber, flat cloth with a lit upper plane.
A piece fills its catalogue size (8 px cells, lodgings_art.py) and stands on the bottom row; a
surface starts with its ink line on row 0, so that small pieces can stand right on it.
"""
from __future__ import annotations

import artkit as kit
from artkit import CRIMSON, EARTH, GOLD, INK, MOSS, NAVY, TEAL, WOOD, Spr
from redraw.hub_furniture import ROSE
from redraw.hub_stations import KEY, PAPER, PLUM, WOOD_HI

R = kit.R

# timbers: lit top plane, face, shade, dark underside
PINE = (WOOD_HI, WOOD[4], WOOD[3], WOOD[2])
OAK = (WOOD[4], WOOD[3], WOOD[2], WOOD[1])
DARK = (EARTH[4], EARTH[3], EARTH[2], EARTH[1])

GREEN = [MOSS[0], MOSS[1], kit.hx("2d5c3b"), kit.hx("44783c"), KEY["c"], KEY["d"]]
CLOTHS = {"red": CRIMSON, "blue": NAVY, "green": GREEN, "plum": PLUM, "cream": PAPER, "gold": GOLD,
          "teal": TEAL, "rose": ROSE}


# --- shared pieces ---------------------------------------------------------------------------
def dyed(name, down=0):
    """KEY with the digits 0-5 set to a cloth, dark to light; `down` steps darker for heavy cloth."""
    return {**KEY, **{str(i): CLOTHS[name][max(i - down, 0)] for i in range(6)}}


def ring(s, m):
    s.put(R.dilate(m) & ~m, INK)


def skyline(s, runs, y1):
    """A mask with a hand-placed upper edge: runs of (x0, x1, top row), down to row y1."""
    m = s.rect(0, 0, -1, -1)
    for x0, x1, y0 in runs:
        m |= s.rect(x0, y0, x1, y1)
    return m


def cut(s, m, wood, line=True):
    """A sawn shape: flat face, lit upper edge, dark lower edge."""
    if line:
        ring(s, m)
    s.put(m, wood[1])
    s.put(m & ~R.shift(m, 0, -1), wood[3])
    s.put(m & ~R.shift(m, 0, 1), wood[0])


def board(s, x0, y0, x1, y1, wood):
    """A plank lying flat."""
    cut(s, s.rect(x0, y0, x1, y1), wood)
    if y1 - y0 > 2:
        s.put(s.rect(x0, y1 - 1, x1, y1 - 1), wood[2])


def leg(s, x0, y0, x1, y1, wood):
    """An upright: shade on the left, light on the right."""
    ring(s, s.rect(x0, y0, x1, y1))
    s.put(s.rect(x0, y0, x1, y1), wood[2])
    s.put(s.rect(x0, y0, x0, y1), wood[3])
    s.put(s.rect(x1, y0, x1, y1), wood[1])


def table_top(s, wood, grain=(), x0=1, x1=None):
    """The top of every surface: ink on row 0, two rows of plane, the front edge, a shadow line.
    grain: (x, length) of darker streaks in the plane."""
    x1 = s.w - 2 if x1 is None else x1
    ring(s, s.rect(x0, 1, x1, 3))
    s.put(s.rect(x0, 1, x1, 2), wood[0])
    for x, n in grain:
        s.put(s.rect(x, 2, x + n - 1, 2), wood[1])
    s.put(s.rect(x0, 3, x1, 3), wood[2])
    s.put(s.rect(x1 - 1, 3, x1, 3), wood[1])


def drape(s, m, ramp, tones=(4, 3, 2)):
    """Cloth lying over an edge: two lit rows on top, the hanging face, a dark hem."""
    ring(s, m)
    s.put(m, ramp[tones[1]])
    s.put(m & ~R.shift(m, 0, 2), ramp[tones[0]])
    s.put(m & ~R.shift(m, 0, -1), ramp[tones[2]])


# --- beds ------------------------------------------------------------------------------------
PILLOW = [
    "..KKKKKKKK..",
    ".KNOOOOOOOK.",
    "KNOOOOOOOONK",
    "KNNOOONNNNNK",
    "KQQNNNNNNQQK",
    ".KKQQQQQQKK.",
]


def straw_cot():
    """A ticking sack full of lumps on a plain rail; straw pokes out of every seam."""
    s = Spr(40, 16)
    for x in (4, 33):
        leg(s, x, 11, x + 2, 14, PINE)
    sack = skyline(s, [(2, 2, 8), (3, 4, 7), (5, 14, 6), (15, 16, 5), (17, 21, 4), (22, 23, 5), (24, 26, 6),
                       (27, 28, 5), (29, 33, 4), (34, 35, 5), (36, 36, 6), (37, 37, 8)], 9)
    drape(s, sack, PAPER, (3, 2, 1))
    for x in (18, 25, 31):
        s.put(sack & s.rect(x, 0, x + 1, 9), NAVY[4])
        s.put(sack & s.rect(x, 8, x + 1, 9), NAVY[3])
    board(s, 2, 11, 37, 12, PINE)
    s.stamp(["h.KhK", "hhKhh", "KghhK", ".KgK."], 20, 2, KEY)
    s.stamp(["hh", "gg", "hh"], 38, 6, KEY)
    s.stamp(PILLOW, 2, 1, KEY)
    s.stamp([".hhKK", "Kgghh", ".KKKK"], 23, 13, KEY)
    return s


def bedstead(wood, knob_y):
    """Head post, foot post, rail and sheet: what both beds share. The cover comes on top."""
    s = Spr(48, 24)
    s.put(s.rect(7, 11, 41, 20), INK)
    s.put(s.rect(7, 12, 40, 15), PAPER[3])
    s.put(s.rect(7, 15, 40, 15), PAPER[2])
    board(s, 7, 17, 40, 19, wood)
    leg(s, 2, knob_y + 3, 6, 22, wood)
    leg(s, 41, 11, 45, 22, wood)
    s.stamp(PILLOW, 7, 7, KEY)
    return s


def pine_bed():
    """Round knobs, a blue blanket with two feet under it, slippers waiting below."""
    s = bedstead(PINE, 2)
    knob = [".KKKKK.", "KstuutK", "KsttutK", ".KsttK."]
    s.stamp(knob, 1, 1, KEY)
    s.stamp(knob, 40, 7, KEY)
    cover = skyline(s, [(19, 20, 10), (21, 32, 9), (33, 33, 8), (34, 35, 7), (36, 36, 8), (37, 38, 7), (39, 39, 8)], 17)
    drape(s, cover, NAVY)
    s.put(cover & s.rect(23, 0, 24, 17), NAVY[5])
    s.put(cover & s.rect(23, 11, 24, 17), NAVY[4])
    s.put(cover & s.rect(21, 14, 40, 14), PAPER[2])
    s.put(s.rect(19, 10, 20, 17), PAPER[4])
    s.put(s.rect(19, 12, 20, 17), PAPER[2])
    s.put(s.rect(21, 11, 21, 17), NAVY[2])
    s.stamp([".KKK..KKK..", "KRRRKKRRRK.", "KRCRRKRCRRK", "KKKKKKKKKKK"], 24, 20,
            {**KEY, "R": CRIMSON[3], "C": CRIMSON[2]})
    return s


def quilted_bed():
    """A dark carved frame and a thick quilt of Lanternrest red, sewn with gold."""
    s = bedstead(DARK, 0)
    k = {**KEY, "1": EARTH[1], "2": EARTH[2], "3": EARTH[3], "4": EARTH[4]}
    s.stamp([".KKKKK.", "K34444K", "K3KK34K", "K33K34K", "K23334K", ".K2334K"], 1, 0, k)
    s.stamp([".KKKKK.", "K34444K", "K3KK34K", "K2333K."], 40, 8, k)
    cover = skyline(s, [(18, 18, 10), (19, 21, 9), (22, 37, 8), (38, 39, 9), (40, 40, 10)], 17)
    for x in (18, 24, 30, 36):              # scalloped hem
        cover |= s.rect(x + 1, 18, x + 3, 18) & s.rect(0, 0, 40, 23)
    ring(s, cover)
    for j, y in enumerate((7, 11, 15)):
        for i, x in enumerate((18, 24, 30, 36)):
            m = cover & s.rect(x, y, x + 5, y + 3)
            warm = (i + j) % 2
            s.put(m, CRIMSON[3 if warm else 2])
            s.put(m & s.rect(x, y, x + 5, y + (1 if j == 0 else 0)), CRIMSON[4 if warm else 3])
    for x, y in ((24, 11), (30, 11), (36, 11), (24, 15), (30, 15), (36, 15)):
        s.put(s.rect(x - 1, y - 1, x, y - 1), GOLD[3])
    s.put(cover & ~R.shift(cover, 0, -1), CRIMSON[1])
    s.put(s.px((17, 9), (18, 9)), INK)
    s.put(s.rect(9, 18, 16, 18), EARTH[4])
    s.stamp(["1..1..1"], 9, 18, k)
    return s


# --- seats -----------------------------------------------------------------------------------
def plain_stool():
    """A thick round seat on three honest legs."""
    s = Spr(16, 16)
    s.stamp([
        "..KKKKKKKKKKKK..",
        ".KttuuuuuuuuutK.",
        "KttuuusssuuuuutK",
        "KrsttttttttttttK",
        ".KrrssssssssssK.",
        "..KKKKKKKKKKKK..",
        "..KrsKKqrKKstK..",
        "..KrsKKqrKKstK..",
        ".KrssK.KK.KsttK.",
        ".KrsK......KstK.",
        ".KKKK......KKKK."], 0, 5, KEY)
    s.stamp(["KqrK", "KqrK", ".KK."], 6, 11, KEY)
    return s


def cushioned_chair():
    """A grandmother's chair: red cushions, gold tassels, a crocheted cloth over the back."""
    s = Spr(16, 32)
    k = {**dyed("red"), "p": WOOD[0]}
    s.stamp([
        "..KK........KK..",
        ".KutK......KutK.",
        ".KttKKKKKKKKstK.",
        "..KKtuuuuuutKK..",
        "..KsKKKKKKKKtK..",
        "..KsOOOOOOOOtK..",
        "..KsNNOOOOOOtK..",
        "..KsNNNNNNNNtK..",
        "..Ks3NN44NN4tK..",
        "..Ks33444444tK..",
        "..Ks33344444tK..",
        "..Ks23334444tK..",
        "..Ks22333333tK..",
        "..KsK222333KtK..",
        "..KrsKKKKKKstK..",
        "..KKrssssssKKK..",
        ".KKKKKKKKKKKKKK.",
        "K34445555555444K",
        "K23444444444443K",
        "K22333333333332K",
        ".KKKKKKKKKKKKKK.",
        ".KKttttttttttKK.",
        ".hKrssssssssrKh.",
        ".gKKKKKKKKKKKKg.",
        "..KrsK....KstK..",
        "..KrsKKKKKKstK..",
        "..KrsssssssstK..",
        "..KrsKKKKKKstK..",
        "..KrsK....KstK..",
        ".KrssK....KsttK.",
        ".KKKKK....KKKKK."], 0, 1, k)
    return s


def pine_bench():
    """A long plank on two sawn trestles, a small checked cushion at the sprawler's end."""
    s = Spr(40, 16)
    board(s, 9, 11, 30, 12, PINE)
    for x, d in ((4, 1), (30, -1)):
        foot = s.rect(x + (d < 0), 8, x + 4 + (d < 0), 11) | s.rect(x, 12, x + 5, 14)
        cut(s, foot, PINE)
        s.put(foot & s.rect(x, 9, x + 1, 14), WOOD[3])
        s.stamp(["KK", "KK"], x + 2, 13, KEY)
    ring(s, s.rect(1, 6, 38, 8))
    s.put(s.rect(1, 6, 38, 7), PINE[0])
    s.put(s.rect(1, 8, 38, 8), PINE[2])
    s.put(s.rect(16, 7, 23, 7) | s.rect(28, 7, 31, 7), PINE[1])
    s.stamp([
        ".KKKKKKKKKK.",
        "K554455445KK",
        "K4433443344K",
        "K3344334433K",
        "K2233223322K",
        ".KKKKKKKKKK."], 2, 1, dyed("red"))
    s.stamp(["K55445544KK."], 2, 2, dyed("red"))
    return s


def garden_bench():
    """The bench with ideas above its station: a carved crest with a gilded knob, like a throne."""
    s = Spr(40, 24)
    s.put(s.rect(4, 7, 35, 15), INK)
    for x in (6, 11, 16, 21, 26, 31):
        s.put(s.rect(x, 7, x + 2, 14), OAK[2])
        s.put(s.rect(x + 2, 7, x + 2, 14), OAK[1])
    crest = skyline(s, [(3, 9, 5), (10, 13, 4), (14, 25, 3), (26, 29, 4), (30, 36, 5)], 7)
    cut(s, crest, OAK)
    s.stamp(["qqKKqq", "sqKKqs"], 17, 5, KEY)
    s.stamp([".KKKK.", "KgihhK", "KfgghK", ".KKKK."], 17, 0, KEY)
    s.put(s.rect(7, 6, 13, 6) | s.rect(26, 6, 32, 6), OAK[3])
    for x in (2, 34):
        leg(s, x, 4, x + 3, 22, OAK)
        s.stamp([".KKKK.", "KsttuK", "KrsttK", ".KKKK."], x - 1, 1, KEY)
    board(s, 6, 19, 33, 20, OAK)
    ring(s, s.rect(1, 14, 38, 16))
    s.put(s.rect(1, 14, 38, 15), OAK[0])
    s.put(s.rect(1, 16, 38, 16), OAK[2])
    s.put(s.rect(9, 15, 16, 15) | s.rect(25, 15, 29, 15), OAK[1])
    return s


CHAIR = [                                   # 24 x 24: deep seat, rolled arms, short feet
    "......KKKKKKKKKKKK......",
    "....KK444444555555KK....",
    "...K3444444444444455K...",
    "..K334444444444444445K..",
    "..K334444444444444444K..",
    "..K333444444444444444K..",
    "..K333444444444444444K..",
    "..K333444444444444444K..",
    ".KKKK33444444444444KKKK.",
    "K4455K334444444444K4455K",
    "K3445K333444444444K3445K",
    "K3344K333333333333K3344K",
    "K2333KKKKKKKKKKKKKK2333K",
    "K2333K445555555555K2333K",
    "K2333K344444444444K2333K",
    "K2333K333333333333K2333K",
    "K2333KKKKKKKKKKKKKK2333K",
    "K2333K222333333333K2333K",
    "K2233K222233333333K2233K",
    "K2222K222222222222K2222K",
    "KKKKKKKKKKKKKKKKKKKKKKKK",
    ".KrsK..............KrsK.",
    ".KqrK..............KqrK.",
    ".KKKK..............KKKK.",
]


def green_armchair():
    """Deep buttoned back and a tuft of real moss that nobody dares to brush off."""
    s = Spr(24, 24)
    k = dyed("green", 1)
    s.stamp(CHAIR, 0, 0, k)
    for x, y in ((6, 4), (11, 4), (16, 4), (8, 8), (14, 8)):
        s.stamp(["22", "55"], x, y, k)
    s.stamp([".KKKK.", "KdddcK", "ccddcc", "bccccb", "bbKbcK", "KbK.K."], 0, 7, KEY)
    return s


def plum_armchair():
    """The colour of dusk, with a knitted throw left over one arm."""
    s = Spr(24, 24)
    k = {**dyed("plum", 1), "A": ROSE[3], "F": ROSE[2]}
    s.stamp(CHAIR, 0, 0, k)
    s.stamp([".hh..", "ii...", "ii...", "hhi.h", ".hhh."], 9, 3, k)
    s.stamp([
        ".KKKKKK",
        "KNOOOOK",
        "KQNNNOK",
        "KFAAAAK",
        "KFFAAAK",
        "KQNNNOK",
        "KfgghhK",
        "KfggghK",
        "KQNNNOK",
        "KFAAAAK",
        "KQQNNNK",
        "KNKNKNK",
        ".K.K.K."], 17, 7, k)
    return s


# --- tables ----------------------------------------------------------------------------------
def oak_table():
    """Solid oak: a thick top, turned legs, a small lantern carved into the apron."""
    s = Spr(40, 16)
    ring(s, s.rect(5, 4, 34, 6))
    s.put(s.rect(5, 4, 34, 6), OAK[2])
    s.put(s.rect(5, 4, 34, 4) | s.rect(5, 6, 34, 6), OAK[3])
    s.stamp(["KtttsK", ".KssK."], 17, 5, KEY)
    s.stamp(["ghhg", "ghhg"], 18, 4, KEY)
    board(s, 6, 11, 33, 12, OAK)
    for x in (3, 32):
        s.stamp(["KrsstK", "KrsstK", ".KrtK.", ".KrtK.", "KrsstK", "KrsstK", "KqrssK", ".KrsK.", "KrsstK",
                 "KqrssK", "KKKKKK"], x - 1, 5, KEY)
    table_top(s, OAK, ((5, 7), (18, 4), (27, 8)))
    return s


def round_table():
    """A round top on a turned foot, a lace cloth laid over the middle."""
    s = Spr(32, 16)
    s.stamp([
        "...KKrstKK...",
        "....KrstK....",
        "...KrssstK...",
        "...KqrsstK...",
        "....KrstK....",
        ".KKKKrstKKKK.",
        "KssttssstttsK",
        "KrrrKqrsKrrrK",
        "KKKK.KKK.KKKK"], 9, 7, KEY)
    top = s.rect(4, 1, 27, 1) | s.rect(2, 2, 29, 2) | s.rect(1, 3, 30, 3) | s.rect(3, 4, 28, 4)
    ring(s, top)
    s.put(s.rect(3, 0, 28, 0) | s.rect(1, 1, 3, 1) | s.rect(28, 1, 30, 1), INK)
    s.put(top, PINE[0])
    s.put(s.rect(1, 3, 30, 3) | s.rect(3, 4, 28, 4), PINE[2])
    s.put(s.rect(24, 3, 30, 3), PINE[1])
    s.stamp([
        "...OOOOOOOOOO...",
        "..OOOOOOOOOOOO..",
        "KNNNNNNNNNNNNNNK",
        "KNNQNNQNNQNNQNNK",
        ".KNNNNNNNNNNNNK.",
        "..KQNKQNNQKNQK..",
        "...KK.KQQK.KK...",
        ".......KK......."], 8, 1, KEY)
    return s


def long_table():
    """A trestle table for eight under a cream runner with a red hem."""
    s = Spr(64, 16)
    board(s, 7, 11, 56, 12, OAK)
    for x in (4, 29, 54):
        leg(s, x + 1, 5, x + 4, 13, OAK)
        s.stamp(["KsttttsK", "KKKKKKKK"], x - 1, 14, KEY)
    table_top(s, OAK, ((2, 3), (58, 4)))
    cloth = s.rect(8, 1, 55, 7)
    for x in range(8, 56, 8):
        cloth |= s.rect(x + 1, 8, x + 6, 8) | s.rect(x + 2, 9, x + 5, 9)
    s.put(R.dilate(cloth) & s.rect(7, 4, 56, 15) & ~cloth, INK)
    s.put(cloth, PAPER[3])
    s.put(cloth & s.rect(8, 1, 55, 2), PAPER[4])
    s.put(cloth & s.rect(8, 3, 55, 3), PAPER[2])
    k = dyed("red")
    for x in range(8, 56, 8):
        s.stamp(["...33...", "..3443..", "...33...", "2......2", ".2....2.", "..2222.."], x, 4, k)
    return s


def writing_desk():
    """A desk with pigeonholes: ink, a quill and one unfinished letter under the upper shelf."""
    s = Spr(40, 24)
    s.put(s.rect(1, 4, 38, 11), INK)
    s.put(s.rect(3, 5, 36, 10), EARTH[1])
    for x in (2, 25, 36):
        leg(s, x, 4, x + 1, 10, DARK)
    # letters and scrolls in the pigeonholes
    s.put(s.rect(27, 7, 35, 7), DARK[1])
    s.stamp(["NQNQ.NQ", "NQNQ.NQ"], 28, 5, KEY)
    s.stamp([".OOOO..RR", "NNNNN..RR", "QQQQQ..RR"], 27, 8, {**KEY, "R": CRIMSON[2]})
    # slab, drawers, leg
    s.put(s.rect(23, 15, 37, 23), INK)
    s.put(s.rect(24, 15, 36, 22), DARK[2])
    for y in (15, 19):
        s.put(s.rect(25, y, 35, y + 2), DARK[1])
        s.put(s.rect(25, y, 35, y), DARK[0])
        s.put(s.rect(24, y + 3, 36, y + 3), DARK[3])
        s.stamp(["hg"], 29, y + 1, KEY)
    leg(s, 3, 14, 6, 22, DARK)
    board(s, 7, 19, 22, 20, DARK)
    ring(s, s.rect(1, 11, 38, 13))
    s.put(s.rect(1, 11, 38, 12), DARK[0])
    s.put(s.rect(1, 13, 38, 13), DARK[2])
    # the letter, the ink and the quill
    s.stamp([".KKKKKKKK.", "KOOOOOOOOK", "KOPPPPPOOK", "KNNNNNNNNK", "KNPPPNNNNK", "KQQQQQQQQK",
             ".KKKKKKKK."], 5, 9, KEY)
    s.stamp([".....OO", "....ONK", "...ONK.", "KKKNK..", "KUTVK..", "KSTUK..", "KKKKK.."], 17, 5, KEY)
    table_top(s, DARK, ((6, 9), (23, 6)))
    return s


FURNISH = {fn.__name__: fn for fn in (
    straw_cot, pine_bed, quilted_bed, plain_stool, cushioned_chair, pine_bench, garden_bench, green_armchair,
    plum_armchair, oak_table, round_table, long_table, writing_desk)}
