"""The rare foes of the Galewell (44x40, anchor (22, 39)): the Windhopper (bent grass under a sail of rose
cloth), the Prayerleaf (a prayer strip that hides on its post) and the Loftling (a fledgling with a horn too
big for it). Each carries one bright point: a brass bead, a gold knot, a horn's mouthpiece.
Ramps, painter and glow are in redraw/mini_gale_kit.py.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .foe_kit import apart, mirrored, mix, roomy
from .mini_gale_kit import (A_C, A_M, A_W, BONE, BRASS, GRASS, INK, PAPER, ROSE, STORM, WIND, WOOD, G, broken, by_name,
                            glow_overlay, local, pol)


AX = 22                                     # the feet, in the cell


def cell():
    return roomy(G, 44, 40, 6, 8)


def breath(i, n):
    return 0.5 - 0.5 * K.cos(2 * math.pi * i / n)


def wave(i, n, d=0.0):
    return K.sin(2 * math.pi * i / n + d)


# --- Windhopper (box 16x18) ----------------------------------------------------------------------
def hopper(o=(15, 22), deg=-16.0, foot=(4, 30), knee=(7, 14), fore=((20, 30), (17, 30)), sail=1.0, sway=0.0, mast=-6.0, feel=0.0, eye="open", ml=15.0, extra=None, tag="windhopper"):
    """o: middle of the body; foot, knee: the long hind leg; sail: how full it stands (0 = furled);
    mast: its lean in degrees; feel: how far the feelers are laid back."""
    p = cell()
    q = local(o, deg)
    if extra:
        extra(p, 0)
    # far hind leg, front legs
    p.path([q((-3, 1))[0], (knee[0] + 3, knee[1] + 1), (foot[0] + 3.4, foot[1])], 1.0, 0.6, {**GRASS, 3: GRASS[2], 4: GRASS[2], 5: GRASS[3]})
    for i, e in enumerate(fore):
        p.path([q((4, 1.6))[0], (e[0] + 1, (q((4, 2))[0][1] + e[1]) / 2 - 1), e], 0.6, 0.5, {**GRASS, 4: GRASS[3 if i else 4], 5: GRASS[4 if i else 5]})
    # the sail on its grass mast
    b = q((-0.6, -2))[0]
    top = pol(b, -90 + mast, ml + 0.5)
    if sail > 0.05:
        w = 11.0 * sail
        m = p.blob([pol(b, -90 + mast, ml), (top[0] - w * 0.45, top[1] + 3.4 + sway), (b[0] - w + sway * 0.4, b[1] - 7.4 + sway), (b[0] - w * 0.86, b[1] - 3.4 + sway * 0.6), (b[0] - w * 0.3, b[1] - 2.0), pol(b, -90 + mast, 2)])
        p.cloth(m, ROSE, 0.06, radius=3)
        for t in (0.36, 0.66):
            a = pol(b, -90 + mast, ml * t)
            p.put(p.line(a, (b[0] - w * 0.86, b[1] - 4 - 5 * t + sway)) & R.erode(m), ROSE[3])
    else:
        m = p.cap(pol(b, -90 + mast, 3), pol(b, -90 + mast, 13), 1.5)
        p.flat(m, ROSE, 4)
        p.put(m & ~R.shift(m, 1, 0), ROSE[3])
    m = p.cap(b, top, 0.55)
    p.flat(m, WOOD, 6)
    # body: a bundle of bent grass, bound with cloth
    m = p.blob(q((-8.6, 1.0), (-5, -2.8), (1, -3.6), (6, -2.4), (7, 0.6), (3, 3.0), (-3, 3.0)))
    p.form(m, GRASS, 0.06, cuts=(0.24, 0.45, 0.72, 0.96))
    a = q((-7, 0.8), (-1.8, 0.2))
    p.put(p.line(a[0], a[1]) & R.erode(m), GRASS[3])
    a = q((1.6, -4), (1.2, 4))
    p.put((p.line(a[0], a[1]) | R.shift(p.line(a[0], a[1]), 1, 0)) & m, ROSE[5])
    # near hind leg: a bent stalk with a thick thigh
    hip = q((-2.6, 0.6))[0]
    p.path([hip, knee], 2.2, 0.9, GRASS)
    p.path([knee, foot], 0.7, 0.5, GRASS)
    m = p.rect(int(foot[0]) - 1, int(foot[1]) - 0, int(foot[0]) + 2, int(foot[1]))
    p.flat(m & p.rect(-6, -8, 37, 30), GRASS, 5)
    # head, feelers, and the bead it stole for an eye
    h = q((8.4, -2.8))[0]
    for i, (d, l) in enumerate(((-78 - feel, 9), (-54 - feel, 8))):
        e1 = pol(h, d, l * 0.6)
        e2 = pol(e1, d + 50 - feel * 0.4, l * 0.6)
        ln = p.line(h, e1) | p.line(e1, e2)
        p.under(R.dilate(ln) & ~ln & p.rect(-5, -7, 36, 30), INK)
        p.put(ln, GRASS[5 if i else 4])
    m = p.blob([(h[0] - 3, h[1] - 1.8), (h[0] + 0.6, h[1] - 3.4), (h[0] + 3.4, h[1] - 1), (h[0] + 2.8, h[1] + 2.8), (h[0] - 1.6, h[1] + 2.6)])
    p.form(m, GRASS, 0.34)
    x, y = math.floor(h[0]), math.floor(h[1])
    if eye == "x":
        p.put(p.rect(x, y - 1, x + 1, y), INK)
    else:
        p.put(p.rect(x - 1, y - 1, x + 1, y + 1) | p.rect(x, y - 2, x + 1, y - 2), INK)
        r = 2 if eye == "wide" else 1
        p.put(p.rect(x, y - 1, x + 1, y - 1 + 1), A_C)
        p.put(p.px(x + 1, y - 1), A_W)
        if r == 2:
            p.put(p.rect(x - 1, y - 2, x + 2, y + 1), A_M)
            p.put(p.rect(x, y - 1, x + 1, y), A_W)
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def hopper_frames():
    """How it moves: the legs are the grasshopper's and the sail is the wind's, and the two of them don't ask each other.
    The legs throw it up; what becomes of it then the sail decides."""
    base = dict(o=(15, 22), deg=-16.0, foot=(4, 30), knee=(7, 14), fore=((20, 30), (17, 30)), sail=1.0, sway=0.0, mast=-6.0, feel=0.0, ml=15.0)

    def B(a=None, b=None, t=0.0, **k):
        a, b = {**base, **(a or {})}, {**base, **(b if b is not None else a or {})}
        return hopper(**{**{n: mix(a[n], b[n], t) for n in base}, **k})
    idle = [B(o=(14.4, 22 + breath(i, 8)), sway=1.4 * wave(i, 8, -0.8), mast=-6 + 3 * wave(i, 8), feel=8 * wave(i, 8, -1.4), sail=1 - 0.05 * wave(i, 8, -0.4)) for i in range(8)]
    # Is there no wind? It puts up a feeler. There is none. It fans some up for itself.
    look = [B(feel=-16), B(feel=-34, deg=-24, sail=0.8), B(feel=-40, deg=-26, sail=0.7, sway=1.6), B(feel=-34, deg=-24, sail=0.7, sway=1.8), B(feel=10, mast=-26, sail=0.9, sway=-2), B(feel=24, mast=16, sail=1.15, sway=2.4), B(feel=0, mast=-26, sail=0.9, sway=-2.4), B(feel=22, mast=14, sail=1.15, sway=2), B(feel=8, mast=-10, sail=1.0, sway=-1)]
    walk = []
    for i in range(8):                                                     # stilts: each leg set down as if the floor were hot
        a = 2 * math.pi * i / 8
        up = lambda d: max(0.0, K.sin(a + d)) * 3.4  # noqa: E731, B023
        walk.append(B(o=(15 + 0.5 * K.cos(a), 22 - 0.8 * abs(K.sin(a))), deg=-15 + 3 * K.sin(a), foot=(4.4 + 2.2 * K.cos(a), 30 - up(0)), knee=(7 + K.cos(a), 14 - up(0) * 0.5), fore=((20 + 2.4 * K.cos(a + 2.1), 30 - up(2.1)), (17 + 2.4 * K.cos(a + 4.2), 30 - up(4.2))), mast=-8 + 4 * K.sin(a - 0.9), sway=1.2 * K.sin(a - 1.5), feel=8 + 6 * K.sin(a - 0.6)))
    keys = (dict(o=(14, 25), deg=-8, knee=(5, 19), foot=(5, 30), sail=0.6, mast=-14), dict(o=(17, 19), deg=-38, knee=(9, 24), foot=(6, 30), fore=((25, 22), (22, 24)), sail=0.8, mast=-20, sway=2, feel=20), dict(o=(18, 15), deg=-24, knee=(9, 18), foot=(3, 23), fore=((26, 17), (24, 20)), ml=13, sail=1.0, mast=-6, sway=1, feel=30),
            dict(o=(18, 14), deg=0, knee=(10, 10), foot=(6, 21), fore=((24, 19), (21, 19)), ml=13, sail=1.15, mast=0, sway=-2, feel=10), dict(o=(17, 17), deg=14, knee=(9, 11), foot=(10, 23), fore=((24, 25), (21, 25)), ml=14, sail=1.15, mast=4, sway=-3), dict(o=(15, 24), deg=4, knee=(6, 17), foot=(4, 30), fore=((22, 30), (18, 30)), sail=0.9, mast=6, sway=1, feel=-10))

    def leap(u, **k):
        u = (u % 1) * 6
        return B(keys[int(u) % 6], keys[(int(u) + 1) % 6], u - int(u), **k)
    run = [leap(i / 8) for i in range(8)]
    turn = [mirrored(B(o=(15, 23), deg=-26, knee=(8, 16), foot=(8, 30), fore=((20, 29), (18, 30)), sail=0.6, mast=8, sway=-1), AX), mirrored(B(o=(16, 22), deg=-50, knee=(11, 17), foot=(12, 30), fore=((19, 26), (18, 28)), sail=0.25, mast=16), AX), B(o=(16, 22), deg=-50, knee=(11, 17), foot=(12, 30), fore=((19, 26), (18, 28)), sail=0.35, mast=-22), B(o=(15, 23), deg=-22, knee=(7, 16), foot=(6, 30), sail=1.1, mast=-16, sway=2)]

    def flutter(p, z):
        if z == 0:
            for a, b in (((1, 2), (4, 5)), ((-2, 11), (2, 11)), ((26, 0), (28, -3))):
                p.put(p.line(a, b), WIND)
    startle = [B(o=(15, 26), deg=0, knee=(6, 20), sail=0.0, eye="wide", feel=-20, mast=-4), B(o=(15, 19), deg=-24, knee=(6, 12), sail=1.2, sway=-1, eye="wide", feel=34, mast=3, extra=flutter), B(o=(15, 20), deg=-28, knee=(6, 13), sail=1.1, sway=1.6, eye="wide", feel=20, mast=-3), B(o=(14, 24), deg=-20, knee=(5, 17), sail=0.9, sway=2, eye="wide", feel=4, mast=-12)]
    hop = [B(keys[1], eye="wide"), B(keys[2], sail=1.1), B(keys[3], sway=-3), B(keys[4], sail=1.25, sway=-4, mast=2)]
    # The sail has come down over it. It lies under there and pants, and it goes up and down like a tent.
    tent = lambda b, **k: B(**{"o": (15, 26.4 - 0.8 * b), "deg": -4 - 4 * b, "knee": (4, 22), "foot": (1, 30), "fore": ((24, 30), (21, 30)), "sail": 0.92 + 0.1 * b, "mast": -50 + 7 * b, "sway": 2.6 - 2.2 * b, "ml": 13, "feel": -30 + 8 * b, "eye": "x", **k})  # noqa: E731
    spent = [tent(-0.4, mast=-58), tent(1), tent(0), tent(1), tent(0), tent(1), tent(0.5, mast=-36, eye="open", feel=-10), B(o=(14.6, 23.6), deg=-14, knee=(6, 17), mast=-16, sway=1.6, eye="wide")]
    spent_hit = [tent(1, o=(13.4, 24), deg=-26, mast=-20, sway=-2, feel=40), tent(0.5, o=(14, 25.4), deg=-14, mast=-38, feel=10)]
    # And then there is a wind, and it was only waiting for that.
    gone = [B(o=(15, 19), deg=-34, knee=(9, 24), foot=(6, 30), fore=((23, 22), (20, 24)), sail=1.2, mast=6, sway=-3, eye="wide", extra=flutter), B(o=(17, 11), deg=-20, knee=(9, 15), foot=(6, 22), fore=((24, 15), (21, 17)), sail=1.3, mast=10, sway=-4, ml=13, extra=flutter), B(o=(21, 3), deg=-10, knee=(14, 9), foot=(12, 16), fore=((27, 8), (24, 10)), sail=1.3, mast=12, sway=-4, ml=12)]
    for k in range(2):
        p = cell()
        for a, b in ((((8, 20), (14, 14)), ((15, 13), (19, 8)), ((5, 12), (9, 8)), ((21, 4), (24, 0))), (((17, 7), (20, 3)), ((22, -1), (24, -4))))[k]:
            p.put(p.line(a, b), WIND)
        p.put(p.line((12, 23 + 3 * k), (14, 22 + 3 * k)), GRASS[5])
        gone.append(p.done(False, "windhopper.gone"))
    flinch = [B(o=(13.6, 21), deg=-44, knee=(5, 17), foot=(8, 30), fore=((22, 21), (20, 25)), sail=0.7, mast=18, sway=-2, eye="x", feel=50), B(o=(14, 22), deg=-26, knee=(5, 16), sail=0.85, mast=4, sway=1.6, eye="x", feel=26), B(o=(14.6, 23), deg=-12, knee=(6.4, 16), mast=-12, sway=1, feel=-6)]
    d2 = B(o=(16, 25), deg=20, knee=(7, 19), foot=(7, 30), fore=((25, 30), (22, 30)), sail=0.8, mast=24, sway=3, eye="x", feel=-20)
    seeds = ((8, 27, -3, -50, 0), (17, 26, 0, 16, 0), (24, 27, 3, 40, 0), (7, 20, -4, -70, 0), (20, 16, 7, 66, 0))
    bare = B(o=(16, 25.6), deg=18, knee=(7, 20), foot=(7, 30), fore=((25, 30), (22, 30)), sail=0.0, mast=24, eye="x", feel=-20)

    def cloth(p, k):
        """The sail takes its time, and is laid over the rest of it."""
        c = ((16, 7), (20, 11), (14, 17), (17, 23.6), (17, 26), (17, 26))[k]
        w, h, a = ((6, 4, -30), (7, 3.4, 24), (7.6, 3.4, -18), (9, 2.6, 6), (10, 2.4, 0), (10, 2.4, 0))[k]
        q = local(c, a)
        m = p.blob(q((-w, 1), (-w * 0.5, -h), (w * 0.3, -h * 0.8), (w, 0), (w * 0.5, h), (-w * 0.4, h * 0.8))) & p.rect(-6, -8, 37, 30)
        p.cloth(m, ROSE, 0.06, radius=3)
        p.put(p.line(*q((-w * 0.7, 0.4), (w * 0.6, 0.2))) & R.erode(m), ROSE[3])
    death = [B(o=(13, 19), deg=-52, knee=(5, 15), foot=(9, 29), fore=((21, 17), (19, 20)), sail=0.9, mast=26, sway=-3, eye="x", feel=60), B(o=(14, 22), deg=-20, knee=(5, 16), sail=0.9, mast=20, sway=3, eye="x"), d2, *apart(broken, bare, seeds, 30, extra=cloth, tag="windhopper.death", steps=(0.4, 0.7, 0.95, 1.0, 1.0, 1.0))]
    return dict(idle=idle, idle_look=look, walk=walk, run=run, turn=turn, startle=startle, hop=hop, spent=spent, spent_hit=spent_hit, gone=gone, flinch=flinch, death=death)


# --- Prayerleaf (box 14x22) ----------------------------------------------------------------------
def _post(p, x, y0=6, y1=30, lean=0.0):
    a, b = (x + lean, y0), (x, y1)
    m = p.cap(a, b, 1.2) & p.rect(-6, -8, 37, 30)
    p.ring(m, INK)
    p.put(m, WOOD[4])
    p.put(m & ~R.shift(m, -1, 0), WOOD[5])
    p.put(m & ~R.shift(m, 1, 0), WOOD[3])


def leaf_hidden(w=0.0, tell=0, loose=0.0):
    """A strip tied to a post like any other in the well, but it hangs up-wind, and it blinks."""
    p = cell()
    _post(p, 13, 9, 30, 1.4)
    m = p.blob(((9, 31), (10.4, 28.4), (14, 27.6), (17.4, 29), (18.4, 31))) & p.rect(-6, -8, 37, 30)      # its stone foot
    p.form(m, {1: GRASS[1], 2: BONE[2], 3: BONE[2], 4: BONE[3], 5: BONE[3], 6: BONE[4]}, 0.0, radius=2)
    pts = p.strip((15, 12), 4.2, (26 + 4 * w - 30 * loose, 62 - 40 * loose, 50 + 8 * w - 34 * loose, 74 - 50 * loose), 2.6, 2.4, {**ROSE, 3: ROSE[2], 4: ROSE[3], 5: ROSE[4]}, fork=2.4)
    p.flat(p.cap((12.4, 12), (16, 12.6), 1.2), ROSE, 4)
    p.put(p.px(15, 12) | p.px(16, 12), BRASS[6])                      # the knot: the one bright thing
    if tell:                                                          # the tell: two ink dots between the folds
        x, y = pts[1]
        u = (0, 0, -1, 1)[tell]
        p.put(p.px(x + u, y + 1) | p.px(x + 3 + u, y + 2), INK)
    return p.done(True, "prayerleaf.hidden")


def leaf(o=(16, 30), h=22.0, lean=0.0, bow=0.0, arms=(150, 20), step=0.0, eye="open", mouth="dot", post=True, unroll=1.0, fold=1.0, plean=-4.0, extra=None, tag="prayerleaf"):
    """o: between its two pointed feet; h: standing height; bow: sideways bend of the strip in its middle;
    arms: directions of the tags; step: which corner is lifted; fold: depth of the zigzag creases."""
    p = cell()
    if extra:
        extra(p, 0)
    if post:                                             # it carries its post off on its back
        _post(p, o[0] - 4.6, o[1] - h - 0.5, o[1] - 3, plean)
    W = 5.4
    at = lambda v: (o[0] + lean * v + bow * K.sin(math.pi * v), o[1] - h * v)
    # far tag
    for i, a in ((1, arms[1]),):
        s = at(0.52)
        e = pol((s[0] + 4, s[1]), a, 4)
        p.under(p.line((s[0] + 3, s[1]), e), ROSE[4])
        p.slip(e[0], e[1], a * 0.6 + 34, 5, 1.7, PAPER, mark=False, t=4)
    # two pointed feet: the strip's cut end
    vs = (0.16, 0.36, 0.58, 1.0)
    dx = (0.0, 1.1 * fold, -1.0 * fold, 0.6 * fold)
    c = [(at(v)[0] + d, at(v)[1]) for v, d in zip(vs, dx)]
    lift = (max(0, step) * 3, max(0, -step) * 3)
    m = p.poly(((c[0][0] - W, c[0][1]), (c[0][0] + W, c[0][1]), (o[0] + 4.0, o[1] + 0.9 - lift[0]), (o[0] + 0.4, o[1] - 3.4), (o[0] - 3.6, o[1] + 0.9 - lift[1])))
    p.flat(m & p.rect(-6, -8, 37, 30), ROSE, 4)
    # three folds, light and shade by turns
    for i in range(3):
        a, b = c[i], c[i + 1]
        m = p.poly(((a[0] - W, a[1]), (a[0] + W, a[1] - 0.6), (b[0] + W, b[1] - 0.6), (b[0] - W, b[1])))
        t = (3, 5, 5)[i] if i != 1 else 4
        p.flat(m, PAPER, t)
        p.put(m & ~R.shift(m, 1, 0), PAPER[max(2, t - 1)])
        if i < 2:
            p.put(m & ~R.shift(m, -1, 0), ROSE[4])
    # red ink down the body
    a = c[1]
    p.put(p.line((a[0] - 1, a[1] - 3), (a[0] + 2, a[1] - 3)) | p.line((a[0] - 2, a[1] - 1), (a[0] + 1, a[1] - 1)) | p.line((a[0], a[1] + 2), (a[0] + 2, a[1] + 2)), ROSE[3])
    # rose cloth folded over the top, and the gold knot
    b = c[3]
    m = p.poly(((b[0] - W, b[1] + 1.4), (b[0] - W * 0.5, b[1] - 1.6), (b[0] + W * 0.5, b[1] - 1.8), (b[0] + W, b[1] + 0.8)))
    p.flat(m, ROSE, 4)
    p.put(m & ~R.shift(m, 0, 1), ROSE[5])
    k = (math.floor(b[0] - 1), math.floor(b[1] - 1.4))
    p.ring(p.rect(k[0], k[1], k[0] + 1, k[1] + 1), ROSE[1])
    p.put(p.rect(k[0], k[1], k[0] + 1, k[1] + 1), A_C)
    p.put(p.px(k[0] + 1, k[1]), A_W)
    # the face, three strokes of a brush
    x, y = math.floor((c[2][0] + b[0]) / 2), math.floor((c[2][1] + b[1]) / 2 + 0.6)
    for u in (-2, 3):
        if eye == "x":
            p.put(p.line((x + u - 1, y - 1), (x + u, y)) | p.line((x + u - 1, y + 1), (x + u - 1, y + 1)), INK)
        elif eye == "shut":
            p.put(p.rect(x + u - 1, y, x + u, y), INK)
        else:
            p.put(p.rect(x + u, y - 1, x + u, y + (1 if eye == "wide" else 0)), INK)
    if mouth == "o":
        p.put(p.rect(x, y + 2, x + 1, y + 3), INK)
    else:
        p.put(p.rect(x, y + 2, x + 1, y + 2), INK)
    for u in (-4, 5):
        p.put(p.px(x + u, y + 1), ROSE[5])
    # near tag
    s = at(0.50)
    e = pol((s[0] - 4, s[1]), arms[0], 4)
    p.put(p.line((s[0] - 4, s[1]), e), ROSE[4])
    p.slip(e[0], e[1], arms[0] * 0.6 + 36, 5.4, 1.8, PAPER, mark=False)
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def leaf_frames():
    """How it moves: paper. It has no weight and no bones, so it can't do anything by halves: folded, or up; and it takes
    fright at its own rustling."""
    B = leaf
    hidden = [leaf_hidden(0.5 + 0.5 * wave(i, 8), tell=1 if i in (4, 5) else 0) for i in range(8)]
    hidden_look = [leaf_hidden(0.5), leaf_hidden(0.2, 1), leaf_hidden(0, 2), leaf_hidden(0, 2), leaf_hidden(0, 3), leaf_hidden(0, 3), leaf_hidden(0.4, 1), leaf_hidden(1.4), leaf_hidden(0.8)]
    idle = [B(h=21.6 + 0.7 * breath(i, 8), bow=1.0 * wave(i, 8), arms=(140 + 13 * wave(i, 8, -0.7), 30 - 13 * wave(i, 8, -1.2)), eye="shut" if i == 6 else "open", lean=(0, 0, -1, -1, 0, 1, 1, 0)[i]) for i in range(8)]

    def pop(d):
        def ex(p, z):
            if z == 0:
                for a in (-150, -112, -68, -30):
                    p.put(p.line(pol((16, 16), a, d), pol((16, 16), a, d + 2)) & p.rect(-4, -6, 36, 30), A_M)
        return ex
    # opening: the strip turns its pale side out, shoots up straight, shows its face
    p0 = leaf_hidden(1.0)
    x = p0.rgba.copy()
    a0 = cell()
    a0.rgba = x
    m = a0.poly(((16, 11), (24, 12.4), (24.6, 25), (16.4, 24)))
    a0.flat(m, PAPER, 5)
    a0.put(m & ~R.shift(m, 1, 0), PAPER[4])
    a0.put(m & ~R.shift(m, 0, 1), ROSE[4])
    a0.put(a0.rect(19, 16, 19, 17) | a0.rect(23, 16, 23, 17), INK)
    a0.put(a0.px(15, 11) | a0.px(16, 11) | a0.px(15, 12) | a0.px(16, 12), A_C)
    peek = [a0.done(True, "prayerleaf.peek"), B(h=16, fold=1.9, arms=(200, -20), eye="shut"), B(h=24.8, fold=0.2, arms=(214, -34), eye="wide", mouth="o", extra=pop(14)), B(h=20.4, fold=1.4, arms=(190, -10), eye="wide", mouth="o", extra=pop(17))]
    # Folded up small, tighter, tighter; and then the whole length of it, flat of the page first.
    act = [B(h=19, fold=1.6, arms=(170, 10), eye="wide", mouth="o"), B(h=16.6, fold=2.0, arms=(190, -10), eye="shut"), B(h=14, fold=2.5, lean=-1, arms=(200, -20), eye="shut"), B(h=12.6, fold=2.8, lean=-2.4, arms=(210, -30), eye="wide"), B(o=(15, 30), h=11.6, fold=3.1, lean=-4, bow=-1, arms=(220, -40), eye="wide"), B(o=(14, 30), h=10.6, fold=3.4, lean=-6, bow=-1.6, arms=(228, -48), eye="wide", mouth="o")]
    slap = lambda a, b: lambda p, z: [p.put(p.line(u, v), WIND) for u, v in (((20 + a, 2 + a), (25 + a, 6 + a)), ((14 + a, -2 + a), (20 + a, -1 + a)), ((27 + b, 11 + b), (29 + b, 15 + b)))] if z == 0 else None  # noqa: E731
    bite = [B(o=(17, 30), h=24.6, fold=0.0, lean=9, bow=-3, arms=(160, -10), eye="wide", mouth="o", extra=slap(0, 0)), B(o=(18, 30), h=18, fold=0.2, lean=15, bow=3.4, arms=(120, -40), eye="shut", mouth="o", extra=slap(4, 3)), B(o=(17, 30), h=19, fold=0.8, lean=8, bow=3, arms=(130, 50), eye="shut"), B(h=20, fold=1.2, lean=2, bow=-2, arms=(170, 10), eye="shut")]
    # It can't get itself smooth again.
    crease = lambda i, **k: B(**{"h": 18 + 1.2 * (i % 2), "fold": 2.2 - 0.5 * (i % 2), "bow": (2.6, -2.2)[i % 2], "lean": (2, -2)[i % 2], "arms": (120 + 50 * (i % 2), 60 - 50 * (i % 2)), "eye": "shut", "mouth": "o", **k})  # noqa: E731
    spent = [B(h=16, fold=2.6, lean=4, bow=3, arms=(110, 70), eye="x", mouth="o"), crease(0), crease(1), crease(0), crease(1), crease(0), B(h=23.6, fold=0.3, arms=(150, 20), eye="shut"), B(h=21, fold=1.1, arms=(140, 30), eye="open"), B(h=20.6, lean=-1.5, arms=(140, 30)), B(h=19, fold=1.4, lean=1, arms=(150, 20))]
    hit = [B(h=20, lean=-7, bow=-3.2, arms=(206, -34), eye="x", mouth="o", plean=0), B(h=20.6, lean=-3, bow=2.2, arms=(150, 30), eye="x", mouth="o", plean=-3), B(h=21.2, lean=1, bow=-0.8, arms=(150, 10), eye="shut")]
    closing = [B(h=14, fold=2.6, arms=(190, -10), eye="shut"), leaf_hidden(0, loose=0.7), leaf_hidden(1.6)]

    def flat(k, page=None):
        """Folded shut on the floor over its broken post."""
        p = cell()
        p.flat(p.cap((4, 29.4), (15, 26.4), 1.2), WOOD, 4)
        p.flat(p.cap((20, 29.4), (28, 29.4), 1.2), WOOD, 5)
        for i, (x0, x1, y, t) in enumerate(((6, 24, 29.6, 3), (8, 25, 27.0 + k, 4), (7, 23, 24.4 + 2 * k, 5))):
            m = p.poly(((x0, y - 2.4), (x1, y - 3.0), (x1 + 1, y + 0.4), (x0 + 0.6, y + 1))) & p.rect(-6, -8, 37, 30)
            p.flat(m, PAPER, t)
        y = int(24.4 + 2 * k) - 1
        p.put(p.rect(11, y, 12, y) | p.rect(17, y, 18, y), INK)
        m = p.poly(((22, y - 1), (27, y), (28, y + 5), (23, y + 3)))
        p.flat(m, ROSE, 4)
        p.put(p.rect(24, y + 1, 25, y + 2), BRASS[5])
        if page:                                                 # the wind has read it, and turns over
            (x, y), a, w = page
            q = local((x, y), a)
            m = p.blob(q((-w, 0.4), (-w * 0.4, -2.2), (w * 0.4, -1.0), (w, -2.6), (w * 0.9, 1.0), (w * 0.3, 2.4), (-w * 0.5, 1.4)))
            p.flat(m, PAPER, 5)
            p.put(m & ~R.shift(m, 0, -1), PAPER[4])
            p.put(p.line(*q((-w * 0.4, 0), (w * 0.3, 0.6))) & R.erode(m), ROSE[3])
        return p.done(True, "prayerleaf.flat")
    death = [B(h=20, lean=-8, bow=-3.4, arms=(214, -44), eye="x", mouth="o", plean=2), B(h=17, lean=5, bow=3.4, fold=2.2, arms=(120, 60), eye="x", mouth="o", plean=-9), B(h=11, lean=7, bow=5, fold=2.6, arms=(100, 80), eye="x", post=False), flat(0), flat(1), flat(1, ((18, 19), -14, 7)), flat(1, ((24, 11), -40, 6.4)), flat(1, ((30, 2), -64, 5.4)), flat(1)]
    return dict(hidden=hidden, hidden_look=hidden_look, peek=peek, idle=idle, act=act, bite=bite, spent=spent, spent_hit=hit[:2], shut=closing, flinch=hit, death=death)


# --- Loftling (box 16x18) ------------------------------------------------------------------------
def loft(o=(13, 21.6), r=(8.4, 8.0), deg=0.0, horn=0.0, hs=0.86, feet=((10, 30), (16, 30)), wing=0.0, eye="open", puff=0.0, tuft=0.0, note=None, at=None, extra=None, tag="loftling"):
    """o, r: the ball of down; horn: how far the horn is lifted, in degrees; wing: lift of the one stubby
    wing; puff: cheeks full of air; at: where the horn's mouthpiece is (default: at the beak)."""
    p = cell()
    x, y = o
    q = local(o, deg)
    if extra:
        extra(p, 0)
    for fx, fy in feet:
        m = p.rect(int(fx) - 1, int(fy), int(fx) + 2, int(fy)) | p.rect(int(fx), int(fy) - 3, int(fx), int(fy))
        p.flat(m & p.rect(-6, -8, 37, 30), BRASS, 5)
    # down: a round body with ragged tufts at the crown and the tail
    m = p.ell(*q((0, 0))[0], r[0], r[1], math.radians(deg))
    for a, l, w in ((-118 + tuft, 4.6, 2.6), (-96 + tuft, 5.6, 2.2), (-74 + tuft, 4.4, 2.2), (172, 3.8, 2.8), (196, 3.2, 2.6), (150, 3.0, 2.6)):
        c = q((r[0] * 0.82 * K.cos(math.radians(a)), r[1] * 0.82 * K.sin(math.radians(a))))[0]
        m |= p.poly((pol(c, a + deg + 90, w), pol(c, a + deg + 8, l), pol(c, a + deg - 90, w)))
    m &= p.rect(-5, -7, 36, 30)
    p.form(m, STORM, 0.14, cuts=(0.12, 0.34, 0.66, 0.95))
    # pale bib
    b = p.ell(*q((3.0, 3.4))[0], 4.8, 4.0, math.radians(deg)) & R.erode(m)
    p.put(b, PAPER[5])
    p.put(b & ~R.shift(b, 0, -1), PAPER[4])
    # face
    f = q((2.4, -3.0))[0]
    ex, ey = math.floor(f[0]), math.floor(f[1])
    if eye == "x":
        p.put(p.line((ex - 1, ey - 1), (ex + 1, ey + 1)) | p.line((ex - 1, ey + 1), (ex + 1, ey - 1)), INK)
    elif eye == "shut":
        p.put(p.rect(ex - 1, ey + 1, ex + 1, ey + 1) | p.px(ex - 2, ey), INK)
    elif eye == "wide":
        p.put(p.rect(ex - 2, ey - 2, ex + 2, ey + 2), INK)
        p.put(p.rect(ex - 1, ey - 1, ex + 2, ey + 1), PAPER[6])
        p.put(p.rect(ex + 1, ey - 1, ex + 2, ey), INK)
    else:
        p.put(p.rect(ex - 1, ey - 1, ex + 1, ey + 1), INK)
        p.put(p.px(ex + 1, ey - 1), PAPER[6])
    ck = p.ell(*q((3.8 - puff * 0.2, 1.4))[0], 1.6 + 1.4 * puff, 1.2 + 1.3 * puff) & R.erode(m)
    p.put(ck, ROSE[5])
    bk = q((6.6, -0.4))[0]
    m2 = p.poly(((bk[0] - 1.6, bk[1] - 1.8), (bk[0] + 3.0, bk[1] + 0.2), (bk[0] - 1.6, bk[1] + 2.0)))
    p.flat(m2, BRASS, 5)
    # the horn: a conch of bone, twice as wide as its head
    if horn is not None:
        s = at or (bk[0] + 1.6, bk[1] + 0.4)
        h = local(s, deg - horn, hs, hs)
        tube = [h((0, 0))[0], h((1.8, 2.8))[0], h((4.6, 3.2))[0], h((6.4, 0))[0], h((6.8, -4.0))[0]]
        p.path(tube, 1.0, 2.4, BONE)
        bell = p.poly(h((3.8, -3.4), (2.4, -8.4), (1.0, -11.4), (12.0, -10.6), (10.2, -7.4), (9.4, -3.2)))
        p.form(bell, BONE, 0.10, radius=4)
        a = h((4.0, -5.4), (9.6, -4.8))
        p.put(p.line(a[0], a[1]) & bell, BONE[3])
        rim = p.ell(*h((6.5, -11.0))[0], 5.9 * hs, 2.4 * hs, math.radians(deg - horn + 4))
        p.flat(rim, BONE, 6)
        p.put(p.ell(*h((6.5, -11.0))[0], 4.4 * hs, 1.3 * hs, math.radians(deg - horn + 4)), ROSE[3])
        c = h((0.6, 0.8))[0]
        p.put(p.rect(int(c[0]), int(c[1]), int(c[0]) + 1, int(c[1]) + 1), A_C)                    # brass mouthpiece, polished
        p.put(p.px(int(c[0]) + 1, int(c[1])), A_W)
    # one stubby wing holds on to it
    w0 = q((-3.0, 3.6))[0]
    a = 20 - wing + deg
    m = p.poly((pol(w0, a - 100, 2.2), pol(w0, a - 14, 5.6), pol(w0, a, 6.8), pol(w0, a + 16, 5.2), pol(w0, a + 40, 4.4), pol(w0, a + 100, 2.4)))
    p.form(m, STORM, 0.16, radius=3)
    if note is not None:
        for i, (nx, ny) in enumerate(note):
            p.put(p.rect(nx, ny, nx + 1, ny + 1), A_C)
            p.put(p.rect(nx + 1, ny - 3, nx + 1, ny), A_M)
            p.put(p.px(nx + 2, ny - 3), A_M)
    if extra:
        extra(p, 1)
    return p.done(True, tag)


