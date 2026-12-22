"""Sparkmite (16x16): a plump brass tick that carries a live coal for an abdomen.

Tiny class: one shape, one glow, no limbs. Every frame is placed by hand. The dark head with its one
pale eye leads, the coal trails, one pair of smoky wing blades stands over the shell: that says what
it is and where it is going, and no pickup, spark or shot has an eye. The coal tells its mood: a
small amber one in flight, a swollen white one before the dart, a short tail during it.
"""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.cinder_kit import ASH, BRASS as B, IRON as I

CELL = 16
E = K.EMBER
KEY = {"1": B[1], "2": B[2], "3": B[3], "4": B[4], "5": B[5], "k": I[0], "i": I[1], "I": I[2], "e": K.BONE[4],
       "a": E[2], "o": E[3], "y": E[4], "w": E[5], "g": ASH[2], "W": ASH[4], "V": ASH[5], "r": E[1]}

BODY = ("...344....",
        "..34453...",
        "oo23334Ii.",
        "yyo222Iiei",
        "wyyo21iiei",
        "oyyo.kiii.",
        ".oo.......")
WING_UP = ("VV...",
           "WWV..",
           ".WWg.",
           "..WWg")
WING_BACK = ("VVVVW.",
             ".gWWWg")


def paste(s, art, x, y, key=KEY):
    """Hand-placed pixels with an ink ring where nothing is drawn yet."""
    m = s.px(*[(x + i, y + j) for j, row in enumerate(art) for i, ch in enumerate(row) if ch != "."])
    s.put(R.dilate(m) & ~m, K.INK)
    s.stamp(art, x, y, key)
    return m


def mite(parts):
    s = K.Spr(CELL)
    for art, x, y in parts:
        paste(s, art, x, y)
    return s


def frames():
    small = tuple(r.replace("w", "y") for r in BODY)
    fly = [mite([(WING_UP, 4, 2), (BODY, 3, 5)]),
           mite([(WING_BACK, 2, 4), (small, 3, 5)]),
           mite([(WING_UP, 4, 2), (small, 3, 5)]),
           mite([(WING_BACK, 2, 4), (BODY, 3, 5)])]
    # the wind-up: tail up, head down, the coal swollen and white, the wings on end
    windup = [mite([(("..VV", ".VW.", "VWW.", "WWg.", "Wg.."), 9, 3),
                    ((".oyyo.....", "oywwyo....", "ywwwwy....", "ywwwwy34..", "oywwyo345.", ".oyyo23345", "..oo2233Ii", ".....22Iei", "......kiei"), 3, 4)]),
              mite([(("V..V", "VW.V", "VWVW", "gWWg", ".gg."), 9, 3),
                    ((".yyyy.....", "yywwyy....", "ywwwwy....", "ywwwwy34..", "yywwyy345.", ".yyyy23345", "..oo2233Ii", ".....22Iei", "......kiei"), 3, 4)])]
    # the dart: everything swept back into one arrow, a hot tail behind it
    dart = [mite([(("VVVVW..", ".gWWWWg"), 4, 4), ((".....3444...", ".aoy344453..", "aoywy2334Ii.", ".aoyy222Iiei", ".....21kiii."), 2, 6)]),
            mite([(("VVVVW..", ".gWWWWg"), 3, 4), ((".....3444...", "aaoy344453..", ".aywy2334Ii.", "aaoyy222Iiei", ".....21kiii."), 2, 6)])]
    # knocked backwards: head up, eye shut, coal dimmed
    hurt = [mite([(("VW..", ".WWg", "..Wg"), 2, 5), (("....kii.", "...Iikki", "..344Iik", ".34453i.", ".23334..", "ooo222..", "oyo21...", "aoa....."), 5, 3)])]
    L = (".34.", "3452", "332.", "21..")
    Q = (".43.", "2445", ".23i", "..ie")
    death = [mite([(L, 2, 4), (("oyyo", "ywwy", "ywwy", "oyyo"), 6, 6), (Q, 10, 4)]),
             mite([(L, 2, 3), (("oyo", "ywy", "oyo"), 7, 8), (Q, 10, 5), (("VWW", ".Wg"), 6, 2)]),
             mite([(("34.", "332", "21."), 2, 7), (("oy.", "oyo"), 6, 12), (("43.", "23i", ".ii"), 10, 9), (("a",), 9, 9)]),
             mite([((".34", "332"), 2, 12), (("oa", "ooa"), 6, 12), (("43", "2i"), 11, 12)])]
    return {"fly": fly, "windup": windup, "dart": dart, "hurt": hurt, "death": death}


ENEMIES = {"sparkmite": frames}
