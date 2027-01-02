"""The mini-bosses of the Plumbless (docs/MINIBOSSES.md) and their effect sheets: the Stairwright (a mason built like
a flight of steps), the Upstairs Neighbour (a tenant whose down is up), the Linewalker (a pole wider than it is
high) and Deadweight (a sleepy plumb bob on a chain).

All face right and stand with their soles on the last row but one. Painter and ramps: redraw/dusk_foes_kit.py.
Every windup row ends in the pose the game holds.
"""
from __future__ import annotations

import math

import artkit as K
import numpy as np
import raster as R

from .foe_kit import enliven, keyed, told
from .dusk_foes_kit import (
    CORD,
    INK,
    LEAD,
    NIGHT,
    OXBLOOD,
    PEWTER,
    PLUM,
    S_C,
    S_D,
    S_M,
    S_W,
    STONE,
    D,
    glow_overlay,
    ik,
    local,
    pol,
    ramp,
    rows,
)

BEAT = (0, 1, 2, 1)
EMBER = K.EMBER


# --- The Stairwright (80x80, box 28x50) ---------------------------------------------------------
def _slab(p, q, x0, y0, x1, y1, rmp, bias=0.0, radius=3, lip=True):
    """A dressed stone in local coordinates, corners knocked off."""
    return p.block(q((x0, y1), (x0, y0 + 1), (x0 + 1, y0), (x1 - 1, y0), (x1, y0 + 1), (x1, y1 - 1), (x1 - 1, y1)), rmp, lip, bias, radius)


def _trowel(p, hand, ang, load=0.0, streak=False):
    """The broad pointing trowel that is its right hand: tang, shoulder, a leaf of pewter. `load`: a heap of mortar on it."""
    q = local(hand, -ang)
    p.limb(hand, q((6, 0))[0], 1.6, 1.6, PEWTER)
    m = p.poly(q((4, -3), (7, -8), (11, -8.4), (25, -0.6), (25, 0.8), (11, 8.4), (7, 8), (4, 3)))
    p.ring(m, PEWTER[1])
    p.put(m, PEWTER[4])
    flip = K.cos(math.radians(ang)) < -0.2
    p.put(m & p.poly(q((4, 0), (25, 0), (25, 12), (4, 12))), PEWTER[5 if flip else 3])
    p.put(m & p.poly(q((4, 0), (25, 0), (25, -12), (4, -12))), PEWTER[3 if flip else 5])
    e = m & ~R.erode(m)
    p.put(e & p.poly(q((11, -10), (27, -10), (27, 1), (11, -5))), PEWTER[5 if flip else 6])
    p.put(p.line(*q((5, 0), (12, 0))) & m, PEWTER[2])
    if load:
        h = p.blob(q((5, 1), (6, -7 * load), (11, -12 * load), (17, -8 * load), (21, -2), (14, 3)))
        p.form(h, CORD, -0.02, cuts=(0.2, 0.42, 0.66, 0.97))


def _level(p, o, ang, lit=True):
    """The spirit level: a pewter bar with a window; its bubble runs uphill."""
    lv = local(o, ang)
    m = p.poly(lv((-15, -4.6), (15, -4.6), (15, 0), (-15, 0)))
    p.ring(m, PEWTER[1])
    p.put(m, PEWTER[4])
    p.put(p.poly(lv((-15, -4.6), (15, -4.6), (15, -3.4), (-15, -3.4))) & m, PEWTER[6])
    p.put(p.poly(lv((-15, -1.2), (15, -1.2), (15, 0), (-15, 0))) & m, PEWTER[3])
    w = p.poly(lv((-5, -4), (5, -4), (5, -0.8), (-5, -0.8))) & m
    p.put(w, INK)
    b = lv((max(-3.0, min(3.0, -ang * 0.3)), -2.2))[0]
    p.put(p.rect(math.floor(b[0]) - 1, math.floor(b[1]), math.floor(b[0]) + 1, math.floor(b[1]) + 1) & p.poly(lv((-5, -5), (5, -5), (5, 0), (-5, 0))), S_C if lit else S_D)


def _step(p, q, x0, y0, x1, y1, rmp, bias=0.0):
    """A stair: the riser, and a tread that juts out over it on both sides."""
    _slab(p, q, x0, y0 + 2, x1, y1, rmp, bias, lip=False)
    m = p.poly(q((x0 - 1.4, y0), (x1 + 1.4, y0), (x1 + 1.4, y0 + 2.6), (x0 - 1.4, y0 + 2.6)))
    p.ring(m, rmp[1])
    p.put(m, rmp[5 if bias > -0.1 else 4])
    p.put(m & ~R.shift(m, 0, 1), rmp[6 if bias > -0.1 else 5])


def tumble(w, h, pieces, tag, motes=(), steps=(0.35, 0.72, 1.0), before=None, lit=None):
    """The last frames of a death from whole parts: pieces = [(draw(p, origin, deg, k), start (x, y, deg), end (x, y, deg), hop)],
    back first. Each flies off by `hop` px and lies still at the end; k = the frame; lit: from which one on its lights are out (None: from the second)."""
    out = []
    for k, t in enumerate(steps):
        p = D(w, h)
        if before:
            before(p, k)
        for draw, a, b, hop in pieces:
            u = 1 - (1 - t) ** 1.5
            draw(p, (a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * t ** 1.6 - hop * K.sin(math.pi * min(1.0, t))), a[2] + (b[2] - a[2]) * u, k)
        if k and lit is None or lit is not None and k >= lit:
            p.dull()
        for m in motes[k] if k < len(motes) else ():
            p.mote(*m)
        out.append(p.done(True, tag))
    return out


def _mason_head(p, h, eye="open", hot=0.0, gape=False):
    _slab(p, h, -8, -15, 9, 1, STONE, 0.06)
    p.put(p.poly(h((-1, -9.6), (10, -9.6), (10, -5.6), (-1, -5.6))) & p.poly(h((-8, -15), (9, -15), (9, 1), (-8, 1))), INK)
    for u in (1.2, 6.0):
        e = h((u, -8.2))[0]
        if eye == "x":
            c = (math.floor(e[0]), math.floor(e[1]))
            p.put(p.line((c[0] - 1, c[1]), (c[0] + 1, c[1])), S_D)
        else:
            p.eye(e[0], e[1], hot, w=2, h=2, shut=eye == "shut")
    if gape:
        p.put(p.ell(*h((5.5, -1.6))[0], 3.0, 2.6), INK)
    mo = p.blob(h((3.0, -5.4), (8, -5.6), (11.5, -3.6), (12.4, 1.8), (9.6, 0.6), (6.6, -2.2), (3.2, -1.4), (0.6, 2.0), (-2.6, 2.6), (-1.6, -2.4)))
    p.form(mo, CORD, 0.1, cuts=(0.2, 0.40, 0.62, 0.97))


def stairwright(x=36.0, drop=0.0, deg=0.0, feet=((-8.0, 0.0), (8.0, 0.0)), near=(16.0, 9.0), trowel=-20.0, far=(12.0, 12.0), bend=(1, 1), f=0,
                level=0.0, ldx=0.0, ldy=0.0, head=(0.0, 0.0), nod=0.0, hot=0.0, eye="open", load=0.0, seat=False, gape=False, fling=None, tag="stairwright"):
    """x: middle of the soles; drop: how far the hips sink; near / far: hands relative to their shoulders; trowel: where
    the blade points (0 = ahead, 90 = up); level, ldx, ldy: how the spirit level lies on its head."""
    p = D(80, 80)
    fl = 79.0
    hip = (x, fl - 16 + drop)
    q = local(hip, deg)
    if seat:                                          # its own unfinished stair: two steps and a riser that waits
        for x0, y0, x1, b in ((8, -8, 24, 0.0), (-6, -16, 9, 0.04), (-21, -24, -6, -0.05)):
            _step(p, local((x - 8, fl)), x0, y0, x1, 0, NIGHT, b + 0.1)
    # far arm
    fs, ns = q((9, -21))[0], q((-7, -17))[0]
    fh, nh = (fs[0] + far[0], fs[1] + far[1]), (ns[0] + near[0], ns[1] + near[1])

    def far_arm():
        el = ik(fs, fh, 10, 10, bend[0])
        p.limb(fs, el, 3.4, 3.2, NIGHT, bound=None)
        p.limb(el, fh, 3.0, 3.6, NIGHT)
        r = local(fh, math.degrees(math.atan2(fh[1] - el[1], fh[0] - el[0])))
        _slab(p, r, -2, -4, 6, 4, STONE, -0.24, lip=False)

    if far[1] >= 0:
        far_arm()
    # legs: two blocks each, the shin a step ahead of the thigh
    for i, (fx, up) in enumerate(feet):
        rm, b = (NIGHT, 0.05) if i == 0 else (STONE, -0.02)
        a = q((-6 if i == 0 else 6, -1))[0]
        c = (x + fx, fl - up)
        kn = ((a[0] + c[0]) / 2 + 1.5, (a[1] + c[1]) / 2 - 1)
        p.limb(a, kn, 4.6, 4.2, NIGHT)
        p.limb(kn, (c[0], c[1] - 4), 4.2, 4.0, rm)
        _slab(p, local(c), -6, -6, 8, 0, rm, b)
    # the flight: back tread, middle tread (its near shoulder), top tread, each a step higher
    body = p.poly(q((-13, 3), (-14, -10), (-4, -24), (12, -24), (13, 3)))
    p.form(body, NIGHT, 0.05, radius=4)
    _step(p, q, -5, -28, 14, -16, STONE, 0.0)
    sl = _slab(p, q, 0, -17, 14, 1, NIGHT, 0.16)                # the slate on its chest, cracked once
    c = q((10, -16), (8, -11), (10, -8), (8, -4))
    for a, b in zip(c, c[1:]):
        p.put(p.line(a, b) & sl, NIGHT[2])
    _step(p, q, -20, -13, -7, 2, STONE, -0.12)
    # apron
    ap = p.poly(q((-9, -1), (14, -2), (14.5, 6.5), (11, 8.5), (5, 7), (-2, 9), (-9, 6)))
    p.form(ap, PLUM, 0.04, radius=3)
    p.put(p.line(*q((-8, 0), (13, -1))) & ap, PLUM[6])
    p.put(p.line(*q((5, 2), (5, 6))) & ap, PLUM[2])
    if far[1] < 0:
        far_arm()
    # the head is the last step: a block with a slot, brows of stone, a moustache of set mortar
    h = local(q((7 + head[0], -28 + head[1]))[0], deg + nod)
    _mason_head(p, h, eye, hot, gape)
    # the level on its flat head
    t = h((0.5, -16))[0]
    _level(p, (t[0] + ldx, t[1] + ldy), deg * 0.3 + level, eye not in ("shut", "x"))
    # near arm: shoulder tread, two blocks, the trowel
    el = ik(ns, nh, 12, 11, bend[1])
    _trowel(p, nh, trowel, load)
    p.limb(ns, el, 4.4, 4.0, STONE)
    p.limb(el, nh, 4.0, 3.4, STONE)
    r = local(nh, math.degrees(math.atan2(nh[1] - el[1], nh[0] - el[0])))
    p.form(p.poly(r((-3.4, -4.4), (1.6, -4.4), (1.6, 4.4), (-3.4, 4.4))), PEWTER, 0.0, radius=2)     # the iron cuff
    _step(p, q, -14, -21, 0, -9, STONE, 0.04)
    if fling:
        for u, v, s in fling:
            p.form(p.blob([(u - s, v), (u - s * 0.4, v - s * 0.8), (u + s, v - s * 0.5), (u + s * 0.8, v + s * 0.6), (u - s * 0.3, v + s * 0.8)]), CORD, 0.05)
    return p.done(True, tag)


