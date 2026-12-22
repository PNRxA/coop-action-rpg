"""What hangs on a lodging's walls: pictures, clock, curtained windows, tapestries and banners.

A step calmer than the floor pieces: large flat pictures, few tones, wide quiet folds.
"""
from __future__ import annotations

import artkit as kit
from artkit import CRIMSON, GOLD, INK, NAVY, TEAL, WOOD, Spr
from redraw.furnish_lights import FKEY, edge, ink
from redraw.hub_furniture import ROSE
from redraw.hub_stations import CLAY, PAPER, PLUM, WOOD_HI

R = kit.R
OAK = [*WOOD[:5], WOOD_HI]


# --- helpers ---------------------------------------------------------------------------------
def both(rows):
    """A woven picture is the same on either side: the left half and its reflection."""
    return [r + r[::-1] for r in rows]


def picture_frame(s, x0, y0, x1, y1, ramp, lo=1):
    """A moulded frame, three pixels wide with its inner ink line; returns the picture's mask."""
    s.put(s.rect(x0, y0, x1, y1), INK)
    s.put(s.rect(x0 + 1, y0 + 1, x1 - 1, y1 - 1), ramp[lo + 1])
    s.put(s.rect(x0 + 1, y0 + 1, x1 - 1, y0 + 1) | s.rect(x1 - 1, y0 + 1, x1 - 1, y1 - 1), ramp[lo + 2])
    s.put(s.rect(x0 + 1, y1 - 1, x1 - 2, y1 - 1) | s.rect(x0 + 1, y0 + 2, x0 + 1, y1 - 1), ramp[lo])
    s.put(s.rect(x0 + 3, y0 + 3, x1 - 3, y1 - 3), INK)
    return s.rect(x0 + 4, y0 + 4, x1 - 4, y1 - 4)


def rod(s, x0, x1, y, ramp=GOLD):
    """A curtain rod with a round knob at either end."""
    s.put(s.rect(x0 + 2, y, x1 - 2, y + 3), INK)
    s.put(s.rect(x0 + 2, y + 1, x1 - 2, y + 1), ramp[3])
    s.put(s.rect(x0 + 2, y + 2, x1 - 2, y + 2), ramp[1])
    key = {"K": INK, "a": ramp[1], "b": ramp[2], "c": ramp[3], "d": ramp[4]}
    for x in (x0, x1 - 3):
        s.stamp([".KK.", "KcdK", "KbcK", ".KK."], x, y, key)


def cloth(s, m, ramp, folds, lo=1):
    """Hanging cloth: `folds` = (x, width) of the lit ridges; a shaded valley runs left of each."""
    ink(s, m)
    s.put(m, ramp[lo + 1])
    for x, w in folds:
        s.put(m & s.rect(x, 0, x + w - 1, s.h), ramp[lo + 2])
        s.put(m & s.rect(x - 2, 0, x - 1, s.h), ramp[lo])


def banner(h, ramp, folds, hem, trim=GOLD, lo=1):
    """A 24 px wide cloth on a wooden rod with a cord to its nail; `hem` = points of the lower edge."""
    s = Spr(24, h)
    for a, b in (((11, 1), (4, 5)), ((12, 1), (19, 5))):
        s.put(R.dilate(s.line(a, b)), INK)
    for a, b in (((11, 1), (4, 5)), ((12, 1), (19, 5))):
        s.put(s.line(a, b), GOLD[1])
    s.stamp([".KK.", "KhiK", "KghK", ".KK."], 10, 0, FKEY)
    m = s.poly([(3, 8), (21, 8), *hem])
    cloth(s, m, ramp, folds, lo)
    s.put(m & ~R.shift(R.shift(m, 0, -1), 0, -1), trim[2])
    s.put(edge(m, 0, 1), trim[1])
    s.put(m & s.rect(0, 9, 23, 10), ramp[lo])
    rod(s, 0, 23, 5, WOOD)
    return s


