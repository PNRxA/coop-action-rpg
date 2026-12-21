"""Galewell item, relic and ability icons (16x16), appended to `ui.ICONS` at the very end
(existing atlas cells never move). Keys match the game data: materials (`mat_*` from
`items.rs icon_hint`, `professions.json` icons), `relic_<id>`, `ability_<id>`."""
from __future__ import annotations

import math

from painter import ramp
from palette import *  # noqa: F401,F403
import kit_art as K
import raster as R
import prof_art as P

PALE_R = ramp(hx("3a3c4a"), hx("6a6c78"), hx("9a9aa2"), hx("cfd0d0"), hx("f2f0ea"))
FEATHER_R = ramp(hx("23283a"), hx("3c4a60"), hx("6a8298"), hx("a8c4d0"), hx("e6f4f4"))
ROSE_R = ramp(hx("4a2433"), hx("8a3c52"), hx("c06478"), hx("e8a0ae"), hx("ffd8dc"))
TEALR = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
ROPE_R = ramp(hx("2e2a2c"), hx("5e5652"), hx("8e8276"), hx("bcae9c"), hx("e8dcc8"))
THISTLE_R = ramp(hx("3a4a48"), hx("6a8a84"), hx("a0c0b8"), hx("d0e8e0"), WHITE)
SKY_R = ramp(hx("1a2a36"), hx("2a4a5e"), hx("5a8aa0"), hx("a8d8e0"), WHITE)
GALEGLASS_R = ramp(hx("2a4a5a"), hx("5a8aa0"), hx("a8d8e0"), hx("e0f8fa"), WHITE)

for k, v in {"gale_lance": (hx("182a34"), hx("2e5a6a")), "sough_vortex": (hx("1a2230"), hx("3a4a66")),
             "updraft_whirl": (hx("1e2a2e"), hx("3e6a6a"))}.items():
    K.BADGE[k] = v


def i_galefeather(p):
    K.r_feather(p, FEATHER_R)
    p.put(p.px(7, 6) | p.px(9, 9), AQUA)


def i_reel_line(p):
    coil = p.ell(7.5, 8.5, 5.5, 4.5) & ~p.ell(7.5, 8.5, 3, 2.2)
    p.seg(coil, ROSE_R)
    p.seg(p.taper((12, 11), (14, 6), 0.9, 0.5), ramp(STEEL_D, STEEL, STEEL_L, WHITE))


def i_ward_shard(p):
    sh = p.poly([(3, 12), (6, 3), (12, 4), (13, 11), (8, 14)])
    p.seg(sh, PALE_R)
    for k in range(5):
        a = k * 0.9
        p.put(p.px(8 + math.cos(a) * (1 + k * 0.6), 8 + math.sin(a) * (1 + k * 0.6)), AQUA)


def i_hush_reed(p):
    p.seg(p.taper((3, 13), (12, 3), 1.4, 1.0), PALE_R)
    for t in (0.35, 0.55, 0.75):
        p.put(p.px(3 + 9 * t, 13 - 10 * t), INK)
    p.put(p.px(13, 2) | p.px(14, 4), AQUA)


def i_sough_pearl(p):
    p.seg(p.ell(7.5, 8, 5, 5), ramp(hx("2a3e4a"), hx("5a8a9a"), hx("a8d8e0"), hx("e8fbfa"), WHITE))
    p.put(p.ell(6, 6.5, 1.4, 1.2), WHITE)
    p.put(p.px(9, 10) | p.px(10, 9), AMBER)


BRASS_R = ramp(hx("4a3418"), hx("8a6228"), hx("c49a3d"), hx("e8c870"), CREAM)


