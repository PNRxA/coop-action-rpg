"""The mini-bosses of the Mossy Ruins and their effect sheets: Old Tollbar (a toll-gate that got up and
kept collecting), Mother Tangle (a rooted bulb under drooping flowers), the Cracked Bell (walks on its
own two clappers), Old Siphon (a leech grown round a lead pipe), the Eavesdropper (no eyes, all ears) and
Wickweaver (a spinner whose belly is a paper lantern). What they share is in redraw/mini_ruins_kit.py.

All face right. Ground kinds stand with their soles on the last row but one; the last row is outline.
Every windup row ends in the pose the game holds; `rest` is how they are found.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .foe_kit import between, enliven, keyed, told
from .mini_ruins_kit import (BEAT, BRONZE, CLOTH, CREAM, F_C, F_D, F_M, F_R, F_W, GOLD, INK, IRON, LEECH, LILAC, M, MOSS, PETAL, RED,
                             ROOT, STONE, VERD, WATER, WOOD, bez, ik, local, pol, rows)


# --- Old Tollbar (80x64, feet at 32, box 24x40) --------------------------------------------------
def _root_leg(p, a, foot, far, up=0.0, turn=0.0):
    """A leg that was a root: knuckled knee, three toes gripping the ground."""
    b = -0.2 if far else 0.0
    kn = ik(a, (foot[0], foot[1] - 3), 7.0, 7.0, -1)
    s = local(foot, turn)
    for pts in (((-1, -4), (-6.5, 0), (-5, -2.6)), ((0, -4), (8, 0), (6, -3))):
        p.form(p.poly(s((pts[0][0] - 1.5, -1), pts[0], pts[2], pts[1], (0, 0))), ROOT, b)
    p.segment(a, kn, (4.4, 3.6, 3.6), ROOT, 0.5, b)
    p.segment(kn, (foot[0], foot[1] - 1.4), (3.6, 2.8, 3.4), ROOT, -0.4, b)


def _bar(p, piv, ang, tip, tail, thick=3.4, limp=False):
    """The striped toll bar through its pivot: tip px ahead, tail px behind, where its stone hangs."""
    a, b = pol(piv, ang, -tail), pol(piv, ang, tip)
    n = pol((0, 0), ang + 90, 1)
    q = lambda c, w: (c[0] + n[0] * w, c[1] + n[1] * w)  # noqa: E731
    e = pol(b, ang, 2.0)
    # counterweight: a stone clamped to the short end
    c = pol(a, ang, 1.5)
    sq = local(c, -ang)
    m = p.poly([q(a, thick), q(b, thick - 0.6), q(e, 0.6), q(e, -0.8), q(b, -thick + 0.6), q(a, -thick)])
    U, V = p.xf(piv[0], piv[1], -ang)
    up = 1 if K.cos(math.radians(ang)) >= 0 else -1
    lit = 0.56 + V * up / thick * 0.36 + (0.10 if abs(K.cos(math.radians(ang))) < 0.35 else 0)
    p.tone(m, CREAM, lit, th=(0.14, 0.36, 0.72, 1.2))
    s = np.floor((U + V * 0.7 + 62) / 7.6).astype(int) % 2 == 0
    red = m & s & (U > 2)
    p.tone(red, RED, lit, outline=False, th=(0.16, 0.36, 0.66, 0.95))
    p.slab(sq((-5, -5), (3, -5.6), (4.4, 0), (3, 5.4), (-4.6, 5), (-6, 0)), STONE, radius=3, lip=5)
    return b


def tollbar(x=32.0, crouch=0.0, lean=-3.0, bar=(38.0, 34.0, 11.0), piv=(5.0, -9.0), feet=((-6.5, 0.0), (6.5, 0.0)), ph=None, lid=0.0, eye="open", hot=0.0,
            mouth=0.0, coins=(), hand=(-11.0, 1.0), head=(0.0, 0.0), dust=0.0, f=0, sag=0.0, front=True, streak=None, limp=False, tag="tollbar"):
    """bar: (angle, length ahead, length behind) through the pivot; piv: pivot from the hip; lid: how far
    its roof stands open; mouth: how far the slot glows; hand: the far twig hand from the pivot."""
    p = M(80, 64)
    fl = 63.0
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 4.5) for bx, d in ((-4, 0), (5, math.pi)))
    hip = (x, fl - 12 + crouch)
    q = local(hip, lean)
    pv = q(piv)[0]
    # far arm: a bent twig with three fingers
    sh = q((-4, -12))[0]
    h = (sh[0] + hand[0], sh[1] + hand[1])
    el = ik(sh, h, 7, 7, 1 if hand[1] > -3 else -1)
    p.limb(sh, el, 1.8, 1.5, ROOT)
    p.limb(el, h, 1.5, 1.2, ROOT)
    d = -1 if hand[0] < 0 else 1
    for u, v in ((2.6 * d, -2.5), (3.4 * d, 0.4), (1.6 * d, 2.8)):
        p.limb(h, (h[0] + u, h[1] + v), 1.0, 0.7, ROOT)
    for i, (u, up) in enumerate(feet):
        _root_leg(p, q((-3.4 + 6.4 * i, -1))[0], (x + u, fl - up), i == 0, up, -up * 4)
    # the post
    post = p.blob(q((-7, 1), (-7.6, -4), (-5.8, -10), (-5.6, -16), (5.2, -16), (5.8, -9), (7.4, -3), (6.4, 2.4), (0, 4)))
    p.form(post, WOOD, 0.04)
    for a, b in (((-3.4, -14), (-3.8, -5)), ((1.2, -7), (2.2, 1.4))):              # two long splits in the grain
        ln = p.line(*q(a, b)) & post
        p.put(ln, WOOD[2])
        p.put(R.shift(ln, 1, 0) & post, WOOD[5])
    p.moss(q((-8.4, -2), (-7.6, -6), (-4.6, -5.6), (-3.6, -2), (-4.8, 1.4), (-7.4, 1.6)))
    if not front:
        _bar(p, pv, *bar)
    # head: a lantern box with a slot
    o = q((0.5 + head[0], -16 + head[1]))[0]
    hq = local(o, lean + sag)
    if lid > 0:                                                                     # what is in the box, seen under the lid
        r = local(hq((-10, -12))[0], lean + sag - lid * 62)
        gap = p.poly([hq((-10, -11))[0], r((8, -1))[0], r((18, 0))[0], hq((11, -11))[0]])
        p.ring(gap)
        p.put(gap, IRON[1])
        for u in range(-7, 10, 4):
            c = hq((u + 0.5, -12.6 - (u % 3)))[0]
            m = p.ell(c[0], c[1], 2.2, 2.2)
            p.put(m, GOLD[2])
            p.put(m & ~R.shift(m, 0, 1), GOLD[4])
    box = p.form(p.poly(hq((-9.4, 0.6), (-10.4, -12.4), (11.4, -12.4), (10.4, 0.6))), IRON, 0.02, radius=2)
    for u0, u1 in ((-6.8, -0.6), (2.4, 8.8)):                                        # two panes for eyes
        pane = p.poly(hq((u0, -10.8), (u1, -10.8), (u1, -5.8), (u0, -5.8)))
        p.put(pane, INK)
        inner = p.poly(hq((u0 + 0.9, -9.9), (u1 - 0.9, -9.9), (u1 - 0.9, -6.7), (u0 + 0.9, -6.7)))
        c = hq(((u0 + u1) / 2 + 0.7, -8.2))[0]
        if eye == "open":
            p.put(inner, F_M if hot < 1 else F_C)
            p.eye(c[0] - 0.5, c[1] - 0.5, 0.5 if hot < 1 else 0.9, 2, 2)
            if hot >= 1:
                p.put(inner, F_C)
                p.put(p.rect(c[0] - 1, c[1] - 0.5, c[0] + 0.6, c[1] + 1), F_W)
            brow = p.line(*hq((u0, -11 + (0 if u0 < 0 else 2.0) * 1), (u1, -11 + (2.0 if u0 < 0 else 0))))
            p.put(brow, IRON[2])
        elif eye == "x":
            p.eye(c[0], c[1], dead=True)
        elif eye == "half":
            p.put(inner & p.poly(hq((u0, -8.2), (u1, -8.2), (u1, -5), (u0, -5))), F_R)
        else:                                                                       # shutters down
            p.put(pane, IRON[3])
            p.put(p.line(*hq((u0, -8.3), (u1, -8.3))) & pane, IRON[1])
            p.put(p.line(*hq((u0, -5.8), (u1, -5.8))) & pane, F_D if eye == "shut" else F_M)
    # the slot: brass lips
    lip = p.poly(hq((-3.6, -4.2), (6.6, -4.2), (6.0, -0.4 + mouth * 2.4), (-3.0, -0.4 + mouth * 2.4)))
    p.ring(lip, IRON[1])
    p.put(lip, GOLD[1])
    p.lit(lip, dict(enumerate(GOLD)), 2)
    slot = p.poly(hq((-2.4, -3.1), (5.4, -3.1), (5.4, -1.4 + mouth * 2.4), (-2.4, -1.4 + mouth * 2.4)))
    p.put(slot, INK)
    if mouth > 0.3:
        p.put(slot & p.poly(hq((-2.4, -2.4 + mouth), (5.4, -2.4 + mouth), (5.4, 3), (-2.4, 3))), F_M if mouth < 0.9 else F_C)
    # the roof, hinged at the back
    r = local(hq((-10, -12))[0], lean + sag - lid * 62)
    rf = p.slab(r((-3.6, 0.8), (-3.2, -1.6), (3.0, -4.2), (6.6, -8.6), (14.0, -8.6), (17.6, -4.2), (23.6, -1.6), (24.0, 0.8)), IRON, 0.05, radius=3, lip=5)
    p.put(p.line(*r((-1.6, -0.6), (22, -0.6))) & rf, IRON[2])
    k = r((10.2, -10.6))[0]
    p.form(p.ell(k[0], k[1], 2.4, 2.2), IRON, 0.1)
    p.moss(r((-4.4, 0.6), (-3.4, -3.0), (2.2, -5.2), (5.4, -8.6), (7.6, -7.6), (5.4, -3.4), (2.6, -0.6), (1.6, 3.6), (-0.6, 4.4), (-1.6, 1.2)))
    if front:
        if streak:
            a0, a1, r0, r1 = streak
            X, Y = R.grid(80, 64)
            dd, an = np.hypot(X - pv[0], Y - pv[1]), np.degrees(np.arctan2(pv[1] - Y, X - pv[0]))
            t = (an - a0) / (a1 - a0)
            m = (t > 0) & (t < 1) & (dd < r1) & (dd > r1 - (r1 - r0) * (1 - t)) & p.rect(2, 2, 77, 61)
            p.under(m, CREAM[4])
            p.put(m & (dd > r1 - 1.6), CREAM[5])
        tip = _bar(p, pv, *bar)
    m = p.ell(pv[0], pv[1], 4.0, 4.0)                                               # the iron pivot
    p.form(m, IRON, 0.05)
    p.put(p.rect(pv[0] - 1, pv[1] - 1, pv[0], pv[1]), IRON[1])
    for cx, cy, cr, ct in coins:
        p.coin(cx, cy, cr, ct)
    if dust > 0:
        p.dust(x + 28, fl, 16, dust, f)
    return p.done(True, tag)


def tollbar_frames():
    B = keyed(tollbar)
    # as found: upright, the bar across the way, shutters down
    rest = [B(lean=(2, 2, 2.5, 2.5)[f], crouch=(0, 0, 0.5, 0.5)[f], bar=(-1 - 0.5 * (f in (2, 3)), 36, 11), feet=((-5, 0), (5, 0)), eye="shut", hand=(-3, 11)) for f in range(4)]
    idle = [B(crouch=(0, 0.6, 1.2, 0.6)[f], bar=(40 + (0, 1, 3, 2)[f], 34, 11), hand=(-10, 3 + (0, 0, 1, 1)[f]), hot=0.3) for f in range(4)]
    walk = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        walk.append(B(ph=f / 6, crouch=1.4 * abs(K.cos(a)), lean=-3 + 5 * K.sin(a), bar=(42 + 6 * K.sin(a + 0.9), 34, 11), hand=(-10, 3 - 3 * K.cos(a)), hot=0.3))
    # a: folds down and draws the bar back low behind itself
    aw = [B(crouch=3, lean=6, bar=(100, 26, 18), hand=(8, 5), hot=0.4), B(crouch=6, lean=14, bar=(158, 28, 15), hand=(12, 4), hot=0.6, x=33),
          B(crouch=8, lean=20, bar=(186, 32, 12), feet=((-9, 0), (9, 0)), hand=(14, 6), hot=1.0, x=34, piv=(3, -7))]
    a_ = [B(crouch=8, lean=22, bar=(-14, 40, 8), feet=((-10, 0), (10, 0)), hand=(-13, -2), hot=1.0, x=32, piv=(5, -4), dust=0.2),
          B(crouch=8, lean=17, bar=(-7, 42, 8), feet=((-10, 0), (10, 0)), hand=(-13, -5), hot=0.6, x=32, piv=(5, -4), dust=0.7),
          B(crouch=5, lean=8, bar=(12, 38, 9), feet=((-9, 0), (9, 0)), hand=(-12, 0), hot=0.3, x=32, piv=(5, -7))]
    # b: plants the bar, throws its lid open, the takings glow
    bw = [B(crouch=2, lean=-6, bar=(-30, 36, 7), lid=0.3, mouth=0.5, hot=0.4, hand=(-10, -4)), B(crouch=3, lean=-13, bar=(-46, 33, 7), lid=0.8, mouth=0.9, hot=0.6, hand=(-9, -10), x=31),
          B(crouch=4, lean=-19, bar=(-52, 33, 7), lid=1.25, mouth=1.0, hot=1.0, hand=(-8, -13), x=31, coins=((20, 9, 2.4, 0), (27, 6, 2.4, 1)))]
    b_ = [B(crouch=1, lean=12, bar=(-46, 30, 7), lid=0.75, mouth=1.0, hot=1.0, hand=(-13, 0), coins=((52, 12, 2.6, 0), (60, 7, 2.6, 1), (46, 6, 2.2, 0))),
          B(crouch=1, lean=7, bar=(-44, 30, 7), lid=0.4, mouth=0.9, hot=0.6, hand=(-13, 2), coins=((62, 5, 2.2, 0),)), B(lean=1, bar=(-20, 32, 12), lid=0.1, mouth=0.3, hot=0.3, hand=(-11, 3))]
    # c: the bar goes straight up like a gate, and it stands on its toes under it
    cw = [B(crouch=3, lean=2, bar=(62, 34, 11), hot=0.4), B(crouch=0, lean=-5, bar=(84, 32, 12), hot=0.7, hand=(-9, -6), feet=((-8, 0), (7, 0)), piv=(6, -11)),
          B(crouch=-3, lean=-9, bar=(97, 27, 15), hot=1.0, hand=(-8, -10), feet=((-9, 0), (8, 0)), piv=(9, -12), x=33)]
    c_ = [B(crouch=4, lean=14, bar=(14, 36, 9), hot=1.0, hand=(-12, -4), feet=((-10, 0), (9, 0)), streak=(98, 14, 26, 38), piv=(6, -9), x=31),
          B(crouch=7, lean=17, bar=(-24, 42, 9), hot=1.0, hand=(-13, -6), feet=((-10, 0), (9, 0)), piv=(6, -8), dust=0.3, coins=((62, 42, 2.4, 0), (72, 38, 2.4, 1))),
          B(crouch=7, lean=15, bar=(-23, 42, 9), hot=0.5, hand=(-13, -4), feet=((-10, 0), (9, 0)), piv=(6, -8), dust=0.9, coins=((58, 37, 2.2, 1),)),
          B(crouch=4, lean=8, bar=(-10, 38, 10), hot=0.3, feet=((-9, 0), (8, 0)))]
    # spent: the bar lies on the floor, the box hangs open
    tired = [B(crouch=7 + BEAT[f] * 0.5, lean=15 + BEAT[f], bar=(-25, 38, 9), eye="half", lid=0.42 + BEAT[f] * 0.05, mouth=0.6, sag=12, hand=(-3, 11), feet=((-8, 0), (9, 0)), piv=(6, -7), f=f) for f in range(4)]
    hurt = [B(crouch=1, lean=-20, bar=(66, 30, 12), eye="x", lid=0.3, hand=(-10, -7), feet=((-5, 0), (9, 3)), coins=((14, 14, 2, 0),)), B(crouch=1, lean=-11, bar=(52, 32, 12), eye="x", hand=(-11, -2), feet=((-6, 0), (8, 0)))]
    # its last toll: to attention, the bar falls shut, and it sits down behind it and closes up
    still = dict(lid=0.0, mouth=0.0, hand=(-9, 8))
    up = dict(crouch=0, lean=-2, bar=(90, 30, 12), piv=(5, -9), feet=((-5, 0), (6, 0)), hand=(-7, 12), lid=0.1)
    sat = dict(crouch=12, lean=3, feet=((-13, 0), (12, 0)), eye="shut", sag=3, **still)
    death = [
        B(crouch=0, lean=-26, bar=(88, 28, 12), eye="x", hot=1, lid=0.7, mouth=1, hand=(-10, -9), feet=((-4, 0), (10, 5)), coins=((14, 10, 2.2, 0), (20, 5, 2.2, 1))),
        B(**{**up, "lean": -12, "lid": 0.4}, eye="half", coins=((9, 24, 2.2, 1), (14, 15, 2.2, 0))), B(**up, eye="half", coins=((6, 50, 2.2, 0), (9, 40, 2.2, 1))), B(**up, eye="half"),
        B(**{**up, "bar": (38, 34, 11), "lean": 3}, eye="half", streak=(92, 38, 22, 35)),
        B(crouch=4, lean=6, bar=(-1, 35, 9), eye="x", lid=0.6, mouth=1, hand=(-10, -6), feet=((-8, 0), (8, 0)), streak=(50, 0, 24, 36), coins=((30, 8, 2.2, 0), (46, 14, 2.2, 1)), dust=0.3),
        B(crouch=3, lean=2, bar=(8, 35, 9), eye="half", lid=0.25, mouth=0.5, hand=(-10, 2), feet=((-9, 0), (9, 0)), coins=((54, 24, 2.2, 0), (66, 36, 2.2, 1))),
        B(crouch=6, lean=3, bar=(-2, 35, 9), eye="half", hand=(-10, 5), feet=((-10, 0), (10, 0)), coins=((62, 52, 2.2, 1), (73, 58, 2.2, 0))),
        B(**{**sat, "crouch": 9.5, "eye": "half"}, bar=(-5, 35, 9), coins=((68, 60, 2.2, 0), (75, 60.4, 2.2, 1))),
        B(**{**sat, "crouch": 12.8}, bar=(-9, 35, 9), dust=0.5, coins=((71, 60.4, 2.2, 1),)), B(**sat, bar=(-8, 35, 9), coins=((73, 60.4, 2.2, 0),)),
    ]
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired),
            ("hurt", hurt), ("death", death)], 32, front=dict(lean=1, bar=(74, 24, 12), piv=(1, -10), feet=((-4.5, 0), (4.5, 1.5)), hand=(-5, -3), head=(-2, 0)),
                   look=(dict(lid=0.25, eye="half", hand=(-9, -6)), dict(lid=0.9, mouth=0.7, lean=4, head=(1, 1), hand=(-7, -9)), dict(lid=0.9, mouth=0.7, lean=7, crouch=2, head=(3, 2), hand=(-7, -9), eye="half"), dict(lid=0.0, lean=-4, crouch=0.6, bar=(44, 34, 11), hand=(-10, 4))), whole=())


def tollbar_coin_fx():
    """A heavy square-holed penny turning over; a short trail behind it."""
    out = []
    for f in range(4):
        p = M(16, 16)
        w = (5.6, 4.0, 1.7, 4.0)[f]
        m = p.ell(8, 8, w, 5.6)
        p.ring(m)
        p.put(m, GOLD[3])
        p.put(m & ~R.shift(m, 1, 0), GOLD[2])
        p.put(m & ~R.shift(m, 0, -1), GOLD[2])
        if f != 2:
            i = p.ell(8, 8, w - 1.6, 4.0)
            p.put(i & ~R.erode(i), GOLD[2])
            p.put(p.rect(7 if f == 0 else 7, 7, 8, 8), INK)
        p.put((m & ~R.shift(m, -1, 0) & p.rect(8, 3, 15, 8)) | (m & ~R.shift(m, 0, 1)), GOLD[5])
        out.append(p.done(False, "tollbar_coin"))
    return [("fly", out)]


# --- Mother Tangle (96x80, rooted at 48, box 40x44) ----------------------------------------------
def _whip(p, pts, w0=4.6, w1=1.2, glow=None, far=False, thorns=True):
    """A whip root: a thick tapering tube through a curve; glow 0..1: where the pulse in it is."""
    c = bez(*pts, n=16)
    n = len(c) - 1
    m = np.zeros((p.h, p.w), bool)
    X, Y = R.grid(p.w, p.h)
    for i, (a, b) in enumerate(zip(c, c[1:])):
        k = 0.8 * (i % 5 == 2)                                          # knuckles
        m |= p.taper(a, b, w0 + (w1 - w0) * i / n + k, w0 + (w1 - w0) * (i + 1) / n + k)
    if thorns:
        for i in (6, 10, 13):
            a, b = c[i], c[i + 1]
            d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1
            nx, ny = (b[1] - a[1]) / d, -(b[0] - a[0]) / d
            r = w0 + (w1 - w0) * i / n
            m |= p.poly([(a[0] + nx * r * 0.6, a[1] + ny * r * 0.6), (a[0] + nx * (r + 3.4), a[1] + ny * (r + 3.4)), (b[0] + nx * r * 0.5 + (b[0] - a[0]), b[1] + ny * r * 0.5 + (b[1] - a[1]))])
    p.form(m, ROOT, -0.18 if far else 0.02)
    if glow is not None:
        for i in range(1, n):
            if ((i / n + glow) % 0.5) < 0.24:
                q = p.taper(c[i], c[i + 1], *(max(0.6, (w0 + (w1 - w0) * i / n) * 0.42),) * 2)
                p.put(q & m, F_M)
        for i in range(1, n):
            if 0.06 < ((i / n + glow) % 0.5) < 0.18:
                p.put(p.line(c[i], c[i + 1]) & m, F_C)
    return m


def _bellflower(p, root, tip, r=6.0, open_=1.0, deg=0.0, far=False, lit=False):
    """A flower hanging from a bowed stem; open_: 0 a closed bud .. 1 a wide bell. deg: how it swings (0 = down)."""
    mid = ((root[0] + tip[0]) / 2, min(root[1], tip[1]) - 7)
    c = bez(root, (root[0] + (tip[0] - root[0]) * 0.2, mid[1]), (tip[0] - (tip[0] - root[0]) * 0.1, mid[1] - 1), tip, n=8)
    m = np.zeros((p.h, p.w), bool)
    for a, b in zip(c, c[1:]):
        m |= p.taper(a, b, 1.3, 1.0)
    p.form(m, MOSS, -0.25 if far else -0.05)
    q = local(tip, deg)
    b = -0.16 if far else 0.05
    w = r * (0.42 + 0.62 * open_)
    if open_ > 0.35:                                                    # the inside and its pollen lamp
        i = p.blob(q((-w, r * 1.35), (0, r * 1.0), (w, r * 1.35), (0, r * 1.95)))
        p.ring(i)
        p.put(i, PETAL[1])
        s = q((0, r * 1.7))[0]
        p.put(p.ell(s[0], s[1], 1.7, 1.7), F_C if lit else GOLD[2])
    pt = [(-1.4, -0.6), (-w * 0.72, r * 0.45), (-w * 0.86, r * 1.0), (-w * 1.12, r * 1.5), (-w * 0.5, r * 1.32), (0, r * 1.75), (w * 0.5, r * 1.32), (w * 1.12, r * 1.5),
          (w * 0.86, r * 1.0), (w * 0.72, r * 0.45), (1.4, -0.6)]
    if open_ <= 0.35:
        pt = [(-1.4, -0.6), (-w, r * 0.6), (-w * 0.8, r * 1.3), (0, r * 2.0), (w * 0.8, r * 1.3), (w, r * 0.6), (1.4, -0.6)]
    m = p.form(p.poly(q(*pt)), PETAL, b)
    p.put(p.line(*q((0.4, 1.5), (0.2, r * 1.1))) & m, PETAL[2 if far else 3])
    cap = p.poly(q((-3.2, 1.6), (-1.6, -1.4), (1.6, -1.4), (3.2, 1.6), (1.4, 0.9), (0, 2.6), (-1.4, 0.9)))
    p.form(cap, MOSS, b)


FLOWERS = ((-9, -34, -29, -36, 6.4), (-5, -36, -15, -43, 7.0), (9, -35, 30, -37, 6.4), (0, -37, 1, -49, 7.4), (6, -36, 17, -43, 7.4))


def tangle(x=48.0, sink=0.0, lean=0.0, sx=1.0, sy=1.0, near=((18, -14), (30, -26), (38, -12), (34, -4)), far=((-17, -14), (-30, -26), (-38, -14), (-34, -4)), bloom=0.7, sway=0.0,
           lift=0.0, drop=0.0, eye="open", hot=0.0, mouth=0.2, glow=None, f=0, mounds=0.0, front=True, split=False, tag="tangle"):
    """near / far: the whip roots, four curve points from the middle of the foot; bloom: how open the
    flowers are; lift / drop: how high they are held or how far they hang; mouth: 0 shut .. 1 wide."""
    p = M(96, 80)
    fl = 79.0
    o = (x, fl + sink)
    q = local(o, lean, sx, sy)
    X, Y = R.grid(96, 80)
    P = lambda pts: [(x + u, fl + v) for u, v in pts]  # noqa: E731
    _whip(p, P(far), glow=glow, far=True)
    if not front:
        _whip(p, P(near), glow=glow)
    # the back row of flowers
    for k, (rx, ry, tx, ty, r) in enumerate(FLOWERS[:3]):
        a, b = q((rx, ry), (tx * (1 - lift * 0.25), ty - lift * 6 + drop * (13 + 3 * k)))
        _bellflower(p, a, (b[0] + sway * (1 + 0.3 * k), b[1]), r, bloom, sway * 4 - tx * 0.3 * (1 - lift), far=k == 1, lit=hot >= 1)
    # roots holding on to the ground
    for u, w, h in ((-32, 4.4, 8), (33, 4.4, 8), (-22, 5.4, 10), (23, 5.4, 10)):
        b = -0.15 if u < 0 else -0.04
        c = bez((x + u * 0.42, fl - h), (x + u * 0.8, fl - h), (x + u * 0.8, fl - 3), (x + u, fl - 0.6), n=8)
        m = np.zeros((80, 96), bool)
        for i, (s, t) in enumerate(zip(c, c[1:])):
            m |= p.taper(s, t, w * (1 - i * 0.09), w * (0.91 - i * 0.09))
        m &= Y < fl
        p.form(m, ROOT, b)
        if glow is not None:
            for i in range(1, 7):
                if ((i / 8 + glow) % 0.5) < 0.24:
                    p.put(p.taper(c[i], c[i + 1], 1.0, 1.0) & m, F_M)
    # the bulb: three swollen lobes twisted into one neck
    body = p.blob(q((-13, 1), (-21, -5), (-25, -14), (-21.5, -25), (-12.5, -32), (-6.5, -37), (6.5, -37.5), (12.5, -32), (22, -25), (25.5, -14), (21.5, -5), (13, 1), (0, 2))) & (Y < fl)
    c = q((0, -17))[0]
    v = K.form(body) * 0.5 + p.ball_t(c[0], c[1], 25 * sx, 21 * sy) * 0.62
    p.tone(body, ROOT, v, th=(0.20, 0.38, 0.62, 0.86))
    for pts in (((-5, -36), (-16, -27), (-22, -12), (-9, 0)), ((3, -36), (1, -31), (0, -28), (1, -24)), ((7, -36), (17, -27), (23, -12), (10, 0))):
        c = bez(*q(*pts), n=10)
        for a, b in zip(c, c[1:]):
            g = p.line(a, b) & body
            p.put(g, ROOT[2])
            hi = R.shift(g, 1, 0) & body & (Y < q((0, -19))[0][1])
            p.put(hi, ROOT[5])
    p.moss(q((-25, -13), (-24.5, -20), (-19, -29), (-12, -34), (-7.5, -31), (-11, -26.5), (-15.5, -25.5), (-16, -20.5), (-20, -19), (-21, -13), (-23.5, -10)))
    # the face: two knot holes and a gnarled mouth
    for u, s in ((-7.5, 1), (8.5, -1)):
        c = q((u, -18.5))[0]
        k = p.ell(c[0], c[1], 6.2, 5.6)
        p.form(k, WOOD, 0.02, radius=2)
        h = p.ell(c[0], c[1] + 0.4, 4.2, 3.7)
        p.put(h, INK)
        lid = p.poly([(c[0] - 6, c[1] - 6), (c[0] + 6, c[1] - 6), (c[0] + 6, c[1] + (1.4 if s > 0 else -4.4)), (c[0] - 6, c[1] + (-4.4 if s > 0 else 1.4))]) & h
        if eye == "open":
            e = p.ell(c[0] + 0.8, c[1] + 0.9, 2.5, 2.3) & h
            p.put(e, F_M if hot < 1 else F_C)
            p.put(p.rect(c[0] + 0.4, c[1] + 0.4, c[0] + 1.4, c[1] + 1.4), F_C if hot < 1 else F_W)
            p.put(lid, WOOD[4])
            p.put(lid & ~R.shift(lid, 0, -1), WOOD[2])
        elif eye == "wide":
            p.put(p.ell(c[0] + 0.4, c[1] + 0.4, 3.0, 2.7), F_C)
            p.put(p.ell(c[0] + 0.6, c[1] + 0.4, 1.5, 1.4), F_W)
        elif eye == "x":
            p.eye(c[0], c[1], dead=True)
        elif eye == "half":
            p.put(p.rect(c[0] - 1.5, c[1] + 1.4, c[0] + 2, c[1] + 2.6) & h, F_R)
            p.put(h & (Y < c[1] + 1), WOOD[4])
        else:
            p.put(h, WOOD[3])
            p.put(p.line((c[0] - 3.4, c[1] + 1), (c[0], c[1] + 2)) | p.line((c[0], c[1] + 2), (c[0] + 3.4, c[1] + 1)), INK)
    n = q((0.6, -14.5))[0]                                              # a knot for a nose
    p.form(p.ell(n[0], n[1], 2.8, 3.4), WOOD, 0.08)
    mw, mh = 10.0 - mouth * 1.5, 1.4 + mouth * 5.2
    mo = p.blob(q((-mw, -8.4), (-mw * 0.4, -9.4 - mouth), (mw * 0.5, -9.2 - mouth), (mw, -8.8), (mw * 0.55, -8.6 + mh), (0, -8 + mh), (-mw * 0.6, -8.4 + mh)))
    p.ring(mo, WOOD[2])
    p.put(mo, INK)
    if mouth > 0.15:                                                    # root teeth
        for u in (-6, -2, 2.4, 6.4):
            p.put(p.poly(q((u - 1.3, -10 - mouth), (u + 1.3, -10 - mouth), (u + 0.2, -7.6 - mouth * 0.4))) & mo, CREAM[4])
    if mouth > 0.5 and glow is not None:
        p.put(p.blob(q((-3.4, -7.4 + mh * 0.4), (0, -8 + mh * 0.3), (3.6, -7.4 + mh * 0.4), (0, -8.4 + mh))) & mo, F_M)
    # leaves of the crown, then the front flowers
    for u, v, d, ln in ((-9, -33, -62, 13), (9, -33, 62, 13), (-3, -35, -24, 12), (5, -35, 28, 12)):
        c = q((u, v))[0]
        s = local(c, d + lean + (6 * drop * (1 if d > 0 else -1)))
        m = p.form(p.blob(s((-2.6, 0), (-3.8, -ln * 0.45), (0, -ln), (3.8, -ln * 0.45), (2.6, 0))), MOSS, -0.06 if d < 0 else 0.04)
        p.put(p.line(*s((0, -1), (0, -ln * 0.75))) & m, MOSS[2])
    for k, (rx, ry, tx, ty, r) in enumerate(FLOWERS[3:]):
        a, b = q((rx, ry), (tx * (1 - lift * 0.25), ty - lift * 7 + drop * 13))
        _bellflower(p, a, (b[0] + sway * 1.4, b[1]), r, bloom, sway * 5 - tx * 0.6 * (1 - lift), lit=hot >= 1)
    if front:
        _whip(p, P(near), glow=glow)
    if mounds > 0:                                                      # where the whips went into the ground
        for u in (near[3][0], far[3][0]):
            c = (x + u, fl)
            m = p.blob([(c[0] - 9, fl + 1), (c[0] - 5, fl - 3 * mounds), (c[0], fl - 5.5 * mounds), (c[0] + 5, fl - 3 * mounds), (c[0] + 9, fl + 1)]) & (Y < fl)
            p.form(m, dict(zip(range(1, 7), K.EARTH)), 0.05)
            for k in range(3):
                h = 6 + mounds * 5 * R.hash01(k, f, int(u) + 50)
                r = p.ell(c[0] + (k - 1) * 5, fl - h, 1.4, 1.3)
                p.ring(r)
                p.put(r, K.EARTH[3])
    return p.done(True, tag)


def tangle_frames():
    B = keyed(tangle)
    coil_n = ((17, -10), (36, -16), (42, -2), (22, -3))
    coil_f = ((-17, -10), (-36, -16), (-42, -2), (-22, -3))
    # asleep: sunk in, buds shut and hanging over a shut face
    rest = [B(sink=8 - BEAT[f] * 0.5, sx=1.05, sy=0.96 + BEAT[f] * 0.012, near=coil_n, far=coil_f, bloom=0.0, drop=0.95, eye="shut", mouth=0.0, sway=(0, 0, 0.4, 0.4)[f]) for f in range(4)]
    idle = []
    for f in range(4):
        s = K.wave(f, 4)
        t = K.wave(f, 4, 0.25)
        idle.append(B(sy=1 + 0.018 * s, sway=t * 1.2, near=((18, -13), (33, -22 - 3 * s), (41, -32 - 2 * t), (33, -35 + 2 * s)), far=((-18, -13), (-33, -22 + 3 * s), (-41, -32 + 2 * t), (-33, -35 - 2 * s)),
                      hot=0.3))
    # a: the near whip goes up and back over the crown, coiled
    aw = [B(lean=-3, near=((17, -15), (36, -28), (40, -48), (28, -56)), hot=0.4, sway=-1), B(lean=-6, near=((16, -16), (42, -34), (34, -66), (12, -64)), hot=0.6, sway=-2, far=((-17, -14), (-34, -18), (-38, -8), (-41, -3))),
          B(lean=-9, near=((15, -17), (46, -40), (26, -78), (-10, -66)), hot=1.0, sway=-3, mouth=0.4, far=((-17, -14), (-32, -14), (-38, -6), (-43, -3)))]
    a_ = [B(lean=8, near=((17, -15), (28, -40), (42, -30), (45, -6)), hot=1.0, sway=3, mouth=0.8, far=((-17, -14), (-30, -20), (-40, -18), (-42, -10))),
          B(lean=10, near=((17, -13), (26, -18), (36, -6), (45.5, -5)), hot=1.0, sway=4, mouth=0.8, far=((-17, -14), (-30, -22), (-38, -24), (-42, -18))),
          B(lean=4, near=((17, -13), (28, -10), (36, -2), (45, -8)), hot=0.4, sway=1)]
    # b: both whips dive into the ground beside it, every flower opens to the sky
    bw = [B(sink=1, near=((17, -16), (28, -32), (36, -24), (36, -6)), far=((-17, -16), (-28, -32), (-36, -24), (-36, -6)), bloom=0.9, lift=0.4, hot=0.4),
          B(sy=1.05, near=((16, -18), (24, -40), (36, -34), (35, -2)), far=((-16, -18), (-24, -40), (-36, -34), (-35, -2)), bloom=1.1, lift=0.8, mounds=0.4, hot=0.6, mouth=0.1),
          B(sy=1.10, sx=0.97, near=((15, -20), (20, -46), (36, -44), (34, 0)), far=((-15, -20), (-20, -46), (-36, -44), (-34, 0)), bloom=1.25, lift=1.25, mounds=0.8, hot=1.0, mouth=0.0, f=1)]
    b_ = [B(sy=0.90, sx=1.08, near=((18, -14), (26, -30), (36, -26), (34, 2)), far=((-18, -14), (-26, -30), (-36, -26), (-34, 2)), bloom=1.0, mounds=1.0, hot=1.0, mouth=0.9, drop=0.1, sway=1),
          B(sy=0.93, sx=1.06, near=((18, -14), (26, -32), (36, -28), (34, 2)), far=((-18, -14), (-26, -32), (-36, -28), (-34, 2)), bloom=1.0, mounds=0.9, hot=1.0, mouth=0.8, f=2, drop=0.1, sway=-1),
          B(near=((18, -14), (27, -32), (37, -26), (35, -2)), far=((-18, -14), (-27, -32), (-37, -26), (-35, -2)), bloom=0.8, mounds=0.6, hot=0.4, f=3)]
    # c: whips flat along the ground, buds pressed shut, and it drinks
    flat_n = ((18, -9), (28, -12), (36, -3), (45, -3.4))
    flat_f = ((-18, -9), (-28, -12), (-36, -3), (-45, -3.4))
    cw = [B(near=((18, -11), (32, -18), (40, -10), (43, -4)), far=((-18, -11), (-32, -18), (-40, -10), (-43, -4)), bloom=0.4, drop=0.2, hot=0.4), B(sy=0.94, sx=1.04, near=flat_n, far=flat_f, bloom=0.1, drop=0.45, eye="half", glow=0.1, mouth=0.4),
          B(sy=0.86, sx=1.10, near=flat_n, far=flat_f, bloom=0.0, drop=0.7, eye="wide", glow=0.3, mouth=1.0)]
    c_ = [B(sy=(0.92, 1.0, 1.06, 0.98)[f], sx=(1.10, 1.09, 1.07, 1.09)[f], near=flat_n, far=flat_f, bloom=(0, 0.2, 0.5, 0.2)[f], drop=(0.55, 0.35, 0.15, 0.35)[f], eye="wide", glow=0.3 + f * 0.125, mouth=(1.0, 0.8, 0.6, 0.8)[f]) for f in range(4)]
    limp_n = ((18, -9), (32, -9), (36, -1), (43, -3))
    limp_f = ((-18, -9), (-32, -9), (-36, -1), (-43, -3))
    tired = [B(sink=2, lean=7 + BEAT[f] * 0.8, sy=0.90 + BEAT[f] * 0.012, sx=1.05, near=limp_n, far=limp_f, bloom=0.75, drop=1.0, eye="half", mouth=0.75 + BEAT[f] * 0.12, sway=2 + BEAT[f] * 0.5) for f in range(4)]
    hurt = [B(lean=-13, near=((16, -15), (34, -36), (44, -34), (42, -46)), far=((-18, -13), (-30, -30), (-42, -24), (-41, -38)), eye="x", mouth=0.7, sway=-4, bloom=1.0),
            B(lean=-6, near=((17, -14), (32, -28), (42, -28), (40, -38)), far=((-18, -13), (-30, -24), (-42, -22), (-40, -32)), eye="x", mouth=0.4, sway=3, bloom=0.9)]
    # all its flowers open once more; then it dries up round itself, and the last of them opens on the knot
    full = dict(sy=1.06, near=((14, -18), (30, -44), (40, -58), (36, -70)), far=((-16, -16), (-30, -40), (-42, -50), (-38, -66)), bloom=1.35, lift=1.0, drop=0.0)
    knot = dict(sink=3, sx=0.80, sy=0.74, near=((18, -8), (33, -24), (18, -40), (-7, -29)), far=((-18, -8), (-34, -22), (-18, -38), (7, -32)), bloom=0.05, drop=0.9, lift=0.0, eye="shut", mouth=0.05)

    def wither(t):
        """Leaves and petals go the colour of the root, the dark tones first."""
        p = B(**knot) if t == 1 else between(B, B(**full, eye="half"), B(**knot), 0.9)
        for k in range(1, 7):
            if k <= 3 or t == 1:
                for green, brown in ((MOSS, WOOD[max(1, k - 1)]), (PETAL, CLOTH[max(1, k - 1)])):
                    p.rgba[np.all(p.rgba == np.array(green[k], np.uint8), axis=-1)] = brown
        return p

    def late(open_, lit=False):
        p = wither(1)
        _bellflower(p, (46, 48), (54, 35 + 3 * open_), 3.0 + 3.6 * open_, open_, -26, lit=lit)
        return p
    death = told(B, B(lean=-16, sy=1.06, near=((14, -18), (30, -50), (42, -50), (40, -62)), far=((-16, -16), (-30, -40), (-42, -40), (-41, -54)), eye="x", mouth=1.0, sway=-4, bloom=1.2, hot=1),
                 0.5, B(**full, eye="wide", hot=1, mouth=0.3, sway=-2), B(**full, eye="half", hot=1, mouth=0.15, sway=2), 0.3, 0.62, wither(0.5), wither(1), late(0.1), late(0.55), late(1.0, True))
    return enliven(B, [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)], 48, front=dict(sx=0.9, sy=1.05, near=((14, -14), (22, -26), (26, -40), (20, -44)), far=((-14, -14), (-22, -26), (-26, -40), (-20, -44))),
                   look=(dict(bloom=1.0, lift=0.5, sway=-3, eye="half"), dict(bloom=1.1, lift=0.7, sway=3, eye="half"), dict(bloom=0.5, drop=0.4, near=((17, -15), (30, -34), (20, -52), (8, -46)), sway=0), dict(bloom=0.8, near=((18, -14), (32, -28), (30, -44), (20, -42)), sway=1, mouth=0.5)))


def tangle_root_fx():
    """The ground swells and glows; then a barbed root stands up out of it."""
    warn, burst = [], []
    X, Y = R.grid(24, 48)
    earth = dict(zip(range(1, 7), K.EARTH))
    for f in range(3):
        p = M(24, 48)
        w, h = (8, 9.6, 10.6)[f], (2.5, 4.0, 5.5)[f]
        m = p.blob([(12 - w, 48), (12 - w * 0.6, 47 - h * 0.7), (12, 47 - h), (12 + w * 0.6, 47 - h * 0.7), (12 + w, 48)])
        p.put(m, (F_R, F_M, F_M)[f])
        p.put(m & ~R.shift(m, 0, 1), F_C)
        p.put(m & R.shift(m, 0, 2) & R.shift(m, 2, 0) & R.shift(m, -2, 0), earth[2])
        for u in (-w + 1, w - 1):                                       # brightest at the edges of the danger
            p.put(p.rect(12 + u - 1, 45, 12 + u, 47), F_C if f < 2 else F_W)
        for k in range(f + 1):
            u = (-4, 4, 0)[k]
            p.put(p.rect(12 + u, 47 - h - 3 - k * 2, 12 + u + 1, 47 - h - 2 - k * 2), F_M)
        warn.append(p)
    for f in range(4):
        p = M(24, 48)
        top = (12, 3, 5, 24)[f]
        if f < 3:
            c = bez((12, 50), (8, 38), (17 if f < 2 else 18, top + 16), (12.5 if f < 2 else 14, top), n=14)
            m = np.zeros((48, 24), bool)
            for i, (a, b) in enumerate(zip(c, c[1:])):
                m |= p.taper(a, b, 5.4 * (1 - i / 15) + 0.5, 5.4 * (1 - (i + 1) / 15) + 0.5)
            for i, s in ((3, 1), (5, -1), (7, 1), (9, -1)):
                a = c[i]
                r = 5.4 * (1 - i / 15)
                m |= p.poly([(a[0] + s * r * 0.4, a[1] + 2.5), (a[0] + s * (r + 3.6), a[1] - 3.4), (a[0] + s * r * 0.5, a[1] - 2)])
            p.form(m, ROOT, 0.06)
            if f < 2:
                p.put(m & p.ell(c[-1][0], c[-1][1], 3, 7), F_C if f else F_W)
        else:                                                           # it crumbles from the top
            for u, v, r in ((12, 40, 4.4), (8, 32, 2.8), (15, 27, 2.2), (17, 36, 2.4)):
                p.form(p.blob([(u - r, v + r), (u - r * 0.8, v - r), (u + r, v - r * 0.6), (u + r * 0.8, v + r)]), ROOT, 0.05)
        h = (8, 6, 5, 4)[f]
        m = p.blob([(2, 49), (4, 47 - h * 0.5), (8, 47 - h), (12, 47 - h * 0.6), (16, 47 - h), (20, 47 - h * 0.5), (22, 49)])
        p.form(m, earth, 0.08)
        for k in range((5, 5, 3, 0)[f]):
            u, v = 4 + k * 4, 40 - (10, 16, 8, 0)[f] * R.hash01(k, 7) - 4
            r = p.ell(u, v, 1.4, 1.4)
            r &= p.rgba[..., 3] == 0
            p.under(R.dilate(r) & ~r, INK)
            p.put(r, earth[4])
        burst.append(p.done(True, "tangle_root"))
    return [("warn", warn), ("burst", burst)]


# --- The Cracked Bell (64x64, feet at 32, box 34x40) ---------------------------------------------
def _clapper_leg(p, a, foot, far):
    """An iron tongue it walks on: a rod with a heavy pear at its end. foot: middle of its sole."""
    b = -0.22 if far else 0.02
    p.limb(a, (foot[0], foot[1] - 5), 1.7, 1.6, IRON)
    m = p.blob([(foot[0] - 1.6, foot[1] - 8.4), (foot[0] + 1.6, foot[1] - 8.4), (foot[0] + 5.4, foot[1] - 3.8), (foot[0] + 4.2, foot[1]), (foot[0] - 4.2, foot[1]), (foot[0] - 5.4, foot[1] - 3.8)])
    p.form(m, IRON, b + 0.05)


def clapper(x=32.0, up=10.0, deg=0.0, sx=1.0, sy=1.0, gape=6.0, feet=((-7.5, 0.0), (7.5, 0.0)), ph=None, eye="open", hot=0.0, crack=5.0, f=0, waves=0.0, dust=0.0, swirl=None,
            tongue=False, legs=True, look=1.5, back=False, tag="clapper"):
    """up: how high its rim is off the floor; gape: how far we look in under the rim; crack: where the
    crack is on its round (it turns when the bell spins, `back`: it is on the far side)."""
    p = M(64, 64)
    fl = 63.0
    sy *= 0.93
    o = (x, fl - up)
    q = local(o, deg, sx, sy)
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 5.5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 6) for bx, d in ((-4, 0), (4, math.pi)))
    X, Y = R.grid(64, 64)
    if swirl is not None:                                               # the rim sweeping the floor: a flat ring of dust
        for k, (rx, ry) in enumerate(((30, 5.2), (25, 3.6))):
            d = np.sqrt(((X - x) / rx) ** 2 + ((Y - fl + 5.5) / ry) ** 2)
            an = np.degrees(np.arctan2((Y - fl + 5.5) / ry, (X - x) / rx))
            m = (d < 1) & (d > 0.78 - 0.1 * k) & (((an + swirl * 45 + k * 50) % 180) < 125) & (Y < fl)
            p.put(R.dilate(m) & (Y < fl), INK)
            p.put(m, STONE[4 + k])
            p.put(m & (Y > fl - 5.5), STONE[6 - k])
    if legs:
        for i, (u, h) in enumerate(feet):
            _clapper_leg(p, q((-5 + 10 * i, 0))[0], (x + u, fl - h), i == 0)
    # crown loop
    c = q((0, -38))[0]
    m = p.ell(c[0], c[1], 5.6, 5.4)
    p.form(m, IRON, 0.04, radius=2)
    p.put(p.ell(c[0], c[1], 2.6, 2.5), INK)
    # the bell
    prof = [(-18.5, 0), (-18.2, -3.2), (-15.0, -8.5), (-13.2, -17), (-11.8, -26), (-8.5, -31.5), (0, -33.6)]
    pts = prof + [(-u, v) for u, v in prof[-2::-1]]
    body = p.poly(K.xform(K.spline(pts, False), o, deg, sx, sy))
    U, V = p.xf(o[0], o[1], deg)
    rim = p.ell(o[0], o[1], 18.2 * sx, max(gape, 1.0), math.radians(deg))
    w = 13 + 5 * np.clip(1 - V / 12, 0, 1)
    t = 0.50 + 0.46 * (U / sx / w) * 0.62 + (V / sy - 14) * 0.009
    t = np.where(U / sx / w > 0.80, t - 0.20, t)                         # turns away again at the edge
    p.ring(body | (rim if gape > 0 else body))
    p.tone(body, BRONZE, t, outline=False, th=(0.22, 0.38, 0.62, 0.79))
    # rain has run down it and left green
    for u0, u1, v0, v1 in ((-10.8, -6.0, 13, 31), (-4.6, -2.4, 19, 31), (6.2, 9.4, 21, 30)):
        g = body & (U / sx > u0) & (U / sx < u1 - (30 - V / sy) * 0.05) & (V / sy > v0) & (V / sy < v1)
        p.tone(g, VERD, t, outline=False, th=(0.26, 0.42, 0.68, 0.9))
    for v, h in ((26.5, 2.0), (7.6, 1.6)):                               # two raised hoops
        g = body & (V / sy > v) & (V / sy < v + h + 1)
        p.put(g & (V / sy < v + 1), BRONZE[2])
        gg = g & (V / sy >= v + 1)
        p.tone(gg, BRONZE, t + 0.17, outline=False, th=(0.22, 0.38, 0.62, 0.79))
    # the mouth: seen from a little below, the near lip bright, eyes in the dark
    if gape > 0:
        p.put(rim, INK)
        inner = rim & ~R.erode(rim) & (V < 0)
        p.put(inner, BRONZE[2])
        lip = body & ~rim & (V < 3.0)
        p.put(lip & R.dilate(rim), BRONZE[5])
        if back:
            pass
        else:
            for u in (-5.6, 4.0):
                e = q((u + look, 0.4))[0]
                ew = 4 if gape > 4.5 else 3
                eh = 3 if gape > 5 else 2
                if eye == "x":
                    p.eye(e[0] + 1, e[1], dead=True)
                elif eye == "shut":
                    p.put(p.line((e[0] - 1, e[1] - 0.6), (e[0] + ew - 1, e[1] - 0.6)) & rim, BRONZE[4])
                elif eye == "half":
                    p.put(p.rect(e[0] - 1, e[1], e[0] + ew - 2, e[1] + 1) & rim, F_M)
                else:
                    m = p.rect(e[0] - 1, e[1] - 1, e[0] + ew - 2, e[1] + eh - 2) & rim
                    p.put(m, GOLD[4])
                    if hot >= 1:
                        p.put(p.rect(e[0], e[1] - 1, e[0] + ew - 3, e[1] + eh - 2) & rim, F_W)
                    elif u < 0:
                        p.put(p.px(e[0] - 1, e[1] - 1) & rim, INK)
                    else:
                        p.put(p.px(e[0] + ew - 2, e[1] - 1) & rim, INK)
    if tongue:                                                          # it lolls: a third clapper hangs out
        a = q((2, 1))[0]
        b = (a[0] + 6, fl - 4)
        p.limb(a, b, 1.6, 1.6, RED)
        p.ball(b[0] + 1, b[1] + 0.2, 4.0, 3.6, RED)
    if not back:                                                        # the crack
        c = [(crack, 1), (crack - 2.4, -5), (crack + 0.8, -9), (crack - 2.2, -14), (crack + 0.2, -18), (crack - 1.6, -23)]
        c = q(*[(u * (1 - abs(v) * 0.006), v - (gape * 0.8 / sy if k == 0 else 0)) for k, (u, v) in enumerate(c)])
        m = np.zeros((64, 64), bool)
        for k, (a, b) in enumerate(zip(c, c[1:])):
            m |= p.taper(a, b, 2.3 - 0.36 * k, 1.94 - 0.36 * k)
        m &= body & ~R.dilate(rim)
        p.put(R.shift(m, 1, 0) & body & ~R.dilate(rim), BRONZE[6])
        p.put(m, INK)
        if hot > 0:
            g = R.erode(m)
            p.put(g, F_M if hot < 1 else F_C)
    p.moss(q((-12.6, -23), (-12.8, -29), (-8, -34), (0, -35), (6.4, -33.8), (8.2, -31), (4.4, -30.4), (2.6, -27), (-1.4, -29.6), (-4.4, -25.5), (-7.6, -28), (-9.8, -21)))
    if waves > 0:                                                       # it tolls: hard arcs off both flanks
        for k in range(2):
            r = 22 + waves * 7 + k * 5
            d = np.hypot(X - x, (Y - o[1] + 8) * 1.0)
            an = np.abs(np.degrees(np.arctan2(Y - o[1] + 8, np.abs(X - x))))
            m = (np.abs(d - r) < 1.0 - 0.2 * k) & (an < 40 - 10 * k) & p.rect(2, 2, 61, 60)
            p.under(m, F_C if k == 0 else F_M)
    p.dust(x, fl, 26, dust, f)
    return p.done(True, tag)


def clapper_frames():
    B = keyed(clapper)
    # as found: a fallen bell on its rim, two shut eyes in the gap
    rest = [B(up=(6, 6, 6.6, 6.6)[f], deg=-9, gape=5.4, legs=False, eye="shut") for f in range(4)]
    idle = [B(up=(13.4, 14, 14.6, 14)[f], deg=(0, -1.5, 0, 1.5)[f], hot=0.0, look=(1.5, 1.5, 2.5, 2.5)[f]) for f in range(4)]
    walk = []
    for f in range(6):                                                  # it swings as it goes, like a bell should
        a = 2 * math.pi * f / 6
        walk.append(B(ph=f / 6, up=13.5 + 1.4 * abs(K.sin(a)), deg=9 * K.sin(a)))
    # a: squats until the rim is on the floor, feet out wide
    aw = [B(up=8, sy=0.95, sx=1.03, feet=((-11, 0), (11, 0)), hot=0.3), B(up=6.5, sy=0.86, sx=1.09, feet=((-17, 0), (17, 0)), hot=0.6, gape=5.4),
          B(up=6, sy=0.76, sx=1.18, feet=((-23, 0), (23, 0)), hot=1.0, gape=5.6)]
    a_ = [B(up=18, sy=1.02, sx=0.94, deg=13, feet=((-13, 0), (-3, 2)), hot=1.0, gape=7), B(up=19, sy=0.94, deg=6, feet=((-10, 8), (9, 9)), hot=0.6, gape=8),
          B(up=19, sy=1.02, sx=0.95, deg=-6, feet=((-8, 1), (9, 2)), hot=1.0, gape=7.4)]
    # b: rears back on one foot, mouth to the sky's side, and holds the note
    bw = [B(up=13, deg=-10, feet=((-8, 0), (8, 1)), hot=0.4, gape=7), B(up=13, deg=-22, x=33, feet=((-6, 0), (13, 6)), hot=0.7, gape=9),
          B(up=15, deg=-34, x=35, feet=((-6, 0), (17, 13)), hot=1.0, gape=11, look=2.5)]
    b_ = [B(up=11, deg=12, x=31, sx=1.06, feet=((-10, 0), (9, 0)), hot=1.0, waves=0.3, gape=7, dust=0.2), B(up=12, deg=-6, sx=1.03, feet=((-10, 0), (10, 0)), hot=1.0, waves=1.0, gape=7, dust=0.7),
          B(up=13, deg=4, feet=((-9, 0), (9, 0)), hot=0.4, dust=1.0)]
    # c: tucks its feet in and tips over onto the edge of its rim
    cw = [B(up=8, deg=12, feet=((-5, 0), (6, 0)), hot=0.4), B(up=9, deg=25, x=29, feet=((-3, 0), (3, 3)), hot=0.7, gape=7), B(up=11, deg=39, x=25, legs=False, hot=1.0, gape=8, swirl=0)]
    c_ = [B(up=9, deg=20, x=30, legs=False, hot=1.0, crack=9, gape=7, swirl=1, look=4), B(up=8, deg=0, x=32, legs=False, crack=0, back=True, gape=4.5, swirl=2),
          B(up=9, deg=-20, x=34, legs=False, hot=1.0, crack=-9, gape=7, swirl=3, look=-4), B(up=8, deg=2, x=32, legs=False, hot=1.0, crack=1, gape=6, swirl=4, look=0)]
    # rung silly: sat down on its rim, tongue out
    tired = [B(up=14, deg=(-46, -44, -41, -44)[f], x=34, gape=11, feet=((7, (0, 0, 1, 1)[f]), (18, (5, 6, 7, 6)[f])), eye="half", tongue=True, look=(0, 1, 2, 1)[f]) for f in range(4)]
    hurt = [B(up=14, deg=-24, x=31, feet=((-5, 0), (11, 5)), eye="x", gape=8), B(up=13, deg=13, feet=((-7, 0), (8, 0)), eye="x", gape=7)]
    # it strikes the floor and tolls once; then over on its side, its feet gone their own ways
    def rolled(deg, up, feet, x=32, **k):
        p = B(up=up, deg=deg, x=x, legs=False, eye="x" if k.get("hot") else "shut", **k)
        for u, h in feet:
            p.ball(u, 59.4 - h, 4.6, 3.8, IRON)
        return p
    death = [B(up=15, deg=-30, x=34, feet=((-6, 0), (14, 9)), eye="x", hot=1.0, gape=10, waves=0.5), B(up=17, deg=-9, x=33, feet=((-15, 3), (15, 6)), eye="x", hot=1.0, gape=9),
                  rolled(0, 2.5, ((10, 0), (54, 0)), gape=3, hot=1.0, waves=0.25, dust=0.3, sy=0.95, sx=1.04), rolled(0, 2.5, ((9, 2), (55, 2)), gape=3, hot=1.0, waves=0.6),
                  rolled(5, 4, ((8, 0), (55, 0)), gape=4, hot=0.5, waves=1.0), rolled(-10, 6, ((8, 0), (55, 1)), gape=6), rolled(-34, 12, ((7, 0), (55, 0)), x=34, gape=10),
                  rolled(-68, 17, ((7, 0), (56, 0)), x=40, gape=13), rolled(-84, 18, ((7, 0), (57, 0)), x=44, gape=13, dust=0.5), rolled(-74, 17, ((7, 0), (57, 0)), x=43, gape=13), rolled(-80, 17.6, ((7, 0), (57, 0)), x=44, gape=13)]
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)], 32, front=dict(sx=0.9, deg=0, look=0, feet=((-4, 0), (4, 2)), up=14.5),
                   look=(dict(deg=10, look=-1, crack=5), dict(deg=-14, look=3, eye="half"), dict(deg=9, look=-2, eye="half"), dict(deg=-4, look=1, eye="shut"), dict(deg=0, up=12.6, look=1.5, eye="shut")))


def clapper_wave_fx():
    """The toll running along the floor: a hard crest of sound, open behind."""
    out = []
    X, Y = R.grid(24, 16)
    for f in range(4):
        p = M(24, 16)
        r = (12.4, 13.2, 12.4, 11.6)[f]
        m = p.ell(8.5, 15.5, r + 0.6, r) & ~p.ell(3.0, 17.0, r - 0.4, r - 1.8) & (Y < 15) & (X > 4 + f % 2)
        for k in range(3):                                              # torn along the back
            c = pol((3.0, 17.0), 22 + k * 23 + (f % 2) * 7, r - 0.6)
            m |= p.poly([pol(c, 100 + k * 23, 2.2), pol(c, 195 + k * 12, 4.6), pol(c, -60 + k * 23, 2.2)]) & (Y < 15)
        p.ring(m)
        p.put(m, F_R)
        p.put(m & R.shift(m, 2, 0), F_M)
        p.put(m & ~R.shift(R.shift(m, -2, 1), 0, 1), F_C)
        for k in range(2):
            u = 2 + (k * 5 + f * 3) % 7
            p.under(p.rect(u, 13 - (f + k) % 2, u + 1, 14 - (f + k) % 2), STONE[5])
        out.append(p.done(True, "clapper_wave"))
    return [("roll", out)]


# --- Old Siphon (80x64, feet at 36, box 36x34) ---------------------------------------------------
def _flipper(p, x, fl, up, far, turn=0.0):
    s = local((x, fl - up), turn)
    b = -0.24 if far else 0.0
    p.form(p.blob(s((-4, -5.5), (1.4, -6), (5, -3.2), (9.4, -1.6), (9.4, 0), (-3.4, 0), (-5, -2.6))), LEECH, b)
    if not far:
        for u in (4.0, 6.8):
            p.put(p.line(*s((u - 1, -3), (u, -1))), LEECH[2])


def siphon(x=36.0, tail=(-17.0, -6.0, 4.5), belly=(-3.0, -14.0, 14.0), neck=(8.0, -19.0, 11.5), mouth=(17.0, -20.0, 5.0, 9.5, 0.0), gape=0.6, pipe=(-9.0, 0.0), feet=((-9.0, 0.0), (6.0, 0.0)),
           ph=None, eye="open", hot=0.0, drip=0.0, bubble=0.0, air=None, spit=False, slosh=0.0, f=0, glow=False, tag="siphon"):
    """A chain of rounds makes the body: tail, belly, neck (x, y, r from the feet) and the mouth
    (x, y, half width, half height, turn). gape: how open it is; pipe: (x, lean) where the spout leaves
    the back; air: phase of the streaks it sucks in; slosh: the splash of a belly flop."""
    p = M(80, 64)
    fl = 63.0
    P = lambda u, v: (x + u, fl + v)  # noqa: E731
    X, Y = R.grid(80, 64)
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 4 * K.cos(a + d), max(0.0, K.sin(a + d)) * 3.5) for bx, d in ((-8, 0), (6, math.pi)))
    if slosh > 0:                                                       # water thrown out on both sides
        for s in (-1, 1):
            for k in range(3):
                u = s * (19 + k * 5.5 + slosh * 3)
                h = (9 - k * 2.2) * (1.15 - slosh * 0.6)
                m = p.poly([(x + u - 3.4, fl), (x + u + s * 1.5, fl - h), (x + u + 3.4, fl)]) & p.rect(2, 2, 77, 62)
                p.ring(m)
                p.put(m, WATER[4])
                p.put(m & ~R.shift(m, 0, 1), WATER[6])
    _flipper(p, x + feet[0][0] + 5, fl, feet[0][1], True, -feet[0][1] * 5)
    # the lead pipe grown into its back
    t, b, n, m_ = P(*tail[:2]), P(*belly[:2]), P(*neck[:2]), P(*mouth[:2])
    root = (x + pipe[0], b[1] - belly[2] * 0.72)
    q = local(root, pipe[1])
    tube = q((0, 5), (0, -9.5), (-1.4, -12.6), (-4.4, -14.0), (-9.6, -14.0))
    m = np.zeros((64, 80), bool)
    for a, c in zip(tube, tube[1:]):
        m |= p.taper(a, c, 2.9, 2.9)
    p.form(m, IRON, 0.06)
    for u0, v0, u1, v1 in ((-4.4, -4.4, 4.4, -2.0), (-12.4, -18.0, -9.4, -10.0)):          # collar and spout lip
        p.slab(q((u0, v0), (u1, v0), (u1, v1), (u0, v1)), IRON, 0.05, radius=2, lip=6)
    sp = q((-12.4, -14))[0]
    if drip:
        c = (sp[0] - 0.5, sp[1] + 5 + drip * 22)
        d = (p.ell(c[0], c[1], 1.7, 1.8) | p.rect(c[0] - 0.5, c[1] - 3, c[0], c[1])) & (Y < fl - 1)
        p.under(R.dilate(d) & ~d, INK)
        p.put(d, WATER[4])
        p.put(d & (X > c[0] - 0.5) & (Y < c[1]), WATER[6])
    if bubble > 0:
        c = (sp[0] - bubble * 0.6, sp[1] - bubble * 0.5)
        d = p.ell(c[0], c[1], bubble, bubble)
        p.put(R.dilate(d) & ~d, INK)
        p.put(d, WATER[3])
        p.put(d & ~R.erode(d), WATER[5])
        if bubble > 2:
            p.put(p.rect(c[0] + bubble * 0.2, c[1] - bubble * 0.6, c[0] + bubble * 0.2 + 1, c[1] - bubble * 0.6), WATER[6])
    # the body in one piece
    back = max(1.5, mouth[3] * 0.86 - mouth[2] * 0.5)
    ring_at = (m_[0] - back * K.cos(math.radians(mouth[4])), m_[1] - back * K.sin(math.radians(mouth[4])))
    body = p.taper(t, b, tail[2], belly[2]) | p.taper(b, n, belly[2], neck[2]) | p.taper(n, ring_at, neck[2], mouth[3] * 0.86)
    body &= Y < fl
    bt = np.minimum(p.ball_t(b[0], b[1], belly[2] * 1.4, belly[2] * 1.15), 1.0)
    p.tone(body, LEECH, K.form(body) * 0.62 + bt * 0.42, th=(0.22, 0.40, 0.66, 0.90))
    # pale swollen belly
    pale = p.ell(b[0] + belly[2] * 0.34, b[1] + belly[2] * 0.72, belly[2] * 0.98, belly[2] * 0.66) & R.erode(body)
    p.put(R.dilate(pale) & body, LEECH[2])
    p.tone(pale, LILAC, K.form(pale) * 0.9 + 0.02, outline=False, th=(0.26, 0.44, 0.74, 0.98))
    # rings round its length
    for a, c, ra, rc, ts in ((t, b, tail[2], belly[2], (0.42, 0.86)), (b, n, belly[2], neck[2], (0.34, 0.92))):
        d = math.hypot(c[0] - a[0], c[1] - a[1]) or 1
        ux, uy = (c[0] - a[0]) / d, (c[1] - a[1]) / d
        for k in ts:
            r = ra + (rc - ra) * k
            o = (a[0] + ux * d * k, a[1] + uy * d * k)
            c3 = bez((o[0] + uy * r * 1.05, o[1] - ux * r * 1.05), (o[0] + uy * r * 0.4 + ux * 3.6, o[1] - ux * r * 0.4 + uy * 3.6), (o[0] - uy * r * 0.2 + ux * 3.6, o[1] + ux * r * 0.2 + uy * 3.6),
                     (o[0] - uy * r * 0.5 + ux * 2, o[1] + ux * r * 0.5 + uy * 2), n=8)
            for s, e in zip(c3, c3[1:]):
                g = p.line(s, e) & body & ~pale
                p.put(g, LEECH[2])
                p.put(R.shift(g, 1, 0) & body & ~pale & (Y < o[1]), LEECH[5])
    # pond weed over its shoulders
    p.moss([(b[0] - belly[2] * 0.95, b[1] - belly[2] * 0.2), (b[0] - belly[2] * 0.7, b[1] - belly[2] * 0.78), (b[0] - 1, b[1] - belly[2] * 1.05), (b[0] + 3, b[1] - belly[2] * 0.88), (b[0] - 1.5, b[1] - belly[2] * 0.62),
            (b[0] - belly[2] * 0.4, b[1] - belly[2] * 0.28), (b[0] - belly[2] * 0.62, b[1] + 1)])
    # eyes: two beads on the brow
    for u, v in ((-6.5, -0.88), (-1.0, -1.0)):
        c = (m_[0] + u + mouth[4] * 0.06, m_[1] + v * mouth[3] - 1.4)
        p.form(p.ell(c[0], c[1], 3.2, 3.0), LEECH, 0.06)
        if eye == "open":
            p.eye(c[0], c[1] - 1, hot, 2, 2)
        elif eye == "x":
            p.eye(c[0], c[1], dead=True)
        else:
            p.put(p.rect(c[0] - 1, c[1], c[0] + 1, c[1]), LEECH[1] if eye == "shut" else F_R)
    # the mouth: a round of lip, pegs all the way round
    rx, ry, an = mouth[2], mouth[3], math.radians(mouth[4])
    lip = p.ell(m_[0], m_[1], rx, ry, an)
    p.form(lip, LILAC, 0.10, radius=3)
    k = 0.38 + 0.40 * gape
    if gape > 0.12:
        ho = p.ell(m_[0] + 0.5, m_[1], rx * k, ry * k, an)
        p.ring(ho, LILAC[1])
        p.put(ho, RED[1])
        deep = p.ell(m_[0] - 0.6, m_[1], rx * k * 0.62, ry * k * 0.62, an)
        p.put(deep, INK)
        if glow:
            p.put(p.ell(m_[0] - 0.4, m_[1], rx * k * 0.46, ry * k * 0.46, an), F_M)
            p.put(p.ell(m_[0] - 0.4, m_[1], rx * k * 0.26, ry * k * 0.26, an), F_C)
        n_ = 8 if ry > 8 else 6
        ca, sa = K.cos(an), K.sin(an)
        for i in range(n_):
            g = 2 * math.pi * (i + 0.5) / n_
            e = lambda s: (m_[0] + 0.5 + rx * s * K.cos(g) * ca - ry * s * K.sin(g) * sa, m_[1] + rx * s * K.cos(g) * sa + ry * s * K.sin(g) * ca)  # noqa: E731
            p.put(p.taper(e(k * 1.02), e(k * 0.80), 1.2, 0.8) & (ho | R.dilate(ho)), CREAM[5] if K.sin(g) > -0.3 else CREAM[4])
    else:
        a, c = K.xform([(0.5, -ry * 0.6), (1.2, ry * 0.6)], m_, mouth[4])
        p.put(p.line(a, c) & lip, LILAC[1])
    _flipper(p, x + feet[1][0], fl, feet[1][1], False, -feet[1][1] * 5)
    if air is not None:                                                 # streaks running into the mouth
        for k_ in range(6):
            g = -52 + k_ * 21
            r1 = 26 - ((air * 13 + k_ * 5) % 13)
            a = (m_[0] + 4 + r1 * K.cos(math.radians(g)), m_[1] + r1 * K.sin(math.radians(g)))
            c = (m_[0] + 4 + (r1 - 6) * K.cos(math.radians(g)), m_[1] + (r1 - 6) * K.sin(math.radians(g)))
            p.under((p.line(a, c) | (p.line((a[0], a[1] + 1), (c[0], c[1] + 1)) if k_ % 2 else p.line(a, c))) & p.rect(2, 2, 77, 60), CREAM[5] if k_ % 2 else WATER[5])
    if spit:
        for u, v, r in ((8, -1, 2.6), (12, -5, 1.6), (12, 4, 1.7)):
            d = p.ell(m_[0] + u, m_[1] + v, r, r) & p.rect(2, 2, 77, 60)
            p.under(R.dilate(d) & ~d, INK)
            p.put(d, WATER[4])
            p.put(d & ~R.shift(d, 0, 1), WATER[6])
    return p.done(True, tag)


def siphon_frames():
    B = keyed(siphon)
    # as found: a waterlogged sack on its side, a bubble going in and out of the spout
    rest = [B(tail=(-21, -5, 4.5), belly=(-6, -11 - 0.4 * BEAT[f], 12 + 0.4 * BEAT[f]), neck=(8, -9, 9), mouth=(17, -8, 5, 7, 6), gape=0, eye="shut", pipe=(-9, -16), feet=((-14, 0), (3, 0)),
              bubble=(1.6, 2.6, 3.8, 2.8)[f]) for f in range(4)]
    idle = [B(belly=(-3, -14 - 0.4 * BEAT[f], 14 + 0.4 * BEAT[f]), neck=(8, -19 + 0.5 * BEAT[f], 11.5), mouth=(17, -20 + 0.8 * BEAT[f], 5.5, 9.5, 4), gape=(0.8, 0.85, 1.0, 0.85)[f], drip=(0.1, 0.35, 0.6, 0.85)[f]) for f in range(4)]
    walk = []
    for f in range(6):                                                  # humps along: the belly runs from back to front
        a = 2 * math.pi * f / 6
        s, c = K.sin(a), K.cos(a)
        walk.append(B(ph=f / 6, tail=(-17 + 2 * s, -6, 4.5), belly=(-3 + 1.5 * c, -14 - 1.2 * s, 14), neck=(8 + 1.5 * s, -19 + 1.2 * c, 11.5), mouth=(17 + 1.6 * s, -20 + 1.6 * c, 5.5, 9.5, 4 + 4 * c), gape=0.8, pipe=(-9 + c, -4 * s)))
    # a: gulps itself full, head thrown back over a ballooning belly, lips shut
    aw = [B(belly=(-3, -15, 15), neck=(6, -23, 11), mouth=(14, -27, 6, 8, -20), gape=0.2, hot=0.4), B(belly=(-1, -16.5, 16.5), neck=(2, -30, 10), mouth=(8, -37, 6.5, 7, -48), gape=0.1, hot=0.6, pipe=(-11, -12)),
          B(belly=(0, -18, 18), neck=(-2, -34, 9.5), mouth=(3, -43, 7, 6.6, -68), gape=0.0, hot=1.0, pipe=(-13, -24), feet=((-11, 0), (8, 0)))]
    a_ = [B(belly=(-3, -13, 13), neck=(12, -21, 9), mouth=(25, -23, 5, 9, -4), gape=1.0, hot=1.0, spit=True, pipe=(-9, 12), feet=((-11, 0), (6, 0))), B(belly=(-2, -13.5, 13.5), neck=(10, -20, 10), mouth=(21, -22, 5, 9.4, -6), gape=0.9, hot=1.0, spit=True, pipe=(-9, 6)),
          B(belly=(-3, -13.5, 13.5), neck=(8, -19, 11), mouth=(18, -20, 5, 9, 0), gape=0.6, hot=0.3)]
    # b: stands up on its tail, all belly, flippers off the floor
    bw = [B(tail=(-14, -6, 5), belly=(-2, -17, 14), neck=(5, -26, 11), mouth=(12, -30, 5.5, 9, -14), gape=0.4, hot=0.4), B(tail=(-10, -6, 6.5), belly=(-3, -20, 13.5), neck=(3, -36, 10), mouth=(11, -41, 5, 8.4, -14), gape=0.5, hot=0.7, feet=((-8, 3), (9, 9)), pipe=(-11, -18)),
          B(tail=(-6, -7, 8), belly=(-4, -23, 12.5), neck=(-1, -42, 9.5), mouth=(7, -50, 5, 8, -10), gape=0.7, hot=1.0, feet=((-8, 0), (9, 16)), pipe=(-12, -26))]
    b_ = [B(tail=(-24, -6, 5), belly=(-3, -9.5, 13), neck=(11, -10, 10), mouth=(22, -10, 5.5, 8.5, 6), gape=1.0, hot=1.0, slosh=0.25, feet=((-15, 0), (6, 0)), pipe=(-8, 12)), B(tail=(-24, -6, 5), belly=(-3, -10, 12.5), neck=(11, -11, 10), mouth=(21, -11, 5.5, 8.5, 6), gape=0.8, hot=0.6, slosh=0.8, feet=((-15, 0), (6, 0)), pipe=(-8, 8)),
          B(tail=(-20, -6, 5), belly=(-3, -12, 13), neck=(9, -15, 11), mouth=(19, -16, 5.5, 9, 4), gape=0.6, hot=0.3)]
    # c: flat to the floor, thin as a hose, and nothing but mouth
    cw = [B(belly=(-5, -11, 11.5), neck=(8, -15, 10), mouth=(18, -17, 7, 11, 2), gape=0.8, hot=0.4), B(tail=(-23, -5, 4), belly=(-8, -9, 9.6), neck=(6, -13, 9), mouth=(17, -17, 9, 14, 2), gape=1.0, hot=0.7, feet=((-15, 0), (4, 0)), air=0.0),
          B(tail=(-27, -5, 4), belly=(-12, -8, 8.6), neck=(3, -12, 8.5), mouth=(15, -18, 11, 17, 0), gape=1.15, hot=1.0, feet=((-19, 0), (3, 0)), pipe=(-15, 14), glow=True, air=0.3)]
    c_ = [B(tail=(-26, -5, 4), belly=(-8 - 0.0 * f, -10 - f * 1.6, 10 + f * 1.6), neck=(5, -14, 9.5), mouth=(16, -18, 11, 17, 0), gape=(1.1, 1.18, 1.1)[f], hot=1.0, feet=((-18, 0), (4, 0)), pipe=(-12, (4, -4, 4)[f]), glow=True, air=0.33 * f, f=f) for f in range(3)]
    c_.append(B(tail=(-22, -6, 5), belly=(-5, -13, 13.5), neck=(11, -16, 11), mouth=(26, -17, 5, 11, 0), gape=0.0, hot=1.0, feet=((-14, 0), (8, 0)), pipe=(-9, 16)))
    # the hiccups: on its back foot, full to the brim, mouth hanging
    tired = [B(tail=(-20, -6, 5), belly=(-3, -13.5 - (0, 0, 1.6, 0.6)[f], 14 + (0, 0, 1.4, 0.6)[f]), neck=(10, -12 - (0, 0, 4, 1)[f], 10), mouth=(20, -9 - (0, 0, 5, 1)[f], 5.5, 8.4, 22 - (0, 0, 14, 4)[f]), gape=(0.9, 0.8, 1.1, 0.9)[f], eye="half", feet=((-14, 0), (3, 0)),
               pipe=(-9, 14), bubble=(0, 0, 3.4, 2.2)[f], drip=(0.1, 0.4, 0, 0)[f]) for f in range(4)]
    hurt = [B(belly=(-4, -14, 14), neck=(2, -25, 10.5), mouth=(8, -32, 6, 8.6, -34), gape=0.9, eye="x", pipe=(-11, -22), feet=((-9, 0), (8, 5))), B(belly=(-3, -14, 14), neck=(6, -21, 11), mouth=(14, -25, 5.5, 9, -14), gape=0.7, eye="x", pipe=(-10, -10), feet=((-9, 0), (7, 1)))]
    # all it ever drank goes back up the pipe, and the skin lies down in it
    def leak(p, jet, pool):
        m = p.ell(37, 62, pool, 1.4 + pool * 0.045) & (R.grid(80, 64)[1] < 63)
        p.under(m, WATER[3])
        p.under(R.shift(m, 0, -1), WATER[5])
        for u, v, r in jet:
            d = p.ell(u, v, r, r) & p.rect(2, 2, 77, 61)
            p.under(R.dilate(d) & ~d, INK)
            p.put(d, WATER[4])
            p.put(d & ~R.shift(d, 0, 1), WATER[6])
        return p
    full = dict(belly=(-3, -19, 18.5), neck=(7, -26, 13), mouth=(17, -29, 5.0, 8.4, -16), gape=0.05, eye="x", pipe=(-9, 2), feet=((-10, 0), (8, 0)))
    flat = dict(tail=(-24, -3, 3), belly=(-5, -5, 6.5), neck=(10, -4, 5), mouth=(22, -6, 4.6, 6.4, 24), gape=0.5, eye="shut", pipe=(-8, 38), feet=((-17, 0), (6, 0)))
    death = told(B, B(belly=(-4, -16, 16), neck=(-1, -30, 10), mouth=(3, -40, 7, 8, -50), gape=1.0, eye="x", hot=1, pipe=(-13, -34), feet=((-9, 0), (10, 8)), spit=True), 0.6, B(**full), B(**{**full, "belly": (-3, -19.6, 19.4)}),
                 leak(B(belly=(-3, -17, 16), neck=(8, -21, 11.5), mouth=(18, -22, 5.4, 9, 0), gape=0.3, eye="x", pipe=(-10, 0)), ((13, 15, 3.0), (10, 8, 2.4), (7, 16, 2.0), (4, 10, 1.6), (16, 6, 1.6)), 8),
                 leak(B(tail=(-19, -5, 4.5), belly=(-4, -13, 12.6), neck=(9, -15, 9.6), mouth=(19, -15, 5.4, 8.6, 8), gape=0.5, eye="half", pipe=(-10, 4)), ((12, 22, 2.6), (8, 15, 2.6), (4, 26, 2.2), (5, 40, 2.4), (14, 12, 1.6)), 16),
                 leak(B(tail=(-21, -4, 4), belly=(-4, -9.6, 10), neck=(9, -10, 7.6), mouth=(20, -11, 5, 7.6, 14), gape=0.6, eye="half", pipe=(-9, 12)), ((11, 34, 2.4), (7, 44, 2.4), (5, 55, 2.2)), 24),
                 leak(B(**{**flat, "belly": (-5, -7, 8), "neck": (10, -6, 6), "pipe": (-9, 22), "eye": "half"}), ((13, 46, 2.0), (11, 57, 1.8)), 29), leak(B(**flat, drip=0.35), (), 32), leak(B(**flat), (), 34))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)], 36, front=dict(tail=(-9, -6, 4.5), belly=(0, -15, 14), neck=(2, -24, 11.5), mouth=(6, -25, 6.5, 9.5, 0), feet=((-7, 0), (7, 1.5)), pipe=(-4, 0)),
                   look=(dict(mouth=(17, -14, 5.5, 9.5, 24), neck=(9, -17, 11.5), gape=0.9), dict(mouth=(16, -12, 5.5, 9.0, 34), neck=(9, -16, 11), gape=0.2, belly=(-3, -15, 15)), dict(mouth=(13, -29, 5.5, 8.4, -26), neck=(6, -23, 11), gape=0.3, belly=(-3, -15, 15), bubble=2.4, eye="half"), dict(mouth=(15, -25, 5.5, 9, -10), neck=(7, -21, 11.5), gape=1.0, bubble=4.0, eye="half")))


def siphon_glob_fx():
    """A gob of cistern water with something in it."""
    out = []
    for f in range(4):
        p = M(16, 16)
        w, h = ((5.6, 4.6), (5.0, 5.0), (4.6, 5.4), (5.0, 5.0))[f]
        m = p.blob([(8 + w, 8), (8.6, 8 - h), (8 - w * 0.6, 8 - h * 0.7), (8 - w - (1.4, 0.6, 0, 0.6)[f], 7.5), (8 - w * 0.6, 8 + h * 0.7), (8.6, 8 + h)])
        p.form(m, WATER, 0.02, cuts=(0.2, 0.38, 0.62, 0.86))
        p.put(m & ~R.shift(m, -1, 0) & p.rect(8, 3, 15, 10), WATER[6])
        p.put(p.rect(9, 5, 10, 5), CREAM[6])
        c = pol((7.4, 8.8), f * 90, 1.0)
        p.put(p.rect(c[0] - 0.5, c[1] - 0.5, c[0] + 0.5, c[1] + 0.5), MOSS[1])
        out.append(p.done(False, "siphon_glob"))
    return [("fly", out)]


def siphon_wash_fx():
    """The splash that runs along the floor: a curling lip of water."""
    out = []
    for f in range(4):
        p = M(24, 16)
        k = BEAT[f]
        m = p.blob([(1, 16), (5, 12.5 - k * 0.5), (10, 8 - k), (15, 4 - k * 0.7), (20, 4.4 - k * 0.5), (22, 7.5), (19.4, 7.4), (17.6, 9), (19, 12), (21.6, 16)]) & p.rect(0, 0, 23, 14)
        p.form(m, WATER, 0.0, cuts=(0.2, 0.36, 0.62, 0.84))
        top = m & ~R.shift(m, 0, 1)
        p.put(top | (R.shift(top, 0, 1) & p.rect(14, 0, 23, 15) & m), WATER[6])
        for a in range(2):
            u = 6 + a * 5 + f % 2
            p.put(p.line((u, 14), (u + 3, 11)) & m, WATER[5])
        for u, v in (((19, 2), (13, 3)), ((21, 3), (11, 4)), ((20, 2), (9, 6)), ((18, 2), (14, 2)))[f]:
            p.under(p.rect(u, v, u + 1, v + 1), WATER[6])
        out.append(p.done(True, "siphon_wash"))
    return [("roll", out)]


# --- The Eavesdropper (64x64, feet at 30, box 18x42) ---------------------------------------------
def _ear(p, root, ang, ln, flare, hot=0.0, far=False, turn=0.42):
    """A trumpet of an ear: narrow at the head, flaring to a wide mouth. turn: how far we look into it."""
    b = -0.2 if far else 0.04
    q = local(root, -ang)
    m = p.poly(K.spline(q((0, -2.2), (ln * 0.45, -2.8), (ln * 0.78, -flare * 0.55), (ln, -flare)), False) + K.spline(q((ln, flare), (ln * 0.78, flare * 0.55), (ln * 0.45, 2.8), (0, 2.2)), False))
    c = q((ln, 0))[0]
    e = p.ell(c[0], c[1], flare * turn, flare, math.radians(-ang))
    p.form(m | e, LILAC, b)
    for u in (0.42, 0.66):                                              # two folds
        w = 2.6 if u < 0.5 else flare * 0.42
        p.put(p.line(*q((ln * u, -w), (ln * u + 1, w * 0.7))) & m & ~e, LILAC[2])
    p.put(R.dilate(e) & m, LILAC[1])
    p.put(e, LILAC[4 if far else 6])
    i = p.ell(c[0], c[1], flare * turn - 1.2, flare - 1.5, math.radians(-ang))
    p.put(i, PETAL[3 if far else 4])
    d = q((ln - flare * turn * 0.35, 0))[0]
    p.put(p.ell(d[0], d[1], flare * turn * 0.62, flare * 0.62, math.radians(-ang)) & i, PETAL[2])
    k = p.ell(d[0], d[1], max(1.0, flare * turn * 0.40), flare * 0.36, math.radians(-ang)) & i
    p.put(k, INK if hot <= 0 else F_M if hot < 1 else F_C)


def _hand(p, a, h, ang, spread=16.0, bend=1, far=False, l1=10.0, l2=10.0, fl=7.5):
    """A thin sleeve and four long quiet fingers pointing along ang."""
    b = -0.22 if far else 0.0
    el = ik(a, h, l1, l2, bend)
    for k in range(4):
        g = ang + (k - 1.5) * spread
        j = pol(h, g, fl * (0.5 if k else 0.4))
        t = pol(j, g - 10 * bend, fl * (0.55 if k else 0.35))
        p.limb(h, j, 1.1, 0.9, LILAC)
        p.limb(j, t, 0.9, 0.7, LILAC)
    p.segment(a, el, (2.6, 2.6, 2.3), CLOTH, 0.4, b)
    p.segment(el, h, (2.3, 2.9, 3.2), CLOTH, 0.2, b)
    p.ball(h[0], h[1], 1.9, 1.9, LILAC)


def eavesdrop(x=30.0, crouch=0.0, lean=0.0, head=(1.0, 0.0), tilt=0.0, ears=((152.0, 17.0, 8.6), (24.0, 17.0, 8.6)), near=(9.0, 15.0, -80.0), far=(-7.0, 14.0, -95.0), mouth=0.0, hot=0.0, up=0.0,
              hem=0.0, ph=None, sx=1.0, f=0, dust=0.0, bend=(-1, 1), spread=14.0, dead=False, turn=0.42, tag="eavesdrop"):
    """ears: (angle, length, flare) of the far and the near one; near / far: hands from the shoulders
    (x, y, where the fingers point); up: how high the hem is off the floor."""
    p = M(64, 64)
    fl = 63.0
    base = (x, fl - up)
    sh = (x + lean, fl - up - 33 + crouch)
    hd = (sh[0] + head[0], sh[1] - 6.5 + head[1])
    # feet: two soft toes under the hem
    st = (0, 0)
    if ph is not None:
        a = 2 * math.pi * ph
        st = (4.5 * K.cos(a), -4.5 * K.cos(a))
    for i, s in enumerate(st):
        if up < 3:
            p.form(p.ell(x - 3 + 7 * i + s, fl - 1.4, 4.0, 2.4) & (R.grid(64, 64)[1] < fl), LILAC, -0.25 if i == 0 else -0.05)
    fh = (sh[0] + far[0], sh[1] + far[1])
    _hand(p, (sh[0] - 5, sh[1] + 3), fh, far[2], spread, bend[0], True)
    _ear(p, (hd[0] - 3, hd[1] - 1.5), ears[0][0], ears[0][1], ears[0][2], hot, True, turn)
    # the robe: narrow shoulders, one long fall of cloth, a torn mossy hem
    w = (9.8 + crouch * 0.16) * sx
    hx0 = x - hem
    rb = p.poly(K.spline([(sh[0] - 7.4, sh[1] + 3), (sh[0] - 5, sh[1] - 1.5), (sh[0] + 5, sh[1] - 1.5), (sh[0] + 7.4, sh[1] + 3), ((sh[0] + x) / 2 + 7.6 * sx, (sh[1] + base[1]) / 2), (x + w * 0.96 - hem * 0.3, base[1] - 5)], False)
                + [(x + w - hem * 0.4, base[1] - 1.6), (x + w * 0.62 - hem * 0.5, base[1] - 4), (x + w * 0.3 - hem * 0.7, base[1] - 0.6), (x - hem * 0.8, base[1] - 3.6), (hx0 - w * 0.4, base[1] - 0.4), (hx0 - w * 0.66, base[1] - 3.4),
                   (hx0 - w - hem * 0.4, base[1] - 1)] + K.spline([(hx0 - w * 0.94, base[1] - 6), ((sh[0] + x) / 2 - 7.6 * sx, (sh[1] + base[1]) / 2), (sh[0] - 7.4, sh[1] + 3)], False))
    p.form(rb, CLOTH, 0.03)
    for u0, u1 in ((-2.4, -4.2), (2.8, 3.6)):                           # two long folds
        a, b = (sh[0] + u0, sh[1] + 11), (x + u1 * sx - hem * 0.5, base[1] - 5)
        c = bez(a, (a[0], a[1] + 5), (b[0], b[1] - 8), b, n=8)
        for s, e in zip(c, c[1:]):
            g = p.line(s, e) & rb
            p.put(g, CLOTH[2])
            p.put(R.shift(g, 1, 0) & rb, CLOTH[5])
    X, Y = R.grid(64, 64)
    m = rb & (Y > base[1] - 4.6 - 1.6 * K.nsin(X * 0.9))
    p.tone(m, MOSS, K.form(rb) + 0.02, outline=False, th=(0.3, 0.55, 0.95, 1.2))
    _ear(p, (hd[0] + 4.0 * K.cos(math.radians(ears[1][0])), hd[1] - 2.5 - 2.5 * K.sin(math.radians(ears[1][0]))), ears[1][0], ears[1][1] + 1, ears[1][2], hot, False, turn)
    # hood, its tip hanging back, and the face that isn't one
    q = local(hd, tilt)
    hood = p.blob(q((-7.6, 7), (-9.2, 0), (-7.4, -7), (-1.5, -10.2), (5.4, -8.6), (8.6, -2.6), (7.6, 4), (4.0, 8.2), (-3, 8.8)))
    tip = p.blob(q((-3, -9.8), (-9, -7.8), (-13.5, -2.5), (-13.0, 3.5), (-10.6, 1), (-7.5, -1)))
    p.form(hood | tip, CLOTH, 0.10)
    p.put(p.line(*q((-6.8, -2.6), (-5.4, 5.6))) & hood, CLOTH[2])
    face = p.blob(q((-2.6, -4.0), (2.4, -6.6), (7.4, -4.2), (7.8, 1.8), (4.8, 7.0), (0.2, 6.2), (-2.8, 1.8)))
    p.ring(face, CLOTH[1])
    p.form(face, CREAM, 0.0, outline=False, cuts=(0.16, 0.36, 0.74, 1.2))
    U, V = p.xf(hd[0], hd[1], tilt)
    p.put(face & (V > 3.4 - U * 0.1), CREAM[2])                          # the hood's shade where eyes should be
    c = q((4.0, 2.8))[0]
    if mouth > 0.1:
        o = p.ell(c[0], c[1] - mouth * 0.6, 1.5 + mouth * 1.6, 1.0 + mouth * 3.4, math.radians(tilt))
        p.put(o, INK)
        if hot >= 1 and mouth > 0.6:
            p.put(p.ell(c[0], c[1], 1.3, 1.8), F_M)
    elif dead:
        p.put(p.line((c[0] - 2, c[1] + 1), (c[0], c[1])) | p.line((c[0], c[1]), (c[0] + 2, c[1] + 1)), INK)
    else:
        p.put(p.line((c[0] - 1.5, c[1]), (c[0] + 2, c[1])), CREAM[2])
    nh = (sh[0] + near[0], sh[1] + near[1])
    _hand(p, (sh[0] + 5, sh[1] + 3), nh, near[2], spread, bend[1])
    p.dust(x, fl, 27, dust, f)
    return p.done(True, tag)


def eavesdrop_frames():
    B = keyed(eavesdrop)
    # as found: on its heels, both ears and both hands flat to the wall
    rest = [B(x=28, crouch=13 + BEAT[f] * 0.5, lean=7, head=(1, 2), ears=((24, 17, 8.6), (-2, 17, 9.0)), near=(17, -7, 80), far=(16, -13, 85), spread=9, bend=(1, 1), turn=0.24) for f in range(4)]
    tw = ((0, 0), (0, 3), (-4, 0), (0, 0))
    idle = [B(crouch=(0, 0.5, 1, 0.5)[f], ears=((152 + tw[f][0], 17, 8.6), (24 + tw[f][1], 17, 8.6)), near=(8, 15 + (0, 0, 1, 1)[f], -80), far=(-7, 14 + (0, 1, 1, 0)[f], -95), tilt=(0, 0, 3, 3)[f]) for f in range(4)]
    walk = []
    for f in range(6):                                                  # tiptoes, fingers first
        a = 2 * math.pi * f / 6
        walk.append(B(ph=f / 6, crouch=2 + abs(K.sin(a)), lean=4, head=(3, 1), hem=2.0 + K.cos(a), near=(12 + 2 * K.sin(a), 10 - K.cos(a), -20 + 8 * K.sin(a)), far=(-5, 12, -80),
                      ears=((150 + 5 * K.cos(a), 17, 8.6), (28 + 5 * K.sin(a), 17, 8.6))))
    # a: folds up like a hare, ears laid flat back, fingers on the floor
    aw = [B(crouch=8, lean=3, near=(12, 16, -60), ears=((160, 17, 8.4), (60, 17, 8.4)), hot=0.3), B(crouch=15, lean=6, head=(3, 3), near=(13, 13, -40), far=(6, 14, -50), ears=((168, 17, 8), (140, 17, 8)), hot=0.6, sx=1.15),
          B(crouch=20, lean=8, head=(4, 5), near=(14, 9, -14), far=(6, 10, -30), ears=((178, 19, 7.4), (158, 20, 7.6)), hot=1.0, sx=1.35)]
    a_ = [B(x=26, up=5, lean=14, crouch=3, head=(4, 1), tilt=14, near=(13, 6, 0), far=(10, 0, 10), ears=((184, 18, 7), (164, 19, 7.4)), hem=5, mouth=0.4, hot=1.0, spread=20), B(x=27, up=11, lean=9, crouch=6, head=(4, 2), tilt=8, near=(14, 3, 10), far=(11, -4, 25), ears=((170, 18, 8), (140, 18, 8)), hem=4, mouth=0.4, hot=0.6, spread=22),
          B(x=28, up=8, lean=6, crouch=7, head=(3, 3), tilt=12, near=(14, 13, -50), far=(8, 15, -60), ears=((146, 16, 8), (112, 13, 8)), hem=-2, mouth=0.5, hot=1.0, spread=22)]
    # b: rears back, both ears swung forward round its mouth like the halves of a horn
    bw = [B(lean=-2, ears=((100, 17, 8.6), (30, 17, 8.6)), near=(10, 6, 40), far=(3, 4, 60), hot=0.3, mouth=0.2), B(lean=-5, head=(-1, 0), tilt=-12, ears=((62, 18, 8.8), (4, 18, 8.8)), near=(13, -1, 50), far=(8, -5, 70), hot=0.6, mouth=0.4),
          B(lean=-9, head=(-2, 1), tilt=-20, ears=((44, 20, 9.4), (-16, 20, 9.4)), near=(12, 7, 30), far=(3, -8, 70), hot=1.0, mouth=0.7, hem=-2)]
    b_ = [B(lean=7, crouch=3, head=(4, 1), tilt=10, ears=((158, 18, 7.6), (128, 18, 8)), near=(6, 14, -140), far=(-9, 8, 190), mouth=1.25, hot=1.0, hem=2), B(lean=6, crouch=3, head=(4, 1), tilt=8, ears=((164, 18, 7.6), (136, 18, 8)), near=(6, 14, -130), far=(-10, 9, 200), mouth=1.1, hot=1.0, hem=3),
          B(lean=2, crouch=1, head=(2, 0), ears=((154, 17, 8.4), (60, 17, 8.4)), near=(8, 15, -90), far=(-8, 13, -100), mouth=0.4)]
    # c: tall as it goes, both arms up over the hanging ears
    cw = [B(crouch=-1, ears=((190, 17, 8.6), (-10, 17, 8.6)), near=(14, -4, 60), far=(-14, -4, 120), bend=(1, -1), hot=0.3), B(crouch=-3, ears=((206, 17, 8.6), (-26, 17, 8.6)), near=(19, -9, 75), far=(-17, -10, 105), bend=(1, -1), hot=0.6, spread=18),
          B(crouch=-4, ears=((222, 17, 8.6), (-42, 17, 8.6)), near=(18, -12, 78), far=(-16, -13, 102), bend=(1, -1), hot=1.0, spread=22, mouth=0.3)]
    c_ = [B(crouch=15, head=(1, 2), ears=((124, 17, 8.6), (56, 17, 8.6)), near=(19, 13, -14), far=(-19, 13, 194), bend=(1, -1), hot=1.0, spread=12, mouth=0.7, dust=0.15, sx=1.3), B(crouch=17, head=(1, 3), ears=((112, 17, 8.6), (68, 17, 8.6)), near=(20, 11.4, -6), far=(-20, 11.4, 186), bend=(1, -1), hot=1.0, spread=13, mouth=0.6, dust=0.6, sx=1.35),
          B(crouch=15, head=(1, 3), ears=((130, 17, 8.6), (50, 17, 8.6)), near=(19, 13, -8), far=(-19, 13, 188), bend=(1, -1), hot=0.4, spread=11, dust=1.0, sx=1.3), B(crouch=8, head=(1, 1), ears=((146, 17, 8.6), (32, 17, 8.6)), near=(14, 15, -40), far=(-13, 15, 220), bend=(1, -1), hot=0.0, sx=1.1)]
    # open: leans in with a hand behind each ear, straining to hear
    tired = [B(x=25, crouch=5 + BEAT[f] * 0.4, lean=9 + BEAT[f] * 0.5, head=(4, 3), tilt=16, ears=((96, 17, 9.4), (-2 + BEAT[f] * 2, 15, 10.2)), near=(10, -11, 60), far=(-4, -13, 80), bend=(1, 1), turn=0.55, spread=11) for f in range(4)]
    hurt = [B(x=36, lean=-9, crouch=1, head=(-3, 1), tilt=-22, ears=((196, 16, 8), (62, 17, 8.6)), near=(13, 2, 40), far=(-13, 6, 150), mouth=0.9, hem=-3, spread=22), B(x=33, lean=-5, head=(-1, 0), tilt=-12, ears=((176, 17, 8), (44, 17, 8.6)), near=(12, 8, 10), far=(-11, 9, 180), mouth=0.5, hem=-1, spread=20)]
    # it listens: nothing. Then it lies down and lays its ears over its face; one of them comes up once more
    heed = dict(x=31, lean=0, head=(1, -1), tilt=0, ears=((140, 18, 10.4), (40, 18, 10.4)), near=(7, -3, 74), far=(-8, 12, -95), spread=8)
    low = dict(x=29, crouch=20, lean=3, head=(3, 5), tilt=20, near=(13, 9, -12), far=(-13, 9, 195), dead=True, sx=1.35, spread=9)
    over = ((202, 17, 7.6), (-52, 14, 8.6))
    death = told(B, B(x=39, lean=-12, crouch=1, head=(-4, 1), tilt=-34, ears=((206, 17, 8), (66, 14, 8.6)), near=(14, -8, 60), far=(-14, -4, 130), mouth=1.2, hem=-4, spread=26, hot=1.0, bend=(1, -1)),
                 0.6, B(**heed), B(**{**heed, "ears": ((150, 18, 10.8), (30, 18, 10.8)), "tilt": 3}), B(**{**heed, "ears": ((168, 17, 9), (8, 17, 9)), "tilt": 8, "crouch": 2, "near": (8, 6, 20)}), 0.35, 0.72,
                 B(**low, ears=((190, 17, 8), (-20, 15, 8.4))), B(**low, ears=over), B(**low, ears=((196, 17, 7.8), (34, 16, 9))), B(**low, ears=((196, 17, 7.8), (46, 16, 9.4))), B(**low, ears=over))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)], 30, front=dict(lean=0, head=(-1, 0), ears=((118, 17, 8.6), (62, 17, 8.6)), near=(5, 14, -85), far=(-5, 14, -95)),
                   look=(dict(ears=((152, 17, 8.6), (2, 17, 9.4)), tilt=10, head=(2, 1)), dict(ears=((100, 17, 8.6), (-6, 18, 9.6)), tilt=14, head=(3, 2), lean=4, near=(11, -6, 70)), dict(ears=((180, 18, 9.4), (74, 17, 8.6)), tilt=-10, head=(-1, 0), lean=-2, near=(9, 12, -60)), dict(ears=((140, 15, 8), (40, 15, 8)), tilt=0, near=(4, 6, 120), far=(-4, 6, 60), crouch=1.5)))


def eavesdrop_shriek_fx():
    """A thrown scream: three hard crests, the first the brightest, barbed at both ends."""
    out = []
    X, Y = R.grid(24, 24)
    for f in range(4):
        p = M(24, 24)
        k = (0, 0.7, 1.2, 0.6)[f]
        for i, (cx, r, h, c0, c1) in enumerate(((5.4 - k * 0.6, 4.4, 5.4, F_R, F_M), (10.2 - k * 0.5, 6.4, 8.0, PETAL[4], PETAL[5]), (15.0, 6.6, 10.0, LILAC[5], CREAM[6]))):
            m = p.ell(cx, 12, r, h) & ~p.ell(cx - 4.0, 12, r + 0.2, h * 1.06)
            for d in (-1, 1):                                           # barbs along the crest
                a = (cx + r * 0.72, 12 + d * h * 0.52)
                m |= p.poly([(a[0] - 1.6, a[1] - 1.6), (a[0] + 2.6, a[1] + d * 0.6), (a[0] - 1.6, a[1] + 1.6)])
            m &= p.rect(1, 1, 22, 22)
            p.ring(m)
            p.put(m, c0)
            p.put(m & R.shift(m, 1, 0), c1)
        out.append(p.done(False, "eavesdrop_shriek"))
    return [("fly", out)]


# --- Wickweaver (64x64, box 26x24 on (32, 40); hangs, the engine draws its thread) ----------------
WICK = dict(zip(range(1, 7), (K.hx("1c1428"), K.hx("33243c"), K.hx("543a4a"), K.hx("7a5658"), K.hx("a5806e"), K.hx("cfae90"))))      # charred cotton
PAPER = (K.hx("4a2438"), K.hx("7c3c3c"), K.hx("ab5f42"), K.hx("cf8a54"), K.hx("dcb084"))                    # a paper lantern with the light down
LEGS = ((66, 15, 78, 13), (34, 16, 84, 14), (4, 16, 70, 14), (-30, 12, 44, 13))         # (knee angle up from sideways, length, how far the shin turns down, length), top to bottom


def _lantern(p, o, deg, rx, ry, lit, f=0, torn=0.0):
    """The paper belly: hoops of split cane, a flame behind the paper. lit: 0 out .. 1 white."""
    q = local(o, deg)
    m = p.poly(K.spline(q((-rx * 0.46, -ry), (rx * 0.46, -ry), (rx * 0.88, -ry * 0.52), (rx, 0.4), (rx * 0.84, ry * 0.58), (rx * 0.42, ry), (-rx * 0.42, ry), (-rx * 0.84, ry * 0.58), (-rx, 0.4), (-rx * 0.88, -ry * 0.52))))
    p.ring(m)
    U, V = p.xf(o[0], o[1], deg)
    d = np.hypot(U / rx * 1.0, (V + ry * 0.22) / ry)
    if lit <= 0:
        t = p.ball_t(o[0], o[1], rx, ry)
        idx = (t > 0.24).astype(int) + (t > 0.50) + (t > 0.80)
        cols = PAPER[:4]
    else:
        g = 0.42 + 0.44 * lit
        idx = (d < g * 1.30).astype(int) + (d < g * 0.98) + (d < g * 0.62)
        cols = (PAPER[1], F_R, F_M, F_C)
    for k, c in enumerate(cols):
        p.put(m & (idx == k), c)
    for v in (-0.56, -0.12, 0.34, 0.74):                                # the hoops
        hoop = m & (np.abs(V + v * ry + 1.6 * (1 - (U / rx) ** 2) - 0.8) < 0.55)
        for k, c in enumerate((PAPER[0], PAPER[1], F_R, F_M) if lit > 0 else (PAPER[0], PAPER[0], PAPER[1], PAPER[2])):
            p.put(hoop & (idx == k), c)
    if lit > 0.3:                                                       # the flame itself
        c = q((0.3 * (1, 0, -1, 0)[f % 4], ry * 0.34))[0]
        s = 2.4 + 1.6 * lit
        fl = p.ell(c[0], c[1], s * 0.62, s * 0.8) | p.poly([(c[0] - s * 0.6, c[1]), (c[0] + (0.6, 0, -0.6, 0)[f % 4], c[1] - s * 1.7), (c[0] + s * 0.6, c[1])])
        p.put(fl & m, F_W)
    if torn > 0:
        for a, b in (((-0.2, -0.8), (0.3, -0.2)), ((0.3, -0.2), (-0.1, 0.4))):
            p.put(p.taper(*q((a[0] * rx, a[1] * ry), (b[0] * rx, b[1] * ry)), torn, torn) & m, INK)
    for v, w in ((-ry - 0.6, 0.50), (ry + 0.4, 0.46)):                  # cane rings at both ends
        p.slab(q((-rx * w, v - 1.4), (rx * w, v - 1.4), (rx * w, v + 1.4), (-rx * w, v + 1.4)), WICK, 0.08, radius=2, lip=5)
    n = q((0, -ry - 3.4))[0]                                            # the spinneret
    p.form(p.ell(n[0], n[1], 2.4, 2.2), WICK, 0.1)
    return m


def wickweaver(x=32.0, y=18.5, deg=0.0, rx=11.0, ry=9.6, lit=0.6, legs=LEGS, swing=0.0, lift=0.0, reach=1.0, fold=False, eye="open", hot=0.0, f=0, tips=0.0, wax=(), torn=0.0, floor=None, ripple=0.0,
               legs2=None, tag="wickweaver"):
    """(x, y): the middle of the lantern; deg: how the whole beast tilts; lift: degrees every leg is
    raised; legs / legs2: near (right) and far (left) legs; fold: legs drawn in round the lantern."""
    p = M(64, 64)
    o = (x, y)
    q = local(o, deg)
    th = q((0, ry + 4.8))[0]                                            # the chest hangs under the lantern
    ends = []

    def leg(side, k, L):
        a0, l1, turn, l2 = L[k]
        a0 = a0 + lift + ripple * K.sin(f * math.pi / 2 + k * 1.3 + side)
        s = local(th, deg)
        h = s((side * (2.4 + 0.5 * k), (-3.4, -1.6, 0.4, 2.4)[k]))[0]
        an = math.radians(a0)
        kn = (h[0] + side * l1 * reach * K.cos(an) , h[1] - l1 * reach * K.sin(an))
        an2 = math.radians(a0 - turn)
        e = (kn[0] + side * l2 * reach * K.cos(an2), kn[1] - l2 * reach * K.sin(an2))
        kn, e = (K.xform([z], h, deg * 0.55, pivot=h)[0] for z in (kn, e))
        if floor is not None:
            e = (e[0], min(e[1], floor))
            kn = (kn[0], min(kn[1], floor - 3))
        b = -0.12 if side < 0 else 0.10
        p.limb(h, kn, 1.7, 1.3, WICK)
        p.limb(kn, e, 1.4, 0.7, WICK)
        p.form(p.ell(kn[0], kn[1], 1.9, 1.8), WICK, b + 0.1)
        ends.append(e)
    if not fold:
        for k in (1, 3, 0, 2):
            leg(-1, k, legs2 or legs)
            leg(1, k, legs)
    _lantern(p, o, deg, rx, ry, lit, f, torn)
    if fold:                                                            # the frame of a lantern, if you don't look twice
        p.put(p.ell(x, y + 2, 2.2, 2.8), F_R)
        p.put(p.ell(x, y + 2.4 - 0.5 * (f % 2), 1.2, 1.8), F_M)
        for u in (-1.0, -0.42, 0.42, 1.0):
            c = bez(*q((u * 2, ry + 3), (u * (rx + 5), ry + 1), (u * (rx + 6.5), -ry * 0.8), (u * 3.6, -ry - 2.4)), n=12)
            m = np.zeros((64, 64), bool)
            for a, b in zip(c, c[1:]):
                m |= p.taper(a, b, 0.8, 0.8)
            p.ring(m)
            p.put(m, WICK[4 if u > 0 else 3])
            kn = c[5]
            p.put(p.rect(kn[0] - 0.5, kn[1], kn[0] + 0.5, kn[1] + 1), WICK[5])
    # chest and head: a knot of tarred string, four eyes, two hooked jaws
    p.form(p.ell(th[0], th[1], 6.0, 4.6, math.radians(deg)), WICK, 0.02)
    hd = q((0.8, ry + 8.2))[0]
    hq = local(hd, deg)
    if not fold:
        for s in (-1, 1):
            m = p.poly(hq((s * 1.0, 1.6), (s * 4.2, 3.0), (s * 2.6, 6.6), (s * 1.6, 3.6)))
            p.ring(m)
            p.put(m, CREAM[4])
            p.put(m & (R.grid(64, 64)[1] > hd[1] + 4), CREAM[5])
    p.form(p.ell(hd[0], hd[1], 5.0, 3.9, math.radians(deg)), WICK, 0.06)
    for u, v, w in ((-3.0, -0.4, 2), (1.6, -0.4, 2), (-0.6, -2.0, 1), (4.0, -1.4, 1)):
        e = hq((u, v))[0]
        if eye == "x":
            if w == 2:
                p.eye(e[0] + 0.5, e[1] + 0.5, dead=True)
        elif eye == "shut":
            p.put(p.rect(e[0], e[1] + 0.5, e[0] + w - 1, e[1] + 0.5), WICK[1])
        else:
            p.eye(e[0], e[1], hot if w == 2 else 0.5, w, w, shut=eye == "half" and w == 1)
    if tips > 0:                                                        # the leg ends smoulder
        for e in ends:
            p.put(p.ell(e[0], e[1], 0.6 + tips, 0.6 + tips) & p.rect(1, 1, 62, 62), F_M if tips < 1 else F_C)
    for wx, wy, wr in wax:
        m = p.ell(wx, wy, wr, wr * 1.1)
        p.ring(m)
        p.put(m, F_M)
        p.put(m & ~R.shift(m, 0, 1), F_W)
        p.put(p.ell(wx + 0.3, wy, wr * 0.5, wr * 0.6), F_C)
    return p.done(False, tag)


def wickweaver_frames():
    B = keyed(wickweaver)
    up = ((84, 15, 24, 14), (70, 16, 26, 14), (54, 16, 24, 13), (36, 13, 10, 12))                       # all trailing over its back
    wide = ((40, 15, 96, 13), (22, 17, 92, 13), (4, 16, 74, 10), (-10, 12, 40, 10))                    # braced on the floor
    # as found: a dim lantern
    rest = [B(y=18 + (0, 0, 0.6, 0.6)[f], f=f, fold=True, lit=0.0, eye="shut", deg=(-2, 0, 2, 0)[f]) for f in range(4)]
    idle = [B(y=18.4 + 0.6 * BEAT[f], f=f, lit=(0.55, 0.6, 0.68, 0.6)[f], ripple=5) for f in range(4)]
    # a: hauls itself up tight, legs cocked over its back, the lamp flaring
    aw = [B(y=18, lift=10, lit=0.7, hot=0.4), B(y=17.5, rx=12, ry=9, legs=((78, 14, 60, 14), (56, 15, 66, 14), (34, 15, 66, 13), (6, 12, 40, 12)), lit=0.85, hot=0.6),
          B(y=16.5, rx=13.2, ry=8.2, legs=((96, 13, 150, 12), (74, 15, 144, 12), (50, 16, 136, 12), (24, 15, 122, 11)), lit=1.0, hot=1.0, tips=0.5)]
    a_ = [B(y=20, rx=9, ry=12, legs=up, lit=1.0, hot=1.0, tips=0.5, f=0), B(y=20.4, rx=8.6, ry=12.4, legs=up, lift=6, lit=1.0, hot=1.0, tips=0.5, f=2), B(y=19.2, rx=12.6, ry=8.4, legs=wide, lit=0.8, hot=0.6, floor=38.5, f=1)]
    # b: swells sideways and lifts three gobs of wax on its raised legs
    thr = ((80, 15, -14, 13), (52, 16, 0, 12), (10, 16, 70, 13), (-30, 12, 44, 12))
    bw = [B(deg=-10, rx=12, lit=0.7, hot=0.4, legs=LEGS, lift=6), B(deg=-22, x=33, rx=13, ry=10.4, lit=0.85, hot=0.6, legs=thr, legs2=LEGS, wax=((49, 10, 1.6),)),
          B(deg=-32, x=33, rx=13.8, ry=11, lit=1.0, hot=1.0, legs=thr, legs2=thr, wax=((50, 7, 2.6), (56, 18, 2.4), (19, 7, 2.4)))]
    b_ = [B(deg=22, x=31, rx=10.4, lit=0.8, hot=1.0, legs=((44, 16, 20, 14), (16, 17, 14, 13), (-14, 15, 20, 12), (-40, 12, 30, 12)), legs2=LEGS, wax=((57, 10, 2.2),)), B(deg=14, rx=10.4, lit=0.65, hot=0.6, legs=((50, 16, 36, 14), (22, 17, 40, 13), (-6, 15, 40, 12), (-36, 12, 36, 12)), legs2=LEGS),
          B(deg=4, lit=0.55, f=2)]
    # c: pulls itself far out to one side, all legs gathered into a fist
    ball = ((30, 10, 120, 11), (6, 11, 110, 11), (-20, 10, 100, 10), (-46, 8, 80, 10))
    cw = [B(deg=14, x=29, lit=0.7, hot=0.4), B(deg=28, x=27, lit=0.85, hot=0.6, legs=ball), B(deg=42, x=27, y=18.6, rx=10.4, ry=10.6, lit=1.0, hot=1.0, legs=ball, tips=0.6)]
    c_ = [B(deg=(26, 0, -26, 0)[f], x=(29, 32, 35, 32)[f], y=(18.4, 19, 18.4, 19)[f], ry=(9.6, 10.4, 9.6, 10.4)[f], f=f, lit=1.0, hot=1.0, legs=((58, 15, 60, 13), (30, 16, 64, 13), (2, 15, 56, 13), (-30, 12, 40, 12)),
            wax=(((22, 44, 1.6), (30, 52, 2.0)), ((32, 48, 2.0), (35, 56, 1.4)), ((44, 44, 1.6), (36, 53, 2.0)), ((32, 46, 1.4), (30, 55, 2.0)))[f]) for f in range(4)]
    # cut down: on its back on the boards, lamp up, legs in the air
    tired = [_on_its_back(f) for f in range(4)]
    hurt = [B(deg=-24, x=34, y=18.5, lit=0.4, eye="x", legs=((86, 14, 40, 12), (60, 15, 20, 12), (30, 15, 10, 12), (-10, 12, 10, 12)), legs2=((60, 14, 90, 12), (30, 15, 90, 12), (0, 14, 80, 12), (-30, 11, 60, 12))),
            B(deg=-12, x=33, lit=0.5, eye="x", lift=12)]
    # a spider's death and a candle's: over on its side, the legs draw in; the light gutters, flares once, and is smoke
    def smoke(p, k):
        for u, v, r in (((28, 15, 2.0),), ((30, 11, 2.8), (27, 16, 1.6)), ((27, 7, 2.4), (31, 12, 2.0)), ((30, 4, 1.8), (28, 9, 1.4)))[k]:
            p.under(p.ell(u, v, r, r) & p.rect(1, 1, 62, 62), STONE[4])
        return p
    shut = ((70, 12, 150, 12), (48, 13, 150, 11), (24, 12, 140, 10), (-4, 10, 130, 9))
    lies = dict(x=26, y=28.4, deg=-78, eye="shut", legs=shut, legs2=shut, floor=38.5)
    death = told(B, B(deg=-34, x=34, y=18.5, lit=1.0, hot=1.0, eye="x", legs=((92, 14, 10, 12), (62, 15, -10, 12), (30, 15, -10, 12), (0, 12, 0, 12))), 0.55,
                 B(y=19, deg=8, lit=0.5, eye="x", legs=((52, 15, 110, 12), (30, 15, 100, 12), (6, 14, 80, 10), (-20, 11, 50, 9)), floor=38.5), 0.55, B(**{**lies, "eye": "x"}, lit=0.35, f=1), B(**lies, lit=0.12, f=2), B(**lies, lit=0.35, f=3),
                 B(**{**lies, "eye": "half"}, lit=1.0, f=0), smoke(B(**lies, lit=0.1), 0), smoke(B(**lies, lit=0.0), 1), smoke(B(**lies, lit=0.0), 2), smoke(B(**lies, lit=0.0), 3), B(**lies, lit=0.0))
    return enliven(B, [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)], 32, dict(rx=9.4, ry=10.2, ripple=2, lift=4),
                   (dict(y=20.6, lit=0.9, lift=-4), dict(y=21.6, lit=1.0, lift=-8, deg=5, hot=0.4), dict(y=21.6, lit=0.9, lift=-8, deg=-5), dict(y=17, lit=0.4, lift=9, eye="shut")))


def _on_its_back(f):
    """Lying on its back at the foot of the box: the lantern on top, the legs curling and uncurling."""
    p = M(64, 64)
    s = (0, 1, 2, 1)[f]
    fl = 39.5
    hd = (17, fl - 4.6)
    p.form(p.blob([(24, fl - 7), (31, fl - 8.4), (42, fl - 7), (45, fl - 2), (40, fl), (26, fl), (22, fl - 2.6)]), WICK, 0.02)
    for side in (-1, 1):                                                # legs in the air, knees out
        for k in range(4):
            a = (32 + side * (9 + k * 1.6), fl - 5)
            kn = (a[0] + side * (5 + k * 2.2), a[1] - 14 + k * 4.0 - (s if k % 2 else 2 - s) * 0.6)
            e = (kn[0] - side * (3.4 - k * 2.4), kn[1] - 9 + k * 2.0 + (s if k % 2 else 2 - s) * 1.0)
            if k == 3:
                kn, e = (a[0] + side * 6, fl - 5 - s * 0.5), (a[0] + side * 13, fl - 1)
            p.limb(a, kn, 1.7, 1.3, WICK)
            p.limb(kn, e, 1.4, 0.7, WICK)
            p.form(p.ell(kn[0], kn[1], 1.9, 1.8), WICK, 0.12)
    _lantern(p, (33, fl - 16 + s * 0.4), 8, 11.6, 9.2, 0.42 + 0.08 * s, f)
    hq = local(hd, 160)
    for sd in (-1, 1):
        m = p.poly(hq((sd * 1.0, 1.6), (sd * 4.2, 3.0), (sd * 2.6, 6.6), (sd * 1.6, 3.6)))
        p.ring(m)
        p.put(m, CREAM[4])
    p.form(p.ell(hd[0] + 3, hd[1], 5.4, 4.2), WICK, 0.06)
    for u, w in ((0.4, 2), (4.6, 2)):
        p.put(p.rect(hd[0] + u, hd[1] - 0.5, hd[0] + u + 1, hd[1] + 0.5), F_R)
    return p.done(False, "wickweaver.tired")


def wickweaver_wax_fx():
    """A gob of burning wax: a pale heart, a flame all round that licks as it turns."""
    out = []
    for f in range(4):
        p = M(16, 16)
        m = p.ell(8, 8, 4.4, 4.4)
        for k in range(4):
            a = f * 22 + k * 90 + 20
            m |= p.poly([pol((8, 8), a - 34, 4.2), pol((8, 8), a + 12, 6.9 if (k + f) % 2 else 5.8), pol((8, 8), a + 30, 3.6)])
        p.ring(m)
        p.put(m, F_R)
        p.put(p.ell(8, 8, 4.4, 4.4), F_M)
        p.put(p.ell(8.4, 7.7, 3.2, 3.2), F_C)
        p.put(p.ell(8.8, 7.2, 1.8, 1.8), F_W)
        out.append(p.done(False, "wickweaver_wax"))
    return [("fly", out)]


ENEMIES = {
    "tollbar": rows(tollbar_frames),
    "tangle": rows(tangle_frames),
    "clapper": rows(clapper_frames),
    "siphon": rows(siphon_frames),
    "eavesdrop": rows(eavesdrop_frames),
    "wickweaver": rows(wickweaver_frames),
}
ENEMY_FX = {
    "tollbar_coin": rows(tollbar_coin_fx),
    "tangle_root": rows(tangle_root_fx),
    "clapper_wave": rows(clapper_wave_fx),
    "siphon_glob": rows(siphon_glob_fx),
    "siphon_wash": rows(siphon_wash_fx),
    "eavesdrop_shriek": rows(eavesdrop_shriek_fx),
    "wickweaver_wax": rows(wickweaver_wax_fx),
}
