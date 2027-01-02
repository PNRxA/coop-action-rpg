"""What stands along the Dead Mile (docs/LAMP_CART.md): casks and cans, planks, winches, shutters, waylamps, the grille, the cage of the
Long Hoist, the lamp at Mile's End, and the edge of the dark. Old road-menders' things: oak, rust and a little of Patience's brass."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from artkit import EMBER, INK, LEATHER, STEEL, STONE
from redraw.haul_cart import BRASS, GLASS, OAK, RED

IRON = K.ramp("17142a", "28283f", "40445c", "626a7c", "939aa2", "c9cdc8")
RUST = K.ramp("21162a", "40263a", "683a3c", "8f5440", "b87a50", "dcae78")
DARK = K.ramp("07050d", "0d0917", "150f24", "201733", "33244c", "54407a")


def _ring(s, m, col):
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, col)


# --- oil and planks --------------------------------------------------------------------------------------------------
def _can(s, x, y, lit=0):
    """A squat oil can with a spout and a bow; (x, y) its foot's middle. A wick burns at its spout."""
    b = s.poly([(x - 6, y), (x + 5, y), (x + 5, y - 7), (x + 2, y - 10), (x - 3, y - 10), (x - 6, y - 7)])
    sp = s.limb([(x + 4, y - 6), (x + 8, y - 11)], 1.3, 0.8)
    s.put(R.dilate(b | sp) & ~(b | sp), INK)
    bow = s.line((x - 5, y - 9), (x - 4, y - 13), (x + 2, y - 13), (x + 3, y - 10))
    s.put(R.dilate(bow) & ~s.alpha, INK)
    s.put(bow, STEEL[3])
    s.solid(sp, BRASS, tones=(2, 3, 4), outline=None, radius=2)
    s.solid(b, BRASS, tones=(1, 2, 3, 4), outline=None, radius=5)
    s.put(s.rect(x - 6, y - 3, x + 4, y - 3), BRASS[1])
    s.put(s.rect(x - 2, y - 7, x, y - 5), RED[3])
    if lit:
        h = (3, 4, 3)[lit % 3]
        s.put(s.rect(x + 8, y - 12 - h, x + 8, y - 12), EMBER[4])
        s.put(s.px((x + 8, y - 12), (x + 7, y - 13), (x + 9, y - 13)), EMBER[3])


def can(f=0):
    s = K.Spr(22, 24)
    _can(s, 9, 22, f + 1)
    return s


def cask(state="full", f=0):
    """An oil cask on trestles, with a drip under its tap. full: a can stands ready; empty: it still drips."""
    s = K.Spr(44, 44)
    for x0, x1 in ((6, 11), (31, 26)):
        m = s.limb([(x0, 42), (x1, 28)], 1.7)
        s.solid(m, OAK, tones=(1, 2, 3), radius=3)
    m = s.rect(5, 29, 31, 31)
    s.solid(m, OAK, tones=(1, 2, 3), radius=3)
    b = s.poly([(4, 16), (7, 11), (29, 11), (32, 16), (33, 20), (32, 24), (29, 29), (7, 29), (4, 24), (3, 20)])
    s.solid(b, OAK, tones=(1, 2, 3, 4), radius=10, cuts=(0.24, 0.55, 0.88))
    for y in (16, 20, 24):
        s.put(s.rect(4, y, 32, y) & b, OAK[1 if y > 20 else 2])
    gy = R.grid(44, 44)[1]
    for x in (8, 25):
        m = s.rect(x, 10, x + 2, 29) & R.dilate(b)
        s.put(m & b, RUST[3])
        s.put(m & b & (gy < 15), RUST[5])
        s.put(m & b & (gy > 24), RUST[1])
    # tap
    _ring(s, s.rect(33, 23, 37, 24) | s.rect(36, 23, 37, 27) | s.rect(34, 20, 36, 21), BRASS[3])
    s.put(s.rect(33, 23, 36, 23), BRASS[5])
    if state == "full":
        _can(s, 36, 42, f + 1)
    else:
        for k in range(3):                     # a drop on its way
            y = 29 + (f * 4 + k * 12) % 12
            if k == 0:
                s.put(s.rect(37, y, 37, y + 1), BRASS[4])
        s.put(s.rect(34, 42, 40, 42), BRASS[2])
        s.put(s.rect(36, 42, 38, 42), BRASS[4])
    return s


