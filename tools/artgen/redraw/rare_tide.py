"""The rare foes of the Slackwater: Brass Shrimp (flees), Mock Pearl (hides), Shoalmother (calls).
44x40, facing right, feet at (22, 39) (docs/MINIBOSSES.md)."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from . import tide_foes as T
from .foe_kit import apart, mirrored
from .mini_tide_kit import OUT, PAINT, SALT, WEED, fall, loc, rows
from .tide_foes import BRASS_R, FLESH_R, GOLD_R, L_C, L_M, L_W, SHELL_R, WINE_R, dim, pol, roomy

AX = 22                                     # the feet, in the cell


def cell():
    return roomy(44, 40, 6, 8)


def breath(i, n):
    return 0.5 - 0.5 * K.cos(2 * math.pi * i / n)


def wave(i, n, d=0.0):
    return K.sin(2 * math.pi * i / n + d)


# ---------------------------------------------------------------------------
# Brass Shrimp: upright, in a cuirass of verdigris plates, feelers twice its length, a purse of kelp
# ---------------------------------------------------------------------------

def shrimp(dx=0.0, dy=0.0, lean=0.0, legs=None, feel=((-14, 2), (12, 3)), tail=0.0, purse=(0.0, 0.0), eye="open", curl=0.0, open_=0.0, tag="shrimp"):
    p = cell()
    B = loc((13.5 + dx, 22 + dy), lean)
    hd = B(5.0, 9.6)
    # legs
    for i in (3, 1, 2, 0):
        h = B(3.0 - i * 2.4, -1.0)
        ft = (h[0] + (legs[i][0] if legs else (1.0 - i * 0.5)), 30.4 - (legs[i][1] if legs else 0))
        kn = ((h[0] + ft[0]) / 2 + 0.9, (h[1] + ft[1]) / 2)
        q = p.cap(h, kn, 0.7) | p.cap(kn, ft, 0.5)
        p.ring(q)
        p.put(q, PAINT[5 if i in (0, 2) else 3])
    # tail fan, spread behind on the ground
    t0 = B(-7.4 + curl, -3.4 - curl * 0.3)
    for a in (214 + tail, 152 + tail, 183 + tail):
        q = pol(t0, a - lean * 0.4, 4.2)
        m = p.taper(t0, q, 1.2, 1.8)
        p.ring(m, PAINT[1])
        p.put(m, PAINT[4])
        p.put(m & ~R.shift(m, 0, 1), PAINT[5])
    # plates from the tail up to the breast
    for u, v, r in ((-6.6 + curl, -2.4, 2.8), (-4.8 + curl * 0.6, 0.6, 3.5), (-2.4, 3.8, 4.1), (0.4, 6.6, 4.4)):
        o = B(u, v)
        m = p.ell(o[0], o[1], r, r)
        p.tone(m, BRASS_R, p.ball_t(o[0], o[1], r, r) + 0.10, th=(0.10, 0.34, 0.66, 0.95))
    be = p.blob([B(-1.6, -0.6), B(2.6, 0.2), B(4.8, 4.0), B(4.0, 7.0), B(1.4, 4.4)])        # soft coral belly under the cuirass
    p.form(be, PAINT, 0.12)
    # head and the short beak
    m = p.blob([B(0.4, 9.0), B(1.2, 12.2), B(4.4, 13.4), B(7.0, 12.0), B(10.6, 11.6), B(7.6, 9.2), B(5.4, 7.6), B(2.2, 7.4)])
    p.form(m, PAINT, 0.12)
    e = B(4.6, 11.0)
    if eye == "x":
        p.put(p.line((e[0] - 1, e[1] - 1), (e[0] + 1, e[1] + 1)) | p.line((e[0] - 1, e[1] + 1), (e[0] + 1, e[1] - 1)), OUT)
    else:
        r = 1.9 if eye == "wide" else 1.5
        p.put(p.ell(*e, r, r), OUT)
        p.dot(e[0] + 0.4, e[1] - 0.8, L_W)
    # feelers: two whips longer than the rest of it, one forward, one over its back
    for k, (fx, fy) in enumerate(feel):
        a = (hd[0] + (2.4 if k else 0.6), hd[1] - 3.2)
        b = (min(36.0, max(-4.5, hd[0] + fx)), max(-6.5, hd[1] + fy))
        top = max(-7.0, min(a[1], b[1]) - 6)
        pts = T.bez(a, (a[0] + (b[0] - a[0]) * 0.2, top), (a[0] + (b[0] - a[0]) * 0.75, top), b, 14)
        for q, r in zip(pts, pts[1:]):
            p.put(p.line(q, r), PAINT[5])
    # the purse, hugged in front
    c = B(8.0 + purse[0], 3.4 + purse[1])
    m = p.blob([(c[0] - 3.2, c[1] + 1.6), (c[0] - 1.4, c[1] - 2.0), (c[0] + 1.4, c[1] - 2.0), (c[0] + 3.4, c[1] + 1.8), (c[0] + 1.6, c[1] + 4.0), (c[0] - 1.8, c[1] + 3.8)])
    p.form(m, WEED, 0.08)
    for q in (B(3.4, 6.0), B(3.6, 4.4)):
        p.put(p.line(q, (c[0] - 1, c[1] + (0 if q[1] < c[1] else 1))), PAINT[5])
    k = p.rect(int(c[0]) - 1, int(c[1]) - 3, int(c[0]) + 2, int(c[1]) - 2)       # the brass clasp: what clicks, and what glints
    p.ring(k)
    p.put(k, GOLD_R[5])
    p.put(p.rect(int(c[0]) + 1, int(c[1]) - 3, int(c[0]) + 2, int(c[1]) - 3), GOLD_R[6])
    if open_:                                             # one half of the clasp up, and a gleam from inside
        k = p.line((c[0] - 1, c[1] - 3), (c[0] + 1 + open_, c[1] - 4 - 2 * open_))
        p.ring(k)
        p.put(k, GOLD_R[5])
        p.put(p.rect(int(c[0]), int(c[1]) - 3, int(c[0]) + 2, int(c[1]) - 3), L_W)
    return p.done(True, tag)


def shrimp_frames():
    """How it moves: feelers first. They are at everything before it is, and when it has to go, it goes the way a shrimp
    goes, which is backwards, and you don't see it."""
    S = shrimp
    idle = [S(feel=((-14 - 2 * breath(i, 8), 2 - breath(i - 1, 8)), (12, 4 + 2 * wave(i, 8, -0.8))), dy=0.7 * breath(i, 8), tail=8 * breath(i - 1, 8), purse=(0, -0.7 * breath(i, 8))) for i in range(8)]
    # Click. All there. Click.
    look = [S(feel=((-14, 2), (10, 6)), lean=4), S(feel=((-13, 0), (9, 1)), lean=10, purse=(-0.6, 2.4), dy=0.6), S(feel=((-12, -2), (10, -2)), lean=12, purse=(-0.6, 3.0), dy=0.8, open_=1.0, eye="wide"), S(feel=((-12, -3), (11, 3)), lean=14, purse=(-0.6, 3.0), dy=1.0, open_=1.4, eye="wide"), S(feel=((-12, -2), (9, 4)), lean=14, purse=(-0.6, 3.0), dy=1.0, open_=1.4, eye="wide"), S(feel=((-13, -2), (11, 0)), lean=11, purse=(-0.6, 2.6), dy=0.8),
            S(feel=((-15, 3), (13, -3)), lean=-6, purse=(-1, 0.6), tail=14), S(feel=((-16, 0), (-10, 2)), lean=-5, purse=(-1, 0.4), tail=6), S(feel=((-15, 2), (12, 2)))]
    step = lambda ph, k, l, h: (l * K.cos(ph + k * 1.9), h * max(0.0, K.sin(ph + k * 1.9)))  # noqa: E731
    walk, run = [], []
    for i in range(8):
        ph = i / 8 * 2 * math.pi
        walk.append(S(dx=0.5, dy=-0.6 * abs(K.sin(ph)) + 0.2, lean=3 + 2 * K.sin(ph), legs=[step(ph, k, 2.0, 1.7) for k in range(4)], feel=((-14, 1 + 2 * K.sin(ph - 0.8)), (12 + K.cos(ph), 4 + 3 * K.sin(ph - 1.3))), tail=6 * K.sin(ph - 0.6), purse=(0, 0.4 * K.sin(2 * ph))))
        run.append(S(dx=1, dy=-1.8 * abs(K.sin(ph)) + 0.4, lean=18 + 3 * K.sin(2 * ph), legs=[step(ph, k, 3.6, 2.8) for k in range(4)], feel=((-19, 1 + 2.4 * K.sin(ph)), (-16, 7 + 2.4 * K.sin(ph - 1))), tail=18 * K.sin(ph), purse=(0, 0.6 + 0.8 * K.sin(2 * ph - 0.8)), curl=-0.6 + 0.6 * K.sin(ph)))
    turn = [mirrored(S(dx=1.6, lean=-6, feel=((-8, -4), (7, -3)), tail=10, curl=1.4, purse=(-2.4, 0)), AX), mirrored(S(dx=2.6, dy=-0.8, lean=-10, feel=((-4, -6), (3, -6)), tail=24, curl=3, purse=(-4.6, 0), legs=[(0, 1), (0, 0), (0, 1), (0, 0)]), AX), S(dx=2.6, dy=-0.8, lean=-8, feel=((-5, -6), (4, -6)), tail=-16, curl=2.6, purse=(-3.4, 0), legs=[(0, 0), (0, 1), (0, 0), (0, 1)]), S(dx=1, lean=4, feel=((-15, -1), (8, 0)), tail=-6, curl=0.6)]
    startle = [S(dy=1.8, lean=-4, eye="wide", feel=((-9, -5), (10, -4)), curl=1.2, purse=(-0.8, 0.6)), S(dy=-3.6, lean=-12, eye="wide", feel=((-10, -6), (9, -6)), legs=[(2, 5), (-2, 6), (1, 6), (-3, 5)], tail=-30, purse=(-1, 1.4)), S(dy=-2, lean=-4, eye="wide", feel=((-14, -5), (13, -5)), legs=[(3, 2), (-1, 3), (1, 3), (-3, 2)], tail=-10, purse=(-1, 1.6)), S(dy=0.2, lean=11, eye="wide", feel=((-17, -2), (-11, 2)), legs=[(3, 0), (0, 1.4), (-2, 0), (-3, 1)], tail=12, purse=(-0.6, 1))]
    hop = [S(dx=0, dy=-1, lean=-8, legs=[(-4, 0), (-5, 0), (-5, 0), (-4, 1)], feel=((-15, 5), (-9, 7)), tail=-20), S(dx=0, dy=-4, lean=10, legs=[(3, 6), (2, 6), (1, 5), (-1, 4)], feel=((-17, 6), (-13, 9)), tail=-24, curl=-1), S(dx=0, dy=-4, lean=20, legs=[(4, 6), (3, 6), (2, 6), (0, 5)], feel=((-17, -2), (-13, 0)), tail=10, curl=-1), S(dx=0, dy=-2.6, lean=12, legs=[(4, 2), (3, 2), (1, 3), (0, 3)], feel=((-12, -8), (-5, -8)), tail=30, eye="wide")]
    # It sits down on its own tail; the feelers give up last, one and then the other.
    sit = lambda b, a, c, **k: S(**{"dx": -1.0, "dy": 3.0 - 0.8 * b, "lean": 8 - 5 * b, "curl": 1.6, "legs": [(4, 0), (4.6, 0), (4, 0), (4, 0)], "feel": ((-13, 6 + a), (11, 6 + c)), "purse": (0.6, -1.2), "tail": 4, "eye": "x", **k})  # noqa: E731
    spent = [sit(-0.3, -6, -6), sit(1, -2, 0), sit(0, 4, 5), sit(1, 8, 8), sit(0, 10, 9), sit(1, 9, 9), sit(0.5, 2, 6, eye="wide"), S(dy=0.8, lean=2, feel=((-13, -3), (12, -2)), eye="wide")]
    spent_hit = [sit(1, -3, -8, dx=-2.2, lean=-16, tail=-20, purse=(1.6, 0)), sit(0.5, 3, 0, dx=-1.6, lean=-4)]
    # One clap of the tail: bubbles where it was.
    gone = [S(dx=1, dy=-1, lean=34, feel=((8, -2), (14, 4)), curl=4, tail=50, purse=(-2, 1), legs=[(0, 2)] * 4, eye="wide"), S(dx=-3, dy=-4, lean=52, feel=((14, 0), (17, 5)), curl=-1.6, tail=-30, purse=(-1, 1), legs=[(6, 7)] * 4, eye="wide")]
    for k in range(3):
        p = cell()
        for n, (x, y, r) in enumerate(((20, 20, 2.0), (12, 22, 2.6), (5, 19, 1.8), (16, 14, 1.4), (1, 24, 1.3))):
            y, r = y - 5 * k - n % 2 * k, r - 0.35 * k
            if r > 0.5:
                m = p.ell(x, y, r, r)
                p.put(m, T.FOAM)
                p.put(m & p.ell(x - 0.4, y + 0.4, r - 0.9, r - 0.9), SHELL_R[5])
        for y, x0, x1 in ((21, -5, 10), (24, -3, 15), (18, 0, 6))[: 3 - k]:
            p.put(p.line((x0 - 2 * k, y), (x1 - 5 * k, y)), T.FOAM)
        gone.append(p.done(False, "shrimp.gone"))
    flinch = [S(dx=-1.6, dy=-1, lean=-20, eye="x", feel=((8, 0), (14, 8)), legs=[(3, 2), (2, 3), (-1, 2), (-2, 1)], tail=-24), S(dx=-0.6, dy=0.4, lean=-8, eye="wide", feel=((-9, -4), (14, 2))), S(dy=0.8, lean=5, feel=((-14, 4), (11, 7)), tail=8)]
    d1 = S(dy=3, lean=24, eye="x", feel=((-7, 5), (6, 6)), curl=1.5, purse=(1.5, -2))
    seeds = ((6, 27, -5, -90, 0), (10, 24, -2, -40, 0), (13, 21, 0, 30, 0), (19, 19, 3, 50, 0), (24, 26, 1, 0, 0))
    death = [S(dx=-1, dy=-2, lean=-26, eye="x", feel=((8, -2), (15, 4)), legs=[(3, 3), (2, 4), (-1, 3), (-2, 2)], tail=-30), S(dy=1.6, lean=4, eye="x", feel=((-12, -6), (10, -5)), curl=0.8), d1,
             *apart(fall, d1, seeds, 32, tag="shrimp", steps=(0.25, 0.5, 0.75, 1.0, 1.0, 1.0), lights=((18, 15), (18, 10), (18, 5), (19, 0), (18, -4), (18, -40)))]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("run", run), ("turn", turn), ("startle", startle), ("hop", hop), ("spent", spent), ("spent_hit", spent_hit), ("gone", gone), ("flinch", flinch), ("death", death)]


