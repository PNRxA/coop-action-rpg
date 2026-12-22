"""Cosmetic companions (`companions/<id>.png` + `<id>_glow.png`): small original critters that
follow their owner. 16x16 cells, anchor (8, 15) (feet / the bottom of a hovering body), facing
right; rows `idle` (4 frames) and `move` (4 frames). The glow sheet holds the pixels that stay lit
in the dark (drawn unshaded on top). Full colour (not dyed).
"""
from __future__ import annotations

import json
import math
import os

import numpy as np
from PIL import Image

import raster as R
from palette import (INK, hx, AMBER, CREAM, ORANGE, RED, RUST, EMBER_D, LEAF, LIME, MOSS, MOSS_D, SPRING,
                     CYAN, AQUA, TEAL, TEAL_D, STONE, STONE_L, STONE_LL, STONE_D, STEEL, STEEL_L, STEEL_D,
                     MIST, LILAC, MAUVE, PLUM, NIGHT, DUSK, BONE, WHITE, EARTH_L, GOLD)

C = 16
ROWS = [("idle", 4), ("move", 4)]


class Px:
    def __init__(self):
        self.rgba = np.zeros((C, C, 4), dtype=np.uint8)
        self.glow = np.zeros((C, C), dtype=bool)

    def put(self, m, col, glow=False):
        self.rgba[m] = col
        self.glow[m] = glow
        if not glow:
            self.glow[m] = False

    def shape(self, m, fill, shade=None, hi=None, glow=False):
        ring = R.dilate(m, diag=False) & ~m
        self.put(ring & (self.rgba[..., 3] == 0), INK)
        self.put(m, fill, glow)
        if shade is not None:
            low = m & ~R.shift(m, 0, -1)
            self.put(low, shade, glow)
        if hi is not None:
            top = m & ~R.shift(m, 0, 1)
            self.put(top, hi, glow)


def E(cx, cy, rx, ry, rot=0.0):
    return R.ellipse(C, C, cx, cy, rx, ry, rot)


def P_(pts):
    return R.polygon(C, C, pts)


def glow_moth(p, f, moving):
    bob = [0, -1, -1, 0][f]
    flap = [0, 1, 2, 1][f] if moving else [0, 1, 0, 1][f]
    y = 9 + bob
    wing = P_([(7, y - 1), (2, y - 4 - flap), (1, y + 1), (6, y + 2)])
    p.shape(wing, MIST, LILAC, WHITE)
    p.put(E(3.5, y - 1.5, 0.8, 0.8), AMBER, glow=True)
    body = E(8.5, y, 2.4, 1.6)
    p.shape(body, CREAM, AMBER, WHITE, glow=True)
    p.put(R.line(C, C, (10, y - 1), (12.5, y - 4 + bob * 0.3)), DUSK)
    p.put(E(10, y - 0.5, 0.5, 0.5), INK)


def potlid_crab(p, f, moving):
    step = [0, 1, 0, -1][f] if moving else 0
    lift = [0, 0, -1, 0][f] if not moving else 0
    lid = E(8, 10 + lift, 5.4, 2.6) & ~R.rect(C, C, 0, 11 + lift, C, C)
    for k, x in enumerate((4, 6, 10, 12)):
        dx = step if k % 2 else -step
        p.put(R.line(C, C, (x, 11), (x + dx - 0.5, 14)), RUST)
    p.shape(R.rect(C, C, 3, 10 + lift, 13, 12 + lift), STEEL_D)
    p.shape(lid, STEEL, STEEL_D, STEEL_L)
    p.put(E(8, 6.8 + lift, 1.0, 0.8), STEEL_L)
    for x in (10, 12):
        p.put(R.line(C, C, (x, 10 + lift), (x + 1, 8 + lift)), RED)
        p.put(R.rect(C, C, x + 0.6, 7.2 + lift, x + 1.8, 8.2 + lift), INK)
    p.shape(E(13.5, 10.5 + lift, 1.4, 1.0), RED, RUST)


