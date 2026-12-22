"""The rare foes of the Cinderworks (32x32, feet on the last row, facing right): the Cinder Stoat (runs), the Cold
Coal (hides in a heap of coal) and the Ratchet Hen (calls the others). See docs/MINIBOSSES.md."""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .mini_foundry_kit import ASH, BRASS, CLAY, COAL, E, INK, IRON, SOOT, F, dim, fall_apart, local, rows

FL = 31
FUR = dict(zip(range(1, 7), K.ramp("151022", "2a2236", "453a50", "655563", "8f7c78", "bba797")))


# --- Cinder Stoat (box 20x12) --------------------------------------------------------------------
def cog(p, x, y, r, rot=0.0):
    m = p.ell(x, y, r, r)
    for i in range(6):
        a = K.polar(x, y, r + 0.5, rot + i * 60)
        m |= p.ell(a[0], a[1], 0.85, 0.85)
    p.ring(m)
    p.put(m, BRASS[5])
    p.put(m & ~R.shift(m, -1, 1), BRASS[6])
    p.put(m & ~R.shift(m, 0, -1), BRASS[3])
    p.put(p.rect(x - 0.5, y - 0.5, x + 0.4, y + 0.4), INK)


def stoat(rump=(8.6, 25), mid=(14, 22.6), sh=(19.4, 23.6), head=(24, 19.4), hdeg=0.0, feet=((8, 31), (11, 31), (18, 31), (21, 31)), tail=((4, 23), (1.6, 17)),
          spin=0.0, eye=1, embers=1, has=True, loose=None, ear=0.0, tag=""):
    p = F(32, 32)
    fit = lambda v: (3.2 + (v[0] - 1.6) * 0.86, v[1])                # noqa: E731  room for the cog and the tail's ember
    rump, mid, sh, head = fit(rump), fit(mid), fit(sh), fit(head)
    feet, tail = [fit(v) for v in feet], [fit(v) for v in tail]
    hips = ((rump[0] - 0.4, rump[1] + 1), (rump[0] + 1.6, rump[1] + 1), (sh[0] - 1, sh[1] + 1), (sh[0] + 1, sh[1] + 1))
    for i in (1, 3):                                                 # the far legs
        m = p.taper(hips[i], (feet[i][0], feet[i][1] - 1.2), 1.7, 1.1)
        p.ring(m)
        p.put(m, FUR[2])
    t = K.spline([rump, *tail], closed=False, steps=5)
    m = R.empty(32, 32)
    n = len(t) - 1
    for i, (a, b) in enumerate(zip(t, t[1:])):
        w = 1.0 + 0.9 * K.sin(math.pi * min(1.0, i / n * 1.05))
        m |= p.taper(a, b, w, w)
    p.ring(m)
    p.put(m, FUR[3])
    p.put(m & ~R.shift(m, 0, 1), FUR[4])
    c = t[-1]
    tip = p.ell(c[0], c[1], 1.7, 1.9)
    p.ring(tip)
    p.put(tip, E[4] if embers else SOOT[4])
    if embers > 1:
        p.put(p.ell(c[0], c[1], 1.1, 1.1), E[5])
    for i in (0, 2):
        m = p.taper(hips[i], (feet[i][0], feet[i][1] - 1.4), 2.1, 1.2) | p.rect(feet[i][0] - 1, feet[i][1] - 2, feet[i][0] + 1, feet[i][1] - 1)
        p.ring(m)
        p.put(m, FUR[3])
    neck = (head[0] - 1.6, head[1] + 1.4)
    line = K.spline([rump, mid, sh, neck], closed=False, steps=6)
    m = R.empty(32, 32)
    n = len(line) - 1
    for i, (a, b) in enumerate(zip(line, line[1:])):
        w = 2.9 if i < n * 0.62 else 2.3
        m |= p.taper(a, b, w, w)
    p.ring(m)
    p.put(m, FUR[3])
    p.put(m & ~R.shift(m, 0, -1), FUR[2])
    p.put(m & ~R.shift(m, 0, 1), FUR[5])
    p.put(m & ~R.shift(m, 0, 2) & R.shift(m, 0, 1), FUR[4])
    for i in range(1, n - 1, 3):                                     # embers down the spine
        a = line[i]
        x, y = math.floor(a[0]), math.floor(a[1] - 2.7)
        while 0 <= y < 31 and not m[y, min(31, max(0, x))]:
            y += 1
        p.put(p.rect(x, y, x + 1, y), E[5] if embers > 1 else E[4] if embers else SOOT[4])
        p.put(p.rect(x, y + 1, x + 1, y + 1) & m, E[3] if embers else SOOT[3])
    q = local(head, hdeg)
    e = p.ell(*q((-2.2, -3.2 + ear))[0], 1.7, 1.9)
    p.ring(e)
    p.put(e, FUR[4])
    h = p.blob(q((-3.8, -0.2), (-2.8, -3.2), (0.6, -3.4), (3.0, -1.4), (5.6, 0.2), (5.0, 1.9), (0.8, 2.8), (-3.0, 2.4)))
    p.ring(h)
    p.put(h, FUR[4])
    p.put(h & ~R.shift(h, 0, 1), FUR[5])
    p.put(h & p.poly(q((-1, 1), (6, 1), (6, 4), (-3, 4))), ASH[5])    # a pale chin
    n_ = q((4.8, 0.0))[0]
    p.put(p.rect(n_[0], n_[1], n_[0], n_[1]), INK)
    x, y = (math.floor(v) for v in q((0.9, -0.9))[0])
    if eye == 0:
        p.put(p.rect(x - 1, y + 1, x + 1, y + 1), INK)
    else:
        p.put(p.rect(x - (eye == 2), y - (eye == 2), x + 1, y + 1), E[5])
        p.put(p.rect(x + 1, y, x + 1, y), INK)
    if has:
        c = q((4.4, 4.2))[0]
        cog(p, c[0], c[1], 1.8, spin)
    if loose:
        cog(p, min(loose[0], 27.4), loose[1], 1.9, spin)
    return p.done(True, tag)


