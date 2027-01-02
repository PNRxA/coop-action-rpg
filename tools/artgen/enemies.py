"""Builds the enemy sheets, their glow overlays and enemies.json. The kinds are drawn in redraw/, one
module each; their cells, rows and frame counts are in layout.json."""
from __future__ import annotations

import json
import os
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

import artkit
import glow
import layout
import redraw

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


def _draw(job):
    """One sheet of a table of redraw/, laid out as `entry` says, and its glow overlay (kinds only)."""
    table, key, entry, lit = job
    new = redraw.tables()
    sheet = artkit.sheet_for(entry, new[table][key]())
    return sheet, new["ENEMY_GLOW"].get(key, glow_overlay)(sheet) if lit else None


def build(out_root):
    """Every kind of layout.json, drawn by its redraw/ module, plus its effect sheets and glow overlay."""
    d = os.path.join(out_root, "enemies")
    os.makedirs(d, exist_ok=True)

    def save(img, key):
        Image.fromarray(img, "RGBA").save(os.path.join(d, f"{key}.png"))

    new = redraw.tables()
    frozen = layout.load()["enemies"]
    manifest = {}
    owner = {key: next((k for k in frozen if key in frozen[k].get("fx", {})), None) or max((k for k in frozen if key.startswith(k)), key=len)
             for key in new["ENEMY_FX"]}
    jobs = [("ENEMIES", key, frozen[key], f"{key}_glow" not in new["ENEMY_FX"]) for key in frozen]
    jobs += [("ENEMY_FX", key, frozen[owner[key]]["fx"][key], False) for key in new["ENEMY_FX"]]
    with ProcessPoolExecutor() as pool:         # (each sheet by itself: the order doesn't matter)
        drawn = dict(zip([j[1] for j in jobs], pool.map(_draw, jobs)))
    for key in frozen:
        entry = {k: v for k, v in frozen[key].items() if k != "fx"}
        sheet, g = drawn[key]
        save(sheet, key)
        manifest[key] = entry
        if f"{key}_glow" not in new["ENEMY_FX"]:
            if g[..., 3].any():
                stored, cut = glow.cut(g, entry)
                save(stored, f"{key}_glow")
                entry.setdefault("fx", {})[f"{key}_glow"] = {
                    "sheet": f"res://assets/enemies/{key}_glow.png", "cell": entry["cell"],
                    "anchor": entry["anchor"], "columns": entry["columns"], "animations": entry["animations"],
                    "cut": cut, "note": "emissive overlay (eyes, cores, flames), cut to what is lit (tools/artgen/glow.py)"}
    for key in new["ENEMY_FX"]:
        entry = dict(frozen[owner[key]]["fx"][key])
        sheet = drawn[key][0]
        if key.endswith("_glow"):
            sheet, entry["cut"] = glow.cut(sheet, entry)
        save(sheet, key)
        manifest[owner[key]].setdefault("fx", {})[key] = entry
    for key, entry in manifest.items():         # the order the manifest has always had
        want = list(frozen.get(key, {}).get("fx", {}))
        if want:
            entry["fx"] = {k: entry["fx"][k] for k in dict.fromkeys([*want, *entry["fx"]]) if k in entry["fx"]}
    with open(os.path.join(d, "enemies.json"), "w") as f:
        json.dump(manifest, f, indent=2)
