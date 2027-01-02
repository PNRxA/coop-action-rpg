"""Lamps of one's own (docs/OWN_LAMPS.md): feet, heads and what hangs on them, drawn so that every one fits every other.

A foot stands with its floor line on its last row and ends in a socket, two to four pixels wide, whose row it says itself. A head stands
on that with its last row. What hangs, hangs by its first row from a hook of the bar below the head. Glass is drawn in `GL`, six tones of no
colour; own_lamps_art.py dyes it once for each light, and dark."""
from __future__ import annotations

import numpy as np

import artkit as K
from artkit import CRIMSON, EARTH, EMBER, GOLD, INK, LEATHER, MOSS, NAVY, SLATE, STEEL, STONE, TEAL, VIOLET, WOOD

R = K.R
IRON = K.ramp("17142a", "28283f", "40445c", "626a7c", "939aa2", "c9cdc8")
BRASS = K.ramp("321a2e", "66382e", "9c6230", "cf943a", "f0c65a", "fff0b0")
RUST = K.ramp("21162a", "40263a", "683a3c", "8f5440", "b87a50", "dcae78")
# Glass: no colour of the game's, so that it can be told from everything else and dyed.
CRYSTAL = K.ramp("141a38", "1f2c56", "2f4a7c", "4a86ac", "84c8d4", "d8f4ec")
GL = [(1, 0, 255, 255), (2, 0, 255, 255), (3, 0, 255, 255), (4, 0, 255, 255), (5, 0, 255, 255), (6, 0, 255, 255)]

# What is drawn is 36 wide; a head has room for 48x48 (`roomy`), a foot is drawn 40 high and then made taller (`RAISE`).
W = 36
DRAWN_H = 40
FOOT_H = 50
HEAD_H = 36
HEAD = 48
# Rows that are drawn twice, so that a lamp is at least as tall as the post one found.
RAISE = {"iron_post": (24, 9), "cut_stone": (20, 10), "branch": (28, 7), "milestone": (25, 7), "bollard": (31, 7), "crystal_stem": (30, 6),
         "flue_pipe": (16, 7), "spindle": (30, 5), "plumb_pillar": (20, 6), "table_leg": (33, 7)}


def raised(key, s, top):
    """A foot with some of its rows drawn twice; its floor stays on the last row."""
    row, n = RAISE[key]
    a = s.rgba
    a = np.concatenate([a[:row], np.repeat(a[row:row + n], 2, axis=0), a[row + n:]], axis=0)
    a = np.concatenate([np.zeros((FOOT_H - a.shape[0], a.shape[1], 4), np.uint8), a], axis=0)
    return a, top + FOOT_H - DRAWN_H - n


def roomy(s):
    a = s.rgba
    if a.shape[0] == HEAD:
        return a
    out = np.zeros((HEAD, HEAD, 4), np.uint8)
    out[HEAD - a.shape[0]:, (HEAD - a.shape[1]) // 2:(HEAD + a.shape[1]) // 2] = a
    return out


def small(a, size=24):
    """Half as large, for a cell of the strip: of four pixels the one that says most, and a line round it."""
    h, w = a.shape[0] // 2, a.shape[1] // 2
    s = K.Spr(size)
    m = np.zeros((size, size), bool)
    dy, dx = size - 1 - h, (size - w) // 2
    for y in range(h):
        for x in range(w):
            four = [tuple(c) for c in a[2 * y:2 * y + 2, 2 * x:2 * x + 2].reshape(-1, 4) if c[3] and tuple(c[:3]) != tuple(INK[:3])]
            if four and 0 < y + dy < size - 1 and 0 < x + dx < size - 1:
                s.rgba[y + dy, x + dx] = max(four, key=lambda c: (four.count(c), sum(map(int, c[:3]))))
                m[y + dy, x + dx] = True
    s.put(R.dilate(m) & ~m, INK)
    return s.rgba


def part(s, m, ramp, mid=3, light=4, dark=2):
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, ramp[mid])
    s.put(m & ~R.shift(m, 1, 0), ramp[dark])
    s.put(m & ~R.shift(m, -1, 0), ramp[light])
    s.put(m & ~R.shift(m, 0, 1), ramp[light])
    s.put(m & ~R.shift(m, 0, -1), ramp[dark])
    return m


def glow(s, m, hot=None, core=None):
    """Glass: dark at its rim, `hot` the lit middle, `core` the flame."""
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, GL[2])
    s.put(m & ~R.shift(m, 1, 0), GL[1])
    if hot is not None:
        s.put(hot & m, GL[3])
    if core is not None:
        s.put(R.dilate(core) & m, GL[4])
        s.put(core & m, GL[5])
    return m


def flame(s, x, y, h=6, f=0):
    """A flame's core with its foot at (x, y)."""
    d = (0, 1, -1)[f % 3]
    return s.blob([(x - 1.6, y), (x - 1.4, y - h * 0.45), (x + d * 0.7, y - h), (x + 1.6, y - h * 0.4), (x + 1.5, y), (x, y + 0.8)])


# --- feet: (sprite, row of the socket) ---------------------------------------------------------
def iron_post():
    """What the towns along the road had cast by the dozen."""
    s = K.Spr(W, DRAWN_H)
    part(s, s.rect(16, 12, 19, 34), IRON)
    part(s, s.poly([(11, 38), (13, 33), (22, 33), (24, 38)]), IRON)
    part(s, s.rect(14, 22, 21, 23), IRON, 4, 5, 2)
    part(s, s.rect(14, 12, 21, 13), IRON, 4, 5, 2)
    return s, 11


