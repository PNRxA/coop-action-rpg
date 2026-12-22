"""Bottoms: trousers, skirts, boots."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from redraw import doll_kit as D
from redraw.doll_kit import SECONDARY, TRIM, edge, lerp


def trousers(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        hp, kn, an, to = D.leg(sk, front)
        lg = D.taper(hp, kn, 2.4, 2.1) | D.cap(kn, lerp(kn, an, 0.6), 1.95)
        base, dark, light = (4, 3, 5) if front else (3, 2, 3)
        cv.part(lg, slot, base, [(edge(lg, -1, 0), dark), (edge(lg, 1, 0), light)])
        boot(sk, cv, front, 0.55)
    hips(sk, cv)


def boot(sk, cv, front, start=0.55, r=1.95):
    """Boot from `start` along the shin, with a sole and a turned cuff."""
    hp, kn, an, to = D.leg(sk, front)
    slot = 2 if front else 0
    s0 = lerp(kn, an, start)
    m = D.taper(s0, an, r, r - 0.25) | D.taper(an, to, 1.75, 1.5)
    dx, dy = to[0] - an[0], to[1] - an[1]
    l = math.hypot(dx, dy) or 1.0
    n = (-dy / l, dx / l)
    X, Y = R.grid(D.W, D.H)
    sole = np.round((X - an[0]) * n[0] + (Y - an[1]) * n[1], 6) > 0.6
    with cv.channel(SECONDARY):
        cv.part(m, slot, 3 if front else 2, [(edge(m, 1, -1), 4 if front else 3), (sole, 2 if front else 1)])
        c = D.cap(lerp(kn, an, start - 0.06), lerp(kn, an, start + 0.08), r + 0.1)
        cv.tone(c & (cv.slot == slot) & m, 5 if front else 3)


def hips(sk, cv, grow=0.4):
    F = D.torso_frame(sk)
    m = F.poly([(-3.3 - grow, -2.6), (3.0 + grow, -2.6), (3.2 + grow, 2.0), (-3.3 - grow, 2.0)])
    cv.part(m, 3, 4, [(edge(m, -1, 0), 3), (F.band(-2.4, -1.5), 2)], inner=D.flesh(sk) | cv.fill)


# (name, draw, what may be bare: "thigh shin foot")
BOTTOM = [("Trousers & Boots", trousers, "")]
