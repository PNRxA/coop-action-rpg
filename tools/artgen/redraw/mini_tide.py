"""The mini-bosses of the Slackwater: the Salt Widow, Sluicejaw, the Figurehead and Diver Nought, with
their effect sheets (docs/MINIBOSSES.md). Facing right, feet on the anchor row."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .foe_kit import between, enliven, keyed, told
from . import tide_foes as T
from .mini_tide_kit import (CANVAS, LEAD, MOURN, OAK, OUT, PAINT, SALT, WEED, chain, fade, loc, quad, rope, rows,
                            smear, splash)
from .tide_foes import BRASS_R, FOAM, GOLD_R, L_C, L_D, L_M, L_W, SHELL_R, WINE_R, WOOD5_R, Q, dim, ik, pol


# ---------------------------------------------------------------------------
# Diver Nought (80x80, anchor 36,79; box 26x52): an empty diving suit, all helmet and boots
# ---------------------------------------------------------------------------

def _boot(p, x, y, deg=0.0, far=False):
    """A lead-soled boot; (x, y) = middle of the sole."""
    a = loc((x, y), deg)
    b = -0.22 if far else 0.0
    p.form(p.blob([a(-5.5, 0.2), a(-5.4, 5), a(-4.6, 9), a(1.6, 9), a(2.4, 6.4), a(6.6, 5.2), a(7.8, 2.6), a(7.4, 0.2)]), LEAD, b)
    p.form(p.poly([a(3.0, 6.6), a(6.6, 5.4), a(8.4, 3.0), a(8.2, 1.4), a(3.0, 1.4)]), dim(GOLD_R) if far else GOLD_R, b)
    s = p.poly([a(-6.2, 2.2), a(8.8, 2.2), a(8.8, -0.4), a(-6.2, -0.4)])
    p.tone(s, LEAD, 0.3 if far else 0.55)
    p.put(s & ~R.shift(s, 0, 1), LEAD[4 if far else 5])


def _helmet(p, o, deg, lit, look=(0.0, 0.0), hot=0.0, door=0.0):
    """The round brass helmet. lit 0..1; door > 0: the front glass hangs open on its hinge."""
    a = loc(o, deg)
    U, V = p.xf(o[0], o[1], deg)
    m = p.ell(o[0], o[1], 11.4, 11.0)
    p.tone(m, GOLD_R, p.ball_t(o[0], o[1], 11.4, 11) - 0.04, th=(0.2, 0.44, 0.74, 0.95))
    pat = m & (V < -3.5 + 1.6 * K.nsin(U * 0.9)) & (V > -9)                       # verdigris climbs from the collar
    p.tone(pat, BRASS_R, p.ball_t(o[0], o[1], 11.4, 11) - 0.02, outline=False)
    p.put(m & (np.abs(U + 3.6 + V * V * 0.018) < 0.5), GOLD_R[3])                 # the seam between the plates
    # crown valve
    p.tone(p.poly([a(-3.2, 9.6), a(-2.4, 13.4), a(2.6, 13.4), a(3.4, 9.6)]), BRASS_R, 0.5 + 0.09 * U)
    # side light, barred
    s = p.ell(*a(-6.6, 0.8), 2.9, 3.6, math.radians(deg))
    p.tone(s, GOLD_R, 0.75)
    p.put(p.ell(*a(-6.6, 0.8), 1.7, 2.4, math.radians(deg)), OUT)
    p.put(p.line(a(-6.9, 3.0), a(-6.9, -1.6)), GOLD_R[4])
    # the front light
    c = a(4.4, 0.4)
    ro = p.ell(c[0], c[1], 6.4, 7.0, math.radians(deg))
    p.tone(ro, GOLD_R, 0.5 + 0.07 * V + 0.05 * U, th=(0.1, 0.3, 0.5, 0.9))
    g = p.ell(c[0] + 0.2, c[1], 4.6, 5.2, math.radians(deg))
    p.put(g, OUT)
    if lit > 0:
        p.put(p.ell(c[0] + look[0] * 0.6, c[1] + look[1] * 0.6, 3.9 * lit, 4.5 * lit, math.radians(deg)), L_D)
        q = (c[0] + 0.4 + look[0], c[1] + look[1])
        r = 2.5 * lit + hot * 0.9
        p.put(p.ell(q[0], q[1], r, r * 1.15), L_M if hot < 0.5 else L_C)
        p.put(p.ell(q[0], q[1], r * 0.6, r * 0.7), L_C if hot < 0.5 else L_W)
    else:
        p.put(p.line((c[0] + 1, c[1] - 4), (c[0] + 3, c[1] - 1)), LEAD[4])
    if door > 0:
        h = a(4.4 + 5.6, -4.5 - 3 * door)
        d = p.ell(h[0], h[1], 2.6, 5.6, math.radians(deg - 20))
        p.tone(d, GOLD_R, 0.6 + 0.04 * U)
        p.put(p.ell(h[0], h[1], 1.2, 3.8, math.radians(deg - 20)), LEAD[5])
    else:                                                 # two bars across the glass
        for v in (2.2, -2.2):
            p.put(p.line(a(0.2, v), a(9.4, v)) & g, GOLD_R[4 if lit else 3])
    for u, v in ((4.4, 6.9), (4.4, -6.2), (10.2, 0.4)):
        p.dot(*a(u, v), GOLD_R[6])
    return a


def _boathook(p, g, ang, front, back):
    tip, butt = pol(g, ang, front), pol(g, ang + 180, back)
    neck = pol(g, ang, front - 9)
    p.limb(butt, neck, 1.3, 1.3, WOOD5_R)
    t = lambda u, v: (neck[0] + K.cos(math.radians(ang)) * u + K.sin(math.radians(ang)) * v,  # noqa: E731
                      neck[1] - K.sin(math.radians(ang)) * u + K.cos(math.radians(ang)) * v)
    hd = p.poly([t(-3, -1.8), t(3, -1.6), t(10.4, -0.4), t(3, 1.6), t(-3, 1.8)])
    hk = p.poly([t(-1, 1), t(2.2, 1), t(4.4, 4.2), t(3.8, 8.0), t(0.4, 10.2), t(-3.8, 9.4), t(-6.4, 5.6), t(-2.8, 7.2), t(0.4, 7.0), t(1.2, 4.8)])
    p.ring(hd | hk)
    p.put(hk, BRASS_R[4])
    p.put(hd, BRASS_R[5])
    p.put((hd | hk) & ~R.shift(hd | hk, 0, 1), BRASS_R[6])
    p.put(p.poly([t(-3, -2), t(-1.4, -2), t(-1.4, 2), t(-3, 2)]), BRASS_R[3])
    return tip


def diver(hip=(35, 62), lean=4.0, feet=((29, 0, 0), (43, 0, 0)), hel=(0.0, 0.0), nod=0.0, grip=(50, 57), ang=88.0, front=30.0,
          back=21.0, h2=None, hold=8.0, hose=None, lit=1.0, look=(0.0, 0.0), hot=0.0, swell=0.0, door=0.0, f=0, sm=None,
          pole=True, sit=False, gas=(), splashes=(), pole_first=False, sag=0.0, tag="diver", glove=None, head=True):
    p = Q(80, 80)
    if sm:
        for s in sm:
            smear(p, *s)
    B = loc(hip, lean)
    sh = B(0, 16.0 + swell * 1.5 - sag)
    ho = (sh[0] + K.sin(math.radians(lean + nod)) * 10 + hel[0], sh[1] - K.cos(math.radians(lean + nod)) * 9.4 + hel[1])
    hd = lean + nod
    ha = loc(ho, hd)
    # the cut hose: from the crown, over the back, its end loose
    c = ha(0, 12)
    w = (0, 1.5, 0, -1.5)[f % 4]
    hz = hose or ((c[0] - 2, c[1] - 9), (c[0] - 19, c[1] - 6), (c[0] - 21 + w * 0.5, c[1] + 16), (c[0] - 24 - w, c[1] + 19 + w))
    pts = T.bez(c, *hz[:3], n=16) + ([hz[3]] if len(hz) > 3 else [])
    if head:
        p.path(pts, 1.8, 1.5, T.TAR_R)
        for k in range(2, len(pts) - 1, 3):
            p.dot(*pts[k], T.TAR_R[2])
        e = pts[-1]
        p.put(p.ell(e[0], e[1], 1.5, 1.5), WINE_R[5])
    # far arm
    g1 = glove or grip
    g2 = h2 or pol(grip, ang, hold)
    s2 = B(6.0, 12.5 - sag)
    far = dim(CANVAS)
    if pole and pole_first:
        _boathook(p, grip, ang, front, back)
    e2 = ik(s2, g2, 9.5, 9.5, 1 if g2[1] > s2[1] - 5 else -1)
    p.segment(s2, e2, (3.0, 3.8, 3.2), far)
    p.segment(e2, g2, (3.0, 3.6, 2.6), far)
    p.ball(g2[0], g2[1], 2.8, 2.6, dim(LEAD))
    # legs
    for i in (1, 0):
        fx, lift, rot = feet[i]
        fy = 78.6 - lift
        h = B(4.0 if i else -4.6, 1.0)
        top = loc((fx, fy), rot)(-1.6, 8.0)
        kn = ik(h, top, 7.4, 6.0, -1)
        if sit:
            kn = ((h[0] + top[0]) / 2, min(h[1], top[1]) - 5)
        rr = far if i else CANVAS
        p.segment(h, kn, (4.6, 5.4, 4.6), rr, outline=True)
        p.segment(kn, top, (4.4, 5.2, 3.8), rr)
        _boot(p, fx, fy, rot, bool(i))
    # the suit: a sack gathered by a belt with two lead weights
    s = swell
    m = p.blob([B(-7.5, 15.5 - sag), B(0, 16.5 - sag), B(8.0, 15.5 - sag), B(11.6 + s * 4, 9 - sag * 0.5), B(11.0 + s * 4, 2.0), B(9.0 + s, -3.2 - sag * 0.3),
                B(0, -4.6), B(-9.2 - s, -3.0), B(-11.6 - s * 4, 2.5), B(-11.4 - s * 4, 9 - sag * 0.5)])
    p.form(m, CANVAS, 0.06, radius=7)
    U, V = p.xf(hip[0], hip[1], lean)
    if s < 0.5:                                           # slack folds hanging over the belt
        for u0, v0, k in ((-6, 9, 0.5), (3.5, 8, -0.35)):
            p.put(m & (np.abs(V - v0 + (U - u0) ** 2 * 0.09 + (U - u0) * k * 0.3) < 0.55) & (np.abs(U - u0) < 4), CANVAS[3])
    bl = m & (np.abs(V - 1.6 + 0.012 * U * U) < 1.5)
    p.put(bl, WINE_R[3])
    p.put(bl & ~R.shift(bl, 0, 1), WINE_R[4])
    for u in (-6.5, 3.5):
        q = p.poly([B(u - 2.4, 3.6), B(u + 2.4, 3.6), B(u + 2.4, -2.2), B(u - 2.4, -2.2)])
        p.tone(q, LEAD, 0.62 + 0.05 * (V - 1))
    # patch
    q = p.poly([B(-8, 10), B(-3.8, 10.6), B(-3.4, 6.6), B(-7.6, 6)]) & m
    p.put(q, WINE_R[4])
    p.put(q & ~R.shift(q, 0, -1), WINE_R[3])
    # breastplate and collar
    col = p.blob([B(-9.8, 12.6 - sag), B(-8, 17 - sag), B(0, 19 - sag), B(8, 17 - sag), B(10, 12.6 - sag), B(6.6, 9.6 - sag), B(0, 8.6 - sag), B(-6.6, 9.6 - sag)])
    p.form(col, GOLD_R, -0.04, radius=4)
    for u, v in ((-7, 11.6), (0, 10.2), (7, 11.6)):
        p.put(p.ell(*B(u, v - sag), 1.0, 1.0), GOLD_R[6])
    if head:
        _helmet(p, ho, hd, lit, look, hot, door)
    # near arm and the hook
    if pole and not pole_first:
        _boathook(p, grip, ang, front, back)
        if h2 is None:
            p.ball(g2[0], g2[1], 2.8, 2.6, dim(LEAD))
    s1 = B(-8.0, 12.4 - sag)
    e1 = ik(s1, g1, 10, 10, 1 if g1[1] > s1[1] - 3 else -1)
    p.segment(s1, e1, (3.6, 4.8, 4.2), CANVAS)
    p.segment(e1, g1, (4.0, 4.6, 3.2), CANVAS)
    p.ball(g1[0], g1[1], 3.4, 3.2, LEAD)
    v = ((g1[0] - e1[0]), (g1[1] - e1[1]))
    d = math.hypot(*v) or 1
    q = (g1[0] - v[0] / d * 3.4, g1[1] - v[1] / d * 3.4)
    n = (-v[1] / d * 3.6, v[0] / d * 3.6)
    p.put(p.cap((q[0] - n[0], q[1] - n[1]), (q[0] + n[0], q[1] + n[1]), 0.8), GOLD_R[5])
    for x, y, r in gas:
        _bubble(p, x, y, r)
    for a in splashes:
        splash(p, *a)
    return p.done(True, tag)


def _bubble(p, x, y, r):
    m = p.ell(x, y, r, r)
    p.put(m, FOAM)
    if r > 1.6:
        p.put(p.ell(x, y, r - 1, r - 1), BRASS_R[3] if r < 4 else BRASS_R[2])
        p.put(p.ell(x + r * 0.3, y - r * 0.35, max(0.8, r * 0.25), max(0.8, r * 0.22)), L_W)


def _fish(p, x, y, d=1):
    """What lived in the helmet: a small fish with a light of its own. d: which way it swims."""
    m = p.ell(x, y, 3.2, 2.0) | p.poly([(x - d * 2, y), (x - d * 6, y - 2.6), (x - d * 5, y), (x - d * 6, y + 2.6)])
    p.ring(m)
    p.put(m, L_M)
    p.put(p.ell(x + d * 0.6, y - 0.4, 2.2, 1.2), L_C)
    p.put(p.ell(x + d * 1.6, y - 0.5, 0.8, 0.8), L_W)


def _pool(p, x, w):
    m = p.ell(x, 78.4, w, 1.2 + w * 0.05) & p.rect(1, 0, p.w - 2, 79)
    p.under(m, T.SEA)
    p.under(R.shift(m, 0, -1), BRASS_R[4])
    p.put(m & R.shift(m, 0, 1) & p.rect(0, 79, p.w, 79), T.SEA)


def diver_frames():
    D = keyed(diver)
    idle = [D(hip=(35, 62 + b), hel=(0, h), f=i, look=(l, 0)) for i, (b, h, l) in enumerate(((0, 0, 0), (0.6, 0, 0), (1.2, 0.8, 0.6), (0.6, 1, 0.6)))]
    gz = (0, 1, 2, 1)
    rest = [D(hip=(28, 72.6), lean=-6, feet=((49, 5, -72), (60, 5, -76)), sit=True, nod=30 + gz[i] * 0.5, hel=(1, 3 + gz[i] * 0.4), lit=0, grip=(40, 70), ang=68,
              front=36, back=7, h2=(31, 72), f=0, sag=1, hose=((18, 32), (8, 42), (9, 66), (6, 77)), tag="diver rest") for i in range(4)]
    walk = []
    for i in range(6):
        ph = i / 6 * 2 * math.pi
        ft = lambda q: (36 + 9 * K.cos(q), max(0.0, K.sin(q)) * 5, -14 * max(0.0, K.sin(q)))  # noqa: E731
        b = -1.6 * abs(K.sin(ph))
        walk.append(D(hip=(35, 62.4 + b), lean=8 + 3 * K.sin(ph), feet=(ft(ph), ft(ph + math.pi)), nod=-3 * K.sin(ph - 0.8), f=i,
                      grip=(51 + 2 * K.cos(ph), 56 + b), ang=84 - 5 * K.cos(ph), back=20))
    aw = [D(hip=(34, 62), lean=-4, grip=(36, 50), ang=122, front=30, back=18, f=0),
          D(hip=(33, 64), lean=-10, feet=((25, 0, 0), (45, 0, 0)), grip=(27, 51), ang=150, front=24, back=24, nod=12, hold=-9, f=1),
          D(hip=(32, 65), lean=-14, feet=((23, 0, 0), (46, 0, 0)), grip=(25, 53), ang=164, front=22, back=27, nod=18, hold=-9, f=2, hot=1)]
    a = [D(hip=(39, 65), lean=20, feet=((24, 0, 0), (52, 0, 0)), grip=(50, 57), ang=14, front=26, back=20, hold=-9, nod=-8, f=1, hot=1,
           sm=[((40, 58), 37, 22, 150, 14, 0.4)]),
         D(hip=(40, 66), lean=26, feet=((24, 0, 0), (53, 0, 0)), grip=(53, 62), ang=-14, front=25, back=22, hold=-9, nod=-14, f=3, hot=1,
           sm=[((41, 57), 37, 20, 100, -34, 0.34)]),
         D(hip=(39, 65), lean=20, feet=((24, 0, 0), (52, 0, 0)), grip=(51, 64), ang=-22, front=24, back=22, hold=-9, nod=-4, f=2)]
    st = dict(front=26, back=24)
    bw = [D(hip=(34, 61), lean=-4, feet=((29, 0, 0), (45, 5, -10)), grip=(23, 58), ang=94, h2=(50, 50), f=0, **st),
          D(hip=(32, 60), lean=-12, feet=((28, 0, 0), (48, 14, -22)), grip=(19, 57), ang=100, h2=(50, 42), f=1, nod=10, **st),
          D(hip=(31, 59.5), lean=-17, feet=((28, 0, 0), (50, 21, -30)), grip=(16, 56), ang=106, h2=(47, 36), f=2, nod=20, hot=1, **st)]
    b = [D(hip=(39, 67), lean=16, feet=((27, 0, 0), (53, 0, 0)), grip=(23, 60), ang=112, h2=(58, 60), f=1, nod=-6, hot=1, splashes=((57, 77, 0.35, 8, 17),), **st),
         D(hip=(39, 68), lean=20, feet=((27, 0, 0), (53, 0, 0)), grip=(24, 62), ang=114, h2=(59, 63), f=3, nod=0, splashes=((57, 74, 0.8, 7, 15),), **st),
         D(hip=(38, 66), lean=14, feet=((27, 0, 0), (52, 0, 0)), grip=(23, 60), ang=106, h2=(56, 62), f=2, **st)]
    up = lambda k: ((16, 8 - k), (4, 14 - k), (6, 30 - 3 * k), (5, 33 - 4 * k))  # noqa: E731
    cs = dict(front=24, back=20)
    cw = [D(hip=(35, 62), lean=-2, nod=-14, swell=0.35, grip=(20, 63), ang=80, h2=(53, 62), f=0, pole_first=True, **cs),
          D(hip=(35.5, 61), lean=-4, nod=-28, swell=0.75, grip=(17, 60), ang=82, h2=(58, 58), f=1, hot=0.6, pole_first=True, hose=up(0), **cs),
          D(hip=(36, 60.5), lean=-5, nod=-42, swell=1.1, grip=(14, 57), ang=84, h2=(63, 53), f=2, hot=1, pole_first=True, hose=up(3), **cs)]
    c_ = [D(hip=(36, 62), lean=12, nod=8, swell=0.6, grip=(18, 61), ang=80, h2=(57, 62), f=1, hot=1, gas=((62, 40, 4.4), (69, 33, 2.7), (60, 29, 2.3)), **cs),
          D(hip=(37, 63), lean=16, nod=6, swell=0.3, grip=(20, 62), ang=82, h2=(58, 64), f=3, hot=1, gas=((64, 37, 5.4), (73, 28, 3.0), (61, 25, 2.3)), **cs),
          D(hip=(37, 63.5), lean=16, nod=8, swell=0.1, grip=(21, 63), ang=84, h2=(57, 65), f=2, gas=((66, 33, 3.4), (74, 23, 2.5)), **cs),
          D(hip=(36, 63), lean=12, nod=8, grip=(22, 63), ang=86, h2=(54, 66), f=0, gas=((71, 25, 2.6),), **cs)]
    tired = [D(hip=(31, 66 + q), lean=17 + q, nod=20, hel=(3, 5 + q * 0.6), feet=((24, 0, 0), (42, 0, 0)), grip=(60, 65), ang=90, front=22, back=13, hold=-6,
               sag=2, door=1, lit=1, look=(0, 1), f=0, glove=(29, 75 + q * 0.4), h2=(60, 71), hose=((48, 24 + q), (24, 26), (18, 48), (13, 58 + q))) for q in (0, 0.6, 1.2, 0.6)]
    hurt = [D(hip=(32, 63), lean=-16, nod=-24, hel=(-2, -3), feet=((26, 0, 0), (42, 3, -14)), grip=(52, 50), ang=62, front=28, back=20, h2=(50, 42), f=1, lit=0.7, hose=((20, 12), (5, 20), (6, 40), (8, 46))),
            D(hip=(33, 63), lean=-8, nod=-10, feet=((27, 0, 0), (42, 0, 0)), grip=(51, 54), ang=74, front=28, back=20, f=2, lit=0.9)]
    d0 = D(hip=(31, 63), lean=-20, nod=-26, hel=(-3, -5), feet=((26, 0, 0), (42, 4, -18)), grip=(54, 48), ang=50, front=26, back=20, h2=(48, 40), f=1, hot=1, hose=((18, 10), (4, 18), (5, 38), (9, 45)))
    # the window comes open and the sea runs out of it; then the one who wore the suit swims away
    def runs(p, a, b, w, pool, fish=None, gas=()):
        if w:
            m = p.taper(a, ((a[0] + b[0]) / 2 + 2.4, a[1] + 4), w, w) | p.taper(((a[0] + b[0]) / 2 + 2.4, a[1] + 4), b, w, w * 1.5)
            p.ring(m)
            p.put(m, BRASS_R[4])
            p.put(m & ~R.shift(m, 1, 0), FOAM)
            splash(p, b[0], 77, 0.3, 5, 6)
        _pool(p, b[0] - pool * 0.3, pool)
        for x, y, q in gas:
            _bubble(p, x, y, q)
        if fish:
            _fish(p, *fish)
        return p
    limp = dict(hose=((20, 30), (8, 40), (6, 60), (8, 72)), pole=False, f=2)
    lies = dict(hip=(32, 74), lean=14, feet=((16, 0, 0), (47, 0, 0)), grip=(52, 75), h2=(56, 76), glove=(18, 74), sag=7, lit=0.0, door=1, pole=False, f=2, hose=((28, 46), (10, 50), (5, 66), (6, 76)))
    death = told(D, d0, 0.5, D(hip=(33, 64), lean=2, nod=8, feet=((26, 0, 0), (43, 0, 0)), grip=(54, 56), ang=84, front=29, back=20, f=2, lit=1, look=(0, 1)), runs(D(**limp, hip=(33, 65), lean=3, nod=6, feet=((26, 0, 0), (43, 0, 0)), grip=(50, 64), h2=(53, 62), lit=1, door=0.6), (48, 44), (60, 76), 1.6, 10),
                 runs(D(**limp, hip=(33, 67), lean=5, nod=8, feet=((24, 0, 0), (44, 0, 0)), grip=(48, 68), h2=(52, 68), lit=0.8, door=1, sag=2), (49, 48), (61, 76), 3.0, 18), runs(D(**limp, hip=(33, 70), lean=8, nod=10, feet=((21, 0, 0), (45, 0, 0)), grip=(48, 72), h2=(54, 73), lit=0.8, door=1, sag=4), (51, 54), (62, 76), 2.6, 24),
                 runs(D(**lies, nod=10, hel=(-2, 1)), (52, 62), (62, 76), 1.4, 27, (60, 52, 1)), runs(D(**lies, nod=12, hel=(-2, 2)), None, (62, 76), 0, 29, (68, 42, 1), ((62, 48, 1.6),)), runs(D(**lies, nod=12, hel=(-2, 2)), None, (62, 76), 0, 30, (60, 30, -1), ((68, 36, 1.4), (63, 40, 1.0))),
                 runs(D(**lies, nod=12, hel=(-2, 2)), None, (62, 76), 0, 30, (66, 16, 1), ((60, 24, 1.4),)), runs(D(**lies, nod=13, hel=(-1.6, 2)), None, (62, 76), 0, 30), runs(D(**lies, nod=13, hel=(-1.6, 2)), None, (62, 76), 0, 30))
    return enliven(D, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw),
            ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)], 36, dict(feet=((31, 0, 0), (40, 0, 0)), grip=(45, 57), look=(-1.0, 0.0), hel=(-1.0, 0.0)),
                   (dict(nod=12.0, look=(1.0, 0.5), lit=0.6),
                    dict(nod=14.0, look=(1.0, 0.5), lit=0.1),
                    dict(nod=-8.0, look=(0.0, -0.5), lit=1.0, hel=(0.0, -1.0)),
                    dict(nod=0.0, swell=0.6, lit=1.0)))


def diver_silt_fx():
    """The bed of the deep thrown up by a lead boot: a curling bank of silt with stones in it."""
    out = []
    for f in range(4):
        p = Q(24, 16)
        b = (0, 1.0, 1.6, 0.6)[f]
        m = p.blob([(1, 16), (4, 11.5), (8, 9 - b), (12, 4 - b * 0.6), (17, 2.6), (20.5, 5 + b * 0.4), (19, 7.6), (17, 7.4), (18.6, 11), (22, 16)])
        p.form(m, OAK, 0.05)
        p.put(m & ~R.shift(m, 0, 1), CANVAS[5])
        p.put(m & ~R.shift(m, -1, 0) & (R.grid(24, 16)[0] > 12), FOAM)
        for k in range(2):
            x = 6 + (k * 7 + f * 2) % 11
            p.put(p.ell(x, 12.5 - k, 1.4, 1.1) & m, LEAD[5])
        for k in range(3):
            x, y = 3 + (k * 6 + f * 5) % 18, 1 + (f * 2 + k * 3) % 5
            p.under(p.ell(x, y, 1.0, 1.0), CANVAS[5])
        p.rgba[0] = 0
        out.append(p.rgba)
    return [("roll", out)]


def diver_bubble_fx():
    """A big slow bubble with a drowned light in it: wobbling, hollow, hard-rimmed."""
    out = []
    for f in range(4):
        p = Q(32, 32)
        w = (0.0, 0.8, 0.0, -0.8)[f]
        c = (16, 16)
        rx, ry = 13.6 + w, 13.6 - w
        o = p.ell(*c, rx, ry)
        i = p.ell(*c, rx - 1.6, ry - 1.6)
        p.put(R.dilate(o) & ~o, OUT)
        p.put(i, fade(BRASS_R[3], 90))
        p.put(i & ~p.ell(c[0] + 1, c[1] - 1.4, rx - 3.4, ry - 3.4), fade(BRASS_R[4], 170))
        p.put(o & ~i, BRASS_R[6])
        X, Y = R.grid(32, 32)
        p.put(o & ~i & (X - Y < -7), BRASS_R[4])
        hi = p.ell(*c, rx - 3, ry - 3) & ~p.ell(c[0] - 2, c[1] + 2.2, rx - 3.4, ry - 3.4) & (X - Y > 7) & (np.abs(X - Y - 14) > 1.2)          # the window of light, upper right
        p.put(hi, FOAM)
        p.put(p.ell(9.5, 21.5, 1.6, 1.2), FOAM)
        x, y = 15.5 + (0, 1, 0, -1)[f], 18 - (0, 0.6, 1.2, 0.6)[f]
        p.put(p.ell(x, y, 2.4, 2.6), L_D)
        p.put(p.ell(x, y, 1.6, 1.8), L_M)
        p.put(p.rect(int(x), int(y) - 1, int(x), int(y)), L_W)
        out.append(p.rgba)
    return [("fly", out)]


# ---------------------------------------------------------------------------
# The Salt Widow (64x80, anchor 32,79; box 20x52): a mourner grown out of salt, comb, veil and train
# ---------------------------------------------------------------------------

def _shard(p, a, b, w, bias=0.0, sh=0.72):
    """A crystal of salt from a to its point b: a lit and a dark facet."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    d = math.hypot(dx, dy) or 1
    n = (-dy / d * w, dx / d * w)
    s_ = (a[0] + dx * sh, a[1] + dy * sh)
    pts = [(a[0] - n[0], a[1] - n[1]), (s_[0] - n[0] * 0.95, s_[1] - n[1] * 0.95), b, (s_[0] + n[0] * 0.95, s_[1] + n[1] * 0.95), (a[0] + n[0], a[1] + n[1])]
    m = p.poly(pts)
    p.ring(m, SALT[1])
    p.put(m, SALT[5 if bias > -0.1 else 4])
    if n[0] < 0:
        n = (-n[0], -n[1])
    p.put(m & p.poly([(a[0] - n[0] * 1.5, a[1] - n[1] * 1.5), (s_[0] - n[0] * 1.5, s_[1] - n[1] * 1.5), b, (s_[0] - n[0] * 0.1, s_[1] - n[1] * 0.1), (a[0] - n[0] * 0.1, a[1] - n[1] * 0.1)]),
          SALT[4 if bias > -0.1 else 3])


