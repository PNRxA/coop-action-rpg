"""Terrain tilesets (16x16), one per biome, identical atlas layout + JSON schema.

The tiles are drawn in redraw/<biome>_tiles.py; here are the atlas, the manifest and the autotiler of the
previews. Centre-fill variants must share an identical edge (so any of them can sit next to any tile) and
differ only in their interior, which breaks up visible repetition when the TileSet picks them at random.
"""
from __future__ import annotations

import json
import os

import numpy as np
from PIL import Image

import raster as R
import redraw
from redraw import dusk_tiles, eaves_tiles, tide_tiles

T = 16
COLS = 8
ROWS = 8

BIOMES = {
    "ruins": dict(name="Mossy Ruins", file="ruins_tiles"),
    "crystal": dict(name="Crystal Caverns", file="crystal_tiles"),
    "foundry": dict(name="Cinderworks", file="foundry_tiles"),
    "gale": dict(name="The Galewell", file="gale_tiles"),
    "tide": tide_tiles.BIOME,       # a ninth row with variants of the edges
    "dusk": dusk_tiles.BIOME,       # the same
    "eaves": eaves_tiles.BIOME,
}
EXTRA_TERRAIN = {"tide": tide_tiles.EXTRA_TERRAIN, "dusk": dusk_tiles.EXTRA_TERRAIN, "eaves": eaves_tiles.EXTRA_TERRAIN}


def neigh(**solid):
    base = {k: True for k in ("n", "s", "e", "w", "ne", "nw", "se", "sw")}
    base.update(solid)
    for d, (a, b) in {"ne": ("n", "e"), "nw": ("n", "w"), "se": ("s", "e"), "sw": ("s", "w")}.items():
        if d not in solid:
            base[d] = base[a] and base[b]
    return base


TERRAIN = [
    ("tl", (0, 0), neigh(n=False, w=False), 0, "outer corner top-left (cover on top)"),
    ("t", (1, 0), neigh(n=False), 0, "top edge"),
    ("tr", (2, 0), neigh(n=False, e=False), 0, "outer corner top-right"),
    ("l", (0, 1), neigh(w=False), 0, "left wall"),
    ("c", (1, 1), neigh(), 0, "centre fill"),
    ("r", (2, 1), neigh(e=False), 0, "right wall"),
    ("bl", (0, 2), neigh(s=False, w=False), 0, "outer corner bottom-left"),
    ("b", (1, 2), neigh(s=False), 0, "bottom edge (ceiling underside)"),
    ("br", (2, 2), neigh(s=False, e=False), 0, "outer corner bottom-right"),
    ("inner_tl", (3, 1), neigh(nw=False), 0, "inner corner: air at top-left diagonal"),
    ("inner_tr", (4, 1), neigh(ne=False), 0, "inner corner: air at top-right diagonal"),
    ("inner_bl", (3, 2), neigh(sw=False), 0, "inner corner: air at bottom-left diagonal"),
    ("inner_br", (4, 2), neigh(se=False), 0, "inner corner: air at bottom-right diagonal"),
    ("strip_l", (3, 0), neigh(n=False, s=False, w=False), 0, "1-tall ledge, left end"),
    ("strip_m", (4, 0), neigh(n=False, s=False), 0, "1-tall ledge, middle"),
    ("strip_r", (5, 0), neigh(n=False, s=False, e=False), 0, "1-tall ledge, right end"),
    ("single", (6, 0), neigh(n=False, s=False, e=False, w=False), 0, "isolated single block"),
    ("col_t", (7, 0), neigh(n=False, e=False, w=False), 0, "1-wide pillar top"),
    ("col_m", (7, 1), neigh(e=False, w=False), 0, "1-wide pillar middle"),
    ("col_b", (7, 2), neigh(s=False, e=False, w=False), 0, "1-wide pillar bottom"),
    ("c_alt1", (5, 1), neigh(), 1, "centre fill variant: buried ruin brick"),
    ("c_alt2", (6, 1), neigh(), 2, "centre fill variant: buried relic"),
    ("c_alt3", (5, 2), neigh(), 3, "centre fill variant: plain"),
    ("c_alt4", (0, 5), neigh(), 4, "centre fill variant: darker patch"),
    ("c_alt5", (1, 5), neigh(), 5, "centre fill variant: root / vein"),
    ("c_alt6", (2, 5), neigh(), 6, "centre fill variant: slab"),
    ("c_alt7", (3, 5), neigh(), 7, "centre fill variant: pebbles"),
    ("c_alt8", (4, 5), neigh(), 8, "centre fill variant: glowing flecks"),
]
CENTRE_WEIGHTS = {"c": 10, "c_alt3": 6, "c_alt4": 5, "c_alt6": 3, "c_alt7": 3, "c_alt5": 2, "c_alt8": 1,
                  "c_alt1": 1, "c_alt2": 1}

