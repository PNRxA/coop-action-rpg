"""Crystal Caverns, three parallax layers (640x360, period 640): inside a colossal geode.

far  - the faceted wall with light falling through a cleft, giant beams of crystal in three planes, a
       still lake with the Shardcrown on its island, the stair and hoist the miners left (opaque)
mid  - a split boulder full of crystals, a broken column in its socket, a trestle (transparent)
near - dark vault, shards and rubble at the top and bottom edge (transparent)
"""
from __future__ import annotations

import numpy as np

import artkit as K
from artkit import hx
from backdrop_kit import H, W, X, Y, Canvas, contour, down, path, poly, side, up

from .crystal_palette import AIR, GROUND, LAMP, MID as M, NEAR as N, P1, P2, P3

HASH = K.R.hash01


# --- shapes ------------------------------------------------------------------------------------
def edges(c, m, lit, n=1):
    """Light on every upward edge of the mask that lies flat for two pixels (steep sides stay clean)."""
    e = m & ~down(m, n)
    c.put(e & (side(e, 1) | side(e, -1)), lit)


def cells(dx, dy, seed, stretch=1.0, slant=0.0, jitter=0.8):
    """640-periodic cells round a jittered grid: (index per pixel, centres). stretch > 1 makes them
    upright; slant leans them. Straight borders everywhere: cleavage planes."""
    nx, ny = W // dx, H // dy + 3
    pts = [((i + 0.5 * (j % 2) + jitter * (HASH(i, j, seed) - 0.5)) * dx, (j - 1 + jitter * (HASH(i, j, seed + 1) - 0.5)) * dy)
           for j in range(ny) for i in range(nx)]
    best, idx = np.full(X.shape, 1e9), np.zeros(X.shape, int)
    reach = 1.3 * (np.hypot(dx, dy / stretch) + abs(slant) * dy)        # no pixel is further from its own centre
    tall = int(reach * stretch) + 1
    wide = min(W // 2, int(reach + abs(slant) * tall) + 1)
    for k, (px, py) in enumerate(pts):
        y0, y1 = max(0, int(py) - tall), min(H, int(py) + tall + 1)
        if y0 >= y1:
            continue
        cols = np.arange(int(px) - wide, int(px) + wide) % W
        win = np.ix_(np.arange(y0, y1), cols)
        d = (X[win] - px - slant * (Y[win] - py) + W // 2) % W - W // 2
        e = np.round(np.hypot(d, (Y[win] - py) / stretch), 6)
        near = e < best[win]
        idx[win], best[win] = np.where(near, k, idx[win]), np.where(near, e, best[win])
    return idx, pts


def beam(c, a, b, w0, w1, pal, planes=(-0.35, 0.45), tip=0.9, apex=0.2, lit=1, chips=(), foot=None, joints=()):
    """A prism from a to b, half width w0 -> w1: three long planes (shade, body, light), and an end cut
    into two slanting faces. planes: where the ridges run (-1 left .. 1 right, looking from a to b).
    lit=-1 puts the light on the other side. chips: (t, side, size) bites out of the edges."""
    ax, ay, bx, by = *a, *b
    n = max(1e-6, float(np.hypot(bx - ax, by - ay)))
    ux, uy = (bx - ax) / n, (by - ay) / n
    vx, vy = -uy, ux                                    # to the right when walking from a to b

    def at(t, s):
        """t in px along the axis, s in half widths across"""
        w = w0 + (w1 - w0) * t / n
        return ax + ux * t + vx * s * w, ay + uy * t + vy * s * w
    end = n + tip * w1 * 2
    q0, q1 = planes if lit > 0 else (-planes[1], -planes[0])
    apex *= lit
    sl, sr = n - w1 * (0.6 if lit > 0 else 0.1), n - w1 * (0.1 if lit > 0 else 0.6)
    whole = poly([at(0, -1), at(sl, -1), at(end, apex), at(sr, 1), at(0, 1)])
    if foot is not None:
        whole &= foot
    for t, s, k in chips:
        t *= n
        whole &= ~poly([at(t - k, s * 1.3), at(t - k * 0.3, s * (1 - 0.9 * k / w0)), at(t + k * 0.9, s * (1 - 0.4 * k / w0)),
                        at(t + k * 1.4, s * 1.3)])
    lo, hi = (pal[0], pal[2]) if lit > 0 else (pal[2], pal[0])
    c.put(whole, pal[1])
    c.put(whole & poly([at(-2, -1.2), at(n * 1.1, -1.2), at(n, q0), at(0, q0)]), lo)
    c.put(whole & poly([at(-2, 1.2), at(n * 1.1, 1.2), at(n - w1 * 0.5, q1), at(0, q1)]), hi)
    for t in joints:                                    # old breaks, healed: a step in every plane
        c.put(whole & path([at(t * n, -1), at(t * n + w0 * 0.7, q0), at(t * n + w0 * 0.2, q1)], 1, smooth=False), pal[0])
        c.put(whole & path([at(t * n + w0 * 0.2 + 1, q1), at(t * n + w0 * 0.8, 1)], 1, smooth=False), pal[1])
    # the cut end
    c.put(whole & poly([at(sl, -1.05), at(end + 1, apex), at(n - w1 * 0.2, apex)]), pal[1] if lit > 0 else pal[2])
    c.put(whole & poly([at(sr, 1.05), at(end + 1, apex), at(n - w1 * 0.2, apex)]), pal[2] if lit > 0 else pal[1])
    if len(pal) > 3 and w0 > 3:
        ridge = path([at(n * 0.12, q1), at(n - w1 * 0.4, q1)], 1, smooth=False)
        c.put(ridge & whole, pal[3])
    return whole


def tuft(c, x, y, items, pal, clip=None):
    """A cluster from one root: (degrees from upright, length, half width), back to front."""
    for deg, n, w in items:
        a = np.radians(deg)
        b = x + n * K.sin(a), y - n * K.cos(a)
        beam(c, (x + deg * 0.12, y), b, w, w * 0.85, pal, lit=1 if deg < 25 else -1, tip=1.1, foot=clip)


# --- far ---------------------------------------------------------------------------------------
HORIZON = 238
# (x at the foot, x at the tip, height, half width): the ring's far side, its flanks, its near side
CREST = (((-20, -24, 96, 8), (4, 6, 74, 7), (24, 34, 118, 9)),
         ((-50, -84, 56, 7), (-38, -58, 92, 9), (44, 64, 84, 8), (57, 80, 27, 8), (-6, -7, 52, 6)),
         ((-54, -92, 26, 5), (-26, -38, 44, 7), (14, 18, 38, 6), (34, 54, 52, 7), (62, 88, 22, 5)))


HALO = hx("4b6b9c")
CROWN = [[hx(v) for v in row] for row in (("303f70", "365181", "42698f"), ("2b3467", "2f4373", "3a5a83"), ("252a58", "293666", "324a74"))]


def air(c):
    """The geode wall: tall cleavage faces, each one flat tone, brightest under the cleft."""
    idx, pts = cells(40, 45, 71, stretch=1.9, slant=-0.22, jitter=0.95)
    tone = []
    for k, (x, y) in enumerate(pts):
        d = (x - 338 + W // 2) % W - W // 2
        e = (x - 60 + W // 2) % W - W // 2
        v = 1.10 * np.exp(-(((d + (y - 40) * 0.10) / 92.0) ** 2) - ((y - 170) / 150.0) ** 2) \
            + 0.42 * np.exp(-((e / 90.0) ** 2) - ((y - 210) / 70.0) ** 2) + 0.30 * np.exp(-((y - 232) / 60.0) ** 2)
        v += 0.17 * (HASH(k, 5, 72) - 0.5)
        tone.append(int(np.digitize(round(float(v), 6), (0.20, 0.46, 0.74, 1.12))))
    c.put(Y >= 0, AIR[0])
    t = np.array(tone)[idx]
    for k in range(1, 5):
        c.put(t == k, AIR[k])


def crown(c):
    """The Shardcrown: a ring of tall shards leaning outwards on a small island."""
    cx, by = 338, HORIZON
    glow = poly([(cx - 96, by), (cx - 90, by - 40), (cx - 66, by - 66), (cx - 52, by - 104), (cx - 16, by - 116), (cx + 8, by - 140),
                 (cx + 46, by - 128), (cx + 66, by - 92), (cx + 92, by - 64), (cx + 104, by)])
    c.put(glow, AIR[4])
    core = poly([(cx - 44, by), (cx - 40, by - 38), (cx - 18, by - 66), (cx + 6, by - 88), (cx + 26, by - 70), (cx + 44, by - 40), (cx + 50, by)])
    c.put(core, HALO)
    for row, pal in zip(CREST, CROWN):
        for x0, x1, h, w in row:
            beam(c, (cx + x0, by), (cx + x1, by - h), w * 0.8, w, pal, planes=(-0.4, 0.3), tip=1.2, lit=1 if x1 < 10 else -1)
    isle = poly([(cx - 78, by + 3), (cx - 66, by - 3), (cx - 50, by - 5), (cx - 45, by - 10), (cx - 28, by - 9), (cx - 22, by - 5), (cx + 6, by - 4),
                 (cx + 14, by - 9), (cx + 32, by - 12), (cx + 41, by - 7), (cx + 58, by - 5), (cx + 71, by - 1), (cx + 88, by + 3)])
    c.put(isle, P3[1])
    edges(c, isle, P3[2])


LAKE = [hx(v) for v in ("20254e", "272e5c", "2f3a6c", "374a7c", "466691")]


def lake(c):
    """Still water: the picture above it upside down, pressed flat and broken into level strokes."""
    src = c.a.astype(int)
    lum = (src[..., 0] * 30 + src[..., 1] * 59 + src[..., 2] * 11) // 100
    row = 0
    y = HORIZON + 3
    while y < 336:
        n = 1 + min(4, (y - HORIZON) // 14)                 # strokes get thicker towards us
        s = max(8, HORIZON - 2 - round((y - HORIZON) * 1.75))
        shift = round((HASH(row, 1, 90) - 0.5) * (2 + (y - HORIZON) * 0.16))
        line = np.roll(lum[s], shift)
        t = np.digitize(line, (43, 54, 68, 86))
        t = np.where((t > 1) & (row % 3 == 2), t - 1, t)
        t = np.minimum(t, 3 if y < 286 else 2)
        for k in range(5):
            c.a[y:y + n, t == k] = LAKE[k]
        y += n
        row += 1
    for x, yy, n in ((286, 246, 30), (352, 250, 44), (318, 257, 26), (372, 262, 22), (300, 268, 40), (346, 276, 34), (322, 287, 20),
                     (196, 252, 22), (120, 262, 30), (448, 256, 26), (34, 270, 24), (500, 272, 18), (246, 279, 24), (404, 290, 30)):
        c.put((Y == yy) & ((X - x) % W < n), LAKE[4] if 270 < x < 400 else LAKE[2])


def rope(c, a, b, sag, col):
    c.put(path([a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + sag), b], 1), col)


def planks(c, pts, p):
    """A hanging walk: short boards along a line, a rope a hand higher, a post now and then."""
    q = K.spline(pts, closed=False, steps=10)
    c.put(path([(x, y - 7) for x, y in q], 1, smooth=False), p[1])
    for i in range(0, len(q), 3):
        x, y = q[i]
        c.put(poly([(x - 2, y), (x + 1, y), (x + 1, y + 1), (x - 2, y + 1)]), p[2])
        if i % 9 == 0:
            c.put(poly([(x, y - 8), (x, y)]), p[1])


def lamp(c, x, y, warm=True):
    if warm:
        for a, b in ((AIR[1], WARM[0]), (AIR[2], WARM[0]), (AIR[3], WARM[1]), (AIR[4], WARM[2]), (P1[0], WARM[0]), (P1[1], WARM[1]),
                     (P1[2], WARM[2]), (P2[1], WARM[0]), (P2[2], WARM[1])):
            m = poly([(x - 11, y + 2), (x - 9, y - 6), (x - 2, y - 11), (x + 7, y - 9), (x + 11, y - 1), (x + 8, y + 8), (x - 5, y + 9)])
            c.swap(m, [(a, b)])
    c.put((X >= x - 1) & (X <= x) & (Y >= y - 1) & (Y <= y + 1), LAMP[1])
    c.put((X >= x - 1) & (X <= x) & (Y == y + 2), LAMP[0])
    c.put((X >= x - 2) & (X <= x + 1) & (Y == y - 2), P3[0])


WARM = [hx(v) for v in ("393560", "474270", "55507c")]


def far():
    c = Canvas()
    air(c)
    # the back vault, cut like the wall
    y = contour([(0, 58), (30, 74), (66, 52), (84, 60), (118, 30), (160, 38), (188, 20), (236, 26), (262, 8), (300, 2), (372, 2), (396, 16),
                 (430, 10), (452, 30), (490, 24), (520, 46), (556, 40), (590, 66), (622, 50)], smooth=False)
    c.put(Y < y[None, :], AIR[0])

    # plane 1: hazy beams right across the hollow
    beam(c, (142, 262), (252, 34), 9, 7, P1, tip=1.0)
    beam(c, (232, 262), (176, 92), 6, 5, P1, tip=1.2, lit=-1)
    beam(c, (470, 262), (418, 58), 8, 7, P1, tip=1.0, lit=-1)
    beam(c, (432, 262), (512, 128), 5, 4, P1, tip=1.2)
    beam(c, (596, 262), (560, 66), 7, 6, P1, tip=1.1, lit=-1)
    beam(c, (20, 262), (70, 110), 6, 5, P1, tip=1.1)
    crown(c)
    # far shore, broken into flat steps
    shore = Y >= contour([(0, 224), (24, 226), (30, 232), (70, 233), (78, 228), (112, 227), (118, 234), (170, 236), (176, 240), (440, 240), (446, 235),
                          (474, 233), (480, 227), (520, 226), (528, 231), (566, 230), (572, 222), (606, 220), (612, 225)], smooth=False)[None, :]
    c.put(shore, P2[0])
    edges(c, shore & ((X < 176) | (X > 441)), P2[2])
    lake(c)

    # plane 2: the great crossing on the right, a lone one on the left
    for x, w in ((66, 26), (520, 40), (590, 22)):          # rocks they stand in
        r = poly([(x - w, 276), (x - w * 0.7, 266), (x - w * 0.2, 262), (x + w * 0.4, 264), (x + w * 0.8, 270), (x + w, 276)])
        c.put(r, P2[0])
        edges(c, r, P2[2])
    beam(c, (76, 268), (196, 8), 13, 10, P2, planes=(-0.3, 0.5), tip=0.8, chips=((0.55, 1, 5), (0.3, -1, 4)), joints=(0.22, 0.7))
    beam(c, (498, 270), (606, 56), 10, 8, P2, planes=(-0.4, 0.35), tip=1.0, chips=((0.62, 1, 4),))
    beam(c, (546, 272), (424, -30), 16, 13, P2, planes=(-0.45, 0.4), lit=-1, chips=((0.36, -1, 6), (0.7, 1, 5)), joints=(0.17, 0.52))
    tuft(c, 520, 272, ((-34, 34, 4), (30, 30, 4), (-8, 44, 5)), P2)
    tuft(c, 62, 272, ((-40, 30, 4), (-14, 42, 5)), P2)

    # plane 3: the nearest beam, its fallen half, and the miners' way up
    left = Y >= contour([(0, 288), (26, 284), (32, 278), (58, 277), (66, 284), (98, 288), (104, 296), (146, 300), (152, 308), (204, 313), (320, 330),
                         (440, 326), (470, 312), (494, 310), (500, 300), (544, 298), (550, 290), (588, 289), (596, 282), (628, 281)], smooth=False)[None, :]
    beam(c, (20, 300), (-62, 34), 20, 16, P3, planes=(-0.5, 0.3), lit=-1, tip=0.6, chips=((0.42, 1, 8), (0.66, -1, 6), (0.2, -1, 5)), joints=(0.33, 0.74))
    beam(c, (596, 296), (640, 176), 11, 9, P3, planes=(-0.3, 0.5), tip=0.9)
    c.put(left, P3[1])
    edges(c, left, P3[2])
    beam(c, (178, 316), (262, 290), 9, 8, P3, planes=(-0.2, 0.4), lit=-1, tip=0.8, foot=Y < 322)
    tuft(c, 118, 304, ((-26, 40, 5), (24, 30, 4), (0, 56, 6)), P3)
    tuft(c, 486, 314, ((-36, 32, 4), (26, 26, 4), (-10, 48, 6)), P3)
    tuft(c, 558, 294, ((-20, 34, 5), (16, 22, 4)), P3)
    # gantry on the near beam, hanging walk to the lone one, hoist over the water
    miners(c)
    ground(c)
    vault(c)
    c.a[..., 3] = 255
    return c.a


def miners(c):
    wood, dark = P3[2], P3[0]
    # two landings and the crooked stair between them, pinned to the leaning giant
    planks(c, [(2, 186), (34, 196), (78, 200), (112, 190)], (dark, P3[1], wood))
    planks(c, [(20, 276), (34, 258), (22, 240), (6, 226), (-8, 206), (2, 186)], (dark, P3[1], wood))
    for x0, x1, y in ((-14, 14, 187), (102, 134, 190)):
        c.put(poly([(x0, y), (x1, y), (x1, y + 2), (x0, y + 2)]), dark)
        c.put(poly([(x0, y), (x1, y)]), wood)
    for a, b in (((-10, 189), (-2, 204)), ((130, 192), (120, 206)), ((106, 192), (116, 206))):
        c.put(path([a, b], 2, smooth=False), dark)
    # the hoist: a jib from the right landing, a wheel, a bucket low over the lake
    c.put(path([(120, 190), (121, 158)], 2, smooth=False), dark)
    c.put(path([(120, 162), (156, 152)], 2, smooth=False), dark)
    c.put(path([(121, 176), (140, 158)], 1, smooth=False), dark)
    d = (X - 156) ** 2 + (Y - 154) ** 2
    c.put((d <= 17) & (d > 4), dark)
    c.put(path([(159, 155), (159, 214)], 1, smooth=False), dark)
    c.put(poly([(155, 214), (163, 214), (162, 221), (156, 221)]), dark)
    c.put(poly([(155, 214), (163, 214)]), wood)
    lamp(c, 122, 182)
    lamp(c, 160, 209, False)
    lamp(c, 8, 178)


def ground(c):
    y = contour([(0, 316), (20, 314), (26, 308), (44, 307), (52, 315), (90, 318), (96, 313), (112, 311), (118, 320), (160, 326), (170, 321), (184, 322),
                 (190, 330), (250, 336), (258, 331), (272, 330), (280, 337), (352, 338), (360, 332), (384, 331), (392, 336), (430, 331), (438, 322),
                 (456, 320), (462, 326), (500, 318), (508, 310), (528, 309), (534, 316), (570, 312), (578, 304), (600, 303), (608, 311)], smooth=False)
    c.put(Y >= y[None, :], GROUND)
    edges(c, Y >= y[None, :], P3[0])
    for x, yy, items in ((262, 338, ((-30, 14, 3), (12, 20, 3))), (446, 326, ((-24, 18, 3), (6, 26, 4), (34, 14, 3))), (606, 312, ((-18, 20, 3), (20, 15, 3)))):
        tuft(c, x, yy, items, (GROUND, GROUND, P3[0]))


def vault(c):
    y = contour([(0, 34), (18, 40), (24, 28), (52, 24), (60, 32), (68, 18), (104, 12), (112, 20), (120, 8), (170, 5), (178, 12), (190, 4), (270, 2),
                 (420, 2), (428, 9), (440, 5), (480, 8), (486, 18), (500, 13), (536, 16), (544, 28), (556, 22), (588, 26), (596, 38), (610, 30)], smooth=False)
    for x, l, w in ((84, 30, 7), (98, 16, 5), (216, 22, 5), (478, 30, 7), (494, 14, 4), (566, 44, 9), (582, 22, 5), (634, 30, 7)):
        t = 2
        c.put(poly([(x - w, t), (x + w, t), (x + w * 0.4, y[x % W] + l * 0.6), (x + 1, y[x % W] + l), (x - w * 0.5, y[x % W] + l * 0.45)]), P3[0])
    c.put(Y < y[None, :], P3[0])
    c.put(Y < np.minimum(y - 6, np.roll(y, 31) - 9)[None, :], GROUND)


# --- mid ---------------------------------------------------------------------------------------
TEALS = [hx(v) for v in ("162447", "1b3554", "254f66", "35707e")]        # crystals in the shade: shade body light ridge
BLUES = [hx(v) for v in ("1b2047", "262f60", "364684", "4c6aa0")]
PINKS = [hx(v) for v in ("281b42", "3f2852", "613a64", "7d4c70")]
WOOD = [hx(v) for v in ("1d1732", "2e2440", "44344e", "5e4a5c")]


def rock(c, m, seed, size=20, bias=0.0):
    """Cloven rock: the mask read as a solid, cut into straight-edged faces of one tone each."""
    h = m.astype(float)
    for _ in range(3):
        for n in (1, 2, 4, 6):
            h = (h + side(h, n) + side(h, -n) + up(h, n) + down(h, n)) / 5
    v = np.gradient(h, axis=0) * 9 - np.gradient(h, axis=1) * 4 + bias
    idx, pts = cells(size, size, seed, stretch=1.35, slant=-0.3, jitter=0.95)
    for k in np.unique(idx[m]):
        f = m & (idx == k)
        b = round(float(v[f].mean()) + 0.16 * (HASH(int(k), seed, 9) - 0.5), 6)
        c.put(f, M[1 + int(np.digitize(b, (-0.02, 0.17)))])
    foot = m & ~up(m, 2)
    c.put(foot & (side(foot, 1) | side(foot, -1)), M[0])
    edges(c, m, M[4])


def boulder(c):
    """A geode as big as a house, split by the frost: a dark arch lined with crystals."""
    m = poly([(18, 322), (22, 296), (14, 268), (20, 236), (34, 214), (38, 190), (58, 168), (84, 158), (96, 148), (122, 150), (136, 162), (160, 168),
              (178, 188), (184, 210), (200, 234), (198, 262), (208, 288), (204, 322)])
    rock(c, m, 31, 22, 0.03)
    gap = poly([(56, 326), (60, 284), (54, 256), (66, 226), (84, 206), (106, 192), (130, 200), (146, 220), (158, 250), (152, 282), (160, 326)])
    lip = poly([(50, 326), (53, 284), (47, 254), (60, 220), (80, 199), (106, 184), (135, 193), (153, 215), (166, 249), (160, 282), (167, 326)])
    c.put(lip & m, M[0])
    c.put(lip & m & ~gap & (X > 106) & (Y > 214), M[3])
    inner = M[0]
    c.put(gap, inner)
    through = poly([(84, 326), (82, 290), (78, 262), (88, 240), (104, 226), (122, 236), (132, 262), (126, 290), (132, 326)])
    # the lining: a dark crust of stubs, then a few big ones that lean on each other, never evenly
    wall = [(56, 316), (59, 292), (56, 268), (59, 244), (67, 226), (79, 211), (93, 200), (108, 193), (124, 197), (138, 209), (148, 224), (156, 244),
            (155, 266), (152, 290), (158, 314)]
    for i, (x, y) in enumerate(wall):
        for j in (0, 1):
            tx, ty = 106 + 26 * (HASH(i, j, 61) - 0.5), 252 + 60 * (HASH(i, j, 62) - 0.5) + (y > 280) * 30
            n = float(np.hypot(tx - x, ty - y))
            q = (7 + 9 * HASH(i, j, 63)) / n
            beam(c, (x - (tx - x) * 0.1, y - (ty - y) * 0.1 + j * 7), (x + (tx - x) * q, y + (ty - y) * q + j * 7), 4, 3.4, (M[0], M[1], M[2]), tip=1.1,
                 lit=1 if x < 106 else -1, foot=gap)
    for x, y, tx, ty, w, pal in ((50, 250, 84, 262, 6, TEALS), (52, 238, 74, 243, 5, PINKS), (60, 222, 78, 236, 5, TEALS), (64, 332, 78, 286, 7, TEALS),
                                 (54, 318, 68, 300, 5, BLUES), (110, 184, 104, 222, 7, TEALS), (122, 188, 122, 210, 5, TEALS), (96, 190, 90, 212, 4, PINKS),
                                 (164, 236, 134, 250, 6, TEALS), (164, 254, 146, 256, 4, BLUES), (162, 334, 140, 278, 8, TEALS), (150, 332, 134, 304, 5, TEALS),
                                 (164, 306, 152, 294, 4, PINKS)):
        beam(c, (x, y), (tx, ty), w, w * 0.8, pal, tip=1.2, lit=1 if x < 106 else -1, foot=gap)
    c.a[through & (c.a == np.array(inner, np.uint8)).all(-1)] = 0
    # what grew outside on the shoulder
    tuft(c, 150, 170, ((-22, 20, 4), (38, 26, 4), (8, 34, 5)), BLUES)
    tuft(c, 36, 214, ((-44, 22, 4), (-16, 30, 4)), BLUES)


def stump(c):
    """A column of the hollow broken off a man's height above its socket; the upper part leans on it."""
    beam(c, (372, 322), (356, 236), 15, 14, BLUES, planes=(-0.35, 0.4), tip=0.35, apex=-0.6, chips=((0.55, 1, 6), (0.3, -1, 5)), joints=(0.45,))
    beam(c, (452, 326), (372, 206), 12, 11, BLUES, planes=(-0.4, 0.3), tip=0.8, chips=((0.62, 1, 5),), joints=(0.3, 0.6))
    m = poly([(334, 326), (340, 306), (352, 300), (356, 290), (366, 296), (378, 292), (388, 300), (396, 310), (404, 326)])
    rock(c, m, 33, 13, 0.02)
    tuft(c, 344, 306, ((-46, 22, 4), (-18, 30, 4)), TEALS)
    tuft(c, 400, 318, ((34, 20, 4), (6, 26, 4)), TEALS)


def post(c, a, b, w=5):
    m = path([a, b], w, smooth=False)
    c.put(m, WOOD[1])
    c.put(m & ~side(m, 1), WOOD[0])
    c.put(m & ~side(m, -1) & (Y > min(a[1], b[1])), WOOD[2])
    edges(c, m, WOOD[3])


def trestle(c):
    """The miners' head frame: raked legs, a platform fallen in on one side, the wheel still up."""
    post(c, (524, 318), (536, 176))
    post(c, (596, 318), (574, 176))
    post(c, (527, 288), (590, 240), 4)
    post(c, (592, 286), (531, 238), 4)
    post(c, (531, 230), (585, 242), 4)
    post(c, (522, 171), (590, 182), 6)              # out of true, so nobody takes it for a ledge
    post(c, (560, 174), (561, 146), 4)
    post(c, (538, 174), (558, 150), 3)
    d = (X - 562) ** 2 + (Y - 138) ** 2                        # wheel, a third of the rim gone
    rim = (d <= 14.6 ** 2) & (d > 11.4 ** 2) & ~poly([(562, 138), (582, 118), (586, 136)])
    c.put((d <= 11.6 ** 2) & (path([(551, 131), (573, 145)], 2, smooth=False) | path([(562, 126), (562, 150)], 2, smooth=False)
                              | path([(552, 146), (568, 132)], 2, smooth=False)), WOOD[1])
    c.put(rim, WOOD[2])
    c.put(rim & ((X < 556) | (Y > 144)), WOOD[1])
    edges(c, rim & (Y < 134), WOOD[3])
    c.put(d <= 7, WOOD[3])
    # the rope still carries a tub, high over the shaft
    c.put(path([(548, 140), (548, 206)], 1, smooth=False), WOOD[2])
    tub = poly([(540, 208), (557, 206), (555, 222), (543, 223)])
    c.put(tub, WOOD[1])
    c.put(tub & (X > 551), WOOD[2])
    c.put(tub & ((Y == 212) | (Y == 218)), WOOD[0])
    edges(c, tub, WOOD[3])
    tuft(c, 549, 208, ((-26, 9, 2), (20, 12, 3)), TEALS)
    c.put(path([(589, 182), (594, 198), (592, 214)], 1), WOOD[2])
    for pts in ([(622, 312), (590, 232)], [(609, 313), (598, 262)]):   # boards that slid off, leaning
        post(c, *pts, 3)


def hanging(c, x, y0, items):
    """Threads from the vault with splinters caught in them: (dx, length, [(at, size)])."""
    for dx, n, beads in items:
        c.put(path([(x + dx, y0), (x + dx + 1, y0 + n * 0.5), (x + dx, y0 + n)], 1), M[2])
        for t, r in beads:
            y = y0 + n * t
            m = poly([(x + dx, y - r * 1.6), (x + dx + r * 0.7, y), (x + dx, y + r * 2), (x + dx - r * 0.7, y)])
            c.put(m, TEALS[1])
            c.put(m & (X > x + dx), TEALS[2])


def mid():
    c = Canvas()
    # broken vault pieces that reach down between the set pieces
    for k, pts in enumerate(([(236, -2), (298, -2), (290, 16), (280, 24), (272, 58), (264, 34), (250, 28), (244, 10)],
                             [(424, -2), (470, -2), (462, 14), (452, 38), (446, 18), (432, 12)],
                             [(622, -2), (672, -2), (664, 20), (654, 30), (648, 70), (640, 36), (628, 24)])):
        m = poly(pts)
        rock(c, m, 41 + k, 14, -0.04)
        c.put(m & (Y == 0), M[1])
    hanging(c, 262, 22, ((-10, 44, ((0.6, 2), (1.0, 3))), (-2, 74, ((0.45, 2), (0.8, 3), (1.0, 2))), (20, 30, ((1.0, 3),))))
    hanging(c, 450, 12, ((-14, 52, ((0.5, 2), (1.0, 3))), (12, 34, ((0.95, 2),))))
    hanging(c, 650, 24, ((-16, 40, ((0.7, 2), (1.0, 3))), (13, 62, ((0.4, 2), (0.75, 2), (1.0, 3)))))
    boulder(c)
    trestle(c)
    stump(c)
    y = contour([(0, 318), (14, 312), (46, 310), (52, 316), (84, 319), (90, 314), (140, 316), (146, 311), (186, 309), (212, 314), (220, 322), (262, 327),
                 (270, 322), (294, 321), (302, 327), (332, 324), (338, 317), (404, 316), (412, 322), (462, 325), (470, 318), (500, 316), (506, 311),
                 (546, 312), (552, 318), (574, 317), (580, 310), (618, 311), (626, 317)], smooth=False)
    g = Y >= y[None, :]
    c.put(g, M[1])
    idx, _ = cells(26, 24, 51, stretch=0.6, slant=0.5, jitter=0.9)
    c.put(g & (idx % 3 == 0), M[2])
    c.put(Y >= (np.maximum(y, np.roll(y, 40)) + 17)[None, :], M[0])
    edges(c, g, M[3])
    for x, yy, items, pal in ((216, 322, ((-40, 18, 4), (28, 24, 4), (-6, 36, 5)), TEALS), (250, 328, ((-20, 12, 3), (34, 16, 3)), BLUES),
                              (478, 322, ((-30, 22, 4), (18, 16, 3)), BLUES), (308, 327, ((-32, 14, 3), (12, 20, 4)), PINKS),
                              (632, 320, ((-24, 26, 4), (22, 34, 5), (50, 18, 3)), BLUES)):
        tuft(c, x, yy, items, pal)
    for x, yy, n, deg, pal in ((280, 325, 26, -72, BLUES), (430, 325, 30, 76, BLUES), (506, 318, 18, 70, TEALS), (74, 320, 20, -78, TEALS)):
        tuft(c, x, yy, ((deg, n, 4),), pal)                     # fallen splinters
    for x, w, h in ((292, 13, 8), (418, 17, 10), (196, 15, 9), (570, 12, 7), (518, 14, 8), (20, 18, 10)):
        q = y[x] + 3
        m = poly([(x - w / 2, q), (x - w * 0.4, q - h * 0.7), (x - w * 0.1, q - h), (x + w * 0.35, q - h * 0.8), (x + w / 2, q)])
        c.put(m, M[2])
        c.put(m & (X < x - w * 0.1), M[1])
        edges(c, m, M[4])
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


# --- near --------------------------------------------------------------------------------------
def spike(c, x, y, w, n, lean=0):
    """A stalactite in three broken steps; the side away from the light stays black."""
    p = [(x - w, y), (x - w * 0.62, y + n * 0.34), (x - w * 0.5 + lean * 0.3, y + n * 0.36), (x - w * 0.22 + lean * 0.6, y + n * 0.7), (x + lean, y + n),
         (x + w * 0.3 + lean * 0.6, y + n * 0.62), (x + w * 0.55 + lean * 0.3, y + n * 0.3), (x + w, y)]
    c.put(poly(p), N[0])
    c.put(poly([(x + w * 0.1, y + n * 0.12), (x + w * 0.62, y + n * 0.1), (x + w * 0.3 + lean * 0.5, y + n * 0.5), (x + lean, y + n * 0.94)]), N[1])


def near():
    c = Canvas()
    y = contour([(0, 20), (12, 24), (20, 14), (48, 11), (56, 17), (70, 9), (96, 5), (150, 2), (214, 1), (250, 4), (258, 11), (276, 9), (284, 18), (304, 20),
                 (312, 11), (330, 7), (350, 3), (420, 1), (486, 2), (512, 6), (520, 13), (544, 11), (552, 20), (580, 24), (590, 17), (606, 22),
                 (626, 26)], smooth=False)
    c.put(Y < y[None, :], N[0])
    for q in ((618, 14, 15, 58, 3), (590, 14, 9, 28, -2), (0, 14, 10, 40, 2), (34, 8, 7, 20, 0), (292, 12, 13, 50, -3), (314, 6, 7, 22, 1), (270, 6, 6, 17, 0),
              (556, 12, 7, 24, 1), (128, 0, 6, 15, 1), (446, -1, 9, 26, -1), (462, -1, 5, 13, 0)):
        spike(c, *q)
    y = contour([(0, 347), (16, 344), (24, 339), (44, 342), (52, 349), (92, 353), (98, 350), (118, 352), (126, 357), (246, 358), (256, 353), (282, 350),
                 (290, 345), (318, 344), (326, 350), (352, 352), (360, 356), (470, 358), (500, 357), (508, 352), (532, 349), (540, 342), (566, 343), (574, 350),
                 (604, 351), (612, 346)], smooth=False)
    ice = (N[0], N[1], N[2])
    front = (N[0], N[2], N[3])
    # dark ones behind, the lit ones before them; three groups of clearly different size
    for x, yy, items in ((28, 356, ((-52, 34, 5), (36, 42, 6), (62, 28, 4))), (304, 358, ((-48, 26, 4), (44, 32, 5))), (556, 358, ((-40, 40, 6), (50, 30, 5))),
                         (112, 362, ((-30, 16, 3),)), (410, 364, ((26, 18, 3),))):
        tuft(c, x, yy, items, ice)
    g = Y >= y[None, :]
    c.put(g, N[0])
    edges(c, g, N[1])
    for x, yy, items in ((20, 360, ((-24, 38, 6), (20, 24, 4), (-2, 50, 7))), (300, 362, ((-20, 30, 5), (14, 38, 6))), (566, 362, ((30, 26, 5), (-26, 30, 5), (4, 46, 7))),
                         (104, 364, ((8, 20, 4), (38, 14, 3))), (418, 366, ((-14, 18, 3),))):
        tuft(c, x, yy, items, front)
    for x, yy, w, h, deg in ((66, 356, 26, 13, -10), (336, 358, 24, 12, 9), (520, 358, 22, 11, -14), (608, 358, 30, 13, 7), (238, 362, 18, 8, 5)):
        m = poly(K.xform([(-w / 2, 4), (-w * 0.46, -h * 0.6), (-w * 0.16, -h), (w * 0.3, -h * 0.84), (w / 2, -h * 0.2), (w / 2, 4)], (x, yy), deg))
        c.put(m, N[0])
        edges(c, m, N[1])
    c.a[..., 3] = np.where(c.a[..., 3] > 0, 255, 0)
    return c.a


def fog():
    """Cold breath off the lake (640x120): long level sheets, flat steps of alpha, a two-pixel edge."""
    y, x = np.mgrid[0:120, 0:W]
    t = 2 * np.pi * x / W
    a = np.zeros((120, W))
    for k, (top, amp, n, ph) in enumerate(((40, 10, 1, 1.9), (60, 9, 2, 0.6), (77, 7, 3, 3.3), (94, 6, 2, 5.0), (109, 3, 5, 2.2))):
        edge = top + np.round(amp * (0.65 * np.sin(n * t + ph) + 0.35 * np.sin((2 * n + 3) * t + 1.7 * ph)), 6)
        a = np.where((y >= edge) & ((y >= edge + 3) | ((x + y) % 2 == 0)), 16 * (k + 1), a)
    out = np.zeros((120, W, 4), np.uint8)
    out[..., :3] = hx("5478a8")[:3]
    out[..., 3] = a
    return out


BACKGROUNDS = {"crystal_bg_far": far, "crystal_bg_mid": mid, "crystal_bg_near": near}
FILES = {"lights/fog_crystal.png": fog}
