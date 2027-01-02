"""The resource nodes players harvest: node_vein, node_plant, node_pool, node_scrap.

One animation per kind (docs/PROFESSIONS.md) plus `spent`, the one used-up look every kind of a
sheet falls back to. Each kind has its own silhouette and its own shape of ore, leaf or wreck, so
none is told apart by colour alone. The loops are calm: one glint that travels, one sway.
"""
from __future__ import annotations

import artkit as kit
from artkit import BONE, EARTH, EMBER, GOLD, INK, LEATHER, MOSS, SLATE, STEEL, STONE, TEAL, VIOLET, Spr, ramp

R = kit.R

COPPER = ramp("3a1a30", "74322f", "b5533a", "e4894a", "fbc07a", "ffecc0")
RUST = ramp("2c1a30", "5c2c34", "8c4636", "b8683f", "dc9458", "f4c88c")
SOOT = ramp("17101f", "2a1c2a", "3f2b34", "5a3f42", "7b5a54", "a58272")
QUARTZ = ramp("33305c", "6668a0", "a0aad4", "d4def0", "f6f6f2", "ffffff")
STAR = ramp("1c1d44", "3a4684", "6c86c8", "a9c6ee", "e2f2fc", "ffffff")
GALE = ramp("1a3a4c", "2f7076", "58b0a0", "9fe0c4", "def8dc", "ffffff")
SAND = ramp("33293f", "5c4c58", "8a7672", "b7a48e", "dccdac", "f4ead0")
ROSE = ramp("361c46", "713a70", "b4628e", "e596a8", "f9cbc4", "fff0e4")
ASH = ramp("221c30", "433b4c", "6b6270", "978d94", "c2b9b4", "e6dfd0")
MUD = ramp("20182a", "38293a", "574239", "7a6144", "a48858", "cdb67c")
BOG = ramp("1b1c2c", "2e3634", "4a5238", "6c7040", "9c9a50", "d8d080")
WATER = ramp("14173a", "1f2f62", "2c5490", "4686b8", "86c0dc", "d6f2f0")
SKY = ramp("22405a", "3a6e86", "68a6b0", "a2d6cc", "d8f4e2", "ffffff")


# --- helpers ---------------------------------------------------------------------------------
def edge(m, dx, dy):
    """The pixels of a mask whose neighbour in direction (dx, dy) lies outside it."""
    return m & ~R.shift(m, -dx, -dy)


def piece(s, m, r, tones=(2, 3, 4), sep=None, lit=((0, -1), (1, 0)), dark=((0, 1), (-1, 0))):
    """A flat plane with a lit top/right edge and a dark bottom/left edge (tones = dark, middle,
    light). Where it lies over something else a line of the colour `sep` parts the two."""
    s.put(R.dilate(m) & ~m & s.alpha, r[0] if sep is None else sep)
    s.put(m, r[tones[1]])
    for d in dark:
        s.put(edge(m, *d), r[tones[0]])
    for d in lit:
        s.put(edge(m, *d), r[tones[2]])


def rock(s, outline, r, base, facets, cracks=()):
    """A boulder of flat planes: silhouette points, base tone, then (points, tone) on top."""
    m = s.poly(outline)
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    s.put(m, r[base])
    for pts, t in facets:
        s.put(s.poly(pts) & m, r[t])
    for pts in cracks:
        s.put(s.line(*pts) & m, r[0])
    return m


def crystal(s, base, tip, w, r, tones=(1, 2, 3, 4), sep=None, cap=0.72):
    """A six-sided crystal from base to tip: dark face, ridge, lit face, bright cut at the point."""
    (bx, by), (tx, ty) = base, tip
    n = ((tx - bx) ** 2 + (ty - by) ** 2) ** 0.5
    ux, uy = (tx - bx) / n, (ty - by) / n
    px, py = -uy, ux                                        # to the right of the way up
    if px < 0:
        px, py = -px, -py
    sx, sy = bx + ux * n * cap, by + uy * n * cap

    def at(x, y, k):
        return x + px * w * k, y + py * w * k
    m = s.poly([at(bx, by, -0.8), at(sx, sy, -1), (tx, ty), at(sx, sy, 1), at(bx, by, 0.8)])
    s.put(R.dilate(m) & ~m & s.alpha, r[0] if sep is None else sep)
    s.put(m, r[tones[1]])
    s.put(m & s.poly([at(bx, by, 0.1), at(sx, sy, 0.15), at(sx, sy, 1.6), at(bx, by, 1.6)]), r[tones[2]])
    s.put(m & s.poly([at(bx, by, -1.6), at(sx, sy, -1.6), at(sx, sy, -0.55), at(bx, by, -0.5)]), r[tones[0]])
    s.put(m & s.poly([at(sx, sy, 0), (tx - ux, ty - uy), (tx + 1, ty - 1), at(sx, sy, 1.6)]), r[tones[3]])
    return m


def glint(s, spots, f, core, arm):
    """One glint that travels over the spots: a point that opens to a cross and is gone again."""
    k = [None, 0, 1, 2][f % 4]
    if k is None or k >= len(spots):
        return
    x, y = spots[k]
    if k == 1:
        s.put(s.px((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)), arm)
        s.put(s.px((x, y)), core)
    else:
        s.put(s.px((x, y), (x + 1, y)), core)


def tidy(s):
    """Lone dull pixels take the commonest colour beside them; hot, gold and ink ones may stay."""
    keep = {tuple(c) for c in (INK, *EMBER, *GOLD)}
    src = s.rgba.copy()
    for y in range(1, s.h - 1):
        for x in range(1, s.w - 1):
            c = tuple(src[y, x])
            if not c[3] or c in keep:
                continue
            box = [tuple(src[y + j, x + i]) for j in (-1, 0, 1) for i in (-1, 0, 1) if i or j]
            if c not in box:
                near = [n for n in box if n[3] and n != tuple(INK)]
                if near:
                    s.rgba[y, x] = max(sorted(set(near)), key=near.count)


def done(s):
    s.outline()
    return s


SWAY = (0, 1, 0, -1)
LATE = (-1, 0, 1, 0)


