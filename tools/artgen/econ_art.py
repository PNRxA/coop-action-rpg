"""Economy props + icons: the hub forge, the personal stash chest, the bounty notice board, and
16x16 icons for the crafting materials / consumables / trinkets added with the shop & forge.

Appended to `props.PROPS` and `ui.ICONS` (at the end, so existing atlas cells never move)."""
from __future__ import annotations

import math

import numpy as np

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
# props
# ---------------------------------------------------------------------------

def forge(f=0):
    """48x48: a squat stone furnace with a glowing mouth, chimney and an anvil in front."""
    p = Painter(48, 48)
    flick = [0.0, 0.7, 1.0, 0.4][f % 4]
    # chimney + furnace body
    chim = p.rect(29, 4, 36, 20)
    p.seg(chim, STONE_R, top=1, bottom=0, back=1, details=[(p.line((29, 10), (36, 10)) | p.line((29, 15), (36, 15)), 2)])
    body = p.poly([(18, 46), (19, 18), (24, 14), (40, 14), (44, 18), (45, 46)])
    bricks = np.zeros((48, 48), bool)
    for y in range(20, 46, 5):
        bricks |= p.line((19, y), (44, y))
        off = 3 if (y // 5) % 2 else 0
        for x in range(21 + off, 44, 7):
            bricks |= p.line((x, y), (x, y + 4))
    p.seg(body, STONE_R, top=1, bottom=1, back=1, details=[(bricks, 2)])
    # glowing mouth
    mouth = p.poly([(25, 42), (25, 31), (28, 27), (35, 27), (38, 31), (38, 42)])
    p.put(mouth, NIGHT)
    fire = p.poly([(26, 42), (27.5, 36 - flick), (29.5, 39), (31.5, 33 - flick * 1.5), (33.5, 38), (35.5, 35 - flick),
                   (37, 42)])
    p.seg(fire, FLAME_R, top=0, bottom=0, back=0, outline=False, details=[(p.rect(26, 40, 37, 42), 5)])
    p.put(p.rect(27, 41, 36, 42) & mouth, CREAM)
    glow = p.ell(31.5, 36, 12, 10) & (p.rgba[..., 3] == 0)
    p.put(glow, (245, 160, 70, 40 + int(25 * flick)))
    # smoke puffs drifting out of the chimney
    for k in range(2):
        t = ((f + k * 2) % 4) / 4
        cx, cy = 32.5 + 2 * math.sin(t * 6 + k), 3 - t * 2
        p.put(p.ell(cx, cy + 1, 1.8 + t, 1.2 + t * 0.5) & (p.rgba[..., 3] == 0), (200, 188, 207, 110 - int(60 * t)))
    # anvil
    top = p.poly([(3, 33), (17, 33), (19, 35), (15, 36), (5, 36), (2, 35)])
    waist = p.rect(7, 36, 12, 40)
    foot = p.poly([(4, 46), (5, 41), (14, 41), (15, 46)])
    p.seg(waist, IRON_R, top=0, bottom=0, back=1)
    p.seg(foot, IRON_R, top=1, bottom=0, back=1)
    p.seg(top, STEEL_R, top=1, bottom=1, back=1, details=[(p.line((3, 33), (16, 33)), 5)])
    # hammer resting on the anvil
    p.seg(p.cap((6, 31), (14, 27), 0.6), WOOD_R, outline=True)
    p.seg(p.rect(12, 25, 16, 28), STEEL_R)
    # sparks on the bright frames
    if flick > 0.5:
        for k in range(3):
            sx, sy = 9 + 3 * k + f, 30 - 2 * k - f
            p.put(p.px(sx, sy), AMBER if k % 2 else CREAM)
    return p.rgba


def stash_chest(open_t=0.0):
    """32x32 iron-bound strongbox with a teal crest; distinct from the treasure chest."""
    p = Painter(32, 32)
    x0, x1 = 8, 23
    body_r = ramp(EARTH_D, hx("3d2c3a"), hx("5a3f4e"), hx("7a5868"), hx("a07a88"))
    base = p.rect(x0, 19, x1, 29)
    bands = p.rect(x0 + 3, 19, x0 + 4, 29) | p.rect(x1 - 4, 19, x1 - 3, 29)
    p.seg(base, body_r, top=0, bottom=1, back=1, details=[(p.line((x0, 24), (x1, 24)), 2)])
    p.seg(bands, IRON_R, top=0, bottom=0, back=0)
    for x in (x0 + 1, x1 - 1):
        for y in (21, 27):
            p.put(p.px(x, y), STEEL_L)
    ang = -open_t * 65
    hinge = (float(x0), 19.0)

    def rp(x, y):
        a = math.radians(ang)
        dx, dy = x - hinge[0], y - hinge[1]
        return (hinge[0] + dx * math.cos(a) - dy * math.sin(a), hinge[1] + dx * math.sin(a) + dy * math.cos(a))
    lid = p.poly([rp(x0, 19), rp(x0, 15), rp(x0 + 3, 13), rp(x1 - 3, 13), rp(x1, 15), rp(x1, 19)])
    p.seg(lid, body_r, top=1, bottom=0, back=1)
    lb = (p.poly([rp(x0 + 3, 13), rp(x0 + 4.5, 13), rp(x0 + 4.5, 19), rp(x0 + 3, 19)])
          | p.poly([rp(x1 - 4.5, 13), rp(x1 - 3, 13), rp(x1 - 3, 19), rp(x1 - 4.5, 19)])) & lid
    p.seg(lb, IRON_R, top=0, bottom=0, back=0, outline=False)
    mid = (x0 + x1) / 2
    if open_t < 0.5:
        crest = p.poly([(mid, 16), (mid + 3, 19), (mid, 23), (mid - 3, 19)])
        p.seg(crest, CRYS_R, top=1, bottom=1, back=1)
    else:
        inside = p.rect(x0 + 1, 18, x1 - 1, 20)
        p.put(inside, NIGHT)
        p.put(p.px(int(mid), 18) | p.px(int(mid) + 3, 18), GOLD_L)
    return p.rgba


def notice_board(f=0):
    """32x48: two posts, a roofed board with pinned notes (one flutters)."""
    p = Painter(32, 48)
    for x in (5, 25):
        p.seg(p.rect(x, 14, x + 2, 45), WOOD_R, top=0, bottom=0, back=1)
    roof = p.poly([(1, 13), (16, 5), (31, 13), (28, 14), (16, 8), (4, 14)])
    p.seg(roof, ramp(EMBER_D, RUST, hx("a8583e"), hx("d08a5a"), CREAM), top=1, bottom=1, back=1)
    board = p.rect(3, 15, 28, 35)
    p.seg(board, WOOD_R, top=1, bottom=1, back=1,
          details=[(p.line((3, 20), (28, 20)) | p.line((3, 25), (28, 25)) | p.line((3, 30), (28, 30)), 3)])
    lift = [0, 1, 0, 0][f % 4]
    notes = [(6, 17, 12, 25, PAPER_R), (14, 18, 20, 27, ramp(hx("6a7a5a"), hx("a8b888"), hx("d8e4bc"), WHITE)),
             (21, 16, 26, 23, PAPER_R), (9, 27, 15, 33, ramp(hx("8a6a5a"), hx("c49a88"), hx("f0d2c4"), WHITE)),
             (18, 28, 25, 34 - lift, PAPER_R)]
    for (a, b, c, d, rp_) in notes:
        m = p.rect(a, b, c, d)
        p.seg(m, rp_, top=1, bottom=0, back=0, outline=False,
              details=[(p.line((a + 1, b + 2), (c - 1, b + 2)) | p.line((a + 1, b + 4), (c - 2, b + 4)), 3)])
        p.put(p.px((a + c) // 2, b), RED)
    # coin-sigil plaque on top
    p.seg(p.ell(16, 10.5, 2.2, 1.8), GOLD_R, top=1, bottom=1, back=0)
    p.put(p.ell(15, 45, 5, 1.0) & p.rect(0, 44, 31, 45) & (p.rgba[..., 3] == 0), LEAF)
    return p.rgba


PROPS = {
    "forge": dict(cell=(48, 48), anchor=[24, 46], collision=None, rows=lambda: [
        ("idle", [forge(f) for f in range(4)], 8, True)],
        note="hub forge + anvil: crafting, upgrades, rerolls, salvage"),
    "stash_chest": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("closed", [stash_chest(0.0)], 1, False),
        ("open", [stash_chest(1.0)], 1, False)],
        note="personal stash: shared by all of a player's characters"),
    "notice_board": dict(cell=(32, 48), anchor=[16, 46], collision=None, rows=lambda: [
        ("idle", [notice_board(f) for f in range(4)], 3, True)],
        note="bounty notice board"),
}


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
