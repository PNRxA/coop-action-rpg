"""The mini-bosses of the Cinderworks: Foreman Grist, the Slagwife, Wheeze, the Strongbox and Old Gantry
(docs/MINIBOSSES.md). Each is one painter with a pose; facing right, feet on the sheet's anchor row."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .foe_kit import enliven, keyed, told
from . import pixels
from .mini_foundry_kit import (ASH, BEAT, BONE, BRASS, CLAY, CLOTH, COAL, E, HIDE, INK, IRON, SOOT, F, dim, fall_apart, ik, local,
                               pol, rows)

FL = 63


# --- Foreman Grist (80x64, box 30x42 at x 34) ----------------------------------------------------
def shovel(p, at, deg, load=0.0, heat=1.0, r=IRON):
    """The blade that is his hand: at = the wrist, deg = where it points (0 = right, 90 = down)."""
    q = local(at, deg)
    m = p.poly(q((-1, -2.2), (3, -2.6), (5, -7.0), (8, -8.4), (15, -7.8), (18.5, -5.2), (19.5, 0), (18.5, 5.2), (15, 7.8), (8, 8.4), (5, 7.0),
                 (3, 2.6), (-1, 2.2)))
    p.ring(m, r[1])
    p.put(m, r[4])
    U, V = p.xf(at[0], at[1], deg)
    up = -K.cos(math.radians(deg)) * 1.0
    side = V if up < 0 else -V
    p.put(m & (side > 4.2), r[5])
    p.put(m & (side < -3.6), r[3])
    p.put(m & (np.abs(V) < 1.1) & (U < 13), r[3])
    p.put(m & (U > 16.8), r[6])                                      # worn bright at the edge
    p.put(m & (np.abs(V) < 3.4) & (U < 4.5), BRASS[4])
    p.put(m & (np.abs(V) < 3.4) & (U < 4.5) & (side > 1), BRASS[5])
    if load:
        for u, v, s in ((8, -1, 4.2), (13.5, 1, 4.0), (11, -4, 3.4)):
            c = q((u, v - 2.0))[0]
            c = (c[0], c[1] - 1.5)
            l = p.ell(c[0], c[1], s * load, s * 0.85 * load)
            p.plate(l, COAL, 3, 2, 1)
            if heat:
                p.put(p.rect(c[0] - 1, c[1], c[0] + 1, c[1]) & l, E[4 if heat > 1 else 3])
    return m


def boot(p, x, y, r=IRON, toe=0.0, near=True):
    q = local((x, y), toe)
    m = p.poly(q((-5, 0), (-5, -4.6), (-3.6, -6), (2.2, -6), (5.6, -3.8), (6.8, -1.6), (6.8, 0)))
    r = r if near else dim(r)
    p.plate(m, r, 4, 1, 1)
    p.put(m & p.poly(q((3.0, 1), (3.0, -5.6), (8, -4), (8, 1))), BRASS[4 if near else 3])
    p.put(m & p.poly(q((-9, 1), (-9, -1.2), (9, -1.2), (9, 1))), r[2])


def grist(x=34, drop=0.0, lean=0.0, feet=((-7.5, 0), (8.5, 0)), sh=(20, 46), sdeg=78, fist=(-17, 38), head=(0, 0, 0), needle=-60, dial=1,
          heat=1.0, fat=0.0, hat=(0, 0, 0), puff=(), load=0.0, sit=False, f=0, tag="", back=False, hot_whistle=False):
    """sh: the shovel's wrist, fist: the other hand, both from (x, floor), y up; sdeg: where the blade points.
    needle: degrees from straight up; dial: 0 dead, 1 lit, 2 blazing; puff: (x, y, r) of steam, sheet pixels."""
    p = F(80, 64)
    for a in puff:
        if len(a) > 3:
            p.steam(*a[:3], soft=True)
    def arm(s, e, w, r0, r):
        p.limb(s, e, r0, r0 - 0.4, r)
        p.limb(e, w, r0 - 0.4, r0 - 0.6, r)
        p.ball(e[0], e[1], 3.3, 3.3, BRASS, th=(0.2, 0.42, 0.72, 2))

    hip = (x, FL - 11 + drop)
    q = local(hip, lean)
    B = lambda u, v: q((u, -v))[0]                                   # noqa: E731  body frame, v up
    # the seat he sleeps on
    if sit:
        m = p.poly([(x - 25, FL), (x - 17, FL - 13), (x + 11, FL - 13), (x + 17, FL)])
        p.plate(m, SOOT, 4, 1, 1)
        for u in (-11, -3, 5):
            p.put(p.line((x + u, FL - 11), (x + u * 1.4 - 1, FL)) & m, SOOT[2])
        p.put(m & p.rect(0, FL - 13, 80, FL - 11), IRON[4])
        p.put(m & p.rect(0, FL - 13, 80, FL - 13), IRON[5])
        w = p.ell(x - 22, FL - 9, 5.4, 5.4)
        p.plate(w, IRON, 3, 1, 1)
        p.put(p.ell(x - 22, FL - 9, 3.2, 3.2), SOOT[1])
        p.put(p.line((x - 25, FL - 9), (x - 20, FL - 9)) | p.line((x - 22.5, FL - 12), (x - 22.5, FL - 7)), IRON[4])
        p.put(p.ell(x - 22, FL - 9, 1.2, 1.2), BRASS[5])
    # legs: a stub of pipe and a boot
    for i in (1, 0):
        fx, fy = feet[i]
        ft = (x + fx, FL - fy)
        a = B(-6.0 if i == 0 else 6.0, 1)
        kn = ik(a, (ft[0] - 0.5, ft[1] - 5), 7, 7, -1)
        r = IRON if i == 0 else dim(IRON)
        p.limb(a, kn, 4.6, 4.2, r)
        p.limb(kn, (ft[0] - 0.5, ft[1] - 5), 4.2, 3.6, r)
        boot(p, ft[0], ft[1], IRON, 0, i == 0)
    # the shoulder and upper arm of the shovel, behind the chest
    s1 = B(13 + fat * 2, 17)
    wr = (x + sh[0], FL - sh[1])
    el = ik(s1, wr, 9.5, 9.5, 1 if sdeg > -60 else -1)
    if back:
        arm(s1, el, wr, 3.2, dim(IRON))
        shovel(p, wr, sdeg, load, heat)
    # the boiler
    U, V = p.xf(hip[0], hip[1], lean)
    prof = np.interp(V, [-3, 0, 4, 11, 18, 22.5, 25.5], [8, 11.5, 13.6 + fat, 15 + fat * 2.4, 14.2 + fat * 1.6, 11, 6])
    m = (V >= -3) & (V <= 25.5) & (np.abs(U) <= prof)
    n = U / np.maximum(prof, 1)
    p.tone(m, IRON, 0.58 + 0.42 * n - 0.62 * np.clip(n - 0.62, 0, 1) * 2 + (V - 12) * 0.012, th=(0.26, 0.50, 0.80, 2))
    for v in (3.0, 18.4):                                            # brass hoops
        b = m & (np.abs(V - v + n * n * 1.4) < 1.3)
        p.put(b, BRASS[4])
        p.put(b & (n > 0.0) & (n < 0.72), BRASS[5])
        p.put(b & (n < -0.55), BRASS[3])
        lo = R.shift(b, 0, 1) & m & ~b
        p.put(lo, IRON[2])
        p.rivets([B(u, v - u * u / 225 * 1.4 + 0.5) for u in (-10, -3, 4, 11)], BRASS)
    # the fire door in his belly
    g = p.poly([B(*a) for a in ((-4.4, 6), (-4.4, 12.6), (-2.4, 14.8), (6.4, 14.8), (8.4, 12.6), (8.4, 6))])
    p.put(R.dilate(g, diag=True) & m, IRON[1])
    p.fire(g, heat, f)
    if heat < 0.3:
        p.put(g, SOOT[1])
        p.put(g & p.poly([B(*a) for a in ((-6, 5), (-6, 7.6), (10, 7.6), (10, 5))]), E[2])
    for u in (-1.4, 2.0, 5.4):
        p.put(p.line(B(u, 14.5), B(u, 6)) & g, IRON[1])
    rim = R.dilate(R.dilate(g)) & ~R.dilate(g) & m
    p.put(rim & (V > 11), IRON[5])
    p.put(rim & (V <= 11), IRON[2])
    # the head: a gauge under a steam whistle
    hx_, hy_, hd = head
    c = B(1.5 + hx_, 27.0 + hy_ + fat)
    hq = local(c, lean + hd)
    hv = hat[1]
    wq = local((c[0] + hat[0], c[1] - hv), lean + hd + hat[2])
    neck = p.poly(q((-6, -21), (-4, -26), (7, -26), (9, -21)))
    p.plate(neck, IRON, 3, 1, 0)
    # whistle: a stem, a bell with its mouth, a domed cap, a pull chain ring
    st = p.poly(wq((-2, -5), (-2, -9.4), (2.6, -9.4), (2.6, -5)))
    p.plate(st, BRASS, 3, 0, 0)
    if True:
        bell = p.poly(wq((-4.6, -8.0), (-4.6, -17.2), (-2.8, -19.4), (3.4, -19.4), (5.2, -17.2), (5.2, -8.0)))
        p.ring(bell, BRASS[1])
        WU, WV = p.xf(c[0] + hat[0], c[1] - hv, lean + hd + hat[2])
        p.tone(bell, BRASS, 0.56 + 0.42 * WU / 5 - np.where(WU > 3.6, 0.4, 0), th=(0.25, 0.5, 0.82, 2), outline=False)
        mouth = bell & (WV > 10.4) & (WV < 13.0) & (WU > -2.8)
        p.put(mouth, E[5] if hot_whistle else INK)
        p.put(bell & (WV >= 13.0) & (WV < 14.2) & (WU > -2.8), BRASS[6])
        p.put(bell & (WV < 9.2), BRASS[3])
        knob = p.poly(wq((-1.2, -19), (-1.2, -21.4), (1.8, -21.4), (1.8, -19)))
        p.plate(knob, BRASS, 5, 0, 0)
    face = p.ell(c[0], c[1], 7.4, 7.4)
    p.ring(face, BRASS[1])
    p.tone(face, BRASS, p.ball_t(c[0], c[1], 7.4, 7.4), outline=False, th=(0.2, 0.42, 0.72, 2))
    glass = p.ell(c[0], c[1], 5.4, 5.4)
    cols = {0: (ASH[3], ASH[2]), 1: (BONE[4], BONE[3]), 2: (E[6], E[5])}[dial]
    p.put(glass, cols[0])
    p.put(glass & ~p.ell(c[0] + 1.2, c[1] + 1.4, 5.0, 5.0), cols[1])             # the rim's shadow on the dial
    zone = glass & ~p.ell(c[0], c[1], 3.7, 3.7)
    X, Y = R.grid(80, 64)
    p.put(zone & (X > c[0] + 1) & (Y < c[1] + 1), E[3])
    p.put(zone & (X < c[0] - 2.6) & (Y > c[1] - 0.6) & (Y < c[1] + 1.4), BONE[2])
    a = pol(c, 90 - needle - (lean + hd), 4.4)
    b = pol(c, 270 - needle - (lean + hd), 1.6)
    p.put(p.line((c[0] - 0.5, c[1] - 0.5), (a[0] - 0.5, a[1] - 0.5)) & glass, INK)
    p.put(p.ell(c[0], c[1], 1.5, 1.5), INK)
    p.put(p.line((c[0] - 0.5, c[1] - 0.5), (b[0] - 0.5, b[1] - 0.5)) & glass, INK)
    brow = face & ~glass & (Y < c[1] - 3)
    p.put(brow & (X > c[0] - 4), BRASS[5])
    # both arms in front
    s0 = B(-13.5 - fat * 2, 16.5)
    fh = (x + fist[0], FL - fist[1])
    if not back:
        arm(s1, el, wr, 3.2, IRON)
        shovel(p, wr, sdeg, load, heat)
    p.ball(s1[0], s1[1], 5.4, 5.2, IRON, th=(0.2, 0.42, 0.72, 2))
    e0 = ik(s0, fh, 8.5, 8.5, 1)
    arm(s0, e0, fh, 3.4, IRON)
    p.ball(s0[0], s0[1], 6.6, 6.2, IRON, th=(0.2, 0.42, 0.74, 0.97))
    p.rivets([(s0[0], s0[1] - 1)], BRASS)
    fm = p.blob([(fh[0] - 4.4, fh[1] - 2), (fh[0] - 2, fh[1] - 4.2), (fh[0] + 3, fh[1] - 4), (fh[0] + 5, fh[1] - 1), (fh[0] + 4.4, fh[1] + 3.6),
                 (fh[0] - 2.6, fh[1] + 4)])
    p.plate(fm, IRON, 4, 1, 1)
    for u in (0, 2):
        p.put(p.rect(fh[0] - 1 + u * 1.5, fh[1], fh[0] - 1 + u * 1.5, fh[1] + 3) & fm, IRON[2])
    for a in puff:
        if len(a) == 3:
            p.steam(*a)
    return p.done(True, tag)


def grist_frames():
    G = keyed(grist)
    rest = [G(sit=True, drop=-3, lean=3, feet=((-3, 0), (15, 0)), sh=(27, 28), sdeg=88, fist=(4, 21 + BEAT[f] * 0.5), head=(1.5, -2.5 - BEAT[f] * 0.6, 14),
              needle=-128, dial=0, heat=0.25, f=f, puff=((46 + f, 13 - f * 2, 1.6 + f * 0.3),) if f else (), tag="grist.rest") for f in range(4)]
    idle = [G(drop=BEAT[f] * 1.0, sh=(24, 20.5), sdeg=88, fist=(-18.5, 15 - BEAT[f]), head=(0, -BEAT[(f + 3) % 4] * 0.6, 0),
              needle=(-50, -40, -44, -56)[f], f=f, tag="grist.idle") for f in range(4)]
    walk = []
    for f in range(6):
        a, b = K.sin(f * math.pi / 3), K.cos(f * math.pi / 3)
        walk.append(G(drop=abs(a) * 1.6 - 0.6, lean=4, feet=((-7 + 4 * b, max(0, -a) * 4), (8 - 4 * b, max(0, a) * 4)), sh=(24 + 1.6 * b, 24 + abs(a)), sdeg=78 + 8 * b,
                      fist=(-17 - 5 * b, 15 + abs(b)), head=(0.4, -abs(b) * 0.6, 0), needle=-46 + 10 * a, f=f % 4, tag="grist.walk"))
    aw = [G(drop=1, lean=-5, feet=((-9, 0), (9, 0)), sh=(22, 40), sdeg=-82, fist=(-17, 16), needle=-10, f=0, tag="grist.aw"),
          G(drop=2, lean=-11, feet=((-10, 0), (10, 0)), sh=(4, 47), sdeg=-150, back=True, fist=(-10, 22), needle=20, heat=1.3, f=1, tag="grist.aw"),
          G(drop=2.6, lean=-14, feet=((-10, 0), (11, 0)), sh=(-6, 44), sdeg=-178, back=True, fist=(-4, 23), needle=44, dial=2, heat=1.7, f=2, tag="grist.aw")]
    a = [G(x=35, drop=2.5, lean=15, feet=((-15, 0), (12, 0)), sh=(24, 27), sdeg=-14, fist=(-23, 27), needle=62, dial=2, heat=1.7, f=0, tag="grist.a"),
         G(x=35, drop=4.0, lean=18, feet=((-15, 0), (12, 0)), sh=(24, 15), sdeg=14, fist=(-24, 31), needle=50, dial=2, heat=1.5, f=1, tag="grist.a"),
         G(x=35, drop=3.0, lean=11, feet=((-13, 0), (11, 0)), sh=(23, 16), sdeg=34, fist=(-21, 25), needle=20, heat=1.1, f=2, tag="grist.a")]
    bw = [G(drop=3, lean=8, feet=((-9, 0), (9, 0)), sh=(23, 14), sdeg=30, fist=(-16, 15), load=0.6, needle=-20, f=0, tag="grist.bw"),
          G(drop=5, lean=13, feet=((-11, 0), (10, 0)), sh=(22, 11), sdeg=2, fist=(6, 13), load=0.9, needle=10, heat=1.3, f=1, tag="grist.bw"),
          G(drop=6, lean=16, feet=((-12, 0), (11, 0)), sh=(21, 9), sdeg=-4, fist=(9, 11), load=1.0, needle=40, dial=2, heat=1.7, f=2, tag="grist.bw")]
    b = [G(drop=0, lean=-7, feet=((-9, 0), (9, 0)), sh=(22, 38), sdeg=-60, fist=(14, 33), needle=30, dial=2, heat=1.6, f=0, tag="grist.b"),
         G(drop=-1, lean=-10, feet=((-9, 0), (9, 0)), sh=(21, 41), sdeg=-80, fist=(9, 35), needle=20, heat=1.3, f=1, tag="grist.b"),
         G(drop=0.5, lean=-4, feet=((-8, 0), (9, 0)), sh=(22, 36), sdeg=-50, fist=(-12, 26), needle=-10, f=2, tag="grist.b")]
    cw = [G(drop=2, lean=0, feet=((-10, 0), (10, 0)), sh=(12, 14), sdeg=100, fist=(-5, 14), needle=40, dial=1, heat=1.4, fat=0.6, f=0, puff=((48, 14, 2.6), (24, 14, 2)), tag="grist.cw"),
          G(drop=3, lean=0, feet=((-11, 0), (11, 0)), sh=(8, 15), sdeg=160, fist=(-8, 22), needle=62, dial=2, heat=1.8, fat=1.3, f=1, hot_whistle=True,
            puff=((50, 13, 3.4), (22, 12, 3), (55, 8, 2.2)), tag="grist.cw"),
          G(drop=3.6, lean=0, feet=((-12, 0), (12, 0)), sh=(8, 16), sdeg=166, fist=(-7, 23), needle=84, dial=2, heat=2.0, fat=2.0, head=(0, 1, 0), f=2, hot_whistle=True,
            puff=((51, 12, 4), (20, 11, 3.6), (57, 6, 3), (13, 6, 2.4)), tag="grist.cw")]
    c = [G(drop=4, lean=0, feet=((-12, 0), (12, 0)), sh=(25, 36), sdeg=-34, fist=(-26, 37), needle=90, dial=2, heat=2.0, fat=1.0, hat=(0, 3, 0), head=(0, 1, 0), f=0, hot_whistle=True,
           puff=((13, 45, 6), (7, 51, 5), (13, 55, 6), (64, 44, 6), (71, 49, 6), (64, 55, 6), (26, 10, 4, 1), (20, 7, 4, 1), (43, 10, 4, 1), (49, 7, 4, 1)), tag="grist.c"),
         G(drop=4, lean=0, feet=((-12, 0), (12, 0)), sh=(25, 32), sdeg=-14, fist=(-26, 32), needle=60, dial=2, heat=1.6, fat=0.0, hat=(0, 3, 6), head=(0, 1, 0), f=1, hot_whistle=True,
           puff=((7, 47, 5), (5, 56, 4), (74, 47, 4), (73, 56, 5), (18, 9, 4, 1), (12, 6, 3, 1), (55, 9, 4, 1), (61, 6, 3, 1)), tag="grist.c"),
         G(drop=2, lean=3, feet=((-10, 0), (10, 0)), sh=(26, 26), sdeg=30, fist=(-23, 26), needle=0, dial=1, heat=0.8, hat=(0, 2, 4), f=2, puff=((6, 40, 3), (73, 36, 3), (56, 6, 2.6, 1)), tag="grist.c"),
         G(drop=4, lean=7, feet=((-10, 0), (10, 0)), sh=(24, 20), sdeg=58, fist=(-17, 18), needle=-70, dial=1, heat=0.5, head=(0, -1, 6), f=3, puff=((48, 5, 2),), tag="grist.c")]
    tired = [G(drop=10, lean=12 + BEAT[f] * 1.5, feet=((-2, 0), (18, 0)), sh=(24, 14), sdeg=30, fist=(-17, 5 + BEAT[f]), head=(2, -1.5 - BEAT[f] * 0.8, 20), needle=-134 + BEAT[f] * 4, dial=0,
               heat=0.0, hat=(1, 0, 10), f=f, puff=((51 + f, 24 - f * 3, 1.4 + 0.5 * f),), tag="grist.tired") for f in range(4)]
    hurt = [G(drop=1, lean=-14, feet=((-9, 0), (8, 0)), sh=(20, 33), sdeg=20, fist=(-24, 31), head=(-1, 0, -14), needle=80, hat=(-1, 2, -10), heat=0.7, tag="grist.hurt"),
            G(drop=1.5, lean=-8, feet=((-9, 0), (8, 0)), sh=(22, 29), sdeg=52, fist=(-21, 25), head=(0, 0, -6), needle=20, heat=0.8, tag="grist.hurt")]
    # the pressure goes: one last whistle with all there is, then the needle sinks to nothing and he sits down
    sits = dict(feet=((-11, 0), (17, 0)), sh=(24, 13), sdeg=30)
    blow = dict(drop=1.6, lean=-5, feet=((-10, 0), (10, 0)), sh=(21, 40), sdeg=62, fist=(-23, 30), head=(0, 0.5, -3), dial=2, hot_whistle=True)
    death = told(G, G(drop=-1, lean=-17, feet=((-10, 0), (9, 2)), sh=(23, 38), sdeg=-20, fist=(-25, 38), head=(-1, 1, -16), needle=95, dial=2, hat=(-2, 4, -14), heat=1.8),
                 G(**blow, needle=100, heat=2.0, fat=1.6, hat=(0, 2, 0), puff=((45, 8, 3.0), (51, 6, 2.2))), G(**blow, needle=108, heat=2.0, fat=2.2, hat=(0, 3, 2), puff=((46, 8, 3.6), (53, 6, 3.0), (60, 9, 2.2))),
                 G(**blow, needle=70, heat=1.6, fat=0.8, puff=((49, 8, 3.2), (57, 6, 3.2), (65, 9, 2.4))),
                 G(drop=3, lean=2, feet=((-10, 0), (11, 0)), sh=(23, 24), sdeg=44, fist=(-20, 20), head=(0, 0, 4), needle=20, heat=1.1, puff=((54, 9, 2.6), (63, 7, 2.4))),
                 G(drop=7, lean=6, feet=((-10, 0), (14, 0)), sh=(24, 16), sdeg=34, fist=(-18, 12), head=(1, 0, 9), needle=-40, heat=0.7, hat=(0, 0, 4), puff=((56, 12, 1.8),)),
                 G(**sits, drop=11, lean=4, fist=(-18, 5), head=(1, -0.5, 12), needle=-90, heat=0.4, hat=(0, 0, 8)), G(**sits, drop=10.4, lean=5, fist=(-18, 5), head=(1, -1, 16), needle=-118, heat=0.2, hat=(1, 0, 10)),
                 G(**sits, drop=11, lean=7, fist=(-18, 4), head=(2, -2, 24), needle=-134, heat=0.0, dial=0, hat=(1, -1, 16), puff=((62, 16, 1.6),)), G(**sits, drop=11, lean=8, fist=(-18, 4), head=(2, -2.5, 28), needle=-134, heat=0.0, dial=0, hat=(1, -1, 20), puff=((64, 10, 1.2),)),
                 G(**sits, drop=11, lean=8, fist=(-18, 4), head=(2, -2.5, 28), needle=-134, heat=0.0, dial=0, hat=(1, -1, 20)))
    return dict(enliven(G, dict(rest=rest, idle=idle, walk=walk, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death), 34, dict(sh=(11, 21), sdeg=88, fist=(-11, 15), head=(-2, 0, 0), feet=((-5, 0), (5, 1.5))),
                   (dict(fist=(-8, 32), head=(1, 1, 6), needle=-30),
                    dict(fist=(-4, 36), head=(1, 1, 8), needle=-10),
                    dict(fist=(-6, 34), head=(1, 2, 8), needle=-80),
                    dict(head=(0, -1, -6), hat=(0, 2.4, 0), puff=((36, 4, 2.2),), needle=-60)), whole=()))


# --- the Slagwife (80x64, box 32x44 at x 36) -----------------------------------------------------
SLAG = dict(zip(range(1, 7), K.ramp("1c1626", "30283a", "4b404e", "6d5e64", "94847c", "c0b096")))
SEAM = {0: (E[1], E[1]), 1: (E[3], E[4]), 2: (E[4], E[5])}       # the cracks: out, glowing, white-hot


def ladle(p, grip, deg, fwd, back, tilt=0.0, load=1.0, heat=1, stream=None, f=0):
    """A long iron ladle through `grip`, pointing `deg` (0 = right, 90 = down). The bowl hangs level unless `tilt`ed
    (clockwise). `load`: how full; `stream`: floor y the slag runs down to."""
    b, e = K.polar(*grip, fwd, deg), K.polar(*grip, back, deg + 180)
    p.limb(e, b, 1.3, 1.3, IRON)
    p.ball(e[0], e[1], 2.3, 2.3, BRASS)
    q = local(b, tilt)
    hot = {0: (CLAY[3], CLAY[4]), 1: (E[4], E[5]), 2: (E[5], E[6])}[heat]
    if load > 0:
        d = p.blob(q((-6, 1), (-5, -1.6 - 1.6 * load), (0, -2.4 - 2.4 * load), (5, -1.4 - 1.6 * load), (6.4, 1)))
        p.ring(d, E[1])
        p.put(d, hot[0])
        p.put(d & R.shift(d, 0, 1) & ~p.ell(b[0] - 1.6, b[1] + 1.4, 6.5, 3.4 + load), hot[1])
    m = p.poly(q((-8.4, -0.6), (9.4, -0.6), (8.0, 2.0), (6.6, 5.4), (3.4, 8.2), (-2.4, 8.2), (-5.8, 5.4), (-7.2, 2.0)))
    p.ring(m, IRON[1])
    U, V = p.xf(b[0], b[1], tilt)
    p.put(m, IRON[3])
    p.put(m & (U > 1.4) & (U < 6), IRON[4])
    p.put(m & (V < -6), IRON[2])
    p.put(m & (V > -1.0), IRON[5])
    p.put(m & (V > -1.0) & (U > 4), IRON[6])
    if stream is not None:
        l = q((9.0, -1.4))[0]
        w = (1.6, 1.2, 1.6, 2.0)[f % 4]
        r = p.poly([(l[0] - 2.4, l[1] - 1), (l[0] + 1.6, l[1]), (l[0] + w + 0.6, l[1] + 5), (l[0] + w, stream), (l[0] - w, stream), (l[0] - w * 0.6, l[1] + 5)])
        p.ring(r, E[2])
        p.put(r, hot[0])
        X = R.grid(p.w, p.h)[0]
        p.put(r & (np.abs(X - l[0] - 0.4) < 1.0), hot[1])
        for dx, dy in ((-4, -2), (4, -3), (6, 0)):
            p.put(p.rect(l[0] + dx, stream - 2 + dy - f % 2, l[0] + dx + 1, stream - 1 + dy - f % 2), hot[0])
    return b


SKIRT = ((-23, 0), (-23.4, -3), (-20.6, -8), (-18.2, -11), (-18.4, -14), (-15.4, -18), (-12.6, -23), (-9, -26), (9, -26), (12.4, -23), (15.6, -18), (17.6, -14),
         (17.2, -11.4), (19.8, -9), (22.6, -4), (23, 0))
CRUST = (((-26, 1), (-24, -7), (-18.4, -11.6), (-12.4, -9), (-11.4, 1)), ((-10, 1), (-10.6, -10), (-5, -12.4), (1.6, -10), (1.2, 1)),
         ((2.8, 1), (3.4, -10), (8.6, -12.4), (12.4, -9), (12.6, 1)), ((14.2, 1), (14.0, -9), (17.6, -11.4), (23, -8), (25, 1)),
         ((-21, -13.4), (-15, -24), (-5.4, -28), (-4.8, -14.4), (-11, -10.6)), ((-3.2, -14), (-3.4, -28), (5, -28), (5.6, -13.8), (1.6, -11.6)),
         ((7.2, -14), (6.8, -28), (13, -24), (20, -13), (13.6, -10.6)))


def slagwife(x=36, squash=1.0, wide=1.0, lean=0.0, sway=0.0, head=(0, 0, 0), grip=(15, 27), deg=-150, fwd=36, back=6, hands=(0, 12), tilt=0.0, load=1.0,
             lheat=1, stream=None, heat=1, eye=1, mouth=0, behind=False, drips=0, f=0, tag="", no_ladle=False, bend=(1, -1)):
    """grip: where her front hand holds the ladle, from (x, floor), y up; hands: how far along the handle each hand is."""
    p = F(80, 64)
    q0 = local((x, FL), 0, wide, squash)
    dark, lit = SEAM[heat]
    g = (x + grip[0], FL - grip[1])
    draw = lambda: None if no_ladle else ladle(p, g, deg, fwd, back, tilt, load, lheat, stream, f)   # noqa: E731
    waist = (x + sway * 0.5, FL - 24 * squash)
    q = local(waist, lean, 1.0, 0.5 + squash * 0.5)
    hq = local(q((6.5 + head[0], -18 + head[1]))[0], lean * 0.5 + head[2])
    sf, sn = q((9, -9))[0], q((-10, -8))[0]
    pt = [K.polar(*g, h, deg) for h in hands]

    def arm(s, h, r, bd):
        e = ik(s, h, 10.5, 10.5, bd)
        m = p.taper(s, e, 5.0, 4.2) | p.taper(e, h, 4.2, 3.4)
        p.form(m, r, -0.02)
        c = p.line((e[0] - 2, e[1] - 2), (e[0] + 1, e[1] + 1)) | p.line((e[0] + 1, e[1] + 1), (e[0] + 1, e[1] + 3))
        p.put(c & m, dark)
        if drips and r is SLAG:
            d = p.poly([(e[0] - 2, e[1] + 3), (e[0] + 2, e[1] + 3), (e[0] + 0.4, e[1] + 6 + drips)])
            p.plate(d, r, 3, 0, 0)

    def hand(h, r):
        m = p.ell(h[0], h[1], 4.0, 3.7)
        p.form(m, r, 0.02)
        p.put(p.rect(h[0] - 1, h[1] + 0.5, h[0] + 2, h[1] + 0.5) & m, r[2])

    if behind:
        arm(sf, pt[1], dim(SLAG), bend[1])
        draw()
        hand(pt[1], dim(SLAG))
    # the skirt of crust, plate over plate, fire between
    base = p.blob(q0(*[(u + sway * 0.0, v) for u, v in SKIRT])) & p.rect(0, 0, 79, 62)
    p.ring(base)
    p.put(base, dark)
    X, Y = R.grid(80, 64)
    p.put(base & (np.abs(X - x - 3) < 7) & (Y > FL - 14), lit)
    for i, c in enumerate(CRUST):
        k = 0.7 if i > 3 else 0.0
        m = p.poly(q0(*[(u + sway * k, v) for u, v in c])) & base
        cu = sum(u for u, _ in c) / len(c)
        t = 4 if 2 < cu < 14 else 3 if cu > -13 else 2
        p.put(m, SOOT[t])
        p.put(m & ~R.shift(m, 0, 1) & (R.shift(m, 0, -1)), SOOT[t + 1])
        p.put(m & ~R.shift(m, 1, 0) & R.shift(m, -1, 0), SOOT[max(2, t - 1)])
    if not behind:
        arm(sf, pt[1], dim(SLAG), bend[1])
    # the slumped trunk
    m = p.blob(q((-12, 3), (-14.4, -4), (-14, -11), (-9, -17), (-1, -20), (8, -17), (13, -11), (14.4, -3), (11, 3), (0, 5)))
    p.form(m, SLAG, 0.0, cuts=(0.24, 0.50, 0.80, 0.97))
    for a in (((-3, -12), (0, -8), (-1, -5), (3, -1), (2, 3)), ((3, -1), (7, -3), (9, -2)), ((-9, -3), (-6, 0), (-7, 3))):
        a = q(*a)
        for u, w in zip(a, a[1:]):
            p.put(p.line(u, w) & m, dark)
    a = q((-1, -5), (3, -1))
    p.put(p.line(*a) & m, lit)
    if not behind and hands[1] <= 0:
        draw()
    # the head sits low between the shoulders: a bun and a scarf of run slag, a cooled face
    bun = p.blob(hq((-13, -7), (-11, -12), (-6, -12.6), (-3, -9), (-4, -4), (-9, -3)))
    p.form(bun, SOOT, 0.0, cuts=(0.24, 0.48, 0.78, 0.97))
    p.put(p.line(*hq((-10, -9), (-7, -6))) & bun, dark)
    fm = p.blob(hq((-6.5, -5), (0, -8), (6, -5.6), (7.4, -1.6), (11.4, 1.8), (11.6, 4.4), (8.0, 4.0), (7.4, 6.6), (2.6, 9.0), (-3, 7.6), (-6.6, 3)))
    p.form(fm, SLAG, 0.12, cuts=(0.22, 0.42, 0.62, 0.97))
    sc = p.blob(hq((-8.4, 4), (-8.6, -4), (-4, -9.4), (3, -9.8), (7.8, -6.4), (8.2, -3.6), (3, -4.6), (-1.6, -3.0), (-3.4, 1), (-4.0, 7), (-6.6, 8)))
    p.form(sc, SOOT, 0.04, cuts=(0.24, 0.44, 0.72, 0.97))
    ex = [hq((0.6, 0.2))[0], hq((5.6, 0.2))[0]]
    for (cx, cy), w in zip(ex, (2, 1)):
        cx, cy = math.floor(cx), math.floor(cy)
        if eye == 0:
            p.put(p.rect(cx, cy + 1, cx + w, cy + 1), INK)
        else:
            p.put(p.rect(cx - 1, cy - 1, cx + w + 1, cy + 1) & fm, SLAG[1])
            p.put(p.rect(cx, cy, cx + w, cy + (1 if eye == 2 else 0)), E[6] if eye == 2 else E[5])
            p.put(p.rect(cx, cy + 1, cx + w, cy + 1), E[5] if eye == 2 else E[4])
    if mouth:
        o = p.blob(hq((1.0, 5.0), (3.6, 4.2), (6.2, 5.0), (5.4, 6.2 + mouth), (2.2, 6.4 + mouth)))
        p.put(o & fm, E[2])
        p.put(o & fm & R.shift(o, 0, 1), E[4] if eye else E[3])
    else:
        a = hq((1.0, 5.6), (3.4, 6.4), (6.2, 5.2))
        p.put((p.line(a[0], a[1]) | p.line(a[1], a[2])) & fm, SLAG[1])
    if not behind:
        if hands[1] > 0:
            draw()
        hand(pt[1], dim(SLAG))
    arm(sn, pt[0], SLAG, bend[0])
    hand(pt[0], SLAG)
    return p.done(True, tag)


def slagwife_frames():
    S = keyed(slagwife)
    H = (0, 0.5, 1, 0.5)
    stir = ((0, 0), (1.5, -0.6), (3, 0), (1.5, 0.6))
    rest = [S(squash=0.84, wide=1.08, lean=4, head=(1.5, -0.5 + H[f], 8), grip=(17 + stir[f][0] * 0.7, 26), deg=74 + (0, 4, 8, 4)[f], fwd=17, back=12, hands=(0, -6), load=0.4, eye=0, heat=1, drips=0,
              f=f, tag="slagwife.rest") for f in range(4)]
    idle = [S(squash=1 - H[f] * 0.025, head=(0, H[(f + 3) % 4], 0), grip=(15, 26 - H[f]), deg=-146, fwd=39, back=7, hands=(8, 0), behind=True, drips=(0, 1, 2, 3)[f], f=f, tag="slagwife.idle")
            for f in range(4)]
    walk = []
    for f in range(6):
        a, b = K.sin(f * math.pi / 3), K.cos(f * math.pi / 3)
        walk.append(S(squash=1 - abs(a) * 0.05, wide=1 + 0.04 * b, sway=2.4 * a, lean=5 + 2 * b, head=(0, abs(b) * 0.8, 2 * a), grip=(15.5 + a, 26 + abs(b)), deg=-146 + 3 * a, fwd=39, back=7,
                      hands=(8, 0), behind=True, f=f % 4, tag="slagwife.walk"))
    aw = [S(lean=-3, sway=-1, head=(-1, 0, 0), grip=(-2, 26), deg=168, fwd=22, back=18, hands=(-4, -14), tilt=8, heat=1, f=0, tag="slagwife.aw"),
          S(squash=0.94, lean=-9, sway=-2, head=(0, 0, 4), grip=(-6, 21), deg=170, fwd=19, back=22, hands=(0, -14), tilt=14, lheat=1, heat=1, eye=2, f=1, tag="slagwife.aw"),
          S(squash=0.90, lean=-13, sway=-3, head=(1, 0, 8), grip=(-6, 16), deg=172, fwd=20, back=24, hands=(0, -14), tilt=16, lheat=2, heat=2, eye=2, f=2, tag="slagwife.aw")]
    a = [S(squash=0.94, wide=1.04, lean=16, sway=3, head=(2, 0, -4), grip=(12, 20), deg=4, fwd=23, back=14, hands=(-6, 6), tilt=34, lheat=2, heat=2, eye=2, mouth=2, f=0, tag="slagwife.a"),
         S(squash=0.90, wide=1.06, lean=20, sway=4, head=(2, 0, -6), grip=(12, 12), deg=6, fwd=23, back=14, hands=(-4, 6), tilt=18, lheat=1, heat=2, eye=2, mouth=1, f=1, tag="slagwife.a"),
         S(squash=0.94, lean=12, sway=2, head=(1, 0, 0), grip=(14, 15), deg=14, fwd=20, back=14, hands=(-6, 5), load=0.6, f=2, tag="slagwife.a")]
    bw = [S(lean=-2, squash=0.95, head=(0, 0, 0), grip=(17, 28), deg=-76, fwd=19, back=14, hands=(0, -8), lheat=1, f=0, tag="slagwife.bw"),
          S(squash=0.84, wide=1.03, lean=-9, head=(-1, 0, -6), grip=(14, 30), deg=-88, fwd=20, back=16, hands=(0, -8), lheat=2, load=1.5, eye=2, f=1, tag="slagwife.bw"),
          S(squash=0.76, wide=1.06, lean=-15, head=(-1, 0, -8), grip=(11, 28), deg=-100, fwd=23, back=18, hands=(0, -9), lheat=2, load=2.0, heat=2, eye=2, mouth=1, f=2, tag="slagwife.bw")]
    b = [S(lean=10, sway=2, head=(1, 0, -6), grip=(17, 28), deg=-42, fwd=22, back=16, hands=(0, -9), tilt=62, load=0.5, lheat=2, heat=2, eye=2, mouth=2, f=0, tag="slagwife.b"),
         S(squash=0.95, lean=15, sway=3, head=(2, 0, -4), grip=(18, 22), deg=-6, fwd=19, back=16, hands=(0, -9), tilt=86, load=0, heat=1, eye=2, mouth=2, f=1, tag="slagwife.b"),
         S(squash=0.98, lean=8, sway=1, head=(1, 0, 0), grip=(17, 21), deg=2, fwd=18, back=16, hands=(0, -9), tilt=20, load=0, f=2, tag="slagwife.b")]
    cw = [S(lean=2, head=(0, 0, 0), grip=(15, 26), deg=-8, fwd=17, back=14, hands=(-7, 3), lheat=1, load=1.2, f=0, tag="slagwife.cw"),
          S(squash=1.03, lean=5, head=(1, -1, 4), grip=(16, 29), deg=-20, fwd=18, back=16, hands=(-8, 3), lheat=2, load=1.8, eye=2, f=1, tag="slagwife.cw"),
          S(squash=1.05, lean=8, head=(1, -1, 8), grip=(16, 30), deg=-24, fwd=18, back=16, hands=(-8, 3), lheat=2, load=2.4, tilt=8, heat=2, eye=2, mouth=1, f=2, tag="slagwife.cw")]
    c = [S(squash=1.03 - 0.02 * f, lean=9 + f, head=(1, 0, 8), grip=(16, 28 - f * 0.6), deg=-22 + f * 3, fwd=17, back=16, hands=(-8, 3), tilt=(34, 48, 56, 66)[f], load=(1.4, 1.0, 0.5, 0)[f], lheat=2,
           stream=FL - 1 if f < 3 else None, heat=2 if f < 2 else 1, eye=2, mouth=1 if f < 3 else 0, f=f, tag="slagwife.c") for f in range(4)]
    tired = [S(squash=0.76 - H[f] * 0.03, wide=1.12, lean=14 + H[f] * 2, head=(2.5, 5 + H[f], 16), grip=(20, 12), deg=16, fwd=16, back=18, hands=(-7, 0), tilt=26, load=0, heat=0, eye=0, mouth=1 + H[f],
               drips=2, f=f, tag="slagwife.tired") for f in range(4)]
    hurt = [S(lean=-14, sway=-3, head=(-2, 0, -16), grip=(14, 27), deg=-60, fwd=26, back=9, hands=(-3, 5), tilt=-24, load=0.4, heat=2, mouth=2, eye=0, tag="slagwife.hurt"),
            S(lean=-7, sway=-1, squash=0.97, head=(-1, 0, -8), grip=(15, 26), deg=-52, fwd=26, back=9, hands=(-3, 5), tilt=-8, load=0.4, mouth=1, tag="slagwife.hurt")]
    # she sets: from the hem up the slag goes grey and stands; the arm with the ladle is all that still breaks off
    def set_(p, y, band=3):
        """What lies below row y is cold stone; the row above it still smokes dark red."""
        X, Y = R.grid(80, 64)
        v = p.rgba[..., :3].astype(float) @ (0.30, 0.59, 0.11)
        grey = (Y > y + 2 * K.nsin(X * 0.8)) & (p.rgba[..., 3] > 0) & ~np.all(p.rgba == np.array(INK, np.uint8), axis=-1)
        k = np.digitize(v, (34, 62, 92, 126, 176))
        for i in range(6):
            p.put(grey & (k == i), ASH[(1, 2, 3, 4, 4, 5)[i]])
        return p
    up = dict(squash=1.0, lean=-3, sway=0, head=(0, 0, -6), grip=(16, 26), deg=-8, fwd=21, back=9, hands=(-3, 5), tilt=0)
    full = lambda **k: S(**{**dict(load=1.0, lheat=2, heat=2, eye=2, mouth=1), **k}, **up)   # noqa: E731
    stone = set_(full(load=0.0, heat=0, eye=0, mouth=0), 0)
    split = ((40, 26), (43, 31), (39, 36), (43, 42), (40, 49), (44, 56))
    cracked = stone.copy_()
    for u, v in zip(split, split[1:]):
        cracked.put(cracked.line(u, v) & (cracked.rgba[..., 3] > 0), INK)
    parts = ((None, 0, 0, 0), (stone.poly([(56, 20), (80, 20), (80, 50), (56, 50)]), 3, 24, 0))
    death = told(S, S(lean=-18, sway=-4, head=(-2, 1, -20), grip=(13, 28), deg=-70, fwd=26, back=9, hands=(-3, 5), tilt=-34, load=0.3, heat=2, eye=2, mouth=3),
                 0.55, full(), set_(full(heat=1, eye=1), 50), set_(full(heat=1, eye=1, lheat=1, mouth=0), 38), set_(full(heat=0, eye=1, lheat=1, mouth=0), 24), stone, stone, cracked, *fall_apart(cracked, parts, FL, steps=(0.45, 1.0), tag="slagwife"))
    return dict(enliven(S, dict(rest=rest, idle=idle, walk=walk, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death), 36, dict(grip=(8, 27), fwd=32, back=7, head=(-3, 0, 0)),
                   (dict(sway=2.0, tilt=12, head=(2, 1, 8)),
                    dict(sway=-2.0, tilt=-10, head=(1, 0, -8)),
                    dict(head=(3, 2, 14), mouth=1, squash=0.96),
                    dict(head=(0, -1, -10), mouth=2, eye=0)), whole=()))


# --- Wheeze (80x64, box 40x36 at x 38) -----------------------------------------------------------
PLANK = dict(zip(range(1, 7), K.ramp("22141f", "3d2630", "5f3d38", "8a5d44", "b58a5c", "dcbc84")))


def paw(p, top, foot, near, toe=0.0):
    r = HIDE if near else dim(HIDE)
    ank = (foot[0] - 0.6, foot[1] - 3)
    p.limb(top, ank, 3.9, 2.8, r)
    m = p.poly(local(foot, toe)((-4, 0), (-3.6, -3.4), (-1, -4.6), (3, -3.6), (5, -1.6), (5.2, 0)))
    p.plate(m, r, 4, 1, 1)
    for u in (1.4, 4.2):
        c = p.poly(local(foot, toe)((u - 1.0, -1.8), (u + 1.0, -1.8), (u + 1.6, 0), (u - 0.2, 0)))
        p.put(c, BONE[4 if near else 3])


def wheeze(x=38, lift=0.0, deg=0.0, gape=20.0, folds=5, head=(0, 0, 0), jaw=0.0, feet=((-15, 0), (-9, 0), (9, 0), (14, 0)), toes=(0, 0, 0, 0), eye=1, heat=0.0,
           flash=0.0, wind=None, bulge=0.0, torn=0, f=0, tag="", ear=0.0):
    """gape: how far the bellows stand open at the back; deg: the whole body tipped (- = nose up); jaw: the nozzle's
    two halves apart; heat: fire at its throat; wind: frame of the blast in front of it."""
    p = F(80, 64)
    q = local((x, FL - 9 - lift), deg)
    ft = [(x + a, FL - b) for a, b in feet]
    paw(p, q((-9, -1))[0], ft[1], False, toes[1])
    paw(p, q((13, -2))[0], ft[3], False, toes[3])
    # boards and pleats fan out from the hinge
    hinge = q((14, -5))[0]
    a0 = 180 + deg - 1.5                                             # the lower board, seen from the hinge
    a1 = a0 + 5 + math.degrees(math.atan2(gape, 36))
    at = lambda r, a: K.polar(*hinge, r, a)                         # noqa: E731
    pts, cuts = [], []
    n = folds * 2
    for i in range(n + 1):
        a = a0 + (a1 - a0) * i / n
        r = (32.4 if i % 2 == 0 else 36.4) + (0.8 + 1.4 * bulge) * K.sin(math.pi * i / n)
        pts.append(at(r, a))
        cuts.append(a)
    m = p.poly([hinge, *pts])
    p.ring(m)
    p.put(m, CLOTH[3])
    for i in range(n):
        k = p.poly([hinge, pts[i], pts[i + 1]]) & m
        up = i / n                                                   # 0 low .. 1 high
        if i % 2 == 0:                                               # the underside of a fold
            p.put(k, CLOTH[2])
        else:
            p.put(k, CLOTH[3] if up < 0.34 else CLOTH[4])
    for i in range(1, n, 2):                                         # each ridge: a rib, lit on top
        a, b = pts[i], at(15 if folds > 3 else 20, cuts[i])
        p.put(p.line(a, b) & m, CLOTH[6] if i > n * 0.6 else CLOTH[5])
    for i in range(2, n, 2):
        p.put(p.line(pts[i], at(12, cuts[i])) & m, CLOTH[1])
    if torn:
        for i, r in ((3, 26), (6, 22), (7, 30))[:torn]:
            c = at(r, cuts[min(i, n)])
            t = p.poly([(c[0] - 5, c[1] + 1), (c[0] - 1, c[1] - 2.4), (c[0] + 5, c[1] - 1), (c[0] + 1, c[1] + 2.6)]) & m
            p.put(t, INK)
            p.put(t & R.shift(t, 0, 1), E[2])
    paw(p, q((-14, 0))[0], ft[0], True, toes[0])

    def board(a, side):
        u0, u1 = at(-1, a), at(35, a)
        h1, h2 = at(40, a + side * 3), at(45, a + side * 11)
        hd = p.taper(at(33, a), h1, 1.9, 1.6) | p.taper(h1, h2, 1.6, 2.2)
        p.plate(hd, PLANK, 4, 1, 1)
        b = p.taper(u0, u1, 2.3, 3.0)
        p.plate(b, PLANK, 4 if side > 0 else 3, 1, 1)
        for r in (8, 16, 24, 32):
            c = at(r, a)
            p.put(p.rect(c[0], c[1], c[0] + 1, c[1]), BRASS[6 if side > 0 else 5])
    board(a0, -1)
    board(a1, 1)
    paw(p, q((11, -2))[0], ft[2], True, toes[2])
    # the head: a leather hood nailed to the hinge, a brass nozzle for a snout
    c = q((17 + head[0], -8 + head[1]))[0]
    hd = deg + head[2]
    h = local(c, hd)
    er = p.poly(h((-4, -6), (-8, -13 + ear), (-10.4, -10 + ear * 2), (-8.6, -3)))
    p.plate(er, HIDE, 3, 1, 1)
    j = jaw * 0.5
    up, lo = local(h((5, 1))[0], hd - j * 26), local(h((5, 2))[0], hd + j * 30)
    if jaw > 0:
        g = p.poly([h((4, 1))[0], *up((13, 0)), *lo((12, 0))])
        p.ring(g)
        p.fire(g, max(0.7, heat), f)
    lower = p.poly(lo((-2, 0), (13, 0), (14.4, 1), (14.4, 3.4), (10, 3.4), (-2, 6)))
    p.plate(lower, BRASS, 3, 1, 1)
    upper = p.poly(up((-2, -6), (8, -4), (12.4, -4.8), (15.4, -4.8), (15.4, 0.6), (-2, 0.6)))
    p.plate(upper, BRASS, 4, 1, 1)
    U, V = p.xf(*up((0, 0))[0], hd - j * 26)
    p.put(upper & (U > 12.2), BRASS[5])
    p.put(upper & (U > 11.0) & (U < 12.2), BRASS[2])
    if jaw > 0:
        for u in (6, 10):
            t = p.poly(up((u, 0), (u + 2.6, 0), (u + 1.3, 3)))
            p.put(t, BONE[5])
        t = p.poly(lo((8, 0.4), (10.6, 0.4), (9.3, -2.6)))
        p.put(t, BONE[4])
    elif heat > 0:
        t = p.poly(up((14, -3), (16.4, -3), (16.4, 2), (14, 2)))
        p.put(t, E[5] if heat > 1 else E[4])
    hm = p.blob(h((-8, -1), (-6.6, -5.6), (-1, -8.0), (4.4, -7.4), (8.4, -4.6), (9.4, -1.6), (8, 2.6), (3, 6.0), (-3, 6.4), (-7, 4)))
    p.form(hm, HIDE, 0.02, cuts=(0.24, 0.46, 0.76, 0.99))
    st = p.line(*h((-4.6, -6), (-4.2, 5.0))) & hm
    p.put(st, HIDE[1])
    for i, u in enumerate((-2.6, 0.2, 3.0)):                         # gills: the fire inside shows through them
        g = p.poly(h((u, 1.0), (u + 1.7, 1.0), (u + 0.9, 4.6), (u - 0.7, 4.6))) & hm
        p.put(g, HIDE[1] if heat < 0.4 else E[3] if heat < 1.2 else E[4] if heat < 1.9 else E[5])
    ex, ey = (math.floor(v) for v in h((3.4, -3.2))[0])
    if eye == 0:
        p.put(p.rect(ex - 1, ey + 1, ex + 2, ey + 1), INK)
    else:
        p.put(p.rect(ex - 2, ey - 1, ex + 2, ey + 1), INK)
        p.put(p.rect(ex - 1, ey, ex + 1, ey + 1), E[6] if eye == 2 else E[5])
        p.put(p.rect(ex - 1, ey + 1, ex, ey + 1), E[5] if eye == 2 else E[4])
        p.put(p.poly(h((-0.6, -7), (7, -4.8), (7, -3.4), (-0.6, -5.0))) & hm, HIDE[2])
    if flash:
        t = up((16, -1))[0]
        w = flash
        s_ = p.poly(local(t, hd)((-1, -3), (3 * w, -5 * w), (3.5 * w, -2 * w), (8 * w, 0), (3.5 * w, 2 * w), (3 * w, 5 * w), (-1, 3))) & p.rect(0, 0, 77, 62)
        p.put(s_, E[4])
        p.put(R.erode(s_), E[6])
    if wind is not None:
        t = up((17, 0))[0]
        for i, (dy, l, o) in enumerate(((-6, 9, 3), (-1, 14, 0), (4, 10, 2))):
            s0 = t[0] + 1 + (o + wind * 3 + i * 2) % 6
            yy = t[1] + dy + (wind + i) % 2
            p.put(p.poly([(s0, yy), (s0 + l, yy + (dy * 0.25)), (s0 + l, yy + 1.4 + dy * 0.25), (s0 + 2, yy + 2)]) & p.rect(0, 1, 77, 62), E[5] if i == 1 else ASH[5])
    return p.done(True, tag)


def wheeze_frames():
    W = keyed(wheeze)
    H = (0, 1, 2, 1)
    flat = ((-20, 0), (-10, 0), (16, 0), (22, 0))
    rest = [W(lift=-5, gape=9 + H[f] * 3.5, folds=3, head=(1, 4.6, 6), feet=((-17, 0), (-8, 0), (12, 0), (19, 0)), eye=0, ear=3 - H[f] * 0.5, f=f, tag="wheeze.rest") for f in range(4)]
    idle = [W(gape=30 + H[f] * 2, folds=4, head=(0, -H[(f + 3) % 4] * 0.5, 2), ear=(0, 0, 1, 1)[f], f=f, tag="wheeze.idle") for f in range(4)]
    walk = []
    for f in range(6):
        a, b = K.sin(f * math.pi / 3), K.cos(f * math.pi / 3)
        walk.append(W(lift=0.5 * abs(a), deg=1.5 * a, gape=28 + 6 * b, folds=4, head=(b * 0.8, -0.6 * abs(a), 3 * a), ear=a + 1,
                      feet=((-15 + 4 * b, max(0, -a) * 3), (-9 - 4 * b, max(0, a) * 3), (9 - 4 * b, max(0, a) * 3), (14 + 4 * b, max(0, -a) * 3)), f=f % 4, tag="wheeze.walk"))
    aw = [W(x=35, lift=-1, deg=-3, gape=36, folds=4, head=(-2, 0, 8), jaw=0.3, eye=2, heat=0.7, f=0, tag="wheeze.aw"),
          W(x=34, lift=-3, deg=2, gape=44, folds=4, head=(-5, 1, 8), jaw=0.8, eye=2, heat=1.0, feet=((-14, 0), (-8, 0), (14, 0), (19, 0)), ear=3, f=1, tag="wheeze.aw"),
          W(x=34, lift=-4, deg=6, gape=54, folds=4, head=(-7, 0, 2), jaw=1.3, eye=2, heat=1.3, feet=((-12, 0), (-6, 0), (17, 0), (22, 0)), ear=5, f=2, tag="wheeze.aw")]
    a = [W(x=41, lift=1, deg=-2, gape=11, folds=3, head=(1, 0, 0), jaw=1.2, eye=2, heat=1.4, feet=((-25, 1), (-20, 2), (11, 3), (16, 4)), toes=(24, 24, -14, -14), ear=6, f=0, tag="wheeze.a"),
         W(x=40, lift=-1, deg=3, gape=7, folds=2, head=(1, 1, 0), jaw=0.0, eye=2, heat=1.0, feet=((-23, 0), (-17, 0), (12, 0), (17, 0)), ear=4, f=1, tag="wheeze.a"),
         W(x=40, lift=0, deg=1, gape=20, folds=3, head=(0, 0, 2), jaw=0.2, eye=1, heat=0.5, feet=((-18, 0), (-12, 0), (10, 0), (15, 0)), ear=1, f=2, tag="wheeze.a")]
    bw = [W(x=37, lift=0, deg=-10, gape=33, folds=4, head=(0, -1, -8), eye=1, heat=0.7, feet=((-13, 0), (-7, 0), (11, 0), (16, 0)), f=0, tag="wheeze.bw"),
          W(x=36, lift=1, deg=-22, gape=36, folds=4, head=(-1, -1, -8), eye=2, heat=1.3, feet=((-11, 0), (-6, 0), (14, 2), (18, 3)), toes=(0, 0, -10, -10), ear=2, f=1, tag="wheeze.bw"),
          W(x=36, lift=3, deg=-32, gape=38, folds=4, head=(-1, -1, -6), eye=2, heat=2.0, feet=((-9, 0), (-4, 0), (16, 6), (20, 8)), toes=(0, 0, -20, -20), ear=3, f=2, tag="wheeze.bw")]
    b = [W(x=36, lift=2, deg=-24, gape=22, folds=3, head=(-3, 0, 6), eye=2, heat=2.0, flash=1.0, feet=((-9, 0), (-4, 0), (16, 3), (20, 5)), toes=(0, 0, -14, -14), ear=5, f=0, tag="wheeze.b"),
         W(x=36, lift=1, deg=-18, gape=13, folds=3, head=(-2, 0, 6), eye=2, heat=1.4, flash=0.6, feet=((-10, 0), (-5, 0), (15, 2), (19, 3)), ear=4, f=1, tag="wheeze.b"),
         W(x=37, deg=-8, gape=19, folds=3, head=(0, 0, 4), eye=1, heat=0.7, feet=((-13, 0), (-7, 0), (11, 0), (16, 0)), ear=1, f=2, tag="wheeze.b")]
    brace = ((-20, 0), (-14, 0), (13, 0), (19, 0))
    cw = [W(x=37, lift=1, gape=42, folds=4, head=(0, 2, 6), eye=1, heat=0.7, feet=brace, f=0, tag="wheeze.cw"),
          W(x=37, lift=2, gape=62, folds=5, head=(0, 3, 8), eye=2, heat=1.3, bulge=1.0, feet=brace, ear=2, f=1, tag="wheeze.cw"),
          W(x=36, lift=2.6, gape=80, folds=5, head=(0, 3, 8), eye=2, heat=2.0, bulge=2.0, feet=brace, ear=3, f=2, tag="wheeze.cw")]
    c = [W(x=33, lift=(1.6, 1, 0, -1)[f], gape=(62, 44, 29, 17)[f], folds=(5, 4, 4, 3)[f], head=(0, 1, -2), jaw=0.7, eye=2, heat=1.8, wind=f, feet=brace, ear=(5, 6, 5, 6)[f], f=f, tag="wheeze.c") for f in range(4)]
    tired = [W(x=37, lift=-7, deg=0, gape=1 + H[f] * 0.7, folds=2, head=(3, 6.5, 8), jaw=0.25, eye=0, feet=flat, toes=(0, 0, 0, 0), ear=5, heat=0, f=f, tag="wheeze.tired") for f in range(4)]
    hurt = [W(x=35, lift=1, deg=-8, gape=14, folds=3, head=(-3, -3, -24), jaw=0.8, eye=0, ear=-2, feet=((-15, 0), (-9, 0), (10, 2), (15, 3)), torn=0, tag="wheeze.hurt"),
            W(x=36, lift=0, deg=-4, gape=23, folds=3, head=(-1, -1, -10), jaw=0.3, eye=0, ear=0, tag="wheeze.hurt")]
    # one long breath out, to the end; a little one after it
    out = lambda g, lift, head, **k: W(**{**dict(x=36, lift=lift, deg=0, gape=g, folds=4, head=head, jaw=0.9, eye=0, feet=flat), **k})   # noqa: E731
    death = told(W, W(x=35, lift=2, deg=-14, gape=52, folds=4, head=(-3, -3, -26), jaw=1.0, eye=2, heat=1.5, bulge=2, torn=2, ear=-3, feet=((-15, 0), (-9, 0), (12, 4), (17, 5))),
                 W(x=32, lift=2, deg=-6, gape=58, folds=4, head=(-2, -2, -10), jaw=0.2, eye=2, heat=1.5, bulge=3, ear=-3), W(x=32, lift=2, deg=-5, gape=60, folds=4, head=(-2, -2, -8), jaw=0.2, eye=1, heat=1.2, bulge=3, ear=-2),
                 W(x=31, lift=1, deg=-2, gape=44, folds=4, head=(0, 0, -2), jaw=1.0, eye=1, heat=1.0, bulge=1, wind=0), W(x=31, lift=-1, deg=0, gape=30, folds=4, head=(0, 1, 2), jaw=0.9, eye=0, heat=0.7, wind=1, ear=2),
                 out(17, -4, (1, 3, 4), x=32, wind=2, heat=0.4, ear=3, folds=3), out(6, -7, (2, 6, 8), x=33, heat=0.3, ear=4, folds=2, jaw=0.5), out(0.5, -7, (3, 7, 9), x=34, ear=5, folds=2, jaw=0.2),
                 out(9, -7, (2, 6, 5), x=34, heat=0.5, ear=4, folds=2, jaw=0.3), out(3, -7, (3, 7, 9), x=34, ear=5, folds=2, jaw=0.4), out(0.5, -7, (3, 7.5, 10), x=34, ear=6, folds=2, jaw=0.12))
    return dict(enliven(W, dict(rest=rest, idle=idle, walk=walk, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death), 38, dict(gape=14, deg=-4.0, head=(-6, -1, 0), feet=((-9, 0), (-5, 0), (6, 0), (10, 0))),
                   (dict(gape=38, head=(0, -2, -6), ear=2.0),
                    dict(gape=41, head=(-1, -3, -10), ear=3.0, eye=0),
                    dict(gape=16, head=(3, 1, 8), jaw=0.5, heat=0.6, eye=0),
                    dict(gape=22, head=(1, 0, 2), ear=1.0))))


# --- the Strongbox (64x64, box 36x42 at x 32) ----------------------------------------------------
ENAMEL = dict(zip(range(1, 7), K.ramp("1c1024", "351b31", "5a2838", "843c42", "ab5a50", "d08d70")))      # oxblood lacquer


def claw_foot(p, top, foot, side, near, toe=0.0):
    """A bent iron leg that ends in a claw round a ball."""
    r = IRON if near else dim(IRON)
    kn = (max(top[0], foot[0]) + 2.4 if side > 0 else min(top[0], foot[0]) - 2.4, top[1] + (foot[1] - top[1]) * 0.36)
    p.limb(top, kn, 3.4, 3.0, r)
    p.limb(kn, (foot[0], foot[1] - 3.4), 3.0, 2.0, r)
    b = p.ell(foot[0], foot[1] - 2.6, 3.0, 2.6)
    p.plate(b, BRASS if near else dim(BRASS), 4, 1, 1)
    q = local(foot, toe)
    for u in (-3.6, 0, 3.6):
        c = p.poly(q((u * 0.4 - 1.4, -5.8), (u * 0.4 + 1.4, -5.8), (u + 1.3, -1.6), (u * 1.1, 0), (u - 1.2, -1.6)))
        p.put(c, r[1])
        p.put(p.poly(q((u * 0.4 - 0.8, -5.8), (u * 0.4 + 0.9, -5.8), (u + 0.6, -1), (u - 0.6, -1))), r[5 if u >= 0 else 4])


def strongbox(x=32, lift=0.0, lean=0.0, sx=1.0, sy=1.0, ajar=0.0, dial=0.0, eye=1, heat=1.0, feet=((-14, 0), (-7, 0), (8, 0), (15, 0)), toes=(0, 0, 0, 0), spin=0.0,
              leak=0, coins=(), puff=(), lidded=0.0, f=0, tag="", bulge=0.0):
    """ajar: how far the round door has dropped open, degrees (0 shut, 95 flat out like a tongue); dial: the eye's
    turn; spin: the door's hand wheel; leak: light round the shut door (0..2); lidded: 0..1 a tired lid."""
    p = F(64, 64)
    for a in puff:
        p.steam(*a, soft=True)
    o = (x, FL - 7 - lift)
    q0 = local(o, lean, sx, sy)
    q = lambda *pts: q0(*[(u, -v) for u, v in pts])                  # noqa: E731  v up from the floor of the case
    ft = [(x + a, FL - b) for a, b in feet]
    claw_foot(p, q((-7, 0))[0], ft[1], -1, False, toes[1])
    claw_foot(p, q((9, 0))[0], ft[2], 1, False, toes[2])
    side, front, whole = q((-17, 0), (-17, 39), (-9, 40), (-9, -1)), q((-9, -1), (-9, 40), (17, 39), (17, 0)), q((-17, 0), (-17, 39), (-9, 40), (17, 39), (17, 0), (-9, -1))
    m = p.poly(whole)
    p.ring(m)
    p.put(m, ENAMEL[3])
    p.put(p.poly(side) & m, ENAMEL[2])
    p.put(p.poly(front) & m, ENAMEL[4])
    p.put(p.poly(q((9, 0), (17, 0), (17, 40), (13, 40))) & m, ENAMEL[5])
    p.put(p.poly(q((-9, -1), (17, 0), (17, 7), (-9, 12))) & m, ENAMEL[3])
    e = p.poly(q((-10, -1), (-10, 40), (-7.6, 40), (-7.6, -1))) & m
    p.put(e, BRASS[3])
    p.put(e & ~R.shift(e, -1, 0), BRASS[5])
    e = p.poly(q((15, 0), (15, 40), (17.4, 40), (17.4, 0))) & m
    p.put(e, BRASS[5])
    p.rivets([q((-8.4, v))[0] for v in (5, 13, 21, 29, 35)] + [q((15.8, v))[0] for v in (5, 13, 21, 29, 35)], BRASS)
    for v in (8, 28):                                                # hinges of an older, honest life
        h = p.poly(q((-17, v), (-17, v + 3.4), (-11.4, v + 3.6), (-11.4, v))) & m
        p.put(h, IRON[3])
        p.put(h & ~R.shift(h, 0, 1), IRON[4])
    # plinth, cornice, and a pediment with horns
    for sg in (-1, 1):
        g = p.blob(q((sg * 12, 40), (sg * 12.4, 45), (sg * 15, 48), (sg * 20, 50.4), (sg * 18.4, 45), (sg * 18, 40)))
        p.plate(g, BRASS, 4 if sg > 0 else 3, 1, 1)
    g = p.blob(q((-9, 40), (-7, 45), (0, 47.6), (7, 45), (9, 40)))
    p.plate(g, IRON, 3, 1, 0)
    p.plate(p.blob(q((-2.6, 46), (-2.6, 49), (0, 51), (2.6, 49), (2.6, 46))), BRASS, 4, 1, 1)
    for v0, v1, w in ((-1.6, 2.2, 18.4), (37.6, 42, 18.8)):
        c = p.poly(q((-w, v0 + 0.6), (-w, v1), (w, v1), (w, v0 + 0.6), (-9, v0)))
        p.plate(c, IRON, 4, 1, 1)
        p.put(c & p.poly(q((-20, v0 - 3), (-20, v1 + 3), (-9, v1 + 3), (-9, v0 - 3))), IRON[3])
    claw_foot(p, q((-13, 0))[0], ft[0], -1, True, toes[0])
    claw_foot(p, q((14, 0))[0], ft[3], 1, True, toes[3])
    # the eye: a combination dial
    c = q((4, 31.6))[0]
    d = p.ell(c[0], c[1], 5.6, 5.4)
    p.ring(d, ENAMEL[1])
    p.tone(d, BRASS, p.ball_t(c[0], c[1], 5.6, 5.4), outline=False, th=(0.2, 0.42, 0.72, 2))
    for k in range(8):
        a = K.polar(*c, 4.8, dial + k * 45)
        p.put(p.px(math.floor(a[0]), math.floor(a[1])) & d, BRASS[1])
    i = p.ell(c[0], c[1], 3.3, 3.2)
    p.put(i, INK)
    if eye:
        a = K.polar(*c, 1.0, dial)
        z = p.ell(a[0], a[1], 2.1 if eye == 1 else 2.6, 2.1 if eye == 1 else 2.6) & i
        p.put(z, E[4] if eye == 1 else E[5])
        p.put(p.ell(a[0] + 0.3, a[1] - 0.3, 1.1, 1.1) & i, E[5] if eye == 1 else E[6])
    if lidded > 0:
        lid = p.ell(c[0], c[1], 4.4, 4.3) & (R.grid(64, 64)[1] < c[1] - 4.4 + 8.8 * lidded)
        p.put(lid, IRON[4])
        p.put(lid & ~R.shift(lid, 0, -1), IRON[1])
    brow = p.poly(q((-3, 38), (-3, 36.2), (4, 34.8), (11, 36.6), (11, 38)))
    p.put(brow, IRON[2])
    # the mouth: a round hole with bolts for teeth
    c = q((4, 13.4))[0]
    rx, ry = 11.6 * sx + bulge, 11.4 * sy + bulge
    rim = p.ell(c[0], c[1], rx + 1.4, ry + 1.4)
    p.ring(rim & m, ENAMEL[1])
    p.put(rim, IRON[3])
    p.put(rim & (R.grid(64, 64)[1] < c[1] - 2), IRON[5])
    hole = p.ell(c[0], c[1], rx - 0.8, ry - 0.8)
    if ajar > 0:
        p.put(hole, INK)
        inner = p.ell(c[0] + 0.8, c[1] + 1.0, rx - 2.4, ry - 2.4)
        p.fire(inner & hole, heat, f)
        heap = p.blob([(c[0] - rx, c[1] + ry), (c[0] - rx + 2, c[1] + 4), (c[0] - 3, c[1] + 2.6), (c[0] + 3, c[1] + 4.6), (c[0] + rx - 1, c[1] + 3.4), (c[0] + rx, c[1] + ry)]) & hole
        p.put(heap, BRASS[4])
        for k, (u, v) in enumerate(((-6, 5.4), (-1, 4.2), (4, 6.2), (7, 4.8), (-3, 8.4), (2, 9))):
            g = p.rect(c[0] + u - 1, c[1] + v, c[0] + u + 1, c[1] + v) & heap
            p.put(g, E[5] if heat > 0.4 and k % 2 == 0 else BRASS[6])
            p.put(R.shift(g, 0, 1) & heap, BRASS[2])
        for u, l in ((-7, 4.2), (-2.4, 5.4), (2.6, 5.4), (7.2, 4.2)):   # the bolts above
            y0 = c[1] - ry * math.sqrt(max(0.0, 1 - (u / rx) ** 2)) + 0.6
            t = p.poly([(c[0] + u - 1.7, y0 - 1), (c[0] + u + 1.7, y0 - 1), (c[0] + u + 1.3, y0 + l), (c[0] + u - 1.3, y0 + l)]) & hole
            p.put(t, IRON[5])
            p.put(t & ~R.shift(t, 1, 0), IRON[3])
            p.put(t & ~R.shift(t, 0, -1), IRON[6])
    elif leak:
        p.put(rim & ~hole, E[3 + leak])
    # the door: a thick disc hinged at its foot
    a = math.radians(ajar + lean * (ajar > 0) * 0.4)
    up = (K.sin(math.radians(lean)), -K.cos(math.radians(lean)))
    out = (0.88, 0.40)
    hy = (c[0] - up[0] * ry, c[1] - up[1] * ry)
    b = (up[0] * K.cos(a) + out[0] * K.sin(a), up[1] * K.cos(a) + out[1] * K.sin(a))
    ax = (0.99, -0.28 * K.sin(a) + K.sin(math.radians(lean)) * K.cos(a))
    nrm = (out[0] * K.cos(a) - up[0] * K.sin(a), out[1] * K.cos(a) - up[1] * K.sin(a))
    dc = (hy[0] + b[0] * ry, hy[1] + b[1] * ry)
    ring_ = lambda k, t: [(dc[0] + (K.cos(j * math.pi / 14) * ax[0] * rx + K.sin(j * math.pi / 14) * b[0] * ry) * k + nrm[0] * t,   # noqa: E731
                           dc[1] + (K.cos(j * math.pi / 14) * ax[1] * rx + K.sin(j * math.pi / 14) * b[1] * ry) * k + nrm[1] * t) for j in range(28)]
    th = 2.6
    sink = max(y for t in (0, th) for _, y in ring_(0.96, t)) - (FL - 0.6)
    if sink > 0:                                                     # it lies on the floor, not in it
        dc = (dc[0], dc[1] - sink)
    body = R.empty(64, 64)
    for t in (0, 0.9, 1.8, th):
        body |= p.poly(ring_(0.96, t))
    p.ring(body, IRON[1])
    p.put(body, IRON[2])
    X, Y = R.grid(64, 64)
    if ajar < 40:                                                    # its outer face: rim, tumblers, hand wheel
        face = p.poly(ring_(0.96, th))
        p.tone(face, IRON, 0.52 + ((X - dc[0]) * 0.5 - (Y - dc[1]) * 0.8) / 30, outline=False, th=(0.2, 0.42, 0.72, 2))
        p.put(face & ~p.poly(ring_(0.80, th)), IRON[5])
        p.put(face & ~p.poly(ring_(0.80, th)) & ((X - dc[0]) - (Y - dc[1]) < -2), IRON[3])
        fc = (dc[0] + nrm[0] * th, dc[1] + nrm[1] * th)
        for j in range(8):
            t = K.polar(*fc, 1.0, spin + 22.5 + j * 45)
            u, v = (t[0] - fc[0]) * rx * 0.86, (t[1] - fc[1]) * ry * 0.86
            p.put(p.rect(fc[0] + u - 0.5, fc[1] + v - 0.5, fc[0] + u + 0.5, fc[1] + v + 0.5) & face, BRASS[5 if u - v > -3 else 3])
        for j in range(3):
            s0, s1 = K.polar(*fc, 6.6, spin + j * 60), K.polar(*fc, 6.6, spin + 180 + j * 60)
            w = p.cap(s0, s1, 0.75) & face
            p.put(R.shift(w, 0, 1) & face & ~w, IRON[2])
            p.put(w, BRASS[5])
        hub = p.ell(fc[0], fc[1], 2.7, 2.7)
        p.put(hub, BRASS[4])
        p.put(p.ell(fc[0] + 0.5, fc[1] - 0.5, 1.5, 1.5), BRASS[6])
    else:                                                            # its inner face: the tongue, lit by the fire
        face = p.poly(ring_(0.96, 0))
        p.put(face, IRON[4])
        inn = p.poly(ring_(0.72, 0))
        p.put(inn, SOOT[2])
        p.put(inn & p.poly(ring_(0.46, 0)), E[3] if heat > 0.4 else SOOT[3])
        for j in (3, 5.5, 8.5, 11):                                  # the bolts of the lower jaw
            aa = j * math.pi / 14
            u, v = dc[0] + (K.cos(aa) * ax[0] * rx + K.sin(aa) * b[0] * ry) * 0.86, dc[1] + (K.cos(aa) * ax[1] * rx + K.sin(aa) * b[1] * ry) * 0.86
            t = p.poly([(u - 1.6, v + 1), (u + 1.6, v + 1), (u + 1.1, v - 4.4), (u - 1.1, v - 4.4)])
            p.ring(t, IRON[1])
            p.put(t, IRON[5])
            p.put(t & ~R.shift(t, 0, 1), IRON[6])
    for u, v, k in coins:
        g = p.ell(u, v, 2.4, (2.4, 1.6, 0.9)[k % 3])
        p.ring(g)
        p.put(g, BRASS[5])
        p.put(g & ~R.shift(g, 0, 1), E[5])
    return p.done(True, tag)


