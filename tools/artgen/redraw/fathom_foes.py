"""What can be struck of Old Fathom, as foes of their own (docs/OLD_FATHOM.md): the knot at a wrist, the snag at a temple, the
Keeping, the old line's seal; the ravels out of its beard; and what it throws. All of the line's things share one sign: pale turns
of rope with a cake of oxblood wax on them, and a light that wanders over the wax. The rows `idle`, `idle_2`, `idle_1` are how
many windings still hold."""
from __future__ import annotations

import numpy as np

import artkit as K
import raster as R
from redraw import fathom_beard as B, fathom_head as H
from redraw.dusk_foes_kit import glow_overlay
from redraw.fathom_kit import BLOOD, EDGE, INK, LINE, NIGHT, PEWTER, PLUM, STAR, rope, tidy, wax

KEEP = (*BLOOD[3:], LINE[5], *STAR[3:])
ROPE_WAYS = {"flat": 0, "up": 90, "slant_left": 38, "slant_right": 142}
SHINE = (0, 1, 2, 3)               # the wandering light, frame by frame


def _clip(s, floor=True):
    """Nothing on the cell's border."""
    a = s.rgba
    a[0] = a[:, 0] = a[:, -1] = 0
    if not floor:
        a[-1] = 0
    return tidy(s, KEEP)


# --- windings ----------------------------------------------------------------------------------
def windings(s, cx, cy, deg, level, f=0, jolt=0.0, half=25.0, seal=True, flash=False):
    """Turns of line round something that runs towards `deg`, 2 * `half` thick. level 3 tight .. 1 nearly off."""
    a = K.xform([(1, 0), (0, 1)], (0, 0), deg)
    (ux, uy), (px, py) = a
    n = {3: 7, 2: 6, 1: 4}[level]
    step = {3: 5.6, 2: 6.8, 1: 10.5}[level]
    dark = (R.grid(s.w, s.h)[1] - cy) > half * 0.45
    for k in range(n):
        t = (k - (n - 1) / 2) * step
        lean = ((-2, 1.5, -1, 2, -1.5, 1, 2)[k] if level == 3 else (-7, 6, -4, 8, -6, 5)[k] if level == 2 else (-11, 9, -8, 12)[k])
        slack = {3: 0.0, 2: (0, 5, 0, 0, 7, 0)[k % 6], 1: (6, 12, 4, 10)[k % 4]}[level]             # what hangs below the wrist
        wob = jolt * (1 if k % 2 else -1) + (0.6 if level < 3 and (f + k) % 4 == 0 else 0)
        pts = []
        for i in range(9):
            u = -1 + 2 * i / 8
            bow = (1 - u * u) * (4.0 if level == 3 else 6.0)
            v = u * (half + 1.5) + (slack if u > 0.7 else 0)
            q = t + bow + lean * u + wob
            pts.append((cx + ux * q + px * v, cy + uy * q + py * v))
        rope(s, pts, 5, LINE, (1, 3, 4), INK, 6, k * 2, dark=dark)
    if level < 3:                                                # an end that has come out
        e = [(0.55, 0.6), (0.95, 1.15), (0.75, 1.7)] if level == 2 else [(0.3, 0.7), (0.95, 1.0), (1.05, 1.55), (0.7, 1.95)]
        sw = 1.5 * K.sin(f * 1.5708)
        pts = [(cx + ux * half * u + px * half * v + sw * i * 0.5, cy + uy * half * u + py * half * v) for i, (u, v) in enumerate(e)]
        pts = [(min(max(x, 4), s.w - 5), min(y, s.h - 9)) for x, y in pts]
        rope(s, pts, 4, LINE, (1, 2, 4), INK, 5)
        B.brush(s, pts[-1][0], pts[-1][1], 4, LINE[4], LINE[2])
    if seal:
        x, y = cx + ux * (2 + jolt), cy + uy * 2 + 1 + (3 - level)
        wax(s, x, y, 12.5 if level > 1 else 11.5, crack=level == 1, hair=level == 2, shine=0 if flash else SHINE[f % 4])
        if flash:
            m = s.ell(x, y, 8, 8)
            s.put(m, BLOOD[5])
            s.put(s.ell(x, y, 4.5, 4.5), LINE[5])