def stoat_frames():
    S = stoat
    B = (0, 1, 1, 0)
    idle = [S(mid=(14, 22.4 - B[f] * 0.6), head=(23.6, 17 + B[(f + 3) % 4]), hdeg=(0, 0, 6, 6)[f], tail=((4, 22), ((1.8, 16), (2.4, 15), (3.6, 15), (2.6, 16))[f]), embers=(1, 1, 2, 1)[f], ear=(0, 0, 0, 1)[f],
              tag="stoat.idle") for f in range(4)]
    run = (dict(rump=(6.6, 25), mid=(13, 23.8), sh=(20, 24.2), head=(25, 21), feet=((3, 30), (5, 31), (25, 30), (27, 29)), tail=((3.4, 22.4), (1.8, 18.6))),
           dict(rump=(7.4, 24.4), mid=(13.4, 22), sh=(20, 24.4), head=(25, 21.6), hdeg=6, feet=((7, 29), (9, 28), (22, 31), (24, 31)), tail=((3.4, 21), (1.8, 17))),
           dict(rump=(9, 23.4), mid=(14, 18.6), sh=(19.4, 23), head=(24, 21), hdeg=10, feet=((12, 29), (14, 30), (18, 31), (20, 31)), tail=((4, 21.6), (1.8, 19))),
           dict(rump=(10.4, 24), mid=(14.6, 17.8), sh=(19, 22.6), head=(23.6, 20), hdeg=4, feet=((16, 31), (18, 31), (15, 30), (17, 29)), tail=((5, 23.6), (1.8, 23))),
           dict(rump=(9, 24.6), mid=(14, 20), sh=(19.8, 22), head=(24.6, 18.8), hdeg=-6, feet=((13, 31), (15, 31), (21, 28), (23, 27)), tail=((4, 25), (1.8, 25))),
           dict(rump=(7.4, 25), mid=(13, 22.2), sh=(20, 22.8), head=(25.2, 19.4), hdeg=-4, feet=((7, 31), (9, 31), (25, 28), (27, 27)), tail=((3.4, 24.4), (1.8, 22))))
    move = [S(**k, spin=f * 20, embers=2 if f % 3 == 0 else 1, tag="stoat.move") for f, k in enumerate(run)]
    act = [S(rump=(12, 26), mid=(13.6, 21), sh=(15.6, 16.4), head=(19, 11.4), hdeg=0, feet=((11, 31), (14, 31), (20, 20), (21, 18)), tail=((6, 28.4), (3, 25)), eye=2, embers=2, ear=-0.6, tag="stoat.act"),
           S(rump=(12, 26), mid=(13, 20), sh=(14.2, 14.4), head=(17.4, 9), hdeg=-8, feet=((11, 31), (14, 31), (19, 18), (20, 16)), tail=((6, 28), (3, 21)), eye=2, embers=2, ear=-1, tag="stoat.act"),
           S(rump=(8, 24.6), mid=(12.6, 20.4), sh=(17, 24), head=(21.4, 22), hdeg=8, feet=((8, 31), (10, 31), (20, 31), (22, 31)), tail=((3.6, 20), (3, 14)), eye=2, embers=2, ear=1.4, tag="stoat.act")]
    hurt = [S(mid=(14, 19), rump=(8, 23), sh=(18.6, 21), head=(21.4, 15.6), hdeg=-34, feet=((5, 28), (8, 29), (22, 27), (24, 25)), tail=((4, 27), (2, 29)), eye=0, has=False, loose=(28, 14), embers=2, tag="stoat.hurt"),
            S(mid=(14, 21), head=(22.6, 18), hdeg=-14, tail=((4, 26), (2, 28)), eye=0, has=False, loose=(28.4, 20), spin=30, tag="stoat.hurt")]
    death = [S(mid=(14, 17), rump=(8, 21), sh=(18.6, 18), head=(21, 13), hdeg=-40, feet=((3, 25), (7, 27), (23, 24), (25, 21)), tail=((4, 25), (2, 28)), eye=0, has=False, loose=(27, 9), embers=2, tag="stoat.death"),
             S(rump=(8, 26), mid=(14, 23), sh=(19, 25), head=(23.6, 25), hdeg=10, feet=((3, 30), (6, 31), (22, 31), (24, 31)), tail=((4, 27), (2, 24)), eye=0, has=False, loose=(28, 15), spin=20, tag="stoat.death"),
             S(rump=(8, 27.4), mid=(13.4, 26), sh=(18.6, 27.4), head=(23.4, 27.8), hdeg=14, feet=((3, 31), (5, 31), (14, 31), (16, 31)), tail=((4, 28.6), (2, 28)), eye=0, has=False, loose=(28, 24), spin=40, tag="stoat.death"),
             S(rump=(8, 27.6), mid=(13.4, 26.8), sh=(18.6, 27.6), head=(23, 28), hdeg=10, feet=((3, 31), (5, 31), (14, 31), (16, 31)), tail=((4, 29), (2, 29)), eye=0, has=False, loose=(28, 27.4), spin=60, embers=0, tag="stoat.death"),
             S(rump=(8, 27.8), mid=(13.4, 27.2), sh=(18.6, 27.8), head=(23, 28.2), hdeg=8, feet=((3, 31), (5, 31), (14, 31), (16, 31)), tail=((4, 29), (2, 29)), eye=0, has=False, loose=(28, 27.6), spin=70, embers=0,
               tag="stoat.death")]
    return dict(idle=idle, move=move, act=act, hurt=hurt, death=death)