PEARL = T.ramp("3a2450", "8c6a98", "cba4b8", "eccfd0", "faeee4", "ffffff")


# ---------------------------------------------------------------------------
# Mock Pearl: a plain shut oyster; opened, a pearl with a rude little face
# ---------------------------------------------------------------------------

def _valve(p, o, ang, s, upper=True, weed=True):
    """One half of the shell, hinged at o, its lip pointing along ang (0 right, 90 up); craggy layers."""
    a = loc(o, -ang)
    k = 1 if upper else -1
    pts = [a(-1.5, 0.2 * k), a(-0.6, 4.6 * k), a(4.0, 7.6 * k * s), a(10, 8.8 * k * s), a(16, 7.0 * k * s), a(20.4, 3.6 * k * s), a(21.6, 0.6 * k), a(12, -0.4 * k)]
    m = p.blob(pts)
    p.form(m, SHELL_R, -0.12, radius=6)
    U, V = p.xf(o[0], o[1], -ang)
    V = V * k
    for q in (0.42, 0.72):                                # growth rings
        ln = m & (np.abs(np.hypot((U - 9) / 12, V / (8.6 * s)) - q) < 0.07) & (V > 1)
        p.put(ln, SHELL_R[2])
        p.put(R.shift(ln, 1, -1) & m & ~ln, SHELL_R[5])
    if weed and upper:
        g = m & (V > 5.0 * s) & (U > 2) & (U < 8.6)
        p.put(g, WEED[4])
        p.put(g & ~R.shift(m, 0, 1), WEED[5])
        T.barnacle(p, *a(13.5, 5.2 * s), 1.5)
    return m