def wrist_rope(deg, level):
    """The same turns for a hand in the air: a piece of the figure, 64x64, middle (32, 32)."""
    s = K.Spr(72, 72)
    windings(s, 36, 36, deg, level)
    o = K.Spr(72, 72)
    o.rgba = tidy(s, KEEP).rgba
    c = K.Spr(72, 80)
    c.rgba[4:76] = o.rgba
    out = K.Spr(64, 72)
    out.rgba = o.rgba[:, 4:68].copy()
    fin = K.Spr(64, 68)
    fin.rgba = out.rgba[4:72].copy()
    return fin


# --- coming undone -----------------------------------------------------------------------------
def chunks(s, cx, cy, t, n=9, r=26, floor=None, seed=1):
    """The wax in pieces, thrown outwards; t 0..1."""
    for k in range(n):
        a = 360 * k / n + 25 * R.hash01(seed, k)
        d = r * (0.35 + 0.65 * R.hash01(seed, k, 2)) * K.ease_out(t) + 4
        x, y = K.polar(cx, cy, d, a)
        y += 30 * t * t
        if floor is not None:
            y = min(y, floor - 2)
        z = (2.8 - 1.6 * t) * (0.7 + 0.6 * R.hash01(seed, k, 3))
        if z < 0.9:
            continue
        m = s.poly(K.xform([(-z, -z * 0.6), (z * 0.5, -z), (z, z * 0.4), (-z * 0.3, z)], (x, y), a * 2 + 200 * t))
        s.put(R.dilate(m) & ~m & ~s.alpha, INK)
        s.put(m, BLOOD[3])
        s.put(m & ~R.shift(m, 0, 1), BLOOD[5])


def whip(s, pts, t, w=4):
    """A line's end that flies off: `pts` where it lay; it straightens, curls and thins out."""
    k = max(0.0, 1 - t)
    n = max(2, int(round(len(pts) * (1 - 0.55 * t))))
    rope(s, pts[-n:], max(2, int(round(w - 1.5 * t))), LINE, (1, 3, 4) if k > 0.3 else (0, 2, 3), INK, 5)


def undone(w, h, cx, cy, n=6, half=25, floor=None, up=True, extra=None):
    """Six frames: the seal flares, bursts; the turns spring open to both sides and whip away."""
    out = []
    for f in range(n):
        s = K.Spr(w, h)
        t = f / (n - 1)
        if f == 0:
            windings(s, cx, cy, 0, 1, 0, 2, half, flash=True)
        else:
            for k, d in enumerate((-1, 1, -1, 1)[:4 if f < 4 else 2]):
                a = K.ease_out(t)
                y0 = cy + (k - 1.5) * half * 0.42
                reach = (half * 0.5 + (w / 2 - 6 - half * 0.5) * a) * (1 - 0.14 * k)
                lift = (-14 - 6 * k) * a + 34 * t * t
                pts = [(cx + d * 4 * (1 + 2 * a), y0), (cx + d * reach * 0.45, y0 - 8 + lift * 0.4), (cx + d * reach * 0.8, y0 + lift), (cx + d * reach, y0 + 7 + lift * 1.2),
                       (cx + d * (reach - 6), y0 + 13 + lift)]
                pts = [(min(max(x, 4), w - 5), min(max(y, 5), (floor or h) - 5)) for x, y in pts]
                whip(s, pts, t)
            chunks(s, cx, cy, t, floor=floor, r=half * 1.05)
            if f == 1:                                           # one star of light, not a flash
                for a in range(0, 360, 45):
                    p, q = K.polar(cx, cy, 5, a), K.polar(cx, cy, 15 if a % 90 else 21, a)
                    s.put(s.limb([p, q], 1.6, 0.6), BLOOD[5])
                s.put(s.ell(cx, cy, 5, 5), LINE[5])
        if extra:
            extra(s, f, t)
        out.append(_clip(s, False))
    return out


