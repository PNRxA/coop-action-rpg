"""What Halfpace's caches give to wear (docs/CHARTS.md): the surveyor's three pieces, worn soft, and all of it
a size too small. Undyed felt and canvas, brown ink, a tape with every foot marked at half a pace.

`parts.py` appends this module last, so these rows have the highest numbers of their layers. Once
released those numbers are fixed: newer pieces go into a module appended after this one."""
from __future__ import annotations

from redraw import doll_capes as C
from redraw import doll_garment as G
from redraw import doll_hats2 as H
from redraw import doll_kit as D
from redraw import doll_tops2 as T2
from redraw.doll_kit import SECONDARY, TRIM, Art

# --- on the head -----------------------------------------------------------------------------
# A low felt hat with a brim to keep the drips off the paper, and a corner of paper in its band.
FELT = Art("""
.....4455........
...44455555......
..3344455555.....
..33444444555....
..33344444455....
..aabbbccccdd....
.33334444444455..
.3333344444444455555
222233333333334445
2222
""", 9, 13)
PENCILS = Art("""
..F...
.FE.F.
.EE.EF
.DE.DE
.DD.DE
.CD.CD
""", 9, 14)
CORNER = Art("""
.EF
DEF
DDE
""", 1, 9)


# --- a coat ----------------------------------------------------------------------------------
def measured_coat(sk, cv):
    """A short canvas coat with its pockets let down by paper, and the tape round the neck."""
    g = T2.Gown(sk, 5.4, 1.5, split=True, cut=((0.0, 0.2), (0.5, -0.3), (1.0, 0.1)))
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.1)
    T2.far_panel(sk, cv, g, 4.4, D.PRIMARY)
    m = T2.coat(sk, cv, g, 1.0)
    here = m & (cv.slot == 3)
    cv.tone(g.rim(1, m), 3)
    G.belt(sk, cv, 2, D.PRIMARY, 4)
    a, b = g.at(0.5, 0.2), g.at(0.5, 0.75)
    pocket = D.Frame(((a[0] + b[0]) / 2, min(42.0, (a[1] + b[1]) / 2)), 0 if F.deg > 50 else F.deg)
    flap = pocket.poly([(-3.0, -2.4), (3.0, -2.4), (3.0, 2.4), (-3.0, 2.4)]) & here
    cv.part(flap, 3, 4, [(pocket.poly([(-3, -2.6), (3, -2.6), (3, -1.2), (-3, -1.2)]), 5)], soft=1)
    with cv.channel(SECONDARY):                                     # a fold of a chart looks out of it
        cv.tone(pocket.poly([(-1.6, -4.0), (1.8, -4.4), (1.8, -2.4), (-1.6, -2.4)]) & here, 5)
    G.near_sleeve(sk, cv, 1.6, 2.1, cuff=4)
    T2.stand_collar(sk, cv, D.PRIMARY, 1.7, 1.2, 5)
    # The tape: round the neck, one end longer than the other, a dark tick at every half pace.
    for x, y0, y1 in ((3.0, -7.4, 0.6), (-0.6, -7.6, -2.4)):
        for k in range(int((y1 - y0) * 2)):
            y = y0 + k / 2
            q = F.ell(x, y, 0.9, 0.5) & (cv.slot == 3)
            cv.tone(q, 2 if int(y * 2) % 4 == 0 else 5, ch=TRIM)


# --- on the back -----------------------------------------------------------------------------
# Three rolls of charts under one strap; the longest has a ribbon, the shortest has come undone.
ROLLS = C.grid("""
...555......
..53455..44.
..54355.4554
..55555.4344
.4455555.444
.44555554555
.44455554555
.cccddddeeee
.bbccccddddd
.44455554555
.44455554455
.44455554455
.cccddddeeee
.bbccccddddd
.34444554444
..3344443344
...33333.33.""")


def bundle_of_charts(sk, cv):
    C.strap(cv, sk, ROLLS, (0.4, 0.4), -24)


# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "headgear": [("Halfpace's Hat", H.hat(FELT, [(CORNER, H.FLAT)], under=[PENCILS]))],
    "top": [("Measured Coat", measured_coat, 1.6)],
    "cape": [("Bundle of Charts", bundle_of_charts)],
}
