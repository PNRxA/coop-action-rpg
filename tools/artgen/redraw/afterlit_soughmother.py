"""The Soughmother, Afterlit (docs/REMATCHES.md): the wind-ray of redraw/soughmother.py before she swallowed the
procession, when she still went before it. Her silk is whole and pale, ribbons stream from the spars, a crest
stands between the horns, little bells hang where the lanterns will, and her tail is twice as long and ends in
the great bell. Cell 252x200, feet at (132, 146); facing right.

Poses are in the pixels of the old cell, which lies at (56, 42) of this one (`afterlit_kit.Roomy`).
"""
from __future__ import annotations

import math

import artkit as K
from artkit import EMBER, GOLD, INK
from redraw import soughmother as M
from redraw.afterlit_kit import canvas, instead
from redraw.soughmother import OSS, lerp, off

R = K.R
WHITE = K.hx("ffffff")
CANVAS = canvas(252, 200, 56, 42)
SILK = K.ramp("2a1838", "5c3a58", "9a6a70", "c99c84", "e6cba4", "f8efd0")
RIBBON = K.ramp("2e1230", "6a1c40", "a8324a", "d45a4c", "ec9260", "f9cc92")
MOTHER, TAIL = M.mother, M.tail


# --- what she wears ---------------------------------------------------------------------------------
def bell(r, x, y, deg, z=1.0, lit=1, swing=0.0):
    """The great bell, mouth along `deg` (0: down). Its ring hangs at (x, y). z 1 = 22 px tall."""
    s = r.s
    q = lambda pts: K.xform(pts, (x, y), deg, z, z)
    tongue = K.xform([(0, 6), (swing, 21)], (x, y), deg, z, z)
    m = s.limb(tongue, 1.2, 1.2) | s.ell(*tongue[1], 2.9 * z, 2.9 * z)
    r.flat(m, GOLD[2])
    body = s.blob(q([(-3.4, 2), (3.4, 2), (6.4, 7), (7.4, 13), (10.6, 18), (0, 19.4), (-10.6, 18), (-7.4, 13), (-6.4, 7)]))
    r.part(body, GOLD, tones=(1, 2, 3, 4), radius=6)
    for v, w in ((8.4, 6.6), (15.4, 8.6)):
        r.s.put(s.line(*q([(-w, v), (0, v + 0.9), (w, v)])) & body, GOLD[1])
    lip = s.limb(q([(-10, 18), (0, 19.6), (10, 18)]), 1.3, 1.3)
    r.flat(lip, GOLD[3])
    s.put(lip & ~R.shift(lip, 0, 1), GOLD[4])
    if lit:                                             # a light runs round the lip
        s.put(s.limb(q([(-6, 19), (4, 19.6)]), 0.9, 0.7), EMBER[5] if lit > 1 else EMBER[4])
    r.flat(s.ell(x, y, 2.6 * z, 2.6 * z) & ~s.ell(x, y, 1.1 * z, 1.1 * z), GOLD[3])


def long_tail(r, pts, k=1.0):
    """The old tail goes on for as long again, and carries the bell."""
    if STATE.get("tail"):
        pts = STATE["tail"]
    else:
        (ax, ay), (bx, by) = pts[-2], pts[-1]
        ll = math.hypot(bx - ax, by - ay) + 1e-6
        ux, uy = (bx - ax) / ll, (by - ay) / ll
        up = -1 if r.floor else 1                       # lying down it curls up, in the air it hangs
        pts = list(pts) + [(bx + ux * 6 - 2, by + uy * 6 + 2 * up), (bx + ux * 8 - 6, by + uy * 8 + 5 * up)]
    s = r.s
    ln = K.spline(r.B((40, 85), (28, 87)) + list(pts), closed=False, steps=5)
    n = len(ln)
    m = R.empty(s.w, s.h)
    w = lambda i: 8.4 * (1 - i / n) ** 1.3 + 1.5
    for i in range(n - 1):
        m |= M.capsule(s, ln[i], ln[i + 1], w(i), w(i + 1))
    r.part(m, M.HIDE, tones=(1, 2, 3), radius=4)
    for i in range(int(n * 0.35), n - 3, 4):
        r.flat(s.ell(*ln[i], w(i) * 0.45 + 0.8, w(i) * 0.45 + 0.8) & r.clip, GOLD[3], ink=False)
    (ax, ay), (bx, by) = ln[-4], ln[-1]
    deg = STATE.get("bell")
    if deg is None:
        deg = math.degrees(math.atan2(-(bx - ax), by - ay)) * 0.5
        if r.floor:
            by = min(by, M.FLOOR - 21)
    bell(r, bx, by, deg, STATE.get("big", 0.9), STATE.get("lit", 1), STATE.get("swing", 2.0))