def spark(p, f, moving):
    bob = [0, -1, 0, 1][f]
    r = [2.2, 2.6, 2.2, 1.9][f]
    core = E(8, 8 + bob, r, r)
    for k in range(4):
        a = f * 0.7 + k * math.pi / 2
        q = (8 + 4.6 * math.cos(a), 8 + bob + 4.6 * math.sin(a))
        p.put(R.ellipse(C, C, q[0], q[1], 0.6, 0.6), AMBER, glow=True)
    if moving:
        p.put(R.line(C, C, (2, 9 + bob), (5, 8 + bob)), ORANGE, glow=True)
    p.shape(core, ORANGE, RED, CREAM, glow=True)
    p.put(E(8.6, 7.4 + bob, 0.9, 0.9), WHITE, glow=True)


def moss_sprite(p, f, moving):
    hop = [0, -1, -2, -1][f] if moving else [0, 0, -1, 0][f]
    body = E(8, 11 + hop, 4.0, 3.6)
    p.shape(body, LEAF, MOSS, LIME)
    for x, h in ((5, 3), (8, 4), (11, 3)):
        p.put(R.line(C, C, (x, 8 + hop), (x + 0.5, 8 + hop - h)), MOSS)
        p.put(E(x + 0.6, 8 + hop - h, 0.7, 0.7), SPRING, glow=True)
    p.put(R.rect(C, C, 9, 10 + hop, 10, 11 + hop) | R.rect(C, C, 11, 10 + hop, 12, 11 + hop), AQUA, glow=True)
    p.put(R.rect(C, C, 6, 14 + min(0, hop + 1), 7, 15) | R.rect(C, C, 9, 14 + min(0, hop + 1), 10, 15), MOSS_D)


def lantern_jelly(p, f, moving):
    bob = [0, -1, -1, 0][f]
    bell = E(8, 7 + bob, 4.4, 3.6) & ~R.rect(C, C, 0, 8 + bob, C, C)
    for k, x in enumerate((5, 7, 9, 11)):
        sw = math.sin(f * 1.4 + k) * (1.2 if moving else 0.6)
        p.put(R.line(C, C, (x, 8 + bob), (x + sw - (1.0 if moving else 0), 13 + bob)), CYAN, glow=True)
    p.shape(bell, AQUA, CYAN, WHITE, glow=True)
    p.put(E(8, 6 + bob, 1.4, 1.2), CREAM, glow=True)
    p.put(R.rect(C, C, 9, 6 + bob, 10, 7 + bob), TEAL_D)


def pebble_snail(p, f, moving):
    stretch = [0, 1, 2, 1][f] if moving else 0
    foot = R.rect(C, C, 2, 12, 13 + stretch * 0.5, 14)
    p.shape(foot, BONE, EARTH_L)
    p.put(R.line(C, C, (12 + stretch * 0.5, 12), (13 + stretch * 0.5, 9)), BONE)
    p.put(E(13.2 + stretch * 0.5, 8.6, 0.6, 0.6), INK)
    shell = E(7, 9, 4.0, 3.6)
    p.shape(shell, STONE_L, STONE, STONE_LL)
    for k in range(10):
        a = k * 0.62
        rr = 0.4 + k * 0.28
        p.put(R.ellipse(C, C, 7 + rr * math.cos(a), 9 + rr * math.sin(a), 0.45, 0.45), STONE_D)


def ember_newt(p, f, moving):
    step = [0, 1, 0, -1][f] if moving else 0
    tail = [(2, 12), (5, 11.5), (7, 11)]
    sway = [0, 0.6, 0, -0.6][f]
    t = R.tapered(C, C, (1.5, 11 + sway), (7, 11), 0.5, 1.3)
    p.shape(t, ORANGE, RUST)
    p.put(E(2.0, 11 + sway, 0.8, 0.8), CREAM, glow=True)
    body = E(9, 10.6, 3.6, 2.2)
    p.shape(body, RED, EMBER_D, ORANGE)
    for x, d in ((7, step), (11, -step)):
        p.put(R.line(C, C, (x, 12), (x + d, 14)), EMBER_D)
    head = E(12.8, 9.4, 2.2, 1.9)
    p.shape(head, RED, EMBER_D, ORANGE)
    p.put(R.rect(C, C, 13, 8, 14, 9), AMBER, glow=True)
    p.put(R.rect(C, C, 8, 10, 9, 11) | R.rect(C, C, 10, 10, 11, 11), AMBER, glow=True)


