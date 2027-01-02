"""What each zone of the Eaves has behind it: its own mid and near layer, put together from the pieces of
`eaves_bg.py` and a landmark or two of its own. The far roof is the same for all, seen from elsewhere
(`Backdrop`, `FAR_FROM`). The Covered Rooms keep the region's own layers.

the_landing   the head of the stairs: a balustrade as tall as a house, a looking-glass under its sheet
long_rope     the drum the rope comes off, and its pulley
rafter_walk   nothing stands here: collar beams and braces, one long washing line, birdcages, a nest
lumber_room   trunks on trunks, rolled carpets, a rocking horse
clock_case    the inside of the clock: wheels, weights on their chains, the pendulum
last_shutter  the shutter, with the morning between its slats, and a broom against the wall
"""
from __future__ import annotations

import numpy as np

import artkit as K
from backdrop_kit import H, W, X, Y, Canvas, blob, path, poly, side, up
from .eaves_bg import C, GLOW, INKY, JOIST, M, SLIT, around, armchair, beam, box, chandelier, hatstand, hem, ladder, sheet, strip, trunks, upright, wardrobe, washing

B = JOIST


def disc(x, y, r):
    return np.hypot(around(x), Y - y) <= r


def joist(c, marks=((40, 34, 7), (262, 30, 6), (470, 40, 6)), joints=(96, 352, 560)):
    j = box(320, B, B + 20, 320)
    c.put(j, M[1])
    c.put(j & (Y >= B + 15), M[0])
    c.put(j & (Y == B), C[3])
    c.put(j & (Y == B + 1), M[2])
    for x, w, y in marks:
        c.put(box(x, B + y, B + y, w // 2), M[0])
    for x in joints:
        c.put(box(x, B + 2, B + 20, 0, 0), M[0])
        c.put(box(x + 1, B + 2, B + 14, 0, 0), M[2])


def post(c, x, y0=0, y1=JOIST, a=7):
    beam(c, box(x, y0, y1, a), M)
    c.put(box(x, y0, y1, a, 2 - a), M[0])


def chain(c, x, y0, y1):
    for y in range(y0, y1, 5):
        c.put(box(x, y, y + 2, 1, 1), M[1])
        c.put(box(x, y + 3, y + 4, 0, 0), M[3])


# --- landmarks -----------------------------------------------------------------------------------
def balustrade(c, x0, x1):
    """Turned balusters under a handrail, a newel post with a ball at each end."""
    for x in range(x0 + 26, x1 - 12, 22):
        beam(c, box(x, B - 76, B, 3), M)
        for y, r in ((B - 52, 6), (B - 20, 5)):
            beam(c, blob([(x - r, y), (x - 3, y - 11), (x + 3, y - 11), (x + r, y), (x + 3, y + 11), (x - 3, y + 11)]), M)
    beam(c, box((x0 + x1) // 2, B - 86, B - 76, (x1 - x0) // 2), M)
    beam(c, box((x0 + x1) // 2, B - 9, B - 2, (x1 - x0) // 2), M)
    for x in (x0, x1):
        beam(c, box(x, B - 104, B, 9), M)
        beam(c, box(x, B - 110, B - 103, 12), M)
        beam(c, disc(x, B - 120, 11), M)
        c.put(disc(x + 3, B - 124, 4), M[3])
        c.put(box(x, B - 92, B - 30, 4), M[0])
        c.put(box(x, B - 92, B - 31, 3), M[2])


def glass(c, x):
    """A looking-glass as tall as a door, most of it covered."""
    fr = blob([(x - 34, B), (x - 35, B - 90), (x - 30, B - 140), (x, B - 160), (x + 30, B - 140), (x + 35, B - 90), (x + 34, B)])
    beam(c, fr & (Y < B - 3), M)
    inner = blob([(x - 27, B - 10), (x - 28, B - 90), (x - 23, B - 134), (x, B - 151), (x + 23, B - 134), (x + 28, B - 90), (x + 27, B - 10)])
    c.put(inner, C[2])
    c.put(inner & (np.abs(around(x) * 1.0 + (Y - B + 70) * 0.6) < 7), C[3])
    m = poly([(x - 40, B - 120), (x - 20, B - 150), (x + 4, B - 164), (x + 32, B - 146), (x + 39, B - 110), (x + 41, B - 60),
              *hem([x - 42, x - 18, x + 12, x + 41], B - 40, 9)])
    sheet(c, m, C, [([(x - 24, B - 142), (x - 30, B - 100), (x - 26, B - 46)], 3), ([(x + 20, B - 148), (x + 28, B - 104), (x + 22, B - 44)], 2), ([(x, B - 156), (x - 4, B - 100), (x + 2, B - 42)], 2)], depth=6)


def drum(c, x, y, r):
    """The winding drum between two cheeks, the rope round it and off it."""
    for s in (-1, 1):
        beam(c, strip((x + s * (r + 16), 0), (x + s * (r + 6), y + 12), 8, 8), M)
    body = box(x, y - r, y + r, r + 2)
    c.put(body, M[1])
    for i, u in enumerate(range(x - r + 2, x + r, 7)):
        t = strip((u, y - r - 2), (u + 4, y + r + 2), 5, 5)
        c.put(t, C[1])
        c.put(t & ~side(t, -1), C[3])
        c.put(t & ~side(t, 1), C[0])
    for s in (-1, 1):
        ch = disc(x + s * (r + 6), y, r + 9) & (np.abs(around(x + s * (r + 6))) < 6)
        beam(c, ch, M)
    c.put(box(x, y - 3, y + 3, r + 20), M[2])
    c.put(box(x, y + 2, y + 3, r + 20), M[0])
    # crank
    beam(c, path([(x + r + 20, y), (x + r + 24, y + 22)], 4, smooth=False), M)
    beam(c, box(x + r + 30, y + 20, y + 24, 7), M)


def rope(c, x, y0, y1, w=3):
    c.put(box(x, y0, y1, w), C[1])
    c.put(box(x, y0, y1, w, 2 - w), C[0])
    u = around(x)
    c.put((np.abs(u) <= w) & (Y >= y0) & (Y <= y1) & ((Y + u) % 7 == 0), C[3])


def coil(c, x, n=5):
    for i in range(n):
        a = 30 - (i % 2) * 3 - i
        y = B - 1 - i * 7
        m = blob([(x - a, y - 3), (x - a + 5, y - 7), (x + a - 5, y - 7), (x + a, y - 3), (x + a - 5, y), (x - a + 5, y)])
        c.put(m, C[1])
        c.put(m & ~up(m), C[0])
        c.put(m & upright(m), C[3])


def cage(c, x, y, r=15):
    c.put(box(x, 0, y - r - 8, 0, 0), M[3])
    dome = [(x - r, y + r), (x - r, y), (x - r + 4, y - r + 3), (x, y - r - 3), (x + r - 4, y - r + 3), (x + r, y), (x + r, y + r)]
    for t in (-1, -0.5, 0, 0.5, 1):
        c.put(path([(x + (px - x) * abs(t) if (px - x) * t >= 0 else x + 0 * px, py) for px, py in dome if (px - x) * t >= 0], 1), M[2])
    beam(c, box(x, y + r, y + r + 4, r + 2), M)
    c.put(box(x, y + 2, y + 3, r - 1), M[1])
    c.put(box(x, y - r - 8, y - r - 3, 2), M[3])


def nest(c, x, y):
    m = blob([(x - 34, y - 14), (x - 30, y - 2), (x - 14, y + 6), (x + 14, y + 6), (x + 31, y - 3), (x + 35, y - 14), (x + 16, y - 8), (x - 16, y - 8)])
    beam(c, m, M)
    for i in range(16):
        a = x - 32 + i * 4
        c.put(path([(a, y - 12 + (i * 5) % 14), (a + 12 - (i % 3) * 9, y - 8 + (i * 7) % 13)], 1, smooth=False), (M[3], M[0], C[2])[i % 3])
    # a spoon and a rag in it
    c.put(path([(x + 10, y - 10), (x + 18, y - 26)], 1, smooth=False) | disc(x + 19, y - 29, 3), C[4])
    sheet(c, poly([(x - 20, y - 10), (x - 6, y - 12), (x - 8, y + 16), (x - 14, y + 20), (x - 21, y + 15)]), C, [], depth=2)


def stack(c, x, rows):
    """Trunks on trunks: (shift, half width, height), from below."""
    y = B
    for i, (u, a, h) in enumerate(rows):
        m = box(x + u, y - h, y - 1, a)
        if i % 3 == 1:
            beam(c, m, (C[0], C[1], C[2], C[3]))
            inkd, lit = C[0], C[3]
        else:
            beam(c, m, M)
            inkd, lit = M[0], M[2]
        c.put(box(x + u, y - h + h // 3, y - h + h // 3, a - 1), inkd)
        for s in (-1, 1):
            c.put(box(x + u + s * (a - 7), y - h + 1, y - 2, 1), lit)
        c.put(box(x + u, y - h + h // 3 - 1, y - h + h // 3 + 3, 2), M[3])
        y -= h
    return y


def carpets(c, x):
    for i, (u, h) in enumerate(((-16, 150), (0, 172), (15, 138))):
        m = strip((x + u, B), (x + u + 9 - i * 4, B - h), 14, 14)
        sheet(c, m, C, [], depth=3)
        for t in (0.25, 0.7):
            yy = int(B - h * t)
            c.put(m & (np.abs(Y - yy) < 2), M[1])
        q = disc(x + u + 9 - i * 4, B - h, 7)
        c.put(q, C[1])
        c.put(np.abs(np.hypot(around(x + u + 9 - i * 4), Y - (B - h)) - 4) < 0.8, M[1])


def horse(c, x):
    """A rocking horse, turned to the wall."""
    c.put(np.abs(np.hypot(around(x), Y - (B - 118)) - 116) * (Y > B - 22) * 1.0 + 9 * (Y <= B - 22) < 2.6, M[1])
    for a, b in ((-26, -36), (-17, -14), (17, 15), (26, 37)):
        beam(c, path([(x + a, B - 46), (x + b, B - 9)], 5, 3), M)
    body = blob([(x - 33, B - 58), (x - 26, B - 70), (x - 4, B - 66), (x + 16, B - 72), (x + 28, B - 92), (x + 34, B - 106), (x + 42, B - 104), (x + 57, B - 88), (x + 52, B - 82),
                 (x + 40, B - 85), (x + 36, B - 62), (x + 26, B - 44), (x - 24, B - 42)])
    beam(c, body, M)
    c.put(path([(x + 33, B - 104), (x + 24, B - 92), (x + 18, B - 76)], 4, 2), C[2])
    c.put(path([(x - 32, B - 62), (x - 44, B - 50), (x - 43, B - 32)], 5, 1), C[2])
    sheet(c, poly([(x - 16, B - 70), (x + 8, B - 72), (x + 11, B - 48), (x - 3, B - 44), (x - 18, B - 49)]), C, [], depth=3)
    c.put(box(x + 43, B - 95, B - 94, 0, 1), M[0])


def wheel(c, x, y, r, teeth, spokes=5, turn=0.0):
    u, v = around(x), Y - y
    d, a = np.hypot(u, v), np.arctan2(v, u)
    rim = d <= r + 4 * (np.cos(a * teeth + turn * teeth) > 0.1)
    hole = d < r * 0.74
    arm = np.zeros_like(hole)
    for k in range(spokes):
        t = turn + k * 2 * np.pi / spokes
        arm |= (np.abs(u * np.sin(t) - v * np.cos(t)) < max(2.0, r * 0.06)) & (u * np.cos(t) + v * np.sin(t) > 0)
    m = (rim & ~hole) | (hole & arm) | (d < r * 0.2)
    c.put(m, M[1])
    c.put(m & ~up(m), M[0])
    c.put(m & upright(m), M[3])
    c.put(np.abs(d - r * 0.87) < 0.7, M[2])
    c.put(d < max(2.0, r * 0.08), C[3])


def weight(c, x, y):
    chain(c, x, 0, y)
    m = box(x, y, y + 58, 11)
    beam(c, m, (C[0], C[1], C[3], C[4]))
    c.put(box(x, y, y + 58, 11, -6), C[0])
    beam(c, box(x, y - 4, y + 2, 13), M)
    beam(c, box(x, y + 56, y + 62, 13), M)


def pendulum(c, x, y):
    beam(c, strip((x - 30, 0), (x, y), 6, 6), M)
    b = disc(x, y, 30)
    beam(c, b, (C[0], C[1], C[3], C[4]))
    c.put(np.abs(np.hypot(around(x), Y - y) - 22) < 1.2, C[0])
    c.put(disc(x + 9, y - 10, 6), C[4])


def shutter(c, x, y0=34, y1=JOIST - 46, a=74):
    """Two leaves of slats, shut; the morning stands behind them."""
    beam(c, box(x, y0 - 12, y1 + 12, a + 12), M)
    c.put(box(x, y0, y1, a), M[0])
    for y in range(y0 + 6, y1 - 4, 11):
        c.put(box(x, y, y + 7, a - 7), M[1])
        c.put(box(x, y, y, a - 7), M[3])
        lit = box(x, y + 8, y + 9, a - 9)
        c.put(lit, SLIT[0])
        c.put(lit & (np.abs(around(x - 26 + (y * 7) % 40)) < 22), SLIT[1])
    beam(c, box(x, y0, y1, 5), M)
    c.put(box(x, y0, y1, 0, 0), SLIT[1])
    for u in (-a + 3, a - 3):
        beam(c, box(x + u, y0, y1, 4), M)
    for y in (y0 + 24, y1 - 30):                    # hinges and the bar that holds them
        for s in (-1, 1):
            c.put(box(x + s * (a + 2), y, y + 9, 5), M[3])
    beam(c, box(x, (y0 + y1) // 2 - 5, (y0 + y1) // 2 + 5, a - 14), M)
    beam(c, box(x, y1 + 12, y1 + 20, a + 20), M)


def broom(c, x):
    beam(c, path([(x, B - 30), (x + 26, B - 176)], 4, smooth=False), M)
    m = poly([(x - 7, B - 34), (x + 7, B - 32), (x + 10, B - 2), (x - 20, B - 2)])
    sheet(c, m, C, [([(x - 2, B - 30), (x - 8, B - 4)], 1), ([(x + 3, B - 30), (x + 2, B - 4)], 1)], depth=3)
    c.put(m & (np.abs(Y - (B - 27)) < 2), M[0])


# --- the zones -------------------------------------------------------------------------------------
def landing_mid():
    c = Canvas()
    post(c, 44)
    beam(c, strip((44, 70), (104, 0), 9, 9), M)
    chandelier(c, 330, 64)
    glass(c, 512)
    hatstand(c, 436)
    balustrade(c, 92, 300)
    trunks(c, 592)
    joist(c, joints=(60, 316, 470))
    return c.a


def rope_mid():
    c = Canvas()
    for x in (150, 392):
        post(c, x)
    beam(c, box(270, 20, 32, 128), M)
    drum(c, 270, 78, 32)
    rope(c, 300, 92, B - 20)
    coil(c, 300)
    rope(c, 470, 0, 120, 2)
    beam(c, disc(470, 132, 15), M)
    c.put(disc(470, 132, 5), M[0])
    rope(c, 484, 132, B, 2)
    ladder(c, 62, 304, 100, 60)
    wardrobe(c, 560)
    joist(c, joints=(30, 210, 430))
    return c.a


def rafter_mid():
    c = Canvas()
    for x0, x1 in ((-40, 190), (280, 510)):         # braces from one collar beam to the next
        beam(c, strip((x0, B + 20), (x1, 36), 10, 10), M)
    beam(c, strip((510, B + 10), (410, 130), 8, 8), M)
    beam(c, box(320, 36, 50, 320), M)
    for x in (96, 352, 560):
        c.put(box(x, 38, 50, 0, 0), M[0])
    beam(c, box(320, 196, 207, 320), M)
    washing(c, 36, 250, 50)
    cage(c, 300, 112)
    cage(c, 342, 146, 12)
    cage(c, 620, 92, 13)
    nest(c, 452, 190)
    joist(c, joints=(128, 400))
    return c.a


def lumber_mid():
    c = Canvas()
    post(c, 330)
    beam(c, strip((330, 64), (276, 0), 9, 9), M)
    stack(c, 76, ((0, 42, 40), (-6, 34, 30), (5, 30, 34), (-2, 24, 24), (4, 17, 20)))
    stack(c, 160, ((0, 32, 32), (4, 26, 26), (-5, 20, 22)))
    horse(c, 250)
    carpets(c, 380)
    y = stack(c, 466, ((0, 36, 34), (7, 30, 34), (-4, 27, 28), (3, 32, 24), (-3, 20, 26), (2, 14, 18)))
    g = disc(468, y - 11, 11)
    beam(c, g, M)
    stack(c, 560, ((0, 40, 30), (-7, 27, 36)))
    wardrobe(c, 622)
    joist(c, joints=(120, 310, 510))
    return c.a


def clock_mid():
    c = Canvas()
    for x in (28, 612):
        post(c, x)
    beam(c, box(320, 8, 20, 320), M)
    wheel(c, 168, 118, 74, 26, 6, 0.2)
    wheel(c, 268, 62, 32, 12, 5, 0.1)
    wheel(c, 90, 232, 40, 15, 5, 0.5)
    wheel(c, 236, 214, 27, 10, 4, 0.3)
    wheel(c, 552, 96, 50, 18, 5, 0.0)
    wheel(c, 500, 168, 25, 9, 4, 0.4)
    weight(c, 330, 168)
    weight(c, 364, 92)
    pendulum(c, 440, 232)
    joist(c, joints=(200, 480))
    return c.a


def shutter_mid():
    c = Canvas()
    for x in (70, 414):
        post(c, x)
        beam(c, strip((x, 64), (x + (52 if x < 200 else -52), 0), 9, 9), M)
    shutter(c, 242)
    broom(c, 366)
    armchair(c, 520)
    for x, a, h in ((608, 16, 13), (614, 11, 25)):
        beam(c, box(x, B - h, B - h + 11, a), M)
    joist(c, joints=(150, 330, 600))
    return c.a


# --- in front --------------------------------------------------------------------------------------
def lip_(c, pts, beams=()):
    from backdrop_kit import contour
    m = Y < contour(pts)[None, :]
    for a, b, w in beams:
        m |= strip(a, b, w, w)
    c.put(m, INKY[0])
    c.put(m & ~up(m) & (Y > 5), INKY[2])


def dark(c, m):
    c.put(m, INKY[0])
    c.put(m & upright(m), INKY[2])


def landing_near():
    c = Canvas()
    lip_(c, [(0, 4), (120, 0), (300, 0), (420, 10), (520, 14), (600, 9)], (((560, -8), (610, 36), 16),))
    for x in range(40, 200, 26):
        dark(c, box(x, 338, 359, 3) | disc(x, 346, 6))
    dark(c, box(118, 332, 338, 104))
    dark(c, disc(232, 326, 9) | box(232, 332, 359, 8))
    return c.a


def rope_near():
    c = Canvas()
    lip_(c, [(0, 12), (110, 14), (190, 3), (320, 0), (520, 0), (600, 8)], (((70, -8), (20, 38), 16),))
    for x in (172, 178):                            # two ends of rope, one knotted
        c.put(box(x, 0, 50 if x == 172 else 36, 1), INKY[0])
    dark(c, disc(172, 54, 5))
    for i in range(3):
        dark(c, blob([(430 - 34 + i * 3, 352 - i * 7), (430 - 26, 347 - i * 7), (430 + 26, 347 - i * 7), (430 + 34 - i * 3, 352 - i * 7), (430 + 24, 358 - i * 7), (430 - 24, 358 - i * 7)]))
    return c.a


def rafter_near():
    c = Canvas()
    lip_(c, [(0, 0), (200, 0), (300, 8), (380, 13), (470, 6), (560, 0)], (((300, -8), (356, 42), 17), ((420, -8), (384, 30), 14)))
    for i, x in enumerate((30, 44, 52, 61, 70, 82)):        # twigs of a nest, a feather hanging by a thread
        c.put(path([(x - 20, 359), (x + 8 - i * 3, 346 - (i * 5) % 11)], 2, smooth=False), INKY[0])
    dark(c, box(50, 352, 359, 44))
    c.put(box(566, 0, 44, 0, 0), INKY[0])
    dark(c, blob([(566, 42), (571, 52), (567, 66), (562, 54)]))
    return c.a


def lumber_near():
    c = Canvas()
    lip_(c, [(0, 13), (60, 8), (160, 0), (420, 0), (540, 6), (600, 14)], (((590, -8), (630, 30), 15),))
    for x, y, a in ((140, 344, 40), (128, 331, 24), (420, 347, 46), (540, 349, 24)):
        dark(c, box(x, y, 359, a))
        c.put(box(x, y + 5, y + 5, a - 3), INKY[1])
    dark(c, strip((470, 366), (500, 322), 13, 13))
    return c.a


def clock_near():
    c = Canvas()
    lip_(c, [(0, 0), (160, 0), (260, 9), (330, 12), (420, 3), (560, 0)])
    for x, y, r, t in ((96, 372, 34, 11), (150, 364, 16, 7), (520, 374, 38, 13)):
        u, v = around(x), Y - y
        d, a = np.hypot(u, v), np.arctan2(v, u)
        dark(c, (d <= r + 4 * (np.cos(a * t) > 0.1)) & (d > r * 0.45))
    for y in range(0, 60, 6):
        c.put(box(296, y, y + 3, 1, 1), INKY[0])
    dark(c, box(296, 58, 76, 6))
    return c.a


def shutter_near():
    c = Canvas()
    lip_(c, [(0, 10), (80, 14), (150, 10), (230, 0), (500, 0), (580, 6)], (((30, -8), (84, 42), 17),))
    q = poly([(96, 6), (96, 34), (90, 56), (102, 66), (114, 58), (128, 64), (140, 44), (136, 20), (142, 6)])
    c.put(q, INKY[1])
    c.put(path([(112, 10), (108, 34), (114, 58)], 3, 1) & q, INKY[0])
    for x, h in ((330, 20), (344, 27), (360, 15)):          # bottles for polish, a brush
        dark(c, box(x, 360 - h, 359, 5) | box(x, 352 - h, 360 - h, 2))
    dark(c, box(396, 351, 359, 18) | box(422, 353, 356, 12))
    return c.a


ROOMS = {
    "the_landing": (landing_mid, landing_near),
    "long_rope": (rope_mid, rope_near),
    "rafter_walk": (rafter_mid, rafter_near),
    "lumber_room": (lumber_mid, lumber_near),
    "clock_case": (clock_mid, clock_near),
    "last_shutter": (shutter_mid, shutter_near),
}
BACKGROUNDS = {f"eaves_bg_{layer}_{zone}": fn for zone, fns in ROOMS.items() for layer, fn in zip(("mid", "near"), fns)}
