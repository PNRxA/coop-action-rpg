"""The Cinderworks' own materials, shared by its tiles, props, enemies and boss (docs/ART_STYLE.md, 2).

Every ramp runs dark to light in six tones and starts in the violet shadow family of `artkit`. Only
`artkit.EMBER` (molten, burning) may glow here: the brightest brass and clay stay under red 220, so the
emissive overlay (`enemies.glow_overlay`) never takes them for a light.
"""
from __future__ import annotations

import artkit as kit
from artkit import ramp

SOOT = ramp("1a1322", "2b2029", "432f31", "614639", "866249", "b08d68")     # burnt brick, crust, ash
IRON = ramp("1b1830", "302e47", "4c5069", "71798d", "9ea9b0", "d2d7cc")     # plates, chains, claws
BRASS = ramp("2e1b2c", "56342e", "885432", "b6803e", "d5ac56", "dbce90")    # edges, rims, rivets
CLAY = ramp("2f1830", "572b36", "8c4538", "b86640", "d5925c", "dbbe8c")     # fired clay
ASH = ramp("272234", "433c4c", "665c66", "8f8482", "b9ada0", "ddd5c0")      # pale ash, slag skin
CLOTH = ramp("1d1226", "331b30", "52263a", "7a3844", "a35750", "c98a6c")    # scorched dark red

# Air of the biome, far to near: backdrops, back wall and the wall behind the doors.
AIR = ramp("12111d", "1a1a29", "232538", "2d3148", "3a4059", "4a516b")


def heated(ramp_, amount):
    """A ramp of the same material lit by a fire close by: 0 = as it is, 1 = ember tones."""
    return [tuple(int(round(a + (b - a) * amount)) for a, b in zip(c, e)) for c, e in zip(ramp_, kit.EMBER)]
