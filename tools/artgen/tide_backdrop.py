"""The Slackwater's parallax (640x360, period 640): a sunless sea seen from inside a vast cave.

far  - three cave mouths one behind the other, opening on a still black sea; along its far shore
       a low line of drowned lights and what is left of a harbour town (opaque)
mid  - a wrecked lantern-boat, a jetty, a leaning lighthouse on its rock (transparent)
near - dark framing: nets and stalactites above, kelp below (transparent)

Flat planes of three tones each (shade / body / lit edge), every plane one step darker and
greener than the one behind it. The playfield is lighter and red; nothing here competes with it.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import artkit as K
import backdrop_kit as BK
from palette import hx
from backdrop_kit import H, W, X, Y, Canvas, Frame, contour, down, interp, path, poly, side, up

HORIZON = 198


def tones(*cols):
    return [hx(c) for c in cols]


AIR = tones("0c2a27", "113630", "17443b", "1f5347")        # the glow over the water, outside in
P1 = tones("0d2c29", "113430", "1b463c")                    # farthest cave mouth and the far shore
P2 = tones("081f1d", "0b2724", "143832")                    # middle cave mouth, sea stacks
P3 = tones("051514", "071b1a", "0e2b27")                    # nearest cave mouth
SEA = tones("030c0c", "051312", "081b19", "0c2623", "12332d")
LAMP = tones("35582a", "6c9a2c", "b8e04a", "e6ff80")
M = tones("081c1b", "0e2a27", "173c36", "2a5a4e")           # mid layer: shade, body, plane, edge
INKY = tones("020808", "061413", "0b211e")


def lit(c, m, col, right=None):
    """Light on the upward edges of a plane and, if given, down its right-hand edges."""
    c.put(m & ~down(m), col)
    if right is not None:
        c.put(m & ~side(m, -1), right)


def runs(m, n=7):
    """The parts of an edge mask that run at least n pixels up and down: steep flanks only."""
    core = m.copy()
    for k in range(1, n):
        core &= down(m, k)
    out = core.copy()
    for k in range(1, n):
        out |= up(core, k)
    return out


def mouth(c, roof, legs, p, teeth=()):
    """One cave mouth: a rock roof line, stone legs standing in the sea, stalactites."""
    y = contour(roof)
    m = Y < y[None, :]
    for pts in legs:
        m |= BK.blob(pts) & (Y <= HORIZON + 60)
    for x, ln, w in teeth:
        t = y[x % W] - 4
        m |= poly([(x - w, t), (x + w, t), (x + w * 0.4, t + ln * 0.5), (x + 1, t + ln), (x - w * 0.4, t + ln * 0.45)])
    c.put(m, p[1])
    # light comes up from the water and from the right: under-edges and right flanks catch it
    c.put(runs(m & ~side(m, -2) & (Y > 40)), p[2])
    c.put(runs(m & ~side(m, 3) & (Y > 40)), p[0])
    return m


def roofs(c, items, p):
    """The far harbour: (x, width, wall height, roof) with g gable, l lean-to, t tower, c crane."""
    for x, w, h, kind in items:
        f = Frame(x, HORIZON)
        a = w // 2
        if kind == "c":
            m = f.box(-1, 0, 0, h) | poly([(x - 1, HORIZON - h), (x + w, HORIZON - h - 5), (x + w, HORIZON - h - 4), (x, HORIZON - h + 2)])
        else:
            rise = {"g": np.maximum(0, (a + 1 - np.abs(f.u)) * 2 // 3), "l": np.maximum(0, (a + f.u) // 3),
                    "t": np.maximum(0, (a - np.abs(f.u)) * 2)}[kind]
            m = (np.abs(f.u) <= a) & (f.h >= 0) & (f.h <= h + rise)
        c.put(m, p[1])
        c.put(m & (f.u < -a // 3), p[0])
        lit(c, m, p[2])


def far():
    c = Canvas()
    # the glow: four flat steps whose borders are broken like far-off rock
    c.put(Y >= 0, AIR[0])
    jag = interp([(0, 0), (40, 6), (44, -4), (96, 3), (100, 10), (150, 4), (155, -6), (214, 0), (218, 9), (270, 5), (276, -5),
                  (330, 2), (334, 11), (392, 6), (398, -3), (450, 3), (455, 10), (512, 2), (516, -7), (580, 0), (584, 8),
                  (640, 0)], np.arange(W))
    for k, (rx, ry) in enumerate(((300, 118), (214, 78), (132, 46))):
        d1 = (X - 356 + W // 2) % W - W // 2
        d2 = (X - 60 + W // 2) % W - W // 2
        yy = Y + (jag * (1 - 0.25 * k))[None, :] - HORIZON
        c.put(((d1 / rx) ** 2 + (yy / ry) ** 2 < 1) | ((d2 / (rx * 0.45)) ** 2 + (yy / (ry * 0.6)) ** 2 < 1), AIR[k + 1])

    # the sea first, so the stone legs stand in it: a broad path of paler water under the glow
    c.put(Y >= HORIZON, SEA[2])
    for col, half, reach in ((SEA[3], 210, 52), (SEA[4], 120, 26)):
        for y in range(HORIZON, HORIZON + reach):
            t = (y - HORIZON) / reach
            step = (y - HORIZON) // 3
            wob = (R.hash01(step, half) - 0.5) * 34
            w = half * (1 - 0.72 * t)
            c.put((Y == y) & (np.abs((X - 356 - wob + W // 2) % W - W // 2) < w), col)
    for y0, col in ((256, SEA[1]), (306, SEA[0])):
        e = contour([(0, y0), (60, y0 + 5), (150, y0 - 2), (240, y0 + 6), (330, y0 + 2), (430, y0 + 8), (520, y0), (590, y0 - 4)])
        c.put(Y >= e[None, :], col)
        for i in range(9):                       # the border of a tone breaks up into long flat ripples
            x = int(R.hash01(i, y0) * W)
            yy = e[x] - 3 - int(R.hash01(i, y0, 1) * 9)
            ln = 16 + int(R.hash01(i, y0, 2) * 34)
            c.put((Y == yy) & ((X - x) % W < ln), col)

    # far shore: a low town under the lights
    shore = contour([(0, 193), (50, 191), (110, 196), (170, 199), (230, 197), (290, 193), (350, 191), (420, 192), (480, 196),
                     (540, 200), (590, 196)])
    m = (Y >= shore[None, :]) & (Y < HORIZON)
    c.put(m, P1[1])
    lit(c, m, P1[2])
    roofs(c, [(18, 14, 9, "g"), (34, 10, 14, "t"), (52, 18, 7, "l"), (70, 12, 10, "g"), (88, 14, 16, "c"), (262, 14, 6, "l"),
              (280, 16, 10, "g"), (296, 8, 19, "t"), (314, 20, 9, "g"), (334, 14, 14, "g"), (352, 22, 8, "l"), (374, 9, 25, "t"),
              (392, 18, 11, "g"), (412, 14, 8, "g"), (428, 18, 20, "c"), (452, 14, 8, "l"), (470, 12, 5, "g"), (612, 14, 7, "g")], P1)

    # cave mouths, far to near
    mouth(c, [(0, 78), (60, 92), (130, 116), (180, 128), (214, 118), (262, 92), (320, 78), (380, 74), (440, 86), (500, 112),
              (540, 124), (586, 104)],
          [[(150, 100), (212, 96), (204, 136), (196, 164), (206, 190), (214, 203), (158, 203), (166, 180), (170, 150), (160, 126)],
           [(506, 96), (566, 96), (552, 134), (544, 166), (552, 192), (558, 203), (516, 203), (524, 178), (522, 146), (514, 122)]],
          P1, ((286, 26, 5), (300, 15, 4), (418, 30, 5), (74, 28, 6), (88, 14, 4), (20, 20, 4)))
    mouth(c, [(0, 62), (70, 50), (140, 60), (220, 64), (262, 84), (300, 60), (370, 40), (440, 38), (520, 50), (590, 74)],
          [[(232, 40), (300, 30), (284, 82), (272, 124), (274, 168), (286, 204), (292, 216), (224, 216), (238, 190), (244, 150),
            (242, 110), (238, 76)],
           [(584, 50), (650, 50), (640, 92), (630, 132), (632, 180), (640, 210), (644, 218), (588, 218), (598, 196), (604, 150),
            (598, 110)]],
          P2, ((112, 40, 7), (128, 20, 5), (342, 30, 6), (468, 46, 8), (484, 24, 5), (540, 26, 5)))
    # what stands in the water throws a dark, broken reflection
    for x0, x1, y0, n, col in ((156, 212, 203, 18, SEA[2]), (516, 560, 203, 16, SEA[2]), (222, 294, 216, 44, SEA[1]),
                               (586, 646, 218, 40, SEA[1])):
        for k in range(n):
            if k % 7 == 5:
                continue
            o = int(round((R.hash01(k // 3, x0) - 0.5) * 6))
            s = int(k * 0.35)
            c.put((Y == y0 + k) & ((X - x0 - o - s) % W < x1 - x0 - 2 * s), col)
    for x, y, w, h in ((118, 212, 13, 24), (134, 214, 8, 10), (478, 214, 16, 32), (460, 216, 9, 13)):       # sea stacks
        s = poly([(x - w, y), (x - w * 0.7, y - h * 0.55), (x - w * 0.2, y - h), (x + w * 0.3, y - h * 0.86),
                  (x + w * 0.5, y - h * 0.4), (x + w, y)])
        c.put(s, P2[1])
        c.put(s & ~side(s, 3), P2[0])
        lit(c, s, P2[2], P2[2])
        for k in range(h // 2):
            if k % 5 != 3:
                c.put((Y == y + 1 + k) & ((X - x + w - k // 2) % W < 2 * w - k), SEA[1])

    # the drowned lights
    lamps = [(18, 188, 1), (36, 181, 1), (57, 190, 0), (72, 186, 0), (101, 193, 1), (270, 190, 0), (283, 186, 1), (297, 176, 1),
             (318, 188, 0), (336, 183, 1), (357, 188, 0), (374, 170, 2), (394, 186, 0), (415, 189, 1), (434, 191, 0), (456, 189, 1),
             (612, 190, 1), (146, 197, 0), (228, 196, 0), (246, 197, 1), (497, 196, 0), (573, 196, 1)]
    for x, y, big in lamps:
        if big == 2:
            c.swap(((X - x) ** 2 + (Y - y) ** 2) < 60, [(AIR[3], hx("2f6a4a")), (AIR[2], hx("275a42")), (P1[1], hx("1d4a36"))])
        c.put((np.abs(X - x) <= (big > 0)) & (np.abs(Y - y) <= (big > 0)), LAMP[1] if big else LAMP[2])
        c.put((X == x) & (Y == y), LAMP[3] if big else LAMP[2])
        if big:
            c.put((X == x) & (np.abs(Y - y) <= 1), LAMP[2 if big == 1 else 3])
    afloat = [(66, 232, 1), (196, 226, 0), (322, 222, 0), (346, 238, 1), (404, 228, 0), (427, 250, 1), (574, 240, 0), (508, 232, 0)]
    for x, y, big in afloat:                    # and the ones adrift on the water
        c.put((np.abs(X - x) <= 1) & (np.abs(Y - y) <= big), LAMP[1])
        c.put((X == x) & (np.abs(Y - y) <= big), LAMP[3] if big else LAMP[2])
    for i, (x, y, big) in enumerate([(a, HORIZON + 1, b) for a, _, b in lamps if a not in (146, 228, 497)]
                                    + [(a, b + 3, d) for a, b, d in afloat]):
        n = (3, 6, 10)[big]                      # reflections: a few level strokes, wider and dimmer
        yy = y + 1
        for k in range(n):
            half = 1 + (k * 2) // 3 if big else 1
            o = int(round((R.hash01(i, k, 7) - 0.5) * (1 + k * 0.6)))
            c.put((Y == yy) & (np.abs(X - x - o) <= half), LAMP[1] if k < (1 + big) else LAMP[0] if k < n * 0.7 else hx("1b3a24"))
            yy += 2 + k // 2

    mouth(c, [(0, 30), (60, 18), (130, 26), (190, 34), (260, 22), (330, 12), (400, 16), (470, 20), (530, 30), (580, 44), (612, 42)],
          [], P3, ((44, 34, 7), (58, 18, 4), (206, 54, 9), (222, 26, 5), (392, 24, 5), (546, 40, 7), (596, 62, 10), (612, 30, 5)))
    c.a[..., 3] = 255
    return c.a


# ---------------------------------------------------------------------------
# Mid
# ---------------------------------------------------------------------------

def plane(c, m, body=1, edge=3, right=None):
    c.put(m, M[body])
    lit(c, m, M[edge], None if right is None else M[right])


def halo(c, x, y, r):
    """Two flat rings of light on the empty parts (real translucency, so the far layer shows)."""
    d = np.hypot((X - x + W // 2) % W - W // 2, Y - y)
    e = c.a[..., 3] == 0
    c.put(e & (d < r), (*LAMP[1][:3], 26))
    c.put(e & (d < r * 0.6), (*LAMP[1][:3], 54))


def lamp(c, x, y, r=9):
    """A small hanging lantern."""
    c.put((np.abs(X - x) <= 2) & (np.abs(Y - y) <= 3), M[0])
    c.put((np.abs(X - x) <= 1) & (np.abs(Y - y) <= 2), LAMP[2])
    c.put((X == x) & (np.abs(Y - y) <= 1), LAMP[3])
    c.put((np.abs(X - x) <= 2) & (Y == y - 4), M[3])
    halo(c, x, y, r)


def streaks(c, x, y, n, seed):
    for k in range(n):
        half = 1 + k // 2
        o = int(round((R.hash01(seed, k) - 0.5) * (1 + k * 0.5)))
        c.put((Y == y) & (np.abs(X - x - o) <= half), LAMP[1] if k < n // 3 else LAMP[0])
        y += 3 + k // 3


def reflect(c, x0, x1, wl, depth):
    """The drawing above the water line, turned over, one flat dark tone, cut by still ripples."""
    src = c.a[..., 3] == 255
    for k in range(depth):
        if k % 6 == 4 or (k > depth * 0.6 and k % 3 == 1):
            continue
        row = src[max(0, wl - 1 - int(k * 1.6))].copy()
        inside = (np.arange(W) - x0) % W < x1 - x0
        o = int(round((R.hash01(k // 2, x0) - 0.5) * 4))
        m = np.roll(row & inside, o) & (c.a[wl + k, :, 3] == 0)
        c.a[wl + k, m] = (*SEA[0][:3], 215)


def hulk(c, ox, wl):
    """A lantern-boat, wrecked and heeled: planked bow with its curled prow, bare ribs aft."""
    def q(pts):
        return [(ox + x, wl + y) for x, y in pts]
    # far ribs, then the mast and its rag of sail
    for i, (x, h) in enumerate(((-66, 26), (-50, 33), (-34, 36), (-18, 30))):
        c.put(path(q([(x + 8, -6), (x + 2, -h * 0.55), (x + 7, -h)]), 3, 2), M[0])
    mast = path(q([(12, -10), (22, -58), (30, -104)]), 5, 3, smooth=False)
    c.put(mast, M[1])
    c.put(mast & ~side(mast, -1), M[2])
    yard = path(q([(-6, -86), (24, -78), (60, -64)]), 2, 2, smooth=False)
    c.put(yard, M[1])
    sail = poly(q([(26, -76), (58, -64), (54, -46), (47, -50), (44, -34), (36, -42), (31, -30), (27, -44)]))
    c.put(sail, M[1])
    c.put(sail & poly(q([(26, -76), (40, -71), (36, -42), (31, -30), (27, -44)])), M[0])
    lit(c, sail, M[2])
    for a, b in (((30, -103), (92, -44)), ((30, -103), (-58, -34))):
        c.put(path(q([a, b]), 1, smooth=False), M[1])
    # hull: belly, sheer strake, stem curling over
    hull = poly(q([(-78, 0), (-84, -9), (-70, -13), (-30, -9), (20, -12), (56, -21), (74, -36), (82, -54), (88, -58), (96, -56), (98, -48),
                   (92, -46), (90, -30), (78, -10), (62, 0)]))
    c.put(hull, M[1])
    c.put(hull & poly(q([(-84, 0), (-84, -5), (0, -4), (60, -8), (74, 0)])), M[0])
    sheer = poly(q([(-84, -9), (-70, -13), (-30, -9), (20, -12), (56, -21), (74, -36), (82, -54), (88, -58), (88, -52), (79, -32), (60, -16),
                    (22, -7), (-30, -5), (-70, -8)]))
    c.put(sheer & hull, M[2])
    lit(c, hull, M[3])
    hole = poly(q([(-22, -4), (-14, -10), (-4, -9), (0, -4), (-6, 0), (-18, 0)]))
    c.put(hole, INKY[0])
    c.put(path(q([(-60, -4), (-24, -2)]), 1), M[0])
    for x, h in ((-74, 30), (-58, 40), (-42, 42), (-26, 34)):                       # near ribs
        r_ = path(q([(x + 6, -9), (x - 2, -h * 0.5), (x + 4, -h)]), 4, 2)
        c.put(r_, M[1])
        c.put(r_ & ~side(r_, -1), M[3])
    c.put(path(q([(-78, -26), (-40, -30), (-22, -24)]), 2), M[2])
    c.put((Y == wl) & ((X - ox + 88) % W < 158), M[2])
    c.put(path(q([(94, -46), (94, -38)]), 1, smooth=False), M[2])
    lamp(c, ox + 94, wl - 34, 11)
    reflect(c, ox - 92, ox + 100, wl + 1, 26)
    streaks(c, ox + 94, wl + 4, 7, 3)


def lighthouse(c, ox, wl):
    """A drowned harbour's lighthouse, leaning on its rock. Its lamp still burns, and its beam
    lies along the water where no channel is."""
    f = Frame(ox, wl - 14, lean=0.10)
    # rock
    rock = poly([(ox - 46, wl), (ox - 40, wl - 9), (ox - 26, wl - 11), (ox - 20, wl - 20), (ox + 6, wl - 22), (ox + 20, wl - 17),
                 (ox + 28, wl - 10), (ox + 44, wl - 7), (ox + 52, wl)])
    c.put(rock, M[1])
    c.put(rock & poly([(ox - 46, wl), (ox - 40, wl - 9), (ox - 26, wl - 11), (ox - 18, wl - 6), (ox + 4, wl - 8), (ox + 10, wl)]), M[0])
    lit(c, rock, M[3])
    # tower: tapering, three planes, two painted bands, a crack and a lit stair window
    half = np.round(interp([(0, 15), (30, 12), (74, 10), (112, 9)], f.h)).astype(int)
    tw = (np.abs(f.u) <= half) & (f.h >= 0) & (f.h <= 112)
    c.put(tw, M[1])
    c.put(tw & (f.u < -half // 3), M[0])
    c.put(tw & (f.u > half // 2), M[2])
    for h0, h1 in ((26, 40), (68, 82)):
        b = tw & (f.h >= h0) & (f.h <= h1)
        c.put(b & (f.u >= -half // 3), M[2])
        c.put(b & (f.u > half // 2), M[3])
        c.put(b & (f.u < -half // 3), M[1])
    ck = path([(ox - 4 + 5, wl - 60), (ox + 6, wl - 70), (ox + 2, wl - 82), (ox + 9, wl - 92)], 1, smooth=False)
    c.put(ck & tw, INKY[0])
    c.put(f.arch(-1, 0, 3, 3, 8), INKY[0])
    c.put(f.arch(2, 50, 1, 1, 4), LAMP[0])
    # gallery, lamp room, cap
    g = f.box(-14, 14, 113, 115)
    c.put(g, M[1])
    lit(c, g, M[3])
    for u in (-13, -7, 0, 7, 13):
        c.put(f.box(u, u, 116, 120), M[1])
    c.put(f.box(-13, 13, 121, 121), M[2])
    c.put(f.box(-7, 7, 116, 130), M[0])
    c.put(f.box(-5, 5, 118, 128), LAMP[1])
    c.put(f.box(-3, 3, 119, 127), LAMP[2])
    c.put(f.box(-1, 1, 121, 126), LAMP[3])
    c.put(f.box(-6, -6, 118, 128) | f.box(6, 6, 118, 128), M[1])
    cap = (f.h >= 131) & (f.h <= 142) & (np.abs(f.u) <= 10 - (f.h - 131) * 0.8)
    c.put(cap, M[1])
    c.put(cap & (f.u > 1), M[2])
    lit(c, cap, M[3])
    c.put(f.box(0, 0, 143, 147), M[2])
    cx, cy = ox + int(0.10 * 123), wl - 14 - 123
    e = c.a[..., 3] == 0
    # the beam: a wide veil and a brighter core that die away in slanted steps
    dist = cx - X + (Y - cy) // 2 - 18
    fade = np.select([dist < 92, dist < 152, dist < 206, dist < 252], [1.0, 0.7, 0.42, 0.2], 0.0)
    for spread, a in ((26, 15), (13, 29)):
        b = poly([(cx - 8, cy - 2), (cx - 8, cy + 2), (cx - 260, cy + 37 + spread), (cx - 260, cy + 37 - spread)])
        for k in (1.0, 0.7, 0.42, 0.2):
            c.put(b & e & (X < cx) & (fade == k), (*LAMP[1][:3], int(a * k)))
    halo(c, cx, cy, 20)
    c.put((Y == wl) & ((X - ox + 52) % W < 110), M[2])
    reflect(c, ox - 54, ox + 58, wl + 1, 34)
    streaks(c, cx, wl + 6, 9, 5)


def jetty(c, x0, wl):
    """A broken jetty on leaning piles, planks sagging, a lantern at its end."""
    deck = [(x0, wl - 34), (x0 + 34, wl - 35), (x0 + 68, wl - 32), (x0 + 96, wl - 24)]
    for x, top, w, lean in ((x0 + 4, 46, 6, 1), (x0 + 32, 40, 6, -2), (x0 + 62, 52, 7, 2), (x0 + 92, 30, 6, -3), (x0 + 128, 38, 6, 4),
                            (x0 + 158, 24, 6, -2)):
        m = poly([(x, wl), (x + lean, wl - top), (x + lean + w - 1, wl - top - 1), (x + w, wl)])
        c.put(m, M[1])
        c.put(m & ~side(m, 2), M[0])
        lit(c, m, M[3], M[2])
        c.put((Y == wl) & ((X - x + 4) % W < w + 9), M[2])
    d = path(deck, 4, 4)
    c.put(d, M[1])
    lit(c, d, M[3])
    for x in (x0 + 14, x0 + 26, x0 + 44, x0 + 58, x0 + 76):                          # gaps between boards
        c.put((X == x % W) & d & down(d), M[0])
    c.put(path([(x0 + 66, wl - 50), (x0 + 98, wl - 22), (x0 + 131, wl - 36)], 1), M[2])      # slack rope
    c.put(path([(x0 + 133, wl - 36), (x0 + 146, wl - 14), (x0 + 157, wl - 22)], 1), M[2])
    c.put(path([(x0 + 65, wl - 52), (x0 + 66, wl - 66), (x0 + 72, wl - 69), (x0 + 76, wl - 66)], 2, 1, smooth=False), M[2])
    lamp(c, x0 + 76, wl - 60, 11)
    reflect(c, x0 - 6, x0 + 172, wl + 1, 20)
    streaks(c, x0 + 76, wl + 4, 7, 9)


def mid():
    c = Canvas()
    lighthouse(c, 470, 252)
    hulk(c, 146, 276)
    jetty(c, 276, 290)
    # a spit of dead coral under everything, so the layer has a floor
    y = contour([(0, 326), (40, 320), (90, 330), (150, 340), (220, 336), (280, 342), (350, 338), (420, 326), (480, 318), (520, 322),
                 (580, 334)])
    m = Y >= y[None, :]
    c.put(m, M[0])
    lit(c, m, M[1])
    y2 = contour([(0, 340), (70, 338), (140, 350), (240, 346), (330, 352), (430, 340), (500, 334), (570, 346)])
    c.put(Y >= y2[None, :], SEA[1])
    for x, b, s in ((486, 319, 1.0), (30, 322, 0.8), (446, 324, 0.6), (600, 332, 0.7)):         # staghorn stands
        for pts in ([(0, 2), (-2, -10), (-9, -20)], [(-2, -9), (3, -18), (2, -28)], [(1, -14), (9, -20), (12, -28)], [(-6, -15), (-13, -16)]):
            t = path([(x + u * s, b + v * s) for u, v in pts], 3, 2)
            c.put(t, M[1])
            lit(c, t, M[2])
    return c.a


# ---------------------------------------------------------------------------
# Near
# ---------------------------------------------------------------------------

def frond(c, x, h, lean, flip):
    """One stem of kelp with broad blades: near-black, the upper edges one step lighter."""
    pts = [(x, H + 4), (x + lean * 0.3, H - h * 0.4), (x + lean, H - h)]
    st = path(pts, 3, 1)
    p = K.spline(pts, closed=False, steps=12)
    leaves = np.zeros_like(st)
    n = max(3, int(h // 13))
    for k in range(n):
        q = p[int((k + 0.8) / (n + 0.6) * (len(p) - 1))]
        d = 1 if (k + flip) % 2 else -1
        ln = 15 * (1 - 0.45 * k / n)
        leaves |= BK.blob([(q[0], q[1] + 2), (q[0] + d * ln * 0.5, q[1] - 3), (q[0] + d * ln, q[1] - 9), (q[0] + d * ln * 0.6, q[1] + 0.5)])
    tip = p[-1]
    leaves |= BK.blob([(tip[0] - 2, tip[1] + 5), (tip[0], tip[1] - 7), (tip[0] + 2, tip[1] + 5)])
    c.put(leaves, INKY[1])
    c.put(leaves & ~down(leaves), INKY[2])
    c.put(st, INKY[0])


def swag(c, x0, x1, dep):
    """A fishing net hung in a swag between two pegs, corks along its foot."""
    n = x1 - x0
    t = ((X - x0) % W) / n
    foot = 8 + dep * K.nsin(np.pi * np.clip(t, 0, 1)) ** 0.8
    m = (t < 1) & (Y < foot)
    u = (X - x0) % W
    mesh = m & (((u + Y) % 9 == 0) | ((u - Y) % 9 == 0))
    c.put(mesh, INKY[1])
    rope = (t < 1) & (np.abs(Y - foot) < 1.3)
    c.put(rope, INKY[0])
    for k in range(1, 6):
        x = x0 + n * k / 6
        y = 8 + dep * K.sin(math.pi * k / 6) ** 0.8
        b = BK.blob([(x - 4, y), (x, y - 3), (x + 4, y), (x, y + 4)])
        c.put(b, INKY[0])
        c.put(b & ~down(b), INKY[2])


def near():
    c = Canvas()
    swag(c, 60, 196, 40)
    swag(c, 392, 498, 30)
    y = contour([(0, 22), (40, 12), (96, 8), (180, 12), (230, 7), (300, 5), (380, 10), (450, 8), (520, 12), (572, 24), (612, 30)])
    m = Y < y[None, :]
    for x, ln, w in ((14, 34, 7), (26, 18, 4), (584, 46, 9), (602, 24, 5), (562, 16, 4)):
        m |= poly([(x - w, 0), (x + w, 0), (x + w * 0.6, y[x] + ln * 0.2), (x + 1, y[x] + ln), (x - w * 0.5, y[x] + ln * 0.3)])
    c.put(m, INKY[0])
    c.put(m & ~side(m, -1) & (Y > 6), INKY[1])
    for x, h, lean, fl in ((26, 62, 9, 0), (44, 38, 12, 1), (12, 34, -8, 1), (246, 30, -7, 0), (258, 44, 5, 1), (424, 26, 6, 0),
                           (560, 48, -8, 1), (576, 74, 6, 0), (592, 42, 12, 1)):
        frond(c, x, h, lean, fl)
    y = contour([(0, 342), (30, 338), (70, 348), (140, 356), (220, 352), (256, 349), (320, 356), (400, 355), (430, 352), (500, 356),
                 (550, 344), (586, 337), (616, 342)])
    m = Y >= y[None, :]
    c.put(m, INKY[0])
    lit(c, m, INKY[1])
    return c.a


BACKGROUNDS = ("tide", [("tide_bg_far", far, 0.15), ("tide_bg_mid", mid, 0.4), ("tide_bg_near", near, 1.25)])
