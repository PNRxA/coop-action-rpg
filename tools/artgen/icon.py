"""Application icon: the lamplighter's lantern, lit, hanging in a dark stone arch.

Drawn on a 32x32 grid and scaled 8x (nearest) to 256x256, so it stays crisp pixel art at
every size the OS shows it. Deterministic; no randomness.

    python tools/artgen/icon.py            # -> godot/icon.png (project + export icon)
    python tools/artgen/icon.py --preview  # also writes preview/icon_sizes.png
"""
from __future__ import annotations

import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))

from artkit import BRASS, EMBER, INK, STONE, Spr  # noqa: E402
from redraw.ui_small import art, cut_box  # noqa: E402

N = 32
SCALE = 8
LANTERN = [                                 # 16 wide, letters: ui_small.KEY
    "......KKKK......",
    ".....KffeeK.....",
    ".....KeKKdK.....",
    ".....KeKKdK.....",
    "....KKKKKKKK....",
    "...KffeeeddcK...",
    "..KfeeeeedddcK..",
    ".KKKKKKKKKKKKKK.",
    "KffeeeeeedddddcK",
    "KKKKKKKKKKKKKKKK",
    ".KeKjjllllljKdK.",
    ".KeKjllmmlljKdK.",
    ".KeKjllmmlljKdK.",
    ".KeKllmmmmllKdK.",
    ".KeKllmmmmllKdK.",
    ".KeKllmmmmllKdK.",
    ".KeKjlmmmmljKcK.",
    ".KdKjllmmlljKcK.",
    ".KdKijlllljiKcK.",
    "KKKKKKKKKKKKKKKK",
    "KfeeeeeddddddccK",
    ".KKddddddccccKK.",
    "...KKKKKKKKKK..."]


def draw() -> Image.Image:
    s = Spr(N)
    tile = cut_box(s, 0, 0, N - 1, N - 1, 4)
    s.put(tile, INK)
    s.put(cut_box(s, 1, 1, N - 2, N - 2, 4), STONE[2])
    wall = s.alpha & cut_box(s, 1, 1, N - 2, N - 2, 4)
    s.put(wall & s.rect(1, 1, 30, 1), STONE[4])
    arch = (s.ell(16, 15, 12, 13) & s.rect(0, 0, 31, 14)) | s.rect(4, 15, 27, 30)
    # courses of the wall, then the arch stones with their joints
    for y in (8, 15, 22, 29):
        s.put(wall & s.rect(1, y, 30, y), STONE[1])
    ring = (s.ell(16, 15, 14.6, 15.6) & s.rect(0, 0, 31, 14)) & wall
    s.put(ring, STONE[3])
    for a, b in (((16, 15), (1, 8)), ((16, 15), (7, 0)), ((15, 15), (24, 0)), ((15, 15), (30, 8))):
        s.put(ring & s.line(a, b), STONE[1])
    s.put(arch, INK)
    s.put(arch & s.ell(16, 18, 11.6, 13), EMBER[0])       # what the lantern lights, in flat steps
    s.put(arch & s.ell(16, 18.5, 9.8, 10.4), EMBER[1])
    s.put(s.rect(14, 1, 17, 5), INK)                        # hook in the keystone
    s.put(s.rect(15, 1, 16, 4), BRASS[2])
    return art(LANTERN, x=8, y=5, base=s).image()


def build(out_png: str) -> Image.Image:
    big = draw().resize((N * SCALE, N * SCALE), Image.NEAREST)
    big.save(out_png, optimize=True)
    return big


def main():
    out = os.path.join(ROOT, "godot", "icon.png")
    big = build(out)
    print("wrote", os.path.relpath(out, ROOT))
    if "--preview" in sys.argv:
        prev = os.path.join(ROOT, "preview")
        os.makedirs(prev, exist_ok=True)
        sizes = [16, 32, 64, 128, 256]
        sheet = Image.new("RGBA", (sum(sizes) + 10 * len(sizes), 256), (40, 40, 48, 255))
        x = 0
        for s in sizes:
            sheet.paste(big.resize((s, s), Image.NEAREST), (x, 0))
            x += s + 10
        sheet.save(os.path.join(prev, "icon_sizes.png"))


if __name__ == "__main__":
    main()
