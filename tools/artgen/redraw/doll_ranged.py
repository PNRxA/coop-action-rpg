"""Bows, arbalests and slings (own colours): weapon variants 33-56, in threes, plain to Starhung.

Like the melee weapons they are data, painted by `doll_weapons.paint`: points (a, b) in the weapon's
own axes, a = along the aim, b = across. What differs is how they are held:

- **Bow** (`Aimed`): a = 0, b = 0 is the grip in the outstretched far hand; the limbs run along b and
  bend back as the string is drawn. A limb is given once and mirrored. In the ordinary rows it hangs
  from the near hand at its grip, limbs along the pose's weapon angle, string on top.
- **Arbalest**: a = 0 is the trigger, `REACH` pixels behind the fore-end that the far hand holds.
- **Sling**: a cord from the near hand to a pouch: whirled and thrown in the slash rows, hanging and
  trailing with the hair and cloak everywhere else.

Strings, cords and shafts are one-pixel threads. Their outline is kept off the body
(`Canvas.thread`, `parts.render_part`), so a drawn string does not cut a black bar across the chest.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R
from redraw import doll_kit as D
from redraw import dusk_kit as DUSK
from redraw.doll_kit import BONE, CRIMSON, GOLD, LEATHER, MOSS, NAVY, STEEL, STONE
from redraw.doll_weapons import BARK, EMBER, SHARD, SOOT, cut, ember, leaf, paint, part, shard, trace

GLASS = D.own(K.ramp("1b2a3c", "3f6c96", "6fa8c8", "a4d4e2", "d8f4f0", "ffffff"))     # Galeborn: blown glass
ROSE = D.own(K.ramp("30143a", "742c50", "b84662", "e0707c", "f6a29a", "ffdcc8"))
PEARL = D.own(K.ramp("22243a", "586682", "94a8a8", "c6d6c8", "eef4de", "ffffff"))     # Tidewrought steel
CORAL = D.own(K.ramp("381a3a", "74304c", "b04c54", "d8705c", "f0a07c", "fcd8b0"))
LAMP = D.own(K.ramp("1a3432", "4c7a3c", "8cb844", "c4e45c", "e6ff80", "fbffd8"))      # drowned light
HEMP = D.own(K.ramp("2a1f38", "64505a", "9a8878", "cdbf9c", "ece2c0", "fffbea"))
MOON = {**D.own(DUSK.EDGE), 1: DUSK.NIGHT[0]}                # Starhung: silver-lilac steel, night slate, a primrose star on red thread
SLATE = D.own(DUSK.NIGHT)
STARLIGHT = {**D.own(DUSK.STAR), 1: DUSK.NIGHT[0]}
THREAD = D.own(DUSK.BLOOD)
LEAD = D.own(DUSK.PEWTER)
IVORY = {**BONE, 1: BARK[1]}
REACH = 8                   # arbalest: from the trigger to the hand under the fore-end


# --- axes ------------------------------------------------------------------------------------
class Aimed:
    """Origin h (moved to a pixel centre) and the aim d; b = + is to the left of the aim (up when it
    points forward). `bend`: how far a bow's limbs are pulled back, 0..1."""

    def __init__(self, h, d, bend=0.0):
        self.h = (math.floor(h[0]) + 0.5, math.floor(h[1]) + 0.5)
        self.d, self.e, self.bend = d, (d[1], -d[0]), bend
        self.lit = (0, -1) if abs(d[1]) > 0.35 else (1, 0)

    def at(self, a, b=0.0):
        t = abs(b) / 10.0
        a, b = a - self.bend * 2.6 * t * t, b * (1 - 0.10 * self.bend * t)
        return (self.h[0] + self.d[0] * a + self.e[0] * b, self.h[1] + self.d[1] * a + self.e[1] * b)

    def fit(self, pts, along):
        """Slides through the hand (along the axis `along`), then moves by whole pixels until every
        point lies inside the cell and above the ground."""
        def out(h):
            old, self.h = self.h, h
            q = [self.at(*p) for p in pts]
            self.h = old
            return (min(0, min(p[0] for p in q) - 2.1) or max(0, max(p[0] for p in q) - 45.9),
                    min(0, min(p[1] for p in q) - 2.1) or max(0, max(p[1] for p in q) - 45.4))
        best = min(((abs(ox) + abs(oy), abs(k), k) for k in range(-5, 6) for ox, oy in
                    (out((self.h[0] + round(along[0] * k), self.h[1] + round(along[1] * k))),)))
        k = best[2]
        h = (self.h[0] + round(along[0] * k), self.h[1] + round(along[1] * k))
        ox, oy = out(h)
        self.h = (h[0] - math.copysign(math.ceil(abs(ox)), ox), h[1] - math.copysign(math.ceil(abs(oy)), oy))
        return self


