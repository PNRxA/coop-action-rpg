"""What belongs to the treasure charts (docs/CHARTS.md): the cache in the ground, the two icons, and the
furnishings that were put by with Halfpace."""
from __future__ import annotations

import artkit as K
from artkit import CRIMSON, EARTH, EMBER, GOLD, INK, LEATHER, STEEL, STONE, WOOD
from icon_kit import PAPER, RED, item, key

R = K.R
Spr = K.Spr


def part(s, m, ramp, mid=3, light=4, dark=2):
    """A flat piece with its ink, lit from above."""
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, ramp[mid])
    s.put(m & ~R.shift(m, 0, 1), ramp[light])
    s.put(m & ~R.shift(m, 0, -1), ramp[dark])
    return m


# --- the cache -------------------------------------------------------------------------------
def mound(s):
    """The earth that came out of the hole, on both sides of it."""
    m = s.poly([(3, 32), (4, 28), (7, 26), (11, 28), (20, 28), (24, 25), (27, 27), (29, 32)])
    s.put(R.dilate(m) & ~m & s.rect(0, 0, 31, 31), INK)
    s.put(m, EARTH[2])
    s.put(m & ~R.shift(m, 0, 1), EARTH[4])
    s.put(s.rect(5, 29, 8, 30) | s.rect(23, 28, 26, 29), EARTH[3])
    s.put(s.rect(11, 30, 21, 31), EARTH[1])


def box(s, y):
    m = part(s, s.rect(8, y, 23, 29), LEATHER)
    s.put(s.rect(8, y + 4, 23, y + 4), LEATHER[1])
    for x in (11, 20):                      # two straps
        s.put(s.rect(x, y, x, 29), LEATHER[1])
        s.put(s.rect(x + 1, y, x + 1, 29), LEATHER[5])
    return m


