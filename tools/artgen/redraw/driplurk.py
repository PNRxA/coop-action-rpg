"""Driplurk (48x40): a fat, tar-heavy tick that hangs from ceilings on gluey pads and drops.

One creature for all rows, described by heights over the surface it sticks to: `up=True` hangs it
from the ceiling (surface above pixel row 0), otherwise it stands on the floor (last row 30).
Light always comes from above, so the ceiling rows are drawn, not flipped. Everything that names
it is teal and gluey: the sac in the abdomen, the pads, the strings, the eyes.

How it moves: it has all the time in the world and it sticks. Nothing of it lets go at once: pads draw strings,
the sac swings on after the body has stopped, and when it lands it spreads before it is itself again.

Poses are written in the pixels of a 32x32 cell; the sheet's has 8 px more on either side. What hangs has the
ceiling at the top edge of the cell, what stands has 8 px more above it (`sprite_feet`, `sprite_feet_hanging`).
What falls is drawn over the floor it falls to.

`driplurk_glow` is the readability overlay the game pulses over the body: the outline on the side
that faces the players, eyes and sac, made from the finished frames so it can't drift from them.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.bloomspitter import tidy
from redraw.foe_kit import mirrored, streaks

HUNG, STOOD = canvas(48, 40, 8, 0), canvas(48, 40, 8, 8)
FLOOR = 30
C = K.ramp("1b1534", "2f2b55", "4c4d80", "7078a4", "a3b0c4", "dbe3d6")      # wet chitin, blue violet
G = K.TEAL
B = K.BONE
PI = 3.141592653589793
RIM = (110, 235, 225)


def quad(a, b, c, n=5):
    return [tuple((1 - t) ** 2 * a[i] + 2 * t * (1 - t) * b[i] + t * t * c[i] for i in (0, 1))
            for t in (k / n for k in range(n + 1))]


class Lurk:
    """The pose helper: P(x, h) = the pixel at height h over the surface."""

    def __init__(self, up, hung=None):
        self.s = (HUNG if (up if hung is None else hung) else STOOD)()
        self.up = up

    def P(self, *pts):
        return [(x, h if self.up else FLOOR - h) for x, h in pts]

    def part(self, m, ramp, tones, cuts=None, bias=0.0, line=0):
        """Ink towards the outside, the ramp's darkest tone inside."""
        s = self.s
        m = m & s.rect(-7, -s.at[1], 38, 38 if self.up else FLOOR - 1)
        ring = R.dilate(m) & ~m
        was = s.alpha
        s.put(ring & ~was, K.INK)
        s.put(ring & was, ramp[line])
        s.solid(m, ramp, tones=tones, cuts=cuts, bias=bias, outline=None)
        return m

    def leg(self, hip, knee, foot, near, stuck=True, goo=0.0):
        """Two thick segments and a gluey pad. `goo`: how far the pad's string has stretched."""
        s = self.s
        a, k, f = self.P(hip, knee, foot)
        m = s.limb([a, k], 1.9 if near else 1.5, 1.4) | s.limb([k, f], 1.5 if near else 1.3, 1.1 if near else 0.9)
        self.part(m, C, (1, 2, 3) if near else (1, 2), cuts=(0.34, 0.74) if near else (0.70,))
        # the pad: a flat drop of glue
        if stuck:
            w = 2.6 if near else 2.0
            p = s.poly(self.P((foot[0] - w, 0), (foot[0] + w, 0), (foot[0] + w * 0.5, 1.9), (foot[0] - w * 0.5, 1.9)))
            if goo:
                p |= s.line(*self.P((foot[0], 0), (foot[0], foot[1])))
        else:
            p = s.ell(f[0], f[1], 1.8, 1.5)
        self.part(p, G, (2, 3) if near else (1, 2), cuts=(0.55,))