def cut_stone():
    s = K.Spr(W, DRAWN_H)
    a = s.poly([(8, 38), (9, 30), (27, 30), (28, 38)])
    s.put(R.dilate(a), INK)
    s.solid(a, STONE, tones=(1, 2, 3, 4), radius=4)
    b = s.poly([(12, 29), (13, 19), (23, 19), (24, 29)])
    s.put(R.dilate(b) & ~a, INK)
    s.solid(b, STONE, tones=(1, 2, 3, 4), radius=4)
    s.put(s.rect(13, 19, 23, 19), STONE[5])
    s.put(s.line((15, 23), (17, 25), (16, 28)), STONE[1])
    part(s, s.rect(16, 16, 19, 18), IRON)
    return s, 15


def branch():
    """Somebody had no post, and there was this branch."""
    s = K.Spr(W, DRAWN_H)
    m = s.limb([(15, 37), (17, 28), (15, 20), (18, 12)], 3.0, 1.6)
    s.put(R.dilate(m), INK)
    s.solid(m, WOOD, tones=(1, 2, 3, 4), radius=3)
    t = s.limb([(17, 27), (22, 23), (24, 19)], 1.4, 0.8)
    s.put(R.dilate(t) & ~m, INK)
    s.put(t, WOOD[3])
    part(s, s.ell(25, 18, 2.2, 1.6), MOSS, 3, 4, 2)
    for x, y, r in ((10, 37, 2.6), (20, 37, 3.0), (25, 38, 1.8)):
        c = s.ell(x, y, r, r * 0.8)
        s.put(R.dilate(c), INK)
        s.solid(c, STONE, tones=(2, 3, 4), radius=2)
    return s, 11


def milestone():
    """A milestone of the old road, upside down to its own opinion, moss on its weather side."""
    s = K.Spr(W, DRAWN_H)
    m = s.blob([(9, 39), (9, 24), (12, 18), (18, 16), (24, 18), (27, 24), (27, 39)]) & s.rect(0, 0, 35, 38)
    s.put(R.dilate(m), INK)
    s.solid(m, STONE, tones=(1, 2, 3, 4), radius=5)
    s.put(s.rect(14, 25, 14, 31) | s.rect(17, 25, 17, 31) | s.rect(20, 25, 20, 31), STONE[1])
    s.put(s.rect(12, 33, 23, 33), STONE[1])
    c = s.blob([(9, 24), (12, 17), (18, 15), (22, 17), (18, 19), (14, 20), (12, 26), (9, 30)]) & m
    s.put(c, MOSS[2])
    s.put(c & ~R.shift(c, 0, 1), MOSS[4])
    s.put(c & ~R.shift(c, 0, -1), MOSS[1])
    part(s, s.rect(16, 13, 19, 15), RUST)
    return s, 12


