"""The rare foes of the Crystal Caverns (44x40, feet at 22): the Glass Hare (flees, a spark shut up in it), Stillshard
(hides: three spikes like any others, a shy face behind them), the Tuning Toad (calls: a fork grows from its back)."""
from __future__ import annotations

import math

import artkit as K

from .foe_kit import mirrored, mix, roomy
from .mini_crystal_kit import (BLUE, BRASS, C, E_C, E_M, E_W, FAR, FROST, G_C, G_M, G_W, INK, QUARTZ, R_C, R_M, ROCK, ROSE, dim,
                               glow_overlay, local, pol, ramp, rows)

FL = 31.0
AX = 22                                   # the feet, in the cell
TOAD = ramp("22123a", "3a2258", "5a3878", "85599c", "b58abc", "e8c6dc")       # plum skin, damp


def cell():
    return roomy(C, 44, 40, 6, 8)


# --- Glass Hare (box 18x16) ---------------------------------------------------------------------
def glasshare(x=14.0, y=24.0, deg=0.0, sx=1.0, sy=1.0, head=(6.5, -5.5, 0.0), ears=(112, 126), el=17.0, feet=((-5, 0), (-1, 0), (4, 0), (6, 0)), spark=(0, 0), hot=0.0,
              eye="open", bow=1.0, extra=None, tag="glasshare"):
    """feet: far hind, near hind, far fore, near fore, from (x, floor); spark: where it is, from the middle of the body."""
    p = cell()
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
    t = (0.18, 0.44, 0.74, 0.94, 1.0, 1.0)[k]
    p = cell()
    for (ax, ay), (bx, by), a0, a1, ln, w, r in pieces:
        o = (ax + (bx - ax) * t, ay + (by - ay) * t ** 1.6 - 5 * K.sin(math.pi * t))
        a = a0 + (a1 - a0) * t
        p.shard(o, pol(o, a, ln), (w * 0.5, w, w * 0.8, 0.3), r)
    if extra:
        extra(p, k)
    return p.done(True, tag)


