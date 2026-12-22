"""World-art kit of the Slackwater (tiles, props, backdrop); a copy of the redraw's drawing kit with
the same helper names, so a shared kit can replace this file later. First part: sprites; second
part: the 640-periodic parallax canvas.

Helpers: hue-shifted ramps, one light, form shading, clean clusters.

Everything is deterministic and hard-edged. A shape is a boolean mask (`raster.py`), its *form*
is a brightness field computed from the inflated silhouette, and the field is cut into 3-5 flat
tones of a hue-shifted ramp. Tone clusters smaller than two pixels are merged away, then the
hand-placed details go on top.
"""
from __future__ import annotations

import math

import numpy as np
from PIL import Image, ImageDraw

import raster as R
from palette import hx

# --- palette ---------------------------------------------------------------------------------
# Ramps run dark -> light. Shadows lean to indigo / violet, lights lean to lantern yellow, so
# every material shares the same darkest family and the same warm light.
INK = hx("150f22")
INK2 = hx("241a35")


def ramp(*cols):
    return [hx(c) for c in cols]


STONE = ramp("231c36", "3a3250", "564c6c", "7a7088", "a59c9f", "d6cdb8")
SLATE = ramp("1b1830", "2b2a48", "3f4362", "5c6680", "8792a0", "bdc6c0")
MOSS = ramp("142a30", "1f4a3a", "3a6e3c", "659a3c", "a3c84a", "dcea7e")
EARTH = ramp("1f1626", "35222f", "523439", "774c42", "a2714f", "cda068")
LEATHER = ramp("26162a", "44242f", "6e3b34", "9c5e3c", "c98d50", "ecc37c")
HIDE = ramp("251830", "432a3e", "6b4148", "97604f", "c08c62", "e2bd86")
WOOD = LEATHER
FLESH = ramp("2a1d42", "4a3363", "755085", "a37b9f", "cfaeb4", "f0dccb")   # grub / fungus lilac
BONE = ramp("3a2c44", "6d5a68", "a48f86", "d3c3a2", "f1e8c8", "fffbea")
STEEL = ramp("201f38", "3b4160", "62708c", "93a5b2", "cbd9d6", "ffffff")
GOLD = ramp("3a1c2c", "74402c", "b3712c", "e3a83c", "f9d96c", "fff6bc")
EMBER = ramp("4a1830", "8c2c34", "cf4e30", "f28a34", "fcc658", "fff3b4")   # lantern fire
CRIMSON = ramp("2e1230", "5e1c3a", "98303e", "cc5444", "ea8a5c", "f9c48c")
TEAL = ramp("101f38", "173f56", "1f6e78", "36a79c", "7fdcb8", "dcfbdc")    # crystal, magic
NAVY = ramp("171433", "232453", "2f4280", "4470ac", "6fa6cc", "b4dcdc")
VIOLET = ramp("1e1238", "3a2060", "623a90", "8f62b8", "c096d4", "ecccec")
GREY = [(40, 36, 44, 255), (96, 90, 104, 255), (142, 137, 148, 255), (190, 187, 192, 255),
        (230, 228, 228, 255), (255, 255, 255, 255)]      # multiply-tinted paper-doll parts

LIGHT = np.array([0.34, -0.80, 0.50])                    # from above, a little from the front
LIGHT = LIGHT / np.linalg.norm(LIGHT)


# --- geometry --------------------------------------------------------------------------------
def spline(pts, closed=True, steps=8):
    """Catmull-Rom through the points: organic outlines from a few hand-placed points."""
    n = len(pts)
    out = []
    for i in range(n if closed else n - 1):
        if closed:
            p0, p1, p2, p3 = (pts[(i + k) % n] for k in (-1, 0, 1, 2))
        else:
            p0, p1, p2, p3 = pts[max(i - 1, 0)], pts[i], pts[i + 1], pts[min(i + 2, n - 1)]
        for s in range(steps):
            t = s / steps
            out.append(tuple(0.5 * (2 * p1[a] + (p2[a] - p0[a]) * t
                                    + (2 * p0[a] - 5 * p1[a] + 4 * p2[a] - p3[a]) * t * t
                                    + (3 * p1[a] - p0[a] - 3 * p2[a] + p3[a]) * t ** 3) for a in (0, 1)))
    if not closed:
        out.append(tuple(pts[-1]))
    return out


def xform(pts, origin=(0, 0), deg=0.0, sx=1.0, sy=1.0, pivot=(0, 0)):
    """Scale, rotate (+ = clockwise on screen) about `pivot`, then move the pivot to `origin`."""
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    out = []
    for x, y in pts:
        x, y = (x - pivot[0]) * sx, (y - pivot[1]) * sy
        out.append((origin[0] + x * c - y * s, origin[1] + x * s + y * c))
    return out


