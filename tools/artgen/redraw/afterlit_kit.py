"""What the afterlit bosses share (docs/REMATCHES.md): a roomier canvas for a rig whose poses are written in the pixels
of its old cell, and changing a module's own names for as long as it draws."""
from __future__ import annotations

import contextlib

import artkit as K
import raster as R


class Roomy(K.Spr):
    """A canvas of w x h in which (0, 0) of the old cell lies at (ox, oy)."""
    size = (160, 160)
    at = (0, 0)

    def __init__(self, *_):
        super().__init__(*self.size)

    def _o(self, pts):
        return [(x + self.at[0], y + self.at[1]) for x, y in pts]

    def blob(self, pts, closed=True):
        return super().blob(self._o(pts), closed)

    def poly(self, pts):
        return super().poly(self._o(pts))

    def ell(self, cx, cy, rx, ry, deg=0.0):
        return super().ell(cx + self.at[0], cy + self.at[1], rx, ry, deg)

    def limb(self, pts, r0, r1=None):
        return super().limb(self._o(pts), r0, r1)

    def line(self, *pts):
        return super().line(*self._o(pts))

    def rect(self, x0, y0, x1, y1):
        return super().rect(x0 + self.at[0], y0 + self.at[1], x1 + self.at[0], y1 + self.at[1])

    def px(self, *pts):
        return super().px(*self._o(pts))

    def stamp(self, art, x, y, key, clip=None):
        return super().stamp(art, x + self.at[0], y + self.at[1], key, clip)

    def tapered(self, p0, p1, r0, r1):
        return R.tapered(self.w, self.h, *self._o((p0, p1)), r0, r1)

    def whole(self):
        """Every pixel but the outer two."""
        return K.Spr.rect(self, 2, 2, self.w - 3, self.h - 3)


def canvas(w, h, ox, oy):
    return type("Canvas", (Roomy,), {"size": (w, h), "at": (ox, oy)})


@contextlib.contextmanager
def instead(module, **new):
    old = {k: getattr(module, k) for k in new}
    for k, v in new.items():
        setattr(module, k, v)
    try:
        yield
    finally:
        for k, v in old.items():
            setattr(module, k, v)
