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

from .mini_ruins_kit import (BEAT, BRONZE, CLOTH, CREAM, F_C, F_D, F_M, F_R, F_W, GOLD, INK, IRON, LEECH, LILAC, M, MOSS, PETAL, RED, ROOT,
                             STONE, VERD, WATER, WOOD, bez, fade, fall_apart, ik, local, pol, rows)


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
    B = tollbar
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
    last = B(crouch=8, lean=10, bar=(-12, 36, 10), eye="x", lid=0.2, sag=8, hand=(-10, 6), feet=((-9, 0), (9, 0)), piv=(5, -8))
    seeds = ((24, 58, -5, -12, 0), (43, 58, 3, 10, 0), (30, 48, -4, -60, 0), (62, 48, -1, 12, 0), (38, 34, 5, 42, 5), (33, 19, -12, -28, 3))

    def spill(p, k):
        for cx, cy, t in (((34, 26, 0), (52, 24, 1), (44, 18, 0)), ((26, 44, 1), (58, 40, 0), (66, 50, 1)), ((14, 60.4, 0), (71, 60.4, 0), (50, 60.4, 0)), ((14, 60.4, 0), (71, 60.4, 0), (50, 60.4, 0)))[k]:
            p.coin(cx, cy, 2.2, t)
    death = [B(crouch=0, lean=-26, bar=(88, 28, 12), eye="x", hot=1, lid=0.7, mouth=1, hand=(-10, -9), feet=((-4, 0), (10, 5)), coins=((14, 10, 2.2, 0), (20, 5, 2.2, 1))), last,
             *fall_apart(last, seeds, 62, tag="tollbar.death", steps=(0.3, 0.62, 0.9, 1.0), extra=spill)]
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired),
            ("hurt", hurt), ("death", death)]


def toll_coin_fx():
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
        out.append(p.done(False, "toll_coin"))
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
    B = tangle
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
    last = B(sink=3, lean=6, sy=0.88, sx=1.06, near=limp_n, far=limp_f, bloom=0.5, drop=1.0, eye="x", mouth=0.8, sway=3)
    seeds = ((14, 74, -2, 4, 0), (82, 74, 2, -4, 0), (32, 68, -6, -24, 0), (64, 68, 6, 26, 0), (48, 62, 0, 14, 0), (30, 46, -9, -60, 0), (68, 48, 9, 60, 0), (50, 40, 3, 30, 9))
    death = [B(lean=-16, sy=1.06, near=((14, -18), (30, -50), (42, -50), (40, -62)), far=((-16, -16), (-30, -40), (-42, -40), (-41, -54)), eye="x", mouth=1.0, sway=-4, bloom=1.2, hot=1), last,
             *fall_apart(last, seeds, 78, tag="tangle.death", steps=(0.3, 0.62, 0.9, 1.0))]
    return [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)]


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
    B = clapper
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
    last = B(up=7, deg=11, sy=0.96, feet=((-16, 0), (17, 0)), eye="x", gape=6)
    seeds = ((16, 60, -3, -20, 0), (49, 60, 3, 20, 0), (20, 48, -6, -34, 0), (45, 48, 6, 30, 0), (31, 34, -2, 24, 2), (38, 20, 9, 70, 4))
    death = [B(up=15, deg=-30, x=34, feet=((-6, 0), (14, 9)), eye="x", hot=1.0, gape=10, waves=0.5), last, *fall_apart(last, seeds, 62, tag="clapper.death", steps=(0.3, 0.62, 0.9, 1.0))]
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)]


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
    B = siphon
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
    last = B(tail=(-22, -6, 5), belly=(-4, -11.5, 13), neck=(9, -10, 10), mouth=(19, -9, 5.5, 8.4, 18), gape=0.9, eye="x", pipe=(-9, 12), feet=((-15, 0), (4, 0)))
    seeds = ((18, 58, -5, -12, 0), (58, 56, 5, 40, 0), (44, 54, 2, 12, 0), (30, 54, -2, -14, 0), (24, 32, -13, -66, 0))

    def puddle(p, k):
        w = (12, 22, 29, 30)[k]
        m = p.ell(37, 62, w, (1.6, 2.4, 3.0, 2.6)[k]) & (R.grid(80, 64)[1] < 63)
        p.under(m, WATER[3])
        p.under(R.shift(m, 0, -1), WATER[5])
        p.put(m & ~R.shift(m, 0, 1) & (p.rgba[..., 3] > 0) & np.all(p.rgba == np.array(WATER[3], np.uint8), axis=-1), WATER[5])
    death = [B(belly=(-4, -16, 16), neck=(-1, -30, 10), mouth=(3, -40, 7, 8, -50), gape=1.0, eye="x", hot=1, pipe=(-13, -34), feet=((-9, 0), (10, 8)), spit=True), last,
             *fall_apart(last, seeds, 62, tag="siphon.death", steps=(0.3, 0.62, 0.9, 1.0), extra=puddle)]
    return [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a_), ("b_windup", bw), ("b", b_), ("c_windup", cw), ("c", c_), ("tired", tired), ("hurt", hurt), ("death", death)]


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


ENEMIES = {
    "tollbar": rows(tollbar_frames),
    "tangle": rows(tangle_frames),
    "clapper": rows(clapper_frames),
    "siphon": rows(siphon_frames),
}
ENEMY_FX = {
    "toll_coin": rows(toll_coin_fx),
    "tangle_root": rows(tangle_root_fx),
    "clapper_wave": rows(clapper_wave_fx),
    "siphon_glob": rows(siphon_glob_fx),
    "siphon_wash": rows(siphon_wash_fx),
}
