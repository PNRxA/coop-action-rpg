"""The Lantern Colossus, Afterlit (docs/REMATCHES.md): the same blocks as redraw/colossus.py before they were
ruins. Its battlement is whole and a beacon burns in it, no moss has grown, and it has the lamp-post it
lit the road with: a crook of iron, taller than itself, the lantern swinging a beat behind every move.

Bodies are posed by where the hands are (`reach` finds the elbows), the post by its grip and its lean.
Cell 256x160, ground point (128, 159); facing right.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
from artkit import EMBER, GOLD, INK, SLATE, STONE
from redraw import colossus as C
from redraw.colossus import IRON, WARM

R = K.R
W, H, CX, FLOOR = 256, 160, 128, 159
WHITE = K.hx("ffffff")


def reach(sh, to, bend=1, fore=C.FORE):
    """Bone angles (`colossus.down`) that bring the wrist from shoulder `sh` to `to`; bend: where the elbow goes."""
    dx, dy = to[0] - sh[0], to[1] - sh[1]
    far = math.hypot(dx, dy)
    a, b = C.UPPER, fore
    far = min(max(far, abs(a - b) + 0.5), a + b - 0.1)
    way = math.degrees(math.atan2(dx, dy))
    k = math.degrees(math.acos((a * a + far * far - b * b) / (2 * a * far)))
    up = way + bend * k
    ex, ey = sh[0] + C.down(up, a)[0], sh[1] + C.down(up, a)[1]
    fo = math.degrees(math.atan2(to[0] - ex, to[1] - ey))
    return round(up, 3), round(fo, 3)


# --- the beacon and the crown ----------------------------------------------------------------------
def fire(s, x, y, h, t, lean=0.0, w=6.0):
    """A hard-edged flame rooted at (x, y): a body and two tongues, each on its own beat."""
    def tongue(dx, hh, ww, beat, tones):
        b = K.sin((t + beat) * math.pi / 2)
        tip = (x + dx + lean * hh / 14 + 1.6 * b, y - hh)
        mid = lambda side, k: (x + dx + side * ww * k + lean * hh / 34 - 1.2 * b, y - hh * 0.42)
        pts = [(x + dx - ww * 0.7, y), mid(-1, 1.0), (tip[0] - 1.1, y - hh * 0.78), tip, mid(1, 0.9), (x + dx + ww * 0.7, y)]
        s.put(s.blob(pts), tones)
    tongue(0, h, w, 0, EMBER[3])
    tongue(-w * 0.62, h * 0.62, w * 0.55, 1, EMBER[3])
    tongue(w * 0.62, h * 0.7, w * 0.55, 2, EMBER[3])
    tongue(0, h * 0.7, w * 0.66, 0, EMBER[4])
    tongue(0, h * 0.4, w * 0.42, 1, EMBER[5])


def head(r, at, deg, eye, flame=12, t=0, lean=0.0):
    """The gatehouse head, whole: a battlement of four merlons on a corbelled ring, the beacon inside."""
    h_ = lambda pts: K.xform(pts, at, deg)
    s = r.s
    if flame:
        x, y = h_([(0.5, -12)])[0]
        fire(s, x, y, flame, t, lean, 8.5)
    for x0, x1, base in ((-7.4, -3.4, 2), (1.6, 5.6, 2)):                                       # the far side
        r.block(h_([(x0, -17), (x1, -17), (x1, -10), (x0, -10)]), STONE, base, 1.2, warm=2.0)
    for x0, x1 in ((-12.4, -7.4), (-3.0, 2.2), (6.8, 12.4)):
        r.block(h_([(x0, -17), (x1, -17.4), (x1, -9.6), (x0, -9.6)]), STONE, 3, 1.5, warm=0)
    r.block(h_([(-13, -11), (13, -11), (11.4, -6.6), (-11.4, -6.6)]), STONE, 3, 1.6, warm=0)     # corbelled ring
    r.block(h_([(-8, 1), (8, 1), (8.6, 5), (6, 8.4), (-4, 8.4), (-8, 6)]), STONE, 2, 2.0, warm=1.3)
    m = r.block(h_([(-10.5, -7.5), (11, -7.5), (12, -3), (10.6, 0.5), (-10, 0.5)]), STONE, 3, 2.4, warm=0)
    r.cut(m, h_([(-9, -3.6), (10.6, -3.6)]), STONE, 1, 4)
    slit = s.poly(h_([(-1, 0.4), (10, 0.4), (9.4, 3.4), (0, 3.4)]))
    a, b, c = C.VISOR[eye]
    s.put(R.dilate(slit) & ~slit & s.alpha, STONE[0])
    s.put(slit, a)
    s.put(slit & ~R.shift(slit, 0, -1), c)
    s.put(slit & s.poly(h_([(4, 0), (8.4, 0), (8.4, 2.4), (4, 2.4)])), b)
    if eye == "hot":
        s.put(s.poly(h_([(8.5, 0.4), (14, -4), (11.6, 1), (10, 3.4)])), EMBER[3])
        s.put(s.poly(h_([(8.4, 0.4), (11.6, -0.8), (10, 2.6)])), EMBER[5])


def near_shoulder(r, at, deg):
    q = lambda pts: K.xform(pts, at, deg, 0.86, 0.92)
    r.block(q([(-13, 0), (11, -1), (9, 9), (-9, 10), (-14, 6)]), STONE, 2, 2.0)
    m = r.block(q([(-11, -13), (-4, -18), (6, -18), (13, -12), (15, -2), (-15, -1), (-14, -8)]), STONE, 3, 3.0)
    band = m & r.s.poly(q([(-16, -7), (16, -8), (16, -3.4), (-16, -2.4)]))                      # an iron hoop
    r.s.put(band, IRON[2])
    r.s.put(band & ~R.shift(band, 0, 1), IRON[4])
    r.s.put(band & ~R.shift(band, 0, -1), IRON[1])
    for x, y in q([(-9, -5), (0, -5.6), (9, -6)]):
        r.s.put(r.s.px((x, y)) & band, IRON[5])


def far_shoulder(r, at, deg):
    q = lambda pts: K.xform(pts, at, deg, 0.9, 0.95)
    m = r.block(q([(-9, -9), (3, -11), (10, -6), (12, 1), (9, 8), (-6, 8), (-10, 2)]), SLATE, 3, 2.4)
    band = m & r.s.poly(q([(-12, -3), (14, -4), (14, 0), (-12, 1)]))
    r.s.put(band, IRON[1])
    r.s.put(band & ~R.shift(band, 0, 1), IRON[3])


def leg(r, hip, x, near):
    """Thigh, a fluted shin and the foot: this one takes wide stances, so there is a knee."""
    ramp, base = (STONE, 2) if near else (SLATE, 2)
    ankle = (x, r.floor - 11)
    gap = abs(x - hip[0])
    knee = ((hip[0] + x) / 2 + (1 if x > hip[0] else -1) * min(gap * 0.14, 5), (hip[1] + ankle[1]) / 2 - min(gap * 0.1, 3))
    if gap > 10:
        r.shaft(knee, ankle, 5.6, 5.0, ramp, base)
    d = math.degrees(math.atan2(hip[0] - knee[0], max(knee[1] - hip[1], 1)))
    ll = max(10.0, math.hypot(knee[0] - hip[0], knee[1] - hip[1]) + 4)
    r.block(K.xform([(-7, -3), (6, -3), (7, ll), (-7, ll)], hip, d * (0.6 if gap <= 10 else 0.95)), ramp, base, 2.0, warm=0)
    C.foot(r, x, r.floor, 0, near)


# --- the lamp-post ---------------------------------------------------------------------------------
UP, DN = 72.0, 37.0                         # iron above and below the grip


def post_at(grip, deg, up=UP, dn=DN):
    """(point along the post, 0 = the grip, up positive; how far to the side of it) -> pixel. 0 deg stands upright,
    positive leans forwards."""
    c, sn = C.cos_sin(deg)
    return lambda u, v=0.0: (grip[0] + sn * u + c * v, grip[1] - c * u + sn * v)


def lamp(s, x, y, deg, level, z=1.0):
    """The hanging lantern: cap, glass, foot. (x, y): where its ring hangs."""
    q = lambda pts: K.xform(pts, (x, y), deg, z, z)
    ring = s.poly(q([(-1.2, 0), (1.2, 0), (1.2, 4), (-1.2, 4)]))
    body = s.poly(q([(-5.4, 7), (5.4, 7), (6.4, 9), (4.8, 19), (-4.8, 19), (-6.4, 9)]))
    cap = s.poly(q([(0, 2.4), (3.4, 4.4), (7.4, 8.4), (-7.4, 8.4), (-3.4, 4.4)]))
    foot = s.poly(q([(-5.6, 18.4), (5.6, 18.4), (3.6, 21.6), (0, 23.4), (-3.6, 21.6)]))
    whole = ring | body | cap | foot
    s.put(R.dilate(whole) & ~whole, INK)
    s.put(ring, IRON[3])
    tones = {0: (1, 1, 1), 1: (3, 4, 5), 2: (4, 5, 5), 3: (5, 5, 5)}[level]
    s.put(body, EMBER[tones[0]])
    s.put(s.poly(q([(-3.6, 9), (3.6, 9), (3.2, 18), (-3.2, 18)])) & body, EMBER[tones[1]])
    s.put(s.poly(q([(-1.8, 10.6), (1.8, 10.6), (1.6, 16.6), (-1.6, 16.6)])) & body, EMBER[tones[2]] if level < 2 else WHITE)
    bar = s.line(*q([(-2.9, 8), (-2.5, 19)])) | s.line(*q([(2.9, 8), (2.5, 19)]))
    s.put(bar & body, IRON[1] if level < 3 else IRON[3])
    for m in (cap, foot):
        s.put(m, IRON[2])
        s.put(m & ~R.shift(m, 1, 1), IRON[4])
        s.put(m & ~R.shift(m, -1, -1), IRON[1])


def post(s, grip, deg, swing=0.0, level=1, up=UP, dn=DN, sunk=0.0, z=1.0):
    """Shaft, collars, a spiked foot, and the crook with the lantern; `swing`: how far that hangs off the plumb.
    sunk: how much of the foot is in the floor."""
    p = post_at(grip, deg)
    q = lambda pts: [p(u, v) for u, v in pts]
    bottom = -dn + sunk
    shaft = s.poly(q([(bottom, -2.2), (bottom, 2.2), (up - 6, 1.8), (up - 6, -1.8)]))
    spike = s.poly(q([(-dn + 8, -2.6), (-dn + 8, 2.6), (-dn - 2, 0)])) if not sunk else R.empty(s.w, s.h)
    arc = [(up - 8, 0), (up, -0.4), (up + 7, 3.5), (up + 9, 10), (up + 5.5, 16), (up, 17)]
    crook = s.limb(q(arc), 2.1, 1.4)
    curl = s.limb(q([(up - 9, 0.5), (up - 5, 5), (up + 1, 6.5)]), 1.0, 0.8)
    whole = shaft | spike | crook | curl
    s.put(R.dilate(whole) & ~whole, INK)
    c, sn = C.cos_sin(deg)
    lit = (c, sn) if c >= 0 else (-c, -sn)
    sx = 1 if lit[0] >= 0.5 else 0
    sy = 1 if sx == 0 else 0
    for m in (shaft, spike, crook, curl):
        s.put(m, IRON[2])
        s.put(m & ~R.shift(m, sx, sy), IRON[4])
        s.put(m & ~R.shift(m, -sx, -sy), IRON[1])
    for u, w in ((-dn + 9, 3.8), (-16, 3.4), (17, 3.4), (up - 10, 3.4)):                    # collars
        if u < bottom:
            continue
        m = s.poly(q([(u - 1.6, -w), (u - 1.6, w), (u + 1.6, w), (u + 1.6, -w)]))
        s.put(R.dilate(m) & ~m & ~shaft, INK)
        s.put(m, IRON[3])
        s.put(m & ~R.shift(m, sx, sy), IRON[5])
    x, y = p(up - 1, 17)
    lamp(s, x, y, swing, level, z)
    return x, y


# --- the body --------------------------------------------------------------------------------------
def afterlit(hip=(0, 24), lean=0.0, near=(-40, 42), far=(34, 25), bends=(-1, 1), sh_near=(0, 0), sh_far=(0, 0),
             nod=(0, 0, 0), eye="idle", core=1, power=1.0, door=False, feet=(-13, 14), swell=0.0,
             staff=None, swing=0.0, level=1, both=False, sunk=0.0, grips=(UP, DN), flame=21, t=0, blow=0.0,
             fore=(1.0, 1.0), crack=0, before=None, after=None, raised=False, staff_back=False, near_to=1.0):
    """One frame. Points are (px right of the ground point, px over the floor). near / far: the wrists; staff: the
    post's lean (None: it has none), held in the near fist; both: the far one is on it too."""
    P = lambda q: (CX + q[0], FLOOR - q[1] + 0.0)
    hip = (CX + hip[0], FLOOR - hip[1])
    c, sn = C.cos_sin(lean)

    def T(x, y):
        return hip[0] + x * c - y * sn, hip[1] + x * sn + y * c

    heart = T(-2, -25)
    r = C.Rig(heart, power, W, H)
    s = r.s
    if before:
        before(r, heart)
    fs, ns = T(17, -36), T(-19, -36)
    fs = (fs[0] + sh_far[0], fs[1] + sh_far[1])
    ns = (ns[0] + sh_near[0], ns[1] + sh_near[1])
    nw, fw = P(near), P(far)
    nup, nfo = reach(ns, nw, bends[0], C.FORE * fore[0])
    fup, ffo = reach(fs, fw, bends[1], C.FORE * fore[1])
    grip = (nw[0] + C.down(nfo, 6)[0], nw[1] + C.down(nfo, 6)[1])
    hold = lambda: post(s, grip, staff, swing, level, *grips, sunk=sunk, z=near_to)
    if staff is not None and staff_back:
        hold()
    C.arm(r, fs, fup, ffo, False, fore[1])
    leg(r, (hip[0] + 9, hip[1] + 3), CX + feet[1], False)
    leg(r, (hip[0] - 9, hip[1] + 3), CX + feet[0], True)
    r.block(K.xform(C.PELVIS, hip, lean * 0.4), STONE, 2, 2.0, warm=0)
    s.put(s.poly([T(*p) for p in ((-17, -43), (15, -43), (17, -28), (12, -11), (-13, -11), (-18, -28))]), STONE[0])
    for name, (pts, ramp, base, bevel, warm) in C.TORSO.items():
        if swell and name != "belly":
            pts = [(x + math.copysign(swell, x) * (abs(x) > 13), y - swell * (y < -40)) for x, y in pts]
        r.block([T(*p) for p in pts], ramp, base, bevel, warm=warm or None)
    # what the years had filled in: its courses are lit from within
    lines = [[T(-9, -12), T(8, -12)], [T(-6, -8), T(6, -8)]]
    for ln in lines:
        s.put(s.line(*ln) & s.alpha, EMBER[3 if power < 1.5 else 4])
    if crack:
        C.leak(r, [T(6, -31), T(12, -35), T(14, -41), T(17, -43)], [T(-8, -18), T(-11, -13), T(-7, -9), T(-8, -4)])
    if crack > 1:
        C.leak(r, [T(5, -18), T(9, -13), T(6, -8), T(9, -2), T(6, 4)], [T(-10, -28), T(-16, -31), T(-20, -29)])
    r.lantern(heart[0], heart[1], core, door, broken=crack > 1)
    far_shoulder(r, fs, lean * 0.6)
    h = T(5, -46)
    head(r, (round(h[0] + nod[0]), round(h[1] + nod[1])), nod[2], eye, flame, t, blow)
    if raised:
        near_shoulder(r, ns, lean * 0.6)
    if staff is not None and not staff_back:
        hold()
    C.arm(r, ns, nup, nfo, True, fore[0])
    if both:                                            # the far fist closes over the iron
        C.fist(r, fw, -ffo, False)
    if not raised:
        near_shoulder(r, ns, lean * 0.6)
    if after:
        after(r, heart)
    return r.finish()


