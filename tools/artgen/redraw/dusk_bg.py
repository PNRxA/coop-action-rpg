"""The Plumbless' parallax (640x360, period 640): an orchid dusk that has no floor.

far  - the evening itself: near black overhead, its last light far *below*, long level bars of cloud, a
       scatter of lights deep down, and head-down towns hung so far off that only their outline is left (opaque)
mid  - three big things on lines: a bell tower hung by its foot, a zigzag stair seen from underneath, a
       winch-house with its counterweight; under them nothing (transparent)
near - dark framing: the underside of an arcade, chains and bobs above, the tips of floating slabs below

The light comes from below and from the right, so undersides and right flanks are the lit ones: that alone
turns the world over. All masonry has its roof at the bottom. Planes are flat, three or four tones each.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from artkit import hx
from backdrop_kit import H, W, X, Y, Canvas, blob, contour, down, path, poly, side, up


def tones(*cols):
    return [hx(c) for c in cols]


AIR = tones("180a20", "210f2a", "2c1537", "391d43", "482850", "5e365e", "724669")      # overhead .. the afterglow
P1 = tones("3c2147", "452850", "57355c")            # the farthest towns: shade, body, lit
P2 = tones("2b1738", "341d41", "4c2e55")            # the nearer ones
LAMP = tones("6e4c66", "a5866f", "e0c98c", "fbf0c0")
M = tones("180f28", "211534", "2e1e44", "4e3860")   # mid layer: shade, body, plane, edge
CORDS = tones("3a2549", "5a4166")
INKY = tones("08050f", "0f0a1a", "1a1229")


def around(x):
    return (X - x + W // 2) % W - W // 2


def box(x, y0, y1, a, b=None):
    """Upright block: from a px left to b px right of x."""
    u = around(x)
    return (u >= -a) & (u <= (a if b is None else b)) & (Y >= y0) & (Y <= y1)


def taper(x, y0, y1, a0, a1, bow=0.0):
    """A roof hanging point down (a1 < a0) or a flare; bow > 0 swells its flanks."""
    t = np.clip((Y - y0) / max(y1 - y0, 1), 0, 1)
    half = np.round(a0 + (a1 - a0) * t + bow * np.round(4 * t * (1 - t), 6))
    return (np.abs(around(x)) <= half) & (Y >= y0) & (Y <= y1)


def joined(m):
    """An edge without its lone pixels: a shallow slope would come out dotted."""
    row = side(m, 1) | side(m, -1)
    near = m | row
    return m & (row | up(near) | down(near))


def plane(c, m, p, x=None, shade=0, edge=None, right=None):
    """A flat plane, darker on its left `shade` px columns, lit along its underside (and its right flank)."""
    c.put(m, p[1])
    if x is not None:
        c.put(m & (around(x) < shade), p[0])
    e = p[-1] if edge is None else edge
    c.put(joined(m & ~up(m)), e)
    c.put(joined(m & ~side(m, -1)), e if right is None else right)


def window(c, x, y, a, h, col, sill=None):
    """An arched window turned over: square at the top, round at the bottom."""
    u = around(x)
    m = (np.abs(u) <= a) & (Y >= y) & (Y <= y + h + np.round((a + 0.6) * np.sqrt(np.clip(1 - (u / (a + 0.6)) ** 2, 0, 1))))
    c.put(m, col)
    if sill is not None:
        c.put((np.abs(u) <= a + 1) & (Y == y - 1), sill)


def hung(c, x, y, parts, p, lights=()):
    """A tower by its parts, downwards: (height, half width at the top, at the bottom). Returns its foot's y."""
    for h, a0, a1 in parts:
        m = taper(x, y, y + h - 1, a0, a1)
        plane(c, m, p, x, -a0 // 3)
        y += h
    for dx, dy, col in lights:
        c.put(box(x + dx, dy, dy + 2, 0, 0), col)
    return y


def cable(c, x, y0, y1, col):
    c.put((around(x) == 0) & (Y >= y0) & (Y <= y1), col)


def bob(c, x, y, h, p):
    a = h * 0.3
    m = poly([(x - a * 0.5, y), (x + a * 0.5, y), (x + a, y + h * 0.26), (x, y + h), (x - a, y + h * 0.26)])
    plane(c, m, p, x, 0)


# --- far ---------------------------------------------------------------------------------------
def bars(c, items, col):
    """Long level lenses of cloud: (x, y, length to the left, to the right, thickness)."""
    for x, y, lf, rt, th in items:
        u = around(x)
        t = np.where(u < 0, -u / lf, u / rt)
        half = th / 2 * np.clip(1 - t, 0, 1) ** 0.55
        step = np.where(((u // 23) % 3) == 0, 1, 0)         # the edge steps, as if cut
        c.put((np.abs(Y - y + step) <= half) & (t < 1), col)


def town(c, x, p, items):
    """A cluster hanging from one slab: (dx, half width, length, roof length, roof half width)."""
    for dx, a, ln, roof, over in items:
        y = hung(c, x + dx, 0 if ln > 60 else 8, [(ln, a, a), (2, over, over), (roof, over - 1, 0)], p)
        cable(c, x + dx, y, y + 4, p[2])


def far():
    c = Canvas()
    c.put(Y >= 0, AIR[0])
    wob = contour([(0, 0), (70, 3), (150, -2), (230, 4), (310, 0), (390, -4), (470, 2), (560, 5)])[None, :]
    for y0, col in ((34, AIR[1]), (84, AIR[2]), (138, AIR[3]), (190, AIR[4]), (234, AIR[5]), (276, AIR[6])):
        c.put(Y >= y0 + wob, col)
    # under the afterglow the evening goes on: it darkens again, slowly
    for y0, col in ((318, AIR[5]), (340, AIR[4])):
        c.put(Y >= y0 - wob, col)
    bars(c, [(120, 86, 140, 90, 7), (420, 82, 110, 160, 6), (600, 92, 70, 60, 5)], AIR[1])
    bars(c, [(40, 60, 90, 120, 5), (330, 104, 120, 90, 6), (560, 130, 100, 130, 7)], AIR[2])
    bars(c, [(210, 142, 150, 110, 8), (500, 150, 90, 80, 5), (90, 176, 120, 100, 6)], AIR[2])
    bars(c, [(380, 184, 150, 130, 8), (30, 206, 110, 120, 6), (250, 222, 90, 120, 6)], AIR[3])
    bars(c, [(560, 214, 130, 100, 7), (150, 246, 130, 160, 8), (440, 252, 110, 90, 6)], AIR[4])
    bars(c, [(330, 282, 170, 120, 7), (610, 270, 90, 110, 6), (90, 292, 90, 130, 5), (480, 306, 120, 100, 6)], AIR[5])
    bars(c, [(210, 260, 60, 80, 3), (520, 240, 50, 90, 3), (20, 252, 70, 50, 3)], AIR[6])

    # the towns, far to near: no roof looks up
    town(c, 82, P1, [(-34, 7, 66, 18, 9), (-18, 5, 88, 12, 6), (-4, 10, 74, 22, 12), (15, 6, 104, 26, 8), (28, 9, 62, 10, 10)])
    town(c, 352, P1, [(-22, 8, 72, 14, 9), (-5, 6, 118, 30, 8), (9, 9, 84, 20, 11), (27, 5, 64, 16, 7)])
    town(c, 520, P1, [(-16, 6, 90, 18, 8), (0, 10, 66, 12, 12), (18, 5, 100, 22, 7), (33, 8, 62, 16, 10)])
    for x, y0, y1 in ((-40, 34, 37), (86, 40, 43), (380, 47, 50), (513, 44, 47)):
        c.put(box((x + 30) % W, y0, y1, 30, 26), P1[1])
        c.put(box((x + 30) % W, y1 + 1, y1 + 1, 30, 26), P1[2])
    town(c, 232, P2, [(-30, 8, 62, 20, 10), (-12, 13, 104, 34, 16), (10, 7, 142, 26, 9), (27, 10, 76, 18, 12)])
    town(c, 612, P2, [(-20, 9, 80, 16, 11), (0, 7, 126, 36, 10), (17, 12, 88, 24, 14), (37, 6, 64, 12, 7)])
    for x, y0, h in ((232, 40, 5), (612, 34, 5)):           # the slab each town hangs from
        m = box(x, y0, y0 + h, 48, 44)
        plane(c, m, P2)
    # tiny lit windows, a few to a town
    for i, (x, y) in enumerate(((66, 60), (80, 52), (97, 82), (97, 96), (110, 48), (347, 74), (347, 98), (361, 66), (379, 52), (504, 70),
                                (520, 54), (538, 80), (219, 66), (221, 90), (242, 78), (242, 112), (242, 126), (259, 60), (592, 66),
                                (612, 88), (612, 104), (629, 70), (627, 82))):
        c.put(box(x, y, y + 1 + i % 2, 0, i % 3 == 0), LAMP[1 if i % 4 else 2])
    # plumb lines out of the towns, dead straight, down into the light
    for x, y0, y1, h in ((170, 0, 214, 12), (242, 170, 262, 9), (424, 0, 186, 14), (456, 0, 128, 9), (612, 166, 246, 10), (302, 0, 152, 8)):
        cable(c, x, y0, y1, P2[2] if y0 or y1 > 150 else P1[2])
        bob(c, x, y1, h, P2)

    # the lights below: single ones first, then streets of them, faint, as seen from very high up
    for i in range(96):
        x, r = int(R.hash01(i, 3) * W), R.hash01(i, 5)
        y = 238 + int(118 * (1 - r * r))
        k = 1 if y < 286 else 2 if R.hash01(i, 9) < 0.45 else 1
        c.put(box(x, y, y, 0, 0), LAMP[k])
        if k == 2 and i % 3 == 0:
            c.put(box(x, y, y, 1, 1) | box(x, y - 1, y + 1, 0, 0), LAMP[1])
            c.put(box(x, y, y, 0, 0), LAMP[3])
    for x0, y0, n, dx, dy in ((40, 330, 13, 7, 0.9), (52, 344, 9, 9, -0.4), (236, 338, 15, 6, -0.7), (300, 348, 8, 8, 0.3), (420, 334, 11, 8, 0.8),
                              (548, 346, 12, 7, -1.0), (470, 322, 6, 6, 0.6)):
        for k in range(n):
            if R.hash01(x0, k) < 0.24:
                continue
            c.put(box((x0 + k * dx + int(R.hash01(k, x0) * 3)) % W, int(y0 + k * dy), int(y0 + k * dy), 0, 0), LAMP[2 if k % 3 else 1])
    c.a[..., 3] = 255
    return c.a


# --- mid ---------------------------------------------------------------------------------------
def halo(c, x, y, r):
    d = np.hypot(around(x), Y - y)
    e = c.a[..., 3] == 0
    c.put(e & (d < r), (*LAMP[2][:3], 20))
    c.put(e & (d < r * 0.6), (*LAMP[2][:3], 44))


def courses(c, m, x, y0, col, step=9):
    """A few stones picked out on a wall: short pieces of bed joints, never all of them."""
    for k in range(40):
        y = y0 + k * step
        u = int((R.hash01(k, x) - 0.5) * 30)
        c.put(m & (Y == y) & (np.abs(around(x + u)) <= 3 + int(R.hash01(x, k) * 5)), col)


def bell_tower(c, x):
    """Hung by its foot on two cables: shaft, string courses, an open belfry with its bell standing on
    its crown, and a long roof that ends in a lamp."""
    shaft = taper(x, 0, 118, 27, 24)
    plane(c, shaft, M, x, -9)
    c.put(shaft & (around(x) > 14), M[2])
    c.put(shaft & ~side(shaft, -1), M[3])
    courses(c, shaft & (around(x) < 13), x, 12, M[0], 11)
    for y, a in ((40, 27), (92, 27), (118, 31)):
        plane(c, box(x, y, y + 4, a), M, x, -a // 3)
    window(c, x - 2, 54, 5, 15, M[0], M[2])
    window(c, x - 2, 58, 2, 10, LAMP[1])
    c.put(box(x - 2, 54, 74, 0, 0), M[0])
    window(c, x + 2, 14, 3, 10, M[0], M[2])
    # belfry: two piers, the dark between them open to the dusk
    for dx, a in ((-20, 7), (20, 6)):
        m = box(x + dx, 123, 158, a)
        plane(c, m, M, x + dx, -2, right=M[3] if dx > 0 else M[2])
    arch = box(x, 123, 128, 14) & ~taper(x, 123, 131, 9, 13)
    c.put(arch, M[1])
    c.put(box(x, 123, 133, 0, 0), M[0])
    bell = taper(x, 134, 138, 3, 6) | taper(x, 138, 150, 6, 9) | box(x, 150, 152, 11)
    plane(c, bell, M, x, -2)
    c.put(box(x, 153, 156, 1), M[3])
    plane(c, box(x, 159, 164, 32), M, x, -12)
    roof = taper(x, 165, 226, 27, 2, bow=-3)
    plane(c, roof, M, x, -5)
    for k, y in enumerate((177, 190, 203)):                 # ribs of its slates
        c.put(roof & (Y == y) & (around(x) > -6 + k), M[2])
    cable(c, x, 227, 236, M[3])
    lamp(c, x, 237)


def lamp(c, x, y, r=13):
    c.put(box(x, y, y + 7, 3), M[0])
    c.put(box(x, y + 1, y + 6, 2), LAMP[2])
    c.put(box(x, y + 2, y + 5, 1), LAMP[3])
    c.put(box(x, y + 8, y + 9, 1), M[3])
    halo(c, x, y + 4, r)


def flight(c, x0, y0, n, d, step=8, rise=7):
    """One flight, turned over: smooth on top, its steps on the underside. d: +1 falls to the right."""
    pts = [(x0, y0 - 9)]
    under = []
    for k in range(n):
        a, y = x0 + d * k * step, y0 + k * rise
        under += [(a, y + 3), (a + d * (step - 1), y + 3)]
    end = (x0 + d * n * step, y0 + n * rise)
    m = poly(pts + [(end[0], end[1] - 9), (end[0], end[1] - 2)] + under[::-1])
    c.put(m, M[1])
    c.put(m & ~up(m), M[3])
    c.put(m & down(m) & ~down(m, 3) & ~up(m, 200), M[2])
    # the rail hangs under the steps
    for k in range(0, n, 2):
        a, y = x0 + d * (k * step + step // 2), y0 + k * rise
        c.put(box(a, y + 4, y + 15, 0, 0), M[2])
    rail = path([(x0 + d * 3, y0 + 15), (end[0] - d * 3, end[1] + 9)], 1, smooth=False)
    c.put(rail, M[3])
    return end


def stair(c, x):
    """A stair that climbs downwards: three flights between landings, each landing hung on its own lines."""
    y = 34
    for lx, ly, a in ((x - 62, y, 17), (x + 28, y + 56, 17), (x - 46, y + 112, 17)):
        for dx in (-12, 12):
            cable(c, lx + dx, 0, ly - 9, CORDS[1] if dx > 0 else CORDS[0])
    e = flight(c, x - 46, y, 7, 1)
    flight(c, x + 12, y + 56, 6, -1, step=8, rise=7)
    flight(c, x - 30, y + 112, 5, 1)
    for lx, ly, a in ((x - 62, y, 17), (x + 28, y + 56, 17), (x - 46, y + 112, 17), (x + 24, y + 154, 14)):
        m = box(lx, ly - 9, ly - 1, a)
        plane(c, m, M, lx, -8)
        for dx in (-12, 12):
            c.put(box(lx + dx, ly, ly + 3, 1), M[2])
    cable(c, x + 34, y + 160, y + 172, M[3])
    del e
    lamp(c, x + 34, y + 173, 11)


def winch_house(c, x):
    """A small house hung roof down on one great line, and the block of lead that keeps it there."""
    cable(c, x, 0, 60, CORDS[1])
    cable(c, x - 1, 0, 60, CORDS[0])
    plane(c, taper(x, 58, 68, 3, 30), M, x, -4)
    wall = box(x, 69, 104, 27)
    plane(c, wall, M, x, -10)
    c.put(wall & (around(x) > 16), M[2])
    courses(c, wall & (around(x) < 15), x, 76, M[0], 8)
    window(c, x + 6, 78, 5, 11, M[0], M[2])
    window(c, x + 6, 80, 3, 9, LAMP[2])
    c.put(box(x + 6, 78, 95, 0, 0) | box(x + 6, 85, 85, 4), M[0])
    window(c, x - 12, 84, 3, 7, M[0], M[2])
    plane(c, box(x, 105, 109, 34), M, x, -12)
    roof = taper(x, 110, 138, 31, 9)
    plane(c, roof, M, x, -6)
    for k, y in enumerate((117, 124, 131)):
        c.put(roof & (Y == y) & (around(x) > -8 + 2 * k), M[2])
    chimney = box(x - 17, 110, 146, 4)
    plane(c, chimney, M, x - 17, -1)
    c.put(box(x - 17, 147, 149, 6), M[2])
    # the arm, its wheel and the counterweight
    arm = poly([(x + 26, 66), (x + 74, 58), (x + 74, 62), (x + 26, 73)])
    plane(c, arm, M)
    wheel = (np.hypot(around(x + 74), Y - 62) < 10)
    c.put(wheel, M[1])
    c.put(wheel & (np.hypot(around(x + 74), Y - 62) > 7.4), M[2])
    c.put(wheel & ~up(wheel), M[3])
    c.put(np.hypot(around(x + 74), Y - 62) < 3, M[3])
    cable(c, x + 84, 0, 62, CORDS[0])
    cable(c, x + 65, 62, 150, CORDS[1])
    w = box(x + 65, 150, 154, 6) | taper(x + 65, 155, 163, 8, 15) | box(x + 65, 164, 186, 15) | taper(x + 65, 187, 196, 15, 10)
    plane(c, w, M, x + 65, -6)
    for y in (167, 183):
        c.put(box(x + 65, y, y, 15), M[2])
    c.stamp(["..#..", "..#..", ".###.", ".###.", "..#.."], x + 64, 172, {"#": M[3]})


def slab(c, x, y, a, h, lines=()):
    """A loose piece of street, adrift: paved flat on top, broken off in courses underneath."""
    m = box(x, y, y + 3, a) | box(x + a * 0.08, y + 4, y + 4 + h // 3, int(a * 0.86)) | box(x - a * 0.12, y + 4, y + 3 + 2 * h // 3, int(a * 0.6))
    m |= box(x - a * 0.2, y + 4, y + h, int(a * 0.3))
    plane(c, m, M, x, -a // 3)
    c.put(box(x, y, y, a), M[2])
    c.put(m & (Y == y + 4) & (around(x) > -a // 3), M[0])
    for dx in lines:
        cable(c, x + dx, 0, y - 1, CORDS[abs(dx) % 2])


def mid():
    c = Canvas()
    for x, y1, h in ((30, 176, 17), (246, 250, 22), (392, 148, 14), (560, 226, 18)):         # behind everything
        cable(c, x, 0, y1, CORDS[1])
        bob(c, x, y1, h, M)
    bell_tower(c, 132)
    stair(c, 322)
    winch_house(c, 488)
    slab(c, 214, 292, 26, 13)
    slab(c, 418, 262, 20, 11, (-12, 12))
    slab(c, 596, 306, 30, 14)
    slab(c, 40, 262, 15, 9)
    # a piece of railing still stands on one of them, a lamp post head-down under another
    for x in (582, 590, 598, 606):
        c.put(box(x, 296, 304, 0, 0), M[2])
    c.put(box(594, 295, 295, 14), M[3])
    cable(c, 206, 305, 316, M[2])
    lamp(c, 206, 317, 10)
    return c.a


# --- near --------------------------------------------------------------------------------------
def near():
    c = Canvas()
    # the underside of an arcade, broken off twice
    lip = contour([(0, 17), (70, 17), (96, 17), (118, 9), (170, 6), (250, 8), (300, 17), (380, 17), (430, 17), (452, 10), (520, 6), (580, 8), (610, 17)],
                  smooth=False)
    m = Y < lip[None, :]
    for x in (4, 40, 76, 318, 354, 390, 426, 626):          # pendants between its arches
        m |= taper(x, 14, 22, 9, 5) | box(x, 22, 27, 4) | taper(x, 27, 34, 6, 0)
    c.put(m, INKY[0])
    c.put(m & ~up(m) & (Y > 12), INKY[2])
    for x, y1, h in ((58, 84, 20), (338, 58, 15), (444, 112, 24)):
        cable(c, x, 0, y1, INKY[0])
        cable(c, x + 1, 0, y1, INKY[1])
        bob(c, x, y1, h, (INKY[0], INKY[1], INKY[2]))
    for k in range(9):                                      # a chain, links face on and edge on by turns
        y = 6 + k * 8
        ring = box(118, y, y + 6, 2) & ~box(118, y + 2, y + 4, 0)
        c.put(ring if k % 2 == 0 else box(118, y - 1, y + 7, 0), INKY[0])
    hook = path([(118, 76), (118, 84), (123, 90), (128, 86), (127, 81)], 3, 1)
    c.put(hook, INKY[0])
    swag = path([(452, 8), (490, 40), (540, 46), (586, 6)], 2)
    c.put(swag, INKY[0])
    # loose stones at the very bottom, coming up
    for x, y, a, h in ((36, 344, 30, 14), (92, 352, 12, 7), (268, 350, 18, 9), (430, 346, 26, 12), (478, 353, 10, 6), (570, 349, 20, 10)):
        s = box(x, y, y + h, a) | box(x - a // 5, y - 3, y, a // 2)
        c.put(s, INKY[0])
        c.put(s & ~down(s), INKY[2])
    return c.a


BACKGROUNDS = {"dusk_bg_far": far, "dusk_bg_mid": mid, "dusk_bg_near": near}
