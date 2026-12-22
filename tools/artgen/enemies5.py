"""Slackwater enemies (act 5): Wicklure (lantern mimic), Ballastback (rolling crab), Knelljelly
(bell jelly), Inkcuttle (ink spitter), Drowned Oarsman and the elite Ferrymaster (oar duelists),
Brinechoir (singing shells that mend their allies) and the Falselight boss (a hermit leviathan
wearing a drowned lighthouse), plus their projectile / effect sheets.

Same conventions as enemies.py - enemies4.py: facing right, feet on the bottom row for ground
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
from painter import Painter, ramp
from palette import hx
from enemies2 import _noise

OUT = hx("16080f")
SHELL_R = ramp(hx("6b4148"), hx("a5806e"), hx("d6c09c"), hx("efe2c4"), hx("fff6de"))
BRASS_R = ramp(hx("16403a"), hx("2f6a5a"), hx("5aa78a"), hx("8ccfa8"), hx("c9f0d2"))
WINE_R = ramp(hx("2c101d"), hx("4e1c2e"), hx("7c3246"), hx("ab5260"), hx("d98a88"))
FLESH_R = ramp(hx("5a2338"), hx("95455a"), hx("cc7a80"), hx("eeb0a4"), hx("ffdcc8"))
TAR_R = ramp(hx("101f22"), hx("1d3638"), hx("315354"), hx("4f7a76"), hx("7fa9a0"))
INK_R = ramp(hx("1a0f2a"), hx("321d4c"), hx("553476"), hx("8458a4"), hx("c094d6"))
WOOD5_R = ramp(hx("3a2226"), hx("6a4640"), hx("9a7058"), hx("c8a07a"), hx("ecd0a4"))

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
    """Painter with tone shading, rotated local coordinates and a clip check."""

    def xf(self, ox, oy, ang=0.0):
        """Local coordinates (u right, v up) of a frame at (ox, oy) leaning `ang` degrees clockwise."""
        X, Y = R.grid(self.w, self.h)
        a = math.radians(ang)
        c, s = math.cos(a), math.sin(a)
        dx, dy = X - ox, Y - oy
        return dx * c + dy * s, dx * s - dy * c

    def tone(self, mask, rmp, t, outline=True, th=(0.16, 0.38, 0.64, 0.87), bound=None):
        if bound is not None:
            mask = mask & bound
        if not mask.any():
            return mask
        if outline:
            self.put(R.dilate(mask) & ~mask, OUT)
        t = np.broadcast_to(t, mask.shape)
        idx = 2 + (t >= th[0]).astype(int) + (t >= th[1]) + (t >= th[2]) + (t >= th[3])
        for k in range(2, 7):
            m = mask & (idx == k)
            if m.any():
                self.put(m, rmp[k])
        return mask

    def ball_t(self, cx, cy, rx, ry, lx=0.38, ly=-0.72):
        X, Y = R.grid(self.w, self.h)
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
        X, Y = R.grid(self.w, self.h)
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
            self.put(R.dilate(al) & ~al, OUT)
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

    def done(self, ground=True, tag="", fade=0.0, seed=51, light=None):
        dissolve(self, fade, seed)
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
        return self


def dissolve(p, amt, seed):
    """Death fade: crumbles away in small flakes from the top down, a few of them still lit."""
    if amt <= 0:
        return
    a = p.rgba[..., 3] > 0
    n = np.repeat(np.repeat(_noise(p.w // 2 + 1, p.h // 2 + 1, seed), 2, 0), 2, 1)[:p.h, :p.w]
    n = 0.7 * n + 0.3 * _noise(p.w, p.h, seed + 1)
    ys = np.where(a.any(axis=1))[0]
    if len(ys):
        grad = np.clip((np.arange(p.h) - ys[0]) / max(1, ys[-1] - ys[0]), 0, 1)[:, None]
        n = n * 0.75 + 0.25 * grad
    p.rgba[a & (n < amt)] = 0
    p.rgba[a & (n >= amt) & (n < amt + 0.025)] = L_M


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
    return (o[0] + r * math.cos(a), o[1] - r * math.sin(a))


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
# A harbour lantern on a post, crusted with salt. On a second look: the post is a ringed neck,
# the plinth has toes, the glass has a seam down the middle and an eye sits under the eave.
# The lantern splits along that seam into two toothed jaws.

def _lantern_jaws(p, h, ang, jaw, fl, hot, eye, f):
    prof_v = [0, 1.9, 2, 3.4, 3.5, 10.4, 10.5, 12.4, 12.5, 16.5, 16.6, 19]
    prof_w = [3.2, 3.2, 5.6, 5.6, 4.8, 4.8, 7.6, 7.0, 5.8, 1.6, 1.0, 1.0]
    halves = []
    for sgn in (-1, 1):
        U, V = p.xf(h[0], h[1], ang + sgn * jaw)
        W = np.interp(V, prof_v, prof_w)
        U = U * sgn
        halves.append((sgn, U, V, W, (V >= 0) & (V <= 19) & (U >= 0) & (U <= W)))
    whole = halves[0][4] | halves[1][4]
    if jaw > 0:                              # the throat between the jaws, teeth along both edges
        th = p.poly([h, pol(h, 90 - ang + jaw, 13), pol(h, 90 - ang, 8), pol(h, 90 - ang - jaw, 13)])
        whole |= th
        p.put(R.dilate(whole) & ~whole, OUT)
        p.put(th, WINE_R[2])
        p.put(th & p.ell(h[0], h[1], 7, 7), WINE_R[4])
    else:
        p.put(R.dilate(whole) & ~whole, OUT)
    for sgn, U, V, W, half in halves:
        t = 0.6 + 0.4 * (U * sgn / 7.0) - (V < 3.4) * 0.12 + ((V > 12.4) & (V < 13.6)) * 0.3
        p.tone(half, BRASS_R, t, outline=False)
        crust = half & (((V > 10.4) & (V < 12.0)) | ((V > 1.9) & (V < 2.9)))
        p.put(crust, SHELL_R[5])
        p.put(crust & (U > W - 1.4), SHELL_R[4])
        glass = half & (V > 3.4) & (V < 10.4) & (U < 3.9)
        if jaw == 0:
            dim = fl < 0.4
            p.put(glass, hx("2c4a20") if dim else hx("41661f"))
            if not dim:
                p.put(glass & (U < 3.2) & (V < 9.6) & (V > 4), L_D)
                p.put(glass & (U < 2.4) & (V < 9) & (V > 4), L_M)
        else:                                # open: the panes are only a slot in each jaw
            p.put(glass & (U > 1.6) & (V > 4.4) & (V < 9.6), L_M if fl > 0 else hx("2c4a20"))
            p.put(glass & (U > 1.6) & (np.abs(V - 7) < 0.6), BRASS_R[2])
            tri = 2.7 * (1 - np.abs(((V - 2.6) / 4.0) % 1 * 2 - 1)) - 0.3
            if jaw > 12:
                p.put((V > 5.6) & (V < 14.6) & (U < 1.0) & (U > -tri), SHELL_R[6])
        if jaw == 0:
            p.put(half & (V > 3.4) & (V < 10.4) & (U >= 3.9), SHELL_R[4] if sgn < 0 else SHELL_R[5])
    if fl > 0:
        c = pol(h, 90 - ang, 6.0 if jaw == 0 else 6.5)
        if abs(ang) < 50 and jaw == 0:
            flame(p, c[0], c[1] + 0.6, fl * 2.0, 1, f)
        else:
            p.put(p.ell(c[0], c[1], fl * 2.1, fl * 2.0), L_C)
            p.put(p.ell(c[0], c[1], fl * 1.4, fl * 1.3), L_W if hot >= 0.5 else L_C)
    if jaw == 0:                             # the seam: on a second look the lantern is two halves
        U, V = halves[1][1], halves[1][2]
        p.put(whole & (np.abs(U) < 0.5) & ((V > 11) & (V < 17)), BRASS_R[3])
    # the eye under the eave: a slit, open only when it means it
    e = pol(pol(h, 90 - ang + jaw, 13.2), 180 - ang + jaw, 2.6) if jaw > 0 else pol(pol(h, 90 - ang, 13.3), -ang, 2.4)
    if eye == "open":
        p.put(p.ell(e[0], e[1], 1.7, 1.5), OUT)
        p.put(p.px(*e) | p.px(e[0] + 1, e[1]), L_C)
    elif eye == "peek":
        p.put(p.px(*e) | p.px(e[0] + 1, e[1]), L_C)
    elif eye == "shut":
        p.put(p.px(*e) | p.px(e[0] + 1, e[1]), BRASS_R[3])
    elif eye == "x":
        p.put(p.line((e[0] - 1, e[1] - 1), (e[0] + 1, e[1] + 1)) | p.line((e[0] - 1, e[1] + 1), (e[0] + 1, e[1] - 1)), OUT)


def wicklure(h=(18, 25), c1=None, c2=None, ang=0.0, jaw=0.0, fl=1.0, hot=0.0, eye="shut", f=0,
             stretch=0.0, fade=0.0, streak=False, light=None, tag="wicklure"):
    p = Q(64, 48)
    b = (18.0, 44.0)
    c1 = c1 or (18, 38)
    c2 = c2 or (18, 31)
    if streak:
        for y, x0, x1 in ((24, 14, 30), (29, 20, 38), (41, 24, 40)):
            p.under(p.line((x0, y), (x1, y)), FOAM)
    pts = bez(b, c1, c2, h, 20)
    # neck: wine flesh with brass rings that part as it stretches
    p.path(pts, 2.4, 2.0, FLESH_R if stretch > 0.2 else BRASS_R)
    n = 6
    for i in range(n):
        t = (i + 0.5) / n
        q = pts[int(t * 20)]
        q2 = pts[min(20, int(t * 20) + 1)]
        d = math.hypot(q2[0] - q[0], q2[1] - q[1]) or 1
        ux, uy = (q2[0] - q[0]) / d, (q2[1] - q[1]) / d
        half = 1.7
        r = 2.9 if i % 2 else 2.6
        m = p.taper((q[0] - ux * half, q[1] - uy * half), (q[0] + ux * half, q[1] + uy * half), r, r)
        U = (R.grid(64, 48)[0] - q[0]) * ux + (R.grid(64, 48)[1] - q[1]) * uy
        m &= np.abs(U) <= half
        if stretch > 0.2:
            p.tone(m, BRASS_R, p.ball_t(q[0], q[1], 3, 3), outline=False)
        if i in (1, 4):
            p.put(m & (np.abs(U) <= 1.0), SHELL_R[5] if i == 4 else SHELL_R[4])
        else:
            p.put(m & (U < -0.7), BRASS_R[3])
    # plinth: a stepped block, if blocks had toes
    for tx in (-6.5, -2, 2.5, 7):
        p.limb((18 + tx * 0.7, 43.0), (18 + tx * 1.25, 45.3), 1.9, 1.1, SHELL_R)
    p.tone(p.rect(13, 40, 22, 43) | p.rect(12, 42, 23, 43), SHELL_R, 0.62 + 0.03 * (R.grid(64, 48)[0] - 18))
    p.put(p.rect(13, 40, 22, 40), SHELL_R[6])
    p.dot(15, 42, WINE_R[4])
    p.dot(20, 41, SHELL_R[3])
    p.dot(21, 43, WINE_R[4])
    _lantern_jaws(p, h, ang, jaw, fl, hot, eye, f)
    # a rag of weed hangs from the neck joint
    w = (0, 1, 0, -1)[f % 4]
    if stretch < 0.5:
        p.put(p.line((h[0] - 4, h[1] - 1), (h[0] - 5 + w, h[1] + 5)), SEA)
        p.dot(h[0] - 5 + w, h[1] + 6, BRASS_R[4])
    return p.done(True, tag, fade, 51, light)


def wicklure_frames():
    disguise = [wicklure(fl=s, f=i, eye=e) for i, (s, e) in
                enumerate(((1.0, "shut"), (1.12, "shut"), (0.95, "shut"), (1.05, "peek")))]
    windup = [wicklure((14, 27), (22, 40), (20, 33), -14, 0, 0.45, 0, "open", 1),
              wicklure((11, 29), (28, 41), (24, 25), 24, 18, 0.7, 1, "open", 2, stretch=0.3),
              wicklure((11, 27), (33, 42), (26, 20), 66, 36, 1.0, 1, "open", 3, stretch=0.4)]
    snap = [wicklure((30, 29), (18, 34), (22, 26), 72, 40, 1.0, 1, "open", 0, stretch=0.8, streak=True),
            wicklure((42, 35), (20, 34), (30, 32), 93, 34, 1.0, 1, "open", 1, stretch=1.0, streak=True),
            wicklure((42.5, 37), (20, 36), (30, 35), 91, 0, 0.8, 1, "open", 2, stretch=1.0)]
    recover = [wicklure((42, 39.2), (20, 37), (30, 46), 92, 0, 0.35, 0, "peek", 0, stretch=1.0),
               wicklure((38, 39.2), (18, 34), (28, 47), 92, 0, 0.3, 0, "peek", 1, stretch=0.9),
               wicklure((25, 32), (14, 37), (18, 27), 42, 0, 0.6, 0, "peek", 2, stretch=0.4)]
    hurt = [wicklure((15, 27), (22, 38), (20, 30), -16, 16, 0.6, 1, "x", 0, stretch=0.3)]
    death = [wicklure((16, 28), (23, 38), (21, 29), -14, 20, 0.8, 1, "x", 0, stretch=0.4),
             wicklure((28, 26), (16, 36), (18, 20), 58, 16, 0.6, 0, "x", 1, stretch=0.6),
             wicklure((36, 37), (18, 32), (30, 29), 94, 24, 0.0, 0, "x", 2, stretch=0.8, light=(47, 20)),
             wicklure((36, 39), (18, 38), (28, 44), 92, 16, 0.0, 0, "x", 0, stretch=0.8, light=(48, 13), fade=0.35),
             wicklure((36, 39.4), (18, 40), (28, 45), 92, 12, 0.0, 0, "x", 0, stretch=0.8, light=(47, 6), fade=0.62)]
    return [("disguise", disguise, 4, True), ("windup", windup, 5, False), ("snap", snap, 14, False),
            ("recover", recover, 3, False), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Ballastback (40x40, ground): a crab under a dome of banded ballast plates
# ---------------------------------------------------------------------------

def _plates(p, cx, cy, rx, ry, cut, flip=False):
    """The strapped dome: rows of salt-pale ballast plates under two riveted brass bands."""
    X, Y = R.grid(p.w, p.h)
    dome = p.ell(cx, cy, rx, ry) & cut
    ny = np.clip((Y - cy) / ry, -0.999, 0.999)
    k = (X - cx) / (rx * np.sqrt(1 - ny * ny))              # -1..1 round the dome
    v = np.arcsin(np.abs(ny)) / (math.pi / 2) * 3.4         # rows climb toward the crown
    row = np.floor(v)
    g = np.arcsin(np.clip(k, -1, 1)) / math.pi * 4.6 + 0.5 * (row % 2)
    fu, fv = g - np.floor(g), v - row
    base = p.ball_t(cx, cy, rx, ry, 0.34, -0.8)
    p.put(R.dilate(dome) & ~dome, OUT)
    var = np.sin(np.floor(g) * 12.9 + row * 7.7) * 0.07
    p.tone(dome, SHELL_R, base + var - 0.1 + 0.18 * (fv if not flip else 1 - fv), outline=False)
    p.put(dome & ((fv < 0.16) | (fu < 0.13)) & (v < 3.0), SHELL_R[2])
    for c in (-0.52, 0.34):
        band = dome & (np.abs(k - c) < 0.115)
        p.put(R.dilate(band) & dome, OUT)
        p.tone(band, BRASS_R, base + 0.08, outline=False)
        p.put(band & (np.abs(fv - 0.5) < 0.17), BRASS_R[6])
    return dome


def _crab_eye(p, x, y, lx, state, bob=0.0, up=0.0):
    p.path([(x, y), (x + lx, y - 5 + bob - up)], 0.8, 0.8, FLESH_R)
    y -= up
    if state == "x":
        p.ball(x + lx, y - 6 + bob, 1.8, 1.8, SHELL_R)
        p.dot(x + lx, y - 6 + bob, OUT)
        return
    ex, ey = math.floor(x + lx) + 0.5, math.floor(y - 6 + bob) + 0.5
    m = p.ell(ex, ey, 1.6, 1.6)
    p.put(R.dilate(m) & ~m, OUT)
    p.put(m, L_M)
    p.dot(ex - 1, ey - 1, L_C)
    p.dot(ex, ey, OUT)


def _claw(p, o, ang, s, op, rmp=SHELL_R):
    """A pincer: knuckle at o, pointing along ang (0 = right, 90 = up), op 0..1 open."""
    lo, up = pol(o, ang - 20 - op * 30, s * 2.05), pol(o, ang + 16 + op * 34, s * 2.3)
    p.limb(pol(o, ang - 40, s * 0.45), lo, s * 0.55, 0.5, rmp)
    p.limb(pol(o, ang + 40, s * 0.45), up, s * 0.72, 0.6, rmp)
    p.ball(o[0], o[1], s, s * 0.9, rmp)


def ballastback(ph=0.0, walk=False, bob=0.0, tuck=0.0, eye="open", claw=0.2, fade=0.0, light=None, lean=0.0,
                squash=0.0):
    p = Q(40, 40)
    cy = 28.5 + bob + tuck * 3.5
    cx = 18.0 + lean
    r = 1 - tuck
    # legs: far row dark, near row pale, stepping in two sets
    for near in (False, True):
        for i, dx in enumerate((-9, -3.5, 4)):
            q = ph + (0.5 if (i % 2) ^ near else 0.0)
            sx = 2.6 * math.cos(2 * math.pi * q) if walk else 0.0
            lift = max(0.0, math.sin(2 * math.pi * q)) * 2.6 if walk else 0.0
            if tuck > 0.75:
                continue
            o = 0 if near else 2.5
            hip = (cx + dx * 0.7 + o, cy + 1)
            foot = (cx + dx * (1.0 + 0.32 * r) + sx * r + o, 38.2 - lift)
            knee = (hip[0] + (foot[0] - hip[0]) * 0.7 + (-2.5 if dx < 0 else 2.5) * r, cy + 2.5)
            p.path([hip, knee, foot], 1.8, 0.9, SHELL_R if near else WINE_R)
    # face, eyes on stalks
    fx = cx + 9 - tuck * 4
    p.tone(p.ell(fx, cy + 1, 6, 4.4), FLESH_R, p.ball_t(fx, cy + 1, 6, 5) - 0.05)
    if tuck < 0.9:
        _crab_eye(p, fx - 0.5, cy - 2 + tuck * 5, 1.5, eye, tuck * 3, 6.5 * (1 - tuck))
        _crab_eye(p, fx + 3.5, cy - 1 + tuck * 5, 2.0, eye, tuck * 3, 5.0 * (1 - tuck))
    # the dome
    rx, ry = 11.4 + tuck * 1.4 + squash * 1.5, 15.5 + tuck * 0.5 - squash * 4
    Y = R.grid(40, 40)[1]
    low = cy + 2.0 + tuck * 4.0
    dome = _plates(p, cx - 3 + tuck * 3, cy + tuck, rx, ry, Y < low)
    rim = dome & (Y > low - 2.2)
    p.put(rim, SHELL_R[6])
    p.put(rim & (Y > low - 1.2), SHELL_R[3])
    top = cy - ry + tuck
    barnacle(p, cx - 9 + tuck * 3, top + 6, 2.1)
    barnacle(p, cx - 5.2 + tuck * 3, top + 2.4, 1.7)
    # near claw: the big one
    o = (cx + 13.0 - tuck * 6, cy + 5 - claw * 6 - tuck * 1)
    if tuck < 0.6:
        p.limb((cx + 7, cy + 2), o, 2.0, 1.8, SHELL_R)
    _claw(p, o, 62 + claw * 40 + tuck * 50, 3.5, 0.45 + claw * (1 - tuck))
    return p.done(True, "ballastback", fade, 53, light)


def ballast_roll(k, r=14.0, cy=24.2, dust=True, spin=True):
    """The rolled-up ball: strapped plates round a hub, a third of a turn per loop."""
    p = Q(40, 40)
    cx = 20.0
    X, Y = R.grid(40, 40)
    dx, dy = X - cx, Y - cy
    d = np.hypot(dx, dy) / r
    a = np.arctan2(dy, dx) / (2 * math.pi) * 6 - k * 0.5 - d * 0.7
    sec = np.floor(a).astype(int) % 6
    loc = a - np.floor(a)
    ball = d <= 1
    if dust:
        for j, (x, y, rr) in enumerate(((5, 36, 2.2), (9, 37, 1.6), (4, 31, 1.2))):
            q = (k + j) % 4
            p.put(p.ell(x - q * 0.4 + 1, y - q * 0.7, rr * (1 - q * 0.12), rr * 0.8), FOAM if j != 1 else SHELL_R[4])
    p.put(R.dilate(ball) & ~ball, OUT)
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
                if 1 < pt[0] < 38 and 1 < pt[1] < 37:
                    p.under(p.px(*pt), FOAM)
    return p.done(True, "ballast_roll")


def ballast_dizzy(f, wave=1.0, fade=0.0, stars=True, eye="spin", crack=0, light=None):
    """On its back: the dome is a bowl, the soft belly shows, legs row in the air."""
    p = Q(40, 40)
    X, Y = R.grid(40, 40)
    cx = 19.0 + math.sin(f * math.pi / 2) * 1.0 * wave
    cy = 25.0
    for i, dx in enumerate((-9, -4.5, 3, 7.5)):
        w = math.sin(f * math.pi / 2 + i * 1.7) * 2.6 * wave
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
        x, y = cx + dx, cy + dy + math.sin(f * 1.57 + j) * 0.8 * wave
        p.put(p.line((cx + 10.5, cy), (x, y)), WINE_R[4])
        p.ball(x, y, 2.1, 2.1, SHELL_R)
        p.dot(x + (0.7, 0, -0.7, 0)[f % 4], y + (0, 0.7, 0, -0.7)[f % 4], OUT)
    if stars:
        for j in range(3):
            a = f * math.pi / 2 / 1.5 + j * 2.094
            x, y = cx + 2 + 9 * math.cos(a), 7.5 + 2.8 * math.sin(a)
            p.put((p.line((x - 1, y), (x + 1, y)) | p.line((x, y - 1), (x, y + 1))), L_C)
            p.dot(x, y, L_W)
    return p.done(True, "ballast_dizzy", fade, 53, light)


def ballastback_frames():
    idle = [ballastback(bob=b, claw=c) for b, c in ((0, 0.2), (0.5, 0.25), (1, 0.35), (0.5, 0.25))]
    walk = [ballastback(i / 6, True, bob=(0, -0.6, 0, 0, -0.6, 0)[i], claw=0.3) for i in range(6)]
    tuck = [ballastback(tuck=0.3, claw=0.7, bob=-1.5, lean=-1), ballastback(tuck=0.7, claw=0.2, squash=0.8, bob=1),
            ballast_roll(0, 13.4, 24.8, False, False)]
    roll = [ballast_roll(k) for k in range(4)]
    dizzy = [ballast_dizzy(f) for f in range(4)]
    hurt = [ballastback(tuck=0.25, claw=0.9, eye="x", bob=1, lean=-1, squash=0.4)]
    death = [ballastback(tuck=0.1, claw=1.0, eye="x", bob=-1.5, lean=-1),
             ballast_dizzy(1, 1.0, stars=False, crack=1), ballast_dizzy(2, 0.5, stars=False, crack=2, light=(20, 14)),
             ballast_dizzy(0, 0.0, stars=False, crack=2, fade=0.35, light=(21, 9)),
             ballast_dizzy(0, 0.0, stars=False, crack=2, fade=0.75, light=(20, 5))]
    return [("idle", idle, 4, True), ("walk", walk, 9, True), ("tuck", tuck, 5, False), ("roll", roll, 16, True),
            ("dizzy", dizzy, 6, True), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Knelljelly (40x40, centred): a jelly shaped like a verdigris bell, a light for a clapper
# ---------------------------------------------------------------------------

def knelljelly(ph=0.0, w=9.5, h=13.0, cy=15.0, lit=0.3, swing=0.0, spread=0.0, limp=0.0, tilt=0.0, eye="open",
               fade=0.0, ring=0.0, light=None, clap=True, tl=1.0):
    """w/h: bell size; spread: tentacles flung out stiff (charge); limp: hanging dead straight."""
    p = Q(40, 40)
    cx = 20.0
    rim_y = cy + h * 0.45
    U, V = p.xf(cx, rim_y, tilt)
    hh = np.clip(V / h, 0, 1)
    W = w * (0.80 * np.power(np.clip(1 - hh ** 2.6, 0, 1), 0.5) + 0.34 * np.exp(-hh * 6.5))
    wav = 0.7 * np.sin(U * 1.4 + ph * 6.283)
    bell = (V >= -0.2 + wav * 0.5) & (V <= h) & (np.abs(U) <= W)
    inv = lambda u, v: (cx + u * math.cos(math.radians(tilt)) + v * math.sin(math.radians(tilt)),  # noqa: E731
                        rim_y + u * math.sin(math.radians(tilt)) - v * math.cos(math.radians(tilt)))
    if ring > 0:
        for rr in (ring, ring * 0.72):
            m = p.ell(cx, cy + 2, rr, rr) & ~p.ell(cx, cy + 2, rr - 1.3, rr - 1.3)
            seg = (np.arctan2(*(R.grid(40, 40)[1] - cy, R.grid(40, 40)[0] - cx)) * 6 / math.pi).astype(int) % 2 == 0
            p.under(m & seg & p.rect(1, 1, 38, 38), L_M if rr == ring else L_C)
    # tentacles: five threads
    for i in range(5):
        k = (i - 2) / 2
        ln = (15 if i % 2 == 0 else 12) * tl * (1 - 0.25 * spread)
        pts = []
        for j in range(9):
            t = j / 8
            sx = math.sin(ph * 6.283 - t * 4.2 + i * 0.9) * 2.0 * t * (1 - spread) * (1 - limp)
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
        p.put(R.dilate(p.ell(c[0], c[1], rr, rr)), OUT)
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
        e = inv(dx * w / 9.5, h * 0.52)
        if eye == "open":
            p.put(p.px(*e) | p.px(e[0], e[1] + 1), OUT)
        elif eye == "x":
            p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])) | p.line((e[0], e[1] - 1), (e[0], e[1] + 1)), OUT)
        else:
            p.put(p.line((e[0] - 1, e[1]), (e[0] + 1, e[1])), OUT)
    return p.done(False, "knelljelly", fade, 55, light)


def knelljelly_frames():
    drift = []
    for i in range(6):
        s = 0.5 + 0.5 * math.cos(i / 6 * 6.283)            # 1 relaxed (wide), 0 squeezed (tall)
        drift.append(knelljelly(i / 6, 8.4 + 2.2 * s, 14.2 - 2.2 * s, 14.6 + 1.2 * s, 0.3, swing=0.5 * math.sin(i * 1.047)))
    charge = [knelljelly(0.1 * i, w, h, 16.5, l, spread=sp, eye="shut", swing=sw) for i, (w, h, l, sp, sw) in
              enumerate(((10.5, 13, 0.5, 0.3, -0.3), (12, 14, 0.7, 0.6, -0.6), (13.2, 15, 0.88, 0.85, -0.9), (14.2, 16, 1.0, 1.0, -1.1)))]
    toll = [knelljelly(0.3, 14.5, 9.5, 18, 1.0, swing=1.2, spread=1.0, eye="shut", ring=13),
            knelljelly(0.5, 13.0, 11, 17, 0.8, swing=-0.8, spread=0.7, eye="shut", ring=18.4),
            knelljelly(0.7, 11.0, 12.5, 16, 0.5, swing=0.5, spread=0.3, eye="shut")]
    recover = [knelljelly(0.1, 8.0, 10.5, 16, 0.0, limp=1.0, tilt=14, eye="shut", swing=0.6),
               knelljelly(0.3, 7.6, 10.0, 17.5, 0.0, limp=1.0, tilt=18, eye="shut", swing=0.7),
               knelljelly(0.5, 8.2, 11.5, 16, 0.15, limp=0.5, tilt=8, eye="open", swing=0.2)]
    hurt = [knelljelly(0.4, 11.0, 9.5, 16, 0.3, tilt=-18, eye="x", spread=0.4)]
    death = [knelljelly(0.4, 11.5, 9.0, 16, 0.6, tilt=-20, eye="x", spread=0.6),
             knelljelly(0.6, 9.0, 11.0, 18, 0.2, tilt=30, eye="x", limp=0.6),
             knelljelly(0.6, 9.0, 8.0, 22, 0.0, tilt=62, eye="x", limp=1.0, clap=False, light=(20, 14), tl=0.8),
             knelljelly(0.6, 9.0, 7.0, 24, 0.0, tilt=80, eye="x", limp=1.0, clap=False, light=(21, 9), fade=0.35, tl=0.7),
             knelljelly(0.6, 9.0, 6.0, 25, 0.0, tilt=88, eye="x", limp=1.0, clap=False, light=(20, 5), fade=0.75, tl=0.6)]
    return [("drift", drift, 6, True), ("charge", charge, 4, False), ("toll", toll, 12, False),
            ("recover", recover, 3, False), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Inkcuttle (48x48, centred): mantle behind, arms and one large eye to the front
# ---------------------------------------------------------------------------

def inkcuttle(ph=0.0, mode="swim", swell=0.0, long=0.0, dx=0.0, cy=23.5, tilt=0.0, bead=0.0, eye="open", fade=0.0,
              light=None, limp=0.0, stripes=0.5):
    p = Q(48, 48)
    hx_ = 28.5 + dx                                       # head centre
    H = p.xf(hx_, cy, tilt)
    to = lambda u, v: (hx_ + u * math.cos(math.radians(tilt)) + v * math.sin(math.radians(tilt)),  # noqa: E731
                       cy + u * math.sin(math.radians(tilt)) - v * math.cos(math.radians(tilt)))
    U, V = H
    rx, ry = 10.6 + long * 1.8, 6.6 + swell * 2.4 - long * 1.8
    mc = -rx * 0.86 - 1.5
    X, Y = R.grid(48, 48)
    # arms
    n = 6
    for i in range(n):
        k = (i - (n - 1) / 2) / ((n - 1) / 2)
        pts = []
        for j in range(9):
            t = j / 8
            if mode == "swim":
                u, v = 4 + t * 11, k * (3 + 3.5 * t) - t * 1.5 + math.sin(ph * 6.283 - t * 4 + i) * 1.7 * t
            elif mode == "aim":
                u, v = 4 + t * 12, k * 3.6 * (1 - t) ** 0.7 + k * 1.8 * math.sin(t * math.pi)
            elif mode == "spit":
                u, v = 4 + t * (7.5 - 3.0 * abs(k)) + 1.2 * math.sin(t * 3), k * (3 + 10.5 * t)
            elif mode == "jet":
                u, v = 4 + t * (11.5 + 1.5 * (i % 2)), k * (3 - 1.6 * t) + math.sin(ph * 6.283 + t * 6 + i) * 0.5
            else:                                          # limp
                u, v = 4 + t * 7, k * 3 - t * t * 9 - (i % 2)
            pts.append(to(u, v))
        p.path(pts, 1.6, 0.5, SHELL_R if i % 2 == 0 else FLESH_R)
        if mode in ("spit",):
            p.put(p.ell(pts[-1][0], pts[-1][1], 0.9, 0.9), BRASS_R[5])
    # frill fins along the mantle (behind it)
    fr = 2.6 + 0.9 * np.sin(U * 1.15 + ph * 6.283) * (1 - long * 0.6)
    e = ((U - mc) / (rx + 1.6)) ** 2 + (V / (ry + fr)) ** 2 <= 1
    p.tone(e, BRASS_R, 0.42 + 0.3 * (V / (ry + 3)) + 0.18 * np.sin(U * 1.15 + ph * 6.283))
    # mantle: a pointed oval, wine tiger-stripes over the back
    mn = (((U - mc) / rx) ** 2 + (V / (ry * (1 - 0.14 * (U - mc) / rx * -1))) ** 2 <= 1) | \
         ((U < mc - rx * 0.4) & (np.abs(V) < (U - (mc - rx - 3)) * 0.42) & (U > mc - rx - 3))
    p.tone(mn, SHELL_R, 0.55 + 0.42 * V / ry + 0.08 * (U - mc) / rx)
    st = mn & (V > -ry * 0.1) & (np.sin((U + V * 0.55) * 1.35) > (0.55 - stripes * 0.4)) & (V < ry * 0.93)
    p.put(st, WINE_R[4])
    p.put(st & (V > ry * 0.62), WINE_R[5])
    # head
    h = to(0.5, 0.0)
    p.ball(h[0], h[1], 5.6, 5.2, SHELL_R)
    p.put(p.ell(*to(1.0, 4.0), 3.4, 1.0) & p.ell(h[0], h[1], 5.6, 5.2), WINE_R[4])
    ex, ey = to(1.4, 0.6)
    if eye in ("open", "aim"):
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
            p.tone(p.ell(q[0], q[1], r, r * 0.8) & (p.rgba[..., 3] == 0) & p.rect(2, 2, 45, 45), INK_R, 0.5, outline=False)
        for y, x0, x1 in ((cy - 9, 18, 30), (cy + 9, 16, 28), (cy - 12, 26, 36)):
            p.under(p.line((x0 + dx, y), (x1 + dx, y)), FOAM)
    return p.done(False, "inkcuttle", fade, 57, light)


def inkcuttle_frames():
    swim = [inkcuttle(i / 6, cy=23.5 + math.sin(i / 6 * 6.283) * 0.8) for i in range(6)]
    aim = [inkcuttle(0.0, "aim", 0.4, dx=-1, bead=1.2, eye="aim", tilt=2, stripes=0.7),
           inkcuttle(0.2, "aim", 0.8, dx=-1.5, bead=1.9, eye="aim", tilt=3, stripes=0.9),
           inkcuttle(0.4, "aim", 1.1, dx=-2, bead=2.4, eye="aim", tilt=3, stripes=1.1)]
    spit = [inkcuttle(0.5, "spit", -0.4, dx=-1, eye="open", long=0.2), inkcuttle(0.7, "spit", -0.1, dx=-2, eye="open")]
    jet = [inkcuttle(0.0, "jet", 0.0, long=1.0, dx=0.6, eye="shut"), inkcuttle(0.35, "jet", 0.0, long=0.8, dx=0, eye="shut")]
    hurt = [inkcuttle(0.3, "spit", 0.3, dx=-2, eye="x", tilt=-14)]
    death = [inkcuttle(0.3, "spit", 0.5, dx=-2, eye="x", tilt=-18),
             inkcuttle(0.4, "limp", -0.3, dx=-1, eye="x", tilt=24, cy=24),
             inkcuttle(0.4, "limp", -0.8, dx=-3, eye="x", tilt=52, cy=28, light=(27, 13)),
             inkcuttle(0.4, "limp", -1.2, dx=-4, eye="x", tilt=70, cy=30, light=(28, 9), fade=0.35),
             inkcuttle(0.4, "limp", -1.4, dx=-4, eye="x", tilt=78, cy=31, light=(27, 5), fade=0.75)]
    return [("swim", swim, 8, True), ("aim", aim, 5, False), ("spit", spit, 10, False), ("jet", jet, 10, True),
            ("hurt", hurt, 1, False), ("death", death, 8, False)]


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
        o.append((c[0] + rx * math.cos(a), c[1] - ry * math.sin(a)))
        q = 1 - w * math.sin(math.pi * min(1, t * 0.62 + 0.02))
        i_.append((c[0] + rx * q * math.cos(a), c[1] - ry * q * math.sin(a)))
    m = p.poly(o + i_[::-1])
    p.under(m, col)
    return m


def ferryman(master=False, hip=(25, 45), lean=6, feet=((21, 0), (30, 0)), grip=(35, 44), ang=88, front=29, back=17,
             hold=(0, 7), nod=0.0, f=0, oar_behind=False, eye="open", smear=None, fade=0.0, light=None, arm2=None,
             lamp=True, splash=0, toss=None, loose=False, cape=0.0, tag=None):
    p = Q(64, 64)
    big = 1.0 if master else 0.0
    tl = 12.5 + big * 2.5
    hx0, hy0 = hip[0], hip[1] - big * 1.5
    la = math.radians(lean)
    up = (math.sin(la), -math.cos(la))
    rt = (math.cos(la), math.sin(la))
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
        boot = p.taper((ft[0] - 0.6, ft[1]), (ft[0] + 2.8, ft[1] + 0.3), 1.9, 1.5) & p.rect(0, 0, 63, 62)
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
    ho = (nk[0] + math.sin(a) * 4.6, nk[1] - math.cos(a) * 4.6)
    HU, HV = p.xf(ho[0], ho[1], hl)
    hat = lambda u, v: (ho[0] + math.cos(a) * u + math.sin(a) * v, ho[1] + math.sin(a) * u - math.cos(a) * v)  # noqa: E731
    if master:
        p.ball(ho[0], ho[1], 4.6, 4.8, BRASS_R)
        # beard: a white weed-tangled wedge down the chest
        beard = p.poly([hat(-1.5, -0.8), hat(5.4, -0.6), hat(5.6, -4.5), hat(3.4, -9.5), hat(1.0, -7.0), hat(-1.6, -5)])
        p.tone(beard, SHELL_R, 0.92 - 0.035 * (R.grid(64, 64)[1] - ho[1]))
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
            if x < 62:
                p.put(p.ell(x, y, 1.3, 1.3), FOAM if k % 2 else SHELL_R[5])
        p.put(p.line((49 - splash, 62), (62, 62)), FOAM)
    return p.done(True, tag or ("ferrymaster" if master else "oarsman"), fade, 59, light)


def _ferry_rows(master):
    F = lambda **k: ferryman(master, **k)  # noqa: E731
    up = 2 if master else 0
    idle = [F(hip=(25, 45 + b), grip=(35 + up, 43 + b - up), front=28, back=18 + up - b, ang=88, f=i)
            for i, b in enumerate((0, 0.5, 1, 0.5))]
    walk = []
    for i in range(6):
        ph = i / 6 * 2 * math.pi
        b = -0.8 * abs(math.sin(ph))
        ft = lambda q: (25.5 + 6.0 * math.cos(q), max(0.0, math.sin(q)) * 3.0)  # noqa: E731
        lift = 1.6 * max(0.0, math.sin(ph + 0.6))
        walk.append(F(hip=(25, 45 + b), lean=11, feet=(ft(ph), ft(ph + math.pi)), grip=(35.5 + up + 1.6 * math.cos(ph), 43 - up + b),
                      ang=86 - 7 * math.cos(ph), front=28, back=17 + up - lift, f=i, cape=1.2 + 0.8 * math.sin(ph)))
    # sweep: crouch, the oar dragged back low behind -> a flat arc at shin height
    sw_w = [F(hip=(26, 46), lean=14, feet=((19, 0), (33, 0)), grip=(27, 45), ang=150, front=25, back=11, hold=(0, 6), f=0),
            F(hip=(26.5, 48), lean=24, feet=((18, 0), (35, 0)), grip=(26, 49), ang=176, front=23, back=14, hold=(0, 6), f=1),
            F(hip=(26.5, 49.5), lean=32, feet=((17, 0), (36, 0)), grip=(26, 52), ang=190, front=23, back=15, hold=(0, 6), f=2, eye="wide")]
    sw = [F(hip=(28, 48.5), lean=28, feet=((19, 0), (38, 0)), grip=(33, 51), ang=318, front=14, back=9, hold=(0, 5), f=0, eye="wide", cape=1,
            smear=[((29, 55), 27, 5.5, 185, 318, 0.4)]),
          F(hip=(29, 48), lean=26, feet=((19, 0), (39, 0)), grip=(36, 52), ang=350, front=25.5, back=12, hold=(0, 6), f=1, eye="wide", cape=2.5,
            smear=[((30, 54), 31, 7, 200, 352, 0.42)]),
          F(hip=(29, 47.5), lean=18, feet=((19, 0), (39, 0)), grip=(38, 48), ang=16, front=23, back=12, hold=(0, 6), f=2, cape=1.5,
            smear=[((30, 53), 31, 8, 300, 368, 0.22)])]
    # overhead: drawn up tall, the oar high behind the head -> a straight chop into the ground
    ov_w = [F(hip=(25, 44), lean=0, grip=(33, 33 - up), ang=72, front=25 - up, back=11, hold=(0, 6), f=0),
            F(hip=(24, 43), lean=-8, feet=((19, 0), (30, 0.5)), grip=(28, 21 - up), ang=108, front=16, back=10, hold=(0, -6), f=1),
            F(hip=(23.5, 43), lean=-14, feet=((19, 0), (31, 2.5)), grip=(24, 18.5 - up), ang=146, front=19, back=11, hold=(0, -7), f=2,
              eye="wide")]
    ov = [F(hip=(27, 45), lean=14, feet=((19, 0), (37, 0)), grip=(40, 29), ang=42, front=22, back=10, hold=(0, -7), f=0, eye="wide", cape=2.5,
            smear=[((30, 34), 29, 29, 128, 44, 0.2)]),
          F(hip=(28, 49), lean=40, feet=((18, 0), (39, 0)), grip=(41, 51), ang=335, front=20.5, back=13, hold=(0, -7), f=1, eye="wide", cape=3.5,
            smear=[((29, 45), 32, 32, 70, -18, 0.17)], splash=2),
          F(hip=(28, 49.5), lean=42, feet=((18, 0), (39, 0)), grip=(41, 52), ang=338, front=20.5, back=13, hold=(0, -7), f=2, cape=1, splash=1)]
    # recover: both hands stacked on the upright oar, bent over it
    rec = [F(hip=(24, 47 + b), lean=30 + b * 2, nod=22, feet=((19, 0), (30, 0)), grip=(41, 41 + b), ang=82, front=25, back=20 - b, hold=(0, 3),
             f=i, eye="shut") for i, b in enumerate((0, 1, 2))]
    hurt = [F(hip=(23, 46), lean=-18, nod=-10, feet=((20, 0), (31, 1)), grip=(33, 38), ang=58, front=24, back=14, hold=(0, 6), f=1, eye="x")]
    flat = dict(grip=(34, 60), ang=2, front=26, back=16, loose=True, eye="x", lamp=False)
    death = [F(hip=(22, 46), lean=-24, nod=-14, feet=((20, 0), (31, 2)), grip=(34, 36), ang=48, front=24, back=14, hold=(0, 6), f=0, eye="x"),
             F(hip=(24, 53), lean=8, nod=26, feet=((14, 0), (31, 0)), grip=(35, 47), ang=80, front=27, back=14, hold=(0, 3), f=1, eye="x"),
             F(hip=(25, 57), lean=38, nod=30, feet=((13, 0), (30, 0)), f=2, light=(33, 27), **flat),
             F(hip=(25, 59), lean=66, nod=16, feet=((13, 0), (29, 0)), f=0, light=(34, 17), fade=0.35, **flat),
             F(hip=(25, 59.5), lean=74, nod=10, feet=((13, 0), (29, 0)), f=0, light=(33, 7), fade=0.66, **flat)]
    rows = [("idle", idle, 4, True), ("walk", walk, 8, True), ("sweep_windup", sw_w, 5, False), ("sweep", sw, 12, False),
            ("over_windup", ov_w, 4, False), ("overhead", ov, 12, False), ("recover", rec, 3, False), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]
    if master:
        st = dict(ang=90, front=28, back=19, lamp=False)
        thw = [F(hip=(24.5, 45), lean=-2, grip=(37, 42), arm2=(37, 42), toss=((27, 33), 1), f=0, **st),
               F(hip=(23.5, 45), lean=-12, feet=((18, 0), (30, 0)), grip=(37, 42), arm2=(37, 42), toss=((13, 27), 1), f=1, **st),
               F(hip=(22.5, 46), lean=-22, nod=8, feet=((17, 0), (31, 2)), grip=(37, 42), arm2=(37, 42), toss=((8.5, 21), 2), f=2, eye="wide", **st)]
        st = dict(ang=98, front=26, back=18, lamp=False, oar_behind=True)
        th = [F(hip=(27, 46), lean=24, feet=((18, 1), (36, 0)), grip=(35, 43), arm2=(35, 43), toss=((45, 27), 0), f=0, eye="wide", cape=3,
                smear=[((27, 34), 25, 22, 150, 22, 0.16, L_M)], **st),
              F(hip=(27.5, 46.5), lean=28, feet=((18, 2), (36, 0)), grip=(35, 43), arm2=(35, 43), toss=((45, 38), 0), f=1, cape=2, **st)]
        rows += [("throw_windup", thw, 5, False), ("throw", th, 8, False)]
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
        edge = s * (0.98 + 0.06 * np.cos(th_ * 11))
        m = (r <= edge) & (U >= -0.4) & (V > -0.8)
        p.tone(m, warm, 0.72 - 0.25 * (V < s * 0.4) + 0.2 * (V / (2 * s)) - 0.3 * (U / s) * (sgn < 0) - (0.2 if dull else 0))
        rib = m & (np.cos(th_ * 11) < -0.55) & (V > s * 0.5)
        p.put(rib, warm[4 if sgn > 0 else 3])
        p.put(m & (V > s * 1.4) & (r > edge - 1.2), warm[6])
        if sp == 0 and sgn > 0:
            p.put(m & (U < 0.6) & (V > s * 0.3), warm[2])
    if op > 0.3:                                       # the pearl
        c = pol(o, ang, s * 0.95)
        rr = s * (0.24 + 0.16 * op)
        p.put(R.dilate(p.ell(c[0], c[1], rr, rr)), OUT)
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


def brinechoir(ph=0.0, walk=False, bob=0.0, ops=(0.1, 0.1, 0.1, 0.1), sway=0.0, eye="open", sing=False, fade=0.0,
               light=None, sag=0.0, puff=0.0, notes=(), rays=0.0, spread=0.0, dull=False, lean=0.0):
    p = Q(48, 48)
    cx, cy = 23.0 + lean, 35.5 + bob
    # legs
    for near in (False, True):
        for i, dx in enumerate((-8, -3, 4, 9)):
            q = ph + (0.5 if (i % 2) ^ near else 0.0)
            sx = 2.2 * math.cos(2 * math.pi * q) if walk else 0.0
            lift = max(0.0, math.sin(2 * math.pi * q)) * 2.4 if walk else 0.0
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
    _clam(p, (cx - 0.5, cy - 8 + sag * 6), 92 + S * 5 - sag * 10, 7.8, ops[0], eye, sing, dull)
    _clam(p, (cx - 9.0, cy - 3 + sag * 2), 128 + S * 5 + sag * 34 + spread * 8, 5.4, ops[1], eye, sing, dull, "flesh")
    _clam(p, (cx + 9.0, cy - 4.5 + sag * 2), 54 + S * 5 - sag * 34 - spread * 8, 5.6, ops[2], eye, sing, dull, "brass")
    # stump: a barnacled rock hugged by a brass ring
    st = p.ell(cx, cy, 11.0, 5.6 - sag)
    p.tone(st, WINE_R, p.ball_t(cx, cy, 11, 6) + 0.12)
    U = R.grid(48, 48)
    p.put(st & (np.abs(U[1] - cy - 1.6) < 1.0), BRASS_R[4])
    p.put(st & (np.abs(U[1] - cy - 1.0) < 0.5), BRASS_R[5])
    barnacle(p, cx - 6, cy - 1.5, 1.8, sing)
    barnacle(p, cx - 1.5, cy + 0.2, 1.5, sing)
    # the smallest one sits in front
    _clam(p, (cx + 7.0, cy + 1.0 + sag), 14 + S * 4 - sag * 20 + (10 if puff else 0), 4.8 + (1.0 if puff else 0), ops[3], eye, sing, dull)
    for x, y, c in notes:
        _note(p, x, y, L_C if c else L_W)
    if puff > 0:
        for k in range(6):
            r = (2.6 - k * 0.2) * (0.6 + puff * 0.5)
            x, y = cx + 14 + puff * k * 1.5, cy - 5 + math.sin(k * 2.3) * (2 + puff * 2.4)
            if x + r < 46.5:
                p.put(p.ell(x, y, r, r * 0.85), (SHELL_R[6], FOAM, SHELL_R[5])[k % 3])
    return p.done(True, "brinechoir", fade, 61, light)


def brinechoir_frames():
    c = 0.12
    idle = [brinechoir(bob=b, sway=s, ops=o) for b, s, o in
            ((0, 0, (c, c, c, c)), (0.5, 0.4, (c, 0.3, c, c)), (1, 0, (c, c, c, 0.3)), (0.5, -0.4, (c, c, 0.3, c)))]
    walk = [brinechoir(i / 6, True, bob=(0, -0.7, 0, 0, -0.7, 0)[i], sway=0.8 * math.sin(i * 1.047)) for i in range(6)]
    nt = [((7, 14, 0), (39, 12, 1)), ((5, 10, 1), (40, 8, 0), (31, 8, 1)), ((9, 7, 0), (42, 15, 1)), ((6, 17, 1), (36, 6, 0))]
    chant = [brinechoir(bob=(0, -0.5, -1, -0.5)[i], sway=(1.6, 0.6, -1.6, -0.6)[i], eye="shut", notes=nt[i],
                        ops=((0.75, 0.3, 0.7, 0.3), (0.5, 0.7, 0.4, 0.7), (0.75, 0.3, 0.7, 0.3), (0.5, 0.7, 0.4, 0.7))[i]) for i in range(4)]
    sing = [brinechoir(bob=-1.0, eye="shut", sing=True, ops=(1, 1, 1, 1), spread=1, rays=0.4),
            brinechoir(bob=-1.5, eye="shut", sing=True, ops=(1.1, 1.1, 1.1, 1.1), spread=1.4, rays=1.0, notes=((4, 9, 0), (42, 9, 0))),
            brinechoir(bob=-0.5, eye="shut", sing=True, ops=(0.8, 0.8, 0.8, 0.8), spread=0.8, rays=0.0, notes=((3, 5, 1), (43, 5, 1)))]
    puff = [brinechoir(bob=1, lean=-2, ops=(c, c, c, 0.0), eye="open", sag=0.2), brinechoir(bob=0, lean=1, ops=(0.3, 0.3, 0.3, 1.0), puff=0.5, eye="shut"),
            brinechoir(bob=0, lean=0, ops=(0.3, 0.3, 0.3, 0.8), puff=1.0, eye="shut")]
    recover = [brinechoir(bob=1.5, sag=0.55, ops=(0.3, 0.3, 0.3, 0.3), eye="shut", dull=True), brinechoir(bob=1, sag=0.3, ops=(c, c, c, c), eye="shut")]
    hurt = [brinechoir(bob=1, lean=-2, sag=0.25, ops=(0.6, 0.5, 0.6, 0.5), eye="x", sway=2.5)]
    death = [brinechoir(bob=0, lean=-2, ops=(0.9, 0.8, 0.9, 0.8), eye="x", sway=3),
             brinechoir(bob=3, sag=0.6, ops=(0.5, 0.4, 0.5, 0.4), eye="x"),
             brinechoir(bob=5, sag=1.0, ops=(0.25, 0.2, 0.25, 0.2), eye="x", dull=True, light=(23, 14)),
             brinechoir(bob=6, sag=1.2, ops=(c, c, c, c), eye="x", dull=True, light=(24, 9), fade=0.35),
             brinechoir(bob=6, sag=1.3, ops=(c, c, c, c), eye="x", dull=True, light=(23, 5), fade=0.68)]
    return [("idle", idle, 4, True), ("walk", walk, 9, True), ("chant", chant, 6, True), ("sing", sing, 8, False),
            ("puff", puff, 7, False), ("recover", recover, 3, False), ("hurt", hurt, 1, False), ("death", death, 8, False)]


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
LEG_R = COAT_R


def _tube(p, pts, r0, r1, rmp, outline=True):
    n = len(pts) - 1
    rs = [r0 + (r1 - r0) * i / n for i in range(n + 1)]
    ms = [p.taper(a, b, rs[i], rs[i + 1]) for i, (a, b) in enumerate(zip(pts, pts[1:]))]
    al = np.zeros_like(ms[0])
    for m in ms:
        al |= m
    if outline:
        p.put(R.dilate(al) & ~al, OUT)
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        p.limb(a, b, rs[i], rs[i + 1], rmp, outline=False)
    return al


def _great_claw(p, sh, wr, ang, op, s, rmp=SHELL_R, tip=WINE_R, bend=1):
    """Arm from sh to the wrist wr, then a pincer pointing along ang (0 right, 90 up)."""
    el = ik(sh, wr, 19, 19, bend)
    _tube(p, [sh, el, wr], s * 0.42, s * 0.34, LEG_R)
    p.ball(el[0], el[1], s * 0.46, s * 0.46, rmp)
    c = pol(wr, ang, s * 0.9)
    # lower (moving) finger behind, upper (fixed) one in front; both curve toward each other
    for up, a0, r in ((False, -28 - op * 22, 0.46), (True, 26 + op * 13, 0.60)):
        k = 1 if up else -1
        b = pol(c, ang + a0 * 1.1, s * 0.72)
        m1 = pol(b, ang + a0 + k * 10, s * 0.75)
        t = pol(m1, ang + a0 - k * 34, s * 0.85)
        pts = bez(b, pol(b, ang + a0 + k * 18, s * 0.5), m1, t, 7)
        al = _tube(p, pts, s * r, s * 0.12 + 0.6, rmp)
        far = al & p.ell(t[0], t[1], s * 0.5, s * 0.5)
        p.tone(far, tip, p.ball_t(t[0], t[1], s * 0.5, s * 0.5) + 0.12, outline=False)
        for j in (2, 4):                             # teeth on the inner edge
            q = pol(pts[j], ang + a0 - k * 90, s * r * (1 - j * 0.09))
            p.put(p.ell(q[0], q[1], 1.3, 1.3), rmp[6])
    m = p.ell(c[0], c[1], s * 0.98, s * 0.76, -math.radians(ang))
    p.tone(m, rmp, p.ball_t(c[0], c[1], s, s * 0.85))
    for k, (u, v) in enumerate(((-0.35, 0.25), (0.1, 0.4), (-0.05, -0.05), (0.42, 0.1))):
        a = math.radians(ang)
        x = c[0] + s * (u * math.cos(a) - v * math.sin(a))
        y = c[1] - s * (u * math.sin(a) + v * math.cos(a))
        p.put(p.ell(x, y, 1.2, 1.0), rmp[3])
    return c


def _brick(p, x, y, r, k):
    """A tumbling block of the tower."""
    a = k * 1.1
    pts = [(x + r * math.cos(a + q) * (1.25 if i % 2 else 1), y + r * math.sin(a + q)) for i, q in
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
    p.put(R.dilate(m) & ~m, OUT)
    q = U / W
    t = 0.54 + 0.44 * np.sin(np.clip(q, -1, 1) * 1.35)
    row = np.floor(V / 5.0)
    ub = np.arcsin(np.clip(q, -1, 1)) * 4.2 + 0.5 * (row % 2)
    t = t + np.sin(np.floor(ub) * 5.3 + row * 9.1) * 0.05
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
    loc = lambda u, v: (o[0] + u * math.cos(math.radians(lean)) + v * math.sin(math.radians(lean)),  # noqa: E731
                        o[1] + u * math.sin(math.radians(lean)) - v * math.cos(math.radians(lean)))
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
    loc = lambda u, v: (o[0] + u * math.cos(math.radians(lean)) + v * math.sin(math.radians(lean)),  # noqa: E731
                        o[1] + u * math.sin(math.radians(lean)) - v * math.cos(math.radians(lean)))
    lamp = loc(0, 70)
    if flare > 0:
        _rays(p, lamp, 13, 15 + flare * 13, 16, f * 11)
    cut = None
    if phase == 2:
        cut = lambda U, V: ((U < -3.5 - np.abs(V - 39) * 0.55 + 2.4 * np.sin(V * 1.3)) & (V > 27) & (V < 52)) | \
                           ((U > 8.5 + np.abs(V - 19) * 0.5 + 1.2 * np.sin(V * 1.7)) & (V > 11) & (V < 27))  # noqa: E731
        IU, IV = p.xf(o[0], o[1], lean)
        ins = (IV > 8) & (IV < 55) & (np.abs(IU) < 14.5 - IV * 0.09)
        p.put(R.dilate(ins) & ~ins, OUT)
        p.tone(ins, GLOW_R, 0.5 + 0.03 * IU + 0.16 * np.sin(IV * 0.5 + f * 1.57), outline=False)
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
        a, w = loc(u, v), 1.5 * math.sin(f * 1.4 + i)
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
    loc = lambda u, v: (o[0] + u * math.cos(math.radians(lean)) + v * math.sin(math.radians(lean)),  # noqa: E731
                        o[1] + u * math.sin(math.radians(lean)) - v * math.cos(math.radians(lean)))
    d = h - 31
    c = loc(0, 35 + d)
    # the inside of the far wall, and the lights in it
    ins = p.poly([loc(u, v + d) for u, v in ((-14, 26), (-14, 39), (-9, 36), (-3, 41), (3, 36), (8, 41), (14, 38), (14, 26))])
    p.tone(ins, WINE_R, 0.3)
    if lit > 0:
        p.put(p.ell(c[0], c[1], 9 * lit + 2, 6 * lit + 1) & ins, L_M)
        for k in range(4):
            q = loc(-9 + k * 6, 35 + d + 2.6 * math.sin(f * 1.5 + k * 1.9))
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


LAMPS = {}         # (phase, pose) -> lamp centre of the first frame, for the manifest


def falselight(phase=1, pose="idle", f=0, ph=None, crouch=0.0, dx=0.0, rear=0.0, lean=None, claw=None, far=None, mouth=0.0,
               lit=None, flare=0.0, lift=0.0, eye="open", glowing=0.0, legs="stand", water=0.0, motes=0.0, streak=False,
               dust=0.0, fade=0.0, lamp=None, chunks=0.0, stump=None, souls=(), column=0.0, cracked=0, abdomen=True,
               no_lamp=False, rest=0.0, held_flare=None,
               stump_h=31):
    """claw: near claw (x, y, ang, open) relative to the body; far: the same for the far claw;
    rear: degrees the front of the body is lifted; lamp: where the far claw holds the lamp (phase 3)."""
    p = Q(FW, FH)
    p3 = phase >= 3
    lit = ((0.45, 0.75, 1.0)[phase - 1]) if lit is None else lit
    lean = ((-7, -13, -46)[phase - 1]) if lean is None else lean
    bx, by = 98.0 + dx, (112.0 if not p3 else 108.0) + crouch + rest * 28
    a = math.radians(-rear)
    at = lambda u, v: (bx + u * math.cos(a) - v * math.sin(a), by + u * math.sin(a) + v * math.cos(a))  # noqa: E731
    if column > 0:                       # the light let go: a column standing out of the stump
        cx, cy = at(-31 - (stump_h + 1) * 0.72, -(stump_h + 1) * 0.70)
        for k, (w, c) in enumerate(((13, L_D), (9, L_M), (5, L_C), (2.2, L_W))):
            X, Y = R.grid(FW, FH)
            ww = w * column * (0.75 + 0.25 * np.sin(Y * 0.16 + f * 2 + k))
            dith = ((X.astype(int) + Y.astype(int)) % 2 == 0) if k == 0 else True
            p.put((np.abs(X - cx - 2 * np.sin(Y * 0.05 + f)) < ww) & (Y < cy + 8) & (Y > 2) & dith, c)
    # legs: three pairs, knees above the hips
    def leg(i, u, near):
        q = (0 if ph is None else ph) + (i % 2) * 0.5 + (0.5 if near else 0)
        sx = lf = 0.0
        if legs == "walk":
            sx, lf = 7.5 * math.cos(2 * math.pi * q), max(0.0, math.sin(2 * math.pi * q)) * 7
        elif legs == "run":
            sx, lf = 13 * math.cos(2 * math.pi * q), max(0.0, math.sin(2 * math.pi * q)) * 12
        spread = 1.0 + crouch * 0.012 + (0.10 if p3 else 0)
        if legs == "bunch":
            spread *= 0.72
        if legs == "buckle":
            spread *= 1.1
        hip = at(u * 0.62 + (0 if near else 5), 6)
        fo = (bx + u * 1.42 * spread + sx + (0 if near else 9), FG - 2.6 - lf)
        kn = (hip[0] * 0.38 + fo[0] * 0.62 + (4 if u > 0 else -4), min(hip[1], by + 6) - (13 if not p3 else 19) + crouch * 0.25 -
              lf * 0.8 + (14 if legs == "buckle" else 0))
        rm = LEG_R if near else ramp(LEG_R[2], LEG_R[2], LEG_R[3], LEG_R[3], LEG_R[4])
        w = 1.0 if near else 0.82
        _tube(p, [hip, kn], 5.2 * w, 4.0 * w, rm)
        _tube(p, [kn, (fo[0] * 0.8 + kn[0] * 0.2, fo[1] * 0.75 + kn[1] * 0.25), fo], 4.0 * w, 1.6 * w, rm)
        sh = SHELL_R if near else ramp(SHELL_R[2], SHELL_R[2], SHELL_R[3], SHELL_R[4], SHELL_R[4])
        p.ball(kn[0], kn[1], 4.6 * w, 4.2 * w, sh)
        p.tone(p.taper((fo[0] * 0.75 + kn[0] * 0.25, fo[1] * 0.75 + kn[1] * 0.25), fo, 2.8 * w, 1.2), sh, 0.55 if near else 0.4)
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
        _tube(p, [sh2, el, wr], 4.6, 3.8, LEG_R)
        p.ball(el[0], el[1], 5.0, 5.0, SHELL_R)
        for k in (-1, 1):
            _tube(p, bez((wr[0] + k * 2, wr[1] - 2), (wr[0] + k * 12, wr[1] - 5), (wr[0] + k * 14, wr[1] - 16), (wr[0] + k * 9, wr[1] - 23), 7),
                  3.6, 1.4, SHELL_R)
        p.ball(wr[0], wr[1] - 1, 6.4, 5.6, SHELL_R)
        _held_lamp(p, lamp_c, lit, f, flare if held_flare is None else held_flare)
    elif rest < 0.5:
        u, v, ag, op = far or (46, 2, 12, 0.25)
        _great_claw(p, sh2, at(u, v), ag + rear, op, 8.5, ramp(SHELL_R[2], SHELL_R[3], SHELL_R[3], SHELL_R[4], SHELL_R[5]))
    # the shell
    if not p3:
        to = at(-14, -4 + rest * 2)
        lamp_c = _tower(p, to, lean, phase, lit, f, lift, flare, glowing=glowing)
    elif abdomen:
        o = at(-31, 0) if stump is None else at(stump[0], stump[1])
        _stump(p, o, lean, f, 0.0 if no_lamp and column == 0 and not cracked else 0.8, cracked, stump_h)
        # soft, segmented abdomen, curling out of the broken shell
        pts = bez(at(-2, 2), at(-12, -4), at(-22, 2), (o[0] + 4, o[1] + 2), 8)
        al = _tube(p, pts, 14, 13, FLESH_R)
        for j in (2, 4, 6):
            q = pts[j]
            p.put(p.ell(q[0], q[1], 1.4, 13) & al, FLESH_R[3])
            p.put(p.ell(q[0] + 2, q[1] - 6, 1.2, 4) & al, FLESH_R[6])
    # carapace: a broad ridged shield, crusted with the rock it slept in
    if rest >= 0.5:
        mound = p.ell(92, 158, 58, 25) | p.ell(62, 156, 26, 16) | p.ell(126, 156, 30, 19)
        mound &= p.rect(0, 0, FW - 1, 158)
        X, Y = R.grid(FW, FH)
        t = 0.62 - 0.012 * (Y - 134) + 0.10 * np.sin(X * 0.21 + np.floor(Y / 6) * 1.7) + 0.003 * (X - 92)
        p.tone(mound, WINE_R, t)
        edge = mound & (~R.shift(mound, 0, 1) | ~R.shift(mound, 0, 2))
        p.put(edge, SHELL_R[5])
        p.put(mound & ~edge & ~R.shift(mound, 0, 3) & (np.sin(X * 0.9) > -0.2), SHELL_R[4])
        # what might be boulders are folded claws and knees
        for x, y, rx, ry in ((58, 150, 11, 8), (76, 152, 9, 7), (118, 148, 15, 10)):
            p.ball(x, y, rx, ry, SHELL_R, cut=p.rect(0, 0, FW - 1, 158))
            p.put(p.line((x - rx * 0.5, y + 1), (x + rx * 0.6, y - 1)), SHELL_R[3])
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
        return p.done(True, "falselight", 0.0, 63)
    c = at(6, 2)
    body = p.ell(c[0], c[1], 37 if not p3 else 31, 16.5, a) | p.ell(*at(24, 4), 19, 14.5, a)
    bt = p.ball_t(c[0], c[1], 40, 18)
    p.tone(body, LEG_R, bt)
    U = (R.grid(FW, FH)[0] - c[0]) * math.cos(a) + (R.grid(FW, FH)[1] - c[1]) * math.sin(a)
    Vv = -(R.grid(FW, FH)[0] - c[0]) * math.sin(a) + (R.grid(FW, FH)[1] - c[1]) * math.cos(a)
    plate = body & (Vv < 1 + 3.4 * np.sin(U * 0.24))
    p.tone(plate, SHELL_R, bt - 0.02 + 0.05 * np.sin(U * 0.24 + 1.5), outline=False)
    p.put((R.dilate(plate) & ~plate) & body, OUT)
    for u in (-20, -7, 6, 19):
        p.put(plate & (np.abs(U - u - Vv * 0.25) < 0.6), SHELL_R[3])
    if not p3:                                         # rock crust gripping the foot of the tower
        for u, v, rx, ry in ((-32, -9, 9, 7), (-20, -12, 10, 8), (-6, -13, 9, 7), (5, -11, 7, 6)):
            x, y = at(u, v)
            m = p.ball(x, y, rx, ry, WINE_R)
            p.put(m & ~R.shift(m, 0, 2), SHELL_R[5])
    else:
        for u, v in ((-10, -14), (2, -15), (14, -14)):     # spines, now that it is bare
            q = at(u, v)
            p.tone(p.poly([(q[0] - 4, q[1] + 4), (q[0] - 5, q[1] - 7), (q[0] + 4, q[1] + 3)]), SHELL_R, 0.75)
    for u, v, r in ((18, -9, 2.6), (13, -7, 2.0), (30, -4, 2.0)):
        barnacle(p, *at(u, v), r)
    # antennae
    for k, (l, h) in enumerate(((34, 26), (30, 15))):
        w = math.sin(f * 1.3 + k) * 3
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
        p.limb((x, mo[1] + 1 + mouth * 4), (x + 2 + math.sin(f * 1.6 + k) * 1.2, mo[1] + 8 + mouth * 4), 1.7, 0.9, SHELL_R)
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
        p.put(R.dilate(m) & ~m, OUT)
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
    _great_claw(p, sh, wr, ag + rear, op, 13.0, bend=1 if v > -10 else -1)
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
            x = 20 + k * 13.5 + 3 * math.sin(f * 1.57 + k)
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
    p.done(True, f"{pose}_{phase}.{f}", fade, 63)
    for x, y in souls:                                 # freed lights are never dimmed by the fade
        if 4 < x < FW - 4 and 4 < y < FH - 10:
            for k, r in ((L_D, 0),):
                p.under(p.line((x, y + 4), (x + math.sin(y) * 1.5, y + 11)), k)
            p.put(p.ell(x, y, 3.0, 3.4), L_M)
            p.put(p.ell(x, y, 2.1, 2.5), L_C)
            p.put(p.ell(x, y - 0.5, 1.1, 1.3), L_W)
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
        "idle": [B("idle", f, crouch=s4[f] * 0.9, eye="open", claw=(35, 17 + s4[f] * 0.6, 14, 0.15 + 0.1 * s4[f]),
                   far=(38, -9 + s4[f] * 0.5, 44, 0.2), **L(s4[f] * 0.5), **H(6, -62 + s4[f] * 0.5)) for f in range(4)],
        "walk": [B("walk", f, legs="walk", ph=f / 6, crouch=(0, 1.6, 0.6, 0, 1.6, 0.6)[f], claw=(36, 15 + (f % 3), 14, 0.2), eye=ey, far=(38, -8 + (f % 3), 42, 0.2),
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
        D(3, rear=-6, mouth=0.2, claw=(46, 6, 0, 0.4), no_lamp=True, stump_h=24, crouch=22, legs="buckle", cracked=1, chunks=0.85, column=1.1, souls=su(0.42, 10)),
        D(4, rear=-7, claw=(46, 2, -2, 0.3), no_lamp=True, stump_h=16, crouch=24, legs="buckle", cracked=1, chunks=1.05, column=0.9, souls=su(0.6, 14)),
        D(5, rear=-7, claw=(46, -1, -2, 0.2), no_lamp=True, stump_h=11, crouch=26, legs="buckle", cracked=1, chunks=1.2, column=0.35, souls=su(0.78, 17)),
        D(6, rear=-7, claw=(46, -1, -2, 0.2), no_lamp=True, stump_h=11, crouch=27, legs="buckle", cracked=1, chunks=1.3, souls=su(0.95, 20), fade=0.45),
        D(7, rear=-7, claw=(46, -1, -2, 0.2), no_lamp=True, stump_h=11, crouch=27, legs="buckle", cracked=1, chunks=1.35, souls=su(1.12, 24), fade=0.74)], 6, False))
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
        p.put(R.dilate(body) & ~body, OUT)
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
            lobes.append((x + math.cos(a + k * 1.3) * 1.2, y + math.sin(a + k * 1.9) * 1.1, rx + 0.6 * math.sin(a + k), ry + 0.6 * math.cos(a + k)))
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
            x, y = 9 + k * 7.5 + 1.5 * math.cos(a + k * 2), 16 + 5 * math.sin(a + k * 1.7)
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
        p.put(R.dilate(al) & ~al, OUT)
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
        p.put(R.dilate(m) & ~m, OUT)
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
        p.put(m & (np.cos(an * 5) > 0.86) & (np.hypot(U, V) > 2.6), SHELL_R[3])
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
        p.put(R.dilate(body) & ~body, OUT)
        p.put(body, SEA)
        p.put(body & (Y > 15 + np.sin(X * 0.5 + f * 1.57)), hx("245046"))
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
        p.put(R.dilate(m) & ~m, OUT)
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


ENEMIES = {
    "wicklure": (wicklure_frames, [18, 47], "Wicklure", "lantern mimic (ambusher)"),
    "ballastback": (ballastback_frames, [20, 39], "Ballastback", "rolling crab"),
    "knelljelly": (knelljelly_frames, [20, 20], "Knelljelly", "bell jelly, floating (anchor = cell centre)"),
    "inkcuttle": (inkcuttle_frames, [24, 24], "Inkcuttle", "ink spitter, swimming (anchor = cell centre)"),
    "oarsman": (oarsman_frames, [26, 63], "Drowned Oarsman", "duelist"),
    "brinechoir": (brinechoir_frames, [23, 47], "Brinechoir", "mender"),
    "ferrymaster": (ferrymaster_frames, [26, 63], "The Ferrymaster", "elite duelist"),
    "falselight": (falselight_frames, [96, 159], "The Falselight", "boss (beacon)"),
}

PACKED = {"falselight": 8}

FX = {
    "knelljelly_ring": (knelljelly_ring_fx, (96, 96), [48, 48], {"toll": {"fps": 14, "loop": False}}),
    "inkcuttle_bolt": (inkcuttle_bolt_fx, (16, 16), [8, 8], {"fly": {"fps": 10, "loop": True}}),
    "inkcuttle_cloud": (inkcuttle_cloud_fx, (48, 32), [24, 16], {"linger": {"fps": 6, "loop": True}}),
    "oarsman_wave": (oarsman_wave_fx, (24, 16), [12, 15], {"roll": {"fps": 12, "loop": True}}),
    "ferrymaster_lamp": (ferrymaster_lamp_fx, (16, 16), [8, 8], {"fly": {"fps": 12, "loop": True}}),
    "brinechoir_note": (brinechoir_note_fx, (16, 16), [8, 8], {"float": {"fps": 8, "loop": True}}),
    "brinechoir_puff": (brinechoir_puff_fx, (24, 24), [12, 12], {"puff": {"fps": 12, "loop": False}}),
    "falselight_barnacle": (falselight_barnacle_fx, (16, 16), [8, 8],
                            {"fly": {"fps": 10, "loop": True}, "burst": {"fps": 14, "loop": False}}),
    "falselight_flare": (falselight_flare_fx, (16, 24), [8, 18], {"fall": {"fps": 12, "loop": True}}),
    "falselight_wave": (falselight_wave_fx, (32, 24), [16, 23], {"wave": {"fps": 12, "loop": True}}),
    "falselight_beam_flash": (falselight_beam_flash_fx, (48, 48), [24, 24], {"flash": {"fps": 14, "loop": False}}),
}

META = {
    "wicklure": {"hitbox": [11, 6, 14, 41], "hp_tier": "low", "contact_damage": True,
                 "behaviour": "disguise until a player is near; windup (reared S neck, jaws open, white flame) -> snap "
                              "(reaches 44 px ahead of the post) -> recover (stretched on the floor: the opening)"},
    "ballastback": {"hitbox": [6, 13, 28, 26], "hp_tier": "mid", "contact_damage": True,
                    "behaviour": "tuck -> roll (loop) -> dizzy (on its back: the opening)"},
    "knelljelly": {"hitbox": [10, 8, 20, 20], "hp_tier": "low", "contact_damage": True,
                   "behaviour": "drifts; charge (swells, stiff arms) -> toll (knelljelly_ring) -> recover (limp)"},
    "inkcuttle": {"hitbox": [10, 16, 26, 15], "hp_tier": "low", "contact_damage": True, "projectile": "inkcuttle_bolt",
                  "projectile_spawn": [43, 24],
                  "behaviour": "aim (swollen, arms drawn to a point) -> spit; jet backward leaves inkcuttle_cloud"},
    "oarsman": {"hitbox": [17, 27, 18, 36], "hp_tier": "mid", "contact_damage": True,
                "behaviour": "sweep_windup (low, oar behind) -> sweep; over_windup (tall, oar overhead) -> overhead "
                             "(oarsman_wave); recover (leaning on the oar)"},
    "brinechoir": {"hitbox": [11, 17, 24, 30], "hp_tier": "mid", "contact_damage": True,
                   "behaviour": "chant (loop, breakable) -> sing (heals allies); puff when cornered"},
    "ferrymaster": {"hitbox": [16, 23, 20, 40], "hp_tier": "elite", "contact_damage": True, "projectile": "ferrymaster_lamp",
                    "projectile_spawn": [45, 27],
                    "behaviour": "the oarsman's moves, and throw_windup (lamp held up behind) -> throw"},
    "falselight": {"hitbox": [54, 95, 84, 64], "hp_tier": "boss", "contact_damage": True,
                   "behaviour": "beacon boss; rows carry _2 / _3 for its phases: whole, cracked, out of the tower"},
}


def points():
    """Sheet pixels of the lamp (drawn poses, so call after falselight_frames): `lamp`, `lamp_2`,
    `lamp_3` in idle, and per pose where the lamp moves (first frame of the row)."""
    out = {"feet": [96, 159]}
    for (ph, pose), c in LAMPS.items():
        if c is None or pose not in ("idle", "beam", "surge", "cast", "rest"):
            continue
        key = "lamp" + ("" if pose == "idle" else "_" + pose) + ("" if ph == 1 else f"_{ph}")
        out[key] = [int(c[0]), int(c[1])]
    return out
