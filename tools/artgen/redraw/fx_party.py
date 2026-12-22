"""Friendly effects around the player and the party: healing, growth, revival, team strikes, marks and pings.

Light is drawn as leaves and ribbons: a tapered body, a pale core or a hollow middle, four-point glints. The
marks (hunt, pings, latch) are little objects and carry an ink outline. Offsets are measured from the anchor.
"""
from __future__ import annotations

import artkit as kit
from artkit import CRIMSON, EMBER, GOLD, INK, INK2, TEAL, Spr
from redraw.fx_kit import ROSE, SMEAR, SOLID, VEIL, a, arc, glint, mote, shell

R = kit.R
LEAF = kit.ramp("1f4a3a", "3a7a46", "62ac4c", "9ad45c", "ccf08a", "f4ffd2")      # healing light


# --- shared strokes --------------------------------------------------------------------------
def ribbon(s, pts, width, lead=0.6):
    """A brush stroke through the points: thin, thick at `lead` (0..1 of its length), thin again."""
    line = kit.spline(pts, closed=False, steps=6)
    n = len(line) - 1
    m = R.empty(s.w, s.h)
    for i in range(n):
        t = i / n
        k = t / lead if t < lead else (1 - t) / (1 - lead)
        r = max(0.62, round(width / 2 * kit.ease_out(k), 6))
        m |= R.tapered(s.w, s.h, line[i], line[i + 1], r, r)
    return m


def lit(s, mask, ramp, body=3, core=5, alpha=SOLID):
    """A ribbon of light: coloured body, one pale line inside."""
    s.put(mask, a(ramp[body], alpha))
    s.put(shell(mask), ramp[core])


def petal(s, base, tip, width, bend, ramp, body=2):
    """A leaf of light from base to tip: see-through body, solid rim, a pale edge on the side of the light."""
    (x0, y0), (x1, y1) = base, tip
    dx, dy = x1 - x0, y1 - y0
    length = round((dx * dx + dy * dy) ** 0.5, 6)

    def rib(t, side):
        k = bend * 4 * t * (1 - t) + side * width / 2 * kit.sin(3.14159 * t ** 0.8)
        return x0 + dx * t - dy / length * k, y0 + dy * t + dx / length * k

    ts = [i / 12 for i in range(13)]
    m = s.poly([rib(t, 1) for t in ts] + [rib(t, -1) for t in reversed(ts)])
    m |= s.line(rib(0.8, 0), tip)
    inner = R.erode(m)
    s.put(m, ramp[3])
    s.put(inner, a(ramp[body], SMEAR))
    edge = m & ~R.shift(m, -1, 1)
    s.put(edge, ramp[4])
    if width >= 6:
        s.put(inner & R.shift(edge, -1, 0), ramp[5])


def sliver(s, x, y, ramp, lean=0):
    """What is left of a leaf: a little leaning flake, 2 px wide and 5 high."""
    s.put(s.rect(x, y, x + 1, y + 2), ramp[4])
    s.put(s.rect(x - lean, y + 3, x - lean + 1, y + 4) | s.px((x + (lean > 0), y - 1)), ramp[3])


def motes(s, cx, cy, spots, ramp):
    """Drifting lights: (dx, dy, tone, tall)."""
    for dx, dy, tone, tall in spots:
        mote(s, cx + dx, cy + dy, ramp, tone, tall)


# --- healing and growth ----------------------------------------------------------------------
def heal_aura():
    """Two leaf-green ribbons curl up round the body. Only their passes in front are drawn, thin at the sides."""
    glints = [((4, 25, 1), (27, 11, 2)), ((4, 22, 2), (27, 8, 1)), ((4, 19, 1), (27, 34, 1)),
              ((27, 31, 2), (5, 10, 1)), ((27, 28, 1), (5, 7, 2)), ((4, 28, 1), (26, 14, 1))]
    out = []
    for f in range(6):
        s = Spr(32, 48)
        for a0, a1 in ((-10, 75), (105, 185), (205, 262), (285, 335)):
            s.put(arc(s, 16, 43, 14.5, a0 + f * 10, a1 + f * 10, 5, 0.5, 0.22), a(LEAF[3], SMEAR))
        for k in range(4):
            y = 54 - 17 * k - 17 * f / 6           # where this pass crosses the middle of the body
            size = min(1, (y - 3) / 9, (41 - y) / 7)
            if size < 0.25:
                continue
            pts = [(4.5, y - 7), (3, y - 3), (8, y + 1), (16, y + 1.6), (24, y + 4.5), (29, y + 8.5)]
            m = ribbon(s, [(x, min(yy, 44)) for x, yy in pts], 1.5 + 2.6 * size, lead=0.42)
            m &= s.rect(1, 1, 30, 46)
            s.put(m, LEAF[3])
            s.put(m & ~R.shift(m, 0, -1), LEAF[2])
            s.put(shell(m), LEAF[5])
        for x, y, n in glints[f]:
            glint(s, x, y, n, LEAF)
        out.append(s)
    return out