def _pearl(p, x, y, mood="rude", look=0, tongue=1.0):
    m = p.ell(x, y, 5.4, 5.4)
    p.ring(m)
    p.tone(m, PEARL, p.ball_t(x, y, 5.4, 5.4) + 0.04, outline=False, th=(0.12, 0.34, 0.62, 0.95))
    p.put(p.rect(int(x) + 2, int(y) - 4, int(x) + 3, int(y) - 4), L_W)            # the glint that gives it away
    ix, iy = int(x) + look, int(y)
    if mood == "x":
        for q, k in ((ix - 3, 1), (ix + 3, -1)):           # > <
            p.put(p.px(q, iy - 1) | p.px(q + k, iy) | p.px(q, iy + 1), OUT)
        return
    # small eyes set wide apart (big ones make a skull of it), pink cheeks
    p.put(p.rect(ix - 2, iy - 1, ix - 2, iy), OUT)
    if mood == "rude":                                    # one eye screwed up, the brow down over the other
        p.put(p.rect(ix + 2, iy, ix + 3, iy), OUT)
        p.put(p.rect(ix - 3, iy - 3, ix - 2, iy - 3) | p.rect(ix - 1, iy - 2, ix - 1, iy - 2), PEARL[2])
    else:
        p.put(p.rect(ix + 2, iy - 1, ix + 2, iy), OUT)
    if mood == "peek":
        return
    p.put(p.rect(ix - 4, iy + 1, ix - 3, iy + 1) | p.rect(ix + 3, iy + 1, ix + 4, iy + 1), PAINT[6])
    p.put(p.rect(ix - 1, iy + 2, ix + 1, iy + 2), OUT)


