"""Shared by companions_a.py (fliers), companions_b.py (walkers and drifters) and naps.py: how a
pet's 16x16 cell is put together from hand-placed stamps, and how the sheets are laid out.
"""
from __future__ import annotations

import artkit as kit
from artkit import INK, Spr

CELL = 16


def pet(parts, key, loose=()):
    """One frame. parts: (rows, x, y) stamps, back to front; they get one common ink line, so they
    keep to x 2..13 and y 2..14. loose: sparks and motes drawn without ink."""
    s = Spr(CELL)
    for art, x, y in parts:
        s.stamp(art, x, y, key)
    s.outline(INK)
    for art, x, y in loose:
        s.stamp(art, x, y, key, clip=~s.alpha)
    return s


def glow_of(sheet, lit):
    """The pixels of `sheet` in one of the `lit` colours: what stays bright in the dark."""
    out = sheet.copy()
    keep = kit.np.zeros(sheet.shape[:2], bool)
    for col in lit:
        keep |= (sheet == kit.np.array(col, dtype=sheet.dtype)).all(axis=-1)
    out[~keep] = 0
    return out


def files(cid, rows, lit):
    """The FILES entries of one pet. rows() -> (idle frames, move frames)."""
    def sheet():
        return kit.pack(rows(), (CELL, CELL), 4)

    return {f"companions/{cid}.png": sheet,
            f"companions/{cid}_glow.png": lambda: glow_of(sheet(), lit)}
