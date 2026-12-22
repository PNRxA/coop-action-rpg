"""The Slackwater (act 5): props (water surface and bubbles, tide gauge, tide bell, drowned
lights, the lantern-boat, harbour lamp, wreck ribs, mooring post, diving bell, net rack, lock
wheel) and the parallax backgrounds (far / mid / near, 640-periodic).

The Slackwater reads apart from the other biomes by hue pairing: wine-red coral rock crusted
with cream salt against a green-black sunless sea, lit only by *drowned lights* (pale lime-gold).
Appended to `props.PROPS` and to the backgrounds' layer list (new keys only). The tileset itself
is in `tide_tiles.py`.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from lighting_art import BAYER4
from painter import Painter, ramp
from palette import hx, WHITE
from tide_tiles import (BRASS_R, CLAY_R, CORAL_R, GLASS_R, KELP_R, LIGHT_R, OUT, ROPE_R, SALT_R, TAR_R, VERD_R)
from world2_art import BH, BW, _periodic, _vgrad, _wrap_poly, _wrap_rect

FOAM = hx("dff5d8")
WATER_D, WATER_M, WATER_L = hx("0e2f2a"), hx("2f6e5c"), hx("5aa78a")


def _alpha(c, a):
    return (c[0], c[1], c[2], a)


def _empty(p):
    return p.rgba[..., 3] == 0


def _halo(p, cx, cy, r, a=44):
    """Two flat rings of lime glow behind a light (only on empty pixels)."""
    e = _empty(p)
    outer = p.ell(cx, cy, r, r)
    inner = p.ell(cx, cy, r * 0.68, r * 0.68)
    p.put(outer & ~inner & e, _alpha(LIGHT_R[4], a // 2))
    p.put(inner & e, _alpha(LIGHT_R[5], a))


def _flame(p, cx, cy, f, s=1.0):
    """A small drowned flame: a drop of light that leans and gutters."""
    ln = [0.0, 0.6, 0.2, -0.5][f % 4] * s
    p.put(p.ell(cx, cy, 2.0 * s, 1.8 * s) | p.poly([(cx - 1.7 * s, cy), (cx + ln, cy - 4.2 * s), (cx + 1.7 * s, cy)]),
          LIGHT_R[4])
    p.put(p.ell(cx, cy + 0.2, 1.2 * s, 1.2 * s) | p.poly([(cx - 0.9 * s, cy), (cx + ln, cy - 2.6 * s), (cx + 0.9 * s, cy)]),
          LIGHT_R[5])
    p.put(p.px(cx, cy), WHITE)


def _barnacles(p, spots):
    """Little salt-white cones with a dark mouth, on drawn pixels only."""
    on = ~_empty(p)
    for x, y in spots:
        p.put((p.px(x - 1, y) | p.px(x + 1, y) | p.px(x, y - 1)) & on, SALT_R[5])
        p.put((p.px(x - 1, y + 1) | p.px(x + 1, y + 1)) & on, SALT_R[3])
        p.put(p.px(x, y) & on, SALT_R[2])


# ---------------------------------------------------------------------------
# Water
# ---------------------------------------------------------------------------

def water_surface(f=0, n=6):
    """One 16-px run of the water line (seamless in x, loops in time): foam crest, a bright lip
    and the lit top of the body, which it hands over to a flat translucent fill below."""
    p = Painter(16, 8)
    t = 2 * math.pi * f / n
    for x in range(16):
        u = 2 * math.pi * x / 16
        h = math.sin(u - t) + 0.45 * math.sin(2 * u + t)
        y = 2 - int(round(h * 0.85))
        crest = h > -0.55
        for yy in range(y, 8):
            d = yy - y
            if d == 0:
                c = _alpha(FOAM, 255) if crest else _alpha(hx("b4e4c0"), 235)
            elif d == 1:
                c = _alpha(FOAM, 220) if h > 0.75 else _alpha(WATER_L, 190)
            elif d <= 3:
                c = _alpha(WATER_M, 165)
            else:
                c = _alpha(hx("1f5246"), 140)
            p.rgba[yy, x] = c
    # a glint slides along under the crest, a fleck of foam trails it
    g = (f * 16 // n + 5) % 16
    p.rgba[5, g] = _alpha(WATER_L, 165)
    p.rgba[5, (g + 1) % 16] = _alpha(WATER_L, 165)
    p.rgba[6, (g + 9) % 16] = _alpha(WATER_M, 165)
    return p.rgba


def water_bubble(f=0):
    p = Painter(8, 8)
    if f == 3:              # pops: a broken ring of drops
        for x, y in ((3, 1), (6, 3), (1, 4), (4, 6)):
            p.put(p.px(x, y), FOAM)
        return p.rgba
    r = (1.2, 1.9, 2.6)[f]
    cx, cy = 4 + (0, 0.4, 0)[f], 4
    ring = p.ell(cx, cy, r, r)
    p.put(ring, _alpha(hx("9ad8b4"), 255))
    p.put(p.ell(cx, cy, r - 0.9, r - 0.9), _alpha(WATER_M, 130))
    p.put(p.px(cx - r * 0.5, cy - r * 0.55), WHITE)
    return p.rgba


# ---------------------------------------------------------------------------
# Tide furniture
# ---------------------------------------------------------------------------

def tide_gauge(state="low", f=0):
    """A tarred post with brass height marks and a glass sight-tube: the drowned light in the
    tube stands at the foot (low), climbs while the bell rings (turning) or stands at the top
    (high). The cap lamp is dark, blinks, or burns."""
    p = Painter(16, 64)
    p.seg(p.rect(3, 12, 11, 62), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.line((10, 14), (10, 62)), TAR_R[5])
    # foot, crusted with salt
    p.seg(p.poly([(1, 63.9), (2.5, 57), (12.5, 57), (14.4, 63.9)]), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(2, 57, 12, 57), SALT_R[5])
    p.put(p.px(4, 58) | p.px(8, 58) | p.px(9, 59) | p.px(11, 58), SALT_R[4])
    _barnacles(p, ((4, 61), (10, 61)))
    # sight-tube
    p.put(p.rect(4, 15, 6, 55), OUT)
    p.put(p.rect(5, 16, 5, 54), GLASS_R[3])
    # brass marks: long every 16 px (a tile), short between
    for i, y in enumerate(range(16, 56, 4)):
        if i % 4 == 3:
            p.put(p.rect(8, y, 12, y), BRASS_R[5])
            p.put(p.rect(8, y + 1, 12, y + 1), BRASS_R[3])
        elif i % 2 == 1:
            p.put(p.rect(8, y, 10, y), BRASS_R[4])
        else:
            p.put(p.rect(8, y, 9, y), BRASS_R[3])
    level = {"low": 50 - (f % 2), "high": 17 + (f % 2)}.get(state, 50 - f * 5)
    p.put(p.rect(5, level + 2, 5, 54), LIGHT_R[3])
    p.put(p.rect(4, level, 6, level + 1), LIGHT_R[6])
    p.put(p.px(5, level + 2), LIGHT_R[5])
    # cap: a brass hood over a small lamp
    lit = state == "high" or (state == "turning" and f % 2 == 0)
    p.seg(p.rect(4, 6, 10, 11), BRASS_R, top=0, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(5, 7, 9, 10), LIGHT_R[4] if lit else GLASS_R[3])
    p.put(p.rect(6, 8, 8, 9), LIGHT_R[6] if lit else GLASS_R[4])
    p.seg(p.poly([(2, 6), (5, 2.6), (10, 2.6), (13, 6)]), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.px(7, 1), BRASS_R[5])
    if lit:
        _halo(p, 7.5, 8.5, 7.4, 52)
    return p.rgba


def tide_bell(f=None):
    """A brass bell on a bracket post; `ring`: the bell swings and the clapper flies."""
    p = Painter(16, 32)
    p.seg(p.rect(1, 4, 3, 31), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(1, 29, 3, 31), CORAL_R[3])
    p.put(p.px(1, 28) | p.px(2, 28) | p.px(3, 29), SALT_R[5])
    p.seg(p.rect(1, 3, 13, 4), TAR_R, top=1, bottom=1, back=0, outline_color=OUT)
    p.put(p.line((4, 8), (7, 5)), TAR_R[4])
    p.put(p.px(2, 3) | p.px(13, 3), BRASS_R[5])
    ang = 0.0 if f is None else (0.42, 0.18, -0.3, -0.42, -0.12, 0.3)[f % 6]
    px_, py = 9.5, 5.5
    c, s = math.cos(ang), math.sin(ang)

    def at(x, y):
        return (px_ + x * c - y * s, py + x * s + y * c)
    p.put(p.line((9, 5), at(0, 2)), BRASS_R[3])
    clap = at((0 if f is None else -3.4 * s), 12.2)
    p.seg(p.ell(clap[0], clap[1], 1.2, 1.2), VERD_R, top=1, bottom=0, back=0, outline_color=OUT)
    bell = p.poly([at(-1.6, 1.4), at(1.6, 1.4), at(2.7, 4), at(3.0, 8), at(4.4, 10.6), at(-4.4, 10.6), at(-3.0, 8), at(-2.7, 4)])
    p.seg(bell, BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    band = p.line(at(-2.8, 6.4), at(2.8, 6.4)) & bell
    p.put(band, VERD_R[3])
    p.put(p.line(at(1.2, 2.6), at(1.7, 8.4)) & bell, BRASS_R[6])
    if f is not None and f % 3 == 0:       # sound ticks on the strike frames
        for x, y in ((14, 8), (14, 12), (5, 21), (13, 21)):
            p.put(p.px(x, y) & _empty(p), FOAM)
    return p.rgba


def drowned_light(f=0):
    """A spent light adrift: a drop of pale fire with a trailing wick of sparks, breathing."""
    p = Painter(16, 16)
    n = 6
    bob = int(round(math.sin(2 * math.pi * f / n)))
    br = 0.5 + 0.5 * math.cos(2 * math.pi * f / n)
    cx, cy = 8, 9 + bob
    p.put(p.ell(cx, cy, 5.6 + br * 0.6, 5.2 + br * 0.5) & p.rect(1, 1, 14, 14), _alpha(LIGHT_R[4], 34))
    p.put(p.ell(cx, cy, 4.0 + br * 0.4, 3.8 + br * 0.4), _alpha(LIGHT_R[4], 84))
    lean = math.sin(2 * math.pi * f / n + 1.2) * 1.1
    p.put(p.ell(cx, cy, 2.7, 2.6) | p.poly([(cx - 2.3, cy - 0.6), (cx + lean, cy - 6), (cx + 2.3, cy - 0.6)]), LIGHT_R[4])
    p.put(p.ell(cx, cy + 0.2, 1.9, 1.8) | p.poly([(cx - 1.3, cy), (cx + lean * 0.6, cy - 4), (cx + 1.3, cy)]), LIGHT_R[5])
    p.put(p.ell(cx, cy + 0.5, 1.0, 1.0), WHITE)
    # the snuffed wick it still carries
    p.put(p.px(cx, cy + 2) | p.px(cx, cy + 3), LIGHT_R[2])
    for k in range(2):
        y = 14 - ((f + k * 3) % 6) // 2 * 1
        x = (4, 11)[k]
        p.put(p.px(x + (f // 2) % 2, y - k * 2), _alpha(LIGHT_R[5], 210))
    return p.rgba


# ---------------------------------------------------------------------------
# Decorative props
# ---------------------------------------------------------------------------

def _lantern(p, cx, y, f, lit=True):
    """Hanging ferry lantern (7 px wide, 10 high), top centre at (cx, y)."""
    p.seg(p.rect(cx - 2, y + 3, cx + 2, y + 8), BRASS_R, top=0, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(cx - 1, y + 3, cx + 1, y + 7), LIGHT_R[3 + f % 2] if lit else GLASS_R[3])
    if lit:
        p.put(p.rect(cx, y + 4, cx, y + 7), LIGHT_R[5])
        p.put(p.px(cx, y + 6), WHITE)
    p.seg(p.poly([(cx - 3, y + 3), (cx - 0.6, y + 0.2), (cx + 1.6, y + 0.2), (cx + 4, y + 3)]), BRASS_R, top=1, bottom=1,
          back=1, outline_color=OUT)


def ferry_boat(f=0):
    """A moored lantern-boat (96x48): clinker hull with a high curled prow and a lantern on its
    crook, thwarts, a furled awning, an oar laid along, weed and salt on the waterline."""
    p = Painter(96, 48)
    sway = [0, 1, 0, -1][f % 4]
    # far gunwale / inside of the boat
    p.put(p.poly([(14, 31), (80, 31), (76, 36), (18, 36)]), hx("140b0d"))
    # stern awning on two hoops (behind the hull)
    for x in (13, 31):
        p.seg(p.rect(x, 14, x + 1, 33), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
    cloth = p.poly([(9, 17), (13, 12.4), (22, 10.4), (32, 12.4), (36, 17), (33.4, 19.4), (30, 17.6), (26, 20), (22, 17.8),
                    (18, 20), (14, 17.8), (11, 19.4)])
    p.seg(cloth, CORAL_R, top=1, bottom=1, back=1, outline_color=OUT)
    for x in (16, 22, 28):
        p.put(p.line((x, 11), (x, 18)) & cloth, SALT_R[3])
        p.put(p.line((x + 1, 11), (x + 1, 18)) & cloth, SALT_R[4])
    # cargo: a crate, a coil, glass floats
    p.seg(p.rect(39, 25, 48, 35), TAR_R, top=1, bottom=0, back=1, outline_color=OUT,
          details=[(p.rect(39, 29, 48, 29), 3), (p.rect(43, 25, 43, 35), 3)])
    p.put(p.px(40, 26) | p.px(47, 26) | p.px(40, 34) | p.px(47, 34), BRASS_R[5])
    p.seg(p.ell(53, 31.5, 3.6, 3.6), GLASS_R, outline_color=OUT)
    p.put(p.line((51, 30), (55, 34)) | p.line((55, 30), (51, 34)), ROPE_R[4])
    p.put(p.px(52, 29), FOAM)
    # hull
    hull = p.poly([(4, 24), (9, 25), (14, 33), (74, 33), (82, 29), (87, 21), (88, 12), (85, 8.4), (81, 9.6), (80, 6.4),
                   (85, 4), (91, 7.6), (92.4, 15), (90, 27), (84, 38), (74, 47.9), (19, 47.9), (9, 41)])
    p.seg(hull, TAR_R, top=1, bottom=1, back=1, outline_color=OUT)
    for k, (y0, x0, x1) in enumerate(((37, 9, 84), (41, 11, 81), (45, 15, 77))):       # clinker strakes
        for x in range(x0, x1 + 1):
            y = y0 - int(max(0, (x - 66)) ** 1.55 * 0.055) - int(max(0, 20 - x) * 0.22)
            p.put(p.px(x, y) & hull, TAR_R[2])
            p.put(p.px(x, y + 1) & hull & (np.arange(96)[None, :] % 5 != k), TAR_R[5])
            if x % 11 == 3 + k * 2:
                p.put(p.px(x, y - 1) & hull, BRASS_R[4])
    rail = p.poly([(9, 32.4), (75, 32.4), (84, 28), (85, 30), (76, 35), (11, 35)]) & hull
    p.put(rail, TAR_R[5])
    p.put(rail & ~R.shift(rail, 0, 1), TAR_R[6])
    p.put(p.rect(4, 24, 9, 26) & hull, BRASS_R[4])
    p.put((p.rect(80, 5, 86, 7) & hull) & ~R.shift(hull, 0, 1), BRASS_R[5])
    # an eye painted on the prow
    p.put(p.ell(84.5, 25, 2.0, 1.5) & hull, SALT_R[5])
    p.put(p.px(84, 25) | p.px(85, 25), OUT)
    # waterline: salt, barnacles, weed
    wl = p.rect(0, 46, 95, 47) & hull
    p.put(wl & (np.arange(96)[None, :] % 7 < 4), SALT_R[3])
    _barnacles(p, ((24, 45), (39, 46), (58, 45), (70, 45)))
    for x, ln in ((17, 4), (33, 3), (48, 5), (64, 3)):
        p.put(p.rect(x, 48 - ln, x, 47) & hull, KELP_R[4])
        p.put(p.px(x + 1, 46) & hull, KELP_R[5])
    # oar laid across
    p.seg(p.cap((24, 30.5), (68, 27.5), 0.75), ROPE_R, top=1, bottom=0, back=0, outline_color=OUT)
    p.seg(p.poly([(66, 25.6), (76, 23.6), (78, 26), (68, 29.6)]), ROPE_R, top=1, bottom=1, back=0, outline_color=OUT)
    # lantern on the crook of the prow
    p.put(p.line((81, 9), (79 + sway, 12)), ROPE_R[5])
    _lantern(p, 78 + sway, 11, f)
    _halo(p, 78.5 + sway, 17.5, 9.5, 50)
    # mooring rope off the stern
    p.put(p.line((4, 26), (1, 34)) & _empty(p), ROPE_R[4])
    p.put(p.line((1, 34), (1, 47)) & _empty(p), ROPE_R[4])
    return p.rgba


def harbour_lamp(f=0):
    """A salt-crusted harbour lantern on a post (16x48). The Wicklure's disguise copies it: post
    3 px wide at x 6-8, collar at y 20, lamp room x 3-11 / y 8-18, hood above."""
    p = Painter(16, 48)
    p.seg(p.rect(6, 20, 8, 46), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.line((8, 22), (8, 42)), TAR_R[5])
    p.seg(p.poly([(2.4, 47.9), (4, 42), (11, 42), (12.8, 47.9)]), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(4, 42, 10, 42), SALT_R[5])
    p.put(p.px(5, 43) | p.px(6, 43) | p.px(9, 43) | p.px(5, 44), SALT_R[4])
    _barnacles(p, ((10, 45),))
    p.put(p.px(6, 34) | p.px(6, 35) | p.px(7, 35) | p.px(8, 27) | p.px(7, 26), SALT_R[5])     # salt up the post
    p.put(p.rect(5, 30, 9, 30), BRASS_R[3])
    # bracket collar and lamp room
    p.seg(p.poly([(3, 18), (12, 18), (9.6, 21.4), (5.4, 21.4)]), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.seg(p.rect(3, 8, 11, 17), BRASS_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(4, 8, 10, 17), LIGHT_R[2])
    p.put(p.ell(7.5, 13.5, 3.2, 4.2), LIGHT_R[3])
    _flame(p, 7.5, 14.6, f, 1.1)
    p.put(p.line((5, 8), (5, 17)) & (np.arange(48)[:, None] % 2 == 0), LIGHT_R[4])
    p.put(p.line((3, 8), (3, 17)) | p.line((11, 8), (11, 17)), BRASS_R[4])
    p.seg(p.poly([(1, 8), (4.6, 3.6), (10.4, 3.6), (14, 8)]), VERD_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(5, 3, 9, 3), SALT_R[5])
    p.put(p.px(4, 4) | p.px(5, 4) | p.px(10, 5), SALT_R[5])
    p.put(p.rect(6, 1, 8, 2), VERD_R[4])
    p.put(p.px(2, 8) | p.px(2, 9) | p.px(12, 8), SALT_R[4])       # salt icicles off the hood
    _halo(p, 7.5, 13, 7.4, 52)
    return p.rgba


def wreck_rib(_f=0):
    """The broken ribs of a lantern-boat rising out of a salt drift (48x64)."""
    p = Painter(48, 64)

    def rib(x0, top, bulge, curl, w, r_):
        """a ship's frame: foot at x0, swelling to the left and curling over at the top"""
        m = np.zeros((64, 48), bool)
        pts = []
        for i in range(17):
            t = i / 16
            x = x0 - bulge * math.sin(t * math.pi * 0.62) + curl * max(0.0, t - 0.45) ** 1.8
            pts.append((x, 61 - (61 - top) * math.sin(t * math.pi / 2) ** 0.92))
        for i, (a, b) in enumerate(zip(pts, pts[1:])):
            m |= p.taper(a, b, w * (1 - i * 0.032), w * (1 - (i + 1) * 0.032))
        p.seg(m & p.rect(1, 1, 46, 63), r_, top=1, bottom=0, back=1, outline_color=OUT)
        return m
    far = ramp(hx("130c0e"), hx("241816"), hx("3a2822"), hx("543c30"), TAR_R[5])
    rib(27, 13, 12, 34, 1.7, far)
    rib(40, 25, 11, 26, 1.6, far)
    a = rib(16, 4, 13, 52, 2.7, TAR_R)
    b = rib(30, 17, 12, 40, 2.5, TAR_R)
    c = rib(42, 32, 10, 30, 2.3, TAR_R)
    # two strakes still pegged across
    s1 = p.poly([(2, 36), (24, 38.5), (23, 42.5), (2, 40)])
    p.seg(s1, TAR_R, top=1, bottom=1, back=1, outline_color=OUT, details=[(p.line((3, 38), (22, 40)), 3)])
    s2 = p.poly([(4, 48), (40, 50), (43, 54), (6, 52)])
    p.seg(s2, TAR_R, top=1, bottom=1, back=1, outline_color=OUT, details=[(p.line((6, 50), (40, 52)), 3)])
    for x, y in ((4, 38), (13, 39), (19, 40), (9, 50), (22, 51), (36, 52)):
        p.put(p.px(x, y), BRASS_R[5])
        p.put(p.px(x, y + 1), BRASS_R[3])
    # weed and net hung from the ribs
    for x, y, ln in ((16, 7, 11), (28, 20, 9), (39, 35, 7)):
        for i in range(ln):
            p.put(p.px(x + int(round(math.sin(i * 0.9))), y + i), KELP_R[4 if i % 3 else 5])
    for m in (a, b, c):                 # salt settled on the tips
        tip = m & ~R.shift(m, 0, 1) & ~R.shift(m, 0, 2)
        p.put(tip & p.rect(0, 0, 47, 36), SALT_R[5])
    # keel buried in a salt drift
    drift = p.poly([(1, 63.9), (5, 59.6), (14, 57.6), (24, 59.8), (33, 57.4), (42, 59.6), (46.6, 63.9)])
    p.seg(drift, SALT_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.px(11, 61) | p.px(20, 62) | p.px(29, 60) | p.px(37, 62), SALT_R[3])
    _barnacles(p, ((9, 55), (24, 53), (40, 55)))
    return p.rgba


