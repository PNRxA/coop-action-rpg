"""Terrain tilesets (16x16), one per biome, identical atlas layout + JSON schema.

Each terrain tile is rendered from its 3x3 solid-neighbourhood on top of a
16-px-periodic base texture. Centre-fill variants share an identical 4-px edge
band (so any of them can sit next to any tile) and differ only in their
interior, which breaks up visible repetition when the TileSet picks them at random.
"""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
import tide_tiles
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

T = 16
COLS = 8
ROWS = 8

BIOMES = {
    "ruins": dict(
        name="Mossy Ruins", file="ruins_tiles", material="earth",
        earth=(EARTH_D, hx("3c2a33"), EARTH_L), stone=ramp(EARTH_D, hx("3a3040"), hx("4a4258"), hx("5c5470"), STONE_L),
        cover=(LEAF, LIME, MOSS), outline=INK, rim=(EARTH_D, hx("5a4044")),
        relic=ramp(MAUVE, MAUVE, LILAC, MIST, MIST), glow=AMBER, brick=ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST),
        plank=ramp(WOOD_D, WOOD, WOOD_L, hx("c99064"), CREAM), plank_moss=LIME,
        fleck=(MOSS, LEAF)),
    "crystal": dict(
        name="Crystal Caverns", file="crystal_tiles", material="facets",
        earth=(hx("141a33"), hx("1e2648"), hx("2d3a66")), stone=ramp(hx("141a33"), hx("263266"), hx("33427a"), hx("4a5c96"), hx("6f86bc")),
        cover=(hx("4fb8d8"), hx("aef2ff"), hx("2a6f9a")), outline=hx("0c0f20"), rim=(hx("141a33"), hx("3a4a80")),
        relic=ramp(hx("6a4aa8"), hx("8a5ac8"), hx("c47ae8"), hx("f0b8ff"), WHITE), glow=hx("ff7ad8"),
        brick=ramp(hx("1e2648"), hx("33427a"), hx("4f63a0"), hx("7f98c8"), hx("b5cdea")),
        plank=ramp(hx("223064"), hx("5070b0"), hx("88a8e0"), hx("c4dcff"), WHITE), plank_moss=hx("aef2ff"),
        fleck=(hx("2a6f9a"), hx("4fb8d8"))),
    # Cinderworks: an abandoned foundry - soot-black iron, brass edging, ember glints.
    "foundry": dict(
        name="Cinderworks", file="foundry_tiles", material="brick",
        earth=(hx("170f13"), hx("241a1e"), hx("3a2a2a")),
        stone=ramp(hx("170f13"), hx("3a2a2c"), hx("54403a"), hx("74584a"), hx("9a7458")),
        cover=(GOLD, hx("f2d48a"), hx("6a4a26")), outline=hx("0d080b"), rim=(hx("170f13"), hx("4a3230")),
        lip="plate", rivet=hx("fff2c0"), slag=hx("c4502a"),
        relic=ramp(EMBER_D, RUST, RED, ORANGE, AMBER), glow=ORANGE,
        brick=ramp(hx("241c24"), STEEL_D, hx("59607a"), STEEL, STEEL_L),
        # brass grating: warm and bright against the cool backdrop
        plank=ramp(hx("2a1c18"), GOLD_D, hx("b08a48"), GOLD_L, CREAM), plank_moss=ORANGE,
        fleck=(RUST, ORANGE)),
    # The Galewell: pale wind-carved sandstone and bone, cold teal, rose prayer-cloth.
    "gale": dict(
        name="The Galewell", file="gale_tiles", material="wind",
        earth=(hx("3a3c4a"), hx("6a6c78"), hx("9a9aa2")),
        stone=ramp(hx("2c2e3a"), hx("5c5e6c"), hx("8a8c96"), hx("b8b8bc"), hx("e4e0d8")),
        cover=(hx("c8d8d0"), hx("eef6f0"), hx("7a9a96")), outline=hx("181a24"), rim=(hx("2c2e3a"), hx("7a7c88")),
        relic=ramp(hx("4a2433"), hx("8a3c52"), hx("c06478"), hx("e8a0ae"), hx("ffd8dc")), glow=AQUA,
        brick=ramp(hx("3a3c4a"), hx("6a6c78"), hx("9aa0a8"), hx("ccd0d0"), WHITE),
        # rope-and-slat bridges: weathered grey wood, rose bindings
        plank=ramp(hx("2e2a2c"), hx("5e5652"), hx("8e8276"), hx("bcae9c"), hx("e8dcc8")), plank_moss=hx("c06478"),
        fleck=(hx("7a9a96"), AQUA)),
    # The Slackwater: coral limestone under salt crust (drawn by tide_tiles.py).
    "tide": tide_tiles.BIOME,
}

# Interior-detail colours per biome: shade (dither ink), back wall base / seam / accent.
DETAIL = {
    "ruins": dict(shade=hx("1d1520"), back=hx("2b2239"), seam=hx("221a2e"), accent=hx("3a3050"),
                  fg=ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)),
    "crystal": dict(shade=hx("0b0f22"), back=hx("121a3a"), seam=hx("0d1430"), accent=hx("1d2a5a"),
                    fg=ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)),
    # Foundry back wall: cool slate iron like the backdrop, so the warm rock and brass edges
    # stand out in front of it (hot accents against cool darks).
    "foundry": dict(shade=hx("0d080b"), back=hx("1a1b2c"), seam=hx("111220"), accent=hx("2a2c42"),
                    fg=ramp(hx("241c24"), STEEL_D, STEEL, STEEL_L, WHITE)),
    # Galewell back wall: deep slate-blue (the cold sky-glow of the chasm) so the pale rock
    # stands out by value.
    "gale": dict(shade=hx("14161f"), back=hx("1c2230"), seam=hx("151a26"), accent=hx("2a3346"),
                 fg=ramp(hx("3a4a48"), hx("6a8a84"), hx("a0c0b8"), hx("d0e8e0"), WHITE)),
    "tide": tide_tiles.DETAIL,
}


def _band(x, y):
    """distance from pixel (x,y) to the nearest tile edge"""
    return min(x, y, T - 1 - x, T - 1 - y)


