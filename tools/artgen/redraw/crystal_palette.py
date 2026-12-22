"""Crystal Caverns: the colours the biome's modules share (tiles, backdrops, gate). Ink-blue rock with
a cyan frost lip; deep blue-violet air; teal crystals, a little rose; small warm miners' lamps."""
from __future__ import annotations

from artkit import INK, ramp

# rock: dark -> light. ROCK[2] is the flat fill of the terrain.
ROCK = ramp("0f1229", "161b36", "1c2342", "26305a", "344377", "4d6399")
SEAM = ramp("171d38", "20284a", "242d52")                       # buried planes, one step off the fill
FROST = ramp("163350", "22587c", "3288ae", "52b4cd", "86dad8", "c6f6e0")   # the lip and all ice
QUARTZ = ramp("26284f", "434a80", "6c7bb0", "9fb1d2", "cfdce2", "f6fbe8")  # split slabs, pale stone
ROSE = ramp("33163f", "642c62", "a04a86", "d678a4", "f4b0bc", "ffe6da")    # the rare accent
BACK = ramp("0b0e24", "101530", "171d3f", "1b2248")             # wall behind the play layer: seam .. light

# backdrop: air from dark to light, then three planes, far to near (shade, body, light)
AIR = ramp("242148", "2a2a58", "2f386c", "394780", "465a92")
P1 = ramp("2c3566", "33407a", "40518c")
P2 = ramp("242a58", "2c3468", "3a4680")
P3 = ramp("1c1f46", "232853", "33406f")
GROUND = ramp("14163a")[0]
MID = ramp("131530", "1b1f43", "232a55", "31407a", "47659c")    # deep, shade, body, plane, edge
NEAR = ramp("080a18", "101630", "16284a", "1f3c5e")             # silhouettes in front
LAMP = ramp("80564b", "c08e58")

__all__ = ["AIR", "BACK", "FROST", "GROUND", "INK", "LAMP", "MID", "NEAR", "P1", "P2", "P3", "QUARTZ", "ROCK", "ROSE", "SEAM"]
