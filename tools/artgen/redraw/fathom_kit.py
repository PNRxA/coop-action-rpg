"""Old Fathom: what all its pieces share (docs/OLD_FATHOM.md). The skin and its painter; no finished art in here.

It is a living body fifteen players high, so it isn't built from outlines like the small foes but *modelled*: a part is a
few balls and tubes with a height towards the viewer (`Sculpt.part`), melted into each other, creased (`groove`), and
the whole is lit once: the slope towards the lamp, the shadow one part throws on the next, the dark in the folds. The
brightness is cut into flat tones and small clusters are merged away, so it ends as the same hard pixel art as the rest.

- SKIN   worn slate and whale hide: NIGHT's shadows, but bluer and a step lighter in the middle than the dressed stone it
         leans on, so that it stands off both the landing and the plum air. Tone 6 is the silver light on the top edges
- the rest is dusk_kit: EDGE for nails, PLUM for the sleeves' sailcloth, LINE for rope, BLOOD for wax, STAR for light
Axes: x right, y down, z towards the viewer. The light is upper right and in front, for left and right pieces alike.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from redraw.dusk_kit import BLOOD, EDGE, LINE, NIGHT, PEWTER, PLUM, STAR  # noqa: F401  (the pieces take them from here)

INK = K.INK
SKIN = K.ramp("0f0d24", "1b1c42", "2b3162", "424e84", "6272a6", "8f9cc6", "c6cbe2")
SIX = (0, 1, 2, 3, 4, 5)     # tones for a part in one of dusk_kit's ramps (they have no seventh)
L = np.array([0.46, -0.72, 0.52])
L = L / round(math.sqrt(float((L * L).sum())), 12)
CUTS = (0.10, 0.31, 0.58, 0.84, 0.985)


def _exp(a):
    """np.exp rounded: the same on every processor."""
    return np.round(np.exp(a), 9)


def blur(a, n):
    """Box-ish blur of radius n, edge clamped, twice."""
    for _ in range(2):
        for ax in (0, 1):
            p = np.pad(a, [(n + 1, n) if i == ax else (0, 0) for i in (0, 1)], mode="edge")
            c = np.cumsum(p, axis=ax)
            m = 2 * n + 1
            a = (c[m:] - c[:-m]) / m if ax == 0 else (c[:, m:] - c[:, :-m]) / m
    return a


def majority(idx, mask, rounds=1):
    """Every pixel takes the commonest tone of its 3x3: rounds off the steps of the tone borders."""
    for _ in range(rounds):
        n = int(idx.max()) + 1
        votes = np.zeros((n, *idx.shape), int)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                m = R.shift(mask, dx, dy)
                s = np.roll(np.roll(idx, dy, 0), dx, 1)
                for k in range(n):
                    votes[k] += m & (s == k)
        votes[idx, np.arange(idx.shape[0])[:, None], np.arange(idx.shape[1])] += 1        # ties stay as they are
        idx = np.where(mask, votes.argmax(0), idx)
    return idx


def flat(v, mask, cuts, least=7, rounds=2):
    """Brightness -> tone index, without specks."""
    idx = np.digitize(np.round(v, 6), cuts)
    idx = majority(idx, mask, rounds)
    ys, xs = np.nonzero(mask)
    if not len(ys):
        return idx
    b = (slice(ys.min(), ys.max() + 1), slice(xs.min(), xs.max() + 1))
    idx[b] = K.merge_specks(idx[b], mask[b], least)
    return idx


def _seg(X, Y, a, b):
    vx, vy = b[0] - a[0], b[1] - a[1]
    ll = max(vx * vx + vy * vy, 1e-9)
    t = np.clip(((X - a[0]) * vx + (Y - a[1]) * vy) / ll, 0, 1)
    return t, np.hypot(X - a[0] - t * vx, Y - a[1] - t * vy)


def _window(w, h, pts, pad):
    """The part of a canvas within `pad` px of the points, as slices."""
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    x0, y0 = max(0, math.floor(min(xs) - pad)), max(0, math.floor(min(ys) - pad))
    return slice(y0, max(y0, min(h, math.ceil(max(ys) + pad) + 1))), slice(x0, max(x0, min(w, math.ceil(max(xs) + pad) + 1)))


def dist(w, h, pts, pad=1e6):
    """Distance of every pixel to a polyline (far off: 1e9)."""
    X, Y = R.grid(w, h)
    at = _window(w, h, pts, pad)
    d = np.full((h, w), 1e9)
    X, Y, near = X[at], Y[at], d[at]
    for a, b in zip(pts, pts[1:]):
        near = np.minimum(near, _seg(X, Y, a, b)[1])
    d[at] = near
    return d


class Sculpt:
    """A relief of parts. `part` adds one (its own seam), `groove` / `swell` mould all or one of them, `render` lights it."""

    def __init__(self, w, h):
        self.w, self.h = w, h
        self.X, self.Y = R.grid(w, h)
        self.parts = []          # dicts: z, mask, ramp, bias, tag, seam

    def ball(self, x, y, z, rx, ry, rz, deg=0.0):
        a = math.radians(-deg)
        c, s = K.cos(a), K.sin(a)
        dx, dy = self.X - x, self.Y - y
        u, v = (dx * c - dy * s) / rx, (dx * s + dy * c) / ry
        q = 1 - u * u - v * v
        return np.where(q > 0, z + rz * np.sqrt(np.clip(q, 0, 1)), -1e6)

    def tube(self, pts, flatten=1.0):
        """pts: (x, y, z, r) along the middle line."""
        out = np.full((self.h, self.w), -1e6)
        for a, b in zip(pts, pts[1:]):
            t, d = _seg(self.X, self.Y, a, b)
            r = a[3] + (b[3] - a[3]) * t
            z = a[2] + (b[2] - a[2]) * t
            q = r * r - d * d
            out = np.maximum(out, np.where(q > 0, z + flatten * np.sqrt(np.clip(q, 0, None)), -1e6))
        return out

    def part(self, prims, ramp=SKIN, melt=6.0, bias=0.0, tag="", clip=None, seam=True, cuts=CUTS, tones=None, extra=None, mask=None):
        z = prims[0].copy()
        for p in prims[1:]:
            both = (z > -1e5) & (p > -1e5)
            d = np.clip(0.5 + 0.5 * (p - z) / melt, 0, 1)
            z = np.where(both, z + (p - z) * d + melt * d * (1 - d) * 0.5, np.maximum(z, p))
        m = z > -1e5
        if mask is not None:
            z = np.where(mask & ~m, z[m].min(), z)
            m = mask
        if clip is not None:
            m = m & clip
        self.parts.append(dict(z=np.where(m, z, -1e6), mask=m, ramp=ramp, bias=bias, tag=tag, seam=seam, cuts=cuts, tones=tones, extra=extra))
        return m

    def _each(self, tags):
        return [p for p in self.parts if tags is None or p["tag"] in tags]

    def groove(self, pts, depth=3.0, width=2.0, tags=None, smooth=True, fade=True):
        """A crease along points; its lips swell a little. Fades towards its ends."""
        if smooth and len(pts) > 2:
            pts = K.spline(pts, closed=False, steps=6)
        d = dist(self.w, self.h, pts, width * 6 + 2)
        g = _exp(-np.minimum(d / width, 30) ** 2) * depth - _exp(-np.minimum((d - width * 2.1) / (width * 1.2), 30) ** 2) * depth * 0.28
        if fade:
            a, b = pts[0], pts[-1]
            ln = max(math.hypot(a[0] - b[0], a[1] - b[1]) * 0.22, 1)
            g = g * np.clip(np.minimum(np.hypot(self.X - a[0], self.Y - a[1]), np.hypot(self.X - b[0], self.Y - b[1])) / ln, 0.15, 1)
        for p in self._each(tags):
            p["z"] = np.where(p["mask"], p["z"] - g, -1e6)

    def ridge(self, pts, height, width, tags=None, power=2.0, ends=0.6):
        """A long bulge along points (x, y[, scale]): flat on top with a high `power`, thinner towards its ends."""
        pts = K.spline(pts, closed=False, steps=6)
        g = np.zeros((self.h, self.w))
        m = len(pts) - 1
        for i, (a, b) in enumerate(zip(pts, pts[1:])):
            t, d = _seg(self.X, self.Y, a, b)
            u = (i + t) / m
            k = ends + (1 - ends) * K.nsin(np.pi * u)
            g = np.maximum(g, _exp(-(d / (width * k)) ** power) * height * k)
        for p in self._each(tags):
            p["z"] = np.where(p["mask"], p["z"] + g, -1e6)

    def swell(self, x, y, rx, ry, h, tags=None, deg=0.0):
        a = math.radians(-deg)
        c, s = K.cos(a), K.sin(a)
        dx, dy = self.X - x, self.Y - y
        u, v = (dx * c - dy * s) / rx, (dx * s + dy * c) / ry
        g = h * _exp(-(u * u + v * v))
        for p in self._each(tags):
            p["z"] = np.where(p["mask"], p["z"] + g, -1e6)

    def render(self, outline=True, shadow=0.20, cavity=0.035, reach=26, rim=True, ground=None, least=7):
        """An artkit.Spr. `self.top` keeps the index of the part seen at every pixel (-1: none), `self.v` the light."""
        w, h = self.w, self.h
        zs = np.stack([p["z"] for p in self.parts])
        top = zs.argmax(0)
        Z = zs.max(0)
        a = Z > -1e5
        base = Z[a].min() - 6 if a.any() else 0
        Zf = np.where(a, Z, base)
        near = blur(Zf, 4)
        far = blur(Zf, 11)
        cav = np.clip(near - Zf, -4, 14) * cavity + np.clip(far - Zf, -6, 20) * cavity * 0.5
        sh = np.zeros((h, w), bool)
        n2 = math.hypot(L[0], L[1])
        for k in range(2, reach):
            dx, dy = L[0] / n2 * k, L[1] / n2 * k
            src = np.full((h, w), -1e6)
            ix, iy = int(round(dx)), int(round(dy))
            src[max(0, -iy):h - max(0, iy), max(0, -ix):w - max(0, ix)] = Zf[max(0, iy):h - max(0, -iy), max(0, ix):w - max(0, -ix)]
            sh |= src > Zf + k * L[2] / n2 * 1.15 + 1.5
        s = K.Spr(w, h)
        full = np.zeros((h, w))
        for i, p in enumerate(self.parts):
            see = a & (top == i)
            if not see.any():
                continue
            m = p["mask"]
            zz = np.where(m, p["z"], 0)                         # let the surface run on past its edge, so the edge has a slope
            fill = m.copy()
            for _ in range(2):
                acc, cnt = np.zeros((h, w)), np.zeros((h, w))
                for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    acc += np.where(R.shift(fill, *d), np.roll(np.roll(zz, d[1], 0), d[0], 1), 0)
                    cnt += R.shift(fill, *d)
                new = ~fill & (cnt > 0)
                zz = np.where(new, acc / np.maximum(cnt, 1) - 2.0, zz)
                fill |= new
            zz = np.where(fill, zz, zz[fill].min())
            zz = K._blur(zz, 2)
            gy, gx = np.gradient(zz)
            v = (-gx * L[0] - gy * L[1] + L[2]) / np.sqrt(gx * gx + gy * gy + 1)
            v = v + p["bias"] - cav - shadow * sh
            if p["extra"] is not None:
                v = v + p["extra"]
            full = np.where(see, v, full)
            tones = p["tones"] or (SIX if len(p["ramp"]) == 6 else tuple(range(1, 7)))
            idx = flat(v, see, p["cuts"], least)
            for k, t in enumerate(tones):
                s.put(see & (idx == k), p["ramp"][t])
        for i, p in enumerate(self.parts):                      # seams: the dark line belongs to the part behind
            see = a & (top == i)
            if p["seam"] is False:
                continue
            ring = R.dilate(see) & a & ~see
            behind = np.zeros_like(a)
            for j, q in enumerate(self.parts):
                behind |= (top == j) & (Zf < np.where(p["mask"], p["z"], -1e6).max()) & (j != i)
            edge_z = blur(np.where(see, Zf, base), 1)
            ring &= behind & (Zf <= edge_z + 3)
            for j, q in enumerate(self.parts):
                s.put(ring & (top == j), q["ramp"][0 if p["seam"] == "deep" else 1])
        if rim:                                                 # the thin light on whatever looks up
            up = a & ~R.shift(a, 0, 1)
            for i, p in enumerate(self.parts):
                r = up & (top == i) & (full > 0.62)
                s.put(r, p["ramp"][min(6, len(p["ramp"]) - 1)])
        if outline:
            s.put(R.dilate(a) & ~a, INK)
        self.top, self.v, self.a, self.z = np.where(a, top, -1), full, a, Zf
        return s


def tidy(s, keep=()):
    """Lone pixels join their neighbours (tide_foes' rule), except the tones in `keep`."""
    from redraw.tide_foes import Q
    q = Q(s.w, s.h)
    q.ink, q.keep = INK, (*STAR[3:], *keep)
    q.rgba = s.rgba
    q.tidy()
    s.rgba = q.rgba
    return s


def crop(s, pad=1):
    """(sprite cut to what is drawn, x, y of the cut)."""
    ys, xs = np.nonzero(s.rgba[..., 3])
    x0, y0, x1, y1 = max(0, xs.min() - pad), max(0, ys.min() - pad), min(s.w, xs.max() + 1 + pad), min(s.h, ys.max() + 1 + pad)
    o = K.Spr(x1 - x0, y1 - y0)
    o.rgba = s.rgba[y0:y1, x0:x1].copy()
    return o, x0, y0


def rope(s, pts, w=3, ramp=LINE, tones=(1, 3, 4), outline=INK, twist=5, phase=0, smooth=True, dark=None):
    """A laid rope w px thick (1 = a plumb line, one tone with a dark side): strands wind round it every `twist` px.
    dark: a mask in which it lies a tone deeper."""
    if smooth and len(pts) > 2:
        pts = K.spline(pts, closed=False, steps=8)
    if w > 1:
        at = _window(s.w, s.h, pts, w / 2 + 2)
        X, Y = (v[at] for v in R.grid(s.w, s.h))
        near, run_at, off = (np.full(X.shape, v) for v in (1e9, 0.0, 0.0))
        run = 0.0
        for a, b in zip(pts, pts[1:]):
            ln = math.hypot(b[0] - a[0], b[1] - a[1])
            if ln < 1e-6:
                continue
            t, d = _seg(X, Y, a, b)
            hit = d < near - 1e-9
            sd = ((X - a[0]) * (b[1] - a[1]) - (Y - a[1]) * (b[0] - a[0])) / ln          # + = right of the way down
            near = np.where(hit, d, near)
            run_at = np.where(hit, run + t * ln, run_at)
            off = np.where(hit, sd, off)
            run += ln
        best, along, side = np.full((s.h, s.w), 1e9), np.zeros((s.h, s.w)), np.zeros((s.h, s.w))
        best[at], along[at], side[at] = near, run_at, off
    if w <= 1:
        m = R.empty(s.w, s.h)
        for a, b in zip(pts, pts[1:]):
            m |= s.line(a, b)
        if outline is not None:
            s.put((R.shift(m, -1, 0) | R.shift(m, 0, 1)) & ~m & (s.rgba[..., 3] == 0), outline)
        s.put(m, ramp[tones[-1]])
        return m
    m = best <= w / 2
    if outline is not None:
        s.put(R.dilate(m) & ~m, outline)
    ph = np.round((along + side * 0.9 + phase) % twist, 6)
    s.put(m, ramp[tones[1]])
    s.put(m & (ph < 1.35), ramp[tones[0]])
    s.put(m & (ph >= 2.0) & (ph < 2.0 + twist * 0.34) & (side > -w * 0.24), ramp[tones[2]])
    if dark is not None:
        low = [max(t - 1, 0) for t in tones]
        for a, b in sorted(zip(tones, low)):
            s.put(m & dark & np.all(s.rgba == np.array(ramp[a], np.uint8), axis=-1), ramp[b])
    return m


def wax(s, cx, cy, r=9.0, star=True, drips=True, crack=0, shine=0, hair=False):
    """The wardens' big seal: a pressed cake of oxblood wax with a plumb bob stamped into it. crack: 1 split across,
    2 a piece of it gone. hair: two fine cracks. shine: 1..3 a light that wanders over its rim (it says: here)."""
    before = s.rgba.copy()
    pts = [K.polar(cx, cy, r * k, a) for a, k in ((0, 1.02), (42, 0.95), (88, 1.08), (130, 0.94), (178, 1.04), (222, 0.96), (268, 1.03), (315, 0.97))]
    m = s.blob(pts)
    if drips:
        m |= s.limb([(cx - r * 0.45, cy + r * 0.6), (cx - r * 0.5, cy + r * 1.45)], r * 0.2, r * 0.24)
        m |= s.limb([(cx + r * 0.4, cy + r * 0.6), (cx + r * 0.42, cy + r * 1.22)], r * 0.17, r * 0.2)
    s.solid(m, BLOOD, tones=(2, 3, 4), outline=INK, radius=max(2, r * 0.3))
    s.put(m & ~R.shift(m, 0, 1) & (R.grid(s.w, s.h)[0] > cx - r * 0.5), BLOOD[5])
    d = s.ell(cx, cy, r * 0.64, r * 0.64)
    s.put(d, BLOOD[2])
    s.put(d & ~R.shift(d, 0, -1) | d & ~R.shift(d, -1, 0) & (R.grid(s.w, s.h)[1] > cy), BLOOD[4])
    if star and r > 5:
        x, y = int(cx), int(cy)
        s.stamp([".s.", ".s.", "sSs", "sSs", ".S.", ".S.", ".s."] if r < 11 else ["..s..", "..s..", ".sSs.", "sSSSs", "sSSSs", ".sSs.", "..S..", "..S..", "..s.."],
                x - (1 if r < 11 else 2), y - (3 if r < 11 else 4), {"s": BLOOD[4], "S": BLOOD[5]})
    X, Y = R.grid(s.w, s.h)
    if shine:
        a = ((X - cx) * 0.8 - (Y - cy) * 0.6) / r
        s.put(m & (abs(a - (-0.9, -0.1, 0.7)[shine - 1]) < 0.17) & ~d, LINE[5])
        s.put(d & (abs(a - (-0.9, -0.1, 0.7)[shine - 1]) < 0.12), BLOOD[5])
    if hair:                                                     # begun, and still whole at a glance
        s.put(s.line((cx + r * 0.1, cy - r * 1.2), (cx + r * 0.34, cy - r * 0.6), (cx + r * 0.2, cy - r * 0.3)) & m, BLOOD[0])
        s.put(s.line((cx - r * 1.1, cy + r * 0.3), (cx - r * 0.6, cy + r * 0.2)) & m, BLOOD[0])
    if crack:
        pts = [(cx - r * 0.2, cy - r * 1.2), (cx + r * 0.12, cy - r * 0.4), (cx - r * 0.22, cy + r * 0.2), (cx + r * 0.2, cy + r * 1.2)]
        k = s.line(*pts) & m
        s.put(R.shift(k, 1, 0) & m, BLOOD[5])
        s.put(k | R.shift(k, -1, 0) & m, BLOOD[0])
    if crack > 1:                                                # the upper right of it has gone
        gone = R.dilate(m) & ((X - cx) * 0.75 - (Y - cy) * 0.66 > r * 0.22 + 1.2 * np.round(np.sin(Y * 1.3), 6)) & (Y < cy + r * 0.5)
        s.rgba[gone] = before[gone]
        s.put(R.dilate(gone) & m & ~gone, BLOOD[0])
        k = s.line((cx - r, cy + r * 0.1), (cx - r * 0.2, cy + r * 0.3)) & m
        s.put(k, BLOOD[0])
    return m
