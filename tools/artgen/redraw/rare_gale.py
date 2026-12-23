"""The rare foes of the Galewell (32x32, anchor (16, 31)): the Windhopper (bent grass under a sail of rose
cloth), the Prayerleaf (a prayer strip that hides on its post) and the Loftling (a fledgling with a horn too
big for it). Each carries one bright point: a brass bead, a gold knot, a horn's mouthpiece.
Ramps, painter and glow are in redraw/mini_gale_kit.py.
"""
from __future__ import annotations

import math

import artkit as K
import raster as R

from .mini_gale_kit import (A_C, A_M, A_W, BONE, BRASS, GRASS, INK, PAPER, ROSE, STORM, WIND, WOOD, G, broken, by_name,
                            glow_overlay, local, pol)


# --- Windhopper (box 16x18) ----------------------------------------------------------------------
def hopper(o=(15, 22), deg=-16.0, foot=(4, 30), knee=(7, 14), fore=((20, 30), (17, 30)), sail=1.0, sway=0.0, mast=-6.0, feel=0.0, eye="open", ml=15.0, extra=None, tag="windhopper"):
    """o: middle of the body; foot, knee: the long hind leg; sail: how full it stands (0 = furled);
    mast: its lean in degrees; feel: how far the feelers are laid back."""
    p = G(32, 32)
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
    p.flat(m & p.rect(0, 0, 31, 30), GRASS, 5)
    # head, feelers, and the bead it stole for an eye
    h = q((8.4, -2.8))[0]
    for i, (d, l) in enumerate(((-78 - feel, 9), (-54 - feel, 8))):
        e1 = pol(h, d, l * 0.6)
        e2 = pol(e1, d + 50 - feel * 0.4, l * 0.6)
        ln = p.line(h, e1) | p.line(e1, e2)
        p.under(R.dilate(ln) & ~ln & p.rect(1, 1, 30, 30), INK)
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
    B = hopper
    idle = [B(o=(14.4, 22 + (0, 0, 1, 1)[f]), sway=K.wave(f, 4, 0.2, 1.2), mast=-6 + K.wave(f, 4, 0.1, 3), feel=K.wave(f, 4, 0.3, 8)) for f in range(4)]
    move = [B(o=(14, 25), deg=-8, knee=(5, 19), foot=(5, 30), sail=0.6, mast=-14),
            B(o=(17, 19), deg=-38, knee=(9, 24), foot=(6, 30), fore=((25, 22), (22, 24)), sail=0.8, mast=-20, sway=2, feel=20),
            B(o=(18, 14), deg=-24, knee=(9, 17), foot=(4, 22), fore=((26, 16), (24, 19)), ml=10, sail=1.0, mast=-6, sway=1, feel=30),
            B(o=(18, 13), deg=0, knee=(10, 10), foot=(6, 21), fore=((24, 19), (21, 19)), ml=9.5, sail=1.1, mast=0, sway=-2, feel=10),
            B(o=(17, 17), deg=14, knee=(9, 11), foot=(10, 23), fore=((24, 25), (21, 25)), ml=13, sail=1.1, mast=4, sway=-3),
            B(o=(15, 24), deg=4, knee=(6, 17), foot=(4, 30), fore=((22, 30), (18, 30)), sail=0.9, mast=6, sway=1, feel=-10)]

    def flutter(p, z):
        if z == 0:
            for a, b in (((3, 6), (6, 9)), ((2, 13), (5, 13)), ((26, 4), (28, 2))):
                p.put(p.line(a, b), WIND)
    act = [B(o=(15, 25), deg=0, knee=(6, 20), sail=0.0, eye="wide", feel=-20, mast=-4),
           B(o=(15, 20), deg=-24, knee=(6, 13), sail=1.15, sway=-1, eye="wide", feel=30, mast=2, extra=flutter),
           B(o=(14, 23), deg=-30, knee=(5, 16), sail=1.15, eye="wide", feel=10, mast=-2)]
    hurt = [B(o=(14, 21), deg=-40, knee=(5, 17), foot=(8, 30), fore=((22, 22), (20, 26)), sail=0.7, mast=14, eye="x", feel=50),
            B(o=(14, 22), deg=-26, knee=(5, 16), sail=0.8, mast=6, eye="x", feel=30)]
    d2 = B(o=(16, 25), deg=20, knee=(7, 19), foot=(7, 30), fore=((25, 30), (22, 30)), sail=0.8, mast=24, sway=3, eye="x", feel=-20)
    seeds = ((8, 24, -3, -50, 0), (17, 26, 0, 16, 0), (17, 13, 5, 70, 0), (24, 27, 3, 40, 0))
    return {"idle": idle, "move": move, "act": act, "hurt": hurt, "death": [hurt[0], d2, *broken(d2, seeds, 30, tag="windhopper.death", steps=(0.5, 0.9, 1.0))]}