# --- animations -----------------------------------------------------------------------------------
IDLE = dict(staff=0.0, near=(-41, 42), far=(34, 25))


def idle():
    """Breathing; the post stands, its lantern swings a beat behind the shoulders, the beacon licks."""
    return [afterlit(t=0, swing=-3, **IDLE),
            afterlit(t=1, swing=0, sh_near=(0, -1), sh_far=(0, -1), nod=(0, -1, 0), swell=0.5, power=1.15, **IDLE),
            afterlit(t=2, swing=4, sh_near=(-1, -2), sh_far=(1, -2), nod=(0, -1, 0), swell=1, core=2, power=1.4,
                     staff=0.0, near=(-41, 42), far=(36, 26)),
            afterlit(t=3, swing=1, swell=0.5, power=1.15, staff=0.0, near=(-41, 42), far=(36, 25))]


# What the light leaves behind it ---------------------------------------------------------------------
def arc_smear(s, cx, y, rx, ry, a0, a1, w, tones=(3, 4, 5)):
    """The lantern's way low round the front: a flat crescent between two angles (0: right, 90: towards the
    viewer, 180: left), thick at its head (a1)."""
    n = 14
    P = lambda a, k: (cx + K.cos(math.radians(a)) * (rx - k * 1.6), y + K.sin(math.radians(a)) * (ry - k * 0.5) - k * 0.2)
    for i, (tone, k) in enumerate(zip(tones, (1.0, 0.62, 0.26))):
        outer, inner = [], []
        for j in range(n + 1):
            a = a0 + (a1 - a0) * j / n
            outer.append(P(a, 0.3 * i))
            inner.append(P(a, 0.3 * i + w * k * (j / n) ** 0.8))
        s.put(s.poly(outer + inner[::-1]), EMBER[tone])