def r_quill(p):
    """Stormcrest Quill: a crest of three swept feathers fanned from a brass clasp, rose tips."""
    for k, (tip, r) in enumerate((((3, 2), 1.6), ((8, 1), 1.9), ((13, 3), 1.6))):
        base = (7.5, 12.5)
        vane = p.taper(base, tip, 1.0, r)
        p.seg(vane, FEATHER_R if k != 1 else ramp(hx("23283a"), hx("4a5a7a"), hx("a8c4d0"), WHITE, WHITE),
              details=[(p.line(base, tip), 6)])
        p.put(p.ell(tip[0], tip[1] + 1, 0.9, 0.9) & vane, ROSE_R[4])
    p.seg(p.ell(7.5, 12.5, 2.6, 1.8), BRASS_R)
    p.put(p.px(7, 12), CREAM)
    p.put(p.line((1, 9), (4, 8)) | p.line((11, 8), (14, 9)), AQUA)


def r_gill(p):
    """Soughing Gill: a crescent comb of gill slats in a bone frame, breathing teal light."""
    frame = p.ell(8, 8.5, 6.5, 6.0) & ~p.ell(9.5, 8.5, 4.5, 4.6)
    p.seg(frame, PALE_R)
    for k in range(5):
        a = math.pi * (0.62 + k * 0.19)
        x0, y0 = 8 + math.cos(a) * 2.2, 8.5 + math.sin(a) * 2.2
        x1, y1 = 8 + math.cos(a) * 5.6, 8.5 + math.sin(a) * 5.4
        p.put(p.line((x0 + 2, y0), (x1, y1)), AQUA if k % 2 == 0 else CYAN)
    p.put(p.ell(10.5, 8.5, 1.6, 2.2), TEAL)
    p.put(p.px(11, 7), WHITE)


def r_glass_lens(p):
    """Galeglass Lens: a hexagonal wind-glass pane bound in rope, a gust streaking through."""
    hexa = [(7.5 + 6 * math.cos(a), 7.5 + 6 * math.sin(a)) for a in (math.pi / 6 + k * math.pi / 3 for k in range(6))]
    pane = p.poly(hexa)
    p.seg(pane, GALEGLASS_R, details=[(pane & ~R.erode(pane), 3)])
    for y in (5, 8, 11):
        p.put(p.line((3, y), (12, y - 2)) & R.erode(pane), WHITE if y == 8 else GALEGLASS_R[5])
    p.seg(p.ell(7.5, 14, 2.2, 1.1), ROPE_R)
    p.put(p.line((5, 14), (10, 14)), ROSE_R[3])


def r_cairn(p):
    """Cairn Heart: three balanced ward stones, a teal heart-glyph carved in the middle one."""
    for (x, y, rx, ry) in ((7.5, 12.5, 5.5, 2.2), (7.2, 8.4, 4.4, 2.3), (8, 4.6, 3.0, 1.9)):
        p.seg(p.ell(x, y, rx, ry), PALE_R)
    heart = p.ell(6.4, 8.0, 1.1, 1.0) | p.ell(8.2, 8.0, 1.1, 1.0) | p.poly([(5.3, 8.3), (9.3, 8.3), (7.3, 10.2)])
    p.put(heart, AQUA)
    p.put(p.px(6, 7), WHITE)
    p.put(p.line((1, 2), (3, 4)) | p.line((14, 2), (12, 4)), CYAN)


def r_talon(p):
    """Shrike Talon: one great hooked claw, its root bound in rose prayer-cloth."""
    claw = p.taper((5, 13), (8, 5), 2.4, 1.6) | p.taper((8, 5), (12, 2), 1.6, 0.9) | p.taper((12, 2), (14, 5), 0.9, 0.4)
    p.seg(claw, PALE_R, details=[(p.line((7, 10), (10, 4)), 6)])
    wrap = p.rect(2, 11, 9, 14) & p.taper((5, 14), (6, 10), 3.0, 2.6)
    p.seg(wrap, ROSE_R)
    p.put(p.line((3, 12), (8, 12)), ROSE_R[2])
    p.put(p.line((2, 14), (1, 15)) | p.line((8, 14), (9, 15)), ROSE_R[4])


