"""Hushmote (24x24): a pale teal wisp called out of the piper's pipe. One round flame with a curling
tail, one glow, two slit eyes that show where it is going.

How it moves: like a held breath. It swells and sinks and has no edges to speak of; the eyes go first, the round of
it follows, and the tail says where it was. What it does suddenly it does without a sound. Poses are written in the
pixels of a 16x16 cell; the sheet's has 4 px more all round.
"""
from __future__ import annotations

import artkit as K
import raster as R
from redraw.afterlit_kit import canvas
from redraw.foe_kit import mirrored
from redraw.gale_kit import WISP

SPR = canvas(24, 24, 4, 4)
C = K.hx("8cf4e4")      # bright enough for enemies.glow_overlay
WHITE = K.hx("e6fff4")
KEY = {"d": WISP[2], "b": WISP[3], "a": WISP[4], "c": C, "w": WHITE, "k": K.INK}
# the four pieces of the burst shell, clockwise from the upper left; they shrink as they fly
SHARDS = ((("..aa", ".acw", "acw.", "aw.."), ("aa..", "wca.", ".wca", "..wa"), ("..wb", ".wcb", "wcb.", "bb.."),
           ("bw..", "bcw.", ".bcw", "..bb")),
          ((".aa", "acw", "aw."), ("aa.", "wca", ".wa"), (".wb", "wcb", "bb."), ("bw.", "bcw", ".bb")),
          (("ac", "a."), ("ca", ".a"), (".b", "ab"), ("b.", "ba")))


def mote(x=8.5, y=8.5, rx=4.6, ry=4.6, core=0.55, heat=0, look=(1, 0), eyes="open", tail=((-2, -3), (-4.6, -6)), root=3.0, deg=0.0, crack=0,
         wisps=()):
    """(x, y): its middle. core: how much of it is alight (heat 1: white). look: where the slits are off the middle.
    tail: points of the lick behind it, from the middle. wisps: what it leaves, (x, y, tone)."""
    s = SPR()
    lick = s.limb([(x, y), *[(x + a, y + b) for a, b in tail]], root, 0.7)
    s.put(lick, WISP[3])
    s.put(lick & R.shift(lick, -1, 0) & R.shift(lick, 0, 1), WISP[4])
    m = s.ell(x, y, rx, ry, deg)
    s.put(m, WISP[4])
    s.put(m & ~s.ell(x + 0.8, y - 1.0, rx, ry, deg), WISP[3])
    s.put(m & ~s.ell(x + 1.2, y - 1.8, rx + 0.4, ry + 0.2, deg) & s.rect(-4, int(y), int(x), 20), WISP[2])
    if core > 0:
        g = s.ell(x + look[0] * 0.8, y - 0.3 + look[1] * 0.8, rx * core + 0.5, ry * core + 0.5, deg) & m
        s.put(g, C)
        if heat:
            s.put(s.ell(x + look[0] * 0.6, y - 0.2 + look[1] * 0.6, rx * core * (0.5 + 0.28 * heat), ry * core * (0.5 + 0.28 * heat), deg) & m, WHITE)
    ex, ey = int(round(x + look[0] * 1.4 - 1)), int(round(y + look[1] * 1.4 - 1))
    slits = {"open": ((0, 0), (0, 1), (2, 0), (2, 1)), "shut": ((-1, 1), (0, 1), (2, 1), (3, 1)), "wide": ((0, -1), (0, 0), (0, 1), (2, -1), (2, 0), (2, 1)),
             "mean": ((-1, -1), (-1, 0), (0, 0), (0, 1), (3, -1), (3, 0), (2, 0), (2, 1)), "none": ()}[eyes]
    s.put(s.px(*[(ex + a, ey + b) for a, b in slits]), K.INK)
    for k in range(crack):
        pts = (((-5, 0), (-2, 1), (0, 0), (2, 2), (5, 1)), ((1, -5), (0, -2), (1, 1), (-1, 3), (0, 5)))[k]
        s.put(s.line(*[(x + a, y + b) for a, b in pts]) & m, K.INK)
    s.outline()
    for a, b, tone in wisps:
        s.put(s.px((a, b), (a + 1, b)) & ~s.alpha, WISP[tone])
    return s


