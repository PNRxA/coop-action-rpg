"""What the Plumbless brings into a lodging: a mobile of plumb bobs, a lamp that stands on its head, and the
Counterpoise's own scale, level at last. Built like furnish_tide.py, in the biome's materials."""
from __future__ import annotations

from artkit import INK, Spr
from redraw.dusk_kit import BLOOD, EDGE, LINE, NIGHT, PEWTER, PLUM, STAR

DKEY = {"K": INK, "0": NIGHT[1], "1": NIGHT[2], "2": NIGHT[3], "3": NIGHT[4], "4": NIGHT[5],
        "a": EDGE[1], "b": EDGE[2], "c": EDGE[3], "d": EDGE[4], "e": EDGE[5],
        "p": PEWTER[1], "q": PEWTER[2], "r": PEWTER[3], "s": PEWTER[4], "t": PEWTER[5],
        "u": BLOOD[2], "v": BLOOD[3], "w": BLOOD[4], "l": LINE[2], "m": LINE[3], "n": LINE[4],
        "x": PLUM[2], "y": PLUM[3], "z": PLUM[4], "f": STAR[2], "F": STAR[3], "G": STAR[4], "H": STAR[5]}


def plumb_mobile():
    """Two beams on one thread, three bobs and a star; none of them the same weight, all of them at rest."""
    s = Spr(32, 32)
    s.stamp([
        "..............KKKK..............",
        "..............KvwK..............",
        "...............mK...............",
        "...............mK...............",
        "...............mK...............",
        ".....KKKKKKKKKKKKKKKKKKKKKKK....",
        "....KabbbbbbccccccccddddddeK....",
        ".....KmKKKKKKKKwKKKKKKKKKmK.....",
        "......mK......KvK........mK.....",
        "......mK.......K.........mK.....",
        "......mK.................mK.....",
        "......mK.................mK.....",
        ".....KKKK........KKKKKKKKKKKKKKK",
        "....KrsstK......KabbbcccccdddddK",
        "....KqrssK.......KmKKKKKKKKKKmK.",
        "....KuvvwK........mK........mK..",
        "....KqrrsK........mK........mK..",
        "....KpqrsK........mK........mK..",
        ".....KqrK.........mK........mK..",
        ".....KprK.......KKKKK.......mK..",
        "......KK.......KrssstK......mK..",
        "......KK.......KqrrssK......FK..",
        "...............KuvvvwK.....KGK..",
        "...............KqrrrsK....KFHFK.",
        "...............KqqrrsK..KFGHHHGF",
        "................KqrrK.....KFHFK.",
        "................KpqrK......KGK..",
        "................KpqrK.......FK..",
        ".................KqK........K...",
        ".................KqK............",
        "..................K.............",
        "................................",
    ], 0, 0, DKEY)
    return s


def upside_lamp():
    """A table lamp the way they stand in Upside Row: on its shade, its foot in the air."""
    s = Spr(16, 24)
    s.stamp([
        "................",
        "....KKKKKKKK....",
        "...KbcccdddeK...",
        "...KabbbcccdK...",
        "....KKKKKKKK....",
        "......KrsK......",
        "......KqrK......",
        ".....KqrssK.....",
        ".....KuvvwK.....",
        ".....KpqrsK.....",
        "......KqrK......",
        "......KrsK......",
        ".....KKKKKK.....",
        "....KFGHHGFK....",
        "....KGHHHHGK....",
        "...KyyzzzzzzK...",
        "...KxyyzzzzzK...",
        "..KxyyyzfzzzzK..",
        "..KxyyyfGfzzzK..",
        "..KxyyyzfzzzzK..",
        ".KxxyyyyzzzzzzK.",
        ".KxxyyyyyzzzzzK.",
        ".KuvvvvvvwwwwwK.",
        ".KKKKKKKKKKKKKK.",
    ], 0, 0, DKEY)
    return s


def level_scale():
    """The Counterpoise's beam and pivot, small enough for a room: the pans level, the eye mild."""
    s = Spr(32)
    s.stamp([
        "..............KKKK..............",
        ".............K2334K.............",
        "............K1KKKK4K............",
        "...........K1KFGGFK4K...........",
        "...........K1KGHHGK4K...........",
        "...........K1KGHHGK3K...........",
        "...........K1KFGGFK3K...........",
        ".KKKKKKKKKKKK1KKKK3KKKKKKKKKKKK.",
        "KabbbbbbccccK122333KcccddddddeeK",
        "KaabbbbbbbccKK1233KKccccdddddddK",
        ".KKKKKKKKKKK.K1233K.KKKKKKKKKKK.",
        "..KqKvKqK....K1233K....KqKvKqK..",
        "..KK.v.KK....K1233K....KK.v.KK..",
        ".Kq..v..qK...K1233K...Kq..v..qK.",
        ".KK..v..KK...K1233K...KK..v..KK.",
        "Kq...v...qK..KKKKKK..Kq...v...qK",
        "KKKFKKKFKKK..K1223K..KKKKKKKKKKK",
        "KqrGfrsFsstK.K1233K.KqrrrrsssstK",
        ".KqqrrrrssK..K1233K..KqqrrrrssK.",
        "..KKpqqrKK...K1233K...KKpqqrKK..",
        "....KKKK.....K1233K.....KKKK....",
        ".............KuvvwK.............",
        ".............K1233K.............",
        ".............K1233K.............",
        "...........KKKKKKKKKK...........",
        "..........K1222333344K..........",
        "..........K0111222233K..........",
        "........KKKKKKKKKKKKKKKK........",
        ".......KabbbbcccccdddddeK.......",
        ".......K0111112222222233K.......",
        ".......K0011111122222223K.......",
        ".......KKKKKKKKKKKKKKKKKK.......",
    ], 0, 0, DKEY)
    return s


FURNISH = {"plumb_mobile": plumb_mobile, "upside_lamp": upside_lamp, "level_scale": level_scale}
