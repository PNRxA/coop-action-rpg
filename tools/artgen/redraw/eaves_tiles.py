"""The Eaves (act 7) tileset: walnut beams and boards stacked like a timber yard, settled dust on every floor, round
end grain down the sides, a boarded underside with a few bent nails.

Same atlas and tile names as the other biomes plus a ninth row of variants (`EXTRA_TERRAIN`). A tile is one beam
(rows 0 to 9) and one board under it (rows 11 to 14): long level bands. The seams between them run through at rows 10
and 15, one line of grain in the beam at row 4 of both borders; inside a tile the grain wanders and the boards end at other
places in each variant, so nothing repeats on the 16 px grid. What grows elsewhere has been put away here: the
"vines" are cords with a rag of ticking, the "roots" a cobweb, the "grass" fluff, feathers and bristles.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from artkit import Spr, hx
from redraw.eaves_kit import BONE, DAY, DUST, LINEN, TICK, TIN, WALNUT, button, end_grain

T = 16
OUT = hx("1a1122")
BEAM, BOARD = hx("422f3a"), hx("3a2934")            # a beam, the thinner board under it
SEAM, GRAIN = hx("271a28"), hx("37262f")            # between two timbers; along one
ARRIS = hx("4b3742")                                # the upper edge of a beam, a shade lighter
PALE, DEEP = hx("4a3540"), hx("302230")
FACE, FACE_LO = hx("6b4e52"), hx("573f47")          # the beam that carries the floor

DETAIL = dict(back=hx("4b4156"), seam=hx("40364b"), accent=hx("544a5e"))

EDGE_WEIGHTS = {"t": 3, "t_alt1": 3, "t_alt2": 3, "t_alt3": 2, "b": 7, "b_alt1": 1, "l": 1, "l_alt1": 1, "r": 1, "r_alt1": 1}
BIOME = dict(
    name="The Eaves", file="eaves_tiles", rows=9,
    centre_weights={"c": 20, "c_alt3": 20, "c_alt4": 20, "c_alt9": 20, "c_alt10": 18, "c_alt6": 8, "c_alt7": 8, "c_alt5": 2,
                    "c_alt8": 1, "c_alt1": 2, "c_alt2": 1},
    edge_weights=EDGE_WEIGHTS)

# --- the stack ---------------------------------------------------------------------------------
# variant: the row of the main grain line per 2 px from x = 0 (it starts and ends on row 4), dashes in the beam
# (x0, x1, y), dashes in the board, where the board ends (x or None)
PLAIN = {0: ("44445555", (), ((5, 11, 13),), None), 3: ("44333344", ((6, 12, 7),), (), None), 4: ("45566654", (), ((3, 7, 12),), 10),
         9: ("44443344", ((2, 7, 8),), (), 4), 10: ("44555444", ((7, 13, 2),), ((2, 9, 13),), None),
         6: ("44444444", (), (), None), 7: ("44455544", (), ((4, 9, 12),), 12), 5: ("43222344", (), (), None),
         1: ("44444444", (), (), None), 2: ("44444444", (), (), None), 8: ("44444444", (), (), None)}


def stack(s, variant=0, y0=0, y1=15):
    """The timbers between two rows."""
    s.put(s.rect(0, y0, 15, min(y1, 9)), BEAM)
    if y0 == 0:
        s.put(s.rect(0, 0, 15, 0), ARRIS)
    if y1 >= 11:
        s.put(s.rect(0, max(11, y0), 15, y1), BOARD)
    for y in (10, 15):
        if y0 <= y <= y1:
            s.put(s.rect(0, y, 15, y), SEAM)
    line, dashes, low, end = PLAIN[variant]
    for i, c in enumerate(line):
        y = 4 if i == 7 else int(c)
        if y0 <= y <= y1:
            s.put(s.rect(2 * i, y, 2 * i + 1, y), GRAIN)
    for a, b, y in dashes + low:
        if y0 <= y <= y1:
            s.put(s.rect(a, y, b, y), GRAIN if y < 10 else hx("32232e"))
    if end is not None and y1 >= 14:
        s.put(s.rect(end, 11, end, 14), SEAM)


def fill(variant=0):
    s = Spr(T)
    stack(s, variant)
    if variant == 6:                    # a paler beam let in, short
        s.put(s.rect(2, 1, 13, 9), PALE)
        s.put(s.rect(2, 1, 2, 9) | s.rect(13, 1, 13, 9), SEAM)
        s.put(s.rect(5, 4, 10, 4) | s.rect(4, 7, 8, 7), hx("402d38"))
    elif variant == 7:                  # a board that sits deeper
        s.put(s.rect(3, 11, 12, 14), DEEP)
        s.put(s.rect(3, 11, 12, 11), hx("241826"))
    elif variant == 5:                  # a knot; the grain runs round it
        s.put(s.ell(8, 5.6, 3.6, 2.9), GRAIN)
        s.put(s.ell(8, 5.6, 2.5, 1.9), PALE)
        s.put(s.rect(7, 5, 8, 6), SEAM)
    elif variant == 1:                  # a gap between two timbers, a grey roll of dust in it
        s.put(s.rect(3, 9, 12, 14), hx("1f1524"))
        s.put(s.rect(3, 9, 12, 9), hx("190f1e"))
        s.stamp(["...ab...", ".abbbab.", "abbccbba"], 4, 12, {"a": hx("352b3c"), "b": hx("453a49"), "c": hx("574b57")})
    elif variant == 2:                  # a mark burnt into the timber: the loft's own, a small lamp
        s.put(s.rect(3, 1, 12, 9), PALE)
        s.stamp(["..k..", ".k.k.", "k.k.k", "k...k", ".kkk."], 5, 3, {"k": SEAM})
    elif variant == 8:                  # a knot-hole with daylight behind it
        s.put(s.ell(8, 5.4, 3.4, 3.0), PALE)
        s.stamp([".kkk.", "kaabk", "kabbk", ".kkk."], 6, 3, {"k": SEAM, "a": DAY[1], "b": DAY[2]})
    return s.rgba


# On floors it is a tone greyer than the kit's dust: only the ledge a light makes is as bright as that.
LAIN = [None, None, hx("857b83"), hx("a69d98"), hx("cbc4b6"), hx("d2cbbd")]
# The dust on the floor. top: which columns lie one pixel lower (thin places); low: thickness per column.
# Both ends of every row agree, so any two tiles meet.
LIE = {0: ("0000000011000000", "3344444333334433"),
       1: ("0000000000000000", "3334444444555443"),
       2: ("0001111000000000", "3332222334444333"),
       3: ("0000000000011000", "3445554433332333")}


def _floor(s, variant, west, east):
    """Dust, then the beam it lies on: the lit plane of the timber down to row 9, its shaded foot, the seam."""
    s.put(s.rect(0, 0, 15, 9), FACE)
    s.put(s.rect(0, 7, 15, 9), FACE_LO)
    for x0, x1, y in {0: ((9, 14, 6),), 1: ((2, 7, 7),), 2: ((6, 13, 6), (1, 4, 8)), 3: ((3, 8, 7),)}[variant]:
        s.put(s.rect(x0, y, x1, y), WALNUT[1] if y > 7 else hx("553e46"))
    s.put(s.rect(0, 10, 15, 10), OUT)
    top, low = LIE[variant]
    for x in range(T):
        a, h = int(top[x]), int(low[x])
        if (west and x < 2) or (east and x > 13):       # it thins out towards an end and rounds over it
            a, h = a + (1 if x in (0, 15) else 0), 3 if x in (0, 15) else 4
        s.put(s.rect(x, 0, x, a - 1) if a else s.rect(1, 1, 0, 0), (0, 0, 0, 0))
        s.put(s.rect(x, a, x, h - 1), LAIN[3])
        s.put(s.rect(x, a, x, a), LAIN[4])
        s.put(s.rect(x, h - 1, x, h - 1), LAIN[2])
        s.put(s.rect(x, h, x, h), hx("493440"))
    if variant == 1:                    # the crest of a small drift
        s.put(s.rect(8, 0, 12, 0), LAIN[5])
        s.put(s.rect(7, 1, 13, 1), LAIN[4])
    if variant == 3:                    # somebody small walked here
        s.put(s.rect(5, 1, 6, 1) | s.rect(9, 1, 10, 1), LAIN[2])


def _ends(s, left, alt, y0, y1, narrow=False):
    """The sides: beams cut off square. A round of end grain fills the beam's height, a squarer one the board's."""
    X = (lambda d: d) if left else (lambda d: 15 - d)
    rows = [y for y in range(y0, y1 + 1)]
    m = R.empty(T, T)
    for y in rows:
        m[y] = True
    w = 7 if narrow else 9
    side = s.rect(min(X(0), X(w)), 0, max(X(0), X(w)), 15) & m
    s.put(side, SEAM)
    lo, mid, hi = (WALNUT[1], WALNUT[2], WALNUT[3]) if left else (WALNUT[2], WALNUT[3], WALNUT[4])
    # the round end of the beam
    c = 3.9 if narrow else 4.9
    cx = c if left else T - c
    log = s.ell(cx, 5, c, 4.8) & m
    s.put(log, mid)
    s.put(log & ~s.ell(cx - 0.4, 5.8, c - 0.2, 4.6), hi)
    s.put(log & ~s.ell(cx + 0.3, 4.4, c, 4.8), lo)
    inner = s.ell(cx + (-0.4 if left else 0.4), 5, c - 2, 2.9)
    s.put(inner & log, lo)
    s.put(s.ell(cx + (-0.4 if left else 0.4), 5, c - 2.9, 2.0) & log, mid)
    core = X(4 if not narrow else 3)
    s.put(s.rect(min(core, core), 4, core, 5) & log, SEAM)
    if alt:                             # split by the years
        s.put(s.line((X(4), 5), (X(7 if not narrow else 5), 2)) & log, SEAM)
    # the board's square end
    d = 6 if not narrow else 5
    b = s.rect(min(X(0), X(d)), 11, max(X(0), X(d)), 14) & m
    s.put(b, mid)
    s.put(b & s.rect(0, 11, 15, 11), hi)
    s.put(b & s.rect(0, 14, 15, 14), lo)
    if alt:
        s.put(b & s.rect(min(X(2), X(3)), 12, max(X(2), X(3)), 13), TIN[2])
        s.put(b & s.px((X(2), 12)), TIN[3])
    # the notch between two ends shows the air
    for y in (10, 15):
        if y0 <= y <= y1:
            s.put(s.rect(X(0), y, X(0), y), OUT)
    for y in (0, 9):
        if y0 <= y <= y1:
            s.put(s.rect(X(0), y, X(0), y), OUT)


def _under(s, alt, west, east):
    """A ceiling: the last beam in shadow, a lining board nailed under it, a thin edge of light on its lip."""
    s.put(s.rect(0, 8, 15, 15), (0, 0, 0, 0))
    s.put(s.rect(0, 8, 15, 8), SEAM)
    s.put(s.rect(0, 9, 15, 12), hx("4f3943"))
    s.put(s.rect(0, 9, 15, 9), hx("5e464d"))
    s.put(s.rect(0, 12, 15, 12), hx("3b2a35"))
    s.put(s.rect(0, 13, 15, 13), OUT)
    s.put(s.rect(2, 11, 6, 11) | s.rect(9, 10, 13, 10), hx("432f3a"))
    if alt:                             # a joint that has opened, a nail bent out of it
        s.put(s.rect(8, 9, 8, 13), OUT)
        s.put(s.rect(9, 12, 13, 12), OUT)
        s.put(s.rect(9, 13, 13, 13), (0, 0, 0, 0))
        s.stamp(["t.", "t.", "ut", ".u"], 11, 12, {"t": TIN[3], "u": TIN[2]})
    else:
        s.put(s.rect(4, 10, 4, 10), TIN[2])
    if west:
        s.put(s.rect(0, 8, 0, 8) | s.rect(0, 13, 0, 13), (0, 0, 0, 0))
        s.put(s.rect(0, 9, 0, 12), OUT)
    if east:
        s.put(s.rect(15, 8, 15, 8) | s.rect(15, 13, 15, 13), (0, 0, 0, 0))
        s.put(s.rect(15, 9, 15, 12), WALNUT[3])


def terrain(nb, variant=0):
    n, e, so, w = nb["n"], nb["e"], nb["s"], nb["w"]
    if all(nb.values()):
        return fill(variant)
    s = Spr(T)
    stack(s, (4 if variant else 0) if n and so else 6)
    if not w:
        _ends(s, True, variant if n else 0, 0, 15, narrow=not e)
    if not e:
        _ends(s, False, variant if n else 0, 0, 15, narrow=not w)
    if not so:
        _under(s, variant and n, not w, not e)
    if not n:
        _floor(s, variant if e and w else 0, not w, not e)
        if not so:                      # a single beam: floor and lining share one tile
            s.put(s.rect(0, 9, 15, 9), WALNUT[1])
            s.put(s.rect(0, 10, 15, 10), hx("4f3943"))
    # where a floor runs into a wall, or a wall ends on a ceiling: timbers butt, dust gathers in the corner
    if n and w and not nb["nw"]:
        s.put(s.rect(0, 0, 0, 10), OUT)
        s.stamp(["c.", "dc", "dd", "bd"], 0, 0, {"b": LAIN[2], "c": LAIN[4], "d": LAIN[3]})
    if n and e and not nb["ne"]:
        s.put(s.rect(15, 0, 15, 10), OUT)
        s.stamp([".c", "cd", "dd", "db"], 14, 0, {"b": LAIN[2], "c": LAIN[4], "d": LAIN[3]})
    for on, x, x0, x1 in ((so and w and not nb["sw"], 0, 0, 4), (so and e and not nb["se"], 15, 11, 15)):
        if on:
            s.put(s.rect(x, 8, x, 13), OUT)
            s.put(s.rect(x0, 13, x1, 13), OUT)
    return s.rgba


# --- platforms: one worn board on two loops of cord -------------------------------------------
PK = {"K": OUT, "a": WALNUT[5], "b": WALNUT[4], "c": WALNUT[3], "d": WALNUT[2], "e": WALNUT[1], "o": LINEN[4], "p": LINEN[3],
      "q": LINEN[2], "r": LINEN[1], "u": DUST[4], "v": DUST[3]}
PLANK = ["aaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb", "bbbbbbbbbbbbbbbb", "cccccccccccccccc", "dddddddddddddddd", "KKKKKKKKKKKKKKKK"]


def platform(kind):
    s = Spr(T)
    s.stamp(PLANK, 0, 0, PK)
    s.put(s.rect(3, 2, 7, 2) | s.rect(8, 3, 11, 3), PK["c"])
    s.put(s.rect(2, 4, 5, 4), PK["e"])
    if kind == "mid":                   # a butt joint on a batten
        s.put(s.rect(12, 1, 12, 4), PK["e"])
        s.stamp(["KddddK", ".KKKK."], 9, 5, PK)
        s.stamp([".uuu", "uvvv"], 2, 0, PK)
    loop = ["oo", "pq", "qp", "pq", "qr", "KK"]
    if kind in ("left", "single"):
        s.put(s.rect(0, 0, 0, 5), PK["K"])
        s.put(s.rect(0, 0, 0, 0) | s.rect(0, 5, 0, 5), (0, 0, 0, 0))
        s.stamp(loop, 3, 0, PK)
        s.stamp(["KppK", ".KqK", ".KpK", "KqoK", "KprK", ".KK."], 2, 5, PK)
    if kind in ("right", "single"):
        s.put(s.rect(15, 0, 15, 5), PK["K"])
        s.put(s.rect(15, 0, 15, 0) | s.rect(15, 5, 15, 5), (0, 0, 0, 0))
        s.stamp(loop, 11, 0, PK)
        s.stamp(["KpqK", "KpK.", "KqK.", "KpoK", ".KqK", "..K."] if kind == "right" else ["KpqK", "KpK.", ".K.."], 10, 5, PK)
    return s.rgba


# --- decorations -------------------------------------------------------------------------------
FLUFF = {"0": DUST[0], "1": DUST[1], "2": DUST[2], "3": DUST[3], "4": DUST[4], "b": TICK[2], "B": TICK[3], "k": OUT, "t": TIN[3],
         "T": TIN[4], "w": WALNUT[3], "W": WALNUT[4], "v": WALNUT[1], "s": LINEN[3], "S": LINEN[4], "x": LINEN[1]}


def grass(k):
    """What gathers in a loft: a roll of fluff with loose threads; a feather standing in the dust; bristles of
    a broom that somebody left head up."""
    art = {1: ["...........2....",
               "..........2.....",
               "...2......2.....",
               "....2..33.2.....",
               "....2333432.....",
               "...22334433.....",
               "..12233443321...",
               ".112223333322...",
               "0111222222221110"],
           2: ["..........34....",
               ".........3443...",
               ".........3443...",
               "........34243...",
               "........32443...",
               ".......34243....",
               ".......3243.....",
               ".......243......",
               ".......2........",
               "...233.2.222....",
               "..2333323332....",
               "0112222222221100"],
           3: ["..S..S....S.....",
               "..SS.SS..SS.S...",
               "..sSSsSSSsSSS...",
               "..ssSssSsssSs...",
               "...sssssssss....",
               "...xsssxsssx....",
               "...bbbbbbbbb....",
               "...BBBBBBBBB....",
               "....xsxsxsx.....",
               ".....wwWWw......",
               "...333vwWw33....",
               "0112222222221100"]}[k]
    s = Spr(T)
    s.stamp(art, 0, T - len(art), FLUFF)
    return s.rgba


def rocks(k):
    s = Spr(T)
    if k == 1:                          # two toy blocks, a star and a stripe on them
        for x0, y0, lit, mark in ((8, 10, 0, ["..b", "bbb", ".b."]), (2, 8, 1, [".b.", "bbb", "b.b"])):
            n = 5 if not lit else 7
            m = s.rect(x0, 16 - n, x0 + n - 1 + (not lit), 15)
            s.put(R.dilate(m) & ~m, OUT)
            s.put(m, WALNUT[4] if lit else WALNUT[3])
            s.put(m & ~R.shift(m, 0, 1), WALNUT[5] if lit else WALNUT[4])
            s.put(m & ~R.shift(m, 1, 0), WALNUT[2])
            s.stamp(mark, x0 + 2, 16 - n + 2, {"b": TICK[2]})
    else:                               # a thimble, upside down, and a cork
        s.stamp([".KKKKKK...",
                 "KTTTTTTK..",
                 "KtTtTtTK..",
                 "KstTtTtKKK",
                 ".KtTtTtwWK",
                 ".KstttTwWK",
                 "..KsttKvwK",
                 "..KKKKKKKK"], 3, 8, {"K": OUT, "T": TIN[4], "t": TIN[3], "s": TIN[2], "w": WALNUT[4], "W": WALNUT[5], "v": WALNUT[2]})
    return s.rgba


def _cord(s, y0, y1):
    for y in range(y0, y1 + 1):
        s.put(s.px((7, y)), LINEN[1 if y % 3 == 2 else 2])
        s.put(s.px((8, y)), LINEN[2 if y % 3 == 0 else 4])


def vine(part):
    """A pull-cord nobody pulls: nail and knot, a rag of ticking tied into it, a turned wooden acorn."""
    s = Spr(T)
    if part == "top":
        s.stamp(["..KttK..", "..KTtK..", ".KSssSK.", "KSs..sSK", "KssssSK.", ".KKsSK.."], 4, 0, {**FLUFF, "K": OUT})
        _cord(s, 5, 15)
    elif part == "mid":
        _cord(s, 0, 15)
        s.stamp([".Sss..", "SbSbs.", ".ssSSs", ".SbSbs", "SbSbs.", "Sbsb..", "s.sbs.", "...bs."], 5, 4, FLUFF)
    else:
        _cord(s, 0, 4)
        s.stamp(["..KKKK..", ".KWWWWK.", ".KvvvvK.", "KvwwWWWK", "KvwwwWWK", "KvvwwWWK", ".KvwwWK.", "..KvwK..", "...KK..."], 4, 4, {**FLUFF, "K": OUT})
    return s.rgba


def lantern():
    """A jam jar on a wire, its candle still good for a while. The one warm thing the ceiling has."""
    s = Spr(T)
    s.put(s.rect(7, 0, 8, 1), TIN[3])
    s.stamp(["....KKKK....",
             "..KKtTTtKK..",
             ".KsKKKKKKtK.",
             ".KKsttTTtKK.",
             "..KKKKKKKK..",
             ".KjjzzzjjlK.",
             "KjjzYYYzjjlK",
             "KjzYWWYYzjlK",
             "KjzYWWYYzjlK",
             "KjjzcCCzjjlK",
             "KjjjcCCjjllK",
             ".KjjcCCjjlK.",
             "..KKKKKKKK.."], 2, 1, {"K": OUT, "s": TIN[2], "t": TIN[3], "T": TIN[4], "j": hx("8a7a78"), "l": LINEN[4], "z": DAY[2],
                                     "Y": DAY[3], "W": DAY[5], "c": BONE[3], "C": BONE[4]})
    return s.rgba


def wax():
    """Birthday candles in a saucer, blue-striped, all three alight."""
    s = Spr(T)
    s.stamp([".KKKKKKKKKKKK.", "KSSSSSSSSSSSoK", ".KssssssssSSK.", "..KKKKKKKKKK.."], 1, 12, {"K": OUT, "s": LINEN[2], "S": LINEN[3], "o": LINEN[5]})
    for x, y in ((4, 9), (7, 7), (11, 8)):
        s.put(s.rect(x - 1, y - 1, x + 2, 12), OUT)
        for yy in range(y, 13):
            s.put(s.rect(x, yy, x + 1, yy), BONE[4])
            s.put(s.px((x + (yy - y) % 2, yy)), TICK[3])
        s.stamp([".a", "bb", "cc"] if x != 7 else ["a.", "ab", "bb", "cc"], x, y - (3 if x != 7 else 4), {"a": DAY[2], "b": DAY[3], "c": DAY[5]})
    return s.rgba


def drop():
    """A cut-glass drop off some chandelier, standing in the dust, daylight caught in it."""
    s = Spr(T)
    g = {"K": OUT, "1": hx("6a5f7c"), "2": hx("9d92a6"), "3": hx("cbc2c4"), "4": hx("ece4d4"), "5": DAY[4], "6": DAY[5], "t": TIN[3]}
    s.stamp(["....KttK....",
             "....KttK....",
             "...K1334K...",
             "...K1344K...",
             "..K123444K..",
             "..K123454K..",
             ".K12334564K.",
             ".K12334554K.",
             "K1223344544K",
             "K1122334444K",
             "K1112233344K",
             ".K11222333K.",
             "..KK1223KK..",
             "....KKKK...."], 2, 2, g)
    s.stamp(["..233332....", "123333332110"], 2, 14, FLUFF)
    return s.rgba


def web():
    """An old cobweb in a corner under the boards, grey with dust: three stays, three sagging rounds."""
    s = Spr(T)
    a, b = DUST[2], DUST[1]
    for m, c in ((s.line((0, 0), (5, 13)), b), (s.line((1, 0), (13, 8)), b), (s.line((0, 0), (10, 13)), a)):
        s.put(m, c)
    for pts, c in (([(2, 5), (4, 5), (6, 4), (7, 3)], a), ([(3, 9), (6, 9), (9, 7), (10, 5)], a), ([(5, 12), (8, 12), (12, 9), (13, 7)], b)):
        for p, q in zip(pts, pts[1:]):
            s.put(s.line(p, q), c)
    s.put(s.rect(0, 0, 15, 0), DUST[1])
    s.put(s.rect(0, 0, 4, 1), DUST[2])
    s.stamp(["23", "12", ".1"], 5, 13, FLUFF)
    return s.rgba


def horse():
    """The head of a hobby horse, its stick gone: a button for an eye, a mane of thread."""
    s = Spr(T)
    s.stamp([".....K..K.......",
             "....KWKKWK......",
             "...KBKWWWWK.....",
             "..KBbKWWWWWK....",
             "..KBKwWoOWWWK...",
             ".KBbKwWOkWWWWK..",
             ".KBKwwWWWWWWWWK.",
             ".KbKwwWWWWWWWWWK",
             "KBbKwwwWWKKwWkWK",
             "KBKvwwwWKKKKwwwK",
             "KbKvwwwwK..KKKK.",
             "KBbKvwwwWK......",
             ".KbKvwwwwWK.....",
             "..KKSSSSSSK....."], 0, 2, {**FLUFF, "K": OUT, "W": WALNUT[4], "w": WALNUT[3], "v": WALNUT[2], "o": BONE[3], "O": BONE[4], "S": LINEN[3]})
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                          # an empty reel, its end of thread, two buttons
        s.stamp([".KKKKKKK.",
                 "KwWWWWWWK",
                 ".KKbBBKK.",
                 "..KbBBK..",
                 "..KbbBK..",
                 ".KKKKKKK.",
                 "KvwwwwwWK",
                 ".KKKKKKK."], 1, 8, {**FLUFF, "K": OUT})
        s.put(s.rect(9, 15, 12, 15), TICK[3])
        button(s, 11, 12, 4, outline=OUT)
        s.put(s.rect(13, 15, 14, 15) & ~s.alpha, OUT)
    else:                               # a snapped lath and the nail that was in it
        for pts in ([(0, 15.9), (0, 12), (7, 11), (8.4, 13), (7, 15.9)], [(8.6, 15.9), (10, 13), (15, 10), (16, 13), (13, 15.9)]):
            m = s.poly(pts) & s.rect(0, 0, 15, 15)
            s.put(R.dilate(m) & ~m, OUT)
            s.put(m, WALNUT[3])
            s.put(m & ~R.shift(m, 0, 1), WALNUT[5])
            s.put(m & s.rect(0, 15, 15, 15), WALNUT[2])
        s.stamp(["TTt", ".t.", ".t.", ".s."], 3, 8, {"T": TIN[4], "t": TIN[3], "s": TIN[2]})
    return s.rgba


def decor(name):
    head, _, tail = name.partition("_")
    if head in ("grass", "rocks", "debris"):
        return {"grass": grass, "rocks": rocks, "debris": debris}[head](int(tail))
    if head == "vine":
        return vine(tail)
    return {"lantern": lantern, "mushrooms": wax, "crystal": drop, "roots": web, "skull": horse}[head]()


# --- detail tiles ------------------------------------------------------------------------------
def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*hx("180f20")[:3], (0, 40, 78, 112)[level])
    return out


def backwall(level):
    """Upright match-boarding behind open air, bleached by the light: the loft's own wall. Level 2 is the same, fading."""
    s = Spr(T)
    s.rgba[...] = DETAIL["back"]
    for x in (4, 12):
        s.put(s.rect(x, 0, x, 15), DETAIL["seam"])
        s.put(s.rect(x + 1, 0, x + 1, 15), DETAIL["accent"])
    s.put(s.rect(8, 3, 8, 9), hx("453b50"))
    if level == 2:
        s.rgba[..., 3] = 120
    return s.rgba