def sparks(s, pts, tone=4):
    for x, y, n in pts:
        s.put(s.rect(x, y, x + n - 1, y + n - 1), EMBER[tone])


def dust(s, x, y, k, way):
    """A puff the floor gives: two lobes, warm below."""
    m = s.ell(x, y - 3 * k, 5 * k, 3.6 * k) | s.ell(x + way * 6 * k, y - 2 * k, 4 * k, 2.6 * k)
    s.put(R.dilate(m) & ~m & ~s.alpha, STONE[1])
    s.put(m, STONE[4])
    s.put(m & ~R.shift(m, 0, -2), STONE[3])


def teeth(s, pts, tone, heart):
    """Light bursting out of the joints of the floor, both ways: (distance, height, half width) of each tongue,
    leaning outwards."""
    y = FLOOR + 1
    for way in (-1, 1):
        q = lambda x, v: (CX + 2 + way * x, y - v)
        for d, h, w in pts:
            s.put(s.poly([q(d - w, 0), q(d + w * 0.45, h), q(d + w, 0)]), EMBER[tone])
            s.put(s.poly([q(d - w * 0.55, 0), q(d + w * 0.3, h * 0.6), q(d + w * 0.6, 0)]), EMBER[heart])


def low_wind(t, swing, hip, lean, near, far, staff, nod, core, power, level, grips, feet=(-22, 24)):
    return afterlit(t=t, hip=hip, lean=lean, near=near, far=far, staff=staff, swing=swing, nod=nod, feet=feet, core=core,
                    power=power, level=level, grips=grips, both=True, eye="hot" if t else "idle", blow=3.0)


