"""The mini-bosses of the Cinderworks: Foreman Grist, the Slagwife, Wheeze, the Strongbox and Old Gantry
(docs/MINIBOSSES.md). Each is one painter with a pose; facing right, feet on the sheet's anchor row."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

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
    G = grist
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
    last = G(drop=8, lean=10, feet=((-10, 0), (12, 0)), sh=(24, 14), sdeg=30, fist=(-18, 12), head=(2, -1, 14), needle=-120, dial=1, hat=(2, 2, 16), heat=1.3, tag="grist.death")
    low = last.poly([(0, 47), (22, 49), (30, 53), (38, 50), (46, 55), (60, 53), (60, 64), (0, 64)])
    parts = ((None, 0, 6, 0), (low, 0, 0, 0), ((23, 41, 8.5), -6, -70, 0), ((17, 52, 6), -9, -90, 0), ((49, 41, 6.5), 3, 60, 9), ((42, 34.5, 9), 7, 94, 0),
             ((68, 54, 12.5), 0, 0, 0), ((53, 22, 9.5), 14, 62, 13))
    death = [G(drop=-1, lean=-17, feet=((-10, 0), (9, 2)), sh=(23, 38), sdeg=-20, fist=(-25, 38), head=(-1, 1, -16), needle=95, dial=2, hat=(-2, 4, -14), heat=1.8, tag="grist.death"),
             last, *fall_apart(last, parts, FL, tag="grist")]
    return dict(rest=rest, idle=idle, walk=walk, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death)


ENEMIES = {"grist": rows(grist_frames)}
ENEMY_FX = {}
