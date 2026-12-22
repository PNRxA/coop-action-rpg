"""Ranged combat: the players' shots, their releases, impacts and the aiming marks (docs/RANGED.md).

Ours and not theirs, without needing colour: a foe's shot is a compact warm, lime or violet blob; ours is a
long thin thing (arrow, bolt) or a pale banded stone. Every shot has a near-white core inside one ring
of ink, so it holds on bright and on dark rock, and a streak of breath-pale teal behind it.

The anchor of a flying shot is the middle of its cell and of its hit circle: heads are 5 px, stones 7 px.
Angles are not turned bitmaps. `a0`, `a22` and `a45` are placed by hand along lines that step cleanly
(1:0, 2:1, 1:1); `a67` and `a90` are the first two flipped over the diagonal, which keeps every step.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import BONE, INK, LEATHER, STONE, TEAL, Spr
from redraw import fx_kit as fx
from redraw.fx_ability_kit import dot, entry, orbit, stroke, sweep
from redraw.fx_combat import CRUMB, STONE_BIT, lens, ring, scaled, star
from redraw.fx_kit import DUST, SMEAR, SOLID, STEELY, VEIL, WIND, glint, mote

R = kit.R
ANGLES = ("a0", "a22", "a45", "a67", "a90")
CELL, MID = 56, 28
KEY = {"W": WIND[5], "l": WIND[4], "m": STEELY[3], "n": STEELY[2], "s": BONE[4], "d": BONE[3], "b": LEATHER[4],
       "k": LEATHER[3], "T": TEAL[4], "t": TEAL[3]}

# The body of a shot per hand-drawn angle: (art, column and row of the pixel right of and below the anchor).
# Two drawings each: the vanes turn as it flies.
ARROW = {
    "a0": ((12, 2),
           ("TT........l.....",
            ".TT.......WWl...",
            "ssssssssssWWWWWl",
            ".tt.......WWm...",
            "tt........m....."),
           ("..........l.....",
            "TTT.......WWl...",
            "ssssssssssWWWWWl",
            "ttt.......WWm...",
            "..........m.....")),
    "a22": ((10, 2),
            ("........lWWWWW",
             "........WWWWW.",
             "........ssWWm.",
             "......ss..Wm..",
             "..TTss....m...",
             "TTsstt........",
             "ssttt.........",
             "..tt.........."),
            ("........lWWWWW",
             "........WWWWW.",
             "........ssWWm.",
             "......ss..Wm..",
             "...Tss....m...",
             ".Tsst.........",
             "sstt..........",
             "..............")),
    "a45": ((9, 3),
            (".......lWWWW",
             "........WWWm",
             ".........WWm",
             "........s.Wm",
             ".......s...m",
             "......s.....",
             ".....s......",
             "..TTs.......",
             ".TTst.......",
             "TTsttt......",
             ".s.tt.......",
             "s..t........"),
            (".......lWWWW",
             "........WWWm",
             ".........WWm",
             "........s.Wm",
             ".......s...m",
             "......s.....",
             "....Ts......",
             "...Tst......",
             "..Tst.......",
             "..st........",
             ".s..........",
             "s...........")),
}
BOLT = {
    "a0": ((10, 2),
           ("TTT.....lWl..",
            "TTsssssslWWWl",
            "bbdddddmWWWWW",
            "tttkkkkkmWWm.",
            "ttt.....mmm.."),
           (".TT.....lWl..",
            "TTTTsssslWWWl",
            "bbdddddmWWWWW",
            "ttttkkkkmWWm.",
            ".tt.....mmm..")),
    "a22": ((9, 3),
            ("........llWW.",
             ".......lWWWWW",
             ".......WWWWWm",
             ".TT..ssWWWWm.",
             "TTTssddmWWm..",
             "TTsddkk.mm...",
             "bbdkkt.......",
             "bkkttt.......",
             "...tt........"),
            ("........llWW.",
             ".......lWWWWW",
             ".......WWWWWm",
             ".....ssWWWWm.",
             ".TTssddmWWm..",
             "TTsddkk.mm...",
             "bbdkktt......",
             "bkkttt.......",
             ".............")),
    "a45": ((8, 3),
            ("......lWWW",
             ".....WWWWW",
             ".....WWWWW",
             "..T.sdWWWm",
             ".TTsddkWm.",
             "TTsddkk...",
             "Tsddkkt...",
             ".bdkkttt..",
             "bbbk.tt...",
             ".bb......."),
            ("......lWWW",
             ".....WWWWW",
             ".....WWWWW",
             "....sdWWWm",
             "..TsddkWm.",
             ".Tsddkk...",
             ".sddkkt...",
             ".bdkkt....",
             "bbbk......",
             ".bb.......")),
}


def flip(art):
    """Over the diagonal that runs up to the right: (x, y) -> (-y, -x)."""
    return art[::-1, ::-1].transpose(1, 0, 2)


def step(angle, i, side=0):
    """Pixel i of the clean line backwards from the anchor, `side` lines below it."""
    return {"a0": (-i - 1, side), "a22": (-i - 1, i // 2 + side), "a45": (-i - 1, i + side)}[angle]


def flying(bodies, first, lanes, crest=None):
    """draw(sprite, frame, row) of a shot. first = pixels from the anchor to where the streak begins.
    lanes: (side, delay, length) of its lines; crest(sprite, angle) goes under everything."""
    def draw(s, f, row):
        base = {"a67": "a22", "a90": "a0"}.get(row, row)
        (cx, cy), *arts = bodies[base]
        body = Spr(CELL)
        body.stamp(arts[f // 2 % 2], MID - cx, MID - cy, KEY)
        body.outline(INK)
        out = Spr(CELL)
        if crest:
            crest(out, base, f)
        k0 = first[base]
        for n, (side, delay, length) in enumerate(lanes):
            length += (0, 2, 1, 3)[(f + n) % 4] - 1
            if base == "a45":
                length = max(2, round(length * 0.74))
            for i in range(length):
                x, y = step(base, k0 + delay + i, side)
                part = i / length
                alpha = SOLID if part < 0.34 and side == 0 else SMEAR if part < 0.67 else VEIL
                thick = 2 if side == 0 and part < 0.5 else 1
                for q in range(thick):
                    out.put(out.px((MID + x, MID + y + q)), fx.a(WIND[4] if side == 0 else TEAL[4], alpha))
        out.over(body)
        s.rgba[:] = flip(out.rgba) if row != base else out.rgba
    return draw


def crest(size, reach):
    """The breath parted by the special's head: two swept crescents, open in front."""
    def draw(s, angle, f):
        deg = {"a0": 0, "a22": -26.565051, "a45": -45}[angle]
        grow = (0, 0.6, 1.2, 0.6)[f]
        for d in (-1, 1):
            pts = kit.xform([(4 - q * reach, d * (2.6 + (size + grow) * kit.sin(1.5708 * q ** 0.8))) for q in
                             (i / 24 for i in range(25))], (MID, MID), deg)
            s.put(stroke(s, pts, 2.6, 0.4), TEAL[3])
            s.put(stroke(s, pts[2:17], 1.4, 0.4), WIND[5])
    return draw


