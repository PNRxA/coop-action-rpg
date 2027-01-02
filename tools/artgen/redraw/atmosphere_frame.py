"""Big dark masses that frame the view, nearer to the camera than anything else (`assets/atmosphere/frame_<biome>.png`,
640x200): the left half sits in the upper left corner of the view, the right half in the upper right one, a different
drawing. The bulk lies in the corner; along the top it is gone after 280 px, down the side after 180 px.

Drawn like the strips of atmosphere_front.py, three tones, with holes and dangling pieces: things, not a vignette.
Coordinates run over one half, 320x200."""
from __future__ import annotations

import functools
import math

import numpy as np

from artkit import cos, sin

from redraw import atmosphere_front as F
from redraw.atmosphere_front import chain, cloth, curve, flange, gear, grow, horn, kelp, shard, shift

WIDTH, HEIGHT = 320, 200
ALONG, DOWN = 280, 180      # how far a mass may reach from its corner


def ivy(c, pts, n, ph=0.0, size=1.0):
    """A hanging strand with leaves to both sides, smaller towards its end."""
    c.paint(c.stroke(*[(x, y, 2.4 - 1.0 * i / len(pts)) for i, (x, y) in enumerate(pts)]), None, 0.0)
    p = curve(pts, steps=20)
    for i in range(n):
        x, y = p[int((0.08 + 0.92 * i / (n - 1)) * (len(p) - 1))]
        sd = 1 if i % 2 else -1
        r = size * (6.2 - 2.6 * i / n)
        x, y = x + sd * r * 0.75, y + 1
        leaf = c.poly((x - sd * r * 0.8, y - r * 0.55), (x + sd * r * 0.2, y - r * 0.75), (x + sd * r, y - r * 0.1),
                      (x + sd * r * 0.45, y + r * 0.35), (x + sd * r * 0.15, y + r), (x - sd * r * 0.5, y + r * 0.35))
        c.paint(leaf, c.poly((x, y - r), (x + r * 1.2, y - r), (x + r * 1.2, y + r * 0.5), (x + r * 0.2, y)), 0.45, ph + i, part=True)


def mass(c, *pts, ph=0.0, rim=0.35, lit=None):
    """The dark bulk behind everything: an outline that runs on outside the picture."""
    c.paint(c.poly(*pts), lit, rim, ph)


def rivets(c, x0, y0, x1, y1, n):
    for i in range(n):
        x, y = round(x0 + (x1 - x0) * i / (n - 1)), round(y0 + (y1 - y0) * i / (n - 1))
        c.put(c.box(x - 1, y - 1, x + 1, y + 1), 0)
        c.put(c.box(x, y - 1, x + 1, y), 2)


# --- ruins ----------------------------------------------------------------------------------
def ruins_left(c):
    # what is left of a wall over a broken arch
    mass(c, (-9, -9), (262, -9), (240, 5), (214, 8), (196, 17), (176, 15), (150, 30), (120, 44), (92, 70), (66, 104),
         (44, 140), (30, 150), (24, 168), (-9, 178))
    for x0, y0, x1, y1 in ((8, 6, 46, 24), (52, 5, 98, 23), (104, 6, 138, 22), (-9, 30, 28, 49), (34, 30, 76, 48),
                           (-9, 55, 48, 72), (6, 78, 40, 96), (-9, 102, 20, 122)):
        c.put(c.poly((x0, y0 + 2), (x0 + 3, y0), (x1 - 2, y0 + 1), (x1, y1 - 3), (x1 - 4, y1), (x0 + 1, y1 - 1)), 1)
        c.put(c.poly((x0, y0 + 4), (x0 + 4, y0 + 3), (x1 - 5, y0 + 4), (x1 - 4, y1), (x0 + 1, y1)), 0)
    # the ring of its stones; one has dropped out, the last hangs askew
    cx, cy, r0, r1 = 214, 196, 134, 170
    q = lambda a, r: (cx + r * cos(math.radians(a)), cy - r * sin(math.radians(a)))
    for k, (a0, a1, out) in enumerate(((172, 159, 0), (157, 146, 3), (144, 133, -2), (120, 109, 2), (107, 99, -4))):
        n = 5
        arc = [a0 + (a1 - a0) * i / n for i in range(n + 1)]
        stone = c.poly(*[q(a, r1 + out) for a in arc], *[q(a, r0 + out) for a in arc[::-1]])
        face = c.poly(*[q(a, r0 + out + 13) for a in arc], *[q(a, r0 + out) for a in arc[::-1]])
        c.paint(stone, face, 0.65, k * 1.3, part=True)
    gap = c.poly(q(132, 124), q(132, 176), q(127, 181), q(121, 174), q(121, 124))
    c.a[gap] = 0
    c.paint(c.poly((130, 74), (152, 66), (162, 86), (150, 96), (134, 92)), c.poly((150, 66), (163, 86), (152, 95), (146, 80)), 0.7, 2.0)
    # roots that broke it: through the gap and down the wall
    c.limb((84, -6, 20), (98, 26, 17), (124, 46, 13), (133, 78, 9), (124, 108, 6), (130, 134, 2), ph=0.4, part=True)
    c.limb((112, 40, 9), (138, 50, 8), (146, 70, 6), (143, 98, 4), (150, 116, 2), ph=1.4, part=True)
    c.limb((-4, 60, 18), (22, 84, 15), (30, 118, 11), (22, 146, 7), (28, 172, 2), ph=2.4, part=True)
    c.limb((22, 88, 8), (50, 112, 6), (54, 134, 4), (48, 152, 2), ph=3.4, part=True)
    c.limb((186, -4, 13), (190, 14, 9), (182, 34, 6), (187, 52, 2), ph=0.9, part=True)
    ivy(c, [(236, -2), (240, 16), (235, 38), (238, 58)], 9, 0.5)
    ivy(c, [(166, 14), (170, 40), (164, 62), (168, 90)], 11, 1.5)
    ivy(c, [(70, 88), (74, 112), (69, 136), (73, 160)], 11, 2.5)