def strongbox_frames():
    S = keyed(strongbox)
    H = (0, 1, 1, 0)
    rest = [S(lift=-3, feet=((-12, 0), (-6, 0), (7, 0), (13, 0)), eye=0, dial=90, lidded=1.0, puff=((25 - f, 14 - f * 2, 1.4 + f * 0.3),) if f in (1, 2) else (), f=f, tag="strongbox.rest") for f in range(4)]
    idle = [S(lift=-H[f], dial=(0, 20, 20, 0)[f], spin=(0, 0, 15, 15)[f], leak=(0, 0, 1, 0)[f], f=f, tag="strongbox.idle") for f in range(4)]
    walk = []
    for f in range(6):
        a, b = K.sin(f * math.pi / 3), K.cos(f * math.pi / 3)
        walk.append(S(lift=0.8 * abs(b) - 0.4, lean=4.5 * a, dial=f * 30, spin=f * 10, f=f % 4, tag="strongbox.walk",
                      feet=((-14 + 3 * b, max(0, -a) * 5), (-7 - 3 * b, max(0, a) * 3), (8 - 3 * b, max(0, a) * 3), (15 + 3 * b, max(0, -a) * 3))))
    aw = [S(x=32, lift=0, lean=-7, dial=-30, spin=20, leak=1, feet=((-14, 0), (-7, 0), (8, 0), (15, 1)), f=0, tag="strongbox.aw"),
          S(x=33, lift=1, lean=-13, dial=-90, eye=2, spin=60, ajar=14, heat=1.4, feet=((-13, 0), (-6, 0), (11, 3), (18, 6)), toes=(0, 0, -14, -14), f=1, tag="strongbox.aw"),
          S(x=35, lift=1, lean=-18, dial=-150, eye=2, spin=100, ajar=22, heat=1.8, feet=((-12, 0), (-4, 0), (13, 6), (19, 9)), toes=(0, 0, -24, -24), f=2, tag="strongbox.aw")]
    a = [S(x=32, lift=1, lean=12, dial=0, eye=2, ajar=84, heat=1.8, feet=((-18, 2), (-12, 1), (6, 0), (13, 0)), toes=(16, 16, 0, 0), f=0, tag="strongbox.a"),
         S(x=31, lift=-1, lean=15, dial=10, eye=2, ajar=0, leak=2, spin=30, feet=((-17, 1), (-11, 0), (6, 0), (12, 0)), toes=(10, 0, 0, 0), coins=((58, 34, 0), (60, 44, 1)), f=1, tag="strongbox.a"),
         S(x=33, lift=0, lean=7, dial=20, ajar=50, heat=1.2, feet=((-15, 0), (-9, 0), (7, 0), (14, 0)), f=2, tag="strongbox.a")]
    wide = ((-19, 0), (-11, 0), (12, 0), (20, 0))
    bw = [S(lift=-2, sy=0.92, sx=1.04, dial=60, feet=((-16, 0), (-8, 0), (9, 0), (17, 0)), lidded=0.2, f=0, tag="strongbox.bw"),
          S(lift=-4, sy=0.80, sx=1.12, dial=-60, eye=2, lidded=0.1, feet=wide, f=1, tag="strongbox.bw"),
          S(lift=-5, sy=0.70, sx=1.18, dial=-90, eye=2, lidded=0.1, feet=wide, spin=30, f=2, tag="strongbox.bw")]
    b = [S(lift=2, sy=1.0, sx=0.95, lean=5, dial=0, eye=2, feet=((-15, 1), (-8, 1), (6, 2), (12, 3)), toes=(24, 24, 24, 24), f=0, tag="strongbox.b"),
         S(lift=1, sy=1.0, sx=0.98, lean=0, dial=60, eye=2, feet=((-16, 0), (-8, 2), (9, 2), (17, 0)), toes=(10, 0, 0, -10), f=1, tag="strongbox.b"),
         S(lift=-4, sy=0.82, sx=1.10, lean=0, dial=90, eye=1, feet=wide, puff=((6, 58, 3), (58, 58, 3), (11, 60, 2.4), (53, 60, 2.4)), f=2, tag="strongbox.b")]
    cw = [S(lean=6, lift=0, dial=30, leak=1, spin=20, bulge=0.3, feet=((-15, 0), (-8, 0), (8, 0), (15, 0)), puff=((22, 9, 2),), f=0, tag="strongbox.cw"),
          S(x=30, lean=13, lift=0, dial=20, eye=2, leak=2, spin=60, bulge=0.9, sx=1.04, feet=((-17, 1), (-9, 0), (9, 0), (17, 0)), puff=((20, 10, 2.6), (15, 6, 2)), f=1, tag="strongbox.cw"),
          S(x=27, lean=17, lift=0, dial=10, eye=2, leak=2, spin=100, bulge=1.5, sx=1.06, feet=((-18, 3), (-10, 1), (10, 0), (18, 0)), toes=(18, 10, 0, 0), puff=((14, 12, 3.2), (8, 8, 2.6), (14, 4, 2.2)), f=2, tag="strongbox.cw")]
    c = [S(x=(28, 29, 29, 30)[f], lean=(-2, 3, 2, 4)[f], dial=(0, 20, -20, 0)[f], eye=2, ajar=(92, 84, 92, 78)[f], heat=(2.0, 1.7, 2.0, 1.4)[f], feet=((-16, 0), (-9, 0), (9, 0), (17, 0)),
           coins=(((56, 24, 0),), ((58, 32, 1),), ((55, 20, 2),), ())[f], f=f, tag="strongbox.c") for f in range(4)]
    tired = [S(x=30, lift=-4 - H[f] * 0.7, lean=7 + H[f], sy=0.96, dial=80, lidded=0.62, ajar=100 + H[f] * 4, heat=0.8 + 0.2 * H[f], feet=((-17, 0), (-9, 0), (9, 0), (16, 0)),
               coins=((58, 59, 1),), f=f, tag="strongbox.tired") for f in range(4)]
    hurt = [S(x=32, lift=1, lean=-12, dial=-90, eye=2, ajar=60, heat=1.2, feet=((-14, 0), (-7, 0), (9, 1), (17, 3)), toes=(0, 0, -10, -10), coins=((56, 18, 0), (50, 8, 1)), tag="strongbox.hurt"),
            S(x=31, lift=0, lean=-6, dial=-40, ajar=36, heat=1.0, tag="strongbox.hurt")]
    # it gives it all back; then there is nothing in it, and it shuts
    def heap(p, n, air=()):
        """n coins in front of it, and what is still in the air."""
        for i, (u, v) in enumerate(((52, 61), (57, 61), (47, 61.4), (60, 61.4), (54.5, 58.6), (50, 59), (42, 61.4), (58.5, 58.8), (53, 56.4), (46, 59.4), (56, 56.4), (54.4, 54.2))[:n]):
            g = p.ell(u, v, 2.5, 1.6)
            p.ring(g)
            p.put(g, BRASS[4 + i % 2])
            p.put(g & ~R.shift(g, 0, 1), BRASS[6])
        for u, v, t in air:
            g = p.ell(u, v, 2.4, (2.4, 1.6, 0.9)[t])
            p.ring(g)
            p.put(g, BRASS[5])
            p.put(g & ~R.shift(g, 0, 1), E[5])
        return p
    wide = dict(x=28, feet=((-16, 0), (-9, 0), (9, 0), (16, 0)))
    sunk = dict(x=27, lift=-6, lean=-7, sy=0.96, eye=0, feet=((-19, 0), (-11, 0), (10, 0), (18, 0)))
    death = told(S, S(x=34, lift=1, lean=-15, dial=-120, eye=2, ajar=80, heat=2, feet=((-13, 0), (-6, 0), (11, 3), (19, 6)), toes=(0, 0, -20, -20), coins=((56, 14, 0), (48, 5, 1), (59, 26, 2))),
                 S(**wide, lift=-3, lean=7, dial=90, eye=2, ajar=96, heat=2.0, bulge=1), heap(S(**wide, lift=0, lean=3, dial=60, eye=2, ajar=98, heat=1.8), 2, ((40, 34, 0), (48, 28, 1), (56, 33, 0), (60, 44, 2), (50, 42, 1))),
                 heap(S(**wide, lift=-1, lean=5, dial=70, eye=1, ajar=98, heat=1.3), 6, ((44, 40, 1), (53, 36, 0), (60, 46, 1))), heap(S(**wide, lift=-3, lean=7, dial=80, eye=1, ajar=98, heat=0.7, lidded=0.3), 10, ((52, 46, 0),)),
                 heap(S(**wide, lift=-4, lean=8, dial=100, eye=1, ajar=98, heat=0.0, lidded=0.3), 12), heap(S(**wide, lift=-4, lean=8, dial=-80, eye=1, ajar=98, heat=0.0, lidded=0.5), 12),
                 heap(S(**{**sunk, "lean": 0, "eye": 1}, ajar=52, heat=0.0, dial=-60, lidded=0.7), 12), heap(S(**sunk, ajar=0.0, heat=0.0, lidded=1.0), 12, ((60, 50, 1),)), heap(S(**{**sunk, "lean": -5}, ajar=0.0, heat=0.0, spin=30, lidded=1.0), 12), heap(S(**{**sunk, "lean": -6}, ajar=0.0, heat=0.0, spin=45, lidded=1.0), 12))
    return dict(enliven(S, dict(rest=rest, idle=idle, walk=walk, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death), 32, dict(sx=0.88, feet=((-10, 0), (-5, 0), (6, 0), (11, 0))),
                   (dict(dial=130.0, spin=60.0),
                    dict(dial=-70.0, spin=-50.0, leak=1),
                    dict(ajar=24.0, dial=0.0, spin=90.0, lean=3.0, eye=2),
                    dict(ajar=0.0, sy=0.95, eye=0))))