def _blur(a, n):
    for _ in range(n):
        p = np.pad(a, 1, mode="edge")
        a = (p[:-2, 1:-1] + p[2:, 1:-1] + p[1:-1, :-2] + p[1:-1, 2:] + 2 * p[1:-1, 1:-1]) / 6.0
    return a


def depth_in(mask):
    """Euclidean distance of every mask pixel to the outside (0 outside)."""
    pad = np.pad(mask, 1)
    rim = R.dilate(pad) & ~pad
    ry, rx = np.nonzero(rim)
    ys, xs = np.nonzero(pad)
    d = np.zeros(pad.shape)
    if len(ys):
        best = np.full(len(ys), 1e9)
        for k in range(0, len(ry), 256):
            dd = (ys[:, None] - ry[None, k:k + 256]) ** 2 + (xs[:, None] - rx[None, k:k + 256]) ** 2
            best = np.minimum(best, dd.min(axis=1))
        d[ys, xs] = np.sqrt(best)
    return d[1:-1, 1:-1]


def form(mask, roundness=1.0, radius=None, light=LIGHT, smooth=2):
    """Brightness 0..1 of a mask read as an inflated solid. `radius` caps how far the surface
    curves inwards from the edge (small = flat slab with soft edges, None = full pillow)."""
    d = depth_in(mask)
    m = d.max() if mask.any() else 1.0
    r = min(radius or m, m) + 0.5
    t = np.clip(d / r, 0, 1)
    h = np.sqrt(np.clip(1 - (1 - t) ** 2, 0, 1)) * r * roundness
    h = _blur(h, smooth)
    gy, gx = np.gradient(h)
    n = np.sqrt(gx * gx + gy * gy + 1.0)
    v = (-gx * light[0] - gy * light[1] + light[2]) / n
    return np.where(mask, np.clip(v, 0, 1), 0.0)


def merge_specks(idx, mask, least=2, rounds=3):
    """Tone clusters (4-connected) smaller than `least` take the tone of their neighbours."""
    idx = idx.copy()
    h, w = idx.shape
    for _ in range(rounds):
        seen = np.zeros_like(mask)
        changed = False
        for y0, x0 in zip(*np.nonzero(mask)):
            if seen[y0, x0]:
                continue
            v, stack, cells, near = idx[y0, x0], [(y0, x0)], [], []
            seen[y0, x0] = True
            while stack:
                y, x = stack.pop()
                cells.append((y, x))
                for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
                    if 0 <= ny < h and 0 <= nx < w and mask[ny, nx]:
                        if idx[ny, nx] == v:
                            if not seen[ny, nx]:
                                seen[ny, nx] = True
                                stack.append((ny, nx))
                        else:
                            near.append(int(idx[ny, nx]))
            if len(cells) < least and near:
                new = max(sorted(set(near)), key=near.count)
                for y, x in cells:
                    idx[y, x] = new
                changed = True
        if not changed:
            break
    return idx


