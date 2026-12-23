"""The rare foes of the Mossy Ruins (32x32, feet at 16): the Cutpurse Newt (hugs a purse as big as
itself, runs), Mosswink (a tussock that is one shut eye) and the Crumbcaller (a beggar-bird with a wooden
whistle). They share the ramps and the painter of redraw/mini_ruins_kit.py.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .mini_ruins_kit import (CREAM, F_C, F_M, F_W, GOLD, INK, LILAC, M, MOSS, RED, WOOD, bez, fall_apart, ik, local, ramp, rows)

NEWT = ramp("171433", "26305a", "37507a", "4f7c8e", "7cab9e", "bcd8b4")       # slate blue, wet
BELLY = ramp("4a1c30", "7a3034", "ac4e34", "cc7438", "d69a58", "dcb880")      # the orange a newt keeps underneath
PURSE = ramp("26162a", "4a2838", "76443e", "a26c48", "c4945e", "d8b888")
SACK = ramp("241a34", "443448", "6c5658", "947c68", "b8a282", "d6c8a4")       # sackcloth
FEATHER = ramp("1a1730", "2c2c4a", "44486a", "666e8a", "949cac", "ccd0cc")

BREAD = ramp("3a1c2c", "6e3b34", "a05c30", "d4943e", "d8bc7c", "e4d8a8")

FL = 31.0


# --- Cutpurse Newt (box 16x14) -------------------------------------------------------------------
def cutpurse(x=13.0, y=0.0, lean=0.0, feet=((-2.5, 0.0), (3.0, 0.0)), ph=None, purse=(6.0, -5.8, 5.6, 0.0), tail=0.0, eye="open", grin=True, f=0, coins=(), over=False, head=(0.0, 0.0), flat=False, tag="cutpurse"):
    """purse: (x, y, r, tilt) from the hips' foot point; over: it carries the purse above its head."""
    p = M(32, 32)
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 5) for bx, d in ((0, 0), (0, math.pi)))
    hip = (x, FL - 6 + y)
    q = local(hip, lean)
    # ribbon tail: flat, wide, always a beat behind
    w = K.wave(f, 4 if ph is None else 6, 0.0, 1.6)
    t0 = q((-1, 0))[0]
    c = bez(t0, (t0[0] - 6, t0[1] + 3 - tail), (t0[0] - 6 - tail, t0[1] - 7 - w), (max(2.5, t0[0] - 10), t0[1] - 9 + w - tail * 0.3), n=12)
    m = np.zeros((32, 32), bool)
    for i, (a, b) in enumerate(zip(c, c[1:])):
        m |= p.taper(a, b, 2.2 - abs(i - 5) * 0.14, 2.2 - abs(i - 4) * 0.14)
    m &= p.rect(1, 1, 30, 29)
    p.form(m, NEWT, -0.1)
    for a, b in list(zip(c, c[1:]))[2:10]:
        p.put(p.line(a, b) & m, BELLY[4])
    for i, (u, up) in enumerate(feet):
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
    if over:
        bag()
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
    el = ik(s0, hand, 5.0, 5.0, -1 if over else 1)
    p.limb(s0, el, 1.3, 1.1, NEWT)
    p.limb(el, hand, 1.1, 1.0, NEWT)
    p.form(p.ell(hand[0] + 0.4, hand[1], 1.8, 1.5), NEWT, 0.12)
    for cx, cy, ct in coins:
        p.coin(cx, cy, 1.8, ct)
    return p.done(True, tag)


