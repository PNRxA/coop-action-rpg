"""First biome, three parallax layers (640x360, period 640): a buried city in a huge cavern.

far  - cavern air with a light pool, three planes of the city, near ground (opaque)
mid  - ruined colonnade with moss and vines (transparent)
near - dark framing roots, ferns and rubble at the top and bottom edge (transparent)
"""
from __future__ import annotations


import artkit as K
import numpy as np
from backdrop_kit import (H, W, X, Y, Canvas, Frame, blob, contour, down, interp,
                          path, poly, side, up)
from palette import hx

# --- far palette: air from dark to light, then each plane as shade / body / light -------------
AIR = [hx(c) for c in ("272240", "2c294a", "313455", "394263", "414c6b")]
P1 = [hx(c) for c in ("323959", "363f60", "414c6b")]      # farthest, haziest
P2 = [hx(c) for c in ("2d2e4f", "323557", "3e4264")]
P3 = [hx(c) for c in ("272243", "2d284a", "3b3558")]      # nearest city
GROUND = hx("1d1932")
GLOW = [hx(c) for c in ("40385a", "4a405d", "544862")]              # warm air round the lanterns
LAMP = [hx(c) for c in ("80564b", "b58352")]


HAZE_ROOFS = [(18, 232, 16, 12, "g"), (84, 236, 14, 9, "l"), (98, 236, 18, 16, "g"), (134, 234, 20, 11, "f"),
              (152, 232, 14, 18, "r"), (170, 232, 22, 13, "g"), (196, 234, 16, 20, "g"), (212, 236, 20, 10, "b"),
              (232, 238, 14, 17, "l"), (250, 240, 18, 12, "g"), (284, 242, 14, 18, "g"), (320, 244, 16, 11, "r"),
              (364, 244, 16, 13, "g"), (390, 244, 14, 9, "l"), (418, 244, 18, 15, "g"), (450, 242, 20, 11, "b"),
              (470, 238, 14, 17, "g"), (488, 236, 22, 10, "f"), (508, 234, 14, 15, "r"), (524, 232, 20, 20, "g"),
              (546, 230, 16, 10, "l"), (564, 230, 18, 15, "g")]

# broken rock line: (x, sideways cut of the wall in px); steep on one side, sloping on the other
ROCK = [(0, 0), (18, 9), (20, -6), (46, 3), (49, 15), (70, 10), (73, -4), (104, 4), (107, -10), (122, -5), (126, 8),
        (158, 14), (161, 1), (190, -3), (194, -14), (221, -8), (224, 5), (250, 12), (253, -2), (284, 5), (288, 17),
        (306, 12), (310, -1), (338, -8), (342, 6), (372, 11), (375, -5), (398, 0), (402, -12), (430, -4), (433, 9),
        (462, 4), (466, -9), (490, -3), (494, 12), (522, 16), (525, 2), (552, -6), (556, 7), (584, 10), (587, -8),
        (612, -2), (616, 5), (640, 0)]


def edges(c, m, lit, n=1):
    """Light on every upward edge of the mask."""
    c.put(m & ~down(m, n), lit)