def mooring_post(_f=0):
    """A mooring post with a rope made fast and a tide-line of barnacles (16x32)."""
    p = Painter(16, 32)
    p.seg(p.rect(5, 8, 11, 31), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.line((8, 9), (8, 31)), TAR_R[3])
    p.put(p.line((10, 9), (10, 31)), TAR_R[5])
    p.seg(p.poly([(3.6, 8), (5, 4), (12, 4), (13.4, 8)]), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(5, 3, 11, 3), SALT_R[5])
    p.put(p.px(4, 5) | p.px(5, 4) | p.px(6, 4) | p.px(11, 5), SALT_R[5])
    for k, y in enumerate((13, 15, 17)):
        turn = p.rect(4, y, 12, y + 1)
        p.seg(turn, ROPE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.seg(p.cap((12.5, 18), (13.4, 24), 0.8), ROPE_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.px(12, 25) | p.px(13, 26) | p.px(14, 25), ROPE_R[5])
    _barnacles(p, ((6, 26), (9, 29)))
    p.put(p.px(5, 23) | p.px(5, 24) | p.px(9, 25), SALT_R[4])
    p.put(p.px(11, 30) | p.px(10, 31) | p.px(11, 31), KELP_R[5])
    return p.rgba


def diving_bell(f=0):
    """An old diving bell set down on its weights (48x64): verdigris copper, one lit port."""
    p = Painter(48, 64)
    # chain up out of frame
    for y in range(1, 11, 3):
        p.put(p.rect(23, y, 25, y + 1) & ~p.px(24, y), VERD_R[3])
        p.put(p.px(24, y + 2), VERD_R[2])
    ring = p.ell(24.5, 11.5, 3.4, 3.0) & ~p.ell(24.5, 11.5, 1.7, 1.4)
    p.seg(ring, BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    # legs with cast weights
    for x in (9, 23, 37):
        p.seg(p.rect(x, 50, x + 2, 58), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
        p.seg(p.poly([(x - 3, 63.9), (x - 2, 58), (x + 5, 58), (x + 6, 63.9)]), VERD_R, top=1, bottom=1, back=1,
              outline_color=OUT)
    p.put(p.rect(12, 52, 36, 57) & _empty(p), hx("0b1614"))
    body = p.poly([(17, 15), (32, 15), (37, 21), (40, 34), (42, 48), (7, 48), (9, 34), (12, 21)])
    p.seg(body, VERD_R, top=1, bottom=1, back=1, outline_color=OUT)
    X = np.arange(48)[None, :].repeat(64, 0)
    p.put(body & (X >= 34) & (p.rgba[..., 0] == VERD_R[4][0]), hx("7cc4a0"))     # rounded: lit side
    p.put(body & (X <= 13) & (p.rgba[..., 0] == VERD_R[4][0]), VERD_R[3])
    for y0, y1 in ((22, 23), (45, 47)):         # brass hoops
        band = body & p.rect(0, y0, 47, y1)
        p.put(band, BRASS_R[4])
        p.put(band & p.rect(0, y0, 47, y0), BRASS_R[5])
        p.put(band & p.rect(0, y1, 47, y1), BRASS_R[3])
    for x in range(10, 41, 6):
        p.put(p.px(x, 46) & body, BRASS_R[6])
    p.put(p.line((16, 24), (14, 44)) | p.line((33, 24), (35, 44)), VERD_R[3])
    # porthole, the light of a lamp somebody left on
    p.seg(p.ell(24.5, 34, 7.2, 7.2), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.ell(24.5, 34, 5.2, 5.2), OUT)
    p.put(p.ell(24.5, 34, 4.6, 4.6), LIGHT_R[2] if f % 4 != 2 else hx("2f4c18"))
    p.put(p.ell(24.5, 35, 3.2, 3.0), LIGHT_R[3])
    p.put(p.ell(24.5, 35.4, 1.9, 1.7), LIGHT_R[4])
    p.put(p.px(24, 35), LIGHT_R[6])
    p.put(p.px(22, 31) | p.px(21, 32), FOAM)
    for a in range(0, 360, 60):
        p.put(p.px(24.5 + 6.2 * math.cos(math.radians(a)), 34 + 6.2 * math.sin(math.radians(a))), BRASS_R[6])
    # weathering: salt runs and barnacles
    for x, y, ln in ((13, 24, 6), (30, 24, 4), (37, 30, 5), (19, 16, 4)):
        p.put(p.line((x, y), (x, y + ln)) & body, SALT_R[4])
    _barnacles(p, ((13, 42), (37, 41), (11, 61), (39, 61), (17, 40)))
    p.put(p.rect(18, 14, 30, 14) & (np.arange(48)[None, :] % 5 != 0), SALT_R[5])
    return p.rgba


def net_rack(f=0):
    """A drying rack with a net, cork floats and one forgotten fish (32x48)."""
    p = Painter(32, 48)
    for x, lean in ((3, 1), (27, -1)):
        p.seg(p.poly([(x + lean, 6), (x + 2 + lean, 6), (x + 2, 47.9), (x, 47.9)]), TAR_R, top=1, bottom=0, back=1,
              outline_color=OUT)
    sway = [0, 0, 1, 1][f % 4]
    net = np.zeros((48, 32), bool)
    for x in range(6, 27):
        t = (x - 6) / 20
        low = 25 + 9 * math.sin(math.pi * t) + (3 if x > 18 else 0)
        for y in range(9, int(low)):
            sx = x + (sway if y > 22 else 0)
            if ((x + y) % 6 == 0 or (x - y) % 6 == 0) and sx < 27:
                net[y, sx] = True
    p.put(R.shift(net, 1, 1) & _empty(p), hx("0c0a0c"))
    p.put(net, ROPE_R[4])
    p.put(net & p.rect(0, 9, 31, 14), ROPE_R[5])
    p.seg(p.rect(2, 6, 29, 8), TAR_R, top=1, bottom=1, back=1, outline_color=OUT)
    for x in (7, 15, 23):               # lashings
        p.put(p.rect(x, 6, x + 1, 9), ROPE_R[5])
    for x, y, r_ in ((9, 26, CLAY_R), (14, 32, SALT_R), (20, 34, CLAY_R)):
        p.seg(p.ell(x + sway, y, 1.9, 1.6), r_, top=1, bottom=1, back=0, outline_color=OUT)
    # a dried fish on a peg
    p.put(p.line((25, 9), (25, 12)), ROPE_R[4])
    fish = p.ell(25, 16.5, 1.9, 3.8) | p.poly([(23, 23), (25, 19.4), (27, 23)])
    p.seg(fish & p.rect(0, 0, 27, 47), SALT_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.px(25, 14), OUT)
    for x in (2, 27):
        p.put(p.rect(x, 46, x + 2, 47) & ~_empty(p), SALT_R[4])
    # a tub of floats at the foot
    p.seg(p.poly([(10, 41), (21, 41), (20, 47.9), (11, 47.9)]), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(11, 44, 20, 44), BRASS_R[4])
    p.seg(p.ell(13, 39.6, 1.8, 1.8), GLASS_R, outline_color=OUT)
    p.seg(p.ell(17.6, 39.2, 2.1, 2.1), GLASS_R, outline_color=OUT)
    p.put(p.px(17, 38) | p.px(12, 39), FOAM)
    return p.rgba


def lock_gate_wheel(ang=0.0):
    """The hand-wheel that works a lock gate, on a stone-footed stand (32x32)."""
    p = Painter(32, 32)
    p.seg(p.poly([(9, 31.9), (12, 16), (20, 16), (23, 31.9)]), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.seg(p.poly([(5, 31.9), (7, 27.6), (25, 27.6), (27, 31.9)]), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(7, 27, 24, 27), SALT_R[5])
    p.put(p.px(9, 28) | p.px(10, 28) | p.px(16, 28) | p.px(21, 28) | p.px(22, 29), SALT_R[4])
    for k in range(6):                  # handles poking past the rim
        a = ang + k * math.pi / 3
        c, s = math.cos(a), math.sin(a)
        p.seg(p.cap((16 + 2 * c, 13.5 + 2 * s), (16 + 10.4 * c, 13.5 + 10.4 * s), 1.05), TAR_R, top=1, bottom=0, back=0,
              outline_color=OUT)
    rim = p.ell(16, 13.5, 9.4, 9.4) & ~p.ell(16, 13.5, 6.8, 6.8)
    p.seg(rim, VERD_R, top=1, bottom=1, back=1, outline_color=OUT)
    for k in range(6):
        a = ang + k * math.pi / 3 + math.pi / 6
        p.put(p.px(16 + 8 * math.cos(a), 13.5 + 8 * math.sin(a)), BRASS_R[5])
    p.seg(p.ell(16, 13.5, 2.9, 2.9), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    # one handle painted, so the turning reads
    p.put(p.ell(16 + 10.4 * math.cos(ang), 13.5 + 10.4 * math.sin(ang), 1.4, 1.4), LIGHT_R[4])
    return p.rgba


_WHEEL = math.radians(-60)

PROPS = {
    "water_surface": dict(cell=(16, 8), anchor=[0, 2], collision=None, rows=lambda: [
        ("idle", [water_surface(f) for f in range(6)], 8, True)],
        note="one tile of the Slackwater's water line, seamless in x and looping: put row 2 of the cell on the "
             "surface height, repeat it across the basin, and fill below the cell with body colour (31,82,70,140) "
             "fading to (14,47,42,180) over the first 60 px"),
    "water_bubble": dict(cell=(8, 8), anchor=[4, 4], collision=None, rows=lambda: [
        ("rise", [water_bubble(f) for f in range(4)], 6, False)],
        note="rising bubble before the tide turns: grows for 3 frames, pops on the last"),
    "tide_gauge": dict(cell=(16, 64), anchor=[8, 63], collision=None, rows=lambda: [
        ("low", [tide_gauge("low", f) for f in range(2)], 2, True),
        ("turning", [tide_gauge("turning", f) for f in range(6)], 8, True),
        ("high", [tide_gauge("high", f) for f in range(2)], 2, True)],
        note="tide post: its light stands at the foot (low), climbs with a blinking lamp (turning), or stands at the "
             "top with the lamp lit (high)"),
    "tide_bell": dict(cell=(16, 32), anchor=[2, 31], collision=None, rows=lambda: [
        ("idle", [tide_bell()], 1, False),
        ("ring", [tide_bell(f) for f in range(6)], 12, True)],
        note="bell on a bracket post (post at the left); rings while the tide turns"),
    "drowned_light": dict(cell=(16, 16), anchor=[8, 8], collision=None, rows=lambda: [
        ("idle", [drowned_light(f) for f in range(6)], 7, True)],
        note="a spent light adrift (float it over water; light colour e6ff80)"),
    "ferry_boat": dict(cell=(96, 48), anchor=[48, 47], collision=None, rows=lambda: [
        ("idle", [ferry_boat(f) for f in range(4)], 4, True)],
        note="moored lantern-boat, prow to the right; lamp at (78, 17)"),
    "harbour_lamp": dict(cell=(16, 48), anchor=[8, 47], collision=None, rows=lambda: [
        ("idle", [harbour_lamp(f) for f in range(4)], 6, True)],
        note="salt-crusted lantern on a post (what the Wicklure imitates); lamp at (7, 13)"),
    "wreck_rib": dict(cell=(48, 64), anchor=[24, 63], collision=None, rows=lambda: [
        ("idle", [wreck_rib()], 1, False)]),
    "mooring_post": dict(cell=(16, 32), anchor=[8, 31], collision=None, rows=lambda: [
        ("idle", [mooring_post()], 1, False)]),
    "diving_bell": dict(cell=(48, 64), anchor=[24, 63], collision=None, rows=lambda: [
        ("idle", [diving_bell(f) for f in range(4)], 3, True)],
        note="lit porthole at (24, 34)"),
    "net_rack": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("idle", [net_rack(f) for f in range(4)], 3, True)]),
    "lock_gate_wheel": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [lock_gate_wheel(_WHEEL)], 1, False),
        ("turn", [lock_gate_wheel(_WHEEL + k * math.pi / 6) for k in range(12)], 12, True)],
        note="hand-wheel of a lock gate"),
}

