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

from . import dusk_tiles as dusk
from . import eaves_tiles as eaves
from . import tide_tiles as tide
from .crystal_palette import BACK as CAVE_WALL
from .crystal_palette import FROST, ROCK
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


def edge_of(m, dx, dy):
    """The pixels of a mask whose neighbour in direction (dx, dy) lies outside it."""
    return m & ~R.shift(m, -dx, -dy)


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


ICE = {"k": ROCK[0], "p": ROCK[1], "q": ROCK[2], "r": ROCK[3], "t": ROCK[4], "u": hx("425589"),
       "e": FROST[0], "f": FROST[1], "c": FROST[2], "g": FROST[3], "h": FROST[4]}


def frame_crystal(s, door):
    """The rock of the terrain's sides in tall split facets, two shards leaning together for a lintel, the
    frost crust of the ground wherever it lies flat."""
    o = ~door
    base = top_edge(s, [14, 12, 10, 9, 8, 7, 6, 5, 4, 4, 3, 3, 2, 2, 1, 1, 2, 3, 3, 2, 2, 3, 4, 4, 5, 6, 7, 7, 8, 10, 13, 16], 47)
    base &= ~(s.poly([(-1, 25), (1.2, 32), (-1, 38)]) | s.poly([(33, 20), (30.4, 26), (33, 33)]))
    s.put(base & o, ICE["r"])
    for pts, tone in (
            ([(0, 13), (3, 9), (5, 13), (5, 19), (1, 31), (0, 30)], "t"), ([(5, 19), (5, 34), (2, 33)], "q"),
            ([(0, 37), (2, 33), (5, 45), (5, 48), (0, 48)], "t"), ([(2, 33), (5, 34), (5, 45)], "r"),
            ([(29, 8), (32, 15), (32, 23), (30, 27), (28, 15)], "u"), ([(27, 13), (28, 15), (30, 27), (27, 33)], "q"),
            ([(30, 29), (32, 33), (32, 48), (29, 48)], "u"), ([(27, 33), (30, 29), (29, 48), (27, 48)], "r"),
            ([(2, 11), (13, 1), (17, 3), (10, 9), (5, 13)], "t"), ([(5, 13), (10, 8), (17, 3), (17, 8), (9, 9)], "q"),
            ([(17, 4), (20, 1.5), (30, 9), (27, 12)], "t"), ([(17, 4), (27, 12), (25, 9), (17, 8)], "q")):
        s.put(s.poly(pts) & base & o, ICE[tone])
    s.put(s.line((17, 3), (17, 8)) & base & o, ICE["k"])
    s.put(base & o & R.dilate(door), ICE["k"])
    for x, y, art in ((7, 1, ["......hgg", "....hggcc", "..hggccfc", ".ggccf.f.", "ccf......"]),
                      (18, 1, [".hgg.....", "hggcgg...", "cccfccgg.", ".f..f.ccg", "......f.c"]),
                      (0, 12, ["hgg", "gcc", "cfc", "f.f"]), (29, 10, ["g..", "cg.", "fcg", ".fc"])):
        s.stamp(art, x, y, ICE, clip=base & o)
    s.stamp(["g...", "gc..", "cgc.", "fcgc", "fcgc"], 0, 43, ICE)
    s.stamp(["...g.", "g.gc.", "cgcgc", "fcfcf"], 27, 44, ICE)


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


SAND = {"k": hx("17121f"), "p": hx("41343f"), "q": hx("5c4a50"), "r": hx("7a665e"), "t": hx("8c7868"), "b": hx("97826b"),
        "f": hx("68897b"), "g": hx("89a489"), "h": hx("a4b99b")}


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


REEF = {"k": tide.CORAL[0], "p": tide.CORAL[1], "q": tide.FILL, "r": tide.CORAL[2], "t": tide.CORAL[3],
        "e": tide.SALT[1], "f": tide.SALT[2], "g": tide.SALT[3], "h": tide.SALT[4],
        "a": tide.KELP[1], "b": tide.KELP[2], "c": tide.KELP[3], "d": tide.KELP[4]}