def oyster(op=0.0, dy=0.0, tilt=0.0, mood="rude", look=0, tongue=1.0, tell=0, squash=1.0, dx=0.0, tag="oyster"):
    p = cell()
    o = (5.0 + dx, 25.0 + dy)
    if op > 0:
        _valve(p, (o[0] + 0.6, o[1] - 0.6), op + tilt, 0.92, True)
        a = loc(o, -tilt)
        th = p.poly([a(0, 0.5), pol(o, op + tilt, 17), pol(o, op * 0.5 + tilt, 19), a(20, 0)])
        inner = th & ~p.ell(-9, -9, 1, 1)
        p.put(inner & (p.rgba[..., 3] == 0) & p.ell(o[0] + 8, o[1] - 3, 10, 7), WINE_R[2])
        lin = p.blob([pol(o, op + tilt, 2), pol(o, op + tilt, 18), pol(o, op + tilt - 9, 16), pol(o, op + tilt - 14, 6)])
        p.form(lin, FLESH_R, 0.10)
        lift = min(1.0, op / 48)
        c = a(12.0, 1.5 + 4.0 * lift)
        _pearl(p, c[0], c[1], mood, look, 0)
        _valve(p, o, tilt, 0.62 * squash, False)
        ru = p.blob([a(1, 1.4), a(6, 0.2), a(11, 1.0), a(16, 0.2), a(20, 1.2), a(20, -1.0), a(11, -1.2), a(2, -0.8)])     # its frilled lip
        p.form(ru, FLESH_R, 0.12)
        if tongue and mood in ("rude", "open"):
            _tongue(p, c[0] + look, c[1], tongue)
        for u in (4.5, 9.5, 14.5):
            p.dot(*a(u, -0.6), FLESH_R[3])
    else:
        _valve(p, o, tilt, 0.60 * squash, False)
        _valve(p, o, tilt, 0.98 * squash, True)
        a = loc(o, -tilt)
        p.put(p.line(a(0, 0), a(8, -0.8)) | p.line(a(8, -0.8), a(14, 0.2)) | p.line(a(14, 0.2), a(20.5, -0.2)), OUT)
        if tell == 1:                                     # one glint in the crack
            p.put(p.rect(int(a(12, 0)[0]), int(a(12, 0)[1]), int(a(12, 0)[0]) + 2, int(a(12, 0)[1])), SALT[6])
        elif tell >= 2:                                   # the tip of a tongue
            x, y = a((15, 12, 9)[tell - 2], -0.4)
            p.put(p.rect(int(x), int(y), int(x) + 1, int(y) + 1), PAINT[5])
    return p.done(True, tag)