def cutpurse_frames():
    B = cutpurse
    idle = [B(y=(0, 0.4, 0.8, 0.4)[f], f=f, purse=(6.0, -5.8 - (0, 0, 0.6, 0.6)[f], 5.6, (0, 0, 3, 3)[f]), head=(0, (0, 0, 0.6, 0)[f])) for f in range(4)]
    move = [B(x=12.5, ph=f / 6, f=f, y=-1.6 * abs(K.sin(2 * math.pi * f / 6)), lean=16, tail=3, purse=(7.6, -7.6 - 0.8 * K.cos(4 * math.pi * f / 6), 5.2, 14 + 8 * K.sin(2 * math.pi * f / 6)), head=(0.0, -0.6)) for f in range(6)]
    act = [B(y=1.6, lean=-6, eye="wide", grin=False, purse=(5.6, -5.6, 5.6, -6), tail=-1), B(x=13, y=-5, lean=-10, feet=((-4, 5), (5, 6)), eye="wide", grin=False, purse=(8.0, -8.6, 5.4, 16), tail=4, coins=((25, 6, 0), (29, 11, 1))),
           B(x=13, y=0.6, lean=18, feet=((-6, 0), (4, 2)), eye="wide", purse=(7.4, -6.4, 5.4, 12), tail=3, f=2)]
    hurt = [B(x=14, lean=-22, feet=((-2, 0), (6, 4)), eye="x", grin=False, purse=(9.4, -7.2, 5.4, 26), tail=3, coins=((26, 5, 0),)), B(x=13, lean=-10, feet=((-2, 0), (4, 1)), eye="x", purse=(7.6, -6.2, 5.5, 12), tail=1)]
    last = B(x=9, y=2.4, lean=48, feet=((-5, 0), (-1, 0)), eye="shut", purse=(13.6, -5.2, 5.2, 50), tail=1, head=(0, 1.0), flat=True)
    heap = []
    for k in range(2):                                                  # flat out under the open purse, the takings rolling
        p = M(32, 32)
        src = B(x=8, y=3.2, lean=72, feet=((-6, 0), (-3, 0)), eye="shut", purse=(17.6, -5.0 + 0.4 * k, 4.8 - 0.4 * k, 84), tail=-1 + k * 2, head=(0.5, 1.6), flat=True)
        p.rgba = src.rgba.copy()
        for cx, cy, t in (((29, 24, 1), (27, 17, 0), (22, 19, 1)), ((29, 29, 0), (24.5, 29, 0), (27, 25.6, 1)))[k]:
            p.coin(cx, cy, 1.8, t)
        heap.append(p.done(True, "cutpurse.death"))
    death = [B(x=13, y=-3, lean=-34, feet=((0, 2), (7, 7)), eye="x", grin=False, purse=(11.0, -8.6, 5.4, 38), tail=4, coins=((24, 3, 0), (29, 7, 1))), B(x=12, y=1.4, lean=14, feet=((-3, 0), (4, 0)), eye="x", purse=(8.4, -5.8, 5.4, 20), tail=1), last, *heap]
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


# --- Mosswink (box 16x14) ------------------------------------------------------------------------
BLADES = ((-7.4, -20, 5), (-4.8, -8, 7), (-2.4, -14, 5.5), (0.6, 4, 8), (3.4, 14, 6), (6.0, 22, 7), (8.2, 32, 4.5))    # (x, lean, length)


def mosswink(x=16.0, w=8.6, h=11.0, lid=0.0, sway=0.0, toes=1.0, ph=None, y=0.0, look=(1.0, 0.0), dead=False, blades=BLADES, lash=1.0, f=0, tag="mosswink"):
    """lid: 0 shut .. 1 open wide; toes: how far its feet are out."""
    p = M(32, 32)
    b = FL - y - (2.6 if toes > 0 else 0)
    if toes > 0:
        for i, u in enumerate((-5.4, -1.8, 2.0, 5.6)):
            dx, up = 0.0, 0.0
            if ph is not None:
                a = 2 * math.pi * (ph + (i % 2) * 0.5)
                dx, up = 2.0 * K.cos(a), max(0.0, K.sin(a)) * 2.6
            m = p.ell(x + u + dx, FL - up - y - 1.6, 1.9, 1.7 * toes) & (R.grid(32, 32)[1] < FL)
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
        p.put(m & ~R.shift(m, -1, 0) & p.rect(0, 0, 31, s[1] - l * 0.4), MOSS[6 if bx > 0 else 5])
    m = p.blob([(x - w - 1.6, b), (x - w - 0.6, b - h * 0.42), (x - w * 0.62, b - h * 0.86), (x, top), (x + w * 0.66, b - h * 0.84), (x + w + 0.8, b - h * 0.40), (x + w + 1.8, b), (x, b + 0.6)]) & (R.grid(32, 32)[1] < b)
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
    return p.done(True, tag)


