"""The mini-bosses of the Crystal Caverns and what they throw: Sevenfold (seven blades of glass on one
hinge), the Twice-Heard (a wading bird with a tuning fork for a beak), Clutchstone (a geode on legs),
the Snuffer (a bent pole in a coat of wax, a bell-cone for a hood).

All face right and stand on the last row but one; the last row is outline. Every windup row ends in
the pose the game holds. What they share is in redraw/mini_crystal_kit.py."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .foe_kit import between, enliven, keyed, told
from .mini_crystal_kit import (BEAT, BLUE, BRASS, C, DARK, E_C, E_D, E_M, E_W, FAR, FROST, G_C, G_D, G_M, G_W, GREY, INK, QUARTZ, R_C, R_M, ROSE, dim, fade, glow_overlay, ik,
                               local, pol, rows, WAX)

# --- Sevenfold (64x64, anchor 28, box 18x44) ----------------------------------------------------


def _face(p, x, y, deg, hot, eye):
    """A narrow face seen in three facets: one eye, three times."""
    q = local((x, y), deg)
    m = p.poly(q((-4.2, -5.0), (0.8, -7.2), (5.2, -4.6), (4.8, 0.5), (2.0, 9.4), (-2.2, 2.6)))
    p.ring(m, INK)
    p.put(m, QUARTZ[5])
    p.put(p.poly(q((-6, -9), (-1.2, -9), (-0.6, 3), (1.4, 9), (-6, 9))) & m, QUARTZ[3])
    p.put(p.poly(q((3.0, -9), (9, -9), (9, 9), (1.4, 9), (3.4, 1))) & m, QUARTZ[6])
    p.put(p.line(*q((2.0, 3.4), (3.6, 3.0))) & m, QUARTZ[3])
    for u in (-2.6, 0.5, 3.6):
        e = q((u, -1.4))[0]
        ex, ey = math.floor(e[0]), math.floor(e[1])
        if eye == "x":
            p.put(p.rect(ex, ey, ex, ey + 1), INK)
        else:
            p.put(p.rect(ex, ey - 1, ex, ey + 2) & m, QUARTZ[1])
            p.eye(ex, ey, 0.6 if hot >= 1 else hot, shut=eye == "shut")
            if hot >= 1:
                p.put(p.rect(ex, ey, ex, ey + 1), (255, 244, 184, 255))


def _arm(p, sh, el, ang, ln, far=False, bow=1.0):
    """A thin rod and the long straight blade folded on its end."""
    p.limb(sh, el, 1.5, 1.2, FAR if far else BLUE)
    tip = pol(el, ang, ln)
    p.shard(pol(el, ang + 180, 3), tip, (1.0, 3.1, 2.6, 1.9, 0.2), FAR if far else FROST, bow=bow, lean=0.25, cut=None if far else (0.52, 0.12))
    p.ball(el[0], el[1], 1.7, 1.7, FAR if far else ROSE)


LEG = (1.4, 3.6, 2.6, 1.8, 0.9, 0.2)


def sevenfold(x=28.0, hip=(0.0, -24.0), lean=3.0, th=15.0, feet=((-7.0, 0.0), (6.0, 0.0)), bows=(1.0, -1.0), tail=(226, 19), crest=(140, 18),
              near=((10, -4), -80, 25), far=((13, -7), -68, 23), abow=(1.0, 1.0), head=(2.5, -4.0, 0.0), hot=0.0, eye="open", fan=0.0, tag="sevenfold", extra=None):
    """near / far arm: (elbow from the shoulder, direction of the blade, its length); tail, crest: (direction, length);
    fan: how far the back blades are spread behind it."""
    p = C(64, 64)
    fl = 63.0
    hp = (x + hip[0], fl + hip[1])
    nk = (hp[0] + lean, hp[1] - th)
    sh = (nk[0] - 0.5, nk[1] + 4.0)
    hd = (nk[0] + head[0], nk[1] + head[1])
    _arm(p, (sh[0] + 1.5, sh[1]), (sh[0] + far[0][0], sh[1] + far[0][1]), far[1], far[2], True, abow[1])
    ft = (x + feet[1][0], fl + feet[1][1])
    p.shard((hp[0] + 1.5, hp[1] - 2), ft, tuple(w * 0.9 for w in LEG), FAR, bow=bows[1])
    p.shard((hp[0], hp[1] - 1), pol(hp, *tail), (1.2, 3.2, 2.6, 1.6, 0.2), BLUE, bow=-1, cut=(0.45, 0.14))
    if fan:
        for k, a in enumerate((178, 156)):
            p.shard(pol(sh, a, 1), pol(sh, a - 4, fan * (1 - 0.06 * k)), (0.8, 2.6, 1.8, 0.2), BLUE if k else FAR)
    c0 = (hd[0] - 0.5, hd[1] - 2.5)
    p.shard(c0, pol(c0, *crest), (1.6, 2.5, 1.7, 0.2), BLUE, bow=0.8)
    ft = (x + feet[0][0], fl + feet[0][1])
    p.shard((hp[0] - 0.5, hp[1] - 2), ft, LEG, FROST, bow=bows[0], cut=(0.42, 0.10))
    # the body: a long kite, widest at the shoulders, its waist no wider than the pin
    p.shard((nk[0] + 0.8, nk[1] - 1), (hp[0] + 0.2, hp[1] + 5), (1.6, 6.8, 5.6, 4.0, 2.6, 0.4), BLUE, lean=0.15, glint=0.0, cut=(0.30, 0.16))
    p.ball(hp[0], hp[1] - 0.5, 2.3, 2.3, ROSE)
    _face(p, hd[0], hd[1], head[2], hot, eye)
    _arm(p, sh, (sh[0] + near[0][0], sh[1] + near[0][1]), near[1], near[2], False, abow[0])
    if extra:
        extra(p)
    return p.done(True, tag)


# the seven blades once more, from the left: (direction in the fan, length, half-width, ramp, where it ends up standing, its lean, its turn to fall)
_SEVEN = ((184, 21, 3.0, FAR, 8, -7, 5), (154, 23, 3.4, BLUE, 16, 4, 2), (122, 25, 3.2, FROST, 23, -3, 4), (90, 27, 3.6, FROST, 31, 2, 0), (58, 25, 3.2, FROST, 39, -4, 3), (26, 23, 3.4, BLUE, 47, 5, 1), (-4, 21, 3.0, FAR, 55, 9, 6))


def _unfolded(t, down, face, crack=False):
    """The fan it was: seven blades on one pin. t: how far they are spread; down: how many pictures ago the first of them fell."""
    p = C(64, 64)
    pin = (31, 41)
    for a, ln, w, r, x, lean, turn in sorted(_SEVEN, key=lambda b: -abs(b[0] - 90)):
        u = (down - turn * 0.5) * 0.5
        g = min(1.0, max(0.0, u))
        ws = tuple(v * (1 - 0.22 * g) for v in (w * 0.4, w, w * 0.8, w * 0.5, 0.2))
        a = 90 + (a - 90) * t
        o, e = pol(pin, a, 3), pol(pin, a, ln + 2)
        if g > 0:                                                # point down into the floor, and there it stands
            f = pol((x, 61.5), 90 + lean * 1.5, ln * (0.72 if turn % 2 else 1.04))
            o, e = ((o[0] + (f[0] - o[0]) * g, o[1] + (f[1] - o[1]) * g * g), (e[0] + (x - e[0]) * g, e[1] + (61.5 - e[1]) * g * g))
            if 0 < g < 1:
                o = ((o[0] + e[0]) / 2, min(o[1], e[1] - ln * 0.7))
        p.shard(o, e, ws, r, cut=(0.4, 0.12))
    if crack:
        p.crackle((31, 40), (29, 31), (32, 24), (31, 16))
        p.crackle((31, 40), (22, 35), (15, 33))
        p.crackle((31, 40), (41, 34), (48, 33))
    g = min(1.0, max(0.0, (down - 3.0) * 0.5))
    p.ball(pin[0] + 3 * g, pin[1] + 19.5 * g * g, 2.2, 2.2, ROSE)
    _face(p, *face)
    return p.done(True, "sevenfold.death")


def splinter(x=28.0, w=1.0, h=46.0, glint=0.0, peep=False, open_=0.0, tag="sevenfold.splinter"):
    """Folded shut: seven blades on top of each other, one splinter of rock glass."""
    p = C(64, 64)
    fl = 63.0
    for k, (dx, top, ww, r) in enumerate(((-6.0, 0.66, 3.4, FAR), (5.6, 0.60, 3.2, FAR), (-3.0, 0.86, 3.8, BLUE), (3.4, 0.82, 3.6, BLUE), (0.0, 1.0, 4.4, FROST),
                                          (-4.0, 0.44, 2.8, FROST), (4.4, 0.36, 2.6, FROST))):
        s = 1 if dx > 0 else -1 if dx < 0 else 0
        p.shard((x + dx * w * 0.75, fl), (x + dx * w + s * open_ * (9 if k < 4 else 5), fl - h * top + abs(s) * open_ * 4), tuple(q * max(w, 0.35) for q in (ww * 0.8, ww, ww * 0.9, ww * 0.6, 0.3)), r,
                cut=(0.55, 0.10) if r is FROST and w > 0.6 else None)
    if peep:
        p.put(p.rect(x, fl - h * 0.62, x, fl - h * 0.62 + 1), E_D if peep == "shut" else (242, 140, 53, 255))
    if glint:
        c = (math.floor(x + 1), math.floor(fl - h * glint))
        for k in range(1, 4):
            p.put(p.px(c[0] - k, c[1]) | p.px(c[0] + k, c[1]) | p.px(c[0], c[1] - k) | p.px(c[0], c[1] + k), (162, 244, 230, 255))
        p.put(p.px(*c), (237, 255, 244, 255))
    return p.done(True, tag)


def sevenfold_frames():
    B = keyed(sevenfold)
    s4 = BEAT
    rest = [splinter(peep="shut"), splinter(peep="shut"), splinter(peep="shut", h=46.8), splinter(peep="shut", h=46.8)]
    idle = [B(hip=(0, -24 + s4[f] * 0.5), near=((10, -4 + s4[f] * 0.4), -80 - s4[f] * 2, 25), far=((13, -7 + s4[f] * 0.3), -68 + s4[f] * 2, 23),
              crest=(140 + s4[f] * 2, 18), tail=(226 + s4[f] * 2, 19), head=(2.5, -4 + (0, 0, 0.6, 0.6)[f], 0)) for f in range(4)]
    # the splinter creaks, thinks better of it, opens, and there it stands
    low = B(hip=(0, -19), lean=1, feet=((-4, 0), (4, 0)), near=((6, 1), 98, 21), far=((6, 0), 80, 21), crest=(98, 15), tail=(264, 17), head=(1, -2, 8), eye="shut")
    wake = [splinter(peep=True, h=47, open_=0.16), splinter(peep="shut", h=46), splinter(peep=True, h=47, open_=0.7), between(B, low, idle[0], 0.35), between(B, low, idle[0], 1.1)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        ft = [(K.cos(a + d) * 9, -max(0.0, K.sin(a + d)) * 5) for d in (0, math.pi)]
        walk.append(B(hip=(0, -24 + abs(K.cos(a)) * 1.4), lean=5, feet=ft, near=((10, -4 + K.cos(a)), -74 + 6 * K.cos(a), 25), far=((13, -7 - K.cos(a)), -62 - 6 * K.cos(a), 23),
                      crest=(146 + 3 * K.sin(a), 18), tail=(218 + 5 * K.sin(a), 19)))
    aw = [B(x=28, hip=(-1, -23), lean=0, near=((7, -7), 40, 21), far=((10, -8), 10, 21), hot=0.4),
          B(x=28, hip=(-2, -20), lean=-2, feet=((-9, 0), (9, 0)), near=((-3, -9), 104, 23), far=((8, -8), 60, 19), crest=(158, 16), head=(3.5, -3, -6), hot=0.6),
          B(x=29, hip=(-2, -18), lean=-3, feet=((-11, 0), (12, 0)), near=((-7, -7), 142, 26), far=((5, -10), 116, 19), crest=(176, 15), tail=(204, 19), head=(4.5, -2.5, -8), hot=1.0)]
    at = [B(x=15, hip=(6, -16), lean=10, th=12, feet=((-12, 0), (20, 0)), bows=(1, -2), near=((8, 1), -10, 25), far=((9, -5), 12, 24), abow=(-2, 2), crest=(164, 16), tail=(194, 14), head=(3, -2.5, 6), hot=1.0),
          B(x=15, hip=(7, -15), lean=11, th=11, feet=((-12, 0), (21, 0)), bows=(1, -2), near=((8, 4), -32, 27), far=((10, 0), -14, 23), abow=(-2, 2), crest=(168, 16), tail=(190, 15), head=(3, -2, 10), hot=0.6),
          B(x=20, hip=(3, -18), lean=8, th=14, feet=((-10, 0), (14, 0)), near=((10, 3), -66, 24), far=((13, -1), -50, 22), crest=(154, 17), tail=(208, 18), head=(3, -2.5, 6), hot=0.3)]
    bw = [B(hip=(0, -23), lean=1, near=((8, -2), 112, 18), far=((10, -2), 76, 18), fan=12, hot=0.4),
          B(x=30, hip=(0, -21), lean=0, feet=((-8, 0), (7, 0)), near=((8, 2), 128, 22), far=((8, 0), 50, 20), fan=20, crest=(118, 17), tail=(212, 22), hot=0.6),
          B(x=32, hip=(0, -19), lean=0, feet=((-10, 0), (9, 0)), near=((8, 4), 138, 25), far=((8, 1), 40, 22), fan=27, crest=(108, 19), tail=(204, 26), hot=1.0)]
    bt = [B(x=22, hip=(1, -20), lean=8, feet=((-10, 0), (13, 0)), near=((10, -1), 6, 22), far=((10, -4), 30, 22), abow=(-1, 1), fan=15, crest=(152, 16), head=(3, -3, 4), hot=1.0),
          B(x=22, hip=(1, -20), lean=8, feet=((-10, 0), (13, 0)), near=((10, 1), -12, 22), far=((10, -2), 8, 22), abow=(-1, 1), fan=9, crest=(150, 16), head=(3, -3, 4), hot=0.6),
          B(x=25, hip=(0, -22), lean=5, feet=((-8, 0), (9, 0)), near=((10, -1), -48, 23), far=((12, -4), -34, 22), crest=(146, 17), hot=0.3)]
    cw = [B(hip=(0, -25), lean=1, feet=((-4, 0), (4, 0)), near=((7, 1), -90, 23), far=((8, -2), -86, 22), crest=(118, 16), tail=(246, 19), hot=0.4),
          B(hip=(0, -24), lean=0, feet=((-2.5, 0), (2.5, 0)), near=((5, 2), 97, 23), far=((6, 1), 82, 23), crest=(100, 16), tail=(262, 21), head=(1, -2, 0), hot=0.8),
          splinter(w=1.0, h=54, open_=0.8, glint=0.62)]
    ct = [splinter(w=0.5, h=58, glint=0.5), splinter(w=0.14, h=56), splinter(w=0.5, h=56, glint=0.7), splinter(w=1.0, h=50, open_=0.5, peep=True)]
    # on its knees between its own arms, their points stuck in the floor
    tired = [B(x=22, hip=(-1, -13 + s4[f] * 0.4), lean=8, th=14, feet=((-13, 0), (8, 0)), bows=(3, -7), near=((8, 2), -82, 18), far=((15, 0), -78, 19), crest=(196 + s4[f] * 3, 15), tail=(190, 17),
               head=(4.5, 2 + s4[f] * 0.5, 28), eye="shut") for f in range(4)]
    hurt = [B(x=27, hip=(-1, -23), lean=-6, feet=((-6, 0), (9, -3)), near=((7, -5), 34, 21), far=((9, -8), 14, 20), crest=(104, 16), tail=(240, 18), head=(-1, -4, -22), eye="x"),
            B(x=27, hip=(-1, -23), lean=-3, feet=((-6, 0), (7, 0)), near=((9, -3), -18, 21), far=((10, -6), -34, 20), crest=(120, 16), head=(0, -4, -12), eye="x")]
    d0 = B(x=27, hip=(-1, -23), lean=-8, feet=((-5, 0), (11, -5)), near=((6, -7), 62, 20), far=((9, -8), 24, 19), crest=(96, 15), tail=(236, 18), head=(-2, -4, -30), hot=1.0,
           extra=lambda p: p.crackle((21, 26), (25, 31), (23, 36), (28, 42)))
    # the fan opens as far as it goes; then the blades drop off the pin one by one and stay standing where they strike
    death = told(B, d0, _unfolded(0.3, 0, (31, 20, -14, 1.0, "open")), _unfolded(0.8, 0, (31, 18, -6, 1.0, "open")), _unfolded(1.0, 0, (31, 17, 0, 1.0, "open")), _unfolded(1.0, 0, (31, 17, 0, 0.3, "open"), True),
                 *(_unfolded(1.0, d, (31 + d * 0.5, y, a, 0, "x")) for d, y, a in ((1, 18, 4), (2, 23, 10), (3, 33, 24), (4, 46, 50), (5, 54, 78), (6, 55, 70))))
    return enliven(B, [("rest", rest), ("wake", wake), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", at), ("b_windup", bw), ("b", bt), ("c_windup", cw), ("c", ct),
            ("tired", tired), ("hurt", hurt), ("death", death)], 28, dict(lean=0.0, head=(0.0, -4.0, 0.0), near=((6, -3), -88, 22), far=((-5, -4), -92, 22), tail=(250, 16), crest=(100, 16), feet=((-4.0, 0.0), (4.0, 1.5))),
                   (dict(near=((9, -9), -10, 25), far=((12, -9), -104, 23), head=(3.5, -3.0, 12.0)),
                    dict(near=((8, -10), 24, 25), far=((12, -9), -112, 23), head=(3.5, -3.0, 14.0)),
                    dict(near=((9, -9), -16, 25), far=((12, -9), -98, 23), head=(3.5, -3.0, 10.0)),
                    dict(head=(1.5, -5.0, -14.0), fan=0.35, crest=(128, 18))), whole=())


# --- The Twice-Heard (80x80, anchor 34, box 20x54) ----------------------------------------------
def _fork(p, x, y, deg, ln=23.0, ring=0.0, gap=3.4):
    """A tuning fork for a beak, its stem at (x, y), pointing along deg (0 = ahead, 90 = down)."""
    q = local((x, y), deg)
    m = p.poly(q((-2, -1.4), (4.4, -1.3), (4.4, 1.3), (-2, 1.4))) | p.poly(q((3.4, -gap - 0.2), (5, -gap - 1.2), (6.8, -gap - 1.2), (6.8, gap + 1.2), (5, gap + 1.2), (3.4, gap + 0.2)))
    top = p.poly(q((5, -gap - 1.2), (ln, -gap - 1.1), (ln, -gap + 1.0), (5, -gap + 0.9)))
    low = p.poly(q((5, gap - 0.9), (ln, gap - 1.0), (ln, gap + 1.1), (5, gap + 1.2)))
    p.ring(m | top | low, INK)
    p.put(m, QUARTZ[4])
    p.put(top, QUARTZ[5])
    p.put(low, QUARTZ[4])
    U, V = p.xf(x, y, deg)
    p.put(m & (U < 2.4) & (U > 0.4), QUARTZ[2])
    tips = (top | low) & (U > ln - 4.5)
    p.put(tips, QUARTZ[6])
    if ring > 0:
        p.put((top | low) & (U > ln - 4 - 9 * ring), G_C)
        p.put(tips, G_W)
        c = q((ln - 4, 0))[0]
        for k in range(1 + int(ring > 0.6) + int(ring > 0.9)):
            for a0 in (-38, 142):
                p.sound(c[0], c[1], 7 + 5 * k, a0 - deg, a0 - deg + 76, (G_C, G_M, G_D)[k], 1.4)
    return q((ln, 0))[0]


def _plume(p, o, ang, spread, ln, n=3, far=False, bow=1.5):
    """A wing: a few long feathers of quartz fanned from the shoulder."""
    for k in range(n - 1, -1, -1):
        a = ang + spread * k
        l = ln * (1.0, 0.86, 0.72, 0.6)[k]
        r = FAR if far else (QUARTZ, BLUE, QUARTZ, BLUE)[k]
        p.shard(pol(o, a + 180, 1), pol(o, a, l), (1.6, 2.9, 2.9, 2.3, 0.3), r, bow=bow, cut=None if far else (0.66, 0.1))


def echoheron(x=34.0, body=(0.0, -36.0), tilt=0.0, neck=((8, -7), (-7, -17), (5, -29)), head=8.0, feet=((-3.0, 0.0), (4.0, 0.0)), wing=(208, -9, 25), fwing=None,
              ring=0.0, eye="open", hot=0.0, puff=1.0, under=False, crest=0.0, nw=(3.0, 1.9), tag="echoheron", extra=None):
    """neck: two guides and the head, all from the foot of the neck; head: where the fork points (90 = down);
    wing: (direction, spread, length); under: the head lies beneath the wing."""
    p = C(80, 80)
    fl = 79.0
    bx, by = x + body[0], fl + body[1]
    q = local((bx, by), tilt, puff, puff)
    if fwing:
        _plume(p, q((3, -3))[0], *fwing, far=True)
    hips = q((-1.5, 5), (1.5, 5))
    for i in (1, 0):                                      # two stilts, the knee bent backwards as birds have it
        r = FAR if i else BLUE
        ft = (x + feet[i][0], fl + feet[i][1])
        kn = ik(hips[i], (ft[0], ft[1] - 1), 16.5, 16.5, 1)
        p.limb(hips[i], kn, 2.0, 1.2, r)
        p.limb(kn, (ft[0], ft[1] - 1.4), 1.2, 1.0, r)
        p.ball(kn[0], kn[1], 1.8, 1.8, r if i else QUARTZ)
        up = feet[i][1] < -2
        t = p.poly([(ft[0] - 3, ft[1]), (ft[0] - 0.5, ft[1] - 2.6), (ft[0] + 1.5, ft[1] - 2.4), (ft[0] + 5.6, ft[1])]) if not up else \
            p.poly([(ft[0] - 1.6, ft[1] - 2), (ft[0] + 1.4, ft[1] - 2.4), (ft[0] + 3.4, ft[1] + 2.6), (ft[0] - 0.4, ft[1] + 1.4)])
        p.form(t, r, 0.05)
    # tail, body
    for a, l in ((190, 17), (202, 15)):
        p.shard(q((-6, 0))[0], pol(q((-6, 0))[0], a - tilt, l * puff), (2.4, 2.6, 2.0, 0.3), QUARTZ if l > 16 else BLUE)
    a = q((8, -7))[0]
    c = [(a[0] + u, a[1] + v) for u, v in neck]
    pts = K.spline([a, *c], closed=False, steps=6)
    hd = pts[-1]

    def neck_head():
        n = len(pts) - 1
        al = p.path(pts, *nw, BLUE)
        for k in (0.34, 0.62, 0.86):                            # cut rings of pale quartz on the neck
            g = pts[round(n * k)]
            p.put(p.ell(g[0], g[1], 1.7, 1.7) & al, QUARTZ[5])
        for k, l in ((0, 13), (1, 10)):
            p.shard(hd, pol(hd, 172 + 22 * k - head * 0.6 + crest, l), (0.9, 1.6, 1.2, 0.3), QUARTZ if k == 0 else BLUE, bow=1.0)
        h = local(hd, head)
        m = p.poly(h((-4.4, -1.6), (-1.4, -3.8), (3.0, -2.8), (5.2, 0), (3.4, 2.6), (-2.4, 3.2)))
        p.ring(m, BLUE[1])
        p.put(m, BLUE[4])
        p.put(m & p.poly(h((-6, -6), (6, -6), (6, -1.0), (-2, -0.6), (-6, 0))), BLUE[5])
        _fork(p, *h((5.0, 0.2))[0], head, ring=ring)
        e = h((1.0, -0.4))[0]
        if eye == "x":
            p.put(p.rect(e[0] - 1, e[1], e[0] + 1, e[1]), INK)
        else:
            e = (math.floor(e[0]), math.floor(e[1]))
            p.put(p.rect(e[0] - 1, e[1] - 1, e[0] + 2, e[1] - 1) & m, BLUE[1])
            p.eye(e[0], e[1], min(hot, 0.9), 2, 2 if hot >= 1 else 1, shut=eye == "shut")
            if hot >= 1:
                p.put(p.rect(e[0] + 1, e[1], e[0] + 1, e[1] + 1), E_W)

    if under:
        neck_head()
    m = p.poly(q((-13, 1), (-8, -6), (0, -9), (8, -9.5), (12, -5), (11, 2), (4, 8), (-5, 7)))
    p.ring(m, BLUE[1])
    p.put(m, BLUE[3])
    p.put(m & p.poly(q((-14, 0), (-8, -7), (0, -10), (4, -11), (2, -1), (-6, 0))), BLUE[4])
    p.put(m & p.poly(q((3, -11), (13, -11), (14, 0), (7, -1))), BLUE[5])
    p.put(m & p.poly(q((7, -1), (14, -2), (12, 3), (4, 9), (3, 3))), BLUE[4])
    p.put(m & p.poly(q((-14, 1), (-5, 3), (4, 9), (-6, 9))), BLUE[2])
    p.put(m & p.line(*q((2, -1), (6, -1))), BLUE[6])
    if not under:
        neck_head()
    _plume(p, q((1, -4))[0], *wing)
    if extra:
        extra(p)
    return p.done(True, tag)


def echoheron_frames():
    B = keyed(echoheron)
    s4 = BEAT
    asleep = dict(under=True, head=150, eye="shut", feet=((1, 0), (3, -18)), wing=(196, -10, 22), nw=(3.2, 2.4), crest=60)
    rest = [B(body=(0, -35 + s4[f] * 0.5), puff=1.12, neck=((6, -8), (0, -14 + s4[f] * 0.5), (-7, -8 + s4[f] * 0.4)), **asleep) for f in range(4)]
    idle = [B(body=(0, -36 + s4[f] * 0.5), neck=((8, -7), (-6 - s4[f] * 0.5, -17), (4, -28 + (0, 0, 0.7, 0.7)[f])), head=10 + s4[f], wing=(208 + s4[f] * 2, -9, 25), crest=s4[f] * 4) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        ft = [(K.cos(a + d) * 10, -max(0.0, K.sin(a + d)) * 11) for d in (0, math.pi)]
        n = K.cos(2 * a) * 2
        walk.append(B(body=(0, -36 + abs(K.cos(a)) * 1.6), feet=ft, neck=((8 + n * 0.4, -7), (-5 + n, -17), (5 + n, -28)), head=8, wing=(204 + 3 * K.sin(a), -9, 25), crest=6 * K.sin(a)))
    # the neck draws back into a coil over the back, the fork held level like a spear
    aw = [B(body=(-1, -36), neck=((4, -9), (-10, -15), (-2, -22)), head=4, hot=0.4, feet=((-4, 0), (6, -3))),
          B(body=(-3, -34), tilt=-8, neck=((1, -9), (-16, -11), (-9, -16)), head=2, hot=0.6, feet=((-5, 0), (8, -8)), wing=(190, -12, 25), crest=-20),
          B(body=(-4, -33), tilt=-14, neck=((-1, -10), (-21, -9), (-13, -11)), head=2, hot=1.0, feet=((-6, 0), (9, -11)), wing=(176, -14, 26), crest=-30)]
    at = [B(x=33, body=(3, -29), tilt=26, neck=((4, 2), (5, 11), (7, 15)), head=2, hot=1.0, feet=((-10, 0), (13, 0)), wing=(158, 12, 26), fwing=(140, 12, 23), crest=6),
          B(x=33, body=(3, -28), tilt=28, neck=((4, 2), (5, 11), (7, 15)), head=0, hot=0.6, feet=((-10, 0), (13, 0)), wing=(168, 10, 25), fwing=(154, 10, 22), ring=0.7, crest=-4),
          B(x=33, body=(1, -32), tilt=16, neck=((6, -2), (6, 2), (8, 6)), head=10, hot=0.3, feet=((-8, 0), (11, 0)), wing=(194, -6, 25))]
    # tall on one leg, wings thrown up, the other foot lifted to stamp
    bw = [B(body=(0, -37), neck=((6, -9), (-4, -18), (2, -26)), head=24, hot=0.4, feet=((-2, 0), (8, -10)), wing=(150, 14, 24), fwing=(60, 14, 20)),
          B(body=(-1, -38), tilt=-6, neck=((5, -8), (-4, -15), (3, -19)), head=44, hot=0.6, feet=((-2, 0), (10, -18)), wing=(128, 18, 28), fwing=(62, 14, 26)),
          B(body=(-2, -38), tilt=-10, neck=((6, -7), (0, -13), (6, -14)), head=62, hot=1.0, feet=((-2, 0), (12, -23)), wing=(112, 20, 31), fwing=(66, 12, 30))]
    splash = lambda k: lambda p: p.chips(46, 78, 7, 24, 14 - 5 * k, FROST, k, 1.5)   # noqa: E731
    bt = [B(body=(1, -30), tilt=8, neck=((6, -4), (3, -12), (9, -14)), head=34, hot=1.0, feet=((-9, 0), (13, 0)), wing=(222, 14, 28), fwing=(-26, -14, 24), extra=splash(0)),
          B(body=(1, -29), tilt=8, neck=((6, -4), (3, -12), (9, -13)), head=36, hot=0.6, feet=((-9, 0), (13, 0)), wing=(232, 12, 27), fwing=(-38, -12, 22), extra=splash(1)),
          B(body=(0, -33), neck=((7, -6), (-2, -15), (6, -21)), head=20, hot=0.3, feet=((-6, 0), (9, 0)), wing=(216, -6, 25))]
    # the fork goes straight up and rings
    up = lambda k, **w: B(x=33, body=(-1, -30 + k), tilt=-14, neck=((6, -6), (0, -12), (2, -15)), head=-62, feet=((-9, 0), (9, 0)), crest=-12, **w)   # noqa: E731
    cw = [B(body=(0, -36), neck=((6, -8), (-4, -13), (2, -16)), head=-28, hot=0.4, feet=((-5, 0), (5, 0)), wing=(196, 8, 24)),
          up(0, hot=0.6, wing=(180, 14, 25), fwing=(6, -12, 22), ring=0.2),
          up(1, hot=1.0, wing=(168, 18, 27), fwing=(14, -16, 26), ring=0.5)]
    ct = [up(2, hot=1.0, wing=(190, 16, 27), fwing=(-8, -14, 26), ring=1.0), up(1, hot=1.0, wing=(180, 17, 27), fwing=(2, -15, 26), ring=0.7),
          up(2, hot=1.0, wing=(190, 16, 27), fwing=(-8, -14, 26), ring=1.0), up(1, hot=0.6, wing=(200, 10, 26), fwing=(-16, -10, 24), ring=0.3)]
    tired = [B(x=33, body=(-1, -27 + s4[f] * 0.5), tilt=10, neck=((8, -5), (15, 0), (15, 9 + s4[f] * 0.6)), head=52, eye="shut", feet=((-10, 0), (9, 0)), wing=(240 + s4[f] * 2, 14, 26), fwing=(-60, -14, 20), crest=20) for f in range(4)]
    hurt = [B(body=(-2, -36), tilt=-16, neck=((2, -8), (-6, -14), (-12, -14)), head=-32, eye="x", feet=((-4, 0), (9, -5)), wing=(160, 14, 24), fwing=(30, 14, 20), crest=30),
            B(body=(-1, -36), tilt=-8, neck=((5, -8), (-7, -15), (-4, -21)), head=-10, eye="x", feet=((-4, 0), (6, 0)), wing=(184, 8, 24), crest=14)]
    d0 = B(body=(-2, -37), tilt=-18, neck=((1, -7), (-7, -12), (-14, -11)), head=-44, hot=1.0, feet=((-3, 0), (10, -10)), wing=(150, 18, 26), fwing=(40, 14, 22), ring=0.5, crest=30)
    # it strikes its own fork into the floor, and the note breaks it
    def struck(r, *cracks):
        def ex(p):
            for c in cracks:
                p.crackle(*c)
            _ringing(p, r)
        return B(x=33, body=(-3, -32), tilt=8, neck=((8, -7), (18, -10), (25, -3)), head=83, hot=1.0, eye="open" if r < 20 else "x", feet=((-10, 0), (5, 0)), wing=(200, 14, 26), fwing=(150, 10, 18), ring=1.0, crest=24, extra=ex)
    c1, c2, c3 = ((56, 49), (50, 43), (45, 46), (40, 41)), ((40, 41), (34, 47), (30, 44), (25, 50)), ((34, 47), (36, 54), (33, 62))
    death = told(B, d0, 0.48, struck(8), struck(18, c1), struck(30, c1, c2), struck(44, c1, c2, c3), *(_heron_broken(k) for k in range(4)), _heron_broken(3, 12), _heron_broken(3, 24), _heron_broken(3))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", at), ("b_windup", bw), ("b", bt), ("c_windup", cw), ("c", ct),
            ("tired", tired), ("hurt", hurt), ("death", death)], 34, dict(neck=((3, -8), (-3, -17), (0, -29)), head=70, tilt=-6.0, feet=((-2.0, 0.0), (2.0, 2.0)), wing=(232, -9, 20)),
                   (dict(neck=((7, -7), (0, -14), (-7, -8)), head=150, tilt=4.0, crest=10),
                    dict(neck=((7, -6), (0, -13), (-9, -5)), head=162, tilt=6.0, crest=14, eye="shut"),
                    dict(neck=((8, -8), (-5, -17), (6, -28)), head=-18, ring=0.5, crest=-10),
                    dict(neck=((8, -8), (-6, -17), (6, -27)), head=-4, ring=0.9, crest=-4, eye="shut")))


def _toss(a, b, t, up):
    """Where a piece is that flies from a to b."""
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t ** 1.6 - up * K.sin(math.pi * t))


def _ringing(p, r):
    """Its last note, going out from the fork in the floor."""
    if r:
        for k, a in enumerate((G_W, G_C, G_M)):
            p.sound(59, 74, r - 5 * k, 20, 160, a if r < 40 else (G_C, G_M, G_D)[k])


def _heron_broken(k, echo=0.0):
    """The bird in pieces about the fork that broke it: legs, three lumps of body, neck, feathers; echo: what the fork still gives."""
    t = (0.25, 0.58, 0.86, 1.0)[k]
    p = C(80, 80)
    turn = lambda a, b: a + (b - a) * t   # noqa: E731
    for a, b, a0, a1, ln in (((24, 66), (17, 77), 60, 172, 17), ((41, 66), (50, 77), 120, 8, 17), ((22, 60), (30, 77), 250, 358, 14)):
        o = _toss(a, b, t, 3)
        e = pol(o, turn(a0, a1), ln)
        p.limb(o, e, 1.4, 1.0, FAR)
        p.ball(o[0], o[1], 1.8, 1.8, QUARTZ)
    for a, b, a0, a1, ln, r in (((20, 56), (14, 75), 200, 170, 24, QUARTZ), ((22, 62), (25, 74), 230, 192, 21, BLUE), ((18, 50), (57, 75), 150, 22, 20, QUARTZ)):
        o = _toss(a, b, t, 6)
        p.shard(o, pol(o, turn(a0, a1), ln * 0.9), (1.6, 2.9, 2.6, 0.3), r)
    for (ax, ay), b, s, tn, seed in (((26, 56), (25, 72), 7.0, -50, 0), ((40, 54), (43, 71), 7.6, 40, 1), ((33, 60), (34, 69), 6.0, 90, 2)):
        o = _toss((ax, ay), b, t, 5)
        q = local(o, tn * t)
        m = p.poly(q((-s, 1), (-s * 0.5, -s * 0.7), (s * 0.5, -s * 0.8), (s, -s * 0.1), (s * 0.4, s * 0.75), (-s * 0.6, s * 0.7)))
        p.ring(m, INK)
        p.put(m, BLUE[3])
        U, V = p.xf(o[0], o[1], 0)
        p.put(m & (V > s * 0.15 - U * 0.2), BLUE[4])
        p.put(m & (V > 0) & (U > s * 0.25), BLUE[5])
        p.put(m & (V < -s * 0.4), BLUE[2])
    o = _toss((52, 56), (60, 76), t, 8)
    p.path([pol(o, turn(120, 172), 13), pol(o, turn(130, 160), 7), o], 2.4, 1.8, BLUE)
    _fork(p, 59, 54, 84 + (0, 2, 3, 4)[k], ln=23, ring=(1.0, 0.7, 0.4, 0)[k])
    _ringing(p, echo)
    if k == 0:
        p.chips(34, 58, 8, 28, 26, BLUE, 5)
    return p.done(True, f"echoheron.death.{k}")


# --- Clutchstone (80x64, anchor 40, box 46x38) --------------------------------------------------
_SEAM = ((-1, -21), (-3, -15), (2, -10), (-2, -4), (2, 2), (-1, 8), (0, 13))
_BACK = ((-10, 14), (-19, 10), (-23, 1), (-22, -9), (-15, -17), (-7, -21))
_FRONT = ((7, -21), (15, -18), (21, -10), (23, 0), (19, 9), (11, 14))


def _half(p, q, side, shut=False, glow=0.0):
    """One half of the shell: plain rock, a pale band of agate along the break, crystal teeth in it."""
    seam = _SEAM if side > 0 else tuple((x - 0.5, y) for x, y in _SEAM)
    for i in range(0 if shut else 5):                           # teeth, rooted behind the band
        (x0, y0), (x1, y1) = seam[i], seam[i + 1]
        o, e = q((( x0 + x1) / 2 + side * 3, (y0 + y1) / 2), ((x0 + x1) / 2 - side * (6.5 - (i % 2) * 2.5), (y0 + y1) / 2 - 1.5))
        p.shard(o, e, (2.6, 2.4, 1.4, 0.3), ROSE if (i + (side > 0)) % 2 else FROST, bias=0.12 * (glow > 0))
        if glow >= 1:
            p.dot(e[0], e[1], R_C if (i + (side > 0)) % 2 else G_C)
    m = p.poly(q(*(seam + tuple(reversed(_FRONT)) if side > 0 else seam + _BACK)))
    p.form(m, GREY, -0.02, radius=11, cuts=(0.22, 0.44, 0.72, 0.93))
    ins = p.poly(q(*[(x, y) for x, y in seam], *[(x + side * 2.6, y) for x, y in reversed(seam)])) & m
    p.put(ins, GREY[2] if shut else QUARTZ[4 if side > 0 else 3])
    ins2 = p.poly(q(*[(x + side * 2.4, y) for x, y in seam], *[(x + side * 3.6, y) for x, y in reversed(seam)])) & m
    p.put(ins2, GREY[3 if shut else 1])
    # one slab edge each, off centre, the rest quiet
    for ln in ((((8, -12), (14, -8), (20, -9)), ((14, -8), (13, -1))) if side > 0 else (((-22, -5), (-15, -7), (-11, -3)), ((-11, -3), (-13, 5)))):
        for u, v in zip(ln, ln[1:]):
            p.put(p.line(*q(u, v)) & m, GREY[2])
    return m


def _heart(p, x, y, r, hot, f=0):
    """The heart of the geode: a cut gem that burns."""
    q = local((x, y))
    b = 1 + 0.05 * f
    m = p.poly(q((-r * b, -r * 0.2), (-r * 0.45, -r * b), (r * 0.5, -r * b), (r * b, -r * 0.15), (r * 0.3, r), (-r * 0.4, r * 0.95)))
    p.ring(m, E_D)
    p.put(m, E_M)
    p.put(m & p.poly(q((-r * 0.4, -r * 1.3), (r * 1.3, -r * 1.3), (r * 1.2, 0), (0.1 * r, r * 0.3))), E_C)
    p.put(m & p.poly(q((-r * 0.35, -r * 0.55), (r * 0.35, -r * 0.6), (r * 0.55, 0), (0, r * 0.5), (-r * 0.5, 0))), E_W if hot >= 1 else E_C)
    p.put(m & p.poly(q((-r * 1.3, 0), (-r * 0.4, r * 0.2), (0, r * 1.2), (-r, r * 1.2))), R_M)


def _fist(p, x, y, far=False, deg=0.0, s=1.0):
    """A knuckle of rock, wider than the arm; (x, y) is the middle of its sole."""
    q = local((x, y), deg, s, s)
    m = p.form(p.poly(q((-6.5, 0), (-7.5, -5), (-5, -10), (3, -11), (7, -8), (8, -3), (6.5, 0))), GREY, -0.3 if far else 0.04, radius=5)
    for u in (-2.0, 2.6):
        p.put(p.line(*q((u, -5), (u + 0.3, -1))) & m, GREY[1 if far else 2])
    return m


def clutchstone(x=40.0, cy=-21.0, tilt=0.0, open_=0.0, arms=((17.0, 0.0), (27.0, 0.0)), legs=((-16.0, 0.0), (-7.0, 0.0)), head=(20.0, 1.0, 0.0), hot=0.0, eye="open",
                heart=0.0, glow=0.0, turn=(0.0, 0.0), f=0, limbs=True, shut=False, spikes=1.0, tag="clutchstone", extra=None):
    """arms, legs: where the near and the far one stand (from x, off the floor); open_: how far the halves have
    fallen apart (1 = flat); turn: the near and the far fist turned; head: from the middle of the shell, its turn."""
    p = C(80, 64)
    fl = 63.0
    q = local((x, fl + cy), tilt)
    if limbs:
        a = q((11, -5))[0]
        h = (x + arms[1][0], fl + arms[1][1])
        p.limb(a, (h[0], h[1] - 7), 5.0, 4.2, dim(GREY))
        _fist(p, h[0], h[1], True, turn[1], 0.9)
        for i in (1, 0):
            g = (x + legs[i][0], fl + legs[i][1])
            p.limb(q((-13 + 5 * i, 7))[0], (g[0], g[1] - 3), 5.0, 4.6, dim(GREY) if i else GREY)
            p.form(p.poly([(g[0] - 5.5, g[1]), (g[0] - 5, g[1] - 4), (g[0] + 3, g[1] - 5), (g[0] + 6.5, g[1])]), GREY, -0.25 if i else 0.0, radius=4)
    if open_ > 0.02 or glow > 0:                                # the hollow between the halves
        w = 5 + 14 * open_
        m = p.poly(q((-w, 13), (-w * 0.9, -12 + 12 * open_), (0, -17 + 12 * open_), (w * 0.9, -12 + 12 * open_), (w, 13)))
        p.ring(m, INK)
        p.put(m, ROSE[2])
    if heart > 0:
        c = q((0, 0 + 2 * open_))[0]
        for u, l, k in ((-13, 17, 0), (13, 16, 1), (-8, 21, 1), (8, 22, 0)):
            b = q((u * 0.75, 12))[0]
            p.shard(b, (b[0] + u * 0.55, b[1] - l), (2.6, 3.2, 2.4, 0.3), ROSE if k else FROST, bias=0.1, cut=(0.5, 0.12))
        _heart(p, c[0], c[1], 9.5 * heart, hot, f)
    if not shut and open_ < 0.5:                                # the longest teeth stand out of its back
        for u, l, r in ((-7, 9, FROST), (5, 8, FROST), (-1.5, 13, ROSE)):
            b = q((u * 0.8, -15), (u * (1.5 + 3 * open_), -20 - l * spikes))
            p.shard(b[0], b[1], (2.4, 2.8, 2.2, 0.3), r, cut=(0.6, 0.12))
    for side in (-1, 1):
        o = q((side * 13, 12))[0]
        a = tilt + side * open_ * 82
        g = local(o, a)
        _half(p, lambda *pts: g(*[(u - side * 13, v - 12) for u, v in pts]), side, shut, max(glow, heart))   # noqa: B023
    if limbs:
        c = q((head[0], head[1]))[0]
        h = local(c, tilt * 0.5 + head[2])
        m = p.form(p.poly(h((-8, -5), (-2, -8), (5, -7.5), (9, -3), (9, 3), (5, 7), (-5, 7), (-8, 3))), GREY, 0.03, radius=5)
        p.put(p.poly(h((-0.5, -2.6), (9.5, -2.6), (9, 1.4), (0.5, 1.0))) & m, INK)      # deep under its brow
        p.put(p.line(*h((1, 4.4), (7.4, 4.0))) & m, GREY[1])
        for u in (2.0, 6.2):
            e = h((u, -0.8))[0]
            if eye == "x":
                p.put(p.rect(e[0], e[1], e[0] + 1, e[1]), GREY[4])
            else:
                p.eye(e[0], e[1] - (1 if hot >= 1 else 0), min(hot, 0.9), 2, 2 if hot >= 1 else 1, shut=eye == "shut")
                if hot >= 1:
                    p.dot(e[0] + 1, e[1] - 1, E_W)
        a = q((8, -4))[0]
        g = (x + arms[0][0], fl + arms[0][1])
        p.limb(a, local(g, turn[0])((0, -7))[0], 5.8, 5.0, GREY)
        _fist(p, g[0], g[1], False, turn[0], 1.12)
    if extra:
        extra(p)
    return p.done(True, tag)


def _dust(p, x, n=3, d=-1, s=2.4):
    for k in range(n):
        m = p.ell(x + d * k * 4.5, 61.5 - k % 2 * 1.5, s - k * 0.5, s - 0.3 - k * 0.4) & p.rect(2, 2, p.w - 3, p.h - 2)
        p.under(m, GREY[4 if k % 2 else 5])


def clutchstone_frames():
    B = keyed(clutchstone)
    s4 = BEAT

    def glint(k):
        def draw(p):
            if k:
                p.put(p.px(40, 36) | p.px(40, 37), R_M if k == 1 else R_C)
        return draw
    rest = [B(cy=-14.0 - (0, 0, 0.5, 0.5)[f], limbs=False, shut=True, extra=glint((0, 1, 2, 1)[f])) for f in range(4)]
    idle = [B(cy=-21 + s4[f] * 0.5, head=(20, 1 + (0, 0, 0.6, 0.6)[f], 0)) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        st = lambda d, u, w, h: (u + K.cos(a + d) * w, -max(0.0, K.sin(a + d)) * h)   # noqa: B023, E731
        walk.append(B(cy=-21 + abs(K.sin(a)) * 1.0, tilt=2.5 * K.sin(a), arms=(st(0, 16, 6, 5), st(math.pi, 24, 6, 5)), legs=(st(math.pi, -14, 4, 3), st(0, -7, 4, 3)), head=(20, 1.5, 0)))
    aw = [B(x=37, cy=-20, tilt=6, arms=((12, 0), (25, 0)), head=(20, 4, 6), hot=0.4),
          B(x=33, cy=-21, tilt=16, arms=((3, -5), (29, 0)), turn=(24, 0), legs=((-14, 0), (-4, 0)), head=(21, 4, 10), hot=0.6),
          B(x=31, cy=-23, tilt=27, arms=((-10, -3), (32, 0)), turn=(48, 0), legs=((-16, 0), (-2, 0)), head=(20, 3, 12), hot=1.0, extra=lambda p: _dust(p, 11, 3))]
    at = [B(x=39, cy=-22, tilt=10, arms=((25, -5), (30, -3)), turn=(-30, -30), legs=((-23, -2), (-17, 0)), head=(22, 2, 0), hot=1.0, extra=lambda p: _dust(p, 9, 2)),
          B(x=39, cy=-20, tilt=14, arms=((8, 0), (15, -2)), turn=(24, 24), legs=((-6, -5), (0, -4)), head=(22, 4, 0), hot=1.0),
          B(x=39, cy=-23, tilt=6, arms=((20, -8), (12, 0)), turn=(-10, 20), legs=((-20, 0), (-10, -4)), head=(22, 2, 0), hot=0.6, extra=lambda p: _dust(p, 12, 2))]
    # it squats and the crack along its back gapes at the roof
    low = dict(arms=((20, 0), (29, 0)), legs=((-19, 0), (-10, 0)))
    bw = [B(cy=-19, tilt=-4, open_=0.05, glow=0.5, head=(20, 4, 8), hot=0.4, **low), B(cy=-17, tilt=-6, open_=0.2, glow=0.6, heart=0.6, spikes=1.3, head=(20, 6, 12), hot=0.6, **low),
          B(cy=-17, tilt=-7, open_=0.42, glow=1.0, heart=0.8, spikes=1.6, head=(20, 7, 14), hot=1.0, **low)]

    def spit(k):
        def draw(p):
            for u, v, s, r in (((-9, 48, 3, ROSE), (2, 53, 3.4, FROST), (13, 47, 3, ROSE)) if k == 0 else ((-16, 56, 2.4, FROST), (18, 57, 2.4, FROST))):
                p.shard((38 + u * 0.8, 63 - v + s * 1.6), (38 + u, 63 - v - s * 1.2), (0.6, s * 0.7, 0.3), r)
        return draw
    bt = [B(cy=-22, tilt=-3, open_=0.3, glow=1.0, heart=0.7, spikes=0.3, head=(20, 3, 0), hot=1.0, extra=spit(0)), B(cy=-20, tilt=-3, open_=0.2, glow=1.0, heart=0.6, spikes=0.3, head=(20, 4, 4), hot=0.6, extra=spit(1), **low),
          B(cy=-20, open_=0.05, glow=0.5, head=(20, 2, 0), hot=0.3)]
    cw = [B(x=37, cy=-23, tilt=-10, arms=((17, -8), (24, -8)), head=(20, 1, 0), hot=0.4),
          B(x=34, cy=-25, tilt=-24, arms=((29, -36), (34, -31)), turn=(-120, -110), legs=((-12, 0), (-2, 0)), head=(19, 3, 10), hot=0.6),
          B(x=33, cy=-25, tilt=-34, arms=((8, -58), (25, -55)), turn=(-184, -165), legs=((-12, 0), (1, 0)), head=(19, 5, 22), hot=1.0)]

    def slam(k):
        def draw(p):
            for d in (-1, 1):
                for i, (u, l, w) in enumerate(((22, 9, 2.4), (28, 14, 3.0), (34, 10, 2.4))):
                    l = l * (1.0, 0.75, 0.3)[k]
                    c = 40 + d * u
                    p.shard((c, 64), (c + d * 3.5, 63 - l), (w, w, 0.3), (ROSE, FROST, ROSE)[i])
        return draw
    ct = [B(x=38, cy=-18, tilt=8, arms=((19, 0), (24, 0)), legs=((-17, 0), (-9, 0)), head=(21, 5, 6), hot=1.0, extra=slam(0)),
          B(x=38, cy=-17, tilt=9, arms=((19, 0), (24, 0)), legs=((-17, 0), (-9, 0)), head=(21, 6, 8), hot=0.8, extra=slam(1)),
          B(x=38, cy=-17, tilt=8, arms=((19, 0), (24, 0)), legs=((-17, 0), (-9, 0)), head=(21, 6, 10), hot=0.4, extra=slam(2)),
          B(x=39, cy=-18, tilt=4, arms=((17, 0), (23, 0)), legs=((-16, 0), (-8, 0)), head=(20, 5, 8), hot=0.3)]
    tired = [B(cy=-15 + s4[f] * 0.5, tilt=5, open_=0.2, glow=0.6, heart=0.5, arms=((24, 0), (31, 0)), turn=(-14, -10), legs=((-22, 0), (-14, 0)), head=(20, 8 + s4[f] * 0.4, 16), eye="shut") for f in range(4)]
    bare = [B(cy=-20, open_=0.62, heart=1.1, hot=1.0 if f in (1, 2) else 0.8, glow=1.0, f=s4[f], limbs=False, extra=_bare_limbs(s4[f])) for f in range(4)]
    hurt = [B(x=37, cy=-22, tilt=-12, arms=((14, -5), (22, -3)), head=(19, -1, -14), eye="x", open_=0.04, glow=0.4), B(x=38, cy=-21, tilt=-6, arms=((13, 0), (21, 0)), head=(20, 0, -8), eye="x")]
    d0 = B(x=37, cy=-22, tilt=-14, open_=0.16, heart=0.6, hot=1.0, glow=1.0, arms=((15, -8), (23, -5)), head=(19, -1, -18), eye="x")
    # it draws in its limbs and shuts: a plain stone. Then the stone opens, and there is what it held on to
    stone = dict(x=40, cy=-15, limbs=False, spikes=0.0)

    def seam(n):
        q = local((40, 48))
        return lambda p: [p.put(p.line(*q(a, b)) | R.shift(p.line(*q(a, b)), 1, 0), E_C if n > 3 else E_M) for a, b in list(zip(_SEAM, _SEAM[1:]))[::-1][:n]]
    death = told(B, d0, 0.5, B(**{**stone, "cy": -18}, tilt=6, shut=True), B(**stone, tilt=-3, shut=True), B(**stone, shut=True), B(**stone, shut=True, extra=seam(3)), B(**stone, shut=True, extra=seam(6)),
                 B(**stone, open_=0.28, heart=0.85, hot=1.0, glow=1.0), *(_geode_broken(k) for k in range(4)))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", at), ("b_windup", bw), ("b", bt), ("c_windup", cw), ("c", ct),
            ("tired", tired), ("bare", bare), ("hurt", hurt), ("death", death)], 40, dict(head=(4.0, 3.0, 0.0), arms=((10.0, 0.0), (17.0, 0.0)), legs=((-11.0, 0.0), (-4.0, 0.0)), cy=-22.0),
                   (dict(head=(22, 7, 14), tilt=5.0, cy=-20.0),
                    dict(head=(23, 9, 20), tilt=7.0, cy=-19.4, glow=0.4),
                    dict(head=(18, -1, -12), tilt=-5.0, cy=-22.0, arms=((17.0, -5.0), (27.0, 0.0)), turn=(-30.0, 0.0)),
                    dict(head=(20, 2, 4), cy=-19.0, open_=0.06, glow=0.3)), whole=())


def _bare_limbs(s):
    """What still shows of it with the shell fallen open: a stunned head and two limp fists before the heart."""
    def draw(p):
        _fist(p, 25, 63, False, -8, 0.8)
        _fist(p, 57, 63, False, 8, 0.8)
        h = local((41, 56 + s * 0.5), 6)
        m = p.form(p.poly(h((-9, -3), (-5, -7), (5, -7.5), (9, -3), (9, 3), (6, 6.5), (-6, 6.5), (-9, 3))), GREY, 0.03, radius=5)
        p.put(p.poly(h((-6.5, -2.4), (7, -2.6), (6.6, 1.2), (-6, 1.2))) & m, INK)
        p.put(p.line(*h((-3, 4.2), (4, 4.0))) & m, GREY[1])
        for u in (-4.0, 2.4):
            e = h((u, 0))[0]
            p.put(p.rect(e[0], e[1], e[0] + 1, e[1]), E_D)
    return draw


def _geode_broken(k):
    """Halves, fists and head part; the heart cracks, goes out and is one more stone in the heap."""
    t = (0.2, 0.55, 0.88, 1.0)[k]
    p = C(80, 64)
    turn = lambda a, b: a + (b - a) * t   # noqa: E731
    for i, side in enumerate((-1, 1)):
        o = _toss((40 + side * 10, 44), (40 + side * 20, 58), t, 4)
        g = local(o, side * turn(44, 104), 1 - 0.14 * t, 1 - 0.14 * t)
        _half(p, lambda *pts: g(*[(u - side * 13, v) for u, v in pts]), side, False, 0 if k else 1.0)   # noqa: B023
    for a, b, r, l in (((33, 40), (30, 61), ROSE, 14), ((47, 40), (52, 61), FROST, 15), ((40, 36), (43, 60), ROSE, 12)):
        o = _toss(a, b, t, 8)
        p.shard(o, pol(o, turn(90, 90 + (b[0] - a[0]) * 9), l), (2.4, 3.0, 2.2, 0.3), r)
    if k < 2:
        c = _toss((40, 44), (40, 54), t, 6)
        _heart(p, c[0], c[1], 8 - k * 1.5, 1.0 if k == 0 else 0.5)
        p.crackle((c[0] - 4, c[1] - 5), (c[0], c[1]), (c[0] - 1, c[1] + 6), col=E_D)
    else:
        q = local((38, 58))
        for d, (u, tone) in enumerate(((-4, 3), (4, 4))):
            m = p.poly(q((u - 5, 4.6), (u - 4, -1.5 - d), (u + 1, -4), (u + 4.5, 0), (u + 4, 4.6)))
            p.ring(m, INK)
            p.put(m, ROSE[tone])
            p.put(m & p.poly(q((u, -6), (u + 6, -6), (u + 6, 1), (u + 1, 0))), ROSE[tone + 1])
    for a, b, tn in (((22, 60), (13, 63), -50), ((62, 58), (70, 63), 60)):
        o = _toss(a, b, t, 5)
        _fist(p, o[0], o[1], False, tn * (1 - t), 0.78)
    if k == 0:
        p.chips(40, 40, 9, 30, 28, GREY, 4)
    if k in (1, 2):
        p.mote(40, (30, 18)[k - 1])
    return p.done(True, f"clutchstone.death.{k}")


# --- The Snuffer (80x80, anchor 36, box 22x56) --------------------------------------------------
_BELL = ((0.0, 1.6), (2.0, 2.4), (3.0, 1.8), (6.0, 3.4), (11.0, 6.0), (15.0, 8.0), (18.0, 10.6), (20.0, 11.0))


def _cone(p, x, y, deg, hot=0.0, eye="open", s=1.0, gape=3.2):
    """The brass bell-cone, its knob at (x, y), its mouth turned to `deg` (90 = down). Two eyes look out of it."""
    U, V = p.xf(x, y, deg)
    U, V = U / s, V / s
    w = np.interp(U, [a for a, _ in _BELL], [b for _, b in _BELL])
    m = (U >= 0) & (U <= 20) & (np.abs(V) <= w)
    side = 1 if K.cos(math.radians(deg)) * -0.80 - K.sin(math.radians(deg)) * -0.34 < 0 else -1
    t = 0.50 + 0.46 * side * V / np.maximum(w, 1)
    t = np.where((U > 14.5) & (U < 16), t - 0.3, np.where(U >= 18, t + 0.14, t))
    p.tone(m, BRASS, t)
    dx, dy = K.cos(math.radians(deg)), K.sin(math.radians(deg))
    c = (x + dx * 20 * s, y + dy * 20 * s)
    X, Y = R.grid(p.w, p.h)
    u, v = (X - c[0]) * dx + (Y - c[1]) * dy, -(X - c[0]) * dy + (Y - c[1]) * dx
    lip = (u / (gape * s)) ** 2 + (v / (11 * s)) ** 2 <= 1
    p.ring(lip, BRASS[1])
    p.put(lip, BRASS[3])
    p.put(lip & (((u + 0.2) / ((gape - 1) * s)) ** 2 + (v / (9.6 * s)) ** 2 <= 1), DARK[1])
    if eye == "none":
        return c
    for k in (-3.6, 1.6):
        e = (c[0] - dx * 0.6 - dy * k * -1 * 1, c[1] - dy * 0.6 + dx * k)
        if abs(dy) > 0.5:
            e = (c[0] + k + 1.6 * dx, c[1] - 0.8)
        if eye == "x":
            p.put(p.rect(e[0], e[1], e[0] + 1, e[1]), E_D)
        else:
            p.eye(e[0], e[1] - 1, hot, 2, 2, shut=eye == "shut")
    return c


def _trimmer(p, h, ang, ln=27.0, back=8.0):
    """The hooked wick-trimmer: a long iron rod with a beak of a blade, held at h, pointing along ang (90 = up)."""
    a, b = pol(h, ang + 180, back), pol(h, ang, ln)
    p.limb(a, b, 1.2, 1.0, GREY)
    c = pol(h, ang, ln - 1)
    m = p.poly([pol(c, ang + 90, 2.4), pol(c, ang + 40, 5.0), pol(c, ang - 10, 6.6), pol(c, ang - 60, 8.0), pol(c, ang - 96, 11.0),
                pol(c, ang - 78, 5.6), pol(c, ang - 60, 2.8), pol(c, ang - 120, 2.0)])
    p.ring(m, INK)
    p.put(m, QUARTZ[4])
    p.put(m & p.poly([pol(c, ang + 90, 3), pol(c, ang + 40, 6), pol(c, ang - 10, 7.6), pol(c, ang - 60, 9), pol(c, ang - 80, 8), pol(c, ang - 40, 4.6), pol(c, ang + 40, 2.4)]), QUARTZ[6])


def _wisp(p, x, y, f, n=3, col=None):
    """Smoke off a wick just put out: a chain of flat curls."""
    for k in range(n):
        r = 1.6 + 0.7 * k
        m = p.ell(x + (1.8 + k * 0.8) * K.sin((f + k * 1.5) * math.pi / 2), y - k * 5, r, r * 1.15) & p.rect(2, 2, p.w - 3, p.h - 3)
        p.under(m, col or GREY[4 - (k > 1)])


def snuffer(x=36.0, feet=((-4.0, 0.0), (5.0, 0.0)), hip=(-1.0, -13.0), chest=(-1.0, -44.0), bend=((-4, -60), (5, -72)), cone=(12, -68, 84), hem=9.5, sway=0.0,
            near=(12, -28), far=(-10, -30), trim=(-58, 27), hot=0.0, eye="open", stub=None, gape=3.2, elbows=(1, 1), f=0, smear=None, tag="snuffer", extra=None):
    """hip, chest, bend (guides of the crook), cone (its knob and where the mouth looks), near, far (hands): from (x, floor).
    stub: the cone has slipped off and shows the head, a burnt wick at (x, y); trim: direction and length of the trimmer."""
    p = C(80, 80)
    fl = 79.0
    P = lambda u, v: (x + u, fl + v)   # noqa: E731
    hp, ch = P(*hip), P(*chest)
    if smear:
        smear(p)
    sh = (ch[0], ch[1] + 5)
    # far arm, a pole with long fingers
    h = P(*(far or (1, -30)))
    el = ik((sh[0] + 2, sh[1]), h, 12.5, 12.5, elbows[1])
    p.limb((sh[0] + 2, sh[1]), el, 1.8, 1.4, DARK)
    p.limb(el, h, 1.4, 1.2, DARK)
    for k in (-1, 0, 1) if far else ():
        g = math.degrees(math.atan2(-(h[1] - el[1]), h[0] - el[0])) + k * 26
        p.limb(h, pol(h, g, 5.0), 1.0, 0.6, DARK)
    # legs: two thin poles on brass feet
    for i in (1, 0):
        ft = P(feet[i][0], feet[i][1])
        kn = ik((hp[0] + (2 if i else -2), hp[1] - 6), (ft[0], ft[1] - 2), 11, 10, -1)
        p.limb((hp[0] + (2 if i else -2), hp[1] - 6), kn, 1.6, 1.4, DARK)
        p.limb(kn, (ft[0], ft[1] - 2), 1.4, 1.2, DARK)
        p.form(p.poly([(ft[0] - 3.4, ft[1]), (ft[0] - 2.4, ft[1] - 2.6), (ft[0] + 1.6, ft[1] - 3.2), (ft[0] + 5.2, ft[1])]), BRASS, -0.35 if i else -0.1, radius=3)
    # the pole: out of the collar, up and over
    top = P(cone[0], cone[1]) if stub is None else P(*stub)
    pts = K.spline([(hp[0], hp[1] - 8), (ch[0], ch[1] + 2), P(*bend[0]), P(*bend[1]), top], closed=False, steps=6)
    p.path(pts, 2.4, 1.7, DARK)
    # the coat: old wax, run down it for years
    dx, dy = hp[0] - ch[0], hp[1] - ch[1]
    ln = math.hypot(dx, dy)
    q = local(ch, -math.degrees(math.atan2(dx, dy)))
    sw = sway
    drips = ((-1.0, 5.0), (-0.62, 0.5), (-0.36, 7.0), (-0.05, 2.0), (0.24, 8.0), (0.52, 1.5), (0.78, 5.5), (1.0, 0.0))
    edge = [(hem * u + sw * (0.6 + 0.4 * abs(u)), ln + d + (1 if (k + f) % 4 == 0 else 0)) for k, (u, d) in enumerate(drips)]
    m = p.blob(q((-3.4, -2.5), (-6.4, 1.5), (-7.2, ln * 0.35), (-hem * 0.86 + sw * 0.4, ln * 0.7), *edge, (hem * 0.82 + sw * 0.4, ln * 0.66), (6.8, ln * 0.33), (6.0, 1.5), (3.2, -2.5)))
    p.form(m, WAX, -0.06, radius=8, cuts=(0.20, 0.44, 0.76, 0.96))
    for u, a, b in ((-4.4, 0.10, 0.55), (0.6, 0.30, 0.86), (4.2, 0.06, 0.42), (-1.8, 0.62, 1.0)):     # thick runs with a lit bead at the end
        i, j = q((u, ln * a), (u + (u * 0.25 + sw * 0.5) * b, ln * b))
        r = p.taper(i, j, 0.8, 1.5) & m
        p.put(R.dilate(r) & m & ~r & ~R.shift(R.dilate(r), 0, 1), WAX[3])
        p.put(r, WAX[5])
        p.dot(j[0], j[1], WAX[6])
    a, b = q((-4.6, 0.5), (4.6, 0.5))
    p.limb(a, b, 1.7, 1.7, BRASS)                                # the collar
    if stub is not None:                                         # the head: a candle end, its wick burnt out
        s = P(*stub)
        g = local(s)
        hd = p.form(p.blob(g((-5, 5), (-5.4, -2), (-3.4, -5.2), (3.6, -4.6), (5.2, -1), (4.8, 5), (0, 6))), WAX, 0.02, radius=4)
        p.put(p.line(*g((0.4, -5.4), (0.2, -8))) | p.line(*g((0.2, -8), (2.0, -9.4))), DARK[2])
        p.put(p.rect(*(math.floor(v) for v in (*g((-2, -1))[0], *g((4.4, 2))[0]))) & hd, DARK[2])
        for u in (-1.4, 2.4):
            e = g((u, 0.6))[0]
            if eye == "x":
                p.put(p.rect(e[0], e[1], e[0] + 1, e[1]), WAX[4])
            else:
                p.eye(e[0], e[1], hot, 2, 1, shut=eye == "shut")
        _wisp(p, *g((2.2, -13))[0], f)
        eye = "none"
    _cone(p, *P(cone[0], cone[1]), cone[2], hot, eye, gape=gape)
    # near arm with a sleeve of wax, and the trimmer
    if near is None:                                             # arms folded away under the wax
        if extra:
            extra(p)
        return p.done(True, tag)
    h = P(*near)
    el = ik(sh, h, 12.5, 12.5, elbows[0])
    if trim:
        _trimmer(p, h, *trim)
    p.limb(sh, el, 2.0, 1.6, DARK)
    p.limb(el, h, 1.6, 1.3, DARK)
    sl = p.poly([(sh[0] - 3.4, sh[1] - 3), (sh[0] + 3, sh[1] - 3.4), (el[0] + 2.4, el[1] - 1.6), (el[0] + 1, el[1] + 5.5), (el[0] - 0.8, el[1] + 2.4), (el[0] - 2.6, el[1] + 4.0), (sh[0] - 3.6, sh[1] + 3)])
    p.form(sl, WAX, 0.02, radius=4)
    p.ball(h[0], h[1], 2.2, 2.2, DARK)
    if extra:
        extra(p)
    return p.done(True, tag)


def _sweep(c, rx, ry, a0, a1, w, cols):
    """The smear of a cut: a crescent of brass light from angle a0 to a1 (0 = right, 90 = up)."""
    def draw(p):
        for ww, col, off in ((w, cols[0], 0.0), (w * 0.5, cols[1], 0.0)):
            out, inn = [], []
            for i in range(17):
                t = i / 16
                a = math.radians(a0 + (a1 - a0) * t)
                k = ww * K.sin(math.pi * min(1.0, t * 0.62 + 0.02)) if t < 1 else ww * 0.2
                out.append((c[0] + rx * K.cos(a), c[1] - ry * K.sin(a)))
                inn.append((c[0] + (rx - k) * K.cos(a), c[1] - (ry - k) * K.sin(a)))
            p.put(p.poly(out + inn[::-1]) & p.rect(2, 2, p.w - 3, p.h - 2), col)
    return draw


def snuffer_frames():
    B = keyed(snuffer)
    s4 = BEAT
    # one more lamp stand: straight, the cone down over its shoulders, the trimmer upright beside it
    stand = lambda p: p.form(p.poly([(26, 79), (28, 75.6), (33, 74), (40, 74), (45, 75.6), (47, 79)]), BRASS, -0.12, radius=3)   # noqa: E731
    rest = [B(feet=((-2, 0), (2, 0)), hip=(0, -9), chest=(0, -41), bend=((0, -47), (0, -53)), cone=(0, -57 - (f > 1) * 0.6, 90), hem=7.0, near=None, far=None, trim=None, eye="shut", f=f // 2, extra=stand) for f in range(4)]
    idle = [B(chest=(-1, -44 + s4[f] * 0.4), bend=((-4, -60 + s4[f] * 0.5), (5, -73 + s4[f] * 0.5)), cone=(13, -68 + (0, 0, 1, 1)[f], 82 + s4[f] * 2), near=(12, -28 + s4[f] * 0.5), sway=s4[f] * 0.5, f=f) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        ft = [(K.cos(a + d) * 9, -max(0.0, K.sin(a + d)) * 5) for d in (0, math.pi)]
        k = abs(K.cos(a)) * 1.4
        walk.append(B(feet=ft, hip=(-1, -14 + k), chest=(1, -44 + k), bend=((-1, -60 + k), (8, -72 + k)), cone=(16, -66 + k, 78 + 6 * K.sin(2 * a - 1)), near=(12 - 3 * K.cos(a), -28), far=(-8 + 4 * K.cos(a), -29),
                      sway=-1.5 + K.sin(a), f=f))
    aw = [B(x=35, chest=(-3, -43), bend=((-7, -59), (1, -72)), cone=(9, -68, 74), near=(4, -34), far=(8, -32), trim=(70, 26), hot=0.4, elbows=(1, -1)),
          B(x=33, feet=((-6, 0), (8, 0)), chest=(-6, -41), bend=((-12, -56), (-4, -69)), cone=(6, -66, 66), near=(-13, -38), far=(12, -34), trim=(118, 26), hot=0.6, elbows=(1, -1), sway=1),
          B(x=33, feet=((-8, 0), (10, 0)), hip=(-1, -12), chest=(-7, -39), bend=((-14, -52), (-6, -66)), cone=(5, -64, 60), near=(-18, -36), far=(14, -34), trim=(152, 14), hot=1.0, elbows=(1, -1), sway=2)]
    # one wide low sweep, the hook leading
    at = [B(x=31, feet=((-9, 0), (13, 0)), hip=(1, -11), chest=(6, -36), bend=((6, -51), (15, -60)), cone=(23, -55, 74), near=(24, -24), far=(-9, -38), trim=(-4, 21), hot=1.0, sway=-3, elbows=(1, -1),
            smear=_sweep((38, 58), 40, 20, 84, -8, 9, (BRASS[4], BRASS[6]))),
          B(x=31, feet=((-9, 0), (13, 0)), hip=(1, -11), chest=(7, -35), bend=((8, -50), (17, -58)), cone=(25, -53, 78), near=(22, -18), far=(-10, -36), trim=(-24, 23), hot=0.6, sway=-4, elbows=(1, -1),
            smear=_sweep((38, 60), 39, 17, 40, -38, 4, (BRASS[3], BRASS[5]))),
          B(x=33, feet=((-8, 0), (10, 0)), hip=(0, -12), chest=(3, -40), bend=((2, -56), (11, -66)), cone=(18, -61, 80), near=(14, -22), trim=(-54, 24), hot=0.3, sway=-2)]
    # it stretches to its whole height, the bell drawn back over it like a hammer
    bw = [B(chest=(-2, -45), bend=((-6, -60), (-1, -73)), cone=(6, -72, 66), near=(9, -32), far=(9, -30), trim=(-70, 24), hot=0.4, elbows=(1, -1)),
          B(x=36, chest=(-5, -46), bend=((-12, -56), (-17, -63)), cone=(-15, -69, 26), near=(6, -34), far=(8, -32), trim=(-76, 24), hot=0.6, elbows=(1, -1), hem=9, sway=1),
          B(x=39, feet=((-6, 0), (8, 0)), hip=(0, -13), chest=(-6, -45), bend=((-14, -51), (-24, -56)), cone=(-26, -64, 0), near=(5, -36), far=(9, -35), trim=(-80, 24), hot=1.0, elbows=(1, -1), hem=9, sway=2, gape=4.2)]

    def puff(k):
        def draw(p):
            for d, u, r in ((-1, 12, 3.4), (1, 12, 3.6), (-1, 16, 2.4), (1, 16.5, 2.6)):
                m = p.ell(61 + d * (u - 1 + k * 2), 76 - r * 0.4 - k * 2, r * (1 - 0.25 * k), r * (0.9 - 0.25 * k)) & p.rect(2, 2, 77, 78)
                p.under(R.dilate(m) & ~m & p.rect(1, 1, 78, 79), GREY[1])
                p.put(m & (p.rgba[..., 3] >= 0) & ~p.rect(50, 58, 71, 79), GREY[4 if r > 3 else 5])
        return draw
    down = dict(x=32, feet=((-8, 0), (12, 0)), hip=(1, -12), near=(1, -20), far=(-6, -22), trim=(200, 16), sway=-3)
    bt = [B(chest=(6, -37), bend=((15, -50), (27, -40)), cone=(29, -22, 90), hot=1.0, eye="none", extra=puff(0), **down), B(chest=(6, -36), bend=((15, -48), (27, -38)), cone=(29, -21, 90), eye="none", extra=puff(1), **down),
          B(x=33, feet=((-7, 0), (10, 0)), hip=(0, -12), chest=(4, -40), bend=((8, -56), (19, -58)), cone=(24, -50, 86), near=(4, -24), far=(-8, -28), trim=(-100, 18), hot=0.3, sway=-2)]

    def drawn(k):
        """Lights of the hall on their way into the cone."""
        def draw(p):
            for i in range(5):
                a = 62 - i * 26
                c = pol((58, 22), a, 18 - k * 6 + (i % 2) * 3)
                if 3 < c[0] < 76 and 3 < c[1] < 76:
                    e = pol(c, a, 4)
                    p.under(p.line(c, e) & p.rect(2, 2, 77, 77), E_D)
                    p.put(p.ell(c[0], c[1], 1.4, 1.4) & p.rect(2, 2, 77, 77), E_C)
        return draw
    cw = [B(chest=(-1, -45), bend=((-5, -60), (3, -72)), cone=(9, -70, 50), near=(14, -40), far=(-13, -38), trim=(60, 22), hot=0.4, gape=4.0),
          B(x=34, chest=(-2, -45), bend=((-8, -57), (-2, -66)), cone=(5, -64, 14), near=(-13, -48), far=(17, -42), trim=(120, 20), hot=0.6, gape=6.0, elbows=(1, 1), extra=drawn(0)),
          B(x=33, feet=((-7, 0), (8, 0)), chest=(-3, -44), bend=((-10, -55), (-5, -63)), cone=(2, -61, -4), near=(-17, -54), far=(18, -36), trim=(112, 16), hot=1.0, gape=7.5, elbows=(1, 1), extra=drawn(1))]
    shut = lambda y, f, **k: B(feet=((-6, 0), (6, 0)), hip=(0, -11), chest=(0, -40 + y), bend=((0, -46 + y), (0, -50 + y)), cone=(0, -54 + y, 90), hem=10.5, f=f, **k)   # noqa: E731
    ct = [shut(4, 0, near=(10, -26), far=(-10, -26), trim=(-80, 20), eye="shut", extra=lambda p: [_wisp(p, u, v, i, 2) for i, (u, v) in enumerate(((20, 52), (52, 52)))]),
          shut(3, 1, near=(12, -27), far=(-12, -27), trim=(-74, 21), eye="shut", extra=lambda p: [_wisp(p, u, v, i, 3) for i, (u, v) in enumerate(((16, 46), (56, 46)))]),
          shut(1, 2, near=(12, -28), far=(-12, -28), trim=(-68, 23), hot=0.4, extra=lambda p: [_wisp(p, u, v, i + 1, 2) for i, (u, v) in enumerate(((14, 36), (58, 36)))]),
          B(chest=(-1, -43), bend=((-3, -58), (4, -68)), cone=(10, -65, 86), hot=1.0)]
    # on its knees, the cone slipped down its back: under it only a candle end
    tired = [B(x=33, feet=((-9, 0), (9, 0)), hip=(-2, -7), chest=(2, -30 + s4[f] * 0.5), bend=((4, -37), (8, -41)), stub=(14, -37 + s4[f] * 0.7), cone=(-6, -36 + s4[f] * 0.5, 196), hem=12, near=(17, -12), far=(10, -10), trim=(-14, 26), eye="open", f=f,
               hot=0.0) for f in range(4)]
    hurt = [B(feet=((-5, 0), (8, -4)), chest=(-5, -43), bend=((-13, -56), (-10, -67)), cone=(-4, -70, 48), near=(11, -42), far=(-14, -40), trim=(20, 22), eye="x", sway=3, gape=4), B(chest=(-3, -43), bend=((-8, -58), (-2, -70)), cone=(5, -68, 66), near=(12, -34), far=(-12, -34), trim=(-24, 24), eye="x", sway=1.5)]
    d0 = B(feet=((-4, 0), (9, -6)), chest=(-6, -43), bend=((-15, -55), (-15, -65)), cone=(-10, -71, 30), near=(10, -46), far=(-15, -42), trim=(44, 20), hot=1.0, sway=4, gape=4.5)
    # there was a light under it all the time: it looks at it, and puts its own cone on it
    def flame(r):
        def ex(p):
            x, y = 42, 36
            p.ring(p.ell(x, y, r, r * 1.25), E_D)
            p.put(p.ell(x, y, r, r * 1.25) | p.poly([(x - r * 0.8, y), (x + 0.6, y - r * 2.6), (x + r * 0.8, y)]), E_M)
            p.put(p.ell(x, y + 0.5, r * 0.6, r * 0.8), E_W)
        return ex
    own = dict(x=36, feet=((-6, 0), (7, 0)), hip=(-1, -11), chest=(-1, -33), stub=(5, -36), trim=None, eye="open", hot=1.0, elbows=(1, -1))
    death = told(B, d0, B(**own, bend=((-9, -42), (-2, -43)), cone=(13, -66, 62), near=(17, -52), far=(3, -56), extra=flame(2.2)), B(**own, bend=((-9, -42), (-2, -43)), cone=(7, -73, 88), near=(14, -58), far=(-5, -57), extra=flame(3.4)),
                 B(**own, bend=((-9, -42), (-2, -43)), cone=(7, -73.6, 90), near=(14, -58), far=(-5, -57), extra=flame(3.0)), B(**{**own, "hot": 0.0}, bend=((-9, -42), (-2, -43)), cone=(6, -57, 92), near=(15, -42), far=(-6, -41)),
                 B(**{**own, "chest": (-1, -30), "hip": (-1, -9), "stub": (4, -30), "hot": 0.0, "eye": "shut"}, bend=((-8, -38), (-2, -38)), cone=(5, -49, 90), near=(15, -28), far=(-10, -27)),
                 B(x=36, feet=((-10, 0), (11, 0)), hip=(0, -6), chest=(1, -21), stub=(4, -20), eye="shut", bend=((-5, -27), (-1, -27)), cone=(4, -39, 90), hem=13, near=(15, -12), far=(-13, -11), trim=None, sway=1),
                 *(_snuffed(k) for k in (2, 3, 4, 5)))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", at), ("b_windup", bw), ("b", bt), ("c_windup", cw), ("c", ct),
            ("tired", tired), ("hurt", hurt), ("death", death)], 36, dict(bend=((-1, -60), (1, -72)), cone=(2, -71, 94), near=(7, -28), far=(-7, -29)),
                   (dict(near=(14, -36), trim=(-18, 27), cone=(13, -65, 74)),
                    dict(near=(15, -44), trim=(24, 27), cone=(14, -63, 66)),
                    dict(near=(15, -43), trim=(10, 27), cone=(14, -63, 66), gape=1.6),
                    dict(near=(13, -32), trim=(-44, 27), cone=(11, -69, 92), sway=1.5)), whole=())


def _snuffed(k):
    """The coat breaks into slabs of wax, the poles fall, and its own cone comes down on the last ember."""
    wisp, k = max(0, k - 3), min(k, 3)
    t = (0.22, 0.58, 0.9, 1.0)[k]
    p = C(80, 80)
    turn = lambda a, b: a + (b - a) * t   # noqa: E731
    for a, b, a0, a1, ln in (((32, 50), (20, 77), 100, 6, 26), ((28, 72), (52, 77), 80, 176, 18), ((44, 60), (60, 76.6), 60, 8, 14)):
        o = _toss(a, b, t, 4)
        p.limb(o, pol(o, turn(a0, a1), ln), 1.6, 1.4, DARK)
    c = _toss((48, 69), (12, 77), t, 10)
    _trimmer(p, c, turn(-6, 176) if k < 2 else 4, 22 - 4 * (k > 1), 5)
    if k < 3:                                                     # what it kept to itself
        y = (58, 62, 65)[k]
        p.put(p.ell(39, y, 2.6, 3.0), E_M)
        p.put(p.ell(39, y + 0.4, 1.6, 1.8), E_W)
    for (ax, ay), b, s, tn, seed in (((29, 56), (22, 72), 7.0, -70, 0), ((39, 52), (51, 72), 7.4, 60, 1), ((31, 67), (31, 74), 6.4, -30, 2), ((41, 67), (43, 74.4), 6.4, 40, 3), ((36, 72), (58, 75.6), 4.6, 90, 4)):
        o = _toss((ax, ay), b, t, 5)
        q = local(o, tn * t)
        p.form(p.poly(q((-s * 1.1, s * 0.4), (-s * 0.9, -s * 0.5), (s * 0.1, -s * 0.8), (s * 1.0, -s * 0.5), (s * 1.1, s * 0.5), (s * 0.7, s * 0.2), (s * 0.4, s * 0.8), (0, s * 0.3), (-s * 0.5, s * 0.7))), WAX, -0.04, radius=4)
    kn = ((50, 28), (44, 32), (40, 47), (38, 50))[k]
    _cone(p, *kn, (74, 60, 88, 95)[k], 0, "none", 1.0)
    if k == 3:
        _wisp(p, 40, (44, 37, 30)[wisp], 1 + wisp, 3 - wisp)
    return p.done(True, f"snuffer.death.{k}")


# --- what they throw ----------------------------------------------------------------------------
def sevenfold_shard_fx():
    """A splinter flying point first; the light runs along it."""
    out = []
    for f in range(3):
        p = C(16, 16)
        y = 8 + (0, 0.6, -0.6)[f]
        p.shard((1.8, y), (14.6, 8), (0.6, 3.0, 2.2, 1.4, 0.7), FROST, cut=((0.25, 0.5, 0.75)[f], 0.2))
        p.put(p.rect(4 + f * 3, y - 1, 5 + f * 3, y - 1) & (p.rgba[..., 3] > 0), G_W)
        out.append(p.done(False, "sevenfold_shard"))
    return [("fly", out)]


def clutchstone_chip_fx():
    """A chip of the geode, tumbling: rock on one side, crystal on the other."""
    out = []
    for f in range(4):
        p = C(16, 16)
        q = local((8, 8), 90 * f + 20)
        m = p.poly(q((-6.2, 0.8), (-2.8, -4.6), (2.4, -4.0), (6.4, -1.4), (3.4, 4.6), (-2.4, 3.4)))
        p.form(m, GREY, 0.04, radius=3)
        c = m & p.poly(q((-7, 0.4), (-3, 1.2), (0, 0.2), (3, 1.0), (7, 0), (7, 7), (-7, 7)))
        p.put(c, ROSE[4])
        p.put(c & p.poly(q((0, 0), (7, -1), (7, 3), (2, 3.4))), ROSE[5])
        p.put(p.poly(q((-7, -0.6), (-3, 0.2), (0, -0.8), (3, 0), (7, -1), (7, 0.2), (3, 1.2), (0, 0.4), (-3, 1.4), (-7, 0.6))) & m, QUARTZ[6])
        out.append(p.done(False, "clutchstone_chip"))
    return [("fly", out)]


def echoheron_ripple_fx():
    """A wave of ringing water along the floor: a curling crest of splinters with a warm edge in front."""
    out = []
    for f in range(4):
        p = C(24, 16)
        fl = 15.0
        for k, (x, h) in enumerate(((5, 6), (10, 9), (15.5, 12.5))):
            h = h + (0, 1.0, 0, -1.0)[(f + k) % 4]
            p.shard((x - 2.5, fl + 1), (x + 4, fl - h), (3.6, 3.8, 2.6, 0.4), (FAR, BLUE, FROST)[k], bow=-1.8, lean=0.2)
        a = p.rgba[..., 3] > 0
        p.put(a & p.ell(19, 15, 3.4, 2.4) & p.rect(1, 1, 22, 14), E_M)
        p.put(a & p.ell(20, 15, 2.0, 1.6) & p.rect(1, 1, 22, 14), E_C)
        p.put(p.rect(2 + f * 2, 14, 7 + f * 2, 14), G_M)
        p.done(True, "echoheron_ripple")
        out.append(p)
    return [("roll", out)]


def _ring(p, r, w, col, gaps=0, phase=0.0, share=0.6):
    X, Y = R.grid(p.w, p.h)
    d = np.hypot(X - p.w / 2, Y - p.h / 2)
    m = (d <= r) & (d > r - w)
    if gaps:
        an = (np.degrees(np.arctan2(Y - p.h / 2, X - p.w / 2)) + phase) % (360 / gaps)
        m &= an < share * 360 / gaps
    p.put(m, col)
    return m


def echoheron_note_fx():
    """Where the note will fall: a warm ring as wide as the danger that draws tight round a fork; then the note breaks."""
    warn, burst = [], []
    for f in range(3):
        p = C(48, 48)
        _ring(p, 23, 23, fade(E_M, 60))
        _ring(p, 23, 2.2, E_M)
        _ring(p, 22, 1.2, E_C)
        _ring(p, (19, 15, 11)[f], 1.6, fade(E_C, 200), 6, f * 20)
        c = E_W if f == 2 else E_C
        for r0 in (p.rect(21, 17, 22, 25), p.rect(26, 17, 27, 25), p.rect(21, 26, 27, 27), p.rect(24, 28, 24, 32) | p.rect(23, 28, 23, 32)):
            p.put(r0, c)
        warn.append(p)
    for f in range(3):
        p = C(48, 48)
        al = (255, 230, 130)[f]
        r = (18, 23, 23)[f]
        if f == 0:
            _ring(p, 18, 18, fade(G_D, 150))
        for k in range(12):                                         # angular teeth of sound, points outwards
            a = k * 30 + 15 * (f % 2)
            i, o = (6, 9, 16)[f], r - (k % 2) * (4 - f)
            c = (24, 24)
            m = p.poly([pol(c, a, o), pol(c, a + (13, 8, 4)[f], i + (o - i) * 0.35), pol(c, a, i), pol(c, a - (13, 8, 4)[f], i + (o - i) * 0.35)])
            p.put(R.dilate(m) & (p.rgba[..., 3] == 0) & (np.hypot(*(g - 24 for g in R.grid(48, 48))) < 23), fade(FAR[2], al))
            p.put(m, fade((G_C, G_M)[k % 2], al))
        _ring(p, r, (3, 2.2, 1.2)[f], fade((G_W, G_C, G_M)[f], al), 0 if f < 2 else 9, 10)
        if f == 0:
            p.put(p.ell(24, 24, 6, 6), G_W)
        burst.append(p)
    return [("warn", warn), ("burst", burst)]


def snuffer_smoke_fx():
    """Rolling smoke with the last spark of a wick in it."""
    out = []
    for f in range(4):
        p = C(24, 16)
        a = f * math.pi / 2
        for k, (x, y, r) in enumerate(((4.5, 11.5, 3.0), (9, 9.5, 4.4), (18.2, 11.0, 3.6), (14.2, 7.6, 5.2))):
            r = r + 0.6 * K.sin(a + k * 1.7)
            m = p.ell(x, y, r, r) & p.rect(1, 1, 22, 14)
            p.ring(m, GREY[1])
            p.put(m, GREY[3])
            p.put(m & p.ell(x + 0.8, y - 0.9, r * 0.82, r * 0.8), GREY[4])
            p.put(m & p.ell(x + 1.3, y - 1.7, r * 0.55, r * 0.5), GREY[5])
        p.put(p.poly([(21, 15), (22.6, 11.5), (23, 15)]) | p.rect(17, 13, 21, 14), E_M)
        p.put(p.rect(19, 13, 21, 13), E_C)
        c = (13 + 2.4 * K.cos(a), 8 + 2.0 * K.sin(a))
        p.put(p.ell(c[0], c[1], 1.5, 1.5), E_C)
        out.append(p.done(True, "snuffer_smoke"))
    return [("roll", out)]


ENEMIES = {
    "sevenfold": rows(sevenfold_frames),
    "echoheron": rows(echoheron_frames),
    "clutchstone": rows(clutchstone_frames),
    "snuffer": rows(snuffer_frames),
}
ENEMY_FX = {
    "sevenfold_shard": rows(sevenfold_shard_fx),
    "echoheron_ripple": rows(echoheron_ripple_fx),
    "echoheron_note": rows(echoheron_note_fx),
    "clutchstone_chip": rows(clutchstone_chip_fx),
    "snuffer_smoke": rows(snuffer_smoke_fx),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
