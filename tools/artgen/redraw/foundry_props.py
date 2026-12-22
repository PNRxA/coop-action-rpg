"""The Cinderworks props: steam vent and its jet, conveyor, furnace, anvil, crucible, hoist, valve pipe.

The three things that hurt or carry the player (vent, jet, belt) are the loud ones: cold brass edges,
ember only while the vent is about to blow, a pale jet as wide as its damage. The other five are
scenery in soot, iron and dull clay; only what is molten or burning is bright. Cells, rows and
anchors are the frozen ones of props.json.
"""
from __future__ import annotations

import artkit as kit
from artkit import EMBER, INK, Spr, ramp
from redraw.cinder_kit import AIR, ASH, BRASS, CLAY, CLOTH, IRON, SOOT

R = kit.R
VOID = kit.hx("120c1a")                                                    # soot-black openings
KILN = ramp("24162a", "40242f", "643637", "8a4b3c", "ae6b49", "cf9762")    # the furnace's burnt brick
FIRELIT = kit.ramp("4a1830", "6e3034", "a04a36", "cc6c3c", "e2985c", "f2c88a")   # the same brick beside the fire
PIPE = ramp("24172b", "3f2833", "623f3c", "86594a", "ad8060", "cfae88")     # rusted copper, dull
STEAM = ramp("4b4562", "7d7890", "aeaab6", "d6d1cc", "f1eadb", "fffbea")   # cool in the folds, warm on top

KEY = {"K": INK, "n": VOID,
       "0": SOOT[0], "1": SOOT[1], "2": SOOT[2], "3": SOOT[3], "4": SOOT[4], "5": SOOT[5],
       "a": IRON[0], "b": IRON[1], "c": IRON[2], "d": IRON[3], "e": IRON[4], "f": IRON[5],
       "p": BRASS[0], "q": BRASS[1], "r": BRASS[2], "s": BRASS[3], "t": BRASS[4], "u": BRASS[5],
       "P": EMBER[0], "Q": EMBER[1], "R": EMBER[2], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5],
       "A": CLAY[1], "B": CLAY[2], "C": CLAY[3], "D": CLAY[4],
       "k": CLOTH[1], "l": CLOTH[2], "m": CLOTH[3], "v": CLOTH[4],
       "U": STEAM[0], "V": STEAM[1], "W": STEAM[2], "X": STEAM[3], "Y": STEAM[4], "Z": STEAM[5],
       "g": ASH[2], "h": ASH[3], "i": ASH[4], "j": ASH[5]}


# --- helpers ---------------------------------------------------------------------------------
def edge(m, dx, dy):
    """The pixels of a mask whose neighbour in direction (dx, dy) lies outside it."""
    return m & ~R.shift(m, -dx, -dy)


def tidy(s):
    """Lone pixels inside the shape take the commonest colour beside them (never the outline's)."""
    src = s.rgba.copy()
    for y in range(1, s.h - 1):
        for x in range(1, s.w - 1):
            c = tuple(src[y, x])
            box = [tuple(src[y + j, x + i]) for j in (-1, 0, 1) for i in (-1, 0, 1) if i or j]
            if not c[3] or c in box or c == tuple(EMBER[4]):
                continue
            near = [n for n in box if n[3] and n != tuple(INK)]
            if near:
                s.rgba[y, x] = max(sorted(set(near)), key=near.count)
    return s


def ring(s, m, col=INK):
    s.put(R.dilate(m) & ~m, col)


def plate(s, m, r, tones=(1, 2, 3), sep=INK):
    """A flat plane: middle tone, lit top and right edge, dark foot and left edge."""
    if sep is not None:
        ring(s, m, sep)
    s.put(m, r[tones[1]])
    s.put(edge(m, 0, 1) | edge(m, -1, 0), r[tones[0]])
    s.put(edge(m, 0, -1) | edge(m, 1, 0) & ~edge(m, 0, 1), r[tones[2]])


def puff(s, x, y, r, tones=(1, 2, 4), clip=None):
    """One hard-edged ball of steam: folded shadow below left, warm light above right."""
    m = s.ell(x, y, r, r * .9)
    m = m if clip is None else m & clip
    s.put(m, STEAM[tones[0]])
    s.put(m & s.ell(x + r * .22, y - r * .2, r * .86, r * .78), STEAM[tones[1]])
    s.put(m & s.ell(x + r * .36, y - r * .38, r * .52, r * .46), STEAM[tones[2]])


