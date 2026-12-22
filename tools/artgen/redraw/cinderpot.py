"""Cinderpot (32x32): a grumpy clay kiln that waddles about and lobs its own coals.

Big shape: a fat, lopsided fired-clay pot. Medium: a thick bent mortar spout that aims up and
forward. Accent: the fire, seen through two angry slits, a grated firebox grin and the spout. The
rear shoulder carries a lid that rattles with the pressure; an iron band is the furrowed brow.

A frame is one call of `kiln`: the pot is drawn in its own frame (foot of the pot, tilt, squash),
the spout is a tube from the pot's shoulder to `mouth`, which is given in cell pixels because the
bombs leave there: pixel (20, 11).
"""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.bloomspitter import tidy
from redraw.cinder_kit import CLAY as C, IRON as I

CELL = 32
FLOOR = 30                      # the floor starts below row 30: outline on 30, clay down to 29
E = K.EMBER
HOT = {"a": E[2], "o": E[3], "y": E[4], "w": K.hx("fff09e"), "k": C[0]}     # w: yellow enough for the glow overlay

# The face, 10 wide: slits under the brow, the grated grin below. One list per mood.
FACE = {
    "calm": ("oo....ooo.",
             ".yo..oyy..",
             "..........",
             "..kkkkkk..",
             ".kokokook."),
    "blink": ("..........",
              ".kk..kkk..",
              "..........",
              "..kkkkkk..",
              ".kokokook."),
    "amber": ("oo....ooo.",
              "yyo..oyyy.",
              ".oo..oyo..",
              "..kkkkkkk.",
              ".kykykyyk."),
    "bright": ("yo....ooy.",
               "wyo..oyww.",
               ".yy..yyo..",
               ".kkkkkkkk.",
               "kykykykyyk",
               "kykykykyyk"),
    "white": ("wy....yyw.",
              "wwy..yww..",
              ".wy..yyy..",
              ".kkkkkkkk.",
              "kwkwkwkwwk",
              "kwkwkwkwwk"),
    "shut": ("k......k..",
             ".kk..kk...",
             "k......k..",
             "...kkkk...",
             "..kaakak.."),
}

# The spout's mouth, hand-placed for three directions of the bore: (steepest aim, pixel of its middle,
# art). l / m / d: lip and collar, b / B: the bore and its heart.
MUZZLES = ((-57, (5, 3), ("..lll.....",
                          ".lbbbll...",
                          "mlbBBbbl..",
                          "mmlbBBBbl.",
                          "dmmlbbBBbl",
                          ".dmmmlbbbl",
                          "..ddmmmlll",
                          "....ddmmm.",
                          "......dd..")),
           (-73, (5, 2), ("..llll....",
                          ".lbbbbll..",
                          "lbbBBBbbl.",
                          "mlbbBBBbbl",
                          "mmllbbbbbl",
                          "dmmmmllll.",
                          ".ddmmmmmm.",
                          "...ddddd..")),
           (-90, (6, 2), (".llllllll..",
                          "lbbbbbbbbl.",
                          "lbbBBBBBbbl",
                          "mllbbbbbbbl",
                          "mmmllllllm.",
                          "dmmmmmmmmm.",
                          ".dddmmmmd..")))
BORE = ((C[0], E[1]), (E[2], E[3]), (E[3], E[4]), (E[4], E[5]))


def part(s, m, ramp, tones, cuts=None, line=0, light=None):
    """Ink towards the outside, the ramp's darkest tone where it overlaps the pot."""
    m = m & s.rect(2, 1, 29, FLOOR - 1)
    ring = R.dilate(m) & ~m
    was = s.alpha
    s.put(ring & ~was, K.INK)
    s.put(ring & was, ramp[line])
    s.solid(m, ramp, tones=tones, cuts=cuts, outline=None, light=light)
    return m