# --- Cold Coal (box 16x14) -----------------------------------------------------------------------
CRUMBS = ((4.6, 29.4, 2.4, 2), (8.4, 29.8, 1.9, 3), (24, 29.6, 2.3, 3), (27.6, 30, 1.6, 2), (12.4, 30, 1.6, 2), (20.4, 30, 1.7, 2))


def crumb(p, x, y, r, t):
    m = p.poly([(x - r, y + r * 0.6), (x - r * 0.5, y - r * 0.8), (x + r * 0.5, y - r * 0.9), (x + r, y + 0.2), (x + r * 0.7, y + r)]) & p.rect(0, 0, 31, 30)
    p.ring(m)
    p.put(m, COAL[t])
    p.put(m & ~R.shift(m, 0, 1), COAL[t + 1])


def coal(y=0.0, x=16.0, sx=1.0, sy=1.0, deg=0.0, mouth=0.0, brow=0.0, eye=0, fists=None, breath=0, heat=1.0, heap=0.0, puff=(), f=0, tag=""):
    """mouth: 0 shut (a crack) .. 1 wide; eye: 0 shut, 1 open, 2 wide; fists: ((x, y), (x, y)); heap: how far its crumbs are shaken off."""
    p = F(32, 32)
    for a in puff:
        p.steam(*a, soft=True)
    if heap < 1:
        for i, c in enumerate(CRUMBS[:4]):
            crumb(p, c[0] + (c[0] - 16) * 0.25 * heap, *c[1:])
    q = local((x, FL - y), deg, sx, sy)
    if fists:
        fists = [(max(5.2, min(26.6, u)), v) for u, v in fists]
        a = q((-5, -6))[0]
        m = p.taper(a, fists[0], 1.6, 1.6)
        p.ring(m)
        p.put(m, COAL[3])
    m = p.poly(q((-8.6, 0), (-9.2, -4.6), (-7.2, -10.2), (-2.6, -13.4), (3.0, -14.0), (7.0, -11.0), (9.2, -5.6), (8.4, 0))) & p.rect(0, 0, 31, 30)
    p.ring(m)
    p.put(m, COAL[3])
    p.put(m & p.poly(q((-10, 0), (-10, -8), (-3, -7), (-5, 0))), COAL[2])
    p.put(m & p.poly(q((-2.6, -15), (-1.4, -10.4), (4.4, -10.0), (8, -12), (4, -16))), COAL[5])
    p.put(m & p.poly(q((4.4, -10.0), (8, -12), (11, -5), (6.6, -4.6))), COAL[4])
    p.put(m & p.poly(q((-8, -11), (-2.6, -15), (-1.4, -10.4), (-5.4, -7.6))), COAL[4])
    # the furnace door: a slot of a mouth with bars
    if mouth <= 0:
        a = q((-2.6, -5.0), (0.4, -4.2), (4.8, -5.2))
        p.put((p.line(a[0], a[1]) | p.line(a[1], a[2])) & m, COAL[1])
        if breath:
            p.put(p.rect(a[1][0], a[1][1], a[1][0] + breath - 1, a[1][1]) & m, E[4 if breath > 1 else 3])
    else:
        g = p.poly(q((-4.8, -6.0), (6.8, -6.4), (6.2, -5.4 + 4.4 * mouth), (-4.0, -5.0 + 4.4 * mouth))) & m
        fr = R.dilate(g, diag=True) & m
        p.put(fr, IRON[4])
        p.put(fr & ~R.shift(fr, 0, 1), IRON[5])
        p.fire(g, heat, f)
        for u in (-1.4, 1.4, 4.2):
            p.put(p.line(q((u, -8))[0], q((u, 0))[0]) & g, IRON[1])
    for u in (-2.2, 4.0):
        c = q((u, -8.6))[0]
        cx, cy = math.floor(c[0]), math.floor(c[1])
        if eye:
            p.put(p.rect(cx - 1, cy - 1, cx + 1, cy + 1) & m, COAL[1])
            p.put(p.rect(cx, cy - (eye == 2), cx + (u > 0) * 0 + 0, cy), E[5])
            p.put(p.rect(cx - (u > 0), cy, cx + (u < 0), cy), E[5])
        if brow:
            b = p.line(*[(v[0], v[1]) for v in q((u - 2.0 * (1 if u < 0 else -1) , -11.2 - brow * 0.0), (u + 2.2 * (1 if u < 0 else -1), -10.0))])
            p.put(b & m, INK)
    if fists:
        for i, (hx_, hy) in enumerate(fists):
            if i == 1:
                t = p.taper(q((6, -6))[0], (hx_, hy), 1.7, 1.7)
                p.ring(t)
                p.put(t, COAL[4])
            h = p.poly([(hx_ - 3, hy - 0.6), (hx_ - 1.6, hy - 2.8), (hx_ + 1.8, hy - 2.8), (hx_ + 3.2, hy - 0.4), (hx_ + 2.4, hy + 2.6), (hx_ - 2.4, hy + 2.6)]) & p.rect(0, 0, 31, 30)
            p.ring(h)
            p.put(h, COAL[3 if i == 0 else 4])
            p.put(h & ~R.shift(h, 0, 1), COAL[4 if i == 0 else 5])
            for u in (-1, 1):
                p.put(p.rect(hx_ + u, hy, hx_ + u, hy + 1) & h, COAL[2])
    if heap < 1:
        for c in CRUMBS[4:]:
            crumb(p, c[0] + (c[0] - 16) * 0.8 * heap, *c[1:])
    return p.done(True, tag)