EYES = {                                 # the near eye and a smaller far one
    "open": ("....", "cw.c", "tc.t"),
    "wide": ("ww.c", "ww.w", "tc.t"),
    "mean": ("....", "c..t", "ww.w"),
    "shut": ("....", "....", "tt.t"),
}
EYE_KEY = {"t": G[3], "c": K.hx("8ff0e0"), "w": K.hx("dcfff4")}


def lurk(up=True, x=15.0, h=8.6, sx=1.0, sy=1.0, head=(0.0, 0.0), deg=0.0, sac=0.5, hot=0, eye="open", jaw=0.3,
         near=None, far=None, drip=0, strings=(), stuck=True, puddle=None, drops=(), hung=None, bubble=None):
    """h: height of the body's centre, sx / sy: squash, sac: how far the abdomen sac swells,
    near / far: (hip dx, knee, foot) of the legs, foot (x, height); drip: length of the drop
    that hangs from the sac; strings: (x, from, to) glue strings behind the body; puddle:
    (from, to) glue on the floor; drops: (x, y, r) in pixels, flying glue; bubble: (x, r) in the puddle."""
    L = Lurk(up, hung)
    s = L.s

    if puddle:
        a, b = puddle
        m = s.poly([(a, FLOOR), (a + 1.5, FLOOR - 1.6), (a + 5, FLOOR - 2.4), (b - 4, FLOOR - 2.2), (b - 1, FLOOR - 1.2), (b, FLOOR)])
        L.part(m, G, (2, 3), cuts=(0.62,))
        if bubble:
            bx, br = bubble
            L.part(s.ell(bx, FLOOR - 1.4 - br * 0.6, br, br), G, (3, 4), cuts=(0.6,))
    for x0, a, b in strings:
        m = s.poly([(x0 - 1.7, a), (x0 + 1.7, a), (x0 + 0.6, a + (b - a) * 0.4), (x0 + 0.9, b), (x0 - 0.9, b), (x0 - 0.6, a + (b - a) * 0.4)])
        L.part(m, G, (2, 3), cuts=(0.5,))
    for hip, knee, foot in far or ():
        L.leg(hip, knee, foot, False, stuck, stuck and foot[1] > 1.6)
    cx, cy = L.P((x, h))[0]

    def T(*pts):
        return K.xform(pts, (cx, cy), deg, sx, sy)

    # the sac: glowing glue in the rear of the abdomen
    r = 3.6 + 1.6 * sac
    qx, qy = T((-5.6, 1.8) if up else (-6.8, -2.4))[0]
    m = s.ell(qx, qy, r * 1.05, r)
    if drip and up:
        m |= s.poly([(qx - 1.8, qy + r - 1.4), (qx + 1.8, qy + r - 1.4), (qx + 0.8, qy + r + drip), (qx - 0.8, qy + r + drip)])
    L.part(m, G, ((1, 2, 3), (2, 3, 4), (3, 4, 5))[hot], cuts=(0.30, 0.66))
    # abdomen and shoulder: one heavy shell of three plates
    shell = s.blob(T(*((-8.0, -0.6), (-6.4, -4.4)) if up else ((-6.8, 3.4), (-5.4, -1.6)), (-1.6, -6.0), (3.6, -5.2), (6.6, -2.0),
                     (6.4, 2.4), (3.0, 5.2), *((-0.8, 4.8), (-2.6, 2.0), (-5.0, 0.8)) if up else ((-2.6, 4.8),)))
    L.part(shell, C, (1, 2, 3, 4), cuts=(0.26, 0.52, 0.88))
    for px in (-3.4, 0.8):
        c = s.line(*T((px - 0.6, -7), (px + 0.6, -3.4), (px + 0.2, 0.2)))
        s.put(c & shell, C[1])
    for hip, knee, foot in near or ():
        L.leg(hip, knee, foot, True, stuck, stuck and foot[1] > 1.6)
    # head, low and forward: a pair of hooked fangs and the eyes
    hx, hy = T((7.4 + head[0], (1.4 if up else 0.2) + head[1]))[0]
    for a, b, c, tones in (((-1.4, 2.4), (-2.4 - jaw, 4.6), (-0.6 - jaw * 0.6, 6.6), (2, 3)),
                           ((2.8, 1.8), (4.4 + jaw, 4.2), (2.8 + jaw * 0.6, 6.6), (3, 4))):
        q = [(hx + u, hy + w) for u, w in (a, b, c)]
        L.part(s.limb(q, 1.4, 0.5), B, tones, cuts=(0.45,))
    hd = s.blob([(hx - 4.0, hy - 0.6), (hx - 1.8, hy - 3.6), (hx + 1.8, hy - 3.6), (hx + 4.4, hy - 0.6), (hx + 3.8, hy + 2.6),
                 (hx + 0.4, hy + 3.8), (hx - 3.0, hy + 2.8)])
    L.part(hd, C, (1, 2, 3), cuts=(0.24, 0.62))
    s.stamp(EYES[eye], round(hx), round(hy) - 1, EYE_KEY)
    for x0, y0, q in drops:
        L.part(s.ell(x0, y0, q, q), G, (3, 4), cuts=(0.6,))
    return s