def foot(s, x, lift, near, toe=0.0):
    """A stubby clay boot, 7 wide. x: its middle, toe: how far the tip points up (heel down)."""
    y = FLOOR - lift
    m = s.poly([(x - 3.0, y - 5), (x + 1.8, y - 5), (x + 2.0, y - 3.0 - toe * 0.4), (x + 4.0, y - 2.2 - toe), (x + 4.0, y - toe), (x + 1, y), (x - 3.0, y)])
    part(s, m, C, (1, 2, 3) if near else (1, 2), cuts=(0.24, 0.62) if near else (0.62,))


def spout(s, root, mouth, deg, r=3.2, bend=1.6, heat=0, bulge=0.0):
    """The mortar. deg: direction of the bore (-90 = straight up). heat 0..3 climbs the tube."""
    dx, dy = K.polar(0, 0, 1, deg)
    nx, ny = -dy, dx                                         # across the bore, towards the front
    mx, my = mouth
    neck = (mx - dx * 3.0, my - dy * 3.0)
    mid = ((root[0] + neck[0]) / 2 - nx * bend, (root[1] + neck[1]) / 2 - ny * bend)
    pts = K.spline([root, mid, neck, (mx - dx, my - dy)], closed=False, steps=4)
    tube = s.limb(pts, r + 0.4 + bulge, r)
    part(s, tube, C, (1, 2, 3, 4), cuts=(0.16, 0.40, 0.90))
    if heat:                                                 # the clay glows from below
        n = 3 + heat * 3
        s.put(s.limb(pts[:n], r - 0.8, r - 1.6 + heat * 0.3) & tube, E[2])
        if heat > 1:
            s.put(s.limb(pts[:n], r - 1.7, r - 2.6 + heat * 0.3) & tube, E[3])
        if heat > 2:
            s.put(s.limb(pts[:n], r - 2.5, r - 2.6) & tube, E[4])

    _, (ox, oy), art = next(z for z in MUZZLES if deg >= z[0])
    x, y = round(mx) - ox, round(my) - oy
    m = s.px(*[(x + i, y + j) for j, row in enumerate(art) for i, ch in enumerate(row) if ch != "."])
    s.put(R.dilate(m) & ~m & ~s.alpha, K.INK)
    s.put(R.dilate(m) & ~m & tube, C[0])
    s.stamp(art, x, y, {"l": C[2] if heat else C[4], "m": C[3], "d": C[2], "b": BORE[heat][0], "B": BORE[heat][1]})