# --- steam vent ------------------------------------------------------------------------------
GRATE = [                                   # 14 x 8: cold iron box, brass rim with two bolts, four slots
    "KKKK......KKKK",
    "KtuKKKKKKKKtuK",
    "KsuuuuuuuuuusK",
    "KrrrrrrrrrrrrK",
    "KdenfennfenedK",
    "KdenfennfenedK",
    "KcdndcnncdndcK",
    "KKKKKKKKKKKKKK",
]
TUB = [                                     # 14 x 6: the same box with its lid off
    "KKKKKKKKKKKKKK",
    "KsoyyyyyyyyosK",
    "KrRooooooooRrK",
    "KdeneenneenedK",
    "KcdnddnnddndcK",
    "KKKKKKKKKKKKKK",
]


def steam_vent(stage, f=0):
    s = Spr(16)
    if stage == "idle":
        s.stamp(GRATE, 1, 8, KEY)
        return s
    s.stamp(TUB, 1, 10, KEY)
    if stage == "warn":                     # the lid dances on its hinge pins, fire below, steam at the gaps
        l, r = ((5, 3), (4, 5), (3, 5), (5, 4))[f]
        s.put(s.rect(3, 6, 12, 10), EMBER[3])
        s.put(s.rect(4, 8, 11, 10), EMBER[4])
        for x in (3, 6, 9, 12):               # the lid's own slats, dark against the fire
            s.put(s.rect(x, 5, x, 10), IRON[0])
        lid = s.poly([(2, l), (14, r), (14, r + 3), (2, l + 3)])
        ring(s, lid)
        s.put(lid, BRASS[2])
        s.put(edge(lid, 0, -1), BRASS[5])
        for x, y, size in (((2.4, 8.6, 1.9), (14, 6, 1.2)), ((13.6, 8.6, 1.9),), ((13.6, 8.6, 1.9), (2, 6, 1.2)), ((2.4, 8.6, 1.9),))[f]:
            puff(s, x, y, size, (1, 3, 5), s.rect(1, 1, 14, 9))
        return s
    # blast: the lid is torn in two, both halves stand up beside a white-hot throat
    s.put(s.rect(3, 9, 12, 12), EMBER[4])
    s.put(s.rect(4, 8 + f, 11, 12), EMBER[5])
    for side in (0, 1):
        x = (lambda v: v) if side == 0 else (lambda v: 16 - v)
        k = f if side == 0 else 1 - f
        wing = s.poly([(x(4), 11), (x(1.6), 11), (x(1.2), 3 + k), (x(3.4), 3 + k)])
        wing &= s.rect(2, 2, 13, 11)
        ring(s, wing)
        s.put(wing, BRASS[2])
        s.put(edge(wing, 0, -1), BRASS[5])
        s.put(edge(wing, 1 if side == 0 else -1, 0), EMBER[4])
    return s


# --- steam column ----------------------------------------------------------------------------
# The boil at the edges, one period of 32 px, top to bottom: (x, y, radius). Lower balls cover the foot of
# the ones above, so every fold shows a cap. Everything climbs 8 px a frame.
BOIL = ((3.6, 1, 4.6), (12.0, 6, 5.2), (4.4, 12, 5.6), (12.4, 17, 4.0), (3.4, 22, 4.2), (11.6, 27, 5.4))
# The jet inside it, two layers to white-hot. Each side is a stack of barbs that point up (wide at the
# foot, running out to a point): (tone, width at the points, extra at the feet, (start, length) left, right)
JET = ((4, 1.6, 3.2, ((6, 18), (24, 14)), ((15, 13), (28, 19))),
       (5, .4, 2.6, ((9, 13), (22, 19)), ((1, 18), (19, 14))))


def barb(y, parts):
    """0 at the point of a barb, 1 at its shoulder just above the foot, quickly rounded off below."""
    for start, size in parts:
        u = (y - start) % 32 / size
        if u < 1:
            return min(u / .72, 1) if u < .86 else 1 - (u - .86) * 3.4
    return 0.0


