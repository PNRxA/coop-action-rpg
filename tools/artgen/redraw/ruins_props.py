"""Six props of the first biome, drop-in for the sheets of the same name in props/.

chest, checkpoint_shrine, breakables, signpost, lever, waypoint: same cells, rows, frame counts and
anchors as props.json. Built from flat planes and pixel stamps; moving parts have anticipation,
overshoot and a settled end pose.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as kit
from artkit import BONE, EMBER, GOLD, INK, MOSS, STEEL, STONE, TEAL, WOOD, Spr, hx

R = kit.R
WOOD_HI = hx("d9ae68")
CLAY = [hx("3f1c2c"), hx("6e3034"), hx("9c4c3b"), hx("c67249"), hx("e2a56c"), hx("f3d3a0")]
MK = {"a": MOSS[1], "b": MOSS[2], "c": hx("5a8f3b"), "d": hx("8fbb45"), "K": INK}


def ring(s, m, col=INK):
    s.put(R.dilate(m) & ~m, col)


def plane(s, m, col, outline=True):
    if outline:
        ring(s, m)
    s.put(m, col)


def calm(s):
    """Lone pixels (no neighbour of the same colour) take the tone most of their neighbours have."""
    a = s.rgba
    for _ in range(2):
        src = a.copy()
        for y, x in zip(*np.nonzero(src[..., 3])):
            near = [tuple(int(v) for v in src[j, i]) for j in range(max(y - 1, 0), min(y + 2, s.h))
                    for i in range(max(x - 1, 0), min(x + 2, s.w)) if (j, i) != (y, x) and src[j, i, 3]]
            if tuple(int(v) for v in src[y, x]) in near:
                continue
            near = [c for c in near if c != tuple(INK)]
            if near:
                a[y, x] = max(sorted(set(near)), key=near.count)
    return s


# --- chest -----------------------------------------------------------------------------------
CK = {"K": INK, "1": WOOD[0], "2": WOOD[1], "3": WOOD[2], "4": WOOD[3], "5": WOOD[4], "f": GOLD[1], "g": GOLD[2],
      "h": GOLD[3], "i": GOLD[4], "y": EMBER[4], "w": EMBER[5], "o": EMBER[3], "n": hx("1c1020")}
BOX = [                                     # 22 x 11: gold rim, two calm planks, corner irons
    "KKKKKKKKKKKKKKKKKKKKKK",
    "KhhhhhhhhhhhhhhhhhhhhK",
    "KffffffffffffffffffffK",
    "Kgg4444444444444444hhK",
    "Kgg4444444444444444hhK",
    "Kgg3333333333333333hhK",
    "Kgg1111111111111111hhK",
    "Kgg3333333333333333hhK",
    "Kgg3333333333333333hhK",
    "Kff2222222222222222ggK",
    "KKKKKKKKKKKKKKKKKKKKKK",
]
LID = [                                     # 22 x 9: barrel lid, seen from the front
    "....KKKKKKKKKKKKKK....",
    "..KKhWWWWWWWWWWWWiKK..",
    ".Kgg55555555555555iiK.",
    ".Kgg55555555555555hhK.",
    "Kgg4444444444444444hhK",
    "Kgg4444444444444444hhK",
    "Kff2222222222222222ggK",
    "KhhhhhhhhhhhhhhhhhhhhK",
    "KffffffffffffffffffffK",
]
LOCK = [".KKKK.", "KhiihK", "KhnnhK", "KgnnhK", "KggggK", ".KKKK."]
INSIDE = [                                  # the lid thrown back: lining and a thick gold rim
    "...KKKKKKKKKKKKKKKK...",
    ".KKhhhhhhhhhhhhhhiiKK.",
    "KggKKKKKKKKKKKKKKKKhhK",
    "Kgg2222222222222222hhK",
    "Kgg2222222222222222hhK",
    "Kff1111111111111111ggK",
    "Kff1111111111111111ggK",
    "KffnnnnnnnnnnnnnnnnggK",
]


def chest(step):
    """step: closed, 0..3 (opening), open."""
    s = Spr(32)
    key = {**CK, "W": WOOD_HI}
    bx, by = 5, 22
    if step == "closed":
        s.stamp(BOX, bx, by - 1, key)
        s.stamp(LID, bx, by - 9, key)
        s.stamp(LOCK, 13, by - 3, key)
        s.stamp([".cd", "bcc"], 4, 30, MK)
        return calm(s)
    s.stamp(BOX, bx, by - 1, key)
    if step == 0:                           # held breath: the lid sinks, light creeps out of the seam
        s.stamp(LID[:3] + LID[4:], bx, by - 8, key)
        s.stamp(["yywwwwwwwwwwwwwwyy"], bx + 2, by, key)
        s.stamp(LOCK, 13, by - 1, key)
    elif step == 1:                         # pop: the lid is thrown clear of the box
        s.put(s.rect(8, 14, 23, 21), GOLD[3])
        s.put(s.poly([(10, 22), (22, 22), (23, 14), (9, 14)]), GOLD[4])
        s.put(s.poly([(13, 22), (19, 22), (19.6, 14), (12.4, 14)]), GOLD[5])
        s.stamp(LID, bx, 5, key)
        s.stamp(LOCK, 13, 12, key)
        s.stamp(["iwwwwwwwwwwwwwwwwi"], bx + 2, by, {"i": GOLD[4], "w": GOLD[5]})
    else:                                   # swung back: overshoot (taller), then settled
        top = {2: 6, 3: 9, "open": 8}[step]
        n_mid = by - top - 7
        lid = [INSIDE[0], INSIDE[1], INSIDE[2], INSIDE[3], *([INSIDE[4]] * (n_mid - 2)), *INSIDE[5:7], *INSIDE[6:]]
        s.stamp(lid[:by - top], bx, top, key)
        if step == "open":
            s.put(s.rect(7, 21, 24, 22), CK["n"])
            s.put(s.rect(6, 23, 25, 23), GOLD[3])
        else:                               # shafts of light fanning out of the box
            full = step == 2
            reach = 12 if full else 15
            for x0, x1, t0, t1 in ((8, 11, 7.5, 10), (13, 18, 13, 18.5), (20, 23.5, 21.5, 24)):
                s.put(s.poly([(x0, 22), (x1, 22), (t1, reach), (t0, reach)]) & s.rect(7, 0, 24, 22), GOLD[3])
            for x0, x1, t0, t1 in ((14.2, 17, 14.4, 17.4),):
                s.put(s.poly([(x0, 22), (x1, 22), (t1, reach + 2), (t0, reach + 2)]), GOLD[4])
            s.put(s.blob([(7, 22.8), (10, 19.6), (16, 18.4), (22, 19.6), (25, 22.8), (16, 23.6)]) & s.rect(7, 0, 24, 22),
                  GOLD[4])
            s.stamp([".iiwwwwwwwwwwwwii.", "iwwwwwwwwwwwwwwwwi"], bx + 2, by - 1, {"i": GOLD[4], "w": GOLD[5]})
            for x, y in (((8, 4), (16, 2), (24, 4)) if full else ((8, 5), (24, 6))):
                s.stamp([".i.", "iwi", ".i."], x - 1, y - 1, {"i": GOLD[4], "w": GOLD[5]})
    s.stamp([".cd", "bcc"], 4, 30, MK)
    return calm(s)


# --- stone supports and flames ---------------------------------------------------------------
SK = {"K": INK, "1": STONE[1], "2": STONE[2], "3": STONE[3], "4": STONE[4], **{k: MK[k] for k in "abcd"}}
BRASS = {"f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4]}
TARNISH = {"f": hx("2e1c30"), "g": hx("553640"), "h": hx("7d5440"), "i": hx("a07048")}     # the light is out
PLINTH = [                                  # 26 x 7: two worn steps, moss on the lit corner
    "....KKKKKKKKKKKKKKKKKK....",
    "...K333444444444444444K...",
    "...K111111111111111111K...",
    ".KKKKKKKKKKKKKKKKKKKKKKKK.",
    "K3334444444444444444dddddK",
    "K1112222222222222222cccccK",
    "KKKKKKKKKKKKKKKKKKKKKKbbKK",
]
RUNE_CUP = ["##..##", "##..##", ".####.", "..##..", "..##.."]
RUNE_EYE = ["..##..", ".####.", "##..##", ".####.", "..##.."]


def flame(s, cx, base, h, f, tones, wide=1.0):
    """Fire of six frames: the root swells, the tip whips one step later, sparks break off.
    tones: four colours, rim to heart."""
    sway = [0.0, 1.0, 1.5, 0.3, -1.2, -1.0][f]
    lag = [-1.0, 0.0, 1.0, 1.5, 0.3, -1.2][f]
    hh = h + [0, 1.2, 1.6, 0.6, -1.0, -0.6][f]
    w = (5.2 + [0.4, 0, -0.3, -0.2, 0.2, 0.5][f]) * wide

    def shape(k, kh):
        ww, t = w * k, hh * kh
        return s.blob([(cx - ww * 0.6, base), (cx - ww, base - t * 0.25), (cx - ww * 0.55 + sway * 0.4, base - t * 0.55),
                       (cx + lag * 1.4, base - t), (cx + ww * 0.45 + sway * 0.8, base - t * 0.52),
                       (cx + ww, base - t * 0.22), (cx + ww * 0.6, base)])
    for col, k, kh in zip(tones, (1.0, 0.82, 0.62, 0.4), (1.0, 0.85, 0.66, 0.42)):
        s.put(shape(k, kh), col)
    for k in range(3):                      # a steady stream, two pixels a frame
        t = (f + k * 2) % 6
        x = cx + (-6, 7, -3)[k] + (sway * 0.6 if t > 2 else 0)
        y = base - hh * 0.45 - t * 2
        if y > 1.5:
            s.put(s.px((x, y), (x, y + 1)) & ~s.alpha, tones[2])


def halo(s, cx, cy, rx, ry, f, outer, inner):
    """Two flat translucent bands behind everything drawn so far; they breathe by a pixel."""
    k = (0, 0, 1, 1, 0, 0)[f]
    empty = ~s.alpha
    s.put(s.ell(cx, cy, rx - 1 + k, ry - 1 + k) & empty, outer)
    s.put(s.ell(cx, cy + 0.5, rx - 5 + k, ry - 4 + k) & empty, inner)


def grounded(s):
    """Drops the drawing one pixel: the outline under the foot sits on the floor's first row."""
    s.rgba = np.roll(s.rgba, 1, axis=0)
    return s