def frame_tide(s, door):
    """Coral rock: rounded heads down both sides, a crust of salt hanging over the lintel, kelp and
    barnacles at the foot. The stone along the opening is the flat fill of the terrain."""
    o = ~door
    base = top_edge(s, [10, 7, 6, 5, 4, 4, 3, 3, 2, 2, 2, 1, 1, 1, 2, 2, 2, 1, 1, 1, 2, 2, 3, 3, 3, 4, 4, 5, 5, 6, 8, 11], 47)
    base &= ~(s.rect(0, 18, 0, 20) | s.rect(0, 30, 0, 31) | s.rect(0, 39, 0, 40) | s.rect(31, 16, 31, 17) | s.rect(31, 26, 31, 28)
              | s.rect(31, 37, 31, 38))
    s.put(base & o, REEF["q"])
    s.put(base & o & R.dilate(door), REEF["p"])
    for x, y, rx, ry in ((1.6, 14.5, 2.6, 3.6), (2.2, 25, 2.8, 4.6), (1.4, 35, 2.4, 3.6), (2, 43.5, 2.8, 3.4),
                         (30, 13.5, 2.4, 2.8), (30.4, 21.6, 2.8, 4.2), (30, 32.4, 2.6, 4.2), (30.6, 42, 2.8, 3.8)):
        m = s.ell(x, y, rx, ry) & base & o
        s.put(R.dilate(m) & ~m & base & o, REEF["k"])
        s.put(m, REEF["r"])
        s.put(m & ~s.ell(x + 0.8, y - 1, rx, ry), REEF["p"])
        s.put(m & s.ell(x + 0.6, y - ry * 0.5, rx * 0.6, ry * 0.4), REEF["t"])
    # the crust: thick on the flats, tongues that run down the stone
    crust = R.empty(32, 48)
    for x, d in enumerate((3, 6, 5, 4, 3, 3, 4, 4, 3, 2, 2, 3, 4, 4, 3, 2, 2, 3, 3, 2, 2, 3, 4, 3, 2, 2, 3, 5, 6, 5, 4, 3)):
        top = min(y for y in range(48) if base[y, x])
        crust[top:top + d, x] = True
    crust &= o & base
    s.put(R.shift(crust, 0, 1) & ~crust & o & base, REEF["k"])
    s.put(crust, REEF["g"])
    s.put(edge_of(crust, 0, 1), REEF["f"])
    s.put(edge_of(crust, 0, -1), REEF["h"])
    s.stamp(["cd...", "bcd..", ".bc.d", "abcdd", "aabcc"], 0, 43, REEF)
    s.stamp(["..gg.", ".gkkg", "ggkkg", "fgffg"], 27, 44, REEF)


MASON = {"k": dusk.BED, "K": dusk.OUT, "p": dusk.DEEP, "q": dusk.FILL, "r": dusk.COPE_LO, "t": dusk.COPE, "u": hx("414c78"),
         "e": dusk.EDGE[1], "f": dusk.EDGE[2], "g": dusk.EDGE[3], "h": dusk.EDGE[4], "m": dusk.PEWTER[1], "n": dusk.PEWTER[3],
         "x": dusk.BLOOD[2], "y": dusk.BLOOD[3], "z": dusk.BLOOD[4]}


def frame_dusk(s, door):
    """Dressed stone, square to the pixel: long and short quoins, a flat lintel with a keystone that hangs
    a hand too low, the silver edge along the top. A wax seal on the keystone."""
    o = ~door
    s.put(s.rect(0, 1, 31, 47) & o, MASON["q"])
    for i, y in enumerate(range(15, 47, 8)):
        for x0, x1 in ((0, 4 if i % 2 else 2), (27 if i % 2 else 29, 31)):
            m = s.rect(x0, y, x1, min(y + 7, 47)) & o
            s.put(m, MASON["r" if x0 == 0 else "t"])
            s.put(m & s.rect(0, y, 31, y), MASON["t" if x0 == 0 else "u"])
            s.put(m & s.rect(0, y + 7, 31, y + 7), MASON["K"])
    s.put(o & s.rect(0, 15, 0, 47), MASON["e"])
    s.put(o & s.rect(31, 15, 31, 47), MASON["f"])
    # the lintel: blocks cut to the arch, one course
    s.put(s.rect(0, 4, 31, 14) & o, MASON["t"])
    s.put(s.rect(0, 10, 31, 14) & o, MASON["r"])
    s.put(s.rect(0, 14, 31, 14) & o, MASON["K"])
    s.put((s.line((6, 4), (8, 9)) | s.line((25, 4), (23, 9))) & o, MASON["k"])
    key = s.poly([(11, 3), (21, 3), (19.4, 11), (12.6, 11)])
    s.put(R.dilate(key), MASON["K"])
    s.put(key, MASON["t"])
    s.put(key & s.rect(17, 0, 31, 47), MASON["u"])
    s.stamp([".yy.", "yyzz", "yyzz", "xyyy", ".xx."], 14, 4, MASON)
    # the edge, thin and even, one pixel proud of the wall
    for y, tone in ((1, "h"), (2, "g"), (3, "e")):
        s.put(s.rect(0, y, 31, y), MASON[tone])
    s.put(s.px((0, 1), (31, 1)), (0, 0, 0, 0))
    s.put(o & R.dilate(door), MASON["K"])


