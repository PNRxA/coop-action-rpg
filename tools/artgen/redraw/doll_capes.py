"""Back pieces."""
from __future__ import annotations

from redraw.doll_cloth import Cloth


def tattered(sk, cv):
    c = Cloth(sk, hem=((0.0, 0.7), (0.20, 1.2), (0.34, -1.0), (0.55, 1.0), (0.70, -0.8), (0.86, 0.6), (1.0, -0.6)))
    m = c.mask | c.F.ell(-1.0, -7.0, 4.3, 2.0)
    cv.part(m, -1, 3, c.folds() + [(c.F.ell(-1.0, -7.4, 4.0, 1.2), 4)])


CAPE = [("Tattered Cloak", tattered)]
