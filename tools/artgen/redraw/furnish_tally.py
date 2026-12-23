"""The two furnishings of the challenges' glint shelf: the lamp keepers' count of nights, and a jar of
what they are paid in. Dark oak, tallow brass, chips of lamp glass (doll_tally.py wears the same)."""
from __future__ import annotations

from artkit import BONE, EMBER, GOLD, INK, NAVY, TEAL, Spr
from redraw.furnish_lights import FKEY
from redraw.furnish_wall import OAK, picture_frame


def almanac_board():
    """Seven pegs to a week under the phases of the moon; a lit chip hangs for every night kept."""
    s = Spr(32)
    m = picture_frame(s, 0, 6, 31, 31, OAK)
    s.put(m, NAVY[0])
    s.put(m & s.rect(0, 10, 31, 15), NAVY[1])
    s.stamp([                               # the lamp on the ridge
        "....KKKK....",
        "...KhiiiK...",
        "...KIJWIK...",
        "...KJwwJK...",
        "...KIwyIK...",
        ".KKKKKKKKKK.",
        "KghhhhhiiihK",
        "KfggggggghgK",
        ".KKKKKKKKKK.",
    ], 10, 0, FKEY)
    moon = {"b": BONE[3], "c": BONE[4], "d": BONE[5], "n": NAVY[2]}
    for x, rows in ((5, [".nc.", "nncd", "nncc", ".nc."]), (11, [".cc.", "ccdd", "bccd", ".bc."]),
                    (17, [".cn.", "ccnn", "bcnn", ".cn."]), (23, [".nn.", "nnnn", "nnnn", ".nn."])):
        s.stamp(rows, x, 11, moon)
    s.put(s.rect(4, 16, 27, 16), GOLD[1])
    chips = ("JJJJJJJ", "JJJJy..")
    for r, week in enumerate(chips):
        for i, c in enumerate(week):
            x, y = 6 + 3 * i, 18 + 5 * r
            s.put(s.rect(x, y, x + 1, y), GOLD[2] if c == "." else GOLD[3])
            if c != ".":
                lo, hi, top = (EMBER[3], EMBER[4], EMBER[5]) if c == "y" else (TEAL[3], TEAL[4], TEAL[5])
                s.put(s.rect(x, y + 1, x + 1, y + 3), hi)
                s.put(s.px((x, y + 2), (x, y + 3)), lo)
                s.put(s.px((x + 1, y + 1)), top)
    return s


def jar_of_glints():
    """A corked jar two thirds full of lamp-glass chips, a few of them still warm."""
    s = Spr(16)
    s.stamp([
        ".....KKKKKK.....",
        "....KrsttuuK....",
        "....KrssttuK....",
        "...KKKKKKKKKK...",
        "...KHIIIJJJWK...",
        "....KKGGGHKK....",
        "...KHGGGGGGIK...",
        "..KHGGGGGGGJIK..",
        "..KHGJJGGGGWIK..",
        "..KHJJWGyyGJIK..",
        "..KHIJHooyJJIK..",
        "..KHyyHooHJWIK..",
        "..KHoyyHJJHIIK..",
        "..KHooHIJJHHIK..",
        "...KHHHHHHHIK...",
        "....KKKKKKKK....",
    ], 0, 0, FKEY)
    return s


FURNISH = {"almanac_board": almanac_board, "jar_of_glints": jar_of_glints}
