"""Application icon: a glowing lantern over two crossed blades on a rounded night-stone tile.

Drawn on a 32x32 grid and scaled 8x (nearest) to 256x256, so it stays crisp pixel art at
every size the OS shows it. Deterministic; no randomness.

    python tools/artgen/icon.py            # -> godot/icon.png (project + export icon)
    python tools/artgen/icon.py --preview  # also writes preview/icon_sizes.png
"""
from __future__ import annotations

import math
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))

from palette import (  # noqa: E402
    AMBER, AQUA, BONE, CLEAR, CREAM, CYAN, DUSK, EMBER_D, INK, MIST, NIGHT, ORANGE, PLUM,
    RUST, STONE_L, STONE_LL, TEAL,
)

N = 32
SCALE = 8


def _blend(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3)) + (255,)


def _rounded(x, y, r=5):
    """Inside a 32x32 square with corner radius r (pixel centres)."""
    cx = min(max(x, r), N - 1 - r)
    cy = min(max(y, r), N - 1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r + 0.5


def draw() -> Image.Image:
    px = [[CLEAR] * N for _ in range(N)]

    def put(x, y, c):
        if 0 <= x < N and 0 <= y < N:
            px[y][x] = c

    # Background tile: vertical night -> plum gradient, radial amber glow behind the lantern,
    # 1 px ink rim and a lighter top edge.
    for y in range(N):
        for x in range(N):
            if not _rounded(x, y):
                continue
            c = _blend(NIGHT, PLUM, y / (N - 1) * 0.55)
            d = math.hypot(x - 15.5, y - 15.0)
            glow = max(0.0, 1.0 - d / 14.0) ** 1.6
            c = _blend(c, EMBER_D, glow * 0.9)
            c = _blend(c, ORANGE, max(0.0, glow - 0.4) * 0.8)
            put(x, y, c)
    for y in range(N):
        for x in range(N):
            if px[y][x] == CLEAR:
                continue
            edge = any(
                not (0 <= x + dx < N and 0 <= y + dy < N) or px[y + dy][x + dx] == CLEAR
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
            )
            if edge:
                put(x, y, INK)
    for x in range(6, N - 6):
        put(x, 1, DUSK)

    # Two crossed blades (back layer), corner to corner.
    def blade(sx, sy, dx):
        # Steel from the hilt corner towards the opposite top corner.
        for i in range(19):
            x, y = sx + dx * i, sy - i
            put(x, y, MIST if i % 5 else STONE_LL)
            put(x + dx, y, STONE_L)
            put(x - dx, y + 1, INK)
        tip_x, tip_y = sx + dx * 19, sy - 19
        put(tip_x, tip_y, BONE)
        # Cross-guard and grip.
        gx, gy = sx + dx * 3, sy - 3
        for k in range(-2, 3):
            put(gx + k, gy + k * dx, AMBER)
        for i in range(1, 4):
            put(sx - dx * i, sy + i, RUST)
        put(sx - dx * 4, sy + 4, AMBER)

    blade(6, 25, 1)
    blade(25, 25, -1)

    # Lantern (front): ring, cap, glass with flame, base.
    cx = 15
    for x in range(cx - 1, cx + 3):
        put(x, 6, INK)
    put(cx - 1, 7, INK)
    put(cx + 2, 7, INK)
    for x in range(cx - 3, cx + 5):
        put(x, 8, INK)
        put(x, 9, STONE_LL if x in (cx - 3, cx + 4) else STONE_L)
    for x in range(cx - 4, cx + 6):
        put(x, 10, INK)
    for y in range(11, 20):
        put(cx - 4, y, INK)
        put(cx + 5, y, INK)
        put(cx - 3, y, STONE_L)
        put(cx + 4, y, STONE_L)
        for x in range(cx - 2, cx + 4):
            t = abs(x - (cx + 0.5)) / 3.0
            put(x, y, _blend(CREAM, AMBER, min(1.0, t * 1.1 + (y - 11) / 20)))
    # Flame.
    for (x, y, c) in (
        (cx, 13, ORANGE), (cx + 1, 13, ORANGE),
        (cx, 14, ORANGE), (cx + 1, 14, AMBER), (cx, 15, AMBER), (cx + 1, 15, CREAM),
        (cx, 16, CREAM), (cx + 1, 16, BONE), (cx + 1, 12, ORANGE),
    ):
        put(x, y, c)
    for x in range(cx - 4, cx + 6):
        put(x, 20, INK)
        put(x, 21, STONE_L if x not in (cx - 4, cx + 5) else INK)
    for x in range(cx - 3, cx + 5):
        put(x, 22, INK)
    # Crystal spark accents.
    for (x, y, c) in ((7, 6, AQUA), (6, 7, CYAN), (8, 7, TEAL), (24, 9, AQUA), (25, 10, CYAN)):
        put(x, y, c)

    img = Image.new("RGBA", (N, N))
    img.putdata([c for row in px for c in row])
    return img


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
