"""The title screen: the key picture behind the front end and the drawn wordmark.

The picture is one great shaft seen from a broken gangway half way down its wall. The masonry is
laid out in space (angle round the axis, distance from it, depth) and projected bay by bay, so the
storeys narrow into the dark by themselves; every face then gets one flat step of a cool ramp.
Lantern light swaps those steps for the warm ramp of the same brightness.
"""
from __future__ import annotations

import artkit as K
import numpy as np
from artkit import EMBER, GOLD, INK, Spr
from raster import dilate

W, H = 640, 360
Y, X = np.mgrid[0:H, 0:W]

# one brightness step = one index; COOL is the air of the shaft, WARM the same step in lamplight
COOL = K.ramp("0d0916", "130e20", "1a152c", "221d39", "2b2849", "35365b", "42486e", "535f82", "6a7a96", "8a9caa")
WARM = K.ramp("120a16", "1d101f", "2c1826", "40232f", "5a3337", "7b483c", "a06442", "c6884a", "e6b45c", "f9d98a")

# --- the shaft in space ----------------------------------------------------------------------
CX, CY, F = 424, 172, 176        # screen point of the view axis, focal length
BACK, R = 8.4, 10.0              # camera to axis, axis to wall
STOREY, BAY = 4.4, 18            # storey height, degrees per bay
PITCH_C, PITCH_S = 0.74314483, 0.66913061       # the camera looks 42 degrees down
RAD = 0.017453292519943295
NEAR = 1.6


def proj(deg, r, z):
    """Screen point and distance of a point in the shaft (deg 0 = the far side, + = right)."""
    x, ahead = r * K.sin(deg * RAD), BACK + r * K.cos(deg * RAD)
    d = ahead * PITCH_C + z * PITCH_S
    e = max(d, 0.2)
    return CX + F * x / e, CY + F * (z * PITCH_C - ahead * PITCH_S) / e, d


class Picture:
    """Brightness steps (`v`) and where lamplight falls (`warm`)."""

    def __init__(self):
        self.v = np.zeros((H, W), int)
        self.warm = np.zeros((H, W), bool)

    def poly(self, pts, level, clip=None, warm=False):
        """Fills a polygon, inside the mask `clip` if given; returns the mask."""
        full = np.zeros((H, W), bool)
        xs, ys = [q[0] for q in pts], [q[1] for q in pts]
        x0, x1 = max(0, int(min(xs)) - 1), min(W, int(max(xs)) + 2)
        y0, y1 = max(0, int(min(ys)) - 1), min(H, int(max(ys)) + 2)
        if x1 > x0 and y1 > y0:
            full[y0:y1, x0:x1] = K.R.polygon(x1 - x0, y1 - y0, [(round(q[0] - x0 + 0.01, 3), round(q[1] - y0 + 0.01, 3)) for q in pts])
            if clip is not None:
                full &= clip
            self.put(full, level, warm)
        return full

    def put(self, m, level, warm=False):
        self.v[m] = max(0, level)
        self.warm[m] = warm

    def rect(self, x0, y0, x1, y1, level, warm=False):
        self.put(K.R.rect(W, H, x0, y0, x1, y1), level, warm)

    def trace(self, pts, level):
        """1 px line along screen points."""
        for a, b in zip(pts, pts[1:]):
            if max(abs(a[0]), abs(a[1]), abs(b[0]), abs(b[1])) < 1500:
                self.put(K.R.line(W, H, a, b), level)

    def shade(self, field):
        """Takes field steps of brightness away; between whole steps an ordered dither."""
        n = np.floor(field)
        self.v = np.clip(self.v - n - K.dither(field - n), 0, 9).astype(int)

    def rgba(self):
        cool, warm = np.array(COOL, np.uint8), np.array(WARM, np.uint8)
        v = np.clip(self.v, 0, 9)
        return np.where(self.warm[..., None], warm[v], cool[v])


