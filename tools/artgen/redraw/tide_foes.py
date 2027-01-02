"""Slackwater enemies (act 5): Wicklure (lantern mimic), Ballastback (rolling crab), Knelljelly
(bell jelly), Inkcuttle (ink spitter), Drowned Oarsman and the elite Ferrymaster (oar duelists),
Brinechoir (singing shells that mend their allies) and the Falselight boss (a hermit leviathan
wearing a drowned lighthouse), plus their projectile / effect sheets.

Conventions: facing right, feet on the bottom row for ground
kinds. Cells may be non-square here. The Slackwater look: salt-cream shell, verdigris brass and
wine shadows inside a near-black wine outline, lit from within by "drowned light" (lime-gold).
Every exact lime-gold tone (`LIGHT`) goes into the emissive overlay, nothing else does.

Shading here is by tone rather than by edge: `Q.tone` maps a 0..1 light value per pixel to the
five steps of a ramp, and `Q.xf` gives rotated local coordinates, so tubes, domes and the
leaning lighthouse tower keep their form (bricks, bands, plates) at any angle.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
import artkit as K
from painter import Painter
from palette import hx
from redraw.foe_kit import mirrored, mix

from . import pixels

OUT = hx("16080f")


def ramp(*cols):
    """Six hue-shifted tones, dark to light: 1 is the seam between parts of one material, 2..6 the
    shades (shadows lean to indigo, lights to lantern yellow)."""
    cols = [hx(c) if isinstance(c, str) else c for c in cols]
    if len(cols) == 5:
        cols = [cols[0]] + cols
    return dict(zip(range(1, 7), cols))


SHELL_R = ramp("35192e", "683f50", "a57a6e", "d8bf9a", "f2e4c2", "fffbe2")
BRASS_R = ramp("0e2430", "17474c", "2f6f62", "57a884", "93d6a2", "dcf5c4")
WINE_R = ramp("1f0a20", "3b1430", "692742", "9b4250", "ca7260", "efb088")
FLESH_R = ramp("35163a", "653054", "a4526a", "d98484", "f6b89c", "ffe6c0")
TAR_R = ramp("0c1826", "16303a", "234a4c", "3a6a62", "5f937c", "98c4a0")
INK_R = ramp("120a22", "221440", "3e2468", "643f94", "9468ba", "caa0dc")
WOOD5_R = ramp("251328", "4e2c36", "845244", "b67e54", "dfb074", "fbe0a4")
GOLD_R = ramp("33182a", "5c3430", "8a5a2a", "d49a3a", "f3c862", "fdeaa0")
POST_R = ramp("1c1018", "33211f", "543a30", "80604a", "a8866a", "f4e8cc")


def dim(r, k=1):
    """The same material further back: every tone k steps darker."""
    return {i: r[max(1, i - k)] for i in range(1, 7)}


L_D = hx("6c9a2c")
L_M = hx("b8e04a")
L_C = hx("e6ff80")
L_W = hx("f8ffd8")
LIGHT = (L_M, L_C, L_W)
GLOW_R = ramp(hx("41661f"), L_D, L_M, L_C, L_W)
FOAM = hx("dff5d8")
SEA = hx("2f6e5c")

CLIPPED = []      # (tag, pixels) of every cell whose drawing ran past its border (dev check)


def glow_overlay(sheet):
    """Emissive overlay: exactly the drowned-light tones of a sheet, frame for frame."""
    out = np.zeros_like(sheet)
    m = np.zeros(sheet.shape[:2], bool)
    for c in LIGHT:
        m |= np.all(sheet == np.array(c, np.uint8), axis=-1)
    out[m] = sheet[m]
    return out


class Q(Painter):
    """Painter with tone shading, rotated local coordinates and a clip check. `ink`, `seam` and `keep`
    (tones a lone pixel may have) are the biome's: redraw/dusk_foes_kit.py has its own."""
    ink = OUT
    seam = hx("260f22")
    keep = (*LIGHT, FOAM, SHELL_R[6], BRASS_R[6])
    at = (0, 0)        # where (0, 0) of a pose lies in the cell: poses keep their pixels when a cell gets roomier

    def grid(self):
        X, Y = R.grid(self.w, self.h)
        return X - self.at[0], Y - self.at[1]

    def _o(self, q):
        return q[0] + self.at[0], q[1] + self.at[1]

    def ell(self, cx, cy, rx, ry, rot=0.0):
        return super().ell(*self._o((cx, cy)), rx, ry, rot)

    def cap(self, a, b, r):
        return super().cap(self._o(a), self._o(b), r)

    def taper(self, a, b, r0, r1):
        return super().taper(self._o(a), self._o(b), r0, r1)

    def rect(self, x0, y0, x1, y1):
        return super().rect(*self._o((x0, y0)), *self._o((x1, y1)))

    def line(self, a, b):
        return super().line(self._o(a), self._o(b))

    def px(self, x, y):
        return super().px(*self._o((x, y)))

    def xf(self, ox, oy, ang=0.0):
        """Local coordinates (u right, v up) of a frame at (ox, oy) leaning `ang` degrees clockwise."""
        X, Y = self.grid()
        a = math.radians(ang)
        c, s = K.cos(a), K.sin(a)
        dx, dy = X - ox, Y - oy
        return dx * c + dy * s, dx * s - dy * c

    def ring(self, mask, seam=None):
        """Outline of a new part: ink against the background, a dark tinted seam over the body."""
        r = R.dilate(mask) & ~mask
        old = self.rgba[..., 3] > 0
        self.put(r & ~old, self.ink)
        self.put(r & old, seam or self.seam)

    def tone(self, mask, rmp, t, outline=True, th=(0.16, 0.38, 0.64, 0.87), bound=None):
        if bound is not None:
            mask = mask & bound
        if not mask.any():
            return mask
        if outline:
            self.ring(mask, rmp[1])
        t = np.broadcast_to(t, mask.shape)
        idx = 2 + (t >= th[0]).astype(int) + (t >= th[1]) + (t >= th[2]) + (t >= th[3])
        idx = _despeck(idx, mask)
        for k in range(2, 7):
            m = mask & (idx == k)
            if m.any():
                self.put(m, rmp[k])
        return mask

    def form(self, mask, rmp, bias=0.0, radius=None, outline=True, cuts=(0.24, 0.45, 0.70, 0.92), roundness=1.0):
        """Fill a free-form mask, shaded as an inflated solid (kit light)."""
        if not mask.any():
            return mask
        ys, xs = np.nonzero(mask)
        y0, y1, x0, x1 = max(0, ys.min() - 2), ys.max() + 3, max(0, xs.min() - 2), xs.max() + 3
        v = np.zeros(mask.shape)
        v[y0:y1, x0:x1] = K.form(mask[y0:y1, x0:x1], roundness, radius)
        return self.tone(mask, rmp, v + bias, outline, th=cuts)

    def poly(self, pts):
        """raster.polygon, tested only inside the shape's own box (splines have many edges)."""
        pts = [self._o(q) for q in pts]
        out = R.empty(self.w, self.h)
        xs, ys = [q[0] for q in pts], [q[1] for q in pts]
        x0, x1 = max(0, math.floor(min(xs))), min(self.w, math.ceil(max(xs)) + 1)
        y0, y1 = max(0, math.floor(min(ys))), min(self.h, math.ceil(max(ys)) + 1)
        if x1 > x0 and y1 > y0:
            out[y0:y1, x0:x1] = R.polygon(x1 - x0, y1 - y0, [(x - x0, y - y0) for x, y in pts])
        return out

    def blob(self, pts, closed=True):
        return self.poly(K.spline(pts, closed))

    def segment(self, a, b, ws, rmp, bow=0.0, bias=0.0, outline=True):
        """A jointed piece of limb: half-widths `ws` along a -> b, the centre line bowed sideways."""
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy) or 1.0
        nx, ny = dy / d, -dx / d
        n = len(ws) - 1
        up, lo = [], []
        for i, w in enumerate(ws):
            t = i / n
            c = bow * K.sin(math.pi * t)
            x, y = a[0] + dx * t + nx * c, a[1] + dy * t + ny * c
            up.append((x + nx * w, y + ny * w))
            lo.append((x - nx * w, y - ny * w))
        return self.form(self.blob(up + lo[::-1]), rmp, bias, outline=outline)

    def ball_t(self, cx, cy, rx, ry, lx=0.38, ly=-0.72):
        X, Y = self.grid()
        nx, ny = (X - cx) / rx, (Y - cy) / ry
        return 0.52 + 0.5 * (nx * lx + ny * ly)

    def ball(self, cx, cy, rx, ry, rmp, rot=0.0, cut=None, **k):
        m = self.ell(cx, cy, rx, ry, rot)
        if cut is not None:
            m &= cut
        return self.tone(m, rmp, self.ball_t(cx, cy, rx, ry), **k)

    def limb(self, a, b, r0, r1, rmp, **k):
        """A tapered tube lit from above / the front."""
        m = self.taper(a, b, r0, r1)
        X, Y = self.grid()
        vx, vy = b[0] - a[0], b[1] - a[1]
        ln = math.hypot(vx, vy) or 1.0
        nx, ny = -vy / ln, vx / ln
        if ny > 0 or (ny == 0 and nx < 0):
            nx, ny = -nx, -ny
        d = (X - a[0]) * nx + (Y - a[1]) * ny
        return self.tone(m, rmp, 0.5 + 0.42 * d / max(r0, r1, 0.8), **k)

    def path(self, pts, r0, r1, rmp, outline=True):
        """A tapering tube through many points (one outline around all of it)."""
        n = len(pts) - 1
        ms = [self.taper(a, b, r0 + (r1 - r0) * i / n, r0 + (r1 - r0) * (i + 1) / n)
              for i, (a, b) in enumerate(zip(pts, pts[1:]))]
        al = np.zeros_like(ms[0])
        for m in ms:
            al |= m
        if outline:
            self.put(R.dilate(al) & ~al, self.ink)
        up = al & ~R.shift(al, 0, 1)
        lo = al & ~R.shift(al, 0, -1)
        self.put(al, rmp[4])
        self.put(lo, rmp[3])
        self.put(up, rmp[5])
        return al

    def dot(self, x, y, col):
        self.put(self.px(math.floor(x), math.floor(y)), col)

    def under(self, mask, col):
        """Paint only where nothing is drawn yet."""
        self.put(mask & (self.rgba[..., 3] == 0), col)

    def done(self, ground=True, tag="", light=None, dark=False):
        if dark:
            for c, d in ((L_M, L_D), (L_C, L_D), (L_W, L_M)):
                self.rgba[np.all(self.rgba == np.array(c, np.uint8), axis=-1)] = d
        if light is not None:
            soul(self, *light)
        a = self.rgba[..., 3] > 0
        n = int(a[0].sum() + a[:, 0].sum() + a[:, -1].sum() + (0 if ground else a[-1].sum()))
        if n:
            CLIPPED.append((tag, n))
        self.rgba[0] = 0
        self.rgba[:, 0] = 0
        self.rgba[:, -1] = 0
        if not ground:
            self.rgba[-1] = 0
        self.tidy()
        return self

    def tidy(self):
        """No stray pixels: a lone opaque pixel goes, a lone dull tone joins its neighbours."""
        a = self.rgba[..., 3] > 0
        n4 = [R.shift(a, *d) for d in ((1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1))]
        self.rgba[a & ~np.any(n4, axis=0)] = 0
        v = self.rgba.astype(np.int64)
        v = (v[..., 0] << 16) | (v[..., 1] << 8) | v[..., 2]
        v = np.where(self.rgba[..., 3] > 0, v, -1)
        p = np.pad(v, 1, constant_values=-1)
        h, w = v.shape
        near = np.stack([p[1 + dy:1 + dy + h, 1 + dx:1 + dx + w] for dy in (-1, 0, 1) for dx in (-1, 0, 1) if dx or dy])
        keep = np.isin(v, [(c[0] << 16) | (c[1] << 8) | c[2] for c in self.keep])
        ink = (self.ink[0] << 16) | (self.ink[1] << 8) | self.ink[2]
        lone = (v >= 0) & (v != ink) & ~keep & ~(near == v).any(axis=0)
        n4 = near[[1, 3, 4, 6]]
        for y, x in zip(*np.nonzero(lone)):
            c = [int(q) for q in n4[:, y, x] if q >= 0 and q != ink]
            if len(c) >= 2:
                q = max(sorted(set(c)), key=c.count)
                self.rgba[y, x] = (q >> 16, (q >> 8) & 255, q & 255, 255)


def roomy(w, h, ox, oy):
    """A canvas whose poses are written from (ox, oy) on."""
    p = Q(w, h)
    p.at = (ox, oy)
    return p


def _despeck(idx, mask):
    """kit.merge_specks for one-pixel clusters, vectorised."""
    for _ in range(2):
        same = np.zeros(mask.shape, bool)
        near = []
        for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            m, i = R.shift(mask, *d), np.zeros_like(idx)
            h, w = idx.shape
            i[max(0, d[1]):h + min(0, d[1]), max(0, d[0]):w + min(0, d[0])] = \
                idx[max(0, -d[1]):h - max(0, d[1]), max(0, -d[0]):w - max(0, d[0])]
            same |= m & (i == idx)
            near.append(np.where(m, i, -1))
        lone = mask & ~same
        if not lone.any():
            break
        idx = idx.copy()
        nb = np.stack(near)
        for y, x in zip(*np.nonzero(lone)):
            c = [int(q) for q in nb[:, y, x] if q >= 0]
            if c:
                idx[y, x] = max(sorted(set(c)), key=c.count)
    return idx


def shatter(p, src, seeds, t, floor):
    """A body coming apart: every pixel of `src` belongs to its nearest seed; each piece turns
    about its own middle, drifts sideways and drops until it lies on the floor.

    seeds: (x, y, drift, turn in degrees, height it finally lies above the floor), back first;
    t: 0 still whole .. 1 settled."""
    a = src[..., 3] > 0
    rim = np.all(src == np.array(p.ink, np.uint8), axis=-1) & R.dilate(~a, diag=True)
    X, Y = R.grid(p.w, p.h)
    jag = np.vectorize(lambda x, y: R.hash01(int(x) // 3, int(y) // 2, 91))(X, Y) * 2.0
    own = np.argmin(np.stack([np.hypot(X - s[0], (Y - s[1]) * 1.15) + jag * (1 if i % 2 else -1)
                              for i, s in enumerate(seeds)]), axis=0)
    for i, (sx, sy, drift, turn, rest) in enumerate(seeds):
        m = a & (own == i) & ~rim
        if m.sum() < 4:
            continue
        ys, xs = np.nonzero(m)
        cx, cy = xs.mean() + 0.5, ys.mean() + 0.5
        g = math.radians(turn * t)
        c, s = K.cos(g), K.sin(g)
        low = ((xs + 0.5 - cx) * s + (ys + 0.5 - cy) * c).max()
        nx = cx + drift * (1 - (1 - t) ** 1.6)
        ny = cy + (floor - rest - low - cy) * t ** 1.7 - 5.0 * K.sin(math.pi * min(1.0, t * 1.15)) * (1 if drift else 0)
        ny = min(ny, floor - low - rest * t)
        dx, dy = X - nx, Y - ny
        ux, uy = np.floor(cx + dx * c + dy * s).astype(int), np.floor(cy - dx * s + dy * c).astype(int)
        ok = (ux >= 0) & (ux < p.w) & (uy >= 0) & (uy < p.h)
        ux, uy = np.clip(ux, 0, p.w - 1), np.clip(uy, 0, p.h - 1)
        hit = ok & m[uy, ux]
        p.ring(hit)
        p.rgba[hit] = src[uy, ux][hit]


def collapse(src, seeds, ground=True, floor=None, tag="", lights=(), times=(0.4, 0.78, 1.0)):
    """The last three frames of a death: breaking, falling, a settled heap with its light gone up."""
    out = []
    seeds = [(*src._o(d[:2]), *d[2:]) for d in seeds]
    floor = None if floor is None else floor + src.at[1]
    for k, t in enumerate(times):
        p = roomy(src.w, src.h, *src.at)
        shatter(p, src.rgba, seeds, t, (src.h - 1) if floor is None else floor)
        out.append(p.done(ground, tag, lights[k], dark=k > 0))
    return out


def bez(p0, p1, p2, p3, n=14):
    out = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3
        out.append((a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
                    a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1]))
    return out


def bez(p0, p1, p2, p3, n=14):
    out = []
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3
        out.append((a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
                    a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1]))
    return out