def glasshare_frames():
    """How it moves: what is shut up in it is always first. The spark leans, and the hare goes after; when the hare stops
    the spark runs on into the front of it and has to come back."""
    B = glasshare
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    sit = ((-5, 0), (-1, 0), (4, 0), (6, 0))
    idle = [B(el=16, y=24.4 + 0.7 * breath(i, 8), ears=(100 - 5 * breath(i - 1, 8), 116 + 6 * breath(i - 2, 8)), spark=((-3, 0), (-2, -1), (0, -2), (2, -2), (3, -1), (3, 0), (1, 1), (-1, 1))[i]) for i in range(8)]
    # It flicks one ear with the other, and listens until the note has died away.
    ping = lambda r: lambda p: [p.sound(8, 2, 4 + 3 * k, a, a + 66, (G_C, G_M)[k], 1.2) for k in range(r) for a in (60, 190)]  # noqa: E731
    look = [B(el=16, y=24.6, ears=(92, 116), spark=(1, 0)), B(el=16, y=24.4, ears=(78, 122), spark=(1, -1), eye="shut"), B(el=16, y=24, ears=(122, 118), spark=(0, -2), eye="shut", extra=ping(1)), B(el=16, y=24, ears=(98, 128), spark=(0, -1), eye="shut", extra=ping(2)), B(el=16, y=24.4, head=(6.5, -5.5, 6), ears=(104, 113), spark=(0, 0), extra=ping(1)),
            B(el=16, y=24.8, head=(6.4, -5.2, 12), ears=(98, 119), spark=(0, 1)), B(el=16, y=24.8, head=(6.4, -5.2, 12), ears=(102, 115), spark=(1, 1)), B(el=16, y=24.6, head=(6.5, -5.5, 3), ears=(99, 118), spark=(0, 0), eye="wide"), B(el=16, y=24.4, ears=(100, 116), spark=(-2, 0))]
    walk = []
    for i in range(8):                                                     # a lollop: the hind feet are set down past the fore ones
        a = 2 * math.pi * i / 8
        up = max(0.0, K.sin(a))
        walk.append(B(el=16, y=24.4 - 3.2 * up + 0.6 * max(0, -K.sin(a)), deg=-9 * K.cos(a), sx=1 + 0.05 * K.sin(a), ears=(112 + 16 * K.sin(a - 0.8), 126 + 14 * K.sin(a - 1.0)), spark=(3.0 * K.cos(a + 0.8), -1 + K.sin(a)),
                      feet=((-5 + 3 * K.sin(a + 2.4), -2.2 * max(0, K.sin(a - 0.5))), (-2 + 3 * K.sin(a + 2.4), -2.0 * max(0, K.sin(a - 0.6))), (4 + 2 * K.sin(a + 0.6), -3.4 * max(0, K.sin(a + 0.6))), (6 + 2 * K.sin(a + 0.6), -3.0 * max(0, K.sin(a + 0.5))))))
    keys = (dict(y=21, deg=-14, sx=1.0, sy=1.0, feet=((-7, -1), (-8, 0), (6, -8), (8, -8)), ears=(158, 170)), dict(y=18, deg=-4, sx=1.1, sy=0.93, feet=((-11, -5), (-12, -4), (8, -7), (11, -7)), ears=(166, 176)),
            dict(y=17, deg=4, sx=1.1, sy=0.93, feet=((-10, -7), (-11, -8), (9, -5), (11, -4)), ears=(164, 174)), dict(y=20, deg=12, sx=1.0, sy=1.0, feet=((-8, -9), (-9, -8), (7, 0), (8, -1)), ears=(148, 160)),
            dict(y=22, deg=10, sx=0.9, sy=1.07, feet=((0, -4), (-1, -5), (3, 0), (5, 0)), ears=(140, 152)), dict(y=23, deg=-4, sx=0.88, sy=1.07, feet=((3, 0), (1, 0), (2, -4), (4, -4)), ears=(146, 158)))

    def stride(u, **k):
        """Anywhere in the gallop, 0..1."""
        u = (u % 1) * 6
        a, b, t = keys[int(u) % 6], keys[(int(u) + 1) % 6], u - int(u)
        return B(**{**{n: mix(a[n], b[n], t) for n in a}, "el": 16, **k})
    run = [stride(i / 8, spark=((-4, 1), (-4, 0), (-2, -1), (1, -1), (4, 0), (4, 1), (1, 1), (-2, 1))[i]) for i in range(8)]
    turn = [mirrored(B(x=14, y=23.6, deg=-8, sx=0.86, el=16, ears=(96, 108), feet=((-4, 0), (-1, 0), (3, -1), (5, -2)), spark=(4, 0)), AX), mirrored(B(x=15, y=22.4, deg=-22, sx=0.6, el=16, head=(4.6, -5.6, 16), ears=(84, 92), feet=((-3, 0), (0, 0), (2, -6), (4, -6)), spark=(3, -1), eye="shut"), AX), B(x=15, y=22.4, deg=-22, sx=0.6, el=16, head=(4.6, -5.6, 16), ears=(92, 104), feet=((-3, 0), (0, 0), (2, -6), (4, -6)), spark=(-3, 1)),
            B(x=14, y=23.8, deg=-6, sx=0.9, el=16, ears=(120, 138), feet=((-5, 0), (-1, 0), (4, 0), (6, -1)), spark=(-4, 0))]
    startle = [B(x=14, y=25, sx=1.1, sy=0.88, el=16, ears=(128, 146), eye="wide", spark=(-2, 1)), B(x=13, y=20.6, deg=-30, head=(6, -5, 30), ears=(64, 116), el=17, eye="wide", feet=((-3, -2), (0, -2), (6, -8), (8, -9)), spark=(3, -2), bow=0.2), B(x=13, y=21, deg=-46, head=(6, -5, 40), ears=(48, 128), eye="wide", feet=((-3, 0), (0, 0), (6, -10), (8, -11)), spark=(3, -1), el=15, bow=0.2),
               B(x=13, y=23, deg=-12, sx=1.05, head=(6.4, -5, 10), ears=(104, 140), eye="wide", feet=((-4, 0), (-2, 0), (5, -3), (7, -4)), spark=(-3, 0), el=16)]
    hop = [stride(0.0, spark=(-4, 1)), stride(0.17, spark=(-3, 0)), stride(0.33, spark=(0, -2), deg=0, ears=(140, 152)), B(y=19, deg=20, el=16, feet=((-8, -7), (-9, -6), (7, -2), (8, -3)), ears=(108, 122), spark=(3, 0), eye="wide")]
    # Flat on its belly; you can count by the spark how fast that heart goes.
    pant = lambda b, sp, **k: B(**{"x": 14, "y": 26.8 - 0.7 * b, "sx": 1.06, "sy": 0.86 + 0.07 * b, "head": (7, -2.4 - 0.6 * b, 10), "ears": (158 - 5 * b, 172 - 4 * b), "el": 16, "feet": ((-9, 0), (-7, 0), (7, 0), (10, 0)), "spark": sp, "eye": "x", **k})  # noqa: E731
    spent = [pant(0, (4, 0), y=27.4, sy=0.8), pant(1, (-3, 0)), pant(0, (3, 0)), pant(1, (-3, -1)), pant(0, (2, 0)), pant(1, (-2, 0)), pant(0.4, (1, 0), eye="open", head=(7, -4, 0), ears=(128, 150)), B(y=25.4, el=16, ears=(108, 126), feet=sit, spark=(0, 0), eye="wide")]
    spent_hit = [pant(0, (-4, 0), x=12.6, deg=-12, head=(7, -4, -18), ears=(104, 172), extra=lambda p: p.chips(20, 20, 3, 10, 6, FROST, 3, 1.2)), pant(0.5, (2, 0), x=13.4, head=(7, -3.4, -2), ears=(138, 170))]
    # It turns edge on, as a pane does, and there is nothing but the spark; and the spark goes out of the other side.
    gone = [B(y=22, deg=-10, el=16, ears=(104, 114), feet=((-5, -1), (-2, -1), (4, -4), (6, -4)), spark=(0, 0), eye="shut"), B(y=21, sx=0.5, deg=-6, el=16, head=(5, -5.5, 6), ears=(92, 97), feet=((-2, -2), (0, -2), (2, -5), (3, -5)), spark=(0, 0), eye="shut"), B(y=20.4, sx=0.16, el=14, head=(3, -5.5, 0), ears=(90, 91), feet=((-1, -4), (0, -4), (1, -5), (1, -5)), spark=(0, 0), eye="shut")]
    for (x, y), r in (((17, 15), 3), ((24, 8), 2)):
        p = cell()
        for d in range(1, r + 1):
            p.put(p.px(x - d, y) | p.px(x + d, y) | p.px(x, y - d) | p.px(x, y + d), E_M if d == r else E_C)
        p.put(p.px(x, y), E_W)
        if r == 3:
            p.shard((14, 30), (14, 12), (0.5, 0.9, 0.5), FROST)
        gone.append(p.done(False, "glasshare.gone"))
    flinch = [B(x=12.6, y=21.6, deg=-24, head=(6, -5, -14), ears=(50, 154), eye="x", feet=((-4, 0), (0, 0), (6, -5), (8, -4)), spark=(-4, 0), el=15, extra=lambda p: p.chips(20, 18, 3, 10, 6, FROST, 2, 1.2)), B(x=13.2, y=23, deg=-10, head=(6, -5, -8), ears=(80, 140), eye="x", spark=(3, 0), el=16), B(y=25, sy=0.95, ears=(118, 138), el=16, spark=(-2, 0))]
    # It is as a glass is when you have put it down too hard: nothing, a line, and then all of it.
    crack = lambda n: lambda p: [p.crackle(*c) for c in (((9, 23), (12, 26), (11, 29)), ((17, 22), (15, 25), (18, 28)), ((11, 10), (13, 14), (11, 17)))[:n]]  # noqa: E731
    d1 = [B(x=13, y=22, deg=-22, head=(6, -5, -14), ears=(50, 154), eye="x", feet=((-4, 0), (0, 0), (6, -5), (8, -4)), spark=(0, 0), el=15), B(x=14, y=25, deg=2, head=(6.6, -4, 2), ears=(112, 130), el=16, eye="wide", spark=(0, 0), extra=crack(1)), B(x=14, y=25, deg=2, head=(6.6, -4, 2), ears=(112, 130), el=16, eye="shut", spark=(0, 0), extra=crack(3))]
    bits = (((12, 25), (5, 29), 160, 176, 7, 2.4, BLUE), ((16, 24), (26, 29), 30, 4, 6, 2.6, BLUE), ((14, 27), (13, 29.4), 90, 20, 8, 2.6, FAR), ((18, 22), (21, 29), 60, 118, 6, 2.2, QUARTZ), ((18, 20), (17, 29.6), 130, 82, 13, 2.0, FROST))

    def spark(p, k):
        if k < 5:
            p.mote(15 + (0, 1, 0, -1, 0)[k], (19, 12, 5, 0, -5)[k])
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("run", run), ("turn", turn), ("startle", startle), ("hop", hop), ("spent", spent), ("spent_hit", spent_hit), ("gone", gone), ("flinch", flinch), ("death", [*d1, *[_bits(k, bits, spark, "glasshare.death") for k in range(6)]])]