def _tongue(p, x, y, n):
    ix, iy = int(x), int(y)
    h = 2 + int(round(3 * n))
    t = p.rect(ix - 1, iy + 3, ix + 1, iy + 2 + h)
    p.put(R.dilate(t) & ~t & ~p.rect(-6, -8, 37, iy + 2), WINE_R[2])
    p.put(t, PAINT[5])
    p.put(p.rect(ix, iy + 3, ix, iy + 1 + h), PAINT[4])


def oyster_frames():
    """How it moves: a lid and a tongue. It can't keep either of them still, and it thinks that nobody has noticed."""
    P = oyster
    hidden = [P(tell=(0, 0, 1, 0, 0, 2, 2, 0)[i], squash=1 + 0.02 * breath(i, 8)) for i in range(8)]
    hidden_look = [P(), P(tell=2), P(tell=3), P(tell=4), P(tell=3), P(tell=2), P(squash=1.05), P(squash=0.97), P()]
    peek = [P(op=10, mood="peek", tongue=0), P(op=26, mood="peek", tongue=0, dy=-0.4), P(op=62, mood="rude", tongue=1.5, dy=-1), P(op=50, tongue=0.8)]
    idle = [P(op=50 + 4 * breath(i, 8), look=(0, 0, 0, 1, 1, 1, 0, 0)[i], tongue=(1, 0.6, 1, 1.3, 1, 0.6, 0.2, 0.6)[i], tilt=1.5 * wave(i, 8)) for i in range(8)]
    # It draws its breath in, and its tongue, and its lid goes back as far as the hinge lets it.
    act = [P(op=42, mood="open", tongue=0), P(op=34, mood="peek", tongue=0, dy=0.6), P(op=54, mood="open", tongue=0), P(op=66, mood="open", tongue=0, tilt=4, dy=-0.5), P(op=78, mood="open", tongue=0, tilt=9, dx=-1, dy=-1), P(op=88, mood="open", tongue=0, tilt=14, dx=-2.4, dy=-1.6)]
    bite = [P(op=66, mood="open", tongue=0, tilt=12, dx=6, dy=-5), P(dx=10, dy=0.4, squash=0.86), P(dx=7.6, dy=-1.4, tilt=3), P(op=8, dx=4, mood="peek", tongue=0)]
    # And its tongue was still out.
    ow = lambda i, **k: P(**{"op": (20, 30)[i % 2], "mood": "x", "tongue": 0, "dx": (0.8, -0.8)[i % 2], "dy": (0, -1.2)[i % 2], **k})  # noqa: E731

    def sore(p, n=1.6):
        _tongue(p, 19, 20.6, n)
        return p
    spent = [sore(P(op=14, mood="peek", tongue=0, dx=2)), sore(ow(1)), sore(ow(0)), sore(ow(1)), sore(ow(0)), sore(ow(1)), sore(P(op=40, mood="x", tongue=0), 1.2), P(op=44, mood="open", tongue=0), P(op=48, mood="open", tongue=0, look=1), P(op=36, mood="peek", tongue=0)]
    hit = [P(op=70, dy=-1.6, tilt=10, dx=-1.6, mood="x", tongue=0), P(op=38, mood="x", tongue=0, dx=-0.6), P(op=54, mood="open", tongue=0)]
    closing = [P(op=22, mood="peek", tongue=0), P(squash=0.88, dy=0.3), P(squash=1.05)]
    # The hinge gives, the lid falls back, and the pearl rolls away over the floor and makes one more face.
    death = [P(op=70, dy=-3, tilt=12, mood="x", tongue=0), P(op=78, tilt=-3, mood="x", tongue=0), P(op=100, tilt=-2, mood="x", tongue=0)]
    for k in range(6):
        p = cell()
        _valve(p, ((7, 24), (8.4, 26), (9.6, 28.2), (10.5, 29), (10.5, 29), (10.5, 29))[k], (118, 142, 164, 172, 172, 172)[k], (0.7, 0.64, 0.58, 0.46, 0.46, 0.46)[k], False)
        _valve(p, (5.4, 26), 0, 0.55, False)
        p.form(p.blob([(7, 25.6), (14, 26.2), (24, 25.4), (25, 26.8), (14, 27.6), (7, 27)]), FLESH_R, 0.05)
        c = ((18, 20), (22, 20), (26, 23.6), (29, 25), (30.4, 25), (30, 25))[k]
        _pearl(p, *c, ("x", "x", "x", "x", "rude", "x")[k])
        if k == 4:
            _tongue(p, *c, 0.7)
        death.append(p.done(True, "oyster end", ((14, 14), (14, 9), (14, 4), (15, 0), (14, -4), None)[k]))
    return [("hidden", hidden), ("hidden_look", hidden_look), ("peek", peek), ("idle", idle), ("act", act), ("bite", bite), ("spent", spent), ("spent_hit", hit[:2]), ("shut", closing), ("flinch", hit), ("death", death)]


