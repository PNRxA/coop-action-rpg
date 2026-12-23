"""The rare foes of the Crystal Caverns (32x32): the Glass Hare (flees, a spark shut up in it), Stillshard
(hides: three spikes like any others, a shy face behind them), the Tuning Toad (calls: a fork grows from its back)."""
from __future__ import annotations

import math

import artkit as K

from .mini_crystal_kit import (BEAT, BLUE, BRASS, C, E_C, E_M, E_W, FAR, FROST, G_C, G_M, G_W, INK, QUARTZ, R_C, R_M, ROCK, ROSE, dim,
                               glow_overlay, local, pol, ramp, rows)

FL = 31.0
TOAD = ramp("22123a", "3a2258", "5a3878", "85599c", "b58abc", "e8c6dc")       # plum skin, damp


# --- Glass Hare (box 18x16) ---------------------------------------------------------------------
def glasshare(x=14.0, y=24.0, deg=0.0, sx=1.0, sy=1.0, head=(6.5, -5.5, 0.0), ears=(112, 126), el=17.0, feet=((-5, 0), (-1, 0), (4, 0), (6, 0)), spark=(0, 0), hot=0.0,
              eye="open", bow=1.0, extra=None, tag="glasshare"):
    """feet: far hind, near hind, far fore, near fore, from (x, floor); spark: where it is, from the middle of the body."""
    p = C(32, 32)
    q = local((x, y), deg, sx, sy)
    hd = q((head[0], head[1]))[0]
    h = local(hd, deg + head[2])
    e0, e1 = h((-1.6, -2.0), (0.2, -2.4))
    p.shard(e1, pol(e1, ears[0], el * 0.94), (1.0, 1.7, 1.8, 1.3, 0.3), FAR, bow=bow)
    for i, (fx, fy) in enumerate(feet):
        far = i % 2 == 0
        ft = (x + fx, FL + fy)
        a = q((-4.5, 1.5), (-4, 1.5), (4, 1.5), (4.5, 1.5))[i]
        r = FAR if far else BLUE
        p.limb(a, (ft[0], ft[1] - 1.2), 1.7 if i < 2 else 1.3, 1.0, r)
        p.put(p.rect(ft[0] - 1, ft[1] - 2, ft[0] + (2 if i < 2 else 1), ft[1] - 1), r[4 if far else 5])
    t = q((-7, 0))[0]
    p.shard(t, pol(t, 150 - deg, 4.4), (1.2, 1.7, 0.3), QUARTZ)
    m = p.poly(q((-8, 1), (-6.4, -4), (-1.5, -5.6), (4, -5), (7, -1.5), (5.5, 3), (0, 4.6), (-5.6, 4.4)))
    p.ring(m, BLUE[1])
    p.put(m, BLUE[4])
    p.put(m & p.poly(q((-9, 1), (-3, 1.4), (6, 2), (2, 6), (-8, 6))), BLUE[3])
    p.put(m & p.poly(q((-6, -4), (-1.5, -7), (4, -6), (1, -2.8), (-3, -2.4))), BLUE[5])
    p.put(m & p.poly(q((3, -6), (9, -2), (6, 0), (2, -2.4))), BLUE[5])
    if spark:
        c = q(spark)[0]
        c = (math.floor(c[0]), math.floor(c[1]))
        p.put(p.rect(c[0] - 1, c[1], c[0] + 2, c[1] + 1) | p.rect(c[0], c[1] - 1, c[0] + 1, c[1] + 2), E_M)
        p.put(p.rect(c[0], c[1], c[0] + 1, c[1] + 1), E_W)
    b = p.poly(h((-3.4, -0.4), (-1.8, -3.2), (1.6, -3.0), (4.6, 0.2), (3.8, 2.0), (-1.4, 2.8)))
    p.ring(b, BLUE[1])
    p.put(b, BLUE[5])
    p.put(b & p.poly(h((-4, 0.6), (5, 1), (4, 4), (-4, 4))), BLUE[4])
    e = h((1.4, -0.8))[0]
    if eye == "x":
        p.put(p.rect(e[0] - 1, e[1], e[0], e[1]), INK)
    else:
        p.put(p.rect(e[0], e[1] - (1 if eye == "wide" else 0), e[0], e[1] + 1), INK)
    p.shard(e0, pol(e0, ears[1], el), (1.1, 2.0, 2.1, 1.5, 0.3), FROST, bow=bow, cut=(0.5, 0.14))
    if extra:
        extra(p)
    return p.done(True, tag)


