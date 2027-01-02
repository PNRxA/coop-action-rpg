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

from .foe_kit import between, enliven, keyed, mirrored, told
from .mini_gale_kit import (A_C, A_M, A_W, BONE, BRASS, INK, IRON, OCHRE, PAPER, ROSE, SAND, SKIN, STORM, VOID, VOID2,
                            WIND, WIND_D, WOOD, G, bez, by_name, chain, fade, glow_overlay, ik, local, pol)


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


def _abbot_folded(f, up=0.0, deg=0.0):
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
    _abbot_face(p, (41, 21.4 + (0, 1, 1, 0)[f] + up), deg)
    return p.done(True, "kiteabbot.rest")


def abbot_frames():
    B = keyed(abbot)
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
    # the face comes up, goes down again; then the spars spring open like an umbrella's
    shut_ = B(o=(40, 15), arms=(68, 66), hang=(98, 86), l=(21, 21), depth=8, wide=0.7, look="calm", face=(1.6, 2), tail=(92, 88, 96, 90))
    wake = [_abbot_folded(0, -2.6, -5), _abbot_folded(0, 0.6), between(B, shut_, idle[0], 0.25), between(B, shut_, idle[0], 1.14), between(B, shut_, idle[0], 0.95)]
    # its string is let go: for once it flies as it likes; then, with nobody at the other end, it comes down like a leaf
    last = B(o=(40, 20), deg=12, arms=(40, -36), hang=(78, 60), look="x", hem=(-1, 1), tail=(100, 130, 100, 80), face=(3, -4), fdeg=20, l=(22, 24))
    leaf = lambda o, deg, tail, **k: B(**{**dict(o=o, deg=deg, arms=(6, 4), hang=(100, 82), look="calm", tail=tail), **k})   # noqa: E731
    death = told(B, B(o=(36, 24), deg=-28, arms=(-34, -10), hang=(70, 60), l=(23, 21), look="x", hem=(4, 1), hot=0, tail=(40, 30, 50, 70), face=(-2, -7), fdeg=-20), 0.55, last,
                 leaf((41, 19), 4, (70, 50, 70, 90), hem=(1, 1)), leaf((43, 16), -5, (100, 130, 150, 130), arms=(-4, -6), hem=(-1, 2)), leaf((43, 15), -3, (90, 120, 150, 160), arms=(-6, -8), hem=(-1, 2)),
                 leaf((31, 19), -24, (20, 0, -10, 0), hem=(4, 3), fdeg=-10, step=3.8), leaf((48, 21), 24, (160, 180, 190, 180), hem=(-4, 3), fdeg=12, step=3.8), leaf((35, 23), -15, (20, 4, -6, 4), hem=(3, 5), fdeg=-6, step=3.4, look="torn"), _abbot_heap(0), _abbot_heap(1))
    return dict(enliven(B, {"rest": [_abbot_folded(f) for f in range(4)], "wake": wake, "idle": idle, "a_windup": aw, "a": dive, "b_windup": bw, "b": bs, "c_windup": cw, "c": cs,
            "tired": tired, "hurt": hurt, "death": death}, 40, dict(wide=0.62, arms=(2.0, 2.0), hang=(92, 90)),
                   (dict(deg=-9.0, arms=(18.0, -4.0), face=(3.0, -5.0)),
                    dict(deg=-12.0, arms=(24.0, -8.0), hem=(-2.0, 0.0)),
                    dict(deg=9.0, arms=(-4.0, 18.0), face=(1.0, -4.0), hem=(2.0, 0.0)),
                    dict(deg=2.0, face=(2.0, -2.0), fdeg=14.0, flap=0.3))))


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
        p.put(p.poly(q((-1.1, -2.4), (1.1, -2.4), (1.1, 2.0), (-1.1, 2.0))) & m, ROSE[3])
        e = R.dilate(m) & ~m & p.poly(q((-9, -9), (9, -9), (9, -4.0), (-9, -4.0)))
        p.put(e, ROSE[4])
        p.tidy()
        out.append(p)
    return {"fly": out}


# --- The Weathercock (80x80, anchor (38, 79), box 24x48) -----------------------------------------
def _plume(p, root, ang, l, w, curl=0.0, bias=0.0, vein=True):
    """A tail plume cut from sheet iron: a blade that widens, bends by `curl` degrees and ends in two teeth."""
    n = 6
    pts, a = [root], ang
    for _ in range(n):
        pts.append(pol(pts[-1], a, l / n))
        a += curl / n
    ws = (0.34, 0.62, 0.86, 1.0, 1.0, 0.92, 0.5)
    up, lo = [], []
    for i, q in enumerate(pts):
        d = ang + curl * i / n
        up.append(pol(q, d - 90, w * ws[i]))
        lo.append(pol(q, d + 90, w * ws[i]))
    end = [pol(pts[-1], a, 2.2), pol(pts[-1], a, -2.4), pol(pol(pts[-1], a, 0.4), a + 90, w * 0.8)]
    m = p.poly(up + end + lo[::-1])
    p.form(m, IRON, bias, radius=2, cuts=(0.24, 0.45, 0.74, 0.97))
    if vein:
        ln = R.empty(p.w, p.h)
        for u, v in zip(pts[1:-1], pts[2:]):
            ln |= p.line(u, v)
        p.put(ln & R.erode(m), IRON[2 if bias < -0.1 else 3])
    return pts[-1]


def cock(hip=(35, 48), deg=0.0, head=(50, 20), neck=(3, -7), hdeg=0.0, beak=0.0, tail=(196, 26), tl=25.0, curl=26.0, plumes=5, wing=0.0, bars=17.0,
         tilt=0.0, foot=(38, 78), knee=0.0, pen=(172, 186, 172, 186), hot=0.0, eye="open", pl=5.0, bias=0.0, wl=17.0, extra=None, tag="weathercock"):
    """hip: middle of the body; head: middle of the head; tail: (direction of the lowest plume, step to the next);
    wing: lift in degrees; bars: half length of the crossbars; knee: how far the leg buckles sideways."""
    p = G(80, 80)
    q = local(hip, deg)
    if extra:
        extra(p, 0)
    # tail, back plume first
    rump = q((-8, -1))[0]
    for i in range(plumes - 1, -1, -1):
        l = tl * (0.80, 0.98, 1.06, 0.98, 0.84, 0.7)[i]
        _plume(p, rump, tail[0] + tail[1] * i, l, 3.6, curl * (1 - 0.12 * i), bias=(0.0, -0.2, 0.0, -0.2, 0.0, -0.2)[i])
    # pivot foot: a cast dome with a toe and a spur
    fx, fy = foot
    m = p.poly(((fx - 9, fy + 0.9), (fx - 9, fy - 1.6), (fx - 4, fy - 3), (fx - 2.4, fy - 6), (fx + 2.4, fy - 6), (fx + 4, fy - 3), (fx + 10, fy - 1.6), (fx + 10, fy + 0.9)))
    p.form(m, IRON, 0.0, radius=3)
    # leg: one rod, a brass collar at the hock
    top = q((1, 7))[0]
    kn = ((top[0] + fx) / 2 + knee, (top[1] + fy - 6) / 2)
    p.path([top, kn, (fx, fy - 5)], 2.0, 1.7, IRON)
    p.ball(kn[0], kn[1], 3.0, 2.4, BRASS)
    # crossbars at the hip, knobs where letters would be
    c = q((1, 10.5))[0]
    for a, l, far in ((tilt - 24, bars * 0.62, True), (tilt, bars, False)):
        e0, e1 = pol(c, a + 180, l), pol(c, a, l)
        p.flat(p.cap(e0, e1, 0.9), IRON, 3 if far else 5)
        for e in (e0, e1):
            p.ball(e[0], e[1], 2.3 if far else 2.9, 2.3 if far else 2.9, BRASS, bound=p.rect(1, 1, 78, 78))
    p.ball(c[0], c[1], 3.4, 2.6, IRON)
    # body and neck in one plate
    sh = q((5, -5))[0]
    ctl = (sh[0] + neck[0], sh[1] + neck[1])
    pts = bez(sh, ctl, (head[0] - 5, head[1] + 7), (head[0] - 1, head[1] + 1), 8)
    body = p.blob(q((-11, -4), (-5, -9), (4, -11), (11, -7), (13, 0), (9.4, 7), (2, 10), (-6, 7), (-12, 2)))
    nk = R.empty(p.w, p.h)
    n = len(pts) - 1
    for i in range(n):
        nk |= p.taper(pts[i], pts[i + 1], 7.6 - 3.6 * i / n, 7.6 - 3.6 * (i + 1) / n)
    p.form(body | nk, IRON, 0.02 + bias, cuts=(0.24, 0.45, 0.72, 0.95))
    # hackles: short cut feathers down the neck
    for i in (2, 4, 6):
        x, y = pts[i]
        w = 6.4 - 3.6 * i / n
        d = math.degrees(math.atan2(pts[i][1] - pts[i - 1][1], pts[i][0] - pts[i - 1][0]))
        a, b, cc = pol((x, y), d + 90, w), pol((x, y), d + 180, 2.6), pol((x, y), d - 90, w)
        p.put((p.line(a, b) | p.line(b, cc)) & R.erode(nk | body), IRON[2])
    # rust where the rain runs down
    p.put(p.blob(q((6, 1), (10, 2), (8, 6), (4, 7.6), (3, 4))) & R.erode(body), WOOD[4])
    p.put(p.blob(q((7, 1.6), (9.6, 2.6), (7.4, 4.4))) & R.erode(body), WOOD[5])
    # wing: three plates riveted at the shoulder
    r = q((3, -4))[0]
    for i in (2, 1, 0):
        _plume(p, r, deg + 158 + i * 15 + wing, wl - i * 2.6, 3.4, -10, bias=-0.14 if i % 2 else 0.04, vein=False)
    p.ball(r[0], r[1], 2.6, 2.6, BRASS)
    # comb with its pennant, head, beak, wattle
    h = local(head, hdeg)
    root = h((-2.0, -8.4))[0]
    p.flat(p.cap(h((-1, -3))[0], h((-2.0, -10.4))[0], 0.9), IRON, 4)
    p.strip(root, pl, pen, 2.9, 2.0, ROSE, fork=3.0)
    m = p.poly(h((-5.4, -2), (-6.2, -7.6), (-3.2, -5.4), (-1.4, -10), (1.0, -5.8), (3.8, -8.4), (4.0, -2.4)))
    p.form(m, ROSE, -0.04, radius=2)
    up, dn = -beak * 0.45, beak
    b2 = p.poly(h((2, 1.2), (9.4 - beak * 0.05, 2.0 + dn * 0.2), (7.4, 3.6 + dn * 0.2), (1.4, 3.8)))
    p.form(b2, BRASS, -0.16, radius=2)
    b1 = p.poly(h((2, -2.6), (8, -2.2 + up * 0.1), (12.8, 0.6 + up * 0.18), (13.0, 3.4 + up * 0.16), (9.6, 1.8 + up * 0.1), (2, 2.0)))
    p.form(b1, BRASS, 0.05, radius=2)
    w_ = p.blob(h((2.0, 3.4), (5.0, 3.6), (5.4, 8.0), (3.6, 9.6), (1.8, 7.0)))
    p.form(w_, ROSE, -0.05, radius=2)
    p.form(p.ell(*h((0, 0))[0], 5.4, 4.9, math.radians(hdeg)), IRON, 0.05, cuts=(0.2, 0.4, 0.68, 0.95))
    ex, ey = h((1.6, -0.6))[0]
    if eye == "x":
        x, y = math.floor(ex), math.floor(ey)
        p.put(p.line((x - 1, y - 1), (x + 1, y + 1)) | p.line((x - 1, y + 1), (x + 1, y - 1)), INK)
    else:
        p.put(p.ell(ex, ey, 2.4, 2.2), INK)
        p.eye(ex - 1, ey - 1, hot, shut=eye == "shut")
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def _mirror(src, axis, tag=""):
    """The same drawing seen turned round: flipped about the column edge `axis`."""
    p = G(src.w, src.h)
    a = src.rgba[:, ::-1]
    d = int(2 * axis - src.w)
    p.rgba[:, max(0, d):src.w + min(0, d)] = a[:, max(0, -d):src.w - max(0, d)]
    return p.done(True, tag)


