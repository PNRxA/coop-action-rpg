"""The Counterpoise, boss of the Plumbless (act 6): a balance that walks. A pillar of stone drums on a
split plinth, a beam for shoulders, a pan on chains for each hand, one star-white eye at the pivot
and a tongue under it that points at how far it has tipped. 192x160, feet at (96, 159).

One rig (`counterpoise`) draws every row of all three phases. Heights are above the floor, `u` is to
the right of where it stands, angles are clockwise on the sheet (so a positive tilt = right pan low).
Phase 1 whole; phase 2 cracked, a chain of the left pan gone; phase 3 its line snapped, off its plinth on
the lead spike underneath, the drums held apart by the light inside.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .dusk_foes_kit import (CORD, INK, LEAD, NIGHT, OXBLOOD, PEWTER, S_C, S_D, S_M, S_W, STONE, D, fade, glow_overlay, local, pol, rows, shatter)

W, H = 192, 160
FL = 159.0
CX = 96.0
EYE = 98.0            # height of the pivot
ARM = 64.0            # pivot to beam end
HANG = 47.0           # beam end to pan
EYES = {}             # (phase, pose) -> eye centre in the pose the row holds (kept as meta.points in layout.json)
BEAT = (0, 1, 2, 1)


def _shaft_tone(U, hw):
    """Light on a round drum: brightest a third to the right, the left side falling into shadow."""
    n = np.clip(U / hw, -1, 1)
    return 0.60 - 0.42 * (n - 0.34) ** 2 - 0.26 * np.clip(-n, 0, 1)


def _drum(p, o, deg, v0, v1, w0, w1, k, crack=0, shift=0.0):
    """One stone drum of the pillar between heights v0 < v1 (local to o), half widths w0 below, w1 above."""
    U, V = p.xf(o[0], o[1], deg)
    U = U - shift
    t = (V - v0) / max(v1 - v0, 0.1)
    hw = w0 + (w1 - w0) * t
    m = (V >= v0) & (V < v1) & (np.abs(U) < hw)
    p.tone(m, STONE, _shaft_tone(U, hw), th=(0.18, 0.36, 0.565, 0.9))
    h = v1 - v0
    if h > 5:
        lip = m & (V > v1 - 1.2)
        p.put(lip & (U > -hw * 0.72), STONE[5])
        p.put(lip & (U > hw * 0.05) & (U < hw * 0.8), STONE[6])
        p.put(m & (V < v0 + 1.4), STONE[2])
    if h > 9:                                                    # upright joints, staggered from drum to drum
        for a in ((-0.42, 0.62), (0.02, -0.8), (0.40, -0.55))[k % 3]:
            j = m & (np.abs(U - a * hw) < 0.55) & (V > v0 + 1.2) & (V < v1 - 1.2)
            p.put(j, STONE[2])
            p.put(R.shift(j, 1, 0) & m & (U > -hw * 0.3), STONE[5] if a > -0.2 else STONE[4])
    return m


def _crack(p, m, pts, lit):
    for a, b in zip(pts, pts[1:]):
        ln = p.line(a, b) & m
        p.put((R.shift(ln, 1, 0) | R.shift(ln, -1, 0)) & m, STONE[1])
        p.put(ln, lit or INK)


def _plinth(p, x, lift, spread=0.0, deg=0.0):
    """Two halves of a stepped plinth: its feet. lift: (left, right) heights off the floor."""
    for s, up in zip((-1, 1), lift):
        o = (x + s * spread, FL - up)
        q = local(o, deg)
        rm = STONE
        b = -0.07 if s < 0 else 0.03
        top = p.block(q((s * 0.6, -6.6), (s * 0.6, -13.4), (s * 23.5, -13.4), (s * 24.5, -12.4), (s * 24.5, -6.6)), rm, bias=b, radius=4)
        p.put(top & p.line(*q((s * 12, -12), (s * 12, -7))), rm[2])
        base = p.block(q((s * 0.6, 0), (s * 0.6, -7), (s * 28, -7), (s * 29.4, -5.6), (s * 29.4, 0)), rm, bias=b, radius=4)
        p.put(base & p.line(*q((s * 17, -5.6), (s * 17, 0))), rm[2])
        p.put(base & p.line(*q((s * 6, -2.4), (s * 11, -2.4))), rm[3])


def _spike(p, o, deg, h, f):
    """Phase 3: the lead dowel that sat in the plinth, now the one foot it turns on."""
    q = local(o, deg)
    m = p.poly(q((-13, -h), (13, -h), (12, -h + 3.4), (5.4, -h * 0.40), (1.0, 0), (-1.0, 0), (-5.4, -h * 0.40), (-12, -h + 3.4)))
    p.form(m, LEAD, 0.04, radius=6)
    p.put(p.line(*q((-10, -h + 3.4), (10, -h + 3.4))) & m, LEAD[2])
    p.put(p.line(*q((-5, -h * 0.42), (5, -h * 0.42))) & m, LEAD[2])


def _rubble(p, x, f, r=1.0, low=5.0):
    """The broken plinth, still falling round it."""
    for k, (u, v, s, d) in enumerate(((-23, 7, 1.0, -12), (22, 9, 0.9, 16), (-13, 3, 0.55, 30), (13, 3, 0.6, -24), (31, 4, 0.5, 40), (-32, 13, 0.45, 10))):
        y = FL - low - v - 1.4 * K.sin(f * math.pi / 2 + k * 1.7)
        q = local((x + u * r, y), d + 4 * K.sin(f * math.pi / 2 + k), s, s)
        p.block(q((-8, 5), (-9, -3), (-5, -6), (6, -5), (9, -1), (7, 5)), STONE, radius=3, bias=-0.04 if u < 0 else 0.04)


def _arm(p, o, ang, s, ln=ARM, back=False):
    """Half of the beam, from the pivot out to its hook. s: -1 left, 1 right. Returns the hook."""
    a = ang if s > 0 else ang
    q = local(o, a)
    X = lambda *pts: q(*[(s * u * ln / ARM, v) for u, v in pts])  # noqa: E731
    m = p.poly(K.spline(X((0, -7.5), (14, -7.8), (30, -4.4), (48, -2.2), (58, -3.6), (63, -5.6), (66.4, -3.4), (66, 1.2), (60, 3.0), (46, 3.6), (28, 5.2), (12, 7.8), (0, 8)), True, 6))
    U, V = p.xf(o[0], o[1], a)
    au = np.abs(U) * ARM / ln
    hw = np.interp(au, (0, 14, 30, 48, 66), (7.8, 7.8, 4.8, 3.0, 3.6))
    p.tone(m, PEWTER, 0.5 + 0.40 * V / hw - (0.10 if s < 0 else 0), th=(0.17, 0.38, 0.66, 0.87))
    g = m & (np.abs(V + 0.4) < 0.6) & (au > 15) & (au < 54)
    p.put(g, PEWTER[2])                                          # an inlaid seam, ticks at every quarter
    for t in (22, 35, 48):
        p.put(m & (np.abs(au - t) < 0.7) & (np.abs(V) < 2.6), PEWTER[2])
    e = X((62, 1.0))[0]
    r = p.ell(e[0], e[1] + 1.4, 3.4, 3.4)
    p.ring(r)
    p.put(r, PEWTER[4])
    p.put(p.ell(e[0] + 0.4, e[1] + 0.9, 2.4, 2.4), PEWTER[6])
    p.put(p.ell(e[0], e[1] + 1.6, 1.4, 1.4), INK)
    return e[0], e[1] + 1.6


def _pan(p, hook, c, turn=None, frayed=False, glow=1.0, burn=False, n=6, f=0, flat=1.0, yoke=21.0):
    """A pan on its chains: hook -> ring -> three chains -> bowl with its lights. c: middle of the rim.
    turn: how the bowl is tilted (None: it hangs square to its chain)."""
    dx, dy = hook[0] - c[0], hook[1] - c[1]
    d = math.hypot(dx, dy) or 1.0
    if turn is None:
        turn = math.degrees(math.atan2(dx, -dy)) if d > 4 else 0.0
        turn = max(-75.0, min(75.0, turn))
    y = min(yoke, d * 0.6)
    ring = (c[0] + dx / d * y, c[1] + dy / d * y)
    q = local(c, turn)
    hw = 18.5
    # the lights it carries: a heap standing over the rim, drawn before the front lip
    inside = p.ell(c[0], c[1], hw, 3.6, math.radians(turn))
    back = q((0, -3.0))[0]
    p.chain(back, ring, PEWTER, k=1)
    p.ring(inside)
    p.put(inside, PEWTER[2])
    if glow > 0:
        spots = ((-9, -0.6, 2.8), (9.5, -0.4, 2.6), (-3.5, -1.8, 3.4), (4.2, -2.0, 3.2), (0.4, -5.6, 2.9), (-13, 0.4, 1.8), (13.4, 0.4, 1.8), (6.4, -5.4, 1.9), (-5.6, -5.8, 2.1))[:n]
        if burn:                                                 # phase 3: the heap stands in flame
            for k, (u, h) in enumerate(((-9, 9), (-4, 14), (1.5, 18), (6.5, 13), (11, 8))):
                h += (0, 2.4, -1, 1.6)[(k + f) % 4]
                b, t = q((u, -1))[0], q((u, -h))[0]
                t = (t[0] + (-1.5, 0.5, 1.5, 0)[(k * 2 + f) % 4], t[1])
                p.put(p.taper(b, t, 3.0, 0.4), S_M)
                p.put(p.taper(b, ((b[0] + t[0]) / 2, (b[1] + t[1]) / 2), 1.8, 0.4), S_C)
        for k, (u, v, r) in enumerate(spots):
            a = q((u, v - (0.7 if (k + f) % 4 == 0 else 0)))[0]
            m = p.ell(a[0], a[1], r, r)
            p.ring(m, NIGHT[1])
            p.put(m, S_M if glow > 0.4 else S_D)
            if glow > 0.4:
                p.put(p.ell(a[0] + 0.3, a[1] - 0.3, r * 0.62, r * 0.62), S_C)
                if r > 2.7 and glow > 0.8:
                    p.put(p.ell(a[0] + 0.3, a[1] - 0.4, r * 0.34, r * 0.34), S_W)
    U, V = p.xf(c[0], c[1], turn)
    bowl = (((U / hw) ** 2 + (V / 9.0) ** 2) < 1) & (V < 0) & ~inside | (((U / hw) ** 2 + (V / 9.0) ** 2 < 1) & (V < -1.4) & (V < -3.4 * np.sqrt(np.clip(1 - (U / hw) ** 2, 0, 1)) + 1.2))
    p.tone(bowl, PEWTER, 0.62 + 0.014 * U + 0.055 * (V + 2), th=(0.18, 0.36, 0.55, 0.80))
    rim = bowl & R.dilate(inside)
    p.put(rim, PEWTER[6])
    p.put(rim & (U < -hw * 0.35), PEWTER[5])
    foot = p.poly(q((-4, 8), (4, 8), (3, 10.4), (-3, 10.4)))
    p.form(foot, PEWTER, -0.1, radius=2)
    for s in (-1, 1):
        a = q((s * 17.4, -0.6))[0]
        if frayed and s < 0:                                     # this one has parted: two loose ends
            b = (a[0] + (ring[0] - a[0]) * 0.26 - 2, a[1] + (ring[1] - a[1]) * 0.26 + 2)
            p.chain(a, (a[0] - 3, a[1] + 7), PEWTER)
            e = (ring[0] + (a[0] - ring[0]) * 0.30 - 1, ring[1] + 7)
            p.chain(ring, e, PEWTER)
        else:
            p.chain(a, ring, PEWTER, k=s)
    m = p.ell(ring[0], ring[1], 2.6, 2.6)
    p.ring(m)
    p.put(m, PEWTER[5])
    p.put(p.ell(ring[0], ring[1], 1.1, 1.1), INK)
    if d > y + 3:
        p.chain(ring, hook, PEWTER, big=True)
    return ring


def _eye(p, o, deg, phase, open_, hot, look, f):
    """The pivot: a pewter housing with one star in it, lids like shutters."""
    U, V = p.xf(o[0], o[1], deg)
    for k in range(8):                                           # bolts round the housing
        a = pol(o, k * 45 + 22.5 - deg, 13.4)
        p.ball(a[0], a[1], 2.1, 2.1, PEWTER)
    p.ball(o[0], o[1], 13.0, 13.0, PEWTER, th=(0.14, 0.34, 0.62, 0.88))
    p.put(p.ell(o[0], o[1], 10.6, 10.6), PEWTER[2])
    r2 = p.ell(o[0], o[1], 9.6, 9.6)
    p.put(r2, NIGHT[1])
    if open_ <= 0:
        p.tone(r2, LEAD, p.ball_t(o[0], o[1], 10, 10), outline=False)
        s = r2 & (np.abs(V + 1.5 + 0.03 * U * U) < 0.8)
        p.put(s, INK)
        return
    lid = 9.6 * open_
    slit = r2 & (np.abs(V + (1 - open_) * 1.5) < lid * np.sqrt(np.clip(1.02 - (U / 10.2) ** 2, 0, 1)))
    lx, ly = o[0] + look[0], o[1] + look[1]
    r = 6.6 + hot * 1.2
    p.put(slit & p.ell(lx, ly, r + 1.4, r + 1.4), S_M)
    p.put(slit & p.ell(lx, ly, r, r), S_C)
    p.put(slit & p.ell(lx, ly, r * 0.74, r * 0.74), S_W)
    st = ((np.abs(p.xf(lx, ly, 0)[0]) + np.abs(p.xf(lx, ly, 0)[1]) * 0.42) < 1.9)          # an upright pupil
    p.put(st & slit, NIGHT[1] if hot < 1 else S_M)
    if hot >= 1:                                                 # star points over the lids
        for a, l in ((0, 6), (90, 7), (180, 6), (270, 7)):
            c = pol((lx, ly), a, 7)
            p.put(p.taper(c, pol(c, a, l + (f % 2)), 1.6, 0.5), S_C)
    lids = r2 & ~slit
    p.tone(lids, LEAD, 0.55 + V * 0.045, outline=False)
    p.put(lids & R.dilate(slit) & (V > 0), LEAD[6])
    p.put(lids & R.dilate(slit) & (V < 0), LEAD[2])


def counterpoise(phase=1, pose="idle", f=0, x=0.0, up=0.0, lean=0.0, eye_h=None, tilt=0.0, arms=None, left=None, right=None, turns=(None, None),
                 open_=None, hot=0.0, look=(2.0, 0.0), lift=(0.0, 0.0), spread=0.0, glow=1.0, load=(6, 6), dust=0.0, held=None, sweep=(), motes=0.0,
                 drift=0.0, arm_len=(1.0, 1.0), order="both", line=None, whirl=None, cracks=None, rays=0.0, rub=1.0, tongue=True):
    """left / right: middle of a pan as (u, height); None = it hangs from its hook, blown `drift` px
    aside. arms: (left, right) angles when the beam is not one straight line; whirl: the turn (degrees) of
    the spinning beam; sweep: smears [(centre u, height, rx, ry, a0, a1, width)]."""
    p = D(W, H)
    p3 = phase == 3
    glow = glow * (0.9 if phase == 1 else 1.0)
    open_ = (0.55, 0.62, 0.8)[phase - 1] if open_ is None else open_
    E = EYE if eye_h is None else eye_h
    o = (CX + x, FL - up)
    q = local(o, lean)
    at = lambda u, v: q((u, -v))[0]  # noqa: E731
    pivot = at(0, E)
    al, ar = arms or (tilt, tilt)
    base = 13.0
    if whirl is not None:
        base = 9.0
    # its line, up into the dusk (or what is left of it)
    top = at(0, E + 17)
    line = line or ("snapped" if p3 else "taut")
    if line == "taut":
        p.cord([(top[0], top[1]), (top[0] + (CX - top[0]) * 0.3, 3)], CORD, 1.0)
        if phase == 2:                                           # strands springing off it
            for k, (v, s) in enumerate(((9, 1), (15, -1))):
                p.cord([(top[0], top[1] - v), (top[0] + s * 4, top[1] - v - 3), (top[0] + s * 5, top[1] - v)], CORD, tone=4)
    elif line == "snapped":
        s = K.sin(f * math.pi / 2)
        pts = [top, (top[0] - 3, top[1] - 6), (top[0] - 9, top[1] - 8), (top[0] - 15, top[1] - 4 + s), (top[0] - 18 - s, top[1] + 4 + s)]
        p.cord(pts, CORD, 1.0)
        e = pts[-1]
        for d in (-3, 0, 3):
            p.cord([e, (e[0] + d - 1, e[1] + 5)], CORD, tone=4)
    # pans: where they hang
    ln = [ARM * arm_len[0], ARM * arm_len[1]]
    if rays > 0:
        for k in range(12):
            a = k * 30 + f * 7
            p.put(p.poly([pol(pivot, a - 4, 15), pol(pivot, a, 17 + rays * (18 if k % 2 else 11)), pol(pivot, a + 4, 15)]), S_M if k % 2 else S_D)

    def side(s):
        i = 0 if s < 0 else 1
        hook = _arm(p, pivot, (al, ar)[i], s, ln[i])
        want = (left, right)[i]
        c = (hook[0] + drift, hook[1] + HANG)
        if want:
            c = (hook[0] if want[0] is None else CX + x + want[0], FL - want[1])
        fr = phase >= 2 and s < 0
        t = turns[i]
        if t is None and fr:
            t = math.degrees(math.atan2(hook[0] - c[0], c[1] - hook[1])) - 13
        _pan(p, hook, c, t, fr, glow, p3 and glow > 0.6 and load[i] > 2, load[i], f)
        return hook, c

    whirl_pans = None
    if whirl is not None:                                        # the beam foreshortened, pans flung out level
        a = math.radians(whirl)
        ends = []
        for s in (-1, 1):
            u, d = s * K.cos(a), s * K.sin(a)                    # d > 0: nearer to us
            ends.append((d, s, u))
        ends.sort()
        whirl_pans = ends
        _ring_smear(p, (pivot[0], pivot[1] + 6), 84, 12, whirl, True)
        d, s, u = ends[0]
        _spun(p, pivot, s, u, d, f)
    else:
        if order == "right_front":
            side(-1)
    # base
    if p3:
        _rubble(p, CX + x, f, rub)
        _spike(p, o, lean, base + 1, f)
    else:
        _plinth(p, CX + x, lift, spread, lean * 0.3)
    # the shaft: four drums, a light between them in phase 3
    cap_h = 10.0
    lo, hi = base, E - 12 - cap_h
    if whirl is not None:
        lo, hi, cap_h = base, base + 4, 7.0
    n = 4 if hi - lo > 26 else 2 if hi - lo > 9 else 1
    gap = 3.6 if p3 and n > 1 else 0.0
    dh = (hi - lo) / n
    if p3 and n > 1:                                             # the light inside
        U, V = p.xf(o[0], o[1], lean)
        core = (np.abs(U) < 13) & (V > lo) & (V < hi)
        p.put(core, S_M)
        p.put(core & (np.abs(U) < 9), S_C)
    ck = phase - 1 if cracks is None else cracks
    drums = []
    for k in range(n):
        t0, t1 = k / n, (k + 1) / n
        w0, w1 = 21.5 - 3.0 * t0, 21.5 - 3.0 * t1
        sh = (0.5, 2.2, -2.4, 1.2)[k] * (1.0 if p3 and n > 1 else 0.0)
        m = _drum(p, o, lean, lo + dh * k + gap / 2, lo + dh * (k + 1) - gap / 2, w0, w1, k, shift=sh)
        drums.append(m)
        v = lo + dh * k
        if ck and dh > 8:
            c = (((-16, 0.95), (-11, 0.6), (-13, 0.35), (-7, 0.05)), ((9, 0.95), (6, 0.5), (12, 0.1)), ((-4, 0.95), (-9, 0.62), (-5, 0.3), (-8, 0.05)), ((15, 0.9), (10, 0.55), (13, 0.1)))[k]
            _crack(p, m, [at(u, v + dh * t) for u, t in c], S_M if ck >= 2 else S_D if k % 2 else None)
        if ck and k == 1 and dh > 8:                              # a bite out of the corner
            bite = m & p.poly([at(-30, v + dh), at(-14, v + dh), at(-16, v + dh * 0.7), at(-30, v + dh * 0.35)])
            p.rgba[bite] = 0
            p.put(m & ~bite & R.dilate(bite), INK if not p3 else S_M)
        if k == 2 and ck < 2 and dh > 8:                         # sealed once, by whoever last checked it
            c = at(10.5, v + dh * 0.45)
            for a, b in (((-1, 1), (-3, 7)), ((1, 1), (2, 7))):
                p.put(p.cap((c[0] + a[0], c[1] + a[1]), (c[0] + b[0], c[1] + b[1]), 0.8), OXBLOOD[2])
            p.ball(c[0], c[1], 3.4, 3.2, OXBLOOD)
            p.put(p.ell(c[0], c[1], 1.3, 1.3), OXBLOOD[2])
    # lead collar and capital
    U, V = p.xf(o[0], o[1], lean)
    c0 = hi if whirl is None else hi
    c1 = c0 + cap_h
    t = np.clip((V - c0) / cap_h, 0, 1)
    hw = 18.6 + 8.0 * t ** 1.6
    cap = (V >= c0) & (V < c1) & (np.abs(U) < hw)
    if ck:
        cap &= ~((U < -17) & (V > c1 - 6 + (U + 26) * 0.4))
    p.tone(cap, STONE, _shaft_tone(U, hw) + 0.05, th=(0.18, 0.36, 0.54, 0.9))
    p.put(cap & (V > c1 - 1.3) & (U > -12), STONE[6])
    p.put(cap & (np.abs(V - c0 - cap_h * 0.55) < 0.6), STONE[2])
    band = (V >= c0 - 1.6) & (V < c0 + 1.6) & (np.abs(U) < 19.6)
    p.tone(band, LEAD, _shaft_tone(U, 19.6) + 0.12)
    # the scale the tongue plays over, cut into the upper drums
    if tongue and whirl is None and hi - lo > 34:
        arc_c = pivot
        X, Y = R.grid(W, H)
        r = np.hypot(X - arc_c[0], Y - arc_c[1])
        an = np.degrees(np.arctan2(X - arc_c[0], Y - arc_c[1])) + lean         # 0 = straight down the pillar
        plate = (r > 27) & (r < 38.5) & (np.abs(an) < 25) & (np.abs(U) < 17)
        p.ring(plate, STONE[1])
        p.put(plate, NIGHT[2])
        p.put(plate & (r > 36.8), PEWTER[5])
        for k in (-20, -10, 0, 10, 20):
            tick = plate & (np.abs(an - k) * r * math.pi / 180 < 0.6) & (r > (31.5 if k == 0 else 33.5))
            p.put(tick, S_D if k else S_M)
        td = 90 + (al + ar) / 2 * 0.62                         # clockwise tilt swings the tongue left
        a, b = pol(pivot, -td, 13), pol(pivot, -td, 36)
        t_ = p.taper(a, b, 2.4, 0.6)
        p.ring(t_)
        p.put(t_, PEWTER[5])
        p.put(t_ & R.shift(t_, 1, 0) & ~R.shift(t_, -1, 0), PEWTER[3])
    # beam, pans, eye
    for (u0, h0, rx, ry, a0, a1, w) in sweep:
        _smear(p, (CX + x + u0, FL - h0), rx, ry, a0, a1, w)
    if whirl is not None:
        kn = at(0, E + 14)
        p.ball(kn[0], kn[1], 3.6, 2.6, PEWTER)
        d, s, u = whirl_pans[1]
        _eye(p, pivot, lean, phase, open_, hot, (look[0], look[1]), f)
        _spun(p, pivot, s, u, d, f)
        _ring_smear(p, (pivot[0], pivot[1] + 6), 84, 12, whirl, False)
    else:
        kn = at(0, E + 14.5)
        p.form(p.poly(q((-4.6, -E - 11), (-3, -E - 17.5), (3, -E - 17.5), (4.6, -E - 11))), PEWTER, 0.05, radius=3)
        p.ball(kn[0], kn[1] - 3, 3.0, 3.0, PEWTER)
        if order == "right_front":
            side(1)
        else:
            side(-1)
            side(1)
        _eye(p, pivot, lean, phase, open_, hot, look, f)
    if held:                                                     # a counterweight between the pans
        big_weight(p, CX + x + held[0], FL - held[1], held[2], held[3] if len(held) > 3 else 0.0)
    if motes > 0:                                                # lights drawn up out of the pans to the eye
        for k in range(10):
            a = k * 36 + f * 23
            r = 34 - 15 * motes + (k % 3) * 5
            c = pol(pivot, a, r)
            if 5 < c[0] < W - 5 and 5 < c[1] < H - 8:
                p.under(p.line(c, pol(pivot, a - 9, r + 6)), S_D)
                p.put(p.ell(c[0], c[1], 1.7, 1.7), S_M)
                p.put(p.ell(c[0], c[1], 1.0, 1.0), S_C)
    if dust > 0:
        for k in range(12):
            a = -1 if k % 2 else 1
            xx = CX + x + a * (24 + (k // 2) * 6 + dust * 6)
            r = (4.6 - dust * 1.6) * (0.6 + 0.5 * R.hash01(k, f, 3))
            p.under(p.ell(xx, FL - r * 0.5 - dust * 5 * R.hash01(k, 5), r, r * 0.8) & p.rect(3, 3, W - 4, H - 2), STONE[4 if k % 3 else 5])
    EYES.setdefault((phase, pose), (math.floor(pivot[0]), math.floor(pivot[1])))
    p.done(True, f"{pose}_{phase}.{f}")
    return p


def big_weight(p, x, y, r, deg=0.0, hot=False):
    """The counterweight it throws: a lead drum with a ring on top and a star let into its face."""
    q = local((x, y), deg)
    a = q((0, -r - 2.6))[0]
    m = p.ell(a[0], a[1], r * 0.42, r * 0.42)
    p.ring(m)
    p.put(m, PEWTER[5])
    p.put(p.ell(a[0], a[1], r * 0.18, r * 0.18), INK)
    m = p.poly(q((-r * 0.75, -r), (r * 0.75, -r), (r, -r * 0.62), (r * 1.1, r), (-r * 1.1, r), (-r, -r * 0.62)))
    p.form(m, LEAD, 0.06, radius=max(3, r * 0.6))
    p.put(p.line(*q((-r * 0.95, -r * 0.5), (r * 0.95, -r * 0.5))) & m, LEAD[2])
    p.put(p.line(*q((-r * 0.7, -r + 0.6), (r * 0.7, -r + 0.6))) & m, LEAD[6])
    c = q((0, r * 0.25))[0]
    d = r * 0.42
    st = p.poly([(c[0], c[1] - d), (c[0] + d * 0.3, c[1] - d * 0.3), (c[0] + d, c[1]), (c[0] + d * 0.3, c[1] + d * 0.3), (c[0], c[1] + d),
                 (c[0] - d * 0.3, c[1] + d * 0.3), (c[0] - d, c[1]), (c[0] - d * 0.3, c[1] - d * 0.3)])
    p.put(st & m, S_C)
    p.put(st & R.erode(st), S_W)


def _smear(p, c, rx, ry, a0, a1, w):
    """The path of a swung pan: a hard crescent, bright on its outer edge, thickest where the pan is."""
    out, mid, inn = [], [], []
    for i in range(25):
        t = i / 24
        a = math.radians(a0 + (a1 - a0) * t)
        k = w * t ** 0.8
        out.append((c[0] + rx * K.cos(a), c[1] - ry * K.sin(a)))
        mid.append((c[0] + (rx - k * 0.4) * K.cos(a), c[1] - (ry - k * 0.4) * K.sin(a)))
        inn.append((c[0] + (rx - k) * K.cos(a), c[1] - (ry - k) * K.sin(a)))
    box = p.rect(2, 2, W - 3, H - 2)
    p.put(p.poly(out + inn[::-1]) & box, STONE[4])
    p.put(p.poly(out + mid[::-1]) & box, S_C)


def _ring_smear(p, c, rx, ry, turn, back):
    """The track of the whirl: a flat ring round the body; its far half first, the near half last."""
    X, Y = R.grid(W, H)
    d = np.sqrt(((X - c[0]) / rx) ** 2 + ((Y - c[1]) / ry) ** 2)
    an = np.degrees(np.arctan2((Y - c[1]) / ry, (X - c[0]) / rx)) % 360
    half = Y < c[1] if back else Y >= c[1]
    ph = (an - turn) % 180
    band = (np.abs(d - 1) < 0.05 + 0.10 * ph / 180) & half & (ph > 50) & p.rect(3, 3, W - 4, H - 3)
    p.put(band, STONE[4] if back else STONE[5])
    p.put(band & (d > 1.0) & (ph > 100), S_M if back else S_C)


def _spun(p, o, s, u, d, f):
    """One arm of the whirl: the pan flung level at the end of its chain. u: -1..1 across, d: depth."""
    ln = 34 * abs(u) + 6
    y = 6 * d
    e = (o[0] + (1 if u >= 0 else -1) * ln, o[1] + 2 + y * 0.5)
    c = (o[0] + 70 * u, o[1] + 9 + y)
    m = p.taper((o[0] + (6 if u >= 0 else -6), o[1]), e, 5.6, 3.2)
    X, Y = R.grid(W, H)
    p.tone(m, PEWTER, 0.55 - (Y - o[1] - 1 - y * 0.25) * 0.09)
    sg = 1 if u >= 0 else -1
    # the bowl seen on edge, its open side to the middle, lights pressed into it
    k = 0.45 + 0.55 * abs(u)
    q = local(c, sg * -(90 - 58 * (1 - abs(u))), 1, 1)
    for v in (-10, 0, 10):
        p.chain(q((v, -1))[0], e, PEWTER)
    bowl = p.blob(q((-15, -2), (-12, 4.5), (-5, 8.4), (5, 8.4), (12, 4.5), (15, -2)))
    for v, r in ((-7, 3), (0, 3.6), (7, 3)):
        a = q((v, -2.6))[0]
        m = p.ell(a[0], a[1], r, r)
        p.ring(m, NIGHT[1])
        p.put(m, S_M)
        p.put(p.ell(a[0], a[1], r * 0.62, r * 0.62), S_C)
    p.form(bowl, PEWTER, 0.05)
    a, b = q((-14.4, -1.6), (14.4, -1.6))
    p.put(p.cap(a, b, 0.8), PEWTER[6])


ROWS = {"idle": (4, 5, True), "walk": (6, 8, True), "pan_windup": (3, 5, False), "pan": (3, 12, False), "swing_windup": (3, 5, False), "swing": (4, 12, False),
        "tip_windup": (3, 4, False), "tip": (4, 5, True), "heave": (3, 5, False), "lob": (3, 10, False), "hurt": (2, 6, False),
        "gather": (3, 5, False), "cast": (4, 8, True), "whirl_windup": (3, 5, False), "whirl": (4, 14, True)}


def _phase(ph):
    B = lambda pose, f, **k: counterpoise(ph, pose, f, **k)  # noqa: E731
    p3 = ph == 3
    hop = 3.0 if p3 else 0.0
    sw = lambda f, n, a=1.0, d=0.0: K.wave(f, n, d, a)  # noqa: E731
    out = {}
    out["idle"] = [B("idle", f, tilt=sw(f, 4, 2.2), drift=sw(f, 4, 1.2, 0.25), lean=sw(f, 4, 0.5) + (sw(f, 4, 1.6, 0.25) if p3 else 0), up=hop * 0.5 * (f % 2), eye_h=EYE - 0.5 * BEAT[f]) for f in range(4)]
    walk = []
    for f in range(6):                                           # it walks its plinth forward, corner by corner
        a = K.sin(2 * math.pi * f / 6)
        walk.append(B("walk", f, lean=a * 4.0 + (3 if p3 else 1), tilt=-a * 5.0, drift=-4 - 3 * K.cos(2 * math.pi * f / 6), lift=(max(0.0, a) * 5, max(0.0, -a) * 5), x=a * 1.5,
                      up=abs(a) * 5 if p3 else 0))
    out["walk"] = walk
    # one arm straight up, its pan hauled to the top of the cell; the other sags to the floor
    out["pan_windup"] = [B("pan_windup", 0, lean=-3, arms=(-10, -24), open_=0.7, hot=0.3, look=(3, -1)),
                         B("pan_windup", 1, lean=-6, eye_h=95, arms=(-20, -40), right=(None, 106), open_=0.8, hot=0.6, look=(3, -2)),
                         B("pan_windup", 2, lean=-9, eye_h=93, arms=(-27, -54), right=(None, 124), left=(-70, 20), open_=0.95, hot=1.0, look=(3, -3))]
    out["pan"] = [B("pan", 0, lean=5, eye_h=94, arms=(16, 10), right=(66, 48), turns=(None, 0), open_=0.8, hot=0.6, look=(3, 2)),
                  B("pan", 1, lean=8, eye_h=90, arms=(24, 28), right=(68, 11), turns=(None, 0), open_=0.8, hot=0.6, look=(3, 4), dust=0.4),
                  B("pan", 2, lean=5, eye_h=92, arms=(16, 22), right=(68, 12), turns=(None, 6), open_=0.7, look=(3, 3), dust=0.9)]
    # both chains hauled round to its back, the whole pillar wrung after them
    out["swing_windup"] = [B("swing_windup", 0, lean=-4, tilt=-4, left=(-70, 40), right=(26, 42), open_=0.7, hot=0.3, look=(1, 1)),
                           B("swing_windup", 1, lean=-8, eye_h=95, tilt=-10, left=(-72, 48), right=(-16, 32), open_=0.8, hot=0.6, look=(3, 1)),
                           B("swing_windup", 2, x=2, lean=-13, eye_h=92, tilt=-15, left=(-73, 58), right=(-44, 28), open_=0.95, hot=1.0, look=(4, 1), turns=(42, 58))]
    out["swing"] = [B("swing", 0, lean=2, eye_h=92, tilt=4, left=(-20, 14), right=(30, 14), turns=(-10, -22), open_=0.9, hot=1.0, look=(4, 2), order="right_front",
                      sweep=((0, 60, 62, 48, 215, 300, 8),)),
                    B("swing", 1, x=2, lean=9, eye_h=90, tilt=9, left=(36, 15), right=(70, 17), turns=(-30, -40), open_=0.9, hot=1.0, look=(4, 2), sweep=((4, 62, 84, 58, 232, 309, 13),)),
                    B("swing", 2, x=2, lean=10, eye_h=90, tilt=5, left=(42, 22), right=(71, 32), turns=(-38, -56), open_=0.8, look=(4, 1), sweep=((4, 62, 84, 58, 285, 328, 5),)),
                    B("swing", 3, x=1, lean=5, eye_h=93, tilt=2, left=(-20, 38), right=(68, 42), open_=0.7, look=(3, 1))]
    # the beam goes over, straight as a rule, and stays there; the eye opens
    out["tip_windup"] = [B("tip_windup", 0, lean=1, tilt=9, open_=0.75, hot=0.3, look=(1, 0)),
                         B("tip_windup", 1, lean=2, tilt=20, open_=0.9, hot=0.6, look=(1, 0)),
                         B("tip_windup", 2, lean=3, tilt=30, open_=1.0, hot=1.0, look=(0, 0), load=(4, 9))]
    out["tip"] = [B("tip", f, lean=3, tilt=30 + sw(f, 4, 1.2), drift=sw(f, 4, 1.4, 0.25), open_=1.0, hot=1.0, look=(0, 0), load=(4, 9)) for f in range(4)]
    # hunched, both pans pressed together on a lead weight
    out["heave"] = [B("heave", 0, lean=3, eye_h=92, arms=(-16, 16), left=(-34, 44), right=(38, 44), open_=0.6, look=(1, 4), held=(2, 34, 7)),
                    B("heave", 1, lean=6, eye_h=84, arms=(-28, 30), left=(-24, 36), right=(32, 36), turns=(38, -38), open_=0.7, hot=0.6, look=(2, 4), held=(4, 34, 9)),
                    B("heave", 2, lean=9, eye_h=76, arms=(-36, 40), left=(-19, 32), right=(31, 32), turns=(56, -56), open_=0.8, hot=1.0, look=(2, 4), held=(6, 32, 10))]
    out["lob"] = [B("lob", 0, lean=-2, eye_h=100, arms=(18, -26), left=(-40, 92), right=(60, 106), turns=(28, -28), open_=0.9, hot=1.0, look=(3, -4), dust=0.3),
                  B("lob", 1, lean=-3, eye_h=99, arms=(12, -20), left=(-52, 78), right=(66, 94), turns=(14, -14), open_=0.8, look=(3, -3)),
                  B("lob", 2, lean=-1, arms=(4, -8), open_=0.7, look=(3, -1))]
    out["hurt"] = [B("hurt", 0, x=-3, lean=-11, eye_h=95, tilt=12, drift=12, open_=0.25, look=(-2, 1), glow=0.7, lift=(0, 5), up=2 if p3 else 0),
                   B("hurt", 1, x=-1, lean=-6, eye_h=97, tilt=6, drift=6, open_=0.35, look=(-1, 0), glow=0.7, lift=(0, 2))]
    if ph >= 2:                                                  # both arms up, the lights rise out of the pans
        out["gather"] = [B("gather", 0, eye_h=94, arms=(10, -10), open_=0.8, hot=0.4, look=(0, -1), motes=0.2),
                         B("gather", 1, eye_h=97, arms=(24, -24), open_=0.9, hot=0.6, look=(0, -3), motes=0.6, load=(4, 4)),
                         B("gather", 2, eye_h=101, arms=(38, -38), open_=1.0, hot=1.0, look=(0, -2), motes=1.0, load=(3, 3))]
        out["cast"] = [B("cast", f, eye_h=101, arms=(40 + f % 2, -40 - f % 2), open_=1.0, hot=1.0, look=(0, -2), rays=(0.6, 0.9, 0.7, 1.0)[f], load=(2, 2)) for f in range(4)]
    if p3:                                                       # the drums drop into each other, the chains wind up, then it spins flat
        out["whirl_windup"] = [B("whirl_windup", 0, lean=-6, eye_h=78, tilt=-6, left=(-50, 34), right=(44, 36), open_=0.8, hot=0.4, look=(3, 0)),
                               B("whirl_windup", 1, lean=-12, eye_h=60, tilt=-10, left=(-30, 26), right=(28, 24), turns=(20, -10), open_=0.9, hot=0.7, look=(4, 0), arm_len=(0.85, 0.85)),
                               B("whirl_windup", 2, lean=-16, eye_h=44, tilt=-14, left=(-31, 17), right=(28, 15), turns=(24, -14), open_=1.0, hot=1.0, look=(4, 0), arm_len=(0.7, 0.7), dust=0.4)]
        out["whirl"] = [B("whirl", f, eye_h=28, whirl=(12, 57, 102, 147)[f], open_=0.8, hot=1.0, look=((4, 0, -4, 0)[f], 0), rub=1.1, line="none", dust=0.5, up=2) for f in range(4)]
    return out


def counterpoise_frames():
    EYES.clear()
    out = []
    for ph in (1, 2, 3):
        got = _phase(ph)
        out += [(n if ph == 1 else f"{n}_{ph}", got[n]) for n in ROWS if n in got]
    C = counterpoise
    # asleep: a big old scale nobody has used for years, pans on the floor
    out.append(("rest", [C(1, "rest", f, eye_h=82, tilt=1.5, left=(-62, 11), right=(62, 11), turns=(4, -3), open_=(0, 0, 0.14, 0)[f], look=(2, 1), glow=(0.3, 0.3, 0.5, 0.3)[f], load=(5, 5)) for f in range(4)]))
    out.append(("roar", [C(1, "roar", 0, eye_h=80, tilt=-2, left=(-62, 11), right=(62, 12), open_=0.3, look=(0, 2), glow=0.6, dust=0.8),
                         C(1, "roar", 1, eye_h=90, tilt=6, lean=-3, open_=0.6, look=(1, 0), dust=0.5),
                         C(1, "roar", 2, eye_h=101, arms=(20, -20), lean=0, open_=1.0, hot=1.0, look=(0, -1), rays=0.6, dust=0.3),
                         C(1, "roar", 3, eye_h=102, arms=(26, -26), open_=1.0, hot=1.0, look=(0, -1), rays=1.0)]))
    out.append(("death", _death()))
    return out


def _death():
    C = counterpoise
    rng = lambda k, a: R.hash01(k, a, 61)  # noqa: E731
    out = [C(3, "death", 0, x=-2, up=2, lean=-9, arms=(14, -22), drift=10, open_=1.0, hot=1.0, look=(-1, -1), rays=1.0),
           C(3, "death", 1, lean=6, eye_h=92, arms=(-20, 34), left=(-66, 26), right=(54, 14), turns=(-24, 20), open_=0.5, look=(1, 3), dust=0.3, load=(4, 3)),
           C(3, "death", 2, lean=12, eye_h=80, arms=(-34, 46), left=(-62, 10), right=(52, 10), turns=(-10, 14), open_=0.25, look=(1, 4), dust=0.7, load=(2, 2), line="none")]
    husk = C(3, "still", 0, lean=9, eye_h=80, arms=(-30, 44), left=(-62, 10), right=(52, 10), turns=(-10, 14), open_=0.0, load=(2, 2), line="none", rub=1.2)
    EYES.pop((3, "still"), None)
    whole, dark = husk.pixels_(), husk.pixels_(dull=True)
    seeds = ((34, 146, -4, -6, 0), (150, 146, 5, 8, 0), (72, 150, -4, -14, 0), (122, 150, 4, 18, 0), (96, 140, -2, 6, 0), (101, 124, -14, -34, 6), (103, 108, 15, 30, 7),
             (56, 108, -14, -30, 9), (138, 104, 12, 24, 10), (106, 94, 4, 24, 13), (109, 78, -14, -56, 16))
    lights = lambda t, n: [(CX + (rng(k, 1) - 0.5) * (70 + 60 * t), 120 - (t * 150 - k * 8) * (0.7 + 0.4 * rng(k, 2))) for k in range(n) if t * 150 - k * 8 > 0]  # noqa: E731
    for f, t in enumerate((0.34, 0.62, 0.86, 1.0)):
        p = D(W, H)
        shatter(p, whole if f < 1 else dark, seeds, t, H - 2)
        for k in range(9):                                       # splinters of the drums
            x = CX + (k - 4) * 15 + 8 * rng(k, 3)
            y = min(FL - 2.5, 96 + 30 * rng(k, 4) + t * t * 70)
            s = 0.34 + 0.22 * rng(k, 5)
            q = local((x, y), 360 * rng(k, 6) * min(t, 0.9), s, s)
            p.block(q((-8, 5), (-9, -3), (-5, -6), (6, -5), (9, -1), (7, 5)), STONE, radius=2)
        p.done(True, f"death.{f + 3}")
        for x, y in lights((0.2, 0.46, 0.78, 1.0)[f], 14):
            if 5 < x < W - 5 and 6 < y < H - 14:
                p.mote(x, y, 2.4)
        out.append(p)
    last = D(W, H)
    shatter(last, dark, seeds, 1.0, H - 2)
    for k in range(9):
        s = 0.34 + 0.22 * rng(k, 5)
        q = local((CX + (k - 4) * 15 + 8 * rng(k, 3), FL - 2.5), 360 * rng(k, 6) * 0.9, s, s)
        last.block(q((-8, 5), (-9, -3), (-5, -6), (6, -5), (9, -1), (7, 5)), STONE, radius=2)
    out.append(last.done(True, "death.7"))
    return out


# --- effects ------------------------------------------------------------------------------------
def counterpoise_weight_fx():
    fly, burst = [], []
    for f in range(4):
        p = D(24, 24)
        a = f * 90
        c = pol((12, 12), a - 90, -1.4)
        big_weight(p, c[0], c[1], 6.0, a)
        fly.append(p.done(False, "counterpoise_weight.fly"))
    for f in range(4):
        p = D(24, 24)
        for k in range(7):
            c = pol((12, 12), k * 51.4 + 12 + f * 5, 2.5 + f * 2.0)
            r = 3.0 - f * 0.5
            q = local(c, k * 40 + f * 25)
            p.block(q((-r, r * 0.8), (-r * 0.8, -r), (r, -r * 0.6), (r * 0.7, r)), LEAD if k % 3 else PEWTER, radius=2)
        if f < 2:
            p.put(p.ell(12, 12, 3.6 - f * 1.6, 3.6 - f * 1.6), S_C)
            p.put(p.ell(12, 12, 2.0 - f, 2.0 - f), S_W)
        burst.append(p.done(False, "counterpoise_weight.burst"))
    return [("fly", fly), ("burst", burst)]


def counterpoise_plumb_fx():
    """A great bob let off its line: point down, the cut line streaming after it."""
    out = []
    for f in range(4):
        p = D(24, 40)
        s = (0, 1.4, 0, -1.4)[f]
        p.cord([(12, 13), (12 + s, 8), (12 - s, 2)], CORD, 0.7)
        q = local((12, 20))
        m = p.blob(q((-6.6, -4), (-8.4, 0.5), (-6.4, 6), (-2.4, 12), (0, 18.4), (2.4, 12), (6.4, 6), (8.4, 0.5), (6.6, -4), (0, -5)))
        p.form(m, LEAD, 0.05)
        cap = p.poly(q((-7.2, -2.4), (-6, -6), (-2.6, -8), (2.6, -8), (6, -6), (7.2, -2.4)))
        p.form(cap, PEWTER, 0.05, radius=4)
        p.put(p.line(*q((-6, 6), (6, 6))) & m, LEAD[2])
        tip = m & p.ell(12, 37.5, 4, 5.5)
        p.put(tip, S_M)
        p.put(tip & p.ell(12.4, 37, 1.8, 4), S_W if f % 2 else S_C)
        for k, x in enumerate((4, 20)):
            y = 6 + (f * 3 + k * 5) % 9
            p.under(p.line((x, y), (x, y + 4)), CORD[4])
        out.append(p.done(False, "counterpoise_plumb"))
    return [("fall", out)]


def counterpoise_wave_fx():
    """The floor itself heaved up and running: tilted flags, a star-white lip on the leading one."""
    out = []
    for f in range(4):
        p = D(32, 24)
        b = (0, 1.4, 2.4, 1.2)[f]
        for x, h, w, l, rm in ((6, 6 + f % 2, 4, 2, LEAD), (13, 11 + b * 0.6, 4.6, 4, STONE), (21, 17 + b, 5.4, 6, STONE)):
            m = p.block([(x - w, 23), (x - w + 1.4, 23 - h * 0.6), (x + l - 2, 23 - h), (x + l + 1, 23 - h + 1), (x + w + 1.4, 23 - h * 0.45), (x + w, 23)], rm, radius=4)
        lead = m & ~R.shift(m, -1, 0) & (R.grid(32, 24)[1] < 17)
        p.put(lead | (R.shift(lead, -1, 0) & m), S_C)
        for k in range(4):
            c = (24 - k * 5 + (f + k) % 3, 3 + (f * 3 + k * 5) % 9)
            p.under(p.rect(c[0], c[1], c[0] + 1, c[1] + 1), S_M if k % 2 else STONE[5])
        p.put(p.line((24, 21), (29, 22)), S_C)
        out.append(p.done(True, "counterpoise_wave"))
    return [("shockwave", out)]


ENEMIES = {"counterpoise": rows(counterpoise_frames)}
ENEMY_FX = {"counterpoise_weight": rows(counterpoise_weight_fx), "counterpoise_plumb": rows(counterpoise_plumb_fx), "counterpoise_wave": rows(counterpoise_wave_fx)}
ENEMY_GLOW = {"counterpoise": glow_overlay}
