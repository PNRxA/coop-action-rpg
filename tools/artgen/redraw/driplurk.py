"""Driplurk (32x32): a fat, tar-heavy tick that hangs from ceilings on gluey pads and drops.

One creature for all rows, described by heights over the surface it sticks to: `up=True` hangs it
from the ceiling (surface above pixel row 0), otherwise it stands on the floor (last row 30).
Light always comes from above, so the ceiling rows are drawn, not flipped. Everything that names
it is teal and gluey: the sac in the abdomen, the pads, the strings, the eyes.

`drop` frame 1 is seen twice by the game: held during the wind-up, still hanging (row 0 at the
ceiling), and in free fall (row 30 at the feet). The body therefore hangs low on two strings.

`driplurk_glow` is the readability overlay the game pulses over the body: the outline on the side
that faces the players, eyes and sac, made from the finished frames so it can't drift from them.
"""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw.bloomspitter import tidy

CELL = 32
FLOOR = 30
C = K.ramp("1b1534", "2f2b55", "4c4d80", "7078a4", "a3b0c4", "dbe3d6")      # wet chitin, blue violet
G = K.TEAL
B = K.BONE
RIM = (110, 235, 225)


def quad(a, b, c, n=5):
    return [tuple((1 - t) ** 2 * a[i] + 2 * t * (1 - t) * b[i] + t * t * c[i] for i in (0, 1))
            for t in (k / n for k in range(n + 1))]


class Lurk:
    """The pose helper: P(x, h) = the pixel at height h over the surface."""

    def __init__(self, up):
        self.s = K.Spr(CELL)
        self.up = up

    def P(self, *pts):
        return [(x, h if self.up else FLOOR - h) for x, h in pts]

    def part(self, m, ramp, tones, cuts=None, bias=0.0, line=0):
        """Ink towards the outside, the ramp's darkest tone inside."""
        s = self.s
        m = m & s.rect(1, 0, 30, FLOOR - (0 if self.up else 1))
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
         near=None, far=None, drip=0, strings=(), stuck=True, puddle=None, drops=()):
    """h: height of the body's centre, sx / sy: squash, sac: how far the abdomen sac swells,
    near / far: (hip dx, knee, foot) of the legs, foot (x, height); drip: length of the drop
    that hangs from the sac; strings: (x, from, to) glue strings behind the body; puddle:
    (from, to) glue on the floor; drops: (x, y, r) in pixels, flying glue."""
    L = Lurk(up)
    s = L.s

    if puddle:
        a, b = puddle
        m = s.poly([(a, FLOOR), (a + 1.5, FLOOR - 1.6), (a + 5, FLOOR - 2.4), (b - 4, FLOOR - 2.2), (b - 1, FLOOR - 1.2), (b, FLOOR)])
        L.part(m, G, (2, 3), cuts=(0.62,))
    for x0, a, b in strings:
        m = s.poly([(x0 - 1.7, a), (x0 + 1.7, a), (x0 + 0.6, a + (b - a) * 0.4), (x0 + 0.9, b), (x0 - 0.9, b), (x0 - 0.6, a + (b - a) * 0.4)])
        L.part(m, G, (2, 3), cuts=(0.5,))
    for hip, knee, foot in far or ():
        L.leg(hip, knee, foot, False, stuck)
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
        L.leg(hip, knee, foot, True, stuck)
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


def frames():
    cling = [hang(hot=1, sac=0.4),
             hang(h=9.9, hot=1, sac=0.55, drip=1, k=0.3),
             hang(h=10.6, hot=1, sac=0.7, drip=3, head=(0, 0.3), k=0.8),
             hang(h=10.1, hot=1, sac=0.45, head=(0, 0.8), k=0.4, drops=((9.4, 22.4, 1.3),))]
    crawl = [hang(x=15.0, h=9.6, d=(2, -2, -2, 1), hot=1, sac=0.4),
             hang(x=15.4, h=10.4, d=(0.6, 0, 0, 0), lift=(0, 2.4, 2.4, 0), hot=1, sac=0.55, head=(0, 0.5), k=0.6),
             hang(x=15.0, h=9.6, d=(-1.6, 2, 2, -2), hot=1, sac=0.4),
             hang(x=15.4, h=10.4, d=(0, 0.6, 0, -1), lift=(2.4, 0, 0, 2.4), hot=1, sac=0.55, head=(0, -0.4), k=0.6)]
    drop = [hang(h=7.6, sx=1.06, sy=0.86, sac=1.0, hot=2, eye="wide", jaw=1.4, k=2.4, d=(0, 1, -1, 0), head=(-0.4, 0.6)),
            free(True, 15.0, 16.0, ((-9.6, -4.0, -11.2, 1.6), (7.6, 2.4, 6.0, 9.4), (-5.4, 4.4, -4.0, 10.6), (11.6, -4.0, 13.4, 3.4)),
                 sac=0.9, hot=2, eye="wide", jaw=1.6, deg=10, strings=((9.0, 0, 13), (17.0, 0, 12)))]
    pounce = [stand(h=5.8, sx=1.06, sy=0.84, wide=0.8, knee=2.4, eye="mean", hot=2, sac=0.9, jaw=1.2, head=(0, 0.4), deg=6),
              free(False, 15.0, 15.0, ((-7.6, 4.0, -11.6, 8.0), (7.4, 4.2, 10.4, 8.6), (-4.0, 5.6, -7.4, 10.4), (10.2, 0.4, 13.0, 5.0)),
                   sx=1.08, sy=0.94, deg=-10, eye="wide", hot=1, sac=0.6, jaw=1.6, head=(0.4, 0)),
              stand(hot=1, sac=0.5, jaw=0.5, eye="mean")]
    hurt = [stand(x=14.6, h=8.0, deg=-16, eye="shut", hot=1, sac=0.8, jaw=1.4, lift=(0, 0, 0, 4), d=(0, -1, 0, -1), head=(-1, -0.6))]
    death = [stand(x=15.0, h=8.4, deg=-22, eye="shut", hot=2, sac=1.2, jaw=1.6, lift=(0, 3, 0, 5), d=(0, 0, 0, -1), head=(-1, 0)),
             free(False, 15.6, 9.0, ((-8, -4.0, -5.6, -9.4), (4.4, -6.4, 1.4, -10.0), (-3.4, -6.0, -1.6, -10.4), (9.6, -4.0, 7.4, -8.4)),
                  sy=-0.92, eye="shut", hot=1, sac=0.2, jaw=1.0, puddle=(2, 24), drops=((4, 13, 1.6), (9.4, 8.6, 1.2), (3, 19.4, 1.2))),
             free(False, 15.6, 6.0, ((-7.4, -3.0, -4.6, -5.8), (3.8, -4.6, 0.6, -5.6), (-3.0, -4.4, -1.0, -6.4), (9.6, -2.4, 6.4, -4.6)),
                  sx=1.06, sy=-0.72, eye="shut", sac=-0.4, jaw=0.4, puddle=(2, 28)),
             free(False, 15.6, 4.6, ((-6.4, -2.0, -3.4, -3.4), (3.0, -2.6, 0.2, -2.8), (-3.0, -2.6, -1.0, -3.4), (9.2, -1.0, 6.4, -2.4)),
                  sx=1.1, sy=-0.52, eye="shut", sac=-1.0, jaw=0.2, puddle=(2, 29))]
    rows = {"cling": cling, "crawl": crawl, "drop": drop, "pounce": pounce, "hurt": hurt, "death": death}
    for r in rows.values():
        for f in r:
            f.rgba[FLOOR + 1:] = 0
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