def reap_windup():
    """Hips and shoulders go back first, the post drops behind them; held: wound up low, the lantern white a hand
    over the floor."""
    return [low_wind(0, 14, (-3, 22), -5, (-38, 42), (-6, 44), -34, (1, 0, 0), 1, 1.2, 1, (70, 32), (-17, 17)),
            low_wind(1, 30, (-9, 17), -15, (-44, 34), (-22, 40), -80, (4, 1, 5), 2, 1.4, 2, (60, 34), (-20, 22)),
            low_wind(2, 2, (-12, 13), -21, (-48, 24), (-29, 33), -99, (7, 3, 12), 3, 1.7, 3, (58, 34), (-24, 24))]


def reap():
    def first(r, heart):
        arc_smear(r.s, CX - 14, FLOOR - 10, 92, 9, 182, 120, 7)

    def mid(r, heart):
        arc_smear(r.s, CX - 6, FLOOR - 13, 98, 12, 178, 78, 12)
        sparks(r.s, ((CX - 62, FLOOR - 6, 2), (CX - 40, FLOOR - 15, 1)))

    def full(r, heart):
        arc_smear(r.s, CX + 2, FLOOR - 12, 112, 12, 132, 4, 11)
        sparks(r.s, ((CX + 70, FLOOR - 24, 2), (CX + 96, FLOOR - 30, 2), (CX + 30, FLOOR - 4, 2)))

    def after(r, heart):
        arc_smear(r.s, CX + 4, FLOOR - 14, 112, 11, 70, 10, 4, (2, 3, 4))
        sparks(r.s, ((CX + 104, FLOOR - 52, 2), (CX + 88, FLOOR - 66, 1), (CX + 110, FLOOR - 34, 1), (CX + 60, FLOOR - 18, 1)))

    def clank(r, heart):
        dust(r.s, CX + 92, FLOOR, 0.9, 1)

    hot = dict(both=True, eye="hot")
    return [afterlit(t=0, hip=(-4, 14), lean=-8, near=(-42, 26), far=(-18, 34), staff=-112, swing=-40, nod=(6, 3, 8), feet=(-24, 24),
                     core=3, power=1.7, level=3, grips=(52, 30), after=first, blow=-4, **hot),
            # the iron comes round towards the viewer: short, and under the hands
            afterlit(t=1, hip=(5, 13), lean=8, near=(6, 43), far=(26, 42), staff=116, swing=-34, nod=(5, 3, 6), feet=(-24, 26),
                     core=4, power=2, level=3, grips=(16, 26), near_to=1.25, before=mid, blow=-7, **hot),
            afterlit(t=2, hip=(13, 14), lean=24, near=(24, 37), far=(42, 37), staff=86, swing=-62, nod=(5, 3, 10), feet=(-26, 30),
                     core=4, power=2, level=3, grips=(60, 44), after=full, blow=-9, sh_near=(5, 2), **hot),
            # further than it meant to
            afterlit(t=3, hip=(16, 16), lean=27, near=(29, 42), far=(46, 41), staff=72, swing=-74, nod=(6, 3, 13), feet=(-26, 31),
                     core=3, power=1.7, level=2, grips=(58, 46), after=after, blow=-4, sh_near=(5, 1), **hot),
            afterlit(t=0, hip=(13, 13), lean=24, near=(24, 38), far=(41, 39), staff=80, swing=16, nod=(6, 5, 16), feet=(-25, 30),
                     core=2, power=1.4, level=1, grips=(54, 46), after=clank, blow=5, **hot),
            afterlit(t=1, hip=(12, 12), lean=22, near=(23, 36), far=(40, 37), staff=80, swing=-4, nod=(6, 6, 18), feet=(-25, 30),
                     core=1, power=1.2, level=1, grips=(54, 46), both=True, eye="dim", blow=1),
            afterlit(t=2, hip=(4, 18), lean=6, near=(-8, 38), far=(22, 40), staff=58, swing=26, nod=(3, 2, 5), feet=(-20, 22),
                     grips=(62, 38), both=True, blow=-3),
            afterlit(t=3, hip=(0, 23), lean=-2, near=(-36, 42), far=(30, 30), staff=10, swing=16, nod=(0, 0, -2), feet=(-15, 16),
                     blow=2)]