def ik(a, b, l1, l2, bend=1):
    """Middle joint of a two-bone limb from a to b (bend picks the side)."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    d = max(0.01, min(math.hypot(dx, dy), l1 + l2 - 0.01))
    d0 = math.hypot(dx, dy) or 1.0
    k = (l1 * l1 - l2 * l2 + d * d) / (2 * d)
    h = math.sqrt(max(0.0, l1 * l1 - k * k))
    ux, uy = dx / d0, dy / d0
    return (a[0] + ux * k - uy * h * bend, a[1] + uy * k + ux * h * bend)


def pol(o, ang, r):
    """Point at distance r from o; ang in degrees, 0 = right, 90 = up."""
    a = math.radians(ang)
    return (o[0] + r * K.cos(a), o[1] - r * K.sin(a))


def barnacle(p, x, y, r=2.0, lit=False):
    p.ball(x, y, r, r * 0.85, SHELL_R)
    p.dot(x, y - 0.6, L_C if lit else WINE_R[2])


def flame(p, x, y, s, hot=0.0, f=0):
    """A drowned-light flame of height ~2s; hot turns it white."""
    c = [L_M, L_C, L_W] if hot < 0.5 else [L_C, L_W, L_W]
    lean = (0, 0.6, 0, -0.6)[f % 4]
    m = p.ell(x, y, s * 0.72, s * 0.8) | p.poly([(x - s * 0.7, y), (x + lean, y - s * 1.7), (x + s * 0.7, y)])
    p.put(m, c[0])
    p.put(p.ell(x, y + s * 0.1, s * 0.45, s * 0.6), c[1])
    if s > 1.6:
        p.put(p.ell(x, y + s * 0.25, s * 0.3, s * 0.34), c[2])


def soul(p, x, y, k=0):
    """The drowned light a dying foe lets go of: a small drop with a trail, rising."""
    p.under(p.line((x, y + 3), (x, y + 6 + k)), L_D)
    p.put(p.ell(x, y, 2.0, 2.2), L_M)
    p.put(p.ell(x, y, 1.3, 1.5), L_C)
    p.dot(x, y - 0.5, L_W)


# ---------------------------------------------------------------------------
# Wicklure (64x48, ground; the post stands at x = 18 so the strike has room)
# ---------------------------------------------------------------------------
#
# In disguise it is the quay's own harbour lamp (props/harbour_lamp.png, copied pixel for pixel in
# LAMP_ROWS), give or take: a hair-thin seam splits the hood, an eye peeks out from under the brim
# and the rock it stands on has two toes too many. The lantern splits along that seam into two
# toothed jaws; the post is a ringed neck.

# LAMP>
LAMP_KEY = {"a": "5aa78a", "b": "16080f", "c": "f4e8c6", "d": "98d6b0", "e": "2f6a5a", "f": "21463f", "g":
            "dcc9a0", "h": "14242e", "i": "e0a23c", "j": "4c7a26", "k": "86b434", "l": "bce04c", "m": "e6ff80",
            "n": "fbffdc", "o": "3a1c2c", "p": "74402c", "q": "b3712c", "r": "33212b", "s": "523630", "t":
            "a67e54", "u": "b89c7a", "v": "280f1f", "w": "a84c4a", "x": "d07a62", "y": "6e2c38", "z": "fffbe8",
            "A": "481a2a", "B": "482b3a"}
LAMP_ROWS = (
    "................", "......aaa.......", "......aaa.......", "....bcccccb.....", "...bccccdddb....", "..baaaaaaaaab...",
    ".beeeffffffffb..", "bfffffffffffffb.", ".bghhhhhhhhhgb..", "..gijkklkkjig...", "..gijklllkjib...", "..bikklllkkib...",
    "..bikklmlkkib...", "..biklmmmlkib...", "..biklmmmlkib...", "..biklmnmlkib...", "..bijllnlljib...", "..bijklllkjib...",
    "..booooooooob...", "...bppqqqqqb....", "....bpppppb.....", ".....ooooo......", ".....brstb......", ".....brstb......",
    ".....brstb......", ".....brstb......", ".....brstb......", ".....brstb......", ".....brstb......", ".....brstb......",
    ".....qqqqq......", ".....brstb......", ".....brstb......", ".....brscb......", ".....brccb......", ".....brccb......",
    ".....buccb......", ".....buccb......", ".....buccb......", ".....buccb......", ".....buccb......", "....bcuuucb.....",
    "...bcccccccb....", "...bgggwcggb....", "..byyywwwccbb...", "..bAyyyyuBBcb...", "..bAAAAAuuucb...", "..bAAAAAAAuwwb..",
)
# <LAMP


def _lamp_stamp(p, rows, flick=0):
    """Rows of the harbour lamp at its place in the cell (foot at x = 18). flick: flame frame."""
    ox, oy = p.at
    for y in rows:
        for x, ch in enumerate(LAMP_ROWS[y]):
            if ch != ".":
                p.rgba[y + oy, x + 10 + ox] = hx(LAMP_KEY[ch])
    if flick in (1, 3):                              # the flame leans and swells a little
        glass = (slice(8 + oy, 18 + oy), slice(13 + ox, 23 + ox))
        room = p.rgba[glass].copy()
        lit = np.any([np.all(room == np.array(c, np.uint8), axis=-1) for c in (L_C, L_W, L_M)], axis=0)
        grown = (R.shift(lit, 1 if flick == 1 else -1, 0) | R.shift(lit, 0, -1)) & ~lit
        room[grown & np.all(room == np.array(L_D, np.uint8), axis=-1)] = L_M
        p.rgba[glass] = room


def _lantern_jaws(p, h, ang, jaw, fl, hot, eye, f):
    prof_v = [0, 2.9, 3.0, 13.2, 13.3, 14.6, 16.4, 18.2, 18.3, 20.2]
    prof_w = [3.4, 4.6, 5.6, 5.6, 7.7, 7.7, 5.6, 2.6, 1.6, 1.6]
    halves = []
    for sgn in (-1, 1):
        U, V = p.xf(h[0], h[1], ang + sgn * jaw)
        W = np.interp(V, prof_v, prof_w)
        U = U * sgn
        halves.append((sgn, U, V, W, (V >= 0) & (V <= 20.2) & (U >= 0) & (U <= W)))
    whole = halves[0][4] | halves[1][4]
    if jaw > 0:                              # the throat between the jaws, teeth along both edges
        th = p.poly([h, pol(h, 90 - ang + jaw, 14), pol(h, 90 - ang, 7), pol(h, 90 - ang - jaw, 14)]) & ~whole
        p.ring(whole | th)
        p.put(th, WINE_R[2])
        p.put(th & p.ell(h[0], h[1], 8.5, 8.5), WINE_R[4])
    else:
        p.ring(whole)
    for sgn, U, V, W, half in halves:
        hood = half & (V > 13.2)
        up = sgn * K.sin(math.radians(ang))        # which side of the hood faces the light
        t = 0.62 + 0.05 * U * sgn * K.cos(math.radians(ang)) - 0.35 * max(0.0, up) + 0.18 * max(0.0, -up)
        p.tone(hood, BRASS_R, t - 0.14 * (V < 14.6) + 0.12 * (V > 16), outline=False)
        p.put(hood & (V > 16.6) & (V < 18.2), SHELL_R[5])
        frame = half & (V <= 13.2)
        p.tone(frame, GOLD_R, t - 0.12 * (V < 3), outline=False)
        room = half & (V > 3.8) & (V < 12.6)
        if jaw == 0:
            glass = room & (U < 4.2)
            p.put(glass, hx("3a5a1a"))
            if fl >= 0.4:
                p.put(glass & (U < 3.4) & (V > 4.6) & (V < 11.8), L_D)
                p.put(glass & ((U / 2.8) ** 2 + ((V - 7.4) / 3.6) ** 2 < 1), L_M)
        else:                                # open: each jaw keeps one lit pane, teeth on its edge
            pane = room & (U > 1.4) & (U < 4.4)
            p.put(pane, L_M if fl > 0 else hx("3a5a1a"))
            p.put(pane & (U > 3.2) & (fl > 0), L_D)
            p.put(room & ((np.abs(V - 8.2) < 0.7) | (U <= 1.4)), GOLD_R[2])
            if jaw > 12:
                k = ((V - 4.2) / 4.0) % 1
                tooth = (V > 4.2) & (V < 16.2) & (U < 0.8) & (U > -(3.4 * (1 - np.abs(k * 2 - 1)) - 0.9)) & (k > 0.14) & (k < 0.86)
                p.put(tooth, SHELL_R[6])
    if fl > 0:
        c = pol(h, 90 - ang, 7.2 if jaw == 0 else 6.5)
        if abs(ang) < 50 and jaw == 0:
            flame(p, c[0], c[1] + 0.6, fl * 1.9, 1, f)
        else:
            p.put(p.ell(c[0], c[1], fl * 2.2, fl * 2.1), L_C)
            p.put(p.ell(c[0], c[1], fl * 1.5, fl * 1.4), L_W if hot >= 0.5 else L_C)
    e = pol(pol(h, 90 - ang + jaw, 15.0), 180 - ang + jaw, 3.6)
    if eye in ("open", "peek"):
        p.put(p.ell(e[0], e[1], 2.0, 1.7), OUT)
        p.put(p.rect(int(e[0]) - 1, int(e[1]), int(e[0]) + (1 if eye == "open" else 0), int(e[1])), L_C)
    elif eye == "x":
        p.put(p.ell(e[0], e[1], 1.8, 1.6), OUT)


WICK = (72, 56, 6, 8)      # its cell, and where the old 64x48 one lies in it


def wicklure_still(f, peek=None):
    """The disguise: the lamp itself, and its tells. peek: where an eye looks out from under the hood (px)."""
    p = roomy(*WICK)
    _lamp_stamp(p, range(48), f)
    p.put(p.rect(10, 47, 12, 47) | p.rect(23, 47, 25, 47), SHELL_R[4])     # toes
    p.put(p.rect(11, 46, 12, 46) | p.rect(23, 46, 24, 46), SHELL_R[5])
    if peek is not None:
        x, open_ = peek
        p.put(p.rect(x, 7, x + 1, 7), L_C if open_ else BRASS_R[2])
    return p.done(True, "wicklure")


def wicklure(h=(18, 21), c1=None, c2=None, ang=0.0, jaw=0.0, fl=1.0, hot=0.0, eye="shut", f=0,
             stretch=0.0, streak=0, light=None, tag="wicklure"):
    """streak: 1 the head comes round and down, 2 it goes along the floor."""
    p = roomy(*WICK)
    b = (18.0, 43.0)
    c1 = c1 or (18, 36)
    c2 = c2 or (18, 28)
    if streak == 1:
        for rad, a0, a1 in ((27, -80, -46), (30, -66, -30), (23, -70, -44)):
            arc = [K.polar(18, 42, rad, a0 + (a1 - a0) * k / 6) for k in range(7)]
            p.under(np.any([p.line(a, b) for a, b in zip(arc, arc[1:])], axis=0), FOAM)
    elif streak == 2:
        for y, x0, x1 in ((23, 20, 32), (27, 24, 38), (44, 24, 34)):
            p.under(p.line((x0, y), (x1, y)) | p.line((x0 + 4, y + 1), (x1 - 2, y + 1)), FOAM)
    pts = bez(b, c1, c2, h, 20)
    # neck: post wood in rings that part as it stretches, wine flesh between them
    p.path(pts, 2.6, 2.3, FLESH_R if stretch > 0.2 else POST_R)
    n = 6
    X, Y = p.grid()
    for i in range(n):
        k = int((i + 0.5) / n * 20)
        q, q2 = pts[k], pts[min(20, k + 1)]
        d = math.hypot(q2[0] - q[0], q2[1] - q[1]) or 1
        ux, uy = (q2[0] - q[0]) / d, (q2[1] - q[1]) / d
        U, W = (X - q[0]) * ux + (Y - q[1]) * uy, -(X - q[0]) * uy + (Y - q[1]) * ux
        m = (np.abs(U) <= 1.9) & (np.abs(W) <= 3.1)
        lit = 0.5 + 0.09 * ((X - q[0]) * 0.6 - (Y - q[1]))
        p.tone(m, WOOD5_R if i != 3 else GOLD_R, lit - 0.05, outline=stretch > 0.2)
        if i in (1, 4):
            p.put(m & (np.abs(U) < 0.9) & (W < 1.2), SHELL_R[5])
    _lamp_stamp(p, range(41, 48))
    p.put(p.rect(10, 47, 12, 47) | p.rect(23, 47, 25, 47), SHELL_R[4])
    p.put(p.rect(11, 46, 12, 46) | p.rect(23, 46, 24, 46), SHELL_R[5])
    _lantern_jaws(p, h, ang, jaw, fl, hot, eye, f)
    return p.done(True, tag, light)


def wicklure_frames():
    """How it moves: a post that was patient for a hundred years. It creaks back joint by joint, comes down like a
    whip with all of its length, lies there as long as it takes, and is a lamp again before anybody has looked."""
    still = (None, None, None, None, (20, True), (20, True), (20, False), None)
    disguise = [wicklure_still((0, 1, 2, 3, 0, 1, 2, 3)[i], k) for i, k in enumerate(still)]
    # Both ways it looks: nobody? Nobody.
    about = (None, (20, False), (20, True), (20, True), (20, False), (14, True), (14, True), (14, False), None)
    disguise_look = [wicklure_still(i % 4, k) for i, k in enumerate(about)]
    REST = ((18, 21), (18, 36), (18, 28), 0, 0, 1.0, 0, 0.0)
    LEAN = ((15, 23), (22, 37), (20, 29), -12, 0, 0.6, 0, 0.0)
    GAPE = ((11.5, 27), (28, 41), (24, 23), 18, 24, 0.8, 1, 0.3)
    REAR = ((10, 27), (35, 43), (25, 15), 56, 42, 1.1, 1, 0.5)
    FLOOR = ((41, 39), (20, 34), (30, 46), 92, 0, 0.3, 0, 1.0)

    def at(a, b=None, t=0.0, eye="open", f=0, streak=0, **more):
        v = list(mix(a, b or a, t))
        for k, n in enumerate(("h", "c1", "c2", "ang", "jaw", "fl", "hot", "stretch")):
            v[k] = more.get(n, v[k])
        return wicklure(*v[:7], eye, f, v[7], streak)
    windup = [at(REST, LEAN, 0.4, f=1), at(LEAN, h=(14, 23), f=2), at(LEAN, GAPE, 0.5, f=3, jaw=10), at(GAPE, f=0), at(GAPE, REAR, 0.6, f=1),
              at(REAR, f=2), at(REAR, h=(8.4, 28), c1=(37, 43), c2=(25, 13), ang=60, jaw=52, fl=1.5, f=3)]
    snap = [at(REAR, h=(29, 24), c1=(16, 30), c2=(18, 18), ang=62, jaw=50, stretch=0.8, streak=1),
            at(FLOOR, h=(41, 33), c1=(20, 30), c2=(30, 28), ang=88, jaw=42, fl=1.1, hot=1, f=1, streak=2),
            at(FLOOR, h=(43, 36), c1=(20, 32), c2=(31, 32), ang=91, jaw=16, fl=1.0, hot=1, f=2, streak=2),
            at(FLOOR, h=(43.6, 37.6), c1=(20, 34), c2=(31, 35), ang=92, fl=0.9, hot=1, f=3),
            at(FLOOR, h=(41.4, 38), c2=(30, 38), ang=90, fl=0.6, f=0)]
    # It has bitten the floor, or you. Either way it has to get its breath: the glass goes dark, the neck heaves.
    recover = [at(FLOOR, h=(42, 39), c2=(30, 42), eye="peek"), at(FLOOR, h=(41, 38.4), c2=(30, 45), eye="shut", jaw=5, fl=0.3, f=1),
               at(FLOOR, h=(41, 39.2), c2=(30, 47), eye="shut"),
               at(FLOOR, h=(40.6, 39.2), c2=(29, 45), eye="shut", f=1), at(FLOOR, h=(40.2, 39.2), c2=(28.6, 43), eye="peek", f=2, fl=0.4),
               at(FLOOR, h=(40.2, 39.2), c2=(28.6, 42), eye="peek", f=3, fl=0.4), at(FLOOR, h=(40.6, 39.2), c2=(29, 44), eye="shut", f=0)]
    UP = ((26, 29), (13, 36), (18, 23), 42, 0, 0.6, 0, 0.4)
    fold = [at(FLOOR, UP, 0.4, eye="peek", f=1), at(UP, eye="peek", f=2), at(UP, REST, 0.55, eye="peek", f=3, stretch=0.2),
            at(REST, LEAN, 0.5, eye="shut", f=0), at(REST, LEAN, -0.25, eye="shut", f=1)]
    HIT = ((16, 24), (23, 38), (21, 28), -16, 20, 0.6, 1, 0.3)
    hurt = [at(HIT, h=(12.4, 26), c1=(26, 39), ang=-30, jaw=28, eye="x"), at(HIT, eye="x", f=1), at(HIT, REST, 0.6, jaw=0, f=2)]
    BACK = ((23, 25), (13, 38), (17, 28), 22, 22, 0.6, 1, 0.3)
    hurt_back = [at(BACK, h=(26, 27), c1=(10, 38), ang=36, jaw=28, eye="x"), at(BACK, eye="x", f=1), at(BACK, REST, 0.6, jaw=0, f=2)]
    # A felled lamp post: it sways one way, and comes down the other. What was alight in it goes up.
    fall = wicklure((37, 36), (18, 30), (30, 27), 92, 24, 0.7, 0, "x", 2, stretch=0.9)
    death = [at(HIT, h=(12.6, 26), c1=(26, 39), ang=-30, jaw=30, fl=1.2, eye="x"), at(HIT, h=(15, 24), ang=-20, jaw=8, fl=0.5, eye="x", f=1),
             at(HIT, h=(21, 22), c1=(16, 36), c2=(18, 24), ang=18, jaw=12, fl=0.8, eye="x", f=2),
             wicklure((29, 26), (15, 34), (18, 18), 58, 18, 0.7, 0, "x", 1, stretch=0.7), fall]
    death += collapse(fall, ((18, 44, 0, 0, 0), (27, 30, -1, -24, 0), (46, 42, 3, 10, 0), (46, 30, -3, -22, 3)),
                      lights=((42, 24), (43, 18), (42, 11), (43, 4), (42, -3)), times=(0.3, 0.62, 0.86, 1.0, 1.0))
    return [("disguise", disguise), ("disguise_look", disguise_look), ("windup", windup), ("snap", snap), ("recover", recover), ("fold", fold),
            ("hurt", hurt), ("hurt_back", hurt_back), ("death", death)]


# ---------------------------------------------------------------------------
# Ballastback (40x40, ground): a crab under a dome of banded ballast plates
# ---------------------------------------------------------------------------

def _plates(p, cx, cy, rx, ry, cut, flip=False):
    """The strapped dome: rows of salt-pale ballast plates under two riveted brass bands."""
    X, Y = p.grid()
    dome = p.ell(cx, cy, rx, ry) & cut
    ny = np.clip((Y - cy) / ry, -0.999, 0.999)
    k = (X - cx) / (rx * np.sqrt(1 - ny * ny))              # -1..1 round the dome
    v = np.arcsin(np.abs(ny)) / (math.pi / 2) * 3.4         # rows climb toward the crown
    row = np.floor(v)
    g = np.arcsin(np.clip(k, -1, 1)) / math.pi * 4.6 + 0.5 * (row % 2)
    fu, fv = g - np.floor(g), v - row
    base = p.ball_t(cx, cy, rx, ry, 0.34, -0.8)
    p.ring(dome)
    var = K.nsin(np.floor(g) * 12.9 + row * 7.7) * 0.07
    p.tone(dome, SHELL_R, base + var - 0.1 + 0.18 * (fv if not flip else 1 - fv), outline=False)
    p.put(dome & ((fv < 0.16) | (fu < 0.13)) & (v < 3.0), SHELL_R[2])
    for c in (-0.52, 0.34):
        band = dome & (np.abs(k - c) < 0.115)
        p.put(R.dilate(band) & dome, OUT)
        p.tone(band, BRASS_R, base + 0.08, outline=False)
        p.put(band & (np.abs(fv - 0.5) < 0.17), BRASS_R[6])
    return dome


def claw_shape(p, o, ang, s, op, rmp=SHELL_R, tip=WINE_R, flip=1, bias=0.0, hollow=True):
    """A crusher claw as two solid shapes: palm and upper finger in one, the thumb hinged below.
    o: wrist; ang: pointing (0 right, 90 up); s: size; op 0..1; flip -1 puts the thumb on top."""
    a = ang + op * 12 * flip
    t = lambda o_, an, *q: [(o_[0] + s * (u * K.cos(math.radians(an)) - v * flip * K.sin(math.radians(an))),  # noqa: E731
                             o_[1] - s * (u * K.sin(math.radians(an)) + v * flip * K.cos(math.radians(an)))) for u, v in q]
    hinge = t(o, a, (0.95, -0.34))[0]
    b = a + (13 - op * 62) * flip
    thumb = p.blob(t(hinge, b, (-0.30, 0.10), (0.22, 0.16), (0.62, 0.12), (1.02, 0.26), (1.42, 0.62), (1.50, 0.30), (1.22, -0.10),
                     (0.72, -0.36), (0.15, -0.42), (-0.25, -0.24)))
    p.form(thumb, rmp, bias - 0.10)
    if tip:
        q = t(hinge, b, (1.44, 0.42))[0]
        p.tone(thumb & p.ell(q[0], q[1], s * 0.34, s * 0.42), tip, 0.62 + bias, outline=False)
    if s > 7:
        for u, v in ((0.44, 0.13), (0.80, 0.15)):      # blunt molars, same shell as the finger
            q = t(hinge, b, (u, v))[0]
            p.put(p.ell(q[0], q[1], s * 0.10, s * 0.10), rmp[4])
    palm = p.blob(t(o, a, (0.02, -0.30), (-0.10, 0.12), (0.16, 0.58), (0.62, 0.88), (1.16, 0.96), (1.72, 0.84), (2.18, 0.48), (2.42, -0.06),
                    (2.22, -0.10), (1.92, 0.22), (1.56, 0.30), (1.28, 0.14), (1.12, -0.18), (0.94, -0.56), (0.50, -0.66)))
    p.form(palm, rmp, bias + 0.02)
    if tip:
        q = t(o, a, (2.36, 0.08))[0]
        p.tone(palm & p.ell(q[0], q[1], s * 0.42, s * 0.42), tip, 0.7 + bias, outline=False)
    if s > 7:
        for u, v in ((1.46, 0.24), (1.78, 0.24)):
            q = t(o, a, (u, v))[0]
            p.put(p.ell(q[0], q[1], s * 0.10, s * 0.09), rmp[4])
        # a ridge along the back of the hand, two warts in its shade
        rd = t(o, a, (0.30, 0.30), (0.72, 0.52), (1.24, 0.60))
        for x, y in zip(rd, rd[1:]):
            p.put(p.line(x, y) & palm, rmp[3])
            p.put(R.shift(p.line(x, y), 0, 1) & palm, rmp[5 if bias > -0.1 else 4])
        for u, v in ((0.42, -0.12), (0.74, 0.04)):
            q = t(o, a, (u, v))[0]
            p.put(p.ell(q[0], q[1], 1.3, 1.0) & palm, rmp[3])
    return t(o, a, (2.4, 0.0))[0]


def ballastback(ph=0.0, walk=False, bob=0.0, tuck=0.0, eye="open", claw=0.2, light=None, lean=0.0, squash=0.0, reach=0.0, look=(0, 0), extra=None):
    """A low broad crab under three overlapping ballast slabs, strapped down with brass."""
    p = roomy(56, 48, 8, 8)
    r = 1 - tuck
    cx, cy = 17.0 + lean + tuck * 2.0, 27.0 + bob + tuck * 5.0
    near = ((-7.0, -11.6), (-1.6, -3.4), (4.4, 6.4))
    for front in (False, True):                          # far legs in shadow, then the near ones
        if tuck > 0.75:
            break
        for i, (hu, fu) in enumerate(near):
            q = ph + (0.5 if (i % 2) ^ front else 0.0)
            sx = 2.6 * K.cos(2 * math.pi * q) if walk else 0.0
            lift = max(0.0, K.sin(2 * math.pi * q)) * 3.0 if walk else 0.0
            o = 0 if front else 3.6
            hip = (cx + hu + o, cy + 0.5)
            foot = (max(-5.0, cx + fu * (1 - tuck * 0.35) + o + sx), 38.6 - lift)
            kn = ((hip[0] * 0.45 + foot[0] * 0.55) + (-2.6 if fu < 2 else 2.4) * r, cy + 2.6 - lift * 0.6)
            rm, bi = (SHELL_R, 0.0) if front else (WINE_R, -0.12)
            p.segment(hip, kn, (1.6, 2.4, 2.0), rm, 0, bi)
            p.segment(kn, foot, (2.1, 1.7, 0.7), rm, -0.8 if fu < 2 else 0.8, bi)
    if tuck < 0.6:                                       # far claw
        claw_shape(p, (cx + 13.0 - tuck * 4 + reach, cy + 0.5 - claw * 3), 62 + claw * 30, 4.2, 0.4 + claw, FLESH_R, None, bias=-0.12)
    # face, tucked under the brow slab
    fx = cx + 8.6 - tuck * 4
    p.form(p.blob([(fx - 5, cy + 3), (fx - 4, cy - 3), (fx + 1, cy - 4), (fx + 4.5, cy - 1), (fx + 4, cy + 3.5), (fx, cy + 5)]), FLESH_R, -0.05)
    if tuck < 0.8:
        for k, (du, hgt) in enumerate(((-2.0, 13.0), (2.4, 11.4))):
            hgt = hgt * (0.45 if eye == "x" else 1.0) * (1 - tuck * 0.6)
            ex, ey = math.floor(fx + du + 2.5) + 0.5, math.floor(cy - 3 - hgt) + 0.5
            p.path([(fx + du - 0.5, cy - 2), (fx + du + 1.4, cy - 3 - hgt * 0.5), (ex, ey + 1)], 1.0, 0.8, FLESH_R)
            m = p.ell(ex, ey, 1.6, 1.6)
            p.ring(m)
            p.put(m, L_M if eye == "open" else FLESH_R[4] if eye == "shut" else SHELL_R[4])
            if eye == "shut":
                p.put(p.line((ex - 1, ey), (ex + 1, ey)), OUT)
                continue
            ax = min(1, max(-1, look[k]))               # the two of them look where they like
            p.put(p.px(ex + ax, ey), OUT)
            if eye == "open":
                p.put(p.px(ex + ax, ey - 1), L_C)
    # three slabs, the front one lowest: rear, crown, brow
    q = squash
    T = lambda *v: [(cx + x * 0.88 * (1 + 0.12 * q) * (1 + 0.10 * tuck), cy + y * 0.92 * (1 - 0.22 * q) + (4.0 * tuck if y > 0 else 0)) for x, y in v]  # noqa: E731
    rear = p.blob(T((-14.8, 1.6), (-14.8, -4.0), (-12.6, -9.4), (-8.0, -11.4), (-4.0, -8.0), (-4.0, 2.4), (-10, 3.0)))
    crown = p.blob(T((-9.4, 2.6), (-10.0, -6.0), (-7.4, -13.0), (-1.4, -15.8), (5.0, -13.8), (7.6, -7.0), (5.0, 2.6), (-2, 3.2)))
    brow = p.blob(T((0.6, 2.6), (0.4, -5.0), (3.0, -11.2), (7.4, -11.4), (11.6, -7.0), (13.6, -0.6), (11.0, 1.8), (6, 3.0)))
    for m, bi in ((rear, 0.08), (brow, 0.12), (crown, 0.16)):
        p.form(m, SHELL_R, bi)
        p.put(m & ~R.shift(m, 0, -1), SHELL_R[2])                    # worn lower lip
        p.put(m & ~R.shift(m, 0, -2) & R.shift(m, 0, -1), SHELL_R[4])
    # chips and joints in the slabs
    for a, b in (((-6.5, -8), (-3.5, -5.6)), ((-3.5, -5.6), (-4.4, -2)), ((9, -6), (10.6, -3.4)), ((-12.6, -5), (-10.6, -2.8))):
        (x0, y0), (x1, y1) = T(a, b)
        p.put(p.line((x0, y0), (x1, y1)), SHELL_R[3])
    # a brass strap over the crown, riveted
    U = (p.grid()[0] - cx + 1.0) + (p.grid()[1] - cy + 7) * 0.16
    strap = crown & (np.abs(U - 1.4) < 1.7)
    p.put(R.dilate(strap) & crown & ~strap, SHELL_R[1])
    p.tone(strap, BRASS_R, 0.36 - (p.grid()[1] - cy) * 0.034, outline=False)
    for y in (-12.0, -6.5, -1.0):
        (x0, y0), = T((0.6, y))
        p.put(p.rect(x0, y0, x0 + 1, y0) & strap, BRASS_R[6])
    (x0, y0), (x1, y1) = T((-12.0, -10.0), (-9.4, -12.4))
    barnacle(p, x0, y0, 2.3)
    barnacle(p, x1, y1, 1.8)
    # the big near claw
    o = (cx + 10.4 - tuck * 6 + reach, cy + 6.4 - claw * 8)
    if tuck < 0.6:
        p.segment((cx + 6, cy + 2), o, (1.8, 2.4, 1.9), SHELL_R, 0.5)
        claw_shape(p, o, 22 + claw * 55, 5.6, 0.45 + claw * 0.7, bias=0.08)
    else:
        claw_shape(p, (cx + 4, cy + 4), 40, 4.4, 0.0)
    if extra:
        extra(p)
    return p.done(True, "ballastback", light)


def ballast_roll(k, r=14.0, cy=24.2, dust=True, spin=True, cx=20.0, sx=1.0):
    """The rolled-up ball: strapped plates round a hub, a third of a turn per loop."""
    p = roomy(56, 48, 8, 8)
    X, Y = p.grid()
    dx, dy = (X - cx) / sx, (Y - cy) * sx
    d = np.hypot(dx, dy) / r
    a = np.arctan2(dy, dx) / (2 * math.pi) * 6 - k * 0.5 - d * 0.7
    sec = np.floor(a).astype(int) % 6
    loc = a - np.floor(a)
    ball = d <= 1
    if dust:
        for j, (x, y, rr) in enumerate(((3, 36, 2.6), (8, 37, 1.8), (1, 31, 1.5))):
            q = (k + j) % 4
            p.put(p.ell(x - q * 1.2 + 1, y - q * 0.9, rr * (1 - q * 0.14), rr * 0.8), FOAM if j != 1 else SHELL_R[4])
    p.ring(ball)
    base = p.ball_t(cx, cy, r, r)
    odd = sec % 2 == 1
    p.tone(ball, SHELL_R, base - 0.08 + 0.14 * loc, outline=False)
    p.put(ball & ~odd & (np.abs(d - 0.66) < 0.045), SHELL_R[2])
    # a brass strap down the middle of every other plate, a dark joint between plates
    w = 0.12 / np.maximum(d, 0.3)
    p.put(ball & (np.minimum(loc, 1 - loc) < w * 0.45) & (d > 0.3), SHELL_R[2])
    st = ball & odd & (np.abs(loc - 0.5) < w * 1.35) & (d > 0.3)
    p.put(R.dilate(st) & ball, OUT)
    p.tone(st, BRASS_R, base + 0.08, outline=False)
    p.put(st & (np.abs(d - 0.75) < 0.05), BRASS_R[6])
    p.tone(p.ell(cx, cy, 4.2, 4.2), BRASS_R, base)
    p.put(p.ell(cx, cy, 2.2, 2.2), OUT)
    p.dot(cx, cy, L_C)
    if spin:                                 # speed arcs over the top
        for q in range(2):
            a0 = 142 + q * 38 - (k % 2) * 8
            for j in range(9):
                pt = pol((cx, cy), a0 + j * 3, r + 2.6)
                if -7 < pt[0] < 46 and -7 < pt[1] < 37:
                    p.under(p.px(*pt), FOAM)
    return p.done(True, "ballast_roll")


def ballast_dizzy(f, wave=1.0, stars=True, eye="spin", crack=0, light=None, hop=0.0, rock=0.0, fx=None):
    """On its back: the dome is a bowl, the soft belly shows, legs row in the air."""
    p = roomy(56, 48, 8, 8)
    X, Y = p.grid()
    cx = 19.0 + K.sin(f * math.pi / 2) * 1.0 * wave + rock
    cy = 25.0 - hop
    for i, dx in enumerate((-9, -4.5, 3, 7.5)):
        w = K.sin(f * math.pi / 2 + i * 1.7) * 2.6 * wave
        hip = (cx + dx, cy)
        knee = (cx + dx * 1.35 + w * 0.4, cy - 6)
        foot = (cx + dx * 1.15 + w, cy - 11 + abs(w) * 0.4 + (1 - wave) * 5)
        p.path([hip, knee, foot], 1.8, 0.8, SHELL_R if i % 2 else WINE_R)
    dome = _plates(p, cx, cy - 1, 14.5, 14.6, Y > cy, flip=True)
    if crack:
        for a, b in (((cx - 6, cy + 2), (cx - 3, cy + 6)), ((cx - 3, cy + 6), (cx - 7, cy + 11)),
                     ((cx + 5, cy + 3), (cx + 3, cy + 8)), ((cx + 3, cy + 8), (cx + 7, cy + 11)))[:crack * 2]:
            p.put(R.dilate(p.line(a, b)) & dome, OUT)
            p.put(p.line(a, b) & dome, L_C)
    p.tone(p.ell(cx, cy, 13.0, 3.6), FLESH_R, p.ball_t(cx, cy, 13, 4))
    for dx in (-7, -2.5, 2, 6.5):
        p.put(p.line((cx + dx, cy - 2), (cx + dx + 0.5, cy + 2)), FLESH_R[3])
    p.put((p.ell(cx, cy, 13.8, 4.6) & ~p.ell(cx, cy - 0.6, 13.2, 3.8)) & (Y > cy), SHELL_R[6])
    # eyes loll out at the front, crossed
    for j, (dx, dy) in enumerate(((13.5, 1.0), (16.0, -2.5))):
        x, y = cx + dx, cy + dy + K.sin(f * 1.57 + j) * 0.8 * wave
        p.put(p.line((cx + 10.5, cy), (x, y)), WINE_R[4])
        p.ball(x, y, 2.1, 2.1, SHELL_R)
        p.dot(x + (0.7, 0, -0.7, 0)[int(f) % 4], y + (0, 0.7, 0, -0.7)[int(f) % 4], OUT)
    if stars:
        for j in range(3):
            a = f * math.pi / 2 / 1.5 + j * 2.094
            x, y = cx + 2 + 9 * K.cos(a), 7.5 + 2.8 * K.sin(a)
            p.put((p.line((x - 1, y), (x + 1, y)) | p.line((x, y - 1), (x, y + 1))), L_C)
            p.dot(x, y, L_W)
    if fx:
        fx(p)
    return p.done(True, "ballast_dizzy", light)


def silt(*at):
    """What it kicks up off the sea floor: (x, y, radius)."""
    def fx(p):
        for x, y, q in at:
            m = p.ell(x, y, q, q * 0.75)
            p.under(m, SHELL_R[4])
            p.put(m & ~p.ell(x - 0.4, y + 0.9, q, q * 0.75) & np.all(p.rgba == np.array(SHELL_R[4], np.uint8), axis=-1), SHELL_R[5])
    return fx


def ballastback_frames():
    """How it moves: like a strong-box with legs. Nothing above the knees takes part in walking; only the eyes get about,
    each for itself. What it is good at is to shut, and what it is bad at is to stop."""
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [ballastback(bob=1.0 * breath(i, 6), claw=0.2 + 0.15 * breath(i - 1, 6)) for i in range(6)]
    # One eye goes looking, then the other; they meet; it raps twice on its own lid: still tight.
    idle_look = [ballastback(claw=0.2, look=(-1, 0)), ballastback(claw=0.25, look=(-1, 1), bob=0.4), ballastback(claw=0.3, look=(1, -1), bob=0.8), ballastback(claw=0.9, lean=0.4, reach=-3, look=(-1, -1), bob=0.4),
                 ballastback(claw=1.15, lean=-0.4, reach=-7, look=(-1, -1), squash=0.3, bob=0.8, eye="shut"), ballastback(claw=0.95, lean=0.0, reach=-4, look=(-1, -1)),
                 ballastback(claw=1.15, lean=-0.4, reach=-7, look=(-1, -1), squash=0.3, bob=0.8, eye="shut"), ballastback(claw=0.6, reach=-2, look=(0, 0), bob=0.4), ballastback(claw=0.3)]
    walk = [ballastback(i / 8, True, bob=-0.8 * abs(K.sin(2 * math.pi * i / 8)) + 0.2, claw=0.28 + 0.1 * K.sin(2 * math.pi * i / 8), look=((0, 0), (0, 0), (1, 0), (1, 0), (1, 1), (0, 1), (0, 0), (0, 0))[i]) for i in range(8)]
    turn = [mirrored(ballastback(0.1, True, tuck=0.25, lean=-1.5, claw=0.1, look=(-1, -1)), 28), mirrored(ballastback(0.3, True, tuck=0.55, lean=-1.0, claw=0.0, bob=-1, look=(-1, -1)), 28),
            ballastback(0.5, True, tuck=0.5, lean=-1.5, claw=0.0, bob=-1), ballastback(0.75, True, tuck=0.15, lean=0.5, claw=0.35)]
    notice = [ballastback(bob=1.2, squash=0.5, claw=0.1, eye="shut"), ballastback(bob=-3.0, claw=1.0, lean=-0.6, look=(1, 1)), ballastback(bob=-2.4, claw=0.55, lean=0.0, look=(1, 1)), ballastback(bob=0.4, claw=0.8, lean=0.4, look=(1, 1), squash=0.2)]
    # Up on its toes with the claw high, down, everything in, and the lid is on; it turns over once where it lies.
    tuck = [ballastback(bob=1.0, squash=0.4, claw=0.1), ballastback(tuck=0.15, claw=0.9, bob=-3.0, lean=-1), ballastback(tuck=0.2, claw=1.1, bob=-4.0, lean=-1.6, look=(1, 1)),
            ballastback(tuck=0.6, claw=0.2, squash=1.0, bob=0.6, extra=silt((-1, 37, 2.0), (35, 37, 2.0))), ballastback(tuck=0.8, claw=0.2, squash=1.0, bob=1),
            ballast_roll(0, 13.0, 25.4, False, False, sx=1.05), ballast_roll(0.6, 13.6, 24.6, True, False, 18.6), ballast_roll(-0.4, 13.8, 24.4, True, False, 16.6)]
    roll = [ballast_roll(0, 13.6, 24.8, cx=23.0, sx=1.14), ballast_roll(1, 13.8, 24.4, cx=21.4, sx=1.07)] + [ballast_roll(k + 2, cy=24.2 - 0.5 * (k % 2)) for k in range(4)]
    dizzy = [ballast_roll(1, 13.6, 20.0, False, False, sx=0.92), ballast_dizzy(0.0, 1.4, hop=5.0, rock=2.0), ballast_dizzy(1.0, 1.6, rock=-1.5, fx=silt((0, 37.4, 2.4), (37, 37.4, 2.2)))]
    dizzy += [ballast_dizzy(i * 4 / 6) for i in range(6)]
    struck = [ballast_dizzy(1.5, 2.2, rock=-2.5, eye="spin"), ballast_dizzy(2.5, 1.6, rock=2.0)]
    # It throws itself from side to side until it goes over, and sits there as if nothing had been.
    shake = [ballast_dizzy(3.0, 1.6, False, rock=-3.5), ballast_dizzy(1.0, 1.6, False, rock=4.5, hop=1.0), ballast_roll(3, 13.4, 22.0, False, False, sx=0.95), ballastback(tuck=0.5, squash=0.8, bob=1, claw=0.1, eye="shut", extra=silt((-1, 37, 2.0), (35, 37, 1.8))),
             ballastback(bob=-1.4, claw=0.5, look=(-1, 1))]
    flinch = [ballastback(tuck=0.3, claw=0.6, eye="shut", bob=1.2, lean=-2.0, squash=0.7), ballastback(tuck=0.15, claw=0.4, eye="shut", bob=0.6, lean=-1.0, squash=0.3), ballastback(bob=-0.6, claw=0.3, look=(1, -1))]
    # The straps go, one after the other, and then it is only the stones it was made of.
    death = [ballastback(tuck=0.15, claw=1.0, eye="x", bob=-2.0, lean=-2), ballast_dizzy(1, 1.6, stars=False, crack=0, hop=6.0, rock=-1), ballast_dizzy(2, 1.4, stars=False, crack=1, rock=1, fx=silt((0, 37.4, 2.6), (38, 37.4, 2.4))),
             ballast_dizzy(3, 0.9, stars=False, crack=2)]
    death += collapse(ballast_dizzy(2, 0.4, stars=False, crack=2), ((19, 20, 0, 0, 0), (12, 16, -6, -70, 0), (27, 16, 5, 60, 0), (9, 31, -4, -35, 0), (30, 31, 4, 40, 0), (19, 34, 0, 12, 0)),
                      lights=((20, 14), (21, 9), (20, 4), (21, -2), (20, -8)), times=(0.3, 0.6, 0.86, 1.0, 1.0))
    return [("idle", idle), ("idle_look", idle_look), ("walk", walk), ("turn", turn), ("notice", notice), ("tuck", tuck), ("roll", roll), ("dizzy", dizzy), ("dizzy_hit", struck), ("shake", shake), ("flinch", flinch),
            ("death", death)]


# ---------------------------------------------------------------------------
# Knelljelly (40x40, centred): a jelly shaped like a verdigris bell, a light for a clapper
# ---------------------------------------------------------------------------

def knelljelly(ph=0.0, w=9.5, h=13.0, cy=15.0, lit=0.3, swing=0.0, spread=0.0, limp=0.0, tilt=0.0, eye="open",
               ring=0.0, light=None, clap=True, tl=1.0, face=1.0, cx=20.0, fx=None):
    """w/h: bell size; spread: tentacles flung out stiff (charge); limp: hanging dead straight."""
    p = roomy(56, 56, 8, 8)
    rim_y = cy + h * 0.45
    U, V = p.xf(cx, rim_y, tilt)
    hh = np.clip(V / h, 0, 1)
    W = w * (0.80 * np.power(np.clip(1 - hh ** 2.6, 0, 1), 0.5) + 0.34 * np.exp(-hh * 6.5))
    wav = 0.7 * K.nsin(U * 1.4 + ph * 6.283)
    bell = (V >= -0.2 + wav * 0.5) & (V <= h) & (np.abs(U) <= W)
    inv = lambda u, v: (cx + u * K.cos(math.radians(tilt)) + v * K.sin(math.radians(tilt)),  # noqa: E731
                        rim_y + u * K.sin(math.radians(tilt)) - v * K.cos(math.radians(tilt)))
    if ring > 0:
        for rr in (ring, ring * 0.72):
            m = p.ell(cx, cy + 2, rr, rr) & ~p.ell(cx, cy + 2, rr - 1.3, rr - 1.3)
            seg = (np.arctan2(*(p.grid()[1] - cy, p.grid()[0] - cx)) * 6 / math.pi).astype(int) % 2 == 0
            p.under(m & seg & p.rect(-7, -7, 46, 46), L_M if rr == ring else L_C)
    # tentacles: five threads
    for i in range(5):
        k = (i - 2) / 2
        ln = (15 if i % 2 == 0 else 12) * tl * (1 - 0.25 * spread)
        pts = []
        for j in range(9):
            t = j / 8
            sx = K.sin(ph * 6.283 - t * 4.2 + i * 0.9) * 2.0 * t * (1 - spread) * (1 - limp)
            x = k * w * 0.72 + sx + k * spread * 8 * t ** 0.8
            y = -t * ln * (1 - 0.45 * spread * abs(k)) - (0 if not spread else -spread * abs(k) * 6 * t * t)
            pts.append(inv(x, y) if not limp else (cx + k * w * 0.7 + (t * t) * limp * 1.5 * (-1) ** i, rim_y + t * ln))
        p.path(pts, 1.2, 0.5, BRASS_R if i % 2 else SHELL_R, outline=i in (0, 2, 4))
        if lit > 0.6 or spread > 0.5:
            p.put(p.ell(pts[-1][0], pts[-1][1], 1.1, 1.1), L_C)
    # the clapper
    if clap:
        c = inv(swing * 5, -2.6)
        rr = 2.3 + lit * 1.5
        p.put(p.line(inv(0, 3), c), SHELL_R[4])
        p.ring(p.ell(c[0], c[1], rr, rr))
        p.put(p.ell(c[0], c[1], rr, rr), L_M)
        p.put(p.ell(c[0], c[1] - 0.2, rr * 0.7, rr * 0.7), L_C)
        if lit > 0.5:
            p.put(p.ell(c[0], c[1], rr * 0.5, rr * 0.5), L_W)
    # bell body; lit from inside near the rim as it charges
    t = 0.5 + 0.34 * U / np.maximum(W, 1) + 0.3 * (hh - 0.45)
    p.tone(bell, BRASS_R, t)
    if lit > 0.45:
        g = (lit - 0.45) / 0.55
        gl = bell & ((U / (w * 0.75)) ** 2 + ((V - 1) / (h * 0.75)) ** 2 < g)
        p.put(gl, L_M)
        p.put(bell & ((U / (w * 0.5)) ** 2 + ((V - 1) / (h * 0.5)) ** 2 < g), L_C)
        if g > 0.8:
            p.put(bell & ((U / (w * 0.3)) ** 2 + ((V - 1) / (h * 0.3)) ** 2 < g), L_W)
    for k in (-0.52, 0.0, 0.52):                       # cast ridges
        p.put(bell & (np.abs(U - k * W) < 0.5) & (hh > 0.42) & (hh < 0.86), BRASS_R[3 if k < 0.4 else 6])
    p.put(bell & (hh > 0.34) & (hh < 0.34 + 1.1 / h), SHELL_R[4])     # a cast band
    rim = bell & (V < 2.0 + wav * 0.5)
    p.put(rim, SHELL_R[5])
    p.put(rim & (V < 0.9 + wav * 0.5), SHELL_R[3])
    # crown loop
    q = inv(0, h + 1.4)
    p.tone((p.ell(q[0], q[1], 2.5, 2.3)) & ~p.ell(q[0], q[1], 0.9, 0.8), SHELL_R, p.ball_t(q[0], q[1], 3, 3))
    # sleepy eyes on the front of the bell
    for dx in (1.5, 5.0):
        e = inv(dx * w / 9.5 + (face - 1) * w * 0.35, h * 0.52)
        if eye == "open":
            p.put(p.px(*e) | p.px(e[0], e[1] + 1), OUT)
        elif eye == "x":
            p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])) | p.line((e[0], e[1] - 1), (e[0], e[1] + 1)), OUT)
        elif eye == "wide":
            p.put(p.rect(e[0] - 1, e[1] - 1, e[0], e[1] + 1), OUT)
            p.put(p.px(e[0] - 1, e[1] - 1), L_C)
        else:
            p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])), OUT)
    if fx:
        fx(p)
    return p.done(False, "knelljelly", light)


def knelljelly_frames():
    """How it moves: a bell under water. It closes and is carried, it opens and hangs; the threads follow, the light in
    it swings after everything else, and when that has struck, the whole of it has gone out of tune."""
    def swim(u, lag=0.16, lit=0.3, swing=0.5, **kw):
        s = 0.5 + 0.5 * K.cos(u * 2 * math.pi)            # 1 relaxed (wide), 0 squeezed (tall)
        return knelljelly(u, 8.4 + 2.2 * s, 14.2 - 2.2 * s, 14.6 + 1.2 * s, lit, swing=swing * K.sin((u - lag) * 2 * math.pi), **kw)
    drift = [swim(i / 8) for i in range(8)]
    # After somebody it rows: shut with a jerk, and then a long while open.
    stroke = []
    for i, (w, h, cy, tl, sw) in enumerate(((10.9, 11.6, 16.4, 0.95, 0.5), (8.2, 14.6, 14.4, 1.05, 0.9), (6.9, 16.2, 13.0, 1.2, 1.1), (7.0, 16.0, 13.0, 1.22, 0.6), (7.8, 15.0, 13.8, 1.14, -0.2), (8.8, 13.8, 14.8, 1.06, -0.7), (9.8, 12.8, 15.6, 1.0, -0.5), (10.5, 12.0, 16.2, 0.96, 0.1))):
        stroke.append(knelljelly(i / 8, w, h, cy, 0.34, swing=sw, tilt=(0, 4, 8, 7, 5, 3, 1, 0)[i], tl=tl))
    # Half asleep it swings a little too far, touches, and wakes up at its own small note.
    drift_look = [swim(0.0, eye="shut", swing=0.9), swim(0.12, eye="shut", tilt=-5, swing=0.9), swim(0.25, eye="shut", tilt=-9), swim(0.4, eye="shut", tilt=-4, swing=1.2),
                  knelljelly(0.5, 9.2, 13.4, 15.0, 0.5, swing=1.1, tilt=6, eye="wide", ring=11), knelljelly(0.62, 9.8, 12.8, 15.2, 0.4, swing=-0.6, tilt=3, eye="wide"), swim(0.75, tilt=-2), swim(0.9)]
    turn = [swim(0.1, face=-0.6, tilt=-6), swim(0.3, face=-0.1, tilt=-3, swing=0.9), swim(0.5, face=0.5, tilt=4, swing=0.9), swim(0.75, face=1.2, tilt=5)]
    notice = [knelljelly(0.1, 11.2, 11.0, 16.6, 0.25, eye="shut"), knelljelly(0.25, 7.4, 16.4, 12.4, 0.6, eye="wide", spread=0.35, swing=0.6), knelljelly(0.4, 7.8, 15.8, 12.8, 0.55, eye="wide", spread=0.25, swing=-0.5), knelljelly(0.6, 9.6, 13.2, 15.0, 0.4, swing=0.3)]
    # Wider and wider, its threads stand out stiff, the light climbs in it and the clapper goes back for the blow.
    charge = [knelljelly(0.0, 9.6, 12.6, 16.0, 0.4, spread=0.12, eye="shut", swing=0.2)]
    for i, (w, h, lit, sp, sw) in enumerate(((10.5, 13, 0.5, 0.3, -0.3), (11.3, 13.5, 0.6, 0.45, 0.4), (12, 14, 0.7, 0.6, -0.6), (12.7, 14.6, 0.8, 0.74, 0.7), (13.3, 15.2, 0.88, 0.88, -0.9), (14.2, 16, 0.96, 1.0, -1.1))):
        charge.append(knelljelly(0.1 * (i + 1), w, h, 16.5, lit, spread=sp, eye="shut", swing=sw, tilt=(0, -2, 2, -3, 3, -4)[i]))
    charge.append(knelljelly(0.7, 15.0, 17.0, 16.6, 1.0, spread=1.1, eye="wide", swing=-1.3, tilt=-7))
    toll = [knelljelly(0.3, 15.6, 8.6, 18.4, 1.0, swing=1.4, spread=1.15, eye="shut", ring=12, tilt=5), knelljelly(0.4, 14.6, 9.4, 18.0, 1.0, swing=-0.4, spread=1.0, eye="shut", ring=17, tilt=-4),
            knelljelly(0.5, 13.4, 10.6, 17.4, 0.8, swing=-1.0, spread=0.75, eye="shut", ring=21.4, tilt=3), knelljelly(0.6, 12.2, 11.6, 16.6, 0.6, swing=0.6, spread=0.45, eye="shut", tilt=-2), knelljelly(0.7, 10.4, 12.0, 16, 0.4, swing=0.4, spread=0.2, eye="shut", tilt=3)]
    recover = [knelljelly(0.1, 8.8, 10.8, 16, 0.1, limp=0.8, tilt=10, eye="shut", swing=0.8), knelljelly(0.2, 7.8, 10.2, 17, 0.0, limp=1.0, tilt=18, eye="shut", swing=0.9), knelljelly(0.3, 7.6, 10.0, 17.5, 0.0, limp=1.0, tilt=14, eye="shut", swing=0.3),
               knelljelly(0.4, 7.7, 10.1, 17.6, 0.0, limp=1.0, tilt=3, eye="shut", swing=-0.3), knelljelly(0.5, 7.6, 10.0, 17.5, 0.0, limp=1.0, tilt=-8, eye="shut", swing=-0.7), knelljelly(0.6, 7.7, 10.2, 17.3, 0.0, limp=1.0, tilt=-3, eye="shut", swing=-0.2),
               knelljelly(0.7, 7.9, 10.8, 16.8, 0.08, limp=0.8, tilt=6, eye="shut", swing=0.4), knelljelly(0.8, 8.2, 11.5, 16, 0.15, limp=0.5, tilt=5, eye="open", swing=0.2), knelljelly(0.9, 9.0, 12.6, 15.4, 0.25, limp=0.2, eye="open")]
    struck = [knelljelly(0.3, 9.6, 8.6, 17.5, 0.2, limp=0.6, tilt=-22, eye="x", swing=-1.2), knelljelly(0.5, 8.2, 9.8, 17.5, 0.1, limp=0.8, tilt=14, eye="x", swing=1.0)]
    flinch = [knelljelly(0.4, 11.2, 9.6, 16, 0.3, tilt=-20, eye="x", spread=0.4, swing=1.1), knelljelly(0.55, 8.4, 13.6, 15, 0.3, tilt=12, eye="shut", spread=0.15, swing=-1.0), knelljelly(0.7, 9.8, 12.6, 15.2, 0.3, tilt=-5, swing=0.5)]

    # The light lets go of it. What falls is only a bell: it strikes the floor once, rolls half round, and is silent.
    def bell(tilt, lift, x=20.0, eye="x", tl=0.0, limp=1.0, **kw):
        return knelljelly(0.6, 8.6, 12.0, 28.0 - 9.2 - lift - 12.0 * 0.45, 0.0, tilt=tilt, eye=eye, limp=limp, clap=False, tl=tl, cx=x, **kw)
    death = [knelljelly(0.4, 11.5, 9.0, 16, 0.6, tilt=-22, eye="x", spread=0.6, swing=1.2), knelljelly(0.55, 8.0, 12.0, 15, 1.0, tilt=14, eye="x", spread=0.3, swing=-1.3), knelljelly(0.6, 8.6, 11.0, 16, 0.0, tilt=34, eye="x", limp=0.6, tl=0.8, clap=False, light=(20, 6)),
             bell(66, 4.0, 17.0, tl=0.5, light=(20, 0)), bell(96, 0.0, 14.0, tl=0.2, light=(20, -5), fx=silt((8, 27.4, 1.8), (30, 27.4, 1.8))), bell(78, 2.0, 15.0), bell(98, 0.0, 15.6), bell(88, 0.0, 16.0, "shut"), bell(91, 0.0, 16.0, "shut")]
    for p in death[3:]:
        p.rgba[28 + 8:] = 0
        p.rgba[28 + 8][p.rgba[27 + 8, :, 3] > 0] = OUT
    return [("drift", drift), ("drift_look", drift_look), ("stroke", stroke), ("turn", turn), ("notice", notice), ("charge", charge), ("toll", toll), ("recover", recover), ("recover_hit", struck), ("flinch", flinch), ("death", death)]


# ---------------------------------------------------------------------------
# Inkcuttle (48x48, centred): mantle behind, arms and one large eye to the front
# ---------------------------------------------------------------------------

def inkcuttle(ph=0.0, mode="swim", swell=0.0, long=0.0, dx=0.0, cy=23.5, tilt=0.0, bead=0.0, eye="open",
              light=None, limp=0.0, stripes=0.5, cloud=(), sx=1.0, pale=False, arms=None):
    p = roomy(64, 56, 8, 4)
    if cloud:
        for x, y, rr, c in cloud:
            m = p.ell(x, y, rr, rr * 0.8)
            p.put(m, INK_R[c])
            p.put(m & ~p.ell(x - rr * 0.2, y + rr * 0.35, rr, rr * 0.8), INK_R[c + 1])
    hx_ = 28.5 + dx                                       # head centre
    H = p.xf(hx_, cy, tilt)
    to = lambda u, v: (hx_ + u * K.cos(math.radians(tilt)) + v * K.sin(math.radians(tilt)),  # noqa: E731
                       cy + u * K.sin(math.radians(tilt)) - v * K.cos(math.radians(tilt)))
    U, V = H
    rx, ry = (10.6 + long * 1.8) * sx, 6.6 + swell * 2.4 - long * 1.8
    mc = -rx * 0.86 - 1.5
        # arms
    n = 6
    for i in range(n):
        k = (i - (n - 1) / 2) / ((n - 1) / 2)
        pts = []
        for j in range(9):
            t = j / 8
            if mode == "swim":
                u, v = 4 + t * 11, k * (3 + 3.5 * t) - t * 1.5 + K.sin(ph * 6.283 - t * 4 + i) * 1.7 * t
            elif mode == "aim":
                u, v = 4 + t * 12, k * 3.6 * (1 - t) ** 0.7 + k * 1.8 * K.sin(t * math.pi)
            elif mode == "spit":
                u, v = 4 + t * (7.5 - 3.0 * abs(k)) + 1.2 * K.sin(t * 3), k * (3 + 10.5 * t)
            elif mode == "jet":
                u, v = 4 + t * (11.5 + 1.5 * (i % 2)), k * (3 - 1.6 * t) + K.sin(ph * 6.283 + t * 6 + i) * 0.5
            elif mode == "flare":                          # every arm its own way
                u, v = 4 + t * (9 - 1.5 * abs(k)), k * (3 + 6.5 * t ** 1.4)
            elif mode == "tuck":                           # drawn up under its chin
                u, v = 4 + 4.5 * K.sin(t * 2.6), k * 3 - t * 2.5
            elif mode == "pull":                           # gathered before the jet: short and tight
                u, v = 4 + t * 7.5, k * 3.2 * (1 - 0.5 * t)
            else:                                          # limp
                u, v = 4 + t * 7, k * 3 - t * t * 9 - (i % 2)
            pts.append(to(u, v))
        p.path(pts, 1.6, 0.5, SHELL_R if i % 2 == 0 else FLESH_R)
        if mode in ("spit",):
            p.put(p.ell(pts[-1][0], pts[-1][1], 0.9, 0.9), BRASS_R[5])
    # frill fins along the mantle (behind it)
    fr = 2.6 + 0.9 * K.nsin(U * 1.15 + ph * 6.283) * (1 - long * 0.6)
    e = ((U - mc) / (rx + 1.6)) ** 2 + (V / (ry + fr)) ** 2 <= 1
    p.tone(e, BRASS_R, 0.42 + 0.3 * (V / (ry + 3)) + 0.18 * K.nsin(U * 1.15 + ph * 6.283))
    # mantle: a pointed oval, wine tiger-stripes over the back
    mn = (((U - mc) / rx) ** 2 + (V / (ry * (1 - 0.14 * (U - mc) / rx * -1))) ** 2 <= 1) | \
         ((U < mc - rx * 0.4) & (np.abs(V) < (U - (mc - rx - 3)) * 0.42) & (U > mc - rx - 3))
    p.tone(mn, SHELL_R, 0.55 + 0.42 * V / ry + 0.08 * (U - mc) / rx)
    st = mn & (V > -ry * 0.1) & (K.nsin((U + V * 0.55) * 1.35) > (0.55 - stripes * 0.4)) & (V < ry * 0.93)
    p.put(st, WINE_R[4])
    p.put(st & (V > ry * 0.62), WINE_R[5])
    # head
    h = to(0.5, 0.0)
    p.ball(h[0], h[1], 5.6, 5.2, SHELL_R)
    p.put(p.ell(*to(1.0, 4.0), 3.4, 1.0) & p.ell(h[0], h[1], 5.6, 5.2), WINE_R[4])
    ex, ey = to(1.4, 0.6)
    if eye == "wide":
        p.put(p.ell(ex, ey, 4.0, 3.9), OUT)
        p.put(p.ell(ex, ey, 3.1, 3.0), L_C)
        p.put(p.rect(ex - 0.5, ey - 1, ex + 0.5, ey + 1), OUT)
    elif eye in ("open", "aim"):
        p.put(p.ell(ex, ey, 3.4, 3.1 if eye == "open" else 2.4), OUT)
        p.put(p.ell(ex, ey, 2.5, 2.2 if eye == "open" else 1.5), L_C)
        p.put(p.line((ex - 1.6, ey), (ex + 1.4, ey)), OUT)         # the wide W-ish pupil
        p.dot(ex - 1.6, ey - 1, OUT)
        p.dot(ex + 1.4, ey - 1, OUT)
        p.dot(ex, ey - 1.6, L_W)
    elif eye == "x":
        p.put(p.line((ex - 2, ey - 2), (ex + 2, ey + 2)) | p.line((ex - 2, ey + 2), (ex + 2, ey - 2)), OUT)
    else:
        p.put(p.line((ex - 2, ey), (ex + 2, ey)) | p.px(ex - 3, ey - 1) | p.px(ex + 3, ey - 1), OUT)
    if bead > 0:                                           # ink gathering at the nozzle
        b = to(17.0, 0)
        p.tone(p.ell(b[0], b[1], bead, bead), INK_R, p.ball_t(b[0], b[1], bead, bead) + 0.1)
        p.dot(b[0], b[1] - bead * 0.4, L_C)
    if mode == "spit":
        b = to(11.0, 0)
        for j, (u, v) in enumerate(((12, 0), (15, 1.6), (15, -1.6), (17.5, 0))):
            q = to(u + swell * 0 + long, v)
            p.put(p.ell(q[0], q[1], 1.6 - j * 0.2, 1.4 - j * 0.2), INK_R[5 if j else 6])
    if mode == "jet":
        for j, (u, v, r) in enumerate(((13, 5, 2.4), (15, -5, 2.0), (17, 1, 1.6))):
            q = to(u + (ph * 4) % 2, v)
            p.tone(p.ell(q[0], q[1], r, r * 0.8) & (p.rgba[..., 3] == 0) & p.rect(-6, 0, 52, 48), INK_R, 0.5, outline=False)
        for y, x0, x1 in ((cy - 9, 22, 22 + 16 * long), (cy + 9, 20, 20 + 16 * long), (cy - 12, 30, 30 + 12 * long)):
            p.under(p.line((x0 + dx, y), (x1 + dx, y)), FOAM)
    return p.done(False, "inkcuttle", light, dark=pale)


def cuttlebone(t, x, y, cloud):
    """What is left of it: a pale bone that rocks itself to rest in the last of the ink."""
    p = roomy(64, 56, 8, 4)
    for cx, cy, rr, c in cloud:
        m = p.ell(cx, cy, rr, rr * 0.7)
        p.put(m, INK_R[c])
        p.put(m & ~p.ell(cx - rr * 0.2, cy + rr * 0.3, rr, rr * 0.7), INK_R[c + 1])
    U, V = p.xf(x, y, t)
    bone = ((U / 9.5) ** 2 + (V / (2.9 + 0.05 * U)) ** 2 <= 1)
    p.tone(bone, SHELL_R, 0.72 + 0.12 * V)
    p.put(bone & (np.abs(V + 0.4) < 0.5) & (np.abs(U) < 6), SHELL_R[3])
    return p


def inkcuttle_frames():
    """How it moves: nothing of it is ever quite still, least of all its skin. It thinks in stripes: they darken when
    it takes aim, flash when it is startled, and run out of it at the end."""
    wave = lambda u, d=0.0: K.sin((u - d) * 2 * math.pi)  # noqa: E731
    swim = [inkcuttle(i / 8, cy=23.5 + wave(i / 8) * 0.9, tilt=1.6 * wave(i / 8, 0.2), swell=0.12 * wave(i / 8, 0.35)) for i in range(8)]
    # A wave of colour from the nose to the tail and back; then it tidies its arms.
    swim_look = []
    for i, (st, md, tl, e) in enumerate(((0.9, "swim", 0, "open"), (1.4, "swim", 2, "open"), (0.0, "swim", 3, "shut"), (1.4, "tuck", 6, "shut"), (0.2, "tuck", 8, "open"),
                                         (1.2, "tuck", 6, "open"), (0.5, "flare", -3, "wide"), (0.5, "swim", -1, "open"))):
        swim_look.append(inkcuttle(i / 8, md, cy=23.5 + wave(i / 8) * 0.9, tilt=tl, stripes=st, eye=e, dx=(0, 0, -1, -1.5, -1.5, -1.5, 0.5, 0)[i]))
    turn = [mirrored(inkcuttle(0.1, "swim", 0.2, tilt=8, sx=0.86, dx=-2), 31), mirrored(inkcuttle(0.3, "flare", 0.9, tilt=10, sx=0.55, dx=-4.6, eye="wide"), 31),
            inkcuttle(0.5, "flare", 0.8, tilt=6, sx=0.6, dx=-4, eye="open"), inkcuttle(0.7, "swim", 0.1, tilt=-4, dx=0.6)]
    notice = [inkcuttle(0.1, "tuck", 0.3, dx=-1, tilt=4, eye="shut", stripes=0.0), inkcuttle(0.3, "flare", 0.9, dx=-3, cy=22, tilt=-10, eye="wide", stripes=1.6),
              inkcuttle(0.45, "flare", 0.7, dx=-2.4, cy=22.4, tilt=-8, eye="wide", stripes=1.3), inkcuttle(0.6, "swim", 0.2, dx=-0.6, tilt=-2, stripes=0.8)]
    aim = [inkcuttle(0.0, "aim", 0.2, dx=-0.4, bead=0.7, eye="aim", tilt=1, stripes=0.6), inkcuttle(0.1, "aim", 0.5, dx=-1, bead=1.2, eye="aim", tilt=2, stripes=0.7),
           inkcuttle(0.2, "aim", 0.8, dx=-1.6, bead=1.7, eye="aim", tilt=3, stripes=0.9), inkcuttle(0.3, "aim", 1.1, dx=-2.2, bead=2.2, eye="aim", tilt=4, stripes=1.1),
           inkcuttle(0.45, "aim", 1.4, dx=-3, bead=2.7, eye="aim", tilt=5, stripes=1.3), inkcuttle(0.6, "aim", 1.7, dx=-3.8, bead=3.2, eye="wide", tilt=6, stripes=1.6)]
    spit = []                                  # (a shot every other frame, and the body shoved back by each)
    for i in range(3):
        spit += [inkcuttle(0.5 + i * 0.2, "spit", 0.6 - 0.45 * i, dx=-1.0 - 1.2 * i, long=0.3, stripes=1.2 - 0.3 * i, tilt=-1 - i),
                 inkcuttle(0.6 + i * 0.2, "flare", 0.9 - 0.45 * i, dx=-3.0 - 1.2 * i, eye="shut" if i == 2 else "open", stripes=1.0 - 0.3 * i, tilt=-4 - 2 * i)]
    spit.append(inkcuttle(0.1, "swim", -0.3, dx=-2.4, eye="shut", tilt=-4, stripes=0.2))
    recover = [inkcuttle(i / 6, "limp" if i < 4 else "swim", (-0.5, -0.1, -0.5, 0.0, -0.2, 0.0)[i], dx=(-2.4, -2, -1.6, -1, -0.6, 0)[i], cy=(24.4, 25, 25.2, 24.8, 24, 23.5)[i],
                         tilt=(4, 9, 11, 8, 4, 0)[i], eye=("shut", "shut", "open", "shut", "open", "open")[i], stripes=(0.0, 0.0, 0.1, 0.2, 0.35, 0.5)[i]) for i in range(6)]
    jet_windup = [inkcuttle(0.0, "pull", 0.5, dx=0.4, eye="wide", stripes=1.0), inkcuttle(0.1, "pull", 1.1, dx=1.0, eye="wide", tilt=3, stripes=1.4),
                  inkcuttle(0.2, "tuck", 1.7, dx=1.6, eye="shut", tilt=5, stripes=1.7), inkcuttle(0.3, "tuck", 2.1, dx=2.0, eye="shut", tilt=6, stripes=1.9)]
    burst = ((43, 23, 6.0, 4), (39, 18, 4.0, 3), (40, 29, 4.4, 3), (48, 25, 3.0, 5))
    jet = [inkcuttle(0.0, "jet", -0.5, long=1.7, dx=-2.6, eye="shut", stripes=0.3, cloud=burst), inkcuttle(0.2, "jet", 0.0, long=1.1, dx=-0.6, eye="shut"),
           inkcuttle(0.45, "jet", 0.1, long=0.9, dx=0, eye="shut"), inkcuttle(0.7, "jet", 0.0, long=1.0, dx=-0.4, eye="shut")]
    settle = [inkcuttle(0.2, "flare", 0.8, dx=-1, eye="open", tilt=-6, stripes=0.4), inkcuttle(0.5, "swim", -0.3, dx=0.6, eye="open", tilt=3),
              inkcuttle(0.8, "swim", 0.1, dx=0.2, eye="open", tilt=-1)]
    hurt = [inkcuttle(0.3, "spit", 0.5, dx=-3.4, eye="x", tilt=-20, stripes=1.6), inkcuttle(0.5, "flare", 0.3, dx=-2, eye="x", tilt=-12, stripes=0.2),
            inkcuttle(0.7, "swim", 0.0, dx=-0.6, tilt=-4, stripes=0.8)]
    hurt_back = [inkcuttle(0.3, "tuck", 0.6, dx=2.6, eye="x", tilt=18, stripes=1.6), inkcuttle(0.5, "flare", 0.3, dx=1.6, eye="x", tilt=10, stripes=0.2),
                 inkcuttle(0.7, "swim", 0.0, dx=0.4, tilt=3, stripes=0.8)]
    # Everything it has goes out of it at once, stripes, ink and light. The cloud sinks, and there is the bone.
    c1 = ((40, 24, 4, 4), (36, 28, 3, 3))
    c2 = ((38, 24, 6, 3), (30, 29, 5, 3), (22, 27, 4, 3), (44, 27, 3, 4))
    c3 = ((36, 25, 8, 2), (25, 26, 8, 2), (16, 26, 5, 3), (45, 26, 4, 3), (30, 20, 5, 3))
    death = [inkcuttle(0.3, "spit", 0.5, dx=-3, eye="x", tilt=-18, stripes=1.6), inkcuttle(0.4, "flare", 1.2, dx=-2, eye="x", tilt=-8, stripes=1.9, cloud=c1),
             inkcuttle(0.5, "limp", 0.2, dx=-2, eye="x", tilt=12, cy=24, stripes=0.3, cloud=c2, light=(28, 13)),
             inkcuttle(0.6, "limp", -0.8, dx=-3, eye="x", tilt=22, cy=24.6, sx=0.9, stripes=-0.6, cloud=c3, light=(28, 7), pale=True)]
    out = []
    for tt, x, y, cloud, light in ((18, 25, 24, ((34, 26, 7, 2), (22, 26, 8, 2), (14, 28, 4, 3), (43, 28, 3, 3)), (27, 1)),
                                   (-14, 24, 26.4, ((36, 28, 4, 2), (20, 28.4, 4, 2), (28, 28, 5, 2)), None),
                                   (8, 24, 27.0, ((38, 29, 2.4, 2), (15, 29, 2.2, 2)), None), (-3, 24, 27.6, (), None), (0, 24, 28.0, (), None)):
        out.append(cuttlebone(tt, x, y, cloud).done(False, "inkcuttle", light, dark=True))
    for p in (*death[2:], *out):                # the floor is where its feet would be
        p.rgba[31 + 4:] = 0
        p.rgba[31 + 4][p.rgba[30 + 4, :, 3] > 0] = OUT
    return [("swim", swim), ("swim_look", swim_look), ("turn", turn), ("notice", notice), ("aim", aim), ("spit", spit), ("recover", recover),
            ("jet_windup", jet_windup), ("jet", jet), ("settle", settle), ("hurt", hurt), ("hurt_back", hurt_back), ("death", death + out)]


# ---------------------------------------------------------------------------
# Drowned Oarsman and the Ferrymaster (64x64, ground; they stand at x = 26 so the oar has room)
# ---------------------------------------------------------------------------
#
# A small jointed puppet: hip, lean, feet and an oar (grip point, direction, visible length). The
# oarsman is a hunched, hooded drowned ferryman in salt-bleached oilskins with a weed beard; the
# Ferrymaster stands a head taller in a long verdigris captain's coat with cream facings and
# brass, a broad cocked hat, and hangs a lit ferry lamp under the blade of the oar.

COAT_R = ramp(hx("143832"), hx("1f564c"), hx("2f7a6a"), hx("4f9c86"), hx("93cdb0"))
FY = 61.6      # sole height


def ferry_lamp(p, x, y, on=True, f=0):
    """The little lamp, hanging from (x, y)."""
    x, y = math.floor(x), math.floor(y)
    body = p.rect(x - 2, y + 2, x + 2, y + 7)
    p.put(R.dilate(body | p.rect(x - 1, y + 1, x + 1, y + 8)) & ~body, OUT)
    p.put(body, BRASS_R[5])
    p.put(p.rect(x - 1, y + 1, x + 1, y + 1), BRASS_R[6])
    p.put(p.rect(x - 1, y + 3, x + 1, y + 6), L_M if on else L_D)
    if on:
        p.put(p.rect(x, y + 3, x + (f % 2), y + 5), L_W)
        p.put(p.px(x - 1, y + 4) | p.px(x + 1, y + 6), L_C)
    p.put(p.px(x, y), BRASS_R[4])


def _oar(p, g, ang, front, back, master, lamp=True, f=0, swing=0.0):
    tip, butt = pol(g, ang, front), pol(g, ang + 180, back)
    neck = pol(g, ang, front - min(12.0, front * 0.5))
    p.limb(butt, neck, 1.15, 1.15, WOOD5_R)
    U, V = p.xf(neck[0], neck[1], 90 - ang)
    ln = math.hypot(tip[0] - neck[0], tip[1] - neck[1])
    w = np.interp(V, [-0.5, 0, 3, ln - 1.2, ln], [0, 1.0, 3.1, 2.7, 1.6])
    blade = (V >= 0) & (V <= ln) & (np.abs(U) <= w)
    p.tone(blade, WOOD5_R, 0.62 + 0.12 * U)
    p.put(blade & (V > ln - 2.6), BRASS_R[5] if master else SHELL_R[5])
    p.put(blade & (np.abs(U) < 0.5) & (V < ln - 3), WOOD5_R[3])
    p.dot(butt[0], butt[1], BRASS_R[4] if master else SHELL_R[4])
    if master and lamp:
        ferry_lamp(p, neck[0] + swing, neck[1] + 1, True, f)


def _sweep_arc(p, c, rx, ry, a0, a1, w, col=FOAM):
    """A crescent smear along an ellipse from angle a0 to a1, fattest toward a1."""
    n = 18
    o, i_ = [], []
    for k in range(n + 1):
        t = k / n
        a = math.radians(a0 + (a1 - a0) * t)
        o.append((c[0] + rx * K.cos(a), c[1] - ry * K.sin(a)))
        q = 1 - w * K.sin(math.pi * min(1, t * 0.62 + 0.02))
        i_.append((c[0] + rx * q * K.cos(a), c[1] - ry * q * K.sin(a)))
    m = p.poly(o + i_[::-1])
    p.under(m, col)
    return m


def ferryman(master=False, hip=(25, 45), lean=6, feet=((21, 0), (30, 0)), grip=(35, 44), ang=88, front=29, back=17,
             hold=(0, 7), nod=0.0, f=0, oar_behind=False, eye="open", smear=None, light=None, arm2=None,
             lamp=True, splash=0, toss=None, loose=False, cape=0.0, tag=None, extra=None):
    p = roomy(76, 68, 7, 4)
    big = 1.0 if master else 0.0
    tl = 12.5 + big * 2.5
    hx0, hy0 = hip[0], hip[1] - big * 1.5
    la = math.radians(lean)
    up = (K.sin(la), -K.cos(la))
    rt = (K.cos(la), K.sin(la))
    at = lambda u, v: (hx0 + rt[0] * u + up[0] * v, hy0 + rt[1] * u + up[1] * v)  # noqa: E731
    if smear:
        for sm in smear:
            _sweep_arc(p, *sm)
    if oar_behind:
        _oar(p, grip, ang, front, back, master, lamp, f)
    h1, h2 = pol(grip, ang, hold[0]), pol(grip, ang, hold[1])
    if arm2 is not None:
        h2 = arm2
    slv = COAT_R if master else SHELL_R
    hand = SHELL_R if master else BRASS_R
    l1 = 7.0 + big
    # far arm
    s2 = at(3.2 + big * 0.6, tl - 2.5)
    if not loose:
        e2 = ik(s2, h2, l1, l1, 1 if h2[1] > s2[1] - 4 else -1)
        p.path([s2, e2, h2], 2.0 + big * 0.3, 1.6, ramp(slv[2], slv[2], slv[3], slv[4], slv[4]))
        p.ball(h2[0], h2[1], 1.8, 1.8, hand)
    # legs: far then near, in tarred trousers and heavy boots
    for i, ((fx, lift), hu) in enumerate(((feet[1], 2.2), (feet[0], -2.2))):
        h = at(hu, 0)
        ft = (fx, FY - 1.4 - lift)
        kn = ik(h, (ft[0], ft[1] - 1), 8.6 + big, 8.6, -1)
        p.path([h, kn, (ft[0], ft[1] - 1)], 2.6, 2.1, TAR_R if i else ramp(*([TAR_R[2]] * 2), TAR_R[3], TAR_R[3], TAR_R[3]))
        boot = p.taper((ft[0] - 0.6, ft[1]), (ft[0] + 2.8, ft[1] + 0.3), 1.9, 1.5) & p.rect(-7, 0, 68, 62)
        p.tone(boot, WINE_R, 0.55 if i else 0.3)
        p.put(p.line((ft[0] - 2, ft[1] - 3.2), (ft[0] + 1.6, ft[1] - 3.2)), SHELL_R[4 if i else 3])
    # coat
    if master:
        hem = -11.5
        pts = [at(-4.4, tl), at(4.8, tl), at(5.8, tl - 6), at(4.6, 1), at(6.6, -6), (at(6.0, hem)[0] - lean * 0.06, at(0, hem)[1]),
               (at(0.8, hem)[0], at(0, hem + 3.0)[1]), (at(-6.8, hem)[0] - 1.5 - cape, at(0, hem)[1] - cape * 0.8),
               (at(-8.6, hem)[0] - 2 - cape * 1.6, at(0, hem + 1.5)[1] - cape * 1.6), at(-6.0, 0), at(-6.0, tl - 5)]
    else:
        hem = -7.0
        j = (0, 0.8, 0, -0.8)[f % 4]
        pts = [at(-4.0, tl), at(4.2, tl), at(5.4, tl - 6), at(5.4, 0), (at(7.0, hem)[0] + j, at(0, hem)[1]), at(4.5, hem + 2.5),
               (at(2.4, hem)[0] + j, at(0, hem - 1)[1]), at(-0.2, hem + 2.5), (at(-2.8, hem)[0] + j, at(0, hem - 1)[1]),
               at(-4.6, hem + 2.2), (at(-7.6, hem)[0] + j - cape, at(0, hem)[1] - cape), at(-6.0, 0), at(-5.8, tl - 5)]
    U, V = p.xf(hx0, hy0, lean)
    coat = p.poly(pts)
    p.tone(coat, slv, 0.56 + 0.055 * U + 0.012 * (V - 4))
    fold = coat & (np.abs(U + 2.6 + V * 0.12) < 0.5) & (V < 6)
    p.put(fold, slv[3])
    if master:
        lap = coat & (U > 1.6) & (U < 5.0) & (V > 4.5) & (U < 1.6 + (V - 4.5) * 0.42)
        p.put(lap, SHELL_R[5])
        p.put(coat & (np.abs(U - 2.0 + V * 0.03) < 0.55) & (V < 4.5), OUT)
        p.put(coat & ~R.shift(coat, 0, -1) & (V < -4), SHELL_R[4])
        for k in (3.0, -0.5, -4.0):
            p.put(p.px(*at(0.4, k)) | p.px(*at(3.6, k)), BRASS_R[6])
        belt = coat & (np.abs(V - 1.2) < 1.1)
        p.put(belt, WINE_R[3])
        p.put(belt & (np.abs(U - 2.2) < 1.3), L_M)
    else:
        p.put(coat & (np.abs(V - 1.6) < 0.8), WOOD5_R[3])                 # rope belt
        p.put(p.line(at(3.4, 1.5), at(4.0, -4)), WOOD5_R[4])
        for u, v in ((-3.4, 8), (0.6, 4.4), (-4.2, -3.4), (2.4, -2.5)):
            p.dot(*at(u, v), SHELL_R[2])
    # head
    hl = lean * 0.6 + nod
    a = math.radians(hl)
    nk = at(0.6, tl - 0.5)
    ho = (nk[0] + K.sin(a) * 4.6, nk[1] - K.cos(a) * 4.6)
    HU, HV = p.xf(ho[0], ho[1], hl)
    hat = lambda u, v: (ho[0] + K.cos(a) * u + K.sin(a) * v, ho[1] + K.sin(a) * u - K.cos(a) * v)  # noqa: E731
    if master:
        p.ball(ho[0], ho[1], 4.6, 4.8, BRASS_R)
        # beard: a white weed-tangled wedge down the chest
        beard = p.poly([hat(-1.5, -0.8), hat(5.4, -0.6), hat(5.6, -4.5), hat(3.4, -9.5), hat(1.0, -7.0), hat(-1.6, -5)])
        p.tone(beard, SHELL_R, 0.92 - 0.035 * (p.grid()[1] - ho[1]))
        p.put(beard & (np.abs(HU - 2.4) < 0.5) & (HV < -3), SHELL_R[3])
        # the hat: broad, cocked at both ends
        brim = p.poly([hat(-10.5, 5.6), hat(-5.5, 1.8), hat(5.5, 1.2), hat(11.0, 4.2), hat(7.5, 4.6), hat(4, 5.0), hat(-5, 5.2)])
        crown = p.poly([hat(-6.6, 4.0), hat(-4.6, 9.4), hat(0.5, 11.4), hat(5.4, 8.8), hat(6.6, 3.8)])
        p.tone(crown, COAT_R, 0.5 + 0.05 * HU + 0.03 * HV)
        p.tone(brim, COAT_R, 0.36 + 0.04 * HU)
        p.put(crown & (np.abs(HV - 5.2) < 0.9), SHELL_R[5])
        ed = brim & ~R.shift(brim, 0, 1)
        p.put(ed & ~crown, SHELL_R[5])
        p.put(p.ell(*hat(2.6, 7.2), 1.6, 1.6), L_M)
        p.dot(*hat(2.6, 7.2), L_W)
        ey = -0.2
    else:
        hood = p.ell(ho[0], ho[1], 5.4, 5.6) | p.poly([hat(-5.2, 2), hat(-7.8, -2.4), hat(-3, -4.6), hat(0, 0)])
        p.tone(hood, SHELL_R, 0.56 + 0.06 * HU + 0.075 * HV)
        face = p.ell(*hat(2.0, -0.5), 3.5, 4.0)
        p.put(face, OUT)
        # weed beard
        wv = (0, 1, 0, -1)[f % 4]
        for k, (u, l) in enumerate(((0.2, 5), (2.0, 7), (3.8, 5))):
            p.put(p.line(hat(u, -3), (hat(u, -3 - l)[0] + (wv if k == 1 else 0), hat(u, -3 - l)[1])), BRASS_R[4 + (k == 1)])
        p.ball(*hat(-3.2, 3.6), 1.5, 1.4, SHELL_R, outline=False)
        p.dot(*hat(-3.2, 3.8), WINE_R[3])
        ey = 0.3
    e1, e2_ = hat(1.6, ey), hat(4.2, ey)
    if eye == "open":
        for e in (e1, e2_):
            p.put(p.px(*e), L_C)
            p.dot(e[0], e[1] - 1, L_M)
    elif eye == "wide":
        for e in (e1, e2_):
            p.put(p.ell(e[0], e[1], 1.3, 1.3), L_C)
            p.dot(*e, L_W)
    elif eye == "shut":
        for e in (e1, e2_):
            p.put(p.px(*e), L_D)
    elif eye == "x":
        for e in (e1, e2_):
            p.put(p.px(*e), WINE_R[5])
    if not oar_behind:
        _oar(p, grip, ang, front, back, master, lamp, f)
    # near arm over everything
    s1 = at(-2.6, tl - 3.0)
    if toss is not None:
        h1 = toss[0]
    if not loose:
        e1_ = ik(s1, h1, l1, l1, 1 if h1[1] > s1[1] - 2 else -1)
        p.path([s1, e1_, h1], 2.5 + big * 0.3, 1.9, slv)
        if master:
            q = (h1[0] + (e1_[0] - h1[0]) * 0.28, h1[1] + (e1_[1] - h1[1]) * 0.28)
            p.put(p.ell(q[0], q[1], 1.9, 1.9), SHELL_R[5])
        p.ball(h1[0], h1[1], 1.9, 1.9, hand)
        if arm2 is None and not oar_behind:
            p.ball(h2[0], h2[1], 1.7, 1.7, hand)
    if master:                                  # epaulette
        p.tone(p.ell(s1[0], s1[1] - 1.6, 3.2, 1.7), SHELL_R, 0.8)
        p.put(p.line((s1[0] - 2, s1[1]), (s1[0] + 2, s1[1])), L_D)
    if toss is not None and toss[1]:
        ferry_lamp(p, h1[0], h1[1] + (1 if toss[1] == 1 else -9), True, f)
    if splash:
        for k in range(7):
            t = (k - 3) / 3
            x, y = 57 + t * (3 + splash * 1.2), 61 - (1 - t * t) * (3 + splash * 3)
            if x < 67:
                p.put(p.ell(x, y, 1.3, 1.3), FOAM if k % 2 else SHELL_R[5])
        p.put(p.line((49 - splash, 62), (66, 62)), FOAM)
    if extra:
        extra(p)
    return p.done(True, tag or ("ferrymaster" if master else "oarsman"), light)


STAND = dict(hip=(25, 45), lean=6, feet=((21, 0), (30, 0)), grip=(35, 43), ang=88, front=28, back=18, hold=(0, 7), nod=0.0, cape=0.0)


def drops(*at):
    """Water that leaves him: (x, y, length)."""
    def fx(p):
        for x, y, n in at:
            p.under(p.line((x, y), (x, y + n - 1)), FOAM if n > 1 else SHELL_R[5])
    return fx


def _ferry_rows(master):
    """How they move. The Oarsman is full of water and has done this for a very long time: everything hangs, drips and
    comes late, and the oar does the work by its own weight. The Ferrymaster has the same strokes and has never been
    hurried in his life: upright, the coat after him, the lamp after the coat."""
    F = lambda **k: ferryman(master, **k)  # noqa: E731
    up = 2 if master else 0
    rest = dict(STAND, grip=(35 + up, 43 - up), back=18 + up)

    def B(a, b=None, t=0.0, **more):
        a, b = dict(rest, **a), dict(rest, **(b if b is not None else a))
        out = {k: mix(a[k], b[k], t) for k in STAND}
        out.update(more)
        return F(**out)
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    idle = [B({}, hip=(25, 45 + breath(i, 6)), grip=(35 + up, 43 + breath(i, 6) - up), back=18 + up - breath(i, 6), nod=1.5 * breath(i - 1, 6), f=(0, 0, 1, 2, 2, 3)[i], cape=0.4 * breath(i - 1, 6)) for i in range(6)]
    if master:
        # He holds the lamp up before his face, turns it, finds the light still good and sets his oar down again.
        LIFT = dict(grip=(36, 37), front=22, back=23, lean=2, nod=-4)
        HOLD = dict(grip=(35, 33), front=17, back=27, lean=0, nod=6, hold=(0, -7))
        look = [B({}, LIFT, 0.5, f=0), B(LIFT, f=1), B(LIFT, HOLD, 0.6, f=2), B(HOLD, f=3), B(HOLD, nod=10, lean=3, f=1), B(HOLD, nod=8, lean=2, f=2, eye="wide"), B(HOLD, LIFT, 0.5, f=3), B(LIFT, {}, 0.6, f=0), B({}, nod=3, hip=(25, 45.6), f=1)]
    else:
        # He bends over and a good deal of the sea runs out of him.
        BEND = dict(hip=(24.4, 46), lean=26, nod=22, grip=(37, 44), ang=84)
        look = [B({}, BEND, 0.3, f=0), B({}, BEND, 0.7, f=1, eye="shut"), B(BEND, f=2, eye="shut", extra=drops((44, 42, 1))), B(BEND, hip=(24.4, 47), nod=30, f=3, eye="shut", extra=drops((43, 42, 7), (45, 44, 4), (42, 51, 1))),
                B(BEND, hip=(24.4, 47), nod=28, f=0, eye="shut", extra=drops((43, 44, 12), (45, 50, 6), (41, 58, 1), (47, 59, 1))), B(BEND, hip=(24.4, 46.6), nod=25, f=1, eye="shut", extra=drops((43, 52, 5), (45, 59, 2), (40, 60, 1), (48, 60, 1))),
                B(BEND, {}, 0.3, f=2, eye="shut", extra=drops((43, 59, 2))), B(BEND, {}, 0.8, f=3), B({}, hip=(25, 45.6), nod=-3, f=0)]
    walk = []
    for i in range(8):
        ph = i / 8 * 2 * math.pi
        b = -0.8 * abs(K.sin(ph))
        ft = lambda q: (25.5 + 6.0 * K.cos(q), max(0.0, K.sin(q)) * 3.0)  # noqa: E731
        lift = 1.6 * max(0.0, K.sin(ph + 0.6))
        walk.append(F(hip=(25, 45 + b), lean=(9 if master else 13) + K.sin(ph * 2 - 0.6), nod=(0 if master else 4) + 2.0 * K.sin(ph * 2 - 1.2), feet=(ft(ph), ft(ph + math.pi)), grip=(35.5 + up + 1.6 * K.cos(ph), 43 - up + b),
                      ang=86 - 7 * K.cos(ph), front=28, back=17 + up - lift, f=i, cape=1.2 + 0.9 * K.sin(ph - 0.5)))
    ax = 33
    turn = [mirrored(B({}, hip=(25.6, 45.4), lean=3, feet=((23, 0), (28, 0)), grip=(32 + up * 0.5, 43 - up), ang=89, nod=-4, cape=-1, f=0), ax), mirrored(B({}, hip=(26, 45), lean=0, feet=((25, 0), (27, 1)), grip=(28, 42 - up), ang=90, nod=0, cape=-2, f=1, eye="shut"), ax),
            B({}, hip=(26, 45), lean=0, feet=((24, 1), (28, 0)), grip=(29, 42 - up), ang=90, nod=6, cape=3.4, f=2), B({}, lean=7, grip=(34 + up, 43 - up), nod=2, cape=2.0, f=3)]
    notice = [B({}, hip=(25, 46), lean=10, nod=8, f=0, eye="shut"), B({}, hip=(24, 44.4), lean=-7, nod=-10, grip=(34 + up, 41 - up), ang=92, f=1, eye="wide", cape=1.5),
              B({}, hip=(24.2, 44.6), lean=-5, nod=-6, grip=(34 + up, 41.4 - up), ang=91, f=2, eye="wide", cape=0.5), B({}, hip=(25, 45.4), lean=9, nod=3, f=3)]
    # sweep: crouch, the oar dragged back low behind -> a flat arc at shin height
    S0 = dict(hip=(26, 46), lean=14, feet=((19, 0), (33, 0)), grip=(27, 45), ang=150, front=25, back=11, hold=(0, 6))
    S1 = dict(hip=(26.5, 48), lean=24, feet=((18, 0), (35, 0)), grip=(26, 49), ang=176, front=23, back=14, hold=(0, 6))
    S2 = dict(hip=(26.5, 49.5), lean=32, feet=((17, 0), (36, 0)), grip=(26, 52), ang=190, front=23, back=15, hold=(0, 6))
    sw_w = [B({}, S0, 0.5, ang=116, grip=(31, 43), f=0), B(S0, f=1), B(S0, S1, 0.6, f=2), B(S1, S2, 0.5, f=3), B(S2, f=0, eye="wide"), B(S2, hip=(26, 50.4), lean=36, ang=197, grip=(25, 52.6), feet=((16, 0), (36, 0)), f=1, eye="wide", cape=-1.5)]
    low = dict(eye="wide")
    sw = [F(hip=(28, 48.5), lean=28, feet=((19, 0), (38, 0)), grip=(33, 51), ang=326, front=17, back=9, hold=(0, 5), f=0, cape=1, smear=[((29, 55), 28, 6, 185, 326, 0.55)], **low),
          F(hip=(29.4, 48), lean=27, feet=((19, 0), (39.6, 0)), grip=(36.6, 52), ang=350, front=26.5, back=12, hold=(0, 6), f=1, cape=3, smear=[((30, 54), 33, 7.4, 196, 354, 0.5)], **low),
          F(hip=(29.4, 47.6), lean=23, feet=((19, 0), (39.4, 0)), grip=(37.4, 50), ang=3, front=25, back=12, hold=(0, 6), f=2, cape=3, smear=[((30, 54), 32, 8, 262, 362, 0.34)], **low),
          F(hip=(29, 47.5), lean=17, feet=((19, 0), (39, 0)), grip=(38, 47), ang=20, front=23, back=12, hold=(0, 6), f=3, cape=2, smear=[((30, 53), 31, 8, 310, 372, 0.2)]),
          F(hip=(28.6, 47.2), lean=12, feet=((19, 0), (38.6, 0)), grip=(37.6, 45), ang=30, front=23, back=12, hold=(0, 6), f=0, cape=0.6)]
    # overhead: drawn up tall, the oar high behind the head -> a straight chop into the ground
    O0 = dict(hip=(25, 44), lean=0, grip=(33, 33 - up), ang=72, front=25 - up, back=11, hold=(0, 6))
    O1 = dict(hip=(24, 43), lean=-8, feet=((19, 0), (30, 0.5)), grip=(28, 21 - up), ang=108, front=16, back=10, hold=(0, -6))
    O2 = dict(hip=(23.5, 43), lean=-14, feet=((19, 0), (31, 2.5)), grip=(24, 18.5 - up), ang=146, front=19, back=11, hold=(0, -7))
    ov_w = [B({}, hip=(25, 46), lean=10, nod=4, grip=(35 + up, 42), ang=86, f=0), B(O0, f=1), B(O1, hip=(24.4, 43.4), lean=-5, grip=(30, 25 - up), ang=92, hold=(0, -5), f=2), B(O1, f=3), B(O1, O2, 0.6, f=0), B(O2, f=1, eye="wide"),
            B(O2, hip=(22.6, 43.4), lean=-19, grip=(21.6, 19 - up), ang=156, feet=((19, 0), (32, 4)), cape=-1.5, f=2, eye="wide")]
    dripping = drops((52, 50, 2), (58, 46, 2), (63, 52, 2))
    ov = [F(hip=(27, 45), lean=15, feet=((19, 0), (37, 0)), grip=(40, 30), ang=36, front=23, back=10, hold=(0, -7), f=0, eye="wide", cape=2.5, smear=[((30, 34), 30, 30, 136, 38, 0.28)]),
          F(hip=(28, 49), lean=41, feet=((18, 0), (39, 0)), grip=(41, 51), ang=335, front=20.5, back=13, hold=(0, -7), f=1, eye="wide", cape=4, smear=[((29, 45), 33, 33, 78, -18, 0.24)], splash=3, extra=dripping),
          F(hip=(28, 50), lean=44, feet=((18, 0), (39, 0)), grip=(41, 52.4), ang=337, front=20.5, back=13, hold=(0, -7), f=2, eye="wide", cape=3, smear=[((29, 45), 33, 33, 24, -18, 0.12)], splash=2, extra=dripping),
          F(hip=(28, 49.5), lean=42, feet=((18, 0), (39, 0)), grip=(41, 51.4), ang=341, front=20.5, back=13, hold=(0, -7), f=3, cape=1, splash=1), F(hip=(28, 49.5), lean=40, feet=((18, 0), (39, 0)), grip=(41, 52), ang=338, front=20.5, back=13, hold=(0, -7), f=0, cape=0.4)]
    HAUL = dict(hip=(26.6, 47.4), lean=18, feet=((20, 0), (35, 0)), grip=(36, 45), ang=40, front=24, back=14, hold=(0, 6))
    settle = [B(HAUL, f=1, cape=1), B(HAUL, {}, 0.55, ang=70, f=2, cape=0.4), B({}, hip=(25, 45.8), lean=8, nod=3, f=3)]
    # recover: both hands stacked on the upright oar, bent over it
    lean_on = lambda b, n=0.0, **k: F(**dict(dict(hip=(24, 47 + b), lean=30 + b * 2, nod=22 + n, feet=((19, 0), (30, 0)), grip=(41, 41 + b), ang=82, front=25, back=20 - b, hold=(0, 3), eye="shut"), **k))  # noqa: E731
    wet = [drops((48, 44, 1)), drops((48, 49, 2)), drops((48, 57, 2)), None] if not master else [None] * 4
    rec = [lean_on(2.6, 4, f=0), lean_on(1.0, 0, f=1), lean_on(0.0, -3, f=2, extra=wet[0]), lean_on(1.0, 0, f=3, extra=wet[1]), lean_on(2.0, 3, f=0, extra=wet[2]), lean_on(1.0, 0, f=1), lean_on(0.0, -3, f=2),
           lean_on(0.6, -8, lean=24, f=3, eye="open"), B({}, hip=(25, 45.8), lean=12, nod=5, grip=(37, 42), ang=86, f=0)]
    rec_hit = [lean_on(0.6, -26, hip=(22.6, 47), lean=14, grip=(39.6, 41), ang=86, f=1, eye="x", cape=-1.5), lean_on(2.0, -6, f=2, eye="x")]
    flinch = [B({}, hip=(23, 46), lean=-18, nod=-10, feet=((20, 0), (31, 1)), grip=(33, 38), ang=58, front=24, back=14, hold=(0, 6), f=1, eye="x", cape=-1), B({}, hip=(23.8, 45.6), lean=-9, nod=-4, feet=((20, 0), (30, 0)), grip=(34, 41), ang=74, front=25, back=15, f=2, eye="x"),
              B({}, hip=(25, 45.8), lean=10, nod=6, f=3)]
    flat = dict(grip=(34, 60), ang=2, front=26, back=16, loose=True, eye="x", lamp=False)
    death = [F(hip=(22, 46), lean=-24, nod=-14, feet=((20, 0), (31, 2)), grip=(34, 36), ang=48, front=24, back=14, hold=(0, 6), f=0, eye="x", cape=-1.5), F(hip=(23, 48.6), lean=-6, nod=4, feet=((17, 0), (31, 0)), grip=(35.6, 42), ang=74, front=26, back=14, hold=(0, 5), f=1, eye="x"),
             F(hip=(24, 53), lean=8, nod=26, feet=((14, 0), (31, 0)), grip=(35, 47), ang=80, front=27, back=14, hold=(0, 3), f=1, eye="x"), F(hip=(24.6, 54.6), lean=22, nod=34, feet=((13, 0), (30, 0)), grip=(37, 52), ang=58, front=27, back=10, hold=(0, 2), f=2, eye="x")]
    # the coat empties: hood, sleeves and oar come down in a heap, and the water that was in it runs away over the boards
    sag = F(hip=(25, 57), lean=30, nod=24, feet=((13, 0), (30, 0)), f=2, **flat)
    heap = collapse(sag, ((44, 60, 0, 0, 0), (17, 60, -1, 0, 0), (23, 55, -2, 8, 1), (30, 48, 2, 30, 2), (37, 40, 5, 62, 1)), lights=((33, 30), (34, 21), (33, 11), (34, 2), (33, -6)), tag="ferry", times=(0.3, 0.6, 0.86, 1.0, 1.0))
    for k, (x0, x1) in enumerate(((16, 40), (8, 50), (0, 58), (-4, 62), (-5, 64))):
        if not master:
            heap[k].under(heap[k].rect(x0, 62, x1, 62), FOAM if k < 3 else SEA)
    death += heap
    rows = [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("sweep_windup", sw_w), ("sweep", sw), ("over_windup", ov_w), ("overhead", ov), ("settle", settle), ("recover", rec), ("recover_hit", rec_hit),
            ("flinch", flinch), ("death", death)]
    if master:
        st = dict(ang=90, front=28, back=19, lamp=False, grip=(37, 42), arm2=(37, 42))
        thw = [F(hip=(25, 45.6), lean=3, toss=((32, 38), 1), f=0, **st), F(hip=(24.5, 45), lean=-2, toss=((27, 33), 1), f=1, **st), F(hip=(24, 45), lean=-7, feet=((19, 0), (30, 0)), toss=((19.5, 29), 1), f=2, cape=0.6, **st),
               F(hip=(23.5, 45), lean=-12, feet=((18, 0), (30, 0)), toss=((13, 27), 1), f=3, cape=0.4, **st), F(hip=(22.5, 46), lean=-22, nod=8, feet=((17, 0), (31, 2)), toss=((8.5, 21), 2), f=2, eye="wide", **st),
               F(hip=(21.8, 46.4), lean=-26, nod=10, feet=((17, 0), (32, 3.6)), toss=((6, 22), 2), f=1, eye="wide", cape=-2, **st)]
        st = dict(ang=98, front=26, back=18, lamp=False, oar_behind=True, grip=(35, 43), arm2=(35, 43))
        th = [F(hip=(27, 46), lean=22, feet=((18, 1), (36, 0)), toss=((44, 24), 0), f=0, eye="wide", cape=3.4, smear=[((27, 34), 26, 23, 158, 26, 0.22, L_M)], **st), F(hip=(27.6, 46.4), lean=29, feet=((18, 2.4), (36.6, 0)), toss=((47, 32), 0), f=1, eye="wide", cape=3, smear=[((27, 34), 26, 23, 70, 4, 0.14, L_M)], **st),
              F(hip=(27.5, 46.5), lean=28, feet=((18, 2), (36, 0)), toss=((45, 38), 0), f=2, cape=2, **st), F(hip=(26.4, 46), lean=16, feet=((20, 0), (34, 0)), toss=((38, 40), 0), f=3, cape=0.8, **st)]
        rows += [("throw_windup", thw), ("throw", th)]
    return rows


def oarsman_frames():
    return _ferry_rows(False)


def ferrymaster_frames():
    return _ferry_rows(True)


# ---------------------------------------------------------------------------
# Brinechoir (48x48, ground): four clams on a barnacled stump with legs, singing round their pearls
# ---------------------------------------------------------------------------

def _clam(p, o, ang, s, op, eye="shut", sing=False, dull=False, kind="shell"):
    """A clam hinged at o, opening along ang (0 = right, 90 = up); s = size, op 0..1."""
    lean = 90 - ang
    sp = op * 40 if op > 0.15 else 0.0
    warm = {"shell": SHELL_R, "brass": BRASS_R, "flesh": FLESH_R}[kind]
    a, b = pol(o, ang + sp, s * 1.5), pol(o, ang - sp, s * 1.5)
    if op > 0.15:
        th = p.poly([o, a, pol(o, ang, s * 1.15), b])
        p.tone(th, WINE_R, 0.3)
    for sgn in (-1, 1):
        U, V = p.xf(o[0], o[1], lean + sgn * sp)
        U = U * sgn
        # a scalloped fan bulging outward
        r = np.hypot(U - s * 0.10, V - s * 0.86)
        th_ = np.arctan2(U, V + s * 0.35)
        edge = s * (0.98 + 0.06 * K.ncos(th_ * 11))
        m = (r <= edge) & (U >= -0.4) & (V > -0.8)
        p.tone(m, warm, 0.72 - 0.25 * (V < s * 0.4) + 0.2 * (V / (2 * s)) - 0.3 * (U / s) * (sgn < 0) - (0.2 if dull else 0))
        rib = m & (K.ncos(th_ * 11) < -0.55) & (V > s * 0.5)
        p.put(rib, warm[4 if sgn > 0 else 3])
        p.put(m & (V > s * 1.4) & (r > edge - 1.2), warm[6])
        if sp == 0 and sgn > 0:
            p.put(m & (U < 0.6) & (V > s * 0.3), warm[2])
    if op > 0.3:                                       # the pearl
        c = pol(o, ang, s * 0.95)
        rr = s * (0.24 + 0.16 * op)
        p.ring(p.ell(c[0], c[1], rr, rr))
        p.put(p.ell(c[0], c[1], rr, rr), L_M if not sing else L_C)
        p.put(p.ell(c[0] - 0.3, c[1] - 0.5, rr * 0.55, rr * 0.55), L_C if not sing else L_W)
    e = pol(o, ang - sp * 0.9 - 9, s * 0.95)            # one eye on the near valve
    if eye == "open":
        p.put(p.ell(e[0], e[1], 1.3, 1.3), OUT)
        p.dot(e[0], e[1], L_C)
    elif eye == "x":
        p.put(p.line((e[0] - 1, e[1] - 1), (e[0] + 1, e[1] + 1)) | p.line((e[0] - 1, e[1] + 1), (e[0] + 1, e[1] - 1)), OUT)
    else:
        p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])), OUT)


def _note(p, x, y, c=None):
    c = c or L_C
    p.put(p.line((x + 1, y - 4), (x + 1, y)) | p.line((x + 1, y - 4), (x + 3, y - 3)), c)
    p.put(p.ell(x, y, 1.5, 1.2), c)


def brinechoir(ph=0.0, walk=False, bob=0.0, ops=(0.1, 0.1, 0.1, 0.1), sway=0.0, eye="open", sing=False,
               light=None, sag=0.0, puff=0.0, notes=(), rays=0.0, spread=0.0, dull=False, lean=0.0, eyes=None, songs=None, tilt=None):
    p = roomy(64, 56, 8, 8)
    eyes = eyes or (eye,) * 4                          # (big, left, right, small in front)
    songs = songs or (sing,) * 4
    tl = tilt or (0, 0, 0, 0)
    cx, cy = 23.0 + lean, 35.5 + bob
    # legs
    for near in (False, True):
        for i, dx in enumerate((-8, -3, 4, 9)):
            q = ph + (0.5 if (i % 2) ^ near else 0.0)
            sx = 2.2 * K.cos(2 * math.pi * q) if walk else 0.0
            lift = max(0.0, K.sin(2 * math.pi * q)) * 2.4 if walk else 0.0
            o = 0 if near else 2
            hip = (cx + dx * 0.7 + o, cy + 2)
            foot = (cx + dx * 1.35 + sx + o, 46.2 - lift)
            knee = (hip[0] + dx * 0.55, cy + 2 + sag * 2 - 1)
            p.path([hip, knee, foot], 1.6, 0.8, BRASS_R if near else TAR_R)
    if rays:
        for k in range(7):
            a = 90 + (k - 3) * 24
            p.under(p.line(pol((cx, cy - 12), a, 15), pol((cx, cy - 12), a, 15 + rays * 5)), L_M if k % 2 else L_C)
    # clams, back to front
    S = sway
    _clam(p, (cx - 0.5, cy - 8 + sag * 6), 92 + S * 5 - sag * 10 + tl[0], 7.8, ops[0], eyes[0], songs[0], dull)
    _clam(p, (cx - 9.0, cy - 3 + sag * 2), 128 + S * 5 + sag * 34 + spread * 8 + tl[1], 5.4, ops[1], eyes[1], songs[1], dull, "flesh")
    _clam(p, (cx + 9.0, cy - 4.5 + sag * 2), 54 + S * 5 - sag * 34 - spread * 8 + tl[2], 5.6, ops[2], eyes[2], songs[2], dull, "brass")
    # stump: a barnacled rock hugged by a brass ring
    st = p.ell(cx, cy, 11.0, 5.6 - sag)
    p.tone(st, WINE_R, p.ball_t(cx, cy, 11, 6) + 0.12)
    U = p.grid()
    p.put(st & (np.abs(U[1] - cy - 1.6) < 1.0), BRASS_R[4])
    p.put(st & (np.abs(U[1] - cy - 1.0) < 0.5), BRASS_R[5])
    barnacle(p, cx - 6, cy - 1.5, 1.8, sing)
    barnacle(p, cx - 1.5, cy + 0.2, 1.5, sing)
    # the smallest one sits in front
    _clam(p, (cx + 7.0, cy + 1.0 + sag), 14 + S * 4 - sag * 20 + (10 if puff else 0) + tl[3], 4.8 + (1.0 if puff else 0), ops[3], eyes[3], songs[3], dull)
    for x, y, c in notes:
        _note(p, x, y, L_C if c else L_W)
    if puff > 0:
        for k in range(6):
            r = (2.6 - k * 0.2) * (0.6 + puff * 0.5)
            x, y = cx + 14 + puff * k * 1.5, cy - 5 + K.sin(k * 2.3) * (2 + puff * 2.4)
            if x + r < 54.5:
                p.put(p.ell(x, y, r, r * 0.85), (SHELL_R[6], FOAM, SHELL_R[5])[k % 3])
    return p.done(True, "brinechoir", light)


def brinechoir_frames():
    """How it moves: four of them, and no two in the same bar. Only for the song are they together, and it takes them a
    while to get there; whoever breaks in upon it has all four of them cross at once."""
    c = 0.12
    breath = lambda i, n: 0.5 - 0.5 * K.cos(2 * math.pi * i / n)  # noqa: E731
    one = lambda k, o, base=c: tuple(o if n == k else base for n in range(4))  # noqa: E731
    idle = [brinechoir(bob=breath(i, 8), sway=0.5 * K.sin(2 * math.pi * i / 8), ops=((c,) * 4, one(1, 0.22), one(1, 0.32), one(1, 0.2), one(3, 0.25), one(3, 0.32), one(2, 0.3), one(2, 0.2))[i]) for i in range(8)]
    # The little one has a tune of its own and can't keep it in. They let it get as far as four notes.
    up = ("open", "open", "open", "shut")
    look = [brinechoir(ops=one(3, 0.3)), brinechoir(bob=0.3, ops=one(3, 0.7), eyes=up, songs=(0, 0, 0, 1), tilt=(0, 0, 0, 12), notes=((40, 30, 1),)), brinechoir(bob=0.6, ops=one(3, 0.5), eyes=up, tilt=(0, 0, 0, 8), notes=((43, 24, 1),)),
            brinechoir(bob=0.3, ops=one(3, 0.8), eyes=up, songs=(0, 0, 0, 1), tilt=(0, 0, 4, 14), notes=((45, 17, 1), (40, 31, 0))), brinechoir(ops=one(3, 0.5), eyes=up, tilt=(-4, 0, 6, 8), notes=((43, 9, 1), (43, 25, 0))),
            brinechoir(bob=0.4, ops=one(3, 0.9), eyes=up, songs=(0, 0, 0, 1), tilt=(-8, 0, 4, 16), sway=0.3, notes=((45, 3, 1), (45, 18, 0))), brinechoir(bob=1.4, ops=(0.5, c, c, c), eyes=("shut", "open", "open", "open"), tilt=(-16, 0, -4, -6), sway=0.5, notes=((43, 11, 0),)),
            brinechoir(bob=0.9, ops=(c, c, c, 0.0), eyes=("open", "open", "open", "shut"), tilt=(-10, 0, 0, -10), notes=((45, 4, 0),)), brinechoir(bob=0.4, ops=(c, c, c, 0.0), eyes=("open", "open", "open", "shut"), tilt=(-3, 0, 0, -6)), brinechoir(ops=(c,) * 4)]
    walk = [brinechoir(i / 8, True, bob=-0.8 * abs(K.sin(2 * math.pi * i / 8)), sway=0.9 * K.sin(2 * math.pi * (i / 8 - 0.12)), ops=one(i // 2, 0.22)) for i in range(8)]
    turn = [mirrored(brinechoir(0.1, True, lean=-1.5, sway=1.2), 31), mirrored(brinechoir(0.35, True, bob=-0.5, lean=-3, sway=2.0, spread=-1.4, ops=(0.2,) * 4, eye="shut"), 31), brinechoir(0.6, True, bob=-0.5, lean=-3, sway=2.4, spread=-1.4, ops=(0.2,) * 4), brinechoir(0.85, True, lean=0.6, sway=-1.4)]
    notice = [brinechoir(bob=1.5, ops=(0.0,) * 4, eye="shut", sag=0.15), brinechoir(bob=-2.0, ops=(0.5, c, c, c), spread=0.8, tilt=(0, 10, -4, 10)), brinechoir(bob=-1.4, ops=(c, 0.5, 0.5, c), spread=0.6), brinechoir(bob=0.4, ops=one(3, 0.5), lean=0.6)]
    # One begins, another finds the note, and one by one they come in, until the whole stump is alight.
    chant = []
    order = (3, 1, 2, 0)
    for i in range(13):
        k = min(4, 1 + i // 2)
        beat = i % 2
        ops, songs, eyes = [c] * 4, [0] * 4, ["open"] * 4
        for n, who in enumerate(order[:k]):
            ops[who] = (0.45 + 0.035 * i) + (0.18 if (n + i) % 2 else 0.0)
            songs[who] = 1 if i > 5 + n else 0
            eyes[who] = "shut"
        nt = []
        for n in range(min(5, 1 + i // 2)):
            a = (-70 + n * 72 + i * 23) % 360
            nt.append((int(round(23 + 23 * K.cos(math.radians(a)))), int(round(13 + 12 * K.sin(math.radians(a)))), n % 2))
        late = i == 12
        chant.append(brinechoir(bob=-0.5 * beat - (1.0 if late else 0.07 * i), sway=(1.4 if beat else -1.4) * (1 - i / 16), ops=tuple(ops) if not late else (1.0, 0.95, 0.95, 0.95), eyes=tuple(eyes), songs=tuple(songs) if not late else (1,) * 4,
                                spread=i / 14, rays=0.0 if i < 10 else 0.2 * (i - 9), notes=tuple(q for q in nt if q[1] < 22 or abs(q[0] - 23) > 19)))
    sing = [brinechoir(bob=-2.4, eye="shut", sing=True, ops=(1.25,) * 4, spread=1.9, rays=1.5, notes=((1, 6, 0), (45, 6, 0), (23, -2, 1))), brinechoir(bob=-1.8, eye="shut", sing=True, ops=(1.15,) * 4, spread=1.6, rays=2.0, sway=0.5, notes=((-2, 2, 0), (47, 2, 0))),
            brinechoir(bob=-1.2, eye="shut", sing=True, ops=(1.1, 1.05, 1.05, 1.0), spread=1.3, rays=1.2, sway=-0.5, notes=((-3, -2, 1), (48, -2, 1))), brinechoir(bob=-0.8, eye="shut", sing=True, ops=(0.9, 0.85, 0.85, 0.8), spread=1.0, rays=0.6), brinechoir(bob=0, eye="shut", ops=(0.6, 0.5, 0.6, 0.5), spread=0.6),
            brinechoir(bob=0.8, eye="shut", ops=(0.3,) * 4, spread=0.2, sag=0.15)]
    puff_windup = [brinechoir(bob=0.5, lean=-0.6, ops=(c, c, c, 0.2), tilt=(0, 0, 0, -6)), brinechoir(bob=1, lean=-1.6, ops=(c, c, c, 0.0), sag=0.15, tilt=(4, 4, 8, -12)), brinechoir(bob=1.4, lean=-2.6, ops=(0.3, c, c, 0.0), sag=0.22, tilt=(8, 8, 14, -16), eyes=("open", "open", "open", "shut")),
                   brinechoir(bob=1.8, lean=-3.4, ops=(0.4, 0.3, 0.3, 0.0), sag=0.28, tilt=(12, 12, 20, -18), eyes=("open", "open", "open", "shut")), brinechoir(bob=2.0, lean=-4.2, ops=(0.5, 0.4, 0.4, 0.0), sag=0.3, tilt=(16, 14, 24, -20), eye="shut")]
    puff = [brinechoir(bob=-0.5, lean=3.0, ops=(0.4, 0.4, 0.4, 1.25), puff=0.45, eye="shut", tilt=(-10, -6, -14, 6)), brinechoir(bob=0, lean=2.2, ops=(0.35, 0.3, 0.3, 1.1), puff=0.85, eye="shut", tilt=(-8, -4, -10, 4)), brinechoir(bob=0, lean=1.0, ops=(0.3, 0.3, 0.3, 0.9), puff=1.25, eye="shut", tilt=(-4, 0, -4, 0)),
            brinechoir(bob=0.5, lean=0, ops=(c, c, c, 0.5), eyes=("open", "open", "open", "shut")), brinechoir(bob=0.8, lean=-0.4, ops=(c, c, c, 0.25), sag=0.1)]
    gasp = lambda b, sg, o, e="shut", **k: brinechoir(bob=b, sag=sg, ops=o, eye=e, dull=sg > 0.35, **k)  # noqa: E731
    recover = [gasp(1.8, 0.6, (0.4, 0.3, 0.4, 0.3)), gasp(1.2, 0.5, (0.3, 0.4, 0.3, 0.4)), gasp(1.6, 0.55, (0.4, 0.3, 0.4, 0.3)), gasp(1.1, 0.45, (0.3, 0.35, 0.3, 0.35)), gasp(1.0, 0.3, (c,) * 4), gasp(0.5, 0.1, (c,) * 4, "open")]
    hurt = [brinechoir(bob=1, lean=-3.6, sag=0.3, ops=(0.8, 0.7, 0.8, 0.7), eye="x", sway=4.0, tilt=(6, 20, -6, 14)), brinechoir(bob=0.6, lean=-2, sag=0.2, ops=(0.5, 0.4, 0.5, 0.4), eye="x", sway=2.2), brinechoir(bob=0.4, lean=0.4, ops=(0.0,) * 4, eye="shut", sway=-1.2)]
    hurt_back = [brinechoir(bob=1, lean=3.6, sag=0.3, ops=(0.8, 0.7, 0.8, 0.7), eye="x", sway=-4.0, tilt=(-6, 4, -20, -10)), brinechoir(bob=0.6, lean=2, sag=0.2, ops=(0.5, 0.4, 0.5, 0.4), eye="x", sway=-2.2), brinechoir(bob=0.4, lean=-0.4, ops=(0.0,) * 4, eye="shut", sway=1.2)]
    # They stop one after the other, as at the end of a piece. The big one holds its note longest.
    death = [brinechoir(bob=0, lean=-2.6, ops=(0.9, 0.8, 0.9, 0.8), eye="x", sway=3.4), brinechoir(bob=0.6, ops=(0.9, 0.7, 0.8, 0.0), eyes=("shut", "shut", "shut", "shut"), songs=(1, 1, 1, 0), sway=0.6, sag=0.15, notes=((8, 12, 1), (40, 9, 0))),
             brinechoir(bob=1.2, ops=(0.9, 0.0, 0.6, 0.0), eye="shut", songs=(1, 0, 1, 0), sag=0.3, notes=((40, 4, 1),)), brinechoir(bob=1.8, ops=(0.8, 0.0, 0.0, 0.0), eye="shut", songs=(1, 0, 0, 0), sag=0.45, notes=((32, 8, 0),)),
             brinechoir(bob=3, sag=0.6, ops=(0.0,) * 4, eye="shut", dull=True, light=(23, 14))]
    death += collapse(brinechoir(bob=4, sag=0.7, ops=(0.0,) * 4, eye="shut", dull=True), ((23, 42, 0, 0, 0), (22, 28, 1, 28, 7), (12, 33, -5, -70, 0), (35, 32, 5, 64, 0), (32, 41, 3, 25, 0)),
                      lights=((24, 8), (23, 1), (24, -6), (23, -12)), times=(0.4, 0.78, 1.0, 1.0))
    return [("idle", idle), ("idle_look", look), ("walk", walk), ("turn", turn), ("notice", notice), ("chant", chant), ("sing", sing), ("puff_windup", puff_windup), ("puff", puff), ("recover", recover), ("hurt", hurt), ("hurt_back", hurt_back),
            ("death", death)]


# ---------------------------------------------------------------------------
# The Falselight (192x160 boss, ground): a hermit leviathan wearing a drowned lighthouse
# ---------------------------------------------------------------------------
#
# Back to front: far legs, far claw, the tower (or, in phase 3, the soft abdomen dragging the
# broken stump), the carapace with its crust of rock, near legs, face and eye stalks, the great
# near claw. Phases: 1 the lighthouse whole and upright; 2 cracked and crooked, the dome half
# gone, light leaking from every joint; 3 the tower snapped: only a stump full of hoarded
# lights drags behind, and the lamp itself is held up in the far claw.

FW, FH = 192, 160
FG = 159.2                       # sole height
OX = OY = 0                      # where the old cell lies in a larger one (redraw/afterlit_falselight.py)
LEG_R = COAT_R


def _tube(p, pts, r0, r1, rmp, outline=True):
    n = len(pts) - 1
    rs = [r0 + (r1 - r0) * i / n for i in range(n + 1)]
    ms = [p.taper(a, b, rs[i], rs[i + 1]) for i, (a, b) in enumerate(zip(pts, pts[1:]))]
    al = np.zeros_like(ms[0])
    for m in ms:
        al |= m
    if outline:
        p.ring(al)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        p.limb(a, b, rs[i], rs[i + 1], rmp, outline=False)
    return al


def _great_claw(p, sh, wr, ang, op, s, rmp=SHELL_R, tip=WINE_R, bend=1, bias=0.0):
    """Arm from sh to the wrist wr (two bulging joints), then the crusher, pointing along ang."""
    el = ik(sh, wr, 19, 19, bend)
    k = min(1.05, s / 13.0)
    arm = LEG_R if bias > -0.1 else dim(LEG_R)
    p.segment(sh, el, (3.6 * k, 5.2 * k, 5.6 * k, 4.2 * k), arm, 1.0 * bend, bias)
    p.segment(el, wr, (3.8 * k, 5.8 * k, 5.4 * k, 4.0 * k), arm, -1.0 * bend, bias)
    _knee(p, el, math.degrees(math.atan2(el[1] - sh[1], el[0] - sh[0])), 4.6 * k, rmp, bias)
    claw_shape(p, wr, ang, s, op, rmp, tip, bias=bias)


def _knee(p, at_, deg, r, rmp, bias=0.0):
    """A horny cap over a joint with one blunt spike."""
    m = p.blob(K.xform([(-1.0, 0.75), (-1.15, -0.35), (-0.55, -1.05), (0.1, -1.0), (0.5, -1.75), (0.85, -0.8), (1.15, 0.0), (0.7, 0.8), (-0.2, 0.55)],
                       at_, deg, r, r))
    p.form(m, rmp, bias + 0.04)


def _rock(p, x, y, rx, ry, k, rmp=WINE_R, crust=True, cut_=None):
    """A faceted lump of coral rock with salt lying on its top planes."""
    pts = []
    for i in range(7):
        a = i / 7 * 2 * math.pi + 0.35 * (R.hash01(k, i, 5) - 0.5)
        q = 0.86 + 0.26 * R.hash01(k, i, 9)
        pts.append((x + rx * q * K.cos(a), y + ry * q * K.sin(a)))
    m = p.poly(pts)
    if cut_ is not None:
        m &= cut_
    p.form(m, rmp, 0.0, radius=min(rx, ry) * 0.55)
    a, b, c = pts[k % 7], (x + rx * 0.1, y - ry * 0.05), pts[(k + 3) % 7]
    p.put((p.line(a, b) | p.line(b, c)) & R.erode(m), rmp[3])
    if crust:
        top = m & (~R.shift(m, 0, 2) | (~R.shift(m, 0, 4) & (R.grid(p.w, p.h)[0] > x - rx * 0.3)))
        p.put(top, SHELL_R[5])
        p.put(top & R.shift(m, 0, 1) & ~R.shift(top, 0, -1), SHELL_R[4])
    return m


def _brick(p, x, y, r, k):
    """A tumbling block of the tower."""
    a = k * 1.1
    pts = [(x + r * K.cos(a + q) * (1.25 if i % 2 else 1), y + r * K.sin(a + q)) for i, q in
           enumerate((0.5, 2.2, 3.6, 5.3))]
    p.tone(p.poly(pts), SHELL_R if k % 3 else WINE_R, p.ball_t(x, y, r, r))


def _masonry(p, o, lean, v0, v1, w0, w1, stripes, jag=None, cut=None):
    """The tapering tower wall in local coordinates; returns (mask, U, V, W)."""
    U, V = p.xf(o[0], o[1], lean)
    W = w0 + (w1 - w0) * np.clip((V - v0) / (v1 - v0), 0, 1)
    top = v1 if jag is None else v1 + np.interp(U, *jag)
    m = (V >= v0) & (V <= top) & (np.abs(U) <= W)
    if cut is not None:
        m &= ~cut(U, V)
    p.ring(m)
    q = U / W
    t = 0.54 + 0.44 * K.nsin(np.clip(q, -1, 1) * 1.35)
    row = np.floor(V / 5.0)
    ub = np.arcsin(np.clip(q, -1, 1)) * 4.2 + 0.5 * (row % 2)
    t = t + K.nsin(np.floor(ub) * 5.3 + row * 9.1) * 0.05
    p.tone(m, SHELL_R, t, outline=False)
    for a, b in stripes:
        p.tone(m & (V >= a) & (V < b), WINE_R, t * 0.75 + 0.2, outline=False)
    joint = m & (((V / 5.0) % 1 < 0.2) | ((ub % 1) < 0.10))
    st = np.zeros_like(m)
    for a, b in stripes:
        st |= (V >= a) & (V < b)
    p.put(joint & ~st & (t > 0.4), SHELL_R[4])
    p.put(joint & ~st & (t <= 0.4), SHELL_R[2])
    p.put(joint & st, WINE_R[3])
    return m, U, V, W


def _crack(p, o, lean, pts, m, col, wide=True):
    loc = lambda u, v: (o[0] + u * K.cos(math.radians(lean)) + v * K.sin(math.radians(lean)),  # noqa: E731
                        o[1] + u * K.sin(math.radians(lean)) - v * K.cos(math.radians(lean)))
    ln = np.zeros_like(m)
    for a, b in zip(pts, pts[1:]):
        ln |= p.line(loc(*a), loc(*b))
    if wide:
        p.put(R.dilate(ln) & m, OUT)
    p.put(ln & m, col)


def _rays(p, c, r0, r1, n, rot, cols=(L_C, L_M)):
    for k in range(n):
        a = rot + k * 360 / n
        rr = r1 * (1.0 if k % 2 == 0 else 0.66)
        p.under(p.line(pol(c, a, r0), pol(c, a, rr)), cols[k % 2])


def _tower(p, o, lean, phase, lit, f, lift=0.0, flare=0.0, hot=False, glowing=0.0):
    """Lighthouse standing at o (local v up). lit: 0 dead .. 1 blazing; lift: dome raised off the
    lamp; glowing: barnacles on it lit (the lob telegraph). Returns the lamp centre."""
    loc = lambda u, v: (o[0] + u * K.cos(math.radians(lean)) + v * K.sin(math.radians(lean)),  # noqa: E731
                        o[1] + u * K.sin(math.radians(lean)) - v * K.cos(math.radians(lean)))
    lamp = loc(0, 70)
    if flare > 0:
        _rays(p, lamp, 13, 15 + flare * 13, 16, f * 11)
    cut = None
    if phase == 2:
        cut = lambda U, V: ((U < -3.5 - np.abs(V - 39) * 0.55 + 2.4 * K.nsin(V * 1.3)) & (V > 27) & (V < 52)) | \
                           ((U > 8.5 + np.abs(V - 19) * 0.5 + 1.2 * K.nsin(V * 1.7)) & (V > 11) & (V < 27))  # noqa: E731
        IU, IV = p.xf(o[0], o[1], lean)
        ins = (IV > 8) & (IV < 55) & (np.abs(IU) < 14.5 - IV * 0.09)
        p.ring(ins)
        p.tone(ins, GLOW_R, 0.5 + 0.03 * IU + 0.16 * K.nsin(IV * 0.5 + f * 1.57), outline=False)
    m, U, V, W = _masonry(p, o, lean, -4, 58, 18.5, 11.5, ((10, 22), (34, 46)), cut=cut)
    # windows, arched, and a door the sea has silted up
    for wu, wv in ((2, 28), (3, 50)):
        win = ((np.abs(U - wu) < 2.2) & (V > wv - 3) & (V < wv + 2)) | ((U - wu) ** 2 + (V - wv - 2) ** 2 < 4.8)
        p.put(R.dilate(win), SHELL_R[2])
        p.put(win, OUT if lit < 0.2 else (L_D if phase == 1 else L_C))
        if phase == 1 and lit >= 0.2:
            p.put(win & (V < wv + 1) & (V > wv - 2) & (np.abs(U - wu) < 1.2), L_M)
    if phase == 2:
        c = L_C if f % 2 else L_W
        _crack(p, o, lean, [(-2, 58), (-5, 50), (-1, 44), (-6, 36), (-2, 28), (-7, 18), (-4, 8)], m, c)
        _crack(p, o, lean, [(-1, 44), (5, 40), (3, 34), (9, 26)], m, L_C)
        _crack(p, o, lean, [(-2, 28), (4, 20), (3, 12)], m, L_M)
    # barnacles and weed
    for i, (u, v, r) in enumerate(((-11, 8, 3.2), (-7, 12, 2.4), (-12, 15, 2.2), (10, 6, 3.0), (12, 12, 2.0), (9, 33, 2.2),
                                   (-8, 27, 2.4), (6, 45, 1.8))):
        x, y = loc(u, v)
        barnacle(p, x, y, r, glowing > 0)
        if glowing > 0:
            p.put(p.ell(x, y, r * 0.55 * glowing + 0.4, r * 0.55 * glowing + 0.3), L_C if glowing < 0.8 else L_W)
    for i, (u, v, ln) in enumerate(((-9, 56, 14), (-3, 56, 9), (8, 56, 12))):
        a, w = loc(u, v), 1.5 * K.sin(f * 1.4 + i)
        _pts = [(a[0] + w * (j / 4) ** 2, a[1] + ln * j / 4) for j in range(5)]
        for q, r_ in zip(_pts, _pts[1:]):
            p.put(p.cap(q, r_, 0.8) & m, SEA if i % 2 else BRASS_R[4])
    # gallery
    gl = (V > 57.5) & (V < 61.5) & (np.abs(U) < 15.5)
    rail = (V >= 61.5) & (V < 66.5) & (np.abs(U) < 15) & ((np.abs((U + 15) % 5 - 2.5) > 1.9) | (V > 65.3))
    if phase == 2:
        gl &= U > -9 + (V - 58)
        rail &= U > -5
    # lantern room
    glass = (V > 61) & (V < 79) & (np.abs(U) < 9)
    p.put(R.dilate(glass | gl) & ~(glass | gl), OUT)
    p.put(glass, (hx("18302a"), L_D, L_M)[0 if lit < 0.2 else (1 if lit < 0.6 else 2)])
    rr = 3.0 + lit * 4.5 + flare * 1.5
    if lit >= 0.1:
        g = lambda k: ((U / (rr * k)) ** 2 + ((V - 70) / (rr * k * 1.15)) ** 2 < 1) & glass  # noqa: E731
        p.put(g(1.25), L_M if lit >= 0.2 else L_D)
        p.put(g(0.9), L_C if lit >= 0.2 else L_M)
        p.put(g(0.55), L_W if lit >= 0.4 else L_M)
    for k, u in enumerate((-8.4, -3, 3, 8.4)):
        if phase == 2 and k == 2:
            continue
        p.put(glass & (np.abs(U - u) < 0.75), BRASS_R[3 if u < 0 else 5])
    p.tone(gl, BRASS_R, 0.5 + 0.03 * U + 0.1 * (V - 59), outline=False)
    p.put(rail & (V < 65.3), BRASS_R[3])
    p.put(rail & (V >= 65.3), BRASS_R[6])
    # dome (lifts right off the lamp when it bares it)
    DU, DV = U, V - 79 - lift * 7
    if phase == 2:
        DU, DV = p.xf(*loc(1, 79 + lift * 7), lean - 13)
    dome = (DV > -0.5) & (((DU / 10.5) ** 2 + (DV / 10.5) ** 2 < 1) | ((np.abs(DU) < 12) & (DV < 1.8)) | ((np.abs(DU) < 1.3) & (DV < 14.5)) |
                          ((DU ** 2 + (DV - 13.5) ** 2) < 5))
    if phase == 2:
        dome &= ~((DU < 1.0 - (DV > 4) * 2.5 + (DV > 7) * 3) & (DV > 1.8)) & (DV < 10)
    if lift > 0:
        for u in (-8, 8):
            p.put(p.line(loc(u, 78), loc(u, 80 + lift * 7)), BRASS_R[4])
    p.tone(dome, BRASS_R, 0.5 + 0.045 * DU + 0.028 * (DV - 3))
    p.put(dome & (DV < 1.8), BRASS_R[6])
    p.put(dome & (np.abs(DU + 4) < 0.5) & (DV > 2) & (DV < 9), BRASS_R[2])
    p.put(dome & (np.abs(DU - 3.5) < 0.5) & (DV > 2) & (DV < 9), BRASS_R[3])
    if flare > 0:
        p.put(p.ell(lamp[0], lamp[1], 6 + flare * 3, 6 + flare * 3), L_C)
        p.put(p.ell(lamp[0], lamp[1], 4.5 + flare * 2.4, 4.5 + flare * 2.4), L_W)
    return lamp


def _stump(p, o, lean, f, lit=0.7, cracked=0, h=31):
    """What is left of the tower in phase 3: a jagged ring of wall, full of hoarded lights."""
    jag = ([-17, -13, -9, -5, -1, 3, 7, 11, 16], [2, 7, 0, 5, -5, 1, 6, -3, 3])
    loc = lambda u, v: (o[0] + u * K.cos(math.radians(lean)) + v * K.sin(math.radians(lean)),  # noqa: E731
                        o[1] + u * K.sin(math.radians(lean)) - v * K.cos(math.radians(lean)))
    d = h - 31
    c = loc(0, 35 + d)
    # the inside of the far wall, and the lights in it
    ins = p.poly([loc(u, v + d) for u, v in ((-14, 26), (-14, 39), (-9, 36), (-3, 41), (3, 36), (8, 41), (14, 38), (14, 26))])
    p.tone(ins, WINE_R, 0.3)
    if lit > 0:
        p.put(p.ell(c[0], c[1], 9 * lit + 2, 6 * lit + 1) & ins, L_M)
        for k in range(4):
            q = loc(-9 + k * 6, 35 + d + 2.6 * K.sin(f * 1.5 + k * 1.9))
            p.put(p.ell(q[0], q[1], 2.4, 2.4), L_C)
            p.put(p.ell(q[0], q[1], 1.2, 1.2), L_W)
    m, U, V, W = _masonry(p, o, lean, -2, h, 18, 15, ((10, 22),), jag=jag)
    win = ((np.abs(U - 3) < 2.2) & (V > 23) & (V < 27)) | ((U - 3) ** 2 + (V - 27) ** 2 < 4.8)
    p.put(R.dilate(win) & m, SHELL_R[2])
    p.put(win & m, L_C if lit > 0 else OUT)
    _crack(p, o, lean, [(-6, 34), (-9, 26), (-5, 18), (-9, 8), (-7, 0)], m, L_C if lit > 0 else OUT)
    if cracked:
        _crack(p, o, lean, [(8, 32), (10, 24), (5, 16), (9, 8), (6, 0)], m, L_W)
        _crack(p, o, lean, [(-5, 18), (0, 14), (5, 16)], m, L_W)
    for u, v, r in ((-12, 7, 3.0), (-9, 3, 2.4), (12, 5, 2.6), (13, 11, 2.0)):
        barnacle(p, *loc(u, v), r)
    return c


def _held_lamp(p, c, lit, f, flare=0.0):
    """The lamp torn out of the lighthouse: lens and brass cage."""
    if flare > 0:
        _rays(p, c, 12, 14 + flare * 13, 16, f * 11)
    p.ball(c[0], c[1], 9.6, 9.6, BRASS_R)
    p.put(p.ell(c[0], c[1], 7.6, 7.6), L_M if lit > 0.2 else L_D)
    if lit > 0.2:
        p.put(p.ell(c[0], c[1], 5.8 + flare, 5.8 + flare), L_C)
        p.put(p.ell(c[0], c[1], 3.6 + flare * 1.6 + 0.4 * (f % 2), 3.6 + flare * 1.6 + 0.4 * (f % 2)), L_W)
    if flare < 0.6:
        for d in (-4.2, 4.2):
            p.put(p.line((c[0] + d, c[1] - 7), (c[0] + d, c[1] + 7)), BRASS_R[3])
    p.tone(p.rect(c[0] - 6, c[1] - 12, c[0] + 5, c[1] - 9) | p.rect(c[0] - 2, c[1] - 15, c[0] + 1, c[1] - 12), BRASS_R, 0.75)
    p.tone(p.rect(c[0] - 6, c[1] + 8, c[0] + 5, c[1] + 11), BRASS_R, 0.45)


def _column(p, cx, cy, amt, f):
    """Hoarded light standing up out of the broken tower, four flat tones wide."""
    X, Y = R.grid(p.w, p.h)
    for k, (w, c) in enumerate(((13, L_D), (10, L_M), (6, L_C), (2.6, L_W))):
        ww = w * amt * (0.78 + 0.22 * K.nsin(Y * 0.16 + f * 2 + k * 0.5))
        p.put((np.abs(X - cx - 2 * K.nsin(Y * 0.05 + f)) < ww) & (Y < cy + 8) & (Y > 2), c)


def _lights(p, spots):
    """Freed drowned lights, each with a short tail."""
    for x, y in spots:
        if 5 < x < p.w - 5 and 5 < y < p.h - 12:
            tail = p.taper((x, y + 3), (x + K.sin(y) * 1.5, y + 11), 1.6, 0.6)
            p.under(tail, L_D)
            p.put(p.ell(x, y, 3.0, 3.4), L_M)
            p.put(p.ell(x, y, 2.1, 2.5), L_C)
            p.put(p.ell(x, y - 0.5, 1.2, 1.4), L_W)


LAMPS = {}         # (phase, pose) -> lamp centre of the first frame, for the manifest


def falselight(phase=1, pose="idle", f=0, ph=None, crouch=0.0, dx=0.0, rear=0.0, lean=None, claw=None, far=None, mouth=0.0,
               lit=None, flare=0.0, lift=0.0, eye="open", glowing=0.0, legs="stand", water=0.0, motes=0.0, streak=False,
               dust=0.0, lamp=None, chunks=0.0, stump=None, souls=(), column=0.0, cracked=0, abdomen=True,
               no_lamp=False, rest=0.0, held_flare=None,
               stump_h=31):
    """claw: near claw (x, y, ang, open) relative to the body; far: the same for the far claw;
    rear: degrees the front of the body is lifted; lamp: where the far claw holds the lamp (phase 3)."""
    p = Q(FW, FH)
    p3 = phase >= 3
    lit = ((0.45, 0.75, 1.0)[phase - 1]) if lit is None else lit
    lean = ((-7, -13, -46)[phase - 1]) if lean is None else lean
    bx, by = 98.0 + dx + OX, (112.0 if not p3 else 108.0) + crouch + rest * 28 + OY
    a = math.radians(-rear)
    at = lambda u, v: (bx + u * K.cos(a) - v * K.sin(a), by + u * K.sin(a) + v * K.cos(a))  # noqa: E731
    if column > 0:                       # the light let go: a column standing out of the stump
        _column(p, *at(-31 - (stump_h + 1) * 0.72, -(stump_h + 1) * 0.70), column, f)
    # legs: three pairs, knees above the hips
    def leg(i, u, near):
        q = (0 if ph is None else ph) + (i % 2) * 0.5 + (0.5 if near else 0)
        sx = lf = 0.0
        if legs == "walk":
            sx, lf = 7.5 * K.cos(2 * math.pi * q), max(0.0, K.sin(2 * math.pi * q)) * 7
        elif legs == "run":
            sx, lf = 13 * K.cos(2 * math.pi * q), max(0.0, K.sin(2 * math.pi * q)) * 12
        spread = 1.0 + crouch * 0.012 + (0.10 if p3 else 0)
        if legs == "bunch":
            spread *= 0.72
        if legs == "buckle":
            spread *= 1.1
        hip = at(u * 0.62 + (0 if near else 5), 6)
        fo = (bx + u * 1.42 * spread + sx + (0 if near else 9), FG - 2.6 - lf)
        kn = (hip[0] * 0.38 + fo[0] * 0.62 + (4 if u > 0 else -4), min(hip[1], by + 6) - (13 if not p3 else 19) + crouch * 0.25 -
              lf * 0.8 + (14 if legs == "buckle" else 0))
        rm = LEG_R if near else dim(LEG_R)
        w = 1.0 if near else 0.84
        bi = 0.0 if near else -0.16
        side = 1 if u > 0 else -1
        sh = SHELL_R if near else dim(SHELL_R)
        an = (fo[0] * 0.70 + kn[0] * 0.30, fo[1] * 0.70 + kn[1] * 0.30)
        an = (an[0] + side * 1.2, an[1])
        p.segment(hip, kn, (3.6 * w, 5.8 * w, 6.0 * w, 3.8 * w), rm, 1.6 * side, bi)
        p.segment(kn, an, (3.8 * w, 5.0 * w, 3.8 * w, 2.6 * w), rm, 1.0 * side, bi)
        p.segment(an, (fo[0], fo[1] + 1.0), (3.4 * w, 3.6 * w, 2.4 * w, 0.5), sh, 1.5 * side, bi)
        _knee(p, kn, 12 * side, 4.8 * w, sh, bi)
    lg = (-42, -24, 18)
    if rest < 0.5:
        for i, u in enumerate(lg):
            leg(i, u, False)
    # far claw (in phase 3 it holds the lamp up)
    sh2 = at(22, -4)
    lamp_c = None
    if p3 and not no_lamp:
        lx, ly = lamp or (6, -62)
        lamp_c = at(lx, ly)
        wr = (lamp_c[0] + 1, lamp_c[1] + 24)
        el = ik(sh2, wr, 21, 21, -1)
        p.segment(sh2, el, (3.6, 5.4, 5.2, 3.8), LEG_R, -1.0)
        p.segment(el, wr, (3.8, 5.4, 4.8, 3.6), LEG_R, 1.0)
        _knee(p, el, 200, 4.6, SHELL_R)
        for k in (-1, 1):                              # two fingers cradle it
            q = lambda *v: [(wr[0] + k * x, wr[1] + y) for x, y in v]  # noqa: E731
            m = p.blob(q((-2, 4), (6, 3), (12.5, -3), (15.5, -11), (13.5, -20), (9, -26), (9.6, -19), (10.4, -12), (7.5, -7), (2, -5), (-2, -3)))
            p.form(m, SHELL_R, 0.04 if k > 0 else -0.05)
            tpp = q((9.4, -24))[0]
            p.tone(m & p.ell(tpp[0], tpp[1], 3.6, 4.6), WINE_R, 0.66, outline=False)
        _held_lamp(p, lamp_c, lit, f, flare if held_flare is None else held_flare)
    elif rest < 0.5:
        u, v, ag, op = far or (46, 2, 12, 0.25)
        _great_claw(p, sh2, at(u, v), ag + rear, op, 8.5, dim(SHELL_R), bias=-0.08)
    # the shell
    if not p3:
        to = at(-14, -4 + rest * 2)
        lamp_c = _tower(p, to, lean, phase, lit, f, lift, flare, glowing=glowing)
    elif abdomen:
        o = at(-31, 0) if stump is None else at(stump[0], stump[1])
        _stump(p, o, lean, f, 0.0 if no_lamp and column == 0 and not cracked else 0.8, cracked, stump_h)
        # soft, segmented abdomen, curling out of the broken shell
        pts = bez(at(-2, 2), at(-12, -4), at(-22, 2), (o[0] + 4, o[1] + 2), 8)
        al = np.zeros((FH, FW), bool)
        for k in (0, 2, 4, 6, 8):                      # five soft folds, each its own bulge
            q = pts[k]
            m = p.blob([(q[0] - 7, q[1] + 12), (q[0] - 8, q[1] - 6), (q[0] - 2, q[1] - 14 + k * 0.3), (q[0] + 7, q[1] - 10),
                        (q[0] + 8, q[1] + 6), (q[0] + 3, q[1] + 13)])
            p.form(m, FLESH_R, -0.02)
            al |= m
    # carapace: a broad ridged shield, crusted with the rock it slept in
    if rest >= 0.5:
        floor = p.rect(0, 0, FW - 1, 158)
        mound = p.blob([(34, 160), (38, 150), (50, 143), (62, 137), (76, 134), (92, 132.5), (108, 134), (122, 139), (136, 141),
                        (147, 147), (153, 160), (92, 172)]) & floor
        X, Y = R.grid(FW, FH)
        p.form(mound, WINE_R, -0.06, radius=11)
        for a, b, c_ in (((52, 143), (60, 150), (56, 158)), ((84, 134), (92, 142), (86, 150)), ((112, 136), (106, 143), (112, 148)),
                         ((134, 142), (140, 149), (137, 158))):
            p.put((p.line(a, b) | p.line(b, c_)) & mound, WINE_R[2])
            p.put(R.shift(p.line(a, b) | p.line(b, c_), 1, 0) & mound, WINE_R[5])
        top = mound & (~R.shift(mound, 0, 2) | (~R.shift(mound, 0, 5) & (K.nsin(X * 0.33) + K.nsin(X * 0.13) > 0.3)))
        p.put(top, SHELL_R[5])
        p.put(top & ~R.shift(top, 0, -1), SHELL_R[4])
        # what might be boulders are folded knees and a shut claw
        for k, (x, y, rx, ry) in enumerate(((54, 152, 11, 8), (72, 154, 10, 7), (92, 155, 8, 5))):
            _rock(p, x, y, rx, ry, k + 2, SHELL_R, False, floor)
        n0 = p.rgba.copy()
        claw_shape(p, (104, 154), -6, 13.0, 0.0, SHELL_R, None, bias=-0.04)
        p.rgba[159] = n0[159]
        for x, y, r in ((92, 145, 3), (98, 147, 2.4), (87, 149, 2.2), (138, 146, 2.6), (44, 152, 2.4)):
            barnacle(p, x, y, r)
        # the eyes, shut to a slit: one lit pixel-pair when it breathes in
        for x in (134, 143):
            p.put(p.line((x, 151), (x + 4, 151)), OUT)
            if eye == "peek":
                p.put(p.line((x + 1, 151), (x + 3, 151)), L_D)
        for k, x in enumerate((70, 104, 150)):
            w = (0, 1, 1, 0)[(f + k) % 4]
            p.put(p.line((x, 139 + k * 3), (x - w, 133 + k * 3)) | p.line((x - w, 133 + k * 3), (x + w, 128 + k * 3)), BRASS_R[4])
        lp = lamp_c
        LAMPS.setdefault((phase, pose), lp)
        return p.done(True, "falselight")
    L_ = lambda *v: [at(x, y) for x, y in v]  # noqa: E731
    w = 1.0 if not p3 else 0.86
    under = p.blob(L_((-30 * w, 1), (-25 * w, 13), (-8, 19), (14, 18.5), (32, 15), (42, 6), (36, -2), (0, -4)))
    p.form(under, LEG_R, -0.10, radius=9)
    for u in (-14, 0, 14):                             # belly plates
        a_, b_, c_ = L_((u - 3, 6), (u, 13), (u + 4, 18))
        ln = p.line(a_, b_) | p.line(b_, c_)
        p.put(ln & under, LEG_R[2])
        p.put(R.shift(ln, 1, 0) & under, LEG_R[5])
    # four overlapping back plates, the front one a brow over the face
    plates = (((-36 * w, 5), (-37 * w, -3), (-30 * w, -11), (-20 * w, -14), (-14 * w, -6), (-15 * w, 6), (-25 * w, 9)),
              ((-24 * w, 8), (-24 * w, -5), (-17 * w, -14), (-5, -16.5), (2, -8), (0, 6), (-10, 10.5)),
              ((-8, 9.5), (-9, -5), (-2, -15), (11, -16.5), (18, -8), (16, 5), (5, 10)),
              ((8, 8), (8, -5), (14, -14), (26, -13), (36, -8.5), (44, -0.5), (40, 3.5), (30, 2.0), (20, 7)))
    for i, pl in enumerate(plates):
        m = p.form(p.blob(L_(*pl)), SHELL_R, 0.02 * i, radius=9)
        p.put(m & ~R.shift(m, 0, -1), SHELL_R[2])
    for a_, b_ in (((28, -9), (33, -5)), ((-3, -9), (-1, -2)), ((-1, -2), (-3, 3)), ((20, -6), (23, 0)), ((-20, -6), (-18, 1))):
        p.put(p.line(at(*a_), at(*b_)), SHELL_R[3])
    for u, v, r in ((37, -6.5, 1.0), (28, -11.5, 1.2)):  # brow horns
        p.form(p.poly(L_((u - 4 * r, v + 2.5), (u - 0.5, v - 6.5 * r), (u + 1.2, v - 5.5 * r), (u + 3.6 * r, v + 3))), SHELL_R, 0.10)
    if not p3:                                         # rock crust gripping the foot of the tower
        for k, (u, v, rx, ry) in enumerate(((-35, -7, 8, 6), (1, -12, 8, 6), (-27, -12, 10, 8), (-8, -14, 10, 8), (-18, -10, 9, 6.5))):
            x, y = at(u, v)
            _rock(p, x, y, rx, ry, k + 3)
    else:
        for u, v, r in ((-20, -12, 0.8), (-7, -15, 1.0), (9, -15.5, 1.15)):     # spines, now that it is bare
            p.form(p.poly(L_((u - 4.5 * r, v + 4), (u - 6 * r, v - 8 * r), (u - 4 * r, v - 8 * r), (u + 5 * r, v + 3))), SHELL_R, 0.12)
    for u, v, r in ((18, -9, 2.6), (13, -7, 2.0), (30, -4, 2.0)):
        barnacle(p, *at(u, v), r)
    # antennae
    for k, (l, h) in enumerate(((34, 26), (30, 15)) if pose != "still" else ()):
        w = K.sin(f * 1.3 + k) * 3
        r_ = at(38, -4 + k * 3)
        pts = bez(r_, (r_[0] + 10, r_[1] - h * 0.8), (r_[0] + l * 0.8, r_[1] - h + w), (r_[0] + l, r_[1] - h * 0.4 + w), 10)
        for q, z in zip(pts, pts[1:]):
            p.put(p.cap(q, z, 0.75), FLESH_R[4] if k == 0 else FLESH_R[3])
    # face: mouth parts, then the eye stalks
    mo = at(36, 9)
    p.tone(p.ell(mo[0], mo[1], 8.5, 7.0 + mouth * 3), LEG_R, p.ball_t(mo[0], mo[1], 9, 8) - 0.05)
    if mouth > 0:
        g = p.ell(mo[0] + 2, mo[1] + mouth, 5.5, 2.0 + mouth * 5.5)
        p.put(R.dilate(g), OUT)
        p.put(g, WINE_R[3])
        p.put(p.ell(mo[0] + 1, mo[1] + 2 + mouth, 3, 1 + mouth * 3), WINE_R[5])
        for k in range(4):
            p.put(p.line((mo[0] - 2 + k * 2.6, mo[1] - 1 - mouth * 4.5), (mo[0] - 2 + k * 2.6, mo[1] - mouth * 2.2)), SHELL_R[6])
    for k in range(3):                                 # feelers over the mouth
        x = mo[0] - 3 + k * 4
        p.limb((x, mo[1] + 1 + mouth * 4), (x + 2 + K.sin(f * 1.6 + k) * 1.2, mo[1] + 8 + mouth * 4), 1.7, 0.9, SHELL_R)
    for k, (u, h) in enumerate(((22, 15), (32, 12))):
        b_ = at(u, -8 if k == 0 else -5)
        up = 0.45 if eye == "x" else 1.0
        e = (b_[0] + 5 + rear * 0.05, b_[1] - h * up + (3 if eye == "angry" else 0))
        _tube(p, [b_, e], 2.8, 2.2, LEG_R)
        r = 4.4 if phase < 3 else 4.8
        ex, ey = math.floor(e[0]) + 0.5, math.floor(e[1]) + 0.5
        if eye == "x":
            p.ball(ex, ey, r, r, SHELL_R)
            p.put(p.line((ex - 2, ey - 2), (ex + 2, ey + 2)) | p.line((ex - 2, ey + 2), (ex + 2, ey - 2)), OUT)
            continue
        m = p.ell(ex, ey, r, r)
        p.ring(m)
        p.put(m, L_M)
        p.put(p.ell(ex + 0.6, ey - 0.4, r * 0.7, r * 0.7), L_C if phase < 3 else L_W)
        p.put(p.ell(ex + 1.6, ey, 1.1, 2.4), OUT)
        if eye == "angry" or phase >= 2:               # a heavy lid
            lid = m & (R.grid(FW, FH)[1] < ey - r * 0.25 + (R.grid(FW, FH)[0] - ex) * 0.35)
            p.tone(lid, SHELL_R, 0.6, outline=False)
            p.put(R.shift(lid, 0, 1) & m & ~lid, OUT)
        elif eye == "shut":
            p.tone(m, SHELL_R, p.ball_t(ex, ey, r, r))
            p.put(p.line((ex - 3, ey + 1), (ex + 3, ey + 1)), OUT)
    for i, u in enumerate(lg):
        leg(i, u, True)
    # the great claw
    u, v, ag, op = claw or (44, 14, 8, 0.2)
    sh = at(24, 8)
    wr = at(u, v)
    _great_claw(p, sh, wr, ag + rear, op, 15.5, bend=1 if v > -10 else -1)
    # pose effects
    if pose == "pincer" and f == 1:
        q = pol(wr, ag + rear, 38)
        for an, l in ((60, 9), (-50, 9), (110, 6), (-100, 6)):
            p.put(p.line(pol(q, an, 3), pol(q, an, l)) & p.rect(2, 2, FW - 3, FH - 3), FOAM)
    if streak:
        for y, x0, x1 in ((by - 26, 6, 40), (by - 6, 3, 30), (by + 14, 8, 44), (by + 30, 4, 34)):
            p.under(p.line((x0, y), (x1, y)) | p.line((x0 + 8, y + 1), (x1 - 4, y + 1)), FOAM)
    if dust > 0:
        for k in range(9):
            x = bx - 66 + k * 16 + 14 * R.hash01(k, 21, f // 2)
            r = (1.6 + dust * 2.6) * (0.7 + 0.5 * R.hash01(k, f, 7))
            p.put(p.ell(x, FG - r * 0.4 - dust * 3 * R.hash01(k, 9), r, r * 0.8) & (p.rgba[..., 3] == 0), (SHELL_R[4], FOAM)[k % 2])
    if water > 0:                                      # bubbles; the zone draws the flood itself
        for k in range(12):
            x = 20 + k * 13.5 + 3 * K.sin(f * 1.57 + k)
            y = FG - 4 - ((k * 17 + f * 9) % 36) * water
            r = 1.2 + (k % 3) * 0.7
            m = p.ell(x, y, r, r)
            p.put(m, FOAM)
            if r > 2:
                p.put(p.ell(x, y, r - 1, r - 1), SEA)
    if motes > 0 and lamp_c is not None:
        for k in range(8):
            an = k * 45 + f * 24
            r = 30 - 14 * motes + (k % 2) * 5
            q = pol(lamp_c, an, r)
            if 3 < q[0] < FW - 3 and 3 < q[1] < FH - 3:
                p.put(p.ell(q[0], q[1], 1.6, 1.6), L_M if k % 2 else L_C)
                p.under(p.line(q, pol(lamp_c, an - 10, r + 5)), L_D)
    if chunks > 0:
        o = at(-46, -16)
        for k in range(12):
            an = 20 + k * 13.5 + 9 * R.hash01(k, 3)
            r = chunks * (26 + 34 * R.hash01(k, 5))
            x, y = pol(o, an, r)
            y += chunks * chunks * 34
            y = min(y, FG - 3)
            if 10 < x < FW - 10 and y > 10:
                _brick(p, x, y, 3.6 + 3.2 * R.hash01(k, 8), k + f)
    LAMPS.setdefault((phase, pose), lamp_c)
    p.done(True, f"{pose}_{phase}.{f}")
    _lights(p, souls)
    return p


FALSE_META = {"idle": (5, True), "walk": (8, True), "pincer_windup": (5, False), "pincer": (12, False), "beam_windup": (4, False),
              "beam": (10, True), "hunch": (5, False), "lob": (10, False), "bellow": (4, False), "surge": (6, True),
              "scuttle_windup": (5, False), "scuttle": (14, True), "gather": (5, False), "cast": (8, True), "hurt": (6, False)}


def _false_phase(ph):
    p3 = ph == 3
    B = lambda pose, f, **k: falselight(ph, pose, f, **k)  # noqa: E731
    base = {1: -7, 2: -13, 3: -46}[ph]
    L = lambda d: dict(lean=base + d) if not p3 else dict(lean=base + d * 0.3)  # noqa: E731
    H = lambda x, y: dict(lamp=(x, y)) if p3 else {}  # noqa: E731
    ey = "open" if ph == 1 else "angry"
    s4 = (0, 1, 2, 1)
    rows = {
        "idle": [B("idle", f, crouch=s4[f] * 0.9, eye="open", claw=(35, 17 + s4[f] * 0.6, 14, 0.32 + 0.1 * s4[f]),
                   far=(38, -9 + s4[f] * 0.5, 44, 0.2), **L(s4[f] * 0.5), **H(6, -62 + s4[f] * 0.5)) for f in range(4)],
        "walk": [B("walk", f, legs="walk", ph=f / 6, crouch=(0, 1.6, 0.6, 0, 1.6, 0.6)[f], claw=(36, 15 + (f % 3), 14, 0.35), eye=ey, far=(38, -8 + (f % 3), 42, 0.2),
                   **L((0, 1.4, 1, -0.4, -1.4, -1)[f]), **H(8 + (f % 3), -61 + (f % 3))) for f in range(6)],
        # claw hauled up over its head, wide open
        "pincer_windup": [B("pincer_windup", f, dx=-3 - 3 * f, rear=3 + 3 * f, crouch=2, eye=ey, claw=((40, -8, 50, 0.6), (38, -26, 62, 0.9), (34, -34, 68, 1.15))[f],
                            far=(44, 6, 0, 0.1), **L(-3 - f), **H(-6 - 2 * f, -56)) for f in range(3)],
        "pincer": [B("pincer", f, dx=(4, 5, 4)[f], rear=(-3, -5, -3)[f], crouch=(4, 6, 5)[f], eye="angry", claw=((46, 0, 2, 1.0), (46, 12, -4, 0.0), (45, 13, -4, 0.0))[f],
                     far=(40, 8, 0, 0.1), dust=(0, 0.7, 0.4)[f], **L((4, 7, 5)[f]), **H(-2, -58)) for f in range(3)],
        # the lamp swings round to a point: tower tips back, then over; the dome lifts
        "beam_windup": [B("beam_windup", f, crouch=5 + 2 * f, eye=ey, claw=(40, 16, -8, 0.0), far=(40, 8, -4, 0), lift=(0.2, 0.6, 0.9)[f], lit=(0.6, 0.8, 1.0)[f],
                          motes=(0.2, 0.6, 1.0)[f], **L((-8, 8, 28 if ph == 1 else 34)[f]), **H((-4, 12, 24)[f], (-62, -64, -60)[f])) for f in range(3)],
        "beam": [B("beam", f, crouch=9 + (f % 2), eye="angry", claw=(40, 15, -8, 0.0), far=(40, 7, -4, 0), lift=1.0, lit=1.0, flare=(0.8, 1.0, 0.85, 1.05)[f],
                   **L((29 if ph == 1 else 35) + (f % 2)), **H(25, -58 + (f % 2))) for f in range(4)],
        # tower pulled back like a catapult, its barnacles alight
        "hunch": [B("hunch", f, crouch=6 + 5 * f, rear=2 + 2 * f, eye=ey, claw=(38, 18 - f, 24, 0.1), far=(42, 8, 20, 0.1), glowing=(0.3, 0.7, 1.0)[f], legs="stand",
                    **L(-6 - 5 * f), **H(-10 - 5 * f, -50 + 3 * f)) for f in range(3)],
        "lob": [B("lob", f, crouch=(0, 1, 3)[f], dx=(3, 4, 2)[f], rear=(-4, -3, 0)[f], eye="angry", claw=(46, 12, 4, 0.4), far=(48, 0, 10, 0.4),
                  dust=(0.8, 0.5, 0.0)[f], glowing=(0.6, 0.0, 0.0)[f], **L((14, 11, 5)[f]), **H((22, 20, 12)[f], (-60, -58, -60)[f])) for f in range(3)],
        # reared up, both claws thrown wide, mouth open
        "bellow": [B("bellow", f, rear=6 + 5 * f, crouch=-1 - f, mouth=(0.3, 0.8, 1.0)[f], eye="angry", claw=((46, -6, 40, 0.5), (48, -20, 52, 0.9), (48, -24, 56, 1.1))[f],
                     far=((50, -10, 30, 0.4), (30, -34, 80, 0.9), (26, -38, 86, 1.1))[f], lit=0.8, **L(-1), **H(-6, -58)) for f in range(3)],
        # hunkered down under the water, claws over its face, the lamp bared
        "surge": [B("surge", f, crouch=15 + 0.8 * s4[f], legs="stand", eye="shut" if ph == 1 else "angry", claw=(32, 0, 62, 0.0), far=(36, -4, 70, 0.0), lift=1.35, lit=1.0,
                    water=0.8 + 0.08 * s4[f], flare=0.35 if f % 2 else 0.2, **L(5), **H(-8, -58)) for f in range(4)],
        "hurt": [B("hurt", 0, dx=-4, rear=7, crouch=3, eye="x", mouth=0.5, claw=(42, 2, 40, 0.8), far=(46, -6, 40, 0.7), lit=0.3, **L(-7), **H(-8, -54)),
                 B("hurt", 1, dx=-2, rear=4, crouch=4, eye="x", mouth=0.3, claw=(42, 8, 24, 0.5), far=(46, 0, 24, 0.4), lit=0.3, **L(-4), **H(-4, -56))],
    }
    if p3:
        rows["scuttle_windup"] = [B("scuttle_windup", f, crouch=6 + 6 * f, dx=-4 - 3 * f, legs="bunch", rear=-2 * f, eye="angry", claw=(30, 6 - 4 * f, 70, 0.2),
                                    lamp=(-22 - 5 * f, -46 + 5 * f), lean=base - 4 * f) for f in range(3)]
        rows["scuttle"] = [B("scuttle", f, crouch=6 + (f % 2) * 2, dx=5, legs="run", ph=f / 4, rear=-6, eye="angry", claw=(48, 4, 10, 0.7), lamp=(-20, -46 + (f % 2)), streak=True,
                             dust=0.6, lean=base - 8) for f in range(4)]
        rows["gather"] = [B("gather", f, crouch=2 - 2 * f, rear=4 + 2 * f, eye="angry", claw=(40, -4 - 6 * f, 50, 0.4 + 0.2 * f), lamp=(2, (-66, -74, -80)[f]),
                            motes=(0.2, 0.6, 1.0)[f]) for f in range(3)]
        rows["cast"] = [B("cast", f, crouch=-2, rear=8, eye="angry", mouth=0.7, claw=(42, -18, 58, 0.9), lamp=(2, -80), flare=(0.6, 0.85, 0.7, 0.9)[f]) for f in range(4)]
    return rows


def falselight_frames():
    LAMPS.clear()
    out = []
    for ph in (1, 2, 3):
        rows = _false_phase(ph)
        for name, (fps, loop) in FALSE_META.items():
            if name in rows:
                out.append((name if ph == 1 else f"{name}_{ph}", rows[name], fps, loop))
    out.append(("rest", [falselight(1, "rest", f, rest=1.0, lit=(0.0, 0.1, 0.15, 0.1)[f], eye="peek" if f == 2 else "shut", lean=-5) for f in range(4)], 2, True))
    out.append(("roar", [
        falselight(1, "roar", 0, crouch=17, eye="shut", claw=(36, 6, 40, 0.0), far=(40, 2, 40, 0.0), lit=0.2, dust=1.0, lean=-4),
        falselight(1, "roar", 1, crouch=6, eye="angry", claw=(44, 4, 20, 0.3), far=(46, -6, 30, 0.3), lit=0.45, dust=0.6, lean=-10),
        falselight(1, "roar", 2, crouch=-2, rear=12, mouth=0.8, eye="angry", claw=(48, -20, 52, 0.9), far=(28, -36, 84, 0.9), lit=1.0, flare=0.5, lean=-8, dust=0.3),
        falselight(1, "roar", 3, crouch=-3, rear=15, mouth=1.0, eye="angry", claw=(48, -24, 56, 1.1), far=(24, -39, 88, 1.1), lit=1.0, flare=0.9, lean=-10)], 4, False))
    # death: the lamp bursts, the stump splits, and everything it hoarded goes up
    rng = lambda k, a: R.hash01(k, a, 77)  # noqa: E731
    su = lambda t, n: [(50 + (rng(k, 1) - 0.5) * (18 + 74 * max(0.0, t - k * 0.018)), 104 - (t * 150 - k * 9) * (0.8 + 0.4 * rng(k, 2)))  # noqa: E731
                       for k in range(n) if t * 150 - k * 9 > 0]
    D = lambda f, dx=2, **k: falselight(3, "death", f, eye="x", dx=dx, **k)  # noqa: E731
    out.append(("death", [
        D(0, dx=-3, rear=12, mouth=1.0, claw=(44, -20, 60, 1.1), lamp=(-4, -62), flare=1.25, lit=1.0, crouch=-2, cracked=1),
        D(1, dx=-3, rear=4, mouth=0.6, claw=(44, -4, 40, 0.9), lamp=(20, -36), lit=0.1, held_flare=0.0, crouch=6, cracked=1, chunks=0.18, column=0.35),
        D(2, rear=-3, mouth=0.4, claw=(46, 10, 10, 0.6), no_lamp=True, crouch=14, legs="buckle", cracked=1, chunks=0.5, column=0.8, souls=su(0.22, 6)),
        D(3, rear=-6, mouth=0.2, claw=(46, 6, 0, 0.4), no_lamp=True, stump_h=24, crouch=22, legs="buckle", cracked=1, chunks=0.85, column=1.1, souls=su(0.42, 10))], 6, False))
    # the husk comes apart: tower ring, back plates, legs, brow and claw roll out into a reef of pieces
    husk = falselight(3, "still", 0, dx=2, eye="x", rear=-7, claw=(45, 0, -2, 0.25), no_lamp=True, stump_h=20, crouch=24,
                      legs="buckle", cracked=1).rgba
    LAMPS.pop((3, "still"), None)
    seeds = ((28, 150, -4, -14, 0), (62, 152, 2, 8, 0), (104, 148, 0, 4, 0), (126, 150, 3, 0, 0), (84, 122, -6, -26, 7),
             (112, 124, 3, 12, 8), (58, 116, -10, -58, 5), (138, 122, 5, 34, 9), (166, 140, 3, 10, 0))
    for f, (t, col, st, br) in enumerate(((0.35, 0.95, 0.6, 1.0), (0.66, 0.6, 0.78, 1.2), (0.9, 0.28, 0.95, 1.35), (1.0, 0.0, 1.12, 1.42)), 4):
        p = Q(FW, FH)
        if col:
            _column(p, 52 - f, 98 + 4 * f, col, f)
        shatter(p, husk, seeds, t, FH - 2)
        for k in range(10):
            an, r = 12 + k * 17 + 9 * R.hash01(k, 3), min(1.25, br) * (30 + 34 * R.hash01(k, 5))
            x, y = pol((56, 108), an, r)
            _brick(p, min(max(x, 11), FW - 11), min(y + br * br * 44, FG - 3), 3.4 + 2.8 * R.hash01(k, 8), k + min(f, 6))
        out[-1][1].append(p.done(True, f"death.{f}", dark=f == 7))
        _lights(p, su(st, 14 + 3 * (f - 4)))
    return out


# ---------------------------------------------------------------------------
# Effects / projectiles
# ---------------------------------------------------------------------------

def _a(c, a):
    return (c[0], c[1], c[2], a)


def knelljelly_ring_fx():
    """The toll: a double ring of broken arcs running outward."""
    out = []
    for f in range(5):
        p = Q(96, 96)
        X, Y = R.grid(96, 96)
        d, an = np.hypot(X - 48, Y - 48), np.degrees(np.arctan2(Y - 48, X - 48))
        r = (15, 25, 34, 41, 45.5)[f]
        w = (6.0, 5.0, 4.0, 3.0, 1.8)[f]
        al = (255, 245, 220, 170, 100)[f]
        band = (d <= r) & (d > r - w)
        p.put(band, _a(L_M, al))
        p.put((d <= r - w * 0.25) & (d > r - w * 0.7), _a(L_C if f else L_W, al))
        p.put((d <= r + 1) & (d > r), _a(L_D, al // 2))
        inner = (d <= r - w - 4) & (d > r - w - 6) & (((an + f * 17) % 45) < 27)
        if r - w - 6 > 3:
            p.put(inner, _a(L_M, al * 2 // 3))
        for k in range(12):                    # flecks thrown ahead of it
            q = pol((48, 48), k * 30 + 9, r - w - 8 - (k % 3) * 3)
            if f < 4 and r > 20:
                p.put(p.ell(q[0], q[1], 1.1, 1.1), _a(L_C, al))
        if f == 0:
            p.put(d < 6, _a(L_W, 230))
        p.rgba[d > 46.4] = 0
        out.append(p.rgba)
    return [("toll", out)]


def inkcuttle_bolt_fx():
    out = []
    for f in range(2):
        p = Q(16, 16)
        body = p.taper((4, 8), (11, 8), 1.4, 3.0)
        p.ring(body)
        p.tone(body, INK_R, p.ball_t(10, 8, 5, 3.4) + 0.12, outline=False)
        p.dot(11, 6, L_W)
        p.dot(12, 7, L_C)
        for x, y in (((1, 6), (2, 10)) if f else ((2, 7), (1, 9))):
            p.dot(x, y, INK_R[5])
        out.append(p.rgba)
    return [("fly", out)]


def inkcuttle_cloud_fx():
    """Lingering ink: rolling lobes with a pale rim and drowned flecks, seamless over 4 frames."""
    out = []
    for f in range(4):
        p = Q(48, 32)
        a = f * math.pi / 2
        lobes = []
        for k, (x, y, rx, ry) in enumerate(((12, 18, 8.5, 6.5), (20, 12, 9, 7), (31, 12, 9, 7), (37, 19, 8, 6), (25, 20, 12, 7.5))):
            lobes.append((x + K.cos(a + k * 1.3) * 1.2, y + K.sin(a + k * 1.9) * 1.1, rx + 0.6 * K.sin(a + k), ry + 0.6 * K.cos(a + k)))
        m = np.zeros((32, 48), bool)
        for lb in lobes:
            m |= p.ell(*lb)
        p.put(R.dilate(m) & ~m, _a(INK_R[5], 200))
        p.put(m, _a(INK_R[3], 235))
        for x, y, rx, ry in lobes:
            hi = p.ell(x, y, rx, ry) & ~p.ell(x + 1.2, y + 1.8, rx, ry)
            p.put(hi, _a(INK_R[4], 240))
            p.put(p.ell(x + 1, y + 1.5, rx * 0.5, ry * 0.45), _a(INK_R[2], 240))
        for k in range(5):
            x, y = 9 + k * 7.5 + 1.5 * K.cos(a + k * 2), 16 + 5 * K.sin(a + k * 1.7)
            p.put(p.px(x, y), L_C if (k + f) % 2 else L_M)
        out.append(p.rgba)
    return [("linger", out)]


def ferrymaster_lamp_fx():
    """The thrown lamp, tumbling a quarter turn a frame."""
    out = []
    for f in range(4):
        p = Q(16, 16)
        U, V = p.xf(8, 8, f * 90)
        body = (np.abs(U) < 3.6) & (np.abs(V) < 3.9)
        cap = ((np.abs(U) < 2.6) & (V >= 3.9) & (V < 5.1)) | ((np.abs(U) < 1.1) & (V >= 5.0) & (V < 6.4))
        al = body | cap
        p.ring(al)
        p.put(al, BRASS_R[5])
        p.put(cap | (body & (V < -2.7)), BRASS_R[6])
        p.put((np.abs(U) < 2.4) & (np.abs(V) < 2.6), L_M)
        p.put((np.abs(U) < 1.7) & (np.abs(V) < 1.8), L_C)
        p.put((np.abs(U) < 0.9) & (np.abs(V) < 1.1), L_W)
        out.append(p.rgba)
    return [("fly", out)]


def brinechoir_note_fx():
    out = []
    for f in range(4):
        p = Q(16, 16)
        y = 11.5 - (0, 0.6, 1.2, 0.6)[f]
        m = p.ell(5.5, y, 2.6, 2.0) | p.rect(7, int(y - 8), 7, int(y)) | p.poly([(7, y - 8), (12, y - 5.4 + f % 2), (12, y - 2.6), (7, y - 5)])
        p.ring(m)
        p.put(m, L_M)
        p.put(m & (R.grid(16, 16)[1] < y - 4), L_C)
        p.put(p.ell(5.2, y - 0.4, 1.3, 0.9), L_W)
        out.append(p.rgba)
    return [("float", out)]


def _burst(w, h, cols, r1, n=9):
    out = []
    for f in range(4):
        p = Q(w, h)
        c = (w / 2, h / 2)
        for k in range(n):
            q = pol(c, k * 360 / n + f * 9, 2 + (r1 - 2) * (f + 0.6) / 4)
            r = max(0.7, 2.2 - f * 0.45)
            p.put(p.ell(q[0], q[1], r, r), cols[(k + f) % len(cols)])
        if f < 2:
            p.put(p.ell(c[0], c[1], 3.4 - f * 1.4, 3.4 - f * 1.4), L_W)
        out.append(p.rgba)
    return out


def falselight_barnacle_fx():
    fly = []
    for f in range(4):
        p = Q(16, 16)
        U, V = p.xf(8, 8.5, f * 90)
        m = p.ell(8, 8, 5.2, 5.2)
        p.tone(m, SHELL_R, p.ball_t(8, 8, 5.2, 5.2))
        an = np.arctan2(V, U)
        p.put(m & (K.ncos(an * 5) > 0.86) & (np.hypot(U, V) > 2.6), SHELL_R[3])
        p.put(m & (U > 2.4) & (np.abs(V) < 1.8), SHELL_R[2])
        p.put(p.ell(8, 8, 3.0, 3.0), OUT)
        p.put(p.ell(8, 8, 2.3, 2.3), L_M)
        p.put(p.ell(8, 8, 1.3, 1.3), L_W if f % 2 else L_C)
        fly.append(p.rgba)
    return [("fly", fly), ("burst", _burst(16, 16, (SHELL_R[5], L_C, SHELL_R[4]), 6.4))]


def falselight_flare_fx():
    """A falling drowned light: hot head at the bottom, a tail streaming up."""
    out = []
    for f in range(4):
        p = Q(16, 24)
        sw = (0, 1, 0, -1)[f]
        tail = p.poly([(4.2, 17), (6.5, 9), (7.5 + sw, 2), (9 + sw, 5), (9.8, 9), (11.8, 17)])
        p.put(tail, L_D)
        p.put(p.poly([(5.5, 17), (7.2, 10), (8.2 + sw * 0.6, 6), (9.2, 10), (10.5, 17)]), L_M)
        h = p.ell(8, 17.5, 4.4, 4.4)
        p.put(R.dilate(h | tail) & ~(h | tail), OUT)
        p.put(h, L_M)
        p.put(p.ell(8, 17.8, 3.4, 3.4), L_C)
        p.put(p.ell(8, 18, 2.0, 2.0), L_W)
        p.dot(4 if f % 2 else 11, 5 + f, L_M)
        out.append(p.rgba)
    return [("fall", out)]


def falselight_wave_fx():
    """The harbour's edge: a curling breaker running to the right, foam on the lip."""
    out = []
    for f in range(4):
        p = Q(32, 24)
        X, Y = R.grid(32, 24)
        b = (0, 0.7, 1.2, 0.5)[f]
        body = p.poly([(2, 24), (6, 18), (11, 9 - b), (17, 4 - b * 0.6), (24, 4.5), (28.5, 9), (28, 11), (24, 9.5), (21, 11.5), (21.5, 16), (25, 20), (30, 24)])
        p.ring(body)
        p.put(body, SEA)
        p.put(body & (Y > 15 + K.nsin(X * 0.5 + f * 1.57)), hx("245046"))
        p.put(body & (Y > 20), hx("14352e"))
        p.put(body & (np.abs(((X - Y * 0.5 + f * 2) % 8) - 4) < 0.8) & (Y > 7) & (Y < 20), BRASS_R[4])
        lip = body & ~R.shift(R.shift(body, 0, 1), 0, 1)
        p.put(lip & (Y < 20), FOAM)
        for k in range(4):
            x, y = 26 - k * 2 + (f + k) % 3, 5 + ((f * 2 + k * 5) % 9)
            p.under(p.ell(x + 2, y, 1.1, 1.1) & p.rect(1, 1, 30, 22), FOAM)
        for k in range(5):
            p.put(p.ell(5 + k * 5.5 + (f % 2), 22.4, 1.8, 1.2) & p.rect(1, 1, 30, 23), FOAM)
        p.dot(16, 12, L_C)
        p.dot(12 + f % 2, 16, L_M)
        out.append(p.rgba)
    return [("wave", out)]