def coal_frames():
    C = coal
    B = (0, 1, 1, 0)
    hidden = [C(sy=1 + (0, 0, 0.03, 0.03)[f], breath=(0, 1, 2, 1)[f], puff=((23, 13, 1.4),) if f == 3 else (), f=f, tag="coal.hidden") for f in range(4)]
    idle = [C(y=1 + B[f], mouth=0.8, eye=1, brow=1, fists=((4.6, 28.2), (27.6, 28.2)), heap=1, heat=1.0 + 0.2 * B[f], f=f, tag="coal.idle") for f in range(4)]
    move = []
    for f in range(6):
        a, b = K.sin(f * math.pi / 3), K.cos(f * math.pi / 3)
        move.append(C(y=1 + 2 * abs(a), deg=5 * b, mouth=0.7, eye=1, brow=1, heap=1, f=f % 4, tag="coal.move",
                      fists=((5.6 + 3 * b, 28.2 - max(0, a) * 4), (26.4 + 2.4 * b, 28.2 - max(0, -a) * 4))))
    act = [C(y=1, sy=0.92, sx=1.05, mouth=0.3, eye=1, fists=((5, 28.2), (27.4, 28.2)), heap=0.4, f=0, tag="coal.act"),
           C(y=3, sy=1.08, sx=0.96, mouth=1.1, eye=2, brow=1, heat=1.6, fists=((4.4, 15), (27.6, 14)), heap=1, puff=((24, 6, 2),), f=1, tag="coal.act"),
           C(y=1, sy=1.0, mouth=1.0, eye=2, brow=1, heat=1.4, fists=((4, 22), (28, 21)), heap=1, puff=((26, 5, 1.6),), f=2, tag="coal.act")]
    hurt = [C(y=2, x=14.6, deg=-14, mouth=0.9, eye=0, brow=1, heat=0.7, fists=((3.8, 22), (26, 18)), heap=1, tag="coal.hurt"),
            C(y=1, x=15.4, deg=-6, mouth=0.6, eye=0, brow=1, heat=0.8, fists=((4.2, 26), (27, 25)), heap=1, tag="coal.hurt")]
    last = C(y=0, sy=0.9, sx=1.06, mouth=1.0, eye=0, heat=0.8, fists=((4.8, 28.2), (27.4, 28.2)), heap=1, tag="coal.death")
    parts = ((None, 0, 0, 0), (last.poly([(0, 0), (15, 0), (12, 22), (0, 24)]), -3, -50, 0), (last.poly([(15, 0), (32, 0), (32, 22), (12, 21)]), 5, 70, 2), ((4.8, 28.2, 3.6), -1, -90, 0), ((27.4, 28.2, 3.6), 1, 90, 0))
    death = [C(y=3, x=14.6, deg=-18, mouth=1.1, eye=2, heat=1.8, fists=((3.8, 17), (26, 13)), heap=1, tag="coal.death"), last, *fall_apart(last, parts, FL, steps=(0.4, 0.8, 1.0), cold_from=1, tag="coal")]
    return dict(hidden=hidden, idle=idle, move=move, act=act, hurt=hurt, death=death)