# --- stones ----------------------------------------------------------------------------------
# A lumpy river stone that turns over: long, slanting, upright, slanting. "c" is its teal chalk fleck.
PEBBLE = (("..lWWW.", ".slWWWW", "ddslWWl", "dcsssl.", ".ccdd.."), (".lWW...", "slWWWW.", "dslWWWl", "ddslWcl", ".dsscc.", "...dd.."),
          (".lWW..", "slWWcW", "slWWcl", "dslWWl", "dsslWl", ".dssl.", "..dd.."), ("...WWc.", ".lWWWcc", "slWWWWl", "dslWWl.", "dsssl..", ".dd...."))
ROCK = ("...lWWW..", ".slWWWWW.", ".slWWWWWl", "dsslWWWWl", "dssslWWWl", "ddssslWl.", ".ddsssll.", "..ddss...")


def pebble(s, art, tones=(1, 3, 4, 5), fleck=TEAL[3]):
    """The stone centred on the anchor (odd sizes lean up and left by half a pixel), inside its ink ring."""
    body = Spr(s.w, s.h)
    body.stamp(art, 12 - (len(art[0]) + 1) // 2, 12 - (len(art) + 1) // 2,
               dict(zip("dslW", (DUST[i] for i in tones))) | {"c": fleck})
    body.outline(INK)
    s.over(body)


