"""The Caretaker, boss of the Eaves (act 7): a clothes-horse four times your height. Two folding pairs of walnut legs, a
rack of ribs, a grey sheet over it with a fold for a face, an apron hung with keys, a snuffer on a long pole, a broom.
In its ribs somebody left a night-light. 192x176, feet at (96, 175).

One rig (`caretaker`) draws every row of all three phases. Heights are above the floor, `u` is to the right of where it
stands, angles turn clockwise on the sheet (0 = right, 90 = down). The torso leans about its hips; the sheet hangs from
the shoulders to a hem that stays level. Phase 1 whole; phase 2 the sheet has slid off one shoulder and is torn; phase 3
it is gone: a bare frame with a light in it.
"""
from __future__ import annotations

import inspect
import math

import numpy as np

import artkit as K
import raster as R

from .eaves_foes import _cone
from .eaves_foes_kit import (BEAT, BONE, COAT, DUST, DY_C, DY_D, DY_M, DY_W, SOOT, TICK, TIN, WALNUT, E, cw, glow_overlay, ik, local, ramp, rows)

W, H = 192, 176
FL = 175.0
CX = 96.0
HIP = 46.0            # height of the hips when it stands
CHEST, SHOULDER, CROWN = 34.0, 56.0, 78.0      # heights above the hips: the light, the shoulders, the top of the hood
POINTS = {}           # what the row's held frame shows, kept as meta.points in layout.json
GREY = ramp("1a142a", "2e263f", "483d56", "685b70", "8d7f89", "c2b5af")        # its sheet: older and greyer than any in the house
STRAW = ramp("261a2a", "49363a", "755b4e", "a18465", "caaf82", "ecd9ac")
WOOD = ramp("170f1f", "2c1d2a", "443038", "62484a", "886861", "b8988a")        # older and darker than the house
FAR = {**WOOD, 6: WOOD[4], 5: WOOD[4], 4: WOOD[3], 3: WOOD[2]}


class Drawn:
    """Something drawn behind or before it, with the numbers it was asked for: they can be tweened."""

    def __init__(self, make, args):
        self.make, self.args = make, args

    def __call__(self, p, q):
        self.make(*self.args)(p, q)


def _drawn(make):
    names = inspect.signature(make)

    def ask(*a, **k):
        b = names.bind(*a, **k)
        b.apply_defaults()
        return Drawn(make, tuple(b.arguments.values()))
    return ask


def _mix(a, b, t, soft=True):
    """`a` to `b`. What can't be mixed (a thing put away, an elbow's side) changes half-way."""
    if isinstance(a, bool) or isinstance(b, bool) or isinstance(a, str) or a is None or b is None:
        return a if t < 0.5 else b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return a + (b - a) * t
    if isinstance(a, tuple) and isinstance(b, tuple) and len(a) == len(b) and not (a and isinstance(a[0], str)):
        return tuple(_mix(x, y, t) for x, y in zip(a, b))
    if isinstance(a, Drawn) and isinstance(b, Drawn) and a.make is b.make:
        return Drawn(a.make, _mix(a.args, b.args, t))
    return a if t < 0.5 else b


WHOLE = ("phase", "pose", "bend", "stow", "grip", "order", "tag", "light_at")      # never half one, half the other
LATE = ("sway", "twigs", "jangle", "hem", "hang")                 # cloth, twigs and keys come after the body


def _at(keys, when, t, ease, loop):
    """The pose at `t` between the keys standing at the times `when`."""
    i = max(k for k in range(len(when)) if when[k] <= t + 1e-9) if t >= when[0] else 0
    j = (i + 1) % len(keys) if loop else min(i + 1, len(keys) - 1)
    end = when[i + 1] if i + 1 < len(when) else 1.0
    u = 0.0 if j == i or end <= when[i] else min(1.0, (t - when[i]) / (end - when[i]))
    u = ease[min(i, len(ease) - 1)](u)
    a, b = keys[i].said, keys[j].said
    return {k: (a[k] if u < 0.5 else b[k]) if k in WHOLE else _mix(a[k], b[k], u) for k in a}


SOFT = lambda u: u * u * (3 - 2 * u)  # noqa: E731
FAST = lambda u: 1 - (1 - u) ** 2     # noqa: E731   starts at once, comes to rest
PULL = lambda u: u * u                # noqa: E731   starts slowly
EVEN = lambda u: u                    # noqa: E731


class Key:
    """A pose by its numbers, not drawn yet."""

    def __init__(self, phase, pose, f=0, **k):
        b = inspect.signature(caretaker).bind(phase, pose, f, **k)
        b.apply_defaults()
        self.said = dict(b.arguments)


def tween(keys, when, n, ease=(SOFT,), lag=0.12, loop=False, mark=None, skip=(0, 0)):
    """`n` drawn frames through the keys (at the shares `when` of the row). `lag`: how late cloth and keys are;
    `mark`: the frame whose points are kept (the last); `skip`: (1, 0) leaves out the first key itself, (0, 1) the last."""
    out, kept = [], {}
    for f in range(n):
        t = f / n if loop else (f + skip[0]) / (n - 1 + sum(skip))
        say = _at(keys, when, t, ease, loop)
        late = _at(keys, when, (t - lag) % 1.0 if loop else max(0.0, t - lag), ease, loop)
        say.update({k: late[k] for k in LATE})
        say["f"] = f
        out.append(caretaker(**say))
        if f == mark:
            kept = dict(POINTS)
    POINTS.update(kept)
    return out


def _slat(p, a, b, w=2.6, rmp=WOOD, peg=None):
    """One lath of the frame, flat ends, lit along its upper edge."""
    p.limb(a, b, w, w * 0.92, rmp)
    if peg:
        p.ball(peg[0], peg[1], 2.0, 2.0, BONE if rmp is WOOD else TIN)


def night_light(p, c, r=8.0, hot=1.0, f=0, dead=False):
    """The night-light: a tin saucer, a glass bell, a small upright flame. `r` is the glass's half width."""
    x, y = c
    if hot > 1 and not dead:                                   # hard rays
        for k in range(8):
            a = k * 45 + 22.5 + (f % 2) * 6
            l = (5.0, 3.0)[k % 2] + (f + k) % 2
            p.put(p.poly([cw(c, a - 7, r + 2.6), cw(c, a, r + 3 + l), cw(c, a + 7, r + 2.6)]), DY_M)
    s = p.poly([(x - r - 1.6, y + r * 0.72), (x + r + 1.6, y + r * 0.72), (x + r - 1, y + r + 2.4), (x - r + 1, y + r + 2.4)])
    p.form(s, TIN, 0.05, radius=2)
    g = p.blob([(x - r, y + r * 0.72), (x - r * 1.04, y), (x - r * 0.72, y - r * 0.8), (x, y - r * 1.16), (x + r * 0.72, y - r * 0.8), (x + r * 1.04, y), (x + r, y + r * 0.72), (x, y + r * 0.86)])
    p.ring(g, SOOT[2])
    p.put(g, DY_D if dead else DY_M)
    if not dead:
        p.put(g & p.ell(x, y + r * 0.1, r * 0.82, r * 0.84), DY_C)
        w = (0, 0.6, 0, -0.6)[f % 4]
        fl = p.blob([(x - r * 0.36, y + r * 0.34), (x - r * 0.22 + w * 0.4, y - r * 0.2), (x + w, y - r * 0.82), (x + r * 0.26 + w * 0.4, y - r * 0.2), (x + r * 0.36, y + r * 0.34), (x, y + r * 0.58)])
        p.put(fl & g, DY_W)
        p.put(p.rect(x - 0.5, y + r * 0.46, x + 0.5, y + r * 0.7) & g, SOOT[2])
    else:
        p.put(p.rect(x - 1, y + r * 0.2, x + 1, y + r * 0.7) & g, SOOT[2])
    k = p.ell(x, y - r * 1.34, 1.7, 1.7)
    p.ring(k, SOOT[2])
    p.put(k, TIN[6])


