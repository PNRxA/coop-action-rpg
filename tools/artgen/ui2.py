"""Round-2 UI: icons for every new equippable part + more loot, slot placeholders,
rarity frames, XP/HP bars, tabs, tooltip, party frame, menu background."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, CREAM)
LEATH_R = ramp(EARTH_D, EARTH, EARTH_L, WOOD_L, CREAM)
CRYS_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
BLUE_R = ramp(hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"), hx("c4dcf5"))
RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)
GREEN_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
PURP_R = ramp(NIGHT, DUSK, hx("6a4a98"), hx("9a7ac8"), MIST)
CLOTH_R = ramp(EARTH_D, hx("5a4238"), hx("8a6a50"), hx("b8946a"), CREAM)
BONE_R = ramp(LILAC, MIST, BONE, WHITE, WHITE)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
FUR_R = ramp(hx("6a5a50"), hx("9a8a78"), hx("c8b8a0"), hx("ece0cc"), WHITE)
PINK_R = ramp(hx("5a2a6a"), hx("9a3a9a"), hx("e05ac8"), hx("ff9ae8"), WHITE)
COPPER_R = ramp(EMBER_D, hx("8a4a2a"), hx("c07040"), hx("e8a070"), CREAM)
IRON_R = ramp(NIGHT, STONE, hx("8a8a98"), hx("b8b8c8"), WHITE)
MYTH_R = ramp(TEAL_D, hx("2a7a8a"), hx("4ac0c0"), hx("a8f0e8"), WHITE)


def _icon(fn):
    p = Painter(16, 16)
    fn(p)
    return p.rgba


def i_hood(p):
    m = p.ell(8, 8, 6, 6) | p.poly([(2, 8), (14, 8), (15, 15), (1, 15)])
    p.seg(m, GREEN_R, details=[(p.ell(9.5, 9, 3.2, 3.6), 2), (p.line((3, 12), (13, 12)), 3)])


def i_headband(p):
    p.seg(p.rect(2, 6, 13, 9), RED_R, details=[(p.line((2, 7), (13, 7)), 5)])
    p.seg(p.taper((3, 8), (1, 13), 1.1, 0.6) | p.taper((4, 8), (4, 14), 1.0, 0.5), RED_R)


def i_circlet(p):
    ring = p.ell(8, 9, 6.5, 3) & ~p.ell(8, 9, 5, 1.8)
    p.seg(ring, ramp(STEEL_D, STEEL, hx("c8ccd8"), WHITE, WHITE))
    p.seg(p.poly([(8, 3), (10, 6.5), (8, 9), (6, 6.5)]), CRYS_R, front=1)


def i_toadstool(p):
    cap = p.ell(8, 8, 7, 5) & p.rect(0, 0, 15, 9)
    p.seg(cap, RED_R, details=[(p.ell(5, 6, 1.3, 1.0) | p.ell(10, 5, 1.0, 0.8) | p.ell(12, 8, 0.9, 0.8), 6)])
    p.seg(p.rect(4, 10, 11, 11), ramp(LILAC, MIST, BONE, WHITE))
    p.seg(p.rect(6, 12, 9, 14), ramp(LILAC, MIST, BONE, WHITE))


def i_goggles(p):
    p.seg(p.rect(1, 7, 14, 8), LEATH_R)
    for x in (5, 11):
        p.seg(p.ell(x, 8, 3, 3), GOLD_R, details=[(p.ell(x, 8, 1.8, 1.8), 2)])
        p.put(p.px(x - 1, 7), AQUA)


def i_greathelm(p):
    m = p.ell(8, 8, 6, 6.5) | p.rect(2, 8, 13, 14)
    p.seg(m, STEEL_R, details=[(p.rect(5, 7, 14, 8), 1), (p.line((8, 2), (8, 6)), 5), (p.px(10, 11) | p.px(12, 11), 2)])
    p.seg(p.taper((6, 3), (1, 1), 1.4, 0.6), RED_R)


def i_leafcrown(p):
    band = p.ell(8, 10, 6.5, 2.4) & ~p.ell(8, 10, 5, 1.2)
    p.seg(band, GREEN_R)
    for k in range(5):
        x = 3 + k * 2.5
        p.seg(p.ell(x, 7 - (2 if k == 2 else 1 if k in (1, 3) else 0), 1.1, 2.2), GREEN_R)
    p.put(p.px(4, 11) | p.px(12, 11), RED)


def i_robe(p):
    m = p.poly([(5, 1.5), (11, 1.5), (14, 15), (2, 15)]) | p.poly([(5, 2), (1, 9), (3, 10), (5, 6)]) | \
        p.poly([(11, 2), (15, 9), (13, 10), (11, 6)])
    p.seg(m, PURP_R, details=[(p.line((8, 2), (8, 15)), 5), (p.rect(4, 7, 12, 8), 2)])


def i_vest(p):
    m = p.poly([(4, 2), (7, 2), (8, 6), (9, 2), (12, 2), (13, 14), (3, 14)])
    p.seg(m, LEATH_R, details=[(p.line((8, 6), (8, 14)), 2)])
    p.put(p.px(6, 8) | p.px(6, 11), GOLD_L)


def i_poncho(p):
    m = p.poly([(6, 1.5), (10, 1.5), (15, 10), (8, 13), (1, 10)])
    p.seg(m, RED_R, details=[(p.line((2, 7), (14, 7)), 5), (p.line((3, 9), (13, 9)), 2)])
    for x in range(2, 15, 2):
        p.put(p.px(x, 11 + (1 if 4 < x < 12 else 0)), CREAM)


def i_scale(p):
    m = p.poly([(4, 2), (12, 2), (13, 13), (3, 13)])
    det = np.zeros((16, 16), bool)
    for y in range(4, 13, 2):
        for x in range(4 + (y // 2) % 2, 13, 2):
            det |= p.px(x, y)
    p.seg(m, ramp(MOSS_D, hx("3a5a4a"), hx("5a7a6a"), hx("8aa890"), WHITE), details=[(det, 3)])


def i_wrap(p):
    m = p.poly([(4, 2), (12, 2), (15, 7), (12.5, 8), (12, 14), (4, 14), (3.5, 8), (1, 7)])
    p.seg(m, ramp(hx("5a2a3a"), hx("8a3a4a"), hx("c05a6a"), hx("e88a98"), CREAM),
          details=[(p.line((5, 2), (11, 9)), 2), (p.rect(4, 9, 12, 10), 5)])


def i_furcoat(p):
    m = p.poly([(4, 3), (12, 3), (15, 14), (12, 14), (11.5, 9), (11.5, 15), (4.5, 15), (4.5, 9), (4, 14), (1, 14)])
    p.seg(m, BLUE_R, details=[(p.line((8, 3), (8, 15)), 2)])
    p.seg(p.ell(8, 3.5, 5.5, 2.2), FUR_R)


def i_ragged(p):
    m = p.poly([(4, 2), (12, 2), (15, 6), (12.5, 7), (12, 13), (10, 12), (8, 14), (6, 12), (4, 13), (3.5, 7), (1, 6)])
    p.seg(m, CLOTH_R, details=[(p.rect(5, 5, 7, 7), 5), (p.line((9, 8), (10, 10)), 2)])


def i_baggy(p):
    m = p.poly([(3.5, 2), (12.5, 2), (14, 10), (12, 12), (9, 12), (8, 6), (7, 12), (4, 12), (2, 10)])
    p.seg(m, CLOTH_R, details=[(p.rect(4, 2, 12, 3), 2)])
    p.seg(p.rect(4, 12, 7, 14) | p.rect(9, 12, 12, 14), LEATH_R, details=[(p.line((4, 13), (12, 13)), 2)])


def i_greaves(p):
    for x in (3, 9):
        p.seg(p.rect(x, 3, x + 4, 14), STEEL_R, details=[(p.ell(x + 2, 7, 2, 1.6), 5), (p.line((x, 11), (x + 4, 11)), 2)])


def i_longskirt(p):
    p.seg(p.poly([(5, 2), (11, 2), (14, 15), (2, 15)]), PURP_R,
          details=[(p.line((7, 4), (5, 15)) | p.line((9, 4), (11, 15)), 3), (p.rect(5, 2, 11, 3), 2),
                   (p.line((2, 14), (14, 14)), 5)])


def i_leggings(p):
    m = p.poly([(4.5, 2), (11.5, 2), (11.5, 13), (9, 13), (8, 5), (7, 13), (4.5, 13)])
    p.seg(m, ramp(NIGHT, DUSK, hx("3a3a48"), hx("5a5a70"), MIST))
    p.seg(p.rect(3, 13, 7, 14) | p.rect(9, 13, 13, 14), LEATH_R)


def i_harem(p):
    m = p.ell(5, 9, 3.5, 4.5) | p.ell(11, 9, 3.5, 4.5) | p.rect(3, 2, 13, 6)
    p.seg(m, ramp(hx("5a4a1a"), hx("8a7a2a"), hx("c4aa3d"), hx("e8d070"), CREAM), details=[(p.rect(3, 2, 13, 3), 5)])
    p.seg(p.rect(3, 13, 6, 14) | p.rect(10, 13, 13, 14), LEATH_R)


def i_scarf(p):
    m = p.ell(8, 4, 5, 2.4) | p.taper((5, 5), (3, 14), 1.8, 1.4) | p.taper((7, 5), (9, 12), 1.5, 1.2)
    det = np.zeros((16, 16), bool)
    for y in (7, 10, 13):
        det |= p.line((1, y), (11, y))
    p.seg(m, RED_R, details=[(det, 5)])


def i_feather(p):
    m = p.poly([(5, 1.5), (11, 1.5), (14.5, 12), (12.5, 11), (11, 14.5), (9, 12), (7, 14.5), (5, 12), (3.5, 14), (1.5, 12)])
    det = np.zeros((16, 16), bool)
    for y in range(4, 14, 3):
        for x in range(2, 15, 2):
            det |= p.px(x + (y % 2), y)
    p.seg(m, ramp(hx("1e3a2a"), hx("2a5a3a"), hx("3a8a5a"), hx("6ac08a"), CREAM), details=[(det, 3)])


def i_royal(p):
    m = p.poly([(4.5, 1.5), (11.5, 1.5), (15, 15), (1, 15)])
    hem = m & ~R.erode(R.erode(m))
    p.seg(m, RED_R, details=[(hem, 6), (p.line((8, 3), (8, 14)), 3)])
    p.put(p.px(4, 14) | p.px(8, 14) | p.px(12, 14) | p.px(6, 2) | p.px(10, 2), NIGHT)


def i_spear(p):
    p.seg(p.cap((2, 14), (11, 5), 0.7), WOOD_R)
    p.seg(p.poly([(10, 4), (11.5, 3), (15, 1), (13, 4.5), (12, 6)]), STEEL_R, details=[(p.line((11, 5), (14, 2)), 6)])
    p.seg(p.taper((10, 6), (8.5, 9), 0.8, 0.4), RED_R)


def i_dagger(p):
    p.seg(p.taper((7, 9), (12, 4), 1.1, 0.5), STEEL_R, details=[(p.line((8, 8), (11, 5)), 6)])
    p.seg(p.cap((5, 7), (9, 11), 0.7), GOLD_R)
    p.seg(p.cap((4, 12), (6, 10), 0.8), LEATH_R)


def i_axe(p):
    p.seg(p.cap((3, 14), (11, 3), 0.8), WOOD_R)
    head = p.poly([(8, 3), (13, 1.5), (15, 6), (13, 9), (10, 7)])
    p.seg(head, STEEL_R, details=[(p.line((14, 3), (14, 7)), 6)])


def i_staff(p):
    p.seg(p.cap((3, 15), (10, 6), 0.8), WOOD_R)
    p.seg(p.cap((9, 6), (10, 2), 0.5) | p.cap((11, 7), (14, 5), 0.5), GOLD_R, top=0, bottom=0, back=0)
    p.seg(p.ell(11.5, 4, 2.6, 2.6), CRYS_R)
    p.put(p.px(11, 3), WHITE)


def i_scythe(p):
    p.seg(p.cap((4, 15), (10, 2), 0.7), WOOD_R)
    blade = p.poly([(9, 2.5), (12, 1), (15, 3), (15, 7), (13, 4), (10, 3.5)])
    p.seg(blade, STEEL_R, details=[(p.line((11, 1.5), (14.5, 3.5)), 6)])


def i_ore(rm):
    def f(p):
        rock = p.poly([(2, 13), (3, 7), (7, 4), (12, 5), (14, 10), (11, 14)])
        p.seg(rock, STONE_R)
        for (x, y, r) in ((6, 8, 1.6), (10, 10, 1.4), (9, 6.5, 1.0)):
            p.seg(p.ell(x, y, r, r), rm, outline=False, top=1, bottom=1, back=1)
    return f


def i_gem(rm):
    def f(p):
        m = p.poly([(4, 6), (6, 3), (10, 3), (12, 6), (8, 13)])
        p.seg(m, rm, top=1, bottom=1, back=1, front=1,
              details=[(p.line((4, 6), (12, 6)), 5), (p.line((6, 3), (8, 13)) | p.line((10, 3), (8, 13)), 3)])
        p.put(p.px(6, 4), WHITE)
    return f


def i_moth_dust(p):
    p.seg(p.ell(8, 10, 5, 4), ramp(TEAL_D, PLUM, MAUVE, LILAC, MIST))
    p.seg(p.rect(6, 4, 10, 6), WOOD_R)
    for (x, y) in ((6, 9), (9, 11), (10, 8)):
        p.put(p.px(x, y), AQUA)


def i_seed(p):
    m = p.ell(8, 9, 4.5, 5.5)
    p.seg(m, ramp(hx("3a1f3e"), hx("5e2f5a"), hx("8a4a7a"), hx("b8749e"), hx("e2b0cc")),
          details=[(p.ell(7, 7, 1.0, 1.0) | p.ell(10, 11, 0.8, 0.8), 5)])
    p.seg(p.taper((8, 4), (11, 1), 0.8, 0.4), GREEN_R)


def i_horn(p):
    m = p.taper((3, 14), (9, 7), 2.6, 1.6) | p.taper((9, 7), (13, 1.5), 1.6, 0.4)
    p.seg(m, BONE_R, details=[(p.line((5, 12), (11, 5)), 3)])


def i_silk(p):
    m = p.ell(8, 8, 5.5, 5.5)
    det = p.line((3, 6), (13, 10)) | p.line((4, 11), (12, 4)) | p.line((8, 2), (8, 14))
    p.seg(m, ramp(LILAC, MIST, BONE, WHITE, WHITE), details=[(det, 3)])


def i_core(p):
    p.seg(p.ell(8, 8, 6, 6) & ~p.ell(8, 8, 4, 4), GOLD_R)
    p.seg(p.ell(8, 8, 4, 4), ramp(RUST, ORANGE, AMBER, CREAM, WHITE), outline=False, front=1)
    p.put(p.line((4, 8), (12, 8)) | p.line((8, 4), (8, 12)), GOLD_D)
    p.put(p.px(7, 7), WHITE)


def i_key(rm, boss=False):
    def f(p):
        bow = p.ell(5, 5, 3.6, 3.6) & ~p.ell(5, 5, 1.6, 1.6)
        shaft = p.cap((7, 7), (13, 13), 0.9)
        bit = p.rect(10, 12, 11, 14) | p.rect(12, 10, 14, 11)
        p.seg(bow | shaft | bit, rm)
        if boss:
            p.seg(p.ell(5, 5, 1.4, 1.4), RED_R, outline=False)
    return f


def i_scroll(rm):
    def f(p):
        paper = p.rect(3, 4, 12, 12)
        p.seg(paper, ramp(hx("8a7a5a"), hx("c4b088"), BONE, WHITE, WHITE),
              details=[(p.line((5, 7), (10, 7)) | p.line((5, 9), (9, 9)), 3)])
        p.seg(p.ell(3, 8, 1.6, 4.6) | p.ell(12.5, 8, 1.6, 4.6), WOOD_R)
        p.seg(p.ell(8, 12.5, 1.8, 1.6), rm)
    return f


def i_potion(liq):
    def f(p):
        p.seg(p.rect(6, 1, 9, 3), WOOD_R)
        p.seg(p.rect(6.5, 4, 8.5, 5), ramp(LILAC, MIST, BONE, WHITE))
        b = p.ell(7.5, 10.5, 5, 4.5)
        liquid = b & p.rect(0, 9, 15, 15)
        p.seg(b, ramp(LILAC, MIST, hx("dfe9f0"), WHITE))
        p.put(liquid & R.erode(b), liq[1])
        p.put(liquid & R.erode(R.erode(b)) & p.rect(0, 12, 15, 15), liq[0])
        p.put(p.px(5, 9) | p.px(5, 10), WHITE)
        p.put(p.line((3.5, 9), (11.5, 9)) & R.erode(b), liq[2])
    return f


NEW_ICONS = [
    ("headgear_04", "Traveller's Hood", i_hood), ("headgear_05", "Headband", i_headband),
    ("headgear_06", "Silver Circlet", i_circlet), ("headgear_07", "Toadstool Cap", i_toadstool),
    ("headgear_08", "Delver Goggles", i_goggles), ("headgear_09", "Great Helm", i_greathelm),
    ("headgear_10", "Leaf Crown", i_leafcrown),
    ("top_04", "Mystic Robe", i_robe), ("top_05", "Vest", i_vest), ("top_06", "Poncho", i_poncho),
    ("top_07", "Scale Mail", i_scale), ("top_08", "Wrap Tunic", i_wrap), ("top_09", "Fur-Collar Coat", i_furcoat),
    ("top_10", "Ragged Shirt", i_ragged),
    ("bottom_04", "Wrapped Trousers", i_baggy), ("bottom_05", "Greaves", i_greaves),
    ("bottom_06", "Long Skirt", i_longskirt), ("bottom_07", "Leggings", i_leggings),
    ("bottom_08", "Sash Pants", i_harem),
    ("cape_03", "Long Scarf", i_scarf), ("cape_04", "Feather Cape", i_feather), ("cape_05", "Royal Mantle", i_royal),
    ("weapon_04", "Spear", i_spear), ("weapon_05", "Dagger", i_dagger), ("weapon_06", "Hatchet", i_axe),
    ("weapon_07", "Crystal Staff", i_staff), ("weapon_08", "Scythe", i_scythe),
    ("ore_copper", "Copper Ore", i_ore(COPPER_R)), ("ore_iron", "Iron Ore", i_ore(IRON_R)),
    ("ore_mythril", "Mythril Ore", i_ore(MYTH_R)),
    ("gem_ruby", "Ruby", i_gem(RED_R)), ("gem_sapphire", "Sapphire", i_gem(BLUE_R)),
    ("gem_emerald", "Emerald", i_gem(GREEN_R)), ("gem_amethyst", "Amethyst", i_gem(PURP_R)),
    ("drop_moth_dust", "Gloam Dust", i_moth_dust), ("drop_spitter_seed", "Bloom Seed", i_seed),
    ("drop_horn", "Stonehorn Tusk", i_horn), ("drop_silk", "Driplurk Silk", i_silk),
    ("drop_colossus_core", "Colossus Core", i_core),
    ("key_bronze", "Bronze Key", i_key(COPPER_R)), ("key_silver", "Silver Key", i_key(IRON_R)),
    ("key_boss", "Warden's Key", i_key(GOLD_R, True)),
    ("scroll_return", "Scroll of Return", i_scroll(BLUE_R)), ("scroll_ember", "Ember Scroll", i_scroll(RED_R)),
    ("potion_mana", "Mana Potion", i_potion((hx("1e2f5a"), hx("3f6fb0"), hx("78a6da")))),
    ("potion_swift", "Swiftness Draught", i_potion((MOSS, LEAF, LIME))),
]


# ---------------------------------------------------------------------------
# UI pieces
# ---------------------------------------------------------------------------

def slot_placeholder(kind):
    """16x16 dim silhouette shown in an empty equipment slot."""
    p = Painter(16, 16)
    col = (75, 58, 94, 255)
    shapes = {
        "headgear": lambda: (p.ell(8, 9, 5.5, 5) & p.rect(0, 0, 15, 10)) | p.rect(2, 10, 13, 11),
        "top": lambda: p.poly([(4, 3), (12, 3), (15, 7), (12.5, 8), (12, 14), (4, 14), (3.5, 8), (1, 7)]),
        "bottom": lambda: p.poly([(4, 2), (12, 2), (12.5, 14), (9, 14), (8, 6), (7, 14), (3.5, 14)]),
        "cape": lambda: p.poly([(5, 2), (11, 2), (14, 14), (2, 14)]),
        "weapon": lambda: p.taper((4, 12), (13, 3), 1.3, 0.6) | p.cap((2, 9), (7, 14), 0.8) | p.cap((2, 14), (4, 12), 0.8),
        "accessory": lambda: p.ell(8, 9, 4.5, 4.5) & ~p.ell(8, 9, 2.8, 2.8) | p.poly([(6, 3), (10, 3), (8, 6)]),
    }
    m = shapes[kind]()
    p.put(m, col)
    p.put(m & ~R.erode(m), (95, 76, 118, 255))
    return p.rgba


RARITY = {"common": (hx("6e6a7a"), hx("9a96a6")), "uncommon": (MOSS, LIME), "rare": (hx("2b4785"), hx("78a6da")),
          "epic": (hx("5a3a98"), hx("b88ae8")), "legendary": (RUST, AMBER)}


def slot_rarity(r):
    p = Painter(20, 20)
    b = p.rect(1, 1, 18, 18)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, NIGHT)
    d, l = RARITY[r]
    edge = b & ~R.erode(b)
    p.put(edge, d)
    p.put(edge & p.rect(0, 0, 19, 1), l)
    p.put(edge & p.rect(0, 0, 1, 19), l)
    p.put(p.rect(2, 2, 17, 2) | p.rect(2, 2, 2, 17), hx("1e1830"))
    corner = p.px(2, 2) | p.px(17, 2) | p.px(2, 17) | p.px(17, 17)
    p.put(corner, l)
    for (x, y) in ((0, 0), (19, 0), (0, 19), (19, 19)):
        p.rgba[y, x] = 0
    return p.rgba


def bar_frame():
    """24x8 9-slice frame (margins 3) for xp / hp bars."""
    p = Painter(24, 8)
    b = p.rect(1, 1, 22, 6)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, PLUM)
    p.put(p.rect(2, 2, 21, 5), NIGHT)
    p.put(p.px(1, 1) | p.px(22, 1) | p.px(1, 6) | p.px(22, 6), INK)
    p.put(p.rect(2, 1, 21, 1), MAUVE)
    return p.rgba


def bar_fill(kind):
    """8x4 tileable fill (repeat horizontally inside the frame's 4px interior)."""
    cols = {"xp": (GOLD_D, GOLD, GOLD_L, CREAM), "hp": (EMBER_D, RUST, RED, hx("ee8a6e")),
            "mana": (hx("1e2f5a"), hx("2b4785"), hx("3f6fb0"), hx("78a6da"))}[kind]
    p = Painter(8, 4)
    p.rgba[0] = cols[3]
    p.rgba[1] = cols[2]
    p.rgba[2] = cols[1]
    p.rgba[3] = cols[0]
    p.rgba[0, 3] = WHITE if kind == "xp" else cols[3]
    return p.rgba


def tab(active):
    """24x14 9-slice tab (margins 4); open at the bottom so it joins a panel."""
    p = Painter(24, 14)
    b = p.rect(1, 1 if active else 3, 22, 13)
    b[1 if active else 3, 1] = False
    b[1 if active else 3, 22] = False
    out = R.dilate(b) & ~b & p.rect(0, 0, 23, 12 if active else 13)
    p.put(out, INK)
    p.put(b, DUSK if active else NIGHT)
    top = b & ~R.shift(b, 0, 1)
    p.put(top, MAUVE if active else PLUM)
    if active:
        p.put(p.rect(2, 3, 21, 3), PLUM)
        p.put(p.px(4, 3) | p.px(19, 3), GOLD)
    return p.rgba


def tooltip():
    """16x16 9-slice tooltip panel (margins 4): near-black with a thin gold rule."""
    p = Painter(16, 16)
    b = p.rect(1, 1, 14, 14)
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, hx("14101e"))
    edge = b & ~R.erode(b)
    p.put(edge, DUSK)
    p.put(p.rect(2, 2, 13, 2), GOLD_D)
    for (x, y) in ((0, 0), (15, 0), (0, 15), (15, 15)):
        p.rgba[y, x] = 0
    return p.rgba