def ruins_right(c):
    # a great root that carries a slab of the vault, and what grows on it
    mass(c, (330, -9), (52, -9), (72, 4), (104, 7), (128, 15), (160, 13), (196, 24), (228, 22), (262, 40), (286, 72), (300, 116), (330, 150), ph=1.0)
    c.limb((250, -8, 40), (236, 24, 33), (206, 46, 26), (172, 54, 19), (142, 76, 13), (138, 104, 8), (124, 126, 3), rim=0.6, ph=0.2, part=True)
    c.limb((330, 24, 46), (298, 52, 36), (284, 88, 27), (294, 122, 18), (286, 150, 10), (292, 176, 3), rim=0.6, ph=1.2, part=True)
    c.limb((276, 20, 22), (258, 58, 17), (262, 92, 12), (250, 122, 7), (255, 146, 2), rim=0.55, ph=2.2, part=True)
    c.limb((210, 44, 13), (222, 70, 10), (214, 96, 7), (222, 118, 2), rim=0.5, ph=3.0, part=True)
    c.limb((262, 84, 9), (240, 80, 8), (220, 88, 7), (206, 84, 5), (196, 92, 2), rim=0.5, ph=0.7, part=True)
    c.limb((120, 2, 16), (112, 18, 12), (96, 28, 8), (92, 46, 5), (82, 58, 2), rim=0.5, ph=1.9, part=True)
    c.limb((150, 66, 8), (164, 82, 6), (161, 100, 2), rim=0.5, ph=2.9, part=True)
    # the slab in its grip
    m = c.poly((176, 22), (226, 6), (240, 34), (232, 44), (190, 56), (180, 46))
    c.paint(m, c.poly((224, 6), (241, 34), (232, 44), (190, 56), (186, 51), (226, 38), (217, 16)), 0.7, 0.4, part=True)
    c.put(c.poly((186, 34), (216, 24), (218, 29), (188, 39)), 1)
    c.limb((192, -6, 14), (198, 18, 11), (194, 42, 9), (204, 62, 6), (199, 78, 2), rim=0.6, ph=2.0, part=True)
    ivy(c, [(68, 0), (64, 18), (68, 36)], 6, 0.2)
    ivy(c, [(148, 10), (152, 26), (148, 42)], 6, 1.2, 0.9)
    ivy(c, [(178, 54), (182, 80), (176, 106), (181, 134)], 12, 0.8)
    ivy(c, [(272, 66), (268, 100), (273, 130), (268, 160)], 12, 2.8)
    ivy(c, [(312, 104), (309, 134), (313, 158)], 8, 1.8)


# --- crystal --------------------------------------------------------------------------------
def crystal_left(c):
    mass(c, (-9, -9), (180, -9), (150, 8), (112, 14), (74, 32), (44, 52), (24, 88), (12, 120), (-9, 136))
    for x, y, tilt, ln, w, broken in ((60, -14, 82, 214, 26, False), (-14, 74, 9, 96, 24, False), (10, -8, 69, 206, 34, True),
                                      (-10, 40, 24, 130, 30, False), (4, -10, 33, 140, 28, False), (-6, 2, 52, 196, 40, False),
                                      (120, -10, 30, 46, 15, False), (166, -8, 14, 36, 12, False), (-8, 20, 41, 84, 22, False)):
        shard(c, x, y, tilt, ln, w, x * 0.1, broken=broken)
    # splinters on the long blades
    shard(c, 84, 60, 12, 42, 11, 1.0)
    shard(c, 98, 72, 38, 30, 9, 2.0)
    shard(c, 28, 106, -10, 34, 9, 0.5)


