"""The rare foes of the Cinderworks (44x40, feet at 22 on the last row, facing right): the Cinder Stoat (runs), the Cold
Coal (hides in a heap of coal) and the Ratchet Hen (calls the others). See docs/MINIBOSSES.md."""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .foe_kit import mirrored, mix, roomy
from .mini_foundry_kit import ASH, BRASS, CLAY, COAL, E, INK, IRON, SOOT, F, dim, fall_apart, local, rows

FL = 31
AX = 22                                     # the feet, in the cell
FUR = dict(zip(range(1, 7), K.ramp("151022", "2a2236", "453a50", "655563", "8f7c78", "bba797")))


def cell():
    return roomy(F, 44, 40, 6, 8)


def breath(i, n):
    return 0.5 - 0.5 * K.cos(2 * math.pi * i / n)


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
    p = cell()
    fit = lambda v: (3.2 + (v[0] - 1.6) * 0.86, v[1])                # noqa: E731  room for the cog and the tail's ember
    rump, mid, sh, head = fit(rump), fit(mid), fit(sh), fit(head)
    feet, tail = [fit(v) for v in feet], [fit(v) for v in tail]
    hips = ((rump[0] - 0.4, rump[1] + 1), (rump[0] + 1.6, rump[1] + 1), (sh[0] - 1, sh[1] + 1), (sh[0] + 1, sh[1] + 1))
    for i in (1, 3):                                                 # the far legs
        m = p.taper(hips[i], (feet[i][0], feet[i][1] - 1.2), 1.7, 1.1)
        p.ring(m)
        p.put(m, FUR[2])
    t = K.spline([rump, *tail], closed=False, steps=5)
    m = R.empty(p.w, p.h)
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
    m = R.empty(p.w, p.h)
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
        while -8 <= y < 31 and not m[y + 8, min(p.w - 1, max(0, x + 6))]:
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
        cog(p, min(loose[0], 34.4), loose[1], 1.9, spin)
    return p.done(True, tag)


