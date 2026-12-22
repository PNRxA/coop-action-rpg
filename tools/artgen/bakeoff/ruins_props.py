"""Six props of the first biome, drop-in for the sheets of the same name in props/.

chest, checkpoint_shrine, breakables, signpost, lever, waypoint: same cells, rows, frame counts and
anchors as props.json. Built from flat planes and pixel stamps; moving parts have anticipation,
overshoot and a settled end pose.
"""
from __future__ import annotations

import math

import numpy as np

import kit
from kit import BONE, EMBER, GOLD, INK, MOSS, STEEL, STONE, TEAL, WOOD, Spr, hx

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


# --- chest -----------------------------------------------------------------------------------
CK = {"K": INK, "1": WOOD[0], "2": WOOD[1], "3": WOOD[2], "4": WOOD[3], "5": WOOD[4], "f": GOLD[1], "g": GOLD[2],
      "h": GOLD[3], "i": GOLD[4], "y": EMBER[4], "w": EMBER[5], "o": EMBER[3], "n": hx("1c1020")}
BOX = [                                     # 22 x 11: planks, two bands, corner irons
    "KKKKKKKKKKKKKKKKKKKKKK",
    "KhhihhhhhhhhhhhhhihhgK",
    "KfgfffffffffffffffgffK",
    "K3gh54444444444444ghfK",
    "K3gg43333343333333ggfK",
    "K2gg33333323333332ggfK",
    "K1fg11111111111111fg1K",
    "K3gg44443444444443ggfK",
    "K2gg33332333333332ggfK",
    "KfgfffffffffffffffgffK",
    "KKKKKKKKKKKKKKKKKKKKKK",
]
LID = [                                     # 22 x 9: barrel lid, seen from the front
    "....KKKKKKKKKKKKKK....",
    "..KKh5555555555554hKK.",
    ".KghiW5555W55555554hgK",
    ".K4gh555554555555ghf3K",
    "K34gh444443444444ghf3K",
    "K33gg333332333333ggf2K",
    "K22fg222221222222fgf1K",
    "KhhihhhhhhhhhhhhhihhgK",
    "KfgfffffffffffffffgffK",
]
LOCK = [".KKKK.", "KhiihK", "KhnngK", "KgnngK", "KfggfK", ".KKKK."]
INSIDE = [                                  # the lid thrown back: lining, bands, thick front rim
    "...KKKKKKKKKKKKKKKK...",
    ".KKhhihhhhhhhhhhihhKK.",
    "KgfKKKKKKKKKKKKKKKKfgK",
    "Kg12222222222222222fgK",
    "Kg1f222222222222f21fgK",
    "Kf1f111111111111f11ffK",
    "Kf1f1111n111n111f11ffK",
    "KfKnnnnnnnnnnnnnnnnKfK",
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
        return s
    s.stamp(BOX, bx, by - 1, key)
    if step == 0:                           # held breath: the lid sinks, light creeps out of the seam
        s.stamp(LID[:3] + LID[4:], bx, by - 8, key)
        s.stamp(["oyyywwwyyywwwwyyyo"], bx + 2, by, key)
        s.stamp(LOCK, 13, by - 1, key)
    elif step == 1:                         # pop: the lid is thrown clear of the box
        s.put(s.rect(8, 14, 23, 21), GOLD[3])
        s.put(s.poly([(10, 22), (22, 22), (23, 14), (9, 14)]), GOLD[4])
        s.put(s.poly([(13, 22), (19, 22), (19.6, 14), (12.4, 14)]), GOLD[5])
        s.stamp(LID, bx, 5, key)
        s.stamp(LOCK, 13, 12, key)
        s.stamp(["iwwwwwwwwwwwwwwwwi"], bx + 2, by, {"i": GOLD[4], "w": GOLD[5]})
    else:                                   # swung back: overshoot (taller), then settled
        top = {2: 8, 3: 11, "open": 10}[step]
        n_mid = by - top - 7
        lid = [INSIDE[0], INSIDE[1], INSIDE[2], INSIDE[3], *([INSIDE[4]] * (n_mid - 2)), *INSIDE[5:7], *INSIDE[6:]]
        s.stamp(lid[:by - top], bx, top, key)
        if step == "open":
            s.put(s.rect(7, 21, 24, 22), CK["n"])
            s.put(s.rect(6, 23, 25, 23), GOLD[3])
            s.stamp(["ih", "gh"], 10, 21, key)
            s.stamp(["hi"], 19, 22, key)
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
            for x, y in (((8, 5), (16, 3), (24, 6)) if full else ((7, 6), (25, 8))):
                s.stamp([".i.", "iwi", ".i."], x - 1, y - 1, {"i": GOLD[4], "w": GOLD[5]})
    s.stamp([".cd", "bcc"], 4, 30, MK)
    return s


# --- stone supports and flames ---------------------------------------------------------------
SK = {"K": INK, "1": STONE[1], "2": STONE[2], "3": STONE[3], "4": STONE[4], **{k: MK[k] for k in "abcd"},
      "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4]}
PLINTH = [                                  # 26 x 7
    "....KKKKKKKKKKKKKKKKKK....",
    "...K33444443444444433K....",
    "...K12222222122222221K....",
    ".KKKKKKKKKKKKKKKKKKKKKKKK.",
    "K3344444434444444444443cdK",
    "Kcd22222212222222221222bcK",
    "KbccaKKKKKKKKKKKKKKKKKKabK",
]


def flame(s, cx, base, h, f, core, wide=1.0):
    """Teal fire of six frames: the root swells, the tip whips one step later, a tongue breaks off."""
    sway = [0.0, 1.0, 1.5, 0.3, -1.2, -1.0][f]
    lag = [-1.0, 0.0, 1.0, 1.5, 0.3, -1.2][f]
    hh = h + [0, 1.4, 2.0, 0.6, -1.0, -0.6][f]
    w = (5.2 + [0.4, 0, -0.4, -0.2, 0.2, 0.6][f]) * wide

    def shape(k, kh, dx=0.0):
        ww, t = w * k, hh * kh
        return s.blob([(cx - ww * 0.55, base), (cx - ww, base - t * 0.25), (cx - ww * 0.55 + sway * 0.4, base - t * 0.55),
                       (cx + lag * 1.4 + dx, base - t), (cx + ww * 0.45 + sway * 0.8, base - t * 0.52),
                       (cx + ww, base - t * 0.22), (cx + ww * 0.55, base)])
    s.put(shape(1.0, 1.0), TEAL[2])
    s.put(shape(0.78, 0.82), TEAL[3])
    s.put(shape(0.55, 0.58), core[0])
    s.put(shape(0.34, 0.36), core[1])
    # sparks: a steady stream that rises two pixels a frame
    for k in range(3):
        t = (f + k * 2) % 6
        x = cx + (-4, 5, 1)[k] + (sway * 0.6 if t > 2 else 0)
        y = base - hh * 0.55 - t * 2
        if y > 1.5:
            s.put(s.px((x, y), (x, y + 1)) & ~s.alpha, TEAL[4] if t < 4 else TEAL[3])


RUNES = [["#.#", "###", ".#.", ".#."], ["##.", ".#.", ".##", ".#."], [".#.", "#.#", ".#."]]


def grounded(s):
    """Drops the drawing one pixel: the outline under the foot sits on the floor's first row."""
    s.rgba = np.roll(s.rgba, 1, axis=0)
    return s


def rune(s, art, x, y, lit):
    m = s.px(*[(x + i, y + j) for j, r in enumerate(art) for i, c in enumerate(r) if c == "#"])
    if lit:
        s.put(R.dilate(m) & ~m, TEAL[1])
    s.put(m, TEAL[4] if lit else STONE[0])


def shrine(f=None):
    """A chipped waystone carrying a wide votive bowl. f: flame frame, None = cold."""
    lit = f is not None
    s = Spr(32, 48)
    s.stamp(PLINTH, 3, 40, SK)
    # shaft: three blocks, each a front plane with a lit top edge, a dark back edge and a step
    for x0, y0, x1, y1 in ((10, 34, 21, 40), (11, 28, 20, 33), (11, 22, 21, 27)):
        m = s.rect(x0, y0, x1, y1)
        ring(s, m & s.rect(0, 0, 31, 39))
        s.put(m, STONE[2])
        s.put(s.rect(x0, y0, x0 + 1, y1), STONE[1])
        s.put(s.rect(x1 - 1, y0, x1, y1), STONE[3])
        s.put(s.rect(x0 + 1, y0, x1, y0), STONE[3])
        s.put(s.rect(x0, y1, x1, y1), STONE[1])
    s.put(s.rect(10, 40, 21, 40), INK)
    s.stamp(["44", "4."], 20, 22, SK)
    s.stamp(["K0", "1K"], 21, 32, {"K": INK, "0": INK, "1": STONE[1]})
    for i, y in enumerate((23, 29, 35)):
        rune(s, RUNES[i], 14 + (i == 2), y, lit)
    # bowl
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKKKK",
        "KghiiihhhhhhhhhhhihhgK",
        "KffgggggggggggggggggfK",
        ".KKfghhghhhghhhghhfKK.",
        "...KfggggggggggggfK...",
        "....KKffffffffffKK....",
        "......KKKKKKKKKK......"], 5, 16, SK)
    # moss down one side
    s.stamp([".cd.", "bccd", "abcb", ".ab.", ".a.."], 7, 19, MK)
    s.stamp(["cd", "bc", "ab", ".a"], 10, 34, MK)
    if lit:
        s.put(s.rect(8, 16, 23, 16), TEAL[3])
        flame(s, 16, 17, 12.5, f, (TEAL[4], TEAL[5]), 1.15)
        s.put(s.rect(6, 17, 25, 17) & s.px(*[(x, 17) for x in range(9, 23)]), GOLD[4])
    else:
        s.stamp([".11.1..", "1221211"], 12, 15, {"1": STONE[0], "2": STONE[1]})
    return grounded(s)


