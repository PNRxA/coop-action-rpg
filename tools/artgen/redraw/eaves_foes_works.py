"""Foes of the Eaves (act 7), second half: Castor (a footstool that charges on its wheels), Pincushion (swells, and its
pins fly), Quarterjack (a clock's iron bellman). See redraw/eaves_foes.py."""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .eaves_foes_kit import BEAT, BONE, COAT, DUST, INK, HIDE, IRON, LINEN, SOOT, TICK, TIN, VELVET, WALNUT, E, cw, glow_overlay, ik, local, pol, rows
from .foe_kit import enliven, keyed, told


# --- Castor (56x48, box 30x26) ----------------------------------------------------------------------
def _tassel(p, a, b, col=TICK):
    """A tassel on its cord: a knot and a skirt of threads hanging from a to b."""
    p.ball(a[0], a[1], 1.7, 1.7, BONE)
    d = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
    l = math.hypot(b[0] - a[0], b[1] - a[1])
    q = local(a, d)
    m = p.poly(q((1, -1.2), (l, -2.8), (l + 0.6, 0), (l, 2.8), (1, 1.2)))
    p.form(m, col, 0.10, radius=2)
    for v in (-1.2, 1.0):
        p.put(p.line(*q((2.5, v * 0.6), (l, v * 1.3))) & m, col[2])


def castor(x=28.0, y=31.0, deg=0.0, sx=1.0, sy=1.0, legs=((-10.5, 0, 0), (10.5, 0, 0), (-5.5, 0, 0), (6.5, 0, 0)), turn=0.0, hot=0.4, shut=False, ears=(0.0, 0.0), streak=0, f=0,
           dust=0.0, look=0.0, flip=False, off=-1, wheel=None, tag="castor"):
    """(x, y): middle of the seat; legs: near back, near front, far back, far front as (x, height of its wheel off the
    floor, turn of the leg); ears: how the two tassels swing (degrees); flip: lying on its back;
    off: the leg that has lost its wheel, wheel: where that is (x, height of its hub, turn; lying flat below 1)."""
    p = E(56, 48)
    fl = 47.0
    q = local((x, y), deg, sx, sy)
    for k in range(streak):                                    # air behind a run
        yy = y - 8 + k * 6
        n = 7 + int(5 * R.hash01(k, f, 2))
        e = x - 19 - 3 * R.hash01(k, f, 9)
        p.put((p.line((e - n, yy), (e, yy)) | p.line((e - n + 3, yy + 1), (e, yy + 1))) & p.box(), DUST[5 if k % 2 else 4])
    far, near = [], []
    for i, (lx, up, ld) in enumerate(legs):
        root = q((lx * 0.84, 4))[0]
        if flip:
            hub = cw(root, -90 + ld, 9.5)
        else:
            hub = (x + lx, fl - 3.0 - up)
        (far if i > 1 else near).append((root, hub, i > 1, i != off))
    for root, hub, back, on in far + near:
        rm = {**WALNUT, 6: WALNUT[4], 5: WALNUT[3], 4: WALNUT[2]} if back else WALNUT
        p.limb(root, (root[0] + (hub[0] - root[0]) * 0.72, root[1] + (hub[1] - root[1]) * 0.72), 3.0, 1.7, rm)
        if on:
            p.castor(hub[0], hub[1], 2.8, turn + (45 if back else 0), back)
        else:
            p.ball(hub[0] - 0.6, hub[1] - 1.0, 1.5, 1.4, TIN)
    # the frame of the seat and the skirt with its fringe
    rail = p.poly(q((-15, 0), (15.4, 0), (15.4, 5), (12, 6.4), (6, 5), (0, 6.2), (-6, 5), (-12, 6.4), (-15, 5)))
    p.form(rail, WALNUT, 0.02, radius=3)
    # cushion: stuffed high, buttoned down in the middle
    a, b = q((-15.6, -5.6), (15.8, -6.0))
    top = p.blob(q((-15.8, 0.6), (-17.0, -4.6), (-14.4, -10.0), (-7.4, -12.8), (0, -12.0), (7.6, -13.2), (14.6, -10.2), (17.4, -4.8), (16.2, 0.6), (8, 1.6), (0, 1.2), (-8, 1.6)))
    p.form(top, HIDE, 0.0, cuts=(0.25, 0.46, 0.75, 0.96))
    for u0, u1 in (((0, -8.6), (-15, -4.0)), ((0, -8.6), (-5.6, 1.0)), ((0, -8.6), (6.4, 1.0)), ((0, -8.6), (-6, -13)), ((0, -8.6), (6, -13))):
        c, d = q(u0, u1)
        l = p.line(c, d) & R.erode(top)
        p.put(l, HIDE[2])
        p.put(R.shift(l, 1, 0) & R.erode(top) & ~l, HIDE[5] if u0[0] <= u1[0] else HIDE[4])
    c = q((0, -8.6))[0]
    p.button(c[0], c[1], 2.0)
    pipe = np.zeros_like(top)
    P_ = K.spline(q((-15.8, 0.8), (-8, 1.8), (0, 1.4), (8, 1.8), (16.2, 0.8)), False, 5)
    for c, d in zip(P_, P_[1:]):
        pipe |= p.line(c, d)
    p.put(pipe, BONE[3])
    # a face between cushion and rail
    s = p.poly(q((3.4, -6.6), (16.2, -6.6), (16.8, -2.6), (15, -0.8), (4.4, -0.8), (2.4, -3.0))) & R.erode(top)
    p.put(s, SOOT[2])
    for u in (6.2, 12.0):
        e = q((u + look, -3.8))[0]
        p.eye(e[0] - 1, e[1] - 1, hot, shut=shut)
    if not shut and hot >= 0.6:                                # brows down
        c, d, e_, g = q((4.4, -7.4), (8.4, -5.8), (11.4, -5.8), (16.4, -7.6))
        p.put((p.line(c, d) | p.line(e_, g)) & top, HIDE[5])
    for i, (u, v, a0) in enumerate(((-15.4, -9.6, 118), (15.0, -9.8, 62))):
        c = q((u, v))[0]
        _tassel(p, c, pol(c, a0 + deg + ears[i], 7.4))
    if wheel:
        wx, wy, wt = wheel
        if wy >= 1:
            p.castor(wx, fl - wy, 2.8, wt)
        else:                                                  # on its side
            m = p.ell(wx, fl - 1.6, 3.2, 1.5)
            p.ring(m)
            p.put(m, TIN[3])
            p.put(p.ell(wx, fl - 2.1, 2.4, 0.9), TIN[5])
    p.puffs(x, fl, dust, f, 8, 12)
    return p.done(True, tag)


