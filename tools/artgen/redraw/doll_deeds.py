"""What deeds bring to wear (docs/DEEDS.md): a hat folded from yesterday's news, a cloak hung with
little lanterns, a scarf knitted for two, a tin mug, and a blindfold for nights without a moon.

`parts.py` appends this module after doll_named's, so these rows have the highest numbers of their
layers. Once released those numbers are fixed: newer pieces go into a module appended after this one."""
from __future__ import annotations

from redraw import doll_capes as C
from redraw import doll_face_acc as F
from redraw import doll_hats2 as H
from redraw import doll_hip as W
from redraw import doll_kit as D
from redraw.doll_cloth import Cloth
from redraw.doll_kit import SECONDARY, TRIM, Art


# --- on the head -----------------------------------------------------------------------------
# A paper boat, sail and all, with the headline still readable to whoever stands close enough.
BOAT = Art("""
.........5.......
........455......
.......44555.....
.......445555....
......4445555....
.....444455555...
55...33333333...5
55454444444445555
.4444455555555555
.3344444444444455
..33444c4cc4c445.
..33344444444445.
..33333334444444.
""", 9, 16)


# --- on the back -----------------------------------------------------------------------------
LIT = Art("""
CDD
*+*
+*+
CDD
""", 1, 0)


def strung_cloak(sk, cv):
    """A plain dark cloak with a string of little lanterns slung across it, every one of them lit."""
    c = Cloth(sk, length=14.0, top=3.2, spread=4.2, n=9, hem=((0, 0.3), (0.5, 0.9), (1, 0)))
    m = C.cloak(cv, c, 3, [(c.strip(-0.1, 0.18), 4), (c.strip(0.5, 0.62, 0.35), 2)])
    cv.tone(c.hem(1) & m, 2)
    hooks = ((0.94, 0.06), (0.36, 0.22), (0.12, 0.50), (0.46, 0.78), (0.94, 0.86))
    with cv.channel(SECONDARY):
        for a, b in zip(hooks, hooks[1:]):
            mid = (0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]) + 0.07)
            cv.tone((D.line(c.q(*a), c.q(*mid)) | D.line(c.q(*mid), c.q(*b))) & m, 4)
    for t, l in ((0.34, 0.24), (0.12, 0.52), (0.46, 0.80)):
        x, y = c.q(t, l)
        with cv.channel(TRIM):
            D.draw(cv, LIT, D.Frame((max(4.0, x), min(40.0, y)), 0), C.BACK, soft=1)


def scarf_for_two(sk, cv):
    """Knitted too long for one: thick stripes in two colours, and an end left over for a friend."""
    p = sk.pose
    for k, (at, ln, sw) in enumerate((((-3.6, -5.8), 11.0, -6.0), ((-5.0, -7.0), 17.0, 8.0))):
        c = Cloth(sk, length=ln, top=2.0, spread=1.0 + 1.6 * p.cape, at=at, n=12, swing=sw, stiff=0.0 if k else 0.3,
                  hem=((0, 0.6), (0.5, 0.2), (1, 0.6)))
        cv.part(c.mask, C.BACK, 4, [(c.strip(0.62, 1.3), 3)])
        for a in (0.10, 0.44, 0.78) if k else (0.2, 0.62):
            band = c.strip(-0.3, 1.3, a, a + 0.17) & c.mask
            cv.tone(band, 4, ch=SECONDARY)
            cv.tone(band & c.strip(0.62, 1.3), 3, ch=SECONDARY)
        cv.tone(c.hem(1), 5, ch=TRIM)
    F_ = D.torso_frame(sk)
    wrap = F_.ell(-2.4, -7.0, 5.2, 2.8)
    cv.part(wrap, C.BACK, 4, [(F_.ell(-3.0, -8.2, 4.0, 1.2), 5), (F_.line((-7, -5.6), (1.4, -5.4)), 3)])
    cv.tone(F_.poly([(-5.4, -10), (-3.4, -10), (-4.2, -4), (-6.2, -4)]) & wrap, 4, ch=SECONDARY)


# --- on the hip ------------------------------------------------------------------------------
MUG = """
..EEEED.
44D111C.
4.45553.
4.45443.
.445443.
..44433.
..CDDCC.
"""


# --- on the face -----------------------------------------------------------------------------
# Over both eyes, knotted behind; somebody stitched a sleeping eye on it in case anyone asks.
BLINDFOLD = """
5............
.44.555555555
..34444444455
.4.3444E44E44
4..33444EE4EE
....333333333
"""

# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "cape": [("Lantern-Strung Cloak", strung_cloak), ("Scarf for Two", scarf_for_two)],
    "hip": [("Tin Mug", W.closed(W.hanging(MUG, drop=2, cord="C")))],
    "face_acc": [("Moonless Blindfold", F.piece(BLINDFOLD, -7, -2))],
    "headgear": [("Paper Boat", H.hat(BOAT))],
}