def points(layers):
    return [p for l in layers if l[0] == "part" for p in l[3]]


def thread(cv, pts, ramp, tone, glow=False, over=False):
    """A one-pixel line through cell points, outlined only where nothing of the weapon lies yet."""
    m = D.none()
    for p, q in zip(pts, pts[1:]):
        m |= D.line(p, q)
    if not over:
        m &= ~cv.fill
    ring = R.dilate(m) & ~m & ~cv.drawn
    cv.put(ring, ramp[1], 6, ch=D.PRIMARY, glow=False)
    cv.ink |= ring
    cv.put(m, ramp[tone], 6, ch=D.TRIM if glow else None, glow=glow)
    cv.thread = (cv.thread & ~m) | ring
    return m


def solid(cv, g, layers):
    """Parts drawn over threads: what they cover is no thread any more."""
    cv2 = D.Canvas()
    paint(cv2, g, layers)
    paint(cv, g, layers)
    cv.thread &= ~cv2.drawn


def on_back(sk):
    """Where a weapon slung on the back has its middle."""
    return (sk.sh_b[0] - 5.0, sk.sh_b[1] + 3.5)


# --- the bow ---------------------------------------------------------------------------------
def mirrored(layers):
    """Both limbs of a bow drawn as its upper one."""
    out = []
    for kind, ramp, tone, pts, opt in layers:
        out += [(kind, ramp, tone, pts, opt), (kind, ramp, tone, tuple((a, -b) for a, b in pts), opt)]
    return out


def limb(ramp, *spine, w=(1.3, 0.95), tones=(5, 4, 3), glow=False):
    """A strip along `spine` (from the grip to the tip), w = half width at both ends."""
    n = len(spine) - 1
    front, back = [], []
    for i, (a, b) in enumerate(spine):
        p, q = spine[max(0, i - 1)], spine[min(n, i + 1)]
        dx, dy = q[0] - p[0], q[1] - p[1]
        k = (w[0] + (w[1] - w[0]) * i / n) / math.hypot(dx, dy)
        front.append((a + dy * k, b - dx * k))
        back.append((a - dy * k, b + dx * k))
    return part(ramp, tones, *front, *reversed(back), glow=glow)


ARROW = dict(shaft=(LEATHER, 5), head=(STEEL, 6), fletch=(CRIMSON, 5))


def arrow(cv, g, nock, length, shaft, head, fletch, glow=False):
    """An arrow or bolt from the cell point `nock` along the aim."""
    d, e = g.d, g.e

    def at(a, b=0.0):
        return (nock[0] + d[0] * a + e[0] * b, nock[1] + d[1] * a + e[1] * b)
    while length > 5 and not (2 <= at(length)[0] <= 46 and 2 <= at(length)[1] <= 46):
        length -= 1
    thread(cv, [at(0), at(length)], *shaft, over=True)
    tip = R.dilate(D.line(at(length - 1.5), at(length - 1.5))) & (D.none() | D.disc(at(length - 1.5), 1.1))
    tip &= ~D.line(at(length - 2.6), at(length - 2.6))
    ring = R.dilate(tip) & ~cv.drawn
    cv.put(ring, head[0][1], 6, ch=D.PRIMARY, glow=False)
    cv.ink |= ring
    cv.thread |= ring
    m = tip | D.line(at(length), at(length))
    cv.put(m, head[0][head[1]], 6, ch=D.TRIM if glow else None, glow=glow)
    cv.thread &= ~m
    cv.put(D.line(at(1), at(2)), fletch[0][fletch[1]], 6)