def chime(r, x, y, lit=1):
    """A hand bell where a lantern will hang."""
    s = r.s
    q = lambda pts: [(x + u, y + v) for u, v in pts]
    m = s.poly(q([(-1, 0), (1, 0), (2.4, 2), (3, 5), (4.2, 7), (-4.2, 7), (-3, 5), (-2.4, 2)]))
    r.flat(m, GOLD[3])
    s.put(m & s.poly(q([(-1, 0), (0, 0), (-0.6, 7), (-4.6, 7.4)])), GOLD[4])
    s.put(m & s.poly(q([(1.4, 1), (4.6, 7.4), (2, 7.4)])), GOLD[1])
    r.flat(s.rect(x - 1, y + 8, x, y + 9), EMBER[4 if lit else 2])


def ribbon(r, x, y, n, f, ph, deg=180, ramp=RIBBON, w=2.3):
    """Silk from a spar's end: a band that turns over as the wave runs down it. deg: where the wind takes it."""
    s = r.s
    a = math.radians(deg)
    ux, uy = K.cos(a), K.sin(a)
    P = []
    for i in range(9):
        t = i / 8
        v = K.wave(f, 1, 0) * 0 + 4.6 * t * K.sin(2 * math.pi * (ph + f - 1.1 * t))
        P.append((x + ux * n * t - uy * v, y + uy * n * t + ux * v))
    for i in range(8):
        face = K.sin(2 * math.pi * (ph + f - 1.1 * i / 8) + 1.2)
        ww = w * (0.55 + 0.45 * abs(face)) * (1 - 0.35 * i / 8)
        m = s.limb([P[i], P[i + 1]], ww, ww * 0.94)
        r.flat(m, ramp[3 if face > 0 else 2])
        s.put(m & ~R.shift(m, 0, 1), ramp[4 if face > 0 else 3])


def crest(r, at, deg, flare):
    """A fan of plumes between the horns. flare 0 laid back .. 1 up."""
    for k, n in ((0, 20), (2, 23), (1, 27)):
        d = deg - 142 + 52 * flare + (k - 1) * (9 + 9 * flare)
        q = lambda pts: K.xform(pts, K.xform([(-3, -15)], at, deg)[0], d)
        m = r.s.blob(q([(0, -1.6), (n * 0.5, -3.6), (n, -1.2), (n + 1.5, 1), (n * 0.5, 2.6), (0, 1.6)]))
        r.part(m, RIBBON, tones=(1, 2, 3, 4), radius=3)
        r.flat(r.s.ell(*q([(n - 2.6, 0)])[0], 2.2, 2.2), GOLD[4], ink=False)


STATE = {}


