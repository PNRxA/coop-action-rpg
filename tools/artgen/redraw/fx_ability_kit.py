"""Brushes of the players' ability effects: tapered strokes along any curve, sweeps on a ring, petals.

The rules of the shared language are in fx_kit.py. Everything here returns masks or paints flat tones.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import Spr
from redraw import fx_kit as fx

R = kit.R
SOLID, SMEAR, VEIL = fx.SOLID, fx.SMEAR, fx.VEIL


def taper(t, lead=0.5, power=0.9):
    """Width 0..1 along a stroke: a smooth swell, thickest at `lead`, pointed at both ends."""
    k = t / lead if t < lead else (1 - t) / (1 - lead)
    return round(kit.sin(1.570796 * min(max(k, 0.0), 1.0)) ** power, 6)


def stroke(s, pts, width, lead=0.5, power=0.9):
    """Mask of a brush stroke through `pts` (a dense path). `width` px at its thickest point, a clean
    one pixel line towards the ends."""
    m = R.empty(s.w, s.h)
    X, Y = R.grid(s.w, s.h)
    thin, n = [], len(pts) - 1
    for i, (x, y) in enumerate(pts):
        w = width * taper(i / n, lead, power) if n else width
        if w < 1.5:
            p = (int(np.floor(round(x, 4))), int(np.floor(round(y, 4))))
            if not thin or thin[-1] != p:
                thin.append(p)
            continue
        r = w / 2
        x0, x1 = max(int(x - r - 1), 0), max(int(x + r + 2), 0)
        y0, y1 = max(int(y - r - 1), 0), max(int(y + r + 2), 0)
        d = (X[y0:y1, x0:x1] - x) ** 2 + (Y[y0:y1, x0:x1] - y) ** 2
        m[y0:y1, x0:x1] |= np.round(d, 5) <= r * r
    return m | s.px(*_no_corners(thin))


def _no_corners(path):
    """Drops the corner pixels of a one pixel line, so it steps diagonally."""
    out = []
    for i, p in enumerate(path):
        if out and i + 1 < len(path):
            (ax, ay), (bx, by) = out[-1], path[i + 1]
            if abs(ax - bx) == 1 and abs(ay - by) == 1:
                continue
        out.append(p)
    return out


def curve(*pts, steps=24):
    """A dense smooth path through hand-placed points."""
    return kit.spline(list(pts), closed=False, steps=steps)


def orbit(cx, cy, r0, r1, a0, a1, squash=1.0, tilt=0.0):
    """A dense path on a ring from angle a0 to a1; the radius glides from r0 to r1 (a spiral), `squash`
    flattens the ring and `tilt` turns the flattened ring."""
    n = max(int(abs(a1 - a0) * max(r0, r1) / 40), 6)
    pts = [kit.polar(0, 0, r0 + (r1 - r0) * i / n, a0 + (a1 - a0) * i / n) for i in range(n + 1)]
    return kit.xform([(x, y * squash) for x, y in pts], (cx, cy), tilt)


def sweep(s, cx, cy, r, a0, a1, width, lead=0.7, squash=1.0, tilt=0.0, r0=None, power=0.9):
    """Mask of a crescent whose OUTER edge runs at radius r (from r0, if it spirals). a1 is the leading end."""
    r0 = r if r0 is None else r0
    n = max(int(abs(a1 - a0) * r / 40), 8)
    pts = []
    for i in range(n + 1):
        t = i / n
        w = max(width * taper(t, lead, power), 1.0)
        x, y = kit.polar(0, 0, r0 + (r - r0) * t - w / 2, a0 + (a1 - a0) * t)
        pts.append((x, y * squash))
    return stroke(s, kit.xform(pts, (cx, cy), tilt), width, lead, power)


def blade(s, cx, cy, r, a0, a1, width, ramp, tones=(3, 4, 5), lead=0.7, back=None, **kw):
    """A crescent in flat layers that share the outer edge: body, light, core. `back` = (width, alpha) of a
    smear on its inner side."""
    if back:
        s.put(sweep(s, cx, cy, r, a0, a1, back[0], lead, **kw), fx.a(ramp[tones[0]], back[1]))
    span = a1 - a0
    for k, tone in enumerate(tones):
        part = (1.0, 0.58, 0.26)[k]
        cut = (0.0, 0.12, 0.3)[k]
        s.put(sweep(s, cx, cy, r - (k > 0), a0 + span * cut, a1 - span * 0.04 * k, width * part, lead, **kw), ramp[tone])


def carousel(slots, f, n, step=1):
    """Marks on a ring that hand their place to the next one: after n frames every mark sits exactly where
    the `step`-th next one was, so uneven marks turn in a closed loop. slots: [(angle, values...)], rising."""
    out, count = [], len(slots)
    t = f / n
    for i, here in enumerate(slots):
        there = slots[(i + step) % count]
        turn = there[0] + 360 * ((i + step) // count) - here[0]
        out.append((here[0] + turn * t, *(p + (q - p) * t for p, q in zip(here[1:], there[1:]))))
    return out


def petal(s, cx, cy, deg, r0, r1, width, curl=0.0, belly=0.55):
    """A leaf or petal with curved sides from radius r0 to its rounded tip at r1. curl bends the tip
    sideways (px, + = clockwise), belly is where it is widest."""
    ln, w = r1 - r0, width / 2
    pts = [(r0, 0), (r0 + ln * belly * .45, -w * .72 + curl * .08), (r0 + ln * belly, -w + curl * .3),
           (r0 + ln * .86, -w * .6 + curl * .72), (r1, curl), (r0 + ln * .86, w * .56 + curl * .66),
           (r0 + ln * belly, w + curl * .3), (r0 + ln * belly * .45, w * .72 + curl * .08)]
    return s.blob(kit.xform(pts, (cx, cy), deg))


def rim(mask, n=1):
    """The outer n pixels of a mask."""
    m = mask
    for _ in range(n):
        m = R.erode(m)
    return mask & ~m


def lit(mask, dx=-1, dy=1):
    """Its edge that faces the light (upper right)."""
    return mask & ~R.shift(mask, dx, dy)


def dot(s, x, y, col, w=2, h=2):
    """A small chunk of light or dirt, never a single pixel."""
    x, y = int(np.floor(x)), int(np.floor(y))
    s.put(s.rect(x, y, x + w - 1, y + h - 1), col)


def frames(cell, n, draw):
    """n canvases of size `cell`, each painted by draw(sprite, frame)."""
    out = []
    for f in range(n):
        s = Spr(*cell)
        draw(s, f)
        out.append(s)
    return out


def entry(cell, anchor, n, fps, loop, note, draw, rows=None):
    """A VFX table entry. draw(sprite, frame), or draw(sprite, frame, row) for sheets with rows."""
    if rows:
        def sheet():
            return {row: frames(cell, n, lambda s, f, row=row: draw(s, f, row)) for row in rows}
    else:
        def sheet():
            return frames(cell, n, draw)
    return dict(cell=cell, anchor=anchor, fps=fps, loop=loop, note=note, draw=sheet)