def _key(p, x, y, l, sw=0.0, clip=None, col=TIN):
    """A small key on its hook: ring, shaft, bit. A pixel each."""
    x, y = math.floor(x), math.floor(y)
    ring = p.rect(x - 1, y, x + 1, y + 2) & ~p.px(x, y + 1)
    e = (x + int(round(sw)), y + 3 + l)
    m = ring | p.line((x, y + 3), e) | p.px(e[0] + 1, e[1]) | p.px(e[0] + 1, e[1] - 2)
    if clip is not None:
        m &= clip
    p.put(R.shift(m, 1, 1) & (clip if clip is not None else True) & ~m, COAT[1])
    p.put(m, col[5])
    p.put(ring & ~R.shift(ring, 0, 1) & m, col[6])


def _apron(p, q, wide, low, f, jangle=0.0):
    """The apron: dark ticking, a belt, three rows of keys. q: the torso's frame; low: height of its hem on the sheet."""
    a, b = q((-7, -13), (17, -13))
    h = [(b[0] + 3 + wide, low - 1), (b[0] - 6, low + 1.4), (a[0] + 7, low + 0.4), (a[0] - 3 - wide * 0.4, low - 1.6)]
    m = p.poly(K.spline([a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - 0.6), b, *h], True, 5))
    p.form(m, COAT, -0.04, radius=5)
    in_ = R.erode(m)
    y0 = (a[1] + b[1]) / 2
    for k in range(-1, 6):                                     # its stripes, running out to the hem
        t0, t1 = (k + 0.5) / 5, (k + 0.5) / 5
        c, d = (a[0] + (b[0] - a[0]) * t0, y0), (h[3][0] + (h[0][0] - h[3][0]) * t1, low)
        p.put(p.line(c, d) & in_, COAT[5])
    n = 0
    for r in range(3):
        y = y0 + 4 + r * max(9.0, (low - y0 - 8) / 3)
        t = np.clip((y - y0) / max(low - y0, 1), 0, 1)
        xl, xr = a[0] + (h[3][0] - a[0]) * t + 3, b[0] + (h[0][0] - b[0]) * t - 2
        p.put(p.line((xl, y - 1), (xr, y - 1)) & in_, COAT[1])
        for k in range(4 + r % 2):
            n += 1
            x = xl + (xr - xl) * (k + 0.5) / (4 + r % 2)
            _key(p, x, y - 1, (3, 5, 2, 4)[(n * 3 + r) % 4], jangle * K.sin(f * math.pi / 2 + n), in_, BONE if n % 5 == 2 else TIN)
    c, d = q((-9.6, -13.6), (19, -13.6))
    p.limb(c, d, 1.9, 1.9, WOOD)
    k = q((5, -13.6))[0]
    p.button(k[0], k[1], 3.0)


def _broom(p, hand, d, fore=52.0, aft=30.0, splay=0.0, bend=0.0):
    """The broom: `hand` holds the shaft, d the direction of its head; bend: how the twigs drag behind (degrees)."""
    a, b = cw(hand, d + 180, aft), cw(hand, d, fore - 20)
    p.limb(a, b, 1.7, 1.7, WALNUT)
    q = local(b, d + bend * 0.4)
    e = local(q((9, 0))[0], d + bend)
    m = p.poly(K.spline([*q((-2, -2.6), (5, -4.2)), *e((3, -6.4 - splay), (12, -8.4 - splay * 1.6)), *e((11, -4), (13.4, -1), (11.6, 2), (13, 5)), *e((11.4, 8.4 + splay * 1.6), (3, 6.4 + splay)), *q((5, 4.2), (-2, 2.6))], True, 4))
    p.form(m, STRAW, -0.03, radius=5)
    for v in (-4.6, -1.6, 1.4, 4.4):
        l = p.line(q((3, v * 0.5))[0], e((10.6, v * 1.35))[0]) & R.erode(m)
        p.put(l, STRAW[2])
        p.put(R.shift(l, 0, 1) & R.erode(m) & ~l, STRAW[5])
    for u in (0.5, 4.0):
        l = p.line(*q((u, -3.4 - u * 0.2), (u, 3.4 + u * 0.2)))
        p.put((l | R.shift(l, 1, 0)) & m, TICK[4])
    return e((12, 0))[0]


def _pole(p, hand, d, fore=74.0, aft=44.0, hang=None, maw=0.0, s=1.0):
    """The snuffer: a long pole, a tin cone hinged to its end, mouth down whatever the pole does. Returns the rim."""
    a, b = cw(hand, d + 180, aft), cw(hand, d, fore)
    p.limb(a, b, 1.9, 1.5, WOOD)
    p.limb(cw(hand, d, fore - 11), b, 2.1, 1.9, TIN)
    p.ball(a[0], a[1], 2.4, 2.4, TIN)
    t = 0.0 if hang is None else hang
    n = local((b[0], b[1] + 2.6), t)
    o = n((0, 21 * s))[0]
    _cone(p, o, t, 1.05 * s, maw)
    p.ball(b[0], b[1], 2.7, 2.7, TIN)
    return o


def _peg_hand(p, h, d, rmp=WOOD, grip=True):
    """A hand: a clothes-peg, two prongs and a spring. d: where it points."""
    q = local(h, d)
    for s in (-1, 1):
        a, b, c = q((-5, s * 1.6), (1, s * 2.8), (6.4, s * (1.3 if grip else 4.4)))
        p.limb(a, b, 1.6, 1.8, rmp)
        p.limb(b, c, 1.8, 1.3, rmp)
    p.ball(h[0], h[1], 1.8, 1.8, TIN)


def _legs(p, hip, x, feet, lean, bare):
    """Two crossed pairs of laths, a shoe under each: they open and shut like scissors."""
    for i in (0, 1, 2, 3):
        fu, up = feet[i]
        far = i < 2
        rm = FAR if far else WOOD
        a = (hip[0] + (6 if fu < 0 else -6) + (-2 if far else 2), hip[1] + 1)
        b = (x + fu, FL - up - 3)
        _slat(p, a, b, 2.5 if far else 3.0, rm)
        s = p.poly(K.spline([(b[0] - 4.6, FL - up), (b[0] - 4.0, FL - up - 3.6), (b[0], FL - up - 5.4), (b[0] + 4.6, FL - up - 3.4), (b[0] + 6.6, FL - up - 1), (b[0] + 6, FL - up)], True, 4))
        p.form(s, rm, 0.02, radius=3)
    if bare:                                                   # the peg they turn on
        m = (hip[0] + 0.0, hip[1] + (FL - hip[1]) * 0.24)
        p.ball(m[0], m[1], 2.6, 2.6, BONE)


def _rack(p, q, light, f, hot, crown=True, scarf=0.0, dead=False, n=5, eyes=True):
    """The bare frame: two uprights, ribs between them, a shoulder rail with turned knobs, and a small arched crest."""
    if crown:
        a, b = q((0, -SHOULDER), (0.6, -SHOULDER - 8))
        p.limb(a, b, 2.8, 2.6, WOOD)
        pts = K.spline(q((-9, -SHOULDER - 8), (-10, -SHOULDER - 15), (-4, -SHOULDER - 21), (4.6, -SHOULDER - 21.6), (11, -SHOULDER - 15.4), (10.4, -SHOULDER - 8)), False, 5)
        inner = p.poly(pts)
        p.ring(inner)
        p.form(inner, SOOT, 0.0)
        p.path(pts, 2.2, 2.2, WOOD)
        a, b = q((-10.4, -SHOULDER - 7.4), (11.6, -SHOULDER - 7.4))
        p.limb(a, b, 2.2, 2.2, WOOD)
        if eyes:                                               # two buttons somebody sewed on for eyes
            for u in (0.2, 7.0):
                c = q((u, -SHOULDER - 13.2))[0]
                p.button(c[0], c[1], 2.5)
    for k in range(n):                                         # far ribs, seen between the near ones
        v = -6 - k * (SHOULDER - 10) / (n - 1)
        a, b = q((-13, v - 3), (13, v - 3))
        p.limb(a, b, 1.3, 1.3, FAR)
    if light is not None:
        night_light(p, light, 8.6, hot, f, dead)
    for k in range(n):                                         # near ribs bow round the light
        v = -4 - k * (SHOULDER - 8) / (n - 1)
        if light is not None and abs(-v - CHEST) < 10:
            continue
        a, c, b = q((-13.4, v), (1, v + 2.4), (13.4, v))
        p.limb(a, c, 1.7, 1.8, WOOD)
        p.limb(c, b, 1.8, 1.7, WOOD)
    for s in (-1, 1):
        a, b = q((s * 12.4, 5), (s * 14.8, -SHOULDER + 1))
        _slat(p, a, b, 2.8, WOOD)
        for v in (-8, -26, -44):
            c = q((s * (12.6 + 0.045 * -v), v))[0]
            p.put(p.ell(c[0], c[1], 1.2, 1.2), WOOD[1])
    a, b = q((-14, 3), (14, 3))
    p.limb(a, b, 3.0, 3.0, WOOD)
    _shoulders(p, q)