TIMBER = {"k": eaves.SEAM, "K": eaves.OUT, "q": eaves.BEAM, "r": eaves.FACE_LO, "t": eaves.FACE, "u": eaves.WALNUT[4], "v": eaves.WALNUT[5],
          "c": eaves.DUST[2], "d": eaves.DUST[3], "e": eaves.DUST[4], "m": eaves.TIN[2], "n": eaves.TIN[4]}


def frame_eaves(s, door):
    """Two posts and a header, pegged; the corners of the opening are cut from the braces. Dust on the header."""
    o = ~door
    s.put(s.rect(0, 13, 31, 47) & o, TIMBER["q"])
    for x0, x1, body, lit in ((0, 4, "r", "t"), (27, 31, "t", "u")):
        post = s.rect(x0, 13, x1, 47) & o
        s.put(post, TIMBER[body])
        s.put(post & s.rect(x1, 0, x1, 47), TIMBER[lit])
        s.put(post & s.rect(x0, 0, x0, 47), TIMBER["k"])
        for a, b, x in ((16, 24, x0 + 2), (29, 41, x0 + 1), (36, 45, x0 + 3)):
            s.put(post & s.rect(x, a, x, b), TIMBER["k" if x0 else "q"])
    for x in (1, 28):                                   # iron shoes at the foot
        s.put(s.rect(x - 1, 43, x + 3, 47) & o, TIMBER["m"])
        s.put(s.rect(x - 1, 43, x + 3, 43) & o, TIMBER["n"])
    head = s.rect(0, 4, 31, 12) & o
    s.put(s.rect(4, 12, 27, 14) & o, TIMBER["r"])        # the braces
    s.put(head, TIMBER["t"])
    s.put(head & s.rect(0, 10, 31, 12), TIMBER["r"])
    s.put(head & s.rect(0, 12, 6, 12) | head & s.rect(25, 12, 31, 12), TIMBER["K"])
    s.put(head & (s.rect(3, 7, 9, 7) | s.rect(10, 8, 14, 8) | s.rect(18, 6, 27, 6)), TIMBER["r"])
    s.put(head & s.rect(31, 4, 31, 11), TIMBER["u"])
    for x in (2, 28):
        s.stamp([".u.", "uvk", ".kk"], x - 1, 7, TIMBER)
    for x, h in enumerate((1, 2, 2, 2, 3, 3, 2, 2, 1, 1, 1, 2, 2, 3, 3, 3, 3, 2, 2, 1, 1, 1, 1, 2, 2, 2, 3, 3, 2, 2, 2, 1)):
        s.put(s.rect(x, 4 - h, x, 4), TIMBER["d"])
        s.put(s.rect(x, 4 - h, x, 4 - h), TIMBER["e"])
        s.put(s.rect(x, 5, x, 5), TIMBER["c"])
    s.put(o & R.dilate(door), TIMBER["K"])


FRAMES = {"ruins": (frame_ruins, (RUIN["q"], RUIN["r"])), "crystal": (frame_crystal, (ICE["r"], ICE["f"])),
          "foundry": (frame_foundry, (SOOTY["s"], SOOTY["u"])), "gale": (frame_gale, (SAND["q"], SAND["r"])),
          "tide": (frame_tide, (REEF["e"], REEF["f"])), "dusk": (frame_dusk, (MASON["e"], MASON["f"])),
          "eaves": (frame_eaves, (TIMBER["c"], TIMBER["d"]))}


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


def masonry(s, reach, tones, course=8, joints=((9, 25), (3, 19)), period=16, x0=8, clip=None, worn=True):
    """Courses of blocks upwards from the ground, in step with the 16 px back wall tiles. reach:
    (left, right) of every course from the bottom; a block stands when its middle is inside. worn: end blocks lose a corner."""
    for i, (lo, hi) in enumerate(reach):
        y1 = FLOOR - 1 - course * i + course * 2
        js = joints[i % 2]
        edges = sorted({x0 + period * k + js[0] for k in range(-2, 8)})
        row = [(a, b) for a, b in zip(edges, edges[1:]) if lo <= (a + b) / 2 - CX <= hi]
        for a, b in row:
            m = s.rect(max(a + 1, 1), y1 - course + 1, min(b, 94), y1)
            # the last block of a course has lost a corner, so the edge is no staircase
            bite = 2 + int(R.hash01(i, a, 3) * 4) if worn else -9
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


