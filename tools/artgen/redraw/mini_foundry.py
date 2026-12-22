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
    S = slagwife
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
          S(squash=0.89, lean=-7, head=(-1, 0, -6), grip=(15, 31), deg=-88, fwd=20, back=16, hands=(0, -8), lheat=2, load=1.5, eye=2, f=1, tag="slagwife.bw"),
          S(squash=0.85, lean=-10, head=(-1, 0, -10), grip=(13, 31), deg=-98, fwd=21, back=18, hands=(0, -9), lheat=2, load=2.0, heat=2, eye=2, mouth=1, f=2, tag="slagwife.bw")]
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
    last = S(squash=0.72, wide=1.14, lean=16, head=(3, 4, 18), grip=(19, 16), deg=30, fwd=15, back=18, hands=(-7, 0), tilt=30, load=0, heat=2, eye=0, mouth=2, tag="slagwife.death")
    skirt = last.poly([(0, 51), (14, 47), (21, 52), (29, 47), (37, 53), (46, 48), (54, 53), (60, 64), (0, 64)])
    parts = ((None, 3, 10, 1), (last.poly([(0, 20), (33, 20), (29, 36), (34, 50), (0, 50)]), -7, -24, 0), (skirt, 0, 0, 0), (skirt & last.poly([(0, 40), (20, 47), (17, 64), (0, 64)]), -4, -12, 0),
             (last.poly([(54, 48), (62, 45), (80, 50), (80, 64), (56, 64)]), 1, 0, 0), ((49, 31, 9.4) , 6, 74, 6), ((45, 24, 5.5), -13, -160, 14))
    death = [S(lean=-18, sway=-4, head=(-2, 1, -20), grip=(13, 28), deg=-70, fwd=26, back=9, hands=(-3, 5), tilt=-34, load=0.3, heat=2, eye=2, mouth=3, tag="slagwife.death"),
             last, *fall_apart(last, parts, FL, tag="slagwife")]
    return dict(rest=rest, idle=idle, walk=walk, a_windup=aw, a=a, b_windup=bw, b=b, c_windup=cw, c=c, tired=tired, hurt=hurt, death=death)


ENEMIES = {"grist": rows(grist_frames), "slagwife": rows(slagwife_frames)}
ENEMY_FX = {}
