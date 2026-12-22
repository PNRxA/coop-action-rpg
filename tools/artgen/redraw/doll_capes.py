"""Back pieces: cloaks and mantles (hung on a `Cloth`) and things strapped to the back (`Art` grids
that lean with the torso). All of it lies behind the body, which hides x > -4 of the torso frame."""
from __future__ import annotations

import raster as R
from redraw import doll_kit as D
from redraw.doll_cloth import Cloth
from redraw.doll_kit import SECONDARY, TRIM, Art

BACK = -1


# --- cloaks ----------------------------------------------------------------------------------
def neck(c, rx=4.3, ry=2.0):
    """The cloth gathered around the shoulders."""
    return c.F.ell(-1.0, -7.0, rx, ry)


def cloak(cv, c, base=3, planes=None, grow=None):
    """Cloth and shoulders in one shape with the usual folds."""
    m = c.mask | neck(c)
    m = m if grow is None else m | grow
    cv.part(m, BACK, base, (c.folds() if planes is None else planes) + [(c.F.ell(-1.0, -7.4, 4.0, 1.2), 4)])
    return m


def border(m, n=2):
    """The pixels of m within n of its edge."""
    e = m
    for _ in range(n):
        e = R.erode(e)
    return m & ~e


def rows(cv, c, tiers, half, tip):
    """Overlapping rows of feathers, the hem first and each row a tone lighter. tiers: [(l, [t, ...])]
    = how far down a row ends and where its feathers sit; half = half width, tip = how far the
    point sticks out."""
    for j, (l, ts) in enumerate(tiers):
        for t in ts:
            up = max(0.0, l - 0.42)
            f = c.shape((t - half, up), (t - half, l - 0.06), (t - half * 0.4, l + tip * 0.6), (t, l + tip),
                        (t + half * 0.6, l + tip * 0.4), (t + half, l - 0.08), (t + half, up))
            cv.part(R.clean(f), BACK, 4 if j else 3,
                    [(c.shape((t - half, l - 0.12), (t - half, up), (t, up), (t, l - 0.12)), 5 if j else 4)])


def tattered(sk, cv):
    c = Cloth(sk, hem=((0.0, 0.7), (0.20, 1.2), (0.34, -1.0), (0.55, 1.0), (0.70, -0.8), (0.86, 0.6), (1.0, -0.6)))
    cloak(cv, c)


def short_mantle(sk, cv):
    """Two stacked shoulder capes, the lower one with a stitched hem."""
    low = Cloth(sk, length=10.0, top=4.4, spread=4.4 - 3 * sk.pose.cape_lift, n=7, hem=((0, 0.2), (0.5, 0.9), (1, 0)))
    cv.part(low.mask, BACK, 3, [(low.strip(-0.1, 0.3), 4), (low.strip(0.4, 0.52), 2), (low.strip(-0.2, 1.2, 0.84), 2)])
    up = Cloth(sk, length=5.6, top=5.2 - 1.5 * sk.pose.cape_lift, spread=4.2 - 3 * sk.pose.cape_lift, n=6,
               hem=((0, 0.4), (0.5, 0.8), (1, 0)))
    cv.part(up.mask | neck(up, 5.0, 2.2), BACK, 4, [(up.strip(-0.2, 0.26), 5), (up.strip(0.42, 0.56, 0.3), 3)])


def long_scarf(sk, cv):
    """Two long striped tails with fringed ends, and the wrap they come from."""
    p = sk.pose
    for k, (at, ln, sw) in enumerate((((-4.2, -5.6), 11.0, 0.0), ((-5.4, -7.2), 16.0, 26.0))):
        c = Cloth(sk, length=ln, top=1.3, spread=0.9 + 2.3 * p.cape, at=at, n=10, swing=sw, stiff=0.0 if k else 0.4,
                  hem=((0, 1.2), (0.3, -0.4), (0.6, 1.4), (1, 0.4)))
        stripes = [(c.strip(-0.3, 1.3, a, a + 0.1), 2) for a in ((0.6, 0.8) if k else (0.7,))]
        cv.part(c.mask, BACK, 4, [(c.strip(0.62, 1.3), 3)] + stripes)
    F = D.torso_frame(sk)
    cv.part(F.ell(-2.8, -7.0, 4.6, 2.4), BACK, 4, [(F.ell(-3.4, -8.0, 3.6, 1.0), 5), (F.line((-7, -5.8), (1, -5.6)), 3)])