def rune(s, art, x, y, lit):
    m = s.px(*[(x + i, y + j) for j, r in enumerate(art) for i, c in enumerate(r) if c == "#"])
    if lit:
        s.put(R.dilate(m) & ~m, TEAL[1])
    s.put(m, TEAL[4] if lit else STONE[0])


def block(s, x0, y0, x1, y1):
    """One shaft stone: a flat face, a lit top edge and right side, a dark back and foot."""
    ring(s, s.rect(x0, y0, x1, y1))
    s.put(s.rect(x0, y0, x1, y1), STONE[2])
    s.put(s.rect(x1, y0, x1, y1) | s.rect(x0 + 1, y0, x1, y0), STONE[3])
    s.put(s.rect(x0, y0, x0, y1) | s.rect(x0, y1, x1 - 1, y1), STONE[1])


def shrine(f=None):
    """A waystone carrying a wide votive bowl. f: flame frame, None = cold."""
    lit = f is not None
    s = Spr(32, 48)
    block(s, 10, 32, 21, 39)
    block(s, 11, 23, 20, 30)
    s.stamp(PLINTH, 3, 40, SK)
    rune(s, RUNE_CUP, 13, 25, lit)
    rune(s, RUNE_EYE, 13, 33, lit)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhhiiiiiiiiK",
        "KggggggggggggggggghhhhhK",
        ".KKffffggggggggggggggKK.",
        "...KffffffffffffffffK...",
        "....KKKKKKKKKKKKKKKK...."], 4, 17, {"K": INK, **(BRASS if lit else TARNISH)})
    s.stamp(["ddc.", "bccc", "bbcb", ".bb.", ".bb."], 5, 19, MK)
    if lit:
        s.put(s.rect(7, 17, 24, 17), TEAL[4])
        s.put(s.rect(8, 18, 23, 18), GOLD[5])
        flame(s, 16, 18, 14.6, f, TEAL[2:6], 1.45)
        halo(s, 16, 12.5, 14, 12.5, f, (*TEAL[3][:3], 56), (*TEAL[4][:3], 84))
    else:                                   # burnt out: a heap of ash
        s.stamp(["...1111...", ".11112211."], 11, 16, {"1": STONE[0], "2": STONE[1]})
    return grounded(calm(s))


