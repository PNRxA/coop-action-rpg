"""The eight props of the Galewell: gust vane and streak, updraft grate and column, the Sounding
well, and three pieces of quiet scenery (windbanner, chime post, rope post).

Wind is told by cloth: every ribbon is a chain of short links of fixed length, so the same cloth
hangs limp, flutters or streams, and a travelling wave gives the free end its lag. What can be used
or matters in play (vane, grate, well) is warm and light; the scenery stays on the ramps' middle tones.
"""
from __future__ import annotations

import numpy as np

import artkit as K
from artkit import EMBER, GOLD, INK, STEEL, Spr
from redraw.gale_kit import ROPE, ROSE, SAFFRON, SAGE, SAND, WISP, add
from redraw.ruins_props import calm

R = K.R
WIND = (206, 240, 232)
FADED = K.ramp("2e1234", "4a2142", "7a3d58", "a15a68", "c0807a", "d8a792")     # sun-bleached cloth of the scenery
KEY = {"K": INK, **{str(i): SAND[i] for i in range(6)}, "a": SAGE[1], "b": SAGE[2], "c": SAGE[3], "d": SAGE[4],
       "p": ROPE[0], "q": ROPE[1], "r": ROPE[2], "s": ROPE[3], "t": ROPE[4], "u": ROPE[5],
       "R": ROSE[1], "S": ROSE[2], "T": ROSE[3], "U": ROSE[4], "V": ROSE[5],
       "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4], "j": GOLD[5],
       "o": EMBER[3], "y": EMBER[4], "w": EMBER[5],
       "G": WISP[1], "H": WISP[2], "I": WISP[3], "J": WISP[4], "W": WISP[5]}


# --- shared pieces ---------------------------------------------------------------------------
def ribbon(s, x, y, angles, step, w0, w1, ramp, fork=0.0, tones=(2, 3, 4)):
    """Cloth held at (x, y): one link of length `step` per angle (0 = to the right, 90 = down).
    Half width w0 at the pole, w1 at the free end; fork cuts a swallow tail that deep."""
    pts = [(x, y)]
    for a in angles:
        pts.append(K.polar(*pts[-1], step, a))
    n = len(angles)
    left, right = [], []
    for i, p in enumerate(pts):
        a = angles[max(i - 1, 0)] if i in (0, n) else (angles[i - 1] + angles[i]) / 2
        w = w0 + (w1 - w0) * i / n
        left.append(K.polar(*p, w, a - 90))
        right.append(K.polar(*p, w, a + 90))
    tail = [K.polar(*pts[-1], fork, angles[-1] + 180)] if fork else []
    m = R.clean(s.poly(left + tail + right[::-1]))
    add(s, m, ramp[0])
    lo, mid, hi = (ramp[t] for t in tones)
    s.put(m, mid)
    for i in range(1, n):                       # a fold turns away from the light where the cloth dips
        if angles[i] - angles[i - 1] > 9:
            s.put(m & s.poly([left[i], left[i + 1], right[i + 1], right[i]]), lo)
    s.put(m & ~R.shift(m, 0, 1), hi)
    s.put(m & ~R.shift(m, 0, -1) & R.shift(m, 0, 1), lo)
    return m


def pole(s, x, y0, y1, ramp=ROPE, tones=(2, 4)):
    m = s.rect(x, y0, x + 1, y1)
    add(s, m)
    s.put(m, ramp[tones[0]])
    s.put(m & R.shift(m, 1, 0), ramp[tones[1]])


def smear(rgba, x, y, alphas, col=WIND):
    """A vertical streak: alphas from head (top) to tail, wrapped into the sheet."""
    h = rgba.shape[0]
    for k, a in enumerate(alphas):
        yy = int(y + k) % h
        if a > rgba[yy, x, 3]:
            rgba[yy, x] = (*col, a)