def foreground(k):
    """Before the characters: a dark roll of fluff, or a row of old carpet tacks, points up."""
    s = Spr(T)
    a, b = hx("261c30"), hx("3c3145")
    if k == 1:
        s.stamp(["......2.........", ".....2...2......", ".....2..2...1...", "..1..1222..1....", "...1122221.1....", "..11122222111...",
                 "1111111111111111"], 0, 9, {"1": a, "2": b})
    else:
        for x, top in ((2, 10), (6, 12), (12, 9)):
            s.put(s.rect(x, top, x, 15), a)
            s.put(s.rect(x + 1, top + 2, x + 1, 15), b)
        s.stamp([".111.1111..1111.", "1111111111111111"], 0, 14, {"1": a})
    return s.rgba


CUT = [hx("241826"), hx("33232f"), hx("3a2934"), hx("4d3843"), hx("5b444c"), hx("6c5257")]      # let into the stack, close to its tones


def inlay(which):
    n = 32 if which in "ab" else 16
    s = Spr(n)
    if which == "a":                    # the end of a beam as thick as a barrel: its years, one long split
        m = s.blob([(16, 1.6), (26, 5), (30.2, 15), (27, 25.6), (16, 30.2), (5, 26.6), (1.8, 16), (6, 5.4)])
        s.put(R.dilate(m) & ~m & s.rect(1, 1, 30, 30), CUT[0])
        s.put(m, CUT[2])
        for r, c in ((12.4, 4), (10.8, 3), (8.8, 4), (7.6, 3), (5.4, 4), (4.2, 3), (1.8, 5)):
            s.put(s.ell(15.4, 16.6, r, r * 0.95) & m, CUT[c])
        for pts in ([(17, 15), (21, 11), (24, 5)], [(14, 18), (9, 21)]):
            q = s.line(*pts)
            s.put(q | R.shift(q, 1, 0) & s.rect(0, 0, 31, 9), CUT[0])
        s.put(m & ~s.ell(15, 17.4, 14.2, 13.6) & s.rect(8, 0, 31, 16), CUT[4])
    elif which == "b":                  # the front of a chest, built into the stack: two drawers, bone knobs
        s.put(s.rect(2, 2, 29, 29), CUT[0])
        s.put(s.rect(3, 3, 28, 28), CUT[3])
        s.put(s.rect(3, 3, 28, 3) | s.rect(28, 3, 28, 28), CUT[4])
        for y in (6, 18):
            s.put(s.rect(5, y, 26, y + 9), CUT[0])
            s.put(s.rect(6, y + 1, 25, y + 8), CUT[2])
            s.put(s.rect(6, y + 1, 25, y + 1), CUT[1])
            s.put(s.rect(6, y + 8, 25, y + 8), CUT[4])
            s.stamp(["kkkk", "abbk", "aabk", "kkkk"], 14, y + 3, {"k": CUT[0], "a": hx("7c6c6c"), "b": hx("978682")})
            s.put(s.rect(8, y + 5, 11, y + 5) | s.rect(20, y + 4, 23, y + 4), CUT[1])
        s.put(s.rect(6, 7, 25, 8), CUT[0])                      # the upper one stands open a finger
        s.stamp(["..bb", ".bab", "bab."], 8, 8, {"a": hx("8b7f88"), "b": hx("6a5f6e")})
    elif which == "c":                  # a keyhole in a tin plate
        m = s.blob([(8, 1.6), (11.6, 4), (11, 10), (8, 14), (5, 10), (4.4, 4)])
        s.put(R.dilate(m) & ~m, CUT[0])
        s.put(m, hx("5a525e"))
        s.put(m & ~R.shift(m, -1, 1), hx("736a72"))
        s.stamp([".kk.", "kkkk", ".kk.", ".kk.", ".kk."], 6, 5, {"k": hx("1c1322")})
    else:                               # a dovetail that ties two timbers, one peg through it
        m = s.poly([(2, 4), (7, 6.4), (9, 6.4), (14, 4), (14, 12), (9, 9.8), (7, 9.8), (2, 12)])
        s.put(R.dilate(m) & ~m, CUT[0])
        s.put(m, CUT[4])
        s.put(m & ~R.shift(m, 0, 1), CUT[5])
        s.put(s.rect(7, 7, 8, 8), CUT[0])
    return s.rgba