def kiln(x=15.4, y=26.6, deg=0.0, sx=1.0, sy=1.0, mouth=(23.0, 8.0), aim=-52, bend=1.6, r=3.2, heat=0, lid=(0.0, 0.0, 0.0),
         face="calm", feet=(0.0, 0.0), step=(0.0, 0.0), toes=(0.0, 0.0), look=0, bulge=0.0):
    """(x, y): foot of the pot; mouth: middle of the spout's opening, aim: where it points; lid:
    (dx, lift, tilt); feet / step / toes: lift, shift and raised tip of the near and the far boot."""
    s = K.Spr(CELL)

    def T(*pts):
        return K.xform(pts, (x, y), deg, sx, sy)

    foot(s, 20.4 + step[1], feet[1], False, toes[1])
    foot(s, 11.0 + step[0], feet[0], True, toes[0])
    spout(s, T((2.6, -8.0))[0], mouth, aim, r=r, bend=bend, heat=heat, bulge=bulge)
    # the lid on the rear shoulder, over the fire it holds in
    lx, up, tilt = lid
    if up >= 1:
        m = s.poly(T((-7.4, -9), (-7.0, -12.0 - up), (0.2, -12.0 - up * 0.6), (0.8, -9)))
        part(s, m, E, (3, 4), cuts=(0.4,))
    pivot = (1.0, 0.0)                                       # it opens on a hinge at the spout
    ox, oy = T((0.6 + lx, -12.4))[0]
    oy -= up * 0.35
    cap = K.xform([(-10.2, 0.8), (-9.6, -0.8), (-6.8, -2.6), (-2.6, -2.8), (0.0, -1.4), (0.8, 0.8)], (ox, oy), deg + tilt, pivot=pivot)
    dome = s.poly(cap)
    kx = round(K.xform([(-4.8, -2.6)], (ox, oy), deg + tilt, pivot=pivot)[0][0])
    ky = int(dome[:, kx].argmax())                           # the knob sits on the lid's top pixel
    part(s, s.rect(kx - 2, ky - 2, kx, ky), I, (3,), cuts=())
    s.put(s.rect(kx - 1, ky - 2, kx, ky - 2), I[4])
    part(s, dome, C, (2, 3, 4), cuts=(0.34, 0.74))
    # the pot
    body = s.blob(T((-5.0, 0.4), (-8.6, -2.6), (-9.4, -6.6), (-8.2, -10.2), (-6.2, -12.2), (0.0, -12.4), (5.4, -11.6), (8.6, -8.4),
                    (8.8, -5.4), (6.8, -1.2), (3.4, 0.5)))
    body = part(s, body, C, (1, 2, 3, 4), cuts=(0.10, 0.35, 1.0),
                light=K.form(body) + (R.grid(CELL, CELL)[0] - x) * 0.026 + 0.17)
    s.put(s.line(*T((-7.4, -6.0), (-5.4, -4.4), (-6.4, -2.8), (-4.6, -1.0))) & body, C[1])
    # iron band: the brow
    a, b, c = T((-10, -9.4), (1.6, -7.4), (10.0, -10.0))
    band = R.empty(CELL, CELL)
    for k in range(2):
        band |= s.line((a[0], a[1] + k), (b[0], b[1] + k), (c[0], c[1] + k))
    band &= body
    s.put(R.shift(band, 0, 1) & body, C[1])
    s.put(band, I[2])
    s.put(band & ~R.shift(band, 0, 1), I[3])
    s.put(band & s.rect(0, 0, x - 5, 31), I[1])
    if heat > 1:                                             # the glaze splits: fire climbs to the spout
        vein = s.line(*T((-3.6, -8.8), (-1.8, -10.4), (-0.6, -10.0), (0.8, -13.0)))
        s.put((vein | R.shift(vein, 1, 0)) & body & ~band, E[heat])
        s.put(vein & body & ~band, E[heat + 1])
    fx, fy = T((3.0 + look, -6.4))[0]
    s.stamp(FACE[face], round(fx) - 5, round(fy), HOT, clip=body)
    return s


def flash(s, x, y, deg, n):
    """The muzzle flash: a hard star with its long point along the bore."""
    def star(k):
        pts = []
        for a, r in ((0, n), (28, n * 0.42), (62, n * 0.72), (100, n * 0.34), (180, n * 0.2), (-100, n * 0.34), (-62, n * 0.72), (-28, n * 0.42)):
            pts.append(K.polar(x, y, r * k, deg + a))
        return s.poly(pts) & s.rect(2, 1, 29, 29)
    s.put(R.dilate(star(1)) & ~star(1) & ~s.alpha, E[1])
    s.put(star(1), E[3])
    s.put(star(0.8), E[4])
    s.put(star(0.5), E[5])


# Broken pieces, each round its own middle: (outline, edge of the break that shows the thickness).
SHARDS = {
    "back": (((-4.6, 6.0), (-6.2, 1.0), (-5.0, -4.0), (-1.4, -6.6), (2.0, -6.4), (0.6, -3.6), (2.0, -1.6), (-0.6, 0.6), (0.6, 3.0), (-1.4, 6.0)),
             ((2.0, -6.4), (0.6, -3.6), (2.0, -1.6), (-0.6, 0.6), (0.6, 3.0), (-1.4, 6.0))),
    "face": (((-4.6, -4.6), (1.6, -5.6), (5.0, -2.8), (5.6, 1.0), (3.8, 4.6), (0.6, 2.6), (-1.4, 4.4), (-3.4, 1.0), (-5.6, 0.2)),
             ((3.8, 4.6), (0.6, 2.6), (-1.4, 4.4), (-3.4, 1.0), (-5.6, 0.2), (-4.6, -4.6))),
    "base": (((-8.6, -3.6), (-5.4, -1.8), (-3.0, -4.2), (0.4, -1.6), (3.4, -3.6), (5.4, -1.6), (8.4, -3.0), (7.0, 1.4), (3.8, 3.4), (-4.0, 3.4), (-7.4, 1.4)),
             ((-8.6, -3.6), (-5.4, -1.8), (-3.0, -4.2), (0.4, -1.6), (3.4, -3.6), (5.4, -1.6), (8.4, -3.0))),
    "chip": (((-2.8, 1.8), (-2.2, -1.4), (0.8, -2.2), (3.0, 0.4), (1.0, 2.0)), ((-2.8, 1.8), (1.0, 2.0), (3.0, 0.4))),
}