def _rows(idle, death):
    """idle(level, frame, jolt, flash) -> Spr."""
    return lambda: {"idle": [idle(3, f, 0, False) for f in range(4)], "idle_2": [idle(2, f, 0, False) for f in range(4)], "idle_1": [idle(1, f, 0, False) for f in range(4)],
                    "hurt": [idle(2, 0, 3, True), idle(2, 1, -2, False)], "death": death()}


def knot(level, f, jolt, flash):
    s = K.Spr(80, 72)
    windings(s, 40, 36, 0, level, f, jolt, 23.5, flash=flash)
    o = K.Spr(64, 64)
    o.rgba = s.rgba[8:72, 8:72].copy()
    return _clip(o, False)


# --- the snag ----------------------------------------------------------------------------------
def snag(level, f, jolt, flash):
    s = K.Spr(64, 80)
    o = H.snag(1, level=level, jolt=jolt)
    s.over(o, 5, 1)
    wax(s, 32, 39 + 3 - level, 9.5, crack=level == 1, hair=level == 2, shine=0 if flash else SHINE[f % 4])
    if level < 3:                                                # lines that have slipped out of the tangle
        sw = 1.5 * K.sin(f * 1.5708)
        rope(s, [(24, 46), (15 + sw, 56), (17 + sw, 66)], 4, LINE, (1, 2, 4), INK, 5)
        if level == 1:
            rope(s, [(37, 46), (45 - sw, 60), (41 - sw, 70)], 4, LINE, (1, 2, 4), INK, 5)
            rope(s, [(27, 30), (14, 26 + sw), (9, 36 + sw)], 4, LINE, (1, 2, 4), INK, 5)
    if flash:
        s.put(s.ell(32, 39, 6, 6), BLOOD[5])
        s.put(s.ell(32, 39, 3.4, 3.4), LINE[5])
    return _clip(s, False)


# --- the Keeping -------------------------------------------------------------------------------
FULL = [(-13, -30, 0), (12, -31, 0), (-27, -18, 1), (28, -19, 1), (-9, -20, 1), (9, -17, 1), (-37, -3, 1), (37, -4, 1), (-24, 1, 2), (0, 0, 2), (24, 0, 2),
        (-33, 16, 1), (34, 15, 1), (-13, 18, 2), (13, 19, 2), (-26, 26, 0), (28, 26, 0)]
LEFT = {3: FULL, 2: FULL[4:], 1: [FULL[8], FULL[10], FULL[11], FULL[13], FULL[14], FULL[16]]}