def spin(s, f, r, width, ramp, alpha=SOLID, arms=2):
    """Crescents that run round the stone; a quarter of a turn closes the loop of four frames."""
    for k in range(arms):
        a0 = k * 360 / arms + f * 360 / arms / 4
        s.put(sweep(s, 12, 12, r, a0, a0 + 250 / arms, width, 0.75), fx.a(ramp[3], alpha))
        s.put(sweep(s, 12, 12, r - 0.4, a0 + 100 / arms, a0 + 240 / arms, 1.0, 0.75), ramp[5])


def stone(s, f):
    """One thin curl of air runs round it: what keeps it apart from a foe's lobbed blob in grey."""
    s.put(sweep(s, 12, 12, 7.6, f * 90 + 150, f * 90 + 290, 1.8, 0.7), TEAL[4])
    pebble(s, PEBBLE[f], (2, 3, 4, 5))


def stone_hot(s, f):
    spin(s, f, 8.2, 2.4, TEAL)
    pebble(s, PEBBLE[f], (3, 4, 5, 5))


CRACKS = (((3, 1), (3, 2), (4, 3), (4, 4), (5, 5), (5, 6), (3, 5), (2, 5)), ((6, 2), (5, 3), (4, 3), (4, 4), (3, 5), (2, 5), (5, 5), (6, 6)),
          ((5, 6), (5, 5), (4, 4), (4, 3), (3, 2), (5, 3), (6, 2), (2, 4)), ((1, 4), (2, 4), (3, 4), (4, 3), (5, 3), (6, 4), (4, 5), (4, 6)))


def stone_full(s, f):
    """A bigger stone, cracked through and lit from inside."""
    spin(s, f, 10.6, 3.0, TEAL, arms=3)
    pebble(s, ROCK, (2, 3, 4, 5))
    s.put(s.px(*((8 + x, 8 + y) for x, y in CRACKS[f])), TEAL[2])
    s.put(s.rect(11, 11, 12, 12), TEAL[4])


SHARDS = (("....#", "..##.", "####.", ".##..", "#...."), (".#...", ".##..", "..##.", "..###", "...#."),
          ("#....", ".####", ".###.", "..##.", "....#"), ("...#.", "..###", "..##.", ".##..", ".#..."))


def shard(s, f):
    s.stamp(SHARDS[f], 6, 6, {"#": DUST[5]})
    m = s.alpha
    s.put(m & ~R.shift(m, 0, -1), TEAL[3])
    s.outline(INK)


# --- release ---------------------------------------------------------------------------------
def aim(row):
    return {"a0": 0, "a45": -45, "a90": -90}[row]


def along(deg, *pts):
    return kit.xform(pts, (16, 16), deg)


def loose_bow(s, f, row):
    """The string snaps back to straight, two light curls run off the limbs."""
    d = aim(row)
    if f == 0:
        s.put(stroke(s, along(d, *((-4 + 5 * (1 - (q / 8) ** 2) * -0.6, q) for q in range(-8, 9))), 2.2), STEELY[4])
        s.put(lens(s, *along(d, (-3, 0), (12, 0)), 4.4, 0.6), TEAL[3])
        s.put(lens(s, *along(d, (0, 0), (11, 0)), 2.6, 0.6), WIND[5])
    elif f < 3:
        k = f - 1
        for q in (-1, 1):
            p = [kit.polar(1 + 3 * k, 0, 9 + 2 * k, q * (34 + 5 * i - 10 * k)) for i in range(13 - 3 * k)]
            s.put(stroke(s, along(d, *p), 2.8 - k, 0.4), TEAL[4 - k])
            if not k:
                s.put(stroke(s, along(d, *p[2:9]), 1.2), WIND[5])
        s.put(lens(s, *along(d, (5 + 5 * k, 0), (14, 0)), 2.8 - k * 0.6), WIND[4 - k])
    else:
        for q in (-1, 1):
            mote(s, *(v - 1 for v in along(d, (9, q * 9))[0]), TEAL, 3)


