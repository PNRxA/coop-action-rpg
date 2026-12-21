"""Kit icons (16x16): ability badges, status marks, relics, the Lorestone and movement unlocks.

Appended to `ui.ICONS` at the end (existing atlas cells never move). Keys match the game data:
`ability_<id>` (+ `ability_hearthmend`), `status_<id>`, `relic_<id>` (godot/data/*.json),
`lorestone`, `unlock_wall_jump`, `unlock_double_jump`. Original designs only."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import ramp
from palette import *  # noqa: F401,F403

FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
GOLD_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
STEEL_R = ramp(STEEL_D, STEEL_D, STEEL, STEEL_L, WHITE)
STONE_R = ramp(STONE_D, STONE, STONE_L, STONE_LL, MIST)
MOSS_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
CRYS_R = ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE)
WOOD_R = ramp(WOOD_D, WOOD_D, WOOD, WOOD_L, hx("c99064"))
BARK_R = ramp(EARTH_D, hx("5a4238"), hx("8a6a50"), hx("c4a070"), CREAM)
RED_R = ramp(EMBER_D, RUST, RED, hx("ee8a6e"), CREAM)
PURP_R = ramp(NIGHT, DUSK, hx("6a4a98"), hx("9a7ac8"), MIST)
BONE_R = ramp(hx("6a5a4a"), hx("a8957a"), hx("d8c8aa"), BONE, WHITE)
ICE_R = ramp(hx("1e3a5a"), hx("3a6a9a"), hx("78b4e0"), hx("bfe4fa"), WHITE)
VENOM_R = ramp(hx("1e3a1e"), hx("3a6a2a"), hx("7ab43a"), hx("b8e070"), WHITE)

# Badge backdrops for abilities (dark rim, coloured disc).
BADGE = {
    "cinder_bolt": (hx("4a1e1e"), hx("8a3a2a")),
    "rootquake": (hx("1e2e1e"), hx("3a5a32")),
    "wisp_step": (hx("1e2a3e"), hx("3a5a7a")),
    "gyre_cut": (hx("2a2a3a"), hx("525a72")),
    "barkward": (hx("2e2218"), hx("5e4630")),
    "lantern_pulse": (hx("3a2e18"), hx("7a6230")),
    "moonhook": (hx("1e2236"), hx("3e4670")),
    "glare_lure": (hx("3a2a10"), hx("806020")),
    "quickening_chime": (hx("3a3010"), hx("7a6a20")),
    "rime_thistle": (hx("182a3a"), hx("2e5a7a")),
    "spore_veil": (hx("1a2e1a"), hx("3e6a2e")),
    "hearthmend": (hx("3a1a14"), hx("7a3a20")),
}


def badge(p, key):
    rim, disc = BADGE[key]
    outer = p.ell(7.5, 7.5, 7.4, 7.4)
    p.put(outer, INK)
    p.put(p.ell(7.5, 7.5, 6.4, 6.4), rim)
    p.put(p.ell(7.5, 7.0, 5.6, 5.4), disc)


def glow(p, mask, color, alpha=90):
    ring = R.dilate(mask) & ~mask & (p.rgba[..., 3] > 0)
    c = tuple(color[:3]) + (255,)
    base = p.rgba[ring].astype(np.int32)
    mix = (base[:, :3] * (255 - alpha) + np.array(c[:3]) * alpha) // 255
    p.rgba[ring, :3] = mix.astype(np.uint8)


# ---------------------------------------------------------------------------
# abilities
# ---------------------------------------------------------------------------

def a_cinder_bolt(p):
    badge(p, "cinder_bolt")
    trail = p.taper((3, 12), (9, 6), 0.6, 1.6)
    p.seg(trail, FLAME_R, outline=False, details=[(p.line((4, 11), (8, 7)), 6)])
    head = p.ell(10, 5.5, 2.4, 2.4)
    p.seg(head, FLAME_R, details=[(p.ell(10.5, 5, 1, 1), 6)])


def a_rootquake(p):
    badge(p, "rootquake")
    p.put(p.rect(2, 11, 13, 12), EARTH_L)
    for x, h, w in ((4.2, 6, 1.6), (7.5, 8.5, 2.0), (10.8, 6, 1.6)):
        spike = p.poly([(x - w, 11.5), (x - 0.3, 11 - h), (x + 0.4, 11 - h + 1), (x + w, 11.5)])
        p.seg(spike, BARK_R, details=[(p.line((x, 11), (x, 12 - h)), 5)])
    for x, y in ((2.5, 8), (12.5, 8), (3.5, 5), (11.5, 5)):
        p.put(p.px(x, y), LIME)


def a_wisp_step(p):
    badge(p, "wisp_step")
    for i, (x, r) in enumerate(((4, 1.0), (6.5, 1.4), (9.5, 2.1))):
        m = p.ell(x, 8, r, r)
        p.put(m, [hx("6a8aaa"), hx("a6c8e6"), WHITE][i])
    p.put(p.line((10, 5), (13, 8)) | p.line((13, 8), (10, 11)), AQUA)


def a_gyre_cut(p):
    badge(p, "gyre_cut")
    pts = []
    for i in range(18):
        a = i / 18 * 2 * math.pi * 1.4
        r = 1.5 + i * 0.25
        pts.append((7.5 + math.cos(a) * r, 7.5 + math.sin(a) * r))
    for a, b in zip(pts, pts[1:]):
        p.put(p.line(a, b), STEEL_L)
    p.put(p.line(pts[-2], pts[-1]), WHITE)
    p.put(p.ell(7.5, 7.5, 1, 1), WHITE)


def a_barkward(p):
    badge(p, "barkward")
    sh = p.poly([(4, 3.5), (11, 3.5), (11.5, 8), (7.5, 13), (3.5, 8)])
    grain = p.line((6, 4), (6, 10)) | p.line((9, 4), (9, 10))
    p.seg(sh, BARK_R, details=[(grain, 3), (p.line((4.5, 5), (10.5, 5)), 5)])
    p.put(p.px(7, 7) | p.px(8, 8), LIME)


def a_lantern_pulse(p):
    badge(p, "lantern_pulse")
    p.put(R.dilate(p.ell(7.5, 8, 5.5, 5.5)) & ~p.ell(7.5, 8, 5.5, 5.5) & p.ell(7.5, 7.5, 6.4, 6.4), CREAM)
    body = p.rect(5, 6, 10, 11)
    p.seg(body, GOLD_R, details=[(p.rect(6, 7, 9, 10), 6)])
    p.put(p.rect(6, 4, 9, 5), GOLD_D)
    p.put(p.px(7, 3) | p.px(8, 3), GOLD_L)
    p.put(p.rect(7, 8, 8, 9), AMBER)


def a_moonhook(p):
    badge(p, "moonhook")
    moon = p.ell(7.5, 7.5, 5, 5) & ~p.ell(9.5, 6.0, 4.2, 4.2)
    p.seg(moon, STEEL_R, details=[(p.ell(5, 9.5, 1.2, 1.2) & moon, 6)])
    p.put(p.px(10, 11) | p.px(11, 12), MIST)


def a_glare_lure(p):
    badge(p, "glare_lure")
    p.put(p.line((7.5, 13), (7.5, 8)), WOOD_L)
    lamp = p.ell(7.5, 6, 2.4, 2.4)
    p.seg(lamp, GOLD_R, details=[(p.ell(7.5, 6, 1.1, 1.1), 6)])
    for a in range(8):
        ang = a / 8 * 2 * math.pi
        x0, y0 = 7.5 + math.cos(ang) * 3.6, 6 + math.sin(ang) * 3.6
        x1, y1 = 7.5 + math.cos(ang) * 5.2, 6 + math.sin(ang) * 5.2
        p.put(p.line((x0, y0), (x1, y1)) & p.ell(7.5, 7.5, 6.2, 6.2), CREAM)


def a_quickening_chime(p):
    badge(p, "quickening_chime")
    bell = p.poly([(5, 11), (5.5, 6), (7.5, 3.5), (9.5, 6), (10, 11)]) | p.rect(4, 10, 11, 11)
    p.seg(bell, GOLD_R, details=[(p.line((6, 6), (6, 10)), 6)])
    p.put(p.px(7, 12) | p.px(8, 12), GOLD_L)
    p.put(p.line((1.5, 6), (3, 7)) | p.line((14, 6), (12.5, 7)), CREAM)


def a_rime_thistle(p):
    badge(p, "rime_thistle")
    for a in range(6):
        ang = a / 6 * math.pi
        dx, dy = math.cos(ang) * 4.8, math.sin(ang) * 4.8
        p.put(p.line((7.5 - dx, 7.5 - dy), (7.5 + dx, 7.5 + dy)), hx("bfe4fa"))
    p.put(p.ell(7.5, 7.5, 1.6, 1.6), WHITE)


def a_spore_veil(p):
    badge(p, "spore_veil")
    for x, y, r in ((5, 9, 2.4), (9, 8, 2.8), (7, 6, 2.0), (10.5, 10.5, 1.6)):
        p.seg(p.ell(x, y, r, r), VENOM_R, outline=False)
    for x, y in ((4, 5), (11, 4), (12, 7), (3, 11)):
        p.put(p.px(x, y), SPRING)


def a_hearthmend(p):
    badge(p, "hearthmend")
    heart = p.ell(5.6, 7, 2.4, 2.4) | p.ell(9.4, 7, 2.4, 2.4) | p.poly([(3.3, 7.8), (7.5, 12.5), (11.7, 7.8)])
    p.seg(heart, RED_R, details=[(p.ell(5, 6.5, 0.9, 0.9), 6)])
    flame = p.poly([(6.5, 4), (7.5, 1.6), (8.6, 4), (7.5, 5)])
    p.put(flame, AMBER)


# ---------------------------------------------------------------------------
# statuses (drawn small in the world: bold silhouettes)
# ---------------------------------------------------------------------------

def s_burn(p):
    f = p.poly([(4, 14), (3, 9), (6, 5), (7, 1.5), (9.5, 6), (12, 4), (13, 9), (11.5, 14)])
    p.seg(f, FLAME_R, details=[(p.ell(8, 11, 2.2, 2.4), 6)])


def s_chill(p):
    for a in range(3):
        ang = a / 3 * math.pi + 0.5
        dx, dy = math.cos(ang) * 6.5, math.sin(ang) * 6.5
        m = p.cap((8 - dx, 8 - dy), (8 + dx, 8 + dy), 0.9)
        p.seg(m, ICE_R, outline=True)
    p.put(p.ell(8, 8, 1.6, 1.6), WHITE)


def s_poison(p):
    d = p.ell(8, 10, 4.6, 4.4) | p.poly([(4.2, 9), (8, 1.5), (11.8, 9)])
    p.seg(d, VENOM_R, details=[(p.ell(6.5, 9, 1.2, 1.6), 6)])
    p.put(p.px(9, 11) | p.px(10, 12) | p.px(8, 12), hx("1e3a1e"))


def s_stagger(p):
    for cx, cy, r in ((5, 6, 2.6), (11, 5, 2.2), (8.5, 11, 2.4)):
        star = R.empty(16, 16)
        for k in range(4):
            ang = k / 4 * math.pi
            star |= p.line((cx - math.cos(ang) * r, cy - math.sin(ang) * r),
                           (cx + math.cos(ang) * r, cy + math.sin(ang) * r))
        p.seg(R.dilate(star) & p.ell(cx, cy, r + 0.6, r + 0.6), GOLD_R, outline=True)


def s_shielded(p):
    sh = p.poly([(2.5, 2.5), (13.5, 2.5), (13.5, 8), (8, 14.5), (2.5, 8)])
    p.seg(sh, BARK_R, details=[(p.line((8, 3), (8, 12)), 3), (p.line((3, 5), (13, 5)), 5)])


def s_haste(p):
    for k in range(2):
        x = 3 + k * 5
        m = p.poly([(x, 3), (x + 3, 3), (x + 7, 8), (x + 3, 13), (x, 13), (x + 4, 8)])
        p.seg(m, GOLD_R, details=[(p.line((x + 1, 4), (x + 4.5, 8)), 6)])


# ---------------------------------------------------------------------------
# relics
# ---------------------------------------------------------------------------

def r_candle(p, r=FLAME_R):
    p.seg(p.rect(5, 7, 10, 14), BONE_R, details=[(p.line((6, 8), (6, 13)), 6)])
    p.put(p.line((7.5, 5), (7.5, 7)), INK)
    p.seg(p.poly([(6, 6), (7.5, 1.5), (9, 6), (7.5, 7)]), r, outline=False)


def r_feather(p, rr=CRYS_R, flip=False):
    """A plume: soft vane around a quill, with barbs notched into it."""
    a, b = ((3, 14), (12, 2)) if not flip else ((12, 14), (3, 2))
    vane = p.ell((a[0] + b[0]) / 2 + (0.6 if not flip else -0.6), 7.5, 2.8, 6.2, rot=(-0.64 if not flip else 0.64))
    notches = R.empty(16, 16)
    for t in (0.35, 0.55, 0.75):
        x = a[0] + (b[0] - a[0]) * t
        y = a[1] + (b[1] - a[1]) * t
        side = 1 if not flip else -1
        notches |= p.line((x + side * 1, y + 1), (x + side * 3.5, y + 2.5))
    p.seg(vane & ~notches, rr, details=[(p.line(a, b), 6)])
    p.put(p.line(a, (a[0] + (b[0] - a[0]) * 0.25, a[1] + (b[1] - a[1]) * 0.25)), BONE)


def r_lantern(p, r=GOLD_R):
    p.seg(p.rect(4, 5, 11, 13), r, details=[(p.rect(5, 6, 10, 12), 6)])
    p.put(p.rect(6, 8, 9, 11), AMBER)
    p.put(p.rect(5, 3, 10, 4), GOLD_D)
    p.put(p.line((7.5, 1), (7.5, 3)), STEEL)


def r_husk(p):
    body = p.ell(8, 9, 5, 5)
    p.seg(body, BARK_R)
    for a in range(7):
        ang = a / 7 * 2 * math.pi
        x, y = 8 + math.cos(ang) * 6.5, 9 + math.sin(ang) * 6.5
        p.put(p.line((8 + math.cos(ang) * 4.5, 9 + math.sin(ang) * 4.5), (x, y)), BONE)


def r_coin_charm(p):
    p.put(p.line((8, 1), (8, 4)), STEEL_L)
    c = p.ell(8, 9.5, 5, 5)
    p.seg(c, GOLD_R, details=[(p.ell(8, 9.5, 2.6, 2.6) & ~p.ell(8, 9.5, 1.5, 1.5), 6)])
    p.put(p.px(4, 4) | p.px(12, 4) | p.px(13, 7), WHITE)


def r_bead(p, r=CRYS_R):
    p.put(p.line((1, 8), (15, 8)), STEEL_D)
    p.seg(p.ell(8, 8, 4.5, 4.5), r, details=[(p.ell(6.5, 6.5, 1.3, 1.3), 6)])


def r_sigil(p, r=RED_R, inner=MOSS_R):
    p.seg(p.ell(8, 8, 6.5, 6.5), STONE_R)
    p.seg(p.ell(8, 8, 3.8, 3.8), r, outline=False)
    p.put(p.line((8, 4), (8, 12)) | p.line((4, 8), (12, 8)), inner[5])


def r_knot(p):
    for cx in (5.5, 10.5):
        ring = p.ell(cx, 8, 4, 4) & ~p.ell(cx, 8, 2.4, 2.4)
        p.seg(ring, BARK_R, outline=True)
    p.put(p.line((7, 11), (5, 15)) | p.line((9, 11), (11, 15)), hx("c4a070"))


def r_heart(p, r=RED_R, spark=AMBER):
    h = p.ell(5.5, 6.5, 3, 3) | p.ell(10.5, 6.5, 3, 3) | p.poly([(2.6, 7.5), (8, 14), (13.4, 7.5)])
    p.seg(h, r, details=[(p.ell(5, 5.5, 1, 1), 6)])
    p.put(p.px(8, 8) | p.px(8, 9) | p.px(7, 9), spark)


def r_leaf(p, r=ICE_R):
    leaf = p.ell(8, 8, 3.4, 6.2, rot=0.7)
    p.seg(leaf, r, details=[(p.line((4, 12), (12, 4)), 6)])
    p.put(p.line((3, 13), (5, 11)), WOOD_L)


def r_drop(p, r=VENOM_R):
    d = p.ell(8, 10, 4.4, 4.4) | p.poly([(4, 9), (8, 2), (12, 9)])
    p.seg(d, r, details=[(p.ell(6.4, 9.2, 1.1, 1.5), 6)])


def r_anklet(p):
    ring = p.ell(8, 9, 6, 3.6) & ~p.ell(8, 9, 4.4, 2.2)
    p.seg(ring, GOLD_R)
    for x in (4, 8, 12):
        p.seg(p.ell(x, 13, 1.2, 1.2), CRYS_R, outline=False)
    p.put(p.line((11, 2), (14, 5)) | p.line((10, 4), (13, 7)), CREAM)


def r_bell(p):
    bell = p.poly([(4, 12), (4.5, 6), (8, 2.5), (11.5, 6), (12, 12)]) | p.rect(3, 11, 13, 12)
    p.seg(bell, STONE_R, details=[(p.line((6, 6), (6, 11)), 6)])
    p.put(p.ell(8, 13.5, 1.2, 1.2), INK)


def r_flask(p, r=FLAME_R):
    neck = p.rect(6, 2, 9, 6)
    body = p.ell(7.5, 10, 5, 4.4)
    p.seg(neck | body, ramp(hx("3a4a5a"), hx("5a7a8a"), hx("9ab8c8"), hx("d0e4ee"), WHITE))
    p.put(p.ell(7.5, 11, 3.6, 2.6) & body, ORANGE)
    p.put(p.rect(6, 1, 9, 2), WOOD)


def r_shell(p):
    s = p.ell(8, 9, 6, 5) & p.rect(0, 0, 15, 13)
    ribs = R.empty(16, 16)
    for x in (4, 6.5, 9.5, 12):
        ribs |= p.line((8, 13), (x, 5))
    p.seg(s, BARK_R, details=[(ribs, 3)])
    p.put(p.rect(6, 13, 10, 14), BARK_R[3])


def r_ember(p, r=FLAME_R):
    e = p.poly([(8, 1.5), (12.5, 8), (8, 14.5), (3.5, 8)])
    p.seg(e, r, details=[(p.poly([(8, 5), (10, 8), (8, 11), (6, 8)]), 6)])


def r_spur(p):
    p.seg(p.cap((3, 6), (11, 6), 1.2), STEEL_R)
    star = R.empty(16, 16)
    for k in range(4):
        ang = k / 4 * math.pi
        star |= p.line((11 - math.cos(ang) * 3, 10 - math.sin(ang) * 3), (11 + math.cos(ang) * 3, 10 + math.sin(ang) * 3))
    p.seg(R.dilate(star) & p.ell(11, 10, 3.5, 3.5), GOLD_R)


def r_lens(p):
    p.seg(p.ell(7, 7, 5, 5) & ~p.ell(7, 7, 3.4, 3.4), STEEL_R)
    p.put(p.ell(7, 7, 3.4, 3.4), hx("2a2040"))
    p.put(p.px(6, 5) | p.px(5, 6), PURP_R[6])
    p.seg(p.cap((10.5, 10.5), (14, 14), 1.0), WOOD_R)


def r_mantle(p):
    m = p.poly([(3, 3), (13, 3), (14, 14), (8, 12), (2, 14)])
    p.seg(m, MOSS_R, details=[(p.line((8, 3), (8, 12)), 3), (p.line((3, 4), (13, 4)), 5)])


def r_shard(p, r=PURP_R):
    s = p.poly([(8, 1), (12, 6), (10, 15), (5, 14), (4, 6)])
    p.seg(s, r, details=[(p.line((8, 2), (7, 13)), 6)])


def r_stone(p):
    s = p.poly([(3, 12), (2, 7), (5, 3), (11, 3), (14, 7), (13, 12), (8, 14)])
    p.seg(s, STONE_R, details=[(p.line((5, 6), (10, 11)), 2), (p.line((4, 5), (8, 4)), 6)])


def r_fuse(p):
    p.seg(p.ell(7, 10, 4.6, 4.6), STONE_R, details=[(p.ell(5.5, 8.5, 1.2, 1.2), 6)])
    p.put(p.line((10, 6), (13, 3)), WOOD_L)
    p.put(p.ell(13.5, 2.5, 1.4, 1.4), AMBER)
    p.put(p.px(14, 1), WHITE)


def r_locket(p):
    p.put(p.line((8, 1), (5, 4)) | p.line((8, 1), (11, 4)), GOLD_L)
    l = p.ell(8, 9.5, 4.8, 5.2)
    p.seg(l, GOLD_R, details=[(p.line((8, 5), (8, 14)), 3)])
    p.put(p.ell(8, 9.5, 1.5, 1.5), RED)


def r_moth(p):
    wings = p.ell(5, 7, 3.8, 3.4) | p.ell(11, 7, 3.8, 3.4) | p.ell(5.5, 11.5, 2.6, 2.2) | p.ell(10.5, 11.5, 2.6, 2.2)
    p.seg(wings, ramp(hx("5a3a1e"), hx("9a5a2a"), ORANGE, AMBER, CREAM),
          details=[(p.ell(5, 7, 1.2, 1.2) | p.ell(11, 7, 1.2, 1.2), 6)])
    p.seg(p.cap((8, 4), (8, 13), 1.0), BARK_R)


RELICS = {
    "ember_wick": ("Ember Wick", r_candle),
    "gale_plume": ("Gale Plume", lambda p: r_feather(p, CRYS_R)),
    "brimming_lantern": ("Brimming Lantern", r_lantern),
    "thornbark_husk": ("Thornbark Husk", r_husk),
    "magpie_charm": ("Magpie Charm", r_coin_charm),
    "stillwater_bead": ("Stillwater Bead", r_bead),
    "bloodmoss_sigil": ("Bloodmoss Sigil", r_sigil),
    "skyborn_feather": ("Skyborn Feather", lambda p: r_feather(p, ramp(hx("3a3a5a"), hx("6a6a9a"), MIST, BONE, WHITE), True)),
    "kinship_knot": ("Kinship Knot", r_knot),
    "cinder_heart": ("Cinder Heart", r_heart),
    "frostmoss_charm": ("Frostmoss Charm", r_leaf),
    "venom_gland": ("Venom Gland", r_drop),
    "quickstep_anklet": ("Quickstep Anklet", r_anklet),
    "hollow_bell": ("Hollow Bell", r_bell),
    "kindle_flask": ("Kindle Flask", r_flask),
    "warden_shell": ("Warden Shell", r_shell),
    "lastlight_ember": ("Lastlight Ember", lambda p: r_ember(p, RED_R)),
    "pogo_spur": ("Pogo Spur", r_spur),
    "gloom_lens": ("Gloom Lens", r_lens),
    "moss_mantle": ("Moss Mantle", r_mantle),
    "echo_shard": ("Echo Shard", r_shard),
    "rampart_stone": ("Rampart Stone", r_stone),
    "wildfire_fuse": ("Wildfire Fuse", r_fuse),
    "second_wind_locket": ("Second Wind Locket", r_locket),
    "hearth_moth": ("Hearth Moth", r_moth),
}


def i_lorestone(p):
    s = p.poly([(3, 14), (2, 6), (6, 2), (11, 2), (14, 6), (13, 14)])
    p.seg(s, STONE_R)
    rune = p.line((6, 5), (6, 11)) | p.line((6, 8), (10, 5)) | p.line((6, 8), (10, 11))
    p.put(rune, AMBER)
    glow(p, rune, AMBER, 120)


def i_claws(p):
    for k in range(3):
        x = 4 + k * 3.5
        claw = p.taper((x, 13), (x + 2.5, 3), 1.3, 0.4)
        p.seg(claw, STEEL_R)
    p.seg(p.rect(2, 11, 13, 14), MOSS_R)


def i_plume(p):
    r_feather(p, ramp(hx("1e3a4a"), TEAL, CYAN, AQUA, WHITE))
    for y in (11, 13):
        p.put(p.line((9, y), (14, y - 1)), WHITE)


ABILITIES = [
    ("cinder_bolt", "Cinder Bolt", a_cinder_bolt),
    ("rootquake", "Rootquake", a_rootquake),
    ("wisp_step", "Wisp Step", a_wisp_step),
    ("gyre_cut", "Gyre Cut", a_gyre_cut),
    ("barkward", "Barkward", a_barkward),
    ("lantern_pulse", "Lantern Pulse", a_lantern_pulse),
    ("moonhook", "Moonhook", a_moonhook),
    ("glare_lure", "Glare Lure", a_glare_lure),
    ("quickening_chime", "Quickening Chime", a_quickening_chime),
    ("rime_thistle", "Rime Thistle", a_rime_thistle),
    ("spore_veil", "Spore Veil", a_spore_veil),
    ("hearthmend", "Hearthmend", a_hearthmend),
]

STATUSES = [
    ("burn", "Burn", s_burn),
    ("chill", "Chill", s_chill),
    ("poison", "Poison", s_poison),
    ("stagger", "Stagger", s_stagger),
    ("shielded", "Shielded", s_shielded),
    ("haste", "Haste", s_haste),
]

ICONS = (
    [(f"ability_{k}", n, fn) for k, n, fn in ABILITIES]
    + [(f"status_{k}", n, fn) for k, n, fn in STATUSES]
    + [(f"relic_{k}", n, fn) for k, (n, fn) in RELICS.items()]
    + [("lorestone", "Lorestone", i_lorestone),
       ("unlock_wall_jump", "Mossgrip Claws", i_claws),
       ("unlock_double_jump", "Updraft Plume", i_plume)]
)
