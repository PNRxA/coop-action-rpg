"""The regular foes of the Plumbless (act 6) and their effect sheets: Thudkin (a plumb bob on two
stone feet), Glintwing (a winged spyglass), Lacuna (a person-shaped hole) and its elite, the Assayer,
Lintelhob (carries a keystone), Lodehulk (a giant of slumped lead), Splicer (a walking bobbin of red
thread). The boss is in redraw/dusk_foes_counterpoise.py, what they share in redraw/dusk_foes_kit.py.

All face right. Ground kinds stand with their soles on the last row but one; the last row is outline.
Every windup row ends in the pose the game holds.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .dusk_foes_kit import (CORD, INK, LEAD, NIGHT, OXBLOOD, PEWTER, PLUM, RIM, RIM_D, S_C, S_D, S_M, S_W, STONE, VOID, D,
                            fade, fall_apart, glow_overlay, ik, local, pol, room, rows)
from .foe_kit import mirrored, mix

BEAT = (0, 1, 2, 1)


# --- Thudkin (56x48, box 22x22) -----------------------------------------------------------------
def _sole(p, x, y, rmp, w=4.6, h=4.6, deg=0.0, bias=0.0):
    """A stone foot: a dressed block with a worn toe. (x, y) is the middle of its sole."""
    q = local((x, y), deg)
    return p.block(q((-w, 0), (-w, -h + 0.6), (-w + 1, -h), (w - 1.4, -h), (w + 0.6, -h + 2), (w + 0.6, 0)), rmp, bias=bias)


def thudkin(x=20.0, y=26.0, deg=0.0, sx=1.0, sy=1.0, feet=((-6.5, 0.0, 0.0), (6.5, 0.0, 0.0)), line="limp", f=0, hot=0.0, eye="open",
            dust=0.0, streak=False, face=0.0, legs=True, pull=3.0, dark=False, tag="thudkin"):
    """(x, y): middle of the bob's widest ring; feet: (x from the middle, height off the floor, turn);
    line: how the cut line on its eyelet hangs, or its points from the eyelet on; pull: how high it is drawn when taut;
    face: how far round its front has turned (0 = ahead, 5 = ours, 12 and more = away); legs: whether the feet are still on."""
    p = room(56, 48, 8, 8)
    fl = 39.0
    q = local((x, y), deg, sx, sy)
    top = q((0, -12.5))[0]
    if streak:
        for k, (dx, l) in enumerate(((-9, 7), (-4, 10), (5, 9), (9, 6))):
            p.put(p.line((x + dx, y - 13 - l), (x + dx, y - 14)), CORD[4 if k % 2 else 5])
    s = BEAT[f % 4]
    pts = {"limp": [top, (top[0] - 2, top[1] - 3), (top[0] - 6, top[1] - 3 + s * 0.5), (top[0] - 9, top[1] + 1 + s), (top[0] - 10 + s * 0.5, top[1] + 5 + s)],
           "taut": [top, (top[0], pull)],
           "trail": [top, (top[0] - 2, top[1] - 4), (top[0] + 1, top[1] - 8), (top[0] - 1, max(2, top[1] - 12))],
           "flop": [top, (top[0] + 4, top[1] - 1), (top[0] + 8, top[1] + 3), (top[0] + 9, top[1] + 8 + s)]}.get(line) if isinstance(line, str) else [top, *((top[0] + u, top[1] + v) for u, v in line)]
    fx, fy, fd = feet[0]
    hip = q((-4, 4), (5, 4))
    for i, (fx, fy, fd) in enumerate(feet):
        far = i == 0
        foot = (x + fx, fl - fy)
        if legs:
            p.limb(hip[i], (foot[0], foot[1] - 3), 2.0, 1.8, NIGHT)
        _sole(p, foot[0], foot[1], NIGHT if far else STONE, deg=fd, bias=-0.06 if far else 0.0)
    if pts:
        p.cord(pts)
        e = pts[-1]
        if line != "taut":
            p.put(p.px(e[0] - 1, e[1] + 1) | p.px(e[0] + 1, e[1] + 1), CORD[4])
    # eyelet, cap, bob
    e = q((0, -11.5))[0]
    p.ring(p.ell(e[0], e[1], 2.9, 2.7))
    p.put(p.ell(e[0], e[1], 2.9, 2.7), PEWTER[5])
    p.put(p.ell(e[0], e[1], 1.2, 1.1), INK)
    body = p.blob(q((-9.5, -5), (-11.2, -1.5), (-9.4, 3.0), (-4.6, 6.4), (-2.0, 10.0), (0, 14.2), (2.0, 10.0), (4.6, 6.4), (9.4, 3.0), (11.2, -1.5), (9.5, -5), (0, -6.5)))
    p.form(body, LEAD, 0.02)
    cap = p.poly(q((-9.8, -3.6), (-9.0, -6.6), (-4.8, -9.8), (4.8, -9.8), (9.0, -6.6), (9.8, -3.6), (5, -2.6), (-5, -2.6)))
    p.form(cap, PEWTER, 0.02, radius=5)
    for a, b in (((-8, 4.0), (8, 4.0)), ((-3, 8.2), (3, 8.2))):          # turned rings round the taper
        g = p.line(*q(a, b)) & body
        p.put(g, LEAD[2])
    tip = body & p.ell(*q((0, 12.6))[0], 3.2, 3.4)
    p.put(tip & p.ell(*q((1, 11.5))[0], 1.4, 2.0), PEWTER[6])
    # the face: a sight slot cut under the cap, two star eyes in it
    if face < 14:
        p.put(p.poly(q(*((u - face, v) for u, v in ((-2.6, -1.8), (9.4, -1.8), (9.8, 0.6), (8.6, 2.6), (-1.6, 2.6))))) & body, INK)
    for u in (0.4 - face, 6.2 - face):
        if abs(u) > 8:
            continue
        ex, ey = q((u, 0.4))[0]
        if eye == "x":
            c = (math.floor(ex), math.floor(ey))
            p.put(p.line((c[0] - 1, c[1] - 1), (c[0] + 1, c[1] + 1)) | p.line((c[0] - 1, c[1] + 1), (c[0] + 1, c[1] - 1)), S_D)
        else:
            p.eye(ex, ey - 1, hot, shut=eye == "shut")
    if eye == "open" and hot < 1 and face < 3:                                            # the cap frowns
        a, b = q((2.8 - face, -2.4), (5.4 - face, -2.4))
        p.put(p.line(a, b), PEWTER[2])
    if dust > 0:
        for k in range(7):
            a = -1 if k % 2 else 1
            xx = x + a * (7 + dust * 7 + (k // 2) * 2.4)
            r = (2.6 - dust * 1.2) * (0.7 + 0.5 * R.hash01(k, f, 3))
            m = p.ell(xx, fl - r * 0.5 - dust * 3 * R.hash01(k, 5), r, r * 0.8) & p.rect(-6, -6, 45, 38)
            p.under(m, STONE[4 if k % 3 else 5])
    if dark:
        p.dull()
    return p.done(True, tag)


def thudkin_frames():
    """How it moves: somebody still has hold of its line, or it thinks so. It stumps along, is hauled up by nothing, drops
    like what it is, and then can't get its point out of the floor."""
    B = thudkin
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    limp = lambda i, n, k=1.0: ((-2, -3), (-6 - 0.5 * k * K.sin(2 * math.pi * i / n - 0.5), -3 + 0.8 * k * K.sin(2 * math.pi * i / n - 0.9)), (-9, 1 + 1.4 * k * K.sin(2 * math.pi * i / n - 1.4)), (-10 + k * K.sin(2 * math.pi * i / n - 2.0), 5 + 1.6 * k * K.sin(2 * math.pi * i / n - 2.0)))  # noqa: E731
    idle = [B(y=25 + breath(i, 6), sy=1 - 0.035 * breath(i, 6), sx=1 + 0.025 * breath(i, 6), line=limp(i, 6)) for i in range(6)]
    # It tries whether it still hangs true: the line stands up, it lets itself swing out, and comes to rest dead plumb.
    idle_look = [B(y=25.6, line=((-2, -4), (-5, -6), (-8, -4), (-10, 0))), B(y=24.6, line=((-1, -5), (-2, -9), (-4, -11), (-7, -10)), eye="shut"), B(y=23.4, sy=1.03, line="taut", pull=-1, eye="shut"), B(x=21.4, y=23.2, deg=-9, sy=1.03, line="taut", pull=-3, eye="shut"), B(x=18.8, y=23.2, deg=8, sy=1.03, line="taut", pull=-3, eye="shut"),
                 B(x=20.6, y=23.2, deg=-4, sy=1.03, line="taut", pull=-3, eye="shut"), B(y=23.2, sy=1.03, line="taut", pull=-3, eye="shut"), B(y=23.2, sy=1.03, line="taut", pull=-3, hot=0.5), B(y=26.4, sx=1.05, sy=0.94, line=((-1, -4), (-3, -7), (-7, -6), (-9, -3))), B(y=25.4, line=limp(2, 6, 1.5))]
    walk = []
    for f in range(8):                              # it stumps along, tipping from foot to foot, the line a step behind
        a = 2 * math.pi * f / 8
        up = [max(0.0, K.sin(a + d)) * 4.5 for d in (0, math.pi)]
        st = [K.cos(a + d) * 3.4 for d in (0, math.pi)]
        late = K.sin(a - 0.9)
        walk.append(B(y=25.4 - abs(K.sin(a)) * 1.8, deg=9 * K.sin(a), sy=1 - 0.05 * max(0, K.cos(2 * a)), feet=((-6 + st[0], up[0], -up[0] * 3), (6 + st[1], up[1], -up[1] * 3)),
                      line=((-2 - late, -3), (-6 - late * 1.6, -3 - late), (-9 - late * 1.6, 1 - late * 1.8), (-10 - late * 2.4, 5 - late * 2.4))))
    turn = [B(y=25.8, face=10, sx=0.98, line=((1, -4), (-1, -7), (-5, -7), (-8, -4))), B(y=24.6, face=7, sx=0.95, feet=((-5, 1, 0), (5, 0, 0)), line=((1, -4), (3, -7), (1, -9), (-3, -9))), B(y=24.6, face=4, sx=0.95, feet=((-5, 0, 0), (5, 1.5, 0)), line=((1, -4), (4, -6), (8, -5), (10, -2))),
            B(y=25.8, face=1.4, line=((-1, -4), (1, -7), (-3, -8), (-6, -6)))]
    notice = [B(y=27, sx=1.06, sy=0.92, feet=((-7, 0, 0), (7, 0, 0)), line=limp(0, 6), eye="shut"), B(y=20.6, sx=0.93, sy=1.08, feet=((-6, 3.4, 10), (6, 3.4, -10)), line=((0, -5), (1, -9), (-1, -12), (1, -15)), hot=0.6),
              B(y=22, sx=0.95, sy=1.05, feet=((-6, 1.6, 6), (6, 1.6, -6)), line=((0, -5), (-1, -9), (1, -12), (-2, -14)), hot=0.6), B(y=26.4, sx=1.05, sy=0.94, line=((-1, -4), (-4, -6), (-7, -4), (-9, -1)))]
    wide = lambda w: ((-w, 0, 0), (w, 0, 0))  # noqa: E731
    windup = [B(y=26.2, sx=1.04, sy=0.95, feet=wide(7), line=((-1, -4), (-3, -8), (-6, -9), (-9, -7)), hot=0.4), B(y=27, sx=1.07, sy=0.90, feet=wide(8), line="taut", pull=3, hot=0.4), B(y=28.2, sx=1.13, sy=0.83, feet=wide(9.4), line="taut", pull=0, hot=0.6),
              B(y=29.2, sx=1.19, sy=0.76, feet=wide(10.6), line="taut", pull=-2, hot=0.6), B(y=30.0, sx=1.25, sy=0.70, feet=wide(11.5), line="taut", pull=-4, hot=1.0), B(y=30.5, sx=1.3, sy=0.66, feet=wide(12.4), line="taut", pull=-5, hot=1.0)]
    leap = [B(y=20, sx=0.82, sy=1.22, deg=8, feet=((-6, 1, 34), (4, 0.4, 24)), line="taut", pull=-5, hot=1.0), B(y=21, sx=0.88, sy=1.14, deg=12, feet=((-7, 5, 40), (4, 3, 34)), line="taut", pull=-5, hot=1.0), B(y=21, sx=0.96, sy=1.04, deg=7, feet=((-8, 10, 34), (7, 9, -6)), line=((-1, -5), (1, -8), (-1, -12), (0, -14)), hot=0.6),
            B(y=21, sx=1.05, sy=0.96, deg=2, feet=((-9, 14, 24), (9, 14, -24)), line=((-2, -3), (-5, -6), (-8, -4), (-11, -5)), hot=0.6), B(y=21.6, sx=0.96, sy=1.06, deg=-3, feet=((-9, 15, 34), (9, 15, -34)), line=((-1, -5), (-3, -8), (-2, -11), (-4, -13)), hot=1.0),
            B(y=23, sx=0.86, sy=1.18, deg=-4, feet=((-8, 17, 44), (9, 18, -44)), line=((-1, -5), (1, -8), (-1, -11), (1, -14)), hot=1.0, streak=True), B(y=23, sx=0.84, sy=1.2, deg=-3, feet=((-8, 18, 48), (9, 18, -48)), line=((1, -5), (-1, -8), (1, -11), (-1, -14)), hot=1.0, streak=True)]
    # In to the rings. It kicks, it thinks, it kicks harder; the third heave has it out.
    stuck = lambda d=0.0, l=(14, 60), r=(14, -60), **k: B(**{"y": 30, "deg": d, "feet": ((-10, *l), (10, *r)), "line": "flop", "eye": "shut", **k})  # noqa: E731
    recover = [stuck(y=31, sx=1.16, sy=0.82, l=(6, 40), r=(6, -40), line=((1, -6), (-1, -9), (2, -11), (1, -14)), dust=0.1, eye="x"), stuck(y=29, sx=0.95, sy=1.05, l=(12, 60), r=(12, -60), line=((3, -4), (6, -5), (9, -2), (11, 2)), dust=0.5), stuck(-3, dust=0.95, f=1, l=(15, 66), r=(13, -56)),
               stuck(-8, l=(11, 46), r=(17, -74), f=2, eye="open"), stuck(8, l=(17, 74), r=(11, -46), f=3, eye="open"), stuck(-8, l=(11, 46), r=(17, -74), f=0, eye="open"), stuck(0, y=30.6, l=(9, 30), r=(9, -30), f=1, eye="shut"),
               stuck(-12, y=29.4, sy=1.05, l=(10, 40), r=(19, -84), f=2, eye="shut"), stuck(12, y=28.4, sy=1.08, l=(19, 84), r=(10, -40), f=3, eye="shut"), B(y=21, sx=0.9, sy=1.1, deg=5, feet=((-8, 6, 20), (8, 7, -20)), line=((0, -5), (2, -8), (5, -9), (8, -7)), dust=0.4), B(y=27.6, sx=1.1, sy=0.88, feet=wide(8), line=((-1, -4), (-4, -6), (-8, -5), (-10, -2)))]
    hurt = [B(x=17, y=23.4, deg=-24, feet=((-4, 0, 0), (9, 6, -34)), line=((2, -4), (6, -7), (10, -7), (14, -9)), eye="x"), B(x=18, y=24.6, deg=-13, feet=((-5, 0, 0), (8, 3, -18)), line=((1, -4), (4, -6), (7, -4), (9, -1)), eye="x"), B(x=19.4, y=26, deg=5, sy=0.95, line=((-1, -4), (-4, -6), (-7, -4), (-9, -1)), eye="shut")]
    hurt_back = [B(x=23, y=23.4, deg=24, feet=((-9, 6, 34), (4, 0, 0)), line=((-4, -4), (-9, -5), (-12, -4), (-15, -5)), eye="x"), B(x=22, y=24.6, deg=13, feet=((-8, 3, 18), (5, 0, 0)), line=((-3, -3), (-7, -4), (-11, -2), (-13, 1)), eye="x"), B(x=20.6, y=26, deg=-5, sy=0.95, line=((0, -4), (2, -7), (-1, -9), (-4, -8)), eye="shut")]
    # Its feet go from under it and it spins on its point, slower and slower, as a top does, until it lies down.
    off = ((-12, 0, 0), (13, 0, 0))
    top = lambda d, face, x=20.0, **k: B(**{"x": x, "y": 24.4, "deg": d, "feet": tuple((u + 20 - x, v, w) for u, v, w in off), "legs": False, "face": face, "eye": "x", **k})  # noqa: E731
    death = [B(x=18, y=21, deg=-26, feet=((-4, 2, 0), (8, 8, -40)), line=((2, -4), (6, -8), (10, -7), (13, -9)), eye="x", hot=1), top(0, 5, y=22, feet=((-9, 3, 40), (10, 4, -50)), line=((0, -5), (4, -7), (8, -6), (11, -8))), top(7, 20, x=21.4, line=((-3, -4), (-8, -5), (-12, -3), (-14, 0))), top(-8, 0, x=18.6, line=((3, -4), (8, -5), (12, -3), (14, 0))),
             top(11, 9, x=22.2, line=((-3, -3), (-7, -3), (-9, 1), (-9, 5))), top(-17, 20, x=16.8, line=((3, -2), (6, 0), (8, 4), (8, 8)), dark=True), top(34, 4, x=22.6, y=26.4, line=((2, -2), (5, 1), (6, 6), (7, 11)), dark=True),
             top(76, 3, x=20.6, y=30, line=((3, 1), (6, 4), (8, 7), (12, 7)), dark=True, dust=0.3), top(72, 3, x=20.6, y=30.2, line=((3, 2), (5, 5), (8, 7), (13, 7)), dark=True)]
    for p, (x, y) in zip(death[5:], ((17, 7), (18, 0), (17, -4))):
        p.mote(x, y)
    return [("idle", idle), ("idle_look", idle_look), ("walk", walk), ("turn", turn), ("notice", notice), ("windup", windup), ("leap", leap), ("recover", recover), ("hurt", hurt), ("hurt_back", hurt_back), ("death", death)]