def clump(s, x, y, r, tones=(2, 3, 4)):
    """One round puff of dust, lit from the upper right."""
    for (off, size), tone in zip(((0, 1), (0.25, 0.72), (0.5, 0.36)), tones):
        if r * size >= 0.8:
            s.put(s.ell(x + r * off, y - r * off, r * size, r * size), DUST[tone])


def loose_arbalest(s, f, row):
    """A heavy clap: a blunt wedge, then one thick front of air, dust kicked out sideways."""
    d = aim(row)
    if f == 0:
        s.put(s.poly(along(d, (-3, -3), (6, -6), (14, 0), (6, 6), (-3, 3))), STEELY[3])
        s.put(s.poly(along(d, (-3, -1.6), (6, -3.4), (12.6, 0), (6, 3.4), (-3, 1.6))), WIND[5])
        return
    if f < 3:
        c = along(d, (-3 if f == 1 else 0, 0))[0]
        r, wide = ((0, 0), (15, 48), (14.6, 44))[f]
        s.put(sweep(s, *c, r, d - wide, d + wide, (0, 4.6, 2.2)[f], 0.5), TEAL[(0, 4, 3)[f]])
        if f == 1:
            s.put(sweep(s, *c, r - 0.4, d - wide + 14, d + wide - 14, 2, 0.5), WIND[5])
    for x, y, r in ((), ((-2, -7, 2.8), (-2, 7, 2.8)), ((-4, -10, 2.4), (-4, 10, 2.4)), ((-6, -11, 1.5), (-6, 11, 1.5)))[f]:
        clump(s, *along(d, (x, y))[0], r, (2, 3, 4) if f < 3 else (1, 2, 3))


def loose_sling(s, f, row):
    """The cord whips over the top and opens."""
    d = aim(row)
    a1 = (20, 50, 78, 88)[f]
    a0 = (-120, -70, 0, 52)[f]
    s.put(sweep(s, 16, 16, 13, d + a0, d + a1, (4.6, 4.2, 3, 2)[f], 0.8), TEAL[(4, 3, 3, 2)[f]])
    if f < 3:
        s.put(sweep(s, 16, 16, 12.6, d + a0 + 40 - 8 * f, d + a1 - 3, 1.8, 0.8), WIND[5 if f < 2 else 4])
    if f in (1, 2):
        s.put(lens(s, *along(d, (6 + 3 * f, 0), (15, 0)), 3 - f * 0.4), WIND[5 - f])


# --- impacts ---------------------------------------------------------------------------------
def hit_flesh(f):
    """A needle star, thrown forwards."""
    s = Spr(32)
    tips = [(0, 14.4), (78, 9), (180, 11), (282, 9)]
    if f == 0:
        s.put(star(s, 16.5, 16.5, scaled(tips, 0.66), 3.4), STEELY[3])
        s.put(star(s, 16.5, 16.5, scaled(tips, 0.42), 2.6), WIND[5])
    elif f == 1:
        s.put(star(s, 16.5, 16.5, tips, 3.2), TEAL[3])
        s.put(star(s, 16.5, 16.5, scaled(tips, 0.84), 2.6), WIND[4])
        s.put(lens(s, (8, 16.5), (28, 16.5), 3.4, 0.5), WIND[5])
    else:
        for d, r in tips:
            r0, r1 = (r * 0.6, r + 1) if f == 2 else (r * 0.95, r + 1.4)
            s.put(lens(s, kit.polar(16.5, 16.5, r0, d), kit.polar(16.5, 16.5, min(r1, 14.4), d), 3 if f == 2 else 2.2),
                  STEELY[5 - f])
    return s


def hit_stone(f):
    """Rock answers: a flat clap on the face, dust and chips thrown back."""
    s = Spr(32)
    up = (6, 8, 0, 0)[f]
    if f < 2:
        s.put(lens(s, (18, 16 - up), (18, 16 + up), 5 - f, 0.5), DUST[4])
        s.put(lens(s, (18, 16 - up * 0.7), (18, 16 + up * 0.7), 2.6, 0.5), WIND[5])
    for x, y, r in (((15, 16, 2.6),), ((13, 12, 3.4), (13, 20, 3)), ((11, 10, 3), (10, 22, 2.6)), ((9, 8, 1.8), (8, 23, 1.6)))[f]:
        clump(s, x, y, r, (2, 3, 4) if f < 3 else (1, 2, 3))
    for x, y, art in (((), ((8, 7, STONE_BIT), (6, 18, CRUMB), (12, 25, CRUMB)), ((4, 5, STONE_BIT), (3, 20, CRUMB), (9, 27, CRUMB)),
                       ((2, 8, CRUMB), (7, 28, CRUMB)))[f]):
        s.stamp(art, x, y, {"#": STONE[5 if f < 3 else 4], "x": STONE[3]})
    return s


