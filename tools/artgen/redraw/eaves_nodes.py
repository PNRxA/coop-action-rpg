"""The Eaves' four resource nodes: drawings only. `resource_nodes.py` lays them into its sheets (the last row of
each) and owns the shared helpers.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr, ramp
from .eaves_kit import BONE, DAY, DUST, LINEN, TICK, TIN, WALNUT, button

from .resource_nodes import LATE, SWAY, basin, done, edge, glint, piece, rim, tidy

R = kit.R
HEART = ramp("46293a", "7a564e", "a98a68", "d2b680", "ecdaa2", "fff4d0")        # wood that has kept its summer
DRY = ramp("2b2434", "4a404c", "6d6266", "94887a", "bbae92", "dcd2b4")          # what grows without rain
FUR = ramp("2a1a28", "4a3036", "6e4a42", "946a50", "b98f66", "dcbb8c")         # a bee's back, a bream's
RAIN = ramp("2a2844", "42425f", "5f6284", "8a8dac", "bfc0d2", "eceaf0")


def heartwood_beam(f):
    """A post as thick as a tower, snapped off at chest height: the grey shell has split and the heart stands
    out of it, honey-coloured, in long splinters."""
    s = Spr(32)
    shell = s.poly([(5, 31), (5, 13), (7, 9.6), (9, 12), (11, 7), (13, 12), (20, 13), (22, 8.4), (24, 11), (26.6, 7), (27, 31)])
    s.put(shell, WALNUT[2])
    s.put(shell & s.rect(0, 0, 8, 31), WALNUT[1])
    s.put(shell & s.rect(23, 0, 31, 31), WALNUT[3])
    s.put(edge(shell, 0, -1), WALNUT[4])
    for pts in ([(7, 14), (7, 22), (8, 29)], [(25, 13), (24, 20), (25, 27)]):
        s.put(s.line(*pts), WALNUT[0])
    heart = s.poly([(11, 28), (10.4, 17), (12, 11), (13.4, 5), (15, 9), (16.6, 3), (18.4, 8.6), (20, 5), (21, 13), (21.4, 20), (20, 28), (16, 30)])
    s.put(R.dilate(heart) & ~heart, INK)
    s.put(heart, HEART[3])
    s.put(heart & s.rect(0, 0, 13, 31), HEART[2])
    s.put(heart & s.poly([(17, 2), (19, 8), (22, 8), (22, 30), (18, 30)]), HEART[4])
    for pts in ([(14, 9), (13, 18), (14, 27)], [(17, 8), (17, 17), (16, 28)], [(19, 12), (20, 22)]):
        s.put(s.line(*pts) & heart, HEART[1])
    s.put(edge(heart, 0, 1), HEART[1])
    foot = s.poly([(2, 32), (3.6, 28.6), (8, 27.4), (12, 29), (20, 29), (25, 27), (28.4, 28.6), (30, 32)])
    s.put(R.dilate(foot) & ~foot & s.alpha, WALNUT[0])
    s.put(foot, DUST[2])
    s.put(edge(foot, 0, -1), DUST[4])
    s.put(foot & s.rect(0, 31, 31, 31), DUST[1])
    piece(s, s.poly([(21, 31), (22, 28), (30, 25.6), (30, 28.4)]), HEART, (2, 3, 4), sep=INK)
    glint(s, [(13, 22), (18, 15), (17, 6)], f, HEART[5], HEART[5])
    return done(s)


HEAD = ["..bbb..",
        ".abbcc.",
        ".kkkkd.",
        "abbbccc",
        "kkkkkdd",
        ".abbcc.",
        "..kkd.."]


def beeswort(f):
    """Three furry flower heads, banded like the backs of bees, on dry stalks out of a drift of dust. One of
    them hums: a loose bee's worth of pollen goes round it."""
    s = Spr(24)
    a, b = SWAY[f], LATE[f]
    fur = {"a": DAY[1], "b": DAY[2], "c": DAY[3], "d": FUR[3], "k": FUR[1]}
    dim = {"a": FUR[2], "b": DAY[1], "c": DAY[2], "d": FUR[2], "k": FUR[1]}
    for foot, bend, tip, key in (((10, 21), (6, 17), (6 + b, 14), dim), ((14, 21), (18, 17), (17 + b, 15), fur), ((12, 21), (12, 14), (11 + a, 8), fur)):
        m = s.line(foot, bend, tip) | s.line((foot[0] + 1, foot[1]), (bend[0] + 1, bend[1]), (tip[0] + 1, tip[1]))
        s.put(m, DRY[3])
        s.put(s.line(foot, bend, tip), DRY[2])
        s.stamp(HEAD, tip[0] - 3, tip[1] - 6, key)
    for x, y, d in ((7, 19, -1), (16, 19, 1), (13, 16, 1), (9, 17, -1)):
        m = s.poly([(x, y + 1.4), (x + d * 3, y - 1.6), (x + d * 5.4, y - 0.6), (x + d * 3, y + 1.4)])
        s.put(R.dilate(m) & ~m & s.alpha, DRY[0])
        s.put(m, DRY[3])
        s.put(edge(m, 0, -1), DRY[4])
    s.put(s.rect(4, 22, 19, 23) | s.rect(7, 21, 16, 21), DUST[2])
    s.put(s.rect(8, 21, 15, 21), DUST[4])
    s.put(s.rect(4, 23, 19, 23), DUST[1])
    x, y = ((17, 4), (18, 5), (4, 3), (4, 4))[f]
    s.put(s.rect(x, y, x + 1, y), DAY[4])
    return done(s)


