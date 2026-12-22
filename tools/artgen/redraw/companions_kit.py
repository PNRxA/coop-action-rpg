"""Shared by the companions' modules (companions_a, _b, _c, _d, _tide, _naps): how a pet's 16x16 cell is
put together from hand-placed stamps, and what a species is made of.

A frame is kept as *letters*, not as colours: a species is drawn once and painted with four keys
(letter -> colour), one per colour of companions_data.py. `companions_sheets.py` lays the sheets out.

Letters shared by every key: `#` the ink line, `x` and `X` the two dull tones of a lamp turned down
for the night (`LOW`).
"""
from __future__ import annotations

from dataclasses import dataclass

import artkit as kit
import raster
from artkit import INK, ramp

CELL = 16
LOW = {"o": "x", "y": "X", "w": "o"}          # a sleeping lamp: the hot letters take duller tones


class Pet:
    """One frame: `cell` of letters ('' = empty), and the two places where something can be worn:
    `head`, the ink pixel resting on top of the head, and `neck`, the pixel at the throat."""

    def __init__(self, cell):
        self.cell, self.head, self.neck = cell, None, None

    def top(self, x, skip=""):
        return next(y for y in range(1, CELL) if self.cell[y, x] not in ("", "#", *skip)
                    and (skip or self.cell[y - 1, x] == "#"))

    def bottom(self, x):
        return next(y for y in range(CELL - 2, 0, -1) if self.cell[y, x] not in ("", "#") and self.cell[y + 1, x] == "#")

    def paint(self, key):
        out = kit.np.zeros((CELL, CELL, 4), dtype=kit.np.uint8)
        for y, x in zip(*kit.np.nonzero(self.cell != "")):
            out[y, x] = INK if self.cell[y, x] == "#" else key[self.cell[y, x]]
        return out

    def glow(self, key, lit):
        """The pixels that stay bright in the dark."""
        out = self.paint(key)
        out[~kit.np.isin(self.cell, list(lit))] = 0
        return out


def stamp(cell, art, x, y, free=False):
    for j, row in enumerate(art):
        for i, ch in enumerate(row):
            if ch != "." and 0 <= y + j < CELL and 0 <= x + i < CELL and not (free and cell[y + j, x + i]):
                cell[y + j, x + i] = ch


def pet(parts, loose=(), over=()):
    """One frame. parts: (rows, x, y) stamps, back to front; they get one common ink line, so they
    keep to x 1..14 and y 1..14. loose: sparks and motes drawn without ink, behind the rest.
    over: further groups of stamps on top, each with an ink line of its own where it overlaps the others."""
    cell = kit.np.full((CELL, CELL), "", dtype="<U1")
    for art, x, y in parts:
        stamp(cell, art, x, y)
    full = cell != ""
    cell[raster.dilate(full) & ~full] = "#"
    for group in over:
        top = kit.np.full((CELL, CELL), "", dtype="<U1")
        for art, x, y in group:
            stamp(top, art, x, y)
        full = top != ""
        cell[raster.dilate(full) & ~full] = "#"
        cell[full] = top[full]
    spare = kit.np.full((CELL, CELL), "", dtype="<U1")
    for art, x, y in loose:
        stamp(spare, art, x, y)
    free = cell == ""
    cell[free] = spare[free]
    return Pet(cell)


def worn(frames, heads, necks, skip=""):
    """Gives the frames of a row their anchors. A head is (x, y), or just x: the ink pixel on top of the body
    in that column, not counting the letters in `skip` (sprouts, a crest). A neck is (x, y), or just x: the
    lowest pixel of the body there."""
    for f, head, neck in zip(frames, heads, necks, strict=True):
        f.head = head if isinstance(head, tuple) else (head, f.top(head, skip) - 1)
        f.neck = neck if isinstance(neck, tuple) else (neck, f.bottom(neck))
    return frames


def tones(letters, *cols):
    """{letter: colour} for a ramp written as hex strings (or ready colours), dark to light."""
    assert len(letters) == len(cols), f"{letters}: {len(cols)} colours"
    return {k: ramp(c)[0] if isinstance(c, str) else c for k, c in zip(letters, cols)}


@dataclass
class Species:
    """rows() -> (idle, move, happy) frames; keys: the four colours; lit: the letters that glow."""
    rows: object
    keys: list
    lit: str = ""

    def __post_init__(self):
        assert len(self.keys) == 4
        assert len({frozenset(k) for k in self.keys}) == 1, "a colour lacks letters"