# --- Glintwing (60x56, centred, box 22x14) ------------------------------------------------------
def _wing(p, root, ang, spread, l, far=False, bias=0.0, ragged=0.0):
    """Three long slate blades fanned from a shoulder. ang: direction of the first (0 = right, 90 = up)."""
    rm = NIGHT if far else STONE
    for k in (2, 1, 0):
        a = ang + k * spread
        ln = l * (1.0, 0.86, 0.66)[k] * (1 - ragged * R.hash01(k, 3))
        tip = pol(root, a, ln)
        n = pol((0, 0), a + 90, 1)
        w = 2.5 - k * 0.3
        mid = pol(root, a, ln * 0.55)
        bow = 1.6
        m = p.poly([(root[0] + n[0] * 1.4, root[1] + n[1] * 1.4), (mid[0] + n[0] * (w + bow), mid[1] + n[1] * (w + bow)), tip,
                    (mid[0] - n[0] * (w - bow), mid[1] - n[1] * (w - bow)), (root[0] - n[0] * 1.4, root[1] - n[1] * 1.4)])
        p.form(m, rm, bias - 0.05 * k, radius=2)
        t = m & p.ell(tip[0], tip[1], ln * 0.24, ln * 0.24)
        if not far:
            p.put(t, STONE[6] if k == 0 else STONE[5])
    p.ball(root[0], root[1], 2.4, 2.4, PEWTER if not far else LEAD)


def glintwing(cx=24.0, cy=25.0, deg=0.0, wing=(130.0, 112.0), spread=15.0, tube=0.0, lens=0.5, lid=0.0, tail=0.0, f=0, wl=21.0, ragged=0.0,
              flash=0.0, sx=1.0, smoke=(), tag="glintwing"):
    """A spyglass that grew wings. tube: how far it is drawn out; lens: 0 dark .. 1 white hot; lid: 0 open .. 1 shut;
    tail: how the plumb weight on its tail cord swings; wing: where the near and the far wing point
    (0 = ahead, 90 = up, 180 = back), spread: how the blades fan out from there, towards the tail;
    sx: how much of its length is to be seen as it comes about."""
    p = room(60, 56, 6, 5)
    q = local((cx, cy), deg, sx)
    _wing(p, q((1, -3))[0], wing[1] - deg, spread, wl * 0.92, True, -0.06, ragged)
    # tail: cord and a tiny bob
    a = q((-9, 1))[0]
    b = (a[0] - 5 - tail * 0.4, a[1] + 5 + tail)
    p.cord([a, (a[0] - 4, a[1] + 1), b])
    bob = p.poly([(b[0] - 2.2, b[1] - 0.5), (b[0] + 2.2, b[1] - 0.5), (b[0] + 2, b[1] + 2), (b[0], b[1] + 5), (b[0] - 2, b[1] + 2)])
    p.form(bob, LEAD, 0.1)
    # the tube: three drawn sections, thick end in front
    e = 4 + tube * 6
    for x0, x1, h, rm in ((-10, -3, 3.4, LEAD), (-6, 3, 4.6, PEWTER), (2, 2 + e, 5.6, LEAD), (1 + e, 5 + e, 6.6, PEWTER)):
        m = p.poly(q((x0, -h), (x1, -h), (x1, h), (x0, h)))
        U, V = p.xf(cx, cy, deg)
        p.tone(m, rm, 0.52 + V / h * 0.42)
        r = m & (U > x1 * sx - 1.6)
        p.put(r & (V > -h * 0.6), rm[6 if rm is PEWTER else 5])
    lx, ly = q((5.4 + e, 0))[0]
    wide = 1 + (1 - sx) * 1.1
    m = p.ell(lx, ly, 2.9 * wide, 5.6, math.radians(deg))
    p.ring(m)
    p.put(m, NIGHT[3])
    if lid < 0.9:
        hh = 1 - lid
        col = (S_D, S_M, S_C, S_W)
        n = 0 if lens < 0.1 else 1 if lens < 0.6 else 2
        p.put(p.ell(lx, ly, 2.2 * wide, 4.4 * hh), col[n])
        p.put(p.ell(lx + 0.4, ly, 1.4 * wide, 2.6 * hh + lens * 1.0), col[min(3, n + 1)])
    if lid > 0:                                       # brass-less lids: two pewter shutters
        U, V = p.xf(lx, ly, deg)
        p.put(m & (np.abs(V) > 5.6 * (1 - lid)), PEWTER[4])
        p.put(m & (np.abs(V) > 5.6 * (1 - lid)) & (V > 2), PEWTER[5])
    if flash > 0:
        for an, l in ((0, 8), (32, 6), (-32, 6), (68, 5), (-68, 5)):
            c = (lx + 1, ly)
            p.put(p.taper(pol(c, an - deg, 2), pol(c, an - deg, 2 + l * flash), 1.0, 0.5) & p.rect(-4, -3, 52, 49), S_C)
        p.put(p.ell(lx + 1.5, ly, 3.4, 3.4), S_W)
    _wing(p, q((-2, -3))[0], wing[0] - deg, spread, wl, False, 0.06, ragged)
    for x, y, r in smoke:
        p.under(p.ell(x, y, r, r * 0.85), STONE[4 if r > 1.5 else 5])
    return p.done(False, tag)


def glintwing_frames():
    """How it moves: an instrument, and vain of it. It draws itself out and pushes itself in, click by click; the wings
    only carry it. When it has shot it is nothing but a tube with something wrong with it."""
    B = glintwing
    wave = lambda i, n, d=0.0: K.sin(2 * math.pi * i / n + d)  # noqa: E731

    def beat(i, n, **k):
        """One beat: slow up, fanned out; quick down, blades together; the body answers, the weight on its tail later."""
        u = i / n
        a = 0.5 + 0.5 * K.cos(2 * math.pi * (u - 0.1 * K.sin(2 * math.pi * u)))           # 1 up .. 0 down
        return B(**{"cy": 24.6 - 1.3 * wave(i, n, -0.6), "wing": (200 - 62 * a, 204 - 90 * a), "spread": 11 + 7 * (0.5 + 0.5 * wave(i, n, 2.4)), "tail": 1 + 1.4 * wave(i, n, -1.9), **k})
    glide = [beat(i, 8) for i in range(8)]
    # It looks itself out to the end, finds nothing, and pushes itself in again.
    look = [beat(0, 9), beat(1, 9, tube=0.35, deg=-3), beat(2, 9, tube=0.35, deg=-3), beat(3, 9, tube=0.8, deg=-6, lens=0.7), beat(4, 9, tube=0.8, deg=4, lens=0.7), beat(5, 9, tube=0.8, deg=9, lid=0.45), beat(6, 9, tube=0.5, deg=3, lid=1.0), beat(7, 9, tube=0.1, lid=1.0), beat(8, 9, lid=0.3)]
    back = lambda p: mirrored(p, 30)  # noqa: E731
    turn = [back(B(sx=0.78, deg=-4, wing=(128, 110), tail=2)), back(B(sx=0.34, wing=(112, 96), spread=10, tail=3)), B(sx=0.34, wing=(114, 98), spread=10, tail=-3, lid=0.5), B(sx=0.8, deg=3, wing=(150, 130), tail=-2)]
    notice = [B(cy=25.6, wing=(188, 196), lid=1.0, tail=0), B(cx=21, cy=22, deg=-9, wing=(118, 98), spread=20, tube=0.55, lens=0.7, tail=-2.4), B(cx=21.6, cy=22.6, deg=-7, wing=(126, 108), spread=19, tube=0.55, lens=0.7, tail=-1), B(cy=24.4, wing=(168, 156), tube=0.1, tail=2)]
    # Wings clap together straight up, and then it comes out click by click, and behind every click the light is whiter.
    windup = [B(cx=23, cy=24, deg=2, wing=(132, 112), spread=15, lens=0.5, tail=1), B(cx=22, deg=3, wing=(112, 96), spread=12, tube=0.3, lens=0.5, tail=3), B(cx=21.4, deg=1, wing=(106, 92), spread=10, tube=0.3, lens=0.5, tail=1.4), B(cx=20.4, deg=2, wing=(100, 88), spread=9, tube=0.65, lens=0.6, tail=3.4),
              B(cx=20, deg=1, wing=(98, 86), spread=8, tube=0.65, lens=0.7, tail=2, lid=0.25), B(cx=19, cy=26, deg=1, wing=(93, 82), spread=7, tube=1.0, lens=0.8, tail=3.6, wl=22), B(cx=19, cy=26, wing=(91, 80), spread=7, tube=1.0, lens=1.0, tail=2.4, wl=22), B(cx=19, cy=26, wing=(90, 79), spread=6, tube=1.06, lens=1.0, tail=3, wl=22, lid=0.2),
              B(cx=18, cy=26, wing=(88, 77), spread=5, tube=1.16, lens=1.0, tail=3.4, wl=23)]
    shoot = [B(cx=18, deg=-6, wing=(126, 108), spread=20, tube=0.35, lens=1.0, flash=1.15, tail=-2, wl=17), B(cx=15, cy=24.4, deg=-13, wing=(146, 126), spread=22, tube=0.0, lens=1.0, flash=0.5, tail=-4.5, wl=18), B(cx=15.6, cy=24, deg=-10, wing=(152, 134), spread=19, lens=0.5, tail=-3, smoke=((31, 20, 2.0), (35, 17, 1.3))),
             B(cx=18, cy=24, deg=-3, wing=(160, 146), lens=0.3, tail=1, smoke=((33, 16, 1.7), (38, 13, 1.0)))]
    # Spent: the front end hangs, the shutter won't stay open, and every few beats the wings remember what they are for.
    sag = lambda i, n, **k: B(**{"cx": 23.4, "cy": 23.4 + 1.2 * wave(i, n), "deg": 25 + 3 * wave(i, n, -1.0), "wing": (240 - 12 * wave(i, n, -0.5), 266 - 12 * wave(i, n, -0.5)), "spread": -13, "lens": 0.0, "lid": 0.62 + 0.2 * wave(i, n, -1.6), "tail": 1 + wave(i, n, -2.0), "wl": 18, **k})  # noqa: E731
    recover = [B(cx=20, cy=23, deg=6, wing=(178, 184), spread=8, lens=0.3, lid=0.3, tail=3, wl=19, smoke=((35, 13, 1.3),)), B(cx=22, cy=24.6, deg=18, wing=(212, 232), spread=-4, lens=0.0, lid=0.8, tail=-2, wl=18)] + \
              [sag(i, 8) if i not in (5, 6) else sag(i, 8, wing=((206, 226), (226, 250))[i - 5], spread=(-4, -10)[i - 5], lid=0.35) for i in range(8)]
    hurt = [B(cx=22.6, cy=23.4, deg=-32, wing=(176, 62), spread=18, lid=0.5, lens=0.0, tail=-4.6, wl=19), B(cx=23.4, cy=24.4, deg=-16, wing=(162, 86), spread=16, lens=0.0, lid=0.4, tail=-1, wl=20), B(cy=25, deg=6, wing=(186, 170), spread=13, lens=0.0, lid=1.0, tail=3)]
    hurt_back = [B(cx=25.6, cy=24.6, deg=28, wing=(120, 168), spread=18, lid=0.5, lens=0.0, tail=4.6, wl=19), B(cx=24.8, cy=24.6, deg=14, wing=(136, 150), spread=16, lens=0.0, lid=0.4, tail=3, wl=20), B(cy=25, deg=-5, wing=(178, 164), spread=13, lens=0.0, lid=1.0, tail=-1)]
    # It falls out of itself: all its draws run out to the end and go on, and what it flew with comes down last.
    last = B(cx=18, cy=23, deg=24, wing=(150, 120), spread=16, tube=1.5, lens=0.0, lid=0.5, tail=2, ragged=0.35, wl=17)
    seeds = ((9, 21, -6, -150, 0), (15, 22, -3, 70, 0), (22, 24, 1, -24, 0), (30, 27, 5, -24, 0), (36, 30, 9, 40, 0), (13, 10, -4, 90, 4))

    def feathers(p, k):
        for n, (x, y, a) in enumerate((((9, 6, 20), (22, 2, 150)), ((6, 11, 155), (25, 6, 24)), ((10, 17, 24), (21, 12, 155)), ((7, 23, 158), (25, 18, 20)), ((9, 28.5, 176), (22, 28.5, 4)))[k]):
            m = p.taper(pol((x, y), a, -4), pol((x, y), a, 4), 0.5, 1.5)
            p.form(m, STONE if n else NIGHT, 0.1, radius=2)
    death = [B(cx=22, cy=22, deg=-36, wing=(180, 56), spread=22, lens=1.0, tail=-5, wl=18), B(cx=22, cy=22.6, deg=-12, wing=(168, 80), spread=20, tube=0.5, lens=0.5, lid=0.3, tail=2, wl=18, ragged=0.15), B(cx=20, cy=22.8, deg=10, wing=(156, 104), spread=18, tube=1.1, lens=0.0, lid=0.5, tail=-2, wl=17, ragged=0.3), last,
             *fall_apart(last, seeds, 30, ground=False, tag="glintwing.death", motes=(((36, 20),), ((37, 12),), ((36, 5),), ((37, -1),)), steps=(0.3, 0.6, 0.86, 1.0, 1.0), extra=feathers)]
    return [("glide", glide), ("glide_look", look), ("turn", turn), ("notice", notice), ("windup", windup), ("shoot", shoot), ("recover", recover), ("hurt", hurt), ("hurt_back", hurt_back), ("death", death)]


# --- Lacuna (64x56, box 14x34) and the Assayer (84x76, box 18x40) -------------------------------
def _hole(p, m, lights=(), glow=1.0):
    """A hole cut into the dusk: black, a thin star-lilac edge, a deeper violet lip inside it."""
    p.ring(m)
    p.put(m, VOID[2])
    e1 = m & ~R.erode(m)
    e2 = R.erode(m) & ~R.erode(R.erode(m))
    p.put(e2, VOID[4])
    lit = m & (~R.shift(m, -1, 0) | ~R.shift(m, 0, 1))              # open to the right or above
    lit &= e1                                                       # whole runs, no pixel-by-pixel alternation
    around = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)]
    share = sum(R.shift(lit, *d).astype(int) for d in around) * 2 - sum(R.shift(e1, *d).astype(int) for d in around)
    lit = e1 & ((share > 0) | ((share == 0) & lit))
    p.put(e1, RIM_D)
    if glow > 0:
        p.put(lit, RIM)
    inner = R.erode(m)
    for x, y, r, hot in lights:
        x, y = math.floor(x), math.floor(y)
        ix, iy = x + p.at[0], y + p.at[1]
        if not (0 <= ix < p.w and 0 <= iy < p.h) or not inner[iy, ix]:
            continue
        if r:
            p.put((p.px(x - 1, y) | p.px(x + 1, y) | p.px(x, y - 1) | p.px(x, y + 1)) & inner, S_C if hot else S_M)
        p.put(p.px(x, y), S_W if hot or r else S_C)