def mother(near, far, ph=1, f=0, n=6, body=(0, 0, 0), neck=(0, 0, 0), before=None, after=None, eye="idle", horns="rest", floor=False, lit=None,
           tail=None, bell_=None, swing=None, big=0.9, flow=None, silk=1.0, shine=False, **kw):
    """Her old pose, dressed. ph 1: the bell dull and the belly dark; ph 3: everything on her is lit."""
    bright = ph > 1 or shine
    t = f / n
    flow = flow if flow is not None else 186 + body[2] * 0.6
    STATE.clear()
    STATE.update(lit=2 if bright else 1, big=big, swing=K.wave(f, n, 0.4, 3) if swing is None else swing)
    if tail:
        STATE["tail"] = tail
    if bell_ is not None:
        STATE["bell"] = bell_

    def first(r):
        if before:
            before(r)
        for i in (0, 2):
            if i < len(far):
                ribbon(r, *far[i], 24 * silk, t, 0.15 + 0.2 * i, flow - 4, K.ramp("241030", "4a1638", "782a44", "9a4450", "b46a5a", "cc9a7a"), 1.9)

    def last(r):
        for i, ln in ((0, 34), (2, 30), (4, 24)):
            if i < len(near):
                ribbon(r, *near[i], ln * silk, t, 0.12 * i, flow + (6 - 3 * i))
        at = r.B((106, 81))[0]
        at = (at[0] + neck[0], at[1] + neck[1])
        crest(r, at, body[2] + neck[2] - kw.get("jaw", 0) * 0.36, {"hot": 0.9, "dim": -0.1, "shut": -0.25, "out": -0.3}.get(eye, 0.35))
        if after:
            after(r)
    return MOTHER(near, far, 1, f, n, body=body, neck=neck, before=first, after=last, eye=eye, horns=horns, floor=floor,
                  lit=(2 if bright else 0) if lit is None else lit, **kw)


def dressed(fn):
    def run(*a):
        with instead(M, CANVAS=CANVAS, VEIL=SILK, mother=mother, tail=long_tail, lamp=chime):
            return fn(*a)
    return run


# --- new moves ---------------------------------------------------------------------------------------
def smear(r, pts, w0, w1, tones=(3, 4, 5)):
    """The bell's way through the air, thickest at its head."""
    ln = K.spline(pts, closed=False, steps=6)
    n = len(ln) - 1
    for tone, k in zip(tones, (1.0, 0.62, 0.3)):
        m = R.empty(r.s.w, r.s.h)
        for i in range(n):
            a = (w0 + (w1 - w0) * i / n) * k
            b = (w0 + (w1 - w0) * (i + 1) / n) * k
            m |= M.capsule(r.s, ln[i], ln[i + 1], a, b)
        r.flat(m, EMBER[tone], ink=False)


def rung(r, x, y, k):
    """What the stroke does to the air and the floor. k: 0 the blow, then the rings that go out."""
    s = r.s
    if k == 0:
        for d, n, w in ((-90, 34, 5), (-52, 30, 4), (-128, 30, 4), (-20, 32, 4), (-160, 32, 4)):
            r.flat(s.poly(K.xform([(4, -w), (n, 0), (4, w)], (x, y), d)), EMBER[4], ink=False)
        r.flat(s.ell(x, y - 2, 13, 6), WHITE, ink=False)
    for j in range(2 if k else 1):
        rx, ry = 20 + 15 * k - 11 * j, 9 + 6 * k - 5 * j
        ring = s.ell(x, y - 2, rx, ry) & ~s.ell(x, y - 2, rx - 2, ry - 1.6) & s.rect(-99, -99, 299, y)
        r.flat(ring, EMBER[(4, 4, 3, 2)[min(k, 3)]], ink=False)


HIGH_N = [(44, 0), (20, 4), (4, 20), (0, 42), (10, 62)]
HIGH_F = [(128, 2), (108, -4), (86, 0), (70, 20)]


def knell_windup():
    """Her nose goes down and the tail comes up behind her, the bell last; held: it stands over her back, mouth to
    the sky, and she looks at where it will come down."""
    a = dict(n=3, shine=True)
    return [mother(M.N_GLIDE[5], M.F_GLIDE[5], f=0, body=(-1, 1, -3), neck=(-1, 0, 2), tail=[(10, 84), (-2, 78), (-14, 82), (-20, 94)], bell_=26, swing=5, **a),
            mother(M.N_GLIDE[0], M.F_GLIDE[0], f=1, body=(2, 0, 6), neck=(1, 1, 6), horns="fwd", tail=[(6, 78), (-8, 62), (-10, 40), (2, 20)], bell_=150, swing=-4,
                   big=1.05, **a),
            mother(HIGH_N, HIGH_F, f=2, body=(3, 1, 12), neck=(2, 3, 10), horns="fwd", eye="hot", gill=0.5, tail=[(8, 72), (0, 46), (8, 18), (34, -2), (58, -6)],
                   bell_=196, swing=0, big=1.25, bow=-4, **a)]


DOWN = (154, 97)                                        # the ring of the bell when its lip is on the floor, 22 px under her


