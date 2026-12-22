"""Hushmote (16x16): a pale teal wisp called out of the piper's pipe. One round flame with a curling
tail, one glow, two slit eyes that show where it is going."""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.gale_kit import WISP

CELL = 16
C = K.hx("8cf4e4")      # bright enough for enemies.glow_overlay
WHITE = K.hx("e6fff4")
KEY = {"d": WISP[2], "b": WISP[3], "a": WISP[4], "c": C, "w": WHITE, "k": K.INK}

BODY = ("...aaaa..",
        "..aaccca.",
        ".aacccccc",
        "baacckcka",
        "baacckcka",
        "bbaacccca",
        "bbaaaaaaa",
        ".bbbaaab.",
        "..dbbbb..")
SWOLLEN = ("...aaaa...",
           ".aaccccaa.",
           "aacwwwwcca",
           "acwwwkwkwc",
           "acwwwkwkwc",
           "acwwwwwwwc",
           "aacwwwwwca",
           "baacwwwca.",
           ".baacccaa.",
           "..bbaaa...")
CRACKED = ("...aaaka...",
           ".aaccckca..",
           ".acwwkwwca.",
           "aacwwwkwwca",
           "kkcwwkkwwkk",
           "ackkkkkkkwc",
           "aacwkkwwwca",
           "baacwkwwca.",
           ".baackcca..",
           "..bkkaaa...")
LONG = ("...aaaaa..",
        ".aaccccca.",
        "aaccwwkwka",
        "aaccwwkwka",
        ".bacccccc.",
        "..bbbaa...")
SAD = ("..aaaaa..",
       ".aaaaaaa.",
       "baaaaaaaa",
       "bakkakkaa",
       "bbaaaaaaa",
       "dbbbaaab.",
       ".ddbbbb..")
# the four pieces of the burst shell, clockwise from the upper left; they shrink as they fly
SHARDS = ((("..aa", ".acw", "acw.", "aw.."), ("aa..", "wca.", ".wca", "..wa"), ("..wb", ".wcb", "wcb.", "bb.."),
           ("bw..", "bcw.", ".bcw", "..bb")),
          ((".aa", "acw", "aw."), ("aa.", "wca", ".wa"), (".wb", "wcb", "bb."), ("bw.", "bcw", ".bb")),
          (("ac", "a."), ("ca", ".a"), (".b", "ab"), ("b.", "ba")))


def mote(art, x, y, *tongues):
    """tongues: licks of the flame behind the body, each from the root to the tip."""
    s = K.Spr(CELL)
    for pts in tongues:
        m = s.limb(pts, 3.0, 0.7)
        s.put(m, WISP[3])
        s.put(m & R.shift(m, -1, 0) & R.shift(m, 0, 1), WISP[4])
    s.stamp(art, x, y, KEY)
    s.outline()
    return s


def deaths():
    """The shell cracks and pops into four curved shards."""
    out = [mote(CRACKED, 2, 3)]
    for art, at in zip(SHARDS, (((2, 2), (10, 2), (10, 9), (2, 9)), ((1, 2), (12, 2), (12, 10), (1, 10)),
                                ((1, 5), (13, 5), (12, 12), (2, 12)))):
        s = K.Spr(CELL)
        for piece, (x, y) in zip(art, at):
            s.stamp(piece, x, y, KEY)
        s.outline()
        out.append(s)
    return out


def frames():
    fly = [mote(BODY, 4, 4 - (0, 1, 1, 0)[i], ((7, 8), (5.0, 4.6), tip))
           for i, tip in enumerate(((2.6, 2.6), (3.4, 1.6), (5.6, 1.6), (4.4, 2.6)))]
    wind = [mote(SWOLLEN, 3, 4, ((7, 8), (5.4, 5.0), (3.2, 2.8))), mote(SWOLLEN, 3, 3, ((7, 8), (6, 5.0), (6.4, 2.6)))]
    dart = [mote(LONG, 5, 5, ((8, 7), (4, 6.4), (1.2, 5.2)), ((8, 9), (5, 9.4), (3.0, 10.6))),
            mote(LONG, 5, 5, ((8, 7), (5, 6.4), (3.0, 4.6)), ((8, 9), (4, 9.4), (1.2, 9.8)))]
    hurt = [mote(SAD, 3, 6, ((8, 9), (10.6, 5.4), (13.4, 4.4)))]
    return {"fly": fly, "windup": wind, "dart": dart, "hurt": hurt, "death": deaths()}


ENEMIES = {"hushmote": frames}