def feather_cape(sk, cv):
    c = Cloth(sk, length=12.6, top=3.6, spread=4.2 - 2 * sk.pose.cape_lift)
    rows(cv, c, ((1.0, (0.86, 0.60, 0.34, 0.08)), (0.66, (0.98, 0.72, 0.46, 0.18)), (0.34, (0.86, 0.56, 0.2))), 0.18, 0.14)
    cv.part(neck(c), BACK, 4)


def royal_mantle(sk, cv):
    """The broadest: a thick bumpy fur edge with dark tails, and a fur collar."""
    c = Cloth(sk, length=15.0, top=4.2, spread=5.4 - 2.4 * sk.pose.cape_lift - 3.0 * sk.pose.cape,
              hem=((0, -0.6), (0.3, 1.0), (0.7, 0.8), (1, -0.8)))
    fur = c.strip(-0.3, 1.3, 0.86) | c.strip(-0.3, 0.1)
    cv.part(c.mask | neck(c), BACK, 3, [(c.strip(0.17, 0.4), 4), (c.strip(0.5, 0.62), 2), (c.strip(0.62, 0.8), 4)])
    fur &= c.mask
    for t, l in ((0.05, 0.2), (0.04, 0.4), (0.03, 0.6), (0.04, 0.79), (0.10, 0.97), (0.32, 1.01), (0.52, 1.03), (0.70, 1.01), (0.87, 0.94)):
        fur |= D.disc(c.q(t, l), 1.7)
    fur[46:] = False
    cv.part(R.clean(fur), BACK, 6, [(D.edge(fur, 0, 1), 5), (D.edge(fur, 1, 0), 5)])
    for t, l in ((0.05, 0.5), (0.2, 0.96), (0.62, 0.96)):
        x, y = c.q(t, l)
        cv.tone(D.disc((x, y), 0.8, 1.1) & fur, 2)
    collar = c.F.blob([(-7.6, -5.8), (-7.4, -8.6), (-3, -9.6), (3, -9), (3, -5.4), (-3.4, -3.8)])
    cv.part(collar, BACK, 6, [(c.F.band(-5.6, -3), 5)])
    cv.tone(c.F.ell(-5.6, -6.6, 0.6, 1.2), 2)


def hood(cv, F, y=0.0, lining=SECONDARY):
    """A hood lying on the back: a full bag with its lined opening on top."""
    bag = F.blob([(-1, -9.4 + y), (-6.4, -9.6 + y), (-9.4, -7.4 + y), (-8.6, -4.4 + y), (-5.2, -2.6 + y), (-1, -4 + y)])
    cv.part(bag, BACK, 4, [(F.ell(-7.4, -7.0 + y, 1.6, 1.6), 5), (F.band(-5.0 + y, 0), 3)])
    with cv.channel(lining):
        cv.tone(F.poly([(-1, -10 + y), (-7.4, -10 + y), (-8.4, -8.4 + y), (-5, -7.4 + y), (-1, -7 + y)]), 3)


def lined(cv, c, m, t=0.66):
    """The lining: the inner side along the front edge."""
    with cv.channel(SECONDARY):
        cv.tone(m & c.strip(t, 1.4, 0.15), 3)
        cv.tone(m & c.strip(t, t + 0.12, 0.3), 4)


def clasp(cv, F, x, y):
    with cv.channel(TRIM):
        cv.part(F.ell(x, y, 1.6, 1.6), BACK, 4, [(F.ell(x + 0.4, y - 0.6, 0.8, 0.8), 6)])