def _bits(k, pieces, extra=None, tag="rare.death"):
    """Pieces that fly from a to b and lie still: [(a, b, turn, direction, length, width, ramp)]."""
    t = (0.35, 0.78, 1.0)[k]
    p = C(32, 32)
    for (ax, ay), (bx, by), a0, a1, ln, w, r in pieces:
        o = (ax + (bx - ax) * t, ay + (by - ay) * t ** 1.6 - 5 * K.sin(math.pi * t))
        a = a0 + (a1 - a0) * t
        p.shard(o, pol(o, a, ln), (w * 0.5, w, w * 0.8, 0.3), r)
    if extra:
        extra(p, k)
    return p.done(True, tag)


def glasshare_frames():
    B = glasshare
    s4 = BEAT
    idle = [B(el=16, y=24.4 + (0, 0, 0.6, 0.6)[f], ears=(100 - s4[f] * 3, 116 + (0, 2, 6, 2)[f]), spark=((-3, 0), (0, -2), (3, -1), (0, 1))[f]) for f in range(4)]
    run = (dict(y=21, deg=-14, feet=((-7, -1), (-8, 0), (6, -8), (8, -8)), ears=(158, 170)),
           dict(y=18, deg=-4, sx=1.08, sy=0.94, feet=((-11, -5), (-12, -4), (8, -7), (11, -7)), ears=(166, 176)),
           dict(y=17, deg=4, sx=1.08, sy=0.94, feet=((-10, -7), (-11, -8), (9, -5), (11, -4)), ears=(164, 174)),
           dict(y=20, deg=12, feet=((-8, -9), (-9, -8), (7, 0), (8, -1)), ears=(148, 160)),
           dict(y=22, deg=10, sx=0.92, sy=1.06, feet=((0, -4), (-1, -5), (3, 0), (5, 0)), ears=(140, 152)),
           dict(y=23, deg=-4, sx=0.9, sy=1.06, feet=((3, 0), (1, 0), (2, -4), (4, -4)), ears=(146, 158)))
    move = [B(spark=((-3, 0), (-1, -1), (2, 0), (3, 0), (0, 1), (-2, 0))[f], el=16, **k) for f, k in enumerate(run)]
    act = [B(x=14, y=24.6, sx=1.06, sy=0.92, el=16, ears=(60, 98), eye="wide", spark=(0, 0)),
           B(x=13, y=22, deg=-34, head=(6, -5, 30), ears=(56, 122), el=14, eye="wide", feet=((-3, 0), (0, 0), (6, -8), (8, -9)), spark=(2, -1), bow=0.2),
           B(x=13, y=21, deg=-46, head=(6, -5, 40), ears=(48, 128), eye="wide", feet=((-3, 0), (0, 0), (6, -10), (8, -11)), spark=(3, -1), el=14.5, bow=0.2)]
    hurt = [B(x=13, y=22, deg=-22, head=(6, -5, -14), ears=(50, 154), eye="x", feet=((-4, 0), (0, 0), (6, -5), (8, -4)), spark=(0, 0), el=15),
            B(x=13, y=23, deg=-10, head=(6, -5, -8), ears=(80, 140), eye="x", spark=(0, 0), el=16)]
    d1 = B(x=14, y=26, deg=8, head=(7, 0, 14), ears=(150, 168), eye="x", feet=((-8, 0), (-6, 0), (6, 0), (9, 0)), spark=(0, 0), extra=lambda p: p.crackle((9, 23), (12, 26), (11, 29)))
    bits = (((12, 25), (8, 29), 160, 176, 7, 2.4, BLUE), ((16, 24), (24, 29), 30, 4, 6, 2.6, BLUE), ((14, 27), (13, 29.4), 90, 20, 8, 2.6, FAR), ((18, 22), (20, 29), 60, 118, 6, 2.2, QUARTZ),
            ((18, 20), (17, 29.6), 130, 82, 13, 2.0, FROST))

    def spark(p, k):
        y = (15, 8, 4)[k]
        if k < 2:
            p.mote(15, y)
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", [hurt[0], d1, *[_bits(k, bits, spark, "glasshare.death") for k in range(3)]])]


