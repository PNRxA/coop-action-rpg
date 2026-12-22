"""Professions art: icons for skills, tree nodes, materials, consumables and gear (matching
godot/data/professions.json). The nodes and stations of the world are in redraw/."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from redraw.tide_tiles import BRASS_R as TBRASS_R, CORAL_R, KELP_R, LAV_R, LIGHT_R, OUT as TIDE_OUT, REED_R, SALT_R, TAR_R, VERD_R
from skill_art import dot, plaque

STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
DARK_STONE_R = ramp(hx("1b1724"), STONE_D, STONE, STONE_L, STONE_LL)
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
COPPER_R = ramp(hx("5a2a1e"), hx("8a4a2a"), hx("c27a45"), hx("e8a868"), CREAM)
IRON_R = ramp(hx("2a2a36"), hx("4a4c5a"), hx("7a7c8c"), hx("a8adbb"), WHITE)
CRYS_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
QUARTZ_R = ramp(hx("4a5a7a"), hx("8aa0c8"), hx("c8dcf5"), hx("eef6ff"), WHITE)
CINDER_R = ramp(hx("140c10"), hx("2a1a1e"), hx("4a2a26"), hx("7a3a2a"), ORANGE)
STAR_R = ramp(hx("2a3050"), hx("4a5a8a"), hx("8aa0d0"), hx("c8d8f5"), WHITE)
MOSS_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, hx("c99064"))
BARK_R = ramp(EARTH_D, hx("5a4238"), hx("8a6a50"), hx("c4a070"), CREAM)
RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)
PURP_R = ramp(NIGHT, DUSK, hx("6a4a98"), hx("9a7ac8"), MIST)
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
BRASS_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
GLASS_R = ramp(hx("3a4a5a"), hx("6a8aa0"), hx("a8c8dc"), hx("e0f0fa"), WHITE)
ASH_R = ramp(hx("2a2a2e"), hx("4a4a50"), hx("7a7880"), hx("a8a4ac"), MIST)
BONE_R = ramp(hx("6a5a4a"), hx("a8957a"), hx("d8c8aa"), BONE, WHITE)
SLAG_R = ramp(hx("3a120c"), RUST, ORANGE, AMBER, CREAM)
WATER_R = ramp(hx("0e1e2e"), hx("1e3a5a"), hx("3a6a9a"), hx("78b4e0"), WHITE)
MUD_R = ramp(hx("1e1a14"), hx("3a3224"), hx("5a4e34"), hx("7a6a4a"), hx("a8946a"))
GLOW_R = ramp(hx("0c2a2e"), TEAL_D, TEAL, CYAN, AQUA)


# ---------------------------------------------------------------------------
# Skill icons (on the shared plaque) and node-category marks
# ---------------------------------------------------------------------------

def sk_delving(p):
    plaque(p, "craft")
    rock = p.poly([(2.5, 13), (4, 8), (8, 6), (12, 8), (13, 13)])
    p.seg(rock, STONE_R)
    p.put(p.px(6, 10) | p.px(9, 11) | p.px(10, 9), AMBER)
    p.seg(p.cap((4, 11), (11, 3), 0.7), WOOD_R)
    p.seg(p.poly([(7, 3), (12, 2.5), (14, 5), (12, 4.2)]), STEEL_R)


def sk_foraging(p):
    plaque(p, "world")
    p.seg(p.cap((7.5, 13), (7.5, 7), 0.6), MOSS_R)
    p.seg(p.ell(4.8, 7.5, 2.6, 1.5, rot=0.5), MOSS_R)
    p.seg(p.ell(10.2, 6.5, 2.6, 1.5, rot=-0.5), MOSS_R)
    cap = p.ell(7.5, 4.5, 3.2, 1.8) & p.rect(0, 0, 15, 5)
    p.seg(cap, RED_R)
    p.put(p.px(6, 4) | p.px(9, 3), CREAM)


def sk_angling(p):
    plaque(p, "move")
    p.put(p.line((3, 3), (11, 8)), WOOD_L)
    p.put(p.line((11, 8), (11, 11)), MIST)
    fish = p.ell(7.5, 12, 3.4, 1.6)
    p.seg(fish | p.poly([(3, 12), (1.5, 10.5), (1.5, 13.5)]), WATER_R)
    p.put(p.px(9, 11), INK)


def sk_scrounging(p):
    plaque(p, "craft")
    cog = p.ell(7, 9, 4, 4) & ~p.ell(7, 9, 1.6, 1.6)
    for a in range(6):
        ang = a * math.pi / 3
        cog |= p.ell(7 + 4.6 * math.cos(ang), 9 + 4.6 * math.sin(ang), 1.0, 1.0)
    p.seg(cog, BRASS_R)
    p.seg(p.cap((9, 6), (13, 2.5), 0.8), IRON_R)
    p.put(p.px(13, 2) | p.px(14, 3), STEEL_L)


def sk_hearthcraft(p):
    plaque(p, "body")
    pot = p.ell(7.5, 9.5, 4.6, 3.2) & p.rect(0, 7, 15, 15)
    p.seg(pot | p.rect(3, 7, 12, 8), IRON_R)
    p.put(p.line((3.5, 7), (11.5, 7)), ORANGE)
    for x, f in ((5, 0), (8, 1), (11, 0)):
        p.put(p.px(x, 4 - f) | p.px(x - 1, 5 - f), MIST)
    p.put(p.line((4, 14), (11, 14)), FLAME_R[4])


def sk_stillwork(p):
    plaque(p, "kindle")
    flask = p.ell(7.5, 10, 4, 3.6) | p.rect(6.5, 3, 8.5, 7)
    p.seg(flask, GLASS_R)
    p.put(p.ell(7.5, 11, 3, 2.2) & p.rect(0, 10, 15, 15), VENOM_C)
    p.put(p.px(6, 9) | p.px(9, 11), WHITE)
    p.seg(p.cap((9, 4), (13, 6), 0.6), BRASS_R)


VENOM_C = hx("7ab43a")


def n_yield(p):
    dot(p, hx("2a3a1e"))
    for i, (x, y) in enumerate(((5, 10), (9, 10), (7, 6.5))):
        p.seg(p.ell(x, y, 2.2, 2.0), [COPPER_R, CRYS_R, GOLD_R][i])


def n_timing(p):
    dot(p, hx("2a2a3a"))
    ring = p.ell(7.5, 7.5, 4.5, 4.5) & ~p.ell(7.5, 7.5, 3.4, 3.4)
    p.put(ring, BONE)
    p.put(p.line((7.5, 7.5), (7.5, 4.5)) | p.line((7.5, 7.5), (10, 8.5)), AMBER)


def n_regrow(p):
    dot(p, hx("1e3a2a"))
    p.seg(p.cap((7.5, 12), (7.5, 6), 0.6), MOSS_R)
    p.seg(p.ell(5.2, 6.5, 2.2, 1.3, rot=0.6), MOSS_R)
    p.seg(p.ell(9.8, 5.5, 2.2, 1.3, rot=-0.6), MOSS_R)
    arc = p.ell(7.5, 7.5, 5.6, 5.6) & ~p.ell(7.5, 7.5, 4.8, 4.8) & p.rect(0, 0, 15, 6)
    p.put(arc, AQUA)


def n_brew(p):
    dot(p, hx("3a1e2a"))
    flask = p.ell(7.5, 9, 3.4, 3.0) | p.rect(6.5, 3.5, 8.5, 6)
    p.seg(flask, GLASS_R)
    p.put(p.ell(7.5, 10, 2.5, 1.6), RED)


SKILLS = [
    ("delving", "Delving", sk_delving),
    ("foraging", "Foraging", sk_foraging),
    ("angling", "Angling", sk_angling),
    ("scrounging", "Scrounging", sk_scrounging),
    ("hearthcraft", "Hearthcraft", sk_hearthcraft),
    ("stillwork", "Stillwork", sk_stillwork),
]
NODES = [
    ("yield", "Node: yield", n_yield),
    ("timing", "Node: timing", n_timing),
    ("regrow", "Node: regrow", n_regrow),
    ("brew", "Node: brews", n_brew),
]


# ---------------------------------------------------------------------------
# Item icons (parametric families)
# ---------------------------------------------------------------------------

def ore(rock, fleck, crystal=False):
    def f(p):
        chunk = p.poly([(2.5, 12.5), (3.5, 6.5), (7.5, 3.5), (12.5, 5), (13.5, 11.5), (9, 14)])
        p.seg(chunk, rock)
        if crystal:
            for (a, b, w) in (((6, 11), (5, 5), 1.1), ((9, 11.5), (11, 4.5), 1.0)):
                p.seg(p.taper(a, b, w, 0.3), fleck)
        else:
            for (x, y) in ((5, 9), (8, 7), (10, 10), (7, 11)):
                p.seg(p.ell(x, y, 1.2, 1.0), fleck, outline=False)
    return f


def bar(r):
    def f(p):
        top = p.poly([(3, 7), (11, 5), (14, 7), (6, 9)])
        body = top | p.poly([(3, 7), (6, 9), (6, 12), (3, 10)]) | p.poly([(6, 9), (14, 7), (14, 10), (6, 12)])
        p.seg(body, r, details=[(top, 5), (p.poly([(3, 7), (6, 9), (6, 12), (3, 10)]), 3)])
        p.put(p.px(8, 6) | p.px(10, 6), r[6])
    return f


def herb(leaf, accent=None, shape="leaf"):
    def f(p):
        p.seg(p.cap((7.5, 14), (7.5, 8), 0.5), MOSS_R, outline=False)
        if shape == "leaf":
            p.seg(p.ell(5, 7, 3, 1.8, rot=0.7), leaf)
            p.seg(p.ell(10, 6, 3, 1.8, rot=-0.7), leaf)
            p.seg(p.ell(7.5, 4, 1.8, 3), leaf)
        elif shape == "moss":
            for (x, y) in ((4.5, 10), (7.5, 8), (10.5, 10), (6, 12), (9.5, 12.5)):
                p.seg(p.ell(x, y, 2.6, 2.0), leaf)
        elif shape == "bulb":
            p.seg(p.ell(7.5, 10.5, 3.6, 3.2), leaf)
            p.seg(p.taper((7.5, 8), (7.5, 2.5), 1.0, 0.3), MOSS_R)
        elif shape == "bloom":
            for a in range(5):
                ang = a * 2 * math.pi / 5 - math.pi / 2
                p.seg(p.ell(7.5 + 3 * math.cos(ang), 6.5 + 3 * math.sin(ang), 1.8, 1.8), leaf)
            p.put(p.ell(7.5, 6.5, 1.2, 1.2), CREAM)
        if accent is not None:
            p.put(p.px(6, 9) | p.px(9, 7), accent)
    return f


def mushroom(cap_r, dots=None, wide=False):
    def f(p):
        p.seg(p.cap((7.5, 14), (7.5, 8), 1.2), BONE_R)
        cap = p.ell(7.5, 7.5, 5.5 if wide else 4.5, 4) & p.rect(0, 0, 15, 8)
        p.seg(cap, cap_r)
        if dots is not None:
            p.put(p.px(5, 6) | p.px(9, 5) | p.px(10, 7), dots)
    return f


def fish(body, fin, stripe=None, long=False):
    def f(p):
        m = p.ell(7, 8, 5.5 if not long else 6.5, 2.6 if not long else 1.8)
        tail = p.poly([(12, 8), (15, 5), (15, 11)])
        p.seg(m | tail, body)
        p.seg(p.poly([(6, 6), (8, 3.5), (9, 6)]), fin)
        if stripe is not None:
            p.put(p.line((5, 8), (10, 8)), stripe)
        p.put(p.px(3, 7), INK)
    return f


def bowl(contents, garnish=None, steam=True):
    def f(p):
        p.seg(p.ell(7.5, 10, 6, 3.4) & p.rect(0, 9, 15, 15), BARK_R)
        p.seg(p.ell(7.5, 9.5, 5.2, 1.6), contents, outline=False)
        if garnish is not None:
            p.put(p.px(6, 9) | p.px(9, 10) | p.px(8, 9), garnish)
        if steam:
            p.put(p.px(5, 5) | p.px(6, 4) | p.px(9, 3) | p.px(10, 4), MIST)
    return f


def skewer(meat):
    def f(p):
        p.put(p.line((2, 13), (13, 2)), WOOD_L)
        for t in (0.3, 0.55, 0.8):
            x, y = 2 + 11 * t, 13 - 11 * t
            p.seg(p.ell(x, y, 2.0, 1.7), meat)
    return f


def pie(r):
    def f(p):
        p.seg(p.ell(7.5, 10, 6, 3.6) & p.rect(0, 8, 15, 15), BARK_R)
        top = p.ell(7.5, 8.5, 6, 3)
        p.seg(top, ramp(GOLD_D, GOLD, GOLD_L, CREAM, WHITE))
        p.put(p.line((5, 8), (10, 9)), r[3])
    return f


def flask(liquid, round_=True):
    def f(p):
        body = p.ell(7.5, 10, 4.5, 4) if round_ else p.rect(4, 6, 11, 14)
        p.seg(body | p.rect(6.5, 2.5, 8.5, 7), GLASS_R)
        p.put((body & p.rect(0, 9, 15, 15)) & ~R.dilate(~body), liquid)
        p.put(p.rect(6, 1, 9, 2), WOOD_L)
        p.put(p.px(5, 9), WHITE)
    return f


def coat(liquid):
    def f(p):
        p.seg(p.taper((3, 13), (12, 3), 1.1, 0.4), STEEL_R)
        p.put(p.line((5, 11), (10, 6)), liquid)
        p.seg(p.ell(11.5, 11.5, 2.5, 2.5) | p.rect(10.8, 7.5, 12.2, 9), GLASS_R)
        p.put(p.ell(11.5, 12, 1.6, 1.3), liquid)
    return f


def bomb(shell, spark):
    def f(p):
        p.seg(p.ell(7.5, 9.5, 4.8, 4.8), shell)
        p.seg(p.rect(6.5, 3.5, 8.5, 5), IRON_R)
        p.put(p.line((8, 3), (11, 1)), WOOD_L)
        p.put(p.px(11, 1) | p.px(12, 0) | p.px(12, 2), spark)
        p.put(p.px(5, 7), WHITE)
    return f


def generic(fn):
    return fn


def i_trinket(p):
    p.seg(p.ell(7.5, 9.5, 4, 4) & ~p.ell(7.5, 9.5, 2, 2), ramp(hx("2a4a3a"), hx("3a6a4a"), hx("5a9a6a"), hx("9ad09a"), WHITE))
    p.put(p.line((7.5, 2), (7.5, 5.5)), GOLD_L)
    p.put(p.ell(7.5, 9.5, 1.2, 1.2), RED)


def i_rootwood(p):
    p.seg(p.cap((3, 12), (12, 4), 1.6), WOOD_R, details=[(p.line((4, 11), (11, 5)), 5)])
    p.seg(p.cap((7, 8), (4, 4), 0.8), WOOD_R)


def i_resin(p):
    m = p.poly([(4, 12), (3, 7), (7, 3), (12, 5), (12, 11), (8, 13)])
    p.seg(m, ramp(hx("5a2e0e"), hx("9a5a1e"), AMBER, CREAM, WHITE))
    p.put(p.px(6, 8) | p.px(9, 7), hx("5a2e0e"))


def i_cog(p):
    cog = p.ell(7.5, 7.5, 4.4, 4.4) & ~p.ell(7.5, 7.5, 1.6, 1.6)
    for a in range(8):
        ang = a * math.pi / 4
        cog |= p.ell(7.5 + 5.2 * math.cos(ang), 7.5 + 5.2 * math.sin(ang), 1.0, 1.0)
    p.seg(cog, BRASS_R)


def i_spring(p):
    coil = R.empty(16, 16)
    for k in range(5):
        y = 3.5 + k * 2.2
        coil |= p.line((4, y), (11, y + 1.1)) | p.line((11, y + 1.1), (4, y + 2.2))
    p.seg(R.dilate(coil) & p.rect(3, 2, 12, 14), IRON_R)
    p.put(coil, STEEL_L)
    p.put(p.line((11, 2), (13, 1)) | p.line((4, 14), (2, 15)), GOLD_L)


def i_haft(p):
    p.seg(p.cap((3, 13), (12, 3), 1.3), WOOD_R)
    for t in (0.35, 0.55):
        x, y = 3 + 9 * t, 13 - 10 * t
        p.put(p.line((x - 1.5, y - 1.5), (x + 1.5, y + 1.5)), hx("c4a070"))


def i_lens(p):
    p.seg(p.ell(7.5, 7.5, 5, 5), BRASS_R)
    p.seg(p.ell(7.5, 7.5, 3.6, 3.6), QUARTZ_R, outline=False)
    p.put(p.px(6, 6) | p.px(5, 7), WHITE)


def i_fittings(p):
    for (x, y) in ((5, 6), (10, 9)):
        p.seg(p.ell(x, y, 2.6, 2.6) & ~p.ell(x, y, 1.2, 1.2), BRASS_R)
    p.seg(p.rect(3, 11, 7, 13), IRON_R)
    p.seg(p.rect(9, 3, 12, 5), IRON_R)


def i_paste(p):
    p.seg(p.ell(7.5, 11, 5, 2.6), STONE_R)
    p.seg(p.ell(7.5, 9.5, 3.8, 1.8), MOSS_R, outline=False)
    p.seg(p.cap((9, 9), (13, 3), 0.9), STONE_R)


def i_spores(p):
    p.seg(p.ell(7.5, 10, 4.5, 3.6) | p.rect(5.5, 5, 9.5, 7), BARK_R)
    p.put(p.rect(5, 4, 10, 5), WOOD_L)
    for (x, y) in ((4, 3), (11, 2), (7, 1), (12, 5)):
        p.put(p.px(x, y), LIME)


def i_oil(p):
    flask(ORANGE, round_=False)(p)


def i_note(p):
    sheet = p.poly([(3, 3), (12, 2), (13, 13), (4, 14)])
    p.seg(sheet, ramp(hx("8a7a5a"), hx("c8b88a"), hx("e8dcb8"), BONE, WHITE))
    for y in (5, 7, 9, 11):
        p.put(p.line((5, y), (11, y - 0.3)), hx("6a5a4a"))
    p.put(p.ell(11, 12, 1.6, 1.6), RED)


ITEM_ICONS = [
    ("mat_glowquartz", "Glowquartz", ore(DARK_STONE_R, QUARTZ_R, crystal=True)),
    ("ore_cinderite", "Cinderite Ore", ore(CINDER_R, FLAME_R)),
    ("herb_hearthleaf", "Hearthleaf", herb(MOSS_R, AMBER)),
    ("herb_bellcap", "Bellcap", mushroom(ramp(hx("3a2a4a"), hx("6a4a7a"), hx("9a7ab0"), hx("c8b0e0"), WHITE), CREAM)),
    ("herb_glimmercap", "Glimmercap", mushroom(CRYS_R, WHITE, wide=True)),
    ("herb_prismbloom", "Prismbloom", herb(QUARTZ_R, None, shape="bloom")),
    ("herb_ashmoss", "Ashmoss", herb(ASH_R, ORANGE, shape="moss")),
    ("herb_emberroot", "Emberroot Bulb", herb(SLAG_R, None, shape="bulb")),
    ("fish_mudskip", "Mudskip", fish(MUD_R, MUD_R)),
    ("fish_bellfin", "Bellfin", fish(WATER_R, GOLD_R, GOLD_L)),
    ("fish_glassperch", "Glassperch", fish(GLASS_R, CRYS_R, AQUA)),
    ("fish_lanternray", "Lanternray", fish(PURP_R, FLAME_R, AMBER)),
    ("fish_slagkoi", "Slagkoi", fish(SLAG_R, RED_R, CREAM)),
    ("fish_cindereel", "Cinder Eel", fish(CINDER_R, FLAME_R, ORANGE, long=True)),
    ("mat_trinket", "Sunken Trinket", i_trinket),
    ("mat_rootwood", "Rootwood", i_rootwood),
    ("mat_resin", "Fossil Resin", i_resin),
    ("mat_cog", "Brass Cog", i_cog),
    ("mat_spring", "Gearspring", i_spring),
    ("bar_copper", "Copper Bar", bar(COPPER_R)),
    ("bar_iron", "Iron Bar", bar(IRON_R)),
    ("bar_cinderite", "Cinderite Bar", bar(CINDER_R)),
    ("bar_starsteel", "Starsteel Bar", bar(STAR_R)),
    ("mat_haft", "Rootwood Haft", i_haft),
    ("mat_lens", "Glowquartz Lens", i_lens),
    ("mat_fittings", "Brass Fittings", i_fittings),
    ("mat_paste", "Herb Paste", i_paste),
    ("mat_spores", "Spore Powder", i_spores),
    ("mat_oil", "Ember Oil", i_oil),
    ("meal_fish", "Grilled Mudskip", skewer(MUD_R)),
    ("meal_stew", "Hearthleaf Stew", bowl(MOSS_R, AMBER)),
    ("meal_skewer", "Bellfin Skewer", skewer(GOLD_R)),
    ("meal_pie", "Bellcap Pie", pie(PURP_R)),
    ("meal_broth", "Glassperch Broth", bowl(GLOW_R, WHITE)),
    ("meal_fillet", "Lanternray Fillet", skewer(PURP_R)),
    ("meal_curry", "Slagkoi Curry", bowl(SLAG_R, RED)),
    ("meal_eel", "Cinder Eel Supper", bowl(CINDER_R, ORANGE)),
    ("meal_mix", "Trail Mix", bowl(BARK_R, LIME, steam=False)),
    ("feast_stew", "Camp Stew", bowl(MUD_R, LIME)),
    ("feast_hunter", "Hunter's Feast", pie(RED_R)),
    ("feast_ember", "Emberfeast", bowl(FLAME_R, RED)),
    ("tonic_glimmer", "Glimmer Draught", flask(CYAN)),
    ("tonic_ashen", "Ashen Restorative", flask(STONE_LL)),
    ("coat_venom", "Venom Coating", coat(VENOM_C)),
    ("coat_rime", "Rime Coating", coat(AQUA)),
    ("coat_ember", "Ember Coating", coat(ORANGE)),
    ("bomb_spore", "Spore Bomb", bomb(MOSS_R, LIME)),
    ("bomb_flash", "Flash Flask", bomb(QUARTZ_R, WHITE)),
    ("bomb_cinder", "Cinder Bomb", bomb(CINDER_R, ORANGE)),
    ("recipe_note", "Recipe Note", i_note),
]

ICONS = (
    [(f"skill_{k}", n, fn) for k, n, fn in SKILLS]
    + [(f"node_{k}", n, fn) for k, n, fn in NODES]
    + ITEM_ICONS
)