def _shoulders(p, q):
    a, b = q((-22, -SHOULDER), (23, -SHOULDER))
    p.limb(a, b, 3.0, 3.0, WOOD)
    for c in (a, b):
        p.ball(c[0], c[1], 3.8, 3.8, WOOD)


BODY_FOLDS = ((0.10, 0.07, 0.24, 0.30), (0.25, 0.08, 0.10, 0.34), (0.42, 0.06, 0.40, 0.24), (0.62, 0.08, 0.20, 0.30), (0.80, 0.07, 0.30, 0.32), (0.93, 0.05, 0.45, 0.24))


def _sheet(p, q, x, hem, sway, phase, f, spread=1.0, open_=0.0, light=None, hot=1.0, face=0.0, shut=False, ragged=0.0):
    """The sheet over the frame, hood and all; open_: parted over the ribs, the light in the dark behind."""
    y = FL - hem
    slip = 5.0 if phase == 2 else 0.0                          # phase 2: off the back shoulder
    L = q((-20, -SHOULDER + 14), (-23.6 + slip, -SHOULDER + 1 + slip), (-19 + slip, -SHOULDER - 6 + slip * 0.6), (-10, -SHOULDER - 12), (-9.6, -SHOULDER - 19), (-4, -CROWN - 1),
          (4, -CROWN - 2), (11, -SHOULDER - 19.4), (12.8, -SHOULDER - 11), (20, -SHOULDER - 5.6), (24.6, -SHOULDER + 1), (21, -SHOULDER + 14))
    mid = q((0, -10))[0]
    w = 25.0 * spread
    lo = [(x + sway + w * (1 - 2 * k / 8), y + (1.6 if k % 2 else -1.6) + ragged * (8.0 if k in (2, 6) else 3.0 if k in (3, 5) else -2.0)) for k in range(9)]
    m = p.poly(K.spline([*L, (mid[0] + 21, mid[1]), *lo, (mid[0] - 21, mid[1])], True, 5)) & p.box()
    p.drape(m, GREY, BODY_FOLDS, base=0.50, side=0.24, top=0.16)
    if phase == 2 and slip:                                    # the bare rail end and a tear pinned together
        a, b = q((-22, -SHOULDER), (-12, -SHOULDER))
        p.limb(a, b, 3.0, 3.0, WOOD)
        p.ball(a[0], a[1], 3.8, 3.8, WOOD)
        t = p.poly(q((-13, -30), (-9, -26), (-11, -14), (-13.6, -4), (-15, -16))) & R.erode(m)
        p.put(t, SOOT[2])
        for v in (-25, -18, -11):
            a, b = q((-16, v), (-8, v - 1.4))
            p.put(p.line(a, b) & m, TIN[6])
    if open_ <= 0:                                             # the ribs press through the cloth
        for i, v in enumerate((-14, -24, -34, -44)):
            u0, u1 = ((-15, 2), (-4, 17), (-16, 6), (-2, 18))[i]
            if phase == 2:
                u0 = max(u0, -5)
            a, b, c = q((u0, v), ((u0 + u1) / 2, v + 1.8), (u1, v))
            l = (p.line(a, b) | p.line(b, c)) & R.erode(m)
            p.put(l, GREY[6 if i % 2 else 5])
            p.put(R.shift(l, 0, 1) & R.erode(m) & ~l, GREY[2 if i % 2 else 3])
    if open_ > 0:
        k = open_
        cav = p.blob(q((-12 * k, -14), (-13.6 * k, -34), (-9 * k, -50), (1, -54), (11 * k, -50), (14.4 * k, -34), (12 * k, -14), (0, -10))) & R.erode(m)
        p.put(R.dilate(R.dilate(cav)) & m & ~cav, GREY[6])
        p.put(R.dilate(cav) & m & ~cav, GREY[2])
        p.put(cav, SOOT[2])
        tmp = p.rgba.copy()
        for v in (-18, -26, -44, -50):
            a, c, b = q((-15, v), (1, v + 2.4), (16, v))
            p.limb(a, c, 1.6, 1.7, WOOD)
            p.limb(c, b, 1.7, 1.6, WOOD)
        p.rgba[~cav] = tmp[~cav]
        if light is not None:
            night_light(p, light, 8.6 * (0.7 + 0.3 * k), hot, f)
    # hood: a brow of cloth over the fold that is its face
    c = q((2.4 + face, -SHOULDER - 12.6))[0]
    g = local(c, 0)
    f_ = p.blob(g((-6.4, -2.4), (-3.0, -5.6), (3.0, -8.0), (7.4, -5.6), (9.4, -0.6), (7.6, 4.0), (6.2, 10.4), (6.6, 18.4), (3.6, 11.0), (0.6, 5.2), (-4.6, 2.4))) & R.erode(m)
    for d, cc in (((-1, 0), 2), ((0, -1), 6), ((1, 0), 6), ((1, -1), 6), ((0, -2), 6)):
        p.put(R.shift(f_, *d) & m & ~f_, GREY[cc])
    p.put(f_, SOOT[2])
    p.put(f_ & ~R.shift(f_, 0, 1) & ~R.shift(f_, 0, 2), SOOT[1])
    for u in (-2.0, 4.6):
        e = g((u, 0.2))[0]
        if shut:
            p.put(p.line((e[0] - 2, e[1]), (e[0] + 1, e[1])) & f_, BONE[3])
        else:
            p.put(p.ell(e[0], e[1], 1.5, 1.5) & f_, BONE[4])
            p.put(p.px(e[0], e[1]) & f_, BONE[1])
    for sd in (-1, 1):                                         # the ends of its shoulder rail stick out, a peg holds the cloth on each
        if sd < 0 and phase == 2:
            continue
        a, b = q((sd * 21, -SHOULDER + 0.6), (sd * 28, -SHOULDER + 0.6))
        p.limb(a, b, 2.8, 2.8, WOOD)
        p.ball(b[0], b[1], 3.7, 3.7, WOOD)
        a, b = q((sd * 15.4, -SHOULDER - 8.4), (sd * 16.4, -SHOULDER + 1.4))
        p.limb(a, b, 1.7, 1.4, STRAW)
        c = q((sd * 15.8, -SHOULDER - 4.6))[0]
        p.put(p.rect(c[0] - 1, c[1], c[0] + 1, c[1]), TIN[2])
    if phase == 1 or not open_:                                # shoulders under the cloth
        for s in ((1,) if phase == 2 else (-1, 1)):
            a, b = q((s * 12, -SHOULDER - 5.2), (s * 21, -SHOULDER - 2.0))
            p.put(p.line(a, b) & R.erode(m), GREY[6 if s > 0 else 5])
    return m


def _big_cloth(p, pts, folds, rmp=GREY, **k):
    m = p.poly(K.spline(pts, True, 5)) & p.box()
    p.drape(m, rmp, folds, **k)
    return m


STAND = ((-15, 0), (13, 0), (-11, 0), (17, 0))


