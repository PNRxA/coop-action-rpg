"""The Plumbless (act 6) tileset: dressed night-blue masonry in dead straight courses, a thin even
silver-lilac edge on every floor, quoins down the sides, a cornice of dentils under every ceiling.

Same atlas and tile names as the other biomes plus a ninth row of variants (`EXTRA_TERRAIN`). Courses are 8 px
high; the bed joints lie on rows 7 and 15 of every tile, the upright joints only inside a tile and at
other places in each variant, so blocks come out in many lengths and the 16 px grid can't be read. What
grows in other places hangs here: the "vines" are plumb lines, the "roots" a slack line between staples.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from artkit import INK, Spr, hx
from redraw.dusk_kit import BLOOD, EDGE, LINE, NIGHT, ORCHID, PEWTER, PLUM, STAR, bob

T = 16
OUT = hx("0b0919")
FILL, BED = hx("212748"), hx("181c38")          # a block of the wall, the joints between
ARRIS = hx("242b4e")
PALE, DEEP = hx("272e53"), hx("1c2140")         # a block a shade off
COPE, COPE_LO = hx("333d66"), hx("2a3258")      # the coping under the edge
QUOIN_R, QUOIN_L = hx("333d66"), hx("282f55")

DETAIL = dict(shade=hx("0b0a1a"), back=hx("21142f"), seam=hx("180e25"), accent=hx("291a39"))

EDGE_WEIGHTS = {"t": 4, "t_alt1": 4, "t_alt2": 2, "t_alt3": 1, "b": 9, "b_alt1": 1, "l": 2, "l_alt1": 1, "r": 2, "r_alt1": 1}
BIOME = dict(
    name="The Plumbless", file="dusk_tiles", rows=9,
    centre_weights={"c": 20, "c_alt3": 20, "c_alt4": 20, "c_alt9": 20, "c_alt10": 16, "c_alt6": 8, "c_alt7": 8, "c_alt5": 1,
                    "c_alt8": 1, "c_alt1": 1, "c_alt2": 1},
    edge_weights=EDGE_WEIGHTS)

# --- the wall ----------------------------------------------------------------------------------
# variant: upright joints of the upper and of the lower course. Upper and lower never share a column.
JOINTS = {0: ((5,), (12,)), 3: ((), (8,)), 4: ((10,), ()), 9: ((13,), (3,)), 10: ((), ()), 6: ((2, 13), ()), 7: ((), (4, 11)),
          5: ((7,), ()), 1: ((), (3, 11)), 2: ((3, 13), ()), 8: ((), (4, 12))}


def wall(s, joints, y0=0, y1=15):
    """Courses between two rows: beds on rows 7 and 15, uprights where `joints` says."""
    s.put(s.rect(0, y0, 15, y1), FILL)
    for top in (0, 8):                  # the arris of every course, a shade lighter: it also keeps row 0 the same everywhere
        if y0 <= top <= y1:
            s.put(s.rect(0, top, 15, top), ARRIS)
    for bed in (7, 15):
        if y0 <= bed <= y1:
            s.put(s.rect(0, bed, 15, bed), BED)
    for top, xs in zip((0, 8), joints):
        for x in xs:
            s.put(s.rect(x, max(top + 1, y0), x, min(top + 7, y1)), BED)


def fill(variant=0):
    s = Spr(T)
    wall(s, JOINTS[variant])
    if variant == 6:                    # one paler stone
        s.put(s.rect(3, 1, 12, 6), PALE)
        s.put(s.rect(3, 1, 12, 1), hx("2d355d"))
    elif variant == 7:                  # one that sits deeper
        s.put(s.rect(5, 8, 10, 14), DEEP)
    elif variant == 5:                  # an iron cramp ties two stones
        s.put(s.rect(3, 2, 11, 5), BED)
        s.stamp(["cc...cc", "bbccccb", "ab...ba"], 4, 2, {"a": hx("2c2c42"), "b": hx("3d3d54"), "c": hx("52536a")})
    elif variant == 1:                  # a stone has slipped out
        s.put(s.rect(4, 8, 10, 14), hx("11122a"))
        s.put(s.rect(4, 8, 10, 9), hx("0d0d22"))
        s.put(s.rect(4, 14, 10, 14), hx("343d66"))
    elif variant == 2:                  # the plumbwrights' sign, cut into a pale stone
        s.put(s.rect(4, 1, 12, 6), PALE)
        s.stamp(["..b..", ".bbb.", ".bbb.", "..b.."], 6, 2, {"b": hx("171b36")})
    elif variant == 8:                  # a spy-hole with a light behind it
        s.put(s.rect(5, 8, 11, 14), PALE)
        s.stamp([".kkk.", "kkakk", "kabak", "kkakk", ".kkk."], 6, 9, {"k": hx("11122a"), "a": STAR[1], "b": STAR[2]})
    return s.rgba


def _cope(s, variant, west, east):
    """The floor: three rows of edge, then one course of coping with its own joints."""
    s.put(s.rect(0, 0, 15, 6), COPE)
    s.put(s.rect(0, 5, 15, 6), COPE_LO)
    for x in {0: (11,), 1: (), 2: (4,), 3: (8,)}[variant]:
        s.put(s.rect(x, 3, x, 6), NIGHT[1])
    s.put(s.rect(0, 0, 15, 0), EDGE[4])
    s.put(s.rect(0, 1, 15, 1), EDGE[3])
    s.put(s.rect(0, 2, 15, 2), EDGE[1])
    s.put(s.rect(0, 7, 15, 7), OUT)
    if variant == 2:                    # one worn place, where the joint has opened
        s.put(s.rect(3, 0, 5, 0), EDGE[3])
        s.put(s.rect(4, 0, 4, 2), EDGE[1])
    if variant == 3:                    # a lead cramp let into the face
        s.stamp(["cc...cc", "bbbbbbb", "ab...ba"], 5, 3, {"a": NIGHT[1], "b": PEWTER[2], "c": PEWTER[3]})
    if west:
        s.put(s.rect(0, 1, 0, 6), EDGE[2])
        s.put(s.px((0, 0)), (0, 0, 0, 0))
    if east:
        s.put(s.rect(15, 1, 15, 6), EDGE[3])
        s.put(s.px((15, 0)), (0, 0, 0, 0))


def _quoins(s, left, alt, y0, y1, narrow=False):
    """Corner stones, a long and a short one to a tile, with a one pixel edge towards the air."""
    X = (lambda d: d) if left else (lambda d: 15 - d)
    long_, short = (6, 4) if narrow else (8, 4)
    for top, w in ((0, short if alt else long_), (8, long_ if alt else short)):
        a, b = max(top, y0), min(top + 6, y1)
        if a > b:
            continue
        xs = sorted((X(0), X(w)))
        s.put(s.rect(xs[0], a, xs[1], b), QUOIN_L if left else QUOIN_R)
        if a == top:
            s.put(s.rect(xs[0], top, xs[1], top), hx("323a63") if left else hx("414c78"))
        s.put(s.rect(X(w + 1), a, X(w + 1), b), BED)
        s.put(s.rect(X(0), a, X(0), b), EDGE[1] if left else EDGE[2])
    for y in (7, 15):
        if y0 <= y <= y1:
            s.put(s.rect(X(0), y, X(0), y), NIGHT[0] if left else EDGE[0])
            xs = sorted((X(0), X(4)))
            s.put(s.rect(xs[0], y, xs[1], y), OUT)


def _cornice(s, alt, west, east):
    """The ceiling: a plain band, then dentils with the dark showing between them."""
    s.put(s.rect(0, 8, 15, 15), (0, 0, 0, 0))
    s.put(s.rect(0, 8, 15, 10), COPE_LO)
    s.put(s.rect(0, 8, 15, 8), COPE)
    s.put(s.rect(0, 11, 15, 11), OUT)
    for x in (1, 9):
        if alt and x == 9:              # one has dropped out; an empty eye is in its place
            s.stamp(["kbbbk", "kb.bk", "kb.bk", ".kbk."], x, 11, {"k": OUT, "b": PEWTER[2]})
            continue
        s.put(s.rect(x, 11, x + 5, 14), hx("252c50"))
        s.put(s.rect(x, 11, x, 14), hx("1b2040"))
        s.put(s.rect(x + 5, 11, x + 5, 14), hx("3a446e"))
        s.put(s.rect(x, 14, x + 5, 14), hx("171a36"))
        s.put(s.rect(x, 15, x + 5, 15), OUT)
    if west:
        s.put(s.rect(0, 8, 0, 11), EDGE[1])
    if east:
        s.put(s.rect(15, 8, 15, 11), EDGE[2])
        s.put(s.rect(15, 11, 15, 15), (0, 0, 0, 0))


def terrain(nb, variant=0):
    n, e, so, w = nb["n"], nb["e"], nb["s"], nb["w"]
    if all(nb.values()):
        return fill(variant)
    s = Spr(T)
    wall(s, ((), (12,)) if e or w else ((), ()))
    if not w:
        _quoins(s, True, variant, 0, 15, narrow=not e)
    if not e:
        _quoins(s, False, variant, 0, 15, narrow=not w)
    if not so:
        _cornice(s, variant and n, not w, not e)
    if not n:
        _cope(s, variant if e and w else 1 if not e and not w else 0, not w, not e)
    # where a floor runs into a wall, or a wall ends on a ceiling: the stones just meet, with a dark joint
    for on, x, y0, y1 in ((n and w and not nb["nw"], 0, 0, 7), (n and e and not nb["ne"], 15, 0, 7),
                          (so and w and not nb["sw"], 0, 8, 15), (so and e and not nb["se"], 15, 8, 15)):
        if on:
            s.put(s.rect(x, y0, x, y1), OUT)
            s.put(s.rect(0 if x == 0 else 10, 7 if y0 == 0 else 15, 5 if x == 0 else 15, 7 if y0 == 0 else 15), OUT)
    return s.rgba


# --- platforms: a polished slate slab in pewter shoes, a short plumb line under each end ---------
PK = {"K": OUT, "a": EDGE[4], "b": EDGE[3], "c": hx("46527e"), "d": hx("323c66"), "e": hx("20264a"),
      "p": PEWTER[1], "q": PEWTER[2], "r": PEWTER[3], "s": PEWTER[4], "l": LINE[3], "m": LINE[2], "t": BLOOD[3]}
SLAB = ["aaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb", "cccccccccccccccc", "dddddddddddddddd", "eeeeeeeeeeeeeeee", "KKKKKKKKKKKKKKKK"]
SHOE = [".KKKK", "KsssK", "KsrrK", "KrqqK", "KqqpK", "KqppK", ".KqK.", "..l..", "..l..", "..l..", ".KsK.", "KsrqK", "KrqpK", ".KqK.", ".KpK.",
        "..K.."]


def platform(kind):
    s = Spr(T)
    s.stamp(SLAB, 0, 0, PK)
    if kind == "mid":                   # a joint, and the strap that carries it from below
        s.put(s.rect(8, 1, 8, 4), PK["e"])
        s.stamp(["KrrrsK", ".KqqK."], 5, 5, PK)
    if kind in ("left", "single"):
        s.put(s.rect(0, 0, 3, 5), (0, 0, 0, 0))
        s.stamp(SHOE, 0, 0, PK)
    if kind in ("right", "single"):
        s.put(s.rect(12, 0, 15, 5), (0, 0, 0, 0))
        art = SHOE if kind == "right" else SHOE[:7] + ["..K.."]
        s.stamp([r[::-1] for r in art], 11, 0, PK)
        s.put(s.px((12, 1), (13, 1), (14, 1)), PK["s"])
    return s.rgba


# --- decorations -------------------------------------------------------------------------------
REED = [hx("2e2140"), hx("4a3560"), hx("6f5484"), hx("9a7ea6"), hx("cdb4c8")]       # stiff dusk-coloured sedge
GR = {"0": REED[0], "1": REED[1], "2": REED[2], "3": REED[3], "4": REED[4], "s": STAR[2], "S": STAR[4]}


def grass(k):
    """Sedge that stands bolt upright, as if hung by its tips; its seeds have come loose and stay in the air."""
    art = {1: ["......3.........",
               "......3.........",
               "..4...3....3....",
               "......2....3....",
               "...2..2....2....",
               "...2..2....2....",
               "...2..2..3.2....",
               "...1..2..3.2.2..",
               ".1.1.32..2.1.2..",
               ".1.1.3222.21.1..",
               ".1.12322.221.10.",
               ".001122122110100",
               "0001111111111000"],
           2: ["..........4.....",
               "................",
               "....3.....3.....",
               "....2.....3.....",
               ".1..2..2..2.....",
               ".1..2..2.22.1...",
               ".1.12.22.21.1.1.",
               ".001222122110100",
               "0001111111111000"],
           3: [".......4........",
               "......343.......",
               ".......3........",
               ".......2....4...",
               "..4....2...343..",
               ".343...2....3...",
               "..3....2....2...",
               "..2....2....2...",
               "..2..1.2.1..2...",
               "..1..1.2.1.21.1.",
               ".01.12122211110.",
               "0001111111111000"]}[k]
    s = Spr(T)
    s.stamp(art, 0, T - len(art), GR)
    return s.rgba


def rocks(k):
    s = Spr(T)
    if k == 1:                          # two offcuts of dressed stone
        for x0, y0, x1, lit in ((7, 11, 14, 0), (1, 9, 8, 1)):
            m = s.rect(x0, y0, x1, 15)
            s.put(R.dilate(m) & ~m, OUT)
            s.put(m, NIGHT[3] if lit else NIGHT[2])
            s.put(s.rect(x0, y0, x0 + 1, 15), NIGHT[2] if lit else NIGHT[1])
            s.put(s.rect(x0, y0, x1, y0), EDGE[3] if lit else EDGE[2])
            s.put(s.rect(x0, 15, x1, 15), NIGHT[1])
        s.put(s.px((8, 9), (7, 9), (8, 10)), NIGHT[2])
    else:                               # a stone that has lost its weight, over its own small shadow
        s.put(s.rect(5, 15, 11, 15), NIGHT[0])
        s.stamp(["..KKKKKKK..",
                 ".KgffffeeK.",
                 "K3344444eK.",
                 "K23344444eK",
                 "K2233344KK.",
                 ".K22233K...",
                 "..KK22K....",
                 "....KK....."], 3, 5, {"K": OUT, "2": NIGHT[2], "3": NIGHT[3], "4": hx("4b5882"), "e": EDGE[2], "f": EDGE[3], "g": EDGE[1]})
        s.stamp(["KK", "KK"], 12, 12, {"K": NIGHT[2]})
    return s.rgba


def vine(part):
    """A forgotten plumb line: staple, line with a rag of red thread, lead."""
    s = Spr(T)
    end = 5 if part == "end" else 15
    s.put(s.rect(7, 0, 7, end), LINE[1])
    s.put(s.rect(8, 0, 8, end), LINE[3])
    if part == "top":
        s.stamp(["KqqqqqrK", ".KqKKrK.", ".KqrsrK.", "..KqrK.."], 4, 0, PK)
    elif part == "mid":
        s.stamp([".lm.", "lllm", ".mm.", ".t..", "tt..", "t...", "t...", ".t.."], 6, 5, PK)
    else:
        bob(s, 8, 5, 7.6, 10.4, outline=OUT, band=BLOOD[3])
    return s.rgba


def lantern():
    """A pewter lamp hung on a short line: a star behind three bars, its cap below as well as above."""
    s = Spr(T)
    s.put(s.rect(7, 0, 7, 2), LINE[1])
    s.put(s.rect(8, 0, 8, 2), LINE[3])
    s.stamp([".....KK.....",
             "...KKrsKK...",
             "..KqqrrssK..",
             ".KKKKKKKKKK.",
             ".KyzYYYYzrK.",
             ".KyYWWWYYrK.",
             ".KzYWWWWYrK.",
             ".KyYWWWYYrK.",
             ".KyzYYYYzrK.",
             ".KKKKKKKKKK.",
             "..KpqqrrsK..",
             "...KKqrKK...",
             ".....KK....."], 2, 2, {"K": OUT, "p": PEWTER[1], "q": PEWTER[2], "r": PEWTER[3], "s": PEWTER[4],
                                     "y": STAR[1], "z": STAR[2], "Y": STAR[3], "W": STAR[5]})
    s.put(s.rect(5, 6, 5, 10) | s.rect(10, 6, 10, 10), PEWTER[2])
    return s.rgba


def wax():
    """Stubs of oxblood wax, somebody's vigil: pale flames, very straight."""
    s = Spr(T)
    for x, y, w in ((10, 11, 3), (1, 12, 3), (5, 8, 4)):
        m = s.rect(x, y, x + w - 1, 15)
        s.put(R.dilate(m) & ~m, OUT)
        s.put(m, BLOOD[3])
        s.put(s.rect(x, y, x, 15), BLOOD[2])
        s.put(s.rect(x + w - 1, y + 1, x + w - 1, 14), BLOOD[4])
        s.put(s.rect(x, y, x + w - 1, y), BLOOD[4])
        cx = x + w // 2 - (w == 4)
        s.stamp([".a", ".b", "bc", "bc"] if w == 4 else ["a", "b", "c"], cx, y - (4 if w == 4 else 3), {"a": STAR[2], "b": STAR[3], "c": STAR[5]})
    s.put(s.rect(3, 15, 14, 15) & ~s.alpha, BLOOD[1])
    s.put(s.rect(6, 9, 6, 11), BLOOD[4])
    return s.rgba