def cock_frames():
    B = keyed(cock)
    pen = lambda f, n=4, a=10.0, base=178: [base + K.wave(f, n, 0.2 * i, a) for i in range(4)]
    w4 = lambda f, ph=0.0, a=1.0: K.wave(f, 4, ph, a)
    rest = [B(hip=(35, 49), head=(47, 22), neck=(3, -8), tail=(192, 25), eye="shut", hdeg=6, bars=17, pen=[112 + w4(f, 0.2 * i, 5) + 8 * i for i in range(4)]) for f in range(4)]
    idle = [B(hip=(35, 48 + (0, 0, 1, 1)[f]), head=(50 + (0, 0, 0, -1)[f], 21 + (0, 1, 1, 0)[f]), tail=(196 + w4(f, 0.3, 2), 25), wing=w4(f, 0.25, 3), pen=pen(f)) for f in range(4)]
    walk = []
    for f in range(6):                              # it hops on its one leg, stiff as a signpost
        up = (0, 5, 8, 5, 0, 0)[f]
        sq = (3, -1, 0, 0, 1, 4)[f]
        walk.append(B(hip=(35 + (0, 1, 2, 2, 1, 0)[f], 48 - up + sq), head=(51 + (0, 2, 2, 1, 0, 0)[f], 21 - up + (3, 0, 0, 1, 2, 4)[f]), deg=(4, 8, 4, 0, -2, 2)[f], foot=(38 + (0, -2, 0, 2, 1, 0)[f], 78 - up),
                      knee=(-2, 0, 0, 0, 0, -3)[f], tail=(194 + (0, -8, -10, -2, 8, 6)[f], 25), wing=(0, 10, 22, 14, 2, 0)[f], tilt=(0, -6, -3, 4, 6, 2)[f], pen=pen(f, 6, 14)))
    # a: the neck drawn back like a hammer, then the beak
    aw = [B(hip=(34, 49), head=(43, 21), neck=(5, -5), deg=-6, tail=(186, 24), hot=0.2, pen=pen(1)),
          B(hip=(32, 51), head=(33, 23), neck=(13, -6), deg=-14, hdeg=-8, tail=(172, 22), hot=0.6, knee=-3, wing=12, pen=pen(2)),
          B(hip=(30, 53), head=(25, 26), neck=(17, -5), deg=-20, hdeg=-4, tail=(160, 21), tl=22, hot=1.0, beak=9, knee=-5, wing=26, tilt=-10, pen=pen(3))]

    def peck(k):
        def ex(p, z):
            if z == 0:
                p.arc((34, 60), 42 - k * 2, 40 - 4 * k, -112, -42, (6, 3)[k], (WIND, WIND_D)[k])
        return ex
    a = [B(hip=(43, 49), head=(65, 41), neck=(10, -7), deg=20, hdeg=24, tail=(206, 20), tl=28, curl=8, hot=1.0, beak=2, knee=2, wing=8, tilt=8, extra=peck(0), pen=(190, 180, 196, 184), pl=4.6),
         B(hip=(44, 50), head=(65, 46), neck=(9, -6), deg=24, hdeg=34, tail=(214, 21), curl=8, hot=1.0, knee=3, wing=4, tilt=10, extra=peck(1), pen=(200, 190, 200, 190), pl=4.6),
         B(hip=(38, 49), head=(55, 27), deg=8, hdeg=8, tail=(200, 24), hot=0.4, pen=pen(0))]
    # b: the tail goes up like a fan of blades, then whips forward and lets them fly
    bw = [B(hip=(36, 49), head=(50, 26), hdeg=8, tail=(208, 24), hot=0.2, pen=pen(1), deg=4),
          B(hip=(38, 51), head=(54, 33), neck=(6, -5), hdeg=14, deg=14, tail=(204, 26), tl=30, curl=10, hot=0.6, wing=8, pen=pen(2), knee=2, pl=4),
          B(hip=(38, 54), head=(56, 41), neck=(8, -5), hdeg=20, deg=20, tail=(186, 25), tl=36, curl=4, plumes=6, hot=1.0, wing=-6, pen=(170, 160, 150, 150), knee=4, pl=3.6)]

    def quills(k):
        def ex(p, z):
            if z:
                for i, (d, x) in enumerate(((-26, 0), (-6, 4), (14, 1))):
                    _plume(p, pol((50 + 4 * k + x, 34 + i * 6), d, 8 + 3 * k), d, 11, 1.9, 0, vein=False)
        return ex
    b = [B(hip=(37, 48), head=(48, 23), deg=-8, tail=(232, 27), tl=31, curl=30, hot=1.0, wing=60, extra=quills(0), pen=pen(0), hdeg=-6, beak=6),
         B(hip=(37, 48), head=(49, 22), deg=-6, tail=(226, 25), tl=26, curl=30, plumes=3, hot=0.6, wing=40, pen=pen(1), hdeg=-4, beak=4),
         B(hip=(36, 48), head=(50, 21), deg=-2, tail=(200, 25), tl=22, plumes=4, hot=0.2, wing=10, pen=pen(2))]
    # c: screws itself down on its pivot, then the whole vane spins low
    cw = [B(hip=(37, 52), head=(48, 26), neck=(2, -7), tail=(188, 22), hot=0.2, bars=19, wing=-6, pen=pen(1), knee=-2),
          B(hip=(38, 57), head=(46, 34), neck=(1, -6), tail=(176, 17), hot=0.6, bars=25, tilt=-4, wing=-10, pen=pen(2), knee=-4, hdeg=8, pl=4.4),
          B(hip=(38, 61), head=(45, 42), neck=(0, -5), tail=(168, 12), tl=30, curl=10, hot=1.0, bars=33, tilt=-2, wing=-12, pen=(200, 214, 228, 240), knee=-6, hdeg=14, pl=4.2)]

    def whirl(k):
        def ex(p, z):
            c = (39, 66)
            if z == 0:
                p.arc(c, 37, 10, 190, 350, 3.4, WIND_D)
            else:
                m = p.arc(c, 37.5, 10, (170, 10, 170)[k], (20, 160, 60)[k], (5, 5, 3)[k], WIND, behind=False)
                p.put(m & R.shift(m, 0, 1) & R.shift(m, 0, 2), WIND_D)
        return ex
    sp = dict(neck=(4, -6), curl=0, tl=28, plumes=3, hot=1.0, wing=-8, knee=0)
    c = [B(hip=(39, 58), head=(55, 42), hdeg=10, tail=(178, 12), bars=34, extra=whirl(0), pen=(186, 180, 186, 180), pl=4.4, **sp),
         _mirror(B(hip=(39, 57), head=(55, 40), hdeg=8, tail=(180, 12), bars=34, extra=whirl(1), pen=(186, 180, 186, 180), pl=4.4, **sp), 39.5),
         B(hip=(38, 55), head=(53, 35), hdeg=6, tail=(184, 14), bars=30, tilt=4, extra=whirl(2), pen=(190, 176, 190, 176), pl=4.4, **{**sp, "hot": 0.6}),
         B(hip=(36, 51), head=(50, 27), hdeg=8, tail=(196, 20), bars=21, tilt=-8, hot=0.2, deg=4, pen=pen(3), knee=2)]
    # tired: unscrewed and bent double, beak on the sill, tail dropped
    tired = [B(hip=(33, 59 + (0, 0, 1, 1)[f]), head=(56, 68 + (0, 1, 1, 0)[f]), neck=(12, 1), deg=28, hdeg=48, tail=(150, 13), tl=22, curl=-8, eye="shut", knee=-9, tilt=26 + w4(f, 0.2, 2), wing=-40 + w4(f, 0.3, 3),
               pen=[120 + 8 * i + w4(f, 0.2 * i, 6) for i in range(4)], pl=3.0, foot=(38, 78)) for f in range(4)]
    hurt = [B(hip=(32, 50), head=(38, 25), neck=(8, -6), deg=-18, hdeg=-26, tail=(172, 27), eye="x", beak=9, tilt=-16, knee=-3, wing=34, pen=(150, 130, 150, 130)),
            B(hip=(33, 49), head=(43, 23), neck=(6, -6), deg=-10, hdeg=-14, tail=(182, 26), eye="x", beak=5, tilt=-9, knee=-2, wing=16, pen=(160, 150, 160, 150))]
    # the wind drops: it turns, and turns slower, and stands; then the plates come off its tail and it folds up over its foot
    d1 = B(hip=(31, 52), head=(36, 28), neck=(9, -6), deg=-24, hdeg=-34, tail=(166, 28), eye="x", beak=10, tilt=-24, knee=-6, wing=44, hot=1, pen=(140, 120, 130, 120))
    edge = dict(bars=8.0, head=(40, 20), tail=(222, 16), neck=(0, -7), hdeg=2, eye="shut")
    stand = dict(hip=(36, 50), head=(51, 24), hdeg=8, eye="shut", tail=(192, 24))
    limp = (96, 88, 92, 90)

    def shed(*lie):
        """Tail plates on the floor, and one on its way: (root, direction)."""
        def ex(p, z):
            if z == 0:
                for at, d in lie:
                    _plume(p, at, d, 22, 3.4, 8, bias=-0.1)
        return ex
    first, lower, upper = ((17, 62), 160), ((4, 76), 2), ((8, 73), -8)
    bent = dict(hip=(33, 62), head=(54, 62), neck=(12, -5), deg=24, hdeg=50, eye="shut", knee=-9, tilt=20, wing=-34, pen=(110, 96, 92, 90), pl=3.4)
    death = [d1, B(hip=(39, 56), head=(55, 38), hdeg=10, tail=(178, 12), bars=30, extra=whirl(0), pen=(186, 180, 186, 180), pl=4.4, **{**sp, "eye": "x"}), mirrored(B(**{**edge, "head": (41, 20)}, hip=(36, 48), foot=(39, 78), pen=(170, 180, 190, 180), extra=whirl(1)), 39),
                  mirrored(B(hip=(37, 54), head=(53, 33), tail=(184, 14), bars=28, pen=(180, 170, 160, 150), pl=4.4, **{**sp, "hot": 0.3, "eye": "x"}), 38), B(**edge, pen=(140, 120, 130, 120)),
                  B(**stand, pen=(120, 100, 110, 96), tilt=6), B(**stand, pen=limp), B(**{**stand, "hip": (35, 54), "head": (52, 34), "hdeg": 24}, plumes=4, pen=limp, tilt=10, knee=-4, wing=-16, extra=shed(first)),
                  B(**bent, tail=(188, 20), plumes=3, extra=shed(lower, ((14, 50), 120))), B(**{**bent, "hip": (33, 66), "head": (55, 69)}, tail=(176, 14), plumes=2, tl=22, extra=shed(lower, ((5, 66), 30))),
                  B(**{**bent, "hip": (33, 67), "head": (55, 70), "hdeg": 58}, tail=(172, 13), plumes=2, tl=22, extra=shed(lower, upper)), B(**{**bent, "hip": (33, 67), "head": (55, 71), "hdeg": 60}, tail=(172, 13), plumes=2, tl=22, extra=shed(lower, upper))]
    return dict(enliven(B, {"rest": rest, "idle": idle, "walk": walk, "a_windup": aw, "a": a, "b_windup": bw, "b": b, "c_windup": cw, "c": c, "tired": tired, "hurt": hurt,
            "death": death}, 38, dict(bars=8.0, head=(40, 19), tail=(222, 16), neck=(0, -7)),
                   (dict(head=(55, 32), hdeg=36.0, deg=8.0, beak=0.3),
                    dict(head=(56, 35), hdeg=44.0, deg=10.0),
                    dict(head=(50, 13), hdeg=-30.0, deg=-6.0, beak=0.9, wing=14.0),
                    dict(head=(50, 12), hdeg=-34.0, deg=-7.0, beak=1.0, wing=20.0, eye="shut")), whole=()))


def weathercock_quill():
    out = []
    for f in range(3):
        p = G(16, 16)
        y = 8
        m = p.poly(((1.4, y - 2.6), (4.2, y - 1.4), (9, y - 2.9), (14.8, y + 0.2), (9, y + 2.9), (4.2, y + 1.6), (1.4, y + 2.8), (3.0, y)))
        p.form(m, IRON, 0.08, radius=2)
        p.put(p.line((3, y), (13, y)) & m, IRON[2])
        p.put(p.line((8 + f, y - 2), (10 + f, y - 1)) & m, IRON[6])
        p.put(p.px(13, y) | p.px(12, y), A_C)
        p.under(p.line((0, y - 3 + f * 2), (1 + f, y - 3 + f * 2)), WIND_D)
        out.append(p)
    return {"fly": out}


# --- Cantor Nine (64x80, anchor (32, 79), box 22x50) ---------------------------------------------
CHIMES = ((-24, 33, 0), (-19.6, 28, 1), (-15.2, 22, 0), (-10.8, 16, 1), (10.4, 15, 0), (14.6, 20, 1), (18.8, 25, 0), (23.0, 30, 1), (27.2, 35, 0))


def _chime(p, top, deg, l, bone, far, lit=0.0):
    """A hollow tube on two links of cord."""
    a = pol(top, deg, 2.5)
    b = pol(top, deg, 2.5 + l)
    p.under(p.line(top, a), WOOD[5])
    n = pol((0, 0), deg - 90, 1.0)               # towards the light when it hangs
    w = 1.7
    m = p.poly(((a[0] + n[0] * w, a[1] + n[1] * w), (b[0] + n[0] * w, b[1] + n[1] * w), (b[0] - n[0] * w, b[1] - n[1] * w), (a[0] - n[0] * w, a[1] - n[1] * w)))
    r = BONE if bone else BRASS
    k = -1 if far else 0
    p.ring(m, INK)
    p.put(m, r[4 + k])
    d = 1 if n[0] > 0.3 or (abs(n[0]) <= 0.3 and n[1] < 0) else -1
    ox, oy = (1, 0) if abs(n[0]) > 0.5 else (0, -1)
    hi, lo = m & ~R.shift(m, -ox, -oy), m & ~R.shift(m, ox, oy)
    p.put(lo, r[3 + k])
    p.put(hi, r[5 + k])
    e = p.poly([pol(b, deg - 90, 2.4), pol(pol(b, deg - 90, 2.4), deg, -2.2), pol(pol(b, deg + 90, 2.4), deg, -2.2), pol(b, deg + 90, 2.4)]) & m
    p.put(e, A_C if lit >= 1 else A_M if lit > 0 else r[2])
    return b