def crystal_right(c):
    # the lip of a geode as large as a house: rind outside, teeth into the hollow
    mass(c, (330, -9), (66, -9), (92, 6), (120, 8), (138, 2), (150, -9), (330, -9))
    outer = c.blob((122, -40), (128, 22), (152, 66), (188, 98), (226, 126), (262, 154), (296, 166), (350, 164), (380, -60))
    hole = c.blob((160, -50), (164, 14), (184, 48), (214, 74), (248, 100), (282, 126), (312, 134), (360, 136), (360, -50))
    crack = c.poly((186, 60), (194, 54), (192, 72), (202, 80), (190, 104), (182, 98), (188, 82), (180, 74))
    rind = outer & ~hole & ~crack
    c.paint(rind, rind & shift(shift(~hole, 0, -9), 9, 0) & shift(hole, 4, 4), 0.55, 0.6)
    c.put(rind & grow(grow(grow(hole))), 1)
    band = c.blob((141, -40), (146, 18), (168, 57), (201, 86), (238, 113), (272, 141), (304, 153), (350, 156), (380, 200), (100, 200), (100, -60))
    c.put(rind & band & ~shift(band, -2, 2), 0)
    near = hole
    for _ in range(5):
        near = grow(near)
    # teeth: the feet follow the rind, the tips look to the middle of the hollow
    for x, y, tx, ty, w in ((160, -8, 196, 2, 17), (163, 16, 206, 22, 19), (176, 40, 208, 40, 16), (188, 54, 224, 40, 20), (208, 70, 230, 52, 14),
                            (222, 82, 246, 50, 21), (244, 98, 256, 74, 15), (258, 110, 272, 70, 22), (280, 126, 286, 98, 16), (300, 134, 302, 92, 21), (322, 136, 318, 108, 17)):
        d = np.array([tx - x, ty - y], float)
        n = np.array([-d[1], d[0]]) / F.length(d) * w / 2
        o = np.array([x, y], float) - d * 0.3
        k = o + d * 0.95
        side = 1 if n[0] - n[1] > 0 else -1
        m = c.poly(o - n, o + n, k + n * 0.9, (tx, ty), k - n * 0.9)
        c.paint(m, near & c.poly(o, o + n * 1.2 * side, k + n * 1.2 * side, (tx, ty)), 0.0, part=True)
    for x, y, tilt, ln, w in ((236, -12, -38, 70, 18), (300, -12, -24, 86, 24), (270, -14, -8, 62, 20), (330, 20, -48, 60, 16)):
        shard(c, x, y, tilt, ln, w, x * 0.1)
    # blades outside
    shard(c, 116, -8, -34, 54, 15, 1.0)
    shard(c, 96, -8, -58, 48, 12, 2.0)
    shard(c, 134, 20, -22, 62, 16, 0.5)
    shard(c, 156, 62, -14, 44, 13, 1.5)


# --- foundry --------------------------------------------------------------------------------
def girder(c, x0, y0, x1, y1, w, ph=0.0, holes=0, n=0):
    """A riveted beam from end to end: dark web, two flanges, the right or upper one lit; holes in the web."""
    d = np.array([x1 - x0, y1 - y0], float)
    d /= F.length(d)
    nr = np.array([d[1], -d[0]])
    if nr[0] - nr[1] < 0:
        nr = -nr
    a, b = np.array([x0, y0], float), np.array([x1, y1], float)
    band = lambda u, v, s=0.0, e=0.0: c.poly(a + d * s + nr * u, b - d * e + nr * u, b - d * e + nr * v, a + d * s + nr * v)
    m = band(-w / 2, w / 2)
    for i in range(holes):
        x, y = a + (b - a) * (i + 0.7) / (holes + 0.4)
        m &= ~c.oval(x, y, w * 0.2)
    c.paint(m, band(w / 2 - 5, w / 2 - 1) | band(-w / 2 + 2, -w / 2 + 4), 0.65, ph, part=True)
    c.put(band(w / 2 - 6, w / 2 - 5) & m, 0)
    if n:
        s, e = a + d * 6 + nr * (w / 2 - 9), b - d * 6 + nr * (w / 2 - 9)
        rivets(c, *s, *e, n)


def loop(c, x0, y0, x1, y1, sag, links, s=1.0, ph=0.0):
    """A chain hung between two points: links along a bow, flat and edge on by turns."""
    p = curve([(x0, y0), (x0 + (x1 - x0) * 0.25, y0 + (y1 - y0) * 0.25 + sag * 0.75), ((x0 + x1) / 2, (y0 + y1) / 2 + sag),
               (x0 + (x1 - x0) * 0.75, y0 + (y1 - y0) * 0.75 + sag * 0.75), (x1, y1)], steps=20)
    step = [0.0]
    for q, r in zip(p, p[1:]):
        step.append(step[-1] + F.length(r - q))
    for i in range(links):
        t = step[-1] * (i + 0.5) / links
        k = max(1, int(np.searchsorted(step, t)))
        q, d = p[k], (p[k] - p[k - 1]) / F.length(p[k] - p[k - 1])
        half = step[-1] / links * 0.68
        nr = np.array([-d[1], d[0]])
        if i % 2:
            c.paint(c.stroke((*(q - d * half), 3.4 * s), (*(q + d * half), 3.4 * s), smooth=False), None, 0.0)
        else:
            ring = [q + d * half * cos(2 * math.pi * j / 14) + nr * 5.2 * s * sin(2 * math.pi * j / 14) for j in range(15)]
            c.paint(c.stroke(*[(*r, 2.8 * s) for r in ring], smooth=False), None, 0.6, ph + i)


def foundry_left(c):
    # the corner of a gantry: two beams, a brace between them, the plate that holds them
    loop(c, 60, 24, 214, 16, 62, 20, 1.0, 0.5)
    girder(c, -8, 12, 236, 12, 28, 0.2, 0, 15)
    tear = c.poly((222, -9), (290, -9), (290, 40), (212, 40), (220, 31), (215, 23), (226, 17), (219, 8))
    c.a[tear] = 0
    c.limb((216, 4, 5), (236, 6, 4), (248, 14, 3), (262, 12, 1.5), rim=0.4, lit=0)
    c.limb((214, 24, 4), (226, 30, 3), (228, 40, 1.5), rim=0.3, lit=0)
    girder(c, 14, -8, 14, 150, 30, 1.2, 0, 10)
    c.a[c.poly((-9, 146), (6, 152), (12, 143), (20, 156), (26, 146), (40, 148), (40, 200), (-9, 200))] = 0
    girder(c, 6, 122, 128, 14, 22, 0.9, 6)
    girder(c, 14, 62, 66, 18, 14, 1.9)
    c.paint(c.poly((-9, -9), (78, -9), (78, 18), (34, 62), (-9, 62)), c.poly((70, -9), (76, -9), (76, 17), (33, 60), (29, 56), (70, 15)), 0.6, 0.3, part=True)
    rivets(c, 10, 8, 62, 8, 5)
    rivets(c, 10, 22, 10, 48, 3)
    rivets(c, 22, 50, 58, 14, 4)
    # what hangs from it
    x, y = chain(c, 164, 24, 7, 0.3, 1.15)
    c.limb((x, y - 2, 7), (x + 1, y + 7, 7), (x + 10, y + 14, 8), (x + 8, y + 25, 8), (x - 3, y + 28, 7), (x - 11, y + 21, 5), (x - 11, y + 14, 1.5), rim=0.7, ph=1.2, part=True)
    chain(c, 40, 88, 6, 1.0, 0.95)
    c.limb((14, 144, 4), (17, 158, 3), (12, 172, 1.5), rim=0.3, lit=0)