def caretaker(phase=1, pose="idle", f=0, x=0.0, hip=HIP, lean=0.0, feet=STAND, near=(30.0, 66.0), far=(-31.0, 74.0), broom=(86.0, 58.0, 34.0), pole=(-88.0, 62.0, 62.0), stow=(), bend=(1, -1),
              hem=16.0, sway=0.0, spread=1.0, open_=0.0, hot=1.0, face=0.0, shut=False, jangle=0.6, dust=0.0, twigs=(0.0, 0.0), hang=None, maw=0.0, back=None, front=None, order="near", after=None,
              grip=(True, True), tag=None, dead=False, light_at=None, bones=True):
    """near / far: hands as (u, height); broom: (direction, fore, aft) in the near hand; pole: the same in the far hand;
    stow: which of "broom", "pole" it carries on its back; back / front: a function that draws cloth behind / before it;
    open_: how far the sheet stands open over the ribs; twigs: (splay, bend) of the broom."""
    p = E(W, H)
    x0 = CX + x
    o = (x0, FL - hip)
    q = local(o, lean)
    if back:
        back(p, q)
    for k, t in enumerate(stow):                               # tied to its back, heads up
        a = q((-8 - k * 5, -30))[0]
        if t == "pole":
            _pole(p, a, -104 + lean, 62, 60)
        else:
            _broom(p, a, -112 + lean, 66, 52)
    sh = q((-20, -SHOULDER + 1), (21, -SHOULDER + 1))
    hands = [(x0 + far[0], FL - far[1]), (x0 + near[0], FL - near[1])]
    cone = None

    def arm(i):
        a, h = sh[i], hands[i]
        d = math.hypot(h[0] - a[0], h[1] - a[1])
        l = max(27.0, d * 0.53)
        el = ik(a, h, l, l, bend[i])
        rm = FAR if i == 0 else WOOD
        _slat(p, el, h, 2.4, rm)
        _slat(p, a, el, 2.9, rm)
        p.ball(el[0], el[1], 3.0, 3.0, BONE if i else TIN)
        if phase < 3:                                          # a short wide sleeve
            t = 0.52
            m = (a[0] + (el[0] - a[0]) * t, a[1] + (el[1] - a[1]) * t)
            dd = math.degrees(math.atan2(el[1] - a[1], el[0] - a[0]))
            s = local(a, dd)
            ln = d_ = math.hypot(m[0] - a[0], m[1] - a[1])
            c = p.poly(K.spline(s((-4, -4), (ln * 0.5, -5.6), (ln + 1, -8), (ln + 3, -2), (d_ + 0.6, 3), (ln + 2.4, 7.4), (ln * 0.5, 5.4), (-4, 4)), True, 4))
            p.form(c, GREY if i else {**GREY, 6: GREY[4], 5: GREY[4], 4: GREY[3]}, 0.0 if i else -0.08, radius=5)
        else:
            p.ball(a[0], a[1], 3.4, 3.4, WOOD)
        return math.degrees(math.atan2(h[1] - el[1], h[0] - el[0]))

    if pole:
        cone = _pole(p, hands[0], *pole, hang=hang, maw=maw)
    da = arm(0)
    _peg_hand(p, hands[0], pole[0] + 90 if pole else da, FAR, grip[0])
    if order == "broom_back" and broom:
        _broom(p, hands[1], *broom, *twigs)
        d1 = arm(1)
        _peg_hand(p, hands[1], broom[0] + 90, WOOD, grip[1])
    if bones:
        _legs(p, o, x0, feet, lean, phase == 3)
    c = q((1.0, -CHEST))[0] if light_at is None else light_at
    if phase == 3:
        _rack(p, q, c, f, hot, dead=dead)
        _apron(p, q, 1.5, min(FL - 4, o[1] + 18) if abs(lean) < 40 else q((0, 12))[0][1] + 12, f, jangle)
        _rags(p, q, f, lean < 40)
    else:
        _sheet(p, q, x0, hem, sway, phase, f, spread, open_, c, hot, face, shut, 1.0 if phase == 2 else 0.0)
        if open_ <= 0 or lean < 30:
            _apron(p, q, 3.0, FL - hem - 9, f, jangle)
    if front:
        front(p, q)
    if order == "near":
        if broom:
            _broom(p, hands[1], *broom, *twigs)
        d1 = arm(1)
        _peg_hand(p, hands[1], broom[0] + 90 if broom else d1, WOOD, grip[1])
    if after:
        after(p, q)
    p.puffs(x0, FL, dust, f, 12, 26)
    key = tag or f"{pose}" + ("" if phase == 1 else f"_{phase}")
    if phase == 3 or open_ > 0:
        POINTS[f"light_{key}"] = [math.floor(c[0]), math.floor(c[1])]
    if cone and pose in ("cap", "cap_windup"):
        POINTS[f"cone_{key}"] = [math.floor(cone[0]), math.floor(cone[1])]
    p.done(True, f"{key}.{f}")
    return p


def _rags(p, q, f, tails=True):
    """What is left of the sheet: a strip knotted round its neck, blown back."""
    s = K.sin(f * math.pi / 2)
    a = q((-3, -SHOULDER - 5))[0]
    for dx, dy, w in ((-22, 6 + 2 * s, 3.4), (-15, 13 - 1.5 * s, 2.8)) if tails else ():
        P_ = K.spline([a, (a[0] - 7, a[1] - 1 + s), (a[0] + dx * 0.7, a[1] + dy * 0.4 - s), (a[0] + dx, a[1] + dy)], False, 6)
        p.path(P_, w * 0.62, w, GREY)
    b, c = q((-6, -SHOULDER - 5.4), (7, -SHOULDER - 4.6))
    p.limb(b, c, 2.7, 2.7, GREY)


# --- cloth it handles --------------------------------------------------------------------------------------
WIDE = ((0.05, 0.05, 0, 0.32), (0.17, 0.05, 0, 0.34), (0.30, 0.06, 0, 0.32), (0.44, 0.05, 0, 0.30), (0.57, 0.06, 0, 0.34), (0.70, 0.05, 0, 0.30), (0.83, 0.06, 0, 0.34), (0.94, 0.04, 0, 0.3))


@_drawn
def _held_up(x, l, r, low, f=0, sag=10.0):
    """The great sheet hung between its two hands, down to height `low`, corners drooping outside them."""
    def draw(p, q):
        a, b = (CX + x + l[0], FL - l[1]), (CX + x + r[0], FL - r[1])
        y = FL - low
        s = 1.5 * K.sin(f * math.pi / 2)
        hem = [(b[0] + 14 - (b[0] - a[0] + 28) * k / 10, y + (2.4 if k % 2 else -2.4) + s * (1 if k % 3 else -1)) for k in range(11)]
        _big_cloth(p, [(a[0] - 11, a[1] + 16), (a[0] - 5, a[1] + 1), a, ((a[0] * 3 + b[0]) / 4, a[1] + sag * 0.8), ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + sag), ((a[0] + b[0] * 3) / 4, b[1] + sag * 0.8), b, (b[0] + 5, b[1] + 1), (b[0] + 11, b[1] + 16), *hem],
                   WIDE, base=0.60, side=0.14, top=0.10)
    return draw


@_drawn
def _flap(x, hand, to, w, f=0):
    """A small cloth shaken out from the hand towards `to`, snapping like a whip."""
    def draw(p, q):
        a, b = (CX + x + hand[0], FL - hand[1]), (CX + x + to[0], FL - to[1])
        n = 8
        up, lo = [], []
        dx, dy = b[0] - a[0], b[1] - a[1]
        L_ = math.hypot(dx, dy) or 1
        nx, ny = -dy / L_, dx / L_
        for k in range(n + 1):
            t = k / n
            s = 5.0 * K.sin(math.pi * 2 * t + f * 1.7) * t
            c = (a[0] + dx * t + nx * s, a[1] + dy * t + ny * s)
            ww = w * (0.25 + 0.75 * t)
            up.append((c[0] - nx * ww, c[1] - ny * ww))
            lo.append((c[0] + nx * ww, c[1] + ny * ww))
        m = p.poly(K.spline(up + lo[::-1], True, 4)) & p.box()
        p.form(m, DUST, -0.02, radius=6)
        for k in (0.3, 0.62):
            pts = [(u[0] + (l[0] - u[0]) * k, u[1] + (l[1] - u[1]) * k) for u, l in zip(up, lo)]
            ln = np.zeros_like(m)
            for c, d in zip(pts, pts[1:]):
                ln |= p.line(c, d)
            p.put(ln & R.erode(m), DUST[3])
    return draw


@_drawn
def _over(x, w, h, f=0, lump=0.0):
    """Its own great sheet come down over it: a skirt of cloth all round, the ribs left free in the middle."""
    def draw(p, q):
        s = 1.4 * K.sin(f * math.pi / 2)
        c = CX + x
        for sd in (-1, 1):
            t = q((sd * 9, -CROWN + 9), (sd * 18, -SHOULDER - 8), (sd * 27, -SHOULDER + 6), (sd * 30, -26), (sd * 14, -4), (sd * 15.5, -30), (sd * 12, -50))
            ext = c + sd * w
            pts = [t[0], t[1], t[2], (t[3][0] + sd * (3 + s * sd), t[3][1]), (c + sd * (w * 0.86), FL - h * 0.42 - lump * sd), (ext, FL - 3), (c + sd * w * 0.7, FL), (c + sd * w * 0.36, FL - 1), (c + sd * 5, FL - 3), (c + sd * 9, FL - 22), t[4], t[5], t[6]]
            _big_cloth(p, pts, ((0.12, 0.10, 0, 0.32), (0.36, 0.10, 0, 0.34), (0.62, 0.10, 0, 0.32), (0.86, 0.09, 0, 0.32)), base=0.56, side=0.20, top=0.14, bias=-0.05 if sd < 0 else 0.03)
    return draw