def plank(n=1):
    """One plank on a shoulder."""
    s = K.Spr(46, 10)
    m = s.poly([(2, 3), (44, 2), (44, 6), (2, 7)])
    s.solid(m, OAK, tones=(1, 2, 3, 4), radius=3)
    s.put(s.line((5, 5), (20, 4.6)), OAK[1])
    s.put(s.line((26, 5), (39, 4)), OAK[2])
    s.put(s.px((4, 4), (41, 4)), STEEL[3])
    return s


def pile(state="full"):
    s = K.Spr(50, 24)
    n = 3 if state == "full" else 1
    for i, (x, y, w) in enumerate(((3, 18, 42), (6, 13, 38), (2, 8, 40))[:n]):
        m = s.poly([(x, y), (x + w, y - (i % 2)), (x + w, y + 4), (x, y + 4)])
        s.solid(m, OAK, tones=(1, 2, 3, 4), radius=3, cuts=(0.2, 0.5, 0.8))
        s.put(s.line((x + 4, y + 2), (x + w * 0.5, y + 2)), OAK[1])
        s.put(s.rect(x + w - 3, y, x + w - 1, y + 3), OAK[5 if i == n - 1 else 4])
    return s


def laid(k=0):
    """A plank that lies across the hole, seen from the side: 84 long. k: which one, each a little other."""
    s = K.Spr(92, 12)
    y = 4
    m = s.poly([(3, y), (88, y - (k % 2)), (88, y + 4), (3, y + 4)])
    s.solid(m, OAK, tones=(1, 2, 3, 4), radius=3, cuts=(0.18, 0.5, 0.82))
    for a, b in (((10, 7), (34, 6)), ((45, 6), (60, 7)), ((68, 7), (82, 6))):
        s.put(s.line(a, b), OAK[1 + k % 2])
    for x in (7, 84):
        s.put(s.rect(x, y + 1, x, y + 1), STEEL[4])
    return s


# --- works -------------------------------------------------------------------------------------------------------------
def winch(state="idle", f=0):
    """A road winch, as high as a chest: a trestle, a drum with its rope going up, and in front a wheel with six pegs. home: the drum is full, the
    pawl is in, a small lantern hangs on it."""
    s = K.Spr(48, 48)
    gx, gy = R.grid(48, 48)
    # the far leg and the feet
    for x0, x1, t in ((12, 5, (0, 1, 2)), (19, 26, (0, 1, 2))):
        m = s.limb([(x0, 20), (x1, 44)], 2.2, 2.4)
        s.solid(m, OAK, tones=t, radius=4)
    # the drum lies across: a cheek on its left, coils, and the wheel over its right end
    fat = {"idle": 5, "turn": 6.5, "home": 8.5}[state]
    drum = s.poly([(8, 20 - fat), (26, 20 - fat), (26, 20 + fat), (8, 20 + fat)])
    s.put(R.dilate(drum) & ~drum, INK)
    s.put(drum, K.HIDE[3])
    s.put(drum & (gy < 20 - fat * 0.35), K.HIDE[4])
    s.put(drum & (gy > 20 + fat * 0.45), K.HIDE[2])
    for x in range(10, 27, 3):
        s.put(s.rect(x, int(20 - fat), x, int(20 + fat)) & drum, K.HIDE[1])
    cheek = s.ell(7, 20, 3, 10.5)
    s.solid(cheek, OAK, tones=(1, 2, 3, 4), radius=5)
    line = s.rect(13, 0, 14, int(20 - fat) + 1)
    s.put(R.dilate(line) & ~drum & ~s.rect(0, int(20 - fat), 47, 47), INK)
    s.put(line, K.HIDE[3])
    s.put(s.rect(14, 0, 14, int(20 - fat) + 1), K.HIDE[4])
    # near legs: an A with a tie
    for x1 in (20, 42):
        m = s.limb([(31, 20), (x1, 44)], 2.3, 2.6)
        s.solid(m, OAK, tones=(1, 2, 3, 4), radius=4)
    m = s.rect(24, 36, 38, 38)
    s.solid(m, OAK, tones=(1, 2, 3), radius=2)
    m = s.rect(2, 44, 45, 46)
    s.solid(m, OAK, tones=(1, 2, 3), radius=2)
    # the wheel
    c = (31, 20)
    a0 = {"idle": 10, "turn": 10 + f * 15, "home": 40}[state]
    rim = s.ell(*c, 11, 11) & ~s.ell(*c, 8, 8)
    pegs = [(a0 + i * 60) for i in range(6)]
    for a in pegs:
        m = s.limb([K.polar(*c, 10, a), K.polar(*c, 14.6, a)], 1.5)
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, OAK[4 if K.sin(np.deg2rad(a)) < 0.3 else 3])
    for a in pegs[:3]:
        m = s.limb([K.polar(*c, 9, a), K.polar(*c, 9, a + 180)], 1.0)
        s.put(R.dilate(m) & ~m & s.ell(*c, 8, 8), INK)
    for a in pegs[:3]:
        m = s.limb([K.polar(*c, 9, a), K.polar(*c, 9, a + 180)], 1.0)
        s.put(m, RUST[3])
    s.put(R.dilate(rim) & ~rim & ~s.ell(*c, 8, 8), INK)
    s.solid(rim, RUST, tones=(2, 3, 4, 5), outline=None, radius=3, cuts=(0.25, 0.55, 0.88))
    hub = s.ell(*c, 3.2, 3.2)
    s.put(R.dilate(hub) & ~hub, INK)
    s.solid(hub, BRASS, tones=(2, 3, 4, 5), outline=None, radius=3)
    if state == "home":
        s.put(s.rect(7, 31, 7, 33), INK)
        m = s.poly([(4, 36), (10, 36), (11, 43), (3, 43)])
        _ring(s, m, EMBER[3])
        s.put(s.rect(6, 38, 8, 42), EMBER[5])
        s.put(s.rect(3, 34, 11, 35), BRASS[4])
        s.put(s.rect(3, 43, 11, 43), BRASS[2])
    return s


