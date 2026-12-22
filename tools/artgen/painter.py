"""Full-colour painter with segment shading: the base of the Slackwater foes and props (redraw/tide_*.py)."""
from __future__ import annotations

import numpy as np

import raster as R
from palette import INK


class Painter:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.rgba = np.zeros((h, w, 4), dtype=np.uint8)

    # shape constructors bound to this size
    def ell(self, cx, cy, rx, ry, rot=0.0):
        return R.ellipse(self.w, self.h, cx, cy, rx, ry, rot)

    def cap(self, a, b, r):
        return R.capsule(self.w, self.h, a, b, r)

    def taper(self, a, b, r0, r1):
        return R.tapered(self.w, self.h, a, b, r0, r1)

    def poly(self, pts):
        return R.polygon(self.w, self.h, pts)

    def rect(self, x0, y0, x1, y1):
        return R.rect(self.w, self.h, x0, y0, x1, y1)

    def line(self, a, b):
        return R.line(self.w, self.h, a, b)

    def px(self, x, y):
        m = R.empty(self.w, self.h)
        if 0 <= int(x) < self.w and 0 <= int(y) < self.h:
            m[int(y), int(x)] = True
        return m

    def put(self, mask, color):
        self.rgba[mask] = color

    def seg(self, mask, ramp, top=1, bottom=1, back=1, front=0, outline=True,
            details=(), outline_color=INK, diag=False, back_dir=-1):
        """ramp: dict 2..6 -> colour (same indices as GREY)."""
        if not mask.any():
            return
        if outline:
            ring = R.dilate(mask, diag=diag) & ~mask
            self.put(ring, outline_color)
        idx = R.shade_index(mask, top=top, bottom=bottom, back=back, front=front, back_dir=back_dir)
        for dm, di in details:
            idx[dm & mask] = di
        for k in range(2, 7):
            m = mask & (idx == k)
            if m.any():
                self.put(m, ramp[k])

    def flash(self, color=(255, 255, 255, 255), keep_outline=True):
        """Hit-flash copy: all non-outline pixels become color."""
        a = self.rgba[..., 3] > 0
        if keep_outline:
            ol = np.all(self.rgba[..., :3] == np.array(INK[:3]), axis=-1)
            a &= ~ol
        self.rgba[a] = color

    def img(self):
        return self.rgba.copy()


def ramp(dark, shadow, mid, light, hi=None):
    return {2: dark, 3: shadow, 4: mid, 5: light, 6: hi or light}
