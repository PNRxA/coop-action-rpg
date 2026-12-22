"""Bloomspitter (32x32, rooted turret) and its venom glob (16x16).

A heavy bud on a bent stalk: two fleshy petals are the lips, a crest of petals sits at the nape,
a venom sac hangs under the jaw. The head is drawn in its own frame (position, tilt, squash); the
crest and the leaves follow one frame later. The muzzle of the spit (attack frame 2) is (26, 14).
"""
from __future__ import annotations

import artkit as K
import raster as R

CELL = 32
FLOOR = 30                      # last row that may hold a pixel: the floor starts below it
M, E = K.MOSS, K.EMBER
P = K.ramp("2a1238", "541f4e", "8a3462", "c2557a", "e58c98", "f6ccb4")      # petal flesh
V = K.ramp("2c1c3e", "5e4a30", "a08a2c", "dcc83c", "f4ea66", "fffbcc")      # venom: the hot, warm side of green
W = K.ramp("1f1430", "38203c", "55304a", "754858", "96685f", "b98f72")      # the same petals, dead
DRY = K.ramp("1a1a2c", "2c2c34", "474636", "6a643e", "948a50", "bcb070")    # the same leaves, dead

EYES = {
    "open": (".kkkk", "koyyw", "koIIy", ".aoo."),
    "narrow": ("kk...", "kkkkk", "ooIIy", ".aoo."),
    "hot": ("kk...", "kkkkk", "ywIIw", ".oyy."),
    "wide": (".oyy.", "oyIIw", "oyIIy", ".aoo."),
    "shut": (".....", "k...k", ".kkk.", "....."),
}
EYE_KEY = {"k": P[0], "I": K.INK, "a": E[2], "o": E[3], "y": E[4], "w": E[5]}


def tidy(s, keep=()):
    """Lone pixels (no neighbour of their colour) take the commonest colour around them; `keep`
    lists the colours that may stand alone: glints, eyes, drips."""
    a = s.rgba
    src = a.copy()
    for y in range(1, s.h - 1):
        for x in range(1, s.w - 1):
            c = tuple(int(v) for v in src[y, x])
            if not c[3] or c in keep:
                continue
            near = [tuple(int(v) for v in src[y + j, x + i]) for j in (-1, 0, 1) for i in (-1, 0, 1) if i or j]
            if c not in near:
                near = [n for n in near if n[3]]
                a[y, x] = max(sorted(set(near)), key=near.count)
    return s


def shape(s, m, ramp, tones, cuts=None, bias=0.0, line=0, radius=None):
    """A part: an ink ring towards the outside, the ramp's darkest tone where it overlaps the plant."""
    ring = R.dilate(m) & ~m
    was = s.alpha
    s.put(ring & ~was, K.INK)
    s.put(ring & was, ramp[line])
    s.solid(m, ramp, tones=tones, cuts=cuts, bias=bias, outline=None, radius=radius)


def leaf(s, root, tip, rise, width, front, ramp=M, clip=None):
    """A broad leaf that rises from the root, bends over and rests its tip."""
    (x0, y0), (x1, y1) = root, tip
    mx, my = (x0 + x1) / 2, min(y0, y1) - rise
    d = 1 if x1 > x0 else -1
    up = [(x0, y0 - width * 0.4), (mx - d * 1.0, my - width * 0.5), (x1 - d * 2.0, (my + y1) / 2 - width * 0.4), (x1, y1)]
    dn = [(x1 - d * 2.6, y1 + 0.2), (mx + d * 0.4, my + width * 0.9), (x0, y0 + width * 0.6)]
    m = s.blob(up + dn) & s.rect(1, 0, 30, FLOOR - 1)
    top = m & ~R.shift(m, 0, 1)
    if front:
        shape(s, m, ramp, (2, 3), cuts=(0.55,))
        lit = top & s.rect(min(mx, x1 - 3) if d > 0 else x1 + 2, 0, x1 - 2 if d > 0 else max(mx, x1 + 3), 31)
        s.put(lit, ramp[4])
        s.put(m & ~R.shift(m, 0, -1) & ~top, ramp[1])
    else:
        shape(s, m, ramp, (1, 2), cuts=(0.62,))


