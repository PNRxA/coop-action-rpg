"""Professions art: skill icons (Delving, Foraging, Angling, Scrounging, Hearthcraft, Stillwork),
node-category marks, item icons for every gathered / refined material and consumable in
godot/data/professions.json, and the props sheets for resource nodes (ore veins, plants, pools,
scrap heaps; one animation row per kind plus `spent`) and production stations (hearth kitchen,
copper still, camp-fire).

ICONS are appended to `ui.ICONS` and PROPS to `props.PROPS` (new keys only; existing atlas cells
never move). Deterministic, original designs only."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from tide_tiles import BRASS_R as TBRASS_R, CORAL_R, KELP_R, LAV_R, LIGHT_R, OUT as TIDE_OUT, REED_R, SALT_R, TAR_R, VERD_R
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


# ---------------------------------------------------------------------------
# Resource nodes (props sheets): one row per kind + "spent"
# ---------------------------------------------------------------------------

VEINS = {"copper": (STONE_R, COPPER_R, False), "iron": (STONE_R, IRON_R, False),
         "prism": (DARK_STONE_R, CRYS_R, True), "glowquartz": (DARK_STONE_R, QUARTZ_R, True),
         "cinderite": (CINDER_R, FLAME_R, False), "starsteel": (DARK_STONE_R, STAR_R, True),
         "galeglass": (ramp(hx("3a3c4a"), hx("6a6c78"), hx("9a9aa2"), hx("cfd0d0"), hx("f2f0ea")), CRYS_R, True),
         "pearlstone": (CORAL_R, SALT_R, False)}


def vein(kind, f=0):
    p = Painter(32, 32)
    if kind == "spent":
        rubble = p.ell(10, 29, 5, 2.6) | p.ell(19, 30, 6, 2) | p.ell(15, 27, 3, 2)
        p.seg(rubble & p.rect(0, 0, 31, 31), STONE_R)
        return p.rgba
    if kind == "pearlstone":
        return pearl_reef(p, f)
    rock, fleck, crystal = VEINS[kind]
    body = p.poly([(3, 31), (5, 20), (10, 13), (17, 11), (24, 15), (28, 22), (29, 31)])
    p.seg(body, rock, details=[(p.line((8, 24), (14, 20)), 3)])
    if crystal:
        for (a, b, w) in (((11, 26), (9, 14), 1.8), ((17, 25), (19, 10), 2.0), ((22, 27), (25, 17), 1.5)):
            p.seg(p.taper(a, b, w, 0.5), fleck)
    else:
        for (x, y, r) in ((10, 21, 1.6), (16, 17, 1.8), (21, 23, 1.6), (14, 26, 1.3), (23, 18, 1.2)):
            p.seg(p.ell(x, y, r, r * 0.8), fleck)
    # a travelling glint
    gx = [9, 15, 21, 0][f % 4]
    if gx:
        g = p.px(gx, 18 + (f % 2)) | p.px(gx + 1, 17 + (f % 2))
        p.put(g & (p.rgba[..., 3] > 0), WHITE)
    return p.rgba


PLANTS = {"moss": MOSS_R, "hearthleaf": MOSS_R, "bellcap": PURP_R, "glimmercap": CRYS_R, "prismbloom": QUARTZ_R,
          "ashmoss": ASH_R, "emberroot": SLAG_R,
          "saltlavender": LAV_R,
          "windthistle": ramp(hx("3a4a48"), hx("6a8a84"), hx("a0c0b8"), hx("d0e8e0"), WHITE)}


def plant(kind, f=0):
    p = Painter(24, 24)
    sway = [0, 1, 0, -1][f % 4]
    if kind == "spent":
        p.seg(p.ell(12, 22.5, 5, 1.5), MUD_R)
        p.put(p.line((10, 22), (10, 20)) | p.line((14, 22), (14, 20)), MOSS)
        return p.rgba
    r = PLANTS[kind]
    p.seg(p.ell(12, 22.5, 6, 1.6), MUD_R)
    if kind in ("moss", "ashmoss"):
        for (x, y, rx) in ((7, 20, 3.5), (12, 18.5, 4.5), (17, 20, 3.5), (10, 21, 3), (15, 21.5, 3)):
            p.seg(p.ell(x + sway * 0.3, y, rx, 2.6), r)
        if kind == "ashmoss":
            p.put(p.px(11, 17) | p.px(15, 19), ORANGE)
    elif kind in ("bellcap", "glimmercap"):
        for (x, h, w) in ((8, 8, 3.5), (15, 11, 4.5)):
            p.seg(p.cap((x, 22), (x + sway * 0.4, 22 - h), 1.2), BONE_R)
            cap = p.ell(x + sway * 0.4, 22 - h, w, 3) & p.rect(0, 0, 23, 22 - h)
            p.seg(cap, r)
        if kind == "glimmercap":
            glow = p.ell(15, 11, 7, 5) & (p.rgba[..., 3] == 0)
            p.put(glow, (143, 240, 224, 50 + 20 * (f % 2)))
    elif kind in ("hearthleaf",):
        p.seg(p.cap((12, 22), (12 + sway, 10), 0.6), MOSS_R, outline=False)
        for (x, y, rot) in ((8, 16, 0.7), (16, 14, -0.7), (9, 11, 0.5), (15, 9, -0.5)):
            p.seg(p.ell(x + sway * 0.5, y, 3.6, 1.8, rot=rot), r)
        p.put(p.px(8, 16) | p.px(16, 14), AMBER)
    elif kind == "prismbloom":
        p.seg(p.cap((12, 22), (12 + sway, 11), 0.6), MOSS_R, outline=False)
        for a in range(6):
            ang = a * math.pi / 3 + f * 0.2
            p.seg(p.ell(12 + sway + 3.6 * math.cos(ang), 9 + 3.6 * math.sin(ang), 2.0, 2.0), r)
        p.put(p.ell(12 + sway, 9, 1.4, 1.4), CREAM)
    elif kind == "windthistle":
        # wind-bent stalks with pale thistle heads and drifting down
        for (x, h, lean) in ((6, 12, 3), (10, 15, 4), (15, 11, 3)):
            top = (x + lean + sway, 22 - h)
            p.seg(p.taper((x, 22), top, 0.9, 0.5), MOSS_R, outline=False)
            p.seg(p.ell(top[0], top[1], 2.4, 2.0), r)
            p.put(p.px(top[0], top[1] - 2) | p.px(top[0] + 1, top[1] - 2), WHITE)
        for k in range(2):
            p.put(p.px(18 + k * 2 + (f % 2), 6 + k * 3), WHITE)
    elif kind == "saltlavender":
        # a cushion of salt-grey leaves, forked sprays of lavender, crystals on the ground
        for (x, y, rx) in ((8, 20.5, 3.6), (13, 19.8, 4.2), (17, 21, 2.8)):
            p.seg(p.ell(x, y, rx, 2.4), REED_R, outline_color=TIDE_OUT)
        for k, (x, top, lean) in enumerate(((8, 9, -3), (12, 5, 0), (16, 8, 3))):
            tx = x + lean + sway * (0.5 if k == 1 else 1)
            p.put(p.line((x, 19), (tx, top + 2)), REED_R[4])
            spike = p.taper((tx, top + 5), (tx + lean * 0.3, top - 0.5), 1.9, 0.8)
            p.seg(spike, LAV_R, outline_color=TIDE_OUT)
            for j in range(3):                          # florets in rows up the spike
                p.put((p.px(tx - 1 + (j % 2), top + 1 + j * 2) | p.px(tx + 1 + (j % 2), top + 1 + j * 2)) & spike, LAV_R[6])
                p.put(p.px(tx + (j % 2), top + 2 + j * 2) & spike, LAV_R[2])
        for (x, y) in ((5, 22), (11, 22), (19, 22)):
            p.put(p.px(x, y) | p.px(x + 1, y), SALT_R[6])
        p.put(p.px((6, 20, 17, 9)[f % 4], (11, 7, 14, 3)[f % 4]), LAV_R[6])
    elif kind == "emberroot":
        p.seg(p.ell(12, 18, 5, 4), r, details=[(p.ell(10, 17, 1.4, 1.2), 6)])
        for (a, b) in (((12, 14), (10 + sway, 6)), ((13, 14), (16 + sway, 7))):
            p.seg(p.taper(a, b, 0.9, 0.3), MOSS_R)
        glow = p.ell(12, 18, 8, 6) & (p.rgba[..., 3] == 0)
        p.put(glow, (239, 141, 60, 40 + 25 * (f % 2)))
    return p.rgba


POOLS = {"mud": MUD_R, "deep": WATER_R, "glow": GLOW_R, "slag": SLAG_R,
         "sky": ramp(hx("1a2a36"), hx("2a4a5e"), hx("5a8aa0"), hx("a8d8e0"), WHITE),
         "black": ramp(hx("030b0a"), hx("061412"), hx("0c2420"), hx("245046"), hx("5aa78a"))}


def pool(kind, f=0):
    if kind == "black":
        return black_pool(f)
    p = Painter(48, 16)
    rim = p.ell(24, 12.5, 21, 3.5)
    p.seg(rim, STONE_R if kind != "slag" else CINDER_R)
    r = POOLS["mud" if kind == "spent" else kind]
    water = p.ell(24, 12.5, 20, 2.6)
    p.put(water, r[3] if kind == "spent" else r[4])
    p.put(water & p.rect(0, 13, 47, 15), r[3])
    if kind != "spent":
        for k in range(3):
            x = (8 + k * 14 + f * 3) % 40 + 4
            p.put(p.line((x, 12), (x + 3, 12)) & water, r[5])
        if kind in ("glow", "slag", "sky"):
            glow = p.ell(24, 9, 22, 6) & (p.rgba[..., 3] == 0)
            col = (239, 141, 60) if kind == "slag" else (143, 240, 224)
            p.put(glow, (*col, 45 + 15 * (f % 2)))
        if kind == "slag" and f % 2:
            p.put(p.px(15 + f * 4, 10) | p.px(30, 9), AMBER)
    return p.rgba


def black_pool(f=0):
    """The Slackwater's fishing pool: still black water in a salt-rimmed coral basin, a drowned
    light sunk in it and something pale turning underneath."""
    p = Painter(48, 16)
    p.seg(p.ell(24, 12.5, 21.4, 3.4), CORAL_R, outline_color=TIDE_OUT)
    rim = p.ell(24, 12.2, 21, 3.0) & ~p.ell(24, 12.6, 19.8, 2.5)
    p.put(rim, SALT_R[4])
    p.put(rim & p.rect(0, 0, 47, 10), SALT_R[6])
    r = POOLS["black"]
    water = p.ell(24, 12.5, 19.6, 2.5)
    p.put(water, r[3])
    p.put(water & p.rect(0, 0, 47, 11), r[4])
    x = 13 + [0, 1, 3, 4][f % 4] * 2                     # a moonfin's back
    p.put(p.line((x, 13), (x + 5, 13)) & water, r[5])
    p.put(p.px(x + 2, 12) & water, r[6])
    p.put(p.ell(33, 12.6, 3.4 + 0.5 * (f % 2), 1.4) & water, LIGHT_R[2])
    p.put(p.ell(33, 12.6, 1.8, 0.9) & water, LIGHT_R[4])
    p.put(p.px(33, 12), LIGHT_R[6])
    for (gx, gy) in ((8, 12), (24, 11), (41, 12)):
        p.put(p.line((gx + f % 3, gy), (gx + 2 + f % 3, gy)) & water, r[5])
    glow = p.ell(33, 8, 9, 5) & (p.rgba[..., 3] == 0)
    p.put(glow, (*LIGHT_R[4][:3], 34 + 12 * (f % 2)))
    for (bx, by) in ((4, 11), (43, 12)):                 # barnacles on the rim
        p.put(p.px(bx, by), SALT_R[2])
        p.put(p.px(bx + 1, by), SALT_R[5])
    return p.rgba


def sunken_hull(p, f):
    """The stove-in bow of a ferry, prow up: sprung strakes, bare ribs, a brass rowlock and a
    plate worth prising off."""
    for (x, top) in ((6, 8), (11, 5), (16, 4)):                                             # bare ribs
        p.seg(p.taper((x + 1, 20), (x - 1, top), 1.4, 0.8), TAR_R, top=1, bottom=0, outline_color=TIDE_OUT)
    bow = p.poly([(2, 15), (14, 15.4), (21, 12), (25, 6), (26, 2), (29.6, 2.6), (30, 9), (27, 17), (22, 23.9), (3, 23.9)])
    p.seg(bow, TAR_R, bottom=0, outline_color=TIDE_OUT)
    for k, y0 in enumerate((18, 21)):
        for x in range(3, 28):
            y = y0 - int(max(0, x - 15) ** 1.5 * (0.20 - 0.05 * k))
            p.put(p.px(x, y) & bow, TAR_R[2])
            p.put(p.px(x, y + 1) & bow, TAR_R[5])
    p.put(p.poly([(26, 2), (29.6, 2.6), (30, 6), (26, 5)]) & bow, TBRASS_R[4])               # brass stem cap
    p.put(p.line((26, 2), (29, 2)) & bow, TBRASS_R[6])
    gap = p.poly([(4, 15), (9, 15), (8, 18.6), (10, 20), (6, 21), (5, 18)])                  # stove in
    p.put(gap & bow, hx("0a0608"))
    p.seg(p.poly([(9, 9.6), (22, 8), (22.6, 10), (9.4, 11.8)]), TAR_R, outline_color=TIDE_OUT)  # sprung strake
    p.seg(p.rect(15, 16, 20, 20), TBRASS_R, outline_color=TIDE_OUT)                          # maker's plate
    p.put(p.rect(16, 18, 19, 18), TBRASS_R[2])
    p.put(p.px(16, 17) if f % 2 else p.px(19, 16), WHITE)
    for (x, y) in ((11, 10), (20, 9), (12, 19), (24, 15), (4, 22)):
        p.put(p.px(x, y), TBRASS_R[5])
    for (x, y) in ((3, 23), (10, 23), (17, 23), (21, 22)):                                   # salt and weed
        p.put(p.px(x, y) | p.px(x + 1, y), SALT_R[5])
    p.put(p.px(13, 22) | p.px(13, 23) | p.px(14, 21), KELP_R[5])
    return p.rgba


def pearl_reef(p, f):
    """Pearlstone: a red coral outcrop, a staghorn thicket on one side, pearls seated in the
    hollows of the rock like ore."""
    m = R.empty(32, 32)
    for (a, b, w0, w1) in (((22, 20), (24, 9), 2.2, 1.3), ((24, 13), (28, 7), 1.3, 0.8), ((23.4, 11), (20, 4), 1.4, 0.8),
                           ((24, 10), (25, 3), 1.2, 0.8), ((25, 20), (28, 14), 1.5, 0.8)):
        m |= p.taper(a, b, w0, w1)
    p.seg(m & p.rect(1, 1, 30, 31), CORAL_R, front=1, outline_color=TIDE_OUT)
    p.put(m & ~R.shift(m, 0, 1), CORAL_R[5])
    dark = ramp(hx("3a1822"), hx("54202c"), CORAL_R[3], CORAL_R[4], CORAL_R[5])
    for (x, y, rx, ry) in ((21, 25, 9, 8), (11, 22, 8.6, 9.5), (5.5, 28, 4, 4.4), (25.6, 29, 4, 3.4)):     # coral heads
        p.seg(p.ell(x, y, rx, ry) & p.rect(1, 1, 29, 31), dark, top=2, outline_color=TIDE_OUT)
    for (x, y) in ((8, 29), (16, 30), (25, 23), (19, 19), (7, 17), (28, 28)):       # corallites
        p.put(p.px(x, y), CORAL_R[2])
        p.put(p.px(x, y + 1), CORAL_R[4])
    nacre = ramp(hx("9a86a8"), hx("ccbcd2"), hx("eee4ea"), hx("fff6f0"), WHITE)
    for (x, y, r) in ((10.5, 20.5, 3.2), (20.5, 24.5, 2.7), (14, 27.5, 2.0), (4.8, 26.5, 1.4), (26.5, 28.5, 1.3)):
        p.put(p.ell(x, y + 0.4, r + 1.6, r + 1.5) & p.rect(1, 1, 30, 31), hx("260e17"))
        p.seg(p.ell(x, y, r, r), nacre, outline=False)
        if r > 1.5:
            p.put(p.px(x + r * 0.3, y + r * 0.45) | p.px(x + r * 0.3 - 1, y + r * 0.45), hx("b4dcc4"))
            p.put(p.px(x - r * 0.4, y - r * 0.4), WHITE)
    g = [(12, 18), (22, 23), None, (15, 26)][f % 4]      # a glint wandering over them
    if g:
        p.put(p.line((g[0] - 1, g[1]), (g[0] + 1, g[1])) | p.line((g[0], g[1] - 1), (g[0], g[1] + 1)), WHITE)
    return p.rgba


def scrap(kind, f=0):
    p = Painter(32, 24)
    if kind == "hull":
        return sunken_hull(p, f)
    if kind == "spent":
        p.seg(p.ell(16, 22.5, 9, 1.5), MUD_R)
        p.put(p.px(12, 21) | p.px(19, 21), IRON_R[3])
        return p.rgba
    if kind == "roots":
        for (a, b, w) in (((4, 23), (14, 8), 2.0), ((28, 23), (17, 6), 2.0), ((16, 23), (16, 10), 2.4), ((9, 23), (22, 13), 1.4)):
            p.seg(p.taper(a, b, w, 0.8), WOOD_R)
        p.put(p.px(16, 9) | p.px(11, 13), LEAF)
    elif kind == "wagon":
        p.seg(p.poly([(3, 18), (6, 10), (27, 9), (29, 17)]), WOOD_R, details=[(p.line((6, 13), (27, 12)), 3)])
        for x in (9, 23):
            wh = p.ell(x, 19, 4, 4) & ~p.ell(x, 19, 1.5, 1.5)
            p.seg(wh, WOOD_R)
        p.put(p.line((12, 9), (16, 5)), WOOD_L)
    elif kind == "fossil":
        p.seg(p.ell(16, 18, 12, 6) & p.rect(0, 0, 31, 23), DARK_STONE_R)
        for k in range(5):
            x = 8 + k * 4
            p.seg(p.cap((x, 20), (x + 1, 13 - abs(2 - k)), 0.8), BONE_R)
        p.put(p.px(12, 16) | p.px(20, 15), AMBER)
    elif kind == "engine":
        p.seg(p.rect(5, 10, 26, 23), IRON_R, details=[(p.line((5, 16), (26, 16)), 3)])
        cog = p.ell(12, 9, 5, 5) & ~p.ell(12, 9, 2, 2)
        p.seg(cog, BRASS_R)
        p.seg(p.rect(20, 5, 23, 10), IRON_R)
        if f % 2:
            p.put(p.ell(22, 3, 1.6, 1.2) & (p.rgba[..., 3] == 0), (*MIST[:3], 200))
    elif kind == "chime":
        # a fallen wardens' chime-rack: a toppled frame of brass tubes and rope
        p.seg(p.poly([(3, 23), (6, 14), (27, 12), (29, 23)]), WOOD_R, details=[(p.line((6, 17), (27, 15)), 3)])
        for k, x in enumerate((9, 13, 17, 21, 25)):
            p.seg(p.rect(x - 1, 8 + (k % 2) * 2, x, 13), BRASS_R)
        p.put(p.px(13, 9) | p.px(21, 9), CRYS_R[5] if f % 2 else BRASS_R[6])
    elif kind == "boiler":
        p.seg(p.ell(16, 16, 12, 7) & p.rect(0, 0, 31, 23), BRASS_R, details=[(p.line((5, 14), (27, 14)), 3)])
        for x in (8, 16, 24):
            p.put(p.px(x, 18) | p.px(x, 12), INK)
        p.seg(p.rect(23, 3, 26, 10), IRON_R)
        p.put(p.px(9, 20) | p.px(21, 21), ORANGE if f % 2 else AMBER)
    return p.rgba


# ---------------------------------------------------------------------------
# Production stations
# ---------------------------------------------------------------------------

def kitchen(f=0):
    p = Painter(48, 48)
    hearth = p.poly([(4, 47), (6, 22), (42, 22), (44, 47)])
    p.seg(hearth, STONE_R, details=[(p.line((6, 30), (42, 30)) | p.line((5, 39), (43, 39)), 3)])
    p.seg(p.rect(18, 4, 30, 22), STONE_R)
    mouth = p.poly([(12, 47), (12, 36), (24, 31), (36, 36), (36, 47)])
    p.put(mouth, hx("170f13"))
    fl = [0, 1, 2, 1][f % 4]
    p.put(p.poly([(15, 47), (19, 41 - fl), (24, 38 - fl), (29, 41 - fl), (33, 47)]), ORANGE)
    p.put(p.poly([(19, 47), (24, 42 - fl), (29, 47)]), AMBER)
    pot = p.ell(24, 34, 7, 4.5) & p.rect(0, 30, 47, 47)
    p.seg(pot | p.rect(17, 30, 31, 31), IRON_R)
    p.put(p.line((17, 30), (31, 30)), MOSS_R[5])
    for k in range(3):
        y = 26 - ((f + k) % 4) * 2
        p.put(p.px(20 + k * 4, y), MIST)
    p.seg(p.rect(37, 24, 40, 31), WOOD_R)           # a ladle on a hook
    return p.rgba


def still(f=0):
    p = Painter(32, 40)
    p.seg(p.rect(3, 34, 28, 39), WOOD_R)                                    # bench
    pot = p.ell(11, 27, 7, 6.5)
    p.seg(pot, BRASS_R, details=[(p.line((5, 26), (17, 26)), 5)])
    p.seg(p.rect(9, 14, 13, 21), BRASS_R)
    p.put(p.line((13, 15), (24, 18)), BRASS_R[5])                           # coil pipe
    coil = R.empty(32, 40)
    for k in range(3):
        coil |= p.ell(24, 21 + k * 3, 3.2, 1.0) & ~p.ell(24, 21 + k * 3, 2.2, 0.4)
    p.put(coil, STEEL_L)
    fl = p.ell(24, 31, 3.4, 3.2) | p.rect(23, 27, 25, 29)
    p.seg(fl, GLASS_R)
    p.put(p.ell(24, 32, 2.4, 1.8), VENOM_C)
    p.put(p.px(23, 30 - f % 3), WHITE)
    p.put(p.poly([(7, 34), (11, 30 - (f % 2)), (15, 34)]), ORANGE)          # burner
    return p.rgba


def campfire(f=0):
    p = Painter(32, 24)
    for (a, b) in (((5, 23), (25, 18)), ((27, 23), (7, 18))):
        p.seg(p.cap(a, b, 1.6), WOOD_R)
    for x in (4, 9, 22, 27):
        p.seg(p.ell(x, 22, 2.2, 1.6), STONE_R)
    fl = [0, 2, 1, 3][f % 4]
    p.put(p.poly([(10, 20), (13, 11 - fl), (16, 6 - fl % 2), (19, 11 - fl), (22, 20)]), RED)
    p.put(p.poly([(12, 20), (16, 10 - fl), (20, 20)]), ORANGE)
    p.put(p.poly([(14, 20), (16, 14 - fl), (18, 20)]), AMBER)
    p.put(p.px(13 + f % 3 * 3, 4 - f % 2), AMBER)
    glow = p.ell(16, 18, 14, 6) & (p.rgba[..., 3] == 0) & p.rect(0, 12, 31, 23)
    p.put(glow, (239, 141, 60, 45))
    return p.rgba


# Kinds added after `spent` was already on the sheets: their rows go below it, so existing rows
# never move.
LATER = ("pearlstone", "saltlavender", "black", "hull")


def _rows(fn, kinds, frames, fps):
    def row(k):
        return (k, [fn(k, f) for f in range(frames)], fps, True)
    return ([row(k) for k in kinds if k not in LATER] + [("spent", [fn("spent", 0)], 1, False)]
            + [row(k) for k in kinds if k in LATER])


PROPS = {
    "node_vein": dict(cell=(32, 32), anchor=[16, 31], collision=None,
                      rows=lambda: _rows(vein, list(VEINS), 4, 4),
                      note="ore vein / crystal seam (Delving); one row per kind, `spent` while it regrows"),
    "node_plant": dict(cell=(24, 24), anchor=[12, 23], collision=None,
                       rows=lambda: _rows(plant, list(PLANTS), 4, 3),
                       note="herbs, fungi and mosses (Foraging)"),
    "node_pool": dict(cell=(48, 16), anchor=[24, 15], collision=None,
                      rows=lambda: _rows(pool, list(POOLS), 4, 4),
                      note="fishing pool (Angling): a basin on the floor, 3 tiles wide"),
    "node_scrap": dict(cell=(32, 24), anchor=[16, 23], collision=None,
                       rows=lambda: _rows(scrap, ["roots", "wagon", "fossil", "engine", "boiler", "chime", "hull"], 2, 3),
                       note="roots, wrecks and machinery (Scrounging)"),
    "kitchen_hearth": dict(cell=(48, 48), anchor=[24, 47], collision=None, rows=lambda: [
        ("idle", [kitchen(f) for f in range(4)], 6, True)], note="hub kitchen (Hearthcraft station)"),
    "copper_still": dict(cell=(32, 40), anchor=[16, 39], collision=None, rows=lambda: [
        ("idle", [still(f) for f in range(4)], 5, True)], note="the still (Stillwork station)"),
    "campfire": dict(cell=(32, 24), anchor=[16, 23], collision=None, rows=lambda: [
        ("idle", [campfire(f) for f in range(4)], 8, True)], note="camp-fire at rest spots (Hearthcraft, feasts)"),
}

EDGE_OK = {k: ("bottom",) for k in PROPS}