def waypoint(f=None):
    """The travel beacon: a tall brass lantern cage on a slim post. f: flame frame, None = cold."""
    lit = f is not None
    s = Spr(32, 48)
    metal = {"K": INK, **(BRASS if lit else TARNISH)}
    block(s, 11, 30, 20, 39)
    s.stamp(PLINTH, 3, 40, SK)
    rune(s, RUNE_EYE, 13, 32, lit)
    cage = s.ell(16, 17, 10.4, 11.4) & ~s.ell(16, 17, 8.4, 10) & s.rect(0, 7, 31, 24)
    s.put(R.dilate(cage) & ~cage & ~s.ell(16, 17, 8.4, 10), INK)
    s.put(cage, metal["g"])
    s.put(cage & s.rect(16, 0, 31, 31), metal["h"])
    if lit:
        flame(s, 16, 25, 15.2, f, (TEAL[2], TEAL[3], EMBER[4], EMBER[5]), 1.2)
        s.put(cage & s.rect(0, 0, 15, 31), metal["g"])
        s.put(cage & s.rect(16, 0, 31, 31), metal["h"])
    s.stamp([
        "...KKKK...",
        "..KhhiiK..",
        "..KgKKhK..",
        "..KgKKhK..",
        "KKKghhhKKK",
        "KgghhhhiiK",
        "KKffffffKK"], 11, 1, metal)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KhhhhhhhhhhhhhiiiiiiiK",
        "KgggggggggggggggghhhhK",
        ".KKffffffffffffffffKK.",
        "...KKKKKKKKKKKKKKKK..."], 5, 24, metal)
    if lit:
        s.put(s.rect(10, 24, 21, 24), EMBER[5])
        s.put(s.rect(8, 25, 23, 25), GOLD[5])
        halo(s, 16, 15, 14, 14, f, (*TEAL[3][:3], 50), (*TEAL[4][:3], 76))
    else:
        s.stamp(["..1111..", ".1111221"], 12, 22, {"1": STONE[0], "2": STONE[1]})
    return grounded(calm(s))


