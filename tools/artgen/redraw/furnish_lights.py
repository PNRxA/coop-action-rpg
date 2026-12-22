"""Lamps, candles and chandeliers of the lodgings, and the small helpers of the other furnish modules.

Same look as the hub (hub_stations.py): brass, forged iron, tallow, amber flames without an ink line.
The engine lights the room; here only the planes beside a flame turn warm.
"""
from __future__ import annotations

import artkit as kit
from artkit import CRIMSON, EMBER, GOLD, INK, MOSS, NAVY, SLATE, TEAL, Spr
from redraw.hub_furniture import ROSE
from redraw.hub_stations import KEY, PAPER, PLUM, fire

R = kit.R
# the hub's letters plus the cloth colours
FKEY = {**KEY, "5": PLUM[1], "6": PLUM[2], "7": PLUM[3], "8": PLUM[4],
        "k": CRIMSON[1], "l": CRIMSON[2], "m": CRIMSON[3], "v": CRIMSON[4],
        "A": NAVY[1], "F": NAVY[2], "L": NAVY[3], "M": NAVY[4],
        "#": ROSE[1], "$": ROSE[2], "%": ROSE[3], "&": ROSE[4], "!": SLATE[1], "9": SLATE[0]}


# --- helpers ---------------------------------------------------------------------------------
def ink(s, m):
    """An ink line round `m`, drawn before the shape itself."""
    s.put(R.dilate(m), INK)


def edge(m, dx, dy):
    """The pixels of a mask whose neighbour in direction (dx, dy) lies outside it."""
    return m & ~R.shift(m, -dx, -dy)


FLAME = ["..y.", ".yy.", ".ywo", "oywy", "owwy", ".wy."]
FLAME_L = [".y..", ".yy.", "oyy.", "oywy", "owwy", ".wy."]
FLAME_S = [".y.", ".yy", "oyy", "oww", ".w."]