def cantor(o=(32, 31), deg=0.0, arms=(4.0, 4.0), swing=None, head=(1.5, -13), hdeg=0.0, mouth=2.6, hot=0.0, braid=(100, 96, 92, 90, 92, 90), hem=(0.0, 13.0), floor=78.0,
           lit=0.0, eye="shut", sag=0.0, extra=None, lens=1.0, yoke=1.0, left=tuple(range(9)), tag="cantor"):
    """o: the throat, between the shoulders; arms: droop of the back and front half of the yoke; swing: one
    direction per chime (90 = hangs); left: the chimes that still hang; hem: (sideways, half width) of the robe."""
    p = G(64, 80)
    swing = swing or [90.0] * 9
    q = local(o, deg)
    if extra:
        extra(p, 0)
    hc = q(head)[0]
    h = local(hc, deg + hdeg)
    # the braid: a bell rope down the back, with its bell
    pts = chain(h((-6, -2))[0], 7.2, *braid)
    pts = [(x, min(y, floor - 4)) for x, y in pts]
    for i in range(len(pts) - 1, 0, -1):
        a, b = pts[i - 1], pts[i]
        for t in (0.75, 0.25):
            c = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            p.flat(p.ell(c[0], c[1], 2.6, 2.3), ROSE, 4 if t > 0.5 else 3)
    bx, by = pts[-1]
    m = p.poly(((bx - 1.4, by - 2), (bx + 1.4, by - 2), (bx + 2.6, by + 2), (bx + 3.8, by + 3.6), (bx - 3.8, by + 3.6), (bx - 2.6, by + 2)))
    p.form(m, BRASS, 0.05, radius=3)
    tops = []
    for i, (u, l, bone) in enumerate(CHIMES):
        s = -1 if u < 0 else 1
        a = math.radians(arms[0 if u < 0 else 1])
        r = abs(u) * yoke
        tops.append(q((s * r * K.cos(a), 1.6 + r * K.sin(a)))[0])
    for i in [n for n in left if n < 4]:
        _chime(p, tops[i], swing[i], CHIMES[i][1] * lens, CHIMES[i][2], True, lit)
    # robe: a fluted column that spreads over the floor
    x, y = o
    hx_, hw = hem
    f = floor
    w0, w1 = 9.0, 8.0
    my = (y + f) / 2
    mx = x + hx_ * 0.35 + sag
    body = p.blob(q((-w0, 2), (0, -2), (w0, 2)) + [(mx + w1, my - 4), (x + hx_ + hw * 0.74, f - 9), (x + hx_ + hw, f + 0.4), (x + hx_, f + 1), (x + hx_ - hw, f + 0.4),
                                                  (x + hx_ - hw * 0.78, f - 9), (mx - w1, my - 4)]) & p.rect(0, 0, 63, int(floor))
    p.cloth(body, STORM, -0.02, folds=[((mx - 4, my - 6), (x + hx_ - hw * 0.5, f - 2)), ((mx + 0.5, my + 2), (x + hx_ + 0.5, f - 2)), ((mx + 4.4, my - 4), (x + hx_ + hw * 0.52, f - 2))], cuts=(0.24, 0.47, 0.80, 1.1))
    band = body & p.rect(0, int(f) - 4, 63, int(f) - 3)
    p.put(band, BONE[4])
    p.put(band & p.rect(0, 0, int(x + hx_ - 3), 79), BONE[3])
    # stole of pale cloth with nine knots
    st = p.poly(q((-3, 0), (3.4, 0)) + [(mx + 2.6, my), (x + hx_ + 3.2, f - 8), (x + hx_ - 2.6, f - 8), (mx - 2.0, my)]) & body
    p.flat(st, BONE, 4)
    p.put(st & ~R.shift(st, 1, 0), BONE[3])
    n = max(2, int((f - y) / 6))
    for i in range(1, n):
        t = i / n
        c = (o[0] + (x + hx_ - o[0]) * t + (mx - x) * math.sin(math.pi * t) * 0.8, y + 2 + (f - 9 - y) * t)
        p.put(p.rect(int(c[0]) - 1, int(c[1]), int(c[0]) + 1, int(c[1])) & st, ROSE[4 if i % 2 else 3])
    # neck in brass rings
    nk = p.taper(q((0, 0))[0], h((-1, 5))[0], 3.2, 2.8)
    p.form(nk, BRASS, 0.0)
    for t in (0.25, 0.62):
        c = [q((0, 0))[0][k] + (h((-1, 5))[0][k] - q((0, 0))[0][k]) * t for k in (0, 1)]
        p.put(p.line((c[0] - 4, c[1]), (c[0] + 4, c[1])) & nk, BRASS[2])
    # the yoke: a carved beam over the shoulders, cloth over its middle
    for s, k in ((-1, 0), (1, 1)):
        a = math.radians(arms[k])
        e = q((s * 29 * yoke * K.cos(a), 0.6 + 29 * yoke * K.sin(a)))[0]
        m = p.taper(q((0, 0.4))[0], e, 3.0, 1.7) & p.rect(1, 1, 62, 78)
        p.form(m, WOOD, -0.16 if k == 0 else 0.04, cuts=(0.24, 0.45, 0.66, 0.95))
        p.ball(e[0], e[1], 2.4, 2.4, BRASS, bound=p.rect(1, 1, 62, 78))
    m = p.blob(q((-10, 3), (-7.5, -3.0), (0, -4.4), (7.5, -3.0), (10.4, 3.4), (4, 5.2), (0, 3.6), (-4, 5.2)))
    p.cloth(m, ROSE, -0.02, radius=3)
    for i in [n for n in left if n > 3]:
        _chime(p, tops[i], swing[i], CHIMES[i][1] * lens, CHIMES[i][2], False, lit)
    # head: worn sandstone, eyes shut, all mouth
    m = p.blob(h((-6.8, -3), (-4, -8.6), (2, -9.6), (6.6, -6), (7.6, -0.5), (6.4, 6.0), (2.4, 9.4), (-2.6, 8.0), (-6.4, 3.4)))
    p.form(m, SAND, 0.18, cuts=(0.24, 0.45, 0.68, 1.02))
    # a cracked choir bell for a hat, pulled down to the brows
    k = h((-0.6, -14.6))[0]
    p.ball(k[0], k[1], 1.9, 1.7, WOOD)
    m2 = p.poly(h((-9.6, -2.2), (-7.0, -4.6), (-5.8, -10), (-3.2, -13.4), (2.0, -13.8), (5.2, -11.0), (6.8, -6.0), (9.6, -4.4), (9.8, -2.8), (0, -3.4)))
    p.form(m2, BRASS, 0.04, cuts=(0.24, 0.45, 0.72, 0.97))
    a = h((-6.4, -6.6), (6.6, -7.8))
    p.put(p.line(a[0], a[1]) & R.erode(m2), BRASS[2])
    a = h((-2.6, -6.4), (-1.6, -4.6), (-3.0, -3.0))
    p.put((p.line(a[0], a[1]) | p.line(a[1], a[2])) & m2, INK)
    for u in (-0.6, 5.0):
        a = h((u - 1.6, -1.4), (u - 0.6, -0.4), (u + 0.6, -0.4), (u + 1.6, -1.4)) if eye == "shut" else h((u - 1.4, -2.6), (u + 1.4, -0.4), (u - 1.4, -0.4), (u + 1.4, -2.6))
        if eye == "shut":
            p.put((p.line(a[0], a[1]) | p.line(a[1], a[2]) | p.line(a[2], a[3])) & m, INK)
        else:
            p.put((p.line(a[0], a[1]) | p.line(a[2], a[3])) & m, INK)
    c = h((2.8, 4.4))[0]
    if mouth <= 1:
        a = h((0.8, 5), (4.8, 5))
        p.put(p.line(a[0], a[1]) & m, INK)
    else:
        mm = p.ell(c[0], c[1], mouth * 0.92, mouth, math.radians(deg + hdeg))
        p.put(R.dilate(mm), SAND[2])
        p.put(mm, INK)
        if hot > 0:
            p.put(p.ell(c[0], c[1], mouth * 0.92 - 1, mouth - 1), A_C if hot >= 0.6 else A_M)
        if hot >= 1:
            p.put(p.ell(c[0], c[1] + 0.3, mouth * 0.92 - 2, mouth - 2), A_W)
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def cantor_frames():
    B = keyed(cantor)
    fan = lambda b, d, c=90: [c + b * s for s in (1.0, 0.8, 0.55, 0.3)] + [c - d * s for s in (0.3, 0.45, 0.6, 0.8, 1.0)]
    w4 = lambda f, ph=0.0, a=1.0: K.wave(f, 4, ph, a)
    sway = lambda f, n, a, c=90: [c + K.wave(f, n, 0.09 * i, a) for i in range(9)]
    rest = [B(o=(32, 33), head=(5, -10.5 + (0, 0, 0.8, 0.8)[f]), hdeg=26, mouth=0, arms=(14, 14), braid=(118, 96, 92, 90, 90, 90), hem=(0, 12.4)) for f in range(4)]
    idle = [B(o=(32, 31 + (0, 0, 1, 1)[f]), head=(1.5, -13 + (0, 1, 0, -1)[f] * 0.8), mouth=(2.6, 3.2, 3.6, 3.0)[f], swing=sway(f, 4, 5), braid=[104 + w4(f, 0.12 * i, 7) for i in range(6)], hem=(w4(f, 0.3), 13))
            for f in range(4)]
    walk = [B(o=(33, 31 + (0, 1, 1, 0, 1, 1)[f]), deg=4, head=(2.5, -13), hdeg=2, mouth=2.8, swing=sway(f, 6, 11, 98), braid=[122 + K.wave(f, 6, 0.1 * i, 10) for i in range(6)],
              arms=(4 + K.wave(f, 6, 0, 4), 4 - K.wave(f, 6, 0, 4)), hem=(-2 + K.wave(f, 6, 0.2, 2.4), 12.4 + K.wave(f, 6, 0.5, 1))) for f in range(6)]
    # a: the front sleeve of chimes swung back across the body, then out like a flail
    aw = [B(o=(31, 31), deg=-4, swing=fan(-6, -22), mouth=2.4, hot=0.2, arms=(8, -4)),
          B(o=(28, 32), deg=-11, head=(0, -13), swing=fan(-22, -44), hot=0.6, mouth=3, arms=(16, -14), hem=(3, 13)),
          B(o=(25, 34), deg=-18, head=(-1, -13), swing=fan(-34, -66), hot=1.0, mouth=3.6, arms=(24, -26), hem=(6, 13), braid=(120, 80, 70, 84, 90, 90))]

    def lash(k):
        def ex(p, z):
            if z == 0:
                p.arc((26, 44), 35, 27, -70 + 26 * k, 66, (7, 3)[k], (WIND, WIND_D)[k])
        return ex
    a = [B(o=(35, 34), deg=14, head=(4, -12), hdeg=4, swing=[140, 136, 130, 122, 44, 34, 26, 18, 8], mouth=4.4, hot=1.0, arms=(-6, 18), hem=(-5, 13.4), extra=lash(0), braid=(160, 140, 130, 110, 100, 100), lens=0.86, yoke=0.82),
         B(o=(35, 35), deg=16, head=(4, -12), hdeg=6, swing=[146, 142, 134, 126, 62, 54, 44, 36, 28], mouth=3.6, hot=0.6, arms=(-8, 24), hem=(-5, 13.4), extra=lash(1), braid=(150, 130, 120, 110, 100, 100), lens=0.86, yoke=0.82),
         B(o=(33, 32), deg=6, head=(2.5, -13), swing=[110, 108, 104, 98, 98, 102, 106, 110, 112], mouth=2.6, hot=0.2, hem=(-2, 13))]
    # b: gathers all nine up and out like wings, then claps them down
    bw = [B(o=(32, 32), arms=(-6, -6), swing=fan(14, 14), mouth=2.4, hot=0.2),
          B(o=(32, 35), arms=(-22, -22), swing=fan(44, 44), head=(1, -12.5), hdeg=-10, mouth=3.2, hot=0.6, lens=0.82, yoke=0.92),
          B(o=(32, 39), arms=(-38, -38), swing=fan(82, 84), head=(0.4, -11.5), hdeg=-22, mouth=4.2, hot=1.0, lens=0.66, yoke=0.84, hem=(0, 15), lit=0.5, braid=(150, 120, 100, 90, 90, 90))]

    def peal(k):
        def ex(p, z):
            if z == 0:
                for i in range(2 - k):
                    rr = 30 - i * 7 - k * 0
                    for a0, a1 in ((200, 246), (340, 294), (166, 128), (14, 52)):
                        p.arc((32, 46), rr, rr + 3, a0, a1, (3.4, 2)[k], (WIND, WIND_D)[(i + k) % 2], tail=0.3)
        return ex
    b = [B(o=(32, 30), arms=(10, 10), swing=fan(-26, -26), head=(1.5, -13), mouth=5.0, hot=1.0, lit=1.0, hem=(0, 16), extra=peal(0), braid=(150, 130, 120, 110, 100, 100), lens=0.9),
         B(o=(32, 31), arms=(12, 12), swing=fan(24, 26), mouth=4.4, hot=0.6, lit=0.5, hem=(0, 15), extra=peal(1), braid=(140, 126, 116, 110, 100, 100), lens=0.9, yoke=0.9),
         B(o=(32, 32), arms=(6, 6), swing=fan(-8, -8), mouth=3.0, hot=0.2)]
    # c: rises on its toes, chin up, and sings three notes to the ceiling
    cw = [B(o=(32, 30), head=(0.5, -12.5), hdeg=-8, mouth=2.2, hot=0.2, hem=(0, 11.5), arms=(8, 8)),
          B(o=(31, 32), head=(3, -11), hdeg=14, mouth=2.0, hot=0.6, hem=(0, 12.5), arms=(20, 20), swing=fan(-8, -8)),
          B(o=(32, 28), deg=-3, head=(0, -11), hdeg=-40, mouth=4.6, hot=1.0, hem=(0, 9.4), arms=(38, 38), swing=fan(-14, -14), braid=(110, 92, 90, 90, 90, 90))]

    def note(k):
        def ex(p, z):
            if z == 0 and k < 3:
                for i in range(2):
                    rr = 11 + i * 5 + k * 2
                    p.arc((37, 14), rr, rr, -78 + 10 * i, 14 - 10 * i, 1.8, A_C if i == 0 else A_M, tail=0.7)
        return ex
    c = [B(o=(32, 28 + (0, 1, 0, 2)[k]), deg=(-3, 2, -3, 0)[k], head=(0.4, -11), hdeg=(-38, -30, -38, -10)[k], mouth=(5.0, 4.4, 5.0, 3.0)[k], hot=(1.0, 1.0, 1.0, 0.2)[k], hem=(0, 9.8 + k * 0.6),
           arms=(34 - 4 * k, 34 - 4 * k), swing=sway(k * 2 + 1, 4, 9), lit=1.0 if k < 3 else 0, extra=note(k), braid=(112, 96, 92, 90, 90, 90)) for k in range(4)]
    # tired: down on the floor in its own robe, chimes in a tangle, out of breath
    tired = [B(o=(30, 53 + (0, 0, 1, 1)[f]), deg=10, head=(6, -11 + (0, 0.6, 0.6, 0)[f]), hdeg=22, mouth=(2.0, 2.6, 2.0, 1.6)[f], arms=(26, 20), swing=[100, 96, 92, 90, 84, 78, 72, 66, 60],
               lens=0.5, yoke=0.86, hem=(0, 20), braid=(140, 110, 100, 120, 160, 175)) for f in range(4)]
    hurt = [B(o=(29, 32), deg=-14, head=(-1, -12.5), hdeg=-18, eye="x", mouth=3.6, swing=[70, 66, 62, 60, 50, 46, 40, 34, 30], arms=(-6, -12), yoke=0.88, lens=0.9, hem=(4, 13), braid=(60, 70, 80, 90, 96, 100)),
            B(o=(30, 32), deg=-8, head=(0, -13), hdeg=-10, eye="x", mouth=3.0, swing=[112, 108, 104, 100, 104, 108, 110, 114, 118], arms=(2, -4), hem=(2, 13), braid=(80, 80, 86, 90, 92, 96))]
    d1 = B(o=(27, 33), deg=-20, head=(-2, -12), hdeg=-24, eye="x", mouth=4.4, hot=1.0, swing=[60, 58, 54, 50, 30, 26, 20, 14, 8], arms=(-12, -20), hem=(6, 13), braid=(40, 60, 80, 90, 96, 100), lens=0.8, yoke=0.86)
    # its chimes drop one by one, each with its note; it sings the last one, and that drops too
    lay = (((3, 76.4), 2), ((60, 75.6), 184), ((6, 73.4), -7), ((58, 72.4), 173), ((20, 77), 4), ((44, 77), 178), ((2, 69.6), 16), ((61, 68), 158))

    def spill(n, *air):
        """n chimes on the floor; air: (place, direction, which, its note) of those on their way."""
        def ex(p, z):
            if z == 1:
                for k, (at, d) in enumerate(lay[:n]):
                    _chime(p, at, d, (15, 17, 19, 14, 12, 15, 13, 12)[k], k % 3 == 1, k % 2 == 0)
                for at, d, i, ring in air:
                    _chime(p, at, d, CHIMES[i][1] * 0.8, CHIMES[i][2], i < 4, 0.5)
                    if ring:
                        for q in (7, 11):
                            p.arc((at[0], 75), q, q, 20, 160, 1.6, A_C if q == 7 else A_M, tail=0.6)
        return ex
    hush = dict(o=(32, 32), deg=0, mouth=1, arms=(8, 8), hdeg=6)
    death = told(B, d1, 0.55, B(**hush, swing=[98, 86, 96, 84, 94, 88, 97, 84, 95]), B(**hush, left=(0, 1, 2, 3, 4, 5, 7), swing=[92, 88, 93, 88, 92, 90, 90, 87, 92], extra=spill(0, ((57, 48), 100, 8, False), ((48, 66), 84, 6, True))),
                 B(**hush, left=(1, 2, 4, 5), swing=[92, 90, 91, 90, 91, 90, 90, 90, 90], extra=spill(2, ((9, 42), 82, 0, False), ((26, 64), 96, 3, True), ((52, 56), 92, 7, False))), B(**{**hush, "o": (32, 34)}, left=(2, 4), extra=spill(5, ((16, 60), 84, 1, True), ((45, 52), 98, 5, False))),
                 B(**{**hush, "o": (32, 35), "deg": 4}, left=(4,), extra=spill(7, ((20, 54), 80, 2, False))), B(**{**hush, "o": (32, 34), "mouth": 4.4, "hdeg": -18}, hot=1.0, lit=1.0, left=(4,), swing=[86] * 9, extra=spill(8)),
                 B(**{**hush, "o": (32, 34), "mouth": 4.8, "hdeg": -20}, hot=1.0, lit=1.0, left=(4,), swing=[94] * 9, extra=spill(8)), B(**{**hush, "o": (32, 36), "mouth": 2.4, "hdeg": 0}, left=(), extra=spill(8, ((40, 62), 84, 4, False))),
                 B(o=(33, 48), deg=10, head=(4, -11), hdeg=24, mouth=1, arms=(22, 18), yoke=0.86, hem=(0, 17), left=(), braid=(150, 120, 100, 100, 120, 150), extra=spill(8)), B(o=(33, 56), deg=14, head=(6, -10), hdeg=36, mouth=1, arms=(22, 12), yoke=0.84, hem=(0, 21), left=(), braid=(160, 130, 120, 150, 176, 180), extra=spill(8)),
                 B(o=(33, 57), deg=14, head=(6, -9.6), hdeg=40, mouth=1, arms=(22, 12), yoke=0.84, hem=(0, 21), left=(), braid=(160, 130, 120, 150, 176, 180), extra=spill(8)))
    return dict(enliven(B, {"rest": rest, "idle": idle, "walk": walk, "a_windup": aw, "a": a, "b_windup": bw, "b": b, "c_windup": cw, "c": c, "tired": tired, "hurt": hurt,
            "death": death}, 32, dict(head=(0.0, -13), yoke=0.62, hem=(0.0, 11.0)),
                   (dict(arms=(12.0, -4.0), deg=4.0, head=(3.0, -12), hdeg=10.0),
                    dict(arms=(-5.0, 14.0), deg=-4.0, head=(0.0, -13), hdeg=-8.0),
                    dict(mouth=5.0, lit=0.4, hdeg=-6.0, head=(1.5, -14)),
                    dict(mouth=1.6, hdeg=12.0, head=(2.5, -11)))))


