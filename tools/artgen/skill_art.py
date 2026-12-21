"""Skill icons (16x16): one per skill (`skill_<id>`, godot/data/skills.json) on a square plaque,
and the skill-tree node category marks (`node_<category>`, on a round dot). Ability, status and
movement-unlock nodes reuse the kit icons.

Appended to `ui.ICONS` at the end (existing atlas cells never move). Original designs only."""
from __future__ import annotations

import math

import raster as R
from painter import ramp
from palette import *  # noqa: F401,F403
from kit_art import (BARK_R, BONE_R, CRYS_R, FLAME_R, GOLD_R, ICE_R, MOSS_R, PURP_R, RED_R,
                     STEEL_R, STONE_R, VENOM_R, WOOD_R, glow)

LEATH_R = ramp(EARTH_D, hx("5a4238"), hx("8a6a50"), hx("b8946a"), CREAM)

# Plaque colours per skill family: (rim, fill).
PLAQUE = {
    "weapon": (hx("2a2236"), hx("4a3e5c")),
    "move": (hx("16343f"), hx("2a5a62")),
    "body": (hx("3a2418"), hx("6a4630")),
    "kindle": (hx("4a1e1e"), hx("8a3a2a")),
    "craft": (hx("2e2a20"), hx("5e5236")),
    "world": (hx("1f3a33"), hx("3a5a3f")),
}


def plaque(p, fam):
    rim, fill = PLAQUE[fam]
    p.put(p.rect(0, 1, 15, 14) | p.rect(1, 0, 14, 15), INK)
    p.put(p.rect(1, 1, 14, 14), rim)
    p.put(p.rect(2, 2, 13, 12), fill)
    # A small ember notch top-right marks "skill" (vs. items).
    p.put(p.px(13, 1) | p.px(14, 2), AMBER)


# ---------------------------------------------------------------------------
# weapon skills
# ---------------------------------------------------------------------------

def sk_thornblade(p):
    plaque(p, "weapon")
    p.seg(p.taper((5, 11), (12, 4), 1.1, 0.7), STEEL_R, details=[(p.line((6, 10), (11, 5)), 6)])
    p.seg(p.cap((3.5, 9), (7, 12.5), 0.7), GOLD_R)
    p.put(p.px(3, 13) | p.px(4, 12), WOOD_L)
    vine = p.line((4, 5), (6, 7)) | p.line((6, 7), (5, 9))
    p.put(vine, LEAF)
    p.put(p.px(4, 4) | p.px(7, 6), LIME)


def sk_longedge(p):
    plaque(p, "weapon")
    p.seg(p.taper((4, 12), (13, 3), 1.2, 0.6), STEEL_R, details=[(p.line((5, 11), (12, 4)), 6)])
    p.seg(p.cap((2.5, 9.5), (6.5, 13.5), 0.7), GOLD_R)
    p.put(p.px(2, 13) | p.px(3, 13), WOOD_L)


def sk_stonebreak(p):
    plaque(p, "weapon")
    p.seg(p.cap((5, 12), (10, 6), 0.8), WOOD_R)
    head = p.poly([(6, 2.5), (13, 5.5), (11.5, 9), (4.5, 6)])
    p.seg(head, STONE_R, details=[(p.line((7, 4), (11, 6)), 5)])
    p.put(p.px(3, 12) | p.px(2, 11), AMBER)


def sk_reedlance(p):
    plaque(p, "weapon")
    p.seg(p.cap((4, 13), (10, 5), 0.6), WOOD_R)
    tip = p.poly([(9, 6), (12.8, 2.2), (11, 7)])
    p.seg(tip, STEEL_R)
    p.put(p.line((8, 7), (9.5, 8.5)), RED)


def sk_fangwork(p):
    plaque(p, "weapon")
    p.seg(p.taper((6, 10), (11, 4), 1.0, 0.5), STEEL_R, details=[(p.line((7, 9), (10, 5)), 6)])
    p.seg(p.cap((4, 11), (6, 9), 0.8), LEATH_R)
    fang = p.poly([(9, 9), (12, 9), (10.5, 13)])
    p.seg(fang, BONE_R)
    p.put(p.px(10, 13), VENOM_R[5])


def sk_hewing(p):
    plaque(p, "weapon")
    p.seg(p.cap((4, 13), (10, 4), 0.7), WOOD_R)
    bit = p.poly([(9, 3), (13, 4.5), (13, 9), (10, 8)])
    p.seg(bit, STEEL_R, details=[(p.line((12.5, 5), (12.5, 8)), 6)])