def _smear(p, c, r, a0, a1, w, col=CORD[5], back=CORD[3]):
    """A solid crescent behind a swung edge, thickest where it is now (a1); 0 = ahead, 90 = up."""
    for ww, cc in ((w, back), (w * 0.5, col)):
        out, inn = [], []
        for i in range(15):
            t = i / 14
            a = a0 + (a1 - a0) * t
            out.append(pol(c, a, r))
            inn.append(pol(c, a, r - ww * t))
        p.under(p.poly(out + inn[::-1]) & p.rect(2, 2, p.w - 3, p.h - 2), cc)
    return p


def _puffs(p, x, fl, spread, r, k):
    """Dust driven out along the floor on both sides."""
    for i in range(6):
        a = -1 if i % 2 else 1
        rr = r * (0.7 + 0.5 * R.hash01(i, k, 3))
        if rr > 0.8:
            p.under(p.ell(x + a * (spread + (i // 2) * 3.4), fl - rr * 0.6 - (i // 2) * k * 0.8, rr, rr * 0.8) & p.rect(2, 2, p.w - 3, p.h - 2), STONE[4 if i % 3 else 5])
    return p


def stairwright_frames():
    B = keyed(stairwright)
    s4 = BEAT
    rest = [B(x=37, seat=True, drop=-3 + (0, 0, 1, 1)[f], deg=4, feet=((6, 0), (17, 0)), near=(19, 13 + s4[f] * 0.4), trowel=-78, far=(9, 14), nod=8 + s4[f] * 2, head=(0, (0, 0, 1, 1)[f]),
              level=s4[f] * -1.5, eye="shut") for f in range(4)]
    idle = [B(f=f, drop=(0, 0.6, 1.2, 0.6)[f], near=(17, 10 + (0, 0, 1, 1)[f]), trowel=-14 + s4[f] * 2, far=(8, 14 + (0, 1, 1, 0)[f]), level=(0, 2, 0, -2)[f]) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        ft = tuple((bx + 6 * K.cos(a + d), max(0.0, K.sin(a + d)) * 5) for bx, d in ((-6, 0), (6, math.pi)))
        walk.append(B(f=f, drop=1.6 * abs(K.cos(a)), deg=4, feet=ft, near=(16 + 2 * K.cos(a), 10), trowel=-10 + 5 * K.cos(a), far=(8 + 4 * K.cos(a), 13), level=5 * K.sin(a)))
    # a: the trowel goes back over its shoulder, edge up
    aw = [B(x=34, drop=1, deg=-3, near=(6, -14), trowel=70, bend=(1, -1), far=(14, 6), level=3, hot=0.4),
          B(x=32, drop=2, deg=-8, near=(-5, -20), trowel=108, bend=(1, -1), far=(17, 1), level=7, feet=((-9, 0), (9, 0)), hot=0.6),
          B(x=35, drop=3, deg=-12, near=(-7, -19), trowel=128, bend=(1, -1), far=(19, -3), level=11, feet=((-10, 0), (10, 0)), hot=1.0)]
    a = [_smear(B(x=36, drop=4, deg=14, near=(23, 3), trowel=-24, far=(-4, 13), level=-9, ldy=-2, feet=((-13, 0), (11, 0)), hot=1.0), (34, 46), 41, 62, -26, 17),
         _smear(B(x=36, drop=5, deg=18, near=(20, 12), trowel=-30, far=(-7, 12), level=-12, ldy=-1, feet=((-13, 0), (11, 0)), hot=0.6), (34, 50), 40, 20, -34, 8),
         B(x=36, drop=5, deg=13, near=(19, 14), trowel=-34, far=(-4, 13), level=-6, feet=((-12, 0), (10, 0)))]
    # b: both hands lift the trowel point down over the floor, then drive it in
    bw = [B(drop=0, near=(20, -8), trowel=-60, far=(6, -3), bend=(-1, -1), level=-2, hot=0.4),
          B(x=33, drop=-1, deg=-8, near=(22, -14), trowel=-80, far=(12, -13), bend=(-1, -1), level=4, feet=((-8, 0), (9, 4)), hot=0.6),
          B(x=31, drop=-2, deg=-14, near=(23, -17), trowel=-90, far=(19, -9), bend=(1, -1), level=7, feet=((-7, 0), (12, 9)), hot=1.0)]
    b = [B(x=34, drop=6, deg=18, near=(20, 9), trowel=-86, far=(6, 8), feet=((-12, 0), (9, 0)), level=-8, ldy=-3, hot=1.0),
         B(x=34, drop=7, deg=20, near=(19, 13), trowel=-88, far=(5, 9), feet=((-12, 0), (9, 0)), level=-10, hot=0.6),
         B(x=34, drop=6, deg=16, near=(19, 13), trowel=-86, far=(5, 9), feet=((-12, 0), (9, 0)), level=-6)]
    # c: low and turned away, a heap of wet mortar on the blade behind it
    cw = [B(x=38, drop=4, deg=4, near=(2, 18), trowel=-120, far=(14, 8), load=0.5, level=-3, hot=0.4, bend=(1, 1)),
          B(x=41, drop=5, deg=8, near=(-9, 17), trowel=196, far=(14, 2), load=0.8, level=-6, feet=((-12, 0), (10, 0)), hot=0.6, bend=(1, 1)),
          B(x=42, drop=7, deg=14, near=(-10, 16), trowel=189, far=(13, -3), load=1.0, level=-9, feet=((-14, 0), (11, 0)), hot=1.0, bend=(1, 1))]
    c = [_smear(B(x=36, drop=2, deg=-4, near=(22, -6), trowel=24, far=(-6, 12), level=8, feet=((-11, 0), (10, 0)), load=0.6, hot=1.0,
                  fling=((74, 34, 3.4), (70, 24, 2.4))), (34, 50), 41, -80, 18, 16, CORD[5], CORD[3]),
         _smear(B(x=35, drop=0, deg=-10, near=(13, -20), trowel=74, far=(-8, 10), level=12, ldy=-1, bend=(1, -1), feet=((-10, 0), (10, 0)), hot=0.6,
                  fling=((72, 14, 3.4), (62, 7, 2.6), (75, 26, 2.2))), (34, 46), 40, 0, 66, 9, CORD[5], CORD[3]),
         B(x=35, drop=1, deg=-9, near=(8, -20), trowel=98, far=(-6, 12), level=9, bend=(1, -1), feet=((-10, 0), (10, 0)), fling=((74, 44, 2.6), (66, 30, 2.2))),
         B(x=36, drop=2, deg=-2, near=(14, -4), trowel=40, far=(2, 13), level=4, bend=(1, -1), fling=((73, 70, 2.6), (64, 74, 2.2)))]
    # spent: the trowel on the floor, leaning on its knee, the level slid to one end
    tired = [B(f=f, x=35, drop=8 + s4[f] * 0.5, deg=15, feet=((-13, 0), (10, 0)), near=(17, 18 - s4[f] * 0.5), trowel=-28, far=(6, 11), head=(2, 3 + s4[f] * 0.5), nod=12, level=10, ldx=5, ldy=1,
               eye="shut", gape=f % 4 in (1, 2)) for f in range(4)]
    hurt = [B(x=34, drop=2, deg=-15, near=(16, -4), trowel=30, far=(12, -8), feet=((-9, 0), (10, 3)), level=22, ldx=-3, ldy=-5, eye="x", bend=(1, -1), gape=True),
            B(x=35, drop=2, deg=-8, near=(17, 4), trowel=6, far=(12, 4), level=12, ldy=-2, eye="x")]
    last = B(x=36, drop=9, deg=9, feet=((-15, 0), (13, 0)), near=(16, 14), trowel=-20, far=(12, 11), head=(2, 3), nod=14, level=24, ldx=4, ldy=1, eye="x", gape=True)

    def stair(x0, x1, h, rm, b=0.0):
        return lambda p, o, d, k: _step(p, local(o, d), x0, -h / 2, x1, h / 2, rm, b)

    # its last flight is itself: every block comes to lie where it belongs, and the level on top says it is true
    def apron(p, o, d, k):
        p.form(p.blob(local(o, d)((-11, -2), (0, -5), (11, -1), (13, 4), (2, 3), (-12, 5))), PLUM, 0.04, radius=3)
    pieces = [(stair(-10, 10, 13, STONE, -0.1), (26, 64, -8), (18, 72.5, 0), 2), (stair(-10, 9, 12, STONE), (46, 50, 12), (39, 73, 0), 4), (stair(-8, 7, 10, STONE, 0.04), (31, 56, 10), (58, 74, 0), 8),
              (lambda p, o, d, k: _slab(p, local(o, d), -7, -8, 7, 8, NIGHT, 0.16), (44, 60, 10), (16, 57.6, 0), 1), (apron, (37, 70, 6), (58, 68, 8), 0),
              (lambda p, o, d, k: _mason_head(p, local(o, d), "x" if k < 2 else "shut", 0.0, k < 2), (49, 45, 24), (33, 65, 0), 8), (lambda p, o, d, k: _trowel(p, o, d), (46, 68, -20), (68, 56, -76), 3),
              (lambda p, o, d, k: _level(p, o, d + (0, 0, 7, -4, 0, 0)[k], k > 1), (54, 29, 33), (26, 49.4, 0), 12)]
    death = told(B, B(x=35, drop=1, deg=-18, near=(12, -12), trowel=52, far=(13, -12), feet=((-8, 0), (11, 5)), level=26, ldx=-2, ldy=-4, eye="x", gape=True, bend=(1, -1)),
                 0.5, B(x=35, drop=2, deg=0, near=(16, 8), trowel=-16, far=(6, -11), feet=((-9, 0), (10, 0)), level=-12, ldx=-1, eye="x"), B(x=35, drop=3, deg=2, near=(16, 9), trowel=-20, far=(7, -12), feet=((-9, 0), (10, 0)), level=4, ldx=1, eye="shut"),
                 B(x=35, drop=5, deg=4, near=(16, 12), trowel=-30, far=(8, 8), feet=((-12, 0), (12, 0)), level=-4, eye="shut"), last, *tumble(80, 80, pieces, "stairwright.death", steps=(0.3, 0.68, 1.0, 1.0, 1.0, 1.0), lit=5))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired),
            ("hurt", hurt), ("death", death)], 36, dict(near=(9.0, 11.0), trowel=-66.0, far=(-4.0, 14.0), head=(-2.0, 0.0), feet=((-5.0, 0.0), (5.0, 1.5))),
                   (dict(level=8.0, ldx=1.0, head=(0.0, 1.0)),
                    dict(level=-11.0, ldx=-2.0, far=(4.0, -6.0), eye="shut"),
                    dict(level=5.0, ldx=1.0, far=(5.0, -12.0), drop=1.0),
                    dict(level=0.0, far=(7.0, 8.0), near=(15.0, 12.0), trowel=-40.0)), whole=())


def _warm(p, cx, fl, half, k, n):
    """A warm mark on the floor, as wide as the danger, brightest at its ends; it closes in as k -> n - 1."""
    g = k / max(1, n - 1)
    p.put(p.rect(cx - half, fl - 1, cx + half - 1, fl), EMBER[2])
    p.put(p.rect(cx - half, fl - 1, cx + half - 1, fl - 1), EMBER[3])
    for s in (-1, 1):
        x = cx + s * half - (1 if s > 0 else 0)
        w = 2 + round(2 * g)
        p.put(p.rect(min(x, x - s * w), fl - 3 - round(3 * g), max(x, x - s * w), fl) & p.rect(min(x, x - s), 0, max(x, x - s), fl), EMBER[4])
        p.put(p.rect(min(x, x - s * w), fl - 1, max(x, x - s * w), fl), EMBER[5])


def stairwright_step_fx():
    """One of its steps coming up out of the floor: cracked flags glow first, then the block stands there."""
    warn = []
    for f in range(3):
        p = D(24, 40)
        _warm(p, 12, 39, 11, f, 3)
        for k in range(f + 1):                        # flags starting to lift
            x = (12, 6, 17)[k]
            p.put(p.poly([(x - 3, 37), (x - 2, 35 - f), (x + 2, 34 - f), (x + 3, 37)]), EMBER[3])
            p.put(p.line((x - 2, 35 - f), (x + 2, 34 - f)), EMBER[5])
        p.put(p.rect(8 - f, 36 - f * 4, 9 - f, 37 - f * 4) | p.rect(15 + f, 33 - f * 5, 16 + f, 34 - f * 5), EMBER[4])
        warn.append(p)
    rise = []
    for f, top in enumerate((16, 3, 5, 24)):
        p = D(24, 40)
        q = local((12, 40))
        if f < 3:
            _slab(p, q, -9, top - 38, 9, 2, NIGHT, 0.1, lip=False)
            _step(p, q, -9, top - 40, 9, top - 28, STONE, 0.04)
            for a, b in (((-9, top - 20), (9, top - 20)), ((2, top - 28), (2, top - 20)), ((-3, top - 20), (-3, top - 11)), ((-9, top - 11), (9, top - 11))):
                if b[1] < 0:
                    p.put(p.line(q(a)[0], q(b)[0]) & p.rect(4, 0, 19, 39), NIGHT[2])
            p.put(p.rect(4, top + 14, 5, 39) & p.rect(0, 0, 24, 39), NIGHT[2])
            for x, y, r in (((2, 34, 2), (21, 33, 2), (3, 26, 1)), ((2, 28, 2), (21, 24, 2), (22, 34, 1)), ((2, 35, 1), (21, 36, 1)))[f]:
                p.under(p.rect(x - r + 1, y, x, y + r - 1), STONE[5])
        else:                                         # it breaks and sinks back
            _slab(p, local((8, 40), -8), -6, -13, 4, 2, NIGHT, 0.1)
            _slab(p, local((17, 40), 12), -5, -9, 4, 2, STONE, 0.0)
        rise.append(p.done(True, "stairwright_step"))
    return [("warn", warn), ("rise", rise)]


# --- The Upstairs Neighbour (64x80, box 20x48) ----------------------------------------------------
SKIN = ramp("241536", "432a58", "6f4a7e", "9d7298", "c9a2ac", "ecd2c0")      # lilac, kept off the players' tones
SHIRT = ramp("2c2444", "5a5074", "8a80a0", "b9b0c0", "ddd6d4", "f6f0e4")     # washed-out linen
POLE = ramp("1e1428", "38243a", "5a3c4a", "80595a", "a88270", "cfae90")


def _broom(p, a, ang, ln=44.0, back=16.0, splay=0.0, bent=0.0):
    """A long broom held at `a`: the handle runs `back` px behind the hand, the head sits `ln - back` ahead of it.
    splay: 0 tidy .. 1 pressed flat against something."""
    q = local(a, -ang)
    m = p.taper(q((-back, 0))[0], q((ln - back, 0))[0], 1.0, 1.0)
    p.ring(m, POLE[1])
    p.put(m, POLE[4])
    p.put(m & ~R.shift(m, 0, 1), POLE[6])
    h = ln - back
    w = 6.5 + splay * 4.5
    d = 13 - splay * 6
    pts = q((h - 2, -2.6), (h + 3, -4.0), (h + d, -w + bent), (h + d + 1.4, -w * 0.4 + bent), (h + d + 0.4, 0), (h + d + 1.8, w * 0.45 + bent), (h + d, w + bent), (h + 3, 4.0), (h - 2, 2.6))
    b = p.poly(pts)
    p.form(b, CORD, -0.06, radius=5, cuts=(0.2, 0.44, 0.70, 0.98))
    for t in (-0.55, 0.0, 0.5):
        p.put(p.line(q((h + 4, t * 5))[0], q((h + d - 1, w * t + bent))[0]) & b, CORD[3])
    tie = p.poly(q((h, -4), (h + 2.4, -4.4), (h + 2.4, 4.4), (h, 4)))
    p.put(tie & b, OXBLOOD[4])
    p.put(tie & b & ~R.shift(b, 0, 1), OXBLOOD[5])


def _nightcap(p, o, deg, sway=0.0, h=22.0):
    """The cap: a long stocking that hangs the wrong way, up, with a kink and a tassel floating at its end."""
    q = local(o, deg)
    c = [(0, 1), (0.4, -h * 0.35), (-1.6 + sway * 0.4, -h * 0.7), (1.0 + sway, -h)]
    ws = (8.6, 6.4, 3.8, 2.2)
    m = p.blob(q(*[(x - w, y) for (x, y), w in zip(c, ws)], *[(x + w, y) for (x, y), w in zip(c[::-1], ws[::-1])]))
    p.form(m, NIGHT, 0.10, cuts=(0.20, 0.42, 0.72, 0.98))
    U, V = p.xf(o[0], o[1], deg)
    for v in (0.30, 0.55, 0.80):                           # knitted bands
        b = (abs(V - h * v + U * 0.25) < 1.1) & m
        p.put(b, PLUM[4])
        p.put(b & (U > 1), PLUM[5])
    t = q((1.0 + sway, -h - 2.4))[0]
    p.ball(t[0], t[1], 2.9, 2.7, CORD)
    br = p.poly(q((-9, 1.6), (-8.8, -1.8), (8.8, -2.4), (9.2, 1.0)))
    p.form(br, NIGHT, 0.0, radius=2)


def _tenant_head(p, o, deg, eye="open", hot=0.0, sway=0.0, cap=22.0, gape=False, flop=0.0):
    """Long-nosed, side-whiskered; the whiskers stand up as if they hung. o: the chin's root (top of the neck)."""
    q = local(o, deg)
    m = p.blob(q((-7, -4), (-7, -11), (-1, -14), (6, -12), (7.6, -6.5), (7, -1), (3, 2.6), (-2, 1.6)))
    p.form(m, SKIN, 0.02)
    p.put(p.poly(q((-1, -9.6), (8, -9.6), (8, -5.6), (-1, -5.6))) & m, SKIN[1])
    for u in (-0.4, 3.8):
        e = q((u, -8.2))[0]
        if eye == "x":
            p.put(p.rect(math.floor(e[0]) - 1, math.floor(e[1]) + 1, math.floor(e[0]) + 1, math.floor(e[1]) + 1), S_D)
        else:
            p.eye(e[0], e[1], hot, w=2, h=2 if hot < 1 else 3, shut=eye == "shut")
    if gape:
        p.put(p.ell(*q((4.4, 0.2))[0], 2.2, 2.0), INK)
    else:
        p.put(p.line(*q((2.4, 0.4), (6, -0.6))) & m, SKIN[2])
    n = p.blob(q((5.6, -7.0), (8, -6.8), (13.6, -2.6), (13.4, 0.4), (10.4, 0.6), (5, -2.6)))     # the nose
    p.form(n, SKIN, 0.12)
    w = p.poly(q((-6, 0), (-2.4, -2.6), (-3.6, -8), (-6, -13), (-8.6, -15), (-9.4, -10), (-8.8, -3)))   # whiskers on end
    p.form(w, SHIRT, 0.04, radius=3)
    if flop:
        o = q((-0.6, -11.5))[0]
        m = p.blob([(o[0] - 8, o[1] + 1), (o[0] - 6, o[1] - 7), (o[0], o[1] - 11), (o[0] + 8, o[1] - 9), (o[0] + 14, o[1] - 2), (o[0] + 15.5, o[1] + 6 + flop), (o[0] + 12, o[1] + 6 + flop),
                    (o[0] + 9.4, o[1] - 1), (o[0] + 8, o[1] + 2)])
        p.form(m, NIGHT, 0.10, cuts=(0.20, 0.42, 0.72, 0.98))
        for u, v, w, z in ((-1, -12, 1, 1), (8, -10, 5, 0)):
            b = (p.line((o[0] + u, o[1] + v), (o[0] + w, o[1] + z)) | p.line((o[0] + u + 1, o[1] + v), (o[0] + w + 1, o[1] + z))) & m
            p.put(b, PLUM[5])
        p.ball(o[0] + 13.8, o[1] + 9 + flop, 2.4, 3.0, CORD)
        p.form(p.poly(q((-9.4, -10), (-9.2, -13.4), (8.2, -14), (8.6, -10.6))), NIGHT, 0.0, radius=2)
    else:
        _nightcap(p, q((-0.6, -11.5))[0], deg - 4, sway, cap)


def _slipper(p, x, y, deg=0.0, far=False):
    q = local((x, y), deg)
    m = p.blob(q((-4.4, 0), (-4.6, -3.4), (0, -4.2), (5, -3.2), (7.6, -6.6), (9.4, -5.4), (7.8, -0.4), (5, 0)))
    p.form(m, PLUM, -0.14 if far else 0.05, radius=3)
    if not far:
        p.put(p.line(*q((-3.6, -3.2), (1.4, -3.6))) & m, SHIRT[5])


def upstairs(x=31.0, y=0.0, deg=0.0, feet=((-5.0, 0.0, 0.0), (5.0, 0.0, 0.0)), near=(11.0, 12.0), far=(9.0, 4.0), broom=(84.0, 26.0), bend=(1, 1), f=0,
             head=(0.0, 0.0), nod=0.0, hot=0.0, eye="open", sway=0.0, cap=20.0, hem=0.0, puff=0.0, gape=False, splay=0.0, sit=0.0, flop=0.0, tag="upstairs"):
    """x: middle of the soles; y: how far the hips sink (negative = up in the air); near / far: hands from the hunched
    shoulder; broom: (where its head points, how much of the handle lies behind the hand); hem: how the shirt blows back."""
    p = D(64, 80)
    fl = 79.0
    hip = (x - 1, fl - 17 + y)
    q = local(hip, deg)
    sh = q((1, -20))[0]
    nh, fh = (sh[0] + near[0], sh[1] + near[1]), (sh[0] + far[0], sh[1] + far[1])
    # far sleeve and hand
    a = q((4, -19))[0]
    el = ik(a, fh, 9, 9, bend[0])
    p.limb(a, el, 3.0, 2.8, SHIRT, bound=None)
    p.limb(el, fh, 2.8, 2.2, SHIRT)
    p.ball(fh[0], fh[1], 2.6, 2.5, SKIN)
    # bare shins, slippers
    for i, (fx, up, fd) in enumerate(feet):
        a = q((-4 if i == 0 else 3.4, 2 - sit))[0]
        c = (x + fx, fl - up)
        kn = ik(a, (c[0], c[1] - 3), 8, 8, -1)
        r = SKIN
        p.limb(a, kn, 2.4, 2.0, r)
        p.limb(kn, (c[0] - 0.6, c[1] - 3), 2.0, 1.7, r)
        if i == 0:
            m = (p.taper(a, kn, 2.4, 2.0) | p.taper(kn, (c[0] - 0.6, c[1] - 3), 2.0, 1.7))
            p.put(m, SKIN[3])
        _slipper(p, c[0], c[1], fd, i == 0)
    # the nightshirt: a hump, a belly, a scalloped hem
    w = puff
    sm = p.blob(q((6, -24), (10, -17), (11 + w, -7), (12 + w, 3), (9.6 + w, 8.6), (5, 7), (1.4, 9.4), (-3, 7.2), (-7, 9.4 - hem * 0.3), (-12 - w - hem, 7 - hem * 0.8), (-12 - w, -2), (-13, -13),
                  (-9.6, -21), (-2, -26.5)))
    p.form(sm, SHIRT, 0.03, cuts=(0.20, 0.42, 0.66, 0.97))
    U, V = p.xf(hip[0], hip[1], deg)
    for u in (-8.5, -2.5, 3.5):                                      # ticking stripes
        s = (abs(U - u - (V * -0.02) + hem * 0.12 * (V < 0)) < 0.8) & R.erode(sm) & (V < 19)
        p.put(s, PLUM[5] if u > 0 else PLUM[4])
    pk = p.poly(q((2, -4), (8.6, -4), (8.4, 2.4), (5, 3.6), (2, 2.2))) & sm    # a patch on the belly pocket
    p.put(pk, PLUM[4])
    p.put(pk & ~R.shift(pk, 0, 1), PLUM[6])
    _tenant_head(p, q((8 + head[0], -21 + head[1]))[0], deg * 0.6 + nod, eye, hot, sway, cap, gape, flop)
    # collar, broom, near sleeve
    if broom:                                               # it slides through the hand rather than leave the cell
        an, back, ln = broom
        c, w = K.cos(math.radians(an)), abs(K.sin(math.radians(an))) * (7 + 4 * splay)
        room = ((61 - nh[0]) if c > 0 else (nh[0] - 2)) - w
        over = max(0.0, ln - back + 15 - splay * 6 - room / max(abs(c), 0.05))
        _broom(p, nh, an, ln=ln, back=back + over, splay=splay)
    a = q((-4, -18))[0]
    el = ik(a, nh, 10, 10, bend[1])
    m = p.taper(a, el, 4.0, 3.8) | p.taper(el, pol(nh, math.degrees(math.atan2(nh[1] - el[1], el[0] - nh[0])), 2.2), 3.8, 3.4)
    p.form(m, SHIRT, 0.08, cuts=(0.20, 0.42, 0.66, 0.97))
    c0 = p.ell(nh[0], nh[1], 5.2, 5.2) & m
    p.put(c0 & R.dilate(~m & p.ell(nh[0], nh[1], 5, 5)), PLUM[4])
    p.ball(nh[0], nh[1], 2.9, 2.7, SKIN)
    return p.done(True, tag)


def _sweep(p, c, rx, ry, x0, x1):
    """A flat arc of dust and air low over the floor, solid towards x1."""
    X, Y = R.grid(p.w, p.h)
    d = ((X - c[0]) / rx) ** 2 + ((Y - c[1]) / ry) ** 2
    t = ((X - x0) / (x1 - x0)).clip(0, 1)
    m = (d <= 1) & (Y > c[1]) & (X >= x0) & (X <= x1)
    for k, col in ((0.62, CORD[3]), (0.30, CORD[5])):
        p.under(m & (d > 1 - k * t), col)
    return p


def upstairs_frames():
    B = keyed(upstairs)
    s4 = BEAT
    # asleep on its feet, chin on its hands, its hands on the broom
    rest = [B(f=f, x=29, y=(0, 0, 1, 1)[f], near=(15, 4), far=(17, 2), broom=(-90, 3, 24), eye="shut", nod=9 + s4[f], head=(1, (1, 1, 2, 2)[f]), sway=(0, 1, 2, 1)[f],
              puff=(0, 0.5, 1, 0.5)[f], cap=22, feet=((-4, 0, 0), (3, 0, 0))) for f in range(4)]
    idle = [B(f=f, x=29, y=(0, 0, 1, 1)[f], near=(13, 11), far=(17, 16 - (0, 0, 1, 1)[f]), broom=(-58, 19, 35 + s4[f] * 0.5), sway=(0, 1.5, 3, 1.5)[f], hem=s4[f] * 0.5) for f in range(4)]
    walk = []
    for f in range(6):                                          # a shuffle: the slippers hardly leave the floor
        a = 2 * math.pi * f / 6
        ft = tuple((bx + 6 * K.cos(a + d), max(0.0, K.sin(a + d)) * 3, -8 * max(0.0, K.sin(a + d))) for bx, d in ((-1, 0), (0, math.pi)))
        walk.append(B(f=f, x=28, y=abs(K.cos(a)), deg=4, feet=ft, near=(12 + K.cos(a), 10), far=(17 - K.cos(a), 14), broom=(-50 + 4 * K.sin(a), 18, 34), sway=-3 + 2 * K.sin(a - 1), hem=1.5 + K.sin(2 * a)))
    # a: the broom goes back low behind it, the whole tenant wound up
    aw = [B(x=33, y=1, deg=-3, near=(4, 15), far=(12, 6), broom=(222, 26, 40), sway=2, hot=0.4),
          B(x=37, y=3, deg=-8, near=(-3, 14), far=(4, 12), broom=(200, 28, 43), sway=5, feet=((-8, 0, 0), (7, 0, 0)), hot=0.6, hem=-2),
          B(x=40, y=5, deg=-13, near=(-7, 11), far=(0, 12), broom=(188, 30, 44), sway=8, feet=((-9, 0, 0), (9, 4, -20)), hot=1.0, hem=-3)]
    a = [_sweep(B(x=22, y=7, deg=20, near=(12, 13), far=(4, 14), broom=(-10, 24, 40), feet=((-9, 0, 0), (12, 0, 0)), sway=-7, hem=5, hot=1.0, gape=True, cap=19), (24, 62), 38, 16, 2, 61),
         _sweep(B(x=23, y=7, deg=18, near=(14, 9), far=(6, 13), broom=(12, 24, 39), feet=((-9, 0, 0), (12, 0, 0)), sway=-5, hem=4, splay=0.5, hot=0.6, gape=True, cap=19), (26, 60), 35, 18, 34, 61),
         B(x=24, y=6, deg=13, near=(13, 6), far=(6, 12), broom=(24, 24, 38), feet=((-8, 0, 0), (11, 0, 0)), sway=0, hem=1, cap=21)]
    # b: one knee to its chin, the broom held across over its head
    bw = [B(x=30, y=0, deg=-2, near=(12, 0), far=(14, -2), broom=(30, 18, 34), feet=((-3, 0, 0), (8, 5, 10)), sway=1, hot=0.4),
          B(x=29, y=-1, deg=-6, near=(13, -10), far=(16, -12), broom=(14, 24, 40), feet=((-1, 0, 0), (13, 11, 14)), sway=2, hot=0.6, bend=(1, -1)),
          B(x=28, y=-2, deg=-11, near=(14, -17), far=(18, -18), broom=(4, 32, 46), feet=((0, 0, 0), (17, 17, 18)), sway=5, hot=1.0, bend=(1, -1), hem=2, cap=18)]
    b = [B(x=30, y=7, deg=9, near=(14, 8), far=(16, 6), broom=(20, 28, 40), feet=((-7, 0, 0), (9, 0, 0)), sway=-3, puff=3, hot=1.0, gape=True, cap=25),
         B(x=30, y=5, deg=6, near=(14, 7), far=(16, 5), broom=(26, 28, 40), feet=((-7, 0, 0), (9, 0, 0)), sway=2, puff=2, hot=0.6, gape=True, cap=22),
         B(x=30, y=2, deg=2, near=(14, 9), far=(16, 8), broom=(34, 26, 38), feet=((-6, 0, 0), (7, 0, 0)), sway=3, puff=1)]
    b = [_puffs(p, 30, 79, 17 + 4 * k, 3.4 - k, k) if k < 2 else p for k, p in enumerate(b)]
    # c: down on its haunches, shirt filling like a sail, cap pulled long towards the ceiling
    cw = [B(x=30, y=4, near=(14, 4), far=(15, 10), broom=(66, 26, 38), feet=((-7, 0, 0), (7, 0, 0)), cap=22, puff=1, hot=0.4),
          B(x=30, y=9, deg=5, near=(16, 6), far=(17, 11), broom=(80, 20, 38), feet=((-10, 0, 0), (8, 0, 0)), cap=25, puff=3, hot=0.6, hem=1),
          B(x=29, y=13, deg=8, near=(18, 7), far=(18, 11), broom=(88, 14, 44), feet=((-12, 0, 0), (9, 0, 0)), cap=30, puff=5, hot=1.0, hem=2, head=(-1, 1))]
    c = [B(x=30, y=-13, deg=6, near=(12, 14), far=(13, 8), broom=(-90, 22, 41), feet=((-9, 15, 40), (-3, 10, 34)), cap=13, sway=-1, puff=1, hem=-3, hot=1.0, gape=True, head=(0, 4)),
         B(x=30, y=-5, deg=8, near=(12, 14), far=(13, 8), broom=(-90, 22, 39), feet=((-10, 7, 30), (3, 3, 10)), cap=17, sway=1, puff=2, hem=-3, splay=1.0, hot=0.6, gape=True, head=(0, 2)),
         B(x=29, y=5, deg=12, near=(15, 11), far=(14, 5), broom=(-84, 26, 37), feet=((-8, 0, 0), (8, 0, 0)), cap=20, sway=4, puff=3, splay=1.0),
         B(x=29, y=2, deg=6, near=(14, 10), far=(14, 5), broom=(-80, 26, 40), feet=((-6, 0, 0), (6, 0, 0)), cap=22, sway=2, puff=1, splay=0.5)]
    c[1] = _puffs(c[1], 44, 79, 11, 3.0, 1)
    # spent: sat down on the floor, legs out, the cap for once hanging as caps do
    tired = [B(f=f, x=25, y=9 + (0, 0, 1, 1)[f] * 0.6, deg=-2 + s4[f], near=(-2, 18), far=(17, 13), broom=(-160, 12, 20), feet=((21, 0, -50), (26, 0, -62)), sit=5, head=(1, 2 + (0, 1, 1, 0)[f]), nod=12, flop=1 + s4[f] * 0.5,
               eye="shut", gape=f in (1, 2), puff=2 + s4[f] * 0.5) for f in range(4)]
    hurt = [B(x=29, y=1, deg=-18, near=(14, -4), far=(12, -8), broom=(58, 18, 32), feet=((-4, 0, 0), (9, 5, -20)), eye="x", sway=8, hem=-3, gape=True, bend=(1, -1), cap=17),
            B(x=30, y=1, deg=-9, near=(14, 4), far=(13, 0), broom=(44, 20, 34), feet=((-4, 0, 0), (7, 2, -8)), eye="x", sway=5, hem=-1, gape=True, cap=21)]

    def shirt(p, o, d, k):                                      # nobody in it any more
        q = local((o[0], 79))
        k = min(k, 2)
        h = (17, 9, 6)[k]
        m = p.blob(q((-17 - k, 0), (-15 - k, -h * 0.5), (-7, -h * 0.75), (-1, -h), (6, -h * 0.7), (13, -h * 0.62), (18 + k, -2), (17 + k, 0)))
        p.form(m, SHIRT, 0.02, radius=5, cuts=(0.20, 0.42, 0.66, 0.97))
        for u, v in ((-9, -4), (0, 1), (8, 5)):
            p.put(p.line(q((u, -h * 0.8))[0], q((v * 1.6, 0))[0]) & R.erode(m), PLUM[5 if u > 0 else 4])

    pieces = [(shirt, (30, 70, 0), (30, 70, 0), 0),
              (lambda p, o, d, k: _slipper(p, o[0], o[1], d), (20, 79, 0), (12, 79, 0), 3), (lambda p, o, d, k: _slipper(p, o[0], o[1], d), (38, 79, 0), (46, 79, -14), 6),
              (lambda p, o, d, k: _broom(p, o, d, 30, 14), (38, 58, -28), (24, 74, -4), 6),
              (lambda p, o, d, k: _nightcap(p, o, d, (0, 4, 8, 8)[k], 20), (38, 44, 20), (26, 71, -62), 9)]
    # it has kept everybody up long enough: a stretch, a yawn, it sits down, it nods; and then there is nobody in the shirt
    sits = dict(x=25, near=(-2, 18), far=(17, 13), broom=(-160, 12, 20), feet=((21, 0, -50), (26, 0, -62)), sit=5, eye="shut", puff=2)
    death = told(B, B(x=30, y=0, deg=-24, near=(14, -10), far=(12, -12), broom=(74, 18, 32), feet=((-3, 1, 0), (10, 9, -30)), eye="x", sway=9, hem=-4, gape=True, bend=(1, -1), cap=18), 0.6,
                 B(x=30, y=-1, deg=-8, near=(10, -12), far=(13, -14), broom=(78, 20, 32), feet=((-5, 0, 0), (5, 0, 0)), eye="shut", sway=3, gape=True, bend=(1, -1), nod=-10), B(x=30, y=-1.4, deg=-10, near=(9, -13), far=(12, -15), broom=(80, 20, 32), feet=((-5, 0, 0), (5, 0, 0)), eye="shut", sway=4, gape=True, bend=(1, -1), nod=-14),
                 B(x=28, y=5, deg=2, near=(10, 10), far=(12, 12), broom=(-30, 16, 28), feet=((2, 0, 0), (12, 0, -10)), eye="shut", sway=1, puff=1, nod=4), B(**sits, y=9, deg=-2, head=(1, 2), nod=12, flop=1), B(**sits, y=9.6, deg=1, head=(1, 3), nod=16, flop=1.5), B(**sits, y=10, deg=4, head=(2, 5), nod=24, flop=1.8),
                 *tumble(64, 80, pieces, "upstairs.death", (((38, 48),), ((39, 32),), ((40, 14),)), steps=(0.35, 0.72, 1.0, 1.0)))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired),
            ("hurt", hurt), ("death", death)], 32, dict(near=(6.0, 12.0), far=(4.0, 15.0), feet=((-3.0, 0.0, 0.0), (3.0, 0.0, 0.0))),
                   (dict(nod=18.0, y=3.0, head=(1.0, 1.0)),
                    dict(nod=24.0, y=4.0, head=(2.0, 1.0), eye="shut"),
                    dict(nod=-8.0, far=(15.0, -6.0), y=0.0, gape=True),
                    dict(nod=-10.0, far=(18.0, -2.0), y=0.0, gape=True)), whole=("c", "c_windup"))


