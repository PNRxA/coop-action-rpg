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
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

T = 16
COLS = 8
ROWS = 6

BIOMES = {
    "ruins": dict(
        name="Mossy Ruins", file="ruins_tiles",
        earth=(EARTH_D, hx("3c2a33"), EARTH_L), stone=ramp(EARTH_D, hx("3a3040"), hx("4a4258"), hx("5c5470"), STONE_L),
        cover=(LEAF, LIME, MOSS), outline=INK, rim=(EARTH_D, hx("5a4044")),
        relic=ramp(MAUVE, MAUVE, LILAC, MIST, MIST), glow=AMBER, brick=ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST),
        plank=ramp(WOOD_D, WOOD, WOOD_L, hx("c99064"), CREAM), plank_moss=LIME,
        fleck=(MOSS, LEAF)),
    "crystal": dict(
        name="Crystal Caverns", file="crystal_tiles",
        earth=(hx("141a33"), hx("1e2648"), hx("2d3a66")), stone=ramp(hx("141a33"), hx("263266"), hx("33427a"), hx("4a5c96"), hx("6f86bc")),
        cover=(hx("4fb8d8"), hx("aef2ff"), hx("2a6f9a")), outline=hx("0c0f20"), rim=(hx("141a33"), hx("3a4a80")),
        relic=ramp(hx("6a4aa8"), hx("8a5ac8"), hx("c47ae8"), hx("f0b8ff"), WHITE), glow=hx("ff7ad8"),
        brick=ramp(hx("1e2648"), hx("33427a"), hx("4f63a0"), hx("7f98c8"), hx("b5cdea")),
        plank=ramp(hx("1e2648"), hx("3a4a80"), hx("6a80b8"), hx("a8c0e8"), WHITE), plank_moss=hx("aef2ff"),
        fleck=(hx("2a6f9a"), hx("4fb8d8"))),
}


def _band(x, y):
    """distance from pixel (x,y) to the nearest tile edge"""
    return min(x, y, T - 1 - x, T - 1 - y)


def base_texture(variant=0, B=None):
    B = B or BIOMES["ruins"]
    ed, em, el = B["earth"]
    p = Painter(48, 48)
    p.rgba[...] = em
    for y in range(48):
        for x in range(48):
            h = R.hash01(x % 16, y % 16, 11)
            if h < 0.07:
                p.rgba[y, x] = ed
            elif h > 0.955:
                p.rgba[y, x] = el
    # edge stones: centred on tile edges/corners so they wrap seamlessly; all within 3.5px of an edge
    edge_stones = [(0.0, 0.0, 2.0, 1.6), (9.5, 16.0, 1.6, 1.2)]
    for ox in (-16, 0, 16, 32):
        for oy in (-16, 0, 16, 32):
            for sx, sy, rx, ry in edge_stones:
                m = p.ell(sx + ox + 16, sy + oy + 16, rx, ry)
                p.seg(m, B["stone"], top=1, bottom=1, back=1, outline_color=ed)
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
                gl = 3 + (1 if _h(x, 1) > 0.55 else 0) + (1 if _h(x, 2) > 0.85 else 0)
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


def decor(name, biome="ruins"):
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


def build_biome(out_root, key):
    B = BIOMES[key]
    d = os.path.join(out_root, "tiles")
    os.makedirs(d, exist_ok=True)
    sheet = np.zeros((ROWS * T, COLS * T, 4), dtype=np.uint8)
    meta = {"tile_size": [T, T], "columns": COLS, "rows": ROWS,
            "texture": f"res://assets/tiles/{B['file']}.png", "biome": key, "biome_name": B["name"],
            "terrain_note": ("terrain tiles: 'solid' gives each neighbour (N,NE,E,SE,S,SW,W,NW) that must be "
                             "solid terrain for this tile; use with Godot TileSet terrain mode "
                             "'Match Corners and Sides' (peering bits = solid neighbours). Centre-fill "
                             "variants all share the same peering bits; use 'probability' = centre_weight."),
            "tiles": []}
    for name, (c, r), nb, var, desc in TERRAIN:
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = terrain_tile(nb, var, B)
        e = {"name": name, "atlas": [c, r], "kind": "terrain", "collision": "full",
             "solid_neighbours": [k.upper() for k in ("n", "ne", "e", "se", "s", "sw", "w", "nw") if nb[k]],
             "desc": desc}
        if name in CENTRE_WEIGHTS:
            e["centre_weight"] = CENTRE_WEIGHTS[name]
        meta["tiles"].append(e)
    for name, (c, r), kind in PLATFORMS:
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = platform(kind, B)
        meta["tiles"].append({"name": name, "atlas": [c, r], "kind": "one_way_platform",
                              "collision": "one_way_top", "collision_rect": [0, 0, 16, 6],
                              "desc": f"one-way platform ({kind})"})
    for name, (c, r) in DECOR:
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