def rest():
    """A rest at a shrine or waypoint: a low ring of lantern light opens round the feet, two warm breaths curl up
    beside the sitter, embers rise and go out. The middle stays open: the player sits in it."""
    cx, cy = 32, 60
    n = 14
    rise = [(-22, 0, 1), (20, 1, 0), (-13, 3, 1), (24, 4, 1), (12, 5, 0), (-25, 6, 0), (-17, 7, 1), (17, 8, 1)]
    out = []
    for f in range(n):
        s = Spr(64, 72)
        t = f / (n - 1)
        # The ring on the ground: swells, then breaks up into short arcs.
        r = 9 + 20 * kit.ease_out(min(1, t * 1.7))
        if f < 9:
            for a0 in (-20, 100, 220):
                s.put(arc(s, cx, cy, r, a0 + f * 4, a0 + 128 + f * 4, 9 if f in (2, 3, 4, 5) else 6, 0.5, 0.3),
                      a(EMBER[3], SMEAR))
                s.put(arc(s, cx, cy, r, a0 + f * 4, a0 + 122 + f * 4, 4.5, 0.5, 0.3), GOLD[4])
        elif f < 12:
            for a0 in range(0, 360, 60):
                s.put(arc(s, cx, cy, r, a0 + f * 5, a0 + (13 - f) * 12 + f * 4, 4, 0.5, 0.3), a(GOLD[3], SMEAR))
        # Two breaths of warm air, one a little behind the other.
        for side, late in ((-1, 0), (1, 1)):
            g = f - 1 - late
            if not 0 <= g <= 9:
                continue
            y = cy - 6 - 4.3 * g
            size = min(1, (g + 1) / 3, (10 - g) / 4)
            x = cx + side * (17 + 2.5 * kit.sin(g * 0.8))
            pts = [(x, y + 11), (x + side * 4, y + 5), (x + side * 1, y - 1), (x - side * 5, y - 6), (x - side * 3, y - 11)]
            m = ribbon(s, pts, 1.4 + 3.4 * size, lead=0.45)
            m &= s.rect(1, 1, 62, 70)
            s.put(m, a(EMBER[4], SOLID if g < 7 else SMEAR))
            if g < 7:
                s.put(shell(m), GOLD[5])
        # Embers rise all the way; the late ones end as glints.
        for dx, born, big in rise:
            g = f - born
            if not 0 <= g <= 7:
                continue
            x = round(cx + dx + 2 * kit.sin(g * 0.9 + dx))
            y = round(cy - 4 - 6.2 * g + 0.2 * g * g)
            if g in (3, 4) and big:
                glint(s, x, y, 2, GOLD)
            else:
                mote(s, x, y, GOLD, 5 if g < 5 else 3, g < 5)
        out.append(s)
    return out