# --- Old Gantry (80x80, box 34x28 at x 40, its floor at y 60) -------------------------------------
def grab(p, c, spread, r, heat=0.0, size=1.0, deg=0.0, bite=False):
    """The claw: a brass knuckle and three fingers. spread 0 = shut .. 1 = wide; c = the middle of the knuckle."""
    q = local(c, deg, size, size)
    for side in (0, -1, 1):                                          # the middle finger hangs behind
        if side == 0:
            pts = ((0, 2), (0.6, 8), (0, 13))
            rr = dim(r)
        else:
            o = 3.5 + 7.5 * spread
            pts = ((side * 3, 1), (side * (o + 3.4), 5.4), (side * (o + 2.4), 10), (side * (1.0 + 7.0 * spread), 15.5))
            rr = r if side > 0 else r
        pts = q(*pts)
        n = len(pts) - 1
        m = R.empty(p.w, p.h)
        for i, (a, b) in enumerate(zip(pts, pts[1:])):
            m |= p.taper(a, b, 2.7 - 1.9 * i / n, 2.7 - 1.9 * (i + 1) / n)
        p.ring(m, rr[1])
        p.put(m, rr[4])
        p.put(m & ~R.shift(m, -1, 1), rr[5])
        p.put(m & ~R.shift(m, 1, -1), rr[3])
        if side:
            j = p.ell(pts[1][0], pts[1][1], 1.5, 1.5)
            p.put(j, BRASS[5])
        if heat:
            p.put(m & p.ell(pts[-1][0], pts[-1][1], 3.0, 3.6), E[3 if heat < 1 else 4])
    k = p.poly(q((-5, -3), (5, -3), (6.4, 0.6), (4.6, 4), (-4.6, 4), (-6.4, 0.6)))
    p.plate(k, BRASS, 4, 1, 1)
    p.put(k & p.poly(q((-7, 1.6), (7, 1.6), (7, 5), (-7, 5))), BRASS[3])