def _lace(p, m, hem, k=0):
    """Drapery of salt lace: long folds, a band of holes above the scalloped hem. hem: y of the hem at x (array)."""
    X, Y = R.grid(p.w, p.h)
    up = hem - Y
    p.put(m & (up > 5) & (up < 7) & (np.floor(X + k) % 4 < 2), SALT[3])
    p.put(m & (up > 1.8) & (up < 3), SALT[4])


def _fingers(p, h, ang, spread, ln, far=False):
    rm = dim(SALT) if far else SALT
    p.ball(h[0], h[1], 2.2, 2.0, rm)
    for k in (-1.0, 0.0, 1.0):
        q = pol(h, ang + k * spread, 2.0)
        t = pol(q, ang + k * spread * 1.25, ln * (1 - 0.12 * abs(k)))
        m = p.taper(q, t, 1.0, 0.5)
        p.ring(m)
        p.put(m, rm[5])


def widow(at=(31, 78), lean=0.0, nod=0.0, head=(0.0, 0.0), near=(39, 56), far=(41, 57), na=(-70, 12, 5), fa=(-75, 12, 5), veil=(0.0, 0.0), train=0.0, hot=0.0, comb=0.0, low=0.0,
          wrap=0.0, crack=0, back=False, sm=None, drops=(), shards=(), f=0, face=True, spill=False, tall=1.0, grow=0.0, tag="widow"):
    """near/far: hands; na/fa: (pointing, spread, length) of the fingers. veil: (how far its hem swings back, lifts).
    low: how far she has sunk. wrap 0..1: the veil closed all round her. crack: 0..3 light in the seams."""
    p = Q(64, 80)
    if sm:
        smear(p, *sm)
    x0, y0 = at
    hip = (x0 + 1, y0 - 24 + low)
    B = loc(hip, lean)
    nk = B(0.5, 15)
    ho = (nk[0] + 1.6 + head[0], nk[1] - 6.4 + head[1])
    H = loc(ho, lean * 0.5 + nod)
    # the train, crusted over the ground
    tl = 24 + train
    tr = p.blob([(x0 + 4, 79.6), (x0 + 2, y0 - 8), (x0 - 8, y0 - 6), (x0 - tl * 0.62, y0 - 3.4), (x0 - tl, y0 - 1.0), (x0 - tl - 2, 79.6)])
    p.form(tr, SALT, -0.12)
    if grow:                                              # salt shooting up all round her
        for qx, a, n in ((-7, 128, 30), (7, 52, 30), (-9, 156, 24), (9, 24, 24), (-3, 108, 40), (4, 72, 40)):
            _shard(p, (x0 + qx, 76), pol((x0 + qx, 76), a, n * grow), 3.2 * min(1, grow + 0.2), -0.2 if abs(qx) < 5 else 0.0)
    # comb: a tall plate of salt grown into uneven spikes, set high at the back of her head
    for k, (u, a, n) in enumerate(((-7.0, 150, 7), (3.4, 74, 8), (-5.2, 126, 13), (1.4, 84, 14), (-2.0, 104, 23))):
        o = H(u, 5.0)
        _shard(p, o, pol(o, a - (lean * 0.5 + nod) + (a - 104) * comb * 0.45, n * tall), 2.7, -0.2 if k in (0, 2) else 0.0, 0.3)
    pt = p.blob([H(-8.4, 3), H(-7.6, 7.4), H(-2, 9.6), H(3.6, 8.4), H(5.4, 4.4)])
    p.form(pt, SALT, -0.08, radius=3)
    # veil behind: from the comb over the back to the floor
    vx, vl = veil
    yb = 78.5 - vl
    if not spill:
        pts = [H(3.2, 7.6), H(-3.4, 8.4), H(-8.2, 2.5), (ho[0] - 9.6 - vx * 0.1, ho[1] + 11), (B(-8.5, 4)[0] - vx * 0.35, B(-8.5, 4)[1]), (x0 - 11 - vx * 0.7, y0 - 14 - vl * 0.5),
               (x0 - 13.5 - vx, yb), (x0 - 7 - vx * 0.5, yb + 0.6), (x0 - 1, 78.5), (x0 + 4, y0 - 20), B(3, 13), H(4.4, 0)]
        vm = p.blob(pts)
        X, Y = R.grid(64, 80)
        t = 0.60 + 0.030 * (X - (ho[0] - 6)) - 0.004 * (Y - ho[1]) + 0.17 * K.nsin((X + (Y - ho[1]) * 0.24 + vx * (Y - ho[1]) * 0.012) * 1.02)
        p.tone(vm, SALT, t, th=(0.12, 0.36, 0.60, 0.90))
        _lace(p, vm, np.full(X.shape, yb + 0.6) , f)
    # far arm
    if not wrap:
        s2 = B(4.6, 12)
        e2 = ik(s2, far, 9.5, 9.5, 1)
        p.path([s2, e2, far], 2.1, 1.5, dim(MOURN))
        _fingers(p, far, *fa, True)
    # the gown: narrow, standing in a crust of salt
    w = 1 + low * 0.045
    g = p.blob([B(-5.4, 14.6), B(0, 16), B(5.4, 14.2), B(5.6, 8), B(4.0, 1.0), (x0 + 6.5 * w, y0 - 12 + low * 0.5), (x0 + 9.5 * w, y0 - 2), (x0 + 10 * w, 79.4), (x0 - 9.5 * w, 79.4), (x0 - 8 * w, y0 - 3),
                (x0 - 6 * w, y0 - 13 + low * 0.5), B(-4.2, 1.0), B(-6.0, 8)])
    p.form(g, MOURN, 0.06)
    X, Y = R.grid(64, 80)
    for q, k in ((-2.8, 0.09), (1.4, 0.0), (4.4, -0.10)):
        fold = g & (np.abs(X - x0 - q - 0.5 + (Y - hip[1]) * k) < 0.55) & (Y > hip[1] + 4) & (Y < 74)
        p.put(fold, MOURN[2])
        p.put(R.shift(fold, 1, 0) & g, MOURN[5])
    grow = 70.5 - 5.0 * np.round(np.abs(K.nsin(X * 0.62 + 0.8)), 6) - 2.5 * (X > x0 + 4)      # salt climbing from the hem
    cr = g & (Y > grow)
    p.tone(cr, SALT, 0.46 + 0.022 * (X - x0) + 0.16 * K.nsin((X - x0) * 0.8 + 1), outline=False, th=(0.16, 0.38, 0.62, 0.97))
    p.put(cr & (Y < grow + 1.2), SALT[6])
    p.put(g & (np.abs((hip[1] - Y) - 1.4 - (X - hip[0]) * math.tan(math.radians(-lean))) < 1.1), SALT[4])    # a cord of salt beads
    br = p.poly([B(-1.2, 15), B(4.4, 14.4), B(2.4, 8.6)]) & g                                  # the collar
    p.put(br, SALT[5])
    p.put(br & ~R.shift(br, -1, 0), SALT[4])
    if not spill:                                         # the far side of the veil falls past her cheek to the hip
        fv = p.blob([H(3.0, 6.4), H(6.6, 3.0), H(7.4, -3), (B(7.4, 9)[0] - vx * 0.1, B(7.4, 9)[1]), (B(8.4, 0)[0] - vx * 0.2, B(8.4, 0)[1]), (B(5.6, -5)[0] - vx * 0.2, B(5.6, -5)[1]), B(4.0, 3), B(4.0, 13), H(3.0, -4)])
        p.tone(fv, SALT, 0.40 + 0.02 * (X - x0), th=(0.12, 0.36, 0.60, 0.90))
        p.put(fv & ~R.shift(fv, -1, 0) & (Y % 3 < 2), SALT[5])
    # head
    p.segment(H(-0.6, -3), nk, (2.0, 1.8, 2.2), SALT, bias=-0.25)
    fm = p.blob([H(-4.6, 4.6), H(0, 6.4), H(4.4, 4.4), H(5.2, 0.4), H(4.0, -4.0), H(1.4, -7.4), H(-1.8, -5.4), H(-4.6, -0.8)])
    hu, hv = p.xf(ho[0], ho[1], lean * 0.5 + nod)
    p.tone(fm, SALT, 0.74 + 0.05 * hu + 0.02 * hv, th=(0.2, 0.42, 0.58, 0.97))
    if face:
        for u in (-0.4, 3.2):                             # two wet hollows and what runs from them
            p.put(p.ell(*H(u, 0.4), 1.5, 2.1), OUT)
            p.put(p.line(H(u, -1.8), H(u - 0.2, -5.0)) & fm, SALT[3] if hot < 0.5 else L_M)
            if hot > 0:
                p.put(p.ell(*H(u + 0.2, 0.0), 0.9, 1.1), L_M if hot < 0.5 else L_C if hot < 1 else L_W)
            else:
                p.dot(*H(u + 0.2, 0.0), L_D)
    # veil in front: over the brow and down the near side
    if spill:                                             # it has slipped from her and lies about her
        sp = p.blob([B(-7, 13), B(-1, 14), B(-3, 4), (x0 - 4, y0 - 6), (x0 - 16, 79), (x0 - 25, 79), (x0 - 20, y0 - 7), (x0 - 12, y0 - 13 + low * 0.3)])
        p.tone(sp, SALT, 0.55 + 0.02 * (X - x0 + 10) + 0.14 * K.nsin(X * 0.9 + Y * 0.3), th=(0.12, 0.36, 0.60, 0.90))
        p.form(p.blob([H(-5.2, 2), H(-3.6, 7), H(1.5, 7.6), H(4.2, 5.4), H(0, 4.2), H(-3.2, -1)]), SALT, -0.15)   # her bare head
    else:
        fr = p.blob([H(5.6, 3.6), H(3.4, 7.6), H(-2.4, 8.2), H(-6.6, 4.0), H(-7.4, -3), B(-8.6, 9), B(-7.6, 1), (x0 - 9 - vx * 0.5, y0 - 13 - vl * 0.4), (x0 - 8.6 - vx * 0.7, y0 - 5 - vl * 0.7),
                     (x0 - 5.6 - vx * 0.4, y0 - 7 - vl * 0.6), B(-3.4, -2), B(-3.6, 8), H(-4.0, -4.6), H(-3.4, 1.4), H(0.8, 4.4)])
        p.tone(fr, SALT, 0.72 + 0.03 * (X - x0) - 0.005 * (Y - ho[1]), th=(0.12, 0.36, 0.60, 0.90))
        ed = fr & ~R.shift(fr, -1, 0) & (Y > ho[1])          # scalloped lace along its edge
        p.put(ed & (Y % 4 < 2), SALT[3])
        p.put(p.line(H(-3.2, 1.6), H(1.0, 4.2)) | p.line(H(1.0, 4.2), H(5.2, 3.4)), SALT[6])
        for u in (-3.0, 0.6, 3.6):
            p.dot(*H(u, 3.0 + abs(u) * 0.1), SALT[3])
    # near arm
    if not wrap:
        s1 = B(-3.8, 12)
        e1 = ik(s1, near, 10, 10, -1 if back else 1)
        p.path([s1, e1, near], 2.5, 1.7, MOURN)
        c = (near[0] + (e1[0] - near[0]) * 0.22, near[1] + (e1[1] - near[1]) * 0.22)
        p.ball(*c, 2.4, 2.4, SALT)                        # lace cuff
        _fingers(p, near, *na)
    else:                                                 # the veil closed round her: one pillar of salt
        out = [H(4.6, 6.4), H(-3.4, 7.6), H(-7.6, 2.6), (x0 - 7.4, y0 - 40), (x0 - 9.8, y0 - 36), (x0 - 9.0, y0 - 22), (x0 - 11.4, y0 - 19), (x0 - 11.0, y0 - 8), (x0 - 14, 79.6),
               (x0 + 13.6, 79.6), (x0 + 11.4, y0 - 11), (x0 + 9.2, y0 - 14), (x0 + 10.2, y0 - 31), (x0 + 8.0, y0 - 34), H(6.6, -5), H(7.2, 1.4)]
        sh = p.poly(out)
        p.ring(sh)
        a1 = x0 - 3.6 + 1.2 * np.floor((Y - 20) / 13) % 3    # broken facets, light from the right
        a2 = x0 + 4.4 - 1.6 * (np.floor((Y - 14) / 17) % 2)
        p.put(sh, SALT[4])
        p.put(sh & (X < a1), SALT[3])
        p.put(sh & (X > a2), SALT[5])
        p.put(sh & (np.abs(X - a1) < 0.6), SALT[2])
        for x1, y1, x2, y2 in ((-9, -36, -3, -33), (-10, -20, -3, -23), (-3, -28, 4, -25), (3, -14, 11, -17), (-4, -11, 4, -8)):
            ln_ = p.line((x0 + x1, y0 + y1), (x0 + x2, y0 + y2)) & sh
            p.put(ln_, SALT[2])
            p.put(R.shift(ln_, 0, 1) & sh, SALT[5])
        lc = [H(5.6, 5.6), H(-2.8, 7.0), H(-6.8, 1.6), (ho[0] - 4, ho[1] + 9), (ho[0] + 1, ho[1] + 13), (ho[0] + 5.6, ho[1] + 8)]
        vb = p.blob(lc) & sh                              # what is left of the lace over her bowed face
        p.put(vb, SALT[5])
        p.put(vb & (X < ho[0] - 2), SALT[4])
        p.put(R.dilate(vb) & sh & ~vb, SALT[2])
        p.put(vb & ~R.erode(R.erode(vb)) & R.erode(vb) & (Y > ho[1] + 2) & ((X + Y) % 4 < 2), SALT[3])
        if face:
            for u in (-0.6, 3.0):                         # her hollows show through it, faint
                p.put(p.ell(*H(u, -0.6), 1.3, 1.6), SALT[3])
        for qx, h, wd in ((-11, 9, 2.4), (11, 12, 2.6), (6, 6, 2.2), (-6, 5, 2.0)):
            _shard(p, (x0 + qx, 79), (x0 + qx * 1.3, 79 - h), wd)
    if crack:
        col = (L_M, L_C, L_W)[min(crack, 3) - 1]
        ln = [((ho[0] + 2, ho[1] - 6), (ho[0] - 1, ho[1] + 3), (ho[0] + 2, ho[1] + 9), (ho[0] - 2, ho[1] + 17)),
              ((x0 + 6, y0 - 28), (x0 + 1, y0 - 22), (x0 + 3, y0 - 13), (x0 - 2, y0 - 7)),
              ((x0 - 7, y0 - 24), (x0 - 4, y0 - 17), (x0 - 7, y0 - 9)), ((x0 + 8, y0 - 12), (x0 + 5, y0 - 6), (x0 + 7, y0 - 2))]
        for pl in ln[:crack + 1]:
            for a, b in zip(pl, pl[1:]):
                c = p.cap(a, b, 0.9 if crack > 1 else 0.6) & p_alpha(p)
                p.put(R.dilate(c) & p_alpha(p) & ~c, SALT[2])
                p.put(c, L_D if crack == 1 else L_M)
                if crack > 1:
                    p.put(p.line(a, b) & p_alpha(p), col)
    for x, y, a, n in shards:
        _shard(p, pol((x, y), a + 180, n * 0.5), pol((x, y), a, n * 0.5), max(1.2, n * 0.2))
    for x, y in drops:
        _tear(p, x, y)
    return p.done(True, tag)


