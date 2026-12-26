"""What the foes of the Eaves send, throw and drop (act 7): the ring of a Quarterjack's stroke, a Pincushion's pin, the
Caretaker's mothball, its dust roll, the wave of its beat, the ring round a lamp about to be capped, the mark under a
Douser's cone, and the great sheet that falls over the whole room.

Ground shots stand on their last row and run to the right. The great sheet comes in pieces that repeat every 64 px, so
the game can lay it across any width; see docs/EAVES.md, Sheets.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .eaves_foes_kit import BONE, DUST, DY_C, DY_D, DY_M, DY_W, INK, IRON, LINEN, WASHED, SOOT, TICK, TIN, E, cw, fade, local, rows


def chime_ring_fx():
    """A stroke of the hour running along the boards: three upright arcs, the foremost thick and bright."""
    out = []
    for f in range(4):
        p = E(32, 24)
        for k, (x, h, w, c0, c1) in enumerate(((7, 10, 1.4, DUST[2], None), (14, 14, 2.2, DUST[3], DUST[5]), (23, 18, 3.4, DY_M, DY_W))):
            h += (0, 1, 1.6, 0.6)[(f + k) % 4]
            arc = []
            for i in range(13):
                a = math.radians(-90 + 180 * i / 12)
                arc.append((x - 4 + 7.4 * K.cos(a), 12.8 + h * 0.52 * K.sin(a) + (23 - 12.8 - h * 0.52)))
            m = np.zeros((24, 32), bool)
            for a, b in zip(arc, arc[1:]):
                m |= p.taper(a, b, w / 2, w / 2)
            m &= p.rect(1, 1, 30, 23)
            p.ring(m)
            p.put(m, c0)
            if c1:
                p.put(m & ~R.shift(m, -1, 0) | (m & ~R.shift(m, -2, 0)), DY_C if k == 2 else c1)
            if k == 2:
                p.put(m & ~R.shift(m, -1, 0) & (np.abs(R.grid(32, 24)[1] - 14) < 5), DY_W)
        for k in range(3):                                     # dust that jumps off the boards behind it
            c = (4 + k * 5 + (f * 2 + k) % 3, 21 - (f + k * 2) % 4)
            p.under(p.rect(c[0], c[1], c[0] + 1, c[1] + 1), DUST[5])
        out.append(p.done(True, "chime_ring"))
    return [("roll", out)]


def pin_fx():
    """A dressmaker's pin, point first, its head a bone bead; a short pale trace behind."""
    out = []
    for f in range(4):
        p = E(24, 16)
        m = p.taper((6, 8), (20.5, 8), 1.1, 0.5)
        p.ring(m)
        p.put(m, TIN[6])
        p.put(m & (R.grid(24, 16)[1] > 8), TIN[4])
        g = 9 + (f * 3) % 10
        p.put(p.rect(g, 7, g + 1, 8) & m, DY_W)
        p.ball(5.6, 8, 2.5, 2.5, BONE, th=(-1, 0.2, 0.45, 0.80))
        for k in range(2):
            y = 6 + k * 3 + (f % 2) * (1 - 2 * k)
            p.under(p.rect(1, y, 2 + (f + k) % 2, y), DUST[4])
        out.append(p.done(False, "pin"))
    return [("fly", out)]


def mothball_fx():
    """A camphor ball: chalk white, a bite out of it, stinking a little."""
    fly, burst = [], []
    for f in range(4):
        p = E(24, 24)
        p.ball(12, 12, 6.0, 6.0, LINEN, th=(0.12, 0.26, 0.46, 0.80))
        for k, (a, d, r) in enumerate(((20, 3.4, 1.7), (150, 3.0, 1.3), (255, 3.6, 1.1))):
            c = cw((12, 12), a + f * 90, d)
            p.put(p.ell(c[0], c[1], r, r), LINEN[3])
        c = cw((12, 12), 300 + f * 90, 6.2)
        b = p.ell(c[0], c[1], 1.9, 1.9)
        p.rgba[b] = 0
        p.put(b & R.dilate(p.rgba[..., 3] > 0), INK)
        for k in range(3):                                     # the smell of it, trailing
            q = cw((12, 12), 200 + k * 28 + f * 9, 9.2 + (f + k) % 2)
            p.under(p.rect(q[0], q[1], q[0] + 1, q[1]), DUST[3])
        fly.append(p.done(False, "mothball.fly"))
    for f in range(4):
        p = E(24, 24)
        if f:
            for k in range(6):                                 # chalk dust, opening
                c = cw((12, 12), k * 60 + 15 * f, 1.5 + f * 1.8)
                r = 3.8 - f * 0.7
                p.under(p.ell(c[0], c[1], r, r * 0.9), DUST[5 if k % 2 else 6])
        for k in range(6):
            c = cw((12, 12), k * 60 + 8, 3.0 + f * 2.0)
            r = 2.9 - f * 0.45
            q = local(c, k * 50 + f * 30)
            p.block(q((-r, r * 0.8), (-r * 0.8, -r), (r, -r * 0.6), (r * 0.7, r)), LINEN, radius=2)
        burst.append(p.done(False, "mothball.burst"))
    return [("fly", fly), ("burst", burst)]