def cone_fx():
    """The Caretaker's cone left on a lamp: `sit` smoking a little, `knock` rocked by a blow, `off` struck away."""
    sit, knock, off = [], [], []
    for f in range(4):
        p = E(40, 40)
        for k, s in enumerate((-1, 1)):
            b = (20 + s * 11.5, 36)
            pts = K.spline([b, (b[0] + s * 2.4, 31), (b[0] + s * (1.0 + 1.3 * K.sin(f * math.pi / 2 + k * 2)), 26), (b[0] + s * 2.6, 21 - (f + k) % 3)], False, 5)
            m = np.zeros((40, 40), bool)
            for i, (a, c) in enumerate(zip(pts, pts[1:])):
                m |= p.cap(a, c, 1.3 - 0.7 * i / len(pts))
            p.under(m & p.box(), DUST[2])
        _cone(p, (20, 37.4), 0, 1.05)
        sit.append(p.done(True, "caretaker_cone"))
    for f in range(2):
        p = E(40, 40)
        _cone(p, (20 + (2, -1)[f], 36.6), (13, -8)[f], 1.05, 0.1)
        for k in range(3):
            c = (5 + f * 2, 12 + k * 8)
            p.under(p.line(c, (c[0] + 5 - f * 2, c[1] + (2 - k * 2))) & p.box(), DUST[6])
        p.puffs(20, 39, 0.3 + 0.4 * f, f, 6, 9)
        knock.append(p.done(True, "caretaker_cone"))
    for f in range(4):
        p = E(40, 40)
        a = (40, 115, 190, 262)[f]
        c = ((21, 22), (22, 18), (22, 20), (23, 30))[f]
        n = local(c, a)((0, 9))[0]
        _cone(p, n, a, 0.95, 0.5)
        if f == 3:
            p.puffs(22, 39, 0.5, f, 6, 9)
        off.append(p.done(True, "caretaker_cone"))
    return [("sit", sit), ("knock", knock), ("off", off)]


def _smear(p, c, rx, ry, a0, a1, w):
    """The path of a broom: a hard crescent, thickest where the head is."""
    out, mid, inn = [], [], []
    for i in range(25):
        t = i / 24
        a = math.radians(a0 + (a1 - a0) * t)
        k = w * t ** 0.8
        for lst, kk in ((out, 0), (mid, k * 0.4), (inn, k)):
            lst.append((c[0] + (rx - kk) * K.cos(a), c[1] + (ry - kk * min(1, ry / rx * 3)) * K.sin(a)))
    p.under(p.poly(out + inn[::-1]) & p.box(), DUST[4])
    o = p.poly(out + mid[::-1]) & p.box()
    p.put(o & np.all(p.rgba == np.array(DUST[4], np.uint8), axis=-1), DUST[6])


# (each of these as something that can be tweened)
_swept = _drawn(lambda c, rx, ry, a0, a1, w: lambda p, q: _smear(p, c, rx, ry, a0, a1, w) if w > 1.5 else None)
_rapped = _drawn(lambda x, k: lambda p, q: _knock(p, x, k) if k < 1.6 else None)
_hooded = _drawn(lambda w, k: lambda p, q: _hood_cloth(p, q, w, k))
_flung = _drawn(lambda k: lambda p, q: _thrown(p, k))
_driven = _drawn(lambda f: lambda p, q: _bow_wave(p, int(round(f))))


# Each row: frames, speed, loops?, when its keys stand (shares of the row), how it goes from each to the next, and the
# frame its points are of. "+": the row begins with the way from idle, "-": it ends on the way back to it. A blow lands 0.083 s
# into its row (`swing_from`, `pan_impact` in enemies.json); a wind-up's last frame is held.
MOVES = {
    "idle": (6, 6, True, None, (EVEN,), None), "walk": (8, 11, True, None, (EVEN,), None),
    "sweep_windup": (7, 12, False, (0, 0.2, 0.55, 1), (SOFT, SOFT, FAST), "+"), "sweep": (6, 14, False, (0, 0.2, 0.42, 0.75, 1), (PULL, FAST, SOFT), "-"),
    "beat_windup": (7, 9, False, (0, 0.25, 0.6, 1), (SOFT, SOFT, FAST), "+"), "beat": (6, 13, False, (0, 0.2, 0.6, 1), (PULL, EVEN, SOFT), "-"),
    "cap_windup": (7, 8, False, (0, 0.2, 0.55, 1), (SOFT, SOFT, FAST), "+"), "cap": (5, 10, False, (0, 0.25, 0.6, 1), (PULL, EVEN, SOFT), "-"),
    "cover_windup": (8, 6, False, (0, 0.2, 0.5, 1), (SOFT, SOFT, FAST), "+"), "cover": (7, 9, False, (0, 0.34, 0.67, 1), (PULL, FAST, SOFT), "tangled"),
    "tangled": (6, 6, True, None, (EVEN,), None), "hurt": (3, 9, False, (0, 0.5, 1), (FAST, SOFT), "-"),
    "shake_windup": (5, 11, False, (0, 0.2, 0.55, 1), (SOFT, SOFT, FAST), "+"), "shake": (5, 11, False, (0, 0.3, 1), (FAST, SOFT), None),
    "turnout_windup": (6, 8, False, (0, 0.25, 0.6, 1), (SOFT, SOFT, FAST), "+"), "turnout": (5, 9, False, (0, 0.25, 0.6, 1), (FAST, EVEN, SOFT), "-"),
    "clean_windup": (5, 10, False, (0, 0.25, 0.6, 1), (SOFT, SOFT, FAST), "+"), "clean": (6, 18, True, None, (EVEN,), None)}


def _row(name, ph, keys):
    """The drawn frames of a row of phase `ph`, from all keys of that phase."""
    n, _, loop, when, ease, ends = MOVES[name]
    k = list(keys[name])
    if loop:
        return tween(k, [i / len(k) for i in range(len(k))], n, ease, 0.1, True)
    rest = Key(ph, name, **{a: v for a, v in keys["idle"][0].said.items() if a not in ("phase", "pose", "f")})
    if ends == "+":
        k.insert(0, rest)
    elif ends:
        k.append(rest if ends == "-" else keys[ends][0])
    # (The cone hangs straight on the lamp from the fourth frame on.)
    return tween(k, when, n, ease, mark=(3 if name == "cap" else 1) if ends and ends != "+" else None, skip=(int(ends == "+"), int(ends == "-")))


