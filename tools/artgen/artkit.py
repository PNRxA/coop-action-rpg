"""The shared drawing kit of the art pass (style rules: docs/ART_STYLE.md).

Everything is deterministic and hard-edged. A shape is a boolean mask (`raster.py`), its *form*
is a brightness field computed from the inflated silhouette, and the field is cut into 3-5 flat
tones of a hue-shifted ramp. Tone clusters smaller than two pixels are merged away, then the
hand-placed details go on top.

The public API, kept small and stable (add, don't change: every sheet depends on it):

- ramps      INK, STONE ... VIOLET (dark -> light, 6 tones), the interface's BOARD / IRON / BRASS,
             `ramp()`, `hx()`
- geometry   `spline`, `xform`, `sin`, `cos`, `polar`, for arrays `nsin`, `ncos`
- canvas     `Spr`: masks (`blob poly ell limb line rect px`), paint (`solid put stamp over`),
             finish (`outline`, `selout`)
- shading    `form` (brightness of an inflated shape), `merge_specks`, `dither` (backdrops only)
- animation  `ease_in`, `ease_out`, `ease`, `wave`, `squash`, `lag`
- sheets     `pack`, `sheet_for`
- checks     `strays`, `colours`

Determinism: shapes use `sin` / `cos` from here (rounded, so a different libm can't move a
pixel), brightness is rounded before it is cut into tones, and "random" detail comes from
`raster.hash01`. `verify.py --reproduce` regenerates everything and compares the bytes.
"""
from __future__ import annotations

import math

import numpy as np
from PIL import Image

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
# The interface (docs/art/UI_STYLE.md): tarred boards bound in brass, lit by a lantern from above.
BOARD = ramp("120c1a", "1b1324", "261b2e", "33253a", "4a3340", "6b4a4a")   # pit, well, face, lit face, raised, raised edge
IRON = ramp("1e1a2c", "332d44", "514a62", "787086", "a69db0", "d8cfd2")     # unlit fittings: disabled, idle, scrollbars
BRASS = GOLD                                                               # lit fittings: frames, chosen, focus
UI_TEXT = {"text": hx("f4e9d2"), "dim": hx("b8aaa4"), "accent": hx("ffcf6b"), "hint": hx("8fe6d2"), "good": hx("9ade6e"),
           "bad": hx("ff806a"), "key": hx("ffe8a0"), "xp": hx("86bcff"), "chat": hx("c3dcf5")}   # = theme.rs COL_*
GREY = [(40, 36, 44, 255), (96, 90, 104, 255), (142, 137, 148, 255), (190, 187, 192, 255),
        (230, 228, 228, 255), (255, 255, 255, 255)]      # multiply-tinted paper-doll parts

LIGHT = np.array([0.34, -0.80, 0.50])                    # from above, a little from the front
LIGHT = LIGHT / round(math.sqrt(float((LIGHT * LIGHT).sum())), 12)


# --- geometry --------------------------------------------------------------------------------
def sin(rad):
    """math.sin rounded to 9 decimals: the same number on every machine."""
    return round(math.sin(rad), 9)


def cos(rad):
    return round(math.cos(rad), 9)


def nsin(rad):
    """`sin` for whole arrays (np.sin differs in the last bits between processors)."""
    return np.round(np.sin(rad), 9)


def ncos(rad):
    return np.round(np.cos(rad), 9)


def polar(cx, cy, r, deg):
    """The point at distance r in direction deg (0 = right, 90 = down)."""
    a = math.radians(deg)
    return cx + r * cos(a), cy + r * sin(a)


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
    c, s = cos(a), sin(a)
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
    return np.where(mask, np.round(np.clip(v, 0, 1), 6), 0.0)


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


BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]])


def dither(field, x0=0, y0=0):
    """Ordered 4x4 threshold of a 0..1 field: True where it wins. Only for wide soft transitions
    of backdrops, fog and light pools; never on sprites, props or tiles (docs/ART_STYLE.md)."""
    h, w = field.shape
    ys, xs = np.mgrid[y0:y0 + h, x0:x0 + w]
    return np.floor(np.round(field, 6) * 16) > BAYER[ys % 4, xs % 4]


# --- animation -------------------------------------------------------------------------------
def ease_in(t):
    """Slow start (a fist gathering speed). All easings map 0..1 to 0..1."""
    return t * t


def ease_out(t):
    """Fast start, soft landing (follow-through, settling)."""
    return 1 - (1 - t) * (1 - t)


def ease(t):
    return t * t * (3 - 2 * t)


def wave(i, n, phase=0.0, amp=1.0):
    """Frame i of a loop of n: a sine that closes. phase in turns; use it to lag cloth and hair."""
    return amp * sin(2 * math.pi * (i / n - phase))


def squash(k):
    """(sx, sy) that keep the area: k > 0 squashes (landing, wind-up), k < 0 stretches (contact)."""
    return 1 + k, 1 / (1 + k)


def lag(values, n=1, loop=True):
    """The same key values n frames later: cloth, moss and antennae follow the body."""
    values = list(values)
    if loop:
        return values[-n:] + values[:-n]
    return [values[0]] * n + values[:-n]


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
        v = np.round(np.clip(v + bias, 0, 1), 6)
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
def framed(fn, sides="lrt"):
    """`fn` of a sheet ({row: frames}) with nothing on the cells' outer `sides` (l, r, t, b): what reached them
    gets its ink line one pixel further in."""
    def edge(a, k):
        return {"l": a[:, k], "r": a[:, -1 - k], "t": a[k], "b": a[-1 - k]}

    def frame(f):
        a = np.array(getattr(f, "rgba", f), np.uint8)
        for side in sides:
            line = edge(a, 0)[side]
            hit = line[:, 3] > 0
            inner = edge(a, 1)[side]
            inner[hit & (inner[:, 3] > 0)] = (*INK[:3], 255)
            line[:] = 0
        return a

    return lambda: {name: [frame(f) for f in frames] for name, frames in fn().items()}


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


def sheet_for(entry, rows):
    """Lays out frames as the manifest entry `entry` says (cell, columns, animations with row /
    frames and `col` for packed sheets). rows: {animation: [frames]}, every animation, with the
    exact frame count. Frames are Spr or (h, w, 4) arrays."""
    cw, ch = entry["cell"]
    cols, anims = entry["columns"], entry["animations"]
    assert set(rows) == set(anims), f"animations {sorted(rows)} != {sorted(anims)}"
    last = max(a["row"] * cols + a.get("col", 0) + a["frames"] - 1 for a in anims.values())
    sheet = np.zeros(((last // cols + 1) * ch, cols * cw, 4), dtype=np.uint8)
    for name, a in anims.items():
        assert len(rows[name]) == a["frames"], f"{name}: {len(rows[name])} frames, not {a['frames']}"
        for i, f in enumerate(rows[name]):
            r, c = divmod(a["row"] * cols + a.get("col", 0) + i, cols)
            f = f.rgba if isinstance(f, Spr) else f
            assert f.shape == (ch, cw, 4), f"{name}/{i}: {f.shape[1]}x{f.shape[0]}, cell {cw}x{ch}"
            sheet[r * ch:(r + 1) * ch, c * cw:(c + 1) * cw] = f
    return sheet
