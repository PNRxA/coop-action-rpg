"""What named gear does (docs/NAMED_GEAR.md), one sheet per thing. All of it is friendly: smooth, thin,
hollow in the middle, so nobody's wind-up is hidden. Lilac = an afterimage, straw and paper = feathers, tags and
slips, brass and lantern gold = bells, knockers and doors.

Areas reach their hit radius in the strongest frame with their bright edge and never promise more."""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import BONE, CRIMSON, EMBER, GOLD, INK, NAVY, STONE, TEAL, WOOD
from redraw import fx_kit as fx
from redraw.fx_ability_kit import (R, SMEAR, VEIL, curve, dot, entry, lit, petal, rim, stroke, sweep)

DUST = fx.DUST
LILAC = kit.ramp("251c46", "4a3c78", "7c69b0", "ae9ad6", "d8c8ee", "f8f0ff")       # the dusk's own light
PAPER = kit.ramp("33283c", "7e6c72", "b9a38c", "e2cfa8", "f1e4c2", "fbf6e2")
PEARL = kit.ramp("22243a", "586682", "94a8a8", "c6d6c8", "e2eada", "fbfff0")
COPPER = kit.ramp("3a1a30", "74322f", "b5533a", "e4894a", "fbc07a", "ffecc0")


def tones(ramp, first="0"):
    return {chr(ord(first) + i): c for i, c in enumerate(ramp)}


# --- the shade -------------------------------------------------------------------------------
def shade():
    """The doll itself in a long coat with a blade, as it looked a moment ago: four flat lilac tones, the light side
    bright, holes of nothing at the hem."""
    import doll_look                                       # late: it imports the doll, which imports this package
    look = {k: (v, None, 0) for k, v in dict(body=1, bottom=1, top=doll_look.number("top", "Lamplighter Longcoat"),
                                              hair=1, headgear=0, weapon=2).items() if v}
    out = []
    for r, c, name, i, sk in doll_look.FRAMES:
        if name != "idle":
            continue
        cell = doll_look.compose(look, r, c, sk)
        a = cell[..., 3] > 0
        lum = (cell[..., :3].astype(np.int64) * (299, 587, 114)).sum(axis=-1) // 1000
        s = kit.Spr(48)
        s.put(a, fx.a(LILAC[2], SMEAR))
        s.put(a & (lum > 48), fx.a(LILAC[3], SMEAR))
        s.put(a & (lum > 125), fx.a(LILAC[4], SMEAR))
        edge = lit(a, -1, 1) & a
        s.put(edge, LILAC[3])
        s.put(edge & (lum > 125), LILAC[5])
        Y = R.grid(48, 48)[1]                              # the feet thin out into two or three drifting bands
        for k in (0, 1):
            y = 45 - (i + k * 4) % 8
            s.rgba[y, :] = np.where(a[y, :, None] & (Y[y, :, None] > 38), 0, s.rgba[y, :])
        out.append(s)
    return out