def plant_windup():
    """It gathers the iron in, sinks, and stands up under it: held as tall as it can be, the spike over the floor."""
    return [afterlit(t=0, hip=(0, 16), lean=7, near=(-15, 42), far=(14, 37), bends=(-1, 1), staff=5, swing=-6, both=True, raised=True,
                     grips=(60, 38), nod=(1, 3, 9), feet=(-17, 18), blow=1),
            afterlit(t=1, hip=(0, 27), lean=-2, near=(-9, 82), far=(12, 73), staff=2, swing=9, both=True, eye="hot", raised=True,
                     core=2, power=1.4, level=2, grips=(48, 54), nod=(0, 0, -5), sh_near=(4, -5), sh_far=(-2, -4), blow=-3),
            afterlit(t=2, hip=(0, 31), lean=-6, near=(-13, 97), far=(10, 88), staff=-2, swing=-3, both=True, eye="hot", raised=True,
                     core=3, power=1.7, level=3, grips=(36, 66), nod=(0, -1, -11), sh_near=(4, -8), sh_far=(-2, -7), blow=0)]


def plant():
    def fall(r, heart):
        s = r.s
        for x, h, w in ((CX - 16, 46, 1), (CX + 10, 52, 1)):
            s.put(s.rect(x, FLOOR - 96, x + w, FLOOR - 96 + h) & ~s.alpha, EMBER[3])

    def struck(r, heart):
        s, y = r.s, FLOOR + 1
        teeth(s, ((6, 13, 7), (17, 20, 9), (32, 26, 11), (48, 15, 9), (62, 9, 9), (76, 5, 9)), 3, 5)
        for a in ((CX - 40, FLOOR - 22, 3.8, 20), (CX + 44, FLOOR - 26, 3.4, 50), (CX - 56, FLOOR - 9, 2.6, 10), (CX + 60, FLOOR - 11, 2.8, 70)):
            C.chunk(r, *a)

    def runs(pts, tones):
        return lambda r, heart: teeth(r.s, pts, *tones)

    grip = dict(staff=0, both=True, raised=False, feet=(-25, 26), sunk=9.0, grips=(66, 40))
    return [afterlit(t=3, hip=(0, 24), lean=2, near=(-9, 78), far=(13, 69), staff=0, both=True, eye="hot", raised=True, core=3, power=1.7,
                     level=3, grips=(46, 62), nod=(1, 2, 2), swing=3, after=fall, blow=0, feet=(-18, 18)),
            afterlit(t=0, hip=(0, 9), lean=12, near=(-7, 36), far=(15, 29), nod=(2, 7, 14), eye="hot", core=4, power=2, level=3, swing=12,
                     sh_near=(0, 5), sh_far=(-2, 5), after=struck, blow=-6, **grip),
            afterlit(t=1, hip=(0, 11), lean=10, near=(-7, 38), far=(15, 31), nod=(2, 6, 12), eye="hot", core=4, power=2, level=3, swing=-16,
                     sh_near=(0, 3), sh_far=(-2, 3), after=runs(((38, 10, 8), (54, 15, 9), (70, 10, 9), (86, 5, 9)), (3, 5)), blow=5, **{**grip, "grips": (66, 42)}),
            afterlit(t=2, hip=(0, 10), lean=11, near=(-7, 37), far=(15, 30), nod=(2, 7, 15), eye="hot", core=3, power=1.7, level=3, swing=9,
                     sh_near=(0, 4), sh_far=(-2, 4), after=runs(((62, 6, 7), (80, 9, 8), (97, 5, 8)), (2, 4)), blow=-2, **{**grip, "grips": (66, 41)}),
            afterlit(t=3, hip=(0, 10), lean=11, near=(-7, 37), far=(15, 30), nod=(2, 7, 15), eye="hot", core=3, power=1.7, level=2, swing=-5,
                     sh_near=(0, 4), sh_far=(-2, 4), after=runs(((90, 5, 7), (106, 4, 7)), (2, 3)), blow=2, **{**grip, "grips": (66, 41)}),
            # its weight on the iron: the opening
            afterlit(t=0, hip=(0, 8), lean=13, near=(-7, 35), far=(15, 28), nod=(2, 9, 19), eye="dim", core=1, power=1.2, level=1, swing=2,
                     sh_near=(0, 6), sh_far=(-2, 6), blow=0, **{**grip, "grips": (66, 39)}),
            afterlit(t=1, hip=(-3, 20), lean=-8, near=(-10, 54), far=(13, 46), staff=-5, both=True, nod=(-1, 1, -4), level=1, swing=-14,
                     grips=(60, 42), feet=(-20, 20), blow=3),
            afterlit(t=2, hip=(0, 24), lean=-2, near=(-34, 46), far=(28, 30), staff=-2, nod=(0, -1, -2), swing=12, grips=(72, 40), blow=-2)]