def tower(c, cx, base, prof, crown, p, lean=0.0, courses=(), wins=(), lamps=(), door=None):
    """prof: (h, half width) points; crown: (u, top height) points, the broken top line."""
    f = Frame(cx, base, lean)
    half = np.round(interp(prof, f.h)).astype(int)
    top = np.round(interp(crown, f.u)).astype(int)
    m = (np.abs(f.u) <= half) & (f.h >= 0) & (f.h <= top)
    c.put(m, p[1])
    c.put(m & (f.u < -half + np.maximum(2, half * 2 // 3)), p[0])
    c.put(m & (f.u >= half - 1) & (half > 4), p[2])
    edges(c, m, p[2])
    for h in courses:
        w = int(interp(prof, h)) + 1
        ok = top[H - 1] >= h
        c.put(f.box(-w, w, h, h) & ok, p[2])
        c.put(f.box(-w + 1, w - 1, h - 1, h - 1) & ok, p[0])
        c.put(f.box(-w, -w + 2, h, h) & ok, p[1])
    for u, h, hh in wins:
        c.put(f.box(u - 1, u, h, h + hh) | f.box(u - 1, u, h, h + hh), p[0])
    for u, h, hh in lamps:
        g = Frame(cx + round(lean * h), base)
        c.put(g.box(u - 1, u, h, h + hh), LAMP[1])
        c.put(g.box(u - 1, u, h, h), LAMP[0])
    if door:
        c.put(f.arch(*door), p[0])
    return f, m


def dome(c, cx, base, r, drum, rise, p, hole=None, ribs=(-0.72, -0.3, 0.16, 0.6), cup=True, bays=0):
    """Drum with blind arches, ribbed shell with a broken opening, small lantern on top."""
    f = Frame(cx, base)
    t = (f.h - drum) / rise
    s = f.u / (r * np.sqrt(np.clip(1 - np.clip(t, 0, 1) ** 2.1, 0.0001, 1)))
    shell = (t >= 0) & (t < 1) & (np.abs(s) <= 1)
    gap = hole(f) & shell if hole else np.zeros_like(shell)
    c.put(shell & ~gap, p[1])
    c.put(shell & ~gap & (s < -0.3), p[0])
    c.put(shell & ~gap & (s > 0.16) & (s < 0.6) & (t > 0.30), p[2])
    c.put(shell & ~gap & (s > -0.3) & (s < 0.16) & (t > 0.72), p[2])
    for q in ribs:
        line = shell & (np.abs(f.u - q * r * np.sqrt(np.clip(1 - np.clip(t, 0, 1) ** 2.1, 0, 1))) < 0.6)
        c.put(line, p[0])
    c.put(shell & gap & up(~gap, 1), p[2])
    d = f.box(-r - 2, r + 2, 0, drum)
    c.put(d, p[1])
    c.put(f.box(-r - 2, -r // 2, 0, drum), p[0])
    c.put(f.box(-r - 4, r + 4, drum, drum + 1), p[2])
    c.put(f.box(-r - 4, -r // 2, drum, drum), p[1])
    c.put(f.box(-r - 3, r + 3, drum - 1, drum - 1), p[0])
    if bays:
        step = (2 * r) / bays
        for i in range(bays):
            u = int(round(-r + step * (i + 0.5)))
            c.put(f.arch(u, 2, max(1, int(step / 2) - 2), 3, drum - 9), GROUND if p is P3 and u < -r // 2 else p[0])
    if cup:
        k = drum + rise - 1
        c.put(f.box(-4, 4, k, k + 1), p[2])
        c.put(f.box(-3, 3, k + 2, k + 8), p[1])
        c.put(f.box(-1, 1, k + 2, k + 7), AIR[3])
        c.put(f.box(-4, 4, k + 9, k + 9), p[2])
        c.put(f.box(-2, 2, k + 10, k + 11) | f.box(0, 0, k + 12, k + 15), p[1])
    return f


def arcade(c, x0, deck, base, bay, states, p, thick=5, attic=0):
    """Aqueduct seen square on. states, one letter per bay: o whole, h half vault left standing,
    H half vault from the right, p bare pier, . nothing."""
    f = Frame(x0 + 320, base)
    hd = base - deck
    u = f.u + 320
    total = np.zeros_like(X, bool)
    r = bay // 2 - 3
    rise = r + 1
    for i, s in enumerate(states):
        if s == ".":
            continue
        a = u - i * bay
        cell = (a >= 0) & (a < bay) & (f.h >= 0)
        q = np.abs(a - bay // 2) / (r + 0.5)
        void = (np.abs(a - bay // 2) <= r) & (f.h <= hd - thick - 2 - rise + rise * np.sqrt(np.clip(1 - q * q, 0, 1)))
        body = cell & ~void & (f.h <= hd)
        if s == "h":
            body &= a <= interp([(0, bay * 0.62), (hd - 8, bay * 0.62), (hd - 5, bay * 0.5), (hd, bay * 0.42)], f.h)
        elif s == "H":
            body &= a >= interp([(0, bay * 0.35), (hd - 8, bay * 0.35), (hd - 4, bay * 0.52), (hd, bay * 0.6)], f.h)
        elif s == "p":
            body = cell & (a < 7 + (f.h < 14) * 2) & (f.h <= hd - 46 - np.array([6, 2, 0, 1, 5, 6, 11, 0, 0])[np.clip(a, 0, 8)])
        total |= body
        if attic and s == "o":
            for k in (0, 1):
                uu = a - (bay // 4 + k * bay // 2)
                total |= cell & (f.h > hd) & (f.h <= hd + attic) & ~((np.abs(uu) <= bay // 4 - 3) & (f.h < hd + attic - 3))
    c.put(total, p[1])
    c.put(total & ~side(total, 1), p[0])
    c.put(total & side(~total, 2) & (f.h < hd - thick), p[0])
    c.put(total & side(~total, -1) & (f.h < hd - thick - 2), p[2])
    c.put(total & (f.h == hd - thick), p[0])
    edges(c, total, p[2])
    return total


def roofs(c, p, items, floor=None):
    """Small houses: (x, base, width, wall height, roof) with roof g gable, l lean-to left,
    r lean-to right, f flat with a parapet, b broken wall."""
    for x, base, w, h, kind in items:
        f = Frame(x, base)
        a = w // 2
        rise = {"g": np.maximum(0, (a + 1 - np.abs(f.u)) * 2 // 3), "l": np.maximum(0, (a + f.u) // 2),
                "r": np.maximum(0, (a - f.u) // 2), "f": np.where(np.abs(f.u) > a - 2, 2, 0),
                "b": np.array([4, 6, 6, 1, 0, -3, -2, 3])[(f.u // 2) % 8]}[kind]
        m = (np.abs(f.u) <= a) & (f.h >= 0) & (f.h <= h + rise)
        if floor is not None:
            m &= ~down(floor, 1)
        c.put(m, p[1])
        c.put(m & (f.u < -a // 3), p[0])
        edges(c, m, p[2])
        if kind in "gf" and w > 9:
            c.put(f.box(a // 2 - 1, a // 2, h - 6, h - 3), p[0])


def steps(c, x0, y0, x1, y1, run, p):
    """A flight of stairs up from (x0, y0) to (x1, y1) with a solid side."""
    n = abs(x1 - x0) // run
    d = 1 if x1 > x0 else -1
    rise = (y0 - y1) / n
    for i in range(n):
        a = x0 + d * i * run
        lo, hi = min(a, a + d * run), max(a, a + d * run) - 1
        f = Frame(0, 0)
        u = (X - lo) % W
        top = round(y0 - rise * (i + 1))
        m = (u <= hi - lo) & (Y >= top) & (Y <= y0 + 12)
        c.put(m, p[1])
        c.put(m & (Y == top), p[2])


def glow(c, pts, table):
    """Warm air inside an outline, joined to the cool air by a narrow checker strip."""
    m = blob(pts)
    core = m & side(m, 3) & side(m, -3) & up(m, 3) & down(m, 3)
    c.swap(core | (m & ((X + Y) % 2 == 0)), table)


def ledges(c, p, items):
    """Broken terrace steps on a hillside: (x, y, length); light on top, shade under the lip."""
    for x, y, n in items:
        a = n * 2 // 5
        c.put(poly([(x + 1, y + 1), (x + a, y + 1), (x + a, y + 4), (x + n - 1, y + 4), (x + n - 4, y + 6), (x + a - 3, y + 6),
                    (x + a - 5, y + 3), (x + 4, y + 3)]), p[0])
        c.put(poly([(x, y), (x + a, y)]) | poly([(x + a, y + 3), (x + n, y + 3)]), p[2])


def ground(c, pts, col, lit=None, smooth=True):
    y = contour(pts, smooth)
    m = Y >= y[None, :]
    c.put(m, col)
    if lit is not None:
        c.put(m & (Y < y[None, :] + 1), lit)
    return m


def far():
    c = Canvas()
    # air: light falls through an opening in the ceiling onto the back wall of the cavern. The
    # wall is cut into upright buttresses, so the tones meet along broken rock edges.
    def pool(cx, cy, rx, ry, yy):
        d = (X - cx + W // 2) % W - W // 2
        return np.exp(-((d / rx) ** 2 + ((yy - cy) / ry) ** 2))
    fields = []
    for k in range(4):
        jag = interp(ROCK, (np.arange(W) + (0, 214, 428, 96)[k]) % W)
        yy = Y + np.round(jag * (1.0, 0.8, 0.6, 0.45)[k])[None, :]
        fields.append(1.05 * pool(372, 186, 118, 88, yy) + 0.66 * pool(110, 200, 120, 70, yy)
                      + 0.42 * pool(376, 60, 46, 90, yy) + 0.42 * np.exp(-((yy - 222) / 62.0) ** 2))
    c.put(Y >= 0, AIR[0])
    for k, cut in enumerate((0.15, 0.44, 0.76, 1.16)):
        c.put(fields[k] > cut, AIR[k + 1])

    # back ceiling and one huge natural pillar: the size of the cavern
    y = contour([(0, 96), (34, 70), (84, 46), (140, 54), (176, 34), (232, 40), (280, 22), (330, 12), (400, 8),
                 (440, 26), (486, 34), (520, 58), (560, 62), (600, 92)])
    c.put(Y < y[None, :], AIR[1])
    for x, l, w in ((92, 34, 7), (108, 20, 5), (190, 40, 8), (204, 22, 5), (478, 38, 8), (494, 24, 6), (548, 30, 7)):
        t = y[x] - 6
        c.put(poly([(x - w, t), (x + w, t), (x + w // 3, t + l * 0.55), (x + 1, t + l), (x - w // 3, t + l * 0.5)]), AIR[1])

    # plane 1: hazy skyline
    roofs(c, P1, HAZE_ROOFS)
    ground(c, [(0, 226), (90, 232), (180, 224), (270, 236), (360, 240), (450, 232), (540, 222)], P1[1], P1[2])
    tower(c, 268, 240, [(0, 7), (60, 5)], [(-6, 62), (-1, 70), (2, 64), (6, 66)], P1, courses=(40,), wins=((1, 48, 4),))
    tower(c, 300, 242, [(0, 11), (30, 10), (31, 7), (78, 5), (79, 6), (84, 5), (104, 0)], [(-20, 110), (20, 110)], P1,
          courses=(31, 80), wins=((1, 58, 6), (1, 40, 5)))
    dome(c, 342, 242, 17, 24, 15, P1, bays=4)
    tower(c, 378, 244, [(0, 6), (52, 5)], [(-6, 40), (0, 52), (6, 46)], P1, wins=((1, 34, 4),))
    tower(c, 404, 244, [(0, 9), (70, 7), (71, 8), (80, 8)], [(-9, 80), (-4, 78), (-2, 72), (3, 70), (9, 74)], P1,
          courses=(52, 71), wins=((2, 58, 5), (2, 36, 5)))
    tower(c, 432, 240, [(0, 14), (26, 14)], [(-14, 26), (0, 38), (14, 26)], P1, wins=((3, 14, 4), (-3, 14, 4)))
    tower(c, 40, 236, [(0, 8), (66, 6), (67, 7), (72, 6), (90, 0)], [(-20, 95), (20, 95)], P1, courses=(44, 67), wins=((1, 50, 6),))
    tower(c, 66, 236, [(0, 12), (34, 12)], [(-12, 30), (-4, 38), (4, 34), (12, 24)], P1, wins=((2, 18, 5),))
    tower(c, 116, 236, [(0, 6), (76, 4)], [(-6, 70), (0, 80), (6, 66)], P1, courses=(50,), wins=((1, 56, 5),))

    # plane 2: aqueduct and the great pillar
    pil = blob([(604, 372), (596, 250), (606, 190), (612, 140), (604, 96), (586, 60), (570, -20), (700, -20), (676, 50),
                (660, 100), (656, 150), (664, 205), (676, 262), (680, 372)])
    c.put(pil, P2[1])
    c.put(pil & poly([(560, -4), (620, -4), (626, 40), (638, 74), (634, 104), (641, 138), (631, 176), (637, 214), (628, 262),
                      (634, 372), (590, 372)]), P2[0])
    c.put(pil & poly([(596, 372), (604, 250), (612, 206), (618, 150), (612, 110), (604, 70), (590, 30), (560, -4), (560, 372)]),
          P2[1])
    for q in ([(700, -4), (676, 40), (664, 78), (658, 112), (650, 104), (656, 66), (654, 30), (668, -4)],
              [(655, 118), (656, 152), (662, 196), (652, 184), (647, 150)],
              [(662, 202), (674, 262), (678, 300), (664, 300), (660, 250), (654, 222)],
              [(641, 176), (648, 204), (645, 244), (638, 262), (640, 214)]):
        c.put(pil & poly(q), P2[2])
    arcade(c, 226, 186, 300, 30, "ooohp.Hoooooo", P2, attic=0)
    g2 = ground(c, [(0, 256), (60, 262), (120, 258), (200, 250), (260, 262), (330, 272), (420, 268), (480, 256), (560, 250),
               (610, 252)], P2[1], P2[2])

    roofs(c, P2, [(30, 266, 24, 12, "g"), (56, 268, 18, 20, "r"), (78, 268, 22, 9, "b"), (290, 276, 22, 10, "b"),
                  (316, 278, 18, 14, "g"), (436, 276, 20, 13, "l"), (458, 270, 24, 18, "g"), (556, 258, 22, 12, "g"),
                  (578, 258, 18, 19, "l")], g2)
    ledges(c, P2, [(8, 268, 32), (300, 284, 38), (548, 268, 28), (612, 265, 24)])

    # plane 3: the domed hall on its terrace (focus), the leaning tower and the stair
    tower(c, 116, 280, [(0, 13), (90, 11), (91, 13), (100, 13)], [(-13, 92), (-9, 100), (-5, 99), (-3, 93), (2, 91), (6, 97), (13, 100)],
          P3, courses=(40, 91), wins=((3, 60, 7), (3, 46, 0)), lamps=((3, 72, 5),))
    dome(c, 190, 280, 37, 44, 38, P3, bays=6,
         cup=False, hole=lambda f: (f.u > interp([(44, 40), (49, 31), (52, 33), (56, 22), (61, 25), (65, 13), (70, 16),
                                                  (74, 2), (78, 5), (82, -6)], f.h)) & (f.h > 47))
    for q, top in ((0.98, 74), (0.62, 79), (0.24, 70)):       # bare ribs across the breach
        rib = [(190 + q * 37 * (1 - ((h - 44) / 38) ** 2.1) ** 0.5, 280 - h) for h in range(46, top)]
        c.put(path(rib, 2 if q > 0.9 else 1, smooth=False), P3[1])
    for u in (-18, -6, 18):                                     # lanterns still burn inside
        c.put(Frame(190, 280).arch(u, 14, 2, 3, 9), LAMP[0])
        c.put(Frame(190, 280).box(u - 1, u + 1, 15, 20), LAMP[1])
    tower(c, 244, 282, [(0, 9), (66, 8), (67, 10), (74, 10)], [(-10, 74), (-6, 70), (0, 66), (10, 60)], P3,
          courses=(30,), wins=(), lamps=((2, 44, 5),))
    tower(c, 512, 286, [(0, 15), (60, 13), (61, 11), (118, 10), (119, 12), (128, 12)],
          [(-12, 116), (-7, 128), (-3, 126), (0, 118), (5, 122), (12, 110)], P3, lean=0.09,
          courses=(61, 100), wins=((3, 84, 8), (3, 40, 8)), lamps=((3, 68, 5),))
    g3 = ground(c, [(0, 292), (50, 288), (90, 286), (150, 286), (230, 290), (262, 306), (300, 312), (330, 314), (370, 312), (430, 304),
                   (470, 286), (520, 280), (580, 284)], P3[1], P3[2])
    # collapsed bridge from the leaning tower to an abutment
    br = poly([(520, 226), (546, 228), (551, 231), (556, 230), (560, 235), (554, 238), (548, 238), (540, 243), (534, 251),
               (530, 262), (529, 284), (512, 284)])
    ab = poly([(586, 292), (588, 262), (584, 250), (578, 242), (572, 240), (576, 234), (582, 235), (586, 229), (606, 228),
               (608, 292)])
    for m in (br, ab):
        c.put(m, P3[1])
        c.put(m & side(~m, 2) & (Y > 236), P3[0])
        c.put(m & (Y == 236), P3[0])
        edges(c, m, P3[2])
    # terrace wall with empty niches, and the great stair down from it
    tw = poly([(92, 280), (262, 280), (262, 330), (92, 330)])
    c.put(tw, P3[1])
    c.put(tw & (Y < 283), P3[2])
    c.put(tw & (Y == 284), P3[0])
    for x in (104, 128, 152, 206, 230, 252):
        c.put(Frame(x, 306).arch(0, 0, 5, 5, 9), P3[0])
        c.put(Frame(x, 306).arch(1, 0, 3, 4, 8), GROUND)
        c.put(Frame(x, 306).box(-6, 6, -1, -1), P3[2])
    roofs(c, P3, [(62, 292, 26, 14, "b"), (88, 288, 22, 20, "g"), (470, 292, 24, 10, "b")], g3)
    ledges(c, P3, [(12, 299, 36), (484, 295, 40), (606, 298, 24)])
    steps(c, 333, 316, 263, 280, 7, P3)
    steps(c, 400, 318, 470, 286, 7, P3)
    ground(c, [(0, 312), (14, 311), (18, 306), (30, 305), (34, 311), (58, 313), (62, 309), (78, 308), (84, 314), (112, 317),
               (117, 312), (131, 313), (136, 318), (170, 316), (174, 307), (188, 306), (192, 317), (226, 319), (232, 314),
               (246, 315), (252, 321), (290, 325), (296, 321), (312, 322), (318, 327), (352, 328), (357, 323), (366, 322),
               (371, 327), (410, 324), (416, 317), (432, 316), (438, 321), (468, 315), (472, 306), (480, 305), (484, 312),
               (516, 309), (520, 303), (538, 304), (542, 310), (574, 311), (580, 305), (596, 306), (600, 311)], GROUND,
           P3[0], smooth=False)

    # warm air round the lanterns: same values, warmer hue, only on what lies behind them
    warm = [(AIR[2], GLOW[0]), (AIR[3], GLOW[1]), (AIR[4], GLOW[2]), (P1[0], GLOW[0]), (P1[1], GLOW[0]), (P1[2], GLOW[2])]
    glow(c, [(100, 262), (90, 244), (102, 232), (100, 216), (116, 207), (146, 201), (160, 193), (196, 189), (222, 195),
                 (236, 206), (254, 212), (252, 226), (262, 238), (254, 262), (180, 280)], warm)
    glow(c, [(500, 230), (499, 214), (510, 206), (528, 203), (540, 212), (549, 222), (540, 236), (512, 240)], warm)

    # roots through the opening
    for pts, w in (([(338, 0), (342, 24), (336, 46), (341, 70)], 3), ([(352, 0), (350, 18), (356, 38), (353, 58), (357, 82), (354, 104)], 3),
                   ([(350, 30), (346, 44), (347, 60)], 2), ([(392, 0), (388, 22), (394, 44), (391, 62)], 3),
                   ([(393, 40), (398, 52), (397, 74), (400, 88)], 2), ([(410, 0), (412, 18), (408, 36)], 2),
                   ([(148, 0), (152, 24), (147, 48), (150, 66)], 2), ([(246, 0), (243, 20), (248, 44)], 2)):
        c.put(path(pts, w, 1), P3[1])
    # front ceiling: broken rock
    y = contour([(0, 42), (16, 44), (20, 34), (44, 28), (50, 33), (56, 22), (88, 14), (92, 19), (100, 10), (146, 12), (151, 22),
                 (166, 18), (171, 11), (206, 7), (212, 12), (222, 5), (300, 3), (320, 10), (334, 14), (344, 9), (362, 4),
                 (384, 5), (392, 12), (414, 8), (422, 2), (462, 7), (467, 15), (482, 12), (488, 20), (518, 24), (524, 33), (536, 29),
                 (542, 24), (578, 31), (586, 40), (604, 36), (612, 45), (628, 47)], smooth=False)
    c.put(Y < y[None, :], P3[0])
    c.put((Y < np.minimum(y - 6, np.roll(y, 31) - 9)[None, :]), GROUND)
    c.a[..., 3] = 255
    return c.a


# --- mid palette: nearer, so darker and more violet; only the top edges catch light ------------
M = [hx(c) for c in ("1c1630", "261f3d", "2e2645", "3a3052", "4b4061")]    # deep shade body plane edge
MO = [hx(c) for c in ("1c3036", "25413c", "335442")]                          # moss
LEAF = {"d": MO[0], "m": MO[1], "l": MO[2]}
LEAVES = ((".mml.", "dmmll", "ddmm.", ".d..."), (".ll..", "mmll.", "dmmml", ".ddm.", "..d.."),
          ("lm...", "mmlm.", ".dmmm", "..dd."), (".ml", "dmm", ".d."), (".m", "dm", "d."))
MOSS_TUFTS = ((".llllmmm.", "mmmmmmmdm", ".mdmmd.d.", ".d.md..d.", "...d....."),
              (".lllmm.", "mmmmmmm", "dmmdmd.", ".dm.d..", ".d.....", ".d....."), (".llm.", "mmmmd", ".d.d."))


def vine(c, pts, leaves):
    """Hanging stem; leaves: (position 0..1, side, cluster index) placed by hand."""
    c.put(path(pts, 2, 1), MO[0])
    p = K.spline(pts, closed=False, steps=16)
    for t, sd, k in leaves:
        x, y = p[int(t * (len(p) - 1))]
        art = LEAVES[k]
        if sd < 0:
            art = [r[::-1] for r in art]
        c.stamp(art, round(x) + (0 if sd > 0 else 1 - len(art[0])), round(y) - 1, LEAF)


def block(c, x, y, w, h, deg=0.0, tone=2):
    """A fallen ashlar: lit top face, body, shaded left end. (x, y) is the middle of its base."""
    q = K.xform([(-w / 2, -h), (w / 2, -h), (w / 2, 0), (-w / 2, 0)], (x, y), deg)
    m = poly(q)
    c.put(m, M[tone])
    c.put(m & poly(K.xform([(-w / 2, -h), (-w / 2 + w * 0.3, -h), (-w / 2 + w * 0.22, 2), (-w / 2, 2)], (x, y), deg)), M[1])
    c.put(m & poly(K.xform([(-w / 2, -h), (w / 2, -h), (w / 2, -h + 1), (-w / 2, -h + 1)], (x, y), deg)), M[3])
    edges(c, m, M[4])
    c.put(m & ~up(m, 1), M[0])


def column(c, cx, base, height, r, crown=None, lean=0.0, drums=(), chips=(), cap=True):
    """Fluted shaft of stacked drums. crown: (u, h) broken top line. chips: (u, h, r) bites."""
    f = Frame(cx, base, lean)
    t = np.clip(f.h / height, 0, 1)
    half = np.round(r - 2.2 * t ** 1.6).astype(int)
    top = np.round(interp(crown, f.u)).astype(int) if crown else np.full_like(f.h, height)
    m = (np.abs(f.u) <= half) & (f.h >= 0) & (f.h <= top)
    for u, h, k in chips:
        m &= ~((np.abs(f.u - u) + np.where(f.h > h, (f.h - h) * 0.45, (h - f.h) * 1.7)) <= k)
    c.put(m, M[2])
    c.put(m & (f.u < -half * 0.3), M[1])
    c.put(m & (f.u < -half + 3), M[0])
    c.put(m & (f.u >= half * 0.34) & (f.u <= half * 0.76), M[3])
    for q in (-0.36, 0.0, 0.32, 0.78):
        fl = m & (f.u == np.round(half * q).astype(int))
        for h0, h1 in drums:                       # flutes are worn away in places
            c.put(fl & (f.h > h0 + 3) & (f.h < h1 - 3), M[1] if q > -0.3 else M[0])
    for h0, h1 in drums:
        c.put(m & (f.h == h0), M[0])
        c.put(m & (f.h == h0 - 1) & (f.u > -half * 0.2), M[3])
    edges(c, m, M[4])
    c.put(m & side(~m, -1) & (f.u > 0) & (f.h % 37 > 9), M[3])
    if cap and crown is None:
        for a, b, w, tn in ((0, 2, r - 1, 3), (2, 5, r + 1, 2), (5, 8, r + 3, 2), (8, 13, r + 5, 2)):
            c.put(f.box(-w, w, height + a, height + b), M[tn])
            c.put(f.box(-w, -w // 3, height + a, height + b), M[1])
        c.put(f.box(-r - 5, r + 5, height + 8, height + 8), M[0])
        c.put(f.box(-r - 5, r + 5, height + 13, height + 13), M[4])
        c.put(f.box(r // 3, r + 5, height + 11, height + 12), M[3])
    # plinth
    c.put(f.box(-r - 4, r + 4, -6, 5), M[2])
    c.put(f.box(-r - 4, -r // 3, -6, 5), M[1])
    c.put(f.box(-r - 4, r + 4, 5, 5), M[4])
    c.put(f.box(-r - 2, r + 2, 6, 8), M[2])
    c.put(f.box(-r - 2, -r // 3, 6, 8), M[1])
    c.put(f.box(-r // 3, r + 2, 8, 8), M[3])
    return f


def voussoirs(c, cx, cy, r0, r1, a0, a1, n):
    """Part of an arch ring built from wedge stones, angles in degrees from the right, upwards."""
    def at(r, a):
        return cx + np.cos(a) * r, cy - np.sin(a) * r
    cuts = [np.radians(a0 + (a1 - a0) * i / n) for i in range(n + 1)]
    ring = np.zeros_like(X, bool)
    for i in range(n):
        a, b, rr = cuts[i], cuts[i + 1], r1 + (0, 2, 0, 3, 1)[i % 5]
        m = poly([at(r0, a), at(rr, a), at(rr, b), at(r0, b)])
        ring |= m
        c.put(m, M[2 if i % 3 else 1])
        c.put(m & poly([at(r0, a), at(r0, b), at(r0 + 3, b), at(r0 + 3, a)]), M[0])
    # the break: the last joint is a ragged edge
    q = [at(r, cuts[-1] - np.radians(d)) for r, d in ((r0, 1), (r0 + 3, 5), (r0 + 5, 3), (r0 + 8, 8), (r0 + 11, 2), (r1 + 1, 4))]
    m = poly([at(r0, cuts[-1]), *q, at(r1 + 1, cuts[-1])])
    ring |= m
    c.put(m, M[2])
    for a in cuts[1:]:
        c.put(ring & path([at(r0, a), at(r1 + 3, a)], 1, smooth=False), M[0])
    c.put(ring & ~down(ring | (c.a[..., 3] > 0)), M[4])


def mid():
    c = Canvas()
    # broken arch between the pair of columns, then the entablature they still carry
    sp = poly([(116, 126), (116, 98), (121, 97), (121, 90), (128, 89), (129, 84), (139, 83), (140, 79), (152, 79), (150, 126)])
    ring_in = (X - 178) ** 2 + (Y - 126) ** 2 >= 40 ** 2
    c.put(sp & ring_in, M[2])
    c.put(sp & ring_in & (X < 121), M[1])
    for y0, x0 in ((98, 124), (107, 119), (117, 125), (89, 134)):
        c.put(sp & ring_in & (Y == y0), M[1])
        c.put(sp & ring_in & (X == x0) & (Y > y0) & (Y < y0 + 9), M[1])
    edges(c, sp & ring_in, M[4])
    voussoirs(c, 178, 127, 39, 52, 180, 78, 8)
    column(c, 62, 314, 174, 13, drums=((8, 40), (40, 76), (76, 108), (108, 142), (142, 174)), chips=((13, 74, 6), (-12, 144, 5)))
    column(c, 126, 314, 174, 13, drums=((8, 34), (34, 70), (70, 104), (104, 140), (140, 174)), chips=((12, 110, 5), (-13, 36, 6)))
    ent = poly([(42, 126), (42, 112), (38, 110), (38, 106), (66, 106), (70, 109), (84, 108), (90, 105), (112, 105), (116, 108), (117, 126)])
    c.put(ent, M[2])
    c.put(ent & (Y > 111) & (Y < 115), M[1])
    c.put(ent & (Y == 126), M[0])
    c.put(ent & (X < 60) & (Y > 110), M[1])
    c.put(ent & poly([(88, 117), (107, 117), (104, 122), (91, 123)]), M[3])
    for x in (76, 113):
        c.put(ent & (X == x) & (Y > 113), M[0])
    edges(c, ent, M[4])

    # stump, tall broken column, and a half column with a lintel fallen against it
    column(c, 322, 318, 74, 12, crown=[(-12, 56), (-8, 62), (-5, 61), (-1, 72), (3, 74), (6, 66), (12, 63)],
           drums=((8, 36), (36, 74)), chips=((12, 34, 5),))
    column(c, 498, 314, 226, 14, lean=0.05, crown=[(-14, 204), (-9, 214), (-6, 212), (-2, 226), (2, 223), (5, 210), (9, 212), (14, 198)],
           drums=((8, 44), (44, 82), (82, 122), (122, 160), (160, 194), (194, 226)), chips=((14, 120, 7), (-13, 80, 5), (13, 162, 4)))
    column(c, 572, 316, 116, 13, crown=[(-13, 112), (-7, 116), (-3, 108), (2, 106), (6, 97), (13, 94)],
           drums=((8, 42), (42, 78), (78, 116)), chips=((-13, 44, 6),))
    lin = poly([(583, 237), (594, 230), (666, 328), (653, 334)])
    c.put(lin, M[2])
    c.put(lin & poly([(583, 237), (586, 235), (657, 332), (653, 334)]), M[1])
    c.put(lin & poly([(590, 232), (595, 230), (667, 328), (662, 331)]), M[3])
    edges(c, lin, M[4])

    # uneven ground, then blocks lying on it
    y = contour([(0, 316), (22, 311), (44, 309), (90, 308), (142, 310), (168, 317), (196, 322), (232, 325), (262, 321), (296, 316),
                 (344, 315), (376, 320), (412, 326), (446, 321), (474, 313), (524, 310), (560, 311), (600, 309), (626, 312)])
    g = Y >= y[None, :]
    c.put(g, M[1])
    c.put(Y >= y[None, :] + 14 + (np.roll(y, 61) % 7)[None, :], M[0])
    edges(c, g, M[3])
    for x, yy, w, h, d, tn in ((178, 322, 26, 13, -8, 2), (199, 325, 15, 9, 14, 2), (158, 316, 14, 8, 6, 1), (30, 316, 20, 9, 5, 2),
                               (94, 312, 18, 7, -4, 1), (352, 321, 24, 14, 10, 2), (376, 325, 16, 9, -12, 2), (292, 321, 16, 8, -9, 1),
                               (462, 321, 24, 11, -7, 2), (446, 326, 13, 8, 16, 1), (534, 315, 20, 10, 7, 2), (606, 314, 22, 9, -5, 1),
                               (240, 330, 18, 7, 4, 1), (418, 331, 16, 6, -5, 1)):
        block(c, x, yy, w, h, d, tn)
    # a fallen drum seen from its end
    for x, yy, r in ((394, 315, 10),):
        d = (X - x) ** 2 + (Y - yy) ** 2
        c.put(d <= r * r + 2, M[2])
        c.put((d <= r * r + 2) & (X - x + (yy - Y) * 0.5 < -3), M[1])
        c.put((d <= 14) | ((d > 40) & (d < 52) & (X < x)), M[0])
        edges(c, d <= r * r + 2, M[4])

    # moss on the ledges
    for x, yy, k in ((44, 106, 0), (50, 106, 1), (58, 106, 2), (92, 105, 1), (98, 105, 0), (122, 90, 2), (131, 84, 1), (142, 79, 0),
                     (46, 308, 2), (104, 308, 0), (110, 308, 1), (311, 257, 0), (314, 256, 2), (321, 246, 2), (499, 103, 0), (560, 201, 0), (566, 200, 1), (580, 217, 2), (596, 233, 2), (605, 245, 1), (170, 309, 0),
                     (176, 308, 1), (344, 307, 1), (350, 308, 2), (456, 310, 0), (526, 306, 2), (530, 305, 1), (16, 313, 0),
                     (22, 311, 2), (262, 321, 1), (268, 320, 0), (404, 325, 2), (612, 305, 2), (232, 324, 0)):
        c.stamp(MOSS_TUFTS[k], x, yy, LEAF)

    # vines: a few long ones in groups, with leaves in clusters
    vine(c, [(48, 112), (45, 130), (49, 150), (46, 172), (50, 190)],
         ((0.08, 1, 1), (0.14, -1, 0), (0.24, 1, 2), (0.42, -1, 1), (0.48, 1, 0), (0.7, 1, 3), (0.76, -1, 4), (0.97, 1, 4)))
    vine(c, [(102, 108), (100, 122), (104, 138), (101, 152)], ((0.1, 1, 2), (0.22, -1, 1), (0.5, 1, 1), (0.6, -1, 3), (0.95, 1, 4)))
    vine(c, [(142, 104), (146, 122), (142, 140), (146, 158), (143, 176)],
         ((0.1, 1, 1), (0.2, -1, 2), (0.3, 1, 0), (0.58, -1, 1), (0.64, 1, 3), (0.95, -1, 4)))
    vine(c, [(232, -4), (236, 24), (230, 52), (235, 80), (232, 104)],
         ((0.2, 1, 2), (0.26, -1, 1), (0.34, 1, 0), (0.55, -1, 2), (0.6, 1, 1), (0.8, 1, 3), (0.97, -1, 4)))
    vine(c, [(244, -4), (241, 20), (246, 44), (243, 66)], ((0.3, 1, 1), (0.4, -1, 0), (0.72, 1, 3), (0.95, 1, 4)))
    vine(c, [(404, -4), (400, 18), (405, 40), (402, 58)], ((0.35, -1, 1), (0.45, 1, 2), (0.75, -1, 3), (0.95, 1, 4)))
    vine(c, [(612, -4), (616, 26), (610, 54), (614, 82)], ((0.25, 1, 2), (0.33, -1, 1), (0.6, 1, 1), (0.66, -1, 3), (0.95, 1, 4)))
    vine(c, [(622, -4), (625, 16), (621, 36)], ((0.4, 1, 1), (0.55, -1, 3), (0.95, 1, 4)))
    vine(c, [(518, 104), (522, 122), (517, 142), (520, 162)], ((0.05, 1, 2), (0.2, -1, 1), (0.3, 1, 1), (0.6, 1, 3), (0.95, -1, 4)))
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


# --- near palette: silhouettes, drawn half transparent over the play field --------------------
N = [hx(c) for c in ("0f0b18", "1b1628", "142226", "1d2e31")]                 # dark plane leaf lit-leaf


def tongue(c, x, y, dx, rise, sag, w, col, back):
    """One broad arching leaf from (x, y): widest a third of the way up, the upper half lit."""
    p = np.array(K.spline([(x, y), (x + dx * 0.25, y - rise * 0.8), (x + dx * 0.68, y - rise), (x + dx, y - rise + sag)],
                          closed=False, steps=10))
    t = np.linspace(0, 1, len(p))
    half = w * np.interp(t, [0, 0.35, 0.75, 1], [0.45, 1, 0.75, 0])
    d = np.gradient(p, axis=0)
    n = np.stack([d[:, 1], -d[:, 0]], 1) / np.maximum(np.hypot(*d.T), 1e-6)[:, None] * (1 if dx > 0 else -1)
    lo, hi = p - n * half[:, None], p + n * half[:, None]
    c.put(poly([*map(tuple, lo), *map(tuple, p[::-1])]), back)
    c.put(poly([*map(tuple, p), *map(tuple, hi[::-1])]), col)


def rubble(c, x, y, w, h, deg):
    """A worked stone as a silhouette: only its upper edge is told apart. (x, y): middle of its base."""
    m = poly(K.xform([(-w / 2, -h), (w * 0.3, -h), (w / 2, -h * 0.7), (w / 2, 4), (-w / 2, 4)], (x, y), deg))
    c.put(m, N[0])
    edges(c, m, N[1])


def near():
    c = Canvas()
    # top edge: broken vault. Dressed stones step down where it is thick; almost nothing between.
    y = contour([(0, 17), (14, 21), (19, 14), (40, 11), (46, 15), (58, 8), (84, 5), (120, 2), (170, 1), (214, 2), (246, 5),
                 (252, 10), (270, 13), (276, 20), (292, 22), (297, 15), (318, 12), (324, 7), (350, 4), (398, 1), (470, 1),
                 (512, 3), (540, 8), (546, 13), (566, 12), (572, 19), (590, 24), (612, 26), (618, 20)], smooth=False)
    c.put(Y < y[None, :], N[0])
    for x0, x1, d, k in ((20, 40, 20, 3), (42, 57, 14, -2), (252, 269, 17, 2), (296, 317, 21, -4), (319, 331, 12, 2),
                         (150, 167, 7, -2), (420, 445, 10, 2), (447, 476, 17, -4), (478, 493, 9, -3), (546, 569, 21, 4)):
        # one dressed stone each, hanging askew: the lower edge runs k pixels down to the right
        lo = d - max(k, 0), d - max(-k, 0)
        c.put(poly([(x0, -2), (x1, -2), (x1, lo[1] - 3 + max(k, 0)), (x1 - 3, lo[1] + max(k, 0)), (x0 + 2, lo[0] + max(-k, 0)),
                    (x0, lo[0] - 2 + max(-k, 0))]), N[0])
    # hanging roots: thick at the vault, forked, thin at the end
    for pts, w in (([(604, 10), (600, 28), (606, 42), (601, 56), (604, 74)], 8), ([(603, 34), (612, 46), (611, 60)], 4),
                   ([(602, 44), (595, 54), (596, 66)], 3), ([(584, 10), (588, 26), (583, 38), (586, 50)], 5),
                   ([(622, 10), (618, 26), (624, 38), (622, 46)], 4), ([(8, 10), (12, 26), (8, 38), (10, 52)], 6),
                   ([(10, 26), (18, 34), (18, 44)], 3), ([(284, 10), (288, 28), (282, 42), (285, 62)], 7),
                   ([(285, 30), (293, 40), (292, 50)], 3), ([(272, 8), (269, 22), (273, 34)], 4),
                   ([(80, 0), (82, 12), (79, 20)], 3), ([(530, 0), (528, 14), (531, 24)], 3)):
        c.put(path(pts, w, 1), N[0])
    # two leafy trailers off the lintel and the vault
    for pts, leaves in (([(462, 10), (459, 24), (463, 38), (460, 52)], ((0.25, 1, 1), (0.42, -1, 0), (0.62, 1, 2), (0.8, -1, 3), (0.97, 1, 3))),
                        ([(312, 12), (315, 24), (311, 36)], ((0.3, -1, 1), (0.55, 1, 2), (0.95, -1, 3))),
                        ([(50, 10), (47, 22), (51, 34)], ((0.3, 1, 2), (0.6, -1, 1), (0.95, 1, 3)))):
        c.put(path(pts, 2, 1), N[0])
        p = K.spline(pts, closed=False, steps=16)
        for t, sd, k in leaves:
            x, yy = p[int(t * (len(p) - 1))]
            art = LEAVES[k] if sd > 0 else [r[::-1] for r in LEAVES[k]]
            c.stamp(art, round(x) + (0 if sd > 0 else 1 - len(art[0])), round(yy) - 1, {"d": N[0], "m": N[2], "l": N[3]})
    # bottom edge: three groups of fallen masonry and leaves with open ground between them
    y = contour([(0, 350), (10, 349), (14, 345), (32, 343), (38, 349), (70, 352), (100, 353), (106, 349), (122, 350), (126, 355),
                 (190, 357), (250, 357), (262, 353), (268, 349), (286, 347), (294, 351), (318, 350), (324, 345), (340, 346),
                 (346, 352), (380, 355), (440, 357), (500, 356), (508, 352), (524, 353), (530, 350), (548, 347), (552, 342), (572, 341),
                 (580, 347), (606, 348), (612, 344), (628, 345)], smooth=False)
    for s in ((58, 356, 26, 13, -9), (84, 358, 15, 8, 14), (336, 354, 30, 15, 7), (356, 358, 16, 9, -16), (518, 358, 24, 12, -12),
              (606, 354, 26, 14, 8), (232, 361, 22, 8, 5), (438, 361, 18, 7, -6)):
        rubble(c, *s)
    # a column drum on its side, a toppled capital and the foot of a wall
    for q in (((338, 334), (378, 341), (376, 360), (334, 352)), ((492, 341), (520, 333), (524, 338), (518, 341), (522, 349), (500, 358)),
              ((164, 347), (178, 346), (178, 351), (191, 350), (192, 354), (206, 354), (206, 362), (160, 362))):
        m = poly(q)
        c.put(m, N[0])
        edges(c, m, N[1])
    for fx, fy, leaves in (   # dark leaves behind the lit ones
            (26, 358, ((-38, 11, 13, 2.8), (-19, 24, 7, 2.6), (20, 25, 7, 2.6), (39, 11, 13, 2.6))),
            (304, 360, ((-36, 12, 13, 2.8), (-16, 24, 6, 2.6), (20, 21, 8, 2.6))),
            (564, 358, ((-46, 11, 15, 2.8), (-25, 23, 9, 2.8), (27, 25, 8, 2.8), (46, 12, 14, 2.8)))):
        for q in leaves:
            tongue(c, fx, fy, *q, N[1], N[0])
    m = Y >= y[None, :]
    c.put(m, N[0])
    edges(c, m, N[1])
    for fx, fy, leaves in (   # in front: broad leaves, (tip dx, rise, sag, half width)
            (30, 358, ((-26, 17, 9, 2.6), (-11, 25, 4, 2.8), (9, 27, 4, 2.8), (25, 18, 10, 2.6))),
            (112, 361, ((-20, 13, 7, 2.3), (-6, 20, 3, 2.4), (15, 16, 6, 2.4))),
            (312, 360, ((-22, 16, 9, 2.6), (-7, 24, 3, 2.8), (12, 25, 5, 2.8), (27, 15, 10, 2.5))),
            (416, 362, ((-14, 15, 6, 2.3), (6, 19, 3, 2.4), (20, 12, 7, 2.2))),
            (556, 358, ((-30, 14, 10, 2.6), (-14, 24, 6, 2.8), (3, 29, 3, 3.0), (18, 22, 7, 2.8), (32, 12, 10, 2.4)))):
        for i, q in enumerate(leaves):
            tongue(c, fx + (i - len(leaves) // 2) * 2, fy, *q, N[3] if q[0] > 0 else N[2], N[2] if q[0] > 0 else N[0])
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


def fog():
    """The haze band before the colonnade (640x120): sheets of mist with long wavy tops in the air's own
    slate blue. Flat steps of alpha, joined by a two-pixel ordered edge, never a field of dots."""
    y, x = np.mgrid[0:120, 0:W]
    t = 2 * np.pi * x / W
    a = np.zeros((120, W))
    for k, (top, amp, n, ph) in enumerate(((34, 13, 2, 0.4), (55, 11, 3, 2.3), (74, 8, 2, 4.0), (92, 6, 3, 5.4), (108, 4, 4, 1.0))):
        edge = top + np.round(amp * (0.7 * np.sin(n * t + ph) + 0.3 * np.sin((2 * n + 1) * t + 2.1 * ph)), 6)
        a = np.where((y >= edge) & ((y >= edge + 3) | ((x + y) % 2 == 0)), 16 * (k + 1), a)
    out = np.zeros((120, W, 4), np.uint8)
    out[..., :3] = hx("666e9a")[:3]
    out[..., 3] = a
    return out


BACKGROUNDS = {"ruins_bg_far": far, "ruins_bg_mid": mid, "ruins_bg_near": near}
FILES = {"lights/fog_ruins.png": fog}