def facet(deg, k):
    """Brightness of the wall at a bay: daylight falls on the far side and fades with the depth."""
    side = K.cos((deg - 14) * RAD)
    fall = (0.0, 0.0, 0.7, 1.7, 2.6, 3.4, 4.0, 4.6)[max(0, min(k, 7))]
    return int(round(4.3 + 2.1 * side - fall))


GONE = {(0, -2), (0, 2), (1, 3), (1, -1), (1, -4), (2, 1), (2, -3), (3, 2), (4, -1)}      # vault fallen in: (storey, bay)
STUMP = {(0, 2), (1, -1), (2, -3), (3, 2)}                                              # its right pier is a stump
LAMPS = {(2, -2), (3, 3), (4, -3), (4, 1), (5, -1), (5, 2), (6, 0), (6, -2)}     # lit from inside
DEEPEST = 11


def ring(r, z, a0, a1, n=3):
    return [proj(a, r, z)[:2] for a in np.arange(a0, a1 + 0.01, n).round(3).tolist()]


def visible(i, z):
    return min(proj((i - 0.5) * BAY, R, z)[2], proj((i + 0.5) * BAY, R, z)[2]) > NEAR


def bay(p, k, i):
    """One arch of storey k: pier, vault, the gallery behind it."""
    a0, a1 = (i - 0.5) * BAY, (i + 0.5) * BAY
    z0, z1 = (k - 0.35) * STOREY, (k + 0.65) * STOREY
    if not visible(i, z0):
        return
    lv = facet(i * BAY, k)
    px = F / proj(i * BAY, R, z1)[2]              # screen pixels per unit here
    p.poly(ring(R, z0, a0, a1) + ring(R, z1, a0, a1)[::-1], lv)
    w = BAY * 0.34
    mid, spring, sill = i * BAY, z0 + 2.3, z1 - 0.2
    if (k, i) in GONE:
        jag = [(-w, 1.6), (-w * 0.75, 1.1), (-w * 0.6, 0.3), (-w * 0.2, -0.1), (w * 0.5, -0.1), (w * 0.6, 0.5), (w, 0.9)]
        if (k, i) in STUMP:
            jag = jag[:-2] + [(w * 1.4, -0.1), (w * 1.46, 1.3), (w * 1.2, 1.5), (w * 1.1, 2.5), (w, 2.6)]
        arch = [proj(mid + a, R, z0 + h) for a, h in jag]
    else:
        arch = [proj(mid - w * K.cos(t * 0.3927), R, spring - 1.6 * K.sin(t * 0.3927)) for t in range(9)]
    hole = p.poly([q[:2] for q in [proj(mid - w, R, sill)] + arch + [proj(mid + w, R, sill)]], lv - 3)
    if px > 3.4:
        deep, lamp = R + 1.6, (k, i) in LAMPS
        p.poly([proj(a, r, sill)[:2] for a, r in ((mid - w, R), (mid + w, R), (mid + w, deep), (mid - w, deep))], lv - 1, hole)
        s = -1 if mid > 14 else 1                 # the pier's cheek that looks at the light
        p.poly([proj(mid + s * w, r, z)[:2] for r, z in ((R, sill), (R, spring - 0.2), (R + 1.0, spring - 0.6), (R + 1.0, sill))],
               lv + (px > 5), hole)
        if lamp and hole.sum() > 12:
            p.warm |= hole
            p.v[hole] += 2
            p.poly([proj(mid + a, deep, z)[:2] for a, z in ((-w * 0.5, sill - 0.4), (w * 0.5, sill - 0.4), (w * 0.5, sill - 2.0), (-w * 0.5, sill - 2.0))],
                   8 if px < 7 else 6, hole, True)
        if (k, i) in GONE and px > 5:             # what fell lies on the sill
            a = [(-w, 0.0), (-w * 0.7, 0.8), (-w * 0.1, 0.9), (w * 0.2, 0.4), (w * 0.8, 0.3), (w, 0)]
            p.poly([proj(mid + q, R - 0.1, sill - h)[:2] for q, h in a], lv)
            p.trace([proj(mid + q, R - 0.1, sill - h)[:2] for q, h in a[1:5]], lv + 1)