def shutter(k=0, f=0):
    """A louvred shutter in a frame as high as the lamp, its crank below. k: 0 open, 1 half, 2 shut. Open, the wind shows in it."""
    s = K.Spr(44, 76)
    frame = s.rect(4, 3, 39, 52) & ~s.rect(8, 7, 35, 48)
    hole = s.rect(8, 7, 35, 48)
    s.put(hole, DARK[1])
    for i in range(5):
        y = 11 + i * 8
        if k == 0:
            m = s.poly([(8, y), (35, y - 1), (35, y), (8, y + 1)])
        elif k == 1:
            m = s.poly([(8, y - 2), (35, y - 3), (35, y + 1), (8, y + 2)])
        else:
            m = s.rect(8, y - 4, 35, y + 3)
        s.put(R.dilate(m) & ~m & hole, INK)
        s.put(m & hole, OAK[3])
        s.put(m & hole & ~R.shift(m, 0, 1), OAK[5] if k else OAK[4])
        if k == 2:
            s.put(m & hole & ~R.shift(m, 0, -1), OAK[1])
    if k < 2:                                   # cloth strips that blow in
        for i, y in enumerate((14, 30, 38)):
            u = (0, 1, 2, 1)[(f + i) % 4]
            m = s.blob([(30, y), (22, y - 1 + u), (12, y + 1 - u), (4, y + u), (4, y + 2 + u), (13, y + 3 - u), (23, y + 2 + u), (31, y + 2)])
            s.put(R.dilate(m) & ~m & ~frame, INK)
            s.put(m, RED[3 if i != 1 else 4])
    s.solid(frame, OAK, tones=(1, 2, 3, 4), radius=3, cuts=(0.2, 0.5, 0.82))
    for x, y in ((5, 4), (37, 4), (5, 50), (37, 50)):
        s.put(s.rect(x, y, x + 1, y + 1), RUST[4])
    for x in (8, 32):
        m = s.rect(x, 53, x + 3, 74)
        s.solid(m, OAK, tones=(1, 2, 3), radius=3)
    c = (22, 62)
    a = f * 30 if k == 1 else (15 if k == 0 else 75)
    bar = s.rect(8, 61, 35, 63)
    s.solid(bar, RUST, tones=(1, 2, 3), radius=2)
    rim = s.ell(*c, 7, 7) & ~s.ell(*c, 5, 5)
    s.put(R.dilate(rim) & ~rim, INK)
    for i in range(4):
        m = s.limb([c, K.polar(*c, 9, a + i * 90)], 1.0)
        s.put(R.dilate(m) & ~m & ~rim, INK)
        s.put(m, OAK[4 if i > 1 else 3])
    s.solid(rim, RUST, tones=(2, 3, 4), outline=None, radius=3)
    return s