def crystal():
    """A splinter of a fallen star, driven into the floor."""
    s = Spr(T)
    cold = K.ramp("2c2444", "5c5276", "9a8ea4", "d6cba8", "f6eec4", "fffdf0")
    for pts, ridge in (([(10, 16), (13, 6), (15, 9), (14.6, 16)], 13), ([(1, 16), (1.4, 10), (4, 7), (6, 16)], 3.6),
                       ([(4, 16), (5, 6), (9, 0.6), (11, 7), (11, 16)], 8.4)):
        m = s.poly(pts)
        s.put(R.dilate(m) & ~m, OUT)
        s.put(m, cold[2])
        s.put(m & s.rect(int(ridge), 0, 15, 15), cold[3])
        s.put(m & s.rect(int(ridge) + 2, 0, 15, 15), cold[4])
        s.put(m & s.rect(0, 13, 15, 15), cold[1])
    s.put(s.rect(8, 3, 8, 8), cold[5])
    s.put(s.rect(1, 15, 14, 15) & ~s.alpha, OUT)
    return s.rgba


def slack():
    """A slack line between two staples, a strip of red thread knotted at its lowest point."""
    s = Spr(T)
    for pts, c in (([(2, 1), (3, 6), (6, 10), (10, 10), (13, 6), (14, 1)], 3), ([(2, 1), (5, 5), (8, 6), (11, 5), (14, 1)], 2)):
        q = [(int(round(x)), int(round(y))) for x, y in K.spline(pts, closed=False, steps=6)]
        m = s.line(*q)
        s.put(R.shift(m, 0, 1) & ~m, LINE[0])
        s.put(m, LINE[c])
    for x in (0, 12):
        s.stamp(["KqrK", "KqsK", ".KK."], x, 0, PK)
    s.stamp([".uu.", "utuu", ".tt.", ".t.t", "t..t", "t..."], 6, 9, {"t": BLOOD[3], "u": BLOOD[4]})
    return s.rgba