def cornice(p, k, i):
    """The ledge on top of storey k over bay i; a fallen bay leaves a gap."""
    a0, a1 = (i - 0.5) * BAY, (i + 0.5) * BAY
    z = (k - 0.35) * STOREY
    if not visible(i, z) or (k, i) in GONE:
        return
    lv = facet(i * BAY, k)
    px = F / proj(i * BAY, R, z)[2]
    out = R - 0.9
    if px > 5:
        p.poly(ring(R - 0.3, z + 0.5, a0, a1) + ring(R, z + 1.0, a0, a1)[::-1], lv - 1)       # its shadow
    p.poly(ring(out, z, a0, a1) + ring(out, z + 0.5, a0, a1)[::-1], lv - 1)
    p.poly(ring(R, z, a0, a1) + ring(out, z, a0, a1)[::-1], lv + 1)
    p.trace(ring(out, z, a0, a1), lv + 2 if k < 5 else lv + 1)


FLIGHTS = [(1, 34, 66, 1.0), (2, 66, 30, 1.0), (3, 30, -6, 1.0), (4, -6, -52, 1.0), (5, -52, -100, 1.0), (1, -48, -84, 0.6)]


def flight(p, k, a0, a1, part):
    """Stairs that hang on the wall outside the cornice, from storey k down to the next; part < 1
    = the lower steps have fallen."""
    n = 14
    z0 = (k - 0.35) * STOREY
    for j in range(int(n * part) - 1, -1, -1):
        a, b = a0 + (a1 - a0) * j / n, a0 + (a1 - a0) * (j + 1) / n
        z = z0 + STOREY * j / n
        lv = facet((a + b) / 2, k)
        r0, r1 = R - 0.9, R - 2.3
        p.poly([proj(q, r1, h)[:2] for q, h in ((a, z), (b, z), (b, z + 0.9), (a, z + 0.6))], lv - 2)
        p.poly([proj(q, r, z)[:2] for q, r in ((a, r0), (b, r0), (b, r1), (a, r1))], lv + 1 + j % 2)


def shaft(p):
    for k in range(DEEPEST, -2, -1):
        for i in range(-9, 10):
            bay(p, k, i)
        for i in range(-9, 10):
            cornice(p, k, i)
        for f in FLIGHTS:
            if f[0] == k:
                flight(p, *f)


# --- lights ----------------------------------------------------------------------------------
def lamplight(p, cx, cy, rx, ry, least=3):
    """Warms the lit planes (brightness `least` and up) inside an ellipse and lifts the core one
    step; the rim thins out in a dither. Openings stay cold, so the pool lies on the stone."""
    q = np.hypot((X - cx) / rx, (Y - cy) / ry)
    m = K.dither(np.clip((1 - q) / 0.3, 0, 1)) & (p.v >= least)
    p.warm |= m
    p.v[m & (q < 0.6)] += 1


def daylight(p):
    """One slanting beam from the world above, cut hard by the broken rim."""
    for pts in ([(452, 0), (548, 0), (516, 150), (446, 176)], [(566, 0), (590, 0), (552, 128), (532, 140)]):
        m = K.R.polygon(W, H, pts) & (p.v >= 2)
        p.v[m] += 1