def castor_frames():
    B = keyed(castor)
    w8 = lambda f, d=0.0, a=1.0: K.wave(f, 8, d, a)  # noqa: E731
    idle = [B(y=31.4 - 0.4 * w8(f, 0.25), sy=0.985 + 0.015 * w8(f, 0.25), sx=1.01 - 0.01 * w8(f, 0.25), ears=(w8(f, 0.2, 5), w8(f, 0.3, 5)), f=f, shut=f == 6) for f in range(8)]
    walk = [B(x=28, y=31 - 0.6 * abs(w8(f)), deg=2 * w8(f), turn=f * 22.5, ears=(8 + 7 * w8(f), 8 + 7 * w8(f, 0.1)), f=f) for f in range(8)]
    windup = [B(x=26, y=32, deg=-3, turn=-20, hot=0.6, ears=(-10, -10)),
              B(x=24, y=33.4, deg=6, sx=1.02, sy=0.95, turn=-60, hot=0.8, legs=((-11, 0, 0), (13, 0, 0), (-7, 0, 0), (9, 0, 0)), ears=(-24, -40), dust=0.2),
              B(x=21, y=31.5, deg=20, sx=1.0, sy=0.95, turn=-100, hot=1.0, legs=((-8, 7, 0), (14, 0, 0), (-3, 8, 0), (9, 0, 0)), ears=(70, -150), dust=0.5)]
    run = [B(x=30, y=(30, 29, 30, 31)[f], deg=(6, 4, 6, 8)[f], sx=1.05, sy=0.94, turn=f * 22.5, hot=1.0, ears=(62 + 8 * (f % 2), 96 + 8 * (f % 2)), streak=4, f=f,
             legs=((-13, (0, 1, 0, 0)[f], 0), (9, (0, 0, 1, 0)[f], 0), (-8, 0, 0), (5, 0, 0))) for f in range(4)]
    bounce = [B(x=33, y=29, deg=-6, sx=0.78, sy=1.16, hot=0.0, shut=True, legs=((-7, 3, 0), (10, 5, 0), (-2, 4, 0), (12, 9, 0)), ears=(-80, -60), dust=0.2),
              B(x=27, y=24, deg=-20, sx=0.95, sy=1.03, hot=0.6, legs=((-10, 6, 0), (9, 12, 0), (-5, 7, 0), (6, 13, 0)), ears=(-30, -50), f=1),
              B(x=26, y=30, deg=-4, sx=1.08, sy=0.92, hot=0.6, legs=((-13, 0, 0), (12, 0, 0), (-8, 0, 0), (7, 0, 0)), ears=(20, 20), dust=0.5)]
    # on its back: it paddles, and rocks with it, and the wheels run on
    over = lambda a, f=0, **k: B(**{**dict(x=28, y=33.6, deg=180 + a, flip=True, turn=f * 22.5, hot=0.2, ears=(-95 - a, 95 - a), f=f), **k})  # noqa: E731
    tipped = [over(-7 * w8(f, 0.25), f, shut=f in (3, 4), legs=((10.5, 0, 12 + 9 * w8(f)), (-10.5, 0, -10 + 9 * w8(f, 0.5)), (6, 0, 6 + 9 * w8(f, 0.25)), (-5, 0, -16 + 9 * w8(f, 0.75)))) for f in range(8)]
    tipped_hit = [over(-17, shut=True, y=32.6, legs=((10.5, 0, 34), (-10.5, 0, -34), (6, 0, 22), (-5, 0, -26)), dust=0.3), over(10, shut=True, legs=((10.5, 0, 20), (-10.5, 0, -18), (6, 0, 12), (-5, 0, -20)))]
    # it throws itself over its own corner, lands on all four, and shakes the dust out
    shake = [over(-30, y=32.4, hot=0.4, legs=((10.5, 0, -14), (-10.5, 0, -30), (6, 0, -20), (-5, 0, -34)), ears=(-60, 120)),
             B(x=24, y=28, deg=-74, sx=0.96, sy=0.98, flip=True, legs=((-10.5, 0, 118), (10.5, 0, 98), (-5.5, 0, 112), (6.5, 0, 102)), ears=(60, 90), hot=0.6, dust=0.3),
             B(x=28, y=32.6, deg=5, sx=1.08, sy=0.90, legs=((-13, 0, 0), (13, 0, 0), (-8, 0, 0), (9, 0, 0)), ears=(-50, -40), shut=True, dust=0.5),
             B(x=27, y=30.4, deg=-5, ears=(60, 40), shut=True, dust=0.8), B(x=28.6, y=30.8, deg=3, ears=(-25, -20), hot=0.5)]
    hurt = [B(x=25, y=29, deg=-16, legs=((-10, 0, 0), (12, 6, 0), (-5, 1, 0), (8, 7, 0)), shut=True, ears=(-40, -60)), B(x=27, y=30, deg=-8, legs=((-10, 0, 0), (11, 2, 0), (-5, 0, 0), (7, 3, 0)), shut=True, ears=(-20, -30))]
    notice = [B(y=32.4, sx=1.05, sy=0.93, shut=True, ears=(10, 10)), B(y=27.6, deg=-9, sx=0.97, sy=1.06, hot=0.8, legs=((-10, 0, 0), (11, 5, 0), (-5, 0, 0), (7, 6, 0)), ears=(-60, -70)), B(y=29.8, deg=-5, hot=0.6, legs=((-10.5, 0, 0), (10.5, 1, 0), (-5.5, 0, 0), (6.5, 2, 0)), ears=(20, 10)), B(y=31.4, hot=0.5, ears=(-8, -6))]
    settle = [B(x=30, y=32.4, deg=8, sy=0.95, legs=((-9, 2, 0), (13, 0, 0), (-4, 3, 0), (9, 0, 0)), ears=(-70, -60), dust=0.3), B(x=27, y=30.6, deg=-5, legs=((-12, 0, 0), (9, 1, 0), (-7, 0, 0), (5, 1, 0)), ears=(30, 26), dust=0.6), B(x=28.4, y=31.2, deg=2, ears=(-12, -10))]
    # one wheel is off and away; it looks after it; then its legs go from under it, all four ways
    done = dict(off=1, shut=True)
    death = told(B, B(x=24, y=27, deg=-26, legs=((-9, 1, 0), (13, 11, 0), (-4, 2, 0), (9, 12, 0)), hot=1.0, ears=(-60, -80)),
                 B(x=26, y=31, deg=7, sy=0.94, legs=((-11, 0, 0), (11, 0, 0), (-6, 0, 0), (7, 0, 0)), off=1, wheel=(42, 9, 40), hot=0.8, ears=(30, 20), dust=0.3),
                 B(x=26, y=32, deg=9, legs=((-11, 0, 0), (11, -1, 0), (-6, 0, 0), (7, 0, 0)), off=1, wheel=(49, 2.8, 130), hot=0.2, look=1.5, ears=(-14, -20)),
                 B(x=26, y=32.4, deg=10, legs=((-11, 0, 0), (11, -1, 0), (-6, 0, 0), (7, 0, 0)), off=1, wheel=(50, 2.8, 150), hot=0.0, look=1.5, ears=(6, 4)),
                 B(x=26, y=36, deg=5, sx=1.03, sy=0.95, legs=((-16, 0, 0), (16, -1, 0), (-12, 0, 0), (12, 0, 0)), wheel=(49, 2.8, 120), ears=(-60, -60), **done),
                 B(x=26, y=40.4, deg=0, sx=1.08, sy=0.80, legs=((-20, 0, 0), (18, -1, 0), (-18, 1, 0), (15, 1, 0)), wheel=(47.6, 2.8, 90), ears=(50, -50), dust=0.3, **done),
                 B(x=26, y=39.6, deg=-1, sx=1.01, sy=0.94, legs=((-20, 0, 0), (18, -1, 0), (-18, 1, 0), (15, 1, 0)), wheel=(48.4, 2.8, 110), ears=(-22, 22), dust=0.7, **done),
                 B(x=26, y=40.2, deg=0, sx=1.04, sy=0.86, legs=((-20, 0, 0), (18, -1, 0), (-18, 1, 0), (15, 1, 0)), wheel=(49, 0.5, 0), ears=(30, -30), **done),
                 B(x=26, y=40.2, deg=0, sx=1.04, sy=0.85, legs=((-20, 0, 0), (18, -1, 0), (-18, 1, 0), (15, 1, 0)), wheel=(49, 0.5, 0), ears=(36, -36), **done))
    return enliven(B, [("idle", idle), ("walk", walk), ("windup", windup), ("run", run), ("bounce", bounce), ("tipped", tipped), ("tipped_hit", tipped_hit), ("shake", shake), ("notice", notice), ("settle", settle), ("hurt", hurt), ("death", death)],
                   28, dict(sx=0.82, legs=((-7.0, 0.0, 0), (8.0, 1.0, 0), (-3.0, 0.0, 0), (4.0, 1.5, 0)), look=-3.5, ears=(-14.0, 14.0)),
                   # it rolls a hand's breadth on by itself, catches itself at it, and rolls back
                   (dict(x=30.0, turn=30.0, deg=1.5, ears=(12.0, 10.0)), dict(x=32.0, turn=62.0, deg=3.0, look=1.5, ears=(14.0, 12.0)), dict(x=32.0, turn=62.0, y=32.2, sy=0.95, deg=-3.0, look=-3.0, ears=(-20.0, -24.0), shut=True), dict(x=29.4, turn=24.0, deg=-2.0, ears=(-10.0, -12.0))),
                   whole=("walk", "run", "tipped", "tipped_hit", "shake", "notice", "settle"), past=1.05, rise=None)