def hooded_cloak(sk, cv):
    c = Cloth(sk, length=14.6, spread=3.6, hem=((0, 0.9), (0.4, 0.2), (1, -0.4)))
    m = cloak(cv, c)
    lined(cv, c, m)
    hood(cv, c.F)
    clasp(cv, c.F, -5.4, -2.4)


def half_cape(sk, cv):
    """Hangs from one shoulder: cut on the slant, long at the back, with a broad trimmed edge."""
    c = Cloth(sk, length=9.0, top=3.4, spread=3.4, at=(-2.6, -7.2), n=7, hem=((0, 5.0), (0.25, 3.2), (1, -3.6)))
    m = cloak(cv, c, 4, [(c.strip(-0.1, 0.2), 5), (c.strip(0.34, 0.5, 0.3), 3), (c.strip(0.7, 1.2), 3)])
    up = c.shape((-0.2, 0), (-0.2, 1.36), (0.0, 1.2), (0.25, 1.02), (1.0, 0.34), (1.0, 0))
    with cv.channel(TRIM):
        cv.tone(m & ~up, 4)
    clasp(cv, c.F, -5.6, -5.6)


def ember_hem(sk, cv):
    """Burnt to tongues; the torn edge still glows and sheds sparks."""
    c = Cloth(sk, length=15.0, spread=4.8, hem=((0, 2.8), (0.12, 1.6), (0.30, -3.6),
              (0.48, 1.6), (0.58, 1.0), (0.74, -3.4), (0.9, 1.0), (1, 0)))
    m = cloak(cv, c, 3, c.folds() + [(c.strip(-0.3, 1.3, 0.74), 2)])
    e = (m & ~R.shift(m, 0, -1) | m & ~R.shift(m, 1, 0) | m & ~R.shift(m, -1, 0)) & c.strip(-0.4, 1.4, 0.78)
    with cv.channel(TRIM, glow=True):
        cv.tone(e & ~R.shift(m, 0, -1) | m & c.shape((-0.4, 0.93), (1.4, 0.93), (1.4, 1.5), (-0.4, 1.5)), 5)
        cv.tone(m & c.shape((-0.4, 1.05), (1.4, 1.05), (1.4, 1.5), (-0.4, 1.5)), 6)
        for t, l in ((-0.16, 0.8), (0.30, 1.2)):
            x, y = c.q(t, l)
            cv.put(D.disc((x, min(44.0, y)), 0.8) & ~R.dilate(cv.drawn), D.T[5], BACK)


def fern_cloak(sk, cv):
    """Layers of long arching fronds with toothed edges."""
    c = Cloth(sk, length=12.0, top=3.2, spread=3.2)
    cv.part(c.mask | neck(c), BACK, 2)
    for t0, t1, l1, ch in ((0.9, 1.0, 1.1, None), (0.6, 0.62, 1.24, SECONDARY), (0.4, 0.24, 1.2, None),
                           (0.3, -0.1, 1.06, SECONDARY), (0.2, -0.34, 0.8, None), (0.5, 0.2, 0.62, SECONDARY)):
        a, b = c.q(t0, 0.0), c.q(t1, l1)
        k = c.q(t1 * 1.1 - 0.12, l1 * 0.45)
        pts = [D.lerp(D.lerp(a, k, i / 5), D.lerp(k, b, i / 5), i / 5) for i in range(6)]
        f, lit = D.none(), D.none()
        for i, (u, v) in enumerate(zip(pts, pts[1:])):
            dx, dy = v[0] - u[0], v[1] - u[1]
            ln = max(0.5, (dx * dx + dy * dy) ** 0.5)
            w = 3.1 - 0.5 * i
            n = (-dy / ln * w, dx / ln * w)
            f |= D.poly([u, (v[0] + n[0], v[1] + n[1]), v, (v[0] - n[0], v[1] - n[1])]) | D.cap(u, v, 0.7)
            lit |= D.poly([u, (v[0] + n[0], v[1] + n[1]), v])
        f[46:] = False
        with cv.channel(ch):
            cv.part(f, BACK, 3, [(lit, 5 if ch is None else 4)])