def candle(s, x, top, foot, w=4, flame=FLAME):
    """A candle whose left edge of wax is at x; the wax under the flame is lit through."""
    s.put(s.rect(x - 1, top - 1, x + w, foot), INK)
    s.put(s.rect(x, top, x + w - 1, foot), PAPER[3])
    s.put(s.rect(x, top, x, foot), PAPER[2])
    s.put(s.rect(x + w - 1, top, x + w - 1, foot), PAPER[4])
    s.put(s.rect(x, top, x + w - 1, top), EMBER[5])
    s.stamp(flame, x + (w - len(flame[0])) // 2, top - len(flame), FKEY)


def chain(s, x, y0, y1, key=FKEY):
    """Oval links, four pixels wide with their outline, from row y0 to y1."""
    for y in range(y0, y1 + 1):
        s.stamp([("KhhK", "KggK", ".KK.")[(y - y0) % 3]], x, y, key)


# --- table and wall lights -------------------------------------------------------------------
def tallow_lamp():
    """A fat tallow stump, melted down one side, in a dish with a finger ring."""
    s = Spr(8, 16)
    s.stamp([
        "...y....",
        "...yy...",
        "..oyy...",
        "..oywy..",
        "..owwy..",
        ".KKwyKK.",
        ".KwNNwK.",
        ".KQNNOK.",
        ".KQNOOK.",
        ".KQNONK.",
        ".KONNOK.",
        "KKNNNOKK",
        "KhhhhiiK",
        "KfggghKK",
        ".KfggK..",
        ".KKKKK..",
    ], 0, 0, FKEY)
    return s


def candle_pair():
    """A tall and a short candle on one brass tray, their flames leaning together."""
    s = Spr(16)
    candle(s, 2, 7, 12, 4, ["..y..", "..yy.", ".oyy.", ".oywy", ".owwy", "..wy."])
    candle(s, 9, 9, 12, 4, FLAME_L)
    s.stamp(["ON", "NN"], 4, 8, FKEY)
    s.stamp([
        "KKKKKKKKKKKKKKKK",
        "KghhhhhhhhhhiihK",
        ".KKfggggggggfKK.",
        "...KKKKKKKKKK...",
    ], 0, 12, FKEY)
    return s


# --- standing lights -------------------------------------------------------------------------
def standing_lamp():
    """A pleated cream shade, warm at the hem, on a slim turned stem."""
    s = Spr(16, 40)
    s.stamp([
        ".....KKKKKK.....",
        "....KghhhiiK....",
        "....KNNNOOOK....",
        "...KQNNNOONOK...",
        "...KQNNNOONOK...",
        "..KQQNNOOONOOK..",
        "..KQNNNOOONOOK..",
        "..KQNNNOOONOOK..",
        ".KQQNNOOOOONOOK.",
        ".KQNNNOOOOONOOK.",
        ".KQNNwwwwwwwNOK.",
        "KQNywwwwwwwwwyNK",
        "KQyywwwwwwwwyyyK",
        "KfghhhhhhhhhhihK",
        "KKKKKKyyyyKKKKKK",
        "......KhhK.h....",
        "......KhhK.h....",
        "......KghKKhK...",
        "......KghKKiK...",
        "......KKKK.K....",
        "......KtuK......",
        "......KrsK......",
        ".....KghhiK.....",
        "......KKKK......",
        "......KrsK......",
        "......KrtK......",
        "......KrtK......",
        "......KrtK......",
        "......KrtK......",
        "......KrsK......",
        ".....KghhiK.....",
        "......KKKK......",
        "......KrtK......",
        "......KrtK......",
        ".....KqrstK.....",
        "...KKKKKKKKKK...",
        "..KghhhhhhiihK..",
        ".KKfgggggggghKK.",
        ".KggKKKKKKKKggK.",
        ".KKKK......KKKK.",
    ], 0, 0, FKEY)
    return s


def iron_candelabra():
    """Three candles on a forged stem that curls into two scrolls."""
    s = Spr(16, 32)
    candle(s, 1, 9, 12, 3, FLAME_S)
    candle(s, 12, 9, 12, 3, FLAME_S)
    candle(s, 6, 7, 12, 4)
    s.stamp([
        "KKKKK.KKKK.KKKKK",
        "KSTUKKTUUVKKTUVK",
        ".KTKKKKTUKKKKTK.",
        ".KSTK.KSTK.KTUK.",
        "..KSTKKSTKKTUK..",
        "...KSTTSTUTUK...",
        "....KKKSTKKK....",
        "......KSTK......",
        ".....KSTUVK.....",
        "......KKKK......",
        "......KSTK......",
        "......KTUK......",
        "......KSTK......",
        "......KTUK......",
        "......KSTK......",
        ".....KSTUVK.....",
        "....KSTKKTUK....",
        "..KKSTKSTKTUKK..",
        ".KSSTK.KK.KTUVK.",
        ".KKKK......KKKK.",
    ], 0, 12, FKEY)
    return s


def ember_brazier():
    """Coals heaped in a riveted iron bowl on three bent legs."""
    s = Spr(16, 24)
    fire(s, 8, 9, 5.6, 9.5, 0)
    s.stamp([
        "...KKK.KKK.KK...",
        "..KRooKyooKoRK..",
        ".KRoyyooywyyooK.",
        "KKKKKKKKKKKKKKKK",
        "KTUUUUUUUUVVVVVK",
        "KKSSTTTTTTTTUUKK",
        ".KSSTTTTTTTTUUK.",
        ".KSSTRRSTRRTUTK.",
        "..KSSTTTTTTUUK..",
        "...KKSSTTTTKK...",
        "....KKKKKKKK....",
        "...KSTKKKKTUK...",
        "...KSTKSTKTUK...",
        "..KSTK.KK.KTUK..",
        "..KSTK....KTUK..",
        ".KKSTKK..KKTUKK.",
        ".KSTTUK..KSTTUK.",
        ".KKKKKK..KKKKKK.",
    ], 0, 6, FKEY)
    return s


# --- hanging lights --------------------------------------------------------------------------
def hanging_lantern():
    """Wick's spare: a dented brass cage on a chain, one pane mended with a strip of tin."""
    s = Spr(8, 32)
    chain(s, 2, 0, 7)
    s.stamp([
        "..KKKK..",
        "..KhiK..",
        ".KKggKK.",
        ".KghhiK.",
        "KghhhiiK",
        "KKKKKKKK",
        "KgooyyhK",
        "KgoyyyhK",
        "KgoywyhK",
        "KgywwyhK",
        "KTUwwyhK",
        "KSTTwyhK",
        "KgKKKKhK",
        "KKhhiiKK",
        "KfggghhK",
        ".KKKKKK.",
        "..KghK..",
        "...KK...",
    ], 0, 8, FKEY)
    return s


def deep_lantern():
    """A diver's lamp: round glass in a green-brass cage, a cold teal flame, weed on the ring."""
    s = Spr(8, 32)
    rope = {**FKEY, "h": KEY["H"], "g": KEY["G"], "f": TEAL[0]}
    chain(s, 2, 0, 7, rope)
    s.stamp([
        "..KKKK..",
        "..KIJK..",
        ".KKHHKK.",
        ".KGHIJK.",
        "KGHHIIJK",
        "KKKKKKKK",
        ".KHJIHK.",
        "KHIJJIHK",
        "KIJWJJIK",
        "KIJWWJIK",
        "KIWWWJIK",
        "KHJWWIHK",
        ".KHIIHK.",
        "KKKKKKKK",
        "KGHHIIJK",
        ".KGHHIK.",
        "..KbKcK.",
        "..Kb.KbK",
        "...K..K.",
    ], 0, 8, rope)
    return s


PAPER_LAMP = [                              # a: dark, b: middle, c: light, d: hot heart
    "..KKKK..",
    ".KgghhK.",
    "KabbbccK",
    "KabddccK",
    "KabddcbK",
    ".KabbcK.",
    "..KKKK..",
    "...gg...",
]


def lantern_string():
    """Five paper lanterns in every dye on a sagging cord."""
    s = Spr(48, 16)
    cord = kit.spline([(0, 0), (8, 3), (16, 5), (24, 6), (32, 5), (40, 3), (47.5, 0)], closed=False, steps=6)
    m = s.line(*[(round(x), round(y)) for x, y in cord])
    s.put(R.dilate(m), INK)
    s.put(m, GOLD[1])
    for x, y, r in ((1, 3, CRIMSON), (10, 6, GOLD), (20, 7, TEAL), (30, 6, ROSE), (39, 3, MOSS)):
        s.stamp(PAPER_LAMP, x, y, {**FKEY, "a": r[2], "b": r[3], "c": r[4], "d": r[5] if r is not MOSS else MOSS[5]})
    return s


def brass_chandelier():
    """Five candles on a ring of brass under a turned stem, a glass drop at the foot."""
    s = Spr(40, 32)
    chain(s, 18, 0, 5)
    s.stamp([
        "..KKKK..",
        ".KghiiK.",
        "..KhiK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
        "..KghK..",
    ], 16, 6, FKEY)
    s.stamp([                               # two leafy scrolls under the crown
        ".KKK......KKK.",
        "KghhKKKKKKhhiK",
        "KgKhhhhhhiiKhK",
        "KKKKKKKKKKKKKK",
    ], 13, 8, FKEY)
    for x, top in ((2, 15), (10, 17), (18, 18), (26, 17), (34, 15)):
        candle(s, x, top, top + 5, 4)
    s.stamp([
        "KKKKKKK..........................KKKKKKK",
        "KghhhiKKKKKKKK............KKKKKKKKhhhihK",
        ".KfggghhhhiKKKKKKKKKKKKKKKKhhhhhhiigggK.",
        "..KKfggggghhhhhhiKKKKhhhhhhhhhhhhggfKK..",
        "....KKKffgggggghhhhiihhhhhhggggffKKK....",
        ".......KKKKKffggghhihggggfKKKKKK........",
        "............KKKKKghiKKKKKK..............",
        ".................KIJK...................",
        ".................KHJK...................",
        "..................KK....................",
    ], 0, 21, FKEY)
    return s


def ring_chandelier():
    """A black iron hoop on three chains with three fat, dripping candles."""
    s = Spr(40, 32)
    iron = {**FKEY, "h": KEY["U"], "g": KEY["T"], "f": KEY["S"]}
    chain(s, 18, 0, 3, iron)
    for x0, x1 in ((18, 4), (21, 35)):
        rope = s.line((x0, 5), (x1, 20))
        s.put(R.dilate(rope), INK)
        s.put(rope, KEY["T"])
    s.stamp([".KKKK.", "KSTUVK", ".KKKK."], 17, 3, FKEY)
    ring = s.ell(20, 22, 17.6, 4.4) & ~s.ell(20, 21.4, 14, 2.2)
    ink(s, ring)
    s.put(ring, SLATE[1])
    for x, top in ((3, 13), (31, 13), (17, 15)):
        foot = 21 if x != 17 else 24
        candle(s, x, top, foot, 6, ["..y...", "..yy..", ".oyyy.", ".oywyo", "oywwyo", ".owwy."])
        s.stamp(["NO", "NO", "N."], x + 3, top + 1, FKEY)
        s.stamp(["Q", "Q", "Q"], x + 1, top + 2, FKEY)
    s.stamp([
        "KKKK................................KKKK",
        "KSTTKK............................KKUUVK",
        "KSSTTTKKKKK..................KKKKKTTUUUK",
        ".KKSSTTTTTTKKKKKKKKKKKKKKKKKKTTTTUUUTKK.",
        "...KKSSTTTTTTTTTTTTTTTTTTTUUUUUUUTTKK...",
        ".....KKKSSSSTTTTTTTTTTTTTTTTTTTTKKK.....",
        "........KKKKKSSSSSSSSSSSSTTKKKKK........",
        ".............KKKKKKKKKKKKKK.............",
    ], 0, 21, FKEY)
    return s


FURNISH = {
    "tallow_lamp": tallow_lamp, "candle_pair": candle_pair, "standing_lamp": standing_lamp,
    "iron_candelabra": iron_candelabra, "ember_brazier": ember_brazier, "hanging_lantern": hanging_lantern,
    "deep_lantern": deep_lantern, "lantern_string": lantern_string, "brass_chandelier": brass_chandelier,
    "ring_chandelier": ring_chandelier,
}
