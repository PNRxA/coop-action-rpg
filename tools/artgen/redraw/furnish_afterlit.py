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


FURNISH = {"road_lamp": road_lamp, "glass_float": glass_float, "quiet_bell": quiet_bell}