def level_up():
    """A flower of lantern light opens at the feet, shoots up as a crown of five uneven rays, falls to motes."""
    cx, cy = 32, 52
    flowers = [
        [((-4, 1), (-11, -6), 5, 2), ((4, 1), (12, -5), 5, -2), ((0, 1), (1, -11), 7, 0)],
        [((-5, 1), (-25, -7), 7, 4), ((5, 1), (26, -5), 7, -4), ((-3, 0), (-15, -20), 8, 3),
         ((3, 0), (17, -18), 8, -3), ((0, 0), (1, -26), 9, 0)],
        [((-9, -2), (-26, -24), 6, 4), ((9, -2), (27, -20), 6, -4), ((-6, -7), (-14, -38), 7, 3),
         ((6, -7), (16, -34), 7, -3), ((0, -14), (1, -48), 8, 0)],
        [((-18, -17), (-28, -33), 4, 2), ((19, -14), (29, -28), 4, -2), ((-10, -26), (-16, -44), 5, 1),
         ((11, -23), (18, -41), 5, -1), ((0, -34), (1, -50), 5, 0)],
    ]
    rings = [14, 25, 29, None]
    out = []
    for petals, ring in zip(flowers, rings):
        s = Spr(64)
        if ring:
            for a0, a1 in ((20, 75), (108, 165)):
                s.put(arc(s, cx, cy + 1, ring, a0, a1, 7, 0.5, 0.24), a(GOLD[3], SMEAR))
        for base, tip, width, bend in petals:
            petal(s, (cx + base[0], cy + base[1]), (cx + tip[0], cy + tip[1]), width, bend, GOLD, body=3)
        out.append(s)
    glint(out[2], cx + 1, cy - 46, 3)
    for x, y, n in ((1, -44, 3), (-22, -20, 1), (24, -16, 1)):
        glint(out[3], cx + x, cy + y, n)
    s = Spr(64)
    for x, y, lean in ((-27, -38, 1), (27, -34, -1), (-15, -48, 1), (16, -46, -1), (-19, -27, 1), (21, -23, -1)):
        sliver(s, cx + x, cy + y, GOLD, lean)
    glint(s, cx + 1, cy - 47, 2)
    out.append(s)
    s = Spr(64)
    motes(s, cx, cy, ((-28, -43, 3, 0), (27, -40, 3, 0), (-7, -44, 3, 0), (10, -41, 3, 0)), GOLD)
    glint(s, cx - 16, cy - 49, 1)
    glint(s, cx + 17, cy - 48, 1)
    out.append(s)
    return out


SPROUT = [["....W....", "...WJW...", "..WJ.JW..", ".JJ...JJ.", "JI.....IJ"],
          ["....W....", "...WWW...", "..WWJWW..", ".WJJ.JJW.", "WJI...IJW", "JI.....IJ"]]
SPROUT_KEY = {"W": TEAL[5], "J": TEAL[4], "I": TEAL[3]}


def skill_up():
    """The everyday cousin: one turn of gold light winds up, a teal chevron pops out of its end."""
    cx, cy = 24, 50
    spiral = [(-6, 0), (11, -1), (17, -8), (4, -14), (-11, -17), (-14, -24), (-3, -30), (9, -33), (8, -39), (0, -42)]
    spans = [(0, 4), (0, 6), (2, 8), (4, 10)]
    out = []
    for f, (lo, hi) in enumerate(spans):
        s = Spr(48, 56)
        pts = [(cx + x, cy + y) for x, y in spiral[lo:hi]]
        lit(s, ribbon(s, pts, (4, 4.6, 4.2, 3.2)[f], 0.7), GOLD)
        out.append(s)
    s = out[3]
    s.stamp(SPROUT[0], cx - 4, cy - 48, SPROUT_KEY)
    s = Spr(48, 56)
    s.stamp(SPROUT[1], cx - 4, cy - 49, SPROUT_KEY)
    s.stamp(SPROUT[0], cx - 4, cy - 42, {k: a(TEAL[3], SMEAR) for k in "WJI"})
    glint(s, cx - 12, cy - 38, 1)
    glint(s, cx + 12, cy - 41, 1)
    motes(s, cx, cy, ((9, -32, 3, 1), (-9, -28, 3, 1)), GOLD)
    out.append(s)
    s = Spr(48, 56)
    s.stamp(SPROUT[0], cx - 4, cy - 49, {"W": TEAL[4], "J": TEAL[3], "I": TEAL[2]})
    motes(s, cx, cy, ((-14, -42, 3, 0), (13, -45, 3, 0)), GOLD)
    out.append(s)
    return out


