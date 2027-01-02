"""The mini-bosses of the Eaves (docs/MINIBOSSES.md) and their effect sheets: Old Bellpull (a tassel with a beard, on the
end of a rope), the Good Chair (nobody was allowed to sit in it), the Lodger (a big untidy martin and its nest), the
Tallboy (a chest of drawers with everything in it) and Half-Past (a pendulum with a face, its hands for a moustache).

All face right; those on feet stand with their soles on the last row but one, those that hang do so from a fixed point of
the sheet (`ROPE`, `ROD`). Painter and ramps: redraw/mini_eaves_kit.py. Every windup row ends in the pose the game holds.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .foe_kit import enliven, keyed, posed, told
from .mini_eaves_kit import (
    BEAT,
    BONE,
    DUST,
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
    ik,
    lies,
    local,
    pol,
    puffs,
    rows,
    warm,
)

SOFT = (0.20, 0.42, 0.68, 0.97)


# --- Old Bellpull (80x88, box 26x42, hung by its rope) --------------------------------------------
ROPE = (40.0, 14.0)          # where the rope holds it, in every row but the last frames of the death


def _cord(p, pts, r=1.3, rm=LINEN, bound=True):
    """Twisted cord through points: a lay of dark every third pixel."""
    ms = [p.cap(a, b, r) for a, b in zip(pts, pts[1:])]
    al = ms[0].copy()
    for m in ms:
        al |= m
    p.ring(al, rm[1])
    p.put(al, rm[4])
    p.put(al & ~R.shift(al, 0, 1), rm[5])
    X, Y = R.grid(p.w, p.h)
    p.put(al & ((X + Y).astype(int) % 4 == 0), rm[3])
    return al


def _tuft(p, o, deg, ln=7.0, w=3.6, rm=ROSE, bias=0.06):
    """A small tassel that hangs from the end of a cord: what it has for hands."""
    q = local(o, deg)
    m = p.blob(q((-1.4, 0), (1.4, 0), (w, ln * 0.55), (w * 1.05, ln), (w * 0.3, ln - 1), (-w * 0.4, ln), (-w * 1.05, ln - 0.6), (-w, ln * 0.5)))
    p.form(m, rm, bias)
    p.lines(q((-w * 0.3, 3), (-w * 0.4, ln - 1)), rm[2], m)
    p.lines(q((w * 0.35, 3), (w * 0.5, ln - 1)), rm[2], m)
    t = p.poly(q((-2, -0.6), (2, -0.6), (2.2, 1.8), (-2.2, 1.8)))
    p.ring(t, rm[1])
    p.put(t, TICK[4])
    p.put(t & ~R.shift(t, 0, 1), TICK[5])


def _pull_head(p, h, eye, hot, brow, mouth, look):
    """A turned walnut knob, worn pale where hands have been; a nose like a drawer knob, brows of settled dust."""
    m = p.blob(h((-10.6, 8), (-12.2, 1), (-10.4, -6), (-5, -10.4), (0, -11.6), (5, -10.4), (10.4, -6), (12.2, 1), (10.6, 8), (5, 11.6), (-5, 11.6)))
    p.form(m, WALNUT, 0.06, cuts=SOFT)
    p.lines(h((-9.4, -5.4), (-5, -6.8), (4, -6.8), (9.4, -5.4)), WALNUT[2], m)      # a turned bead round its crown
    for u, w in ((-4.0, 3.2), (6.0, 3.0)):
        c = h((u, 0.4))[0]
        s = p.ell(c[0], c[1], w, 3.2) & m
        p.put(s, INK)
        if eye == "x":
            p.cross(c[0], c[1], L_D)
        elif eye == "swirl":                                    # one looks up, one looks down
            p.put(p.rect(math.floor(c[0]) - 1, math.floor(c[1]) + (-2 if u < 0 else 1), math.floor(c[0]), math.floor(c[1]) + (-1 if u < 0 else 2)), L_M)
        else:
            p.eye(c[0] - 1 + look, c[1] - 1.4, hot, 2, 3, eye == "shut")
    n = p.ell(*h((2.0, 4.0))[0], 3.0, 2.7)
    p.form(n, WALNUT, 0.22, cuts=SOFT)
    for sg, u in ((-1, -4.4), (1, 6.4)):                        # brows: lint that has settled there
        b = p.blob(h((u - 4, -3.2 - sg * brow * -0.9), (u - 1, -5.6 - sg * brow * -0.2), (u + 3.6, -4.2 + sg * brow * -0.9), (u + 3, -2.4 + sg * brow * -0.9), (u - 3, -1.8 + sg * brow * 0.9)))
        p.form(b, DUST, 0.10, radius=2, cuts=SOFT)
    return m


def bellpull(deg=0.0, ln=1.0, near=(-19.0, 40.0), far=(19.0, 38.0), hand=(8.0, -8.0), flare=1.0, sway=0.0, lift=0.0, twist=0.0, nod=0.0, head=0.0, eye="open", hot=0.0, brow=0.0, mouth="shut",
             look=0.4, ring=ROPE, rope=True, wild=0.0, tag="bellpull"):
    """Everything hangs from `ring` and turns about it. ln: how long it is pulled; near / far: the tufts it has for hands,
    in its own space; flare, sway, lift: how wide the fringe stands, where it blows, how far it is thrown up; twist: turns
    in the neck; wild: strands out of place."""
    p = E(80, 88)
    q = local(ring, deg)
    hy = 17.0 * ln ** 0.5 + head                                   # middle of the knob
    ny = hy + 12.0
    end = 53.0 * ln
    # far arm: a cord with a tuft at its end
    for (hx, hy_), dg, fa in ((far, hand[1], True),):
        a = q((6, ny + 1))[0]
        b = q((hx, hy_))[0]
        c = ((a[0] + b[0]) / 2 + 2, (a[1] + b[1]) / 2 + 3)
        _cord(p, [a, c, b], 1.1, LINEN)
        _tuft(p, b, deg * 0.3 + dg, rm=ROSE, bias=-0.16)
    # fringe: a beard of cords from the neck down, the outer ones shorter
    strands, n = [], 9
    for i in range(n):
        u = (i / (n - 1)) * 2 - 1
        jag = (R.hash01(i, 3, 7) - 0.5) * (3 + wild * 7)
        top = (u * 7.5, ny + 2)
        l = (end - ny) * (1 - 0.16 * abs(u) ** 2)
        bx = u * 12.5 * flare + sway * (0.6 + 0.4 * abs(u))
        by = ny + l * (1 - lift * (0.45 + 0.55 * abs(u))) + jag
        mx = u * 11 * (0.7 + 0.3 * flare) + sway * 0.35
        my = ny + l * 0.5 * (1 - lift * 0.35)
        strands.append(q(top, (mx, my), (bx, by)))
    sk = None
    for s in strands:
        pts = K.spline(s, closed=False, steps=5)
        for k, (a, b) in enumerate(zip(pts, pts[1:])):
            t = k / len(pts)
            m = p.cap(a, b, 2.3 - 0.5 * t)
            sk = m if sk is None else sk | m
    p.form(sk, LINEN, 0.0, cuts=(0.16, 0.36, 0.66, 0.97), radius=7)
    for i, s in enumerate(strands):                                # dark between the cords, a bound end on each
        pts = K.spline(s, closed=False, steps=5)
        if i < n - 1:
            o = K.spline(strands[i + 1], closed=False, steps=5)
            mid = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(pts, o)]
            p.lines(mid[3:], LINEN[2] if i % 2 else LINEN[3], sk)
        e = p.cap(pts[-2], pts[-2], 1.6) & sk
        p.put(e, TICK[4 if i % 2 else 3])
    # gilt net over the top of the fringe
    net = p.blob(q((-8.6, ny - 1), (8.6, ny - 1), (11.4, ny + 6), (9, ny + 9.4), (6, ny + 7), (2.6, ny + 10.4), (0, ny + 7.4), (-2.6, ny + 10.4), (-6, ny + 7), (-9, ny + 9.4), (-11.4, ny + 6)))
    p.form(net, ROSE, 0.05, cuts=SOFT)
    for u in (-6, -1.4, 3.2, 7.6):
        p.lines(q((u, ny), (u + 3.0 + twist * 2, ny + 7)), ROSE[2], net)
    # a mouth in the beard
    if mouth != "shut":
        w, h_ = (3.0, 2.4) if mouth == "o" else (5.2, 4.2)
        c = q((2.0, ny + 6))[0]
        m = p.ell(c[0], c[1], w, h_)
        p.ring(m, LINEN[1])
        p.put(m, INK)
        p.put(m & p.ell(c[0], c[1] + h_ * 0.7, w * 0.7, h_ * 0.5), ROSE[3])
    # neck: three turns of ticking thread
    nk = p.poly(q((-8.6, ny - 2.6), (8.6, ny - 2.6), (9.2, ny + 1.6), (-9.2, ny + 1.6)))
    p.ring(nk, TICK[1])
    p.put(nk, TICK[4])
    p.put(nk & ~R.shift(nk, 0, 1), TICK[6])
    for u in range(-9, 10, 4):
        p.lines(q((u, ny - 2.6), (u + 2 + twist * 3, ny + 1.6)), TICK[2], nk)
    # rope end and crown
    if rope:
        _cord(p, [ring, q((0, hy - 11))[0]], 1.4)
    cr = p.poly(q((-3.6, hy - 15), (3.6, hy - 15), (5.4, hy - 10.4), (-5.4, hy - 10.4)))
    p.form(cr, GILT, 0.05, radius=2, cuts=SOFT)
    h = local(q((0, hy))[0], deg * 1.0 + nod)
    _pull_head(p, h, eye, hot, brow, mouth, look)
    # near arm over all of it
    a = q((-8, ny + 1))[0]
    b = q(near)[0]
    c = ((a[0] + b[0]) / 2 - 2, (a[1] + b[1]) / 2 + 3)
    _cord(p, [a, c, b], 1.3, LINEN)
    _tuft(p, b, deg * 0.3 + hand[0], 8, 4, rm=ROSE, bias=0.10)
    return p


def _streaks(p, y0, y1, xs, col):
    for x, l in xs:
        p.under(p.rect(x, y0, x, y0 + l) & p.rect(2, 2, p.w - 3, y1), col)


def bellpull_frames():
    B = posed(bellpull, False, "bellpull")
    s4 = BEAT
    sw = (0, 1, 0, -1)
    rest = [B(ln=1.0 + s4[f] * 0.01, near=(-13, 47 + s4[f] * 0.5), far=(13, 46), eye="shut", brow=-0.6, nod=4, sway=sw[f] * 0.5, tag="bellpull.rest") for f in range(4)]
    idle = [B(deg=sw[f] * 2, near=(-18, 41 - s4[f]), far=(18, 39 - (0, 1, 1, 0)[f]), sway=-sw[f] * 1.6, eye="open", head=(0, 0, 0.6, 0.6)[f]) for f in range(4)]
    # a: it is drawn up its own rope, tufts high, and lets itself drop
    aw = [B(ln=0.93, near=(-19, 24), far=(19, 23), hand=(14, -14), brow=0.8, hot=0.4, flare=1.1),
          B(ln=0.86, near=(-18, 12), far=(18, 11), hand=(24, -24), brow=1.4, hot=0.6, flare=1.2),
          B(ln=0.78, near=(-15, 2), far=(15, 1), hand=(150, -150), brow=2.0, hot=1.0, flare=1.42, mouth="o")]
    a = [B(ln=1.05, near=(-15, 8), far=(15, 7), hand=(170, -170), brow=2.0, hot=1.0, flare=0.62, mouth="roar", fx=lambda p: _streaks(p, 4, 60, ((22, 14), (26, 20), (54, 18), (58, 12)), LINEN[4])),
         B(ln=0.98, near=(-24, 34), far=(24, 33), hand=(60, -60), brow=1.4, hot=0.6, flare=1.9, lift=0.35, mouth="o", wild=0.4),
         B(ln=1.0, near=(-20, 46), far=(20, 45), hand=(20, -20), brow=0.6, flare=1.4, lift=0.08)]
    # b: both hands on the rope over its head; it shakes the whole roof by it
    bw = [B(ln=0.98, near=(-11, 12), far=(11, 10), hand=(150, -150), brow=0.6, hot=0.4),
          B(ln=0.94, deg=-5, near=(-6, 3), far=(8, 2), hand=(170, -160), brow=1.2, hot=0.6, sway=4, mouth="o"),
          B(ln=0.90, deg=-10, near=(-4, 0), far=(7, -1), hand=(180, -170), brow=1.8, hot=1.0, sway=9, mouth="o", flare=1.1)]
    b = [B(ln=1.08, deg=9, near=(-4, 1), far=(7, 0), hand=(180, -170), brow=1.8, hot=1.0, sway=-9, mouth="roar", flare=1.1, wild=0.5),
         B(ln=1.08, deg=-8, near=(-4, 1), far=(7, 0), hand=(180, -170), brow=1.8, hot=0.6, sway=9, mouth="roar", flare=1.1, wild=0.5),
         B(ln=1.02, deg=4, near=(-9, 8), far=(11, 6), hand=(160, -160), brow=1.0, sway=-4, mouth="o")]
    # c: wound up tight as a towel, arms crossed; then it all flies out
    cw = [B(ln=1.03, near=(-9, 36), far=(9, 35), brow=0.8, hot=0.4, flare=0.7, twist=0.5, nod=-6),
          B(ln=1.03, near=(4, 37), far=(-4, 36), brow=1.4, hot=0.6, flare=0.42, twist=1.0, nod=-14, look=-1),
          B(ln=1.05, near=(9, 36), far=(-10, 35), brow=2.0, hot=1.0, flare=0.24, twist=1.6, nod=-22, look=-1.4)]

    def whirl(f):
        def draw(p):
            X, Y = R.grid(p.w, p.h)
            u, v = (X - 40) / 35.5, (Y - 54) / 9.5
            d = K.np.sqrt(u * u + v * v)
            an = K.np.degrees(K.np.arctan2(v, u)) % 360
            t = ((an - (f * 90 + 20)) % 360) / 230
            p.under((d <= 1) & (d > 1 - 0.36 * t) & (t <= 1), LINEN[3 if f % 2 else 4])
        return draw

    c = [B(ln=0.94, near=((-30, 38), (-15, 43), (-30, 35), (-13, 43))[f], far=((29, 35), (14, 42), (30, 38), (16, 43))[f], hand=(80, -80) if f % 2 == 0 else (30, -30), brow=1.8, hot=1.0 if f < 2 else 0.6,
           flare=(2.45, 2.05, 2.45, 2.0)[f], lift=(0.62, 0.55, 0.6, 0.48)[f], nod=(0, 10, -10, 6)[f], look=(1.4, -1.6, -1.6, 1.4)[f], mouth="roar", twist=-0.6, wild=0.3, fx=whirl(f)) for f in range(4)]
    # hanging low and limp: this is when it can be pulled
    tired = [B(ln=1.03 + s4[f] * 0.01, near=(-11, 48 + s4[f] * 0.4), far=(12, 47), eye="shut", brow=-1.0, nod=15 + s4[f] * 1.5, sway=sw[f] * 2 - 1, flare=0.72, mouth="o" if f in (1, 2) else "shut", head=4) for f in range(4)]
    # the bell has answered: hands over where ears would be, everything shaking
    rung = [B(ln=1.0, deg=(5, -5, 4, -4)[f], near=(-13, 18), far=(13, 17), hand=(-150, 150), eye="swirl", brow=-1.6, mouth="roar" if f % 2 == 0 else "o", sway=(-7, 7, -6, 6)[f], flare=1.25, wild=1.0, nod=(-6, 6, -6, 6)[f]) for f in range(4)]
    hurt = [B(deg=13, near=(-22, 20), far=(23, 19), hand=(60, -60), eye="x", brow=-1.4, mouth="o", sway=-9, flare=1.2, wild=0.6), B(deg=6, near=(-20, 30), far=(20, 30), hand=(30, -30), eye="x", brow=-1, sway=-4)]

    def ding(k):                                               # far up, and not for it
        def draw(p):
            for s_ in (-1, 1):
                for i, l in enumerate((3, 2) if k == 0 else (2,)):
                    x0 = 40 + s_ * (8 + i * 5 + k * 5)
                    p.under(p.line((x0, 7 - i), (x0 + s_ * l, 5 - i * 2 - k)), GILT[5 - k])
        return draw

    def fallen(h, w, knob, rope, near, far, nk, f=0):
        """A heap of cord, h high and w to either side, with a knob on it; rope: what comes down after it."""
        p = E(80, 88)
        _tuft(p, far[:2], far[2], 8, 4, rm=ROSE, bias=-0.1)
        q = local((39, 68))
        m = p.blob(q((-w, 0), (-w * 0.9, -h * 0.4), (-w * 0.45, -h * 0.9), (0, -h), (w * 0.5, -h * 0.82), (w * 0.92, -h * 0.35), (w, 0)))
        p.form(m, LINEN, 0.0, radius=5, cuts=(0.16, 0.36, 0.66, 0.97))
        for i in range(8):
            u = (i / 7 * 2 - 1)
            p.lines(q((u * w * 0.4, -h * 0.9), (u * w * 0.8, -h * 0.4), (u * w * 0.98, -1)), LINEN[2 if i % 2 else 3], R.erode(m))
        for i in range(5):
            x = 39 + (i / 4 * 2 - 1) * (w - 2)
            p.put(p.rect(x - 1, 66, x + 1, 67), TICK[4 if i % 2 else 3])
        n = p.poly(local((36, 68 - h * 0.86), nk)((-9, -2), (9, -2), (9, 2), (-9, 2)))
        p.ring(n, TICK[1])
        p.put(n, TICK[4])
        p.put(n & ~R.shift(n, 0, 1), TICK[6])
        if len(rope) > 1:
            _cord(p, K.spline(rope, closed=False, steps=4), 1.3)
        q = local(knob[:2], knob[2])
        cr = p.poly(q((-3.6, -15), (3.6, -15), (5.4, -10.4), (-5.4, -10.4)))
        p.form(cr, GILT, 0.05, radius=2, cuts=SOFT)
        _pull_head(p, q, "x" if f < 2 else "shut", 0, -1, "shut", 0)
        _tuft(p, near[:2], near[2], 8, 4, rm=ROSE)
        if f < 3:
            for i, x in enumerate((13, 66, 8, 72)[: 4 - f]):
                p.fluff(x + (f * 3 if x > 40 else -f * 3), 66 - f * 2 - i % 2, 2.2 - 0.4 * f, solid=True)
        return p.done(False, "bellpull.death")
    # a hundred years it has hung there for somebody to pull it. It does it itself; somewhere a bell goes; and the rope gives
    up = dict(hand=(180, -170), look=0.4)
    death = told(B, B(ln=1.0, deg=-14, near=(-22, 10), far=(20, 13), hand=(120, -120), eye="x", brow=-1.6, mouth="roar", sway=4, wild=0.8, flare=1.1), 0.5,
                 B(ln=0.97, deg=2, near=(-5, 1), far=(7, 0), brow=-1.0, hot=0.4, nod=-8, **up), B(ln=1.09, near=(-5, 4), far=(7, 3), brow=-0.6, mouth="o", flare=0.7, eye="shut", **up),
                 B(ln=0.99, near=(-7, 4), far=(9, 3), brow=-1.4, flare=1.1, hot=0.4, nod=-10, fx=ding(0), **up), B(ln=1.0, near=(-9, 14), far=(11, 13), brow=-1.4, hand=(150, -150), eye="shut", nod=6, fx=ding(1)),
                 B(ln=0.94, ring=(40, 17), rope=False, near=(-20, 8), far=(20, 7), hand=(150, -150), eye="shut", brow=-1.6, mouth="o", lift=0.3, flare=1.4, wild=0.6),
                 fallen(22, 15, (40, 37, -6), ((40, 24), (43, 12), (38, 2)), (17, 44, 60), (62, 42, -60), -4), fallen(13, 21, (42, 48, 12), ((37, 34), (28, 24), (44, 14), (38, 4)), (12, 56, 30), (68, 54, -30), -10, 1),
                 fallen(10, 24, (49, 53, 40), ((30, 58), (22, 46), (38, 38), (30, 30)), (11, 59, 14), (69, 58, -10), -16, 2), fallen(9, 24, (52, 56, 66), ((34, 57), (24, 56), (16, 60), (9, 64)), (11, 60, 12), (69, 59, -8), -20, 3),
                 fallen(9, 24, (52, 56, 60), ((34, 58), (24, 58), (16, 62), (9, 66)), (11, 60, 12), (69, 59, -8), -20, 3), fallen(9, 24, (52, 56, 62), ((34, 58), (24, 58), (16, 62), (9, 66)), (11, 60, 12), (69, 59, -8), -20, 3))
    return enliven(B, [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired), ("rung", rung), ("hurt", hurt), ("death", death)],
                   40, dict(near=(-12.0, 42.0), far=(12.0, 41.0), twist=1.2, look=-0.6, flare=0.82),
                   # it looks up along its rope; gives it a little tug; nothing; and turns once about itself, for something to do
                   (dict(near=(-12.0, 20.0), hand=(120.0, -8.0), nod=-9.0, look=0.0), dict(near=(-5.0, 3.0), hand=(180.0, -8.0), nod=-9.0, ln=1.03, look=0.0), dict(near=(-14.0, 34.0), nod=10.0, brow=-0.8, eye="shut"), dict(twist=1.4, flare=1.35, sway=3.0, near=(-22.0, 34.0), far=(22.0, 33.0))),
                   whole=("c", "rung"), wake=({}, dict(eye="open"), dict(eye="open", wild=0.3), dict(hot=0.4, wild=0.5, mouth="o", flare=1.3), dict(hot=0.4)))


def bellpull_dust_fx():
    """What it shakes down off the beams: the marked spot, then a century of fluff in one lump."""
    warn = []
    for f in range(2):
        p = E(24, 24)
        warm(p, 12, 23, 11, f + 1, 3)
        for k in range(2 + f):
            x, y = ((8, 5), (15, 9), (11, 14))[k]
            p.put(p.rect(x, y + f * 2, x + 1, y + 1 + f * 2), K.EMBER[4])
        warn.append(p)
    fall = []
    p = E(24, 24)
    for x, l in ((7, 5), (12, 3), (17, 6)):
        p.put(p.rect(x, 1, x, l), DUST[4])
    m = p.blob([(4, 14), (5, 8), (9, 7), (12, 4.6), (16, 7), (20, 9), (20, 15), (16, 19), (11, 18), (7, 19)])
    p.form(m, DUST, -0.04, cuts=(0.2, 0.42, 0.7, 0.97))
    p.lines([(8, 12), (12, 10), (15, 13), (12, 15)], DUST[3], m)
    p.lines([(14, 8), (18, 11)], TICK[4], m)
    p.put(p.rect(8, 14, 9, 15), BONE[5])
    fall.append(p.done(False, "bellpull_dust"))
    p = E(24, 24)
    for x, y, r in ((4, 20, 3), (20, 20, 3), (8, 17, 4.4), (16, 16, 4.6), (12, 19, 5)):
        p.fluff(x, y, r, solid=True)
    p.outline(INK) if hasattr(p, "outline") else None
    for x, y in ((3, 11), (12, 6), (20, 10)):
        p.under(p.rect(x, y, x + 1, y + 1), DUST[5])
    fall.append(p.done(True, "bellpull_dust"))
    p = E(24, 24)
    for x, y, r in ((5, 21.6, 2.6), (13, 21, 3.4), (20, 22, 2.2)):
        p.fluff(x, y, r, solid=True)
    p.under(p.rect(8, 14, 9, 15) | p.rect(16, 12, 17, 13), DUST[4])
    fall.append(p.done(True, "bellpull_dust"))
    return [("warn", warn), ("fall", fall)]


# --- The Good Chair (120x80, box 40x50) -----------------------------------------------------------
def _spring(p, a, b, w=3.0, n=4, rm=TIN):
    """A coil spring from a to b, seen from the side: how it bites and how it breaks."""
    d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1.0
    ux, uy = (b[0] - a[0]) / d, (b[1] - a[1]) / d
    pts = [a]
    for i in range(n * 2):
        t = (i + 0.5) / (n * 2)
        s = w if i % 2 else -w
        pts.append((a[0] + ux * d * t - uy * s, a[1] + uy * d * t + ux * s))
    pts.append(b)
    m = None
    for u, v in zip(pts, pts[1:]):
        l = p.line(u, v)
        m = l if m is None else m | l
    p.ring(m, rm[1])
    p.put(m, rm[5])
    p.put(m & R.shift(m, 1, 0), rm[4])


def _scroll(p, c, r=5.6, deg=0.0, bias=0.1):
    """The rolled front of an arm: a knuckle of damask with a carved boss in it."""
    m = p.ball(c[0], c[1], r, r * 0.96, ROSE)
    p.put(m & ~p.ell(c[0], c[1], r - 1.4, r - 1.5), ROSE[3])
    q = local(c, deg)
    b = p.ell(c[0], c[1], r * 0.52, r * 0.5)
    p.ring(b, ROSE[2])
    p.put(b, GILT[4])
    p.put(b & p.ell(c[0] + 0.8, c[1] - 0.8, r * 0.3, r * 0.3), GILT[5])
    return q


def _claw(p, x, y, far=False, up=0.0):
    """A carved foot: a claw round a ball."""
    q = local((x, y - up))
    m = p.blob(q((-3, -8), (3, -8), (2.4, -4.6), (5.6, -2.4), (5.4, 0), (-4.8, 0), (-5, -2.4), (-2.4, -4.6)))
    p.form(m, WALNUT, -0.22 if far else 0.08, radius=3, cuts=SOFT)
    if not far:
        for u in (-1.6, 1.8):
            p.lines(q((u, -2.4), (u, 0)), WALNUT[2], m)


def wingchair(x=44.0, y=0.0, deg=0.0, feet=((-15.0, 0.0), (15.0, 0.0)), near=(-21.0, -22.0), far=(21.0, -22.0), wing=1.0, jaw=0.0, eye="open", hot=0.0, brow=0.0, look=1.0, cord=False, bulge=0.0, sprung=0.0,
              squash=0.0, cloth=0.0, tongue=0.0, dust=0, tag="wingchair"):
    """x: middle of its feet; y: how far it is off them (negative = up); near / far: the fronts of its arms, in its own space (they
    are its fists); wing: 0 laid back .. 1 as built .. 2 folded shut over whoever sits there; jaw: how far the seat drops open; bulge:
    somebody pushing from inside; sprung: a spring through the seat; dust: nobody has moved it for a long time."""
    p = E(120, 80)
    fl = 79.0
    x += 6
    sx, sy = 1 + squash, 1 - squash
    o = (x, fl + y)
    q = local(o, deg, sx, sy)
    # far legs, then the back
    for i, (fx, up) in enumerate(feet):
        c = q((fx * 0.62, -7))[0]
        _claw(p, c[0] + 1, min(fl - up - 1, c[1] + 6), True)
    shut = max(0.0, wing - 1.0)
    spread = min(wing, 1.0)

    def ear(sg):                                                 # a wing, open
        w = 5 + 5.5 * spread + (2.5 if spread > 0.98 else 0)
        m = p.blob(q((sg * 13, -53), (sg * (15 + w * 0.7), -52), (sg * (15 + w), -45), (sg * (14.6 + w), -36), (sg * (16 + w * 0.4), -28), (sg * 13, -25)))
        p.form(m, ROSE, -0.10 if sg < 0 else 0.10, radius=4, cuts=SOFT)
        inner = p.blob(q((sg * 13, -50), (sg * (14 + w * 0.5), -49), (sg * (14 + w * 0.7), -43), (sg * (14 + w * 0.6), -35), (sg * 13, -29))) & m
        p.put(inner, ROSE[2 if sg < 0 else 3])

    if not shut:
        ear(-1)
        ear(1)
    b = p.blob(q((-15, -24), (-17, -36), (-16, -50), (-11, -55), (-5, -56), (0, -59), (5, -56), (11, -55), (16, -50), (17, -36), (15, -24)))
    p.form(b, ROSE, 0.04, radius=6, cuts=SOFT)
    # carved crest rail
    cr = p.blob(q((-12, -54), (-6, -57), (0, -61.6), (6, -57), (12, -54), (6, -54.4), (0, -57.6), (-6, -54.4)))
    p.form(cr, WALNUT, 0.16, radius=2, cuts=SOFT)
    c = q((0, -59))[0]
    p.put(p.rect(math.floor(c[0]) - 1, math.floor(c[1]) - 1, math.floor(c[0]), math.floor(c[1])), GILT[5])
    # tufting: the pleats run from button to button
    btn = q((-9, -33), (0, -31), (9, -33), (-5, -27), (5, -27))
    for a_, b_ in ((0, 3), (1, 3), (1, 4), (2, 4)):
        p.lines((btn[a_], btn[b_]), ROSE[3], R.erode(b))
    for bx, by in btn[:3]:
        p.put(p.rect(math.floor(bx), math.floor(by), math.floor(bx) + 1, math.floor(by) + 1) & b, ROSE[2])
        p.put(p.px(math.floor(bx) + 1, math.floor(by)) & b, ROSE[6])
    # the antimacassar, slipped a little, with a bitten hem
    k = cloth
    am = p.poly(q((-13, -53), (-6, -57), (0, -59), (6, -57), (13, -53), (13.4, -47.6 + k), (10.6, -46 + k), (8, -48 + k), (5.4, -46 + k), (2.6, -48 + k), (0, -46 + k), (-2.6, -48 + k), (-5.4, -46 + k), (-8, -48 + k), (-10.6, -46 + k), (-13.4, -47.6 + k)))
    p.form(am, LINEN, 0.08, radius=3, cuts=(0.18, 0.40, 0.66, 0.97))
    for u in (-9, -3.6, 1.8, 7.2):
        c = q((u + 0.8, -50 + k))[0]
        p.put(p.rect(math.floor(c[0]), math.floor(c[1]), math.floor(c[0]) + 1, math.floor(c[1])) & am, LINEN[3])
    # the eyes: two great upholstery buttons sunk in their sockets
    for i, u in enumerate((-5.6, 7.0)):
        c = q((u + look * 0.6, -39))[0]
        s = p.ell(c[0], c[1], 4.6 - 0.5 * i, 4.3)
        p.put(R.dilate(s) & b, ROSE[2])
        p.put(s, INK)
        if eye == "x":
            p.cross(c[0], c[1], L_D)
        elif eye == "shut":
            p.lines(((c[0] - 2.6, c[1] + 1), (c[0], c[1] + 2), (c[0] + 2.4, c[1] + 1)), L_D, s)
        else:
            bt = p.ell(c[0] + look * 0.5, c[1] + 0.2, 2.9, 2.8) & s
            p.put(bt, L_M if hot < 0.3 else L_C)
            if hot >= 1:
                p.put(bt, L_W)
                p.put(bt & ~p.ell(c[0] + look * 0.5, c[1] + 0.2, 2.0, 2.0), L_M)
            for dx, dy in ((-1, 0), (1, 0)):                     # the two holes it is sewn through
                p.put(p.px(math.floor(c[0] + look * 0.5) + dx, math.floor(c[1]) + dy), INK)
            lid = p.poly(local(c, deg + (1 if i else -1) * brow * 9)((-6, -7), (6, -7), (6, -2.2 + brow * 0.5), (-6, -2.2 + brow * 0.5))) & R.dilate(s)
            p.put(lid & b, ROSE[4])
            p.put(lid & b & ~R.shift(lid, 0, -1), ROSE[2])
    # the mouth: the gap over the seat, its springs for teeth
    j = jaw
    gap = p.poly(q((-14.4, -25), (14.4, -25), (15.4, -17 + j * 5), (-15.4, -17 + j * 5)))
    if j > 0.05:
        p.ring(gap, ROSE[1])
        p.put(gap, INK)
        p.put(gap & p.poly(q((-9, -17 + j * 1), (9, -17 + j * 1), (12, -13 + j * 5), (-12, -13 + j * 5))), ROSE[2])
        for u in (-10, -3.4, 3.4, 10):
            a_, b_ = q((u, -25), (u * 1.06, -24 + 4.6 * j))
            t = p.poly(q((u - 2.2, -25.4), (u + 2.2, -25.4), (u * 1.04, -24 + 5.4 * j)))
            p.put(t, BONE[4])
            p.put(t & ~R.shift(t, -1, 0), BONE[5])
    # apron and seat cushion
    ap = p.poly(q((-17, -17 + j * 4), (17, -17 + j * 4), (17.4, -7), (8, -5.4), (0, -7.4), (-8, -5.4), (-17.4, -7)))
    p.form(ap, ROSE, -0.08, radius=4, cuts=SOFT)
    rl = p.poly(q((-17.4, -8.4), (-8, -6.6), (0, -8.8), (8, -6.6), (17.4, -8.4), (17.4, -6), (8, -4.2), (0, -6.4), (-8, -4.2), (-17.4, -6)))
    p.form(rl, WALNUT, 0.10, radius=2, cuts=SOFT)
    t0 = -24 + j * 7
    tw = 15 + tongue * 1.5
    cu = p.blob(q((-tw, t0 + 1.4), (-tw + 2, t0), (tw - 2, t0), (tw, t0 + 1.4), (tw + 0.6, t0 + 5 + tongue * 5), (tw - 2.4, t0 + 8 + tongue * 7), (0, t0 + 8.8 + tongue * 8), (-tw + 2.4, t0 + 8 + tongue * 7), (-tw - 0.6, t0 + 5 + tongue * 5)))
    p.form(cu, ROSE, 0.10, radius=4, cuts=SOFT)
    v = t0 + 6.2 + tongue * 6
    p.lines(q((-tw + 1, v - 0.6), (0, v), (tw - 1, v - 0.6)), TICK[4], cu)       # piping
    p.lines(q((-tw + 1, v + 0.4), (0, v + 1), (tw - 1, v + 0.4)), TICK[2], cu)
    if sprung:
        a_ = q((5, t0 + 2))[0]
        _spring(p, a_, (a_[0] + 3, a_[1] - 13 * sprung), 2.8, 4)
        for u, w_ in ((0, 3.4), (8, 3.0)):
            c = q((u, t0 + 1))[0]
            p.fluff(c[0], c[1], w_, (5, 6), solid=True)
    # wings shut: they meet over the seat like the leaves of a door
    if shut:
        for sg in (-1, 1):
            e_ = 17 - 16.4 * shut + (0 if sg < 0 else 1)
            bu = bulge * (1 if sg > 0 else -0.4)
            m = p.blob(q((sg * 19, -52), (sg * (21 + bu), -38), (sg * 19, -18), (sg * 12, -12), (sg * e_, -14), (sg * e_ + bu, -30), (sg * e_, -46), (sg * 12, -54)))
            p.form(m, ROSE, 0.02 if sg < 0 else 0.10, radius=5, cuts=SOFT)
            for vv in (-44, -34, -24):                          # a row of nails along the edge
                c = q((sg * (e_ + 3), vv))[0]
                p.put(p.rect(math.floor(c[0]), math.floor(c[1]), math.floor(c[0]) + 1, math.floor(c[1]) + 1) & m, GILT[5])
    # arms: a sleeve of damask and a rolled fist
    for i, (hx, hy) in enumerate((far, near)):
        sg = 1 if i == 0 else -1
        a_ = q((sg * 17, -21))[0]
        c = q((hx, hy))[0]
        d = math.hypot(c[0] - a_[0], c[1] - a_[1])
        if d > 7:
            p.limb(a_, c, 4.8, 4.0, ROSE)
            for t in (0.0, 2.4):                                  # piping round the wrist
                u = pol(c, math.degrees(math.atan2(c[1] - a_[1], a_[0] - c[0])), 7.4 + t)
                w_ = local(u, math.degrees(math.atan2(c[1] - a_[1], c[0] - a_[0])))((0, -3.4), (0, 3.4))
                p.lines(w_, TICK[4 if not t else 2])
        else:
            pn = p.poly(q((sg * 17 - 4, -20), (sg * 17 + sg * 4 , -20), (sg * 17 + 4, -20), (sg * 18 + 3.4, -8), (sg * 18 - 3.4, -8)))
            p.form(pn, ROSE, 0.0 if sg < 0 else 0.08, radius=3, cuts=SOFT)
        _scroll(p, c)
    # near feet
    for i, (fx, up) in enumerate(feet):
        _claw(p, x + fx * 1.12, fl, False, up)
    if cord:                                                     # nobody sits here: a cord from arm to arm, and a card
        a_, m_, b_ = q((-20, -20), (0, -12), (20, -20))
        pts = K.spline([a_, ((a_[0] + m_[0]) / 2, m_[1] - 1.6), m_, ((b_[0] + m_[0]) / 2, m_[1] - 1.6), b_], closed=False, steps=4)
        ms = p.cap(pts[0], pts[0], 0.7)
        for u, w_ in zip(pts, pts[1:]):
            ms |= p.cap(u, w_, 0.75)
        p.ring(ms, TICK[1])
        p.put(ms, TICK[4])
        p.put(ms & ~R.shift(ms, 0, 1), TICK[5])
        c = (math.floor(m_[0]), math.floor(m_[1]))
        k_ = p.rect(c[0] - 4, c[1] + 1, c[0] + 4, c[1] + 6)
        p.ring(k_, INK)
        p.put(k_, BONE[5])
        p.put(p.rect(c[0] - 2, c[1] + 3, c[0] + 2, c[1] + 3) | p.rect(c[0] - 2, c[1] + 5, c[0] + 1, c[1] + 5), BONE[3])
    if dust:
        al = p.rgba[..., 3] > 0
        t = {u: int(K.np.argmax(al[:, u])) + 1 for u in range(p.w) if al[:, u].any()}
        lies(p, lambda u: t.get(u, 99), [0, 1, 1, 2, 2, 1, 1, 0, 0, 1, 2, 2, 3, 2, 2, 1, 1, 0, 1, 1, 2, 1, 1, 0, 0, 1, 1, 1], 36)
    return p


def _swing(p, c, r, a0, a1, w, col=LINEN[5], back=LINEN[3]):
    """A solid crescent behind a swung fist, thickest where it is now (a1); 0 = ahead, 90 = up."""
    for ww, cc in ((w, back), (w * 0.5, col)):
        out, inn = [], []
        for i in range(15):
            t = i / 14
            a = a0 + (a1 - a0) * t
            out.append(pol(c, a, r))
            inn.append(pol(c, a, r - ww * t))
        p.under(p.poly(out + inn[::-1]) & p.rect(2, 2, p.w - 3, p.h - 2), cc)


def wingchair_frames():
    B = posed(wingchair, True, "wingchair")
    s4 = BEAT
    rest = [B(eye="shut", cord=True, dust=1, squash=s4[f] * 0.006, wing=0.9, tag="wingchair.rest") for f in range(4)]
    idle = [B(squash=s4[f] * 0.012, near=(-21, -22 - (0, 0, 1, 1)[f]), far=(21, -22 - (0, 1, 1, 0)[f]), wing=0.9 + s4[f] * 0.05, jaw=0.1 + s4[f] * 0.06, brow=0.4) for f in range(4)]
    walk = []
    for f in range(6):                                           # it goes corner by corner, as furniture is moved
        a = 2 * math.pi * f / 6
        walk.append(B(deg=5 * K.sin(a), y=-1.5 * abs(K.sin(a)), feet=((-15 + 2 * K.cos(a), max(0.0, K.sin(a)) * 5), (15 + 2 * K.cos(a), max(0.0, -K.sin(a)) * 5)), near=(-21, -22 + 2 * K.sin(a)), far=(21, -22 - 2 * K.sin(a)),
                      brow=0.6, jaw=0.15, cloth=K.cos(a) * 0.7))
    # a: one arm drawn right back behind it, then round
    aw = [B(x=43, deg=-3, near=(-26, -27), far=(18, -26), brow=0.8, hot=0.4, jaw=0.2),
          B(x=42, deg=-8, near=(-32, -33), far=(14, -30), brow=1.2, hot=0.6, jaw=0.3, feet=((-15, 0), (15, 3))),
          B(x=41, deg=-13, near=(-34, -41), far=(10, -32), brow=1.7, hot=1.0, jaw=0.4, feet=((-15, 0), (15, 6)), wing=0.6)]
    a = [B(x=47, deg=13, near=(43, -26), far=(17, -18), brow=1.7, hot=1.0, jaw=0.6, feet=((-17, 4), (14, 0)), look=1.8, wing=0.8, fx=lambda p: _swing(p, (60, 50), 50, 150, -8, 15)),
         B(x=47, deg=14, near=(42, -18), far=(17, -18), brow=1.4, hot=0.6, jaw=0.5, feet=((-17, 4), (14, 0)), look=1.8, wing=0.8, fx=lambda p: _swing(p, (60, 52), 48, 70, -20, 8)),
         B(x=46, deg=8, near=(30, -16), far=(19, -20), brow=0.8, jaw=0.3, look=1.4)]
    # b: up on its hind legs
    bw = [B(x=43, deg=-6, near=(-22, -26), far=(22, -28), brow=0.8, hot=0.4, feet=((-15, 0), (15, 4))),
          B(x=41, y=-1, deg=-14, near=(-24, -31), far=(25, -34), brow=1.2, hot=0.6, feet=((-13, 0), (16, 10)), jaw=0.3),
          B(x=39, y=-2, deg=-22, near=(-25, -36), far=(27, -41), brow=1.8, hot=1.0, feet=((-11, 0), (17, 17)), jaw=0.5, wing=1.0)]
    b = [B(x=45, squash=0.16, deg=4, near=(-24, -15), far=(24, -15), brow=1.8, hot=1.0, jaw=0.6, cloth=-3, wing=0.4, fx=lambda p: puffs(p, 51, 79, 25, 4.2, 0)),
         B(x=45, squash=0.10, deg=2, near=(-23, -18), far=(23, -18), brow=1.2, hot=0.6, jaw=0.4, cloth=-1, wing=0.6, fx=lambda p: puffs(p, 51, 79, 31, 3.4, 1)),
         B(x=45, squash=0.03, brow=0.8, jaw=0.2, wing=0.8)]
    # c: do sit down
    cw = [B(jaw=0.5, brow=-0.6, wing=1.0, near=(-23, -25), far=(23, -25), hot=0.4),
          B(jaw=0.9, brow=0.6, wing=1.0, near=(-28, -30), far=(27, -31), hot=0.6, deg=-6, x=42, tongue=0.4),
          B(jaw=1.25, brow=1.6, wing=1.0, near=(-34, -36), far=(32, -38), hot=1.0, deg=-12, x=40, tongue=0.9, feet=((-14, 0), (16, 4)))]
    c = [B(x=52, deg=15, jaw=1.3, tongue=1.2, brow=1.6, hot=1.0, near=(24, -22), far=(35, -24), wing=0.9, feet=((-18, 6), (13, 0)), look=1.6, fx=lambda p: [p.under(p.rect(12 + i * 4, 40 + i * 11, 26 + i * 5, 41 + i * 11), LINEN[4]) for i in range(3)]),
         B(x=52, deg=6, jaw=0.6, brow=1.2, hot=0.6, near=(-8, -22), far=(26, -22), wing=1.55, tongue=0.3, feet=((-17, 2), (14, 0))),
         B(x=48, deg=-3, squash=0.05, near=(-13, -20), far=(15, -20), wing=1.98, brow=0.4),
         B(x=45, deg=0, near=(-14, -21), far=(15, -21), wing=2.0)]
    shut = [B(x=44 + (0, 1, 0, -1)[f], deg=(0, 3, 0, -3)[f], near=(-14, -21), far=(15, -21), wing=2.0, bulge=(0, 3.4, 0.6, 2.4)[f], squash=(0.02, -0.02, 0.02, 0)[f], brow=0.6, eye="shut" if f == 0 else "open", feet=((-15, (0, 2, 0, 0)[f]), (15, (0, 0, 0, 2)[f]))) for f in range(4)]
    tired = [B(x=43, deg=5 + s4[f] * 0.6, squash=0.05 + s4[f] * 0.01, near=(-22, -13), far=(24, -12), wing=0.2, jaw=0.85, tongue=1.3, eye="shut", sprung=1.0 + 0.06 * s4[f], cloth=3) for f in range(4)]
    hurt = [B(x=40, deg=-14, near=(-25, -30), far=(26, -31), eye="x", jaw=0.8, wing=0.5, cloth=-2, feet=((-14, 0), (16, 5))), B(x=42, deg=-6, near=(-23, -24), far=(23, -25), eye="x", jaw=0.4, wing=0.7)]

    # its springs go, one, two; out comes the breath of a hundred years; and it folds itself shut, round nobody at all
    quiet = dict(near=(-14, -21), far=(15, -21), wing=2.0)
    death = told(B, B(x=40, deg=-20, near=(-27, -38), far=(29, -40), eye="x", jaw=1.1, wing=0.8, cloth=-3, feet=((-12, 0), (17, 10))), 0.5,
                 B(x=45, deg=7, squash=0.05, near=(-24, -16), far=(25, -14), eye="x", jaw=0.9, wing=0.3, sprung=0.9, tongue=0.8), B(x=44, deg=-4, squash=-0.03, near=(-26, -22), far=(27, -21), eye="x", jaw=1.1, wing=0.1, sprung=1.9, tongue=1.1, cloth=-2, feet=((-15, 0), (15, 2))),
                 B(x=44, squash=0.17, near=(-27, -11), far=(28, -10), eye="shut", jaw=0.8, wing=0.0, sprung=1.3, tongue=1.3, cloth=2, fx=lambda p: puffs(p, 50, 79, 26, 4.2, 0)), B(x=44, squash=0.08, near=(-24, -17), far=(25, -16), eye="shut", jaw=0.4, wing=0.9, sprung=0.8, tongue=0.6, brow=-0.6, fx=lambda p: puffs(p, 50, 79, 32, 3.2, 1)),
                 B(x=44, squash=0.05, near=(-18, -20), far=(19, -20), eye="shut", jaw=0.1, wing=1.5, brow=-0.6), B(x=44, squash=0.03, deg=1, **quiet), B(x=44, squash=0.12, near=(-14, -20), far=(15, -20), wing=2.0, fx=lambda p: puffs(p, 50, 79, 24, 2.6, 1)), B(x=44, squash=0.08, cord=True, **quiet), B(x=44, squash=0.10, cord=True, dust=1, **quiet), B(x=44, squash=0.10, cord=True, dust=1, **quiet))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("shut", shut), ("tired", tired), ("hurt", hurt), ("death", death)],
                   50, dict(feet=((-11.0, 0.0), (11.0, 1.5)), near=(-18.0, -22.0), far=(18.0, -22.0), look=-1.2, wing=0.7),
                   # it wipes its seat with one arm, there and back. One never knows
                   (dict(near=(-12.0, -28.0), look=-0.6, brow=0.8), dict(near=(9.0, -26.0), look=1.2, brow=0.8, deg=2.0), dict(near=(-8.0, -26.0), look=-0.8, brow=0.8, deg=-1.0), dict(jaw=0.0, wing=1.0, squash=0.03, eye="shut", near=(-21.0, -21.0))),
                   loops=("shut",), wake=(dict(cord=True), dict(cord=True, eye="open", squash=0.03), dict(eye="open", cord=True, jaw=0.5), dict(hot=0.4, jaw=0.7, squash=-0.04, near=(-26.0, -27.0), far=(26.0, -28.0)), {}))


def wingchair_wave_fx():
    """Dust beaten out of a hundred years of carpet, rolling away from its feet: a curl with a hard lit lip."""
    out = []
    for f in range(4):
        p = E(24, 16)
        s = (0, 1, 1.6, 0.8)[f]
        m = p.blob([(3, 16), (4.4, 12.6 - (f % 2)), (7, 9 - s * 0.5), (9, 6 - s * 0.3), (13, 3.4 - s * 0.5), (18, 2.8 - s * 0.3), (20.8, 6), (20.4, 9.2), (18, 7.8), (16.6, 9.4), (18.4, 12.4), (20.6, 16)])
        p.form(m, DUST, -0.08, cuts=(0.2, 0.42, 0.70, 0.95))
        p.lines(((4 + f, 14.6), (8 + f * 0.5, 11), (12, 7.4)), DUST[2], R.erode(m))
        p.lines(((11 + f * 0.4, 15), (13, 11.6)), DUST[3], R.erode(m))
        lip = m & ~R.shift(m, 0, 1) & p.rect(11, 0, 23, 9)
        p.put(lip, DUST[6])
        x, y = ((4, 8), (6, 5), (3, 6), (5, 4))[f]
        p.under(p.rect(x, y, x + 1, y + 1), DUST[5])
        out.append(p.done(True, "wingchair_wave"))
    return [("roll", out)]


# --- The Tallboy (112x80, box 40x56) --------------------------------------------------------------
def _pull(p, x, y, hot=0.0):
    """A drop handle: two studs and a bail, a bone knob in the middle."""
    x, y = math.floor(x), math.floor(y)
    p.put(p.rect(x - 3, y - 1, x + 2, y + 2), WALNUT[3])
    p.put(p.rect(x - 3, y - 1, x - 3, y) | p.rect(x + 2, y - 1, x + 2, y) | p.rect(x - 2, y + 1, x + 1, y + 1), GILT[4])
    p.put(p.rect(x - 3, y - 1, x - 3, y - 1) | p.rect(x + 2, y - 1, x + 2, y - 1), GILT[6])
    p.put(p.rect(x - 1, y, x, y + 1), BONE[5])
    p.put(p.rect(x - 2, y + 2, x + 1, y + 2), WALNUT[2])


def _contents(p, q, x0, x1, y, kind, rise=1.0):
    """What looks over the edge of an open drawer: 0 stockings, 1 shirts and ticking, 2 the good linen."""
    if kind == 0:
        for u, h, rm in ((0.18, 5, ROSE), (0.42, 7, TICK), (0.66, 4.6, LINEN), (0.86, 6, ROSE)):
            x = x0 + (x1 - x0) * u
            m = p.blob(q((x - 3, y + 2), (x - 3, y - h * 0.6 * rise), (x - 0.6, y - h * rise), (x + 2.6, y - h * 0.7 * rise), (x + 3.2, y + 2)))
            p.form(m, rm, 0.05, radius=2, cuts=SOFT)
    elif kind == 1:
        m = p.blob(q((x0 + 1, y + 2), (x0 + 1, y - 2), (x0 + (x1 - x0) * 0.3, y - 5 * rise), (x0 + (x1 - x0) * 0.55, y - 3 * rise), (x0 + (x1 - x0) * 0.8, y - 5.6 * rise), (x1 - 1, y - 2), (x1 - 1, y + 2)))
        p.form(m, LINEN, 0.05, radius=3, cuts=SOFT)
        for u in (0.3, 0.42, 0.72, 0.84):
            x = x0 + (x1 - x0) * u
            p.lines(q((x, y - 7), (x, y + 2)), TICK[4], m)
    else:
        for k in range(2):
            yy = y - k * 2.4
            m = p.poly(q((x0 + 2 + k, yy - 2.4), (x1 - 2 - k * 2, yy - 2.4), (x1 - 2 - k * 2, yy + 1), (x0 + 2 + k, yy + 1)))
            p.ring(m, LINEN[1])
            p.put(m, LINEN[5 if k else 4])


ROWS_Y = ((-17, -7), (-29, -19), (-41, -31))      # the three great drawers, bottom to top: their fronts, above the floor
OUT = 25.0                                        # how far an open one stands out


def tallboy(x=36.0, y=0.0, deg=0.0, out=(0.0, 0.0, 0.0), feet=((-14.0, 0.0), (14.0, 0.0)), eye="open", hot=0.0, brow=0.0, look=1.0, lids=0.0, doily=0.0, squash=0.0, dust=0, fling=None, jam=0.0, lie=0, tag="tallboy", fx=None):
    """x: middle of its feet. out: how far each great drawer is pulled (bottom, middle, top; 0..1). The two small ones at the top
    are its eyes. lids: how far those have slid out; jam: drawers knocked crooked;
    lie: it has fallen over, feet and all."""
    p = E(112, 80)
    fl = 79.0
    x += 6
    q = local((x, fl + y), deg, 1 + squash, 1 - squash)
    if fx:
        fx(p)
    # feet: bracket feet that walk
    for i, (fx_, up) in enumerate(feet):
        c = (x + fx_, fl - up)
        if lie:
            m = p.blob(local(q((fx_, 0))[0], deg)((-4, -8), (4, -8), (4.4, -4), (6, 0), (-4.6, 0), (-4.6, -4)))
            p.form(m, WALNUT, -0.06 if i == 0 else 0.08, radius=3, cuts=SOFT)
            continue
        if y < -2:                                             # up on its toes
            p.limb(q((fx_ * 0.9, -5))[0], (c[0], c[1] - 6), 2.2, 2.0, WALNUT, bound=None)
        m = p.blob([(c[0] - 4, c[1] - 8), (c[0] + 4, c[1] - 8), (c[0] + 4.4, c[1] - 4), (c[0] + 6, c[1]), (c[0] - 4.6, c[1]), (c[0] - 4.6, c[1] - 4)])
        p.form(m, WALNUT, -0.06 if i == 0 else 0.08, radius=3, cuts=SOFT)
    # carcase: its left side in shadow, the front, a moulded top
    sd = p.poly(q((-21, -6), (-21, -56), (-16, -57), (-16, -5)))
    p.form(sd, WALNUT, -0.22, radius=3, cuts=SOFT)
    m = p.poly(q((-17, -5), (-17, -57), (18, -57), (18, -5)))
    p.ring(m, WALNUT[1])
    p.put(m, WALNUT[3])
    p.put(m & p.poly(q((16.2, -57), (19, -57), (19, -4), (16.2, -4))), WALNUT[4])
    p.put(m & p.poly(q((17.2, -57), (19, -57), (19, -20), (17.2, -20))), WALNUT[5])
    ap = p.poly(q((-18, -7), (19, -7), (18.6, -3), (8, -4.6), (1, -2.6), (-8, -4.6), (-18, -3)))
    p.form(ap, WALNUT, 0.02, radius=2, cuts=SOFT)
    # the great drawers, bottom first; an open one is a box that hangs out to the right of its hole
    for k, (y0, y1) in enumerate(ROWS_Y):
        o_ = out[k]
        hole = p.poly(q((-15, y0), (16, y0), (16, y1), (-15, y1)))
        if o_ <= 0.02:
            j = jam * (1 if k % 2 else -1)
            f_ = p.poly(q((-15, y0 + j), (16, y0 - j), (16, y1 - j), (-15, y1 + j))) & m
            p.put(hole, INK)
            p.put(f_, WALNUT[4])
            p.put(f_ & ~R.shift(f_, 0, 1), WALNUT[6])
            p.put(f_ & ~R.shift(f_, 0, -1), WALNUT[2])
            p.put(f_ & ~R.shift(f_, 1, 0), WALNUT[3])
            g = R.erode(f_)
            p.lines(q((-12, y0 + 3), (-4, y0 + 3), (0, y0 + 4)), WALNUT[3], g)
            p.lines(q((3, y1 - 3), (13, y1 - 3)), WALNUT[3], g)
            p.put(f_ & p.poly(q((11, y0 + 1), (17, y0 + 1), (17, y1 - 2), (13.4, y1 - 2))), WALNUT[5])      # the light side
            for u in (-8, 9):
                _pull(p, *q((u, (y0 + y1) / 2 + 0.6))[0])
        else:
            p.put(hole, INK)
            p.put(hole & p.poly(q((-15, y1 - 2), (16, y1 - 2), (16, y1), (-15, y1))), WALNUT[2])
    for k, (y0, y1) in enumerate(ROWS_Y):
        o_ = out[k]
        if o_ <= 0.02:
            continue
        a, b = -14 + 6 * o_, 17 + OUT * o_
        dr = -1.0 * jam
        _contents(p, q, a + 6, b - 3, y0 + 1, k, 0.5 + 0.5 * o_)
        s_ = p.poly(q((a, y0 + 1.4), (b, y0 + 1.4 + dr), (b, y1 + dr), (a, y1)))      # its long side
        p.ring(s_, WALNUT[1])
        p.put(s_, WALNUT[3])
        rim = p.poly(q((a, y0 + 1.4), (b, y0 + 1.4 + dr), (b, y0 + 3 + dr), (a, y0 + 3)))
        p.put(rim & s_, WALNUT[5])
        p.put(p.poly(q((a, y1 - 1.6), (b, y1 - 1.6 + dr), (b, y1 + dr), (a, y1))) & s_, WALNUT[2])
        p.lines(q((a + 8, y0 + 5.6), (b - 12, y0 + 5.6), (b - 8, y0 + 6.4)), WALNUT[2], R.erode(s_))
        fr = p.poly(q((b - 1, y0 - 1 + dr), (b + 4, y0 - 0.4 + dr), (b + 4, y1 + 0.6 + dr), (b - 1, y1 + dr)))      # the front, seen nearly edge on
        p.form(fr, WALNUT, 0.22, radius=2, cuts=SOFT)
        c = q((b + 5.4, (y0 + y1) / 2))[0]
        kn = p.ell(c[0], c[1], 1.9, 2.1)
        p.ring(kn)
        p.put(kn, BONE[5])
        p.put(kn & ~R.shift(kn, 0, -1), BONE[3])
    # eyes: the two small drawers
    for i, u in enumerate((-8.4, 9.4)):
        w = 6.4
        e0, e1 = -53, -44
        s_ = p.poly(q((u - w, e0), (u + w, e0), (u + w, e1), (u - w, e1)))
        p.put(R.dilate(s_) & m, WALNUT[2])
        if lids > 0:
            s2 = p.poly(q((u - w + lids * 1.4, e0 + lids), (u + w + lids * 2.4, e0 + lids), (u + w + lids * 2.4, e1 + lids * 1.6), (u - w + lids * 1.4, e1 + lids * 1.6)))
            p.put(s_, INK)
            p.ring(s2)
            s_ = s2
        p.put(s_, WALNUT[5])
        p.put(s_ & ~R.shift(s_, 0, 1), WALNUT[6])
        p.put(s_ & ~R.shift(s_, 0, -1), WALNUT[3])
        c = q((u + lids * 2, (e0 + e1) / 2 + lids * 1.3))[0]
        pl = p.ell(c[0], c[1], 4.4, 3.7) & s_
        p.put(pl, GILT[3])
        p.put(pl & p.ell(c[0] + 0.6, c[1] - 0.6, 3.6, 2.8), INK)
        if eye == "x":
            p.cross(c[0], c[1], L_D)
        elif eye == "shut":
            p.put(p.rect(math.floor(c[0]) - 2, math.floor(c[1]) + 1, math.floor(c[0]) + 1, math.floor(c[1]) + 1), GILT[4])
        else:                                                 # keyholes, somebody in
            kx = c[0] - 0.5 + look
            p.eye(kx - 0.6, c[1] - 2, hot, 2, 2)
            p.put(p.rect(math.floor(kx - 0.6), math.floor(c[1]), math.floor(kx - 0.6) + 1, math.floor(c[1]) + 1), L_W if hot >= 1 else L_C if hot > 0.3 else L_M)
            bz = 1 if i else -1
            lid = p.poly(q((u - w, e0 - 1), (u + w, e0 - 1), (u + w, e0 + 2.4 - bz * brow * 1.8), (u - w, e0 + 2.4 + bz * brow * 1.8))) & R.dilate(s_)
            p.put(lid, WALNUT[4])
            p.put(lid & ~R.shift(lid, 0, -1), WALNUT[2])
    # top board, cornice and what stands on it
    tp = p.poly(q((-23, -57), (21, -57), (22, -61), (-24, -61)))
    p.form(tp, WALNUT, 0.16, radius=2, cuts=SOFT)
    dy = doily
    dl = p.poly(q((-9, -62 + dy * 0.2), (13, -62 + dy * 0.2), (13.4, -58.4 + dy), (10.4, -56 + dy), (7.4, -58 + dy), (4.6, -55.6 + dy), (1.6, -58 + dy), (-1.6, -56 + dy), (-4.4, -58 + dy), (-7, -56.4 + dy), (-9.6, -58.6 + dy)))
    p.form(dl, LINEN, 0.12, radius=2, cuts=SOFT)
    if dust:
        a_ = p.rgba[..., 3] > 0
        t = {x_: int(K.np.argmax(a_[:, x_])) + 1 for x_ in range(p.w) if a_[:, x_].any()}
        lies(p, lambda x_: t.get(x_, 99), [0, 1, 1, 2, 1, 1, 0, 1, 1, 2, 3, 3, 2, 2, 1, 1, 1, 0, 0, 1, 1, 2, 2, 1, 1, 2, 1, 1, 0, 0, 1, 2, 2, 2, 1, 1, 0], int(x - 18))
    if fling:
        for u, v, k_, d_ in fling:
            _rag(p, (u, v), d_, k_)
    return p.done(True, tag)


def _rag(p, o, deg, kind=0, s=1.0):
    """Something out of a drawer, flying: 0 a stocking, 1 a ticking pillowcase, 2 a rolled pair."""
    q = local(o, deg, s, s)
    if kind == 0:
        m = p.blob(q((-7, -2.4), (0, -2.6), (4, -1.6), (4.4, 3), (6, 6), (2.4, 7), (0, 3.4), (-1, 1.6), (-7, 1.8)))
        p.form(m, ROSE, 0.08, radius=2, cuts=SOFT)
        for u in (-5, -2):
            p.lines(q((u, -3), (u, 2)), LINEN[5], m)
    elif kind == 1:
        m = p.blob(q((-6, -5), (0, -4), (6, -5.4), (5, 0), (6.4, 5), (0, 4), (-6.4, 5), (-5, 0)))
        p.form(m, LINEN, 0.06, radius=3, cuts=SOFT)
        for u in (-3, 0, 3):
            p.lines(q((u, -5), (u, 5)), TICK[4], m)
    else:
        m = p.ell(o[0], o[1], 4.4 * s, 4.0 * s)
        p.form(m, TICK, 0.05, cuts=SOFT)
        p.lines(q((-2.4, 1), (0, -1.6), (2.4, 0.6)), TICK[2], m)
        c = p.poly(q((2, -4), (5, -3), (5, 0), (2.4, -0.6))) & m
        p.put(c, LINEN[5])


def tallboy_frames():
    B = keyed(tallboy)
    s4 = BEAT
    rest = [B(eye="shut", dust=1, brow=-0.4, squash=s4[f] * 0.004, tag="tallboy.rest") for f in range(4)]
    idle = [B(squash=s4[f] * 0.008, brow=0.5, out=(0, 0.06 * s4[f], 0), look=(1, 1, 1, 0)[f]) for f in range(4)]
    walk = []
    for f in range(6):                                        # corner after corner, the way two people shift one
        a = 2 * math.pi * f / 6
        walk.append(B(deg=4.5 * K.sin(a), y=-1.2 * abs(K.sin(a)), feet=((-14 + 2 * K.cos(a), max(0.0, K.sin(a)) * 5), (14 + 2 * K.cos(a), max(0.0, -K.sin(a)) * 5)), brow=0.7, out=(0.10 * max(0, K.sin(a)), 0, 0.12 * max(0, -K.sin(a)))))
    # a: leans back with its top drawer half open, then throws the lot
    aw = [B(deg=-4, out=(0, 0, 0.2), brow=0.8, hot=0.4, feet=((-14, 0), (14, 2))),
          B(x=38, deg=-10, out=(0, 0, 0.42), brow=1.2, hot=0.6, feet=((-15, 0), (13, 6))),
          B(x=40, deg=-16, out=(0, 0.1, 0.6), brow=1.7, hot=1.0, feet=((-16, 0), (12, 11)))]
    a = [B(x=36, deg=12, out=(0, 0, 1.0), brow=1.7, hot=1.0, feet=((-15, 5), (14, 0)), fling=((88, 24, 0, -20), (78, 12, 2, 0), (94, 38, 1, 20)), doily=2),
         B(x=36, deg=9, out=(0, 0, 0.9), brow=1.2, hot=0.6, feet=((-15, 3), (14, 0)), fling=((96, 14, 0, 30),), doily=1),
         B(x=36, deg=3, out=(0, 0, 0.4), brow=0.7)]
    # b: rises on tiptoe, everything rattling, and drops
    bw = [B(y=-3, feet=((-13, 0), (13, 0)), brow=0.8, hot=0.4, jam=0.6),
          B(y=-7, deg=2, feet=((-10, 0), (10, 0)), brow=1.2, hot=0.6, jam=1.0),
          B(y=-10, deg=-2, feet=((-8, 5), (8, 5)), brow=1.8, hot=1.0, jam=1.4, squash=-0.05)]
    b = [B(squash=0.09, feet=((-17, 0), (17, 0)), brow=1.8, hot=1.0, jam=1.2, out=(0.2, 0.12, 0.2), doily=-3, fx=lambda p: puffs(p, 42, 79, 25, 4.0, 0)),
         B(squash=0.05, feet=((-16, 0), (16, 0)), brow=1.2, hot=0.6, jam=0.8, out=(0.12, 0.06, 0.1), doily=-1, fx=lambda p: puffs(p, 42, 79, 28, 3.2, 1)),
         B(squash=0.02, brow=0.8, jam=0.4)]
    # c: holds everything in; then bottom, middle, top, and the top one is emptied over the floor
    cw = [B(squash=0.04, brow=0.8, hot=0.4, jam=0.6, x=35), B(squash=0.07, deg=-3, brow=1.3, hot=0.6, jam=1.0, x=34, lids=0.5), B(squash=0.10, deg=-6, brow=1.9, hot=1.0, jam=1.6, x=33, lids=1.0, feet=((-16, 0), (16, 2)))]
    c = [B(out=(1.0, 0, 0), deg=3, brow=1.6, hot=1.0, jam=0.4), B(out=(1.0, 1.0, 0), deg=4, brow=1.6, hot=1.0, jam=0.4), B(out=(1.0, 1.0, 1.0), deg=5, brow=1.6, hot=1.0, jam=0.4),
         B(out=(1.0, 1.0, 1.0), deg=9, brow=1.2, hot=0.6, jam=1.0, feet=((-15, 3), (14, 0)), doily=2, fling=((86, 26, 1, 40), (94, 40, 0, 60), (78, 14, 2, 0)))]
    opened = [B(out=(1.0, 1.0, 0.94 + 0.03 * s4[f]), eye="open" if f < 3 else "shut", brow=-0.9, look=0, lids=0.8, jam=0.3 * s4[f], squash=s4[f] * 0.006, deg=2) for f in range(4)]
    tired = [B(deg=6 + s4[f] * 0.6, out=(0.0, 0.34 + 0.03 * s4[f], 0.0), eye="shut", brow=-1, lids=1.0, jam=1.2, squash=0.03 + 0.006 * s4[f], feet=((-16, 0), (15, 0)), doily=2) for f in range(4)]
    hurt = [B(x=35, deg=-12, eye="x", out=(0.3, 0, 0.24), jam=1.6, feet=((-14, 0), (14, 6)), lids=1), B(x=35, deg=-5, eye="x", out=(0.12, 0, 0.1), jam=0.8, feet=((-14, 0), (14, 2)), lids=0.6)]

    # it must be in one of them. The bottom one, the middle one, the top one; and with all three out it goes over, as they do
    hunt = dict(eye="open", hot=0.0, look=1.4, lids=0.6)
    down = dict(x=14, y=-18, deg=90, lie=1, eye="x", lids=1.0)
    death = told(B, B(x=36, deg=-14, eye="x", out=(0.4, 0.2, 0.4), jam=1.8, feet=((-13, 0), (15, 9)), lids=1.2, doily=-2), 0.5,
                 B(deg=1, out=(1.0, 0, 0), jam=0.6, brow=-0.6, fling=((88, 52, 0, 20),), **hunt), B(deg=3, out=(1.0, 1.0, 0), jam=0.8, brow=-0.8, fling=((96, 30, 1, 30), (90, 74, 0, 4)), **hunt), B(deg=6, out=(1.0, 1.0, 1.0), jam=1.0, brow=-1.2, fling=((88, 12, 2, 0), (98, 56, 1, 60), (90, 74, 0, 4)), **hunt),
                 B(x=38, deg=13, out=(1.0, 1.0, 1.0), jam=1.2, brow=-1.6, feet=((-15, 7), (14, 0)), fling=((98, 30, 2, 0), (98, 73, 1, 8), (90, 74, 0, 4)), doily=2, **{**hunt, "hot": 0.4}),
                 B(x=33, y=-3, deg=46, out=(0.5, 0.25, 0.1), jam=1.0, lie=1, eye="open", hot=1.0, lids=0.8, doily=-3, fling=((84, 8, 0, 200),)),
                 B(squash=-0.03, jam=1.6, fling=((58, 20, 0, 160), (92, 40, 2, 0)), fx=lambda p: puffs(p, 52, 79, 42, 4.0, 0), **{**down, "y": -17.4}), B(jam=1.2, fling=((52, 16, 0, 120), (97, 56, 2, 0)), fx=lambda p: puffs(p, 52, 79, 46, 3.2, 1), **{**down, "deg": 87, "y": -20}),
                 B(jam=0.9, fling=((49, 24, 0, 60), (99, 75, 2, 0)), **down), B(jam=0.9, fling=((50, 33, 0, 20), (99, 75, 2, 0)), **down), B(jam=0.9, fling=((50, 38, 0, 4), (99, 75, 2, 0)), **down), B(jam=0.9, fling=((50, 38, 0, 4), (99, 75, 2, 0)), **down))
    return enliven(B, [("rest", rest), ("idle", idle), ("walk", walk), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("open", opened), ("tired", tired), ("hurt", hurt), ("death", death)],
                   42, dict(feet=((-11.0, 0.0), (11.0, 1.5)), look=-1.0, squash=-0.02, doily=-0.6),
                   # it has a look whether everything is still there, and shuts itself again with a bump
                   (dict(out=(0.0, 0.0, 0.22), look=1.4, brow=0.0), dict(out=(0.0, 0.0, 0.46), look=1.4, deg=3.0, brow=-0.6), dict(out=(0.0, 0.0, 0.0), deg=-3.0, jam=0.9, eye="shut", squash=0.02), dict(deg=1.5, jam=0.3, look=0.0)),
                   loops=("open",), wake=(dict(dust=1), dict(dust=1, eye="open", jam=0.4), dict(dust=1, eye="open", out=(0.14, 0.0, 0.2), jam=0.6), dict(hot=0.4, jam=1.0, out=(0.0, 0.16, 0.0), squash=-0.03, doily=-2.0), {}))


def tallboy_sock_fx():
    """What it throws, rolled up so that it flies."""
    out = []
    for f in range(4):
        p = E(16, 16)
        _rag(p, (8, 8), f * 90, 2, 1.12)
        c = local((8, 8), f * 90)((3.4, -2.2))[0]
        p.put(p.ell(c[0], c[1], 1.6, 1.6) & (p.rgba[..., 3] > 0) & (p.rgba[..., 0] != INK[0]), LINEN[5])
        out.append(p.done(False, "tallboy_sock"))
    return [("fly", out)]


def tallboy_heap_fx():
    """The top drawer emptied over somebody: the marked spot, then a season's washing in one bundle."""
    warn = []
    for f in range(2):
        p = E(32, 24)
        warm(p, 16, 23, 14, f + 1, 3)
        for x, y in ((9, 6), (20, 9), (15, 13))[:2 + f]:
            p.put(p.rect(x, y + f * 2, x + 2, y + f * 2) | p.rect(x + 1, y - 1 + f * 2, x + 1, y + 1 + f * 2), K.EMBER[4])
        warn.append(p)
    fall = []
    p = E(32, 24)
    for x, l in ((8, 5), (16, 3), (24, 6)):
        p.put(p.rect(x, 1, x, l), LINEN[4])
    _rag(p, (10, 13), 20, 1)
    _rag(p, (22, 14), -30, 0)
    _rag(p, (16, 10), 0, 2)
    fall.append(p.done(False, "tallboy_heap"))
    p = E(32, 24)
    m = p.blob([(4, 23), (5, 17), (9, 13), (15, 10), (22, 12), (27, 17), (27.6, 23)])
    p.form(m, LINEN, 0.02, radius=5, cuts=SOFT)
    for u in (10, 13, 16):
        p.lines([(u, 9), (u - 3, 23)], TICK[4], R.erode(m))
    s_ = p.blob([(17, 12), (23, 13), (28, 18), (27.6, 23), (21, 23), (21, 17)]) & m
    p.form(s_, ROSE, 0.06, radius=3, cuts=SOFT)
    p.under(p.rect(6, 6, 7, 7) | p.rect(24, 5, 25, 6), LINEN[5])
    fall.append(p.done(True, "tallboy_heap"))
    p = E(32, 24)
    m = p.blob([(4, 23), (6, 19), (12, 16.6), (18, 18), (24, 17.4), (27.6, 23)])
    p.form(m, LINEN, 0.02, radius=3, cuts=SOFT)
    p.lines([(9, 16), (7, 23)], TICK[4], R.erode(m))
    p.lines([(12, 16), (11, 23)], TICK[4], R.erode(m))
    s_ = p.blob([(20, 18), (26, 18), (27.6, 23), (20, 23)]) & m
    p.form(s_, ROSE, 0.06, radius=2, cuts=SOFT)
    fall.append(p.done(True, "tallboy_heap"))
    return [("warn", warn), ("fall", fall)]


