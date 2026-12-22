"""The Slackwater (act 5) tileset drawing: coral-limestone rock, salt-crust and barnacle lip,
tarred ship-plank platforms, decorations, back wall, foreground accents and buried inlays.

Called from `tiles.py` for the `tide` biome (same atlas layout and tile names as every other
biome, plus one appended row of variants). Drawn to the redraw's standard: the rock is one calm
wine-red tone up to every shared border, with a few large, quiet fossils inside; all contrast
sits on the edges (a thick lip of salt crust on the floor, rounded coral heads down the walls, a
dark nubbed underside). Light comes from the upper right. Lip, walls, underside and fill each
have several variants with matching borders, so nothing repeats on the 16 px grid.
Accent light is the *drowned light*, a pale lime-gold.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import artkit as K
import backdrop_kit as BK
from painter import ramp
from palette import WHITE, hx
from artkit import Spr

T = 16

OUT = hx("16080f")

# Five-tone ramps (2..6) shared with the node and NPC sheets, which keep the current style.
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

# Hue-shifted ramps of the redraw, dark -> light: shadows to violet, lights to lantern yellow.
CORAL = K.ramp("280f1f", "481a2a", "6e2c38", "a84c4a", "d07a62", "f4bc8c")
SALT = K.ramp("482b3a", "80605a", "b89c7a", "dcc9a0", "f4e8c6", "fffbe8")
TAR = K.ramp("1b0f1c", "33212b", "523630", "7a543c", "a67e54", "d4b480")
BRASS = K.ramp("3a1c2c", "74402c", "b3712c", "e0a23c", "f7d46c", "fff4bc")
VERD = K.ramp("14242e", "21463f", "2f6a5a", "5aa78a", "98d6b0", "e6f8d6")
KELP = K.ramp("0c1c22", "16362e", "28583a", "4c7e32", "86b43a", "cfe86a")
REED = K.ramp("1c2a2c", "34503a", "5c7a48", "8ea45a", "c4cc84", "eeeab4")
LAV = K.ramp("241a3e", "46306a", "6e529c", "9c7cc6", "c8aee6", "f0e4fc")
LIGHT = K.ramp("26401e", "4c7a26", "86b434", "bce04c", "e6ff80", "fbffdc")
ROPE = K.ramp("2c1e26", "54403a", "846c50", "b0966c", "d8c090", "f4e4b8")
GLASS = K.ramp("0c2426", "1a443c", "2f6e5c", "58a080", "9cd8ae", "e8fadc")
CLAY = K.ramp("3a1a26", "6a3030", "9c4e3a", "c87c50", "e6ac74", "fadcac")

FILL = hx("552430")
# buried things: a few steps either side of the fill, so nothing in there pops
DEEP = K.ramp("35141f", "431b27", "4c1f2b", "622b36", "743740", "8a4a4a")
SOOT = K.ramp("35141f", "5a3634", "755048", "8f6a5a", "a98670", "bfa088")

BIOME = dict(
    name="The Slackwater", file="tide_tiles", material="coral", rows=9,
    earth=(CORAL[1], FILL, CORAL[2]), outline=OUT,
    # mostly plain fill; the fossils are rare, and each sits at its own height in the tile
    centre_weights={"c": 34, "c_alt3": 6, "c_alt4": 6, "c_alt9": 6, "c_alt10": 3, "c_alt6": 1, "c_alt7": 1, "c_alt5": 1,
                    "c_alt8": 1, "c_alt1": 1, "c_alt2": 1},
    edge_weights={"t": 3, "t_alt1": 2, "t_alt2": 3, "t_alt3": 2, "b": 1, "b_alt1": 1, "l": 1, "l_alt1": 1, "r": 1,
                  "r_alt1": 1})

# Back wall: cold, dark green stone (tide-stained), so the red rock stands in front of it.
DETAIL = dict(shade=hx("14060d"), back=hx("0e201f"), seam=hx("0a1817"), accent=hx("142a28"))


# ---------------------------------------------------------------------------
# Rock fill
# ---------------------------------------------------------------------------

def _lump(s, m, ramp_=DEEP, tones=(1, 3, 4), bias=0.0, line=DEEP[0], radius=2.5):
    """A buried thing: soft form shading, its outline barely darker than the rock."""
    s.solid(m & s.rect(1, 1, 14, 14), ramp_, tones=tones, bias=bias, outline=line, radius=radius)


def fill(variant=0):
    """Centre fill. The outer ring is flat in every variant, so any two tiles join unseen."""
    s = Spr(T)
    s.rgba[...] = FILL
    inside = s.rect(1, 1, 14, 14)
    if variant == 3:          # a lens of paler limestone, low in the tile
        s.put(s.blob([(2, 11.6), (7, 9.4), (12, 10.4), (13.6, 12.4), (8, 13.6), (3, 13.4)]) & inside, hx("5d2934"))
    elif variant == 4:          # a darker seam, running down to the right
        s.put(s.blob([(1.6, 3), (5, 2), (9, 5), (14, 7), (14.4, 10), (9, 9), (4, 6.4)]) & inside, hx("4f212d"))
    elif variant == 9:          # a paler lens, high
        s.put(s.blob([(4, 3), (10, 1.8), (13.6, 4), (9, 6), (4, 5.6)]) & inside, hx("5d2934"))
        s.put(s.blob([(2, 12), (5, 11), (7, 12.6), (4, 14)]) & inside, hx("4f212d"))
    elif variant == 10:         # two dissolved pits, their lower rims catching light
        for pts in ([(8.4, 9), (11, 7.4), (13.4, 9), (12, 11.6), (9, 11.6)], [(3, 4.4), (5, 3.4), (6.6, 5), (4.6, 6.6)]):
            m = s.blob(pts)
            s.put(BK.down(m) & ~m & inside, DEEP[4])
            s.put(m & inside, DEEP[1])
            s.put(m & BK.down(m) & BK.side(m, 1) & inside, DEEP[0])
    elif variant == 6:          # one brain coral, three folds of it
        m = s.blob([(3, 6), (7, 3), (12, 4), (14, 8), (12, 12.6), (7, 13.4), (3, 11)])
        _lump(s, m, radius=4)
        for pts in ([(4, 9), (5.6, 6.4), (9, 5.6), (11.6, 7.4)], [(6, 11), (7, 8.6), (9.4, 8.4), (10, 10.6)],
                    [(12, 9.4), (11.4, 11.6)]):
            q = [(int(round(x)), int(round(y))) for x, y in K.spline(pts, closed=False, steps=6)]
            s.put(s.line(*q) & m, DEEP[1])
    elif variant == 7:          # star coral: three large cups
        for x, y, r in ((5, 10.4, 2.8), (10.6, 11, 2.3), (8.4, 5.6, 2.5)):
            m = s.ell(x, y, r, r * 0.92)
            _lump(s, m, tones=(3, 4), radius=1.5)
            s.put(s.ell(x, y + 0.2, r - 1.5, r - 1.6), DEEP[0])
    elif variant == 5:          # staghorn branch
        m = (s.limb([(3, 13), (6, 9), (11, 6), (13, 2.4)], 1.2, 0.8) | s.limb([(6, 9), (4.4, 4.6)], 1.0, 0.7)
             | s.limb([(9.4, 7), (13.2, 9.4)], 0.9, 0.7))
        _lump(s, m, tones=(3, 4, 5), radius=1)
    elif variant == 1:          # the end of a ship's timber
        m = s.poly([(1.4, 7), (12.6, 4), (14.2, 8.6), (2.6, 12)])
        _lump(s, m, SOOT, tones=(0, 1), radius=2)
        s.put(s.line((4, 9), (11, 7)) & m, SOOT[0])
        s.put(s.px((12, 6), (12, 7)), hx("9a6a40"))
    elif variant == 2:          # a cockle
        m = s.blob([(3, 7), (5, 4), (9, 3), (12, 5), (12.6, 8), (9, 11.6), (6.6, 12)])
        _lump(s, m, SOOT, tones=(1, 2, 3), radius=3)
        for a, b in (((8, 10), (5, 6)), ((8, 10), (8, 5)), ((9, 10), (11, 6))):
            s.put(s.line(a, b) & m, SOOT[1])
    elif variant == 8:          # a drowned light, sealed in: a glow behind a crack
        s.put(s.blob([(3, 8), (6, 4), (11, 4.6), (13.4, 8), (10, 12), (5, 11.6)]), hx("4e2c2c"))
        s.put(s.line((5, 10), (7, 8), (9, 8), (11, 5)), LIGHT[1])
        s.put(s.line((7, 8), (9, 8)), LIGHT[2])
    return s.rgba


# ---------------------------------------------------------------------------
# Edges
# ---------------------------------------------------------------------------

# Depth of the salt crust per column. All variants start and end alike, so they join.
CRUST = {
    0: (6, 6, 7, 8, 8, 8, 7, 6, 5, 5, 5, 6, 7, 7, 6, 6),
    1: (6, 5, 5, 5, 6, 8, 11, 11, 10, 7, 5, 5, 5, 6, 6, 6),
    2: (6, 7, 9, 9, 8, 6, 5, 4, 4, 5, 5, 6, 6, 5, 5, 6),
    3: (6, 6, 5, 4, 5, 5, 6, 7, 7, 9, 12, 12, 9, 7, 7, 6),
}
BARNACLE = ["..444..",
            ".43114.",
            ".31113.",
            "4431133",
            "3332222",
            ".22222."]
SK = {"1": SALT[0], "2": SALT[1], "3": SALT[2], "4": SALT[3]}


def _crust(px, depth, x0=0):
    """Salt crust: bright worn top, a body that darkens downwards, each tongue shaded on its left
    (light comes from the upper right), a soft contact shadow on the rock below."""
    n = len(depth)
    for i, d in enumerate(depth):
        x = x0 + i
        lf = depth[i - 1] if i else depth[i]
        rt = depth[i + 1] if i + 1 < n else depth[i]
        for y in range(int(d)):
            t = y / max(d - 1, 1)
            k = 5 if y < 2 else 4 if t < 0.55 else 3 if t < 0.85 else 2
            if y >= lf and k > 2:               # left flank of a tongue
                k -= 1
            if y >= rt and k < 4 and t < 0.85:  # right flank catches the light
                k += 1
            if px[y, x, 3]:
                px[y, x] = SALT[k]
        for y, c in ((int(d), CORAL[0]), (int(d) + 1, CORAL[1])):
            if y < T and px[y, x, 3] and (y == d or lf >= d):
                px[y, x] = c


def _faces(left, alt):
    """A wall seen edge-on: coral heads of different size bulging out of the rock. 16-periodic in
    y; the first and last rows are the same in every variant."""
    s = Spr(T, 48)
    s.rgba[...] = FILL
    heads = ([(3.0, 3.4, 3.4, 2.6), (2.2, 9.6, 2.8, 3.2), (4.4, 12.6, 1.8, 1.6)] if not alt else
             [(2.4, 4.6, 2.9, 3.4), (3.4, 11.0, 3.8, 2.8)])
    for oy in (0, 16, 32):
        for cx, cy, rx, ry in heads:
            c = cx if left else T - cx
            m = s.ell(c, cy + oy, rx, ry)
            s.solid(m, CORAL, tones=(1, 2, 3) if left else (2, 3, 4), radius=3, outline=CORAL[0], bias=-0.04 if left else 0.0)
            if rx > 3:                      # a cup in the big ones
                s.put(s.px((c - 0.5, cy + oy), (c + 0.5, cy + oy)), CORAL[1])
    a = s.rgba[16:32].copy()
    cut = [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 1, 0, 0] if not alt else [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0]
    for y in range(T):
        for k in range(cut[y] + 1):
            x = k if left else T - 1 - k
            a[y, x] = OUT if k == cut[y] else 0
    return a[:, :9] if left else a[:, 7:]


def _under(alt):
    """The underside of the rock: dark, with a few nubs of dead coral hanging clear of it."""
    s = Spr(48, T)
    s.rgba[...] = FILL
    nubs = [(3.0, 12.4, 2.8, 2.6), (9.0, 13.0, 3.4, 2.4), (13.6, 12.6, 1.6, 1.8)] if not alt else \
           [(5.6, 12.6, 3.8, 2.8), (12.0, 13.2, 2.4, 2.2)]
    s.put(s.rect(0, 12, 47, 15), CORAL[1])
    for ox in (0, 16, 32):
        for cx, cy, rx, ry in nubs:
            s.solid(s.ell(cx + ox, cy, rx, ry), CORAL, tones=(0, 1, 2), radius=3, outline=CORAL[0], bias=-0.12)
    a = s.rgba[:, 16:32].copy()
    cut = [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0] if not alt else [0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]
    for x in range(T):
        for k in range(cut[x] + 1):
            a[T - 1 - k, x] = OUT if k == cut[x] else 0
    return a[9:]


def terrain(nb, variant=0):
    """nb: n,s,e,w,ne,nw,se,sw -> solid?  variant: fill variant, or edge variant for edge tiles."""
    n, e, so, w = nb["n"], nb["e"], nb["s"], nb["w"]
    if n and e and so and w and all(nb.values()):
        return fill(variant)
    px = np.zeros((T, T, 4), np.uint8)
    px[...] = FILL
    if not so:
        px[9:] = _under(variant)
    if not w:
        f = _faces(True, variant)
        px[:, :9] = f if so else np.concatenate([f[:9], px[9:, :9]])
    if not e:
        f = _faces(False, variant)
        if not w:                               # a pillar: each side keeps its half
            f = f[:, 1:]
        x0 = T - f.shape[1]
        px[:, x0:] = f if so else np.concatenate([f[:9], px[9:, x0:]])
    if not so:                                  # rounded lower corners
        for side, on in ((0, not w), (1, not e)):
            if not on:
                continue
            for y in range(9, T):
                x = T - 1 if side else 0
                px[y, x] = OUT
            for dx, dy, c in ((0, 0, None), (1, 0, None), (0, 1, None), (2, 0, OUT), (1, 1, OUT), (0, 2, OUT), (1, 2, CORAL[0]),
                              (2, 1, CORAL[0])):
                x = T - 1 - dx if side else dx
                px[T - 1 - dy, x] = 0 if c is None else c
    if not n:
        depth = list(CRUST[variant if (e and w) else 0])
        if not w:                               # the crust folds down over the corner
            depth[:5] = [9, 10, 10, 9, 8]
        if not e:
            depth[-5:] = [8, 9, 11, 11, 10]
        px[0:int(max(depth)) + 2, :, 3] = 255
        _crust(px, depth)
        if e and w and variant == 3:
            _stamp(px, BARNACLE, 1, 1, SK)
        for side, on in ((0, not w), (1, not e)):
            if not on:
                continue
            X = (lambda d: T - 1 - d) if side else (lambda d: d)
            for y in range(2, 9 + side):
                px[y, X(0)] = SALT[1] if not side else SALT[2]
            for d, y in ((0, 0), (1, 0), (0, 1)):
                px[y, X(d)] = 0
            px[1, X(1)] = SALT[3] if not side else SALT[4]
            px[9 + side:, X(0)] = np.where(px[9 + side:, X(0), 3:] > 0, np.array(OUT, np.uint8), 0)
    if n and w and not nb["nw"]:                # the neighbour's crust runs out into the corner
        _crust(px, [6, 5, 4, 3, 2])
    if n and e and not nb["ne"]:
        _crust(px, [2, 3, 4, 5, 6], 11)
    for side, on in ((0, so and w and not nb["sw"]), (1, so and e and not nb["se"])):
        if on:                                  # a dark nick where wall meets ceiling
            for d, y, c in ((0, 15, OUT), (1, 15, CORAL[0]), (0, 14, CORAL[0]), (2, 15, CORAL[1]), (1, 14, CORAL[1]),
                            (0, 13, CORAL[1])):
                px[y, T - 1 - d if side else d] = c
    return px


def _stamp(px, art, x, y, key):
    for j, row in enumerate(art):
        for i, ch in enumerate(row):
            if ch != "." and 0 <= y + j < px.shape[0] and 0 <= x + i < px.shape[1]:
                px[y + j, x + i] = key[ch]


# ---------------------------------------------------------------------------
# Platforms: two deck planks with a butt joint, bleached by salt, on tarred brackets
# ---------------------------------------------------------------------------

PK = {"K": OUT, "1": TAR[1], "2": TAR[2], "3": TAR[3], "4": TAR[4], "5": SALT[3], "6": SALT[4], "g": BRASS[3], "h": BRASS[4],
      "f": BRASS[1], "e": BRASS[2], "a": KELP[2], "b": KELP[3], "c": KELP[4], "r": ROPE[3], "q": ROPE[2], "p": ROPE[1]}
PLANKS = ["5566665556665555",
          "4444434444444444",
          "3333323333334333",
          "2232212222223322",
          "1111111111111111",
          "KKKKKKKKKKKKKKKK"]


def platform(kind):
    s = Spr(T)
    s.stamp(PLANKS, 0, 0, PK)
    left, right = kind in ("left", "single"), kind in ("right", "single")
    if kind == "mid":
        s.stamp(["hg", "ge"], 8, 1, PK)
        s.stamp(["K2K", "K1K", ".K."], 4, 5, PK)
    if left:
        s.stamp(["0"], 0, 0, {"0": (0, 0, 0, 0)})
        s.stamp([".hhg", "KggK", "KgeK", "KeeK", "KffK", ".KK."], 0, 0, PK)
        s.put(s.px((0, 5)), OUT)
        s.stamp(["K332K", "K221K", "K21K.", "K1K..", ".K..."], 3, 5, PK)
        s.stamp(["bc", "b.", "bc", "ab", "a."], 9, 5, PK)
    if right:
        s.stamp([".hhg", "KggK", "KgeK", "KeeK", "KffK", ".KK."], 12, 0, PK)
        s.put(s.px((15, 0)), (0, 0, 0, 0))
        s.put(s.px((12, 0)), SALT[4])
        s.stamp(["K332K", "K221K", ".K21K", "..K1K", "...K."], 8, 5, PK)
        if kind == "right":
            s.stamp(["rq", "qp", "rq", "rp", "p."], 4, 5, PK)
    return s.rgba


# ---------------------------------------------------------------------------
# Decorations
# ---------------------------------------------------------------------------

def _blade(s, x, h, lean, tones, w=1.4):
    """One reed rooted at (x, 16): dark back edge, body, bleached upper half."""
    m = s.limb([(x, 16), (x + lean * 0.25, 16 - h * 0.5), (x + lean, 16 - h)], w, 0.5)
    s.put(m, tones[1])
    s.put(m & R.shift(m, -1, 0), tones[0])
    s.put(m & s.rect(0, 0, 15, int(16 - h * 0.55)), tones[2])


def _spike(s, x, y, h, lean, dark=False):
    """A flower spike of sea-lavender with its tip at (x, y)."""
    m = s.limb([(x - lean, y + h), (x, y + 1)], 1.6, 0.8)
    s.solid(m, LAV, tones=(1, 2, 3) if dark else (2, 3, 4), outline=None, radius=2)


def grass(k):
    s = Spr(T)
    back, mid, top = REED[0:3], REED[1:4], REED[2:5]
    if k == 1:
        for a in ((3, 7, -2), (12.6, 8, 2)):
            _blade(s, *a, back)
        for a in ((5.4, 11, -1.4), (11, 6, 2.4), (8.6, 8, 0.4)):
            _blade(s, *a, mid)
        for a in ((8, 13, 1.2), (6, 5, -2)):
            _blade(s, *a, top)
    elif k == 2:
        for a in ((3, 5, -1.6), (13, 6, 1.4)):
            _blade(s, *a, back)
        for a in ((5.4, 7, -2), (11, 8, 2)):
            _blade(s, *a, mid)
        for a in ((8, 9, 0.6), (9.6, 4, 2)):
            _blade(s, *a, top)
    else:                                       # sea-lavender: three spikes over a cushion
        for a, b in (((6, 14), (3, 9)), ((8, 14), (8, 7)), ((10, 14), (13, 8))):
            s.put(s.line(a, b), REED[2])
        _spike(s, 2.6, 4.6, 4.6, -0.8, True)
        _spike(s, 13.2, 3.4, 5, 0.8)
        _spike(s, 8.2, 0.6, 6.4, 0.2)
        s.solid(s.blob([(2, 16.6), (4, 13), (8, 11.8), (12, 13), (14, 16.6)]), REED, tones=(1, 2, 3), outline=None)
    return s.rgba


def vine(part):
    """Hanging kelp: one broad ribbon with paired blades, a thinner one behind it."""
    s = Spr(T)
    y1 = {"top": 16, "mid": 16, "end": 13}[part]
    back, front = Spr(T), Spr(T)

    def stem(c, vx, amp, ph, end, w, col):
        pts = [(vx + amp * K.sin(2 * math.pi * y / 16 + ph), y) for y in range(-1, end + 1)]
        for a, b in zip(pts, pts[1:]):
            c.put(c.limb([a, b], w), col)
        return lambda y: vx + amp * K.sin(2 * math.pi * y / 16 + ph)
    f2 = stem(back, 12, 0.9, 2.2, 16 if part != "end" else 8, 0.6, KELP[1])
    for y, d in ((2, -1), (9, 1)) if part != "end" else ((2, -1),):
        leaf = back.limb([(f2(y), y), (f2(y) + d * 2.4, y + 4)], 1.0, 0.5)
        back.put(leaf, KELP[2])
    f1 = stem(front, 6, 1.2, 0.0, y1 - (3 if part == "end" else 0), 0.9, KELP[2])
    spots = {"top": ((3, 1), (7, -1), (11, 1)), "mid": ((1, -1), (6, 1), (11, -1)), "end": ((1, 1), (5, -1))}[part]
    for y, d in spots:
        x = f1(y)
        leaf = front.blob([(x, y - 0.8), (x + d * 3.2, y + 0.6), (x + d * 4.4, y + 4), (x + d * 1.8, y + 3), (x, y + 1.4)])
        front.put(leaf, KELP[3])
        front.put(leaf & ~R.shift(leaf, 0, 1), KELP[4])
        front.put(front.ell(x + d * 0.6, y + 0.4, 1.0, 1.0), KELP[4])
    if part == "end":
        m = front.blob([(4, 9), (7, 8.4), (8, 11), (6, 15), (4.4, 12.6)])
        front.put(m, KELP[3])
        front.put(m & ~R.shift(m, -1, 0), KELP[4])
    s.over(back)
    s.over(front)
    if part == "top":                           # the holdfast grips the rock
        s.put(s.blob([(2, -2), (14, -2), (13, 1.6), (8, 2.4), (3, 2)]), KELP[1])
        s.put(s.rect(5, 0, 9, 0), KELP[2])
    return s.rgba


def rocks(k):
    s = Spr(T)
    if k == 1:                                  # a scallop leaning on a small cockle
        fan = s.blob([(1, 9), (3, 6.4), (6.4, 5.2), (9.8, 6.6), (11.4, 9.4), (8.6, 14), (7.6, 16.4), (5, 16.4), (3.6, 14)])
        s.solid(fan, SALT, tones=(1, 2, 3, 4), outline=OUT, radius=5)
        for b in ((3, 9), (6, 7), (9, 9)):
            s.put(s.line((6, 14), b) & fan, CORAL[4])
        m = s.blob([(10, 14), (12, 12), (14.6, 12.6), (15.2, 15), (14, 16.6), (10.6, 16.6)])
        s.solid(m, CORAL, tones=(2, 3, 4), outline=OUT)
    else:                                       # a whelk on its side
        body = s.blob([(1, 12), (3, 8.4), (7, 7.8), (11, 10.4), (14.8, 14.4), (14, 15.8), (8, 16.4), (3, 16)])
        s.solid(body, SALT, tones=(1, 2, 3, 4), outline=OUT, radius=5)
        for a, b in (((8, 8), (7, 15)), ((11, 11), (10, 15))):
            s.put(s.line(a, b) & body, SALT[1])
        mouth = s.blob([(2, 12), (4, 10), (6, 11.6), (5, 15), (3, 14.6)])
        s.put(mouth, CORAL[1])
        s.put(mouth & ~R.shift(mouth, -1, 0), CORAL[3])
    return s.rgba


def lantern():
    """A glass net-float with a drowned light inside, hung in its cord."""
    s = Spr(T)
    s.put(s.rect(7, 0, 7, 3), ROPE[2])
    s.put(s.rect(8, 0, 8, 3), ROPE[3])
    ball = s.ell(8, 9.2, 5.2, 5.0)
    s.solid(ball, GLASS, tones=(1, 2, 3), outline=OUT, radius=5)
    s.put(s.blob([(4.6, 11), (6, 7), (8.6, 5.4), (11.2, 8), (11.4, 11), (8, 13.4)]), LIGHT[2])
    s.put(s.blob([(5.8, 11), (7, 8), (8.8, 6.4), (10.2, 9), (10.2, 11.4), (8, 12.6)]), LIGHT[3])
    s.put(s.blob([(6.8, 11), (8.2, 8), (9.4, 10.6), (8.2, 12.2)]), LIGHT[4])
    s.put(s.rect(7, 10, 8, 11), LIGHT[5])
    s.put(s.line((5, 5), (4, 8), (5, 12), (7, 14)) & ball, ROPE[2])
    s.put(s.line((10, 5), (12, 8), (11, 12), (9, 14)) & ball, ROPE[3])
    s.put(s.rect(10, 6, 11, 6), GLASS[5])
    s.stamp(["KqrsK", "KpqrK"], 5, 3, {"K": OUT, "p": ROPE[1], "q": ROPE[2], "r": ROPE[3], "s": ROPE[4]})
    s.stamp(["qr", "p."], 7, 14, PK)
    return s.rgba


def anemones():
    """Two glowing anemones: a fluted red stalk under a crown of lit tentacles."""
    s = Spr(T)
    for cx, top, w, arms in ((11.8, 12, 1.4, ((-2.4, -2.6), (0, -4), (2.6, -2.6))),
                             (5.0, 9, 2.0, ((-4, -2.6), (-2.2, -6), (1.4, -7), (4, -3.6)))):
        crown = R.empty(T, T)
        for dx, dy in arms:
            crown |= s.limb([(cx + dx * 0.3, top), (cx + dx * 0.9, top + dy * 0.5), (cx + dx, top + dy)], 0.75, 0.6)
        stalk = s.blob([(cx - w, top - 0.6), (cx + w, top - 0.6), (cx + w * 0.8, 13), (cx + w * 1.3, 16.8), (cx - w * 1.3, 16.8),
                        (cx - w * 0.8, 13)])
        s.put(R.dilate(crown | stalk) & ~crown & ~stalk, OUT)
        s.put(crown, LIGHT[3])
        s.put(crown & s.rect(0, 0, 15, int(top - 3)), LIGHT[4])
        s.solid(stalk, CORAL, tones=(1, 2, 3, 4), outline=None, radius=2)
        s.put(s.rect(int(cx - w), int(top - 1), int(cx + w - 0.5), int(top - 1)), LIGHT[2])
    return s.rgba


def crystal():
    """Halite: a stack of cubic salt crystals, each cube a lit top, a front and a shaded left."""
    s = Spr(T)
    pink = K.ramp("5a3444", "946a68", "c89c88", "e8c8ac", "fbe8d0", "ffffff")
    for x, y, a in ((7, 3, 6), (2, 8, 5), (10, 10, 5), (5, 12, 5)):
        m = s.rect(x, y, x + a - 1, 15)
        s.put(R.dilate(m) & ~m, pink[0])
        s.put(m, pink[3])
        s.put(s.rect(x, y, x + 1, 15), pink[2])
        s.put(s.rect(x + a - 1, y + 2, x + a - 1, 15), pink[4])
        s.put(s.rect(x, y, x + a - 1, y + 1), pink[5])
        s.put(s.rect(x, y + 1, x + 1, y + 1), pink[4])
    a = s.alpha
    s.put(a & ~R.erode(a | s.rect(0, 15, 15, 15)) & (s.rgba[..., 0] == pink[0][0]), OUT)
    return s.rgba


def netting(s, m, col, dark, step=5):
    """Diamond mesh inside a mask, with a drop shadow so it stays readable on any ground."""
    yy, xx = np.indices(m.shape)
    mesh = m & (((xx + yy) % step == 0) | ((xx - yy) % step == 0))
    s.put(R.shift(mesh, 0, 1) & ~mesh & m, dark)
    s.put(mesh, col)
    return mesh


def roots():
    """A rag of fishing net hung from the ceiling, two corks still on it."""
    s = Spr(T)
    rag = s.poly([(0.6, 0), (15.4, 0), (14.6, 6), (12, 9), (9.6, 14.6), (7, 12), (5.4, 13.4), (2.6, 7.6)])
    netting(s, rag, ROPE[2], hx("120b12"))
    rim = rag & ~R.erode(rag | s.rect(0, 0, 15, 0))
    s.put(rim, ROPE[3])
    s.put(s.rect(1, 0, 14, 0), ROPE[1])
    for x, y in ((3, 6), (10, 11)):
        m = s.ell(x, y, 1.9, 1.7)
        s.solid(m, CLAY, tones=(2, 3, 4), outline=OUT, radius=2)
    return s.rgba


def skull():
    """The skull of a big fish, jaw dropped."""
    s = Spr(T)
    jaw = s.blob([(3, 12), (8, 13.6), (13.6, 13.2), (14, 15), (9, 16.6), (3, 16)])
    s.solid(jaw, SALT, tones=(1, 2, 3), outline=OUT, bias=-0.1)
    head = s.blob([(0.8, 9), (3, 5.4), (7, 4.4), (11, 7), (14.8, 10), (14.6, 11.8), (9, 12), (6, 13.2), (2, 12.6)])
    s.solid(head, SALT, tones=(1, 2, 3, 4), outline=OUT, radius=5)
    s.put(s.ell(6.4, 9, 2.0, 1.9), OUT)
    s.put(s.rect(6, 9, 7, 9), LIGHT[1])
    s.put(s.line((1, 8), (3, 10), (3, 12)) & head, SALT[1])
    for x in (9, 11, 13):
        s.put(s.rect(x, 12, x, 13), SALT[4])
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                                  # a corked bottle in a coil of rope
        coil = s.blob([(1, 14), (4, 12), (9, 12.2), (11, 14.4), (9, 16.6), (2, 16.6)])
        s.solid(coil, ROPE, tones=(1, 2, 3, 4), outline=OUT, radius=2)
        s.put(s.line((3, 14), (8, 14)), ROPE[0])
        m = s.poly([(6, 11.6), (10.4, 9), (12.4, 9.2), (14.6, 8), (15.4, 9.4), (13.4, 10.8), (12.6, 12.6), (8, 15)])
        s.solid(m, GLASS, tones=(2, 3, 4), outline=OUT, radius=3)
        s.put(s.rect(14, 8, 14, 9), CLAY[3])
    else:                                       # two sprung planks
        for pts, b in (([(2, 15), (11, 9.4), (13.6, 11), (5, 16.8), (2, 16.8)], -0.1), ([(0.6, 13.4), (10, 13), (12, 14.4), (11.4, 16.8), (0.6, 16.8)], 0.0)):
            m = s.poly(pts)
            s.solid(m, TAR, tones=(1, 2, 3, 4), outline=OUT, radius=2, bias=b)
        s.stamp(["hg"], 3, 14, PK)
    return s.rgba


def decor(name):
    head, _, tail = name.partition("_")
    f = {"grass": grass, "rocks": rocks, "debris": debris}
    if head in f:
        return f[head](int(tail))
    if head == "vine":
        return vine(tail)
    return {"lantern": lantern, "mushrooms": anemones, "crystal": crystal, "roots": roots, "skull": skull}[head]()


# ---------------------------------------------------------------------------
# Detail tiles
# ---------------------------------------------------------------------------

def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*DETAIL["shade"][:3], (0, 56, 104, 150)[level])
    return out


def backwall(level):
    """Sea-worn stone behind open air: three old tide lines. Level 2 is the same wall, fading."""
    s = Spr(T)
    s.rgba[...] = DETAIL["back"]
    for y0, a, ph, c in ((3, 1.0, 0.3, "seam"), (4, 1.0, 0.3, "accent"), (11, 1.4, 2.4, "seam")):
        for x in range(T):
            s.put(s.px((x, y0 + round(a * K.sin(2 * math.pi * x / T + ph)))), DETAIL[c])
    s.put(s.blob([(3, 7), (8, 6), (12, 7.4), (8, 9), (4, 8.6)]), DETAIL["accent"])
    if level == 2:
        s.rgba[..., 3] = 130
    return s.rgba


def foreground(k):
    """In front of the characters: a dark frame, two tones below the other plants."""
    s = Spr(T)
    dark, mid = [KELP[0], KELP[0], KELP[1]], [KELP[0], KELP[1], KELP[2]]
    if k == 1:
        for a in ((3, 7, -2), (12, 6, 2)):
            _blade(s, *a, dark, 1.7)
        for a in ((6, 9, -0.8), (9.4, 7, 1.6)):
            _blade(s, *a, mid, 1.7)
    else:                                       # a net float half sunk in the crust
        s.solid(s.ell(6, 15, 4.2, 4.0), GLASS, tones=(0, 1, 2), outline=OUT, radius=4)
        s.put(s.line((4, 11), (6, 15)) | s.line((9, 12), (6, 15)), ROPE[1])
        for a in ((11.6, 6, 1.4), (13.6, 4, 1)):
            _blade(s, *a, dark, 1.6)
    return s.rgba


BURIED = K.ramp("2c101b", "4a2a30", "644440", "80604e", "9c7c60", "b89a78")
BURIED_V = K.ramp("2c101b", "2c3638", "3c4e4a", "52695e", "6c8674", "8aa28a")


def inlay(which):
    n = 32 if which in ("a", "b") else 16
    s = Spr(n)
    rim = BURIED[0]
    if which == "a":            # a ship's wheel, one felloe lost to the rock
        spokes = R.empty(n, n)
        for i in range(8):
            if i == 1:
                continue
            a = math.radians(i * 45 + 14)
            c, d = K.cos(a), K.sin(a)
            spokes |= s.limb([(15.5 + 3 * c, 15.5 + 3 * d), (15.5 + 14 * c, 15.5 + 14 * d)], 1.3, 1.1)
        s.solid(spokes, BURIED, tones=(1, 2, 3), outline=rim, radius=1.5)
        ring = s.ell(15.5, 15.5, 11.2, 11.2) & ~s.ell(15.5, 15.5, 7.8, 7.8) & ~s.poly([(17, 18), (32, 21), (28, 32), (20, 32)])
        s.solid(ring, BURIED, tones=(1, 2, 3, 4), outline=rim, radius=2)
        s.solid(s.ell(15.5, 15.5, 3.6, 3.6), BRASS, tones=(1, 1, 2), outline=rim)
    elif which == "b":          # an anchor
        ring = s.ell(16, 5.4, 4.0, 3.8) & ~s.ell(16, 5.4, 1.9, 1.8)
        shank = s.limb([(16, 8), (16, 27)], 1.8, 2.1)
        stock = s.limb([(7.6, 11.6), (24.4, 10.6)], 1.7)
        arms = s.limb(K.spline([(4.6, 18), (7.4, 25), (16, 28.4), (24.6, 25), (27.4, 18)], closed=False), 1.7)
        flukes = s.poly([(1.2, 21.4), (4.6, 14), (9.8, 20)]) | s.poly([(30.8, 21.4), (27.4, 14), (22.2, 20)])
        s.solid(ring | shank | stock | arms | flukes, BURIED_V, tones=(1, 2, 3, 4), outline=rim, radius=2.5)
    elif which == "c":          # an ammonite
        m = s.blob([(2, 9), (3, 4.4), (8, 2.2), (13, 4), (14.4, 8.4), (12, 13), (7, 14.2), (3, 12.6)])
        s.solid(m, BURIED, tones=(1, 2, 3, 4), outline=rim, radius=4)
        coil = [(13, 7), (11, 11.4), (7, 12), (4.6, 8.6), (6.6, 5.4), (10, 6.2), (10, 9), (7.6, 9)]
        q = [(int(x), int(y)) for x, y in K.spline(coil, closed=False, steps=5)]
        s.put(s.line(*q) & m, BURIED[1])
    else:                       # an amphora
        m = s.blob([(3, 12.6), (3.4, 8), (7, 5), (10.4, 4.6), (13, 2.2), (14.4, 3.8), (12, 6.6), (11.4, 10), (8, 13.4)])
        s.solid(m, BURIED, tones=(1, 2, 3, 4), outline=rim, radius=4)
        s.put(s.line((5, 7), (10, 12)) & m, BURIED[1])
        s.put(s.line((11, 5), (13, 6)) & m, BURIED[1])
    return s.rgba


def _nb(**air):
    base = {k: True for k in ("n", "s", "e", "w", "ne", "nw", "se", "sw")}
    base.update(air)
    if not base["n"]:
        base["ne"] = base["nw"] = False
    if not base["s"]:
        base["se"] = base["sw"] = False
    if not base["e"]:
        base["ne"] = base["se"] = False
    if not base["w"]:
        base["nw"] = base["sw"] = False
    return base


# The appended row: more of each edge and of the plain fill, picked at random by the game.
EXTRA_TERRAIN = [
    ("t_alt1", (0, 8), _nb(n=False), 1, "top edge variant: a long drip"),
    ("t_alt2", (1, 8), _nb(n=False), 2, "top edge variant"),
    ("t_alt3", (2, 8), _nb(n=False), 3, "top edge variant: a long drip, barnacles"),
    ("b_alt1", (3, 8), _nb(s=False), 1, "bottom edge variant"),
    ("l_alt1", (4, 8), _nb(w=False), 1, "left wall variant"),
    ("r_alt1", (5, 8), _nb(e=False), 1, "right wall variant"),
    ("c_alt9", (6, 8), _nb(), 9, "centre fill variant: pale lens"),
    ("c_alt10", (7, 8), _nb(), 10, "centre fill variant: dissolved pits"),
]


def detail(name):
    """A detail tile: shade_N, backwall_N, fg_N, inlay_c / _d, or inlay_a_XY / _b_XY (a quarter of a 32 px picture)."""
    kind, _, rest = name.partition("_")
    if kind != "inlay":
        return {"shade": shade, "backwall": backwall, "fg": foreground}[kind](int(rest))
    big = inlay(rest[0])
    if rest[0] in ("a", "b"):
        dx, dy = int(rest[-2]), int(rest[-1])
        return big[dy * T:(dy + 1) * T, dx * T:(dx + 1) * T]
    return big


def _tile(t):
    """One cell of the sheet by its manifest entry (names and neighbours: tiles.py)."""
    import tiles
    kind, name = t["kind"], t["name"]
    if kind == "terrain":
        nb, variant = next((nb, var) for n, _, nb, var, _ in tiles.TERRAIN + EXTRA_TERRAIN if n == name)
        return terrain(nb, variant)
    if kind == "one_way_platform":
        return platform(next(k for n, _, k in tiles.PLATFORMS if n == name))
    return detail(name) if kind == "detail" else decor(name)


TILES = {"tide": _tile}