def sk_rootstaff(p):
    plaque(p, "weapon")
    p.seg(p.cap((5, 13), (10, 4), 0.8), WOOD_R, details=[(p.line((6, 11), (9, 6)), 5)])
    knot = p.ell(10.5, 3.8, 2.0, 1.8)
    p.seg(knot, BARK_R)
    p.put(p.px(10, 3) | p.px(11, 4), LIME)
    p.put(p.line((4, 13), (3, 12)) | p.line((6, 13), (7, 12)), WOOD_L)


def sk_reaping(p):
    plaque(p, "weapon")
    p.seg(p.cap((5, 13), (9, 3), 0.6), WOOD_R)
    blade = p.ell(6.5, 4.5, 5.5, 2.6) & ~p.ell(6.5, 6.0, 5.0, 2.6) & p.rect(1, 1, 9, 8)
    p.seg(blade, STEEL_R)


# ---------------------------------------------------------------------------
# other skills
# ---------------------------------------------------------------------------

def sk_stride(p):
    plaque(p, "move")
    boot = p.poly([(6, 3), (9, 3), (9, 9), (12.5, 10), (12.5, 12), (5.5, 12)])
    p.seg(boot, LEATH_R, details=[(p.line((6, 5), (9, 5)), 5)])
    for y in (5, 8, 11):
        p.put(p.line((2, y), (4, y)), AQUA)


def sk_vaulting(p):
    plaque(p, "move")
    pts = [(3 + i * 1.2, 12 - math.sin(i / 7 * math.pi) * 8) for i in range(8)]
    for a, b in zip(pts, pts[1:]):
        p.put(p.line(a, b), CREAM)
    p.put(p.line((11, 6), (12.4, 5)) | p.line((12.4, 5), (12, 7)), WHITE)
    p.put(p.rect(2, 12, 13, 12), STONE_LL)


def sk_barkhide(p):
    plaque(p, "body")
    sh = p.poly([(4, 3), (11, 3), (12, 8), (7.5, 13), (3, 8)])
    p.seg(sh, BARK_R, details=[(p.line((6, 4), (6, 10)), 3), (p.line((9, 4), (9, 10)), 3)])
    p.put(p.px(7, 7) | p.px(8, 6), LIME)


def sk_emberlore(p):
    plaque(p, "kindle")
    flame = p.poly([(7.5, 2), (11, 7), (10.5, 11), (7.5, 13), (4.5, 11), (4, 7)])
    p.seg(flame, FLAME_R, details=[(p.ell(7.5, 10, 1.6, 2.2), 6)])
    glow(p, flame, AMBER, 70)


def sk_tending(p):
    plaque(p, "body")
    heart = p.ell(5.6, 6.5, 2.4, 2.4) | p.ell(9.4, 6.5, 2.4, 2.4) | p.poly([(3.3, 7.4), (7.5, 12), (11.7, 7.4)])
    p.seg(heart, MOSS_R, details=[(p.ell(5, 6, 0.9, 0.9), 6)])
    p.put(p.line((7.5, 5), (7.5, 9)) | p.line((5.5, 7), (9.5, 7)), CREAM)


def sk_anvilwork(p):
    plaque(p, "craft")
    anvil = p.poly([(2.5, 5), (12.5, 5), (11, 7), (9.5, 7), (9.5, 9), (11, 11), (4, 11), (5.5, 9), (5.5, 7)])
    p.seg(anvil, STEEL_R, details=[(p.line((3, 5), (12, 5)), 6)])
    p.put(p.px(12, 3) | p.px(13, 2) | p.px(11, 2), AMBER)


def sk_gleaning(p):
    plaque(p, "craft")
    bag = p.ell(7.5, 9, 4.2, 3.6) | p.poly([(5.5, 5), (9.5, 5), (8.5, 7), (6.5, 7)])
    p.seg(bag, LEATH_R, details=[(p.line((5.5, 6), (9.5, 6)), 3)])
    p.put(p.px(11, 3) | p.px(12, 2) | p.px(12, 4) | p.px(13, 3), GOLD_L)


def sk_haggling(p):
    plaque(p, "craft")
    for i, y in enumerate((11, 9, 7)):
        coin = p.ell(6.5 + i * 0.5, y, 3.4, 1.3)
        p.seg(coin, GOLD_R, details=[(p.line((4, y), (9, y)), 6)])
    p.put(p.line((11, 4), (11, 11)), CREAM)
    p.put(p.line((10, 5), (12, 5)), CREAM)


def sk_wayfaring(p):
    plaque(p, "world")
    ring = p.ell(7.5, 7.5, 5, 5) & ~p.ell(7.5, 7.5, 3.8, 3.8)
    p.put(ring, BONE)
    needle = p.poly([(7.5, 3), (8.8, 7.5), (7.5, 12), (6.2, 7.5)])
    p.put(needle & p.rect(0, 0, 15, 7), RED)
    p.put(needle & p.rect(0, 8, 15, 15), STEEL_L)
    p.put(p.px(7, 7) | p.px(8, 7), INK)