def tallboy_wave_fx():
    """Floorboards jumping one after another: the nearest stands on end, nails flying."""
    out = []
    for f in range(4):
        p = E(24, 16)
        for x, a, h, b in (((6, -10, 6, -0.1), (15, 14, 11, 0.08)), ((8, -16, 7, -0.08), (13, 26, 11, 0.08)), ((7, -8, 5, -0.1), (17, 6, 11, 0.08)), ((8, -18, 6, -0.08), (14, 20, 11, 0.08)))[f]:
            q = local((x, 16), a)
            m = p.poly(q((-3, 1), (-3, -h), (3, -h - 1), (3, 1)))
            p.form(m, WALNUT, b, radius=2, cuts=SOFT)
            p.lines(q((0, -h + 2), (0, -1)), WALNUT[2], R.erode(m))
            p.put(m & ~R.shift(m, 0, 1), WALNUT[6])
        x, y = ((10, 3), (8, 4), (9, 5), (7, 3))[f]
        p.under(p.rect(x, y, x, y + 2), TIN[5])
        p.fluff(11, 14, 2.6)
        out.append(p.done(True, "tallboy_wave"))
    return [("roll", out)]


# --- The Lodger (104x88, box 36x28, on the wing; its middle is drawn at BIRD) ---------------------
BIRD = (50.0, 50.0)
BACK = {1: K.hx("1a1530"), 2: K.hx("2a2648"), 3: K.hx("3c3a68"), 4: K.hx("56568e"), 5: K.hx("7c7cb4"), 6: K.hx("b0b2dc")}      # ink-blue feathers
STRAW = {1: K.hx("3a2434"), 2: K.hx("6a4a44"), 3: K.hx("97764e"), 4: K.hx("bd9e68"), 5: K.hx("dcc48c"), 6: K.hx("f0e2b8")}     # what it builds with


