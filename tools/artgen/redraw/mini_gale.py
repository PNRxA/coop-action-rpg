"""The six mini-bosses of the Galewell and their effect sheets: the Kite-Abbot (a robe on kite spars with a
paper face), the Weathercock (iron cockerel on a pivot), Cantor Nine (an armless singer hung with chimes),
the Last Standard (four thin arms, one banner), the Held Breath (a stitched skin bag) and Saint Nobody (an
empty gilded vestment). What they share is in redraw/mini_gale_kit.py.

All face right. Walkers stand on the last row but one; the last row is outline. Every windup row ends in the
pose the game holds. The Kite-Abbot flies: the bottom of its box is row 40, where its heap also settles.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .mini_gale_kit import (A_C, A_D, A_M, A_W, BONE, BRASS, INK, IRON, OCHRE, PAPER, ROSE, SAND, SKIN, STORM, VOID, VOID2,
                            WIND, WIND_D, WOOD, G, bez, broken, by_name, chain, fade, glow_overlay, ik, local, pol)


# --- The Kite-Abbot (80x64, anchor (40, 40), box 28x30, flies) -----------------------------------
def _abbot_sleeve(p, q, side, ang, hang, l, far, depth=15.0, flap=0.0):
    """A sleeve on its spar. ang: the spar's direction (0 = straight out, + = down); hang: the way the
    cloth falls, in body degrees (90 = down); flap: billow of the lower edge."""
    b = -0.24 if far else 0.0
    s = side
    root = (s * 4.0, -1.0)
    tip = (root[0] + s * l * K.cos(math.radians(ang)), root[1] + l * K.sin(math.radians(ang)))
    dx, dy = K.cos(math.radians(hang)), K.sin(math.radians(hang))
    at = lambda t, d: (root[0] + (tip[0] - root[0]) * t + dx * d, root[1] + (tip[1] - root[1]) * t + dy * d)
    m = p.blob(q(at(0, -2.4), at(0.5, -2.6), at(0.98, -2.4), at(1.05, depth * 0.45), at(1.0, depth), at(0.72, depth * 0.80 + flap),
                 at(0.42, depth * 0.66 - flap * 0.6), at(0.0, depth * 0.62)))
    p.cloth(m, OCHRE, b, folds=[(q(at(0.34, 1))[0], q(at(0.40, depth * 0.62))[0]), (q(at(0.68, 1))[0], q(at(0.72, depth * 0.72))[0])])
    # the open cuff: rose lining, nobody inside
    c = q(at(0.99, depth * 0.5))[0]
    a = math.degrees(math.atan2(*reversed([u - v for u, v in zip(q((dx, dy))[0], q((0, 0))[0])])))
    e = p.ell(c[0], c[1], depth * 0.50, 3.0, math.radians(a))
    p.flat(e, ROSE, 3 if far else 4)
    p.put(p.ell(c[0], c[1], depth * 0.50 - 1.6, 1.6, math.radians(a)), VOID)
    s0, s1 = q(at(0.0, -2.0))[0], q(at(1.16, -2.0))[0]
    r = p.cap(s0, s1, 0.9)
    p.flat(r, WOOD, 4 if far else 5)
    p.put(p.cap(q(at(1.08, -2.0))[0], s1, 1.0) & r, WOOD[6])


def _abbot_face(p, o, deg, look="calm", sx=1.0, hot=0.0):
    """The diamond of paper. look: calm, open (light in its slits), x, torn."""
    q = local(o, deg, sx, 1.0)
    m = p.poly(q((0.5, -13), (8.8, -1.5), (0, 11.5), (-8.2, -1.0)))
    p.form(m, PAPER, 0.06, radius=3, cuts=(0.2, 0.36, 0.60, 1.1))
    p.put(p.poly(q((0.5, -13), (-9, -1), (0, 11.5), (-2.6, -1))) & m & R.erode(m), PAPER[4])     # the paper is creased down its spine
    p.put(p.poly(q((-7.0, -2.6), (0.5, -12), (8, -2.8), (0.5, -8.8))) & m, OCHRE[4])           # a shaven crown, painted on
    for u in (-2.6, 3.8):
        if look == "x":
            a = [q((u + i, 0.0 + j))[0] for i, j in ((-1.6, -1.4), (1.6, 1.6), (-1.6, 1.6), (1.6, -1.4))]
            p.put((p.line(a[0], a[1]) | p.line(a[2], a[3])) & m, INK)
        elif hot > 0:
            e = p.poly(q((u - 2.8, -2.0), (u + 2.8, -2.0), (u + 1.8, 2.4), (u - 1.8, 2.4))) & m      # the lids open on lamp light
            p.put(e, INK)
            e = p.ell(*q((u, 0.3))[0], 1.7, 1.2 if hot < 0.5 else 1.6) & m
            p.put(e, A_C if hot > 0.5 else A_M)
            if hot >= 1:
                p.put(p.ell(*q((u, 0.2))[0], 1.0, 1.0), A_W)
        else:
            a = q((u - 2.0, -0.8), (u - 0.8, 0.7), (u + 0.8, 0.7), (u + 2.0, -0.8))
            p.put((p.line(a[0], a[1]) | p.line(a[1], a[2]) | p.line(a[2], a[3])) & m, INK)
    for u in (-4.0, 5.0):
        p.put(p.ell(*q((u, 3.2))[0], 1.4, 1.1) & m & R.erode(m), ROSE[5])
    a = q((-1.6, 5.0), (-0.4, 6.4), (1.6, 6.4), (2.8, 5.0))
    if look == "x":
        p.put(p.ell(*q((0.6, 6.0))[0], 1.4, 1.2), INK)
    else:
        p.put((p.line(a[0], a[1]) | p.line(a[1], a[2]) | p.line(a[2], a[3])) & m, ROSE[2])
    if look in ("torn", "x"):
        p.put(p.poly(q((9, -6), (3.6, -4.4), (5.2, -2.6), (3.2, -1.0), (9, -0.2))) & m, VOID2)


def _abbot_tail(p, o, degs, step=5.4):
    pts = chain(o, step, *degs)
    p.cord(pts, tone=4)
    for i in range(1, len(pts)):
        a = degs[i - 1]
        d = a + (62 if i % 2 else -62)
        p.slip(*pts[i], d, 6.0 if i < len(pts) - 1 else 7.4, 1.8, ROSE if i % 3 == 2 else PAPER, mark=False, t=4 if i % 3 == 2 else 5)
    return pts


def abbot(o=(40, 21), deg=0.0, arms=(8.0, 6.0), hang=(96, 88), l=(25, 25), depth=16.5, hem=(0.0, 0.0), face=(2.0, -5.0), fdeg=4.0,
          look="calm", hot=0.0, tail=(100, 84, 98, 110), flap=0.0, bound=False, fold=False, extra=None, first="far", tag="kiteabbot", wide=1.0, step=4.8):
    """o: where the spars cross. arms: far (right on the sheet? no: the back one is left) and near spar angles;
    hem: (sideways, up) trail of the robe's hem."""
    p = G(80, 64)
    q = local(o, deg)
    if extra:
        extra(p, q, 0)
    _abbot_tail(p, q((hem[0], 17 - hem[1]))[0], tail, step)
    _abbot_sleeve(p, q, -1, arms[0], hang[0], l[0], True, depth, flap)
    if first == "far":
        _abbot_sleeve(p, q, 1, arms[1], hang[1], l[1], False, depth, -flap)
    # the robe: a bell of cloth over the keel spar, its hem open on nothing
    w = wide
    hx_, hy_ = hem
    body = p.blob(q((-5 * w, -5), (6 * w, -5), (9.5 * w, 1), (11 * w + hx_ * 0.4, 9), (13.4 * w + hx_, 17.0 - hy_), (7 * w + hx_, 18.8 - hy_),
                    (0 + hx_, 17.4 - hy_), (-7 * w + hx_, 19.0 - hy_), (-13.0 * w + hx_, 16.4 - hy_), (-11 * w + hx_ * 0.4, 8), (-9 * w, 1)))
    p.cloth(body, OCHRE, folds=[q((-6.5, 5), (-8 + hx_ * 0.8, 15 - hy_)), q((-1, 8), (-2 + hx_ * 0.8, 16 - hy_)), q((5, 7), (6.5 + hx_ * 0.8, 16 - hy_))])
    p.put(p.blob(q((-10.5 * w + hx_, 16.4 - hy_), (0 + hx_, 15.4 - hy_), (11 * w + hx_, 16.8 - hy_), (6.4 * w + hx_, 18.2 - hy_), (0 + hx_, 16.8 - hy_),
                   (-6.6 * w + hx_, 18.2 - hy_))) & body, VOID)
    # a stole down the front
    for u in (-3.4, 5.0):
        st = p.poly(q((u - 1.6, -2), (u + 1.6, -2), (u + 2.0 + hx_ * 0.6, 13.0 - hy_), (u - 2.0 + hx_ * 0.6, 13.0 - hy_))) & body
        p.flat(st, ROSE, 4)
        p.put(p.poly(q((u - 3, 9.6 - hy_), (u + 4 + hx_ * .6, 9.6 - hy_), (u + 4 + hx_ * .6, 11 - hy_), (u - 3, 11 - hy_))) & st, BRASS[5])
    # the empty collar behind the paper
    c = q((1.0, -4))[0]
    p.flat(p.ell(c[0], c[1], 7.4, 4.4, math.radians(deg)), ROSE, 3)
    p.put(p.ell(c[0], c[1], 5.8, 3.0, math.radians(deg)), VOID)
    if first != "far":
        _abbot_sleeve(p, q, 1, arms[1], hang[1], l[1], False, depth, -flap)
    _abbot_face(p, q(face)[0], deg + fdeg, look, hot=hot)
    if bound:                                     # wound up in its own string
        for a, b in (((-15, 1), (15, 7)), ((-15, 10), (15, 2)), ((-14, 13), (14, 15))):
            pts = [q((a[0] + (b[0] - a[0]) * t / 6, a[1] + (b[1] - a[1]) * t / 6 + 2.2 * K.sin(math.pi * t / 6)))[0] for t in range(7)]
            ms = R.empty(p.w, p.h)
            for u, v in zip(pts, pts[1:]):
                ms |= p.line(u, v)
            ms &= p.rgba[..., 3] > 0
            p.put(R.shift(ms, 0, 1) & (p.rgba[..., 3] > 0), OCHRE[1])
            p.put(ms, BONE[5])
    if extra:
        extra(p, q, 1)
    return p.done(True, tag)