# --- Stillshard (box 16x18) ---------------------------------------------------------------------
def stillshard(x=16.0, open_=0.0, y=0.0, eye="open", tell=0, feet=None, look=0, dull=False, f=0, extra=None, tag="stillshard"):
    """open_: how far its two slab hands have parted the spikes; y: height of a hop."""
    p = C(32, 32)
    fl = FL - y
    o = open_
    p.shard((x + 0.2, fl - 1), (x + 0.8, fl - 21 + 1.5 * o), (3.0, 3.6, 3.2, 2.0, 0.4), FROST, cut=(0.55, 0.12))
    if feet:
        for u, v in feet:
            p.put(p.rect(x + u - 1, FL - v - 2, x + u + 1, FL - v - 1), QUARTZ[3])
            m = p.rect(x + u - 1, FL - v - 2, x + u + 1, FL - v - 1)
            p.ring(m, INK)
    if o > 0.25:                                                 # the face that was behind them all along
        r = 4.0 + 1.1 * o
        c = (x + 0.5, fl - 9.5)
        m = p.poly(local(c)((-r, 0.6), (-r * 0.7, -r * 0.8), (0, -r), (r * 0.7, -r * 0.8), (r, 0.6), (r * 0.6, r * 0.9), (-r * 0.6, r * 0.9)))
        p.ring(m, INK)
        p.put(m, ROSE[4])
        p.put(m & p.poly(local(c)((-2, -8), (8, -8), (8, 1), (1, -1))), ROSE[5])
        cx, cy = math.floor(c[0]) + look, math.floor(c[1])
        if eye == "x":
            p.put(p.rect(cx - 3, cy, cx - 2, cy) | p.rect(cx + 2, cy, cx + 3, cy), INK)
        elif eye == "shut":
            p.put(p.rect(cx - 3, cy + 1, cx - 2, cy + 1) | p.rect(cx + 2, cy + 1, cx + 3, cy + 1), ROSE[1])
        else:
            for u in (-3, 2):
                p.put(p.rect(cx + u, cy - 1, cx + u + 1, cy + 1), INK)
                p.dot(cx + u + 1, cy - 1, G_W)
        if not dull:
            p.put((p.rect(cx - 5, cy + 2, cx - 4, cy + 2) | p.rect(cx + 4, cy + 2, cx + 5, cy + 2)) & m, R_M)
        p.put(p.rect(cx, cy + 2, cx + 1, cy + 2), ROSE[1])
    elif o > 0.05 or tell:                                       # the tell: one rose glint in the gap
        e = (math.floor(x - 2), math.floor(fl - 10))
        p.put(p.rect(e[0], e[1], e[0], e[1] + 1), R_C if tell == 2 or o else R_M)
    for s, a, ln, w, r in ((-1, 104, 15, 2.6, BLUE), (1, 74, 12.5, 2.5, BLUE)):
        b = (x + s * (3.8 + 3.0 * o), fl - 1)
        p.shard(b, pol(b, a - s * 9 * o, ln + o), (w, w * 1.15, w, w * 0.6, 0.3), r, cut=(0.45, 0.14))
    b = p.poly([(x - 9 - o, fl), (x - 7 - o, fl - 3), (x - 2, fl - 3.6), (x + 4, fl - 3), (x + 7.4 + o, fl - 2.4), (x + 9 + o, fl)])
    p.ring(b, INK)
    p.put(b, ROCK[4])
    p.put(b & p.rect(0, fl - 1, 31, fl), ROCK[3])
    p.put(b & p.poly([(x + 1, fl - 5), (x + 9, fl - 5), (x + 8, fl - 1.4), (x + 3, fl - 2)]), ROCK[5])
    if o > 0.4:                                                  # two slab hands round the edges
        for s in (-1, 1):
            h = (x + s * (5.6 + 1.2 * o), fl - 6.6)
            m = p.poly(local(h, s * 10)((-1.8, -2.0), (1.8, -2.4), (2.2, 1.8), (-1.8, 2.2)))
            p.ring(m, INK)
            p.put(m, QUARTZ[4 if s < 0 else 5])
            p.put(m & p.rect(0, h[1] + 1, 31, 31), QUARTZ[3])
    if extra:
        extra(p)
    return p.done(True, tag)