def p_alpha(p):
    return p.rgba[..., 3] > 0


def _tear(p, x, y, r=1.7):
    m = p.ell(x, y, r, r) | p.poly([(x - r * 0.8, y - 0.4), (x, y - r * 2.4), (x + r * 0.8, y - 0.4)])
    p.ring(m)
    p.put(m, L_M)
    p.put(p.ell(x + 0.2, y, r * 0.6, r * 0.6), L_W)


def widow_frames():
    W = keyed(widow)
    rest = [W(at=(32, 78), wrap=1, nod=4, f=i, hot=0, tag="widow rest", crack=0) for i in range(4)]
    q = rest[2]                                           # the one sign of her: a tear gathers under the lace
    q.put(q.rect(36, 41, 36, 42), L_M)
    q = rest[3]
    q.put(q.rect(36, 45, 36, 47), L_M)
    idle = [W(nod=6 + n, head=(0, h), near=(40, 56 + h), far=(42, 55 + h), na=(-60, 14, 5), fa=(-50, 14, 5), veil=(v, 0), f=0) for n, h, v in ((0, 0, 0), (1, 0.6, 0.5), (3, 1.2, 1), (1, 0.6, 0.5))]
    walk = [W(lean=5, nod=6, head=(0, (0, 0.6, 1, 0, 0.6, 1)[i]), at=(31, 78), near=(41 + (0, 1, 1, 0, -1, -1)[i], 56), far=(42 - (0, 1, 1, 0, -1, -1)[i], 55), na=(-55, 14, 5), fa=(-45, 14, 5),
              veil=(3 + (0, 1.5, 3, 3, 1.5, 0)[i], (0, 1, 2, 2, 1, 0)[i]), train=(0, 2, 4, 5, 3, 1)[i]) for i in range(6)]
    aw = [W(lean=-6, nod=4, near=(22, 42), far=(43, 50), na=(120, 22, 7), fa=(-30, 18, 6), back=True, veil=(-1, 0)),
          W(at=(30, 78), lean=-12, nod=10, near=(13, 34), far=(44, 48), na=(120, 26, 10), fa=(-15, 20, 7), back=True, hot=0.6, low=2),
          W(at=(30, 78), lean=-16, nod=16, near=(10, 27), far=(45, 47), na=(108, 30, 13), fa=(-8, 22, 8), back=True, hot=1, low=4, comb=0.5)]
    a = [W(at=(31, 78), lean=24, nod=-6, near=(50, 56), far=(26, 60), na=(4, 16, 11), fa=(200, 14, 6), veil=(9, 6), hot=1, low=5, train=2, sm=((33, 52), 29, 27, 130, 6, 0.34, (SALT[6], SALT[3]))),
         W(at=(31, 78), lean=30, nod=-10, near=(50, 63), far=(24, 58), na=(-14, 14, 11), fa=(190, 14, 6), veil=(12, 10), hot=1, low=7, train=3, sm=((33, 52), 29, 24, 70, -40, 0.28, (SALT[6], SALT[3]))),
         W(at=(31, 78), lean=22, nod=-4, near=(48, 66), far=(30, 62), na=(-34, 12, 9), fa=(-120, 12, 5), veil=(6, 4), low=5, train=2)]
    bw = [W(lean=-4, nod=-14, near=(41, 46), far=(44, 45), na=(70, 16, 5), fa=(60, 16, 5), hot=0.4),
          W(lean=-8, nod=-30, head=(-1, 0), near=(41, 38), far=(46, 38), na=(84, 22, 6), fa=(64, 22, 6), hot=0.6, veil=(-3, 0), comb=0.3),
          W(lean=-11, nod=-46, head=(-2, 0.6), near=(38, 32), far=(47, 34), na=(92, 26, 7), fa=(58, 26, 7), hot=1, veil=(-5, 0), comb=0.6, drops=((42, 22),))]
    b = [W(lean=14, nod=4, near=(51, 38), far=(52, 47), na=(34, 26, 8), fa=(4, 24, 8), hot=1, veil=(7, 3), drops=((56, 22), (60, 34))),
         W(lean=16, nod=8, near=(52, 42), far=(52, 50), na=(16, 26, 8), fa=(-10, 24, 8), hot=1, veil=(8, 4), drops=((49, 18), (59, 25))),
         W(lean=10, nod=10, near=(49, 48), far=(49, 53), na=(-10, 20, 7), fa=(-30, 20, 6), veil=(4, 1))]
    cw = [W(at=(32, 78), lean=0, nod=10, near=(28, 48), far=(39, 47), na=(60, 16, 6), fa=(120, 16, 6)),
          W(at=(32, 78), wrap=0.5, nod=8, crack=1, grow=0.5),
          W(at=(32, 78), wrap=1, nod=6, crack=3, comb=0.7, low=-1, grow=1.0)]
    c_ = [W(at=(32, 78), lean=0, nod=-10, near=(14, 45), far=(50, 45), na=(160, 24, 11), fa=(20, 24, 11), back=True, veil=(8, 10), hot=1, comb=1.2,
            shards=((7, 28, 130, 8), (56, 27, 50, 8), (5, 58, 190, 8), (59, 60, -10, 8), (22, 14, 110, 7), (46, 13, 70, 7))),
          W(at=(32, 78), lean=2, nod=-8, near=(13, 49), far=(51, 49), na=(180, 22, 11), fa=(0, 22, 11), back=True, veil=(11, 12), hot=1, comb=1.0,
            shards=((4, 22, 130, 5), (60, 21, 50, 5), (59, 68, -20, 6), (17, 8, 110, 5), (50, 7, 70, 5))),
          W(at=(32, 78), lean=2, nod=0, near=(16, 53), far=(48, 53), na=(214, 18, 9), fa=(-34, 18, 9), back=True, veil=(6, 6), hot=0.6, comb=0.4),
          W(at=(32, 78), lean=2, nod=4, near=(38, 58), far=(43, 56), na=(-60, 14, 5), fa=(-50, 14, 5), veil=(2, 1), hot=0.3)]
    tired = [W(at=(29, 78), lean=20 + n, nod=20 + 2 * n, low=13, head=(2, 2), near=(44, 74), far=(49, 74), na=(-14, 20, 6), fa=(-8, 20, 6), spill=True, hot=0.4) for n in (0, 1, 2, 1)]
    hurt = [W(lean=-14, nod=-20, near=(42, 40), far=(48, 44), na=(50, 30, 6), fa=(20, 30, 6), veil=(-4, 0), hot=1, shards=((52, 24, 40, 6), (56, 32, 10, 5))),
            W(lean=-6, nod=-6, near=(42, 48), far=(45, 50), na=(10, 20, 5), fa=(0, 20, 5), veil=(-2, 0), hot=0.4)]
    d0 = W(lean=-18, nod=-34, head=(-1, 1), near=(43, 34), far=(50, 42), na=(70, 34, 8), fa=(30, 30, 7), veil=(-4, 0), hot=1, crack=1, comb=0.8, shards=((54, 22, 40, 7), (16, 16, 120, 6), (58, 34, 10, 5)))
    # she draws the veil round her and is salt; and the salt runs away from the top down
    pillar = W(at=(32, 78), wrap=1, nod=6, hot=0)
    death = told(W, d0, W(at=(32, 78), lean=-2, nod=-10, near=(40, 40), far=(44, 42), na=(80, 16, 5), fa=(70, 16, 5), hot=1, veil=(-2, 0)), W(at=(32, 78), wrap=0.5, nod=2, crack=1, hot=0.4), W(at=(32, 78), wrap=1, nod=5, crack=1), pillar, pillar,
                 _runs_away(pillar, 24, 2), _runs_away(pillar, 38, 5), _runs_away(pillar, 52, 8), _runs_away(pillar, 64, 11), _runs_away(pillar, 74, 13, grains=False), _runs_away(pillar, 74, 12, grains=False))
    return enliven(W, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c_),
            ("tired", tired), ("hurt", hurt), ("death", death)], 32, dict(near=(36, 57), far=(30, 58), na=(-88, 10, 5), fa=(-92, 10, 5), head=(-1.0, 0.0), nod=0.0),
                   (dict(near=(39, 42), na=(40, 12, 5), nod=14.0, head=(0.5, 1.0)),
                    dict(near=(40, 36), na=(70, 16, 5), nod=18.0, head=(0.5, 1.4)),
                    dict(near=(43, 40), na=(10, 20, 5), nod=6.0, veil=(1.5, 1.0)),
                    dict(nod=-8.0, head=(0.0, -0.6), veil=(2.0, 0.6))), whole=(), wake=({}, dict(crack=1), dict(crack=2), dict(crack=3), dict(crack=3)))


