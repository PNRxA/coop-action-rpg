"""Doors that belong to their place: a gate per biome and the piece of wall behind every door.

`gate` (ruins, the fallback) and `gate_<biome>` share the iron: only bars, points and the brass lock are
bright, so a shut gate reads as blocked in the dark. The frame is the biome's own rock in the values of
its tiles, without an ink ring: uneven outer edge, moss / frost / ash over the foot. `door_surround` is
scenery behind the terrain: the biome's back wall, higher around the door, falling to the ground on both
sides. One tone apart at most, no lit lip, so nobody takes it for something to stand on.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, GOLD, INK, MOSS, WOOD, Spr, hx

from .ruins_props import calm

R = kit.R
IRON = [hx("1d1930"), hx("34344f"), hx("54607c"), hx("8492a4"), hx("b9c6cb")]
# How far the portcullis is up. The winch bites, the iron comes loose late, runs, hits the stop
# and drops back onto the catch ("open").
LIFT = (1, 4, 13, 26, 34)
OPEN = 31
DOORWAY = [(5, 48), (5, 13), (7, 9), (11, 7), (21, 7), (25, 9), (27, 13), (27, 48)]


# --- the iron, the same everywhere -------------------------------------------------------------
def grate(s, door, lift):
    """A slab of shadow, four broad bars, three bands, a brass lock plate. Returns the lock's mask."""
    leaf = door & s.rect(5, 0, 26, 45 - lift)
    s.put(leaf, IRON[0])
    for x in (6, 11, 18, 23):
        bar = s.rect(x, 0, x + 2, 43 - lift) & door
        s.put(bar, IRON[2])
        s.put(bar & s.rect(x + 2, 0, x + 2, 47), IRON[3])
        tip = 44 - lift
        if tip > 8:
            s.put((s.rect(x, tip, x + 2, tip) | s.rect(x + 1, tip + 1, x + 1, tip + 2)) & door, IRON[3])
    for y in (14, 25, 36):
        band = s.rect(5, y - lift, 26, y + 2 - lift) & door
        s.put(R.shift(band, 0, 1) & leaf, IRON[0])
        s.put(band, IRON[2])
        s.put(band & s.rect(0, y - lift, 31, y - lift), IRON[4])
        s.put(band & s.rect(0, y + 2 - lift, 31, y + 2 - lift), IRON[1])
    lock = Spr(32, 48)
    lock.stamp([
        ".KKKKKKKK.",
        "KiiiiiiiiK",
        "KhhhKKhhhK",
        "KhhhKKhhhK",
        "KggggggggK",
        "KgggKKgggK",
        ".KffffffK.",
        "..KKKKKK.."], 11, 22 - lift, {"K": INK, "f": GOLD[0], "g": GOLD[1], "h": GOLD[2], "i": GOLD[3]})
    m = lock.alpha & door
    s.rgba[m] = lock.rgba[m]
    s.put(door & s.rect(5, 0, 26, 9) & R.dilate(~door), INK)          # shadow under the arch
    return lock.alpha


def grit(s, door, lock, step, tones):
    """Crumbs shaken from the arch, dust where the points left the ground."""
    for k, (x, y) in enumerate(((8, 11), (22, 10), (12, 12), (19, 13))):
        y += (0, 5, 13, 24, 32)[step] + k % 2 * 2
        if y < 46 and step + k % 2 < 5:
            s.put(s.rect(x, y, x + 1, y + 1) & door & ~lock, tones[k % 2])
    if step in (1, 2, 3):
        grow = (0, 2, 3, 2)[step]
        for x in (7, 24):
            puff = s.ell(x + (step if x > 16 else -step) * 0.4 + 0.5, 47, grow + 1.5, grow) & door & s.rect(0, 0, 31, 47)
            s.put(puff, tones[0])
            s.put(puff & R.shift(~puff, 0, 1), tones[1])


# --- frames ------------------------------------------------------------------------------------
def stone(s, m, lo, mid, hi):
    """One rough block: flat face, a lit top, a dark foot. No line around it."""
    s.put(m, mid)
    s.put(m & ~R.shift(m, 0, 1), hi)
    s.put(m & ~R.shift(m, 0, -1), lo)


