"""Support casts and marks on the caster: two rings that carry over the whole party (lantern pulse = one
warm scalloped wave with little lanterns, quickening chime = double bell waves with chevrons), the
gathering strokes of a cast, the wisp step, the bark shell, the lure lantern and the mending ring.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import EMBER, GOLD, GREY, INK, MOSS, TEAL, WOOD
from redraw import fx_kit as fx
from redraw.fx_ability_kit import (R, SMEAR, VEIL, curve, dot, entry, orbit, stroke, sweep)

BARK = fx.BARK
BELL = kit.ramp("16303e", "2c6470", "56a6a4", "94d8c8", "cef2e0", "f6fff4")     # pale teal of the chime
KEY = {"K": INK, "p": WOOD[0], "q": WOOD[1], "r": WOOD[2], "s": WOOD[3], "t": WOOD[4],
       "e": GOLD[0], "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4], "j": GOLD[5],
       "R": EMBER[2], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5], "a": MOSS[1], "b": MOSS[2], "c": MOSS[3], "d": MOSS[4],
       "z": EMBER[1]}

# --- lantern pulse ---------------------------------------------------------------------------
# The wave is made of shallow scallops, each a piece of light of its own: angle, half width, thickness
SCALLOPS = ((-90, 24, 5), (-47, 15, 4), (-8, 21, 5), (36, 18, 4), (77, 19, 5), (121, 21, 4), (161, 15, 5), (205, 25, 4))
MOTE = ["...g...", "..g.g..", "..ghg..", ".ghihg.", "ghhhhhg", ".oywyo.", ".oywyo.", ".oywyo.", "ghhhhhg", "..ggg.."]
SMALL_MOTE = ["..g..", ".ghg.", "ghhhg", ".owo.", ".owo.", "ghhhg"]


def lantern_pulse(s, f):
    r = (26, 56, 82, 101, 112, 112)[f]
    for k, (deg, half, w) in enumerate(SCALLOPS):
        a0, a1 = deg - half, deg + half
        if f == 5:
            s.put(sweep(s, 120, 120, r, deg - half * .5, deg + half * .2, 2, .5), fx.a(GOLD[3], SMEAR))
            continue
        thick = w * (1.0, 1.1, 1.0, .9, .7)[f]
        if f < 4:
            s.put(sweep(s, 120, 120, r - 2, a0, a1, thick * 2.6, .5), fx.a(GOLD[2], VEIL))
        s.put(sweep(s, 120, 120, r, a0, a1, thick, .5), fx.a(GOLD[3], SMEAR))
        s.put(sweep(s, 120, 120, r, a0 + 2, a1 - 2, thick * .5, .5), GOLD[4])
        x, y = kit.polar(120, 120, r - 9, deg + half + 3)
        if k % 2 == 0 and f:                                     # lanterns float up in the gaps
            art = MOTE if f in (2, 3) else SMALL_MOTE
            s.stamp(art, x - len(art[0]) // 2, y - 1 - f * 2, KEY)
        elif 0 < f < 5:
            fx.glint(s, x, y, 3 if f in (2, 3) else 2)
    if f == 0:
        s.put(sweep(s, 120, 120, 12, -150, 20, 3, .6), GOLD[4])
        s.put(sweep(s, 120, 120, 12, 40, 190, 3, .6), GOLD[3])


# --- quickening chime ------------------------------------------------------------------------
CHIMES = ((-90, 25), (-30, 22), (30, 25), (90, 22), (150, 25), (210, 22))


CHEVRON_UP = ["..xx..", ".xxxx.", "xx..xx", "x....x"]
CHEVRON_SLANT = [".xxxx", ".xxxx", "...xx", "...xx", "...xx"]


def chevron(s, x, y, deg, col):
    """A little arrow head that hurries outwards, drawn for eight directions."""
    way = int(round((deg + 90) / 45)) % 8                        # 0 = up, then clockwise
    art = CHEVRON_SLANT if way % 2 else CHEVRON_UP
    for _ in range(way // 2):
        art = ["".join(row[i] for row in reversed(art)) for i in range(len(art[0]))]
    s.stamp(art, round(x - len(art[0]) / 2), round(y - len(art) / 2), {"x": col})


def quickening_chime(s, f):
    r, gap = ((28, 9), (56, 13), (82, 16), (101, 17), (112, 17), (112, 12))[f]
    for k, (deg, half) in enumerate(CHIMES):
        if f == 5:
            s.put(sweep(s, 120, 120, r, deg - half * .55, deg - half * .1, 2, .5), fx.a(GOLD[3], SMEAR))
            s.put(sweep(s, 120, 120, r - gap, deg, deg + half * .5, 2, .5), fx.a(BELL[3], SMEAR))
            continue
        w = (3, 4, 4, 3.4, 2.6)[f]
        if f < 4:
            s.put(sweep(s, 120, 120, r - 1, deg - half, deg + half, w * 2, .5), fx.a(GOLD[2], VEIL))
        s.put(sweep(s, 120, 120, r, deg - half, deg + half, w, .5), GOLD[3])
        s.put(sweep(s, 120, 120, r, deg - half * .8, deg + half * .8, w * .45, .5), GOLD[4])
        s.put(sweep(s, 120, 120, r - gap, deg - half * .72, deg + half * .72, w, .5), BELL[2] if f < 4 else fx.a(BELL[2], SMEAR))
        s.put(sweep(s, 120, 120, r - gap, deg - half * .6, deg + half * .6, w * .5, .5), BELL[4])
        if f:
            for side in ((-.45, .45) if 1 < f < 4 else (0,)):
                x, y = kit.polar(120, 120, r - gap * .36, deg + half * side)
                chevron(s, x, y, deg + half * side, BELL[4] if f < 4 else BELL[3])


# --- the wind-up of a cast -------------------------------------------------------------------
def cast_gather(s, f):
    """Curved strokes wind inwards. Grey: the game gives it the colour of the ability."""
    r = (28, 22, 15, 8)[f]
    for k in range(5):
        a = k * 72 + f * 34 - 90 + (k % 2) * 9
        ln = (52, 74, 84, 80)[f] - (k % 2) * 12
        w = ((3.4, 4.4, 4.4, 3)[f]) * (1 if k % 2 == 0 else .75)
        path = orbit(32, 32, r + (2, 3, 3, 1)[f], r * .52, a - ln, a)
        s.put(stroke(s, path, w + 2, .7), fx.a(GREY[2], VEIL))
        s.put(stroke(s, path, w, .72), GREY[3])
        s.put(stroke(s, path[len(path) // 4:], w * .5, .7), GREY[4])
    for k in range(4):                                           # motes run ahead of the strokes
        x, y = kit.polar(32, 32, (27, 19, 11, 0)[f] + k % 2 * 3, k * 90 + f * 40 + 20)
        if f < 3:
            dot(s, x - 1, y - 1, GREY[4], 2, 2)
    if f == 3:
        fx.glint(s, 32, 32, 5, GREY)
        s.put(s.ell(32.5, 32.5, 3, 3), GREY[5])
    elif f == 2:
        s.put(s.ell(32, 32, 2.6, 2.6), GREY[4])


# --- wisp step -------------------------------------------------------------------------------
WISP = TEAL[:4] + [kit.hx("a8ecd4"), kit.hx("effff0")]


def figure(s):
    """The caster as a plain shape of light: hood, shoulders and open coat, two boots."""
    m = s.ell(16, 11.5, 5.6, 5.4) | s.blob([(11, 16), (21, 16), (24, 22), (23, 27), (21, 31), (11, 31), (8, 27), (9, 21)])
    m |= s.rect(10, 30, 14, 36) | s.rect(18, 30, 22, 36)
    return m & ~s.rect(15, 32, 17, 36)


def melting(s):
    """The same body, already pulled out into a leaning flame."""
    return s.ell(22.5, 15.5, 5.6, 5.2) | s.blob(
        [(25, 14), (28, 20), (24, 26), (16, 31), (8, 35), (2, 36), (7, 30), (11, 24), (16, 17)])


def light_body(s, m, hollow):
    inner = R.erode(m)
    s.put(m, WISP[3])
    s.put(m & ~R.shift(m, -1, 1), WISP[4])                       # brighter on the lit side
    s.put(inner, fx.a(WISP[3], VEIL if hollow else SMEAR))
    if not hollow:
        core = R.erode(inner)
        s.put(core, WISP[4])
        s.put(R.erode(R.erode(core)), WISP[5])


def wisp_trail(s, x0, x1, y0, y1, w):
    """The body drawn out into one bright streak with its mote in front."""
    path = curve((x0, y0), (x0 + (x1 - x0) * .4, y0 + (y1 - y0) * .75), (x1, y1), steps=16)
    s.put(stroke(s, path, w + 2, .8), fx.a(WISP[3], SMEAR))
    s.put(stroke(s, path, w, .82), WISP[4])
    s.put(stroke(s, path[8:], w * .45, .8), WISP[5])


def wisp_mote(s, x, y, r):
    s.put(s.ell(x, y, r + 1, r + 1), WISP[3])
    s.put(s.ell(x, y, r, r), WISP[4])
    s.put(s.ell(x + .4, y - .4, r * .6, r * .6), WISP[5])


def wisp_step(s, f, row):
    if row == "leave":
        if f == 0:
            light_body(s, figure(s), False)
        elif f == 1:
            light_body(s, melting(s) & s.rect(1, 1, 30, 36), False)
            wisp_trail(s, 2, 12, 26, 19, 2)
        elif f == 2:
            wisp_trail(s, 3, 24, 32, 20, 6)
            wisp_mote(s, 25, 20, 4)
            wisp_trail(s, 3, 14, 24, 21, 2)
        elif f == 3:
            wisp_trail(s, 11, 27, 23, 20, 3)
            fx.glint(s, 27, 20, 3, WISP)
            dot(s, 7, 27, WISP[3])
        else:
            fx.glint(s, 28, 19, 1, WISP)
            dot(s, 17, 20, WISP[3])
            dot(s, 9, 25, fx.a(WISP[3], SMEAR))
    elif f == 0:
        wisp_trail(s, 2, 12, 24, 21, 3)
        fx.glint(s, 13, 21, 4, WISP)
    elif f == 1:
        wisp_trail(s, 2, 16, 29, 21, 5)
        wisp_mote(s, 17, 20, 5)
        s.put(stroke(s, curve((16, 24), (17, 30), (15, 36), steps=10), 4, .3), WISP[4])
    elif f == 2:
        light_body(s, figure(s), False)
        s.put(sweep(s, 16, 21, 14, 100, 200, 3, .6), WISP[4])
        s.put(sweep(s, 16, 21, 14, -70, 20, 3, .6), WISP[4])
    elif f == 3:
        light_body(s, figure(s), True)
        dot(s, 5, 14, WISP[4])
        dot(s, 26, 24, WISP[4])
    else:
        for part in ((13, 6, 21, 10), (19, 20, 23, 28), (9, 27, 13, 36)):   # what is left of the outline
            m = figure(s)
            s.put(m & ~R.erode(m) & s.rect(*part), WISP[3])
        dot(s, 25, 9, WISP[4])
        dot(s, 5, 19, WISP[3])


# --- barkward shell --------------------------------------------------------------------------
# Plates on the ring: middle angle, half length; then how far the splinters of both torn ends fall short
# (degrees, from the inner layer to the outer one)
PLATES = ((-72, 27, (9, 3, 11, 0, 5, 9), (4, 10, 1, 7, 0, 6)), (10, 32, (5, 10, 0, 6, 1, 8), (10, 2, 8, 0, 6, 3)),
          (99, 25, (8, 1, 9, 4, 0, 7), (3, 9, 0, 8, 4, 10)), (191, 33, (9, 3, 0, 9, 2, 6), (2, 8, 4, 0, 9, 5)))
SPRIG_UP = [".dd.", "ccdd", "bcc.", "a..."]
SPRIG = (["..dd", ".ccd", "bcc.", "ab.."], SPRIG_UP, ["..d.", ".cdd", "bccd", "ab.."], SPRIG_UP)


def barkward_shell(s, f):
    """Four strips of bark hold the ring round the player and sway out of step: ridged outside, dark inside."""
    ang, dist = fx.field(s, 24, 24)
    X, Y = R.grid(48, 48)
    sun = (X - 24) * .5 - (Y - 24) * .85 > 2                     # the outer ridge that faces the light
    for k, (deg, half, start, end) in enumerate(PLATES):
        off = (ang - deg - kit.wave(f, 4, k * .25, 8) + 180) % 360 - 180
        layers = [(dist >= 15.4 + i) & (dist < 16.4 + i) & (off >= start[i] - half) & (off <= half - end[i]) for i in range(6)]
        plate = np.logical_or.reduce(layers)
        s.put(R.dilate(plate), BARK[0])
        for m, tone in zip(layers, (1, 2, 3, 2, 3, 3)):
            s.put(m, BARK[tone])
        s.put(layers[5] & sun, BARK[4])
        s.put(layers[3] & (off > -half * .55) & (off < half * .1), BARK[0])      # one long crack in the ridges
        s.put(layers[1] & (off > 0) & (off < half * .6), BARK[1])
        if k % 2:                                                # a cushion of moss on the big plates
            moss = (layers[4] | layers[5]) & (abs(off - (half * .5 if k == 1 else -half * .5)) < 9)
            s.put(moss, MOSS[2])
            s.put(moss & layers[5], MOSS[3])
    x, y = kit.polar(24, 24, 20.5, -52 + kit.wave(f, 4, 0, 8))
    s.stamp(SPRIG[f], x - 1, y - 3, KEY)


# --- glare lure ------------------------------------------------------------------------------
POST = [                            # 14 x 41, the foot in columns 1-9, the hook reaches right
    "...KKKKKK.....",
    "..KtttttsKK...",
    ".KtsrrrrsstK..",
    "KtsrKKKKKrrsK.",
    "KsrK.....KqrK.",
    "KsrK......KgK.",
    "KsrK......KKK.",
    *["KsrK.........."] * 2,
    "KhhgK.........",
    "KgffK.........",
    *["KqsrK........."] * 5,
    "KqstK.........",
    *["KqsrK........."] * 4,
    "KqrrK.........",
    *["KqsrK........."] * 5,
    "KhhgK.........",
    "KgffK.........",
    *["KqsrK........."] * 4,
    "KKqsrKK.......",
    "KqsKsrsK......",
]
LAMP = [                            # 11 x 15
    "....KgK....",
    "...KKhKK...",
    "..KghhhgK..",
    ".KghhiihgK.",
    "KffggggggfK",
    ".KoyyyyyoK.",
    "KgyywwwyygK",
    "KgywwwwwygK",
    "KgywwwwwygK",
    "KgyywwwyygK",
    ".KoyywyyoK.",
    "KffggggggfK",
    ".KghhhhhgK.",
    "..KKgggKK..",
    "....KKK....",
]
GLASS = {                           # rows 5-10 of the lamp in its last second: swells, chokes, swells
    0: [".KywwwwyK.", "KgwwwwwwwgK", "KgwwwwwwwgK", "KgwwwwwwwgK", "KgywwwwwygK", ".KyywwwyyK."],
    1: [".KzzzzzzzK.", "KgzzzRzzzgK", "KgzzRRzzzgK", "KgzzRoRzzgK", "KgzRoyoRzgK", ".KzRooooRK."],
    2: [".KoyywyyoK.", "KgoywwwyogK", "KgyywwwyygK", "KgyywwwyygK", "KgyywwwyygK", ".KoyywyyoK."],
    3: [".KzzzzzzzK.", "KgzzzzzzzgK", "KgzzzzRzzgK", "KgzzzRRzzgK", "KgzzRooRzgK", ".KzzRoRzzK."],
}
GLASS[0][0], GLASS[1][5] = ".KyywwwyyK.", ".KzRoooRzK."
CRACK = ((5, 0), (6, 1), (5, 2), (6, 3), (7, 3), (8, 2), (6, 4), (5, 5))     # a jagged line from top to bottom, one fork
# Strokes of light round the glass, two sets that take turns; offsets from the lamp's corner
RAYS = ((((11, 8), (12, 8)), ((10, 2), (11, 1)), ((5, 16), (5, 17), (5, 18)), ((10, 14), (11, 15))),
        (((12, 6), (12, 7), (12, 9), (12, 10)), ((11, 3), (12, 2), (12, 1)), ((3, 16), (2, 17)), ((8, 16), (9, 17), (9, 18))))


def glare_lure(s, f, row):
    s.stamp(POST, 13, 47 - len(POST), KEY)
    s.stamp(["..KK..", ".KccK.", "KbccdK", "KabbcK"], 9, 43, KEY)
    sway = (0, 0, 1, 1)[f] if row == "burn" else (0, 1, 0, -1)[f]
    x, y = 18 + sway, 13
    s.stamp(LAMP, x, y, KEY)
    bright = row == "burn" or f % 2 == 0
    if row == "gutter":
        s.stamp(GLASS[f], x, y + 5, KEY)
        s.put(s.px(*((x + 1 + a, y + 5 + b) for a, b in CRACK[:(4, 6, 8, 8)[f]])), EMBER[2] if bright else GOLD[3])
    if bright:
        for ray in RAYS[f % 2 if row == "burn" else 1]:
            s.put(s.px(*((x + a - sway, y + b) for a, b in ray)) & s.rect(1, 1, 30, 46), GOLD[4])


# --- mending ring ----------------------------------------------------------------------------
# A petal for each direction, drawn by hand: up, up-right, right (the others are mirrored)
UP = ["..4..", ".454.", ".454.", "34543", "34443", ".333."]
SIDE = [".33...", "34443.", "345554", "34443.", ".33..."]
SLANT = ["..344", ".3454", "34543", "3443.", ".33.."]
RINGED = ((0, -15), (12, -11), (18, 0), (12, 10), (0, 13), (-12, 10), (-18, 0), (-12, -11))
FLAME = {"3": EMBER[3], "4": EMBER[4], "5": EMBER[5]}
FLAME_B = {"3": EMBER[2], "4": EMBER[3], "5": EMBER[4]}


def petal_art(k):
    art = (UP, SLANT, SIDE, SLANT, UP, SLANT, SIDE, SLANT)[k]
    if k in (3, 4, 5):
        art = art[::-1]
    return [r[::-1] for r in art] if k in (5, 6, 7) else art


def mend_channel(s, f, row):
    other = row == "b"
    for k, (dx, dy) in enumerate(RINGED):
        art = petal_art(k)
        x, y = 24 + dx - len(art[0]) // 2, 30 + dy - len(art) // 2
        if k <= f:
            s.stamp(art, x, y, FLAME_B if (k % 2 == 0) == other and k != f else FLAME)
        else:
            m = kit.Spr(48)
            m.stamp(art, x, y, FLAME)
            s.put(m.alpha & ~R.erode(m.alpha), fx.a(EMBER[2], VEIL))
    if f == 7:                                                   # the ring closes
        for k in range(8):
            a = -68 + k * 45
            s.put(stroke(s, orbit(24.5, 30, 17, 17, a - 9, a + 9, squash=.79), 1.4), GOLD[3])
    for k in range(1 + f // 2):                                  # warm motes rise beside the player
        x = (16, 31, 20, 28)[k] + (1 if other else 0)
        y = 10 - (f * 2 + k * 3 + (1 if other else 0)) % 9
        dot(s, x, y, EMBER[4 if k % 2 else 3], 2, 2 if other else 3)


VFX = {
    "ability_lantern_pulse": entry((240, 240), (120, 120), 6, 10, False, "healing wave, radius 112", lantern_pulse),
    "ability_quickening_chime": entry((240, 240), (120, 120), 6, 10, False, "speed wave, radius 112", quickening_chime),
    "cast_gather": entry((64, 64), (32, 32), 4, 16, False, "wind-up of a cast; grey, tinted by the game", cast_gather),
    "ability_wisp_step": entry((32, 40), (16, 37), 5, 16, False, "anchor = feet; the body leaves / arrives as light",
                               wisp_step, ("leave", "arrive")),
    "barkward_shell": entry((48, 48), (24, 24), 4, 6, True, "round the chest of a shielded player", barkward_shell),
    "ability_glare_lure": entry((32, 48), (16, 46), 4, 8, True, "planted lantern, anchor = foot; gutter = last second",
                                glare_lure, ("burn", "gutter")),
    "mend_channel": entry((48, 48), (24, 45), 8, 1, False, "frame = progress in eighths; rows = two flicker states",
                          mend_channel, ("a", "b")),
}
