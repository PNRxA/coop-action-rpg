"""Combat and movement effects: hit sparks, dust, deaths, impacts, warnings and the marks over heads.

Shape language and limits: fx_kit.py. Friendly stars are concave and hollow out; hostile things are
angular, solid and edged dark. Dust is a few round clumps that shrink and split.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import CRIMSON, EMBER, GOLD, GREY, INK, STEEL, STONE, TEAL, VIOLET, Spr
from redraw.fx_kit import DUST, FROST, SPORE, STEELY, WIND, edged, glint, mote, shard

R = kit.R


# --- shared shapes ---------------------------------------------------------------------------
def star(s, cx, cy, tips, waist):
    """Mask of a concave star. tips: (degrees, length) going round; `waist` = radius between them."""
    pts = []
    for (d0, r0), (d1, _) in zip(tips, tips[1:] + [(tips[0][0] + 360, 0)]):
        mid = (d0 + d1) / 2
        pts += [kit.polar(cx, cy, r0, d0), kit.polar(cx, cy, waist * 1.25, d0 + (mid - d0) * 0.45),
                kit.polar(cx, cy, waist, mid), kit.polar(cx, cy, waist * 1.25, d1 - (d1 - mid) * 0.45)]
    return s.poly(pts)


def scaled(tips, k):
    return [(d, r * k) for d, r in tips]


def lens(s, p0, p1, thick, belly=0.5):
    """Mask of a straight stroke with two pointed ends, thickest at `belly`."""
    (x0, y0), (x1, y1) = p0, p1
    n = max(((x1 - x0) ** 2 + (y1 - y0) ** 2) ** 0.5, 1e-6)
    nx, ny = -(y1 - y0) / n * thick / 2, (x1 - x0) / n * thick / 2
    bx, by = x0 + (x1 - x0) * belly, y0 + (y1 - y0) * belly
    return s.poly([p0, (bx + nx, by + ny), p1, (bx - nx, by - ny)])


def ring(s, cx, cy, r, parts, thick):
    """Mask of tapered pieces of a ring. parts: (from, to) in degrees."""
    m = R.empty(s.w, s.h)
    for d0, d1 in parts:
        n = 16
        w = [min(1.0, 2.4 * min(i / n, 1 - i / n)) * thick for i in range(n + 1)]
        ds = [d0 + (d1 - d0) * i / n for i in range(n + 1)]
        m |= s.poly([kit.polar(cx, cy, r, d) for d in ds]
                    + [kit.polar(cx, cy, r - q - 0.3, d) for d, q in zip(ds[::-1], w[::-1])])
    return m


def cloud(s, lobes, ramp=DUST, tones=(1, 2, 3)):
    """Clumps lit from the upper right, each a big lobe on two small ones. lobes: (x, y, radius)."""
    lobes = [q for x, y, r in lobes for q in ((x, y, r), (x - r * 0.8, y + r * 0.45, r * 0.55), (x + r * 0.75,
                                                                                                 y + r * 0.5, r * 0.5))]
    for k, (shift, size) in enumerate(((0, 1), (0.22, 0.78), (0.42, 0.46))):
        for x, y, r in lobes:
            if r >= (0.8, 0.8, 2)[k]:
                s.put(s.ell(x + r * shift, y - r * shift, r * size, r * size), ramp[tones[k]])


def bits(s, spots, art, key):
    for x, y in spots:
        s.stamp(art, x, y, key)


CRUMB = ("##", "xx")
STONE_BIT = (".##", "###", "xx.")


# --- sparks of a hit -------------------------------------------------------------------------
# arms of the generic star: tip, width; leans forwards
LEAN = ((13, -6.5, 6), (4.5, 9, 5), (-9, 4.5, 6), (-4, -8, 5))


def hit_spark(f):
    s = Spr(32)
    c = 16.5
    arms = lambda k, thin: [lens(s, (c - x * 0.25 * k, c - y * 0.25 * k), (c + x * k, c + y * k), w * thin,
                                 0.3) for x, y, w in LEAN]
    layer = lambda k, thin, tone: s.put(np.any(arms(k, thin), axis=0), tone)
    if f == 0:
        layer(0.66, 1.0, STEELY[3])
        layer(0.48, 0.7, STEELY[5])
    elif f == 1:
        layer(1.04, 1.25, STEELY[2])
        layer(0.94, 0.95, WIND[4])
        layer(0.74, 0.65, STEELY[5])
    else:                                                 # the middle opens, the arms fly on
        k0, k1, thin = ((0.38, 1.06, 0.62), (0.80, 1.08, 0.5))[f - 2]
        for x, y, w in LEAN:
            s.put(lens(s, (c + x * k0, c + y * k0), (c + x * k1, c + y * k1), w * thin, 0.4), STEELY[5 - f])
    return s


def spark_blade(f):
    """A slanted cut, and the star it splits in two."""
    s = Spr(48)
    P = lambda q, side=0.0: (24 + q * 0.80 + side * 0.60, 24 - q * 0.60 + side * 0.80)
    half = lambda side, r: s.poly([P(-r * 0.55, side), P(-2, side + (3 if side > 0 else -3)),
                                   P(0, side + (r if side > 0 else -r)),
                                   P(2.4, side + (3 if side > 0 else -3)), P(r * 0.65, side)])
    if f == 0:
        s.put(lens(s, P(-15), P(17), 4.5, 0.65), STEELY[3])
        s.put(lens(s, P(-9), P(16), 2.6, 0.65), STEELY[5])
    elif f == 1:
        for side in (-3, 3):
            s.put(half(side, 11), STEELY[2])
            s.put(half(side, 7.5), WIND[4])
        s.put(lens(s, P(-22), P(23), 4.4, 0.6), STEELY[3])
        s.put(lens(s, P(-15), P(21), 2.8, 0.6), STEELY[5])
    elif f == 2:
        for side in (-5, 5):
            s.put(half(side, 7), STEELY[2])
        s.put(lens(s, P(-21), P(-4), 2.6), STEELY[2])
        s.put(lens(s, P(3), P(22), 3), STEELY[3])
    else:
        for q0, q1 in ((-18, -10), (9, 19)):
            s.put(lens(s, P(q0), P(q1), 2.4), STEELY[2])
        for side in (-10, 10):
            s.put(lens(s, P(-2, side), P(3, side), 2.4), STEELY[2])
    return s


def spark_blunt(f):
    """A thick, stubby burst, a piece of shock ring in front, chunks."""
    s = Spr(48)
    stub = [(-20, 14), (38, 12), (92, 13), (150, 12), (205, 11), (268, 14)]
    fat = lambda k: s.poly([p for d, r in stub for p in (kit.polar(24, 24, r * k, d - 13), kit.polar(24, 24, r * k,
                                                                                                     d + 13),
                                                         kit.polar(24, 24, 7.5 * k, d + 29))])
    if f == 0:
        s.put(fat(0.72), DUST[4])
        s.put(fat(0.48), STEELY[5])
    elif f == 1:
        s.put(fat(1.0), DUST[2])
        s.put(fat(0.82), DUST[4])
        s.put(fat(0.50), STEELY[5])
        s.put(ring(s, 24, 24, 20, ((-58, 22),), 3.6), DUST[5])
        s.put(ring(s, 24, 24, 19, ((40, 82),), 2.6), DUST[4])
        bits(s, ((7, 10), (9, 34), (33, 5)), STONE_BIT, {"#": DUST[4], "x": DUST[2]})
    elif f == 2:
        s.put(ring(s, 24, 24, 13, ((-50, 30), (60, 128), (160, 230)), 4), DUST[3])
        s.put(ring(s, 24, 24, 22.5, ((-48, 8),), 2.6), DUST[4])
        bits(s, ((4, 9), (6, 38), (36, 3), (38, 38)), STONE_BIT, {"#": DUST[4], "x": DUST[2]})
    else:
        s.put(ring(s, 24, 24, 15, ((-40, 0), (170, 205)), 2.4), DUST[2])
        bits(s, ((3, 13), (5, 42), (39, 5), (41, 41)), CRUMB, {"#": DUST[3], "x": DUST[2]})
    return s


def spark_pierce(f):
    """A narrow needle star right through the target."""
    s = Spr(48)
    needle = [(0, 21.5), (90, 9), (180, 16), (270, 9)]
    if f == 0:
        s.put(lens(s, (13, 24.5), (38, 24.5), 6, 0.4), STEELY[3])
        s.put(lens(s, (16, 24.5), (36, 24.5), 3.6, 0.4), STEELY[5])
    elif f == 1:
        s.put(star(s, 24.5, 24.5, needle, 3.4), STEELY[2])
        s.put(star(s, 24.5, 24.5, scaled(needle, 0.84), 2.8), WIND[4])
        s.put(lens(s, (13, 24.5), (44, 24.5), 3.6, 0.45), STEELY[5])
        for d in (-1, 1):                                 # the skin of the target parts behind the point
            s.put(lens(s, (33, 24.5 + d * 4), (40, 24.5 + d * 9.5), 3.2), STEELY[3])
    elif f == 2:
        s.put(lens(s, (28, 24.5), (46, 24.5), 4, 0.5), STEELY[3])
        s.put(lens(s, (7, 24.5), (19, 24.5), 3.2, 0.6), STEELY[2])
        for d in (-1, 1):
            s.put(lens(s, (35, 24.5 + d * 7), (42, 24.5 + d * 12), 3), STEELY[2])
            s.put(s.rect(24, 24 + (5 if d > 0 else -8), 24, 24 + (8 if d > 0 else -5)), STEELY[2])
    else:
        s.put(lens(s, (36, 24.5), (46, 24.5), 3), STEELY[2])
        s.put(lens(s, (4, 24.5), (11, 24.5), 3), STEELY[2])
    return s


def spark_clank(f):
    """Blocked: a short upright bar, square steel sparks thrown back."""
    s = Spr(48)
    up = (9, 11, 7, 3)[f]
    if f < 3:
        s.put(s.rect(25, 24 - up, 27, 23 + up), STEELY[2 if f < 2 else 1])
        s.put(s.rect(25, 25 - up, 26, 22 + up), STEELY[4 if f < 2 else 2])
        s.put(s.rect(25, 24 - up // 2, 25, 23 + up // 2), STEELY[5 if f < 2 else 3])
    else:
        s.put(s.rect(25, 17, 26, 19) | s.rect(25, 28, 26, 31), STEELY[2])
    if f < 2:
        s.put(s.rect(22 - f, 22, 24, 25), STEELY[5])
    big, small = ("###", "##x", "#xx"), ("##", "#x")
    for x, y, art, tone in (((18, 17, small, 5), (17, 27, small, 5), (15, 22, small, 5)),
                            ((14, 12, big, 5), (9, 21, big, 5), (13, 31, big, 5), (17, 25, small, 4)),
                            ((9, 9, big, 3), (3, 21, big, 3), (8, 35, big, 3), (14, 27, small, 3)),
                            ((5, 9, small, 2), (2, 26, small, 2), (5, 40, small, 2)))[f]:
        s.stamp(art, x, y, {"#": STEELY[tone], "x": STEELY[max(tone - 2, 1)]})
    return s


def spark_crit(f):
    """Two stars, one behind the other: a tall golden one and a turned ember one."""
    s = Spr(48)
    tall = [(-90, 22.5), (0, 19), (90, 21), (180, 18)]
    turned = [(-45, 18), (45, 16), (135, 17), (225, 16)]
    if f == 0:
        s.put(star(s, 24.5, 24.5, scaled(turned, 0.60), 4), EMBER[3])
        s.put(star(s, 24.5, 24.5, scaled(tall, 0.62), 4), GOLD[4])
        s.put(star(s, 24.5, 24.5, scaled(tall, 0.38), 3), GOLD[5])
    elif f == 1:
        s.put(star(s, 24.5, 24.5, turned, 6.5), EMBER[2])
        s.put(star(s, 24.5, 24.5, scaled(turned, 0.84), 5.6), EMBER[3])
        s.put(star(s, 24.5, 24.5, tall, 6), GOLD[2])
        s.put(star(s, 24.5, 24.5, scaled(tall, 0.92), 5), GOLD[4])
        s.put(star(s, 24.5, 24.5, scaled(tall, 0.62), 3.6), GOLD[5])
    elif f == 2:
        for d, r in turned:
            s.put(lens(s, kit.polar(24.5, 24.5, 9, d), kit.polar(24.5, 24.5, r + 3, d), 4.4, 0.4), EMBER[3])
        for d, r in tall:
            s.put(lens(s, kit.polar(24.5, 24.5, 7, d), kit.polar(24.5, 24.5, r + 0.5, d), 4.6, 0.35), GOLD[4])
    else:
        for d, r in turned:
            s.put(lens(s, kit.polar(24.5, 24.5, r - 1, d), kit.polar(24.5, 24.5, r + 5, d), 2.6), EMBER[2])
        for d, r in tall:
            s.put(lens(s, kit.polar(24.5, 24.5, r - 6, d), kit.polar(24.5, 24.5, r + 0.5, d), 2.8), GOLD[3])
    return s


# --- dust ------------------------------------------------------------------------------------
def dash_puff(f):
    s = Spr(32)
    cloud(s, (((14, 23, 3.4), (18, 24, 2.6), (10, 24, 2.2)),
              ((13, 21, 4.8), (7, 22, 3.8), (18, 24, 2.8), (10, 25, 2.6)),
              ((11, 18, 3.8), (5, 21, 3.0), (16, 23, 2.0)),
              ((10, 15, 2.2), (4, 19, 1.7)))[f], tones=(1, 2, 3) if f == 3 else (2, 3, 4))
    for x0, x1, y in (((14, 25, 13), (18, 28, 18)), ((8, 24, 12), (15, 28, 17)), ((5, 14, 11), (18, 25, 16)),
                      ((21, 24, 15),))[f]:
        mid = (x0 + x1) // 2
        s.put(s.rect(x0, y, x1 - 1, y) | s.rect(mid, y + 1, x1, y + 1), DUST[2 if f > 1 else 3])
        s.put(s.rect(mid, y, x1 - 1, y), DUST[3 if f > 1 else 5])
    return s


def land_dust(f):
    s = Spr(48, 16)
    for d in (-1, 1):
        lobes = (((6, 13, 2.8), (10, 14, 1.8)), ((9, 13, 2.4), (13, 11, 3.8), (17, 13.4, 2.4)),
                 ((15, 11, 2.2), (18.6, 9.6, 3.0), (20.6, 13.4, 1.9)), ((15, 13.4, 1.4), (20, 8, 1.9)))[f]
        cloud(s, [(24 + d * x, y, r) for x, y, r in lobes], tones=(1, 2, 3) if f == 3 else (2, 3, 4))
    if f < 2:
        s.put(s.rect(24 - 5 - 3 * f, 14, 23 + 5 + 3 * f, 15), DUST[2 + (f == 0)])
    return s


def jump_dust(f):
    s = Spr(32, 16)
    if f == 0:                                            # pressed flat against the ground
        s.put(s.poly([(9, 16), (11, 12.6), (16, 11.4), (21, 12.6), (23, 16)]), DUST[3])
        s.put(s.rect(13, 12, 19, 13), DUST[5])
    else:
        cloud(s, ((), ((9, 13, 2.8), (23, 13, 2.8), (13.4, 14.4, 1.8), (18.6, 14.4, 1.8)),
                  ((6.4, 12.4, 2.4), (25.6, 12.4, 2.4), (11, 14.4, 1.4), (21, 14.4, 1.4)),
                  ((4.4, 11.4, 1.9), (27.6, 11.4, 1.9)))[f], tones=(1, 2, 3) if f == 3 else (2, 3, 4))
        if f < 3:                                         # the air pulled up after the jumper
            top = (0, 3, 1)[f]
            for x in (12, 19):
                s.put(s.rect(x, top, x, top + (0, 7, 4)[f]) | s.rect(x + 1, top + 1, x + 1, top + (0, 4, 3)[f]),
                      DUST[4 - f])
                s.put(s.rect(x, top, x + 1, top + 1), DUST[6 - 2 * f + (f > 1)])
    return s


WALL = (("................", "................", ".............##.", "...........####.", "..........#####.",
         "..........x###..",
         "...........xx...", ".........#......", "........##......", "................", "................",
         "................",
         "................", "................", "................", "................"),
        ("................", "............##..", "...........####.", ".........#####..", "........######..",
         "........x#####..",
         ".........xx##...", "...........xx...", "................", ".......##.......", ".......xx..##...",
         "...........xx...",
         "................", "................", "................", "................"),
        ("................", "..........##....", ".........####...", ".........x###...", "..........xx....",
         "................",
         "............##..", "............xx..", "................", "................", "................",
         "......##..##....",
         "......xx..xx....", "................", "................", "................"),
        ("................", ".........##.....", ".........xx.....", "................", "................",
         "................",
         "................", "................", "................", "................", "...........##...",
         "...........xx...",
         "................", ".....##.........", ".....xx.........", "................"))


def wall_dust(f):
    s = Spr(16)
    s.stamp(WALL[f], 0, 0, {"#": DUST[4 if f < 2 else 3], "x": DUST[2]})
    return s


# --- deaths, pickups, impacts ----------------------------------------------------------------
def death_poof(f):
    s = Spr(32)
    if f == 0:
        s.put(star(s, 16, 19, [(-80, 12), (10, 11), (95, 9), (190, 11)], 6), VIOLET[3])
        s.put(star(s, 16, 19, [(-80, 8), (10, 7), (95, 6), (190, 7)], 4), VIOLET[5])
        return s
    cloud(s, ((), ((16, 17, 6.4), (10, 21, 5), (22, 21, 5), (15, 25, 4)),
              ((17, 12, 5), (8, 18, 4.6), (24, 19, 4.4), (15, 24, 3.6)),
              ((18, 9, 3.8), (6, 16, 3.4), (26, 17, 3.2), (12, 24, 2.4)),
              ((19, 7, 2.6), (5, 14, 2.2), (27, 15, 1.9)), ((20, 5, 1.6), (4, 13, 1.4)))[f],
          STONE, (1, 3, 4) if f < 3 else (1, 2, 3))
    for x, y in ((), ((12, 11),), ((11, 8), (20, 17)), ((12, 4), (20, 12), (15, 18)), ((21, 8), (14, 13)),
                 ((14, 9),))[f]:
        mote(s, x, y, VIOLET, 5 if f < 4 else 3, tall=f < 4)
    return s


def pickup_sparkle(f):
    s = Spr(16)
    for x, y, size in (((8, 8, 1), (3, 12, 0), (11, 3, 1)), ((8, 8, 3), (12, 12, 0)), ((8, 8, 2), (3, 4, 1),
                                                                                       (12, 11, 1)),
                       ((3, 4, 0), (12, 11, 2), (8, 7, 0)))[f]:
        glint(s, x, y, size)
    return s


def projectile_impact(f):
    """A friendly shot ends: round, hollow, broken."""
    s = Spr(32)
    if f == 0:
        s.put(s.ell(16, 16, 6, 6), TEAL[3])
        s.put(s.ell(16.6, 15.4, 3.8, 3.8), TEAL[5])
        return s
    parts = ((-75, 40), (62, 150), (175, 262))
    r, thick = ((0, 0), (11, 4.2), (13.6, 3), (14.4, 2))[f]
    cuts = [(d0 + 14 * (f - 1), d1 - 10 * (f - 1)) for d0, d1 in parts]
    s.put(ring(s, 16, 16, r, cuts, thick), TEAL[(0, 3, 3, 2)[f]])
    if f == 1:
        s.put(ring(s, 16, 16, r - 0.8, [(d0 + 14, d1 - 14) for d0, d1 in parts], 1.6), TEAL[5])
        glint(s, 16, 16, 2, TEAL)
    elif f == 2:
        for d in (52, 163, 282):
            mote(s, *kit.polar(15, 15, 8, d), TEAL, 4)
    return s


def spikes(s, cx, cy, tips, waist):
    """Mask of a straight-edged star: hostile, no curves. tips: (degrees, length)."""
    pts = []
    for (d0, r0), (d1, _) in zip(tips, tips[1:] + [(tips[0][0] + 360, 0)]):
        pts += [kit.polar(cx, cy, r0, d0), kit.polar(cx, cy, waist, (d0 + d1) / 2)]
    return s.poly(pts)


def hostile_impact(f):
    """A hostile shot bursts: straight ember shards with a dark edge."""
    s = Spr(32)
    tips = [(-92, 13), (-48, 11), (-8, 13), (38, 10), (90, 9), (142, 10), (188, 13), (228, 11)]
    if f == 0:
        edged(s, spikes(s, 16, 16, scaled(tips, 0.62), 4.4), EMBER[3], CRIMSON[0])
        s.put(spikes(s, 16, 16, scaled(tips, 0.40), 3), EMBER[5])
    elif f == 1:
        edged(s, spikes(s, 16, 16, tips, 6), EMBER[2], CRIMSON[0])
        s.put(spikes(s, 16, 16, scaled(tips, 0.76), 4.8), EMBER[3])
        s.put(spikes(s, 16, 16, scaled(tips, 0.46), 3.2), EMBER[5])
    else:                                                 # five shards fly apart, the middle is open at once
        r0, r1, width, tone = ((5, 13.8, 5.6, 3), (9.5, 14, 4, 2))[f - 2]
        for d in (-96, -30, 24, 156, 214):
            edged(s, s.poly(shard(16, 16, d, r0, r1, width)), EMBER[tone], CRIMSON[0])
            if f == 2:
                s.put(s.poly(shard(16, 16, d, r0 + 1, r1 - 3, 2.8)), EMBER[4])
    return s


THORNS = ((-14, 15, -4), (-7, 28, -5), (1, 40, 2), (8, 25, 6), (14, 13, 4))   # foot, height, lean


def enemy_spawn(f):
    """Thorned gloom tears open from the floor upwards, an ember slit burns inside."""
    s = Spr(48)
    cx, fy = 24, 46
    grow, wide = ((0.22, 0.8), (0.62, 0.85), (1.0, 1.0), (0.94, 1.08), (0.66, 1.1), (0.34, 1.12))[f]
    m = R.empty(48, 48)
    for i, (x, h, lean) in enumerate(THORNS):
        hh = h * grow * (1.12 if f == 1 and i % 2 else 1)
        if f == 5 and i == 2:
            continue
        x0, w = cx + x * wide, 6.6 if f < 4 else (5, 4)[f - 4]
        bend = lean * wide * (1.4 if f > 3 else 1)
        m |= s.poly([(x0 - w, fy), (x0 - w * 0.55 + bend * 0.3, fy - hh * 0.5), (x0 + bend, fy - hh),
                     (x0 + w * 0.5 + bend * 0.5, fy - hh * 0.46), (x0 + w, fy)])
        if hh > 18 and i != 2:                                       # a barb on the outer side of the long ones
            d = -1 if x < 0 else 1
            yb = fy - hh * 0.52
            m |= s.poly([(x0 + d * 2, yb + 5), (x0 + d * 9, yb - 3), (x0 + d * 2, yb - 1)])
    m &= s.rect(1, 1, 46, 45)
    s.put(m, VIOLET[0])
    s.put(m & ~R.shift(m, 1, 0), VIOLET[1])
    s.put(m & ~R.shift(m, -1, 0), VIOLET[3])               # the edge towards the light
    s.put(m & ~R.shift(m, -2, 0) & R.shift(m, -1, 0), VIOLET[2])
    if f < 5:                                             # the slit
        h, w = ((3, 11), (14, 6), (25, 8), (27, 11), (13, 6))[f]
        y0 = fy - 2
        if f == 0:
            slit = lambda k: lens(s, (cx - w * k, y0), (cx + w * k, y0), 4.2 * k)
        else:
            slit = lambda k: s.poly([(cx - 1, y0), (cx - w / 2 * k, y0 - h * 0.36), (cx - w * 0.16 * k, y0 - h * 0.55),
                                     (cx + 2 * k, y0 - h * (0.5 + 0.5 * k)), (cx + w / 2 * k, y0 - h * 0.46),
                                     (cx + w * 0.3 * k, y0 - h * 0.2)])
        s.put(R.dilate(slit(1.0)) & ~slit(1.0), INK)
        s.put(slit(1.0), EMBER[2 if f != 4 else 1])
        s.put(slit(0.72), EMBER[3 if f != 4 else 2])
        if f in (1, 2, 3):
            s.put(slit(0.40), EMBER[5])
    for x, y in ((), (), ((9, 14),), ((7, 9), (38, 13)), ((6, 20), (39, 17), (20, 11)), ((8, 16), (36, 12)))[f]:
        s.stamp((".#", "##", "#."), x, y, {"#": VIOLET[3 if f < 5 else 2]})
    return s


# --- hostile areas ---------------------------------------------------------------------------
TEETH = ((-84, -52), (-44, -8), (2, 34), (44, 80), (90, 128), (136, 168), (178, 214), (224, 266))


def blast_fuse(f):
    """The warning: a ring of jagged pieces at the edge of the danger, teeth inwards, the middle open."""
    s = Spr(80)
    bite = (5, 8, 11, 8)[f]
    body, hot, white = R.empty(80, 80), R.empty(80, 80), R.empty(80, 80)
    for i, (d0, d1) in enumerate(TEETH):
        n = 3
        step = (d1 - d0) / n
        at = lambda r, d: kit.polar(40, 40, r, d)
        outer = [at(34.4, d0 + step * k) for k in range(n + 1)]
        deep = [30 - bite * (1 if k == i % 3 else 0.5) for k in range(n)]
        inner = [p for k in range(n - 1, -1, -1) for p in (at(30.5, d0 + step * (k + 0.9)),
                                                           at(deep[k], d0 + step * (k + 0.5)))]
        body |= s.poly(outer + inner + [at(31, d0 + 1)])
        rim = lambda r, cut: [at(r, d0 + cut + (d1 - d0 - 2 * cut) * k / 4) for k in range(5)]
        hot |= s.poly(rim(34.4, 3) + rim(32, 3)[::-1])
        white |= s.poly(rim(34.4, 7) + rim(33.2, 7)[::-1])
    edged(s, body, EMBER[2] if f in (0, 3) else EMBER[3], CRIMSON[0])
    s.put(hot & body, EMBER[4])
    if f == 2:
        s.put(white & body, EMBER[5])
    return s


BLAST = ((-90, 34), (-68, 27), (-45, 34), (-22, 28), (0, 34), (24, 27), (46, 34), (68, 28), (90, 34), (112, 27),
         (136, 34),
         (158, 28), (180, 34), (202, 27), (225, 34), (247, 28))


def blast_burst(f):
    """The blast: a solid straight-edged star that fills the ring; its flames flicker."""
    s = Spr(80)
    turn, k = ((0, 1.0), (4, 0.92), (0, 0.97), (-4, 0.92))[f]
    tips = [(d + turn * (i % 2), r if r == 34 else r * k) for i, (d, r) in enumerate(BLAST)]
    mids = [(d, r * (0.80 if (i // 2 + f) % 2 else 0.70)) for i, (d, r) in enumerate(tips)]
    edged(s, spikes(s, 40, 40, tips, 22), EMBER[1], CRIMSON[0])
    s.put(spikes(s, 40, 40, scaled(tips, 0.92), 20), EMBER[2])
    s.put(spikes(s, 40, 40, mids, 15), EMBER[3])
    s.put(spikes(s, 40, 40, scaled(mids[::2], 0.66), 8.5), EMBER[4])
    s.put(spikes(s, 40, 40, scaled(mids[::2], 0.40), 4.5), EMBER[5])
    return s


def slam_fuse(f):
    """Ground warning, 96 px wide: tall and bright at both edges, low in the middle."""
    s = Spr(112, 32)
    up = (0, 2, 4, 2)[f]
    m, warm, hot = R.empty(112, 32), R.empty(112, 32), R.empty(112, 32)
    for d in (-1, 1):
        P = lambda pts: s.poly([(56 + d * x, y) for x, y in pts])
        m |= P([(48, 32), (48, 14 - up), (44, 20 - up), (41, 27), (37, 21 - up), (33, 28), (27, 24 - up // 2),
                (22, 29), (15, 27 - up // 2),
                (10, 29.4), (-1, 29.4), (-1, 32)])
        warm |= P([(48, 32), (48, 18 - up), (44.6, 24 - up), (41, 30), (37, 26 - up), (33, 30.4), (18, 30.4), (14, 32)])
        hot |= P([(48, 32), (48, 23 - up), (45, 28 - up // 2), (41, 31), (31, 31), (30, 32)])
    edged(s, m, EMBER[3], CRIMSON[0])
    s.put(warm, EMBER[4])
    s.put(hot, EMBER[5])
    return s


ERUPTION = ((-42, 22, -5, 7), (-31, 15, -5, 6), (-21, 18, -4, 6.4), (-11, 10, -2, 5.4), (-2, 14, -1, 6.4),
            (8, 9, 2, 5), (17, 16, 3, 6.4),
            (27, 13, 4, 5.6), (34, 18, 4, 6), (42, 22, 5, 7))         # place, height, lean, half width


def slam_burst(f):
    """The ground breaks up: low jagged teeth, taller towards the edges, leaning outwards."""
    s = Spr(112, 32)
    m, warm, hot = R.empty(112, 32), R.empty(112, 32), R.empty(112, 32)
    for i, (x, h, lean, half) in enumerate(ERUPTION):
        h *= (1.0, 0.82, 0.95, 0.76)[(f + i * 3) % 4]
        x0 = 56 + x
        for mask, k, w in ((m, 1, half), (warm, 0.68, half * 0.7), (hot, 0.36, half * 0.45)):
            mask |= s.poly([(x0 - w, 32), (x0 - w * 0.3 + lean * 0.3 * k, 32 - h * k * 0.55),
                            (x0 + lean * k, 32 - h * k),
                            (x0 + w * 0.5 + lean * 0.3 * k, 32 - h * k * 0.45), (x0 + w, 32)])
    inside = s.rect(8, 0, 103, 31)
    m, warm, hot = m & inside, warm & inside, hot & inside
    edged(s, m | s.rect(8, 30, 103, 31), EMBER[2], CRIMSON[0])
    s.put(warm, EMBER[3])
    s.put(hot, EMBER[4])
    for x, y in (((33, 11), (65, 8), (49, 13)), ((31, 8), (67, 5), (50, 9)), ((29, 8), (70, 6), (51, 8)),
                 ((28, 11), (72, 9), (52, 11)))[f]:
        rock = R.empty(112, 32)
        for j, row in enumerate(("###.", "####", ".###")):
            rock |= s.px(*((x + i, y + j) for i, ch in enumerate(row) if ch == "#"))
        edged(s, rock, STONE[4], STONE[0])
        s.put(rock & s.rect(0, y + 2, 111, y + 2), STONE[2])
    return s


def landing_mark(f):
    """Chevrons on the floor that close in on the spot."""
    s = Spr(32, 12)
    m, hot = R.empty(32, 12), R.empty(32, 12)
    for d in (-1, 1):
        for k, x in enumerate((13 - f, 8 - f)):
            if x < 4:
                continue
            for j in range(-3, 4):                       # the point looks inwards
                xx = x - 3 + abs(j)
                px = [(16 + d * (xx + i) - (d < 0), 7 + j) for i in (0, 1, 2)]
                m |= s.px(*px)
                if k == (f > 1):
                    hot |= s.px(*px[:2])
    m &= s.rect(2, 0, 29, 11)
    edged(s, m, EMBER[3], CRIMSON[0])
    s.put(hot & m, EMBER[4])
    s.put(s.rect(14 - f // 2, 10, 17 + f // 2, 11), EMBER[2 + f // 2])
    return s


# --- marks over heads ------------------------------------------------------------------------
WARN = (("######", "#####.", ".####.", ".####.", ".###..", "..##..", "......", "..##..", "..##.."),
        (".######", "#######", "######.", ".#####.", ".####..", "..###..", "..##...", ".......", "..###..", "..###.."),
        ("########", "########", ".#######", ".######.", "..#####.", "..####..", "..###...", "...##...", "........",
         "..####..",
         "..####.."),
        (".######", "#######", "######.", ".#####.", ".####..", "..###..", "..##...", ".......", "..###..", "..###.."))


def warn_mark(f):
    """A bold jagged wedge with its dot. White and light greys: the game multiplies it with its warning colour."""
    s = Spr(16)
    art = WARN[f]
    s.stamp(art, 8 - (len(art[0]) + 1) // 2, 13 - len(art) + (f == 2), {"#": GREY[5]})
    body = s.alpha
    s.put(body & ~R.shift(body, 1, 0), GREY[3])           # the side away from the light
    s.put(body & ~R.shift(body, 0, -1), GREY[4])
    s.outline(INK, diag=f == 2)
    return s


MARKS = {
    "burn": ({"d": EMBER[2], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]},
             ("....d.....", "....dd....", "..d.dod...", "..ddood.d.", ".dooooddd.", ".dooyyood.", ".doyywyod.",
              ".ddyywydd.", "..ddyydd..", "...dddd..."),
             (".....d....", "....dd....", "...ddod...", ".d.dood...", ".dddooodd.", ".dooyyood.", ".doywyyod.",
              ".ddywyydd.", "..ddyydd..", "...dddd..."),
             ("...d......", "...dd.....", "...dodd...", ".d.doood..", ".ddooyodd.", ".doyyyood.", ".doywwyod.",
              ".ddywyydd.", "..ddyydd..", "...dddd..."),
             ("..........", "....d...d.", "...ddd.dd.", "..ddoddd..", ".ddoooood.", ".dooyyood.", ".doyywyod.",
              ".ddyywydd.", "..ddyydd..", "...dddd...")),
    "chill": ({"b": FROST[3], "w": FROST[4], "W": FROST[5]},
              ("....b....", "..b.w.b..", "b..www..b", ".ww.w.ww.", "...WWW...", ".ww.w.ww.", "b..www..b", "..b.w.b..",
               "....b...."),
              ("....w....", "..w.w.w..", "w..wWw..w", ".ww.W.ww.", "...WWW...", ".ww.W.ww.", "w..wWw..w", "..w.w.w..",
               "....w...."),
              ("....W....", "..w.W.w..", "W..wWw..W", ".Ww.W.wW.", "...WWW...", ".Ww.W.wW.", "W..wWw..W", "..w.W.w..",
               "....W...."),
              (".........", "....w....", ".w.bwb.w.", "..ww.ww..", "...bWb...", "..ww.ww..", ".w.bwb.w.", "....w....",
               ".........")),
    "poison": ({"d": SPORE[2], "g": SPORE[3], "l": SPORE[4], "w": SPORE[5]},
               ("...g......", "...gg.....", "..ggl.....", "..ggll....", ".dgglll...", ".dggglw...", ".dggglw.gg",
                ".ddgggg.gg", "..dddd....", ".........."),
               ("...g......", "...gg.....", "..ggl.....", "..ggll....", ".dgglll.ll", ".dggglw.gl", ".dggglw...",
                ".ddgggg...", "..dddd....", ".........."),
               ("..........", "...g......", "...gg...ll", "..ggll.gwl", ".dgglll.gg", "dggggllw..", "dggggglw..",
                "ddggggggg.", ".ddddddd..", ".........."),
               ("...g..ww..", "...gg.gl..", "..ggl.....", "..ggll....", ".dgglll...", ".dggglw...", ".dggglw...",
                ".ddgggg...", "..dddd....", "..........")),
    "shielded": ({"d": STEEL[2], "s": STEEL[3], "l": STEEL[4], "w": STEEL[5], "t": TEAL[3], "T": TEAL[4]},
                 ("ll......ll", "llllllllll", "lssttttssl", "lsstTTtssl", "lssttttsdl", ".sssttssd.", ".ssssssdd.",
                  "..ssssdd..", "...ssdd...", "....dd...."),
                 ("ww......ll", "wwllllllll", "wwsttttssl", "lwstTTtssl", "lssttttsdl", ".sssttssd.", ".ssssssdd.",
                  "..ssssdd..", "...ssdd...", "....dd...."),
                 ("ll......ll", "llllwwllll", "lssTTTTssl", "lssTwwTssl", "lwwTTTTsdl", ".wwsTTssd.", ".wsssssdd.",
                  "..ssssdd..", "...ssdd...", "....dd...."),
                 ("ll......ww", "llllllllww", "lssttttsww", "lsstTTtwwl", "lssttttwwl", ".ssstwwsd.", ".ssswwsdd.",
                  "..swwsdd..", "...ssdd...", "....dd....")),
    "haste": ({"t": WIND[2], "p": WIND[3], "w": WIND[5]},
              ("..........", "pp..ww....", ".pp..ww...", "..pp..ww..", "...pp..ww.", "...pp..ww.", "..pp..ww..",
               ".pp..ww...", "pp..ww....", ".........."),
              ("..........", ".pp..ww...", "..pp..ww..", "...pp..ww.", "....pp..ww", "....pp..ww", "...pp..ww.",
               "..pp..ww..", ".pp..ww...", ".........."),
              ("..........", "ww..pp....", ".ww..pp...", "..ww..pp..", "...ww..pp.", "...ww..pp.", "..ww..pp..",
               ".ww..pp...", "ww..pp....", ".........."),
              ("..........", "tt..pp....", ".tt..pp...", "..tt..pp..", "...tt..pp.", "...tt..pp.", "..tt..pp..",
               ".tt..pp...", "tt..pp....", "..........")),
    "stagger": ({"g": GOLD[3], "y": GOLD[4], "w": GOLD[5]},
                ("......y...", ".....ywy..", "......y...", ".gg....gg.", "gg......gg", "gg......gg", ".y.....gg.",
                 "ywy.gggg..", ".y........", ".........."),
                (".........y", "...ggg..yw", "..gg.....y", ".gg....gg.", "gg......gg", "gg......gg", "gg.....gg.",
                 ".y..ggg...", "ywy.......", ".y........"),
                ("...gggg...", "..gg..gg..", ".gg.....y.", ".y.....ywy", "ywy.....y.", ".y......gg", "gg......gg",
                 "gg.....gg.", ".gggggg...", ".........."),
                (".y........", "ywy.ggg...", ".y....gg..", "gg.....gg.", "gg......gg", "gg......gg", ".gg....y..",
                 "..ggg.ywy.", ".......y..", "..........")),
}
MARK_ROWS = ("burn", "chill", "poison", "stagger", "shielded", "haste")


def status_mark(name, f):
    key, *arts = MARKS[name]
    s = Spr(12)
    s.stamp(arts[f], 1, 1, key)
    s.outline(INK)
    return s


# --- the table -------------------------------------------------------------------------------
def sheet(cell, anchor, fps, note, n=4, loop=False, **rows):
    """One entry: `n` frames per row; a sheet without named rows passes its drawing as `art`."""
    frames = lambda fn: [fn(f) for f in range(n)]
    draw = (lambda: frames(rows["art"])) if "art" in rows else (lambda: {r: frames(fn) for r, fn in rows.items()})
    return dict(cell=cell, anchor=anchor, fps=fps, loop=loop, note=note, draw=draw)


VFX = {
    "hit_spark": sheet((32, 32), (16, 16), 20, "generic friendly hit; leans to the right", art=hit_spark),
    "hit_sparks": sheet((48, 48), (24, 24), 20, "a hit by kind of weapon; clank = blocked", blade=spark_blade,
                        blunt=spark_blunt,
                        pierce=spark_pierce, clank=spark_clank, crit=spark_crit),
    "dash_puff": sheet((32, 32), (18, 24), 14, "behind a dash to the right", art=dash_puff),
    "land_dust": sheet((48, 16), (24, 15), 14, "anchor = feet", art=land_dust),
    "jump_dust": sheet((32, 16), (16, 15), 14, "anchor = feet at take-off", art=jump_dust),
    "wall_dust": sheet((16, 16), (8, 8), 14, "sliding down a wall on the right", art=wall_dust),
    "death_poof": sheet((32, 32), (16, 20), 14, "smoke of a fallen enemy; the engine adds its chunks", n=6,
                        art=death_poof),
    "pickup_sparkle": sheet((16, 16), (8, 8), 12, "over a pickup", loop=True, art=pickup_sparkle),
    "projectile_impact": sheet((32, 32), (16, 16), 16, "a friendly shot ends", art=projectile_impact),
    "hostile_impact": sheet((32, 32), (16, 16), 16, "a hostile shot bursts", art=hostile_impact),
    "enemy_spawn": sheet((48, 48), (24, 44), 14, "an enemy arrives; anchor = feet", n=6, art=enemy_spawn),
    "hostile_blast": sheet((80, 80), (40, 40), 16, "explosion, radius 34: fuse = warning, burst = blast", loop=True,
                           fuse=blast_fuse, burst=blast_burst),
    "hostile_slam": sheet((112, 32), (56, 31), 16, "ground blow, 96x22: fuse = warning, burst = eruption", loop=True,
                          fuse=slam_fuse, burst=slam_burst),
    "landing_mark": sheet((32, 12), (16, 11), 10, "floor warning under a falling rock", loop=True, art=landing_mark),
    "warn_mark": sheet((16, 16), (8, 12), 12, "over a winding-up enemy; grey, multiplied with the warning colour",
                       loop=True,
                       art=warn_mark),
    "status_marks": sheet((12, 12), (6, 6), 6, "tiny marks over heads", loop=True,
                          **{m: (lambda f, m=m: status_mark(m, f)) for m in MARK_ROWS}),
}