def hang(x=15.0, h=9.6, d=(0, 0, 0, 0), k=0.0, lift=(0, 0, 0, 0), **kw):
    """Four legs on the ceiling: near rear, near front, far rear, far front. d: foot offsets along
    the ceiling, k: knees away from it, lift: the pads let go, on a string of glue."""
    near = [((x - 3.6, h - 2.0), (x - 10.4 + d[0] * 0.5, h - 3.6 + k), (x - 9.4 + d[0], 1.0 + lift[0])),
            ((x + 3.0, h - 2.4), (x + 6.6 + d[1] * 0.5, h - 5.2 + k), (x + 5.4 + d[1], 1.0 + lift[1]))]
    far = [((x - 1.6, h - 2.6), (x - 4.8 + d[2] * 0.5, h - 5.0 + k), (x - 3.0 + d[2], 1.0 + lift[2])),
           ((x + 5.0, h - 2.6), (x + 12.4 + d[3] * 0.5, h - 4.6 + k), (x + 11.6 + d[3], 1.0 + lift[3]))]
    return lurk(True, x, h, near=near, far=far, **kw)


def stand(x=16.0, h=7.6, wide=0.0, knee=0.0, d=(0, 0, 0, 0), lift=(0, 0, 0, 0), **kw):
    """The same four legs on the floor, knees above the hips: they carry the weight."""
    near = [((x - 2.2, h - 1.6), (x - 5.6 - wide, h - 1.8 + knee), (x - 7.6 - wide + d[0], 1.0 + lift[0])),
            ((x + 2.6, h - 1.6), (x + 5.0 + wide, h + 0.4 + knee), (x + 4.4 + wide + d[1], 1.0 + lift[1]))]
    far = [((x - 1.0, h - 1.6), (x - 3.0 - wide, h + knee), (x - 3.4 - wide + d[2], 1.0 + lift[2])),
           ((x + 6.0, h - 1.6), (x + 9.6 + wide, h + 1.4 + knee), (x + 10.8 + wide + d[3], 1.0 + lift[3]))]
    return lurk(False, x, h, near=near, far=far, **kw)


def free(up, x, h, legs, **kw):
    """In the air: `legs` = 4 x (knee dx, knee dy, foot dx, foot dy) from the centre, y down."""
    v = 1 if up else -1
    hips = ((-3.4, 1.0), (3.0, 1.0), (-1.0, 1.0), (5.0, 0.6))
    ls = [((x + a, h + v * b), (x + kx, h + v * ky), (x + fx, h + v * fy)) for (a, b), (kx, ky, fx, fy) in zip(hips, legs)]
    return lurk(up, x, h, near=ls[:2], far=ls[2:], stuck=False, **kw)


AIR = ((-7.6, 4.0, -11.6, 8.0), (7.4, 4.2, 10.4, 8.6), (-4.0, 5.6, -7.4, 10.4), (10.2, 0.4, 13.0, 5.0))