def _phase(ph):
    B = lambda pose, f, **k: Key(ph, pose, f, **k)  # noqa: E731
    p3 = ph == 3
    sw = lambda f, n, a=1.0, d=0.0: K.wave(f, n, d, a)  # noqa: E731
    out = {}
    up = 3.0 if p3 else 0.0                                    # the bare frame stands on its toes
    out["idle"] = [B("idle", f, hip=HIP + up - (0, 0, 1, 1)[f], lean=(3 if p3 else 1) + sw(f, 4, 0.8), sway=sw(f, 4, 1.4, 0.25), near=(31, 67 - BEAT[f] * 0.6), far=(-32, 76 - BEAT[(f + 3) % 4] * 0.6),
                     shut=f == 3) for f in range(4)]
    walk = []
    for f in range(6):                                         # the two pairs of legs shut and open: a stalk
        a = 2 * math.pi * f / 6
        s, c = K.sin(a), K.cos(a)
        ft = ((-15 * c, max(0.0, s) * 9), (15 * c, max(0.0, -s) * 9), (15 * c - 3, max(0.0, -s) * 9), (-15 * c + 3, max(0.0, s) * 9))
        walk.append(B("walk", f, hip=HIP + up + abs(s) * 2.4, lean=5 + 1.4 * K.sin(2 * a), feet=ft, sway=-3 - 2.4 * K.cos(a - 0.8), near=(33 + 3 * c, 68 + 2 * abs(s)), far=(-28 - 5 * c, 78 + 2 * abs(s)),
                      broom=(80 - 6 * c, 56, 34), pole=(-84 - 5 * c, 62, 60), jangle=1.2))
    out["walk"] = walk
    # the broom goes back along the floor as far as it will reach, the body wrung after it
    out["sweep_windup"] = [
        B("sweep_windup", 0, hip=HIP - 2, lean=-3, near=(8, 58), broom=(104, 56, 34), pole=(-80, 62, 60), far=(-34, 84), sway=-2, order="broom_back"),
        B("sweep_windup", 1, hip=HIP - 7, lean=-9, near=(-16, 46), broom=(132, 58, 34), pole=(-66, 60, 60), far=(-30, 92), sway=-5, order="broom_back", twigs=(1, -10), bend=(1, 1), feet=((-19, 0), (17, 0), (-15, 0), (22, 0))),
        B("sweep_windup", 2, x=2, hip=HIP - 13, lean=-16, near=(-34, 30), broom=(156, 58, 40), pole=(-48, 56, 60), far=(-24, 96), sway=-8, order="broom_back", twigs=(2, -14), bend=(1, 1), feet=((-24, 0), (20, 0), (-20, 0), (26, 0)), spread=1.1, face=2)]
    out["sweep"] = [
        B("sweep", 0, x=1, hip=HIP - 13, lean=4, near=(16, 30), broom=(82, 34, 48), far=(-34, 80), pole=(-96, 58, 60), sway=2, twigs=(3, 24), feet=((-24, 0), (20, 0), (-20, 0), (26, 0)), spread=1.1, after=_swept((CX - 4, FL - 16), 74, 13, 176, 80, 10)),
        B("sweep", 1, x=0, hip=HIP - 14, lean=22, near=(46, 28), broom=(26, 46, 52), far=(-36, 70), pole=(-112, 58, 58), sway=6, twigs=(3, -14), feet=((-28, 0), (22, 0), (-24, 0), (28, 0)), spread=1.16, dust=0.2, after=_swept((CX + 6, FL - 18), 84, 16, 168, 30, 14)),
        B("sweep", 2, x=0, hip=HIP - 13, lean=20, near=(47, 30), broom=(24, 46, 52), far=(-35, 72), pole=(-110, 58, 58), sway=7, twigs=(2, -8), feet=((-28, 0), (22, 0), (-24, 0), (28, 0)), spread=1.14, dust=0.6, after=_swept((CX + 6, FL - 18), 84, 16, 90, 30, 7)),
        B("sweep", 3, hip=HIP - 6, lean=9, near=(40, 46), broom=(50, 54, 42), far=(-33, 76), pole=(-96, 60, 60), sway=3)]
    # both hands on the broom, straight up over its head
    st = ("pole",)
    out["beat_windup"] = [
        B("beat_windup", 0, hip=HIP - 3, lean=-3, near=(30, 88), far=(22, 74), broom=(-60, 46, 34), pole=None, stow=st, bend=(-1, -1)),
        B("beat_windup", 1, hip=HIP + 2, lean=-7, near=(30, 116), far=(20, 100), broom=(-74, 46, 30), pole=None, stow=st, bend=(-1, 1), hem=19),
        B("beat_windup", 2, hip=HIP + 5, lean=-12, near=(10, 125), far=(0, 115), broom=(-114, 44, 26), pole=None, stow=st, bend=(-1, 1), hem=22, feet=((-13, 0), (11, 0), (-9, 0), (15, 0)), twigs=(2, -8), face=2)]
    out["beat"] = [
        B("beat", 0, x=2, hip=HIP - 8, lean=16, near=(48, 66), far=(38, 78), broom=(28, 44, 30), pole=None, stow=st, bend=(-1, -1), sway=-5, twigs=(3, -16), after=_swept((CX + 14, FL - 74), 72, 92, -92, 10, 15)),
        B("beat", 1, x=2, hip=HIP - 13, lean=26, near=(46, 34), far=(35, 45), broom=(46, 44, 30), pole=None, stow=st, bend=(-1, -1), sway=-3, twigs=(6, -10), feet=((-26, 0), (18, 0), (-22, 0), (24, 0)), dust=0.3, spread=1.1),
        B("beat", 2, x=2, hip=HIP - 11, lean=22, near=(45, 35), far=(34, 46), broom=(46, 44, 30), pole=None, stow=st, bend=(-1, -1), twigs=(4, -6), feet=((-26, 0), (18, 0), (-22, 0), (24, 0)), dust=0.8, spread=1.08)]
    # the pole comes over: the cone hangs out in front of it, high, its mouth dark
    sb = ("broom",)
    out["cap_windup"] = [
        B("cap_windup", 0, hip=HIP, lean=-2, far=(4, 94), near=(26, 84), pole=(-58, 58, 50), broom=None, stow=sb, bend=(1, -1), hang=4),
        B("cap_windup", 1, hip=HIP - 3, lean=-8, far=(-20, 90), near=(20, 118), pole=(-35, 78, 44), broom=None, stow=sb, bend=(1, 1), hang=8, maw=0.3),
        B("cap_windup", 2, x=-6, hip=HIP - 7, lean=-15, far=(-40, 90), near=(20, 117), pole=(-24, 96, 30), broom=None, stow=sb, bend=(1, 1), hang=12, maw=0.6, feet=((-20, 0), (16, 0), (-16, 0), (22, 0)), face=2)]
    out["cap"] = [
        B("cap", 0, x=0, hip=HIP - 8, lean=14, far=(26, 72), near=(44, 74), pole=(2, 50, 66), broom=None, stow=sb, bend=(1, -1), hang=-14, maw=0.2, sway=-4, feet=((-26, 0), (20, 0), (-22, 0), (26, 0))),
        B("cap", 1, x=0, hip=HIP - 12, lean=24, far=(30, 58), near=(50, 57), pole=(4, 46, 70), broom=None, stow=sb, bend=(1, -1), hang=0, sway=-3, feet=((-28, 0), (22, 0), (-24, 0), (28, 0)), spread=1.08),
        B("cap", 2, x=0, hip=HIP - 9, lean=18, far=(26, 60), near=(46, 60), pole=(4, 50, 66), broom=None, stow=sb, bend=(1, -1), hang=0, feet=((-28, 0), (22, 0), (-24, 0), (28, 0)))]
    # it takes the great sheet by two corners and holds it up
    both = ("pole", "broom")
    c0, c1, c2 = ((-34, 60), (40, 60)), ((-50, 108), (54, 110)), ((-64, 152), (68, 154))
    out["cover_windup"] = [
        B("cover_windup", 0, hip=HIP - 6, lean=6, far=c0[0], near=c0[1], broom=None, pole=None, stow=both, back=_held_up(0, *c0, 10, 0, 6), bend=(1, -1), face=1),
        B("cover_windup", 1, hip=HIP, lean=0, far=c1[0], near=c1[1], broom=None, pole=None, stow=both, back=_held_up(0, *c1, 22, 1, 8), bend=(1, -1)),
        B("cover_windup", 2, hip=HIP + 4, lean=-4, far=c2[0], near=c2[1], broom=None, pole=None, stow=both, back=_held_up(0, *c2, 40, 2, 12), bend=(1, -1), hem=20, face=1, feet=((-13, 0), (11, 0), (-9, 0), (15, 0)))]
    out["cover"] = [
        B("cover", 0, hip=HIP + 5, lean=0, far=(-58, 148), near=(62, 150), broom=None, pole=None, stow=both, bend=(1, -1), hem=22, back=_held_up(0, (-58, 158), (62, 160), 122, 1, 3), grip=(False, False)),
        B("cover", 1, hip=HIP - 4, lean=8, far=(-60, 86), near=(66, 84), broom=None, pole=None, stow=both, bend=(1, -1), grip=(False, False), sway=-2, after=_hooded(40, 0)),
        B("cover", 2, hip=HIP - 10, lean=12, far=(-40, 44), near=(46, 40), broom=None, pole=None, stow=both, bend=(1, -1), grip=(False, False), spread=1.1, dust=0.4, after=_hooded(48, 1))]
    out["tangled"] = [B("tangled", f, x=sw(f, 4, 1.0), hip=HIP - 12, lean=8 + sw(f, 4, 4.0), far=(-36, 62 + 5 * sw(f, 4)), near=(42, 66 - 5 * sw(f, 4)), broom=None, pole=None, open_=1.0, hot=1.0, bend=(1, -1), grip=(False, False),
                        feet=((-22, 0), (18, 0), (-18, 0), (24, 0)), after=_over(0, 58 + (f % 2), 60, f, 2 * sw(f, 4)), shut=f % 2 == 1, face=sw(f, 4)) for f in range(4)]
    out["hurt"] = [B("hurt", 0, x=-3, hip=HIP - 3, lean=-13, near=(34, 84), far=(-24, 92), broom=(56, 54, 38), pole=(-72, 58, 60), sway=7, feet=((-14, 0), (15, 5), (-10, 0), (20, 7)), shut=True, jangle=2.0),
                   B("hurt", 1, x=-1, hip=HIP - 1, lean=-7, near=(32, 76), far=(-29, 84), broom=(70, 54, 36), pole=(-80, 60, 60), sway=4, feet=((-14, 0), (13, 2), (-10, 0), (18, 3)), shut=True, jangle=1.4)]
    if ph >= 2:
        # a cloth wrung up at its back shoulder, then snapped out: what was in it flies
        out["shake_windup"] = [
            B("shake_windup", 0, hip=HIP - 2, lean=-2, far=(12, 82), near=(28, 78), broom=None, pole=None, stow=both, bend=(1, -1), after=_flap(0, (28, 78), (32, 46), 9, 0)),
            B("shake_windup", 1, hip=HIP - 3, lean=-9, far=(-22, 100), near=(4, 104), broom=None, pole=None, stow=both, bend=(1, -1), after=_flap(0, (4, 104), (-34, 92), 9, 1)),
            B("shake_windup", 2, x=2, hip=HIP - 5, lean=-17, far=(-46, 110), near=(-22, 124), broom=None, pole=None, stow=both, bend=(1, -1), after=_flap(0, (-22, 124), (-70, 134), 10, 2), feet=((-18, 0), (15, 0), (-14, 0), (21, 0)), face=2)]
        out["shake"] = [
            B("shake", 0, hip=HIP - 6, lean=12, far=(34, 92), near=(44, 98), broom=None, pole=None, stow=both, bend=(1, -1), after=_flap(0, (44, 98), (82, 116), 13, 0), feet=((-22, 0), (18, 0), (-18, 0), (24, 0))),
            B("shake", 1, hip=HIP - 8, lean=16, far=(36, 78), near=(48, 80), broom=None, pole=None, stow=both, bend=(1, -1), after=_flap(0, (48, 80), (82, 78), 14, 2), feet=((-22, 0), (18, 0), (-18, 0), (24, 0))),
            B("shake", 2, hip=HIP - 5, lean=9, far=(30, 72), near=(42, 70), broom=None, pole=None, stow=both, bend=(1, -1), after=_flap(0, (42, 70), (72, 44), 12, 3))]
        # the pole lifted straight up in both hands, then rapped on the boards
        out["turnout_windup"] = [
            B("turnout_windup", 0, lean=0, far=(22, 74), near=(27, 92), pole=(-90, 62, 52), broom=None, stow=sb, bend=(1, -1)),
            B("turnout_windup", 1, hip=HIP + 2, lean=-3, far=(27, 92), near=(30, 112), pole=(-90, 50, 56), broom=None, stow=sb, bend=(1, -1), hem=18),
            B("turnout_windup", 2, hip=HIP + 5, lean=-6, far=(30, 106), near=(32, 126), pole=(-90, 44, 60), broom=None, stow=sb, bend=(1, -1), hem=21, face=1, feet=((-13, 0), (11, 0), (-9, 0), (15, 0)))]
        out["turnout"] = [
            B("turnout", 0, hip=HIP - 5, lean=6, far=(29, 55), near=(33, 74), pole=(-90, 72, 52), broom=None, stow=sb, bend=(1, -1), dust=0.2, jangle=2.4, after=_rapped(125, 0)),
            B("turnout", 1, hip=HIP - 4, lean=5, far=(29, 57), near=(33, 76), pole=(-90, 72, 54), broom=None, stow=sb, bend=(1, -1), dust=0.6, jangle=-2.4, after=_rapped(125, 1)),
            B("turnout", 2, hip=HIP - 2, lean=2, far=(28, 62), near=(32, 80), pole=(-90, 68, 56), broom=None, stow=sb, bend=(1, -1), jangle=1.2)]
    if p3:
        # folded together over its broom: under half its height
        out["clean_windup"] = [
            B("clean_windup", 0, x=-6, hip=34, lean=22, near=(38, 40), far=(24, 46), broom=(34, 44, 30), pole=None, stow=st, bend=(1, -1), feet=((-22, 0), (18, 0), (-18, 0), (24, 0))),
            B("clean_windup", 1, x=-14, hip=25, lean=48, near=(44, 27), far=(32, 31), broom=(24, 42, 28), pole=None, bend=(1, -1), feet=((-30, 0), (18, 0), (-26, 0), (24, 0)), dust=0.2),
            B("clean_windup", 2, x=-26, hip=17, lean=68, near=(48, 17), far=(38, 20), broom=(14, 42, 26), pole=None, bend=(1, -1), feet=((-40, 0), (12, 0), (-36, 0), (18, 0)), twigs=(2, -8), dust=0.5)]
        clean = []
        for f in range(4):
            a = 2 * math.pi * f / 4
            s, c = K.sin(a + 0.6), K.cos(a + 0.6)
            clean.append(B("clean", f, x=-30, hip=17 + abs(s), lean=74 + 2 * s, near=(60, 15 + s), far=(50, 18 + s), broom=(10, 40, 26), pole=None, bend=(1, -1), twigs=(4, -10),
                           feet=((-26 * c, max(0.0, s) * 6), (26 * c, max(0.0, -s) * 6), (26 * c - 4, max(0.0, -s) * 6), (-26 * c + 4, max(0.0, s) * 6)), after=_driven(f)))
        out["clean"] = clean
    return out


