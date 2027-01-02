"""The Kilnwraith, Afterlit (docs/REMATCHES.md): the kiln of redraw/kilnwraith.py while it was still at work.
Its plates are glazed, both horns are whole, two flues stand on its back with fire in them, and it has the
glassblower's pipe. Cell 192x192, ground point (88, 191); facing right.

Poses are written on the old roomy sheet (`kilnwraith.at`); claws are put where they shall be (`grip`).
"""
from __future__ import annotations

import math

import artkit as K
from artkit import EMBER, INK
from redraw import kilnwraith as W
from redraw.cinder_kit import IRON

R = K.R
S, DX, DY = 192, 40, 96
CX, FLOOR = 88, 175
WHITE = K.hx("ffffff")
# Celadon over dark clay; the plates below it in deep oxblood glaze.
GLAZE = K.ramp("14242a", "1f4448", "2f6f68", "5a9f88", "9dcfa6", "dff0cc")
BLOOD = K.ramp("1c1024", "3c1a30", "652a3c", "8f4048", "c07260", "e8b892")
SWAP = dict(CLAY=GLAZE, SOOT=BLOOD, FAR_CLAY=W.far(GLAZE, 0.42), FAR_SOOT=W.far(BLOOD, 0.4),
            GAPS=tuple(c[0] for c in (IRON, BLOOD, GLAZE, W.CLOTH, W.FAR_IRON, W.far(BLOOD, 0.4), W.far(GLAZE, 0.42), W.FAR_CLOTH)))


def grip(x, y, bend=1, wrist=0.0, fore=1.0):
    """An arm whose wrist comes to (x, y) of the old sheet; bend: where the elbow goes."""
    def angles(sh):
        tx, ty = W.at((x, y))
        dx, dy = tx - sh[0], ty - sh[1]
        a, b = W.UPPER, W.FORE * fore
        d = min(max(math.hypot(dx, dy), abs(a - b) + 0.4), a + b - 0.1)
        k = math.degrees(math.acos((a * a + d * d - b * b) / (2 * a * d)))
        up = math.degrees(math.atan2(dx, dy)) + bend * k
        ex, ey = (sh[i] + W.down(up, a)[i] for i in (0, 1))
        return round(up, 3), round(math.degrees(math.atan2(tx - ex, ty - ey)), 3), wrist
    return angles


def flues(x, y, lean, f, draw=1.0, n=4):
    """Two chimneys on its back, the fire in them a beat behind everything else. (x, y): where they come out."""
    def back(r):
        bx, by = W.at((x, y))
        for dx, tall, wide, ph in ((-5, 37, 3.6, 0.0), (4, 46, 4.2, 0.45)):
            H = lambda pts: K.xform(pts, (bx + dx, by), lean)
            if draw > 0:                                # what comes out of it
                w = K.wave(f, n, ph, 2.2)
                top = H([(0, -tall - 1)])[0]
                h = (15 + K.wave(f, n, ph + 0.3, 3)) * draw
                back_ = -math.copysign(1, lean or 1) * 0.0 + lean * -0.12
                for k, tone in ((1.0, 2), (0.74, 3), (0.42, 4)):
                    pts = [top, (top[0] + w * 0.5 + back_, top[1] - h * 0.45 * k), (top[0] + back_ * 2 - w, top[1] - h * k)]
                    r.s.put(r.s.poly(W.taper(pts, (wide * 0.9 * k, wide * 1.05 * k, 0.2))), EMBER[tone])
            W.horn(r, H, [(0, 8), (0.6, -tall * 0.5), (0, -tall)], (wide + 1.2, wide + 0.4, wide), BLOOD, 2, (0.38, 0.72), None)
            r.plate(H([(-wide - 1.8, -tall - 1), (wide + 1.8, -tall - 1), (wide + 1, -tall + 3), (-wide - 1, -tall + 3)]), GLAZE, 3, 1.2)
            r.s.put(r.s.line(*H([(-wide, -tall - 1), (wide, -tall - 1)])), EMBER[4 if draw else 2])
    return back