def hit_shield(f):
    """Turned aside: an upright bar of steel, square sparks fly back."""
    s = Spr(32)
    up = (6, 8, 5, 2)[f]
    if f < 3:
        s.put(s.rect(17, 16 - up, 19, 15 + up), STEELY[2])
        s.put(s.rect(17, 17 - up, 18, 14 + up), STEELY[5 if f < 2 else 3])
    else:
        s.put(s.rect(17, 11, 18, 12) | s.rect(17, 19, 18, 20), STEELY[2])
    big, small = ("###", "##x", "#xx"), ("##", "#x")
    for x, y, art, tone in (((13, 12, small, 5), (12, 18, small, 5)), ((9, 8, big, 5), (6, 15, small, 5), (9, 20, big, 4)),
                            ((5, 5, big, 4), (2, 15, small, 3), (5, 23, big, 3)), ((3, 4, small, 2), (3, 26, small, 2)))[f]:
        s.stamp(art, x, y, {"#": STEELY[tone], "x": STEELY[max(tone - 2, 1)]})
    return s


def shot_hit():
    return {row: [fn(f) for f in range(4)] for row, fn in (("flesh", hit_flesh), ("stone", hit_stone), ("shield", hit_shield))}


def stuck(s, f, row):
    """The point sits in the rock at the anchor (26, 8); the tail shivers, then the shaft falls to bits."""
    bolt = row == "bolt"
    n = 10 if bolt else 13                                 # length of what sticks out
    if f < 4:
        swing = (-2.4, 2.0, -1.2, 0)[f]
        for i in range(n):
            q = i / (n - 1)
            y = 8 + int(np.floor(round(swing * q * q, 4) + 0.5))
            x = 25 - i
            s.put(s.px((x, y)), BONE[4])
            if bolt:
                s.put(s.px((x, y + 1)), LEATHER[3])
            if i >= n - 3:                                 # vanes
                s.put(s.px((x, y - 1)), TEAL[4])
                s.put(s.px((x, y + 1 + bolt)), TEAL[3])
                if i > n - 3:
                    s.put(s.px((x, y - 2)), TEAL[4])
                    if not bolt:
                        s.put(s.px((x, y + 2)), TEAL[3])
        s.outline(INK)
        if f == 0:
            s.put(lens(s, (26, 3), (26, 14), 3), WIND[5])
        elif f < 3:
            s.stamp(CRUMB, 26 - f, 2 + f, {"#": DUST[4], "x": DUST[2]})
            s.stamp(CRUMB, 25 - f, 11 + f, {"#": DUST[4], "x": DUST[2]})
        return
    drop = f - 4
    for k, x in enumerate((13, 17, 21) if not bolt else (16, 19, 22)):
        y = 8 + drop * (2 + k % 2) - (k == 1)
        s.put(s.rect(x, y, x + (2 if drop == 0 else 1), y + (1 if bolt and drop == 0 else 0)), BONE[4 - drop])
    s.put(s.rect(12 + 3 * bolt, 5 + 3 * drop, 13 + 3 * bolt, 5 + 3 * drop), TEAL[4 - drop])
    s.outline(INK)
    if drop == 0:
        mote(s, 23, 4, DUST, 3)