def stoat_frames():
    """How it moves: like something poured. The back goes first, the head stays where it was; and the cog in its teeth it
    would not let go of for anything, except to play with it."""
    low = dict(rump=(8.6, 25.0), mid=(14.0, 22.6), sh=(19.4, 23.6), head=(24.0, 19.4), hdeg=0.0, feet=((8, 31), (11, 31), (18, 31), (21, 31)), tail=((4, 23), (1.6, 17)))

    def S(a=None, b=None, t=0.0, **k):
        a, b = {**low, **(a or {})}, {**low, **(b if b is not None else a or {})}
        return stoat(**{**{n: mix(a[n], b[n], t) for n in low}, "tag": "stoat", **k})
    w = lambda i, n, d=0.0: K.sin(2 * math.pi * i / n + d)  # noqa: E731
    idle = [S(mid=(14, 22.4 - 0.8 * breath(i, 8)), head=(23.6, 17.6 - 0.9 * breath(i - 1, 8)), hdeg=5 * breath(i - 1, 8), tail=((4, 22), (2.4 + 1.4 * w(i, 8), 15.4 - 0.6 * w(i, 8, 1.5))), embers=2 if i in (3, 4) else 1, ear=0.8 if i == 6 else 0) for i in range(8)]
    # It throws its cog up, loses sight of it, and has it again before it can fall.
    sit = dict(rump=(9.6, 26), mid=(13.4, 21.6), sh=(17.6, 19.4), head=(21.4, 14.4), feet=((9, 31), (12, 31), (17, 31), (20, 31)), tail=((4.6, 27), (2, 23)))
    UP = dict(has=False, embers=1)
    look = [S({}, sit, 0.5), S(sit, hdeg=14), S(sit, hdeg=-20, loose=(27, 8), spin=40, **UP), S(sit, hdeg=-34, loose=(27.6, 0), spin=80, eye=2, **UP), S(sit, hdeg=-34, loose=(27, -3), spin=120, eye=2, **UP), S(sit, hdeg=-24, loose=(26, 4), spin=160, eye=2, **UP), S(sit, hdeg=10, spin=30, embers=2, eye=0), S(sit, hdeg=-6, spin=30, embers=2, eye=0), S(sit, {}, 0.6, spin=30)]
    walk = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        st = lambda x, d: (x + 2.6 * K.cos(a + d), 31 - 2.4 * max(0.0, K.sin(a + d)))  # noqa: E731, B023
        walk.append(S(mid=(14, 22.4 - 1.1 * K.cos(2 * a)), rump=(8.6, 25 - 0.5 * K.sin(2 * a)), sh=(19.4, 23.6 - 0.5 * K.sin(2 * a + 1.6)), head=(24.4, 19.6 + 0.6 * K.sin(2 * a + 1.0)), feet=(st(8, 0), st(11, math.pi), st(18, math.pi + 0.6), st(21, 0.6)), tail=((3.6, 23.4), (1.6, 18 + 1.6 * K.sin(a - 0.8))), spin=i * 15))
    keys = (dict(rump=(6.6, 25), mid=(13, 23.8), sh=(20, 24.2), head=(25, 21), feet=((3, 30), (5, 31), (25, 30), (27, 29)), tail=((3.4, 22.4), (1.8, 18.6))), dict(rump=(7.4, 24.4), mid=(13.4, 22), sh=(20, 24.4), head=(25, 21.6), hdeg=6, feet=((7, 29), (9, 28), (22, 31), (24, 31)), tail=((3.4, 21), (1.8, 17))),
            dict(rump=(9, 23.4), mid=(14, 18.2), sh=(19.4, 23), head=(24, 21), hdeg=10, feet=((12, 29), (14, 30), (18, 31), (20, 31)), tail=((4, 21.6), (1.8, 19))), dict(rump=(10.4, 24), mid=(14.6, 17.2), sh=(19, 22.6), head=(23.6, 20), hdeg=4, feet=((16, 31), (18, 31), (15, 30), (17, 29)), tail=((5, 23.6), (1.8, 23))),
            dict(rump=(9, 24.6), mid=(14, 20), sh=(19.8, 21.6), head=(24.6, 18.4), hdeg=-6, feet=((13, 31), (15, 31), (21, 28), (23, 27)), tail=((4, 25), (1.8, 25))), dict(rump=(7.0, 24.4), mid=(13, 21.8), sh=(20.4, 22.2), head=(25.8, 19), hdeg=-4, feet=((5, 30), (7, 31), (26, 27.6), (28, 26.6)), tail=((3.2, 24.4), (1.0, 22))))

    def bound(u, **k):
        u = (u % 1) * 6
        return S(keys[int(u) % 6], keys[(int(u) + 1) % 6], u - int(u), **k)
    run = [bound(i / 8, spin=i * 20, embers=2 if i % 4 < 2 else 1) for i in range(8)]
    turn = [mirrored(S(rump=(10, 25), mid=(14, 21.6), sh=(17.6, 23.6), head=(20, 19), hdeg=0, feet=((10, 31), (12, 31), (17, 31), (19, 30)), tail=((6, 23), (3, 18))), AX), mirrored(S(rump=(13, 25), mid=(15, 20), sh=(16.6, 23), head=(14, 18), hdeg=0, feet=((12, 31), (14, 31), (16, 29), (18, 30)), tail=((11, 22), (9, 16))), AX),
            S(rump=(13, 25), mid=(15, 20), sh=(16.6, 23), head=(17, 18), feet=((12, 31), (14, 31), (16, 30), (18, 29)), tail=((9, 27), (5, 28))), S(rump=(10, 25), mid=(14, 21.4), sh=(18.6, 23.6), head=(23, 20), hdeg=6, tail=((5, 26), (1, 26)))]
    startle = [S(mid=(13.6, 24), head=(21.4, 21), hdeg=8, eye=2, embers=2, ear=1.4), S(rump=(12, 26), mid=(13.6, 21), sh=(15.6, 16.4), head=(19, 11.4), feet=((11, 31), (14, 31), (20, 20), (21, 18)), tail=((6, 28.4), (3, 25)), eye=2, embers=2, ear=-0.6), S(rump=(12, 24), mid=(13, 18), sh=(14.2, 12.4), head=(17.4, 7), hdeg=-8, feet=((11, 29), (14, 29), (19, 16), (20, 14)), tail=((6, 26), (3, 19)), eye=2, embers=2, ear=-1),
               S(rump=(8, 24.6), mid=(12.6, 20.4), sh=(17, 24), head=(21.4, 22), hdeg=8, feet=((8, 31), (10, 31), (20, 31), (22, 31)), tail=((3.6, 20), (3, 14)), eye=2, embers=2, ear=1.4)]
    hop = [S(rump=(7, 27), mid=(13, 23), sh=(19, 19), head=(23.6, 14), hdeg=-20, feet=((4, 31), (6, 31), (23, 21), (25, 20)), tail=((3, 29), (0, 30)), embers=2), S(rump=(6, 24), mid=(13, 20.6), sh=(20, 19), head=(25.4, 15.4), hdeg=-8, feet=((1, 27), (3, 28), (27, 21), (29, 20)), tail=((2.4, 25), (-1, 27)), embers=2), S(rump=(8, 21), mid=(14, 17.6), sh=(20, 20), head=(25, 18), hdeg=8, feet=((6, 27), (8, 27), (24, 26), (26, 25)), tail=((3.4, 19), (0, 16))),
           S(rump=(9, 18.6), mid=(14.6, 17), sh=(19.6, 22), head=(24, 22), hdeg=20, feet=((8, 24), (10, 24), (21, 29), (23, 28)), tail=((5, 14), (3, 9)), eye=2)]
    # Flat out like a rug, every breath of it glowing.
    rug = lambda b, **k: S(**{"rump": (7.6, 27.4), "mid": (13.4, 26.4 - 1.3 * b), "sh": (18.6, 27.4), "head": (23.6, 26.6 - 0.6 * b), "hdeg": 10 - 3 * b, "feet": ((3, 31), (5, 31), (22, 31), (24, 31)), "tail": ((3.6, 28.8), (0.6, 28.4)), "eye": 0, "embers": 2 if b > 0.5 else 1, **k})  # noqa: E731
    spent = [rug(-0.3, tail=((3.6, 27), (0.6, 24))), rug(1), rug(0), rug(1), rug(0), rug(1), rug(0.3, head=(23.6, 23), hdeg=-6, eye=1), S(mid=(14, 23.6), rump=(8.4, 26), head=(24, 20.4), eye=2, hdeg=-4)]
    spent_hit = [rug(1, mid=(13, 22.6), head=(22, 21), hdeg=-30, has=False, loose=(29, 14), spin=30), rug(0.6, mid=(13.4, 24.6), head=(23, 24), hdeg=-10, has=False, loose=(28, 24), spin=70)]
    gone = [S(rump=(10, 24), mid=(14, 18), sh=(19, 22), head=(19, 25), hdeg=60, feet=((12, 29), (14, 30), (15, 29), (17, 29)), tail=((8, 27), (12, 30)), embers=2, eye=0)]
    for k, r in enumerate((6.0, 3.8, 2.0)):                                 # rolled up to a coal, to an ember, to a spark that goes up
        p = cell()
        c = (15 + k, 24 - 3.4 * k)
        m = p.ell(*c, r, r)
        p.ring(m)
        p.put(m, FUR[3] if k < 1 else E[3])
        for d in range(0, 360, 60):
            a = K.polar(*c, r * 0.62, d + 25 * k)
            p.put(p.ell(a[0], a[1], r * 0.26, r * 0.26) & m, E[5])
        p.put(p.ell(*c, r * 0.4, r * 0.4), E[4 if k < 1 else 6])
        cog(p, 25 + 3 * k, (27, 23, 29)[k], 1.9, 40 * k)
        gone.append(p.done(False, "stoat.gone"))
    p = cell()
    p.put(p.rect(18, 8, 18, 9) | p.rect(21, 4, 21, 4) | p.rect(15, 13, 15, 13), E[5])
    cog(p, 31, 29, 1.9, 130)
    gone.append(p.done(False, "stoat.gone"))
    flinch = [S(mid=(14, 19), rump=(8, 23), sh=(18.6, 21), head=(21.4, 15.6), hdeg=-34, feet=((5, 28), (8, 29), (22, 27), (24, 25)), tail=((4, 27), (2, 29)), eye=0, has=False, loose=(28, 12), embers=2), S(mid=(14, 21), head=(22.6, 18), hdeg=-14, tail=((4, 26), (2, 28)), eye=0, has=False, loose=(29.4, 13), spin=40), S(mid=(14, 23.4), head=(24.6, 18.6), hdeg=-8, eye=1, spin=60)]
    # The embers down its back go out, one after the other, from the tail on. The cog rolls away and tips over.
    dead = lambda k, e, c, sp: S(rump=(8, 27.6), mid=(13.4, 26.6 + 0.2 * k), sh=(18.6, 27.6), head=(23.2, 28), hdeg=12, feet=((3, 31), (5, 31), (14, 31), (16, 31)), tail=((4, 28.8), (1, 28.6)), eye=0, has=False, loose=c, spin=sp, embers=e)  # noqa: E731
    death = [S(mid=(14, 17), rump=(8, 21), sh=(18.6, 18), head=(21, 13), hdeg=-40, feet=((3, 25), (7, 27), (23, 24), (25, 21)), tail=((4, 25), (2, 28)), eye=0, has=False, loose=(27, 7), embers=2), S(rump=(8, 24), mid=(14, 20), sh=(19, 22), head=(23, 19), hdeg=-16, feet=((3, 28), (6, 29), (23, 27), (25, 25)), tail=((4, 22), (2, 18)), eye=0, has=False, loose=(30, 6), spin=30, embers=2),
             S(rump=(8, 26), mid=(14, 23), sh=(19, 25), head=(23.6, 25), hdeg=10, feet=((3, 30), (6, 31), (22, 31), (24, 31)), tail=((4, 27), (2, 24)), eye=0, has=False, loose=(32, 15), spin=60), dead(0, 2, (33, 25), 90), dead(1, 1, (30, 21), 120), dead(1, 1, (31, 28.2), 150), dead(1.6, 0, (33, 28.4), 190), dead(2, 0, (34, 28.4), 215), dead(2, 0, (34, 28.4), 220)]
    return dict(idle=idle, idle_look=look, walk=walk, run=run, turn=turn, startle=startle, hop=hop, spent=spent, spent_hit=spent_hit, gone=gone, flinch=flinch, death=death)