def stillshard_frames():
    B = stillshard
    s4 = BEAT
    hidden = [B(tell=(0, 0, 1, 2)[f]) for f in range(4)]
    idle = [B(open_=0.9 + 0.1 * (s4[f] > 0), look=(0, 0, 1, 1)[f], eye="open") for f in range(4)]
    hop = (0, 2, 4, 3, 0, 0)
    move = [B(x=16, open_=0.3, y=hop[f], feet=[((-4, 0), (4, 0)), ((-5, 0), (4, 1)), ((-5, 2), (5, 3)), ((-4, 2), (6, 1)), ((-4, 0), (5, 0)), ((-3, 0), (3, 0))][f] if hop[f] else None, look=1) for f in range(6)]
    act = [B(open_=0.1), B(open_=0.5, look=-1), B(open_=1.0, extra=lambda p: p.chips(16, 14, 4, 13, 8, FROST, 2, 1.3))]
    hurt = [B(x=14.5, open_=0.9, eye="x", dull=True, extra=lambda p: p.chips(18, 16, 4, 12, 10, FROST, 4, 1.3)), B(x=15.2, open_=0.7, eye="x", dull=True)]
    d1 = B(x=15, open_=1.0, eye="shut", dull=True, extra=lambda p: p.crackle((14, 13), (17, 16), (16, 19)))
    bits = (((16, 28), (16, 29.4), 90, 176, 13, 3.0, FROST), ((8, 28), (4, 29), 130, 14, 10, 2.4, BLUE), ((24, 28), (27, 29.4), 50, 158, 9, 2.4, BLUE), ((9, 24), (8, 28.4), 90, 40, 5, 2.4, QUARTZ), ((23, 24), (24, 28.6), 90, 130, 5, 2.4, QUARTZ))

    def heart(p, k):
        m = p.poly(local((16, (22, 25, 27)[k]))((-4, 0.8), (-2.8, -3), (1, -3.6), (4, -1), (3, 3), (-3, 3)))
        p.ring(m, INK)
        p.put(m, ROSE[4])
        p.put(m & p.poly(local((16, (22, 25, 27)[k]))((0, -5), (6, -5), (5, 1), (1, -0.6))), ROSE[5])
        y = (22, 25, 27)[k]
        p.put(p.rect(13, y, 14, y) | p.rect(17, y, 18, y), ROSE[1])
        if k < 2:
            p.mote(22, (12, 6)[k], (ROSE[3], R_M, R_C, ROSE[6]), 1.4)
    return [("hidden", hidden), ("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", [hurt[0], d1, *[_bits(k, bits, heart, "stillshard.death") for k in range(3)]])]