# --- clock and pictures ----------------------------------------------------------------------
def wall_clock():
    """A dark gabled case, ten past seven on the dial, a fat brass bob below."""
    s = Spr(16, 32)
    s.stamp([
        ".......KK.......",
        "......KhiK......",
        "....KKKghKKK....",
        "..KKrssttttsKK..",
        ".KqrssttttttsrK.",
        "KKKKKKKKKKKKKKKK",
        "KqrrrrrrrrrrrrsK",
        "KqrKKKKKKKKKKrsK",
        "KqKKNNOOOOOOKKsK",
        "KqKNNOOKKOOOOKsK",
        "KqKNOOOKKOOOOKsK",
        "KqKNOOOKKOOOOKsK",
        "KqKNOOOKKOOOOKsK",
        "KqKNOOKKKOOOOKsK",
        "KqKQNKKOOOOONKsK",
        "KqKQNNOOOOONNKsK",
        "KqKKQNNNNNNNKKsK",
        "KqrKKKKKKKKKKrsK",
        "KqrrrhhhhhhrrrsK",
        ".KKKKKKKKKKKKKK.",
        ".KqKnnnghnnnKsK.",
        ".KqKnnnghnnnKsK.",
        ".KqKnnnghnnnKsK.",
        ".KqKnnKKKKnnKsK.",
        ".KqKnKghiiKnKsK.",
        ".KqKnKghhhKnKsK.",
        ".KqKnKfgghKnKsK.",
        ".KqKKnKKKKnKKsK.",
        ".KqrrrrrrrrrrsK.",
        "..KKqrrrrrrsKK..",
        "....KKKghKKK....",
        "......KKKK......",
    ], 0, 0, FKEY)
    return s


def old_map():
    """A plan of the ruins: three halls, a lake, the dotted way to a red cross."""
    s = Spr(32, 24)
    pic = picture_frame(s, 0, 1, 31, 22, OAK)
    key = {**FKEY, "w": WOOD[2], "t": CLAY[4], ".": PAPER[3]}
    s.stamp([
        "NNNNNNNNNNNNNNNNNNNNNNOO",
        "NwwwwwwwwNNNwwwwwwNNNOOO",
        "NwttttttwNNNwttttwNNNNOO",
        "NwttttttwwwwwttttwNNNNNN",
        "NwttttttttttttttqqNNNNNN",
        "NwttttttwwwwwtttqqwwwwwN",
        "NwwwttwwwNNNwwwwwwtttttw",
        "QNNwttwNNNNNNNNNwttltltw",
        "QIIwttwIIINNNNNNwqqtlttw",
        "QIIIIIIIIIINNNNNwttltltw",
        "QHHIIIIIIIHNNwNNwwwwwwwN",
        "QQHHHHHHHHQNwwwNNNNNNNNN",
        "QQQQQQQQQQQQQwQQQQQQQQQQ",
        "QQQQQQQQQQQQQQQQQQQQQQQQ",
    ], 4, 5, key, clip=pic)
    return s


def landscape_painting():
    """Sky, sun and green hills with one road: somewhere far above ground."""
    s = Spr(32, 24)
    pic = picture_frame(s, 0, 1, 31, 22, GOLD, 1)
    sky = kit.ramp("4b8fb8", "7cc0d0", "b9e2d4")
    s.put(pic, sky[0])
    s.put(pic & s.rect(0, 8, 31, 23), sky[1])
    s.put(pic & s.rect(0, 11, 31, 23), sky[2])
    s.stamp([".iij.", "iijjj", "iijjj", "iiijj", ".iii."], 21, 6, FKEY)
    s.stamp(["...OOO...", ".OOOOOOO.", "NNNNOOOOO"], 7, 7, FKEY, clip=pic)
    far = s.poly([(4, 15), (9, 11), (13, 14), (18, 12), (28, 15), (28, 19), (4, 19)]) & pic
    s.put(far, TEAL[2])
    near = s.blob([(2, 19), (6, 15), (13, 14.4), (19, 17), (30, 14), (30, 22), (2, 22)]) & pic
    s.put(near, FKEY["c"])
    s.put(near & ~R.shift(R.shift(near, 0, 1), 0, 1), FKEY["d"])
    s.stamp(["....ON", "...ON.", "..NNN.", "..NNNN"], 13, 15, FKEY, clip=pic)
    s.stamp([".bb.", "bbcb", "abbb", ".qq."], 6, 13, FKEY)
    for x, y in ((1, 2), (28, 2), (1, 19), (28, 19)):
        s.stamp(["hi", "gh"], x + (x > 9), y + (y > 9), FKEY)
    return s