def _abbot_folded(f):
    """At rest: spars shut like an umbrella, face hung low, hooked on its peg by a loop."""
    p = G(80, 64)
    s = (0, 0, 1, 1)[f]
    o = (40, 12 + s * 0)
    q = local(o, 0)
    _abbot_tail(p, (39, 40 + s), (92, 88, 94 + 6 * s, 88), step=4.6)
    p.ring(p.ell(40, 5, 3, 3.4))
    p.put(p.ell(40, 5, 3, 3.4), WOOD[5])
    p.put(p.ell(40, 5, 1.6, 2.0), (0, 0, 0, 0))
    for sd in (-1, 1):
        m = p.blob(q((sd * 2, -4), (sd * 6, -2), (sd * 9.4, 8), (sd * 10.5, 22 + s), (sd * 8.4, 31 + s), (sd * 5, 27), (sd * 2, 20)))
        p.cloth(m, OCHRE, -0.22 if sd < 0 else 0.0, folds=[q((sd * 6, 4), (sd * 7, 26))])
        e = p.ell(*q((sd * 8.0, 28.4 + s))[0], 2.6, 3.4)
        p.flat(e, ROSE, 3)
        p.put(p.ell(*q((sd * 8.0, 29.0 + s))[0], 1.2, 2.2), VOID)
        p.flat(p.cap(*q((sd * 2.4, -5), (sd * 11.4, 25)), 0.9), WOOD, 5 if sd > 0 else 4)
    m = p.blob(q((-3.5, -5), (3.5, -5), (6.6, 6), (7.4, 20), (6, 29.4 + s), (0, 27 + s), (-6, 29.4 + s), (-7.4, 20), (-6.6, 6)))
    p.cloth(m, OCHRE, folds=[q((-3, 8), (-4, 26)), q((3.4, 16), (3.8, 27))])
    p.flat(p.ell(40.4, 11, 5, 3), ROSE, 3)
    p.put(p.ell(40.4, 11, 3.6, 1.8), VOID)
    _abbot_face(p, (41, 21.4 + (0, 1, 1, 0)[f]), 0)
    return p.done(True, "kiteabbot.rest")