def twinlock_mantle(sk, cv):
    """A broad mantle split in two tails; one big lock closes it at the shoulder, its twin hangs
    from the hem on a short chain."""
    c = Cloth(sk, length=11.0, top=4.4, spread=4.6, n=8, hem=((0, 0.6), (0.2, 1.8), (0.42, -3.6), (0.62, 1.6), (1, 0)))
    m = cloak(cv, c, 3, [(c.strip(-0.1, 0.24), 4), (c.strip(0.36, 0.46, 0.2), 2), (c.strip(0.46, 0.6), 4)])
    with cv.channel(SECONDARY):
        cv.tone(m & (c.strip(0.7, 1.4, 0.2) | c.strip(0.34, 0.46, 0.55)), 3)
    with cv.channel(TRIM):
        cv.tone(m & c.strip(-0.3, 1.3, 0.6) & ~R.shift(m, 0, -1), 4)
    x, y = c.q(0.16, 1.1)
    D.draw(cv, LOCK, D.Frame((x + 3.0, min(45.0, y + 4.5)), 0), BACK)
    x, y = c.F.p(-6.4, -5.0)
    D.draw(cv, LOCK, D.Frame((x + 3.0, y + 3.0), 0), BACK)


def fathom_cloak(sk, cv):
    """Heavy and floor-long, with a hood; the back is marked like a sounding line, glowing."""
    c = Cloth(sk, length=15.4, top=3.6, spread=5.0, stiff=0.12, hem=((0, 0.6), (0.25, -0.6), (0.5, 0.6), (0.75, -0.6), (1, 0.2)))
    m = cloak(cv, c, 3, [(c.strip(0.42, 0.54, 0.3), 2), (c.strip(0.54, 0.68, 0.2), 4)])
    lined(cv, c, m, 0.74)
    with cv.channel(TRIM, glow=True):
        cv.tone(m & ~R.shift(m, 0, -1) & c.strip(-0.4, 1.4, 0.84), 6)
        for i, l in enumerate((0.40, 0.58, 0.76)):
            cv.tone(D.line(c.q(-0.02, l), c.q((0.18, 0.40)[i % 2], l)), (5, 6)[i % 2])
    hood(cv, c.F)
    clasp(cv, c.F, -5.4, -2.4)


def ray_wing(sk, cv):
    """A ray on the back: one broad pointed wing, a lobed hem and a whip of a tail."""
    p = sk.pose
    c = Cloth(sk, length=13.0, top=3.4, spread=3.2)
    x, y = c.q(0.45, 0.8)
    tail, t = [(x, y)], D.none()
    for a, ln, r in ((-28, 5.0, 1.5), (-52, 4.5, 1.1), (-74, 4.5, 0.8), (-84, 3.5, 0.6)):
        d = D.direction(a - 26 * p.cape - 50 * p.cape_lift)
        x, y = max(3.0, x + d[0] * ln), min(44.6, y + d[1] * ln)
        t |= D.cap(tail[-1], (x, y), r)
        tail.append((x, y))
    cv.part(t, BACK, 3)
    m = c.shape((1.0, 0.0), (0.2, -0.04), (-0.16, 0.14), (-0.62, 0.50), (-0.90, 0.92), (-0.36, 0.76), (0.0, 0.86),
                (0.28, 1.06), (0.5, 0.96), (0.8, 1.04), (1.0, 0.9))
    m = R.clean(m | neck(c))
    cv.part(m, BACK, 3, [(c.shape((0.1, 0.0), (-0.3, 0.26), (-0.6, 0.62), (0.0, 0.56), (0.3, 0.2)), 4),
                       (c.strip(0.42, 0.56, 0.2), 2), (c.strip(0.8, 1.2), 2)])
    with cv.channel(TRIM, glow=True):
        cv.tone(m & ~R.shift(m, 0, -1) & c.shape((-1.2, 0.46), (1.4, 0.5), (1.4, 1.4), (-1.2, 1.4)), 6)
        cv.tone(t & ~m & D.disc(tail[-1], 2.6), 6)
        for q in ((0.12, 0.30), (-0.04, 0.44), (-0.22, 0.56)):
            cv.tone(D.disc(c.q(*q), 0.8), 5)