def _spoon(p, a, b):
    """A stolen teaspoon: the bowl is at b."""
    m = p.cap(a, b, 0.7) | p.ell(b[0], b[1], 2.6, 2.0)
    p.ring(m, TIN[1])
    p.put(m, TIN[5])
    p.put(p.ell(b[0], b[1], 1.5, 1.0), TIN[4])
    p.put(m & ~R.shift(m, 0, 1), TIN[6])


def _wing(p, root, ang, ln, fold=0.0, far=False):
    """One wing: a long narrow sickle, fingered at its trailing edge, a feather or two missing. ang: 0 = ahead, 90 = up."""
    q = local(root, -ang)
    b = -0.22 if far else 0.06
    s = 1 - 0.45 * fold
    sg = -1                                                      # the feathers trail behind (to the bird's tail)
    tips = [(ln, 0), (ln * 0.86, 5.4), (ln * 0.70, 8.4), (ln * 0.52, 11.4), (ln * 0.34, 12.4), (ln * 0.16, 11.4)]
    lead = [(0, -4), (ln * 0.3, -5.4), (ln * 0.62, -4.6)]
    pts = list(lead)
    for i, (u, v) in enumerate(tips):
        pts.append((u, sg * -v * s))
        if i < len(tips) - 1:
            u2, v2 = tips[i + 1]
            pts.append(((u + u2) / 2 - ln * 0.03, sg * -((v + v2) / 2 - 3.2) * s))
    pts.append((0, 7 * s))
    m = p.poly(q(*pts))
    p.form(m, BACK, b, radius=5, cuts=SOFT)
    for u, v in tips[1:5]:
        p.lines(q((u * 0.72, sg * -v * 0.35 * s), (u - 1.4, sg * -(v - 1.4) * s)), BACK[2], R.erode(m))
    cov = p.blob(q((0, -4), (ln * 0.3, -5.2), (ln * 0.6, -4.2), (ln * 0.44, 1.4 * s), (ln * 0.2, 4 * s), (0, 5 * s))) & m
    p.put(cov & ~R.shift(cov, 0, -1) & R.erode(m), BACK[2])
    if not far:
        p.put(cov & ~R.shift(cov, 0, 1) & R.erode(m), BACK[6])
    return m