def cache(step):
    """A tin-cornered case wrapped for the long run, tied with string; step: closed, 0..3, open."""
    s = Spr(32)
    lift = {"closed": 0, 0: -1, 1: 4, 2: 7, 3: 6, "open": 6}[step]
    if step in ("closed", 0):
        y = 17 - lift
        box(s, y)
        knot = s.rect(15, y - 2, 16, y + 1)
        s.put(R.dilate(knot) & ~knot, INK)
        s.put(knot, PAPER[4])
        s.put(s.rect(8, y + 2, 23, y + 2), PAPER[3])
        part(s, s.rect(17, y + 4, 21, y + 7), PAPER)            # a label on it
        s.put(s.rect(18, y + 6, 20, y + 6), EARTH[1])
    else:
        lid = s.poly([(7, 19 - lift), (24, 19 - lift), (23, 13 - lift), (8, 13 - lift)])
        part(s, lid, LEATHER, 2, 4, 1)
        s.put(s.rect(9, 15 - lift, 22, 17 - lift), PAPER[2])    # lined with a chart
        s.put(s.line((11, 16 - lift), (15, 16 - lift)), EARTH[2])
        box(s, 21)
        s.put(s.rect(9, 20 - lift, 22, 20), LEATHER[1])
        glow = s.rect(9, 18, 22, 20) if step == "open" else s.poly([(9, 20), (22, 20), (20, 14 - lift // 2), (11, 14 - lift // 2)])
        s.put(glow, GOLD[3])
        s.put(s.rect(11, 19, 20, 20), GOLD[5])
    mound(s)
    return s


PROPS = {"chart_cache": lambda: {
    "closed": [cache("closed")], "opening": [cache(k) for k in range(4)], "open": [cache("open")]}}


# --- icons -----------------------------------------------------------------------------------
ICONS = {
    # A sheet that wants to roll up again: a coast of rock, and the cross.
    "chart": lambda: item(key(a=PAPER, g=EARTH, r=RED), """
................
................
..ddd......ddd..
.dbeedddddddbed.
.cbeeeeeeeeebec.
..ceehheeeeeec..
..ceghhheeeeec..
..ceeeeeesesec..
..ceehheeeseec..
..cehhhhesesec..
..cehhhhhheeec..
.cbeeeeeeeeebec.
.dbeedddddddbed.
..ccc......ccc..
................
................"""),
    # A corner of one, torn across.
    "chart_scrap": lambda: item(key(a=PAPER, g=EARTH, r=RED), """
................
................
..ddddddddd.....
..deeeeeeeed....
..deeeeeeeed....
..dehheeeeed....
..deghheeec.....
..deeeeehhe.....
..deeeehhe......
..deeeeee.......
..deeeec........
..deeed.........
..deec..........
..dcc...........
................
................"""),
}


# --- for the room ----------------------------------------------------------------------------
def pinned_scraps():
    """A board with four corners that nearly fit, and a thread from pin to pin; 40x32."""
    s = Spr(40, 32)
    frame = s.rect(1, 1, 38, 30)
    part(s, frame, WOOD, 3, 5, 1)
    s.put(s.rect(4, 4, 35, 27), EARTH[2])
    s.put(s.rect(4, 4, 35, 4), EARTH[1])
    for pts, marks in (
            ([(6, 6), (18, 6), (17, 11), (14, 13), (6, 14)], ((8, 9, 13, 9), (8, 11, 11, 11))),
            ([(21, 6), (34, 7), (33, 14), (24, 14), (20, 11)], ((25, 11, 31, 11), (27, 9, 29, 9))),
            ([(6, 17), (14, 16), (18, 19), (17, 26), (7, 25)], ((9, 22, 14, 22), (9, 20, 11, 20))),
            ([(22, 17), (33, 17), (34, 25), (21, 26)], ((24, 23, 31, 23), (29, 21, 31, 21)))):
        m = part(s, s.poly(pts), PAPER)
        for x0, y0, x1, y1 in marks:
            s.put(s.rect(x0, y0, x1, y1) & m, EARTH[2])
    s.put(s.line((12, 8), (29, 9)) | s.line((29, 9), (12, 19)) | s.line((12, 19), (27, 19)), CRIMSON[3])
    for x, y in ((12, 8), (29, 9), (12, 19), (27, 19)):
        s.put(s.rect(x, y, x + 1, y + 1), CRIMSON[4])
    return s


def short_stool():
    """A stool for somebody with very short legs, and the staff they measured with; 24x32."""
    s = Spr(24, 32)
    staff = s.rect(18, 2, 20, 30)
    part(s, staff, WOOD, 3, 5, 1)
    for y in range(4, 30, 5):
        s.put(s.rect(18, y, 20, y + 1), PAPER[4] if (y // 5) % 2 else CRIMSON[3])
    for x0, x1 in ((4, 2), (13, 15)):
        m = s.limb([(x0, 25), (x1, 31)], 1.1, 1.1)
        part(s, m, WOOD, 2, 3, 1)
    part(s, s.rect(1, 22, 16, 24), WOOD, 3, 5, 2)
    part(s, s.poly([(2, 21), (4, 18), (13, 18), (15, 21)]), LEATHER, 3, 4, 2)
    return s


def somebodys_box():
    """One that was fetched after all, with the earth still on it and the spade beside it; 40x40."""
    s = Spr(40)
    heap = s.poly([(1, 40), (4, 36), (12, 34), (30, 35), (37, 37), (39, 40)])
    s.put(R.dilate(heap) & ~heap, INK)
    s.put(heap, EARTH[2])
    s.put(heap & ~R.shift(heap, 0, 1), EARTH[4])
    part(s, s.limb([(33, 4), (31, 25)], 1.0, 1.0), WOOD, 3, 5, 1)          # the spade, stuck in
    part(s, s.rect(30, 2, 36, 4), WOOD, 3, 5, 1)
    part(s, s.poly([(27, 24), (35, 25), (34, 34), (30, 37), (27, 33)]), STEEL, 3, 4, 2)
    part(s, s.rect(5, 23, 24, 35), LEATHER)
    part(s, s.poly([(4, 22), (5, 18), (8, 16), (21, 16), (24, 18), (25, 22)]), LEATHER, 3, 5, 2)
    for x in (8, 20):
        s.put(s.rect(x, 17, x + 1, 35), STEEL[3])
        s.put(s.rect(x, 17, x, 35), STEEL[4])
    part(s, s.rect(13, 21, 16, 26), GOLD, 3, 4, 2)
    s.put(s.rect(14, 23, 15, 24), INK)
    s.put(s.rect(6, 33, 11, 35) | s.rect(18, 34, 23, 35), EARTH[3])
    return s


FURNISH = {"pinned_scraps": pinned_scraps, "short_stool": short_stool, "somebodys_box": somebodys_box}
