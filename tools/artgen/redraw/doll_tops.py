"""Tops 1-22: (name, draw, how far the sleeves cover: 0 none, 1 to the elbow, 2 to the wrist)."""
from __future__ import annotations

from redraw import doll_garment as G
from redraw import doll_kit as D
from redraw import doll_tops2


def tunic(sk, cv):
    G.far_sleeve(sk, cv, 1.0)
    G.body(sk, cv, hem=2.0, flare=0.8)
    G.belt(sk, cv)
    G.collar(sk, cv)
    G.near_sleeve(sk, cv, 1.1, cuff=5)


TOP = [("Tunic", tunic, 1.0)] + doll_tops2.TOP
