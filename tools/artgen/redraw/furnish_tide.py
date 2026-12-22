"""What the Slackwater brings into a lodging: the Falselight's lamp, a ferry's prow lantern, the tide clock.

The look of the other furnishings (furnish_lights.py) in the harbour's materials: salt-white stone, coral,
green brass, and drowned light instead of a fire.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr
from redraw.furnish_lights import FKEY, chain, edge, ink
from redraw.tide_tiles import BRASS, CORAL, GLASS, LIGHT, SALT, VERD

R = kit.R
TKEY = {"K": INK, "a": CORAL[1], "b": CORAL[2], "c": CORAL[3], "d": CORAL[4], "e": CORAL[5],
        "p": SALT[2], "q": SALT[3], "r": SALT[4], "s": SALT[5],
        "1": VERD[1], "2": VERD[2], "3": VERD[3], "4": VERD[4],
        "l": LIGHT[2], "f": LIGHT[3], "F": LIGHT[4], "H": LIGHT[5]}


def falselight_lamp():
    """The top of the lighthouse the Falselight wore: a banded stump on a lump of reef, still lit."""
    s = Spr(24, 32)
    s.stamp([
        "...........KK...........",
        "..........K34K..........",
        ".........KKKKKK.........",
        "........KcccddeK........",
        "......KKbccccdddKK......",
        ".....KbbccccccdddeK.....",
        ".....KKKKKKKKKKKKKK.....",
        "......K2lffFFfflK4K.....",
        "......K2ffFHHFffK4K.....",
        "......K2fFHHHHFfK4K.....",
        "......K2fFHHHHFfK4K.....",
        "......K2ffFHHFffK4K.....",
        "......K2lffFFfflK4K.....",
        "....KKKKKKKKKKKKKKKK....",
        "....K12222333333344K....",
        "....KKKKKKKKKKKKKKKK....",
        "......KpqqqrrrrssK......",
        "......KpqqqqrrrrsK......",
        "......KbccccccdddK......",
        "......KbbcccccccdK......",
        ".....KKpqqqqrrrrrsK.....",
        ".....KppqqqKKqrrrrK.....",
        ".....KppqqKaaKrrrrK.....",
        "...KKKpqqqKaaKqrrrKKK...",
        "..KccdKKqqKaaKrrKKcdeK..",
        ".KbccccdKKKKKKKKccccddK.",
        ".KbbKKccccddKbbcccKKcdK.",
        "KabKrsKccccccKbbcKrsKcdK",
        "KabKqrKbccccccKbbKqrKccK",
        "KaabKKbbbccccccbbbKKbccK",
        "KaaabbbbbbbbbbbbbbbbbbbK",
        "KKKKKKKKKKKKKKKKKKKKKKKK",
    ], 0, 0, TKEY)
    return s


def ferry_lantern():
    """A ferry's prow lamp on its chain: a green brass hood, a drowned light, a glass float for a weight."""
    s = Spr(16, 24)
    chain(s, 6, 0, 3)
    s.stamp([
        "......KKKK......",
        "....KK2334KK....",
        "...K12233344K...",
        "..K1222333344K..",
        "..KKKKKKKKKKKK..",
        "...K1lffffl4K...",
        "...K1ffFFff4K...",
        "...K1fFHHFf4K...",
        "...K1fFHHFf4K...",
        "...K1ffHHff4K...",
        "...K1lffffl4K...",
        "..KKKKKKKKKKKK..",
        "..K1222333344K..",
        "...KKKKKKKKKK...",
        "......K33K......",
        ".....KKKKKK.....",
        ".....KbcddK.....",
        ".....KbccdK.....",
        "......KKKK......",
        "................",
    ], 0, 4, TKEY)
    return s


def tide_clock():
    """A brass dial with one hand and no hours; the water behind the glass stands as high as outside."""
    s = Spr(24)
    foot = s.poly([(6, 22), (9, 17), (15, 17), (18, 22)])
    ink(s, foot)
    s.put(foot, CORAL[3])
    s.put(edge(foot, 1, 0), CORAL[5])
    s.put(edge(foot, -1, 0) | s.rect(0, 22, 23, 22) & foot, CORAL[2])
    rim, face = s.ell(12, 11, 10, 10), s.ell(12, 11, 7, 7)
    ink(s, rim)
    s.put(rim, BRASS[3])
    s.put(rim & ~s.ell(11.3, 11.7, 10, 10), BRASS[4])
    s.put(rim & ~s.ell(12.8, 10.2, 10, 10), BRASS[2])
    s.put(R.dilate(face), INK)
    s.put(face, GLASS[0])
    s.put(face & s.rect(0, 13, 23, 23), GLASS[2])
    s.put(face & s.rect(0, 16, 23, 23), GLASS[1])
    for x0, x1, y in ((5, 7, 12), (8, 11, 13), (12, 14, 12), (15, 18, 13)):
        s.put(face & s.rect(x0, y, x1, y), GLASS[4])
    s.put(face & s.ell(8.5, 7.5, 1.6, 1.6), SALT[4])                   # a pearl of a moon
    s.stamp(["....s", "...ss", "...s.", "..ss.", "..s.."], 12, 5, TKEY)    # the one hand
    s.stamp([".KK.", "KijK", "KhiK", ".KK."], 11, 10, FKEY)
    for x, y in ((12, 2), (12, 20), (3, 11), (21, 11)):               # four marks, no hours
        s.put(s.rect(x - 1, y - 1, x, y) & rim, BRASS[1])
    s.put(s.px((8, 15), (16, 16)), LIGHT[4])                          # two drowned lights far out
    return s


FURNISH = {"falselight_lamp": falselight_lamp, "ferry_lantern": ferry_lantern, "tide_clock": tide_clock}
