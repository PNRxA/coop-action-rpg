"""Redrawn art. Every module in this folder is picked up by itself (no list to edit, so parallel
sessions never touch the same line) and may define any of these tables:

| table | entry | drawn by |
|---|---|---|
| ENEMIES | {kind: fn} | fn() -> {animation: [frames]} |
| ENEMY_FX | {fx sheet: fn} | fn() -> {animation: [frames]} |
| ENEMY_GLOW | {kind: fn} | fn(sheet) -> overlay; only if `enemies.glow_overlay` doesn't fit |
| PROPS | {prop: fn} | fn() -> {animation: [frames]} |
| TILES | {biome: fn} | fn(tile) -> 16x16 cell; tile = its entry in <biome>_tiles.json |
| BACKGROUNDS | {layer: fn} | fn() -> 640x360 |
| ICONS | {icon id: fn} | fn() -> 16x16 |
| VFX | {effect: entry} | dict(cell, anchor, fps, loop, note, draw); draw() -> [frames] or {row: [frames]} |
| FURNISH | {furnishing key: fn} | fn() -> the piece at its grid size (8 px cells, lodgings_art.py) |
| FILES | {path under godot/assets: fn} | fn() -> whole sheet; everything else |

Frames are `artkit.Spr` or (h, w, 4) uint8 arrays. Names, frame counts and cells come from
`layout.json` / the existing manifests; a mismatch stops the build. The old drawing of a redrawn
asset is no longer called: delete it in the same change.
"""
from __future__ import annotations

import functools
import importlib
import os
import pkgutil

import numpy as np
from PIL import Image

KINDS = ("ENEMIES", "ENEMY_FX", "ENEMY_GLOW", "PROPS", "TILES", "BACKGROUNDS", "ICONS", "VFX", "FURNISH", "FILES")


@functools.lru_cache(maxsize=None)
def tables():
    """{kind: {key: fn}} merged over the modules; two modules drawing the same thing is an error."""
    out = {k: {} for k in KINDS}
    owner = {}
    for m in sorted(m.name for m in pkgutil.iter_modules(__path__)):
        mod = importlib.import_module(f"redraw.{m}")
        for kind in KINDS:
            for key, fn in getattr(mod, kind, {}).items():
                assert (kind, key) not in owner, f"{key}: drawn by {owner[kind, key]} and {m}"
                owner[kind, key] = m
                out[kind][key] = fn
    return out


def pixels(img):
    return np.asarray(getattr(img, "rgba", img), dtype=np.uint8)


def write_files(out_root, folder=""):
    """Draws the FILES entries under `folder`. A file an old step still writes keeps its size."""
    for rel, fn in tables()["FILES"].items():
        if not rel.startswith(folder):
            continue
        path = os.path.join(out_root, rel)
        img = pixels(fn())
        if os.path.exists(path):
            with Image.open(path) as old:
                assert old.size == (img.shape[1], img.shape[0]), f"{rel}: size changed from {old.size}"
        os.makedirs(os.path.dirname(path), exist_ok=True)
        Image.fromarray(img, "RGBA").save(path)