def salted(src):
    """The same figure, all of salt: cloth, hollows and light gone over to crystal."""
    p = Q(src.w, src.h)
    p.rgba = src.rgba.copy()
    for a, b in [(MOURN[i], SALT[(1, 2, 3, 3, 4, 5, 5)[i]]) for i in range(1, 7)] + [(L_D, SALT[2]), (L_M, SALT[3]), (L_C, SALT[3]), (L_W, SALT[4])]:
        p.rgba[np.all(p.rgba == np.array(a, np.uint8), axis=-1)] = b
    return p


def _runs_away(src, y, h, grains=True):
    """A pillar of salt that is gone down to row y and lies h high about its own foot."""
    p = Q(src.w, src.h)
    p.rgba = src.rgba.copy()
    X, Y = R.grid(p.w, p.h)
    top = y + 3.5 * K.nsin(X * 0.55 + y) + 0.16 * (X - 24)          # it goes from her left shoulder first
    gone = (Y < top) | (y > 72)
    p.rgba[gone] = 0
    rim = (p.rgba[..., 3] > 0) & (Y < top + 1.2)
    p.put(rim, OUT)
    m = p.blob([(32 - h * 2.2, 80), (32 - h * 1.5, 78 - h * 0.35), (30 - h * 0.5, 79 - h * 0.9), (34, 78.6 - h), (36 + h * 0.5, 79 - h * 0.8), (34 + h * 1.5, 78 - h * 0.3), (34 + h * 2.1, 80)]) & p.rect(1, 0, 62, 79)
    p.form(m, SALT, 0.08, radius=5)
    if h > 8:                                            # what was whole stays whole: two points of her comb
        for a, b in (((27, 76), (19, 66 + (h < 13))), ((41, 76), (46, 65 + (h < 13)))):
            _shard(p, a, b, 2.4)
        p.put(m & (Y > 76 - 0.2 * h) & (np.round(K.nsin(X * 1.7 + Y * 2.3), 6) > 0.8), SALT[3])
    if grains:
        for k in range(16):
            gx = 32 + (R.hash01(k, y, 3) - 0.5) * (18 + h)
            gy = y - 4 + R.hash01(k, y, 5) * (74 - y)
            q = p.rect(int(gx), int(gy), int(gx) + k % 2, int(gy) + (k % 3 == 0))
            p.under(R.dilate(q) & ~q, SALT[2])
            p.put(q, SALT[6 if k % 2 else 5])
    return p.done(True, "widow salt")


def widow_statue_fx():
    """What she leaves standing: herself in salt (it stands where she stood: the cell is hers, cropped)."""
    pose = dict(nod=8, near=(40, 56), far=(42, 55), na=(-60, 14, 5), fa=(-50, 14, 5), at=(32, 78), tall=0.52)

    def cut(q):
        c = Q(48, 64)
        c.rgba[:] = q.rgba[16:80, 8:56]
        return c.done(True, "statue")
    stand = salted(widow(**pose))
    crack = []
    for k in (1, 2, 3):
        q = salted(widow(**pose))
        lit = widow(crack=k, **pose)
        m = np.any([np.all(lit.rgba == np.array(c, np.uint8), axis=-1) for c in T.LIGHT] + [np.all(lit.rgba == np.array(L_D, np.uint8), axis=-1)], axis=0)
        q.rgba[m] = lit.rgba[m]
        crack.append(cut(q))
    seeds = ((32, 72, 0, 0, 0), (22, 70, -7, 0, 0), (42, 72, 8, 0, 0), (24, 52, -9, -50, 0), (38, 54, 9, 50, 0), (33, 38, 4, 60, 3), (30, 24, -5, -70, 2))
    br = []
    for k, t in enumerate((0.3, 0.6, 0.85, 1.0)):
        p = Q(64, 80)
        T.shatter(p, stand.rgba, seeds, t, 79)
        if k < 2:
            p.under(p.ell(32, 50, 11 - k * 5, 15 - k * 6), (L_C, L_M)[k])
        br.append(cut(p))
    return [("stand", [cut(stand)]), ("crack", crack), ("break", br)]