def upstairs_plaster_fx():
    """What its stamping shakes loose: the marked spot, then a cake of ceiling plaster, laths and all."""
    warn = []
    for f in range(2):
        p = D(24, 24)
        _warm(p, 12, 23, 11, f + 1, 3)
        for k in range(2 + f):                            # crumbs announcing the rest
            x, y = ((8, 6), (15, 10), (11, 15))[k]
            p.put(p.rect(x, y + f * 2, x + 1, y + 1 + f * 2), EMBER[4])
        warn.append(p)
    fall = []
    p = D(24, 24)
    for x, l in ((6, 6), (12, 4), (17, 7)):
        p.put(p.rect(x, 1, x, l), CORD[4])
    p.block([(3, 9), (8, 6), (15, 7), (21, 9), (20, 15), (15, 19), (12, 16), (7, 18), (4, 14)], SHIRT, radius=3)
    p.put(p.line((8, 11), (12, 13)) | p.line((12, 13), (15, 11)), SHIRT[2])
    p.put(p.rect(5, 13, 9, 14), POLE[4])
    fall.append(p.done(False, "upstairs_plaster"))
    p = D(24, 24)
    for pts in ([(2, 23), (1, 17), (6, 13), (10, 16), (9, 23)], [(9, 23), (9, 14), (14, 9), (18, 14), (16, 23)], [(16, 23), (17, 17), (21, 15), (22, 23)]):
        p.block(pts, SHIRT, radius=3)
    for x, y in ((4, 8), (12, 3), (19, 8)):
        p.under(p.rect(x, y, x + 1, y + 1), SHIRT[5])
    fall.append(p.done(True, "upstairs_plaster"))
    p = D(24, 24)
    for x, w, h in ((5, 4, 4), (12, 5, 6), (19, 3, 3)):
        p.block([(x - w, 23), (x - w + 1, 23 - h * 0.7), (x, 23 - h), (x + w - 1, 23 - h * 0.6), (x + w, 23)], SHIRT, radius=2)
    p.under(p.rect(8, 12, 9, 13) | p.rect(16, 13, 17, 14), SHIRT[4])
    fall.append(p.done(True, "upstairs_plaster"))
    return [("warn", warn), ("fall", fall)]