def waylamp(level=0, f=0):
    """A lamp by the road: dead for nineteen years, or lit. 24x64."""
    s = K.Spr(28, 66)
    post = s.rect(12, 26, 15, 60)
    s.solid(post, RUST, tones=(1, 2, 3, 4), radius=3)
    foot = s.poly([(6, 64), (8, 60), (19, 60), (21, 64)])
    s.solid(foot, STONE, tones=(1, 2, 3), radius=3)
    s.put(s.rect(11, 42, 16, 43), RUST[4])
    s.put(s.rect(11, 44, 16, 44), RUST[1])
    glass = s.poly([(8, 11), (19, 11), (17, 24), (10, 24)])
    s.put(R.dilate(glass) & ~glass, INK)
    if level:
        s.put(glass, EMBER[2])
        s.put(s.ell(14, 18, 5.5, 6) & glass, EMBER[3])
        h = (8, 9, 7)[f % 3]
        fl = s.blob([(11, 22), (12, 22 - h * 0.5), (14 + (0, 1, -1)[f % 3] * 0.6, 23 - h), (16, 22 - h * 0.5), (17, 22), (14, 24)])
        s.put(fl & glass, EMBER[4])
        s.put(s.ell(14, 21, 1.6, 2) & glass, EMBER[5])
    else:
        s.put(glass, GLASS[1])
        s.put(s.poly([(15, 11), (18, 11), (13, 24), (11, 24)]) & glass, GLASS[2])
        s.put(s.line((10, 12), (12, 16), (11, 19)), GLASS[3])       # cracked
        # cobweb from the roof to the post
        s.put(s.line((20, 12), (22, 18), (16, 27)), GLASS[2])
    for a, b in (((8, 11), (10, 24)), ((19, 11), (17, 24))):
        s.put(s.line(a, b), BRASS[4] if level and a[0] > 9 else RUST[3])
    roof = s.poly([(5, 11), (10, 5), (17, 5), (22, 11)])
    s.solid(roof, BRASS if level else RUST, tones=(1, 2, 3, 4), radius=4)
    _ring(s, s.rect(12, 2, 15, 4), RUST[3])
    dish = s.rect(9, 24, 18, 25)
    s.solid(dish, BRASS if level else RUST, tones=(2, 3), cuts=(0.5,), radius=2)
    return s


def grille():
    """The Low Gate's grille: 20x84, its teeth at the foot. It goes up as its winches turn."""
    s = K.Spr(36, 96)
    bars = [s.rect(x, 2, x + 2, 86) for x in (4, 12, 20, 28)]
    for m in bars:
        s.solid(m, IRON, tones=(1, 2, 3, 4), radius=3)
    for y in (8, 26, 44, 62, 78):
        m = s.rect(2, y, 32, y + 3)
        s.solid(m, IRON, tones=(1, 2, 3, 4), radius=3)
        for x in (5, 13, 21, 29):
            s.put(s.rect(x, y + 1, x, y + 1), RUST[4])
    for x in (4, 12, 20, 28):
        m = s.poly([(x, 86), (x + 3, 86), (x + 1.5, 93)])
        _ring(s, m, STEEL[3])
        s.put(m & (R.grid(36, 96)[0] > x + 1), STEEL[4])
    return s


def jamb():
    """One side of the gate's stone, behind the grille: 20x112."""
    s = K.Spr(24, 116)
    for i in range(7):
        y = 2 + i * 16
        m = s.rect(3 + (i % 2), y, 20, y + 14)
        s.solid(m, STONE, tones=(1, 2, 3), radius=5, cuts=(0.3, 0.8))
    return s


def cage(f=0):
    """The floor of the hoist: 124 px of oak on two beams, a chain shoe at either end. Anchor: the middle of its top."""
    s = K.Spr(144, 40)
    top = 14
    m = s.poly([(10, top + 6), (133, top + 6), (126, top + 14), (17, top + 14)])
    s.solid(m, OAK, tones=(0, 1, 2), radius=4)
    m = s.rect(8, top, 135, top + 6)
    s.solid(m, OAK, tones=(1, 2, 3, 4), radius=3, cuts=(0.2, 0.5, 0.84))
    for x in range(20, 130, 14):
        s.put(s.rect(x, top, x, top + 6), OAK[1])
        s.put(s.px((x - 3, top + 2), (x + 3, top + 2)), RUST[4])
    for x in (4, 133):
        m = s.rect(x, top - 3, x + 6, top + 9)
        s.solid(m, RUST, tones=(1, 2, 3, 4), radius=3)
        s.put(s.rect(x + 2, top - 1, x + 4, top + 1), INK)
    for x in (40, 97):
        m = s.rect(x, top + 8, x + 6, top + 18)
        s.solid(m, RUST, tones=(1, 2, 3), radius=3)
    return s