# --- Pincushion (56x48, box 24x22) --------------------------------------------------------------------
PINS = ((-162, 0.92, "t"), (-140, 1.0, "b"), (-118, 0.94, "b"), (-98, 1.04, "t"), (-78, 0.94, "b"), (-57, 1.0, "b"), (-36, 0.92, "t"), (-186, 0.86, "b"))
ORDER = (5, 2, 7, 0, 3, 6, 4, 1)               # which of them stays in longest


def pincushion(x=27.0, y=36.0, r=12.0, sx=1.0, sy=1.0, deg=0.0, pins=5.0, spread=1.0, flat=0.0, hot=0.4, shut=False, nose=8.0, feet=((-5.5, 0), (5.5, 0)), f=0, dust=0.0, leak=0.0,
               flying=0.0, puff=0.0, mouth="line", have=8, loose=(), tag="pincushion"):
    """r: how fat; pins: how far they stand out of it; spread < 1: laid back like fur; flat: gone slack (0..1);
    nose: length of the darning needle it carries; leak: stuffing at the seams; flying: how far the pins have gone;
    have: how many are in it still; loose: those that are not (x, y, turn, head)."""
    p = E(56, 48)
    fl = 47.0
    q = local((x, y), deg, sx, sy)
    rx, ry = r, r * 0.86
    if pins > 0:
        for k, (a, l, h) in enumerate(PINS):
            if ORDER[k] >= have:
                continue
            a = -90 + (a + 90) * spread - (1 - spread) * 40
            w = 2.0 * K.sin(f * math.pi / 2 + k * 1.3) if puff else 0.0
            c, s = K.cos(math.radians(a + w)), K.sin(math.radians(a + w))
            m, e = q((c * rx * 0.8, s * ry * 0.8), (c * (rx + pins * l), s * (ry + pins * l)))
            p.cord([m, e], TIN, tone=6)
            p.ball(e[0], e[1], 1.7, 1.7, TICK if h == "t" else BONE, th=(-1, 0.2, 0.45, 0.80))
    for k in range(8 if flying else 0):
        a = -170 + k * 23
        d = r + 5 + flying
        b, e = cw((x, y), a, d), cw((x, y), a, d + 5)
        p.put((p.line(b, e)) & p.box(), TIN[6])
        p.put((p.line(cw((x, y), a, d - 4), cw((x, y), a, d - 2))) & p.box(), DUST[5])
    for i, (u, up) in enumerate(feet):                          # two felt feet
        a = (x + u, fl - up)
        p.form(p.blob([(a[0] - 3.4, a[1]), (a[0] - 3.2, a[1] - 3.2), (a[0], a[1] - 4.4), (a[0] + 3.8, a[1] - 3.4), (a[0] + 5, a[1] - 1), (a[0] + 4.6, a[1])]), WALNUT, -0.12 if i == 0 else 0.02, radius=3)
    body = p.blob(q(*[(rx * K.cos(math.radians(a)) * (1 + (0.22 * flat if K.sin(math.radians(a)) > 0.3 else 0)), ry * K.sin(math.radians(a)) * (1 - (0.42 * flat if K.sin(math.radians(a)) < 0 else 0))) for a in range(0, 360, 24)]))
    p.form(body, VELVET, -0.05, cuts=(0.25, 0.48, 0.80, 0.975))
    in_ = R.erode(body)
    top = q((0, -ry * (1 - 0.42 * flat) + 1.5))[0]
    for u in (-0.92, -0.45, 0.06, 0.55, 0.96):                 # drawn into segments by its thread
        pts = K.spline([top, *q((u * rx * 0.72, -ry * (0.45 - 0.3 * flat)), (u * rx * 0.95, ry * 0.15), (u * rx * 0.62, ry * 0.92))], False, 5)
        l = np.zeros_like(body)
        for a, b in zip(pts, pts[1:]):
            l |= p.line(a, b)
        p.put(l & in_, VELVET[2])
        p.put(R.shift(l, 1, 0) & in_ & ~l & (R.grid(56, 48)[1] < y), VELVET[5] if u > -0.5 else VELVET[4])
    p.button(top[0], top[1] + 0.6, 2.2)
    for k, (u, v) in enumerate(((-0.62, -0.2), (-0.2, 0.62), (0.5, -0.62))):
        if leak > k * 0.3:                                      # stuffing where a pin was
            c = q((u * rx, v * ry * (1 - 0.3 * flat)))[0]
            m = p.ell(c[0], c[1], 2.6, 2.0)
            p.ring(m, VELVET[1])
            p.put(m, LINEN[5])
            p.put(m & R.shift(m, 0, -1) & ~R.shift(m, 0, 1), LINEN[4])
    # face: dark, two eyes, a stitched mouth, the needle
    ey = 0.02 + 0.25 * flat
    n = q((rx * 0.98, ry * (ey + 0.12)), (rx * 0.98 + nose, ry * (ey + 0.10)))
    g = p.blob(q((0.04 * rx, ry * (ey - 0.16)), (0.34 * rx, ry * (ey - 0.40)), (0.9 * rx, ry * (ey - 0.36)), (1.02 * rx, ry * ey), (0.82 * rx, ry * (ey + 0.28)), (0.24 * rx, ry * (ey + 0.26)))) & in_
    p.put(g, SOOT[2])
    for u in (0.34, 0.76):
        e = q((u * rx, ry * (ey - 0.04)))[0]
        p.eye(e[0] - 1, e[1] - 1, hot, shut=shut)
    a, b = q((0.36 * rx, ry * (ey + 0.50)), (0.80 * rx, ry * (ey + 0.46)))
    if mouth == "line":
        m = p.line(a, b) & in_
        p.put(m, INK)
    elif mouth == "o":
        c = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
        p.put(p.ell(c[0], c[1], 2.0, 2.2) & in_, INK)
    if nose > 0:
        p.limb(n[0], n[1], 1.5, 0.7, {**TIN, 3: TIN[4], 4: TIN[5], 5: TIN[6]})
        p.ball(n[0][0], n[0][1], 2.0, 2.0, BONE)
    for lx, ly, a, h in loose:
        _loose_pin(p, (lx, ly), a, TICK if h == "t" else BONE)
    p.puffs(x, fl, dust, f, 8, 10)
    return p.done(True, tag)


