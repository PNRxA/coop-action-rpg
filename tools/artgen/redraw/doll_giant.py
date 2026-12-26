"""What Old Fathom gives back, to wear (docs/OLD_FATHOM.md): the two named pieces (items 1733 and 1734) and the set
*Lost Property*. A house, a kettle, a coat's worth of rope: somebody dropped it, it was picked up, here it is again.

`parts.py` appends this module after doll_deeds', so these rows have the highest numbers of their layers. Once
released those numbers are fixed: newer pieces go into a module appended after this one."""
from __future__ import annotations

import raster as R
from redraw import doll_capes as C
from redraw import doll_garment as G
from redraw import doll_hats2 as H
from redraw import doll_hip as W
from redraw import doll_kit as D
from redraw import doll_tops2 as T2
from redraw.doll_cloth import Cloth
from redraw.doll_kit import SECONDARY, TRIM, Art, edge, lerp

# --- on the head -----------------------------------------------------------------------------
# One of the houses off its crown. Somebody is in.
HOUSE = Art("""
.........de......
........cdde.....
........ccdde....
.......bccddde...
......bbccdddde..
.....bbcccdddddee
....aaaaaaaaaaaaa
.....44555555556.
.....45**55bbc56.
.....45++55bbc56.
......455555bbc56
......445555bbc55
..aaaaaaaaaaaaaaa
..bccccdddddddddd
.bbcccccddddddddd
bbbbbbbcccccccccc
bbbbbbbb.........
""", 8, 19)
CHIMNEY = Art("""
5566.
.455.
.345.
..345
..345
""", 4, 17)
SMOKE = Art("""
.66...
666...
.566..
...56.
""", 4, 21)


def crooked_chimney(sk, cv):
    H.hat(HOUSE, under=[(SMOKE, H.bend(-20, 5.0, 0.9)), CHIMNEY])(sk, cv)


# --- coats -----------------------------------------------------------------------------------
def rope(cv, m, on, ch=SECONDARY):
    """A band of line laid over `on`: lit strands with a dark one between every two."""
    m = m & on
    x, y = R.grid(D.W, D.H)
    cv.tone(m, 5, ch=ch)
    cv.tone(m & ((x.astype(int) + y.astype(int)) % 3 == 0), 3, ch=ch)
    cv.tone(R.shift(m, 0, 1) & on & ~m, 2)


SEAL = Art("""
.55.
5665
5456
.44.
4..3
""", 1, 2)
SEAL = Art.of({q: "ABCDEF"[int(c) - 1] for q, c in SEAL.cells.items()})


def rope_coat(sk, cv):
    """A sleeve's worth of its own coat, and the line it was tied up with, sealed so that nobody asks."""
    g = T2.Gown(sk, 7.6, 1.8, cut=((0.0, 0.6), (0.2, -0.6), (0.45, 0.7), (0.7, -0.4), (1.0, 0.5)))
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.2)
    m = T2.coat(sk, cv, g, 1.1)
    here = m & (cv.slot == 3)
    cv.tone(g.rim(1, m), 3)
    rope(cv, F.poly([(-7.0, -6.4), (-4.0, -7.4), (6.0, -1.8), (6.0, 0.2)]), here)
    for l in (0.12, 0.46):
        rope(cv, D.poly([g.at(-0.5, l + 0.14), g.at(1.5, l), g.at(1.5, l + 0.21), g.at(-0.5, l + 0.35)]), here)
    x, y = g.at(0.5, 0.44)
    with cv.channel(TRIM):
        D.draw(cv, SEAL, D.Frame((x, min(42.0, y)), 0), 3, soft=1)
    G.near_sleeve(sk, cv, 1.62, 2.2, 2.2)
    sh, el, hd = D.arm(sk, True)
    for q in (lerp(sh, el, 0.62), lerp(el, hd, 0.5)):       # and once round the arm, twice
        cv.tone(D.disc(q, 2.6, 0.7) & (cv.slot == 5), 5, ch=SECONDARY)
    T2.stand_collar(sk, cv, D.PRIMARY, 2.0, 1.4, 5)


SHOT = Art("""
.F.
F*F
E+E
""", 1, 2)


def deep_pockets(sk, cv):
    """A plain coat, and two pockets that were cut for something else. Whatever is in there is still warm."""
    g = T2.Gown(sk, 8.0, 1.2, split=True, cut=((0.0, 0.3), (1.0, 0.0)))
    F = g.F
    G.far_sleeve(sk, cv, 1.8, 2.0)
    T2.far_panel(sk, cv, g, 7.0, D.PRIMARY)
    m = T2.coat(sk, cv, g, 0.9)
    here = m & (cv.slot == 3)
    cv.tone(here & F.line((0.8, -7.0), (0.8, -1.8)), 2)
    T2.dots(cv, [F.p(2.0, y) for y in (-5.6, -3.4)], 5, ch=SECONDARY)
    G.belt(sk, cv, 3, SECONDARY, 5)
    a, b = g.at(0.42, 0.28), g.at(0.42, 0.80)
    c = lerp(a, b, 0.5)
    lying = F.deg > 50
    fr = D.Frame((c[0], min(42.4, c[1])), 0 if lying else round(-10 * sk.pose.cape))
    D.draw(cv, SHOT, D.Frame(fr.p(-1.0, -3.4), 0), 3, soft=1)
    D.draw(cv, SHOT, D.Frame(fr.p(2.4, -2.8), 0), 3, soft=1)
    bag = fr.blob([(-3.6, -2.2), (3.4, -2.2), (4.2, 1.2), (3.0, 3.8), (-2.8, 3.8), (-4.2, 1.2)])
    with cv.channel(SECONDARY):
        cv.part(bag, 3, 4, [(fr.poly([(-6, -4), (-1.8, -4), (-2.2, 6), (-6, 6)]), 3), (edge(bag, 0, 1), 3), (edge(bag, 0, -1), 5),
                            (fr.poly([(1.4, -1.2), (5, -1.2), (5, 1.6), (1.4, 1.0)]), 5), (fr.line((-5, -0.4), (5, -0.4)), 2)], soft=1)
        cv.tone(fr.px((0.2, 0.8)) & bag, 6, ch=TRIM)
    G.near_sleeve(sk, cv, 1.62, 2.1, cuff=3, cuff_ch=SECONDARY)
    T2.stand_collar(sk, cv, D.PRIMARY, 1.8, 1.2, 5)