def shade_cut(s, f):
    """A long flat crescent, thickest at its leading end."""
    path = curve((6, 5), (26, 3), (46, 8), (58, 19), (50, 29), (34, 35), steps=18)
    n = len(path)
    a, b, w = ((0, .62, 9), (.04, 1, 12), (.34, 1, 8), (.56, 1, 4), (.8, 1, 2))[f]
    p = path[int(n * a):int(n * b)]
    inner = [(x - 2.5, y + (17 - y) * .12) for x, y in p]
    if f < 3:
        s.put(stroke(s, inner, w, .66), fx.a(LILAC[2], VEIL))
    s.put(stroke(s, p, w * .62, .7), fx.a(LILAC[3], SMEAR) if f == 3 else LILAC[3])
    if f < 3:
        s.put(stroke(s, p[2:-1], w * .34, .7), LILAC[4])
    if f < 2:
        s.put(stroke(s, p[len(p) // 3:-2], w * .14, .7), LILAC[5])
    for x, y, t in (((50, 30, 2),), ((40, 35, 3), (55, 27, 3)), ((22, 5, 3), (43, 32, 4)), ((34, 6, 3), (46, 33, 3)), ((44, 10, 3), (38, 34, 2)))[f]:
        dot(s, x, y, LILAC[t])


# --- rings on the ground and in the air ------------------------------------------------------
COBBLES = ((".345.", "23445", "22334", ".122."), (".44.", "2345", "1233", ".12."), ("345", "234", ".2."))
COBBLE = tones(STONE)


def quake(s, f):
    """A low ring that runs out along the floor and throws the cobbles up behind it."""
    cx, cy = 56, 40
    r = (18, 36, 48, 48, 47, 46)[f]
    q = .34
    if f < 5:
        w = (7, 9, 8, 6, 3)[f]
        s.put(s.ell(cx, cy, r - 1, (r - 1) * q) & ~s.ell(cx, cy, r - 1 - w, (r - 1 - w) * q), fx.a(DUST[2], VEIL))
    arcs = ((8, 64), (76, 118), (126, 176), (188, 232), (244, 290), (302, 352))
    for k, (a0, a1) in enumerate(arcs):
        if f == 5 and k % 2:
            continue
        cut = (0, 0, 0, 4, 10, 18)[f]
        s.put(sweep(s, cx, cy, r, a0 + cut, a1 - cut, (4, 5, 5, 4, 3, 1)[f], .5, squash=q), DUST[3])
        if f < 4:
            s.put(sweep(s, cx, cy, r, a0 + cut + 6, a1 - cut - 6, 2, .5, squash=q), DUST[4])
    hop = ((0, 5), (5, 11), (9, 14), (7, 9), (1, 2), (0, 0))[f]
    for k, (deg, lag) in enumerate(((-168, 0), (-140, 1), (-28, 1), (-6, 0), (24, 1), (58, 0), (122, 0), (158, 1), (-95, 1), (-62, 0))):
        rr = r - 3 - 4 * lag
        x, y = cx + rr * kit.cos(np.radians(deg)), cy + rr * q * kit.sin(np.radians(deg))
        art = COBBLES[(k + (f > 3)) % 3]
        if f < 5:
            s.stamp(art, round(x - 2), round(y - 3 - hop[k % 2]), COBBLE)
        elif k % 2:
            dot(s, x, y - 1, DUST[2])
    for deg, d in ((-150, 6), (-110, 10), (-70, 9), (-25, 6)):       # puffs above the far edge
        if 1 <= f <= 4:
            x, y = cx + r * kit.cos(np.radians(deg)), cy + r * q * kit.sin(np.radians(deg)) - f * 3
            s.put(s.ell(x, y, *(2 * [(0, 4, 4.5, 3.5, 2)[f]])) & ~s.alpha, fx.a(DUST[3], SMEAR if f < 3 else VEIL))


def knock(s, f):
    """A brass ring and its answer, like a knocker on a door."""
    r = (12, 22, 26, 26, 25)[f]
    w = (4, 4, 3, 2, 1)[f]
    if f < 3:
        s.put(s.ell(32, 32, r - 1, r - 1) & ~s.ell(32, 32, r - 8, r - 8), fx.a(GOLD[2], VEIL))
    for a0, a1 in ((-80, 80), (100, 260)):
        cut = (0, 0, 4, 18, 44)[f]
        s.put(sweep(s, 32, 32, r, a0 + cut, a1 - cut, w, .5), GOLD[3])
        if f < 3:
            s.put(sweep(s, 32, 32, r, a0 + 14, a1 - 14, w * .5, .5), GOLD[4])
    if 0 < f < 4:
        rr = (0, 9, 16, 19)[f]
        for a0, a1 in ((-150, -30), (30, 150)):
            s.put(sweep(s, 32, 32, rr, a0, a1, 1.6, .5), COPPER[3])
    if f < 2:
        fx.glint(s, 32, 32, 3 - f)
    for k, deg in enumerate((-90, 0, 90, 180)):
        x, y = kit.polar(32, 32, (6, 14, 20, 23, 24)[f], deg + 45)
        dot(s, x - 1, y - 1, STONE[4 if f < 3 else 3], 2, 2)


MEND_BELL = ["...44...", "..3445..", "..3445..", ".334455.", ".334455.", "23344455", "33344555", "...22..."]


def mend(s, f):
    """Rung once: the sound is what warms."""
    c = 104
    r = (22, 50, 74, 90, 96, 96)[f]
    for k in range(8):
        a0, a1 = k * 45 - 90 + 3, k * 45 - 48
        if f == 5:
            s.put(sweep(s, c, c, r, a0 + 12, a1 - 12, 1.5, .5), fx.a(EMBER[4], SMEAR))
            continue
        w = (5, 6, 6, 5, 4)[f]
        s.put(sweep(s, c, c, r - 2, a0, a1, w * 2.2, .5), fx.a(EMBER[2], VEIL))
        s.put(sweep(s, c, c, r, a0, a1, w, .5), fx.a(EMBER[3], SMEAR))
        s.put(sweep(s, c, c, r, a0 + 2, a1 - 2, w * .45, .5), GOLD[4])
    if 0 < f < 5:                                          # the second, softer ring of the same stroke
        for k in range(6):
            s.put(sweep(s, c, c, r - 15, k * 60 + 6, k * 60 + 40, 2, .5), fx.a(GOLD[3], SMEAR))
    if f < 3:
        lean = (0, 1, -1)[f]
        s.stamp(MEND_BELL, c - 4 + lean, c - 4, tones(GOLD))
        for side in (-1, 1):
            a = 0 if side > 0 else 180
            s.put(sweep(s, c, c, 11 + f * 2, a - 34, a + 34, 2, .5), GOLD[4])
    for k, deg in enumerate((-110, -65, -20, 30, 75, 120, 165, 210)):
        if 1 <= f <= 4:
            x, y = kit.polar(c, c, r - 9, deg)
            fx.glint(s, x, y - f * 2, 2 if (k + f) % 3 == 0 else 1)


PLATES = ((-90, 50), (-38, 44), (14, 50), (66, 42), (118, 50), (172, 46), (222, 40))


def shell_burst(s, f):
    """Seven plates of a shell, whole for a moment, then pushed out all at once."""
    c = 64
    r = (20, 42, 56, 56, 55, 54)[f]
    for k, (deg, span) in enumerate(PLATES):
        half = span / 2 * (.96, .66, .54, .46, .34, .16)[f]
        w = (9, 11, 10, 7, 4, 2)[f]
        if f < 4:
            m = sweep(s, c, c, r, deg - half, deg + half, w, .5, power=.45)
            s.put(m, PEARL[2])
            s.put(sweep(s, c, c, r, deg - half, deg + half, w * .66, .5, power=.45), PEARL[3])
            s.put(sweep(s, c, c, r, deg - half + 1, deg + half - 1, 2, .5), PEARL[4])
            s.put(rim(m) & ~sweep(s, c, c, r, deg - half, deg + half, w * .8, .5, power=.45), PEARL[1])
            if f < 3:                                      # one growth line on each
                s.put(sweep(s, c, c, r - w * .55, deg - half * .7, deg + half * .7, 1, .5) & m, PEARL[2])
        else:
            s.put(sweep(s, c, c, r, deg - half, deg + half, w, .5), PEARL[3] if f == 4 else fx.a(PEARL[3], SMEAR))
        if 0 < f < 5:
            x, y = kit.polar(c, c, r - (6, 9, 13, 15, 17)[f], deg + span * .52)
            dot(s, x - 1, y - 1, TEAL[3 if f < 4 else 2], 2, 2 + (f < 3))
    if f < 2:
        s.put(rim(s.ell(c, c, 11 + f * 9, 11 + f * 9)), fx.a(TEAL[3], SMEAR))


def one_feather(s, cx, cy, deg, r0, r1, w, ramp, whole=True):
    m = petal(s, cx, cy, deg, r0, r1, w, curl=w * .3)
    s.put(m, ramp[3])
    s.put(lit(m, -1, 1) & m, ramp[4])
    if whole:
        a, b = kit.polar(cx, cy, r0 - 4, deg), kit.polar(cx, cy, r1 - 3, deg + 1)
        s.put(s.line(a, b), ramp[2])                       # the quill sticks out at the foot
        for t in (.45, .7):                                # two nicks in the vane
            x, y = kit.polar(cx, cy, r0 + (r1 - r0) * t, deg + 90 / max(r1, 1) * 3)
            s.rgba[s.rect(int(x), int(y), int(x), int(y)) & m] = 0


def feathers(s, f):
    """Every feather folded from the same newspaper; the farthest tips are the edge."""
    c = 72
    r = (24, 50, 64, 64, 63, 62)[f]
    for k in range(12):
        deg = k * 30 - 90 + (f * 2 if f > 2 else 0)
        long = k % 2 == 0
        out = r if long else r - 9
        ln = (16, 24, 22, 17, 11, 0)[f] * (1 if long else .8)
        if f == 5:
            if long:
                dot(s, *(v - 1 for v in kit.polar(c, c, out - 2, deg)), PAPER[3])
            continue
        one_feather(s, c, c, deg, out - ln, out, (6, 9, 9, 7, 4)[f], PAPER, f < 4)
    if f < 4:
        for k in range(6):
            a = k * 60 - 60
            s.put(sweep(s, c, c, r - 2, a - 9, a + 9, 1.5, .5), fx.a(PAPER[4], SMEAR))


# --- things that turn, float, wait -----------------------------------------------------------
GHOST = {"3": COPPER[2], "4": COPPER[3], "5": COPPER[4], "c": fx.a(WOOD[3], SMEAR), "d": fx.a(WOOD[4], SMEAR)}


def axe(s, f):
    from redraw.icons_named import trip                     # the same axe as in the bag
    turned = kit.Spr(16)
    turned.stamp(trip().split("\n"), 0, 0, GHOST)
    s.rgba[4:20, 4:20] = np.rot90(turned.rgba, -f)
    a = f * 90
    s.put(sweep(s, 12, 12, 10.5, a + 78, a + 160, 2.6, .8) & ~s.alpha, fx.a(COPPER[4], SMEAR))


SLIP = [".444", "3444", "3#44", "3444", "3#44", "344."]


def mark(s, f):
    """One paper slip for each count, pinned side by side."""
    n = f + 1
    x0 = 12 - (n * 4) // 2
    for k in range(n):
        s.stamp(SLIP, x0 + k * 4, 2 + (k % 2), {"3": PAPER[3], "4": PAPER[5] if k == n - 1 else PAPER[4], "#": CRIMSON[3] if k == n - 1 else PAPER[1]})
    s.put(R.dilate(s.alpha) & ~s.alpha, INK)
    for k in range(1, n):                                  # each slip keeps its own edge
        x = x0 + k * 4
        s.put(s.rect(x, 3, x, 7) & s.alpha, PAPER[2])


def mote(s, f):
    lift = (0, -1, 0, 1)[f]
    y = 6 + lift
    s.put(s.ell(6, y, 4, 4), fx.a(EMBER[3], VEIL))
    s.put(s.ell(6, y, 2.6, 2.6), EMBER[3])
    s.put(s.ell(6, y, 1.7, 1.7), GOLD[4])
    s.put(s.rect(5, y - 1, 6, y - 1 + (f % 2)), GOLD[5])
    dot(s, (2, 3, 9, 8)[f], (9, 10, 9, 10)[f] - (f in (1, 3)), EMBER[3], 1, 1)


def glint(s, f):
    """A line of light down an edge, then the star where it ends."""
    a, b = ((6, 18), (8, 16)) if f == 0 else ((6, 18), (15, 9)) if f == 1 else ((12, 12), (15, 9))
    if f < 3:
        s.put(stroke(s, curve(a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), b, steps=8), 3 if f < 2 else 2, .8), GOLD[4])
    if f:
        fx.glint(s, 15, 8, (0, 3, 6, 4, 2)[f])
    if f in (2, 3):
        for dx, dy in ((-4, -4), (4, 4), (-4, 4), (4, -4)):
            dot(s, 15 + dx * (f - 1) * .8, 8 + dy * (f - 1) * .8, GOLD[4], 1, 1)


def wings(s, f):
    """Two sheets of paper folded into fans, held out level behind the shoulders. The middle is the doll's."""
    dip = (0, 1, 2, 1)[f]
    for side in (1, -1):
        root = (24 - 3 + side * 3 if side > 0 else 20, 18)
        dark = 1 if side > 0 else 0                        # the far wing lies in shadow
        reach = 18 if side < 0 else 21
        folds = ((-34, 1.0), (-19, 1.02), (-4, .96), (12, .84), (28, .64))
        tips = [kit.polar(*root, reach * k, (d + dip * 3) if side > 0 else 180 - (d + dip * 3)) for d, k in folds]
        for k, (p, q) in enumerate(zip(tips, tips[1:])):
            m = s.poly([root, p, q])
            s.put(m, PAPER[(4 if k % 2 == 0 else 3) - dark])
        s.put(s.line(root, tips[0]), PAPER[5 - dark])
        whole = np.logical_or.reduce([s.poly([root, p, q]) for p, q in zip(tips, tips[1:])]) | s.line(root, tips[0])
        s.put(rim(whole) & ~lit(whole, 0, 1) & ~s.line(root, tips[0]), PAPER[2 - (dark > 0)])
        if side < 0 and f in (1, 2):                       # air under the tip
            x, y = tips[-1]
            s.put(sweep(s, x + 2, y - 1, 6, 60, 150, 1.6, .5) & ~s.alpha, fx.a(PAPER[4], SMEAR))
    s.put(s.rect(19, 16, 23, 20) & s.alpha, PAPER[2])


STAND = """
.....................
.......aabb..........
......aabbbb.........
......aabbbb.........
......cccddd.........
....aaabbbbbbbb......
.........34..........
........1234.........
......CCC34DDD.......
.....CCCCDDDDDDD.....
....BCCCC45DDDDDE....
...BCCCCCDDDDDDDDE...
...BCC.CC4#DDD.DDE...
...BCC.CCDDDDD.DDE...
...BC..CCD#DDD..DE...
...BC..CC4DDDD..DE...
...BC..CCD#DDD..DE...
...BB..CCDDDDD..DD...
...ee..CC4#DDD..ff...
.......CCDDDDD.......
......BCCDDDDDD......
......BCC4DDDDD......
......BCCDDDDDDD.....
.....BBCCDDDDDDD.....
.....BBCCDDDDDDD.....
.....BBCCCDDDDDDD....
.....BB..CCDD..DD....
.........34..........
.........34..........
.........34..........
.........34..........
.........34..........
........1344.........
......113.3444.......
.....11...3..44......
.....1....3...4......
"""


def standin(s, f):
    """Your coat, your hat, nobody in it. From behind a pillar it does very well."""
    sway = (0, 1, 0, -1)[f]
    key = {**tones(WOOD), **{"a": WOOD[1], "b": WOOD[2], "B": NAVY[2], "c": CRIMSON[2], "d": CRIMSON[3], "C": NAVY[3], "D": NAVY[4], "E": NAVY[4],
                             "e": BONE[3], "f": BONE[4], "#": GOLD[3]}}
    rows = STAND.strip("\n").split("\n")
    for j, row in enumerate(rows):
        cloth = 8 <= j <= 26
        dx = sway * (1 if j > 18 and cloth else 0)
        if j < 6:
            dx = (0, 0, 1, 0)[f]
        s.stamp([row], 5 + dx, 6 + j, key)
    s.outline()


def echo(s, f):
    """The blow again: two outlines of one star, one a step behind the other."""
    size = (5, 10, 13, 13, 12)[f]
    gap = (0, 2, 4, 5, 6)[f]
    for k, (ramp, dx) in enumerate(((LILAC, -gap / 2), (GOLD, gap / 2))):
        cx = 16 + dx
        pts = []
        for i in range(8):
            r = size if i % 2 == 0 else size * .42
            pts.append(kit.polar(cx, 16 - dx * .5, r * (1 if i % 4 == 0 else .8), i * 45 - 90))
        m = s.poly(pts)
        line = rim(m, 2 if f in (1, 2) else 1)
        if f == 4:
            X, Y = R.grid(32, 32)
            line &= (np.abs(X - cx) > 7) | (np.abs(Y - 16) > 7)
        s.put(line, ramp[3] if k == 0 else ramp[4])
        if f == 0:
            s.put(m, ramp[4])


def brace(s, f):
    """A keyhole of light, open in the middle, so what comes at you stays visible."""
    plate = s.ell(10, 11, 8, 8) | s.poly([(7, 15), (13, 15), (18, 34), (2, 34)])
    X, Y = R.grid(20, 36)
    s.put(plate, fx.a(GOLD[2], VEIL))
    s.put(rim(plate, 3) & (X > 10), fx.a(GOLD[3], SMEAR))
    s.put(rim(plate), GOLD[3])
    front = rim(plate, 2) & lit(plate, -2, 0)
    s.put(front, GOLD[4])
    y = (28, 18, 8)[f]                                     # a light runs up the front edge
    s.put(front & (np.abs(Y - y) < 3.5), GOLD[5])


def drop(s, f):
    """Tall and thin, from the thing on the floor up: brightest at its foot."""
    for x0, x1, top, col in ((4, 11, 34, fx.a(EMBER[3], VEIL)), (5, 10, 14, fx.a(EMBER[3], VEIL)), (6, 9, 6, fx.a(GOLD[3], VEIL))):
        s.put(s.rect(x0, top + (f % 2), x1, 62), col)
    s.put(s.rect(7, 16 + round(kit.wave(f, 6, 0, 2)), 8, 62), GOLD[4])
    s.put(s.rect(7, 44, 8, 62), GOLD[5])
    s.put(s.ell(8, 61, 6, 2) & s.rect(0, 0, 15, 62), GOLD[3])
    s.put(s.ell(8, 61, 4, 1.2) & s.rect(0, 0, 15, 62), GOLD[4])
    for k, (x, y0) in enumerate(((3, 50), (11, 38), (2, 26), (12, 14), (4, 8), (11, 58))):
        y = (y0 - f * 10 // 1) % 60 + 1
        x += (0, 1, 1, 0, -1, -1)[(f + k) % 6]
        dot(s, x, y, GOLD[4 if k % 2 else 3], 2 if k % 3 == 0 else 1, 2)


def hold(s, f):
    """Two turns of air that carry somebody."""
    a = f * 45
    for r, sq, w, off, tone in ((14, .36, 3.4, 0, 3), (9, .36, 2.6, 70, 4)):
        for k in (0, 180):
            s.put(sweep(s, 16, 7, r, a + off + k, a + off + k + 128, w, .7, squash=sq), PAPER[tone])
            s.put(sweep(s, 16, 7, r, a + off + k + 60, a + off + k + 122, 1.2, .7, squash=sq), PAPER[5])
    s.rgba[0], s.rgba[-1] = 0, 0


VFX = {
    "named_shade": dict(cell=(48, 48), anchor=(24, 46), fps=6, loop=True, draw=shade,
                        note="an afterimage that stays and fights; anchor = feet, like the doll"),
    "named_shade_cut": entry((64, 40), (32, 20), 5, 18, False, "the shade's blow, facing right", shade_cut),
    "named_quake": entry((112, 64), (56, 40), 6, 18, False, "ring along the ground, radius 48; anchor = its middle on the floor", quake),
    "named_axe": entry((24, 24), (12, 12), 4, 18, True, "the axe that comes back", axe),
    "named_mark": entry((24, 11), (12, 5), 5, 1, False, "frame n = n + 1 paper slips over a foe", mark),
    "named_mote": entry((12, 12), (6, 6), 4, 8, True, "a small travelling light", mote),
    "named_knock": entry((64, 64), (32, 32), 5, 18, False, "where a stone knocks, radius 26", knock),
    "named_glint": entry((24, 24), (12, 12), 5, 18, False, "ready: a glint along a blade", glint),
    "named_wings": entry((48, 40), (24, 38), 4, 8, True, "gliding on paper, behind the doll; anchor = its feet", wings),
    "named_standin": entry((32, 44), (16, 42), 4, 5, True, "a coat on a hat-stand that foes mistake for you; anchor = its foot", standin),
    "named_shell_burst": entry((128, 128), (64, 64), 6, 18, False, "a shell breaks outwards, radius 56", shell_burst),
    "named_feathers": entry((144, 144), (72, 72), 6, 18, False, "paper feathers, radius 64", feathers),
    "named_echo": entry((32, 32), (16, 16), 5, 18, False, "the second blow of an echo, on the foe", echo),
    "named_brace": entry((20, 36), (10, 18), 3, 8, True, "a ward held in front, facing right", brace),
    "named_drop": entry((16, 64), (8, 63), 6, 8, True, "behind a named piece on the ground; anchor = bottom centre", drop),
    "named_hold": entry((32, 14), (16, 7), 4, 14, True, "under a foe held in the air", hold),
    "named_mend": entry((208, 208), (104, 104), 6, 12, False, "a bell rung once: warm wave, radius 96", mend),
}
