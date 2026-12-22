"""Specials of the weapon families and the relics' golden crescent. Steel sweeps share the pale blade ramp,
each family has its own gesture: sword = flying crescent, axe = one broad circle, rapier = three crossing
lines, spear = a bow wave, hammer = slabs out of the floor, staff = a ring of flames.
"""
from __future__ import annotations

import artkit as kit
from artkit import EARTH, EMBER, GOLD, STONE
from redraw import fx_kit as fx
from redraw.fx_ability_kit import SMEAR, VEIL, blade, curve, dot, entry, orbit, stroke, sweep

STEELY, DUST = fx.STEELY, fx.DUST
BRASS = kit.ramp("3a2440", "7a4a48", "b98652", "e6c078", "f6e6b0", "fff8dc")      # the axe's warm steel


def streak(s, x0, x1, y, w, body, core=None):
    """A level speed line, thickest near its front: rows get shorter away from the middle one."""
    ln = x1 - x0
    for d in range(1 - w, w):
        s.put(s.rect(x0 + ln * abs(d) * .3, y + d, x1 - ln * abs(d) * .1, y + d), body)
    if core:
        s.put(s.rect(x0 + ln * .3, y, x1 - 1, y), core)


# --- flying crescents ------------------------------------------------------------------------
def crescent_wave(s, f):
    grow = (0, 6, 9, 4)[f]
    blade(s, 14, 16, 13, -76 - grow, 76 + grow, (7, 8, 8, 7)[f], STEELY, lead=(.38, .5, .62, .5)[f], back=(12, VEIL))
    s.put(sweep(s, 8 - f % 2, 16, 10.5, -58, 58, 2.4, .5), STEELY[2])
    x = (3, 1, 2, 4)[f]                                          # torn ends of air behind it
    for y, ln in ((7, 8), (16, 6 + f % 2 * 2), (25, 7)):
        streak(s, x, x + ln, y, 1, fx.a(STEELY[3], SMEAR))


def brim_wave(s, f):
    blade(s, 10, 12, 9.6, -78, 78, 5.8, GOLD, lead=.5, back=(8.4, VEIL))
    s.put(sweep(s, 5 - f % 2 * .5, 12, 8, -46, 46, 2, .5), GOLD[2])
    x, y = kit.polar(10, 12, 8.6, (-56, -20, 20, 56)[f])         # a glint runs down the edge
    fx.glint(s, x, y, 2 if f in (1, 2) else 1)


# --- earthsplitter ---------------------------------------------------------------------------
SLAB = [                            # 13 x 21: a squared slab, its slanting top and front face in the light
    "........445..",
    "......444455.",
    "....44444433.",
    "..4444433333.",
    "..2222333333.",
    "..2222233333.",
    "..2222233333.",
    "..1222223333.",
    "..1222221333.",
    "..1122211333.",
    "..1221122333.",
    ".11222222333.",
    ".11222222333.",
    ".12222222333.",
    ".12222222331.",
    ".12222221133.",
    "112222112333.",
    "112211222333.",
    "112222222333.",
    "112222222333.",
    "112222222333.",
]
STONES = {str(i): c for i, c in enumerate(STONE)}
LOW = 31                            # first row under the floor line


def earthsplitter(s, f):
    floor = s.rect(1, 1, 30, LOW - 1)
    # three slabs, 9 px apart: the front one breaks out, the middle one stands, the last one sinks
    rises = (3, 9, 16, 20, 21, 20, 17, 13, 8, 4, 1, 0)           # height out of the floor by age (frames)
    for k in (2, 1, 0):
        up = rises[f + k * 4]
        x = 18 - round((f + k * 4) * 2.2)
        if up:
            s.stamp(SLAB, x, LOW - up, STONES, clip=floor)
    seam = curve((2, 30), (10, 29.4), (18, 30), (28, 29.4), steps=8)        # warm light in the crack
    s.put(stroke(s, seam, 3, .75) & floor, GOLD[2])
    s.put(stroke(s, seam[4:], 1.6, .75) & floor, GOLD[4])
    for k, (x, y, w) in enumerate(((28, 24, 2), (26, 15, 2), (15, 5, 3), (4, 17, 2))):
        lift = (0, 3, 4, 2)[(f + k) % 4]
        dot(s, x - (f + k) % 4, y - lift, EARTH[4] if k % 2 else STONE[4], w, 2)
    s.put(s.ell(27.5, 29, 3.5 - f % 2, 2.4) & floor & ~s.alpha, DUST[3])