def portrait_frame():
    """Somebody in a feathered hat with a very good smile."""
    s = Spr(16, 24)
    s.stamp([
        "....KKKKKKKK....",
        "..KKhhhhiiiiKK..",
        ".KghhKKKKKKhiiK.",
        ".KgKK666666KKiK.",
        "KghK66666&&&KhiK",
        "KgK6lll6&&&&6KhK",
        "KgKlmmml&&&66KhK",
        "KgKlmmmmm&666KhK",
        "KKllllllllll6KKK",
        "KgK6qDDEEEq66KhK",
        "KgK6qDKEEKE66KhK",
        "KgK6qDKEEKE66KhK",
        "KgK66DEEEEE66KhK",
        "KgK66CqEEqE66KhK",
        "KgK556DqqD655KhK",
        "KgK55NNCCNN55KhK",
        "KgK5FLNNNNLL5KhK",
        "KgKFFLLNNLLMFKhK",
        "KgKFFLLLLLLMMKhK",
        "KfgKFLLiLLLMKhhK",
        ".KfKKKKKKKKKKgK.",
        ".KffgggggggghhK.",
        "..KKffffffggKK..",
        "....KKKKKKKK....",
    ], 0, 0, FKEY)
    return s


# --- curtained windows -----------------------------------------------------------------------
# the free edge of a curtain, row by row: it hangs, then sweeps to the tie, then spreads again
SWEEP = (15, 15, 15, 15, 15, 14, 14, 14, 13, 13, 12, 12, 11, 11, 10, 10, 9, 9, 8, 8)
SPREAD = (8, 9, 9, 10, 10, 10, 11, 11, 11, 11, 11, 11)
FOLD = ((.30, 1), (.52, 2), (.80, 3), (1.0, 2))             # one fold from left to right: (end, tone)


def drape(s, ramp, y0, edges, left, flip):
    """Three broad folds between the outer side and the free edge."""
    rows = []
    for r, x1 in enumerate(edges):
        x0, w = left, x1 - left + 1
        for x in range(x0, x1 + 1):
            at = 39 - x if flip else x
            u = (x1 - x if flip else x - x0) + .5
            t = (u / w * 3) % 1
            rows.append((at, y0 + r, next(tone for end, tone in FOLD if t < end)))
    m = s.px(*[(x, y) for x, y, _ in rows])
    ink(s, m)
    for tone in (1, 2, 3):
        s.put(s.px(*[(x, y) for x, y, t in rows if t == tone]), ramp[tone])
    return m


def curtains(ramp, sky, view, mullion=True):
    """A painted night behind two heavy curtains tied back with gold; `view(s, pane)` adds the sky."""
    s = Spr(40)
    s.put(s.rect(9, 5, 30, 36), INK)
    pane = s.rect(10, 5, 29, 33)
    s.put(pane, sky[0])
    s.put(pane & s.rect(0, 18, 39, 39), sky[1])
    s.put(pane & s.rect(0, 26, 39, 39), sky[2])
    view(s, pane)
    if mullion:
        s.put(s.rect(19, 5, 19, 33), WOOD[2])
        s.put(s.rect(20, 5, 20, 33), WOOD[3])
        s.put(s.rect(10, 20, 29, 20), WOOD[3])
        s.put(s.rect(10, 21, 29, 21), WOOD[1])
    s.put(s.rect(7, 33, 32, 37), INK)
    s.put(s.rect(8, 34, 31, 34), WOOD[4])
    s.put(s.rect(8, 35, 31, 36), WOOD[2])
    for flip in (False, True):
        drape(s, ramp, 4, SWEEP, 2, flip)
        low = drape(s, ramp, 27, SPREAD, 1, flip)
        s.put(low & s.rect(0, 37, 39, 37), GOLD[2])
        s.put(low & s.rect(0, 38, 39, 38), GOLD[1])
        s.stamp(["KKKKKKKKK", "KghhhhiiK", "KfgggghhK", "KKKKKKKKK"], 31 if flip else 0, 24, FKEY)
        s.stamp(["hi", "gh", "gh", "KK"], 30 if flip else 8, 26, FKEY)
    rod(s, 0, 39, 1)
    return s


def red_curtains():
    """Lanternrest red; behind the panes a starry night over the hills."""
    def view(s, pane):
        s.stamp([".O.", "OOO", ".O."], 14, 9, FKEY)
        s.stamp([".j.", "jjj", ".j."], 23, 15, FKEY)
        s.put(s.rect(24, 8, 25, 8) | s.rect(15, 16, 16, 16), PAPER[2])
        hills = s.poly([(10, 31), (16, 25), (21, 28), (26, 23), (30, 26), (30, 34), (10, 34)]) & pane
        s.put(hills, NAVY[0])
        s.stamp(["ii", "oo"], 23, 28, FKEY)                                # one lit window, far off
    return curtains(CRIMSON, (NAVY[1], NAVY[2], NAVY[3]), view)


