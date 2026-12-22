"""lodgings/naps.png: the pets asleep in their owner's room, one row each in catalogue order
(cosmetics.json `num`), breathing in and out. They lie on row 14 (the cushion is drawn apart); the
ones with a light have turned it down.
"""
from __future__ import annotations

import artkit as kit
from artkit import CRIMSON, EMBER, TEAL, hx
from redraw.companions_a import BAT, JELLY, MOTH, SPARK
from redraw.companions_b import CRAB, NEWT, RAY, SNAIL, SPRITE, WISP
from redraw.companions_kit import CELL, pet
from redraw.companions_tide import FERRY, WISP as DROWNED
from redraw.tide_tiles import LIGHT

DOZE = {"Z": hx("b4a6cc"), "z": hx("7d6f9c")}                       # the little sleep curls
CURL_IN = ["ZZ.", ".Z.", ".ZZ"]
CURL_OUT = ["zz", ".z"]

# lamps burn low: the hot letters take duller tones
LOW = {"o": EMBER[1], "y": EMBER[2], "w": EMBER[3]}


def nap(art, swell, key, puff=None):
    """Breathing out as drawn; breathing in, row `swell` is doubled, so the back rises by a pixel."""
    full = art[:swell] + [art[swell]] + art[swell:]
    puffs = ([(CURL_OUT, puff[0], puff[1] + 1)], [(CURL_IN, puff[0], puff[1] - 1)]) if puff else ((), ())
    return [pet([(rows, 2, CELL - 1 - len(rows))], {**key, **DOZE}, loose)
            for rows, loose in ((art, puffs[0]), (full, puffs[1]))]


NAPS = {
    # wings folded over the back like a blanket
    "glow_moth": nap([
        "..333...ff..",
        ".344433..f..",
        "2444443cddd.",
        "244s444ddddd",
        "2444443dKKKd",
        "2334433cdddd",
        ".oyo2bbbccc.",
        ".sos.aabbb.."], 2, {**MOTH, **LOW, "s": EMBER[2]}),
    # nothing but the lid, a claw and two shut eyes under the rim
    "potlid_crab": nap([
        ".....hh.....",
        ".....gg.....",
        "...223344...",
        "..22333334..",
        ".2222333334.",
        ".1111111111.",
        "bbcKKcKKcdd.",
        "bbbbccccccdd"], 4, CRAB),
    # a dim coal in its own little heap of ash
    "spark": nap([
        "....334.....",
        "...233344...",
        "..22333r34..",
        "..12rror33..",
        ".b11r22233b.",
        "bbcb1122bccb",
        "abbbccbbbbba"], 1, {**SPARK, "r": EMBER[1], "o": EMBER[2],
                            "a": hx("5a5062"), "b": hx("8a7f8c"), "c": hx("b5aaae")}),
    # sunk into itself, the sprouts hang
    "moss_sprite": nap([
        "..33....33..",
        ".3.334443.3.",
        "5.23344444.5",
        "w.23334444.w",
        ".22nnnnnnn3.",
        ".12nKKnKKn2.",
        "112nnnnnnn22",
        ".1112222221."], 3, {**SPRITE, "K": TEAL[2], "5": SPRITE["3"], "w": SPRITE["4"]}, (12, 2)),
    # the bell has settled over its arms
    "lantern_jelly": nap([
        "....3444....",
        "..33344455..",
        ".333ww44455.",
        ".233yy444444",
        "2233oo444443",
        "222333333333",
        "122222333332",
        "3.21.2.12.23"], 2, {**JELLY, **LOW}),
    # drawn into the shell, eyes in
    "pebble_snail": nap([
        "..3444......",
        ".334455.....",
        "33111444....",
        "23122144.dd.",
        "23131134dddd",
        "22133313dKKd",
        "12211133cddd",
        "bccccccccddb"], 1, SNAIL, (11, 5)),
    # flat on its belly, chin down, the coal on its tail gone dull
    "ember_newt": nap([
        "....333.444.",
        "...33r334444",
        "cc.33333KK34",
        "cc2233r33333",
        ".21112222333",
        "..33...33..."], 1, {**NEWT, "r": EMBER[1]}),
    # wrapped in its own wings
    "ink_bat": nap([
        "...2....3...",
        "...23..34...",
        "...233344...",
        "..23333344..",
        "..2KK3KK34..",
        ".3223t33224.",
        ".32233332244",
        ".22122221224",
        "..111221112."], 6, BAT, (12, 3)),
    # rolled up into its own tail
    "breath_wisp": nap([
        "......44....",
        ".....4..4...",
        "...3344.....",
        "..33445554..",
        ".33445555554",
        "2t34455nn5nn",
        "t23344555554",
        "211112233344",
        ".2233332211."], 3, {**WISP, "5": WISP["4"], "4": hx("cbdfe2")}),
    # draped over the cushion like a cloth
    "fathom_ray": nap([
        "....23344...",
        "..122333344.",
        ".1223yy33334",
        ".122ywwy3KK3",
        "11223yy33333",
        "1.122333333.",
        "q..1122223.2",
        "qqpp.111..11"], 1, {**RAY, **LOW}),
    # the bubble has settled, the flame is down to its pilot light
    "drowned_wisp": nap([
        "....33444...",
        "..332222W44.",
        ".32222222W44",
        "322222222224",
        "3222ffff2224",
        "322fFFFFf223",
        "312fFeFeF223",
        ".33333333333"], 2, {**DROWNED, "f": LIGHT[1], "F": LIGHT[2]}),
    # the skiff turned over for the night, the crab under it, the light in the gap
    "ferry_crab": nap([
        "...uuuuvv...",
        "..tgggGGGu..",
        ".tuuuuuuuvv.",
        "ttttttttuuuu",
        ".assssssssF.",
        "abcKKcKKcFFf",
        "aabbbccccbbb"], 1, {**FERRY, "f": LIGHT[1], "F": LIGHT[2]}),
}

FILES = {"lodgings/naps.png": lambda: kit.pack(list(NAPS.values()), (CELL, CELL), 2)}