def face():
    """A carved face off some doorway. It fell here head-down, and nobody has turned it."""
    s = Spr(T)
    m = s.blob([(2, 15.8), (1.4, 11), (3, 6), (7, 3.6), (11.4, 4.6), (14, 9), (14, 15.8)]) | s.rect(2, 14, 13, 15)
    s.solid(m, NIGHT, tones=(2, 3, 4), outline=OUT, radius=5)
    s.put(s.rect(1, 14, 14, 15), NIGHT[2])              # its brow, now the foot
    s.put(s.rect(1, 13, 14, 13), NIGHT[4])
    s.stamp([".kkkk.", "k....k"], 5, 5, {"k": OUT})      # the mouth, turned over
    s.stamp(["ab", "ab", "aab"], 7, 8, {"a": NIGHT[2], "b": NIGHT[5]})
    for x in (3, 10):
        s.stamp(["kkk", "kkk"], x, 10, {"k": OUT})
        s.put(s.rect(x, 12, x + 2, 12), NIGHT[4])
    s.put(s.line((12, 5), (10, 7)), OUT)
    return s.rgba


def debris(k):
    s = Spr(T)
    if k == 1:                          # two trade weights, one on its side
        s.stamp(["...KKKKK........",
                 "...KsssrK.......",
                 "...KqKKrK.......",
                 "..KqrrrsK.......",
                 "..KqrrrsK.KKKK..",
                 ".KpqrrrrsKqrsKK.",
                 ".KpqqrrrsKqrrsrK",
                 ".KppqqqqrKqqrrrK",
                 ".KKKKKKKKKKKKKK."], 0, 7, PK)
    else:                               # a slab in three pieces
        for x0, x1, y0, dy in ((0, 5, 11, 1), (5, 10, 13, 0), (10, 15, 12, -1)):
            m = s.poly([(x0, y0 + dy), (x1, y0 - dy), (x1, y0 - dy + 4), (x0, y0 + dy + 4)]) & s.rect(0, 0, 15, 15)
            s.put(R.dilate(m) & ~m & ~s.alpha, OUT)
            s.put(m, NIGHT[2])
            s.put(m & ~R.shift(m, 0, 1), EDGE[3])
            s.put(m & R.shift(m & ~R.shift(m, 0, 1), 0, 1), NIGHT[3])
            s.put(m & ~R.shift(m, 1, 0), OUT)
    return s.rgba