def spit(hx=14.0, hy=12.0, deg=0.0, sx=1.0, sy=1.0, opn=0.0, sac=0.35, hot=1, eye="open", crest=0.0, fold=0.0,
         leaves=(0.0, 0.0), stem=-1.0, root=14.0, dead=0, drool=0):
    """One frame. opn: mouth 0..1, sac: throat 0..1 (hot: its brightest tone goes up), crest: sway
    of the nape petals in degrees, fold: they lie flat, leaves: rise of the left / right leaves,
    stem: how far the stalk bows back."""
    s = K.Spr(CELL)
    petal, green = (W, DRY) if dead else (P, M)

    def T(*pts, turn=0.0, pivot=(0, 0)):
        return K.xform(K.xform(pts, pivot, turn, pivot=pivot), (hx, hy), deg, sx, sy)

    ll, rl = leaves
    # rosette, far leaves
    leaf(s, (root + 1, 28), (root - 8.5, 25.2 - ll), 0.4 + ll, 3.0, False, green)
    leaf(s, (root, 28), (root + 9.5, 24.8 - rl), 0.6 + rl, 3.0, False, green)
    # stalk
    neck = T((-3.6, 4.0))[0]
    mid = ((root + neck[0]) / 2 + stem, (28 + neck[1]) / 2)
    pts = K.spline([(root, 29), mid, neck], closed=False, steps=4)
    st = s.limb(pts, 2.6, 1.9) & s.rect(0, 0, 31, FLOOR - 1)
    shape(s, st, green, (1, 2, 3), cuts=(0.36, 0.74))
    # the sepal behind the head
    f = 1 - 0.4 * fold
    m = s.blob(T((-1.6, -4.8), (-4.4, -7.0), (-7.6 * f, -7.6 * f), (-11.0 * f, -5.8 * f), (-8.4 * f, -4.6 * f), (-6.4, -1.6), (-4.0, 0.0), turn=crest, pivot=(-3, 0)))
    shape(s, m, green, (1, 2, 3), cuts=(0.40, 0.86))
    # throat sac
    if sac > 0:
        r = 2.2 + 3.3 * sac
        c = T((1.8, 3.4 + r * 0.62))[0]
        m = s.ell(c[0], c[1], r * 1.08, r)
        shape(s, m, W if dead else V, ((1, 2), (2, 3), (2, 3, 4), (3, 4, 5))[hot],
              cuts=((0.55,), (0.50,), (0.34, 0.72), (0.30, 0.72))[hot])
    bud = s.blob(T((-6.6, 0.0), (-5.6, -4.0), (-2.2, -6.2), (1.8, -5.8), (4.2, -3.0), (3.6, 0.4), (1.2, 3.6),
                   (-2.4, 5.0), (-5.4, 3.4)))
    shape(s, bud, petal, (1, 2, 3, 4), cuts=(0.16, 0.44, 0.92))
    # mouth: the hollow between the lips
    a = 26.0 * opn
    m = s.poly(T((1.2 - opn, 0), *K.xform([(7.4, -3.4)], (0, 0), -a), (6.4 + opn, 0.2), *K.xform([(7.0, 3.0)], (0, 0), a)))
    s.put(R.dilate(m) & ~s.alpha, K.INK)
    s.put(m, petal[0])
    if not dead and opn > -0.2:
        s.put(m & s.blob(T((1.4, -2.6 - opn), (4.4, -2.6 - opn * 3), (5.4, 0.2), (4.4, 2.4 + opn * 3), (1.4, 2.4 + opn))), V[2 + (hot > 1)])
        if hot > 1:
            s.put(m & s.blob(T((1.6, -2.0), (4.0, -2.0 - opn * 2), (4.8, 0.2), (4.0, 2.0 + opn * 2), (1.6, 2.0))), V[4])
            s.put(m & s.blob(T((2.0, -1.0), (3.4, -1.6), (4.0, 0.2), (3.4, 1.6), (2.0, 1.0))), V[5])
    # the lips: petals whose tips curl away from the mouth
    low = s.blob(T((-1.5, 1.2), (3.0, 1.6 + opn), (6.4, 1.8), (9.8, 3.4), (9.6, 5.4), (7.2, 5.4), (4.0, 5.4), (0.0, 5.0),
                   turn=a, pivot=(0, 0)))
    shape(s, low, petal, (1, 2, 3), cuts=(0.34, 0.80))
    up = s.blob(T((-0.6, -5.2), (3.6, -6.0), (7.0, -5.8), (9.6, -7.6), (11.4, -6.6), (10.4, -3.6), (7.4, -1.6 - opn), (3.4, -0.6 - opn * 1.8),
                  (0.8, -1.4 - opn), turn=-a, pivot=(0, 0)))
    shape(s, up, petal, (1, 2, 3, 4), cuts=(0.18, 0.44, 0.84), line=1)
    # the calyx: a green sepal that holds the bud from below and behind
    m = s.blob(T((-7.2, 0.6), (-5.6, -2.6), (-3.8, -0.6), (-1.0, 1.0), (1.4, 4.2), (-1.4, 5.8), (-5.0, 4.8)))
    shape(s, m, green, (1, 2, 3), cuts=(0.36, 0.80))
    # eye, sunk between the brow and the upper lip
    ex, ey = T((-0.2, -2.4))[0]
    s.stamp(EYES[eye], round(ex) - 2, round(ey) - 2, dict(EYE_KEY, k=petal[0]))
    if drool:
        x, y = T((8.0, 4.6))[0]
        for j in range(drool):
            s.put(s.px((x, y + 1 + j)), V[3 if j else 4])
    # near leaves, over the foot of the stalk
    leaf(s, (root + 0.5, 29.6), (root - 11.6, 29.4), 2.0 + ll, 3.6, True, green)
    leaf(s, (root, 29.6), (root + 13.0, 29.4), 1.6 + rl, 3.6, True, green)
    lump = s.blob([(root - 3.4, 30), (root - 2.6, 28), (root, 27), (root + 2.8, 28), (root + 3.6, 30)]) & s.rect(0, 0, 31, FLOOR - 1)
    shape(s, lump, green, (1, 2, 3), cuts=(0.4, 0.8))
    return s