# --- Prayerleaf (box 14x22) ----------------------------------------------------------------------
def _post(p, x, y0=6, y1=30, lean=0.0):
    a, b = (x + lean, y0), (x, y1)
    m = p.cap(a, b, 1.2) & p.rect(0, 0, 31, 30)
    p.ring(m, INK)
    p.put(m, WOOD[4])
    p.put(m & ~R.shift(m, -1, 0), WOOD[5])
    p.put(m & ~R.shift(m, 1, 0), WOOD[3])


def leaf_hidden(f):
    """A strip tied to a post like any other in the well, but it hangs up-wind, and it blinks."""
    p = G(32, 32)
    _post(p, 13, 9, 30, 1.4)
    m = p.blob(((9, 31), (10.4, 28.4), (14, 27.6), (17.4, 29), (18.4, 31))) & p.rect(0, 0, 31, 30)      # its stone foot
    p.form(m, {1: GRASS[1], 2: BONE[2], 3: BONE[2], 4: BONE[3], 5: BONE[3], 6: BONE[4]}, 0.0, radius=2)
    w = (0, 1, 1, 0)[f]
    pts = p.strip((15, 12), 4.2, (26 + 4 * w, 62, 50 + 8 * w, 74), 2.6, 2.4, {**ROSE, 3: ROSE[2], 4: ROSE[3], 5: ROSE[4]}, fork=2.4)
    p.flat(p.cap((12.4, 12), (16, 12.6), 1.2), ROSE, 4)
    p.put(p.px(15, 12) | p.px(16, 12), BRASS[6])                      # the knot: the one bright thing
    if f == 2:                                                        # the tell: two ink dots between the folds
        x, y = pts[1]
        p.put(p.px(x, y + 1) | p.px(x + 3, y + 2), INK)
    return p.done(True, "prayerleaf.hidden")