def _bird_head(p, h, eye, hot, gape, crest=0.0):
    """A flat black cap, a pale bib, a short wide beak for swallowing things whole."""
    m = p.blob(h((-9, 5), (-10, -2), (-6, -8.4), (1, -10), (7.4, -7.4), (9.6, -1.4), (7.4, 5), (1, 8.4), (-5, 8)))
    p.form(m, BACK, 0.06, cuts=SOFT)
    bib = p.blob(h((0, 2), (6, 0.6), (10, 1), (8, 6), (1, 9.4), (-6, 9), (-5, 5))) & m
    p.put(bib, LINEN[5])
    p.put(bib & ~R.shift(bib, 0, -1), LINEN[4])
    for (u, v), (u2, v2) in (((-4, -8), (-8 - crest, -12.4 - crest)), ((-1, -9), (-3.4 - crest * 0.6, -14 - crest)), ((-6, -5.6), (-11.6 - crest, -7.4 - crest))):      # it has slept badly
        t = p.taper(h((u, v))[0], h((u2, v2))[0], 1.4, 0.4)
        p.ring(t)
        p.put(t, BACK[4])
    # beak
    g = gape
    if g:
        lo = p.poly(h((6, 2), (12, 2.4 + 5 * g), (15.4, 2.6 + 7 * g), (7, 6 + 1.6 * g)))
        p.form(lo, GILT, -0.02, radius=2, cuts=SOFT)
        th = p.poly(h((6, 0), (15, -1 - 2 * g), (14, 2 + 5 * g), (7, 4 + g)))
        p.put(th, ROSE[3])
        p.put(th & ~R.erode(th), INK)
    up = p.poly(h((6, -4), (11, -4 - 2 * g), (17.4, 0.6 - 3 * g), (12, 1.8 - 2 * g), (6, 2.4)))
    p.form(up, GILT, 0.10, radius=2, cuts=SOFT)
    c = h((3.2, -2.6))[0]
    s = p.ell(c[0], c[1], 3.5, 3.4) & m
    p.put(s, INK)
    if eye == "x":
        p.cross(c[0], c[1], L_D)
    elif eye == "shut":
        p.lines(((c[0] - 2.4, c[1]), (c[0], c[1] + 1.4), (c[0] + 2.2, c[1])), LINEN[4], s)
    else:
        i = p.ell(c[0] + 0.3, c[1], 2.4, 2.4) & s
        p.put(i, L_W if hot >= 1 else L_C if hot > 0.3 else L_M)
        if hot >= 1:
            p.put(s & ~i, L_M)
        p.put(p.rect(math.floor(c[0]) + 1, math.floor(c[1]) - 1, math.floor(c[0]) + 1, math.floor(c[1])), INK)
        br = p.poly(h((-1, -7.4), (7.4, -4.6), (7.2, -3.2), (-1, -5.4))) & m
        p.put(br, BACK[2])