def steam_column(f=0):
    s = Spr(16, 64)
    balls = [(x, y + 32 * k - 8 * f, r) for k in range(-1, 4) for x, y, r in BOIL]
    shaft = s.poly([(4, 61), (2, 52), (2, 9), (4, 5), (12, 5), (14, 9), (14, 52), (12, 61)])
    room = s.poly([(4, 61), (1, 50), (1, 7), (2.4, 3.6), (5.6, 1), (10.4, 1), (13.6, 3.6), (15, 7), (15, 50), (12, 61)])
    body = R.empty(16, 64)
    for x, y, r in balls:                               # the damage width is always filled, balls bulge out of it
        body |= s.ell(x, y, r, r * .9)
    body = (body & room) | shaft
    s.put(body, STEAM[2])
    for x, y, r in balls:
        puff(s, x, y, r, (1, 2, 3), body)
    for tone, base, more, left, right in JET:
        for y in range(7, 61):
            t = y + 8 * f + .5
            fade = min((y - 6) / 6, 1)                  # the jet breaks up under the crown
            a = int(8 - (base + more * barb(t, left)) * fade + .5)
            b = int(8 + (base + more * barb(t, right)) * fade + .5) - 1
            if b >= a:
                s.put(s.rect(a, y, b, y) & body, STEAM[tone])
    tidy(s)
    root = s.poly([(4, 61), (4, 58), (5.4, 55), ((7, 9, 8, 9)[f], (47, 49, 46, 50)[f]), (10.8, 55), (12, 58), (12, 61)])
    s.put(root & body, EMBER[5])                        # scalding root over the open vent
    return s


# --- conveyor --------------------------------------------------------------------------------
def conveyor(f=0):
    """One 16 px segment of belt. The marks travel 4 px a frame (48 px/s, the belt carries at 50) and
    repeat every 16 px, so four frames close the loop."""
    s = Spr(16)
    s.put(s.rect(0, 9, 15, 15), INK)
    s.put(s.rect(0, 8, 15, 8), IRON[5])                 # the walking line never moves
    s.put(s.rect(0, 9, 15, 13), IRON[1])
    for x0 in (4 * f, 4 * f - 16):
        for y, dx in ((9, 0), (10, 1), (11, 2), (12, 1), (13, 0)):
            s.put(s.rect(x0 + 1 + dx, y, x0 + 3 + dx, y), BRASS[4 if y < 12 else 3])
            s.put(s.rect(x0 + 9 + dx, y, x0 + 10 + dx, y), IRON[2])
    for k, cx in enumerate((3, 11)):                    # rollers, a spoke turning in each
        s.put(s.rect(cx - 1, 14, cx + 2, 14), IRON[3])
        if f % 2 == 0:
            s.put(s.rect(cx - 1 + f, 14, cx + f, 14), IRON[1])
    return s


# --- furnace ---------------------------------------------------------------------------------
TONGUES = (                                 # (left, middle, right) tips of the fire: x, height
    ((-5, 9), (0, 15), (5, 8)), ((-4, 7), (1, 13), (4, 11)), ((-5, 11), (-1, 12), (5, 9)), ((-6, 8), (-1, 15), (4, 7)))


def blaze(s, cx, base, f, clip):
    """The furnace fire: three tongues, each nested tone a smaller copy, lead changing by frame."""
    for k, col in ((1, EMBER[2]), (.76, EMBER[3]), (.50, EMBER[4]), (.26, EMBER[5])):
        (a, ha), (b, hb), (c, hc) = TONGUES[f]
        w = 8.5 * (.35 + .65 * k)
        s.put(clip & s.poly([(cx - w, base + 1), (cx - w, base - ha * k * .5), (cx + a * k - 1, base - ha * k),
                             (cx + (a + b) / 2 * k, base - ha * k * .62),
                             (cx + b * k, base - hb * k), (cx + (b + c) / 2 * k + 1, base - hc * k * .6), (cx + c * k + 1, base - hc * k),
                             (cx + w, base - hc * k * .45), (cx + w, base + 1)]), col)