def chain():
    """One length of the hoist's chain: 8x16, over and over."""
    s = K.Spr(8, 16)
    for y, wide in ((0, True), (8, False)):
        m = (s.rect(1, y, 6, y + 7) & ~s.rect(3, y + 2, 4, y + 5)) if wide else s.rect(3, y - 1, 4, y + 8)
        s.put(m, RUST[3])
        s.put(m & ~R.shift(m, 1, 0), RUST[2])
        s.put(m & ~R.shift(m, 0, 1), RUST[4])
    return s


def end_lamp(level=0, f=0):
    """The lamp at Mile's End: a tower of a lamp with a stair of three steps. 72x150; dead, or lit for the first time in nineteen years."""
    s = K.Spr(76, 156)
    for i, (x0, x1) in enumerate(((6, 69), (12, 63), (18, 57))):
        m = s.rect(x0, 146 - i * 7, x1, 152 - i * 7)
        s.solid(m, STONE, tones=(1, 2, 3, 4), radius=5, cuts=(0.25, 0.6, 0.9))
    post = s.poly([(32, 132), (34, 70), (42, 70), (44, 132)])
    s.solid(post, RUST, tones=(1, 2, 3, 4), radius=5)
    for y in (128, 104, 78):
        m = s.rect(30, y, 45, y + 4)
        s.solid(m, BRASS if level else RUST, tones=(1, 2, 3, 4), radius=3)
    for d in (-1, 1):                          # two brackets with a scroll
        m = s.limb([(38 + d * 4, 92), (38 + d * 14, 86), (38 + d * 18, 76), (38 + d * 13, 70)], 1.8, 1.3)
        s.solid(m, RUST, tones=(1, 2, 3, 4), radius=3)
    glass = s.poly([(20, 26), (56, 26), (60, 46), (54, 66), (22, 66), (16, 46)])
    s.put(R.dilate(glass) & ~glass, INK)
    if level:
        s.put(glass, EMBER[2])
        r = (20, 21, 19)[f % 3]
        s.put(s.ell(38, 50, r, r) & glass, EMBER[3])
        h = (30, 32, 29)[f % 3]
        w = (0, 1, -1)[f % 3]
        s.put(s.blob([(27, 62), (29, 50), (38 + w * 2, 66 - h), (46, 50), (49, 62), (38, 66)]) & glass, EMBER[4])
        s.put(s.blob([(31, 63), (33, 54), (38 + w, 66 - h * 0.62), (43, 54), (45, 63), (38, 66)]) & glass, EMBER[5])
    else:
        s.put(glass, GLASS[1])
        s.put(s.poly([(44, 26), (52, 26), (36, 66), (28, 66)]) & glass, GLASS[2])
        s.put(s.line((22, 30), (27, 37), (25, 44), (30, 50)), GLASS[3])
        s.put(s.line((27, 37), (33, 39)), GLASS[3])
        s.put(s.rect(37, 54, 38, 65), GLASS[0])
    for x0, xm, x1, t in ((20, 16, 22, 2), (31, 29, 32, 2), (45, 47, 44, 3), (56, 60, 54, 4)):
        m = s.line((x0, 26), (xm, 46), (x1, 66))
        m |= R.shift(m, 1 if x0 < 38 else -1, 0)
        s.put(m, (BRASS if level else RUST)[t])
    m = s.poly([(14, 64), (62, 64), (56, 71), (20, 71)])
    s.solid(m, BRASS if level else RUST, tones=(1, 2, 3, 4), radius=4)
    roof = s.blob([(10, 27), (14, 22), (26, 17), (32, 8), (38, 5), (44, 8), (50, 17), (62, 22), (66, 27), (38, 28)])
    s.solid(roof, BRASS if level else RUST, tones=(1, 2, 3, 4), radius=10, cuts=(0.28, 0.6, 0.9))
    _ring(s, s.rect(36, 1, 39, 5), (BRASS if level else RUST)[4])
    return s