def leaf(o=(16, 30), h=22.0, lean=0.0, bow=0.0, arms=(150, 20), step=0.0, eye="open", mouth="dot", post=True, unroll=1.0, fold=1.0, plean=-4.0, extra=None, tag="prayerleaf"):
    """o: between its two pointed feet; h: standing height; bow: sideways bend of the strip in its middle;
    arms: directions of the tags; step: which corner is lifted; fold: depth of the zigzag creases."""
    p = G(32, 32)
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
    p.flat(m & p.rect(0, 0, 31, 30), ROSE, 4)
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
    B = leaf
    idle = [B(h=21.6 + (0, 0.6, 0.6, 0)[f], bow=K.wave(f, 4, 0.1, 1.0), arms=(140 + K.wave(f, 4, 0.2, 12), 30 - K.wave(f, 4, 0.3, 12)), eye="shut" if f == 3 else "open") for f in range(4)]
    move = [B(o=(16 + (0, 0, 1, 1, 0, -1)[f], 30 - (0, 1, 0, 0, 1, 0)[f]), h=21 + (0, 1, 0, 0, 1, 0)[f], lean=3, bow=K.wave(f, 6, 0.1, 1.6), step=K.wave(f, 6, 0, 1), arms=(150 + K.wave(f, 6, 0.2, 34), 20 + K.wave(f, 6, 0.2, 34)), plean=-7) for f in range(6)]

    def pop(k):
        def ex(p, z):
            if z == 0:
                for d in (-150, -112, -68, -30):
                    a = (16, 16)
                    p.put(p.line(pol(a, d, 13.4), pol(a, d, 15.4)) & p.rect(1, 1, 30, 30), A_M)
        return ex
    # opening: the strip turns its pale side out, shoots up straight, shows its face
    p0 = leaf_hidden(1)
    x = p0.rgba.copy()
    a0 = G(32, 32)
    a0.rgba = x
    m = a0.poly(((16, 11), (24, 12.4), (24.6, 25), (16.4, 24)))
    a0.flat(m, PAPER, 5)
    a0.put(m & ~R.shift(m, 1, 0), PAPER[4])
    a0.put(m & ~R.shift(m, 0, 1), ROSE[4])
    a0.put(a0.rect(19, 16, 19, 17) | a0.rect(23, 16, 23, 17), INK)
    a0.put(a0.px(15, 11) | a0.px(16, 11) | a0.px(15, 12) | a0.px(16, 12), A_C)
    act = [a0.done(True, "prayerleaf.act"), B(h=24.6, fold=0.2, arms=(214, -34), eye="wide", mouth="o", extra=pop(0)), B(h=20.4, fold=1.5, arms=(196, -16), eye="wide", mouth="o")]
    hurt = [B(h=20, lean=-6, bow=-2.4, arms=(200, -30), eye="x", mouth="o", plean=-2), B(h=21, lean=-3, bow=-1.4, arms=(180, 0), eye="x", mouth="o", plean=-3)]
    d1 = B(h=17, lean=5, bow=3.4, fold=2.2, arms=(120, 60), eye="x", mouth="o", plean=-9)

    def flat(k):
        """Folded shut on the floor over its broken post."""
        p = G(32, 32)
        p.flat(p.cap((4, 29.4), (15, 26.4), 1.2), WOOD, 4)
        p.flat(p.cap((20, 29.4), (28, 29.4), 1.2), WOOD, 5)
        for i, (x0, x1, y, t) in enumerate(((6, 24, 29.6, 3), (8, 25, 27.0 + k, 4), (7, 23, 24.4 + 2 * k, 5))):
            m = p.poly(((x0, y - 2.4), (x1, y - 3.0), (x1 + 1, y + 0.4), (x0 + 0.6, y + 1))) & p.rect(0, 0, 31, 30)
            p.flat(m, PAPER, t)
        y = int(24.4 + 2 * k) - 1
        p.put(p.rect(11, y, 12, y) | p.rect(17, y, 18, y), INK)
        m = p.poly(((22, y - 1), (27, y), (28, y + 5), (23, y + 3)))
        p.flat(m, ROSE, 4)
        p.put(p.rect(24, y + 1, 25, y + 2), BRASS[5])
        return p.done(True, "prayerleaf.flat")
    return {"hidden": [leaf_hidden(f) for f in range(4)], "idle": idle, "move": move, "act": act, "hurt": hurt, "death": [hurt[0], d1, B(h=11, lean=7, bow=5, fold=2.6, arms=(100, 80), eye="x", post=False), flat(0), flat(1)]}