EDGE_OK = {k: ("bottom",) for k in PROPS}
EDGE_OK.update({"water_surface": ("top", "bottom", "left", "right"), "water_bubble": (), "drowned_light": (),
                "tide_gauge": ("bottom", "left", "right"), "harbour_lamp": ("bottom", "left", "right"),
                "tide_bell": ("bottom", "left", "right"), "wreck_rib": ("bottom", "left", "right")})


# ---------------------------------------------------------------------------
# Backgrounds: a sunless sea inside a cave
# ---------------------------------------------------------------------------

HORIZON = 198

SEA_0, SEA_1, SEA_2, SEA_3 = hx("04100f"), hx("0a201d"), hx("14352e"), hx("245046")
MID_SIL, MID_RIM, MID_LIT = hx("061716"), hx("123029"), hx("1c4036")
HULK, HULK_RIM, HULK_LIT = hx("0f2d28"), hx("1c463c"), hx("3a7260")     # lighter than the black water
NEAR_SIL, NEAR_EDGE = hx("020807"), hx("0a1a17")
LAMP_FAR = (hx("e6ff80"), hx("b8e04a"), hx("6c9a2c"), hx("35582a"))


def _put(img, x, y, c):
    if 0 <= y < BH:
        img[int(y), int(x) % BW] = c