def abbot_frames():
    B = abbot
    w4 = lambda f, ph=0.0, a=1.0: K.wave(f, 4, ph, a)
    idle = [B(o=(40, 21 + round(w4(f))), arms=(6 + w4(f, 0.2, 6), 4 + w4(f, 0.25, 6)), hang=(98 + w4(f, 0.4, 8), 92 + w4(f, 0.4, 8)),
              hem=(w4(f, 0.3, 1.4), 0), fdeg=3 + w4(f, 0.3, 3), flap=w4(f, 0.3, 1.6),
              tail=[96 + w4(f, 0.3 + 0.16 * i, 8 + 6 * i) for i in range(4)]) for f in range(4)]

    # a: up on its string, sleeves thrown up behind, then a dive on the face
    aw = [B(o=(39, 22), deg=-6, arms=(-20, -20), hang=(110, 80), hot=0.2, l=(24, 24), tail=(110, 120, 130, 120)),
          B(o=(39, 25), deg=4, arms=(-46, -46), hang=(132, 48), hem=(-1, 0), hot=0.6, face=(3, -3), tail=(120, 140, 150, 150), l=(21, 21), depth=14),
          B(o=(39, 28), deg=10, arms=(-64, -62), hang=(152, 28), hem=(-2, 1), hot=1.0, face=(3.6, 1), fdeg=8, tail=(140, 160, 172, 176), l=(20, 20),
            depth=13, wide=0.94)]

    def streak(p, q, k):
        if k == 0:
            for i, (u, l) in enumerate(((-12, 15), (-6, 20), (8, 18), (13, 12))):
                a, b = q((u, 26), (u, 26 + l))
                p.under(p.cap(a, b, 0.7), WIND if i % 2 else WIND_D)
    dive = [B(o=(46, 30), deg=138, arms=(58, 60), hang=(96, 84), l=(20, 20), hem=(0, 1), hot=1.0, face=(0, -7), fdeg=-134 + 14, step=3.4, tail=(200, 190, 184, 180), extra=streak, wide=0.86),
            B(o=(47, 32), deg=146, arms=(68, 70), hang=(96, 84), l=(20, 20), hem=(0, 0), hot=1.0, face=(0, -8), fdeg=-140 + 14, step=3.4, tail=(204, 196, 178, 186), extra=streak, wide=0.82),
            B(o=(43, 25), deg=30, arms=(-10, 24), hang=(70, 110), hem=(-3, 1), hot=0.6, tail=(150, 170, 190, 200), flap=2)]

    # b: a sleeve drawn back full of slips, then the throw
    def fan(n, at, a0, da, r):
        def ex(p, q, k):
            if k:
                for i in range(n):
                    x, y = pol(q(at)[0], a0 + da * i, r)
                    p.slip(x, y, a0 + da * i, 7, 2.0)
        return ex
    bw = [B(o=(40, 21), deg=-4, arms=(10, -20), hang=(96, 100), hot=0.2),
          B(o=(37, 23), deg=-12, arms=(20, -30), hang=(90, 100), l=(23, 20), hot=0.6, extra=fan(2, (22, -8), -100, 44, 1)),
          B(o=(33, 26), deg=-18, arms=(34, -36), hang=(84, 96), l=(22, 19), depth=13, hot=1.0, face=(2, -3), extra=fan(4, (18, -9), -122, 38, 3),
            tail=(80, 60, 50, 44))]
    bs = [B(o=(43, 23), deg=14, arms=(-20, 4), hang=(110, 150), l=(24, 21), hot=1.0, first="near", face=(4, -4), extra=fan(3, (25, 5), -56, 38, 1),
            tail=(130, 150, 160, 160), hem=(-2, 0)),
          B(o=(44, 23), deg=16, arms=(-24, 16), hang=(112, 130), l=(24, 24), hot=0.6, first="near", face=(4, -4), tail=(140, 160, 170, 160), hem=(-2, 0)),
          B(o=(41, 22), deg=6, arms=(-6, 14), hang=(100, 100), hot=0.2, tail=(110, 120, 120, 100))]

    # c: laid flat on the wind, one sleeve for a prow
    cw = [B(o=(39, 21), deg=-16, arms=(14, -14), hang=(100, 100), hot=0.2, tail=(70, 60, 60, 60)),
          B(o=(36, 25), deg=-38, arms=(34, 4), hang=(110, 110), hot=0.6, l=(22, 22), tail=(50, 40, 44, 50)),
          B(o=(31, 28), deg=-56, arms=(48, 24), hang=(110, 124), hot=1.0, l=(20, 23), face=(2, -4), fdeg=30, tail=(44, 30, 20, 10), wide=0.94)]

    def gust(p, q, k):
        if k == 0:
            for y, x0, x1 in ((14, 3, 22), (24, 2, 14), (40, 6, 26)):
                p.under(p.cap((x0, y), (x1, y), 0.7), WIND if y != 24 else WIND_D)
    cs = [B(o=(50, 25 + b), deg=78, arms=(40 + b * 3, 34 - b * 3), hang=(100, 82), l=(22, 22), hem=(0, -2), hot=1.0, face=(0, -6), fdeg=-62, extra=gust,
            tail=(172 + 8 * b, 184 - 10 * b, 176 + 8 * b, 186), wide=0.86, depth=12) for b in (0, 1, -1)]
    cs.append(B(o=(44, 22), deg=24, arms=(-14, -30), hang=(110, 100), hem=(-3, 0), hot=0.2, tail=(150, 160, 170, 160), flap=2))

    # tangled: turned half over, wrapped in its own string, one spar snapped
    tired = [B(o=(40, 22), deg=24 + w4(f, 0, 4), arms=(64, 48 + w4(f, 0.2, 3)), hang=(100, 74), l=(19, 20), depth=11, face=(5, -2), fdeg=16 + w4(f, 0.25, 4),
               look="torn", bound=True, tail=[78 + w4(f, 0.2 * i, 8) for i in range(4)], wide=0.92, first="near") for f in range(4)]
    hurt = [B(o=(37, 23), deg=-20, arms=(-24, -16), hang=(80, 70), l=(24, 20), look="x", hem=(3, 0), tail=(50, 40, 60, 80), face=(-1, -6), fdeg=-14, flap=2),
            B(o=(38, 21), deg=-10, arms=(-12, -10), hang=(90, 80), look="x", hem=(2, 0), tail=(70, 60, 80, 90), face=(0, -5), fdeg=-8)]
    last = B(o=(40, 20), deg=12, arms=(40, -36), hang=(78, 60), look="x", hem=(-1, 1), tail=(100, 130, 100, 80), face=(3, -4), fdeg=20, l=(22, 24))
    seeds = ((20, 28, -4, 60, 0), (62, 14, 2, 50, 0), (40, 52, -6, 80, 0), (33, 34, -3, -14, 0), (49, 34, 6, 20, 0), (36, 22, 0, 10, 5), (45, 14, 8, 30, 4))
    death = [B(o=(36, 24), deg=-28, arms=(-34, -10), hang=(70, 60), l=(23, 21), look="x", hem=(4, 1), hot=0, tail=(40, 30, 50, 70), face=(-2, -7), fdeg=-20), last]
    heap = broken(last, seeds, 40, tag="kiteabbot.death", steps=(0.34, 0.7))
    death += heap + [_abbot_heap(0), _abbot_heap(1)]
    return {"rest": [_abbot_folded(f) for f in range(4)], "idle": idle, "a_windup": aw, "a": dive, "b_windup": bw, "b": bs, "c_windup": cw, "c": cs,
            "tired": tired, "hurt": hurt, "death": death}


