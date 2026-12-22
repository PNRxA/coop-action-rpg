"""The six instruments at home: each on a stand of its own, drawn upright (docs/LODGINGS.md)."""
from __future__ import annotations

import artkit as kit
from artkit import BONE, CRIMSON, EMBER, GOLD, INK, MOSS, TEAL, WOOD, Spr
from redraw.furnish_lights import FKEY, edge, ink
from redraw.instruments_held import CLOTH, LANTERN, PALE, ROSE, VARNISH

R = kit.R


def shape(s, m, ramp, base=3, planes=()):
    ink(s, m)
    s.put(m, ramp[base])
    for pm, t in planes:
        s.put(pm & m, ramp[t])


def round_planes(m):
    """Lit from the upper right: a light upper edge, a dark foot and back."""
    return [(edge(m, 0, -1) | edge(m, 1, 0), 4), (edge(m, 0, 1) | edge(m, -1, 0), 2)]


def feet(s, cx, y, w, top):
    """A folding stand: a post and two splayed legs that end on the floor row y."""
    for d in (-1, 1):
        m = s.limb([(cx, top), (cx + d * w, y + .5)], .9)
        shape(s, m, WOOD, 2, [(edge(m, 0, -1), 3)])


def stand_lute():
    """The Wicklute upright in a cradle, its window still lit."""
    s = Spr(16, 24)
    feet(s, 8, 22, 5.2, 16)
    head = s.poly([(7, 5), (6.4, 1), (10.6, 1), (9.4, 5)])
    shape(s, head, WOOD, 2, [(edge(head, 1, 0), 3)])
    s.put(s.px((5, 2), (11, 2), (11, 4)), GOLD[4])
    neck = s.rect(7, 4, 8, 11)
    shape(s, neck, WOOD, 2, [(s.rect(8, 4, 8, 11), 3)])
    body = s.blob([(8, 8.4), (10.6, 10), (13.2, 14), (12.4, 18), (8, 19.6), (3.6, 18), (2.8, 14), (5.4, 10)])
    shape(s, body, PALE, 3, round_planes(body))
    s.stamp(LANTERN, 5, 11, {"1": WOOD[1], "2": EMBER[3], "3": EMBER[4]})
    s.put(s.rect(7, 5, 7, 10), BONE[4])
    s.put(s.rect(6, 18, 9, 18), WOOD[1])
    s.stamp(["KKKKKKKKKKKK", "KghhhhhhhhiK", "KKKKKKKKKKKK"], 2, 19, FKEY)
    return s


def stand_whistle():
    """The Reed Whistle lying in two brass forks on a small plinth."""
    s = Spr(16)
    for x in (3, 10):
        s.stamp(["KK.KK", "Kh.iK", "KhhiK", ".KgK.", ".KgK.", ".KgK."], x - 1, 6, FKEY)
    m = s.limb([(1.8, 9), (13.8, 5.4)], 1.1, 1.5)
    shape(s, m, PALE, 3, [(edge(m, 0, -1), 4), (edge(m, 0, 1), 2)])
    s.put(m & s.rect(12, 0, 15, 15), WOOD[3])
    s.put(m & s.rect(3, 0, 3, 15), CRIMSON[3])
    s.put(s.px((6, 7), (8, 7), (10, 6)) & m, WOOD[0])
    s.stamp(["KKKKKKKKKKKKKK", "KsttttttttttuK", "KqrrrrrrrrrrsK", "KKKKKKKKKKKKKK"], 1, 12, FKEY)
    return s


def stand_fiddle():
    """The Moth Fiddle with its wings spread, the bow hung beside it."""
    s = Spr(16, 24)
    feet(s, 7, 22, 4.6, 16)
    bow = s.line((13, 3), (13, 19))
    ink(s, bow | s.line((14, 4), (14, 18)))
    s.put(bow, WOOD[3])
    s.put(s.line((14, 4), (14, 18)), BONE[4])
    neck = s.rect(6, 3, 7, 9)
    shape(s, neck, WOOD, 1)
    scroll = s.ell(7, 2.4, 1.6, 1.6)
    shape(s, scroll, VARNISH, 3, round_planes(scroll))
    body = s.blob([(7, 8), (10.6, 7.4), (11.4, 10), (9, 12.4), (12, 14), (11.8, 18), (7, 19.4), (2.2, 18), (2, 14), (5, 12.4),
                   (2.6, 10), (3.4, 7.4)])
    shape(s, body, VARNISH, 3, round_planes(body))
    s.put(s.rect(4, 15, 4, 16) | s.rect(9, 15, 9, 16) | s.px((4, 9), (9, 9)), VARNISH[1])
    s.put(s.rect(7, 4, 7, 17), BONE[4])
    s.put(s.rect(6, 14, 8, 14), WOOD[1])
    s.stamp(["KKKKKKKKKKKK", "KghhhhhhhhiK", "KKKKKKKKKKKK"], 1, 19, FKEY)
    return s