# --- revive ----------------------------------------------------------------------------------
HEART = [                                   # a flame with the two shoulders of a heart
    "......o......",
    "......oo.....",
    ".....oyo.....",
    "..oo.oyyo.oo.",
    ".oyyooyyooyyo",
    ".oyyyyywyyyyo",
    ".oyyywwwwyyyo",
    ".RoyywwwwyyoR",
    "..Royywwyyo..",
    "...Roywyoo...",
    "....Royo.....",
    ".....Ro......",
]
EMBERLET = ["..o..", ".oyo.", "oywyo", "oywyo", ".oyo.", "..R.."]
HEART_KEY = {"o": EMBER[3], "y": EMBER[4], "w": EMBER[5], "R": ROSE[2]}


def revive():
    """Two wings of warm light close round the fallen one like hands, a heart takes fire, the wings lift."""
    cx, cy = 32, 58
    # feathers of the right wing, outer one first: base, tip, width, bend
    wings = [
        [((9, 1), (28, -5), 5, 1), ((7, 0), (26, -13), 6, 1), ((5, -1), (19, -20), 6, 1)],
        [((8, 1), (28, -21), 6, 5), ((6, 1), (22, -30), 7, 5), ((3, 0), (13, -33), 6, 4)],
        [((5, 1), (18, -34), 7, 11), ((3, 1), (7, -40), 7, 11)],
        [((4, 0), (11, -39), 6, 11), ((2, -1), (3, -44), 7, 11)],
        [((11, -9), (24, -42), 6, 8), ((9, -12), (14, -49), 6, 8)],
        [((21, -22), (27, -43), 5, 4), ((17, -28), (20, -51), 5, 4)],
    ]
    out = []
    for f, feathers in enumerate(wings):
        s = Spr(64)
        for k, (base, tip, width, bend) in enumerate(feathers):
            for side in (-1, 1):
                petal(s, (cx + side * base[0], cy + base[1]), (cx + side * tip[0], cy + tip[1]), width, side * bend,
                      ROSE if k == 0 else EMBER)
        out.append(s)
    out[2].stamp(EMBERLET, cx - 2, cy - 18, HEART_KEY)
    for f, dy in ((3, -22), (4, -24), (5, -25)):
        out[f].stamp(HEART, cx - 6, cy + dy, HEART_KEY)
    s = Spr(64)
    s.stamp(EMBERLET, cx - 2, cy - 24, HEART_KEY)
    for x, y, lean in ((-28, -46, 1), (27, -46, -1), (-18, -53, 1), (17, -53, -1), (-22, -33, 1), (21, -31, -1)):
        sliver(s, cx + x, cy + y, EMBER, lean)
    out.append(s)
    s = Spr(64)
    glint(s, cx, cy - 26, 1, EMBER)
    motes(s, cx, cy, ((-22, -51, 3, 0), (21, -53, 3, 0), (-8, -40, 3, 0), (9, -43, 2, 0)), EMBER)
    out.append(s)
    return out


# --- team strikes ----------------------------------------------------------------------------
def kindred_strike():
    """A gold and a teal cut sweep in from two sides, cross, and become one star."""
    gold = [(3, 13), (13, 14), (25, 22), (34, 33), (40, 45)]
    teal = [(44, 9), (33, 12), (23, 21), (13, 33), (7, 45)]
    out = []
    for f in range(3):
        s = Spr(48)
        lo, hi, width = ((0, 3, 5), (0, 5, 6.6), (1, 5, 4.4))[f]
        for pts, ramp in ((teal, TEAL), (gold, GOLD)):
            m = ribbon(s, pts[lo:hi], width, 0.72 if f == 0 else 0.6)
            s.put(R.dilate(m) & ~s.alpha, a(ramp[2], SMEAR))
            s.put(m, ramp[3])
            s.put(shell(m, 1, -1) | shell(m), ramp[4])
            s.put(shell(m, n=2), ramp[5])
        out.append(s)
    star(out[2], 24, 24, 15, 3)
    s = Spr(48)
    star(s, 24, 24, 20, 2.6)
    for x, y, ramp in ((13, 11, GOLD), (-14, -14, GOLD), (12, -15, TEAL), (-14, 11, TEAL)):
        sliver(s, 24 + x, 24 + y, ramp, 1 if x * y < 0 else -1)
    out.append(s)
    s = Spr(48)
    glint(s, 24, 24, 3)
    motes(s, 24, 24, ((17, 16, 3, 0), (-18, -16, 3, 0)), GOLD)
    motes(s, 24, 24, ((16, -18, 3, 0), (-19, 15, 3, 0)), TEAL)
    out.append(s)
    return out