def frames():
    """Everything it is called after happens in `cling`: a drop forms, and falls."""
    cling = [hang(hot=1, sac=0.4),
             hang(h=9.8, hot=1, sac=0.5, k=0.2),
             hang(h=10.1, hot=1, sac=0.6, drip=1, head=(0, 0.1), k=0.4),
             hang(h=10.5, hot=1, sac=0.7, drip=2, head=(0, 0.3), k=0.7),
             hang(h=10.7, hot=1, sac=0.75, drip=4, head=(0, 0.5), k=0.9),
             hang(h=10.0, hot=1, sac=0.45, head=(0, 0.9), k=0.3, drops=((9.4, 23.4, 1.5),)),
             hang(h=9.5, hot=1, sac=0.36, head=(0, 0.5), k=0.0, drops=((9.4, 31.4, 1.2),)),
             hang(h=9.6, hot=1, sac=0.4, head=(0, 0.1))]
    # It shifts its weight, lifts a pad off its string and has a look at who is down there.
    cling_look = [hang(h=10.0, hot=1, sac=0.45, head=(0, 0.6), eye="shut"),
                  hang(x=14.6, h=10.6, hot=1, sac=0.55, head=(0.4, 1.8), k=0.7, lift=(0, 1.6, 0, 0)),
                  hang(x=14.4, h=11.0, hot=1, sac=0.6, head=(0.8, 2.8), k=1.0, lift=(0, 3.4, 0, 0), d=(0, 1.5, 0, 0), eye="wide"),
                  hang(x=14.4, h=11.0, hot=1, sac=0.6, head=(-0.6, 3.2), k=1.0, lift=(0, 3.0, 0, 0), d=(0, 2.0, 0, 0), jaw=0.9),
                  hang(x=14.4, h=11.0, hot=1, sac=0.6, head=(1.2, 2.6), k=1.0, lift=(0, 3.4, 0, 0), d=(0, 1.0, 0, 0), eye="wide"),
                  hang(x=14.6, h=10.6, hot=1, sac=0.55, head=(0.4, 1.8), k=0.7, lift=(0, 1.4, 0, 1.6), jaw=1.0),
                  hang(x=15.0, h=10.0, hot=1, sac=0.45, head=(0, 0.6), k=0.3, lift=(0, 0, 0, 0.9), eye="shut"),
                  hang(h=9.6, hot=1, sac=0.4, head=(0, 0.1))]
    # It draws itself up against the rock, the sac fills and lights, and one pad after another lets go.
    drop_windup = [hang(h=8.8, sx=1.02, sy=0.94, sac=0.6, hot=1, eye="mean", jaw=0.8, k=1.0, head=(-0.2, 0.4)),
                   hang(h=7.6, sx=1.06, sy=0.86, sac=1.0, hot=2, eye="wide", jaw=1.4, k=2.4, d=(0, 1, -1, 0), head=(-0.4, 0.6)),
                   hang(h=7.2, sx=1.08, sy=0.82, sac=1.2, hot=2, eye="wide", jaw=1.8, k=2.8, d=(-1, 1, -1, 1), head=(-0.6, 0.6)),
                   hang(h=8.6, sx=1.04, sy=0.90, sac=1.3, hot=2, eye="wide", jaw=2.0, k=1.8, d=(-1, 1, -1, 1), lift=(0, 3.0, 0, 3.4), head=(0, 1.4)),
                   hang(h=12.0, sx=0.98, sy=1.04, sac=1.3, hot=2, eye="wide", jaw=2.2, k=2.0, d=(0, 0, 0, 0), lift=(4.0, 5.0, 3.0, 5.0), head=(0.4, 2.0))]

    def falling(sx, sy, legs, string, deg=10, **kw):
        return free(True, 15.0, 15.0, legs, sac=0.9, hot=2, eye="wide", jaw=1.8, deg=deg, sx=sx, sy=sy, hung=False,
                    strings=tuple((x, -8, to) for x, to in string), **kw)
    SPREAD = ((-9.6, -4.0, -11.2, 1.6), (7.6, 2.4, 6.0, 9.4), (-5.4, 4.4, -4.0, 10.6), (11.6, -4.0, 13.4, 3.4))
    TRAIL = ((-8.0, -7.0, -6.0, -12.0), (6.0, -6.0, 4.0, -11.0), (-4.0, -6.4, -2.0, -12.4), (10.0, -6.0, 9.6, -11.6))
    drop = [falling(0.90, 1.18, TRAIL, ((9.0, 5), (17.0, 4))),
            falling(0.96, 1.08, SPREAD, ((9.0, 3), (17.0, 1)), 12),
            falling(0.98, 1.06, tuple((a, b - 1.4, c - 1.0, d - 1.8) for a, b, c, d in SPREAD), ((9.0, -2),), 9)]
    streaks(drop[0], (4, -6, 4, 4, G[2]), (23, -7, 23, 2, C[2]), (28, -5, 28, 3, G[1]))
    streaks(drop[1], (3, -6, 3, 1, G[2]), (25, -7, 25, -1, C[2]))
    # Flat as a dropped cushion; then the legs find out where they are.
    SPLAT = dict(eye="shut", hot=1, jaw=0.2)
    settle = [stand(h=4.4, sx=1.24, sy=0.62, wide=3.0, knee=0.6, sac=1.0, puddle=(-3, 34), drops=((-3, 23, 1.5), (34, 22, 1.4), (1, 17, 1.0)), **SPLAT),
              stand(h=5.6, sx=1.14, sy=0.78, wide=2.0, knee=2.0, sac=0.3, puddle=(0, 31), drops=((-5, 26.4, 1.2), (36, 26, 1.1)), **SPLAT),
              stand(h=9.0, sx=0.96, sy=1.08, wide=-0.4, knee=0.2, sac=0.9, hot=1, eye="mean", jaw=0.8, deg=-6, head=(0, 0.8), puddle=(4, 27)),
              stand(h=7.0, sx=1.03, sy=0.96, hot=1, sac=0.4, jaw=0.5, eye="mean", head=(0, -0.4))]
    idle = [stand(hot=1, sac=0.5, jaw=0.5, eye="mean"),
            stand(h=7.3, hot=1, sac=0.6, jaw=0.5, eye="mean"),
            stand(h=6.9, hot=1, sac=0.7, jaw=0.7, eye="mean", head=(0, 0.3), knee=0.3),
            stand(h=6.9, hot=1, sac=0.65, jaw=0.9, eye="mean", head=(0, 0.5), knee=0.3),
            stand(h=7.3, hot=1, sac=0.55, jaw=0.7, eye="mean", head=(0, 0.3))]
    # It walks as on glue, because it does: two feet stretch off the floor, the other two carry it over.
    walk = []
    for i in range(8):
        u = i / 8
        swing = lambda q: ((q % 1.0) / 0.5 * 2 - 1) * -2.6 if q % 1.0 < 0.5 else ((q % 1.0 - 0.5) / 0.5 * 2 - 1) * 2.6
        up = lambda q: 0.0 if q % 1.0 < 0.5 else 4.2 * K.sin(PI * ((q % 1.0 - 0.5) * 2))
        ph = (u, u + 0.5, u + 0.5, u)
        bob = K.sin(4 * PI * (u + 0.05))
        walk.append(stand(x=15.6, h=7.7 + 0.7 * bob, d=tuple(swing(q) for q in ph), lift=tuple(up(q) for q in ph), hot=1,
                          sac=0.5 + 0.2 * K.sin(4 * PI * (u - 0.1)), jaw=0.5 + 0.3 * bob, eye="mean",
                          deg=2.5 * K.sin(2 * PI * u), head=(0, -0.5 * K.sin(4 * PI * (u - 0.08)))))
    turn = [mirrored(stand(x=16.0, h=6.8, hot=1, sac=0.7, jaw=0.4, eye="mean", head=(-2.0, 0.6), wide=-0.6, lift=(0, 2, 0, 2)), 24),
            mirrored(stand(x=16.0, h=7.4, sx=0.78, hot=1, sac=0.8, jaw=0.2, eye="shut", head=(-3.4, 1.0), wide=-2.4, lift=(3, 0, 2, 0)), 24),
            stand(x=16.0, h=7.6, sx=0.80, hot=1, sac=0.3, jaw=0.4, eye="mean", head=(-2.4, 0.8), wide=-2.0, lift=(0, 3, 0, 2)),
            stand(x=16.4, h=7.2, hot=1, sac=0.8, jaw=0.8, eye="mean", head=(0.6, 0), d=(0, 1, 0, 1), deg=3)]
    notice = [stand(h=6.4, sy=0.92, hot=1, sac=0.5, jaw=0.2, eye="shut"),
              stand(h=9.4, sx=0.96, sy=1.06, hot=1, sac=0.8, jaw=1.8, eye="wide", deg=-8, head=(0, -1.2), lift=(0, 0, 0, 2)),
              stand(h=9.0, sx=0.98, sy=1.04, hot=1, sac=0.6, jaw=1.2, eye="wide", deg=-6, head=(0, -0.8)),
              stand(h=7.0, hot=1, sac=0.6, jaw=1.6, eye="mean", head=(0.4, 0.4), deg=3)]
    # Down between its own knees, the sac pumped up behind it like a fist.
    windup = [stand(h=6.8, sx=1.02, sy=0.94, wide=0.3, knee=1.0, eye="mean", hot=1, sac=0.7, jaw=0.8, deg=3),
              stand(h=5.8, sx=1.06, sy=0.84, wide=0.8, knee=2.4, eye="mean", hot=2, sac=0.9, jaw=1.2, head=(0, 0.4), deg=6),
              stand(x=15.0, h=5.4, sx=1.08, sy=0.80, wide=1.2, knee=3.4, eye="mean", hot=2, sac=1.2, jaw=1.4, head=(-0.2, 0.2), deg=11),
              stand(x=14.2, h=5.2, sx=1.08, sy=0.80, wide=1.6, knee=4.2, eye="mean", hot=2, sac=1.5, jaw=1.6, head=(-0.6, 0), deg=16, d=(0, 1, 0, 1)),
              stand(x=13.6, h=5.2, sx=1.10, sy=0.78, wide=1.8, knee=4.6, eye="wide", hot=2, sac=1.8, jaw=2.0, head=(-0.8, -0.2), deg=19, d=(0, 2, 0, 2))]
    pounce = [free(False, 17.0, 12.0, ((-9.0, 5.0, -15.0, 11.0), (9.0, -1.0, 14.0, -2.0), (-6.0, 6.0, -12.0, 13.0), (11.4, -3.0, 16.0, -5.0)),
                   sx=1.24, sy=0.84, deg=-24, eye="wide", hot=2, sac=0.2, jaw=2.2, head=(1.0, 0)),
              free(False, 15.6, 15.0, AIR, sx=1.12, sy=0.92, deg=-16, eye="wide", hot=1, sac=0.5, jaw=2.0, head=(0.6, 0)),
              free(False, 15.0, 15.0, tuple((a, b - 2.0, c * 0.9, d - 2.0) for a, b, c, d in AIR),
                   sx=1.02, sy=1.0, deg=0, eye="wide", hot=1, sac=0.8, jaw=1.6),
              free(False, 15.0, 14.6, ((-8.0, -1.0, -10.0, 4.0), (8.0, 3.0, 11.0, 10.0), (-4.0, 2.0, -6.0, 8.0), (11.0, 1.0, 14.0, 8.0)),
                   sx=1.02, sy=1.02, deg=14, eye="wide", hot=1, sac=1.0, jaw=2.0, head=(0, 0.6))]
    streaks(pounce[0], (-6, 24, 1, 20, G[2]), (-5, 29, 3, 25, C[2]), (-3, 16, 3, 13, G[1]))
    # Home on its own thread, hand over hand, with its back to the floor it has given up on.
    climb = []
    for i in range(6):
        u = i / 6
        a, b = 2.6 * K.sin(2 * PI * u), 2.6 * K.sin(2 * PI * (u + 0.5))
        h = 13.0 - 0.9 * K.sin(4 * PI * u)
        x = 15.0
        near = [((x - 3.6, h + 1.0), (x - 8.4, h - 2.0 + b * 0.4), (x - 2.0, h - 8.0 + b)),
                ((x + 3.0, h - 2.4), (x + 7.4, h - 5.0 + a * 0.5), (x + 1.4, h - 10.0 + a))]
        far = [((x - 1.6, h - 1.0), (x - 5.6, h - 4.6 + a * 0.4), (x, h - 9.0 + a)),
               ((x + 5.0, h - 1.0), (x + 9.6, h - 3.0 + b * 0.5), (x + 2.0, h - 7.0 + b))]
        climb.append(lurk(True, x, h, near=near, far=far, stuck=False, strings=((x + 0.4, 0, h - 1),), hot=1, sac=0.5 + 0.2 * K.sin(4 * PI * (u - 0.1)),
                          head=(0, 0.6 + 0.5 * K.sin(4 * PI * (u - 0.08))), jaw=0.4, eye="open", deg=5 * K.sin(2 * PI * u)))
    hurt = [stand(x=12.6, h=8.6, sx=0.94, sy=1.04, deg=-24, eye="shut", hot=1, sac=1.2, jaw=2.0, lift=(0, 2, 0, 5), d=(-1, 0, -1, 0), head=(-1.6, -1.0)),
            stand(x=14.0, h=8.2, deg=-15, eye="shut", hot=1, sac=0.8, jaw=1.4, lift=(0, 0, 0, 3.4), d=(0, -1, 0, -1), head=(-1, -0.6)),
            stand(x=15.4, h=6.8, deg=4, eye="mean", hot=1, sac=0.4, jaw=0.6, head=(0.2, 0.4))]
    hurt_back = [stand(x=18.0, h=7.0, sx=1.06, sy=0.92, deg=20, eye="shut", hot=1, sac=0.2, jaw=2.0, lift=(4.4, 0, 3, 0), d=(0, 1, 0, 1), head=(0.8, 0.8)),
                 stand(x=17.2, h=7.2, deg=12, eye="shut", hot=1, sac=0.9, jaw=1.2, lift=(2.4, 0, 1.6, 0), head=(0.4, 0.6)),
                 stand(x=16.4, h=8.0, deg=-3, eye="mean", hot=1, sac=0.6, jaw=0.6)]
    # The sac bursts, it goes over on its back in its own glue; legs fold one by one, and the last of its breath
    # comes up through the puddle as a bubble.
    death = [stand(x=14.0, h=8.4, deg=-24, eye="shut", hot=2, sac=1.3, jaw=1.8, lift=(0, 3, 0, 5), d=(0, 0, 0, -1), head=(-1, 0)),
             stand(x=14.6, h=10.0, sx=0.96, sy=1.06, deg=-44, eye="wide", hot=2, sac=1.9, jaw=2.2, lift=(1, 7, 2, 9), head=(-1.4, 0)),
             free(False, 15.6, 9.6, ((-8, -4.0, -6.6, -10.4), (4.4, -6.4, 2.4, -12.0), (-3.4, -6.0, -2.6, -11.4), (9.6, -4.0, 9.4, -9.4)),
                  sy=-0.96, eye="shut", hot=1, sac=0.2, jaw=1.0, puddle=(0, 24), drops=((2, 11, 1.8), (9.4, 4.6, 1.4), (-1, 18.4, 1.4), (-4, 24, 1.2), (20, 6, 1.1))),
             free(False, 15.6, 8.2, ((-8, -4.0, -5.0, -8.8), (4.4, -6.0, 0.6, -9.0), (-3.4, -6.0, -0.6, -9.6), (9.6, -4.0, 6.4, -7.6)),
                  sy=-0.86, eye="shut", sac=-0.1, jaw=0.7, puddle=(0, 27), drops=((-4, 27, 1.1), (0, 22, 1.2))),
             free(False, 15.6, 6.4, ((-7.4, -3.0, -4.6, -5.8), (3.8, -4.6, 0.6, -5.6), (-3.0, -4.4, -1.0, -8.6), (9.6, -2.4, 6.4, -4.6)),
                  sx=1.06, sy=-0.74, eye="shut", sac=-0.4, jaw=0.4, puddle=(-1, 30)),
             free(False, 15.6, 5.2, ((-6.8, -2.4, -4.0, -4.4), (3.4, -3.4, 0.4, -4.0), (-3.0, -3.4, -1.0, -5.0), (9.4, -1.6, 6.4, -3.2)),
                  sx=1.08, sy=-0.62, eye="shut", sac=-0.7, jaw=0.3, puddle=(-2, 32), bubble=(31, 1.4)),
             free(False, 15.6, 4.6, ((-6.4, -2.0, -3.4, -3.4), (3.0, -2.6, 0.2, -2.8), (-3.0, -2.6, -1.0, -3.4), (9.2, -1.0, 6.4, -2.4)),
                  sx=1.1, sy=-0.54, eye="shut", sac=-1.0, jaw=0.2, puddle=(-2, 35), bubble=(31, 2.6)),
             free(False, 15.6, 4.4, ((-6.4, -2.0, -3.4, -3.0), (3.0, -2.4, 0.2, -2.6), (-3.0, -2.4, -1.0, -3.0), (9.2, -1.0, 6.4, -2.2)),
                  sx=1.1, sy=-0.50, eye="shut", sac=-1.0, jaw=0.2, puddle=(-3, 36), drops=((28, 23, 0.9), (34, 23.4, 0.9)))]
    rows = {"cling": cling, "cling_look": cling_look, "drop_windup": drop_windup, "drop": drop, "settle": settle, "idle": idle,
            "walk": walk, "turn": turn, "notice": notice, "windup": windup, "pounce": pounce, "climb": climb, "hurt": hurt,
            "hurt_back": hurt_back, "death": death}
    for r in rows.values():
        for f in r:
            if f.at[1]:
                f.rgba[FLOOR + 1 + f.at[1]:] = 0
            tidy(f, (*G[3:], *EYE_KEY.values()))
    return rows


def glow():
    """The overlay, frame for frame from the finished sheet: a cyan rim on the outline (stronger
    underneath, where the players are), the sac in its own colours, eyes and hot glue brighter."""
    out = {}
    for name, row in frames().items():
        out[name] = []
        for f in row:
            src = f.rgba
            a = src[..., 3] > 0
            pad = np.pad(a, 1, constant_values=True)         # the cell edge is the surface: no rim there
            below, right, left, above = ~pad[2:, 1:-1], ~pad[1:-1, 2:], ~pad[1:-1, :-2], ~pad[:-2, 1:-1]
            g = np.zeros_like(src)
            g[a & (left | right | above)] = (*RIM, 120)
            g[a & below] = (*RIM, 190)
            r_, g_, b_ = (src[..., i].astype(int) for i in range(3))
            goo = a & (g_ >= 160) & (b_ >= 140) & (r_ <= 60)
            hot = a & (g_ >= 215) & (b_ >= 180) & (r_ <= 222) & (g_ - r_ >= 35)
            g[goo] = src[goo]
            g[hot] = (200, 255, 250, 255)
            out[name].append(g)
    return out


ENEMIES = {"driplurk": frames}
ENEMY_FX = {"driplurk_glow": glow}