def rain_bath(f):
    """Somebody's bath, up to its rim in rain that came through the roof: rolled enamel edge, a tap that lets go of a
    drop now and then, a bream with a cut of light on its back."""
    s = Spr(48, 16)
    enamel = [LINEN[0], LINEN[1], LINEN[3], LINEN[4], BONE[5], BONE[5]]
    w = basin(s, enamel, RAIN, f, (1, 2, 3))
    s.put(s.rect(26, 6, 31, 6) & w, RAIN[4])                # the slit in the roof, seen in the water
    s.put(s.rect(28, 7, 34, 7) & w, RAIN[3])
    x = 11 + f * 2
    s.stamp(["....dee...", "b..cdddde.", "bbccccccdk", "b..abbbb.."], x, 6, {"a": RAIN[0], "b": FUR[2], "c": FUR[3], "d": FUR[4], "e": FUR[5], "k": INK}, clip=w)
    rim(s, enamel, ())
    s.put(s.rect(6, 12, 41, 12), LINEN[2])
    s.put(s.rect(8, 13, 39, 13), TICK[2])                   # a painted line, still blue
    s.stamp([".KKK.",
             "KpqqK",
             "KKKpK",
             ".KpqK",
             ".KopK"], 40, 2, {"K": INK, "o": TIN[2], "p": TIN[3], "q": TIN[4]})
    s.stamp([["r"], ["r", "r"], [".", ".", "r"], ["."]][f], 40, 6, {"r": RAIN[5]})
    if f == 3:
        s.put(s.rect(38, 8, 41, 8) & w, RAIN[4])
    return done(s)


def button_tin(f):
    """A biscuit tin on its side, its lid sprung: a landslide of buttons, one of them good bone."""
    s = Spr(32, 24)
    lid = s.poly([(2, 23), (4.6, 9), (8, 9.6), (6, 23.6)])
    piece(s, lid, TIN, (1, 2, 4), sep=INK)
    box = s.poly([(10, 6), (26, 4), (29, 7), (29, 21), (26, 23), (12, 23)])
    s.put(R.dilate(box) & ~box, INK)
    s.put(box, TICK[2])
    s.put(box & s.rect(0, 0, 31, 9), TICK[3])
    s.put(edge(box, 0, -1), TICK[4])
    s.put(box & s.rect(0, 19, 31, 23), TICK[1])
    s.put(s.rect(26, 6, 27, 22) & box, TIN[3])
    s.put(s.line((14, 12), (24, 11)) & box, BONE[3])
    s.stamp(["..b..", ".b.b.", "b.b.b", ".b.b.", "..b.."], 18, 12, {"b": BONE[3]})
    mouth = s.ell(11.4, 14.4, 4.4, 8.6)
    s.put(R.dilate(mouth) & ~mouth, INK)
    s.put(mouth, TIN[3])
    s.put(s.ell(11.8, 14.6, 3.2, 7.2), TIN[0])
    for x, y, z, r in ((9, 9, 4, WALNUT), (8, 13, 5, TIN), (12, 14, 4, BONE), (3, 17, 5, WALNUT), (14, 18, 5, TIN), (9, 17, 7, BONE), (19, 19, 5, WALNUT)):
        button(s, x, min(y, 23 - z), z, r, outline=INK)
    g = (11, 18) if f == 0 else (22, 7)
    s.put(s.rect(g[0], g[1], g[0] + 1, g[1]), BONE[5])
    tidy(s)
    return done(s)