def stand_bars():
    """Five bars on two brass rails, the mallet laid across the foot."""
    s = Spr(24)
    beam = s.rect(3, 20, 20, 20)
    shape(s, beam, WOOD, 2)
    for x in (4, 18):
        m = s.rect(x, 13, x + 1, 22) | s.rect(x - 1, 22, x + 2, 22)
        shape(s, m, WOOD, 2, [(edge(m, 1, 0), 3)])
    for a, b in (((1, 5), (20, 7)), ((1, 13), (20, 11))):
        m = s.line(a, b)
        shape(s, m, GOLD, 3)
    for k, ramp in enumerate((TEAL, TEAL, MOSS, GOLD, ROSE)):
        m = s.rect(2 + 4 * k, 2 + k, 4 + 4 * k, 16 - k)
        shape(s, m, ramp, 3, [(edge(m, 1, 0), 4), (edge(m, 0, 1), 2)])
        s.put(s.px((3 + 4 * k, 5 + k // 3), (3 + 4 * k, 13 - k // 2)), ramp[1])
    m = s.rect(7, 18, 13, 18)
    shape(s, m, PALE, 3)
    ball = s.ell(14, 18, 1.9, 1.9)
    shape(s, ball, CRIMSON, 3, [(edge(ball, 0, -1), 4)])
    return s


def stand_bellows():
    """The Bellowbox at rest on a three-legged stool, folds up, strap undone."""
    s = Spr(16, 24)
    for x0, x1 in ((4, 2), (12, 14), (8, 8)):
        m = s.limb([(x0, 17), (x1, 22.4)], .9)
        shape(s, m, WOOD, 2, [(edge(m, 1, 0), 3)])
    s.stamp(["KKKKKKKKKKKKKKKK", "KsttttttttttttuK", "KKKKKKKKKKKKKKKK"], 0, 15, FKEY)
    s.stamp([
        "KKKKKKKKKKKK",
        "KghhhhhhhhiK",
        "KsOsOsOsOttK",
        "KrsssssssstK",
        "KKKKKKKKKKKK",
        ".KDDDDDDDDK.",
        "KccccccccccK",
        ".KddddddddK.",
        "KccccccccccK",
        ".KddddddddK.",
        "KKKKKKKKKKKK",
        "KrsssssssstK",
        "KghhhhhhhhiK",
        "KKKKKKKKKKKK",
    ], 2, 2, {**FKEY, "c": CLOTH[1], "d": CLOTH[3], "D": CLOTH[4]})
    return s


def stand_drum():
    """The Hearth Drum hung on a frame, the flame to the front."""
    s = Spr(16, 24)
    feet(s, 8, 22, 5.2, 15)
    rim, skin = s.ell(8, 9, 7, 7.4), s.ell(8, 9, 5.2, 5.6)
    shape(s, rim, WOOD, 3, round_planes(rim))
    s.put(R.dilate(skin) & ~skin & rim, WOOD[1])
    for deg in (-90, -18, 54, 126, 198):
        x, y = kit.polar(8, 9, 6.6, deg)
        s.put(s.ell(x, y, 1.4, 1.4) & rim & ~skin, GOLD[3])
    s.put(skin, BONE[3])
    s.put(skin & ~R.shift(skin, 1, -1), BONE[4])
    s.stamp(["..o..", ".oo..", ".oRo.", "oRRRo", "oRyRo", ".ooo."], 5, 6, {**FKEY, "o": CRIMSON[3], "R": EMBER[3]})
    return s


FURNISH = {"stand_lute": stand_lute, "stand_whistle": stand_whistle, "stand_fiddle": stand_fiddle, "stand_bars": stand_bars,
           "stand_bellows": stand_bellows, "stand_drum": stand_drum}