def knell():
    a = dict(n=8, shine=True, big=1.3)
    over = [(10, 74), (12, 42), (38, 10), (84, -8), (126, 2), (150, 34)]
    lash = lambda x, y: [(12, 76), (16, 44), (44, 14), (92, 4), (132, 22), (x - 2, 60 + (y - 97) * 0.6), (x, y)]
    swept = [(4, 84), (2, 96), (8, 108), (20, 117), (35, 118)]
    return [
        # over her head: the whole beast is the arm
        mother(M.N_GLIDE[1], M.F_GLIDE[1], f=0, body=(2, -2, 2), neck=(2, 2, 12), horns="fwd", eye="hot", tail=over[:5], bell_=-116, swing=7,
               before=lambda r: smear(r, [(56, -18), (92, -24), (128, -14), (146, 4)], 3, 9), **a),
        mother(swept, M.F_GLIDE[3], f=1, body=(-3, -3, -9), neck=(-3, -2, -10), horns="up", eye="hot", jaw=12, tail=lash(*DOWN), bell_=0, swing=0, bow=7, fbow=5,
               before=lambda r: smear(r, [(146, -6), (162, 24), (162, 60), (156, 92)], 3, 11), after=lambda r: rung(r, DOWN[0], 125, 0), **a),
        mother(off(swept, 0, 2), off(M.F_GLIDE[3], 0, 2), f=2, body=(-3, -1, -8), neck=(-3, -1, -9), horns="up", eye="hot", jaw=8, tail=lash(DOWN[0], 98), bell_=3,
               swing=-7, bow=7, fbow=5, before=lambda r: rung(r, DOWN[0], 125, 1), **a),
        # it jumps
        mother(M.N_GLIDE[4], M.F_GLIDE[4], f=3, body=(-2, 0, -5), neck=(-2, 0, -5), horns="up", eye="hot", tail=lash(DOWN[0] - 3, 82), bell_=17, swing=8,
               before=lambda r: rung(r, DOWN[0], 125, 2), bow=-9, **a),
        mother(M.N_GLIDE[5], M.F_GLIDE[5], f=4, body=(-2, 1, -3), neck=(-1, 1, 0), horns="fwd", eye="hot", tail=lash(DOWN[0] - 1, 97), bell_=-4, swing=-6,
               after=lambda r: rung(r, DOWN[0], 125, 0), bow=-4, **a),
        # and lies: her opening
        mother([(6, 76), (10, 90), (20, 101), (33, 107), (47, 108)], [(80, 46), (65, 44), (53, 48), (44, 56)], f=5, body=(0, 4, 3), neck=(1, 3, 10), horns="rest", eye="dim",
               tail=lash(DOWN[0] - 4, 101), bell_=22, swing=-9, before=lambda r: rung(r, DOWN[0], 125, 2), gill=0.4, **{**a, "shine": False}),
        mother(M.N_GLIDE[0], M.F_GLIDE[0], f=6, body=(1, 0, 4), neck=(1, 1, 4), tail=over[:4] + [(104, 14)], bell_=30, swing=10, **{**a, "big": 1.15}),
        mother(M.N_GLIDE[1], M.F_GLIDE[1], f=7, body=(0, 0, 0), tail=[(6, 78), (-8, 64), (-14, 46), (-16, 30)], bell_=-150, swing=8, **{**a, "big": 1.0, "shine": False})]


BUD_N = [(140, 104), (126, 117), (104, 122), (78, 121), (52, 113)]
BUD_F = [(146, 62), (132, 48), (108, 40), (84, 42)]