# --- The Linewalker (96x80, box 18x50) -----------------------------------------------------------
def _lead_bob(p, x, y, s=1.0, deg=0.0, hot=False):
    """A lead bob hanging from (x, y)."""
    q = local((x, y), deg, s, s)
    m = p.poly(q((-1.4, 0), (1.4, 0), (3.8, 2.6), (3.6, 5.4), (0.6, 10.6), (-0.6, 10.6), (-3.6, 5.4), (-3.8, 2.6)))
    p.form(m, LEAD, 0.06)
    b = p.line(*q((-4, 3.6), (4, 3.6))) & m
    p.put(b, S_C if hot else PEWTER[6])


def _pole(p, c, ang, half=42.0, scale=1.0, swing=0.0, ends=(True, True), sag=3.0, hot=False):
    """The balancing pole about its middle c: bowed by the bobs at its ends. scale: how much of it is seen (it turns
    towards us); swing: how the bobs swing out."""
    h = half * scale
    q = local(c, -ang)
    n = 12
    pts = [((i / n * 2 - 1) * h, sag * (i / n * 2 - 1) ** 2) for i in range(n + 1)]
    P = q(*pts)
    m = None
    for a, b in zip(P, P[1:]):
        t = p.cap(a, b, 0.95)
        m = t if m is None else m | t
    for e, on in ((P[0], ends[0]), (P[-1], ends[1])):
        if on:
            sg = 1 if e[0] >= c[0] else -1
            b = (e[0] + swing * sg, e[1] + 3)
            p.cord([e, b])
            _lead_bob(p, b[0], b[1], 1.0 if scale > 0.3 or sg > 0 else 0.8, -swing * sg * 5, hot)
    p.ring(m, POLE[1])
    p.put(m, POLE[4])
    p.put(m & ~R.shift(m, 0, 1), POLE[6])
    for t in (0.3, 0.72):                                  # whippings of red thread
        for g in (-t, t):
            a = q((g * h, sag * t * t))[0]
            p.put(p.ell(a[0], a[1], 1.7, 1.7) & m, OXBLOOD[4])
    return P