def mosswink_frames():
    B = mosswink
    low = tuple((a, ln * 1.1, l * 0.9) for a, ln, l in BLADES)
    hidden = [B(h=(10.6, 10.6, 11.4, 11.4)[f], w=(9.4, 9.4, 9.6, 9.6)[f], toes=0, blades=low, sway=(0, 0, 0.4, 0.4)[f], lid=0.0) for f in range(4)]
    idle = [B(h=11.4 + (0, 0.5, 0.9, 0.5)[f], lid=(0.9, 0.9, 0.9, 0.9)[f], sway=(0, 0.6, 0, -0.6)[f], look=((1.2, 0), (1.2, 0), (-0.8, 0.2), (0.4, -0.3))[f]) for f in range(4)]
    move = [B(ph=f / 6, y=1.2 * abs(K.sin(2 * math.pi * f / 6)), h=11.4 - 0.8 * abs(K.cos(2 * math.pi * f / 6)), lid=0.75, look=(1.8, 0), sway=-1.2 + 0.8 * K.sin(2 * math.pi * f / 6)) for f in range(6)]
    act = [B(h=11.0, w=9.2, toes=0.5, lid=0.18, look=(0.4, 0.6)), B(h=13.4, w=8.8, lid=0.8, sway=0.8, look=(0.6, 0)), B(h=14.6, w=9.2, lid=1.08, sway=-0.5, look=(0.6, 0), lash=1.3)]
    hurt = [B(x=14.6, h=9.6, w=9.8, lid=0.0, sway=-2.6, dead=True), B(x=15.4, h=10.6, w=9.2, lid=0.22, sway=-1.2)]
    last = B(h=9.4, w=9.6, lid=0.3, sway=2.0, toes=0.6, look=(0.2, 0.8))
    seeds = ((8, 27, -1, -10, 0), (16, 28, 0, 0, 0), (24, 27, 1, 10, 0))
    flop = B(h=6.6, w=10.4, lid=0.0, toes=0, blades=tuple((a, ln * 3.2, l * 0.9) for a, ln, l in BLADES), dead=True)
    death = [B(x=15, h=13, w=8, y=2, lid=1.1, sway=-3, look=(-0.6, -0.6), lash=1.4), last, flop, *fall_apart(flop, seeds, 30, tag="mosswink.death", steps=(0.5, 1.0))]
    return [("hidden", hidden), ("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


# --- Crumbcaller (box 16x20) ---------------------------------------------------------------------
def crumbcaller(x=12.0, y=0.0, stoop=0.0, feet=((-2.0, 0.0), (3.0, 0.0)), ph=None, head=(0.0, 0.0, 0.0), arm=(6.0, 3.0), whistle="beak", eye="open", crust=0.0, notes=(), f=0, puff=0.0, flap=0.0, tag="crumbcaller"):
    """head: (x, y, tilt); arm: the sleeve's end from the shoulder; whistle: "hand", "beak" or None;
    crust: how the crust on its string swings; notes: (x, y, kind) of what it whistles."""
    p = M(32, 32)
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
    k = (k0[0] + crust + 0.6, min(k0[1] + 4.4, FL - 3))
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
        w &= p.rect(1, 1, 30, 29)
        p.ring(w)
        p.put(w, WOOD[5])
        p.put(w & ~R.shift(w, 0, -1), WOOD[3])
        ys, xs = np.nonzero(w)
        c = w & (np.abs(R.grid(32, 32)[0] - xs.mean() - 0.5) < 1.1)       # its brass band
        p.put(c, GOLD[3])
        p.put(c & ~R.shift(c, 0, 1), GOLD[4])
    for u, v, k in notes:                                               # what a whistle looks like
        m = p.rect(u, v + 3, u + 1, v + 4) | p.rect(u + 1, v, u + 1, v + 4) | (p.rect(u + 2, v, u + 3, v) if k else p.rect(u + 2, v + 1, u + 2, v + 1))
        m &= p.rect(2, 2, 29, 29)
        p.under(R.dilate(m) & ~m, INK)
        p.put(m, F_C)
    return p.done(True, tag)


def crumbcaller_frames():
    B = crumbcaller
    idle = [B(y=(0, 0, 0.5, 0.5)[f], head=(0, (0, 0.4, 0.8, 0.4)[f], (0, 0, 4, 4)[f]), crust=(0, 0.5, 0, -0.5)[f], arm=(3.4, 6.0)) for f in range(4)]
    move = []
    for f in range(6):                                                  # a hurried shuffle, the crust swinging
        a = 2 * math.pi * f / 6
        move.append(B(ph=f / 6, y=-0.8 * abs(K.sin(a)), stoop=8, head=(0.6 + 0.8 * K.cos(2 * a), 0.6, 6), crust=-1.4 * K.cos(a), flap=1.2 * K.sin(a), arm=(3.6 + 1.4 * K.cos(a), 5.4)))
    act = [B(y=0.8, stoop=10, head=(0, 1, 16), whistle="beak", arm=(9.4, -0.6), eye="shut", puff=0.6), B(y=-0.6, stoop=-10, x=13, head=(-0.6, -1, -22), whistle="beak", arm=(9.0, -4.6), eye="shut", puff=1.0, flap=1.0, notes=((27, 5, 0),), crust=1),
           B(y=-0.6, stoop=-13, x=13, head=(-0.8, -1, -26), whistle="beak", arm=(9.0, -5.0), eye="shut", puff=1.0, flap=2.4, notes=((21, 2, 1), (27, 9, 0)), crust=-1)]
    hurt = [B(stoop=-18, x=15, head=(-1.6, 0, -24), feet=((-1, 0), (5, 3)), eye="x", arm=(5.6, -4.4), flap=3, crust=2.4), B(stoop=-9, x=14, head=(-0.6, 0, -12), feet=((-2, 0), (4, 1)), eye="x", arm=(6, 0), flap=1, crust=1)]
    last = B(x=12, y=3.4, stoop=14, head=(1.0, 3.4, 30), feet=((-4, 0), (5, 0)), eye="shut", arm=(6, 5), whistle=None, crust=1.2)
    seeds = ((8, 27, -3, -16, 0), (17, 28, 0, 6, 0), (21, 21, 1, 30, 0), (11, 18, -2, -24, 0))

    def feathers(p, k):
        for u, v, d in (((8, 8, 1), (24, 6, -1)), ((5, 20, -1), (26, 18, 1)))[k]:
            p.under(p.line((u - 1.6 * d, v - 1), (u + 1.6 * d, v + 1)) | p.line((u - 1.6 * d, v), (u + 1.6 * d, v + 2)), FEATHER[4])
        m = p.taper((25 + k, (20, 28.6)[k]), (28 + k * 0.6, (18, 28.6)[k]), 1.5, 1.3)
        p.ring(m)
        p.put(m, WOOD[5])
        p.put(m & ~R.shift(m, 0, -1), WOOD[3])
    death = [B(x=15, y=-1.4, stoop=-26, head=(-2, 0, -40), feet=((0, 1), (7, 6)), eye="x", arm=(4, -6), flap=4, whistle=None, crust=3), B(y=1.4, stoop=6, head=(0.6, 1.4, 14), feet=((-3, 0), (4, 0)), eye="x", whistle=None, arm=(5, 4)), last,
             *fall_apart(last, seeds, 30, tag="crumbcaller.death", steps=(0.55, 1.0), extra=feathers)]
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


ENEMIES = {
    "cutpurse": rows(cutpurse_frames),
    "mosswink": rows(mosswink_frames),
    "crumbcaller": rows(crumbcaller_frames),
}
ENEMY_FX = {}
