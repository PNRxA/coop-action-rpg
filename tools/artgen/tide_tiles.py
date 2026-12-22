"""The Slackwater (act 5) tileset drawing: coral-limestone rock, salt-crust and barnacle lip,
tarred ship-plank platforms, decorations, back wall, foreground accents and buried inlays.

Called from `tiles.py` for the `tide` biome (same atlas layout and tile names as every other
biome). The look: wine-dark to rust-coral red rock built of rounded fossil coral heads (brain
whorls, star corallites, staghorn branches, pitted hollows) under a cream crust of salt, against
a green-black cave. Accent light is the *drowned light*, a pale lime-gold.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import hx, WHITE

T = 16

OUT = hx("16080f")
CORAL_R = ramp(hx("3a1822"), hx("6e2c38"), hx("a84c4a"), hx("d07a62"), hx("f0b090"))
SALT_R = ramp(hx("7a5a50"), hx("b89c7a"), hx("dccaa6"), hx("f4e8cc"), hx("fff6de"))
BRASS_R = ramp(hx("5a3a1a"), hx("8a5a2a"), hx("d49a3a"), hx("f5d27a"), hx("fbeaa6"))
VERD_R = ramp(hx("1c3f3a"), hx("2f6a5a"), hx("5aa78a"), hx("9ad8b4"), hx("dff5d8"))
TAR_R = ramp(hx("1a1012"), hx("33211f"), hx("543a30"), hx("80604a"), hx("b89c7a"))
KELP_R = ramp(hx("10281f"), hx("1f4632"), hx("3a6a3a"), hx("6c9a2c"), hx("b8e04a"))
REED_R = ramp(hx("28402e"), hx("4a6a44"), hx("7f9a5e"), hx("b6c47e"), hx("e6e6b0"))
LAV_R = ramp(hx("3e2c58"), hx("6a4c90"), hx("9a78c4"), hx("c4a8e6"), hx("ece0ff"))
LIGHT_R = ramp(hx("3a5a1a"), hx("6c9a2c"), hx("b8e04a"), hx("e6ff80"), hx("faffd8"))
ROPE_R = ramp(hx("3a2c26"), hx("6a5444"), hx("9a8266"), hx("c8b08a"), hx("ecdcb4"))
GLASS_R = ramp(hx("0e2f2a"), hx("1d4a40"), hx("2f6e5c"), hx("7cc4a0"), hx("dff5d8"))
CLAY_R = ramp(hx("5a2a24"), hx("8e4a34"), hx("c47a50"), hx("e8aa78"), hx("fbd8ac"))

GROOVE = hx("521f2c")
HOLLOW = hx("260e17")

BIOME = dict(
    name="The Slackwater", file="tide_tiles", material="coral", lip="salt",
    earth=(CORAL_R[2], CORAL_R[3], hx("8c3c42")),
    stone=ramp(CORAL_R[2], hx("54202c"), hx("8c3c42"), CORAL_R[4], CORAL_R[5]),
    cover=(SALT_R[4], SALT_R[6], SALT_R[3]), outline=OUT, rim=(CORAL_R[2], hx("a84c4a")),
    relic=SALT_R, glow=LIGHT_R[5], brick=SALT_R, plank=TAR_R, plank_moss=SALT_R[5],
    fleck=(LIGHT_R[3], LIGHT_R[4]))

# Back wall: cold, dark green stone (tide-stained), so the red rock stands in front of it.
DETAIL = dict(shade=hx("14060d"), back=hx("0f211f"), seam=hx("091615"), accent=hx("1b3431"),
              fg=KELP_R)


# ---------------------------------------------------------------------------
# Rock
# ---------------------------------------------------------------------------

def _base():
    """16-periodic coral limestone: rounded coral heads of four sizes packed together (a toroidal
    weighted Voronoi). Each is a flat boss with a lit crescent on its upper left and a shaded foot
    on its lower right, set in a dark matrix; the large one is a brain coral with a meandering
    groove, the others carry a star-shaped corallite."""
    ys, xs = np.mgrid[0:T, 0:T].astype(float)
    xs += 0.5
    ys += 0.5
    heads = [(6.2, 6.0, 5.7), (13.6, 2.6, 2.9), (12.9, 11.2, 4.1), (4.4, 14.0, 2.7)]
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = GROOVE
    best = np.full((T, T), 9.0)
    for i, (cx, cy, r) in enumerate(heads):
        dx = (xs - cx + 8) % 16 - 8
        dy = (ys - cy + 8) % 16 - 8
        # slightly lobed outline, never a perfect circle
        a = np.arctan2(dy, dx)
        rad = r * (1 + 0.07 * np.sin(3 * a + i * 1.7))
        d = np.hypot(dx, dy) / rad
        m = (d <= 1.0) & (d < best)
        ring = (d > 1.0) & (np.hypot(dx, dy) - rad < 1.0) & (best > 1.0)
        out[ring] = CORAL_R[2]
        best = np.where(m, d, best)
        lit = -(dx * 0.6 + dy * 0.8) / rad
        out[m] = CORAL_R[3]
        out[m & (lit < -0.45) & (d > 0.62)] = hx("5e2431")
        edge = 1.0 - 1.15 / r
        out[m & (lit > 0.35) & (d > edge)] = hx("8c3c42")
        out[m & (lit > 0.80) & (d > edge)] = CORAL_R[4]
        if i == 0:              # the meander of the brain coral
            rr = np.hypot(dx, dy)
            groove = (np.abs(rr - (2.7 + 0.55 * np.sin(a * 3 + 0.9))) < 0.5) & ~((a > 0.7) & (a < 1.5))
            out[groove] = GROOVE
            out[(rr < 0.9)] = hx("8c3c42")
        elif i != 3:
            out[int(cy), int(cx)] = CORAL_R[2]
            out[int(cy) + 1, int(cx)] = hx("8c3c42")
    return out


_BASE = _base()


def texture(variant):
    """Centre-fill variants: the base with a feature inside [2, 13] (borders identical)."""
    q = Painter(T, T)
    q.rgba = _BASE.copy()
    D, M, L, H = CORAL_R[2], CORAL_R[3], hx("8c3c42"), CORAL_R[4]
    head = ramp(GROOVE, GROOVE, M, L, H)
    if variant == 3:        # a big brain coral: spiral meander
        q.seg(q.ell(8, 8, 5.8, 5.2), head, top=1, bottom=1, back=0, outline_color=D)
        for i in range(120):
            t = i / 119 * 4.4 * math.pi
            r = 0.4 + 0.36 * t
            x, y = 8 + r * math.cos(t), 8 + r * 0.86 * math.sin(t)
            if q.ell(8, 8, 4.8, 4.2)[int(y), int(x)]:
                q.put(q.px(x, y), GROOVE)
        q.put(q.line((5, 3), (9, 3)), H)
    elif variant == 4:      # pitted hollows (dissolved limestone)
        for x, y, rx, ry in ((5.5, 6, 2.4, 1.9), (10.5, 9, 2.7, 2.2), (6, 11.5, 1.5, 1.2), (11, 4, 1.2, 1.0)):
            m = q.ell(x, y, rx, ry)
            q.put(R.shift(m, 0, 1) & ~m, H)
            q.put(m, D)
            q.put(m & R.shift(m, 0, 1) & R.shift(m, 1, 0), HOLLOW)
    elif variant == 6:      # staghorn branch, fossilised
        q.put(q.ell(8, 8, 5.6, 5.4), GROOVE)
        m = (q.cap((7.5, 13), (7.5, 9), 0.9) | q.cap((7.5, 9.5), (4.5, 5.5), 0.75) | q.cap((7.5, 9), (9.5, 4), 0.75)
             | q.cap((8.7, 6.5), (12, 5.5), 0.6) | q.cap((6, 7.5), (3.6, 8.6), 0.55))
        q.put(R.dilate(m) & ~m, D)
        q.put(m, CORAL_R[4])
        q.put(m & ~R.shift(m, 0, 1), CORAL_R[5])
    elif variant == 7:      # star coral: a honeycomb of corallites
        q.put(q.ell(8, 8, 5.7, 5.4), M)
        for x, y in ((5, 5), (9, 4), (12, 7), (7, 8), (4, 9), (10, 10), (6, 12)):
            q.put(q.px(x - 1, y) | q.px(x + 1, y) | q.px(x, y - 1), H)
            q.put(q.px(x, y + 1), L)
            q.put(q.px(x, y), D)
    elif variant == 5:      # a vein of nacre
        pts = [(3.5, 6.0), (6.5, 8.0), (9.0, 7.0), (12.5, 10.0)]
        m = np.zeros((T, T), bool)
        for a, b in zip(pts, pts[1:]):
            m |= q.cap(a, b, 0.7)
        m |= q.cap((6.5, 8.0), (6.0, 12.0), 0.55)
        q.put(R.dilate(m) & ~m, D)
        q.put(m, hx("8a5f5c"))
        q.put(m & ~R.shift(m, 0, 1), hx("b98f80"))
        q.put(q.px(9, 7) | q.px(6, 9), SALT_R[5])
    elif variant == 1:      # a ship's plank end, nailed
        q.seg(q.poly([(3.5, 6), (12.5, 5), (12.5, 10), (3.5, 11)]), TAR_R, top=1, bottom=1, back=0,
              outline_color=D, details=[(q.line((4, 8), (12, 7)), 2)])
        q.put(q.px(5, 7) | q.px(11, 9), BRASS_R[5])
    elif variant == 2:      # a cockle shell
        m = q.poly([(4, 8), (6, 4.6), (10, 4.6), (12, 8), (8.6, 12), (7.4, 12)])
        q.seg(m, SALT_R, top=1, bottom=0, back=1, outline_color=D)
        for x1 in (5, 8, 11):
            q.put(q.line((8, 11), (x1, 6)) & m, SALT_R[3])
    elif variant == 8:      # a drowned light seeping out of a crack
        m = q.line((5, 11), (7, 8)) | q.line((7, 8), (9, 7)) | q.line((9, 7), (11, 4)) | q.line((8, 8), (10, 11))
        q.put(R.dilate(m) & ~m, D)
        q.put(m, LIGHT_R[3])
        q.put(q.px(7, 8) | q.px(8, 7) | q.px(9, 7) | q.px(10, 5), LIGHT_R[5])
    return q.rgba


def _h(x, k):
    return R.hash01(x, k, 5)


# thickness of the salt crust per column, and the salt "drips" hanging from it (16-periodic)
CRUST = (3, 3, 4, 5, 5, 4, 3, 3, 4, 4, 3, 3, 4, 6, 4, 3)
BARNACLES = ((4, 2), (10, 2), (13, 3))


def lip(out, cls, N, S, E, W):
    """Salt crust along the top (scalloped, dripping, set with barnacles) and salt stains on the
    side walls. `cls` is the pixel class map of `tiles.terrain_tile` (3 / 4 = cover)."""
    if N:
        for x in range(T):
            if cls[1, x] in (5, 9):
                continue
            for y in range(1, CRUST[x] + 2):
                if cls[y, x] in (5, 9):
                    continue
                if y == CRUST[x] + 1:
                    out[y, x] = CORAL_R[2]
                elif y == CRUST[x]:
                    out[y, x] = SALT_R[3]
                elif y == 1:
                    out[y, x] = SALT_R[6]
                else:
                    out[y, x] = SALT_R[5] if y == 2 else SALT_R[4]
        for bx, by in BARNACLES:            # a cone of cream plates with a dark mouth
            if cls[by, bx] == 9 or cls[by, bx - 1] in (5, 9) or cls[by, bx + 1] in (5, 9):
                continue
            out[by, bx] = SALT_R[2]
            out[by + 1, bx - 1] = SALT_R[3]
            out[by + 1, bx] = SALT_R[2]
            out[by + 1, bx + 1] = SALT_R[3]
    if W:
        for y in (5, 6, 11):
            if cls[y, 1] == 2:
                out[y, 1] = SALT_R[3]
        if cls[6, 2] == 0:
            out[6, 2] = SALT_R[2]
    if E:
        for y in (8, 9):
            if cls[y, T - 2] == 1:
                out[y, T - 2] = SALT_R[2]
    if S:
        for x in (3, 4, 9, 14):
            if cls[T - 2, x] == 1:
                out[T - 2, x] = GROOVE


# ---------------------------------------------------------------------------
# Platforms: tarred deck planks, brass nails, salt-bleached edge
# ---------------------------------------------------------------------------

def platform(kind):
    p = Painter(T, T)
    left, right = kind in ("left", "single"), kind in ("right", "single")
    x0, x1 = (1 if left else 0), (14 if right else 15)
    p.put(p.rect(x0, 0, x1, 0) | p.rect(x0, 5, x1, 5), OUT)
    p.put(p.rect(x0, 1, x1, 1), SALT_R[4])
    p.put(p.rect(x0, 2, x1, 2), hx("94704f"))
    p.put(p.rect(x0, 3, x1, 3), hx("6c4c3a"))
    p.put(p.rect(x0, 4, x1, 4), TAR_R[3])
    for x in (2, 3, 9, 10, 11, 14):         # salt bloom on the worn edge
        if x0 <= x <= x1:
            p.put(p.px(x, 1), SALT_R[6])
    for x in (4, 5, 6, 12, 13):             # grain
        if x0 < x < x1:
            p.put(p.px(x, 3), TAR_R[4])
    p.put(p.rect(7, 1, 7, 4), TAR_R[2])     # butt joint, a nail either side
    for x in (5, 9):
        p.put(p.px(x, 2), BRASS_R[5])
        p.put(p.px(x, 3), BRASS_R[3])
    if left:
        p.put(p.rect(0, 1, 0, 4), OUT)
        p.put(p.rect(1, 1, 2, 4), BRASS_R[4])
        p.put(p.rect(1, 1, 2, 1), BRASS_R[6])
        p.put(p.rect(1, 4, 2, 4), BRASS_R[3])
    if right:
        p.put(p.rect(15, 1, 15, 4), OUT)
        p.put(p.rect(13, 1, 14, 4), BRASS_R[4])
        p.put(p.rect(13, 1, 14, 1), BRASS_R[5])
        p.put(p.rect(13, 4, 14, 4), BRASS_R[3])
    # under the deck: a dripping weed strand or a rope end
    if left:
        p.put(p.line((3, 6), (3, 9)), KELP_R[4])
        p.put(p.px(4, 7) | p.px(3, 10), KELP_R[5])
    if right:
        p.put(p.line((12, 6), (12, 8)), ROPE_R[4])
        p.put(p.px(11, 9) | p.px(13, 9) | p.px(12, 9), ROPE_R[3])
    if kind == "mid":
        p.put(p.px(7, 6) | p.px(7, 7), KELP_R[4])
    return p.rgba


# ---------------------------------------------------------------------------
# Decorations
# ---------------------------------------------------------------------------

def _floor(p, m):
    return m & p.rect(0, 0, 15, 15)


def _sprig(p, x, hgt, lean, flower=True):
    """One stem of sea-lavender: a thin stalk that forks into florets."""
    tx, ty = x + lean, 15 - hgt
    p.put(p.line((x, 15), (tx, ty + 2)), REED_R[3])
    if flower:
        for dx, dy, c in ((0, 0, 5), (-1, 1, 4), (1, 1, 4), (0, 2, 4), (-2, 2, 3), (2, 3, 3), (1, -1, 6)):
            p.put(p.px(tx + dx, ty + dy), LAV_R[c])


def decor(name):
    p = Painter(T, T)
    if name.startswith("grass"):
        k = int(name[-1])
        if k == 1:          # a stand of salt-reeds, tips bleached
            for x, hgt, lean in ((3, 8, -1), (5, 12, 0.6), (7, 9, 1.4), (10, 6, -0.8), (12, 10, 1)):
                p.seg(p.taper((x + 0.5, 15.5), (x + 0.5 + lean, 15.5 - hgt), 0.95, 0.35), REED_R, top=2, bottom=0,
                      back=1, outline_color=OUT)
        elif k == 2:        # reeds and one bloom
            for x, hgt, lean in ((2, 5, -1), (6, 7, -0.5), (9, 5, 1), (13, 7, 1)):
                p.seg(p.taper((x + 0.5, 15.5), (x + 0.5 + lean, 15.5 - hgt), 0.95, 0.35), REED_R, top=2, bottom=0,
                      back=1, outline_color=OUT)
            _sprig(p, 8, 11, 1)
        else:               # sea-lavender in flower
            for x, hgt, lean in ((5, 8, -2), (8, 11, 0), (10, 8, 2)):
                _sprig(p, x, hgt, lean)
            p.seg(_floor(p, p.ell(8, 15.5, 4, 1.6)), REED_R, top=1, bottom=0, back=1, outline_color=OUT)
    elif name.startswith("vine"):       # hanging kelp: a ribbon with blades and bladders
        part = name.split("_")[1]
        y1 = 16 if part != "end" else 13
        for vx, ph, n in ((5, 0.0, 0), (10.5, 1.8, 1)):
            yend = y1 - (3 if part == "end" and n else 0)
            xs = [vx + 1.0 * math.sin(2 * math.pi * y / 16 + ph) for y in range(17)]
            for j, y in enumerate(range(1 + 2 * n, yend - 2, 5)):       # blades, alternating sides
                s = 1 if (j + n) % 2 else -1
                blade = p.taper((xs[y], y), (xs[y] + s * 3.0, y + 3.2), 1.0, 0.3)
                p.put(R.dilate(blade) & ~blade & (p.rgba[..., 3] == 0) & p.rect(0, 0, 15, 14), hx("0a1a14"))
                p.put(blade, KELP_R[4])
                p.put(blade & ~R.shift(blade, 0, 1), KELP_R[5])
            for y in range(0, yend):
                p.put(p.px(xs[y], y), KELP_R[3])
                p.put(p.px(xs[y] + 1, y), KELP_R[4])
            for y in range(3 + 4 * n, yend - 1, 8):                     # a glinting bladder
                p.put(p.px(xs[y] + 1, y), KELP_R[6])
                p.put(p.px(xs[y] + 1, y + 1), KELP_R[5])
        if part == "top":
            p.put(p.rect(3, 0, 13, 0), KELP_R[2])
    elif name.startswith("rocks"):
        if name.endswith("1"):          # a scallop and a cockle
            fan = p.poly([(1.5, 10), (3, 7.6), (6, 6.4), (9, 7.6), (10.5, 10), (7.4, 15.5), (4.6, 15.5)])
            p.seg(fan, SALT_R, top=1, bottom=0, back=1, outline_color=OUT)
            for x1 in (3, 6, 9):
                p.put(p.line((6, 15), (x1, 9)) & fan, CORAL_R[5])
            p.seg(_floor(p, p.ell(12.6, 14.4, 2.3, 1.7)), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
            p.put(p.px(12, 13), CORAL_R[6])
        else:                           # a whelk lying on its side
            body = p.ell(5.5, 12, 4.0, 3.6) | p.taper((7, 12), (14, 14.6), 3.0, 0.5)
            p.seg(_floor(p, body), SALT_R, top=1, bottom=1, back=1, outline_color=OUT)
            p.put(p.line((9, 9), (8, 15)) | p.line((12, 12), (11, 15)), SALT_R[3])
            p.put(p.ell(4.6, 12.4, 1.6, 2.0), CORAL_R[3])
            p.put(p.ell(4.4, 12.8, 0.8, 1.2), CORAL_R[2])
    elif name == "lantern":             # a glass net-float holding a drowned light
        p.put(p.line((8, 0), (8, 3)), ROPE_R[4])
        halo = p.ell(8.5, 9, 7.2, 6.9) & ~p.ell(8.5, 9, 5.4, 5.4)
        p.rgba[halo] = (184, 224, 74, 46)
        ball = p.ell(8.5, 9.2, 4.4, 4.4)
        p.seg(ball, GLASS_R, top=1, bottom=1, back=1, outline_color=OUT)
        p.put(p.ell(8.5, 9.8, 2.9, 2.7), LIGHT_R[3])
        p.put(p.ell(8.5, 10, 2.0, 1.9), LIGHT_R[4])
        p.put(p.poly([(7, 11), (8.5, 7), (10, 11)]) | p.ell(8.5, 10.4, 1.3, 1.1), LIGHT_R[5])
        p.put(p.px(8, 10), WHITE)
        net = (p.line((5, 7), (7, 13)) | p.line((11, 7), (9, 13))) & ball
        p.put(net, ROPE_R[5])
        p.put(p.px(6, 6) | p.px(6, 7), hx("dff5d8"))
        p.seg(p.rect(7, 3, 9, 4), ROPE_R, top=1, bottom=0, back=0, outline_color=OUT)
        p.put(p.px(8, 15) | p.px(7, 15), ROPE_R[4])
    elif name == "mushrooms":           # glowing anemones: a fringe of lit tentacles on a stalk
        for x, top, r, arms in ((5, 10, 2, ((-4, -2), (-3, -5), (0, -6), (3, -5), (4, -2))),
                                (12, 12, 1, ((-3, -2), (-1, -4), (2, -4), (3, -1)))):
            stalk = p.poly([(x - r + 0.2, top), (x + r + 0.8, top), (x + r + 1.6, 15.9), (x - r - 0.6, 15.9)])
            tent = np.zeros((T, T), bool)
            for dx, dy in arms:
                tent |= p.line((x + (dx > 0) - (dx < 0), top - 1), (x + dx, top + dy))
            p.put(R.dilate(tent | stalk) & ~stalk, OUT)
            p.put(tent, LIGHT_R[4])
            p.put(tent & p.rect(x - 1, top - 2, x + 1, top), LIGHT_R[3])
            for dx, dy in arms:
                p.put(p.px(x + dx, top + dy), LIGHT_R[6])
            p.seg(stalk, CORAL_R, top=1, bottom=0, back=1, outline=False)
            p.put(p.rect(x - r, top, x + r, top), LIGHT_R[5])
    elif name == "crystal":             # halite: a cluster of cubic salt crystals
        pink = ramp(hx("a87a72"), hx("d0a08c"), hx("f0d0b8"), hx("fff0e0"), WHITE)
        for x, y, s in ((8, 4, 5), (3, 8, 4), (11, 9, 4), (6, 11, 5)):
            face = p.rect(x, y + 1, x + s - 1, 15)
            p.seg(_floor(p, face), pink, top=0, bottom=0, back=0, outline_color=OUT)
            p.put(p.rect(x, y + 1, x + s - 1, y + 1), pink[6])
            p.put(p.rect(x + s - 1, y + 2, x + s - 1, 15), pink[3])
            p.put(p.rect(x + s - 2, y + 3, x + s - 2, 15), pink[5])
            p.put(p.line((x, y + 2), (x, 15)), pink[5])
        p.put(p.px(9, 7) | p.px(7, 13), WHITE)
    elif name == "roots":               # rags of fishing net, corks still on
        m = np.zeros((T, T), bool)
        for x in range(T):
            depth = 5 + 5 * math.sin((x + 1) / 16 * math.pi) + 2.0 * (R.hash01(x // 3, 61) - 0.5)
            for y in range(int(depth)):
                if ((x + y) % 4 == 0 or (x - y) % 4 == 0) and 1 <= x <= 14:
                    m[y, x] = True
        p.put(R.shift(m, 1, 1) & ~m, hx("0c0a0c"))
        p.put(m, ROPE_R[4])
        p.put(m & p.rect(0, 0, 15, 2), ROPE_R[3])
        p.put(p.line((8, 9), (8, 13)) | p.line((3, 6), (3, 9)), ROPE_R[3])
        for x, y in ((8, 11), (3, 8), (12, 7)):
            p.seg(p.rect(x - 1, y, x + 1, y + 1), CLAY_R, top=1, bottom=0, back=0, outline_color=OUT)
    elif name == "skull":               # a big fish's skull, jaws open
        head = p.ell(6, 10.5, 4.6, 3.8) | p.poly([(7, 7.5), (14.6, 10), (14.6, 11.4), (8, 12)])
        jaw = p.poly([(4, 12.5), (13.4, 14.4), (13.0, 15.9), (4, 15.9)])
        p.seg(_floor(p, jaw), SALT_R, top=1, bottom=0, back=1, outline_color=OUT)
        p.seg(head, SALT_R, top=1, bottom=1, back=1, outline_color=OUT)
        p.put(p.ell(6.5, 10, 1.5, 1.4), OUT)
        p.put(p.px(6, 10), LIGHT_R[3])
        for x in (9, 11, 13):
            p.put(p.px(x, 12), SALT_R[6])
            p.put(p.px(x + 1, 13), SALT_R[5])
        p.put(p.line((1, 8), (3, 9)) | p.line((1, 12), (2, 12)), SALT_R[3])
    elif name.startswith("debris"):
        if name.endswith("1"):          # a corked bottle and a coil of rope
            p.seg(p.poly([(8.5, 12), (12, 12), (14.8, 13.2), (14.8, 14), (12, 15.8), (8.5, 15.8)]), GLASS_R, top=1,
                  bottom=0, back=1, outline_color=OUT)
            p.put(p.px(15, 13), CLAY_R[4])
            p.put(p.rect(10, 13, 11, 14), SALT_R[5])
            coil = _floor(p, p.ell(4, 14.2, 3.8, 1.8))
            p.seg(coil, ROPE_R, top=1, bottom=1, back=1, outline_color=OUT)
            p.put(p.ell(4, 14, 1.8, 0.6), ROPE_R[2])
        else:                           # splintered planks, one brass nail
            p.seg(p.poly([(1, 14), (9, 12), (10.4, 13), (9, 15.8), (1, 15.8)]), TAR_R, top=1, bottom=0, back=1,
                  outline_color=OUT)
            p.seg(p.poly([(8, 15.8), (12, 9), (14, 10), (12.4, 15.8)]), TAR_R, top=1, bottom=0, back=1,
                  outline_color=OUT)
            p.put(p.px(12, 12), BRASS_R[5])
            p.put(p.px(4, 14), BRASS_R[5])
    return p.rgba


# ---------------------------------------------------------------------------
# Detail tiles
# ---------------------------------------------------------------------------

def backwall(p):
    """Cold sea-worn stone: old tide lines and dissolved pits."""
    D = DETAIL
    for x in range(T):
        y = 4 + round(1.2 * math.sin(2 * math.pi * x / 16))
        p.put(p.px(x, y), D["seam"])
        y2 = 11 + round(1.2 * math.sin(2 * math.pi * x / 16 + 2.0))
        if x % 8 not in (2, 3):
            p.put(p.px(x, y2), D["seam"])
        if x in (3, 4, 5, 6, 12, 13):
            p.put(p.px(x, y + 1), D["accent"])
    for x, y in ((9, 7), (2, 14)):
        p.put(p.rect(x, y, x + 1, y + 1), D["seam"])
        p.put(p.rect(x, y + 2, x + 1, y + 2) & p.rect(0, 0, 15, 15), D["accent"])


def foreground(k):
    p = Painter(T, T)
    if k == 1:              # a low clump of kelp
        for x, hgt, lean in ((3, 7, -1.5), (6, 10, 0.8), (9, 7, 2), (12, 5, 1)):
            p.seg(p.taper((x, 15.5), (x + lean, 15.5 - hgt), 1.3, 0.4), KELP_R, top=1, bottom=0, back=1, front=1,
                  outline_color=hx("0a1a14"))
        p.put(p.px(6, 8), KELP_R[6])
    else:                   # a half-buried net float and shell
        p.seg(_floor(p, p.ell(6, 14.4, 3.6, 3.2)), GLASS_R, top=1, bottom=0, back=1, outline_color=OUT)
        p.put(p.line((4, 12), (7, 15)) | p.line((8, 12), (5, 15)), ROPE_R[4])
        p.put(p.px(4, 13), GLASS_R[6])
        p.seg(_floor(p, p.ell(12, 14.8, 2.0, 1.4)), SALT_R, top=1, bottom=0, back=1, outline_color=OUT)
    return p.rgba


def inlay(which):
    n = 32 if which in ("a", "b") else 16
    p = Painter(n, n)
    ed = HOLLOW
    if which == "a":        # a ship's wheel
        for i in range(8):
            a = math.radians(i * 45 + 12)
            c, s = math.cos(a), math.sin(a)
            p.seg(p.cap((16 + 3 * c, 16 + 3 * s), (16 + 13.6 * c, 16 + 13.6 * s), 1.0), TAR_R, top=1, bottom=0, back=1,
                  outline_color=ed)
        rim = p.ell(16, 16, 10.6, 10.6) & ~p.ell(16, 16, 7.6, 7.6)
        p.seg(rim, TAR_R, top=1, bottom=1, back=1, outline_color=ed)
        p.put((p.ell(16, 16, 9.5, 9.5) & ~p.ell(16, 16, 8.8, 8.8)), BRASS_R[3])
        p.seg(p.ell(16, 16, 3.2, 3.2), BRASS_R, outline_color=ed)
        p.put(p.px(15, 15), BRASS_R[6])
        # one arc lost to the rock
        p.rgba[p.poly([(20, 32), (32, 32), (32, 19), (25, 23)])] = 0
    elif which == "b":      # an anchor, grown over
        sk = VERD_R
        ring = p.ell(16, 5, 3.4, 3.4) & ~p.ell(16, 5, 1.7, 1.7)
        flukes = p.ell(16, 16, 11.5, 12.6) & ~p.ell(16, 13.6, 9.2, 11.6) & p.rect(0, 17, 31, 31)
        tips = p.poly([(2, 20.5), (5, 14.5), (9.6, 19.5)]) | p.poly([(30, 20.5), (27, 14.5), (22.4, 19.5)])
        shank = p.rect(15, 8, 17, 28)
        stock = p.rect(9, 10, 23, 11) | p.ell(9, 11, 1.7, 1.7) | p.ell(23.5, 11, 1.7, 1.7)
        p.seg(ring | flukes | tips | shank | stock, sk, top=1, bottom=1, back=1, outline_color=ed)
        for x, y in ((16, 15), (12, 26), (21, 25), (16, 21)):
            p.put(p.px(x, y), SALT_R[5])
            p.put(p.px(x + 1, y), SALT_R[3])
    elif which == "c":      # an ammonite
        p.seg(p.ell(7.6, 8.6, 5.6, 5.4) | p.ell(11.6, 5.2, 2.8, 2.4), SALT_R, top=1, bottom=1, back=1, outline_color=ed)
        for i in range(90):
            t = i / 89 * 3.6 * math.pi
            r = 0.5 + 0.36 * t
            p.put(p.px(7.6 + r * math.cos(t - 1.2), 8.6 + r * math.sin(t - 1.2)), SALT_R[2])
        for a in (100, 140, 180, 220, 260):
            c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
            p.put(p.px(7.6 + 4.6 * c, 8.6 + 4.6 * s), SALT_R[3])
    else:                   # an amphora lying on its side
        body = p.ell(8.6, 8.4, 4.8, 3.2, -0.45) | p.taper((5, 10), (2, 11.8), 1.3, 0.6)
        p.seg(body, CLAY_R, top=1, bottom=1, back=0, outline_color=ed)
        p.seg(p.poly([(11.4, 5.6), (13.4, 3), (15, 4.4), (13, 7.2)]), CLAY_R, top=1, bottom=0, back=0, outline_color=ed)
        p.put(p.line((8, 5), (10, 10)) | p.line((6, 6), (8, 11)), CLAY_R[2])
    return p.rgba