def furnace(f=0):
    s = Spr(48)
    # chimney first: it leans out of the left shoulder
    stack = s.poly([(8, 24), (9.4, 8), (18, 7), (21, 20)])
    plate(s, stack, KILN, (1, 2, 3))
    s.put(stack & s.rect(15, 0, 47, 47) & ~edge(stack, 1, 0), KILN[2])
    s.put(stack & (s.line((10, 13), (20, 12)) | s.line((9, 17), (20, 16))), KILN[1])
    cap = s.poly([(7, 8.6), (6.6, 5.6), (19.4, 4.4), (20, 7.4)])
    plate(s, cap, IRON, (1, 2, 3))
    # body: a hunched dome, heavier on the right
    body = s.poly(kit.spline([(4, 47.6), (3, 40), (3.6, 30), (7.6, 20.6), (14.6, 14.6), (23, 12.4), (31.6, 14.4), (38, 19.6),
                              (41.2, 26), (44.6, 33), (45.6, 41), (45, 47.6)], closed=False) + [(4, 47.6)]) & s.rect(1, 1, 46, 46)
    ring(s, body)
    v = kit.form(body, 1.0, 14)
    v = v + (kit.np.mgrid[0:48, 0:48][1] - 24) * .004
    s.solid(body, KILN, (1, 2, 3, 4), cuts=(.36, .66, .90), light=v, outline=None, least=6)
    # courses follow the dome; only some joints are cut, or it turns into a net
    tone = s.rgba.copy()
    drop = {tuple(KILN[k]): KILN[max(k - 1, 0)] for k in range(1, 5)}
    lines = R.empty(48, 48)
    for n, y0 in enumerate((17, 22, 27, 32, 37, 42)):
        bend = max(0, 5 - n) * 1.0
        pts = [(x, y0 + bend * ((x - 25) / 20) ** 2) for x in range(0, 49, 4)]
        lines |= s.line(*pts)
        for x in ((15, 28, 38), (10, 21, 33), (6, 14, 40), (10, 41), (6, 14, 39), (9, 42))[n]:
            yy = y0 + bend * ((x - 25) / 20) ** 2
            lines |= s.line((x, yy), (x, yy + 4))
    for y, x in zip(*kit.np.nonzero(lines & body)):
        c = tuple(tone[y, x])
        if c in drop:
            s.rgba[y, x] = drop[c]
    # mouth
    arch = s.poly(kit.spline([(14, 46), (14, 36), (16.6, 29), (22, 25), (28.6, 25), (34, 29), (36.4, 36), (36.4, 46)], closed=False)) & body
    hole = s.poly(kit.spline([(17.6, 46), (17.6, 37), (19.6, 31.6), (23, 28.8), (28, 28.8), (31.4, 31.6), (33, 37), (33, 46)], closed=False)) & body
    # the bricks round it catch the fire: a hard-edged patch that breathes with the flames
    glow = s.ell(26, 41, (15, 16, 16, 15)[f], (14, 15, 16, 14)[f]) & body & ~arch & ~s.rect(0, 0, 47, 26)
    for y, x in zip(*kit.np.nonzero(glow)):
        c = tuple(s.rgba[y, x])
        for k in (4, 3, 2, 1):
            if c == tuple(KILN[k]):
                s.rgba[y, x] = FIRELIT[min(k, 3)]
    # iron straps, drawn round the dome
    for y0, bend in ((19, 5.0), (40, .8)):
        pts = [(x, y0 + bend * ((x - 25) / 20) ** 2) for x in range(0, 49, 2)]
        top = s.line(*pts)
        strap = (top | R.shift(top, 0, 1) | R.shift(top, 0, 2)) & body
        s.put((R.shift(top, 0, 3)) & body, KILN[0])
        s.put(strap, IRON[2])
        s.put(top & body, IRON[3])
        s.put(top & body & s.rect(24, 0, 47, 47), IRON[4])
        s.put(R.shift(top, 0, 2) & body, IRON[1])
        for x in ((9, 18, 28, 38) if y0 == 19 else (6, 41)):
            y = int(y0 + bend * ((x - 25) / 20) ** 2 + .5)
            s.put(s.rect(x, y + 1, x + 1, y + 1), BRASS[4])
    ring(s, arch, KILN[0])
    s.put(arch, CLAY[2])
    s.put(edge(arch, 0, -1), CLAY[3])
    s.put(arch & s.rect(0, 0, 24, 47) & edge(arch, -1, 0), CLAY[1])
    for (x0, y0), (x1, y1) in (((13, 41), (17, 41)), ((13, 35), (18, 36)), ((15, 29), (20, 32)), ((20, 25), (22, 29)), ((25, 23), (25, 28)),
                               ((30, 25), (29, 29)), ((36, 29), (31, 32)), ((38, 35), (33, 36)), ((38, 41), (33, 41))):
        s.put(arch & s.line((x0, y0), (x1, y1)), CLAY[1])
    near = (R.dilate(hole) & ~hole) & arch                      # the inner edge of the arch burns
    s.put(near, EMBER[2])
    s.put(near & s.rect(0, 36 - f % 2, 47, 47), EMBER[3])
    s.put(hole, EMBER[0])
    s.put(hole & s.rect(0, 35, 47, 47), EMBER[1])
    blaze(s, 25.3, 43, f, hole)
    # hearth plate with a spill of ash and live coals
    lip = s.poly([(13, 44), (38, 44), (39.6, 46.8), (11.6, 46.8)])
    ring(s, lip)
    s.put(lip, IRON[2])
    s.put(edge(lip, 0, -1), IRON[4])
    s.put(lip & s.rect(18, 44, 32, 44), EMBER[4])
    tidy(s)
    # the door, thrown open to the left; its inner side takes the light
    door = s.poly([(14, 30), (14, 45.6), (8, 47.6), (8, 32.6), (10.4, 30)])
    ring(s, door)
    s.put(door, IRON[2])
    s.put(edge(door, -1, 0) | edge(door, 0, 1), IRON[1])
    s.put(edge(door, 0, -1), IRON[4])
    s.put(edge(door, 1, 0), EMBER[2])
    s.put(s.rect(10, 35, 12, 35) | s.rect(10, 42, 12, 42), IRON[0])
    s.put(s.rect(10, 38, 11, 39), BRASS[4])
    # coal heap against the right foot
    heap = s.poly([(35.6, 47.6), (37.4, 43.6), (40, 42.6), (42, 40.6), (44.4, 43), (46.4, 47.6)]) & s.rect(1, 1, 46, 47)
    ring(s, heap)
    s.put(heap, SOOT[1])
    for pts in ([(38, 45), (38.6, 43.4), (40.6, 43.4), (41, 45)], [(41, 43), (42, 41), (43.6, 43)], [(42.4, 46), (43, 44.4), (45, 45), (45.4, 46)]):
        s.put(heap & s.poly(pts), IRON[2])
    s.put(s.rect(39, 46, 40, 46), EMBER[(2, 3, 3, 2)[f]])
    # smoke
    for k, (x, y, r) in enumerate(((12.6, 3.4, 1.6), (15, 2.8, 2.0), (18.4, 2.6, 1.8), (22, 2.4, 1.2))):
        if k == f or k == (f + 2) % 4:
            m = s.ell(x, y, r, r * .8) & ~s.alpha & s.rect(1, 1, 46, 46)
            s.put(m, ASH[1])
            s.put(m & s.ell(x + .5, y - .6, r * .7, r * .5), ASH[2])
    return s