# --- veins (32 x 32) ---------------------------------------------------------------------------
def copper(f):
    """A tall split boulder with one broad, jagged seam of native copper running through it, a
    lump of it standing out of the top."""
    s = Spr(32)
    m = rock(s, [(2, 31), (2, 23), (5, 15), (9, 8), (14, 6), (20, 6), (26, 10), (29, 17), (30, 25), (30, 31)], STONE, 2, [
        ([(0, 32), (0, 14), (8, 8), (7, 19), (10, 32)], 1),
        ([(8, 9), (13, 5), (17, 6), (13, 14), (7, 17)], 3),
        ([(25, 9), (31, 16), (31, 24), (25, 20)], 3),
        ([(15, 32), (19, 27), (31, 28), (31, 32)], 1)],
        cracks=[[(23, 23), (27, 26)], [(9, 12), (8, 15)]])
    seam = s.poly([(1, 28), (4, 21), (8, 22), (10, 16), (14, 16), (15, 10), (17, 3.5), (22, 2), (26, 5), (25, 10), (22, 12),
                   (23, 16), (18, 18), (17, 22), (13, 23), (12, 28), (7, 27), (4, 30)])
    seam &= m | s.rect(14, 2, 27, 12)
    s.put(R.dilate(seam) & ~seam & s.alpha, STONE[0])
    s.put(seam, COPPER[3])
    s.put(seam & ~R.shift(R.shift(R.shift(seam, -1, -1), -1, -1), 0, -1), COPPER[2])
    s.put(edge(seam, 0, 1), COPPER[1])
    s.put(edge(seam, 0, -1), COPPER[4])
    s.put(seam & s.poly([(17, 3), (22, 1), (26, 5), (20, 6)]), COPPER[4])
    lump = s.poly([(18, 28), (19, 24), (23, 23), (26, 25), (25, 29), (20, 29.5)])
    s.put(R.dilate(lump) & ~lump, STONE[0])
    s.put(lump, COPPER[2])
    s.put(lump & s.poly([(18, 25), (23, 22), (27, 25), (25, 27)]), COPPER[3])
    s.put(edge(lump, 0, -1), COPPER[4])
    glint(s, [(7, 24), (15, 18), (21, 7)], f, COPPER[5], COPPER[5])
    return done(s)


def cube(s, cx, cy, r):
    """A block of iron seen on its corner: lit rim, three steel faces, rust at the foot."""
    h = r * 0.55
    whole = s.poly([(cx - r, cy - h), (cx, cy - 2 * h), (cx + r, cy - h), (cx + r, cy + h), (cx, cy + 2 * h), (cx - r, cy + h)])
    s.put(R.dilate(whole) & ~whole, INK)
    s.put(whole, STEEL[2])
    s.put(whole & s.rect(0, 0, int(cx) - 1, 31), STEEL[1])
    foot = whole & ~R.shift(R.shift(R.shift(whole, 0, -1), 0, -1), 0, -1)
    s.put(foot, RUST[3])
    s.put(foot & s.rect(0, 0, int(cx) - 1, 31), RUST[2])
    top = s.poly([(cx - r, cy - h), (cx, cy - 2 * h), (cx + r, cy - h), (cx, cy)]) & whole
    s.put(top, STEEL[3])
    s.put(edge(top, 0, 1) | edge(top, 0, -1) & s.rect(int(cx), 0, 31, 31), STEEL[4])


def iron(f):
    """A slab of layered stone with big square iron blocks pushed out of the beds, rusting below."""
    s = Spr(32)
    rock(s, [(2, 31), (3, 23), (5, 20), (5, 10), (9, 6), (17, 8), (24, 13), (26, 20), (29, 24), (30, 31)], STONE, 2, [
        ([(0, 32), (0, 0), (8, 7), (8, 20), (6, 32)], 1),
        ([(5, 11), (9, 5), (18, 8), (12, 12)], 3),
        ([(24, 13), (27, 20), (31, 25), (24, 24)], 3)],
        cracks=[[(5, 20), (13, 18)], [(5, 15), (13, 14)]])
    cube(s, 20, 10, 7)
    cube(s, 18, 21.5, 7)
    cube(s, 7, 23.5, 4.4)
    foot = s.poly([(2, 32), (2, 28), (6, 26.5), (12, 28), (17, 29), (23, 26), (28, 25), (30, 28), (30, 32)])
    s.put(R.dilate(foot) & ~foot & s.alpha, INK)
    s.put(foot, STONE[2])
    s.put(edge(foot, 0, -1), STONE[3])
    s.put(s.rect(2, 30, 30, 31) & foot, STONE[1])
    glint(s, [(7, 21), (20, 17), (21, 6)], f, STEEL[5], STEEL[5])
    return done(s)


def prism(f):
    """A fan of tall prisms out of a low, dark foot."""
    s = Spr(32)
    crystal(s, (12, 28), (3.5, 14), 2.4, TEAL, (1, 2, 3, 4))
    crystal(s, (20, 28), (28.5, 12), 2.6, TEAL, (1, 2, 3, 4))
    crystal(s, (15, 28), (12, 2.5), 3.4, TEAL, (1, 2, 3, 4), cap=0.78)
    crystal(s, (19, 29), (21, 9), 2.6, TEAL, (2, 3, 4, 5))
    crystal(s, (10, 30), (8, 20), 2.0, TEAL, (2, 3, 4, 5))
    rock(s, [(2, 31), (3, 27), (7, 26), (11, 28), (16, 26), (22, 27), (26, 24), (29, 27), (30, 31)], SLATE, 2, [
        ([(0, 32), (0, 29), (14, 30), (31, 29), (31, 32)], 1), ([(22, 26), (26, 23), (30, 27), (25, 28)], 3)])
    glint(s, [(12, 20), (13, 11), (12, 5)], f, TEAL[5], TEAL[5])
    return done(s)


def glowquartz(f):
    """A cracked-open geode: a thick stone shell with pale, softly lit quartz bursting out of it."""
    s = Spr(32)
    rock(s, [(4, 31), (2, 25), (2, 17), (5, 10), (10, 6), (15, 8), (22, 12), (28, 16), (30, 22), (29, 27), (26, 31)], STONE, 2, [
        ([(0, 32), (0, 10), (5, 10), (5, 22), (10, 32)], 1),
        ([(4, 12), (10, 5), (16, 7), (12, 11), (7, 15)], 3), ([(25, 14), (31, 20), (30, 27), (26, 22)], 3),
        ([(8, 29), (28, 27), (28, 32), (6, 32)], 1)])
    hollow = s.poly([(7, 19), (10, 12), (15, 10), (22, 14), (26, 19), (24, 25), (18, 28), (11, 27), (8, 24)])
    s.put(R.dilate(hollow) & ~hollow, QUARTZ[2])
    s.put(hollow, VIOLET[1])
    for b, t, w, c in (((14, 24), (9.5, 14), 2.0, 0), ((21, 25), (27, 11), 2.4, 0), ((17, 26), (18, 3), 3.4, 1),
                       ((12.5, 27), (12, 18), 2.2, 1), ((22.5, 27), (23, 18), 2.0, 1)):
        crystal(s, b, t, w, QUARTZ, (2, 3, 4, 5) if c else (1, 2, 3, 4), cap=0.75)
    s.put(s.poly([(9, 26), (12, 25), (18, 26.5), (23, 24.5), (26, 26), (20, 30), (12, 30)]), STONE[3])
    s.put(s.poly([(9, 27.4), (18, 28), (26, 27), (20, 31), (12, 31)]), STONE[1])
    glint(s, [(12, 21), (17, 16), (18, 8)], f, EMBER[5], EMBER[5])
    return done(s)