def deaths():
    """It holds its breath as long as it can. Then the shell of it cracks, pops into four curved shards, and where
    it was the smallest lick of light goes up and out."""
    out = [mote(8.5, 8.0, 5.0, 5.2, 0.7, 0, (0, 0), "shut", ((-1, -4), (1, -7))),
           mote(8.5, 8.0, 5.8, 5.8, 0.8, 1, (0, 0), "wide", ((0, -4), (0, -6.6)), crack=1),
           mote(8.5, 8.0, 6.2, 6.0, 0.9, 1, (0, 0), "none", ((0, -3), (0, -6)), crack=2)]
    places = (((1, 1), (11, 1), (11, 10), (1, 10)), ((-1, 1), (14, 1), (14, 11), (-1, 11)), ((-2, 5), (16, 5), (15, 14), (0, 14)),
              ((-2, 10), (16, 10), (14, 16), (1, 16)))
    for i, at in enumerate(places):
        s = SPR()
        for piece, (x, y) in zip(SHARDS[min(i, 2)], at):
            s.stamp(piece, x, y, KEY)
        h = (3.0, 2.4, 1.8, 1.0)[i]
        flame = s.limb([(8.4, 9 - i * 1.5), (8.4 + (1, -1, 1, 0)[i], 9 - i * 1.5 - h * 1.6)], h * 0.8, 0.6)
        s.put(flame, WISP[4] if i < 3 else WISP[3])
        if i < 3:
            s.put(s.ell(8.4, 9 - i * 1.5, h * 0.4, h * 0.4), (WHITE, C, C)[i])
        s.outline()
        out.append(s)
    return out