def bow(limbs, riser=(), string=(HEMP, 4, False), nock=(-3.4, 9.6), shot=ARROW, one=()):
    """limbs: layers of the upper limb; one: layers that are not mirrored; nock: where the string
    is tied to the upper tip."""
    layers = [*mirrored(limbs), *riser, *one]
    pts = points(layers)

    def draw(sk, cv):
        p = sk.pose
        if p.draw is not None:
            g = Aimed(sk.hand_b, D.direction(sk.weapon_dir), p.draw)
            cv.fingers.append((g.h, 1))
        elif p.tool == "sheathed":
            g = Aimed(on_back(sk), D.direction(-116.565051)).fit(pts, (0, 1))
        else:
            x, y = sk.hand_f
            d = D.direction(sk.weapon_dir)
            if y > 40:                                                  # dropped: flat on the ground
                d = (0.0, 1.0)
            elif y < sk.neck[1] + 3 and d[0] > 0.3 or abs(d[0]) < 0.4:      # raised: upright in front
                d = (1.0, 0.0) if d[0] >= -0.4 else (-1.0, 0.0)
            else:                                                       # carried: string on top
                d = (d[1], -d[0]) if d[0] < 0 else (-d[1], d[0])
            along = (d[1], -d[0])
            g = Aimed((x, y), d).fit(pts, along)
        ramp, tone, glow = string
        paint(cv, g, layers)
        ends = [g.at(nock[0], s * nock[1]) for s in (1, -1)]
        mid = [sk.hand_f] if p.draw and p.nocked else []
        thread(cv, [ends[0], *mid, ends[1]], ramp, tone, glow)
        if mid:
            arrow(cv, g, mid[0], 14, **shot)
    return draw


# --- the arbalest ----------------------------------------------------------------------------
BOLT = dict(shaft=(LEATHER, 6), head=(STEEL, 6), fletch=(CRIMSON, 5))


def arbalest(stock, prod, string=(HEMP, 4, False), nock=(4.6, 6.8), shot=BOLT, latch=0.5):
    """stock: layers along the aim; prod: layers of the upper half of the short bow across it."""
    arms = mirrored(prod)
    layers = [*arms, *stock]
    pts = points(layers)

    def draw(sk, cv):
        p = sk.pose
        d = D.direction(sk.weapon_dir)
        pull = 0.45                                         # carried half spanned: a straight string is lost
        if p.draw is not None:
            h = (math.floor(sk.hand_b[0]) + 0.5 - round(d[0] * REACH * (1 if abs(d[0]) > 0.9 or abs(d[1]) > 0.9 else 0.98)),
                 math.floor(sk.hand_b[1]) + 0.5 - round(d[1] * REACH * (1 if abs(d[0]) > 0.9 or abs(d[1]) > 0.9 else 0.98)))
            g = Aimed(h, d)
            pull = p.draw
            cv.fingers.append((sk.hand_b, 1))
        elif p.tool == "sheathed":
            g = Aimed((sk.sh_b[0] - 5.0, sk.sh_b[1] + 8.5), D.direction(-161.565051)).fit(pts, (0, 1))
        else:
            g = Aimed(sk.hand_f, d).fit(pts, d)
            if d[0] < 0:
                g.e = (-g.e[0], -g.e[1])
        paint(cv, g, layers)
        ends = [g.at(nock[0], s * nock[1]) for s in (1, -1)]
        at = nock[0] + (latch - nock[0]) * pull
        ramp, tone, glow = string
        for q in ends:
            thread(cv, [q, g.at(at)], ramp, tone, glow, over=True)
        if p.nocked:
            arrow(cv, g, g.at(latch), 12, **shot)
    return draw