def cantor_chime():
    """48x48 about the middle. warn: a ring closes round a hanging chime of light; burst: the note itself,
    as wide as the danger (radius 22)."""
    E_ = K.EMBER
    warn, burst = [], []
    for f in range(3):
        p = G(48, 48)
        r = 22.4
        n = 9
        for i in range(n):                          # nine beats round the rim, filling up
            a0 = -90 + i * 40 + 4
            on = (i + 1) / n <= (0.34, 0.67, 1.0)[f]
            p.arc((24, 24), r, r, a0, a0 + 32, 3.0 if on else 1.6, E_[4] if on else E_[2], tail=1.0, n=8)
        l = (8, 10, 12)[f]
        m = p.rect(22, 24 - l // 2, 25, 24 + l // 2)
        m |= p.rect(20, 24 - l // 2 + 1, 27, 24 + l // 2 - 1)
        p.put(m, E_[3])
        p.put(p.rect(24, 24 - l // 2, 26, 24 + l // 2), E_[4])
        p.put(p.rect(23, 24 - l // 2 - 4, 24, 24 - l // 2 - 2), E_[2])
        if f == 2:
            p.put(p.rect(23, 20, 24, 28), E_[5])
        warn.append(p)
    for f in range(3):
        p = G(48, 48)
        n = 9
        r0, r1 = ((5, 22.8), (12, 23.2), (17, 23.0))[f]
        al = (255, 255, 150)[f]
        for i in range(n):
            a = -90 + i * 40 + (0, 6, 10)[f]
            w = (11, 8, 5)[f]
            m = p.poly((pol((24, 24), a, r1), pol((24, 24), a + w, r0 + (r1 - r0) * 0.45), pol((24, 24), a, r0), pol((24, 24), a - w, r0 + (r1 - r0) * 0.45)))
            p.put(m, fade(E_[2], al))
            m2 = p.poly((pol((24, 24), a, r1 - 1), pol((24, 24), a + w * 0.5, r0 + (r1 - r0) * 0.5), pol((24, 24), a, r0 + 1), pol((24, 24), a - w * 0.5, r0 + (r1 - r0) * 0.5)))
            p.put(m2, fade(E_[4 if f < 2 else 3], al))
        if f == 0:
            p.put(p.ell(24, 24, 9, 9), E_[3])
            p.put(p.ell(24, 24, 7, 7), E_[4])
            p.put(p.ell(24, 24, 4.5, 4.5), E_[5])
        elif f == 1:
            p.arc((24, 24), 16, 16, 0, 360, 2, E_[3], tail=1.0, n=40)
        burst.append(p)
    return {"warn": warn, "burst": burst}


# --- The Last Standard (80x80, anchor (36, 79), box 24x46) ----------------------------------------
def banner(p, top, w=12.0, l=30.0, lean=0.0, ph=0.0, flare=0.0, bar=0.0, pole=True, blow=0.0, col=ROSE):
    """The processional banner hung from its crossbar, whose middle is `top`. lean: how far the hem trails
    sideways; ph: phase of the folds (turns); flare: widening of the hem; bar: tilt of the bar in degrees;
    blow: upward pull on the hem."""
    ca, sa = K.cos(math.radians(bar)), K.sin(math.radians(bar))
    teeth = (0, 5, 2, 7, 1, 4, 0, 6, 3)
    at = {}
    U = int(w * 2) * 2
    for iu in range(-U, U + 1):
        u = iu / U                                          # -1 .. 1 across
        t = (u + 1) / 2 * (len(teeth) - 1)
        k = min(int(t), len(teeth) - 2)
        ln = l - (teeth[k] + (teeth[k + 1] - teeth[k]) * (t - k))
        for iv in range(int(l * 2) + 1):
            v = iv / 2
            if v > ln:
                break
            s_ = v / l
            ww = w * (1 + flare * s_)
            wob = 1.5 * s_ * K.sin(2 * math.pi * (ph - s_ * 0.8))
            x = top[0] + u * ww * ca + lean * s_ * s_ + wob
            y = top[1] + u * w * sa + v - blow * s_ * s_ + 0.9 * s_ * K.sin(2 * math.pi * (ph + u * 0.5))
            fold = K.sin(2 * math.pi * (u * 1.15 + ph * 1.0 + s_ * 0.45))
            tone = 5 if fold > 0.72 else 3 if fold < -0.45 else 4
            edge = abs(u) * w > w - 2.0 or v < 2.0
            e = math.hypot(u * w, (v - l * 0.40) * 1.0)
            sign = 3.6 < e < 5.6 and not (u > 0.05 and v > l * 0.40)       # a ring left open: where the wind goes out
            sign |= e < 1.5
            sign |= abs(v - l * 0.40 - 8.5) < 0.9 and abs(u) * w < 5
            r_, c = (OCHRE, tone + (1 if tone < 5 else 0)) if sign else (OCHRE, tone) if edge else (col, tone)
            key = (math.floor(x), math.floor(y))
            at[key] = r_[c]
    m = R.empty(p.w, p.h)
    for (x, y) in sorted(at):
        if 0 <= x < p.w and 0 <= y < p.h:
            m[y, x] = True
    p.ring(m, INK)
    for (x, y), c in sorted(at.items()):
        if 0 <= x < p.w and 0 <= y < p.h:
            p.rgba[y, x] = c
    if pole:
        a = (top[0] - (w + 2) * ca, top[1] - (w + 2) * sa)
        b = (top[0] + (w + 2) * ca, top[1] + (w + 2) * sa)
        p.flat(p.cap(a, b, 1.0), WOOD, 5)
        p.ball(a[0], a[1], 1.9, 1.9, BRASS)
        p.ball(b[0], b[1], 1.9, 1.9, BRASS)
    return m


def _pole(p, a, b, spike=True):
    m = p.cap(a, b, 1.15)
    p.ring(m, INK)
    p.put(m, WOOD[4])
    p.put(m & ~R.shift(m, -1, 0) if abs(b[1] - a[1]) > abs(b[0] - a[0]) else m & ~R.shift(m, 0, 1), WOOD[6])
    if spike:                                    # a brass finial: a closed eye of metal
        d = math.degrees(math.atan2(a[1] - b[1], a[0] - b[0]))
        c = pol(a, d, 1.0)
        p.form(p.poly([pol(c, d, 3.8), pol(c, d + 90, 2.4), pol(c, d + 180, 2.4), pol(c, d - 90, 2.4)]), BRASS, 0.1, radius=2)


def _wrapped(p, a, b, l1, l2, bend, far=False, tag=1.0, w=1.7, hand=True, swing=100):
    """A long thin arm bound in rose strips, a loose end at the elbow."""
    e = ik(a, b, l1, l2, bend)
    rm = {**BONE, 3: BONE[2], 4: BONE[3], 5: BONE[3]} if far else {**BONE, 3: BONE[3], 4: BONE[4], 5: BONE[5]}
    if tag:
        p.strip(e, 2.6 * tag, (swing, swing - 14, swing + 10), 1.3, 0.8, ROSE, tones=(3, 3, 4) if not far else (2, 2, 3))
    p.path([a, e, b], w, w - 0.4, rm)
    for (u, v) in ((a, e), (e, b)):
        for t in (0.18, 0.62):
            x, y = u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t
            n = math.degrees(math.atan2(v[1] - u[1], v[0] - u[0])) + 70
            q1, q2 = pol((x, y), n, w), pol((x, y), n, -w)
            ln = p.line(q1, q2)
            p.put((ln | p.line(pol(q1, n - 70, 1), pol(q2, n - 70, 1))) & (p.rgba[..., 3] > 0) & p.cap(u, v, w - 0.2), ROSE[3 if far else 4])
    if hand:
        m = p.ell(b[0], b[1], 2.2, 2.0)
        p.flat(m, BONE, 3 if far else 5)
        p.put(m & ~R.shift(m, 0, -1), BONE[2 if far else 4])
    return e


def bearer(hip=(34, 58), chest=(35, 43), head=(38, 33), hdeg=4.0, feet=((28, 78), (41, 78)), pole=((56, 6), (56, 78)), grips=(0.50, 0.60, 0.70, 0.82), free=(), ban=None, hot=0.0,
           skirt=(0.0, 0.0), kn=(1, -1), look="blank", extra=None, tag="standard", swing=100, arm=13.0, front=False, bends=(-1, -1, 1, 1)):
    """grips: where along the pole each hand holds it (upper back, upper front, lower back, lower front);
    free: {hand index: point} instead; ban: keywords of `banner` (None: no banner drawn); front: the pole crosses in front of the body."""
    p = G(80, 80)
    free = dict(free)
    if extra:
        extra(p, 0)
    if pole:
        a, b = pole
        at = lambda t: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
    hands = [free.get(i) or at(grips[i]) for i in range(4)]
    up, lo = (chest[0], chest[1] - 3.0), ((chest[0] * 2 + hip[0]) / 3, (chest[1] * 2 + hip[1]) / 3 + 1.0)
    sh = [(up[0] - 5.4, up[1] + 0.4), (up[0] + 4.6, up[1]), (lo[0] - 4.6, lo[1] + 1), (lo[0] + 4.0, lo[1] + 1)]
    # far arms, far leg
    for i in (2, 0):
        _wrapped(p, sh[i], hands[i], arm, arm + 1, bends[i], True, swing=swing)
    for i, (fx, fy) in enumerate(feet):
        far = i == 0
        k = ik((hip[0] + (-3 if far else 3), hip[1] + 3), (fx, fy - 3), 9.5, 9.5, kn[i])
        p.path([(hip[0] + (-3 if far else 3), hip[1] + 3), k, (fx, fy - 2)], 2.4, 1.8, {**SAND, 4: SAND[3 if far else 4], 3: SAND[2 if far else 3], 5: SAND[4 if far else 5]})
        m = p.poly(((fx - 3, fy + 0.9), (fx - 3, fy - 2.4), (fx + 1.6, fy - 3), (fx + 5, fy - 0.6), (fx + 5, fy + 0.9)))
        p.form(m, BONE if not far else SAND, -0.1 if far else 0.0, radius=2)
    if pole and not front:
        _pole(p, a, b)
    if ban is not None:
        banner(p, **ban)
        if not front:
            p.ball(ban["top"][0], ban["top"][1], 2.2, 2.2, BRASS)
    # trunk: wound linen, narrow waist, a mantle of torn strips
    sx, sy = skirt
    for j, (u, l) in enumerate(((-9, 15), (-5, 18), (-0.6, 15), (3.6, 19), (7.4, 14))):
        q0 = (hip[0] + u * 0.62, hip[1] - 1)
        d = 90 - u * 2.6 - sx * 7
        n = 4
        dg = [d + (5 if (j + i) % 2 else -5) - sx * 3 * i for i in range(n)]
        p.strip(q0, (l - sy) / n, dg, 3.0, 2.4, ROSE, fork=2.4, tones=((2, 2, 3) if j % 2 == 0 else (2, 3, 4)))
    m = p.blob(((up[0] - 7.4, up[1] - 1), (up[0], up[1] - 4), (up[0] + 7, up[1] - 1), (lo[0] + 6.4, lo[1] + 1), (hip[0] + 5.6, hip[1]), (hip[0], hip[1] + 3.4), (hip[0] - 5.8, hip[1]), (lo[0] - 7, lo[1] + 1)))
    p.form(m, SAND, 0.16, cuts=(0.24, 0.47, 0.74, 1.1))
    n = 4
    for i in range(n):
        t = (i + 0.7) / n
        x, y = up[0] + (hip[0] - up[0]) * t, up[1] + (hip[1] - up[1]) * t
        p.put(p.line((x - 9, y + 2.4), (x + 9, y - 2.0)) & R.erode(m), SAND[3])
    band = p.poly(((up[0] - 8, up[1] + 1), (up[0] - 5, up[1] - 3), (hip[0] + 8, hip[1] - 5), (hip[0] + 6, hip[1] - 0.6))) & m
    p.put(band, ROSE[4])
    p.put(band & ~R.shift(band, 0, -1), ROSE[3])
    # cowl and the blank mask
    h = local(head, hdeg)
    nk = p.taper((up[0], up[1] - 1), h((-1, 5))[0], 3.6, 3.0)
    p.flat(nk, ROSE, 3)
    c = p.blob(h((-3, -8.4), (3.4, -8.2), (6.0, -3), (5.6, 4), (2, 8.0), (-4, 8.4), (-8.4, 5.4), (-7.6, -2)))
    p.cloth(c, ROSE, -0.05, folds=[h((-4, -5), (-5.4, 5))])
    m = p.blob(h((0.0, -8.0), (4.0, -7.4), (6.4, -2.4), (6.0, 3.0), (3.6, 8.4), (0.6, 7.4), (-2.0, 2.4), (-2.0, -4)))
    p.form(m, BONE, 0.10, radius=4, cuts=(0.2, 0.4, 0.62, 0.95))
    if look == "crack":
        cr = h((3.6, -8), (2.0, -3), (4.0, 0), (1.6, 5))
        for u, v in zip(cr, cr[1:]):
            p.put(p.line(u, v) & m, INK)
    if hot > 0:                                      # light leaks round the edge of the mask, and down its middle
        rim = m & ~R.shift(m, 1, 0)
        p.put(rim, A_C if hot > 0.5 else A_M)
        slit = h((2.4, -5), (2.6, 5.4))
        p.put(p.line(*slit) & m, A_W if hot >= 1 else A_C if hot > 0.5 else A_M)
        if hot >= 1:
            p.put(R.shift(p.line(*slit) & m, 1, 0) & m, A_C)
    if pole and front:
        _pole(p, a, b)
    for i in (3, 1):
        _wrapped(p, sh[i], hands[i], arm, arm + 1, bends[i], False, swing=swing)
    for i in (0, 2):                                  # far hands close round the pole
        if i not in free and pole:
            m = p.ell(hands[i][0], hands[i][1], 1.9, 1.8)
            p.flat(m, BONE, 4)
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def bearer_frames():
    B = keyed(bearer)
    w4 = lambda f, ph=0.0, a=1.0: K.wave(f, 4, ph, a)

    def furled(f):
        def ex(p, z):
            if z == 1:                                       # the banner rolled round its pole, tied twice
                m = p.blob(((57.4, 9), (60.6, 10), (61.6, 22), (61.0, 35), (58.6, 41), (56.0, 35), (55.4, 20)))
                p.cloth(m, ROSE, 0.0, folds=[((58.6, 13), (58, 37))])
                p.put((p.line((57, 40), (60, 38))) & m, OCHRE[5])
                for y in (17, 29):
                    p.put(p.rect(54, y, 63, y + 1) & m, OCHRE[5])
        return ex
    rest = [B(hip=(30, 66), chest=(33, 53 + (0, 0, 1, 1)[f]), head=(40, 45.5 + (0, 1, 1, 0)[f]), hdeg=30, feet=((22, 78), (42, 78)), pole=((58, 7), (58, 78)), grips=(0.55, 0.62, 0.72, 0.78),
              kn=(1, 1), skirt=(0, 5), extra=furled(f), free={3: (42, 66)}) for f in range(4)]
    idle = [B(chest=(35, 43 + (0, 0, 1, 1)[f]), head=(38.5, 32.5 + (0, 1, 1, 0)[f]), skirt=(w4(f, 0.2, 0.4), 0), swing=100 + w4(f, 0.3, 10),
              ban=dict(top=(56, 9), lean=-3 + w4(f, 0.2, 2), ph=f / 4), pole=((56, 5), (56, 78))) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        fx = [34 + 9 * K.cos(a + d) for d in (0, math.pi)]
        fy = [78 - max(0.0, K.sin(a + d)) * 5 for d in (0, math.pi)]
        b = (0, 1, 0, 0, 1, 0)[f]
        walk.append(B(hip=(34, 57 + b), chest=(37, 43 + b), head=(41, 33 + b), hdeg=10, feet=((fx[1], fy[1]), (fx[0], fy[0])), kn=(-1, -1), skirt=(1.2 + K.wave(f, 6, 0.2, 0.6), 0), swing=130 + K.wave(f, 6, 0.2, 14),
                      pole=((58 - b, 5 + b), (54, 74 + 2 * b)), ban=dict(top=(58 - b, 9 + b), lean=-7 + K.wave(f, 6, 0.3, 2), ph=f / 6)))
    # a: the pole swung back low, banner dragging; then right round at knee height
    aw = [B(chest=(34, 44), head=(37, 34), pole=((44, 4), (54, 72)), ban=dict(top=(44.6, 8), lean=-6, ph=0.1, bar=-8), hot=0.2, hip=(34, 58)),
          B(hip=(36, 60), chest=(33, 47), head=(38, 38), pole=((18, 17), (56, 66)), grips=(0.5, 0.6, 0.7, 0.8), ban=dict(top=(20, 20), lean=-6, ph=0.3, bar=-24, w=10), hot=0.6, feet=((26, 78), (44, 78)), front=True),
          B(hip=(38, 62), chest=(33, 50), head=(39, 42), hdeg=10, pole=((8, 40), (54, 62)), grips=(0.44, 0.58, 0.68, 0.84), ban=dict(top=(13, 42), lean=2, ph=0.5, bar=-14, w=9, l=30), hot=1.0, feet=((24, 78), (50, 78)), front=True, skirt=(-0.6, 3))]

    def sweep(k):
        def ex(p, z):
            if z == 0:
                p.arc((38, 60), 40, 12, 176, 356, (6, 3)[k], (WIND_D, WIND_D)[k])
            elif k == 0:
                p.arc((38, 61), 40, 13, 160, 30, 5, WIND)
        return ex
    a = [B(hip=(33, 61), chest=(37, 48), head=(43, 40), hdeg=16, pole=((73, 57), (22, 62)), grips=(0.56, 0.42, 0.72, 0.60), ban=dict(top=(67, 55), w=8.6, l=22, lean=-16, ph=0.2, bar=14), hot=1.0,
           feet=((20, 78), (46, 78)), skirt=(2, 2), extra=sweep(0), swing=170),
         B(hip=(34, 61), chest=(39, 48), head=(45, 41), hdeg=18, pole=((74, 62), (24, 60)), grips=(0.56, 0.42, 0.72, 0.60), ban=dict(top=(68, 60), w=8.0, l=18, lean=-10, ph=0.5, bar=8), hot=0.6,
           feet=((20, 78), (47, 78)), skirt=(1.4, 2), extra=sweep(1), swing=150),
         B(hip=(34, 59), chest=(36, 45), head=(41, 35), hdeg=8, pole=((66, 16), (46, 74)), ban=dict(top=(65, 19), w=10, l=27, lean=-6, ph=0.7, bar=16), hot=0.2, feet=((25, 78), (43, 78)), swing=120)]
    # b: folds itself up against the slanted pole, then vaults, all limbs drawn in
    bw = [B(hip=(33, 62), chest=(35, 48), head=(39, 38), pole=((60, 7), (50, 78)), ban=dict(top=(59.6, 10), lean=-6, ph=0.1, bar=6), hot=0.2),
          B(hip=(30, 66), chest=(33, 53), head=(39, 45), hdeg=10, pole=((67, 14), (44, 78)), ban=dict(top=(66, 17), lean=-8, ph=0.3, bar=14, w=10.5, l=27), hot=0.6, feet=((22, 78), (38, 78)), skirt=(0.6, 4)),
          B(hip=(24, 70), chest=(27, 58), head=(33, 51), hdeg=-14, pole=((71, 31), (32, 78)), grips=(0.62, 0.52, 0.86, 0.78), ban=dict(top=(68, 34), lean=-10, ph=0.5, bar=26, w=9.5, l=23), hot=1.0, feet=((18, 78), (34, 78)),
            skirt=(0.4, 7), kn=(-1, -1))]
    b = [B(hip=(28, 42), chest=(38, 34), head=(47, 28), hdeg=24, pole=((60, 8), (42, 76)), grips=(0.44, 0.34, 0.60, 0.52), ban=dict(top=(59, 12), lean=-20, ph=0.2, bar=10, w=10, l=26, blow=6), hot=1.0,
           feet=((12, 56), (18, 64)), kn=(1, 1), skirt=(4, 0), swing=170),
         B(hip=(34, 40), chest=(40, 28), head=(47, 21), hdeg=10, pole=((22, 12), (62, 62)), grips=(0.42, 0.56, 0.62, 0.74), ban=dict(top=(24, 15), lean=-8, ph=0.4, bar=-30, w=9, l=26, blow=8), hot=1.0, feet=((26, 58), (38, 60)),
           kn=(-1, -1), skirt=(2, 2), swing=200, front=True),
         B(hip=(33, 66), chest=(37, 54), head=(44, 47), hdeg=18, pole=((66, 14), (58, 78)), ban=dict(top=(65.6, 17), lean=-4, ph=0.8, bar=6, w=10.5, l=26, blow=6), hot=0.6, feet=((20, 78), (46, 78)), skirt=(0, 6), swing=230)]
    # c: the pole lifted off the ground in all four hands, then rammed in; it lets go
    cw = [B(chest=(35, 43), head=(39, 32), hdeg=-4, pole=((58, 4), (54, 70)), ban=dict(top=(57.8, 7), lean=-4, ph=0.1, l=28), hot=0.2),
          B(chest=(35, 42), head=(39, 31), hdeg=-12, pole=((61, 4), (50, 60)), grips=(0.42, 0.52, 0.72, 0.84), ban=dict(top=(60.6, 7), lean=-2, ph=0.3, l=27, bar=8), hot=0.6, hip=(34, 57)),
          B(chest=(34, 41), head=(37, 31), hdeg=-22, pole=((63, 4), (40, 50)), grips=(0.50, 0.38, 0.84, 0.70), bends=(-1, 1, 1, 1), ban=dict(top=(62, 7), lean=8, ph=0.5, l=25, bar=22, w=11), hot=1.0, hip=(33, 57), feet=((24, 78), (44, 78)), swing=70)]

    def shards(k):
        def ex(p, z):
            if z == 1:
                for i, (dx, h) in enumerate(((-13, 6), (-8, 10), (8, 11), (13, 7), (18, 4))):
                    x = 57 + dx * (1 + 0.18 * k)
                    if x < 77:
                        m = p.poly(((x - 2.4, 78.9), (x + (2 if dx > 0 else -2), 78 - h * (1 - 0.35 * k)), (x + 2.4, 78.9)))
                        p.flat(m, SAND, 5 if i % 2 else 4)
        return ex
    c = [B(hip=(35, 62), chest=(39, 49), head=(44, 40), hdeg=20, pole=((57, 6), (57, 78)), grips=(0.48, 0.58, 0.72, 0.84), ban=dict(top=(57, 10), flare=0.35, ph=0.2, blow=5, w=13), hot=1.0, feet=((24, 78), (42, 78)), skirt=(0, 3), extra=shards(0), swing=250),
         B(hip=(35, 61), chest=(38, 48), head=(43, 39), hdeg=16, pole=((57, 6), (57, 78)), grips=(0.48, 0.58, 0.72, 0.84), ban=dict(top=(57, 10), flare=0.1, ph=0.5, w=13), hot=0.6, feet=((24, 78), (42, 78)), skirt=(0, 2), extra=shards(1), swing=80),
         B(chest=(36, 45), head=(39, 35), pole=None, free={0: (15, 40), 1: (55, 47), 2: (19, 63), 3: (52, 62)}, hot=0.2, hip=(34, 59), swing=100),
         B(chest=(35, 43), head=(38, 32), pole=None, free={0: (12, 36), 1: (58, 42), 2: (14, 58), 3: (56, 60)}, hot=0.2, swing=100)]
    # tired: hangs from its own pole by two hands, mask on its chest
    tired = [B(hip=(28, 68), chest=(36, 57 + (0, 0, 1, 1)[f]), head=(43, 56 + (0, 1, 1, 0)[f]), hdeg=62, pole=((62, 22), (48, 78)), grips=(0.52, 0.62, 0.62, 0.74), ban=dict(top=(61, 25), lean=-3 + w4(f, 0.3, 1), ph=f / 8, bar=14, w=10, l=28),
               free={2: (22, 77), 3: (38, 77)}, feet=((16, 78), (30, 78)), skirt=(0, 8), swing=92) for f in range(4)]
    hurt = [B(hip=(32, 59), chest=(28, 45), head=(24, 36), hdeg=-26, pole=((48, 7), (56, 78)), ban=dict(top=(48.4, 10), lean=10, ph=0.3, bar=-8, l=28), look="crack", feet=((26, 78), (43, 77)), swing=40, free={0: (12, 34)}),
            B(hip=(33, 58), chest=(31, 44), head=(30, 34), hdeg=-14, pole=((52, 6), (56, 78)), ban=dict(top=(52.2, 9), lean=5, ph=0.5, bar=-4), look="crack", swing=60)]
    d1 = B(hip=(30, 60), chest=(26, 47), head=(20, 39), hdeg=-34, pole=((42, 10), (56, 78)), ban=dict(top=(42.6, 13), lean=12, ph=0.3, bar=-14, l=28), look="crack", hot=1.0, feet=((26, 78), (43, 74)), swing=30, free={0: (8, 34), 2: (10, 60)}, front=True)
    # it plants the standard once more and lets itself down along the pole; then the cloth comes down and covers it
    post = dict(pole=((54, 6), (54, 78)), look="crack")
    hung = lambda y, **k: dict(top=(54, y), l=28, **k)   # noqa: E731
    death = told(B, d1, 0.5, B(**post, hip=(34, 58), chest=(36, 43), head=(40, 33), hot=0.6, ban=hung(10, lean=-2, ph=0.2), grips=(0.42, 0.5, 0.66, 0.76)), B(**post, hip=(34, 58), chest=(36, 43.6), head=(40, 34), hdeg=12, ban=hung(10, lean=0, ph=0.5), grips=(0.42, 0.5, 0.66, 0.76)),
                 B(**post, hip=(34, 65), chest=(37, 51), head=(42, 43), hdeg=24, ban=hung(10, lean=1, ph=0.8), grips=(0.5, 0.56, 0.74, 0.82), feet=((20, 78), (44, 78)), skirt=(0, 4)),
                 B(**post, hip=(32, 69), chest=(38, 57), head=(44, 51), hdeg=40, ban=hung(10, lean=0, ph=0.0), grips=(0.58, 0.64, 0.8, 0.86), feet=((16, 78), (40, 78)), skirt=(0, 7)), B(**post, hip=(31, 69), chest=(38, 60), head=(45, 55), hdeg=56, ban=hung(10, lean=0, ph=0.1, bar=8), grips=(0.66, 0.72, 0.86, 0.9), feet=((15, 78), (39, 78)), skirt=(0, 7)),
                 B(**post, hip=(31, 70), chest=(38, 62), head=(45, 58), hdeg=64, ban=dict(top=(52, 26), l=27, lean=-8, ph=0.4, bar=-10, blow=7, w=14, flare=0.3), grips=(0.72, 0.78, 0.9, 0.93), feet=((15, 78), (39, 78)), skirt=(0, 7)), _shroud(0), _shroud(1), _shroud(2))
    return dict(enliven(B, {"rest": rest, "idle": idle, "walk": walk, "a_windup": aw, "a": a, "b_windup": bw, "b": b, "c_windup": cw, "c": c, "tired": tired, "hurt": hurt,
            "death": death}, 36, dict(chest=(34, 43), head=(35, 33), feet=((31, 78), (37, 78)), pole=((44, 6), (44, 78)), ban=dict(top=(44, 9), lean=-2, ph=0.2)),
                   (dict(head=(37, 35), hdeg=18.0, chest=(36, 44)),
                    dict(head=(40, 31), hdeg=-16.0),
                    dict(pole=((61, 8), (56, 78)), chest=(37, 43), head=(41, 33)),
                    dict(pole=((53, 6), (56, 78)), chest=(34, 43), head=(37, 32), hdeg=-4.0)), whole=()))


def _shroud(k):
    """The pole still standing, and under its own banner the one who carried it."""
    p = G(80, 80)
    y = (7, 1, 0)[k]
    _wrapped(p, (46, 68), (53, 70), 6, 6, 1, False, tag=0)
    _pole(p, (54, 6), (54, 78))
    m = p.blob(((7 - y * 0.4, 79), (11, 73 - y), (19, 70 - y), (27, 66 - y), (36, 61.6 - y * 1.3), (43, 59 - y * 1.6), (50, 61.6 - y), (55, 68 - y), (61, 74 - y * 0.6), (66 + y * 0.4, 79))) & p.rect(0, 0, 79, 78)
    p.cloth(m, ROSE, 0.02, folds=[((30, 66), (22, 77)), ((41, 62), (37, 77)), ((48, 63), (51, 77))], radius=6)
    hem = m & ~R.shift(R.shift(R.shift(m, 0, -3), 0, 0), 0, 0) & p.rect(0, 74, 79, 78) | m & p.rect(0, 76, 79, 77)
    p.put(hem, OCHRE[4])
    p.put(hem & p.rect(0, 76, 79, 76), OCHRE[5])
    for a0, a1 in ((20, 120), (150, 340)):                        # the open ring of its sign, over the shoulders
        pts = [(33 + 5.4 * K.cos(math.radians(a)), 70 - y + 3.4 * K.sin(math.radians(a))) for a in range(a0, a1 + 1, 20)]
        for u, v in zip(pts, pts[1:]):
            p.put(p.taper(u, v, 0.8, 0.8) & R.erode(m), OCHRE[5])
    p.ball(54, 10, 2.2, 2.2, BRASS)                               # what the bar hung from
    b0, b1 = ((38, 50 - y), (66, 58 - y)) if k == 0 else ((45, 76.6), (72, 77))
    p.flat(p.cap(b0, b1, 1.0), WOOD, 5)
    for e in (b0, b1):
        p.ball(e[0], min(e[1], 76.6), 1.9, 1.9, BRASS)
    return p.done(True, "standard.shroud")


def standard_banner():
    """Planted: the same banner by itself, pole in a collar of split stone (anchor (16, 63))."""
    out = []
    for f in range(4):
        p = G(32, 64)
        _pole(p, (16, 5), (16, 62))
        banner(p, (16, 9), w=11.6, l=36, lean=K.wave(f, 4, 0.2, 1.4), ph=f / 4)
        p.ball(16, 9, 2.2, 2.2, BRASS)
        for x, h, t in ((9, 4, 4), (22.6, 5, 5), (12, 7, 5), (19.6, 6, 4)):
            m = p.poly(((x - 2.8, 62.9), (x + (1 if x > 16 else -1), 62.6 - h), (x + 2.8, 62.9)))
            p.flat(m, SAND, t)
        out.append(p.done(True, "standard_banner"))
    return {"stand": out}


def _roller(shape, w=24, h=16):
    out = []
    for f in range(4):
        p = G(w, h)
        shape(p, f)
        out.append(p)
    return {"roll": out}


def standard_wave():
    """24x16, rolls to the right: a fold of torn rose cloth and floor shards driven along the ground."""
    def draw(p, f):
        E_ = K.EMBER
        k = (0, 1, 2, 1)[f]
        m = p.poly(((1, 15.9), (5, 11 - k * 0.5), (11, 5 - k), (18, 1.4 + (f % 2)), (22.6, 4), (19.4, 6.4), (18.6, 10), (22.4, 15.9)))
        p.flat(m, E_, 2)
        m2 = p.poly(((5, 15.9), (10, 10), (17, 4.4), (21, 4.6), (17.4, 8), (17.2, 12), (20, 15.9)))
        p.put(m2, E_[3])
        m3 = p.poly(((10, 15.9), (14, 9), (18, 6), (15.6, 10.5), (16.6, 15.9)))
        p.put(m3, E_[4])
        for i in range(2):
            x = 3 + ((f + i * 2) % 4) * 2.0 + i * 3
            p.put(p.ell(x, 8 - i * 3 + (f % 2), 1.3, 1.1) & ~(p.rgba[..., 3] > 0), E_[3])
    return _roller(draw)


# --- The Held Breath (96x80, anchor (48, 79), box 38x36; the engine scales it) ---------------------
def _stitch(p, pts, hot=0.0, bound=None, step=2):
    """A seam sewn with rose thread: a dark crease and short cross stitches. Light leaks through when hot."""
    ln = R.empty(p.w, p.h)
    for a, b in zip(pts, pts[1:]):
        ln |= p.line(a, b)
    if bound is not None:
        ln &= bound
    p.put(ln, A_W if hot >= 1 else A_M if hot > 0.5 else SKIN[2])
    for i in range(1, len(pts) - 1, step):
        d = math.degrees(math.atan2(pts[i + 1][1] - pts[i - 1][1], pts[i + 1][0] - pts[i - 1][0])) + 90
        m = p.line(pol(pts[i], d, 2.0), pol(pts[i], d, -2.0))
        p.put(m if bound is None else m & bound, ROSE[3])


def bag(c=(48, 55), r=(21.0, 19.5), deg=0.0, cheek=1.0, knot=(-4, 1.0), knotdeg=0.0, arms=((-20, 4), (19, 6)), feet=((41, 78), (55, 78)), hot=0.0, eye="open", mouth="sewn", sag=0.0,
        cork=0.0, wrinkle=0, look=(0, 0), extra=None, loose=False, tag="heldbreath"):
    """c, r: the bag; cheek: how full the cheeks are; knot: (where along the top, size) of the tied neck;
    arms: near (left) and far fist, from the middle; sag: how far the bag slumps over its feet; cork: how far it stands out."""
    p = G(96, 80)
    q = local(c, deg)
    rx, ry = r
    if extra:
        extra(p, q, 0)
    # far fist and foot, the tied neck behind the crown
    ax, ay = arms[1]
    p.limb(q((rx * 0.72, 2))[0], q((ax, ay))[0], 2.6, 2.2, SKIN)
    p.ball(*q((ax, ay))[0], 3.6, 3.4, {**SKIN, 6: SKIN[4], 5: SKIN[4], 4: SKIN[3]})
    for i, (fx, fy) in enumerate(feet):
        far = i == 0
        hip = (c[0] + (-7 if far else 7), min(c[1] + ry * 0.72, fy - 2))
        p.limb(hip, (fx, fy - 2), 2.8, 2.6, SKIN, )
        m = p.poly(((fx - 4, fy + 0.9), (fx - 4, fy - 2.6), (fx + 1, fy - 3.8), (fx + 6, fy - 1.6), (fx + 6, fy + 0.9)))
        p.form(m, SKIN, -0.2 if far else 0.0, radius=3)
    k = local(q((knot[0], -ry + 1.5))[0], deg + knotdeg, knot[1], knot[1])
    if loose:
        m = p.blob(k((-3, 2), (-4, -5), (-9, -11), (-3, -9.4), (0, -13), (3, -9), (8, -10.4), (4, -5), (3, 2)))
    else:
        m = p.blob(k((-3, 2), (-2.8, -4), (-8.6, -9), (-6.4, -13.6), (-2.4, -11.6), (0.8, -15), (3.6, -11.6), (8.4, -12.4), (8.2, -8), (3, -4), (3.4, 2)))
    p.cloth(m, SKIN, 0.0, folds=[k((-0.4, -5), (-3.6, -11)), k((1.4, -5), (4.4, -10.6))], radius=3)
    # the bag: broad below, cheeks out in front
    s_ = sag
    body = p.blob(q((0, -ry), (rx * 0.56, -ry * 0.86), (rx * 0.92, -ry * 0.42), (rx * (1.0 + 0.03 * cheek), ry * 0.06), (rx * (0.98 + s_ * 0.16), ry * 0.5), (rx * (0.62 + s_ * 0.3), ry * 0.88 + s_),
                    (0, ry + s_), (-rx * (0.62 + s_ * 0.3), ry * 0.88 + s_), (-rx * (0.98 + s_ * 0.16), ry * 0.46), (-rx, 0), (-rx * 0.9, -ry * 0.46), (-rx * 0.54, -ry * 0.86)))
    body &= p.rect(0, 0, 95, 78)
    p.form(body, SKIN, 0.04, cuts=(0.09, 0.36, 0.70, 0.94))
    inner = R.erode(body)
    if not loose:                                           # rose thread round the neck
        a = k((-3.4, -2.4), (3.6, -2.4), (3.4, -4.2), (-3.2, -4.2))
        p.flat(p.poly(a), ROSE, 4)
        e = k((3.2, -3), (8.6, -1.4), (10.6, 2.6))
        p.put(p.line(e[0], e[1]) | p.line(e[1], e[2]), ROSE[4])
    # patch and side seam
    m = p.poly(q((-rx * 0.70, -ry * 0.02), (-rx * 0.36, -ry * 0.12), (-rx * 0.30, ry * 0.36), (-rx * 0.66, ry * 0.42))) & inner
    p.put(m, SKIN[3])
    p.put(m & ~R.shift(m, 0, 1), SKIN[4])
    ed = R.dilate(m) & ~m & inner
    p.put(ed & ((R.grid(96, 80)[0].astype(int) + R.grid(96, 80)[1].astype(int)) % 3 == 0), ROSE[3])
    sm = [q((-rx * (0.10 + 0.30 * K.sin(math.pi * t / 9)), -ry + 2 + (2 * ry - 3) * t / 9))[0] for t in range(10)]
    _stitch(p, sm, hot, inner)
    for i in range(wrinkle):
        y = ry * (-0.36 + 0.34 * i)
        w = q((-rx * 0.94, y + 1), (-rx * 0.6, y + 4), (-rx * 0.30, y + 2.6))
        v = q((rx * 0.94, y + 3), (rx * 0.66, y + 6), (rx * 0.44, y + 5))
        for g in (w, v):
            p.put((p.line(g[0], g[1]) | p.line(g[1], g[2])) & inner, SKIN[2])
    # cork in its navel
    n = q((rx * 0.30, ry * 0.66))[0]
    p.put(p.ell(n[0], n[1], 4.2, 3.4) & inner, SKIN[2])
    if cork >= 0:
        e = pol(n, deg + 70, 1 + cork)
        m = p.taper(n, e, 2.2, 3.0) & p.rect(0, 0, 95, 78)
        p.form(m, WOOD, 0.1)
        p.put(p.ell(e[0], e[1], 2.0, 1.5) & m, WOOD[6])
    else:
        p.put(p.ell(n[0], n[1], 2.4, 2.0), A_W if hot >= 1 else INK)
    # cheeks and the sewn mouth between them
    fx = lambda u, v: q((rx * u, ry * v))[0]
    for u, rr in ((0.04, 0.84), (0.80, 0.94)):
        x, y = fx(u, 0.20)
        k_ = (4.6 + 2.4 * cheek) * rr
        m = p.ell(x, y, k_, k_ * 0.94) & inner
        p.put((R.dilate(m) & ~m) & inner & ~p.ell(x, y - 2.0, k_ + 0.6, k_), SKIN[3])
        p.put(m, SKIN[5])
        p.put(m & p.ell(x + 0.6, y + k_ * 0.30, k_ * 0.78, k_ * 0.62), ROSE[5] if hot < 0.5 else ROSE[4])
        p.put(m & p.ell(x + k_ * 0.26, y - k_ * 0.42, k_ * 0.42, k_ * 0.28), SKIN[6])
    mx = [fx(0.22 + 0.40 * t / 6, 0.26 + 0.03 * K.sin(math.pi * t / 6))for t in range(7)]
    if mouth == "sewn":
        for a, b in zip(mx, mx[1:]):
            p.put(p.line(a, b), A_W if hot >= 1 else INK)
        for t in (1, 3, 5):
            a, b = pol(mx[t], deg + 70, 2.6), pol(mx[t], deg + 70, -2.6)
            p.put(p.line(a, b), ROSE[3])
    else:
        x, y = mx[3]
        kx, ky = mouth
        m = p.ell(x, y, kx, ky, math.radians(deg))
        p.put(R.dilate(m), SKIN[2])
        p.put(m, INK)
        if hot > 0:
            p.put(p.ell(x, y, kx - 1.4, ky - 1.4), A_C if hot >= 1 else A_M)
        for t in (-0.6, 0.2, 0.7):                           # burst threads
            e = pol((x + kx * t, y - ky * 0.7), deg - 90 + 40 * t, 4)
            p.put(p.line((x + kx * t, y - ky * 0.7), e), ROSE[3])
    # nose and eyes
    x, y = fx(0.44, -0.10)
    m = p.ell(x, y, 3.0, 2.4)
    p.put(R.dilate(m) & inner & ~p.ell(x, y - 1.4, 4, 3), SKIN[3])
    p.put(m, SKIN[5])
    p.put(p.px(x - 1, y + 1) | p.px(x + 1, y + 1), SKIN[1])
    for i, u in enumerate((0.16, 0.72)):
        x, y = fx(u, -0.36)
        x, y = math.floor(x), math.floor(y)
        if eye == "shut":
            p.put(p.line((x - 2, y), (x - 1, y + 1)) | p.line((x - 1, y + 1), (x + 1, y + 1)) | p.line((x + 1, y + 1), (x + 2, y)), INK)
        elif eye == "x":
            p.put(p.line((x - 2, y - 2), (x + 2, y + 2)) | p.line((x - 2, y + 2), (x + 2, y - 2)), INK)
        else:
            rr = 3.0 if hot >= 0.5 else 2.6
            m = p.ell(x + 0.5, y + 0.5, rr, rr)
            p.put(R.dilate(m), INK if hot < 0.5 else SKIN[1])
            p.put(m, BONE[6])
            ix, iy = x + look[0], y + look[1]
            p.put(p.rect(ix, iy, ix + 1, iy + 1), INK if hot < 0.3 else A_C if hot >= 1 else A_M)
            if hot >= 1:
                p.put((R.dilate(p.rect(ix, iy, ix + 1, iy + 1)) & m) & ~p.rect(ix, iy, ix + 1, iy + 1), INK)
            if eye == "squint":
                p.put(p.rect(x - 3, y - 3, x + 4, y - 1), SKIN[4])
                p.put(p.line((x - 3, y - (0 if i else 2)), (x + 3, y - (2 if i else 0))), INK)
    # near fist over the bag
    ax, ay = arms[0]
    p.limb(q((-rx * 0.74, 4))[0], q((ax, ay))[0], 2.8, 2.4, SKIN)
    m = p.ball(*q((ax, ay))[0], 4.0, 3.8, SKIN)
    x, y = q((ax, ay))[0]
    p.put(p.line((x + 1, y - 1), (x + 1, y + 2)) & m, SKIN[3])
    if extra:
        extra(p, q, 1)
    return p.done(True, tag)


def _empty_skin(f, puffs=0.0, eye="dizzy", settle=0.0, torn=0.0):
    """After the burst: a flat skin on the floor with a face still on it."""
    p = G(96, 80)
    b = (0, 0, 1, 1)[f % 4] * (1 - settle)
    m = p.blob(((12, 78.8), (13, 74), (20, 71), (28, 68.6 - b), (38, 64.6 - b), (50, 63.0 - b * 1.4), (62, 65 - b), (72, 68.6), (81, 72), (85, 76), (84, 78.8), (48, 79.6))) & p.rect(0, 0, 95, 78)
    # the untied neck lies out behind it
    k = p.blob(((18, 73), (10, 70.6), (4, 66.6), (7, 72), (3, 74.4), (8, 76), (6, 78.8), (20, 78.6)))
    p.cloth(k & p.rect(0, 0, 95, 78), SKIN, -0.08, folds=[((8, 74.6), (18, 75))], radius=3)
    p.form(m, SKIN, 0.0, cuts=(0.24, 0.48, 0.80, 0.98), radius=6)
    i = R.erode(m)
    for g in (((24, 72), (30, 74), (34, 78)), ((40, 67), (37, 71), (39, 77)), ((74, 71), (70, 74), (71, 78)), ((60, 67), (62, 69))):
        for a, c in zip(g, g[1:]):
            p.put(p.line(a, c) & i, SKIN[2])
            p.put(R.shift(p.line(a, c), 1, 0) & i, SKIN[5])
    _stitch(p, [(30 + t * 1.3, 69 + t * 1.2) for t in range(8)], 0, i)
    for e in ((46, 68 - b), (58, 68.4 - b)):
        x, y = math.floor(e[0]), math.floor(e[1])
        if eye == "x":
            p.put(p.line((x - 2, y - 1), (x + 1, y + 2)) | p.line((x - 2, y + 2), (x + 1, y - 1)), INK)
        else:
            q = p.ell(x, y, 3.2, 2.2)
            p.put(R.dilate(q) & i, INK)
            p.put(q, BONE[6])
            d = ((-1, 0), (0, 0), (0, -1), (-1, -1))[(f + (2 if x > 50 else 0)) % 4]
            p.put(p.rect(x + d[0], y + d[1], x + d[0] + 1, y + d[1] + 1), INK)
    q = p.ell(53.5, 74.4, 6.6, 2.4 + b * 0.5)                  # mouth fallen open
    p.put(R.dilate(q) & i, SKIN[2])
    p.put(q, INK)
    for x in (49, 54, 58):
        p.put(p.line((x, 71), (x - 1, 74)), ROSE[4])
    # hands and feet, laid out
    p.ball(26, 76, 3.8, 2.8, SKIN)
    p.ball(77.6, 76, 4.0, 3.0, SKIN)
    p.form(p.ell(88, 77, 2.8, 2.2) & p.rect(0, 0, 94, 78), WOOD, 0.1)                   # the cork has rolled away
    if torn:                                                 # ripped along its seams: three rags beside each other
        for g in (((33, 60), (30, 66), (33, 71), (29, 79)), ((66, 60), (69, 67), (65, 72), (68, 79))):
            gap = R.empty(96, 80)
            for a, c in zip(g, g[1:]):
                gap |= p.taper(a, c, 0.6 + torn * 1.3, 0.6 + torn * 1.5)
            hole = gap & (p.rgba[..., 3] > 0)
            p.rgba[hole] = 0
            p.put(R.dilate(hole) & (p.rgba[..., 3] > 0), INK)
            for a in g[1:3]:
                p.put(p.line((a[0] - 3, a[1]), (a[0] + 3, a[1] + 1)), ROSE[3])
    if puffs:
        for x, y, r_ in ((22, 62, 3), (74, 60, 3.6), (50, 55, 3)):
            p.under(p.ell(x, y - puffs * 4, r_ * puffs, r_ * puffs * 0.8), WIND_D)
    return p.done(True, "heldbreath.flat")


def bag_frames():
    B = keyed(bag)
    w4 = lambda f, ph=0.0, a=1.0: K.wave(f, 4, ph, a)
    rest = [B(c=(48, 62 - (0, 1, 2, 1)[f]), r=(22 - (0, 0.4, 0.8, 0.4)[f], 15.4 + (0, 1, 2, 1)[f]), cheek=0.1, knot=(-4, 0.9), knotdeg=-34 + (0, 4, 8, 4)[f], arms=((-20, 10), (18, 10)), eye="shut", sag=0.8, wrinkle=2)
            for f in range(4)]
    idle = [B(c=(48, 55 - (0, 1, 1, 0)[f]), r=(21 + (0, 0.6, 1.0, 0.4)[f], 19.4 + (0, 0.8, 1.2, 0.4)[f]), cheek=(0.8, 1.0, 1.2, 1.0)[f], knotdeg=w4(f, 0.2, 5), arms=((-23, 2 + w4(f, 0.1)), (22, 4 + w4(f, 0.3))),
              look=(0, 0) if f != 2 else (1, 0)) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        fx = [48 + (d_ and 6 or -6) + 6 * K.cos(a + ph) for d_, ph in ((0, 0), (1, math.pi))]
        fy = [78 - max(0.0, K.sin(a + ph)) * 4 for ph in (0, math.pi)]
        walk.append(B(c=(48 + K.sin(a), 55 - abs(K.sin(a)) * 2), deg=5 * K.sin(a), knotdeg=-10 * K.sin(a - 0.8), feet=((fx[0], fy[0]), (fx[1], fy[1])), arms=((-23, 2 - 4 * K.cos(a)), (22, 4 + 4 * K.cos(a)))))

    def hiss(k):
        def ex(p, q, z):
            if z == 0:                                      # air driven out of its neck
                o = q((-17, -17))[0]
                for i, (d, l) in enumerate(((166, 24), (182, 32), (198, 26))):
                    e = pol(o, d, l - k * 5)
                    p.under(p.taper(pol(o, d, 9), e, 2.6 - k * 0.6, 0.8), WIND if i == 1 else WIND_D)
        return ex
    aw = [B(c=(46, 57), deg=-6, r=(22, 18.4), hot=0.2, eye="squint", arms=((-22, 0), (20, 2))),
          B(c=(43, 58), deg=-14, r=(22, 18), hot=0.6, eye="squint", cheek=1.3, arms=((-24, -2), (16, 10)), feet=((36, 78), (54, 78)), knotdeg=-20),
          B(c=(38, 59), deg=-24, r=(23, 17.4), hot=1.0, eye="squint", cheek=1.6, arms=((-25, -4), (14, 14)), feet=((31, 78), (57, 76)), knotdeg=-40)]
    a = [B(c=(58, 57), deg=26, r=(24, 17), hot=1.0, eye="squint", cheek=1.4, loose=True, knot=(-13, 1.0), knotdeg=-74, arms=((-20, 8), (25, -6)), feet=((36, 78), (52, 75)), extra=hiss(0)),
         B(c=(59, 55), deg=20, r=(25, 16.6), hot=1.0, eye="squint", cheek=1.3, loose=True, knot=(-14, 1.0), knotdeg=-70, arms=((-21, 6), (26, -4)), feet=((40, 74), (56, 78)), extra=hiss(1)),
         B(c=(51, 57), deg=6, r=(21.6, 18), hot=0.4, arms=((-22, -4), (22, 0)), knotdeg=20)]
    # b: up on its toes with both fists high, then a belly flop
    bw = [B(c=(48, 54), r=(20.4, 20.4), hot=0.2, arms=((-22, -8), (21, -6))),
          B(c=(48, 51), r=(19, 22.4), hot=0.6, arms=((-22, -19), (21, -18)), cheek=1.3, feet=((43, 78), (53, 78)), knot=(-4, 0.9), eye="squint"),
          B(c=(48, 47), r=(17.4, 25), hot=1.0, arms=((-19, -30), (19, -29)), cheek=1.5, feet=((44, 78), (52, 78)), knot=(-3, 0.8), eye="squint")]

    def thump(k):
        def ex(p, q, z):
            if z == 1:
                for sd in (-1, 1):
                    for i, (dx, h, r_) in enumerate(((31, 4, 4.4), (38, 6, 3.6), (43, 2.4, 2.4))):
                        x = 48 + sd * (dx - 2 + k * 2)
                        p.under(p.ell(x, 78 - h * (0.6 + 0.6 * k), r_ * (1 - 0.25 * k), r_ * 0.8 * (1 - 0.25 * k)) & p.rect(1, 1, 94, 78), SAND[5 if i % 2 else 6])
        return ex
    b = [B(c=(48, 66), r=(30, 12.6), hot=1.0, eye="squint", cheek=1.3, arms=((-33, 6), (33, 6)), feet=((22, 78), (70, 78)), knot=(-4, 1.0), extra=thump(0)),
         B(c=(48, 63.6), r=(27, 15), hot=0.6, eye="shut", cheek=1.0, arms=((-29, 8), (29, 8)), feet=((30, 78), (62, 78)), extra=thump(1)),
         B(c=(48, 54), r=(20.4, 20.6), hot=0.2, arms=((-22, 0), (21, 2)))]
    # c: takes in all the air there is; the seams glow
    cw = [B(c=(48, 54), r=(22, 20.6), hot=0.2, cheek=1.4, arms=((-23, 6), (22, 8)), cork=1),
          B(c=(48, 51), r=(25, 23.6), hot=0.6, cheek=1.9, arms=((-28, 2), (27, 4)), cork=2, knot=(-4, 0.9), eye="open"),
          B(c=(48, 47), r=(30, 28.0), hot=1.0, cheek=2.6, arms=((-33, -4), (32, -2)), cork=4, knot=(-4, 0.62), eye="open", feet=((43, 78), (53, 78)))]

    def bang(k):
        def ex(p, q, z):
            if z == 0:
                o = (48, 46)
                for i in range(10):
                    d = -90 + i * 36 + 10 * k
                    e, g = pol(o, d, (40, 45)[k]), pol(o, d, (22, 33)[k])
                    m = p.poly((e, pol(g, d + 90, (5.4, 2.8)[k]), pol(g, d - 90, (5.4, 2.8)[k]))) & p.rect(1, 1, 94, 78)
                    p.under(m, (WIND, WIND_D)[k] if i % 2 else (A_C if k == 0 else WIND_D))
        return ex
    c = [B(c=(48, 46), r=(31, 29), hot=1.0, cheek=1.0, mouth=(9, 8), cork=-1, arms=((-35, -12), (34, -12)), knot=(-4, 0.8), knotdeg=0, loose=True, eye="open", feet=((40, 76), (58, 76)), extra=bang(0)),
         B(c=(48, 48), r=(22, 17), deg=-16, hot=0.5, cheek=0.4, mouth=(8, 6), cork=-1, arms=((-26, -10), (25, -10)), loose=True, wrinkle=1, knot=(-6, 1.1), knotdeg=30, feet=((38, 66), (58, 70)), extra=bang(1)),
         B(c=(48, 64), r=(27, 12), deg=6, cheek=0.1, mouth=(7, 4), cork=-1, arms=((-29, 2), (28, 0)), loose=True, wrinkle=2, knot=(-14, 1.0), knotdeg=-50, sag=1.0, eye="open", feet=((30, 78), (66, 78))),
         _empty_skin(0, puffs=1.0)]
    tired = [_empty_skin(f) for f in range(4)]
    hurt = [B(c=(44, 56), deg=-14, r=(23, 17.6), eye="x", cheek=0.6, arms=((-24, -8), (22, -8)), knotdeg=30, feet=((38, 78), (54, 76))),
            B(c=(46, 56), deg=-7, r=(20.4, 19.6), eye="x", cheek=0.8, arms=((-22, -2), (22, 0)), knotdeg=-20)]

    def leak(p, q, z):
        if z == 0:
            o = q((-14, 6))[0]
            for d in (170, 194):
                p.under(p.taper(pol(o, d, 6), pol(o, d, 26), 2.4, 0.8), WIND)
    d1 = B(c=(44, 54), deg=-18, r=(23, 19), eye="x", hot=1.0, cheek=1.4, arms=((-25, -10), (24, -12)), knotdeg=30, feet=((38, 78), (56, 75)), extra=leak)
    # untied for good: off round the room with all the air it held, smaller at every turn, and down
    def jet(d, n):
        def ex(p, q, z):
            if z == 0:
                o = q((-10, -12))[0]
                for k in range(n):
                    e = pol(o, d + (k - (n - 1) / 2) * 16, 24 - 3 * (k % 2))
                    p.under(p.taper(pol(o, d + (k - (n - 1) / 2) * 16, 6), e, 2.2, 0.8) & p.rect(1, 1, 94, 77), WIND if k % 2 else WIND_D)
        return ex
    fly = lambda c, r, deg, d, n=3, **k: B(c=c, r=r, deg=deg, eye="x", cheek=0.4, mouth=(5, 4), cork=-1, loose=True, wrinkle=1 if r[0] > 18 else 2, knot=(-5, 1.0), knotdeg=-20,   # noqa: E731
                                            arms=((-r[0] - 3, -6), (r[0] + 3, -8)), feet=((c[0] - 8, c[1] + r[1] + 6), (c[0] + 8, c[1] + r[1] + 4)), extra=jet(d, n), **k)
    death = told(B, d1, fly((40, 40), (23, 18), 24, 200, 5, hot=0.5), fly((66, 30), (21, 15), -30, 120, 4, hot=0.3), fly((58, 22), (20, 14), 160, 20, 4), fly((26, 30), (19, 13), 200, -30), fly((30, 54), (18, 12), 70, 240), fly((62, 50), (18, 11), -20, 150, 2),
                 B(c=(50, 64), deg=10, r=(20, 10.6), eye="x", cheek=0.1, wrinkle=2, sag=0.8, arms=((-22, 2), (22, 2)), loose=True, knot=(-10, 1.0), knotdeg=-44, mouth=(6, 4), cork=-1, feet=((34, 78), (64, 78))),
                 _empty_skin(0, 1.0, "x"), _empty_skin(2, 0.4, "x"), _empty_skin(0, 0, "x", 1.0))
    return dict(enliven(B, {"rest": rest, "idle": idle, "walk": walk, "a_windup": aw, "a": a, "b_windup": bw, "b": b, "c_windup": cw, "c": c, "tired": tired, "hurt": hurt,
            "death": death}, 48, dict(r=(19.6, 20.6), arms=((-16, 6), (16, 6)), feet=((44, 78), (52, 78))),
                   (dict(cheek=1.9, r=(23.0, 21.4), c=(48, 53.5)),
                    dict(cheek=2.0, r=(23.4, 21.8), c=(48, 53), look=(2, 0), cork=1.2),
                    dict(cheek=2.0, r=(23.4, 21.8), c=(48, 53), look=(-2, 0), cork=1.6),
                    dict(cheek=0.5, r=(20.4, 18.6), c=(48, 56), sag=1.0, eye="shut")), whole=()))


def heldbreath_gust():
    """24x24, rolls to the right: a curl of hot stale breath, thick at the front."""
    def draw(p, f):
        E_ = K.EMBER
        a = f * 30
        c = (12.5, 13)
        lumps = [(*pol(c, a + i * 120, 5.6), 5.4) for i in range(3)]
        tail = p.poly(((13, 22.9), (1, 22.9), (3.4, 19.6 - f % 2), (0.8, 16.6), (6, 15)))
        m = tail | p.ell(*c, 7, 7)
        for x, y, rr in lumps:
            m |= p.ell(x, y, rr, rr)
        m &= p.rect(1, 1, 22, 22)
        p.put(m, E_[2])
        i1 = R.erode(m)
        p.put(i1, E_[3])
        p.put(i1 & R.shift(m, -4, 4) & R.erode(i1), E_[3])
        p.put(i1 & ~R.shift(m, -3, 3), E_[4])
        ln = R.empty(24, 24)                               # the curl inside it
        pts = [pol(c, f * 90 + t * 34, 1.2 + t * 0.62) for t in range(13)]
        for u, v in zip(pts, pts[1:]):
            ln |= p.line(u, v)
        p.put(ln & i1, E_[1])
    return _roller(draw, 24, 24)


# --- Saint Nobody (80x80, anchor (40, 79), box 22x54) ---------------------------------------------
def _halo(p, c, r, lit=1.0, deg=0.0, flat=1.0):
    """A plain ring. lit 0: gold that has gone out .. 1: white-hot."""
    a = math.radians(deg)
    o = p.ell(c[0], c[1], r, r * flat, a)
    i = p.ell(c[0], c[1], r - 2.4, max(0.5, r * flat - 2.4), a)
    m = o & ~i
    p.under(R.dilate(m) & ~m, INK)
    cols = (BRASS[3], BRASS[4], BRASS[5]) if lit <= 0 else (BRASS[4], A_M, A_C) if lit < 1 else (A_M, A_C, A_W)
    p.put(m, cols[1])
    p.put(m & ~R.shift(m, -1, 1), cols[2])
    p.put(m & ~R.shift(m, 1, -1), cols[0])


def _saint_sleeve(p, root, ang, l, far=False, w=6.4, sag=5.0, curl=0.0):
    """An empty bell sleeve: it hangs open at the end, gold at the hem, nothing in it."""
    n = 4
    pts, a = [root], ang
    for _ in range(n):
        pts.append(pol(pts[-1], a, l / n))
        a += curl / n
    d = ang + curl
    up = [pol(q, ang + curl * i / n - 90, 3.4 + (w - 3.4) * i / n) for i, q in enumerate(pts)]
    lo = [pol(q, ang + curl * i / n + 90, 3.4 + (w - 3.4) * i / n) for i, q in enumerate(pts)]
    drop = lambda e: [(x, y + sag * (i / n) ** 1.5) for i, (x, y) in enumerate(e)]
    if K.cos(math.radians(d)) >= -0.05:                    # the lower edge hangs, whichever way the arm points
        lo = drop(lo)
    else:
        up = drop(up)
    m = p.poly(up + lo[::-1])
    b = -0.24 if far else 0.02
    p.cloth(m, PAPER, b, folds=[(((up[1][0] + lo[1][0]) / 2, (up[1][1] + lo[1][1]) / 2), ((up[3][0] + lo[3][0] * 2) / 3, (up[3][1] + lo[3][1] * 2) / 3))], radius=4)
    # the gold hem and the dark behind it
    e0, e1 = up[-1], lo[-1]
    v = pol((0, 0), d + 180, 3.0)
    band = p.poly((e0, e1, (e1[0] + v[0], e1[1] + v[1]), (e0[0] + v[0], e0[1] + v[1]))) & m
    p.put(band, BRASS[4 if far else 5])
    p.put(band & ~R.shift(band, 0, -1), BRASS[3])
    cx, cy = (e0[0] + e1[0]) / 2, (e0[1] + e1[1]) / 2
    h = math.hypot(e1[0] - e0[0], e1[1] - e0[1]) / 2
    t = math.atan2(e1[1] - e0[1], e1[0] - e0[0])
    o = p.ell(cx, cy, h, 2.7, t)
    p.flat(o, ROSE, 3 if far else 4)
    p.put(p.ell(cx, cy, h - 1.4, 1.5, t), VOID)
    return cx, cy


def saint(sh=(40, 32), hem=(40, 17), floor=78.0, lean=0.0, halo=(1.0, -18, 10.5), lit=0.5, hdeg=0.0, hflat=1.0, near=(112, 20), far=(70, 19), gap=3.0, glow=0.0, ncurl=0.0, fcurl=0.0,
          folds=0, sag=(5.0, 5.0), slump=0.0, clasp=True, extra=None, order="near", sw=6.4, tag="saintnobody"):
    """sh: middle of the shoulders; hem: (middle, half width); near, far: (direction, length) of the sleeves;
    gap: how far the front stands open at the hem; glow: light inside."""
    p = G(80, 80)
    x, y = sh
    q = local(sh, lean)
    if extra:
        extra(p, 0)
    if halo:
        c = q((halo[0], halo[1]))[0]
        _halo(p, c, halo[2], lit, hdeg, hflat)
    # collar: a stiff fan behind the place where a neck would be
    m = p.blob(q((-7.6, 1), (-11.6, -8.6), (-7.4, -13.4), (0.5, -10.4), (8.4, -14.0), (12.2, -8.8), (8.4, 1.4), (0, 4)))
    p.cloth(m, PAPER, -0.02, radius=3)
    ed = m & ~R.shift(m, 0, 1)
    p.put(ed | R.shift(ed, 0, 1) & m, BRASS[5])
    m = p.blob(q((-5.4, 0), (-8.4, -6.6), (-6.0, -10.0), (0.5, -7.4), (6.8, -10.4), (9.2, -6.8), (6.0, 1), (0.4, 3.8)))
    p.put(m, VOID)
    p.put(m & ~R.shift(m, 1, 0) | m & ~R.shift(m, -1, 0), ROSE[2])
    if glow > 0:
        p.put(p.ell(*q((0.6, 0.6))[0], 4.2, 2.6) & m, A_M if glow < 1 else A_C)
    fr, nr = q((9.0, 7.0))[0], q((-7.6, 7.4))[0]
    _saint_sleeve(p, fr, far[0], far[1], True, sw, sag[1], fcurl)
    if order == "far":
        _saint_sleeve(p, nr, near[0], near[1], False, sw, sag[0], ncurl)
    # the cope: one stiff bell
    hx, hw = hem
    f = floor
    my = y + (f - y) * 0.5
    mid = (x + hx) / 2
    body = p.blob(q((-9.4, 2.6), (-4, -0.6), (0.6, 1.4), (5.0, -0.8), (10.6, 3.0)) + [(mid + hw * 0.86 + slump, my), (hx + hw * 0.97 + slump, f - 6), (hx + hw + 1 + slump, f + 0.4), (hx, f + 1.4),
                                                                                    (hx - hw - 1 - slump, f + 0.4), (hx - hw * 0.97 - slump, f - 6), (mid - hw * 0.86 - slump, my)])
    body &= p.rect(0, 0, 79, int(f))
    top = q((2.0, 1.0))[0]
    fo = [((mid - hw * 0.45, my - 6), (hx - hw * 0.62, f - 5)), ((mid - hw * 0.08, my + 1), (hx - hw * 0.20, f - 5)), ((mid + hw * 0.62, my - 4), (hx + hw * 0.80, f - 5))]
    if folds:
        fo += [((x - 9, y + 9), (mid - hw * 0.7, my + 2)), ((x + 9, y + 10), (mid + hw * 0.4, my + 4))]
    p.cloth(body, PAPER, 0.0, folds=fo, cuts=(0.24, 0.46, 0.74, 0.97), radius=8)
    # hem band and a scatter of gold flames sewn on
    band = body & p.rect(0, int(f) - 4, 79, int(f) - 1)
    p.put(band, BRASS[4])
    p.put(band & ~R.shift(band, 0, 1), BRASS[6])
    p.put(band & p.rect(0, 0, int(hx - hw * 0.45), 79), BRASS[3])
    p.put(body & p.rect(0, int(f), 79, 79), PAPER[2])
    for u, v in ((-0.72, 0.74), (-0.36, 0.52), (-0.42, 0.88), (0.70, 0.80), (-0.60, 0.30)):
        cx, cy = mid + (hx - mid) * v + u * hw * (0.55 + 0.45 * v), y + 4 + (f - 10 - y) * v
        d = p.poly(((cx, cy - 2.6), (cx + 1.7, cy), (cx, cy + 2.0), (cx - 1.7, cy))) & R.erode(body)
        p.put(d, BRASS[4])
    # the opening: two gold bands and the dark between
    bx = hx + hw * 0.30
    op = p.poly((q((0.8, 1.6))[0], q((3.4, 1.6))[0], ((mid + bx) / 2 + 3 + gap * 0.6, my), (bx + gap, f + 1), (bx - gap, f + 1), ((mid + bx) / 2 + 1 - gap * 0.6, my))) & body
    wide = R.dilate(R.dilate(R.dilate(op, diag=True))) & body
    p.put(wide, BRASS[4])
    p.put(wide & R.shift(~wide, -1, 0), BRASS[6])
    p.put(R.dilate(op) & body, ROSE[2])
    p.put(op, VOID)
    if glow > 0:
        i1 = op & R.erode(op)
        p.put(i1, A_M)
        if glow > 0.5:
            p.put(i1 & R.erode(i1), A_C)
        if glow >= 1:
            p.put(R.erode(R.erode(R.erode(i1))), A_W)
    if clasp:
        c = q((2.0, 5.6))[0]
        d = p.poly(((c[0], c[1] - 3.6), (c[0] + 3.8, c[1]), (c[0], c[1] + 3.6), (c[0] - 3.8, c[1])))
        p.form(d, BRASS, 0.12, radius=2)
        p.put(p.rect(int(c[0]) - 1, int(c[1]) - 1, int(c[0]), int(c[1])), ROSE[4])
    if order == "near":
        _saint_sleeve(p, nr, near[0], near[1], False, sw, sag[0], ncurl)
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def _saint_heap(k, ring=None):
    """Cloth on the floor, the collar still standing up, the ring come to rest against it (ring: or where else it is)."""
    p = G(80, 80)
    _halo(p, *(ring or ((57 + (0, 1)[k], 69), 9.0, 0, 0, 1.0)))
    m = p.blob(((9, 79), (13, 73.6), (22, 71), (30, 66 + k), (41, 64.6 + k), (50, 67 + k), (57, 72), (66, 74), (70, 79), (40, 80))) & p.rect(0, 0, 79, 78)
    p.cloth(m, PAPER, 0.0, folds=[((25, 71), (20, 77)), ((36, 68), (34, 77)), ((52, 71), (56, 77))], radius=6)
    b = p.poly(((8, 79), (13, 73), (17, 71.6), (20, 79))) & m
    p.put(b, BRASS[4])
    p.put(b & ~R.shift(b, 0, 1), BRASS[6])
    c = p.blob(((31, 70), (27, 61 + k), (33, 58.4 + k), (40, 61 + k), (47, 58 + k), (51, 62 + k), (47.6, 70), (39, 72)))
    p.cloth(c, PAPER, 0.02, radius=3)
    ed = c & ~R.shift(c, 0, 1)
    p.put(ed | R.shift(ed, 0, 1) & c, BRASS[5])
    v = p.blob(((33.4, 69), (30.6, 63 + k), (34, 61.6 + k), (40, 64 + k), (46, 61.6 + k), (48, 64 + k), (45.6, 69), (39, 70.6)))
    p.put(v, VOID)
    _saint_sleeve(p, (52, 74), 8, 14, False, 3.6, 0.6)
    d = p.poly(((25, 73), (29, 76.4), (25, 78.6), (21, 76.4)))
    p.form(d, BRASS, 0.12, radius=2)
    p.put(p.rect(0, 79, 79, 79), (0, 0, 0, 0))
    a = p.rgba[..., 3] > 0
    p.put(p.rect(0, 79, 79, 79) & R.shift(a, 0, 1), INK)
    return p.done(True, "saintnobody.heap")


def saint_frames():
    B = keyed(saint)
    w4 = lambda f, ph=0.0, a=1.0: K.wave(f, 4, ph, a)
    rest = [B(sh=(37, 49 + (0, 0, 1, 1)[f]), hem=(38, 18), lean=10, halo=(3, -17 - (0, 1, 1, 0)[f], 10), lit=0.0, near=(38, 17), far=(100, 11), ncurl=-14, sag=(3, 2), gap=1.0, slump=1, sw=5.4) for f in range(4)]
    idle = [B(sh=(40, 32 + (0, 0, 1, 1)[f]), hem=(40 + w4(f, 0.3, 0.5), 17), halo=(1, -18 + (0, -1, -1, 0)[f], 10.5), near=(114 + w4(f, 0.2, 3), 20), far=(68 + w4(f, 0.35, 3), 19), gap=3 + w4(f, 0.2, 0.6)) for f in range(4)]
    walk = [B(sh=(42, 32 + (0, 1, 1, 0, 1, 1)[f]), lean=6, hem=(38.4 + K.wave(f, 6, 0.1, 1.4), 17 + K.wave(f, 6, 0.35, 0.8)), halo=(0.4 + K.wave(f, 6, 0.4, 0.8), -18, 10.5), near=(122 + K.wave(f, 6, 0.2, 12), 19),
              far=(84 - K.wave(f, 6, 0.2, 12), 18), gap=2.6 + K.wave(f, 6, 0.3)) for f in range(6)]
    # a: both sleeves wound back behind it, then a whip of cloth and gold
    aw = [B(sh=(39, 32), lean=-3, near=(130, 21), far=(110, 18), hem=(41, 15.5), lit=0.6),
          B(sh=(36, 34), lean=-9, near=(160, 23), far=(140, 20), ncurl=16, hem=(42, 16), lit=0.6, glow=0.4),
          B(sh=(33, 37), lean=-15, near=(186, 25), far=(170, 22), ncurl=30, fcurl=20, hem=(43, 17), lit=1.0, glow=1.0, sag=(7, 6), halo=(-1, -17.5, 10.5))]

    def lash(k):
        def ex(p, z):
            if z == 0:
                p.arc((40, 48), 38, 25, -120 + 40 * k, 20 + 20 * k, (8, 3)[k], (WIND, WIND_D)[k])
        return ex
    a = [B(sh=(43, 36), lean=15, near=(-8, 33), far=(-28, 24), ncurl=16, fcurl=10, hem=(37, 17), lit=1.0, glow=1.0, extra=lash(0), sw=8, sag=(5, 4), gap=5),
         B(sh=(44, 37), lean=17, near=(12, 30), far=(-4, 24), ncurl=26, fcurl=16, hem=(37, 17), lit=1.0, glow=0.5, extra=lash(1), sw=8, sag=(6, 4), gap=5),
         B(sh=(41, 33), lean=6, near=(76, 22), far=(52, 20), hem=(39, 16), lit=0.6)]
    # b: one sleeve lifted beside the ring like a thrower's arm, then flung out straight
    bw = [B(sh=(40, 32), near=(150, 19), far=(40, 19), lit=0.6, order="near"),
          B(sh=(39, 33), lean=-5, near=(200, 21), far=(14, 21), lit=0.6, glow=0.4, sag=(2, 5)),
          B(sh=(38, 35), lean=-10, near=(244, 25), far=(-6, 23), ncurl=20, lit=1.0, glow=1.0, sag=(-2, 6), sw=7, halo=(3, -16, 10))]
    b = [B(sh=(44, 34), lean=13, near=(4, 32), far=(-14, 24), hem=(38, 16), lit=1.0, glow=1.0, sag=(4, 3), sw=7.4),
         B(sh=(43, 33), lean=9, near=(20, 28), far=(2, 24), hem=(39, 16), lit=0.6, glow=0.4, sag=(5, 4)),
         B(sh=(41, 32), lean=3, near=(82, 21), far=(56, 20), lit=0.6)]
    # c: rises off the floor with the cope thrown open, the ring swelling behind it
    cw = [B(sh=(40, 31), near=(140, 20), far=(40, 20), lit=0.6, gap=4, glow=0.4),
          B(sh=(40, 29), near=(172, 24), far=(8, 23), lit=0.6, gap=6, glow=0.6, floor=76, halo=(1, -14, 11.5), clasp=True),
          B(sh=(40, 28), near=(206, 27), far=(-26, 26), ncurl=-10, fcurl=10, lit=1.0, gap=9.5, glow=1.0, floor=72, halo=(1, -10, 14.5), clasp=False, hem=(40, 19), sw=8, sag=(9, 9))]

    def rays(k):
        def ex(p, z):
            if z == 0:
                for i in range(7):
                    d = 180 + i * 30
                    m = p.poly((pol((41, 20), d, 38 - 3 * k), pol((41, 20), d + 4, 24), pol((41, 20), d - 4, 24))) & p.rect(1, 1, 78, 78)
                    p.under(m, (A_C, A_M)[k])
        return ex
    c = [B(sh=(40, 28), near=(170, 29), far=(10, 28), ncurl=-20, fcurl=20, lit=1.0, gap=10, glow=1.0, floor=72, halo=(1, -8, 15.5), clasp=False, hem=(40, 20), sw=8, sag=(8, 8), extra=rays(0)),
         B(sh=(40, 28), near=(186, 28), far=(-6, 27), lit=1.0, gap=9, glow=1.0, floor=73, halo=(1, -9, 15), clasp=False, hem=(40, 19), sw=8, sag=(8, 8), extra=rays(1)),
         B(sh=(40, 29), near=(166, 27), far=(14, 26), ncurl=-14, fcurl=14, lit=1.0, gap=8, glow=0.6, floor=74, halo=(1, -10, 14), clasp=False, hem=(40, 18), sw=8, sag=(8, 8)),
         B(sh=(40, 32), near=(130, 21), far=(52, 20), lit=0.6, gap=4, glow=0.2)]
    # tired: sunk to its knees, dark, the ring slipped down askew round its collar
    tired = [B(sh=(40, 56 + (0, 0, 1, 1)[f]), lean=16, hem=(37, 19), halo=(6, -12.6 + (0, 0, 1, 0)[f], 9.6), lit=0.0, hdeg=-24, hflat=0.52, near=(118 + w4(f, 0.2, 2), 17), far=(66, 15), ncurl=30, sag=(2, 2), gap=6.5, folds=1, slump=1.6, clasp=True,
               sw=5.6) for f in range(4)]
    hurt = [B(sh=(35, 33), lean=-16, hem=(42, 16), near=(60, 20), far=(24, 21), lit=0.0, halo=(-6, -18, 10), hdeg=-30, hflat=0.7, gap=5),
            B(sh=(37, 32), lean=-9, hem=(41, 16), near=(90, 20), far=(46, 20), lit=0.0, halo=(-2, -17, 10.5), hdeg=-14, hflat=0.86, gap=4)]
    d1 = B(sh=(34, 34), lean=-20, hem=(43, 16), near=(40, 21), far=(10, 22), lit=1.0, halo=(-7, -16, 10), hdeg=-40, hflat=0.6, gap=7, glow=1.0, clasp=False)
    # there never was anyone: the robe drops where it stands, and the ring hangs on over nothing for a while before it falls
    up = dict(sh=(40, 32), hem=(40, 17), near=(64, 20), far=(112, 19), lit=1.0, clasp=True)
    drop = lambda y, **k: B(**{**dict(sh=(40, y), hem=(40, 18 + (y - 32) * 0.12), near=(104, 18), far=(76, 17), halo=(0, 14 - y, 10.5), lit=1.0, gap=5, folds=1, slump=(y - 32) * 0.08), **k})   # noqa: E731
    death = told(B, d1, 0.55, B(**up, halo=(0, -18, 10.5), glow=0.6, gap=4), B(**up, halo=(0, -18, 10.5), gap=2), drop(43), drop(56, near=(120, 15), far=(60, 15), sag=(2, 2)),
                 _saint_heap(0, ((40, 14), 10.5, 1.0, 0, 1.0)), _saint_heap(1, ((40, 14), 10.5, 1.0, 0, 1.0)), _saint_heap(1, ((40, 14), 10.5, 0.4, 0, 1.0)), _saint_heap(1, ((45, 32), 10.0, 0.0, 20, 0.8)), _saint_heap(1, ((62, 66), 10.0, 0, 70, 0.7)),
                 _saint_heap(1, ((66, 58), 9.6, 0, 60, 0.9)), _saint_heap(0), _saint_heap(1))
    return dict(enliven(B, {"rest": rest, "idle": idle, "walk": walk, "a_windup": aw, "a": a, "b_windup": bw, "b": b, "c_windup": cw, "c": c, "tired": tired, "hurt": hurt,
            "death": death}, 40, dict(near=(95, 19), far=(85, 18), hem=(40, 14), gap=1.5),
                   (dict(near=(64, 20), far=(34, 19), halo=(4.0, -16, 10.5), hdeg=12.0),
                    dict(near=(50, 21), far=(18, 19), halo=(5.0, -15, 10.5), hdeg=18.0, gap=5.0, glow=0.3),
                    dict(near=(140, 20), far=(96, 19), halo=(-3.0, -17, 10.5), hdeg=-14.0),
                    dict(halo=(1.0, -15, 10.5), hdeg=0.0, sh=(40, 34), lit=0.2))))


def saintnobody_hand():
    """16x16. fly: an open hand, fingers first; orbit: the same hand upright, two fingers raised."""
    gd = dict(zip(range(1, 7), K.GOLD))
    fly, orbit = [], []
    for f in range(4):
        p = G(16, 16)
        q = local((8, 8), (-7, 0, 7, 0)[f])
        sp = (0.0, 0.7, 0.0, -0.5)[f]
        for a, b, w in (((1, -1.5), (5.6, -3.4 - sp), 0.9), ((1, 0.2), (6.8, -0.6), 0.9), ((1, 2.0), (6.0, 2.4 + sp), 0.9), ((-2, -2), (0.8, -5.0 - sp), 1.0)):
            m = p.cap(*q(a, b), w)
            p.flat(m, gd, 4)
            p.put(m & ~R.shift(m, 0, 1), gd[5])
        m = p.blob(q((-4.4, -2.4), (0, -3.2), (2.6, -1.4), (2.6, 2.4), (0, 3.6), (-4.4, 2.6)))
        p.flat(m, gd, 4)
        p.put(m & ~R.shift(m, -1, 1), gd[5])
        p.put(m & ~R.shift(m, 0, -1), gd[3])
        m = p.poly(q((-6.4, -3.0), (-4.2, -3.0), (-4.2, 3.2), (-6.4, 3.2)))
        p.flat(m, PAPER, 5)
        p.put(m & ~R.shift(m, 0, -1), PAPER[3])
        fly.append(p)
        p = G(16, 16)
        q = local((8, 8.5 + (0, 0, -1, -1)[f]), (-8, 0, 8, 0)[f])
        for a, b, w in (((-0.9, 0), (-1.4, -5.4), 0.95), ((1.0, 0), (1.3, -5.6), 0.95), ((-2.6, 1), (-4.2, -1.8), 1.0)):
            m = p.cap(*q(a, b), w)
            p.flat(m, gd, 4)
            p.put(m & ~R.shift(m, -1, 0), gd[5])
        m = p.blob(q((-3, -1.0), (0, -1.8), (3.4, -1.4), (3.6, 1.6), (2.2, 3.6), (-2.2, 3.6)))
        p.flat(m, gd, 4)
        p.put(m & ~R.shift(m, -1, 1), gd[5])
        p.put(m & ~R.shift(m, 1, -1), gd[3])
        a, b = q((1.4, 0.6), (3.4, 0.6))
        p.put(p.line(a, b) & m, gd[3])
        m = p.poly(q((-2.8, 3.8), (2.8, 3.8), (3.2, 5.8), (-3.2, 5.8)))
        p.flat(m, PAPER, 5)
        orbit.append(p)
    return {"fly": fly, "orbit": orbit}


ENEMIES = {"kiteabbot": K.framed(by_name(abbot_frames), "b"), "weathercock": by_name(cock_frames), "cantor": by_name(cantor_frames), "standard": by_name(bearer_frames),
           "heldbreath": by_name(bag_frames), "saintnobody": by_name(saint_frames)}
ENEMY_FX = {"kiteabbot_slip": by_name(kiteabbot_slip), "weathercock_quill": K.framed(by_name(weathercock_quill), "lr"), "cantor_chime": by_name(cantor_chime),
            "standard_wave": K.framed(by_name(standard_wave), "l"), "standard_banner": by_name(standard_banner), "heldbreath_gust": by_name(heldbreath_gust),
            "saintnobody_hand": K.framed(by_name(saintnobody_hand), "lrtb")}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