def top_edge(s, tops, y1):
    """Everything below an uneven line (one height per column) down to row y1."""
    m = R.empty(s.w, s.h)
    for x, y in enumerate(tops):
        m[y:y1 + 1, x] = True
    return m


def jambs(s, left, right, chip=1):
    """[mask] of the blocks of both sides: (y0, y1, outer column), the outer corners knocked off."""
    out = []
    for x_in, rows in ((4, left), (27, right)):
        for y0, y1, x in rows:
            a, b = min(x, x_in), max(x, x_in)
            m = s.rect(a, y0, b, y1)
            if chip:
                m &= ~s.px((x, y0), (x, y1))
            out.append(m)
    return out


RUIN = {"k": hx("191328"), "p": hx("292338"), "q": hx("3d3550"), "r": hx("544a68"), "t": hx("6a6079"),
        "a": MOSS[1], "A": MOSS[0], "b": MOSS[2], "c": hx("4c7c40"), "d": hx("749c4a"),
        "1": hx("35222f"), "2": hx("523439"), "3": hx("774c42")}


def frame_ruins(s, door):
    """Violet blocks as in the sides of the terrain, moss on the lintel, a root over its right end."""
    lintel = top_edge(s, [9, 6, 5, 4, 4, 3, 3, 2, 2, 2, 3, 2, 2, 1, 1, 1, 1, 2, 2, 1, 1, 2, 3, 3, 3, 4, 4, 5, 5, 6, 8, 11], 13)
    for m in jambs(s, [(12, 20, 1), (21, 31, 0), (32, 38, 2), (39, 47, 1)], [(11, 17, 31), (18, 27, 30), (28, 38, 31), (39, 47, 29)]):
        stone(s, m & ~door, RUIN["k"], RUIN["q"], RUIN["r"])
    for a, b in ((0, 10), (11, 20), (21, 31)):
        stone(s, lintel & s.rect(a, 0, b, 13) & ~door, RUIN["k"], RUIN["q"], RUIN["r"])
    s.put((s.line((10, 2), (11, 8)) | s.line((21, 2), (20, 8))) & lintel & ~door, RUIN["k"])
    s.put(s.rect(13, 2, 17, 2) & lintel, RUIN["t"])
    s.put((s.rect(2, 25, 3, 29) | s.rect(28, 31, 29, 33) | s.rect(24, 6, 27, 7)) & ~door, RUIN["p"])
    # a root from the rock above, over the lintel and down the right side
    root = s.limb([(20, 2), (24, 2.6), (28, 6), (29.5, 12), (28.8, 19), (30, 26)], 1.5, 0.7)
    s.put(R.shift(root, 0, 1) & s.alpha & ~door, RUIN["k"])
    s.put(root, RUIN["2"])
    s.put(root & ~R.shift(root, 0, 1) & s.rect(0, 0, 28, 8), RUIN["3"])
    s.put(s.limb([(26, 4), (23, 7), (22.6, 11)], 0.8, 0.5), RUIN["2"])
    s.stamp([
        "...cddc....",
        ".cddddddc..",
        "cddccddccb.",
        "bccbbccbbba",
        "abba.abb.a.",
        "ab....ba...",
        ".a....a...."], 1, 1, RUIN)
    s.stamp([".cddc.", "bccbba", "ab.ba."], 14, 0, RUIN)
    s.stamp(["..d...", ".cdc..", "ccddc.", "bccdcc", "bbccbc"], 0, 43, RUIN)
    s.stamp(["....d.", ".d.cd.", "cddccb", "ccdbcb"], 26, 44, RUIN)


ICE = {"k": hx("0c0f20"), "p": hx("141a33"), "q": hx("1e2648"), "r": hx("2d3a66"), "t": hx("3a4d86"),
       "f": hx("2a6f9a"), "g": hx("4fb8d8"), "h": hx("a5e4ec")}


def facet(s, pts, split, lo, mid, hi, clip):
    """A shard: lit plane right of the ridge `split`, dark plane left of it."""
    m = s.poly(pts) & clip
    s.put(m, mid)
    s.put(m & s.poly(split), hi)
    s.put(m & ~R.shift(m, 1, 0), lo)
    return m


