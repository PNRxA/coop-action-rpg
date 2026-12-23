"""The rare foes of the Plumbless (docs/MINIBOSSES.md): the Stray Ounce (a brass weight that grows lighter as it runs),
the Keyhole (a lock with no door, and somebody behind it) and Threadbare (a darned doll that calls the others).

32x32, facing right, standing on the last row but one. Painter and ramps: redraw/dusk_foes_kit.py. Each wears the one warm or
bright thing in its picture where an eye would catch it.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .dusk_foes_kit import (
    CORD,
    INK,
    NIGHT,
    OXBLOOD,
    PEWTER,
    PLUM,
    S_C,
    S_M,
    S_W,
    VOID,
    D,
    glow_overlay,
    local,
    pol,
    ramp,
    rows,
)
from .mini_dusk import tumble

BEAT = (0, 1, 2, 1)
BRASS = ramp("33182c", "5e3036", "91563a", "c98d48", "ecc168", "fbe9ac")


# --- Stray Ounce (box 14x16) --------------------------------------------------------------------
def _ounce_body(p, q, eye="open", look=0.0, mark=True):
    """A stamped weight: a foot ring, a waisted drum, a knob and the ring it has for a head."""
    m = p.blob(q((-6.4, 0), (-7, -2.4), (-5.6, -4), (-5.8, -8), (-3.4, -10.4), (3.4, -10.4), (5.8, -8), (5.6, -4), (7, -2.4), (6.4, 0)))
    p.form(m, BRASS, 0.04)
    p.put(p.line(*q((-6, -2.6), (6, -2.6))) & R.erode(m), BRASS[2])
    k = q((0, -11.6))[0]
    p.form(p.ell(k[0], k[1], 2.6, 1.8), BRASS, 0.08)
    c = q((0, -15.4))[0]
    r_ = p.ell(c[0], c[1], 3.7, 3.6) & ~p.ell(c[0], c[1], 1.7, 1.6)
    p.ring(r_, BRASS[1])
    p.put(r_, BRASS[4])
    p.put(r_ & (~R.shift(r_, 0, 1) | ~R.shift(r_, -1, 0)), BRASS[5])
    p.put(p.px(*q((2.4, -17.2))[0]), BRASS[6])
    for u in (0.6 + look, 3.6 + look):
        e = q((u, -7.4))[0]
        x, y = math.floor(e[0]), math.floor(e[1])
        if eye == "x":
            p.put(p.rect(x, y + 1, x + 1, y + 1), INK)
        elif eye == "wide":
            p.put(p.rect(x - 1, y - 1, x + 1, y + 1), BRASS[6])
            p.put(p.rect(x, y, x, y + 1), INK)
        else:
            p.put(p.rect(x, y, x, y + (0 if eye == "shut" else 1)), INK)
    if mark:                                              # its one ounce, struck in twice because nobody believed it
        for u in (-4, -2.4):
            a = q((u, -7.6), (u, -5.4))
            p.put(p.line(*a) & m, BRASS[2])


def strayounce(x=15.0, up=5.0, deg=0.0, legs=((-3.0, 0.0), (3.0, 0.0)), sx=1.0, sy=1.0, eye="open", look=0.0, arms=None, puff=None, tag="strayounce"):
    """up: how far its foot ring is off the floor; legs: (x, height) of its two pins."""
    p = D(32, 32)
    fl = 31.0
    q = local((x, fl - up), deg, sx, sy)
    for i, (fx, h) in enumerate(legs):
        a = q((-3 if i == 0 else 3, 0))[0]
        b = (x + fx, fl - h)
        kn = ((a[0] + b[0]) / 2 + 1, (a[1] + b[1]) / 2)
        r_ = PEWTER
        m = p.line(a, kn) | p.line(kn, (b[0], b[1] - 1)) | p.rect(math.floor(b[0]) - 0, math.floor(b[1]) - 1, math.floor(b[0]) + 2, math.floor(b[1]) - 1)
        p.under(R.dilate(m) & ~m, INK)
        p.put(m, r_[4 if i == 0 else 6])
    _ounce_body(p, q, eye, look)
    if arms:
        for s, (u, v) in ((-1, arms[0]), (1, arms[1])):
            a, b = q((5.6 * s, -6), (u, v))
            m = p.line(a, b)
            p.under(R.dilate(m) & ~m, INK)
            p.put(m, PEWTER[5])
    for u, v in puff or ():
        p.under(p.rect(u, v, u + 1, v), CORD[4])
    return p.done(True, tag)


def strayounce_frames():
    B = strayounce
    # it keeps trying to stand, and keeps coming off the floor
    idle = [B(up=(6, 7, 9, 7)[f], deg=(0, -3, -5, -2)[f], legs=((-3, (0, 0, 2, 0)[f]), (3, (0, 1, 3, 1)[f])), look=(0, 0, 0.6, 0.6)[f]) for f in range(4)]
    move = []
    for f in range(6):
        a = 2 * math.pi * f / 6
        move.append(B(x=15, up=(6, 7, 9, 6, 7, 9)[f], deg=14 + 3 * K.sin(a), legs=tuple((6 * K.cos(a + d), max(0.0, K.sin(a + d)) * 4 + (1.5 if f % 3 == 2 else 0)) for d in (0, math.pi)), look=0.8,
                      puff=((2, 28), (4, 25)) if f % 3 == 0 else ((1, 26),) if f % 3 == 1 else None))
    act = [B(up=3, sx=1.12, sy=0.84, legs=((-5, 0), (5, 0)), eye="wide"),
           B(x=15, up=10, sx=0.94, sy=1.04, deg=-8, legs=((-5, 6), (6, 7)), eye="wide", arms=((-10, -11), (10, -12))),
           B(x=15, up=9, deg=10, legs=((-7, 4), (6, 3)), eye="wide", arms=((-10, -9), (9, -10)))]
    hurt = [B(x=17, up=6, deg=-26, legs=((-1, 0), (7, 5)), eye="x"), B(x=15, up=5, deg=-12, legs=((-2, 0), (5, 2)), eye="x")]

    def body(p, o, d, k):
        _ounce_body(p, local(o, d), "x")

    def pin(p, o, d, k):
        a, b = local(o, d)((-3, 0), (3, 0))
        m = p.line(a, b)
        p.under(R.dilate(m) & ~m, INK)
        p.put(m, PEWTER[5])

    death = [B(x=18, up=7, deg=-34, legs=((-2, 2), (8, 9)), eye="x", arms=((-9, -11), (9, -12))), B(up=2, sx=1.14, sy=0.82, legs=((-7, 0), (7, 0)), eye="x"),
             *tumble(32, 32, [(pin, (8, 28, 60), (9, 29, 0), 2), (body, (13, 27, 14), (6, 25, 88), 4), (pin, (22, 27, 110), (27, 29, 186), 3)], "strayounce.death",
                     (((15, 8),), ((14, 4),)), steps=(0.4, 0.8, 1.0))]
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


# --- Keyhole (box 12x22) ------------------------------------------------------------------------
def _plate(p, q, light=0.0, crack=False):
    """The scutcheon: a waisted plate of old brass, four pins, and the hole."""
    m = p.blob(q((-1.8, -11.6), (0, -13.6), (1.8, -11.6), (5.4, -10.6), (6.8, -7.4), (5.0, -3.4), (5.0, 1), (7.0, 5.4), (5.2, 8.4), (1.8, 9.2), (0, 11.6), (-1.8, 9.2), (-5.2, 8.4), (-7.0, 5.4), (-5.0, 1), (-5.0, -3.4), (-6.8, -7.4), (-5.4, -10.6)))
    p.form(m, BRASS, light - 0.06, radius=2)
    for u, v in ((-3.6, -8.6), (3.6, -8.6), (-3.6, 6.4), (3.6, 6.4)):
        c = q((u, v))[0]
        p.put(p.px(*c), BRASS[2])
    if crack:
        c = q((2, -11), (4, -6), (2.6, -3))
        p.put((p.line(c[0], c[1]) | p.line(c[1], c[2])) & m, BRASS[1])
    h = p.ell(*q((0, -3.4))[0], 3.2, 3.2) | p.poly(q((-1.4, -2), (1.4, -2), (2.7, 5.4), (-2.7, 5.4)))
    p.put(R.dilate(h) & m, BRASS[2])
    p.put(h, VOID[1])
    return m, h


def _fingers(p, root, ang, n, l, spread, curl, wr=None):
    """A long hand: thin fingers of dusk, their tips lit. ang: where the middle one points (90 = up)."""
    if wr:
        w = p.taper(wr, root, 1.0, 1.4)
        p.ring(w)
        p.put(w, VOID[5])
    ms = []
    for k in range(n):
        a = ang + (k - (n - 1) / 2) * spread
        kn = pol(root, a, l * 0.55)
        t = pol(kn, a + curl, l * 0.5)
        ms.append((p.line(root, kn) | p.line(kn, t), t))
    for m, _ in ms:
        p.put(R.dilate(m) & ~m, INK)
    for m, t in ms:
        p.put(m, PLUM[4])
        p.put(p.px(*t), PLUM[6])


def _grip(p, x, y, n=4, l=4, side=1):
    """Fingers come round an edge at x, one over the other, each a knuckle and a pale nail."""
    for k in range(n):
        yy = math.floor(y) + k * 2
        ln = l - (k in (0, n - 1))
        x0, x1 = sorted((math.floor(x), math.floor(x) - side * ln))
        p.put(p.rect(x0 - 1, yy - 1, x1 + 1, yy + 1), INK)
    for k in range(n):
        yy = math.floor(y) + k * 2
        ln = l - (k in (0, n - 1))
        x0, x1 = sorted((math.floor(x), math.floor(x) - side * ln))
        p.put(p.rect(x0, yy, x1, yy), PLUM[4])
        t = math.floor(x) - side * ln
        p.put(p.rect(min(t, t + side), yy, max(t, t + side), yy), PLUM[6])


def keyhole(x=16.0, y=0.0, deg=0.0, eye=0.0, ex=0.0, near=None, far=None, feet=None, hot=0.0, light=0.0, crack=False, dull=False, maw=False, grip=None, tag="keyhole"):
    """y: height off its usual place; eye: 0 none .. 1 wide open in the hole, ex: where it looks; near / far: hands round the
    edge as (x, y, angle, length, spread, curl); feet: two hands it walks on, (x, height)."""
    p = D(32, 32)
    c = (x, 19.0 - y)
    q = local(c, deg)
    if feet:
        for i, (fx, h) in enumerate(feet):
            a = q((-3.4 if i == 0 else 3.4, 7))[0]
            b = (x + fx, 30.0 - h)
            m = p.taper(a, (b[0], b[1] - 1.6), 1.2, 0.9)
            p.ring(m)
            p.put(m, VOID[5] if i == 0 else PLUM[3])
            f_ = p.line((b[0] - 2, b[1]), (b[0], b[1] - 1.6)) | p.line((b[0], b[1] - 1.6), (b[0] + 3, b[1])) | p.line((b[0], b[1] - 1), (b[0] + 0.6, b[1]))
            p.under(R.dilate(f_) & ~f_, INK)
            p.put(f_, PLUM[3 if i == 0 else 5])
    if far:
        _fingers(p, q(far[:2])[0], far[2] - deg, 4, far[3], far[4], far[5])
    m, h = _plate(p, q, light, crack)
    if maw:                                               # the slot under the eye splits into a bite
        g = p.poly(q((-4.8, 1), (4.8, 1), (3.4, 7), (-3.4, 7)))
        p.put(g & m, INK)
        for u in (-3.4, -0.4, 2.6):
            p.put(p.poly(q((u - 0.6, 1), (u + 1.4, 1), (u + 0.4, 3.4))) & g, CORD[6])
        for u in (-2, 1.2):
            p.put(p.poly(q((u - 0.6, 7), (u + 1.4, 7), (u + 0.4, 4.8))) & g, CORD[6])
    if eye > 0:
        o = q((0, -3.4))[0]
        if eye >= 0.6:
            r_ = p.ell(o[0], o[1], 3.2, 3.2 * min(1.0, eye))
            p.put(r_, S_C if hot < 1 else S_W)
            p.put(r_ & ~R.shift(r_, 0, 1), S_M)
            px = math.floor(o[0] + ex)
            p.put(p.rect(px, math.floor(o[1]) - 1, px + (0 if hot >= 1 else 1), math.floor(o[1]) + 1) & p.ell(o[0], o[1], 2.6, 2.6), INK)
        else:                                             # one far glimmer, no more
            p.put(p.px(o[0] + ex, o[1]), S_C)
    if near:
        _fingers(p, q(near[:2])[0], near[2] - deg, 4, near[3], near[4], near[5])
    for side, u, v, n, l in grip or ():
        e = q((u, v))[0]
        _grip(p, e[0], e[1], n, l, side)
    if dull:
        p.dull()
    return p.done(True, tag)


def keyhole_frames():
    B = keyhole
    hidden = [B(light=-0.26, eye=(0, 0, 0.3, 0)[f], ex=0.5) for f in range(4)]
    walk = ((-6.0, 0.0), (6.0, 0.0))
    G = lambda k=0.0, l=4: ((1, 8, -6 + k, 4, l), (-1, -8, 1 + k, 3, l - 1))
    idle = [B(y=1 + (0, 0, 1, 1)[f], eye=(1, 1, 1, 0.65)[f], ex=(0.6, 0.6, -1.4, 0)[f], grip=G((0, 1, 1, 0)[f]), feet=walk) for f in range(4)]
    move = []
    for f in range(6):                                    # it goes on its hands
        a = 2 * math.pi * f / 6
        ft = tuple((bx + 5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 4) for bx, d in ((-2, 0), (2, math.pi)))
        move.append(B(y=3 + abs(K.sin(a)) * 1.5, deg=8 + 4 * K.sin(a), eye=1, ex=0.8, feet=ft))
    act = [B(y=0, eye=0.65, ex=0.4, grip=((1, 8, -6, 4, 4),)),
           B(y=1, deg=-4, eye=1, ex=0.4, near=(6.6, -5, 40, 7, 26, 20), far=(-6.6, -5, 140, 7, 26, -20), hot=0.5),
           B(y=2, deg=3, eye=1, ex=0.4, near=(6.6, -4, 24, 8, 30, 26), far=(-6.6, -4, 156, 8, 30, -26), hot=1.0, maw=True, feet=walk)]
    hurt = [B(x=14, y=2, deg=-20, eye=0.65, ex=0, near=(6.6, -6, 60, 6, 24, 10), feet=((-3, 0), (8, 4)), crack=True, dull=True), B(x=15, y=1, deg=-9, eye=0.65, ex=0, grip=((1, 8, -6, 4, 3),), feet=((-5, 0), (7, 1)), crack=True, dull=True)]

    def plate(p, o, d, k):
        _plate(p, local(o, d), 0.0, True)

    def hand(p, o, d, k):
        _fingers(p, o, d, 4, 5.5, 22, 30)

    def lie(p, o, d, k):                                  # at last flat on the floor, seen on its edge
        if k < 2:
            return plate(p, o, d, k)
        m = p.blob([(5, 30), (6, 26.4), (10, 25), (16, 25.6), (22, 24.8), (26, 26.4), (27, 30), (22, 30.8), (16, 30.2), (10, 31)])
        p.form(m, BRASS, 0.04, radius=2)
        h = p.ell(13, 28, 3.0, 1.7) | p.poly([(15, 27.4), (21, 26.6), (21, 29.4), (15, 28.8)])
        p.put(h & m, INK)

    death = [B(x=16, y=2, deg=-28, eye=1, ex=-1, near=(6.6, -4, 40, 6, 28, 10), far=(-6.4, 0, 190, 6, 26, -20), feet=((-2, 1), (8, 6)), crack=True, hot=1.0),
             B(x=16, y=0, deg=10, eye=0.65, ex=0, near=(6.6, 3, -50, 6, 20, -20), feet=((-7, 0), (7, 0)), crack=True, dull=True),
             *tumble(32, 32, [(hand, (9, 24, 150), (9, 29, 172), 2), (lie, (17, 19, 24), (18, 22, 70), 1), (hand, (22, 24, 40), (23, 29, 8), 3)], "keyhole.death", (((16, 9),), ((17, 5),)),
                     steps=(0.35, 0.7, 1.0))]
    return [("hidden", hidden), ("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


# --- Threadbare (box 18x24) ---------------------------------------------------------------------
def _button(p, x, y, big, dull=False):
    x, y = math.floor(x), math.floor(y)
    if big:                                               # the good button, brass
        m = p.ell(x + 0.5, y + 0.5, 2.6, 2.6)
        p.ring(m, PLUM[1])
        p.put(m, BRASS[3 if dull else 5])
        p.put(m & ~R.shift(m, 0, -1), BRASS[2 if dull else 4])
        p.put(p.px(x, y) | p.px(x + 1, y + 1), BRASS[1])
        if not dull:
            p.put(p.px(x + 1, y - 1), BRASS[6])
    else:                                                 # and the one that was to hand
        m = p.rect(x, y - 1, x + 1, y + 1)
        p.put(p.rect(x - 1, y - 1, x - 1, y + 1) | p.rect(x, y + 2, x + 1, y + 2), PLUM[2])
        p.put(m, PEWTER[3 if dull else 5])
        p.put(p.px(x, y) | p.px(x + 1, y), PEWTER[2])


def _doll_head(p, q, dull=False, mouth="flat"):
    m = p.blob(q((-6.4, -3), (-7.6, -8), (-5.4, -12.6), (0, -14), (5.6, -12.4), (7.6, -8), (6.4, -3), (2, -0.6), (-2.4, -0.8)))
    p.form(m, PLUM, 0.10, radius=2, cuts=(0.10, 0.34, 0.80, 0.99))
    sm = q((-3.6, -12.8), (-5.4, -8), (-4.4, -3))          # the seam down the side of its head
    for a, b in ((sm[0], sm[1]), (sm[1], sm[2])):
        p.put(p.line(a, b) & R.erode(m), PLUM[2])
    for (u, v), l in (((-3, -13), (-6, -16.6)), ((0, -13.6), (-1, -18)), ((3, -13), (4, -17))):     # frayed yarn
        a, b = q((u, v), l)
        t = p.line(a, b)
        p.under(R.dilate(t) & ~t, INK)
        p.put(t & ~m, OXBLOOD[4])
    a, b = q((-1.4, -7.4), (3.9, -8.2))
    _button(p, a[0] - 1, a[1], True, dull)
    _button(p, b[0], b[1] + 0.6, False, dull)
    if mouth == "open":
        g = p.ell(*q((3, -2.8))[0], 1.8, 1.7)
        p.put(g, INK)
    else:                                                 # a mouth sewn shut
        a, b = q((0.8, -3.4), (5.2, -3.6))
        p.put(p.line(a, b) & m, PLUM[1])
        p.put((p.px(a[0] + 1, a[1] - 1) | p.px(a[0] + 3, a[1] - 1) | p.px(a[0] + 1, a[1] + 1) | p.px(a[0] + 3, a[1] + 1)) & m, CORD[5])


def _needle(p, hand, ang, up=13.0, dn=9.0, thread=True):
    a, b = pol(hand, ang, up), pol(hand, ang + 180, dn)
    m = p.taper(b, a, 0.5, 0.9)
    p.ring(m)
    p.put(m, PEWTER[5])
    p.put(m & ~R.shift(m, -1, 0), PEWTER[6])
    e = pol(hand, ang, up - 2)
    ey = p.ell(e[0], e[1], 2.1, 2.9, math.radians(90 - ang))
    p.ring(ey)
    p.put(ey, PEWTER[6])
    c = (math.floor(e[0]), math.floor(e[1]))
    p.put(p.rect(c[0], c[1] - 1, c[0], c[1]), INK)
    return e


def threadbare(x=14.0, y=0.0, deg=0.0, feet=((-3.4, 0.0), (3.4, 0.0)), near=(9.0, 6.0), needle=86.0, off=(-6.0, 7.0), nod=0.0, sway=0, mouth="flat", dull=False, up=13.0, ends=None, tag="threadbare"):
    """near: the hand on the needle, off: the other, from the shoulders; ends: loose threads (x, y) from its back and hands."""
    p = D(32, 32)
    fl = 31.0
    o = (x, fl - 6.4 + y)
    q = local(o, deg)
    sh = q((0, -8))[0]
    nh, oh = (sh[0] + near[0], sh[1] + near[1]), (sh[0] + off[0], sh[1] + off[1])
    for a, b in ends or ():                               # cut short: the engine draws where they lead
        t = p.line(a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + 1)) | p.line(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + 1), b)
        p.under(R.dilate(t) & ~t, INK)
        p.put(t, OXBLOOD[5])
    p.limb(q((-3, -7.4))[0], oh, 1.7, 1.5, PLUM, bound=None)
    p.ball(oh[0], oh[1], 1.7, 1.7, CORD)
    for i, (fx, h) in enumerate(feet):                    # stuffed legs, one of another cloth
        a, b = q((-2.4 + 4.8 * i, -1))[0], (x + fx, fl - h - 1.6)
        p.limb(a, b, 1.9, 1.7, NIGHT if i == 0 else PLUM)
        m = p.poly([(b[0] - 2, fl - h), (b[0] - 1.8, fl - h - 2.6), (b[0] + 1.6, fl - h - 2.6), (b[0] + 3.2, fl - h - 0.8), (b[0] + 3.2, fl - h)])
        p.form(m, NIGHT if i == 0 else OXBLOOD, 0.10, radius=2)
    b = p.blob(q((-3, -10), (3, -10), (3.8, -5), (6.2, 0.6), (3, 1.4), (0, 0.2), (-3, 1.4), (-6.2, 0.6), (-3.8, -5)))
    p.form(b, PLUM, 0.04, radius=2, cuts=(0.10, 0.40, 0.84, 0.99))
    c = q((0.6, -8), (0.4, -1))                           # darned down the front
    p.put(p.line(*c) & b, PLUM[1])
    for v in (-6, -3):
        p.put(p.line(*q((-0.6, v), (1.8, v))) & R.erode(b), CORD[5])
    _doll_head(p, local(q((0.6, -7.6))[0], deg + nod, 0.9, 0.86), dull, mouth)
    if needle is not None:
        _needle(p, nh, needle, up)
    p.limb(q((3, -7.4))[0], nh, 1.8, 1.5, PLUM)
    p.ball(nh[0], nh[1], 1.8, 1.8, CORD)
    return p.done(True, tag)


def threadbare_frames():
    B = threadbare
    s4 = BEAT

    def loose(x, y, f):
        s = s4[f % 4]
        return (((x - 5, y - 6), (x - 11, y - 8 + s)), ((x - 5, y - 2), (x - 11, y + 1 + s)))

    idle = [B(y=(0, 0, 1, 1)[f], nod=(0, 3, 6, 3)[f], near=(9, 5), needle=86 + s4[f] * 0.5, off=(-6, 6 + s4[f] * 0.4), ends=loose(13, 27, f)) for f in range(4)]
    move = []
    for f in range(6):                                    # it is carried more than it walks: the feet dangle after
        a = 2 * math.pi * f / 6
        ft = tuple((bx + 4.5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 3.5) for bx, d in ((-1, 0), (1, math.pi)))
        move.append(B(y=-abs(K.sin(a)) * 1.6, deg=6 * K.sin(a), nod=-8 * K.sin(a), feet=ft, near=(9, 4 + K.sin(a)), needle=76 + 6 * K.cos(a), off=(-7, 3 - 2 * K.sin(a)), ends=loose(13, 26, f)))
    act = [B(y=1, nod=10, near=(8, 1), needle=80, off=(-7, 1), ends=loose(13, 28, 0)),
           B(y=0, deg=-4, nod=-8, near=(9, -3), needle=88, off=(-8, -5), mouth="open", up=9, ends=(((6, 13), (2, 6)), ((8, 24), (2, 26)))),
           B(y=-1, deg=-6, nod=-14, near=(10, -5), needle=84, off=(-8, -8), mouth="open", up=8, feet=((-4, 0), (4, 2)), ends=(((5, 10), (2, 3)), ((8, 22), (2, 18)), ((8, 25), (2, 29)), ((20, 24), (29, 28))))]
    hurt = [B(x=17, deg=-16, nod=-12, near=(9, -2), needle=60, off=(-7, -4), feet=((-2, 0), (7, 4)), dull=True, mouth="open"), B(x=15, deg=-8, nod=-10, near=(9, 3), needle=74, off=(-7, 2), feet=((-3, 0), (4, 1)), dull=True)]

    def head(p, o, d, k):
        _doll_head(p, local(o, d), True)

    def rag(p, o, d, k):
        q = local((o[0], 31), 0)
        h = (9, 6, 4.6)[k]
        m = p.blob(q((-8 - k, 0), (-6, -h * 0.7), (-1, -h), (4, -h * 0.6), (8 + k, -1), (8 + k, 0)))
        p.form(m, PLUM, -0.02, radius=3)
        p.put(p.line(*q((-3, -h * 0.6), (2, -h * 0.5))) & R.erode(m), CORD[5])
        for a, b in ((-10, -5), (6, 12)):                 # its stuffing: red thread, all of it
            y = 29 if k else 28
            t = p.line((o[0] + a, y + 1), ((o[0] + (a + b) / 2), y - 1)) | p.line((o[0] + (a + b) / 2, y - 1), (o[0] + b, y + 1))
            p.put(t & p.rect(2, 0, 29, 30), OXBLOOD[4 + k % 2])

    def stick(p, o, d, k):
        _needle(p, o, d, 10, 10)

    death = [B(x=18, y=-1, deg=-24, nod=-14, near=(7, -5), needle=50, up=9, off=(-7, -7), feet=((-1, 2), (7, 6)), mouth="open"), B(y=3, deg=8, nod=16, near=(8, 6), needle=30, off=(-6, 6), feet=((-6, 0), (6, 0)), dull=True),
             *tumble(32, 32, [(rag, (13, 30, 0), (13, 30, 0), 0), (stick, (22, 20, 50), (17, 29, 180), 1), (head, (13, 21, 14), (13, 25, 74), 3)], "threadbare.death", (((14, 8),), ((14, 4),)), steps=(0.4, 0.8, 1.0))]
    return [("idle", idle), ("move", move), ("act", act), ("hurt", hurt), ("death", death)]


ENEMIES = {
    "strayounce": rows(strayounce_frames),
    "keyhole": rows(keyhole_frames),
    "threadbare": rows(threadbare_frames),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