def cinderite(f):
    """A crooked black chimney of slag, split by one hot crack."""
    s = Spr(32)
    m = rock(s, [(2, 31), (5, 24), (8, 22), (9, 14), (12, 11), (12, 4), (16, 2), (19, 6), (20, 12), (24, 15), (25, 22),
                 (29, 26), (30, 31)], SOOT, 2, [
        ([(0, 32), (4, 23), (9, 21), (9, 12), (13, 10), (12, 2), (14, 3), (14, 13), (11, 23), (10, 32)], 1),
        ([(16, 2), (20, 5), (21, 12), (25, 15), (25, 22), (22, 20), (20, 14), (17, 9)], 3),
        ([(23, 25), (26, 23), (31, 29), (27, 29)], 3)])
    crack = (s.poly([(14, 3), (17, 4), (16, 9), (19, 13), (16, 17), (20, 22), (18, 26), (19, 31), (13, 31), (15, 26),
                     (13, 21), (13, 16), (15, 12), (13, 8)])
             | s.poly([(16, 20), (24, 17), (25, 20), (18, 24)]) | s.poly([(15, 23), (8, 25), (5, 29), (9, 28), (15, 27)])) & m
    s.put(crack, EMBER[2])
    inner = crack & ~edge(crack, 0, 1) & ~edge(crack, -1, 0)
    s.put(inner, EMBER[3])
    hot = [(14, 24), (15, 18), (15, 11), (14, 4)][f]        # the heat climbs the crack
    s.put(inner & s.ell(hot[0] + 1.5, hot[1] + 2, 4, 4), EMBER[4])
    return done(s)


def starsteel(f):
    """A fallen star: a dark lump bristling with long blue-white needles."""
    s = Spr(32)
    c = (16, 21)
    for deg, n, w in ((-172, 12, 1.5), (-8, 12, 1.5), (-150, 14, 1.8), (-30, 14, 1.8), (-128, 15, 2.0),
                      (-54, 16, 2.0), (-106, 14, 1.8), (-82, 18.5, 2.3)):
        t = kit.polar(*c, n, deg)
        crystal(s, c, t, w, STAR, (1, 2, 3, 4), cap=0.5)
    rock(s, [(6, 31), (5, 27), (9, 22), (14, 19), (19, 19), (24, 23), (27, 28), (26, 31)], SLATE, 1, [
        ([(14, 18), (20, 18), (25, 23), (19, 23)], 3), ([(9, 23), (14, 19), (19, 23), (18, 28), (11, 28)], 2)])
    glint(s, [(8, 13), (17, 8), (24, 12)], f, STAR[5], STAR[5])
    return done(s)


def galeglass(f):
    """Fins of glass bent by a wind that never stops, on a pale sandstone foot."""
    s = Spr(32)
    fins = (((4, 28), (4, 19), (9, 12), (17, 10), (12, 16), (11, 22), (12, 29)),
            ((10, 29), (9, 17), (14, 8), (26, 2.5), (19, 10), (17, 19), (19, 29)),
            ((18, 29), (18, 21), (22, 15), (30, 13), (25, 18), (24, 24), (25, 29)))
    for k in (0, 2, 1):
        m = s.blob(fins[k]) & s.rect(1, 1, 30, 30)
        s.put(R.dilate(m) & ~m & s.alpha, GALE[0])
        s.put(m, GALE[2])
        s.put(m & ~R.shift(R.shift(m, 1, 0), 1, 0), GALE[1])
        lit = m & ~R.shift(R.shift(m, -1, 0), -1, 0)
        s.put(lit, GALE[3])
        s.put(edge(m, 0, -1) & R.shift(m, 0, -1), GALE[4])
    rock(s, [(2, 31), (3, 27), (8, 25), (14, 27), (20, 25), (27, 26), (30, 31)], SAND, 2, [
        ([(0, 32), (0, 29), (31, 29), (31, 32)], 1), ([(3, 26), (8, 24), (12, 27), (5, 28)], 3),
        ([(18, 26), (21, 24), (28, 26), (25, 28)], 3)])
    glint(s, [(11, 20), (14, 12), (21, 6)], f, GALE[5], GALE[5])
    return done(s)


def vein_spent(_f=0):
    """Broken open and emptied: a low cracked stump, one dark socket, chips where the ore was."""
    s = Spr(32)
    rock(s, [(4, 31), (5, 23), (8, 17), (12, 16), (14, 20), (18, 22), (23, 22), (26, 25), (27, 31)], STONE, 2, [
        ([(0, 32), (4, 20), (8, 19), (8, 32)], 1), ([(6, 21), (8, 16), (13, 15), (14, 21), (10, 21)], 3),
        ([(17, 21), (24, 21), (27, 26), (19, 24)], 3)])
    s.put(s.poly([(11, 24), (15, 22), (21, 25), (22, 28), (17, 30), (12, 28)]), STONE[0])
    s.put(s.poly([(12, 28), (22, 27), (22, 29), (17, 31)]), STONE[3])
    for x, y, w in ((25, 27, 5), (2, 28, 4)):
        piece(s, s.poly([(x, 31), (x, y + 1), (x + w * 0.5, y), (x + w, y + 2), (x + w, 31)]), STONE, (1, 2, 3), sep=INK)
    return done(s)


# --- plants (24 x 24) ----------------------------------------------------------------------------
def soil(s, x0=6, x1=17):
    m = s.rect(x0, 22, x1, 23) | s.rect(x0 + 2, 21, x1 - 2, 21)
    s.put(m & ~s.alpha, MUD[2])
    s.put(s.rect(x0, 23, x1, 23), MUD[1])


def leaf(s, base, tip, w, r, tones=(2, 3, 4), vein=None, bend=0.0):
    """A broad pointed leaf; its upper half is lit, the midrib may carry a colour."""
    (bx, by), (tx, ty) = base, tip
    dx, dy = tx - bx, ty - by
    n = (dx * dx + dy * dy) ** 0.5
    px, py = -dy / n, dx / n
    mx, my = bx + dx * 0.55 + px * bend, by + dy * 0.55 + py * bend
    m = s.blob([(bx, by), (mx + px * w, my + py * w), (tx, ty), (mx - px * w, my - py * w)])
    s.put(R.dilate(m) & ~m & s.alpha, r[0])
    up = 1 if py < 0 or (py == 0 and px > 0) else -1
    s.put(m, r[tones[0]])
    s.put(m & s.poly([(bx, by), (mx, my), (tx, ty), (mx + px * w * 2 * up, my + py * w * 2 * up)]), r[tones[1]])
    s.put(edge(m, 0, -1) & R.shift(m, -1, 0), r[tones[2]])
    if vein is not None:
        s.put(s.line((int(bx), int(by)), (int(mx), int(my)), (int(bx + dx * 0.8), int(by + dy * 0.8))) & m, vein)
    return m


