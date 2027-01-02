"""Weapons and profession tools (own colours).

A weapon is data: lists of layers in the weapon's own axes, points (a, b) with a = pixels along it
from the hand and b = across, + = the side of the cutting edge. `part` is a filled shape with an
outline (lit edge / base / shaded edge), `cut` repaints a polygon inside what is drawn and `trace` a
one-pixel line. The hand is snapped to a pixel centre and the pose angles are snapped to even slopes,
so a weapon keeps the same pixels in every frame that holds it at the same angle.

Three skins per class, each with its own silhouette and the same length: Mossbound (root, bark and
fronds), Geode (crystal shards in violet stone, glowing edges), Cinderforged (sooty slabs with an
ember core).
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw import doll_kit as D
from redraw.doll_kit import BONE, CRIMSON, EMBER, GOLD, LEATHER, MOSS, NAVY, STEEL, STONE, TEAL

BARK = D.own(K.EARTH)
SOOT = D.own(K.ramp("1a1220", "2f2532", "463947", "655461", "8f7a7c", "c4ac9e"))
EMBER = {**EMBER, 1: SOOT[1]}
SHARD = {**TEAL, 2: K.hx("1c5262"), 6: K.hx("e8fff0")}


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


class Hold(Grip):
    """The grip of one frame for a weapon that reaches over the points `pts`: hafts slide back
    through the hand and blades are foreshortened as far as the cell needs it."""

    def __init__(self, sk, pts, blade):
        away = sk.pose.tool == "sheathed"
        x, y = sk.hand_f
        deg = sk.weapon_dir
        if away:                                            # flatter where a long one would hit the ground
            x -= 1.5
            deg = next((q for q in (deg, -45.0) if y + 14.0 * D.direction(q)[1] <= 46), -63.434949)
        super().__init__(sk, deg)
        x, y = math.floor(x) + 0.5, math.floor(y) + 0.5
        d = self.d
        low = abs(d[1]) < 0.1 and y > 40                    # lying on the ground: the edge up
        if low:
            y -= min(2, max(0, math.ceil(y + max(-b for _, b in pts) - 46)))
        # The up cut leads with the edge too; every other swing comes from above.
        up = round(deg) in (-63, 162, 180) or (round(deg) == 135 and sk.pose.smear)
        side = -1 if low or (up and not away) else 1
        if sk.pose.edge is not None:
            side = sk.pose.edge
        self.e = (-d[1] * side, d[0] * side)
        self.h, self.squeeze, self.butt, self.flat = (x, y), 0.0, -99.0, 1.0
        self.lit = (0, -1) if abs(d[1]) < 0.8 else (1, 0)
        back = 0
        if not away and not low:                            # a deep head turns away from the ground
            while self.flat > 0.5 and max(self.at(a, b)[1] for a, b in pts) > 46.1:
                self.flat -= 0.1
        if sk.pose.smear and abs(d[1]) > 0.1:               # a strike with room is a stretched one
            back = -2 if blade else -3
        while back < 14 and not all(1.9 <= p[0] <= 46.1 and (low or 1.9 <= p[1] <= 46.1)
                                    for p in (self.at(a - back, b) for a, b in pts)):
            back += 1
        back %= 14
        if back > 10:
            back -= 14
        if blade and not away:
            self.squeeze = back
        elif back:
            h = self.at(-back)
            self.h = (math.floor(h[0]) + 0.5, math.floor(h[1]) + 0.5)
        self.butt = -4.0 if away else -2.0                  # the butt end stops short of the face
        while not away and self.butt > -20 and math.dist(self.at(self.butt), sk.head) > 7.0:
            self.butt -= 1.0

    def at(self, a, b=0.0):
        a = max(a, self.butt) if a < 4.5 else a - self.squeeze
        b = 2.0 + (b - 2.0) * self.flat if b > 2.0 else b
        return (self.h[0] + self.d[0] * a + self.e[0] * b, self.h[1] + self.d[1] * a + self.e[1] * b)


def part(ramp, tones, *pts, soft=1, glow=False):
    """tones = (lit edge, base, shaded edge); glow: the lit edge shines in the dark."""
    return ("part", ramp, tones, pts, (soft, glow))


def cut(ramp, tone, *pts, glow=False):
    return ("cut", ramp, tone, pts, glow)


def trace(ramp, tone, *pts, glow=False):
    return ("trace", ramp, tone, pts, glow)


def tidy(m):
    """Without loose pixels and one-pixel holes; the last pixel of a diagonal tip stays."""
    side = R.shift(m, 1, 0) | R.shift(m, -1, 0)
    m = m & (side | R.shift(side | m, 0, 1) | R.shift(side | m, 0, -1))
    return m | (R.shift(m, 1, 0) & R.shift(m, -1, 0) & R.shift(m, 0, 1) & R.shift(m, 0, -1))


def paint(cv, g, layers):
    for kind, ramp, tone, pts, opt in layers:
        q = [g.at(*p) for p in pts]
        if kind == "part":
            m = tidy(D.poly(q))
            lit = D.edge(m, *g.lit)
            cv.part(m, 6, tone[1], [(D.edge(m, -g.lit[0], -g.lit[1]), tone[2]), (lit, tone[0])], ramp=ramp, soft=opt[0])
            if opt[1]:
                cv.paint(lit, ch=D.TRIM, glow=True)
            continue
        if kind == "cut":
            m = D.poly(q)
        else:
            m = D.none()
            for p0, p1 in zip(q, q[1:]):
                m |= D.line(p0, p1)
        cv.put(m & cv.fill, ramp[tone], 6, ch=D.TRIM if opt else None, glow=opt)


def weapon(head, hilt=(), sheath=()):
    """Draws the head or blade, then the hilt; a weapon with a sheath wears it on the back."""
    def draw(sk, cv):
        away = sk.pose.tool == "sheathed"
        layers = [*(sheath if away and sheath else head), *hilt]
        paint(cv, Hold(sk, [p for l in layers if l[0] == "part" for p in l[3]], bool(hilt)), layers)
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


# --- building blocks -------------------------------------------------------------------------
def haft(a0, a1, ramp=LEATHER, tones=(5, 4, 4)):
    """Two pixels thick at every angle; its middle is b = -0.5 when it lies level."""
    return part(ramp, tones, (a0 + 0.4, -1.05), (a0 + 1.3, 0.75), (a1, 0.75), (a1, -1.05))


def hilt(guard, gem=GOLD, ramp=GOLD, grip=LEATHER):
    """Grip, pommel and a straight guard of the given half width."""
    return [part(grip, (4, 4, 4), (-3.6, -0.75), (-3.6, 0.75), (1.4, 0.75), (1.4, -0.75)),
            cut(gem, 5, (-5, -2), (-5, 2), (-2.3, 2), (-2.3, -2)),
            part(ramp, (5, 4, 3), (0.6, -guard), (0.6, guard), (1.7, guard), (1.7, -guard))]


def scabbard(n, half, ramp=NAVY, metal=GOLD, more=(), glow=False):
    """A sleeve with a metal tip; n = its length."""
    return [part(ramp, (5, 4, 3), (1.4, -half), (1.4, half), (n - 2, half), (n, 0.6), (n, -0.6), (n - 2, -half)),
            cut(metal, 5, (n - 2.6, -4), (n - 2.6, 4), (n + 1, 4), (n + 1, -4), glow=glow), *more]


def spike(p0, p1, half, wide):
    """A pointed shape from p0 to p1, widest at the fraction `wide` of its length."""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    n = math.sqrt(dx * dx + dy * dy)
    nx, ny = -dy / n * half, dx / n * half
    mx, my = p0[0] + dx * wide, p0[1] + dy * wide
    k = 0.6
    return ((p0[0] - nx * k, p0[1] - ny * k), (p0[0] + nx * k, p0[1] + ny * k), (mx + nx, my + ny), p1,
            (mx - nx, my - ny))


def leaf(p0, p1, half=1.3):
    return part(MOSS, (5, 4, 3), *spike(p0, p1, half, 0.45), soft=2)


def shard(p0, p1, half=1.3):
    """A crystal: straight sides, a short point, a glowing edge."""
    return part(SHARD, (6, 4, 3), *spike(p0, p1, half, 0.66), soft=2, glow=True)


def ember(*pts, tone=5):
    return trace(EMBER, tone, *pts, glow=True)


# --- the eight classes -----------------------------------------------------------------------
PLAIN = [
    ("Shortblade", weapon(
        [part(STEEL, (6, 4, 3), (1.5, -1.05), (1.5, 2.1), (6.4, 2.1), (9.6, -0.2), (8.4, -1.05))],
        hilt(2.6), scabbard(9.4, 1.6))),
    ("Longblade", weapon(
        [part(STEEL, (6, 4, 3), (1.5, -1.5), (1.5, 1.5), (11.4, 1.5), (14.4, 0), (11.4, -1.5))],
        hilt(3.1, TEAL), scabbard(14.4, 1.5))),
    ("Maul", weapon(
        [haft(-6, 7.5), part(GOLD, (5, 4, 4), (-7.4, -1.6), (-7.4, 0.6), (-5.6, 0.6), (-5.6, -1.6)),
         part(STEEL, (5, 4, 3), (6.6, -4), (6.6, 3.6), (7.4, 4.6), (10.6, 4.6), (11.4, 3.6), (11.4, -4),
              (10.6, -5), (7.4, -5)),
         cut(GOLD, 4, (6, -1.6), (6, 0.6), (12, 0.6), (12, -1.6))])),
    ("Spear", weapon(
        [haft(-9, 10),
         part(CRIMSON, (5, 4, 3), (7.4, 0.2), (8.8, 0.2), (7.6, 3.2), (5.2, 3.6)),
         part(STEEL, (6, 4, 3), (8.4, -1.6), (8.4, 0.6), (10, 1.9), (16.4, 0), (10, -2.9))])),
    ("Dagger", weapon(
        [part(STEEL, (6, 4, 3), (1.5, -1.6), (1.5, 1.6), (4, 1.1), (7.5, 0), (4, -1.1))],
        hilt(1.6), scabbard(7.4, 1.2, LEATHER))),
    ("Hatchet", weapon(
        [haft(-5, 9.4),
         part(STEEL, (5, 4, 3), (6, -3.1), (6, 0.4), (3.8, 4.2), (4.6, 6.4), (7.2, 5.6), (9.8, 6.4), (10.4, 4.2),
              (8.8, 0.4), (8.8, -3.1)),
         trace(STEEL, 6, (4.6, 5.5), (7.2, 4.7), (9.6, 5.5))])),
    ("Crystal Staff", weapon(
        [haft(-8, 8),
         part(GOLD, (5, 4, 3), (7, -1.6), (7, 0.6), (8.4, 2.6), (11.6, 2.8), (12.4, 1.6), (9, -0.5), (12.4, -2.6),
              (11.6, -3.8), (8.4, -3.6)),
         part(TEAL, (6, 5, 4), (8.6, -0.5), (10.4, 1.6), (12, 1.6), (13.6, -0.5), (12, -2.6), (10.4, -2.6))])),
    ("Scythe", weapon(
        [haft(-8, 12),
         part(STEEL, (6, 4, 3), (9.4, 0.4), (13.4, -1.6), (13.4, 2.4), (11.6, 6.4), (7.6, 9.6), (9.6, 5.4)),
         part(GOLD, (5, 4, 3), (9.4, -1.6), (9.4, 0.6), (11.4, 0.6), (11.4, -1.6))])),
]

# --- Mossbound: grown, not forged -------------------------------------------------------------
ROOT_GUARD = part(BARK, (5, 4, 3), (0.4, -1.6), (-0.8, -3.4), (0.6, -3.6), (1.9, -1.6), (1.9, 1.6), (3.4, 2.4), (3.2, 3.8),
                  (0.6, 2.6))
MOSS_HILT = [part(BARK, (4, 4, 4), (-3.6, -0.75), (-3.6, 0.75), (1.4, 0.75), (1.4, -0.75)), ROOT_GUARD]
MOSS_SHEATH = dict(ramp=BARK, metal=MOSS)
MOSSBOUND = [
    ("Shortblade", weapon(                                  # one broad leaf
        [part(MOSS, (6, 4, 3), (1.5, -0.8), (1.5, 0.8), (4.2, 2.8), (6.4, 2.2), (9.6, 0), (6.4, -2.2), (4.2, -2.8)),
         trace(MOSS, 2, (2.5, 0), (7, 0))],
        MOSS_HILT, scabbard(9.4, 1.6, **MOSS_SHEATH, more=[leaf((3, 1), (6, 4))]))),
    ("Longblade", weapon(                                   # a winding root, leaves along it
        [leaf((4, -1), (7.6, -4.4)), leaf((7, 1), (10.6, 4.2)),
         part(BARK, (5, 4, 3), (1.5, -1.6), (3.5, -2.2), (6, -1.2), (8.5, -1.6), (11, -1.5), (14.4, 0), (11, 1.1),
              (8.5, 2.2), (6, 1.6), (3.5, 1.1), (1.5, 1.6)),
         cut(MOSS, 5, (3, -3), (3, 0), (7, -0.4), (14.6, 0.3), (14.6, -3))],
        MOSS_HILT, scabbard(14.4, 1.5, **MOSS_SHEATH, more=[leaf((4, 1), (8, 4))]))),
    ("Maul", weapon(                                        # a stump with a cap of moss
        [haft(-7, 7.5, BARK), leaf((7.4, 2.4), (3.6, 4.8)),
         part(BARK, (5, 4, 3), (6.4, -4.4), (6.8, -2), (6.2, 1), (6.6, 4.4), (11.4, 4.4), (11.4, -4.8)),
         cut(BARK, 6, (6, 3.4), (6, 5), (12, 5), (12, 3.4)),
         cut(MOSS, 4, (9.4, -6), (8.4, -4), (9.4, -2), (8.2, 0), (9.4, 2), (9.4, 3.4), (12, 3.4), (12, -6)),
         cut(MOSS, 5, (10.6, -6), (10.6, 3.4), (12, 3.4), (12, -6))])),
    ("Spear", weapon(                                       # a leaf point, two fronds curl back
        [haft(-9, 10, BARK), leaf((9, 0), (5, 3.8)), leaf((8, -1), (4.8, -3.8)),
         part(MOSS, (6, 4, 3), (8.4, -1.3), (8.4, 0.3), (10.4, 2.6), (12.4, 1.6), (16.4, -0.1), (12.4, -2.6), (10.4, -3.6)),
         trace(MOSS, 2, (9.4, -0.5), (12.6, -0.5))])),
    ("Dagger", weapon(                                      # a hooked thorn
        [part(BARK, (5, 4, 3), (1.5, -1.6), (1.5, 1.6), (4, 1.6), (7.4, 2.4), (6, -0.4), (4, -1.6)),
         cut(BONE, 5, (5, -3), (5, 4), (9, 4), (9, -3))],
        [MOSS_HILT[0], leaf((1.6, 0), (-0.6, 3.6)), part(MOSS, (5, 4, 3), (0.6, -1.6), (0.6, 1.6), (1.7, 1.6), (1.7, -1.6))],
        scabbard(7.4, 1.2, **MOSS_SHEATH))),
    ("Hatchet", weapon(                                     # a flared leaf with a pale edge
        [haft(-5, 9.4, BARK), leaf((7, -1), (4.6, -4.4)),
         part(BARK, (5, 4, 3), (5.8, -1.6), (5.8, 1.4), (9.4, 1.4), (9.4, -1.6)),
         part(MOSS, (4, 3, 3), (6, 0.4), (5.6, 2.4), (2.4, 4.4), (3.4, 6.2), (6, 7.4), (8.6, 7.2), (10.5, 5.8), (10.5, 4),
              (9, 2.4), (9, 0.4), soft=2),
         trace(MOSS, 6, (3.2, 5.2), (5.4, 6.5), (8.4, 6.5), (10, 5.4)), trace(MOSS, 5, (7.4, 1.2), (7.2, 4.6))])),
    ("Crystal Staff", weapon(                               # a crook around a bud
        [haft(-8, 8, BARK), leaf((8, 0), (5, 4)),
         part(BARK, (5, 4, 3), (6.6, -1.4), (8, -4.2), (11.4, -4.4), (13.5, -2.2), (13.5, 1), (12, 1.6), (11.6, -1.6),
              (9.6, -2), (9, 0.4), (6.6, 0.4)),
         part(MOSS, (6, 5, 4), (8.8, 0.2), (9.6, -1.9), (11.6, -1.9), (12.2, 0.2), (11.4, 2.4), (9.6, 2.4))])),
    ("Scythe", weapon(                                      # a fern frond
        [haft(-8, 12, BARK), leaf((9, -1), (6, -4)),
         part(MOSS, (5, 4, 3), (9.6, 0.2), (12.4, -2.4), (13.5, -0.6), (12.4, 1.4), (13.5, 3.6), (11.4, 4.2), (11.6, 7),
              (9.4, 7), (7.4, 9.9), (8.6, 5), (9.6, 2.4)),
         trace(MOSS, 2, (11, 0), (10.6, 3.6), (9, 7))])),
]

# --- Geode: crystal shards break out of violet stone ------------------------------------------
GEODE_HILT = hilt(2.1, SHARD, STONE, STONE)
GEODE_SHEATH = dict(ramp=STONE, metal=SHARD, glow=True)
GEODE = [
    ("Shortblade", weapon(
        [shard((1.5, 1), (5.2, 3.8), 1.1), shard((1.5, 0), (9.7, -0.4), 1.9)],
        GEODE_HILT, scabbard(9.4, 1.6, **GEODE_SHEATH))),
    ("Longblade", weapon(
        [shard((5, -1), (9.6, -4), 1.2), shard((2, 1), (7, 4), 1.2), shard((1.5, 0), (14.5, 0), 1.6)],
        GEODE_HILT, scabbard(14.4, 1.5, **GEODE_SHEATH))),
    ("Maul", weapon(
        [haft(-6, 7.5, STONE, (4, 4, 3)), shard((10.4, 1), (10.9, 5), 1.3), shard((8, 1), (7.6, 7.4), 1.9),
         shard((10.4, -2), (10.9, -5.2), 1.3), shard((8.4, -2), (8.8, -6.6), 1.8),
         part(STONE, (5, 4, 3), (6, -2.6), (6, 1.6), (7.4, 2.4), (10.4, 2.4), (11.4, 1.6), (11.4, -2.6), (10.4, -3.4),
              (7.4, -3.4)),
         cut(SHARD, 5, (8, -1.6), (8, 0.6), (10, 0.6), (10, -1.6), glow=True)])),
    ("Spear", weapon(
        [haft(-9, 9, STONE, (4, 4, 3)), shard((8, 0), (12.4, 3.4), 1.2), shard((8, -1), (11.4, -4.6), 1.2),
         shard((8, -0.5), (16.6, -0.2), 1.6),
         part(STONE, (5, 4, 3), (6.4, -1.6), (6.4, 0.6), (8.6, 1.6), (8.6, -2.6))])),
    ("Dagger", weapon(
        [shard((1.5, 0.6), (5.4, 3.2), 1), shard((1.5, -0.2), (7.6, -0.2), 1.3)],
        [*GEODE_HILT[:2], part(STONE, (5, 4, 3), (0.6, -1.6), (0.6, 1.6), (1.7, 1.6), (1.7, -1.6))],
        scabbard(7.4, 1.2, **GEODE_SHEATH))),
    ("Hatchet", weapon(
        [haft(-5, 9.4, STONE, (4, 4, 3)),
         part(STONE, (5, 4, 3), (5.8, -3), (5.6, 1), (7.4, 1.8), (9.8, 1), (9.4, -3)),
         part(SHARD, (5, 4, 3), (6, 0.4), (5.4, 2.2), (2.4, 4), (4.4, 5.2), (5.8, 7.6), (7.6, 5.8), (10.5, 7), (10, 3), (9, 0.4),
              soft=2),
         trace(SHARD, 3, (7.4, 1.4), (7.4, 4.4)),
         trace(SHARD, 6, (3, 4), (4.8, 4.8), (5.8, 6.6), (7.4, 5.2), (10, 6), glow=True)])),
    ("Crystal Staff", weapon(
        [haft(-8, 8, STONE, (4, 4, 3)),
         part(STONE, (5, 4, 3), (6, -1.6), (6, 0.6), (7, 2.6), (9, 3.2), (9, -4.2), (7, -3.6)),
         shard((8, 1.6), (11, 5.4), 1.1), shard((8, -2.6), (11.6, -5.6), 1.1), shard((7.6, -0.5), (14.5, -0.2), 1.7)])),
    ("Scythe", weapon(
        [haft(-8, 12, STONE, (4, 4, 3)), shard((10.6, 5), (7.4, 9.8), 1.3), shard((11.4, 2), (10.4, 7.6), 1.5),
         shard((11.4, -1), (12.6, 4.6), 1.6),
         part(STONE, (5, 4, 3), (9.4, -2), (9.4, 0.8), (13.4, 0.8), (13.4, -2))])),
]

# --- Cinderforged: sooty slabs, still hot inside ----------------------------------------------
CINDER_HILT = hilt(2.6, EMBER, GOLD, CRIMSON)
CINDER_SHEATH = dict(ramp=SOOT, metal=EMBER, glow=True)
SLAB = (5, 4, 3)
CINDERFORGED = [
    ("Shortblade", weapon(                                  # a cleaver
        [part(SOOT, SLAB, (1.5, -1.6), (1.5, 1.4), (3, 3.2), (7.6, 3.2), (9.5, -1.6)),
         ember((2.6, 0), (4.6, 0), (5.6, 1.4), (7.4, 1.4))],
        CINDER_HILT, scabbard(9.4, 1.6, **CINDER_SHEATH))),
    ("Longblade", weapon(                                   # a slab with a notched back
        [part(SOOT, SLAB, (1.5, -2.1), (1.5, 2.1), (11, 2.1), (14.5, 0), (12.6, -2.1), (9, -2.1), (8.4, -0.9), (7, -0.9),
              (6.4, -2.1)),
         ember((3, 0), (5, 0.6), (8, 0), (11.4, 0))],
        CINDER_HILT, scabbard(14.4, 1.9, **CINDER_SHEATH))),
    ("Maul", weapon(                                        # an anvil with a furnace in it
        [haft(-6, 7.5, SOOT), part(GOLD, (5, 4, 4), (-7.4, -1.6), (-7.4, 0.6), (-5.6, 0.6), (-5.6, -1.6)),
         part(SOOT, SLAB, (5.6, -3.4), (5.6, 2.4), (7.6, 3), (7.6, 6.4), (11.4, 4.6), (11.4, -5), (7.6, -5), (7.6, -3.4)),
         cut(EMBER, 4, (7.4, -2.6), (7.4, 1.6), (10.4, 1.6), (10.4, -2.6), glow=True),
         cut(EMBER, 6, (8.4, -1.6), (8.4, 0.6), (9.4, 0.6), (9.4, -1.6), glow=True)])),
    ("Spear", weapon(                                       # a barbed head
        [haft(-9, 10, SOOT), part(GOLD, (5, 4, 4), (6, -1.6), (6, 0.6), (7.4, 0.6), (7.4, -1.6)),
         part(SOOT, SLAB, (8.4, -1.6), (6.6, -4.4), (10.6, -3.4), (16.4, -0.1), (10.6, 2.4), (6.6, 3.4), (8.4, 0.6)),
         ember((8.4, -0.5), (13, -0.5))])),
    ("Dagger", weapon(                                      # snapped off, the break still glows
        [part(SOOT, SLAB, (1.5, -1.6), (1.5, 1.6), (5.6, 1.6), (6.4, 0.4), (7.5, -0.4), (6.6, -1.6)),
         cut(EMBER, 5, (5.2, -3), (5.2, 3), (9, 3), (9, -3), glow=True)],
        [*CINDER_HILT[:2], part(GOLD, (5, 4, 3), (0.6, -1.6), (0.6, 1.6), (1.7, 1.6), (1.7, -1.6))],
        scabbard(7.4, 1.2, **CINDER_SHEATH))),
    ("Hatchet", weapon(                                     # a bearded slab
        [haft(-5, 9.4, SOOT),
         part(SOOT, SLAB, (6, -2.6), (6, 1), (4.6, 2.4), (2.4, 3.4), (2.4, 6.6), (10.4, 6.6), (10.4, -2.6)),
         ember((2.6, 5.5), (10, 5.5)), ember((8, 0), (7, 2), (8, 3), tone=4)])),
    ("Crystal Staff", weapon(                               # a brazier cage
        [haft(-8, 8, SOOT),
         part(EMBER, (6, 5, 4), (8, -2.4), (8, 1.4), (10.4, 2.4), (14.4, -0.1), (10.4, -3.4), glow=True),
         part(SOOT, SLAB, (6.8, -2.6), (6.8, 1.6), (8, 3.6), (12, 3.6), (12, 2.4), (9, 1.6), (9, -2.6), (12, -3.4), (12, -4.6),
              (8, -4.6))])),
    ("Scythe", weapon(                                      # a chipped crescent, hot along the edge
        [haft(-8, 12, SOOT),
         part(SOOT, SLAB, (8.6, 0.4), (11, -2.6), (13.4, -2.6), (13.4, 1.4), (12, 2), (13, 3), (12.4, 6), (7.4, 9.8), (8.4, 5)),
         ember((9.4, 1), (9.6, 4), (8.4, 8.4)),
         part(GOLD, (5, 4, 3), (8.8, -1.6), (8.8, 0.6), (10, 0.6), (10, -1.6))])),
]

WEAPON = PLAIN + [(f"{theme} {name}", draw) for theme, skins in
                  (("Mossbound", MOSSBOUND), ("Geode", GEODE), ("Cinderforged", CINDERFORGED)) for name, draw in skins]