def loft_frames():
    """How it moves: round, and a little too late, because the horn is heavier than it is. Whatever it does, it has to
    fetch the horn afterwards."""
    B = loft
    idle = [B(o=(12, 21.4 + breath(i, 8)), r=(8.4 + 0.2 * breath(i, 8), 8.2 - 0.6 * breath(i, 8)), horn=-6 + 3 * wave(i, 8, -0.9), tuft=6 * wave(i, 8, -0.5), eye="shut" if i == 5 else "open") for i in range(8)]
    # It looks into the horn to see where the noise lives. It breathes in by mistake. It was in there.
    look = [B(horn=-20, tuft=4), B(o=(12, 22), horn=-44, deg=6, tuft=8, hs=0.84), B(o=(12.4, 22.4), horn=-62, deg=10, tuft=12, eye="wide", hs=0.82), B(o=(12.4, 22.4), horn=-62, deg=10, tuft=10, eye="wide", hs=0.82, puff=0.5), B(o=(11, 20), horn=-30, deg=-12, tuft=-22, eye="wide", wing=40, hs=0.84, note=((29, 11),), feet=((10, 29), (16, 28))), B(o=(11.4, 21), horn=-20, deg=-6, tuft=-14, eye="wide", wing=24, note=((31, 5),)),
            B(o=(12, 21.6), horn=-12, tuft=0, eye="wide", wing=6), B(o=(12, 22), horn=-10, tuft=6, eye="shut"), B(o=(12, 21.6), horn=-6, tuft=2)]
    walk = []
    for i in range(8):                                                     # bounces; the horn comes down after it
        a = 2 * math.pi * i / 8
        up = max(0.0, K.sin(a))
        sq = max(0.0, -K.sin(a))
        walk.append(B(o=(12.6, 22 - 4.4 * up + 0.8 * sq), r=(8.4 - 0.6 * up + 0.8 * sq, 7.8 + 0.8 * up - 0.9 * sq), deg=1 - 7 * K.cos(a), horn=-2 - 12 * K.cos(a - 0.9), feet=((9, 30 - 3.4 * up), (16, 30 - 4 * up)), wing=44 * up - 8 * sq, tuft=-15 * K.sin(a + 0.5), hs=0.84))
    turn = [mirrored(B(o=(14, 21.4), r=(7.8, 8.2), horn=-20, hs=0.7, tuft=-10, feet=((12, 30), (17, 30)), at=(19, 21)), AX), mirrored(B(o=(16, 20.6), r=(7.2, 8.6), horn=-10, hs=0.56, tuft=-16, feet=((14, 30), (18, 29)), at=(17, 22), eye="shut", wing=20), AX), B(o=(16, 20.6), r=(7.2, 8.6), horn=-30, hs=0.56, tuft=16, feet=((14, 29), (18, 30)), at=(17, 22), wing=20), B(o=(13.4, 21.6), r=(8.0, 8.2), horn=-26, hs=0.76, tuft=12, at=(20, 21.6))]
    notice = [B(o=(12, 23), r=(9, 7), horn=-16, tuft=12, eye="shut"), B(o=(12, 18.4), r=(7.8, 9), deg=-6, horn=4, tuft=-20, eye="wide", wing=46, feet=((10, 27), (16, 27)), hs=0.84), B(o=(12, 20.4), r=(8, 8.6), deg=-4, horn=0, tuft=-12, eye="wide", wing=30, hs=0.84), B(o=(12, 22.2), r=(8.8, 7.6), horn=-10, tuft=10)]
    act = [B(o=(12, 21.6), deg=4, horn=-16, puff=0.3, tuft=6), B(o=(12, 22.4), r=(8.8, 7.4), deg=4, horn=-22, puff=0.6, eye="shut", tuft=10), B(o=(12, 22), r=(9.2, 8.0), deg=0, horn=-16, puff=0.9, eye="shut", tuft=6), B(o=(12, 21.4), r=(9.6, 8.6), deg=-4, horn=-8, puff=1.2, eye="shut", tuft=0, wing=8), B(o=(11.6, 20.8), r=(10, 9.2), deg=-9, horn=0, puff=1.5, eye="wide", tuft=-8, wing=14, hs=0.84), B(o=(11, 20.6), r=(10.3, 9.6), deg=-14, horn=4, puff=1.8, eye="wide", tuft=-14, wing=20, hs=0.84)]
    blast = lambda *r: lambda p, z: [p.put(p.line(pol((23, 9), a, d), pol((23, 9), a, d + 2.6)) & p.rect(-4, -6, 36, 30), A_M) for d in r for a in (-130, -100, -66, -34)] if z == 1 else None  # noqa: E731
    call = [B(o=(10.4, 22), r=(8.0, 7.8), deg=-16, horn=6, puff=1.0, eye="shut", tuft=-26, wing=36, note=((28, 1),), hs=0.9, extra=blast(6)), B(o=(10.8, 22), r=(8.0, 7.8), deg=-12, horn=0, puff=0.8, eye="shut", tuft=-16, wing=26, note=((32, -1), (18, 0)), hs=0.86, extra=blast(9)), B(o=(11, 21.8), r=(8.2, 7.9), deg=-13, horn=4, puff=0.7, eye="shut", tuft=-20, wing=30, note=((33, 4), (16, -4), (26, -4)), hs=0.86), B(o=(11.4, 21.8), r=(8.2, 8), deg=-10, horn=0, puff=0.4, eye="shut", tuft=-10, wing=18, note=((34, 9), (29, -4)), hs=0.84), B(o=(11.8, 22), r=(8.4, 7.8), deg=-4, horn=-8, puff=0.2, eye="shut", wing=6)]
    settle = [B(o=(12, 23), r=(9, 6.8), deg=6, horn=-30, tuft=14, eye="shut"), B(o=(12, 21.4), r=(8.2, 8.4), horn=-4, tuft=-6, eye="wide"), B(o=(12, 22), r=(8.5, 7.8), horn=-10, tuft=4)]
    flinch = [B(o=(10.6, 20.6), deg=-22, horn=-34, eye="x", tuft=-24, wing=44, feet=((10, 30), (18, 26)), hs=0.82), B(o=(11.4, 21.4), deg=-10, horn=-18, eye="x", tuft=-8, wing=20, hs=0.84), B(o=(12, 22.4), r=(8.8, 7.4), deg=3, horn=-14, eye="shut", tuft=10)]
    d2 = B(o=(12, 24), r=(8.8, 6.6), deg=16, horn=-34, eye="x", tuft=20, wing=-20, hs=0.8, feet=((6, 30), (18, 30)), at=(19, 24))

    def down(k):
        """A heap of down with the horn on top; the horn outlives everything."""
        p = cell()
        m = p.blob(((3, 31), (5, 27.4), (9, 25 + min(k, 1)), (13, 26 + min(k, 1)), (17, 27), (20, 31))) & p.rect(-6, -8, 37, 30)
        p.form(m, STORM, 0.12)
        m = p.blob(((8, 31), (10, 28.4), (14, 28.6), (15, 31))) & p.rect(-6, -8, 37, 30)
        p.put(m, PAPER[4])
        for x, y in (((6, 15), (20, 11), (11, 8)), ((3, 20), (24, 17), (13, 14)), ((5, 25), (22, 22), (10, 19)), ((3, 29), (25, 27), (12, 23)), ((3, 29), (26, 29)), ((3, 29), (26, 29)))[k]:                      # last feathers coming down
            p.flat(p.rect(x, y, x + 2, y) | p.rect(x + 1, y - 1, x + 2, y - 1), STORM, 5)
        h = local((15, 27.6), 62)
        p.path([h((0, 0))[0], h((1.4, 2.4))[0], h((4, 2.0))[0], h((5, -2))[0]], 1.0, 2.2, BONE)
        bell = p.poly(h((2.6, -2), (0.6, -9.4), (10.2, -9.0), (7.8, -2))) & p.rect(-6, -8, 37, 30)
        p.form(bell, BONE, 0.1, radius=4)
        rim = p.ell(*h((5.4, -9.4))[0], 5.0, 2.0, math.radians(62)) & p.rect(-6, -8, 37, 30)
        p.flat(rim, BONE, 6)
        p.put(p.ell(*h((5.4, -9.4))[0], 3.6, 1.0, math.radians(62)), ROSE[3])
        if k in (2, 3, 4):                                       # and one last note rolls out of it
            x, y = ((29, 20), (32, 13), (30, 5))[k - 2]
            p.put(p.rect(x, y, x + 1, y + 1), A_C)
            p.put(p.rect(x + 1, y - 3, x + 1, y) | p.px(x + 2, y - 3), A_M)
        return p.done(True, "loftling.down")
    death = [B(o=(10, 19), deg=-30, horn=-44, eye="x", tuft=-30, wing=54, feet=((11, 28), (19, 23)), hs=0.8), B(o=(11.4, 22), r=(8.6, 7.8), deg=-4, horn=-24, eye="x", tuft=14, wing=10, hs=0.82), d2, *apart(broken, d2, ((6, 24, -3, -30, 0), (14, 26, 0, 10, 0), (24, 20, 3, 40, 0)), 30, tag="loftling.death", steps=(0.5,)), *(down(k) for k in range(6))]
    return dict(idle=idle, idle_look=look, walk=walk, turn=turn, notice=notice, act=act, call=call, settle=settle, flinch=flinch, death=death)


ENEMIES = {"windhopper": by_name(hopper_frames), "prayerleaf": by_name(leaf_frames), "loftling": by_name(loft_frames)}
ENEMY_FX = {}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