def moss(f):
    """Three fat cushions with golden spore stalks."""
    s = Spr(24)
    sw = SWAY[f]
    for x, y, h, d in ((6, 16, 6, 0), (12, 12, 7, 1), (18, 15, 6, 0)):
        t = x + (sw if d else LATE[f])
        s.put(s.line((x, y), (x, y - h // 2), (t, y - h)), MOSS[3])
        s.put(s.px((t, y - h), (t, y - h - 1)), GOLD[4])
        s.put(s.px((t - 1, y - h)), GOLD[3])
    for cx, cy, rx, ry in ((12.5, 17.5, 6, 6), (6.4, 20, 4, 4.4), (17.6, 19.8, 4, 4.8), (11.6, 22, 4, 3)):
        m = s.ell(cx, cy, rx, ry) & s.rect(1, 1, 22, 22)
        s.put(R.dilate(m) & ~m & s.alpha, MOSS[1])
        s.put(m, MOSS[2])
        s.put(m & s.ell(cx + 0.6, cy - ry * 0.35, rx * 0.86, ry * 0.75), MOSS[3])
        s.put(m & s.ell(cx + 1.2, cy - ry * 0.62, rx * 0.5, ry * 0.34), MOSS[4])
    s.put(s.rect(3, 22, 20, 22) & s.alpha, MOSS[1])
    return done(s)


def hearthleaf(f):
    """A rosette of broad leaves with glowing midribs around one small warm bud."""
    s = Spr(24)
    a, b = SWAY[f], LATE[f]
    soil(s)
    leaf(s, (11, 20), (6 + b, 4), 3.4, MOSS, (2, 2, 3), GOLD[3], bend=-1)
    leaf(s, (12, 20), (17 + b, 3.5), 3.4, MOSS, (2, 2, 3), GOLD[3], bend=1)
    leaf(s, (11, 21), (2.4, 11.5 + a * 0.5), 3.2, MOSS, (3, 3, 4), EMBER[3], bend=1)
    leaf(s, (12, 21), (21.4, 11 - a * 0.5), 3.2, MOSS, (3, 3, 4), EMBER[3], bend=-1)
    bud = s.blob([(9.6, 18), (10, 15), (11.8 + a * 0.4, 11.5), (13.6, 15), (14, 18), (11.8, 20)])
    piece(s, bud, EMBER, (2, 3, 4), sep=MOSS[0])
    s.stamp(["b..c", "bbcc", ".bc."], 10, 18, {"b": MOSS[2], "c": MOSS[3]})
    tidy(s)
    return done(s)


BELL = ["...bc...",
        "..bccd..",
        ".abccdd.",
        ".abbccd.",
        ".abbccd.",
        "aabbccdd",
        "a.bb.cc."]
BELL_S = ["..cc..",
          ".bcd..",
          ".bccd.",
          "abbcd.",
          "abbccd",
          "a.bc.c"]


def bellcap(f):
    """Bell-shaped caps nodding from bent stalks."""
    s = Spr(24)
    key = {"a": VIOLET[1], "b": VIOLET[2], "c": VIOLET[3], "d": VIOLET[4]}
    soil(s)
    stalk = s.limb([(11, 22), (10, 14), (11, 6), (15, 3.5), (17.5, 5)], 1.3, 0.7)
    s.put(stalk, BONE[2])
    s.put(edge(stalk, 1, 0) | edge(stalk, 0, -1), BONE[3])
    low = s.limb([(9, 22), (8.5, 16), (7, 12.5), (5.5, 13)], 1.2, 0.7)
    s.put(R.dilate(low) & ~low & s.alpha, BONE[0])
    s.put(low, BONE[2])
    s.put(edge(low, 1, 0), BONE[3])
    for art, x, y in ((BELL, 14 + min(SWAY[f], 0), 5), (BELL_S, 3 + LATE[f], 13)):
        w = len(art[0])
        s.put(s.rect(x + w // 2 - 1, y + len(art) - 1, x + w // 2, y + len(art)), GOLD[4])
        s.stamp(art, x, y, key)
    bud = s.blob([(13, 22), (13, 18.5), (15, 16.5), (17.5, 18.5), (17.5, 22)])
    piece(s, bud, VIOLET, (2, 3, 4))
    return done(s)


def glimmercap(f):
    """A family of wide, flat caps, tallest in the middle, with lit gills."""
    s = Spr(24)
    lit = f in (1, 2)
    for x, top, w, foot in ((12, 4, 8, 22), (5.6, 12, 3.8, 22), (18.4, 11, 3.8, 22), (12, 16, 3.4, 22)):
        st = s.rect(int(x) - 1, top + 3, int(x), foot)
        s.put(R.dilate(st) & ~st & s.alpha, TEAL[0])
        s.put(st, BONE[2])
        s.put(edge(st, 1, 0), BONE[3])
        m = s.ell(x, top + 3.4, w, 4.2 if w > 5 else 3.4) & s.rect(0, 0, 23, int(top) + 3)
        s.put(R.dilate(m) & ~m & s.alpha, TEAL[0])
        s.put(m, TEAL[3])
        s.put(edge(m, 0, -1) | edge(m, 1, 0), TEAL[4])
        s.put(m & s.rect(0, 0, int(x) - w // 2 - 1, 23), TEAL[2])
        under = s.rect(int(x - w * 0.62), int(top) + 4, int(x + w * 0.62) - 1, int(top) + 4)
        s.put(under, TEAL[5] if lit else TEAL[4])
    s.put(s.rect(8, 4, 9, 4) | s.rect(12, 5, 15, 5), TEAL[5])
    s.put(s.rect(5, 23, 18, 23), MUD[1])
    if lit:
        s.put(s.px((21, 7 - f), (21, 8 - f), (2, 9 - f), (2, 10 - f)) & ~s.alpha, TEAL[4])
    return done(s)


def prismbloom(f):
    """A cut-glass lotus on a thin stem; the light runs from petal to petal."""
    s = Spr(24)
    a = SWAY[f]
    soil(s, 7, 16)
    s.put(s.line((11, 22), (11, 17), (11 + a, 12)) | s.line((12, 22), (12, 17), (12 + a, 12)), MOSS[2])
    leaf(s, (11, 21), (4, 17), 1.8, MOSS, (1, 2, 3))
    leaf(s, (12, 21), (19, 16.5), 1.8, MOSS, (2, 3, 4))
    c = (11.5 + a, 13.5)
    petals = [(-164, 9.5, 2.1), (-16, 9.5, 2.1), (-134, 11, 2.4), (-46, 11, 2.4), (-90, 12, 2.9)]
    for k, (deg, n, w) in enumerate(petals):
        hot = k == [0, 2, 4, 3][f]
        crystal(s, c, kit.polar(*c, n, deg), w, ROSE if k < 2 else QUARTZ, (2, 3, 4, 5) if hot else (1, 2, 3, 4), cap=0.55)
    s.put(s.ell(c[0], c[1] - 1, 1.6, 1.6), GOLD[4])
    tidy(s)
    return done(s)


def ashmoss(f):
    """Grey chimney lichen: stiff cups with embers inside."""
    s = Spr(24)
    for k, (x, top, w) in enumerate(((5, 14, 2), (18, 12, 2), (11, 8, 3), (15, 15, 2), (8, 17, 2))):
        m = s.poly([(x - w * 0.5, 23), (x - w - 0.4, top), (x + w + 0.6, top), (x + w * 0.5 + 0.6, 23)])
        s.put(R.dilate(m) & ~m & s.alpha, ASH[0])
        s.put(m, ASH[2])
        s.put(edge(m, -1, 0), ASH[1])
        s.put(edge(m, 1, 0), ASH[3])
        s.put(s.rect(x - w, top, x + w, top + 1) & m, ASH[4])
        s.put(s.rect(x - w + 1, top, x + w - 1, top), EMBER[4] if k % 4 == f else EMBER[3])
        s.put(s.rect(x - w + 1, top + 1, x + w - 1, top + 1), EMBER[2] if k % 4 == f else ASH[1])
    for x, y, r in ((4.6, 21.4, 3), (19, 21.4, 3), (11.6, 21.6, 4.4)):
        m = s.ell(x, y, r, 3.2) & s.rect(2, 1, 21, 22)
        piece(s, m, ASH, (1, 2, 3))
    tidy(s)
    return done(s)


def emberroot(f):
    """A split bulb pushing out of the ground, fire in the cracks, a crest of crimson leaves."""
    s = Spr(24)
    a, b = SWAY[f], LATE[f]
    for t, w in (((5 + b, 4), 1.7), ((19 + b, 4), 1.7), ((12 + a, 1.8), 2.0)):
        leaf(s, (12, 13), t, w, kit.CRIMSON, (1, 2, 3))
    bulb = s.blob([(3.5, 18), (6, 13), (10, 12), (12, 10.5), (14, 12), (18, 13), (20.5, 18), (17, 22.8), (7, 22.8)])
    s.put(R.dilate(bulb) & ~bulb & s.alpha, INK)
    s.put(bulb, RUST[2])
    s.put(bulb & s.ell(13.5, 15, 6.5, 4.5), RUST[3])
    s.put(bulb & s.rect(0, 0, 6, 23), RUST[1])
    cr = (s.line((12, 12), (11, 15), (13, 18), (11, 22)) | s.line((13, 12), (12, 15), (14, 18), (12, 22))
          | s.line((13, 18), (17, 16), (18, 17)) | s.line((11, 16), (7, 18), (6, 20))) & bulb
    s.put(cr, EMBER[4] if f in (1, 2) else EMBER[3])
    s.put(s.rect(3, 22, 20, 23) & ~bulb, MUD[1])
    s.put(s.rect(6, 22, 17, 22), MUD[2])
    s.put(s.rect(5, 23, 18, 23), MUD[1])
    return done(s)


HEAD = ["..e.e.e",
        "...eeee",
        ".bcdde.",
        "abccde.",
        "abbcd..",
        ".abb..."]


def windthistle(f):
    """Two stalks blown flat, barbed heads trailing their down in the wind."""
    s = Spr(24)
    a, b = SWAY[f], LATE[f]
    soil(s, 3, 13)
    key = {"a": ROSE[1], "b": ROSE[2], "c": ROSE[3], "d": GALE[3], "e": GALE[4]}
    for pts, d, x, y in ((((6, 22), (6, 15), (8, 9), (13 + a, 6.5)), a, 12, 2),
                         (((10, 22), (11, 18), (14, 15), (17 + b, 14.5)), b, 14, 10)):
        m = s.limb(pts, 0.9, 0.7)
        s.put(m, MOSS[2])
        s.put(edge(m, 0, -1), MOSS[3])
        s.stamp(HEAD, x + d, y, key)
    leaf(s, (7, 21), (2, 14.5), 1.5, MOSS, (1, 2, 3))
    leaf(s, (9, 22), (17, 20), 1.4, MOSS, (1, 2, 3))
    s.outline()
    for x, y in ((20, 7), (21, 1)):
        s.put(s.px((x - 1 + f % 2, y + f % 2), (x + f % 2, y + f % 2)) & ~s.alpha, GALE[4])
    return s


def plant_spent(_f=0):
    """Cut back: bare soil, three clean stubs and one dropped leaf."""
    s = Spr(24)
    soil(s, 4, 19)
    s.put(s.rect(6, 21, 17, 22), MUD[2])
    s.put(s.rect(7, 21, 12, 21), MUD[3])
    for x, h in ((8, 4), (12, 6), (15, 3)):
        s.put(s.rect(x, 22 - h, x + 1, 21), MOSS[2])
        s.put(s.rect(x, 22 - h, x + 1, 22 - h), MOSS[5])
    return done(s)


# --- pools (48 x 16) -----------------------------------------------------------------------------
JOINTS = (7, 13, 21, 28, 35, 41)


def basin(s, bank, r, f, tones=(1, 2, 3)):
    """An upright ring of stones and the flat water in it: a dark far edge, one long calm ripple
    that drifts and one short one."""
    ring = s.ell(24, 8, 21.6, 4.8)
    s.put(ring | s.rect(3, 8, 44, 14), bank[2])
    s.put(edge(ring, 0, -1), bank[4])
    w = s.ell(24, 8.2, 19.6, 3.8)
    s.put(w, r[tones[1]])
    s.put(w & s.rect(0, 0, 47, 5), r[tones[0]])
    x = 9 + f * 2
    s.put(s.rect(x, 7, x + 8, 7) & w, r[tones[2]])
    s.put(s.rect(37 - f * 2, 9, 41 - f * 2, 9) & w, r[tones[2]])
    return w


def rim(s, r, joints=JOINTS):
    """The near side of the ring: one clean lit lip along the water, stones below it."""
    w = s.ell(24, 8.2, 19.6, 3.8)
    m = (s.rect(3, 8, 44, 14) | s.rect(2, 9, 45, 14)) & ~w & ~s.rect(5, 0, 42, 8)
    s.put(m, r[2])
    lip = edge(m, 0, -1)
    s.put(lip, r[4])
    s.put(R.shift(lip, 0, 1) & m & s.rect(0, 0, 9, 15) | R.shift(lip, 0, 1) & m & s.rect(38, 0, 47, 15), r[3])
    s.put(s.rect(2, 14, 45, 14), r[1])
    for x in joints:
        s.put(s.rect(x, 0, x, 15) & m & ~lip, r[0])


def mud(f):
    """A bog hole in the bank: a mudskip looks out and blinks; reeds on one side."""
    s = Spr(48, 16)
    basin(s, EARTH, BOG, f, (2, 3, 4))
    s.stamp([".yy...yy.", ".yk...yk.", "ccdddddcc", "bbcccccbb", ".bbbbbbb."] if f != 2 else
            [".........", ".cc...cc.", "ccdddddcc", "bbcccccbb", ".bbbbbbb."], 26, 4,
            {"y": GOLD[4], "k": INK, "b": LEATHER[1], "c": LEATHER[2], "d": LEATHER[4]})
    s.put(s.rect(24, 9, 36, 9), BOG[5])
    rim(s, EARTH, ())
    for x, top, d in ((5, 2, SWAY[f]), (9, 4, LATE[f])):
        s.put(s.line((x, 13), (x, 8), (x + d, top + 3)), MOSS[4])
        s.put(s.rect(x + d, top, x + d + 1, top + 3), LEATHER[4])
        s.put(s.rect(x + d, top, x + d, top + 3), LEATHER[3])
    s.stamp(["dcddcdcdd", "bcbc.bc.b", ".b.b..b.."], 27, 12, {"b": MOSS[2], "c": MOSS[3], "d": MOSS[4]})
    s.stamp(["111.", "2221", "2221"], 17, 12, {"1": STONE[4], "2": STONE[3]})
    s.stamp(["c..d", "cd.d", ".cc."], 5, 11, {"c": MOSS[3], "d": MOSS[4]})
    return done(s)


def deep(f):
    """A clear, dark pool between cut stones; a bellfin circles with its golden sail out."""
    s = Spr(48, 16)
    w = basin(s, STONE, WATER, f, (1, 2, 4))
    x = 21 + f * 2
    s.stamp(["....gg......", "...ghhg.....", "g.gghhhg....", "hggbbbbbbb..", ".gbbbbbbbbbk", ".aaaaaaaaaaa"], x - 2, 3,
            {"a": WATER[0], "b": WATER[3], "g": GOLD[2], "h": GOLD[4], "k": INK})
    s.put(s.rect(x - 3, 9, x + 10, 9) & w, WATER[4])
    s.stamp([".dddd..", "cccdddd", ".bbcc.."], 8, 8, {"b": MOSS[1], "c": MOSS[3], "d": MOSS[4]})
    rim(s, STONE)
    s.stamp(["ccd..", "bccdb", ".b.ab"], 2, 7, {"a": MOSS[2], "b": MOSS[2], "c": MOSS[3], "d": MOSS[4]})
    return done(s)


def glow(f):
    """Teal light from below; a lanternray's tail lamp wanders under the surface."""
    s = Spr(48, 16)
    w = basin(s, SLATE, TEAL, f, (2, 3, 4))
    x = [18, 20, 22, 20][f]
    s.put(s.poly([(x - 2, 8), (x + 4, 5), (x + 9, 8), (x + 4, 11)]) & w, TEAL[1])
    s.put(s.rect(x + 9, 7, x + 12, 7), TEAL[1])
    s.put(s.rect(x + 12, 5, x + 14, 7), EMBER[4])
    s.put(s.rect(x + 13, 5, x + 14, 6), EMBER[5])
    crystal(s, (6, 13), (3.5, 1.5), 1.8, TEAL, (2, 3, 4, 5))
    crystal(s, (9, 13), (10.5, 5), 1.5, TEAL, (2, 3, 4, 5))
    crystal(s, (42, 13), (44, 3), 1.7, TEAL, (2, 3, 4, 5))
    rim(s, SLATE)
    return done(s)


def slag(f):
    """Molten runoff under plates of black crust; one bubble swells and bursts."""
    s = Spr(48, 16)
    w = basin(s, SOOT, EMBER, f, (2, 3, 4))
    s.put(edge(w, 0, -1), EMBER[1])
    for x, y, n in ((8, 6, 8), (18, 9, 7)):
        m = s.rect(x, y, x + n, y + 1) | s.rect(x + 1, y - 1, x + n - 2, y - 1)
        s.put(m & w, SOOT[1])
        s.put(edge(m, 0, -1) & w, SOOT[4])
    r = [1.4, 2.2, 3.2, 0][f]
    if r:
        m = s.ell(31, 8.4 - r * 0.4, r, r)
        s.put(R.dilate(m) & ~m & s.alpha, EMBER[1])
        s.put(m, EMBER[4])
        s.put(edge(m, 0, 1) | edge(m, -1, 0), EMBER[3])
    else:
        s.put(s.rect(29, 8, 33, 8), EMBER[1])
        s.put(s.rect(26, 4, 26, 5) | s.rect(30, 2, 30, 3) | s.rect(33, 5, 33, 6), EMBER[4])
    rim(s, SOOT)
    return done(s)


def sky(f):
    """A bright pool in pale sandstone that mirrors a cloud; a skyskate glides just above it."""
    s = Spr(48, 16)
    w = basin(s, SAND, SKY, f, (2, 3, 5))
    s.put((s.rect(12, 9, 20, 9) | s.rect(14, 8, 18, 8)) & w, SKY[4])
    x, y = 27 + [0, 1, 2, 1][f], [3, 2, 2, 3][f]
    s.put(s.rect(x - 2, 9, x + 7, 9) & w, SKY[1])
    art = (["....dd..", "...cdd..", "bbccdddd", ".abbccc."], ["b......d", "bbc..cdd", ".bbccdd.", "a.abbc.."])[f in (1, 2)]
    s.stamp(art, x, y, {"a": ROSE[1], "b": ROSE[2], "c": ROSE[3], "d": ROSE[4]})
    s.put(s.line((x, y + 3), (x - 3, y + 4)), ROSE[2])
    rim(s, SAND)
    return done(s)


def pool_spent(_f=0):
    """Fished out: the level has dropped, the far wall is bare, the rest lies flat and dull."""
    s = Spr(48, 16)
    basin(s, STONE, STONE, 0, (1, 1, 1))
    s.put(s.ell(24, 10, 14, 2.4), SLATE[0])
    s.put(s.rect(15, 9, 23, 9), SLATE[3])
    rim(s, STONE)
    return done(s)


# --- scrap (32 x 24) -----------------------------------------------------------------------------
WOODY = LEATHER


def roots(f):
    """One huge root that curls over on itself, thinner ones tied round it, a drop of resin inside."""
    s = Spr(32, 24)

    def root(pts, r0, r1, t=(2, 3, 4)):
        m = s.limb(kit.spline(pts, closed=False, steps=6), r0, r1) & s.rect(2, 1, 29, 23)
        s.put(R.dilate(m) & ~m & s.alpha, INK)
        s.put(m, WOODY[t[1]])
        s.put(m & ~R.shift(m, 1, -1), WOODY[t[0]])
        s.put(edge(m, 0, -1), WOODY[t[2]])
    root([(10, 24), (13, 16), (20, 12), (27, 6), (28 + f, 3)], 1.7, 0.8, (1, 2, 3))
    root([(2.5, 23), (4, 18), (4, 11), (2.8, 7)], 1.5, 0.8, (1, 2, 3))
    s.put(s.rect(16, 9, 17, 11), WOODY[1])
    s.put(s.ell(17, 13.4, 3.2, 3.8), INK)
    root([(27, 25), (27.5, 14), (22, 6), (13, 4.5), (7, 9), (8, 15), (13, 15)], 3.2, 1.3)
    s.put(s.ell(17, 13, 2.2, 2.8), GOLD[3])
    s.put(s.ell(16.4, 14, 1.6, 1.8), GOLD[2])
    s.put(s.rect(17, 11 + f, 18, 12 + f), GOLD[5])
    root([(3, 23.5), (9, 20), (17, 20.5), (23, 18), (29.5, 21)], 1.9, 1.2)
    s.stamp(["ccd..", "bccdd", ".b.b."], 10, 2, {"b": MOSS[2], "c": MOSS[3], "d": MOSS[4]})
    tidy(s)
    return done(s)


def wheel(s, cx, cy, r):
    m = s.ell(cx, cy, r, r)
    hole = s.ell(cx, cy, r - 2, r - 2)
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    s.put(m & ~hole, WOODY[3])
    s.put(edge(m, 0, -1) | edge(m, 1, 0) & s.rect(0, 0, 31, int(cy)), WOODY[4])
    s.put(edge(m, 0, 1), WOODY[2])
    s.put(hole, INK)
    s.put((s.rect(int(cx) - 1, int(cy - r) + 2, int(cx), int(cy + r) - 2)
           | s.rect(int(cx - r) + 2, int(cy) - 1, int(cx + r) - 2, int(cy))) & hole, WOODY[4])
    s.put(s.rect(int(cx) - 1, int(cy) - 1, int(cx), int(cy)), STEEL[4])


def wagon(f):
    """A covered cart down on one side: bare hoops, a last rag of canvas, one wheel still on."""
    s = Spr(32, 24)
    hoop = s.limb(kit.spline([(4, 15), (4.4, 8), (8, 5), (11.6, 8), (12, 14)], closed=False, steps=5), 0.9)
    s.put(hoop, WOODY[3])
    s.put(edge(hoop, 0, -1), WOODY[4])
    s.put(s.rect(26, 8, 27, 12), WOODY[2])
    hem = [(28, 9 + f), (26, 7), (24, 11 + f), (21, 9), (18, 12 + f), (16, 9), (13, 12)]
    rag = s.poly([(13, 12), (13, 7), (15, 4), (18, 3), (21, 3.6), (23, 2), (26, 2), (28.4, 5), *hem])
    s.put(R.dilate(rag) & ~rag & s.alpha, INK)
    s.put(rag, BONE[3])
    s.put(rag & (s.poly([(12, 13), (12, 5), (15, 5), (16, 10)]) | s.poly([(20, 3), (22, 3), (22, 10), (20, 10)])), BONE[2])
    s.put(edge(rag, 0, -1), BONE[4])
    box = s.poly([(2, 14), (29, 10), (28, 16), (5, 21)])
    s.put(R.dilate(box) & ~box & s.alpha, INK)
    s.put(box, WOODY[2])
    s.put(s.poly([(2, 14), (29, 10), (29, 13), (3, 17.4)]), WOODY[3])
    s.put(edge(box, 0, -1), WOODY[4])
    s.put(edge(s.poly([(2, 14), (29, 10), (29, 13), (3, 17.4)]), 0, 1), WOODY[1])
    wheel(s, 23, 17.5, 5.6)
    felled = s.poly([(4, 24), (5, 21.4), (15, 21.4), (17, 24)])
    s.put(R.dilate(felled) & ~felled & s.alpha, INK)
    s.put(felled, WOODY[3])
    s.put(edge(felled, 0, -1), WOODY[4])
    s.put(s.rect(8, 22, 12, 22), INK)
    if f:
        s.put(s.rect(22, 16, 22, 17), STEEL[5])
    return done(s)


def fossil(f):
    """A great coiled shell half out of the rock, resin in its chambers."""
    s = Spr(32, 24)
    rock(s, [(2, 23), (3, 18), (8, 15), (24, 14), (29, 18), (30, 23)], SLATE, 2, [
        ([(0, 24), (0, 21), (31, 21), (31, 24)], 1), ([(22, 13), (30, 17), (30, 20), (24, 18)], 3)])
    m = s.ell(15, 12, 11, 10.4) | s.poly([(22, 17), (25, 11), (30, 9), (30, 14), (27, 20), (20, 21)])
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    s.put(m, BONE[3])
    s.put(m & ~s.ell(16.5, 10.5, 11, 10.4) & s.rect(0, 0, 20, 23), BONE[2])
    s.put(edge(m, 0, -1), BONE[4])
    for deg in (-160, -125, -90, -55, -20):
        a, b = kit.polar(15, 12, 7, deg), kit.polar(15, 12, 10, deg)
        s.put(s.line((int(a[0]), int(a[1])), (int(b[0]), int(b[1]))) & m, BONE[1])
    inner = s.ell(15, 12.5, 6.6, 6.2)
    s.put(inner, BONE[1])
    s.put(s.ell(15.4, 12.8, 5.4, 5), BONE[3])
    s.put(s.ell(15.6, 13, 3.4, 3.2), BONE[1])
    s.put(s.ell(15.6, 13, 2.4, 2.2), GOLD[3])
    s.put(s.rect(15 + f, 11 + f, 16, 12), GOLD[5])
    s.put(s.poly([(4, 24), (6, 20), (14, 21), (24, 20), (28, 24)]) & s.rect(0, 0, 31, 23), SLATE[2])
    s.put(s.line((6, 20), (14, 21)) | s.line((15, 21), (24, 20)), SLATE[4])
    s.put(s.rect(5, 23, 27, 23), SLATE[1])
    return done(s)


def cog(s, cx, cy, r, r0):
    m = s.ell(cx, cy, r, r)
    for k in range(8):
        x, y = kit.polar(cx, cy, r + 0.7, k * 45 + r0)
        m |= s.rect(int(x) - 1, int(y) - 1, int(x), int(y))
    m &= s.rect(1, 1, 30, 22)
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    s.put(m, GOLD[2])
    s.put(m & s.ell(cx + 1, cy - 1.4, r, r), GOLD[3])
    s.put(s.ell(cx, cy, r * 0.42, r * 0.42), INK)


def engine(f):
    """An iron block with a jammed flywheel and a piston that still twitches."""
    s = Spr(32, 24)
    piece(s, s.rect(3, 13, 28, 22), STEEL, (1, 2, 3))
    s.put(s.rect(3, 18, 28, 18), STEEL[0])
    s.put(s.rect(2, 22, 29, 23), STEEL[1])
    for x in (20, 24):
        s.put(s.rect(x, 20, x + 1, 20), STEEL[4])
    y = 7 + f
    piece(s, s.rect(22, y - 2, 23, 12), STEEL, (3, 4, 4), sep=INK)
    piece(s, s.rect(19, y - 4, 26, y - 2), GOLD, (1, 2, 3), sep=INK)
    piece(s, s.rect(20, 10, 25, 14), STEEL, (1, 2, 4), sep=INK)
    cog(s, 11, 11.5, 7.2, 10 + 22 * f)
    s.put(s.rect(12 + f, 5, 14 + f, 5), GOLD[4])
    return done(s)


def boiler(f):
    """A burst brass boiler on its side, still warm behind the tear."""
    s = Spr(32, 24)
    piece(s, s.poly([(21, 8), (22, 2), (27, 1.5), (27, 9)]), STEEL, (1, 2, 3))
    s.put(s.rect(21, 2, 28, 3), STEEL[3])
    m = s.blob([(2, 14), (4, 8), (10, 6.5), (22, 6.5), (28, 8), (30, 14), (28, 20.5), (22, 22), (10, 22), (4, 20.5)])
    s.put(R.dilate(m) & ~m & s.alpha, INK)
    s.put(m, GOLD[2])
    s.put(m & s.rect(0, 17, 31, 23), GOLD[1])
    s.put(m & s.rect(0, 9, 31, 10), GOLD[3])
    for x in (8, 23):
        s.put(s.rect(x, 0, x + 1, 23) & m, GOLD[1])
        s.put(s.rect(x + 1, 0, x + 1, 16) & m, GOLD[3])
    tear = s.poly([(12, 9), (15, 11), (17, 8), (19, 12), (22, 13), (19, 16), (20, 20), (15, 18), (12, 20), (13, 15), (10, 13)])
    s.put(tear, INK)
    s.put(tear & s.ell(16, 15.5, 3.4 + f * 0.6, 2.6 + f * 0.6), EMBER[3 if f else 2])
    s.put(tear & s.ell(16, 16, 1.8, 1.4), EMBER[4])
    s.put(s.rect(4, 22, 7, 23) | s.rect(24, 22, 27, 23), STEEL[1])
    return done(s)


def chime(f):
    """A leaning rack of brass tubes, long to short; the last one has dropped."""
    s = Spr(32, 24)
    for a, b in (((4, 22), (5, 4)), ((28, 22), (26, 6))):
        piece(s, s.limb([a, b], 1.4), WOODY, (2, 3, 4))
    piece(s, s.poly([(2, 3), (3, 1.5), (30, 4.5), (30, 8), (2, 5.5)]), WOODY, (2, 3, 4), sep=INK)
    for k, (x, n) in enumerate(((9, 12), (13, 10), (17, 8), (21, 5))):
        x += f if k in (1, 2) else 0
        t = s.rect(x - 1, 8, x + 1, 8 + n)
        s.put(R.dilate(t) & ~t & s.alpha, INK)
        s.put(s.rect(x - 1, 7, x + 1, 7), INK)
        s.put(t, GOLD[3])
        s.put(s.rect(x - 1, 9, x - 1, 8 + n), GOLD[2])
        s.put(s.rect(x - 1, 8, x + 1, 8), GOLD[4])
        s.put(s.rect(x - 1, 8 + n, x + 1, 8 + n), GOLD[1])
    s.stamp([".KKKKKKKKKK.", "KffggggggghK", "KffggggggghK", "KKKKKKKKKKKK"], 13, 20,
            {"K": INK, "f": GOLD[2], "g": GOLD[3], "h": GOLD[4]})
    g = (9, 11) if f == 0 else (14, 13)
    s.put(s.rect(g[0], g[1], g[0], g[1] + 1), GOLD[5])
    return done(s)


def scrap_spent(_f=0):
    """Picked over: a low heap of splinters and a bent hoop, nothing left worth taking."""
    s = Spr(32, 24)
    hoop = s.ell(19, 19, 5.6, 5.6) & ~s.ell(19, 19, 3.6, 3.6) & s.rect(0, 0, 31, 20)
    piece(s, hoop, STEEL, (1, 2, 3))
    heap = s.poly([(4, 24), (7, 21.5), (13, 20), (21, 20.4), (27, 22), (29, 24)])
    s.put(R.dilate(heap) & ~heap & s.alpha, INK)
    s.put(heap, MUD[2])
    s.put(edge(heap, 0, -1), MUD[3])
    s.put(s.rect(5, 23, 27, 23) & heap, MUD[1])
    for pts in ([(4, 22), (12, 14.5), (14, 16), (7, 23)], [(11, 23), (11, 21), (23, 19.6), (24, 21.6)]):
        piece(s, s.poly(pts), WOODY, (1, 2, 3), sep=INK)
    tidy(s)
    return done(s)


# --- tables ------------------------------------------------------------------------------------
def rows(kinds, spent, n, tide, dusk, eaves):
    """tide, dusk, eaves: the kinds of the Slackwater, the Plumbless and the Eaves, drawn in tide_nodes.py, dusk_nodes.py
    and eaves_nodes.py (which use the helpers above, so they are imported late). Their rows come after `spent`."""
    def draw():
        from . import dusk_nodes, eaves_nodes, tide_nodes
        return {**{k: [fn(f) for f in range(n)] for k, fn in kinds.items()}, "spent": [spent()],
                tide: [getattr(tide_nodes, tide)(f) for f in range(n)],
                dusk: [getattr(dusk_nodes, dusk)(f) for f in range(n)],
                eaves: [getattr(eaves_nodes, eaves)(f) for f in range(n)]}
    return draw


PROPS = {
    "node_vein": rows({"copper": copper, "iron": iron, "prism": prism, "glowquartz": glowquartz, "cinderite": cinderite,
                       "starsteel": starsteel, "galeglass": galeglass}, vein_spent, 4, "pearlstone", "starlead", "heartwood_beam"),
    "node_plant": rows({"moss": moss, "hearthleaf": hearthleaf, "bellcap": bellcap, "glimmercap": glimmercap,
                        "prismbloom": prismbloom, "ashmoss": ashmoss, "emberroot": emberroot,
                        "windthistle": windthistle}, plant_spent, 4, "saltlavender", "duskbell", "beeswort"),
    "node_pool": rows({"mud": mud, "deep": deep, "glow": glow, "slag": slag, "sky": sky}, pool_spent, 4, "black", "dusk", "rain_bath"),
    "node_scrap": rows({"roots": roots, "wagon": wagon, "fossil": fossil, "engine": engine, "boiler": boiler,
                        "chime": chime}, scrap_spent, 2, "hull", "counterweight", "button_tin"),
}