def _hood_cloth(p, q, w, k):
    """The great sheet landing on its own head."""
    c = q((0, -CROWN - 3))[0]
    n = q((0, -SHOULDER + 2 + 14 * k))[0]
    _big_cloth(p, [(c[0] - w, n[1] + 10 + 8 * k), (c[0] - w * 0.7, n[1] - 8), (c[0] - 17, c[1] + 7), (c[0] - 6, c[1] - 1), (c[0] + 5, c[1] - 2), (c[0] + 17, c[1] + 7), (c[0] + w * 0.72, n[1] - 8), (c[0] + w, n[1] + 10 + 8 * k),
                   (c[0] + w * 0.66, n[1] + 5 + 10 * k), (c[0] + w * 0.36, n[1] + 12 + 8 * k), (c[0], n[1] + 5 + 9 * k), (c[0] - w * 0.36, n[1] + 12 + 8 * k), (c[0] - w * 0.66, n[1] + 5 + 10 * k)], WIDE[::2], base=0.60, side=0.16, top=0.12)


def _knock(p, x, k):
    """Three short hard strokes either side of where the pole hit."""
    for s in (-1, 1):
        for a, r in ((8, 9), (32, 11), (58, 9)):
            b = (x, FL - 3)
            u, v = K.cos(math.radians(a)) * s, -K.sin(math.radians(a))
            r0 = r + k * 7
            p.under(p.cap((b[0] + u * r0, b[1] + v * r0), (b[0] + u * (r0 + 7 - k * 3), b[1] + v * (r0 + 7 - k * 3)), 1.0) & p.box(), DUST[6 if k == 0 else 5])


def _bow_wave(p, f):
    """Dust driven up before the broom, streaks behind."""
    m = np.zeros((H, W), bool)
    for k, (u, v, r) in enumerate(((72, 4, 5.0), (79, 7, 7.0), (76, 16, 5.0), (85, 13, 5.4), (89, 4, 4.6))):
        m |= p.ell(CX + u - 4 + (0, 1, 0, -1)[(f + k) % 4], FL - v - (0, 0, 1, 1)[(f + k) % 4], r, r * 0.9)
    p.form(m & p.box(), DUST, 0.02, radius=5)
    for k, y in enumerate((12, 24, 38, 50)):
        l = 14 + 12 * R.hash01(k, f, 4)
        e = CX - 62 + (k % 2) * 8 + 4 * R.hash01(k, f, 6)
        m = (p.line((e - l, FL - y), (e, FL - y)) | p.line((e - l + 4, FL - y + 1), (e, FL - y + 1))) & p.box()
        p.under(m, DUST[5 if k % 2 else 6])