# --- the sling's marks -----------------------------------------------------------------------
def skip(s, f, row):
    """Whatever face the stone left: a broken ring, wider and brighter with each bounce."""
    n = ("one", "two", "three").index(row)
    ramp = (DUST, TEAL, TEAL)[n]
    if f == 0:
        if n == 0:
            clump(s, 16, 16, 4.4, (3, 4, 5))
            return
        tips = [(d, (8, 12)[n - 1] * (1 if i % 2 == 0 else 0.62)) for i, d in enumerate(range(-90, 270, 45))]
        s.put(star(s, 16.5, 16.5, tips, (3.6, 5)[n - 1]), TEAL[3])
        s.put(star(s, 16.5, 16.5, scaled(tips, 0.68), (2.8, 3.8)[n - 1]), WIND[5])
        return
    r = (0, 8, 9.6, 10.4)[f] + (0, 1.6, 4)[n]
    for d in (-80, 40, 160):
        a0, a1 = d + 12 * f, d + 12 * f + (76, 92, 104)[n] - 12 * f
        s.put(sweep(s, 16, 16, r, a0, a1, (0, 3, 2.2, 1.4)[f] + 0.7 * n, 0.6), ramp[(0, 4, 3, 2)[f]])
        if n and f < 3:
            s.put(sweep(s, 16, 16, r - 0.4, a0 + 12, a1 - 10, 1.6, 0.6), WIND[5 if f == 1 else 4])
    if n == 2 and f < 3:
        for d in (-90, 0, 90, 180):
            s.put(lens(s, kit.polar(16, 16, 3 + 3 * f, d), kit.polar(16, 16, 9 + 2 * f, d), 3.2 - f * 0.6), WIND[5 if f == 1 else 4])
    else:
        for k in range(2 + n):
            dot(s, *kit.polar(15, 15, r - 5 + f, 10 + k * 360 / (2 + n)), ramp[5 - f])


CHIPS = ((-100, 0.9), (-62, 1.0), (-18, 0.86), (22, 1.0), (64, 0.9), (112, 1.0), (158, 0.88), (206, 1.0))


def burst(s, f):
    """The Shatterstone goes: its outer edge is the hit circle, 26 px, in the second frame."""
    c = 32
    if f == 0:
        s.put(star(s, c, c, [(d, 21 * k) for d, k in CHIPS], 9), TEAL[3])
        s.put(star(s, c, c, [(d, 16 * k) for d, k in CHIPS], 6.4), WIND[4])
        s.put(s.ell(c, c, 5, 5), WIND[5])
        return
    r = (0, 26, 26, 25.4, 24.6)[f]
    parts = [(d + 8 * (f - 1), d + 96 - 12 * (f - 1)) for d in (-84, 40, 160)]
    s.put(ring(s, c, c, r, parts, (0, 6, 4, 2.6, 1.6)[f]), TEAL[(0, 3, 3, 3, 2)[f]])
    if f < 3:
        s.put(ring(s, c, c, r - 0.6, [(a + 12, b - 12) for a, b in parts], 2.6 - f * 0.6), WIND[5])
    for i, (d, k) in enumerate(CHIPS):                     # splinters of the stone, points outwards
        r1 = (0, 19, 22.4, 24, 25)[f] * k
        ln = (0, 11, 7, 4.4, 2.6)[f]
        p0, p1 = kit.polar(c, c, r1 - ln, d), kit.polar(c, c, r1, d)
        if f < 4:
            m = lens(s, p0, p1, 5.4 - f, 0.62)
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
            s.put(m, DUST[5 if f < 3 else 4])
        elif i % 2:
            dot(s, *p0, DUST[3])


