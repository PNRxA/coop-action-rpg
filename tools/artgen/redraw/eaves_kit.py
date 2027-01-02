"""The Eaves' own materials and the few shapes that everything up there shares (tiles, backdrop, props, people,
foes, gear). No finished art in here. Design: docs/EAVES.md.

The biome in one line: a pale, dusty morning loft, high and open: plum-brown walnut beams under soft grey dust,
furniture asleep under linen, butter-yellow daylight through the slits. It is the one BRIGHT region, so the air is
light and what matters in play is dark or outlined in ink, or brighter still (dust in a light, a flame). Never green,
teal, cyan, night blue, orange fire or brick (Cinderworks), cream crust (Slackwater).

Which ramp for what:
- WALNUT the timber: tones 1-3 a beam, 4 its lit plane, 5 a worn edge. It leans to plum: never to orange
- DUST   settled dust on tops and in corners, and everything made of it (motes, a Dustkin). Pale oat GREY; it lies
         on things in soft uneven heaps, thick in the middle, gone at the ends; it never drips and has no hard lip
- LINEN  sheets, aprons, curtains: ecru where the light falls, mauve-grey in the folds. Three tones and long folds
- DAY    daylight, butter yellow. Tones 3-4 are picked up by `enemies.glow_overlay` ("hot"; 5 beside them
         follows), so on a foe keep them for eyes, flames and cores; unlit things stop at 2
- TICK   hyacinth blue: the stripe of mattress ticking, thread, ink. Small, always the accent, never cyan
- BONE   buttons, clock faces, keys of a toy piano
- TIN    dull tin and iron: castors, nails, candle holders, clockwork. Warm grey, no shine but a thin edge
- AIR    backdrop only: mauve-grey gloom to hazy light (tones 4-5 stand near a slit)
"""
from __future__ import annotations

import artkit as K
from redraw.gale_kit import add, part  # noqa: F401  (outline ring with seams; shaded part)

WALNUT = K.ramp("1d1326", "35232f", "4e3841", "6d4f51", "947067", "c2a18c")
DUST = K.ramp("40384a", "6f6672", "9a9296", "bdb7b2", "dad6cb", "f2efe4")
LINEN = K.ramp("352b44", "5f5368", "8d7f8e", "b9aaaa", "dccfc0", "f5ead8")
DAY = K.ramp("5a4858", "927a70", "c8ae80", "ecd088", "f8e8ac", "fffbe2")
TICK = K.ramp("1c1840", "302e6a", "4c4f98", "7378c0", "a2a6dc", "d4d6f2")
BONE = K.ramp("3c2f46", "716070", "a8988e", "d2c4ac", "eee4cc", "fffaea")
TIN = K.ramp("1c1826", "393442", "5e5964", "88838a", "b4aeac", "dcd6c8")
AIR = K.ramp("352c46", "463c57", "584d67", "6e6278", "897b88", "a89996")


def grain(s, m, ramp, tone, lines):
    """Long grain on a beam lying down: `lines` = (x0, x1, y), each a dash that dips one pixel in its last third."""
    for x0, x1, y in lines:
        k = x0 + (x1 - x0) * 2 // 3
        s.put((s.rect(x0, y, k, y) | s.rect(k + 1, y + 1, x1, y + 1)) & m, ramp[tone])


def end_grain(s, cx, cy, r, ramp=WALNUT, outline=K.INK, split=True):
    """The round cut end of a beam: a dark bark ring, pale wood, two year rings off the middle, one split."""
    m = s.ell(cx, cy, r, r)
    if outline is not None:
        s.put(K.R.dilate(m) & ~m, outline)
    s.put(m, ramp[2])
    s.put(s.ell(cx, cy, r - 1, r - 1) & m, ramp[4])
    if r >= 4:
        s.put(s.ell(cx + 0.3, cy + 0.3, r - 2.2, r - 2.2) & m, ramp[3])
        s.put(s.ell(cx + 0.3, cy + 0.3, r - 3.2, r - 3.2) & m, ramp[4])
    s.put(s.ell(cx + 0.3, cy + 0.3, max(r * 0.22, 0.8), max(r * 0.22, 0.8)) & m, ramp[2])
    if split and r >= 5:
        s.put(s.line((cx + r * 0.3, cy - r * 0.3), (cx + r * 0.75, cy - r * 0.7)) & m, ramp[1])
    return m