# --- the quiet ones --------------------------------------------------------------------------
def tube(s, m, r=PIPE, tones=(1, 2, 3, 4)):
    ring(s, m)
    s.solid(m, r, tones, cuts=(.30, .62, .90)[:len(tones) - 1], outline=None, least=4, smooth=1)


ANVIL = [                                   # 26 x 13: horn to the left, square heel, sooty steel
    "......KKKKKKKKKKKKKKKKKKKK",
    "..KKKKeeeeeeeeeeeeeeeeeeeK",
    "KKeeeeddddddddddddddddddcK",
    "KbccddddddddddddddddddccK.",
    ".KKbbcccccccccccccccccbK..",
    "...KKKbbbccccccccbbbKKK...",
    "......KKKbcccccccKK.......",
    ".........KbccccdK.........",
    ".........KbccccdK.........",
    ".......KKbbcccccdKK.......",
    ".....KKbdddddddddddeKK....",
    ".....KbbccccccccccccdK....",
    ".....KKKKKKKKKKKKKKKKK....",
]


TONGS = [
    "..K..K..",
    ".KdKKeK.",
    "KdK..KeK",
    "KdK..KeK",
    "KcdK.KdK",
    ".KcdKdK.",
    "..KrsK..",
    ".KcdKdK.",
    ".KcK.KdK",
    "KcdK.KdK",
    "KcK..KcK",
    "KcK..KcK",
    "KKK..KKK",
]


