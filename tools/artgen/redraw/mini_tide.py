"""The mini-bosses of the Slackwater: the Salt Widow, Sluicejaw, the Figurehead and Diver Nought, with
their effect sheets (docs/MINIBOSSES.md). Facing right, feet on the anchor row."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from . import tide_foes as T
from .mini_tide_kit import (CANVAS, LEAD, MOURN, OAK, OUT, PAINT, SALT, WEED, chain, eye, fade, fall, loc, quad, rope, rows,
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


def _helmet(p, o, deg, lit, look=(0.0, 0.0), hot=0.0, door=0.0, hollow=False):
    """The round brass helmet. lit 0..1; door > 0: the front glass hangs open on its hinge."""
    a = loc(o, deg)
    if hollow:                                            # seen from below: nobody in there
        p.form(p.ell(*o, 11, 10.5), GOLD_R)
        p.put(p.ell(*a(1, -6), 8, 4.4), OUT)
        return a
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


def diver_frames():
    D = diver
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
    d1 = D(hip=(33, 68), lean=10, nod=16, hel=(4, 0), feet=((22, 0, 0), (44, 0, 0)), grip=(56, 60), ang=66, front=28, back=16, f=2, lit=0.7, sag=2)
    d2 = D(hip=(33, 72), lean=22, nod=30, hel=(9, 3), feet=((20, 0, 0), (45, 0, 0)), grip=(58, 73), ang=20, front=20, back=20, f=2, lit=0.5, sag=3)
    last = D(hip=(33, 72), lean=22, nod=34, feet=((20, 0, 0), (45, 0, 0)), grip=(56, 73), ang=8, front=19, back=20, f=2, sag=3, head=False)
    seeds = ((20, 74, -3, 0, 0), (45, 75, 0, 0, 0), (32, 64, -2, 12, 0), (30, 56, -5, 26, 2), (56, 73, 2, 0, 0), (24, 48, -8, 40, 0))
    death = [d0, d1, d2] + fall(last, seeds, "diver")
    for q, (x, y, turn, li, w) in zip(death[3:], ((52, 58, 62, 0.8, None), (59, 65, 128, 0, (59, 38)), (64, 67.4, 176, 0, (62, 22)))):
        _helmet(q, (x, y), turn, li)                        # the helmet rolls out of the heap and stays on its crown
        if w:
            T.soul(q, *w)
        q.done(True, "diver.helmet")
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw),
            ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)]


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
    S = sluicejaw
    rest = []
    for i in range(4):
        p = Q(96, 64)
        _gates_in_mud(p, (0, 0, 1, 1)[i], i == 2)
        rest.append(p.done(True, "sluicejaw rest"))
    idle = [S(at=(48, 44 + b), eyes=((43, 19 + e), (56, 17 + b * 1.2)), turn=t, claw=((73, 50 + b), 20 + 3 * b, 0.2 + 0.15 * b), breath=b)
            for b, e, t in ((0, 0, 0), (0.6, 0, 0), (1.2, 1, 6), (0.6, 1, 3))]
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
    d1 = S(at=(48, 49), tilt=5, op=78, droop=(-16, 12), claw=((74, 57), -10, 0.5), cog=(17, 55), eyes=((38, 29), (66, 30)), look=0, squat=3, glow=0.5)
    d2 = S(at=(48, 53), tilt=2, op=70, droop=(-24, 26), claw=((74, 59), -14, 0.2), cog=(17, 56), eyes=((34, 40), (66, 42)), dead=True, squat=4, tag="sluicejaw d2")
    seeds = ((14, 57, -1, 0, 0), (78, 58, 1, 0, 0), (32, 46, -5, -30, 0), (64, 46, 6, 34, 0), (48, 52, 0, 0, 0))
    death = [d0, d1, d2] + fall(d2, seeds, "sluicejaw", steps=(0.3,))
    for k, t in enumerate((0.4, 1.0)):                    # the leaves lie over what is left of it, the claw and the winch beside them
        p = Q(96, 64)
        _winch(p, (13, 53 + t), -30 - 25 * t)
        _gates_in_mud(p, 2, False, 0.5, t, False)
        T.claw_shape(p, (72, 58), -8, 7.6, 0.7 - 0.4 * t)
        death.append(p.done(True, "sluicejaw heap", ((48, 30), (48, 14))[k], dark=False))
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c_),
            ("tired", tired), ("bare", bare), ("hurt", hurt), ("death", death)]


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


ENEMIES = {"sluicejaw": rows(sluicejaw_frames), "divernought": rows(diver_frames)}
ENEMY_FX = {"sluicejaw_jet": rows(sluice_jet_fx),
            "divernought_silt": rows(diver_silt_fx),
            "divernought_bubble": rows(diver_bubble_fx)}
ENEMY_GLOW = dict.fromkeys(ENEMIES, T.glow_overlay)
