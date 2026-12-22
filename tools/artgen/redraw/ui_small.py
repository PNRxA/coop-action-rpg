"""The interface's small fittings (docs/art/UI_STYLE.md): health pips, pointer, slot selector, empty-slot
silhouettes, party frame, emote-wheel sockets and the chat bubble. The picture sheets are in ui_glyphs.py
(gamepad), ui_icons.py (HUD, emotes) and ui_marks.py (badges, quest marks); all of them use `KEY` and `art`.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import BOARD, BONE, BRASS, CRIMSON, EMBER, HIDE, INK, IRON, MOSS, NAVY, TEAL, VIOLET, Spr

R = kit.R

# One letter per tone, dark to light, for hand-placed pixels.
KEY = {"K": INK}
for _chars, _ramp in (("abcdef", BRASS), ("ghijlm", EMBER), ("nopqrs", CRIMSON), ("uvwxyz", BOARD), ("123456", IRON),
                      ("ABCDEF", TEAL), ("GHIJLM", MOSS), ("NOPQRS", NAVY), ("UVWXYZ", BONE),
                      ("0&9", (VIOLET[2], VIOLET[3], HIDE[5])), ("78", (HIDE[3], HIDE[4]))):
    KEY.update(zip(_chars, _ramp))


def art(rows, w=None, h=None, x=0, y=0, key=KEY, base=None):
    """Pixels typed as rows of `KEY` letters, on a fresh (or given) canvas. Rows must be equally long."""
    assert len({len(r) for r in rows}) == 1, [f"{len(r)}: {r}" for r in rows]
    s = base or Spr(w or len(rows[0]), h or len(rows))
    s.stamp(rows, x, y, key)
    return s


def strip(cells):
    return kit.pack([cells], (cells[0].w, cells[0].h), len(cells))


def cut_box(s, x0, y0, x1, y1, cut=1):
    """A rectangle with its corners cut by `cut` steps."""
    m = s.rect(x0, y0, x1, y1)
    for i in range(cut):
        for j in range(cut - i):
            m[[y0 + j, y0 + j, y1 - j, y1 - j], [x0 + i, x1 - i, x0 + i, x1 - i]] = False
    return m


# --- health -----------------------------------------------------------------------------------
def health_pip(full):
    if full:
        return art([
            "............",
            "..KKK..KKK..",
            ".KrrqKKqqqK.",
            "KrssqqqqqqpK",
            "KrsqqqqqqppK",
            "KrqqqqqqqppK",
            "KqqqqqqqpppK",
            ".KqqqqqpppK.",
            "..KqqqpppK..",
            "...KqpppK...",
            "....KppK....",
            ".....KK....."])
    return art([                            # an iron rim round nothing: hollow, not only grey
        "............",
        "..KKK..KKK..",
        ".K333KK333K.",
        "K3uuu33uuu3K",
        "K3uuuuuuuu2K",
        "K3uuuuuuuu2K",
        "K3uuuuuuuu2K",
        ".K3uuuuuu2K.",
        "..K3uuuu2K..",
        "...K2uu2K...",
        "....K22K....",
        ".....KK....."])


# --- mouse and focus --------------------------------------------------------------------------
def pointer():
    """An arrowhead of brass: a bright face, a dark cheek. The tip is pixel (1, 1)."""
    return art([
        "KK..............",
        "KfK.............",
        "KffK............",
        "KfeeK...........",
        "KfeeeK..........",
        "KfeeedK.........",
        "KfeeeddK........",
        "KfeeedddK.......",
        "KfeeeddddK......",
        "KfeeeddddcK.....",
        "KfeedKKKKKK.....",
        "KfeKcdK.........",
        "KeK.KcdK........",
        "KK..KccK........",
        ".....KK.........",
        "................"])


def selector(f):
    """Brackets round a 20x20 slot; the second frame closes in by a pixel and burns hotter."""
    s = Spr(24)
    corner = art(["eeeeeeK", "eeeeeK.", "eeKKK..", "eeK....", "eeK....", "eK.....", "K......"] if f == 0 else [
        "KKKKKKKK", "KffffffK", "KfffffK.", "KffKKK..", "KffK....", "KffK....", "KfK.....", "KK......"]).rgba
    if f == 0:
        corner = corner.copy()
        corner[1, 1] = BRASS[2]
    n = len(corner)
    s.rgba[:n, :n] = corner
    s.rgba[:n, 24 - n:] = corner[:, ::-1]
    low = corner.copy()                     # lit from above: the lower pair is a tone darker
    for a, b in ((5, 4), (4, 3)) if f else ((4, 3),):
        low[np.all(corner == BRASS[a], axis=-1)] = BRASS[b]
    s.rgba[24 - n:, :n] = low[::-1]
    s.rgba[24 - n:, 24 - n:] = low[::-1, ::-1]
    return s


# --- empty equipment slots ---------------------------------------------------------------------
PLACEHOLDER = {
    "headgear": [                           # a brimmed hood-hat
        "................",
        "................",
        "......yyyy......",
        "....yyyyyyyy....",
        "...yyyyyyyyyx...",
        "...yyyyyyyyxx...",
        "..yyyyyyyyyxxx..",
        "..yyyyyyyyyxxx..",
        "..yyyyyyyyxxxx..",
        "..vvvvvvvvvvvv..",
        ".yyyyyyyyyyyxxx.",
        "yyyyyyyyyyyxxxxx",
        ".xxxxxxxxxxxxxx.",
        "................",
        "................",
        "................"],
    "top": [
        "................",
        "...yyy....yyy...",
        "..yyyyyvvyyyyx..",
        ".yyyyyyyyyyyyxx.",
        "yyyyyyyyyyyyyxxx",
        "yyyvyyyyyyyxvxxx",
        "yyyvyyyyyyyxvxxx",
        ".yvvyyyyyyyxvvx.",
        "...yyyyyyyyxx...",
        "...yyyyyyyyxx...",
        "...vvvvvvvvvv...",
        "...yyyyyyyyxx...",
        "...yyyyyyyxxx...",
        "...xxxxxxxxxx...",
        "................",
        "................"],
    "bottom": [
        "................",
        "...yyyyyyyyxx...",
        "...vvvvvvvvvv...",
        "...yyyyyyyyxx...",
        "...yyyyyyyyxx...",
        "...yyyyyyyyxx...",
        "...yyyyvvyyxx...",
        "...yyyy..yyxx...",
        "...yyyx..yyxx...",
        "...yyyx..yyxx...",
        "...yyyx..yyxx...",
        "...yyyx..yyxx...",
        "..vvvvv..vvvvv..",
        "..yyyxx..yyxxx..",
        "..xxxxx..xxxxx..",
        "................"],
    "cape": [
        "................",
        ".....yyyyxx.....",
        "....yyyyyyxx....",
        "....yyyvvyxx....",
        "...yyyyyyyyxx...",
        "...yyyvyyvyxx...",
        "...yyyvyyvyxx...",
        "..yyyyvyyvyxxx..",
        "..yyyyvyyvyxxx..",
        "..yyyvyyyyvxxx..",
        ".yyyyvyyyyvxxxx.",
        ".yyyyvyyyyvxxxx.",
        ".yyyyvyyyyvxxxx.",
        ".xxx.xxxxxx.xxx.",
        "......xx.....x..",
        "................"],
    "weapon": [
        "................",
        "............yyy.",
        "...........yyyx.",
        "..........yyyx..",
        ".........yyyx...",
        "........yyyx....",
        ".......yyyx.....",
        "..yy..yyyx......",
        "..yyyyyyx.......",
        "...yyyyx........",
        "....yyyy........",
        "...yyxyyy.......",
        "..yyx..yx.......",
        ".yyx............",
        ".xx.............",
        "................"],
    "accessory": [                          # a ring with a set stone
        "................",
        "......yyyy......",
        ".....yyyyxx.....",
        ".....yyyxxx.....",
        "......yxxx......",
        ".....yyyyxx.....",
        "....yyyyyyyx....",
        "...yyyy..yyxx...",
        "...yyy....xxx...",
        "...yy......xx...",
        "...yy......xx...",
        "...yyy....xxx...",
        "...xyyy..xxxx...",
        "....xxxxxxxx....",
        "......xxxx......",
        "................"],
}


def placeholder(kind):
    s = art(PLACEHOLDER[kind])
    a = s.alpha
    s.put(a & ~R.shift(a, 0, 1), BOARD[5])           # a thin light on top, so it shows in the well
    return s


# --- party frame ------------------------------------------------------------------------------
def party_frame():
    """80x24. Fixed holes (ui.json `party_frame`): portrait 3,3 18x18; name 24,4 52x6; hp 24,12 and mana
    24,17, both 52x4."""
    s = Spr(80, 24)
    s.put(cut_box(s, 0, 0, 79, 23, 2), INK)
    s.put(cut_box(s, 1, 1, 78, 22), IRON[1])
    s.put(s.rect(2, 1, 77, 1), IRON[3])
    s.put(s.rect(2, 2, 77, 21), BOARD[2])
    s.put(s.rect(22, 2, 77, 3), BOARD[3])
    s.put(s.rect(1, 1, 22, 22) & cut_box(s, 1, 1, 78, 22), BRASS[2])      # the portrait's brass
    s.put(s.rect(2, 1, 22, 1), BRASS[3])
    s.put(s.rect(2, 22, 22, 22), BRASS[1])
    s.put(s.rect(2, 2, 21, 21), INK)
    s.put(s.rect(3, 3, 20, 20), BOARD[1])
    s.put(s.rect(23, 4, 23, 9) | s.rect(24, 3, 75, 3) | s.rect(76, 4, 76, 9), BOARD[3])
    s.put(s.rect(24, 4, 75, 9), BOARD[1])
    for y in (12, 17):
        s.put(s.rect(23, y - 1, 76, y + 4), INK)
        s.put(s.rect(24, y, 75, y + 3), BOARD[0])
    s.put(s.rect(24, 16, 75, 16), BOARD[3])
    return s


# --- emote wheel ------------------------------------------------------------------------------
def disc(s, inset, shrink=0):
    """A round plate from the number of empty pixels before each row (top half, mirrored)."""
    m = np.zeros((s.h, s.w), bool)
    rows = list(inset) + list(inset)[::-1]
    y0 = (s.h - len(rows)) // 2
    for i, k in enumerate(rows):
        m[y0 + i, k:s.w - k] = True
    for _ in range(shrink):
        m = R.erode(m)
    return m


def wheel_slot(active):
    """An iron socket; the chosen one is brass, twice as thick, with four claws that hold the picture."""
    s = Spr(24)
    ring = [9, 7, 5, 4, 3, 3, 2, 2, 1, 1, 1]
    m = disc(s, ring)
    s.put(m, INK)
    for k, (up, low) in enumerate(((BRASS[4], BRASS[2]), (BRASS[3], BRASS[1])) if active else ((IRON[3], IRON[1]),)):
        rim = disc(s, ring, k + 1)
        s.put(rim, low)
        s.put(rim & s.rect(0, 0, 23, 9), up)
    n = 3 if active else 2
    s.put(disc(s, ring, n), BOARD[0])
    face = disc(s, ring, n + 1)
    s.put(face, BOARD[4] if active else BOARD[1])
    if active:
        claw = art(["..KKKK..", ".KffffK.", ".KfeedK.", "..KdcK..", "...KK..."]).rgba
        for turn in range(4):
            c = np.rot90(claw, turn)
            y, x = ((0, 8), (8, 0), (19, 8), (8, 19))[turn]
            part = s.rgba[y:y + c.shape[0], x:x + c.shape[1]]
            part[c[..., 3] > 0] = c[c[..., 3] > 0]
    return s


# --- speech ------------------------------------------------------------------------------------
def chat_bubble():
    """12x12 nine-slice, margins 4: parchment, a lit upper edge and a worn lower one."""
    s = Spr(12)
    s.put(cut_box(s, 0, 0, 11, 11, 2), INK)
    s.put(cut_box(s, 1, 1, 10, 10), BONE[4])
    s.put(s.rect(2, 1, 9, 1), BONE[5])
    s.put(s.rect(2, 10, 9, 10), BONE[3])
    return s


def chat_tail():
    return art(["KYYYYYK", ".KYYYK.", ".KYYXK.", "..KXK..", "...K..."])


FILES = {
    "ui/health_pip_full.png": lambda: health_pip(True),
    "ui/health_pip_empty.png": lambda: health_pip(False),
    "ui/pointer.png": pointer,
    "ui/selector_0.png": lambda: selector(0),
    "ui/selector_1.png": lambda: selector(1),
    "ui/party_frame.png": party_frame,
    "ui/wheel_slot.png": lambda: wheel_slot(False),
    "ui/wheel_slot_active.png": lambda: wheel_slot(True),
    "ui/chat_bubble.png": chat_bubble,
    "ui/chat_tail.png": chat_tail,
    **{f"ui/slot_placeholder_{k}.png": (lambda k=k: placeholder(k)) for k in PLACEHOLDER},
}
