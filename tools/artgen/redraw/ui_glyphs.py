"""Gamepad glyphs, 14x14 (order: frontend_art.PAD_GLYPHS). The outline says what kind of control it is, the
hand-set letters say which: round face buttons, flat bumpers, tall slanted triggers, a stick cap with an
arrow down for "press", a round plate with four arrows for "tilt", a cross with one lit arm.
"""
from __future__ import annotations

import numpy as np

from artkit import BONE, BRASS, CRIMSON, INK, IRON, TEAL, VIOLET, Spr
from frontend_art import PAD_GLYPHS
from redraw.ui_small import art, disc, strip

FACE = {        # 6x7, two-pixel strokes
    "a": [".####.", "##..##", "##..##", "######", "##..##", "##..##", "##..##"],
    "b": ["#####.", "##..##", "##..##", "#####.", "##..##", "##..##", "#####."],
    "x": ["##..##", "##..##", ".####.", "..##..", ".####.", "##..##", "##..##"],
    "y": ["##..##", "##..##", ".####.", "..##..", "..##..", "..##..", "..##.."],
}
PAIR = {        # up to 12 px wide
    "lb": ["##....####.", "##....##.##", "##....##.##", "##....####.", "##....##.##", "##....##.##", "#####.####."],
    "rb": ["####..####.", "##.##.##.##", "##.##.##.##", "####..####.", "###...##.##", "##.#..##.##", "##.##.####."],
    "lt": ["##...######", "##.....##..", "##.....##..", "##.....##..", "##.....##..", "##.....##..", "####...##.."],
    "rt": ["####.######", "##.##..##..", "##.##..##..", "####...##..", "###....##..", "##.#...##..", "##.##..##.."],
    "l3": ["##....####.", "##.......##", "##.......##", "##.....###.", "##.......##", "##.......##", "#####.####."],
    "r3": ["####..####.", "##.##....##", "##.##....##", "####...###.", "###......##", "##.#.....##", "##.##.####."],
}
TILT = {        # 5x6
    "ls": ["##...", "##...", "##...", "##...", "##...", "#####"],
    "rs": ["####.", "##.##", "##.##", "####.", "##.#.", "##.##"],
}
SIGN = {
    "back": ["..##....", ".###....", "########", ".###....", "..##...."],
    "start": ["########", "........", "########", "........", "########"],
    "home": ["...##...", "..####..", ".######.", "########", ".##..##.", ".##..##.", ".##..##."],
}
ROUND = [4, 2, 1, 1, 0, 0, 0]
FACE_RAMP = {"a": BRASS, "b": CRIMSON, "x": TEAL, "y": VIOLET}


def rows_mask(spans):
    """{row: (first, last)} -> mask"""
    m = np.zeros((14, 14), bool)
    for y, (a, b) in spans.items():
        m[y, a:b + 1] = True
    return m


def cap(s, mask, ramp, body=2, lip=1, top=None):
    """Raised cap: ink rim, a lit upper edge, a flat face and a darker lower lip."""
    inside = mask & ~edge(mask)
    s.put(mask, INK)
    s.put(inside, ramp[body])
    s.put(inside & edge(inside, up=True), ramp[top or body + 1])
    s.put(inside & edge(inside, down=True), ramp[lip])


def edge(m, up=False, down=False):
    p = np.pad(m, 1)
    n, s_, w, e = p[:-2, 1:-1], p[2:, 1:-1], p[1:-1, :-2], p[1:-1, 2:]
    return m & ~(n if up else s_ if down else n & s_ & w & e)


def letters(s, rows, x, y, col=BONE[5]):
    art(rows, x=x, y=y, key={"#": col}, base=s)


def glyph(key):
    s = Spr(14)
    if key in FACE:
        ramp = FACE_RAMP[key]
        cap(s, disc(s, ROUND), ramp, *((1, 0) if key == "a" else (2, 1)))
        letters(s, FACE[key], 4, 3)
    elif key == "home":
        cap(s, disc(s, ROUND), IRON, 1, 0)
        letters(s, SIGN[key], 3, 3, BRASS[4])
    elif key in ("back", "start"):
        cap(s, rows_mask({3: (2, 11), 4: (1, 12), **{y: (0, 13) for y in range(5, 10)}, 10: (1, 12), 11: (2, 11)}), IRON, 1, 0)
        letters(s, SIGN[key], 3, 5)
    elif key in ("lb", "rb"):
        m = rows_mask({2: (4, 12), 3: (2, 13), 4: (1, 13), **{y: (0, 13) for y in range(5, 12)}, 12: (1, 12)})
        cap(s, m if key == "lb" else m[:, ::-1], IRON, top=4)
        letters(s, PAIR[key], 1 if key == "rb" else 2, 4)
    elif key in ("lt", "rt"):
        m = rows_mask({0: (9, 12), 1: (6, 13), 2: (4, 13), 3: (2, 13), 4: (1, 13), **{y: (0, 13) for y in range(5, 13)}, 13: (1, 12)})
        cap(s, m if key == "lt" else m[:, ::-1], IRON, top=4)
        letters(s, PAIR[key], 1 if key == "rt" else 2, 5)
    elif key in ("l3", "r3"):
        cap(s, rows_mask({0: (3, 10), 1: (1, 12), **{y: (0, 13) for y in range(2, 9)}, 9: (1, 12), 10: (3, 10)}), IRON)
        letters(s, PAIR[key], 1, 1)
        art(["KKeeeeKK", ".KKeeKK.", "..KKKK.."], x=3, y=11, base=s)      # push down
    elif key in ("ls", "rs"):
        cap(s, disc(s, ROUND), IRON, 1, 0)
        tip = np.array([[0, 1, 1, 0], [1, 1, 1, 1]], bool)
        for turn in range(4):
            t = np.rot90(tip, turn)
            y, x = ((1, 5), (5, 1), (11, 5), (5, 11))[turn]
            s.rgba[y:y + t.shape[0], x:x + t.shape[1]][t] = BRASS[4]
        letters(s, TILT[key], 5, 4)
    else:
        cross = rows_mask({**{y: (4, 9) for y in range(14)}, **{y: (0, 13) for y in range(4, 10)}})
        cap(s, cross, IRON, 2, 1)
        # The lit arm is an arrow that points outwards ("." clears the square end below it).
        lit = art(["..KK..", ".KllK.", "KllllK", "KllllK", "KjjjjK", "KKKKKK"]).rgba
        turn = ("dup", "dleft", "ddown", "dright").index(key)
        y, x = ((0, 4), (4, 0), (8, 4), (4, 8))[turn]
        s.rgba[y:y + 6, x:x + 6] = np.rot90(lit, turn)
    return s


FILES = {"ui/pad_glyphs.png": lambda: strip([glyph(k) for k in PAD_GLYPHS])}