def widow_tear_fx():
    """A tear of brine and light, shivering as it falls."""
    out = []
    for f in range(4):
        p = Q(16, 16)
        w = (0, 0.7, 0, -0.7)[f]
        m = p.ell(8, 9.6, 3.9 + w * 0.4, 3.9 - w * 0.4) | p.poly([(4.8, 8.4), (8 + w, 1.4), (11.2, 8.4)])
        p.ring(m)
        p.put(m, SALT[5])
        p.put(m & (R.grid(16, 16)[0] < 6.6), SALT[4])
        p.put(p.ell(8, 10, 2.4, 2.4), L_M)
        p.put(p.ell(8.3, 9.6, 1.5, 1.5), L_W)
        out.append(p.rgba)
    return [("fly", out)]


# ---------------------------------------------------------------------------
# Sluicejaw (96x64, anchor 48,63; box 48x34): a crab whose shell is a pair of lock gates
# ---------------------------------------------------------------------------

def _gate(p, tl, tr, br, bl, inner, weed=0.5, k=0, teeth=True, dark=0.0):
    """One leaf of the gates: upright planks, three iron straps, a brace, teeth along the edge where the
    leaves meet (`inner`: 1 right, 0 left), weed hanging from the top."""
    m, u, v = quad(p, tl, tr, br, bl)
    if m.sum() < 8:
        return m
    w = max(1.0, abs(tr[0] - tl[0]) + abs(tr[1] - tl[1]) * 0.3)
    h = max(1.0, abs(bl[1] - tl[1]))
    if teeth:
        a, b = (tr, br) if inner else (tl, bl)
        sg = (1 if inner else -1) * (1 if tr[0] > tl[0] else -1)
        t = np.zeros((p.h, p.w), bool)
        for i in range(5):
            q0, q1 = (i + 0.12) / 5, (i + 0.88) / 5
            e = lambda q: (a[0] + (b[0] - a[0]) * q, a[1] + (b[1] - a[1]) * q)  # noqa: E731
            c = e((q0 + q1) / 2)
            t |= p.poly([e(q0), (c[0] + sg * 3.4, c[1]), e(q1)])
        p.ring(t)
        p.put(t, SHELL_R[5])
    p.ring(m, OAK[1])
    n = max(2, round(w / 4.6))
    pl = np.floor(np.clip(u, 0, 0.999) * n).astype(int)
    lit = 0.60 - 0.12 * v + (u if inner else 1 - u) * 0.10 - dark + np.where((pl + k) % 3 == 1, -0.16, 0.0)
    p.tone(m, OAK, lit, outline=False, th=(0.10, 0.36, 0.62, 0.95))
    p.put(m & ((np.clip(u, 0, 0.999) * n) % 1 < 1.0 * n / w), OAK[2])
    top = m & (v < 2.6 / h)                               # the head beam of the leaf
    p.put(top, OAK[4 if dark > 0.05 else 5])
    p.put(m & (v >= 2.6 / h) & (v < 3.7 / h), OAK[2])
    for c in (0.34, 0.80):                                # two iron straps, a bolt near each end
        st = m & (np.abs(v - c) < (1.9 if h > 15 else 1.3) / h)
        p.put(st, BRASS_R[2])
        p.put(st & (v < c + (0.4 if h > 15 else -0.2) / h), BRASS_R[3])
        if w > 12:
            for q in (0.22, 0.72):
                p.put(st & (np.abs(u - q) < 1.0 / w) & (v < c + 0.4 / h), BRASS_R[5])
    e = m & ((u > 1 - 2.4 / w) if inner else (u < 2.4 / w))   # the iron edge where they meet
    p.put(e, BRASS_R[3 if dark > 0.05 else 4])
    if weed:                                              # a quilt of weed over one corner, a few long strands
        uu = 1 - u if inner else u
        hang = weed * np.where(uu > 0.45, 0.20 + 0.26 * np.round(np.abs(K.nsin(uu * 11.0 + k)), 6), 0.0)
        g = m & (v < hang)
        p.put(m & (v < hang + 1.2 / h) & (hang > 0), OAK[2])
        p.put(g, WEED[4 if dark < 0.05 else 3])
        p.put(g & (v < 0.45 * hang), WEED[5 if dark < 0.05 else 4])
    return m


def _beam(p, a, b, w=2.7, dark=False):
    """A balance beam with an iron cap on its free end b."""
    c = (b[0] + (a[0] - b[0]) * 0.16, b[1] + (a[1] - b[1]) * 0.16)
    d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
    n = (-(b[1] - a[1]) / d * w, (b[0] - a[0]) / d * w)
    m = p.poly([(a[0] - n[0] * 0.7, a[1] - n[1] * 0.7), (b[0] - n[0] * 1.35, b[1] - n[1] * 1.35), (b[0] + n[0] * 1.35, b[1] + n[1] * 1.35), (a[0] + n[0] * 0.7, a[1] + n[1] * 0.7)])
    p.ring(m, OAK[1])
    rm = dim(OAK) if dark else OAK
    p.put(m, rm[4])
    p.put(m & ~R.shift(R.shift(m, 0, 1), 0, 1), rm[5])
    p.put(m & ~R.shift(R.shift(m, 0, -1), 0, -1), rm[3])
    q = m & p.poly([(c[0] - n[0] * 2, c[1] - n[1] * 2), (b[0] - n[0] * 2 , b[1] - n[1] * 2), (b[0] + n[0] * 2, b[1] + n[1] * 2), (c[0] + n[0] * 2, c[1] + n[1] * 2)])
    p.put(q, BRASS_R[3 if dark else 4])
    p.put(q & ~R.shift(m, 0, 1), BRASS_R[4 if dark else 6])


def _winch(p, o, turn, r=8.6):
    """The other claw: a toothed sluice winch with its crank."""
    X, Y = R.grid(p.w, p.h)
    d = np.hypot(X - o[0], Y - o[1])
    an = np.degrees(np.arctan2(Y - o[1], X - o[0])) - turn
    disc = d < r - 1.4
    m = disc | ((d < r + 1.4) & (np.round((an / 45) % 1, 6) < 0.52))
    p.ring(m)
    up = (X - o[0]) * 0.4 - (Y - o[1]) * 0.9
    p.put(m, BRASS_R[4])
    p.put(m & (up > 3.5), BRASS_R[5])
    p.put(m & (up < -4.0), BRASS_R[3])
    p.put(d < r - 3.6, BRASS_R[2])
    for q in (0, 60, 120):                                # spokes
        a, b = pol(o, -turn + q, r - 3), pol(o, -turn + q + 180, r - 3)
        p.put(p.cap(a, b, 0.8) & (d < r - 3), BRASS_R[4])
    p.ball(*o, 2.2, 2.2, GOLD_R)
    a = pol(o, -turn - 40, r + 1.5)
    p.limb(o, a, 1.3, 1.3, GOLD_R)
    p.ball(*a, 2.2, 2.2, WINE_R)


def _lamp_eye(p, base, top, look=0, hot=0.0, shut=False, dead=False):
    """An eye on a stalk, built like a harbour lamp."""
    mid = ((base[0] + top[0]) / 2 + 1.5, (base[1] + top[1]) / 2)
    p.path([base, mid, (top[0], top[1] + 4)], 1.7, 1.3, WINE_R)
    x, y = math.floor(top[0]), math.floor(top[1])
    g = p.rect(x - 3, y - 2, x + 3, y + 3)
    hood = p.rect(x - 4, y - 4, x + 4, y - 3) | p.rect(x - 2, y - 6, x + 2, y - 5)
    foot = p.rect(x - 3, y + 4, x + 3, y + 4)
    al = g | hood | foot
    p.ring(al)
    p.put(hood, BRASS_R[4])
    p.put(p.rect(x - 1, y - 6, x + 2, y - 6) | p.rect(x, y - 4, x + 4, y - 4), BRASS_R[6])
    p.put(foot, BRASS_R[3])
    if dead or shut:
        p.put(g, BRASS_R[2])
        p.put(p.rect(x - 3, y + 1, x + 3, y + 1), BRASS_R[4] if dead else L_D)
        return
    p.put(g, L_M if hot < 0.5 else L_C)
    p.put(p.rect(x - 2, y - 1, x + 2, y + 2), L_C if hot < 0.5 else L_W)
    p.put(p.rect(x + look, y - 1, x + look + 1, y + 2), OUT)


def sluicejaw(at=(48, 44), tilt=0.0, op=0.0, legs=None, ph=None, claw=None, cog=(16, 48), turn=0.0, eyes=((44, 19), (56, 17)), hot=0.0, shut=False,
              look=1, breath=0.0, sm=None, water=0.0, wf=0, droop=(0.0, 0.0), glow=0.0, dead=False, spray=(), splashes=(), beams=0.0, squat=0.0, jet=None, tag="sluicejaw"):
    """op: degrees each leaf has swung outwards. claw: (wrist, pointing, openness). water: the rush it rides on."""
    p = Q(96, 64)
    B = loc(at, tilt)
    if sm:
        smear(p, *sm)
    # legs, far ones first; they come out under the gates
    for near in (False, True):
        for i, (hu, fu) in enumerate(((-13, -30), (-6, -14), (7, 15), (13, 31))):
            if near == (i in (0, 3)):
                continue
            q = 0.0 if ph is None else ph + (i * 0.5) % 1 + (0.25 if near else 0)
            sx = 0.0 if ph is None else 3.4 * K.cos(2 * math.pi * q)
            up = 0.0 if ph is None else 3.4 * max(0.0, K.sin(2 * math.pi * q))
            h = B(hu, -8)
            ft = (at[0] + fu + sx, 62.4 - up) if legs is None else legs[i]
            kn = (h[0] + (ft[0] - h[0]) * 0.72, min(h[1], ft[1]) - 3.5 + squat)
            rm = WINE_R if near else dim(WINE_R)
            p.segment(h, kn, (3.0, 3.8, 3.2), rm)
            p.segment(kn, ft, (3.2, 2.9, 0.8), SHELL_R if near else dim(SHELL_R))
    # the soft body behind the gates
    bd = p.blob([B(-20, 12), B(-8, 15.5), B(8, 15.5), B(20, 12), B(23, 0), B(17, -10 - breath), B(0, -13 - breath * 1.6), B(-17, -10 - breath), B(-23, 0)])
    p.form(bd, WINE_R, -0.12)
    if op > 45:
        U, V = p.xf(at[0], at[1], tilt)
        be = p.blob([B(-15, 9), B(0, 13), B(15, 9), B(17, -2), B(11, -9 - breath), B(0, -11 - breath * 1.6), B(-11, -9 - breath), B(-17, -2)])
        p.form(be, T.FLESH_R, 0.05)
        for c in (5.5, 0.2, -5.2):                        # soft rings of the belly
            p.put(be & (np.abs(V - c + 0.016 * U * U) < 0.6) & (np.abs(U) < 13), T.FLESH_R[3])
            p.put(be & (np.abs(V - c + 1.1 + 0.016 * U * U) < 0.6) & (np.abs(U) < 11), T.FLESH_R[5])
        # its heart of hoarded water-light
        r = 3.0 + glow * 2.4 + breath * 0.4
        p.put(p.ell(*B(0, 1), r + 1.4, r + 1.6), T.FLESH_R[2])
        p.put(p.ell(*B(0, 1), r, r * 1.1), L_D if dead else L_M)
        if not dead:
            p.put(p.ell(*B(0, 1), r * 0.62, r * 0.7), L_C if glow < 0.8 else L_W)
    elif op > 0:
        p.put(p.poly([B(-9, 16), B(9, 16), B(9, -8), B(-9, -8)]), L_D)
        p.put(p.poly([B(-4.5, 15), B(4.5, 15), B(4.5, -8), B(-4.5, -8)]), L_M)
        if glow > 0.6:
            p.put(p.poly([B(-2, 14), B(2, 14), B(2, -7), B(-2, -7)]), L_C)
    # underlip and the two small jaws
    if op < 46:
        lip = p.blob([B(-15, -5), B(0, -3), B(15, -5), B(12, -11.5), B(5, -14), B(-5, -14), B(-12, -11.5)])
        p.form(lip, SHELL_R, -0.08, radius=4)
        for sg in (-1, 1):
            p.form(p.blob([B(sg * 6.5, -8.5), B(sg * 6.5, -12.5), B(sg * 2.6, -16.4), B(sg * 1.2, -14.6), B(sg * 2.6, -10.5)]), WINE_R, 0.12)
    # eyes behind the top of the gates
    for e, bx in zip(eyes, (-4, 6)):
        _lamp_eye(p, B(bx, 13), e, look, hot, shut, dead)
    # winch arm, behind its gate
    s0 = B(-19, 2)
    ea = ik(s0, cog, 11, 11, 1)
    p.segment(s0, ea, (2.6, 3.4, 3.0), BRASS_R, bias=-0.1)
    p.segment(ea, cog, (3.0, 3.2, 2.4), BRASS_R, bias=-0.1)
    # the gates
    for sg, inner, dr in ((-1, 1, droop[0]), (1, 0, droop[1])):
        th = math.radians(op)
        w = 23.0
        ix = -sg * w * K.cos(th)                          # from the post to the meeting edge
        ey = 1.0 + 0.22 * K.sin(th)
        G = loc(B(sg * 23.2, 0), tilt + dr)
        post_t, post_b = G(0, 11.5), G(0, -6.0)
        in_t, in_b = G(ix, 17.0 * ey), G(ix, -9.0 * ey)
        bw = K.cos(th)
        be_ = (G(ix * 0.2, 13.0), G(sg * (6 + 11 * abs(bw)), 24 + beams + 2.0 * K.sin(th)))
        if op > 60:
            _beam(p, *be_, dark=True)
        if inner:
            _gate(p, post_t, in_t, in_b, post_b, 1, 0.8, 0, op > 3, 0.12)
        else:
            _gate(p, in_t, post_t, post_b, in_b, 0, 0.8, 2, op > 3)
        if op <= 60:
            _beam(p, G(ix * 0.55, 13.4), be_[1], 2.6)
            p.ball(*G(ix * 0.45, 13.8), 1.6, 1.6, GOLD_R)
        p.tone(p.cap(post_t, post_b, 1.7), BRASS_R, 0.45 if inner else 0.58)
    _winch(p, cog, turn)
    # the crusher in front
    (cx, cy), ang, o = claw or ((73, 50), 20, 0.25)
    s1 = B(19, -1)
    e1 = ik(s1, (cx, cy), 10, 10, -1 if cy < s1[1] else 1)
    p.segment(s1, e1, (2.8, 3.8, 3.4), WINE_R)
    p.segment(e1, (cx, cy), (3.4, 3.8, 2.6), WINE_R)
    T.claw_shape(p, (cx, cy), ang, 8.4, o)
    if water > 0:
        _rush(p, at[0], water, wf)
    if jet:                                               # water out of the crack, a hard straight jet
        (x0, y0), (x1, y1) = jet
        m = p.taper((x0, y0), (x1, y1), 1.6, 3.6)
        p.put(R.dilate(m) & ~m, OUT)
        p.put(m, BRASS_R[4])
        p.put(p.taper((x0, y0 - 0.8), (x1, y1 - 1.2), 1.0, 2.2), FOAM)
    for x, y, r in spray:
        p.put(p.ell(x, y, r, r * 0.9), FOAM)
    for q in splashes:
        splash(p, *q)
    return p.done(True, tag)