def r_knot(p):
    """Lantern-Line Knot: a small brass lantern hanging from a knotted procession line."""
    p.put(p.line((0, 2), (15, 4)), ROPE_R[4])
    p.seg(p.ell(7.5, 3, 1.6, 1.4) & ~p.ell(7.5, 3, 0.5, 0.5), ROSE_R)
    p.put(p.line((7.5, 4), (7.5, 6)), ROPE_R[3])
    body = p.rect(5, 7, 10, 13)
    p.seg(body, BRASS_R)
    p.put(p.rect(6, 8, 9, 12), AMBER)
    p.put(p.line((7.5, 8), (7.5, 11)), CREAM)
    p.seg(p.poly([(4.5, 7), (7.5, 5.5), (10.5, 7)]), BRASS_R)
    p.put(p.line((5, 14), (10, 14)), BRASS_R[3])


def a_gale_lance(p):
    K.badge(p, "gale_lance")
    p.seg(p.taper((3, 12), (12, 3), 0.8, 1.4), TEALR, details=[(p.line((5, 10), (11, 4)), 6)])
    for k in range(3):
        p.put(p.line((2 + k * 2, 8 + k * 2), (4 + k * 2, 8 + k * 2)), WHITE)


def a_sough_vortex(p):
    """A funnel of wind narrowing to the ground, a small wind-ray riding its rim."""
    K.badge(p, "sough_vortex")
    for k in range(5):
        y = 3.5 + k * 2.2
        rx = 5.2 - k * 0.95
        ring = p.ell(7.5 + (k % 2) * 0.6, y, rx, 0.9) & ~p.ell(7.5 + (k % 2) * 0.6, y - 0.4, rx - 0.9, 0.5)
        p.put(ring, AQUA if k % 2 == 0 else WHITE)
    ray = p.poly([(9, 2), (12.5, 1), (13.5, 2.6), (11, 3.4)])
    p.put(ray, ROSE_R[4])
    p.put(p.px(13, 2), INK)
    p.put(p.line((7, 12.5), (8, 13.5)), WHITE)


def a_updraft_whirl(p):
    K.badge(p, "updraft_whirl")
    for k in range(4):
        y = 11 - k * 2.5
        p.put(p.ell(7.5, y, 4 - k * 0.5, 1.0) & ~p.ell(7.5, y, 3 - k * 0.5, 0.3), WHITE if k % 2 else AQUA)
    p.put(p.line((7, 3), (9, 1)), WHITE)


ICONS = [
    ("mat_galefeather", "Galefeather", i_galefeather),
    ("mat_reel_line", "Reel Line", i_reel_line),
    ("mat_ward_shard", "Ward Shard", i_ward_shard),
    ("mat_hush_reed", "Hush Reed", i_hush_reed),
    ("mat_sough_pearl", "Sough Pearl", i_sough_pearl),
    ("mat_galeglass", "Galeglass", P.ore(PALE_R, GALEGLASS_R, crystal=True)),
    ("herb_windthistle", "Windthistle", P.herb(THISTLE_R, WHITE, shape="bloom")),
    ("fish_skyskate", "Skyskate", P.fish(SKY_R, ROSE_R, AQUA)),
    ("mat_chime_brass", "Chime Brass", P.bar(P.BRASS_R)),
    ("bar_galeglass", "Galeglass Bar", P.bar(GALEGLASS_R)),
    ("meal_skyskate", "Skyskate Fillet", P.skewer(SKY_R)),
    ("bomb_gust", "Gust Flask", P.bomb(GALEGLASS_R, WHITE)),
    ("relic_stormcrest_quill", "Stormcrest Quill", r_quill),
    ("relic_soughing_gill", "Soughing Gill", r_gill),
    ("relic_galeglass_lens", "Galeglass Lens", r_glass_lens),
    ("relic_cairn_heart", "Cairn Heart", r_cairn),
    ("relic_shrike_talon", "Shrike Talon", r_talon),
    ("relic_lantern_line_knot", "Lantern-Line Knot", r_knot),
    ("ability_gale_lance", "Gale Lance", a_gale_lance),
    ("ability_sough_vortex", "Sough Vortex", a_sough_vortex),
    ("ability_updraft_whirl", "Updraft Whirl", a_updraft_whirl),
]