def sk_kinship(p):
    plaque(p, "world")
    a = p.ell(5.8, 7.5, 3.2, 3.2) & ~p.ell(5.8, 7.5, 2.0, 2.0)
    b = p.ell(9.2, 7.5, 3.2, 3.2) & ~p.ell(9.2, 7.5, 2.0, 2.0)
    p.put(a, GOLD_L)
    p.put(b & ~a, AMBER)
    p.put(p.px(7, 11) | p.px(8, 11) | p.px(7, 12), CREAM)


SKILLS = [
    ("thornblade", "Thornblade", sk_thornblade),
    ("longedge", "Longedge", sk_longedge),
    ("stonebreak", "Stonebreak", sk_stonebreak),
    ("reedlance", "Reedlance", sk_reedlance),
    ("fangwork", "Fangwork", sk_fangwork),
    ("hewing", "Hewing", sk_hewing),
    ("rootstaff", "Rootstaff", sk_rootstaff),
    ("reaping", "Reaping", sk_reaping),
    ("stride", "Stride", sk_stride),
    ("vaulting", "Vaulting", sk_vaulting),
    ("barkhide", "Barkhide", sk_barkhide),
    ("emberlore", "Emberlore", sk_emberlore),
    ("tending", "Tending", sk_tending),
    ("anvilwork", "Anvilwork", sk_anvilwork),
    ("gleaning", "Gleaning", sk_gleaning),
    ("haggling", "Haggling", sk_haggling),
    ("wayfaring", "Wayfaring", sk_wayfaring),
    ("kinship", "Kinship", sk_kinship),
]


# ---------------------------------------------------------------------------
# node category marks (round dot + motif)
# ---------------------------------------------------------------------------

def dot(p, color):
    p.put(p.ell(7.5, 7.5, 7.2, 7.2), INK)
    p.put(p.ell(7.5, 7.5, 6.2, 6.2), color)
    p.put(p.ell(7.5, 6.8, 5.2, 4.8) & ~p.ell(7.5, 8.6, 5.4, 5.0), tuple(min(255, c + 30) for c in color[:3]) + (255,))


def n_attack(p):
    dot(p, hx("5a2a2a"))
    p.seg(p.taper((7.5, 12), (7.5, 3), 1.3, 0.4), STEEL_R)
    p.put(p.line((5, 10), (10, 10)), GOLD_L)


def n_hp(p):
    dot(p, hx("4a1e2a"))
    heart = p.ell(5.8, 6.5, 2.2, 2.2) | p.ell(9.2, 6.5, 2.2, 2.2) | p.poly([(3.6, 7.3), (7.5, 11.8), (11.4, 7.3)])
    p.seg(heart, RED_R, details=[(p.ell(5.2, 6, 0.8, 0.8), 6)])


def n_defence(p):
    dot(p, hx("2a3040"))
    sh = p.poly([(4.5, 3.5), (10.5, 3.5), (11, 7.5), (7.5, 12), (4, 7.5)])
    p.seg(sh, STEEL_R, details=[(p.line((7.5, 4), (7.5, 11)), 6)])


def n_speed(p):
    dot(p, hx("1e3a40"))
    for x in (4, 7.5):
        p.put(p.line((x, 4), (x + 3, 7.5)) | p.line((x + 3, 7.5), (x, 11)), AQUA)


def n_crit(p):
    dot(p, hx("4a3a14"))
    for a in range(4):
        ang = a * math.pi / 4
        dx, dy = math.cos(ang) * 4.6, math.sin(ang) * 4.6
        p.put(p.line((7.5 - dx, 7.5 - dy), (7.5 + dx, 7.5 + dy)), GOLD_L)
    p.put(p.ell(7.5, 7.5, 1.4, 1.4), WHITE)


def n_dash(p):
    dot(p, hx("24304a"))
    for y, x0 in ((5, 3), (7.5, 4.5), (10, 3)):
        p.put(p.line((x0, y), (x0 + 6, y)), MIST)
    p.put(p.ell(11, 7.5, 1.6, 1.6), WHITE)


def n_combo(p):
    dot(p, hx("3a2a40"))
    for i in range(3):
        x = 4 + i * 2.6
        p.put(p.line((x, 11), (x + 3, 4)), STEEL_L)


def n_reach(p):
    dot(p, hx("2a3a2a"))
    p.put(p.line((3, 7.5), (12, 7.5)), BONE)
    p.put(p.line((12, 7.5), (9.5, 5)) | p.line((12, 7.5), (9.5, 10)), BONE)
    p.put(p.line((3, 5), (3, 10)), STONE_LL)