def pipe(c, pts, w, ph=0.0):
    m = c.stroke(*[(x, y, w) for x, y in pts])
    c.paint(m, c.stroke(*[(x + w * 0.24, y - w * 0.12, w * 0.24) for x, y in pts]), 0.55, ph, part=True)
    return m


def collar(c, x, y, a, w, t=9, ph=0.0):
    """A bolted flange across a pipe that runs in direction a (degrees, 90 = down)."""
    d = np.array([cos(math.radians(a)), sin(math.radians(a))])
    n = np.array([-d[1], d[0]])
    p = np.array([x, y], float)
    m = c.poly(p - d * t / 2 - n * w / 2, p - d * t / 2 + n * w / 2, p + d * t / 2 + n * w / 2, p + d * t / 2 - n * w / 2)
    if n[0] - n[1] < 0:
        n = -n
    c.paint(m, c.poly(p - d * t / 2 + n * w * 0.2, p - d * t / 2 + n * w * 0.44, p + d * t / 2 + n * w * 0.44, p + d * t / 2 + n * w * 0.2), 0.8, ph, part=True)


def foundry_right(c):
    # a main as thick as a man bends out of the wall and up through the roof
    gear(c, 312, 4, 92, 20, 0.05, 0.4)
    pipe(c, [(118, -14), (120, 14), (134, 32), (160, 38), (196, 38), (218, 30), (232, -14)], 15, 0.8)
    collar(c, 122, 14, 80, 24, 7, 0.4)
    collar(c, 176, 39, 0, 24, 7, 1.0)
    pipe(c, [(196, -20), (196, 20), (204, 58), (232, 86), (270, 96), (340, 97)], 44, 0.2)
    collar(c, 196, 14, 90, 58, 11, 0.6)
    collar(c, 290, 97, 0, 58, 11, 1.6)
    for k in range(4):
        c.put(c.box(174 + k * 14, 13, 176 + k * 14, 15), 0)
        c.put(c.box(289, 76 + k * 14, 291, 78 + k * 14), 0)
    # a branch down the wall, torn off, and a small one beside it
    pipe(c, [(306, 116), (306, 162)], 18, 1.0)
    collar(c, 306, 132, 90, 27, 7, 0.2)
    c.a[c.poly((290, 163), (298, 156), (303, 165), (309, 155), (320, 162), (320, 200), (290, 200))] = 0
    girder(c, 62, 3, 180, 3, 16, 0.5, 0, 8)
    c.a[c.poly((40, -9), (72, -9), (66, 0), (74, 6), (68, 20), (40, 20))] = 0
    loop(c, 84, 8, 180, 22, 58, 14, 0.95, 1.5)
    loop(c, 226, 112, 296, 118, 34, 10, 0.9, 0.2)
    x, y = chain(c, 246, 112, 4, 0.7, 1.0)
    c.paint(c.box(x - 9, y - 2, x + 9, y + 13), c.box(x + 2, y, x + 7, y + 11), 0.6, 0.5, part=True)
    c.limb((142, 40, 3), (144, 54, 2.5), (139, 68, 1.5), rim=0.3, lit=0)


# --- gale -----------------------------------------------------------------------------------
def tusk(c, pts, ph=0.0, rings=4):
    """Stone worn into a bow by the wind, with cut rings towards its foot."""
    m = c.limb(*pts, rim=0.6, ph=ph, lit=0.34, part=True)
    p = curve(pts, steps=14)
    for i in range(rings):
        k = int((0.22 + 0.13 * i) * (len(p) - 1))
        q, d = p[k], p[k + 1][:2] - p[k][:2]
        d = d / F.length(d)
        nr = np.array([-d[1], d[0]])
        c.put(c.stroke((*(q[:2] - nr * q[2] * 0.7), 2.4), (*(q[:2] + d * q[2] * 0.2), 2.4), (*(q[:2] + nr * q[2] * 0.7), 2.4)) & m, 0)