def star(s, cx, cy, n, k):
    """The joined star, arms n long and 2k wide at the root: upright gold, level teal, one pale heart."""
    c = (cx + 0.5, cy + 0.5)
    for ramp, tips in ((TEAL, ((n, 0), (-n, 0))), (GOLD, ((0, n), (0, -n)))):
        for dx, dy in tips:
            side = (k if dy else 0, k if dx else 0)
            m = s.poly([(c[0] - side[0], c[1] - side[1]), (c[0] + dx, c[1] + dy), (c[0] + side[0], c[1] + side[1])])
            s.put(m, ramp[3])
            s.put(shell(m), ramp[4])
    s.put(s.ell(c[0], c[1], k + 1.5, k + 1.5), GOLD[4])
    s.put(s.ell(c[0], c[1], k, k), GOLD[5])


def charge_ready():
    """Two arcs snap shut round the weapon hand, a sharp glint says: now."""
    x, y = 30, 24
    out = []
    for r, thick, turn, span in ((15.7, 4.4, -60, 100), (11.7, 5, -20, 145), (8.2, 3.6, 20, 170)):
        s = Spr(48)
        for k, ramp in enumerate((GOLD, EMBER)):
            a0 = turn + 180 * k
            m = arc(s, x + 0.5, y + 0.5, r, a0, a0 + span, thick, 0.72)
            lit(s, m, ramp, 3, 5 if k == 0 else 4)
        out.append(s)
    glint(out[1], x, y, 1)
    glint(out[2], x, y, 5)
    s = Spr(48)
    s.put(s.rect(x - 9, y, x + 9, y) | s.rect(x, y - 13, x, y + 9), GOLD[4])
    s.put(s.rect(x - 4, y, x + 4, y) | s.rect(x, y - 6, x, y + 4) | s.rect(x - 1, y - 1, x + 1, y + 1), GOLD[5])
    motes(s, x, y, ((9, -9, 3, 0), (-10, 8, 3, 0)), GOLD)
    out.append(s)
    return out


# --- places and things -----------------------------------------------------------------------
def discovery():
    """An old stone wakes: a tall fan of teal light with one gold band stands up from the ground."""
    cx, cy = 24, 60
    # rays: x at the foot, x at the top, relative height, ramp
    fan = [(-10, -20, 0.6, TEAL), (-6, -11, 0.86, TEAL), (0, 1, 1.0, GOLD), (6, 12, 0.76, TEAL), (10, 20, 0.5, TEAL)]
    rise = [(0.0, 0.24), (0.0, 0.66), (0.0, 1.0), (0.38, 1.03)]

    def ray(x0, x1, h, lo, hi, wide):
        """A long spindle between lo and hi (0..1 of the ray), widest at two thirds."""
        ribs = [(cx + 0.5 + x0 + (x1 - x0) * v, cy + 1 - 56 * h * v, wide * k)
                for v, k in ((lo + (hi - lo) * u, k) for u, k in ((0, 0.5), (0.35, 0.85), (0.65, 1), (0.85, 0.7), (1, 0.1)))]
        return s.poly([(x - w, y) for x, y, w in ribs] + [(x + w, y) for x, y, w in reversed(ribs)])

    out = []
    for lo, hi in rise:
        s = Spr(48, 64)
        for x0, x1, h, ramp in fan:
            s.put(ray(x0, x1, h, lo, hi, 3.4), a(ramp[3], VEIL))
            s.put(ray(x0, x1, h, lo, lo + (hi - lo) * 0.88, 1.9), a(ramp[3], SOLID if x0 else SMEAR))
            s.put(ray(x0, x1, h, lo, lo + (hi - lo) * 0.7, 1.05), ramp[4])
            s.put(ray(x0, x1, h, lo, lo + (hi - lo) * 0.36, 1.05), ramp[5])
        if lo == 0:
            for x0, x1 in ((-17, -12), (13, 17)):
                s.put(s.rect(cx + x0, cy, cx + x1, cy), TEAL[3])
        out.append(s)
    glint(out[2], cx - 14, cy - 40, 1, TEAL)
    glint(out[2], cx + 15, cy - 36, 2)
    glint(out[3], cx - 14, cy - 44, 2, TEAL)
    glint(out[3], cx + 16, cy - 42, 1)
    for stars, gold, teal in (
            (((-14, -47, 1, TEAL), (1, -52, 2, GOLD)), ((1, -42, 3, 1), (15, -45, 3, 1)),
             ((-10, -38, 3, 1), (10, -40, 3, 1), (-19, -32, 3, 1), (18, -28, 3, 1))),
            (((1, -55, 1, GOLD), (-9, -44, 1, TEAL)), ((14, -49, 3, 0),), ((11, -36, 2, 0), (-19, -38, 2, 0)))):
        s = Spr(48, 64)
        motes(s, cx, cy, gold, GOLD)
        motes(s, cx, cy, teal, TEAL)
        for x, y, n, ramp in stars:
            glint(s, cx + x, cy + y, n, ramp)
        out.append(s)
    return out