def frame_crystal(s, door):
    """Ink-blue rock in tall facets, two shards leaning together for a lintel, frost where it lies flat."""
    o = ~door
    base = top_edge(s, [14, 12, 10, 9, 8, 7, 6, 5, 4, 4, 3, 3, 2, 2, 1, 1, 2, 3, 3, 2, 2, 3, 4, 4, 5, 6, 7, 7, 8, 10, 13, 16], 47)
    base &= ~(s.poly([(-1, 26), (1.6, 32), (-1, 37)]) | s.poly([(33, 21), (30, 26), (33, 33)]))
    s.put(base & o, ICE["q"])
    for pts, tone in (
            ([(0, 13), (3, 9), (5, 14), (3, 27), (0, 24)], "r"), ([(3, 27), (5, 14), (5, 34), (2, 36)], "p"),
            ([(0, 36), (3, 33), (5, 48), (0, 48)], "r"), ([(3, 33), (5, 30), (5, 48), (4, 48)], "p"),
            ([(27, 13), (29, 8), (32, 17), (30, 25), (28, 22)], "r"), ([(27, 14), (28, 22), (30, 26), (27, 35)], "p"),
            ([(28, 34), (31, 31), (32, 48), (29, 48)], "r"), ([(27, 35), (28, 34), (29, 48), (27, 48)], "p"),
            ([(2, 11), (13, 1), (17, 3), (10, 9), (5, 13)], "r"), ([(5, 13), (10, 8), (17, 3), (17, 8), (9, 9)], "p"),
            ([(17, 4), (20, 1.5), (30, 9), (27, 12)], "r"), ([(17, 4), (27, 12), (25, 9), (17, 8)], "p")):
        s.put(s.poly(pts) & base & o, ICE[tone])
    s.put((s.line((13, 2), (6, 9)) | s.line((21, 3), (27, 8))) & base & o, ICE["t"])
    s.put(s.line((17, 3), (17, 8)) & base & o, ICE["k"])
    for x, y, art in ((8, 1, [".....gg", "...gffff", "ffff..f.", "ff......"]), (19, 2, ["gg.....", "ffgg...", ".fffff.", "...f.ff"]),
                      (0, 12, ["gg.", "ffg", "f.f"])):
        s.stamp(art, x, y, ICE, clip=base & o)
    s.stamp(["g...", "hg..", "ggg.", "fggg", "gggg"], 0, 43, ICE)
    s.stamp(["...g.", "g.gg.", "ggggg", "ggfgg"], 27, 44, ICE)


SOOTY = {"k": hx("1c1319"), "p": hx("3b292b"), "q": hx("4c3431"), "r": hx("6a4a3a"), "f": hx("56342e"), "g": hx("885432"),
         "h": hx("b6803e"), "i": hx("d5ac56"), "s": hx("433c4c"), "u": hx("665c66"), "c": hx("241a20")}


def frame_foundry(s, door):
    """Burnt brick ends as in the sides of the terrain, a brass plate folded over the lintel, ash at the foot."""
    o = ~door
    base = top_edge(s, [10, 9, 8] + [3] * 26 + [7, 8, 12], 13)
    s.put(base & o, SOOTY["c"])
    for m, tone in zip(jambs(s, [(11, 16, 1), (17, 23, 0), (24, 28, 2), (29, 35, 0), (36, 41, 1), (42, 47, 0)],
                             [(10, 17, 31), (18, 22, 30), (23, 30, 31), (31, 35, 29), (36, 42, 31), (43, 47, 30)], 0), "qpqqpqqpqqqp"):
        stone(s, m & o, SOOTY["k"], SOOTY[tone], SOOTY["r"])
        s.put(m & o & R.shift(~m, 0, -1), SOOTY["k"])
    # the arch: bricks on end, one gone
    for i, (x0, x1, y0) in enumerate(((3, 6, 7), (7, 10, 6), (11, 13, 6), (14, 17, 6), (18, 20, 6), (21, 24, 6), (25, 28, 7))):
        if i != 4:
            stone(s, s.rect(x0, y0, x1 - 1, 13) & o, SOOTY["k"], SOOTY["p" if i % 3 == 1 else "q"], SOOTY["r"])
    # the plate: lit edge, front, dark fold; its left end bent down, the right one torn short
    for y, tone in ((1, "i"), (2, "h"), (3, "h"), (4, "g"), (5, "k")):
        s.put(s.rect(3 - (y > 1), y, 27, y), SOOTY[tone])
    s.stamp(["ih", "hh", "hg", "hg", "gf", "ff", "gf", "kk"], 1, 2, SOOTY)
    s.stamp(["hi.", "hhi", "ggh", "kkk"], 26, 2, SOOTY)
    for x in (8, 22):
        s.put(s.rect(x, 3, x + 1, 3), SOOTY["i"])
        s.put(s.rect(x, 4, x + 1, 4), SOOTY["f"])
    # worn strip along the opening, only where hands and iron rub
    trim = R.dilate(door) & o
    s.put(trim & s.rect(0, 14, 31, 47), SOOTY["f"])
    s.put(trim & (s.rect(0, 20, 5, 31) | s.rect(27, 25, 31, 38)), SOOTY["g"])
    s.stamp(["..uu..", ".uuss.", "ussssu", "ssssss"], -1, 44, SOOTY)
    s.stamp([".uu..", "usssu", "sssss"], 27, 45, SOOTY)


