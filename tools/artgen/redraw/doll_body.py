"""The doll's body (dyed by the skin tone). It defines the silhouette every garment fits on."""
from __future__ import annotations

from redraw import doll_kit as D
from redraw.doll_kit import Art, SECONDARY, edge

HEAD = Art("""
..3444444..
.344444444.
33444455555
33444555555
34445555555
33344555555
34344555555
.3344555554
..34445554.
....33444..
""", 5, 4)


def draw_body(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        m = D.leg_mask(sk, front)
        cv.part(m, slot, 4 if front else 3, [(edge(m, -1, 0), 3 if front else 2)], soft=1)
        if not front:
            m = D.arm_mask(sk, False)
            cv.part(m, 1, 3, [(edge(m, 0, 1), 2)], soft=1)
    F = D.torso_frame(sk)
    neck = D.cap(sk.neck, F.p(0, -9.0), 1.5)
    m = D.torso_mask(sk) | neck
    cv.part(m, 3, 4, [(edge(m, -1, 0), 3), (F.poly([(0.6, -6.8), (3.8, -6.8), (3.4, -4.2), (0.8, -4.0)]), 5),
                      (F.line((0.6, -2.2), (0.8, -1.2)), 3)])
    D.draw(cv, HEAD, D.head_frame(sk), 4, inner=m)
    m = D.arm_mask(sk, True)
    hd = D.hand(sk.hand_f)
    cv.part(m, 5, 4, [(edge(m, 0, -1), 5), (hd, 5), (edge(m, 0, 1), 3)])


BODY = [("Base", draw_body)]