# --- Loftling (box 16x18) ------------------------------------------------------------------------
def loft(o=(13, 21.6), r=(8.4, 8.0), deg=0.0, horn=0.0, hs=0.86, feet=((10, 30), (16, 30)), wing=0.0, eye="open", puff=0.0, tuft=0.0, note=None, at=None, extra=None, tag="loftling"):
    """o, r: the ball of down; horn: how far the horn is lifted, in degrees; wing: lift of the one stubby
    wing; puff: cheeks full of air; at: where the horn's mouthpiece is (default: at the beak)."""
    p = G(32, 32)
    x, y = o
    q = local(o, deg)
    if extra:
        extra(p, 0)
    for fx, fy in feet:
        m = p.rect(int(fx) - 1, int(fy), int(fx) + 2, int(fy)) | p.rect(int(fx), int(fy) - 3, int(fx), int(fy))
        p.flat(m & p.rect(0, 0, 31, 30), BRASS, 5)
    # down: a round body with ragged tufts at the crown and the tail
    m = p.ell(*q((0, 0))[0], r[0], r[1], math.radians(deg))
    for a, l, w in ((-118 + tuft, 4.6, 2.6), (-96 + tuft, 5.6, 2.2), (-74 + tuft, 4.4, 2.2), (172, 3.8, 2.8), (196, 3.2, 2.6), (150, 3.0, 2.6)):
        c = q((r[0] * 0.82 * K.cos(math.radians(a)), r[1] * 0.82 * K.sin(math.radians(a))))[0]
        m |= p.poly((pol(c, a + deg + 90, w), pol(c, a + deg + 8, l), pol(c, a + deg - 90, w)))
    m &= p.rect(1, 1, 30, 30)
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
    B = loft
    idle = [B(o=(12, 21.4 + (0, 0, 1, 1)[f]), r=(8.4, 8.2 - (0, 0, 0.5, 0.5)[f]), horn=-6 + (0, 2, 0, -2)[f], tuft=K.wave(f, 4, 0.2, 6), eye="shut" if f == 2 else "open") for f in range(4)]
    move = []
    for f in range(6):
        up = (0, 3, 4, 2, 0, 0)[f]
        move.append(B(o=(12.6, 22 - up + (1, 0, 0, 0, 0, 1)[f]), r=(8.4 + (0.7, -0.5, -0.4, 0, 0.2, 0.7)[f], 7.8 + (-0.8, 0.7, 0.5, 0, 0, -0.6)[f]), deg=(4, -4, 0, 6, 6, 2)[f], horn=(-10, 0, 8, 4, -6, -12)[f],
                      feet=((9, 30 - max(0, up - 1)), (16, 30 - up)), wing=(0, 30, 44, 24, 0, -8)[f], tuft=(6, -14, -8, 8, 14, 8)[f]))
    act = [B(o=(12, 22.4), r=(8.8, 7.4), horn=-20, puff=1.0, eye="shut", tuft=10),
           B(o=(12, 21.4), r=(8.8, 8.6), deg=-10, horn=0, puff=1.5, eye="wide", tuft=-10, wing=16, note=((27, 5),), hs=0.84),
           B(o=(12, 21.8), r=(8.6, 8.0), deg=-12, horn=2, puff=0.8, eye="shut", tuft=-6, wing=16, note=((28, 4), (17, 7)), hs=0.84)]
    hurt = [B(o=(11, 21), deg=-20, horn=-30, eye="x", tuft=-20, wing=40, feet=((10, 30), (18, 27)), hs=0.8), B(o=(11.6, 21.4), deg=-10, horn=-20, eye="x", tuft=-10, wing=20, hs=0.84)]
    d2 = B(o=(12, 24), r=(8.8, 6.6), deg=16, horn=-34, eye="x", tuft=20, wing=-20, hs=0.8, feet=((6, 30), (18, 30)), at=(19, 24))

    def down(k):
        """A heap of down with the horn on top; the horn outlives everything."""
        p = G(32, 32)
        m = p.blob(((3, 31), (5, 27.4), (9, 25 + k), (13, 26 + k), (17, 27), (20, 31))) & p.rect(0, 0, 31, 30)
        p.form(m, STORM, 0.12)
        m = p.blob(((8, 31), (10, 28.4), (14, 28.6), (15, 31))) & p.rect(0, 0, 31, 30)
        p.put(m, PAPER[4])
        for x, y in (((6, 17), (20, 14), (11, 12)), ((4, 21), (23, 18), (12, 17)))[k]:                      # last feathers coming down
            p.flat(p.rect(x, y, x + 2, y) | p.rect(x + 1, y - 1, x + 2, y - 1), STORM, 5)
        h = local((15, 27.6), 62)
        p.path([h((0, 0))[0], h((1.4, 2.4))[0], h((4, 2.0))[0], h((5, -2))[0]], 1.0, 2.2, BONE)
        bell = p.poly(h((2.6, -2), (0.6, -9.4), (10.2, -9.0), (7.8, -2))) & p.rect(0, 0, 31, 30)
        p.form(bell, BONE, 0.1, radius=4)
        rim = p.ell(*h((5.4, -9.4))[0], 5.0, 2.0, math.radians(62)) & p.rect(0, 0, 31, 30)
        p.flat(rim, BONE, 6)
        p.put(p.ell(*h((5.4, -9.4))[0], 3.6, 1.0, math.radians(62)), ROSE[3])
        return p.done(True, "loftling.down")
    return {"idle": idle, "move": move, "act": act, "hurt": hurt, "death": [hurt[0], d2, *broken(d2, ((6, 24, -3, -30, 0), (14, 26, 0, 10, 0), (24, 20, 3, 40, 0)), 30, tag="loftling.death", steps=(0.5,)), down(0), down(1)]}


ENEMIES = {"windhopper": by_name(hopper_frames), "prayerleaf": by_name(leaf_frames), "loftling": by_name(loft_frames)}
ENEMY_FX = {}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