# --- canvas ----------------------------------------------------------------------------------
class Spr:
    """An RGBA sprite canvas. `rgba` is a plain (h, w, 4) uint8 array."""

    def __init__(self, w, h=None):
        self.w, self.h = w, h or w
        self.rgba = np.zeros((self.h, self.w, 4), dtype=np.uint8)

    # masks
    def blob(self, pts, closed=True):
        return R.polygon(self.w, self.h, spline(pts, closed))

    def poly(self, pts):
        return R.polygon(self.w, self.h, pts)

    def ell(self, cx, cy, rx, ry, deg=0.0):
        return R.ellipse(self.w, self.h, cx, cy, rx, ry, math.radians(deg))

    def limb(self, pts, r0, r1=None):
        """Tapered tube along a polyline."""
        r1 = r0 if r1 is None else r1
        n = len(pts) - 1
        m = R.empty(self.w, self.h)
        for i in range(n):
            m |= R.tapered(self.w, self.h, pts[i], pts[i + 1], r0 + (r1 - r0) * i / n,
                           r0 + (r1 - r0) * (i + 1) / n)
        return m

    def line(self, *pts):
        m = R.empty(self.w, self.h)
        for a, b in zip(pts, pts[1:]):
            m |= R.line(self.w, self.h, a, b)
        return m

    def rect(self, x0, y0, x1, y1):
        return R.rect(self.w, self.h, x0, y0, x1, y1)

    def px(self, *pts):
        m = R.empty(self.w, self.h)
        for x, y in pts:
            x, y = int(math.floor(x)), int(math.floor(y))
            if 0 <= x < self.w and 0 <= y < self.h:
                m[y, x] = True
        return m

    @property
    def alpha(self):
        return self.rgba[..., 3] > 0

    # paint
    def put(self, mask, col):
        self.rgba[mask] = col

    def solid(self, mask, ramp_, tones=(1, 2, 3, 4), cuts=None, light=None, roundness=1.0,
              radius=None, outline=INK, least=2, bias=0.0, smooth=2):
        """Fill `mask` with form shading and give it an outline ring.

        tones: ramp indices from shadow to light. cuts: brightness limits between them (one
        fewer than tones). bias shifts the whole part (negative = further back, in shadow).
        light: a ready brightness field to use instead of the inflated silhouette."""
        if not mask.any():
            return
        if outline is not None:
            self.put(R.dilate(mask) & ~mask, outline)
        v = form(mask, roundness, radius, smooth=smooth) if light is None else light
        v = np.clip(v + bias, 0, 1)
        if cuts is None:
            cuts = {2: (0.45,), 3: (0.32, 0.74), 4: (0.22, 0.52, 0.86), 5: (0.16, 0.38, 0.66, 0.90)}[len(tones)]
        idx = np.digitize(v, cuts)
        idx = merge_specks(idx, mask, least)
        for k, t in enumerate(tones):
            m = mask & (idx == k)
            if m.any():
                self.put(m, ramp_[t])

    def stamp(self, art, x, y, key, clip=None):
        """Hand-placed pixels: rows of characters, `key` maps a character to a colour ('.' and
        ' ' are transparent). (x, y) is the top-left pixel."""
        for j, row in enumerate(art):
            for i, ch in enumerate(row):
                if ch in ". ":
                    continue
                xx, yy = int(x) + i, int(y) + j
                if 0 <= xx < self.w and 0 <= yy < self.h and (clip is None or clip[yy, xx]):
                    self.rgba[yy, xx] = key[ch]

    def outline(self, col=INK, diag=False):
        """One ring around everything drawn so far."""
        a = self.alpha
        self.put(R.dilate(a, diag=diag) & ~a, col)

    def selout(self, lit, dark=INK):
        """Softens the lit side of the outer outline: outline pixels whose top neighbour is
        empty and whose lower neighbour is not outline take the colour `lit`."""
        a = self.alpha
        ol = a & np.all(self.rgba[..., :3] == np.array(dark[:3]), axis=-1)
        up = ~R.shift(a, 0, 1)
        self.put(ol & up & ~R.shift(ol, 0, -1), lit)

    def over(self, other, dx=0, dy=0):
        """Paste another sprite (same or smaller canvas), hard alpha."""
        src = other.rgba if isinstance(other, Spr) else other
        for y, x in zip(*np.nonzero(src[..., 3])):
            if 0 <= y + dy < self.h and 0 <= x + dx < self.w:
                self.rgba[y + dy, x + dx] = src[y, x]

    def copy(self):
        s = Spr(self.w, self.h)
        s.rgba = self.rgba.copy()
        return s

    def image(self):
        return Image.fromarray(self.rgba, "RGBA")


# --- checks ----------------------------------------------------------------------------------
def strays(rgba):
    """Pixels with no 8-neighbour of the same colour and no same-colour run: the sprite's noise.
    Deliberate glints count too, so read it as a level, not as an error list."""
    a = rgba[..., 3] > 0
    v = rgba.astype(np.int64)
    v = (v[..., 0] << 24) | (v[..., 1] << 16) | (v[..., 2] << 8) | v[..., 3]
    p = np.pad(v, 1, constant_values=-1)
    same = np.zeros(a.shape, bool)
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            if dx or dy:
                same |= p[1 + dy:p.shape[0] - 1 + dy, 1 + dx:p.shape[1] - 1 + dx] == v
    return int((a & ~same).sum())


def colours(rgba):
    return len({tuple(c) for c in rgba[rgba[..., 3] > 0]})


def pack(rows, cell, cols):
    """rows: list of lists of Spr / arrays -> one sheet array."""
    cw, ch = cell
    sheet = np.zeros((len(rows) * ch, cols * cw, 4), dtype=np.uint8)
    for r, frames in enumerate(rows):
        for c, f in enumerate(frames):
            sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = f.rgba if isinstance(f, Spr) else f
    return sheet


# ===============================================================================================
# Parallax: everything wraps modulo 640. Polygons are drawn on a canvas three periods wide and
# folded; structures use local coordinates (u = distance from the axis, h = height above base).
# ===============================================================================================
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
        pts = spline(pts, closed=False, steps=10)
    return np.round(interp(pts, np.arange(W))).astype(int)


def fold(img):
    a = np.asarray(img)
    return a[:, :W] | a[:, W:2 * W] | a[:, 2 * W:]


def poly(pts):
    img = Image.new("1", (3 * W, H))
    ImageDraw.Draw(img).polygon([(round(x) + W, round(y)) for x, y in pts], fill=1, outline=1)
    return fold(img)


def blob(pts):
    return poly(spline(pts))


def path(pts, w0=1, w1=None, smooth=True):
    """A stroke whose width runs from w0 to w1 along the points (roots, vines, cables)."""
    w1 = w0 if w1 is None else w1
    p = spline(pts, closed=False, steps=12) if smooth else pts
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