def prayer_cloth(sk, cv):
    """A long cloak of three overlapping prayer cloths of uneven length, each with a broad trimmed
    end: they hang together at rest and part in the wind."""
    p = sk.pose
    wind = min(1.0, max(0.0, p.cape - 0.2) * 1.6 + max(0.0, p.cape_lift))
    for k, (x, ln, swing, stiff, end) in enumerate((
            (0.6, 12.6, -3, 0.62, 0.6), (-1.8, 15.6, 4, 0.30, -0.8), (-4.0, 13.4, 13, -0.08, 0.8))):
        c = Cloth(sk, length=ln, top=1.9, spread=0.9 + 1.4 * wind, at=(x, -7.0), n=10, swing=swing, stiff=stiff * wind,
                  hem=((0, 0.6 + end), (0.5, 0.2), (1, 0.6 - end)))
        t = 3 + k % 2
        cv.part(c.mask, BACK, t, [(c.strip(-0.3, 0.34, 0.1), t + 1), (c.strip(0.8, 1.3), t - 1)])
        with cv.channel(TRIM):
            band = c.mask & c.strip(-0.4, 1.4, 0.76)
            cv.tone(band, 4)
            cv.tone(band & c.strip(-0.4, 1.4, 0.76, 0.84), 2)
    F = D.torso_frame(sk)
    cv.part(F.ell(-1.4, -7.2, 4.6, 2.0), BACK, 4, [(F.ell(-1.4, -7.8, 4.2, 1.0), 5)])
    clasp(cv, F, -5.2, -5.6)


# --- strapped to the back --------------------------------------------------------------------
def grid(text):
    """An `Art` whose origin is its lower right corner (the corner by the hips)."""
    r = text.strip("\n").split("\n")
    return Art(r, max(map(len, r)), len(r))