def shut_over(r, k):
    """Both wings drawn over her: one from behind over the back, one from the front over the head; the light in there
    shows where they meet. k: 1 shut, less: on the way."""
    back = M.mix([(4, 96), (0, 80), (8, 62), (24, 46), (48, 38)], [(30, 116), (14, 104), (12, 82), (24, 62), (48, 50)], k)
    front = M.mix([(168, 50), (168, 84), (150, 112), (118, 126), (84, 124)], [(132, 54), (146, 82), (136, 108), (110, 122), (72, 121)], k)
    M.Wing(r, back, [-16, -12, -8, -6, -3], True, 0.07).draw()
    M.Wing(r, front, [14, 13, 10, 8, 5], True, 0.07).draw()
    if k < 1:
        return
    s = r.s
    ln = K.spline([(84, 62), (91, 76), (88, 94), (78, 112), (72, 121)], closed=False, steps=6)
    for w, c in ((3.0, EMBER[3]), (1.9, EMBER[4]), (0.8, WHITE)):
        m = s.limb(ln[2:], w * 0.4, w) & s.alpha
        s.put(m, c)
    for a, b in (((91, 78), (112, 84)), ((88, 96), (108, 105)), ((84, 88), (62, 84)), ((78, 106), (56, 104))):        # through the silk
        m = s.limb([a, lerp(a, b, 0.6), b], 1.3, 0.4) & s.alpha
        s.put(m, EMBER[3])


def furl_windup():
    """She shuts both wings round herself, head under, ribbons wound about; held as a bud with the light inside."""
    a = dict(n=3, shine=True)
    return [mother(M.N_GLIDE[4], M.F_GLIDE[4], f=0, body=(-1, 0, -4), neck=(-1, 1, 4), **a),
            mother(M.mix(M.N_GLIDE[3], BUD_N, 0.62), M.mix(M.F_GLIDE[0], BUD_F, 0.6), f=1, body=(-3, 2, 3), bow=8, fbow=-6, neck=(-8, 4, 18), horns="limp", silk=0.7,
                   tail=[(14, 98), (20, 112), (38, 122), (58, 126)], bell_=-40, after=lambda r: shut_over(r, 0.2), **a),
            mother(BUD_N, BUD_F, f=2, body=(-3, 3, 7), sx=0.94, bow=12, fbow=-12, neck=(-15, 7, 32), horns="limp", eye="hot", size=0.94, silk=0.45, flow=150,
                   tail=[(16, 104), (28, 120), (52, 129), (80, 131)], bell_=-62, swing=0, after=lambda r: shut_over(r, 1), **a)]


WIDE_N = [(34, -24), (4, -8), (-16, 28), (-18, 76), (6, 122)]
WIDE_F = [(160, -12), (130, -30), (98, -30), (70, -6)]


def burst(r, k):
    """The blow of air and silk: k 0 hard rays from her middle, then only what flies."""
    s = r.s
    x, y = r.B((76, 82))[0]
    if k == 0:
        for j in range(10):
            d = j * 36 + 8
            r.flat(s.poly(K.xform([(18, -4.5), (88, 0), (18, 4.5)], (x, y), d)), EMBER[4], ink=False)
            r.flat(s.poly(K.xform([(18, -2), (64, 0), (18, 2)], (x, y), d)), WHITE, ink=False)
    for j in range(12):
        px, py = K.polar(x, y, 74 + 14 * k, j * 30 + 11 + 7 * k)
        r.flat(s.rect(round(px), round(py), round(px) + (1 if k < 2 else 0), round(py) + 1) & s.whole(), EMBER[(5, 4, 3)[k]], ink=False)