def _rush(p, x, k, f):
    """The wave it rides out on: a bank of water, crest forward."""
    X, Y = R.grid(p.w, p.h)
    w = 24 + 20 * k
    top = 63.5 - (9 + 6 * k) * np.clip((X - (x - w)) / (2 * w), 0, 1) ** 0.8 - 1.4 * K.nsin((X + f * 5) * 0.42)
    m = (Y >= top) & (X > x - w) & (X < min(94.0, x + w)) & (X < x + w - 3.5 * np.clip((60 - Y) / 6, -0.6, 1) ** 2 * (Y < 60))
    p.ring(m)
    p.put(m, T.SEA)
    p.put(m & (Y < top + 5), BRASS_R[4])
    p.put(m & (Y < top + 2.4), FOAM)
    p.put(m & (np.abs(Y - top - 9 - K.nsin((X + f * 7) * 0.3)) < 0.8) & (np.floor((X + f * 3) / 7) % 2 == 0), BRASS_R[5])


def _gates_in_mud(p, b=0.0, peep=False, weed=0.9, spread=0.0, eyes_=True):
    """The two leaves lying low against each other, as they are found (and as they are left)."""
    y = 42 + b + spread * 8
    if eyes_:                                             # the lamps are down between the leaves
        p.ring(p.rect(45, int(y) - 3, 51, int(y) + 3))
        p.put(p.rect(45, int(y) - 3, 51, int(y) + 3), BRASS_R[3])
        p.put(p.rect(44, int(y) - 4, 52, int(y) - 4), BRASS_R[4])
        if peep:
            p.put(p.rect(46, int(y) - 1, 50, int(y) - 1), L_M)
    _beam(p, (45, y + 3), (6 - spread * 2, 49 + spread * 8), 2.4, True)
    _beam(p, (52, y + 4), (90, 53 + spread * 5), 2.4, True)
    _gate(p, (18 - spread * 4, 47 + b + spread * 7), (47, y), (49, 62), (9, 62), 1, weed, 0, False)
    _gate(p, (49, y + 1), (79 + spread * 4, 48 + b + spread * 6), (88, 62), (51, 62), 0, weed * 0.8, 2, False)
    X, Y = R.grid(p.w, p.h)                               # mud up against the timber
    t = 61.4 - 1.8 * np.abs(K.nsin(X * 0.13)) - 0.9 * K.nsin(X * 0.07 + 1) + np.clip((np.abs(X - 48) - 36) / 3, 0, 9)
    m = (Y > t) & (X > 2) & (X < 94)
    p.ring(m)
    p.put(m, OAK[3])
    p.put(m & (Y < t + 1.2), OAK[4])


def sluicejaw_frames():
    S = keyed(sluicejaw)
    rest = []
    for i in range(4):
        p = Q(96, 64)
        _gates_in_mud(p, (0, 0, 1, 1)[i], i == 2)
        rest.append(p.done(True, "sluicejaw rest"))
    idle = [S(at=(48, 44 + b), eyes=((43, 19 + e), (56, 17 + b * 1.2)), turn=t, claw=((73, 50 + b), 20 + 3 * b, 0.2 + 0.15 * b), breath=b)
            for b, e, t in ((0, 0, 0), (0.6, 0, 0), (1.2, 1, 6), (0.6, 1, 3))]
    # a lamp looks out between the leaves and ducks again; then the whole gate gets up
    wake = []
    for b_, peep in ((-2.4, True), (0.6, False)):
        p = Q(96, 64)
        _gates_in_mud(p, b_, peep)
        wake.append(p.done(True, "sluicejaw wake"))
    down = S(at=(48, 53), eyes=((44, 39), (55, 38)), cog=(17, 56), claw=((74, 59), -14, 0.1), squat=4, droop=(-6, 6))
    wake += [between(S, down, idle[0], t) for t in (0.3, 1.12, 0.95)]
    walk = [S(at=(48, 43.6 + (0, -1, 0, 0, -1, 0)[i]), tilt=(1.5, 0, -1.5, -1.5, 0, 1.5)[i], ph=i / 6, turn=i * 15,
              eyes=((44 + (0, 1, 1, 0, -1, -1)[i], 19), (57 + (1, 1, 0, -1, -1, 0)[i], 17)), claw=((73, 49 + (0, 1, 1, 0, -1, -1)[i]), 18, 0.25),
              cog=(16, 48 + (0, -1, -1, 0, 1, 1)[i])) for i in range(6)]
    aw = [S(at=(46, 44.5), tilt=-4, claw=((74, 38), 60, 0.5), eyes=((41, 20), (53, 17)), cog=(15, 51)),
          S(at=(44, 45.5), tilt=-8, claw=((72, 30), 84, 0.8), eyes=((38, 22), (50, 18)), cog=(14, 52), hot=0.6),
          S(at=(43, 46), tilt=-11, claw=((70, 26), 96, 1.0), eyes=((36, 23), (48, 18)), cog=(14, 53), hot=1)]
    a = [S(at=(51, 45), tilt=8, claw=((74, 46), 4, 0.9), eyes=((52, 21), (64, 21)), cog=(20, 44), hot=1, sm=((56, 46), 36, 34, 84, 2, 0.34)),
         S(at=(53, 46), tilt=11, claw=((73, 53), -8, 0.0), eyes=((55, 23), (67, 24)), cog=(22, 42), hot=1, sm=((58, 46), 36, 32, 50, -20, 0.26), splashes=((84, 62, 0.3, 5, 8),)),
         S(at=(51, 45.5), tilt=6, claw=((73, 54), -6, 0.1), eyes=((50, 21), (62, 20)), cog=(18, 47))]
    bw = [S(at=(48, 46), op=3, claw=((73, 55), 0, 0.2), cog=(18, 53), turn=-20, eyes=((41, 25), (57, 24)), beams=2, squat=-2),
          S(at=(48, 48), op=5, claw=((72, 56), -6, 0.1), cog=(18, 54), turn=-50, eyes=((38, 28), (60, 27)), beams=5, squat=-4, glow=0.5, hot=0.6),
          S(at=(48, 49), op=7, claw=((71, 56), -6, 0.0), cog=(18, 55), turn=-80, eyes=((36, 29), (62, 28)), beams=9, squat=-5, glow=1, hot=1)]
    b = [S(at=(45, 45), tilt=-5, op=34, glow=1, hot=1, claw=((73, 56), -4, 0.2), cog=(15, 53), turn=30, eyes=((36, 21), (52, 17)), beams=4,
           jet=((48, 40), (86, 37)), spray=((90, 33, 1.6), (82, 30, 1.4), (90, 43, 1.4))),
         S(at=(44, 45), tilt=-6, op=40, glow=0.9, hot=1, claw=((73, 56), -4, 0.2), cog=(15, 53), turn=70, eyes=((35, 21), (51, 17)), beams=4,
           jet=((47, 42), (87, 40)), spray=((91, 35, 1.6), (78, 34, 1.4), (88, 47, 1.6))),
         S(at=(46, 45), tilt=-2, op=22, glow=0.4, claw=((74, 54), 6, 0.2), cog=(16, 51), turn=100, eyes=((40, 20), (54, 18)), spray=((57, 50, 1.8), (62, 55, 1.6)))]
    cw = [S(at=(48, 43), op=45, claw=((75, 42), 50, 0.5), cog=(17, 40), eyes=((42, 18), (55, 16)), glow=0.4, water=0.05, wf=0),
          S(at=(48, 41), op=100, claw=((76, 34), 66, 0.8), cog=(17, 32), eyes=((41, 15), (56, 13)), glow=0.8, hot=0.6, water=0.3, wf=1, turn=20),
          S(at=(48, 40), op=126, claw=((76, 30), 74, 1.0), cog=(17, 27), eyes=((40, 13), (57, 11)), glow=1, hot=1, water=0.5, wf=2, turn=40)]
    c_ = [S(at=(49, 40), tilt=9, op=126, claw=((74, 40), 14, 1.0), cog=(17, 34), eyes=((50, 13), (64, 15)), glow=1, hot=1, water=1, wf=i, turn=60 * i, splashes=((84, 48 + i, 0.5, 6, 8),) if i % 2 == 0 else ())
          for i in range(3)]
    c_.append(S(at=(49, 42), tilt=4, op=112, claw=((72, 47), 8, 0.5), cog=(17, 40), eyes=((47, 16), (60, 17)), glow=0.6, water=0.35, wf=3))
    tired = [S(at=(47, 49 + q * 0.7), tilt=2, op=62, droop=(-5, 8), claw=((73, 59), -14, 0.4), cog=(16, 55), eyes=((41, 33 + q), (57, 36 + q)), look=0, shut=i == 2, squat=3, breath=q * 1.6)
             for i, q in enumerate((0, 0.6, 1.2, 0.6))]
    bare = [S(at=(48, 47.5 + q * 0.5), op=130, claw=((72, 56), -4, 0.35 + q * 0.2), cog=(15, 54), eyes=((42, 23 + q), (56, 21 + (1.2 - q))), look=(0, 1, 1, 0)[i], squat=1, breath=q * 1.8, glow=0.3 + 0.4 * q)
            for i, q in enumerate((0, 0.6, 1.2, 0.6))]
    hurt = [S(at=(44, 45), tilt=-9, op=26, droop=(-6, 6), claw=((72, 40), 40, 0.9), cog=(13, 52), eyes=((33, 24), (47, 15)), look=0, hot=1),
            S(at=(46, 44.5), tilt=-4, op=12, claw=((73, 46), 28, 0.5), cog=(15, 50), eyes=((39, 21), (52, 17)), look=0)]
    d0 = S(at=(44, 44), tilt=-13, op=48, droop=(-10, 14), claw=((71, 32), 60, 1.0), cog=(14, 54), eyes=((30, 27), (45, 13)), look=0, hot=1, glow=1)
    # both leaves thrown open: all the water it kept runs out, and its light with it; then the gates fall to over nothing
    wide = dict(legs=None, cog=(17, 50), look=0)
    death = told(S, d0, 0.5, S(at=(48, 42), op=110, claw=((76, 34), 66, 0.9), eyes=((40, 15), (57, 13)), glow=1, hot=1, water=0.4, wf=0, **wide), S(at=(48, 41), op=128, claw=((76, 36), 60, 1.0), eyes=((39, 14), (58, 12)), glow=1, hot=1, water=1.0, wf=1, **wide),
                 S(at=(48, 43), op=126, claw=((76, 44), 30, 0.8), eyes=((40, 18), (57, 16)), glow=0.7, hot=0.4, water=0.9, wf=2, **wide), S(at=(48, 46), op=122, claw=((75, 52), 6, 0.5), eyes=((39, 25), (58, 24)), glow=0.3, water=0.5, wf=3, **wide),
                 S(at=(48, 49), op=116, claw=((74, 57), -8, 0.3), eyes=((37, 34), (61, 35)), glow=0.0, water=0.15, wf=4, squat=3, **wide), S(at=(48, 51), op=112, claw=((74, 59), -14, 0.2), eyes=((35, 39), (64, 41)), dead=True, squat=4, **wide),
                 S(at=(48, 52), op=60, claw=((74, 59), -14, 0.2), cog=(17, 56), eyes=((35, 43), (64, 45)), dead=True, squat=4))
    for k, t in enumerate((0.0, 0.5, 1.0, 1.0)):          # the leaves lie over what is left of it, the claw and the winch beside them
        p = Q(96, 64)
        _winch(p, (13, 53 + t), -30 - 25 * t)
        _gates_in_mud(p, 2 - 2 * (k == 0), False, 0.5, t, False)
        T.claw_shape(p, (72, 58), -8, 7.6, 0.7 - 0.4 * t)
        if k == 0:
            splash(p, 48, 42, 0.5, 7, 16)
        death.append(p.done(True, "sluicejaw heap"))
    return enliven(S, [("rest", rest), ("wake", wake), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c_),
            ("tired", tired), ("bare", bare), ("hurt", hurt), ("death", death)], 48, dict(claw=((60, 52), 44, 0.3), at=(48, 43), eyes=((45, 18), (53, 17))),
                   (dict(eyes=((42, 14), (57, 12)), turn=20.0),
                    dict(eyes=((47, 16), (63, 14)), turn=40.0, claw=((73, 47), 46, 0.9)),
                    dict(eyes=((47, 16), (63, 14)), turn=60.0, claw=((73, 47), 46, 0.05)),
                    dict(eyes=((43, 20), (56, 18)), at=(48, 45), turn=80.0)))


def sluice_jet_fx():
    """A hard slug of water with a splinter of drowned light in its nose."""
    out = []
    for f in range(4):
        p = Q(16, 16)
        w = (0, 1, 0, -1)[f]
        m = p.blob([(1.5, 8 + w), (5, 6.2), (10, 4.0), (14, 6.4), (14.4, 9), (10.4, 12), (5, 10)])
        p.ring(m)
        p.put(m, BRASS_R[4])
        p.put(m & (R.grid(16, 16)[1] < 8 + 0.6 * w), FOAM)
        p.put(p.ell(11.3, 8.2, 2.0, 1.9), L_M)
        p.put(p.ell(11.6, 7.9, 1.2, 1.1), L_W)
        for k in range(2):
            p.under(p.ell(2 + (f * 2 + k * 3) % 5, 4 + k * 8 + (f % 2), 1.0, 1.0), FOAM)
        out.append(p.rgba)
    return [("fly", out)]