def gale_left(c):
    mass(c, (-9, -9), (210, -9), (176, 6), (140, 10), (100, 26), (66, 34), (44, 58), (30, 92), (18, 130), (-9, 148))
    tusk(c, [(-10, 96, 44), (10, 112, 34), (24, 136, 21), (30, 158, 10), (44, 176, 2)], 2.0, 2)
    tusk(c, [(120, -16, 40), (160, 10, 31), (204, 20, 20), (244, 14, 10), (274, 2, 2)], 0.8, 3)
    tusk(c, [(-16, 20, 66), (36, 36, 54), (74, 70, 37), (96, 112, 21), (132, 138, 9), (160, 140, 2)], 0.0, 4)
    tusk(c, [(60, -20, 46), (98, 16, 34), (130, 48, 20), (164, 62, 9), (188, 58, 2)], 1.4, 3)
    # a line of prayer cloth from horn to horn, torn and streaming
    rope = [(92, 100), (124, 98), (158, 78), (190, 46), (210, 20)]
    p = curve(rope)
    for t, ln, w, blow, ph in ((112, 50, 14, 34, 0.0), (134, 62, 16, 46, 1.4), (156, 44, 13, 38, 2.6), (174, 58, 15, 48, 0.7), (192, 38, 12, 34, 3.6)):
        y = np.interp(t, [q[0] for q in p], [q[1] for q in p])
        cloth(c, t, y, ln * 0.72, w, blow, ph, slack=5)
    c.paint(c.stroke(*[(x, y, 3) for x, y in rope]), None, 0.4, 0.3)
    c.limb((40, 34, 4), (52, 58, 3.4), (46, 80, 3), rim=0.3, lit=0)
    cloth(c, 46, 78, 74, 22, 40, 0.5, tails=3, slack=4)
    c.paint(c.oval(46, 78, 5, 4), None, 0.6, 1.0, part=True)


def gale_right(c):
    mass(c, (330, -9), (96, -9), (128, 5), (164, 8), (196, 22), (236, 24), (268, 46), (290, 84), (304, 118), (330, 134), ph=1.0)
    # an arch the wind has bored through, its foot on the wall
    ring = c.blob((176, -30), (186, 30), (214, 66), (254, 84), (296, 84), (350, 60), (350, -40))
    bore = c.blob((214, -4), (222, 26), (240, 46), (264, 54), (284, 46), (288, 28), (270, 12), (240, -8))
    c.a[bore] = 0
    arch = ring & ~bore
    c.paint(arch, arch & shift(bore, -4, 9) | arch & shift(~ring, -6, -4) & (c.x > 250), 0.6, 0.4, part=True)
    c.put(arch & c.stroke((190, 30, 2.4), (214, 58, 2.4), (254, 74, 2.4), (300, 74, 2.4)), 0)
    tusk(c, [(206, -14, 38), (172, 14, 28), (128, 26, 17), (88, 18, 8), (58, 2, 2)], 0.6, 3)
    tusk(c, [(336, 62, 54), (306, 92, 40), (284, 126, 23), (276, 152, 10), (258, 174, 2)], 1.6, 3)
    tusk(c, [(250, 70, 24), (236, 92, 16), (214, 106, 8), (196, 104, 2)], 2.6, 2)
    # cloth on a leaning pole
    c.limb((148, 6, 5), (142, 40, 4.4), (134, 74, 4), (130, 88, 3), rim=0.5, lit=0, part=True)
    for x, y, ln, w, blow, ph in ((143, 34, 34, 15, 44, 0.3), (138, 56, 46, 18, 58, 1.7), (133, 78, 40, 14, 46, 3.0)):
        cloth(c, x, y, ln, w, blow, ph, tails=2, slack=6)
    cloth(c, 262, 82, 58, 13, 22, 0.8, slack=-4)
    c.paint(c.stroke((261, 70, 3), (263, 83, 3)), None, 0.3)


# --- tide -----------------------------------------------------------------------------------
def net(c, area, x0, x1, step, ph=0.0):
    """Knotted mesh cut to `area`: two sets of cords that sag a little."""
    m = np.zeros_like(area)
    k = 0
    for x in range(int(x0) - 200, int(x1) + 200, step):
        m |= c.stroke((x, -6, 1.7), (x + 62, 56, 1.7), (x + 116, 120, 1.7), (x + 160, 190, 1.7), smooth=False)
        m |= c.stroke((x, -6, 1.7), (x - 62, 56, 1.7), (x - 116, 120, 1.7), (x - 160, 190, 1.7), smooth=False)
        k += 1
    c.put(m & area, 0)


def float_ball(c, x, y, r, ph=0.0):
    c.paint(c.oval(x, y, r, r * 0.92), c.oval(x + r * 0.34, y - r * 0.32, r * 0.46), 0.6, ph, part=True)