def links(p, a, b, r=IRON):
    """Three or more heavy links from a to b."""
    d = math.hypot(b[0] - a[0], b[1] - a[1])
    n = max(1, int(round(d / 4.2)))
    for i in range(n + 1):
        t = i / n
        c = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
        m = p.ell(c[0], c[1], 2.4 if i % 2 == 0 else 1.2, 2.7)
        p.ring(m, INK)
        p.put(m, r[4])
        p.put(m & ~R.shift(m, -1, 0), r[5])
        if i % 2 == 0:
            p.put(p.rect(c[0] - 0.5, c[1] - 1, c[0] + 0.4, c[1] + 0.6) & m, r[1])


def gantry(x=40, y=60, lean=0.0, sway=(0, 14), spread=0.35, eye=1, heat=1.0, look=(0, 0), lid=0.0, spin=0, cheek=0.0, trolley=(0, 0, 0), cdeg=0.0, claw_heat=0.0,
           tuck=False, puff=(), hold=0, arms=(0, 0), f=0, tag="", ground=False, sparks=()):
    """y: the cab's floor; sway: the claw's knuckle from the middle of the cab's floor; hold: a hot ingot in it;
    trolley: (dx, dy, tilt) of the wheels on top; look: where the eye turns; arms: droop of the two side lamps' jibs."""
    p = F(80, 80)
    for a in puff:
        p.steam(*a, soft=True)
    q0 = local((x, y), lean)
    q = lambda *pts: q0(*[(u, -v * 0.88) for u, v in pts])           # noqa: E731
    # chain and claw below
    kn = (x + sway[0], y + sway[1])
    if not tuck:
        links(p, q((0, 1))[0], (kn[0], kn[1] - 4))
    if hold:
        g = p.poly(local((kn[0], kn[1] + 10), cdeg)((-4.6, 3.6), (-3.4, -3.4), (3.4, -3.4), (4.6, 3.6)))
        p.ring(g, E[1])
        p.put(g, E[4 if hold == 1 else 5])
        p.put(g & ~R.shift(g, 0, 1), E[5 if hold == 1 else 6])
        p.put(g & ~R.shift(g, 0, -1), E[3])
    grab(p, kn, spread, IRON, claw_heat, 1.22, cdeg)
    # the trolley: a yoke and two flanged wheels
    tq0 = local((q((0, 28))[0][0] + trolley[0], q((0, 28))[0][1] + trolley[1]), lean * 0.4 + trolley[2])
    tq = lambda *pts: tq0(*[(u, -v) for u, v in pts])                # noqa: E731
    for u in (-12.5, 12.5):                                          # flanged wheels, half sunk in the beam
        c = tq((u, 10.5))[0]
        w = p.ell(c[0], c[1], 6.0, 6.0)
        p.ring(w, IRON[1])
        p.tone(w, IRON, p.ball_t(c[0], c[1], 6, 6), outline=False, th=(0.2, 0.42, 0.72, 2))
        h = p.ell(c[0], c[1], 3.8, 3.8)
        p.put(h, SOOT[2])
        for j in range(2):
            a, b = K.polar(*c, 3.4, spin + j * 90), K.polar(*c, 3.4, spin + 180 + j * 90)
            p.put(p.line((a[0] - 0.5, a[1] - 0.5), (b[0] - 0.5, b[1] - 0.5)) & h, IRON[5])
        p.put(p.ell(c[0], c[1], 1.4, 1.4), BRASS[5])
    p.plate(p.poly(tq((-6, -3), (-8, 5), (8, 5), (6, -3))), IRON, 3, 1, 0)
    bm = p.poly(tq((-22, 3.6), (-22, 8.4), (22, 8.4), (22, 3.6), (18, 2.4), (-18, 2.4)))
    p.plate(bm, SOOT, 5, 1, 2)
    for u in (-19, -6, 5, 18):
        c = tq((u, 6.4))[0]
        p.put(p.rect(c[0], c[1], c[0] + 1, c[1] + 1) & bm, BRASS[5])
    # counterweight behind, winch drum in front: the shoulders of the thing
    cw = p.poly(q((-22, 21), (-15, 22), (-15, 6), (-20, 5), (-23, 9)))
    p.plate(cw, SOOT, 4, 1, 1)
    p.put(cw & p.poly(q((-30, 13), (-10, 14), (-10, 11.6), (-30, 10.6))), BRASS[4])
    # the cab
    whole = q((-17, 3), (-17.6, 23), (-13, 28), (12, 28), (17.6, 22), (18.6, 9), (14, 1), (-13, 0))
    m = p.poly(whole)
    p.ring(m)
    p.put(m, IRON[4])
    p.put(m & p.poly(q((-19, -2), (-19, 30), (-9, 30), (-10, -2))), IRON[3])
    p.put(m & p.poly(q((-19, -2), (20, -2), (20, 5.4), (-19, 5.4))), IRON[2])
    p.put(m & p.poly(q((9, 30), (20, 30), (20, 6), (15, 6), (15, 21))), IRON[5])
    st = m & p.poly(q((-19, 24.4), (20, 24.4), (20, 21.2), (-19, 21.2)))
    p.put(st, BRASS[4])
    p.put(st & ~R.shift(st, 0, -1), BRASS[3])
    p.put(st & p.poly(q((4, 26), (20, 26), (20, 20), (4, 20))) & R.shift(st, 0, -1), BRASS[5])
    p.rivets([q((u, 23))[0] for u in (-14, -8, 9, 14)], BRASS, 6)
    p.rivets([q((-13.4, v))[0] for v in (17, 10)], IRON, 5)
    seam_ = p.line(*q((-9.6, 20), (-10, 1))) & m
    p.put(seam_, IRON[1])
    # a roof lip like a cap's brim, over the eye
    # the furnace eye
    c = q((5.4, 11.6))[0]
    d = p.ell(c[0], c[1], 8.0, 7.6)
    p.ring(d & m | d, IRON[1])
    p.tone(d, BRASS, p.ball_t(c[0], c[1], 8.0, 7.6), outline=False, th=(0.2, 0.42, 0.72, 2))
    g = p.ell(c[0], c[1], 5.8, 5.4)
    p.put(R.dilate(g) & d, BRASS[1])
    p.fire(g, heat if eye else 0.1, f)
    if not eye:
        p.put(g, IRON[3])
        p.put(g & p.rect(c[0] - 9, c[1] + 2, c[0] + 9, c[1] + 2), IRON[1])
        p.put(g & p.rect(c[0] - 3, c[1] + 3, c[0] + 3, c[1] + 3), E[2])
    else:
        i = p.ell(c[0] + look[0], c[1] + look[1], 2.7 if eye == 1 else 1.9, 3.4 if eye == 1 else 4.4) & g
        p.put(i, E[1])
        p.put(p.ell(c[0] + look[0] + 0.6, c[1] + look[1] - 1.2, 1.2, 1.2) & i, E[6])
    if lid > 0:
        X, Y = R.grid(80, 80)
        l = g & (Y < c[1] - 5.4 + 10.8 * lid)
        p.put(l, IRON[3])
        p.put(l & ~R.shift(l, 0, -1), IRON[1])
    br = p.poly(q((-5.0, 22), (-5.4, 19.4), (4, 17.6 - (1.6 if eye == 2 else 0)), (17.6, 15.0 - (1.0 if eye == 2 else 0)), (19, 19.4), (13, 22.4)))
    p.plate(br, IRON, 5, 1, 2)
    # its fairlead: the lip the chain runs through
    fl = p.poly(q((-6, 2), (-4.4, -2.6), (4.4, -2.6), (6, 2)))
    p.plate(fl, BRASS, 4, 1, 1)
    for u, v in sparks:
        p.put(p.rect(u, v, u + 1, v + 1), E[5])
    return p.done(ground, tag)