# --- Stillshard (box 16x18) ---------------------------------------------------------------------
def stillshard(x=16.0, open_=0.0, y=0.0, eye="open", tell=0, feet=None, look=0, dull=False, cross=False, extra=None, tag="stillshard"):
    """open_: how far its two slab hands have parted the spikes; y: height of a hop."""
    p = cell()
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
                p.dot(cx + u + (1 if not cross or u < 0 else 0), cy + (0 if cross else -1), G_W)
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
    p.put(b & p.rect(-6, fl - 1, 37, fl), ROCK[3])
    p.put(b & p.poly([(x + 1, fl - 5), (x + 9, fl - 5), (x + 8, fl - 1.4), (x + 3, fl - 2)]), ROCK[5])
    if o > 0.4:                                                  # two slab hands round the edges
        for s in (-1, 1):
            h = (x + s * (5.6 + 1.2 * o), fl - 6.6)
            m = p.poly(local(h, s * 10)((-1.8, -2.0), (1.8, -2.4), (2.2, 1.8), (-1.8, 2.2)))
            p.ring(m, INK)
            p.put(m, QUARTZ[4 if s < 0 else 5])
            p.put(m & p.rect(-6, h[1] + 1, 37, 31), QUARTZ[3])
    if extra:
        extra(p)
    return p.done(True, tag)