def anvil_stack():
    """A cold anvil on a hooped stump, the sledge leaning on it, tongs at the other side."""
    s = Spr(32)
    s.stamp(TONGS, 1, 19, KEY)
    # stump
    stump = s.poly([(8, 32), (9, 27), (9, 19), (23, 19), (23, 27), (24.4, 32)])
    ring(s, stump)
    s.put(stump, SOOT[2])
    s.put(stump & s.rect(19, 0, 31, 31), SOOT[3])
    s.put(stump & s.rect(0, 0, 10, 31), SOOT[1])
    s.put(stump & (s.line((14, 24), (13, 31)) | s.line((18, 25), (18, 28))), SOOT[1])
    hoop = stump & s.rect(0, 21, 31, 23)
    s.put(hoop, IRON[2])
    s.put(hoop & s.rect(0, 21, 31, 21), IRON[3])
    s.put(hoop & s.rect(0, 23, 31, 23), IRON[1])
    s.stamp(ANVIL, 3, 7, KEY)
    # sledge: head on the floor, shaft against the heel
    shaft = s.poly([(23.4, 9), (25.4, 8.4), (28, 26), (25.8, 26)])
    ring(s, shaft)
    s.put(shaft, SOOT[3])
    s.put(edge(shaft, 1, 0), SOOT[4])
    head = s.poly([(22.4, 26), (29.4, 25), (30, 30.6), (23, 31)])
    plate(s, head, IRON, (1, 2, 3))
    return s


def crucible(f=0):
    """A crusted pot tipped in its ring; the melt creeps over the lip and drips on the floor."""
    s = Spr(32)
    # trivet: back leg, ring, two splayed front legs
    for a, b in (((16, 22), (17, 30)), ((8, 20), (3.6, 31)), ((23, 21), (25, 31))):
        leg = s.poly([(a[0] - 1.2, a[1]), (a[0] + 1.2, a[1]), (b[0] + 1.2, b[1]), (b[0] - 1.2, b[1])])
        plate(s, leg, IRON, (1, 2, 3))
    prof = [(-9, -8), (9, -8), (10, -3), (9.4, 3), (6, 9), (2, 10.6), (-3, 10.6), (-7, 8.4), (-9.8, 3), (-10.4, -3)]
    pot = s.poly(kit.xform(prof, (15, 14.6), 14))
    ring(s, pot)
    s.solid(pot, SOOT, (1, 2, 3, 4), cuts=(.34, .64, .90), outline=None, least=6)
    # slag crust: thick tongues baked on the wall
    band = s.poly(kit.xform([(-10.6, 2), (10.4, 2), (9.6, 5), (-10, 5)], (15, 14.6), 14)) & pot
    s.put(band, IRON[2])
    s.put(edge(band, 0, -1), IRON[3])
    s.put(edge(band, 0, 1), IRON[1])
    rim = s.ell(16.6, 7.6, 10, 3.6, 14)
    ring(s, rim)
    s.put(rim, SOOT[4])
    s.put(rim & ~R.shift(rim, 0, -1), SOOT[2])
    melt = s.ell(16.9, 7.5, 8, 2.3, 14)
    s.put(melt, EMBER[3])
    s.put(melt & s.ell(18.6 + (0, .8, 0, -.8)[f], 7.8, 5.4, 1.3, 14), EMBER[4])
    s.put(edge(melt, 0, -1) & s.rect(0, 0, 15, 31), EMBER[2])
    bx, by = ((12, 6), (12, 5), (19, 7), (20, 7))[f]
    s.put(s.rect(bx, by, bx + 1, by), EMBER[5])
    # crust: a skin of slag on the high side, old runs baked on the wall
    s.put(melt & s.poly([(6, 4), (12, 4), (11, 6), (13, 7), (9.6, 8)]), SOOT[3])
    for x, y0, y1 in ((9, 9, 12), (12, 11, 15), (18, 12, 14)):
        s.put(pot & s.rect(x, y0, x + 1, y1), SOOT[0])
        s.put(pot & s.rect(x, y0, x, y1 - 1), CLAY[1])
    # run over the lip
    run = s.poly([(23, 9), (26.6, 9.6), (27, 12), (27, 13.2), (24.8, 12.4)]) | s.rect(25, 12, 26, (15, 16, 18, 14)[f])
    s.put(R.dilate(run) & ~run & ~melt, INK)
    s.put(run, EMBER[3])
    s.put(run & s.rect(25, 0, 26, 12), EMBER[4])
    if f in (0, 3):
        y = 20 if f == 3 else 25
        drop = s.rect(25, y, 26, y + 2)
        ring(s, drop)
        s.put(drop, EMBER[4])
    pool = s.poly([(19, 32), (20.4, 29.6), (24, 28.8 - (f == 1)), (27.6, 29), (30, 31), (30, 32)])
    ring(s, pool)
    s.put(pool, EMBER[1])
    s.put(pool & s.ell(25.4, 30.2, 3.4 + (f in (1, 2)), 1.2), EMBER[3])
    return s