# --- on the back -----------------------------------------------------------------------------
STAMP = Art("""
.55555.
5.....5
5.555.5
5..5..5
.55555.
""", 3, 2)
STAMP = Art.of({q: "E" for q in STAMP.cells})


def owed_and_paid(sk, cv):
    """A bill as long as a cloak, every line of it entered by hand; the last one is stamped."""
    c = Cloth(sk, length=15.0, top=4.0, spread=3.4, stiff=0.1, hem=((0, 0.4), (1, 0.4)))
    m = C.cloak(cv, c, 5, [(c.strip(-0.2, 0.1), 6), (c.strip(0.8, 1.2, 0.1), 4)])
    ls = [0.14 + 0.115 * k for k in range(7)]
    for k, l in enumerate(ls):
        ends = (0.62, 0.50, 0.58, 0.44, 0.60)[k % 5]
        cv.tone(D.line(c.q(0.14, l), c.q(ends, l)) & m, 3, ch=SECONDARY)
        cv.tone(D.line(c.q(0.72, l), c.q(0.86, l)) & m, 2, ch=SECONDARY)
    cv.tone(D.line(c.q(0.12, 0.66), c.q(0.9, 0.62)) & m, 4, ch=TRIM)
    x, y = c.q(0.40, 0.86)
    for q in STAMP.place(D.Frame((x, y), 0)).values():
        cv.tone(q & m, 4, ch=TRIM)
    # The end has rolled itself up.
    a, b = c.q(-0.06, 1.0), c.q(1.02, 1.0)
    roll = D.taper((max(3.4, a[0]), min(44.0, a[1])), (max(3.4, b[0]), min(44.0, b[1])), 1.5, 1.5)
    roll[46:] = False
    cv.part(roll, C.BACK, 5, [(edge(roll, 0, -1), 6), (edge(roll, 0, 1), 3)], soft=2)
    top = c.F.taper((-6.0, -6.6), (1.4, -7.8), 1.4, 1.2)
    with cv.channel(SECONDARY):
        cv.part(top, C.BACK, 3, [(edge(top, 0, -1), 5)])


LAMP = Art("""
.d.
ddd
*+*
+*+
ddd
""", 1, 0)
KEY_ = Art("""
.E.
E.E
.E.
.E.
.EE
.E.
.EE
""", 1, 0)
BOB = Art("""
ded
cde
cde
.d.
.c.
""", 1, 0)


def beard_of_lines(sk, cv):
    """A bit of its beard, as it was: lines of every length, and on the ends what they had caught."""
    p = sk.pose
    back = Cloth(sk, length=8.0, top=4.0, spread=3.6, stiff=0.1, hem=((0, 0.6), (0.2, -1.4), (0.4, 0.8), (0.6, -1.0), (0.8, 0.6), (1, -0.6)))
    C.cloak(cv, back, 2, [(back.strip(-0.2, 0.2), 3)])
    grid = R.grid(D.W, D.H)
    twist = (grid[0].astype(int) + grid[1].astype(int)) % 3 == 0
    lines = ((0.92, 12.0, BOB), (0.66, 9.6, LAMP), (0.38, 13.0, KEY_), (0.14, 8.8, BOB), (-0.14, 11.4, LAMP))
    for t, ln, hung in lines:
        c = Cloth(sk, length=ln, top=3.6, spread=5.6, stiff=0.06, n=10)
        q = [c.q(t, i / 10) for i in range(11)]
        m = D.none()
        for a, b in zip(q, q[1:]):
            m |= D.cap(a, b, 0.6)
        m[46:] = False
        cv.part(m, C.BACK, 5, soft=1)
        cv.tone(m & twist, 3)
        x, y = q[-1]
        with cv.channel(TRIM if hung is KEY_ else SECONDARY):
            D.draw(cv, hung, D.Frame((max(4.0, min(42.0, x)), max(3.0, min(45.0 - hung.bottom, y))), 0), C.BACK, soft=1)
    roll = back.F.taper((-6.6, -6.2), (1.6, -7.8), 2.0, 1.6)
    cv.part(roll, C.BACK, 5, [(edge(roll, 0, 1), 3)])
    cv.tone(roll & twist, 3)


# --- on the hip ------------------------------------------------------------------------------
KETTLE = """
...CDDDD.
..C.....D
..C..E..D
5...3553.
54.222222
.4.445556
.34344555
..3334455
...33344.
...2222..
"""

# Appended to the tables of their layers in this order: the numbers are saved.
ROWS = {
    "top": [("Deep Pockets", deep_pockets, 1.6), ("Rope-Bound Coat", rope_coat, 1.6)],
    "cape": [("Owed and Paid", owed_and_paid), ("Beard of Lines", beard_of_lines)],
    "headgear": [("Crooked Chimney", crooked_chimney)],
    "hip": [("Someone's Kettle", W.closed(W.hanging(KETTLE, drop=2, cord="CC")))],
}