PLATFORMS = [("oneway_l", (0, 3), "left"), ("oneway_m", (1, 3), "mid"),
             ("oneway_r", (2, 3), "right"), ("oneway_single", (3, 3), "single")]

DECOR = [("grass_1", (4, 3)), ("grass_2", (5, 3)), ("grass_3", (6, 3)), ("rocks_1", (7, 3)),
         ("vine_top", (0, 4)), ("vine_mid", (1, 4)), ("vine_end", (2, 4)), ("rocks_2", (3, 4)),
         ("lantern", (4, 4)), ("mushrooms", (5, 4)), ("crystal", (6, 4)), ("roots", (7, 4)),
         ("skull", (6, 2))]


DETAIL_TILES = [
    # name, atlas, role, level, group, part, min depth
    ("shade_1", (5, 5), "shade", 1, None, None, None),
    ("shade_2", (6, 5), "shade", 2, None, None, None),
    ("shade_3", (7, 5), "shade", 3, None, None, None),
    ("backwall_1", (0, 6), "backwall", 1, None, None, None),
    ("backwall_2", (1, 6), "backwall", 2, None, None, None),
    ("inlay_c", (2, 6), "inlay", 1, "inlay_c", (0, 0), 2),
    ("inlay_d", (3, 6), "inlay", 1, "inlay_d", (0, 0), 2),
    ("inlay_a_00", (4, 6), "inlay", 1, "inlay_a", (0, 0), 3),
    ("inlay_a_10", (5, 6), "inlay", 1, "inlay_a", (1, 0), 3),
    ("inlay_a_01", (4, 7), "inlay", 1, "inlay_a", (0, 1), 3),
    ("inlay_a_11", (5, 7), "inlay", 1, "inlay_a", (1, 1), 3),
    ("inlay_b_00", (6, 6), "inlay", 1, "inlay_b", (0, 0), 3),
    ("inlay_b_10", (7, 6), "inlay", 1, "inlay_b", (1, 0), 3),
    ("inlay_b_01", (6, 7), "inlay", 1, "inlay_b", (0, 1), 3),
    ("inlay_b_11", (7, 7), "inlay", 1, "inlay_b", (1, 1), 3),
    ("fg_1", (0, 7), "foreground", 1, None, None, None),
    ("fg_2", (1, 7), "foreground", 1, None, None, None),
]

EXTRA_DECOR = [("debris_1", (2, 7)), ("debris_2", (3, 7))]


