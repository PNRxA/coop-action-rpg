"""Face accessories: glasses, masks, scarves and paint, placed on the head frame over the face.
Eyes sit on x 1..4, y 0..1 (some styles from y -1): masks leave them open or cover them whole."""
from __future__ import annotations

from redraw import doll_kit as D
from redraw.doll_face import dangle, worn
from redraw.doll_kit import SECONDARY, TRIM, Art


def piece(rows, x0, y0, ch=0, line=False, sway=99):
    """A grid whose first cell is (x0, y0) of the head frame; see doll_face.worn."""
    art = Art(rows, -x0, -y0)
    return lambda sk, cv: worn(sk, cv, dangle(art, sk, sway), ch, line)


GLASSES = """
......DE.DE..
CCCC.D..D..C.
....CD..D..C.
......CC.CC..
"""
MONOCLE = """
..EF..
.E..F.
.E..E.
.DEE..
.D....
.D....
E.....
D.....
.D....
"""
GOGGLES = """
.....EFE.EFE.
bccccEfdEEfdE
bbbbbEedDEedD
.....DDD.DDD.
"""
FACE_SCARF = """
33.........
33445555555
.3344555555
.3333444555
.3344333344
..333444444
...3334444.
.....3344..
......34...
"""
DOMINO = """
.....4.....5
.....4444555
CCCCC4..4.55
.....3..3.4.
......33.34.
"""
KILN = """
..334444..
.334455555
.334445555
.33**44**5
.33+*44+*4
.334444455
.332424244
..32424244
...333344.
"""
VEIL = """
5.......
56666666
55666666
55666566
45566566
45565566
44555556
.EFEFEFE
.D..D..D
"""
BANDAGE = """
.4555555555
.5544444444
45545555555
44DE.......
..5544.....
...455.....
....455....
....4555...
"""
HALF_MOON = """
CCC..........
...CCE..E..E.
......EF.EF..
"""
VISOR = """
.....cddddde
CCCCCcffeedd
CCCC.bcccccc
......bbbbb.
"""
LEAF_MASK = """
....4.445...
.5..44*555..
.4544445555.
..34..5.55..
..33..4.4...
...33344455.
...344.344..
..33....33..
"""
GEMS = """
....*..
...+*..
...D...
*......
+*....*
D+...D+
"""
SOOT = """
.22...
..2...
......
......
22....
322..2
.23...
"""
FILTER = """
CC...........
..CC.........
....C4455555.
....3444555bde.
....334455bdefe
....333444bdeee
.....33344bcdd.
...........cc..
"""


def goggles(glow):
    art = Art(GOGGLES.translate(str.maketrans("edf", "&&@")) if glow else GOGGLES, 6, 1)
    return lambda sk, cv: worn(sk, cv, art, TRIM)


def neck_scarf(sk, cv):
    """A thick wrap round the neck and a tail with a trim end that streams with the hair motion."""
    F, (sw, lift) = D.torso_frame(sk), sk.pose.hair
    root, end = F.p(-3.0, -7.2), F.p(-6.6 - sw * 2.0, -1.6 - max(0.0, sw) * 2.0 - lift * 1.2)
    tail = D.taper(root, end, 1.3, 1.7)
    cv.part(tail, 3, 3, [(D.edge(tail, 0, -1), 4)])
    cv.paint(D.disc(end, 1.6) & tail & cv.fill, ch=TRIM)
    n = sk.neck                                               # over the shoulder and under the chin
    wrap = D.disc((n[0] + 0.2, n[1] + 0.9), 4.9, 2.3)
    cv.part(wrap, 5, 4, [(D.edge(wrap, 0, 1), 3), (D.disc((n[0] + 2.2, n[1] + 0.1), 2.2, 1.0), 5),
                         (D.line((n[0] - 4, n[1] + 1), (n[0] + 1, n[1] + 2)), 3)])


FACE_ACC = [
    ("Round Glasses", piece(GLASSES, -5, -1, TRIM)),
    ("Monocle", piece(MONOCLE, -1, -1, TRIM)),
    ("Lowered Goggles", goggles(False)),
    ("Neck Scarf", neck_scarf),
    ("Face Scarf", piece(FACE_SCARF, -4, 1)),
    ("Domino Mask", piece(DOMINO, -5, -2)),
    ("Kiln Mask", piece(KILN, -2, -3, line=True)),
    ("Mender's Face Veil", piece(VEIL, -1, 1, sway=4)),
    ("War Paint", piece(["...c", "...d", "", "", "555.55", "44"], 0, -2)),
    ("Head Bandage", piece(BANDAGE, -5, -3)),
    ("Half-Moon Spectacles", piece(HALF_MOON, -5, 0, TRIM)),
    ("Shade Visor", piece(VISOR, -5, -1, SECONDARY)),
    ("Leaf Mask", piece(LEAF_MASK, -3, -3)),
    ("Geode Face-Gems", piece(GEMS, -1, -3, TRIM)),
    ("Soot Smudges", piece(SOOT, 0, -2)),
    ("Filter Mask", piece(FILTER, -4, 0)),
    ("Glowing Goggles", goggles(True)),
]
