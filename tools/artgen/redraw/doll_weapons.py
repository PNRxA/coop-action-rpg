"""Weapons and profession tools (own colours)."""
from __future__ import annotations

import numpy as np

import raster as R
from redraw import doll_kit as D
from redraw.doll_kit import BONE, CRIMSON, GOLD, LEATHER, NAVY, STEEL, TEAL


class Grip:
    """The weapon's own axes: a = along it from the hand, b = across (+ = the lit side)."""

    def __init__(self, sk, deg=None):
        d = D.direction(sk.weapon_dir if deg is None else deg)
        n = (-d[1], d[0])
        if n[1] > 0.02 or (abs(n[1]) <= 0.02 and n[0] < 0):
            n = (-n[0], -n[1])
        self.d, self.n, self.h = d, n, sk.hand_f
        X, Y = R.grid(D.W, D.H)
        self.a = np.round((X - self.h[0]) * d[0] + (Y - self.h[1]) * d[1], 6)
        self.b = np.round((X - self.h[0]) * n[0] + (Y - self.h[1]) * n[1], 6)

    def at(self, s, t=0.0):
        return (self.h[0] + self.d[0] * s + self.n[0] * t, self.h[1] + self.d[1] * s + self.n[1] * t)


def sword(length, half, guard, gem):
    def draw(sk, cv):
        g = Grip(sk)
        a, b, at = g.a, g.b, g.at
        if sk.pose.tool == "sheathed":
            m = R.clean((a >= 2.0) & (a <= length - 1.5) & (np.abs(b) <= half * 0.9))
            cv.part(m, 6, 3, [(b > half * 0.2, 4), (a > length - 3.4, 2)], ramp=NAVY)
        else:
            w = np.minimum(half, (length + 0.4 - a) * 0.62)
            m = R.clean((a >= 2.0) & (np.abs(b) <= w) & (a <= length))
            cv.part(m, 6, 4, [(b < -half * 0.30, 3), (b > half * 0.22, 6), ((a > length - 2.4) & (b > -half * 0.3), 6),
                              (a < 3.6, 3)], ramp=STEEL)
        cv.part(D.cap(at(-1.8), at(1.0), 0.75), 6, 4, ramp=LEATHER, soft=1)
        cv.part(D.cap(at(1.5, -guard), at(1.5, guard), 0.8), 6, 4,
                [(b > guard * 0.45, 5), (b < -guard * 0.45, 3)], ramp=GOLD, soft=1)
        cv.part(D.disc(at(-2.4), 0.8), 6, 4, ramp=TEAL if gem else GOLD, soft=1)
    return draw


def draw_tool(sk, cv, kind):
    """The pick, the fishing rod and the mallet of the profession rows: the same for every weapon."""
    g = Grip(sk, sk.pose.tool_dir)
    a, b, at = g.a, g.b, g.at
    if kind == "pick":
        cv.part(D.cap(at(-2.5), at(8.6), 0.8), 6, 4, [(b > 0.3, 5)], ramp=LEATHER)
        curve = 8.9 - 0.10 * b * b
        head = (np.abs(b) <= 5.2) & (np.abs(a - curve) <= 1.25 - 0.17 * np.abs(b))
        cv.part(R.clean(head | D.disc(at(8.6), 1.5)), 6, 4, [(a > curve + 0.3, 5), (a < curve - 0.5, 3)], ramp=STEEL, soft=1)
    elif kind == "rod":
        cv.part(D.cap(at(-2.8), at(2.6), 0.85), 6, 4, ramp=LEATHER)
        tip = at(14.0)
        cv.put(D.line(at(3.0), at(9.0)), LEATHER[4], 6)
        cv.put(D.line(at(9.0), tip), LEATHER[5], 6)
        end = (tip[0], min(42.0, sk.hand_f[1] + 9.0))
        cv.put(D.line((tip[0], tip[1] + 1), end), (170, 174, 190, 255), 6)
        fx, fy = int(end[0]), int(end[1])
        cv.put(R.rect(D.W, D.H, fx, fy + 1, fx + 1, fy + 1), BONE[5], 6)
        cv.put(R.rect(D.W, D.H, fx, fy + 2, fx + 1, fy + 2), CRIMSON[4], 6)
    else:
        cv.part(D.cap(at(-2.0), at(5.6), 0.8), 6, 4, [(b > 0.3, 5)], ramp=LEATHER)
        head = R.clean((a >= 4.6) & (a <= 8.2) & (np.abs(b) <= 3.0))
        cv.part(head, 6, 4, [(b > 0.9, 5), (b < -1.4, 3)], ramp=STEEL, soft=1)


WEAPON = [("Shortblade", sword(9.5, 1.55, 1.9, False)), ("Longblade", sword(14.0, 1.5, 2.7, True))]