# --- the sling -------------------------------------------------------------------------------
def sling(pouch, stone, cord=(HEMP, 4, False), tail=()):
    """pouch: layers around (0, 0) = the middle of the cradle, a = away from the hand; stone: the
    layers of what lies in it; tail: layers at the cord's loose end."""
    def draw(sk, cv):
        p = sk.pose
        ramp, tone, glow = cord
        hx, hy = sk.hand_f
        slash = p.draw is None and p.tool is None and p.smear or p.draw is not None
        whirl = slash_frame(sk)
        if p.tool == "sheathed":                            # hung over the shoulder, the pouch at the hip
            h = (sk.sh_b[0] - 4.5, sk.sh_b[1] - 0.5)
            low = Aimed((h[0] - 1.5, min(41.5, h[1] + 9.0)), D.direction(-18.434949))
            thread(cv, [h, (h[0] - 3.0, h[1] + 4.0), low.at(-1.0, 0.5)], ramp, tone, glow)
            solid(cv, low, [*stone, *pouch])
            return
        if whirl is None:                                   # hanging, or trailing behind a run
            sway = min(1.0, max(0.0, p.cape - 0.2) + 0.35 * max(0.0, p.cape_lift))
            deg = min((0.0, -18.434949, -26.565051, -45.0, -63.434949, -71.565051), key=lambda q: abs(q + 80 * sway))
            d = D.direction(deg)
            n = 8.0
            g = Aimed((hx + d[0] * n, hy + d[1] * n), d)
            while n > 2 and max(g.at(*q)[1] for q in points(pouch)) > 45.4:
                n -= 1.0
                g = Aimed((hx + d[0] * n, hy + d[1] * n), d)
            if n < 5:                                       # the hand is at the ground: it lies there
                g = Aimed((min(41.0, hx + 6.0), 43.5), (1.0, 0.0))
                d, n = (1.0, 0.0), 6.0
            k = min(1.6, n * 0.2)
            for s in (k, -k):
                side = (hx + d[0] * n * 0.45 + d[1] * s, min(45.0, hy + d[1] * n * 0.45 - d[0] * s))
                thread(cv, [(hx, hy), side, g.at(-0.6, s * 0.8)], ramp, tone if s > 0 else tone - 1, glow and s > 0)
            solid(cv, g, [*stone, *pouch])
            return
        d = D.direction(sk.weapon_dir)
        loaded, reach = whirl

        def room(n, m=4.0):
            return 3 <= hx + d[0] * (n + m) <= 45 and 3 <= hy + d[1] * (n + m) <= 44.5
        n = reach
        while n > 4 and not room(n):
            n -= 1.0
        g = Aimed((hx + d[0] * n, hy + d[1] * n), d)
        if loaded:                                          # taut, both cords in the hand
            for s in (1.0, -1.0):
                thread(cv, [(hx, hy), g.at(-1.0, s * 1.3)], ramp, tone if s > 0 else tone - 1, glow and s > 0)
            solid(cv, g, [*stone, *pouch])
            return
        # let go: one end stays in the hand, the pouch opens and the other cord whips on past it
        thread(cv, [(hx, hy), g.at(-0.5)], ramp, tone, glow)
        e = g.e if g.e[1] < 0 or abs(d[1]) > 0.9 else (-g.e[0], -g.e[1])
        curl = [g.at(0.5)]
        for a, b in ((2.6, 0.4), (5.0, 1.8), (6.4, 4.0)):
            q = (g.h[0] + d[0] * a + e[0] * b, g.h[1] + d[1] * a + e[1] * b)
            curl.append((min(44.5, max(3.5, q[0])), min(44.5, max(3.5, q[1]))))
        thread(cv, curl, ramp, tone, glow)
        if tail:
            solid(cv, Aimed(curl[-1], d), tail)
        solid(cv, g, pouch)
    return draw


def slash_frame(sk):
    """(loaded, cord length) in the rows that throw: the slash rows' poses and the aim rows."""
    p = sk.pose
    if p.draw is not None:
        return p.nocked, 9.0
    if p.throw is None:
        return None
    return p.throw == 0, (9.0, 8.0, 8.0, 7.0)[p.throw]


# --- tier I: withy, ash and hemp -------------------------------------------------------------
def grip(ramp=LEATHER, tones=(5, 4, 3), half=2.0):
    return part(ramp, tones, (-0.9, -half), (-0.9, half), (1.2, half), (1.2, -half))


PEBBLE = [part(STONE, (6, 5, 4), (-0.6, -1.5), (-0.6, 1.5), (1.6, 1.5), (2.8, 0.6), (2.8, -0.6), (1.6, -1.5))]
CRADLE = ((-2.0, -1.8), (-2.0, 1.8), (0.6, 2.4), (0.6, -2.4))

PLAIN = [
    ("Withy Bow", bow([limb(LEATHER, (0.6, 0), (0.4, 3.5), (-0.8, 6.8), (-3.0, 10))], [grip(CRIMSON)])),
    ("Millwright's Arbalest", arbalest(
        [part(LEATHER, (5, 4, 3), (-5.4, -2.6), (-5.4, 0.9), (9.6, 0.9), (9.6, -1.0), (0, -1.0), (-2.6, -2.6)),
         part(STEEL, (6, 4, 3), (9.4, -1.7), (9.4, 1.6), (11.0, 1.6), (11.0, -1.7))],
        [limb(STEEL, (7.8, 0), (7.4, 3.4), (5.2, 6.8), w=(1.3, 0.8), tones=(5, 4, 3))])),
    ("Drover's Sling", sling([part(LEATHER, (5, 4, 3), *CRADLE)], PEBBLE)),
]