def caretaker_frames():
    POINTS.clear()
    out = []
    for ph in (1, 2, 3):
        got = _phase(ph)
        out += [(n if ph == 1 else f"{n}_{ph}", _row(n, ph, got)) for n in MOVES if n in got]
    C = Key
    # at rest: a clothes-horse somebody left standing under a sheet, tools leant against it
    out.append(("rest", [caretaker(1, "rest", f, hip=HIP - 9, lean=0, near=(20, 54), far=(-22, 56), broom=(84, 50, 60), pole=(-96, 74, 54), hem=5 + (0, 0, 1, 0)[f], spread=1.06, shut=True, jangle=0.2, feet=((-12, 0), (10, 0), (-9, 0), (14, 0)), face=-1) for f in range(4)]))
    out.append(("roar", tween([C(1, "roar", 0, hip=HIP - 9, lean=8, near=(28, 50), far=(-28, 54), broom=(80, 48, 50), pole=(-94, 70, 52), hem=6, spread=1.1, shut=True, dust=0.6),
                               C(1, "roar", 1, hip=HIP - 2, lean=2, near=(36, 74), far=(-38, 82), broom=(74, 56, 40), pole=(-92, 62, 60), hem=13, jangle=2, dust=0.4),
                               C(1, "roar", 2, hip=HIP + 2, lean=-2, near=(32, 92), far=(-48, 98), broom=(2, 42, 42), pole=(-98, 52, 60), hem=17, sway=2, dust=0.2, bend=(1, -1)),
                               C(1, "roar", 2, hip=HIP + 7, lean=-9, near=(56, 108), far=(-56, 112), broom=(-66, 48, 40), pole=(-106, 42, 60), hem=23, sway=3, jangle=-2.4, bend=(1, -1)),
                               C(1, "roar", 3, hip=HIP + 5, lean=-6, near=(54, 104), far=(-54, 108), broom=(-62, 48, 40), pole=(-104, 40, 60), hem=22, sway=-2, jangle=2.4, bend=(1, -1), twigs=(3, 0))], (0, 0.35, 0.55, 0.8, 1), 9, (SOFT, PULL, FAST, SOFT))))
    # the sheet comes off for good: it takes hold of it behind its own neck, and pulls
    out.append(("unveil", tween([C(2, "unveil", 0, hip=HIP - 8, lean=14, near=(18, 108), far=(-18, 104), broom=None, pole=None, stow=("pole", "broom"), bend=(1, -1), shut=True, face=2),
                                 C(2, "unveil", 1, hip=HIP - 10, lean=17, near=(15, 110), far=(-16, 106), broom=None, pole=None, stow=("pole", "broom"), bend=(1, -1), shut=True, face=2, sway=2),
                                 C(2, "unveil", 2, hip=HIP + 1, lean=-6, near=(20, 132), far=(-26, 130), broom=None, pole=None, stow=("pole", "broom"), bend=(1, -1), hem=44, open_=0.8, feet=STAND, sway=-6),
                                 C(3, "unveil", 3, tag="unveil_", hip=HIP + 5, lean=-8, near=(34, 130), far=(-40, 134), broom=None, pole=None, stow=("pole",), bend=(1, -1), hot=1.2, back=_flung(0)),
                                 C(3, "unveil", 4, tag="unveil_", hip=HIP + 6, lean=-4, near=(58, 104), far=(-58, 108), broom=(-60, 48, 40), pole=(-106, 40, 60), hot=1.2, back=_flung(1), jangle=2.4)], (0, 0.25, 0.5, 0.62, 1), 9, (SOFT, PULL, EVEN, SOFT))))
    out.append(("death", _death()))
    for k in [k for k in POINTS if k.startswith(("light_death", "light_unveil"))]:
        del POINTS[k]
    return out


def _thrown(p, k):
    """The sheet flying off behind it."""
    up = [(52, 34), (34, 16), (18, 22), (8, 44), (4, 74), (14, 66), (20, 84), (32, 68), (44, 78), (54, 56), (62, 46)]
    down = [(40, 122), (24, 114), (10, 124), (3, 146), (4, 162), (12, 156), (20, 170), (30, 160), (42, 170), (50, 150), (50, 134)]
    pts = [(u[0] + (d[0] - u[0]) * k, u[1] + (d[1] - u[1]) * k) for u, d in zip(up, down)]
    _big_cloth(p, pts, WIDE[::2], base=0.54, side=0.18, top=0.12)


def _death():
    C = Key
    down = [C(3, "death", 0, x=-2, hip=HIP + 2, lean=-14, near=(46, 112), far=(-44, 118), broom=(-40, 48, 40), pole=(-120, 40, 58), feet=((-14, 0), (16, 8), (-10, 0), (21, 10)), jangle=2.4, dust=0.2),
           C(3, "death", 1, hip=HIP - 8, lean=10, near=(44, 60), far=(-42, 66), broom=(66, 50, 40), pole=(-70, 60, 58), feet=((-24, 0), (20, 0), (-20, 0), (26, 0)), hot=0.6),
           # it goes down on its knees and takes the light out of its ribs
           C(3, "death", 2, hip=26, lean=18, near=(22, 52), far=(10, 50), broom=None, pole=None, bend=(-1, -1), feet=((-34, 0), (28, 0), (-30, 0), (34, 0)), hot=0.6, dust=0.4)]
    out = tween(down, (0, 0.45, 1), 7, (SOFT, SOFT))
    n = 7                                                          # frames of the falling heap
    # folded, lath on lath, and beside it the light it put down first
    for k in range(n):
        p = E(W, H)
        t = (0.0, 0.14, 0.36, 0.64, 0.9, 1.0, 1.0)[k]
        laths = ((-30, 62, -34, 58, 0), (32, 58, 40, 56, 0), (-12, 78, 12, 64, 1), (16, 84, -20, 60, 1), (2, 58, 0, 66, 0), (-22, 96, 28, 50, 1), (26, 102, -36, 46, 1))
        for i, (u, h, d, l, near) in enumerate(laths):
            hh = h * (1 - t) ** 1.4 + (4.5 + (i // 2) * 5.6) * min(1.0, t * 1.2)
            uu = u * (1 - t) + (-8 + (3, -4, 1, 5, -2, 2, -3)[i]) * t
            dd = d * (1 - t) + (0.0, 1.0, -1.4, 0.8, 0, 1.4, -1)[i] * t
            a, b = local((CX + uu, FL - max(4.5, hh)), dd)((-l / 2, 0), (l / 2, 0))
            _slat(p, a, b, 3.0, WOOD if near else FAR)
            for e in (a, b):
                p.ball(e[0], e[1], 2.2, 2.2, BONE if near else TIN)
        # its apron comes down on the pile, folded once
        y = FL - 88 + t * (88 - 25.5)
        w = 20 - 4 * (1 - t)
        q = local((CX - 8, y), 24 * (1 - t))
        m = p.poly(q((-w, 6), (-w - 1, 1), (-w * 0.6, -4 - 5 * (1 - t)), (w * 0.6, -4 - 6 * (1 - t)), (w + 1, 1), (w, 6), (w * 0.4, 7 + 7 * (1 - t)), (-w * 0.4, 7 + 7 * (1 - t))))
        p.form(m, COAT, 0.0, radius=4)
        for i in range(6):
            c = q((-w * 0.8 + i * w * 0.32, -1.6 + (i % 2) * 2.0))[0]
            _key(p, c[0], c[1], 2 + i % 2, 0, m)
        if t < 1:
            p.puffs(CX, FL, 0.3 + 0.7 * t, k, 12, 30)
        lx, ly = CX + 40 - 6 * (1 - t), FL - 11.4 - 30 * (1 - t) ** 1.6
        night_light(p, (lx, ly), 8.0, 1.2 if k in (0, n - 1) else 0.6, k)
        out.append(p.done(True, f"death.{k + 7}"))
    return out


ENEMIES = {"caretaker": rows(caretaker_frames)}
ENEMY_FX = {"caretaker_cone": rows(cone_fx)}
ENEMY_GLOW = {"caretaker": glow_overlay}