def tide_left(c):
    # the net first, then the ribs of a hull that lies on its side above
    hem = curve([(112, 4), (110, 54), (124, 92), (150, 104), (180, 84), (206, 52), (236, 6)], steps=14)
    area = c.poly(*[tuple(q) for q in hem]) & ~c.blob((160, 34), (186, 26), (196, 50), (178, 70), (158, 56))
    net(c, area, 90, 240, 13)
    c.paint(c.stroke(*[(x, y, 3.4) for x, y in hem]), None, 0.35, 0.0)
    for i, r in ((14, 8), (27, 7), (41, 9), (55, 7), (70, 7.5)):
        float_ball(c, *hem[i], r, i)
    mass(c, (-9, -9), (232, -9), (200, 7), (150, 10), (104, 16), (62, 18), (30, 26), (18, 60), (10, 110), (-9, 124))
    keel = [(-14, 128, 26), (6, 76, 28), (34, 40, 30), (84, 16, 28), (150, 4, 22), (214, -4, 12), (266, -8, 5)]
    for x, y, ex, ey, bx, by, w, ph in ((196, 2, 214, 48, 212, 22, 11, 0.0), (150, 6, 164, 96, 174, 48, 16, 1.0), (104, 14, 100, 138, 128, 78, 19, 2.0),
                                        (60, 30, 48, 164, 84, 104, 20, 3.0), (18, 66, 12, 176, 36, 128, 17, 4.0)):
        c.limb((x, y, w), (bx, by, w * 0.86), ((bx + ex) / 2 + 3, (by + ey) / 2 + 4, w * 0.6), (ex, ey, w * 0.32), rim=0.65, ph=ph, lit=0.34, part=True)
    c.limb(*keel, rim=0.4, ph=0.5, lit=0.24, part=True)
    # one plank still nailed across
    m = c.poly((44, 92), (134, 58), (142, 63), (138, 71), (112, 80), (104, 78), (50, 104))
    c.paint(m, c.poly((92, 74), (134, 58), (141, 62), (96, 80)), 0.6, 0.4, part=True)
    kelp(c, [(74, 34, 9), (80, 60, 12), (70, 88, 11), (78, 116, 8), (72, 144, 2)], 0.3)
    kelp(c, [(182, 2, 8), (187, 20, 10), (180, 40, 8), (185, 58, 2)], 1.3)
    kelp(c, [(26, 74, 9), (32, 104, 11), (24, 132, 8), (30, 160, 2)], 2.3)
    c.paint(c.stroke((248, -4, 2.4), (246, 14, 2.4), (248, 28, 2.4)), None, 0.0)
    float_ball(c, 248, 34, 6.5, 1.0)


def tide_right(c):
    # a broken mast with its yard, lying across the corner, in rags of net and rope
    mass(c, (330, -9), (104, -9), (134, 4), (168, 8), (204, 6), (236, 18), (270, 26), (292, 56), (304, 96), (330, 116), ph=1.0)
    hem = curve([(110, 14), (128, 48), (160, 66), (196, 92), (226, 118), (252, 118), (262, 84)], steps=14)
    area = c.poly((262, 30), (200, 10), *[tuple(q) for q in hem]) & ~c.blob((176, 50), (196, 46), (212, 66), (204, 84), (184, 72))
    net(c, area, 100, 270, 14)
    c.paint(c.stroke(*[(x, y, 3.2) for x, y in hem]), None, 0.35, 0.6)
    for i, r in ((13, 7), (28, 8), (43, 7), (57, 8.5), (71, 7)):
        float_ball(c, *hem[i], r, i + 1)
    m = c.poly((330, 122), (300, 100), (206, 34), (160, 16), (128, 8), (122, 0), (134, -4), (128, -12), (190, -12), (236, 6), (330, 60))
    c.paint(m, c.poly((134, -12), (190, -12), (236, 6), (330, 60), (330, 76), (230, 20), (184, 2)), 0.55, 0.2, part=True)
    c.a[c.poly((112, -9), (138, -9), (128, 0), (140, 4), (124, 10), (112, 16))] = 0
    for x, y in ((214, 22), (222, 27), (230, 32), (286, 68), (294, 73)):      # rope turns
        c.limb((x - 14, y + 16, 6), (x, y + 1, 6), (x + 14, y - 17, 6), rim=0.7, ph=x, lit=0.3, part=True)
    c.limb((292, -8, 24), (282, 40, 21), (268, 92, 16), (256, 140, 11), (250, 160, 7), rim=0.6, ph=1.0, part=True)
    c.a[c.poly((236, 154), (246, 150), (250, 158), (257, 149), (262, 156), (270, 180), (236, 180))] = 0
    for y in (52, 60):
        c.limb((268, y - 4, 6), (280, y, 6), (294, y - 6, 6), rim=0.7, ph=y, lit=0.3, part=True)
    # a block on its rope, kelp on the wall
    c.paint(c.stroke((170, 14, 2.8), (168, 60, 2.8), (170, 108, 2.8)), None, 0.3, 0.2)
    c.paint(c.blob((170, 104), (180, 112), (180, 126), (170, 136), (160, 126), (160, 112)), c.blob((174, 106), (180, 114), (179, 124), (173, 130), (172, 118)), 0.7, 0.4, part=True)
    c.put(c.oval(170, 120, 3), 0)
    c.limb((170, 134, 4), (173, 142, 4), (168, 148, 2), rim=0.4, lit=0)
    kelp(c, [(312, 90, 10), (306, 118, 13), (313, 146, 10), (307, 176, 2)], 0.6)
    kelp(c, [(146, 6, 8), (150, 22, 9), (144, 38, 7), (148, 52, 2)], 1.6)
    kelp(c, [(236, 30, 8), (242, 54, 10), (234, 78, 8), (239, 100, 2)], 2.6)


# --- dusk -----------------------------------------------------------------------------------
def slab(c, x0, y0, x1, y1, ph=0.0):
    F.block(c, x0, y0, x1, y1, ph)
    c.put(c.box(x0 + 2, y1 - 1, x1 - 1, y1), 1)


def baluster(c, x, y0, y1, r, ph=0.0):
    """Turned stone, head down: the belly sits near the vault."""
    h = y1 - y0
    prof = ((0, 0.9), (0.08, 0.9), (0.10, 0.45), (0.20, 0.55), (0.34, 1.0), (0.48, 0.8), (0.70, 0.38), (0.82, 0.34), (0.85, 0.7), (0.90, 0.7), (0.92, 0.95), (1, 0.95))
    m = c.poly(*[(x - r * k, y0 + h * t) for t, k in prof], *[(x + r * k, y0 + h * t) for t, k in prof[::-1]])
    c.paint(m, c.poly(*[(x + r * k * 0.25, y0 + h * t) for t, k in prof], *[(x + r * k * 0.8, y0 + h * t) for t, k in prof[::-1]]), 0.7, ph)