# --- tier II, Tempered: blued steel and brass ------------------------------------------------
STONES = {k: [part(r, t, *PEBBLE[0][3], glow=g)] for k, r, t, g in (
    ("iron", STEEL, (6, 4, 3), False), ("ember", EMBER, (6, 5, 4), True), ("glass", GLASS, (6, 5, 4), True),
    ("pearl", LAMP, (6, 5, 4), True), ("burr", BARK, (6, 5, 4), False), ("shard", SHARD, (6, 5, 4), True))}


def stock(ramp, *more, butt=2.6, tones=(5, 4, 3), nose=None):
    """The arbalest's stock with its butt; nose: the ramp of the stirrup at its front."""
    return [part(ramp, tones, (-5.4, -butt), (-5.4, 0.9), (9.6, 0.9), (9.6, -1.0), (0, -1.0), (-2.6, -butt)),
            *([part(nose, (6, 4, 3), (9.4, -1.7), (9.4, 1.6), (11.0, 1.6), (11.0, -1.7))] if nose else []), *more]


TEMPERED = [
    ("Tempered Bow", bow(                                   # a steel recurve, the tips flick forward
        [limb(STEEL, (0.4, 0), (0.8, 3.6), (-1.6, 7.2), (-2.6, 9.0), (-0.6, 11.0), w=(1.2, 0.9)),
         part(GOLD, (5, 4, 3), (-3.0, 7.0), (-3.0, 8.4), (-0.6, 8.0), (-0.6, 6.6))],
        [grip(NAVY)], nock=(-2.8, 9.2), shot=dict(shaft=(LEATHER, 5), head=(STEEL, 6), fletch=(NAVY, 5)))),
    ("Tempered Arbalest", arbalest(                         # a double prod on a navy stock
        stock(NAVY, cut(GOLD, 5, (-3.4, -4), (-3.4, 2), (-2.2, 2), (-2.2, -4)), nose=GOLD),
        [limb(STEEL, (6.0, 0), (5.6, 2.6), (4.4, 4.6), w=(0.9, 0.7), tones=(4, 3, 3)),
         limb(STEEL, (8.4, 0), (8.6, 3.6), (5.6, 7.4), w=(1.3, 0.9), tones=(6, 4, 3))], nock=(4.8, 7.4))),
    ("Tempered Sling", sling(                               # chain and a riveted cradle
        [part(NAVY, (5, 4, 3), *CRADLE), cut(GOLD, 5, (-0.6, -3), (-0.6, -1.4), (0.6, -1.4), (0.6, -3)),
         cut(GOLD, 5, (-0.6, 3), (-0.6, 1.4), (0.6, 1.4), (0.6, 3))],
        STONES["iron"], cord=(STEEL, 4, False), tail=[part(GOLD, (5, 4, 3), (-1, -1), (-1, 1), (1, 1), (1, -1))])),
]

# --- tier III, Cinderforged: sooty slabs, still hot inside -----------------------------------
HOT = (EMBER, 4, True)
HOT_SHOT = dict(shaft=(SOOT, 5), head=(EMBER, 6), fletch=(CRIMSON, 5), glow=True)
CINDER = [
    ("Cinderforged Bow", bow(                               # two broken slabs around a furnace grip
        [part(SOOT, (5, 4, 3), (1.6, 1.4), (2.6, 4.6), (0.8, 7.4), (0.8, 9.0), (-2.6, 11.0), (-3.4, 9.4), (-1.6, 7.0), (-0.6, 4.4),
              (-1.0, 1.4)), ember((0.6, 3), (0.8, 5), (-0.6, 7.6), tone=4)],
        [part(EMBER, (6, 5, 4), (-0.9, -1.6), (-0.9, 1.6), (1.4, 1.6), (1.4, -1.6), glow=True)], string=HOT, nock=(-3.0, 9.6),
        shot=HOT_SHOT)),
    ("Cinderforged Arbalest", arbalest(                     # an anvil for a prod
        stock(SOOT, cut(EMBER, 5, (6.6, -0.6), (6.6, 0.6), (9.4, 0.6), (9.4, -0.6), glow=True), butt=3.2, nose=GOLD),
        [part(SOOT, (5, 4, 3), (6.4, 0), (6.4, 2.6), (3.8, 5.4), (3.8, 7.4), (6.8, 7.4), (9.4, 4.0), (9.4, 0)),
         ember((7.6, 2), (7.4, 4), (5.4, 6.4), tone=4)], string=HOT, nock=(4.4, 6.6), shot=HOT_SHOT)),
    ("Cinderforged Sling", sling(                           # tongs of iron, a live coal
        [part(SOOT, (5, 4, 3), (-2.6, -2.4), (-2.6, 2.4), (0.8, 3.0), (0.8, 1.4), (-0.6, 1.0), (-0.6, -1.0), (0.8, -1.4), (0.8, -3.0))],
        STONES["ember"], cord=(CRIMSON, 5, False), tail=[part(SOOT, (5, 4, 3), (-1, -1), (-1, 1), (1.4, 1), (1.4, -1))])),
]