def _hose(p, a, kn, b, far, ph=0):
    """A long striped stocking and its pointed slipper, standing on the point at b."""
    up, lo = p.taper(a, kn, 3.0, 2.2), p.taper(kn, b, 2.2, 1.2)
    m = up | lo
    p.ring(m, OXBLOOD[1])
    X, Y = R.grid(p.w, p.h)
    d = []
    for o, e, off in ((a, kn, 0.0), (kn, b, math.hypot(kn[0] - a[0], kn[1] - a[1]))):
        l = math.hypot(e[0] - o[0], e[1] - o[1]) or 1.0
        d.append(((X - o[0]) * (e[0] - o[0]) + (Y - o[1]) * (e[1] - o[1])) / l + off)
    for part, t in ((up, d[0]), (lo & ~up, d[1])):
        band = ((t + ph) % 6) < 3
        p.put(part & band, OXBLOOD[2 if far else 4])
        p.put(part & ~band, CORD[3 if far else 5])
    if not far:
        sh = m & ~R.shift(m, 1, 0)                         # the back edge lies in shadow
        for col, dk in ((OXBLOOD[4], OXBLOOD[3]), (CORD[5], CORD[4])):
            k = (p.rgba == col).all(axis=-1) & sh
            p.put(k, dk)


def _toe(p, b, ang, far):
    """A slipper drawn out to a point; ang: where the point aims (0 = ahead, -90 = down)."""
    q = local(b, -ang)
    m = p.poly(q((-6.4, -2.2), (-3, -2.8), (2, -1.4), (5.4, 0), (2, 1.2), (-3, 2.2), (-6.4, 1.8)))
    p.form(m, NIGHT, -0.1 if far else 0.12, radius=2)