def hung_block(c, x, y0, y1, w, h, ph=0.0, tip=0, spread=0.12):
    """A dressed block on two lines, `tip` px out of level."""
    for s in (-1, 1):
        c.paint(c.stroke((x + s * w * spread, y0, 1.6), (x + s * w * 0.34, y1 + 2 + s * tip / 2, 1.6), smooth=False), None, 0.0)
    l, r = x - w / 2, x + w / 2
    m = c.poly((l, y1 - tip / 2), (r, y1 + tip / 2), (r - tip * h / w, y1 + h + tip / 2), (l - tip * h / w, y1 + h - tip / 2))
    c.paint(m, c.poly((r - w * 0.32, y1 + 3 + tip / 2), (r - 3, y1 + 3 + tip / 2), (r - 3 - tip * h / w, y1 + h - 3 + tip / 2), (r - w * 0.32 - tip * h / w, y1 + h - 3)), 0.6, ph, part=True)


def dusk_left(c):
    # a balustrade head down along the vault; stairs of blocks down the wall
    for x0, y0, x1, y1 in ((-9, 126, 13, 152), (-9, 98, 26, 125), (-9, 64, 40, 97), (-9, 28, 30, 63)):
        slab(c, x0, y0, x1, y1, y0 * 0.1)
    c.paint(c.box(-9, 153, 6, 166), None, 0.0)
    F.bob(c, 18, 126, 22, 1.4, 0.4)
    slab(c, -9, -9, 72, 13)
    slab(c, 74, -9, 150, 13)
    slab(c, 152, -9, 204, 13)
    c.paint(c.box(-9, 14, 212, 20), c.box(60, 15, 208, 17), 0.0)
    c.put(c.box(150, 14, 211, 14), 2)
    for i, x in enumerate((52, 74, 96, 140, 162)):          # one is missing
        baluster(c, x, 21, 78, 9, i * 0.9)
    c.paint(c.poly((112, 21), (124, 21), (122, 33), (119, 29), (116, 37), (113, 30)), None, 0.4)
    c.paint(c.box(36, 79, 176, 90), c.box(110, 81, 174, 84), 0.5, 0.0)
    c.put(c.box(120, 79, 170, 79), 2)
    c.put(c.box(36, 86, 176, 87), 1)
    c.paint(c.box(30, 91, 178, 95), None, 0.0)
    slab(c, 178, 21, 202, 100, 0.6)                          # the newel post and its ball
    c.put(c.box(183, 30, 193, 88), 0)
    slab(c, 173, 101, 207, 108)
    c.paint(c.poly((184, 109), (196, 109), (194, 116), (186, 116)), None, 0.3)
    c.paint(c.oval(190, 126, 11), c.blob((193, 116), (200, 122), (200, 131), (194, 134), (196, 125)), 0.7, 0.2, part=True)
    c.paint(c.poly((187, 136), (193, 136), (190, 144)), None, 0.0)
    hung_block(c, 86, 95, 128, 30, 19, 0.5, 5)
    hung_block(c, 238, 0, 40, 26, 18, 1.5, -4)
    F.bob(c, 142, 96, 24, 1.0, 1.0)
    F.bob(c, 262, 0, 16, 1.0, 0.2)


def dusk_right(c):
    # corbelled courses that step out of the corner, and what was let down on lines
    for x0, y0, x1, y1 in ((286, 128, 330, 154), (298, 155, 330, 172), (268, 96, 330, 127), (274, 60, 330, 95), (238, 60, 272, 88),
                           (206, 28, 252, 59), (254, 28, 330, 59), (96, -9, 140, 8), (142, -9, 190, 27), (192, -9, 250, 27), (252, -9, 330, 27)):
        slab(c, x0, y0, x1, y1, x0 * 0.1)
    # a round window's rim, half gone, let into the courses
    c.a[c.oval(262, 44, 15)] = 0
    ring = c.oval(262, 44, 21) & ~c.oval(262, 44, 14)
    c.paint(ring, ring & c.poly((262, 44), (262, 20), (290, 20), (290, 44)), 0.6, 0.3, part=True)
    c.put(c.box(261, 30, 262, 58) | c.box(248, 43, 276, 44), 0)
    hung_block(c, 168, 27, 74, 44, 30, 0.2, 6)
    hung_block(c, 229, 59, 96, 20, 42, 2.2, 2, 0.34)
    hung_block(c, 118, 8, 40, 46, 11, 0.7, -7, 0.34)
    F.bob(c, 158, 105, 18, 1.8, 0.5)
    F.bob(c, 258, 88, 30, 1.4, 1.5)
    c.paint(c.box(196, 27, 197, 60), None, 0.0)
    F.bob(c, 196, 60, 6, 1.4, 0.3)
    F.bob(c, 72, 0, 26, 1.2, 0.8)
    F.bob(c, 142, 8, 14, 1.0, 1.8)


