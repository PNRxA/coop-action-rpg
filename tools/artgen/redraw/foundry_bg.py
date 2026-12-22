"""Cinderworks, three parallax layers (640x360, period 640): a dead foundry city inside a cavern.

far  - banked smoke, kilns and furnaces in three planes, one slow pour of slag as the only light (opaque)
mid  - gantry crane with a ladle, half a blast furnace, a toppled chimney, bellows (transparent)
near - black silhouettes of chains, pipes and scrap at the top and bottom edge (transparent)
"""
from __future__ import annotations

import artkit as K
import numpy as np
from backdrop_kit import H, W, X, Y, Canvas, Frame, blob, contour, down, interp, path, poly, side, up
from palette import hx
from redraw.ruins_bg import edges, ground, ledges, roofs

# --- far palette: cool slate air from the vault to the horizon, then each plane as shade / body / light ---
AIR = [hx(c) for c in ("23243a", "2a2d46", "333852", "3e4560", "4a526e")]
VAULT = hx("26283f")
P1 = [hx(c) for c in ("343a55", "3a415c", "465069")]      # farthest, haziest
P2 = [hx(c) for c in ("292c46", "2f334f", "3d435f")]
FOOT = hx("414964")                                         # plane 1 sinking in the mist
P3 = [hx(c) for c in ("201f37", "272742", "383a56")]      # nearest works
GROUND = hx("19182b")
WARM = [hx(c) for c in ("504a66", "604f64", "6c535f")]    # haze lit by the slag, outside to inside
WARM_P = [hx(c) for c in ("3b3650", "4b3d53", "644a56")]  # the same light on plane 2
SLAG = [hx(c) for c in ("7a4044", "a2523c", "ae5c3a")]


def profile(points):
    """Half width by height as a smooth curve through hand-placed (h, half) points."""
    return sorted(K.spline(points, closed=False, steps=8))


def solid(c, f, prof, p, crown=None, rings=(), shade=0.35, bulge=2):
    """Turned body (kiln, furnace, stack) with a dark side, a lit right rim and iron rings that
    curve with it. crown: (u, top height) points of a broken top."""
    hi = prof[-1][0]
    half = np.round(interp(prof, f.h)).astype(int)
    top = np.round(interp(crown, f.u)) if crown else hi
    m = (np.abs(f.u) <= half) & (f.h >= 0) & (f.h <= top)
    s = f.u / (half + 0.5)
    c.put(m, p[1])
    c.put(m & (s < -shade), p[0])
    c.put(m & (f.u >= half) & (half > 3), p[2])
    for h in rings:
        arc = np.round(h + bulge * np.sqrt(np.clip(1 - s * s, 0, 1)))
        c.put(m & (f.h == arc) & (s > -0.1), p[2])
        c.put(m & (f.h == arc - 1), p[0])
    c.put(m & ~down(m) & (s > -0.6), p[2])
    return m