# --- Ratchet Hen (box 18x18) ---------------------------------------------------------------------
def hen(y=0.0, x=15.6, deg=0.0, head=(0, 0, 0), key=0, feet=((13.6, 31), (18, 31)), beak=0.0, eye=1, cap=0.0, wing=0.0, egg=None, puff=(), heat=1.0, f=0, tag=""):
    p = F(32, 32)
    for a in puff:
        p.steam(*a, soft=True)
    c = (x, 21.4 - y)
    q = local(c, deg)
    # the winding key in its back
    k0 = q((-6, -4))[0]
    k1 = q((-10, -7.4))[0]
    m = p.cap(k0, k1, 0.9)
    p.ring(m)
    p.put(m, IRON[5])
    w = (3.6, 2.4, 0.8, 2.4)[key % 4]                                # it turns: its bow seen wide, narrow, on edge
    d = deg - 52
    m = p.poly([v for v in local(q((-10.4, -8.0))[0], d)((-w - 1.2, 0.6), (-w - 1.2, -2.6), (-w + 0.4, -3.8), (0, -1.6), (w - 0.4, -3.8), (w + 1.2, -2.6), (w + 1.2, 0.6), (0, 1.2))])
    p.ring(m)
    p.put(m, BRASS[5])
    p.put(m & ~R.shift(m, 0, 1), BRASS[6])
    # wire legs
    for i, (fx, fy) in enumerate(feet):
        a = q((-1.4 if i == 0 else 2.0, 6))[0]
        kn = ((a[0] + fx) / 2 - 1.2, (a[1] + fy) / 2)
        l = p.line(a, kn) | p.line(kn, (fx, fy - 2)) | p.rect(fx - 1, fy - 1, fx + 2, fy - 1)
        p.ring(l)
        p.put(l, BRASS[4 if i == 0 else 3])
    # the round boiler of a body
    m = p.ell(c[0], c[1], 8.2, 7.6)
    p.ring(m)
    p.tone(m, CLAY, p.ball_t(c[0], c[1], 8.2, 7.6), outline=False, th=(0.2, 0.42, 0.74, 0.95))
    pt = p.poly(q((-1, 1), (-1.6, 9), (7, 9), (8, 2), (4, 0.6))) & m
    p.put(R.dilate(pt) & m, CLAY[1])
    p.put(pt, IRON[4])
    p.put(pt & ~R.shift(pt, -1, 1), IRON[5])
    p.rivets([v for v in q((0.4, 3), (5.6, 3.4))], IRON, 6)
    wg = p.blob(q((-6, -2), (-1.6, -4), (1.6, -1.6), (-0.6, 2.4 - wing), (-7.4, 3 - wing * 3)))
    p.plate(wg, CLAY, 5, 1, 1)
    # neck, head, a pressure cap for a comb
    h = (q((6.4, -8.6))[0][0] + head[0], q((6.4, -8.6))[0][1] + head[1])
    n = p.taper(q((4, -4))[0], h, 3.6, 2.8)
    p.ring(n, CLAY[1])
    p.put(n, CLAY[4])
    p.put(n & ~R.shift(n, 1, 0), CLAY[3])
    hq = local(h, head[2])
    st = p.poly(hq((-1.2, -2), (-1.2, -5 - cap), (1.6, -5 - cap), (1.6, -2)))
    p.plate(st, BRASS, 3, 0, 0)
    cp = p.poly(hq((-3.2, -4.0 - cap), (-2.4, -6.6 - cap), (2.8, -6.6 - cap), (3.6, -4.0 - cap)))
    p.plate(cp, BRASS, 5, 1, 1)
    up = p.poly(hq((2, -1.8), (8.8, 0.2 - beak), (2, 0.8)))
    lo = p.poly(hq((2, 0.2), (7.4, 1.0 + beak * 1.6), (2, 2.0)))
    if beak:
        g = p.poly(hq((2, -1), (6.4, -0.2 - beak), (5.6, 0.8 + beak * 1.6), (2, 1.6)))
        p.ring(g)
        p.put(g, E[4])
    p.plate(lo, BRASS, 3, 0, 0)
    p.plate(up, BRASS, 6, 0, 1)
    hm = p.ell(h[0], h[1], 3.7, 3.4)
    p.ring(hm, CLAY[1])
    p.tone(hm, CLAY, p.ball_t(h[0], h[1], 3.7, 3.4) + 0.08, outline=False, th=(0.2, 0.42, 0.74, 0.97))
    ex, ey = (math.floor(v) for v in hq((1.0, -0.9))[0])
    if eye:
        p.put(p.rect(ex - 1, ey - 1, ex + 1, ey + 1), INK)
        p.put(p.rect(ex, ey - (eye == 2), ex + (eye == 2), ey), E[5])
    else:
        p.put(p.rect(ex - 1, ey, ex + 1, ey), INK)
    wt = p.rect(hq((3.0, 2))[0][0], hq((3, 2))[0][1], hq((3, 2))[0][0] + 1, hq((3, 2))[0][1] + 2)
    p.ring(wt & ~hm)
    p.put(wt, E[3])                                                  # a wattle of hot wire
    if egg:
        g = p.ell(*egg, 2.7, 3.1) & p.rect(0, 0, 31, 30)
        p.ring(g)
        p.put(g, E[4] if heat > 0.4 else CLAY[3])
        if heat > 0.4:
            p.put(p.ell(egg[0] + 0.5, egg[1] - 0.6, 1.5, 1.8), E[5])
    return p.done(True, tag)


