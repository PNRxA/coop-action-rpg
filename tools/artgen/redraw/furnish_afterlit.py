"""What the afterlit bosses leave for the room (docs/REMATCHES.md, lodgings_art.py)."""
from __future__ import annotations

import artkit as K
from artkit import EMBER, INK, MOSS, STONE
from redraw import afterlit_colossus as A
from redraw.colossus import IRON

R = K.R


def road_lamp():
    """The Colossus's post cut down to a room's height, in a block of its own road; 32x56."""
    s = K.Spr(32, 56)
    A.post(s, (8, 34), 1, 5, 1, 20, 18)
    block = s.poly([(1, 55), (2, 46), (5, 43), (17, 43), (21, 46), (22, 55)])
    s.put(R.dilate(block) & ~block, INK)
    s.put(block, STONE[2])
    s.put(block & s.poly([(3, 47), (6, 43), (17, 43), (20, 47)]), STONE[4])
    s.put(block & s.rect(0, 53, 31, 55), STONE[1])
    s.put((s.line((12, 47), (10, 51)) | s.line((10, 51), (11, 54))) & block, STONE[1])
    s.put(block & s.rect(18, 47, 22, 55), STONE[1])
    hole = s.rect(6, 43, 10, 44)
    s.put(hole, INK)
    s.put(s.rect(7, 40, 9, 43), IRON[2])
    s.put(s.rect(7, 40, 7, 43), IRON[4])
    for x, y in ((2, 46), (3, 45), (4, 45), (15, 43), (16, 43), (17, 44)):                       # the road had grown over
        s.put(s.rect(x, y, x + 1, y + 1), MOSS[3])
        s.put(s.px((x, y)), MOSS[4])
    return s


def glass_float():
    """One of the Kilnwraith's bubbles, cooled and hung in a ring of its own iron; 24x32."""
    from redraw.afterlit_kilnwraith import BLOOD, GLAZE
    s = K.Spr(24, 32)
    foot = s.poly([(4, 31), (5, 28), (8, 27), (16, 27), (19, 28), (20, 32), (4, 32)])
    s.put(R.dilate(foot) & ~foot, INK)
    s.put(foot, BLOOD[2])
    s.put(foot & ~R.shift(foot, 0, 1), BLOOD[4])
    stem = s.rect(11, 23, 12, 27)
    s.put(R.dilate(stem) & ~stem & ~foot, INK)
    s.put(stem, IRON[3])
    ring = s.ell(12, 12, 11, 11) & ~s.ell(12, 12, 9.4, 9.4)
    s.put(R.dilate(ring) & ~ring, INK)
    s.put(ring, IRON[2])
    s.put(ring & ~R.shift(ring, 1, 1), IRON[4])
    ball = s.ell(12, 12.5, 8, 8)
    s.put(ball, GLAZE[2])
    s.put(s.ell(12.6, 13.4, 6.2, 6) & ball, GLAZE[1])
    s.put(s.ell(13.6, 15, 3.4, 3) & ball, EMBER[3])
    s.put(s.ell(13.8, 15.4, 1.8, 1.6) & ball, EMBER[5])
    arc = s.ell(12, 12.5, 6.8, 6.8) & ~s.ell(14, 14.6, 6.8, 6.8)
    s.put(arc, GLAZE[4])
    s.put(s.rect(7, 8, 8, 9) | s.rect(9, 7, 9, 7), GLAZE[5])
    return s


def quiet_bell():
    """The great bell, hung in a frame and tied up with one of her ribbons; 40x40."""
    from types import SimpleNamespace

    from redraw.afterlit_soughmother import RIBBON, bell
    s = K.Spr(40)
    for x0, x1 in ((5, 2), (34, 37)):                   # two feet, a beam
        m = s.limb([(x0, 4), (x1, 39)], 1.9, 2.2)
        s.put(R.dilate(m) & ~m & ~s.alpha, INK)
        s.put(m, K.WOOD[2])
        s.put(m & ~R.shift(m, 1, 0), K.WOOD[4])
    m = s.rect(1, 3, 38, 6)
    s.put(R.dilate(m) & ~m & ~s.alpha, INK)
    s.put(m, K.WOOD[3])
    s.put(s.rect(1, 3, 38, 3), K.WOOD[5])
    s.put(s.rect(1, 6, 38, 6), K.WOOD[1])

    def part(m, ramp, **kw):
        s.put(R.dilate(m) & ~m, INK)
        s.solid(m, ramp, outline=None, **kw)
        return m

    def flat(m, col, ink=True):
        if ink:
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
        s.put(m, col)
        return m
    bell(SimpleNamespace(s=s, part=part, flat=flat), 20, 9, 0, 1.25, 1, 0)
    m = s.limb([(13, 19), (20, 21), (27, 19)], 1.7, 1.7)
    flat(m, RIBBON[3])
    s.put(m & ~R.shift(m, 0, 1), RIBBON[4])
    flat(s.limb([(21, 21), (25, 26), (23, 31)], 1.6, 1.2), RIBBON[3])
    flat(s.limb([(19, 21), (15, 27), (17, 32)], 1.6, 1.2), RIBBON[2])
    return s