def gantry_frames():
    G = keyed(gantry)
    H = (0, 1, 2, 1)
    rest = [G(y=54 + (H[f] > 1), sway=(0, 4), tuck=True, spread=0.0, eye=0, lid=0.0, f=f, tag="gantry.rest") for f in range(4)]
    idle = [G(y=53 + (H[f] > 0), sway=((-3, -1, 3, 1)[f], 6 - (H[f] > 0)), cdeg=(6, 2, -6, -2)[f], spread=0.3 + 0.06 * H[f], look=((0, 0), (1, 0), (2, 0), (1, 0))[f], f=f, tag="gantry.idle") for f in range(4)]
    aw = [G(y=53, sway=(0, 6), spread=0.6, look=(0, 2), f=0, tag="gantry.aw"),
          G(y=49, sway=(0, 5), tuck=True, spread=0.9, eye=2, look=(0, 2), heat=1.4, f=1, puff=((14, 28, 2.4), (66, 28, 2.4)), tag="gantry.aw"),
          G(y=45, sway=(0, 4), tuck=True, spread=1.15, eye=2, look=(0, 2.4), heat=1.9, claw_heat=1, f=2, puff=((10, 24, 3), (70, 24, 3), (6, 18, 2), (74, 18, 2)), tag="gantry.aw")]
    a = [G(y=44, sway=(0, 0), tuck=True, spread=0.75, eye=2, heat=1.9, look=(0, 3), claw_heat=1, f=0, tag="gantry.a"),
         G(y=44, sway=(0, 1), tuck=True, spread=1.1, eye=2, heat=1.6, look=(0, 3), f=1, trolley=(0, 1, 0), sparks=((14, 54), (64, 53), (10, 47), (68, 46), (20, 57), (58, 57)), tag="gantry.a"),
         G(y=42, sway=(0, 2), tuck=True, spread=0.95, heat=1.0, look=(0, 2), lean=3, f=2, tag="gantry.a")]
    bw = [G(y=54, sway=(3, 6), cdeg=-10, spread=0.2, hold=1, look=(1, 1), f=0, tag="gantry.bw"),
          G(y=54, lean=7, sway=(12, 6), cdeg=-38, spread=0.2, hold=1, eye=2, heat=1.4, look=(2, 1), f=1, tag="gantry.bw"),
          G(y=53, lean=12, sway=(19, 1), cdeg=-62, spread=0.2, hold=2, eye=2, heat=1.9, look=(3, 1), claw_heat=0.5, f=2, tag="gantry.bw")]
    b = [G(y=52, lean=-9, sway=(-8, 6), cdeg=36, spread=1.0, eye=2, heat=1.8, look=(-1, 0), f=0, tag="gantry.b"),
         G(y=52, lean=-4, sway=(-11, 5), cdeg=44, spread=0.9, eye=2, heat=1.4, f=1, tag="gantry.b"),
         G(y=54, lean=2, sway=(3, 5), cdeg=-10, spread=0.5, f=2, tag="gantry.b")]
    cw = [G(x=39, y=54, lean=-6, sway=(-5, 5), cdeg=18, spread=0.15, hold=1, spin=20, look=(1, 0), f=0, tag="gantry.cw"),
          G(x=38, y=54, lean=-14, sway=(-12, 6), cdeg=34, spread=0.15, hold=1, spin=50, eye=2, heat=1.4, look=(2, 0), f=1, puff=((67, 17, 2.4),), tag="gantry.cw"),
          G(x=37, y=54, lean=-20, sway=(-15, 3), cdeg=46, spread=0.15, hold=2, spin=80, eye=2, heat=1.9, look=(3, 0), f=2, puff=((66, 14, 3), (72, 10, 2.4)), tag="gantry.cw")]
    c = [G(x=40, y=53, lean=13, sway=((-12, 5), (-9, 5), (-12, 5), (-8, 5))[f], cdeg=(34, 24, 34, 20)[f], spread=(0.9, 0.2, 0.9, 0.3)[f], hold=(0, 1, 0, 1)[f], spin=30 * f, eye=2, heat=1.7, look=(3, 0),
           sparks=(((18, 12), (12, 15)), ((15, 13),), ((19, 13), (11, 11)), ((14, 15),))[f], f=f, tag="gantry.c") for f in range(4)]
    tired = [G(y=44, lean=9 + H[f], sway=(-2, 1), tuck=True, spread=0.95, heat=0.35 + 0.1 * H[f], lid=0.55, look=(1, 3), trolley=(1, 0, -12), f=f,
               puff=((60 + f, 14 - f * 2, 1.6 + 0.4 * f),), tag="gantry.tired") for f in range(4)]
    hurt = [G(y=52, lean=-15, sway=(8, 6), cdeg=-24, spread=1.0, heat=0.7, lid=0.4, look=(-2, -1), trolley=(0, 0, 12), sparks=((60, 30), (64, 24)), tag="gantry.hurt"),
            G(y=54, lean=-7, sway=(4, 5), cdeg=-12, spread=0.7, heat=0.9, lid=0.2, look=(-1, 0), trolley=(0, 0, 5), tag="gantry.hurt")]
    # it lets go: the cab drops, and its whole chain comes down after it
    def chained(p, top, low, pile):
        """Chain still falling between rows top and low, and what of it lies beside the cab."""
        for i in range(pile):
            u, v = ((58, 57), (64, 57), (70, 57), (61, 53.6), (67, 53.4), (64, 50))[i]
            links(p, (u - 3, v + 0.4 * (i % 2)), (u + 3, v - 0.6 * (i % 2)))
        if top is not None:
            links(p, (64, top), (64, low))
        return p
    down = dict(x=36, tuck=True, sway=(-17, -9), cdeg=86, spread=0.12, lean=9, trolley=(-1, 1, -14))
    death = told(G, G(y=48, lean=-19, sway=(9, 6), cdeg=-20, spread=1.2, eye=2, heat=2.0, trolley=(-2, -2, 16), sparks=((60, 20), (66, 26), (57, 14))), 0.55,
                 G(y=43, lean=14, sway=(-3, 1), tuck=True, spread=1.1, heat=1.2, eye=2, trolley=(3, 0, -18)), chained(G(**{**down, "lean": 12, "cdeg": 20, "sway": (-6, 2)}, y=48, heat=1.0, eye=2), 6, 19, 0),
                 chained(G(**{**down, "trolley": (0, -6, -20)}, y=59, heat=1.6, eye=2, sparks=((60, 44), (66, 50), (10, 46), (5, 52))), 5, 34, 0), chained(G(**down, y=57.4, heat=1.0), 5, 50, 2), chained(G(**down, y=58, heat=0.9, lid=0.3), 16, 48, 4),
                 chained(G(**down, y=58, heat=0.7, lid=0.45, look=(1, 1)), 34, 46, 5), chained(G(**down, y=58, heat=0.5, lid=0.6, look=(1, 2)), None, 0, 6), chained(G(**down, y=58, heat=0.3, lid=0.8, look=(1, 2)), None, 0, 6), chained(G(**down, y=58, eye=0), None, 0, 6))
    return dict(enliven(G, dict(rest=rest, idle=idle, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death), 40, dict(spread=0.2, lean=0.0, sway=(0, 6), arms=(6, 6)),
                   (dict(look=(-3, 0), sway=(-6, 7), cdeg=12.0),
                    dict(look=(3, 1), sway=(8, 7), cdeg=-14.0, spread=0.9),
                    dict(look=(3, 1), sway=(9, 7), cdeg=-16.0, spread=0.1),
                    dict(look=(0, 0), sway=(0, 7), lid=0.8))))