def _loot(p, o, kind, deg=0.0):
    """What it has taken: 0 a button, 1 a thimble, 2 a key, 3 a teaspoon."""
    q = local(o, deg)
    if kind == 0:
        m = p.ell(o[0], o[1], 4.4, 4.3)
        p.ring(m)
        p.put(m, BONE[4])
        p.put(m & p.ell(o[0] + 0.6, o[1] - 0.8, 3.6, 3.4), BONE[5])
        p.put(m & ~p.ell(o[0], o[1], 3.2, 3.2), BONE[3])
        for u, v in ((-1.2, -1.2), (1.2, 1.2), (-1.2, 1.2), (1.2, -1.2)):
            p.put(p.px(*[math.floor(k) for k in q((u, v))[0]]), INK)
    elif kind == 1:
        m = p.blob(q((-3.4, 4.4), (-2.8, -2), (-1.6, -4.4), (1.6, -4.4), (2.8, -2), (3.4, 4.4)))
        p.form(m, TIN, 0.12, radius=3, cuts=SOFT)
        p.lines(q((-3.4, 2.6), (3.4, 2.6)), TIN[2], m)
    elif kind == 2:
        a, b = q((-5, 0), (5, 0))
        m = p.ell(a[0] + 0.0, a[1], 2.9, 2.9) & ~p.ell(a[0], a[1], 1.2, 1.2) | p.cap(a, b, 0.8) & ~p.ell(a[0], a[1], 2.0, 2.0) | p.poly(q((2.6, 0), (5.4, 0), (5.4, 3.4), (4, 3.4), (4, 1.8), (2.6, 1.8)))
        p.ring(m)
        p.put(m, GILT[5])
        p.put(m & ~R.shift(m, 0, -1), GILT[3])
    else:
        _spoon(p, *q((-5, 1), (4.4, -1)))