def dust_roll_fx():
    """What a broom drives before it: a long roll of dust turning over, hairpins and a button in it."""
    out = []
    for f in range(4):
        p = E(40, 24)
        for k, (x, y, r) in enumerate(((6, 20.6, 2.6), (12, 18.6, 4.4), (19, 16, 6.6))):
            x += (0, 0.8, 0, -0.8)[(f + k) % 4]
            pts = []
            for i in range(9):
                a = i * 40 + f * 22 + k * 30
                pts += [cw((x, y), a, r * (1.0 + 0.16 * R.hash01(i, k))), cw((x, y), a + 20, r * 0.86)]
            p.form(p.poly(K.spline(pts, True, 4)) & p.rect(1, 1, 38, 23), DUST, -0.06)
        c = (28.5, 13.2)
        pts = []
        for i in range(11):
            a = i * 360 / 11 + f * 24
            pts += [cw(c, a, 9.6 * (0.98 + 0.12 * R.hash01(i, 7))), cw(c, a + 16, 8.6)]
        m = p.poly(K.spline(pts, True, 4)) & p.rect(1, 1, 38, 23)
        p.form(m, DUST, -0.02)
        sp = np.zeros_like(m)                                  # wound up like a carpet
        P_ = [cw(c, f * 90 + i * 24, 7.4 - i * 0.30) for i in range(22)]
        for a, b in zip(P_, P_[1:]):
            sp |= p.line(a, b)
        p.put(sp & R.erode(m), DUST[3])
        p.put(R.shift(sp, 1, 1) & R.erode(m) & ~sp, DUST[6])
        b = cw(c, f * 90 + 200, 6.2)
        p.button(b[0], b[1], 2.0)
        a = cw(c, f * 90 + 30, 7), cw(c, f * 90 + 75, 9.4)
        p.put(p.line(*a) & p.rect(1, 1, 38, 22), TICK[4])
        for k in range(3):
            q = (34 + (f + k) % 3, 3 + (f * 3 + k * 6) % 14)
            p.under(p.rect(q[0], q[1], q[0] + 1, q[1]), DUST[5])
        out.append(p.done(True, "dust_roll"))
    return [("roll", out)]


def beat_wave_fx():
    """Boards jumping in their row one after the other, dust thrown up from the seam in front."""
    from .eaves_foes_kit import WALNUT
    out = []
    for f in range(4):
        p = E(32, 24)
        b = (0, 1.4, 2.4, 1.2)[f]
        for x, h, d in ((6, 4 + f % 2, 6), (14, 9 + b * 0.6, 14)):
            q = local((x, 23.4), 0)
            p.block(q((-4.6, 0), (-4.0, -h * 0.6), (3.4, -h), (4.6, -h + 1.6), (4.6, 0)), WALNUT, radius=3)
        q = local((23, 23.4), 0)
        h = 15 + b
        m = p.block(q((-5.4, 0), (-4.6, -h * 0.55), (3.4, -h), (5.4, -h + 1.6), (5.2, 0)), WALNUT, radius=4)
        p.put(p.line(*q((-1.8, -h * 0.66), (-2, 0))) & m, WALNUT[2])
        p.put(p.line(*q((1.8, -h * 0.84), (1.6, 0))) & m, WALNUT[2])
        lead = m & (~R.shift(m, 0, 1) | ~R.shift(m, -1, 0)) & (R.grid(32, 24)[1] < 18)
        p.put(lead, DY_C)
        for k in range(4):
            c = (27 - k * 6 + (f + k) % 3, 4 + (f * 3 + k * 5) % 9)
            m = p.ell(c[0], c[1], 1.8, 1.5) & p.rect(1, 1, 30, 22)
            p.under(m, DUST[5 if k % 2 else 6])
        out.append(p.done(True, "beat_wave"))
    return [("roll", out)]