LAMP_BIG = [                       # the near lantern of the chain, 15 x 25
    "......KKK......",
    ".....KhhgK.....",
    ".....KgKgK.....",
    "......KgK......",
    ".....KhggK.....",
    "...KKhhgggKK...",
    "..KhhhhgggffK..",
    ".KhhhgggggfffK.",
    "KKKKKKKKKKKKKKK",
    ".KgjjklllkjjfK.",
    ".KgjklmmmlkjfK.",
    ".KgjklmmmlkjfK.",
    ".KgjlmmmmmljfK.",
    ".KgjlmmmmmljfK.",
    ".KgjlmmmmmljfK.",
    ".KgjklmmmlkjfK.",
    ".KgjklmmmlkjfK.",
    ".KgjjklllkjjfK.",
    "KKKKKKKKKKKKKKK",
    "KhhhhgggggggffK",
    ".KKhhggggfffKK.",
    "...KKKgfKKK....",
    ".....KgfK......",
    "......KK.......",
]
LAMP_MID = [
    "...K...",
    "..KgK..",
    ".KhggK.",
    "KhhgffK",
    "KKKKKKK",
    "KgklkfK",
    "KglmlfK",
    "KglmlfK",
    "KglmlfK",
    "KgklkfK",
    "KKKKKKK",
    ".KhgfK.",
    "..KKK..",
]
LAMP_SMALL = [".g.", "ghf", "KlK", "gmf", "KlK", ".g."]
LAMP_KEY = {"K": INK, "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "j": EMBER[2], "k": EMBER[3], "l": EMBER[4], "m": GOLD[5]}


def chain(s):
    """The chain of lanterns down the middle of the shaft; links and lanterns shrink with the depth."""
    link = {"a": COOL[7], "b": COOL[5], "K": INK}
    for y in range(-3, 118, 6):
        s.stamp([".KaK.", "KaKbK", "KaKbK", "KaKbK", ".KbK.", ".KbK."], CX - 2, y, link)
    for y in range(141, 194, 4):
        s.stamp(["Kab", "KKb", "Kab", "KbK"], CX - 1, y, link)
    s.put(s.rect(CX, 205, CX, 238), COOL[5])
    s.put(s.rect(CX, 244, CX, 262), COOL[4])
    s.stamp(LAMP_BIG, CX - 7, 118, LAMP_KEY)
    s.stamp(LAMP_MID, CX - 3, 193, LAMP_KEY)
    s.stamp(LAMP_SMALL, CX - 1, 238, LAMP_KEY)


FAR_LIGHTS = [(-24, 1, 0), (-21, -5, 0), (-17, 4, 1), (-13, -7, 0), (-10, -1, 0), (-8, 9, 1), (-4, -10, 0), (4, -7, 1), (6, 11, 0), (9, 4, 0),
              (12, -10, 0), (14, 8, 1), (17, -3, 1), (22, 4, 0), (25, -4, 0), (-15, 11, 0), (-2, 14, 0), (19, 11, 0)]


def depths(p):
    """The bottom: a square full of lanterns round one shrine, too far down to make out more. It
    warms the lowest storeys from below."""
    cx, cy = CX, 296
    q = np.hypot((X - cx) / 66, (Y - cy) / 46)
    p.warm |= K.dither(np.clip((1 - q) / 0.45, 0, 1)) & (p.v >= 1)
    p.put(p.poly(K.spline([(cx - 31, cy + 1), (cx - 20, cy - 11), (cx + 2, cy - 14), (cx + 22, cy - 10), (cx + 31, cy + 2), (cx + 20, cy + 13),
                           (cx - 1, cy + 17), (cx - 21, cy + 13)]), 1), 1, True)
    p.put(p.poly(K.spline([(cx - 21, cy + 1), (cx - 9, cy - 8), (cx + 8, cy - 7), (cx + 20, cy + 1), (cx + 12, cy + 9), (cx - 8, cy + 10)]), 2), 2, True)
    p.put(p.poly(K.spline([(cx - 9, cy + 2), (cx, cy - 3), (cx + 9, cy + 1), (cx + 5, cy + 6), (cx - 5, cy + 6)]), 3), 4, True)
    for x, y, big in FAR_LIGHTS:
        x, y = cx + x, cy + y
        if big:
            p.rect(x - 1, y - 1, x + 2, y + 1, 4, True)
        p.rect(x, y, x + 1, y, 9 if big else 7, True)
    p.rect(cx - 2, cy, cx + 2, cy + 2, 6, True)
    p.rect(cx - 1, cy - 4, cx + 1, cy + 1, 9, True)


# --- the gangway and the two lamplighters ----------------------------------------------------
UNDER = [(488, 246), (487, 251), (492, 254), (493, 260), (501, 262), (504, 268), (514, 269), (519, 275), (531, 276), (546, 281), (562, 288),
         (578, 299), (590, 312), (599, 328), (604, 344), (607, 360)]


def gangway(p):
    """A broken bridge that comes in from the right: worn paving, a coursed side, half an arch below."""
    side = p.poly([(640, 246)] + UNDER + [(640, 360)], 2)
    p.put(side & ~K.R.shift(side, 0, -3), 1)                       # the underside turns away
    for (x0, y0), (x1, y1) in zip(UNDER[8:], UNDER[9:]):           # the ring of the arch
        n = np.hypot(x1 - x0, y1 - y0)
        nx, ny = (y1 - y0) / n * 9, -(x1 - x0) / n * 9
        p.poly([(x0, y0), (x1, y1), (x1 + nx, y1 + ny), (x0 + nx, y0 + ny)], 3, side)
        p.trace([(x0, y0), (x0 + nx, y0 + ny)], 1)
        p.trace([(x0 + nx, y0 + ny), (x1 + nx, y1 + ny)], 1)
    for y, joints in ((254, (508, 529, 556, 580, 611)), (263, (516, 543, 570, 598, 626))):
        m = K.R.rect(W, H, 494 + (y - 254), y, 639, y) & side & (p.v == 2)
        p.put(m, 1)
        for x in joints:
            p.put(K.R.rect(W, H, x, y - 8, x, y) & side & (p.v == 2), 1)
    p.poly([(640, 238), (561, 238), (556, 237), (500, 238), (489, 240), (485, 243), (488, 247), (640, 247)], 4)      # paving
    for x in (503, 524, 548, 569, 593, 617):
        p.trace([(x + 5, 238), (x, 245)], 3)
    p.rect(488, 246, 639, 246, 5)
    p.rect(490, 247, 639, 248, 1)
    # what is left of the parapet
    p.poly([(566, 241), (566, 229), (571, 228), (573, 224), (582, 224), (584, 219), (597, 218), (640, 218), (640, 241)], 3)
    p.trace([(566, 229), (571, 228), (573, 224), (582, 224), (584, 219), (597, 218), (639, 218)], 5)
    for a in ([(566, 235), (639, 235)], [(584, 227), (639, 227)], [(590, 228), (590, 234)], [(577, 236), (577, 240)], [(612, 219), (612, 226)], [(603, 236), (603, 240)]):
        p.trace(a, 1)


CLOAK = K.ramp("16182c", "233049", "33496a", "8a6a5a", "f0b862")
COAT = K.ramp("24142a", "472334", "6e3438", "a85c3c", "f4bc62")
STANDS = [                         # hood up, the lantern held out over the edge
    ".......KKKK.....",
    "......KdccbK....",
    ".....KdccbbbK...",
    "....KedcbbbbK...",
    "....KesKbbbaK...",
    "....KssKKbbaK...",
    ".....KtKKbbaK...",
    ".....KKKbbbaK...",
    "....KedcbbbaaK..",
    "...KedccbbbaaK..",
    "KKKKddcbbbbaaK..",
    "seedddcbbbbaaaK.",
    "KKKKKcbbbbbaaaK.",
    "....KdcbbbbaaaK.",
    "....KedcbbbaaaK.",
    "....KedcbbbaaaK.",
    "....KedcbbbaaaK.",
    "...KeddcbbbaaaK.",
    "...KedccbbbbaaaK",
    "...KedccbbbbaaaK",
    "...KKdccKbbbaaKK",
    "....KKKKKKKKKK..",
    "....KmnK.KmnK...",
    "...KmmnK.KmnK...",
    "...KKKKK.KKKK...",
]
SITS = [                           # legs over the edge, looking down
    "....KKKKK.....",
    "...KwvvuuK....",
    "..KwvvvuuuK...",
    ".KKKKKKKKKKK..",
    "...KssKuuK....",
    "...KstKuuK....",
    "...KKKvuKK....",
    "..KyxvvuuuKK..",
    "..KyxvvuupqqK.",
    "..KyxvvuupqqK.",
    ".KyxxvvuupqqK.",
    "KyyxvvvuupqqK.",
    "KzmmmmvuuKKKK.",
    "KzmnKKKKKK....",
    "KzmnK.........",
    "KzmnK.........",
    "KzmK..........",
    "KznnK.........",
    "KKKKK.........",
]
FOLK_KEY = {"K": INK, **dict(zip("abcde", CLOAK)), **dict(zip("uvwxy", (COAT[1], COAT[2], COAT[3], COAT[3], COAT[4]))), "s": K.hx("eab08a"),
            "t": K.hx("a86a58"), "m": K.WOOD[2], "n": K.WOOD[1], "z": K.WOOD[4], "p": K.WOOD[1], "q": K.WOOD[2]}
LAMP_HAND = ["..KgK..", ".KhhgK.", "KKKKKKK", "KgllkfK", "KglmlfK", "KglmlfK", "KgklkfK", "KKKKKKK", "..KgK.."]


def lamplighters(s):
    x, y = 519, 219
    s.put(s.line((x + 3, y + 13), (x - 11, y - 1)) | s.line((x + 4, y + 13), (x - 10, y - 1)), INK)
    s.put(s.line((x + 3, y + 12), (x - 10, y - 1)), K.WOOD[3])
    s.stamp(STANDS, x, y, FOLK_KEY)
    s.stamp(LAMP_HAND, x - 14, y, LAMP_KEY)
    s.stamp(SITS, 485, 231, FOLK_KEY)


def menu_background():
    p = Picture()
    shaft(p)
    depths(p)
    daylight(p)
    lamplight(p, CX, 131, 40, 38, 4)
    gangway(p)
    lamplight(p, 508, 232, 50, 40, 2)
    left = np.clip((290 - X) / 110, 0, 1) * 4.2 + np.clip((170 - X) / 90, 0, 1) * 1.8
    right = np.clip((X - 570) / 70, 0, 1) * 5
    p.shade(left + right)
    s = Spr(W, H)
    s.rgba[:] = p.rgba()
    s.rgba[..., 3] = 255
    chain(s)
    lamplighters(s)
    return s


# --- the wordmark ----------------------------------------------------------------------------
# Letters are cut by hand on a 32 px body: 7 px stems, 3 px hairlines, chisel serifs. Each is a list
# of outlines in its own box; a second list cuts holes.
UPPER = {
    "L": (20, [[(0, 0), (12, 0), (12, 2), (10, 4), (10, 27), (15, 27), (18, 23), (20, 23), (20, 32), (0, 32), (0, 30), (2, 28), (2, 4), (0, 2)]], []),
    "A": (28, [[(11, 0), (17, 0), (26, 28), (28, 30), (28, 32), (16, 32), (16, 30), (18, 28), (17, 24), (9, 24), (8, 28), (10, 30), (10, 32),
                (0, 32), (0, 30), (2, 28)]], [[(13, 9), (16, 20), (10, 20)]]),
    "N": (26, [[(0, 0), (8, 0), (19, 18), (19, 4), (17, 2), (17, 0), (26, 0), (26, 2), (24, 4), (24, 32), (18, 32), (7, 13), (7, 28), (9, 30),
                (9, 32), (0, 32), (0, 30), (2, 28), (2, 4), (0, 2)]], []),
    "T": (24, [[(0, 0), (24, 0), (24, 9), (22, 9), (19, 5), (16, 5), (16, 28), (18, 30), (18, 32), (6, 32), (6, 30), (8, 28), (8, 5), (5, 5),
                (2, 9), (0, 9)]], []),
    "E": (20, [[(0, 0), (19, 0), (19, 8), (17, 8), (14, 5), (10, 5), (10, 13), (13, 13), (14, 11), (16, 11), (16, 20), (14, 20), (13, 18), (10, 18),
                (10, 27), (15, 27), (18, 23), (20, 23), (20, 32), (0, 32), (0, 30), (2, 28), (2, 4), (0, 2)]], []),
    "R": (25, [[(0, 0), (16, 0), (20, 2), (22, 5), (22, 12), (20, 15), (16, 17), (22, 28), (25, 30), (25, 32), (16, 32), (10, 19), (10, 28),
                (12, 30), (12, 32), (0, 32), (0, 30), (2, 28), (2, 4), (0, 2)]], [[(10, 5), (13, 5), (15, 7), (15, 12), (13, 14), (10, 14)]]),
    "S": (20, [[(5, 0), (13, 0), (16, 2), (17, 0), (19, 0), (19, 9), (17, 9), (15, 6), (12, 4), (9, 4), (7, 6), (7, 9), (9, 11), (16, 15), (19, 18),
                (20, 22), (20, 26), (18, 30), (15, 32), (7, 32), (4, 30), (2, 32), (0, 32), (0, 22), (2, 22), (4, 25), (7, 28), (10, 28), (13, 26),
                (13, 23), (11, 21), (4, 17), (1, 14), (0, 11), (0, 5), (2, 2)]], []),
}
LOWER = {                          # 24 px body
    "B": (20, [[(0, 0), (13, 0), (17, 2), (18, 5), (18, 8), (16, 11), (19, 13), (20, 16), (20, 19), (18, 22), (14, 24), (0, 24), (0, 22), (2, 21),
                (2, 3), (0, 2)]], [[(8, 4), (11, 4), (12, 5), (12, 8), (11, 9), (8, 9)], [(8, 13), (12, 13), (14, 15), (14, 18), (12, 20), (8, 20)]]),
    "E": (17, [[(0, 0), (16, 0), (16, 6), (14, 6), (12, 4), (8, 4), (8, 10), (11, 10), (12, 8), (13, 8), (13, 15), (12, 15), (11, 13), (8, 13), (8, 20),
                (12, 20), (15, 17), (17, 17), (17, 24), (0, 24), (0, 22), (2, 21), (2, 3), (0, 2)]], []),
    "L": (17, [[(0, 0), (10, 0), (10, 2), (8, 3), (8, 20), (12, 20), (15, 17), (17, 17), (17, 24), (0, 24), (0, 22), (2, 21), (2, 3), (0, 2)]], []),
    "W": (35, [[(0, 0), (11, 0), (11, 2), (9, 3), (13, 15), (17, 3), (20, 3), (24, 15), (28, 3), (26, 2), (26, 0), (35, 0), (35, 2), (33, 3),
                (26, 24), (22, 24), (18, 12), (13, 24), (9, 24), (2, 3), (0, 2)]], []),
}


def glyph(s, cut, x, y):
    w, outer, holes = cut
    m = np.zeros((s.h, s.w), bool)
    for o in outer:
        m |= s.poly([(x + a, y + b) for a, b in o])
    for o in holes:
        m &= ~s.poly([(x + a, y + b) for a, b in o])
    return m, w


LAMP_LOGO = [                      # hangs in the O, 13 x 19
    ".....KgK.....",
    "....KhggK....",
    "...KhhggfK...",
    "..KhhhgggfK..",
    ".KhhhggggffK.",
    "KKKKKKKKKKKKK",
    "KgjjkkkkkjjfK",
    "KgjkklllkkjfK",
    "KgjkllmllkjfK",
    "KgjklmmmlkjfK",
    "KgjklmmmlkjfK",
    "KgjklmmmlkjfK",
    "KgjklmmmlkjfK",
    "KgjkllmllkjfK",
    "KgjkklllkkjfK",
    "KKKKKKKKKKKKK",
    ".KhhggggfffK.",
    "..KKhggffKK..",
    "....KKKKK....",
]
COLD = K.ramp("d3d8d0", "a4aeb6", "737f96", "4c5474", "343452")        # BELOW, top to bottom
LIT = K.ramp("fff0b8", "f0bc62", "b8784a", "7c4a42", "4c2c3c")         # the same faces towards the lantern


def title_logo():
    """LANTERNS in brass, lit from above; BELOW in cold stone, sinking into the dark round the one
    lantern that hangs in its O."""
    s = Spr(236, 84)
    ys, xs = np.mgrid[0:s.h, 0:s.w]
    top, low = K.R.empty(s.w, s.h), K.R.empty(s.w, s.h)
    x, y = 6, 4
    for ch in "LANTERNS":
        m, w = glyph(s, UPPER[ch], x, y)
        top |= m
        x += w + (3 if ch == "A" else 4)
    x, by = 35, 49
    for ch, gap in (("B", 8), ("E", 8), ("L", 51), ("W", 0)):
        m, w = glyph(s, LOWER[ch], x, by)
        low |= m
        x += w + gap
    ox, oy = 131, 63
    ring_, eye = s.ell(ox, oy, 19.5, 19.5), s.ell(ox, oy, 14.8, 14.8)
    ring_ &= ~eye
    rules = s.rect(5, 62, 27, 62) | s.rect(203, 62, 226, 62)
    s.put(dilate(dilate(top | low | ring_ | eye, True), True) | dilate(rules), INK)
    s.put(K.R.shift(dilate(top, True), 0, 3), INK)
    # brass: chiselled faces, a bright chamfer on top and a dark lower lip
    s.solid(top, GOLD, tones=(1, 2, 3), cuts=(0.30, 0.62), radius=4, outline=None, least=4)
    s.put(top & ~K.R.shift(top, 0, 1), GOLD[4])
    s.put(top & ~K.R.shift(top, 0, -1), GOLD[1])
    # the lantern lights the undersides of the brass above it and the stone beside it
    d = np.hypot(xs - ox, (ys - oy) * 1.15)
    under = top & ~K.R.shift(top, 0, -1)
    s.put(under & (d < 62), EMBER[2])
    s.put(under & (d < 42), EMBER[3])
    band = np.digitize(ys, [by + q for q in (5, 11, 16, 21)])
    for k in range(5):
        s.put(low & (band == k), COLD[k])
        s.put(low & (band == k) & (d < 33), LIT[k])
        facing = low & np.where(xs < ox, ~K.R.shift(low, -1, 0), ~K.R.shift(low, 1, 0))
        s.put(facing & (band == k) & (d < 52), LIT[max(0, k - 1)])
    # the O: a brass hoop on a chain, bright where the flame is near
    s.solid(ring_, GOLD, tones=(1, 2, 3), cuts=(0.34, 0.66), radius=2.5, outline=None, least=4)
    s.put(dilate(eye) & ring_, EMBER[3])
    s.put(eye, K.hx("2a1420"))
    s.put(s.ell(ox, oy + 1, 11.5, 11.5), K.hx("4c2430"))
    s.stamp(LAMP_LOGO, ox - 6, oy - 9, LAMP_KEY)
    s.stamp(["KhgK", "KhgK", ".KK.", "KhgK", "KhgK", ".KK.", "KhgK"], ox - 1, 37, LAMP_KEY)
    s.stamp(["KhgK", "KhgK", ".KK.", "KhgK", "KhgK", "KhgK"], ox - 1, 48, LAMP_KEY)
    s.put(rules, GOLD[2])
    s.put(s.rect(5, 62, 12, 62) | s.rect(219, 62, 226, 62), GOLD[1])
    return s


FILES = {"ui/menu_background.png": menu_background, "ui/title_logo.png": title_logo}
