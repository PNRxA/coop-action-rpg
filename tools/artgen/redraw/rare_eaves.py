"""The rare foes of the Eaves (docs/MINIBOSSES.md): the Silverfish (half insect, half cutlery, always with somebody's page),
the Button Jar (it counts them when nobody looks) and the Dinner Gong (it calls, and they come).

Facing right, standing on the last row but one. Painter and ramps: redraw/mini_eaves_kit.py.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .foe_kit import between, keyed, mirrored, told
from .mini_eaves_kit import (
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
)

SOFT = (0.20, 0.42, 0.68, 0.97)


def w8(f, d=0.0, a=1.0):
    return K.wave(f, 8, d, a)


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


def silverfish(x=16.0, y=0.0, bend=0.0, phase=0.0, legs=1.0, eye="open", head=(0.0, 0.0), tail=0.0, page=True, squash=0.0, feel=0.0, puff=(), long=1.0, tag="silverfish"):
    """bend: the wave that goes down its back; phase, legs: how far on and how wide its feet go; feel: feelers up;
    long: how much of its length is seen, when it turns."""
    p = E(48, 32)
    fl = 31.0
    x += 6

    def back(t):                                               # t: 0 head .. 1 tail; the middle line of its body
        return (x + 8.4 - 9.75 * (1 - long) - 19.5 * t * long, fl - 6.4 + y + bend * K.sin(2 * math.pi * (t * 0.9 + phase)) + tail * t * t * -3)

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
    """How it moves: as one line that is being written. It stops in the middle of a word, listens, and writes on."""
    B = keyed(silverfish)
    idle = [B(x=14, bend=0.5 + 0.2 * w8(f), phase=0.03 * w8(f, 0.2), legs=0.3, head=(0, 0.5 - 0.5 * w8(f, 0.25)), feel=0.6 * w8(f, 0.1), tail=0.5 - 0.5 * w8(f), eye="shut" if f == 6 else "open") for f in range(8)]
    # it reads what it has in its mouth, gets to the end of the line, and takes another bite
    look = [B(x=14, bend=0.4, legs=0.3, head=(-0.6, 0.6), feel=-1), B(x=14, bend=0.3, legs=0.3, head=(-1.4, 1.4), feel=-2), B(x=14, bend=0.3, legs=0.3, head=(-1.4, 1.4), feel=-2, eye="shut"), B(x=14, bend=0.5, legs=0.3, head=(-1, -1.6), feel=1, tail=1), B(x=14, bend=0.6, legs=0.3, head=(0.6, -2.4), feel=3, tail=2, eye="wide"),
            B(x=14, bend=0.6, legs=0.3, head=(0.4, -2.0), feel=2, tail=2), B(x=14, bend=0.4, legs=0.3, head=(0.8, 0.6), feel=0, eye="shut"), B(x=14, bend=0.5, legs=0.3, head=(0.2, -0.4), feel=0.5, eye="shut"), B(x=14, bend=0.5, legs=0.3, head=(0, 0.2))]
    walk = [B(x=14, bend=1.0, phase=-f / 8, legs=1.0, tail=0.6 + 0.6 * w8(f), feel=0.8 * w8(f, 0.3)) for f in range(8)]
    run = [B(x=14, bend=1.7, phase=-f / 8, legs=1.5, tail=1 + w8(f), feel=-1.4, puff=((5, 29),) if f % 4 == 0 else ((3, 27),) if f % 4 == 1 else ()) for f in range(8)]
    turn = [mirrored(B(x=15, long=0.72, bend=1.2, phase=0.1, legs=0.8, head=(0.6, 0)), 23), mirrored(B(x=16, long=0.34, bend=1.6, phase=0.3, legs=1.2, head=(-0.6, -1), feel=2, tail=2), 23), B(x=16, long=0.34, bend=1.6, phase=0.6, legs=1.2, head=(-0.6, -1), feel=2, tail=2), B(x=15, long=0.74, bend=1.0, phase=0.8, legs=0.8, feel=1)]
    startle = [B(x=12, bend=0.2, legs=0.2, eye="wide", feel=3, tail=3, squash=0.08, head=(-1, 1)), B(x=14, y=-6, bend=1.2, phase=0.3, legs=1.6, eye="wide", feel=4, tail=4, head=(0, -2)), B(x=14, y=-5, bend=2.0, phase=0.55, legs=1.9, eye="wide", feel=2, tail=5, head=(0, -1)), B(x=15, y=-1, bend=1.4, phase=0.7, legs=1.6, eye="wide", tail=2, puff=((8, 28), (13, 29)))]
    hop = [B(x=14, y=-2, bend=1.6, phase=0.3, legs=1.4, feel=-2, tail=-1, head=(1, -2)), B(x=14, y=-6, bend=2.2, phase=0.4, legs=1.6, feel=-2, tail=0), B(x=14, y=-7, bend=2.2, phase=0.55, legs=1.6, feel=2, tail=3), B(x=14, y=-5, bend=1.8, phase=0.7, legs=1.6, feel=4, tail=5, head=(0, 1))]
    # out of breath: flat as a ribbon, all its feet to the side; only its feelers still have an opinion
    flat = lambda u, **k: B(**{**dict(x=14, y=1.4, bend=0.2, legs=2.0, phase=0.2, squash=0.16 - 0.06 * u, head=(0, 1.6 - 0.4 * u), feel=-3 + 1.2 * u, tail=-1, eye="shut"), **k})  # noqa: E731
    spent = [flat(-1, puff=((8, 29), (34, 29))), flat(1), flat(0), flat(1), flat(0), flat(1, feel=1), flat(0.6, eye="open", feel=2, squash=0.08), B(x=14, bend=0.6, legs=0.6, feel=2, tail=1)]
    spent_hit = [flat(0, x=12.6, bend=1.6, eye="x", feel=3, tail=3), flat(0, x=13.4, bend=0.8, eye="x", feel=1, tail=1)]

    def down(a, n, *dust):                                     # into the crack between two boards: what is under the floor is gone
        q = E(48, 32)
        q.rgba[n:31] = a.rgba[:31 - n]
        for u, v in dust:
            q.fluff(u, v, 1.4)
        return q.done(True, "silverfish.gone")
    gone = [B(x=14, bend=0.6, eye="wide", feel=3, legs=0.4, head=(-1, -1)), B(x=15, y=1, bend=-1.4, phase=0.1, legs=1.6, head=(1, 3.4), feel=-3, tail=5, page=False), down(B(x=17, bend=-2.6, phase=0.1, legs=1.9, head=(0, 5), feel=-3, tail=7, page=False), 5, (34, 29)),
            down(B(x=17, long=0.7, bend=-2.4, phase=0.2, legs=1.6, head=(0, 6), tail=9, page=False), 12, (30, 29), (18, 29)), down(B(x=17, long=0.6, bend=-1, head=(0, 6), tail=9, page=False), 31, (24, 29), (20, 28))]
    hurt = [B(x=14, y=-3, bend=2.6, phase=0.1, eye="x", feel=4, tail=4, head=(-1, -2)), B(x=14, y=-1, bend=1.6, phase=0.2, eye="x", feel=2, tail=2)]
    flinch = [*hurt, between(B, hurt[1], idle[0], 0.7)]

    def over(o, d, kick, fold, sheet, puff=()):
        """On its back; kick, fold: what its feet are at; sheet: where its page has got to (x, y, turn)."""
        p = E(48, 32)
        q = local(o, d)
        for v in (-3, 0, 3):
            _wire(p, q((-10, 0.4), (-15, v)), SILVER[4])
        for i, u in enumerate((-4, -1, 2, 5)):
            w = 1.6 * K.sin(kick + i * 2.1) * (1 - fold)
            _wire(p, q((u, -3), (u + 1.4 + w, -6.6 + 2.2 * fold), (u - 0.8 + w * 2 + 1.6 * fold, -8.4 + 4.6 * fold)), SILVER[3])
        m = p.blob(q((-11, 0.6), (-5, -3.4), (3, -4.6), (9, -3.4), (11.4, 0), (9, 3.4), (3, 4), (-5, 2.6)))
        p.form(m, SILVER, 0.02, radius=4, cuts=SOFT)
        for u in (-6, -3, 0, 3, 6):
            p.lines(q((u, -4), (u - 1, 0), (u, 4)), SILVER[2 if u % 2 else 3], R.erode(m))
        c = q((8, 0))[0]
        p.cross(c[0], c[1], INK)
        _page(p, sheet[:2], sheet[2])
        for u, v in puff:
            p.fluff(u, v, 1.5)
        return p.done(True, "silverfish.death")
    # on its back; one foot after another lets go; and its page comes down and covers it up
    death = [B(x=14, y=-6, bend=3.0, phase=0.4, eye="x", feel=4, tail=5, legs=1.6, page=False), over((21, 19), -60, 0, 0, (36, 8, 20)), over((21, 27), -4, 1.4, 0, (34, 5, -14), ((8, 29), (34, 29))), over((20, 26.4), 3, 3.0, 0, (29, 8, 16)), over((20, 27), 0, 4.4, 0.25, (23, 12, -18)),
             over((20, 27), 0, 5.4, 0.55, (17, 15, 14)), over((20, 27), 0, 6.0, 0.9, (18, 20, -12)), over((20, 27), 0, 0, 1.0, (20, 25.4, 6)), over((20, 27), 0, 0, 1.0, (20, 26, 2)), over((20, 27), 0, 0, 1.0, (20, 26, 2))]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("run", run), ("turn", turn), ("startle", startle), ("hop", hop), ("spent", spent), ("spent_hit", spent_hit), ("gone", gone), ("flinch", flinch), ("death", death)]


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


def buttonjar(x=16.0, y=0.0, deg=0.0, lift=0.0, tilt=0.0, eyes=0.0, ex=0.0, hot=0.0, feet=None, shake=0, teeth=0.0, crack=0, dull=False, squash=0.0, loose=(), have=8, lid=True, away=None, tag="buttonjar"):
    """lift, tilt: how far its lid is off, and thrown back; eyes: 0 none .. 1 two of its buttons looking out; feet: thread-spool legs (x, height);
    have: how many buttons are in it; lid: whether that is on it, away: where it is when not (x, y, turn)."""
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
        if eyes > 0.6 and i in (5, 6, 7) or i >= have:        # they have made room for the eyes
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
    if lid:
        _lid(p, local(q((-1.5 if tilt else 0, -17 - lift))[0], deg - tilt), teeth)
    elif away:
        _lid(p, local(away[:2], away[2]))
    for u, v, s, k in loose:
        _btn(p, u, v, s, COATS[k])
    if dull:
        p.dull()
    return p.done(True, tag)


def buttonjar_frames():
    """How it moves: a moment before what is in it. The jar stops, and then the buttons do."""
    B = keyed(buttonjar)
    hidden = [B(shake=1 if f == 5 else 0, lift=0.6 if f == 5 else 0) for f in range(8)]
    # one of them is looking. It counts the others, left to right, and lets the lid down very softly
    hidden_look = [B(), B(lift=0.8, eyes=0.3), B(lift=1.2, eyes=0.5, ex=-1), B(lift=1.2, eyes=0.5, ex=-1), B(lift=1.4, eyes=0.5, ex=1), B(lift=1.4, eyes=0.5, ex=1), B(lift=1.0, eyes=0.2), B(lift=0.5), B()]
    stand = ((-4.0, 0.0), (4.0, 0.0))
    peek = [B(lift=1, eyes=0.4), B(lift=2.4, tilt=6, eyes=0.7, ex=1, squash=0.06), B(y=-2, lift=5, tilt=14, eyes=1, ex=1, feet=((-3, 0), (3, 0)), squash=-0.05, shake=3), B(lift=3, tilt=9, eyes=1, ex=1, feet=stand, shake=4)]
    idle = [B(lift=2.5 - 0.5 * w8(f, 0.25), tilt=7 - 2 * w8(f, 0.15), deg=1.5 * w8(f), eyes=0.3 if f == 6 else 1, ex=(1, 1, 1, 1, -1, -1, 0, 1)[f], feet=stand) for f in range(8)]
    act = [B(lift=2, tilt=8, eyes=0.8, hot=0.3, feet=stand, squash=0.08), B(x=15, deg=-3, lift=2.4, tilt=12, eyes=1, hot=0.5, feet=stand, shake=2, squash=0.05), B(x=14.6, deg=-6, lift=3.2, tilt=24, eyes=1, hot=0.6, feet=stand, teeth=0.4, shake=3), B(x=14, deg=-10, lift=4, tilt=34, eyes=1, hot=0.6, feet=stand, teeth=0.8, shake=4),
           B(x=13.4, deg=-14, lift=4.4, tilt=44, eyes=1, hot=1.0, feet=((-4, 0), (5, 2)), teeth=1.1, shake=5), B(x=13, deg=-17, lift=4.8, tilt=50, eyes=1, hot=1.0, feet=((-4, 0), (6, 3)), teeth=1.4, shake=6)]
    bite = [B(x=17, y=0, deg=20, lift=2.6, tilt=6, eyes=1, hot=1.0, feet=((-8, 0), (4, 0)), teeth=1.4, shake=7), B(x=17, deg=24, lift=0, tilt=0, eyes=1, hot=0.6, feet=((-8, 0), (4, 0)), shake=8, loose=((34, 20, 4, 0),)), B(x=16.6, deg=14, lift=0, eyes=0.8, hot=0.4, feet=((-7, 0), (4, 0)), shake=9, loose=((36, 30, 4, 0),)), B(x=16, deg=5, lift=0.4, eyes=1, feet=stand, loose=((36, 37, 4, 0),))]
    # one has gone down the wrong way. It shakes itself till that is up again
    choke = lambda i, **k: B(**{**dict(x=16 + (1, -1)[i % 2], deg=(7, -7)[i % 2], lift=(0, 1.4)[i % 2], eyes=0.5, ex=(-1, 1)[i % 2], feet=((-5, 0), (5, 0)), shake=i + 11, squash=0.04), **k})  # noqa: E731
    spent = [B(x=17, deg=9, eyes=0.6, squash=0.10, feet=((-6, 0), (5, 0)), shake=10), choke(0), choke(1), choke(2), choke(3), B(deg=-6, lift=3, tilt=18, eyes=0.5, squash=0.10, feet=((-5, 0), (5, 0)), shake=20), B(x=17, y=-1, deg=8, lift=5, tilt=34, eyes=1, squash=-0.06, feet=((-4, 1), (5, 0)), shake=21, loose=((32, 12, 4, 1),)), B(lift=3, tilt=12, eyes=1, ex=1, feet=stand, loose=((36, 24, 4, 1),)), B(lift=2, tilt=7, eyes=0.3, feet=stand, loose=((36, 37, 4, 1),)), B(lift=1, eyes=0.7, ex=1)]
    hurt = [B(x=14, deg=-17, lift=4, tilt=16, eyes=0.5, feet=((-3, 0), (6, 3)), crack=1, dull=True, shake=7), B(x=15, deg=-8, lift=2, tilt=8, eyes=0.5, feet=((-4, 0), (5, 1)), crack=1, dull=True, shake=8)]
    flinch = [*hurt, B(x=16.4, deg=4, lift=2, tilt=8, eyes=0.8, ex=1, feet=stand, shake=9)]
    shut = [B(lift=1.6, eyes=0.6, ex=1, squash=0.03), B(lift=0.4, eyes=0.3, squash=0.07), B(shake=2)]
    # over it goes, and its lid is off; and out they roll, all the ones it has ever counted, one behind the other
    lay = lambda have, loose=(), **k: B(**{**dict(x=5, y=-8.6, deg=88, lid=False, have=have, dull=True, crack=1, away=(32.6, 33, 68), loose=loose), **k})  # noqa: E731
    death = told(B, B(x=16, y=-3, deg=-24, lift=6, tilt=20, eyes=1, hot=1.0, feet=((-2, 2), (8, 6)), crack=1, shake=9), B(x=14, deg=10, lift=3, tilt=20, eyes=0.6, feet=((-5, 0), (4, 0)), crack=1, shake=10, squash=0.05),
                 B(x=12, y=-2, deg=48, crack=1, eyes=0.3, have=8, shake=12, lid=False, away=(34, 14, 60)), lay(6, ((29, 31, 5, 3), (30, 36, 4, 2)), y=-8, shake=13, away=(33, 23, 100)), lay(5, ((27, 36.4, 5, 0), (35, 36.6, 4, 2), (31, 35.4, 5, 3))),
                 lay(3, ((26, 36.4, 5, 2), (36, 36.8, 4, 2), (32, 36.4, 5, 3), (29, 33.4, 4, 0))), lay(2, ((26, 36.4, 4, 1), (36, 36.8, 4, 2), (32, 36.4, 5, 3), (29, 35.4, 5, 0))), lay(1, ((26, 36.4, 4, 1), (36, 36.8, 4, 2), (32, 36.4, 5, 3), (29, 36.4, 5, 0), (22, 36.6, 5, 2))),
                 lay(1, ((25, 36.6, 4, 1), (36, 36.8, 4, 2), (32, 36.4, 5, 3), (29, 36.6, 5, 0), (20.6, 36.6, 5, 2))), lay(1, ((25, 36.6, 4, 1), (36, 36.8, 4, 2), (32, 36.4, 5, 3), (29, 36.6, 5, 0), (20.6, 36.6, 5, 2))))
    return [("hidden", hidden), ("hidden_look", hidden_look), ("peek", peek), ("idle", idle), ("act", act), ("bite", bite), ("spent", spent), ("spent_hit", hurt), ("shut", shut), ("flinch", flinch), ("death", death)]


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


def dinnergong(x=14.0, y=0.0, deg=0.0, feet=((-6.4, 0.0), (6.4, 0.0)), swing=0.0, arm=(11.0, -4.0), beat=70.0, eye="open", mouth="line", hot=0.0, look=1.0, sq=0.0, ring=0, tape=2, out=None, drop=None, tag="dinnergong"):
    """A gong in its own little gallows, on two turned legs; one arm, for the beater. swing: how far the disc is off its rest;
    tape: how many of its tapes still hold it; out: where the disc is without them (x, y, half its height); drop: the beater, let go (x, y, turn)."""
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
        end = (c[0] + sg * 4.4, c[1] - 7) if tape == 2 or tape and sg < 0 else q((sg * 5, -21))[0]
        _wire(p, [q((sg * 5, -25))[0], end], TICK[4], False)
    if ring:
        X, Y = R.grid(p.w, p.h)
        d = K.np.hypot(X - c[0], Y - c[1])
        for r in ((11.5, 14.6) if ring == 1 else (13.4,)):
            p.under((abs(d - r) < 0.8) & (abs(Y - c[1]) < 8) & p.rect(2, 2, 37, 37), GILT[5])
    if out is None:
        _gong(p, c, 8.4, eye, mouth, hot, look, sq, deg + swing * 2 if tape == 2 else 28)
    # its arm comes off the near post
    a = q((8.6, -18))[0]
    h = q((arm[0], -18 + arm[1]))[0]
    m = p.cap(a, h, 0.9)
    p.ring(m)
    p.put(m, WALNUT[4])
    if out:
        ox, oy, half = out
        if half > 6:
            _gong(p, (ox, oy), 8.4, "x", "line")
        else:                                                 # spinning down on its rim, and then a dish on the floor
            m = p.ell(ox, oy, 9.2, half)
            p.form(m, GILT, 0.06, radius=2, cuts=SOFT)
            i = p.ell(ox, oy - 0.3, 6.8, max(0.9, half - 1.6))
            p.put(i, GILT[3])
            p.put(i & ~R.shift(i, 0, -1), GILT[5])
            for u in (-3, 3):
                p.put(p.rect(ox + u - 1, oy - 0.5, ox + u + 1, oy - 0.5), INK)
    g, beat = (drop[:2], drop[2]) if drop else (h, beat)
    e = pol(g, beat, 7.0)
    m = p.cap(pol(g, beat + 180, 1.6), e, 0.6)
    p.ring(m)
    p.put(m, WALNUT[5])
    m = p.ell(e[0], e[1], 2.7, 2.6)
    p.form(m, ROSE, 0.10, cuts=SOFT)
    m = p.ell(h[0], h[1], 1.5, 1.5)
    p.ring(m)
    p.put(m, WALNUT[5])
    return p.done(True, tag)


def dinnergong_frames():
    """How it moves: with its hands full of itself. The frame walks, and the gong comes after."""
    B = keyed(dinnergong)
    idle = [B(swing=0.6 * w8(f), deg=0.8 * w8(f, 0.3), arm=(11, 1.5 - 0.5 * w8(f, 0.25)), beat=62 + 3 * w8(f, 0.1), eye="shut" if f == 6 else "open") for f in range(8)]
    # it tries how it sounds, quite softly, and listens after it. Was that somebody?
    look = [B(arm=(11, 0), beat=90), B(arm=(10.4, 0.6), beat=130), B(arm=(10, 1), beat=158, eye="shut"), B(arm=(10.4, 0.6), beat=140, swing=-0.8, ring=2, eye="shut"), B(arm=(11, 0.6), beat=100, swing=0.6, look=-1), B(arm=(11.4, 1), beat=80, deg=-4, look=-1), B(arm=(11.4, 1), beat=72, deg=-4, look=-1), B(arm=(11.2, 1), beat=66, deg=3, look=1), B(arm=(11, 1), beat=62, deg=1)]
    walk = []
    for f in range(8):
        a = 2 * math.pi * f / 8
        walk.append(B(y=-abs(K.sin(a)) * 1.6, deg=5 * K.sin(a), swing=-1.6 * K.cos(a), arm=(11, -1 + K.cos(a)), beat=80 + 10 * K.sin(a), feet=((-6.4 + 3 * K.cos(a), max(0, K.sin(a)) * 3), (6.4 - 3 * K.cos(a), max(0, -K.sin(a)) * 3))))
    turn = [mirrored(B(x=15, deg=-4, feet=((-4, 0), (4, 1)), arm=(10, 0), beat=80, swing=1.4), 20), mirrored(B(x=15, y=-1, deg=3, feet=((-2.4, 1), (2.4, 0)), arm=(9, 1), beat=92, swing=2.0, look=-1), 20), B(x=15, y=-1, deg=-3, feet=((-2.4, 0), (2.4, 1)), arm=(9, 1), beat=88, swing=-2.0), B(x=15, deg=4, feet=((-5, 0), (5, 0)), arm=(10.6, 0), beat=72, swing=-1.2)]
    notice = [B(y=1, eye="shut", arm=(11, 2), beat=50), B(y=-2.4, deg=-6, swing=1.8, arm=(12, -5), beat=80, mouth="open", hot=0.5, feet=((-5.4, 1), (6.4, 3))), B(y=0, deg=-3, swing=-1.2, arm=(12, -3), beat=84, mouth="open", hot=0.5), B(arm=(11, 0), beat=68, swing=0.6, hot=0.5)]
    act = [B(deg=2, arm=(11, 0), beat=70, hot=0.4), B(deg=-2, arm=(12, -3), beat=78, hot=0.5, swing=0.4), B(deg=-6, arm=(13, -6), beat=82, hot=0.5, swing=0.8), B(deg=-8, arm=(13.4, -7), beat=60, hot=0.6, swing=1.0, mouth="open"), B(deg=-10, arm=(13.6, -8), beat=42, hot=1.0, swing=1.2, mouth="open"), B(deg=-12, arm=(13.6, -8.6), beat=34, hot=1.0, swing=1.4, mouth="open")]
    call = [B(deg=6, arm=(10, 1), beat=168, swing=-1.8, hot=1.0, mouth="open", eye="shut", sq=0.10, ring=1), B(deg=3, arm=(11, 0), beat=130, swing=1.6, hot=1.0, mouth="open", eye="shut", sq=-0.06, ring=2), B(deg=4, arm=(11, 0), beat=110, swing=-1.4, hot=0.6, mouth="open", eye="shut", sq=0.07, ring=1), B(deg=1, arm=(11.6, -1), beat=80, swing=1.0, hot=0.6, mouth="open", sq=-0.03, ring=2), B(arm=(11.4, 0), beat=68, swing=-0.6)]
    settle = [B(y=0.6, deg=3, arm=(11, 2), beat=54, swing=1.2), B(deg=-2, arm=(11, 0), beat=68, swing=-0.9), B(deg=0.6, arm=(11, 1), beat=62, swing=0.4)]
    hurt = [B(x=13, deg=-15, swing=2.4, arm=(12, -6), beat=40, eye="x", mouth="open", feet=((-5, 0), (8, 4))), B(x=14, deg=-7, swing=1.4, arm=(11, -2), beat=50, eye="x", feet=((-6, 0), (7, 1)))]
    flinch = [*hurt, B(deg=3, swing=-1.2, arm=(11, 0), beat=66)]
    # the one tape gives, then the other; it spins itself flat under its own frame; and then the hand lets go of the beater,
    # and that is the last of it: one more, not meant
    bare = lambda out, **k: B(**{**dict(x=13, tape=0, out=out, arm=(11, -2), beat=50, feet=((-7.4, 0), (7.4, 0))), **k})  # noqa: E731
    lie = (17, 35.8, 2.6)
    death = [B(x=13, deg=-22, swing=3, arm=(12, -8), beat=30, eye="x", mouth="open", hot=1.0, feet=((-4, 1), (9, 7))), B(x=13, deg=6, swing=-2, arm=(11, 0), beat=40, eye="x", feet=((-8, 0), (7, 0))), B(x=13, tape=1, swing=-3.4, arm=(11, -3), beat=60, eye="x", mouth="open", feet=((-7.4, 0), (7.4, 0))),
             bare((16, 29, 8.4), deg=-2), bare((17, 32.6, 5.6), deg=2), bare((17, 34.6, 3.6)), bare((17, 33.6, 4.6)), bare((17, 35.2, 3.0)), bare(lie, arm=(11.4, 1), beat=-20), bare(lie, arm=(10.8, 5), drop=(25, 27, 220)), bare((17, 35.4, 2.9), arm=(10.4, 7), drop=(25, 31, 188)), bare(lie, arm=(10.4, 7), drop=(27, 35.6, 180)), bare(lie, arm=(10.4, 7), drop=(27, 35.6, 180))]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("act", act), ("call", call), ("settle", settle), ("flinch", flinch), ("death", death)]


ENEMIES = {
    "silverfish": rows(silverfish_frames),
    "buttonjar": rows(buttonjar_frames),
    "dinnergong": rows(dinnergong_frames),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