def whirl(s, f):
    """Seen a little from below: the stone runs round on its cord, the loop closes after six frames."""
    cx, cy = 20, 10
    a1 = f * 60 + 20
    tail = orbit(cx, cy, 16, 16, a1 - 190, a1, 0.36)
    s.put(stroke(s, tail, 3.4, 0.86), fx.a(TEAL[4], SMEAR))
    s.put(stroke(s, tail[len(tail) // 2:], 2.0, 0.8), WIND[4])
    x, y = kit.polar(0, 0, 16, a1)
    x, y = cx + x, cy + y * 0.36
    s.put(s.line((cx, cy), (x, y)), BONE[3])
    m = s.ell(x, y, 2.6, 2.6)
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, DUST[5])
    s.put(m & ~R.shift(m, 1, -1), DUST[3])


# --- aiming ----------------------------------------------------------------------------------
def aim_dot(s, f, row):
    c = 14
    if row == "line":                                      # a light that runs along the line
        m = s.rect(c - 1, c - 1, c, c)
        s.put(m, WIND[5] if f < 2 else TEAL[4])
        s.outline(INK)
    elif row == "end":
        q = (0, 0, 1, 1)[f]
        m = s.ell(c, c, 4.4, 4.4) & ~s.ell(c, c, 2.8, 2.8)
        s.put(m, TEAL[4])
        for x0, y0, x1, y1 in ((c - 1, 7 - q, c, 8 - q), (c - 1, 19 + q, c, 20 + q), (7 - q, c - 1, 8 - q, c), (19 + q, c - 1, 20 + q, c)):
            s.put(s.rect(x0, y0, x1, y1), WIND[5])
        s.outline(INK)
    else:                                                  # four brackets that breathe in on the target
        q = (0, 1, 2, 1)[f]
        lo, hi = 2 + q, 25 - q
        for x, dx in ((lo, 1), (hi, -1)):
            for y, dy in ((lo, 1), (hi, -1)):
                xs, ys = sorted((x, x + 4 * dx)), sorted((y, y + dy))
                s.put(s.rect(xs[0], ys[0], xs[1], ys[1]), WIND[5])
                xs, ys = sorted((x, x + dx)), sorted((y, y + 4 * dy))
                s.put(s.rect(xs[0], ys[0], xs[1], ys[1]), WIND[5])
        s.outline(INK)


SHOT = ((CELL, CELL), (MID, MID))
LONG, SHORT = {"a0": 12, "a22": 10, "a45": 9}, {"a0": 10, "a22": 9, "a45": 8}
VFX = {
    "shot_arrow": entry(*SHOT, 4, 16, True, "a player's arrow; anchor = its hit circle, rows = degrees upwards",
                        flying(ARROW, LONG, ((0, 0, 7),)), ANGLES),
    "shot_arrow_full": entry(*SHOT, 4, 16, True, "Fantail arrow",
                             flying(ARROW, LONG, ((0, 0, 10), (-1, 0, 6), (2, 0, 6)), crest(3.4, 11)), ANGLES),
    "shot_bolt": entry(*SHOT, 4, 16, True, "a player's bolt",
                       flying(BOLT, SHORT, ((0, 0, 8), (-1, 0, 4), (2, 0, 4))), ANGLES),
    "shot_bolt_full": entry(*SHOT, 4, 16, True, "Throughbolt",
                            flying(BOLT, SHORT, ((0, 0, 13), (-2, 0, 8), (-1, 0, 10), (2, 0, 10), (3, 0, 8)), crest(5, 14)), ANGLES),
    "shot_stone": entry((24, 24), (12, 12), 4, 14, True, "a tumbling sling stone", stone),
    "shot_stone_hot": entry((24, 24), (12, 12), 4, 16, True, "the stone after a bounce", stone_hot),
    "shot_stone_full": entry((24, 24), (12, 12), 4, 16, True, "the Shatterstone", stone_full),
    "shot_shard": entry((16, 16), (8, 8), 4, 18, True, "a splinter of the Shatterstone", shard),
    "loose_bow": entry((32, 32), (16, 16), 4, 22, False, "release at the bow", loose_bow, ("a0", "a45", "a90")),
    "loose_arbalest": entry((32, 32), (16, 16), 4, 18, False, "release at the arbalest", loose_arbalest, ("a0", "a45", "a90")),
    "loose_sling": entry((32, 32), (16, 16), 4, 20, False, "the cord opens", loose_sling, ("a0", "a45", "a90")),
    "shot_hit": dict(cell=(32, 32), anchor=(16, 16), fps=20, loop=False, note="a player's shot lands, flying right", draw=shot_hit),
    "shot_stuck": entry((32, 16), (26, 8), 6, 12, False, "a miss: the shaft in the rock; anchor = where the point went in", stuck,
                        ("arrow", "bolt")),
    "stone_skip": entry((32, 32), (16, 16), 4, 18, False, "1st, 2nd, 3rd bounce of a stone", skip, ("one", "two", "three")),
    "stone_burst": entry((64, 64), (32, 32), 5, 18, False, "the Shatterstone's burst, radius 26", burst),
    "sling_whirl": entry((40, 20), (20, 10), 6, 20, True, "the wound-up cord; anchor = the raised hand", whirl),
    "aim_dot": entry((28, 28), (14, 14), 4, 6, True, "flight preview; lock = bracket on an assisted target", aim_dot,
                     ("line", "end", "lock")),
}