def waypoint(f=None):
    """The travel beacon: a tall brass lantern cage on a slim post. f: flame frame, None = cold."""
    lit = f is not None
    s = Spr(32, 48)
    s.stamp(PLINTH, 3, 40, SK)
    m = s.poly([(12, 28), (20, 28), (21, 40), (11, 40)])
    ring(s, m & s.rect(0, 0, 31, 39))
    s.put(m, STONE[2])
    s.put(m & ~R.shift(R.shift(m, 1, 0), 1, 0), STONE[1])
    s.put(m & ~R.shift(R.shift(m, -1, 0), -1, 0), STONE[3])
    s.put(s.rect(11, 34, 20, 34) & m, STONE[1])
    s.put(s.rect(12, 35, 20, 35) & m, STONE[3])
    s.put(s.rect(9, 40, 22, 40), INK)
    rune(s, RUNES[2], 15, 30, lit)
    rune(s, RUNES[1], 15, 36, lit)
    if lit:
        flame(s, 16, 24, 15, f, (EMBER[4], EMBER[5]), 0.95)
    # cage: two bowed bars, a crown and a ring
    for pts in ([(8, 23), (7, 17), (9, 11), (15, 7)], [(24, 23), (25, 17), (23, 11), (17, 7)]):
        bar = s.line(*[(int(round(x - 0.01)), int(round(y))) for x, y in kit.spline(pts, closed=False, steps=6)])
        s.put(R.dilate(bar) & ~bar & ~s.rect(9, 9, 22, 23), INK)
        s.put(bar, GOLD[3] if pts[0][0] > 16 else GOLD[2])
    s.stamp([
        "...KKK...",
        "..KhihK..",
        "..KiKhK..",
        "..KhhgK..",
        "KKKghgKKK",
        "KhiihhhgK",
        "KKfggggKK",
        "..KKKKK.."], 12, 1, SK)
    s.stamp([
        "KKKKKKKKKKKKKKKKKKKK",
        "KghiihhhhhhhhhhihhgK",
        "KKffggghggghggggffKK",
        "..KKffgggggggffKK...",
        "....KKKKKKKKKKK....."], 6, 23, SK)
    if not lit:
        s.stamp([".121.", "12221"], 13, 21, {"1": STONE[0], "2": STONE[1]})
    s.stamp(["cd.", "bcd", "ab."], 10, 37, MK)
    return grounded(s)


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
        return s
    if f == 1:                              # the blow: jar shoved, split open, light through the cracks
        s.stamp(POT, 10, 16, POT_KEY)
        s.stamp(["..w...", ".ww..w", "..ww.w", "...www", "..ww..", ".ww...", "..w...", "..w..."], 14, 20,
                {"w": BONE[5]})
        s.stamp(["K.", ".K", "K."], 19, 20, {"K": INK})
        s.stamp(["w..w", ".ww.", ".ww.", "w..w"], 5, 21, {"w": BONE[4]})
        return s
    if f == 2:
        dust(s, [(9, 27.5, 4), (23, 27.5, 4), (13, 29, 3), (19, 29, 3)])
    elif f == 3:
        dust(s, [(6, 28, 2.6), (26, 28, 2.6), (4, 25.5, 1.4), (27.5, 25, 1.4)])
    tones = (CLAY[1], CLAY[3], CLAY[4])
    for k, (pts, path) in enumerate(POT_FLY):
        x, y, a = path[f - 2]
        band = ([(-4, -0.7), (4, -0.7), (4, 0.8), (-4, 0.8)], BONE[3]) if k in (1, 2) else None
        chunk(s, pts, x, y, a, tones, band, 1)
    return s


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
        return s
    if f == 1:
        s.stamp(CRATE, 8, 15, CRATE_KEY)
        s.stamp(["..n......", ".nn...n..", "..nn.nn..", "...nnn...", "..nn.nn..", ".nn...n..", "..n......"], 12, 20,
                {"n": INK})
        s.stamp(["w..w", ".ww.", ".ww.", "w..w"], 5, 20, {"w": BONE[4]})
        s.put(s.rect(10, 15, 13, 15), 0)
        return s
    if f == 2:
        dust(s, [(7, 28, 3.6), (25, 28, 3.6), (4.5, 25, 1.8), (27, 25, 1.8)])
    elif f == 3:
        dust(s, [(5, 28.5, 2.4), (27, 28.5, 2.4)])
    for k, (pts, path) in enumerate(CRATE_FLY):
        x, y, a = path[f - 2]
        grain = ([(-5, -0.2), (3, -0.2), (3, 0.7), (-5, 0.7)], WOOD[2]) if k != 2 else None
        chunk(s, pts, x, y, a, (WOOD[1], WOOD[3], WOOD[4]), grain, 1)
    return s