# --- the dark ------------------------------------------------------------------------------------------------------------
def wisp(k=0, f=0):
    """The edge of the dark: a hand of it that reaches inwards (to the right). k: which shape; f: it curls. 48x40, anchor left middle."""
    s = K.Spr(52, 44)
    u = (0, 1, 2, 1)[f % 4]
    shapes = (
        [((2, 20), (16, 12 - u), (30, 16 + u), (44, 10 + u * 2)), ((2, 24), (18, 26 + u), (34, 30 - u), (42, 35 - u * 2)), ((2, 22), (20, 20), (36, 23 + u))],
        [((2, 18), (14, 20 + u), (28, 12), (46, 18 - u * 2)), ((2, 26), (16, 32 - u), (30, 27 + u), (38, 36))],
        [((2, 22), (18, 14 + u), (32, 22 - u), (48, 21 + u)), ((2, 17), (14, 8), (26, 6 + u)), ((2, 27), (14, 34), (27, 37 - u))],
    )[k % 3]
    root = s.blob([(-4, 4), (8, 9), (14, 16), (16, 22), (14, 29), (8, 35), (-4, 40)])
    mass = root.copy()
    for p in shapes:
        mass |= s.limb(K.spline(p, closed=False, steps=6), 6.2, 1.1)
    s.put(mass, DARK[2])
    edge = mass & ~R.erode(mass)
    s.put(edge & (R.grid(52, 44)[0] > 6), DARK[4])
    s.put(root & R.erode(mass), DARK[1])
    tips = [p[-1] for p in shapes]
    for x, y in tips:                          # where the light meets it, it smokes violet
        s.put(s.ell(x, y, 2.4, 2.0) & mass, DARK[5])
    return s


def eyes(f=0):
    """Something looks out of it."""
    s = K.Spr(18, 10)
    if f == 2:
        s.put(s.rect(3, 5, 5, 5) | s.rect(11, 5, 13, 5), DARK[5])
        return s
    h = (1, 0)[f % 2]
    for x in (3, 11):
        m = s.rect(x, 4 - h, x + 2, 6)
        s.put(m, K.hx("c9b8f0"))
        s.put(s.rect(x + 1 + h, 5 - h, x + 1 + h, 5), DARK[0])
    return s


def door(k=0, f=0):
    """The door of dark at the Three Lamps: a curtain, 44x112. k: 0 whole, 1 thin, 2 torn."""
    s = K.Spr(52, 120)
    gx, gy = R.grid(52, 120)
    m = R.empty(52, 120)
    for i in range(5 - k):
        x = 8 + i * (9 + k * 3)
        u = (0, 1, 2, 1)[(f + i) % 4]
        bot = 118 if k == 0 else 96 - i * 9 if k == 1 else 60 - i * 12
        m |= s.limb(K.spline([(x, -4), (x + 4 - u, 30), (x - 3 + u, 62 if bot > 62 else bot * 0.6), (x + 2 - u, bot)], closed=False, steps=8), 7 - k * 1.5, 4 - k)
    s.put(m, DARK[2])
    s.put(m & ~R.erode(m), DARK[4])
    s.put(R.erode(R.erode(R.erode(m))), DARK[1])
    return s


FRAMES = {
    "cask": (lambda: [(f"full_{f}", cask("full", f)) for f in range(3)] + [(f"empty_{f}", cask("empty", f)) for f in range(3)], (18, 43)),
    "can": (lambda: [(str(f), can(f)) for f in range(3)], (9, 23)),
    "plank": (lambda: [("plank", plank())], (23, 7)),
    "pile": (lambda: [("full", pile()), ("empty", pile("empty"))], (24, 23)),
    "laid": (lambda: [(str(k), laid(k)) for k in range(3)], (46, 4)),
    "winch": (lambda: [("idle", winch())] + [(f"turn_{f}", winch("turn", f)) for f in range(4)] + [("home", winch("home"))], (24, 47)),
    "shutter": (lambda: [(f"open_{f}", shutter(0, f)) for f in range(4)] + [(f"half_{f}", shutter(1, f)) for f in range(3)] + [("shut", shutter(2))], (22, 75)),
    "waylamp": (lambda: [("dead", waylamp())] + [(f"lit_{f}", waylamp(1, f)) for f in range(3)], (14, 65)),
    "grille": (lambda: [("grille", grille())], (18, 94)),
    "jamb": (lambda: [("jamb", jamb())], (12, 114)),
    "cage": (lambda: [("cage", cage())], (72, 14)),
    "chain": (lambda: [("chain", chain())], (4, 0)),
    "end_lamp": (lambda: [("dead", end_lamp())] + [(f"lit_{f}", end_lamp(1, f)) for f in range(3)], (38, 153)),
    "wisp": (lambda: [(f"{k}_{f}", wisp(k, f)) for k in range(3) for f in range(4)], (2, 22)),
    "eyes": (lambda: [(str(f), eyes(f)) for f in range(3)], (9, 5)),
    "door": (lambda: [(f"{k}_{f}", door(k, f)) for k in range(3) for f in range(4)], (26, 119)),
}