# --- tier IV, Galeborn: blown glass, gold and rose ribbons -----------------------------------
AIR = (GLASS, 5, True)
AIR_SHOT = dict(shaft=(GOLD, 5), head=(GLASS, 6), fletch=(ROSE, 5), glow=True)
GALE = [
    ("Galeborn Bow", bow(                                   # a pair of wings, feathers swept forward
        [part(GLASS, (5, 4, 3), (0.0, 1.0), (3.4, 4.0), (1.6, 4.4), (3.6, 7.2), (1.0, 7.2), (2.0, 10.2), (-3.6, 10.6), (-2.6, 8.0),
              (-1.0, 4.6), (-1.0, 1.0)),
         trace(GLASS, 6, (0.6, 2.4), (0, 5.6), (-1.6, 9.6))],
        [grip(GOLD, half=1.6)], one=[part(ROSE, (5, 4, 3), (-0.6, -10.4), (-3.4, -13.2), (-1.8, -13.2), (0.6, -11.0))],
        string=AIR, nock=(-3.2, 10.0), shot=AIR_SHOT)),
    ("Galeborn Arbalest", arbalest(                         # a swallow with its wings back
        stock(GOLD, part(ROSE, (5, 4, 3), (-5.0, -2.0), (-5.0, 0.4), (-7.6, 1.6), (-6.8, -0.6), (-7.8, -2.8)), butt=1.8),
        [part(GLASS, (6, 4, 3), (8.8, 0), (9.6, 2.0), (6.4, 5.4), (2.4, 8.4), (3.6, 5.8), (2.8, 5.0), (5.4, 3.2), (5.6, 0)),
         trace(GLASS, 6, (7.8, 1.4), (4.6, 5.4))], string=AIR, nock=(3.4, 7.2), shot=AIR_SHOT, latch=0.0)),
    ("Galeborn Sling", sling(                               # a ribbon that ends in feathers
        [part(GLASS, (6, 4, 3), (-2.2, -1.0), (-2.2, 1.0), (-0.6, 2.6), (1.2, 3.8), (0.8, 1.2), (0.8, -1.2), (1.2, -3.8), (-0.6, -2.6))],
        STONES["glass"], cord=(ROSE, 5, False), tail=[part(GLASS, (6, 4, 3), (-1, -0.8), (-1, 0.8), (1.4, 1.6), (3.0, 0), (1.4, -1.6))])),
]

# --- tier V, Tidewrought: pearl steel, coral and the drowned light ---------------------------
GLOW = (LAMP, 5, True)
TIDE_SHOT = dict(shaft=(PEARL, 4), head=(LAMP, 5), fletch=(CORAL, 5), glow=True)


def lure(a, b, r=1.3):
    return part(LAMP, (6, 5, 4), (a - r, b - r * 0.6), (a - r, b + r * 0.6), (a - r * 0.6, b + r), (a + r * 0.6, b + r),
                (a + r, b + r * 0.6), (a + r, b - r * 0.6), (a + r * 0.6, b - r), (a - r * 0.6, b - r), glow=True)