LINK = [".cdee.", "cdKKee", "cdKKde", "cdKKde", "ccKKdd", ".ccdd."]
EYE = ["de", "de", "de", "cd", "cd", "cd"]
DULL = {**KEY, "e": IRON[3], "d": kit.hx("5e6579"), "c": IRON[2]}


def chain_hoist(f=0):
    """Heavy chain, pulley block and hook. The block swings a pixel, the hook follows a frame later."""
    s = Spr(32, 48)
    swing, late = (0, 1, 0, -1)[f], (-1, 1, 1, -1)[f]
    for y in (-4, 4, 12):                               # links edge-on, then the open ones over them
        s.stamp(EYE, 15 + (swing if y == 12 else 0), y + 4, DULL)
    for y in (0, 8, 16):
        d = swing if y == 16 or (y == 8 and f == 1) else 0
        s.stamp(LINK, 13 + d, y - 2, DULL)
        s.stamp(EYE[:2], 15 + d, y - 2 + 5, DULL)
        s.stamp(EYE[4:], 15 + d, y - 2, DULL)
    # block: two cheek plates, the sheave between them, one pin through all
    cx = 16 + swing
    cheek = s.poly([(cx - 4, 21), (cx + 4, 21), (cx + 7, 24), (cx + 7, 31), (cx + 4, 35), (cx - 4, 35), (cx - 7, 31), (cx - 7, 24)])
    plate(s, cheek, IRON, (1, 2, 3))
    s.put(s.rect(cx - 2, 22, cx + 1, 33), IRON[0])
    s.put(s.rect(cx - 1, 21, cx, 32), IRON[2])
    s.put(s.rect(cx, 21, cx, 32), IRON[3])
    s.put(s.rect(cx - 7, 26, cx + 6, 29), IRON[0])
    s.put(s.rect(cx - 7, 26, cx + 6, 28), SOOT[3])
    s.put(s.rect(cx - 7, 26, cx + 6, 26), SOOT[4])
    for x in (cx - 5, cx + 3):
        s.put(s.rect(x, 27, x + 1, 28), BRASS[3])
    # hook
    hxx = 16 + late
    stem = s.rect(hxx - 1, 35, hxx + 1, 38)
    hook = stem | s.poly(kit.spline([(hxx - 1, 37), (hxx + 2, 37), (hxx + 5.4, 40), (hxx + 4.6, 45), (hxx, 47), (hxx - 5, 45.4), (hxx - 7, 41), (hxx - 6, 39),
                                     (hxx - 4, 41.6), (hxx - 1, 43.6), (hxx + 1.6, 42.4), (hxx + 1.4, 40)]))
    ring(s, hook)
    s.put(hook, IRON[2])
    s.put(edge(hook, 1, 0) | edge(hook, 0, -1), IRON[3])
    s.put(edge(hook, 0, 1), IRON[1])
    s.outline()
    s.rgba[47:] = 0
    # The levels hang it well below the rock: the top links sink into the dark of the vault instead of
    # ending in a cut.
    for y0, y1, tone in ((0, 6, 1), (7, 11, 2)):
        links = s.alpha & s.rect(0, y0, 31, y1)
        dark = links & (s.rgba[..., :3].sum(axis=-1) < 150)
        s.put(links, AIR[tone + 1])
        s.put(dark, AIR[tone])
    return s