# --- cleaving whirl --------------------------------------------------------------------------
def cleaving_whirl(s, f):
    """The axe is drawn back, then one heavy circle: the widest blade of all, brass-warm."""
    if f == 0:
        blade(s, 48, 48, 34, 118, 196, 8, BRASS, lead=.8, back=(13, VEIL))
    elif f in (1, 2):
        head, tail = ((330, 135), (520, 232))[f - 1]
        blade(s, 48, 48, 41, tail, head, (14, 13)[f - 1], BRASS, tones=(2, 3, 4), lead=.84, back=((21, 19)[f - 1], VEIL))
        s.put(sweep(s, 48, 48, 40, head - 110, head - 8, 3, .8), BRASS[5])
    elif f == 3:
        blade(s, 48, 48, 41, 330, 585, 7, BRASS, tones=(2, 3, 4), lead=.8, back=(12, VEIL))
        s.put(sweep(s, 48, 48, 29, 420, 540, 2, .7), fx.a(BRASS[3], SMEAR))
    else:
        for a, b, w in (((430, 500, 4), (516, 592, 5), (610, 640, 3)), ((470, 500, 2.4), (560, 604, 3)))[f - 4]:
            s.put(sweep(s, 48, 48, 41, a, b, w, .7), BRASS[3 if f == 4 else 2])
            s.put(sweep(s, 48, 48, 41, a + 12, b - 4, 1.4, .7), BRASS[4 if f == 4 else 3])


# --- ember burst -----------------------------------------------------------------------------
FLAMES = ((-96, 1.0), (-46, .8), (-4, .96), (38, .78), (84, 1.0), (128, .84), (172, .98), (218, .8))


def lick(s, deg, r0, r1, w, curl, part=1.0):
    """A soft flame: round at the foot, leaning over clockwise into a curled tip."""
    ln = r1 - r0
    path = curve((r0, -curl * .1), (r0 + ln * .4, -curl * .22), (r0 + ln * .8, curl * .22), (r0 + ln * .97, curl * .9),
                 steps=12)
    path = path[:max(int(len(path) * part), 3)]
    return stroke(s, kit.xform(path, (56, 56), deg), w, .28, 1.15)


def ember_burst(s, f):
    if f == 5:
        for k, (deg, _) in enumerate(FLAMES[::2]):
            dot(s, *kit.polar(56, 56, 44 + k % 3, deg + 34), EMBER[2 + k % 2], 2, 3 - k % 2)
        return
    r0, r1, w, curl = ((5, 19, 8, 5), (15, 39, 14, 10), (27, 47, 14, 12), (35, 47, 9, 10), (41, 47, 4, 7))[f]
    flames = [(deg + f * 6, r0 + (r1 - r0) * size) for deg, size in FLAMES]
    if f == 1:                                                   # they still share one glowing foot
        for deg, _ in flames:
            s.put(stroke(s, orbit(56, 56, r0 + 1, r0 + 1, deg - 18, deg + 24), 5, .5), EMBER[2])
    dim = f == 4
    for deg, top in flames:
        s.put(lick(s, deg, r0, top, w, curl), EMBER[1 if dim else 2])
    for deg, top in flames:
        s.put(lick(s, deg, r0 + .5, top - 1, w * .66, curl * .9, .92), EMBER[2 if dim else 3])
        if not dim:
            s.put(lick(s, deg, r0 + 1, top - 1, w * .38, curl * .8, .78), GOLD[4])
        if f in (1, 2):
            s.put(lick(s, deg, r0 + 1.5, top - 1, 2, curl * .8, .62), EMBER[5])
    if f == 0:
        s.put(s.ell(56, 56, 7, 7), GOLD[4])
        s.put(s.ell(56, 56, 4.5, 4.5), EMBER[5])