def hen_frames():
    N = hen
    B = (0, 1, 1, 0)
    idle = [N(y=B[f] * 0.0, head=((0, 0, 0), (0, 0, 0), (1, 0, 8), (0.6, -0.4, -6))[f], key=f, eye=1, cap=(0, 0, 0, 0.6)[f], f=f, tag="hen.idle") for f in range(4)]
    move = []
    for f in range(6):
        a, b = K.sin(f * math.pi / 3), K.cos(f * math.pi / 3)
        move.append(N(y=abs(a) * 1.4, deg=4 + 3 * b, head=(2 * b, 0, 0), key=f, wing=0.8 * abs(a), feet=((15.8 + 4 * b, 31 - max(0, -a) * 3), (15.8 - 4 * b, 31 - max(0, a) * 3)), f=f % 4, tag="hen.move"))
    act = [N(y=-1.4, deg=-6, head=(-1.4, 1.6, 10), key=1, wing=0.4, cap=0, f=0, tag="hen.act"),
           N(y=0.6, deg=-12, head=(0, -2, -34), key=2, beak=1.4, eye=2, cap=2.2, wing=2.0, puff=((13, 4, 2), (10, 6, 1.6)), f=1, tag="hen.act"),
           N(y=0.4, deg=-9, head=(0, -1.6, -26), key=3, beak=1.1, eye=2, cap=1.6, wing=1.6, puff=((9, 3, 2.2), (24, 2.6, 1.6)), egg=(6, 27.6), f=2, tag="hen.act")]
    hurt = [N(y=1.4, x=16, deg=-14, head=(-2, 0, -30), beak=1, eye=0, cap=2.4, wing=2, key=1, feet=((13, 30), (19, 29)), tag="hen.hurt"),
            N(y=0.4, deg=-8, head=(-1, 0, -12), beak=0.5, eye=0, cap=1, wing=1, key=2, tag="hen.hurt")]
    last = N(y=-2.4, deg=10, head=(1.4, 3, 24), eye=0, beak=0.5, cap=1.0, key=0, feet=((9, 31), (21, 31)), tag="hen.death")
    parts = ((None, 0, 0, 0), (last.poly([(0, 0), (9.5, 0), (9.5, 19), (0, 20)]), 1, -70, 0), (last.poly([(5, 14), (17, 14), (18, 24), (5, 23)]), -2, -40, 2), ((23.6, 19.4, 6.4), 2, 78, 0))

    def egg(p, k):
        g = p.ell(15.5, 28, 2.7, 3.1) & p.rect(0, 0, 31, 30)
        p.ring(g)
        p.put(g, E[4])
        p.put(p.ell(16, 27.4, 1.5, 1.8), E[5])
    death = [N(y=2.4, x=16.4, deg=-18, head=(-2, 0, -44), beak=1.4, eye=2, cap=3.4, wing=2.4, key=2, feet=((13, 29), (20, 27)), puff=((20, 3, 2),), tag="hen.death"), last,
             *fall_apart(last, parts, FL, steps=(0.4, 0.8, 1.0), cold_from=1, tag="hen", extra=lambda p, k: egg(p, k) if k else None)]
    return dict(idle=idle, move=move, act=act, hurt=hurt, death=death)


ENEMIES = {"cinderstoat": rows(stoat_frames), "coldcoal": rows(coal_frames), "ratchethen": rows(hen_frames)}
