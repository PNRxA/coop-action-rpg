"""Drawing helpers of the parallax layers: a 640-periodic canvas and building frames.

Everything wraps modulo 640: polygons are drawn on a canvas three periods wide and folded,
buildings are written in local coordinates (u = distance from the axis, h = height above the
base) that already wrap."""
from __future__ import annotations

import kit as K  # noqa: F401  (sets the import path of raster / palette)
import numpy as np
from PIL import Image, ImageDraw

W, H = 640, 360
Y, X = np.mgrid[0:H, 0:W]


def interp(points, x):
    """Piecewise linear curve through hand-placed (x, value) points."""
    xs, vs = zip(*points)
    return np.interp(x, xs, vs)


def contour(points, smooth=True):
    """640-periodic curve y(x) for every column from (x, y) points inside one period."""
    pts = sorted(points)
    pts = [(x - W, y) for x, y in pts[-2:]] + pts + [(x + W, y) for x, y in pts[:2]]
    if smooth:
        pts = K.spline(pts, closed=False, steps=10)
    return np.round(interp(pts, np.arange(W))).astype(int)


def fold(img):
    a = np.asarray(img)
    return a[:, :W] | a[:, W:2 * W] | a[:, 2 * W:]


def poly(pts):
    img = Image.new("1", (3 * W, H))
    ImageDraw.Draw(img).polygon([(round(x) + W, round(y)) for x, y in pts], fill=1, outline=1)
    return fold(img)


def blob(pts):
    return poly(K.spline(pts))


def path(pts, w0=1, w1=None, smooth=True):
    """A stroke whose width runs from w0 to w1 along the points (roots, vines, cables)."""
    w1 = w0 if w1 is None else w1
    p = K.spline(pts, closed=False, steps=12) if smooth else pts
    img = Image.new("1", (3 * W, H))
    d = ImageDraw.Draw(img)
    n = len(p) - 1
    for i in range(n):
        w = max(1, int(round(w0 + (w1 - w0) * i / n)))
        a, b = p[i], p[i + 1]
        if w == 1:
            d.line([(round(a[0]) + W, round(a[1])), (round(b[0]) + W, round(b[1]))], fill=1)
        else:
            k = max(1, int(max(abs(b[0] - a[0]), abs(b[1] - a[1]))))
            for s in range(k + 1):
                x, y = round(a[0] + (b[0] - a[0]) * s / k) + W, round(a[1] + (b[1] - a[1]) * s / k)
                d.rectangle([x - (w - 1) // 2, y - (w - 1) // 2, x + w // 2, y + w // 2], fill=1)
    return fold(img)


def up(m, n=1):
    """m moved up n pixels."""
    o = np.zeros_like(m)
    o[:-n] = m[n:]
    return o


def down(m, n=1):
    o = np.zeros_like(m)
    o[n:] = m[:-n]
    return o


def side(m, n):
    return np.roll(m, n, axis=1)


class Canvas:
    def __init__(self):
        self.a = np.zeros((H, W, 4), np.uint8)

    def put(self, m, c):
        self.a[m] = c

    def swap(self, m, table):
        """Recolours exact colours inside a mask: haze, glow and moonlight without new shapes."""
        src = self.a.copy()
        for a, b in table:
            self.a[m & (src == np.array(a, np.uint8)).all(-1)] = b

    def stamp(self, art, x, y, key):
        for j, row in enumerate(art):
            for i, ch in enumerate(row):
                if ch != "." and 0 <= y + j < H:
                    self.a[y + j, (x + i) % W] = key[ch]


class Frame:
    """Local coordinates of one structure. lean: sideways shift per pixel of height."""

    def __init__(self, cx, base, lean=0.0):
        self.cx, self.base = cx, base
        self.h = base - Y
        off = np.round(lean * np.maximum(self.h, 0)).astype(int)
        self.u = (X - cx - off + W // 2) % W - W // 2

    def box(self, u0, u1, h0, h1):
        return (self.u >= u0) & (self.u <= u1) & (self.h >= h0) & (self.h <= h1)

    def arch(self, u, h, r, rise, height):
        """Round or pointed opening: half width r, straight sides `height` tall from h."""
        s = np.abs(self.u - u) / (r + 0.5)
        top = h + height + rise * np.sqrt(np.clip(1 - s * s, 0, 1))
        return (np.abs(self.u - u) <= r) & (self.h >= h) & (self.h <= top)
