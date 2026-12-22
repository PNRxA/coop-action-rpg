"""Hushpiper (40x40): a gaunt hooded piper in three layers of torn rose cloth, with a bone mask and a
bone pipe almost as long as itself.

The cloth layers hang from the neck point, each with its own jagged hem; a hem can trail (`sway`),
spread (`flare`) and rise (`up`), so the rags follow the body, blow out in the burst and fold into
the heap of the collapse. The pipe is given by its mouth end, an angle and where the hands hold it.
The two lightest tones stay on tiny planes: lanterns push them to white.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw.gale_kit import PLUME, ROSE, WISP, add

CELL = 40
GROUND = 39             # first row below the drawn feet (the outline lies on it)
B = K.BONE
C = K.hx("8cf4e4")      # bright enough for enemies.glow_overlay
HOT = K.hx("aafff6")    # the palest tone that glows by itself
PIPE = 20.0

# (half width at the neck, hem left, hem right, hem below the neck, tones, teeth of the hem from
# front to back: (place 0..1, drop))
UNDER = (4.0, -8.6, 7.4, 17.6, (0, 1, 1), ((1, 0), (0.86, 3), (0.74, 0.4), (0.6, 3.2), (0.46, 0.2), (0.3, 3.4),
                                           (0.16, 0.6),
                                          (0, 2.4)))
ROBE = (4.6, -8.2, 7.6, 15.2, (1, 2, 2), ((1, 1.6), (0.88, -1.4), (0.7, 2.6), (0.56, -0.8), (0.36, 3.6), (0.2, -0.4),
                                         (0, 3.0)))
CAPE = (4.6, -7.4, 7.2, 7.4, (2, 3, 3), ((1, 1.2), (0.84, -1.4), (0.62, 2.8), (0.44, -0.6), (0.18, 3.0), (0, -0.6)))

# a long face without a mouth: hollow eyes, two stripes of rose paint under them
MASK = ("..bccb.",
        ".bccccb",
        "bbccccc",
        "bkkcckk",
        "bkeckke",
        "bkkcckk",
        ".brccrb",
        ".brccrb",
        "..bccb.",
        "...bb..")
SHUT = MASK[:3] + ("bbccccc", "bkkcckk", "bbbccbb") + MASK[6:]
# the rags at the peak of the burst, beside the neck: both sides torn out by the blast
BLAST = {"under": ((-4, 3), (-9, 4), (-17, 3.4), (-11.4, 7), (-18, 11.4), (-10.6, 11), (-13.6, 17), (-6, 13.6),
                   (-3, 18), (0.4, 14),
                   (4, 18), (6, 13.4), (12.6, 16.4), (9.6, 11), (16.4, 10.4), (10.6, 7), (15.6, 2.6), (9, 4), (5, 2)),
         "robe": ((-4, 1.4), (-8, 1), (-14.6, -2), (-10.6, 3.4), (-16, 6.4), (-8.6, 7), (-10, 12.4), (-4, 9.6),
                  (-0.6, 13.6),
                  (3, 9.6), (8, 12), (7, 7), (13.6, 6), (8.8, 3), (13, -1.6), (7, 0.6), (4, 0)),
         "cape": ((-3, -0.4), (-6.4, -1.4), (-11.4, -5), (-9, 0.4), (-12, 3), (-6, 4), (-4, 8), (0, 5), (4, 7.4),
                  (5.6, 3.4),
                  (10, 2.4), (7, -0.4), (8.6, -3.4), (4, -1.4))}


def layer(s, neck, shape, sway=0.0, flare=0.0, up=0.0, sh=0.0):
    """One tier of torn cloth. sh lifts the front shoulder."""
    half, left, right, drop, tones, teeth = shape
    x, y = neck
    left, right, drop = left - flare, right + flare, drop - up
    hem = [(x + left + (right - left) * u + sway, min(y + drop + d, GROUND)) for u, d in teeth]
    top = [(x - half, y + 1.4), (x - half * 0.4, y - 0.6), (x + half * 0.7, y - 0.8 - sh),
           (x + half + 0.8, y + 1.2 - sh)]
    bulge = [(x + right * 0.86 + sway * 0.25, y + drop * 0.42 - sh)]
    back = [(x + left * 0.92 + sway * 0.25, y + drop * 0.42)]
    m = s.poly(top + bulge + hem + back)
    add(s, m, ROSE[0])
    s.put(m, ROSE[tones[1]])
    cx = x - 1.6 + sway * 0.5
    s.put(m & s.poly([(x - half - 9 - flare, y - 2), (x - 2.4, y - 2), (x - 2.6, y + drop * 0.4),
                      (cx - 1.6, y + drop + 6),
                      (x + left - 9, y + drop + 6)]), ROSE[tones[0]])
    if tones[2] != tones[1]:
        s.put(m & s.poly([(x + 2, y - 3), (x + 9, y - 3), (x + 9, y + 1.4), (x + 2, y + 0.6)]), ROSE[tones[2]])
    for (hx, hy), (_, d) in list(zip(hem, teeth))[1:-1]:        # a fold runs up from every notch
        if d < 1:
            s.put(s.line((hx, hy - 1), (hx + (x - hx) * 0.28, hy - drop * 0.36)) & m, ROSE[max(tones[0] - 1, 0)])
    return m


def tidy(s):
    """Single stray pixels take the commonest colour around them. Eyes, pipe holes and ink stay."""
    a = s.rgba.copy()
    keep = [tuple(c) for c in (C, HOT, WISP[3], B[0], K.INK)]
    for y in range(1, s.h - 1):
        for x in range(1, s.w - 1):
            c = tuple(a[y, x])
            near = [tuple(a[y + j, x + i]) for j in (-1, 0, 1) for i in (-1, 0, 1) if (i or j) and a[y + j, x + i, 3]]
            if c[3] and c not in keep and c not in near:
                near = [n for n in near if n not in keep] or [K.INK]
                s.rgba[y, x] = max(sorted(set(near)), key=near.count)


def feet(s, a, b):
    for x, y, tone in ((b[0], b[1], 1), (a[0], a[1], 2)):
        m = s.rect(x - 1, 34, x, y) | s.rect(x - 1, y - 1, x + 2, y)
        add(s, m)
        s.put(m, B[tone])


def hood(s, at, deg=0.0, tail=0.0):
    p = lambda *q: K.xform(q, at, deg)
    m = s.blob(p((5.0, -5.0), (1.0, -7.4), (-3.4, -6.8), (-7.6 - tail * 0.3, -6.0 + tail), (-10, -2.4 + tail * 1.6),
                 (-7.8, -2.6 + tail * 0.8), (-5.8, 1.0), (-5.6, 5.0), (0, 6.4), (5.2, 4.6), (5.8, 0)))
    add(s, m, PLUME[0])
    s.put(m, PLUME[1])
    s.put(m & s.blob(p((6, -5), (1.4, -9), (-3.4, -8.2), (-9, -7 + tail), (-9.6, -4.6 + tail * 1.2), (-5.4, -4.6),
                       (0, -4.4),
                       (3.4, -3))), PLUME[2])
    s.put(m & s.blob(p((4.4, -6), (1.2, -9), (-3.4, -8.4), (-4.4, -6.6), (0, -6.6))), PLUME[3])
    s.put(m & s.ell(*p((2.4, 0.4))[0], 4.8, 5.6), PLUME[0])


def mask(s, at, look="on"):
    x, y = int(math.floor(at[0])) - 3, int(math.floor(at[1])) - 5
    art = SHUT if look == "shut" else MASK
    m = s.px(*[(x + i, y + j) for j, row in enumerate(art) for i, ch in enumerate(row) if ch != "."])
    add(s, m, K.INK)
    e = {"on": C, "hot": HOT, "dim": WISP[3], "shut": K.INK}[look]
    s.stamp(art, x, y, {"b": B[2], "c": B[3], "k": K.INK, "e": e, "r": ROSE[2]})


def pipe(s, at, deg, length=PIPE, lit=0):
    """The pipe from its mouth end: a long bone with a knuckle, holes and a flared bell.
    lit 1: the holes glow, 2: the bell burns too. Returns the point at a distance along it."""
    p = lambda *q: K.xform(q, at, deg)
    m = s.poly(p((0, -1.0), (length - 5, -1.2), (length - 1, -2.8), (length, -2.8), (length, 2.8), (length - 1, 2.8),
                 (length - 5, 1.2), (0, 1.0)))
    m |= s.ell(*p((5.5, 0))[0], 1.7, 1.7)
    add(s, m, K.INK)
    s.put(m, B[3])
    low = R.shift(m, 0, 1) & m & ~R.shift(m, 0, -1)
    s.put(low, B[2])
    s.put(m & s.poly(p((length - 1.6, -4), (length + 1, -4), (length + 1, 4), (length - 1.6, 4))), (B[4], B[4], C)[lit])
    for d in (8.4, 11.0, 13.6):
        s.put(s.px(*p((d, 0))) & m, (B[0], C, C)[lit])
    return lambda d: p((d, 0))[0]


def arm(s, a, hand, bend=2.0, near=True):
    """A thin sleeve with a hanging elbow, from the shoulder to a bony hand."""
    mid = ((a[0] + hand[0]) / 2, (a[1] + hand[1]) / 2 + bend)
    m = s.limb([a, mid, hand], 2.0, 1.2)
    add(s, m, ROSE[0])
    s.put(m, ROSE[2 if near else 1])
    if near:
        s.put(m & ~R.shift(m, 0, 1) & R.shift(m, 1, 0), ROSE[3])
    x, y = int(math.floor(hand[0])), int(math.floor(hand[1]))
    h = s.rect(x - 1, y - 1, x, y + 1) | s.rect(x + 1, y - 1, x + 1, y)
    add(s, h, K.INK)
    s.put(h, B[2 if near else 1])


def note(s, x, y, big=True):
    """A note of the tune: a stem with a flag and a round foot."""
    s.stamp((".ww", ".w.", "cc.", "cc.") if big else ("cc", "cc"), x, y, {"c": C, "w": WISP[5]})


def piper(neck=(19.6, 17), head=(0, 0), tilt=0.0, sway=(0, 0, 0), flare=(0, 0, 0), up=(0, 0, 0), look="on",
          at=(26, 17.4),
          deg=62.0, hold=(4.5, 9.0), foot=((17, 38), (23, 38)), tail=0.0, lit=0, sh=0.0, bend=(2.0, 3.0), length=PIPE,
          raised=False, blast=0.0):
    """head: offset of hood and mask from the neck; at, deg: the pipe; hold: where the far and the
    near hand grip it. sway, flare and up are given per layer (under, robe, cape). raised: the far
    arm goes up behind the head. blast: size of the rags torn out by the burst (0: they hang)."""
    s = K.Spr(CELL)
    feet(s, *foot)
    x, y = neck
    hx, hy = x + 1.4 + head[0], y - 3.4 + head[1]
    q = lambda d: K.polar(*at, d, deg)
    far = ((x + 4.4, y + 3.6 - sh), q(hold[0]), bend[0], False)
    if blast:
        for name, tone in (("under", 0), ("robe", 1), ("cape", 2)):
            m = s.poly(K.xform(BLAST[name], neck, 0, blast, blast)) & s.rect(1, 0, CELL - 2, GROUND - 1)
            add(s, m, ROSE[0])
            s.put(m, ROSE[tone])
            s.put(m & s.poly(K.xform(((-3, -2), (12, -9), (12, 2), (2, 3.6)), neck, 0, blast, blast)), ROSE[tone + 1])
    else:
        for shape, a, b, c in zip((UNDER, ROBE), sway, flare, up):
            layer(s, neck, shape, a, b, c)
        layer(s, neck, CAPE, sway[2], flare[2], up[2], sh)
    if raised:
        pipe(s, at, deg, length, lit)
        arm(s, *far)
    hood(s, (hx, hy), tilt, tail)
    mask(s, (hx + 2.6 - tilt * 0.03, hy + 1.8 + tilt * 0.04), look)
    if not raised:
        pipe(s, at, deg, length, lit)
        arm(s, *far)
    arm(s, (x - 2.6, y + 4.4), q(hold[1]), bend[1])
    tidy(s)
    return s


def idle(i):
    b, late = (0, 0, 1, 1)[i], (1, 0, 0, 1)[i]
    w = K.wave(i, 4)
    return piper((19.4, 18 + b), (0.4, 0.8 + late - b), sway=(w, K.wave(i, 4, 0.25), 0), at=(25.6, 21.4 + late),
                 deg=70, length=17.6,
                 tail=late * 0.8)


def walk(i):
    b = (0, 1, 0, 0, 1, 0)[i]
    fx = ((14, 26), (17, 23), (21, 19), (25, 15), (22, 18), (18, 22))[i]
    fy = ((38, 38), (38, 36), (38, 37), (38, 38), (36, 38), (37, 38))[i]
    return piper((19.8, 18.4 + b), (1, 0.8), 6, sway=(-1.2 + K.wave(i, 6), -1.0 + K.wave(i, 6, 0.17), -1),
                 at=(26.4, 21.4 + b), deg=72 + K.wave(i, 6, 0.2, 3), foot=((fx[0], fy[0]), (fx[1], fy[1])), length=17,
                 tail=-1.0 + K.wave(i, 6, 0.3))


def play(i):
    w, lag = K.wave(i, 4), K.wave(i, 4, 0.25)
    s = piper((17.4 + w * 1.4, 17), (-0.6, 0), -14, sway=(-w * 1.6, -lag * 1.6, 0), flare=(0.6, 1.0, 1.2),
              up=(0, 0.6, 1.4),
              at=(22.0 + w, 19.0), deg=-50 + w * 4, hold=(4.6, 8.6), lit=2, sh=1.6, tail=3.0 + lag, bend=(3.4, 4.0),
              length=18.5)
    for k in range(2):
        t = (i + k * 2) % 4
        note(s, (28, 25, 22, 18)[t], (4, 2, 2, 1)[t], t < 2)
    return s


def frames():
    hush = [piper((18.0, 23), (0.6, -0.6), 10, sway=(-1, -1, 0), flare=(2.4, 2.0, 1.4), up=(4, 4.4, 1.6), look="hot",
                  at=(29, 10), deg=-163, hold=(4, 13), lit=2, sh=1.6, tail=1, bend=(0, 0), foot=((13, 38), (26, 38)),
                  raised=True)]
    for k in (0, 1):
        s = piper((19.4, 20 - k), (2.0, 0.6), 12, look="on" if k else "hot", at=(30.6, 18.4), deg=86, hold=(4, 8.4),
                  lit=2 - k, tail=(-5, -4)[k], foot=((14, 38), (25, 38)), blast=(0.88, 1.0)[k])
        burst(s, k)
        hush.append(s)
    rec = [piper((20.4, 22), (2.0, 2.0), 18, flare=(1, 1.4, 0.6), up=(3, 4.4, 1), look="dim", at=(31.4, 18.6), deg=90,
                 hold=(3.4, 7.4), tail=2),
           piper((20.2, 19.6), (1.4, 1.0), 10, sway=(0.6, 0, 0), flare=(0.4, 0.6, 0), up=(2, 2, 0), look="dim",
                 at=(30, 18.4), deg=82, hold=(4, 8.4), tail=1)]
    hurt = [piper((17.4, 17), (-2.4, -0.4), -20, sway=(3, 2.4, 1.4), flare=(0, 1, 1), look="shut", at=(20, 26), deg=-14,
                  hold=(8, 3), tail=-3, foot=((16, 38), (24, 37)), length=17.5)]
    return {"idle": [idle(i) for i in range(4)], "walk": [walk(i) for i in range(6)],
            "play": [play(i) for i in range(4)],
            "hush": hush, "recover": rec, "hurt": hurt, "death": deaths()}


def burst(s, k):
    """The slam: air torn off the floor, a claw of it on either side."""
    for q in ((((33, 37), (36.6, 34), (36.8, 29.6)), ((2.6, 29.6), (3.4, 34), (7, 37))),
              (((35, 37), (37.4, 32), (36.4, 25)), ((3.4, 25), (2.4, 32), (5, 37))))[k]:
        m = s.limb(q, 1.3, 0.9) & ~R.dilate(s.alpha)
        s.put(m, (C, WISP[4])[k])


def deaths():
    out = [piper((18, 20), (-2, 0), -24, sway=(2, 2, 1), flare=(1, 1.4, 1), up=(2, 2.4, 0), look="shut", at=(18, 30),
                 deg=-32,
                 hold=(8, 3), tail=-3, length=18)]
    # (neck, hood offset and tilt, flare, up, mask, pipe end, pipe angle, tail)
    for neck, hd, tilt, fl, up, mk, at, deg, tail in (
            ((19, 25), (-1, 0), -30, (3, 3.4, 2.4), (5, 6.4, 1.6), (27, 22), (15, 32), -16, -2),
            ((19, 29.4), (-3.4, 1.4), -44, (5, 5.4, 4), (9, 8, 2.4), (28, 27), (8, 33.6), 4, 1),
            ((18.6, 31.6), (-4.4, 3.0), -56, (6.4, 6.4, 5), (11, 9.6, 3.6), (28, 30), (7, 36), 1, 2),
            ((18.6, 32.2), (-4.4, 3.2), -56, (7, 7, 5.6), (12, 10, 4), (28, 31), (7, 36.6), 0, 2.4)):
        s = K.Spr(CELL)
        hood(s, (neck[0] + 1.4 + hd[0], neck[1] - 3.4 + hd[1]), tilt, tail)
        for shape, f, u in zip((UNDER, ROBE, CAPE), fl, up):
            layer(s, neck, shape, 0, f, u)
        pipe(s, at, deg)
        mask(s, mk, "shut")
        tidy(s)
        out.append(s)
    return out


ENEMIES = {"hushpiper": frames}
