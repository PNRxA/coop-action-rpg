"""The Tallykeeper's three pieces from the challenges' glint shelf, one per row of `ROWS`: what the
lamp keepers of Lanternrest wear while they count the nights. Tallow-coloured brass, sooty cloth,
strokes of tally chalk and chips of pale lamp glass.

`parts.py` appends this module last, so these rows have the highest numbers of their layers. Once
released those numbers are fixed: newer pieces go into a module appended after this one."""
from __future__ import annotations

import math

from redraw import doll_capes as C
from redraw import doll_hats2 as H
from redraw import doll_hip as W
from redraw import doll_kit as D
from redraw.doll_cloth import Cloth
from redraw.doll_kit import SECONDARY, TRIM, Art, edge


# --- on the head -----------------------------------------------------------------------------
# An eyeshade like a clerk's, its peak three leaded panes of lamp glass on a brass rim.
VISOR_BAND = Art("""
......4445....
.4444444444...
33344444444...
3333..........
""", 7, 7)
VISOR_PEAK = Art("""
..EEEF........
.EE*EbFFFF....
4D**DbE*EbFF..
44DDDbDEDbDEF.
344444bDDbDDE5
......444bCDD5
.........34445
""", 0, 8)
VISOR_TAILS = Art("""
...cdd
..cddd
.ccd..
.cd.cd
DE..cd
*E..dd
.D..DE
....*E
....D.
""", 11, 5)


# --- on the back -----------------------------------------------------------------------------
def tally_mantle(sk, cv):
    """A sooty mantle with a count of five chalked down it, a waxed collar cape, and chips of lamp
    glass on cords for weights along the hem."""
    c = Cloth(sk, length=12.0, top=3.6, spread=4.6, n=9, hem=((0, 0.2), (0.45, 1.0), (1, 0)))
    m = C.cloak(cv, c, 3, [(c.strip(-0.1, 0.16), 4), (c.strip(0.72, 1.2, 0.1), 2)])
    a, b = c.q(0.32, 0.45), c.q(0.32, 0.9)
    lean = -math.degrees(math.atan2(b[0] - a[0], b[1] - a[1]))
    turn = math.copysign(90, lean) if abs(lean) > 30 else 0        # upright or flat: thin strokes don't survive a slant
    with cv.channel(SECONDARY):
        for ch, on in sorted(COUNT.place(D.Frame(c.q(0.32, 0.66), turn)).items()):
            cv.tone(on & m, D.KEY[ch][0])
        cv.tone(c.hem(1), 3)
    for t, l in ((0.02, 1.14), (0.46, 1.22)):
        x, y = c.q(t, l)
        with cv.channel(TRIM):
            D.draw(cv, CHIP, D.Frame((max(4.0, x), min(43.0, y)), 0), C.BACK)
    k = 1 - min(1.0, max(0.0, sk.pose.cape_lift))
    up = Cloth(sk, length=4.2, top=3.8 + 1.4 * k, spread=1.0 + 2.8 * k, n=6, hem=((0, 0.6), (0.25, -0.4), (0.5, 0.8), (0.75, -0.4), (1, 0.4)))
    y = up.mask | C.neck(up, 5.0, 2.2)
    with cv.channel(SECONDARY):
        cv.part(y, C.BACK, 4, [(up.strip(-0.2, 0.2), 5), (up.strip(0.42, 0.56, 0.3), 3), (edge(y, 0, 1), 3)])


COUNT = Art("""
d.d.d.d
d.d.d.f
d.d.f.d
d.f.d.d
f.d.d.d
d.d.d.d
""", 3, 3)
CHIP = Art("""
.E.
D*F
D+E
.C.
""", 1, 1)


# --- on the hip ------------------------------------------------------------------------------
# A brass-cornered case with a moon window, its folded leaves hanging out.
ALMANAC = """
.45555.
344EE45
34E**D5
34E+*D5
344DD45
3333334
.efffe.
.eccde.
.cdddc.
..efffe
..cdccc
"""

# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "cape": [("Tallykeeper's Mantle", tally_mantle)],
    "hip": [("Pocket Almanac", W.closed(W.hanging(ALMANAC, drop=1, cord="CC")))],
    "headgear": [("Glintglass Visor", H.hat(VISOR_BAND, [VISOR_PEAK],
                                            under=[(VISOR_TAILS, H.fall(-4))]), "keep")],
}
