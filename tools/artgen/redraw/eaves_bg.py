"""The Eaves' parallax (640x360, period 640): the inside of a roof so large that it has weather, on a dusty morning.

far  - trusses one behind another, each paler than the last, down to the haze at the far gable; daylight through
       slits in the slope on the right; sheeted furniture like ranges of hills; floorboards with small warm
       lights of the world below in the gaps (opaque)
mid  - a joist as wide as a street and what was put away on it: an armchair and a wardrobe under sheets, washing on a
       line, a bagged chandelier, a hat-stand, a ladder (transparent)
near - dark framing: a rafter with a swag of sheet above, the backs of trunks and frames below

The one bright biome: the air stands above what docs/ART_STYLE.md allows elsewhere (its section 8 says how far).
Depth is haze: what is far is pale and flat, what is near is dark. The painted beams of light are one step
of the air each: a light that bears somebody is drawn by the engine and is far stronger.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from artkit import hx
from backdrop_kit import H, W, X, Y, Canvas, blob, contour, down, path, poly, side, up


def tones(*cols):
    return [hx(c) for c in cols]


VX, VY = 320, 196                                   # where every board of the loft runs to
SKY = tones("5b4e5f", "685a68", "766772", "84757b", "8f7f82", "9f8f8c", "ae9f95")      # roof boards near .. far, then haze
HAZE = hx("bcae9f")
T1 = tones("887984", "95868b", "a69791")            # trusses: the farthest
T2 = tones("6f606f", "7b6c77", "8f7f83")
T3 = tones("56485b", "625364", "786876")            # the nearest, and the posts it stands on
SLIT = tones("c4b28e", "e2cd98", "f4e4b4")
FLOOR = tones("6f5f6b", "7c6c74", "8b7b7e", "9b8c88")
GAP = hx("4e4054")
GLOW = tones("a88470", "dcae74", "fbdc98")          # the lights below
S1 = tones("998b8b", "a89a95", "b9ac9f")            # sheets: far range
S2 = tones("857680", "988990", "b0a29a")
M = tones("3f3349", "4b3e53", "584a5d", "72626e")   # mid layer, timber: shade, body, plane, edge
C = tones("5b4d60", "68596b", "7d6d7a", "978790", "b5a6a0")     # mid layer, cloth: crease, shade, body, light, edge
INKY = tones("0f0a17", "181020", "271b30")


def around(x):
    return (X - x + W // 2) % W - W // 2


def box(x, y0, y1, a, b=None):
    """Upright block: from a px left to b px right of x."""
    u = around(x)
    return (u >= -a) & (u <= (a if b is None else b)) & (Y >= y0) & (Y <= y1)


def upright(m):
    """The rim of a mask towards the light, upper right."""
    return m & ~side(down(m), -1)


def beam(c, m, p, edge=None):
    """A timber in one flat tone: light on what looks up or right, shade on what looks down or left."""
    c.put(m, p[1])
    c.put(m & ~(up(m) & side(m, 1)), p[0])
    e = m & ~(down(m) & side(m, -1))
    near = side(e, 1) | side(e, -1) | up(e) | down(e) | up(side(e, 1)) | up(side(e, -1)) | down(side(e, 1)) | down(side(e, -1))
    c.put(e & near, p[-1] if edge is None else edge)


def strip(a, b, w0, w1):
    """A straight timber from a to b, w0 thick at a, w1 at b."""
    d = np.array([b[0] - a[0], b[1] - a[1]], float)
    d /= round(float(np.sqrt((d * d).sum())), 9)
    n = np.array([-d[1], d[0]])
    q = [(a[0] + n[0] * w0 / 2, a[1] + n[1] * w0 / 2), (b[0] + n[0] * w1 / 2, b[1] + n[1] * w1 / 2),
         (b[0] - n[0] * w1 / 2, b[1] - n[1] * w1 / 2), (a[0] - n[0] * w0 / 2, a[1] - n[1] * w0 / 2)]
    return poly(q)


# --- cloth -------------------------------------------------------------------------------------
def sheet(c, m, p, folds=(), depth=6, edge=True, light=True):
    """A thing under a sheet: body, a broad light plane towards the upper right, a shaded left flank, then long folds.
    p: crease, shade, body, light, edge. folds: (points, width)."""
    c.put(m, p[2])
    if light:
        c.put(m & ~side(down(m, depth), -depth), p[3])
        c.put(m & ~side(m, int(depth * 1.3)), p[1])
    for pts, w in folds:
        q = path(pts, w, max(1, w // 2))
        c.put(side(q, w) & ~q & m, p[3])
        c.put(q & m, p[0] if w > 2 else p[1])
    if edge:
        e = upright(m)
        c.put(e & (side(e, 1) | side(e, -1) | up(e) | down(e) | down(side(e, 1)) | up(side(e, -1))), p[4])


def hem(pts, y, sag=3):
    """The lower edge of a sheet: from corner to corner in shallow bows. Returns points right to left."""
    out = []
    for (x0, x1) in zip(pts, pts[1:]):
        for k in range(6):
            t = k / 6
            out.append((x0 + (x1 - x0) * t, y - sag * round(4 * t * (1 - t), 6)))
    return [*out, (pts[-1], y)][::-1]


# --- far ---------------------------------------------------------------------------------------
def truss(c, k, p, tie=True, posts=True):
    """An A of timbers about the vanishing point, k times the size of the nearest one."""
    x = lambda u: VX + u * k
    y = lambda v: VY + v * k
    w = 26 * k
    for s in (-1, 1):
        if posts:
            beam(c, box(int(round(x(s * 322))), int(y(-36)), int(y(168)), int(w * 0.42)), p)
        beam(c, strip((x(s * -6), y(-268)), (x(s * 344), y(-6)), w, w), p)
        beam(c, strip((x(s * 96), y(-98)), (x(s * 170), y(-150)), w * 0.55, w * 0.55), p)      # a brace
    if tie:
        beam(c, box(VX, int(y(-104)), int(y(-104) + w * 0.9), int(190 * k)), p)
        beam(c, strip((VX, y(-250)), (VX, y(-98)), w * 0.8, w * 0.8), p)


def range_(c, y, items, p):
    """Sheeted furniture in the distance: (x, half width, height, kind)."""
    for x, a, h, kind in items:
        if kind == "chair":             # a back, a dip, an arm
            top = [(x - a, y), (x - a + 1, y - h * 0.5), (x - a * 0.7, y - h * 0.96), (x - a * 0.2, y - h), (x + a * 0.05, y - h * 0.9),
                   (x + a * 0.15, y - h * 0.55), (x + a * 0.6, y - h * 0.6), (x + a * 0.92, y - h * 0.52), (x + a, y)]
        elif kind == "tall":            # a wardrobe: a flat top with corners the cloth hangs from
            top = [(x - a, y), (x - a * 0.92, y - h * 0.94), (x - a * 0.8, y - h), (x + a * 0.74, y - h), (x + a * 0.9, y - h * 0.95), (x + a, y)]
        elif kind == "table":
            top = [(x - a, y), (x - a * 0.93, y - h * 0.9), (x - a * 0.85, y - h), (x + a * 0.85, y - h), (x + a * 0.94, y - h * 0.9), (x + a, y)]
        else:                           # a heap
            top = [(x - a, y), (x - a * 0.62, y - h * 0.62), (x - a * 0.2, y - h), (x + a * 0.2, y - h * 0.92), (x + a * 0.55, y - h * 0.5), (x + a, y)]
        m = poly(K.spline([(x - a, y + 4), *top, (x + a, y + 4)], closed=False, steps=5)) if kind in ("heap", "chair") else poly(top)
        c.put(m, p[1])
        c.put(m & ~side(down(m, 3), -4), p[2])
        for f in (-0.55, 0.1, 0.5):
            q = path([(x + a * f * 0.8, y - h * 0.45), (x + a * f, y)], 1, smooth=False)
            c.put(q & m, p[0])


def far():
    c = Canvas()
    # the two slopes of the roof, seen along their length: it pales towards the far gable
    dx, dy = np.abs(X - VX), VY - Y
    # how far away the boards are at a pixel: 1 at the nearest truss, small at the gable
    k = np.maximum(dx * 0.76 + np.maximum(dy, 0), 1) / 268.0
    k = np.where(Y > VY, np.maximum(k, (Y - VY) / 190.0), k)
    for i, cut in enumerate((1.25, 0.98, 0.76, 0.56, 0.4, 0.27)):
        c.put(k <= cut, SKY[min(i + 1, 6)])
    c.put(k > 1.25, SKY[0])
    c.put(k <= 0.17, HAZE)
    # the courses of the boards run to the vanishing point
    ang = np.where(dy > 0, dx / np.maximum(dy, 1), 99)
    for a, tone in ((0.22, 0), (0.46, 1), (0.78, 0), (1.2, 1), (1.85, 0), (3.0, 1), (5.4, 0)):
        for s in (-1, 1):
            q = poly([(VX, VY), (VX + s * a * 300, VY - 300), (VX + s * a * 300 + 1.2, VY - 300)])
            for i in range(5):
                c.swap(q & (Y < VY - 24), [(SKY[i + 1], SKY[i])] if i == 0 or tone == 0 else [])
    # floor: broad boards, the same vanishing point, darker as they come near
    for i, y0 in enumerate((224, 238, 262, 302)):
        c.put(Y >= y0, FLOOR[3 - i])
    lights = Canvas()
    for j, a in enumerate((-7.2, -4.9, -3.5, -2.5, -1.7, -1.0, -0.36, 0.3, 0.9, 1.6, 2.4, 3.4, 4.8, 7.0)):
        gap = poly([(VX + a * 30, VY + 30), (VX + a * 172, VY + 172), (VX + a * 172 + 3.6 + (j % 3) * 1.2, VY + 172), (VX + a * 30 + 0.4, VY + 30)])
        c.put(gap & (Y >= 232), GAP)
        lights.a[gap & (Y >= 250)] = 1
        for n in range(3):              # where one board ends and the next begins
            y = 244 + int(100 * R.hash01(j, n, 5))
            a1 = a + 0.6
            q = (Y == y) & (X >= VX + a * (y - VY)) & (X <= VX + a1 * (y - VY)) & (np.abs(X - VX) < 318)
            c.put(q, FLOOR[max(0, 2 - (y > 262) - (y > 302))])
    # slits in the slope: bright wedges on the right, their light falling to the lower left in single steps
    slits = [((1.02, 1.10), 0.50, 0.98), ((1.62, 1.72), 0.34, 0.62), ((0.60, 0.655), 0.62, 0.90), ((2.5, 2.66), 0.62, 0.95), ((0.33, 0.37), 0.33, 0.5)]
    shafts = np.zeros((H, W), int)
    spans = []
    for (a0, a1), t0, t1 in slits:
        ends = []
        for a, t in ((a0, t0), (a1, t0), (a1, t1), (a0, t1)):
            h = 268 * t / (1 + 0.76 * a)
            ends.append((VX + a * h, VY - h))
        spans.append(ends)
        (xa, ya), (xb, yb) = ends[0], ends[2]
        fall = 330 - ya * 0.35
        lean = -0.62
        shafts += poly([(xa, ya), (xb, yb), (xb + lean * (fall + 26), yb + fall + 26), (xa + lean * fall, ya + fall)]).astype(int)
    reach = np.where(Y < 262, 2, np.where(Y < 300, 1, 0))
    shafts = np.minimum(shafts, np.maximum(reach, 0))
    order = [*SKY, HAZE, hx("c6b9a6")]
    step = c.a.copy()
    for lvl in (1, 2):
        m = shafts >= lvl
        for a, b in list(zip(order, order[1:])) + list(zip(FLOOR, [*FLOOR[1:], hx("aa9b92")])):
            hit = m & (step == np.array(a, np.uint8)).all(-1)
            c.a[hit] = b
        step = c.a.copy()
    for ends in spans:
        m = poly(ends)
        c.put(m, SLIT[1])
        c.put(m & ~side(m, 1), SLIT[0])
        c.put(m & side(m, 1) & side(m, -1), SLIT[2])
    truss(c, 0.27, T1)
    # the far gable: a round window with the morning in it
    r = np.hypot(X - VX, (Y - 170))
    c.put(r < 15, T1[0])
    c.put(r < 12.5, SLIT[1])
    c.put(r < 10, SLIT[2])
    c.put((np.abs(X - VX) < 1) & (r < 13) | (np.abs(Y - 170) < 1) & (r < 13), T1[0])
    # furniture asleep, two ranges
    range_(c, 230, [(208, 26, 24, "heap"), (246, 14, 34, "tall"), (283, 20, 17, "table"), (352, 17, 22, "chair"), (392, 13, 38, "tall"),
                    (428, 28, 20, "heap"), (478, 20, 15, "table")], S1)
    range_(c, 247, [(70, 34, 40, "heap"), (118, 22, 62, "tall"), (162, 30, 34, "chair"), (452, 24, 30, "table"), (500, 26, 50, "chair"), (544, 20, 74, "tall"),
                    (584, 30, 36, "heap")], S2)
    # the nearer trusses stand before the furniture
    truss(c, 0.47, T2)
    truss(c, 0.86, T3, posts=False)
    # the posts between two bays hide where the picture repeats
    for x, a, top in ((0, 21, 150),):
        m = box(x, top, 330, a)
        beam(c, m, T3)
        c.put(box(x, top, 330, a, -a + 7), T3[0])
        for y in (188, 262):
            beam(c, box(x, y, y + 5, a + 3), T3)
        beam(c, box(x, 318, 336, a + 9), T3)
        for g in ((-8, 200, 252), (5, 214, 258), (-3, 272, 312)):
            c.put(box(x + g[0], g[1], g[2], 0, 0), T3[0])
    # small warm lights below, only where a gap is open
    open_ = (lights.a[..., 0] == 1) & (np.abs(around(0)) > 32)
    for i in range(64):
        x, y = int(R.hash01(i, 31) * W), 256 + int(100 * R.hash01(i, 37))
        near = 2 + (y > 290) + (y > 325)
        m = (np.abs(X - x) <= 5) & (np.abs(Y - y) <= near) & open_
        c.put((np.abs(X - x) <= 9) & (np.abs(Y - y) <= near + 3) & open_ & ~m & (c.a[..., 0] < 100), GLOW[0])
        c.put(m, GLOW[1])
        c.put(m & (np.abs(Y - y) <= near - 2), GLOW[2])
    c.a[..., 3] = 255
    return c.a


# --- mid ---------------------------------------------------------------------------------------
JOIST = 304


def armchair(c, x):
    """A wing chair as big as a chapel under one sheet: back, wings, two rolled arms, the seat between them."""
    b = JOIST
    m = poly(K.spline([(x - 62, b), (x - 64, b - 52), (x - 58, b - 68), (x - 46, b - 72), (x - 45, b - 104), (x - 38, b - 126), (x - 18, b - 134), (x + 10, b - 133),
                       (x + 30, b - 124), (x + 37, b - 104), (x + 38, b - 74), (x + 52, b - 70), (x + 60, b - 56), (x + 62, b - 20), (x + 64, b)], closed=False, steps=6)
             + hem([x - 62, x - 30, x + 8, x + 36, x + 64], b, 4)[1:-1])
    sheet(c, m, C, [([(x - 44, b - 76), (x - 40, b - 54), (x - 44, b - 6)], 3), ([(x + 36, b - 78), (x + 30, b - 50), (x + 34, b - 6)], 3),
                    ([(x - 30, b - 124), (x - 34, b - 100), (x - 26, b - 66)], 2), ([(x + 22, b - 122), (x + 26, b - 98), (x + 20, b - 64)], 2),
                    ([(x + 14, b - 42), (x + 16, b - 20), (x + 13, b - 5)], 1),
                    ([(x - 54, b - 52), (x - 56, b - 30), (x - 54, b - 4)], 1), ([(x + 52, b - 56), (x + 50, b - 30), (x + 53, b - 4)], 1)], depth=8)
    seat = poly(K.spline([(x - 38, b - 58), (x - 20, b - 64), (x + 10, b - 65), (x + 28, b - 60), (x + 26, b - 50), (x, b - 47), (x - 34, b - 50)], steps=6))
    c.put(seat, C[3])
    c.put(seat & ~up(seat, 3), C[1])
    e = seat & ~down(seat)
    c.put(e, C[4])
    for d in (-54, 56):
        c.put(box(x + d, b - 2, b + 1, 3), M[0])


def wardrobe(c, x):
    b = JOIST
    m = poly([(x - 34, b - 4), (x - 33, b - 150), (x - 30, b - 158), (x - 20, b - 161), (x - 6, b - 163), (x + 8, b - 161), (x + 27, b - 158), (x + 31, b - 148), (x + 33, b - 60),
              (x + 37, b - 30), *hem([x - 34, x - 14, x + 12, x + 37], b - 12, 5)])
    c.put(box(x, b - 26, b, 28), M[0])
    c.put(box(x, b - 26, b, 28, -26) | box(x, b - 26, b, 1), M[1])
    c.put(box(x + 25, b - 3, b, 3) | box(x - 25, b - 3, b, 3), M[2])
    sheet(c, m, C, [([(x - 28, b - 152), (x - 24, b - 110), (x - 26, b - 60), (x - 22, b - 18)], 3), ([(x + 25, b - 150), (x + 20, b - 100), (x + 24, b - 20)], 2),
                    ([(x + 8, b - 90), (x + 6, b - 50), (x + 9, b - 18)], 2)], depth=7)


def washing(c, x0, x1, y):
    """A line from post to post, three sheets and a ticking bolster cover pegged to it, all swung a little to the left."""
    rope = [(x0, y), (x0 + (x1 - x0) * 0.3, y + 13), (x0 + (x1 - x0) * 0.62, y + 15), (x1, y - 2)]
    pts = K.spline(rope, closed=False, steps=20)
    at = lambda x: float(np.interp(x, [p[0] for p in pts], [p[1] for p in pts]))
    for x, w, h, sway in ((x0 + 12, 44, 62, -5), (x0 + 62, 34, 86, -7), (x0 + 101, 50, 54, -4)):
        ya, yb = at(x), at(x + w)
        body = [(x, ya), (x + w * 0.33, ya + 3), (x + w * 0.66, yb + 3), (x + w, yb), (x + w + sway * 0.3, yb + h * 0.5), (x + w + sway, yb + h),
                *hem([x + sway - 1, x + w * 0.4 + sway, x + w + sway], ya + h, 3)[1:], (x + sway * 0.4, ya + h * 0.5)]
        m = poly(body)
        folds = [([(x + w * t, ya + 4), (x + w * t + sway * 0.6, ya + h * 0.55), (x + w * t + sway * 1.1, ya + h)], q) for t, q in ((0.3, 2), (0.74, 1))]
        sheet(c, m, C, folds, depth=5)
        for px in (x + 2, x + w * 0.5, x + w - 2):
            yy = int(at(px))
            c.put(box(int(px), yy - 3, yy + 3, 0, 1), M[1])
    c.put(path(rope, 1), C[3])


def chandelier(c, x, y):
    """Tied up in muslin and hoisted out of the way."""
    c.put(box(x, 0, y, 0, 1), M[0])
    c.put(box(x, 0, y, -1, 1), M[3])
    m = blob([(x, y), (x + 5, y + 5), (x + 17, y + 18), (x + 24, y + 36), (x + 20, y + 52), (x + 9, y + 63), (x + 2, y + 70), (x - 4, y + 64), (x - 17, y + 54),
              (x - 23, y + 38), (x - 17, y + 19), (x - 5, y + 6)])
    sheet(c, m, C, [([(x - 3, y + 6), (x - 13, y + 26), (x - 8, y + 58)], 2), ([(x + 3, y + 6), (x + 13, y + 30), (x + 6, y + 60)], 2), ([(x, y + 8), (x + 1, y + 34), (x - 1, y + 62)], 1)], depth=5)
    c.put(box(x, y + 3, y + 5, 5), M[1])
    c.put(box(x, y + 3, y + 3, 5), M[3])
    c.put(box(x, y + 66, y + 76, 1), C[2])


def hatstand(c, x):
    b = JOIST
    post = box(x, b - 118, b - 8, 2)
    beam(c, post, M[1:])
    beam(c, poly([(x - 3, b - 118), (x, b - 126), (x + 4, b - 118)]), M[1:])
    for s in (-1, 1):
        beam(c, path([(x, b - 96), (x + s * 10, b - 98), (x + s * 17, b - 108), (x + s * 15, b - 113)], 3, 2), M[1:])
        beam(c, path([(x, b - 22), (x + s * 9, b - 14), (x + s * 17, b - 2)], 4, 3), M[1:])
    hat = poly([(x + 8, b - 108), (x + 27, b - 108), (x + 26, b - 111), (x + 23, b - 112), (x + 22, b - 121), (x + 13, b - 121), (x + 12, b - 112), (x + 9, b - 111)])
    beam(c, hat, M)
    coat = poly(K.spline([(x - 17, b - 108), (x - 9, b - 100), (x - 6, b - 76), (x - 8, b - 46), (x - 14, b - 43), (x - 27, b - 46), (x - 26, b - 76), (x - 23, b - 98)], steps=6))
    sheet(c, coat, (M[0], M[0], M[1], M[2], M[3]), [([(x - 17, b - 96), (x - 18, b - 70), (x - 16, b - 45)], 2)], depth=3)


def ladder(c, x0, y0, x1, y1):
    d = 15
    n = 13
    for i in range(1, n):
        t = i / n
        a, y = x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
        c.put(path([(a, y), (a + d, y)], 2, smooth=False), M[1])
    for o in (0, d):
        beam(c, path([(x0 + o, y0), (x1 + o, y1)], 3, smooth=False), M[1:])


def trunks(c, x):
    b = JOIST
    for u, a, y0, h in ((0, 25, 0, 26), (5, 19, 26, 18)):
        m = box(x + u, b - y0 - h, b - y0 - 1, a)
        beam(c, m, M)
        c.put(box(x + u, b - y0 - h + 7, b - y0 - h + 7, a - 1), M[0])
        for s in (-1, 1):
            c.put(box(x + u + s * (a - 7), b - y0 - h + 1, b - y0 - 2, 1), M[2])
        c.put(box(x + u, b - y0 - h + 6, b - y0 - h + 10, 2), M[3])
    # a folded blanket and a globe that has lost its stand
    beam(c, box(x - 1, b - 50, b - 45, 12), (C[1], C[2], C[3]))
    g = np.hypot(around(x + 5), Y - (b - 61)) < 11
    c.put(g, M[1])
    c.put(g & (np.hypot(around(x + 9), Y - (b - 65)) < 8), M[2])
    c.put(np.abs(np.hypot(around(x + 5), Y - (b - 61)) - 12.5) < 0.8, M[3])


def mid():
    c = Canvas()
    # posts behind: they carry the washing line
    for x in (236, 418):
        beam(c, box(x, 0, JOIST, 7), M)
        c.put(box(x, 0, JOIST, 7, -5), M[0])
        for y in (60, 176):
            c.put(box(x + 2, y, y + 34, 0, 0), M[0])
    beam(c, strip((236, 60), (286, 0), 9, 9), M)
    beam(c, strip((418, 52), (374, 0), 9, 9), M)
    washing(c, 244, 411, 96)
    chandelier(c, 548, 38)
    ladder(c, 452, 304, 490, 60)
    armchair(c, 118)
    hatstand(c, 208)
    trunks(c, 330)
    wardrobe(c, 508)
    hat = [(604, 17, 13), (612, 11, 25), (606, 6, 34)]
    for x, a, h in hat:                 # hat boxes, one on another
        beam(c, box(x, JOIST - h, JOIST - h + 11, a), M)
        c.put(box(x, JOIST - h + 3, JOIST - h + 3, a), M[0])
    # the joist they stand on: grain, a joint, dust along the top
    j = box(320, JOIST, JOIST + 20, 320)
    c.put(j, M[1])
    c.put(j & (Y >= JOIST + 15), M[0])
    c.put(j & (Y == JOIST), C[3])
    c.put(j & (Y == JOIST + 1), M[2])
    for x, w, y in ((40, 34, 7), (150, 52, 11), (262, 30, 6), (372, 46, 10), (470, 40, 6), (566, 40, 11)):
        c.put(box(x, JOIST + y, JOIST + y, w // 2), M[0])
    for x in (96, 352, 560):
        c.put(box(x, JOIST + 2, JOIST + 20, 0, 0), M[0])
        c.put(box(x + 1, JOIST + 2, JOIST + 14, 0, 0), M[2])
    drift = contour([(0, 0), (56, 1), (90, 3), (176, 3), (196, 0), (258, 2), (300, 0), (368, 3), (440, 1), (474, 0), (540, 3), (584, 0)])
    c.put((Y < JOIST) & (Y >= JOIST - drift[None, :]) & (c.a[..., 3] == 0), C[3])
    return c.a


# --- near --------------------------------------------------------------------------------------
def near():
    c = Canvas()
    lip = contour([(0, 14), (90, 15), (150, 11), (206, 3), (260, 0), (330, 0), (390, 2), (430, 9), (500, 13), (580, 12)])
    m = (Y < lip[None, :])
    m |= strip((456, -8), (516, 40), 17, 17) | strip((92, -8), (54, 34), 15, 15)
    c.put(m, INKY[0])
    c.put(m & ~up(m) & (Y > 5), INKY[2])
    # a sheet left hanging over the beam, and a cord with a wooden acorn
    q = poly([(560, 6), (560, 30), (556, 58), (566, 66), (578, 60), (590, 69), (604, 58), (616, 62), (622, 48), (618, 24), (622, 6)])
    c.put(q, INKY[1])
    for pts in ([(574, 14), (572, 38), (577, 60)], [(596, 12), (600, 34), (598, 60)], [(612, 12), (610, 34), (614, 58)]):
        c.put(path(pts, 3, 1) & q, INKY[0])
        c.put(side(path(pts, 1), 2) & q, INKY[2])
    c.put(box(150, 0, 66, 0, 1), INKY[0])
    c.put(blob([(150, 64), (156, 69), (155, 76), (151, 83), (146, 76), (145, 69)]), INKY[0])
    # at the bottom: a trunk's lid, a picture frame, the ball of a bedpost, a roll of carpet
    for x, y, a in ((60, 345, 38), (352, 348, 30)):
        t = box(x, y, 359, a) | box(x, y - 2, y, a - 3)
        c.put(t, INKY[0])
        c.put(box(x, y - 2, y - 2, a - 4), INKY[2])
        c.put(box(x + a - 12, y - 2, 359, 1), INKY[1])
    f = strip((452, 366), (474, 330), 5, 5) | strip((474, 330), (512, 352), 5, 5)
    c.put(f, INKY[0])
    c.put(upright(f), INKY[2])
    b = (np.hypot(around(232), Y - 340) < 8) | box(232, 346, 359, 4) | box(232, 350, 352, 7)
    c.put(b, INKY[0])
    c.put(b & upright(b), INKY[2])
    return c.a


BACKGROUNDS = {"eaves_bg_far": far, "eaves_bg_mid": mid, "eaves_bg_near": near}