def housemartlet(x=0.0, y=0.0, deg=0.0, wing=130.0, ln=36.0, fold=0.0, head=(0.0, 0.0), nod=0.0, eye="open", hot=0.0, gape=0.0, crest=0.0, feet="tuck", tail=0.0, carry=None, belly=0.0, floor=None, flat=False,
                 perch=False, loose=(), spill=(), tag="housemartlet", fx=None):
    """x, y: how far the middle of the bird is from BIRD; deg: its trunk, nose down; wing: where the near one points (90 = up), the far one a little before it;
    fold: shut wings; carry: what it holds in its feet (see _loot);
    spill: what it has let go of (kind, x, y, turn)."""
    p = E(104, 88)
    o = (BIRD[0] + x, BIRD[1] + y)
    q = local(o, deg)
    if fx:
        fx(p)
    if not perch:
        _wing(p, q((3, -7))[0], wing - 22 - deg, ln * 0.94, fold, True)
    # the tail: a fork, one side of it mended with a teaspoon
    tl = p.poly(q((-10, -4), (-22, -3 + tail), (-33, -8 + tail * 1.6), (-26, -0.6 + tail), (-31, 5 + tail * 0.6), (-20, 3.6 + tail * 0.4), (-9, 5)))
    p.form(tl, BACK, -0.08, radius=3, cuts=SOFT)
    _spoon(p, *q((-13, 2), (-27, 9 + tail)))
    # string and straw that never made it into a nest
    for pts, rm, k in (((( -8, 7), (-14, 12), (-12, 17)), LINEN, 5), (((-4, 9), (-6, 15), (-11, 19)), STRAW, 5), (((-14, -6), (-20, -10), (-19, -14)), STRAW, 4)):
        a = q(*pts)
        t = p.line(a[0], a[1]) | p.line(a[1], a[2])
        p.under(R.dilate(t) & ~t, INK)
        p.put(t, rm[k])
    # feet
    for i, u in enumerate((-3, 3)):
        a = q((u, 9))[0]
        if feet == "tuck":
            b = q((u - 3, 14))[0]
        elif feet == "stand":
            b = (a[0] + (1 if i else -1), (floor or 78) - 1)
        else:                                                    # held out: grabbing
            b = q((u + 6, 19 - i * 2))[0]
        l = p.cap(a, b, 1.0)
        p.ring(l)
        p.put(l, GILT[3 if i == 0 else 4])
        dn = 40 if feet == "grab" else 0
        for an in (-dn, -dn - 35, 180 - dn) if feet != "tuck" else (200, 235):
            e = pol(b, an, 4.2)
            t = p.line(b, e)
            p.under(R.dilate(t) & ~t, INK)
            p.put(t, GILT[4])
    if carry is not None:
        c = q((9, 23))[0] if feet == "grab" else q((-1, 18))[0]
        _loot(p, c, carry, deg)
    # trunk: dark over pale, stout
    w = belly
    b = p.blob(q((15, -3), (12, -9), (3, -12), (-7, -10), (-14, -5), (-17, 0), (-12, 6 + w * 0.4), (-3, 11 + w), (7, 10 + w), (14, 5)))
    p.form(b, BACK, 0.02, radius=8, cuts=SOFT)
    bl = p.blob(q((16, 1), (10, 0), (0, 3), (-10, 3.4), (-15, 4), (-11, 8 + w), (-3, 12 + w), (8, 11 + w), (15, 6))) & b
    p.form(bl, LINEN, 0.16, radius=6, outline=False, cuts=(0.18, 0.40, 0.64, 0.97))
    p.put(R.dilate(bl) & b & ~bl & ~R.shift(bl, 0, 1), BACK[2])
    pt = p.poly(q((-5, 5), (2, 4), (3, 10), (-4, 11))) & bl      # ticking, stitched over a bald place
    p.put(pt, LINEN[4])
    for u in (-3, 0):
        p.lines(q((u, 4), (u + 0.4, 11)), TICK[4], pt)
    p.put(pt & ~R.erode(pt), TICK[3])
    h = local(q((13 + head[0], -8 + head[1]))[0], deg * 0.5 + nod)
    _bird_head(p, h, eye, hot, gape, crest)
    if perch:                                                    # wing laid along the body
        m = p.blob(q((9, -7), (2, -10), (-9, -7), (-20, 1), (-26, 7), (-15, 7), (-4, 5), (6, 2)))
        p.form(m, BACK, 0.08, radius=4, cuts=SOFT)
        for u in (0, -6, -12):
            p.lines(q((u, 0), (u - 9, 4.6)), BACK[2], R.erode(m))
    else:
        _wing(p, q((-1, -6))[0], wing - deg, ln, fold)
    for u, v, d in loose:
        f = p.blob(local((BIRD[0] + u, BIRD[1] + v), d)((-5, 0), (0, -1.8), (5, 0), (0, 1.4)))
        p.form(f, BACK, 0.10, radius=1, cuts=SOFT)
    for kind, u, v, d in spill:
        _loot(p, (u, v), kind, d)
    return p.done(floor is not None, tag)