# --- Tuning Toad (box 20x16) --------------------------------------------------------------------
def _tines(p, o, deg, ln=11.0, ring=0.0, r=BRASS):
    """A small brass tuning fork growing out of the back at o."""
    q = local(o, deg)
    m = p.poly(q((-1.1, 4), (-1.1, -3), (0.9, -3), (0.9, 4))) | p.poly(q((-3.6, -2.4), (3.6, -2.4), (3.6, -4.6), (-3.6, -4.6)))
    a = p.poly(q((-3.6, -3), (-3.6, -ln), (-1.6, -ln), (-1.6, -3)))
    b = p.poly(q((1.6, -3), (1.6, -ln), (3.6, -ln), (3.6, -3)))
    p.ring(m | a | b, INK)
    p.put(m, r[3])
    p.put(a, r[4])
    p.put(b, r[5])
    p.put((a | b) & p.poly(q((-5, -ln - 1), (5, -ln - 1), (5, -ln + 2), (-5, -ln + 2))), r[6])
    if ring:
        c = q((0, -ln + 2))[0]
        for k in range(1 + (ring > 0.6)):
            for a0 in (-32, 148):
                p.sound(c[0], c[1], 6.5 + 3.5 * k, a0 - deg, a0 - deg + 64, (G_C, G_M)[k], 1.3)


def tuningtoad(x=15.5, y=0.0, sq=0.0, bag=0.35, lit=0.0, fork=-8.0, ring=0.0, eye="open", legs=0.0, mouth=False, tag="tuningtoad", extra=None):
    """sq: squashed (+) or stretched (-); bag: how full the throat is; legs: how far the hind legs are out behind it."""
    p = C(32, 32)
    fl = FL - y
    q = local((x, fl), 0, 1 + sq, 1 / (1 + sq))
    _tines(p, q((-3.0, -14.2))[0], fork, ring=ring)
    # far eye, hind leg
    e = q((7.2, -12))[0]
    p.ball(e[0], e[1], 2.4, 2.4, dim(TOAD))
    m = p.poly(q((-10, -11), (-5, -13.4), (2, -12.6), (7, -11.8), (11, -8.5), (11.4, -5), (8, -2), (-2, -1), (-9, -1), (-12, -5)))
    p.form(m, TOAD, 0.0, radius=6)
    for u, v in ((-8, -8.6), (-1.5, -10.4), (2.6, -7.8)):          # warts of frost
        a = q((u, v))[0]
        p.put(p.rect(a[0], a[1], a[0] + 1, a[1]) & m, FROST[5])
    # throat bag: thin skin, light behind it
    r = 2.6 + 4.6 * bag
    c = q((5.6 + bag * 3.0, -4.6))[0]
    g = p.ell(c[0], min(c[1], fl - r * 0.86 - 0.6), r, r * 0.86) & p.rect(1, 1, 30, 30)
    p.ring(g, TOAD[1])
    p.put(g, G_M if lit else FROST[3])
    if lit:
        p.put(g & p.ell(c[0] + 0.6, c[1] - 0.6, r * 0.7, r * 0.6), G_C)
        if lit >= 1:
            p.put(g & p.ell(c[0] + 0.8, c[1] - 0.8, r * 0.4, r * 0.34), G_W)
    else:
        p.put(g & p.ell(c[0] + 0.8, c[1] - 1, r * 0.6, r * 0.5), FROST[5])
    lip = p.poly(q((1, -8.4), (11.8, -9.0), (12.2, -7.0), (2, -6.8)))
    p.put(lip & (p.rgba[..., 3] > 0), TOAD[5])
    p.put(p.line(*q((2, -6.4), (12, -6.8 + mouth * 1.0))) & (p.rgba[..., 3] > 0), TOAD[1])
    e = q((4.4, -12.4))[0]
    p.ball(e[0], e[1], 2.9, 2.8, TOAD)
    ex, ey = math.floor(e[0]), math.floor(e[1])
    if eye == "x":
        p.put(p.rect(ex - 1, ey, ex + 1, ey), INK)
    elif eye == "shut":
        p.put(p.rect(ex - 1, ey + 1, ex + 1, ey + 1), TOAD[1])
    else:
        p.put(p.rect(ex - 1, ey - 1, ex + 1, ey + 1), E_M)
        p.put(p.rect(ex, ey - 1, ex + 1, ey - 1), E_C)
        p.put(p.rect(ex - 1, ey, ex + 1, ey), INK)
    # haunch and feet
    a = q((-8.0, -5))[0]
    if legs > 0:
        f0 = (a[0] - 4 * legs, min(FL, a[1] + 5 + 4 * legs))
        p.limb(a, f0, 2.4, 1.3, TOAD)
        p.put(p.rect(f0[0] - 3, f0[1] - 2, f0[0], f0[1] - 1), TOAD[4])
    p.form(p.ell(a[0], a[1], 4.0, 3.6), TOAD, 0.04)
    if legs <= 0:
        for u, w in ((-10, 7), (2, 6)):
            b = p.rect(x + u, fl - 2, x + u + w - 1, fl - 1)
            p.ring(b, TOAD[1])
            p.put(b, TOAD[4 if u < 0 else 5])
    else:
        b = q((5, -2))[0]
        p.limb(b, (b[0] + 2, b[1] + 3), 1.4, 1.0, TOAD)
    if extra:
        extra(p)
    return p.done(True, tag)