# ---------------------------------------------------------------------------
# The Figurehead (96x80, anchor 44,79; box 34x46): a carved woman dragging her broken prow like a shell
# ---------------------------------------------------------------------------

def _anchor(p, o, ang, s=1.0, chain_=False):
    """An anchor held by its ring at o; ang: where the shank points (0 right, 90 up)."""
    a = lambda u, v: (o[0] + s * (u * K.cos(math.radians(ang)) + v * K.sin(math.radians(ang))),  # noqa: E731
                      o[1] - s * (u * K.sin(math.radians(ang)) - v * K.cos(math.radians(ang))))
    arms = np.zeros((p.h, p.w), bool)
    pts = [a(13.5 - 1.0, -9.4), a(17.5, -6.6), a(20.2, -2.6), a(20.8, 0), a(20.2, 2.6), a(17.5, 6.6), a(12.5, 9.4)]
    for q, w in zip(pts, pts[1:]):
        arms |= p.cap(q, w, 1.7 * s)
    fl = np.zeros((p.h, p.w), bool)
    for g in (-1, 1):                                     # the palms
        fl |= p.poly([a(9.0, g * 10.4), a(15.2, g * 5.2), a(16.4, g * 10.6)])
    shank = p.cap(a(3, 0), a(20, 0), 1.6 * s)
    stock = p.cap(a(5.2, -6.2), a(5.2, 6.2), 1.4 * s)
    r_ = p.ell(*a(0.4, 0), 2.9 * s, 2.9 * s)
    m = arms | fl | shank | stock | r_
    p.ring(m)
    p.put(m, BRASS_R[4])
    p.put(m & ~R.shift(m, 0, 1), BRASS_R[5])
    p.put(m & ~R.shift(m, 0, -1), BRASS_R[3])
    p.put(m & ~R.shift(m, 1, 0) & ~R.shift(m, 0, -1), BRASS_R[2])
    p.put(p.ell(*a(0.4, 0), 1.2 * s, 1.2 * s), OUT)
    p.put(fl & R.erode(fl), BRASS_R[5])
    for g in (-1, 1):
        p.put(p.ell(*a(5.2, g * 6.4), 1.3 * s, 1.3 * s), GOLD_R[4])
    return a


def _prow(p, o, tilt):
    """The broken bow: strakes, a coral band under the rail, the torn end behind with ribs in the dark."""
    H0 = loc(o, tilt)
    H = lambda u, v: H0(u * 0.74 if u < 0 else u, v)  # noqa: E731
    # the inside, seen through the torn end
    ins = p.poly([H(-27, 31), H(-14, 34), H(-12, 2), H(-24, 3), H(-30, 14)])
    p.ring(ins)
    p.put(ins, OUT)
    for u0, u1 in ((-28.5, -25), (-22.5, -20)):
        p.path([H(u1, 32), H(u0 - 0.5, 20), H(u0 + 1, 10), H(u1 + 2, 3)], 1.2, 1.2, dim(OAK))
    out = [H(-18, 35.2), H(-6, 35.2), H(6, 36.6), H(17, 40), H(19.4, 39), H(18.8, 30), H(16.6, 20), H(11.8, 10), H(3, 2.6), H(-8, 0), H(-20, 0.2),
           H(-26, 2.0), H(-19, 5.4), H(-25, 9.0), H(-18.5, 12.6), H(-26, 16.4), H(-17, 20.4), H(-22.6, 24), H(-15.6, 28), H(-22, 31)]
    m = p.poly(out)
    U, V = p.xf(o[0], o[1], tilt)
    sheer = 35.5 + 0.008 * np.clip(U + 6, 0, 40) ** 2
    d = sheer - V                                         # depth under the rail
    curve = d * (1 - 0.012 * np.clip(U - 2, 0, 20))
    p.ring(m)
    p.tone(m, OAK, 0.78 - 0.017 * d + 0.006 * U, outline=False, th=(0.10, 0.34, 0.66, 0.95))
    p.put(m & (curve > 3) & ((curve - 3) % 5.6 < 0.95), OAK[2])
    st = np.floor((curve - 3) / 5.6)
    butt = (U + 7 * st) % 19
    p.put(m & (curve > 9) & (butt < 0.9), OAK[2])
    lo = m & (curve > 24.5)                               # tarred bottom
    p.tone(lo, T.TAR_R, 0.62 - 0.02 * (d - 24) + 0.008 * U, outline=False)
    p.put(m & (np.abs(curve - 24.5) < 0.6), T.TAR_R[5])
    bd = m & (curve > 4) & (curve < 8.6)                  # the coral band, peeling
    peel = (np.round(K.nsin(U * 0.55 + 0.4) + K.nsin(U * 0.23), 6) > 1.05)
    p.put(bd & ~peel, PAINT[4])
    p.put(bd & ~peel & (curve < 5.6), PAINT[5])
    p.put(bd & ~peel & (U < -8), PAINT[3])
    ra = m & (curve < 3)                                  # the rail
    p.put(ra, OAK[5])
    p.put(ra & (curve < 1.4), OAK[6])
    # the stem post
    stem = [H(18.8, 40), H(18.2, 30), H(15.8, 20), H(11, 10.4), H(3, 3.4), H(-8, 1.0)]
    for a, b in zip(stem, stem[1:]):
        p.put(p.cap(a, b, 1.5), OAK[5])
    for a, b in zip(stem, stem[1:]):
        p.put(R.shift(p.line(a, b), -1, 1), OAK[3])
    for x, y, q in ((-12, 7, 2.0), (-8, 4.6, 1.6), (-3, 7.6, 1.5), (-15.5, 3.6, 1.5)):
        T.barnacle(p, *H(x, y), q)
    return H


def _sprit(p, H, k=1.0):
    """The snapped bowsprit over her head, a rag of rope on it."""
    a, b = H(1, 34), H(40 * k, 56 * k + 34 * (1 - k))
    p.limb(a, b, 2.7, 2.0, OAK)
    d = (b[0] - a[0], b[1] - a[1])
    n = math.hypot(*d) or 1
    u = (d[0] / n, d[1] / n)
    t = p.poly([(b[0] - u[1] * 2, b[1] + u[0] * 2), (b[0] + u[0] * 5 - u[1] * 1.6, b[1] + u[1] * 5 + u[0] * 1.6), (b[0] + u[0] * 1.4, b[1] + u[1] * 1.4),
                (b[0] + u[0] * 3.4 + u[1] * 1.4, b[1] + u[1] * 3.4 - u[0] * 1.4), (b[0] + u[1] * 2, b[1] - u[0] * 2)])
    p.ring(t)
    p.put(t, WOOD5_R[5])
    for q in (0.42, 0.78):
        c = (a[0] + d[0] * q, a[1] + d[1] * q)
        p.put(p.cap((c[0] - u[1] * 2.2, c[1] + u[0] * 2.2), (c[0] + u[1] * 2.2, c[1] - u[0] * 2.2), 1.2), WOOD5_R[5])
    return a, b


def _carved_head(p, o, deg, hot=0.0, mood="calm", sway=0.0):
    a = loc(o, deg)
    U, V = p.xf(o[0], o[1], deg)
    # hair, carved in waves, swept back
    hair = p.blob([a(1, 8.4), a(-5, 8), a(-9, 3), a(-9.5, -3), a(-12.5 - sway, -8), a(-16 - sway, -9.5), a(-14 - sway, -14), a(-8.5, -13.6), a(-3, -9), a(0, -4), a(4, 4)])
    p.form(hair, GOLD_R, -0.02)
    for k in (0.0, 4.2):
        w = np.abs(V - 0.9 * U - 7.5 + k * 2.2 - 1.1 * K.nsin(U * 0.8)) < 0.7
        p.put(hair & w & (U < -3), GOLD_R[3])
    # neck
    p.segment(a(-1.5, -3), a(-2.5, -11), (3.2, 2.9, 3.6), SHELL_R, bias=-0.2)
    # face: a mask with a straight nose and a strong chin
    f = p.blob([a(-4.6, 5.6), a(1.5, 7.2), a(5.6, 4.4), a(6.3, 0.8), a(6.0, -3.6), a(3.6, -7.4), a(0.6, -7.8), a(-3.6, -4.4), a(-5.2, 0.6)])
    p.form(f, SHELL_R, 0.10, radius=5)
    nose = p.poly([a(5.0, 2.2), a(8.0, -1.6), a(5.4, -2.2)])
    p.under(R.dilate(nose), OUT)
    p.put(nose, SHELL_R[5])
    p.put(p.line(a(5.6, -2.4), a(6.8, -2.2)), SHELL_R[3])
    p.put(p.ell(*a(0.4, -2.2), 1.7, 1.3), T.FLESH_R[5])   # a painted cheek
    # peeled patch and the crack that runs down from it
    p.put(p.poly([a(-4.6, 4), a(-1.2, 5), a(-2, 1.6), a(-4.6, 1)]) & f, OAK[5])
    p.put((p.line(a(-2, 1.6), a(-1.2, -2)) | p.line(a(-1.2, -2), a(-2.4, -5))) & f, OAK[3])
    ex, ey = a(3.0, 1.4)
    if mood == "shut":
        p.put(p.line(a(1.4, 0.9), a(4.8, 0.9)), OAK[2])
    else:
        e = p.ell(ex, ey, 2.3, 1.7, math.radians(deg))
        p.put(e, OAK[2])
        c = (L_M, L_C)[hot >= 0.5]
        p.put(p.ell(ex + 0.4, ey, 1.3, 1.1, math.radians(deg)), c)
        if hot >= 1:
            p.put(e, L_C)
            p.put(p.ell(ex + 0.4, ey, 1.2, 1.0), L_W)
    p.put(p.line(a(1.0, 3.8), a(4.6, 3.0 if mood == "wrath" else 4.2)), OAK[2])
    if mood == "wrath":
        p.put(p.ell(*a(4.0, -4.7), 1.7, 1.6), WINE_R[2])
    else:
        p.put(p.line(a(3.0, -4.6), a(5.0, -4.4)), PAINT[4])
        p.put(p.line(a(3.4, -5.4), a(4.6, -5.4)), PAINT[3])
    # the crown: two turns of rope and its loose end
    for k, (v, w) in enumerate(((6.4, 1.5), (9.2, 1.4))):
        q = [a(-7.2 + k * 1.2, v - 1.6), a(-3, v + 0.8), a(2, v + 0.9), a(5.6 - k * 1.3, v - 1.3)]
        rope(p, q, WOOD5_R, w)
    return a


def figurehead(at=(34, 78), tilt=0.0, lean=34.0, nod=-26.0, near=(62, 56), far=(70, 74), anch=-72.0, hot=0.0, mood="calm", bust=0.0, sm=None,
               swirl=None, far_front=False, sway=0.0, splashes=(), bits=(), fold=False, open_hand=False, sprit=1.0, dx=-5, held_behind=False, tag="figurehead"):
    """near / far: her hands. anch: where the anchor in the near hand points, or None. dx: the whole picture
    moved sideways at the end."""
    p = Q(106, 80)                                        # drawn on a wider sheet, then set into the cell
    if sm:
        smear(p, *sm)
    H = loc(at, tilt)
    W = H(12.5, 17)                                       # her waist, where she grows out of the stem
    B = loc(W, lean)
    nk = B(0.5, 17 + bust)
    ha = lean + nod
    ho = (nk[0] + K.sin(math.radians(ha)) * 9, nk[1] - K.cos(math.radians(ha)) * 9)
    if swirl:                                             # the anchor whirled on its chain
        (ax, ay), aa = swirl
        chain(p, near, (ax, ay), 0)
        _anchor(p, (ax, ay), aa, 0.72)
    _sprit(p, H, sprit)

    def arm(s, h, bk, r):
        e = ik(s, h, 11, 11, bk)
        sl, sk = (dim(PAINT), dim(SHELL_R)) if r else (PAINT, SHELL_R)
        p.segment(e, h, (3.0, 3.3, 2.4), sk)
        p.segment(s, e, (3.8, 4.6, 4.4), sl)
        p.put(p.ell(*e, 2.0, 2.0), sl[3])
        return e

    def fist(h, r):
        sk = dim(SHELL_R) if r else SHELL_R
        if open_hand and not r:
            for k in (-24, 0, 24):
                p.path([h, (h[0] + 6 * K.cos(math.radians(k)), h[1] + 6 * K.sin(math.radians(k)))], 1.5, 0.9, sk)
        p.ball(h[0], h[1], 3.6, 3.3, sk)
        p.put(p.line((h[0] + 1, h[1] - 1), (h[0] + 1, h[1] + 1)), sk[3])
    s2, s1 = B(4.6, 12.5 + bust), B(-4.0, 12.5 + bust)
    if not far_front and not fold:
        arm(s2, far, 1 if far[1] > s2[1] - 4 else -1, True)
        fist(far, True)
    _prow(p, at, tilt)
    # carved gown: from the scrollwork at the stem to the bodice
    g = p.blob([B(-6.6, 15 + bust), B(0, 17 + bust), B(6.4, 14.5 + bust), B(9.4, 9.5 + bust), B(6.8, 3.6), B(8.2, -3), B(5, -12), B(-1.6, -17), B(-6, -9), B(-7.4, -2), B(-6.0, 4), B(-7.6, 10)])
    p.form(g, PAINT, 0.05)
    U, V = p.xf(W[0], W[1], lean)
    for q in (-2.4, 2.2):
        p.put(g & (np.abs(U - q + 0.10 * (V + 2)) < 0.6) & (V < 1.5) & (V > -11), PAINT[3])
    pl = p.poly([B(1.0, 0), B(5.2, 1), B(4.4, -5), B(2.2, -6)]) & g             # bare wood where the paint is gone
    p.put(pl, OAK[5])
    p.put(pl & ~R.shift(pl, 0, 1), OAK[4])
    p.put(g & (np.abs(V - 2.6 + 0.02 * U * U) < 1.4), GOLD_R[4])                # girdle
    p.put(g & (np.abs(V - 1.5 + 0.02 * U * U) < 0.5), GOLD_R[3])
    ne = p.poly([B(-3.6, 17 + bust), B(4.2, 16.6 + bust), B(3.6, 11.5 + bust), B(0.6, 9.6 + bust)]) & g
    p.put(ne, SHELL_R[4])
    p.put(ne & (U > 1.5), SHELL_R[5])
    sc = p.ell(*H(13.5, 11), 4.4, 4.4)                    # the scroll she grows from
    p.tone(sc, GOLD_R, p.ball_t(*H(13.5, 11), 4.4, 4.4))
    p.put(p.ell(*H(13.5, 11), 2.2, 2.2) & ~p.ell(*H(14.2, 11.6), 1.2, 1.2), GOLD_R[2])
    if anch is not None and held_behind:
        _anchor(p, near, anch)
    _carved_head(p, ho, ha, hot, mood, sway)
    if far_front:
        arm(s2, far, 1 if far[1] > s2[1] - 4 else -1, True)
        fist(far, True)
    if anch is not None and not held_behind:
        _anchor(p, near, anch)
    if fold:
        p.segment(s1, B(2, 4), (3.8, 4.2, 3.2), PAINT)
        p.segment(B(2, 4), B(7.4, 10), (3.0, 2.8, 2.2), SHELL_R)
        p.ball(*B(8, 10.4), 3.0, 2.8, SHELL_R)
    else:
        arm(s1, near, 1 if near[1] > s1[1] - 4 else -1, False)
        fist(near, False)
    for q in splashes:
        splash(p, *q)
    for x, y, a, n in bits:                               # splinters
        c = (K.cos(math.radians(a)) * n, K.sin(math.radians(a)) * n)
        m = p.poly([(x - c[0], y - c[1]), (x + c[1] * 0.4, y - c[0] * 0.4), (x + c[0], y + c[1]), (x - c[1] * 0.4, y + c[0] * 0.4)])
        p.ring(m)
        p.put(m, WOOD5_R[5])
    c = Q(96, 80)
    c.rgba[:, max(0, dx):] = p.rgba[:, max(0, -dx):max(0, -dx) + 96 - max(0, dx)]
    return c.done(True, tag)


