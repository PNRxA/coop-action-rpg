"""Deeds (docs/DEEDS.md): the lantern that says how a deed stands, on its bit of string, and a rail of them for one's
room. `ui/deeds.png`: 16x16 cells, `STATES` in order (`nodes/game/deeds.rs` picks one)."""
from __future__ import annotations

import artkit as kit
from artkit import BONE, EMBER, GOLD, INK, NAVY, SLATE, WOOD, Spr
from redraw.furnish_lights import FKEY

# unlit, then lit from the bottom up as steps are done; the shuttered one of a hidden deed.
STATES = ("dark", "quarter", "half", "most", "lit", "shut")

IRON = {"K": INK, "s": BONE[2], "a": SLATE[1], "b": SLATE[2], "c": SLATE[3], "d": SLATE[4], "g": NAVY[1], "h": NAVY[2], "i": NAVY[3]}
BRASS = {"K": INK, "s": BONE[3], "a": GOLD[1], "b": GOLD[2], "c": GOLD[3], "d": GOLD[4], "g": NAVY[1], "h": NAVY[2], "i": NAVY[3]}
FRAME = [
    "ss....KKKK....ss",
    ".sssssKcdKsssss.",
    "......KbcK......",
    ".....KKKKKK.....",
    "....KabbccdK....",
    "...KabbbcccdK...",
    "...KKKKKKKKKK...",
    "...KbghhhiicK...",
    "...KbghhhhicK...",
    "...KbgghhhicK...",
    "...KbgghhhhcK...",
    "...KbggghhhcK...",
    "...KKKKKKKKKK...",
    "...KabbbcccdK...",
    "....KKKKKKKK....",
    "................",
]
SHUT = [
    "KKKKKKKKKK",
    "KbabbccbcK",
    "KbKKKKKKcK",
    "KbabbccbcK",
    "KbKKKKKKcK",
    "KbabbccbcK",
]


def lantern(state):
    lit = STATES.index(state) if state != "shut" else 0
    s = Spr(16)
    s.stamp(FRAME, 0, 0, BRASS if lit else IRON)
    if state == "shut":
        s.stamp(SHUT, 3, 6, IRON)
        s.put(s.px((8, 9)), EMBER[4])                 # something is in there
        return s
    if lit:
        rows = (0, 1, 2, 4, 5)[lit]                   # of the five rows of glass
        for k in range(rows):
            y = 11 - k
            s.put(s.rect(5, y, 10, y), EMBER[4])
            s.put(s.rect(5, y, 5, y) | s.rect(10, y, 10, y), EMBER[3])
        top = 12 - rows
        s.put(s.rect(6, max(top + 1, 8), 9, 11) if rows > 2 else s.rect(7, top, 8, 11), EMBER[5])
        s.put(s.rect(7, top, 8, top), kit.BONE[5])
    return s


SMALL = {
    "round": ["..KK..", ".KhiK.", "KghhiK", "K3122K", "K3121K", "K3311K", "KghhiK", ".KKKK."],
    "tall": ["..KK..", ".KhiK.", "KghhiK", ".K12K.", ".K12K.", ".K31K.", ".K31K.", "KghhiK", ".KKKK."],
    "fat": ["..KK..", ".KhiK.", "KhhhiK", "K1122K", "K3112K", "KghhiK", ".KKKK."],
}


def lantern_pegs():
    """An oak rail with five pegs and a lantern on each, no two alike; the last one still to be lit."""
    s = Spr(48, 24)
    s.stamp([
        "K" * 48,
        "K" + "e" * 45 + "dK",
        "K" + "d" * 30 + "c" * 15 + "bK",
        "K" + "c" * 45 + "bK",
        "K" * 48,
    ], 0, 0, {"K": INK, "b": WOOD[1], "c": WOOD[2], "d": WOOD[3], "e": WOOD[4]})
    for x in (2, 44):
        s.stamp(["hi", "gh"], x, 2, FKEY)
    for i, (shape, drop) in enumerate((("fat", 3), ("tall", 5), ("round", 1), ("tall", 2), ("round", 6))):
        x = 1 + 10 * i
        on = i != 4
        s.stamp(["KhK", "KgK"], x + 1, 3, FKEY)
        s.put(s.rect(x + 1, 5, x + 3, 5 + drop), INK)
        s.put(s.rect(x + 2, 5, x + 2, 5 + drop), BONE[2])
        key = {**FKEY, "1": EMBER[4] if on else NAVY[2], "2": EMBER[5] if on else NAVY[3], "3": EMBER[3] if on else NAVY[1]}
        s.stamp(SMALL[shape], x, 6 + drop, key)
    return s


FURNISH = {"lantern_pegs": lantern_pegs}
FILES = {"ui/deeds.png": lambda: kit.pack([[lantern(k) for k in STATES]], (16, 16), len(STATES))}