def frames():
    idle = [spit(),
            spit(hy=12.4, deg=1.5, crest=-4, sac=0.42, leaves=(0.3, 0)),
            spit(hx=14.6, hy=13.0, deg=3, crest=4, sac=0.5, leaves=(0.6, 0.4)),
            spit(hx=14.6, hy=12.6, deg=1.5, crest=7, sac=0.42, leaves=(0.3, 0.6))]
    attack = [spit(12.0, 13.4, -10, 0.98, 1.0, opn=-0.35, sac=0.75, hot=2, eye="narrow", crest=-10, fold=0.5, leaves=(1, 1), stem=-3.0),
              spit(10.8, 14.4, -18, 1.0, 1.04, opn=-0.5, sac=1.0, hot=3, eye="hot", crest=-20, fold=1.0, leaves=(2, 2), stem=-4.0),
              spit(17.6, 14.0, 4, 1.06, 0.94, opn=1.1, sac=0.0, hot=2, eye="wide", crest=14, leaves=(-1, -1), stem=1.6),
              spit(12.6, 13.4, -6, opn=0.55, sac=0.12, eye="narrow", crest=22, leaves=(1.4, 0), stem=-2.4, drool=2),
              spit(15.2, 13.4, 7, opn=0.2, sac=0.22, eye="narrow", crest=-10, leaves=(0, 1), stem=-0.4, drool=1),
              spit(14.2, 12.2, 1, sac=0.3, crest=3, leaves=(0.4, 0.2))]
    hurt = [spit(11.8, 14.0, -20, 0.96, 1.0, opn=0.5, sac=0.2, eye="shut", crest=24, fold=0.4, leaves=(0.6, -0.8), stem=-1.6)]
    death = [spit(12.4, 15.0, -18, opn=0.8, sac=0.3, eye="shut", crest=30, fold=0.4, leaves=(1.0, 0.6), stem=-1.6),
             spit(17.0, 17.4, 36, opn=0.3, sac=0.5, eye="shut", crest=-30, leaves=(0, -1), stem=-1.0, drool=2),
             spit(17.0, 22.0, 44, 0.94, 0.94, opn=0.2, sac=0.0, eye="shut", crest=-66, leaves=(-1, -1), stem=-4.0, dead=1),
             spit(15.6, 25.0, 20, 0.96, 0.70, opn=-0.1, sac=0.0, eye="shut", crest=-40, leaves=(-1.4, -1.4), stem=-4.0, dead=1)]
    for f in (*idle, *attack, *hurt, *death):
        f.rgba[FLOOR + 1:] = 0
        tidy(f, (*E, *V[3:]))
    return {"idle": idle, "attack": attack, "hurt": hurt, "death": death}


