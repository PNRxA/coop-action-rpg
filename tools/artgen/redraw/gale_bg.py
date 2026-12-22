"""The Galewell, three parallax layers (640x360, period 640): a throat of rock, scoured by wind.

far  - the far wall of the shaft in rings of strata, daylight sinking in from high above, spires, a
       natural arch, bell towers and rope bridges on their way into the haze (opaque)
mid  - a breaker of rock, cap rocks and a bell frame on a ledge (transparent)
near - ink: overhang with old ropes above, bent grass and scoured stones below (transparent)

Flat tones only, no dithering: soft light is a stair of large shapes that follows the strata.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from backdrop_kit import H, W, X, Y, Canvas, Frame, blob, contour, down, path, poly, side
from palette import hx

WALL = [hx(c) for c in ("172833", "1c313d", "223b48", "294753", "32545e", "3d6268")]     # the lit far wall
DEEP = hx("14232d")
P1 = [hx(c) for c in ("1f3743", "254250", "2d4c57")]           # shade, body, lit: hazy spires
P2 = [hx(c) for c in ("182b37", "1d3340", "294652")]           # nearer rock
P3 = [hx(c) for c in ("12212c", "162733", "20353f")]           # the ledge at the bottom
FLAGS = [hx(c) for c in ("4d3f4c", "4f4a45", "3d5257")]        # prayer flags, almost air
AXIS = 292                                                     # where the daylight comes down
EYE = 236                                                      # rings above bend up at the sides, below down
TURN = 2 * np.pi * X / W


# --- shared shapes -----------------------------------------------------------------------------
def wave(k, phase=0.0):
    """k whole waves over the period, rounded so that every machine cuts at the same pixel."""
    return np.round(np.sin(k * TURN + phase), 6)


def edges(c, m, lit, rows=True):
    """Light on the flat upward edges (inside `rows`); the single steps of a steep side stay dark."""
    e = m & ~down(m) & (Y > 0) & rows
    core = e & side(e, 1) & side(e, -1)
    c.put(core | side(core, 1) | side(core, -1), lit)


def rock(c, cx, base, prof, p, beds, lean=0.0, lit=0.3):
    """A pillar cut by the wind. prof: (height, reach left, reach right), hand-placed. beds: (height,
    thickness, from, to, jog): a soft bed, cut back at the sides and in shade between the parts from..to
    (-1 left edge, 1 right edge); everything above it stands `jog` pixels further right."""
    f = Frame(cx, base, lean)
    u, jog = f.u.copy(), 0
    for h, thick, _, _, j in beds:
        u = np.where(f.h >= h + thick, f.u - jog - j, u)
        jog += j
    hs = [q[0] for q in prof]
    left = np.round(np.interp(f.h, hs, [q[1] for q in prof])).astype(int)
    right = np.round(np.interp(f.h, hs, [q[2] for q in prof])).astype(int)
    for h, thick, _, _, _ in beds:
        cut = (f.h >= h) & (f.h < h + thick)
        left, right = left - cut, right - 2 * cut
    m = (f.h >= 0) & (f.h <= hs[-1]) & (u >= -left) & (u <= right)
    c.put(m, p[1])
    step = np.zeros_like(f.h)
    for i, b in enumerate(beds):
        step = np.where(f.h >= b[0], (3, -2, 5, 0, -4, 2)[i % 6], step)
    wide = (left + right) / 24
    c.put(m & (u > right * lit + step * wide), p[2])
    c.put(m & (u < -left * 0.55 + step * wide * 0.6), p[0])
    for h, thick, a, b, _ in beds:
        mid_, half = (right - left) / 2, (right + left) / 2
        c.put(m & (f.h >= h) & (f.h < h + thick) & (u >= mid_ + a * half - 1) & (u <= mid_ + b * half + 1), p[0])
    edges(c, m, p[2])


def seam(c, m, x0, x1, y, thick, drop, col):
    """A soft bed in a big rock: a flat lens that pinches out at both ends and dips by `drop`."""
    n = x1 - x0
    top = [(x0, y), (x0 + n * 0.3, y - thick * 0.4 + drop * 0.3), (x0 + n * 0.7, y - thick * 0.5 + drop * 0.7),
           (x1, y + drop)]
    low = [(x1, y + drop), (x0 + n * 0.75, y + thick * 0.4 + drop * 0.75),
           (x0 + n * 0.35, y + thick * 0.6 + drop * 0.35), (x0, y)]
    c.put(m & poly(K.spline(top, closed=False) + K.spline(low, closed=False)), col)


def facets(c, m, x0, steps, col):
    """The lit plane along the left edge of a rock (searched right of x0): (y where it starts, width at
    the top, width at the foot), one step per bed, so it is a broken stair and no stripe."""
    q = np.roll(m, -x0, axis=1)
    first = np.where(q.any(axis=1), q.argmax(axis=1), W)[:, None]
    ends = [s[0] for s in steps[1:]] + [H]
    for (y0, a, b), y1 in zip(steps, ends):
        k = np.clip((Y - y0) / (y1 - y0), 0, 1)
        c.put(m & (Y >= y0) & (Y < y1) & ((X - x0) % W < first + np.round(a + (b - a) * k)), col)


def rope(c, a, b, sag, col, flags=(), posts=0, w=1):
    """A hanging line from a to b. flags: (position 0..1, tone); posts: height of a second line with
    stays between them, which makes it a bridge."""
    n = 24
    pts = [(a[0] + (b[0] - a[0]) * i / n,
            a[1] + (b[1] - a[1]) * i / n + sag * 4 * (i / n) * (1 - i / n)) for i in range(n + 1)]
    c.put(path(pts, w, smooth=False), col)
    if posts:
        rail = [(x, y - posts) for x, y in pts]
        c.put(path(rail, 1, smooth=False), col)
        for i in range(2, n, 3):
            c.put(path([pts[i], rail[i]], 1, smooth=False), col)
    for t, tone in flags:
        x, y = pts[int(t * n)]
        c.stamp(["ff.", "fff", "f.."], int(x), int(round(y)) + 1 - posts, {"f": tone})


def belfry(c, cx, y, w, h, p, bell):
    """An open bell frame on a flat top: two posts, a swept roof, one bell."""
    f = Frame(cx, y)
    for u in (-w, w - 1):
        c.put(f.box(u, u + 1, 0, h), p[1])
    c.put(f.box(-w - 1, w + 1, 0, 1), p[1])
    roof = poly([(cx - w - 4, y - h), (cx - w, y - h - 2), (cx - 1, y - h - w), (cx + 1, y - h - w),
                 (cx + w, y - h - 2), (cx + w + 4, y - h)])
    c.put(roof, p[1])
    c.put(roof & (X >= cx), p[2])
    r = max(2, w // 3)
    c.put(f.box(0, 0, h - 4, h) | f.box(-r + 1, r - 1, h - 5 - r, h - 4) | f.box(-r, r, h - 6 - 2 * r, h - 5 - r), bell)


# --- far -----------------------------------------------------------------------------------------
# ring ledges of the shaft: (height of its lit edge at the axis, depth of the soft bed under it)
RINGS = [(-150, 9), (-118, 5), (-96, 14), (-70, 6), (-44, 10), (-24, 4), (2, 16), (30, 6), (52, 5), (74, 12),
         (104, 6), (126, 4), (146, 13), (174, 5), (192, 8), (214, 4), (236, 6), (252, 9), (274, 5), (292, 8),
         (318, 6), (340, 9)]
# half width of the daylight on each ring, per tone from dim to bright
LIGHT = [(300, 214, 132, 66), (292, 196, 122, 70), (296, 204, 128, 58), (280, 188, 112, 62), (286, 192, 118, 50),
         (270, 176, 104, 54), (276, 184, 110, 44), (262, 168, 94, 48), (268, 172, 98, 36), (250, 158, 84, 38),
         (240, 148, 88, 24), (244, 136, 72, 26), (226, 128, 74, 0), (214, 112, 56, 0), (206, 104, 60, 0),
         (190, 88, 38, 0), (170, 72, 0, 0), (150, 60, 0, 0), (120, 0, 0, 0), (90, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0)]


def shaft(c):
    """The far wall. Every ring is one stratum: a lit edge, a face, a soft bed in shade below the edge."""
    u = (X - AXIS + W // 2) % W - W // 2
    bend = 1 + 0.42 * (u / 320.0) ** 2
    r = np.round(EYE + (Y - EYE - 3.4 * wave(2, 0.6) - 2.2 * wave(5, 2.0)) / bend, 6)       # ring coordinate
    c.a[...] = WALL[0]
    tops = [q[0] for q in RINGS] + [420]
    for i, ((y0, soft), y1) in enumerate(zip(RINGS, tops[1:])):
        band = (r >= y0) & (r < y1)
        k = np.clip((r - y0) / (y1 - y0), 0, 1)
        tone = np.zeros_like(X)
        for j, half in enumerate(LIGHT[i]):
            if half:                                                 # each ring ends in its own tongue
                lo, hi = (half * (0.8 + 0.36 * R.hash01(i, j, n)) for n in (1, 2))
                a, b = (k if R.hash01(i, j, n) < 0.6 else 1 - k for n in (3, 4))
                tone += (u > -lo + (14 + 0.22 * half) * a ** 1.5) & (u < hi - (14 + 0.22 * half) * b ** 1.5)
        lens = soft * (0.55 + 0.45 * wave(3 + i % 3, i * 1.9))         # the soft bed swells and pinches out
        shade = band & (r - y0 >= 1.5) & (r - y0 < 1.5 + lens)
        for n in range(5):
            c.put(band & (tone == n), WALL[n])
            c.put(shade & (tone == n), WALL[n - 1] if n else DEEP)
        edge = band & (r - y0 < 1.2) & (wave(2 + i % 4, i * 2.7) > -0.35)
        for n in range(5):
            c.put(edge & (tone == n), WALL[n + 1])


def far():
    c = Canvas()
    shaft(c)
    # hazy spires, far back
    rock(c, 214, 330, [(0, 11, 12), (60, 8, 9), (96, 5, 7), (110, 7, 9), (124, 5, 6), (150, 3, 4), (166, 2, 3),
                       (176, 0, 1)], P1, ((34, 3, -1, 0.4, 1), (81, 2, -1, 1, -1), (107, 3, -0.2, 1, 1),
                                          (138, 2, -1, 0.5, -1)), 0.02)
    rock(c, 338, 330, [(0, 12, 11), (30, 8, 8), (54, 4, 5), (66, 3, 4), (69, 9, 7), (74, 12, 11), (79, 7, 11),
                       (83, 3, 5)], P1, ((25, 2, -1, 0.7, -1), (48, 3, -1, 0.1, 1)), -0.02)
    rock(c, 258, 330, [(0, 16, 14), (50, 11, 10), (96, 8, 8), (108, 9, 12), (118, 7, 9), (141, 6, 7), (143, 9, 11),
                       (147, 10, 11)],
         P1, ((29, 4, -1, 0.3, 0), (70, 2, -0.4, 1, 1), (89, 5, -1, 0.6, -1), (127, 2, -1, 1, 0)))
    belfry(c, 258, 183, 7, 15, P1, P1[0])
    rock(c, 366, 330, [(0, 7, 8), (60, 4, 5), (84, 2, 3), (91, 4, 4), (98, 2, 2), (106, 0, 0)], P1,
         ((47, 2, -1, 0.5, 1), (70, 2, -1, 1, -1)), 0.03)

    # the cliff that closes the shaft on the right, and the arch the wind left standing in front of it
    cliff = blob([(596, 372), (590, 330), (580, 296), (586, 262), (572, 226), (578, 190), (560, 160), (566, 124),
                  (586, 96), (580, 62), (594, 34), (590, -20), (700, -20), (690, 20), (672, 44), (680, 82),
                  (664, 112), (672, 150), (654, 184), (664, 226), (658, 268), (676, 306), (684, 372)])
    span = blob([(418, 372), (424, 318), (440, 276), (438, 244), (452, 214), (446, 186), (456, 162), (482, 143),
                 (512, 137), (540, 128), (566, 132), (600, 122), (604, 172), (570, 170), (542, 160), (514, 168),
                 (490, 182), (480, 202), (482, 226), (470, 250), (474, 280), (462, 318), (464, 372)])
    m = cliff | span
    c.put(m, P2[1])
    for x0, x1, y, thick, drop in ((572, 650, 22, 9, 5), (628, 700, 44, 5, -4), (570, 628, 70, 6, 3),
                                   (590, 690, 92, 10, 6), (566, 620, 114, 4, -2), (600, 676, 136, 5, 4),
                                   (556, 640, 158, 9, 5), (620, 680, 184, 5, -3), (572, 640, 206, 11, 6),
                                   (600, 680, 238, 6, 5), (570, 626, 254, 4, 0), (584, 672, 278, 9, -4),
                                   (590, 690, 304, 5, 4), (452, 520, 154, 4, -7), (500, 580, 146, 5, -5),
                                   (440, 476, 200, 5, 3), (446, 492, 226, 4, -2), (434, 474, 258, 8, 4),
                                   (420, 466, 296, 5, -3)):
        seam(c, m, x0, x1, y, thick, drop, P2[0])
    facets(c, cliff, 500, [(0, 9, 4), (22, 15, 12), (44, 3, 7), (70, 12, 5), (92, 5, 10), (118, 17, 8), (150, 4, 3),
                           (160, 12, 15), (186, 5, 9), (208, 14, 6),
                           (240, 3, 8), (256, 13, 11), (282, 6, 3), (302, 12, 16)], P2[2])
    facets(c, span & ~cliff, 400, [(166, 8, 11), (186, 3, 6), (202, 10, 8), (228, 4, 3), (240, 9, 6), (262, 3, 5),
                                   (280, 10, 12), (300, 5, 8)], P2[2])
    c.put(span & ~cliff & (np.roll(~span, -5, axis=0)) & (Y > 140) & (Y < 190), P2[0])     # underside
    edges(c, m, P2[2], (Y > 30) & (Y < 200))

    # nearer spires left of the light, one with a bell tower
    rock(c, 96, 344, [(0, 27, 24), (30, 20, 19), (64, 15, 14), (78, 17, 19), (96, 17, 17), (106, 12, 12),
                      (136, 9, 11), (150, 12, 15), (166, 11, 12), (174, 8, 9), (197, 8, 8), (200, 12, 13),
                      (206, 13, 14)], P2, ((18, 5, -1, 0.5, 1), (47, 2, -0.3, 1, -1), (71, 6, -1, 0.2, 1),
                                           (103, 3, -1, 1, 1), (126, 2, -1, 0.3, -1), (145, 4, -1, 0.7, 0),
                                           (172, 2, -1, 1, -1)))
    belfry(c, 96, 138, 10, 22, P2, P2[0])
    rock(c, 154, 340, [(0, 14, 16), (40, 9, 11), (70, 6, 7), (81, 8, 10), (92, 7, 9), (112, 4, 5), (138, 3, 3),
                       (146, 4, 5), (158, 1, 2), (166, 0, 0)], P2, ((23, 3, -1, 0.6, 1), (52, 2, -1, 0, 0),
                                                                    (76, 4, -1, 1, -1), (109, 3, -1, 0.4, 1),
                                                                    (133, 2, -1, 1, 0)), 0.03)
    rock(c, 50, 344, [(0, 13, 12), (36, 9, 8), (66, 5, 5), (75, 7, 8), (88, 4, 5), (104, 2, 2), (112, 0, 1)], P2,
         ((22, 4, -1, 0.3, -1), (60, 2, -1, 1, 1), (84, 2, -1, 0.5, 0)), -0.02)

    # bridges: thin lines with a few flags
    rope(c, (110, 206), (148, 226), 9, P2[1], posts=5)
    rope(c, (162, 232), (208, 222), 11, P1[0], posts=4)
    rope(c, (268, 198), (447, 196), 24, P1[0], posts=5, flags=((0.14, FLAGS[0]), (0.24, FLAGS[2]), (0.36, FLAGS[1]),
                                                               (0.58, FLAGS[0]),
                                                             (0.72, FLAGS[2]), (0.8, FLAGS[0])))
    rope(c, (104, 128), (158, 178), 14, P2[1], flags=((0.2, FLAGS[0]), (0.38, FLAGS[1]), (0.5, FLAGS[0]),
                                                      (0.72, FLAGS[2])))
    rope(c, (20, 176), (86, 130), 16, P2[1], flags=((0.2, FLAGS[1]), (0.34, FLAGS[0]), (0.62, FLAGS[2])))

    # the ledge at the bottom, one long wind-swept curve with a drop in it
    y = contour([(0, 318), (40, 312), (86, 315), (130, 322), (176, 331), (222, 339), (270, 341), (318, 336),
                 (356, 329), (398, 325), (440, 316), (486, 314), (540, 320), (590, 322)])
    g = Y >= y[None, :]
    c.put(g, P3[1])
    c.put(Y >= y[None, :] + 11 + (np.roll(y, 90) % 9)[None, :], P3[0])
    c.put(g & (Y == y[None, :] + 5) & (wave(2, 1) > 0.1), P3[0])
    edges(c, g, P3[2])
    c.a[..., 3] = 255
    return c.a


# --- mid -----------------------------------------------------------------------------------------
M = [hx(c) for c in ("0f1b26", "142430", "1a2d39", "223a46", "2f4c56")]     # deep, shade, body, lit plane, edge
MFLAG = [hx(c) for c in ("4a3344", "4a4038", "2f4a4e")]


def mid():
    c = Canvas()
    # the breaker: a wall of rock the wind has cut into a wave
    m = blob([(34, 332), (52, 296), (66, 270), (62, 246), (72, 222), (66, 196), (74, 168), (72, 142), (86, 118),
              (112, 104), (146, 98), (180, 101), (212, 112), (238, 128), (252, 144), (240, 146), (222, 140),
              (204, 142), (182, 138), (160, 146), (144, 162), (136, 184), (142, 206), (132, 232), (140, 256),
              (150, 288), (172, 312), (186, 332)])
    c.put(m, M[2])
    c.put(m & blob([(96, 112), (120, 102), (150, 98), (182, 101), (214, 112), (240, 128), (250, 142), (232, 132),
                    (204, 120), (176, 113), (146, 112),
                    (118, 116)]), M[3])
    lee = m & blob([(252, 145), (222, 134), (204, 135), (182, 131), (158, 138), (140, 154), (130, 168), (140, 164),
                    (160, 147), (182, 139),
                    (204, 143), (222, 141), (238, 147)])
    c.put(lee, M[1])
    for x0, x1, y, thick, drop in ((74, 170, 124, 5, -6), (66, 122, 152, 4, 3), (62, 132, 178, 9, 4),
                                   (92, 146, 200, 4, -2), (60, 118, 222, 11, 5), (90, 142, 246, 5, 2),
                                   (48, 126, 266, 9, -3), (96, 160, 286, 5, 4), (40, 132, 304, 10, 3)):
        seam(c, m, x0, x1, y, thick, drop, M[1])
    flip = m[:, ::-1]                                                  # the lit plane is on the right: mirrored search
    side_ = Canvas()
    facets(side_, flip, 440, [(150, 5, 9), (178, 14, 10), (200, 5, 7), (222, 13, 9), (246, 6, 10), (266, 17, 13),
                              (288, 8, 12), (306, 20, 26)], M[3])
    c.put((side_.a[:, ::-1, 3] > 0) & m & (Y > 164), M[3])
    shadow = Canvas()
    facets(shadow, m, 20, [(110, 6, 10), (150, 16, 9), (180, 8, 13), (222, 18, 12), (248, 9, 15), (268, 20, 14),
                           (304, 12, 18)], M[1])
    c.put(shadow.a[..., 3] > 0, M[1])
    edges(c, m, M[4], Y < 150)

    # cap rock with its thin neck, a small one behind it, and a thin spire
    rock(c, 440, 330, [(0, 23, 26), (14, 16, 18), (40, 9, 11), (70, 6, 7), (82, 8, 10), (98, 7, 8), (108, 10, 13),
                       (111, 25, 20), (116, 32, 29), (122, 31, 34), (127, 22, 31), (131, 12, 19), (134, 6, 9)],
         M[1:4], ((11, 3, -1, 0.4, 0), (37, 2, -1, 1, 1), (62, 5, -1, 0.6, -1), (92, 2, -1, 1, 1)), 0.02)
    rock(c, 386, 330, [(0, 13, 13), (18, 7, 8), (38, 4, 5), (50, 4, 4), (53, 13, 9), (58, 15, 14), (63, 9, 13),
                       (66, 3, 6)], M[1:4], ((13, 3, -1, 0.3, 1), (33, 2, -1, 1, 0)), -0.03)
    rock(c, 604, 330, [(0, 17, 19), (30, 10, 12), (64, 7, 8), (77, 9, 11), (90, 7, 9), (124, 5, 6), (135, 6, 8),
                       (146, 4, 6), (176, 3, 4), (184, 4, 5), (196, 2, 3), (212, 0, 0)], M[1:4],
         ((20, 4, -1, 0.5, 1), (55, 2, -1, 0.1, 0), (72, 3, -1, 1, -1), (104, 5, -1, 0.4, 1), (131, 2, -1, 1, 0),
          (158, 3, -1, 0.5, -1), (180, 2, -1, 1, 1)), -0.02)

    # bell frame of three beams, its bell silent
    for x0, x1, lean in ((516, 521, 3), (552, 557, -3)):
        leg = poly([(x0 - lean, 318), (x0 + lean, 236), (x1 + lean, 236), (x1 - lean, 318)])
        c.put(leg, M[2])
        c.put(leg & side(~leg, -2), M[3])
        c.put(leg & side(~leg, 1), M[1])
    beam = poly([(506, 233), (510, 229), (566, 231), (569, 235), (566, 239), (508, 237)])
    c.put(beam, M[2])
    edges(c, beam, M[4])
    c.put(poly([(516, 262), (557, 266), (557, 268), (516, 264)]) | path([(537, 238), (537, 244)], 2, smooth=False),
          M[1])
    bell = blob([(530, 262), (531, 250), (534, 244), (540, 244), (543, 250), (545, 262)]) & (Y < 262)
    bell |= poly([(528, 261), (546, 261), (547, 264), (527, 264)])
    c.put(bell, M[1])
    c.put(bell & (X > 538), M[3])
    c.put(bell & (Y == 261), M[0])
    c.put(poly([(536, 265), (538, 265), (538, 268), (536, 268)]), M[1])

    # ropes: the bridge from the breaker to the cap rock, lines of flags to the bell frame and the spire
    rope(c, (244, 144), (412, 210), 30, M[1], posts=8, w=2)
    rope(c, (466, 208), (508, 231), 8, M[1], flags=((0.2, MFLAG[0]), (0.45, MFLAG[1]), (0.7, MFLAG[2])))
    rope(c, (566, 234), (596, 186), 9, M[1])
    rope(c, (610, 190), (700, 166), 24, M[1], flags=((0.12, MFLAG[2]), (0.26, MFLAG[0]), (0.4, MFLAG[1]),
                                                     (0.6, MFLAG[0])))

    # ground: swept drifts
    y = contour([(0, 322), (36, 314), (74, 310), (112, 315), (160, 322), (206, 318), (246, 311), (292, 316),
                 (340, 322), (388, 316), (430, 311), (474, 315), (522, 312), (568, 314), (604, 312)])
    g = Y >= y[None, :]
    c.put(g, M[1])
    c.put(Y >= y[None, :] + 9 + np.round(6 * wave(3, 0.8) + 2 * wave(7)), M[0])
    edges(c, g, M[3])
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


# --- near: ink, drawn half transparent over the play field -----------------------------------------
N = [hx(c) for c in ("0a0f18", "0f1721", "121c26")]


def blades(c, x, y, tips):
    """A tuft bent by the wind: (tip dx, height, half width, tone)."""
    for i, (dx, h, w, tone) in enumerate(tips):
        x0 = x + (i - len(tips) / 2) * 3
        a = [(x0 - w, y), (x0 + dx * 0.2 - w * 0.8, y - h * 0.55), (x0 + dx * 0.6, y - h * 0.92), (x0 + dx, y - h)]
        b = [(x0 + dx, y - h), (x0 + dx * 0.62, y - h * 0.8), (x0 + dx * 0.25 + w * 0.9, y - h * 0.4), (x0 + w, y)]
        c.put(poly(K.spline(a, closed=False) + K.spline(b, closed=False)), N[tone])


def near():
    c = Canvas()
    # overhang: beds that stick out one above the other
    top = [(0, 9), (40, 13), (76, 10), (120, 5), (180, 2), (260, 1), (330, 3), (380, 8), (430, 13), (476, 11),
           (520, 5), (570, 3), (610, 5)]
    c.put(Y < contour(top)[None, :], N[1])
    c.put(Y < contour([(x, y * 0.6) for x, y in top])[None, :], N[0])
    for x0, x1, y1, k in ((14, 74, 19, 7), (28, 60, 26, 5), (398, 474, 20, 8), (416, 452, 27, 6), (600, 628, 11, 4)):
        c.put(poly([(x0, -2), (x1, -2), (x1 - 2, y1 - k), (x1 - k * 2, y1 - 1), (x0 + k, y1), (x0 + 2, y1 - 3)]), N[0])
    # old ropes, cut or knotted, and two torn cloths
    for pts in ([(36, 20), (38, 40), (35, 58), (37, 72)], [(56, 20), (57, 34), (54, 46)],
                [(424, 22), (421, 42), (424, 60)], [(444, 22), (446, 48), (443, 70), (446, 88)],
                [(462, 14), (463, 28)], [(236, -2), (237, 12), (235, 24)]):
        c.put(path(pts, 2), N[0])
        c.stamp(["kkkk", "kkkk", ".kk.", "kkkk", "k.kk", "k..k"], pts[-1][0] - 1, pts[-1][1], {"k": N[0]})
    for x, y in ((38, 44), (446, 52)):
        c.put(blob([(x, y), (x + 9, y + 1), (x + 17, y + 5), (x + 23, y + 4), (x + 20, y + 9), (x + 24, y + 13),
                    (x + 14, y + 13),
                    (x, y + 11)]), N[0])
    # floor: low scoured stones between tufts, open ground elsewhere
    for cx, w, h in ((78, 30, 13), (106, 15, 7), (336, 36, 15), (300, 16, 8), (560, 26, 12), (212, 18, 6)):
        m = blob([(cx - w, 362), (cx - w * 0.8, 360 - h * 0.6), (cx - w * 0.1, 360 - h * 0.85),
                  (cx + w * 0.5, 360 - h * 1.25), (cx + w * 0.95, 360 - h * 1.1), (cx + w * 0.7, 360 - h * 0.5),
                  (cx + w, 362)])
        c.put(m, N[0])
        edges(c, m, N[2])
    g = Y >= contour([(0, 352), (60, 350), (120, 354), (200, 357), (280, 354), (330, 350), (390, 354), (460, 357),
                      (540, 353), (600, 350)])[None, :]
    c.put(g, N[0])
    edges(c, g, N[1])
    for x, tips in ((34, ((22, 16, 2, 1), (30, 24, 2.4, 0), (38, 17, 2.2, 0), (24, 27, 2.2, 2), (34, 12, 2, 2))),
                    (146, ((18, 11, 1.8, 0), (24, 16, 2, 2), (28, 9, 1.8, 0))),
                    (376, ((24, 14, 2, 0), (32, 22, 2.4, 1), (26, 26, 2.2, 0), (36, 15, 2, 2), (40, 9, 2, 0))),
                    (486, ((16, 10, 1.8, 0), (22, 14, 2, 1))),
                    (590, ((26, 18, 2.2, 0), (34, 26, 2.4, 2), (40, 17, 2.2, 0), (28, 11, 2, 1)))):
        blades(c, x, 360, tips)
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


BACKGROUNDS = {"gale_bg_far": far, "gale_bg_mid": mid, "gale_bg_near": near}