WHEEL = [                                   # 13 x 13 hand wheel, dull red
    "....KKKKK....",
    "..KKvvvvvKK..",
    ".KvvmmmmmvvK.",
    ".KvmKKmKKmvK.",
    "KmmKKKmKKKmmK",
    "KmmKKmtmKKmmK",
    "KmmmmmsrmmmmK",
    "KllKKmrmKKllK",
    "KllKKKmKKKllK",
    ".KllKKlKKllK.",
    ".KlllllllllK.",
    "..KKlllllKK..",
    "....KKKKK....",
]


def pipe_valve(f=0):
    """A fat pipe up out of the floor and down again, hand wheel, gauge, one weeping joint."""
    s = Spr(32)
    outer = s.poly([(3, 32), (3, 17), (5, 12.4), (9, 10), (22, 10), (26, 12), (27, 15), (27, 32)])
    inner = s.poly([(12, 32), (12, 20), (14, 18), (18, 18), (20, 20), (20, 32)])
    tube(s, outer & ~inner)
    s.put(R.dilate(inner) & ~inner & outer, INK)
    for x0, y0, x1, y1 in ((2, 20, 12, 22), (18, 28, 28, 31)):      # one collar high, one at the floor
        fl = s.rect(x0, y0, x1, y1)
        ring(s, fl)
        s.put(fl, BRASS[1])
        s.put(s.rect(x0, y0, x1, y0), BRASS[3])
        s.put(s.rect(x0, y0 + 1, x1, y0 + 1), BRASS[2])
    s.put(s.rect(5, 26, 7, 26) | s.rect(5, 27, 5, 29), PIPE[1])     # a dent in the fat leg
    # gauge on a stem
    s.put(s.rect(22, 7, 25, 11), INK)
    s.put(s.rect(23, 7, 24, 11), BRASS[1])
    face = s.ell(24, 6, 4, 4)
    ring(s, face)
    s.put(face, BRASS[1])
    s.put(edge(face, 0, -1) | edge(face, 1, 0), BRASS[2])
    s.put(s.ell(24, 6, 2.9, 2.9), ASH[3])
    s.put(s.line((23, 6), ((25, 5), (25, 6), (25, 5), (24, 4))[f]), INK)
    # the joint behind the wheel weeps: one puff climbs and thins out
    x, y, r = ((6.6, 9.4, 1.7), (5.4, 6.2, 2.5), (6, 3.6, 1.9), (0, 0, 0))[f]
    if r:
        m = s.ell(x, y, r, r * .7) & ~s.alpha
        s.put(m, STEAM[1])
        s.put(m & s.ell(x + .5, y - .5, r * .7, r * .55), STEAM[2])
    s.stamp(WHEEL, 7, 8, KEY)
    return s


PROPS = {
    "steam_vent": lambda: {"idle": [steam_vent("idle")], "warn": [steam_vent("warn", f) for f in range(4)],
                           "blast": [steam_vent("blast", f) for f in range(2)]},
    "steam_column": lambda: {"blast": [steam_column(f) for f in range(4)]},
    "conveyor": lambda: {"run": [conveyor(f) for f in range(4)]},
    "furnace": lambda: {"idle": [furnace(f) for f in range(4)]},
    "anvil_stack": lambda: {"idle": [anvil_stack()]},
    "crucible": lambda: {"idle": [crucible(f) for f in range(4)]},
    "chain_hoist": lambda: {"idle": [chain_hoist(f) for f in range(4)]},
    "pipe_valve": lambda: {"idle": [pipe_valve(f) for f in range(4)]},
}

EDGE_OK = {"steam_vent": ("bottom", "top"), "steam_column": ("top", "bottom"), "conveyor": ("left", "right", "bottom"),
           "furnace": ("bottom",), "anvil_stack": ("bottom",), "crucible": ("bottom",), "chain_hoist": ("top",),
           "pipe_valve": ("bottom",)}