SAND = {"k": hx("2c2e3a"), "p": hx("4e505e"), "q": hx("6a6c78"), "r": hx("85868f"), "t": hx("9a9aa2"), "b": hx("8e8276"),
        "f": hx("7a9a96"), "g": hx("a9c0b8"), "h": hx("c8d8d0")}


def frame_gale(s, door):
    """Banded sandstone scoured by the wind: a thin waist, an overhanging cap, sage frost on the flats."""
    o = ~door
    base = top_edge(s, [7, 5, 4, 3, 3, 2, 2, 2, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 2, 2, 2, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 6], 47)
    left = {13: 1, 14: 1, 15: 2, 16: 2, 17: 2, 18: 1, 24: 1, 25: 1, 26: 2, 27: 2, 28: 2, 29: 2, 30: 1, 35: 1, 36: 1, 37: 1}
    right = {12: 1, 13: 1, 14: 1, 20: 1, 21: 2, 22: 2, 23: 2, 24: 1, 30: 1, 31: 2, 32: 2, 33: 2, 34: 2, 35: 2, 36: 1, 41: 1}
    for y, n in sorted(left.items()):
        base &= ~s.rect(0, y, n - 1, y)
    for y, n in sorted(right.items()):
        base &= ~s.rect(32 - n, y, 31, y)
    s.put(base & o, SAND["q"])
    # strata: thick pale beds and thin dark ones, each a pixel lower towards the right
    for y, h, tone in ((4, 2, "r"), (8, 1, "k"), (12, 3, "r"), (18, 1, "k"), (19, 2, "b"), (25, 3, "r"), (30, 1, "k"),
                       (34, 3, "r"), (38, 1, "p"), (41, 3, "r")):
        for x0, x1, dy in ((0, 8, 0), (9, 20, 1), (21, 31, 2)):
            s.put(base & o & s.rect(x0, y + dy, x1, y + dy + h - 1), SAND[tone])
    s.put(base & o & R.dilate(door), SAND["k"])
    s.put(base & o & ~R.shift(base, 0, 1), SAND["g"])
    s.stamp(["..hhhh...", ".hhghhhgg", "gggfggf.f", ".f..f...."], 3, 1, SAND, clip=base & o)
    s.stamp(["hhhh...", "gghhhg.", "f.gfggf", "...f..."], 20, 1, SAND, clip=base & o)
    s.stamp(["..h..", ".gg..", "ghhg.", "hhghh", "ghggh"], 0, 43, SAND)
    s.stamp(["...h.", ".hhg.", "hhghh", "gghgg"], 27, 44, SAND)


FRAMES = {"ruins": (frame_ruins, (RUIN["q"], RUIN["r"])), "crystal": (frame_crystal, (ICE["r"], ICE["f"])),
          "foundry": (frame_foundry, (SOOTY["s"], SOOTY["u"])), "gale": (frame_gale, (SAND["q"], SAND["r"]))}


def gate(biome, lift=0, step=None):
    """lift: pixels the portcullis is raised; step: frame of `opening` (grit and dust)."""
    s = Spr(32, 48)
    door = s.poly(DOORWAY)
    lock = grate(s, door, lift)
    frame, tones = FRAMES[biome]
    f = Spr(32, 48)
    frame(f, door)
    s.over(calm(f))
    if step is not None:
        grit(s, door, lock, step, tones)
    return calm(s)


