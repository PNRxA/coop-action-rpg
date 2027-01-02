"""The afterlight that hangs by a boss's hall (docs/REMATCHES.md): an iron hoop on a post, and in it light with no
lamp round it. Asleep it is a mote that drifts on its own track; lit it has opened like an eye, as tall as the
hoop, and leaks upwards. 32x56, anchor (16, 55); the light's middle is (16, 20)."""
from __future__ import annotations

import math

import artkit as K
from artkit import EMBER, INK, IRON, STONE

R = K.R
MID = (16, 20)
WHITE = K.hx("ffffff")


def hoop(f, lit):
    s = K.Spr(32, 56)
    foot = s.poly([(8, 55), (9, 51), (12, 49), (20, 49), (23, 51), (24, 56), (8, 56)])           # a cut stone
    s.put(R.dilate(foot) & ~foot, INK)
    s.put(foot, STONE[2])
    s.put(foot & ~R.shift(foot, 0, 1), STONE[4])
    s.put(foot & s.rect(8, 54, 23, 55), STONE[1])
    s.put(s.line((15, 51), (13, 54)) & foot, STONE[1])
    post = s.rect(15, 33, 16, 49)
    s.put(R.dilate(post) & ~post & ~foot, INK)
    s.put(post, IRON[3])
    s.put(s.rect(15, 33, 15, 49), IRON[1])
    knot = s.rect(13, 40, 18, 42)
    s.put(R.dilate(knot) & ~knot & ~post, INK)
    s.put(knot, IRON[3])
    s.put(s.rect(13, 40, 18, 40), IRON[4])
    x, y = MID
    ring = s.ell(x, y, 13.2, 13.8) & ~s.ell(x, y, 10.6, 11.2)
    s.put((R.dilate(ring) & ~ring), INK)
    s.put(ring, IRON[2])
    s.put(ring & ~R.shift(ring, 1, 1), IRON[4])
    s.put(ring & ~R.shift(ring, -1, -1), IRON[1])
    for a in (0, 60, 120, 180, 240, 300):               # notches, as on a dial that turns
        px, py = K.polar(x, y, 12.1, a + (f * 15 if lit else 0))
        s.put(s.rect(round(px) - 1, round(py) - 1, round(px), round(py)) & ring, IRON[5] if lit else IRON[3])
    return s


def asleep(f, n=6):
    s = hoop(f, False)
    a = 2 * math.pi * f / n
    x, y = MID[0] + 3.4 * K.cos(a), MID[1] + 2 + 2.2 * K.sin(a)
    for back, tone in ((2, 1), (1, 2)):                 # where it was
        b = a - back * 0.5
        s.put(s.ell(MID[0] + 3.4 * K.cos(b), MID[1] + 2 + 2.2 * K.sin(b), 1.5, 1.5), EMBER[tone])
    s.put(s.ell(x, y, 2.6, 2.6), EMBER[3])
    s.put(s.ell(x, y, 1.6, 1.6), EMBER[5])
    return s


def awake(f, n=8):
    s = hoop(f, True)
    x, y = MID
    w = (5.2, 5.9, 6.4, 6.0, 5.3, 4.9, 4.6, 4.9)[f]
    k = (0, 1, 1, 0, 0, -1, -1, 0)[f]
    eye = lambda u, v: s.blob([(x, y - v), (x + u * 0.8, y - v * 0.4), (x + u, y + 1), (x + u * 0.7, y + v * 0.55), (x, y + v),
                               (x - u * 0.7, y + v * 0.55), (x - u, y + 1), (x - u * 0.8, y - v * 0.4)])
    s.put(eye(w + 1.6, 10.4 + k), EMBER[3])
    s.put(eye(w, 8.6 + k), EMBER[4])
    s.put(eye(w * 0.56, 6.6 + k), EMBER[5])
    s.put(s.ell(x, y + 1, w * 0.3, 3.6), WHITE)
    for j, (dx, at) in enumerate(((-4, 0), (3, 3), (-1, 5), (5, 6))):                           # it leaks upwards, over the hoop
        t = (f + at) % n
        yy = y - 8 - 2 * t
        if yy >= 1:
            s.put(s.rect(x + dx, yy, x + dx + (1 if t < 4 else 0), yy + (1 if t < 5 else 0)), EMBER[4 if t < 5 else 3])
    return s


PROPS = {"afterlight": lambda: {"asleep": [asleep(f) for f in range(6)], "lit": [awake(f) for f in range(8)]}}