# ---------------------------------------------------------------------------
# Shoalmother: a stout lantern fish on fin-feet, a bonnet of coral, a dinner bell on her lure
# ---------------------------------------------------------------------------

def shoalmother(dy=0.0, lean=0.0, feet=((9, 0), (19, 0)), bell=(27, 9), ring=0.0, mouth=0.0, eye="open", fin=0.0, waves=0, f=0, tag="shoalmother"):
    p = cell()
    o = (13.5, 20.5 + dy)
    B = loc(o, lean)
    # tail
    t = p.blob([B(-7, 1), B(-11, 5 + fin), B(-12.4, 4 + fin), B(-11.0, 0.6), B(-12.4, -3 + fin * 0.5), B(-10.6, -4 + fin * 0.5), B(-7, -2)])
    p.form(t, PAINT, 0.0)
    for i in (1, 0):                                      # fin-feet
        x, up = feet[i]
        h = B(4 if i else -4, -5)
        y = 30.6 - up
        rm = dim(PAINT) if i else PAINT
        p.segment(h, (x, y - 1.6), (2.0, 1.8, 1.6), rm)
        m = p.poly([(x - 2.4, y + 0.4), (x - 0.6, y - 2.6), (x + 1.6, y - 2.2), (x + 5.0, y + 0.4)])
        p.ring(m)
        p.put(m, rm[5])
        p.put(p.line((x + 1, y - 1), (x + 3, y)), rm[3])
    # body: all cheek and belly
    m = p.blob([B(-8.6, 0), B(-6.4, 5.6), B(-0.6, 8.0), B(6, 6.4), B(9.6, 1.4), B(9.8, -3.4), B(6.0, -7.4), B(-1.4, -8.2), B(-7, -5.2)])
    p.form(m, T.COAT_R, 0.04)
    U, V = p.xf(*o, lean)
    ap = m & (((U - 3.5) / 7.6) ** 2 + ((V + 6.6) / 5.6) ** 2 < 1)       # a pale belly like an apron
    p.put(ap, SHELL_R[4])
    p.put(ap & (V < -5.6), SHELL_R[3])
    p.put(ap & ~R.shift(ap, 0, 1), SHELL_R[5])
    # underbite
    if mouth > 0:
        q = p.ell(*B(7.2, -2.4 - mouth), 2.8, 1.4 + 1.6 * mouth)
        p.ring(q)
        p.put(q, WINE_R[2])
        p.put(q & (V < -3.4 - mouth * 1.8), PAINT[5])
    else:
        p.put(p.line(B(3.4, -2.6), B(9.6, -1.8)), T.COAT_R[2])
    for u in (4.6, 7.4):
        p.put(p.px(*B(u, -1.6 - mouth * 0.4)) | p.px(*B(u, -0.8 - mouth * 0.4)), SHELL_R[6])
    # side fin
    q = p.blob([B(-3.6, -0.4), B(-7.4, -3.4 + fin), B(-5.4, -5.0 + fin), B(-1.6, -3.0)])
    p.form(q, PAINT, 0.05)
    # the bonnet: a frill of coral knobs round the face, tied under the chin
    for u, v, r in ((-5.0, 4.4, 2.6), (-3.2, 7.4, 2.8), (0.4, 9.2, 2.9), (4.2, 8.6, 2.5)):
        p.ball(*B(u, v), r, r, PAINT)
    for u, v, u2, v2 in ((-3.6, 9, -5.0, 11.8), (0.8, 11, 0.2, 13.6), (-5.6, 6, -8.0, 7.6)):
        p.limb(B(u, v), B(u2, v2), 1.1, 0.9, PAINT)
    p.put(p.line(B(-3.4, 2.4), B(-1.0, -4.8)), PAINT[3])
    # eye with a motherly lid
    e = B(4.2, 3.0)
    if eye == "x":
        p.put(p.line((e[0] - 1, e[1] - 1), (e[0] + 1, e[1] + 1)) | p.line((e[0] - 1, e[1] + 1), (e[0] + 1, e[1] - 1)), OUT)
    elif eye == "shut":
        p.put(p.line((e[0] - 2, e[1] + 0.5), (e[0] + 2, e[1] + 0.5)), OUT)
    else:
        q = p.ell(*e, 2.7, 2.6)
        p.ring(q, T.COAT_R[1])
        p.put(q, SHELL_R[6])
        p.put(p.rect(int(e[0]) + 0, int(e[1]) - 1, int(e[0]) + 1, int(e[1]) + 1), OUT)
        if eye == "open":
            p.put(q & (p.grid()[1] < e[1] - 1.0), T.COAT_R[4])
    # lure and dinner bell
    a, b = B(3.6, 9.6), bell
    pts = T.bez(a, (a[0] + 1, a[1] - 5.5), (b[0] - 1, b[1] - 6.5), (b[0], b[1] - 3), 10)
    for q, r in zip(pts, pts[1:]):
        p.put(p.line(q, r), T.COAT_R[5])
    c = loc((b[0], b[1] - 3), ring)
    p.put(p.ell(*c(-ring * 0.02, -6.2), 1.5, 1.4), L_C)
    m = p.poly([c(-1.2, 0.4), c(1.2, 0.4), c(2.2, -2.6), c(3.6, -5.0), c(-3.6, -5.0), c(-2.2, -2.6)])
    p.ring(m)
    p.put(m, GOLD_R[5])
    BU, BV = p.xf(b[0], b[1] - 3, ring)
    p.put(m & (BU < -0.6), GOLD_R[4])
    p.put(m & (BU > 1.0) & (BV < -2), GOLD_R[6])
    p.put(p.ell(*c(0, -6.0), 1.3, 1.2), L_C)
    for k in range(waves):                                # the call, in broken arcs
        for s in (-1, 1):
            pts = [pol((b[0], b[1]), (0 if s > 0 else 180) + g, 6.0 + 2.6 * k) for g in (-34, -12, 12, 34)]
            for q, r in zip(pts, pts[1:]):
                if min(q[0], r[0]) > -5 and max(q[0], r[0]) < 36:
                    p.under(p.line(q, r), L_C if k == 0 else L_M)
    return p.done(True, tag)