def net(level, f, jolt=0, flash=False):
    """112x96, standing on the floor. Fewer turns: the net sags, its mesh tears and lanterns fall out of it."""
    s = K.Spr(112, 96)
    cx, cy = 56 + jolt, 57 + (3 - level)
    rx, ry = 42 + 2 * (3 - level), 36 - (3 - level)
    out = [(cx - 7, 17), (cx - rx * 0.62, cy - ry * 0.74), (cx - rx, cy + 2), (cx - rx * 0.90, cy + ry * 0.62), (cx - rx * 0.40, cy + ry * 0.97), (cx + rx * 0.36, cy + ry * 0.98),
           (cx + rx * 0.88, cy + ry * 0.64), (cx + rx, cy + 3), (cx + rx * 0.64, cy - ry * 0.72), (cx + 7, 17)]
    m = s.blob(out)
    X, Y = R.grid(s.w, s.h)
    tear = R.empty(s.w, s.h)
    if level < 3:
        tear |= s.blob([(cx + rx * 0.35, cy + ry * 0.1), (cx + rx * 0.8, cy - ry * 0.25), (cx + rx * 0.92, cy + ry * 0.3), (cx + rx * 0.62, cy + ry * 0.62)])
    if level < 2:
        tear |= s.blob([(cx - rx * 0.75, cy - ry * 0.45), (cx - rx * 0.25, cy - ry * 0.5), (cx - rx * 0.3, cy + ry * 0.05), (cx - rx * 0.7, cy + ry * 0.15)])
    s.put(R.dilate(m) & ~m, INK)
    s.put(m, NIGHT[0])
    low = (3 - level) * 9
    s.put(m & s.ell(cx, cy + low, rx * 1.1, ry * 0.94), STAR[0])
    s.put(m & s.ell(cx + 1, cy + low + 3, rx * 0.92, ry * 0.74), STAR[1])
    s.put(m & s.ell(cx + 1, cy + low + 5, rx * (0.72 + 0.03 * (f % 2)), ry * 0.54), STAR[2])
    o = K.Spr(s.w, s.h)
    for i, (x, y, k) in enumerate(LEFT[level]):
        t = B.lantern(k)
        y += (3 - level) * 3 + (1 if (f + i) % 4 == 0 and k < 2 else 0)
        o.over(t, cx + x - t.w // 2 + (k == 2), cy + y - t.h // 2)
    keep = m & R.erode(m) & o.alpha
    s.rgba[keep] = o.rgba[keep]
    lines = R.empty(s.w, s.h)
    for d in (-1, 1):
        for i in range(-4, 5):
            pts = []
            for j in range(15):
                v = -1 + 2 * j / 14
                u = max(-1.0, min(1.0, i * 0.44 + d * v * 0.72))
                pts.append((int(round(cx + rx * K.sin(u * 1.5708) * max(max(1 - v * v, 0.0) ** 0.5, 0.10))), int(round(cy + ry * v))))
            lines |= s.line(*pts)
    lines &= m & ~tear
    lit = R.empty(s.w, s.h)
    for col in STAR[2:]:
        lit |= np.all(s.rgba == np.array(col, np.uint8), axis=-1)
    s.put(lines, LINE[2])
    s.put(lines & (X > cx), LINE[3])
    s.put(lines & lit, LINE[1])
    s.put(tear & ~R.erode(tear) & m, LINE[1])
    rim = m & ~R.erode(m)
    s.put(rim, LINE[2])
    s.put(rim & (X > cx) & (Y < cy + ry * 0.4), LINE[4])
    s.put(rim & (X < cx) & (Y < cy), LINE[3])
    if level < 3:                                                # torn ends, and what has rolled out
        for x, y, e in ((cx + rx * 0.8, cy - ry * 0.2, 9), (cx + rx * 0.62, cy + ry * 0.6, 7)) + (((cx - rx * 0.3, cy, 8),) if level < 2 else ()):
            s.put(s.line((x, y), (x + 3 + f % 2, y + e)), LINE[4])
        for k, x in enumerate((97, 9) if level < 2 else (97,)):
            t = B.lantern(1)
            s.over(t, x - 7, 95 - t.h)
    rope(s, [(cx - 3 - jolt, 1), (cx - 4, 8), (cx - 2, 18)], 5, LINE, (1, 2, 3))
    rope(s, [(cx + 4 - jolt, 1), (cx + 4, 8), (cx + 2, 18)], 5, LINE, (1, 3, 4), phase=3)
    for k in range(level):
        rope(s, [(cx - 11, 12 + k * 5), (cx, 15 + k * 5), (cx + 11, 11 + k * 5)], 5, LINE, (1, 3, 4), INK, 6, k * 2)
    wax(s, cx, 22, 11.5 if level > 1 else 10.5, crack=level == 1, hair=level == 2, shine=0 if flash else SHINE[f % 4])
    if flash:
        s.put(s.ell(cx, 22, 7, 7), BLOOD[5])
        s.put(s.ell(cx, 22, 4, 4), LINE[5])
    return _clip(s)


def net_death():
    """The neck gives, the net falls open like a sheet, and the lanterns come out, roll, and the small ones rise."""
    out = [net(1, 0, 2, True)]
    for f in range(1, 7):
        t = f / 6
        s = K.Spr(112, 96)
        h = 70 * (1 - K.ease_out(t)) + 6
        w = 42 + 8 * K.ease_out(t)
        m = s.blob([(56 - w, 95), (56 - w * 0.9, 95 - h * 0.6), (56 - w * 0.4, 95 - h), (56, 95 - h * 0.82), (56 + w * 0.45, 95 - h * 0.96), (56 + w * 0.92, 95 - h * 0.5), (56 + w, 95)])
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, STAR[0] if f < 4 else LINE[0])
        X, Y = R.grid(s.w, s.h)
        mesh = m & (((X + Y).astype(int) % 9 == 0) | ((X - Y).astype(int) % 9 == 0))
        s.put(mesh, LINE[2])
        s.put(m & ~R.erode(m), LINE[3])
        for k, (x, y, z) in enumerate(((-24, 1, 2), (24, 0, 2), (0, 18, 2), (-36, 14, 1), (35, 16, 1), (-12, -6, 1), (12, -8, 1), (-2, -20, 0), (18, -24, 0))):
            tt = B.lantern(z)
            if z == 2 or k < 5:                                  # these stay on the floor
                px = 56 + x * (1 + 0.22 * t)
                py = min(57 + y + 60 * t * t, 95 - tt.h / 2)
            else:                                                # and these go up
                px, py = 56 + x + 5 * K.sin(f + k), 57 + y - 46 * t * (0.6 + 0.12 * k)
                if py < 10:
                    continue
            s.over(tt, int(min(max(px - tt.w / 2, 1), 111 - tt.w)), int(min(py - tt.h / 2, 95 - tt.h)))
        chunks(s, 56, 22 + 20 * t, t, 9, 30, 94, 4)
        for d in (-1, 1):
            if f < 5:
                whip(s, [(56 + d * 4, 14 + 40 * t), (56 + d * (16 + 14 * t), 8 + 40 * t * t), (56 + d * (26 + 22 * t), 16 + 60 * t * t), (56 + d * (24 + 22 * t), 26 + 60 * t * t)], t * 0.8)
        out.append(_clip(s))
    return out