# --- breakables ------------------------------------------------------------------------------
def turned(s, pts, x, y, deg):
    return s.poly(kit.xform(pts, (x, y), deg))


POT = [
    "..KKKKKKKKKK..",
    "..K45554443K..",
    "..KK233332KK..",
    "...KK2332KK...",
    "...K344333K...",
    "..K35443332K..",
    ".K3554433332K.",
    "K335443333322K",
    "K334433333322K",
    "K667767766766K",
    "K661661661661K",
    "K233333332221K",
    "K123333222211K",
    ".K1222222111K.",
    "..K11111111K..",
    "...KKKKKKKK...",
]
POT_KEY = {"K": INK, "1": CLAY[1], "2": CLAY[2], "3": CLAY[3], "4": CLAY[4], "5": CLAY[5], "6": BONE[2], "7": BONE[3]}


def dust(s, puffs, tones=(hx("6f5f6c"), hx("93828a"))):
    for x, y, r in puffs:
        m = s.ell(x, y, r, r * 0.8) & s.rect(1, 1, 30, 30)
        s.put(m & ~s.alpha, tones[0])
        s.put(m & s.ell(x + 0.4, y - r * 0.35, r * 0.7, r * 0.5), tones[1])


def chunk(s, pts, x, y, deg, tones, inner=None, drop=0):
    """One shard: a flat plate with a lit upper edge and a dark lower one."""
    y += drop
    m = turned(s, pts, x, y, deg) & s.rect(2, 2, 29, 30)
    if not m.any():
        return
    ring(s, m & s.rect(1, 1, 30, 31))
    s.put(m, tones[1])
    s.put(m & ~R.shift(m, 0, 1), tones[2])
    s.put(m & ~R.shift(m, 0, -1), tones[0])
    if inner is not None:
        s.put(turned(s, inner[0], x, y, deg) & m, inner[1])


# shard outlines around their own centre
NECK = [(-4.5, -1.5), (4.5, -2), (3.5, 1), (1, 2), (-3.5, 1.5)]
SIDE_L = [(-3, -3), (1, -4), (2.5, 0), (0.5, 4), (-2.5, 2)]
SIDE_R = [(-2.5, -3), (2.5, -2.5), (3, 2), (0, 4), (-1.5, 1)]
FOOT = [(-4.5, -2), (-1, -0.5), (1.5, -2.5), (4.5, -1), (3, 2.2), (-3, 2.2)]
BIT = [(-2, -1), (1, -2), (2, 1), (-1, 1.6)]
# (outline, positions and turn at frames 2..5)
POT_FLY = [
    (NECK, [(16, 13, -10), (17, 9, -40), (19, 12, -80), (20, 27.5, -14)]),
    (SIDE_L, [(9.5, 21, -15), (6.5, 17, -55), (5, 21, -100), (6, 27.8, -100)]),
    (SIDE_R, [(22.5, 21, 15), (25.5, 18, 60), (26.5, 23, 95), (26, 27.8, 95)]),
    (FOOT, [(16, 26.5, 0), (15.6, 26.8, 0), (15, 27.2, -4), (14, 27.6, -4)]),
    (BIT, [(12, 16, 30), (10, 11, 90), (10, 14, 170), (10, 28.6, 180)]),
]