def _material(B):
    """The 16-periodic base material of a biome's rock (no speckle noise: big, readable
    structure that survives the darkening of the interior-detail pass and the lighting)."""
    ed, em, el = B["earth"]
    S = B["stone"]
    kind = B.get("material", "earth")
    p = Painter(48, 48)
    p.rgba[...] = em
    X, Y = np.meshgrid(np.arange(48), np.arange(48))
    if kind == "earth":
        # Packed earth in strata: two wavy darker seams per tile with a lit lip above each,
        # a few edge-straddling stones (centred on edges/corners so they wrap seamlessly).
        for base_y, amp, ph in ((4.0, 1.0, 0.0), (11.0, 1.2, 1.9)):
            yy = base_y + amp * np.sin(2 * math.pi * (X % 16) / 16.0 + ph)
            seam = np.abs((Y % 16) - yy) < 0.5
            p.rgba[seam] = ed
            lip = np.abs((Y % 16) - (yy - 1.0)) < 0.5
            p.rgba[lip & (((X // 3) % 3) != 0)] = el
        edge_stones = [(0.0, 0.0, 1.8, 1.3)]
        for ox in (-16, 0, 16, 32):
            for oy in (-16, 0, 16, 32):
                for sx, sy, rx, ry in edge_stones:
                    m = p.ell(sx + ox + 16, sy + oy + 16, rx, ry)
                    p.seg(m, S, top=1, bottom=1, back=1, outline_color=ed)
    elif kind == "facets":
        # Faceted crystal rock: planes split by diagonal fractures, each plane a flat value.
        # Cracked crystal rock: a toroidal Voronoi of a few facets (irregular inside a tile,
        # seamless across tiles), each facet one flat value, cracks dark, upper-left edges lit.
        u = (X % 16).astype(float) + 0.5
        v = (Y % 16).astype(float) + 0.5
        pts = [(3.0, 3.5), (11.5, 2.0), (7.5, 9.0), (14.5, 11.5), (2.5, 13.5)]
        vals = [el, em, S[2], em, el]
        best = np.full(u.shape, 1e9)
        second = np.full(u.shape, 1e9)
        idx = np.zeros(u.shape, int)
        for k, (px_, py_) in enumerate(pts):
            dx = np.abs(u - px_)
            dx = np.minimum(dx, 16 - dx)
            dy = np.abs(v - py_)
            dy = np.minimum(dy, 16 - dy)
            d = np.hypot(dx, dy * 1.2)
            closer = d < best
            second = np.where(closer, best, np.minimum(second, d))
            idx = np.where(closer, k, idx)
            best = np.where(closer, d, best)
        for k, c in enumerate(vals):
            p.rgba[idx == k] = c
        crack = (second - best) < 0.9
        p.rgba[crack] = ed
        lit = ~crack & np.roll(crack, 1, axis=0) & np.roll(crack, 1, axis=1)
        p.rgba[lit] = S[4]
    elif kind == "wind":
        # Wind-carved strata: thin flowing bands (sweeping left to right), a lit lip above
        # each darker seam, and a few scoured hollows straddling the tile edges.
        # Sandstone layers: broad bands of alternating value whose boundaries undulate,
        # a thin dark seam only under the paler bands.
        yy = (Y % 16) + 1.4 * np.sin(2 * math.pi * (X % 16) / 16.0) + 0.6 * np.sin(4 * math.pi * (X % 16) / 16.0 + 1.0)
        band = np.floor(yy / 4.0).astype(int) % 4
        tones = [em, el, em, S[2]]
        for k, c in enumerate(tones):
            p.rgba[band == k] = c
        under = (band == 2) & (np.roll(band, 1, axis=0) == 1)
        p.rgba[under] = ed
        # wind scour: short streaks across the bands, on a diagonal (wraps per tile)
        u = (X % 16)
        v = (Y % 16)
        scour = ((u * 3 + v * 7) % 16 == 0) & ((v % 5) == 2)
        p.rgba[scour] = S[3]
    else:
        # Soot brick masonry: two 8-px courses per tile, joints offset by half a brick.
        u = (X % 16)
        v = (Y % 16)
        course = v // 8
        joint_x = np.where(course == 0, 0, 8)
        mortar = (v % 8 == 0) | (u == joint_x)
        p.rgba[...] = em
        p.rgba[(v % 8 == 1) & ~mortar] = el            # lit top row of each brick
        p.rgba[(v % 8 == 7) & ~mortar] = S[2]           # shaded bottom row
        # one brick of each course slightly hotter / sootier for variety
        hot = (course == 0) & (u >= 1) & (u <= 7)
        p.rgba[hot & (v % 8 >= 2) & (v % 8 <= 6)] = S[3]
        p.rgba[mortar] = ed
        p.rgba[(v % 8 == 0) & (u % 8 == 4)] = S[2]      # mortar chips
    return p


def base_texture(variant=0, B=None):
    B = B or BIOMES["ruins"]
    ed, em, el = B["earth"]
    p = _material(B)
    out = p.rgba[16:32, 16:32].copy()
    q = Painter(16, 16)
    q.rgba = out
    S = B["stone"]
    # interior features (kept inside [4, 11] incl. outline so edge bands stay identical)
    if variant == 0:
        q.seg(q.ell(6.5, 6.5, 2.6, 1.9), S, outline_color=ed)
        q.seg(q.ell(10.5, 10.5, 1.4, 1.1), S, outline_color=ed)
    elif variant == 3:
        q.seg(q.ell(9.5, 6.0, 1.8, 1.4), S, outline_color=ed)
        q.seg(q.ell(5.5, 10.5, 1.6, 1.2), S, outline_color=ed)
    elif variant == 1:      # buried ruin brick
        brick = q.rect(5, 5, 10, 10)
        q.seg(brick, B["brick"], outline_color=ed)
        q.put(q.line((5, 7), (10, 7)) | q.line((7, 5), (7, 7)) | q.line((8, 8), (8, 10)), S[2])
    elif variant == 2:      # buried relic bone / crystal shard
        bone = q.cap((6.0, 9.5), (9.5, 7.0), 0.7) | q.ell(5.7, 9.8, 1.0, 1.0) | q.ell(9.8, 6.7, 1.0, 1.0)
        q.seg(bone, B["relic"], outline_color=ed)
        q.put(q.px(10, 10), B["glow"])
    elif variant == 4:      # plain darker patch (large-scale value variation)
        for y in range(4, 12):
            for x in range(4, 12):
                d = math.hypot(x - 7.5, y - 7.5)
                if d < 3.2 and (x + y) % 2 == 0:
                    q.rgba[y, x] = ed
    elif variant == 5:      # root / vein fragment
        pts = [(4.5, 6.0), (7.0, 7.5), (9.0, 7.0), (11.0, 9.0)]
        m = np.zeros((16, 16), bool)
        for a, b in zip(pts, pts[1:]):
            m |= q.cap(a, b, 0.6)
        m |= q.cap((7.0, 7.5), (7.5, 10.5), 0.5)
        q.put(R.dilate(m) & ~m & q.rect(4, 4, 11, 11), ed)
        q.put(m, B["fleck"][0])
        q.put(m & ~R.shift(m, 0, 1), B["fleck"][1])
    elif variant == 6:      # large flat slab
        slab = q.poly([(4.5, 6.0), (11.5, 5.0), (11.5, 10.5), (5.0, 11.0)])
        q.seg(slab, S, outline_color=ed, details=[(q.line((6, 8), (10, 7)), 2)])
    elif variant == 7:      # pebble cluster
        for (x, y, r) in ((6, 6, 1.3), (9.5, 7.5, 1.6), (6.5, 10, 1.1), (10, 10.5, 1.0)):
            q.seg(q.ell(x, y, r, r * 0.8), S, outline_color=ed)
    elif variant == 8:      # glowing fleck (moss / mineral)
        for (x, y) in ((6, 7), (9, 6), (8, 9), (10, 10), (5, 10)):
            q.put(q.px(x, y), B["fleck"][1] if (x + y) % 2 else B["glow"])
            q.put(q.px(x + 1, y), B["fleck"][0])
    return q.rgba


def _h(x, k):
    return R.hash01(x, k, 5)


def terrain_tile(nb, variant=0, B=None):
    """nb: dict with keys n,s,e,w,ne,nw,se,sw -> True if solid."""
    B = B or BIOMES["ruins"]
    if B.get("material") == "coral":
        return tide_tiles.terrain(nb, variant)
    tex = base_texture(variant, B)
    out = tex.copy()
    cls = np.zeros((T, T), dtype=np.int8)   # 0 base, 1 shadow, 2 rim, 3 cover, 4 cover_hi, 5 outline, 9 empty
    N, S, E, W = not nb["n"], not nb["s"], not nb["e"], not nb["w"]

    def setc(y, x, c):
        if c > cls[y, x] and cls[y, x] != 9:
            cls[y, x] = c

    for y in range(T):
        for x in range(T):
            if N:
                plate = B.get("lip") == "plate"
                gl = 3 if plate else 3 + (1 if _h(x, 1) > 0.55 else 0) + (1 if _h(x, 2) > 0.85 else 0)
                if y == 0:
                    setc(y, x, 5)
                elif y == 1:
                    setc(y, x, 4 if _h(x, 3) > 0.35 else 3)
                elif y <= gl:
                    setc(y, x, 3)
                elif y == gl + 1:
                    setc(y, x, 1)
            if S:
                if y == T - 1:
                    setc(y, x, 5)
                elif y == T - 2:
                    setc(y, x, 1)
            if W:
                if x == 0:
                    setc(y, x, 5)
                elif x == 1:
                    setc(y, x, 2)
            if E:
                if x == T - 1:
                    setc(y, x, 5)
                elif x == T - 2:
                    setc(y, x, 1)

    def corner(sx, sy, grassy):
        for y in range(T):
            for x in range(T):
                lx = x if sx > 0 else T - 1 - x
                ly = y if sy > 0 else T - 1 - y
                s = lx + ly
                if s < 3:
                    cls[y, x] = 9
                elif s == 3 or (lx == 0 and ly <= 3) or (ly == 0 and lx <= 3):
                    if cls[y, x] != 9:
                        cls[y, x] = 5
                elif grassy and s <= 5 and ly >= 1 and lx >= 1:
                    cls[y, x] = max(cls[y, x], 3)
    if N and W:
        corner(1, 1, True)
    if N and E:
        corner(-1, 1, True)
    if S and W:
        corner(1, -1, False)
    if S and E:
        corner(-1, -1, False)
    if nb["n"] and nb["w"] and not nb["nw"]:
        cls[0, 0] = 5
        for y in range(1, 4):
            for x in range(0, 4 - y):
                cls[y, x] = max(cls[y, x], 3)
        cls[0, 1] = max(cls[0, 1], 2)
    if nb["n"] and nb["e"] and not nb["ne"]:
        cls[0, T - 1] = 5
        for y in range(1, 4):
            for x in range(0, 4 - y):
                cls[y, T - 1 - x] = max(cls[y, T - 1 - x], 3)
        cls[0, T - 2] = max(cls[0, T - 2], 1)
    if nb["s"] and nb["w"] and not nb["sw"]:
        cls[T - 1, 0] = 5
        cls[T - 1, 1] = max(cls[T - 1, 1], 1)
        cls[T - 2, 0] = max(cls[T - 2, 0], 2)
    if nb["s"] and nb["e"] and not nb["se"]:
        cls[T - 1, T - 1] = 5
        cls[T - 1, T - 2] = max(cls[T - 1, T - 2], 1)
        cls[T - 2, T - 1] = max(cls[T - 2, T - 1], 1)

    cov, cov_hi, cov_d = B["cover"]
    colmap = {1: B["rim"][0], 2: B["rim"][1], 3: cov, 4: cov_hi, 5: B["outline"]}
    for c, col in colmap.items():
        out[cls == c] = col
    for x in range(T):
        for y in range(1, T):
            if cls[y, x] == 3 and (y == T - 1 or cls[y + 1, x] in (0, 1, 2)):
                out[y, x] = cov_d
    if B.get("lip") == "plate" and N:
        # Brass edge plate: bright top row, body, a dark lower seam, rivets every 8 px, and
        # a few slag drips hanging under the plate.
        for x in range(T):
            if cls[1, x] in (3, 4):
                out[1, x] = cov_hi
            if cls[2, x] in (3, 4):
                out[2, x] = cov
            if cls[3, x] in (3, 4):
                out[3, x] = cov_d
            if x % 8 == 4 and cls[2, x] in (3, 4):
                out[2, x] = B["rivet"]
            if _h(x, 7) > 0.8 and cls[4, x] in (0, 1) and not (W and x < 2) and not (E and x > T - 3):
                out[4, x] = B["slag"]
                if _h(x, 8) > 0.5 and cls[5, x] in (0, 1):
                    out[5, x] = B["slag"]
    out[cls == 9] = 0
    return out


def neigh(**solid):
    base = {k: True for k in ("n", "s", "e", "w", "ne", "nw", "se", "sw")}
    base.update(solid)
    for d, (a, b) in {"ne": ("n", "e"), "nw": ("n", "w"), "se": ("s", "e"), "sw": ("s", "w")}.items():
        if d not in solid:
            base[d] = base[a] and base[b]
    return base


def platform(kind, B=None):
    """One-way platform (top 6 px of tile)."""
    B = B or BIOMES["ruins"]
    if B.get("material") == "coral":
        return tide_tiles.platform(kind)
    p = Painter(T, T)
    x0 = 1 if kind in ("left", "single") else 0
    x1 = 14 if kind in ("right", "single") else 15
    plank = p.rect(x0, 1, x1, 4)
    wr = B["plank"]
    p.seg(plank, wr, top=1, bottom=1, back=0, outline=True, outline_color=B["outline"])
    for sx in (5, 11):
        if x0 < sx < x1:
            p.put(p.line((sx, 2), (sx, 4)), wr[2])
            p.put(p.px(sx - 1, 2), wr[6])
    for x in range(x0, x1 + 1):
        if R.hash01(x, 9) > 0.6:
            p.put(p.px(x, 1), B["plank_moss"])
    if kind in ("left", "single"):
        p.put(p.line((2, 6), (2, 9)), wr[2])
        p.put(p.px(2, 10), wr[3])
    if kind in ("right", "single"):
        p.put(p.line((13, 6), (13, 9)), wr[2])
        p.put(p.px(13, 10), wr[3])
    if kind == "mid":
        p.put(p.line((7, 6), (7, 8)), wr[2])
    if kind in ("mid", "right"):
        p.rgba[1:5, 0] = p.rgba[1:5, 1]
        p.rgba[0, 0] = B["outline"]
        p.rgba[5, 0] = B["outline"]
    if kind in ("mid", "left"):
        p.rgba[1:5, 15] = p.rgba[1:5, 14]
        p.rgba[0, 15] = B["outline"]
        p.rgba[5, 15] = B["outline"]
    return p.rgba


def _vine(p, vr, y1, seed, leafy=True):
    for vx, ph in ((5, 0.0), (10, 1.7)):
        pts = [(vx + 1.2 * math.sin(y * 0.5 + ph), y) for y in range(0, y1)]
        m = np.zeros((T, T), dtype=bool)
        for a, b in zip(pts, pts[1:]):
            m |= p.cap(a, b, 0.6)
        p.seg(m, vr, top=0, bottom=0, back=1, front=1, outline=False)
        if leafy:
            for j, y in enumerate(range(1 + int(ph), y1, 5)):
                y = y + int(R.hash01(vx, j, 3 + seed) * 2)
                lx = vx + 1.2 * math.sin(y * 0.5 + ph)
                side = 1 if R.hash01(vx, j, seed) > 0.5 else -1
                leaf = p.ell(lx + side * 1.5, y + 0.5, 1.4, 0.8, side * 0.6)
                p.seg(leaf, vr, top=1, bottom=1, back=1, outline=False)


def foundry_decor(name):
    """Cinderworks decorations (same names as the other biomes, foundry art)."""
    p = Painter(T, T)
    IRON = ramp(hx("241c24"), STEEL_D, STEEL, STEEL_L, WHITE)
    SLAG = ramp(hx("170f13"), hx("3a2a2c"), hx("54403a"), hx("74584a"), hx("9a7458"))
    EMB = ramp(EMBER_D, RUST, RED, ORANGE, AMBER)
    BRASS = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
    if name.startswith("grass"):      # ash tufts with ember glints
        k = int(name[-1])
        for i, (x, r) in enumerate(((4, 2.4), (8.5, 3.0), (12, 2.0)) if k != 3 else ((7, 2.6), (11, 1.8))):
            p.seg(p.ell(x, 15.5, r, 1.6 + 0.3 * k) & p.rect(0, 0, 15, 15), SLAG, top=1, bottom=0, back=1)
            if (i + k) % 2 == 0:
                p.put(p.px(int(x), 14), ORANGE)
        if k == 3:
            p.seg(p.ell(8.5, 11.5, 1.4, 1.4), EMB, top=1, bottom=1, back=1, outline_color=EMBER_D)
            p.put(p.px(8, 11), CREAM)
    elif name.startswith("vine"):     # hanging chains
        part = name.split("_")[1]
        y1 = 16 if part != "end" else 10
        for vx in (5, 11):
            for y in range(0, y1, 3):
                p.put(p.rect(vx - 1, y, vx + 1, y + 1) & ~p.px(vx, y), IRON[4] if y % 6 else IRON[3])
                p.put(p.px(vx, y + 2), IRON[2])
        if part == "end":
            p.seg(p.poly([(9.5, 10), (12.5, 10), (12.5, 12.5), (11, 14), (9.5, 12.5)]), IRON)
            p.seg(p.rect(4, 10, 6, 12), IRON)
        if part == "top":
            p.put(p.rect(2, 0, 13, 0), IRON[2])
    elif name.startswith("rocks"):    # slag lumps with molten cracks
        if name.endswith("1"):
            m = p.ell(6.5, 13, 4.2, 2.8) & p.rect(0, 0, 15, 15)
            p.seg(m, SLAG)
            p.put(p.line((4, 13), (7, 12)) & m, ORANGE)
            p.seg(p.ell(12, 14, 2.4, 1.6), SLAG)
        else:
            shape = p.poly([(3, 15.5), (5, 10), (9, 8.5), (12, 11), (13, 15.5)])
            p.seg(shape, SLAG, top=1, back=1)
            p.put(p.line((6, 11), (8, 13)) & shape, RED)
            p.put(p.px(7, 12) & shape, AMBER)
    elif name == "lantern":           # caged furnace lamp
        p.put(p.line((8, 0), (8, 3)), IRON[2])
        glow = p.ell(8, 9, 6.5, 6.5) & ~p.ell(8, 9, 4.5, 4.5)
        p.rgba[glow] = (239, 141, 60, 52)
        p.seg(p.rect(5, 5, 11, 12), IRON)
        p.put(p.rect(6, 6, 10, 11), RED)
        p.put(p.rect(7, 7, 9, 10), ORANGE)
        p.put(p.rect(7, 8, 9, 9), AMBER)
        p.put(p.line((6, 6), (6, 11)) | p.line((10, 6), (10, 11)) | p.line((8, 6), (8, 11)), IRON[3])
        p.seg(p.rect(6, 3, 10, 4), BRASS)
    elif name == "mushrooms":         # bubbling slag puddle
        pool = p.ell(8, 15, 6.5, 2.2) & p.rect(0, 0, 15, 15)
        p.seg(pool, EMB, top=1, bottom=0, back=1, outline_color=hx("170f13"))
        for x, y in ((5, 14), (10, 14), (8, 15)):
            p.put(p.px(x, y), AMBER)
        p.seg(p.ell(6, 11.5, 1.2, 1.2), EMB, outline_color=EMBER_D)
        p.seg(p.ell(10.5, 10, 0.9, 0.9), EMB, outline_color=EMBER_D)
    elif name == "crystal":           # ember crystals
        for pts in ([(4, 15.5), (5, 9), (7, 6), (8, 15.5)], [(7, 15.5), (9.5, 4), (12, 15.5)],
                    [(11, 15.5), (13, 10), (14.5, 15.5)]):
            p.seg(p.poly(pts), EMB, top=1, bottom=0, back=1, front=1, outline_color=hx("170f13"))
        p.put(p.line((9, 7), (9, 12)), CREAM)
    elif name == "roots":             # dripping pipes from the ceiling
        for x, ln in ((4, 9), (10, 13)):
            p.seg(p.rect(x - 1.5, 0, x + 1.5, ln), IRON, top=0, bottom=1, back=1)
            p.seg(p.rect(x - 2.5, ln - 2, x + 2.5, ln), BRASS)
            p.put(p.px(x, ln + 2), ORANGE)
        p.seg(p.rect(13, 0, 14, 5), IRON)
    elif name == "skull":             # broken cog
        cog = p.ell(8, 12, 4.6, 4.6) | p.rect(7, 6, 9, 16) | p.rect(2, 11, 14, 13)
        cog &= ~p.ell(8, 12, 1.6, 1.6) & p.rect(0, 0, 15, 15) & ~p.poly([(10, 6), (15, 6), (15, 11)])
        p.seg(cog, BRASS, top=1, bottom=1, back=1)
        p.put(p.ell(3, 15, 2.2, 1.0) & p.rect(0, 14, 15, 15), ORANGE)
    elif name.startswith("debris"):   # scrap: bolts, plate, gear tooth
        if name.endswith("1"):
            p.seg(p.poly([(2, 15.5), (3, 12), (9, 11), (10, 15.5)]), IRON, top=1, back=1)
            p.put(p.px(4, 13) | p.px(8, 13), IRON[5])
            p.seg(p.rect(11, 13, 14, 15), BRASS)
        else:
            p.seg(p.ell(6, 14, 3, 2) & p.rect(0, 0, 15, 15), SLAG)
            p.seg(p.rect(9, 12, 10, 15), IRON)
            p.seg(p.rect(12, 14, 14, 15), IRON)
            p.put(p.px(5, 13), ORANGE)
    return p.rgba


def debris(name, biome):
    """Extra floor clutter for every biome (`debris_1`, `debris_2`)."""
    p = Painter(T, T)
    if biome == "crystal":
        CR = ramp(hx("33427a"), hx("4f63a0"), hx("7f98c8"), hx("b5cdea"), WHITE)
        PINK = ramp(hx("5a2a6a"), hx("9a3a9a"), hx("e05ac8"), hx("ff9ae8"), WHITE)
        if name.endswith("1"):      # shard pile
            for pts in ([(2, 15.5), (4, 12), (6, 15.5)], [(5, 15.5), (8, 11), (10, 15.5)],
                        [(9, 15.5), (11, 13), (13, 15.5)]):
                p.seg(p.poly(pts), CR, top=1, bottom=0, back=1)
        else:                       # a fallen pink crystal
            p.seg(p.poly([(3, 15.5), (12, 12), (13.5, 13.5), (5, 15.5)]), PINK, top=1, back=1)
            p.seg(p.ell(12, 15, 2, 1.2), CR)
    else:
        BR = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
        CL = ramp(EARTH_D, RUST, hx("b0583a"), hx("d07a4a"), CREAM)
        if name.endswith("1"):      # broken bricks
            p.seg(p.rect(2, 12, 7, 15), BR, top=1, back=1)
            p.seg(p.poly([(8, 15.5), (9, 13), (13, 12), (14, 15.5)]), BR, top=1, back=1)
            p.put(p.px(5, 12) | p.px(6, 12), LEAF)
        else:                       # pot shards
            p.seg(p.poly([(3, 15.5), (4, 12), (8, 11.5), (7, 15.5)]), CL, top=1, back=1)
            p.seg(p.poly([(9, 15.5), (11, 13), (13, 15.5)]), CL, top=1, back=1)
    return p.rgba


def gale_decor(name):
    """Galewell decorations (same names as the other biomes, wind-worn art)."""
    p = Painter(T, T)
    PALE = ramp(hx("3a3c4a"), hx("6a6c78"), hx("9a9aa2"), hx("cfd0d0"), hx("f2f0ea"))
    GRASS = ramp(hx("3a4a48"), hx("6a8a84"), hx("a0c0b8"), hx("d0e8e0"), WHITE)
    ROSE = ramp(hx("4a2433"), hx("8a3c52"), hx("c06478"), hx("e8a0ae"), hx("ffd8dc"))
    SAFF = ramp(hx("5a3a1a"), hx("a0702a"), hx("d8a43a"), hx("f0d080"), CREAM)
    TEALR = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
    ROPE = ramp(hx("2e2a2c"), hx("5e5652"), hx("8e8276"), hx("bcae9c"), hx("e8dcc8"))
    if name.startswith("grass"):      # wind-bent pale grass, all leaning the same way
        k = int(name[-1])
        blades = ((3, 6), (5, 8), (8, 5), (10, 7), (13, 5)) if k != 3 else ((6, 7), (9, 9), (11, 6))
        for x, hgt in blades:
            m = p.taper((x, 15.5), (x + 3.5, 15.5 - hgt), 1.1, 0.3)
            p.seg(m, GRASS, top=1, bottom=0, back=1, front=1, outline=False)
        if k == 3:
            p.put(p.px(12, 9) | p.px(13, 8), AQUA)
    elif name.startswith("vine"):     # prayer-flag strings hanging down
        part = name.split("_")[1]
        y1 = 16 if part != "end" else 11
        p.put(p.line((8, 0), (8, y1 - 1)), ROPE[3])
        for j, y in enumerate(range(2, y1, 5)):
            col = ROSE if (j + (1 if part == "mid" else 0)) % 2 == 0 else SAFF
            flag = p.poly([(8, y), (13, y + 1), (12, y + 2.5), (13, y + 4), (8, y + 3)])
            p.seg(flag, col, top=1, bottom=1, back=1, outline_color=hx("181a24"))
        if part == "top":
            p.put(p.rect(3, 0, 13, 0), ROPE[2])
    elif name.startswith("rocks"):    # wind-polished pebbles
        if name.endswith("1"):
            p.seg(p.ell(6, 13.5, 4.0, 2.4) & p.rect(0, 0, 15, 15), PALE)
            p.seg(p.ell(12, 14.5, 2.2, 1.4), PALE)
        else:
            p.seg(p.poly([(2, 15.5), (5, 11), (10, 10), (13, 12.5), (14, 15.5)]), PALE, top=1, back=1)
            p.put(p.line((5, 12), (11, 11)), PALE[5])
    elif name == "lantern":           # a wind-chime lantern (cold teal flame)
        p.put(p.line((8, 0), (8, 3)), ROPE[3])
        glow = p.ell(8, 9, 6.5, 6.5) & ~p.ell(8, 9, 4.5, 4.5)
        p.rgba[glow] = (143, 240, 224, 48)
        p.seg(p.poly([(5, 4), (11, 4), (12, 7), (4, 7)]), PALE)
        p.seg(p.rect(5, 7, 11, 11), PALE)
        p.put(p.rect(6, 8, 10, 10), TEAL)
        p.put(p.rect(7, 8, 9, 10), AQUA)
        p.put(p.px(8, 9), WHITE)
        for x in (5, 8, 11):        # chimes
            p.put(p.line((x, 12), (x, 14)), PALE[5])
    elif name == "mushrooms":         # rose lichen rosettes
        for x, y, r in ((5, 13.5, 2.4), (10, 14, 2.0), (12.5, 11.5, 1.4)):
            p.seg(p.ell(x, y, r, r * 0.7), ROSE, top=1, bottom=0, back=1, outline_color=hx("181a24"))
            p.put(p.px(x, y - 0.5), ROSE[6])
    elif name == "crystal":           # wind-glass: pale teal feather shards
        for pts in ([(4, 15.5), (6, 8), (8, 15.5)], [(7, 15.5), (11, 5), (12, 15.5)]):
            p.seg(p.poly(pts), TEALR, top=1, bottom=0, back=1, front=1, outline_color=hx("181a24"))
        p.put(p.line((10, 8), (10, 12)), WHITE)
    elif name == "roots":             # frayed rope ends hanging from the ceiling
        for x, ln in ((4, 10), (10, 13), (13, 6)):
            p.put(p.line((x, 0), (x, ln)), ROPE[4])
            p.put(p.line((x + 1, 0), (x + 1, ln - 1)), ROPE[2])
            p.put(p.px(x - 1, ln + 1) | p.px(x + 1, ln + 1), ROPE[3])
    elif name == "skull":             # a bleached bird skull
        sk = p.ell(7, 12, 3.6, 3.0) | p.poly([(9, 11), (15, 13), (9, 14)])
        p.seg(sk & p.rect(0, 0, 15, 15), PALE, top=1, bottom=1, back=1)
        p.put(p.px(6, 11), hx("181a24"))
    elif name.startswith("debris"):   # feathers and a coil of rope
        if name.endswith("1"):
            for x, y in ((4, 14), (10, 13)):
                f = p.taper((x, y + 1), (x + 4, y - 1), 1.2, 0.4)
                p.seg(f, PALE, top=1, back=1, outline=False)
                p.put(p.line((x, y + 1), (x + 4, y - 1)), PALE[2])
        else:
            coil = p.ell(8, 14, 5, 1.8) & ~p.ell(8, 14, 3, 0.8)
            p.seg(coil & p.rect(0, 0, 15, 15), ROPE, top=1, back=1)
    return p.rgba


def decor(name, biome="ruins"):
    if biome == "foundry":
        return foundry_decor(name)
    if biome == "gale":
        return gale_decor(name)
    if biome == "tide":
        return tide_tiles.decor(name)
    if name.startswith("debris"):
        return debris(name, biome)
    p = Painter(T, T)
    crystal = biome == "crystal"
    CR = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
    PINK = ramp(hx("5a2a6a"), hx("9a3a9a"), hx("e05ac8"), hx("ff9ae8"), WHITE)
    ICE = ramp(hx("33427a"), hx("4f63a0"), hx("7f98c8"), hx("b5cdea"), WHITE)
    if name.startswith("grass"):
        k = int(name[-1])
        rng = [(3, 6, 0), (6, 9, 1), (9, 5, 2), (12, 7, 3)] if k == 1 else \
              [(2, 4, 0), (5, 7, 1), (8, 10, 2), (11, 6, 3), (13, 4, 4)] if k == 2 else \
              [(6, 8, 0), (9, 6, 1)]
        for x, hgt, i in rng:
            lean = (R.hash01(x, k) - 0.5) * 3
            if crystal:
                m = p.poly([(x - 1.2, 15.5), (x + lean * 0.5, 15.5 - hgt), (x + 1.2, 15.5)])
                p.seg(m, CR, top=1, bottom=0, back=1, front=1)
            else:
                m = p.taper((x, 15.5), (x + lean, 15.5 - hgt), 1.2, 0.3)
                p.seg(m, ramp(MOSS_D, MOSS, LEAF, LIME, SPRING), top=1, bottom=0, back=1, front=1)
        if k == 3:
            fl = PINK if crystal else ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
            p.seg(p.ell(8.5, 6.5, 1.6, 1.6), fl, top=1, bottom=1, back=1)
    elif name.startswith("vine"):
        part = name.split("_")[1]
        y1 = 16 if part != "end" else 11
        if crystal:
            # hanging chains of glowing beads
            for vx in (5, 10):
                for y in range(0, y1, 2):
                    col = CYAN if (y // 2) % 3 else AQUA
                    p.put(p.px(vx + (1 if (y // 4) % 2 else 0), y), col)
                    p.put(p.px(vx + (1 if (y // 4) % 2 else 0), y + 1), TEAL)
            if part == "end":
                for vx in (5, 10):
                    p.seg(p.ell(vx + 0.5, 12.5, 1.4, 1.4), CR, top=1, bottom=1, back=1)
        else:
            _vine(p, ramp(MOSS_D, MOSS, LEAF, LIME, SPRING), y1, 0)
            if part == "end":
                p.put(p.px(5, 11) | p.px(10, 12), CYAN)
        if part == "top":
            p.put(p.rect(2, 0, 13, 0), TEAL_D if crystal else MOSS_D)
    elif name.startswith("rocks"):
        sr = ICE if crystal else ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
        if name.endswith("1"):
            p.seg(p.ell(6, 13, 4, 2.6) & p.rect(0, 0, 15, 15), sr)
            p.seg(p.ell(11.5, 14, 2.6, 1.8), sr)
        else:
            shape = p.poly([(3, 15.5), (5, 9), (8, 7.5), (10, 11), (12, 15.5)])
            p.seg(shape, sr, top=1, back=1)
            p.put(p.ell(6.5, 9.5, 1.6, 1.0) & shape, AQUA if crystal else LEAF)
            p.seg(p.ell(13, 14.5, 1.6, 1.2), sr)
    elif name == "lantern":
        if crystal:
            p.put(p.line((8, 0), (8, 4)), hx("3a4a80"))
            glow = p.ell(8, 9, 6.5, 6.5) & ~p.ell(8, 9, 4.5, 4.5)
            p.rgba[glow] = (143, 240, 224, 48)
            gem = p.poly([(8, 4.5), (11, 8.5), (8, 13.5), (5, 8.5)])
            p.seg(gem, CR, top=1, bottom=1, back=1, front=1)
            p.put(p.line((8, 6), (8, 11)), WHITE)
        else:
            p.put(p.line((8, 0), (8, 3)), STEEL_D)
            p.put(p.px(8, 1), STEEL)
            glow = p.ell(8, 9, 6.5, 6.5) & ~p.ell(8, 9, 4.5, 4.5)
            p.rgba[glow] = (245, 196, 90, 48)
            cage = p.rect(5, 6, 11, 12)
            p.seg(cage, ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM))
            p.put(p.rect(6, 7, 10, 11), AMBER)
            p.put(p.rect(7, 8, 9, 10), CREAM)
            p.put(p.px(8, 9), WHITE)
            p.put(p.line((8, 6), (8, 12)), GOLD_D)
            p.seg(p.rect(6, 4, 10, 5), ramp(STEEL_D, STEEL_D, STEEL, STEEL_L))
            p.seg(p.rect(7, 13, 9, 13), ramp(STEEL_D, STEEL_D, STEEL, STEEL_L))
    elif name == "mushrooms":
        cr = PINK if crystal else CR
        for x, hgt, r in ((5, 6, 2.6), (10, 4, 2.0), (12.5, 3, 1.4)):
            p.put(p.rect(x - 0.5, 15.5 - hgt, x + 0.5, 15), MIST)
            p.put(p.rect(x - 0.5, 15.5 - hgt, x - 0.5, 15), LILAC)
            cap = p.ell(x + 0.5, 15.5 - hgt, r, r * 0.7) & p.rect(0, 0, 15, int(15.5 - hgt))
            p.seg(cap, cr, top=1, bottom=0, back=1)
    elif name == "crystal":
        cr = PINK if crystal else CR
        for pts in ([(4, 15.5), (5, 8), (7, 5), (8, 15.5)], [(7, 15.5), (9.5, 3), (12, 15.5)],
                    [(11, 15.5), (13, 9), (14.5, 15.5)]):
            p.seg(p.poly(pts), cr, top=1, bottom=0, back=1, front=1)
        p.put(p.line((9, 6), (9, 12)), cr[5])
    elif name == "roots":
        if crystal:   # icicle stalactites
            for x, ln in ((3, 8), (7, 13), (11, 6), (13, 10)):
                m = p.poly([(x - 1.4, 0), (x + 1.4, 0), (x, ln)])
                p.seg(m, ICE, top=0, bottom=0, back=1, front=1)
        else:
            rr = ramp(EARTH_D, EARTH, EARTH_L, WOOD_L)
            for x, ln in ((3, 9), (7, 13), (11, 7), (13, 10)):
                pts = [(x + 0.8 * math.sin(y * 0.6 + x), y) for y in range(0, ln)]
                m = np.zeros((T, T), dtype=bool)
                for a, b in zip(pts, pts[1:]):
                    m |= p.cap(a, b, 0.55 if b[1] > ln * 0.6 else 0.8)
                p.seg(m, rr, top=0, bottom=0, back=1, outline=False)
    elif name == "skull":
        br = ICE if crystal else ramp(LILAC, MIST, BONE, WHITE, WHITE)
        p.seg(p.ell(8, 11, 4, 3.5) | p.rect(6, 12, 10, 15), br, top=1, bottom=1, back=1)
        p.put(p.rect(6, 11, 6, 12) | p.rect(9, 11, 10, 12), NIGHT)
        p.put(p.px(8, 15) | p.px(7, 14) | p.px(9, 14), PLUM)
        p.put(p.ell(4, 15, 2.5, 1.2) & p.rect(0, 14, 15, 15), CYAN if crystal else LEAF)
    return p.rgba


TERRAIN = [
    ("tl", (0, 0), neigh(n=False, w=False), 0, "outer corner top-left (cover on top)"),
    ("t", (1, 0), neigh(n=False), 0, "top edge"),
    ("tr", (2, 0), neigh(n=False, e=False), 0, "outer corner top-right"),
    ("l", (0, 1), neigh(w=False), 0, "left wall"),
    ("c", (1, 1), neigh(), 0, "centre fill"),
    ("r", (2, 1), neigh(e=False), 0, "right wall"),
    ("bl", (0, 2), neigh(s=False, w=False), 0, "outer corner bottom-left"),
    ("b", (1, 2), neigh(s=False), 0, "bottom edge (ceiling underside)"),
    ("br", (2, 2), neigh(s=False, e=False), 0, "outer corner bottom-right"),
    ("inner_tl", (3, 1), neigh(nw=False), 0, "inner corner: air at top-left diagonal"),
    ("inner_tr", (4, 1), neigh(ne=False), 0, "inner corner: air at top-right diagonal"),
    ("inner_bl", (3, 2), neigh(sw=False), 0, "inner corner: air at bottom-left diagonal"),
    ("inner_br", (4, 2), neigh(se=False), 0, "inner corner: air at bottom-right diagonal"),
    ("strip_l", (3, 0), neigh(n=False, s=False, w=False), 0, "1-tall ledge, left end"),
    ("strip_m", (4, 0), neigh(n=False, s=False), 0, "1-tall ledge, middle"),
    ("strip_r", (5, 0), neigh(n=False, s=False, e=False), 0, "1-tall ledge, right end"),
    ("single", (6, 0), neigh(n=False, s=False, e=False, w=False), 0, "isolated single block"),
    ("col_t", (7, 0), neigh(n=False, e=False, w=False), 0, "1-wide pillar top"),
    ("col_m", (7, 1), neigh(e=False, w=False), 0, "1-wide pillar middle"),
    ("col_b", (7, 2), neigh(s=False, e=False, w=False), 0, "1-wide pillar bottom"),
    ("c_alt1", (5, 1), neigh(), 1, "centre fill variant: buried ruin brick"),
    ("c_alt2", (6, 1), neigh(), 2, "centre fill variant: buried relic"),
    ("c_alt3", (5, 2), neigh(), 3, "centre fill variant: plain"),
    ("c_alt4", (0, 5), neigh(), 4, "centre fill variant: darker patch"),
    ("c_alt5", (1, 5), neigh(), 5, "centre fill variant: root / vein"),
    ("c_alt6", (2, 5), neigh(), 6, "centre fill variant: slab"),
    ("c_alt7", (3, 5), neigh(), 7, "centre fill variant: pebbles"),
    ("c_alt8", (4, 5), neigh(), 8, "centre fill variant: glowing flecks"),
]
CENTRE_WEIGHTS = {"c": 10, "c_alt3": 6, "c_alt4": 5, "c_alt6": 3, "c_alt7": 3, "c_alt5": 2, "c_alt8": 1,
                  "c_alt1": 1, "c_alt2": 1}

PLATFORMS = [("oneway_l", (0, 3), "left"), ("oneway_m", (1, 3), "mid"),
             ("oneway_r", (2, 3), "right"), ("oneway_single", (3, 3), "single")]

DECOR = [("grass_1", (4, 3)), ("grass_2", (5, 3)), ("grass_3", (6, 3)), ("rocks_1", (7, 3)),
         ("vine_top", (0, 4)), ("vine_mid", (1, 4)), ("vine_end", (2, 4)), ("rocks_2", (3, 4)),
         ("lantern", (4, 4)), ("mushrooms", (5, 4)), ("crystal", (6, 4)), ("roots", (7, 4)),
         ("skull", (6, 2))]


def shade_tile(biome, level):
    """Depth darkening over rock far from open air: a flat translucent ink (levels 1-3), so big
    masses get a dark core while keeping their material, instead of dither noise."""
    p = Painter(T, T)
    ink = DETAIL[biome]["shade"]
    p.rgba[...] = (ink[0], ink[1], ink[2], (0, 80, 135, 185)[level])
    return p.rgba


def backwall_tile(biome, level):
    """Back rock face behind open air next to terrain; level 2 is a dithered fade-out."""
    D = DETAIL[biome]
    p = Painter(T, T)
    p.rgba[...] = D["back"]
    if biome == "ruins":        # big dark masonry
        for y in (0, 8):
            p.put(p.rect(0, y, 15, y), D["seam"])
        for x, y0 in ((4, 1), (12, 1), (0, 9), (8, 9)):
            p.put(p.rect(x, y0, x, y0 + 6), D["seam"])
        p.put(p.rect(1, 1, 3, 1) | p.rect(9, 9, 11, 9), D["accent"])
    elif biome == "crystal":    # faceted cave wall
        p.put(p.line((0, 11), (7, 3)) | p.line((7, 3), (15, 9)) | p.line((4, 15), (10, 8)), D["seam"])
        p.put(p.line((8, 4), (13, 7)), D["accent"])
    elif biome == "gale":       # wind-scoured flutes
        for x0 in (2, 9):
            p.put(p.line((x0, 0), (x0 + 2, 15)), D["seam"])
        p.put(p.line((5, 0), (7, 15)), D["accent"])
        p.put(p.line((12, 3), (13, 12)), D["accent"])
    else:                       # riveted iron plates
        p.put(p.rect(0, 0, 15, 0) | p.rect(0, 0, 0, 15), D["seam"])
        p.put(p.rect(0, 8, 15, 8), D["seam"])
        for x, y in ((3, 3), (12, 3), (3, 12), (12, 12)):
            p.put(p.px(x, y), D["accent"])
    if level == 2:
        for y in range(T):
            for x in range(T):
                if (x + y) % 2:
                    p.rgba[y, x] = 0
    return p.rgba


def foreground_tile(biome, k):
    """Small accents drawn in front of characters (bottom of a floor cell)."""
    p = Painter(T, T)
    F = DETAIL[biome]["fg"]
    if biome == "ruins":
        blades = ((2, 7, -1), (4, 9, 0.5), (6, 6, 1), (9, 8, -0.5), (12, 6, 1)) if k == 1 else \
                 ((3, 5, 1), (7, 8, -1), (8, 6, 0.5), (13, 7, -0.5))
        for x, hgt, lean in blades:
            p.seg(p.taper((x, 15.5), (x + lean * 2, 15.5 - hgt), 1.1, 0.3), F, top=1, bottom=0, back=1, front=1)
    elif biome == "crystal":
        for x, hgt in (((3, 6), (6, 9), (8, 5)) if k == 1 else ((9, 7), (12, 5), (14, 3))):
            p.seg(p.poly([(x - 1.5, 15.5), (x, 15.5 - hgt), (x + 1.5, 15.5)]), F, top=1, bottom=0, back=1, front=1)
    elif biome == "gale":
        # wind-bent grass leaning right / a frayed pennant post
        if k == 1:
            for x, hgt in ((2, 6), (5, 9), (8, 7), (11, 5)):
                p.seg(p.taper((x, 15.5), (x + 4, 15.5 - hgt), 1.1, 0.3), F, top=1, bottom=0, back=1, front=1)
        else:
            p.seg(p.rect(4, 6, 5, 15), F)
            p.seg(p.poly([(6, 6), (13, 7), (11, 8.5), (13, 10), (6, 10)]),
                  ramp(hx("4a2433"), hx("8a3c52"), hx("c06478"), hx("e8a0ae"), hx("ffd8dc")), top=1, back=1)
    else:
        if k == 1:      # chain-link fence post
            p.seg(p.rect(3, 8, 4, 15), F)
            p.put(p.line((5, 10), (12, 13)) | p.line((5, 13), (12, 10)), F[3])
            p.seg(p.rect(12, 9, 13, 15), F)
        else:           # scrap heap edge
            p.seg(p.poly([(1, 15.5), (4, 11), (8, 12), (11, 10), (15, 15.5)]), F, top=1, back=1)
            p.put(p.px(6, 13) | p.px(10, 12), ORANGE)
    return p.rgba


def inlay(biome, which):
    """Large (32x32) or small (16x16) features buried in deep rock; transparent around them."""
    if biome == "tide":
        return tide_tiles.inlay(which)
    big = which in ("a", "b")
    n = 32 if big else 16
    p = Painter(n, n)
    B = BIOMES[biome]
    ed = B["earth"][0]
    if biome == "ruins":
        if which == "a":        # fallen fluted column
            col = p.poly([(2, 20), (27, 9), (30, 15), (5, 27)])
            p.seg(col, B["brick"], top=1, bottom=1, back=1, outline_color=ed,
                  details=[(p.line((5, 22), (28, 11)), 3), (p.line((6, 25), (29, 14)), 3)])
            p.seg(p.ell(28.5, 12, 3, 4.5, 0.4), B["brick"], outline_color=ed)
        elif which == "b":      # buried archway with a rune
            arch = p.ell(16, 18, 13, 12) & ~p.ell(16, 19, 8.5, 8) & p.rect(0, 0, 31, 27)
            p.seg(arch, B["brick"], top=1, bottom=0, back=1, outline_color=ed)
            p.put(p.rect(12, 21, 20, 27), ed)
            p.put(p.line((16, 22), (16, 26)) | p.line((14, 24), (18, 24)), B["glow"])
        elif which == "c":      # coiled shell fossil
            p.seg(p.ell(8, 8, 5, 4.5), B["relic"], outline_color=ed)
            p.put(p.ell(8, 8, 3, 2.6) & ~p.ell(8, 8, 2, 1.6), B["relic"][3])
            p.put(p.px(8, 8), B["relic"][2])
        else:                   # small skull
            p.seg(p.ell(8, 7.5, 4, 3.5) | p.rect(6, 9, 10, 12), B["relic"], outline_color=ed)
            p.put(p.px(6, 8) | p.px(10, 8), ed)
    elif biome == "crystal":
        PINK = ramp(hx("5a2a6a"), hx("9a3a9a"), hx("e05ac8"), hx("ff9ae8"), WHITE)
        if which == "a":        # geode
            p.seg(p.ell(16, 16, 12, 10), B["brick"], outline_color=ed)
            p.put(p.ell(16, 16, 8.5, 6.5), hx("0c0f20"))
            for a in range(0, 360, 40):
                x, y = 16 + 7 * math.cos(math.radians(a)), 16 + 5 * math.sin(math.radians(a))
                p.seg(p.poly([(x, y), (16 + 2 * math.cos(math.radians(a + 12)), 16 + 2 * math.sin(math.radians(a + 12))),
                              (16 + 3 * math.cos(math.radians(a - 12)), 16 + 3 * math.sin(math.radians(a - 12)))]),
                      PINK, outline=False)
        elif which == "b":      # crystal vein
            vein = p.cap((3, 27), (14, 16), 2.2) | p.cap((14, 16), (28, 6), 1.6) | p.cap((14, 16), (21, 26), 1.2)
            p.seg(vein, ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE), outline_color=ed)
            p.put(p.px(14, 16) | p.px(20, 11), WHITE)
        elif which == "c":      # tiny geode
            p.seg(p.ell(8, 8, 5, 4), B["brick"], outline_color=ed)
            p.put(p.ell(8, 8, 2.6, 1.8), PINK[4])
        else:                   # embedded shard
            p.seg(p.poly([(4, 12), (9, 3), (12, 11)]), ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE), outline_color=ed)
    elif biome == "gale":
        if which == "a":        # fossil wing bones (a great flyer, long ago)
            for k in range(5):
                a = math.radians(200 + k * 18)
                p.seg(p.cap((6, 24), (6 + 24 * math.cos(a) * -1, 24 + 20 * math.sin(a)), 1.1) & p.rect(0, 0, 31, 31),
                      B["brick"], outline_color=ed)
            p.seg(p.ell(6, 24, 3, 3), B["brick"], outline_color=ed)
        elif which == "b":      # a buried wind-carved arch with a teal rune
            arch = p.ell(16, 20, 13, 13) & ~p.ell(16, 21, 8, 9) & p.rect(0, 0, 31, 29)
            p.seg(arch, B["brick"], top=1, bottom=0, back=1, outline_color=ed)
            p.put(p.line((16, 8), (16, 12)) | p.line((14, 10), (18, 10)), B["glow"])
        elif which == "c":      # a buried chime
            p.seg(p.rect(6, 4, 9, 12), B["brick"], outline_color=ed)
            p.put(p.px(7, 13), B["glow"])
        else:                   # teal vein
            v = p.cap((2, 12), (8, 7), 0.9) | p.cap((8, 7), (14, 4), 0.7)
            p.put(R.dilate(v) & ~v, ed)
            p.put(v, CYAN)
            p.put(p.px(8, 7), AQUA)
    else:
        IRON = ramp(hx("241c24"), STEEL_D, hx("59607a"), STEEL, STEEL_L)
        BRASS = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
        if which == "a":        # buried pipe junction
            p.seg(p.rect(0, 11, 31, 18), IRON, top=1, bottom=1, back=0, outline_color=ed)
            p.seg(p.rect(13, 0, 20, 31), IRON, top=0, bottom=0, back=1, front=1, outline_color=ed)
            p.seg(p.rect(10, 8, 23, 21), BRASS, outline_color=ed)
            p.put(p.ell(16.5, 14.5, 3, 3), hx("170f13"))
            p.put(p.ell(16.5, 14.5, 1.6, 1.6), ORANGE)
            for x, y in ((11, 9), (22, 9), (11, 20), (22, 20)):
                p.put(p.px(x, y), BRASS[5])
        elif which == "b":      # half-buried cog
            cog = p.ell(16, 16, 11, 11)
            for a in range(0, 360, 45):
                c, s_ = math.cos(math.radians(a)), math.sin(math.radians(a))
                cog |= p.cap((16 + 10 * c, 16 + 10 * s_), (16 + 14 * c, 16 + 14 * s_), 2.2)
            cog &= ~p.ell(16, 16, 4, 4)
            p.seg(cog & p.rect(0, 0, 31, 31), IRON, outline_color=ed)
            p.put(p.ell(16, 16, 7.5, 7.5) & ~p.ell(16, 16, 6.5, 6.5), IRON[2])
        elif which == "c":      # riveted plate
            p.seg(p.rect(2, 3, 13, 12), IRON, outline_color=ed)
            for x, y in ((4, 5), (11, 5), (4, 10), (11, 10)):
                p.put(p.px(x, y), IRON[6])
        else:                   # ember vein
            v = p.cap((2, 12), (8, 7), 1.0) | p.cap((8, 7), (14, 4), 0.8)
            p.put(R.dilate(v) & ~v, ed)
            p.put(v, ORANGE)
            p.put(p.px(8, 7), AMBER)
    return p.rgba


DETAIL_TILES = [
    # name, atlas, role, level, group, part, min depth
    ("shade_1", (5, 5), "shade", 1, None, None, None),
    ("shade_2", (6, 5), "shade", 2, None, None, None),
    ("shade_3", (7, 5), "shade", 3, None, None, None),
    ("backwall_1", (0, 6), "backwall", 1, None, None, None),
    ("backwall_2", (1, 6), "backwall", 2, None, None, None),
    ("inlay_c", (2, 6), "inlay", 1, "inlay_c", (0, 0), 2),
    ("inlay_d", (3, 6), "inlay", 1, "inlay_d", (0, 0), 2),
    ("inlay_a_00", (4, 6), "inlay", 1, "inlay_a", (0, 0), 3),
    ("inlay_a_10", (5, 6), "inlay", 1, "inlay_a", (1, 0), 3),
    ("inlay_a_01", (4, 7), "inlay", 1, "inlay_a", (0, 1), 3),
    ("inlay_a_11", (5, 7), "inlay", 1, "inlay_a", (1, 1), 3),
    ("inlay_b_00", (6, 6), "inlay", 1, "inlay_b", (0, 0), 3),
    ("inlay_b_10", (7, 6), "inlay", 1, "inlay_b", (1, 0), 3),
    ("inlay_b_01", (6, 7), "inlay", 1, "inlay_b", (0, 1), 3),
    ("inlay_b_11", (7, 7), "inlay", 1, "inlay_b", (1, 1), 3),
    ("fg_1", (0, 7), "foreground", 1, None, None, None),
    ("fg_2", (1, 7), "foreground", 1, None, None, None),
]

EXTRA_DECOR = [("debris_1", (2, 7)), ("debris_2", (3, 7))]


def detail_cell(biome, name):
    if biome == "tide":
        kind = name.split("_")[0]
        if kind in ("shade", "backwall", "fg"):
            return {"shade": tide_tiles.shade, "backwall": tide_tiles.backwall, "fg": tide_tiles.foreground}[kind](int(name[-1]))
    if name.startswith("shade"):
        return shade_tile(biome, int(name[-1]))
    if name.startswith("backwall"):
        return backwall_tile(biome, int(name[-1]))
    if name.startswith("fg"):
        return foreground_tile(biome, int(name[-1]))
    which = name.split("_")[1]
    big = inlay(biome, which)
    if which in ("a", "b"):
        dx, dy = int(name[-2]), int(name[-1])
        return big[dy * T:(dy + 1) * T, dx * T:(dx + 1) * T]
    return big


def build_biome(out_root, key):
    B = BIOMES[key]
    d = os.path.join(out_root, "tiles")
    os.makedirs(d, exist_ok=True)
    rows = B.get("rows", ROWS)      # a biome may append variant rows below the shared layout
    weights = {**B.get("centre_weights", CENTRE_WEIGHTS), **B.get("edge_weights", {})}
    sheet = np.zeros((rows * T, COLS * T, 4), dtype=np.uint8)
    meta = {"tile_size": [T, T], "columns": COLS, "rows": rows,
            "texture": f"res://assets/tiles/{B['file']}.png", "biome": key, "biome_name": B["name"],
            "terrain_note": ("terrain tiles: 'solid' gives each neighbour (N,NE,E,SE,S,SW,W,NW) that must be "
                             "solid terrain for this tile; use with Godot TileSet terrain mode "
                             "'Match Corners and Sides' (peering bits = solid neighbours). Centre-fill "
                             "variants all share the same peering bits; use 'probability' = centre_weight."),
            "tiles": []}
    for name, (c, r), nb, var, desc in TERRAIN + (tide_tiles.EXTRA_TERRAIN if key == "tide" else []):
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = terrain_tile(nb, var, B)
        e = {"name": name, "atlas": [c, r], "kind": "terrain", "collision": "full",
             "solid_neighbours": [k.upper() for k in ("n", "ne", "e", "se", "s", "sw", "w", "nw") if nb[k]],
             "desc": desc}
        if name in weights:
            e["centre_weight"] = weights[name]
        meta["tiles"].append(e)
    for name, (c, r), kind in PLATFORMS:
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = platform(kind, B)
        meta["tiles"].append({"name": name, "atlas": [c, r], "kind": "one_way_platform",
                              "collision": "one_way_top", "collision_rect": [0, 0, 16, 6],
                              "desc": f"one-way platform ({kind})"})
    for name, (c, r), role, level, group, part, depth in DETAIL_TILES:
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = detail_cell(key, name)
        e = {"name": name, "atlas": [c, r], "kind": "detail", "collision": "none", "role": role, "level": level}
        if group:
            e.update(group=group, part=list(part), depth=depth)
        meta["tiles"].append(e)
    for name, (c, r) in DECOR + EXTRA_DECOR:
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = decor(name, key)
        attach = "ceiling" if name in ("vine_top", "lantern", "roots") else (
            "below vine" if name.startswith("vine") else "floor")
        meta["tiles"].append({"name": name, "atlas": [c, r], "kind": "decoration", "collision": "none",
                              "attach": attach, "light": name in ("lantern", "mushrooms", "crystal")})
    Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{B['file']}.png"))
    with open(os.path.join(d, f"{B['file']}.json"), "w") as f:
        json.dump(meta, f, indent=2)
    return sheet


def build(out_root):
    for key in BIOMES:
        build_biome(out_root, key)


def autotile(rows, biome="ruins"):
    """Render a test map. rows: list of strings, '#' solid, '=' one-way, '.' air.
    Picks terrain tiles by neighbourhood exactly as the TileSet terrain would, and picks
    centre variants by weighted hash."""
    B = BIOMES[biome]
    h, w = len(rows), len(rows[0])
    img = np.zeros((h * T, w * T, 4), dtype=np.uint8)
    cache = {}
    names = list(CENTRE_WEIGHTS)
    weights = np.array([CENTRE_WEIGHTS[n] for n in names], dtype=float)
    cum = np.cumsum(weights / weights.sum())
    var_of = {n: v for n, _, _, v, _ in TERRAIN}

    def solid(x, y):
        if x < 0 or x >= w:
            return rows[y][min(max(x, 0), w - 1)] == "#" if 0 <= y < h else False
        if y < 0 or y >= h:
            return y >= h and rows[h - 1][x] == "#"
        return rows[y][x] == "#"

    for y in range(h):
        for x in range(w):
            ch = rows[y][x]
            if ch == "#":
                nb = {"n": solid(x, y - 1), "s": solid(x, y + 1), "e": solid(x + 1, y), "w": solid(x - 1, y),
                      "ne": solid(x + 1, y - 1), "nw": solid(x - 1, y - 1),
                      "se": solid(x + 1, y + 1), "sw": solid(x - 1, y + 1)}
                for d, (a, b) in {"ne": ("n", "e"), "nw": ("n", "w"), "se": ("s", "e"), "sw": ("s", "w")}.items():
                    if not (nb[a] and nb[b]):
                        nb[d] = nb[a] and nb[b]
                var = 0
                if all(nb.values()):
                    k = int(np.searchsorted(cum, R.hash01(x, y, 77)))
                    var = var_of[names[min(k, len(names) - 1)]]
                key = (tuple(sorted(nb.items())), var)
                if key not in cache:
                    cache[key] = terrain_tile(nb, var, B)
                img[y * T:(y + 1) * T, x * T:(x + 1) * T] = cache[key]
            elif ch == "=":
                l = x > 0 and rows[y][x - 1] == "="
                r = x < w - 1 and rows[y][x + 1] == "="
                kind = "mid" if l and r else "right" if l else "left" if r else "single"
                img[y * T:(y + 1) * T, x * T:(x + 1) * T] = platform(kind, B)
    return img