# --- Cold Coal (box 16x14) -----------------------------------------------------------------------
CRUMBS = ((4.6, 29.4, 2.4, 2), (8.4, 29.8, 1.9, 3), (24, 29.6, 2.3, 3), (27.6, 30, 1.6, 2), (12.4, 30, 1.6, 2), (20.4, 30, 1.7, 2))


def crumb(p, x, y, r, t):
    m = p.poly([(x - r, y + r * 0.6), (x - r * 0.5, y - r * 0.8), (x + r * 0.5, y - r * 0.9), (x + r, y + 0.2), (x + r * 0.7, y + r)]) & p.rect(-6, -8, 37, 30)
    p.ring(m)
    p.put(m, COAL[t])
    p.put(m & ~R.shift(m, 0, 1), COAL[t + 1])


def coal(y=0.0, x=16.0, sx=1.0, sy=1.0, deg=0.0, mouth=0.0, brow=0.0, eye=0, fists=None, breath=0, heat=1.0, heap=0.0, puff=(), f=0, tag=""):
    """mouth: 0 shut (a crack) .. 1 wide; eye: 0 shut, 1 open, 2 wide; fists: ((x, y), (x, y)); heap: how far its crumbs are shaken off."""
    p = cell()
    for a in puff:
        p.steam(*a, soft=True)
    if heap < 1:
        for i, c in enumerate(CRUMBS[:4]):
            crumb(p, c[0] + (c[0] - 16) * 0.25 * heap, *c[1:])
    q = local((x, FL - y), deg, sx, sy)
    if fists:
        fists = [(max(-1.0, min(33.0, u)), v) for u, v in fists]
        a = q((-5, -6))[0]
        m = p.taper(a, fists[0], 1.6, 1.6)
        p.ring(m)
        p.put(m, COAL[3])
    m = p.poly(q((-8.6, 0), (-9.2, -4.6), (-7.2, -10.2), (-2.6, -13.4), (3.0, -14.0), (7.0, -11.0), (9.2, -5.6), (8.4, 0))) & p.rect(-6, -8, 37, 30)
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
            h = p.poly([(hx_ - 3, hy - 0.6), (hx_ - 1.6, hy - 2.8), (hx_ + 1.8, hy - 2.8), (hx_ + 3.2, hy - 0.4), (hx_ + 2.4, hy + 2.6), (hx_ - 2.4, hy + 2.6)]) & p.rect(-6, -8, 37, 30)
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
    """How it moves: it would rather not. It sighs. But there is a furnace in there, and if you must know, it bites."""
    def C(**k):
        return coal(**{"tag": "coal", **k})
    SHOW = dict(mouth=0.8, eye=1, brow=1, heap=1, fists=((4.6, 28.2), (27.6, 28.2)))
    hidden = [C(sy=1 + 0.035 * breath(i, 8), breath=(0, 0, 1, 2, 2, 1, 0, 0)[i], puff=((22, 13, 1.2),) if i == 5 else ((23, 9, 1.5),) if i == 6 else ((24, 4, 1.1),) if i == 7 else ()) for i in range(8)]
    look = [C(sy=1.02, breath=1), C(sy=1.05, breath=2, eye=1), C(sy=1.05, breath=2, eye=1), C(sy=1.05, breath=2, eye=0), C(sy=1.03, breath=2, eye=1, x=16.4), C(sy=1.0, breath=1), C(sy=0.94, puff=((22, 12, 2), (26, 9, 1.4))), C(sy=0.96, puff=((23, 6, 2.2), (28, 3, 1.4))), C(sy=0.99, puff=((24, 0, 1.6),))]
    peek = [C(sy=0.94, sx=1.04, mouth=0.2, eye=1, heap=0.2), C(y=1, sy=1.0, mouth=0.4, eye=1, heap=0.5, fists=((7, 28.2), (25, 28.2))), C(y=2.4, sy=1.08, sx=0.97, mouth=0.9, eye=2, heap=0.9, fists=((4.6, 25), (27.6, 25))), C(y=1.4, **SHOW)]
    idle = [C(y=1 + breath(i, 8), heat=1.0 + 0.3 * breath(i, 8), f=i % 4, **{**SHOW, "fists": ((4.6, 28.2), (27.6, 28.2 - (1.6 if i in (5, 6) else 0)))}) for i in range(8)]
    act = [C(y=0, sy=0.9, sx=1.07, mouth=0.3, eye=1, brow=1, fists=((5, 28.2), (27.4, 28.2)), heap=0.3), C(y=1, sy=1.0, mouth=0.6, eye=1, brow=1, fists=((4, 24), (28, 24)), heap=0.7, heat=1.2, f=1), C(y=2.4, sy=1.06, sx=0.97, mouth=0.9, eye=2, brow=1, heat=1.4, fists=((3, 18), (29, 18)), heap=1, f=2), C(y=3, sy=1.1, sx=0.96, mouth=1.1, eye=2, brow=1, heat=1.6, fists=((2, 14), (30, 13)), heap=1, puff=((24, 4, 2),), f=3),
           C(y=3, x=15, deg=-6, sy=1.13, sx=0.96, mouth=1.25, eye=2, brow=1, heat=1.8, fists=((0.6, 11), (30, 9)), heap=1, puff=((26, 0, 1.8), (8, 3, 1.6)), f=0), C(y=3, x=14, deg=-12, sy=1.15, sx=0.97, mouth=1.35, eye=2, brow=1, heat=2.0, fists=((-0.6, 10), (29, 6)), heap=1, puff=((28, -3, 1.4), (7, -1, 1.8)), f=1)]
    bite = [C(y=4, x=20, deg=10, sx=1.05, mouth=1.35, eye=2, brow=1, heat=2.0, fists=((9, 12), (33, 20)), heap=1), C(y=0, x=23, deg=8, sy=0.88, sx=1.1, mouth=0.18, eye=0, brow=1, fists=((13, 28.2), (33, 28.2)), heap=1, puff=((33, 16, 2), (12, 14, 1.8))), C(x=21, deg=3, sy=0.94, sx=1.05, mouth=0.25, eye=0, brow=1, fists=((11, 28.2), (32, 28.2)), heap=1, puff=((34, 10, 2.2), (10, 9, 1.8))), C(x=18, mouth=0.4, eye=1, brow=1, fists=((7, 28.2), (29.4, 28.2)), heap=1)]
    # It has shut its own draught off, and coughs.
    cough = lambda i, **k: C(**{"y": (0.6, 2.2)[i % 2], "deg": (4, -5)[i % 2], "sy": (0.94, 1.03)[i % 2], "mouth": (0.35, 0.8)[i % 2], "eye": 0, "heat": (0.4, 0.8)[i % 2], "heap": 1, "fists": ((5, 28.2), (27, (28.2, 22)[i % 2])), "puff": ((26 + i % 3, 14 - i, 2.0), (28, 7 - i, 1.5)) if i % 2 else ((28, 9 - i, 1.6),), "f": i % 4, **k})  # noqa: E731
    spent = [C(x=16.6, sy=0.95, mouth=0.3, eye=0, heat=0.5, heap=1, fists=((5.4, 28.2), (27.6, 28.2))), cough(1), cough(2), cough(3), cough(4), cough(5), C(y=0.4, sy=0.95, mouth=0.5, eye=1, heat=0.5, heap=1, fists=((4.6, 28.2), (27.6, 28.2))), C(y=1, mouth=0.6, eye=1, heat=0.8, heap=1, fists=((4.6, 28.2), (27.6, 28.2))), C(y=1, mouth=0.5, eye=1, brow=1, heat=1.0, heap=0.8, fists=((6, 28.2), (26.6, 28.2))), C(y=0.5, mouth=0.3, eye=1, brow=1, heap=0.5, fists=((7.6, 28.2), (25, 28.2)))]
    hit = [C(y=2.4, x=14, deg=-16, mouth=0.9, eye=0, brow=1, heat=0.7, fists=((2.8, 20), (26, 15)), heap=1), C(y=1, x=15.2, deg=-7, mouth=0.6, eye=0, brow=1, heat=0.8, fists=((4.2, 26), (27, 24)), heap=1), C(y=0.6, sy=0.96, mouth=0.7, eye=1, brow=1, heap=1, fists=((4.6, 28.2), (27.6, 28.2)))]
    closing = [C(y=0.4, sy=0.96, mouth=0.3, eye=1, heap=0.5, fists=((8, 28.2), (24.6, 28.2))), C(sy=0.91, sx=1.05, heap=0.15, puff=((23, 14, 1.8),)), C(sy=1.0, breath=1, puff=((24, 8, 1.6),))]
    # It falls open. The fire in it looks about once more, and goes out.
    last = C(y=0, sy=0.9, sx=1.06, mouth=1.0, eye=0, heat=0.8, fists=((4.8, 28.2), (27.4, 28.2)), heap=1)
    parts = ((None, 0, 0, 0), (last.poly([(-4, -4), (15, -4), (12, 22), (-4, 24)]), -5, -50, 0), (last.poly([(15, -4), (36, -4), (36, 22), (12, 21)]), 6, 70, 2), ((4.8, 28.2, 3.6), -3, -90, 0), ((27.4, 28.2, 3.6), 3, 90, 0))

    def fire(p, k):
        p.at = (6, 8)
        h = (0, 6, 7, 4.6, 2.4, 0)[k]
        if h:
            g = p.blob([(13.4, 27), (13.0 + 0.6 * (k % 2), 27 - h * 0.5), (15.6 + (1.2 if k % 2 else -0.8), 27 - h * 1.5), (18.0, 27 - h * 0.6), (18.6, 27)])
            p.put(g, E[4])
            p.put(p.ell(16, 26.4 - h * 0.25, 1.5, h * 0.4) & g, E[5])
            if h > 4:
                p.put(p.rect(14.6, 26 - h * 0.4, 14.6, 26.6 - h * 0.4) | p.rect(17, 26 - h * 0.4, 17, 26.6 - h * 0.4), INK)
        elif k == 5:
            p.steam(16, 18, 2.0, soft=True)
            p.steam(18, 11, 1.4, soft=True)
    death = [C(y=3, x=14.6, deg=-18, mouth=1.1, eye=2, heat=1.8, fists=((2.8, 15), (26, 11)), heap=1), C(y=0.6, sy=0.98, mouth=0.9, eye=1, heat=1.2, fists=((4.4, 26), (27.8, 26)), heap=1), last, *fall_apart(last, parts, FL + 8, steps=(0.35, 0.75, 1.0, 1.0, 1.0, 1.0), cold_from=1, tag="coal", extra=fire)]
    return dict(hidden=hidden, hidden_look=look, peek=peek, idle=idle, act=act, bite=bite, spent=spent, spent_hit=hit[:2], shut=closing, flinch=hit, death=death)