def slam():
    """The old blow with iron in it: the post across both fists, over the head and down flat."""
    def boom(r, heart):
        for a in ((CX - 41, FLOOR - 23, 4.2, 20), (CX - 52, FLOOR - 41, 3.0, 50), (CX + 62, FLOOR - 46, 3.2, 60),
                  (CX + 48, FLOOR - 63, 2.8, 15), (CX - 10, FLOOR - 73, 2.8, 0)):
            C.chunk(r, *a)
        sparks(r.s, ((CX + 30, FLOOR - 30, 2), (CX - 30, FLOOR - 34, 2), (CX + 70, FLOOR - 16, 2)))

    def settle(r, heart):
        for a in ((CX - 50, FLOOR - 4, 3.8, 40), (CX + 66, FLOOR - 4, 3.8, 60)):
            C.chunk(r, *a)

    return [afterlit(t=0, hip=(-1, 20), lean=-3, near=(-24, 36), far=(26, 38), staff=70, swing=12, both=True, raised=True, nod=(0, 2, 0),
                     grips=(50, 54)),
            afterlit(t=1, hip=(-1, 15), lean=-4, near=(-20, 80), far=(22, 80), staff=90, swing=-4, both=True, raised=True, eye="hot", core=3,
                     power=1.6, level=3, nod=(-1, 4, -6), grips=(48, 50), feet=(-17, 18), sh_near=(1, -4), sh_far=(0, -4), staff_back=False),
            afterlit(t=2, hip=(0, 27), lean=5, near=(6, 74), far=(34, 70), staff=94, swing=30, both=True, raised=True, eye="hot", core=2,
                     power=1.4, level=3, nod=(2, 0, 6), grips=(42, 52), blow=-5),
            afterlit(t=3, hip=(2, 11), lean=12, near=(-12, 10), far=(34, 11), staff=90, swing=-30, both=True, eye="hot", core=4, power=2,
                     level=3, nod=(3, 7, 8), grips=(56, 44), feet=(-18, 18), sh_near=(-3, 5), sh_far=(1, 2), after=boom, blow=-8),
            afterlit(t=0, hip=(2, 13), lean=10, near=(-12, 11), far=(33, 12), staff=90, swing=16, both=True, eye="hot", core=2, power=1.4,
                     level=2, nod=(2, 5, 6), grips=(56, 44), feet=(-18, 18), sh_near=(-3, 4), sh_far=(1, 1), after=settle, blow=4),
            afterlit(t=1, hip=(1, 20), lean=3, near=(-32, 30), far=(32, 26), staff=34, swing=-12, nod=(1, 2, 2), grips=(66, 38))]


def volley():
    """Shutters open, the post planted out at arm's length, clear of the light."""
    def flare(k):
        return lambda r, heart: C.rays(r, heart, [(-4, 6, 24 * k, 4.6), (-48, 6, 10 * k, 2.8), (44, 6, 11 * k, 2.8)])

    wide = dict(eye="hot", door=True, feet=(-17, 18), staff=-7.0, grips=(66, 42), bends=(-1, 1))
    return [afterlit(t=0, hip=(0, 21), lean=3, near=(-34, 42), far=(8, 40), eye="hot", nod=(0, 2, 4), staff=-3.0, swing=-8),
            afterlit(t=1, hip=(0, 22), lean=-5, near=(-52, 48), far=(50, 52), sh_near=(1, -2), sh_far=(1, -1), nod=(0, -1, -8), core=3,
                     power=1.7, swing=10, **wide),
            afterlit(t=2, hip=(-1, 21), lean=-9, near=(-54, 48), far=(50, 56), sh_near=(3, -2), sh_far=(0, -1), nod=(0, 0, -8), core=4,
                     power=2, after=flare(1), swing=16, blow=-5, **wide),
            afterlit(t=3, hip=(0, 22), lean=-7, near=(-53, 48), far=(50, 55), sh_near=(2, -2), sh_far=(0, -1), nod=(0, 0, -6), core=4,
                     power=2, after=flare(0.75), swing=4, blow=-3, **wide),
            afterlit(t=0, hip=(0, 22), lean=-5, near=(-52, 48), far=(50, 53), sh_near=(1, -1), sh_far=(1, 0), nod=(0, 0, -5), core=3,
                     power=1.7, swing=-8, **wide),
            afterlit(t=1, hip=(0, 23), lean=-4, near=(-50, 47), far=(48, 48), nod=(0, 0, -3), core=3, power=1.7, swing=-3, **wide)]