def furl():
    a = dict(n=8, shine=True)
    up = [(4, 92), (-8, 108), (-16, 122)]
    return [mother(M.mix(BUD_N, WIDE_N, 0.7), M.mix(BUD_F, WIDE_F, 0.75), f=0, body=(0, -2, -4), bow=6, fbow=4, neck=(-2, -2, -8), horns="up", eye="hot", jaw=14, tail=up,
                   before=lambda r: burst(r, 0), silk=0.8, **a),
            mother(WIDE_N, WIDE_F, f=1, body=(0, -4, -8), sx=1.04, bow=-6, fbow=-5, neck=(1, -3, -14), horns="up", eye="hot", jaw=32, gill=0.5, tail=[(2, 88), (-12, 98), (-20, 106)],
                   before=lambda r: burst(r, 1), silk=1.15, **a),
            mother(off(WIDE_N, 2, 3), off(WIDE_F, -2, 3), f=2, body=(0, -3, -7), sx=1.03, bow=-8, fbow=-6, neck=(1, -2, -12), horns="up", eye="hot", jaw=26, gill=0.5,
                   tail=[(2, 90), (-11, 102), (-18, 112)], before=lambda r: burst(r, 2), silk=1.15, **a),
            # a half beat back in, and out again
            mother(M.mix(WIDE_N, BUD_N, 0.3), M.mix(WIDE_F, BUD_F, 0.3), f=3, body=(-1, 0, -2), bow=6, neck=(-3, 1, 0), horns="flare", eye="hot", jaw=8, gill=0.5, tail=up, silk=0.9, **a),
            mother(off(WIDE_N, 1, 1), off(WIDE_F, -1, 1), f=4, body=(0, -3, -6), sx=1.03, bow=-6, fbow=-5, neck=(1, -2, -12), horns="up", eye="hot", jaw=28, gill=0.5,
                   tail=[(2, 88), (-12, 98), (-20, 106)], before=lambda r: burst(r, 1), silk=1.15, **a),
            mother([(10, 62), (6, 80), (12, 96), (24, 106), (39, 109)], M.F_GLIDE[2], f=5, body=(0, 3, 3), neck=(1, 3, 10), horns="limp", eye="dim", gill=0.4, silk=0.8,
                   **{**a, "shine": False}),
            mother(M.N_GLIDE[4], M.F_GLIDE[4], f=6, body=(0, 2, 1), neck=(0, 2, 5), eye="dim", gill=0.5, **{**a, "shine": False}),
            mother(M.N_GLIDE[5], M.F_GLIDE[5], f=7, body=(0, 1, 0), **{**a, "shine": False})]


# --- the sheet ----------------------------------------------------------------------------------------
OLD = ("glide", "bank", "swoop", "draw", "inhale", "rear", "beat", "gather", "cast", "hurt")


def one(name, *a):
    return dressed(globals().get(name) or getattr(M, name))(*a)


def sheet():
    """One picture for all three phases, but for the glide and the stagger: what is lit on her tells which it is."""
    out = {n: one(n, 1) for n in OLD}
    for n in ("glide", "hurt"):
        out[n + "_3"] = one(n, 3)
        out[n + "_2"] = out[n + "_3"]
    for n in OLD:
        for ph in (2, 3):
            out.setdefault(f"{n}_{ph}", out[n])
    for n in ("rest", "roar", "death", "knell_windup", "knell", "furl_windup", "furl"):
        out[n] = one(n)
    return out



# --- what she lets go ------------------------------------------------------------------------------------
def plume():
    """A plume out of her crest, whirling, 24x24: two blades and an eye, so that it reads the same from every side."""
    fly, burst = [], []
    for f in range(6):
        s = K.Spr(24)
        q = lambda pts, d=0: K.xform(pts, (12, 12), f * 30 + d)
        m = R.empty(24, 24)
        for d in (0, 180):
            m |= s.blob(q([(0, -2.6), (5, -4.2), (9, -1.6), (9.6, 0.6), (5, 2.2), (0, 2.2)], d))
        s.put(R.dilate(m) & ~m, EMBER[0])
        s.put(m, EMBER[3])
        for d in (0, 180):
            s.put(s.blob(q([(0, -1.4), (5, -2.6), (8.6, -1), (4.6, 0.6), (0, 1)], d)) & m, EMBER[4])
        s.put(s.ell(12, 12, 3.4, 3.4), EMBER[4])
        s.put(s.ell(12, 12, 2.0, 2.0), WHITE)
        fly.append(s)
    for f in range(4):
        s = K.Spr(24)
        for k in range(5):
            d = k * 72 + f * 14
            a, n, w = ((1, 8, 2.8), (4, 7, 2.2), (7, 4, 1.6), (9, 2, 1))[f]
            s.put(s.poly(K.xform([(a, -w), (a + n, 0), (a, w)], (12, 12), d)), EMBER[(5, 4, 3, 2)[f]])
        burst.append(s)
    return {"fly": fly, "burst": burst}


ENEMIES = {"soughmother_afterlit": sheet}


def glow(sheet_):
    """Her lights and the shine of the bell's lip: the same tones as the old one's."""
    return M.glow(sheet_)


ENEMY_GLOW = {"soughmother_afterlit": glow}
ENEMY_FX = {"afterlit_plume": plume}