def _abbot_heap(k):
    """What is left on the ground (row 40): a flat robe, crossed spars, the paper face on top, smiling."""
    p = G(80, 64)
    for x, r in ((16, 3.4), (62, 3.0)) if k == 0 else ():
        p.puff(x, 38, r)
    p.flat(p.cap((13, 39), (43, 26), 0.9), WOOD, 4)
    p.cloth(p.blob(((14, 40.6), (17, 35), (27, 32 + k), (38, 29 + k), (50, 31 + k), (61, 34), (67, 40.6), (40, 40.6))) & p.rect(0, 0, 79, 40), OCHRE,
            folds=[((28, 33), (24, 39)), ((36, 33), (35, 39)), ((56, 34), (59, 39))])
    p.flat(p.blob(((52, 40.6), (54, 36), (60, 35), (64, 38), (63, 40.6))) & p.rect(0, 0, 79, 40), ROSE, 4)
    p.put(p.blob(((55, 40), (57, 37.4), (60, 37.4), (61, 40))) & p.rect(0, 0, 79, 39), VOID)
    p.flat(p.cap((38, 38), (69, 27), 0.9), WOOD, 5)
    p.slip(20, 34, 150, 6, 1.8)
    p.slip(66, 38, 4, 7, 1.6, ROSE, t=4, mark=False)
    _abbot_face(p, (42, 28 + k), 66 + 6 * k, "torn")
    p.rgba[41:] = 0
    p.put(p.rect(0, 41, 79, 41) & R.shift(p.rgba[..., 3] > 0, 0, 1) & ~(p.rgba[..., 3] > 0), INK)
    return p.done(True, "kiteabbot.heap")


def kiteabbot_slip():
    out = []
    for f in range(4):
        p = G(16, 16)
        a = (20, 65, 110, 155)[f]
        w = (3.4, 2.4, 3.4, 2.2)[f]
        q = local((8, 8), a - 90)
        m = p.poly(q((-w, -5.6), (w, -5.0), (w + 0.4, 5.6), (0, 4.0), (-w, 5.6)))
        p.flat(m, PAPER, 5)
        p.put(m & ~R.shift(m, 0, 1), PAPER[6])
        p.put(m & ~R.shift(m, 0, -1), PAPER[4])
        p.put(p.line(*q((0, -2.6), (0, 2.0))) & m, ROSE[3])
        p.put(p.line(*q((-1.4, 0), (1.4, 0))) & m, ROSE[3])
        e = R.dilate(m) & ~m & p.poly(q((-9, -9), (9, -9), (9, -4.0), (-9, -4.0)))
        p.put(e, ROSE[4])
        out.append(p)
    return {"fly": out}


ENEMIES = {"kiteabbot": by_name(abbot_frames)}
ENEMY_FX = {"kiteabbot_slip": by_name(kiteabbot_slip)}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