# --- gust lane -------------------------------------------------------------------------------
def gust_vane(stage, f=0):
    """Three prayer ribbons on a pole at the upwind end of the lane. Limp they are one thin
    column; the warning tosses them half up; blowing, they are a comb of long level streamers."""
    s = Spr(16, 48)
    pole(s, 1, 5, 43)
    s.stamp(["KKKKK..", "K445K..", "K3334K.", "K222cbK", "KKKKKKK"], 0, 43, KEY)
    for k, (y, ramp, w0, w1) in reversed(list(enumerate(((8, ROSE, 2.7, 2.1), (19, SAFFRON, 2.2, 1.6),
                                                         (29, ROSE, 1.9, 1.3))))):
        ph = f / 4 - k * 0.27
        if stage == "idle":
            ribbon(s, 3, y, [40, 88, 94], 2.6, w0 * .85, w1, ramp, tones=(3, 4, 5))
        elif stage == "warn":
            ang = [38 + 14 * K.wave(f, 4, k * .27) + 46 * K.sin(6.2832 * (ph - i * .30)) * (.45 + .2 * i)
                   for i in range(4)]
            ribbon(s, 3, y + 1, ang, 3.1, w0, w1, ramp, fork=1.8, tones=(3, 4, 5))
        else:
            ang = [26 * K.sin(6.2832 * (ph - i * .33)) * (.4 + .2 * i) for i in range(4)]
            ribbon(s, 3, y, ang, 3.0, w0, w1, ramp, fork=2.4, tones=(3, 4, 5))
    s.stamp(["KKKK", "KiiK", "KhhK", "KKKK"], 0, 1, KEY)
    return calm(s)


def gust_streak():
    """A long stroke that thins out at both ends, with a fainter one beside it: moving air, not a
    missile."""
    a = np.zeros((6, 24, 4), np.uint8)
    for y, x0, art in ((3, 2, "11122233344444443321"), (4, 0, "1112221"), (2, 17, "122221"), (1, 6, "111222111")):
        for i, c in enumerate(art):
            a[y, x0 + i] = (*WIND, (0, 45, 90, 150, 215)[int(c)])
    return a


# --- updraft ---------------------------------------------------------------------------------
GRATE = [                                   # left half, 16 x 11: a corner stone and the slotted throat
    ".KKKK...........",
    "K3445K..........",
    "K2334K..........",
    "K2334KKKKKKKKKKK",
    "K2334K5555555555",
    "K2334K4444444444",
    "K2334KKKK4KKK4KK",
    "K1223KKKK3KKK3KK",
    "K1223KKKK3KKK3KK",
    "Kbc12K2222222222",
    "KKKKKKKKKKKKKKKK",
]


def updraft_grate(f=None):
    """A wind-worn vent between two corner stones. Off, its ribbons hang down the stones and the
    slots are black; on, the ribbons stand straight up, the slots glow and a soft arrow climbs."""
    s = Spr(32, 16)
    on = f is not None
    s.stamp(GRATE, 0, 5, KEY)
    s.stamp([r[::-1].translate(str.maketrans("1234", "2344")) for r in GRATE], 16, 5, KEY)
    slots = s.rect(6, 11, 25, 13) & np.all(s.rgba[..., :3] == np.array(INK[:3]), axis=-1)
    if on:
        for y, col in ((11, WISP[4]), (12, WISP[3]), (13, WISP[2])):
            s.put(slots & s.rect(0, y, 31, y), col)
        y = 5 - f * 1.3
        arrow = s.line((12, y + 3), (15, y), (16, y), (19, y + 3))
        s.put((arrow | R.shift(arrow, 0, 1)) & ~s.alpha, (*WIND, (150, 200, 150, 90)[f]))
    for x, side in ((5, 1), (26, -1)):
        if on:
            ang = [-90 + side * 6 + 26 * K.wave(f, 4, x * .1 + i * .3) for i in range(3)]
            ribbon(s, x, 8, ang, 2.0, 1.1, .8, ROSE)
        else:
            ribbon(s, x + side, 8, [90, 90], 2.2, 1.1, .8, ROSE)
    return calm(s)