# --- what they throw, drop and leave -------------------------------------------------------------
def _clinker(f):
    p = F(16, 16)
    q = local((8, 8), f * 90)
    m = p.poly(q((-5.6, -1.4), (-3.4, -5.0), (1.2, -5.6), (5.2, -3.0), (5.6, 1.6), (2.8, 5.2), (-2.4, 5.0), (-5.2, 2.6)))
    p.form(m, COAL, 0.12, radius=3, cuts=(0.2, 0.42, 0.7, 0.98))
    for a, b in (((-3.4, -1.6), (0.2, 0.4)), ((0.2, 0.4), (1.4, -3.4)), ((0.2, 0.4), (2.6, 3.0))):
        a, b = q(a, b)
        p.put(p.line((a[0] - 0.5, a[1] - 0.5), (b[0] - 0.5, b[1] - 0.5)) & m, E[4])
    c = q((0.2, 0.4))[0]
    p.put(p.rect(c[0] - 1, c[1] - 1, c[0], c[1]) & m, E[5])
    return p.done(False, "clinker")


def _gob(f):
    p = F(16, 16)
    w, h = ((5.4, 5.0), (4.9, 5.6), (5.4, 5.0), (5.9, 4.6))[f]
    m = p.ell(8, 8, w, h) | p.ell(*((4, 11), (4.4, 4.2), (11.6, 4.4), (11.8, 11.4))[f], 1.9, 1.9)
    p.ring(m, SOOT[1])
    p.put(m, E[3])
    p.put(p.ell(8.5, 7.5, w - 1.2, h - 1.2), E[4])
    p.put(p.ell(9, 6.8, w - 2.6, h - 2.8), E[5])
    p.put(p.ell(9.6, 6.2, 1.5, 1.3), E[6])
    c = ((5, 5), (10, 11), (6, 11), (4, 8))[f]                       # a scrap of crust turning on it
    p.put(p.rect(c[0], c[1], c[0] + 2, c[1] + 1) & m, SOOT[3])
    return p.done(False, "gob")


