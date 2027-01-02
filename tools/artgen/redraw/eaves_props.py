"""Props of the Eaves (docs/EAVES.md): the ledge that light makes of dust, the wakelamp, and what was put away up here.

`dust_ledge` is drawn by the engine, a cell for every cell of a ledge; its four columns are not frames but parts: left
end, middle, right end, single. Its stages are told apart by outline alone. The things that hang (`hung_coat`,
`clock_weight`, `great_rope`, `pendulum`, `cobweb_corner`) go into the air cell under a ceiling, the top of the sheet is the top of
that cell (anchor y 16, like `plumb_line`). What hangs on a wall (`stopped_clock`, `slatted_hatch`, `nailed_note`) has its
anchor at the foot. Scenery stays in the middle tones of its ramps; only the wakelamp and the ledge are bright.
"""
from __future__ import annotations

import artkit as K
import raster as R
from artkit import INK, Spr, hx
from redraw.eaves_kit import BONE, DAY, DUST, LINEN, TICK, TIN, WALNUT, add, button, end_grain, fold, part
from redraw.ruins_props import calm

T = 16
PK = {"K": INK, **dict(zip("012345", WALNUT)), **dict(zip("abcdef", DUST)), **dict(zip("ghijkl", LINEN)), **dict(zip("mnopqr", TIN)),
      **dict(zip("ABCDEF", TICK)), **dict(zip("uvwxyz", DAY)), **dict(zip("UVWXYZ", BONE))}


def edge(m, dx, dy):
    """The pixels of a mask whose neighbour in direction (dx, dy) lies outside it."""
    return m & ~R.shift(m, -dx, -dy)


# --- the dust ledge ----------------------------------------------------------------------------
# Depth of the ledge per column of a middle cell, one row a stage: whole, then four steps of falling apart.
SOLID = (7, 8, 9, 10, 10, 10, 9, 9, 8, 7, 7, 8, 8, 8, 7, 7)
STAGE = ((5, 5, 8, 8, 4, 4, 7, 9, 9, 5, 5, 3, 7, 7, 6, 5),
         (6, 6, 5, 0, 0, 4, 7, 7, 4, 4, 0, 0, 5, 5, 3, 6),
         (4, 4, 0, 0, 0, 0, 3, 5, 5, 3, 0, 0, 0, 0, 3, 4),
         (0, 2, 2, 0, 0, 0, 0, 0, 3, 3, 0, 0, 0, 0, 0, 0))
# Grains on their way down: (x, y, size) per stage.
FALLEN = (((4, 11, 2), (12, 11, 2)),
          ((3, 9, 2), (10, 11, 2), (14, 8, 2)),
          ((4, 6, 2), (11, 8, 2), (2, 11, 2), (8, 13, 2)),
          ((5, 5, 2), (12, 4, 2), (1, 9, 2), (9, 10, 2), (13, 13, 2)))
GONE = (0, 2, 4, 7)                     # how much an open end has lost by then


def dust_ledge(row, piece):
    left, right = piece in (0, 3), piece in (2, 3)
    s = Spr(T)
    if row == "unlit":
        # only a row of dots where the top would be, a few where the belly was; each has a dark foot, so it reads on any ground
        for x in range(1, 16, 4):
            s.put(s.rect(x, 1, x + 1, 1), (*DUST[0][:3], 170))
            s.put(s.rect(x, 0, x + 1, 0), (*DUST[5][:3], 215))
        for x, y in ((3, 7), (11, 8)):
            s.put(s.rect(x, y, x + 1, y), (*DUST[4][:3], 150))
            s.put(s.rect(x, y + 1, x + 1, y + 1), (*DUST[0][:3], 110))
        for on, x in ((left, 0), (right, 15)):
            if on:                      # a corner closes the outline
                s.put(s.rect(x, 0, x, 3), (*DUST[5][:3], 215))
        return s
    k = -1 if row == "solid" else int(row[-1]) - 1
    depth = list(SOLID if k < 0 else STAGE[k])
    lost = 0 if k < 0 else GONE[k]
    for on, order in ((left, range(16)), (right, range(15, -1, -1))):
        if on:
            for i, x in enumerate(order):
                if i < lost:
                    depth[x] = 0
                else:                   # the end is round
                    depth[x] = min(depth[x], (3, 5, 7, 8)[min(i - lost, 3)] + (i - lost > 3) * 9)
    m = R.empty(T, T)
    for x, d in enumerate(depth):
        m[:d, x] = True
    for on, x in ((left, lost), (right, 15 - lost)):
        if on and k < 0:
            m[0, x] = False
    if k < 0:                           # a soft shade under it
        for x, d in enumerate(depth):
            if not (left and x < 2 or right and x > 13):
                s.put(s.rect(x, d + 1, x, d + 3), (*DUST[0][:3], 90))
    s.put(R.shift(m, 0, 1) & ~m, DUST[0])
    if left or right or k > 0:
        s.put((R.shift(m, 1, 0) | R.shift(m, -1, 0)) & ~m & ~s.rect(0, 0, 15, 0), DUST[0])
    s.put(m, DUST[4])
    s.put(m & s.rect(0, 5, 15, 15), DUST[3])
    for x, d in enumerate(depth):
        if d > 3:
            s.put(s.rect(x, d - 2, x, d - 1), DUST[2])
    s.put(m & s.rect(0, 0, 15, 0 if k > 1 else 1), DUST[5])
    s.put(m & s.rect(0, 0, 15, 0), hx("fffdf2") if k < 0 else DUST[5])
    if k < 0:                           # rolls of fluff on its face
        for x, y in ((3, 5), (10, 6)):
            s.put(s.rect(x, y, x + 3, y), DUST[4])
            s.put(s.rect(x + 1, y + 1, x + 4, y + 1), DUST[2])
    else:
        for x, y, n in FALLEN[k]:
            if left and x < lost - 3 or right and x > 18 - lost:
                continue
            s.put(s.rect(x, y, x + n - 1, y + n - 1), DUST[4 if n > 1 else 3])
            if n > 1:
                s.put(s.rect(x, y + n, x + n - 1, y + n) & ~s.alpha, DUST[0])
    return s