def shoalmother_frames():
    """How it moves: she has her hands full, and no hands. She waddles, she nods, she counts; and the bell on her lure
    is always half a beat behind her, so that everybody knows where she is."""
    S = shoalmother
    idle = [S(dy=breath(i, 8), bell=(26.5 + 0.5 * wave(i, 8, -0.8), 11 + breath(i - 1, 8)), ring=5 * wave(i, 8, -1.2), fin=breath(i - 1, 8)) for i in range(8)]
    # One, two, three... she starts again.
    look = [S(lean=6, dy=0.6, bell=(27, 13), ring=6), S(lean=13, dy=1.2, bell=(27.6, 16), ring=-6, eye="wide"), S(lean=10, dy=0.8, bell=(28.6, 14), ring=10, eye="wide"), S(lean=14, dy=1.2, bell=(27.6, 16.4), ring=-8, eye="wide"), S(lean=10, dy=0.8, bell=(28.6, 14), ring=10, eye="wide"), S(lean=-5, dy=-0.4, bell=(25.6, 9), ring=-12, eye="wide", mouth=0.3), S(lean=-3, bell=(26, 10), ring=8, eye="shut", fin=1.4), S(lean=3, dy=0.6, bell=(26.6, 12), ring=-4, eye="shut", fin=0.4), S(lean=0, bell=(26.5, 11.4))]
    walk = []
    for i in range(8):
        ph = i / 8 * 2 * math.pi
        ft = lambda q: (13 + 4.6 * K.cos(q), 3.2 * max(0.0, K.sin(q)))  # noqa: E731
        walk.append(S(dy=-1.3 * abs(K.sin(ph)), lean=6 * K.sin(ph), feet=(ft(ph), ft(ph + math.pi)), bell=(26.5 - 1.6 * K.sin(ph - 0.8), 11 + 1.2 * K.cos(2 * ph - 1.0)), ring=18 * K.sin(ph - 1.2), fin=1.2 * K.sin(ph - 0.6)))
    turn = [mirrored(S(lean=-3, feet=((11, 0), (17, 0)), bell=(23, 9), ring=-14), AX), mirrored(S(dy=-1, lean=-2, feet=((13, 0), (16, 1.6)), bell=(18, 6), ring=-24, eye="shut", fin=1), AX), S(dy=-1, lean=2, feet=((13, 1.6), (16, 0)), bell=(19, 6), ring=26, fin=1), S(lean=4, feet=((10, 0), (19, 0)), bell=(25.4, 10), ring=18)]
    notice = [S(dy=1.6, lean=4, bell=(26.6, 14), ring=8, eye="shut"), S(dy=-2.4, lean=-9, feet=((9, 1.6), (19, 2)), bell=(25, 4), ring=-26, eye="wide", fin=2, mouth=0.5), S(dy=-0.8, lean=-6, bell=(26, 7), ring=22, eye="wide", fin=1.4, mouth=0.3), S(dy=0.6, lean=3, bell=(27, 11), ring=-12)]
    # The lure is laid right back over her bonnet, and then it comes over with everything that is on it.
    act = [S(dy=0.6, lean=-3, bell=(25.4, 9), ring=14), S(dy=1.2, lean=-6, bell=(23, 6.6), ring=24, eye="shut", mouth=0.2), S(dy=1.4, lean=-10, bell=(20, 4), ring=32, eye="shut", mouth=0.3, fin=-0.6), S(dy=1.2, lean=-14, bell=(16, 2.4), ring=40, eye="shut", mouth=0.5, fin=-1), S(dy=0.6, lean=-18, bell=(12, 2), ring=48, eye="shut", mouth=0.7, fin=-1.4), S(dy=0, lean=-21, bell=(9, 2.6), ring=56, eye="shut", mouth=0.9, fin=-2)]
    call = [S(dy=-0.6, lean=6, bell=(28.6, 9), ring=-44, mouth=1, eye="shut", fin=2.4, waves=1), S(dy=-0.4, lean=-2, bell=(26, 7), ring=38, mouth=1, eye="shut", fin=0.6, waves=2), S(dy=-0.4, lean=4, bell=(28.4, 9), ring=-36, mouth=1, eye="shut", fin=2, waves=2), S(dy=0, lean=-1, bell=(26, 8.6), ring=28, mouth=0.7, eye="shut", fin=0.4, waves=1), S(dy=0.3, lean=2, bell=(27.2, 10), ring=-20, mouth=0.4, eye="shut", fin=1)]
    settle = [S(dy=1, lean=3, bell=(26.4, 12.4), ring=16, fin=-0.4), S(dy=0.4, lean=-1, bell=(26.8, 11), ring=-12, eye="shut"), S(dy=0.2, bell=(26.5, 11.4), ring=7)]
    flinch = [S(dy=-1, lean=-20, bell=(28, 6), ring=-40, mouth=0.8, eye="x", feet=((8, 1), (19, 3.4))), S(lean=-8, bell=(25, 9), ring=26, eye="wide", mouth=0.4), S(dy=0.8, lean=4, bell=(27, 13), ring=-16, eye="shut")]
    d1 = S(dy=2.6, lean=14, bell=(27.4, 21), ring=20, mouth=0.4, eye="x", feet=((6, 0), (20, 0)))
    seeds = ((4, 20, -2, -40, 0), (12, 24, 0, 0, 0), (13, 13, -5, -60, 0), (27, 21, 2, 40, 0), (19, 27, 2, 0, 0))
    heap = apart(fall, d1, seeds, 32, tag="shoalmother", steps=(0.3, 0.65, 1.0, 1.0, 1.0, 1.0), lights=((15, 10), (15, 6), (16, 2), (15, -2), (15, -40), (15, -40)))
    for p, r in zip(heap[2:5], ((5.0,), (5.0, 8.0), (8.0,))):                    # the bell, once more, of its own accord
        p.at = (6, 8)
        for q in r:
            for s in (-62, -118):
                a = [pol((29, 27), s + g, q + 2) for g in (-16, 0, 16)]
                p.under(p.line(a[0], a[1]) | p.line(a[1], a[2]), L_M)
    death = [S(dy=-2, lean=-26, bell=(29, 3), ring=-50, mouth=1, eye="x", feet=((7, 2), (19, 5)), fin=2), S(dy=1, lean=-4, bell=(25, 12), ring=34, mouth=0.6, eye="x", feet=((8, 0), (19, 0))), d1, *heap]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("act", act), ("call", call), ("settle", settle), ("flinch", flinch), ("death", death)]


ENEMIES = {"brassshrimp": rows(shrimp_frames), "mockpearl": rows(oyster_frames), "shoalmother": rows(shoalmother_frames)}
ENEMY_FX = {}


def shining(sheet):
    """The drowned light, and the one gleam by which a rare is noticed in the dark (purse clasp, bell, pearl)."""
    out = T.glow_overlay(sheet)
    m = np.all(sheet == np.array(GOLD_R[6], np.uint8), axis=-1)
    out[m] = sheet[m]
    return out


ENEMY_GLOW = dict.fromkeys(ENEMIES, shining)