def glint_rich():
    """Three small glints wander up from a rich node, one after the other."""
    paths = ([(6, 17, 0), (6, 15, 1), (5, 12, 2), (5, 10, 1), (5, 8, 0), None],
             [None, (16, 19, 0), (16, 17, 1), (17, 14, 3), (17, 12, 1), (18, 10, 0)],
             [(12, 8, 1), (12, 6, 0), None, (10, 20, 0), (10, 18, 1), (11, 15, 2)])
    out = []
    for f in range(6):
        s = Spr(24)
        for path, ramp in zip(paths, (TEAL, GOLD, TEAL)):
            if path[f]:
                glint(s, *path[f], ramp)
        out.append(s)
    return out


# --- marks -----------------------------------------------------------------------------------
MARK_KEY = {"K": INK, "n": INK2, "f": GOLD[1], "g": GOLD[2], "h": GOLD[3], "i": GOLD[4], "j": GOLD[5],
            "A": CRIMSON[1], "B": CRIMSON[2], "C": CRIMSON[3], "D": CRIMSON[4], "E": CRIMSON[5],
            "R": EMBER[2], "o": EMBER[3], "y": EMBER[4], "w": EMBER[5]}
SKULL = [
    ".KK........KK.",
    "KDK........KEK",
    "KCDK.KKKK.KDEK",
    "KBCDKhiijKCDDK",
    ".KBBhiiiijCCK.",
    "..KghiiiijiK..",
    "..KgKKhiKKhK..",
    "..KgKxhixKhK..",
    "..KgKyhiyKhK..",
    "...KghKKhiK...",
    "...KfghhhfK...",
    "...KiKiiKiK...",
    "...KgKhhKhK...",
    "....KKKKKK....",
]


def hunt_mark():
    """The hunted one: a gold skull with crimson horns; coals glow up in its sockets."""
    out = []
    for dy, x, y in ((3, "B", "C"), (2, "C", "D"), (1, "D", "E"), (2, "C", "D")):
        s = Spr(16, 20)
        s.stamp(SKULL, 1, dy, {**MARK_KEY, "x": MARK_KEY[x], "y": MARK_KEY[y]})
        out.append(s)
    return out


