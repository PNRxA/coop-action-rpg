"""Sparkmite (24x24): a plump brass tick that carries a live coal for an abdomen.

Tiny class: one shape, one glow, no limbs. Every frame is placed by hand. The dark head with its one
pale eye leads, the coal trails, one pair of smoky wing blades stands over the shell: that says what
it is and where it is going, and no pickup, spark or shot has an eye. The coal tells its mood: a
small amber one in flight, a swollen white one before the dart, a hot tail during it, next to nothing afterwards.

How it moves: it has a temper and nothing else. It never holds still; the head decides, the shell follows,
and the coal swings after both of them, always a frame late. Poses are written in the pixels of a 16x16 cell;
the sheet's has 4 px more all round.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.foe_kit import mirrored
from redraw.cinder_kit import ASH, BRASS as B, IRON as I

SPR = canvas(24, 24, 4, 4)
E = K.EMBER
KEY = {"1": B[1], "2": B[2], "3": B[3], "4": B[4], "5": B[5], "k": I[0], "i": I[1], "I": I[2], "e": K.BONE[4],
       "a": E[2], "o": E[3], "y": E[4], "w": E[5], "g": ASH[2], "W": ASH[4], "V": ASH[5], "r": E[1]}

# the three that make it up, and how each of them may be
COAL = {"small": ("oo..", "yyo.", "yyyo", "oyyo", ".oo."),
        "live": ("oo..", "yyo.", "wyyo", "oyyo", ".oo."),
        "mid": (".ooo.", "oyyyo", "oywyo", "oyyyo", ".ooo."),
        "big": (".oyyo.", "oywwyo", "ywwwwy", "ywwwwy", "oywwyo", ".oyyo."),
        "white": ("..yyyy..", ".ywwwwy.", "ywwwwwwy", "ywwwwwwy", "ywwwwwwy", "ywwwwwwy", ".ywwwwy.", "..yyyy.."),
        "dim": ("aa..", "aoa.", "aoo.", "aaa.", ".a.."),
        "out": ("gg..", "gag.", "gaa.", "ggg.", ".g..")}
SHELL = (".344.", "34453", "23334", ".222.", "..21.")
HEAD = ("..Ii.", ".Iiei", ".iiei", "kiii.")
HEAD_SHUT = ("..Ii.", ".Iiii", ".iiee", "kiii.")
HEAD_BACK = ("..Ii.", ".eIii", ".eiii", "kiii.")
DOWN = {"shell": ("34...", "345..", "23345", ".2233", "...22"), "head": ("Ii.", "Iei", "iei", ".ii")}
UP = {"shell": ("..34.", ".3445", "34453", "2333.", ".22.."), "head": (".ii.", "Iiei", "Iiei", ".kk.")}
WING_UP = ("VV...",
           "WWV..",
           ".WWg.",
           "..WWg")
WING_BACK = ("VVVVW.",
             ".gWWWg")
WING_MID = ("VVV..",
            ".WWWg",
            "...Wg")
WING_ON_END = ("..VV", ".VW.", "VWW.", "WWg.", "Wg..")
WING_WIDE = ("V..V", "VW.V", "VWVW", "gWWg", ".gg.")
WING_LIMP = ("..gW.", ".gWWV", "gWWV.")


def cells(art, x, y):
    return [(x + i, y + j, ch) for j, row in enumerate(art) for i, ch in enumerate(row) if ch != "."]


def paste(s, art, x, y, key=KEY):
    """Hand-placed pixels with an ink ring where nothing is drawn yet."""
    m = s.px(*[(a, b) for a, b, _ in cells(art, x, y)])
    s.put(R.dilate(m) & ~m, K.INK)
    s.stamp(art, x, y, key)
    return m


def mite(parts, smoke=()):
    """Parts one over the other, each with its own ring. smoke: single puffs (x, y, size)."""
    s = SPR()
    for art, x, y in parts:
        paste(s, art, x, y)
    for x, y, n in smoke:
        s.put(s.rect(x, y, x + n - 1, y + (n > 1)) & ~s.alpha, ASH[3])
    return s


def one(x=3, y=5, coal="live", lag=(0, 0), wing=(WING_UP, 1, -3), head=HEAD, nod=(0, 0), way=None, **more):
    """It as it flies: (x, y) the corner of the whole. lag: where the coal is behind its place, nod: the head before its."""
    s = SPR()
    shell, hd = (SHELL, head) if way is None else (way["shell"], way["head"])
    place = {None: ((2, 0), (5, 2), (0, 2)), "d": ((3, 1), (6, 4), (0, -1)), "u": ((2, 1), (5, -2), (0, 4))}[
        None if way is None else "d" if way is DOWN else "u"]
    if wing:
        art, wx, wy = wing
        paste(s, art, x + wx, y + wy)
    c = COAL[coal]
    grow = (len(c) - 5) // 2
    body = cells(c, x + place[2][0] + lag[0] - grow, y + place[2][1] + lag[1] - grow)
    body += cells(shell, x + place[0][0], y + place[0][1])
    body += cells(hd, x + place[1][0] + nod[0], y + place[1][1] + nod[1])
    m = s.px(*[(a, b) for a, b, _ in body])
    s.put(R.dilate(m) & ~m, K.INK)
    for a, b, ch in body:
        s.put(s.px((a, b)), KEY[ch])
    for a, b, n, ch in more.get("tail", ()):
        s.put(s.rect(a, b, a + n - 1, b) & ~s.alpha, KEY[ch])
    for a, b, n in more.get("smoke", ()):
        s.put(s.rect(a, b, a + n - 1, b + (n > 1)) & ~s.alpha, ASH[3])
    return s


def deaths():
    """The shell goes off like a chestnut. The coal drops out of it, hops twice, and smokes."""
    L = (".34.", "3452", "332.", "21..")
    Q = (".43.", "2445", ".23i", "..ie")
    BALL = ("oyyo", "ywwy", "ywwy", "oyyo")
    EGG = ("oyo", "ywy", "oyo")
    out = [mite([(WING_WIDE, 8, 0), (("..yyyy..", ".ywwwwy.", "3ywwwwyi", "34wwwwIi", "23wwwwie", ".2ywwyi."), 4, 5)]),
            mite([(L, 1, 4), (BALL, 6, 5), (Q, 11, 4)]),
            mite([(L, 0, 2), (EGG, 7, 7), (Q, 13, 4), (("VWW", ".Wg"), 7, 0)]),
            mite([(("34.", "332", "21."), 0, 6), (("oyo", "yyo"), 7, 13), (("43.", "23i", ".ii"), 14, 8), (("VWg",), 9, 3)]),
            mite([((".34", "332"), 1, 12), (EGG, 8, 9), (("43", "2i"), 14, 13), (("gWV",), 6, 6)], [(4, 8, 1)]),
            mite([((".34", "332"), 1, 13), (("oyo", "ooa"), 9, 13), (("43", "2i"), 14, 13), (("VWg",), 5, 9)], [(10, 9, 2)]),
            mite([((".34", "332"), 1, 13), (("aoa", "aag"), 9, 13), (("43", "2i"), 14, 13), (("VWW",), 5, 14)], [(11, 9, 2), (9, 6, 1)]),
            mite([((".34", "332"), 1, 13), (("gag", "ggg"), 9, 13), (("43", "2i"), 14, 13), (("VWW",), 5, 14)], [(10, 7, 2), (12, 3, 1)])]
    for s in out[3:]:                       # (on the floor, not in it)
        s.rgba = np.roll(s.rgba, -2, axis=0)
    return out


def frames():
    wings = ((WING_UP, 1, -3), (WING_BACK, -1, -1), (WING_MID, 0, -2), (WING_BACK, -1, -1))
    at = ((0, 0), (0, -1), (1, -1), (1, 0), (0, 0), (0, 1), (-1, 1), (-1, 0))
    fly = [one(3 + at[i][0], 5 + at[i][1], "live" if i % 4 < 2 else "small",
               (max(-1, min(1, at[i - 2][0] - at[i][0])), max(-1, min(1, at[i - 2][1] - at[i][1]))), wings[i % 4]) for i in range(8)]
    # The coal goes dull. It looks round at it, shakes it, blows: there.
    fly_look = [one(3, 5, "small", (0, 0), wings[0]), one(3, 5, "dim", (0, 1), wings[1], HEAD_BACK), one(3, 6, "dim", (0, 1), wings[2], HEAD_BACK, (-1, 0)),
                one(4, 5, "dim", (-1, -1), wings[1], HEAD_BACK, smoke=((1, 4, 1),)), one(2, 6, "dim", (1, 1), wings[0], HEAD_BACK, smoke=((0, 3, 1),)),
                one(4, 5, "small", (-1, 0), wings[3], HEAD_BACK), one(3, 4, "mid", (0, 0), (WING_WIDE, 3, -4), HEAD_SHUT, tail=((-1, 3, 1, "y"), (1, 12, 1, "o"))),
                one(3, 5, "live", (0, 1), wings[1])]
    round_it = ("..oo..", ".3yy4.", "344453", "IiikiI", "eiikie", ".iiii.")
    turn = [mirrored(one(3, 5, "small", (1, 0), wings[1]), 12), mite([(WING_WIDE, 6, 1), (round_it, 5, 5)]), one(4, 5, "small", (-1, 1), wings[0])]
    notice = [one(3, 6, "small", (0, 0), wings[1], HEAD_SHUT), one(3, 3, "mid", (0, 1), (WING_WIDE, 3, -4)), one(3, 4, "mid", (0, 0), (WING_ON_END, 2, -5)),
              one(3, 5, "live", (0, 0), wings[1])]
    # Nose down, tail up, and the coal swells until there is more of it than of the mite.
    windup = [one(3, 5, "live", (0, -1), (WING_MID, 1, -2), nod=(0, 1)),
              one(4, 5, "mid", (0, 0), (WING_ON_END, 4, -3), way=DOWN),
              one(4, 5, "big", (0, 0), (WING_ON_END, 5, -3), way=DOWN),
              one(5, 5, "big", (-1, 0), (WING_WIDE, 5, -3), way=DOWN),
              one(5, 6, "white", (0, 0), (WING_WIDE, 6, -4), way=DOWN)]
    flat = (("VVVVW..", ".gWWWWg"), 1, -2)
    low = (("VVVVVW.", "..gWWWg"), 0, -1)
    dart = [one(6, 6, "big", (-2, 0), flat, tail=((-2, 8, 4, "o"), (-3, 9, 5, "y"), (-1, 10, 3, "a"), (-3, 6, 3, "a"))),
            one(4, 6, "mid", (-1, 0), flat, tail=((-1, 8, 3, "o"), (-2, 9, 4, "y"), (-1, 10, 2, "r"))),
            one(4, 6, "live", (-1, 0), low, tail=((-2, 8, 4, "y"), (-3, 9, 4, "o"), (0, 11, 2, "a"))),
            one(4, 6, "mid", (-1, 0), flat, tail=((-2, 9, 3, "o"), (-1, 7, 2, "a"), (-3, 10, 3, "r")))]

    def slant(way, k):
        up = way is UP
        wing = (WING_ON_END if not up else WING_LIMP, 3 if not up else -2, -4 if not up else 0)
        y0 = 4 if up else 6
        t = []
        for n in range(5 - k % 2 if k else 7):
            t.append((4 - n if up else 4 - n, (11 + n) if up else (4 - n), 2, "ywyoar"[min(5, n if k else n // 2 + 1)]))
        return one(5, y0, ("big", "mid", "live", "mid")[k], (-1, 1 if up else -1), wing, way=way, tail=t)
    dart_down = [slant(DOWN, k) for k in range(4)]
    dart_up = [slant(UP, k) for k in range(4)]
    # Burnt out. It hangs there on its wings until the coal has caught again.
    recover = [one(4, 6, "dim", (-1, 1), (WING_WIDE, 2, -4), HEAD_SHUT, smoke=((0, 5, 2),)),
               one(3, 7, "out", (0, 1), (WING_LIMP, 0, -1), HEAD_SHUT, (0, 1), smoke=((-1, 3, 2), (1, 6, 1))),
               one(3, 7, "out", (0, 0), (WING_BACK, -1, -1), HEAD_SHUT, (0, 1), smoke=((0, 1, 1), (-1, 5, 1))),
               one(3, 6, "dim", (0, 1), (WING_UP, 1, -3), HEAD_BACK), one(3, 5, "small", (0, 1), (WING_BACK, -1, -1))]
    hurt = [one(2, 5, "dim", (0, -2), (WING_LIMP, 0, -3), way=UP), one(3, 5, "dim", (0, -1), (WING_LIMP, 0, -1), HEAD_SHUT, (0, -1)),
            one(3, 5, "small", (0, 0), (WING_BACK, -1, -1))]
    hurt_back = [one(5, 5, "dim", (-1, 1), (WING_ON_END, 3, -4), way=DOWN), one(4, 5, "dim", (-1, 0), (WING_MID, 0, -2), HEAD_SHUT, (0, 1)),
                 one(3, 5, "small", (0, 0), (WING_BACK, -1, -1))]
    return {"fly": fly, "fly_look": fly_look, "turn": turn, "notice": notice, "windup": windup, "dart": dart, "dart_down": dart_down,
            "dart_up": dart_up, "recover": recover, "hurt": hurt, "hurt_back": hurt_back, "death": deaths()}


ENEMIES = {"sparkmite": frames}