# --- eaves ----------------------------------------------------------------------------------
def eaves_left(c):
    # where three timbers meet, and a dust sheet somebody hung over them to be rid of it
    F.timber(c, -14, 168, 14, -20, 30, 0.2)
    F.timber(c, -10, 14, 252, 14, 30, 0.8)
    c.a[c.poly((236, -9), (300, -9), (300, 40), (228, 40), (240, 28), (232, 18), (244, 8))] = 0
    F.timber(c, 8, 118, 122, 16, 20, 1.6)
    for x, y in ((40, 14), (112, 14), (180, 14), (12, 60)):          # pegs
        c.paint(c.box(x, y - 3, x + 6, y + 4), None, 0.7, x, part=True)
    F.drape(c, [(132, -4), (150, 2), (176, 0), (206, 3), (222, -4)],
            [(226, 40), (220, 78), (212, 72), (204, 92), (194, 84), (186, 104), (176, 92), (164, 98), (156, 80), (146, 86), (138, 60), (134, 30)],
            [((148, 4, 6), (146, 40, 8), (152, 78, 4)), ((170, 2, 6), (174, 44, 9), (170, 90, 4)), ((192, 4, 6), (194, 46, 8), (188, 96, 4)), ((212, 2, 5), (214, 36, 6), (210, 70, 3))], 0.5)
    # a cobweb in the elbow of the brace
    for pts in (((30, 34, 1.5), (62, 64, 1.5)), ((30, 34, 1.5), (40, 80, 1.5)), ((30, 34, 1.5), (90, 42, 1.5))):
        c.put(c.stroke(*pts, smooth=False), 0)
    for k in (0.4, 0.62, 0.86):
        q = lambda x, y: (30 + (x - 30) * k, 34 + (y - 34) * k, 1.4)
        c.put(c.stroke(q(90, 42), q(72, 48), q(62, 64), q(48, 66), q(40, 80)), 0)
    F.acorn(c, 74, 26, 66, 0.3)
    c.a[c.poly((-9, 160), (6, 166), (12, 158), (20, 170), (30, 162), (30, 200), (-9, 200))] = 0


def eaves_right(c):
    # a bentwood chair hung on the tie beam by its back rail, the way one keeps a floor clear
    F.timber(c, 330, 172, 304, -20, 32, 1.2)
    F.timber(c, 70, 11, 330, 11, 26, 0.3)
    c.a[c.poly((40, -9), (82, -9), (76, 4), (86, 12), (74, 22), (84, 32), (40, 32))] = 0
    F.timber(c, 312, 122, 214, 14, 19, 2.0)
    ring = c.blob((148, 20), (176, 12), (204, 20), (210, 52), (202, 86), (150, 86), (142, 52))
    hole = c.blob((153, 26), (176, 19), (199, 26), (203, 52), (196, 80), (156, 80), (149, 52))
    inner = c.blob((166, 34), (176, 30), (187, 34), (190, 56), (186, 82), (167, 82), (162, 56)) & ~c.blob((170, 38), (176, 35), (183, 38), (185, 56), (182, 80), (171, 80), (167, 56))
    c.paint(ring & ~hole | inner, c.stroke((204, 26, 3), (208, 52, 3), (201, 82, 3)), 0.7, 0.2, part=True)
    c.paint(c.poly((144, 84), (208, 84), (214, 92), (212, 98), (140, 98), (138, 92)), c.poly((180, 85), (207, 85), (212, 92), (184, 92)), 0.6, 0.5, part=True)
    c.limb((146, 96, 7), (142, 122, 6), (134, 152, 4), rim=0.5, ph=0.2, part=True)
    c.limb((206, 96, 7), (210, 122, 6), (218, 156, 4), rim=0.6, ph=1.2, part=True)
    c.limb((164, 97, 5), (163, 118, 4), (158, 140, 3), rim=0.4, ph=2.2, part=True)
    c.limb((189, 97, 5), (190, 118, 4), (195, 142, 3), rim=0.4, ph=3.2, part=True)
    c.paint(c.stroke((143, 118, 3), (176, 124, 3), (210, 118, 3)), None, 0.5, 0.4, part=True)
    # rolls of cloth across the brace, a ticking end hanging
    F.drape(c, [(258, 34), (276, 40), (292, 62)], [(296, 96), (290, 128), (282, 122), (274, 134), (264, 124), (256, 130), (252, 90), (254, 56)],
            [((264, 44, 5), (262, 80, 7), (264, 120, 3)), ((280, 54, 5), (282, 90, 6), (278, 124, 3))], 1.0)
    F.acorn(c, 112, 24, 30, 1.0)
    c.a[c.poly((296, 160), (306, 166), (312, 156), (322, 168), (322, 200), (296, 200))] = 0


DRAW = {"ruins": (ruins_left, ruins_right), "crystal": (crystal_left, crystal_right), "foundry": (foundry_left, foundry_right),
        "gale": (gale_left, gale_right), "tide": (tide_left, tide_right), "dusk": (dusk_left, dusk_right),
        "eaves": (eaves_left, eaves_right)}


def frame(biome):
    out = np.zeros((HEIGHT, 2 * WIDTH, 4), np.uint8)
    for k, draw in enumerate(DRAW[biome]):
        c = F.Strip(biome, HEIGHT)
        draw(c)
        half = c.a[:, :WIDTH]
        far = half[:, ALONG:] if k == 0 else half[:, :WIDTH - ALONG]
        assert not far[..., 3].any() and not half[DOWN:, :, 3].any(), f"frame_{biome}: half {k} reaches too far"
        out[:, k * WIDTH:(k + 1) * WIDTH] = half
    return out


FILES = {f"atmosphere/frame_{biome}.png": functools.partial(frame, biome) for biome in DRAW}