def shard(s, name, x, y, deg=0.0, k=1.0):
    pts, edge = (K.xform(p, (x, y), deg, k, k) for p in SHARDS[name])
    m = part(s, s.poly(pts), C, (1, 2, 3, 4), cuts=(0.10, 0.34, 0.86))
    s.put(s.line(*edge) & m, C[1])
    if name == "face":                                       # a dead eye under a piece of the band
        s.put(s.line(*K.xform([(-4.6, -2.4), (0.6, -1.8), (5.0, -2.4)], (x, y), deg)) & m, I[3])
        s.put(s.line(*K.xform([(0.0, 0.4), (2.6, 0.0)], (x, y), deg)) & m, C[0])


def lid_piece(s, x, y, deg):
    part(s, s.poly(K.xform([(-1.6, -2.4), (-1.6, -4.4), (0.8, -4.4), (0.8, -2.4)], (x, y), deg)), I, (3,), cuts=())
    part(s, s.poly(K.xform([(-5.4, 1.2), (-4.8, -0.8), (-2.4, -2.4), (2.0, -2.4), (4.6, -0.8), (5.2, 1.2)], (x, y), deg)), C, (2, 3, 4), cuts=(0.34, 0.74))


def coals(s, *spots, hot=1):
    """Glowing lumps: (x, y, radius)."""
    for x, y, r in spots:
        part(s, s.ell(x, y, r * 1.15, r), E, ((1, 2), (2, 3), (3, 4))[hot], cuts=(0.45,))


def deaths():
    # the blow: it staggers back and splits from the rim to the foot
    a = kiln(deg=-9, sx=1.06, sy=0.94, x=15.6, y=27.4, mouth=(20, 7), aim=-76, face="shut", lid=(-1, 3, 22), step=(-1, 1))
    was = a.alpha
    for path, c in ((((9, 14), (12, 18), (10, 22), (13, 27)), 3), (((21, 15), (18, 18), (20, 21), (17, 24)), 3), (((12, 18), (18, 18)), 4)):
        m = a.line(*path)
        a.put(R.shift(m, 1, 0) & R.erode(was), E[2])
        a.put(m & R.erode(was), E[c + 1 if c == 3 else 5])
    # it bursts: the wall jumps apart round a clot of fire, the spout is thrown up
    b = K.Spr(CELL)
    flash(b, 15.5, 19, -90, 13)
    foot(b, 9, 0, True)
    foot(b, 21, 0, False)
    spout(b, (19.0, 10.0), (23.6, 5.4), -44, bend=0.4)
    lid_piece(b, 8.2, 6.6, -28)
    shard(b, "back", 7.0, 17.0, -14)
    shard(b, "face", 25.0, 17.4, 16)
    shard(b, "base", 15.4, 26.2, 0, 0.9)
    # the pieces come down
    d = K.Spr(CELL)
    coals(d, (15.0, 19.0, 3.6), (19.4, 22.0, 2.4), hot=2)
    spout(d, (18.4, 14.6), (25.0, 14.2), -14, bend=0.2)
    lid_piece(d, 5.8, 14.6, -52)
    shard(d, "face", 25.0, 23.6, 34)
    shard(d, "base", 15.0, 26.4, 0)
    shard(d, "back", 6.6, 22.8, -34)
    coals(d, (18.4, 28.0, 1.6), hot=1)
    # a heap: the spout rolls off the top
    e = K.Spr(CELL)
    coals(e, (14.6, 21.8, 3.2), (18.0, 23.2, 2.4), hot=1)
    shard(e, "back", 7.4, 24.6, -48, 0.95)
    spout(e, (16.6, 22.6), (25.4, 21.4), -22, bend=0.0)
    shard(e, "base", 14.6, 26.6, 0)
    shard(e, "face", 24.6, 26.4, 62, 0.8)
    coals(e, (19.6, 28.4, 1.5), hot=1)
    lid_piece(e, 5.2, 28.6, 0)
    g = K.Spr(CELL)
    coals(g, (14.4, 23.0, 2.6), (17.6, 23.8, 2.0), hot=0)
    shard(g, "back", 7.4, 25.6, -62, 0.95)
    spout(g, (15.6, 24.8), (25.0, 24.4), -10, bend=0.0)
    shard(g, "base", 14.6, 26.8, 0)
    shard(g, "chip", 21.6, 28.2, 0)
    coals(g, (19.6, 28.6, 1.4), hot=0)
    lid_piece(g, 6.0, 28.8, 0)
    return [a, b, d, e, g]