def kiln(c, cx, base, r, height, p, lean=0.0, neck=0.3, crown=None, mouth=True, rings=(0.3, 0.62), door=GROUND):
    """Bottle kiln: swollen belly, long shoulder, narrow neck with a collar."""
    f = Frame(cx, base, lean)
    n = max(2, r * neck)
    m = solid(c, f, profile([(0, r * 0.94), (height * 0.16, r), (height * 0.36, r * 0.93), (height * 0.56, r * 0.64),
                             (height * 0.74, n * 1.2), (height, n)]), p, crown, [round(height * q) for q in rings])
    if crown is None:
        k = round(n) + 1
        c.put(f.box(-k, k, height - 3, height - 1), p[1])
        c.put(f.box(-k, -k // 3, height - 3, height - 1), p[0])
        c.put(f.box(-k, k, height, height), p[2])
    if mouth:
        a = max(2, r // 5)
        c.put(f.arch(r // 6, 0, a, a, a + 1) & m, p[0] if door is None else door)
    return f, m


def stack(c, cx, base, height, w0, w1, p, lean=0.0, rings=(), crown=None, collar=True):
    f = Frame(cx, base, lean)
    m = solid(c, f, [(0, w0 + 2), (6, w0 + 2), (7, w0), (height, w1)], p, crown, rings, bulge=1)
    if collar and crown is None:
        c.put(f.box(-w1 - 1, w1 + 1, height - 4, height), p[1])
        c.put(f.box(-w1 - 1, -1, height - 4, height), p[0])
        c.put(f.box(-w1 - 1, w1 + 1, height, height), p[2])
    return f, m


def haze(c, pts, table):
    """Mist round the feet of a plane: everything of it below a soft line one step paler."""
    y = contour(pts)
    c.swap(Y >= y[None, :], table)


def shelves(c, items, col):
    """Long flat banks of smoke: (x, y, length, thickness), blunt at one end and drawn out at the other."""
    for x, y, n, t in items:
        s = 1 if n > 0 else -1
        c.put(blob([(x, y), (x + s * t, y - t * 0.8), (x + n * 0.3, y - t), (x + n * 0.6, y - t * 0.45), (x + n, y),
                    (x + n * 0.55, y + t * 0.3), (x + n * 0.2, y + t * 0.5)]), col)


def far():
    c = Canvas()
    # vault, then the quarried walls of the cavern: benches stepping down to a gap in the middle
    c.put(Y >= 0, AIR[0])
    for tone, lit, pts in (
            (AIR[1], None, [(0, 48), (22, 50), (28, 72), (58, 75), (64, 60), (96, 58), (104, 88), (150, 92), (156, 78), (176, 80), (186, 112), (232, 114), (240, 136),
                            (330, 140), (338, 118), (382, 114), (390, 86), (430, 84), (436, 98), (468, 96), (476, 60), (520, 56), (526, 66), (560, 64), (570, 40), (618, 38)]),
            (AIR[2], None, [(0, 96), (44, 98), (52, 122), (88, 126), (94, 112), (128, 114), (138, 146), (196, 150), (204, 166), (400, 168), (408, 142), (446, 138), (452, 150), (490, 148),
                            (500, 108), (546, 104), (552, 116), (578, 114), (588, 84), (628, 82)]),
            (AIR[3], None, [(0, 142), (30, 144), (40, 164), (90, 168), (98, 158), (120, 160), (130, 186), (240, 190), (440, 188), (448, 174), (506, 170), (516, 146), (560, 144),
                            (566, 154), (590, 152), (600, 128), (630, 126)])):
        ground(c, pts, tone, lit, smooth=False)
    # facets of the vault: the rock hangs in broken keels between the stacks
    for q in ([(186, -4), (330, -4), (318, 34), (296, 52), (288, 84), (270, 58), (246, 50), (238, 70), (226, 40), (200, 30)],
              [(398, -4), (468, -4), (462, 30), (446, 38), (440, 66), (426, 44), (408, 34)], [(56, -4), (128, -4), (120, 28), (104, 46), (92, 30), (66, 28)]):
        c.put(poly(q), AIR[1])
    for q in ([(196, -4), (272, -4), (262, 30), (270, 58), (246, 50), (238, 70), (226, 40), (200, 30)], [(398, -4), (432, -4), (428, 26), (440, 66), (426, 44), (408, 34)],
              [(56, -4), (92, -4), (90, 22), (104, 46), (92, 30), (66, 28)]):
        c.put(poly(q), VAULT)
    # the smoke of a hundred years lies in banks above the gap; the air is palest along the horizon
    c.put(Y >= contour([(0, 206), (60, 202), (128, 208), (196, 201), (232, 189), (262, 187), (286, 178), (330, 176), (352, 182), (398, 184), (430, 196), (480, 206), (550, 201), (600, 206)])[None, :], AIR[4])
    shelves(c, [(196, 74, 86, 6), (440, 74, -74, 6)], AIR[1])
    shelves(c, [(214, 128, 104, 8), (380, 104, -60, 5)], AIR[2])
    shelves(c, [(176, 160, 110, 7), (410, 152, -84, 7), (300, 134, 50, 4)], AIR[3])
    shelves(c, [(172, 188, 92, 5), (456, 186, -80, 5), (276, 168, 56, 4)], AIR[4])

    # plane 1: hazy skyline
    for x, h, w0, w1, lean, cr in ((22, 118, 6, 4, 0.0, None), (150, 226, 7, 5, 0.0, None), (166, 150, 5, 3, 0.02, None),
                                   (262, 104, 6, 4, 0, [(-5, 104), (-1, 98), (1, 100), (5, 90)]), (372, 240, 8, 6, 0.0, None),
                                   (394, 132, 5, 4, -0.02, None), (500, 160, 6, 4, 0.0, None), (536, 92, 5, 4, 0.03, None)):
        stack(c, x, 240, h, w0, w1, P1, lean, (h * 2 // 5, h * 3 // 4), cr)
    for x, r, h, lean in ((44, 15, 44, 0), (70, 11, 34, 0.03), (124, 18, 58, 0), (188, 13, 38, -0.03), (212, 17, 52, 0), (240, 10, 30, 0),
                          (416, 15, 42, 0), (438, 10, 28, 0.04), (470, 18, 54, 0),
                          (520, 12, 36, 0), (560, 16, 50, -0.02), (584, 10, 29, 0)):
        kiln(c, x, 240, r, h, P1, lean, mouth=False, rings=(0.34,) if r > 12 else ())
    ground(c, [(0, 230), (90, 236), (180, 230), (270, 238), (360, 236), (450, 230), (540, 236)], P1[1])
    haze(c, [(0, 214), (60, 219), (130, 212), (200, 218), (290, 212), (360, 220), (430, 214), (520, 220), (590, 212)],
         [(P1[0], P1[1]), (P1[1], FOOT), (P1[2], AIR[4])])
    haze(c, [(0, 229), (70, 226), (150, 230), (240, 225), (330, 231), (420, 226), (500, 231), (580, 225)],
         [(P1[1], FOOT), (FOOT, AIR[4]), (AIR[3], AIR[4])])
    works(c)
    c.a[..., 3] = 255
    return c.a


def works(c):
    """The two nearer planes, the slag light between them, the ground and the front vault."""
    # plane 2: the viaduct that carried the melt from the great furnace to the moulds
    piers = ((318, 4), (360, 5), (394, 4), (440, 6))
    top = np.round(interp([(300, 197), (420, 184)], np.arange(W))).astype(int)[None, :]
    via = (X >= 303) & (X <= 440) & (Y >= top) & (Y <= top + 7)
    for x, w in piers:
        f = Frame(x, 300)
        via |= (np.abs(f.u) <= w + np.maximum(0, (60 - f.h) // 14)) & (f.h >= 0) & (Y > top)
    for (a, _), (b, _) in zip(piers, piers[1:]):       # flat vaults of unequal span
        s = (X - (a + b) / 2) / ((b - a) / 2 - 3)
        via |= (np.abs(s) <= 1.1) & (Y >= top) & (Y <= top + 8 + (b - a) * 0.4 * (1 - np.sqrt(np.clip(1 - s * s, 0, 1))))
    c.put(via, P2[1])
    c.put(via & side(~via, 3) & (Y > top + 9), P2[0])
    c.put(via & (Y == top + 7), P2[0])
    edges(c, via, P2[2])
    c.put(poly([(298, 191), (312, 189), (312, 200), (304, 201)]), P2[1])       # the spout
    c.put(poly([(298, 191), (312, 189)]), P2[2])

    stack(c, 598, 300, 330, 12, 9, P2, 0.0, (70, 150, 214))
    stack(c, 82, 300, 190, 8, 6, P2, -0.03, (60, 128))
    kiln(c, 48, 268, 24, 84, P2, 0.03, door=P2[0])
    kiln(c, 10, 270, 17, 56, P2, door=P2[0], crown=[(-6, 50), (-2, 46), (1, 52), (6, 44)])
    kiln(c, 256, 270, 21, 66, P2, -0.04, door=P2[0])
    furnace(c)
    y2 = [(0, 258), (60, 264), (140, 262), (220, 258), (276, 264), (330, 274), (400, 268), (470, 258), (540, 262), (600, 256)]
    ground(c, y2, P2[1], P2[2])

    roofs(c, P2, [(140, 266, 20, 12, "g"), (224, 264, 24, 9, "l"), (350, 278, 20, 9, "b"), (540, 266, 24, 13, "r"), (626, 262, 18, 12, "g")])
    ledges(c, P2, [(340, 284, 36), (400, 276, 26), (236, 274, 22), (522, 270, 30)])

    # the pour: a thin rope of slag into its pit. Its light hangs in the haze; works in front stay dark
    # and only catch it on the side they turn to it
    lit = np.isin(c.a[..., 0], [q[0] for q in P2]) & np.isin(c.a[..., 1], [q[1] for q in P2])
    air = [(q, WARM[0]) for q in (AIR[2], AIR[3], AIR[4], P1[0], P1[1], P1[2], FOOT)]
    c.swap(blob([(198, 262), (206, 246), (232, 240), (226, 229), (250, 224), (258, 210), (280, 206), (290, 194), (318, 190), (340, 196), (344, 207), (368, 212), (380, 226),
                 (408, 232), (404, 246), (424, 262), (390, 280), (230, 280)]), air)
    c.swap(blob([(240, 266), (248, 250), (266, 244), (270, 228), (284, 222), (296, 208), (312, 212), (322, 226), (340, 234), (346, 248), (368, 258), (366, 280), (240, 280)]),
           [(WARM[0], WARM[1])])
    c.swap(blob([(268, 270), (276, 254), (286, 248), (290, 234), (304, 230), (312, 244), (324, 252), (334, 270), (320, 282), (270, 282)]), [(WARM[1], WARM[2])])
    c.put(lit & side(~lit, -2) & (X > 240) & (X < 290) & (Y > 214) & (Y < 264), WARM[1])
    c.put(lit & side(~lit, 1) & (X > 306) & (X < 400) & (Y > 204) & (Y < 270), WARM[1])
    g = Y >= contour(y2)[None, :]
    c.put(g & blob([(238, 270), (270, 264), (310, 264), (350, 274), (330, 284), (300, 288), (262, 282)]), WARM_P[0])
    c.put(g & blob([(264, 271), (286, 266), (314, 268), (332, 275), (308, 282), (280, 279)]), WARM_P[2])
    c.put(path([(301, 196), (298, 208), (298, 236), (299, 274)], 3, 2), SLAG[0])
    c.put(path([(301, 193), (299, 208), (299, 236), (299, 274)], 1), SLAG[1])
    c.put(path([(299, 244), (299, 274)], 1, smooth=False), SLAG[2])
    c.put(poly([(286, 273), (296, 271), (306, 271), (316, 275), (306, 278), (290, 277)]), SLAG[0])
    c.put(poly([(293, 273), (306, 273), (303, 275), (295, 275)]), SLAG[1])
    c.put(poly([(296, 273), (302, 273)]), SLAG[2])

    # plane 3: a family of bottle kilns on a bank, the drowned flywheel
    kiln(c, 206, 296, 27, 92, P3, -0.05, crown=[(-9, 84), (-5, 92), (-2, 90), (1, 78), (4, 80), (9, 70)])
    kiln(c, 120, 300, 40, 150, P3, 0.02, neck=0.26, rings=(0.2, 0.42, 0.66))
    kiln(c, 166, 302, 23, 66, P3, 0.0)
    wheel(c)
    kiln(c, 484, 300, 25, 78, P3, 0.05)
    stack(c, 426, 306, 66, 8, 7, P3, 0.06, (40,), [(-8, 66), (-4, 58), (0, 61), (3, 50), (8, 54)])
    kiln(c, 454, 304, 16, 44, P3, -0.04, mouth=False)
    for x0, x1, y0, y1 in ((205, 240, 206, 292), (166, 192, 240, 290)):      # rims turned to the slag
        m = (c.a[..., :3] == np.array(P3[2][:3])).all(-1) & (X > x0) & (X < x1) & (Y > y0) & (Y < y1)
        c.put(m, WARM_P[2])
    f = Frame(120, 300, 0.02)
    c.put(f.arch(13, 58, 1, 1, 5), SLAG[1])
    c.put(Frame(484, 300).arch(4, 0, 3, 3, 4), SLAG[0])
    c.put(Frame(484, 300).box(3, 5, 0, 3), SLAG[1])
    ground(c, [(0, 300), (40, 294), (90, 290), (150, 292), (222, 288), (258, 302), (300, 312), (350, 312), (400, 304), (440, 292), (500, 288), (560, 294), (610, 298)],
           P3[1], P3[2])
    ground(c, [(0, 316), (22, 314), (30, 308), (52, 309), (60, 315), (104, 312), (112, 306), (120, 307), (126, 313), (190, 318), (246, 324), (252, 318), (270, 319),
               (280, 326), (340, 329), (372, 326), (380, 319), (396, 318), (402, 323), (452, 316), (462, 309), (480, 310), (486, 315), (540, 312), (590, 318), (600, 313), (618, 314)],
           GROUND, P3[0], smooth=False)
    roofs(c, P3, [(76, 298, 22, 15, "l"), (232, 298, 20, 10, "b"), (508, 294, 26, 14, "g"), (22, 302, 28, 12, "b"), (626, 306, 20, 16, "r")])
    ledges(c, P3, [(262, 309, 40), (52, 301, 30), (176, 303, 34), (404, 308, 28), (596, 302, 26)])
    # front vault
    y = contour([(0, 26), (30, 22), (36, 30), (60, 34), (66, 24), (104, 14), (142, 10), (150, 17), (176, 20), (184, 12), (232, 8), (290, 5), (350, 4), (384, 9), (392, 16), (420, 18),
                 (428, 10), (470, 7), (520, 12), (560, 24), (568, 34), (610, 38), (622, 28)], smooth=False)
    c.put(Y < y[None, :], P3[0])
    c.put(Y < np.minimum(y - 6, np.roll(y, 29) - 8)[None, :], GROUND)


def furnace(c):
    """Blast furnace of plane 2: two stoves, hearth, bosh and shaft, and the pipe down to its dust catcher."""
    for x, h, r in ((474, 92, 10), (499, 78, 11)):
        f = Frame(x, 274)
        solid(c, f, profile([(0, r), (h - 9, r), (h - 3, r * 0.75), (h, r * 0.2)]), P2, rings=(h - 12, 30))
    f = Frame(440, 274)
    solid(c, f, [(0, 24), (26, 23), (27, 18), (36, 20), (50, 24), (62, 23), (128, 13), (129, 17), (134, 17), (135, 9), (150, 8)], P2, rings=(26, 50, 88, 128))
    # charging bridge, up from the deck of the viaduct
    c.put(poly([(426, 134), (430, 140), (394, 192), (384, 192)]), P2[0])
    c.put(poly([(426, 133), (384, 191)]), P2[2])
    c.put(path([(441, 128), (442, 112), (452, 108), (474, 136), (506, 170), (524, 192)], 6, 5), P2[1])
    c.put(path([(444, 109), (454, 106), (476, 134), (508, 168), (526, 189)], 1), P2[2])
    g = Frame(526, 270)
    c.put(g.box(-9, -8, 0, 40) | g.box(8, 9, 0, 40) | g.box(-1, 0, 10, 40), P2[1])
    solid(c, g, [(26, 0), (27, 2), (44, 11), (68, 11), (76, 6), (80, 4)], P2, rings=(46,))


def wheel(c):
    """Flywheel sunk to its axle, seen a little from the side."""
    cx, cy, rx, ry = 560, 284, 50, 64

    def ring(dx, a, b):
        q = ((X - cx - dx + W // 2) % W - W // 2)
        t = np.sqrt((q / rx) ** 2 + ((Y - cy) / ry) ** 2)
        return (t <= a) & (t >= b)
    gone = poly([(596, 206), (622, 222), (618, 250), (603, 246), (605, 236), (598, 232), (594, 222)])
    back = ring(-7, 1, 0.84) & ~gone
    front = ring(0, 1, 0.84) & ~gone
    c.put(back, P3[0])
    for a in (8, 62, 118, 172):
        x, y = K.cos(np.radians(a)), K.sin(np.radians(a))
        c.put(path([(cx - 3, cy), (cx - 3 + x * rx * 0.5 - y * 4, cy - y * ry * 0.5 - x * 4), (cx - 3 + x * rx * 0.88, cy - y * ry * 0.88)], 8, 4), P3[1])
    c.put(front, P3[1])
    c.put(front & (X < cx - 20), P3[0])
    edges(c, front & (X > cx - 40), P3[2])
    c.put(ring(0, 0.24, 0), P3[1])
    edges(c, ring(0, 0.24, 0), P3[2])


# --- mid palette: nearer, so darker; only upper edges catch the cool light from above ----------
M = [hx(c) for c in ("18182b", "1f2138", "262940", "30354e", "454c68")]      # deep shade body plane edge
HOT = [hx(c) for c in ("6b3436", "a8523a")]


def plate(c, pts, tone=2, rim=True):
    """Flat iron or masonry piece from hand-placed corners."""
    m = poly(pts)
    c.put(m, M[tone])
    if rim:
        edges(c, m, M[4])
    c.put(m & ~up(m, 1), M[0])
    return m


def strut(c, a, b, w, tone=2):
    """A leaning beam: dark on the left, a thin lit right edge, rivets."""
    m = path([a, b], w, smooth=False)
    c.put(m, M[tone])
    c.put(m & side(~m, 1), M[0])
    c.put(m & side(~m, -1), M[3])
    return m


def chain(c, pts, col, back):
    """Links seen in turn from the front and from the side."""
    p = K.spline(pts, closed=False, steps=24)
    d = [0.0]
    for (x0, y0), (x1, y1) in zip(p, p[1:]):
        d.append(d[-1] + float(np.hypot(x1 - x0, y1 - y0)))
    n = int(d[-1] // 4)
    for i in range(n):
        x, y = (round(float(np.interp(i * 4 + 2, d, [q[k] for q in p]))) for k in (0, 1))
        c.stamp((".a.", "b.a", "b.a", "b.a", ".a.") if i % 2 == 0 else ("...", ".b.", ".b.", ".b.", "..."), x - 1, y - 2, {"a": col, "b": back})


def drum(c, cx, cy, r, n, deg):
    """A piece of round chimney lying down: n long, its broken end to the right."""
    def at(pts):
        return K.xform(pts, (cx, cy), deg)
    body = poly(at([(-n / 2, -r), (n / 2, -r), (n / 2, r), (-n / 2, r)])) | blob(at([(-n / 2, -r), (-n / 2 - r * 0.4, 0), (-n / 2, r), (-n / 2 + r * 0.4, 0)]))
    c.put(body, M[2])
    c.put(body & poly(at([(-n / 2 - r, r * 0.25), (n / 2, r * 0.25), (n / 2, r + 1), (-n / 2 - r, r + 1)])), M[1])
    c.put(body & poly(at([(-n / 2 - r, -r), (n / 2, -r), (n / 2, -r * 0.62), (-n / 2 - r, -r * 0.62)])), M[3])
    for q in (-0.22, 0.2):
        c.put(body & path(at([(n * q, -r), (n * q - r * 0.35, 0), (n * q, r)]), 1), M[1])
    edges(c, body, M[4])
    end = blob(at([(n / 2, -r), (n / 2 + r * 0.42, -r * 0.4), (n / 2 + r * 0.36, r * 0.5), (n / 2, r), (n / 2 - r * 0.44, r * 0.4), (n / 2 - r * 0.36, -r * 0.6)]))
    c.put(end, M[3])
    c.put(blob(at([(n / 2, -r * 0.72), (n / 2 + r * 0.26, 0), (n / 2, r * 0.72), (n / 2 - r * 0.28, 0)])), M[0])


def crane(c):
    """Gantry whose right leg has sunk: the girder hangs askew with a ladle still on its chain."""
    # far pair of legs, then the girder as an open lattice, then the near legs
    for a, b, w in (((112, 312), (88, 104), 4), ((166, 318), (182, 122), 4)):
        c.put(path([a, b], w, smooth=False), M[1])
    t0, t1, b0, b1 = (26, 84), (214, 110), (30, 102), (210, 127)
    n = 11
    for i in range(n):
        x0, x1 = i / n, (i + 1) / n
        p, q = (np.array(t0) * (1 - k) + np.array(t1) * k for k in (x0, x1))
        r, s = (np.array(b0) * (1 - k) + np.array(b1) * k for k in (x0, x1))
        if i != 8:
            c.put(path([p, s] if i % 2 else [r, q], 2, smooth=False), M[1])
        c.put(path([q, s], 2, smooth=False), M[1])
    c.put(path([b0, (120, 115), b1], 3, smooth=False), M[1])
    m = poly([t0, (100, 93), (150, 102), t1, (214, 115), (150, 107), (100, 99), (26, 89)])
    c.put(m, M[2])
    lit = m & ~down(m)
    c.put(lit & ((X < 58) | ((X > 71) & (X < 120)) | ((X > 164) & (X < 176)) | (X > 196)), M[4])
    for x in (38, 47, 80, 92, 104, 141, 158, 189, 204):
        c.put(m & (X == x) & (Y == round(84 + (x - 26) * 0.14) + 3), M[0])
    strut(c, (50, 312), (76, 92), 8)
    strut(c, (194, 320), (196, 108), 8)
    strut(c, (58, 244), (106, 256), 3, 1)
    strut(c, (62, 206), (98, 176), 3, 1)
    strut(c, (194, 244), (170, 262), 3, 1)
    for x, y in ((66, 92), (187, 108)):
        plate(c, [(x, y), (x + 18, y + 2), (x + 15, y + 19), (x + 3, y + 17)], 2, False)
        for u, v in ((4, 5), (13, 6), (6, 13), (11, 14)):
            c.put((X == x + u) & (Y == y + v), M[4])
    plate(c, [(38, 316), (40, 304), (62, 304), (64, 316)], 2)
    plate(c, [(182, 322), (184, 310), (205, 311), (207, 322)], 2)
    # winding house on the overhanging end, its roof fallen in
    m = plate(c, [(18, 84), (20, 62), (28, 58), (33, 64), (40, 63), (47, 70), (47, 88)], 2)
    c.put(m & (X < 26), M[1])
    c.put(poly([(33, 72), (39, 73), (39, 80), (33, 79)]), M[0])
    # trolley, chain, ladle
    plate(c, [(128, 94), (148, 97), (147, 106), (127, 103)], 3)
    c.put(poly([(133, 118), (143, 119), (140, 126), (135, 125)]), M[2])
    chain(c, [(138, 124), (139, 150), (138, 176)], M[4], M[2])
    ladle(c, 137, 200, 9)


def ladle(c, x, y, deg):
    def at(pts):
        return K.xform(pts, (x, y), deg)
    c.put(path(at([(-19, 4), (-17, -14), (0, -24), (17, -14), (19, 4)]), 2), M[3])
    m = poly(at([(-20, -8), (20, -8), (18, 2), (15, 26), (10, 31), (-10, 31), (-15, 26), (-18, 2)]))
    c.put(m, M[2])
    c.put(m & poly(at([(-20, -8), (-9, -8), (-8, 32), (-20, 32)])), M[1])
    c.put(m & poly(at([(9, -4), (14, -4), (11, 26), (7, 27)])), M[3])
    c.put(m & (poly(at([(-19, 4), (19, 4)])) | poly(at([(-16, 20), (16, 20)]))), M[0])
    c.put(poly(at([(-22, -11), (24, -11), (21, -6), (-21, -6)])), M[3])
    c.put(poly(at([(-22, -11), (24, -11)])), M[4])
    c.put(poly(at([(-21, 1), (-17, 1), (-17, 7), (-21, 7)])) | poly(at([(17, 1), (21, 1), (21, 7), (17, 7)])), M[3])
    # skull of slag over the lip, still hot in one crack
    m = blob(at([(12, -12), (23, -13), (27, -6), (25, 4), (26, 12), (23, 15), (21, 6), (18, -4)]))
    c.put(m, M[1])
    c.put(path(at([(17, -9), (22, -8), (23, 1)]), 1), HOT[0])
    c.put(poly(at([(21, -8), (22, -5)])), HOT[1])


def half_furnace(c):
    """The near half of a blast furnace: its left side has come down and shows the lining."""
    f = Frame(452, 316)
    prof = [(0, 35), (30, 34), (31, 27), (44, 30), (66, 37), (84, 36), (172, 21), (173, 25), (181, 25), (182, 16), (206, 15)]
    half = np.round(interp(prof, f.h)).astype(int)
    crown = np.round(interp([(-37, 44), (-33, 48), (-31, 60), (-25, 62), (-23, 76), (-17, 74), (-15, 98), (-9, 102), (-8, 124), (-3, 128),
                             (-1, 156), (4, 154), (6, 182), (9, 180), (11, 206), (16, 202), (25, 203)], f.u))
    back = np.round(interp([(-37, 84), (-31, 96), (-28, 118), (-22, 114), (-19, 142), (-14, 148), (-12, 172), (-6, 170), (-2, 190), (10, 192)], f.u))
    on = (np.abs(f.u) <= half) & (f.h >= 0)
    far_side = on & (f.h <= back) & (f.u < 12) & (f.h > 31)
    c.put(far_side, M[0])                                            # inside of the far wall
    c.put(far_side & ((f.h + 3) % 24 < 2) & (f.u > -half + 4), M[1])
    c.put(far_side & (f.u < -half + 3), M[1])
    edges(c, far_side, M[3])
    m = on & (f.h <= crown)
    c.put(m, M[2])
    c.put(m & (f.u < -half * 0.35), M[1])
    c.put(m & (f.u > half * 0.42) & (f.u < half * 0.8) & (f.h > 34), M[3])
    # thickness of the brick lining along the break
    rim = m & ~(down(m, 5) & side(m, 5))
    c.put(rim & (f.u < 13) & (f.h > 40), M[3])
    c.put(m & ~down(m) & (f.h > 40), M[4])
    s = f.u / (half + 0.5)
    for h in (62, 106, 140, 173):
        arc = np.round(h + 4 * np.sqrt(np.clip(1 - s * s, 0, 1)))
        c.put(m & (f.h <= arc) & (f.h > arc - 3), M[1])
        c.put(m & (f.h == arc) & (s > -0.1) & (s < 0.86), M[4])
        c.put(m & (f.h == arc - 2) & (f.u % 7 == 3), M[3])
    c.put(m & side(~m, -1) & (f.h % 41 > 8), M[4])
    c.put(m & (f.h < 31), M[1])
    c.put(m & (f.h < 31) & (f.u > 6), M[2])
    c.put(m & (f.h > 28) & (f.h < 31), M[3])
    c.put(m & (f.h == 31) & (f.u > -20) & ((f.u + 60) % 23 > 5), M[4])
    for u, r in ((-18, 4), (17, 5)):
        c.put(f.arch(u, 4, r, r, 8), M[0])
    c.put(f.box(16, 19, 4, 5), HOT[0])
    c.put(f.box(17, 18, 4, 4), HOT[1])
    # the ring platform: one stretch still level on its brackets, one hanging by a bolt
    for q in ([(472, 226), (486, 214), (490, 217), (477, 232)], [(454, 230), (466, 216), (470, 218), (460, 234)]):
        c.put(poly(q), M[1])
        c.put(poly(q[1:3]), M[0])
    plate(c, [(447, 209), (470, 210), (500, 217), (499, 222), (470, 216), (448, 215)], 2, False)
    c.put(poly([(456, 209), (470, 210), (476, 211)]) | poly([(488, 214), (499, 217)]), M[4])
    for x, y, h in ((462, 209, 13), (478, 210, 14), (496, 215, 9)):
        c.put(poly([(x, y), (x, y - h)]), M[3])
    c.put(path([(462, 198), (470, 199), (478, 197), (488, 206), (492, 216)], 1), M[3])
    plate(c, [(400, 324), (409, 282), (415, 278), (410, 324)], 1)
    # downcomer: a fat pipe over the top and down to the right, its last length missing
    pipe(c, [(467, 118), (467, 100), (470, 92), (478, 88), (486, 92), (494, 104), (512, 138), (530, 172), (548, 206)], 10)
    for x, y, d in ((495, 106, 62), (521, 155, 62)):
        c.put(poly(K.xform([(-3, -7), (3, -7), (3, 7), (-3, 7)], (x, y), d)), M[1])
        c.put(poly(K.xform([(-3, -7), (3, -7)], (x, y), d)), M[4])
    c.put(blob([(541, 208), (550, 201), (555, 206), (547, 212)]), M[0])
    # what is left of its dust catcher
    plate(c, [(534, 316), (536, 292), (541, 288), (545, 276), (549, 279), (551, 291), (557, 297), (558, 316)], 1)


def pipe(c, pts, w, tone=2):
    m = path(pts, w)
    c.put(m, M[tone])
    c.put(path([(x - w * 0.3, y + w * 0.14) for x, y in pts], w * 0.36) & m, M[1])
    c.put(path([(x + w * 0.24, y - w * 0.16) for x, y in pts], w * 0.2) & m, M[3])
    edges(c, m, M[4])
    c.put(m & side(~m, 1), M[0])


def bellows(c):
    """A forge bellows on its frame: folds fanned open, the leather split."""
    top = [(566, 262), (636, 226), (640, 232), (570, 268)]
    low = [(566, 276), (638, 294), (637, 301), (565, 283)]
    for i in range(6):                                  # folds between the boards, sagging
        a, b = i / 6, (i + 1) / 6
        q = [(572 + 8 * a, 266 + 12 * a), (634 + 7 * (i % 2), 231 + 63 * a), (634 + 7 * (1 - i % 2), 231 + 63 * b), (572 + 8 * b, 266 + 12 * b)]
        c.put(poly(q), M[2 if i % 2 else 1])
        c.put(poly([q[0], q[1]]), M[0] if i % 2 else M[3])
    c.put(blob([(610, 262), (622, 254), (628, 264), (620, 276), (613, 272)]), M[0])
    plate(c, low, 2, False)
    c.put(poly([(600, 284), (626, 291)]), M[3])
    plate(c, top, 2)
    c.put(poly([(566, 262), (572, 260), (574, 282), (566, 284), (548, 277), (548, 270)]), M[2])
    c.put(poly([(548, 270), (566, 262), (572, 260)]), M[4])
    strut(c, (590, 316), (596, 288), 5)
    strut(c, (640, 318), (630, 296), 5)
    c.put(path([(628, 230), (650, 196), (664, 190)], 3, smooth=False), M[2])
    c.put(path([(629, 228), (651, 194), (664, 188)], 1, smooth=False), M[3])


def mid():
    c = Canvas()
    crane(c)
    # chimney: the stump, and the shaft lying where it fell, broken into drums
    f = Frame(262, 318)
    m = solid(c, f, [(0, 21), (8, 21), (9, 17), (90, 14)], M[1:4], [(-17, 50), (-12, 66), (-8, 62), (-4, 78), (1, 80), (4, 64), (9, 58), (13, 36), (18, 30)], (28, 52), 0.4, 3)
    c.put(m & side(m, 1) & (f.h > 30) & (f.u > 2) & ~down(m, 4), M[3])
    edges(c, m, M[4])
    c.put(f.arch(-3, 0, 5, 5, 8), M[0])
    drum(c, 312, 309, 16, 50, 9)
    drum(c, 366, 317, 15, 30, -8)
    drum(c, 398, 322, 14, 15, 26)
    half_furnace(c)
    bellows(c)
    # overhead: a pipe out of the roof, broken off after its elbow, and loose chains
    pipe(c, [(596, -8), (596, 26), (592, 44), (578, 52), (566, 51)], 12)
    c.put(poly([(589, 20), (603, 20), (603, 24), (589, 24)]), M[1])
    c.put(poly([(589, 20), (603, 20)]), M[3])
    c.put(blob([(564, 45), (568, 51), (564, 57), (561, 51)]), M[0])
    pipe(c, [(616, -8), (616, 14), (617, 30)], 7, 1)
    chain(c, [(240, -4), (242, 40), (240, 86)], M[3], M[1])
    c.put(path([(240, 86), (240, 92), (245, 97), (241, 102), (236, 98)], 2), M[3])
    chain(c, [(318, -4), (324, 22), (336, 32), (348, 20), (352, -4)], M[3], M[1])
    chain(c, [(392, -4), (391, 24), (392, 44)], M[3], M[1])

    # ground: slag flows and scrap, never level
    y = contour([(0, 318), (30, 312), (60, 310), (108, 312), (150, 319), (188, 317), (226, 321), (262, 314), (300, 319), (344, 326), (392, 328), (428, 316), (470, 310),
                 (510, 313), (548, 312), (590, 314), (622, 320)])
    g = Y >= y[None, :]
    c.put(g, M[1])
    c.put(Y >= y[None, :] + 13 + (np.roll(y, 77) % 6)[None, :], M[0])
    gaps = np.isin(X // 9, (1, 4, 5, 9, 13, 14, 20, 23, 27, 31, 32, 38, 41, 44, 50, 53, 58, 59, 64, 68))
    c.put(g & ~down(g) & ~gaps, M[3])
    for q, t in (([(6, 320), (12, 309), (24, 307), (34, 313), (36, 321)], 1), ([(118, 318), (124, 306), (139, 308), (146, 320)], 2), ([(222, 324), (226, 315), (241, 312), (246, 322)], 1),
                 ([(332, 334), (336, 323), (346, 325), (351, 334)], 1), ([(408, 328), (416, 316), (426, 320), (430, 329)], 2), ([(428, 320), (436, 306), (448, 310), (452, 320)], 1),
                 ([(496, 318), (502, 306), (518, 309), (521, 319)], 1), ([(612, 324), (616, 315), (628, 313), (634, 323)], 2)):
        plate(c, q, t)
    # an ingot mould on its side and a plate stuck in the slag, one ember left under the crust
    plate(c, [(84, 316), (87, 302), (104, 304), (106, 316)], 2)
    c.put(poly([(91, 306), (100, 307), (101, 313), (90, 312)]), M[0])
    plate(c, [(152, 322), (160, 296), (166, 298), (160, 323)], 2)
    c.put(poly([(374, 334), (380, 335)]) | poly([(380, 336), (386, 335)]), HOT[0])
    c.put(poly([(379, 335), (381, 335)]), HOT[1])
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


# --- near palette: silhouettes in front of the play field --------------------------------------
N = [hx(c) for c in ("0d0b17", "1b1a2c")]


def scrap(c, pts):
    m = poly(pts)
    c.put(m, N[0])
    edges(c, m, N[1])


def links(c, pts):
    """A heavy chain close to the eye: solid oval links, every second one edge on."""
    p = K.spline(pts, closed=False, steps=24)
    d = np.concatenate([[0.0], np.cumsum([np.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(p, p[1:])])])
    for i in range(int(d[-1] // 6)):
        at = [[float(np.interp(i * 6 + q, d, [v[k] for v in p])) for k in (0, 1)] for q in (0, 7)]
        if i % 2:
            c.put(path(at, 2, smooth=False), N[0])
            continue
        (x0, y0), (x1, y1) = at
        n = np.hypot(x1 - x0, y1 - y0)
        nx, ny = (y1 - y0) / n * 2.4, -(x1 - x0) / n * 2.4
        mx, my = (x0 + x1) / 2, (y0 + y1) / 2
        c.put(blob([(x0, y0), (mx + nx, my + ny), (x1, y1), (mx - nx, my - ny)]), N[0])
        c.a[round(my), round(mx) % W] = 0


def near():
    c = Canvas()
    # top edge: the underside of a wrecked roof
    y = contour([(0, 6), (22, 8), (26, 14), (52, 17), (58, 9), (90, 4), (150, 1), (214, 1), (250, 4), (256, 11), (284, 13), (288, 7), (320, 3), (400, 1), (446, 2), (470, 6), (476, 14),
                 (508, 18), (514, 23), (532, 22), (538, 12), (566, 8), (600, 4)], smooth=False)
    c.put(Y < y[None, :], N[0])
    c.put(poly([(66, -2), (100, -2), (124, 10), (121, 15), (92, 5), (66, 7)]), N[0])        # bent girder end
    c.put(poly([(414, -2), (428, -2), (404, 13), (398, 11)]), N[0])
    # pipe elbow with its flange
    c.put(path([(272, -6), (272, 20), (278, 31), (292, 34)], 11), N[0])
    c.put(poly([(264, 14), (281, 14), (281, 18), (264, 18)]) | poly([(291, 26), (296, 26), (296, 42), (291, 42)]), N[0])
    links(c, [(30, 10), (36, 40), (50, 52), (64, 38), (70, 4)])
    links(c, [(526, 18), (527, 40), (526, 58)])
    c.put(path([(526, 56), (526, 61), (532, 65), (529, 70), (523, 69), (521, 65)], 3, 2), N[0])
    links(c, [(488, 14), (489, 28), (488, 38)])
    links(c, [(172, -2), (171, 12), (172, 26)])
    # bottom edge: three heaps of scrap, open ground between
    y = contour([(0, 356), (40, 357), (84, 355), (96, 350), (132, 346), (170, 349), (182, 354), (240, 357), (330, 357), (352, 353), (384, 354), (396, 357), (470, 357), (490, 351),
                 (520, 347), (560, 346), (590, 350), (604, 355)], smooth=False)
    g = Y >= y[None, :]
    c.put(g, N[0])
    edges(c, g, N[1])
    # slumped wheel
    d = np.sqrt(((X - 142) / 37.0) ** 2 + ((Y - 359 + (X - 142) * 0.14) / 34.0) ** 2)
    rim = (d <= 1) & (d >= 0.8) & ~poly([(168, 320), (184, 330), (174, 344), (162, 334)])
    for a, b in (((142, 358), (118, 340)), ((142, 358), (143, 328)), ((142, 358), (164, 340))):
        c.put(path([a, b], 4, smooth=False), N[0])
    c.put(d < 0.3, N[0])
    c.put(rim, N[0])
    edges(c, rim & (d > 0.92), N[1])
    scrap(c, [(80, 362), (86, 343), (93, 346), (97, 362)])
    scrap(c, [(176, 362), (180, 349), (194, 346), (202, 362)])
    # a torn boiler plate and a pipe stub in the second heap
    scrap(c, [(500, 362), (506, 346), (514, 344), (517, 334), (523, 330), (541, 339), (538, 346), (530, 347), (527, 362)])
    c.put(path([(552, 362), (556, 346), (568, 338), (578, 341)], 8), N[0])
    c.put(poly([(576, 334), (581, 335), (579, 349), (574, 348)]), N[0])
    scrap(c, [(350, 362), (356, 348), (366, 345), (372, 351), (384, 350), (388, 362)])
    links(c, [(602, 358), (612, 350), (624, 352), (632, 360)])
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


BACKGROUNDS = {"foundry_bg_far": far, "foundry_bg_mid": mid, "foundry_bg_near": near}