CORAL = kit.ramp("5c1a3c", "a5344a", "e0524e", "ff6e5a", "ffa184", "ffe0c0")
LIME = kit.ramp("1c4a40", "2f7d50", "58b466", "8ce68c", "c2f6a8", "f2ffd8")
MAGENTA = kit.ramp("3c1050", "7a1c78", "c02c9c", "ff46c8", "ff8cdc", "ffd8f0")
PIN_HERE = [
    "......KKKKK......",
    "....KKhiijjKK....",
    "...KhiiiiijjjK...",
    "..KhiiKKKKKiijK..",
    ".KhiKKnnnnnKKiiK.",
    ".KhiKnnnynnnKijK.",
    "KhiKnnnyyRnnnKiiK",
    "KhiKnnRywyRnnKiiK",
    "KhiKnnoywwonnKiiK",
    "KhiKnnoywwonnKihK",
    "KghKnnRoyyonnKihK",
    ".KhiKnnRooRnKihK.",
    ".KghiKKnnnKKihhK.",
    "..KghiiKKKiihhK..",
    "...KghhiiihhhK...",
    "....KghhihhhK....",
    ".....KghhhhK.....",
    "......KghhK......",
    ".......KhK.......",
    "........K........",
]
PIN_HELP = [
    ".......KK........",
    "....KKKddK.......",
    "...KddKcdKKK.....",
    ".KKKcdKcdKddK....",
    "KddKcdKcdKcdK....",
    "KbcKcdKcdKcdK....",
    "KbcKcdKcdKcdKKKK.",
    "KbcKccKccKcdKKddK",
    "KbccccccccccKccdK",
    "KbccccccccccccdK.",
    "KbbcccccccccccdK.",
    ".KbbcccccccccdK..",
    ".KabbccccccccK...",
    "..KabbccccccdK...",
    "...KKKKKKKKKK....",
    "....KeeeeeeK.....",
    "....KdeeeeeK.....",
    ".....KabccK......",
    "......KbcK.......",
    ".......KK........",
]
PIN_LOOT = [
    "...KKKKKKKKKKK...",
    "..KcdddddddeedK..",
    ".KcdddddddddeedK.",
    "KbcccccccccccdddK",
    "KghhhhhhhhhhhhiiK",
    "KKKKKKKhhiKKKKKKK",
    "KaabbbKgKhKbbbbcK",
    "KbccccKghhKccccdK",
    "KbcccccKKKcccccdK",
    "KbcccccccccccccdK",
    "KaabbbbbbbbbbbbcK",
    "KfggggggggghhhhhK",
    "KKKKKKbcccdKKKKKK",
    ".....KabccdK.....",
    "......KbccK......",
    ".......KcK.......",
    "........K........",
]
PIN_DANGER = [
    "........K........",
    ".......KeK.......",
    "KK.....KdK.....KK",
    "KdK...KcddK...KeK",
    "KccK.KKcddKK.KddK",
    ".KccKKccddddKKdK.",
    ".KbcccccccdddddK.",
    "..KbccccccccddK..",
    "..KbKKcccccKKdK..",
    "KKKbKnKKcKKnKcKKK",
    "KccbKneKcKenKcddK",
    ".KKbcKKKcKKKcdKK.",
    "...KbcccccccdK...",
    "...KbccKcKccdK...",
    "....KbcKcKcdK....",
    "..KKKbccccccKKK..",
    "..KcccbccccddcK..",
    "...KKKKbccdKKK...",
    "......KbcdK......",
    ".......KcK.......",
    "........K........",
]


def pin_key(ramp):
    return {**MARK_KEY, **dict(zip("abcde", ramp[1:]))}


def ping_marks():
    """Four pins that point at a spot: a lantern, a raised hand, a chest, a spiked face."""
    pins = {"here": (PIN_HERE, GOLD), "help": (PIN_HELP, CORAL), "loot": (PIN_LOOT, LIME), "danger": (PIN_DANGER, MAGENTA)}
    lift = (0, 1, 2, 1)
    out = {}
    for name, (art, ramp) in pins.items():
        out[name] = []
        for f in range(4):
            s = Spr(24, 28)
            # ripple: a dash on both sides of the tip runs outwards and thins
            x0, x1, tone = ((2, 4, 4), (4, 6, 3), (6, 8, 2), None)[f] or (0, 0, 0)
            if tone:
                s.put(s.rect(12 - x1, 26, 12 - x0, 26) | s.rect(12 + x0, 26, 12 + x1, 26), ramp[tone])
            s.stamp(art, 4, 26 - len(art) - lift[f], pin_key(ramp))
            if name == "help":
                for x, y, d in (((2, 5, 1), (21, 4, -1)) if f % 2 else ((1, 9, 1), (20, 8, -1))):
                    s.put(s.px((x, y), (x + d, y + 1), (x + d, y + 2)), CORAL[4])
            out[name].append(s)
    return out


