"""Bloomspitter (48x40, rooted turret) and its venom glob (16x16).

A heavy bud on a bent stalk: two fleshy petals are the lips, a crest of petals sits at the nape,
a venom sac hangs under the jaw. The head is drawn in its own frame (position, tilt, squash); the
crest and the leaves follow one frame later. The muzzle of the spit (attack frame 3) is (26, 14).

How it moves: it has no feet, so everything starts at the root and runs up the stalk like a swallow the wrong way
round; the heavy head swings at the end of it and the crest whips after. Its temper is a glutton's.

Poses are written in the pixels of a 32x32 cell with the floor under row 30; the sheet's has 8 px more on
either side and above.
"""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.foe_kit import mirrored

SPR = canvas(48, 40, 8, 8)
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
         leaves=(0.0, 0.0), stem=-1.0, root=14.0, dead=0, drool=0, gulp=None, spray=0):
    """One frame. opn: mouth 0..1, sac: throat 0..1 (hot: its brightest tone goes up), crest: sway
    of the nape petals in degrees, fold: they lie flat, leaves: rise of the left / right leaves,
    stem: how far the stalk bows back, gulp: where along it a swallow is (0 root, 1 throat), spray: drops before
    its mouth."""
    s = SPR()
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
    if gulp is not None:
        x, y = pts[min(len(pts) - 1, int(round(gulp * (len(pts) - 1))))]
        st |= s.ell(x, y, 3.9, 3.2) & s.rect(0, 0, 31, FLOOR - 1)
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
    for j, (x, y, c) in enumerate(((11.6, -4.6, 4), (13.6, -0.6, 5), (12.4, 3.4, 4), (16.0, 1.6, 3))[:spray]):
        x, y = T((x, y))[0]
        s.put((s.px((x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)) if j < 2 else s.px((x, y), (x + 1, y))) & ~s.alpha, V[c])
    # near leaves, over the foot of the stalk
    leaf(s, (root + 0.5, 29.6), (root - 11.6, 29.4), 2.0 + ll, 3.6, True, green)
    leaf(s, (root, 29.6), (root + 13.0, 29.4), 1.6 + rl, 3.6, True, green)
    lump = s.blob([(root - 3.4, 30), (root - 2.6, 28), (root, 27), (root + 2.8, 28), (root + 3.6, 30)]) & s.rect(0, 0, 31, FLOOR - 1)
    shape(s, lump, green, (1, 2, 3), cuts=(0.4, 0.8))
    return s


def gnat(s, x, y):
    """Somebody small who came too near."""
    s.put(s.px((x, y), (x + 1, y)) & ~s.alpha, K.INK)
    s.put(s.px((x, y - 1)) & ~s.alpha, K.STONE[4])


def deaths():
    """It chokes on its own venom: one swallow too many goes down, comes up again and bursts the throat; then the
    sap goes out of it from the head down, and the bud folds shut on the floor."""
    a = spit(11.4, 13.6, -24, opn=0.9, sac=0.3, eye="wide", crest=34, fold=0.3, leaves=(1.4, -0.6), stem=-2.0)
    b = spit(13.0, 13.4, -12, opn=-0.4, sac=0.8, hot=2, eye="wide", crest=10, fold=0.6, leaves=(2.0, 1.4), stem=-2.4, gulp=0.55)
    c = spit(13.4, 11.4, -4, 1.06, 1.06, opn=-0.5, sac=1.35, hot=3, eye="shut", crest=-16, fold=0.2, leaves=(2.6, 2.4), stem=-1.0)
    d = spit(15.6, 12.4, 14, opn=0.9, sac=0.0, hot=2, eye="shut", crest=-30, leaves=(-0.8, -0.8), stem=0.4, drool=2)
    x, y = 21, 20
    for dx, dy, n, t in ((-6, 1, 2, 4), (-3, -4, 2, 5), (4, -5, 2, 4), (8, 0, 2, 4), (6, 5, 1, 3), (-5, 6, 1, 3), (1, 7, 2, 4)):
        d.put(d.rect(x + dx, y + dy, x + dx + n - 1, y + dy + n - 1), V[t])
    e = spit(17.6, 16.6, 36, opn=0.3, sac=0.0, eye="shut", crest=-44, leaves=(-0.6, -1), stem=-0.4, drool=3)
    f = spit(17.4, 20.4, 48, 0.96, 0.96, opn=0.25, sac=0.0, eye="shut", crest=-64, leaves=(-1, -1), stem=-3.4, dead=1, drool=2)
    g = spit(17.0, 22.4, 42, 0.94, 0.92, opn=0.1, sac=0.0, eye="shut", crest=-30, leaves=(-0.4, -0.6), stem=-4.0, dead=1)
    h = spit(16.0, 24.4, 26, 0.96, 0.78, opn=0.0, sac=0.0, eye="shut", crest=-52, leaves=(-1.4, -1.0), stem=-4.0, dead=1)
    k = spit(15.6, 25.0, 20, 0.96, 0.70, opn=-0.1, sac=0.0, eye="shut", crest=-40, leaves=(-1.4, -1.4), stem=-4.0, dead=1)
    return [a, b, c, d, e, f, g, h, k]