# x, rows between two streaks of a lane (64 / whole number), phase, length, strength, broad
LANES = ((1, 32, 3, 16, 215, True), (30, 32, 21, 16, 215, True), (5, 64 / 3, 12, 11, 165, False),
         (26, 64 / 3, 2, 11, 165, False), (9, 32, 26, 13, 170, True), (22, 32, 10, 13, 170, True),
         (13, 64 / 3, 7, 9, 95, False), (18, 64 / 3, 16, 9, 95, False))


def updraft_column(f=0):
    """Rising spear heads, dense and bright at the walls, faint in the middle where bodies are. The
    engine stretches the 64 rows to the shaft's height, so everything here is a vertical stroke:
    a bright point on top and a tail that thins out below it. Each lane climbs one gap per loop."""
    a = np.zeros((64, 32, 4), np.uint8)
    for x, veil in ((0, 58), (1, 58), (2, 40), (3, 26), (4, 14)):
        a[:, [x, 31 - x]] = (*WIND, veil)
    for x, gap, phase, length, top, broad in LANES:
        for k in range(round(64 / gap)):
            y = round(phase + gap * (k - f / 6))
            tail = [int(top * (1 - i / length)) for i in range(length)]
            smear(a, x, y, tail)
            if broad:                       # shoulders below the point: an arrow, however far it is stretched
                for dx in (-1, 1):
                    smear(a, x + dx, y + 2, [int(v * .6) for v in tail[:length // 2]])
    a[:8, :, 3] = a[:8, :, 3].astype(int) * np.arange(1, 9)[:, None] // 9           # the top thins out
    return a


# --- the Sounding well -----------------------------------------------------------------------
LAMP = [
    "....KKK....",
    "...KghhK...",
    "..KghhiiK..",
    ".KgghhhiiK.",
    "KKKKKKKKKKK",
    "KhyywwwyyhK",
    "KhywwwwwyhK",
    "KhywwwwwyhK",
    "KhywwwwwyhK",
    "KhoyywyyohK",
    "KKKKKKKKKKK",
    ".KggghhhiK.",
    "..KKKKKKK..",
]
LAMP_B = [*LAMP[:5], "KhoyywyyohK", "KhyywwwyyhK", "KhywwwwwyhK", "KhywwwwwyhK", "KhyywwwyyhK", *LAMP[10:]]
def well_wall(s, lit):
    """The round wall: two courses of cut stone under a worn lip, frost at its foot."""
    wall = s.rect(5, 36, 42, 44) | s.rect(6, 45, 41, 45) | s.rect(8, 46, 39, 46)
    lip = s.ell(24, 36, 20.6, 4.6)
    s.put(R.dilate(wall | lip), INK)
    s.put(wall, SAND[3])
    s.put(wall & s.rect(29, 0, 38, 47), SAND[4])
    s.put(wall & (s.rect(0, 0, 11, 47) | s.rect(41, 0, 47, 47)), SAND[2])
    s.put(wall & s.rect(0, 46, 47, 46), SAND[2])
    joints = s.rect(0, 43, 47, 43) | s.rect(11, 40, 11, 42) | s.rect(19, 41, 19, 42) | s.rect(28, 41, 28, 42) \
        | s.rect(36, 40, 36, 42) | s.rect(15, 44, 15, 46) | s.rect(32, 44, 32, 46)
    s.put(wall & joints, SAND[1])
    s.put(lip, SAND[4])
    s.put(lip & s.rect(0, 38, 47, 47), SAND[5])
    s.put(lip & s.rect(0, 0, 9, 47), SAND[3])
    s.put(lip & ~R.shift(lip, 0, -1), SAND[2])
    hole = s.ell(24, 35.6, 16.4, 2.9)
    s.put(hole, INK)
    back = hole & ~R.shift(hole, 0, 2)
    s.put(back, WISP[2] if lit else GOLD[2])
    s.put(back & s.rect(16, 0, 32, 47), WISP[3] if lit else GOLD[3])
    if lit:
        s.put(hole & ~back & s.rect(12, 0, 36, 47), WISP[1])
    s.stamp([".c.......", "cdc...cc.", "bccd.bccb"], 3, 45, KEY)
    s.stamp(["....d..", ".c.cdc.", "bccbbcb"], 38, 45, KEY)
    s.put(s.rect(6, 47, 41, 47) & ~s.alpha, INK)
    return hole, lip


def sounding_well(active=False, f=0):
    """A lamp on a windlass over a shaft. At rest the big lamp hangs lit over the mouth and the
    cloths hang; in use it is down the shaft, the crank spins, light and cloth stream up."""
    s = Spr(48)
    for x in (9, 36):                       # posts
        m = s.rect(x, 9, x + 3, 36)
        add(s, m)
        s.put(m, SAND[3])
        s.put(m & s.rect(x, 0, x, 47), SAND[2])
        s.put(m & s.rect(x + 3, 0, x + 3, 47), SAND[4])
        s.put(m & (s.rect(0, 20, 47, 20) | s.rect(0, 28, 47, 28)), SAND[1])
    drum = s.rect(13, 12, 35, 15)
    add(s, drum)
    s.put(drum, ROPE[2])
    s.put(drum & s.rect(0, 12, 47, 12), ROPE[3])
    coil = s.rect(18, 11, 30, 16)
    s.put(coil, ROPE[3])
    s.put(coil & s.rect(0, 11, 47, 12), ROPE[4])
    s.put(coil & s.rect(0, 16, 47, 16), ROPE[1])
    for x in range(18, 31):
        if (x + (f if active else 0)) % 4 == 0:
            s.put(s.rect(x, 11, x, 16), ROPE[1])
    beam = s.blob([(4, 9.5), (4, 5.6), (13, 3.4), (24, 2), (35, 3.4), (44, 5.6), (44, 9.5), (35, 8.6), (24, 8),
                   (13, 8.6)])
    add(s, beam)
    s.put(beam, SAND[3])
    s.put(beam & ~R.shift(beam, 0, 2), SAND[4])
    s.put(beam & ~R.shift(beam, 0, -1), SAND[2])
    for x0, x1 in ((6, 15), (28, 37)):      # frost
        s.put(beam & ~R.shift(beam, 0, 1) & s.rect(x0, 0, x1, 9), SAGE[4])
        s.put(beam & ~R.shift(beam, 0, 2) & R.shift(beam, 0, 1) & s.rect(x0 + 2, 0, x1 - 2, 9), SAGE[3])
    s.stamp([".KKKKKK.", "K444455K", "K34KK45K", "K3KJJK4K", "K3KJJK4K", "K23KK34K", ".KKKKKK."], 20, 2,
            KEY if active else {**KEY, "J": WISP[3]})
    # crank
    turn = f * 90 + 45 if active else 100
    hx_, hy = K.polar(42.5, 13.5, 2.9, turn)
    arm = s.line((41, 13), (42, 13), (int(hx_), int(hy)))
    grip = s.rect(int(hx_), int(hy), int(hx_) + 1, int(hy) + 1)
    add(s, arm | grip)
    s.put(arm, STEEL[3])
    s.put(grip, GOLD[3])
    hole, lip = well_wall(s, active)
    sway = 0 if active else (0, 1, 0, -1)[f]
    if active:
        k = (0, 1, 0, -1)[f]
        front = lip & ~hole & s.rect(0, 37, 47, 47)
        shaft = s.poly([(9.5, 36), (14 - k, 17), (34 + k, 17), (38.5, 36)]) & ~front
        core = s.poly([(15, 36), (18, 17), (30, 17), (33, 36)]) & ~front
        s.put(shaft & ~s.alpha, (*WISP[3][:3], 64))
        s.put(core & (s.rgba[..., 3] < 255), (*WISP[4][:3], 104))
        s.put(s.rect(24, 17, 24, 32), ROPE[5])
        s.stamp(LAMP_B[:7] if f % 2 else LAMP[:7], 19, 29, KEY, clip=~front)
        for i, x in enumerate((15, 20, 28, 33)):
            y = 33 - (f * 4 + i * 7) % 16
            s.put(s.rect(x, y, x, y + 2), WISP[5])
    else:
        halo = s.ell(24.5 + sway, 26, 11, 10)
        s.put(halo & ~s.alpha, (*EMBER[2][:3], 96 if f % 2 else 112))
        s.put(s.ell(24.5 + sway, 26, 8.5, 8) & (s.rgba[..., 3] < 255), (*EMBER[3][:3], 150))
        s.put(s.rect(12, 21, 12, 30) | s.rect(36, 21, 36, 30), GOLD[3])       # lamp light on the frame
        s.put(s.rect(12, 23, 12, 28) | s.rect(36, 23, 36, 28), GOLD[4])
        s.put(s.rect(13, 15, 17, 15) | s.rect(31, 15, 35, 15), GOLD[2])
        s.put(s.line((24, 17), (24 + sway, 18)), ROPE[5])
        s.stamp(LAMP_B if f % 2 else LAMP, 19 + sway, 19, KEY)
    for k, x in enumerate((9.5, 39.5)):     # cloth on the posts
        side = -1 if k == 0 else 1
        if active:
            ang = [-90 + side * 28 + 24 * K.wave(f, 4, k * .5 + i * .28) for i in range(4)]
            ribbon(s, x, 30, ang, 2.7, 2, 1.4, ROSE, 1.8)
        else:
            ang = [90 - side * 14 + 8 * K.wave(f, 4, k * .4 + i * .25) for i in range(4)]
            ribbon(s, x, 19, ang, 2.7, 2, 1.6, ROSE, 1.8)
    return calm(s)


# --- scenery ---------------------------------------------------------------------------------
FOOT = ["...KKKKKKKK..", "..K23333334K.", ".Kb222222233K", "KbccK1111222K", "KKKKKKKKKKKKK"]


def windbanner(f=0):
    """A tall pole with one broad, faded prayer banner; the wave runs out along the cloth."""
    s = Spr(32, 64)
    pole(s, 5, 5, 59, tones=(1, 2))
    ph = f / 6
    thin = [16 + 30 * K.sin(6.2832 * (ph - .35 - i * .19)) * (.35 + .12 * i) for i in range(6)]
    ribbon(s, 7, 27, thin, 3.0, 1.9, 1.0, FADED, 1.5, (2, 3, 4))
    wide = [9 + 27 * K.sin(6.2832 * (ph - i * .155)) * (.3 + .11 * i) for i in range(8)]
    ribbon(s, 7, 13, wide, 2.85, 6.4, 4.0, FADED, 4.5, (1, 2, 3))
    s.stamp([".KKKK.", "K2334K", "K3KK4K", "K2333K", ".KKKK."], 3, 1, KEY)
    s.stamp(FOOT, 0, 59, KEY)
    return calm(s)


CHIMES = ((5, 3, 8, .0), (11, 5, 13, .3), (20, 3, 11, .55), (26, 4, 7, .8))      # x, cord, tube, phase


def chime_post(f=0):
    """A beam on a stone post, four bone tubes under it. Each swings in its own time."""
    s = Spr(32, 48)
    m = s.rect(14, 2, 17, 43)
    add(s, m)
    s.put(m, SAND[2])
    s.put(m & s.rect(14, 0, 14, 47), SAND[1])
    s.put(m & s.rect(17, 0, 17, 47) | s.rect(15, 2, 17, 2), SAND[3])
    s.put(m & (s.rect(0, 26, 31, 26) | s.rect(0, 36, 31, 36)), SAND[0])
    for x, cord, tube, ph in CHIMES:
        sw = K.wave(f, 4, ph)
        top, mid, end = x + round(sw * .5), x + round(sw), x + round(sw * 1.5)
        y0 = 9 + cord
        s.put(s.line((x, 9), (top, y0 - 1)), ROPE[3])
        half = y0 + tube // 2
        t = s.rect(mid - 1, y0, mid + 1, half) | s.rect(end - 1, half + 1, end + 1, y0 + tube)
        add(s, t)
        s.put(t, SAND[3])
        s.put(t & ~R.shift(t, 1, 0), SAND[2])
    bar = s.rect(3, 5, 28, 7) | s.rect(2, 4, 4, 6) | s.rect(27, 4, 29, 6)
    add(s, bar)
    s.put(bar, ROPE[2])
    s.put(bar & ~R.shift(bar, 0, 1), ROPE[3])
    s.put(bar & ~R.shift(bar, 0, -1), ROPE[1])
    s.stamp(["qtq", "qsq", "qtq"], 14, 5, KEY)
    s.stamp([r[1:] for r in FOOT], 9, 43, KEY)
    return calm(s)


def rope_post():
    """A squat mooring post: three turns of rope and the slack hung over its side."""
    s = Spr(16, 32)
    s.stamp([
        "...KKKKKKKK.....",
        "..Kbccddcc3K....",
        "..K12222233K....",
        "...KKKKKKKK.....",
        "...KqrrrrsK.....",
        "...KqrrrrsK.....",
        "..KKKKKKKKKK....",
        ".KrssssstttsK...",
        ".KqqqqrrrrrrKK..",
        ".KrssssstttsKsK.",
        ".KqqqqrrrrrrKKsK",
        ".KrssssstttsK.KK",
        ".KqqqqrrrrrrK.Ks",
        "..KKKKKKKKKKK.Ks",
        "...KqrrrrsKsK.Ks",
        "...KqrrrrsKsK.Ks",
        "...KqrrrrsKrsKsK",
        "...KqrrrrsKKrsK.",
        "...KqrrrrsK.KK..",
        *["...KqrrrrsK....."] * 7,
        "..KKKKKKKKKK....",
        ".Kb233333334K...",
        ".Kcb22222233K...",
        "KbccK1111222bK..",
        "KKKKKKKKKKKKKK.."], 0, 3, KEY)
    return calm(s)


PROPS = {
    "gust_vane": lambda: {"idle": [gust_vane("idle")], "warn": [gust_vane("warn", f) for f in range(4)],
                          "blow": [gust_vane("blow", f) for f in range(4)]},
    "gust_streak": lambda: {"idle": [gust_streak()]},
    "updraft_grate": lambda: {"idle": [updraft_grate()], "on": [updraft_grate(f) for f in range(4)]},
    "updraft_column": lambda: {"rise": [updraft_column(f) for f in range(6)]},
    "sounding_well": lambda: {"idle": [sounding_well(False, f) for f in range(4)],
                              "active": [sounding_well(True, f) for f in range(4)]},
    "windbanner": lambda: {"idle": [windbanner(f) for f in range(6)]},
    "chime_post": lambda: {"idle": [chime_post(f) for f in range(4)]},
    "rope_post": lambda: {"idle": [rope_post()]},
}

# Cells whose art may touch the edge (verify.py).
EDGE_OK = {"gust_vane": ("bottom", "top", "right", "left"), "gust_streak": ("left", "right", "top", "bottom"),
           "updraft_grate": ("bottom", "left", "right"), "updraft_column": ("top", "bottom", "left", "right"),
           "sounding_well": ("bottom",), "windbanner": ("bottom", "right", "left"), "chime_post": ("bottom",),
           "rope_post": ("bottom", "right")}