# --- Galeborn gear (forge tier 3): galeglass blades, chime-brass fittings, rose prayer-cloth ---

def _ribbon(p, at, n=4):
    x, y = at
    for i in range(n):
        p.put(p.px(x - i, y + i // 2 + (i % 2)), ROSE_R[4] if i % 2 else ROSE_R[5])


def g_shortblade(p):
    p.seg(p.taper((6, 10), (13, 3), 1.4, 0.7), GALEGLASS_R, details=[(p.line((7, 9), (12, 4)), 6)])
    p.seg(p.cap((4, 8), (8, 12), 0.8), BRASS_R)
    p.seg(p.cap((3, 13), (5, 11), 0.8), ROPE_R)
    _ribbon(p, (3, 13))


def g_longblade(p):
    p.seg(p.taper((5, 11), (14, 1), 1.5, 0.6), GALEGLASS_R, details=[(p.line((6, 10), (13, 2)), 6)])
    for t in (0.35, 0.6):   # wind notches through the blade
        x, y = 5 + 9 * t, 11 - 10 * t
        p.put(p.px(x, y), SKY_R[3])
    p.seg(p.cap((2.5, 8.5), (7.5, 13.5), 0.8), BRASS_R)
    p.seg(p.cap((2.5, 13.5), (4.5, 11.5), 0.8), ROPE_R)
    _ribbon(p, (2, 14), 3)


def g_maul(p):
    p.seg(p.cap((2.5, 13.5), (9.5, 6.5), 0.9), BRASS_R)
    head = p.poly([(7, 1.5), (14, 8), (11, 11.5), (4, 4.5)])
    p.seg(head, GALEGLASS_R, details=[(p.line((6, 5), (11, 10)), 3)])
    p.put(p.line((8, 3), (12, 7)), WHITE)
    _ribbon(p, (4, 12))


def g_pike(p):
    p.seg(p.cap((1.5, 14.5), (10, 6), 0.7), BRASS_R)
    p.seg(p.poly([(9, 7.5), (14.5, 1.5), (12.5, 8.5)]), GALEGLASS_R)
    p.put(p.line((10, 6.5), (13.5, 2.5)), WHITE)
    p.seg(p.ell(9.5, 7.2, 1.3, 1.3), ROSE_R)
    _ribbon(p, (8, 9), 5)


def g_dagger(p):
    p.seg(p.taper((7, 9), (12, 3), 1.6, 0.5), GALEGLASS_R, details=[(p.line((8, 8), (11, 4)), 6)])
    p.seg(p.cap((5, 8), (8, 11), 0.8), BRASS_R)
    p.seg(p.cap((4, 12), (6, 10), 0.9), ROPE_R)
    p.put(p.line((1, 6), (5, 4)) | p.line((2, 9), (5, 8)), AQUA)


def g_hatchet(p):
    p.seg(p.cap((3, 14), (10, 3), 0.9), BRASS_R)
    blade = p.poly([(8, 2), (14, 3.5), (13.5, 9), (9.5, 7)])
    p.seg(blade, GALEGLASS_R, details=[(p.line((13, 4), (13, 8)), 6)])
    _ribbon(p, (5, 11))


def g_staff(p):
    p.seg(p.cap((2.5, 14.5), (11, 4.5), 0.8), ROPE_R)
    ring = p.ell(12, 3.5, 2.8, 2.8) & ~p.ell(12, 3.5, 1.3, 1.3)
    p.seg(ring, BRASS_R)
    p.put(p.ell(12, 3.5, 1.2, 1.2), AQUA)
    for k in range(3):   # chime tubes hanging off the ring
        p.put(p.line((9.5 + k * 2, 6.5), (9.5 + k * 2, 8.5 + k)), GALEGLASS_R[5])


def g_scythe(p):
    p.seg(p.cap((3, 14.5), (8, 2), 0.8), BRASS_R)
    blade = p.ell(10, 4.5, 5.5, 3.2) & ~p.ell(10.5, 6.3, 4.6, 2.6) & p.rect(6, 0, 16, 8)
    p.seg(blade, GALEGLASS_R)
    p.put(p.line((7, 2), (14, 3)), WHITE)
    _ribbon(p, (6, 9))


def g_hood(p):
    hood = p.ell(8, 8, 6, 6) & p.rect(0, 1, 16, 13)
    p.seg(hood, ramp(hx("2a3440"), hx("4a5a6a"), hx("7a909a"), hx("b8c8c8"), WHITE))
    p.put(p.ell(8.5, 9, 3.2, 3.4), NIGHT)
    p.put(p.line((3, 12), (13, 12)), BRASS_R[4])
    p.put(p.px(6, 9) | p.px(10, 9), AQUA)
    _ribbon(p, (3, 12), 4)


def g_coat(p):
    body = p.poly([(4, 2), (12, 2), (14, 14), (2, 14)])
    p.seg(body, ramp(hx("2a3440"), hx("4a5a6a"), hx("7a909a"), hx("b8c8c8"), WHITE))
    for y in (5, 8, 11):   # quilting
        p.put(p.line((4, y), (12, y)) & body, hx("4a5a6a"))
    p.put(p.line((8, 2), (8, 14)), BRASS_R[3])
    p.seg(p.poly([(4, 2), (8, 6), (12, 2)]), ROSE_R)


def g_leggings(p):
    legs = p.poly([(4, 2), (12, 2), (13, 14), (9, 14), (8, 7), (7, 14), (3, 14)])
    p.seg(legs, ramp(hx("2a3440"), hx("4a5a6a"), hx("7a909a"), hx("b8c8c8"), WHITE))
    p.put(p.line((4, 3), (12, 3)), BRASS_R[4])
    p.put(p.line((3, 11), (7, 11)) | p.line((9, 11), (13, 11)), ROSE_R[4])


def g_streamer(p):
    for k in range(3):
        pts = [(3 + k * 4 + i * 0.6, 2 + i * 1.3 + math.sin(i * 0.9 + k) * 0.8) for i in range(10)]
        for a, b in zip(pts, pts[1:]):
            p.put(p.cap(a, b, 0.9), ROSE_R[5 if k != 1 else 4])
    p.seg(p.cap((2, 2), (14, 2), 0.9), BRASS_R)
    p.put(p.line((1, 6), (2, 8)) | p.line((14, 9), (15, 11)), AQUA)


# Appended after the round-4 icons (atlas cells never move): the Galeborn gear's own icons.
ICONS += [
    ("gear_galeborn_shortblade", "Galeborn Shortblade", g_shortblade),
    ("gear_galeborn_longblade", "Galeborn Longblade", g_longblade),
    ("gear_galeborn_maul", "Galeborn Maul", g_maul),
    ("gear_galeborn_pike", "Galeborn Pike", g_pike),
    ("gear_galeborn_dagger", "Galeborn Dagger", g_dagger),
    ("gear_galeborn_hatchet", "Galeborn Hatchet", g_hatchet),
    ("gear_galeborn_staff", "Galeborn Staff", g_staff),
    ("gear_galeborn_scythe", "Galeborn Scythe", g_scythe),
    ("gear_galeborn_hood", "Galeborn Hood", g_hood),
    ("gear_galeborn_coat", "Galeborn Coat", g_coat),
    ("gear_galeborn_leggings", "Galeborn Leggings", g_leggings),
    ("gear_galeborn_streamer", "Galeborn Streamer", g_streamer),
]
