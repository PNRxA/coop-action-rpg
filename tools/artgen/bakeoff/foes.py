"""Bake-off sheets of two regular enemies: shellgrub (32x32) and stonehorn (48x48), with their
emissive overlays. Drawing lives in foes_grub.py and foes_horn.py."""
from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit as K  # noqa: E402
import enemies  # noqa: E402  (tools/artgen, put on the path by kit)
import foes_grub  # noqa: E402
import foes_horn  # noqa: E402

ROWS = {"shellgrub": (foes_grub, (4, 6, 1, 4)), "stonehorn": (foes_horn, (4, 6, 3, 4, 4, 1, 5))}


def build():
    out = []
    for name, (mod, counts) in ROWS.items():
        rows = [f for _, f in mod.frames()]
        assert tuple(len(f) for f in rows) == counts, name
        sheet = K.pack(rows, (mod.CELL, mod.CELL), 6)
        out.append(K.save(sheet, f"enemies/{name}.png"))
        out.append(K.save(enemies.glow_overlay(sheet), f"enemies/{name}_glow.png"))
    return out


if __name__ == "__main__":
    print("\n".join(build()))