# --- the old line's knot -----------------------------------------------------------------------
def brow(level, f, jolt, flash):
    """The lashing that holds the old line together on its brow: upright turns over the lying ones, and the largest seal but the wrists'."""
    s = K.Spr(64, 64)
    cx, cy = 32, 36
    n = {3: 5, 2: 4, 1: 3}[level]
    for d in (-1, 1):                                            # the two tails
        sw = d * K.sin(f * 1.5708 + (d > 0)) * (0.6 if level == 3 else 1.6)
        rope(s, [(cx + d * 5, cy + 8), (cx + d * 11 + sw, cy + 15), (cx + d * (12 + 3 * (3 - level)) + sw, cy + 22)], 5, LINE, (1, 2, 3), INK, 6)
        B.brush(s, cx + d * (12 + 3 * (3 - level)) + sw, cy + 21, 5, LINE[3], LINE[1])
    for k in range(n):
        x = (k - (n - 1) / 2) * {3: 6.0, 2: 8.0, 1: 11.5}[level]
        ln = (-1, 1)[k % 2] * (3 - level) * 3.5 + jolt * (1 if k % 2 else -1)
        out = (3 - level) * 2.5
        rope(s, [(cx + x - ln, cy - 19), (cx + x * 1.25 + out, cy - 8), (cx + x * 1.25 - out, cy + 8), (cx + x + ln, cy + 17)], 6, LINE, (1, 3, 4), INK, 6, k * 2)
    for d, y in ((-1, -13), (1, -13)) if level > 1 else ((-1, -11),):          # ears of the knot
        rope(s, [(cx + d * 4, cy + y + 6), (cx + d * 19, cy + y - 7), (cx + d * 26, cy + y + 4 + 3 - level), (cx + d * 14, cy + y + 12)], 5, LINE, (1, 2, 4), INK, 6)
    wax(s, cx + jolt, cy + 1 + 3 - level, 13 if level > 1 else 12, crack=level == 1, hair=level == 2, shine=0 if flash else SHINE[f % 4])
    if flash:
        s.put(s.ell(cx, cy + 1, 8, 8), BLOOD[5])
        s.put(s.ell(cx, cy + 1, 4.5, 4.5), LINE[5])
    return _clip(s, False)