# --- signpost and lever ----------------------------------------------------------------------
def signpost():
    s = Spr(32)
    s.stamp([
        "..............KKKK..............",
        ".............K5543K.............",
        "...KKKKKKKKKKK4432KKKKKKK.......",
        "..K66555655555555565555556K.....",
        "..K54444444445444444444444KK....",
        "...K443444444444444344444444K...",
        "...K4333311331313113113344444K..",
        "..K44333333333333333333333333K..",
        "..K4j3331131113113113333333K....",
        "..K3332222332222222333322KK.....",
        "..K222222222222222222222K.......",
        "...KKKKKKKKKKK3221KKKKKK........",
        ".............K4321K.............",
        ".............K4321K.............",
        ".............K4321K.............",
        ".............K4331K.............",
        ".............K4321K.............",
        ".............K4221K.............",
        ".............K4321K.............",
        ".............K4321K.............",
        "..........c..K4321K..d..........",
        ".........cd..K3321K.cd..........",
        "........bcc.cK4321Kbcc.d........",
        ".......KbccbccKKKKbccbdcK......."], 0, 8,
            {**CRATE_KEY, **{k: MK[k] for k in "abcd"}})
    s.stamp([".cddc...", "bccccdc.", ".ab.bcb.", "..a..a.."], 3, 10, MK)
    return s