def hurt():
    return [afterlit(t=0, hip=(-1, 22), lean=-10, near=(-44, 48), far=(44, 44), nod=(-2, 1, -12), eye="dim", core=3, power=1.7, crack=1,
                     staff=-20, swing=34, flame=12, blow=6, grips=(66, 40)),
            afterlit(t=1, hip=(-1, 17), lean=6, near=(-36, 36), far=(26, 18), nod=(2, 5, 9), eye="dim", core=2, power=1.4, crack=1, staff=8,
                     swing=-18, flame=9, blow=-3, grips=(66, 34), sh_near=(0, 2))]


def heap(light, power, items, staff, under=None, over=None, core=2, lamp_at=None):
    """The blocks lying loose (coordinates of the old cell), the post wherever it has got to: (x, y, deg, level)."""
    dx, dy = CX - 48, FLOOR - 95
    rig = C.Rig((light[0] + dx, light[1] + dy), power, W, H)
    own = {"near_cap": lambda r, x, y, deg: near_shoulder(r, K.xform([(0, 9)], (x, y), deg)[0], deg),
           "far_cap": lambda r, x, y, deg: far_shoulder(r, K.xform([(0, 1)], (x, y), deg)[0], deg),
           "head": lambda r, x, y, deg: head(r, (x, y), deg, "out", 0)}
    if staff:
        x, y, deg, level, swing = staff
        # (behind the blocks: it goes down beside them)
        post(rig.s, (x + dx, y + dy), deg, swing, level, 72, 37)
    r_items = [(n, x + dx, y + dy, deg) for n, x, y, deg in items]
    return C.pieces(None, power, r_items, under=under, over=over, lamp=core, rig=rig, own=own)


def death():
    dx, dy = CX - 48, FLOOR - 95

    def beams(r, heart):
        C.rays(r, heart, [(-28, 8, 34, 3.2), (24, 8, 30, 2.6), (152, 8, 26, 2.6), (-118, 8, 30, 3.0), (78, 8, 26, 2.6)])

    def burst(r):
        s = r.s
        q = lambda pts: [(x + dx, y + dy) for x, y in pts]
        s.put(s.poly(q([(24, 48), (44, 40), (66, 46), (72, 62), (58, 80), (36, 80), (24, 66)])), EMBER[3])
        s.put(s.poly(q([(30, 52), (46, 45), (62, 52), (62, 66), (50, 76), (38, 74), (30, 64)])), EMBER[5])

    def flying(r):
        for x, y, z, a in ((8, 60, 2.6, 20), (88, 52, 2.8, 50), (36, 40, 2.4, 10), (64, 38, 2.2, 60)):
            C.chunk(r, x + dx, y + dy, z, a)

    def ember(r):
        s = r.s
        s.put(s.px(*[(x + dx, y + dy) for x, y in ((47, 60), (48, 60), (47, 59), (52, 54), (52, 53))]), EMBER[4])

    def last(r):
        s = r.s
        q = lambda pts: [(x + dx, y + dy) for x, y in pts]
        s.put(s.poly(q([(43, 86), (45, 82), (48, 81), (51, 84), (52, 86)])), EMBER[2])
        s.put(s.poly(q([(45, 86), (47, 83), (50, 86)])), EMBER[4])

    f2 = heap((47, 62), 2, [
        ("far_drum", 80, 66, -14), ("far_fist", 83, 84, -8), ("far_foot", 64, 88, 0), ("near_foot", 32, 88, 0),
        ("pelvis", 49, 85, 8), ("belly", 53, 77, -14), ("near_slab", 29, 52, -12), ("far_slab", 66, 50, 14), ("collar", 49, 45, 7),
        ("lantern", 46, 61, 0), ("far_cap", 77, 48, 22), ("head", 57, 34, 16), ("near_drum", 15, 66, 14), ("near_fist", 14, 84, 10),
        ("near_cap", 19, 46, -16)], (2, 58, -24, 3, 30), burst, None, 3)
    f3 = heap((46, 74), 1.6, [
        ("far_drum", 82, 78, -52), ("far_foot", 68, 87, 12), ("near_foot", 28, 87, -8), ("pelvis", 48, 89, 0),
        ("collar", 38, 58, -38), ("far_slab", 62, 62, 40), ("belly", 58, 80, -24), ("lantern", 46, 74, 0), ("far_cap", 80, 60, 50),
        ("near_drum", 17, 77, 50), ("near_fist", 17, 83, 72), ("head", 62, 48, 52), ("near_cap", 20, 62, -34)], (-4, 74, -58, 2, 40), None,
        flying, 2)
    f4 = heap((48, 80), 1.3, [
        ("far_drum", 64, 78, -70), ("near_foot", 25, 85, -90), ("collar", 40, 71, -16), ("far_foot", 79, 84, 90), ("near_cap", 25, 74, -14),
        ("far_cap", 68, 81, 16), ("near_fist", 15, 83, 86), ("lantern", 47, 80, 0), ("pelvis", 34, 88, 5), ("belly", 51, 91, -2),
        ("head", 80, 78, 10)], (6, 91, -91, 1, -84), None, ember, 1)
    f5 = heap((48, 82), 0.8, [
        ("far_drum", 64, 80, -74), ("near_foot", 25, 85, -90), ("collar", 40, 74, -9), ("far_foot", 79, 84, 90), ("near_cap", 25, 77, -9),
        ("far_cap", 68, 84, 20), ("near_fist", 15, 83, 90), ("lantern", 47, 82, 0), ("pelvis", 34, 89, 3), ("belly", 51, 91, 0),
        ("head", 80, 80, 14)], (6, 92, -90, 0, -90), None, last, 0)
    return [afterlit(t=0, hip=(-2, 22), lean=-9, near=(-46, 50), far=(42, 36), nod=(-1, 1, -12), eye="hot", core=4, power=2, crack=2,
                     after=beams, staff=-14, swing=30, level=3, blow=6, grips=(68, 40)),
            afterlit(t=1, hip=(0, 10), lean=8, near=(-38, 28), far=(28, 12), sh_near=(-3, 3), nod=(2, 7, 14), eye="dim", core=3, power=1.7,
                     crack=2, feet=(-18, 18), staff=-8, swing=-20, level=3, flame=7, grips=(68, 30)),
            f2, f3, f4, f5]


