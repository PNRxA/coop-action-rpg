"""Builds the enemy sheets, their glow overlays and enemies.json.

The Shellgrub and the Gloam Moth, once drawn here, live in redraw/shellgrub.py and
redraw/gloam_moth.py. The colour ramps below are still used by enemies2.py.
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import artkit
import layout
import redraw
from painter import ramp
from palette import *  # noqa: F401,F403

STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
MOSS_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
FLESH_R = ramp(DUSK, PLUM, MAUVE, LILAC, MIST)
AMBER_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
FUR_R = ramp(NIGHT, DUSK, PLUM, MAUVE, LILAC)
WING_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
EYE_R = ramp(TEAL, CYAN, AQUA, WHITE, WHITE)


ENEMIES = {}      # {kind: (rows fn, anchor, name, description)}; both of this file's kinds are in redraw/ now


def glow_overlay(sheet):
    """Emissive overlay for an enemy sheet, frame-for-frame: its hot (amber / orange / cream) and
    bright eye-cyan pixels. Drawn unshaded over the enemy in game, so eyes, cores and flames stay
    bright under the lighting model.

    Cream and white are glowing too when they are the heart of something hot: a pale cluster is
    kept when at least half of the pixels around it are emissive. Bone, teeth, paper and steel
    glints border on other materials and stay out."""
    rgb = sheet[..., :3].astype(int)
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    solid = sheet[..., 3] > 0
    hot = (r >= 220) & (g >= 120) & (b <= 170) & (r - b >= 90)
    cyan = (g >= 200) & (b >= 200) & (r <= 170)
    m = (hot | cyan) & solid
    pale = solid & ~m & (r >= 200) & (g >= 215) & (b >= 140)
    for cells, rim in _clusters(pale):
        if 2 * sum(m[y, x] for y, x in rim) >= len(rim):
            for y, x in cells:
                m[y, x] = True
    return np.where(m[..., None], sheet, 0).astype(np.uint8)


def _clusters(mask):
    """[(cells, neighbouring cells outside)] of the 4-connected clusters of a mask."""
    h, w = mask.shape
    seen = np.zeros_like(mask)
    out = []
    for y0, x0 in zip(*np.nonzero(mask)):
        if seen[y0, x0]:
            continue
        seen[y0, x0] = True
        stack, cells, rim = [(int(y0), int(x0))], [], set()
        while stack:
            y, x = stack.pop()
            cells.append((y, x))
            for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
                if not (0 <= ny < h and 0 <= nx < w):
                    continue
                if not mask[ny, nx]:
                    rim.add((ny, nx))
                elif not seen[ny, nx]:
                    seen[ny, nx] = True
                    stack.append((ny, nx))
        out.append((cells, sorted(rim)))
    return out


def _legacy(key, spec, packed):
    """(sheet, manifest entry) of a kind drawn by its `ENEMIES` row function."""
    fn, anchor, name, kind = spec
    rows = fn()
    cell = rows[0][1][0].w
    anims = {}
    if packed:
        # Packed: frames run row-major through `cols` columns, an animation may start
        # mid-row (`col`) and wrap (the game indexes frames as row * columns + col + f).
        cols = packed
        i = 0
        for an, frames, fps, loop in rows:
            anims[an] = {"row": i // cols, "col": i % cols, "frames": len(frames), "fps": fps, "loop": loop}
            i += len(frames)
    else:
        cols = max(len(fr) for _, fr, _, _ in rows)
        for r, (an, frames, fps, loop) in enumerate(rows):
            anims[an] = {"row": r, "frames": len(frames), "fps": fps, "loop": loop}
    entry = {"name": name, "kind": kind, "sheet": f"res://assets/enemies/{key}.png",
             "cell": [cell, cell], "columns": cols, "anchor": anchor, "facing": "right", "animations": anims}
    return artkit.sheet_for(entry, {an: [p.rgba for p in fr] for an, fr, _, _ in rows}), entry


def _legacy_fx(key, spec):
    fn, cell, anchor, anims_meta = spec
    rows = fn()
    entry = {"sheet": f"res://assets/enemies/{key}.png", "cell": list(cell), "anchor": anchor,
             "columns": max(len(fr) for _, fr in rows),
             "animations": {an: dict(row=r, frames=len(fr), **anims_meta.get(an, {}))
                            for r, (an, fr) in enumerate(rows)}}
    return artkit.sheet_for(entry, dict(rows)), entry


def build(out_root):
    import enemies2
    import enemies3
    import enemies4
    d = os.path.join(out_root, "enemies")
    os.makedirs(d, exist_ok=True)

    def save(img, key):
        Image.fromarray(img, "RGBA").save(os.path.join(d, f"{key}.png"))

    old = {**ENEMIES, **enemies2.ENEMIES, **enemies3.ENEMIES, **enemies4.ENEMIES}
    meta = {**enemies2.META, **enemies3.META, **enemies4.META}
    fx = {**enemies2.FX, **enemies3.FX, **enemies4.FX}
    packed = getattr(enemies4, "PACKED", {})
    new = redraw.tables()
    frozen = layout.load()["enemies"]
    manifest = {}
    for key in dict.fromkeys([*frozen, *old]):
        if key in new["ENEMIES"]:
            entry = {k: v for k, v in frozen[key].items() if k != "fx"}
            sheet = artkit.sheet_for(entry, new["ENEMIES"][key]())
        else:
            sheet, entry = _legacy(key, old[key], packed.get(key))
            entry.update(meta.get(key, {}))
        save(sheet, key)
        manifest[key] = entry
        if f"{key}_glow" not in fx and f"{key}_glow" not in new["ENEMY_FX"]:
            g = new["ENEMY_GLOW"].get(key, glow_overlay)(sheet)
            if g[..., 3].any():
                save(g, f"{key}_glow")
                entry.setdefault("fx", {})[f"{key}_glow"] = {
                    "sheet": f"res://assets/enemies/{key}_glow.png", "cell": entry["cell"],
                    "anchor": entry["anchor"], "columns": entry["columns"], "animations": entry["animations"],
                    "note": "emissive overlay (eyes, cores, flames)"}
    for key in dict.fromkeys([*fx, *new["ENEMY_FX"]]):
        owner = max((k for k in manifest if key.startswith(k)), key=len)
        if key in new["ENEMY_FX"]:
            entry = dict(frozen[owner]["fx"][key])
            sheet = artkit.sheet_for(entry, new["ENEMY_FX"][key]())
        else:
            sheet, entry = _legacy_fx(key, fx[key])
        save(sheet, key)
        manifest[owner].setdefault("fx", {})[key] = entry
    for key, entry in manifest.items():         # the order the manifest has always had
        want = list(frozen.get(key, {}).get("fx", {}))
        if want:
            entry["fx"] = {k: entry["fx"][k] for k in dict.fromkeys([*want, *entry["fx"]]) if k in entry["fx"]}
    with open(os.path.join(d, "enemies.json"), "w") as f:
        json.dump(manifest, f, indent=2)