def linewalker(x=48.0, deg=0.0, hip=(0.0, -27.0), toe=(0.0, 0.0), free=(9.0, 12.0, -60.0), bend=(-1, -1), pole=(2.0, -30.0, 0.0), scale=1.0, swing=0.0, hands=13.0, f=0, eye="open", hot=0.0,
               head=(0.0, 0.0), flat=False, tilt=0.0, ends=(True, True), sag=3.0, ring=None, over=False, tag="linewalker"):
    """x: where its toe stands; hip: from the toe; deg: how the trunk leans; free: (x, height, slipper's aim) of the other
    foot; pole: (x, y from the floor, angle); hands: how far apart they hold it."""
    p = D(96, 80)
    fl = 79.0
    o = (x + hip[0], fl + hip[1])
    q = local(o, deg)
    t = (x + toe[0], fl - toe[1])
    fr = (x + free[0], fl - free[1])
    pc = [x + pole[0], fl + pole[1]]
    for sg in (-1, 1):                                     # the bobs stay inside the cell and off the floor
        e = local((0, 0), -pole[2])((sg * 42 * scale, sag))[0]
        side = sg * (e[0] if e[0] else 1) > 0
        k = pc[0] + e[0] + (swing + 4 if e[0] > 0 else -swing - 4)
        if (e[0] > 0 and k > 90) or (e[0] < 0 and k < 5):
            over_ = k - (90 if e[0] > 0 else 5)
            if abs(over_) > 3 or not side:
                scale -= (abs(over_) - 3) / 84
            pc[0] -= max(-3, min(3, over_))
        pc[1] -= max(0.0, pc[1] + e[1] + 14 - 78)
    if ring:
        ring(p, True)
    # far arm to the back of the pole
    hs = local(pc, -pole[2])((-hands * max(scale, 0.35), 0), (hands * max(scale, 0.35), 0))
    fs, ns = q((4.6, -14))[0], q((-4.6, -14))[0]
    if hs[0][0] > hs[1][0]:
        hs = hs[::-1]
    fh, nh = hs[1], hs[0]
    # legs: the free one is the far one
    a = q((2.2, -1))[0]
    kn = ik(a, fr, 17, 17, bend[1])
    _hose(p, a, kn, fr, True)
    _toe(p, fr, free[2], True)
    a = q((-1.6, -1))[0]
    tt = (t[0], t[1] - (1.5 if flat else 5.5))
    kn = ik(a, tt, 14.4, 14.4, bend[0])
    _hose(p, a, kn, tt, False)
    _toe(p, (t[0] - (0 if flat else 0.4), t[1] - (2.0 if flat else 5.0)), 0 if flat else -86, False)

    def arm(sh, h, far):
        el = ik(sh, h, 9.5, 9.5, -1 if far else 1)
        r_ = NIGHT if far else PLUM
        p.limb(sh, el, 3.1, 2.4, r_)
        p.limb(el, h, 2.2, 1.7, r_)

    if not over:
        _pole(p, pc, pole[2], 42, scale, swing, ends, sag, hot >= 1)
    arm(fs, fh, True)
    p.ball(fh[0], fh[1], 2.2, 2.2, PEWTER)
    # slashed trunks, narrow doublet, lead buttons, a stiff ruff
    m = p.blob(q((-6.4, 3), (-7.6, -1), (-4, -4.6), (4, -4.6), (7.6, -1), (6.4, 3), (0, 4)))
    p.form(m, PLUM, -0.04)
    for u in (-4.2, 0.2, 4.6):
        p.put(p.line(*q((u * 0.7, -3.4), (u, 2.4))) & R.erode(m), CORD[4])
    m = p.blob(q((-3.6, -3), (-5.4, -9), (-6.4, -15.4), (0, -18), (6.4, -15.4), (6.0, -9), (3.8, -3)))
    p.form(m, PLUM, 0.06)
    p.put(p.line(*q((-3.6, -3.6), (3.8, -3.6))) & m, OXBLOOD[4])
    for v in (-14, -10.4, -6.8):
        c = q((2.2, v))[0]
        p.put(p.rect(math.floor(c[0]), math.floor(c[1]), math.floor(c[0]) + 1, math.floor(c[1]) + 1) & m, PEWTER[5])
    h = local(q((head[0], -18))[0], deg + tilt)
    c = h((0.6, -8 + head[1]))[0]
    m = p.blob(h((-8.6, -0.8), (-4.4, -2.6), (4.8, -2.8), (9.2, -1.2), (8.6, 1.8), (3, 3.0), (-3.6, 3.0), (-8.2, 1.8)))
    p.form(m, CORD, 0.02, radius=2, cuts=(0.2, 0.42, 0.66, 0.97))
    for u in (-5.4, -1.8, 1.8, 5.4):
        p.put(p.line(*h((u * 0.75, -1.6), (u, 2))) & R.erode(m), CORD[3])
    # the head: a pale ball in a tight night cap; for an eye, one star
    m = p.ell(c[0], c[1], 7.4, 7.2)
    p.form(m, BONE_, 0.06)
    q2 = local(c, deg + tilt)
    cap = m & p.blob(q2((-9, 5), (-8, -8), (0, -9), (8, -8), (3.4, -5.2), (-1.6, -3.4), (-4.2, 1.4), (-5.0, 8)))
    p.put(cap, NIGHT[3])
    p.put(cap & R.dilate(m & ~cap), NIGHT[2])
    p.put(cap & p.ell(*q2((0.5, -5.4))[0], 4.4, 1.6), NIGHT[4])
    kb = q2((-1.6, -7.6))[0]
    p.ball(kb[0], kb[1], 2.0, 1.8, PEWTER)
    e = q2((2.6, 0.6))[0]
    ex, ey = math.floor(e[0]), math.floor(e[1])
    if eye == "shut":
        p.put(p.rect(ex - 2, ey + 1, ex + 2, ey + 1), NIGHT[2])
    elif eye == "x":
        p.put(p.line((ex - 1, ey - 1), (ex + 1, ey + 1)) | p.line((ex - 1, ey + 1), (ex + 1, ey - 1)), NIGHT[2])
    else:
        X, Y = R.grid(p.w, p.h)
        d = np.abs(X - ex - 0.5) + np.abs(Y - ey - 0.5)
        p.put(p.ell(ex + 0.5, ey + 0.5, 3.9, 3.9) & m, NIGHT[2])
        p.put(d <= (3 if hot >= 1 else 2), S_C if hot > 0.3 else S_M)
        p.put(d <= (2 if hot >= 1 else 1), S_W if hot > 0.3 else S_C)
    if over:
        _pole(p, pc, pole[2], 42, scale, swing, ends, sag, hot >= 1)
        p.ball(fh[0], fh[1], 2.2, 2.2, PEWTER)
    arm(ns, nh, False)
    p.ball(nh[0], nh[1], 2.4, 2.4, BONE_)
    if ring:
        ring(p, False)
    return p.done(True, tag)


BONE_ = ramp("2c2444", "6a5a78", "a294a6", "d2c8c6", "efe8d8", "fbf6e8")


def _whirl(cx, cy, rx, ry, a0, a1, w=0.34):
    """The air a level pole cuts: an arc of a flat ellipse, thickest at a1. ring(p, True) draws the half behind."""
    def draw(p, back):
        X, Y = R.grid(p.w, p.h)
        u, v = (X - cx) / rx, (Y - cy) / ry
        d = np.sqrt(u * u + v * v)
        an = np.degrees(np.arctan2(v, u)) % 360
        t = ((an - a0) % 360) / (a1 - a0)
        m = (d <= 1) & (d > 1 - w * t) & (t <= 1) & p.rect(2, 2, p.w - 3, p.h - 2)
        m &= (Y < cy) if back else (Y >= cy)
        p.under(m, CORD[3] if back else CORD[4])
    return draw


def linewalker_frames():
    B = keyed(linewalker)
    s4 = BEAT
    sw = (0, 1, 0, -1)
    rest = [B(f=f, hip=(sw[f] * 0.7, -36), deg=sw[f] * 1.2, free=(5, 15, -80), bend=(-1, -1), pole=(1, -41, sw[f] * 1.5), swing=sw[f] * 0.6, eye="shut", head=(1, 1), tilt=10 + s4[f] * 2, sag=4) for f in range(4)]
    idle = [B(f=f, hip=(sw[f] * 1.5, -35 + (0, 0.6, 0, 0.6)[f]), deg=sw[f] * 3, free=(11 + sw[f] * 1.5, 9 + (0, 1, 0, 1)[f], -35), pole=(3, -40, -sw[f] * 4), swing=-sw[f] * 1.2) for f in range(4)]
    walk = []
    for f in range(6):                                     # foot before foot, as if the floor were a line
        a = 2 * math.pi * f / 6
        n, fr = (K.cos(a) * 9, max(0.0, K.sin(a)) * 7), (K.cos(a + math.pi) * 9, max(0.0, K.sin(a + math.pi)) * 7)
        walk.append(B(f=f, hip=(1, -33 - abs(K.sin(a)) * 1.5), deg=3, toe=n, free=(fr[0], fr[1] + 3, -50), pole=(4, -39, 5 * K.sin(a)), swing=-1 + K.cos(a), tilt=-2))
    # a: wound up like a spring, the pole turned end on behind its hips
    aw = [B(hip=(-2, -31), deg=-5, free=(9, 5, -30), pole=(-2, -30, 14), scale=0.75, hot=0.4),
          B(hip=(-3, -25), deg=-10, free=(12, 3, -20), pole=(-6, -24, 30), scale=0.7, swing=1, hot=0.6, over=True),
          B(hip=(-3, -19), deg=-15, free=(17, 2, -10), pole=(-7, -28, 34), scale=0.74, swing=2, hot=1.0, over=True)]
    a = [B(hip=(1, -27), deg=8, free=(-15, 8, 200), pole=(0, -23, 0), swing=2, hot=1.0, sag=1, over=True, ring=_whirl(48, 58, 45, 13, 170, 358)),
         B(hip=(1, -27), deg=6, free=(-14, 9, 200), pole=(1, -23, -5), scale=0.62, swing=3, hot=0.6, sag=2, over=True, ring=_whirl(48, 58, 45, 12, 20, 200, 0.26)),
         B(hip=(0, -31), deg=2, free=(-10, 10, 220), pole=(2, -29, 5), scale=0.9, swing=2, over=True)]
    # b: one end of the pole cocked far back over the shoulder, a leg thrown out in front
    bw = [B(hip=(-1, -34), deg=-5, free=(13, 14, 10), pole=(0, -41, -22), swing=1, hot=0.4),
          B(hip=(-2, -33), deg=-12, free=(20, 20, 20), pole=(-2, -43, -46), scale=0.85, swing=2, hot=0.6, over=True),
          B(hip=(-3, -32), deg=-20, free=(25, 26, 30), pole=(-6, -43, -62), scale=0.76, swing=3, hot=1.0, over=True)]
    b = [B(x=46, hip=(4, -30), deg=20, free=(-14, 10, 215), pole=(9, -35, 24), scale=0.92, swing=4, ends=(True, False), hot=1.0, over=True),
         B(x=46, hip=(4, -30), deg=16, free=(-13, 10, 215), pole=(8, -35, 10), scale=0.92, swing=3, ends=(True, False), hot=0.6, over=True),
         B(x=47, hip=(1, -32), deg=6, free=(-8, 10, 230), pole=(4, -37, -4), swing=1, ends=(True, True))]
    # c: right down on one heel, the other leg out level, the pole held high; then it goes round and round
    cw = [B(hip=(-2, -26), deg=6, free=(14, 6, 5), pole=(2, -49, 0), hot=0.4, flat=True, over=True),
          B(hip=(-4, -17), deg=10, free=(20, 5, 0), pole=(1, -49, 0), hot=0.6, flat=True, over=True, sag=5),
          B(hip=(-6, -12), deg=14, free=(22, 4, 0), pole=(0, -47, 0), hot=1.0, flat=True, over=True, sag=8)]
    c = [B(hip=(1, -35), deg=6, free=(9, 16, -70), pole=(2, -28, 6), scale=(1.0, 0.6, 0.9, 0.5)[k], swing=4, sag=0, hot=1.0 if k % 2 == 0 else 0.6, over=k < 2, hands=9,
           ring=_whirl(49, 53, 45, 10, (170, 80, 350, 260)[k], (358, 270, 538, 450)[k], 0.3)) for k in range(4)]
    # spent: propped on its pole like an old man on a stick
    tired = [B(f=f, x=40, hip=(-1, -24 + s4[f] * 0.5), deg=26 + s4[f], toe=(-4, 0), free=(8, 2, 0), bend=(-1, -1), flat=True, pole=(19, -39, 84), scale=0.72, hands=5, swing=0.5, eye="shut", head=(2, 1 + s4[f] * 0.5),
               tilt=20, over=True, sag=1) for f in range(4)]
    lean = [B(f=f, x=42, hip=(12 + sw[f], -30), deg=38 + sw[f] * 3, free=(-13 - sw[f], 14 + (0, 2, 0, 2)[f], 200), bend=(1, 1), pole=(14, -44, -16 + sw[f] * 6), swing=2 + sw[f], scale=0.86, hands=12, tilt=-24, hot=0.4) for f in range(4)]
    hurt = [B(x=50, hip=(-5, -32), deg=-20, free=(12, 12, 20), pole=(-2, -43, 24), swing=5, eye="x", tilt=-12, scale=0.9), B(x=49, hip=(-3, -33), deg=-10, free=(11, 9, 0), pole=(0, -41, 12), swing=3, eye="x", tilt=-6)]

    def dropped(p, at, turn):
        """The weight that came off the far end, on its way to the floor."""
        _lead_bob(p, *at, 1.0, turn)
        return p

    def half(sg, bob=True):
        def draw(p, o, d, k):
            q = local(o, d)
            m = p.taper(q((-18, 0))[0], q((18, 0))[0], 0.95, 0.95)
            p.ring(m, POLE[1])
            p.put(m, POLE[4])
            p.put(m & ~R.shift(m, 0, 1), POLE[6])
            e = q((18 * sg, 0))[0]
            if bob:
                _lead_bob(p, e[0], min(e[1], 68), 1.0, (0, -40 * sg, -84 * sg, -84 * sg)[k])
        return draw

    def leg(p, o, d, k):
        q = local(o, d)
        a = q((-11, 0), (0, -3 + k), (11, 0))
        _hose(p, *a, False)
        _toe(p, q((13, 0))[0], -d, False)

    def trunk(p, o, d, k):
        q = local(o, d)
        p.form(p.blob(q((-8, 5), (-9, 0), (-3, -5), (6, -6), (10, -1), (9, 5), (0, 6))), PLUM, 0.05)
        p.put(p.line(*q((-3, -3), (-2, 4))), OXBLOOD[4])

    def ruff(p, o, d, k):
        m = p.blob(local(o, d)((-9, 0), (-4, -2.8), (5, -2.8), (9, 0), (4, 2.8), (-4, 2.8)))
        p.form(m, CORD, 0.02, radius=2)

    def ball(p, o, d, k):
        m = p.ell(o[0], o[1], 6.8, 6.8)
        p.form(m, BONE_, 0.04)
        q = local(o, d)
        cap = m & p.blob(q((-9, 5), (-8, -8), (0, -9), (8, -7), (3.4, -4.4), (-0.6, -2.2), (-3.2, 2.4), (-4.4, 8)))
        p.put(cap, NIGHT[3])
        e = q((3.2, 0.6))[0]
        p.put((p.line((e[0] - 1, e[1] - 1), (e[0] + 1, e[1] + 1)) | p.line((e[0] - 1, e[1] + 1), (e[0] + 1, e[1] - 1))) & m, NIGHT[2])

    pieces = [(half(-1), (32, 62, 14), (28, 76, 3), 3), (leg, (52, 70, 10), (54, 74, 2), 2), (half(1), (65, 56, -14), (67, 75, -5), 7), (leg, (44, 70, -10), (40, 75, 176), 3),
              (trunk, (47, 60, 20), (47, 72, 40), 2), (ruff, (51, 50, 20), (56, 70, -14), 6), (ball, (55, 44, 20), (68, 71, 130), 9)]
    # once over to this side, once to that, and there it is: still, on one toe. Then one of the weights comes off
    still = dict(x=48, hip=(0, -34), toe=(0, 0), free=(9, 15, -70), swing=0, hands=12, scale=0.96)
    gone = [pieces[0], pieces[1], (half(1, False), *pieces[2][1:]), *pieces[3:]]
    death = told(B, B(x=52, hip=(-7, -31), deg=-32, free=(12, 22, 40), pole=(-6, -49, 34), swing=6, eye="x", tilt=-18, scale=0.8, bend=(1, -1)),
                 B(x=46, hip=(7, -29), deg=24, free=(-9, 14, 210), pole=(9, -38, -22), swing=4, eye="x", tilt=12, scale=0.88, bend=(1, 1)), B(x=49, hip=(-3, -33), deg=-10, free=(11, 15, 10), pole=(-1, -42, 10), swing=2, eye="x", tilt=-6, scale=0.92),
                 B(**still, deg=0, pole=(0, -41, 0), eye="shut"), B(**still, deg=1, pole=(0, -41, -1), eye="shut"), dropped(B(**still, deg=-3, pole=(0, -41, 7), eye="open", ends=(True, False)), (88, 42), 12),
                 dropped(B(x=48, hip=(-7, -30), deg=-26, free=(15, 20, 30), pole=(-9, -42, 40), eye="x", tilt=-14, scale=0.82, hands=12, ends=(True, False), bend=(1, -1)), (89, 62), 40), B(x=46, hip=(-5, -14), deg=-34, free=(16, 4, 10), flat=True, pole=(-8, -22, 26), eye="x", tilt=-18, scale=0.84, ends=(True, False), head=(-2, 1)),
                 *tumble(96, 80, gone, "linewalker.death", (((48, 40),), ((50, 24),), (), ()), steps=(0.5, 0.8, 1.0, 1.0), before=lambda p, k: _lead_bob(p, 86, 75, 1.0, 84)))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired),
            ("lean", lean), ("hurt", hurt), ("death", death)], 48, dict(deg=0.0, free=(4, 3, -50), hands=8.0),
                   (dict(free=(16, 4, -14), deg=4.0, hip=(-2.0, -34.0)),
                    dict(free=(17, 2, -6), deg=6.0, hip=(-2.0, -33.0), pole=(3, -39, 7)),
                    dict(free=(11, 14, -60), deg=-8.0, hip=(1.0, -35.6), pole=(3, -41, -13)),
                    dict(free=(10, 11, -46), deg=5.0, pole=(3, -40, 9))))