# --- the ravel ---------------------------------------------------------------------------------
def ravel(ph=0.0, walk=False, squash=0.0, eye="open", hop=0.0, lean=0.0, open_=0.0, dim=False):
    """A tangle of undyed line with one button for an eye, on four threads. 32x32, feet (16, 31), facing right."""
    s = K.Spr(32, 32)
    rx, ry = 8.4 + squash * 2 + open_ * 4, 7.6 - squash * 2 - open_ * 4
    cy = 31 - 5 - ry - hop + (0.0 if walk else 0.6 * K.sin(ph)) + open_ * 3
    cx = 16 + lean
    if open_ < 0.5:
        for i, x in enumerate((-6, -2, 3, 7)):                   # thread legs, knees out
            a = ph + (0, 3.1416, 1.7, 4.8)[i]
            fx = x * 1.35 + (3.0 * K.cos(a) if walk else 0)
            fy = max(0.0, 2.6 * K.sin(a)) if walk else 0
            if hop > 0:
                fx, fy = x * 1.2 - 2, -hop * 0.55 + 1
            foot = (16 + fx, 30 - fy - (hop * 0.2 if hop else 0))
            knee = ((cx + x + foot[0]) / 2 + (2.5 if x > 0 else -2.5), min(cy + ry, 30) - 1)
            m = s.line((cx + x * 0.8, cy + ry * 0.6), knee, foot)
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
            s.put(m, LINE[4 if i in (0, 2) else 2])
    body = s.ell(cx, cy, rx, ry)
    s.put(R.dilate(body) & ~body, INK)
    s.put(body, LINE[2])
    X, Y = R.grid(32, 32)
    s.put(body & (Y > cy + ry * 0.35), LINE[1])
    r0 = K.Spr(32, 32)
    for k, (dx, dy, a, b, deg) in enumerate(((-0.1, -0.25, 0.86, 0.42, -24), (0.15, 0.10, 0.80, 0.50, 32), (-0.25, 0.25, 0.60, 0.34, 8), (0.05, -0.1, 0.42, 0.80, 14))):
        e = s.ell(cx + dx * rx, cy + dy * ry, a * rx, b * ry, deg)
        ring = e & ~R.erode(e) & body
        r0.put(ring, LINE[4 if k in (0, 3) else 3])
        r0.put(ring & (Y > cy + ry * 0.3), LINE[2 if k else 3])
    s.over(r0)
    for x, y, u, v in ((-0.8, -0.7, -5, -3), (0.35, -0.95, 3, -4), (-0.95, 0.2, -4, 2)):            # ends that stand out
        t = s.line((cx + rx * x, cy + ry * y), (cx + rx * x + u, cy + ry * y + v + K.sin(ph + x * 5)))
        s.put(R.dilate(t) & ~t & ~s.alpha, INK)
        s.put(t, LINE[3])
    ex, ey = int(round(cx + rx * 0.32)), int(round(cy - ry * 0.12))
    if eye == "open":
        s.stamp([".KKKKK.", "KEEFFEK", "KEKEKFK", "KEQQQFK", "KEKEKEK", "KDEEEEK", ".KKKKK."], ex - 3, ey - 3, {"K": INK, "D": EDGE[2], "E": EDGE[4], "F": EDGE[5], "Q": BLOOD[3]})
    elif eye == "hurt":
        s.stamp([".KKKKK.", "KEEEFFK", "KKQQQKK", "KDDEEEK", ".KKKKK."], ex - 3, ey - 2, {"K": INK, "D": EDGE[2], "E": EDGE[4], "F": EDGE[5], "Q": BLOOD[3]})
    if hop > 0:                                                  # a red thread shows in its middle
        s.put(s.line((cx - 6, cy + 2), (cx - 1, cy + 4)) & body, BLOOD[4])
    return _clip(s)