def cap_ring_fx():
    """The mark round a lamp that is about to be capped: a dark rim closing in, eight teeth pointing at the lamp.
    `warn` is stretched over the wind-up; its middle stays open."""
    out = []
    X, Y = R.grid(64, 64)
    d, an = np.hypot(X - 32, Y - 32), np.degrees(np.arctan2(Y - 32, X - 32)) % 360
    for f in range(6):
        p = E(64, 64)
        r = (29.5, 28, 26, 23.5, 21, 19)[f]
        w = 2.0 + f * 0.25
        band = (d < r) & (d > r - w)
        teeth = np.zeros_like(band)
        for k in range(8):
            a = k * 45 + 22.5 + f * 4
            t = p.poly([cw((32, 32), a - 9, r - w + 0.4), cw((32, 32), a + 9, r - w + 0.4), cw((32, 32), a, r - w - 4.0 - f * 0.7)])
            teeth |= t
        m = band | teeth
        p.put(R.dilate(m) & ~m & p.rect(1, 1, 62, 62), INK)
        p.put(m, TIN[4])
        p.put(band & (d > r - 1.1), DY_M if f < 4 else DY_C)
        p.put(teeth & R.erode(teeth), TIN[6])
        out.append(p.done(False, "cap_ring"))
    return [("warn", out)]


def drop_mark_fx():
    """Where a cone comes down: an oval on the floor as wide as its rim, brackets at the ends, filling from the edges in."""
    out = []
    X, Y = R.grid(40, 16)
    for f in range(4):
        p = E(40, 16)
        e = ((X - 20) / 17.5) ** 2 + ((Y - 10.5) / 4.2) ** 2
        k = (0.74, 0.58, 0.38, 0.12)[f]
        m = (e < 1) & (e > k)
        p.put((e < 1), fade(SOOT[2], 120))
        p.put(m, fade(DY_M, 220))
        rim = (e < 1) & (e > 0.72)
        p.put(rim, DY_M if f < 3 else DY_W)
        p.put(R.dilate(e < 1) & ~(e < 1), INK)
        for s in (-1, 1):
            x = 20 + s * 17
            a = p.poly([(x - 2.2, 1.6 + f * 0.6), (x + 2.2, 1.6 + f * 0.6), (x, 6 + f * 0.6)])
            p.put(R.dilate(a) & ~a & p.rect(1, 1, 38, 14), INK)
            p.put(a, DY_C)
        out.append(p.done(False, "drop_mark"))
    return [("warn", out)]


# --- the great sheet: pieces of 64 x 48 that repeat sideways ---------------------------------------------
def _run(x, seed, amps):
    """A smooth line that closes every 64 px."""
    v = np.zeros_like(x, dtype=float)
    for k, a in enumerate(amps, 1):
        v += a * K.nsin(2 * math.pi * (x * k / 64.0 + R.hash01(k, seed, 77)))
    return v


GREAT = ((5, 4.2, 0.9), (17, 5.4, 1.1), (30, 3.6, 0.8), (41, 5.2, 1.0), (55, 4.4, 0.9))      # folds: where, how wide, how deep


def _great(h, f, sway=1.0):
    """Light on the great sheet, tileable in x: long folds that lean and drift with frame f."""
    X, Y = R.grid(64, h)
    t = np.full((h, 64), 0.56)
    for k, (fx, fw, dp) in enumerate(GREAT):
        c = fx + sway * 1.6 * K.sin(math.pi * f / 2 + k * 1.7)
        c = c + sway * 0.8 * K.nsin(2 * math.pi * Y / 48 + k * 1.1)            # (closes every 48 px: the pieces stand on each other)
        d = ((X - c + 32) % 64) - 32
        t -= 0.34 * dp * np.clip(1 - np.abs(d) / fw * 1.5, 0, 1)
        t += 0.26 * dp * np.clip(1 - np.abs(d - fw) / fw * 1.4, 0, 1)
    return np.round(t, 6)


def _wrap_tone(p, m, t, th=(0.20, 0.40, 0.66, 0.86)):
    idx = 2 + (t >= th[0]).astype(int) + (t >= th[1]) + (t >= th[2]) + (t >= th[3])
    for k in range(2, 7):
        p.put(m & (idx == k), WASHED[k])