def _loose_pin(p, c, deg, head):
    """One pin on its way to the floor, or lying there."""
    a, b = cw(c, deg, 4), cw(c, deg, -4)
    p.cord([a, b], TIN, tone=6)
    p.ball(b[0], b[1], 1.7, 1.7, head, th=(-1, 0.2, 0.45, 0.80))


def pincushion_frames():
    B = keyed(pincushion)
    w8 = lambda f, d=0.0, a=1.0: K.wave(f, 8, d, a)  # noqa: E731
    idle = [B(y=36.35 - 0.35 * w8(f, 0.25), sx=1 + 0.02 * w8(f), sy=1 - 0.025 * w8(f), pins=5 + 0.4 * w8(f), f=f // 2, shut=f == 6) for f in range(8)]
    walk = []
    for f in range(8):
        a = 2 * math.pi * f / 8
        up = [max(0.0, K.sin(a + d)) * 4 for d in (0, math.pi)]
        st = [K.cos(a + d) * 3 for d in (0, math.pi)]
        walk.append(B(y=35.4 - abs(K.sin(a)) * 1.2, deg=9 * K.sin(a), spread=1 - 0.06 * abs(K.sin(a)), feet=((-5 + st[0], up[0]), (5 + st[1], up[1])), f=f // 2))
    windup = [B(x=25, y=36.4, deg=-8, hot=0.6, nose=8), B(x=22, y=36.6, sx=0.96, deg=-16, hot=0.8, nose=10, spread=0.8, feet=((-5, 0), (7, 0))),
              B(x=18.5, y=36, sx=0.88, sy=1.08, deg=-27, hot=1.0, nose=13, spread=0.62, pins=4, feet=((-5, 0), (11, 3)))]
    jab = [B(x=28, y=36.4, sx=1.16, sy=0.90, deg=8, hot=1.0, nose=13, spread=0.6, pins=4, feet=((-13, 0), (6, 0)), dust=0.2), B(x=30, y=37, sx=1.14, sy=0.92, deg=10, hot=0.6, nose=10.5, spread=0.7, feet=((-11, 0), (5, 0)), dust=0.5),
           B(x=28, y=36.4, sx=1.04, sy=0.98, deg=3, nose=8, spread=0.9)]
    swell = [B(y=36, r=11, sx=1.08, sy=0.88, pins=2, hot=0.0, shut=True, feet=((-6, 0), (6, 0))),
             B(y=33, r=14, pins=6, hot=0.8, puff=1, f=1, feet=((-6, 0), (7, 0)), mouth="o", nose=7),
             B(y=30.4, r=16.4, pins=7.4, hot=1.0, puff=1, f=2, feet=((-6, 0), (7, 0)), mouth="o", nose=6)]
    pins = [B(y=33, r=13, sx=1.14, sy=0.9, pins=0, flying=1, hot=1.0, mouth="o", nose=6, dust=0.2), B(y=35, r=12.5, sx=1.1, sy=0.92, pins=0, flying=7, hot=0.6, leak=0.7, nose=7, dust=0.5),
            B(y=36.6, r=12, sx=1.06, sy=0.96, pins=0, hot=0.2, leak=1.0, flat=0.3, nose=8, dust=0.9)]
    bare = [B(y=37.4 + (0, 0.4, 0.8, 0.4)[f], pins=0, flat=(0.8, 0.9, 1.0, 0.9)[f], sx=1.04 + 0.03 * BEAT[f] / 2, hot=0.0, shut=f in (1, 2), leak=1.0, mouth="o", deg=4, nose=6, f=f, feet=((-8, 0), (8, 0))) for f in range(4)]
    recover = [B(y=37, r=11.6, flat=0.4, pins=1.5, leak=0.4, hot=0.3), B(y=36.4, r=12, flat=0.1, pins=4, hot=0.4, sy=1.04), B(y=36)]
    hurt = [B(x=24, y=35, deg=-22, sx=0.94, sy=1.05, shut=True, mouth="o", feet=((-4, 0), (8, 5))), B(x=26, y=35.6, deg=-10, shut=True, feet=((-5, 0), (7, 2)))]
    recover = told(B, recover[0], 0.5, recover[1], 0.6, recover[2])
    bare_hit = [B(x=26, y=36.4, pins=0, flat=0.5, sx=0.94, sy=1.04, shut=True, leak=1.0, mouth="o", deg=-12, nose=6, feet=((-8, 0), (8, 2))), B(x=26.6, y=37, pins=0, flat=0.7, shut=True, leak=1.0, mouth="o", deg=-4, nose=6, feet=((-8, 0), (8, 0)))]
    notice = [B(y=37, sx=1.06, sy=0.93, pins=4, spread=0.75, shut=True), B(y=33.4, sx=0.95, sy=1.07, pins=7, hot=0.8, spread=1.06, feet=((-5, 0), (6, 1)), mouth="o", nose=9), B(y=35, pins=6.2, hot=0.6, spread=1.03, nose=8.5), B(y=36.2, pins=5.4, hot=0.5)]
    settle = [B(x=29, y=37, sx=1.08, sy=0.93, deg=7, spread=0.8, nose=9, feet=((-9, 0), (6, 0)), dust=0.5), B(x=26.4, y=35.4, sx=0.97, sy=1.04, deg=-4, spread=1.05, pins=5.6), B(y=36.2, sx=1.02, deg=1)]
    # its pins leave it one after another, and with each goes some of its stuffing; the last one stands a little longer
    at = (46, 50, 11, 6, 41, 15, 36)                          # where they come to lie
    ln = lambda n, *more: (*((x, 46.0, (4, -6, 172, 186, -3, 176, 5)[i], "btbtbbt"[i]) for i, x in enumerate(at[:n])), *more)  # noqa: E731
    sad = dict(shut=True, mouth="o")
    death = told(B, B(x=23, y=33, deg=-30, r=13, hot=1.0, mouth="o", feet=((-3, 1), (9, 8))), 0.55, B(y=35.4, r=12.4, sy=1.04, pins=6, hot=0.2, mouth="o", have=7, loose=((41, 27, 50, "b"),)),
                 B(y=36.4, flat=0.25, leak=0.4, pins=4.4, have=5, hot=0.0, mouth="o", loose=((46, 42, 20, "b"), (44, 29, -40, "t"), (11, 33, 140, "b"))),
                 B(y=37.4, flat=0.5, leak=0.7, pins=3.8, have=3, deg=3, nose=7, feet=((-7, 0), (7, 0)), loose=ln(2, (10, 43, 160, "b"), (9, 36, 200, "t"), (38, 34, 30, "b")), **sad),
                 B(y=38.6, flat=0.8, sx=1.06, sy=0.86, leak=1.0, pins=3.4, have=1, deg=4, nose=6, feet=((-9, 0), (9, 0)), loose=ln(5, (16, 40, 150, "b"), (36, 40, 30, "t")), dust=0.2, **sad),
                 B(y=40.0, flat=1.0, sx=1.16, sy=0.70, leak=1.0, pins=3.4, have=1, deg=3, nose=6, feet=((-11, 0), (11, 0)), loose=ln(7), dust=0.6, **sad),
                 B(y=39.6, flat=1.0, sx=1.12, sy=0.75, leak=1.0, pins=3.2, have=1, deg=2, nose=6, feet=((-11, 0), (11, 0)), loose=ln(7), dust=0.9, **sad),
                 B(y=40.2, flat=1.0, sx=1.16, sy=0.68, leak=1.0, pins=0, deg=2, nose=6, feet=((-11, 0), (11, 0)), loose=ln(7, (22, 30, -60, "b")), **sad),
                 B(y=40.2, flat=1.0, sx=1.16, sy=0.68, leak=1.0, pins=0, deg=2, nose=6, feet=((-11, 0), (11, 0)), loose=ln(7, (19, 38, 200, "b")), **sad),
                 B(y=40.2, flat=1.0, sx=1.16, sy=0.68, leak=1.0, pins=0, deg=2, nose=6, feet=((-11, 0), (11, 0)), loose=ln(7, (22, 46.0, 182, "b")), **sad))
    return enliven(B, [("idle", idle), ("walk", walk), ("windup", windup), ("jab", jab), ("swell", swell), ("pins", pins), ("bare", bare), ("bare_hit", bare_hit), ("recover", recover), ("notice", notice), ("settle", settle), ("hurt", hurt), ("death", death)],
                   27, dict(sx=0.95, nose=2.0, feet=((-3.5, 0.0), (4.0, 1.0)), spread=0.94),
                   # a pin itches: it lays them all back, shivers, and they spring up again
                   (dict(deg=-9.0, spread=0.86, nose=9.0), dict(deg=7.0, y=37.0, spread=0.62, pins=4.0, sx=1.05, sy=0.94, shut=True), dict(deg=-3.0, y=35.2, sx=0.96, sy=1.05, pins=7.2, spread=1.08, hot=0.6), dict(y=36.4, pins=4.6)),
                   whole=("walk", "bare_hit", "recover", "notice", "settle"), warns=("swell",), past=1.06, rise=None)


# --- Quarterjack (80x72, box 22x38) ---------------------------------------------------------------------


def _hammer(p, a, d, ln=20.0, grip=6.0, big=1.0):
    """A bell hammer: `a` is the hand, d the direction of the shaft towards its head."""
    b, e = cw(a, d + 180, grip), cw(a, d, ln)
    p.limb(b, e, 1.3, 1.3, WALNUT)
    q = local(e, d + 90)
    h = p.poly(q((-7.4 * big, -3.6 * big), (-5.4 * big, -4.4 * big), (5.4 * big, -4.4 * big), (7.4 * big, -3.6 * big), (7.4 * big, 3.6 * big), (5.4 * big, 4.4 * big), (-5.4 * big, 4.4 * big), (-7.4 * big, 3.6 * big)))
    p.form(h, IRON, 0.06, radius=3)
    for u in (-4.4, 4.4):
        p.put(p.line(*q((u * big, -4 * big), (u * big, 4 * big))) & h, IRON[2])
    p.put(p.line(*q((-1.6, -4 * big), (-1.6, 4 * big))) & h, BONE[3])
    p.put(p.line(*q((1.6, -4 * big), (1.6, 4 * big))) & h, BONE[3])
    return e


def quarterjack(x=36.0, hip=15.0, lean=0.0, feet=((-4.5, 0, 0), (4.5, 0, 0)), near=(8.0, 8.0), far=(6.0, 10.0), ham=None, bend=(1, 1), head=(0.0, 0.0), hot=0.4, shut=False, key=0.0, f=0,
                dust=0.0, smear=None, mouth=0.0, ring=0.0, back=False, lost=None, tag="quarterjack"):
    """hip: height of the hips; near / far: hands from their shoulders; ham: (direction, length) of the hammer in the near
    hand; key: turn of the winding key in its back; smear: (centre, r, a0, a1, w) of a swing; back: the hammer is behind it;
    lost: where its key is when it is out of its back (x, height, turn)."""
    p = E(80, 72)
    fl = 71.0
    o = (x, fl - hip)
    q = local(o, lean)
    sh = q((-1.0, -13.5), (4.6, -13.5))
    if ham and back:
        _hammer(p, (sh[1][0] + near[0], sh[1][1] + near[1]), *ham)
    # key in its back
    k0, k1 = q((-6, -9), (-12.6, -9.6))
    p.limb(k0, k1, 1.3, 1.3, TIN)
    wide = abs(K.cos(math.radians(key))) * 5.0 + 1.2

    def wings(g, w):                                           # of the key, either side of its shank
        for s in (-1, 1):
            c = g((-1.6, s * w * 0.62))[0]
            m = p.ell(c[0], c[1], 2.4, max(1.4, w * 0.62)) & ~p.ell(c[0], c[1], 0.9, max(0.3, w * 0.26))
            p.ring(m)
            p.put(m, TIN[4])
            p.put(m & ~R.shift(m, 0, 1), TIN[6])

    if lost is None:
        wings(lambda u: q((-12.6 + u[0], -9.6 + u[1])), wide)

    def arm(i):
        a = sh[i]
        h = (a[0] + (far, near)[i][0], a[1] + (far, near)[i][1])
        el = ik(a, h, 7.6, 7.6, bend[i])
        rm = {**IRON, 6: IRON[4], 5: IRON[4], 4: IRON[3], 3: IRON[2]} if i == 0 else IRON
        sl = {**COAT, 6: COAT[4], 5: COAT[4], 4: COAT[3]} if i == 0 else COAT
        p.limb(el, h, 1.8, 1.6, rm)
        p.limb(a, el, 3.4, 2.7, sl)
        p.ball(el[0], el[1], 2.0, 2.0, rm)
        p.ball(h[0], h[1], 2.7, 2.6, rm)
        return h

    hands = [None, None]
    hands[0] = arm(0)
    # legs: iron rods with a joint, flat boots
    for i, (fx, up, fd) in enumerate(feet):
        a = q((-2.6 if i == 0 else 3.0, 0))[0]
        an = (x + fx, fl - up - 2.6)
        kn = ik(a, an, 6.6, 6.6, -1)
        rm = {**IRON, 6: IRON[4], 5: IRON[4], 4: IRON[3], 3: IRON[2]} if i == 0 else IRON
        p.limb(a, kn, 2.6, 2.1, rm)
        p.limb(kn, an, 2.1, 1.8, rm)
        p.ball(kn[0], kn[1], 2.2, 2.2, rm)
        g = local((x + fx, fl - up), fd)
        p.form(p.poly(g((-3.2, 0), (-3.0, -4.2), (1.6, -4.4), (5.6, -2.4), (6.0, 0))), rm, 0.0, radius=3)
    # coat: a stiff painted bell, paint gone in patches
    U, V = p.xf(o[0], o[1], lean)
    m = p.poly(q((-6.6, -14.6), (-3, -16.6), (4.4, -16.6), (7.6, -14.6), (7.2, -5), (10.4, 3.0), (9.6, 4.8), (-9.0, 4.8), (-9.8, 3.0), (-6.6, -5)))
    hw = np.interp(V, (-4.8, -3, 5, 14, 17), (10, 10.4, 6.9, 7.2, 4))
    n = np.clip((U - 0.4) / hw, -1, 1)
    p.tone(m, COAT, 0.62 - 0.60 * (n - 0.38) ** 2 - 0.12 * (n < -0.45), th=(0.05, 0.22, 0.50, 0.618))
    p.put(m & (V < -2.6) & (V > -3.7), BONE[3])               # braid along its hem
    for (a, b, rr) in ((-4.6, 1.4, 1.9), (6.6, 10.6, 1.6)):   # iron showing through
        c = q((a, -b))[0]
        p.put(p.ell(c[0], c[1], rr, rr * 0.8) & R.erode(m), IRON[4])
    for v in (12.4, 8.4, 4.4):
        c = q((3.4, -v))[0]
        p.put(p.rect(c[0], c[1], c[0] + 1, c[1] + 1) & m, BONE[5])
        p.put(p.rect(c[0], c[1] + 1, c[0], c[1] + 1) & m, BONE[3])
    belt = m & (np.abs(V - 5.4) < 1.3)
    p.put(belt, IRON[2])
    # head: a tin face under a helmet like a bell
    c = q((1.2 + head[0], -21.6 + head[1]))[0]
    g = local(c, lean + head[0] * 2)
    f_ = p.blob(g((-5.6, -3), (-5.4, 2.6), (-2.6, 5.6), (3.6, 5.8), (6.2, 2.6), (6.4, -3)))
    p.form(f_, TIN, -0.04, cuts=(0.2, 0.42, 0.8, 0.97))
    p.put(p.poly(g((-0.8, -1.6), (7.4, -1.6), (7.2, 2.0), (-0.6, 2.0))) & f_, SOOT[2])
    for u in (1.6, 5.4):
        e = g((u, 0.2))[0]
        p.eye(e[0] - 1, e[1] - 1, hot, shut=shut)
    a, b = g((1.0, 4.0), (5.2, 4.0))
    p.put((p.line(a, b) | (p.line((a[0], a[1] - 1), (b[0], b[1] - 1)) if mouth else p.line(a, a))) & f_, IRON[2])
    hat = p.blob(g((-7.8, -1.4), (-7.6, -3.0), (-5.0, -4.6), (-4.6, -8.0), (-1.6, -11.0), (2.4, -11.0), (5.4, -8.0), (5.8, -4.6), (8.6, -3.0), (8.8, -1.4), (0.5, -2.4)))
    p.form(hat, IRON, 0.04, cuts=(0.22, 0.46, 0.76, 0.95))
    p.put(p.line(*g((-5, -4.8), (6, -4.8))) & hat, BONE[3])
    t = g((0.4, -12.4))[0]
    p.ball(t[0], t[1], 1.7, 1.7, BONE)
    if smear:
        (cx, cy), rr, a0, a1, w = smear
        out, mid, inn = [], [], []
        for i in range(19):
            u = i / 18
            a = a0 + (a1 - a0) * u
            out.append(cw((x + cx, fl - cy), a, rr))
            mid.append(cw((x + cx, fl - cy), a, rr - w * 0.4 * u))
            inn.append(cw((x + cx, fl - cy), a, rr - w * u))
        p.under(p.poly(out + inn[::-1]) & p.box(), DUST[4])
        o_ = p.poly(out + mid[::-1]) & p.box()
        p.put(o_ & np.all(p.rgba == np.array(DUST[4], np.uint8), axis=-1), DUST[6])
    h = (sh[1][0] + near[0], sh[1][1] + near[1])
    if ham and not back:
        _hammer(p, h, *ham)
    arm(1)
    if ring > 0:                                               # the floor rings under it
        e = cw(h, *ham)
        for k, r in enumerate((6, 10)):
            for s in (-1, 1):
                a, b = (e[0] + s * (r + ring * 2), fl - 8 + k), (e[0] + s * (r + 3 + ring * 2), fl - 2)
                p.under(p.line(a, b) & p.box(), DUST[6 if k == 0 else 5])
    if lost:
        g = local((lost[0], fl - lost[1]), lost[2])
        p.limb(*g((0, 0), (6, 0)), 1.3, 1.1, TIN)
        wings(g, 4.2)
    p.puffs(x + (16 if ring else 0), fl, dust, f, 8, 9)
    return p.done(True, tag)


def quarterjack_frames():
    B = keyed(quarterjack)
    w8 = lambda f, d=0.0, a=1.0: K.wave(f, 8, d, a)  # noqa: E731
    # it stands to attention, hammer on its shoulder, the key turning by one tick a frame
    port = dict(near=(2.6, 6.4), ham=(-131, 25), back=True)
    idle = [B(hip=14.7 + 0.3 * w8(f, 0.25), key=f * 22.5, head=(0, 0.3 - 0.3 * w8(f, 0.1)), f=f, shut=f == 6, far=(-2, 12), bend=(1, -1), **port) for f in range(8)]
    walk = []
    for f in range(8):                                         # goose-step: a stiff leg, a stop, the other
        a = 2 * math.pi * f / 8
        up = [max(0.0, K.sin(a + d)) for d in (0, math.pi)]
        st = [K.cos(a + d) * 5.5 for d in (0, math.pi)]
        walk.append(B(hip=15 + 0.8 * abs(K.sin(a)), lean=2, key=f * 22.5, feet=((-0.5 + st[0], up[0] * 6, -up[0] * 26), (0.5 + st[1], up[1] * 6, -up[1] * 26)),
                      far=(-7 * K.cos(a), 11), bend=(-1 if K.cos(a) > 0 else 1, -1), near=(2.6, 6.4 - 0.6 * (f % 4 == 1)), ham=(-131 + 3 * K.sin(2 * a), 25), back=True, f=f))
    # both arms go up over its head in three ticks and stay there
    raise_ = [B(hip=14.6, near=(10, -1), far=(12, 1), ham=(-80, 15), bend=(1, 1), hot=0.6, key=40),
              B(hip=15.4, lean=-3, near=(5, -11), far=(9, -10), ham=(-100, 13), bend=(1, 1), hot=0.8, key=80, head=(0, -0.4)),
              B(hip=16, lean=-6, near=(1, -14.6), far=(5.4, -14.2), ham=(-134, 12), bend=(1, 1), hot=1.0, key=130, head=(0.4, -0.6), feet=((-5.5, 0, 0), (5, 0, 0)), mouth=1)]
    strike = [B(hip=13, lean=16, near=(13, 6), far=(17, 5), ham=(28, 17), hot=1.0, feet=((-8, 0, 0), (7, 0, 0)), smear=((8, 30), 34, -110, 14, 12), key=150, mouth=1, bend=(-1, -1)),
              B(hip=11.4, lean=24, near=(12, 10), far=(16.6, 9), ham=(48, 15), hot=1.0, feet=((-10, 0, 0), (7, 0, 0)), ring=0.6, dust=0.3, key=170, bend=(-1, -1)),
              B(hip=11.8, lean=22, near=(12, 9.6), far=(16.6, 8.8), ham=(48, 15), hot=0.6, feet=((-10, 0, 0), (7, 0, 0)), ring=2.2, dust=0.7, key=170, bend=(-1, -1)),
              B(hip=13.6, lean=12, near=(12, 9), far=(-1, 12), ham=(50, 17), hot=0.4, feet=((-7, 0, 0), (6, 0, 0)), key=180, bend=(1, 1))]
    # leaning far back, the hammer behind it, then shoulder first
    shove_w = [B(x=34, hip=14.6, lean=-5, near=(2, 8), far=(8, 8), ham=(-150, 19), back=True, hot=0.6, key=20, bend=(1, -1)),
               B(x=31, hip=12.6, lean=-14, near=(-1, 9), far=(6, 6), ham=(-172, 17), back=True, hot=0.8, key=0, bend=(1, -1), feet=((-6, 0, 0), (8, 0, 0))),
               B(x=30, hip=11, lean=-24, near=(-2, 9), far=(5, 4), ham=(-188, 15), back=True, hot=1.0, key=-20, bend=(1, -1), feet=((-5, 0, 0), (12, 4, -30)), head=(1.6, 1))]
    shove = [B(x=40, hip=12.6, lean=26, near=(-1, 10), far=(12, 4), ham=(-202, 17), back=True, hot=1.0, feet=((-15, 0, 24), (6, 0, 0)), bend=(-1, -1), dust=0.3, key=60, head=(-1, 1)),
             B(x=42, hip=12.8, lean=18, near=(-1, 10), far=(10, 7), ham=(-194, 17), back=True, hot=0.6, feet=((-12, 0, 10), (6, 0, 0)), bend=(-1, -1), dust=0.7, key=90),
             B(x=39, hip=14.4, lean=6, near=(1, 8), far=(6, 10), ham=(-160, 20), back=True, hot=0.4, key=120)]
    recover = [B(hip=13 - BEAT[f] * 0.4, lean=14 + BEAT[f], near=(9, 11.5), far=(-1, 13), ham=(62, 14.5), hot=0.0, shut=f % 2 == 1, key=(0, 12, 0, -12)[f], head=(0.8, 1.6 + 0.4 * BEAT[f]), f=f, bend=(1, 1), feet=((-6, 0, 0), (5.5, 0, 0))) for f in range(4)]
    hurt = [B(x=33, hip=14.6, lean=-18, near=(9, 0), far=(8, -4), ham=(-40, 15), shut=True, feet=((-3, 0, 0), (9, 5, -30)), head=(-1.4, 0.6), key=60, bend=(1, 1)),
            B(x=34.5, hip=14.6, lean=-9, near=(8, 5), far=(6, 6), ham=(-60, 15), shut=True, feet=((-4, 0, 0), (7, 2, -10)), head=(-0.8, 0.4), key=30)]
    notice = [B(hip=14, head=(0, 1.2), far=(-2, 12), bend=(1, -1), key=20, shut=True, **port), B(hip=16, lean=-5, head=(-0.6, -1.4), far=(8, 2), bend=(1, -1), key=70, hot=0.8, near=(2.6, 5), ham=(-118, 25), back=True, feet=((-4, 1, 10), (4, 1, 10))),
              B(hip=15, lean=-2, head=(0, -0.6), far=(2, 10), bend=(1, -1), key=100, hot=0.6, near=(2.6, 6.4), ham=(-136, 25), back=True), B(hip=14.8, far=(-2, 12), bend=(1, -1), key=110, hot=0.5, **port)]
    settle = [B(x=38, hip=13.4, lean=12, near=(3, 8), far=(8, 9), ham=(-150, 22), back=True, hot=0.4, feet=((-9, 0, 0), (5, 0, 0)), bend=(1, 1), key=100, dust=0.6), B(x=35, hip=15, lean=-4, near=(2.6, 5.6), far=(0, 12), ham=(-124, 25), back=True, bend=(1, -1), key=130, head=(0, -0.4)),
              B(x=36.4, hip=14.6, lean=1, far=(-2, 12), bend=(1, -1), key=150, **port)]
    # run down: it bows once more, tick by tick, and the last of them it doesn't finish. The key has nothing to hold on to
    cane = dict(near=(9, 11.5), ham=(62, 14.5), bend=(1, 1), feet=((-6, 0, 0), (5.5, 0, 0)))
    knees = dict(near=(11, 10), far=(7, 13), ham=(38, 15), bend=(1, 1), feet=((-10, 0, 30), (2, 0, 0)), shut=True)
    death = told(B, B(x=32, hip=15, lean=-26, near=(8, -7), far=(6, -9), ham=(-60, 15), hot=1.0, feet=((-2, 1, 0), (11, 8, -40)), head=(-1.6, 0.4), key=90, mouth=1), 0.5,
                 B(hip=14.4, lean=6, far=(0, 13), key=40, hot=0.6, **cane), B(hip=13.8, lean=13, far=(-1, 13), key=70, hot=0.4, head=(0.4, 0.6), **cane), B(hip=13.8, lean=11, far=(-1, 13), key=62, hot=0.2, head=(0.4, 0.4), **cane),
                 B(hip=13, lean=19, far=(-2, 13), key=86, hot=0.0, head=(0.8, 1.6), **cane), B(hip=13, lean=20, far=(-2, 13), shut=True, head=(1.2, 2.2), lost=(20, 20, 40), **cane),
                 B(hip=8, lean=26, head=(1.4, 2.4), lost=(16, 4, 120), dust=0.2, **knees), B(hip=6.6, lean=33, head=(1.6, 2.8), lost=(13, 7, 200), dust=0.6, **knees), B(hip=7, lean=30, head=(1.6, 2.6), lost=(12, 2.6, 176), dust=0.9, **knees), B(hip=6.8, lean=31, head=(1.6, 2.8), lost=(12, 2.4, 180), **knees), B(hip=6.8, lean=31, head=(1.6, 2.8), lost=(12, 2.4, 180), **knees))
    return enliven(B, [("idle", idle), ("walk", walk), ("raise", raise_), ("strike", strike), ("shove_windup", shove_w), ("shove", shove), ("recover", recover), ("notice", notice), ("settle", settle), ("hurt", hurt), ("death", death)],
                   36, dict(feet=((-2.5, 0.0, 0), (3.0, 1.0, 0)), near=(4.5, 7.0), ham=(-104.0, 25.0), head=(-2.4, 0.0), far=(-4.0, 11.5)),
                   # a hand to its helmet: somebody may be looking up at the clock
                   (dict(head=(-1.4, -0.6), key=30.0), dict(far=(8.0, -3.0), head=(0.6, -1.0), lean=-3.0, key=60.0), dict(far=(7.0, -5.0), head=(0.4, -0.8), lean=-3.0, key=60.0), dict(far=(5.0, 8.0), lean=2.0, head=(0.2, 0.8), key=90.0)),
                   whole=("walk", "notice", "settle"), warns=("raise",), loops=("recover",), past=1.05, rise="recover")


ENEMIES = {"castor": rows(castor_frames), "pincushion": rows(pincushion_frames), "quarterjack": rows(quarterjack_frames)}
ENEMY_GLOW = {k: glow_overlay for k in ENEMIES}