def frames():
    idle = [kiln(),
            kiln(sy=0.97, sx=1.01, mouth=(23, 8.6)),
            kiln(sy=0.93, sx=1.03, mouth=(23, 9)),
            kiln(sy=0.97, sx=1.01, mouth=(23, 8.4), lid=(0, 1, 6))]
    # a waddle: the weight falls onto the front foot (2: the far one, 5: the near one), the pot rolls after it
    walk = [kiln(deg=-4, y=26.6, mouth=(21.6, 8), aim=-56, feet=(0, 2), step=(3, -6), toes=(0, 0)),
            kiln(deg=0, y=25.6, mouth=(22.4, 8), feet=(0, 3), step=(0, -1), toes=(0, 1), lid=(0, 1, 6)),
            kiln(deg=5, y=27, mouth=(24, 9.6), aim=-46, step=(-3, 1)),
            kiln(deg=3, y=26.6, mouth=(23.6, 9), aim=-50, feet=(2, 0), step=(-1, -2)),
            kiln(deg=0, y=25.6, mouth=(22.4, 8), feet=(3, 0), step=(4, -5), toes=(1, 0), lid=(0, 1, 6)),
            kiln(deg=-6, y=27, mouth=(21.8, 8.6), aim=-56, step=(6.4, -8.4), look=-1)]
    windup = [kiln(sx=1.06, sy=0.88, y=27, mouth=(22, 9.6), aim=-62, heat=1, face="amber", lid=(0, 1, 6)),
              kiln(sx=1.14, sy=0.84, y=28, mouth=(21, 10), aim=-70, heat=2, face="bright", lid=(-1, 3, 12), bulge=0.4, step=(-1, 1)),
              kiln(sx=1.22, sy=0.84, y=28.8, mouth=(20, 10), aim=-80, heat=3, face="white", lid=(-1.6, 5, 20), bulge=0.8, step=(-2, 2))]
    attack = [kiln(sx=0.98, sy=0.98, mouth=(21, 9.6), heat=3, face="white", lid=(-1, 5, 26), aim=-60),
              kiln(sx=1.10, sy=0.84, y=28, mouth=(20, 12), heat=2, face="bright", lid=(0, 1, 8), aim=-66, step=(-1, 1)),
              kiln(mouth=(20.6, 11), y=27, sy=0.90, sx=1.04, heat=2, face="amber", aim=-62)]
    hurt = [kiln(deg=-12, x=16.6, mouth=(18.6, 7), aim=-82, face="shut", lid=(-1, 2, 24))]
    death = deaths()
    for k, c in ((0, E[1]), (0, E[3]), (0.22, E[4]), (0.5, E[5])):          # the muzzle flash
        m = attack[0].poly([(x + (23.4 - x) * k, y + (7.4 - y) * k) for x, y in
                            ((18.6, 8.6), (19.0, 2.4), (22.4, 4.4), (29.4, 1.2), (27.2, 6.4), (30.0, 9.6), (24.6, 10.6))])
        if c == E[1]:
            m = R.dilate(m) & ~attack[0].alpha
        attack[0].put(m, c)
    out = {"idle": idle, "walk": walk, "windup": windup, "attack": attack, "hurt": hurt, "death": death}
    for row in out.values():
        for f in row:
            f.rgba[FLOOR + 1:] = 0
            tidy(f, (*E, HOT["w"], I[4]))
    return out