def strap(cv, sk, art, at=(-3.0, 1.0), tilt=0.0):
    """Draws an `Art` in the torso frame, its origin at `at`, turned by tilt; nudged whole where a
    deep pose would push it out of the cell."""
    F = D.torso_frame(sk)
    fr = D.Frame(F.p(*at), F.deg + tilt)
    cells = art.cells if abs(fr.deg) < 9 else D._turn(art.cells, fr.deg)
    x, y = (sorted(int(fr.o[i] // 1) + q[i] for q in cells) for i in (0, 1))
    fr.o = (fr.o[0] + max(0, 2 - x[0]) - max(0, x[-1] - 45), fr.o[1] + max(0, 2 - y[0]) - max(0, y[-1] - 45))
    D.draw(cv, art, fr, BACK)
    return fr


LOCK = grid("""
.BDDB.
.B..B.
DEEEDC
DEaaDC
DDaaDC
CCCCCB""")

TRAVEL = grid("""
...ddddddd.
.ddeeeeeddd
ddeeeeeeddd
cddddDDdddd
cddddDEdddd
ccccCDEcccc
.3344DE4444
33444444444
33222222444
33255544244
33244444244
.3233332333
..22222222.""")

BEDPACK = grid("""
.44444444
444444444
344B44B44
344B44B44
334B43B33
.33B33B3.""")
BEDROLL = grid("""
..ddeed...
.deeeeedd.
deebbbbedd
debddddbed
debdbbdbed
debdbddbed
cedbbbbded
.cddddddd.
..ccdddc..""")

QUIVER = grid("""
.d......d..
ded..d.ded.
ded.dedded.
dcd.deddcd.
.c..dcd.c..
.B...c..B..
.B...B..B..
.B...B..B..
.DDDDDDDDD.
.DEEEEEEDC.
..45554443.
..45444443.
..45444443.
..45444443.
..45444443.
..DEEEDDDC.
..45444433.
..45444433.
...444433..
....333....""")

MAPTUBE = grid("""
..deeeed..
.deccbedd.
.dedbdedd.
.dddddddc.
DEEEEEDDDC
DDDDDDDDCC
.45554443.
.45554443.
.45554443.
.CDDDDDDC.
.45554443.
.45554443.
.45554443.
DEEEEEDDDC
DDDDDDDDCC
.CCCCCCCC.""")

MOTH_FORE = grid("""
..cdddd........
.cdeeeedddd....
cde4444444edd..
de44444444444d.
de445CBBC55444d
cd45CB**BC55444
.d44B****B55544
.cd4CB**BC44444
..d44CBBC444443
..cd4444444433.
...cdd44443333.
.....ccdd3333..
........ccdd...""")
MOTH_HIND = grid("""
.....444444
..cd4444444
.cd4C**C433
.de4C**C33.
.cd4444333.
..cdd3333..
....ccdc...""")
GLOAM_FORE = grid("""
...dd...........
..d33d..........
..d333d.........
.d33333d........
.d333333d.......
d33B**B3cd......
d33B**B33cd.....
cd3333333c3d....
.d33333333c3d...
.cd3333333c33d..
d33333333c3344d.
d3B**B333c33444d
cd3**33333c34444
.d333d33333c4444
.cd3dccd3333c444
..dd...d33333333
.......cd3dd333.
........cd.cdd..""")
GLOAM_HIND = grid("""
.....d333333
...dd3333332
..d33c33332.
.d33B**B32..
cd333**332..
d33d3333dc..
d3dcd3dc....
d3d.ddc.....
d3d.........
.d3d........
..dd........""")

SHELL = grid("""
....455554...
..4555555554.
.4555bbbbb554
45554b555bb54
4554b55555b44
455b455b55b44
455b45b55bb44
445b45bbbb444
444b444444443
3444bb44444bb
.34444bbbbbb3
..3344444433.
....333333...""")

ORE_LOAD = grid("""
.....cdd......
....cdeed.....
...cd**eddcc..
.ccc+**ddcedc.
cdeedcdddc**dc
cdddddccdc+*dc
bcddddcbbccccb""")
BASKET = grid("""
5555555555555
4344344344343
.434434434434
.434434434434
.DDDDDDDDDDDD
..43443443443
..43443443443
..33333333333
...222222222.""")

SACK = grid("""
....4444444
..445555444
.4455555444
.44bbbbb444
44bdeedb444
44bdeddb443
44bddddb433
444bbbb4433
34444444333
.3344433333
..22222222.""")
LID = grid("""
...DEED...
.DEEEEEDD.
.EEDDDDED.
DEDDCCDDED
DEDCFFCDED
DDDCFFCDDC
DDDDCCDDDC
.DDDDDDDC.
.CDDDDDCC.
...CCCC...""")
SPOON = grid("""
.eeed.
eeeddd
eeddcd
dddddd
.dddc.
..dc..
..dc..
..dc..
..dc..
..dc..
..dc..
..dc..""")
COG = grid("""
.ddd.
deddc
db.bc
dcccc
.ccc.""")

BOILER = grid("""
..444444444
.4555555444
44555554444
C5CC5CC5CC5
44bbbbbb444
44b&@@&b444
44b@@@@b443
44b@@@@b433
44bbbbbb433
33444433333
.3333333333
..22222222.""")
STACK = grid("""
.DEEEEED.
DEEEEEEDC
.CCCCCCB.
..DEEDC..
..DEEDC..
..DEEDC..
.DEEEDDC.
..DEEDC..
..DEEDC..
..DEEDC..
..DEEDC..""")

LAMP = Art("""
...DD...
..D..D..
.DDEEDC.
DEEEEDDC
.D&@@&C.
.D@@@@C.
.D@@@@C.
.D&@@&C.
DDEEEDDC
.CCCCCC.""", 4, 0)

STAR = ("..d..", ".eed.", "deedd", ".edd.", "..d..")


def travel_pack(sk, cv):
    strap(cv, sk, TRAVEL, (-3.0, 2.0))


def bedroll_pack(sk, cv):
    strap(cv, sk, BEDPACK, (-3.0, 2.0))
    strap(cv, sk, BEDROLL, (-5.0, -3.4))


def quiver(sk, cv):
    strap(cv, sk, QUIVER, (-0.4, 1.6), -27)


def map_tube(sk, cv):
    strap(cv, sk, MAPTUBE, (0.6, -0.6), -50)


def flap(sk):
    """How far the wings are raised, in degrees: they beat with the air under the hair."""
    p = sk.pose
    return max(-14.0, min(30.0, 7.0 * p.hair[1] + 10.0 * p.cape_lift))


def moth_wings(sk, cv):
    a = flap(sk)
    strap(cv, sk, MOTH_HIND, (-3.0, 4.0), -a * 0.4)
    strap(cv, sk, MOTH_FORE, (-3.0, -2.0), a)


def gloam_wings(sk, cv):
    a = flap(sk)
    strap(cv, sk, GLOAM_HIND, (-3.0, 7.0), -a * 0.4)
    strap(cv, sk, GLOAM_FORE, (-3.0, -2.0), a)


def shell_pack(sk, cv):
    strap(cv, sk, SHELL, (-3.0, 2.0))


def ore_pack(sk, cv):
    strap(cv, sk, ORE_LOAD, (-2.6, -7.6))
    strap(cv, sk, BASKET, (-3.0, 2.0))


def junk_pack(sk, cv):
    p = sk.pose
    strap(cv, sk, SPOON, (-5.4, -6.6), -40)
    strap(cv, sk, SACK, (-3.0, 1.6))
    strap(cv, sk, COG, (-9.0 - 2 * p.cape, -5.6))
    strap(cv, sk, LID, (-7.6, 4.0))


def chimney_pack(sk, cv):
    p = sk.pose
    fr = strap(cv, sk, STACK, (-6.0, -8.6), -6)
    strap(cv, sk, BOILER, (-3.0, 2.0))
    with cv.channel(SECONDARY, glow=True):
        for k, (y, r) in enumerate(((-13.6, 1.5), (-17.0, 1.0))):
            x, y = fr.p(-4.5, y)
            m = D.disc((max(3, int(x - (k + 1) * (0.6 + 2.6 * p.cape))), max(3, int(y))), r)
            cv.put(m & ~cv.drawn, D.T[5 + k % 2], BACK)


def geode_shards(sk, cv):
    """Crystals that burst from a knot of dark rock."""
    F = D.torso_frame(sk)
    for x, y, a, ln, w in ((-4.0, 0.0, -124, 9.0, 1.7), (-4.0, -5.0, -40, 14.5, 2.0),
                           (-4.0, -1.6, -96, 11.5, 2.0), (-4.0, -3.6, -64, 15.5, 2.7)):
        f = D.Frame(F.p(x, y), F.deg + a)
        m = f.poly([(-w, 0), (-w, -ln + 3.2), (0.0, -ln), (w, -ln + 4.2), (w, 0)])
        m[46:] = False
        with cv.channel(glow=True):
            cv.part(m, BACK, 4, [(f.poly([(-w, 0), (-w, -ln + 3.2), (0.0, -ln), (0.0, 0)]), 6 if a > -80 else 5),
                                 (f.poly([(w * 0.5, 0), (w * 0.5, -ln + 3), (w * 2, -ln + 3), (w * 2, 0)]), 3)])
    rock = F.blob([(-2, -8), (-6, -7.4), (-7.6, -4), (-7.2, -0.4), (-5, 2), (-2, 2)])
    rock[46:] = False
    cv.part(rock, BACK, 2, [(F.poly([(-2, -8), (-6, -8), (-7, -4), (-4, -3)]), 3)])


def pole(cv, a, b):
    m = D.line(a, b)
    m |= R.shift(m, 1, 0) if abs(a[1] - b[1]) > abs(a[0] - b[0]) else R.shift(m, 0, 1)
    m[46:] = False
    cv.part(m, BACK, 4, [(D.edge(m, 1, 0), 3)])


def lantern_pole(sk, cv):
    F, p = D.torso_frame(sk), sk.pose
    f = D.Frame(F.p(-3.0, 2.0), F.deg * 0.6 - 20)
    top = f.p(0, -22.5)
    hook = (top[0] - 4.6, top[1] + 0.6)
    with cv.channel(SECONDARY):
        pole(cv, f.p(0, 0), top)
    with cv.channel(TRIM):
        pole(cv, (top[0] + 1, top[1]), hook)
    x = max(6.5, hook[0] - 3.0 * p.cape * p.cape)
    D.draw(cv, LAMP, D.Frame((x, min(34.0, max(2.5, hook[1] + 1.0))), 0), BACK)


def warden_banner(sk, cv):
    """A swallow-tailed banner that flies from its pole."""
    F, p = D.torso_frame(sk), sk.pose
    f = D.Frame(F.p(-4.0, 3.0), F.deg * 0.5 - 10)
    top = f.p(0, -26.0)
    top = (max(17.0, top[0]), max(4.5, top[1]))
    cells = {}
    for i in range(13):
        dy = int(round(i * 0.45 * (1 - p.cape) - 0.25 * i * p.cape_lift + (1.0 + p.cape) * D.K.sin(i * 0.7 + 3 * p.hair[0])))
        cut = max(0, i - 8)
        for y in range(11):
            if abs(y - 5) < cut:
                continue
            ch = "B" if y in (0, 10) else "5" if i in (3, 4) else "3" if i in (7, 8) else "4"
            if 3 <= y <= 7 and 3 <= i <= 7 and STAR[y - 3][7 - i] != ".":
                ch = STAR[y - 3][7 - i]
            cells[-i - 1, y + dy] = "D" if ch == "B" else ch
    with cv.channel(TRIM):
        pole(cv, f.p(0, 0), top)
        cv.part(D.disc((top[0], top[1] - 0.6), 1.3, 1.9), BACK, 5)
    D.draw(cv, Art.of(cells), D.Frame((top[0], top[1] + 2.5), 0), BACK)


CAPE = [
    ("Short Mantle", short_mantle), ("Tattered Cloak", tattered), ("Long Scarf", long_scarf),
    ("Feather Cape", feather_cape), ("Royal Mantle", royal_mantle), ("Hooded Cloak", hooded_cloak),
    ("Half Cape", half_cape), ("Travel Pack", travel_pack), ("Quiver", quiver), ("Moth Wings", moth_wings),
    ("Lantern on a Pole", lantern_pole), ("Bedroll Pack", bedroll_pack), ("Geode Shards", geode_shards),
    ("Chimney Pack", chimney_pack), ("Ember-Hem Cloak", ember_hem), ("Fern Cloak", fern_cloak),
    ("Ore Pack", ore_pack), ("Junk Pack", junk_pack), ("Map Tube", map_tube), ("Warden Banner", warden_banner),
    ("Gloam Wings", gloam_wings), ("Snail-Shell Pack", shell_pack), ("Prayer-Cloth Streamer", prayer_cloth),
    ("Ray-Wing Cloak", ray_wing), ("Fathom Cloak", fathom_cloak), ("Twinlock Mantle", twinlock_mantle),
]