def gate_rows(biome):
    return lambda: {"closed": [gate(biome)], "opening": [gate(biome, n, i) for i, n in enumerate(LIFT)],
                    "open": [gate(biome, OPEN)]}


# --- the wall behind a door --------------------------------------------------------------------
# 96 x 96, the door stands on row 79 (the first row of the floor). What lies below is hidden by the
# ground and shows only where a door stands at the edge of a drop.
CX, FLOOR = 48, 79


def masonry(s, reach, tones, course=8, joints=((9, 25), (3, 19)), period=16, x0=8, clip=None):
    """Courses of blocks upwards from the ground, in step with the 16 px back wall tiles. reach:
    (left, right) of every course from the bottom; a block stands when its middle is inside."""
    for i, (lo, hi) in enumerate(reach):
        y1 = FLOOR - 1 - course * i + course * 2
        js = joints[i % 2]
        edges = sorted({x0 + period * k + js[0] for k in range(-2, 8)})
        row = [(a, b) for a, b in zip(edges, edges[1:]) if lo <= (a + b) / 2 - CX <= hi]
        for a, b in row:
            m = s.rect(max(a + 1, 1), y1 - course + 1, min(b, 94), y1)
            # the last block of a course has lost a corner, so the edge is no staircase
            bite = 2 + int(R.hash01(i, a, 3) * 4)
            for end, x, d in ((row[0][0], max(a + 1, 1), 1), (row[-1][0], min(b, 94), -1)):
                if a == end:
                    m &= ~s.poly([(x + (d < 0) - d, y1 - course), (x + (d < 0) + d * (bite + 1), y1 - course),
                                  (x + (d < 0) - d, y1 - course + bite + 2)])
            if clip is not None:
                m &= clip
            s.put(m, tones["b"])
            h = R.hash01(a, i, 7)
            if h < 0.3:
                s.put(m & s.rect(a + 1, y1 - 2, a + 7, y1), tones["d"])
            s.put(m & s.rect(a + 1, y1 - course + 1, a + 5 + int(h * 6), y1 - course + 1), tones["l"])
            s.put(m & (s.rect(0, y1, 95, y1) | s.rect(b, 0, b, 95)), tones["s"])


def ivy(s, x, y, n, tones):
    """Old ivy hanging down the stone: pairs of leaves left and right of a thin stem."""
    s.put(s.rect(x, y, x, y + n) & s.alpha, tones["a"])
    for i, yy in enumerate(range(y, y + n - 1, 3)):
        a = x - 2 if i % 2 else x + 1
        s.put(s.rect(a, yy, a + 1, yy + 1) & s.alpha, tones["g" if i < n / 6 else "a"])
    s.put((s.rect(x - 2, y - 1, x + 1, y + 2) | s.rect(x - 3, y, x + 3, y + 1) | s.rect(x + 1, y + 2, x + 3, y + 3)) & s.alpha,
          tones["g"])


def recess(s, dark, far):
    """The passage behind an open gate: a dark arch and, further in, a paler one, so it reads as a way
    through and not as a black door."""
    for x0, x1, top, tone in ((33, 62, 36, dark), (38, 57, 45, far)):
        s.put(s.rect(x0, top + 6, x1, FLOOR) | s.ell((x0 + x1 + 1) / 2, top + 9, (x1 - x0 + 1) / 2, 9), tone)


BACK = {"b": hx("241c36"), "s": hx("191328"), "l": hx("2d2442"), "d": hx("1f1830"), "o": hx("120d1e"), "v": hx("352b4c"),
        "a": hx("1c2b34"), "g": hx("24403a")}