def ink_bat(p, f, moving):
    bob = [0, -1, 0, 1][f]
    flap = [2, 0, -2, 0][f]
    y = 8 + bob
    w = P_([(6, y), (1, y - 2 + flap), (2, y + 2 + flap * 0.5), (4, y + 1), (6, y + 3)])
    w2 = P_([(10, y), (15, y - 2 + flap), (14, y + 2 + flap * 0.5), (12, y + 1), (10, y + 3)])
    p.shape(w | w2, PLUM, NIGHT, MAUVE)
    body = E(8, y + 1, 2.2, 2.4)
    p.shape(body, DUSK, NIGHT, MAUVE)
    p.put(P_([(6.4, y - 1.2), (7, y - 3), (7.6, y - 1.2)]) | P_([(8.4, y - 1.2), (9, y - 3), (9.6, y - 1.2)]), DUSK)
    p.put(R.rect(C, C, 8, y, 9, y + 1) | R.rect(C, C, 9.5, y, 10.5, y + 1), CREAM)


def breath_wisp(p, f, moving):
    """A little curl of the Soughmother's breath: a pale swirl with teal gill-lights."""
    bob = [0, -1, 0, 1][f]
    y = 9 + bob
    tail = P_([(3, y + 1), (6, y - 1), (8, y), (6, y + 2)])
    p.shape(tail, hx("cfd6d8"), hx("5a6270"), hx("f2f4ee"))
    body = E(9, y, 3.2, 2.6)
    p.shape(body, hx("a8c4d0"), hx("3c4a60"), hx("e6f4f4"))
    sw = [0, 1, 0, -1][f]
    p.put(R.line(C, C, (11, y - 2 + sw), (13, y - 4)), hx("cfd6d8"))
    p.put(R.rect(C, C, 9, y, 10, y + 1) | R.rect(C, C, 11, y, 12, y + 1), AQUA, glow=True)


def fathom_ray(p, f, moving):
    """A hand-sized lantern-ray from the deep: flat wings that ripple, a lamp in its belly."""
    flap = [1.5, 0, -1.5, 0][f]
    y = 8 + [0, 0, 1, 0][f]
    wing = P_([(3, y + flap), (8, y - 2), (13, y + flap), (8, y + 2.5)])
    p.shape(wing, hx("6a8298"), hx("23283a"), hx("a8c4d0"))
    p.put(R.line(C, C, (8, y + 2), (6 - [0, 1, 0, -1][f], y + 5)), hx("c06478"))
    p.put(E(8, y + 0.5, 1.2, 1.0), AMBER, glow=True)
    p.put(R.rect(C, C, 10, y - 1, 11, y), AQUA, glow=True)


def drowned_wisp(p, f, moving):
    """A drowned light that decided to come along: a lime flame asleep in a bubble of dark water."""
    bob = [0, -1, -1, 0][f]
    y = 8 + bob
    ball = E(8, y, 5.2, 5.2)
    p.shape(ball, hx("14352e"), hx("0e2f2a"), hx("2f6e5c"))
    p.put(ball & ~R.erode(ball) & ~R.shift(ball, 1, 1), hx("6cb092"))
    lean = (-0.8 if moving else [0.0, 0.5, 0.0, -0.5][f])
    fl = P_([(5.6, y + 1), (8 + lean, y - 4.2), (10.6, y + 1)]) | E(8.1, y + 1.2, 2.7, 2.2)
    p.put(fl, hx("b8e04a"), glow=True)
    p.put(E(8.3, y + 1.4, 1.7, 1.5) | (fl & E(8 + lean * 0.6, y - 1.0, 0.8, 1.6)), hx("e6ff80"), glow=True)
    p.put(R.rect(C, C, 7, y + 1, 7, y + 1) | R.rect(C, C, 9, y + 1, 9, y + 1), hx("35501c"))   # eyes shut
    p.put(R.rect(C, C, 5, y - 3, 6, y - 3) | R.rect(C, C, 4, y - 2, 4, y - 2), hx("dff5d8"))
    bx, by = [(12, 4), (13, 3), (13, 2), (12, 5)][f]
    p.put(R.rect(C, C, bx, by, bx, by), hx("dff5d8"))
    if moving:
        p.put(R.rect(C, C, 1 + f % 2, y + 1, 1 + f % 2, y + 1), hx("b8e04a"), glow=True)


