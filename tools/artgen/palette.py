"""Master palette. Everything coloured draws from here so the set stays cohesive.

Theme: overgrown underground ruins - deep indigo shadows, mossy greens,
warm lantern amber accents, cool crystal teal magic.
"""


def hx(s: str, a: int = 255):
    s = s.lstrip("#")
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16), a)


CLEAR = (0, 0, 0, 0)

# Greyscale ramp for tintable paper-doll parts (index -> RGBA).
# 1 outline, 2 dark, 3 shadow, 4 mid, 5 light, 6 highlight
GREY = {
    1: (40, 36, 44, 255),
    2: (104, 104, 104, 255),
    3: (150, 150, 150, 255),
    4: (200, 200, 200, 255),
    5: (236, 236, 236, 255),
    6: (255, 255, 255, 255),
}

# Core palette (32ish colours)
INK = hx("1a1426")          # universal outline for full-colour assets
NIGHT = hx("241c35")
DUSK = hx("352a4a")
PLUM = hx("4b3a5e")
MAUVE = hx("6e5a7e")
LILAC = hx("9a86a8")
MIST = hx("c8bccf")
BONE = hx("efe6dc")
WHITE = hx("ffffff")

MOSS_D = hx("1f3a33")
MOSS = hx("2f5a3f")
LEAF = hx("4d8a48")
LIME = hx("8cc25a")
SPRING = hx("c6e27a")

TEAL_D = hx("16343f")
TEAL = hx("1f6170")
CYAN = hx("3fb3b8")
AQUA = hx("8ff0e0")

EMBER_D = hx("5a2632")
RUST = hx("9a3b32")
RED = hx("d2533e")
ORANGE = hx("ef8d3c")
AMBER = hx("f5c45a")
CREAM = hx("fbeaa6")

STONE_D = hx("2c2838")
STONE = hx("454055")
STONE_L = hx("615a72")
STONE_LL = hx("837a92")

EARTH_D = hx("2a1e26")
EARTH = hx("47323a")
EARTH_L = hx("6b4b4a")

STEEL_D = hx("3d4456")
STEEL = hx("7a8497")
STEEL_L = hx("b9c2cf")
GOLD_D = hx("8a5a2a")
GOLD = hx("d49a3a")
GOLD_L = hx("f5d27a")
WOOD_D = hx("4a2f2a")
WOOD = hx("7a4c36")
WOOD_L = hx("a8704a")

# Ramps (outline, dark, shadow, mid, light, highlight) for coloured parts
STEEL_RAMP = {1: INK, 2: STEEL_D, 3: STEEL_D, 4: STEEL, 5: STEEL_L, 6: WHITE}
GOLD_RAMP = {1: INK, 2: GOLD_D, 3: GOLD_D, 4: GOLD, 5: GOLD_L, 6: CREAM}
WOOD_RAMP = {1: INK, 2: WOOD_D, 3: WOOD_D, 4: WOOD, 5: WOOD_L, 6: WOOD_L}
LEATHER_RAMP = {1: INK, 2: EARTH_D, 3: EARTH, 4: EARTH_L, 5: WOOD_L, 6: WOOD_L}
CRYSTAL_RAMP = {1: INK, 2: TEAL_D, 3: TEAL, 4: CYAN, 5: AQUA, 6: WHITE}

# Suggested engine tints (used by previews; engine may use any colours)
SKIN_TONES = [hx("f6d2b4"), hx("e2a77f"), hx("b87452"), hx("7a4a35"), hx("bfe0c8")]
HAIR_TINTS = [hx("5b3a2e"), hx("e8c26a"), hx("d65a4a"), hx("3a3550"), hx("9fe3e0"), hx("f2f0f5")]
CLOTH_TINTS = [hx("3f6fb0"), hx("b0483f"), hx("4f8a4a"), hx("c49a3d"), hx("7a5aa8"), hx("e8e0d0"), hx("3a3a48"), hx("a8b4c8")]