def _fold(p, m, cx, s, lean=0.0, y0=0.0):
    """The same hole folded together about a vertical crease at cx: s = how wide it still is."""
    w = p.w
    X, Y = p.grid()
    x = cx + (X - cx - (Y - y0) * lean) / s
    xi = np.floor(x).astype(int) + p.at[0]
    ok = (xi >= 0) & (xi < w)
    return ok & m[np.floor(Y).astype(int) + p.at[1], np.clip(xi, 0, w - 1)]


def _close(m, n):
    """The same hole after it has closed `n` pixels from its edge inwards."""
    for k in range(n):
        m = ~R.dilate(~m, diag=True) if k % 2 else R.erode(m)
    return m


def person(p, x, fl, s=1.0, hip=(0.0, -14.0), lean=2.0, head=(1.5, 0.0), feet=((-3.0, 0.0), (3.5, 0.0)), near=(3.4, 13.0), far=(-3.4, 13.0),
           bend=(1, 1), hem=0.0, hem_w=1.0, blade=None, hat=False):
    """The outline of someone in a long torn coat. x, fl: where they stand; near / far: hands relative
    to the shoulders; hem: how the coat tails blow back; blade: (angle, length) of the cut in its near
    hand. Returns (mask, shoulder, near hand, head centre)."""
    P = lambda u, v: (x + u * s, fl + v * s)  # noqa: E731
    hx_, hy = hip
    hp = P(hx_, hy)
    sh = P(hx_ + lean, hy - 10.5)
    hd = P(hx_ + lean + head[0], hy - 17.0 + head[1])
    m = p.ell(hd[0], hd[1], 3.5 * s, 4.2 * s) | p.taper(hd, sh, 1.6 * s, 2.0 * s)
    # torn hair blown back
    m |= p.poly([(hd[0] + a * s - hem * b, hd[1] + c * s - hem * b * 0.5) for a, b, c in (
        (0.5, 0, -4.4), (-3.2, 0, -3.6), (-4.8, 0.2, 0), (-7.6, 1.0, 5.4), (-4.6, 0.5, 4.6), (-5.0, 0.7, 9.0), (-2.4, 0, 5.2), (0, 0, 2))])
    for i, (fx, fy) in enumerate(feet):
        ft = P(fx, -fy)
        a = (hp[0] + (-1.2 if i == 0 else 1.2) * s, hp[1])
        kn = ik(a, (ft[0], ft[1] - 1.5 * s), 7.2 * s, 7.4 * s, -1)
        m |= p.taper(a, kn, 2.4 * s, 1.9 * s) | p.taper(kn, (ft[0], ft[1] - 1.5 * s), 1.8 * s, 1.2 * s)
        m |= p.poly([(ft[0] - 1.8 * s, ft[1]), (ft[0] - 1.5 * s, ft[1] - 2.4 * s), (ft[0] + 1.4 * s, ft[1] - 2.2 * s), (ft[0] + 3.6 * s, ft[1])])
    # coat: narrow shoulders, waist, tails torn into three points
    w = hem_w
    m |= p.poly([(sh[0] - 3.8 * s, sh[1] - 0.6 * s), (sh[0] + 3.6 * s, sh[1] - 0.8 * s), (sh[0] + 4.0 * s, sh[1] + 3 * s), (hp[0] + 2.8 * s, hp[1] - 1 * s),
                 (hp[0] + 5.0 * s * w, hp[1] + 9.0 * s), (hp[0] + 2.4 * s, hp[1] + 7.4 * s), (hp[0] + 0.4 * s - hem * 0.4, hp[1] + 11.0 * s),
                 (hp[0] - 2.4 * s - hem * 0.5, hp[1] + 7.6 * s), (hp[0] - 6.4 * s * w - hem, hp[1] + 11.0 * s - hem * 0.7),
                 (hp[0] - 3.4 * s, hp[1] - 0.5 * s), (sh[0] - 4.4 * s, sh[1] + 3 * s)])
    hands = []
    for (u, v), dx, bd in ((far, -2.8, bend[0]), (near, 2.6, bend[1])):
        a = (sh[0] + dx * s, sh[1] + 0.8 * s)
        h = (sh[0] + u * s, sh[1] + v * s)
        el = ik(a, h, 6.6 * s, 6.6 * s, bd)
        m |= p.taper(a, el, 1.9 * s, 1.5 * s) | p.taper(el, h, 1.5 * s, 1.3 * s) | p.ell(h[0], h[1], 1.8 * s, 1.8 * s)
        hands.append(h)
    if blade:
        ang, ln = blade
        h = hands[1]
        up, lo = [], []
        for i in range(9):                                     # a crescent, thickest a third along
            t = i / 8
            c = pol(h, ang + 34 * t, ln * t * s)
            n = pol((0, 0), ang + 34 * t + 90, 1)
            ww = (2.3 * K.sin(math.pi * min(1.0, 0.25 + t * 0.75)) + 0.25) * s
            up.append((c[0] + n[0] * ww * 0.45, c[1] + n[1] * ww * 0.45))
            lo.append((c[0] - n[0] * ww, c[1] - n[1] * ww))
        m |= p.poly(up + lo[::-1])
    return m, sh, hands[1], hd


FAR_LIGHTS = ((-1, -8, 0), (2, -4.5, 1), (-2.4, 0.5, 0), (1, 5, 0), (-2.6, 9, 1))      # relative to the shoulders


def _drift(sh, hd, hand, s, t, f, gather=0.0, hot=0.0):
    """The far lights inside: scattered through the body, or (gather -> 1) run together into two eyes and the hand."""
    to = ((hd[0] + 0.6 * s, hd[1]), (hd[0] + 2.6 * s, hd[1]), hand, hand, (hd[0] + 2.6 * s, hd[1]))
    out = []
    for k, (u, v, r) in enumerate(FAR_LIGHTS):
        a = (sh[0] + u * s + 0.6 * K.sin(f * math.pi / 2 + k * 2), sh[1] + (v + 3) * s)
        g = gather
        out.append((a[0] + (to[k][0] - a[0]) * g, a[1] + (to[k][1] - a[1]) * g, 0 if g > 0.8 else r, hot >= 1))
    return out


def lacuna(x=18.0, f=0, fold=None, gather=0.0, hot=0.0, smear=None, eyes=True, dim=False, crease=True, close=0, inside=5, loose=(), tag="lacuna", **pose):
    """inside: how many of its lights are still in it; loose: lights that are out, (x, y, size); close: how far the hole has
    closed; crease: whether the light shows through where it folds."""
    p = room(64, 56, 10, 8)
    fl = 47.0
    m, sh, hand, hd = person(p, x, fl, **pose)
    if fold:
        s, lean, top = fold
        m = _fold(p, m, x + 1, s, lean, fl) & (p.grid()[1] > top)
        if s < 0.3 and crease:
            m |= p.poly([(x + 1 - 1.4, 30), (x + 1, top - 2), (x + 1 + 1.4, 30), (x + 1, 46)])
        _hole(p, m)
        if crease:
            p.put(p.rect(x + 1, top + 4, x + 1, 42) & m, S_C if s < 0.5 else S_M)
        return p.done(True, tag)
    if smear:
        for k, (c, rx, ry, a0, a1, w, col) in enumerate(smear):
            _arc(p, c, rx, ry, a0, a1, w, col)
    _hole(p, _close(m, close), _drift(sh, hd, hand, 1.0, 0, f, gather, hot)[:inside], 0.0 if dim else 1.0)
    if eyes:
        for u in (0.4, 2.4):
            c = (math.floor(hd[0] + u), math.floor(hd[1]))
            p.put(p.rect(c[0], c[1], c[0], c[1] + (1 if hot >= 1 else 0)), S_W if hot >= 1 else S_D if dim else S_M)
    for u, v, r in loose:
        p.star(math.floor(u), math.floor(v), r, S_W if r else S_C)
    return p.done(True, tag)


def _arc(p, c, rx, ry, a0, a1, w, col):
    """A smear of a cut: a crescent from angle a0 to a1 (0 = right, 90 = up), thinner at the start."""
    out, inn = [], []
    for i in range(17):
        t = i / 16
        a = math.radians(a0 + (a1 - a0) * t)
        k = w * K.sin(math.pi * min(1.0, t * 0.62 + 0.02)) if t < 1 else w * 0.2
        out.append((c[0] + rx * K.cos(a), c[1] - ry * K.sin(a)))
        inn.append((c[0] + (rx - k) * K.cos(a), c[1] - (ry - k) * K.sin(a)))
    p.put(p.poly(out + inn[::-1]) & p.rect(2 - p.at[0], 2 - p.at[1], p.w - 3 - p.at[0], p.h - 2 - p.at[1]), col)


def _walk_pose(f, n=6, stride=5.5, lift=3.0):
    a = 2 * math.pi * f / n
    feet = tuple((K.cos(a + d) * stride, max(0.0, K.sin(a + d)) * lift) for d in (0, math.pi))
    return a, feet


def _tween(a, b, t):
    """A pose between two; what only one of them names is that one's."""
    num = lambda v: isinstance(v, (int, float, tuple)) and not isinstance(v, bool)  # noqa: E731
    return {k: mix(a[k], b[k], t) if k in a and k in b and num(a[k]) and k != "bend" else (b if k in b else a)[k] for k in {**a, **b}}


def _hole_rows(B, kit):
    """The rows the Lacuna and the Assayer share; `kit` = what differs. A hole weighs nothing: it stands, walks and turns
    as if none of it cost anything, folds where a body would bend, and only the cut is heavy. What moves of itself are
    the lights in it, and they know first what it is about to do."""
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    x0 = kit["x"]
    REST = dict(x=x0, hip=(0, -14), lean=2.0, head=(1.5, 0.0), feet=((-3.0, 0.0), (3.5, 0.0)), near=(3.6, 13), far=(-3.4, 13), hem=0.4)
    at = lambda a, b=None, t=0.0, **k: B(**{**_tween({**REST, **a}, {**REST, **(b if b is not None else a)}, t), **k})  # noqa: E731
    rows = {"idle": [at({}, f=i * 0.5, hip=(0, -14 + breath(i, 8)), head=(1.5, 0.7 * breath(i - 1, 8)), near=(3.6, 13 + 0.5 * breath(i, 8)), far=(-3.4, 13 - 0.5 * breath(i, 8)), hem=0.4 + 1.6 * breath(i - 2, 8)) for i in range(8)]}
    walk = []
    for i in range(8):
        a, feet = _walk_pose(i, 8, 6.0, 3.4)
        walk.append(at({}, f=i * 0.5, hip=(0, -14 + abs(K.sin(a)) * -1.0), lean=4.5 + 0.4 * K.sin(2 * a), head=(1.5 + 0.5 * K.sin(2 * a - 0.8), 0), feet=feet, near=(3 - 6.5 * K.cos(a), 11.5), far=(-1 + 6.5 * K.cos(a), 11.5), hem=2.6 + 1.2 * K.sin(a * 2 - 1.2)))
    rows["walk"] = walk
    # It doesn't turn round. It folds shut and opens the other way.
    slim = dict(crease=False, near=(2, 12), far=(-2, 12))
    ax = kit["ax"]
    rows["turn"] = [mirrored(at(slim, fold=(0.62, 0.03, -30)), ax), mirrored(at(slim, fold=(0.26, 0.0, -30)), ax), at(slim, fold=(0.3, 0.0, -30)), at(slim, fold=(0.7, -0.03, -30), hem=2.5)]
    DUCK = dict(hip=(-0.5, -12.6), lean=0.5, head=(0.5, 1.6), hem=-0.6)
    START = dict(hip=(-0.6, -14.8), lean=0.0, head=(2.8, -1.4), near=(6, 10), far=(-6, 10.5), hem=2.6)
    rows["notice"] = [at(DUCK, gather=0.4), at(START, gather=1.0, hot=1.0), at(START, gather=1.0, hot=1.0, hem=0.4, f=1), at(START, {}, 0.6, gather=0.4, f=2)]
    # Folding away: it lays its arms to itself, goes flat, goes narrow, and is a slit of light.
    hug = dict(near=(-1, 6), far=(2, 7), bend=(1, 1))
    f0, f1 = (-14, -14)
    rows["fade"] = [at({**REST, **hug}, fold=(0.84, 0.0, 2)), at({**REST, **hug}, fold=(0.55, 0.05, 3)), at({**REST, **hug}, fold=(0.32, 0.03, 5)), at({}, fold=(0.18, 0.0, 7)), at({}, fold=(0.1, 0.0, 9)), at({}, fold=(0.1, 0.0, 13)), at({}, fold=(0.1, 0.0, 17))]
    STEP = dict(hip=(0.5, -13), lean=4, feet=((-5, 0), (6, 0)), near=(8, 7), far=(-7, 8), hem=4)
    rows["appear"] = [at({}, fold=(0.1, 0.0, 18)), at({}, fold=(0.1, 0.0, 9)), at({}, fold=(0.3, 0.0, 4)), at(STEP, fold=(0.7, -0.04, 2), hem=5), at(STEP, hem=6, near=(9, 5), far=(-8, 6)), at(STEP)]
    # The cut: the lights run down the arm and the arm gets longer. Then all of it goes into the one stroke.
    (h0, h1, h2), (a0, a1, a2), ln, xd = kit["hands"], kit["angles"], kit["ln"], kit["draw_x"]
    W0 = dict(x=xd, hip=(-1, -13), lean=0.0, feet=((-5, 0), (4, 0)), near=h0, far=(5, 7), hem=1.0)
    W1 = dict(x=xd, hip=(-2, -12), lean=-2.0, feet=((-7, 0), (6, 0)), near=h1, far=(8, 4), hem=-1.0)
    W2 = dict(x=xd, hip=(-2.5, -11.4), lean=-3.0, feet=((-8, 0), (7, 0)), near=h2, far=(9.5, 2), hem=-2.0)
    bb = dict(bend=(-1, -1))
    rows["windup"] = [at({}, W0, 0.5, gather=0.15, **bb), at(W0, blade=(a0, 6), gather=0.35, f=1, **bb), at(W0, W1, 0.6, blade=(a0 + (a1 - a0) * 0.6, 10), gather=0.6, f=2, **bb), at(W1, W2, 0.4, blade=(a1, 14), gather=0.85, f=3, **bb), at(W2, blade=(a2, ln), gather=1.0, hot=1.0, **bb),
                      at(W2, hip=(-3.0, -11), lean=-4.0, head=(1.0, 0.5), near=(h2[0] - 0.8, h2[1]), blade=(a2 + 7, ln + 1), hem=-3.0, gather=1.0, hot=1.0, **bb)]
    xc, sm = kit["cut_x"], kit["reach"]
    C = dict(x=xc, hip=(3, -11), lean=7.0, feet=((-9, 0), (10, 0)), far=(-6, 4), hem=4.0)
    rows["reave"] = [at(C, near=(8.5, 3), blade=(-14, 13), gather=1.0, hot=1.0, smear=sm[0], hem=3.0), at(C, hip=(3.5, -10.5), lean=7.5, feet=((-9, 0), (11, 0)), near=(8, 7), far=(-7, 3), blade=(-40, 13), hem=6.0, gather=0.8, hot=1.0, smear=sm[1]),
                     at(C, hip=(3.6, -10.2), lean=8.0, head=(2, 1), feet=((-9, 0), (11, 0)), near=(7, 10), far=(-6, 4), blade=(-56, 13), hem=5.0, gather=0.6, smear=sm[2]), at(C, hip=(3.2, -10.4), lean=7.4, head=(2, 1.6), feet=((-9, 0), (11, 0)), near=(5, 11), far=(-5, 6), blade=(-66, 11), hem=3.0, gather=0.4)]
    # Spent: the lights have sunk into its feet and it stands bowed over them until they have climbed back.
    BOW = dict(x=kit["bow_x"], hip=(1.5, -10.5), lean=5.5, head=(2.5, 3.0), feet=((-7, 0), (7, 0)), near=(3, 12), far=(0, 12), hem=1.0, hem_w=1.1)
    bow = lambda b, **k: at(BOW, **{"hip": (1.5, -10.5 + b), "head": (2.5, 3.0 + b), "near": (3, 12 + 0.3 * b), "eyes": False, **k})  # noqa: E731
    rows["recover"] = [bow(1.6, hem=3.0, gather=0.2, lean=6.5), bow(0.8, hem=1.8), bow(0.0, f=1), bow(0.5, f=2), bow(1.0, f=3), bow(0.5, f=4), bow(0.0, f=5), at(BOW, {}, 0.45), at(BOW, {}, 0.85, hem=-0.6)]
    rows["recover_hit"] = [at(BOW, lean=1.0, head=(-1.5, 1.0), near=(8, 3), far=(-5, 4), hem=-3.0, dim=True, inside=3), at(BOW, lean=4.0, head=(1.5, 2.4), near=(5, 9), far=(-2, 10), hem=-0.5, dim=True, eyes=False)]
    # Struck, its edge goes dark, and a light or two come loose and have to hurry back.
    H = dict(hip=(-2, -13), lean=-5.0, head=(-1.5, 1.0), feet=((-4, 0), (6, 2)), near=(7, -2), far=(-7, -1), hem=-3.0)
    h = lambda q, **k: at(H, {}, q, bend=(1, -1), dim=True, **k)  # noqa: E731
    sx, sy = kit["chest"]
    rows["hurt"] = [h(0.0, inside=3, loose=((sx - 13, sy - 6, 1), (sx - 9, sy + 3, 0))), h(0.35, inside=3, loose=((sx - 15, sy - 3, 0), (sx - 9, sy + 6, 1))), h(0.85, inside=4, loose=((sx - 9, sy + 2, 0),))]
    V = dict(hip=(2, -13), lean=7.5, head=(3.5, 1.5), feet=((-7, 2), (4, 0)), near=(-5, 2), far=(-8, 1), hem=5.0)
    v = lambda q, **k: at(V, {}, q, bend=(-1, -1), dim=True, **k)  # noqa: E731
    rows["hurt_back"] = [v(0.0, inside=3, loose=((sx + 16, sy - 4, 1), (sx + 13, sy + 5, 0))), v(0.35, inside=3, loose=((sx + 18, sy - 1, 0), (sx + 12, sy + 8, 1))), v(0.85, inside=4, loose=((sx + 11, sy + 3, 0),))]
    return rows, at