def housemartlet_frames():
    B = keyed(housemartlet)
    s4 = BEAT
    # asleep on a beam, head sunk, one foot on a button
    rest = [B(y=1 + (0, 0, 1, 1)[f] * 0.5, perch=True, feet="stand", floor=66, eye="shut", head=(-3, 4 + s4[f] * 0.5), nod=12, belly=2 + s4[f] * 0.5, tail=4, tag="housemartlet.rest") for f in range(4)]
    idle = [B(y=(1, 0, -1, 0)[f], deg=-6, wing=(112, 158, 208, 150)[f], crest=(0, 1, 1, 0)[f], tail=(-1, 0, 2, 1)[f]) for f in range(4)]
    # a: stoops: up on its tail with both wings high, then shut like a knife
    aw = [B(y=-1, deg=-14, wing=128, hot=0.4, crest=1), B(y=-3, deg=-26, wing=118, hot=0.6, crest=2, feet="grab"), B(y=-5, deg=-38, wing=108, hot=1.0, crest=3, feet="grab", gape=0.4)]
    a = [B(x=2, y=4, deg=56, wing=166, fold=0.8, hot=1.0, gape=0.7, tail=-2, fx=lambda p: _streaks(p, 6, 70, ((30, 14), (38, 20), (47, 12)), LINEN[4])),
         B(x=2, y=6, deg=20, wing=150, hot=0.6, feet="grab", belly=1, gape=0.4, crest=2), B(y=3, deg=4, wing=172, crest=1)]
    # b: a bill full of other people's things, tossed back, spat out
    bw = [B(deg=-8, wing=140, head=(-1, -1), nod=-8, hot=0.4, belly=1), B(deg=-14, wing=150, head=(-3, -2), nod=-24, hot=0.6, belly=3, gape=0.3), B(deg=-20, wing=158, head=(-5, -3), nod=-40, hot=1.0, belly=5, gape=0.7, crest=2)]
    b = [B(x=2, deg=10, wing=118, head=(4, 1), nod=8, hot=1.0, gape=1.0, crest=3), B(x=1, deg=6, wing=140, head=(3, 1), nod=4, hot=0.6, gape=0.8, crest=2), B(deg=0, wing=168, gape=0.2)]
    # c: hugs its bundle, then sinks onto it and settles, fluffed up
    cw = [B(feet="grab", carry=0, wing=150, nod=10, hot=0.4), B(feet="grab", carry=3, wing=120, nod=18, hot=0.6, y=-1, crest=1), B(feet="grab", carry=2, wing=96, nod=26, hot=1.0, y=-3, crest=2, belly=2)]
    c = [B(y=1 + (0, 1, 1, 0)[f], perch=True, feet="tuck", eye=("open", "shut", "shut", "open")[f], hot=0.6, head=(-2, 1 + (0, 1, 1, 0)[f]), nod=6, belly=4 + s4[f] * 0.5, crest=2, tail=-3) for f in range(4)]
    # struck down: sat on the floor among its own feathers, wings anyhow
    tired = [B(y=2 + s4[f] * 0.4, deg=-14, wing=200 - s4[f] * 2, eye="shut", nod=22, head=(1, 4 + s4[f] * 0.5), gape=0.5 if f in (1, 2) else 0.2, crest=3, belly=2, floor=66, feet="tuck", tail=5,
               loose=((-28, 14, 10), (32, 14, -14))) for f in range(4)]
    hurt = [B(deg=-24, wing=150, eye="x", gape=0.9, crest=4, loose=((-24, -18, 40), (4, -26, -30))), B(deg=-12, wing=168, eye="x", gape=0.5, crest=3, loose=((-28, -8, 60), (2, -20, -10)))]

    # everything it ever took falls out of it; it comes down among it, draws the button nearer, and puts its head under its wing
    sits = dict(perch=True, feet="stand", floor=66, tail=4)
    all_ = ((3, 80, 62, 8), (2, 88, 61, 0), (1, 22, 61, 90), (3, 16, 63, -6))
    death = told(B, B(deg=-34, wing=140, eye="x", gape=1.0, crest=5, loose=((-26, -20, 40), (6, -30, -30), (28, -14, 10)), spill=((0, 58, 72, 0),)), 0.5,
                 B(y=-2, deg=-8, wing=128, eye="x", gape=0.8, crest=4, loose=((-28, -8, 70), (12, -30, 0), (32, -4, 40)), spill=((3, 62, 76, 40), (1, 40, 78, 30), (0, 74, 61, 0))),
                 B(y=0, deg=8, wing=104, eye="open", gape=0.5, crest=3, feet="grab", loose=((-30, 6, 10), (20, -18, 50)), spill=((2, 66, 74, 60), (3, 30, 73, 120), (1, 24, 61, 60), (0, 77, 61, 0), (3, 80, 62, 8))),
                 B(y=1, deg=-4, wing=96, eye="shut", gape=0.2, crest=2, floor=66, feet="stand", belly=2, loose=((-32, 14, 10), (26, -4, 20)), spill=(*all_, (0, 78, 61, 0))),
                 B(y=3, deg=2, eye="shut", belly=5, crest=3, loose=((30, 8, -10),), spill=(*all_, (0, 78, 61, 0)), **sits), B(y=1, eye="open", head=(3, 6), nod=26, belly=2, crest=1, spill=(*all_, (0, 76, 61, 0)), **sits), B(y=1, eye="open", head=(1, 7), nod=30, belly=2, crest=1, spill=(*all_, (0, 70, 61, 0)), **sits),
                 B(y=2, eye="shut", head=(-6, 4), nod=20, belly=3, spill=(*all_, (0, 69, 61, 0)), **sits), B(y=2, eye="shut", head=(-15, 7), nod=70, belly=4, spill=(*all_, (0, 69, 61, 0)), **sits), B(y=3, eye="shut", head=(-16, 8), nod=78, belly=4, spill=(*all_, (0, 69, 61, 0)), **sits), B(y=3, eye="shut", head=(-16, 8), nod=78, belly=4, spill=(*all_, (0, 69, 61, 0)), **sits))
    return enliven(B, [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired), ("hurt", hurt), ("death", death)],
                   50, dict(wing=98.0, ln=26.0, deg=-18.0, head=(-5.0, 0.0), nod=8.0, crest=2.0),
                   # something under its wing tickles, and it has a word with it
                   (dict(wing=158.0, head=(-2.0, 2.0), nod=24.0), dict(wing=204.0, head=(-5.0, 6.0), nod=52.0, eye="shut", y=0.0), dict(wing=150.0, head=(-4.0, 5.0), nod=44.0, gape=0.3), dict(wing=120.0, crest=3.0, nod=-8.0, loose=((-16.0, 16.0, 20.0),))),
                   wake=({}, dict(eye="open"), dict(perch=True, feet="stand", floor=66, y=-1.0, eye="open", crest=3.0, belly=4.0), dict(wing=100.0, hot=0.4, crest=4.0, gape=0.5), dict(wing=150.0, crest=2.0)))


def housemartlet_loot_fx():
    """What it spits: a button, a thimble, a key and a button again, spinning."""
    out = []
    for f, (k, d) in enumerate(((0, 0), (1, 100), (2, 210), (3, 300))):
        p = E(16, 16)
        _loot(p, (8, 8), k, d)
        out.append(p.done(False, "housemartlet_loot"))
    return [("fly", out)]


def housemartlet_nest_fx():
    """The bundle it drops: straw, string and everybody's buttons. Struck three times it comes apart."""
    def nest(f=0, dx=0.0, sq=0.0, hurt=0, warm_=False):
        p = E(48, 32)
        fl = 31.0
        q = local((24 + dx, fl), 0, 1 + sq, 1 - sq)
        for pts in (((-15, -9), (-20, -13)), ((14, -10), (20, -12)), ((-8, -13), (-12, -19)), ((9, -13), (12, -19)), ((-15, -4), (-20, -4)), ((15, -4), (20, -5))):
            a, b = q(*pts)
            t = p.line(a, (b[0], b[1] + (f % 2)))
            p.under(R.dilate(t) & ~t, INK)
            p.put(t, STRAW[5])
        m = p.blob(q((-18, -9), (-16, -13), (-8, -12), (0, -11), (8, -12), (16, -13), (18, -9), (15, -2), (8, 0), (-8, 0), (-15, -2)))
        p.form(m, STRAW, -0.04, radius=8, cuts=SOFT)
        for a, b, c in (((-15, -8), (-4, -5), (8, -8)), ((-12, -3), (0, -6), (14, -5)), ((-8, -10), (4, -4), (13, -9)), ((-14, -6), (-7, -1), (2, -2))):
            p.lines(q(a, b, c), STRAW[2], R.erode(m))
        p.lines(q((-10, -7), (-1, -4), (10, -6), (14, -8)), TICK[4], R.erode(m))
        hollow = p.blob(q((-13, -12), (0, -9.4), (13, -12), (8, -14), (0, -13.4), (-8, -14)))
        p.put(hollow & m, STRAW[1])
        for (u, v), k, d in (((-7, -14), 0, 0), ((6, -15.6), 3, -40), ((1, -14.6), 1, 8))[:3 - hurt]:
            _loot(p, q((u, v))[0], k, d)
        fr = p.blob(q((-18, -9), (-15, -11.4), (-8, -9.8), (0, -8.4), (8, -9.8), (15, -11.4), (18, -9), (15, -2), (8, 0), (-8, 0), (-15, -2))) & m
        rim = fr & ~R.shift(fr, 0, 1)
        p.put(rim, STRAW[6])
        _loot(p, q((-9, -5))[0], 0, 0)
        if warm_:                                                # it does somebody good to sit there
            for u, v in ((-12, -19 - f), (3, -23 - f), (13, -18 - f)):
                c = q((u, v))[0]
                p.under(p.rect(c[0] - 1, c[1], c[0] + 1, c[1]) | p.rect(c[0], c[1] - 1, c[0], c[1] + 1), L_C)
        return p.done(True, "housemartlet_nest")

    fall = []
    p = E(48, 32)
    for i, (x, y, d) in enumerate(((10, 23, 20), (24, 14, 80), (38, 24, -30), (17, 18, 140), (32, 16, 10))):
        a, b = local((x, y), d)((-5, 0), (5, 0))
        t = p.line(a, b)
        p.under(R.dilate(t) & ~t, INK)
        p.put(t, STRAW[5])
    _loot(p, (20, 24), 0)
    _loot(p, (30, 24), 3, -20)
    _loot(p, (26, 8), 1, 20)
    fall.append(p.done(True, "housemartlet_nest"))
    p = E(48, 32)
    m = p.blob([(6, 30), (9, 28), (18, 27), (26, 28), (36, 27), (42, 31)])
    p.form(m, STRAW, -0.04, radius=3, cuts=SOFT)
    for a, b in (((8, 30), (18, 28)), ((26, 29), (38, 28.6))):
        p.lines((a, b), STRAW[2], m)
    _loot(p, (14, 26), 0)
    _loot(p, (33, 27), 3, 0)
    fall.append(p.done(True, "housemartlet_nest"))
    p = E(48, 32)
    for x0, x1 in ((7, 15), (19, 28), (33, 41)):
        t = p.line((x0, 30), (x1, 29))
        p.under(R.dilate(t) & ~t, INK)
        p.put(t, STRAW[4])
    _loot(p, (24, 27), 0)
    fall.append(p.done(True, "housemartlet_nest"))
    return [("stand", [nest(f) for f in range(2)]), ("mend", [nest(f, warm_=True, sq=0.03 * f) for f in range(2)]), ("hit", [nest(1, -2, 0.08, 1), nest(0, 1, 0.03, 1)]), ("break", fall)]


# --- Half-Past (96x88, box 36x40, hung by its rod) ------------------------------------------------
ROD = (48.0, 8.0)            # where its rod holds it, in every row but the last frames of the death
DIAL = 25.0                  # from there to the middle of its face


def _hands(p, c, deg, a, b, col=INK, ln=(11.4, 10.2)):
    """The hour hand and the minute hand, which are its moustache: a, b = how far they hang (0 = level, 90 = straight down)."""
    for sg, an, l in ((-1, a, ln[0]), (1, b, ln[1])):
        q = local(c, deg + sg * an)
        m = p.blob(q((0, -1.0), (sg * l * 0.3, -2.2), (sg * l * 0.6, -2.8), (sg * l, 0.4), (sg * l * 0.62, 2.4), (sg * l * 0.3, 1.6), (0, 1.0)))
        p.put(m, col)
        p.put(m & R.erode(m) & ~R.shift(m, 0, 2), TICK[4])


def _numerals(p, c, deg, r, col):
    for k in range(12):
        a, b = pol(c, 90 - k * 30 - deg, r), pol(c, 90 - k * 30 - deg, r - (2.6 if k % 3 == 0 else 1.2))
        p.put(p.line(a, b) if k % 3 else p.cap(a, b, 0.55), col)