def harbour_horn():
    """The Falselight's foghorn, off its gallery, on a stand of two of the tower's courses, a flag tied to it; 48x40."""
    from redraw import afterlit_falselight as F
    p = F.Q(48, 40)
    for y0, y1, x0, x1, ramp in ((31, 39, 8, 32, F.M.SHELL_R), (24, 31, 11, 29, F.NAVY)):
        m = p.poly([(x0 + 1, y0), (x1 - 1, y0), (x1, y1), (x0, y1)])
        p.under(R.dilate(m), F.M.OUT)
        p.put(m, ramp[3])
        p.put(m & p.rect(x0, y0, x1, y0), ramp[5])
        p.put(m & p.rect(x1 - 4, y0, x1, y1), ramp[2])
        p.put(m & p.rect(x0, y1 - 1, x1, y1), ramp[1])
        p.put(m & p.rect(x0 + 9, y0 + 1, x0 + 9, y1 - 1), ramp[1])
    F.horn(p, (18, 15), -9, 1.12)
    m = p.poly([(13, 18), (21, 18), (16, 29)])
    p.under(R.dilate(m), F.M.OUT)
    p.put(m, F.FLAGS[0][4])
    p.put(m & p.poly([(17, 18), (21, 18), (16, 29)]), F.FLAGS[0][3])
    p.put(p.line((12, 18), (22, 18)), F.M.SHELL_R[6])
    return p


def day_and_night():
    """The Counterpoise, small enough for a shelf: a stem, the arch, both pans; 40x40."""
    from redraw import afterlit_counterpoise as C
    p = C.M.D(40, 40)
    G = C.GILT
    base = p.poly([(11, 40), (12, 36), (15, 34), (25, 34), (28, 36), (29, 40)])
    p.under(R.dilate(base), C.INK)
    p.put(base, C.MARBLE[4])
    p.put(base & ~R.shift(base, 0, 1), C.MARBLE[6])
    p.put(base & p.rect(24, 34, 30, 40), C.MARBLE[3])
    stem = p.poly([(18, 34), (18.6, 14), (21.4, 14), (22, 34)])
    p.under(R.dilate(stem), C.INK)
    p.put(stem, G[3])
    p.put(stem & ~R.shift(stem, 1, 0), G[5])
    ends = ((5, 15), (35, 11))
    beam = p.cap(ends[0], (20, 13), 1.1) | p.cap((20, 13), ends[1], 1.1)
    for (x, y), lit in zip(ends, (False, True)):
        c = (x + (1 if x < 20 else -1), y + 13)
        for s in (-1, 1):
            m = p.line((x, y), (c[0] + s * 5, c[1]))
            p.under(R.dilate(m), C.INK)
            p.put(m, G[5])
        q = (c[0], c[1] - 2.5)
        m = p.ell(*q, 3.4, 3.4)
        p.under(R.dilate(m), C.INK)
        p.put(m, C.S_M if lit else C.NIGHT[2])
        p.put(p.ell(q[0] + 0.3, q[1] - 0.3, 2.3, 2.3) if lit else m & ~p.ell(q[0] + 1.8, q[1] - 0.8, 3.0, 3.0), C.S_C if lit else C.RIM)
        if lit:
            p.put(p.ell(q[0] + 0.5, q[1] - 0.6, 1.2, 1.2), C.S_W)
        bowl = p.ell(c[0], c[1], 5.6, 3.4) & p.rect(0, c[1], 40, 40)
        p.put(R.dilate(bowl) & ~bowl & p.rect(0, c[1], 40, 40), C.INK)
        p.put(bowl, G[4])
        p.put(bowl & ~R.shift(bowl, 0, 1), G[6])
    p.under(R.dilate(beam), C.INK)
    p.put(beam, G[4])
    p.put(beam & ~R.shift(beam, 0, 1), G[6])
    X, Y = R.grid(40, 40)
    r = K.np.hypot(X - 20, Y - 12)
    ring = (K.np.abs(r - 8) < 0.9) & (Y < 11)
    p.under(ring, G[5])
    p.under(R.dilate(ring), C.INK)
    hub = p.ell(20, 12.5, 3.2, 3.2)
    p.put(R.dilate(hub), C.INK)
    p.put(hub, G[5])
    p.put(p.ell(20, 12.5, 1.6, 1.6), C.S_W)
    return p


FURNISH = {"road_lamp": road_lamp, "glass_float": glass_float, "quiet_bell": quiet_bell, "harbour_horn": harbour_horn,
           "day_and_night": day_and_night}
