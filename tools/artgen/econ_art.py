"""Economy icons: 16x16 icons for the crafting materials / consumables / trinkets added with the
shop & forge (the hub stations are drawn in redraw/hub_stations.py).

Appended to `ui.ICONS` (at the end, so existing atlas cells never move)."""
from __future__ import annotations

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403

WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, hx("c99064"))
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
IRON_R = ramp(NIGHT, STEEL_D, hx("5a6276"), STEEL, STEEL_L)
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
PAPER_R = ramp(hx("8a7a5a"), hx("c4b088"), BONE, WHITE, WHITE)
MOSS_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)
PURP_R = ramp(NIGHT, DUSK, hx("6a4a98"), hx("9a7ac8"), MIST)
CRYS_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
ROOT_R = ramp(EARTH_D, hx("5a4238"), hx("8a6a50"), hx("b8946a"), CREAM)
COPPER_R = ramp(EMBER_D, hx("8a4a2a"), hx("c07040"), hx("e8a070"), CREAM)


# ---------------------------------------------------------------------------
# icons
# ---------------------------------------------------------------------------

def _icon(fn):
    p = Painter(16, 16)
    fn(p)
    return p.rgba


def i_fibre(p):
    for k, (a, b) in enumerate((((3, 13), (12, 3)), ((5, 14), (13, 6)), ((2, 10), (10, 2)))):
        p.seg(p.taper(a, b, 1.0, 0.5), ROOT_R, outline=k == 0)
    p.seg(p.rect(6, 7, 9, 9), MOSS_R, top=1, bottom=1, back=0)


def i_scrap(p):
    plate = p.poly([(2, 10), (6, 4), (12, 5), (14, 11), (8, 14)])
    p.seg(plate, STEEL_R, details=[(p.line((4, 10), (12, 7)), 3)])
    p.seg(p.cap((3, 6), (9, 12), 0.6), ROOT_R)
    p.put(p.px(7, 6) | p.px(11, 9), RUST)


def i_ember(p):
    m = p.poly([(8, 1), (12, 6), (11, 13), (8, 15), (5, 13), (4, 6)])
    p.seg(m, PURP_R, top=1, bottom=1, back=1, front=1,
          details=[(p.ell(8, 9, 2.2, 3.0), 5), (p.ell(8, 9.5, 1.0, 1.4), 6)])
    p.put(p.px(13, 3) | p.px(3, 4), AQUA)


def i_potion(liq, big=False):
    def f(p):
        p.seg(p.rect(6, 1, 9, 3), WOOD_R)
        p.seg(p.rect(6.5, 4, 8.5, 5), ramp(LILAC, MIST, BONE, WHITE))
        b = p.ell(7.5, 10, 6, 5) if big else p.poly([(5, 5), (10, 5), (12, 14), (3, 14)])
        p.seg(b, ramp(LILAC, MIST, hx("dfe9f0"), WHITE))
        liquid = b & p.rect(0, 8, 15, 15) & R.erode(b)
        p.put(liquid, liq[1])
        p.put(liquid & p.rect(0, 12, 15, 15), liq[0])
        p.put(p.px(5, 8) | p.px(5, 9), WHITE)
        p.put(p.line((3, 8), (12, 8)) & R.erode(b), liq[2])
        if big:
            p.put(p.px(9, 11) | p.px(10, 10), GOLD_L)
    return f


def i_charm(p):
    p.put(p.line((8, 1), (8, 5)), GOLD_D)
    m = p.ell(8, 9.5, 4.5, 4.5) & ~p.ell(8, 9.5, 2, 2)
    p.seg(m, COPPER_R, top=1, bottom=1, back=1)
    p.seg(p.ell(8, 9.5, 1.6, 1.6), CRYS_R, outline=False)


def i_pebble(p):
    m = p.ell(8, 9, 6, 4.6)
    p.seg(m, STONE_R, top=1, bottom=1, back=1, details=[(p.ell(6, 7, 3.5, 2) & m, 6)])
    p.put(p.ell(10, 6.5, 3.2, 1.6) & m, LEAF)
    p.put(p.px(9, 6) | p.px(11, 7), LIME)


def i_ring(p):
    ring = p.ell(8, 10, 5, 4.2) & ~p.ell(8, 10, 3.2, 2.6)
    p.seg(ring, GOLD_R, top=1, bottom=1, back=1)
    gem = p.poly([(8, 1.5), (11, 4.5), (8, 7.5), (5, 4.5)])
    p.seg(gem, ramp(EMBER_D, hx("7a3a8a"), hx("c070d0"), hx("f0b0f0"), WHITE), top=1, bottom=1, back=1, front=1)


def i_dye(p):
    p.seg(p.rect(6, 1, 9, 3), WOOD_R)
    b = p.poly([(4, 5), (11, 5), (13, 9), (11, 14), (4, 14), (2, 9)])
    p.seg(b, ramp(LILAC, MIST, hx("dfe9f0"), WHITE))
    inner = R.erode(b)
    for i, col in enumerate((RED, AMBER, LEAF, CYAN, hx("6a4a98"))):
        p.put(inner & p.rect(3 + i * 2, 6, 4 + i * 2, 14), col)
    p.put(p.px(4, 7), WHITE)


ICONS = [
    ("mat_fibre", "Rootwound Fibre", i_fibre),
    ("mat_scrap", "Scrap Bundle", i_scrap),
    ("mat_ember", "Resonant Ember", i_ember),
    ("potion_great", "Brimming Flask", i_potion((RUST, RED, hx("ee8a6e")), big=True)),
    ("potion_wrath", "Wrath Tincture", i_potion((EMBER_D, hx("8a2a4a"), hx("d0507a")))),
    ("trinket_01", "Copper Charm", i_charm),
    ("trinket_02", "Mossy Pebble", i_pebble),
    ("trinket_03", "Glintstone Ring", i_ring),
    ("dye_vial", "Dye Vial", i_dye),
]