def figurehead_frames():
    F = keyed(figurehead)
    rest = [F(at=(38, 78), tilt=-5, lean=-52 - q, nod=-34 + q, fold=True, anch=None, mood="shut", sprit=0.6, sway=0, tag="fig rest") for q in (0, 0.5, 1, 0.5)]
    idle = [F(lean=34 + b, nod=-26 - b, bust=b * 0.4, sway=s) for b, s in ((0, 0), (1, 0), (2, 1), (1, 1))]
    walk = [F(at=(34 + (0, 1, 2, 2, 1, 0)[i], 78), tilt=(0, 2, 4, 3, 1, 0)[i], lean=34 + (4, 8, 4, 0, -4, 0)[i], nod=-28,
              near=((64, 58), (60, 57), (57, 58), (58, 54), (64, 52), (67, 56))[i], far=((62, 75), (66, 71), (74, 71), (77, 75), (72, 75), (67, 75))[i],
              anch=(-70, -76, -84, -70, -56, -60)[i], sway=(0, 1, 2, 1, 0, 0)[i]) for i in range(6)]
    aw = [F(lean=20, nod=-16, near=(54, 34), far=(66, 74), anch=70),
          F(tilt=-3, lean=6, nod=-4, near=(41, 33), far=(63, 72), anch=130, hot=0.6, mood="wrath", sway=-1),
          F(tilt=-5, lean=-4, nod=8, near=(31, 36), far=(62, 71), anch=158, hot=1, mood="wrath", sway=-2)]
    a = [F(tilt=4, lean=46, nod=-34, near=(68, 47), far=(70, 74), anch=12, hot=1, mood="wrath", sway=3, sm=((50, 52), 43, 40, 130, 14, 0.28)),
         F(tilt=6, lean=56, nod=-44, near=(69, 62), far=(66, 75), anch=-14, hot=1, mood="wrath", sway=3, sm=((50, 52), 43, 34, 80, -28, 0.24), splashes=((86, 74, 0.4, 5, 8),)),
         F(tilt=4, lean=50, nod=-38, near=(68, 63), far=(66, 75), anch=-20, sway=1)]
    bw = [F(tilt=-8, lean=18, nod=-14, near=(42, 28), far=(68, 28), anch=2, dx=-4, held_behind=True, sprit=0.8),
          F(at=(31, 77), tilt=-17, lean=4, nod=0, near=(34, 22), far=(62, 19), anch=4, dx=-1, held_behind=True, hot=0.6, mood="wrath", sprit=0.7),
          F(at=(29, 76), tilt=-24, lean=-6, nod=12, near=(25, 21), far=(53, 16), anch=8, dx=3, held_behind=True, hot=1, mood="wrath", sprit=0.62, sway=-1)]
    b = [F(at=(36, 78), tilt=9, lean=62, nod=-46, near=(66, 60), far=(74, 62), anch=-62, hot=1, mood="wrath", sway=4, splashes=((76, 76, 0.4, 9, 15),), bits=((54, 72, 30, 3), (88, 62, -40, 3))),
         F(at=(36, 78), tilt=10, lean=66, nod=-48, near=(66, 61), far=(74, 63), anch=-60, hot=1, mood="wrath", sway=2, splashes=((76, 73, 0.9, 7, 15),), bits=((50, 66, 60, 3), (90, 54, -70, 3), (82, 50, 20, 3))),
         F(at=(35, 78), tilt=6, lean=54, nod=-40, near=(66, 60), far=(72, 66), anch=-66)]
    cw = [F(lean=22, nod=-16, near=(54, 27), far=(72, 56), anch=None, swirl=((72, 40), -60), sprit=0.8),
          F(tilt=-3, lean=14, nod=-8, near=(49, 19), far=(74, 47), anch=None, swirl=((36, 13), 172), hot=0.6, mood="wrath", sprit=0.7, sm=((52, 18), 36, 9, 10, 170, 0.5)),
          F(tilt=-4, lean=10, nod=-4, near=(46, 17), far=(76, 42), anch=None, swirl=((69, 13), 6), hot=1, mood="wrath", sprit=0.7, sm=((50, 16), 40, 11, 190, 352, 0.5))]
    c_ = [F(at=(35, 78), tilt=5, lean=52, nod=-38, near=(78, 42), far=(64, 74), anch=None, hot=1, mood="wrath", sway=4, open_hand=True, sm=((54, 48), 34, 34, 90, 20, 0.2)),
          F(at=(35, 78), tilt=6, lean=54, nod=-40, near=(78, 47), far=(70, 55), anch=None, hot=1, mood="wrath", sway=2, far_front=True),
          F(at=(38, 77), tilt=10, lean=64, nod=-50, near=(72, 54), far=(82, 51), anch=None, hot=1, mood="wrath", sway=6, far_front=True, splashes=((16, 76, 0.5, 5, 9),)),
          F(at=(38, 77), tilt=11, lean=66, nod=-52, near=(82, 52), far=(74, 55), anch=None, hot=1, mood="wrath", sway=7, far_front=True, splashes=((14, 75, 0.9, 5, 11),))]
    tired = [F(at=(35, 78), tilt=7, lean=80 + q, nod=-10 + q * 2, near=(74, 72), far=(80, 75), anch=-3, mood="shut", sway=-3, far_front=True, bust=-1, tag="fig tired") for q in (0, 1, 2, 1)]
    hurt = [F(tilt=-9, lean=8, nod=-24, near=(66, 40), far=(66, 60), anch=-40, hot=1, mood="wrath", sway=3, bits=((78, 30, 40, 3), (72, 22, -30, 2.4))),
            F(tilt=-4, lean=22, nod=-22, near=(64, 50), far=(67, 68), anch=-60, mood="wrath", sway=1)]
    d0 = F(at=(31, 78), tilt=-14, lean=-2, nod=-26, near=(66, 32), far=(64, 56), anch=-30, hot=1, mood="wrath", sprit=0.8, sway=3, bits=((80, 24, 40, 3), (70, 18, -30, 3), (18, 34, 60, 3)))
    # she goes down as ships do, by the stern, and looks out ahead as long as there is anything of her
    def sinks(p, foam):
        m = p_alpha(p) & p.rect(0, 79, 95, 79)
        p.put(m, OUT)
        xs = np.nonzero(p_alpha(p)[77])[0]
        for k in range(foam):                            # the last of the sea closing round the planks
            x = (xs.min() - 3 + (xs.max() - xs.min() + 6) * k / max(1, foam - 1)) if len(xs) else 48
            c = p.ell(min(91, max(4, x)), 78.0 - (k % 2), 3.6 - 0.8 * (k % 3), 2.0) & p.rect(1, 0, 94, 79)
            p.put(R.dilate(c) & ~c & p.rect(1, 0, 94, 79), T.BRASS_R[4])
            p.put(c, FOAM)
        return p
    ahead = dict(far=(64, 74), anch=None, open_hand=True, mood="calm", sway=2)
    death = told(F, d0, 0.5, sinks(F(at=(32, 80), tilt=-10, lean=20, nod=-12, near=(76, 34), hot=0.4, **ahead), 5), sinks(F(at=(32, 81), tilt=-12, lean=20, nod=-10, near=(76, 33), hot=0.4, **ahead), 6), sinks(F(at=(31, 86), tilt=-18, lean=18, nod=-8, near=(74, 31), **ahead), 7),
                 sinks(F(at=(31, 93), tilt=-24, lean=18, nod=-8, near=(72, 34), **ahead), 8), sinks(F(at=(32, 100), tilt=-28, lean=22, nod=-10, near=(72, 42), **ahead), 8), sinks(F(at=(34, 106), tilt=-30, lean=34, nod=-14, near=(74, 56), **{**ahead, "mood": "shut"}), 7),
                 sinks(F(at=(35, 109), tilt=-30, lean=50, nod=-20, near=(78, 74), **{**ahead, "mood": "shut"}), 6), sinks(F(at=(35, 110), tilt=-30, lean=56, nod=-20, near=(79, 76), **{**ahead, "mood": "shut", "sway": 0}), 3), sinks(F(at=(35, 110), tilt=-30, lean=56, nod=-20, near=(79, 76), **{**ahead, "mood": "shut", "sway": 0}), 0))
    return enliven(F, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c_),
            ("tired", tired), ("hurt", hurt), ("death", death)], 44, dict(lean=18.0, nod=-14.0, near=(54, 56), far=(44, 62)),
                   (dict(lean=40.0, nod=-34.0, sway=1.0),
                    dict(lean=44.0, nod=-40.0, sway=2.0, far=(72, 66)),
                    dict(lean=43.0, nod=-30.0, sway=-1.0, far=(73, 64)),
                    dict(lean=30.0, nod=-12.0, sway=-1.0)), whole=())


def figurehead_splinter_fx():
    """Broken planking that heaves along the floor, its points forward."""
    out = []
    pl = ((4, 20, 8, 3.0), (9, 34, 12, 3.4), (14, 48, 15, 3.4), (17.5, 70, 11, 3.0))
    for f in range(4):
        p = Q(24, 16)
        for k, (x, a, n, w) in enumerate(pl):
            h = n + (0, 1.6, 0, -1.6)[(f + k) % 4]
            u = (K.cos(math.radians(90 - a * 0.7)), -K.sin(math.radians(90 - a * 0.7)))
            o = (x, 17.0)
            q = [(o[0] - w * 0.6, o[1]), (o[0] + u[0] * h * 0.8 - w * 0.5, o[1] + u[1] * h * 0.8), (o[0] + u[0] * h * 1.02 + 0.6, o[1] + u[1] * h * 1.02),
                 (o[0] + u[0] * h * 0.66 + w * 0.6, o[1] + u[1] * h * 0.66), (o[0] + w * 0.7, o[1])]
            m = p.poly(q)
            p.ring(m)
            p.put(m, OAK[5])
            p.put(m & ~R.shift(m, 1, 0), OAK[4])
            p.put(m & ~R.shift(m, 0, 1), WOOD5_R[6])
            if k == 2:
                p.put(m & (np.abs(R.grid(24, 16)[1] - 9) < 1.3), PAINT[4])
        for k in range(3):
            x, y = 3 + (k * 7 + f * 4) % 19, 1 + (k * 2 + f) % 4
            p.under(p.rect(x, y, x + 1, y), WOOD5_R[5])
        p.rgba[0] = 0
        p.tidy()
        out.append(p.rgba)
    return [("roll", out)]


def figurehead_anchor_fx():
    """The thrown anchor: flying flukes first, then stuck in the floor. The chain goes to its ring."""
    fly, stuck = Q(24, 24), Q(24, 24)
    _anchor(fly, (3.4, 12), 0, 0.88)
    _anchor(stuck, (5.0, 4.6), -52, 0.95)
    X, Y = R.grid(24, 24)
    stuck.rgba[Y > 20.4 - 1.2 * K.nsin(X * 0.5)] = 0
    for x, y, r in ((9, 21.4, 1.9), (13, 20.6, 2.3), (18, 21.2, 2.3), (22, 22, 1.2), (5.4, 22, 1.2)):
        stuck.ball(x, y, r, r, WINE_R)
    for q in (fly, stuck):
        q.tidy()
    return [("fly", [fly]), ("stuck", [stuck])]


ENEMIES = {"saltwidow": rows(widow_frames), "figurehead": rows(figurehead_frames), "sluicejaw": rows(sluicejaw_frames), "divernought": rows(diver_frames)}
ENEMY_FX = {"saltwidow_tear": rows(widow_tear_fx), "saltwidow_statue": rows(widow_statue_fx),
            "figurehead_splinter": K.framed(rows(figurehead_splinter_fx), "lr"), "figurehead_anchor": K.framed(rows(figurehead_anchor_fx), "lrb"),
            "sluicejaw_jet": K.framed(rows(sluice_jet_fx), "r"),
            "divernought_silt": K.framed(rows(diver_silt_fx), "lr"),
            "divernought_bubble": rows(diver_bubble_fx)}
ENEMY_GLOW = dict.fromkeys(ENEMIES, T.glow_overlay)