def bollard():
    """Off a quay that isn't there any more, its rope still on it."""
    s = K.Spr(W, DRAWN_H)
    a = s.blob([(11, 38), (12, 24), (11, 20), (25, 20), (24, 24), (25, 38)])
    s.put(R.dilate(a), INK)
    s.solid(a, WOOD, tones=(1, 2, 3, 4), radius=5)
    s.put(s.line((15, 27), (15, 36)) | s.line((20, 25), (20, 31)), WOOD[1])
    part(s, s.rect(10, 18, 25, 20), IRON, 3, 5, 2)
    for y in (27, 30):
        r = s.poly([(10, y), (26, y - 1), (26, y + 1), (10, y + 2)])
        part(s, r, K.BONE, 3, 4, 2)
        s.put(s.px(*((x, y + (x // 3) % 2) for x in range(12, 26, 3))), K.BONE[1])
    part(s, s.rect(16, 15, 19, 17), IRON)
    return s, 14


def crystal_stem():
    """It grew out of the floor to just this height, and waits."""
    s = K.Spr(W, DRAWN_H)
    for pts in ([(8, 38), (10, 30), (14, 27), (15, 38)], [(21, 38), (23, 31), (27, 33), (28, 38)]):
        m = s.poly(pts)
        s.put(R.dilate(m), INK)
        s.solid(m, CRYSTAL, tones=(2, 3, 4), radius=3)
    m = s.poly([(13, 38), (15, 16), (18, 12), (21, 16), (23, 38)])
    s.put(R.dilate(m), INK)
    s.put(m, CRYSTAL[3])
    s.put(s.poly([(19, 13), (21, 16), (23, 38), (19, 38)]) & m, CRYSTAL[2])
    s.put(s.poly([(15, 17), (16, 15), (16, 38), (14, 38)]) & m, CRYSTAL[4])
    s.put(s.line((18, 13), (18, 37)), CRYSTAL[5])
    part(s, s.rect(16, 10, 19, 12), STEEL)
    return s, 9


def flue_pipe():
    s = K.Spr(W, DRAWN_H)
    part(s, s.rect(11, 34, 24, 38), IRON)
    part(s, s.rect(14, 14, 21, 33), RUST)
    for y in (14, 24, 32):
        part(s, s.rect(12, y, 23, y + 2), BRASS)
    part(s, s.rect(22, 27, 28, 30), RUST)
    part(s, s.rect(27, 25, 29, 32), BRASS, 3, 5, 2)
    w = s.ell(18, 20, 2.4, 2.4)
    part(s, w, K.BONE, 4, 5, 3)
    s.put(s.line((18, 20), (19, 19)), CRIMSON[3])
    part(s, s.rect(16, 11, 19, 13), IRON)
    return s, 10


def spindle():
    """Turned by the wind for so long that it is round."""
    s = K.Spr(W, DRAWN_H)
    SAGE = K.ramp("1f2036", "36405a", "566a7e", "80989c", "b0c4b4", "dfe6cc")
    a = s.blob([(10, 38), (12, 34), (24, 34), (26, 38)])
    s.put(R.dilate(a), INK)
    s.solid(a, K.BONE, tones=(1, 2, 3), radius=3)
    for cy, r in ((29, 5.5), (21, 4.2), (15, 3.0)):
        m = s.ell(18, cy, r, 3.4)
        s.put(R.dilate(m), INK)
        s.solid(m, SAGE, tones=(1, 2, 3, 4), radius=3)
    v = s.poly([(22, 28), (32, 24), (30, 30)])
    part(s, v, K.ramp("2a1c38", "5a3450", "94566a", "c48488", "e6b4a6", "f8dcc8"))
    part(s, s.rect(16, 10, 19, 12), BRASS)
    return s, 9


def plumb_pillar():
    """Dressed on all four sides, and true to a hair."""
    s = K.Spr(W, DRAWN_H)
    NIGHT = K.ramp("161430", "262848", "3e4468", "60688e", "9098b8", "ccd2e4")
    part(s, s.rect(10, 35, 25, 38), NIGHT)
    part(s, s.rect(13, 16, 22, 34), NIGHT)
    s.put(s.rect(16, 18, 16, 32) | s.rect(19, 18, 19, 32), NIGHT[1])
    part(s, s.rect(11, 13, 24, 15), NIGHT, 4, 5, 2)
    s.put(s.rect(18, 18, 18, 28), NIGHT[5])
    s.put(s.ell(18, 29, 1.2, 1.2), BRASS[4])
    part(s, s.rect(16, 10, 19, 12), STEEL)
    return s, 9


def table_leg():
    s = K.Spr(W, DRAWN_H)
    m = s.blob([(15, 38), (14, 35), (16, 31), (13, 26), (16, 21), (15, 18), (13, 15), (23, 15), (21, 18), (20, 21), (23, 26), (20, 31), (22, 35), (21, 38)])
    s.put(R.dilate(m), INK)
    s.solid(m, K.ramp("2a1828", "4a2c34", "774a3c", "a4744c", "cba06a", "ecd098"), tones=(1, 2, 3, 4), radius=4)
    for y in (20, 32):
        part(s, s.rect(15, y, 21, y + 1), BRASS, 3, 4, 2)
    c = s.ell(18, 38, 3.5, 1.4)
    s.put(c, IRON[3])
    part(s, s.rect(11, 12, 25, 14), K.ramp("2a1828", "4a2c34", "774a3c", "a4744c", "cba06a", "ecd098"), 3, 5, 2)
    return s, 11


# --- heads: frames dark, and lit 0..2 ------------------------------------------------------------
def street(f=0):
    s = K.Spr(W, HEAD_H)
    g = s.poly([(11, 15), (25, 15), (23, 31), (13, 31)])
    glow(s, g, s.ell(18, 25, 5, 6), flame(s, 18, 29, 8, f))
    for a, b in (((11, 15), (13, 31)), ((25, 15), (23, 31)), ((18, 15), (18, 17))):
        s.put(s.line(a, b), BRASS[3])
    part(s, s.poly([(8, 14), (13, 8), (23, 8), (28, 14)]), IRON)
    part(s, s.rect(16, 4, 20, 7), IRON)
    part(s, s.rect(12, 32, 24, 34), BRASS)
    return s


def jar(f=0):
    """One of Mott's. What is in it hums."""
    s = K.Spr(W, HEAD_H)
    g = s.blob([(11, 33), (10, 20), (13, 15), (23, 15), (26, 20), (25, 33)])
    motes = [[(15, 27), (21, 22), (18, 30)], [(16, 25), (20, 24), (19, 31)], [(15, 24), (21, 26), (17, 30)]][f % 3]
    core = s.px(*[(x + i, y + j) for x, y in motes for i in (0, 1) for j in (0, 1)])
    glow(s, g, s.ell(18, 26, 6, 6), core)
    s.put(s.line((13, 19), (12, 22), (12, 26)), GL[4])
    part(s, s.rect(12, 11, 24, 14), WOOD)
    part(s, s.rect(13, 15, 23, 16), K.BONE, 3, 4, 2)
    return s


def globe(f=0):
    """A glass ball in a brass ring that turns, if one blows."""
    s = K.Spr(W, HEAD_H)
    ring = s.ell(18, 18, 13, 13) & ~s.ell(18, 18, 11, 11)
    part(s, ring, BRASS)
    g = s.ell(18, 18, 9, 9)
    glow(s, g, s.ell(18, 19, 6.5, 6.5), s.ell(18 + (0, 1, -1)[f % 3] * 0.5, 20, 2.6, 2.8))
    s.put(s.line((13, 13), (12, 16)), GL[5])
    part(s, s.rect(16, 29, 19, 34), BRASS)
    part(s, s.rect(16, 3, 19, 5), BRASS)
    return s


def lighthouse(f=0):
    """The False Harbour's tower, as tall as a child: the longest head there is."""
    s = K.Spr(HEAD)
    t = s.poly([(18, 46), (21, 18), (27, 18), (30, 46)])
    s.put(R.dilate(t), INK)
    s.put(t, K.BONE[3])
    s.put(s.poly([(25, 18), (27, 18), (30, 46), (26, 46)]), K.BONE[2])
    for y in (22, 30, 38):
        s.put(t & s.rect(0, y, 47, y + 3), CRIMSON[3])
        s.put(t & s.rect(26, y, 47, y + 3), CRIMSON[2])
    s.put(s.rect(23, 42, 25, 46), INK)
    g = s.rect(20, 9, 28, 16)
    w = (3, 1, -3)[f % 3]
    glow(s, g, s.rect(21, 10, 27, 16), s.rect(23 + w // 2, 11, 25 + w // 2, 15))
    part(s, s.rect(17, 16, 31, 17), IRON, 3, 5, 2)
    part(s, s.poly([(18, 8), (22, 4), (26, 4), (30, 8)]), CRIMSON)
    part(s, s.rect(23, 1, 25, 3), BRASS)
    return s


def prism(f=0):
    """Broken off the ceiling of Glimmerdeep, and as it fell it stayed: nothing about it is straight."""
    s = K.Spr(HEAD)
    g = s.poly([(39, 5), (42, 16), (31, 33), (25, 40), (17, 37), (17, 29), (27, 13)])
    glow(s, g, s.poly([(37, 9), (38, 16), (28, 32), (21, 34), (21, 29), (30, 15)]), s.poly([(33 + f % 2, 14), (32, 21), (23, 33 - f % 2), (26, 22)]))
    s.put(s.line((39, 5), (29, 24), (25, 40)) | s.line((27, 13), (29, 24)) | s.line((42, 16), (29, 24)), GL[1])
    sm = s.poly([(13, 20), (18, 27), (20, 37), (14, 36), (9, 27)])
    glow(s, sm, s.poly([(13, 24), (16, 29), (16, 34), (12, 28)]))
    part(s, s.poly([(17, 46), (19, 40), (28, 38), (31, 46)]), IRON)
    return s


def paper(f=0):
    """Folded from a letter, wide as a tray; one can still read "yours"."""
    s = K.Spr(HEAD)
    g = s.blob([(4, 32), (9, 25), (18, 22), (30, 22), (39, 25), (44, 32), (39, 39), (30, 42), (18, 42), (9, 39)])
    glow(s, g, s.ell(24, 33, 14, 6.5), s.ell(24, 34 - (f % 3 == 1), 3, 3.4))
    for k in (-16, -10, -4, 4, 10, 16):
        s.put(s.line((24 + k * 5 // 8, 22), (24 + k * 9 // 8, 32), (24 + k * 5 // 8, 42)) & g, GL[1])
    part(s, s.rect(16, 19, 32, 21), WOOD)
    part(s, s.rect(22, 15, 26, 18), WOOD)
    part(s, s.rect(16, 43, 32, 46), WOOD)
    return s


def kiln_door(f=0):
    s = K.Spr(W, HEAD_H)
    m = s.poly([(8, 34), (8, 15), (12, 9), (24, 9), (28, 15), (28, 34)])
    s.put(R.dilate(m), INK)
    s.solid(m, IRON, tones=(1, 2, 3, 4), radius=4)
    g = s.poly([(12, 30), (12, 18), (15, 14), (21, 14), (24, 18), (24, 30)])
    h = (0, 2, 1)[f % 3]
    glow(s, g, s.blob([(13, 30), (14, 22), (18, 19 - h), (22, 22), (23, 30)]), s.blob([(15, 30), (16, 25), (18 + h // 2, 23 - h), (20, 26), (21, 30)]))
    for x in (15, 18, 21):
        s.put(s.rect(x, 15, x, 30), IRON[1])
    s.put(s.rect(12, 24, 24, 24), IRON[1])
    for x, y in ((10, 18), (10, 28), (26, 18), (26, 28)):
        s.put(s.rect(x, y, x, y + 1), BRASS[4])
    part(s, s.rect(16, 4, 20, 8), IRON)
    return s


def weathercock(f=0):
    """A lantern under a cock that has made up its mind."""
    s = K.Spr(W, HEAD_H)
    g = s.poly([(13, 21), (23, 21), (22, 32), (14, 32)])
    glow(s, g, s.ell(18, 28, 3.6, 4), flame(s, 18, 31, 6, f))
    part(s, s.poly([(10, 20), (15, 16), (21, 16), (26, 20)]), BRASS)
    part(s, s.rect(13, 32, 23, 34), BRASS)
    s.put(s.rect(17, 11, 18, 15), INK)
    s.put(s.rect(18, 11, 18, 15), IRON[4])
    c = s.blob([(9, 3), (12, 7), (17, 8), (21, 5), (22, 2), (25, 3), (27, 5), (24, 7), (22, 11), (16, 12), (11, 10)])
    s.put(R.dilate(c), INK)
    s.put(c, CRIMSON[3])
    s.put(c & ~R.shift(c, 0, 1), CRIMSON[4])
    s.put(s.blob([(9, 3), (12, 7), (14, 10), (10, 9)]) & c, BRASS[3])
    s.put(s.rect(26, 5, 28, 5), BRASS[4])
    s.put(s.rect(24, 4, 24, 4), INK)
    return s


def moon_dial(f=0):
    s = K.Spr(W, HEAD_H)
    NIGHT = K.ramp("161430", "262848", "3e4468", "60688e", "9098b8", "ccd2e4")
    part(s, s.ell(18, 18, 13, 13), NIGHT, 2, 4, 1)
    g = s.ell(18, 18, 9.5, 9.5) & ~s.ell(22, 15, 7.6, 7.6)
    glow(s, g, s.ell(16, 20, 8, 8) & g, s.ell(14, 23, 2.6 + 0.4 * (f % 3 == 1), 2.6))
    for x, y in ((18, 7), (29, 18), (18, 29), (7, 18)):
        s.put(s.rect(x, y, x, y), BRASS[5])
    for x, y in ((23, 13), (25, 18), (21, 17)):
        s.put(s.px((x + (f % 3 == 2) * (x == 25), y)), GL[4])
    part(s, s.rect(15, 31, 21, 34), NIGHT, 3, 4, 2)
    return s


def night_light(f=0):
    """A shade with something cut into it, for somebody who should have been asleep for an hour."""
    s = K.Spr(W, HEAD_H)
    g = s.poly([(14, 10), (22, 10), (28, 28), (8, 28)])
    glow(s, g, s.ell(18, 22, 7, 7), s.ell(18, 24, 2.4, 2.4))
    s.put(s.rect(0, 26, 35, 28) & g, GL[1])
    star = s.px((13, 20), (12, 21), (13, 21), (14, 21), (13, 22))
    moon = s.ell(22, 18, 2.6, 2.6) & ~s.ell(23.4, 17, 2.2, 2.2)
    s.put(star | moon, GL[5])
    part(s, s.rect(15, 7, 21, 9), K.BONE)
    part(s, s.rect(16, 29, 20, 31), K.BONE)
    part(s, s.ell(18, 33, 6, 1.6), K.BONE)
    return s


def kettle(f=0):
    s = K.Spr(W, HEAD_H)
    h = s.ell(18, 13, 7.5, 8) & ~s.ell(18, 14, 5.5, 6.5) & s.rect(0, 0, 35, 13)
    part(s, h, WOOD)
    b = s.blob([(9, 32), (8, 24), (12, 17), (24, 17), (28, 24), (27, 32)])
    s.put(R.dilate(b), INK)
    s.solid(b, K.ramp("2a1830", "54303a", "8c5044", "bc7c50", "e0b070", "f8e0a8"), tones=(1, 2, 3, 4), radius=5)
    sp = s.limb([(26, 27), (30, 23), (32, 19)], 2.0, 1.2)
    part(s, sp, K.ramp("2a1830", "54303a", "8c5044", "bc7c50", "e0b070", "f8e0a8"))
    g = s.ell(18, 25, 5.5, 5)
    glow(s, g, s.ell(18, 26, 4, 3.5), flame(s, 18, 28, 5, f))
    part(s, s.rect(14, 14, 22, 16), K.ramp("2a1830", "54303a", "8c5044", "bc7c50", "e0b070", "f8e0a8"))
    part(s, s.rect(17, 12, 19, 13), BRASS)
    part(s, s.rect(12, 33, 24, 34), IRON)
    return s


def patience(f=0):
    """The cart's lamp, small: round shoulders, a big glass, a ring to hang it up that nobody ever uses."""
    s = K.Spr(W, HEAD_H)
    g = s.blob([(12, 30), (9, 23), (12, 14), (24, 14), (27, 23), (24, 30)])
    glow(s, g, s.ell(18, 24, 6.5, 6), flame(s, 18, 29, 9, f))
    for x in (12, 18, 24):
        top, foot = (14, 30)
        s.put(s.line((x, top), (18 + (x - 18) * 3 // 2, 22), (x, foot)) & g, BRASS[2])
    part(s, s.blob([(8, 14), (11, 8), (18, 6), (25, 8), (28, 14)]) & s.rect(0, 0, 35, 13), BRASS)
    ring = s.ell(18, 4, 3, 3) & ~s.ell(18, 4, 1.4, 1.4)
    part(s, ring, IRON, 4, 5, 3)
    part(s, s.rect(11, 31, 25, 34), BRASS, 3, 4, 1)
    return s


# --- what hangs: drawn 13x20, its first row on the hook ------------------------------------------------
HW, HH = 13, 20
HUNG_W, HUNG_H = 16, 23
# Columns and rows that are drawn twice: a thing that hangs has to be told from afar.
WIDER = {"ribbon": ((4, 8), (7, 12)), "chime": ((3, 9), (8, 9)), "bird_house": ((4, 8), (8, 11)), "bell": ((5, 7), (8, 11)),
         "flower_pot": ((4, 8), (11, 13)), "dried_fish": ((5, 7), (8, 10)), "bottle": ((5, 7), (8, 12)), "spoons": ((4, 8), (6, 7)),
         "old_boot": ((5, 9), (7, 12)), "pennant": ((4, 8), (5, 10)), "mittens": ((2, 9), (10, 12))}


def larger(key, s):
    """Two columns and two rows more; what it hangs by stays in the middle."""
    cols, rows = WIDER[key]
    a = s.rgba
    for c in sorted(cols, reverse=True):
        a = np.concatenate([a[:, :c + 1], a[:, c:]], axis=1)
    for r in sorted(rows, reverse=True):
        a = np.concatenate([a[:r + 1], a[r:]], axis=0)
    out = np.zeros((HUNG_H, HUNG_W, 4), np.uint8)
    out[:a.shape[0], :a.shape[1]] = a
    return out


def chime(f=0):
    s = K.Spr(HW, HH)
    s.put(s.rect(6, 0, 6, 2), LEATHER[3])
    part(s, s.rect(2, 3, 10, 4), WOOD)
    sway = (0, 1, 0, -1)[f % 4]
    for x, n, r in ((2, 9, STEEL), (4, 12, TEAL), (6, 8, STEEL), (8, 13, NAVY), (10, 9, STEEL)):
        y = 6
        s.put(s.rect(x, 5, x, 5), LEATHER[3])
        m = s.rect(x, y, x, y + n - 1)
        s.put(R.shift(m, 1, 0), INK)
        s.put(m, r[4])
        s.put(s.rect(x, y + n - 2, x, y + n - 1), r[2])
    if sway:
        s.put(s.rect(6 + sway, 15, 6 + sway, 16), BRASS[4])
    return s


def ribbon(f=0):
    s = K.Spr(HW, HH)
    d = (0, 1, 1, 0)[f % 4]
    part(s, s.poly([(4, 4), (7, 4), (8 + d, 15), (5 + d, 17), (3, 14)]), CRIMSON)
    part(s, s.poly([(6, 4), (9, 4), (11, 11 + d), (8, 13)]), CRIMSON, 4, 5, 2)
    part(s, s.rect(4, 1, 8, 4), CRIMSON, 4, 5, 3)
    return s


def bird_house(f=0):
    s = K.Spr(HW, HH)
    s.put(s.rect(6, 0, 6, 3), LEATHER[3])
    part(s, s.rect(3, 9, 9, 16), WOOD)
    part(s, s.poly([(1, 9), (6, 3), (11, 9)]), MOSS)
    s.put(s.ell(6, 12, 1.7, 1.7), INK)
    if f % 4 in (1, 2):
        s.put(s.rect(6, 12, 7, 12), GOLD[4])
    part(s, s.rect(5, 17, 7, 17), WOOD, 4, 5, 3)
    return s


def _cord(s, y=3):
    s.put(s.rect(6, 0, 6, y), LEATHER[3])


def bell(f=0):
    s = K.Spr(HW, HH)
    _cord(s)
    d = (0, 1, 0, -1)[f % 4]
    m = s.blob([(2 + d, 14), (4, 10), (4, 6), (6, 4), (8, 6), (9, 10), (11 + d, 14)])
    part(s, m, BRASS)
    part(s, s.rect(2 + d, 14, 10 + d, 14), BRASS, 4, 5, 3)
    part(s, s.rect(6 + d, 16, 7 + d, 17), IRON)
    return s


def flower_pot(f=0):
    s = K.Spr(HW, HH)
    s.put(s.line((6, 0), (2, 8)) | s.line((6, 0), (10, 8)), LEATHER[3])
    part(s, s.poly([(2, 10), (10, 10), (9, 16), (4, 16)]), RUST)
    part(s, s.rect(1, 9, 11, 10), RUST, 4, 5, 2)
    for x, y in ((3, 7), (6, 6), (9, 7)):
        part(s, s.ell(x, y, 1.6, 1.4), MOSS, 3, 4, 2)
    for x, y in ((3, 5), (7, 4), (10, 5)):
        s.put(s.rect(x, y, x, y), (CRIMSON, GOLD, CRIMSON)[x % 3][4])
    s.put(s.line((2, 16), (1 + f % 2, 18)), MOSS[3])
    return s


def dried_fish(f=0):
    s = K.Spr(HW, HH)
    _cord(s, 2)
    m = s.blob([(6, 15), (3, 10), (4, 5), (6, 3), (8, 5), (10, 10)])
    t = s.poly([(6, 14), (2, 18), (10, 18)])
    part(s, t, STEEL, 2, 3, 1)
    part(s, m, STEEL, 3, 4, 2)
    s.put(s.rect(5, 6, 5, 6), INK)
    s.put(s.line((5, 9), (8, 9)) | s.line((5, 11), (8, 11)), STEEL[1])
    return s


def bottle(f=0):
    s = K.Spr(HW, HH)
    _cord(s, 2)
    part(s, s.rect(5, 2, 7, 4), WOOD)
    b = s.blob([(3, 17), (3, 10), (5, 7), (5, 5), (7, 5), (8, 7), (10, 10), (10, 17)])
    part(s, b, NAVY, 3, 4, 2)
    s.put(s.rect(4, 10, 4, 14), NAVY[5])
    s.put(s.rect(6 + f % 2, 13, 8, 15) & b, NAVY[4])
    return s


def spoons(f=0):
    s = K.Spr(HW, HH)
    part(s, s.rect(2, 2, 10, 3), WOOD)
    s.put(s.rect(6, 0, 6, 1), LEATHER[3])
    for x, y, r in ((2, 9, STEEL), (6, 12, BRASS), (10, 8, WOOD)):
        x += (f % 4 == 1) * (x == 6)
        s.put(s.rect(x, 4, x, y), INK)
        s.put(s.rect(x, 5, x, y), r[3])
        part(s, s.ell(x, y + 3, 1.5, 2.2), r, 3, 4, 2)
    return s


def old_boot(f=0):
    s = K.Spr(HW, HH)
    _cord(s, 4)
    m = s.poly([(3, 5), (8, 5), (8, 12), (11, 14), (11, 17), (3, 17)])
    part(s, m, LEATHER, 2, 3, 1)
    s.put(s.rect(3, 17, 11, 17), LEATHER[1])
    for y in (8, 10):
        s.put(s.rect(6, y, 8, y), K.BONE[3])
    s.put(s.rect(10, 15, 10, 15), INK)
    return s


def pennant(f=0):
    s = K.Spr(HW, HH)
    part(s, s.rect(2, 1, 10, 2), WOOD)
    d = (0, 1, 1, 0)[f % 4]
    m = s.poly([(3, 3), (9, 3), (9, 12), (6 + d, 17), (3, 12)])
    part(s, m, NAVY, 3, 4, 2)
    s.put(s.ell(6, 7, 1.6, 1.6), GOLD[4])
    return s


def mittens(f=0):
    s = K.Spr(HW, HH)
    s.put(s.line((6, 0), (3, 4)) | s.line((6, 0), (9, 5)), LEATHER[3])
    for x, y in ((3, 5), (9, 7)):
        part(s, s.rect(x - 2, y, x + 1, y + 1), K.BONE, 4, 5, 3)
        part(s, s.blob([(x - 2, y + 3), (x + 1, y + 3), (x + 2, y + 7), (x, y + 10), (x - 2, y + 8)]), CRIMSON)
    return s


# Where the hooks are, from the middle of the post: the builder's to the right, then left, then farther out.
HOOKS = (16, -16, 28, -28)
BAR_W = 66


def bar(n):
    """The bar below the head, for so many things, 66x6, the post in its middle."""
    s = K.Spr(BAR_W, 6)
    x0, x1 = {1: (0, 16), 2: (-16, 16), 3: (-16, 28), 4: (-28, 28)}[n]
    x0, x1 = x0 + BAR_W // 2, x1 + BAR_W // 2
    part(s, s.rect(x0, 2, x1, 3), IRON, 3, 5, 2)
    return s


# --- a post nobody lit for a long time ---------------------------------------------------------------
DEAD_W, DEAD_H = 52, 72
COLD = K.ramp("15132a", "1e1b33", "2a2a45", "3a3c58", "545a76", "6a708a")
# What the towns of a region set their posts of: shaft, foot, and what grows or lies on it.
REGIONS = {
    "ruins": (RUST, STONE, MOSS), "crystal": (STEEL, K.ramp("141a38", "1f2c56", "2f4a7c", "4a74a4", "7fb0cc", "c8ecee"), TEAL),
    "foundry": (RUST, K.ramp("1b1424", "33222e", "52343a", "7a4c44", "a67456", "d0a878"), K.ramp("1b1830", "26243a", "383648", "504e5c", "6e6c76", "93919a")),
    "gale": (K.ramp("1f2036", "36405a", "566a7e", "80989c", "b0c4b4", "dfe6cc"), K.ramp("2e2638", "5a4a54", "8c7870", "b8a68c", "dccdaa", "f6ecd0"), K.ramp("2a1c38", "5a3450", "94566a", "c48488", "e6b4a6", "f8dcc8")),
    "tide": (RUST, K.ramp("2a1830", "54304a", "8a505a", "b87c70", "dcae94", "f4dcc0"), K.ramp("102430", "1c4440", "34685a", "5c9478", "94c09c", "d0e4c4")),
    "dusk": (K.ramp("161430", "262848", "3e4468", "60688e", "9098b8", "ccd2e4"), SLATE, VIOLET),
    "eaves": (WOOD, K.ramp("241826", "42303a", "665050", "8e7668", "b8a48c", "dccfb4"), K.ramp("3a3440", "5e5660", "868088", "aca8a8", "cccac4", "e8e6dc")),
}


def dead(region, why="", mended=False):
    """The post as one finds it, floor on its last row, 52x72. `why` shows from afar what ails it."""
    shaft, stone, growth = REGIONS[region]
    s = K.Spr(DEAD_W, DEAD_H)
    # (Drawn with a long shaft; `shorter` takes what is too much of it out again.)
    lean = 9 if why == "crooked" and not mended else 0
    mid = 26

    def at(y):                                  # how far over it is at row y
        return int(round(lean * max(0, 62 - y) / 44))

    f = s.poly([(17, 70), (19, 62), (33, 62), (35, 70)])
    s.put(R.dilate(f), INK)
    s.solid(f, stone, tones=(1, 2, 3), radius=4)
    m = R.empty(s.w, s.h)
    for y in range(32, 62):
        m |= s.rect(mid - 2 + at(y), y, mid + 1 + at(y), y)
    part(s, m, shaft, 2, 3, 1)
    for y in (40, 52):
        part(s, s.rect(mid - 4 + at(y), y, mid + 3 + at(y), y + 1), shaft, 3, 4, 2)
    d = at(24)
    g = s.poly([(mid - 7 + d, 16), (mid + 7 + d, 16), (mid + 5 + d, 29), (mid - 5 + d, 29)])
    s.put(R.dilate(g) & ~g, INK)
    s.put(g, COLD[1])
    s.put(s.poly([(mid + 1 + d, 16), (mid + 5 + d, 16), (mid - 1 + d, 29), (mid - 4 + d, 29)]) & g, COLD[2])
    if not mended:
        s.put(s.line((mid - 5 + d, 17), (mid - 2 + d, 22), (mid - 4 + d, 27)), COLD[4])
    for a in (-7, 7):
        s.put(s.line((mid + a + d, 16), (mid + a * 5 // 7 + d, 29)), shaft[3])
    part(s, s.poly([(mid - 10 + d, 15), (mid - 5 + d, 9), (mid + 4 + d, 9), (mid + 9 + d, 15)]), shaft, 2, 3, 1)
    part(s, s.rect(mid - 2 + d, 5, mid + 1 + d, 8), shaft, 3, 4, 2)
    part(s, s.rect(mid - 6 + d, 30, mid + 5 + d, 31), shaft, 3, 4, 2)
    # the plate one reads
    p = s.rect(mid - 5 + at(46), 44, mid + 4 + at(46), 48)
    part(s, p, BRASS, 2, 3, 1)
    s.put(s.rect(mid - 3 + at(46), 46, mid + (0 if why == "named" else 2) + at(46), 46), BRASS[0])
    # a little of the region on its foot
    c = s.blob([(16, 70), (18, 64), (23, 62), (25, 65), (22, 68), (21, 70)]) & R.dilate(f)
    s.put(c, growth[2])
    s.put(c & ~R.shift(c, 0, 1), growth[3])
    if mended:
        return s
    if why == "nested":
        n = s.blob([(mid - 9 + d, 12), (mid - 6 + d, 4), (mid + 1 + d, 1), (mid + 8 + d, 5), (mid + 10 + d, 12), (mid + d, 14)])
        s.put(R.dilate(n), INK)
        s.solid(n, EARTH, tones=(1, 2, 3, 4), radius=4)
        for a, b in (((mid - 9 + d, 9), (mid - 13 + d, 6)), ((mid + 8 + d, 6), (mid + 13 + d, 3)), ((mid - 2 + d, 3), (mid - 5 + d, 0))):
            s.put(s.line(a, b), EARTH[3])
        for x in (mid - 2, mid + 3):
            s.put(s.rect(x + d, 8, x + d, 9), GOLD[4])
    if why == "choked":
        v = s.limb([(mid - 12, 71), (mid - 3, 62), (mid + 5, 52), (mid - 5, 42), (mid + 6, 32), (mid - 8, 24), (mid + 2, 14), (mid + 10, 20)], 2.0, 1.2)
        s.put(R.dilate(v) & ~v, INK)
        s.put(v, MOSS[1])
        s.put(v & ~R.shift(v, 0, 1), MOSS[2])
        for x, y in ((mid + 7, 50), (mid - 8, 40), (mid + 9, 31), (mid - 10, 21), (mid + 11, 18), (mid, 11)):
            part(s, s.ell(x, y, 2.4, 1.8), MOSS, 3, 4, 2)
    if why == "shy":                            # one spark, as far back in the glass as it gets
        s.put(s.rect(mid + 1 + d, 25, mid + 2 + d, 27), EMBER[2])
        s.put(s.rect(mid + 1 + d, 26, mid + 1 + d, 27), EMBER[4])
    if why == "dry":
        s.put(s.rect(mid - 3 + d, 27, mid + 2 + d, 28), EARTH[1])
        s.put(s.line((mid - 1 + d, 24), (mid - 1 + d, 27)), COLD[5])
        s.put(s.line((mid + 9, 17), (mid + 11, 22), (mid + 4, 32)), COLD[3])
    return s


def shorter(s, row=53, n=8):
    """The same post with less of a shaft: no lamp that is built is lower than what stood there."""
    a = s.rgba
    return np.concatenate([np.zeros((n, a.shape[1], 4), np.uint8), a[:row], a[row + n:]], axis=0)


def pool():
    """What a lamp throws on the ground and the wall behind it, 192x120, grey, in steps: dyed by the game. Behind everybody,
    and deeper rather than brighter than what is there: pale foes stand before it, too."""
    h, w = 120, 192
    y, x = np.mgrid[0:h, 0:w]
    d = np.hypot((x - 95.5) / 95, (y - 59.5) / 59)
    a = np.zeros((h, w, 4), np.uint8)
    a[..., :3] = 168
    step = np.floor(np.clip(1.0 - d, 0, 1) * 7 + ((x + y) % 2) * 0.5)
    a[..., 3] = (np.clip(step, 0, 6) * 38).astype(np.uint8)
    return a


def drop(f=0):
    """A light by itself, for the strip: 24x24."""
    s = K.Spr(24)
    glow(s, s.ell(12, 12, 9, 9), s.ell(12, 13, 6.5, 6.5), flame(s, 12, 16, 8, f))
    return s


def page():
    """A few words: the last picture of the strip."""
    s = K.Spr(24)
    part(s, s.rect(4, 5, 19, 19), K.BONE, 4, 5, 3)
    for y, x in ((8, 16), (11, 17), (14, 13)):
        s.put(s.rect(7, y, x, y), K.BONE[1])
    return s


def knot():
    """A knot of the vine, 20x20."""
    s = K.Spr(20)
    for pts in ([(1, 18), (6, 12), (12, 14), (18, 18)], [(3, 5), (8, 10), (15, 8), (18, 3)], [(10, 19), (9, 12), (12, 4)]):
        v = s.limb(pts, 1.5, 1.0)
        s.put(R.dilate(v) & ~s.alpha, INK)
        s.put(v, MOSS[2])
    b = s.blob([(5, 10), (8, 6), (13, 7), (15, 11), (12, 15), (7, 15)])
    s.put(R.dilate(b), INK)
    s.solid(b, MOSS, tones=(1, 2, 3), radius=3)
    s.put(s.line((8, 9), (11, 11), (9, 13)), MOSS[4])
    return s


def moth(f):
    """Pale, and small enough not to be a foe: 7x7, wings up or flat."""
    s = K.Spr(7)
    w = K.ramp("2a2438", "4e4660", "7c748c", "aca4b0", "d8d0c8", "f4ecd8")
    s.stamp([["a.....a", "ba...ab", ".ba.ab.", "..bcb..", "...c..."], ["", "", "aab.baa", ".abcba.", "...c..."]][f], 0, 1, {"a": w[4], "b": w[3], "c": w[1]})
    return s


def left_things(k):
    """A bundle, a box, something in the grass: what lies about a lamp that was somebody's, 20x16."""
    s = K.Spr(20, 16)
    if k == 0:
        part(s, s.rect(5, 8, 14, 14), WOOD)
        part(s, s.rect(4, 6, 15, 8), WOOD, 4, 5, 3)
        s.put(s.rect(9, 10, 10, 11), BRASS[4])
    elif k == 1:
        b = s.blob([(4, 14), (5, 9), (9, 6), (14, 8), (16, 14)])
        s.put(R.dilate(b), INK)
        s.solid(b, K.ramp("231c36", "463a52", "6c5a66", "98848a", "c4b4a8", "e8dcc4"), tones=(1, 2, 3, 4), radius=3)
        part(s, s.rect(8, 4, 11, 6), CRIMSON)
    else:
        part(s, s.poly([(3, 14), (5, 10), (15, 10), (17, 14)]), K.BONE, 3, 4, 2)
        s.put(s.rect(7, 12, 13, 12), K.BONE[1])
        part(s, s.rect(9, 6, 10, 9), BRASS)
    return s


# In the order of `logic/lamps/parts.rs`: append only.
FEET = [("iron_post", iron_post), ("cut_stone", cut_stone), ("branch", branch), ("milestone", milestone), ("crystal_stem", crystal_stem),
        ("flue_pipe", flue_pipe), ("spindle", spindle), ("bollard", bollard), ("plumb_pillar", plumb_pillar), ("table_leg", table_leg)]
HEADS = [("street", street), ("jar", jar), ("paper", paper), ("globe", globe), ("prism", prism), ("kiln_door", kiln_door),
         ("weathercock", weathercock), ("lighthouse", lighthouse), ("moon_dial", moon_dial), ("night_light", night_light),
         ("kettle", kettle), ("patience", patience)]
HUNG = [("ribbon", ribbon), ("chime", chime), ("bird_house", bird_house), ("bell", bell), ("flower_pot", flower_pot), ("dried_fish", dried_fish),
        ("bottle", bottle), ("spoons", spoons), ("old_boot", old_boot), ("pennant", pennant), ("mittens", mittens)]


def lamp_at_home():
    """A jar of light on a stone of the road, small enough for a corner; 24x48, for the lodging."""
    from own_lamps_art import _dye
    s = K.Spr(24, 48)
    a = s.poly([(3, 46), (4, 37), (19, 37), (20, 46)])
    s.put(R.dilate(a), INK)
    s.solid(a, STONE, tones=(1, 2, 3, 4), radius=4)
    s.put(s.rect(4, 37, 19, 37), STONE[5])
    b = s.poly([(6, 36), (7, 27), (16, 27), (17, 36)])
    s.put(R.dilate(b) & ~a, INK)
    s.solid(b, STONE, tones=(1, 2, 3, 4), radius=4)
    c = s.blob([(4, 46), (4, 40), (8, 37), (11, 38), (8, 41), (7, 46)]) & a
    s.put(c, MOSS[3])
    s.put(c & ~R.shift(c, 0, 1), MOSS[4])
    s.over(_dye(jar(0).rgba, K.EMBER)[0], -6, -9)
    return s


FURNISH = {"lamp_at_home": lamp_at_home}