def stillshard_frames():
    """How it moves: it doesn't, it is a crystal. Only when it is quite sure do two hands come round the edge; and it is
    never quite sure."""
    B = stillshard
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    hidden = [B(tell=(0, 0, 0, 0, 0, 1, 2, 1)[i]) for i in range(8)]
    hidden_look = [B(tell=1), B(tell=2), B(open_=0.12), B(open_=0.22), B(open_=0.24), B(open_=0.22), B(open_=0.12), B(tell=1), B()]
    peek = [B(open_=0.2), B(open_=0.55, look=-1), B(open_=1.15, look=0), B(open_=0.95, look=1)]
    idle = [B(open_=0.9 + 0.12 * breath(i, 8), look=(0, 0, 1, 1, 1, -1, -1, 0)[i], eye="shut" if i == 4 else "open") for i in range(8)]
    # It takes hold of its own two spikes and pulls them as wide as they will go; what happens when it lets go is the bite.
    act = [B(open_=0.3, look=0), B(open_=0.8, eye="shut"), B(open_=1.2), B(open_=1.5), B(x=15.4, open_=1.8, y=0), B(x=14.6, open_=2.1, eye="shut")]
    clap = lambda n: lambda p: p.chips(22, 10, n, 11, 8, FROST, 2, 1.3)  # noqa: E731
    bite = [B(x=20, open_=0.9, y=2, eye="shut"), B(x=22, open_=0.0, extra=clap(5)), B(x=20.4, open_=0.0, extra=lambda p: p.chips(21, 8, 4, 15, 12, FROST, 2, 1.0)), B(x=18, open_=0.24)]
    # It has pinched its own fingers.
    ow = lambda i, **k: B(**{"x": 16 + (0.8, -0.8)[i % 2], "open_": 0.8 + 0.15 * (i % 2), "eye": "shut", **k})  # noqa: E731
    spent = [B(x=17, open_=0.5, eye="x"), B(open_=1.0, eye="open", cross=True), ow(0), ow(1), ow(0), ow(1), B(open_=0.9, cross=True), B(open_=0.85, look=-1), B(open_=0.8, look=1), B(open_=0.5, look=0)]
    hit = [B(x=14.2, open_=1.1, eye="x", dull=True, extra=lambda p: p.chips(18, 16, 4, 12, 10, FROST, 4, 1.3)), B(x=15.2, open_=0.7, eye="x", dull=True, extra=lambda p: p.chips(19, 13, 3, 16, 12, FROST, 4, 1.0)), B(x=16, open_=0.95, eye="shut")]
    closing = [B(open_=0.5, eye="shut"), B(open_=-0.12), B(open_=0.06)]
    # Its spikes fall away from it one by one. It has never been out without them. It shuts its eyes, so nobody can see it.
    falls = ((16, 28), (16, 29.4), 90, 176, 13, 3.0, FROST), ((8, 28), (1, 29), 130, 176, 11, 2.4, BLUE), ((24, 28), (31, 29.4), 50, 8, 9, 2.4, BLUE), ((9, 24), (6, 28.4), 90, 40, 5, 2.4, QUARTZ), ((23, 24), (25, 28.6), 90, 130, 5, 2.4, QUARTZ)

    def heart(eyes, look=0, mote=None):
        def draw(p, k):
            y = (21, 23, 26, 26.6, 27, 27)[k]
            m = p.poly(local((16, y))((-4, 0.8), (-2.8, -3), (1, -3.6), (4, -1), (3, 3), (-3, 3)))
            p.ring(m, INK)
            p.put(m, ROSE[4])
            p.put(m & p.poly(local((16, y))((0, -5), (6, -5), (5, 1), (1, -0.6))), ROSE[5])
            for u in (13, 17):
                u += look
                if eyes == "wide":
                    p.put(p.rect(u, y - 1, u + 1, y), INK)
                else:
                    p.put(p.rect(u, y, u + 1, y), ROSE[1])
            if mote:
                p.mote(*mote, (ROSE[3], R_M, R_C, ROSE[6]), 1.4)
        return draw
    looks = (heart("shut"), heart("wide"), heart("wide", -1), heart("wide", 1), heart("shut", 0, (22, 12)), heart("shut", 0, (23, 3)))
    death = [hit[0], B(x=15, open_=1.0, eye="shut", dull=True, extra=lambda p: p.crackle((14, 13), (17, 16), (16, 19))), *[_bits(k, falls, looks[k], "stillshard.death") for k in range(6)], _bits(5, falls, heart("shut"), "stillshard.death")]
    return [("hidden", hidden), ("hidden_look", hidden_look), ("peek", peek), ("idle", idle), ("act", act), ("bite", bite), ("spent", spent), ("spent_hit", hit[:2]), ("shut", closing), ("flinch", hit), ("death", death)]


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
    p = cell()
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
    g = p.ell(c[0], min(c[1], fl - r * 0.86 - 0.6), r, r * 0.86) & p.rect(-5, -7, 36, 30)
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
    """How it moves: in tune, or not at all. The fork on its back swings after every move, and it waits until that is
    over, because otherwise it can't hear itself."""
    B = tuningtoad
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B(bag=0.3 + 0.25 * breath(i, 8), fork=-8 + 2.4 * breath(i - 1, 8), sq=0.03 * breath(i, 8)) for i in range(8)]
    # It knocks its fork on nothing, shuts its eyes and compares.
    look = [B(sq=0.05, fork=-4, bag=0.3), B(sq=-0.03, fork=-20, bag=0.3), B(sq=0.06, fork=3, bag=0.3, ring=0.3, eye="shut"), B(sq=0.03, fork=-12, bag=0.36, ring=0.8, eye="shut"), B(sq=0.02, fork=-5, bag=0.5, ring=0.8, eye="shut"), B(fork=-9, bag=0.72, lit=0.4, ring=0.4, eye="shut"), B(fork=-8, bag=0.72, lit=0.4, ring=0.3, eye="shut"), B(sq=0.02, fork=-8, bag=0.45), B(fork=-8, bag=0.32)]
    walk = [B(sq=0.06, fork=-6, bag=0.3), B(sq=0.14, fork=-2, bag=0.2), B(y=1.6, sq=-0.07, fork=-18, legs=0.9, bag=0.2), B(y=3.8, sq=-0.07, fork=-17, legs=1.15, bag=0.2), B(y=4.6, sq=-0.03, fork=-9, legs=0.9, bag=0.24), B(y=3, fork=0, legs=0.6, bag=0.24), B(y=0.8, sq=0.04, fork=6, legs=0.3, bag=0.24), B(sq=0.15, fork=10, bag=0.4)]
    turn = [mirrored(B(x=16, y=1, sq=-0.06, fork=-2, legs=0.4, bag=0.2), AX), mirrored(B(x=17, y=2.6, sq=-0.16, fork=4, legs=0.3, bag=0.2, eye="shut"), AX), B(x=17, y=2, sq=-0.14, fork=-22, legs=0.3, bag=0.2), B(x=15.6, sq=0.10, fork=-16, bag=0.3)]
    notice = [B(sq=0.10, bag=0.2, fork=-4, eye="shut"), B(y=2.4, sq=-0.10, bag=0.5, fork=-20, legs=0.3), B(sq=-0.05, bag=0.6, fork=3, ring=0.3), B(sq=0.05, bag=0.4, fork=-12)]
    act = [B(sq=0.08, bag=0.5, fork=-5, eye="shut"), B(sq=0.11, bag=0.62, lit=0.4, fork=-3, eye="shut"), B(x=15, sq=0.06, bag=0.8, lit=0.5, fork=-5, ring=0.2, eye="shut"), B(x=14.2, sq=0.02, bag=0.95, lit=0.6, ring=0.4, fork=-2, eye="shut"), B(x=13.5, sq=-0.02, bag=1.1, lit=0.8, ring=0.5, fork=-1, eye="shut"), B(x=13, sq=-0.05, bag=1.3, lit=1.0, ring=0.5, fork=0, eye="shut")]
    shout = lambda r: lambda p: [p.sound(27, 24, 8 + 4 * k, -40, 40, (G_C, G_M)[k % 2], 1.3) for k in r]  # noqa: E731
    call = [B(x=12.6, sq=-0.06, bag=1.35, lit=1.0, ring=1.0, fork=3, eye="shut", mouth=True, extra=shout((0,))), B(x=12.6, sq=-0.04, bag=1.2, lit=1.0, ring=1.0, fork=-4, eye="shut", mouth=True, extra=shout((0, 1))), B(x=13, sq=-0.02, bag=1.0, lit=0.8, ring=1.0, fork=3, eye="shut", mouth=True, extra=shout((1,))), B(x=13.6, bag=0.7, lit=0.5, ring=0.8, fork=-4, eye="shut"), B(x=14.4, sq=0.04, bag=0.4, ring=0.5, fork=0, eye="shut")]
    settle = [B(x=15, sq=0.11, bag=0.14, fork=-14, ring=0.3, eye="shut"), B(sq=0.05, bag=0.4, fork=-4, ring=0.3), B(sq=0.02, bag=0.28, fork=-10)]
    flinch = [B(x=13.6, sq=-0.09, fork=-30, bag=0.1, eye="x", y=1.4, legs=0.5, ring=0.4), B(x=14.8, sq=0.07, fork=4, bag=0.1, eye="x", ring=0.4), B(sq=0.04, fork=-14, bag=0.3, eye="shut")]

    def gone(t, at, deg, ring):
        """It goes flat like a let-down bag and the fork, last, falls over it, humming."""
        p = cell()
        w, h = 11 + 2.5 * t, 11 * (1 - t) + 1.5
        q = local((16, FL))
        m = p.poly(q((-w, 0), (-w * 0.9, -h * 0.6), (-w * 0.3, -h), (w * 0.3, -h * 0.8), (w * 0.8, -h * 0.7), (w, 0)))
        p.form(m, TOAD, -0.04, radius=4)
        p.put(p.rect(20, FL - h * 0.5 - 1, 23, FL - h * 0.5 - 1) & m, TOAD[1])
        p.put(p.rect(9, FL - 2, 12, FL - 2) & m, FROST[5])
        p.ball(5, 29.6, 2.4, 1.4, TOAD)
        p.ball(27, 29.6, 2.4, 1.4, TOAD)
        _tines(p, at, deg, ring=ring)
        return p.done(True, "tuningtoad.death")
    death = [B(x=14, sq=-0.08, fork=-26, bag=0.1, eye="x", y=1, legs=0.5), B(x=15, sq=0.06, fork=8, bag=0.9, lit=0.5, eye="x", ring=0.5), B(x=15, sq=0.18, fork=-22, bag=0.0, eye="x", ring=0.5), gone(0.3, (12, 17), -12, 0.7), gone(0.5, (12, 20), -34, 0.7), gone(0.66, (13, 24), -60, 0.5), gone(0.75, (17, 28), -88, 0.7), gone(0.75, (17, 28), -86, 0.4), gone(0.75, (17, 28), -88, 0)]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("act", act), ("call", call), ("settle", settle), ("flinch", flinch), ("death", death)]


ENEMIES = {
    "glasshare": rows(glasshare_frames),
    "stillshard": rows(stillshard_frames),
    "tuningtoad": rows(tuningtoad_frames),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