def pipe(s, a, b, bulb=0.0, glow=3, stretch=1.0):
    """The blowpipe from its mouthpiece a to its tip b, and the glass on it."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    d = math.hypot(dx, dy) + 1e-6
    ux, uy = dx / d, dy / d
    rod = s.limb([a, b], 1.5, 1.9)
    s.put(R.dilate(rod) & ~rod, INK)
    s.put(rod, IRON[3])
    s.put(rod & ~R.shift(rod, 0, 1), IRON[5])
    s.put(rod & ~R.shift(rod, 0, -1), IRON[1])
    for t in (0.06, 0.5, 0.62):
        x, y = a[0] + dx * t, a[1] + dy * t
        m = s.poly([(x - uy * 3 - ux * 1.2, y + ux * 3 - uy * 1.2), (x + uy * 3 - ux * 1.2, y - ux * 3 - uy * 1.2),
                    (x + uy * 3 + ux * 1.2, y - ux * 3 + uy * 1.2), (x - uy * 3 + ux * 1.2, y + ux * 3 + uy * 1.2)])
        s.put(R.dilate(m) & ~m & ~rod, INK)
        s.put(m, IRON[4])
    if bulb:
        glass(s, b[0] + ux * bulb * 0.8 * stretch, b[1] + uy * bulb * 0.8 * stretch, bulb, glow, math.degrees(math.atan2(uy, ux)), stretch)


def glass(s, x, y, r_, glow=3, deg=0.0, stretch=1.0):
    """Molten glass: thick at the rim, seen through in the middle, a window of light on its shoulder."""
    e = lambda k, ox=0.0, oy=0.0: s.ell(x + ox, y + oy, r_ * k * stretch, r_ * k / (stretch ** 0.5), deg)
    whole = e(1.0)
    s.put(R.dilate(whole) & ~whole, EMBER[0])
    s.put(whole, EMBER[3])
    s.put(e(0.86), EMBER[4])
    if r_ > 5:
        s.put(e(0.66, 0.6, 0.8), EMBER[3 if glow < 4 else 4])
        s.put(e(0.42, 0.8, 1.2), EMBER[2] if glow < 4 else EMBER[3])
    arc = e(0.8) & ~e(0.8, r_ * 0.22, r_ * 0.24)
    s.put(arc, WHITE if glow > 2 else EMBER[5])


WRAITH = W.wraith
SHARDS = {k: [(pts, {id(W.SOOT): BLOOD, id(W.CLAY): GLAZE, id(W.FAR_SOOT): SWAP["FAR_SOOT"]}.get(id(ramp), ramp), base) for pts, ramp, base in v]
          for k, v in W.SHARDS.items()}


def body(f=0, carried=True, draw=None, lean=None, root=None, sling=None, before=None, **kw):
    """`kilnwraith.wraith` with what this one has on its back. f: the beat of the fire in the flues."""
    (x0, y0), (x1, y1) = kw["spine"][:2]
    tilt = math.degrees(math.atan2(x0 - x1, y1 - y0))
    over = kw.get("flip", 1) < 0
    eye = kw.get("eye", "idle")
    draw = {"hot": 1.25, "dim": 0.3, "out": 0}.get(eye, 0.9) if draw is None else draw
    lean = (16 if over else -13 + 0.34 * tilt) if lean is None else lean
    x, y = root or ((x1 - 2, y1) if over else (x0 - 13 + 3 * (tilt > 40), y0 - 1 + 0.06 * tilt))
    fl = flues(x, y, lean, f, draw)
    a, b = sling or (((x0 - 26, y0 + 50), (x0 + 24, y0 - 28)) if not over else ((x0 - 24, y0 - 40), (x0 + 16, y0 + 20)))

    def first(r):
        if before:
            before(r)
        fl(r)
        if carried:
            pipe(r.s, W.at(a), W.at(b))
            glass(r.s, *W.at(b), 2.6, 2)
    return WRAITH(before=first, **kw)


BEAT = [0]


def counted(**kw):
    """The old rows call this for each frame, one after the other."""
    f, BEAT[0] = BEAT[0], BEAT[0] + 1
    return body(f, **kw)


def room(fn):
    def run():
        BEAT[0] = 0
        with W.roomy(S, DX, DY, wraith=counted, SHARDS=SHARDS, **SWAP):
            return fn()
    return run


# --- new moves ------------------------------------------------------------------------------------------
def blow_at(f, spine, head, tip, bulb, arms, glow=3, stretch=1.0, heat=1.3, sway=(-4, 0), nod=(0, 0, 0), over=None, eye="hot", draw=None, size=1.0,
            level=3, split=0.6):
    """Blowing: both claws on the pipe, which lies from the stoking mouth `head` to `tip` (old sheet)."""
    def after(r, core):
        a, b = W.at(head), W.at(tip)
        near, far_ = arms
        deg = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
        at_ = lambda u: (a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u)
        for u, near_ in ((far_, False), (near, True)):  # talons behind the iron
            x, y = at_(u)
            W.claw(r, (x, y - 5), deg * 0.5, near_, 0.0)
        pipe(r.s, a, b, bulb, glow, stretch)
        for u, near_ in ((far_, False), (near, True)):  # and a thumb over it
            r.plate(K.xform([(-3.4, -5), (3.4, -5), (4, 0), (1.6, 3.4), (-1.6, 3.4), (-4, 0)], at_(u), deg), IRON if near_ else W.FAR_IRON, 3, 1.2)
        if over:
            over(r)
    a, b = head, tip
    at = lambda t, up=6.4: (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t - up)
    return body(f, carried=False, draw=draw, spine=spine, crown=W.crown_at(spine[0][0] - 11, spine[0][1] - 9, f, size=0.7 * size),
                tail=W.stand(spine[2][0] + 3, spine[2][1] + 1, f), sway=sway, heat=heat, level=level, split=split, mouth=4, eye=eye, nod=nod,
                near=grip(*at(arms[0]), bend=-1), far_=grip(*at(arms[1]), bend=1), claws=(0.1, 0.1), far_front=True, after=after)


@room
def blow_windup():
    """It draws breath (chest up and back, the flues flare), sets the pipe and leans into it; held: the glass as big
    as its head, trembling on the tip."""
    return [blow_at(0, ((40, 34), (43, 56), (46, 78)), (58, 42), (116, 24), 3.0, (0.3, 0.62), heat=1.2, sway=(-10, 0), nod=(-3, -4, -22), draw=1.6, eye="idle"),
            blow_at(1, ((48, 38), (43, 56), (46, 78)), (69, 55), (124, 61), 7.0, (0.28, 0.6), heat=1.5, sway=(-6, 0), nod=(3, 0, 4), draw=0.8),
            blow_at(2, ((52, 42), (43, 56), (45, 78)), (75, 62), (127, 74), 12.5, (0.28, 0.58), glow=4, heat=1.8, sway=(-8, 0), nod=(4, 2, 14), draw=0.45, level=4,
                    split=0.9)]


def puff(x, y, f):
    """The breath that is left at the tip: a ring that opens."""
    def draw(r):
        s = r.s
        cx, cy = W.at((x, y))
        for k in range(5):
            px, py = K.polar(cx, cy, 5 + 3 * f, k * 72 + 20 * f)
            s.put(s.rect(round(px), round(py), round(px) + 1 - (f > 1), round(py) + 1 - (f > 1)), EMBER[4 if f < 2 else 3])
    return draw


@room
def blow():
    def free(x, y, r_, st=1.0):
        return lambda r: glass(r.s, *W.at((x, y)), r_, 4, 0, st)

    def both(*fs):
        return lambda r: [g(r) for g in fs]
    lean = dict(heat=1.6, sway=(-9, 0), draw=1.3, level=4, split=0.9)
    return [  # the breath goes through it: everything forwards
        blow_at(0, ((56, 43), (44, 55), (44, 78)), (80, 62), (132, 71), 13.0, (0.28, 0.58), glow=4, stretch=1.16, nod=(6, 1, 12), **lean),
        # off it goes: the pipe jumps
        blow_at(1, ((54, 41), (44, 56), (44, 78)), (77, 58), (130, 55), 0, (0.28, 0.58), nod=(5, 0, 4), over=puff(136, 55, 0), **lean),
        blow_at(2, ((49, 38), (44, 56), (45, 78)), (70, 52), (123, 41), 2.5, (0.28, 0.58), nod=(3, -1, -6), over=puff(129, 41, 2), heat=1.3, sway=(-4, 0)),
        # a second, smaller one, aimed high
        blow_at(3, ((52, 40), (43, 56), (45, 78)), (74, 55), (126, 38), 8.0, (0.28, 0.58), nod=(4, 0, -4), glow=4, heat=1.6, draw=0.6),
        blow_at(0, ((55, 41), (44, 56), (44, 78)), (78, 55), (130, 34), 9.0, (0.28, 0.58), glow=4, stretch=1.3, nod=(5, 0, -4), **lean),
        blow_at(1, ((51, 39), (44, 56), (45, 78)), (73, 52), (124, 27), 0, (0.28, 0.58), nod=(4, -1, -8), over=puff(130, 27, 1), heat=1.2, sway=(-3, 0)),
        # out of breath: the pipe sinks, the fires are low
        blow_at(2, ((53, 47), (43, 62), (45, 82)), (74, 66), (112, 93), 0, (0.24, 0.6), nod=(3, 5, 22), heat=0.7, draw=0.35, eye="dim", level=2, size=0.5),
        blow_at(3, ((48, 38), (44, 57), (46, 78)), (66, 56), (110, 78), 0, (0.24, 0.6), nod=(1, 1, 8), heat=1.0, draw=0.7, eye="idle")]


def doors(r, x, y, k, f):
    """Where the claws met: hard rays and a ring of sparks. k: how far it has gone."""
    s = r.s
    cx, cy = W.at((x, y))
    if k == 0:
        W.rays(r, (cx, cy), [(a, 3, n, w) for a, n, w in ((-90, 30, 4), (90, 26, 4), (-38, 26, 3.4), (38, 24, 3.2), (-142, 20, 3), (142, 20, 3), (0, 20, 3))])
        s.put(s.ell(cx, cy, 6, 7), WHITE)
    for j in range(9):
        px, py = K.polar(cx, cy, 14 + 11 * k, j * 40 + 9 * f)
        s.put(s.rect(round(px), round(py), round(px) + (1 if k < 2 else 0), round(py) + 1), EMBER[5 if k == 0 else 4 if k == 1 else 3])


@room
def shut_windup():
    """The furnace doors swing open: claws out as far as they go, chest thrown up; held, its fire white."""
    wide = dict(mouth=4, eye="hot", far_front=True)
    return [body(0, spine=((45, 38), (46, 58), (47, 78)), crown=W.crown_at(34, 29, 0, size=0.7), tail=W.stand(50, 79, 0), sway=(-5, 0), split=0.5,
                 near=grip(28, 66, -1), far_=grip(68, 64, 1), claws=(0.3, 0.3), nod=(1, 2, 8), heat=1.2),
            body(1, spine=((42, 33), (48, 56), (46, 78)), crown=W.crown_at(31, 24, 1, size=0.9), tail=W.stand(50, 79, 1), sway=(-10, 0), split=0.9, level=4,
                 near=grip(-4, 46, 1, -20), far_=grip(100, 44, -1, 20), claws=(0.9, 0.9), nod=(-1, -4, -12), heat=1.6, sh_near=(-2, -2), sh_far=(2, -2), **wide),
            body(2, spine=((38, 31), (49, 55), (46, 78)), crown=W.crown_at(27, 22, 2, size=1.1), tail=W.stand(50, 79, 2, size=1.06), sway=(-13, 0), split=1.1,
                 level=5, near=grip(-12, 32, 1, -34), far_=grip(104, 30, -1, 34), claws=(1.15, 1.1), nod=(-2, -6, -22), heat=1.9, sh_near=(-4, -3),
                 sh_far=(3, -3), draw=1.7, **wide)]


@room
def shut():
    clap = (84, 58)
    joined = lambda x, y, d=7: dict(near=grip(x - d, y + 1, 1, 62), far_=grip(x + 1, y - 2, 1, 50), far_front=True)
    hot = dict(eye="hot", mouth=4)
    return [  # half way: nothing but speed
        body(0, spine=((47, 35), (45, 56), (45, 78)), crown=W.stream((40, 28), (4, 20), 0, 4, 3, 9, 5), tail=W.stand(48, 79, 0), sway=(-14, 0), split=0.9, level=5,
             near=grip(30, 74, -1, 20), far_=grip(98, 70, 1, 20), claws=(0.9, 0.9), nod=(2, -2, 2), heat=1.9, sh_near=(5, 0), **hot),
        # shut: the whole body behind it
        body(1, spine=((58, 42), (46, 55), (42, 79)), crown=W.stream((48, 36), (6, 34), 1, 4, 3, 10, 6), tail=W.stand(46, 80, 1, drift=-4), sway=(-16, 0), split=0.3,
             level=4, claws=(0.05, 0.05), nod=(4, 2, 16), heat=2, sh_near=(7, 2), squash=(1.2, 1.05), after=lambda r, c: doors(r, 90, 56, 0, 0), draw=1.9, **joined(*clap), **hot),
        body(2, spine=((57, 42), (46, 56), (43, 79)), crown=W.stream((47, 36), (12, 30), 2, 4, 3, 9, 6), tail=W.stand(46, 80, 2, drift=-2), sway=(-10, 0), split=0.2,
             level=4, claws=(0.05, 0.05), nod=(4, 1, 12), heat=1.8, sh_near=(7, 1), squash=(1.2, 1.05), after=lambda r, c: doors(r, 89, 56, 1, 1), draw=1.9, **joined(83, 58), **hot),
        # it holds them shut against the draught: shoulders down, head turned away
        body(3, spine=((54, 44), (45, 58), (44, 80)), crown=W.crown_at(42, 35, 3, size=0.8), tail=W.stand(47, 81, 3), sway=(-3, 0), split=0.15, level=3,
             claws=(0.05, 0.05), nod=(2, 4, 24), heat=1.5, sh_near=(6, 3), squash=(1.2, 1.05), after=lambda r, c: doors(r, 86, 59, 2, 2), draw=2.0, **joined(80, 61), **hot),
        body(0, spine=((53, 45), (45, 58), (44, 80)), crown=W.crown_at(41, 36, 0, size=0.7), tail=W.stand(47, 81, 0), sway=(-5, 0), split=0.15, level=3,
             claws=(0.05, 0.05), nod=(2, 5, 26), heat=1.4, sh_near=(6, 3), squash=(1.2, 1.05), draw=1.8, **joined(79, 62), **hot),
        body(1, spine=((53, 46), (45, 59), (44, 81)), crown=W.crown_at(41, 37, 1, size=0.7), tail=W.stand(47, 82, 1), sway=(-4, 0), split=0.15, level=3,
             claws=(0.05, 0.05), nod=(2, 6, 28), heat=1.3, sh_near=(6, 4), squash=(1.2, 1.05), draw=1.5, **joined(78, 64), **hot),
        # they come apart: spent
        body(2, spine=((50, 44), (44, 60), (45, 81)), crown=W.gutter(38, 40, 0), tail=W.stand(47, 82, 2, size=0.85), sway=(-4, -2), split=0.5, level=2, eye="dim", mouth=1,
             near=grip(34, 84, -1), far_=grip(72, 82, 1), claws=(0.5, 0.5), nod=(1, 6, 24), heat=0.7),
        body(3, spine=((47, 38), (45, 57), (47, 78)), crown=W.crown_at(36, 29, 3, size=0.6), tail=W.stand(50, 79, 3), sway=(-6, 0), split=0.6,
             near=grip(28, 74, -1), far_=grip(74, 72, 1), claws=(0.6, 0.6), nod=(0, 2, 8), heat=1.0)]


OLD = ("idle", "run", "crouch", "dash", "rise", "dive", "perch", "cast", "roar", "hurt", "death")
for _n in OLD:
    globals()[_n] = room(getattr(W, _n))


def sheet():
    new = dict(blow_windup=blow_windup, blow=blow, shut_windup=shut_windup, shut=shut)
    return {**{n: globals()[n]() for n in OLD}, **{n: fn() for n, fn in new.items()}}


# --- what it sends -------------------------------------------------------------------------------------
def bubble():
    """Glass that floats, 32x32: it wobbles as it goes, a skin of light with a dark heart; struck it falls to splinters."""
    fly, burst = [], []
    for f in range(6):
        s = K.Spr(32)
        w = K.wave(f, 6)
        rx, ry = 11.2 + 0.9 * w, 11.2 - 0.9 * w
        e = lambda k, ox=0.0, oy=0.0: s.ell(16 + ox, 16 + oy, rx * k, ry * k)
        s.put(e(1.16), EMBER[1])
        s.put(e(1.0), EMBER[3])
        s.put(e(0.84), EMBER[2])
        s.put(e(0.62, 1, 1.4), EMBER[1])
        s.put(e(0.3, 2 + w, 3), EMBER[3])
        arc = e(0.86) & ~e(0.86, 2.6, 2.8)
        s.put(arc, EMBER[5])
        s.put(arc & s.rect(0, 0, 15, 13), WHITE)
        s.put(e(0.92) & ~e(0.92, -1.6, -1.8), EMBER[4])
        fly.append(s)
    for f in range(4):
        s = K.Spr(32)
        if f == 0:
            s.put(s.ell(16, 16, 12.5, 12.5), EMBER[4])
            s.put(s.ell(16, 16, 9.4, 9.4), WHITE)
        for k in range(9):
            d = k * 40 + 8
            a, n, w = ((8, 7, 2.6), (9.5, 5.4, 2.2), (11.0, 2.6, 1.7), (12.6, 2.0, 1.1))[f]
            P = lambda u, v: K.xform([(u, v + f * f * 0.5)], (16, 16), d)[0]
            s.put(s.poly([P(a, -w), P(a + n, 0), P(a, w), P(a - 1.5, 0)]), EMBER[(5, 4, 4, 3)[f] - (k % 3 == 0)])
        burst.append(s)
    return {"fly": fly, "burst": burst}


def door():
    """A door of fire running along the floor, 32x48, ground on the bottom row; it leans the way it runs and the danger
    is as wide as its foot (16) and as high as its shoulder (26)."""
    roll = []
    for f in range(6):
        s = K.Spr(32, 48)
        a, b = K.wave(f, 6), K.wave(f, 6, 0.33)
        tongues = (((10, 48), (11 + a, 36), (4 + b, 24 - 2 * a), 6.5), ((16, 48), (18 + b, 30), (13 - a, 13 + 3 * b), 7.5),
                   ((22, 48), (24 + a, 36), (23 - b, 22 + 2 * a), 6.0))
        for k, tone in ((1.0, 2), (0.78, 3), (0.5, 4), (0.24, 5)):
            m = R.empty(32, 48)
            for p0, p1, p2, r_ in tongues:
                q = (p1[0] + (p2[0] - p1[0]) * k, p1[1] + (p2[1] - p1[1]) * k)
                m |= s.poly(W.taper([p0, p1, q], (r_ * k, r_ * k * 0.9, 0.3)))
            if tone == 2:
                s.put(R.dilate(m) & ~m, EMBER[0])
            s.put(m, EMBER[tone])
        s.put(s.rect(5 + f % 3 * 2, 46, 27 - f % 2 * 2, 47), EMBER[4])
        for x, y, n in ((4, 30, 0), (27, 14, 2), (9, 8, 4)):                                     # sparks it throws up behind it
            j = (f + n) % 6
            s.put(s.rect(max(1, x - j), y - 2 * j + 6, max(1, x - j) + (j < 3), y - 2 * j + 6 + (j < 3)), EMBER[4 if j < 3 else 3])
        roll.append(s)
    return {"roll": roll}


ENEMIES = {"kilnwraith_afterlit": sheet}
ENEMY_GLOW = {"kilnwraith_afterlit": W.glow}
ENEMY_FX = {"afterlit_bubble": bubble, "afterlit_door": door}