def _stalactites(img, n, seed, lo, hi, w0, w1, col, rim=None, ceil=0):
    for i in range(n):
        sx = (i + R.hash01(i, seed)) * BW / n
        ln = lo + (hi - lo) * R.hash01(i, seed + 1) ** 1.6
        w = w0 + (w1 - w0) * R.hash01(i, seed + 2)
        top = ceil
        pts = [(sx - w, top), (sx + w, top), (sx + w * 0.42, top + ln * 0.45), (sx + w * 0.12, top + ln),
               (sx - w * 0.12, top + ln), (sx - w * 0.5, top + ln * 0.4)]
        _wrap_poly(img, pts, col)
        if rim:
            _wrap_poly(img, [(sx + w - 1.4, top), (sx + w, top), (sx + w * 0.42, top + ln * 0.45), (sx + w * 0.12, top + ln),
                             (sx + w * 0.42 - 1.4, top + ln * 0.42)], rim)


def tide_far():
    """Far: the black sea running out to a low horizon of drowned lights, under a cave roof."""
    img = _vgrad([(0.0, SEA_0), (0.16, hx("071816")), (0.34, SEA_1), (0.47, SEA_2), (HORIZON / (BH - 1), SEA_3),
                  (HORIZON / (BH - 1) + 0.004, SEA_1), (0.72, hx("061513")), (1.0, hx("030b0a"))])
    # the far wall of the cave: pillars between roof and water, dissolving in the glow below and
    # in the dark of the roof above
    pil = np.zeros((BH, BW), dtype=np.int8)
    for i in range(9):
        cx = (i + 0.7 * R.hash01(i, 811)) * BW / 9
        w = 7 + 13 * R.hash01(i, 812)
        for y in range(HORIZON):
            t = y / HORIZON
            half = w * (0.55 + 2.0 * max(0.0, 0.45 - t) ** 1.5 * 2.4 + 1.2 * max(0.0, t - 0.86) ** 1.3 * 9)
            half += w * 0.10 * math.sin(y * 0.21 + i) + (1.5 if (y // 11 + i) % 3 == 0 else 0)
            sway = 3 * math.sin(y * 0.025 + i * 2)
            x0, x1 = int(cx + sway - half), int(cx + sway + half)
            pil[y, np.arange(x0, x1 + 1) % BW] = 1 + i % 2
    yy, xx = np.indices((BH, BW))
    th = BAYER4[yy % 4, xx % 4] + 0.03
    fade = np.clip((yy - 48) / 72.0, 0, 1)
    img[(pil == 2) & (fade > th)] = hx("102c27")
    img[(pil == 1) & (fade > th)] = hx("173a32")
    img[(pil == 1) & (np.roll(pil, 2, axis=1) != 1) & (fade > th)] = hx("0f2a25")
    # low broken shore under the lights
    for x in range(BW):
        h = 3.0 + 2.6 * _periodic(x, 821)
        if h > 0:
            img[HORIZON - int(h):HORIZON, x] = hx("0c2622")
    # roof
    for x in range(BW):
        h = 26 + 12 * _periodic(x, 831)
        img[:max(0, int(h)), x] = hx("061412")
    _stalactites(img, 26, 841, 40, 128, 4, 13, hx("061412"), hx("0d2521"))
    # ripples: short level strokes, closer together toward the horizon
    for i in range(420):
        t = R.hash01(i, 851) ** 1.7
        y = HORIZON + 3 + t * (BH - HORIZON - 6)
        x = R.hash01(i, 852) * BW
        ln = 3 + t * 22 * (0.4 + R.hash01(i, 853))
        c = hx("12302a") if R.hash01(i, 854) > 0.35 else hx("0b211e")
        for k in range(int(ln)):
            _put(img, x + k, y, c)
    # the drowned lights, in shoals, each with its broken reflection
    img[HORIZON, :] = hx("2c5c48")
    img[HORIZON + 1, ::2] = hx("1c4036")
    for i in range(96):
        shoal = int(R.hash01(i, 861) * 7)
        x = (shoal + 0.5) * BW / 7 + (R.hash01(i, 862) + R.hash01(i, 863) - 1.0) * 74
        big = R.hash01(i, 864) > 0.84
        y = HORIZON - 1 - int(R.hash01(i, 865) ** 2.4 * (26 if big else 11))
        core = LAMP_FAR[0] if big or R.hash01(i, 866) > 0.55 else LAMP_FAR[1]
        if big:
            for dx in range(-4, 5):
                for dy in range(-4, 5):
                    d = math.hypot(dx, dy)
                    if d < 4.2 and (d < 2.4 or (int(x) + dx + y + dy) % 2 == 0) and y + dy < HORIZON:
                        _put(img, x + dx, y + dy, LAMP_FAR[3] if d >= 1.6 else LAMP_FAR[2])
            _put(img, x + 1, y, core)
            _put(img, x, y - 1, LAMP_FAR[1])
        _put(img, x, y, core)
        # reflection
        reach = (74 if big else 20 + 26 * R.hash01(i, 867))
        yy = HORIZON + 2
        step = 0
        while yy < HORIZON + reach:
            f = (yy - HORIZON) / reach
            half = (1.2 if big else 0.4) + f * (3.2 if big else 1.8)
            off = (R.hash01(i, step, 868) - 0.5) * 2 * (0.4 + 2.2 * f)
            col = LAMP_FAR[1] if f < 0.12 and big else LAMP_FAR[2] if f < 0.3 else LAMP_FAR[3] if f < 0.65 else hx("1c3a26")
            for dx in range(-int(half + 0.5), int(half + 0.5) + 1):
                _put(img, x + off + dx, yy, col)
            yy += 2 + int(f * 4)
            step += 1
    img[..., 3] = 255
    return img


def _reflect(img, x0, x1, wl, depth, col=hx("051211")):
    """Dithered dark mirror of what stands above the water line between x0 and x1."""
    for y in range(depth):
        src = wl - 1 - int(y * 1.35)
        if src < 0:
            break
        for x in range(int(x0), int(x1)):
            xx = x + int(round(1.4 * math.sin(y * 0.8)))
            if img[src, x % BW, 3] and (y < depth * 0.45 or (x + y) % 2 == 0) and y % 5 != 4:
                if img[wl + y, xx % BW, 3] == 0:
                    img[wl + y, xx % BW] = col


def _hulk(img, x, wl, s, flip=False):
    """A wrecked lantern-boat, heeled over: hull, bare ribs, a leaning mast and one live lamp."""
    d = -1 if flip else 1

    def P(pts):
        return [(x + d * px_ * s, wl + py * s) for px_, py in pts]
    _wrap_poly(img, P([(-62, -4), (-50, -13), (-20, -9), (24, -11), (50, -20), (66, -42), (72, -46), (74, -41), (66, -14),
                       (52, 0), (-54, 0)]), HULK)
    _wrap_poly(img, P([(-50, -13), (-20, -9), (24, -11), (50, -20), (66, -42), (67, -39), (51, -17.6), (24, -9), (-20, -7),
                       (-51, -11)]), HULK_LIT)
    for y in (-6, -3):
        _wrap_poly(img, P([(-52, y), (40, y - 2), (58, y - 7), (58, y - 6), (40, y - 1), (-52, y + 0.9)]), HULK_RIM)
    for k in range(5):      # ribs where the planking has gone
        rx = -44 + k * 11
        top = -30 - 5 * math.sin(k * 1.3)
        _wrap_poly(img, P([(rx, -9), (rx - 4, top + 8), (rx - 1, top), (rx + 1.6, top + 1), (rx - 1, top + 9), (rx + 3, -9)]),
                   HULK)
    _wrap_poly(img, P([(8, -10), (24, -74), (26, -74), (13, -10)]), HULK)                  # mast
    _wrap_poly(img, P([(4, -52), (40, -60), (40, -58), (4, -50)]), HULK)                  # yard
    _wrap_poly(img, P([(22, -55), (39, -59), (36, -38), (31, -44), (27, -36)]), HULK_RIM)     # rag of sail
    _wrap_poly(img, P([(26, -73), (66, -42), (65, -42), (25, -72)]), HULK)                 # stay
    lx, ly = x + d * 7 * s, wl - 47 * s
    _lamp(img, lx, ly)
    return lx


def _lamp(img, x, y, r=7):
    for dx in range(-r, r + 1):
        for dy in range(-r, r + 1):
            q = math.hypot(dx, dy)
            if q < r and (int(x) + dx + int(y) + dy) % 2 == 0 and 0 <= y + dy < BH and \
                    img[int(y + dy), int(x + dx) % BW, 3] == 0:
                _put(img, x + dx, y + dy, hx("1f3f26") if q > r * 0.55 else hx("35582a"))
    for dx, dy, c in ((0, 0, 0), (1, 0, 0), (0, 1, 1), (1, 1, 1), (0, -1, 2), (1, -1, 2), (0, 2, 2), (1, 2, 2)):
        _put(img, x + dx, y + dy, LAMP_FAR[c])


def _streak(img, x, wl, n, seed):
    """Lamp reflection on black water."""
    y = wl + 3
    for k in range(n):
        half = 1 + k * 0.45
        off = (R.hash01(k, seed) - 0.5) * 3
        for dx in range(-int(half), int(half) + 1):
            _put(img, x + off + dx, y, LAMP_FAR[2] if k < n * 0.4 else LAMP_FAR[3])
        y += 3 + k // 3


def tide_mid():
    """Mid: hulks of lantern-boats, mooring piles roped together, and far out a leaning
    lighthouse whose beam nobody trusts."""
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    # --- the leaning lighthouse on its rock
    lx, lwl = 452, 236
    _wrap_poly(img, [(lx + 6, 104), (lx - 210, 70), (lx - 210, 96)], hx("0f2a24"))
    m = np.zeros((BH, BW), bool)        # the beam is a dithered veil, not a slab
    yy, xx = np.indices((BH, BW))
    beam = img[..., 3] > 0
    m = beam & ((xx + yy) % 2 == 1)
    img[m] = 0
    img[beam & (xx < lx - 130) & ((xx // 2 + yy) % 2 == 0)] = 0
    _wrap_poly(img, [(lx - 34, lwl), (lx - 26, lwl - 11), (lx - 12, lwl - 18), (lx + 16, lwl - 20), (lx + 32, lwl - 9),
                     (lx + 44, lwl)], HULK)
    _wrap_poly(img, [(lx - 26, lwl - 11), (lx - 12, lwl - 18), (lx + 16, lwl - 20), (lx + 32, lwl - 9), (lx + 16, lwl - 17),
                     (lx - 12, lwl - 15)], HULK_LIT)
    tower = [(lx - 10, lwl - 16), (lx + 14, lwl - 18), (lx + 14, 122), (lx + 1, 120)]
    _wrap_poly(img, tower, hx("0d2723"))
    _wrap_poly(img, [(lx + 9, lwl - 18), (lx + 14, lwl - 18), (lx + 14, 122), (lx + 11, 121)], MID_LIT)
    for y0 in (138, 170, 200):          # painted bands
        t = (lwl - 16 - y0) / (lwl - 16 - 121)
        xl, xr = lx - 10 + 11 * t, lx + 14
        _wrap_poly(img, [(xl, y0), (xr, y0 - 1), (xr, y0 + 10), (xl - 1, y0 + 11)], MID_RIM)
    _wrap_rect(img, lx - 3, 117, lx + 19, 121, MID_SIL)                                     # gallery
    _wrap_rect(img, lx + 2, 104, lx + 14, 117, MID_SIL)
    _wrap_poly(img, [(lx, 104), (lx + 8, 94), (lx + 16, 104)], MID_SIL)
    _wrap_rect(img, lx + 4, 106, lx + 12, 115, LAMP_FAR[2])
    _wrap_rect(img, lx + 5, 108, lx + 11, 113, LAMP_FAR[1])
    _wrap_rect(img, lx + 7, 109, lx + 10, 112, LAMP_FAR[0])
    for x in (lx - 2, lx + 18):
        _wrap_rect(img, x, 112, x + 1, 118, MID_SIL)
    _reflect(img, lx - 40, lx + 48, lwl, 34)
    _streak(img, lx + 8, lwl, 11, 881)
    # --- hulks, nearer
    a = _hulk(img, 150, 272, 1.15)
    _reflect(img, 60, 250, 272, 30)
    _streak(img, a, 272, 9, 882)
    b = _hulk(img, 590, 286, 0.95, flip=True)
    _reflect(img, 510, 670, 286, 26)
    _streak(img, b, 286, 8, 883)
    # --- mooring piles with slack rope
    piles = ((268, 40, 4), (292, 54, 5), (330, 34, 4), (356, 60, 5), (404, 30, 4), (26, 46, 5), (50, 30, 4))
    for k, (px_, hgt, w) in enumerate(piles):
        wl = 296 + (k % 3) * 5
        lean = (R.hash01(k, 891) - 0.5) * 7
        _wrap_poly(img, [(px_ - w, wl), (px_ - w * 0.8 + lean, wl - hgt), (px_ + w * 0.8 + lean, wl - hgt - 1), (px_ + w, wl)],
                   HULK)
        _wrap_poly(img, [(px_ + w - 1.4, wl), (px_ + w * 0.8 - 1.4 + lean, wl - hgt), (px_ + w * 0.8 + lean, wl - hgt),
                         (px_ + w, wl)], HULK_LIT)
        _wrap_rect(img, px_ - w - 2, wl - 1, px_ + w + 3, wl, hx("245046"))                    # a ring of slack foam
        _reflect(img, px_ - w - 6, px_ + w + 7, wl, 18)
    for (x0, y0), (x1, y1), sag in (((293, 243), (331, 266), 12), ((331, 266), (357, 236), 10), ((357, 236), (404, 266), 18),
                                    ((27, 250), (50, 266), 8), ((269, 256), (293, 243), 7)):
        for x in range(x0, x1):
            t = (x - x0) / (x1 - x0)
            _put(img, x, y0 + (y1 - y0) * t + sag * math.sin(math.pi * t), HULK_LIT)
    _lamp(img, 357, 229, 6)
    _streak(img, 357, 306, 6, 884)
    # --- roof teeth in front of the far ones
    _stalactites(img, 13, 901, 24, 92, 6, 15, MID_SIL, MID_RIM, ceil=0)
    for x in range(BW):
        img[:max(0, int(10 + 7 * _periodic(x, 905))), x] = MID_SIL
    # --- a mud bank under the bottom edge
    for x in range(BW):
        h = 338 + 7 * _periodic(x, 911)
        img[int(h):, x] = hx("051312")
        img[int(h), x] = MID_RIM
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


def tide_near():
    """Near (in front, translucent in game): nets and corks hung from the roof, black kelp
    swaying up from the bottom."""
    img = np.zeros((BH, BW, 4), dtype=np.uint8)
    dark, edge = NEAR_SIL, NEAR_EDGE
    for x in range(BW):
        img[:max(0, int(9 + 6 * _periodic(x, 921))), x] = dark
    # swags of net
    for i, (cx, w, dep) in enumerate(((92, 62, 46), (318, 80, 58), (548, 54, 40))):
        for x in range(cx - w, cx + w):
            t = (x - cx + w) / (2 * w)
            low = 6 + dep * math.sin(math.pi * t) ** 0.8
            for y in range(0, int(low)):
                if (x + y) % 7 == 0 or (x - y) % 7 == 0:
                    _put(img, x, y, dark)
            _put(img, x, low, dark)
            _put(img, x, low + 1, dark)
            if x % 17 == 4:
                for ox in (-BW, 0, BW):
                    img[R.ellipse(BW, BH, x + ox, low + 2, 2.6, 2.4)] = dark
                _put(img, x - 1, low, edge)
        for k in range(3):          # loose ends
            x = cx - w * 0.5 + k * w * 0.5
            y0 = 6 + dep * math.sin(math.pi * (x - cx + w) / (2 * w)) ** 0.8
            for y in range(int(y0), int(y0 + 10 + 9 * R.hash01(i, k, 923))):
                _put(img, x + math.sin(y * 0.4), y, dark)
    _stalactites(img, 7, 931, 18, 44, 4, 8, dark)
    for x in range(BW):
        img[int(350 + 5 * _periodic(x, 941)):, x] = dark
    # kelp: tall ribbons with blades
    for i in range(15):
        cx = (i + R.hash01(i, 951)) * BW / 15
        hgt = 26 + 58 * R.hash01(i, 952) ** 1.5
        ph = R.hash01(i, 953) * 6
        for y in range(int(hgt)):
            t = y / hgt
            x = cx + 5 * math.sin(t * 3.4 + ph) * t
            w = 1.6 * (1 - t) + 0.5
            for dx in range(-int(w + 0.5), int(w + 0.5) + 1):
                _put(img, x + dx, BH - 1 - y, dark)
        for k in range(int(hgt // 9)):
            y = 8 + k * 9
            t = y / hgt
            x = cx + 5 * math.sin(t * 3.4 + ph) * t
            s = 1 if k % 2 else -1
            ln = 11 * (1 - t * 0.6)
            _wrap_poly(img, [(x, BH - y), (x + s * ln * 0.5, BH - y - 5), (x + s * ln, BH - y - 10), (x + s * ln * 0.45, BH - y - 1.5),
                             (x, BH - y + 3)], dark)
            _put(img, x + s * ln * 0.6, BH - y - 6, edge)
    img[..., 3] = np.where(img[..., :3].sum(-1) > 0, 255, 0)
    return img


BACKGROUNDS = ("tide", [("tide_bg_far", tide_far, 0.15), ("tide_bg_mid", tide_mid, 0.4),
                        ("tide_bg_near", tide_near, 1.25)])