# --- threads and plates ----------------------------------------------------------------------
def tether_bead():
    """One bead of the thread between two foes: calm = round teal, a glint runs through; urgent = a jagged coal."""
    calm = ["..........", "...1221...", "..123321..", ".12300321.", "1230..0321", "1230..0321", ".12300321.", "..123321..",
            "...1221...", ".........."]
    out = {"calm": [], "urgent": []}
    for f in range(4):
        s = Spr(10)
        s.stamp(calm, 0, 0, {"0": TEAL[1], "1": TEAL[2], "2": TEAL[3], "3": TEAL[4]})
        x, y = ((1, 4), (3, 2), (5, 2), (7, 4))[f]
        s.put(s.rect(x, y, x + 1, y + 1), TEAL[5])
        out["calm"].append(s)
    small = ["..........", "....K.....", "...KoK....", "..KRoKKK..", "KKRoyooRKK", "KKRooyoRKK", "..KKKoRK..", "....KoK...",
             ".....K....", ".........."]
    big = ["....KK....", "...KoK.K..", "K.KRooKoK.", "KRKoyyoooK", ".KoywwyoRK", "KRoywwyoK.", "KoooyyoKRK", ".KoKooRK.K",
           "..K.KoK...", "....KK...."]
    for f in range(4):
        s = Spr(10)
        s.stamp((small, big, big, small)[f], 0, 0, {**MARK_KEY, **({"w": EMBER[4]} if f == 2 else {})})
        out["urgent"].append(s)
    return out


def plate_latch():
    """The latch over a pressure plate: eight runes in a shallow arch, one more alight in every frame."""
    out = []
    for lit_runes in range(9):
        s = Spr(28, 12)
        runes = [(2 + 3 * k + (k > 3), 9 - (0, 1, 2, 3, 3, 2, 1, 0)[k], k < lit_runes) for k in range(8)]
        for x, y, on in runes:
            s.put(s.rect(x - 1, y - (5 if on else 2), x + 2, y + 1), INK)
        for x, y, on in runes:
            if on:
                s.stamp(["55", "44", "44", "33", "33"], x, y - 4, dict(zip("345", TEAL[3:])))
            else:
                s.put(s.rect(x, y - 1, x + 1, y), TEAL[1])
        out.append(s)
    return out


VFX = {
    "heal_aura": dict(cell=(32, 48), anchor=(16, 45), fps=10, loop=True, draw=heal_aura,
                      note="Healing at the feet; one round or looped."),
    "rest": dict(cell=(64, 72), anchor=(32, 60), fps=12, loop=False, draw=rest,
                 note="Someone rests at a shrine or waypoint, at their feet."),
    "level_up": dict(cell=(64, 64), anchor=(32, 52), fps=12, loop=False, draw=level_up,
                     note="Level gained, at the feet."),
    "skill_up": dict(cell=(48, 56), anchor=(24, 50), fps=12, loop=False, draw=skill_up,
                     note="Skill level gained, at the feet."),
    "revive": dict(cell=(64, 64), anchor=(32, 58), fps=12, loop=False, draw=revive,
                   note="An ally gets up, at the feet."),
    "kindred_strike": dict(cell=(48, 48), anchor=(24, 24), fps=16, loop=False, draw=kindred_strike,
                           note="Two players' hits join, centred on the foe."),
    "charge_ready": dict(cell=(48, 48), anchor=(24, 40), fps=14, loop=False, draw=charge_ready,
                         note="Heavy swing charged; at the feet, facing right."),
    "discovery": dict(cell=(48, 64), anchor=(24, 60), fps=12, loop=False, draw=discovery,
                      note="A waypoint or shrine wakes."),
    "glint_rich": dict(cell=(24, 24), anchor=(12, 20), fps=10, loop=False, draw=glint_rich,
                       note="Over a glowfall-rich node."),
    "hunt_mark": dict(cell=(16, 20), anchor=(8, 18), fps=6, loop=True, draw=hunt_mark,
                      note="Floats over the hunted elite."),
    "ping_marks": dict(cell=(24, 28), anchor=(12, 26), fps=8, loop=True, draw=ping_marks,
                       note="Party pings; the tip points at the spot."),
    "tether_bead": dict(cell=(10, 10), anchor=(5, 5), fps=10, loop=True, draw=tether_bead,
                        note="Every 8 px along the thread."),
    "plate_latch": dict(cell=(28, 12), anchor=(14, 11), fps=1, loop=False, draw=plate_latch,
                        note="Frame n = n runes lit."),
}
