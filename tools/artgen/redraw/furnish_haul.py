"""What Hob Tallow gives for a lodging (docs/LAMP_CART.md): Patience's old lamp on a stand of its own, and her bell."""
from __future__ import annotations

import artkit as K
import raster as R
from redraw import haul_cart as C


def patience_lamp():
    """Her spare lamp, as she carries it, on the stump of a cart wheel. 40x64."""
    s = K.Spr(40, 64)
    m = s.rect(7, 54, 32, 62)
    s.solid(m, C.OAK, tones=(1, 2, 3, 4), radius=4, cuts=(0.2, 0.5, 0.84))
    for x in range(10, 32, 5):
        s.put(s.rect(x, 55, x, 62), C.OAK[1])
    for y in (54, 61):
        s.put(s.rect(6, y, 33, y + 1), K.STEEL[2])
        s.put(s.rect(6, y, 33, y), K.STEEL[3])
    s.put(s.rect(17, 56, 22, 60), C.BRASS[3])
    s.put(s.rect(17, 56, 22, 56), C.BRASS[5])
    lamp = C.lamp(3, 0)
    s.over(lamp, 20 - C.LAMP[0], 54 - 65)
    s.put(R.dilate(s.alpha) & ~s.alpha & s.rect(1, 1, 38, 63), K.INK)
    return s


def patience_bell():
    """The bell from her front on a board by the door, with a cord to pull. 24x32, on the wall."""
    s = K.Spr(24, 32)
    m = s.poly([(4, 1), (19, 1), (19, 9), (12, 13), (4, 9)])
    s.solid(m, C.RED, tones=(1, 2, 3, 4), radius=5)
    s.put(s.rect(5, 2, 18, 2), C.RED[5])
    arm = s.limb([(8, 5), (13, 4), (16, 7)], 1.3)
    s.solid(arm, C.BRASS, tones=(2, 3, 4), radius=2)
    s.over(C.bell(), 13 - 14, 9 - 4)
    s.put(s.rect(12, 25, 12, 29), K.HIDE[3])
    k = s.rect(11, 29, 13, 30)
    s.put(R.dilate(k) & ~s.alpha, K.INK)
    s.put(k, C.RED[4])
    return s


FURNISH = {"patience_lamp": patience_lamp, "patience_bell": patience_bell}