def ravel_rows():
    death = [ravel(0, eye="hurt", squash=0.6), ravel(0, eye="hurt", hop=5, open_=0.3)]
    for f, (w, h) in enumerate(((11, 7), (13, 4), (13, 2.6))):     # it comes apart into loops; the button rolls off
        s = K.Spr(32, 32)
        for k in range(4 - f):
            x = 16 + (k - 1.5) * w * 0.42
            m = s.ell(x, 30 - h * 0.6, w * 0.42, h, 0)
            m &= ~R.erode(m)
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
            s.put(m, LINE[3 if k % 2 else 4])
        x = 20 + f * 3
        s.stamp([".KKK.", "KFEEK", "KKQKK", "KEEDK", ".KKK."], x, 26 - (3, 1, 0)[f], {"K": INK, "D": EDGE[2], "E": EDGE[4], "F": EDGE[5], "Q": BLOOD[3]})
        death.append(_clip(s))
    return {"idle": [ravel(f * 1.5708, squash=(0, 0.15, 0.3, 0.15)[f]) for f in range(4)], "walk": [ravel(f * 1.0472, True, lean=1, hop=0) for f in range(6)],
            "windup": [ravel(0, squash=0.5), ravel(1, squash=1.0, lean=-1), ravel(2, squash=1.1, lean=-2)],
            "hurt": [ravel(0, eye="hurt", squash=0.5, lean=-2), ravel(1, eye="hurt", squash=-0.2, lean=-1)], "death": death}


# --- what it throws ----------------------------------------------------------------------------
def _stone(s, cx, cy, deg, z=1.0, ramp=EDGE):
    """A bit of cornice: a moulded block with one broken end."""
    q = lambda *p: K.xform([(x * z, y * z) for x, y in p], (cx, cy), deg)  # noqa: E731
    m = s.poly(q((-7, -4), (5, -5), (7, -1), (6, 5), (-3, 5), (-4, 2), (-7, 1)))
    s.solid(m, ramp, tones=(1, 2, 3, 4), outline=INK, radius=3)
    s.put(s.line(*q((-6, -1), (6, -2))) & m, ramp[1])
    return m


def stone_fx():
    fly, burst = [], []
    for f in range(4):
        s = K.Spr(24, 24)
        _stone(s, 12, 12, f * 90 + 12)
        fly.append(_clip(s, False))
    for f in range(4):
        s = K.Spr(24, 24)
        t = f / 3
        for k in range(7 - f):
            a = k * 52 + 14
            x, y = K.polar(12, 12, 3 + 7.2 * K.ease_out(t), a)
            z = 2.6 - 1.5 * t
            m = s.poly(K.xform([(-z, -z * 0.5), (z, -z), (z * 0.7, z), (-z * 0.6, z * 0.8)], (x, y), a * 3))
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
            s.put(m, EDGE[2 if k % 2 else 3])
            s.put(m & ~R.shift(m, 0, 1), EDGE[4])
        burst.append(_clip(s, False))
    return {"fly": fly, "burst": burst}