def lever(deg, on, squash=0):
    """deg: lean of the handle from upright (+ = right)."""
    s = Spr(16)
    a = math.radians(deg)
    px_, py = 8.0, 11.0
    tx, ty = px_ + 6.4 * math.sin(a), py - 6.4 * math.cos(a)
    m = s.limb([(px_, py), (tx, ty)], 1.05, 0.9)
    ring(s, m)
    s.put(m, STEEL[3])
    s.put(m & ~R.shift(m, -1, 0), STEEL[4])
    s.put(m & ~R.shift(m, 1, 0), STEEL[2])
    r = (TEAL, (2, 3, 4)) if on else (EMBER, (1, 2, 3))
    cx, cy = int(round(tx)), int(round(ty))
    k = {"K": INK, "1": r[0][r[1][0]], "2": r[0][r[1][1]], "3": r[0][r[1][2]]}
    s.stamp(["..KK..", ".K33K.", "K2333K", "K1223K", ".K12K.", "..KK.."], max(1, min(9, cx - 3)), max(1, cy - 3), k)
    base = [
        "..KKKKKKKK..",
        ".K44KKKK43K.",
        "K3322222233K",
        "K12L2222L21K"]
    s.stamp(base, 2, 10 + squash, {**SK, "L": TEAL[3] if on else STONE[0]})
    if not squash:
        s.stamp(["KKKKKKKKKKKK"], 2, 14, SK)
    return s


def rows():
    return {
        "chest": ((32, 32), 4, [[chest("closed")], [chest(i) for i in range(4)], [chest("open")]]),
        "checkpoint_shrine": ((32, 48), 6, [[shrine()], [shrine(f) for f in range(6)]]),
        "waypoint": ((32, 48), 6, [[waypoint()], [waypoint(f) for f in range(6)]]),
        "breakables": ((32, 32), 5, [[pot()], [pot(f) for f in range(1, 6)], [crate()],
                                     [crate(f) for f in range(1, 6)]]),
        "signpost": ((32, 32), 1, [[signpost()]]),
        # pull: a hitch further back, the throw through the middle, overshoot; "on" settles
        "lever": ((16, 16), 3, [[lever(-42, False)],
                                [lever(-54, False), lever(12, True), lever(54, True)], [lever(42, True)]]),
    }


def build():
    for name, (cell, cols, frames) in rows().items():
        kit.save(kit.pack(frames, cell, cols), f"props/{name}.png")


if __name__ == "__main__":
    build()