def surround_ruins():
    s = Spr(96)
    masonry(s, [(-30, 34), (-40, 40), (-45, 46), (-42, 45), (-42, 38), (-36, 38), (-36, 30), (-26, 31), (-27, 22), (-18, 22),
                (-19, 8)], BACK)
    # a ring of dressed stones around the opening
    for x0, x1, y0, y1 in ((25, 33, 70, 79), (27, 33, 59, 69), (24, 33, 49, 58), (26, 34, 39, 48),
                           (62, 70, 68, 79), (62, 68, 57, 67), (61, 71, 46, 56), (61, 68, 38, 45)):
        stone(s, s.rect(x0, y0, x1, y1), BACK["s"], BACK["l"], BACK["v"])
    for pts in ([(26, 38), (33, 27), (41, 32), (35, 41)], [(34, 26), (43, 22), (45, 31), (42, 32)], [(44, 21), (53, 21), (51, 31), (46, 31)],
                [(54, 22), (62, 26), (54, 33), (52, 31)], [(63, 27), (70, 37), (61, 41), (55, 33)]):
        stone(s, s.poly(pts), BACK["s"], BACK["l"], BACK["v"])
    recess(s, BACK["o"], BACK["s"])
    # dead ivy over the broken top, one tone off the stone
    for x, y, n in ((22, 31, 14), (74, 47, 17), (17, 55, 8)):
        ivy(s, x, y, n, BACK)
    return calm(s)


CAVE = {"b": hx("121a3a"), "s": hx("0d1430"), "l": hx("18224a"), "v": hx("1d2a5a"), "o": hx("080c1e"), "f": hx("1c3f66")}


def surround_crystal():
    s = Spr(96)
    for pts, ridge in (                     # back to front, each a shard with one lit plane
            ([(20, 92), (14, 60), (23, 34), (33, 22), (44, 40), (44, 92)], [(33, 22), (44, 40), (44, 92), (30, 92), (27, 50)]),
            ([(52, 92), (50, 36), (58, 14), (68, 28), (76, 52), (74, 92)], [(58, 14), (68, 28), (76, 52), (74, 92), (66, 92), (62, 46)]),
            ([(33, 60), (36, 28), (45, 9), (56, 20), (64, 60)], [(45, 9), (56, 20), (64, 60), (52, 60), (49, 30)]),
            ([(2, 80), (7, 66), (15, 52), (25, 62), (30, 88), (12, 88)], [(15, 52), (25, 62), (30, 88), (20, 88), (17, 68)]),
            ([(28, 72), (68, 72), (70, 92), (24, 92)], [(48, 72), (68, 72), (70, 92), (52, 92)]),
            ([(66, 88), (68, 62), (78, 48), (86, 64), (94, 80), (84, 88)], [(78, 48), (86, 64), (94, 80), (84, 88), (81, 66)])):
        m = s.poly(pts)
        s.put(m, CAVE["b"])
        s.put(m & s.poly(ridge), CAVE["l"])
        s.put(m & ~R.shift(m, 1, 0), CAVE["s"])
    for a, b in (((45, 11), (49, 30)), ((58, 17), (62, 44)), ((33, 25), (28, 48)), ((15, 55), (17, 68)), ((78, 51), (81, 66))):
        s.put(s.line(a, b) & s.alpha, CAVE["v"])
    recess(s, CAVE["o"], CAVE["b"])
    s.put((s.line((43, 13), (45, 10)) | s.line((46, 11), (50, 15)) | s.line((57, 17), (61, 20)) | s.line((31, 25), (34, 25))
           | s.line((13, 56), (16, 54)) | s.line((77, 51), (80, 53))) & s.alpha, CAVE["f"])
    return calm(s)


FORGE = {"b": hx("1b1c2c"), "s": hx("131421"), "l": hx("212336"), "d": hx("171827"), "o": hx("0d0c17"), "v": hx("2a2c40"),
         "i": hx("232639"), "j": hx("31354c")}