def great_sheet_fx():
    """`edge`: the falling front, billowing, its hem ragged with weights sewn in; `body`: what hangs above it; `top`: where it
    is held up; `lie`: the sheet on the floor, `lift`: the same being drawn away. All repeat every 64 px."""
    W, H = 64, 48
    X, Y = R.grid(W, H)
    x = np.arange(W) + 0.5
    edge, body, top, lie, lift = [], [], [], [], []
    for f in range(4):
        t = _great(H, f)
        p = E(W, H)                                            # hem at y 24 to 40: the lowest point of its bellies is the hit edge
        hem = 32 + _run(x, 3, (2.0, 3.2, 1.4)) + 1.2 * K.sin(math.pi * f / 2) * K.nsin(2 * math.pi * (x * 2 / 64 + 0.2))
        hem = np.clip(np.floor(hem), 24, 39)
        m = Y < hem[None, :]
        _wrap_tone(p, m, t + 0.02 * np.clip((Y - 12) / 6, 0, 3))
        low = hem[None, :] - Y
        p.put(m & (low < 1.1), WASHED[6])                       # the hem: bright, a stitched line, ink under it
        p.put(m & (low > 4) & (low < 5), WASHED[2])
        p.put(m & (low > 1.1) & (low < 4) & (np.floor(X) % 6 < 3) & (low > 2) & (low < 3), TICK[4])
        p.put(~m & (low > -1.2), INK)
        p.put((low < -1.2) & (low > -5.2), fade(SOOT[2], 80))
        for k in range(4):                                     # lead beads in the corners of its folds
            cx = (9 + k * 16) % 64
            cy = hem[cx] + 0.4
            b = p.ell(cx + 0.5, cy + 1.6, 2.1, 2.1)
            p.put(R.dilate(b) & ~b, INK)
            p.put(b, IRON[4])
            p.put(p.ell(cx + 1, cy + 1, 1.0, 1.0), IRON[6])
        edge.append(p.rgba.copy())
        p = E(W, H)
        _wrap_tone(p, np.ones((H, W), bool), t)
        body.append(p.rgba.copy())
        p = E(W, H)
        up = np.floor(8 + _run(x, 5, (1.4, 1.8, 0.8)))
        m = Y > up[None, :]
        _wrap_tone(p, m, t + 0.10 * np.clip(1 - (Y - 8) / 16, 0, 1))
        p.put(m & (Y - up[None, :] < 1.1), WASHED[6])
        p.put(~m & (Y - up[None, :] > -1.2), INK)
        top.append(p.rgba.copy())
        p = E(W, H)
        flat = np.floor(39 + _run(x, 9, (1.0, 1.4, 0.8)) + 0.8 * K.sin(math.pi * f / 2) * K.nsin(2 * math.pi * x / 64))
        m = Y > flat[None, :]
        _wrap_tone(p, m, t + 0.12 * np.clip(1 - (Y - flat[None, :]) / 4, 0, 1))
        p.put(m & (Y - flat[None, :] < 1.1), WASHED[6])
        p.put(~m & (Y - flat[None, :] > -1.2), INK)
        lie.append(p.rgba.copy())
        p = E(W, H)                                            # being pulled off: peaks run through it
        g = f / 3
        hump = np.floor(39 - 14 * (1 - g) * np.clip(K.nsin(2 * math.pi * (x / 64 - g * 0.6)), 0, 1) + _run(x, 9, (0.8, 1.0)) + 9 * g)
        m = Y > hump[None, :]
        _wrap_tone(p, m, t + 0.10)
        p.put(m & (Y - hump[None, :] < 1.1), WASHED[6])
        p.put(~m & (Y - hump[None, :] > -1.2), INK)
        lift.append(p.rgba.copy())
    return [("edge", edge), ("body", body), ("top", top), ("lie", lie), ("lift", lift)]


ENEMY_FX = {"quarterjack_ring": rows(chime_ring_fx), "pincushion_pin": rows(pin_fx), "caretaker_mothball": rows(mothball_fx), "caretaker_dust": rows(dust_roll_fx),
            "caretaker_wave": rows(beat_wave_fx), "caretaker_cap": rows(cap_ring_fx), "douser_mark": rows(drop_mark_fx), "caretaker_sheet": rows(great_sheet_fx)}