def plum_curtains():
    """Plum velvet and a great painted moon with a cloud across it."""
    def view(s, pane):
        moon = s.ell(20, 16, 5.6, 5.6) & pane
        s.put(R.dilate(moon) & pane, PLUM[3])
        s.put(moon, PAPER[3])
        s.put(moon & s.ell(20.8, 15, 5, 4.6), PAPER[4])
        s.stamp(["NNN", "NN."], 20, 16, FKEY)
        s.stamp(["NN"], 18, 13, FKEY)
        s.stamp(["....777777....", "..77777777777.", "77777777777777"], 13, 21, FKEY, clip=pane)
        s.stamp(["..666666....", "666666666666"], 12, 27, FKEY, clip=pane)
    return curtains(PLUM, (PLUM[0], PLUM[0], PLUM[1]), view, mullion=False)


# --- tapestries and banners -------------------------------------------------------------------
def moth_tapestry():
    """A great pale moth with long tails on plum wool, a gold fringe below."""
    s = banner(48, PLUM, ((6, 2), (18, 2)), [(21, 41), (3, 41)])
    s.stamp(both([
        "......h..",
        ".......h.",
        "NN.....h.",
        "NOONN...e",
        "QNOOONN.e",
        ".NOOOOONe",
        ".QN$$OOOh",
        "..N$i$OOh",
        "..QN$$OOg",
        "...QNNOOg",
        "....QNNOh",
        "..PNNNNPh",
        ".PNOOOOPg",
        ".PN$$OOPg",
        ".PN$$OOPh",
        ".PNOOOPeh",
        "..PNOOP.g",
        "...PNOP..",
        "...PNP...",
        "..PNP....",
        ".PNN.....",
        ".PP......",
    ]), 3, 15, {**FKEY, "e": PLUM[0], "P": PLUM[0]})
    for x in range(3, 21, 3):
        s.stamp(["KKKK", "KhgK", "KhgK", ".KK."], x - 1, 41, FKEY)
    return s


def lantern_tapestry():
    """Lanternrest's lamp in gold thread on deep blue, its light woven as two rings of rays."""
    s = banner(48, NAVY, ((6, 2), (18, 2)), [(21, 40), (12, 45.6), (3, 40)], lo=1)
    s.stamp(both([
        "......hh",
        ".....hg.",
        ".....hg.",
        "h.....gg",
        "hh...ghh",
        ".h..ghhi",
        "....gggg",
        "....goyy",
        "hhh.goyw",
        "hhh.gyww",
        "....gyww",
        "....goyw",
        ".h..gggg",
        "hh...ghh",
        "h.....gg",
        ".......g",
    ]), 4, 15, FKEY)
    return s


def seal_banner():
    """The Lantern Trials' teal seal: a ring round a lit diamond, on a swallow-tailed cloth."""
    s = banner(48, [TEAL[0], TEAL[0], TEAL[1], TEAL[2], TEAL[3], TEAL[4]], ((6, 2), (18, 2)),
               [(21, 46), (12, 39), (3, 46)])
    s.stamp(both([
        "....IIJJ",
        "..IIJJJJ",
        ".IJJ....",
        ".IJ....J",
        "IJ....JJ",
        "IJ...JJW",
        "IJ..JJWW",
        "IJ..JJWW",
        "IJ...JJW",
        "IJ....JJ",
        ".IJ....J",
        ".IIJ....",
        "..IIIIJJ",
        "....IIII",
    ]), 4, 17, FKEY)
    s.stamp(both(["...h", "..hh", "...h"]), 8, 12, FKEY)
    return s


def feather_banner():
    """A single rose feather on cream wool."""
    s = banner(40, PAPER, ((6, 2), (18, 2)), [(21, 33), (12, 38), (3, 33)], ROSE, lo=2)
    s.stamp([
        "..........$$$.",
        "........$%%&$.",
        "......$%%%&&$.",
        ".....$%%%#&&$.",
        "....$%%%#&&$..",
        "...$%%%#&&&$..",
        "...$%%#&&&$...",
        "..$%%%#&&$....",
        "..$%%#&&$$....",
        "..$%#&&&$.....",
        "..$%#&&$......",
        "...#$$$.......",
        "..##..........",
        ".##...........",
        ".#............",
    ], 5, 14, FKEY)
    return s


FURNISH = {
    "wall_clock": wall_clock, "old_map": old_map, "landscape_painting": landscape_painting,
    "portrait_frame": portrait_frame, "red_curtains": red_curtains, "plum_curtains": plum_curtains,
    "moth_tapestry": moth_tapestry, "lantern_tapestry": lantern_tapestry, "seal_banner": seal_banner,
    "feather_banner": feather_banner,
}