def frames():
    fly = []
    for i in range(8):
        up, late, last = (K.sin(2 * 3.14159265 * (i / 8 - d)) for d in (0, 0.14, 0.3))
        fly.append(mote(8.6, 8.4 - 0.9 * up, 4.6 - 0.35 * late, 4.6 + 0.45 * late, 0.55 + 0.08 * up, look=(1, 0),
                        tail=((-2.4, -3.2 + 0.5 * late), (-4.4 + 1.1 * last, -6.0 + 0.9 * late))))
    # It goes out, all but; listens; and is there again.
    fly_look = [mote(8.5, 8.8, 4.8, 4.2, 0.5, eyes="shut", tail=((-2.4, -2.6), (-5, -4.6))), mote(8.5, 9.0, 4.4, 4.0, 0.25, eyes="shut", tail=((-2, -2.4), (-4, -4))),
                mote(8.5, 9.2, 4.0, 3.8, 0.0, eyes="shut", tail=((-1, -2), (-3, -3.4)), root=2.4), mote(8.5, 9.2, 4.0, 3.8, 0.0, 0, (-1, 0), "open", ((-1, -2), (-1, -4.4)), 2.4),
                mote(8.5, 9.2, 4.0, 3.8, 0.0, 0, (1, -1), "open", ((-1, -2), (1, -4.4)), 2.4), mote(8.5, 8.8, 4.2, 4.4, 0.3, 0, (1, 0), "shut", ((-1, -3), (-1, -6))),
                mote(8.5, 7.8, 4.8, 5.2, 0.8, 1, (1, 0), "wide", ((-1.6, -4), (-3, -7.4)), wisps=((1, 12, 3), (14, 14, 4))),
                mote(8.5, 8.2, 4.6, 4.8, 0.6, tail=((-2.2, -3.4), (-3.8, -6.4)))]
    turn = [mirrored(mote(8.4, 8.6, 4.4, 4.6, 0.5, look=(0, 0), tail=((-2.6, -2.6), (-5.4, -4.4))), 12), mote(8.0, 8.6, 4.0, 4.9, 0.5, 0, (0, 0), "shut", ((0.4, -3.6), (1.6, -7))),
            mote(8.6, 8.4, 4.9, 4.3, 0.55, look=(2, 0), tail=((-1.6, -3.4), (-1.0, -6.4)))]
    notice = [mote(8.5, 9.0, 5.0, 4.0, 0.4, eyes="shut", tail=((-2, -2.4), (-4.6, -4))), mote(8.5, 6.8, 4.2, 5.6, 0.7, 1, (1, 0), "wide", ((-1, -4.6), (-1, -8.2))),
              mote(8.5, 7.2, 4.4, 5.2, 0.7, 1, (1, 0), "wide", ((-1.6, -4.2), (-2.4, -7.6))), mote(8.6, 8.4, 4.8, 4.4, 0.6, tail=((-2.4, -3), (-4.4, -5.6)))]
    # It draws breath: in, in, in, until it is twice what it was and as white as it gets, and its tail stands up.
    windup = [mote(8.4, 8.8, 4.4, 4.2, 0.4, 0, (1, 0), "mean", ((-2, -2.6), (-4.4, -4.6))), mote(8.2, 8.4, 5.0, 5.0, 0.62, 1, (1, 0), "mean", ((-2, -3.8), (-3.4, -7))),
              mote(8.0, 8.2, 5.6, 5.6, 0.72, 1, (1, 0), "mean", ((-1, -4.6), (-1.4, -8.6))), mote(7.8, 8.0, 6.2, 6.1, 0.80, 2, (1, 0), "mean", ((-0.4, -5), (0.4, -9.4))),
              mote(7.6, 8.0, 6.7, 6.5, 0.86, 2, (1, 0), "mean", ((0, -5), (1.6, -9.4)))]

    def dart(way, k):
        a = {"": 0.0, "_down": 48.0, "_up": -48.0}[way]
        at = lambda d, off=0.0: (K.polar(0, 0, d, a + 180)[0] + K.polar(0, 0, off, a + 90)[0], K.polar(0, 0, d, a + 180)[1] + K.polar(0, 0, off, a + 90)[1])
        wag = (0.0, 1.2, 0.0, -1.2)[k]
        long = (10.6, 8.0, 7.4, 8.0)[k]
        hx, hy = K.polar(9.6, 8.4, (2.6, 1.4, 1.4, 1.4)[k], a)
        trail = [K.polar(hx, hy, long + 2 + n * 2, a + 180 + (8, -8)[n % 2]) for n in range(2 if k == 0 else 1)]
        look = {"": (1.6, 0), "_down": (1.1, 1.1), "_up": (1.1, -1.1)}[way]
        return mote(hx, hy, (6.0, 5.2, 5.0, 5.2)[k], (3.4, 3.8, 3.9, 3.8)[k], 0.66, 1, look, "mean" if k == 0 else "open",
                    (at(5, wag * 0.4), at(long, wag)), 3.0, a, wisps=[(round(x), round(y), 3) for x, y in trail if y < 18 and x > -3])
    darts = {f"dart{w}": [dart(w, k) for k in range(4)] for w in ("", "_down", "_up")}
    # Out of breath: small, dull, its tail hanging; it fills again from the middle.
    recover = [mote(8.6, 8.6, 5.4, 3.6, 0.3, 0, (1, 0), "shut", ((-3.4, 1.4), (-6, 3.4))), mote(8.5, 9.4, 4.0, 3.6, 0.0, 0, (1, 0), "shut", ((-2.6, 2), (-4, 4.4)), 2.2),
               mote(8.5, 9.4, 3.9, 3.7, 0.15, 0, (1, 0), "shut", ((-3, 0), (-5, 1.6)), 2.2), mote(8.5, 9.0, 4.2, 4.1, 0.35, tail=((-2.8, -1.4), (-5, -1.6)), root=2.6),
               mote(8.5, 8.7, 4.5, 4.4, 0.5, tail=((-2.6, -2.8), (-4.8, -4.6)))]
    hurt = [mote(6.6, 8.6, 3.8, 5.0, 0.2, 0, (-1, 0), "shut", ((3, -2), (6.4, -3.4))), mote(7.4, 9.0, 4.9, 3.9, 0.2, 0, (0, 0), "shut", ((1.6, -3), (4, -5.4))),
            mote(8.2, 8.7, 4.4, 4.6, 0.4, tail=((-1.4, -3.2), (-2.4, -6)))]
    hurt_back = [mote(10.4, 8.6, 3.8, 5.0, 0.2, 0, (1.4, 0), "shut", ((-3.4, -1.4), (-7, -2.2))), mote(9.6, 9.0, 4.9, 3.9, 0.2, 0, (1, 0), "shut", ((-2.6, -2.6), (-6, -3.6))),
                 mote(8.8, 8.7, 4.4, 4.6, 0.4, tail=((-2.2, -3.2), (-4.4, -5.4)))]
    return {"fly": fly, "fly_look": fly_look, "turn": turn, "notice": notice, "windup": windup, **darts, "recover": recover,
            "hurt": hurt, "hurt_back": hurt_back, "death": deaths()}


ENEMIES = {"hushmote": frames}