def wreck_fx():
    """28x32, middle: a chimney pot, a door, a stair's tread, each turning as it falls; and the dust of it."""
    def turn(draw):
        out = []
        for f in range(4):
            s = K.Spr(36, 36)
            draw(s, lambda *p, _f=f: K.xform(p, (18, 18), _f * 90 + 14))
            out.append(_clip(s, False))
        return out

    def pot(s, q):
        m = s.poly(q((-6, -12), (6, -12), (7, -9), (5, -7), (7, 11), (-7, 11), (-5, -7), (-7, -9)))
        s.solid(m, PLUM, tones=(1, 2, 3, 4), outline=INK, radius=5)
        s.put(s.poly(q((-7, -12), (7, -12), (7, -8.6), (-7, -8.6))) & m, PEWTER[4])
        s.put(s.line(*q((-6, 3), (6, 3))) & m, PLUM[1])

    def door(s, q):
        m = s.poly(q((-8, -13), (8, -13), (8, 13), (-8, 13)))
        s.put(R.dilate(m) & ~m, INK)
        s.put(m, BLOOD[2])
        s.put(m & ~R.erode(m), PEWTER[4])
        for y0, y1, c in ((-10, -3, STAR[2]), (0, 10, BLOOD[1])):
            p = s.poly(q((-5, y0), (5, y0), (5, y1), (-5, y1)))
            s.put(p, c)
            s.put(p & ~R.shift(p, 0, 1), BLOOD[4])
        s.put(s.ell(*q((5.5, 1))[0], 1.2, 1.2), PEWTER[5])

    def tread(s, q):
        m = s.poly(q((-13, -5), (13, -5), (13, 1), (11, 6), (-9, 5), (-13, 2)))
        s.solid(m, EDGE, tones=(1, 2, 3), outline=INK, radius=3)
        t = s.poly(q((-13, -5), (13, -5), (13, -2.4), (-13, -2.4))) & m
        s.put(t, EDGE[4])
        s.put(s.line(*q((2, -2), (4, 5))) & m, EDGE[0])
    burst = []
    for f in range(4):
        s = K.Spr(36, 36)
        t = f / 3
        for k in range(9 - f):
            x, y = K.polar(18, 22, 4 + 11 * K.ease_out(t), k * 40 + 10)
            z = 3.4 - 2 * t
            m = s.poly(K.xform([(-z, -z * 0.4), (z, -z * 0.7), (z * 0.8, z), (-z * 0.7, z * 0.7)], (x, y), k * 77))
            s.put(R.dilate(m) & ~m & ~s.alpha, INK)
            rm = (PLUM, EDGE, BLOOD)[k % 3]
            s.put(m, rm[2])
            s.put(m & ~R.shift(m, 0, 1), rm[4])
        burst.append(_clip(s, False))
    return {"fly": turn(pot), "fly_2": turn(door), "fly_3": turn(tread), "burst": burst}


def wave_fx():
    """The landing's flags heaved up and running, a rope of dust before them."""
    out = []
    for f in range(4):
        s = K.Spr(32, 24)
        b = (0, 1.4, 2.4, 1.2)[f]
        for x, h, w, ln, rm in ((6, 6 + f % 2, 4, 2, NIGHT), (13, 11 + b * 0.6, 4.6, 4, EDGE), (21, 16 + b, 5.4, 6, EDGE)):
            m = s.poly([(x - w, 23), (x - w + 1.4, 23 - h * 0.6), (x + ln - 2, 23 - h), (x + ln + 1, 23 - h + 1), (x + w + 1.4, 23 - h * 0.45), (x + w, 23)])
            s.solid(m, rm, tones=(1, 2, 3, 4), outline=INK, radius=4)
        lead = m & ~R.shift(m, -1, 0) & (R.grid(32, 24)[1] < 18)
        s.put(lead | R.shift(lead, -1, 0) & m, STAR[4])
        s.put(s.line((25, 22), (29, 22)), STAR[3])
        out.append(_clip(s))
    return {"shockwave": out}


ENEMIES = {
    "fathom_knot": _rows(knot, lambda: undone(64, 64, 32, 28, half=22)), "fathom_snag": _rows(snag, lambda: undone(64, 80, 32, 38, half=21)),
    "fathom_keeping": _rows(net, net_death), "fathom_line": _rows(brow, lambda: undone(64, 64, 32, 36, half=20)), "ravel": ravel_rows,
}
ENEMY_FX = {"fathom_stone": stone_fx, "fathom_wreck": wreck_fx, "fathom_wave": wave_fx}
ENEMY_GLOW = {k: glow_overlay for k in ENEMIES}


if __name__ == "__main__":
    import sys
    from PIL import Image
    bg = Image.new("RGBA", (900, 1500), (43, 34, 57, 255))
    y = 4
    for name, fn in {**ENEMIES, **ENEMY_FX}.items():
        x, hh = 4, 0
        for row, frames in fn().items():
            for q in frames:
                if x + q.w > 890:
                    x, y = 4, y + hh + 2
                bg.alpha_composite(q.image(), (x, y))
                x, hh = x + q.w + 2, max(hh, q.h)
        y += hh + 4
    bg.crop((0, 0, 900, min(y, 1500))).save(sys.argv[1])