def n_special(p):
    dot(p, hx("3a1e3a"))
    pts = []
    for i in range(14):
        a = i / 14 * 2 * math.pi * 1.2
        r = 1 + i * 0.32
        pts.append((7.5 + math.cos(a) * r, 7.5 + math.sin(a) * r))
    for a, b in zip(pts, pts[1:]):
        p.put(p.line(a, b), PURP_R[5])
    p.put(p.ell(7.5, 7.5, 1, 1), WHITE)


def n_kindle(p):
    dot(p, hx("4a2414"))
    flame = p.poly([(7.5, 3), (10.5, 7.5), (9.8, 10.8), (7.5, 12), (5.2, 10.8), (4.5, 7.5)])
    p.seg(flame, FLAME_R, details=[(p.ell(7.5, 10, 1.3, 1.6), 6)])


def n_heal(p):
    dot(p, hx("1e3a24"))
    cross = p.rect(6.5, 3.5, 8.5, 11.5) | p.rect(3.5, 6.5, 11.5, 8.5)
    p.seg(cross, MOSS_R)


def n_revive(p):
    dot(p, hx("2a3a1e"))
    p.put(p.line((7.5, 3), (7.5, 11)), SPRING)
    p.put(p.line((7.5, 3), (4.5, 6)) | p.line((7.5, 3), (10.5, 6)), SPRING)
    p.put(p.rect(5, 11, 10, 12), LEAF)


def n_coin(p):
    dot(p, hx("3a2e14"))
    c = p.ell(7.5, 7.5, 4, 4)
    p.seg(c, GOLD_R, details=[(p.ell(7.5, 7.5, 2, 2) & ~p.ell(7.5, 7.5, 1.2, 1.2), 3)])


def n_find(p):
    dot(p, hx("1e3040"))
    lens = p.ell(6.5, 6.5, 3.4, 3.4) & ~p.ell(6.5, 6.5, 2.2, 2.2)
    p.put(lens, STEEL_L)
    p.put(p.ell(6.5, 6.5, 2.1, 2.1), CRYS_R[4])
    p.put(p.line((9, 9), (12, 12)), WOOD_L)


def n_forge(p):
    dot(p, hx("3a2a20"))
    p.seg(p.cap((5, 12), (9, 7), 0.7), WOOD_R)
    head = p.poly([(7, 3), (12.5, 5.5), (11.5, 8), (6, 5.5)])
    p.seg(head, STEEL_R)


def n_map(p):
    dot(p, hx("2e3a24"))
    sheet = p.poly([(3.5, 4), (6.5, 3), (9, 4), (11.5, 3), (11.5, 11), (9, 12), (6.5, 11), (3.5, 12)])
    p.seg(sheet, BONE_R, details=[(p.line((6.5, 3), (6.5, 11)), 3), (p.line((9, 4), (9, 12)), 3)])
    p.put(p.px(8, 7) | p.px(7, 8), RED)


def n_aura(p):
    dot(p, hx("3a3414"))
    for r in (2.0, 4.0):
        ring = p.ell(7.5, 7.5, r + 0.7, r + 0.7) & ~p.ell(7.5, 7.5, r - 0.3, r - 0.3)
        p.put(ring, GOLD_L if r < 3 else AMBER)


def n_air(p):
    dot(p, hx("24344a"))
    wing = p.poly([(3, 10), (6, 5), (12, 3.5), (9.5, 7), (12, 7.5), (8, 10.5)])
    p.seg(wing, ICE_R)


def n_xp(p):
    dot(p, hx("2a2a3a"))
    book = p.rect(4, 4, 11, 11)
    p.seg(book, ramp(hx("3a2a5a"), hx("4a3a72"), hx("6a5a9a"), hx("9a8ac8"), MIST),
          details=[(p.line((7.5, 4), (7.5, 11)), 2)])
    p.put(p.px(9, 6) | p.px(10, 7) | p.px(9, 8), GOLD_L)


NODES = [
    ("attack", "Node: attack", n_attack),
    ("hp", "Node: health", n_hp),
    ("defence", "Node: defence", n_defence),
    ("speed", "Node: speed", n_speed),
    ("crit", "Node: critical", n_crit),
    ("dash", "Node: dash", n_dash),
    ("combo", "Node: combo", n_combo),
    ("reach", "Node: reach", n_reach),
    ("special", "Node: special", n_special),
    ("kindle", "Node: kindle", n_kindle),
    ("heal", "Node: healing", n_heal),
    ("revive", "Node: revive", n_revive),
    ("coin", "Node: coins", n_coin),
    ("find", "Node: finds", n_find),
    ("forge", "Node: forge", n_forge),
    ("map", "Node: map", n_map),
    ("aura", "Node: aura", n_aura),
    ("air", "Node: air", n_air),
    ("xp", "Node: learning", n_xp),
]

ICONS = (
    [(f"skill_{k}", n, fn) for k, n, fn in SKILLS]
    + [(f"node_{k}", n, fn) for k, n, fn in NODES]
)