# --- the wakelamp ------------------------------------------------------------------------------
HOOD_LIT = {"L": DAY[3], "M": DAY[2], "N": hx("a98a6c")}


def wakelamp(row, f=0):
    """A stub of candle on a tall tin stick, a bent tin hood behind it. cold: a black wick; lit: a full upright
    flame and a gilded hood; gutter: the flame ducks and smokes, a string of smoke goes up; capped: a snuffer over it."""
    s = Spr(24, 40)
    lit, dying = row == "lit", row == "gutter"
    # foot and stick
    s.stamp(["....KKKK....",
             "....KoqK....",
             "...KKKKKK...",
             "...KopqqK...",
             "...KKKKKK...",
             "....KopK....",
             "....KopK....",
             "....KoqK....",
             "...KKKKKK...",
             "..KnooppqK..",
             ".KnnooppqqK.",
             "KmnnnooooppK",
             "KKKKKKKKKKKK"], 6, 27, PK)
    # the hood: a scallop of tin, its hollow to us
    outer = s.blob([(3.4, 22), (3, 12), (6, 5), (12, 2), (18, 5), (21, 12), (20.6, 22)])
    add(s, outer)
    s.put(outer, TIN[2])
    s.put(outer & s.rect(12, 0, 23, 23), TIN[3])
    s.put(edge(outer, 0, -1) & s.rect(8, 0, 23, 12), TIN[4])
    hollow = s.blob([(6, 23), (5.6, 13), (8, 7.4), (12, 5), (16, 7.4), (18.4, 13), (18, 23)])
    s.put(hollow, TIN[1])
    if lit:
        s.put(hollow, HOOD_LIT["N"])
        s.put(s.ell(12, 15, 5.6 + (f % 2) * 0.4, 8) & hollow, HOOD_LIT["M"])
        s.put(edge(outer, 0, -1), DAY[2])
    elif dying:
        s.put(s.ell(12, 18, 4.6, 4.6) & hollow, hx("6b5a5e"))
    for x in (9, 15):                   # its flutes
        s.put(s.line((x, 8), (x + (x - 12) // 2, 21)) & hollow, TIN[2] if not lit else hx("8e705f"))
    # the dish and its ring
    s.stamp(["KKKKKKKKKKKKKKKKKKKK",
             "KppppppppqqqqqqqqqqK",
             "KKnnnooooooooopppKKK",
             "..KKKKKKKKKKKKKKKK.."], 1, 23, PK)
    s.stamp([".KKK.", "KpqqK", "KpKqK", "KopqK", ".KKK."], 19, 24, PK)
    # the stub
    s.stamp([".KKKKKK.",
             "KWXXYYZK",
             "KWXXYYYK",
             "KWWXXYYK",
             "KWXXXYYK",
             "KVWWWXXK"] if row != "gutter" else
            [".KKKKKK.",
             "KWXXYYZK",
             "KWXYXYYK",
             "KWXYXXYK",
             "KWXYXYYK",
             "KVWYYXXK"], 8, 18, PK)
    if row == "cold":
        s.put(s.rect(12, 15, 12, 17), INK)
        s.put(s.rect(11, 15, 11, 15), INK)
    elif lit:
        d = (0, 1, 0, -1)[f]
        h = (0, 1, 1, 0)[f]
        for tone, w, top in ((DAY[2], 3.8, 5.6 - h), (DAY[3], 3.0, 7.4 - h), (DAY[5], 1.9, 10.4 - h)):
            m = s.blob([(12 - w * 0.5, 18.4), (12 - w, 15.6), (12 - w * 0.55 + d * 0.3, 11.6), (12 + d, top), (12 + w * 0.55 + d * 0.5, 11.6), (12 + w, 15.6), (12 + w * 0.5, 18.4)])
            s.put(m, tone)
        s.put(s.rect(12, 17, 12, 17), hx("b0785a"))
    elif dying:
        d = (-1, 0, 1, 0)[f]
        s.stamp([["..xx", ".xzx", "xzx."], [".xx.", ".xzx", ".zz."], ["xx..", "xzx.", ".xzx"], [".x..", ".zx.", ".xx."]][f], 10, 15, PK)
        for i in range(9):              # a thread of smoke
            x = 12 + int(round(1.3 * K.sin(i * 0.55 + f * 1.57)))
            s.put(s.rect(x, 14 - i, x + (i < 5), 14 - i), DUST[3 if i < 5 else 2])
    else:                               # somebody's cone sits on it
        cone = s.poly([(12, 6.6), (18.6, 21), (5.4, 21)])
        add(s, cone)
        s.put(cone, TIN[2])
        s.put(cone & s.poly([(12, 6), (19, 21.6), (12.6, 21.6)]), TIN[3])
        s.put(cone & s.poly([(13, 8), (18.6, 21.6), (16, 21.6)]), TIN[4])
        s.stamp([".KKK.", "KpqqK", "KqKqK", ".KKK."], 10, 2, PK)
        s.stamp(["KKKKKKKKKKKKKKKK", "KooopppppppqqqqK", "KKKKKKKKKKKKKKKK"], 4, 20, PK)
    return s


# --- under sheets ------------------------------------------------------------------------------
def draped(s, m, folds=(), depth=5, tones=(1, 2, 3, 4)):
    """A thing under a dust sheet: flat body, one broad light plane to the upper right, a shaded left flank, folds."""
    add(s, m, LINEN[0])
    a, b, c, d = (LINEN[t] for t in tones)
    s.put(m, c)
    s.put(m & ~R.shift(m, depth, 0), b)
    s.put(m & ~R.shift(m, -depth, depth), d)
    for pts, w in folds:
        q = [(x, y) for x, y in K.spline(pts, closed=False, steps=6)]
        crease = s.limb(q, w, max(0.5, w * 0.35)) & m
        s.put(R.shift(crease, 1, 0) & ~crease & m, d)
        s.put(crease, b if w < 1 else a)
    rim = edge(m, 0, -1) & s.rect(s.w // 3, 0, s.w, s.h)
    s.put(rim, LINEN[5])


def bows(xs, y, sag=2):
    """A hem from corner to corner, right to left."""
    out = []
    for a, b in zip(xs, xs[1:]):
        out += [(a + (b - a) * t, y - sag * 4 * t * (1 - t)) for t in (0, 0.25, 0.5, 0.75)]
    return [*out, (xs[-1], y)][::-1]


def feet(s, xs, y=62):
    for x in xs:                        # turned feet, castors under them
        s.stamp(["K222K", "K133K", ".KpK.", ".KKK."], x, y - 3, PK)


def sheeted_armchair(_f=0):
    """The good chair, asleep. A strip of hyacinth ticking shows where the sheet rides up."""
    s = Spr(64)
    feet(s, (6, 53))
    s.put(s.rect(5, 52, 58, 58), INK)
    s.put(s.rect(6, 52, 57, 57), LINEN[3])
    for x in range(8, 58, 4):
        s.put(s.rect(x, 52, x, 57), TICK[2])
    m = s.poly(K.spline([(4, 57), (3, 38), (6, 31), (13, 29), (13.6, 14), (18, 5), (30, 2.4), (44, 4), (50, 12), (51, 29), (57, 31), (60.6, 38), (61, 56)], closed=False, steps=6)
               + bows([4, 19, 33, 46, 61], 57, 4)[1:-1])
    draped(s, m, [([(14, 30), (17, 40), (14, 56)], 1.3), ([(50, 30), (46, 41), (49, 56)], 1.3), ([(21, 8), (19, 20), (23, 32)], 0.8), ([(43, 8), (45, 20), (42, 32)], 0.8),
                  ([(27, 44), (25, 55)], 0.7), ([(38, 44), (40, 54)], 0.7), ([(8, 36), (7, 48), (9, 56)], 0.6)])
    seat = s.blob([(17, 37), (24, 33.6), (40, 33.4), (47, 36.6), (45, 41), (32, 43), (19, 41.4)])
    s.put(seat, LINEN[4])
    s.put(seat & ~R.shift(seat, 0, -3), LINEN[2])
    s.put(edge(seat, 0, 1), LINEN[1])
    s.put(s.blob([(22, 6), (30, 3.6), (42, 5), (40, 7), (30, 6.4)]) & m, DUST[5])
    return calm(s)


def sheeted_table(_f=0):
    """A dining table for twelve and what was left on it, one sheet over all: a tureen, a candlestick, a stack of plates."""
    s = Spr(96, 48)
    for x in (7, 84):
        m = s.poly([(x, 30), (x + 5, 30), (x + 4, 47), (x + 1, 47)])
        part(s, m, WALNUT, tones=(1, 2, 3), radius=2)
    m = s.poly([(3, 38), (4, 21), (7, 18.6), (20, 18), (22, 11), (27, 7), (30, 6), (32, 3), (35, 3), (37, 6), (43, 8), (48, 12), (50, 17.6), (56, 18), (58.6, 13), (60, 3.6),
                (63.6, 3.4), (66, 13), (69, 18), (73, 17), (74, 13), (84, 13), (85.6, 17.6), (90, 18.6), (92, 21), (93, 39), *bows([3, 22, 44, 70, 93], 39, 5)[1:-1]])
    draped(s, m, [([(8, 20), (11, 28), (9, 38)], 1.3), ([(88, 20), (85, 29), (87, 38)], 1.3), ([(24, 13), (20, 24), (23, 36)], 0.9), ([(47, 14), (50, 25), (45, 36)], 0.9),
                  ([(61, 7), (60, 20), (64, 34)], 0.8), ([(75, 16), (76, 28), (73, 36)], 0.8), ([(35, 20), (34, 34)], 0.6)], depth=4)
    for x0, x1 in ((8, 19), (50, 57), (68, 73)):        # the edge of the table under it
        s.put(s.rect(x0, 19, x1, 19) & m, LINEN[5])
        s.put(s.rect(x0, 21, x1, 21) & m, LINEN[2])
    return calm(s)


# --- standing things ---------------------------------------------------------------------------
def hat_stand(_f=0):
    s = Spr(32, 64)
    for pts in ([(16, 53), (10, 57), (5, 62)], [(16, 53), (22, 57), (27, 62)]):
        part(s, s.limb(pts, 1.7, 1.2), WALNUT, tones=(1, 2, 3), radius=1)
    pole = s.rect(15, 8, 17, 58)
    add(s, pole)
    s.put(pole, WALNUT[2])
    s.put(s.rect(17, 8, 17, 58), WALNUT[4])
    for y in (18, 34, 48):
        s.stamp(["KKKKKKK", "K23344K", "KKKKKKK"], 13, y, PK)
    knob = s.ell(16.5, 5.6, 3, 3)
    part(s, knob, WALNUT, tones=(2, 3, 4), radius=2)
    for pts in ([(16, 22), (9, 21), (5, 16), (6, 12)], [(17, 22), (24, 21), (28, 16), (27, 11)]):
        part(s, s.limb(pts, 1.2, 1.0), WALNUT, tones=(2, 3), radius=1)
    # one bowler, one scarf of ticking
    s.stamp(["...KKKKKK...",
             "..KnoooppK..",
             "..KnooppqK..",
             "..KBBBCCCK..",
             "KKKKKKKKKKKK",
             "KnnooooopppK",
             ".KKKKKKKKKK."], 20, 5, PK)
    scarf = s.poly([(3, 16), (7, 15), (8, 26), (7, 38), (2, 37), (3, 27)])
    add(s, scarf)
    s.put(scarf, LINEN[4])
    s.put(scarf & s.rect(0, 0, 3, 63), LINEN[2])
    for y in range(18, 37, 4):
        s.put(scarf & s.rect(0, y, 31, y), TICK[2])
    s.stamp(["jKkKj"], 2, 38, PK)
    return calm(s)


def loft_trunk(_f=0):
    """A steamer trunk with its corners knocked, dust on the lid, a label from somewhere with a sea."""
    s = Spr(48, 32)
    body = s.rect(3, 14, 44, 30)
    lid = s.poly([(2, 15), (2, 8), (5, 5), (42, 5), (45, 8), (45, 15)])
    for m in (body, lid):
        add(s, m, WALNUT[0])
    s.put(body, WALNUT[2])
    s.put(s.rect(3, 28, 44, 30), WALNUT[1])
    s.put(lid, WALNUT[3])
    s.put(lid & s.rect(0, 12, 47, 15), WALNUT[2])
    s.put(s.rect(3, 16, 44, 16), INK)
    for x in (9, 35):                   # straps
        s.put(s.rect(x, 5, x + 3, 30), TIN[1])
        s.put(s.rect(x + 3, 5, x + 3, 30), TIN[3])
        s.put(s.rect(x - 1, 5, x - 1, 30) | s.rect(x + 4, 5, x + 4, 30), WALNUT[0])
    s.stamp(["KKKKKKKK", "KoppppqK", "KopKKpqK", "KopKKpqK", ".KooppK.", "..KKKK.."], 20, 13, PK)
    s.stamp(["kkkkkk", "kCBBkk", "kDCBCk", "kDDDDk"], 14, 21, PK)
    for x, y in ((3, 27), (41, 27), (3, 9), (41, 9)):
        s.put(s.rect(x, y, x + 3, y + 3) & s.alpha, TIN[2])
    for x, h in enumerate((0, 0, 0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 3, 2, 2, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4, 3, 3, 2, 2, 1, 1, 0)):
        if h:
            s.put(s.rect(x, 5 - h + 1, x, 5), DUST[3])
            s.put(s.rect(x, 5 - h + 1, x, 5 - h + 1), DUST[4])
    s.put(R.dilate(s.alpha) & ~s.alpha & s.rect(0, 0, 47, 5), INK)
    s.put(s.rect(3, 31, 44, 31), INK)
    return calm(s)


def book_stack(_f=0):
    """Nine books on their sides and one that leans; every spine the colour dust leaves."""
    s = Spr(32)
    y = 30
    for x0, x1, h, r, band in ((3, 24, 5, WALNUT, 1), (5, 26, 4, TICK, 0), (4, 22, 4, LINEN, 1), (6, 25, 5, TIN, 0), (7, 24, 4, WALNUT, 0)):
        m = s.rect(x0, y - h + 1, x1, y)
        add(s, m)
        t = 2
        s.put(m, r[t])
        s.put(s.rect(x0, y - h + 1, x1, y - h + 1), r[t + 1])
        s.put(s.rect(x0, y, x1, y), r[t - 1])
        s.put(s.rect(x1 - 1, y - h + 2, x1, y - 1), BONE[3])            # the pages at the fore edge
        if band:
            s.put(s.rect(x0 + 4, y - h + 1, x0 + 4, y) | s.rect(x1 - 6, y - h + 1, x1 - 6, y), r[4])
        y -= h + 1
    lean = s.poly([(24, 31), (28.4, 11), (31, 11.8), (28, 31)])
    part(s, lean & s.rect(0, 0, 30, 30), WALNUT, tones=(2, 3), radius=1)
    s.stamp(["..dddeee....", ".cddddddddd."], 9, y - 1, PK)
    s.put(R.dilate(s.alpha) & ~s.alpha & s.rect(0, 0, 31, 6), INK)
    return calm(s)


def loft_ladder(_f=0):
    """Leans on whatever is behind it, to the left. One rung is mended with cord, one is gone."""
    s = Spr(32, 96)
    at = lambda y: 4 + (y - 2) * 9 / 92
    for y in range(9, 90, 9):
        if y == 54:
            continue
        x = at(y)
        r = s.rect(int(x) + 1, y, int(x) + 17, y + 1)
        add(s, r)
        s.put(r, WALNUT[2])
        s.put(s.rect(int(x) + 1, y, int(x) + 17, y), WALNUT[4])
    for o, tones in ((0, (1, 2)), (15, (2, 3))):
        m = s.poly([(at(2) + o, 2), (at(2) + o + 3.4, 2), (at(94) + o + 3.4, 95), (at(94) + o, 95)])
        add(s, m)
        s.put(m, WALNUT[tones[0] + 1])
        s.put(edge(m, 1, 0), WALNUT[tones[1] + 1])
        s.put(edge(m, -1, 0), WALNUT[tones[0]])
    x = int(at(72))
    s.stamp(["KKKK", "KjkK", "KikK", "KjkK", "KKKK"], x + 14, 70, PK)
    s.stamp(["KKKKK", "K23K.", "KKK.."], int(at(54)) + 3, 54, PK)
    return calm(s)


def great_reel(_f=0):
    """A cotton reel as tall as two people, half its hyacinth thread gone; the end trails over the foot."""
    s = Spr(48, 64)
    core = s.rect(14, 12, 33, 53)
    add(s, core)
    s.put(core, WALNUT[2])
    s.put(s.rect(28, 12, 33, 53), WALNUT[3])
    thread = s.poly([(10, 24), (12, 21), (36, 21), (38, 24), (38, 50), (36, 53), (12, 53), (10, 50)])
    add(s, thread)
    s.put(thread, TICK[2])
    s.put(thread & s.rect(0, 0, 16, 63), TICK[1])
    s.put(thread & s.rect(29, 0, 47, 63), TICK[3])
    for i, y in enumerate(range(23, 53, 3)):
        s.put(thread & (s.rect(0, y, 23, y) | s.rect(24, y + 1, 47, y + 1)), TICK[1 if i % 4 else 0])
    s.put(thread & s.rect(30, 26, 34, 27), TICK[4])
    for y0, y1, tops in ((1, 12, True), (52, 62, False)):
        cone = s.poly([(3, y0), (44, y0), (44, y0 + 5), (34, y1), (13, y1), (3, y0 + 5)]) if tops else \
            s.poly([(13, y0), (34, y0), (44, y1 - 5), (44, y1), (3, y1), (3, y1 - 5)])
        add(s, cone, WALNUT[0])
        s.put(cone, WALNUT[3])
        s.put(cone & s.rect(0, 0, 13, 63), WALNUT[2])
        s.put(cone & s.rect(34, 0, 47, 63), WALNUT[4])
        s.put(cone & (s.rect(0, y0 + 5, 47, y0 + 5) if tops else s.rect(0, y1 - 5, 47, y1 - 5)), WALNUT[1])
    s.put(s.rect(5, 1, 42, 1), DUST[3])
    s.put(s.rect(10, 0, 36, 0), DUST[4])
    tail = s.line((38, 48), (42, 53), (43, 58), (46, 61), (47, 62))
    s.put(R.dilate(tail) & ~tail, INK)
    s.put(tail, TICK[4])
    s.put(s.rect(3, 63, 44, 63), INK)
    return calm(s)


def button_pile(_f=0):
    """Buttons as big as plates, spilt and never picked up."""
    s = Spr(32, 16)
    for x, y, z, r in ((1, 9, 7, TIN), (8, 10, 5, BONE), (20, 9, 7, WALNUT), (26, 11, 5, BONE), (12, 8, 7, BONE), (6, 4, 7, WALNUT), (17, 4, 7, BONE)):
        button(s, x, min(y, 15 - z), z, r, outline=INK)
    s.put(s.rect(17, 8, 17, 9) | s.rect(18, 9, 18, 9), TICK[3])
    s.put(s.rect(1, 15, 30, 15), INK)
    return s


def linen_pile(_f=0):
    """Six sheets folded square, tied up with thread, a sprig of something dry under the knot."""
    s = Spr(32)
    y = 30
    for i, (x0, x1, h) in enumerate(((2, 29, 5), (3, 28, 4), (2, 28, 5), (4, 29, 4), (3, 27, 4))):
        m = s.rect(x0, y - h + 1, x1, y) & ~s.px((x1, y - h + 1), (x1, y), (x0, y - h + 1))
        add(s, m, LINEN[0])
        s.put(m, LINEN[3])
        s.put(m & s.rect(0, y - h + 1, 31, y - h + 1), LINEN[4])
        s.put(m & s.rect(0, y, 31, y), LINEN[2])
        s.put(m & s.rect(0, 0, x0 + 3, 31), LINEN[2])
        if i in (1, 3):
            s.put(m & s.rect(0, y - 1, 31, y - 1), TICK[2])
        else:
            s.put(s.rect(x0 + 6, y - 1, x1 - 5, y - 1) & m, LINEN[2])
        y -= h
        s.put(s.rect(x0 + 1, y + 1, x1 - 1, y + 1) & ~s.rect(0, 0, 2, 31), LINEN[4])
    top = y + 1
    s.put(s.rect(15, top, 16, 30), TICK[1])
    s.put(s.rect(16, top, 16, 30), TICK[3])
    s.stamp([".CC..CC.", "C..DD..C", "C.DCCD.C", ".CC..CC."], 12, top - 4, PK)
    s.put(R.dilate(s.alpha) & ~s.alpha & s.rect(0, 0, 31, top), INK)
    s.put(s.rect(3, 31, 28, 31), INK)
    return calm(s)


def jar_of_buttons(_f=0):
    s = Spr(16, 24)
    jar = s.blob([(2, 11), (3.6, 7), (12.4, 7), (14, 11), (14, 21), (12.6, 23), (3.4, 23), (2, 21)])
    add(s, jar)
    s.put(jar, hx("8f8592"))
    s.put(jar & s.rect(0, 11, 15, 23), hx("6b6072"))
    for x, y, r in ((3, 19, BONE), (7, 19, TICK), (10, 18, BONE), (3, 15, WALNUT), (6, 15, BONE), (10, 14, TIN), (5, 12, TICK), (8, 11, BONE)):
        button(s, x, y, 4, r)
    s.put(edge(jar, 1, 0), LINEN[4])
    s.put(edge(jar, -1, 0), hx("5a5064"))
    s.put(s.rect(4, 9, 4, 16) & jar, LINEN[5])
    s.stamp(["..KKKKKKKK..", ".KkkkkkkklK.", ".KjBkBkBklK.", "KikBkBkBkjkK", ".KKKKKKKKKK."], 2, 3, PK)
    s.put(s.rect(3, 23, 12, 23), INK)
    return s


def broken_toy(_f=0):
    """A wooden duck to pull along: worn paint, a wheel off, its string still tied on."""
    s = Spr(32, 24)
    body = s.blob([(6, 11), (3, 6.6), (8, 8.4), (14, 9), (18, 8), (21, 11), (19.6, 16), (13, 18), (8, 16)])
    head = s.ell(21, 6, 4.4, 4.2)
    part(s, body, WALNUT, tones=(2, 3, 4), radius=4)
    part(s, head, WALNUT, tones=(3, 4), radius=3)
    s.put(body & head, WALNUT[3])
    s.stamp(["KKKK.", "WXYYK", "VWWK.", "KKK.."], 25, 5, PK)
    s.stamp(["KK", "KK"], 22, 4, PK)
    wing = s.blob([(7, 11), (12, 10), (17, 11), (15, 14.6), (10, 15)])
    s.put(wing, TICK[2])
    s.put(edge(wing, 0, -1), TICK[3])
    s.put(s.rect(18, 9, 23, 10) & (head | body), LINEN[3])
    board = s.poly([(4, 18), (24, 19), (24, 21), (4, 20)])
    add(s, board)
    s.put(board, WALNUT[2])
    s.put(edge(board, 0, -1), WALNUT[4])
    for x, y in ((6, 17), (24, 18)):    # one wheel still on it, one beside it
        wheel = s.ell(x + 2.5, y + 3, 2.6, 2.6)
        add(s, wheel)
        s.put(wheel, TIN[2])
        s.put(s.rect(x + 2, y + 2, x + 3, y + 3), TIN[4])
    string = s.line((25, 17), (28, 14), (30, 15), (30, 19))
    s.put(string & ~s.alpha, LINEN[3])
    return calm(s)


# --- on the wall -------------------------------------------------------------------------------
def stopped_clock(_f=0):
    """A round face in a walnut case with a little gable: nine o'clock, whatever you come for."""
    s = Spr(32, 48)
    gable = s.poly([(4, 13), (16, 2), (28, 13)])
    body = s.rect(5, 12, 26, 35)
    foot = s.poly([(7, 36), (25, 36), (21, 43), (16, 46), (11, 43)])
    for m, r in ((foot, (1, 2)), (body, (2, 3)), (gable, (2, 3))):
        add(s, m, WALNUT[0])
        s.put(m, WALNUT[r[0]])
        s.put(m & s.rect(17, 0, 31, 47), WALNUT[r[1]])
    s.put(s.line((5, 11), (15, 2)) | s.line((16, 2), (27, 12)), WALNUT[4])
    s.put(s.rect(5, 34, 26, 35), WALNUT[1])
    s.stamp([".k.", "kjk", ".k."], 15, 7, PK)
    face = s.ell(16, 23, 9, 9)
    s.put(R.dilate(face), WALNUT[0])
    s.put(face, BONE[3])
    s.put(face & ~s.ell(15.4, 23.8, 8.6, 8.4), BONE[4])
    s.put(face & ~s.ell(16.6, 22.4, 8.8, 8.8), BONE[2])
    for x, y in ((15, 15), (22, 22), (15, 30), (8, 22)):
        s.put(s.rect(x, y, x + 1, y + 1), WALNUT[0])
    for x, y in ((20, 16), (22, 19), (22, 26), (19, 29), (11, 29), (9, 26), (9, 19), (11, 16)):
        s.put(s.px((x, y)), BONE[1])
    s.put(s.rect(15, 17, 16, 23), INK)          # the long hand up, the short one to the left: nine
    s.put(s.rect(11, 22, 16, 23), INK)
    s.stamp(["KK", "KK"], 15, 22, {"K": TICK[1]})
    s.stamp(["K22K", "KppK", "KKKK"], 14, 38, PK)
    s.put(s.rect(9, 11, 14, 11), DUST[3])
    return calm(s)


def slatted_hatch(_f=0):
    """A vent in the gable: five slats, the morning between them."""
    s = Spr(48, 32)
    m = s.rect(2, 2, 45, 29)
    add(s, m)
    s.put(m, WALNUT[2])
    s.put(s.rect(2, 2, 45, 2) | s.rect(45, 2, 45, 29), WALNUT[4])
    s.put(s.rect(2, 28, 45, 29), WALNUT[1])
    s.put(s.rect(6, 6, 41, 25), INK)
    for i, y in enumerate(range(6, 25, 4)):
        s.put(s.rect(7, y, 40, y + 1), DAY[2 if i % 4 == 3 else 3])
        s.put(s.rect(7, y + 1, 40, y + 1), DAY[1 if i % 4 == 3 else 2])
        s.put(s.rect(7, y + 2, 40, y + 3), WALNUT[2])
        s.put(s.rect(7, y + 2, 40, y + 2), WALNUT[4])
    slip = s.poly([(8, 14), (30, 17), (30, 19), (8, 16)])       # one slat has dropped at its right end
    s.put(slip, WALNUT[3])
    s.put(s.rect(23, 6, 24, 25), WALNUT[2])
    s.put(s.rect(24, 6, 24, 25), WALNUT[3])
    for x, y in ((3, 4), (43, 4), (3, 26), (43, 26)):
        s.put(s.rect(x, y, x + 1, y + 1), TIN[3])
    return calm(s)


def nailed_note(_f=0):
    """A half sheet on a bent nail, two lines in blue ink and one underlined. The nail is much too big for it."""
    s = Spr(16)
    m = s.poly([(3, 3), (13, 4), (12.6, 13), (9, 14.4), (2.6, 13)])
    add(s, m)
    s.put(m, BONE[4])
    s.put(m & ~R.shift(m, 0, -2), BONE[2])
    s.put(edge(m, -1, 0), BONE[3])
    s.stamp(["AA.BBB.", ".......", "BBB.AA.", ".......", ".BBB...", ".DDDD.."], 4, 7, PK)
    s.stamp(["KKKK.", "KqrqK", ".KKqK", "..KpK", "...K."], 6, 1, PK)
    return s


# --- hanging things ----------------------------------------------------------------------------
def hung_coat(_f=0):
    """Somebody's long coat on a hook, the shape of the shoulders still in it."""
    s = Spr(32, 48)
    s.stamp([".KKKKKK.", ".KoppqK.", "..KKKK..", "...Kq K.", "..KpKqK.", "..KqqK..", "...KK..."], 12, 0, PK)
    m = s.poly(K.spline([(13, 7), (19, 7), (25, 11), (28, 19), (28, 32), (25.6, 34), (24, 30), (26, 44), (17, 46), (15, 45), (6, 44), (8, 29), (6.6, 34), (4, 32), (4, 19), (7, 11)], steps=4))
    add(s, m)
    s.put(m, TIN[2])
    s.put(m & s.rect(0, 0, 9, 47), TIN[1])
    s.put(m & s.poly([(18, 7), (26, 11), (28, 20), (24, 24), (22, 12)]), TIN[3])
    for pts in ([(9, 16), (8, 30)], [(24, 16), (24, 31)], [(16, 14), (16, 45)], [(12, 34), (11, 44)], [(21, 32), (22, 44)]):
        s.put(s.line(*pts) & m, TIN[0])
    s.put(s.poly([(12, 7), (20, 7), (16, 15)]) & m, TICK[2])
    s.put((s.line((12, 7), (16, 15)) | s.line((20, 7), (16, 15))) & m, TIN[4])
    for y in (19, 25):
        button(s, 18, y, 4)
    s.put(s.rect(18, 31, 21, 31), TICK[3])                                # where the third one was
    return calm(s)


def chain(s, x, y0, y1):
    for y in range(y0, y1 + 1):
        k = (y - y0) % 6
        s.put(s.rect(x - 2, y, x + 2, y) if k in (1, 2) else s.rect(x - 1, y, x + 1, y), INK)
        for dx, t in {0: ((0, 3),), 3: ((0, 3),), 1: ((-1, 2), (1, 4)), 2: ((-1, 2), (1, 4))}.get(k, ((0, 2),)):
            s.put(s.px((x + dx, y)), TIN[t])


def clock_weight(_f=0):
    """A clock's weight, as big as a barrel, on its chain."""
    s = Spr(16, 64)
    chain(s, 8, 0, 30)
    s.stamp(["...KKKKK...", "..KoppqqK..", "..KKKKKKK..", ".KnooppqqK.", "KnnoopppqqK", "KKKKKKKKKKK"], 3, 29, PK)
    body = s.rect(3, 35, 13, 58)
    add(s, body)
    s.put(body, TIN[2])
    s.put(s.rect(3, 35, 5, 58), TIN[1])
    s.put(s.rect(10, 35, 12, 58), TIN[3])
    s.put(s.rect(11, 36, 11, 50), TIN[4])
    for y in (38, 54):
        s.put(s.rect(3, y, 13, y), TIN[0])
        s.put(s.rect(3, y + 1, 13, y + 1), TIN[3])
    s.stamp(["mmmmm", "mqqqm", "mmmmm"], 5, 45, PK)                         # its number has worn off
    s.stamp([".KnooppqK.", "..KKKKKK.."], 3, 59, PK)
    return s


def great_rope(_f=0):
    """The Long Rope, as thick as a wrist down here: three strands laid to the right, one of them blue. Repeats every 48 px."""
    s = Spr(16, 48)
    s.put(s.rect(3, 0, 12, 47), INK)
    for y in range(48):
        for x in range(4, 12):
            k = (y + (x - 4)) % 16                      # where in the lay: three strands, a dark seam between two
            seam = k % 8 == 0
            r = TICK if k < 3 and k % 8 else LINEN
            t = 1 if seam else 2 if x in (4, 11) else 4 if x in (6, 7) and k % 8 in (3, 4) else 3
            s.rgba[y, x] = r[t]
    return s


def pendulum(_f=0):
    """A clock's pendulum at rest: a long rod, a dull disc with a face that has worn off."""
    s = Spr(32, 96)
    rod = s.rect(15, 0, 17, 70)
    s.put(s.rect(14, 0, 18, 70), INK)
    s.put(rod, WALNUT[2])
    s.put(s.rect(17, 0, 17, 70), WALNUT[4])
    for y in (10, 44):
        s.stamp(["KKKKKKK", "KoppqqK", "KKKKKKK"], 13, y, PK)
    disc = s.ell(16.5, 78, 12.6, 12.6)
    add(s, disc)
    s.solid(disc, TIN, tones=(1, 2, 3, 4), outline=None, radius=5)
    ring = s.ell(16.5, 78, 9, 9) & ~s.ell(16.5, 78, 8, 8)
    s.put(ring, TIN[1])
    s.put(R.shift(ring, 0, 1) & ~ring & s.ell(16.5, 78, 8, 8), TIN[4])
    s.stamp(["..q..", ".qpq.", "q...q", ".qpq.", "..q.."], 14, 75, PK)
    s.stamp(["KpqK", "KoqK", ".KK."], 15, 90, PK)
    return calm(s)


def cobweb_corner(_f=0):
    """Fills the upper left corner of a room: seven stays, sagging rounds, dust in the thick of it. Flip it for the right one."""
    s = Spr(48)
    ends = [(46, 1), (44, 13), (37, 25), (28, 34), (14, 43), (1, 46)]
    a, b = DUST[3], DUST[2]
    for e in ends:
        s.put(s.line((0, 0), e), b)
    for k, t in enumerate((0.28, 0.46, 0.66, 0.88)):
        for i, (p, q) in enumerate(zip(ends, ends[1:])):
            if (k, i) in ((3, 1), (3, 3), (2, 4)):      # torn
                continue
            p, q = [(round(x * t), round(y * t)) for x, y in (p, q)]
            mid = (round((p[0] + q[0]) * 0.46), round((p[1] + q[1]) * 0.46))
            s.put(s.line(p, mid) | s.line(mid, q), a)
    s.put(s.poly([(0, 0), (11, 0), (6, 4), (3, 6), (0, 11)]), DUST[1])
    s.put(s.poly([(0, 0), (7, 0), (3, 3), (0, 7)]), DUST[2])
    s.stamp([".cc.", "cddc", "bcdc", ".bb."], 14, 13, PK)
    s.put(s.rect(28, 34, 28, 41), b)
    s.stamp(["cd", "bc"], 28, 42, PK)
    return s


# --- things that hurt --------------------------------------------------------------------------
def spikes_eaves(out):
    """`spikes` of the Eaves: two pins with bone heads and a bent nail, driven up through a lath. out: 0..1."""
    s = Spr(16)
    s.put(s.rect(0, 12, 15, 15), INK)
    s.put(s.rect(0, 13, 15, 14), WALNUT[2])
    s.put(s.rect(0, 13, 15, 13), WALNUT[4])
    for x in (3, 11):
        s.put(s.rect(x - 1, 12, x + 1, 13), INK)
    if out <= 0:
        return s
    live = out >= 0.6
    lo, mid, hi = (TIN[2], TIN[4], hx("fffdf4")) if live else (TIN[1], TIN[2], TIN[3])
    for x, h in ((3, 11), (11, 9), (7, 6)):
        top = 13 - int(round(h * out))
        m = s.poly([(x - 1.6, 13), (x + 0.5, top), (x + 2.6, 13)])
        s.put(R.dilate(m) & ~m & s.rect(0, 0, 15, 12), INK)
        s.put(m & s.rect(0, 0, 15, 12), mid)
        s.put(m & s.rect(0, 0, x - 1, 12), lo)
        s.put(s.rect(x + 1, top + 3, x + 1, 10) & m, hi)
        s.put(s.rect(x, top, x, top + 1), hi)
    return s


ONE = {"idle": (1, 1)}
HANGS = "hangs: place it in the air cell under the ceiling"
WALL = "hangs on the wall; anchor = the foot of its cell"
PARTS = {r: (4, 1) for r in ("unlit", "solid", "crumble_1", "crumble_2", "crumble_3", "crumble_4")}
ROWS = {
    # name: (cell, anchor, note, {row: (frames, fps)}, draw(row, f))
    "dust_ledge": ((16, 16), (8, 0), "a cell of the ledge that light makes of dust; anchor = walk surface centre. The four columns are parts, not frames: "
                   "left end, middle, right end, single. unlit: the dotted outline; crumble_1 to _4: the last 1.6 s; backwards they are the gathering",
                   PARTS, dust_ledge),
    "wakelamp": ((24, 40), (12, 39), "cold until a spark is near; flame at (12, 13), light colour f8e8ac",
                 {"cold": (1, 1), "lit": (4, 6), "gutter": (4, 8), "capped": (1, 1)}, wakelamp),
    "sheeted_armchair": ((64, 64), (32, 63), None, ONE, None),
    "sheeted_table": ((96, 48), (48, 47), None, ONE, None),
    "hat_stand": ((32, 64), (16, 63), None, ONE, None),
    "loft_trunk": ((48, 32), (24, 31), None, ONE, None),
    "book_stack": ((32, 32), (16, 31), None, ONE, None),
    "loft_ladder": ((32, 96), (16, 95), "scenery: it leans to the left and can't be climbed", ONE, None),
    "great_reel": ((48, 64), (24, 63), None, ONE, None),
    "button_pile": ((32, 16), (16, 15), None, ONE, None),
    "linen_pile": ((32, 32), (16, 31), None, ONE, None),
    "jar_of_buttons": ((16, 24), (8, 23), None, ONE, None),
    "broken_toy": ((32, 24), (16, 23), None, ONE, None),
    "stopped_clock": ((32, 48), (16, 47), WALL + ". It says nine", ONE, None),
    "slatted_hatch": ((48, 32), (24, 31), WALL + ". Daylight between the slats, light colour f8e8ac", ONE, None),
    "nailed_note": ((16, 16), (8, 15), WALL, ONE, None),
    "hung_coat": ((32, 48), (16, 16), HANGS, ONE, None),
    "clock_weight": ((16, 64), (8, 16), HANGS, ONE, None),
    "great_rope": ((16, 48), (8, 16), HANGS + "; repeats downwards every 48 px", ONE, None),
    "pendulum": ((32, 96), (16, 16), HANGS, ONE, None),
    "cobweb_corner": ((48, 48), (8, 16), HANGS + ", in its left corner; flip it for the right one", ONE, None),
    "spikes_eaves": ((16, 16), (8, 15), "`spikes` of the Eaves: same cell, rows and anchor", {"static": (1, 1), "retract_cycle": (6, 8)},
                     lambda row, f: spikes_eaves(1.0 if row == "static" else (1.0, 0.8, 0.4, 0.0, 0.0, 0.4)[f])),
}


def _sheet(name):
    _, _, _, rows, draw = ROWS[name]
    fn = draw or (lambda row, f: globals()[name](f))
    return lambda: {row: [fn(row, f) for f in range(n)] for row, (n, _) in rows.items()}


PROPS = {k: _sheet(k) for k in ROWS}
EDGE_OK = {"dust_ledge": ("top", "bottom", "left", "right"), "spikes_eaves": ("bottom", "left", "right"), "cobweb_corner": ("top", "left", "right", "bottom"),
           **dict.fromkeys(("hung_coat", "clock_weight", "pendulum"), ("top",)), "great_rope": ("top", "bottom"), "wakelamp": ("bottom", "left", "right"),
           **dict.fromkeys(("sheeted_armchair", "sheeted_table", "hat_stand", "loft_trunk", "book_stack", "loft_ladder", "great_reel", "button_pile", "linen_pile",
                            "jar_of_buttons", "broken_toy"), ("top", "bottom", "left", "right"))}