def nameplate():
    """32x12 9-slice (margins 4) name tag shown above co-op players."""
    p = Painter(32, 12)
    b = p.rect(1, 1, 30, 10)
    for (x, y) in ((1, 1), (30, 1), (1, 10), (30, 10)):
        b[y, x] = False
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, (36, 28, 53, 220))
    p.put(b & ~R.shift(b, 0, 1), MAUVE)
    return p.rgba


def party_frame():
    """80x24 party member frame: portrait box (left) + name strip + hp/mana slots."""
    p = Painter(80, 24)
    b = p.rect(1, 1, 78, 22)
    for (x, y) in ((1, 1), (78, 1), (1, 22), (78, 22)):
        b[y, x] = False
    p.put(R.dilate(b) & ~b, INK)
    p.put(b, DUSK)
    p.put(b & ~R.erode(b), PLUM)
    p.put(p.rect(2, 1, 77, 1), MAUVE)
    port = p.rect(3, 3, 20, 20)
    p.put(R.dilate(port) & ~port, INK)
    p.put(port, NIGHT)
    p.put(port & ~R.erode(port), GOLD_D)
    for y0 in (12, 17):
        bar = p.rect(24, y0, 75, y0 + 3)
        p.put(R.dilate(bar) & ~bar, INK)
        p.put(bar, NIGHT)
    p.put(p.rect(24, 4, 75, 9), hx("2a2140"))
    return p.rgba