def halfpast(deg=0.0, s=1.0, sq=0.0, hand=(24.0, 24.0), eye="open", hot=0.0, brow=0.0, look=(0.6, 0.0), mouth=0.0, arms=((-20.0, 34.0), (20.0, 34.0)), ring=ROD, rod=True, crack=0, speed=0, bezel=0.0, tag="halfpast", fx=None):
    """Everything hangs from `ring` and turns about it. hand: how far its moustache droops; arms: its two weights, in its own
    space; bezel: the lid of its glass, sprung open."""
    p = E(96, 88)
    q = local(ring, deg, 1 + sq, 1 - sq)
    if fx:
        fx(p)
    c = q((0, DIAL + 1))[0]
    # the far weight on its chain, and the tail of the pendulum
    def weight(o, far):
        a = q((13 if far else -13, DIAL + 8))[0]
        b = q(o)[0]
        d = math.hypot(b[0] - a[0], b[1] - a[1]) or 1.0
        l = p.line(a, b)
        p.under(R.dilate(l) & ~l, INK)
        p.put(l, GILT[3 if far else 4])
        X, Y = R.grid(p.w, p.h)
        t = ((X - a[0]) * (b[0] - a[0]) + (Y - a[1]) * (b[1] - a[1])) / d
        p.put(l & ((t.astype(int) % 3) == 0), GILT[2])
        an = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) - 90
        w = local(b, an)
        m = p.blob(w((-2.2, 0), (2.2, 0), (3.8, 3), (3.8, 9), (2.2, 11.4), (-2.2, 11.4), (-3.8, 9), (-3.8, 3)))
        p.form(m, TIN, -0.14 if far else 0.10, radius=3, cuts=SOFT)
        p.lines(w((-3.6, 3.4), (3.6, 3.4)), GILT[4], m)

    weight(arms[1], True)
    tip = p.blob(q((-4, DIAL + 17), (4, DIAL + 17), (3, DIAL + 22), (4.6, DIAL + 25), (0, DIAL + 31), (-4.6, DIAL + 25), (-3, DIAL + 22)))
    p.form(tip, GILT, 0.02, radius=3, cuts=SOFT)
    # case: a walnut hood with two little shoulders, a gilt rim, the dial
    hd = p.blob(q((-7, 5), (0, 2.6), (7, 5), (9, 9), (15, 12), (19, 19), (20.4, 27), (18, 36), (11, 43), (0, 45.6), (-11, 43), (-18, 36), (-20.4, 27), (-19, 19), (-15, 12), (-9, 9)))
    p.form(hd, WALNUT, 0.04, radius=5, cuts=SOFT)
    if rod:
        _cap = p.poly(q((-3.4, 2), (3.4, 2), (4.6, 6.6), (-4.6, 6.6)))
        p.form(_cap, GILT, 0.05, radius=2, cuts=SOFT)
    rr = p.ell(ring[0], ring[1], 3.6, 3.5) & ~p.ell(ring[0], ring[1], 1.5, 1.4)
    if not rod:
        rr &= ~p.poly(local(ring, deg)((-2, -6), (2, -6), (1, 0), (-1, 0)))
    p.ring(rr)
    p.put(rr, GILT[4])
    p.put(rr & ~R.shift(rr, 0, 1), GILT[6])
    gr = p.ell(c[0], c[1], 17.0 * (1 + sq), 16.6 * (1 - sq))
    p.ring(gr, GILT[1])
    p.put(gr, GILT[3])
    p.put(gr & p.ell(c[0] + 1.2, c[1] - 1.4, 16.4, 16.0), GILT[4])
    p.put(gr & ~R.shift(gr, 0, 1) & p.rect(0, 0, 95, int(c[1])), GILT[6])
    f = p.ell(c[0], c[1], 14.4 * (1 + sq), 14.0 * (1 - sq))
    p.ring(f, GILT[1])
    p.put(f, BONE[4])
    p.put(f & p.ell(c[0] + 1.6, c[1] - 1.8, 13.4 * (1 + sq), 12.6 * (1 - sq)), BONE[5])
    _numerals(p, c, deg, 13.0, BONE[2])
    h = local(c, deg, 1 + sq, 1 - sq)
    # rosy cheeks, painted by somebody who meant well
    for u in (-8.6, 9.4):
        k = h((u, 2.4))[0]
        p.put(p.ell(k[0], k[1], 2.4, 1.7) & f, ROSE[6])
    # winding holes for eyes
    for i, u in enumerate((-5.0, 5.6)):
        k = h((u, -3.6))[0]
        so = p.ell(k[0], k[1], 3.7, 3.9)
        p.put(so, INK)
        if eye == "x":
            p.cross(k[0], k[1], L_D)
        elif eye == "shut":
            p.lines(((k[0] - 2.4, k[1] + 1), (k[0], k[1] + 2), (k[0] + 2.4, k[1] + 1)), GILT[4], so)
        else:
            pu = p.rect(math.floor(k[0] - 1 + look[0]), math.floor(k[1] - 1.5 + look[1]), math.floor(k[0] + look[0]), math.floor(k[1] + 0.5 + look[1])) & so
            if hot >= 1:
                p.put(R.dilate(pu) & so, L_M)
            p.put(pu, L_W if hot >= 1 else L_C if hot > 0.3 else L_M)
        sg = 1 if i else -1
        bz = brow
        br = p.blob(h((u - 4.2, -8.4 - sg * bz * -1.4), (u, -10), (u + 4.2, -8.4 + sg * bz * -1.4), (u + 3.8, -6.6 + sg * bz * -1.4), (u, -8), (u - 3.8, -6.6 + sg * bz * 1.4)))
        p.put(br & gr, WALNUT[2])
    if mouth:
        k = h((0.4, 8.0))[0]
        mo = p.ell(k[0], k[1], 2.4 + 2.2 * mouth, 1.4 + 2.6 * mouth) & f
        p.put(mo, INK)
        p.put(mo & p.ell(k[0], k[1] + 2.4 * mouth, 2.4 * mouth + 0.6, 1.2 * mouth), ROSE[4])
    k = h((0.3, 3.0))[0]
    _hands(p, k, deg, *hand)
    n = p.ell(k[0], k[1] - 0.6, 2.4, 2.3)
    p.ring(n, GILT[1])
    p.put(n, GILT[5])
    p.put(n & ~R.shift(n, 0, -1), GILT[3])
    if crack:
        for pts in (((4, -14), (6, -8), (3, -5), (8, 1)), ((-14, 3), (-9, 5), (-7, 10)))[:crack]:
            p.lines(h(*pts), BONE[1], f)
    if bezel:                                                    # the glass stands open
        g = p.ell(c[0] + 21 * bezel, c[1] + 2, max(3.0, 14 * (1 - bezel)), 16)
        gi = p.ell(c[0] + 21 * bezel, c[1] + 2, max(1.4, 14 * (1 - bezel) - 2), 13.6)
        m = g & ~gi & p.rect(2, 2, 93, 85)
        p.ring(m, GILT[1])
        p.put(m, GILT[5])
    weight(arms[0], False)
    if speed:
        for (u, v), l in (((21, 14), 9), ((23, 25), 14), ((20, 37), 9)):
            k = q((-u * speed, v))[0]
            x0, x1 = sorted((k[0], k[0] - l * speed))
            p.under(p.rect(max(2, x0), k[1], min(93, x1), k[1]), LINEN[4])
    return p.done(False, tag)


def _toll(p, k):
    """A stroke of sound leaving it: arcs either side, thinner as they go."""
    X, Y = R.grid(p.w, p.h)
    d = K.np.hypot(X - 48, (Y - 34) * 1.05)
    for r, w in ((27 + k * 5, 2.4 - k * 0.7), (34 + k * 3, 1.4 - k * 0.4)):
        m = (abs(d - r) < w) & (abs(Y - 34) < 17 - k * 3) & p.rect(2, 2, p.w - 3, p.h - 3)
        p.under(m, GILT[5] if r < 34 else GILT[4])


def halfpast_frames():
    B = keyed(halfpast)
    s4 = BEAT
    sw = (0, 1, 0, -1)
    low = ((-15, 41), (15, 40))
    rest = [B(hand=(58 + s4[f], 58 + s4[f]), eye="shut", arms=low, brow=-0.6, mouth=0.3 if f in (1, 2) else 0, deg=sw[f] * 0.8, tag="halfpast.rest") for f in range(4)]
    idle = [B(deg=sw[f] * 3, hand=(24 + sw[f] * 5, 24 - sw[f] * 5), arms=((-20, 36 + sw[f]), (20, 36 - sw[f])), look=((0.4, 1.2, 0.4, -0.6)[f], 0), brow=0.3) for f in range(4)]
    # a: it draws both weights up to strike the half
    aw = [B(hand=(4, 4), arms=((-23, 24), (23, 23)), brow=0.8, hot=0.4), B(hand=(-14, -14), arms=((-26, 15), (26, 14)), brow=1.2, hot=0.6, sq=-0.03, mouth=0.3), B(hand=(-34, -34), arms=((-25, 8), (25, 7)), brow=1.7, hot=1.0, sq=-0.06, mouth=0.5)]
    a = [B(hand=(-40, -40), arms=((-17, 30), (17, 30)), brow=1.7, hot=1.0, sq=0.07, mouth=1.2, fx=lambda p: _toll(p, 0)), B(hand=(-20, -20), arms=((-22, 32), (22, 32)), brow=1.2, hot=0.6, sq=0.03, mouth=0.9, fx=lambda p: _toll(p, 1)),
         B(hand=(4, 4), arms=((-21, 36), (21, 35)), brow=0.6, mouth=0.3)]
    # b: twirls its moustache back like a bow and lets a hand fly
    bw = [B(deg=5, hand=(0, 40), arms=((-22, 32), (21, 30)), brow=0.7, hot=0.4), B(deg=10, hand=(-20, 80), arms=((-24, 26), (22, 24)), brow=1.1, hot=0.6, look=(1.2, 0)), B(deg=15, hand=(-40, 130), arms=((-25, 18), (24, 16)), brow=1.7, hot=1.0, look=(1.4, 0), mouth=0.3)]
    b = [B(deg=-11, hand=(20, -14), arms=((-14, 40), (24, 26)), brow=1.7, hot=1.0, look=(1.4, 0), mouth=1.0), B(deg=-7, hand=(24, 0), arms=((-17, 39), (23, 30)), brow=1.2, hot=0.6, look=(1.2, 0), mouth=0.7), B(deg=-2, hand=(24, 14), arms=((-19, 37), (21, 34)), brow=0.6)]
    # c: leans on the wall it starts from; then wall to wall: out, through the middle, up the other side, and still for a moment
    cw = [B(deg=9, hand=(10, 30), arms=((-24, 32), (17, 38)), brow=0.8, hot=0.4), B(deg=17, hand=(0, 34), arms=((-25, 29), (14, 40)), brow=1.2, hot=0.6, look=(1.2, 0)), B(deg=23, hand=(-14, 40), arms=((-26, 26), (11, 41)), brow=1.8, hot=1.0, look=(1.4, 0), sq=-0.03)]
    c = [B(deg=6, hand=(-20, 44), arms=((-24, 27), (9, 43)), brow=1.6, hot=1.0, look=(1.4, 0), speed=1, mouth=0.4), B(deg=-3, hand=(-26, 48), arms=((-25, 24), (7, 43)), brow=1.6, hot=1.0, look=(1.4, 0), speed=1, sq=0.04, mouth=0.6),
         B(deg=-15, hand=(-10, 40), arms=((-23, 28), (9, 42)), brow=1.2, hot=0.6, look=(1.2, 0), speed=1), B(deg=-22, hand=(24, 24), arms=((-19, 36), (19, 34)), brow=-0.4, look=(0.8, 0))]
    # stopped: the glass stands open and it can't think what time it is
    tired = [B(deg=sw[f] * 1.6, hand=(66 + s4[f] * 2, 76 - s4[f] * 2), arms=low, eye="shut", brow=-1.2, mouth=0.4 if f in (1, 2) else 0.2, bezel=0.88 + 0.03 * s4[f], sq=0.02) for f in range(4)]
    hurt = [B(deg=14, hand=(-50, 70), arms=((-26, 20), (24, 24)), eye="x", brow=-1, mouth=0.8, crack=1), B(deg=7, hand=(-10, 60), arms=((-23, 30), (22, 31)), eye="x", brow=-1, mouth=0.5, crack=1)]

    # it swings out, less every time, and its hands creep down to half past for good; then there is nothing that holds it
    def lying(deg, c, near, far, **k):
        """On the floor (y 57 here), its face at c, its weights where they fell."""
        a = math.radians(deg)
        ring = (c[0] + 26 * math.sin(a), c[1] - 26 * math.cos(a))
        own = lambda w: ((w[0] - ring[0]) * math.cos(a) + (w[1] - ring[1]) * math.sin(a), -(w[0] - ring[0]) * math.sin(a) + (w[1] - ring[1]) * math.cos(a))  # noqa: E731
        return B(**{**dict(deg=deg, ring=ring, rod=False, arms=(own(near), own(far)), hand=(90, 90), eye="shut", brow=-1, crack=2), **k})
    death = told(B, B(deg=-14, hand=(-70, 60), arms=((-26, 14), (25, 18)), eye="x", brow=-1.2, mouth=1.1, crack=1), B(deg=11, hand=(-20, 66), arms=((-25, 30), (17, 38)), eye="x", brow=-1, mouth=0.6, crack=1), B(deg=-7, hand=(24, 74), arms=((-16, 41), (22, 36)), brow=-1, look=(0.2, 0.6), mouth=0.3, crack=1),
                 B(deg=4, hand=(56, 82), arms=((-18, 40), (15, 41)), brow=-1, look=(0.2, 1), crack=1), B(deg=-1.6, hand=(80, 88), arms=((-15, 42), (16, 41)), brow=-1, eye="shut", crack=1), B(hand=(90, 90), arms=((-15, 42), (15, 42)), brow=-1, eye="shut", crack=1),
                 B(deg=12, ring=(50, 9), rod=False, hand=(90, 90), arms=((-25, 16), (22, 14)), brow=-1, mouth=0.4, crack=1),
                 lying(52, (47, 37), (26, 46), (70, 40), sq=0.05, mouth=0.5), lying(84, (45, 36), (18, 46), (76, 45), bezel=0.5), lying(68, (45, 36.6), (15, 53), (78, 53), bezel=0.9), lying(74, (45, 36.6), (15, 53), (78, 53), bezel=0.86), lying(72, (45, 36.6), (15, 53), (78, 53), bezel=0.88), lying(72, (45, 36.6), (15, 53), (78, 53), bezel=0.88))
    return enliven(B, [("rest", rest), ("idle", idle), ("a_windup", aw), ("a", a), ("b_windup", bw), ("b", b), ("c_windup", cw), ("c", c), ("tired", tired), ("hurt", hurt), ("death", death)],
                   48, dict(arms=((-14.0, 38.0), (14.0, 38.0)), look=(-0.6, 0.0), hand=(34.0, 34.0)),
                   # it sets its moustache to rights, the one side and then the other, and is a minute late with both
                   (dict(arms=((-15.0, 28.0), (20.0, 36.0)), hand=(-6.0, 24.0), look=(-1.0, 0.4)), dict(arms=((-20.0, 34.0), (16.0, 29.0)), hand=(-20.0, -4.0), look=(1.2, 0.4)), dict(hand=(-20.0, -20.0), brow=-0.4, sq=-0.03, eye="shut"), dict(hand=(36.0, 36.0), sq=0.02, look=(0.0, 1.0))),
                   wake=({}, dict(eye="open", look=(0.0, 1.0)), dict(eye="open", look=(1.2, 0.0), mouth=0.5), dict(hot=0.4, hand=(-20.0, -20.0), sq=-0.04, mouth=0.4), {}))


def halfpast_hand_fx():
    """The minute hand, let go: end over end, its point lit by what it was wound with."""
    out = []
    for f in range(4):
        p = E(24, 24)
        q = local((12, 12), f * 90 + 20)
        m = p.blob(q((-8.6, -1), (1, -1.6), (4.6, -3.2), (9.6, 0), (4.6, 2.6), (1, 1.2), (-8.6, 1)))
        p.ring(m)
        p.put(m, TICK[3])
        p.put(m & ~R.shift(m, 0, 1), TICK[6])
        e = p.ell(*q((-7.6, 0))[0], 2.4, 2.4) & ~p.ell(*q((-7.6, 0))[0], 0.9, 0.9)
        p.ring(e)
        p.put(e, GILT[5])
        c = q((8.6, 0))[0]
        p.put(p.ell(c[0], c[1], 1.2, 1.2), L_C)
        out.append(p.done(False, "halfpast_hand"))
    return [("fly", out)]


ENEMIES = {
    "tallboy": rows(tallboy_frames),
    "bellpull": rows(bellpull_frames),
    "wingchair": rows(wingchair_frames),
    "housemartlet": rows(housemartlet_frames),
    "halfpast": rows(halfpast_frames),
}
ENEMY_FX = {
    "tallboy_sock": rows(tallboy_sock_fx),
    "tallboy_wave": rows(tallboy_wave_fx),
    "tallboy_heap": rows(tallboy_heap_fx),
    "bellpull_dust": rows(bellpull_dust_fx),
    "wingchair_wave": rows(wingchair_wave_fx),
    "housemartlet_loot": rows(housemartlet_loot_fx),
    "housemartlet_nest": rows(housemartlet_nest_fx),
    "halfpast_hand": rows(halfpast_hand_fx),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