def build_biome(out_root, key):
    B = BIOMES[key]
    draw = redraw.tables()["TILES"][key]
    d = os.path.join(out_root, "tiles")
    os.makedirs(d, exist_ok=True)
    rows = B.get("rows", ROWS)      # a biome may append variant rows below the shared layout
    weights = {**B.get("centre_weights", CENTRE_WEIGHTS), **B.get("edge_weights", {})}
    sheet = np.zeros((rows * T, COLS * T, 4), dtype=np.uint8)
    meta = {"tile_size": [T, T], "columns": COLS, "rows": rows,
            "texture": f"res://assets/tiles/{B['file']}.png", "biome": key, "biome_name": B["name"],
            "terrain_note": ("terrain tiles: 'solid' gives each neighbour (N,NE,E,SE,S,SW,W,NW) that must be "
                             "solid terrain for this tile; use with Godot TileSet terrain mode "
                             "'Match Corners and Sides' (peering bits = solid neighbours). Centre-fill "
                             "variants all share the same peering bits; use 'probability' = centre_weight."),
            "tiles": []}
    for name, (c, r), nb, _, desc in TERRAIN + EXTRA_TERRAIN.get(key, []):
        e = {"name": name, "atlas": [c, r], "kind": "terrain", "collision": "full",
             "solid_neighbours": [k.upper() for k in ("n", "ne", "e", "se", "s", "sw", "w", "nw") if nb[k]],
             "desc": desc}
        if name in weights:
            e["centre_weight"] = weights[name]
        meta["tiles"].append(e)
    for name, (c, r), kind in PLATFORMS:
        meta["tiles"].append({"name": name, "atlas": [c, r], "kind": "one_way_platform",
                              "collision": "one_way_top", "collision_rect": [0, 0, 16, 6],
                              "desc": f"one-way platform ({kind})"})
    for name, (c, r), role, level, group, part, depth in DETAIL_TILES:
        e = {"name": name, "atlas": [c, r], "kind": "detail", "collision": "none", "role": role, "level": level}
        if group:
            e.update(group=group, part=list(part), depth=depth)
        meta["tiles"].append(e)
    for name, (c, r) in DECOR + EXTRA_DECOR:
        attach = "ceiling" if name in ("vine_top", "lantern", "roots") else (
            "below vine" if name.startswith("vine") else "floor")
        meta["tiles"].append({"name": name, "atlas": [c, r], "kind": "decoration", "collision": "none",
                              "attach": attach, "light": name in ("lantern", "mushrooms", "crystal")})
    for t in meta["tiles"]:
        c, r = t["atlas"]
        sheet[r * T:(r + 1) * T, c * T:(c + 1) * T] = redraw.pixels(draw(t))
    Image.fromarray(sheet, "RGBA").save(os.path.join(d, f"{B['file']}.png"))
    with open(os.path.join(d, f"{B['file']}.json"), "w") as f:
        json.dump(meta, f, indent=2)
    return sheet


def build(out_root):
    for key in BIOMES:
        build_biome(out_root, key)


def autotile(rows, biome="ruins"):
    """Render a test map. rows: list of strings, '#' solid, '=' one-way, '.' air.
    Picks terrain tiles by neighbourhood exactly as the TileSet terrain would, and picks
    centre variants by weighted hash."""
    draw = redraw.tables()["TILES"][biome]
    h, w = len(rows), len(rows[0])
    img = np.zeros((h * T, w * T, 4), dtype=np.uint8)
    cache = {}
    names = list(CENTRE_WEIGHTS)
    weights = np.array([CENTRE_WEIGHTS[n] for n in names], dtype=float)
    cum = np.cumsum(weights / weights.sum())
    var_of = {n: v for n, _, _, v, _ in TERRAIN}

    def solid(x, y):
        if x < 0 or x >= w:
            return rows[y][min(max(x, 0), w - 1)] == "#" if 0 <= y < h else False
        if y < 0 or y >= h:
            return y >= h and rows[h - 1][x] == "#"
        return rows[y][x] == "#"

    for y in range(h):
        for x in range(w):
            ch = rows[y][x]
            if ch == "#":
                nb = {"n": solid(x, y - 1), "s": solid(x, y + 1), "e": solid(x + 1, y), "w": solid(x - 1, y),
                      "ne": solid(x + 1, y - 1), "nw": solid(x - 1, y - 1),
                      "se": solid(x + 1, y + 1), "sw": solid(x - 1, y + 1)}
                for d, (a, b) in {"ne": ("n", "e"), "nw": ("n", "w"), "se": ("s", "e"), "sw": ("s", "w")}.items():
                    if not (nb[a] and nb[b]):
                        nb[d] = nb[a] and nb[b]
                var = 0
                if all(nb.values()):
                    k = int(np.searchsorted(cum, R.hash01(x, y, 77)))
                    var = var_of[names[min(k, len(names) - 1)]]
                key = (tuple(sorted(nb.items())), var)
                if key not in cache:
                    cache[key] = redraw.pixels(draw(
                        {"name": f"c_alt{var}" if var else "c", "kind": "terrain",
                         "solid_neighbours": [k.upper() for k, v in nb.items() if v]}))
                img[y * T:(y + 1) * T, x * T:(x + 1) * T] = cache[key]
            elif ch == "=":
                l = x > 0 and rows[y][x - 1] == "="
                r = x < w - 1 and rows[y][x + 1] == "="
                kind = "mid" if l and r else "right" if l else "left" if r else "single"
                img[y * T:(y + 1) * T, x * T:(x + 1) * T] = redraw.pixels(
                    draw({"name": f"oneway_{kind[0] if kind != 'single' else kind}", "kind": "one_way_platform"}))
    return img