def falselight_beam_flash_fx():
    out = []
    for f in range(3):
        p = Q(48, 48)
        r = (8, 13, 10)[f]
        for k in range(12):
            a = k * 30 + f * 10
            l = ((15, 22, 19)[f]) * (1.0 if k % 3 == 0 else 0.7)
            p.put(p.poly([pol((24, 24), a - 12, r * 0.9), pol((24, 24), a, l), pol((24, 24), a + 12, r * 0.8)]), _a(L_M, (255, 230, 130)[f]))
        p.put(p.ell(24, 24, r, r), _a(L_M, (255, 235, 140)[f]))
        p.put(p.ell(24, 24, r * 0.78, r * 0.78), _a(L_C, (255, 245, 160)[f]))
        p.put(p.ell(24, 24, r * 0.52, r * 0.52), _a(L_W, (255, 255, 200)[f]))
        out.append(p.rgba)
    return [("flash", out)]


def oarsman_wave_fx():
    """The short ground wave an overhead smash sends out."""
    out = []
    for f in range(4):
        p = Q(24, 16)
        b = (0, 1.2, 2.0, 1.0)[f]
        m = p.poly([(2, 16), (7, 11), (12, 6 - b), (17, 5 - b * 0.5), (20.5, 8), (17.5, 9), (17, 12), (21.5, 16)])
        p.ring(m)
        p.put(m, SEA)
        p.put(m & ~R.shift(R.shift(m, 0, 1), 0, 1), FOAM)
        p.put(p.rect(3, 14, 20, 14) & m, BRASS_R[4])
        for k in range(3):
            p.under(p.px(19 + (k + f) % 3, 3 + (f * 2 + k * 3) % 7), SHELL_R[5])
        out.append(p.rgba)
    return [("roll", out)]