# --- Ratchet Hen (box 18x18) ---------------------------------------------------------------------
def hen(y=0.0, x=15.6, deg=0.0, head=(0, 0, 0), key=0, feet=((13.6, 31), (18, 31)), beak=0.0, eye=1, cap=0.0, wing=0.0, egg=None, puff=(), heat=1.0, f=0, tag=""):
    p = cell()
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
        g = p.ell(*egg, 2.7, 3.1) & p.rect(-6, -8, 37, 30)
        p.ring(g)
        p.put(g, E[4] if heat > 0.4 else CLAY[3])
        if heat > 0.4:
            p.put(p.ell(egg[0] + 0.5, egg[1] - 0.6, 1.5, 1.8), E[5])
    return p.done(True, tag)


def hen_frames():
    """How it moves: by clockwork, a tooth at a time. Nothing in it eases; what eases is the steam."""
    def N(**k):
        return hen(**{"tag": "hen", **k})
    peck = ((0, 0, 0), (0, 0, 0), (1.2, 0, 8), (1.2, 0, 8), (0.6, -0.4, -6), (0.6, -0.4, -6), (-0.4, 0, 0), (-0.4, 0, 0))
    idle = [N(head=peck[i], key=i // 2, cap=0.7 * (i == 5), y=0.5 * (i % 4 == 2)) for i in range(8)]
    # It runs down in the middle of a look; then something slips, and it is off again as if nothing had been.
    look = [N(head=(1.2, 0, 8), key=1), N(head=(1.4, 1.2, 16), key=2, wing=-0.2), N(head=(1.4, 2.8, 26), key=2, eye=0, wing=-0.4), N(head=(1.4, 3.2, 28), key=2, eye=0, wing=-0.4), N(head=(1.4, 3.2, 28), key=2, eye=0, wing=-0.4), N(y=2, deg=-4, head=(0, -1.8, -14), key=3, eye=2, cap=1.6, wing=1.4, puff=((16, 3, 1.8),)), N(y=0.4, head=(-0.6, -0.8, -8), key=0, eye=2, cap=0.8, wing=0.8, puff=((14, -1, 2),)), N(head=(0.8, 0, 6), key=1), N(head=(0, 0, 0), key=2)]
    walk = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        walk.append(N(y=abs(K.sin(a)) * 1.6, deg=4 + 4 * K.cos(a), head=((2.4, 1.2, -1.4, -1.4)[i % 4], 0, (4, 0, -4, 0)[i % 4]), key=i, wing=0.9 * abs(K.sin(a)), feet=((15.8 + 4.4 * K.cos(a), 31 - max(0, -K.sin(a)) * 3.4), (15.8 - 4.4 * K.cos(a), 31 - max(0, K.sin(a)) * 3.4))))
    turn = [mirrored(N(head=(-2.6, 0, 0), key=1, x=16, feet=((14.4, 31), (17.4, 31))), AX), mirrored(N(y=1, head=(-6.4, -0.4, 0), key=2, x=16, feet=((15, 30), (17, 31)), eye=0, wing=0.6), AX), N(y=1, head=(-5.4, -0.4, 0), key=2, x=16, feet=((15, 31), (17, 30)), wing=0.6), N(head=(-1.4, 0, 4), key=3, feet=((14, 31), (17.6, 31)))]
    notice = [N(y=-1, deg=4, head=(0.6, 1.4, 10), key=0, eye=0), N(y=2.6, deg=-8, head=(0, -2.2, -8), key=1, eye=2, cap=1.8, wing=2.2, feet=((12.6, 29), (18, 29)), puff=((16, 1, 1.6),)), N(y=1, deg=-6, head=(0, -2, -6), key=2, eye=2, cap=1.2, wing=1.6, puff=((14, -3, 2),)), N(y=-0.4, deg=3, head=(1.4, 0, 8), key=3, wing=0.3)]
    act = [N(y=-1, deg=3, head=(-1, 1.2, 8), key=1, wing=0.3), N(y=-1.8, deg=-3, head=(-1.4, 2.0, 14), key=2, wing=0.5, eye=0, cap=0.4), N(y=-2.0, deg=-6, head=(-1.8, 2.2, 16), key=3, wing=0.6, eye=0, cap=0.9, puff=((16, 5, 1.2),)), N(y=-1.6, deg=-8, head=(-1.6, 1.0, 4), key=0, wing=1.0, eye=0, cap=1.5, puff=((15, 1, 1.6), (21, 4, 1.2))), N(y=-0.6, deg=-10, head=(-1, -0.6, -14), key=1, wing=1.5, eye=2, cap=2.2, puff=((13, 0, 2), (21, -2, 1.5))),
           N(y=0, deg=-12, head=(-0.6, -1.8, -28), key=2, beak=0.5, wing=2.0, eye=2, cap=3.0, puff=((11, 1, 2.2), (20, -4, 1.8)))]
    call = [N(y=1.4, deg=-13, head=(0, -2.4, -38), key=3, beak=1.6, eye=2, cap=3.4, wing=2.6, puff=((10, 1, 2.4), (22, -5, 2)), egg=(8, 25)), N(y=0.8, deg=-12, head=(0, -2.2, -34), key=0, beak=1.4, eye=2, cap=2.6, wing=2.2, puff=((7, -2, 2.4), (25, -5, 1.6)), egg=(5, 24)), N(y=0.6, deg=-10, head=(0, -2, -32), key=1, beak=1.5, eye=2, cap=2.2, wing=2.0, puff=((5, -4, 1.8),), egg=(3, 27.6)), N(y=0.4, deg=-8, head=(0, -1.6, -24), key=2, beak=1.0, eye=0, cap=1.4, wing=1.4, egg=(1.6, 27)), N(y=0, deg=-4, head=(-0.4, -0.6, -8), key=3, beak=0.3, cap=0.6, wing=0.7, egg=(1, 27.6))]
    settle = [N(y=-1, deg=2, head=(-3.4, 1.4, 10), key=0, eye=2, egg=(1, 27.6), cap=0.2), N(y=-0.6, head=(-2, 0.6, 4), key=1, eye=0, egg=(1, 27.6), heat=0.3, wing=0.4), N(head=(0, 0, 0), key=2, egg=(1, 27.6), heat=0.3)]
    flinch = [N(y=1.4, x=15.4, deg=-16, head=(-2, 0, -30), beak=1, eye=0, cap=2.8, wing=2.4, key=1, feet=((13, 30), (19, 28)), puff=((16, 2, 1.8),)), N(y=0.4, deg=-8, head=(-1, 0, -12), beak=0.5, eye=0, cap=1, wing=1.2, key=2, puff=((14, -3, 1.6),)), N(y=-0.6, deg=4, head=(0.8, 0.8, 8), eye=0, key=3)]
    # The spring goes: the key whirls round, the cap flies off, it sits down; and there was one more egg.
    last = N(y=-2.4, deg=10, head=(1.4, 3, 24), eye=0, beak=0.5, cap=1.0, key=0, feet=((9, 31), (21, 31)))
    parts = ((None, 0, 0, 0), (last.poly([(-4, -4), (9.5, -4), (9.5, 19), (-4, 20)]), -2, -130, 0), (last.poly([(5, 14), (17, 14), (18, 24), (5, 23)]), -2, -40, 2), ((23.6, 19.4, 6.4), 4, 84, 0))

    def egg(p, k):
        p.at = (6, 8)
        x = (15.5, 15.5, 15.5, 14.8, 16.2, 15.5)[k]
        g = p.ell(x, 28, 2.7, 3.1) & p.rect(-6, -8, 37, 30)
        p.ring(g)
        hot = k < 5
        p.put(g, E[4] if hot else CLAY[3])
        p.put(p.ell(x + 0.5, 27.4, 1.5, 1.8), E[5] if k < 4 else E[4] if hot else CLAY[4])
    death = [N(y=2.4, x=16.4, deg=-18, head=(-2, 0, -44), beak=1.4, eye=2, cap=3.4, wing=2.4, key=2, feet=((13, 29), (20, 27)), puff=((20, 1, 2),)), N(y=1, x=16, deg=-8, head=(-1, -1, -20), beak=1, eye=2, cap=5, wing=2.0, key=1, puff=((18, -3, 2.4), (24, 0, 1.6))), N(y=0, x=16, deg=2, head=(0.6, 1, 10), beak=0.5, eye=0, cap=2, wing=1.0, key=3, puff=((20, -4, 2),)), last,
             *fall_apart(last, parts, FL + 8, steps=(0.35, 0.75, 1.0, 1.0, 1.0, 1.0), cold_from=1, tag="hen", extra=egg)]
    return dict(idle=idle, idle_look=look, walk=walk, turn=turn, notice=notice, act=act, call=call, settle=settle, flinch=flinch, death=death)


ENEMIES = {"cinderstoat": rows(stoat_frames), "coldcoal": rows(coal_frames), "ratchethen": rows(hen_frames)}
