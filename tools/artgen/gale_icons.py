"""Galewell item, relic and ability icons (16x16), appended to `ui.ICONS` at the very end
(existing atlas cells never move). Keys match the game data: materials (`mat_*` from
`items.rs icon_hint`, `professions.json` icons), `relic_<id>`, `ability_<id>`."""
from __future__ import annotations

import math

from painter import ramp
from palette import *  # noqa: F401,F403
import kit_art as K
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


def r_quill(p):
    K.r_feather(p, ramp(hx("23283a"), hx("4a5a7a"), hx("a8c4d0"), WHITE, WHITE))
    for x, y in ((12, 3), (13, 6)):
        p.put(p.px(x, y), AQUA)


def r_gill(p):
    for k in range(4):
        y = 4 + k * 3
        p.seg(p.ell(7.5, y, 5 - abs(k - 1.5), 1.1), SKY_R)
        p.put(p.line((4, y), (11, y)), AQUA if k % 2 else TEAL)


def r_glass_lens(p):
    ring = p.ell(7.5, 7.5, 6, 6) & ~p.ell(7.5, 7.5, 4.2, 4.2)
    p.seg(ring, ROPE_R)
    p.seg(p.ell(7.5, 7.5, 4.2, 4.2), GALEGLASS_R, outline=False)
    p.put(p.line((5, 6), (9, 6)), WHITE)


def r_cairn(p):
    for (x, y, rx, ry) in ((7.5, 12, 5, 2.4), (7, 8, 4, 2.2), (8, 4.5, 3, 2)):
        p.seg(p.ell(x, y, rx, ry), PALE_R)
    p.put(p.ell(7.5, 8, 1.2, 1.0), RED)


def r_talon(p):
    for k in range(3):
        a = (2 + k * 3, 13)
        b = (5 + k * 3, 4 + k)
        p.seg(p.taper(a, b, 1.3, 0.4), PALE_R)
    p.put(p.line((2, 14), (13, 14)), ROSE_R[4])


def r_knot(p):
    p.seg(p.ell(5.5, 7, 3, 3) & ~p.ell(5.5, 7, 1.4, 1.4), ROSE_R)
    p.seg(p.ell(9.5, 9, 3, 3) & ~p.ell(9.5, 9, 1.4, 1.4), ROPE_R)
    p.put(p.ell(12.5, 3.5, 1.4, 1.4), AQUA)


def a_gale_lance(p):
    K.badge(p, "gale_lance")
    p.seg(p.taper((3, 12), (12, 3), 0.8, 1.4), TEALR, details=[(p.line((5, 10), (11, 4)), 6)])
    for k in range(3):
        p.put(p.line((2 + k * 2, 8 + k * 2), (4 + k * 2, 8 + k * 2)), WHITE)


def a_sough_vortex(p):
    K.badge(p, "sough_vortex")
    pts = []
    for i in range(22):
        a = i / 22 * 2 * math.pi * 1.6
        r = 5.5 - i * 0.2
        pts.append((7.5 + math.cos(a) * r, 7.5 + math.sin(a) * r * 0.7))
    for a, b in zip(pts, pts[1:]):
        p.put(p.line(a, b), AQUA)
    p.put(p.ell(7.5, 7.5, 1, 1), WHITE)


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