def decor(name):
    head, _, tail = name.partition("_")
    if head in ("grass", "rocks", "debris"):
        return {"grass": grass, "rocks": rocks, "debris": debris}[head](int(tail))
    if head == "vine":
        return vine(tail)
    return {"lantern": lantern, "mushrooms": wax, "crystal": crystal, "roots": slack, "skull": face}[head]()


# --- detail tiles ------------------------------------------------------------------------------
def shade(level):
    out = np.zeros((T, T, 4), np.uint8)
    out[...] = (*DETAIL["shade"][:3], (0, 50, 96, 140)[level])
    return out


def backwall(level):
    """The same courses behind open air, plum with dusk. Level 2 is the same wall, fading."""
    s = Spr(T)
    s.rgba[...] = DETAIL["back"]
    s.put(s.rect(0, 7, 15, 7) | s.rect(0, 15, 15, 15) | s.rect(4, 0, 4, 7) | s.rect(12, 8, 12, 15), DETAIL["seam"])
    s.put(s.rect(5, 0, 10, 0) | s.rect(0, 8, 4, 8), DETAIL["accent"])
    if level == 2:
        s.rgba[..., 3] = 130
    return s.rgba


def foreground(k):
    """Before the characters: dark sedge, or the stump of an iron railing."""
    s = Spr(T)
    if k == 1:
        art = ["....1...........", "....1.....1.....", "....1.....1.....", ".1..1..2..1.....", ".1..1..2..1..1..", ".1..1..2..1..1..",
               ".1.11.12.11..1..", ".11111122111.11.", "1111111111111111"]
        s.stamp(art, 0, T - len(art), {"1": hx("120c1e"), "2": hx("241833")})
    else:
        iron, lit = hx("100d1c"), hx("262338")
        for x, top in ((2, 8), (7, 6), (12, 10)):
            s.put(s.rect(x, top, x + 1, 15) | s.px((x, top - 1)), iron)
            s.put(s.rect(x + 1, top, x + 1, 12), lit)
        s.put(s.rect(0, 13, 14, 14), iron)
        s.put(s.rect(0, 12, 14, 12), lit)
    return s.rgba


