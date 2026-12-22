"""The Plumbless' four resource nodes: drawings only. `resource_nodes.py` lays them into its sheets (the
last row of each) and owns the shared helpers.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr, ramp
from .dusk_kit import BLOOD, EDGE, NIGHT, ORCHID, PEWTER, PLUM, STAR

from .resource_nodes import JOINTS, LATE, SWAY, basin, done, edge, glint, leaf, piece, rim, rock, tidy

R = kit.R
DRESSED = [NIGHT[0], NIGHT[1], NIGHT[3], EDGE[2], EDGE[4], EDGE[5]]          # masonry with a silver edge
SKY = [ORCHID[1], ORCHID[2], ORCHID[3], ORCHID[4], PLUM[4], STAR[4]]         # the evening, looked at from above
DARKLEAF = ramp("1c1430", "33254c", "524070", "786494", "a694b4", "d6cad2")


def drip(s, x, y, w, h, lean=0.0, star=True):
    """Lead that has dripped upwards: a fat drop standing at (x, y), its tail to the sky, a star in its break."""
    r = w / 2
    m = s.blob([(x - r * 0.7, y), (x - r, y - h * 0.22), (x - r * 0.62, y - h * 0.5), (x - 0.9 + lean, y - h * 0.8), (x + lean * 1.4, y - h),
                (x + 0.9 + lean, y - h * 0.78), (x + r * 0.7, y - h * 0.48), (x + r, y - h * 0.22), (x + r * 0.7, y)])
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    s.solid(m, PEWTER, tones=(1, 2, 3, 4), outline=None, radius=max(r, 2))
    if star:
        cy = int(y - h * 0.28)
        x = int(x)
        s.put(s.poly([(x + 0.5, cy - 4), (x + 3, cy + 0.5), (x + 0.5, cy + 5), (x - 2, cy + 0.5)]) & m, PEWTER[0])
        s.put(s.rect(x, cy - 2, x, cy + 2) & m, STAR[3])
        s.put(s.rect(x, cy - 1, x, cy + 1) & m, STAR[5])
    return m


def starlead(f):
    """Lead that drips up out of split slate: three fat drops with their tails to the sky, a star in the break of
    each. A fourth has let go and is on its way."""
    s = Spr(32)
    drip(s, 6.5, 25, 7, 15, -0.8)
    drip(s, 25.5, 25, 6.4, 12, 0.8)
    drip(s, 16, 26, 11, 21.6, 0.4)
    rock(s, [(2, 31), (2.6, 25), (6, 22.6), (10, 25), (13, 23.4), (19, 24), (22, 22.4), (27, 23), (29.4, 27), (30, 31)], NIGHT, 2, [
        ([(0, 32), (0, 22), (5, 23), (7, 32)], 1),
        ([(2, 25), (6, 22), (10, 25), (7, 27)], 4),
        ([(13, 23), (19, 24), (22, 22), (27, 23), (23, 27), (15, 26)], 4),
        ([(27, 23), (31, 27), (31, 30), (26, 28)], 3)], [((10, 25), (12, 28)), ((12, 28), (11, 31)), ((23, 27), (24, 31))])
    y = 10 + (0, 0, -1, -1)[f]
    drip(s, 25, y, 4.6, 7, 0.3, False)
    s.put(s.rect(25, y - 3, 25, y - 2), STAR[4])
    glint(s, [(7, 14), (17, 13), (25, 16)], f, STAR[5], STAR[4])
    return done(s)


CUP = ["b...c.d",
       "bb.bccd",
       "abbbccd",
       "abbbccd",
       ".abbcc.",
       "..abc.."]
CUP_S = ["b..cd",
         "bbccd",
         "abbcd",
         ".abc."]


def duskbell(f):
    """Bells that hang upwards: three pale cups on black stems, mouths to the sky, their clappers floating a
    little above them like seeds of light."""
    s = Spr(24)
    a, b = SWAY[f], LATE[f]
    s.put(s.rect(5, 22, 18, 23) | s.rect(8, 21, 15, 21), NIGHT[2])
    s.put(s.rect(5, 23, 18, 23), NIGHT[1])
    bright = {"a": PLUM[2], "b": PLUM[3], "c": PLUM[4], "d": PLUM[5]}
    dim = {"a": PLUM[1], "b": PLUM[2], "c": PLUM[3], "d": PLUM[4]}
    for foot, bend, tip, art, k in (((10, 21), (6, 17), (5 + b, 12), CUP_S, dim), ((14, 21), (18, 18), (18 + b, 15), CUP_S, bright),
                                    ((12, 21), (12, 15), (11 + a, 12), CUP, bright)):
        m = s.line(foot, bend, tip) | s.line((foot[0] + 1, foot[1]), (bend[0] + 1, bend[1]), (tip[0] + 1, tip[1]))
        s.put(m, DARKLEAF[2])
        s.put(s.line(foot, bend, tip), DARKLEAF[1])
        w, h = len(art[0]), len(art)
        s.stamp(art, tip[0] - w // 2, tip[1] - h + 1, k)
        cx, cy = tip[0] - w // 2 + w // 2, tip[1] - h - 1 - (f in (1, 2))
        if w == 7:
            s.put(s.rect(cx, cy - 1, cx + 1, cy), STAR[4])
        else:
            s.put(s.rect(cx, cy, cx + 1, cy), STAR[3])
    for foot, tip, w, t in (((10, 22.6), (2.6, 19.4), 1.9, (1, 2, 3)), ((14, 22.6), (21.6, 19.8), 1.9, (2, 3, 4)),
                            ((11, 22.6), (7, 16.6), 1.7, (2, 3, 4)), ((13.4, 22.6), (16, 16.8), 1.7, (2, 3, 4))):
        leaf(s, foot, tip, w, DARKLEAF, t)
    return done(s)


def dusk(f):
    """A basin of dressed stone, and in it no water you can see: you look down into the evening, stars and
    all. A loach of clear glass swims across them."""
    s = Spr(48, 16)
    w = basin(s, DRESSED, SKY, f, (1, 2, 2))
    s.put(s.ell(26, 10, 15, 2.2) & w, SKY[3])
    s.put(s.rect(15 - f, 10, 24 - f, 10) & w, SKY[4])
    for i, (x, y) in enumerate(((9, 8), (15, 6), (21, 9), (29, 6), (34, 9), (39, 7))):
        s.put(s.px((x, y)) & w, STAR[4 if (i + f) % 4 else 2])
    s.put(s.rect(28, 6, 30, 6) & w if f == 2 else s.px((29, 6)), STAR[4])
    x = 12 + f * 2
    s.stamp(["....eeee....", "b.ddeffeeed.", "bbdeeeeeefkd", "b.cddccdddd."], x, 5,
            {"b": EDGE[2], "c": EDGE[1], "d": EDGE[3], "e": EDGE[4], "f": EDGE[5], "k": INK}, clip=w)
    rim(s, DRESSED, JOINTS)
    s.put(s.rect(2, 9, 45, 9) & (s.rect(2, 0, 4, 15) | s.rect(43, 0, 45, 15)), EDGE[4])
    return done(s)


def counterweight(f):
    """A counterweight that came straight down: ring, neck, shoulders and a waisted body of one casting, sunk to
    its foot between two sprung paving slabs. What is left of its chain hangs over the shoulder."""
    s = Spr(32, 24)
    piece(s, s.poly([(2, 24), (2.6, 19), (8, 16.6), (10, 24)]), NIGHT, (1, 2, 4), sep=INK)
    piece(s, s.poly([(21, 24), (23, 17), (29, 20), (30, 24)]), NIGHT, (1, 2, 4), sep=INK)
    ring = s.ell(15, 5, 3.6, 3.0) & ~s.ell(15, 5.2, 1.7, 1.3)
    piece(s, ring, PEWTER, (1, 3, 5), sep=INK)
    body = s.poly([(12, 6), (18, 6), (18, 8), (23, 11), (23, 14), (22, 17), (24, 20), (24, 24), (6, 24), (6, 20), (8, 17), (7, 14), (7, 11), (12, 8)])
    s.put(R.dilate(body) & ~body & s.alpha, INK)
    s.put(body, PEWTER[2])
    s.put(body & s.rect(0, 0, 10, 23), PEWTER[1])
    s.put(body & s.rect(19, 0, 31, 23), PEWTER[3])
    s.put(body & s.poly([(6, 12), (12, 7), (18, 7), (24, 12)]), PEWTER[3])
    s.put(body & s.poly([(16, 7), (18, 7), (24, 12), (17, 12)]), PEWTER[4])
    s.put(s.rect(12, 6, 17, 6), PEWTER[4])
    s.put(s.rect(12, 7, 17, 7), PEWTER[1])
    for y in (12, 18):
        s.put(body & s.rect(0, y, 31, y), PEWTER[0])
        s.put(body & s.rect(11, y + 1, 31, y + 1), PEWTER[4])
    s.stamp([".kk.", "kkkk", ".kk.", ".kk."], 13, 14, {"k": PEWTER[0]})                  # the plumbwrights' sign
    for x, y, flat in ((18, 4, 0), (21, 6, 1), (24, 9, 0), (24, 13, 1)):
        art = ["dd.", "c.d", ".cd"] if not flat else [".dd", "c.d", "cc."]
        for j, row in enumerate(art):
            for i, ch in enumerate(row):
                if ch != ".":
                    s.put(R.dilate(s.px((x + i, y + j))) & (s.rgba[..., :3] != PEWTER[4][:3]).any(-1) & s.alpha
                          & (s.rgba[..., :3] != PEWTER[2][:3]).any(-1), INK)
        s.stamp(art, x, y, {"c": PEWTER[2], "d": PEWTER[4]})
    s.put(s.rect(10, 7, 10, 10), BLOOD[3])
    s.stamp(["RR", "rR"], 10, 9, {"r": BLOOD[2], "R": BLOOD[4]})
    g = (17, 9) if f == 0 else (19, 20)
    s.put(s.rect(g[0], g[1], g[0] + 1, g[1]), PEWTER[5])
    tidy(s)
    return done(s)
