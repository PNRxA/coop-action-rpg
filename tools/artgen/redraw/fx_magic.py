"""The focuses: wisplamp, spindle and censer (docs/MAGIC.md). Their lights, what the lights do, and the marks.

One hue and one kind of line per family, so nobody has to read the colour:

- wisplamp   MOTH, pale moth-green to ivory: a light with four soft wings; its bursts are rings of wings.
- spindle    THREAD, rose with a gold glint: long thin waving lines, loops and curls.
- censer     amber `EMBER` under grey-violet `SMOKE`: round coals, rounded tongues, curls of smoke. Never
             CRIMSON and never a jagged edge: that is what a foe's fire looks like.
- limned     LIMN, ivory-lilac: only ever an outline, broken into corners.

Areas (`wisp_burst`, `smoulder_flare`) reach their hit circle in the second frame and are hollow after it.
Everything of a smoulder shares one cell and anchor: the middle of the patch, on the ground.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import EMBER, GOLD, INK, Spr
from redraw import fx_kit as fx
from redraw.fx_ability_kit import dot, entry, petal, stroke, sweep
from redraw.fx_combat import lens, ring, scaled, star
from redraw.fx_kit import SMEAR, SOLID, VEIL, glint, mote
from redraw.fx_ranged import ANGLES, CELL, MID, flip, step

R = kit.R
MOTH = kit.ramp("17302f", "35604e", "6fa06a", "aed48e", "dcf2b6", "fbfde2")
THREAD = kit.ramp("35143f", "742a5e", "b54a7c", "e67a9a", "f9b2ba", "fff0e6")
SMOKE = kit.ramp("231c34", "3f3654", "5f5475", "877c9c", "b0a6bd", "d8d0dc")
SOOT = kit.ramp("17101f", "38262f", "5a3f42", "7b5a54", "a58272", "d0b094")
LIMN = kit.ramp("2c2444", "5c4d80", "9886ba", "cbbbe0", "ece0f0", "fffaee")
UP = -90


def puff(s, x, y, r, tones=(2, 3, 4), alpha=SOLID):
    """One round ball of smoke, lit from the upper right."""
    for (off, size), tone in zip(((0, 1), (0.25, 0.7), (0.5, 0.36)), tones):
        if r * size >= 0.8:
            s.put(s.ell(x + r * off, y - r * off, r * size, r * size), fx.a(SMOKE[tone], alpha))


def ribbon(s, x, y0, y1, sway, phase, width, tones=(2, 3), waves=1.1):
    """Smoke that climbs from y0 to y1 as a ribbon: solid below, thin and pale on top. `phase` in turns lets the curl
    run upwards; one whole turn closes a loop."""
    n = 40
    pts = [(x + sway * (0.25 + q / n) * kit.sin(6.283185 * (waves * q / n - phase)), y0 + (y1 - y0) * q / n) for q in range(n + 1)]
    m = stroke(s, pts, width, 0.42)
    lit = m & ~R.shift(m, -1, 0)
    for lo, hi, alpha in ((0, 0.45, SOLID), (0.45, 0.78, SMEAR), (0.78, 1, VEIL)):
        top, low = round(y0 + (y1 - y0) * hi), round(y0 + (y1 - y0) * lo)
        part = s.rect(0, max(top, 0), s.w - 1, low - 1)
        s.put(m & part, fx.a(SMOKE[tones[0]], alpha))
        s.put(lit & part, fx.a(SMOKE[tones[1]], alpha))


def tongue(s, x, y, h, w, lean=0.0, tones=(3, 4, 5)):
    """A round-bellied flame standing on (x, y), its tip licks over to the side of `lean`."""
    for k, tone in zip((1, 0.68, 0.38), tones):
        if h * k >= 2:
            hh, ww = h * k, w * k / 2
            s.put(s.blob([(x - ww * 0.7, y), (x - ww, y - hh * 0.3), (x - ww * 0.55, y - hh * 0.66), (x + lean * k, y - hh),
                          (x + ww * 0.62 + lean * k * 0.3, y - hh * 0.62), (x + ww, y - hh * 0.28), (x + ww * 0.7, y)]), EMBER[tone])


# --- wisplamp --------------------------------------------------------------------------------
def wings(s, c, k, beat, tones):
    """Two big wings above, two small ones below; beat -1..1 lifts and drops them."""
    for d in (-1, 1):
        for deg, r1, w in ((-34 - 20 * beat, 8.6, 5.4), (40 - 12 * beat, 6.4, 4.2)):
            deg = deg if d > 0 else 180 - deg
            s.put(petal(s, c, c, deg, 1.5, r1 * k, w * k, belly=0.62), MOTH[tones[0]])
            if r1 > 8:
                s.put(petal(s, c, c, deg, 1.5, (r1 - 1.9) * k, (w - 2) * k, belly=0.62), MOTH[tones[1]])


def wisp(s, f, row):
    c, hot = 12, row == "bright"
    beat = kit.wave(f, 6)
    k = 1.17 if hot else 0.96
    wings(s, c, k, beat, (3, 4))
    s.put(s.ell(c, c + 0.5, 3.5 * k, 4.6 * k), MOTH[3])
    s.put(s.ell(c, c + 0.5, 2.4 * k, 3.4 * k), MOTH[5])
    s.put(s.rect(c - 1, c - 6 - hot - (f % 3 == 1), c, c - 4), MOTH[5 if hot else 4])
    s.outline(INK)
    if hot:                                                # two sparks of gold run round it
        for a in (0, 180):
            q = a + f * 30
            s.put(sweep(s, c, c, 11.4, q - 62, q, 2.0, 0.7), GOLD[4])


def wisp_trail(s, f):
    c = 8
    r = (3, 2.6, 2.2, 0, 0)[f]
    if f < 3:
        s.put(s.ell(c, c, r, r), MOTH[(4, 3, 3)[f]])
        s.put(s.ell(c, c, r - 1.4, r - 1.4), MOTH[(5, 4, 4)[f]])
        if f:
            s.put(s.rect(c + 1 + f, c - 3 - f, c + 2 + f, c - 2 - f), MOTH[3])
    elif f == 3:
        for x, y in ((6, 8), (10, 4)):
            mote(s, x, y, MOTH, 3)
    else:
        mote(s, 11, 3, MOTH, 2)


PLUMES = ((-90, 1.0), (-38, 0.94), (6, 1.0), (52, 0.92), (96, 1.0), (140, 0.93), (184, 1.0), (228, 0.95))


def wisp_burst(s, f):
    """The light opens: a ring of eight wings whose tips are the hit circle, 40 px."""
    c = 44
    if f == 0:
        for d, k in PLUMES:
            s.put(petal(s, c, c, d, 3, 25 * k, 9), MOTH[3])
            s.put(petal(s, c, c, d, 3, 20 * k, 5), MOTH[4])
        s.put(s.ell(c, c, 7, 7), MOTH[4])
        s.put(s.ell(c, c, 4.6, 4.6), MOTH[5])
        return
    turn = 5 * (f - 1)
    if f < 5:
        gap = (0, 2, 7, 13, 18)[f]
        arcs = [(d + gap + turn, PLUMES[(i + 1) % 8][0] + 360 * (i == 7) - gap + turn) for i, (d, _) in enumerate(PLUMES)]
        s.put(ring(s, c, c, 40, arcs, (0, 5, 4, 3, 2)[f]), MOTH[2])
        s.put(ring(s, c, c, 39.4, arcs, (0, 3.4, 2.6, 1.8, 0)[f]), MOTH[(0, 4, 3, 3, 2)[f]])
    for i, (d, k) in enumerate(PLUMES):
        r0, r1, w = ((), (12, 34, 11), (20, 36, 9), (27, 37, 6), (32, 38, 3.4), (0, 0, 0))[f]
        if w:
            wing = petal(s, c, c, d + turn, r0, r1 * k, w, belly=0.66)
            s.put(wing, MOTH[(0, 3, 3, 2, 2)[f]])
            if f < 3:
                s.put(petal(s, c, c, d + turn, r0 + 2, r1 * k - 2, w - 3.4, belly=0.66), MOTH[(0, 4, 4, 3)[f]])
            if f == 1:
                s.put(petal(s, c, c, d, r0 + 8, r1 * k - 5, 3.4, belly=0.6), MOTH[5])
        elif i % 2:
            dot(s, *kit.polar(c - 1, c - 1, 36 * k, d + turn), MOTH[3])


def wisp_out(s, f):
    """It folds its wings and is a spark; a last curl of light goes up."""
    c = 12
    if f == 0:
        wings(s, c, 0.8, 1, (3, 4))
        s.put(s.ell(c, c, 3, 3.6), MOTH[5])
        s.outline(INK)
    elif f == 1:
        for d in (-90, 0, 90, 180):
            s.put(lens(s, kit.polar(c, c, 1, d), kit.polar(c, c, 8, d), 3.4, 0.2), MOTH[4])
        s.put(s.ell(c, c, 2.4, 2.4), MOTH[5])
    elif f == 2:
        s.put(sweep(s, c, c, 7.4, 150, 290, 2.6, 0.6), MOTH[3])
        s.put(sweep(s, c, c, 7.4, -30, 110, 2.6, 0.6), MOTH[3])
        s.put(s.rect(c - 1, c - 1, c, c), MOTH[5])
    elif f == 3:
        s.put(stroke(s, kit.spline([(11, 13), (13, 10), (10, 7), (12, 4)], closed=False), 2.2), MOTH[3])
    else:
        mote(s, 12, 3, MOTH, 2)
        mote(s, 10, 7, MOTH, 2)


# --- spindle ---------------------------------------------------------------------------------
NKEY = {"W": THREAD[5], "l": THREAD[4], "m": THREAD[2], "g": GOLD[4], "G": GOLD[3], "w": GOLD[5]}
NEEDLE = {                                                 # (column, row of the pixel right of and below the anchor)
    "a0": ((11, 2), ("ggg...........",
                     "g.ggWWWWWWl...",
                     "g..gWWWWWWWWWl",
                     "gGGGmmmmmm...."), 12),
    "a22": ((10, 2), (".........lWWWl",
                      ".......WWWWWm.",
                      ".....WWWWWm...",
                      ".gggWWWmm.....",
                      "g..gWmm.......",
                      "g..G..........",
                      ".GG..........."), 10),
    "a45": ((8, 2), ("........lWl",
                     ".......WWWl",
                     "......WWWm.",
                     ".....WWWm..",
                     "....WWWm...",
                     ".ggWWWm....",
                     "g..gWm.....",
                     "g..Gm......",
                     ".GG........"), 8),
}


def needle(s, f, row):
    base = {"a67": "a22", "a90": "a0"}.get(row, row)
    (cx, cy), art, k0 = NEEDLE[base]
    out, body = Spr(CELL), Spr(CELL)
    body.stamp(art, MID - cx, MID - cy, NKEY)
    body.outline(INK)
    glow = body.alpha & ~kit.R.empty(CELL, CELL)
    length = {"a0": 15, "a22": 15, "a45": 11}[base]
    prev = None
    for i in range(length):                                # the thread waves behind it, the wave runs backwards
        side = int(np.floor(round(2.1 * (0.4 + i / length) * kit.sin(6.283185 * (i / 9 - f / 4)), 4) + 0.5))
        x, y = step(base, k0 + i - 1, side)
        part = i / length
        col = fx.a(THREAD[3 if part < 0.5 else 2], SOLID if part < 0.75 else SMEAR)
        ys = range(min(y, prev if prev is not None else y), max(y, prev if prev is not None else y) + 1)
        for q in ys:
            out.put(out.px((MID + x, MID + q)), col)
        if part < 0.75:
            out.put(out.px((MID + x, MID + y + 1)), THREAD[2])
        prev = y
    out.over(body)
    if f % 4 < 2:                                          # the glint slides down the shaft
        x, y = step(base, 0 if f == 0 else 4)
        spark = R.dilate(out.px((MID + x, MID + y))) & glow
        out.put(spark, GOLD[5])
    s.rgba[:] = flip(out.rgba) if row != base else out.rgba


KNOT = ((".dd......dd.", "d.dd....dd.d", "...dd..dd...", "...dddddd...", "...dgggdd...", "...dggddc...", "...ddddcc...", "...dccccc...",
         "...dd..cc...", "d.dd....cc.c", ".dd......cc."),
        ("............", "ddd......ddd", "..ddd..ddd..", "...dddddd...", "...dgggdd...", "...dggddc...", "...ddddcc...", "...dccccc...",
         "..ddd..ccc..", "ddd......ccc", "............"),
        ("............", "............", "ddddddddddd.", "d..ddddddd.d", "..dggggddd..", "..dggggddc..", "..ddddddcc..", "d..dddcccc.c",
         ".dddd..cccc.", "............", "............"))


def knot(s, f, row):
    """A cross-stitch pulled together in the middle; the four ends twitch while it holds."""
    hot = row == "bright"
    s.stamp(KNOT[(0, 1, 2, 1)[f]], 2, 2, {"d": THREAD[4 if hot else 3], "c": THREAD[2], "g": GOLD[5 if hot else 4]})
    s.outline(INK)
    if hot:
        for x, y in (((8, 2), (7, 13)), ((3, 7), (12, 7)))[f % 2]:
            s.put(s.rect(x - 1, y, x + 1, y) | s.rect(x, y - 1, x, y + 1), GOLD[4])
            s.put(s.px((x, y)), GOLD[5])


CURLS = ((-150, 1.0, 1), (-92, 0.86, -1), (-30, 1.0, 1), (28, 0.94, -1), (88, 0.86, 1), (152, 0.96, -1))


def knot_snap(s, f):
    """Pulled tight along the threads, then torn: the ends whip away in curls."""
    c = 24
    if f == 0:
        for d in (-28, 152):
            s.put(lens(s, (c, c), kit.polar(c, c, 21, d), 4.4, 0.2), THREAD[3])
            s.put(lens(s, (c, c), kit.polar(c, c, 18, d), 2.4, 0.2), THREAD[5])
        s.put(s.ell(c, c, 5, 5), THREAD[3])
        s.put(s.ell(c, c, 3.2, 3.2), GOLD[5])
        return
    if f == 1:
        tips = [(d, 14 if i % 2 else 9) for i, d in enumerate(range(-118, 242, 60))]
        s.put(star(s, c, c, tips, 5), THREAD[3])
        s.put(star(s, c, c, scaled(tips, 0.72), 3.8), GOLD[4])
        s.put(star(s, c, c, scaled(tips, 0.46), 2.8), THREAD[5])
    for i, (d, k, turn) in enumerate(CURLS):               # each end rolls up as it flies
        x, y = kit.polar(c, c, (0, 15.4, 16.4, 17.2, 17.8)[f] * k, d)
        a0 = d + 180 - turn * 30
        if f in (2, 3):
            s.put(s.line(kit.polar(c, c, 5 + 3.6 * f if f == 2 else 16.4 * k - 5, d), kit.polar(x, y, 4, a0)), THREAD[3])
        s.put(sweep(s, x, y, (0, 5, 4.8, 4, 3)[f], a0, a0 + turn * (0, 200, 250, 230, 130)[f], (0, 3, 2.4, 1.8, 1.4)[f], 0.35),
              THREAD[(0, 4, 3, 3, 2)[f]])
        if f == 2 and i % 2 == 0:
            glint(s, *kit.polar(c, c, 9.5, d + 30), 1, GOLD)


# --- censer ----------------------------------------------------------------------------------
LUMP = (".seeyy..", "sseyyyy.", "deywwwye", "deywwyys", "dseyyyes", ".ddseees", "..ddss..")


def coal_body(s, x, y, turns=0, art=LUMP):
    """A coal with its top left pixel at (x, y), turned by quarters: it carries its own light."""
    grid = np.rot90(np.array([list(r) for r in art]), -turns)
    body = Spr(s.w, s.h)
    body.stamp(grid, x, y, {"d": SOOT[2], "s": SOOT[3], "e": EMBER[3], "y": EMBER[4], "w": EMBER[5]})
    body.outline(INK)
    s.over(body)


def coal(s, f):
    for k, (x, y, r) in enumerate(((8, 7.4, 2.6), (13.4, 5.6, 2.2), (17, 8.4, 2.4), (11, 5, 1.8))):
        q = (k + f) % 4                                    # four puffs take turns to swell and go
        s.put(s.ell(x, y - q * 0.4, r + (0.8, 1.2, 0.6, 0)[q], r + (0.8, 1.2, 0.6, 0)[q]), fx.a(SMOKE[(3, 3, 2, 2)[q]], (SMEAR, SMEAR, SMEAR, VEIL)[q]))
    for x, y in (((4, 12), (19, 17)), ((3, 16), (20, 13)), ((5, 19), (19, 10)), ((20, 19), (3, 10)))[f]:
        mote(s, x, y, EMBER, 4)
    coal_body(s, 8, 9 + (f % 2 == 0), f)


SM, GX, GY = (64, 40), 32, 39                              # cell and anchor of everything on the patch
BED = ((-23, 2.2, 0), (-18, 3.0, 3), (-12, 3.4, 6), (-6, 3.0, 1), (0, 4.0, 4), (6.5, 3.2, 7), (12.5, 3.6, 2), (18.5, 2.8, 5), (23.2, 2.0, 1))
FLAMES = ((-16, 8, 7.4, 0, -1.6), (-5.5, 12.4, 8.6, 3, 1.8), (6, 10, 8, 6, -1.6), (16, 8, 7, 2, 1.6))
FUMES = ((-15, 0.0, 3.4, 26), (2, 0.4, 4.0, 30), (15, 0.7, 3.2, 24))      # x, phase, sway, height


def bed(s, f, heat=1.0, wide=1.0):
    """The coals on the ground, `wide` = how far they have spread. Heat breathes along the row."""
    for x, r, p in BED:
        if abs(x) > 26 * wide:
            continue
        warm = heat + 0.24 * kit.wave(f, 8, p / 8)
        m = s.ell(GX + x, GY - r * 0.62, r + 0.6, r) & s.rect(0, 0, s.w - 1, GY - 1)
        s.put(R.dilate(m) & ~s.alpha & s.rect(0, 0, s.w - 1, GY - 1), INK)
        s.put(m, SOOT[2] if warm > 0.2 else SOOT[1])
        glow = m & s.ell(GX + x + 0.4, GY - r * 0.9, r * 0.86, r * 0.66)
        if warm > 0.2:
            s.put(glow, EMBER[3] if warm > 0.5 else GOLD[2])
        if warm > 0.72:
            s.put(m & s.ell(GX + x + 0.6, GY - r, r * 0.6, r * 0.4), EMBER[4])


def smoulder(s, f, row):
    low = row == "low"
    for x, p, sway, h in FUMES:
        ribbon(s, GX + x, GY - 4, GY - h - 3 * low, sway, f / 8 + p, 3.4 if not low else 4.6, (2, 3))
    if not low:
        for x, h, w, p, lean in FLAMES:
            t = kit.wave(f, 8, p / 8)
            tongue(s, GX + x, GY - 2, h + 2 * t, w, lean * (1 + 0.8 * kit.wave(f, 8, p / 8 + 0.25)))
        bed(s, f, 0.8)
    else:                                                  # two flames left, taking turns
        for x, on in ((-7, f % 8 < 3), (10, 4 <= f % 8 < 7)):
            if on:
                tongue(s, GX + x, GY - 2, (5.5, 7.5, 5)[f % 4], 6, 1, (3, 4))
        bed(s, f, 0.42)


def smoulder_light(s, f):
    """The coal breaks on the ground and the flames run out to both sides."""
    if f == 0:
        s.put(lens(s, (GX - 15, GY - 2), (GX + 15, GY - 2), 5), EMBER[4])
        coal_body(s, GX - 4, GY - 9)
        return
    for x, h, w in ((), ((-9, 11, 8), (9, 11, 8), (0, 18, 10)), ((-18, 12, 8), (18, 12, 8), (-7, 10, 8), (7, 10, 8)),
                    ((-22, 7, 6), (22, 7, 6), (-13, 9, 8), (13, 9, 8), (0, 9, 8)))[f]:
        lean = 0 if x == 0 else (2.4 if x > 0 else -2.4)
        tongue(s, GX + x, GY - 2, h, w, lean)
    for d in (-1, 1):
        if f > 1:
            ribbon(s, GX + d * 15, GY - 13, GY - (0, 0, 22, 27)[f], d * 3, 0.1, 3.4)
    bed(s, 0, 1.0, (0, 0.5, 0.8, 1)[f])


def smoulder_out(s, f):
    """The glow goes, a grey breath comes out along the patch and thins."""
    if f < 4:
        up, r, spread = ((5, 3.0, 0.9), (9, 4.4, 1.0), (14, 4.2, 1.06), (20, 3, 1.12))[f]
        for x, y, k in ((-17, 0, 0.7), (-9, 3, 1.0), (-1, 0, 0.8), (5, 4, 1.05), (14, 1, 0.85), (19, -2, 0.6)):
            puff(s, GX + x * spread, GY - up - y * (0.6 + 0.3 * f), r * k, (2, 3, 4) if f < 2 else (2, 3, 3), SOLID if f < 2 else SMEAR)
    if f < 5:
        bed(s, 0, (0.5, 0.3, 0.12, -0.3, -0.3)[f], (1, 1, 0.9, 0.7, 0.4)[f])
    if f > 3:
        for x, h in ((-11, 24), (4, 29), (17, 22)):
            s.put(sweep(s, GX + x, GY - h, 4.2, -190, (30, -60)[f - 4], 2.2), fx.a(SMOKE[3], (SMEAR, VEIL)[f - 4]))


FX, FY = 42, 43                                            # smoulder_flare: the ground, and the middle of its circle


def smoulder_flare(s, f):
    """A dome of fire: its rim is the hit circle, 36 px round the middle of the patch."""
    ground = s.rect(0, 0, s.w - 1, FY - 1)
    if f == 0:
        for x, h, w, lean in ((-13, 17, 10, -2), (13, 17, 10, 2), (0, 26, 14, 0)):
            tongue(s, FX + x, FY - 1, h, w, lean)
        return
    cut = (0, 0, 4, 9, 14)[f]
    arcs = [(p + cut, q - cut) for p, q in ((-184, -126), (-124, -64), (-62, 4))]
    if f < 4:
        s.put(ring(s, FX, FY, 36, arcs, (0, 5.4, 4.4, 3)[f]) & ground, EMBER[3])
        s.put(ring(s, FX, FY, 35.4, arcs, (0, 3.4, 2.4, 1.4)[f]) & ground, EMBER[4])
    else:
        s.put(ring(s, FX, FY, 36, arcs, 2) & ground, fx.a(SMOKE[3], SMEAR))
    for i, (d, k) in enumerate(((-160, 0.95), (-125, 0.98), (-90, 1), (-55, 0.98), (-20, 0.95))):
        side = (-1, -1, 0.6, 1, 1)[i]
        r0, r1, w = ((), (9, 33, 12), (17, 34, 9), (25, 34, 6), (0, 0, 0))[f]
        if f > 1:                                          # smoke from the inside, behind the flames
            for dr, dd, r in ((0, 0, (0, 0, 4, 4.4, 3)[f]), (3, 13, (0, 0, 2.8, 3, 2)[f])):
                x, y = kit.polar(FX, FY, ((0, 0, 17, 22, 27)[f] + dr) * k, d + dd)
                if y < FY - 4:
                    puff(s, x, y, r, (2, 3, 4) if f < 4 else (2, 3, 3), SOLID if f < 3 else SMEAR)
        if w:                                              # flames lick out to the rim, open in the middle
            for q in range(3 - (f > 1) - (f > 2)):
                s.put(petal(s, FX, FY, d, r0 + 2 * q, r1 * k - 4 * q, w - 4 * q, curl=(3 - q) * side) & ground, EMBER[3 + q])


# --- all three -------------------------------------------------------------------------------
def cast_focus(s, f, row):
    c = 16
    if row == "wisplamp":                                  # wings open round the lamp
        if f == 0:
            s.put(s.ell(c, c, 6, 6), MOTH[3])
            s.put(s.ell(c, c, 4.4, 4.4), MOTH[5])
            return
        for d in (-135, -45, 45, 135):
            r0, r1, w = ((), (4, 14, 7), (8, 14.4, 5), (11.6, 14.4, 2.6))[f]
            s.put(petal(s, c, c, d, r0, r1, w), MOTH[(0, 3, 3, 2)[f]])
            if f < 3:
                s.put(petal(s, c, c, d, r0 + 1, r1 - 3, w - 3.4), MOTH[5 if f == 1 else 4])
    elif row == "spindle":                                 # the thread runs off in a spiral
        a = f * 80
        if f == 0:
            s.put(s.ell(c, c, 3.6, 3.6), THREAD[3])
            glint(s, c, c, 3, GOLD)
            return
        for k in range(2):
            q = a + 180 * k
            s.put(sweep(s, c, c, (0, 12, 14, 14.6)[f], q - (0, 190, 150, 70)[f], q, (0, 3.4, 2.6, 1.6)[f], 0.7, r0=(0, 4, 9, 13)[f]),
                  THREAD[(0, 4, 3, 2)[f]])
        if f < 3:
            for k in range(2):
                glint(s, *kit.polar(c, c, (0, 11, 13)[f], a + 180 * k), 2 - f, GOLD)
    else:                                                  # the pot swings through, smoke stays behind it
        if f == 0:
            s.put(s.ell(c, c, 6.4, 5), EMBER[3])
            s.put(s.ell(c, c, 4.4, 3), EMBER[5])
            return
        for x, y, r in ((), ((-5, -4, 4), (-9, 0, 2.6), (0, -8, 2.4)), ((-7, -6, 4), (-11, -1, 2.4), (-1, -10, 2.8)),
                        ((-9, -8, 2.6), (-2, -12, 2)))[f]:
            puff(s, c + x, c + y, r, (2, 3, 4), SOLID if f < 3 else SMEAR)
        s.put(sweep(s, c, c, (0, 12, 14, 14.4)[f], 160 - 24 * f, -40 + 6 * f, (0, 5, 3.4, 1.8)[f], 0.6), EMBER[3])
        if f < 3:
            s.put(sweep(s, c, c, (0, 11.2, 13.2)[f], 124 - 24 * f, -26 + 6 * f, (0, 2.8, 1.8)[f], 0.6), EMBER[(0, 5, 4)[f]])


def glow_gutter(s, f):
    """Dark: the last light is pinched off, the focus coughs."""
    x, y = 16, 20
    if f == 0:
        s.put(s.ell(x, y, 5, 5), GOLD[3])
        s.put(s.ell(x, y, 3, 3), GOLD[5])
    elif f == 1:
        s.put(lens(s, (x - 8, y), (x + 8, y), 3), GOLD[4])
        puff(s, x - 3, y - 4, 3.4, (1, 2, 3))
        puff(s, x + 3, y - 5, 3, (1, 2, 3))
    elif f < 5:
        k = f - 2
        for px, py, r in ((-5 - k, 6 + 2 * k, 4.4 - k), (4 + k, 8 + 2 * k, 4.6 - k), (-1, 4 + 4 * k, 4.8 - k * 0.8)):
            puff(s, x + px, y - py, r, (1, 2, 3) if f < 4 else (1, 2, 2), SOLID if f < 4 else SMEAR)
        if f == 2:
            for px in (-7, 7):
                dot(s, x + px, y + 3, EMBER[3])
    else:
        for px, py in ((-7, 12), (4, 15)):
            s.put(sweep(s, x + px, y - py, 2.8, -170, 30, 1.8), fx.a(SMOKE[3], VEIL))


def glow_bright(s, f):
    """Three sparks climb round the focus, one behind the other."""
    for k in range(3):
        t = ((f + k * 2) % 6) / 6
        x = 12 + 8 * kit.cos(6.2832 * (t + k / 3))
        y = 19 - 14 * t
        size = (0, 1, 2, 1, 1, 0)[(f + k * 2) % 6]
        glint(s, x, y, size, GOLD)


def limn_mark(s, f):
    """An outline with nothing in it: a ring in three pieces that turns (a third of a turn a loop), one glint on it."""
    for k in range(3):
        a = k * 120 + f * 30
        s.put(sweep(s, 8, 8, 6, a, a + 82, 2.2, 0.5), LIMN[4])
    x, y = ((10, 2), (12, 4), (11, 3), (9, 2))[f]
    s.put(s.rect(x, y, x + 1, y + 1), LIMN[5])
    s.outline(INK)


def limn_strike(s, f):
    """The outline is struck off: one long stroke, and the ring round it springs open in two halves."""
    c, tilt = 24, -36
    if f == 0:
        s.put(ring(s, c, c, 12, ((-24, 86), (96, 206), (216, 326)), 3), LIMN[4])
        s.put(lens(s, kit.polar(c, c, 21.6, 180 + tilt), kit.polar(c, c, 3, 180 + tilt), 4, 0.6), LIMN[5])
        return
    off = (0, 4, 6.4, 8, 9)[f]
    r = (0, 13, 13.4, 13, 12.4)[f]
    half = (0, 82, 66, 46, 26)[f]
    for d in (-1, 1):
        mid = tilt + 90 * d
        x, y = kit.polar(c, c, off, mid)
        s.put(sweep(s, x, y, r, mid - half, mid + half, (0, 4.4, 3.6, 2.6, 1.6)[f], 0.5), LIMN[(0, 3, 3, 3, 2)[f]])
        if f < 3:
            s.put(sweep(s, x, y, r, mid - half + 16, mid + half - 16, (0, 2.4, 1.6)[f], 0.5), LIMN[5])
        if f in (2, 3):
            for q in (-1, 1):
                dot(s, *kit.polar(c - 1, c - 1, 14 + 2 * f, mid + q * (half + 8)), LIMN[6 - f])
    if f < 3:
        if f == 2:
            s.put(lens(s, kit.polar(c, c, 6, tilt), kit.polar(c, c, 22, tilt), 2.6), LIMN[3])
        else:
            s.put(lens(s, kit.polar(c, c, 21, 180 + tilt), kit.polar(c, c, 22, tilt), 4.6, 0.55), LIMN[4])
            s.put(lens(s, kit.polar(c, c, 15, 180 + tilt), kit.polar(c, c, 18, tilt), 2.6, 0.55), LIMN[5])


TWO = ("calm", "bright")
PATCH = (SM, (GX, GY))
VFX = {
    "wisp": entry((24, 24), (12, 12), 6, 12, True, "the wisplamp's steered light; bright = in the gold band", wisp, TWO),
    "wisp_trail": entry((16, 16), (8, 8), 5, 16, False, "a mote the wisp leaves behind", wisp_trail),
    "wisp_burst": entry((88, 88), (44, 44), 6, 18, False, "Wispburst, radius 40", wisp_burst),
    "wisp_out": entry((24, 24), (12, 12), 5, 16, False, "the wisp goes out or is home", wisp_out),
    "needle": entry((CELL, CELL), (MID, MID), 4, 16, True, "a spindle's needle; anchor = its hit circle, rows = degrees upwards",
                    needle, ANGLES),
    "knot": entry((16, 16), (8, 8), 4, 7, True, "a knot tied on a foe; bright = tied in the gold band", knot, TWO),
    "knot_snap": entry((48, 48), (24, 24), 5, 18, False, "Drawtight: a knot pulled tight and torn", knot_snap),
    "coal": entry((24, 24), (12, 12), 4, 14, True, "a censer's coal in flight", coal),
    "smoulder": entry(*PATCH, 8, 10, True, "burning ground, 52 px wide; anchor = its middle on the ground; low = the last second",
                      smoulder, ("fresh", "low")),
    "smoulder_light": entry(*PATCH, 4, 16, False, "a coal settles; same anchor as smoulder", smoulder_light),
    "smoulder_out": entry(*PATCH, 6, 12, False, "the patch dies; same anchor as smoulder", smoulder_out),
    "smoulder_flare": entry((84, 48), (FX, FY), 5, 16, False, "Flare-up, radius 36 round the anchor, which is on the ground",
                            smoulder_flare),
    "cast_focus": entry((32, 32), (16, 16), 4, 20, False, "a cast at the focus", cast_focus, ("wisplamp", "spindle", "censer")),
    "glow_gutter": entry((32, 32), (16, 20), 6, 14, False, "the focus goes dark; anchor = the focus", glow_gutter),
    "glow_bright": entry((24, 24), (12, 12), 6, 10, True, "sparks round a focus in the gold band", glow_bright),
    "limn_mark": entry((16, 16), (8, 8), 4, 6, True, "over a limned foe: lit up, hit it with something else", limn_mark),
    "limn_strike": entry((48, 48), (24, 24), 5, 18, False, "the limned light is struck out", limn_strike),
}