def lacuna_frames():
    reach = (((20, 27), 27.0, 27.0, 142, -8, 6.5, RIM), ((20, 27), 23.0, 23.0, 134, 10, 3.0, RIM_D)), (((20, 27), 27.0, 24.0, 62, -36, 4.6, RIM),), (((20, 27), 27.0, 23.0, 8, -42, 2.6, RIM_D),)
    r, at = _hole_rows(lacuna, dict(x=18.0, ax=28, chest=(20, 22), ln=19, hands=((4, -5), (-1, -9), (-3, -9.5)), angles=(100, 112, 118), draw_x=20, cut_x=14, bow_x=14, reach=reach))
    # It takes one of its lights out, looks at it in the flat of its hand, and puts it back where it was.
    TAKE, SHOW = dict(near=(1, 5), head=(1.5, 1.0)), dict(near=(9, 2), head=(2.2, 0.8), lean=1.4)
    look = [at({}, TAKE, 0.6, f=0), at(TAKE, f=0, inside=4), at(TAKE, SHOW, 0.6, inside=4, f=1, loose=((27, 23, 0),)), at(SHOW, inside=4, f=1, loose=((32, 20, 1),)), at(SHOW, inside=4, f=2, head=(2.8, 1.4), loose=((32, 18, 1),)), at(SHOW, inside=4, f=2, head=(2.8, 1.6), loose=((32, 17, 0),)),
            at(SHOW, inside=4, f=3, head=(2.6, 1.0), loose=((32, 19, 1),)), at(SHOW, TAKE, 0.7, inside=4, f=3, loose=((25, 24, 0),)), at(TAKE, {}, 0.3, f=0, gather=0.0), at(TAKE, {}, 0.85, f=1)]
    # A hole can only close. It does, from the edge inwards; what it held stays a moment where it was, and then goes up.
    K0 = dict(hip=(-2, -14), lean=-6.0, head=(-2, 0), feet=((-4, 0), (5, 3)), near=(7, -6), far=(-7, -5), hem=-3.0)
    K1 = dict(hip=(0, -12.4), lean=0.5, head=(1.5, 2), feet=((-5, 0), (5, 0)), near=(6, 10), far=(-6, 10), hem=1.0)
    five = ((16, 14, 0), (22, 18, 1), (16, 25, 1), (23, 32, 0), (18, 37, 1))
    up = lambda n, k: tuple((x + (0, 1, -1, 1, 0)[i] * (n // 2), y - n * (2 + (i * 2) % 3), r if n < 4 else 0) for i, (x, y, r) in enumerate(five) if i >= k and y - n * (2 + (i * 2) % 3) > -6)  # noqa: E731
    death = [at(K0, hot=1.0, bend=(1, -1)), at(K0, K1, 0.5, dim=True, inside=2, loose=((11, 19, 0), (26, 24, 0))), at(K1, dim=True, inside=0, eyes=False, loose=up(0, 0)), at(K1, dim=True, inside=0, eyes=False, close=1, loose=up(0, 0)), at(K1, inside=0, eyes=False, close=2, loose=up(1, 0))]
    for n in (2, 4, 6, 8):
        p = room(64, 56, 10, 8)
        w = (11, 8, 6, 5)[n // 2 - 1]
        _hole(p, p.ell(18, 46, w, (2.4, 1.6, 1.2, 1.2)[n // 2 - 1]) & p.rect(0, 40, 40, 46), (), 1.0 if n < 6 else 0.0)
        for u, v, rr in up(n, 0):
            p.star(u, v, rr, S_W if rr else S_C if n < 8 else S_D)
        death.append(p.done(True, "lacuna.death"))
    return [("idle", r["idle"]), ("idle_look", look), *((k, r[k]) for k in ("walk", "turn", "notice", "fade", "appear", "windup", "reave", "recover", "hurt", "hurt_back")), ("death", death)]


def assayer(x=29.0, f=0, fold=None, gather=0.0, hot=0.0, smear=None, eyes=True, dim=False, crease=True, close=0, inside=5, loose=(), sling=None, pan=0.0, drop=None, tag="assayer", **pose):
    """The elite: the same hole, taller, burdened with what it weighed: a scale pan on its head, lead on its
    shoulders, a weight on a chain (sling: where the weight hangs from its far hand). drop: how far pan, collar and weight
    have fallen by themselves, ((x, y, turn) of the pan, the same of the collar)."""
    p = room(84, 76, 10, 12)
    fl, s = 63.0, 1.2
    m, sh, hand, hd = person(p, x, fl, s=s, **pose)
    if fold:
        sx, lean, top = fold
        top = top + 13
        m = _fold(p, m, x + 1, sx, lean, fl) & (p.grid()[1] > top)
        if sx < 0.3 and crease:
            m |= p.poly([(x - 0.6, 42), (x + 1, top - 3), (x + 2.6, 42), (x + 1, 62)])
        _hole(p, m)
        if crease:
            p.put(p.rect(x + 1, top + 5, x + 1, 57) & m, S_C if sx < 0.5 else S_M)
        if sx > 0.35 or not crease:
            _carried_pan(p, (x + 1 + (hd[0] - x - 1) * sx, hd[1] - 3.4), sx, 0)
        return p.done(True, tag)
    far = pose.get("far", (-4, 10))
    fh = (sh[0] + far[0] * s, sh[1] + far[1] * s)
    if smear:
        for (c, rx, ry, a0, a1, w, col) in smear:
            _arc(p, c, rx, ry, a0, a1, w, col)
    m = _close(m, close)
    if m.any():
        _hole(p, m, _drift(sh, hd, hand, s, 0, f, gather, hot)[:inside], 0.0 if dim else 1.0)
    # lead pauldron and collar
    _collar(p, sh if drop is None else drop[1][:2], 0.0 if drop is None else drop[1][2])
    if eyes:
        for u in (0.6, 3.0):
            c = (math.floor(hd[0] + u), math.floor(hd[1]))
            p.put(p.rect(c[0], c[1], c[0], c[1] + 1), S_W if hot >= 1 else S_D if dim else S_M)
    if drop is None:
        _carried_pan(p, (hd[0] + 0.2, hd[1] - 4.0), 1.0, pan)
    else:
        _carried_pan(p, drop[0][:2], 1.0, drop[0][2])
    if sling is not None:
        wx, wy = fh[0] + sling[0], fh[1] + sling[1]
        p.chain(fh, (wx, wy))
        _weight(p, wx, wy + 3.5, 3.6, hot >= 1)
    for u, v, r in loose:
        p.star(math.floor(u), math.floor(v), r, S_W if r else S_C)
    return p.done(True, tag)


def _collar(p, o, deg=0.0):
    q = local(o, deg)
    p.form(p.blob(q((-7.5, 3.5), (-6.8, -1.5), (-1, -3.4), (5.4, -2.6), (7.0, 1.0), (6.4, 3.4), (0.5, 1.2))), LEAD, 0.08, radius=3)
    p.put(p.line(*q((-5, -0.5), (4.6, -1.4))), PEWTER[5])


def _carried_pan(p, o, sx, deg, chains=True):
    """The scale pan it carries on its head, two weights and a caught light in it, cut chains swinging."""
    q = local(o, deg, max(sx, 0.35))
    for u, r, h in ((-4.2, 2.6, 4.6), (3.6, 2.0, 3.4)):
        m = p.poly(q((u - r, -4), (u - r, -4 - h), (u - 0.8, -5 - h), (u - 0.8, -7 - h), (u + 0.8, -7 - h), (u + 0.8, -5 - h), (u + r, -4 - h), (u + r, -4)))
        p.form(m, LEAD, 0.08, radius=2)
    if sx > 0.9:
        a = q((-0.2, -6.2))[0]
        p.put(p.ell(a[0], a[1], 1.9, 1.9), S_M)
        p.put(p.ell(a[0], a[1], 1.0, 1.0), S_W)
    m = p.blob(q((-11.4, -5.2), (-9.6, -1.6), (-5, 1.0), (0, 1.6), (5, 1.0), (9.6, -1.6), (11.4, -5.2), (0, -4.6)))
    p.form(m, PEWTER, 0.04, radius=5)
    p.put(p.line(*q((-11, -5), (11, -5))), PEWTER[6])
    if chains and sx > 0.5:
        for u, l in ((-10.6, 7), (10.6, 5)):
            a, b = q((u, -3.6), (u * 1.08, -3.6 + l))
            p.chain(a, (b[0], a[1] + l), PEWTER)


def _weight(p, x, y, r, hot=False, deg=0.0):
    """A little trade weight: a squat lead drum with a knob, a star mark stamped in."""
    q = local((x, y), deg)
    k = p.poly(q((-1.4, -r - 1.8), (1.4, -r - 1.8), (1.4, -r + 1), (-1.4, -r + 1)))
    p.form(k, PEWTER, 0.1, radius=1)
    m = p.poly(q((-r + 0.8, -r), (r - 0.8, -r), (r, -r + 1.6), (r + 0.4, r), (-r - 0.4, r), (-r, -r + 1.6)))
    p.form(m, LEAD, 0.05, radius=2)
    p.put(m & ~R.shift(m, 0, 1), LEAD[6])
    c = q((0.3, 0.4))[0]
    p.star(math.floor(c[0]), math.floor(c[1]), 1, S_W if hot else S_C, S_C if hot else S_M)


def assayer_frames():
    reach = (((29, 36), 36.0, 38.0, 156, -8, 8.0, RIM), ((29, 36), 31.0, 32.0, 150, 10, 3.4, RIM_D)), (((29, 36), 36.0, 32.0, 62, -36, 5.0, RIM),), (((29, 36), 36.0, 29.0, 8, -42, 3.0, RIM_D),)
    last = {}

    def B(**k):
        """The pan rides on the head and the weight on its chain: both come a little after."""
        lean = k.get("lean", 2.0)
        was = last.get("lean", lean)
        last["lean"] = lean
        sw = max(-5.0, min(5.0, (was - lean) * 0.9 - (k.get("hem", 0) - 1.0) * 0.5))
        return assayer(**{"sling": (sw, 4 - abs(sw) * 0.3), "pan": max(-9, min(9, (lean - was) * 1.1 + (lean - 2) * 0.5)), **k})
    r, at = _hole_rows(B, dict(x=29.0, ax=39, chest=(31, 30), ln=16, hands=((-2, 8), (-6, 5), (-6.5, 1)), angles=(215, 185, 165), draw_x=33, cut_x=24, bow_x=25, reach=reach))
    # It weighs: the pan goes down on one side, and on the other, and the answer is the one it expected.
    W = dict(near=(8, -3), head=(1.5, 0.6), lean=1.5)
    look = [at({}, W, 0.5, pan=3), at(W, pan=10), at(W, pan=13, f=1), at(W, pan=4, f=1), at(W, pan=-9, f=2), at(W, pan=-12, f=2), at(W, pan=-3, f=3), at(W, pan=4, f=3, near=(8, -4)), at(W, pan=0, hot=0.5, near=(8, -4)), at(W, {}, 0.6, pan=0, head=(1.8, 2.0)), at({}, pan=0, head=(1.5, 0.8))]
    # The weight goes up over its hat and once round, and then it is let go.
    T0 = dict(hip=(-1, -13), lean=-1.0, feet=((-5, 0), (5, 0)), near=(5, 6), far=(-6, 2))
    T1 = dict(x=30.0, hip=(-2, -12.5), lean=-3.0, feet=((-7, 0), (6, 0)), near=(8, 3), far=(-6, -5))
    T2 = dict(x=32.0, hip=(-2.5, -12), lean=-4.0, feet=((-8, 0), (7, 0)), near=(9, 0), far=(-6, -7))
    b1 = dict(bend=(1, -1))
    tw = [at({}, T0, 0.6, sling=(-4, 7)), at(T0, sling=(-10, 4), gather=0.3), at(T0, T1, 0.7, sling=(-13, -5), gather=0.45, **b1), at(T1, sling=(-6, -16), gather=0.6, **b1), at(T1, T2, 0.4, sling=(11, -13), gather=0.7, hot=0.5, **b1), at(T1, T2, 0.7, sling=(1, -10), gather=0.8, hot=0.5, **b1),
          at(T2, sling=(-11, -15), gather=0.9, hot=1.0, **b1), at(T2, hip=(-3.2, -11.6), lean=-5.0, feet=((-8, 0), (8, 2)), sling=(-14, -12), gather=1.0, hot=1.0, hem=-2.0, **b1)]
    T3 = dict(x=25.0, hip=(2, -12), lean=6.0, feet=((-8, 0), (8, 0)), near=(-4, 7), far=(11, -2))
    T4 = dict(x=26.0, hip=(2.5, -11.5), lean=7.0, feet=((-8, 0), (9, 0)), near=(-6, 5), far=(12, 3))
    th = [at(T3, far=(3, -9), sling=(-4, -15), gather=1.0, hot=1.0, hem=2.0, smear=(((29, 22), 24, 22, 150, 70, 3.4, RIM_D),)), at(T3, sling=(10, -3), gather=0.9, hot=1.0, hem=4.0, smear=(((29, 24), 31, 25, 118, 12, 5.0, RIM),)), at(T4, sling=None, gather=0.6, hem=5.0, smear=(((29, 24), 31, 25, 50, 0, 2.6, RIM_D),)),
          at(T4, sling=None, gather=0.5, far=(12, 6), hem=3.0), at(T4, dict(x=27.0, lean=5.0), 0.4, sling=None, gather=0.2, far=(8, 9))]
    # The hole closes, and what it carried is left without anybody under it.
    K0 = dict(hip=(-2, -14), lean=-6.0, head=(-2, 0), feet=((-4, 0), (5, 3)), near=(7, -6), far=(-7, -5), hem=-3.0)
    K1 = dict(hip=(0, -12.4), lean=0.5, head=(1.5, 2), feet=((-5, 0), (5, 0)), near=(6, 10), far=(-6, 10), hem=1.0)
    five = ((25, 24, 0), (34, 29, 1), (26, 37, 1), (35, 45, 0), (29, 52, 1))
    up = lambda n: tuple((x + (0, 1, -1, 1, 0)[i] * (n // 2), y - n * (2 + (i * 2) % 3), r if n < 4 else 0) for i, (x, y, r) in enumerate(five))  # noqa: E731
    g = dict(dim=True, inside=0, eyes=False)
    death = [at(K0, hot=1.0, bend=(1, -1), pan=-14), at(K0, K1, 0.5, dim=True, inside=2, pan=8, loose=((20, 30, 0), (39, 36, 0))), at(K1, pan=-3, loose=up(0), **g), at(K1, close=2, pan=3, loose=up(0), sling=(0, 5), **g)]
    for n, close, drop, wt in ((1, 4, ((32, 25, 6), (30, 42, -8)), (17, 52, 20)), (2, 9, ((34, 40, 22), (29, 54, -16)), (16, 58, 50)), (3, 9, ((35, 57, -12), (27, 58.5, 6)), (15, 58, 84)), (4, 9, ((35, 58, 9), (27, 59, 0)), (14, 58.4, 90)), (6, 9, ((35, 58.4, -5), (27, 59, 0)), (14, 58.4, 90)), (8, 9, ((35, 58.6, 0), (27, 59, 0)), (14, 58.4, 90))):
        p = room(84, 76, 10, 12)
        if close < 9:
            m, *_ = person(p, 29.0, 63.0, s=1.2, **{k: v for k, v in K1.items()})
            _hole(p, _close(m, close), (), 1.0)
        else:
            _hole(p, p.ell(29, 62, 14 - n, 1.8) & p.rect(0, 56, 60, 62), (), 1.0 if n < 4 else 0.0)
        _weight(p, wt[0], wt[1], 3.6, False, wt[2])
        _collar(p, drop[1][:2], drop[1][2])
        _carried_pan(p, drop[0][:2], 1.0, drop[0][2])
        if n > 4:
            p.dull()
        for u, v, rr in up(n):
            p.star(u, v, rr, S_W if rr else S_C if n < 8 else S_D)
        death.append(p.done(True, "assayer.death"))
    return [("idle", r["idle"]), ("idle_look", look), *((k, r[k]) for k in ("walk", "turn", "notice", "fade", "appear", "windup", "reave")), ("throw_windup", tw), ("throw", th), ("recover", r["recover"]), ("recover_hit", r["recover_hit"]), ("flinch", r["hurt"]), ("death", death)]


# --- Lintelhob (64x60, box 28x26) ----------------------------------------------------------------
def _keystone(p, o, deg, crack=False):
    """The keystone of an arch: a tall wedge, broad side out, dressed margin, a plumb line cut into it.
    o: the middle of its narrow lower face."""
    q = local(o, deg)
    m = p.poly(q((-8.6, 0), (-13.6, -15.4), (-12.6, -16.6), (12.6, -16.6), (13.6, -15.4), (8.6, 0)))
    p.form(m, STONE, 0.02, radius=3, cuts=(0.2, 0.42, 0.66, 0.97))
    inner = p.poly(q((-6.6, -2.6), (-10.4, -13.6), (10.4, -13.6), (6.6, -2.6)))
    p.put(inner & ~R.erode(inner), STONE[3])
    p.put(inner & ~R.shift(inner, 0, -1), STONE[6])
    p.put(m & ~R.shift(m, 0, 1), STONE[6])
    a, b = q((0, -13), (0, -8))
    p.put(p.line(a, b), STONE[2])
    p.put(p.poly(q((-2.4, -8.6), (2.4, -8.6), (0, -3.6))), STONE[2])
    if crack:
        c = q((7, -16), (4, -12), (6.4, -9), (4.4, -6))
        for u, v in zip(c, c[1:]):
            p.put(p.line(u, v) & m, STONE[1])
    return m


def lintelhob(x=24.0, y=0.0, ph=None, stone=(-2.5, -11.0, -7.0), head=(9.0, -10.0, 0.0), brace=0.0, hot=0.0, eye="open", f=0, dust=0.0, streak=False,
              feet=None, crouch=0.0, loose=False, arm=None, ear=0.0, behind=False, dark=False, motes=(), tag="lintelhob"):
    """stone: (x, y, turn) of the keystone's lower face relative to where it stands; head: (x, y, turn);
    ear: how far it is pricked up; behind: the stone is down and stands behind it."""
    p = room(64, 60, 8, 12)
    fl = 47.0
    P = lambda u, v: (x + u, fl + v + y)  # noqa: E731
    ft = feet or ((-8.5, 0), (-1.0, 0), (7.5, 0), (2.5, 0))
    if ph is not None:
        a = 2 * math.pi * ph
        ft = tuple((bx + 2.6 * K.cos(a + d), max(0.0, K.sin(a + d)) * 2.6) for bx, d in ((-8.5, 0), (-3.0, math.pi), (7.0, math.pi / 2), (2.5, -math.pi / 2)))
    if streak:
        for k, (yy, l) in enumerate(((-24, 12), (-16, 8), (-7, 12))):
            p.put(p.line((x - 20, fl + yy), (x - 20 + l, fl + yy)), STONE[4 if k == 1 else 5])

    def leg(i, near):
        u, up = ft[i]
        rm = PLUM if near else {k: PLUM[max(1, k - 1)] for k in PLUM}
        a, b = P(u * 0.8, -8 + crouch), (x + u, fl - up)
        p.limb(a, (b[0], b[1] - 2.5), 3.2, 2.7, rm)
        m = p.block([(b[0] - 3.2, b[1]), (b[0] - 3.0, b[1] - 3.4), (b[0] + 2.4, b[1] - 3.4), (b[0] + 4.2, b[1] - 1.2), (b[0] + 4.2, b[1])],
                    NIGHT if not near else LEAD, lip=near)
        return m
    leg(1, False)
    leg(3, False)
    body = p.blob([P(-12, -9 + crouch), P(-10.5, -14 + crouch), P(-2, -16 + crouch), P(7, -15.5 + crouch), P(11, -10 + crouch), P(8, -5 + crouch * 0.6), P(-2, -4 + crouch * 0.4), P(-10, -5 + crouch * 0.6)])
    sx, sy, sd = stone
    if behind or loose and sd < -60:                                       # slid off: it stands on edge behind it
        _keystone(p, P(sx, sy), sd)
        p.form(body, PLUM, -0.04)
    else:
        p.form(body, PLUM, -0.04)
        _keystone(p, P(sx, sy + crouch * 0.6), sd)
    # two straps over the shoulder hold the stone (or don't any more)
    if loose:
        a = P(4, -13 + crouch)
        p.cord([a, (a[0] - 2, a[1] - 6), (a[0] + 2, a[1] - 9), (a[0] + 5, a[1] - 6)], CORD, 0.7)
    else:
        a = local(P(sx, sy + crouch * 0.6), sd)((9.6, -5), (4.5, 0))
        p.cord([a[0], P(8.6, -8 + crouch)], CORD, 0.9)
        p.cord([a[1], P(3.6, -5.5 + crouch)], CORD, 0.9)
    leg(0, True)
    leg(2, True)
    # the head: a blunt soft ram's brow, small ears, two star eyes under a heavy ridge
    hx_, hy, hd = head
    q = local(P(hx_, hy + crouch * 0.5), hd)
    ear = p.poly(q((-4.0, -3.5), (-8.0 + 2.4 * ear, -7.0 - 2.4 * ear), (-8.6 + 1.2 * ear, -3.0 - 1.6 * ear), (-4.5, 0)))
    p.form(ear, PLUM, -0.12)
    m = p.blob(q((-5.4, -4.6), (0.5, -6.6), (6.0, -4.6), (8.0, 0.0), (6.8, 4.2), (1.5, 6.0), (-4.0, 4.0), (-6.4, 0)))
    p.form(m, PLUM, 0.10)
    brow = p.blob(q((-2.5, -5.4), (2.0, -7.4), (7.0, -5.4), (8.6, -1.6), (4.4, -2.6), (0, -2.6)))
    p.form(brow, PLUM, 0.24, outline=False)
    p.put(R.dilate(brow) & m & ~brow, PLUM[2])
    for u in (1.4, 6.0):
        ex, ey = q((u, 0.0))[0]
        if eye == "x":
            c = (math.floor(ex), math.floor(ey))
            p.put(p.line((c[0] - 1, c[1] - 1), (c[0] + 1, c[1] + 1)) | p.line((c[0] - 1, c[1] + 1), (c[0] + 1, c[1] - 1)), INK)
        else:
            p.put(p.rect(math.floor(ex) - 1, math.floor(ey) - 1, math.floor(ex) + 2, math.floor(ey) + 1) & m, PLUM[1])
            p.eye(ex, ey - 1 + (0 if hot < 1 else 0), hot, shut=eye == "shut")
    a, b = q((3.0, 4.0), (6.6, 3.2))
    p.put(p.line(a, b) & m, PLUM[1])
    if arm:                                                      # a forefoot scraping the floor
        p.limb(P(6, -7 + crouch), P(*arm), 2.6, 2.4, PLUM)
    if dust > 0:
        for k in range(6):
            r = 1.3 + dust * 1.8 * R.hash01(k, f, 5)
            p.under(p.ell(x - 14 + k * 5.6 + 3 * R.hash01(k, f), fl - r * 0.6 - dust * 3 * R.hash01(k, 2), r, r * 0.8) & p.rect(-6, 2, 54, 46), STONE[4 if k % 2 else 5])
    if dark:
        p.dull()
    p.done(True, tag)
    for u, v in motes:
        p.mote(u, v)
    return p


def lintelhob_frames():
    """How it moves: it carries the stone, and the stone comes after. Every step is taken twice, once by it and once by
    what is on its back; the one thing it does fast it can't hold on to."""
    B = lintelhob
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B(crouch=0.8 * breath(i, 6), stone=(-2.5, -11 + 0.5 * breath(i - 1, 6), -7 + 1.4 * breath(i - 1, 6)), head=(9, -10 + 1.5 * breath(i - 1, 6), 2 * breath(i - 1, 6))) for i in range(6)]
    # The strap pinches: it sinks, heaves the stone off its back altogether, and catches it where it is more comfortable.
    look = [B(head=(8.6, -9.4, 6), ear=-0.4, eye="shut"), B(crouch=2.4, stone=(-3, -10.6, -10), head=(8, -9, 10), eye="shut"), B(crouch=3.4, stone=(-3.2, -10.4, -12), head=(8, -8.6, 12), eye="shut"), B(y=-1.4, crouch=-1.4, stone=(-2.4, -13.6, -2), head=(9.6, -12.4, -10), ear=0.8),
            B(crouch=-1, stone=(-2, -15.4, 3), head=(9.6, -12, -8), ear=0.6), B(crouch=2.6, stone=(-2.2, -11, -4), head=(8.8, -8.6, 10), ear=-0.6, eye="shut", dust=0.2), B(crouch=1.2, stone=(-2.4, -11, -9), head=(9, -9.4, 5), eye="shut"), B(crouch=0.4, stone=(-2.5, -11, -6), head=(9.4, -10.8, -4), ear=0.8), B(stone=(-2.5, -11, -7), head=(9.2, -10.2, 0))]
    walk = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        walk.append(B(ph=i / 8, crouch=0.7 * abs(K.sin(a)), stone=(-2.5 - 0.6 * K.sin(a - 0.9), -11 + 0.7 * K.cos(2 * a - 1.2), -7 + 4 * K.sin(a - 1.0)), head=(9.5 + 0.6 * K.sin(a), -10 + 1.1 * K.cos(2 * a - 0.5), 3 + 3 * K.sin(2 * a)), ear=0.3 * K.sin(2 * a - 1.2)))
    # What comes from behind it has to look for first; then it goes round in four small steps, and the stone swings out.
    brace = [B(head=(7.6, -11.4, -12), ear=0.8), B(head=(5.0, -12.6, -20), stone=(-2.2, -11, -4), ear=1.0, feet=((-8.5, 0), (-1, 0), (6.5, 1.6), (2.5, 0))), B(head=(2.0, -12.8, -24), stone=(-1.4, -11, 1), ear=1.0, feet=((-7, 0), (0, 1.6), (4.5, 0), (2, 0))),
             B(x=24.4, head=(-0.6, -12.8, -26), stone=(-0.8, -11, 6), ear=1.0, feet=((-5.5, 1.6), (0, 0), (3.6, 0), (1, 1.4))), B(x=24.8, head=(-2.6, -12.6, -28), stone=(0, -11, 10), ear=0.8, feet=((-4.4, 0), (1, 0), (3, 1.4), (0, 0)))]
    ax = 32
    turn = [mirrored(B(x=24.6, head=(-2.0, -11.6, -18), stone=(1, -11, 9), ear=0.6, feet=((-4.4, 0), (1, 1.2), (3, 0), (0, 0))), ax), B(x=24, head=(3.6, -10.4, -6), stone=(-5.4, -10.6, -20), crouch=1, ear=0.3, feet=((-5, 0), (1, 0), (4.6, 1.2), (1, 0))),
            B(head=(8, -9.4, 4), stone=(-3.6, -11, -13), crouch=1.4, feet=((-7, 0), (-1, 0), (6.5, 0), (2, 0))), B(head=(9.4, -10, 2), stone=(-1.8, -11, -3), crouch=0.4)]
    notice = [B(crouch=1.6, head=(8.6, -9, 10), ear=-0.6, eye="shut"), B(crouch=-1, stone=(-3.4, -12, -14), head=(8.6, -13.6, -16), ear=1.3, hot=0.5, feet=((-8.5, 0), (-1, 0), (8, 3.4), (2.5, 0))), B(crouch=-0.6, stone=(-3, -11.6, -11), head=(9, -13, -12), ear=1.3, hot=0.5, feet=((-8.5, 0), (-1, 0), (8.4, 1), (2.5, 0))),
              B(crouch=1, stone=(-2.2, -11, -4), head=(9.6, -10, 3), ear=0.6, dust=0.1)]
    windup = [B(x=23.6, stone=(-2.6, -11, -9), head=(9, -9.6, 6), crouch=1, ear=-0.3, hot=0.4), B(x=23, stone=(-3, -11, -15), head=(7.6, -9.6, 12), crouch=1.4, ear=-0.6, hot=0.4, feet=((-8, 0), (-2, 0), (9, 3.4), (3, 0))), B(x=23, stone=(-3.2, -10.6, -21), head=(6, -9, 24), crouch=2.2, ear=-0.8, hot=0.6, feet=((-8, 0), (-2, 0), (6, 0.6), (3, 0)), dust=0.3),
              B(x=23, stone=(-3.4, -10, -25), head=(5.2, -8, 32), crouch=3, ear=-0.8, hot=0.6, feet=((-8.4, 0), (-2.4, 0), (9.6, 3), (3.4, 0)), dust=0.5), B(x=23.4, stone=(-3.6, -9.4, -29), head=(4.6, -6.8, 40), crouch=3.8, ear=-1, hot=1.0, feet=((-9, 0), (-3, 0), (10, 0), (4, 0)), dust=0.6),
              B(x=23, stone=(-3.8, -9, -32), head=(4.0, -6.2, 45), crouch=4.4, ear=-1, hot=1.0, feet=((-9, 0), (-3, 0), (10.6, 0), (4.4, 0)), dust=0.8), B(x=22.6, stone=(-4, -8.8, -34), head=(3.6, -6.0, 47), crouch=4.8, ear=-1, hot=1.0, feet=((-9, 0), (-3, 0), (11, 0), (4.8, 0)), dust=0.5)]
    stoop = [B(x=25.6, stone=(0, -12.4, 24), head=(12.4, -9.6, 18), crouch=0.6, hot=1.0, ear=-1, feet=((-16, 0), (-10, 1), (5, 2), (0, 0)), streak=True), B(x=27, stone=(-0.6, -11.6, 36), head=(12.4, -7.4, 30), crouch=2, hot=1.0, ear=-1, feet=((-16, 0), (-10.6, 0), (6, 0), (1, 0)), streak=True, dust=0.4),
             B(x=27, stone=(-1, -11, 38), head=(10.8, -6.4, 30), crouch=3, hot=1.0, ear=-0.6, feet=((-15, 0), (-10, 0), (6, 0), (1.4, 0)), dust=0.8), B(x=26.6, stone=(-1.6, -11.6, 22), head=(10.4, -7, 20), crouch=2.4, feet=((-13, 0), (-8, 0), (6, 0), (2, 0)), dust=0.9)]
    # The stone has gone over, and back, and off. It pants; it feels for it with a hind foot; it gets under it once more.
    slip = (-4.5, -13.5, -80)
    down = lambda b, **k: B(**{"x": 26, "stone": slip, "head": (10, -7.4 + b, 11), "crouch": 2.5 + 0.6 * b, "eye": "shut", "loose": True, "ear": -0.8, **k})  # noqa: E731
    recover = [B(x=26.4, stone=(-3, -12.6, -8), head=(9.6, -8.6, 8), crouch=2, eye="x", loose=True), B(x=26.2, stone=(-5, -12, -46), head=(9.4, -11, -10), crouch=1, eye="x", loose=True, ear=0.8), down(1.2, dust=0.7), down(0.4), down(-0.4), down(0.6), down(-0.2), down(0.4, head=(8.4, -10.4, -12), eye="open", ear=0.8, feet=((-11, 2), (-1, 0), (7.5, 0), (2.5, 0))),
               B(x=25.4, stone=(-5, -11, -52), head=(8.6, -8.4, 12), crouch=4, eye="shut", loose=True, ear=-0.8), B(x=24.6, stone=(-3.4, -11.4, -18), head=(8.8, -9, 8), crouch=2.4, eye="shut"), B(x=24, stone=(-2.2, -11.6, -3), head=(9.4, -11, -4), crouch=0.2, ear=0.6)]
    recover_hit = [down(0, x=25, head=(8.4, -12.4, -28), crouch=1, eye="x", ear=1.0, feet=((-8, 0), (-2, 0), (9, 3), (4, 0))), down(0.6, x=25.6, head=(9.4, -9.6, -8), eye="x")]
    flinch = [B(x=23, stone=(-3.4, -12, -19), head=(8, -13, -24), eye="x", ear=1.0, feet=((-8, 0), (-2, 0), (9, 3), (4, 0))), B(x=23.6, stone=(-3, -11, -13), head=(8.8, -11, -12), eye="x", ear=0.4), B(crouch=0.8, stone=(-2, -11, -4), head=(9.4, -9.6, 4), eye="shut")]
    # It lies down. The stone slides off it, comes upright behind it and stays there, as a stone does.
    lie = lambda c, hy, **k: B(**{"x": 25, "crouch": c, "head": (11, hy, 14 + c), "feet": ((-12, 0), (-5, 0), (11, 0), (4, 0)), "eye": "shut", "ear": -1.0, **k})  # noqa: E731
    death = [B(x=22.6, stone=(-3.4, -13, -26), head=(8, -14, -34), eye="x", hot=1, ear=1.0, feet=((-8, 0), (-2, 0), (10, 5), (5, 2))), B(x=23.4, stone=(-2.4, -11.6, -4), head=(9.4, -10, 6), crouch=1.4, eye="x"), lie(4, -7.6, eye="x", stone=(-3, -11, -16), motes=()), lie(6.4, -6.6, stone=(-7, -10, -42), loose=True),
             lie(7.6, -6, stone=(-15, -2, 16), behind=True, loose=True, dust=0.7), lie(7.4, -6.2, stone=(-14, 0, -7), behind=True, loose=True, dark=True, motes=((30, 27),)), lie(7.8, -6, stone=(-14, 0, 4), behind=True, loose=True, dark=True, motes=((31, 18),)), lie(7.8, -6, stone=(-14, 0, -1), behind=True, loose=True, dark=True, motes=((30, 9),)),
             lie(7.8, -6, stone=(-14, 0, 0), behind=True, loose=True, dark=True)]
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("brace", brace), ("turn", turn), ("notice", notice), ("windup", windup), ("stoop", stoop), ("recover", recover), ("recover_hit", recover_hit), ("flinch", flinch), ("death", death)]


# --- Lodehulk (84x76, box 32x42) -----------------------------------------------------------------
def _pig(p, c, deg, s=1.0, bias=0.0):
    """A fist: a cast lead pig (ingot), trapezoid, with a stamped mark."""
    q = local(c, deg, s, s)
    m = p.poly(q((-8.2, 5.6), (-6.4, -5.0), (6.4, -5.0), (8.2, 5.6)))
    p.form(m, LEAD, 0.06 + bias, radius=4)
    top = p.poly(q((-6.4, -5.0), (6.4, -5.0), (6.9, -2.4), (-6.9, -2.4)))
    p.put(top & m, LEAD[6] if bias > -0.1 else LEAD[4])
    a = q((-3, 0.2), (3, 0.2), (3, 3), (-3, 3))
    r = p.poly(a)
    p.put(r & m, LEAD[2])
    return m


def lodehulk(x=32.0, crouch=0.0, lean=0.0, near=(13.0, 17.0, 0.0), far=(-12.0, 16.0, 0.0), ph=None, feet=((-8.0, 0.0), (8.0, 0.0)), head=(6.0, 1.0), heart=0.4, hot=0.0,
             eye="open", f=0, orbit=1.0, dust=0.0, cracks=0, bend=(-1, 1), front=True, smear=(), fallen=False, tag="lodehulk"):
    """near / far: fists relative to the shoulders' middle (x, y, turn); orbit: how far the pebbles it drags along float out."""
    p = room(84, 76, 10, 12)
    fl = 63.0
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 4 * K.cos(a + d), max(0.0, K.sin(a + d)) * 3.5) for bx, d in ((-7, 0), (7, math.pi)))
    hp = (x, fl - 13 + crouch)
    sh = (x + lean, fl - 31 + crouch * 1.3)
    if orbit > 0:
        for k in range(5):                                      # pebbles that fall towards it and never arrive
            an = k * 72 + f * 9 + 20
            q = (x + 25 * orbit * K.cos(math.radians(an)), sh[1] + 6 - 20 * orbit * K.sin(math.radians(an)))
            if fallen:
                q = (q[0], fl - 2 - (k % 2))
            if (q[1] < fl - 6 or fallen) and -6 < q[0] < 70 and q[1] > -6:
                r = 1.4 + (k % 3) * 0.5
                m = p.ell(q[0], q[1], r, r * 0.85)
                p.ring(m)
                p.put(m, LEAD[5])
                p.put(m & ~R.shift(m, 0, -1), LEAD[3])

    for pts, col in smear:
        p.put(p.poly(pts), col)

    def arm(g, i, far_):
        a = (sh[0] + (-8 if far_ else 11), sh[1] + 1)
        w = (sh[0] + g[0], sh[1] + g[1])
        el = ik(a, (w[0], w[1] - 3 * (1 if g[1] > 0 else -1)), 10.5, 10.5, bend[i])
        rm = NIGHT if far_ else LEAD
        b = -0.12 if far_ else 0.0
        p.segment(a, el, (4.6, 5.0, 4.0), rm, 0.6, b)
        p.segment(el, (w[0], w[1]), (3.8, 4.6, 5.0), rm, 0.4, b)
        _pig(p, w, g[2], 0.92 if far_ else 1.0, -0.16 if far_ else 0.0)
    if front or far[1] > 0:
        arm(far, 0, True)
    for i, (u, up) in enumerate(feet):
        fo = (x + u, fl - up)
        rm = NIGHT if i == 0 else LEAD
        p.limb((hp[0] + u * 0.8, hp[1]), (fo[0], fo[1] - 5), 5.2, 5.0, rm)
        p.block([(fo[0] - 6.6, fo[1]), (fo[0] - 6.0, fo[1] - 5.4), (fo[0] + 5.0, fo[1] - 5.4), (fo[0] + 7.0, fo[1] - 2), (fo[0] + 7.0, fo[1])], rm, lip=i == 1, radius=3)
    # the torso: lead that slumped while it set, folds hanging over the belt
    top = sh[1]
    tr = p.blob([(sh[0] - 14.5, top + 2), (sh[0] - 11, top - 6.5), (sh[0] - 1, top - 8.5), (sh[0] + 10, top - 6.0), (sh[0] + 14.5, top + 2), (sh[0] + 12.5, top + 11),
                 (hp[0] + 12.5, hp[1] + 1), (hp[0] + 8, hp[1] + 5), (hp[0] - 2, hp[1] + 4), (hp[0] - 10, hp[1] + 5.5), (hp[0] - 13, hp[1] - 1), (sh[0] - 13, top + 11)])
    p.form(tr, LEAD, 0.07)
    for pts, w in (([(-13, 8), (-6, 11), (0, 10)], 0), ([(-11, 14), (-4, 17.5), (6, 16.5), (12, 13)], 0)):
        a = [(sh[0] + u - lean * v / 18, top + v + crouch * -0.1) for u, v in pts]
        for u, v in zip(a, a[1:]):
            ln = p.line(u, v) & tr
            p.put(ln, LEAD[2])
            p.put(R.shift(ln, 0, 1) & tr, LEAD[5])
    # the lode heart: a star lump grown over with lead
    hc = (sh[0] - 3.5, top + 7.5)
    r = 2.0 + heart * 2.6
    p.put(p.ell(hc[0], hc[1], r + 1.6, r + 1.8), LEAD[1])
    p.put(p.ell(hc[0], hc[1], r, r + 0.4), S_D if heart < 0.2 else S_M)
    if heart >= 0.2:
        p.put(p.ell(hc[0], hc[1], r * 0.66, r * 0.75), S_C)
        if heart > 0.7:
            p.put(p.ell(hc[0], hc[1], r * 0.45, r * 0.5), S_W)
        p.put(p.line((hc[0] - r - 1, hc[1] + 1), (hc[0] + r + 1, hc[1] - 2)), LEAD[3])
    if cracks:
        c = [(hc[0] - 3, hc[1] - 4), (hc[0] - 7, hc[1] - 8), (hc[0] - 6, hc[1] - 12)]
        for u, v in zip(c, c[1:]):
            p.put(p.line(u, v) & tr, S_M)
    # shoulders: two boulders of slag lead
    for u, r_, b in ((-10.5, 7.0, -0.12), (12.5, 7.0, 0.04)):
        c = (sh[0] + u, top - 1.5)
        m = p.blob([(c[0] - r_, c[1] + 2), (c[0] - r_ * 0.8, c[1] - r_ * 0.6), (c[0], c[1] - r_ * 0.9), (c[0] + r_ * 0.8, c[1] - r_ * 0.5), (c[0] + r_, c[1] + 2), (c[0], c[1] + r_ * 0.7)])
        p.form(m, NIGHT if b < 0 else LEAD, b)
    # a small head sunk between them
    h = (sh[0] + head[0] - 2, top - 7 + head[1])
    m = p.blob([(h[0] - 5.4, h[1] + 3), (h[0] - 5, h[1] - 3), (h[0] - 0.5, h[1] - 5.2), (h[0] + 4.6, h[1] - 3), (h[0] + 6, h[1] + 1.5), (h[0] + 3.6, h[1] + 5), (h[0] - 2, h[1] + 5)])
    p.form(m, PEWTER, 0.05)
    slot = p.poly([(h[0] - 1.5, h[1] - 1.2), (h[0] + 5.6, h[1] - 0.4), (h[0] + 5.6, h[1] + 2.4), (h[0] - 1.5, h[1] + 2.4)]) & m
    p.put(slot, INK)
    for u in (0.0, 3.6):
        if eye == "x":
            p.put(p.rect(h[0] + u, h[1] + 1, h[0] + u + 1, h[1] + 1), S_D)
        else:
            p.eye(h[0] + u, h[1] + 0.2, hot, shut=eye == "shut")
    if not (front or far[1] > 0):
        arm(far, 0, True)
    arm(near, 1, False)
    if dust > 0:
        for k in range(10):
            a = -1 if k % 2 else 1
            xx = x + a * (12 + (k // 2) * 3.4 + dust * 5)
            r = (3.4 - dust * 1.4) * (0.7 + 0.5 * R.hash01(k, f, 3))
            p.under(p.ell(xx, fl - r * 0.5 - dust * 4 * R.hash01(k, 5), r, r * 0.8) & p.rect(-8, 2, 71, 62), STONE[4 if k % 3 else 5])
    return p.done(True, tag)


def _slump(k, x=32.0):
    """What is left of it: lead, and it runs. k: 0 just let go .. 1 cold and flat."""
    p = room(84, 76, 10, 12)
    fl = 63.0
    w, h = 17 + 12 * k, 27 - 19 * k
    for i, (u, r) in enumerate(((-27, 2.2), (25, 1.8), (-22, 1.6), (30, 2.0))):           # the pebbles have arrived
        m = p.ell(x + u, fl - r, r, r * 0.9)
        p.ring(m)
        p.put(m, LEAD[5 if i % 2 else 4])
    m = p.blob([(x - w, fl), (x - w * 0.95, fl - h * 0.34), (x - w * 0.6, fl - h * 0.62), (x - w * 0.34, fl - h), (x + w * 0.2, fl - h * 0.94), (x + w * 0.52, fl - h * 0.66), (x + w * 0.96, fl - h * 0.3), (x + w, fl)]) & p.rect(-8, 0, 72, 62)
    p.form(m, LEAD, 0.04, radius=7)
    for v, b in ((0.45, 0.72), (0.2, 0.88)):                                            # skins of it that set one over the other
        a = [(x + w * b * math.copysign(abs(u) ** 1.0, u), fl - h * v * (1 - 0.35 * u * u) + (1.2 if n % 2 else 0)) for n, u in enumerate((-1, -0.5, 0, 0.45, 1))]
        for c, d in zip(a, a[1:]):
            ln = p.line(c, d) & R.erode(m)
            p.put(ln, LEAD[2])
            p.put(R.shift(ln, 0, 1) & R.erode(m), LEAD[5])
    _pig(p, (x - w * 0.62, fl - 7 + 2.4 * k), -14 - 14 * k, 0.92, -0.16)
    _pig(p, (x + w * 0.64, fl - 7 + 2.0 * k), 10 + 16 * k)
    hx_, hy = x + 3 + 2 * k, fl - h - 2 + 4.4 * k                                         # its helmet, tipped over
    q = local((hx_, hy), 18 + 30 * k)
    c = p.blob(q((-5.4, 3), (-5, -3), (-0.5, -5.2), (4.6, -3), (6, 1.5), (3.6, 5), (-2, 5)))
    p.form(c, PEWTER, 0.05)
    p.put(p.poly(q((-1.5, -1.2), (5.6, -0.4), (5.6, 2.4), (-1.5, 2.4))) & c, INK)
    if k > 0.6:                                                                           # sunk in to the brim
        p.form(m & p.rect(x - w, fl - h * 0.62, x + w, fl) & p.ell(hx_, hy + 7, 9, 4.6), LEAD, 0.1, outline=False)
    return p


def lodehulk_frames():
    """How it moves: as if it had been poured and might still run. Every weight of it arrives after it has; and the pebbles
    round it say how hard its heart pulls."""
    B = lodehulk
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B(f=i, crouch=1.3 * breath(i, 8), near=(14, 18 + 1.4 * breath(i - 1, 8), 0), far=(-13, 17 + 1.4 * breath(i - 1.6, 8), 0), heart=0.3 + 0.2 * breath(i, 8), head=(6, 1 + 0.8 * breath(i - 1, 8))) for i in range(8)]
    # It lays a fist on its heart and listens. All the pebbles come a little nearer, and go out again.
    look = [B(f=0, near=(13, 15, -6), crouch=0.6), B(f=1, near=(9, 12, -16), crouch=1, orbit=0.92, head=(5, 2)), B(f=2, near=(5.6, 9.6, -22), crouch=1.4, orbit=0.82, heart=0.55, head=(3.6, 3), eye="shut"), B(f=3, near=(5.2, 9.4, -22), crouch=1.6, orbit=0.72, heart=0.8, head=(3.4, 3.4), eye="shut"), B(f=4, near=(5.6, 9.6, -22), crouch=1.2, orbit=0.84, heart=0.5, head=(3.4, 3.2), eye="shut"),
            B(f=5, near=(5.2, 9.4, -22), crouch=1.6, orbit=0.72, heart=0.8, head=(3.4, 3.4), eye="shut"), B(f=6, near=(5.6, 9.6, -22), crouch=1.2, orbit=0.9, heart=0.5, head=(4, 2.6)), B(f=7, near=(10, 13, -12), crouch=0.8, orbit=1.06, head=(5.4, 1.4)), B(f=8, near=(14, 18.4, 3), crouch=1.2, orbit=1.1), B(f=9, near=(14, 18, 0), crouch=0.4, orbit=1.04)]
    walk = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        fall = abs(K.cos(a))
        walk.append(B(f=i, ph=i / 8, crouch=1.9 * fall, lean=2.4 + 1.4 * K.sin(2 * a), near=(13 - 4.6 * K.cos(a - 0.5 + math.pi), 17 + 1.2 * K.cos(2 * a - 1.2), 8 * K.cos(a - 0.5)), far=(-12 + 4.6 * K.cos(a - 0.5), 16 + 1.2 * K.cos(2 * a - 1.2), -6 * K.cos(a - 0.5)), head=(6 + 0.6 * K.sin(2 * a), 1 + 1.0 * K.cos(2 * a - 0.9)), dust=1.25 if i % 4 == 1 else 1.7 if i % 4 == 2 else 0.0))
    ax = 42
    turn = [mirrored(B(f=1, crouch=1, lean=-2, near=(10, 17, 8), far=(-10, 16, 0), head=(2, 0), feet=((-7, 0), (7, 0))), ax), mirrored(B(f=2, crouch=0.4, lean=-2, near=(5, 17.5, 12), far=(-7, 16.5, 0), head=(-1.6, 0), feet=((-5, 0), (5, 2.6))), ax), B(f=3, crouch=0.6, lean=-1, near=(19, 14, -24), far=(-8, 16, 6), head=(-0.6, 0.6), feet=((-5, 2.6), (5, 0))),
            B(f=4, crouch=2.2, lean=1.5, near=(17, 16.4, -12), far=(-15, 15.4, 10), head=(5, 2), feet=((-7.4, 0), (8, 0)), dust=1.25)]
    notice = [B(f=0, crouch=2, head=(6, 3), heart=0.2, orbit=1.04, eye="shut"), B(f=1, crouch=-1, lean=-2, near=(17, 12, -12), far=(-17, 11.6, 12), head=(4.4, -2.4), heart=0.9, orbit=0.7, hot=0.6), B(f=2, crouch=-0.6, lean=-1.4, near=(17, 13, -10), far=(-16, 12.6, 10), head=(5, -2), heart=0.8, orbit=0.74, hot=0.6), B(f=3, crouch=1.6, lean=1, near=(15, 17.6, 0), far=(-14, 16.6, 0), heart=0.5, orbit=0.94)]
    # Up go the two pigs, one after the other, and the heart takes in everything that flies.
    windup = [B(f=0, crouch=3, near=(17, 12, 18), far=(-15, 13, -14), heart=0.5, orbit=0.96, hot=0.4, head=(6, 2)), B(f=1, crouch=4, near=(21, 5, 32), far=(-18, 8, -24), heart=0.6, orbit=0.88, bend=(1, -1), hot=0.4, head=(6, 2)), B(f=2, crouch=3, near=(22, -2, 30), far=(-20, 2, -32), heart=0.7, orbit=0.8, bend=(1, -1), hot=0.6, head=(5.6, 1)),
              B(f=3, crouch=1.6, lean=-0.6, near=(20, -10, 18), far=(-18, -6, -22), heart=0.8, orbit=0.72, bend=(-1, 1), hot=0.6, head=(5, 0)), B(f=4, crouch=0.8, lean=-1, near=(17, -16, 10), far=(-15, -13, -14), heart=0.85, orbit=0.66, bend=(-1, 1), hot=0.6, head=(4.4, 0)), B(f=5, crouch=0.2, lean=-1.4, near=(14, -20.4, 6), far=(-12.4, -18.4, -8), heart=0.95, orbit=0.6, bend=(-1, 1), hot=1.0, head=(3.6, 0.6)),
              B(f=6, crouch=0, lean=-1.5, near=(13, -21.4, 5), far=(-11, -21, -5), heart=1.0, orbit=0.54, bend=(-1, 1), hot=1.0, head=(3, 1)), B(f=7, crouch=0.6, lean=-2.2, near=(12.4, -21, 2), far=(-11, -21, -7), heart=1.1, orbit=0.48, bend=(-1, 1), hot=1.0, head=(2.6, 1.4)), B(f=8, crouch=-0.6, lean=-3, near=(12.4, -22.4, 0), far=(-11, -22.4, -9), heart=1.16, orbit=0.42, bend=(-1, 1), hot=1.0, head=(2, 1))]
    bars = lambda t: tuple((((x0 - 1.0, 4 + 32 * t), (x0 + 1.0, 4 + 32 * t), (x0 + 4.6, 24 + 18 * t), (x0 + 7.4, 50), (x0 - 7.4, 50), (x0 - 4.6, 24 + 18 * t)), c) for x0, c in ((17.5, LEAD[4]), (48.5, LEAD[5])))  # noqa: E731
    press = [B(crouch=7, lean=1, near=(15, 16.5, 0), far=(-15, 16.5, 0), heart=1.1, hot=1.0, orbit=0, dust=0.1, head=(6, 3), smear=bars(0.0)), B(crouch=9.6, lean=1, near=(17, 13.2, 0), far=(-17, 13.2, 0), heart=0.9, hot=1.0, orbit=0, dust=0.5, head=(6, 5), smear=bars(0.5)), B(crouch=8.4, lean=1, near=(16.4, 14.8, 0), far=(-16.4, 14.8, 0), heart=0.7, hot=0.5, orbit=0, dust=0.85, head=(6, 4.4)),
             B(crouch=7.2, lean=1.4, near=(16, 16.3, 0), far=(-16, 16.3, 0), heart=0.5, orbit=0, dust=1.15, head=(6, 3.6)), B(crouch=7.6, lean=2.4, near=(15.4, 15.6, 0), far=(-15, 15.6, 0), heart=0.35, orbit=0, dust=1.5, head=(7, 4.4))]
    # The heart has given all it had. It hangs on its own fists until there is a glow in there again.
    hang = lambda b, **k: B(**{"crouch": 8 + b, "lean": 5, "near": (14, 14.6 - 1.2 * b, 0), "far": (-13, 14.6 - 1.2 * b, 0), "heart": 0.1, "orbit": 0, "eye": "shut", "head": (9, 6 + 0.8 * b), **k})  # noqa: E731
    recover = [hang(1.6, heart=0.3, lean=4), hang(0.6), hang(0), hang(0.5), hang(1), hang(0.5), hang(0), hang(0.4, heart=0.25, orbit=0.5, f=1), hang(0, crouch=6, near=(15, 16.6, 0), far=(-14, 16.6, 0), lean=3.4, heart=0.45, orbit=0.7, f=2, eye="open", head=(7.6, 4)), B(f=3, crouch=3, lean=2, near=(15, 17, 2), far=(-14, 16.6, 0), heart=0.4, orbit=0.88, head=(6.6, 2))]
    recover_hit = [hang(0, lean=0, near=(18, 13, -14), far=(-10, 14, 8), eye="x", head=(4, 2), orbit=0), hang(0.8, lean=3.4, eye="x", head=(7.4, 4.8))]
    flinch = [B(f=0, crouch=1, lean=-5, near=(17, 7, -30), far=(-16, 9, 24), heart=0.2, eye="x", head=(2, -1), orbit=1.14), B(f=1, crouch=1.6, lean=-2.5, near=(17, 13, -14), far=(-15, 13, 12), heart=0.2, eye="x", head=(5, 1), orbit=1.1), B(f=2, crouch=2.4, lean=1, near=(15, 17, 3), far=(-14, 16, 0), heart=0.3, head=(6.6, 2.4), orbit=1.04, eye="shut")]
    # Its heart leaves it, and then nothing holds the lead up any more: it runs down into itself and sets.
    death = [B(f=0, crouch=0, lean=-6, near=(18, 2, -40), far=(-17, 4, 30), heart=1.0, eye="x", head=(2, -2), orbit=1.2, cracks=1, bend=(1, -1)), B(f=1, crouch=3, lean=-1, near=(17, 13, -12), far=(-15, 13, 10), heart=1.15, eye="x", head=(5, 2), orbit=1.0, cracks=1), B(crouch=5, lean=1, near=(16, 16.6, 0), far=(-15, 16.6, 0), heart=0.1, eye="x", head=(6, 4), orbit=1.04, fallen=True, cracks=1),
             B(crouch=9, lean=3, near=(15, 13.6, 0), far=(-15, 13.6, 0), heart=0.1, orbit=1.04, fallen=True, eye="x", head=(8, 6))]
    for k in (0.0, 0.42, 0.76, 1.0, 1.0):
        death.append(_slump(k).done(True, "lodehulk.death"))
    for p, (x, y, r) in zip(death[2:], ((29, 28, 3.4), (30, 21, 3.0), (29, 13, 2.6), (30, 6, 2.2), (29, 0, 1.8), (30, -5, 1.5))):
        p.mote(x, y, r)
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("windup", windup), ("press", press), ("recover", recover), ("recover_hit", recover_hit), ("flinch", flinch), ("death", death)]


# --- Splicer (56x52, box 16x22) ------------------------------------------------------------------
def splicer(x=17.0, y=0.0, deg=0.0, ph=None, feet=((-3.5, 0.0), (4.0, 0.0)), needle=(9.0, -8.0, 60.0), off=(6.0, -8.0), f=0, hot=0.0, eye="open", loops=None, fling=0.0,
            slack=0, wound=1.0, face=0.0, wink=False, dark=False, thread=None, tag="splicer"):
    """A bobbin on thin legs. needle: (x, y, angle) of the hand that holds it; off: the other hand;
    loops: (x, y, radius[, tilt]) of the thread whirled overhead; fling: the thread shot out ahead; face: how far round it
    has spun (11 and more: away); thread: its loose end, by points; wink: one eye shut."""
    p = room(56, 52, 8, 12)
    fl = 39.0
    if ph is not None:
        a = 2 * math.pi * ph
        feet = tuple((bx + 4.5 * K.cos(a + d), max(0.0, K.sin(a + d)) * 3.5) for bx, d in ((0, 0), (0.6, math.pi)))
    o = (x, fl - 7 + y)
    q = local(o, deg)
    for i, (u, up) in enumerate(feet):
        a = q((-2.6 + 5 * i, -1))[0]
        b = (x + u, fl - up)
        kn = ik(a, (b[0], b[1] - 1.5), 4.6, 4.6, -1)
        rm = NIGHT if i == 0 else PEWTER
        p.limb(a, kn, 1.3, 1.1, rm)
        p.limb(kn, (b[0], b[1] - 1.2), 1.1, 1.0, rm)
        p.form(p.poly([(b[0] - 1.8, b[1]), (b[0] - 1.4, b[1] - 2.2), (b[0] + 1.6, b[1] - 2.2), (b[0] + 3.4, b[1])]), rm, 0.05)
    # far arm
    fh = q(off)[0]
    a = q((-4, -10))[0]
    el = ik(a, fh, 5.6, 5.6, 1)
    p.limb(a, el, 1.4, 1.1, NIGHT)
    p.limb(el, fh, 1.1, 1.0, NIGHT)
    p.ball(fh[0], fh[1], 1.7, 1.7, PLUM)
    # the bobbin: lower flange, thread, upper flange
    U, V = p.xf(o[0], o[1], deg)
    lo = p.poly(q((-7.6, 0.6), (-8.0, -2.0), (8.0, -2.0), (7.6, 0.6)))
    p.form(lo, PEWTER, -0.02, radius=2)
    w = 6.0 * wound
    core = p.blob(q((-w + 1, -1.6), (-w - 0.8, -6.5), (-w + 1, -11.5), (w - 1, -11.5), (w + 0.8, -6.5), (w - 1, -1.6)))
    p.form(core, OXBLOOD, 0.0)
    band = np.floor(V * 1.0 + U * 0.22).astype(int) % 3                       # turns of the thread
    p.put(core & R.erode(core) & (band == 0), OXBLOOD[2])
    p.put(core & R.erode(core) & (band == 1) & (U > 0.5) & (U < w - 1.5), OXBLOOD[5])
    # face: it looks out between the turns
    sl = p.poly(q((-3.6 - face, -8.8), (4.6 - face, -8.8), (4.6 - face, -5.2), (-3.6 - face, -5.2))) & core
    p.put(sl, INK)
    for u in (-2.0 - face, 1.8 - face):
        if abs(u) > w - 1:
            continue
        e = q((u, -7.0))[0]
        if eye == "x":
            p.put(p.rect(e[0] - 0.5, e[1], e[0] + 0.5, e[1]), S_D)
        else:
            p.eye(e[0], e[1] - 1, hot, shut=eye == "shut" or wink and u > 0)
    up = p.poly(q((-8.8, -11.0), (-8.0, -13.6), (-3.5, -15.6), (3.5, -15.6), (8.0, -13.6), (8.8, -11.0)))
    p.form(up, PEWTER, 0.06, radius=4)
    k_ = q((0, -16.8))[0]
    p.form(p.ell(k_[0], k_[1], 2.0, 1.7), PEWTER, 0.1)
    # near arm and the needle, as long as itself
    nh = q((needle[0], needle[1]))[0]
    a = q((6.4, -9))[0]
    el = ik(a, nh, 5.8, 5.8, -1 if needle[1] < -14 else 1)
    p.limb(a, el, 1.5, 1.3, PEWTER)
    p.limb(el, nh, 1.3, 1.1, PEWTER)
    an = needle[2]
    t, b = pol(nh, an, 11), pol(nh, an + 180, 5.5)
    if loops:                                                                 # whirled overhead
        X, Y = p.grid()
        tilt = loops[3] if len(loops) > 3 else 0.0
        c = (loops[0], loops[1])
        for r, col in ((loops[2], 4), (loops[2] * 0.62, 5)):
            d = np.sqrt((X - c[0]) ** 2 + ((Y - c[1] - (X - c[0]) * tilt) * 2.4) ** 2)
            m = np.abs(d - r) < 1.0
            p.under(R.dilate(m) & ~m & p.rect(-7, -11, 46, 37), INK)
            p.put(m & p.rect(-7, -11, 46, 37), OXBLOOD[col])
        p.cord([b, c], OXBLOOD, tone=4)
    m = p.taper(b, t, 1.2, 0.4)
    p.ring(m)
    p.put(m, PEWTER[6])
    p.put(m & ~R.shift(m, 0, -1) & p.ell(b[0], b[1], 9, 9), PEWTER[4])
    p.put(p.px(*pol(nh, an + 180, 4.6)), OXBLOOD[2])
    p.ball(nh[0], nh[1], 1.8, 1.8, PLUM)
    if fling:
        e = (min(44.0, nh[0] + 18 * fling), nh[1] - 1)
        p.cord([t, ((t[0] + e[0]) / 2, t[1] - 2), e], OXBLOOD, tone=5)
        p.star(math.floor(min(44, e[0])), math.floor(e[1]), 1, S_W, S_C)
    elif thread:
        p.cord([b, *thread], OXBLOOD, outline=False)
    elif not loops and thread is None:
        e = q((6.5, -3))[0]
        s = BEAT[f % 4] * 0.5
        p.cord([b, ((b[0] + e[0]) / 2 - 1, max(b[1], e[1]) + 1 + s), e], OXBLOOD, outline=False)
    if slack:                                                                 # its own thread round its feet
        for k in range(slack):
            y0 = fl - 1.4 - k * 1.8
            p.put((p.line((x - 9 + k * 2, y0), (x - 2, y0 - 1.4)) | p.line((x - 2, y0 - 1.4), (x + 5, y0 + 0.4)) | p.line((x + 5, y0 + 0.4), (x + 10 - k, y0 - 1))), OXBLOOD[5 - k % 2])
    if dark:
        p.dull()
    return p.done(True, tag)


def splicer_frames():
    """How it moves: busy. It scurries, stitches the air, whirls its thread until it hums; and cut the thread and it has its
    own legs tied together before it has understood."""
    B = splicer
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B(f=i, y=breath(i, 6), needle=(12.5, -6 + 0.8 * breath(i - 1, 6), 72 - 5 * breath(i - 1, 6)), off=(6, -5 + 0.8 * breath(i - 2, 6))) for i in range(6)]
    # It threads its needle: shuts an eye, misses, misses, has it, and holds it out to see how well that was done.
    eyelet = dict(needle=(12, -13, 96), deg=-2)
    look = [B(needle=(12.4, -9, 80), off=(7, -5), f=1), B(**eyelet, off=(6, -6), wink=True, f=1), B(**eyelet, off=(7.4, -7.6), wink=True, thread=((22, 27), (25, 25.6))), B(**eyelet, off=(8.6, -8.4), wink=True, y=0.6, thread=((24, 26), (29, 26.6))), B(**eyelet, off=(7.4, -7.6), wink=True, thread=((22, 27), (24, 25))),
            B(**eyelet, off=(8.8, -8.2), wink=True, y=0.6, thread=((24, 25), (28, 24.4))), B(y=-1, deg=-4, needle=(13, -15, 70), off=(4, -12), hot=0.5), B(y=-0.6, deg=-3, needle=(13, -14, 66), off=(4, -11), hot=0.5, f=1), B(needle=(12.8, -8, 72), off=(6, -6), f=2, eye="shut")]
    walk = []
    for i in range(8):
        a = 2 * math.pi * i / 8
        walk.append(B(f=i, ph=i / 8, y=-1.4 * abs(K.sin(a)), deg=6 + 4 * K.sin(2 * a), needle=(12.5, -7 + 1.4 * K.cos(2 * a - 0.8), 58 + 9 * K.sin(2 * a - 0.9)), off=(4 + 2 * K.cos(a), -5)))
    turn = [B(y=-0.6, face=8, needle=(7, -5, 110), off=(8, -6), feet=((-2, 0), (2.4, 0))), B(y=-1, face=30, needle=(3, -6, 120), off=(6, -6), feet=((-1, 0), (1.4, 1.4))), B(y=-1, face=-8, needle=(9, -5, 40), off=(-6, -6), feet=((-2, 1.4), (2, 0))), B(y=0.4, face=-2, deg=3, needle=(13, -6, 54), off=(3, -5), feet=((-4, 0), (4, 0)))]
    notice = [B(y=1.6, deg=3, needle=(12, -5, 62), off=(6, -4), eye="shut"), B(y=-3.4, deg=-7, needle=(12, -15, 84), off=(-9, -12), feet=((-3.4, 3), (4.4, 2)), hot=0.6), B(y=-1.4, deg=-5, needle=(12.4, -14, 80), off=(-8, -11), feet=((-4, 0), (4.6, 0)), hot=0.6), B(y=1, deg=3, needle=(13, -8, 62), off=(4, -6), feet=((-4.4, 0), (4.6, 0)))]
    # Round and round over its hat, wider with every turn, and the flat of it swings as it goes.
    windup = [B(y=1.4, deg=2, needle=(11, -11, 78), off=(-6, -6), loops=(25, 15, 3), hot=0.4), B(y=1, deg=-4, needle=(9, -15, 78), off=(-8, -9), loops=(21, 11, 6, 0.14), hot=0.4), B(y=0.4, deg=-6, needle=(8, -17, 86), off=(-9, -11), loops=(18, 8, 8.5, -0.14), feet=((-5, 0), (4.6, 0)), hot=0.6), B(y=0, deg=-8, needle=(7, -19, 88), off=(-10, -12), loops=(18, 5.6, 11, 0.13), feet=((-6, 0), (5, 0)), hot=0.6),
              B(y=-0.4, deg=-9, needle=(6.4, -20, 92), off=(-10.6, -13.6), loops=(17, 3.6, 13.5, -0.12), feet=((-6.4, 0), (5.4, 0)), hot=0.6), B(y=-1, deg=-10, needle=(6, -21, 96), off=(-11, -15), loops=(17, 2, 15.5, 0.1), feet=((-7, 0), (6, 0)), hot=1.0), B(y=-1.2, deg=-11, needle=(6, -21, 97), off=(-11, -15.4), loops=(16.6, 1.6, 17, -0.08), feet=((-7, 0), (6, 0)), hot=1.0),
              B(y=-0.6, deg=-14, needle=(5, -21, 104), off=(-11, -14), loops=(15.6, 2, 18, 0.1), feet=((-7.4, 0), (6.4, 1.6)), hot=1.0)]
    splice = [B(x=18, y=1.4, deg=18, needle=(11, -10, 2), off=(-10, -10), feet=((-9, 0), (8, 0)), fling=1.3, hot=1.0), B(x=18, y=1.2, deg=15, needle=(11, -10, 2), off=(-10, -9), feet=((-9, 0), (8, 0)), fling=1.3, hot=1.0), B(x=17.6, y=1, deg=11, needle=(10.4, -10, 4), off=(-9, -7), feet=((-8, 0), (7.4, 0)), fling=1.1), B(x=17, y=0.6, deg=7, needle=(9.4, -10.6, 14), off=(-8, -6.4), feet=((-7, 0), (6.4, 0)), fling=0.8),
              B(x=17, y=0, deg=3, needle=(9, -11, 26), off=(-7, -6), feet=((-6, 0), (6, 0)), fling=0.5)]
    # Done: a tug to see that it holds, and a nod.
    settle = [B(y=0.6, deg=-7, needle=(8, -9, 36), off=(4, -8), feet=((-5, 0), (5.4, 0)), wink=True), B(y=1.2, deg=5, needle=(12, -6, 66), off=(5, -5), eye="shut"), B(y=0.4, needle=(12.5, -6.6, 70), off=(6, -5), f=1)]
    tied = lambda y, d, **k: B(**{"y": y, "deg": d, "needle": (10, -4, -30), "off": (8, -3), "feet": ((-3, 0), (3, 0)), "slack": 3, "wound": 0.62, **k})  # noqa: E731
    recover = [B(y=-1, deg=-14, needle=(11, -13, 50), off=(-9, -14), feet=((-4, 0), (6, 3)), eye="x", slack=1, wound=0.85, thread=((8, 20), (4, 28), (9, 35))), tied(3, 12, eye="x"), tied(2, 9, eye="shut"), tied(1, -9, off=(-8, -4), needle=(11, -7, 10), f=1), tied(1, 10, off=(8, -6), needle=(11, -7, -20), f=2), tied(1, -11, off=(-8, -6), needle=(11, -8, 14), f=3), tied(-2.6, 2, feet=((-3, 3), (3, 3)), off=(-9, -10), needle=(12, -11, 30)),
               tied(2.4, 7, eye="shut", slack=2, wound=0.72), B(y=0.6, face=12, deg=-2, needle=(6, -6, 110), off=(8, -6), feet=((-2, 0), (2.4, 0)), slack=1, wound=0.84), B(y=0, face=-5, needle=(10, -6, 50), off=(-5, -6), feet=((-3, 0), (3, 0)), wound=0.95)]
    hurt = [B(x=16.6, deg=-24, needle=(10, -13, 24), off=(-9, -15), feet=((-3, 0), (8, 4)), eye="x", slack=1), B(x=17, deg=-12, needle=(10, -9, 44), off=(-8, -10), feet=((-3, 0), (6, 1.6)), eye="x", slack=1), B(y=1, deg=4, needle=(12, -6, 62), off=(4, -5), eye="shut")]
    hurt_back = [B(x=18, deg=26, needle=(10, -6, -6), off=(-9, -14), feet=((-7, 4), (3, 0)), eye="x", slack=1), B(x=17.6, deg=13, needle=(11, -6, 26), off=(-8, -9), feet=((-5, 1.6), (4, 0)), eye="x", slack=1), B(y=1, deg=-4, needle=(12, -7, 66), off=(5, -6), eye="shut")]
    # Somebody has hold of the end of it. It spins, and every turn there is less of it, until two flanges fall on each other.
    line = lambda k: lambda p: p.put(sum((p.line(a, b) for a, b in zip(k, k[1:])), np.zeros((p.h, p.w), bool)), OXBLOOD[4])  # noqa: E731
    run = lambda n, y=36.6: tuple((20 + 5.2 * i, y + (1.2 if i % 2 else -0.6)) for i in range(n))  # noqa: E731
    spin = lambda face, w, y, n, **k: B(**{"y": y, "needle": (9, -5, 70), "off": (-8, -7), "feet": ((-3, 0), (3, 0)), "face": face, "wound": w, "eye": "x", "thread": (), **k})  # noqa: E731
    death = [B(x=18, y=-1, deg=-28, needle=(11, -14, 40), off=(-9, -16), feet=((-3, 1), (7, 6)), eye="x", hot=1, slack=1), spin(0, 0.95, -2, 2, deg=4, off=(-10, -13), needle=(12, -13, 50)), spin(30, 0.82, -1.4, 4, deg=-5, off=(-10, -11), needle=(12, -11, 20)), spin(0, 0.64, -0.6, 5, deg=5, off=(-9, -8), needle=(11, -8, 0)), spin(30, 0.44, 0.6, 6, deg=-3, off=(-8, -5), needle=(11, -5, -20))]
    for p, n in zip(death[1:], (2, 4, 5, 6)):
        line(run(n))(p)
    for k in range(4):                                                                     # two flanges, a needle and a lot of thread
        p = room(56, 52, 8, 12)
        line(run(6))(p)
        line(((1, 37), (6, 35.4), (11, 37.4), (15, 36)))(p)
        y = (31, 34.4, 35.4, 35.4)[k]
        d = (-16, 9, -3, 0)[k]
        q = local((17, 37.4), 0)
        p.form(p.poly(q((-7.6, 0.6), (-8.0, -2.0), (8.0, -2.0), (7.6, 0.6))), PEWTER, -0.02, radius=2)
        q = local((17.6, y), d)
        p.form(p.poly(q((-8.8, 0), (-8.0, -2.6), (-3.5, -4.6), (3.5, -4.6), (8.0, -2.6), (8.8, 0))), PEWTER, 0.06, radius=4)
        c = q((0, -5.8))[0]
        p.form(p.ell(c[0], c[1], 2.0, 1.7), PEWTER, 0.1)
        b, t = ((30, 22), (40, 32)) if k == 0 else ((35, 23), (36.4, 38))                    # it sticks where it fell
        m = p.taper(b, t, 1.2, 0.4) & p.rect(0, 0, 47, 38)
        p.ring(m)
        p.put(m, PEWTER[6])
        if k:
            p.dull()
        p.done(True, "splicer.death")
        if k < 3:
            p.mote(20, (22, 13, 4)[k])
        death.append(p)
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("windup", windup), ("splice", splice), ("settle", settle), ("recover", recover), ("hurt", hurt), ("hurt_back", hurt_back), ("death", death)]


# --- effects ------------------------------------------------------------------------------------
def thudkin_wave_fx():
    """The thud running along the floor: a low wedge of broken flags pushed up one after another."""
    out = []
    for f in range(4):
        p = D(24, 16)
        b = (0, 1, 2, 1)[f]
        for x, h, w, l in ((5, 4 + (f % 2), 3, 2), (10, 7 + b * 0.5, 3.4, 3), (16, 10 + b, 4, 4)):
            p.block([(x - w, 15), (x - w + 1, 15 - h + 2), (x + l - 1, 15 - h), (x + w + 1.4, 15 - h + 4), (x + w, 15)], STONE if x > 6 else LEAD, radius=2)
        for k in range(3):
            q = (19 - k * 5 + (f + k) % 2, 3 + (f * 2 + k * 3) % 5)
            p.under(p.rect(q[0], q[1], q[0] + 1, q[1] + 1), S_M if k == 0 else STONE[5])
        p.put(p.line((18, 13), (21, 14)), S_C)
        p.done(True, "thudkin_wave")
        out.append(p)
    return [("roll", out)]


def glintwing_bolt_fx():
    """A sliver of starlight: hard hostile point ahead, shards behind."""
    out = []
    for f in range(4):
        p = D(24, 16)
        m = p.poly([(4, 8), (12, 4.6), (21, 8), (12, 11.4)])
        p.ring(m, NIGHT[1])
        p.put(m, S_M)
        p.put(p.poly([(7, 8), (13, 6), (20, 8), (13, 10)]), S_C)
        p.put(p.rect(12, 7, 17, 8), S_W)
        for k in range(3):
            x = 7 - k * 2 - (f + k) % 2
            y = (4, 11, 5)[(k + f) % 3]
            p.under(p.rect(x, y, x + 1, y), S_M)
        out.append(p.done(False, "glintwing_bolt"))
    return [("fly", out)]


def lacuna_ring_fx():
    """Where it will step out: an upright door-high ring of torn edge drawing itself shut on the floor."""
    out = []
    X, Y = R.grid(32, 48)
    for f in range(4):
        p = D(32, 48)
        d = np.sqrt(((X - 16) / 11.5) ** 2 + ((Y - 25) / 20.5) ** 2)
        an = np.degrees(np.arctan2((Y - 25) / 20.5, (X - 16) / 11.5)) % 360
        band = np.abs(d - 1) < 0.11
        gap = ((an + f * 11.25) % 45) < 9
        p.put(band & ~gap, fade(RIM_D, 255))
        p.put((np.abs(d - 1.02) < 0.055) & ~gap, fade(RIM, 255))
        p.put((d < 0.9) & (d > 0.78) & ~gap, fade(VOID[5], 150))
        for k in range(4):                                       # shards pointing in
            a = math.radians(k * 90 + 45 + f * 6)
            c = (16 + 11.5 * K.cos(a), 25 + 20.5 * K.sin(a))
            i = (16 + 6.5 * K.cos(a), 25 + 13 * K.sin(a))
            p.put(p.taper(c, i, 1.4, 0.4), S_C if f % 2 else S_M)
        fl = p.rect(5 + f % 2, 46, 26 - f % 2, 46)
        p.put(fl, S_C)
        p.put(p.rect(8, 45, 23, 45), S_M)
        p.rgba[0] = p.rgba[:, 0] = p.rgba[:, -1] = 0
        out.append(p)
    return [("ring", out)]


def assayer_weight_fx():
    out = []
    for f in range(4):
        p = D(16, 16)
        _weight(p, 8 + (0, 0.6, 0, -0.6)[f], 8 + (0.6, 0, -0.6, 0)[f], 3.8, f % 2 == 1, f * 90)
        out.append(p.done(False, "assayer_weight"))
    return [("fly", out)]


def lodehulk_ring_fx():
    """The press: weight thrown outwards. A hard bright rim runs to the edge of the danger (64 px), broken
    lead wedges on it; the middle stays open."""
    out = []
    X, Y = R.grid(128, 128)
    d = np.hypot(X - 64, Y - 64)
    an = np.degrees(np.arctan2(Y - 64, X - 64)) % 360
    for f in range(5):
        p = D(128, 128)
        r = (30, 48, 58, 62, 62.6)[f]
        w = (9, 8, 6, 4, 2)[f]
        al = (255, 255, 230, 150, 80)[f]
        teeth = 22.5
        t = np.abs(((an + f * 4) % teeth) / teeth * 2 - 1)                # 0 in the middle of a wedge
        band = (d <= r) & (d > r - w * (1.35 - t))
        if f >= 3:
            band &= ((an + f * 4) % teeth) < (15 if f == 3 else 9)
        p.put((d <= r + 1) & (d > r - w * 1.35 - 1) & R.dilate(band), fade(NIGHT[2], al))
        p.put(band, fade(LEAD[5], al))
        p.put(band & (d > r - w * 0.45), fade(S_M, al))
        p.put(band & (d > r - 1.6), fade(S_C, al))
        for k in range(16):                                      # chips dragged behind it
            a = k * 22.5 + 11
            rr = r - w - 5 - (k * 7 % 5) * 1.6
            if f < 4 and rr > 14:
                c = pol((64, 64), a, rr)
                p.put(p.poly([pol(c, a, 2.6), pol(c, a + 120, 1.8), pol(c, a - 120, 1.8)]), fade(LEAD[4 + k % 2], al))
        p.rgba[d > 63] = 0
        out.append(p)
    return [("press", out)]


ENEMIES = {
    "thudkin": rows(thudkin_frames),
    "glintwing": rows(glintwing_frames),
    "lacuna": rows(lacuna_frames),
    "assayer": rows(assayer_frames),
    "lintelhob": rows(lintelhob_frames),
    "lodehulk": rows(lodehulk_frames),
    "splicer": rows(splicer_frames),
}
ENEMY_FX = {
    "thudkin_wave": rows(thudkin_wave_fx),
    "glintwing_bolt": rows(glintwing_bolt_fx),
    "lacuna_ring": rows(lacuna_ring_fx),
    "assayer_weight": rows(assayer_weight_fx),
    "lodehulk_ring": rows(lodehulk_ring_fx),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