def sheet():
    return dict(zip(("idle", "hurt", "reap_windup", "reap", "plant_windup", "plant", "slam", "volley", "death"),
                    (idle(), hurt(), reap_windup(), reap(), plant_windup(), plant(), slam(), volley(), death())))


# --- what it lights -------------------------------------------------------------------------------
def street_lamp():
    """A lamp of light out of the floor, 48x88, ground on the bottom row; the danger is the middle 20 px, 62 high.
    Warning: the joint cracks open wider and wider and the spill shows how wide; then it stands up at once, blooms at
    the top, burns and sinks."""
    w, h, cx, y = 48, 88, 24, 88
    warn, flare = [], []
    for f in range(4):
        s = K.Spr(w, h)
        k = (0.45, 0.7, 0.9, 1.0)[f]
        s.put(s.rect(cx - 11, y - 3, cx + 10, y - 1), EMBER[0])
        s.put(s.rect(round(cx - 10 * k), y - 2, round(cx + 10 * k) - 1, y - 1), EMBER[3])
        s.put(s.rect(round(cx - 6 * k), y - 1, round(cx + 6 * k) - 1, y - 1), EMBER[5])
        for side in (-1, 1):                            # how wide, and that it goes up
            x = cx + (9 if side > 0 else -10)
            n = (4, 7, 10, 13)[f]
            s.put(s.rect(x - 1, y - n - 1, x + 1, y - 2), EMBER[0])
            s.put(s.rect(x, y - n, x, y - 2), EMBER[3 if f < 3 else 4])
        for j, (dx, up) in enumerate(((-4, 10), (3, 17), (0, 26))[:f]):                     # sparks that go ahead
            s.put(s.rect(cx + dx, y - up - 4 * f, cx + dx + 1, y - up - 4 * f + 2), EMBER[4])
        warn.append(s)
    shapes = ((30, 9, 0, 0), (66, 10.5, 1, 3), (71, 9.5, 1, 3), (67, 9, 1, 3), (68, 8.5, 1, 2), (66, 7, 1, 2), (58, 4, 1, 1), (34, 1.5, 0, 0))
    for f, (tall, wide, bloom, hot) in enumerate(shapes):
        s = K.Spr(w, h)
        j = (-1) ** f
        base = [(cx - wide - 2, y), (cx - wide, y - 7), (cx - wide * 0.82 + 0.6 * j, y - tall * 0.5), (cx - wide * 0.5, y - tall + 6),
                (cx, y - tall - (4 if f < 2 else 0)), (cx + wide * 0.5, y - tall + 6), (cx + wide * 0.82 + 0.6 * j, y - tall * 0.5),
                (cx + wide, y - 7), (cx + wide + 2, y)]
        inner = lambda k: [(cx + (x - cx) * k, y - (y - yy) * (0.9 + 0.1 * k)) for x, yy in base]
        s.put(s.poly(base), EMBER[3 if f < 6 else 2])
        s.put(s.poly(inner(0.66)), EMBER[4 if f < 6 else 3])
        if hot:
            s.put(s.poly(inner(0.34)), EMBER[5])
        if bloom:                                       # the lantern it was once: two wings of light and a cap
            t_ = y - tall + 9
            r_ = 11 if f < 5 else 8
            lampp = s.poly([(cx - r_ * 0.7, t_ - 9), (cx + r_ * 0.7, t_ - 9), (cx + r_, t_ - 5), (cx + r_ * 0.6, t_ + 9), (cx - r_ * 0.6, t_ + 9), (cx - r_, t_ - 5)])
            s.put(R.dilate(lampp) & ~lampp, EMBER[3 if f < 6 else 2])
            s.put(lampp, EMBER[4 if f < 6 else 3])
            s.put(s.poly([(cx - r_ * 0.42, t_ - 5), (cx + r_ * 0.42, t_ - 5), (cx + r_ * 0.3, t_ + 6), (cx - r_ * 0.3, t_ + 6)]),
                  WHITE if f < 5 else EMBER[5])
            for x in (-0.55, 0.55):
                s.put(s.line((cx + x * r_ - 0.5, t_ - 6), (cx + x * r_ * 0.8 - 0.5, t_ + 7)), EMBER[2])
            s.put(s.poly([(cx - r_ - 1, t_ - 7), (cx, t_ - 14), (cx + r_ + 1, t_ - 7)]), EMBER[3])
        for n, (dx, up) in enumerate(((-15, 20), (13, 34), (-13, 48), (15, 58))):
            if 1 <= f <= 6:
                yy = y - up - 3 * f
                s.put(s.rect(cx + dx, yy, cx + dx + 1, yy + 1), EMBER[4 if f < 4 else 3])
        flare.append(s)
    return {"warn": warn, "flare": flare}


ENEMIES = {"colossus_afterlit": sheet}
ENEMY_FX = {"afterlit_lamp": street_lamp}
ENEMY_GLOW = {"colossus_afterlit": C.glow}