TAILS = (("a.......",
          "aa..aa..",
          ".aoaoo..",
          ".aooyo..",
          "..oyyy..",
          ".aoyy...",
          "..oo....",
          "...a...."),
         ("..a.....",
          ".aa..a..",
          ".aoaoo..",
          "..oyoo..",
          "aaoyyy..",
          ".aoyy...",
          "..oo....",
          "..a....."))


def bomb():
    """What it lobs: a ball of slag, 10 px across, its crust broken by three glowing cracks that turn
    with the tumble; the flame trails upwards because the engine tilts the sheet with the flight."""
    fly = []
    for i in range(4):
        s = K.Spr(16)
        ball = s.ell(8.5, 8.5, 4.75, 4.75)
        s.put(R.dilate(ball) & ~ball, K.INK)
        art = TAILS[i % 2]
        if i > 1:                                            # mirrored on the flight line
            art = ["".join(r[k] for r in art) for k in range(len(art))]
        s.stamp(art, 1, 1, {"a": E[2], "o": E[3], "y": E[4]})
        s.solid(ball, C, tones=(2, 3, 4), cuts=(0.30, 0.70), outline=None)
        for r, col in ((1.25, E[3]), (0.7, E[4])):
            m = s.ell(8.2, 8.6, r + 1.4, r + 1.4)
            for k in range(3):
                a = 20 + i * 30 + k * 120
                m |= s.limb([(8.2, 8.6), K.polar(8.2, 8.6, 2.6, a + 14), K.polar(8.5, 8.5, 5.4, a - 4)], r, r)
            s.put(m & ball, col)
        s.put(s.rect(7, 8, 8, 9), E[5])
        fly.append(tidy(s, E))

    burst = []
    bits = ((-146, 1.0, 2.3), (-58, 1.05, 2.0), (8, 0.95, 1.9), (150, 0.9, 2.1))
    for i, (r, fall, k) in enumerate(((2.6, 0, 1.0), (4.6, 0, 1.0), (5.4, 1.0, 0.9), (5.4, 2.8, 0.72))):
        s = K.Spr(16)
        # the flame: a hard star, a torn ring, two licks, nothing
        for j, c in enumerate((E[2], E[3], E[4], E[5])):
            size = ((7.0, 6.2, 5.0, 3.4), (6.6, 5.6, 4.0, 1.8), (4.4, 3.2, 0, 0), (0, 0, 0, 0))[i][j]
            if size:
                pts = [K.polar(8, 8 - (i > 1) * 1.5, size * (1.0, 0.62, 0.86, 0.62)[n % 4], n * 22.5 + 12 + i * 20) for n in range(16)]
                s.put(s.poly(pts) & s.rect(1, 1, 14, 14), c)
        if i == 0:
            burst.append(s)
            continue
        for n, (deg, far, size) in enumerate(bits):
            x, y = K.polar(8, 8, r * far, deg)
            q = size * k
            m = s.poly(K.xform([(-q, q * 0.6), (-q * 0.5, -q), (q * 0.8, -q * 0.7), (q, q * 0.7)], (x, y + fall), n * 70 + i * 35)) & s.rect(2, 2, 13, 13)
            s.put(R.dilate(m) & ~m, K.INK)
            s.put(m, C[3])
            s.put(m & ~R.shift(m, 0, 1), C[4])
            if i < 3:
                s.put(m & ~R.shift(m, 0, -1), E[3])          # the broken side still burns
        burst.append(tidy(s, E))
    return {"fly": fly, "burst": burst}


ENEMIES = {"cinderpot": frames}
ENEMY_FX = {"cinderpot_bomb": bomb}