def linewalker_bob_fx():
    """A lead bob let go, turning end over end, starlight on the ring round its shoulders."""
    out = []
    for f in range(3):
        p = D(16, 16)
        d = -90 + f * 120
        c = local((8, 8), d)((0, -5.2))[0]
        _lead_bob(p, c[0], c[1], 1.05, d, True)
        t = local((8, 8), 0)((-6, (-1, 2, 0)[f]))[0]
        p.under(p.rect(t[0] - 1, t[1], t[0] + 1, t[1]), S_M)
        out.append(p.done(False, "linewalker_bob"))
    return [("fly", out)]


# --- Deadweight (80x80, box 40x42, hung by its ring) ----------------------------------------------
RING = (40.0, 7.0)           # where the chain holds it, in every row but the last frames of the death


def _dw_face(p, q, lid, hot, mouth, frown, look, x_eye=False):
    """A sleepy face cast into the lead. lid: 1 shut .. 0 wide."""
    P = lambda *a: q(*a)
    # pouches under the eyes, then the sockets
    for u, w in ((-3.6, 5.4), (11.6, 4.6)):
        m = p.poly(P((u - w, 21.6), (u - w * 0.4, 19.4), (u + w * 0.6, 19.4), (u + w, 21.6), (u + w * 0.8, 27.4), (u, 29.4), (u - w * 0.8, 27.4)))
        p.form(m, LEAD, 0.10, radius=3)
        s_ = p.poly(P((u - w + 1, 22), (u + w - 1, 22), (u + w - 1.6, 26.2), (u - w + 1.6, 26.2)))
        p.put(s_, INK)
        if x_eye:
            c = P((u + look, 24.4))[0]
            c = (math.floor(c[0]), math.floor(c[1]))
            p.put((p.line((c[0] - 1, c[1] - 1), (c[0] + 1, c[1] + 1)) | p.line((c[0] - 1, c[1] + 1), (c[0] + 1, c[1] - 1))) & s_, S_D)
        elif lid < 0.95:
            e = p.poly(P((u + look - 2.2, 22), (u + look + 2.4, 22), (u + look + 2.4, 26.2), (u + look - 2.2, 26.2))) & s_
            p.put(e, S_W if hot >= 1 else S_C if hot > 0.3 else S_M)
        if not x_eye:                                          # a heavy lid, its edge a fold of metal
            b = 21.4 + lid * 4.8
            l_ = p.poly(P((u - w + 0.4, 20.6), (u + w - 0.4, 20.6), (u + w - 0.8, b), (u - w + 0.8, b)))
            p.put(l_, LEAD[4])
            p.put(l_ & ~R.shift(l_, 0, -1), LEAD[2])
            p.put(l_ & ~R.shift(l_, 0, 1), LEAD[5])
    f_ = frown
    br = p.blob(P((-10.4, 20.4 - f_), (-9, 17.0 - f_), (-3, 16.4), (3.6, 18.4 + f_), (10, 16.8), (16, 17.4 - f_), (17, 20.2 - f_), (11, 20.2), (4, 22 + f_ * 1.6), (-3, 20.2)))
    p.form(br, LEAD, 0.16, radius=2)
    if mouth == "roar":
        m = p.blob(P((-5, 37), (1, 33.4), (11, 33.6), (15, 38), (12, 46), (4, 48.6), (-3, 45)))
        p.form(R.dilate(m), LEAD, -0.05)
        p.put(m, INK)
        p.put(p.blob(P((-2, 39), (5, 36.4), (12, 39), (9.6, 44.6), (4, 46), (-0.6, 43.6))), S_M)
        p.put(p.ell(*P((5, 41.6))[0], 4.4, 3.0), S_W)
    elif mouth == "yawn":
        m = p.blob(P((1, 37.6), (5, 35.4), (9.4, 37.4), (9.6, 43), (5.4, 45.4), (1.4, 43)))
        p.ring(m, LEAD[2])
        p.put(m, INK)
        p.put(m & p.ell(*P((5.4, 44.6))[0], 3.2, 2.2), OXBLOOD[3])
    elif mouth == "puff":
        w = 7.4 if hot < 1 else 9.6
        for u in (4.5 - w * 1.5, 4.5 + w * 1.5):
            m = p.ell(*P((u, 35.5))[0], w, w * 0.92)
            p.form(m, LEAD, 0.10)
        m = p.poly(P((1.6, 38), (4.6, 36), (7.6, 38), (4.6, 40)))
        p.ring(m, LEAD[2])
        p.put(m, S_M)
    else:                                                      # lips pulled down by their own weight
        d = 1.6 if mouth == "grim" else 0.0
        a, b, c = P((-3.4, 41 + d), (4.6, 36.8), (13, 40.4 + d))
        for k in range(2):
            p.put(p.line((a[0], a[1] + k), (b[0], b[1] + k)) | p.line((b[0], b[1] + k), (c[0], c[1] + k)), INK if k == 0 else LEAD[2])
        lp = p.blob(P((-0.6, 41.4), (4.6, 39.2), (10.6, 41), (8.6, 44.4), (1.6, 44.6)))
        p.form(lp, LEAD, 0.16, radius=2)
    n = p.blob(P((2.4, 20.6), (6.6, 20.6), (9.8, 29), (11.4, 32.6), (8.6, 35.6), (2.0, 35.6), (-0.6, 32.6), (1.6, 28)))
    p.form(n, LEAD, 0.18, cuts=(0.24, 0.45, 0.68, 0.95))


def _dw_ring(p, o, deg=0.0, broken=False):
    m = p.ell(o[0], o[1], 5.4, 5.2) & ~p.ell(o[0], o[1], 2.4, 2.2)
    if broken:
        m &= ~p.poly(local(o, deg)((-3, -9), (3, -9), (1.4, 0), (-1.4, 0)))
    p.ring(m)
    p.put(m, PEWTER[4])
    p.put(m & ~R.shift(m, 0, 1), PEWTER[6])
    p.put(m & ~R.shift(m, 0, -1), PEWTER[2])