def pot(f=0):
    s = Spr(32)
    if f == 0:
        s.stamp(POT, 9, 16, POT_KEY)
        return calm(s)
    if f == 1:                              # the blow: jar shoved, split open, light through the cracks
        s.stamp(POT, 10, 16, POT_KEY)
        s.stamp(["..w...", ".ww..w", "..ww.w", "...www", "..ww..", ".ww...", "..w...", "..w..."], 14, 20,
                {"w": BONE[5]})
        s.stamp(["K.", ".K", "K."], 19, 20, {"K": INK})
        s.stamp(["w..w", ".ww.", ".ww.", "w..w"], 5, 21, {"w": BONE[4]})
        return calm(s)
    if f == 2:
        dust(s, [(9, 27.5, 4), (23, 27.5, 4), (13, 29, 3), (19, 29, 3)])
    elif f == 3:
        dust(s, [(6, 28, 2.6), (26, 28, 2.6), (4, 25.5, 1.4), (27.5, 25, 1.4)])
    tones = (CLAY[1], CLAY[3], CLAY[4])
    for k, (pts, path) in enumerate(POT_FLY):
        x, y, a = path[f - 2]
        band = ([(-4, -0.7), (4, -0.7), (4, 0.8), (-4, 0.8)], BONE[3]) if k in (1, 2) else None
        chunk(s, pts, x, y, a, tones, band, 1)
    return calm(s)


CRATE = [                                   # 18 x 17: frame, three planks, one brace
    "KKKKKKKKKKKKKKKKKK",
    "K6665666666656665K",
    "K5j444444444444j4K",
    "K5411111111111143K",
    "K5414333333354143K",
    "K5414333333543143K",
    "K5411111115431143K",
    "K5414333354314143K",
    "K5414333543143143K",
    "K5414335431433143K",
    "K5411154311111143K",
    "K5414543144333143K",
    "K5415431433333143K",
    "K5444444444444443K",
    "K4j333333333333j3K",
    "K3222222222222222K",
    "KKKKKKKKKKKKKKKKKK",
]
CRATE_KEY = {"K": INK, "1": WOOD[0], "2": WOOD[1], "3": WOOD[2], "4": WOOD[3], "5": WOOD[4], "6": WOOD_HI,
             "j": STEEL[3], "k": STEEL[1]}
PLANK = [(-7, -1.5), (6.4, -1.5), (7.4, 0), (6.2, 1.6), (-6.4, 1.6), (-7.6, 0.4)]
SHORT = [(-4, -1.6), (3.6, -1.6), (4.6, 0.4), (3.2, 1.6), (-4.4, 1.6)]
CORNER = [(-3.5, -3.5), (3.5, -3.5), (3.5, -0.5), (-0.5, -0.5), (-0.5, 3.5), (-3.5, 3.5)]
CRATE_FLY = [
    (SHORT, [(9.5, 23, -70), (6.5, 20, -100), (5.5, 23, -140), (7, 28.2, -180)]),
    (PLANK, [(16, 27, 4), (16, 27.4, 2), (16, 27.8, 0), (16.5, 28, 0)]),
    (CORNER, [(22, 22, 20), (24.5, 18, 60), (25.3, 22, 120), (24.6, 26, 180)]),
    (PLANK, [(16, 17.5, -12), (16, 12.5, -28), (15, 15, -24), (14.5, 24.8, -9)]),
    (SHORT, [(20, 15, 40), (21, 9, 95), (22, 12, 150), (22, 25, 190)]),
]


def crate(f=0):
    s = Spr(32)
    if f == 0:
        s.stamp(CRATE, 7, 15, CRATE_KEY)
        return calm(s)
    if f == 1:
        s.stamp(CRATE, 8, 15, CRATE_KEY)
        s.stamp(["..n......", ".nn...n..", "..nn.nn..", "...nnn...", "..nn.nn..", ".nn...n..", "..n......"], 12, 20,
                {"n": INK})
        s.stamp(["w..w", ".ww.", ".ww.", "w..w"], 5, 20, {"w": BONE[4]})
        s.put(s.rect(10, 15, 13, 15), 0)
        return calm(s)
    if f == 2:
        dust(s, [(7, 28, 3.6), (25, 28, 3.6), (4.5, 25, 1.8), (27, 25, 1.8)])
    elif f == 3:
        dust(s, [(5, 28.5, 2.4), (27, 28.5, 2.4)])
    for k, (pts, path) in enumerate(CRATE_FLY):
        x, y, a = path[f - 2]
        grain = ([(-5, -0.2), (3, -0.2), (3, 0.7), (-5, 0.7)], WOOD[2]) if k != 2 else None
        chunk(s, pts, x, y, a, (WOOD[1], WOOD[3], WOOD[4]), grain, 1)
    return calm(s)


