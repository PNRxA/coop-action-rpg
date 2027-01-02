"""The rare foes of the Mossy Ruins (44x40, feet at 22): the Cutpurse Newt (hugs a purse as big as
itself, runs), Mosswink (a tussock that is one shut eye) and the Crumbcaller (a beggar-bird with a wooden
whistle). They share the ramps and the painter of redraw/mini_ruins_kit.py.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .foe_kit import apart, mirrored, roomy
from .mini_ruins_kit import (CREAM, F_C, F_M, F_W, GOLD, INK, LILAC, M, MOSS, RED, WOOD, bez, fall_apart, ik, local, ramp, rows)

NEWT = ramp("171433", "26305a", "37507a", "4f7c8e", "7cab9e", "bcd8b4")       # slate blue, wet
BELLY = ramp("4a1c30", "7a3034", "ac4e34", "cc7438", "d69a58", "dcb880")      # the orange a newt keeps underneath
PURSE = ramp("26162a", "4a2838", "76443e", "a26c48", "c4945e", "d8b888")
SACK = ramp("241a34", "443448", "6c5658", "947c68", "b8a282", "d6c8a4")       # sackcloth
FEATHER = ramp("1a1730", "2c2c4a", "44486a", "666e8a", "949cac", "ccd0cc")

BREAD = ramp("3a1c2c", "6e3b34", "a05c30", "d4943e", "d8bc7c", "e4d8a8")

FL = 31.0
AX = 22                                   # the feet, in the cell


def cell():
    return roomy(M, 44, 40, 6, 8)


# --- Cutpurse Newt (box 16x14) -------------------------------------------------------------------
def cutpurse(x=13.0, y=0.0, lean=0.0, feet=((-2.5, 0.0), (3.0, 0.0)), ph=None, purse=(6.0, -5.8, 5.6, 0.0), tail=0.0, eye="open", grin=True, f=0, coins=(), over=False, head=(0.0, 0.0), flat=False, alone=False, bite=None, tag="cutpurse"):
    """purse: (x, y, r, tilt) from the hips' foot point; over: it carries the purse above its head; alone: only the purse
    is there; bite: where its near hand is, if not round the purse (from the shoulder)."""
    p = cell()
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 5) for bx, d in ((0, 0), (0, math.pi)))
    hip = (x, FL - 6 + y)
    q = local(hip, lean)
    # ribbon tail: flat, wide, always a beat behind
    w = 1.6 * K.sin(2 * math.pi * f / 8)
    t0 = q((-1, 0))[0]
    c = bez(t0, (t0[0] - 6, t0[1] + 3 - tail), (t0[0] - 6 - tail, t0[1] - 7 - w), (max(-3.5, t0[0] - 10), t0[1] - 9 + w - tail * 0.3), n=12)
    m = np.zeros((p.h, p.w), bool)
    for i, (a, b) in enumerate(zip(c, c[1:])):
        m |= p.taper(a, b, 2.2 - abs(i - 5) * 0.14, 2.2 - abs(i - 4) * 0.14)
    m &= p.rect(-5, -7, 36, 29)
    if alone:
        m &= False
    p.form(m, NEWT, -0.1)
    for a, b in list(zip(c, c[1:]))[2:10]:
        p.put(p.line(a, b) & m, BELLY[4])
    for i, (u, up) in enumerate(() if alone else feet):
        a = q((-1 + 2.4 * i, 0))[0]
        ft = (x + u, FL - up)
        kn = ik(a, (ft[0], ft[1] - 1.4), 3.6, 3.6, -1)
        b = -0.2 if i == 0 else 0.0
        p.limb(a, kn, 1.7, 1.4, NEWT if i else {k: NEWT[max(1, k - 1)] for k in NEWT})
        p.limb(kn, (ft[0], ft[1] - 1.2), 1.3, 1.0, NEWT if i else {k: NEWT[max(1, k - 1)] for k in NEWT})
        p.form(p.poly([(ft[0] - 1.6, ft[1]), (ft[0] - 1.2, ft[1] - 2), (ft[0] + 2, ft[1] - 2), (ft[0] + 4.2, ft[1])]), NEWT, b + 0.05)
    # a slim body, orange underneath
    nk = q((0.6, -11.6))[0]
    body = p.taper(hip, nk, 3.5, 2.5)
    if not alone:
        p.form(body, NEWT, 0.05)
    pc = (hip[0] + purse[0], hip[1] + 6 + purse[1])
    r = purse[2]

    def bag():
        s = local(pc, purse[3])
        neck = p.poly(s((-2.0, -r + 0.6), (-3.2, -r - 2.4), (-1.0, -r - 1.6), (0.4, -r - 2.8), (1.8, -r - 1.6), (3.4, -r - 2.2), (2.0, -r + 0.6)))
        p.form(neck, PURSE, 0.05)
        m = p.blob(s((0, -r), (r * 0.72, -r * 0.62), (r * 1.06, r * 0.2), (r * 0.76, r * 0.92), (0, r), (-r * 0.76, r * 0.92), (-r * 1.06, r * 0.2), (-r * 0.72, -r * 0.62)))
        p.form(m, PURSE, 0.05)
        p.put(p.line(*s((-2.6, -r + 0.4), (2.6, -r + 0.4))), GOLD[2])         # the string
        pt = p.poly(s((-1.4, 0.0), (r * 0.62, -1.0), (r * 0.72, r * 0.52), (-0.8, r * 0.60))) & m
        p.put(pt, RED[4])
        p.put(pt & ~R.shift(pt, 0, -1), RED[3])
        g = s((-r * 0.42, -r * 0.30))[0]                                        # a coin shows through a hole
        p.put(p.rect(g[0] - 1, g[1] - 0.5, g[0], g[1] + 0.5), GOLD[4])
        p.put(p.px(g[0], g[1] - 0.5), GOLD[5])
    if over or alone:
        bag()
    if alone:
        for cx, cy, ct in coins:
            p.coin(cx, cy, 1.8, ct)
        return p.done(True, tag)
    # head: a flat smile on a neck
    h = (nk[0] + 1.0 + head[0], nk[1] - 2.4 + head[1])
    s = local(h, lean * 0.5)
    hd = p.blob(s((-4.2, 1.6), (-4.4, -1.6), (-1.6, -4.2), (2.0, -3.6), (5.6, -1.4), (7.0, 0.8), (5.2, 2.6), (0, 3.4)))
    p.form(hd, NEWT, 0.08)
    jaw = hd & p.poly(s((-2.4, 1.6), (8, 0.8), (8, 5), (-2.4, 5)))
    p.put(jaw, BELLY[5])
    p.put(p.line(*s((-0.4, 1.4), (6.2, 0.9))) & hd, NEWT[1])
    if grin:
        c_ = s((3.6, 1.6))[0]
        p.put(p.rect(c_[0], c_[1], c_[0] + 1, c_[1]), GOLD[4])                 # the gold tooth
        p.put(p.px(c_[0], c_[1]), GOLD[5])
    e = s((0.8, -1.8))[0]
    if eye == "x":
        p.eye(e[0], e[1], dead=True)
    elif eye == "shut":
        p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])), NEWT[1])
    else:
        k = 1.5 if eye == "open" else 2.4
        m = p.ell(e[0], e[1], k + 0.4, k + 0.4)
        p.ring(m, NEWT[1])
        p.put(m, CREAM[5])
        p.put(p.rect(e[0], e[1] - 0.5, e[0] + (1 if eye == "open" else 0), e[1] + 0.5), INK)
    if not over:
        bag()
    # both arms round the purse
    s0 = q((1.2, -7))[0]
    hand = (pc[0] + r * 0.42, pc[1] + 1.4) if not over else (pc[0] + 0.5, pc[1] + r - 0.6)
    if flat:
        hand = (s0[0] + 5, FL - 1)
    if bite:
        hand = (s0[0] + bite[0], s0[1] + bite[1])
    el = ik(s0, hand, 5.0, 5.0, -1 if over else 1)
    p.limb(s0, el, 1.3, 1.1, NEWT)
    p.limb(el, hand, 1.1, 1.0, NEWT)
    p.form(p.ell(hand[0] + 0.4, hand[1], 1.8, 1.5), NEWT, 0.12)
    for cx, cy, ct in coins:
        p.coin(cx, cy, 1.8, ct)
    return p.done(True, tag)


def cutpurse_frames():
    """How it moves: round its purse. It tiptoes as if the thing were asleep, runs as if it were a child, and when nothing
    else helps it goes inside."""
    B = cutpurse
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B(y=0.8 * breath(i, 8), f=i, purse=(6.0, -5.8 - 0.7 * breath(i - 1, 8), 5.6, 3 * breath(i - 1, 8)), head=(0, 0.6 * breath(i - 1, 8))) for i in range(8)]
    # A coin comes out of the purse, is bitten, is good, and goes back in.
    hold = dict(purse=(5.6, -5.6, 5.6, -4), grin=False)
    look = [B(f=0, head=(0.6, 1.4), lean=6, purse=(6, -5.6, 5.6, 0)), B(f=1, head=(1, 2), lean=8, bite=(6.4, 0.2), eye="wide", purse=(6, -5.6, 5.6, 2)), B(f=2, lean=-2, bite=(8.0, -4.6), coins=((23.4, 12.6, 1),), **hold), B(f=3, lean=-2, head=(0.6, 0), bite=(8.0, -5.2), coins=((23, 12, 0),), eye="shut", **hold), B(f=4, lean=-4, head=(0.2, -0.4), bite=(8.4, -5.0), coins=((23.2, 12, 0),), eye="shut", **hold),
            B(f=5, lean=-4, bite=(10.0, -6.4), coins=((25.6, 10, 0),), eye="wide", purse=(5.6, -5.6, 5.6, -4)), B(f=6, lean=-3, bite=(10.0, -6.2), coins=((25.6, 10.4, 1),), eye="wide", purse=(5.6, -5.6, 5.6, -4)), B(f=7, lean=5, head=(0.8, 1.4), bite=(7, -1), purse=(6, -5.6, 5.6, 2)), B(f=8, y=0.6, purse=(6.0, -5.9, 5.7, 4), eye="shut")]
    walk = []
    for i in range(8):                                                     # tiptoe: knees first, and the purse kept level
        a = 2 * math.pi * i / 8
        feet = tuple((3.6 * K.cos(a + d) + 0.3, max(0.0, K.sin(a + d)) * 3.6 + 0.6 * (K.sin(a + d) > 0)) for d in (0, math.pi))
        walk.append(B(x=13, f=i, feet=feet, y=-0.9 * abs(K.sin(a)), lean=5 + 2 * K.sin(2 * a), purse=(6.4, -6.2 + 0.7 * abs(K.sin(a)), 5.6, 3 * K.sin(2 * a - 0.8)), head=(0.3, 0.5 * K.sin(2 * a - 0.6))))
    run = [B(x=12.5, ph=i / 8, f=i * 2, y=-2.4 * abs(K.sin(2 * math.pi * i / 8)), lean=18 + 3 * K.sin(4 * math.pi * i / 8), tail=3.4 + K.sin(2 * math.pi * i / 8), purse=(7.8, -8.0 - 1.2 * K.cos(4 * math.pi * i / 8 - 0.9), 5.2 + 0.3 * K.cos(4 * math.pi * i / 8 - 0.9), 14 + 10 * K.sin(2 * math.pi * i / 8 - 0.6)), head=(0.3, -0.6), eye="wide" if i in (2, 3) else "open") for i in range(8)]
    turn = [mirrored(B(x=13.6, f=1, lean=-4, purse=(3.4, -5.8, 5.6, -8), tail=1), AX), mirrored(B(x=15, f=2, lean=0, feet=((-1.5, 0), (1.6, 1)), purse=(1.0, -6.4, 5.5, -4), tail=2, eye="shut"), AX), B(x=14.6, f=3, lean=2, feet=((-1.5, 1), (1.6, 0)), purse=(1.8, -6.4, 5.5, 6), tail=-2), B(x=13.2, f=4, lean=6, purse=(6.8, -5.8, 5.6, 10), tail=-1)]
    startle = [B(y=1.8, lean=-5, eye="wide", grin=False, purse=(5.6, -5.6, 5.6, -6), tail=-1), B(x=13, y=-5.4, lean=-12, feet=((-4, 5.4), (5, 6.4)), eye="wide", grin=False, purse=(8.0, -9.0, 5.4, 16), tail=4, coins=((25, 5, 0), (29, 10, 1))), B(x=13, y=-3.6, lean=2, feet=((-5, 4), (4, 4)), eye="wide", grin=False, purse=(8.0, -8, 5.4, 4), tail=4, f=1, coins=((28, 1, 1),)),
               B(x=12.6, y=1.4, lean=20, feet=((-6, 0), (4, 1.6)), eye="wide", purse=(7.4, -6.0, 5.5, 12), tail=3, f=2)]
    hop = [B(x=13, y=-2, lean=24, feet=((-7, 0), (-2, 2)), purse=(8.6, -9, 5.2, 16), tail=-1, f=1, eye="wide"), B(x=13, y=-4, lean=12, feet=((-6, 4), (4, 7)), purse=(6.4, -11, 5.3, 4), tail=3, f=2, eye="wide"), B(x=13, y=-4, lean=4, feet=((-4, 6), (5, 7)), purse=(6.6, -12.4, 5.3, -6), tail=5, f=3, eye="wide"), B(x=13, y=-3, lean=8, feet=((-2, 3), (5, 3)), purse=(7.4, -12.8, 5.3, 4), tail=6, f=4, eye="wide")]
    # Out of breath: down goes the purse, and it hangs over it and puffs. It lets go of it with no hand.
    puff = lambda b, f, **k: B(**{"x": 11.4, "y": 2.4 + b, "lean": 42 + 4 * b, "feet": ((-4, 0), (0, 0)), "purse": (10.6, -5.2 + 0.0 * b, 5.3 + 0.2 * b, 4), "tail": -2 + b, "eye": "shut", "grin": False, "f": f, "head": (0.4, 0.8 + b), **k})  # noqa: E731
    spent = [puff(1.4, 0, eye="x"), puff(0.2, 2), puff(1.0, 3), puff(0.2, 4), puff(1.0, 5), puff(0.2, 6), puff(0.7, 7, eye="open", head=(0.2, -0.8)), B(x=12, y=1, lean=20, purse=(8.0, -5.6, 5.5, 4), tail=1, f=8)]
    spent_hit = [puff(0, 1, x=10, lean=20, eye="x", purse=(11.6, -5.6, 5.4, 16), coins=((29, 14, 0),)), puff(0.6, 2, x=11, lean=34, eye="x", purse=(11, -5.4, 5.3, 8), coins=((32, 20, 1),))]
    # It jumps up, holds the purse open, and dives in; the purse closes after it, and then that is gone as well.
    gone = [B(x=14, y=-6, lean=30, feet=((-5, 7), (-1, 9)), purse=(8, -6, 5.6, 0), tail=5, eye="wide"), B(x=17, y=-7, lean=96, feet=((-7, -4 + 10), (-5, 13)), purse=(4.6, -6, 6.0, 0), tail=7, eye="wide", grin=False), B(alone=True, x=16, purse=(4.6, -6.4, 6.6, -6), coins=((27, 10, 0),)), B(alone=True, x=16, y=-3, purse=(4.6, -5.0, 4.0, 14), coins=((29, 18, 1),)), B(alone=True, x=16, y=-4, purse=(4.6, -4.6, 2.2, 40))]
    flinch = [B(x=13.6, lean=-22, feet=((-2, 0), (6, 4)), eye="x", grin=False, purse=(9.4, -7.2, 5.4, 26), tail=3, coins=((26, 4, 0),)), B(x=13, lean=-10, feet=((-2, 0), (4, 1)), eye="x", purse=(7.6, -6.2, 5.5, 12), tail=1, coins=((31, 9, 1),)), B(x=13, y=0.8, lean=4, purse=(6.2, -5.6, 5.6, -4), tail=-1, eye="shut")]
    # Everything it ever took rolls off in all directions, and the purse lies down on it.
    flat = lambda k, tail, coins: B(x=8, y=3.2, lean=72, feet=((-6, 0), (-3, 0)), eye="shut", purse=(17.6, -5.0 + 0.5 * k, 4.8 - 0.5 * k, 84), tail=tail, head=(0.5, 1.6), flat=True, coins=coins)  # noqa: E731
    death = [B(x=13, y=-3, lean=-34, feet=((0, 2), (7, 7)), eye="x", grin=False, purse=(11.0, -8.6, 5.4, 38), tail=4, coins=((24, 2, 0), (30, 7, 1))), B(x=12.6, y=-0.6, lean=-12, feet=((-2, 0), (5, 2)), eye="x", grin=False, purse=(12.0, -11, 5.4, 64), tail=4, coins=((27, -3, 1), (33, 8, 0), (22, 0, 0))), B(x=12, y=1.4, lean=14, feet=((-3, 0), (4, 0)), eye="x", purse=(10.4, -5.8, 5.4, 50), tail=1, coins=((30, 4, 0), (35, 18, 1), (22, 6, 1))),
             B(x=9, y=2.4, lean=48, feet=((-5, 0), (-1, 0)), eye="shut", purse=(13.6, -5.2, 5.2, 66), tail=1, head=(0, 1.0), flat=True, coins=((32, 15, 1), (35, 28, 0), (20, 18, 0))), flat(0, -3, ((33, 24, 0), (29, 24, 1), (21, 27, 1))), flat(1, -1, ((34.4, 29, 1), (30.6, 26, 0), (24, 29, 0))), flat(1.4, 1, ((35, 29, 0), (31.6, 29, 1), (26, 29, 1))), flat(1.4, 0, ((35, 29, 1), (32, 29, 0), (27, 29, 0)))]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("run", run), ("turn", turn), ("startle", startle), ("hop", hop), ("spent", spent), ("spent_hit", spent_hit), ("gone", gone), ("flinch", flinch), ("death", death)]


# --- Mosswink (box 16x14) ------------------------------------------------------------------------
BLADES = ((-7.4, -20, 5), (-4.8, -8, 7), (-2.4, -14, 5.5), (0.6, 4, 8), (3.4, 14, 6), (6.0, 22, 7), (8.2, 32, 4.5))    # (x, lean, length)


def mosswink(x=16.0, w=8.6, h=11.0, lid=0.0, sway=0.0, toes=1.0, ph=None, y=0.0, look=(1.0, 0.0), dead=False, blades=BLADES, lash=1.0, bloom=0.0, tear=0.0, tag="mosswink"):
    """lid: 0 shut .. 1 open wide; toes: how far its feet are out; bloom: a flower in its crown; tear: how far one has run."""
    p = cell()
    b = FL - y - (2.6 if toes > 0 else 0)
    if toes > 0:
        for i, u in enumerate((-5.4, -1.8, 2.0, 5.6)):
            dx, up = 0.0, 0.0
            if ph is not None:
                a = 2 * math.pi * (ph + (i % 2) * 0.5)
                dx, up = 2.0 * K.cos(a), max(0.0, K.sin(a)) * 2.6
            m = p.ell(x + u + dx, FL - up - y - 1.6, 1.9, 1.7 * toes) & (p.grid()[1] < FL)
            p.form(m, LILAC, 0.42)
    top = b - h
    # grass standing out of the crown
    for bx, ln, l in blades:
        s = (x + bx * w / 8.6, top + h * 0.10 + (bx / 8.6) ** 2 * h * 0.42 + 1.5)
        a = math.radians(ln + sway * 6)
        t = (s[0] + l * K.sin(a), s[1] - l * K.cos(a) * 0.95)
        m = p.taper(s, t, 1.2, 0.35)
        p.ring(m)
        p.put(m, MOSS[4 if bx < 0 else 5])
        p.put(m & ~R.shift(m, -1, 0) & p.rect(-6, -8, 37, s[1] - l * 0.4), MOSS[6 if bx > 0 else 5])
    m = p.blob([(x - w - 1.6, b), (x - w - 0.6, b - h * 0.42), (x - w * 0.62, b - h * 0.86), (x, top), (x + w * 0.66, b - h * 0.84), (x + w + 0.8, b - h * 0.40), (x + w + 1.8, b), (x, b + 0.6)]) & (p.grid()[1] < b)
    p.form(m, MOSS, 0.02, cuts=(0.22, 0.42, 0.66, 0.92))
    shut = lid <= 0.05
    c = (x + 0.6, b - h * (0.62 if shut else 0.44))
    rx, ry = w * (0.62 if shut else 0.74), h * 0.40
    if shut:                                                     # one long seam with its lashes laid down
        pts = [(c[0] + u * rx, c[1] + 1.2 + 1.8 * (1 - u * u)) for u in (-1, -0.6, -0.2, 0.2, 0.6, 1)]
        for a, d in zip(pts, pts[1:]):
            p.put(p.line(a, d) & m, MOSS[1])
        for u, d in ((-0.72, -1), (-0.1, 0), (0.55, 1)):
            a = (c[0] + u * rx, c[1] + 2.0 + 1.8 * (1 - u * u))
            p.put(p.line(a, (a[0] + d, a[1] + 1.6 * lash)) & m, MOSS[1])
        if dead:
            p.put(p.line((c[0] - 1, c[1] - 2), (c[0] + 2, c[1] - 1)) & m, MOSS[2])
    else:
        yy = ry * (0.25 + 0.85 * lid)
        e = p.ell(c[0], c[1], rx, yy) & m
        p.ring(e, MOSS[1])
        p.put(e, K.hx("f0dccb"))
        p.put(e & ~R.shift(e, 0, 1), K.hx("cfaeb4"))
        i = p.ell(c[0] + look[0], c[1] + look[1], min(rx, 3.9), 3.9) & e
        p.put(i, F_M)
        p.put(p.ell(c[0] + look[0] + 0.3, c[1] + look[1] - 0.3, 2.7, 2.7) & i, F_C)
        p.put(p.ell(c[0] + look[0], c[1] + look[1], 1.3, 1.9) & i, INK)
        g = (c[0] + look[0] + 1.6, c[1] + look[1] - 2.0)
        p.put(p.rect(g[0], g[1], g[0] + 0.6, g[1] + 0.6) & e, F_W)
        for u, d in ((-0.85, -2.6), (-0.42, -1.2), (0.08, 0.3), (0.52, 1.6), (0.9, 2.8)):        # grass lashes
            a = (c[0] + u * rx, c[1] - yy * math.sqrt(max(0.0, 1 - u * u * 0.8)) - 0.6)
            p.put(p.line(a, (a[0] + d * lash, a[1] - 2.4 * lash)), MOSS[6])
    if tear > 0:
        t = (c[0] + rx * 0.55, c[1] + ry * 0.5 + tear * 5)
        p.put(p.px(t[0], t[1] - 1) | p.rect(t[0], t[1], t[0] + 1, t[1] + 1), K.hx("bfe6ea"))
    if bloom > 0:                                                 # one small flower, on a stalk of its own
        r = 1.0 + 1.5 * bloom
        g = (x + 1, top - 2 - 4.5 * bloom)
        p.put(p.line((x + 0.5, top + 1), g), MOSS[3])
        m = p.ell(g[0], g[1], r, r) if bloom < 0.7 else p.ell(g[0] - r * 0.8, g[1], r * 0.7, r * 0.6) | p.ell(g[0] + r * 0.8, g[1], r * 0.7, r * 0.6) | p.ell(g[0], g[1] - r * 0.8, r * 0.6, r * 0.7) | p.ell(g[0], g[1] + r * 0.7, r * 0.6, r * 0.6)
        p.ring(m)
        p.put(m, LILAC[5])
        p.put(m & ~R.shift(m, 0, 1), LILAC[6])
        p.put(p.rect(g[0] - 0.5, g[1] - 0.5, g[0] + 0.5, g[1] + 0.5), GOLD[5])
    return p.done(True, tag)


def mosswink_frames():
    """How it moves: as little as grass does, and then all at once, because there is only the one eye and it has to see to
    everything."""
    B = mosswink
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    low = tuple((a, ln * 1.1, l * 0.9) for a, ln, l in BLADES)
    shut = lambda b=0.0, **k: B(**{"h": 10.6 + 0.9 * b, "w": 9.4 + 0.2 * b, "toes": 0, "blades": low, "lid": 0.0, "sway": 0.4 * b, **k})  # noqa: E731
    hidden = [shut(breath(i, 8), sway=0.35 * K.sin(2 * math.pi * i / 8)) for i in range(8)]
    # Not that it is looking. A crack of it, one way, the other way, and it was never there.
    hidden_look = [shut(0), shut(0.3, lid=0.12, look=(0.4, 0.4)), shut(0.3, lid=0.2, look=(-2.6, 0.2)), shut(0.3, lid=0.2, look=(-2.6, 0.2)), shut(0.3, lid=0.2, look=(3.0, 0.2)), shut(0.3, lid=0.2, look=(3.0, 0.2)), shut(0.2, lid=0.12, look=(0.4, 0.4)), shut(-0.3), shut(0)]
    peek = [B(h=10.8, w=9.4, toes=0.3, lid=0.15, look=(0.4, 0.6)), B(h=11.6, w=9.2, toes=0.6, lid=0.5, look=(1.2, 0.2), sway=0.4), B(h=13.2, w=8.4, lid=1.05, look=(1.6, 0), sway=-0.8, lash=1.3), B(h=12.0, w=8.6, lid=0.95, look=(1.4, 0), sway=0.4)]
    at = ((1.4, 0), (1.4, 0), (2.4, 0.2), (2.4, 0.2), (-0.6, -0.6), (-1.6, 0.1), (-1.6, 0.1), (0.4, 0))
    idle = [B(h=11.4 + breath(i, 8), lid=0.9, sway=0.8 * K.sin(2 * math.pi * i / 8), look=at[i]) for i in range(8)]
    # Prodded. It swells, and its lid comes up like a lip.
    act = [B(h=9.6, w=10, toes=0.5, lid=0.12, look=(0.4, 0.6), sway=-1), B(h=12, w=9, lid=0.6, sway=1, look=(0.8, 0)), B(h=13.4, w=8.8, lid=0.85, sway=-0.9, look=(1.0, 0)), B(h=14.4, w=9.0, lid=1.0, sway=0.9, look=(0.9, 0), lash=1.2), B(x=15, h=15.4, w=9.3, lid=1.1, sway=-1.4, look=(0.6, 0), lash=1.4), B(x=14, h=16.2, w=9.5, lid=1.2, sway=-2.2, look=(0.2, -0.3), lash=1.6)]
    bite = [B(x=21, y=3, h=13, w=10.4, lid=1.15, sway=-3.4, look=(1.6, 0.6), lash=1.9), B(x=23, y=0.6, h=8.6, w=11.4, lid=0.0, sway=-3.8, lash=1.8), B(x=20, h=9.4, w=10.6, lid=0.0, sway=2.6, lash=1.4), B(x=17.6, h=10.6, w=9.8, lid=0.14, sway=1.4)]
    # It has bitten on something, and now there is something in its eye.
    rub = lambda i, **k: B(**{"h": 10.8 + 0.7 * breath(i, 4), "w": 9.2, "lid": (0.5, 0.35, 0.5, 0.6)[i % 4], "look": (1.8 * K.cos(i * 1.57), 1.2 * K.sin(i * 1.57)), "sway": 1.2 * K.sin(i * 1.57), "toes": 0.8, **k})  # noqa: E731
    spent = [B(h=10, w=9.8, lid=0.0, sway=-1.6, toes=0.7), rub(0, tear=0.2), rub(1, tear=0.6), rub(2, tear=1.0), rub(3, tear=0.1), rub(4, tear=0.5), rub(5, tear=0.9), rub(6), B(h=11, w=9.4, lid=0.0, toes=0.6), B(h=11, w=9.3, lid=0.3, toes=0.5, look=(0.4, 0.6))]
    hit = [B(x=14.4, h=9.4, w=10, lid=0.0, sway=-2.8, dead=True), B(x=15.2, h=10.4, w=9.4, lid=0.18, sway=-1.4), B(h=11.8, w=8.8, lid=0.5, sway=0.9)]
    closing = [B(h=9.8, w=9.8, toes=0.5, lid=0.3, look=(0.4, 0.4), sway=-0.8), shut(-1.4, sway=1.2), shut(0.6, sway=-0.5)]
    # The one eye falls shut, for good this time; and out of the top of it grows a flower.
    fl = lambda h, bl, k: B(h=h, w=10.2, lid=0.0, toes=0, blades=tuple((a, ln * (1 + 2.2 * k), l * (1 - 0.15 * k)) for a, ln, l in BLADES), bloom=bl)  # noqa: E731
    death = [B(x=15, h=13.4, w=8, y=2.4, lid=1.15, sway=-3, look=(-0.6, -0.6), lash=1.5), B(h=10, w=9.6, lid=0.6, sway=2.0, toes=0.6, look=(0.2, 0.8), tear=0.3), B(h=10.6, w=9.4, lid=0.3, sway=-1, toes=0.4, look=(0.2, 0.9), tear=0.9), fl(9.4, 0, 0.3), fl(8, 0, 0.8), fl(7.4, 0.3, 1), fl(7.4, 0.65, 1), fl(7.4, 1.0, 1), fl(7.4, 1.0, 1)]
    return [("hidden", hidden), ("hidden_look", hidden_look), ("peek", peek), ("idle", idle), ("act", act), ("bite", bite), ("spent", spent), ("spent_hit", hit[:2]), ("shut", closing), ("flinch", hit), ("death", death)]


# --- Crumbcaller (box 16x20) ---------------------------------------------------------------------
def crumbcaller(x=12.0, y=0.0, stoop=0.0, feet=((-2.0, 0.0), (3.0, 0.0)), ph=None, head=(0.0, 0.0, 0.0), arm=(6.0, 3.0), whistle="beak", eye="open", crust=0.0, notes=(), f=0, puff=0.0, flap=0.0, bitten=0, tag="crumbcaller"):
    """head: (x, y, tilt); arm: the sleeve's end from the shoulder; whistle: "hand", "beak" or None;
    crust: how the crust on its string swings, or where it is held up (x, y); notes: (x, y, kind) of what it whistles."""
    p = cell()
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 3.4 * K.cos(a + d), max(0.0, K.sin(a + d)) * 3) for bx, d in ((0.4, 0), (0.8, math.pi)))
    b = FL - 4.4 + y
    for i, (u, up) in enumerate(feet):                                  # stick legs, three toes
        ft = (x + u, FL - up)
        p.limb((x - 1.5 + 3 * i, b - 1), (ft[0], ft[1] - 1), 0.9, 0.8, BELLY)
        m = p.line((ft[0] - 2, ft[1] - 0.6), (ft[0] + 2.6, ft[1] - 0.6))
        p.ring(m)
        p.put(m, BELLY[4 if i else 3])
    t = [(x - 7, b - 4), (x - 11.5, b - 1.4 - flap), (x - 8, b - 0.6), (x - 9.5, b + 1.8 - flap), (x - 4, b)]    # tail feathers out of the coat
    p.form(p.poly(t), FEATHER, 0.0)
    # the coat: a hump, a rope, a ragged hem
    q = local((x, b), stoop)
    coat = p.poly(K.spline(q((7.0, -3), (6.6, -8), (4.6, -12.4), (-0.6, -14.8), (-6.0, -12.4), (-8.4, -6.6), (-8.2, -1.6)), False) + list(q((-6.4, 1.0), (-4.6, -0.6), (-2.6, 1.6), (-0.4, 0.0), (1.8, 1.8), (3.8, 0.0), (6.6, 1.2))))
    p.form(coat, SACK, 0.02)
    p.put(p.line(*q((-7.6, -3.6), (6.8, -3.0))) & coat, SACK[2])
    p.put(p.line(*q((-7.6, -4.6), (6.8, -4.0))) & coat, WOOD[5])
    pt = p.poly(q((-6.4, -11), (-2.8, -11.4), (-2.4, -7.6), (-6.2, -7.4))) & coat        # a patch, too green
    p.put(pt, MOSS[3])
    p.put(pt & ~R.shift(pt, 0, 1), MOSS[4])
    # head: a small crown of ruffled feathers and a long sad beak
    h = q((4.6, -14.4))[0]
    h = (h[0] + head[0], h[1] + head[1])
    s = local(h, head[2])
    for a, l in ((-40, 6.0), (-12, 6.6), (-68, 5.0)):
        t = K.xform([(0, -l)], h, a + head[2] - flap * 4)[0]
        m = p.taper(h, t, 1.8, 0.4)
        p.form(m, FEATHER, 0.0)
    bk = p.poly(s((1.6, -3.0), (6.0, -2.0), (9.6, 1.8), (9.0, 3.6), (5.4, 3.4), (1.6, 3.4)))
    p.form(bk, CREAM, 0.12, radius=2)
    p.put(p.line(*s((3.6, 1.0), (8.0, 2.4))) & bk, CREAM[2])
    m = p.ell(h[0], h[1], 4.4 + puff * 0.6, 4.0 + puff * 0.8)
    p.form(m, FEATHER, 0.08)
    if puff > 0:
        p.form(p.ell(h[0] + 1.6, h[1] + 2.0, 2.4, 2.0), LILAC, 0.1)
    e = s((1.4, -0.9))[0]
    if eye == "x":
        p.eye(e[0], e[1], dead=True)
    elif eye == "shut":
        p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])), CREAM[4])
    else:
        r = 1.7 if eye == "open" else 2.2
        m = p.ell(e[0], e[1], r, r)
        p.put(m, CREAM[5])
        p.put(p.rect(e[0], e[1] - 0.5, e[0] + 0.6, e[1] + 0.5), INK)
    # a rag of a scarf, and the crust on its string
    sc = p.blob([(h[0] - 5.0, h[1] + 3.6), (h[0], h[1] + 3.4), (h[0] + 3.8, h[1] + 2.8), (h[0] + 3.4, h[1] + 5.4), (h[0] - 0.4, h[1] + 6.4), (h[0] - 4.8, h[1] + 6.2)])
    p.form(sc, RED, 0.05)
    k0 = (h[0] + 2.0, h[1] + 5.4)
    k = (k0[0] + crust + 0.6, min(k0[1] + 4.4, FL - 3)) if not isinstance(crust, tuple) else (h[0] + crust[0], h[1] + crust[1])
    p.put(p.line(k0, k), CREAM[4])
    m = p.blob([(k[0] - 2.6, k[1] + 0.6), (k[0] - 1.4, k[1] - 1.8), (k[0] + 1.8, k[1] - 1.6), (k[0] + 2.8, k[1] + 1.0), (k[0] + 0.8, k[1] + 2.8), (k[0] - 1.8, k[1] + 2.4)])
    p.ring(m)
    p.put(m, BREAD[4])
    p.put(m & ~R.shift(m, 1, 0), BREAD[3])
    p.put(m & ~R.shift(m, 0, 1), BREAD[5])
    # near sleeve and the whistle
    a = q((0.6, -9.6))[0]
    hnd = (a[0] + arm[0], a[1] + arm[1])
    el = ik(a, hnd, 4.4, 4.0, 1)
    p.limb(a, el, 2.2, 2.0, SACK)
    p.limb(el, hnd, 2.0, 2.3, SACK)
    p.form(p.ell(hnd[0] + 1.0, hnd[1], 1.6, 1.5), FEATHER, 0.1)
    if whistle:
        if whistle == "beak":
            bt, be = s((8.8, 2.8), (12.8, 4.2))
            w = p.taper(bt, be, 1.5, 1.4)
        else:
            w = p.taper((hnd[0] + 0.6, hnd[1] - 1.0), (hnd[0] + 4.8, hnd[1] - 3.0), 1.5, 1.4)
        w &= p.rect(-5, -7, 36, 29)
        p.ring(w)
        p.put(w, WOOD[5])
        p.put(w & ~R.shift(w, 0, -1), WOOD[3])
        ys, xs = np.nonzero(w)
        c = w & (np.abs(R.grid(p.w, p.h)[0] - xs.mean() - 0.5) < 1.1)       # its brass band
        p.put(c, GOLD[3])
        p.put(c & ~R.shift(c, 0, 1), GOLD[4])
    for u, v, k in notes:                                               # what a whistle looks like
        m = p.rect(u, v + 3, u + 1, v + 4) | p.rect(u + 1, v, u + 1, v + 4) | (p.rect(u + 2, v, u + 3, v) if k else p.rect(u + 2, v + 1, u + 2, v + 1))
        m &= p.rect(-4, -6, 35, 29)
        p.under(R.dilate(m) & ~m, INK)
        p.put(m, F_C)
    return p.done(True, tag)


def crumbcaller_frames():
    """How it moves: a beggar with friends. It shuffles, it bows its head, it never leaves its crust alone; and when it
    whistles it is twice as tall."""
    B = crumbcaller
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B(y=0.6 * breath(i, 8), head=(0, 0.9 * breath(i - 1, 8), 4 * breath(i - 1, 8)), crust=0.7 * K.sin(2 * math.pi * i / 8 - 0.6), arm=(3.4, 6.0), flap=0.3 * breath(i - 2, 8)) for i in range(8)]
    # It only wants to see whether the crust is still good.
    look = [B(head=(0, 0.6, 8), arm=(4.4, 5.4), crust=0.4), B(head=(0.4, 1.0, 14), arm=(7.6, 1.6), crust=(7, 6.4), whistle=None), B(head=(0.2, 0.2, 2), arm=(8.6, -1.4), crust=(9.6, 3.4), whistle=None, eye="wide"), B(head=(1.0, 0.8, 8), arm=(8.4, -1.0), crust=(9.6, 3.0), whistle=None, eye="shut"), B(head=(0.6, -0.2, -2), arm=(8.4, -0.6), crust=(8.6, 4.6), whistle=None, eye="shut", puff=0.4),
            B(head=(0.8, 0.6, 6), arm=(8.4, -1.0), crust=(9.6, 3.2), whistle=None, eye="shut", puff=0.5), B(head=(-0.4, -0.6, -8), arm=(7.6, 1.4), crust=(7, 6.4), whistle=None, eye="wide", puff=0.5), B(head=(-0.6, -0.4, -6), arm=(4.6, 5.0), crust=1.4, eye="wide", puff=0.3), B(head=(0, 0.6, 4), arm=(3.4, 6.0), crust=-0.8, eye="shut"), B(head=(0, 0.2, 1), arm=(3.4, 6.0), crust=0.3)]
    walk = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        walk.append(B(ph=i / 8, y=-1.0 * abs(K.sin(a)), stoop=8 + 2 * K.sin(2 * a), head=(0.6 + 1.1 * K.cos(2 * a), 0.6, 6 + 3 * K.cos(2 * a - 0.6)), crust=-1.8 * K.cos(a - 0.7), flap=0.8 + 1.0 * K.sin(a), arm=(3.6 + 1.6 * K.cos(a), 5.4)))
    turn = [mirrored(B(x=13.6, stoop=2, head=(-2.6, 0, -6), arm=(2.0, 6), crust=1.2), AX), mirrored(B(x=15, stoop=-2, head=(-5, 0.4, 0), arm=(0.4, 6.4), crust=2, flap=1, eye="shut", feet=((-1, 0), (2, 1.4))), AX), B(x=14.6, stoop=-2, head=(-4, 0.4, 0), arm=(1.4, 6.4), crust=-2, flap=1, feet=((-1, 1.4), (2, 0))), B(x=13, stoop=4, head=(-1, 0.2, 3), arm=(3, 6), crust=-1.4)]
    notice = [B(y=1.2, stoop=8, head=(0.4, 1.4, 12), eye="shut", arm=(3.4, 5.6)), B(y=-2.6, x=12.6, stoop=-9, head=(-0.6, -1.4, -12), eye="wide", feet=((-2, 2.4), (3.6, 3)), arm=(5, 2), flap=3, crust=1.6, puff=0.3), B(y=-1, x=12.6, stoop=-7, head=(-0.6, -1, -10), eye="wide", arm=(5.4, 2), flap=2, crust=-1, puff=0.3), B(y=0.6, stoop=6, head=(0.4, 0.6, 6), arm=(6, 2.4), crust=0.6)]
    act = [B(y=0.8, stoop=10, head=(0, 1, 14), arm=(8.0, 1.4), eye="shut"), B(y=1.4, stoop=13, head=(0, 1.6, 20), arm=(9.0, 0.4), eye="shut", puff=0.3, crust=-0.8), B(y=1.2, stoop=10, head=(-0.2, 1.2, 14), arm=(9.4, -0.6), eye="shut", puff=0.6, crust=-0.6), B(y=0.2, x=12.6, stoop=2, head=(-0.4, 0, 0), arm=(9.4, -2.0), eye="shut", puff=0.9, crust=0.4, flap=0.6),
           B(y=-0.6, x=13, stoop=-7, head=(-0.6, -0.8, -14), arm=(9.0, -4.0), eye="shut", puff=1.2, crust=0.9, flap=1.2), B(y=-1, x=13, stoop=-12, head=(-0.8, -1, -22), arm=(9.0, -4.8), eye="shut", puff=1.5, crust=1.0, flap=1.8)]
    cry = lambda k, n, **q: B(**{"y": -1, "x": 13, "stoop": -13 - k, "head": (-0.8, -1.2, -26 - 2 * k), "arm": (9.0, -5.0), "eye": "shut", "puff": 1.2 - 0.3 * k, "flap": 2.4 - 0.5 * k, "crust": 1.2 - k, "notes": n, **q})  # noqa: E731
    call = [cry(0, ((27, 2, 1),), flap=4), cry(1, ((29, -3, 1), (22, -2, 0)), flap=3), cry(0.4, ((32, -5, 1), (23, -6, 0), (30, 5, 0))), cry(1, ((33, 2, 0), (20, -6, 1))), B(y=0, x=12.6, stoop=-6, head=(-0.4, -0.4, -12), arm=(8, -2.4), eye="shut", crust=-0.6, flap=0.8)]
    settle = [B(y=0.6, stoop=4, head=(0, 0.4, 2), arm=(7, 1), crust=-0.8, eye="shut"), B(y=1, stoop=5, head=(0.2, 1, 7), arm=(4.6, 4.4), crust=0.6), B(y=0.4, stoop=1, head=(0, 0.6, 4), arm=(3.6, 5.8), crust=-0.3)]
    flinch = [B(stoop=-18, x=14.6, head=(-1.6, 0, -24), feet=((-1, 0), (5, 3)), eye="x", arm=(5.6, -4.4), flap=4, crust=2.6), B(stoop=-9, x=13.6, head=(-0.6, 0, -12), feet=((-2, 0), (4, 1)), eye="x", arm=(6, 0), flap=1.6, crust=1), B(y=0.8, stoop=4, head=(0.2, 0.8, 6), arm=(4, 5), crust=-1.2, eye="shut", flap=0.4)]
    last = B(x=12, y=3.4, stoop=14, head=(1.0, 3.4, 30), feet=((-4, 0), (5, 0)), eye="shut", arm=(6, 5), whistle=None, crust=1.2)
    seeds = ((8, 27, -3, -16, 0), (17, 28, 0, 6, 0), (21, 21, 1, 30, 0), (11, 18, -2, -24, 0))

    def after(p, k):
        """Feathers, and its whistle, which comes down last and has one note left in it."""
        for u, v, d in (((6, 2, 1), (24, 0, -1)), ((3, 9, -1), (27, 8, 1)), ((5, 17, 1), (25, 16, -1)), ((2, 25, -1), (29, 23, 1)), ((3, 28, 1), (32, 28.4, 1)))[k]:
            p.under(p.line((u - 1.6 * d, v - 1), (u + 1.6 * d, v + 1)) | p.line((u - 1.6 * d, v), (u + 1.6 * d, v + 2)), FEATHER[4])
        a, b = (((24, 8), (27, 5)), ((27, 16), (30, 18)), ((28, 28.6), (31.6, 27)), ((28, 28.6), (32, 28.6)), ((28, 28.6), (32, 28.6)))[k]
        m = p.taper(a, b, 1.5, 1.3)
        p.ring(m)
        p.put(m, WOOD[5])
        p.put(m & ~R.shift(m, 0, -1), WOOD[3])
        if k in (3, 4):
            v = (18, 9)[k - 3]
            n = p.rect(31, v + 3, 32, v + 4) | p.rect(32, v, 32, v + 4) | p.rect(33, v, 34, v)
            p.under(R.dilate(n) & ~n, INK)
            p.put(n, F_C if k == 3 else F_M)
    death = [B(x=15, y=-1.4, stoop=-26, head=(-2, 0, -40), feet=((0, 1), (7, 6)), eye="x", arm=(4, -6), flap=5, whistle=None, crust=3), B(x=13, stoop=-8, head=(-0.6, 0.6, -10), feet=((-2, 0), (5, 2)), eye="x", arm=(3, 3), flap=2, whistle=None, crust=-1), B(y=1.8, stoop=8, head=(0.6, 1.6, 16), feet=((-3, 0), (4, 0)), eye="x", whistle=None, arm=(5, 4)), last,
             *apart(fall_apart, last, seeds, 30, tag="crumbcaller.death", steps=(0.35, 0.7, 1.0, 1.0, 1.0), extra=after)]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("act", act), ("call", call), ("settle", settle), ("flinch", flinch), ("death", death)]


ENEMIES = {
    "cutpurse": rows(cutpurse_frames),
    "mosswink": rows(mosswink_frames),
    "crumbcaller": rows(crumbcaller_frames),
}
ENEMY_FX = {}
