"""Tiny mask-based raster toolkit used by every asset module.

All shapes are boolean numpy masks sampled at pixel centres, so shapes can be
rotated/translated freely and still produce hard-edged pixel art.
"""
from __future__ import annotations

import math
from functools import lru_cache

import numpy as np
from PIL import Image


@lru_cache(maxsize=32)
def grid(w: int, h: int):
    ys, xs = np.mgrid[0:h, 0:w].astype(np.float64)
    return xs + 0.5, ys + 0.5


def empty(w, h):
    return np.zeros((h, w), dtype=bool)


def ellipse(w, h, cx, cy, rx, ry, rot=0.0):
    X, Y = grid(w, h)
    dx, dy = X - cx, Y - cy
    if rot:
        c, s = math.cos(-rot), math.sin(-rot)
        dx, dy = dx * c - dy * s, dx * s + dy * c
    return (dx / rx) ** 2 + (dy / ry) ** 2 <= 1.0


def capsule(w, h, p0, p1, r):
    X, Y = grid(w, h)
    ax, ay = p0
    bx, by = p1
    vx, vy = bx - ax, by - ay
    ll = vx * vx + vy * vy
    if ll < 1e-9:
        return (X - ax) ** 2 + (Y - ay) ** 2 <= r * r
    t = np.clip(((X - ax) * vx + (Y - ay) * vy) / ll, 0, 1)
    px, py = ax + t * vx, ay + t * vy
    return (X - px) ** 2 + (Y - py) ** 2 <= r * r


def tapered(w, h, p0, p1, r0, r1):
    """Capsule whose radius interpolates from r0 to r1."""
    X, Y = grid(w, h)
    ax, ay = p0
    bx, by = p1
    vx, vy = bx - ax, by - ay
    ll = max(vx * vx + vy * vy, 1e-9)
    t = np.clip(((X - ax) * vx + (Y - ay) * vy) / ll, 0, 1)
    px, py = ax + t * vx, ay + t * vy
    r = r0 + (r1 - r0) * t
    return (X - px) ** 2 + (Y - py) ** 2 <= r * r


def polygon(w, h, pts):
    X, Y = grid(w, h)
    inside = np.zeros(X.shape, dtype=bool)
    n = len(pts)
    j = n - 1
    for i in range(n):
        xi, yi = pts[i]
        xj, yj = pts[j]
        cond = (yi > Y) != (yj > Y)
        with np.errstate(divide="ignore", invalid="ignore"):
            xint = (xj - xi) * (Y - yi) / ((yj - yi) if yj != yi else 1e-9) + xi
        inside ^= cond & (X < xint)
        j = i
    return inside


def rect(w, h, x0, y0, x1, y1):
    """Inclusive integer pixel rect."""
    m = empty(w, h)
    x0, x1 = max(0, int(x0)), min(w - 1, int(x1))
    y0, y1 = max(0, int(y0)), min(h - 1, int(y1))
    if x1 >= x0 and y1 >= y0:
        m[y0:y1 + 1, x0:x1 + 1] = True
    return m


def line(w, h, p0, p1):
    """1px Bresenham line mask between integer points."""
    m = empty(w, h)
    x0, y0 = int(round(p0[0])), int(round(p0[1]))
    x1, y1 = int(round(p1[0])), int(round(p1[1]))
    dx, dy = abs(x1 - x0), -abs(y1 - y0)
    sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
    err = dx + dy
    while True:
        if 0 <= x0 < w and 0 <= y0 < h:
            m[y0, x0] = True
        if x0 == x1 and y0 == y1:
            break
        e2 = 2 * err
        if e2 >= dy:
            err += dy
            x0 += sx
        if e2 <= dx:
            err += dx
            y0 += sy
    return m


def shift(m, dx, dy):
    """Shift mask content by (dx, dy), filling with False."""
    out = np.zeros_like(m)
    h, w = m.shape
    xs0, xs1 = max(0, -dx), min(w, w - dx)
    ys0, ys1 = max(0, -dy), min(h, h - dy)
    if xs1 > xs0 and ys1 > ys0:
        out[ys0 + dy:ys1 + dy, xs0 + dx:xs1 + dx] = m[ys0:ys1, xs0:xs1]
    return out


def dilate(m, diag=False):
    out = m | shift(m, 1, 0) | shift(m, -1, 0) | shift(m, 0, 1) | shift(m, 0, -1)
    if diag:
        out |= shift(m, 1, 1) | shift(m, -1, 1) | shift(m, 1, -1) | shift(m, -1, -1)
    return out


def erode(m):
    return m & shift(m, 1, 0) & shift(m, -1, 0) & shift(m, 0, 1) & shift(m, 0, -1)


def clean(m):
    """Remove isolated single pixels and fill single-pixel holes (pixel-art tidy)."""
    n = (shift(m, 1, 0).astype(int) + shift(m, -1, 0) + shift(m, 0, 1) + shift(m, 0, -1))
    m = m & (n > 0)
    n = (shift(m, 1, 0).astype(int) + shift(m, -1, 0) + shift(m, 0, 1) + shift(m, 0, -1))
    m = m | (n >= 4)
    return m


def shade_index(m, top=1, bottom=1, back=1, front=0, back_dir=-1):
    """Return int array of ramp indices for mask m.

    ramp: 2 dark, 3 shadow, 4 mid, 5 light. Light comes from above/front.
    back_dir=-1 means the 'back' of the character is towards -x.
    """
    idx = np.zeros(m.shape, dtype=np.int16)
    idx[m] = 4
    for k in range(1, back + 1):
        edge = m & ~shift(m, -back_dir * k, 0)
        idx[edge] = 3
    for k in range(1, top + 1):
        edge = m & ~shift(m, 0, k)
        idx[edge & (idx == 4)] = 5
    for k in range(1, bottom + 1):
        edge = m & ~shift(m, 0, -k)
        idx[edge] = 3 if k > 1 or bottom == 1 else 2
    if front:
        edge = m & ~shift(m, back_dir, 0) & (idx == 4)
        idx[edge] = 5
    return idx


def to_image(rgba: np.ndarray) -> Image.Image:
    return Image.fromarray(rgba.astype(np.uint8), "RGBA")


def rot(v, deg):
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    return (v[0] * c - v[1] * s, v[0] * s + v[1] * c)


def angdir(deg):
    """Direction for our pose-angle convention: 0=down, 90=forward(+x), 180=up."""
    a = math.radians(deg)
    return (math.sin(a), math.cos(a))


def add(a, b, k=1.0):
    return (a[0] + b[0] * k, a[1] + b[1] * k)


def hash01(*args) -> float:
    """Deterministic pseudo-random in [0,1) from integer args."""
    h = 2166136261
    for a in args:
        h ^= (int(a) & 0xFFFFFFFF)
        h = (h * 16777619) & 0xFFFFFFFF
        h ^= h >> 13
        h = (h * 1274126177) & 0xFFFFFFFF
    return (h & 0xFFFFFF) / float(0x1000000)