def surround_foundry():
    """The back wall's slate brick, higher round the door, held by two iron braces and a lintel plate."""
    s = Spr(96)
    masonry(s, [(-30, 34), (-38, 40), (-42, 42), (-34, 42), (-38, 32), (-34, 34), (-38, 26), (-30, 32), (-30, 14), (-26, 18), (-22, 0)],
            FORGE)
    for a, b in (((25, 44), (9, 79)), ((70, 40), (88, 79))):
        d = 1 if b[0] > a[0] else -1
        m = s.poly([(a[0] - 2, a[1]), (a[0] + 3, a[1]), (b[0] + 3, b[1] + 1), (b[0] - 3, b[1] + 1)])
        s.put(R.dilate(m) & s.alpha & ~m, FORGE["s"])
        s.put(m, FORGE["i"])
        s.put(s.line((a[0] + (2 if d > 0 else -2), a[1]), (b[0] + (2 if d > 0 else -3), b[1])) & m, FORGE["j"])
        s.put(s.rect(b[0] - 5, 76, b[0] + 4, 79), FORGE["i"])
        s.put(s.rect(b[0] - 5, 76, b[0] + 4, 76), FORGE["j"])
    # a ring of dressed bricks round the opening
    for x0, x1, y0, y1 in ((27, 32, 70, 79), (25, 32, 61, 69), (28, 32, 53, 60), (26, 32, 45, 52), (27, 32, 37, 44),
                           (63, 69, 68, 79), (63, 67, 59, 67), (63, 70, 52, 58), (63, 68, 44, 51), (63, 70, 37, 43)):
        stone(s, s.rect(x0, y0, x1, y1), FORGE["s"], FORGE["l"], FORGE["v"])
    plate = s.poly([(24, 32), (27, 28), (69, 28), (73, 33), (73, 37), (24, 37)])
    s.put(R.dilate(plate) & ~plate & s.rect(0, 30, 95, 95), FORGE["s"])
    s.put(plate, FORGE["i"])
    s.put(plate & ~R.shift(plate, 0, 1), FORGE["j"])
    for x in (30, 41, 56, 66):
        s.put(s.rect(x, 32, x + 1, 33), FORGE["j"])
        s.put(s.rect(x, 34, x + 1, 34), FORGE["s"])
    recess(s, FORGE["o"], FORGE["s"])
    s.put(plate, FORGE["i"])
    s.put(plate & ~R.shift(plate, 0, 1), FORGE["j"])
    return calm(s)


BLUFF = {"b": hx("2b3643"), "s": hx("232c39"), "l": hx("33404d"), "v": hx("3d4d59"), "o": hx("141a26")}


def surround_gale():
    s = Spr(96)
    m = s.blob([(3, 80), (8, 72), (17, 67), (19, 55), (15, 47), (22, 39), (24, 27), (34, 21), (43, 12), (55, 15), (63, 13), (71, 24),
                (70, 34), (78, 43), (76, 54), (81, 65), (91, 73), (93, 80), (78, 92), (50, 88), (22, 93)])
    m &= s.rect(1, 1, 94, 94)
    s.put(m, BLUFF["b"])
    for y, h, tone in ((17, 3, "l"), (24, 2, "s"), (33, 4, "l"), (42, 2, "s"), (49, 4, "l"), (58, 2, "s"), (64, 5, "l"), (73, 2, "s")):
        pts = [(x, y + 2.2 * kit.sin(x / 13 + y)) for x in range(0, 97, 6)]
        s.put(m & s.poly(pts + [(x, yy + h) for x, yy in reversed(pts)]), BLUFF[tone])
    hole = s.ell(80, 60, 3.4, 2.4, -20) & m
    s.put(hole | s.ell(17, 73, 4, 1.8) & m, BLUFF["s"])
    flat = m & ~R.shift(m, 0, 1)
    s.put(flat & (s.rect(37, 0, 60, 30) | s.rect(4, 60, 14, 80) | s.rect(82, 60, 92, 80)), BLUFF["v"])
    recess(s, BLUFF["o"], BLUFF["b"])
    return calm(s)