# --- signpost and lever ----------------------------------------------------------------------
def writing(s, col):
    """Three centred lines of words on a sign's face, the last one short: something to read, no way to go."""
    for y, *words in ((11, (8, 13), (15, 23)), (14, (8, 16), (18, 23)), (17, (11, 14), (16, 20))):
        for x0, x1 in words:
            s.put(s.rect(x0, y, x1, y), col)


def signpost():
    """A framed notice on a post, square to the reader (signs carry no direction): moss on its corners."""
    s = Spr(32)
    post = s.rect(13, 5, 18, 31)
    ring(s, post)
    s.put(post, WOOD[2])
    s.put(s.rect(13, 5, 14, 31), WOOD[1])
    s.put(s.rect(17, 5, 18, 31), WOOD[3])
    s.put(s.rect(14, 5, 18, 5), WOOD[4])
    board = s.rect(3, 8, 28, 20) | s.rect(4, 7, 27, 21)
    ring(s, board)
    s.put(board, WOOD[2])
    s.put(board & s.rect(0, 0, 31, 7), WOOD[4])
    s.put(board & s.rect(27, 8, 31, 20), WOOD[3])
    s.put(board & s.rect(0, 20, 31, 21), WOOD[1])
    s.put(s.rect(5, 9, 26, 19), WOOD[4])
    s.put(s.rect(5, 9, 26, 9), WOOD_HI)
    s.put(s.rect(5, 19, 26, 19), WOOD[3])
    writing(s, WOOD[0])
    s.stamp([".dddd..", "ccccccd", "cbb.bc.", "bb.....", "b......"], 2, 6, MK)
    s.stamp(["..ddd.", "dcccccc", "..b.bbc", ".....bb"], 23, 6, MK)
    s.stamp(["..c......", ".cc....c.", ".bcc..cc.", "bbcc.ccbb"], 7, 28, MK)
    s.stamp([".c..", "cc..", "bcb."], 19, 29, MK)
    return calm(s)


def lever(deg, on):
    """deg: lean of the handle from upright (+ = right)."""
    s = Spr(16)
    a = math.radians(deg)
    px_, py = 8.0, 11.0
    tx, ty = px_ + 6.2 * kit.sin(a), py - 6.2 * kit.cos(a)
    m = s.limb([(px_, py), (tx, ty)], 1.0)
    ring(s, m)
    s.put(m, STEEL[3])
    r = TEAL[2:5] if on else EMBER[1:4]
    s.stamp(["..KKK..", ".K333K.", "K22333K", "K11222K", ".K111K.", "..KKK.."],
            max(1, min(8, int(round(tx)) - 3)), max(1, int(round(ty)) - 3),
            {"K": INK, "1": r[0], "2": r[1], "3": r[2]})
    s.stamp([
        "..KKKKKKKK..",
        ".K33444444K.",
        "K2222LL2222K",
        "K1111LL1111K",
        "KKKKKKKKKKKK"], 2, 10, {**SK, "L": TEAL[4] if on else STONE[0]})
    return calm(s)


PROPS = {
    "chest": lambda: {"closed": [chest("closed")], "opening": [chest(i) for i in range(4)], "open": [chest("open")]},
    "checkpoint_shrine": lambda: {"inactive": [shrine()], "active": [shrine(f) for f in range(6)]},
    "waypoint": lambda: {"dormant": [waypoint()], "lit": [waypoint(f) for f in range(6)]},
    "breakables": lambda: {"pot": [pot()], "pot_break": [pot(f) for f in range(1, 6)],
                           "crate": [crate()], "crate_break": [crate(f) for f in range(1, 6)]},
    "signpost": lambda: {"idle": [signpost()]},
    # pull: a hitch further back, the throw through the middle, overshoot; "on" settles
    "lever": lambda: {"off": [lever(-42, False)], "pull": [lever(-54, False), lever(12, True), lever(54, True)],
                      "on": [lever(42, True)]},
}