def warn_line(p, x0, x1, floor, k, h=3):
    """The warm mark on the floor: as wide as the danger, brightest at its ends."""
    n = x1 - x0
    p.put(p.poly([(x0, floor), (x0 + 3, floor - h), (x1 - 3, floor - h), (x1, floor)]), E[2 + k])
    p.put(p.rect(x0 + 1, floor - 1, x1 - 2, floor - 1), E[3 + k])
    for a, b in ((x0, x0 + n // 6), (x1 - 1 - n // 6, x1 - 1)):
        p.put(p.rect(a, floor - 1, b, floor - 1) | p.rect(a + (2 if a == x0 else 1), floor - 2, b - (1 if a == x0 else 2), floor - 2), E[4 + k])


def _pool_warn(f):
    p = F(48, 16)
    warn_line(p, 2, 46, 15, f, 3)
    for x in ((13, 24, 34), (15, 23, 32))[f]:                        # the first drops
        p.put(p.poly([(x - 1.5, 11), (x, 6 - f), (x + 1.5, 11)]), E[4 + f])
    return p.rgba


def _pool(f):
    p = F(48, 16)
    m = p.blob([(2, 15), (4, 12.4), (11, 11.2), (19, 10.4), (29, 10.2), (37, 11.2), (44, 12.6), (46, 15)]) & p.rect(0, 0, 47, 14)
    p.ring(m, SOOT[1])
    p.put(m, E[3])
    p.put(p.blob([(8, 15), (12, 12.4), (24, 11.2), (36, 12.6), (40, 15)]) & m, E[4])
    p.put(p.blob([(15 + f % 2, 14.4), (20, 12.4), (28, 12.2), (33 - f % 2, 14.4)]) & m, E[5])
    for x0, x1 in ((3, 8), (40, 45), (12 + f, 15 + f), (31 - f, 35 - f)):    # crust drifting in from the edges
        p.put(p.rect(x0, 13, x1, 14) & m, SOOT[3])
        p.put(p.rect(x0, 13, x1, 13) & m, SOOT[4])
    for x, k in ((14, 0), (25, 2), (35, 1)):                         # bubbles and little flames
        t = (f + k) % 4
        if t < 3:
            h = (3, 5, 3)[t]
            fl = p.poly([(x - 2, 12), (x - 0.4 + t * 0.4, 11 - h), (x + 2, 12)])
            p.ring(fl & ~m, E[2])
            p.put(fl, E[4])
            p.put(p.rect(x - 1, 10, x, 11), E[5])
        else:
            p.put(p.ell(x, 11, 2, 1.8), E[5])
    return p.done(False, "pool")


def _spark(f):
    p = F(16, 16)
    r = (6.4, 5.4, 6.4, 5.8)[f]
    pts = []
    for i in range(8):
        pts.append(K.polar(8, 8, r if i % 2 == 0 else 2.6, i * 45 + (0, 22, 45, 68)[f]))
    m = p.poly(pts)
    p.ring(m, E[1])
    p.put(m, E[4])
    p.put(p.ell(8, 8, 3.2, 3.2) & m, E[5])
    p.put(p.ell(8, 8, 1.9, 1.9) & m, E[6])
    return p.done(False, "spark")


def _hot_coin(f):
    p = F(16, 16)
    w = (5.4, 3.8, 1.6, 3.8)[f]
    m = p.ell(8, 8, w, 5.4)
    p.ring(m, E[1])
    p.put(m, E[4])
    p.put(p.ell(8.4, 7.6, w - 1, 4.4) & m, E[5])
    if w > 3:
        p.put(p.rect(8 - (1 if f == 0 else 0), 6, 8, 9), E[3])
        p.put(p.rect(8 + w * 0.4, 4, 8 + w * 0.4 + 0.9, 5) & m, E[6])
    else:
        p.put(p.rect(8, 4, 8, 11) & m, E[6])
    return p.done(False, "hot_coin")


def _wave(f, kind):
    """A low wave running to the right: a curling crest of dust with what broke loose riding on it."""
    p = F(24, 16)
    h = (9, 10.4, 11, 10)[f]
    m = p.blob([(1, 15.6), (6, 12.4), (11, 15 - h * 0.8), (17, 15 - h), (21, 16 - h), (20, 19 - h), (22.4, 15.6)]) & p.rect(0, 0, 23, 14)
    r = SOOT if kind == "coins" else IRON
    p.ring(m)
    p.put(m, r[3])
    p.put(m & ~p.blob([(1, 17), (8, 13.6), (13, 17 - h * 0.7), (18, 18 - h), (19, 22 - h), (20, 17)]), E[4])
    p.put(m & ~R.shift(m, -1, 1), E[5])
    p.put(m & p.rect(0, 14, 23, 14), r[2])
    for i in range(3):
        t = (f + i * 1.4) % 4 / 4
        x, y = 5 + i * 5.4 + t * 2, 12.4 - i * 1.4 - 2.4 * K.sin(math.pi * t)
        if kind == "coins":
            g = p.ell(x, y, 2.3, (2.3, 1.5, 0.9, 1.5)[(f + i) % 4])
            p.ring(g, SOOT[1])
            p.put(g, BRASS[5])
            p.put(g & ~R.shift(g, 0, 1), BRASS[6])
        else:
            q = local((x, y), f * 45 + i * 60)
            g = p.poly(q((-2.4, -1), (0.6, -2.4), (2.6, 0.4), (0, 2.2)))
            p.ring(g, IRON[1])
            p.put(g, IRON[5])
            p.put(g & ~R.shift(g, 0, -1), IRON[4])
    return p.done(False, "wave")


def _ingot_warn(f):
    p = F(16, 24)
    warn_line(p, 1, 15, 23, f, 3)
    y = 13 + f
    p.put(p.poly([(4, y), (12, y), (8, y + 5)]), E[4 + f])           # it comes from above
    p.put(p.poly([(6, y), (10, y), (8, y + 2.6)]), E[2])
    return p.rgba


def _ingot(f):
    p = F(16, 24)
    for x, a, b in (((4, 3, 12), (8, 1, 12), (12, 5, 12)), ((5, 5, 12), (8, 3, 12), (11, 1, 12)))[f]:
        p.put(p.poly([(x - 1.2, b), (x, a), (x + 1.2, b)]), E[3])
        p.put(p.rect(x - 0.6, (a + b) / 2, x, b), E[4])
    m = p.poly([(3.4, 12), (12.6, 12), (14.4, 21.6), (1.6, 21.6)])
    p.ring(m, SOOT[1])
    p.put(m, E[4])
    p.put(m & p.rect(0, 12, 15, 14), E[5])
    p.put(m & p.rect(6, 12, 11, 12), E[6])
    p.put(m & p.rect(0, 20, 15, 22), E[3])
    p.put(p.poly([(5.6, 16), (10.4, 16), (11, 19), (5, 19)]), E[3 if f else 5])
    return p.done(False, "ingot")


def fx(**kinds):
    return lambda: {name: [pixels(getattr(d(f), "rgba", d(f))) for f in range(n)] for name, (d, n) in kinds.items()}


ENEMIES = {"grist": rows(grist_frames), "slagwife": rows(slagwife_frames), "wheeze": rows(wheeze_frames),
           "strongbox": rows(strongbox_frames), "gantry": rows(gantry_frames)}
ENEMY_FX = {"grist_clinker": fx(fly=(_clinker, 4)), "slagwife_gob": fx(fly=(_gob, 4)), "slagwife_pool": fx(warn=(_pool_warn, 2), burn=(_pool, 4)),
            "wheeze_spark": fx(fly=(_spark, 4)), "strongbox_wave": fx(roll=(lambda f: _wave(f, "coins"), 4)), "strongbox_ember": fx(fly=(_hot_coin, 4)),
            "gantry_wave": fx(roll=(lambda f: _wave(f, "iron"), 4)), "gantry_ingot": fx(warn=(_ingot_warn, 2), fall=(_ingot, 2))}
