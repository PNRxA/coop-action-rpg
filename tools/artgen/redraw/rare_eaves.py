"""The rare foes of the Eaves (docs/MINIBOSSES.md): the Silverfish (half insect, half cutlery, always with somebody's page),
the Button Jar (it counts them when nobody looks) and the Dinner Gong (it calls, and they come).

Facing right, standing on the last row but one. Painter and ramps: redraw/mini_eaves_kit.py.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .mini_eaves_kit import (
    BEAT,
    BONE,
    GILT,
    INK,
    L_C,
    L_D,
    L_M,
    L_W,
    LINEN,
    ROSE,
    TICK,
    TIN,
    WALNUT,
    E,
    glow_overlay,
    local,
    pol,
    rows,
    tumble,
)

SOFT = (0.20, 0.42, 0.68, 0.97)
SILVER = {1: K.hx("23203c"), 2: K.hx("4a4a70"), 3: K.hx("7a7ea0"), 4: K.hx("a9aec2"), 5: K.hx("d2d5da"), 6: K.hx("f6f3ea")}


def _wire(p, pts, col, ink=True):
    m = R.empty(p.w, p.h)
    for a, b in zip(pts, pts[1:]):
        m |= p.line(a, b)
    if ink:
        p.under(R.dilate(m) & ~m, INK)
    p.put(m, col)
    return m


# --- Silverfish (48x32, box 20x12) -----------------------------------------------------------------------
def _page(p, o, deg, bites=1, small=False):
    """The corner of a page, bitten along its edge; one line of it can still be read."""
    q = local(o, deg)
    m = p.poly(q((-4, -4.6), (3.6, -4.6), (3.8, 0), (2, 1), (3.4, 2.6), (1.6, 4.4), (-1, 3.4), (-2.6, 4.6), (-4, 3.4)))
    p.ring(m)
    p.put(m, BONE[5])
    p.put(m & ~R.shift(m, -1, 0), BONE[4])
    for v, l in ((-2.6, 1.8), (-0.6, 0.6)):
        p.lines(q((-2.4, v), (l, v)), TICK[4], m)


def silverfish(x=16.0, y=0.0, bend=0.0, phase=0.0, legs=1.0, eye="open", head=(0.0, 0.0), tail=0.0, page=True, squash=0.0, feel=0.0, puff=(), dull=False, tag="silverfish"):
    """bend: the wave that goes down its back; phase, legs: how far on and how wide its feet go; feel: feelers up."""
    p = E(48, 32)
    fl = 31.0
    x += 6

    def back(t):                                               # t: 0 head .. 1 tail; the middle line of its body
        return (x + 8.4 - 19.5 * t, fl - 6.4 + y + bend * K.sin(2 * math.pi * (t * 0.9 + phase)) + tail * t * t * -3)

    # three long bristles behind, like the tines of a fork
    a = back(0.94)
    for dy, l in ((-5.0, 6.5), (0.6, 8), (4.0, 6)):
        _wire(p, [a, (a[0] - l * 0.5, a[1] + dy * 0.6 - tail), (a[0] - l, a[1] + dy - tail * 1.6)], SILVER[4])
    # feet
    for i in range(6):
        t = 0.10 + 0.105 * i
        c = back(t)
        s = K.sin(2 * math.pi * (phase * 2 + i / 3)) * 2.2 * legs
        f = (c[0] + s - 1, fl - 1 - max(0.0, K.cos(2 * math.pi * (phase * 2 + i / 3))) * 1.6 * legs)
        _wire(p, [(c[0], c[1] + 2), f], SILVER[2 if i % 2 else 3])
    # body: plates that lap over each other from the tail forwards
    n = 8
    whole = R.empty(p.w, p.h)
    seg = []
    for i in range(n, -1, -1):
        t = i / n
        c = back(t * 0.95)
        r = (4.9 - 0.2 * i if i < 3 else 5.0 - (i - 2) * 0.66) * (1 - squash)
        m = p.ell(c[0], c[1], max(1.5, r * 0.98), max(1.3, r))
        seg.append((m, c, r, i))
        whole |= m
    p.ring(whole)
    for m, c, r, i in seg:
        p.put(m, SILVER[4])
        p.put(m & p.ell(c[0] + 0.4, c[1] - r * 0.5, r, r * 0.62), SILVER[5])
        p.put(m & ~p.ell(c[0] + 0.3, c[1] - r * 0.35, r * 1.1, r * 1.05), SILVER[3])
        if i:
            p.put(m & ~R.shift(m, 1, 0) & ~R.shift(m, 2, 0), SILVER[2 if i % 2 else 3])
        if i in (1, 3, 5):
            p.put(p.px(math.floor(c[0]), math.floor(c[1] - r * 0.6)) & m, SILVER[6])
    # head
    c = back(0.0)
    h = (c[0] + 2.4 + head[0], c[1] - 0.6 + head[1])
    m = p.ell(h[0], h[1], 4.6, 4.3)
    p.under(R.dilate(m) & ~m, INK)
    p.put(m, SILVER[5])
    p.put(m & ~p.ell(h[0] + 0.8, h[1] - 1.2, 4.4, 4.0), SILVER[4])
    p.put(m & p.ell(h[0] + 0.8, h[1] - 2.6, 2.4, 1.2), SILVER[6])
    p.put(m & ~R.shift(m, 1, 0) & ~R.shift(m, 0, -1), SILVER[2])
    for dx, dy in ((5, -7), (8.4, -3.4)):
        _wire(p, [(h[0] + 2, h[1] - 3), (h[0] + dx * 0.6, h[1] + dy * 0.8 - feel), (h[0] + dx, h[1] + dy - feel * 2)], SILVER[4])
    ex, ey = math.floor(h[0]) + 1, math.floor(h[1]) - 1
    if eye == "x":
        p.cross(ex, ey, INK)
    elif eye == "wide":
        p.put(p.ell(ex + 0.5, ey + 0.5, 2.4, 2.4), SILVER[6])
        p.put(p.rect(ex, ey, ex + 1, ey + 1), INK)
    elif eye == "shut":
        p.put(p.rect(ex - 1, ey + 1, ex + 1, ey + 1), INK)
    else:
        p.put(p.rect(ex, ey - 1, ex + 1, ey + 1), INK)
        p.put(p.px(ex + 1, ey - 1), L_C)
    if page:
        _page(p, (h[0] + 8.0, h[1] + 3.4 - max(0.0, y + 1)), 8)
    for u, v in puff:
        p.fluff(u, v, 1.6)
    return p.done(True, tag)


def silverfish_frames():
    B = silverfish
    idle = [B(x=14, bend=0.5, phase=0, legs=0.3, head=(0, (0, 0, 1, 0)[f]), feel=(0, 1, 0, 0)[f], tail=(0, 0, 1, 1)[f], eye="shut" if f == 3 else "open") for f in range(4)]
    move = [B(x=14, bend=1.5, phase=-f / 6, legs=1.4, tail=1 + K.sin(2 * math.pi * f / 6), feel=-1, puff=((5, 29),) if f % 3 == 0 else ()) for f in range(6)]
    act = [B(x=12, bend=0.2, legs=0.2, eye="wide", feel=3, tail=3, squash=0.08, head=(-1, 1)),
           B(x=14, y=-5, bend=1.2, phase=0.3, legs=1.6, eye="wide", feel=4, tail=4, head=(0, -2)),
           B(x=15, y=-1, bend=1.4, phase=0.6, legs=1.6, eye="wide", feel=0, tail=2, puff=((8, 28), (13, 29)))]
    hurt = [B(x=14, y=-3, bend=2.6, phase=0.1, eye="x", feel=4, tail=4, head=(-1, -2)), B(x=14, y=-1, bend=1.6, phase=0.2, eye="x", feel=2, tail=2)]

    def body(p, o, d, k):                                     # on its back, legs folded over
        q = local(o, d)
        m = p.blob(q((-11, 0.6), (-5, -3.4), (3, -4.6), (9, -3.4), (11.4, 0), (9, 3.4), (3, 4), (-5, 2.6)))
        p.form(m, SILVER, 0.02, radius=4, cuts=SOFT)
        for u in (-6, -3, 0, 3, 6):
            p.lines(q((u, -4), (u - 1, 0), (u, 4)), SILVER[2 if u % 2 else 3], R.erode(m))
        for u in (-3, 1, 5):
            _wire(p, q((u, -3), (u + 1.4, -6.4), (u - 0.6, -7.6)), SILVER[3])
        for v in (-3, 0, 3):
            _wire(p, q((-10, 0.4), (-15, v)), SILVER[4])
        c = q((8, 0))[0]
        p.cross(c[0], c[1], INK)

    def page(p, o, d, k):
        _page(p, o, d)

    death = [B(x=14, y=-6, bend=3.0, phase=0.4, eye="x", feel=4, tail=5, legs=1.6), B(x=14, y=1, bend=0.4, eye="x", squash=0.2, legs=1.8, feel=-2),
             *tumble(48, 32, [(body, (22, 20, 20), (20, 27, 180), 5), (page, (34, 14, 10), (37, 26, 82), 6)], "silverfish.death", (((21, 9),), ((21, 5),)), steps=(0.4, 0.8, 1.0))]
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


# --- Button Jar (40x40, box 16x22) -----------------------------------------------------------------------
GLASS = {1: K.hx("2c2848"), 2: K.hx("4e4a72"), 3: K.hx("7c7a9e"), 4: K.hx("a8a8c2"), 5: K.hx("d4d4de"), 6: K.hx("fbf8f0")}
PILE = ((-4.6, -3, 5, 0), (0.4, -2.4, 4, 1), (4.8, -3.2, 5, 2), (-2.4, -6.6, 5, 3), (3.0, -7.0, 5, 0), (-5.0, -9.8, 4, 2), (0.4, -10.4, 5, 1), (5.0, -10.8, 4, 3))
COATS = (BONE, TICK, ROSE, GILT)


def _btn(p, x, y, size, rm, clip=None, hole=INK):
    m = p.ell(x, y, size / 2 + 0.1, size / 2)
    r = R.dilate(m) & ~m
    if clip is not None:
        m &= clip
        r &= clip
    p.put(r, rm[1])
    p.put(m, rm[4])
    p.put(m & p.ell(x + 0.5, y - 0.6, size / 2 - 0.4, size / 2 - 0.6), rm[5])
    a, b = math.floor(x) - 1, math.floor(y)
    p.put((p.px(a, b) | p.px(a + 1, b)) & m, hole)


def _lid(p, q, teeth=0.0):
    """A screw lid of tin with a scrap of ticking tied over it."""
    m = p.poly(q((-7.4, -1), (-7.4, -4.4), (7.4, -4.4), (7.4, -1)))
    p.form(m, TIN, 0.14, radius=2, cuts=SOFT)
    for u in (-5, -2, 1, 4):
        p.lines(q((u, -3.6), (u, -1.6)), TIN[3], m)
    t = p.blob(q((-8, -4), (-7, -6.6), (0, -7.8), (7, -6.6), (8, -4), (4, -4.6), (0, -4), (-4, -4.6)))
    p.form(t, LINEN, 0.10, radius=2, cuts=SOFT)
    for u in (-4.4, -0.4, 3.6):
        p.lines(q((u, -7.6), (u * 1.2, -4.4)), TICK[4], t)
    if teeth:
        for u in (-5, -1.6, 1.8, 5.2):
            g = p.poly(q((u - 1.4, -1), (u + 1.4, -1), (u, 1.8 + teeth)))
            p.put(g, BONE[6])


def buttonjar(x=16.0, y=0.0, deg=0.0, lift=0.0, tilt=0.0, eyes=0.0, ex=0.0, hot=0.0, feet=None, shake=0, teeth=0.0, crack=0, dull=False, squash=0.0, loose=(), tag="buttonjar"):
    """lift, tilt: how far its lid is off, and thrown back; eyes: 0 none .. 1 two of its buttons looking out; feet: thread-spool legs (x, height)."""
    p = E(40, 40)
    fl = 39.0
    x += 4
    up = 3.0 if feet else 0.0
    q = local((x, fl - up + y), deg, 1 + squash, 1 - squash)
    if feet:
        for i, (fx, h) in enumerate(feet):
            c = (x + fx, fl - h)
            m = p.poly([(c[0] - 2, c[1] - 4), (c[0] + 2, c[1] - 4), (c[0] + 1.2, c[1] - 2), (c[0] + 3, c[1]), (c[0] - 2.4, c[1]), (c[0] - 1.2, c[1] - 2)])
            p.form(m, WALNUT, -0.1 if i == 0 else 0.12, radius=2, cuts=SOFT)
    m = p.blob(q((-6.4, -18), (-8.0, -14.6), (-8.6, -8), (-8.0, -1.4), (-5, 0), (5, 0), (8.0, -1.4), (8.6, -8), (8.0, -14.6), (6.4, -18)))
    p.ring(m)
    p.put(m, GLASS[2])
    p.put(m & p.poly(q((2, -18), (10, -18), (10, 1), (4, 1))), GLASS[3])
    ins = R.erode(m)
    for i, (u, v, s, k) in enumerate(PILE):
        if eyes > 0.6 and i in (5, 6, 7):                     # they have made room for the eyes
            continue
        j = ((R.hash01(i, shake, 5) - 0.5) * 2.4 if shake else 0)
        c = q((u + j, v - abs(j) * 0.8))[0]
        _btn(p, c[0], c[1], s, COATS[k], ins)
    if eyes > 0:
        for u in (-3.0, 3.8):
            c = q((u + ex * 0.4, -12.4))[0]
            e = p.ell(c[0], c[1], 3.2, 3.2 * min(1, eyes + 0.2)) & R.dilate(ins)
            p.put(R.dilate(e) & m, INK)
            p.put(e, L_W if hot >= 1 else L_C if hot > 0.3 else L_M)
            if hot >= 1:
                p.put(e & ~R.erode(e), L_M)
            a, b = math.floor(c[0] + ex), math.floor(c[1])
            p.put(p.rect(a - 1, b, a - 1, b) | p.rect(a + 1, b, a + 1, b) | p.rect(a - 1, b + 1, a - 1, b + 1) | p.rect(a + 1, b + 1, a + 1, b + 1), INK)
    # the shine of the glass, its side away from the light
    p.lines(q((6.0, -14), (6.8, -9), (6.4, -4)), GLASS[6], ins)
    p.lines(q((-7.0, -14), (-7.4, -8), (-7.0, -3)), GLASS[4], ins)
    if crack:
        p.lines(q((3, -17), (1, -12), (4, -8), (2, -4)), GLASS[6], ins)
        p.lines(q((1, -12), (-4, -9)), GLASS[6], ins)
    if lift > 1.5:                                            # the dark of its throat
        n = p.poly(q((-6.4, -18), (6.4, -18), (5.8, -19 - lift * 0.5), (-5.8, -19 - lift)))
        p.under(R.dilate(n) & ~n, INK)
        p.put(n, INK)
        for u in (-4, 0, 4):
            t = p.poly(q((u - 1.5, -17.6), (u + 1.5, -17.6), (u, -20)))
            p.put(t, BONE[6])
    lid = local(q((-1.5 if tilt else 0, -17 - lift))[0], deg - tilt)
    _lid(p, lid, teeth)
    for u, v, s, k in loose:
        _btn(p, u, v, s, COATS[k])
    if dull:
        p.dull()
    return p.done(True, tag)


def buttonjar_frames():
    B = buttonjar
    s4 = BEAT
    hidden = [B(lift=(0, 0, 1.2, 0)[f], eyes=(0, 0, 0.5, 0)[f], shake=(0, 1, 0, 0)[f]) for f in range(4)]
    stand = ((-4.0, 0.0), (4.0, 0.0))
    idle = [B(lift=2 + (0, 0, 1, 1)[f], tilt=6 + 2 * s4[f], eyes=(1, 1, 1, 0.3)[f], ex=(1, 1, -1, 0)[f], feet=stand) for f in range(4)]
    move = []
    for f in range(6):                                       # hops, and everything in it a moment later
        a = 2 * math.pi * f / 6
        h = max(0.0, K.sin(a)) * 4
        move.append(B(y=-h, deg=5 * K.cos(a), lift=1 + h * 0.5, tilt=4 + h, eyes=1, ex=1, shake=f + 1, squash=0.08 if f in (3, 4) else -0.03, feet=((-4 + K.cos(a) * 2, h * 0.7), (4 + K.cos(a) * 2, h))))
    act = [B(lift=2, tilt=10, eyes=1, hot=0.5, feet=stand, squash=0.08), B(x=14, deg=-9, lift=4, tilt=34, eyes=1, hot=0.6, feet=stand, teeth=0.8, shake=3), B(x=15, y=1, deg=13, lift=3, tilt=44, eyes=1, hot=1.0, feet=((-5, 0), (5, 0)), teeth=1.4, shake=5, loose=((32, 16, 4, 0), (35, 23, 4, 1)))]
    hurt = [B(x=14, deg=-17, lift=4, tilt=16, eyes=0.5, feet=((-3, 0), (6, 3)), crack=1, dull=True, shake=7), B(x=15, deg=-8, lift=2, tilt=8, eyes=0.5, feet=((-4, 0), (5, 1)), crack=1, dull=True, shake=8)]

    def lid(p, o, d, k):
        _lid(p, local(o, d))

    def shard(p, o, d, k):
        q = local(o, d)
        m = p.blob(q((-8, 3), (-7, -2), (-3, 0), (0, -5), (3, -1), (7, -3), (8, 3), (4, 4), (-4, 4)))
        p.form(m, GLASS, -0.02, radius=2, cuts=SOFT)
        p.lines(q((5, -1), (6, 2)), GLASS[6], m)

    def btn(s, c):
        return lambda p, o, d, k: _btn(p, o[0], o[1], s, COATS[c])

    pieces = [(shard, (15, 26, 0), (15, 27, 0), 0), (lid, (16, 9, 20), (23, 29, 8), 4), (btn(5, 0), (12, 20, 0), (5, 28, 0), 6), (btn(5, 1), (18, 20, 0), (14, 28, 0), 9), (btn(4, 2), (20, 16, 0), (28, 24, 0), 8), (btn(5, 3), (14, 14, 0), (10, 26, 0), 12), (btn(4, 0), (17, 12, 0), (18, 23, 0), 7)]
    death = [B(x=16, y=-3, deg=-24, lift=6, tilt=20, eyes=1, hot=1.0, feet=((-2, 2), (8, 6)), crack=1, shake=9), B(x=16, squash=0.08, deg=6, lift=5, tilt=30, eyes=0.5, crack=1, dull=True, shake=10, loose=((31, 14, 4, 1), (7, 19, 4, 0))),
             *tumble(40, 40, [(d_, (u[0] + 4, u[1] + 8, u[2]), (v[0] + 4, v[1] + 8, v[2]), h_) for d_, u, v, h_ in pieces], "buttonjar.death", (((20, 13),), ((21, 8),)), steps=(0.4, 0.8, 1.0))]
    return [("hidden", hidden), ("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


# --- Dinner Gong (40x40, box 20x26) ----------------------------------------------------------------------
def _gong(p, c, r, eye="open", mouth="line", hot=0.0, look=0.0, sq=0.0, deg=0.0):
    """Beaten brass: a flat rim, a boss for a nose, dents round it."""
    m = p.ell(c[0], c[1], r * (1 + sq), r * (1 - sq * 0.4))
    p.form(m, GILT, 0.0, radius=3, cuts=SOFT)
    f = p.ell(c[0], c[1], (r - 2) * (1 + sq), (r - 2) * (1 - sq * 0.4))
    p.put(R.dilate(f) & m & ~f, GILT[2])
    p.put(f, GILT[4])
    p.put(f & p.ell(c[0] + 1.6, c[1] - 1.8, r - 3, r - 3.2), GILT[5])
    q = local(c, deg)
    for u in (-3.6, 3.4):
        e = q((u + look * 0.4, -2.2))[0]
        x, y = math.floor(e[0]), math.floor(e[1])
        if eye == "x":
            p.cross(x, y, INK)
        elif eye == "shut":
            p.put(p.rect(x - 1, y + 1, x + 1, y + 1), INK)
        else:
            s = p.rect(x - 1, y - 1, x + 1, y + 1)
            p.put(s, INK)
            p.put(p.rect(x, y - 1, x + 1, y) if look >= 0 else p.rect(x - 1, y - 1, x, y), L_W)
    n = q((0.4, 1.0))[0]
    b = p.ell(n[0], n[1], 2.0, 1.9)
    p.put(R.dilate(b) & f, GILT[3])
    p.put(b, GILT[6])
    p.put(b & ~R.shift(b, 0, -1), GILT[4])
    if mouth == "open":
        o = p.ell(*q((0.4, 5.0))[0], 3.4, 2.4) & f
        p.put(o, INK)
        p.put(o & ~R.shift(o, 0, -1), ROSE[4])
    else:
        p.lines(q((-2.6, 4.4), (0.4, 5.2), (3.4, 4.2)), GILT[1], f)


def dinnergong(x=14.0, y=0.0, deg=0.0, feet=((-6.4, 0.0), (6.4, 0.0)), swing=0.0, arm=(11.0, -4.0), beat=70.0, eye="open", mouth="line", hot=0.0, look=1.0, sq=0.0, ring=0, frame=True, tag="dinnergong"):
    """A gong in its own little gallows, on two turned legs; one arm, for the beater. swing: how far the disc is off its rest."""
    p = E(40, 40)
    fl = 39.0
    x += 5
    q = local((x, fl + y), deg)
    top = q((-8.6, -26), (8.6, -26))
    # posts and feet
    for i, (fx, h) in enumerate(feet):
        sg = -1 if i == 0 else 1
        a = q((sg * 8.6, -25))[0]
        b = (x + fx + sg * 1.6, fl - h - 1.5)
        m = p.cap(a, b, 1.15)
        p.ring(m)
        p.put(m, WALNUT[4 if i else 3])
        p.put(m & ~R.shift(m, -1, 0), WALNUT[5 if i else 4])
        t = p.poly([(b[0] - 2.6, fl - h), (b[0] - 1.6, fl - h - 2), (b[0] + 2, fl - h - 2), (b[0] + 3.4, fl - h)])
        p.form(t, WALNUT, 0.1 if i else -0.1, radius=1, cuts=SOFT)
    bar = p.poly(q((-11, -27.4), (0, -29), (11, -27.4), (11, -25), (-11, -25)))
    p.form(bar, WALNUT, 0.14, radius=2, cuts=SOFT)
    c = q((swing, -15.4))[0]
    for sg in (-1, 1):                                        # it hangs by two loops of ticking tape
        _wire(p, [q((sg * 5, -25))[0], (c[0] + sg * 4.4, c[1] - 7)], TICK[4], False)
    if ring:
        X, Y = R.grid(p.w, p.h)
        d = K.np.hypot(X - c[0], Y - c[1])
        for r in ((11.5, 14.6) if ring == 1 else (13.4,)):
            p.under((abs(d - r) < 0.8) & (abs(Y - c[1]) < 8) & p.rect(2, 2, 37, 37), GILT[5])
    _gong(p, c, 8.4, eye, mouth, hot, look, sq, deg + swing * 2)
    # its arm comes off the near post
    a = q((8.6, -18))[0]
    h = q((arm[0], -18 + arm[1]))[0]
    m = p.cap(a, h, 0.9)
    p.ring(m)
    p.put(m, WALNUT[4])
    e = pol(h, beat, 7.0)
    m = p.cap(pol(h, beat + 180, 1.6), e, 0.6)
    p.ring(m)
    p.put(m, WALNUT[5])
    m = p.ell(e[0], e[1], 2.7, 2.6)
    p.form(m, ROSE, 0.10, cuts=SOFT)
    m = p.ell(h[0], h[1], 1.5, 1.5)
    p.ring(m)
    p.put(m, WALNUT[5])
    return p.done(True, tag)


def dinnergong_frames():
    B = dinnergong
    s4 = BEAT
    idle = [B(swing=(0, 0.5, 0, -0.5)[f], arm=(11, 1 + (0, 0, 1, 1)[f]), beat=62, eye="shut" if f == 3 else "open") for f in range(4)]
    move = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        move.append(B(y=-abs(K.sin(a)) * 1.6, deg=5 * K.sin(a), swing=-1.6 * K.cos(a), arm=(11, -1 + K.cos(a)), beat=80 + 10 * K.sin(a), feet=((-6.4 + 3 * K.cos(a), max(0, K.sin(a)) * 3), (6.4 - 3 * K.cos(a), max(0, -K.sin(a)) * 3))))
    act = [B(deg=-6, arm=(13, -5), beat=84, hot=0.5, look=1), B(deg=4, arm=(10, 1), beat=168, swing=-1.6, hot=1.0, mouth="open", eye="shut", sq=0.10, ring=1), B(deg=1, arm=(12, -2), beat=60, swing=1.4, hot=0.6, mouth="open", sq=0.04, ring=2)]
    hurt = [B(x=13, deg=-15, swing=2.4, arm=(12, -6), beat=40, eye="x", mouth="open", feet=((-5, 0), (8, 4))), B(x=14, deg=-7, swing=1.4, arm=(11, -2), beat=50, eye="x", feet=((-6, 0), (7, 1)))]

    def disc(p, o, d, k):
        if k < 2:
            _gong(p, o, 8.4, "x", "line", deg=d)
        else:                                                 # rung flat at last, and lying as a dish does
            m = p.blob([(9, 35), (11, 33), (18, 32), (25, 33), (27, 35), (24, 38.6), (12, 38.6)])
            p.form(m, GILT, 0.06, radius=2, cuts=SOFT)
            i = p.ell(18, 34.6, 6.6, 1.5)
            p.put(i, GILT[3])
            for u in (15, 21):
                p.put(p.rect(u - 1, 34, u + 1, 34), INK)

    def stick(p, o, d, k):
        a, b = local(o, d)((-7, 0), (7, 0))
        m = p.cap(a, b, 1.1)
        p.ring(m)
        p.put(m, WALNUT[4])
        p.put(m & ~R.shift(m, 0, 1), WALNUT[5])

    def beater(p, o, d, k):
        a, b = local(o, d)((-4, 0), (4, 0))
        m = p.cap(a, b, 0.6)
        p.ring(m)
        p.put(m, WALNUT[5])
        p.form(p.ell(b[0], b[1], 2.7, 2.6), ROSE, 0.10, cuts=SOFT)

    death = [B(x=15, deg=-22, swing=3, arm=(12, -8), beat=30, eye="x", mouth="open", hot=1.0, feet=((-3, 1), (9, 7))), B(y=2, deg=9, swing=-2, arm=(11, 4), beat=-30, eye="x", feet=((-9, 0), (8, 0))),
             *tumble(40, 40, [(stick, (12, 26, 80), (12, 37, 4), 1), (stick, (27, 26, 100), (28, 37, 176), 2), (disc, (19, 26, 20), (18, 30, 40), 2), (beater, (30, 22, -30), (31, 35, 0), 5)], "dinnergong.death", (((20, 13),), ((20, 8),)), steps=(0.4, 0.8, 1.0))]
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


ENEMIES = {
    "silverfish": rows(silverfish_frames),
    "buttonjar": rows(buttonjar_frames),
    "dinnergong": rows(dinnergong_frames),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
