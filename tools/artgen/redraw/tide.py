"""The Slackwater, drawn to this standard from the start: tables over the tide_* modules and
enemies5.py, which hold the drawings (their helpers and ramps are shared between the sheets)."""
from __future__ import annotations

import functools

import enemies5
import tide_art
import tide_backdrop
import tiles

from . import pixels


def _rows(fn):
    """{animation: frames} from a function that returns [(animation, frames, ...)]."""
    return lambda: {row[0]: [pixels(f) for f in row[1]] for row in fn()}


@functools.lru_cache(maxsize=None)
def _terrain():
    return {name: (nb, var) for name, _, nb, var, _ in tiles.TERRAIN + tiles.tide_tiles.EXTRA_TERRAIN}


def _tile(t):
    biome = tiles.BIOMES["tide"]
    if t["kind"] == "terrain":
        return tiles.terrain_tile(*_terrain()[t["name"]], biome)
    if t["kind"] == "one_way_platform":
        kind = next(kind for name, _, kind in tiles.PLATFORMS if name == t["name"])
        return tiles.platform(kind, biome)
    draw = tiles.detail_cell if t["kind"] == "detail" else (lambda b, name: tiles.decor(name, b))
    return draw("tide", t["name"])


ENEMIES = {key: _rows(spec[0]) for key, spec in enemies5.ENEMIES.items()}
ENEMY_FX = {key: _rows(spec[0]) for key, spec in enemies5.FX.items()}
ENEMY_GLOW = {key: enemies5.glow_overlay for key in enemies5.ENEMIES}
PROPS = {key: _rows(spec["rows"]) for key, spec in tide_art.PROPS.items()}
BACKGROUNDS = {name: fn for name, fn, _ in tide_backdrop.BACKGROUNDS[1]}
TILES = {"tide": _tile}