def glob():
    """The venom glob: a hot drop in a dark skin, readable on violet, rock and moss alike. It
    wobbles in flight and sheds drips; the burst throws a crown of drops that fall and shrink."""
    def ink(s, m):
        s.put(R.dilate(m) & ~m & ~s.alpha, K.INK)

    fly = []
    for i, (rx, ry, tail, wag) in enumerate(((4.0, 3.9, 3.0, 0.4), (4.7, 3.3, 1.6, -0.5), (4.0, 3.9, 2.6, -0.4), (3.6, 4.4, 4.0, 0.5))):
        s = K.Spr(16)
        ball = s.ell(9.2, 8, rx, ry)
        m = ball | s.blob([(9, 8 - ry), (5.4, 6.4), (tail, 7.6 + wag * 2), (5.4, 9.8), (9, 8 + ry)])
        s.solid(m, V, tones=(2, 3, 4), cuts=(0.30, 0.62))
        s.put(m & ~R.shift(m, 0, -1) & s.rect(5, 8, 12, 15), P[3])        # petal-red belly: never "healing green"
        x = 9 if i % 2 else 10
        s.put(s.rect(x, 5 + (i == 1), x + 1, 6 + (i == 1)), V[5])
        fly.append(s)
    burst = []
    drops = ((-160, 1.05), (-124, 0.8), (-78, 1.2), (-32, 1.0), (24, 0.95), (140, 0.7))
    for i, (r, size, fall) in enumerate(((3.0, 1.9, 0), (4.6, 1.5, 0), (5.4, 1.2, 1.2), (5.6, 0.9, 2.8))):
        s = K.Spr(16)
        ds = R.empty(16, 16)
        for deg, k in drops[:6 if i < 2 else 5 if i == 2 else 4]:
            x, y = K.polar(8, 8, r * k, deg)
            ds |= s.ell(round(x * 2) / 2, round(y * 2) / 2 + fall, size, size) & s.rect(2, 2, 13, 13)
        ink(s, ds)
        s.put(ds, V[4])
        s.put(ds & ~R.shift(ds, 0, -1), V[3])
        if i == 0:
            s.put(s.ell(8, 8, 3.6, 3.0), V[5])
        burst.append(s)
    return {"fly": fly, "burst": burst}


ENEMIES = {"bloomspitter": frames}
ENEMY_FX = {"bloomspitter_glob": glob}