def tuningtoad_frames():
    B = tuningtoad
    s4 = BEAT
    idle = [B(bag=(0.3, 0.42, 0.55, 0.42)[f], fork=-8 + s4[f], eye="open", sq=(0, 0, 0.03, 0.03)[f]) for f in range(4)]
    move = [B(sq=0.10, fork=-4, bag=0.2), B(y=2, sq=-0.06, fork=-16, legs=1.0, bag=0.2), B(y=4, sq=-0.04, fork=-14, legs=1.1, bag=0.2), B(y=4, fork=-4, legs=0.7, bag=0.2),
            B(y=1, sq=0.02, fork=4, legs=0.3, bag=0.2), B(sq=0.12, fork=6, bag=0.3)]
    act = [B(sq=0.08, bag=0.6, lit=0.5, eye="shut"), B(x=13.5, sq=-0.02, bag=1.0, lit=0.6, ring=0.5, fork=0, eye="shut"), B(x=12.8, sq=-0.05, bag=1.25, lit=1.0, ring=1.0, fork=0, eye="shut")]
    hurt = [B(x=14, sq=-0.08, fork=-26, bag=0.1, eye="x", y=1, legs=0.5), B(x=15, sq=0.05, fork=-16, bag=0.1, eye="x")]

    def gone(k):
        """It goes flat like a let-down bag and the fork, last, falls over it, humming."""
        def draw(p):
            _tines(p, ((12, 17), (13, 24), (17, 28))[k], (-30, -58, -88)[k], ring=(0.5, 0.4, 0)[k])
        t = (0.3, 0.55, 0.75)[k]
        p = C(32, 32)
        w, h = 11 + 2.5 * t, 11 * (1 - t) + 1.5
        q = local((16, FL))
        m = p.poly(q((-w, 0), (-w * 0.9, -h * 0.6), (-w * 0.3, -h), (w * 0.3, -h * 0.8), (w * 0.8, -h * 0.7), (w, 0)))
        p.form(m, TOAD, -0.04, radius=4)
        p.put(p.rect(20, FL - h * 0.5 - 1, 23, FL - h * 0.5 - 1) & m, TOAD[1])
        p.put(p.rect(9, FL - 2, 12, FL - 2) & m, FROST[5])
        p.ball(5, 29.6, 2.4, 1.4, TOAD)
        p.ball(27, 29.6, 2.4, 1.4, TOAD)
        draw(p)
        return p.done(True, "tuningtoad.death")
    d1 = B(x=15, sq=0.18, fork=-22, bag=0.0, eye="x")
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", [hurt[0], d1, gone(0), gone(1), gone(2)])]


ENEMIES = {
    "glasshare": rows(glasshare_frames),
    "stillshard": rows(stillshard_frames),
    "tuningtoad": rows(tuningtoad_frames),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