def deadweight(deg=0.0, sx=1.0, sy=1.0, near=(-24.0, 46.0), far=(25.0, 44.0), lid=0.5, hot=0.0, mouth="lips", frown=0.0, look=0.4, cracks=0.0, ring=RING, chain=True, x_eye=False, drool=0, speed=False, tag="deadweight"):
    """Everything hangs from `ring` and turns about it. near / far: its hands, in the bob's own space."""
    p = D(80, 80)
    q = local(ring, deg, sx, sy)

    def arm(sh, h, far):
        a, b = q(sh, (sh[0] + (h[0] - sh[0]) * 0.80, sh[1] + (h[1] - sh[1]) * 0.80))      # too short to be of use
        r_, bi = (NIGHT, 0.06) if far else (LEAD, 0.08)
        p.limb(a, b, 4.4, 3.6, r_)
        an = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
        g = local(b, an)
        p.form(p.blob(g((-1.6, -4.0), (3.4, -4.4), (6.2, -1), (5.6, 3), (1.4, 4.4), (-2, 3.6))), r_, bi)
        t = p.blob(g((-0.6, -3.4), (1.6, -6.6), (4.0, -5.4), (2.6, -2.6)))
        p.form(t, r_, bi)

    arm((17, 31), far, True)
    body = p.blob(q((-13, 12), (-20.4, 19), (-21.4, 28), (-19.4, 38), (-14.4, 47), (-6.6, 53.6), (-2.2, 58.4), (0, 61), (2.2, 58.4), (6.6, 53.6), (14.4, 47), (19.4, 38), (21.4, 28), (20.4, 19), (13, 12)))
    p.form(body, LEAD, 0.02, cuts=(0.22, 0.44, 0.74, 0.97))
    # the oxblood cord wound round its shoulders, and a mould seam down its back
    U, V = p.xf(ring[0], ring[1], deg)
    vv = -V / sy
    bow = 13.6 + 2.6 * (1 - (U / (21 * sx)) ** 2)
    b_ = (vv > bow) & (vv < bow + 1.9) & body
    p.put(b_, OXBLOOD[4])
    p.put(b_ & (U < -8), OXBLOOD[3])
    se = q((-13.5, 17), (-15.6, 26), (-14.6, 36), (-10.6, 45), (-4, 53))
    for a, b in zip(se, se[1:]):
        p.put(p.line(a, b) & R.erode(body), LEAD[2])
    tip = body & p.ell(*q((0, 60))[0], 5, 5.6)
    p.form(tip, PEWTER, 0.06)
    if cracks:
        for pts in ([(-9, 15), (-12, 22), (-10, 27), (-15, 33)], [(17, 24), (15, 31), (18, 36)], [(-6, 50), (-9, 45), (-7, 41)]):
            P = q(*pts)
            n = max(1, round(cracks * (len(P) - 1)))
            for a, b in zip(P[:n], P[1:n + 1]):
                p.put((p.line(a, b) | R.shift(p.line(a, b), 1, 0)) & body, S_M if hot < 1 else S_C)
    _dw_face(p, q, lid, hot, mouth, frown, look, x_eye)
    if drool:
        c = q((9.6, 43))[0]
        p.put(p.line(c, (c[0], c[1] + drool)), PEWTER[6])
    # the pewter collar
    co = p.poly(q((-6.4, 4.6), (6.4, 4.6), (8.4, 7.4), (13.6, 9.4), (14.8, 14), (-14.8, 14), (-13.6, 9.4), (-8.4, 7.4)))
    p.form(co, PEWTER, 0.03, radius=4)
    p.put(p.line(*q((-13.6, 11.4), (13.6, 11.4))) & R.erode(co), PEWTER[2])
    for u in (-10, -3.4, 3.4, 10):
        c = q((u, 12.6))[0]
        p.put(p.rect(math.floor(c[0]), math.floor(c[1]), math.floor(c[0]) + 1, math.floor(c[1])) & co, PEWTER[6])
    _dw_ring(p, ring, deg, not chain)
    arm((-17, 31), near, False)
    if speed:                                                  # air torn off its trailing side
        for (u, v), l in (((-24, 20), 9), ((-25, 29), 13), ((-21, 39), 9), ((-14, 49), 7)):
            c = q((u * (1 if speed is True else -1), v))[0]
            p.under(p.rect(max(2, c[0] - l), c[1], c[0], c[1]), CORD[4])
    return p.done(False, tag)


def deadweight_frames():
    B = keyed(deadweight)
    s4 = BEAT
    down = ((-21, 46), (22, 45))
    rest = [B(near=down[0], far=down[1], lid=1.0, look=0, drool=(0, 2, 4, 6)[f], mouth="lips", sx=(1, 1.0, 1.02, 1.02)[f]) for f in range(4)]
    idle = [B(deg=(0, 1.5, 0, -1.5)[f], near=(-25, 41 - s4[f]), far=(26, 39 - (0, 1, 1, 0)[f]), lid=(0.5, 0.5, 0.5, 0.95)[f]) for f in range(4)]
    aw = [B(sy=0.95, sx=1.03, near=(-28, 30), far=(29, 29), lid=0.35, hot=0.4, frown=0.8, mouth="grim"),
          B(sy=0.91, sx=1.0, near=(-28, 18), far=(28, 18), lid=0.25, hot=0.6, frown=1.4, mouth="grim"),
          B(sy=0.86, sx=0.96, near=(-29, 4), far=(30, 4), lid=0.1, hot=1.0, frown=2.0, mouth="grim")]
    a = [B(sy=1.10, sx=0.92, near=(-26, 14), far=(27, 14), lid=0.0, hot=1.0, frown=2.0, mouth="roar"),
         B(sy=0.87, sx=1.10, near=(-30, 36), far=(31, 36), lid=0.2, hot=0.6, frown=1.6, mouth="grim"),
         B(sy=0.91, sx=1.06, near=(-28, 41), far=(29, 41), lid=0.4, frown=0.6, mouth="grim")]
    bw = [B(sx=1.03, near=(-9, 43), far=(26, 40), lid=0.5, hot=0.4, mouth="puff", cracks=0.3),
          B(sx=1.13, sy=0.92, near=(-8, 46), far=(16, 47), lid=0.3, hot=0.6, frown=0.8, mouth="puff", cracks=0.7),
          B(sx=1.26, sy=0.82, near=(-6, 47), far=(10, 47), lid=0.1, hot=1.0, frown=1.6, mouth="puff", cracks=1.0)]
    b = [B(sx=0.98, sy=1.02, near=(-34, 24), far=(35, 24), lid=0.0, hot=1.0, frown=1.2, mouth="roar", cracks=1.0),
         B(near=(-34, 28), far=(35, 28), lid=0.1, hot=0.6, frown=0.8, mouth="roar", cracks=0.6),
         B(near=(-30, 36), far=(31, 36), lid=0.4, hot=0.4, mouth="yawn", cracks=0.3)]
    cw = [B(deg=7, near=(-27, 36), far=(30, 32), lid=0.3, hot=0.4, frown=0.6),
          B(deg=14, near=(-24, 40), far=(32, 28), lid=0.2, hot=0.6, frown=1.2, mouth="grim"),
          B(deg=20, near=(-22, 42), far=(33, 24), lid=0.0, hot=1.0, frown=2.0, mouth="grim")]
    c = [B(deg=(-12, -16, -16, -9)[f], near=(-32, 24 + 2 * s4[f]), far=(16, 48), lid=0.05, hot=1.0 if f < 2 else 0.6, frown=1.6, mouth="roar" if f in (1, 2) else "grim", look=1.4, speed=f < 3) for f in range(4)]
    tired = [B(deg=6 + s4[f] * 0.8, sy=0.94, sx=1.03, near=(-19, 50), far=(20, 49), lid=(1.0, 1.0, 0.8, 1.0)[f], look=-1, mouth="yawn", drool=(3, 5, 7, 5)[f]) for f in range(4)]
    hurt = [B(deg=14, near=(-30, 22), far=(31, 22), x_eye=True, mouth="yawn", frown=-1, sx=0.98), B(deg=7, near=(-28, 31), far=(29, 30), x_eye=True, mouth="yawn", frown=-0.6)]

    # it comes down with its chain gone: the floor is the bottom of its box
    # all its life it hung. Now it hangs dead plumb for once, the ring gives, and it goes into the floor and on down
    def down(d, cy=0.0, **k):
        """Through the floor (row 60) by d pixels, rubble thrown up round it."""
        p = B(**{**dict(ring=(40, 7 + d), deg=0, near=(-25, 44 - cy), far=(26, 44 - cy), x_eye=False, lid=1.0, mouth="lips", chain=False), **k})
        p.rgba[61:] = 0
        xs = np.nonzero(p.rgba[60, :, 3] > 0)[0]
        if len(xs):
            x0, x1 = xs.min(), xs.max()
            n = 3 + int(d > 12)
            for i in range(n):
                for sg, x in ((-1, x0), (1, x1)):
                    u, h = min(74, max(5, x + sg * (1 + i * 4.2))), (7.0, 5.4, 4.0, 2.6)[i]
                    _slab(p, local((u, 61), sg * (24 - 9 * i)), -3.2, -h, 3.0, 0, STONE, -0.05 * i, radius=2)
            p.rgba[61:] = 0
            m = p.rect(0, 60, 79, 60) & (p.rgba[..., 3] > 0)
            p.put(m, INK)
        return p
    # (The client keeps the chain on it for the first six pictures: mini_fx/deep.rs, HANGS.)
    plumb = dict(deg=0, near=(-21, 50), far=(22, 49), lid=1.0, mouth="lips")
    death = told(B, B(deg=-16, near=(-31, 18), far=(32, 18), x_eye=True, mouth="roar", frown=-1, cracks=0.4), B(deg=9, near=(-26, 34), far=(28, 34), x_eye=True, mouth="yawn", frown=-0.6, cracks=0.4), B(**{**plumb, "deg": -4}, cracks=0.4), B(**plumb, cracks=0.4), B(**plumb, cracks=0.4),
                 B(ring=(40, 3), near=(-24, 20), far=(25, 20), lid=0.0, mouth="yawn", chain=False, frown=0.6, cracks=0.4, look=0), down(7, 14, lid=0.0, mouth="yawn", look=0, frown=0.6), down(12, 8, lid=0.5), down(17, 5), down(22, 3), down(26, 2), down(27, 2), down(27, 2))
    return enliven(B, [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired), ("hurt", hurt), ("death", death)], 40, dict(sx=0.92, look=0.0, near=(-20.0, 42.0), far=(21.0, 41.0)),
                   (dict(look=-1.0, deg=2.0),
                    dict(look=1.4, deg=-2.0),
                    dict(lid=1.0, near=(-24.0, 36.0), far=(25.0, 35.0)),
                    dict(lid=0.2, frown=0.7, near=(-27.0, 43.0), far=(28.0, 41.0))))


def deadweight_wave_fx():
    """The floor rippling away from the blow: a curl of cold lead with a hard lit lip, dragging its skirt."""
    out = []
    for f in range(4):
        p = D(24, 16)
        s = (0, 1, 1.6, 0.8)[f]
        m = p.blob([(1, 16), (3, 13 - (f % 2)), (8, 9 - s * 0.5), (12, 4 - s * 0.6), (17, 2.6 - s * 0.4), (21, 5), (21.6, 8.6), (18.6, 7.4), (17.4, 9), (19, 12.4), (22, 16)])
        p.form(m, LEAD, 0.0, cuts=(0.2, 0.42, 0.70, 0.95))
        ln = [(4 + f, 14.6), (9 + f * 0.5, 11), (13, 7.4)]
        for a, b in zip(ln, ln[1:]):
            p.put(p.line(a, b) & R.erode(m), LEAD[2])
        lip = m & ~R.shift(m, 0, 1) & p.rect(11, 0, 23, 9)
        p.put(lip, S_M)
        p.put(lip & p.rect(15, 0, 20, 9), S_C)
        x, y = ((4, 8), (6, 5), (3, 6), (5, 4))[f]
        p.under(p.rect(x, y, x + 1, y + 1), LEAD[5])
        out.append(p.done(True, "deadweight_wave"))
    return [("roll", out)]


ENEMIES = {
    "stairwright": rows(stairwright_frames),
    "upstairs": rows(upstairs_frames),
    "linewalker": rows(linewalker_frames),
    "deadweight": rows(deadweight_frames),
}
ENEMY_FX = {
    "stairwright_step": rows(stairwright_step_fx),
    "upstairs_plaster": rows(upstairs_plaster_fx),
    "linewalker_bob": rows(linewalker_bob_fx),
    "deadweight_wave": rows(deadweight_wave_fx),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