CAVE = {"b": hx("141b41"), "s": CAVE_WALL[1], "l": CAVE_WALL[2], "v": CAVE_WALL[3], "o": hx("090c20"), "f": hx("1c3a5c")}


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


BLUFF = {"b": hx("1f2a37"), "s": hx("161e2a"), "l": hx("263443"), "v": hx("30414e"), "o": hx("0e141d")}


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


QUAY = {"b": hx("132a29"), "s": tide.DETAIL["seam"], "v": hx("20403c"), "o": hx("060f11"),
        "t": hx("1c2526"), "T": hx("252f2e"), "x": hx("121a1c"), "c": hx("2a1c24"), "C": hx("35222a"), "d": hx("1d141b")}


def surround_tide():
    """The old quay: a row of tarred piles leaning to the right, two wales across them, a raking shore,
    and dead coral that has grown over the feet."""
    s = Spr(96)
    for x, w, top, cut in ((9, 8, 52, 2), (18, 9, 37, -2), (28, 8, 28, 3), (37, 9, 14, -2), (47, 8, 20, 2), (56, 9, 11, 3),
                           (66, 8, 33, -3)):
        lean = (86 - top) * 0.13
        m = s.poly([(x, 87), (x + lean, top + max(cut, 0)), (x + lean + w, top + max(-cut, 0)), (x + w, 87)])
        s.put(m, QUAY["t"])
        s.put(m & ~R.shift(R.shift(m, -1, 0), -1, 0), QUAY["T"])
        s.put(m & ~R.shift(m, 1, 0), QUAY["x"])
        s.put(edge_of(m, 0, -1), QUAY["T"])
    # the shore that holds the lean, and the wales, bolted through
    for pts in ([(77, 40), (81, 39), (93, 80), (88, 80)], [(18, 43), (82, 36), (82, 41), (18, 48)], [(8, 65), (87, 57), (87, 62), (8, 70)]):
        m = s.poly(pts)
        s.put(R.dilate(m) & ~m & s.alpha, QUAY["x"])
        s.put(m, QUAY["b"])
        s.put(edge_of(m, 0, -1), QUAY["v"])
    for x, y in ((22, 44), (77, 38), (13, 66), (83, 59)):
        s.put(s.rect(x, y, x + 1, y + 1), QUAY["v"])
    for pts in ([(7, 72), (6, 60), (2, 53)], [(6, 63), (11, 57), (10, 51)], [(86, 76), (90, 67), (88, 60)], [(89, 70), (93, 65)]):
        s.put(s.limb(pts, 1.6, 1.0), QUAY["c"])
    # brain coral over the feet: a few round heads each side, one fold in the big ones
    for cx, cy, rx, ry, fold in ((21, 79, 6, 7, 0), (9, 76, 9, 9.4, 1), (16, 84, 7, 5, 0), (5, 85, 5, 5, 0),
                                 (74, 80, 6, 6, 0), (86, 79, 8.6, 8, 1), (79, 85, 6, 4.4, 0), (91, 86, 4.4, 4, 0)):
        m = s.ell(cx, cy, rx, ry) & s.rect(1, 1, 94, 88)
        s.put(R.dilate(m) & ~m & s.alpha, QUAY["d"])
        s.put(m, QUAY["c"])
        s.put(m & s.ell(cx + 1, cy - ry * 0.5, rx * 0.62, ry * 0.36), QUAY["C"])
        if fold:
            s.put(s.limb([(cx - 5, cy + 1), (cx - 1, cy + 3), (cx + 4, cy)], 0.7) & m, QUAY["d"])
    recess(s, QUAY["o"], QUAY["s"])
    return calm(s)


HUNG = {"b": dusk.DETAIL["back"], "s": dusk.DETAIL["seam"], "l": dusk.DETAIL["accent"], "v": hx("35224a"), "d": hx("1c1129"),
        "o": hx("0e0817"), "c": hx("3d2a50")}