CUT = [hx("10122a"), hx("181c38"), hx("1b2040"), hx("2b335a"), hx("38426c"), hx("4a5480")]      # carving, close to the wall


def inlay(which):
    n = 32 if which in "ab" else 16
    s = Spr(n)
    if which == "a":                    # a round relief: the great balance, level
        disc = s.ell(16, 16, 14.4, 14.4)
        s.put(R.dilate(disc) & ~disc & s.rect(1, 1, 30, 30), CUT[0])
        s.put(disc, CUT[3])
        s.put(disc & ~s.ell(15.4, 16.8, 14, 14), CUT[4])
        s.put(s.ell(16, 16, 12, 12), CUT[1])
        s.put(s.ell(16, 16, 12, 12) & ~s.ell(16, 17, 12, 12), CUT[0])
        beam = s.rect(6, 11, 25, 12) | s.rect(15, 6, 16, 24) | s.rect(12, 24, 19, 25)
        pans = R.empty(n, n)
        for x in (7, 24):
            beam |= s.line((x, 12), (x - 2, 18)) | s.line((x, 12), (x + 2, 18))
            pans |= s.rect(x - 3, 18, x + 3, 18) | s.rect(x - 2, 19, x + 2, 19)
        s.put(R.shift(beam | pans, 0, 1), CUT[0])
        s.put(beam, CUT[4])
        s.put(pans, CUT[5])
        s.put(s.rect(15, 6, 16, 8), CUT[5])
    elif which == "b":                  # a walled-up window, its arch at the bottom
        hole = s.rect(8, 3, 23, 18) | s.ell(16, 18.6, 8, 8.4)
        frame = s.rect(4, 1, 27, 18) | s.ell(16, 18.6, 12, 12)
        s.put(frame, CUT[3])
        s.put(frame & ~R.shift(frame, 0, 1) | frame & ~R.shift(frame, -1, 0), CUT[4])
        s.put(hole, CUT[0])
        inner = hole & R.shift(hole, 1, 0) & R.shift(hole, 0, 1)
        s.put(inner, CUT[2])
        for y in (6, 11, 16, 21):
            s.put(inner & s.rect(0, y, 31, y), CUT[0])
        for x, y0 in ((14, 4), (18, 7), (12, 12), (20, 17), (15, 22)):
            s.put(inner & s.rect(x, y0, x, y0 + 3), CUT[0])
        for y in (6, 13):               # joints of the frame
            s.put((s.rect(4, y, 7, y) | s.rect(24, y, 27, y)) & frame, CUT[1])
        s.put(s.rect(14, 27, 14, 30) & frame | s.rect(18, 27, 18, 30) & frame, CUT[1])
        s.put((s.line((7, 24), (9, 22)) | s.line((25, 24), (23, 22))) & frame & ~hole, CUT[1])
    elif which == "c":                  # a lead weight let into the wall, stamped
        m = s.rect(3, 2, 12, 12)
        s.put(R.dilate(m) & ~m, CUT[0])
        s.put(m, hx("34364e"))
        s.put(s.rect(3, 2, 12, 2) | s.rect(12, 2, 12, 12), hx("4d4f68"))
        s.stamp(["kkkk", "...k", "..k.", ".k..", "kkkk"], 6, 5, {"k": hx("1a1c34")})
    else:                               # a letter slot with a wax seal over it
        s.put(s.rect(2, 9, 13, 13), CUT[0])
        s.put(s.rect(2, 13, 13, 13), CUT[4])
        s.put(s.rect(3, 10, 12, 11), hx("0c0d20"))
        s.stamp([".rr.", "rRRr", "rRrr", ".rr."], 6, 8, {"r": BLOOD[1], "R": BLOOD[2]})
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


# The ninth row: more of each edge and of the wall, picked at random by the game.
EXTRA_TERRAIN = [
    ("t_alt1", (0, 8), _nb("n"), 1, "top edge variant: a long coping stone"),
    ("t_alt2", (1, 8), _nb("n"), 2, "top edge variant: a worn joint"),
    ("t_alt3", (2, 8), _nb("n"), 3, "top edge variant: a lead cramp"),
    ("b_alt1", (3, 8), _nb("s"), 1, "bottom edge variant: a dentil gone, an iron eye"),
    ("l_alt1", (4, 8), _nb("w"), 1, "left wall variant"),
    ("r_alt1", (5, 8), _nb("e"), 1, "right wall variant"),
    ("c_alt9", (6, 8), _nb(), 9, "centre fill variant: joints elsewhere"),
    ("c_alt10", (7, 8), _nb(), 10, "centre fill variant: long stones"),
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


TILES = {"dusk": _tile}