FERRY_CRAB = [   # rows 1..12; L/w the passenger, t/h/g the skiff, c/r/R/d the crab, W/K its eyes
    "......L.........",
    ".....LwL........",
    ".....LLL........",
    "..t..lLl...t....",
    "..ttttttttttt...",
    "...hggggggggh...",
    ".c.chhhhhhhhc.c.",
    ".ccc.rrrrrr.ccc.",
    "..c.rRRWRWRr.c..",
    "..ccRRRKRKRRcc..",
    "....RRRRRRRR....",
    ".....dddddd.....",
]


def ferry_crab(p, f, moving):
    """A coral crab with a skiff on its back and one drowned light for a passenger."""
    step = [0, 1, 0, -1][f] if moving else 0
    lift = [0, 1, 0, 1][f] if moving else [0, 0, 1, 0][f]
    cols = {"L": hx("e6ff80"), "w": hx("fbffe0"), "l": hx("b8e04a"), "t": hx("d4ba8a"), "h": hx("7a6244"),
            "g": hx("5aa78a"), "c": hx("d07a62"), "r": hx("f0b090"), "R": hx("d07a62"), "d": hx("a84c4a"),
            "W": hx("fff6de"), "K": INK}
    legs = R.empty(C, C)
    for pts in (((4, 12), (2 + step, 13), (2 + step, 14)), ((11, 12), (13 + step, 13), (13 + step, 14)),
                ((6, 12), (5 - step, 14)), ((9, 12), (10 - step, 14))):
        for q0, q1 in zip(pts, pts[1:]):
            legs |= R.line(C, C, q0, q1)
    p.shape(legs, hx("a84c4a"))
    grid = np.array([[ch for ch in row] for row in FERRY_CRAB])
    full = np.full((C, C), ".")
    full[1 + lift:13 + lift] = grid
    if not moving and f == 1:            # a blink
        full[full == "K"] = "R"
    m = full != "."
    p.put(R.dilate(m) & ~m & (p.rgba[..., 3] == 0), INK)
    for ch, col in cols.items():
        p.put(full == ch, col, glow=ch in "Lwl")


DRAW = {"glow_moth": glow_moth, "potlid_crab": potlid_crab, "spark": spark, "moss_sprite": moss_sprite,
        "lantern_jelly": lantern_jelly, "pebble_snail": pebble_snail, "ember_newt": ember_newt,
        "ink_bat": ink_bat, "breath_wisp": breath_wisp, "fathom_ray": fathom_ray,
        "drowned_wisp": drowned_wisp, "ferry_crab": ferry_crab}


def sheet(cid):
    rows = len(ROWS)
    out = np.zeros((rows * C, 4 * C, 4), dtype=np.uint8)
    glow = np.zeros_like(out)
    for r, (name, n) in enumerate(ROWS):
        for f in range(n):
            p = Px()
            DRAW[cid](p, f, name == "move")
            p.rgba[0, :] = 0
            p.rgba[:, 0] = 0
            p.rgba[:, -1] = 0
            p.glow &= p.rgba[..., 3] > 0
            out[r * C:(r + 1) * C, f * C:(f + 1) * C] = p.rgba
            g = np.zeros_like(p.rgba)
            g[p.glow] = p.rgba[p.glow]
            glow[r * C:(r + 1) * C, f * C:(f + 1) * C] = g
    return out, glow


def build(out_root):
    d = os.path.join(out_root, "companions")
    os.makedirs(d, exist_ok=True)
    manifest = {"cell": [C, C], "anchor": [8, 15], "animations": {
        name: {"row": r, "frames": n, "fps": 6 if name == "idle" else 10, "loop": True}
        for r, (name, n) in enumerate(ROWS)}}
    for cid in DRAW:
        s, g = sheet(cid)
        Image.fromarray(s, "RGBA").save(os.path.join(d, f"{cid}.png"))
        Image.fromarray(g, "RGBA").save(os.path.join(d, f"{cid}_glow.png"))
    with open(os.path.join(d, "companions.json"), "w") as f:
        json.dump(manifest, f, indent=2)