def detail(name):
    kind, _, rest = name.partition("_")
    if kind != "inlay":
        return {"shade": shade, "backwall": backwall, "fg": foreground}[kind](int(rest))
    big = inlay(rest[0])
    if rest[0] in "ab":
        dx, dy = int(rest[-2]), int(rest[-1])
        return big[dy * T:(dy + 1) * T, dx * T:(dx + 1) * T]
    return big


def _nb(*air):
    nb = {k: True for k in ("n", "s", "e", "w", "ne", "nw", "se", "sw")}
    for d in air:
        nb.update({k: False for k in nb if d in k})
    return nb


# The ninth row: more of each edge and of the stack, picked at random by the game.
EXTRA_TERRAIN = [
    ("t_alt1", (0, 8), _nb("n"), 1, "top edge variant: a small drift"),
    ("t_alt2", (1, 8), _nb("n"), 2, "top edge variant: worn thin"),
    ("t_alt3", (2, 8), _nb("n"), 3, "top edge variant: small footprints"),
    ("b_alt1", (3, 8), _nb("s"), 1, "bottom edge variant: an open joint, a bent nail"),
    ("l_alt1", (4, 8), _nb("w"), 1, "left wall variant: a split end"),
    ("r_alt1", (5, 8), _nb("e"), 1, "right wall variant: a split end"),
    ("c_alt9", (6, 8), _nb(), 9, "centre fill variant: a board ends"),
    ("c_alt10", (7, 8), _nb(), 10, "centre fill variant: long grain"),
]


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


TILES = {"eaves": _tile}