TIDE = [
    ("Tidewrought Bow", bow(                                # two fish hooks, a lure light in each bend
        [limb(PEARL, (0.4, 0), (1.4, 4), (-0.4, 7.4), (-2.6, 9.6), (-0.4, 11.6), (2.4, 10.4), w=(1.3, 0.8)),
         lure(0.9, 8.6, 1.1)],
        [grip(CORAL), part(CORAL, (5, 4, 3), (1.0, 2.0), (3.6, 3.4), (3.0, 4.2), (1.0, 3.8)),
         part(CORAL, (5, 4, 3), (1.0, -2.0), (3.6, -3.4), (3.0, -4.2), (1.0, -3.8))], string=GLOW, nock=(-2.8, 9.4),
        shot=TIDE_SHOT)),
    ("Tidewrought Arbalest", arbalest(                      # the two arms of an anchor
        stock(CORAL, lure(6.8, 0, 1.2), nose=PEARL),
        [limb(PEARL, (9.4, 0), (8.6, 3.4), (5.6, 6.0), (3.4, 7.0), w=(1.4, 0.9)),
         part(PEARL, (6, 4, 3), (4.6, 5.2), (2.0, 5.4), (3.6, 8.8), (5.6, 7.6))], string=GLOW, nock=(3.8, 6.6), shot=TIDE_SHOT,
        latch=0.0)),
    ("Tidewrought Sling", sling(                            # half a clam with a light in it
        [part(PEARL, (6, 4, 3), (-2.6, -0.8), (-2.6, 0.8), (-1.6, 2.8), (0.8, 3.6), (0.8, -3.6), (-1.6, -2.8)),
         trace(CORAL, 4, (-2, 0.6), (0.4, 1.8)), trace(CORAL, 4, (-2, -0.6), (0.4, -1.8))],
        STONES["pearl"], cord=(HEMP, 5, False), tail=[lure(0.4, 0, 1.2)])),
]

# --- Mossbound: grown, not forged ------------------------------------------------------------
VINE = (MOSS, 5, False)
LEAF_SHOT = dict(shaft=(BARK, 5), head=(IVORY, 6), fletch=(MOSS, 5))
MOSSY = [
    ("Mossbound Bow", bow(                                  # one forked root, still in leaf
        [limb(BARK, (0.6, 0), (1.2, 2.6), (0.0, 5.0), (-0.2, 7.4), (-3.2, 10.2), w=(1.4, 0.8), tones=(5, 4, 3)),
         leaf((0.4, 5.6), (4.0, 8.2), 1.2)],
        [part(MOSS, (5, 4, 3), (-0.9, -1.8), (-0.9, 1.8), (1.6, 1.4), (1.6, -1.4))], one=[leaf((-1.0, -8), (1.6, -11.6), 1.2)],
        string=VINE, shot=LEAF_SHOT)),
    ("Mossbound Arbalest", arbalest(                        # a stump with antlers of root
        stock(BARK, cut(MOSS, 5, (-5.6, 0), (-5.6, 2), (4, 2), (4, 0)), leaf((-3, -1.6), (-0.4, -4.6), 1.2), butt=3.0),
        [limb(BARK, (8.2, 0), (8.4, 2.4), (6.4, 4.4), (5.2, 7.4), w=(1.4, 0.8), tones=(5, 4, 3)),
         leaf((7.6, 3.0), (10.4, 5.6), 1.1)], string=VINE, nock=(4.8, 7.0), shot=LEAF_SHOT)),
    ("Mossbound Sling", sling(                              # a leaf folded round a burr
        [part(MOSS, (6, 4, 3), (-2.8, 0), (-1.4, 2.2), (0.6, 3.2), (3.2, 1.8), (1.0, 1.2), (0.6, 0), (1.0, -1.2), (3.2, -1.8), (0.6, -3.2),
              (-1.4, -2.2))],
        STONES["burr"], cord=(BARK, 5, False), tail=[leaf((-1, 0), (3.0, 0), 1.2)])),
]