def brinechoir_puff_fx():
    """The salt puff: grains and froth spreading out."""
    out = []
    for f in range(4):
        p = Q(24, 24)
        al = (255, 235, 180, 100)[f]
        for k in range(7):
            q = pol((12, 12), k * 51.4 + f * 8, 2.5 + f * 1.7)
            r = (3.4, 3.4, 2.8, 1.8)[f]
            p.put(p.ell(q[0], q[1], r, r), _a((SHELL_R[6], FOAM, SHELL_R[5])[k % 3], al))
        if f < 2:
            p.put(p.ell(12, 12, 3.5, 3.5), _a(SHELL_R[6], al))
        out.append(p.rgba)
    return [("puff", out)]


def _rows(fn):
    """{animation: frames} of a drawing function that returns [(animation, frames, ...)]."""
    return lambda: {row[0]: [pixels(f) for f in row[1]] for row in fn()}


# Cells, anchors, speeds, hitboxes and the boss's lamp points are in layout.json.
ENEMIES = {
    "wicklure": _rows(wicklure_frames),
    "ballastback": _rows(ballastback_frames),
    "knelljelly": _rows(knelljelly_frames),
    "inkcuttle": _rows(inkcuttle_frames),
    "oarsman": _rows(oarsman_frames),
    "brinechoir": _rows(brinechoir_frames),
    "ferrymaster": _rows(ferrymaster_frames),
    "falselight": _rows(falselight_frames),
}
ENEMY_FX = {
    "knelljelly_ring": _rows(knelljelly_ring_fx),
    "inkcuttle_bolt": _rows(inkcuttle_bolt_fx),
    "inkcuttle_cloud": _rows(inkcuttle_cloud_fx),
    "oarsman_wave": _rows(oarsman_wave_fx),
    "ferrymaster_lamp": _rows(ferrymaster_lamp_fx),
    "brinechoir_note": _rows(brinechoir_note_fx),
    "brinechoir_puff": _rows(brinechoir_puff_fx),
    "falselight_barnacle": _rows(falselight_barnacle_fx),
    "falselight_flare": _rows(falselight_flare_fx),
    "falselight_wave": _rows(falselight_wave_fx),
    "falselight_beam_flash": _rows(falselight_beam_flash_fx),
}
ENEMY_GLOW = dict.fromkeys(ENEMIES, glow_overlay)