def frames():
    idle = [spit(),
            spit(hx=14.2, hy=12.2, deg=0.5, crest=-3, sac=0.38, leaves=(0.2, 0)),
            spit(hx=14.4, hy=12.6, deg=1.5, crest=-4, sac=0.45, leaves=(0.5, 0.2)),
            spit(hx=14.8, hy=13.0, deg=3, crest=0, sac=0.52, leaves=(0.6, 0.4)),
            spit(hx=14.8, hy=13.0, deg=3, crest=4, sac=0.52, leaves=(0.6, 0.6)),
            spit(hx=14.6, hy=12.6, deg=2, crest=7, sac=0.45, leaves=(0.3, 0.6)),
            spit(hx=14.2, hy=12.0, deg=0.5, crest=5, sac=0.38, leaves=(0.1, 0.3)),
            spit(hx=13.8, hy=11.8, deg=-1, crest=2, sac=0.33)]
    # A gnat. It squints, it waits, it has it; and down it goes, all the way to the root.
    idle_look = [spit(hx=13.6, hy=11.6, deg=-6, eye="wide", crest=6, sac=0.3),
                 spit(hx=13.0, hy=12.0, deg=-10, eye="narrow", crest=10, sac=0.3, leaves=(0.4, 0)),
                 spit(hx=12.0, hy=13.0, deg=-14, eye="narrow", opn=0.25, crest=4, sac=0.2, leaves=(0.9, 0.6), stem=-2.4, drool=1),
                 spit(hx=11.6, hy=13.2, deg=-14, eye="narrow", opn=0.5, crest=0, sac=0.15, leaves=(1.1, 0.8), stem=-2.8, drool=2),
                 spit(hx=17.4, hy=11.0, deg=-12, sx=1.06, eye="wide", opn=0.9, crest=24, sac=0.0, leaves=(-0.6, -0.6), stem=1.0),
                 spit(hx=17.0, hy=11.6, deg=-6, eye="shut", opn=-0.4, crest=30, sac=0.1, leaves=(-0.4, -0.2), stem=0.6),
                 spit(hx=14.4, hy=10.6, deg=-20, eye="shut", opn=-0.4, crest=8, sac=0.8, leaves=(0.4, 0.2)),
                 spit(hx=14.0, hy=11.0, deg=-10, eye="shut", opn=-0.2, crest=-6, sac=0.3, leaves=(0.2, 0.2), gulp=0.8),
                 spit(hx=14.0, hy=12.0, deg=-2, eye="shut", opn=-0.1, crest=-6, sac=0.3, leaves=(0.4, 0.4), gulp=0.45),
                 spit(hx=14.4, hy=13.0, deg=4, eye="open", opn=0.2, crest=4, sac=0.35, leaves=(1.6, 1.4), gulp=0.12),
                 spit(hx=14.4, hy=12.6, deg=2, crest=6, sac=0.35, leaves=(0.2, 0.2))]
    for i, (x, y) in enumerate(((28, 8), (29, 5), (27, 7), (28, 9))):
        gnat(idle_look[i], x, y)
    # The stalk twists and the head follows, low, over its own leaves.
    turn = [mirrored(spit(15.6, 14.4, 10, 0.92, 1.0, opn=-0.1, crest=-14, leaves=(0.4, 1.0), stem=0.4), 24),
            mirrored(spit(15.0, 15.4, 14, 0.62, 1.0, opn=-0.3, eye="shut", crest=-20, leaves=(0.8, 0.8), stem=0.0), 24),
            spit(14.6, 14.6, 4, 0.7, 1.0, opn=-0.2, eye="narrow", crest=22, leaves=(1.0, 0.4), stem=-0.4),
            spit(15.6, 12.4, 2, 1.04, 1.0, crest=18, leaves=(0.2, 0.6), stem=0.0)]
    notice = [spit(hx=14.4, hy=13.8, deg=6, opn=-0.3, eye="shut", crest=-14, fold=0.6, sac=0.3, leaves=(0.6, 0.6)),
              spit(hx=13.4, hy=9.6, deg=-12, opn=0.3, eye="wide", crest=-34, sac=0.2, leaves=(2.0, 1.8), stem=-0.4),
              spit(hx=13.6, hy=10.2, deg=-8, opn=0.4, eye="wide", crest=-26, sac=0.25, leaves=(1.6, 1.4), stem=-0.6, drool=1),
              spit(hx=15.0, hy=12.2, deg=4, opn=0.2, eye="narrow", crest=8, sac=0.4, leaves=(0.4, 0.4), drool=2)]
    # Venom comes up the stalk in gulps; the head goes back until it nearly lies in its own leaves.
    windup = [spit(14.0, 13.4, -2, opn=-0.2, sac=0.45, hot=1, eye="narrow", crest=6, leaves=(0.6, 0.6), stem=-1.6, gulp=0.1),
              spit(12.4, 13.8, -10, opn=-0.35, sac=0.62, hot=2, eye="narrow", crest=-6, fold=0.3, leaves=(1.2, 1.2), stem=-2.8, gulp=0.4),
              spit(11.0, 14.4, -18, opn=-0.45, sac=0.8, hot=2, eye="narrow", crest=-16, fold=0.6, leaves=(1.8, 1.8), stem=-4.0, gulp=0.7),
              spit(9.6, 15.0, -26, 1.0, 1.02, opn=-0.5, sac=1.0, hot=2, eye="narrow", crest=-22, fold=0.8, leaves=(2.6, 2.4), stem=-5.0, gulp=0.3),
              spit(8.8, 15.4, -31, 1.0, 1.04, opn=-0.5, sac=1.2, hot=3, eye="hot", crest=-26, fold=1.0, leaves=(3.0, 2.8), stem=-5.6, gulp=0.7),
              spit(8.4, 15.6, -34, 1.02, 1.06, opn=-0.5, sac=1.35, hot=3, eye="hot", crest=-28, fold=1.0, leaves=(3.4, 3.2), stem=-6.0)]
    attack = [spit(13.0, 10.8, -20, 1.06, 1.0, opn=-0.4, sac=0.9, hot=3, eye="hot", crest=18, fold=0.6, leaves=(1.0, 1.0), stem=-2.0),
              spit(18.0, 10.4, -6, 1.10, 0.96, opn=-0.1, sac=0.5, hot=3, eye="hot", crest=34, fold=0.2, leaves=(-0.4, -0.4), stem=1.0),
              spit(19.0, 12.8, 8, 1.12, 0.92, opn=0.5, sac=0.15, hot=3, eye="hot", crest=34, leaves=(-1, -1), stem=2.0),
              spit(17.8, 14.0, 4, 1.06, 0.94, opn=1.2, sac=0.0, hot=3, eye="wide", crest=18, leaves=(-1, -1), stem=1.6, spray=4),
              spit(14.2, 12.0, -14, opn=0.9, sac=0.0, hot=2, eye="wide", crest=-16, leaves=(1.6, 0.6), stem=-1.4, drool=1),
              spit(12.0, 13.2, -14, opn=0.55, sac=0.08, eye="narrow", crest=-24, leaves=(1.6, 0.8), stem=-2.6, drool=2),
              spit(14.8, 13.8, 6, opn=0.3, sac=0.15, eye="narrow", crest=16, leaves=(0.2, 1.2), stem=-0.4, drool=3),
              spit(15.0, 13.0, 5, opn=0.15, sac=0.22, eye="narrow", crest=14, leaves=(0, 0.6), stem=-0.4, drool=1),
              spit(14.2, 12.2, 1, sac=0.3, crest=-5, leaves=(0.4, 0.2))]
    # Nothing uproots it: it bends, and comes back further than it was.
    flinch = [spit(10.6, 14.2, -28, 0.96, 1.0, opn=0.6, sac=0.2, eye="shut", crest=36, fold=0.4, leaves=(0.6, -0.8), stem=-2.4),
              spit(12.6, 13.0, -14, opn=0.2, sac=0.25, eye="shut", crest=6, fold=0.4, leaves=(0.8, 0.4), stem=-1.8),
              spit(15.8, 13.2, 8, opn=-0.1, sac=0.35, eye="narrow", crest=-16, leaves=(0.0, 0.8), stem=-0.2)]
    rows = {"idle": idle, "idle_look": idle_look, "turn": turn, "notice": notice, "windup": windup, "attack": attack,
            "flinch": flinch, "death": deaths()}
    for fs in rows.values():
        for f in fs:
            f.rgba[FLOOR + 1 + SPR.at[1]:] = 0
            tidy(f, (*E, *V[3:], K.INK, K.STONE[4]))
    return rows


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