# --- Geode: crystal shards break out of violet stone -----------------------------------------
RAY = (SHARD, 5, True)
RAY_SHOT = dict(shaft=(STONE, 5), head=(SHARD, 6), fletch=(SHARD, 4), glow=True)
GEO = [
    ("Geode Bow", bow(                                      # three shards to a limb, end to end
        [shard((0.6, 1.4), (1.8, 6.4), 1.5), shard((0.4, 5.0), (-3.6, 10.8), 1.3), shard((1.0, 5.0), (3.4, 9.0), 1.0)],
        [part(STONE, (5, 4, 3), (-1.2, -2.2), (-1.2, 2.2), (1.8, 2.8), (1.8, -2.8))], string=RAY, nock=(-3.0, 9.8), shot=RAY_SHOT)),
    ("Geode Arbalest", arbalest(                            # a split druse, the shards are the prod
        stock(STONE, part(STONE, (5, 4, 3), (5.4, -2.2), (5.4, 2.2), (9.4, 1.8), (9.4, -1.8)),
              cut(SHARD, 5, (6.6, -0.8), (6.6, 0.8), (8.4, 0.8), (8.4, -0.8), glow=True)),
        [shard((7.0, 1.0), (4.4, 7.8), 1.6), shard((8.4, 1.0), (10.0, 5.2), 1.2)], string=RAY, nock=(4.8, 7.0), shot=RAY_SHOT)),
    ("Geode Sling", sling(                                  # a cracked geode, hollow side out
        [part(STONE, (5, 4, 3), (-2.6, -1.6), (-2.6, 1.6), (-0.4, 3.0), (1.0, 2.2), (0, 0), (1.0, -2.2), (-0.4, -3.0)),
         cut(SHARD, 5, (-0.8, -1.4), (-0.8, 1.4), (1, 1.4), (1, -1.4), glow=True)],
        STONES["shard"], cord=(STONE, 5, False), tail=[shard((-1, 0), (3.4, 0), 1.1)])),
]

# --- tier VI, Starhung: a silver moon, a level beam, a star in a net -------------------------
PALE = (STARLIGHT, 4, True)
STAR_SHOT = dict(shaft=(MOON, 5), head=(STARLIGHT, 6), fletch=(THREAD, 5), glow=True)


def star(a, b, r=2.0, k=0.7):
    """A four-pointed star around (a, b)."""
    return part(STARLIGHT, (6, 5, 4), (a - r, b), (a - k, b + k), (a, b + r), (a + k, b + k), (a + r, b), (a + k, b - k), (a, b - r),
                (a - k, b - k), glow=True)


def plumb(a, b):
    """A small lead bob, its point towards -b."""
    return part(LEAD, (6, 5, 4), (a - 1.2, b + 1.0), (a + 1.2, b + 1.0), (a + 1.2, b - 0.4), (a, b - 2.4), (a - 1.2, b - 0.4))


STARHUNG = [
    ("Starhung Bow", bow(                                   # a quarter moon with a star at each horn
        [part(MOON, (6, 5, 4), (3.0, 0), (2.8, 3.8), (1.0, 7.4), (-3.0, 10.8), (-1.6, 7.6), (-0.6, 4.2), (-0.4, 0)),
         trace(SLATE, 5, (0.2, 2.6), (-0.2, 5.0), (-1.4, 8.2)), star(-3.6, 10.6, 1.6, 0.6)],
        [grip(THREAD, half=1.8)], string=PALE, nock=(-3.0, 9.2), shot=STAR_SHOT)),
    ("Starhung Arbalest", arbalest(                         # a balance: the prod is its beam, a pan on each end
        stock(SLATE, cut(THREAD, 5, (-3.6, -4), (-3.6, 2), (-2.4, 2), (-2.4, -4)), star(9.4, 0, 2.0, 0.8), butt=2.8, tones=(6, 5, 4)),
        [limb(MOON, (7.6, 0), (8.4, 3.6), (7.6, 8.0), w=(1.4, 1.0), tones=(5, 4, 3)),
         part(LEAD, (6, 5, 4), (6.8, 6.4), (6.8, 9.8), (5.0, 9.2), (4.4, 8.2), (5.0, 7.0))], string=PALE, nock=(6.4, 5.8), shot=STAR_SHOT)),
    ("Starhung Sling", sling(                               # a star in a knotted net
        [part(THREAD, (6, 5, 4), (-2.8, -0.8), (-2.8, 0.8), (-1.2, 2.6), (0.6, 2.8), (-0.6, 0.8), (-0.6, -0.8), (0.6, -2.8), (-1.2, -2.6))],
        [star(1.8, 0, 3.0, 1.4)], cord=(THREAD, 5, False), tail=[plumb(0.4, 0.4)])),
]

WEAPON = PLAIN + TEMPERED + CINDER + GALE + TIDE + MOSSY + GEO + STARHUNG
CLASSES = ("bow", "arbalest", "sling")
FIRST = 33                  # number of the first one in the weapon layer