# --- riposte flurry --------------------------------------------------------------------------
THRUSTS = (((5, 25), (23, 18), (41, 6)), ((5, 8), (22, 13), (41, 26)), ((4, 19), (22, 17.5), (42, 14)))


def riposte_flurry(s, f):
    k, late = divmod(f, 2)
    before = curve(*THRUSTS[k - 1])
    if late:
        s.put(stroke(s, curve(*THRUSTS[k]), 4.4, .72), fx.a(STEELY[3], SMEAR))
        s.put(stroke(s, curve(*THRUSTS[k])[8:], 2, .8), STEELY[4])
        a, b = THRUSTS[(k + 1) % 3][:2]                          # the next one is already on its way
        s.put(stroke(s, curve(a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), b)[:34], 2, .7), STEELY[2])
        return
    s.put(stroke(s, before[14:], 2, .8), fx.a(STEELY[2], SMEAR))
    path = curve(*THRUSTS[k])
    s.put(stroke(s, path, 6, .7), STEELY[2])
    s.put(stroke(s, path[3:], 4, .72), STEELY[3])
    s.put(stroke(s, path[8:], 2, .74), STEELY[5])
    fx.glint(s, *THRUSTS[k][2], 2, STEELY)


# --- lunge -----------------------------------------------------------------------------------
def lunge(s, f):
    nose, spread, w = ((46, 44, 5), (55, 64, 7), (55, 72, 5), (55, 80, 3))[f]
    if f < 3:
        blade(s, nose - 13, 16, 13, -spread, spread, w, STEELY, lead=.5, back=(w + 3, VEIL))
    else:
        for a, b in ((-78, -34), (30, 80)):
            s.put(sweep(s, nose - 13, 16, 12.5, a, b, 2.6, .5), STEELY[3])
    if f:
        s.put(sweep(s, nose - 21, 16, 12, -spread, spread, 3 if f < 3 else 2, .5),
              STEELY[2] if f < 3 else fx.a(STEELY[3], SMEAR))
    lines = (((24, 42, 16, 2),), ((5, 48, 16, 2), (12, 38, 8, 2), (16, 40, 24, 2)),
             ((3, 36, 16, 2), (5, 31, 8, 2), (9, 33, 24, 2)), ((3, 17, 16, 1), (5, 13, 8, 1), (8, 19, 24, 1)))[f]
    for x0, x1, y, w in lines:
        streak(s, x0, x1, y, w, STEELY[2] if f < 2 else fx.a(STEELY[3], SMEAR), STEELY[4] if f < 3 else None)


VFX = {
    "special_crescent_wave": entry((32, 32), (16, 16), 4, 14, True, "long blade: flying crescent, hit radius 10", crescent_wave),
    "special_earthsplitter": entry((32, 32), (16, 25), 4, 16, True, "hammer: slabs run along the floor (row 30), hit radius 9",
                                   earthsplitter),
    "brim_wave": entry((24, 24), (12, 12), 4, 14, True, "relic crescent at full health, turned along its flight; hit radius 8",
                       brim_wave),
    "special_cleaving_whirl": entry((96, 96), (48, 48), 6, 24, False, "axe: one full circle, radius 40", cleaving_whirl),
    "special_ember_burst": entry((112, 112), (56, 56), 6, 20, False, "staff: ring of flames, radius 46", ember_burst),
    "special_riposte_flurry": entry((48, 32), (24, 16), 6, 20, True, "rapier: three thrusts, box 36x24", riposte_flurry),
    "special_lunge": entry((72, 32), (36, 16), 4, 20, False, "spear charge, box 36x20", lunge),
}
