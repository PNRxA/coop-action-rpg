"""Shots and area effects of the abilities. Each has one shape and one palette of its own:

cinder bolt = round coal with a curling tail, moonhook = lilac crescent, rootquake = bark roots, rime
thistle = ice-blue leaves, gyre cut = steel arcs, spore veil = green cloud, glare burst = golden petals.
The wind abilities are in fx_winds.py.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import EARTH, EMBER, GOLD, MOSS
from redraw import fx_kit as fx
from redraw.fx_ability_kit import (R, SMEAR, VEIL, blade, curve, dot, entry, lit, petal, rim, stroke, sweep)

BARK, FROST, SPORE, STEELY = fx.BARK, fx.FROST, fx.SPORE, fx.STEELY
MOON = kit.ramp("241a48", "463a86", "7a6cc0", "aca4e2", "d8d6f4", "fbf6ff")

# --- shots -----------------------------------------------------------------------------------
COAL = [
    "....3344....",
    "..22334444..",
    ".2233445554.",
    ".2234455555.",
    "223345555554",
    "223344555554",
    "122334455544",
    "112233444443",
    ".1223334443.",
    ".1122333333.",
    "..11222333..",
    "....1122....",
]
CRUST = ["22.", "122", ".1."]
EMBERS = {str(i): c for i, c in enumerate(EMBER)}


def cinder_bolt(s, f):
    lift = (0, 1.6, 0, -1.6)[f]
    end = (3, 1.6, -3, -1.6)[f]
    tail = curve((22, 8), (15, 8 - lift), (9, 8 + end * .8), (2 + f % 2, 8 - end * .5), steps=14)
    s.put(stroke(s, tail, 10, .14, 1.25), EMBER[2])
    s.put(stroke(s, tail[:int(len(tail) * .85)], 6, .14, 1.25), EMBER[3])
    s.put(stroke(s, tail[:int(len(tail) * .6)], 3, .16, 1.25), EMBER[4])
    side = 1 if f in (0, 1) else -1                              # a second lick peels off
    lick = curve((19, 8 + side * 5), (13, 8 + side * 5), (8 - f % 2, 8 + side * 3.4), steps=10)
    s.put(stroke(s, lick, 3, .25), EMBER[2])
    s.stamp(COAL, 17, 2, EMBERS)
    s.stamp(CRUST, (22, 20, 18, 19)[f], (9, 10, 7, 4)[f], EMBERS)
    dot(s, (4, 7, 5, 9)[f], (3, 12, 12, 3)[f], EMBER[3])


MOONBLADE = [                      # 18 x 18, turned by quarter turns; the lower horn is the hook
    "......3344........",
    "........44554.....",
    "..........45554...",
    "...........45555..",
    "...........345555.",
    "............34555.",
    "............344555",
    "............334555",
    "............334555",
    "............334555",
    "...........3344555",
    "...........334455.",
    "2.........33444555",
    "33......333444455.",
    ".33333333444455...",
    "..3334444444555...",
    "....34444555......",
    "......444.........",
]


def moonhook(s, f):
    turned = kit.Spr(18)
    turned.stamp(MOONBLADE, 0, 0, {str(i): c for i, c in enumerate(MOON)})
    s.rgba[3:21, 3:21] = np.rot90(turned.rgba, -f)
    a = f * 90
    s.put(sweep(s, 12, 12, 9.5, a + 196, a + 262, 2.6, .75) & ~s.alpha, fx.a(MOON[3], SMEAR))


# --- rootquake -------------------------------------------------------------------------------
# One side of the burst, x outwards from the middle and y up from the floor: path, width at the foot
ROOTS = (
    (((47, -2), (48, 8), (51, 15), (54, 13)), 5),
    (((33, -2), (33, 14), (38, 25), (45, 25), (46, 20)), 8),
    (((15, -2), (13, 18), (17, 34), (26, 43), (34, 40), (33, 34)), 11),
    (((25, -2), (24, 10), (20, 18), (22, 23)), 5),
)
GROW = ((.0, .0, .34, .3), (.62, .8, .86, .7), (1, 1, 1, 1), (1, .96, .94, .8), (.5, .66, .62, 0), (0, 0, 0, 0))
TUFT = ["..cdd..", ".ccccd.", "bbccccd", "abbbbcc", ".a.bb.b", "...a..."]
MOSSES = {"a": MOSS[1], "b": MOSS[2], "c": MOSS[3], "d": MOSS[4]}
CLODS = ((".34.", "2333", "1223", ".11."), (".33", "223", "11."), ("33", "22"))
SOIL = {str(i): c for i, c in enumerate(EARTH)}


def root(s, side, pts, width, grown):
    """One root as far as it has grown, thick at the foot, its tip curling."""
    path = curve(*((64 + side * x, 73 - y) for x, y in pts), steps=14)
    path = path[:max(int(len(path) * grown), 2)]
    n = len(path) - 1
    m = R.empty(s.w, s.h)
    for i, (x, y) in enumerate(path):
        m |= s.ell(x, y, *(2 * [max(width / 2 * (1 - (i / n) ** 1.5 * .8), 1.1)]))
    m &= s.rect(1, 1, 126, 72)
    s.solid(m, BARK, (1, 2, 3, 4), outline=BARK[0], cuts=(.3, .58, .88))
    if width > 6 and n > 20:                                     # two long grooves in the bark
        for k, (a, b) in enumerate(((.12, .42), (.5, .72))):
            part = path[int(n * a):int(n * b)]
            s.put(stroke(s, [(x - 1 + k, y) for x, y in part], 1) & R.erode(m), BARK[1])
    return path


def rootquake(s, f):
    grow = GROW[f]
    reach = (22, 44, 54, 54, 50, 46)[f]
    for side in (-1, 1):
        for (pts, width), g in zip(ROOTS, grow):
            if not g:
                continue
            path = root(s, side, pts, width, g)
            if width > 6 and f in (2, 3):
                x, y = path[int(len(path) * (.48 if width > 9 else .4))]
                s.stamp(TUFT if side > 0 else [r[::-1] for r in TUFT], x - 3 + side, y - 4 + (f == 3), MOSSES)
        ground(s, side, reach, f)
        for k, (x, y, ty) in enumerate(((19, 8, 0), (30, 16, 1), (42, 10, 0), (24, 27, 2), (50, 20, 1))):
            rise = ((), (0.5, .6, .6, .5, .4), (1, 1.1, 1.2, 1.1, 1), (1.1, .8, .8, 1.1, .7), (.4, .2, .2, .5, .2),
                    (.05, .03, .04, .02, .05))[f]
            if rise:
                art = CLODS[(ty + f // 3) % 3]
                s.stamp(art, 64 + side * min(x + f * 1.5, 52) - 2, 73 - len(art) - (y + 16) * rise[k], SOIL)


def ground(s, side, reach, f):
    """The ripple in the floor: low heaps of soil, the outermost one runs ahead."""
    heaps = (((14, 5, 9),), ((12, 4, 8), (28, 5, 10), (40, 6, 7)), ((14, 4, 8), (32, 4, 9), (49, 6, 8)),
             ((14, 3, 8), (33, 3, 8), (50, 4, 7)), ((15, 3, 7), (34, 3, 7)), ((15, 2, 6), (34, 2, 5)))[f]
    for x, h, w in heaps:
        m = s.blob([(64 + side * (x - w), 73), (64 + side * (x - w * .4), 73 - h * .8), (64 + side * (x + w * .3), 73 - h),
                    (64 + side * (x + w * .8), 73 - h * .35), (64 + side * min(x + w, reach), 73.5)]) & s.rect(1, 1, 126, 72)
        s.put(m, EARTH[2])
        s.put(m & ~R.shift(m, 0, 1), EARTH[4])
        s.put(m & s.rect(0, 72, 127, 72), EARTH[1])


# --- rime thistle ----------------------------------------------------------------------------
THORNS = ((-84, 1.0, 0), (-46, .8, 1), (-12, 1.0, 0), (28, .84, 1), (62, 1.0, 0), (98, .8, 1), (138, 1.0, 0),
          (176, .8, 1), (214, .94, 0), (246, .76, 1))


def thistle_leaf(s, deg, r0, r1, w, curl, barbed):
    """A blunt leaf with rounded lobes along both sides: dark half, light half, pale rib."""
    m = petal(s, 56, 56, deg, r0, r1, w, belly=.6, curl=curl)
    ln = r1 - r0
    if barbed:
        for at, size in ((.3, .62), (.56, .7)):
            for side in (-1, 1):
                x, y = kit.polar(56, 56, r0 + ln * at, deg)
                m |= petal(s, x, y, deg + side * 48, 0, w * size, w * .42, belly=.6)
    s.put(m, FROST[3])
    ax, ay = kit.polar(0, 0, 1, deg)
    X, Y = R.grid(s.w, s.h)
    under = np.round((X - 56) * -ay + (Y - 56) * ax, 6) * (1 if ax >= 0 else -1) > 0.5
    s.put(m & under, FROST[2])
    s.put(lit(m) & ~under, FROST[4])
    if ln > 14:
        rib = [kit.polar(56, 56, r0 + ln * t / 20, deg) for t in range(2, 16)]
        s.put(stroke(s, rib, 1.0) & R.erode(m), FROST[5])


def rime_thistle(s, f):
    r0, r1, w = ((3, 19, 7), (6, 41, 11), (14, 48, 14), (24, 48, 12), (34, 48, 8), (41, 48, 4))[f]
    for deg, k, small in THORNS:
        if f == 5 and small:
            continue
        out = r1 * (k if f < 4 else (k + 1) / 2)
        thistle_leaf(s, deg, r0 + small * 2, out, w * (.72 if small else 1), (0, 1, 2, 3, 3, 2)[f],
                     f in (1, 2, 3) and not small)
    if f < 2:
        s.put(s.ell(56, 56, 7 - f, 7 - f), FROST[4])
        s.put(s.ell(56, 56, 4 - f, 4 - f), FROST[5])


# --- gyre cut --------------------------------------------------------------------------------
def gyre_cut(s, f):
    a = f * 60 - 30
    ring = dict(squash=.88, tilt=-14)
    blade(s, 44, 44, 38, a - 170, a, 5.4, STEELY, lead=.78, back=(12, VEIL), **ring)
    blade(s, 44, 44, 35, a + 62, a + 158, 5, STEELY, tones=(2, 3, 4), lead=.75, **ring)
    s.put(sweep(s, 44, 44, 27, a - 120, a - 20, 2.4, .8, **ring), STEELY[3])
    s.put(sweep(s, 44, 44, 25, a + 85, a + 130, 2, .8, **ring), fx.a(STEELY[3], SMEAR))


# --- spore veil ------------------------------------------------------------------------------
# angle, distance and radius of every puff, back to front: big ones low and at the sides, small ones between
LOBES = ((-98, 25, 14), (-62, 28, 10), (-142, 29, 10), (-28, 24, 15), (202, 23, 16), (12, 30, 9), (166, 30, 9),
         (40, 25, 14), (136, 26, 13), (70, 30, 9), (104, 24, 15))
PODS_ART = ([".344.", "34454", "33444", "23334", ".223."], [".44.", "3454", "2344", ".33."], ["45", "34"])
PODS = {str(i): c for i, c in enumerate(SPORE)}


def spore_veil(s, f):
    lobes = [(*kit.polar(48, 48, d + kit.wave(f, 6, k * .31, 1.1), deg + kit.wave(f, 6, k * .19, 2)),
              r + kit.wave(f, 6, k * .43, .8)) for k, (deg, d, r) in enumerate(LOBES)]
    masks = [s.ell(x, y, r, r) for x, y, r in lobes]
    cloud = np.logical_or.reduce(masks) | s.ell(48, 48, 26, 26)
    outer = ~s.ell(48, 48, 25, 23)
    s.put(cloud, fx.a(SPORE[2], VEIL))
    for (x, y, r), m in zip(lobes, masks):                       # every puff covers the ones behind it
        s.put(m & outer, fx.a(SPORE[2], VEIL))
        cap = m & outer & ~s.ell(x - 1.5, y + 3, r, r)
        s.put(cap & R.dilate(R.erode(cap), diag=True), fx.a(SPORE[3], SMEAR))
    edge = rim(cloud)
    s.put(edge, fx.a(SPORE[3], SMEAR))
    for (deg, _, _), (x, y, r) in zip(LOBES, lobes):             # the rim line thins out between the puffs
        top = -.35 if -180 < deg < 0 or deg > 180 else .2
        s.put(edge & sweep(s, x, y, r + 1, deg - 52, deg + 46, 5, .5), SPORE[4 if top < 0 else 3])
        s.put(rim(cloud, 2) & sweep(s, x, y, r, deg - 30, deg + 24, 4, .5) & ~edge, SPORE[3 if top < 0 else 2])
    for k, (x, y) in enumerate(((31, 35), (62, 31), (56, 41), (60, 61), (35, 58), (43, 67))):
        x, y = x + kit.wave(f, 6, k * .3, 2), y + kit.wave(f, 6, k * .27 + .2, 2)
        s.stamp(PODS_ART[k % 3], x, y, PODS)


# --- glare burst -----------------------------------------------------------------------------
RAYS = ((-90, 1.0), (-40, .9), (10, 1.0), (62, .9), (112, 1.0), (164, .92), (216, .96))


def light_petal(s, deg, r0, r1, w):
    """A round-tipped petal, pointed at the lantern."""
    ln = r1 - r0
    return s.blob(kit.xform([(r0, 0), (r0 + ln * .4, -w * .26), (r0 + ln * .74, -w * .5), (r1 - 1, -w * .3), (r1, 0),
                             (r1 - 1, w * .3), (r0 + ln * .74, w * .5), (r0 + ln * .4, w * .26)], (48, 48), deg))


def glare_burst(s, f):
    r0, r1, w = ((2, 18, 10), (4, 40, 19), (5, 40, 20), (6, 40, 20), (8, 40, 19), (0, 39, 0))[f]
    for k, (deg, size) in enumerate(RAYS):
        out = r1 * size
        if f < 5:
            m = light_petal(s, deg, r0, out, w)
            tip = m & ~s.ell(48, 48, *(2 * [out * (.1, .1, .5, .68, .84)[f]]))
            if f < 2:
                s.put(m, GOLD[3])
                s.put(R.erode(m), GOLD[4])
                s.put(light_petal(s, deg, r0 + f * 14, out - 5, w * .14), GOLD[5])
            else:                                                # the light runs out into the tips
                s.put(m & ~s.ell(48, 48, *(2 * [(14, 21, 29)[f - 2]])), fx.a(GOLD[3], VEIL))
                left = tip & rim(m, (4, 3, 2)[f - 2])
                s.put(left, GOLD[3])
                s.put(left & rim(m, (3, 2, 1)[f - 2]) & ~rim(m) | left & (f == 4), GOLD[4])
                if f == 2:
                    s.put(light_petal(s, deg, 20, out - 6, 4), GOLD[5])
        else:
            dot(s, *(v - 1 for v in kit.polar(48, 48, out, deg)), GOLD[4], 2, 3 - k % 2)
        gap = deg + 25                                           # thin rays between the petals
        a, b = ((10, 16), (17, 34), (27, 38), (33, 40), (0, 0), (0, 0))[f]
        if b and k % 2 == 0:
            s.put(stroke(s, [kit.polar(48, 48, a + (b - a) * t / 12, gap) for t in range(13)], 3 if f < 3 else 2, .3), GOLD[3])
    if f < 2:
        s.put(s.ell(48, 48, 6, 6), GOLD[4])
        s.put(s.ell(48, 48, 4, 4), GOLD[5])


VFX = {
    "ability_cinder_bolt": entry((32, 16), (23, 8), 4, 14, True, "shot, turned along its flight; hit radius 6", cinder_bolt),
    "ability_moonhook": entry((24, 24), (12, 12), 4, 20, True, "spinning shot; hit radius 8", moonhook),
    "ability_rootquake": entry((128, 80), (64, 64), 6, 18, False, "area, radius 54; the floor is row 72", rootquake),
    "ability_rime_thistle": entry((112, 112), (56, 56), 6, 18, False, "area, radius 48", rime_thistle),
    "ability_gyre_cut": entry((88, 88), (44, 44), 6, 20, True, "whirl round the player, radius 36", gyre_cut),
    "ability_spore_veil": entry((96, 96), (48, 48), 6, 8, True, "lingering cloud, radius 40", spore_veil),
    "ability_glare_burst": entry((96, 96), (48, 48), 6, 20, False, "the lure bursts, radius 40", glare_burst),
}