def menu_background(root):
    """640x360 title/menu backdrop (no logo): ruins far+mid layers, a ledge with a lit shrine,
    heavy vignette leaving the centre-left clear for menu buttons."""
    import os
    from PIL import Image
    from redraw import ruins_props
    far = np.array(Image.open(os.path.join(root, "backgrounds", "ruins_bg_far.png")).convert("RGBA")).astype(np.float32)
    mid = np.array(Image.open(os.path.join(root, "backgrounds", "ruins_bg_mid.png")).convert("RGBA")).astype(np.float32)
    img = far.copy()
    a = mid[..., 3:4] / 255.0
    img[..., :3] = mid[..., :3] * a + img[..., :3] * (1 - a)
    H, W = 360, 640
    Y, X = np.mgrid[0:H, 0:W].astype(np.float32)
    # foreground ledge silhouette on the right, running out to the left
    ledge = Y > 270 + 20 * np.sin(X / 47.0) - np.clip((X - 360) * 0.25, 0, 60) + np.clip(430 - X, 0, None) ** 2 * 0.004
    ledge |= Y > 330 + 6 * np.sin(X / 23.0)
    img[ledge, :3] = np.array(hx("120e1c")[:3])
    # its edge catches the shrine's light: moss, thinning out with the distance
    rim = ledge & ~np.roll(ledge, 1, axis=0) & (Y > 0)
    for reach, thick, col in ((150, 2, "1a2c30"), (84, 2, "23463c"), (40, 1, "3a6e4c")):
        m = np.abs(X - 536) < reach
        for k in range(thick):
            img[np.roll(rim, k, axis=0) & m, :3] = np.array(hx(col)[:3])
    shrine = ruins_props.shrine(2).rgba.astype(np.float32)
    sx, sy = 520, int(270 + 20 * np.sin(520 / 47.0) - 40) - 46
    sh = shrine[..., 3:4] / 255.0
    img[sy:sy + 48, sx:sx + 32, :3] = shrine[..., :3] * sh + img[sy:sy + 48, sx:sx + 32, :3] * (1 - sh)
    # soft teal light pool from the shrine (dithered, banded)
    d = np.hypot(X - (sx + 16), (Y - (sy + 14)) * 1.3)
    for r, k in ((110, 0.06), (75, 0.10), (42, 0.16)):
        m = (d < r) & (((X.astype(int) + Y.astype(int)) % 2 == 0) | (d < r * 0.8)) & ~ledge
        img[m, :3] = img[m, :3] * (1 - k) + np.array(AQUA[:3]) * k
    # vignette in 4 dithered bands
    vx = (X - W * 0.55) / (W * 0.62)
    vy = (Y - H * 0.5) / (H * 0.62)
    v = np.hypot(vx, vy)
    bayer = np.array([[0, 2], [3, 1]], dtype=np.float32)[(Y.astype(int) % 2), (X.astype(int) % 2)] / 4.0
    for lvl, k in ((0.75, 0.25), (0.9, 0.45), (1.05, 0.65), (1.2, 0.8)):
        m = v + bayer * 0.08 > lvl
        img[m, :3] = img[m, :3] * (1 - k) + np.array(NIGHT[:3]) * k
    # left-side menu-safe zone darkening
    t = np.clip((300 - X) / 160.0, 0, 1)            # an even fade: a dither here cuts vertical stripes
    img[..., :3] *= 1 - 0.28 * np.floor(t * 16)[..., None] / 16
    img[..., 3] = 255
    return img.clip(0, 255).astype(np.uint8)