def peg(s, x, y, ramp=WALNUT):
    """A wooden peg, 3x3: the lit end grain stands a little proud."""
    s.stamp(["ab.", "bcd", ".dd"], x, y, {"a": ramp[3], "b": ramp[4], "c": ramp[3], "d": ramp[1]})


def dust_on(s, top, heights, ramp=DUST, tones=(2, 3, 4), clip=None):
    """Settled dust on a line: `top` = {x: y} or a function of x (the surface), `heights` = its thickness per
    column from x = 0. It lies soft: light above, one tone of shade below, nothing where the height is 0."""
    at = top if callable(top) else lambda x: top.get(x)
    for x, h in enumerate(heights):
        y = at(x)
        if not h or y is None:
            continue
        for k in range(h):
            yy = int(y) - 1 - k
            if 0 <= yy < s.h and 0 <= x < s.w and (clip is None or clip[yy, x]):
                s.rgba[yy, x] = ramp[tones[2] if k == h - 1 else tones[0] if k == 0 and h > 1 else tones[1]]


def fold(s, m, pts, ramp=LINEN, dark=1, lit=4, w=1.0):
    """One long fold in a cloth: a dark crease along the points and the lit ridge to its right."""
    q = [(x, y) for x, y in K.spline(pts, closed=False, steps=6)]
    crease = s.limb(q, w, max(w * 0.4, 0.5)) & m
    ridge = K.R.shift(crease, 1, 0) & ~crease & m
    if w > 1.2:
        ridge |= K.R.shift(ridge, 1, 0) & ~crease & m
    s.put(ridge, ramp[lit])
    s.put(crease, ramp[dark])


BUTTON = {4: (".bb.", "bkdb", "bdkb", ".bb."),
          5: (".bcc.", "bdddc", "bkdkc", "abddb", ".aab."),
          7: ("..bcc..", ".bdddc.", "bddkddc", "bdkdkdc", "bddkddb", ".addbb.", "..aab..")}


def button(s, x, y, size=5, ramp=BONE, outline=None):
    """A sewn button seen flat, 4, 5 or 7 px; (x, y) is its top left."""
    art = BUTTON[size]
    if outline is not None:
        m = s.px(*[(x + i, y + j) for j, r in enumerate(art) for i, c in enumerate(r) if c != "."])
        s.put(K.R.dilate(m) & ~m, outline)
    s.stamp(art, x, y, {"a": ramp[1], "b": ramp[2], "c": ramp[4], "d": ramp[3], "k": ramp[0]})


def stitch(s, pts, tone=3, gap=2, on=3):
    """A running stitch of hyacinth thread along whole pixels."""
    cells = []
    for a, b in zip(pts, pts[1:]):
        n = max(abs(int(b[0] - a[0])), abs(int(b[1] - a[1])), 1)
        cells += [(int(round(a[0] + (b[0] - a[0]) * i / n)), int(round(a[1] + (b[1] - a[1]) * i / n))) for i in range(n)]
    for i, (x, y) in enumerate(cells):
        if i % (on + gap) < on:
            s.put(s.px((x, y)), TICK[tone])


def ticking(s, m, step=4, x0=0, tone=2, base=None):
    """Mattress ticking: linen with thin upright hyacinth stripes."""
    if base is not None:
        s.put(m, base)
    for x in range(x0, s.w, step):
        s.put(m & s.rect(x, 0, x, s.h - 1), TICK[tone])


def rope(s, x, y0, y1):
    """Undyed cord straight down, 2 px, twisted every 3 px; ink is up to the caller."""
    for y in range(y0, y1 + 1):
        k = (y - y0) % 3
        s.put(s.px((x, y)), LINEN[1 if k == 2 else 2])
        s.put(s.px((x + 1, y)), LINEN[2 if k == 0 else 4])