def surround_dusk():
    """A plain house front in the courses of the back wall, turned over: two walled windows with their
    arches at the bottom, and a pair of lines that go straight up out of it."""
    s = Spr(96)
    for x in (22, 73):
        s.put(s.rect(x, 1, x, 40), HUNG["c"])
        s.put(s.rect(x - 1, 1, x - 1, 40), HUNG["s"])
    masonry(s, [(-40, 40), (-40, 40), (-42, 42), (-42, 42), (-42, 42), (-34, 42), (-34, 34), (-34, 34), (-34, 34), (-26, 34)],
            HUNG, joints=((12,), (4,)), worn=False)
    for x in (22, 73):                      # what the lines are made fast to
        s.put(s.rect(x - 3, 30, x + 2, 33), HUNG["v"])
        s.put(s.rect(x - 3, 33, x + 2, 33), HUNG["s"])
    for x in (13, 73):
        frame = s.rect(x - 1, 46, x + 10, 58) | s.ell(x + 5, 58.5, 6, 6.6)
        s.put(frame, HUNG["v"])
        s.put(edge_of(frame, 0, 1), HUNG["s"])
        s.put(s.rect(x + 1, 48, x + 8, 58) | s.ell(x + 5, 58.5, 4, 4.6), HUNG["o"])
        for y in (51, 55, 59):
            s.put(s.rect(x + 2, y, x + 7, y + 2), HUNG["d"])
    ring = s.rect(26, 38, 69, FLOOR) | s.rect(30, 30, 65, 38)
    s.put(ring, HUNG["l"])
    for y in range(38, FLOOR, 8):
        s.put(s.rect(26, y + 7, 69, y + 7), HUNG["s"])
        s.put(s.rect(26, y, 69, y), HUNG["v"])
    s.put(s.rect(30, 30, 65, 30), HUNG["v"])
    for x in (41, 54):
        s.put(s.rect(x, 30, x, 37), HUNG["s"])
    recess(s, HUNG["o"], HUNG["s"])
    return calm(s)


LOFT = {"b": eaves.DETAIL["back"], "s": eaves.DETAIL["seam"], "l": eaves.DETAIL["accent"], "v": hx("5f5568"), "o": hx("231a2c"), "f": hx("362c40"),
        "d": hx("6c6272")}


def surround_eaves():
    """The gable end of a dormer: upright boards of uneven height under two raking barge-boards, a little
    shuttered window over the door."""
    s = Spr(96)
    slope = lambda x: 5 + abs(x - 48) * 0.92
    for i, x in enumerate(range(8, 88, 8)):
        top = max(slope(x + (0 if x > 47 else 8)) + 2, 1) + (R.hash01(i, 5) * 5 if 16 < x < 72 else 0)
        m = s.rect(x, 0, x + 7, FLOOR) & s.rect(0, int(top), 95, 95)
        s.put(m, LOFT["b"])
        s.put(m & s.rect(x, 0, x, 95), LOFT["s"])
        s.put(m & s.rect(x + 1, 0, x + 1, 95), LOFT["l"])
        y = 34 + int(R.hash01(i, 9) * 34)
        s.put(m & s.rect(x + 4, y, x + 4, y + 9), LOFT["s"])
    for a, b, tone, hi in (((4, 48), (48, 6), "l", "v"), ((92, 48), (48, 6), "v", "d")):
        m = s.poly([a, (a[0], a[1] - 7), (48, b[1] - 5), (48, b[1] + 3)])
        s.put(R.dilate(m) & ~m & s.alpha, LOFT["s"])
        s.put(m, LOFT[tone])
        s.put(edge_of(m, 0, -1), LOFT[hi])
    s.put(s.rect(41, 18, 54, 29), LOFT["s"])            # the window, its shutter down
    for y in range(19, 29, 2):
        s.put(s.rect(42, y, 53, y), LOFT["v"])
    for x0, x1 in ((25, 32), (63, 70)):                  # posts and lintel round the opening
        s.put(s.rect(x0, 38, x1, FLOOR), LOFT["l"])
        s.put(s.rect(x0, 38, x0, FLOOR), LOFT["s"])
        s.put(s.rect(x1, 38, x1, FLOOR), LOFT["v"])
    s.put(s.rect(21, 31, 74, 38), LOFT["l"])
    s.put(s.rect(21, 31, 74, 31), LOFT["d"])
    s.put(s.rect(21, 38, 74, 38), LOFT["s"])
    recess(s, LOFT["o"], LOFT["f"])
    s.put(s.rect(25, 31, 70, 37), LOFT["l"])
    s.put(s.rect(21, 31, 74, 31), LOFT["d"])
    s.put(s.rect(33, 38, 62, 38), LOFT["s"])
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


PROPS = {"gate": gate_rows("ruins"), **{f"gate_{b}": gate_rows(b) for b in ("crystal", "foundry", "gale", "tide", "dusk", "eaves")},
         "door_surround": lambda: {"ruins": [surround_ruins()], "crystal": [surround_crystal()], "foundry": [surround_foundry()],
                                   "gale": [surround_gale()], "trial": [surround_trial()], "lodge": [surround_lodge()],
                                   "tide": [surround_tide()], "dusk": [surround_dusk()], "eaves": [surround_eaves()]}}