def surround_trial():
    """What is left of the temple wall the Trial Gate was built into, with its carved band."""
    s = Spr(96)
    above = s.rect(0, 0, 95, FLOOR)
    masonry(s, [(-60, 60)] * 2 + [(-46, 46), (-46, 46), (-46, 40), (-42, 42), (-42, 34), (-44, 36), (-34, 30), (-34, 21), (-22, 10)],
            BACK, clip=above & s.rect(2, 0, 93, 95))
    # the band: a sill, a row of lantern and wave signs, a sill
    band = s.rect(6, 27, 87, 37) & s.alpha
    s.put(band, BACK["d"])
    s.put(band & s.rect(0, 27, 95, 28), BACK["v"])
    s.put(band & s.rect(0, 37, 95, 37), BACK["s"])
    s.put(band & s.rect(0, 36, 95, 36), BACK["l"])
    for k, x in enumerate((9, 18, 72, 81)):
        s.stamp(["..vv..", ".v..v.", "v.vv.v", "v.vv.v", ".v..v.", "..vv.."] if k % 2 else
                ["vvvvv.", "v...v.", "v.v.v.", "v.vvv.", "v.....", "vvvvvv"], x, 30, BACK, clip=band)
    # half a column on the left, its stump on the right
    for x, y0 in ((13, 38), (78, 64)):
        c = s.rect(x, y0, x + 7, FLOOR)
        s.put(c, BACK["l"])
        s.put(c & s.rect(x, 0, x + 1, 95), BACK["s"])
        s.put(c & s.rect(x + 4, 0, x + 4, 95), BACK["b"])
        s.put(s.rect(x - 1, FLOOR - 4, x + 8, FLOOR), BACK["l"])
        s.put(s.rect(x - 1, FLOOR - 4, x + 8, FLOOR - 4), BACK["v"])
    s.put(s.poly([(77, 61), (82, 66), (86, 63), (86, 65), (78, 67)]), BACK["b"])
    for x, y, n in ((27, 14, 12), (83, 47, 12)):
        ivy(s, x, y, n, BACK)
    return calm(s)


def surround_lodge():
    """A small house in the rock: rubble front, a crooked eave, a chimney, one lit window."""
    s = Spr(96)
    rock = s.blob([(4, 82), (6, 66), (12, 56), (15, 42), (26, 33), (38, 25), (54, 24), (68, 31), (76, 44), (79, 58), (82, 68), (84, 82)])
    rock &= s.rect(1, 1, 94, FLOOR)
    s.put(rock, BACK["b"])
    s.put(rock & s.blob([(4, 80), (6, 66), (12, 56), (15, 42), (24, 36), (20, 52), (16, 66), (14, 80)]), BACK["d"])
    front = s.poly([(16, 80), (17, 52), (72, 50), (74, 80)])
    s.put(front & s.rect(0, 0, 95, FLOOR), hx("281f3e"))
    for y, x, w in ((74, 18, 9), (74, 66, 7), (66, 17, 7), (68, 27, 6), (59, 64, 8), (66, 68, 6), (53, 20, 8), (54, 63, 7)):
        stone(s, s.rect(x, y, x + w, y + 4) & front, BACK["s"], BACK["l"], BACK["v"])
    # chimney
    s.put(s.rect(62, 14, 71, 34), BACK["b"])
    s.put(s.rect(62, 14, 63, 34) | s.rect(62, 21, 71, 21) | s.rect(62, 28, 71, 28), BACK["s"])
    s.put(s.rect(60, 11, 73, 14), BACK["s"])
    s.put(s.rect(60, 12, 73, 13), BACK["b"])
    # eave: a sagging beam and shingles
    eave = s.poly([(11, 52), (17, 41), (40, 34), (56, 34), (74, 42), (80, 52)])
    s.put(eave, hx("2f2036"))
    for y in (39, 44, 49):
        s.put(eave & s.rect(0, y, 95, y), hx("22172b"))
        s.put(eave & s.rect(0, y + 1, 95, y + 1), hx("3b2840"))
    s.put(s.rect(12, 52, 79, 53), hx("22172b"))
    s.stamp([".gggg..", "gggggga", "a.ag.a.", "...a..."], 57, 38, BACK, clip=eave)
    s.stamp([".ggg.", "gggga", "a.a.."], 13, 48, BACK, clip=eave)
    # the window: small, warm, behind a cross of wood
    s.put(s.rect(18, 57, 28, 67), WOOD[1])
    s.put(s.rect(20, 59, 26, 65), EMBER[3])
    s.put(s.rect(20, 59, 26, 60), GOLD[2])
    s.put(s.rect(23, 59, 23, 65) | s.rect(20, 62, 26, 62), WOOD[1])
    s.put(s.rect(17, 68, 29, 69), WOOD[2])
    return calm(s)


PROPS = {"gate": gate_rows("ruins"), **{f"gate_{b}": gate_rows(b) for b in ("crystal", "foundry", "gale")},
         "door_surround": lambda: {"ruins": [surround_ruins()], "crystal": [surround_crystal()], "foundry": [surround_foundry()],
                                   "gale": [surround_gale()], "trial": [surround_trial()], "lodge": [surround_lodge()]}}
