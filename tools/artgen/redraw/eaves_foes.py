"""Foes of the Eaves (act 7), first half: Dustkin (a ball of fluff that packs itself hard to strike), Douser (a
candle-snuffer on two thin legs), Swathe (an armchair under its sheet), and what they send along the floor. The other
three are in redraw/eaves_foes_works.py, the boss in redraw/eaves_foes_caretaker.py, what they share in eaves_foes_kit.py.

All face right. Ground kinds stand on the last row but one; the last row is outline. Every windup row ends in
the pose the game holds.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R

from .foe_kit import between, enliven, keyed, mirrored, told
from .eaves_foes_kit import BEAT, BONE, DUST, LINEN, SHEET, SOOT, TICK, TIN, WALNUT, WOOL, E, fall_apart, glow_overlay, ik, local, cw, rows


# --- Dustkin (40x40, box 20x18) -------------------------------------------------------------------
def _fluff(p, c, r, turn, n, amp, seed, sx=1.0, sy=1.0, sweep=0.0):
    """A tufted ball: n tufts, every one its own length, bent over by `sweep` degrees."""
    pts = []
    for k in range(n):
        a = turn + k * 360 / n
        h = 0.6 + 0.8 * R.hash01(k, seed, 5)
        pts += [cw((0, 0), a - 130 / n, r * (1 - amp * 0.35)), cw((0, 0), a + sweep, r * (1 + amp * h))]
    return p.poly(K.spline([(c[0] + x * sx, c[1] + y * sy) for x, y in pts], True, 5))


CURLS = ((-0.42, -0.36, 0.34, 200), (0.34, -0.10, 0.36, 330), (-0.22, 0.38, 0.32, 90), (0.36, 0.44, 0.22, 20))


def dustkin(x=20.0, y=28.5, r=10.0, sx=1.0, sy=1.0, turn=0.0, look="loose", eyes=0.0, face=0.0, bits=1.0, f=0, dust=0.0, sweep=0.0, trail=0, tag="dustkin"):
    """look: loose (pale, holes in it, strands standing off), half, thick (dark, close, tufts like bristles);
    eyes: 0 shut .. 1 burning; face: which way they look, in degrees; bits: how far loose flecks stand off it."""
    p = E(40, 40)
    fl = 39.0
    loose = look == "loose"
    rm = {"loose": DUST, "half": {**{k: DUST[k - 1] for k in range(2, 7)}, 1: DUST[1]}, "thick": WOOL}[look]
    for k in range(trail):                                     # what it sheds behind it
        c = (x - r - 3 - k * 3.6, fl - 3 - 3.4 * R.hash01(k, f, 8))
        m = p.ell(c[0], c[1], 3.0 - k * 0.5, 2.4 - k * 0.4) & p.box()
        p.under(m, DUST[5 if (k + f) % 2 else 4])
    if loose:                                                  # strands that stand off it
        for k, (a, l) in enumerate(((205, 5.5), (250, 4.5), (300, 5), (345, 4), (160, 4.5))):
            a += turn + 6 * K.sin(f * math.pi / 2 + k * 1.9)
            b = cw((x, y), a, r * 0.9)
            e = cw(b, a + 25, l * bits)
            m = cw(b, a - 5, l * bits * 0.6)
            for s in (p.line(b, m), p.line(m, e)):
                p.under(s & p.box(), DUST[2])
    n, amp = {"loose": (9, 0.20), "half": (11, 0.20), "thick": (12, 0.26)}[look]
    m = _fluff(p, (x, y), r, turn, n, amp, 3 if loose else 4, sx, sy, sweep)
    m &= p.rect(2, 2, 37, 38)
    p.form(m, rm, 0.02 if loose else -0.05, cuts=(0.26, 0.46, 0.70, 0.95) if loose else (0.24, 0.44, 0.76, 0.96))
    in_ = R.erode(R.erode(m))
    for k, (u, v, cr, a0) in enumerate(CURLS):                 # the way the fluff is wound
        g = math.radians(turn)
        c = (x + (u * K.cos(g) - v * K.sin(g)) * r * sx, y + (u * K.sin(g) + v * K.cos(g)) * r * sy)
        pts = [cw(c, a0 + turn + d, cr * r * (1 - d / 520)) for d in range(0, 271, 30)]
        arc = np.zeros_like(m)
        for a, b in zip(pts, pts[1:]):
            arc |= p.line(a, b)
        p.put(arc & in_, rm[3 if loose else 2])
        p.put(R.shift(arc, 0, 1) & in_ & ~arc & (R.grid(40, 40)[1] < y + 2), rm[6 if loose else 5])
    # what is caught in it: a button and an end of blue thread
    g = math.radians(turn)
    at = lambda u, v: (x + (u * K.cos(g) - v * K.sin(g)) * r * sx, y + (u * K.sin(g) + v * K.cos(g)) * r * sy)  # noqa: E731
    b = at(-0.52, 0.42)
    p.button(b[0], b[1], 2.0)
    a, b, c = at(0.1, -0.72), at(-0.35, -0.86), at(-0.75, -1.1)
    p.put((p.line(a, b) | p.line(b, c)) & p.box(), TICK[4])
    # two eyes in a dark gap in the fluff
    ex, ey = x + r * 0.34 * sx, y + r * 0.02
    if look != "loose" or eyes > 0:
        q = local((x, y), face)
        gap = p.poly(q((-1.6, -3.4), (9.0, -3.4), (9.6, 0.4), (8.2, 2.8), (0.0, 2.8), (-2.6, 0.4))) & R.erode(m)
        p.put(gap, SOOT[2] if look == "thick" else DUST[1])
        for u in (1.6, 6.4):
            ex, ey = q((u, -0.6))[0]
            p.eye(ex - 1, ey - 1, eyes, shut=eyes <= 0)
    else:
        for u in (-0.6, 4.4):                                  # asleep: two creases
            p.put(p.rect(ex + u, ey, ex + u + 2, ey) & m, DUST[1])
    if bits > 0:                                               # flecks round it that belong to it
        for k, (a, d, s) in enumerate(((190, 1.55, 1.5), (232, 1.5, 1.0), (318, 1.5, 1.4), (12, 1.6, 1.0), (280, 1.62, 0.9))):
            if not loose and k > 1:
                break
            a += turn * 0.4 + 8 * K.sin(f * math.pi / 2 + k)
            c = cw((x, y), a, r * (1 + (d - 1) * bits))
            if 4 < c[0] < 36 and 4 < c[1] < 36:
                e = p.ell(c[0], c[1], s + 0.5, s) | p.line(c, (c[0] - s - 1, c[1] + 1))
                p.under(e, rm[3 if loose else 2])
                p.under(R.shift(e, 0, -1), rm[5 if loose else 3])
    p.puffs(x, fl, dust, f, 6, 7)
    return p.done(True, tag)


def dustkin_frames():
    B = keyed(dustkin)
    w8 = lambda f, d=0.0: K.wave(f, 8, d)  # noqa: E731
    idle = [B(y=27.5 + 0.5 * (1 - w8(f, 0.25)), sx=1 + 0.03 * w8(f), sy=1 - 0.03 * w8(f), turn=4 * w8(f, 0.25), f=f // 2, bits=1 + 0.12 * w8(f, 0.2)) for f in range(8)]
    # a draught: it is all but taken along, and pulls itself together again
    look = [B(turn=6, bits=1.3), B(x=21, turn=16, sx=1.06, sy=0.96, bits=1.6, sweep=-10, f=1), B(x=22.4, y=27.6, turn=26, sx=1.12, sy=0.93, bits=1.9, sweep=-20, f=2), B(x=23, y=27.2, turn=30, sx=1.14, sy=0.92, bits=2.0, sweep=-24, f=3), B(x=21.6, turn=18, sx=1.02, bits=1.6, sweep=-8),
            B(x=19, turn=-8, sx=0.95, sy=1.05, bits=1.0, f=1), B(x=19.4, y=29, turn=-4, r=9.2, sx=1.04, sy=0.95, bits=0.6, f=2), B(y=28.6, turn=0, r=9.8, bits=0.9, f=3)]
    walk = [B(x=20, y=27 - 2 * abs(K.sin(f * math.pi / 8)), turn=f * 11 - 38, sweep=-10, sx=1.04, sy=0.97, f=f % 4, trail=2) for f in range(8)]
    thick = [B(y=29.8 + 0.3 * w8(f), r=8.4, look="thick", eyes=0.6, turn=2 * w8(f), bits=0.8, f=f // 2) for f in range(8)]
    march = [B(y=28.6 - 0.6 * abs(w8(f)) * 1.6, r=8.4, look="thick", eyes=0.6, turn=8 * w8(f), face=3 * w8(f), bits=0.6, f=f // 2, trail=1) for f in range(8)]
    windup = [B(x=19, y=29, r=9.6, sx=1.08, sy=0.92, look="half", eyes=0.2, turn=-14, bits=0.5),
              B(x=17, y=30, r=9.0, sx=1.10, sy=0.90, look="thick", eyes=0.6, turn=-30, face=-5, bits=0.3, sweep=12),
              B(x=15, y=30.6, r=9.0, sx=1.02, sy=0.86, look="thick", eyes=1.0, turn=-44, face=-10, bits=0, sweep=26, dust=0.25)]
    roll = [B(x=22, y=28.5, r=8.8, look="thick", eyes=1.0, turn=f * 90, face=f * 90, bits=0, sweep=-24, trail=4, f=f) for f in range(4)]
    recover = [B(x=21, y=29.4, r=8.8, sx=1.18, sy=0.82, look="thick", eyes=0.6, turn=20, dust=0.3, bits=0.2), B(y=29, r=9.0, sx=1.12, sy=0.88, look="half", eyes=0.3, turn=10, dust=0.5, bits=0.4), B(y=28, r=9.6, sx=0.94, sy=1.05, look="half", eyes=0, turn=-14, bits=1.1, f=1, dust=0.8),
               B(y=27.4, r=9.9, sx=1.02, turn=-4, bits=1.7, f=1), B(y=28, r=10, sx=1.06, sy=0.95, turn=12, bits=1.5, f=2), B(y=27.8, turn=4, bits=1.2, f=3)]
    hurt = [B(x=18, y=27, r=9.4, sx=0.88, sy=1.10, look="half", eyes=0.3, turn=-30, bits=1.7), B(x=19, y=28, r=9.8, look="half", turn=-14, bits=1.3, f=2), B(y=28, r=9.9, look="half", sx=1.05, sy=0.95, turn=5, bits=1.1, f=3)]
    # two eyes that weren't there a moment ago
    notice = [B(y=28.4, r=9.6, sx=1.06, sy=0.94, look="half", turn=-4, bits=0.9), B(y=25.6, r=10, sx=0.94, sy=1.08, look="half", eyes=0.6, turn=4, bits=1.9, f=1), B(y=27, look="half", eyes=0.6, turn=2, bits=1.5, f=2), B(y=28.2, r=9.8, look="half", eyes=0.3, bits=1.1, f=3)]
    settle = [B(x=21, y=29.6, r=9.0, sx=1.14, sy=0.86, look="half", eyes=0.3, turn=8, bits=0.5, dust=0.4), B(x=20, y=28, r=9.5, sx=0.96, sy=1.04, look="half", turn=-5, bits=1.2, f=1), B(y=27.8, r=9.9, turn=3, bits=1.1, f=2)]
    # it holds its breath, sneezes, and there was never more to it than a button and an end of thread
    death = told(B, B(x=18, y=26, r=9.2, look="half", eyes=1.0, sx=0.86, sy=1.12, turn=-34, bits=1.0), B(x=19, y=29, r=8.6, sx=1.10, sy=0.88, look="half", turn=-10, bits=0.4), B(y=26.4, r=11.4, sx=1.04, sy=1.02, turn=6, bits=1.0, f=1), B(y=26.2, r=11.8, sx=0.99, sy=1.06, turn=9, bits=1.3, f=2))
    clumps = ((-7, -3, 6.0, 0), (5, -6, 5.4, 1), (0, 4, 6.4, 0), (-3, -9, 4.4, 0), (9, 3, 4.6, 1), (-10, 5, 4.2, 1), (3, -1, 5.6, 0))
    for k, t in enumerate((0.25, 0.55, 0.8, 1.0, 1.0, 1.0)):   # clumps drift apart, a low heap stays, the button spins down on it
        p = E(40, 40)
        if t >= 0.8:
            p.form(p.blob([(5, 38), (9, 35.6), (15, 34 + t), (21, 32.6 + t), (27, 34.4), (32, 36), (35, 38), (35, 40), (5, 40)]), DUST, 0.05, radius=4)
        for i, (u, v, r, dk) in enumerate(clumps):
            if t == 1.0 and i > 3:
                continue
            o = (20 + u * (1 + 0.75 * t), 27 + v - 6 * K.sin(math.pi * t) * (1 if i % 2 else 0.5) + (9 - v) * t * t)
            rr = r * (1 - 0.42 * t)
            m = _fluff(p, (o[0], min(o[1], 37.6 - rr * 0.6)), rr, i * 37 + 50 * t, 7, 0.2, 10 + i, 1 + 0.35 * t, 1 - 0.25 * t) & p.rect(3, 3, 36, 38)
            p.form(m, {**{j: DUST[j - 1] for j in range(2, 7)}, 1: DUST[1]} if dk else DUST, 0.0, cuts=(0.26, 0.46, 0.70, 0.95))
        b = ((23, 15), (25, 12), (26, 20), (27, 32), (27, 32.6), (27, 33.4))[k]
        if k in (1, 3):                                        # on its edge as it spins
            m = p.ell(b[0], b[1], 0.9, 2.2)
            p.ring(m, BONE[1])
            p.put(m, BONE[5])
        else:
            p.button(b[0], b[1], 2.2)
        y = (19, 22, 29, 35.4, 36, 36)[k]
        p.put((p.line((10, y), (14, y - 2)) | p.line((14, y - 2), (18, y))) & p.box(), TICK[4])
        death.append(p.done(True, "dustkin.death"))
    r = enliven(B, [("idle", idle), ("walk", walk), ("windup", windup), ("roll", roll), ("recover", recover), ("settle", settle), ("notice", notice), ("hurt", hurt), ("death", death), ("idle_thick", thick), ("walk_thick", march)],
                20, {}, (), whole=("idle", "walk", "roll", "recover", "settle", "notice", "idle_thick", "walk_thick"), past=1.06, rise=None)
    r = [(n, f) for n, f in r if n not in ("turn", "flinch", "idle_look")]          # (round as it is, it has no other side)
    return [*r[:1], ("idle_look", look), *r[1:], ("flinch", hurt)]


# --- Douser (48x48, box 18x26) ----------------------------------------------------------------------
CONE = ((-10.6, 0.0), (-9.4, -3.4), (-6.8, -9.0), (-3.6, -14.6), (-1.6, -17.2), (1.6, -17.2), (3.6, -14.6), (6.8, -9.0), (9.4, -3.4), (10.6, 0.0))


def _cone(p, o, deg, s=1.0, maw=0.0, rmp=TIN, eyes=None):
    """The snuffer's cone; `o` is the middle of its rim. maw: how far we look into it (0..1), eyes = (hot, shut) in there."""
    q = local(o, deg, s, s)
    rim = p.poly(q(*[(11.2 * K.cos(math.radians(a)), (0.8 + 4.6 * maw) * K.sin(math.radians(a))) for a in range(0, 360, 20)]))
    body = p.poly(K.spline(q(*CONE), False, 5))
    U, V = p.xf(o[0], o[1], deg)
    hw = np.interp(V / s, (0, 3.4, 9, 14.6, 17.4), (10.6, 9.4, 6.8, 3.6, 1.6)) * s
    n = np.clip(U / hw, -1, 1)
    p.ring(body | rim)
    p.tone(body, rmp, 0.60 - 0.58 * (n - 0.36) ** 2 - 0.10 * (n < -0.5), th=(0.14, 0.34, 0.50, 0.592), outline=False)
    p.put(body & (np.abs(V / s - 11.6) < 0.6), rmp[2])        # a turned ring round its neck
    p.put(body & (np.abs(V / s - 4.6) < 0.5), rmp[3])
    if maw > 0:
        p.put(rim, rmp[4])
        p.put(R.erode(rim), SOOT[2])
        p.put(rim & ~R.erode(rim) & (U > 0), rmp[6])
    else:
        p.put(rim, rmp[5])
        p.put(rim & (U < -3 * s), rmp[3])
    k = q((0, -18.4))[0]
    p.ball(k[0], k[1], 1.9, 1.7, rmp)
    if eyes is not None:
        for u in (0.6, 5.0):
            e = q((u, 0.6 + maw))[0]
            p.eye(e[0] - 1, e[1] - 1, eyes[0], shut=eyes[1])
    return q


def _handle(p, a, pts, rmp=TIN):
    """The long curled handle, its ring at the end: a tail."""
    P_ = K.spline([a, *pts], False, 6)
    p.path(P_, 1.5, 1.1, rmp)
    e = P_[-1]
    r = p.ell(e[0], e[1] - 2.4, 3.4, 3.4) & ~p.ell(e[0], e[1] - 2.4, 1.7, 1.7)
    p.ring(r)
    p.put(r, rmp[4])
    p.put(r & ~R.shift(r, 0, 1), rmp[6])


def _wire(p, hip, foot, far, bend=1, toe=0.0):
    """A thin wire leg with a knuckle knee and a flat tin shoe."""
    an = (foot[0], foot[1] - 1.6)
    d = math.hypot(an[0] - hip[0], an[1] - hip[1])
    l = max(6.4, d * 0.52)
    kn = ik(hip, an, l, l, bend)
    rm = SOOT if far else TIN
    p.cord([hip, kn, an], rm, 0.75, tone=4 if far else 5)
    p.ball(kn[0], kn[1], 1.5, 1.5, rm)
    q = local(foot, toe)
    p.form(p.poly(q((-2.2, 0), (-1.6, -2.6), (1.4, -2.8), (4.4, -1.4), (4.6, 0))), rm, -0.05, radius=2)


def douser(x=24.0, rim=26.0, deg=0.0, feet=((-4.0, 0.0, 0.0), (4.0, 0.0, 0.0)), tail=((-13, -19), (-18, -28)), hot=0.4, shut=False, look=0.0, maw=0.0,
           body=True, smoke=0.0, f=0, dust=0.0, squash=1.0, bend=(1, 1), cone_at=None, down=False, marks=0.0, tag="douser"):
    """rim: height of the cone's rim on the sheet; feet: (x, height, turn); tail: two points of the handle from the
    middle of the cone; body: the scorched stub that lives under it; cone_at: the cone off to somewhere else."""
    p = E(48, 48)
    fl, s = 47.0, 0.80
    low = lambda y: fl - (fl - y) * 0.72  # noqa: E731
    rim = low(rim)
    feet = [(a * 0.86, b * 0.8, c) for a, b, c in feet]
    tail = [(a * 0.86, b * 0.8) for a, b in tail]
    o = (x, rim)
    if marks > 0:                                              # falling: air torn off the cone
        for k, (dx, l) in enumerate(((-9, 8), (9, 7), (-4, 5), (5, 5))):
            p.put(p.line((x + dx, rim - 19 - l * marks), (x + dx, rim - 19)) & p.box(), LINEN[5 if k % 2 else 6])
    hip = local(o, deg, s, s)((-3.4, 5.0), (3.4, 5.0))
    if not down:
        for i, (fx, fy, fd) in enumerate(feet):
            _wire(p, hip[i], (x + fx, fl - fy), i == 0, bend[i], fd)
    c = (24 + (cone_at[0] - 24) * 0.8, low(cone_at[1]) + 1, cone_at[2]) if cone_at else (x, rim, deg)
    qc = local((c[0], c[1]), c[2], s, s)
    root = qc((-5.6, -10.0))[0]
    _handle(p, root, [(c[0] + u, c[1] + v) for u, v in tail])
    if body:
        q = local(o, deg, s, s)
        b = p.blob(q((-7.4, -2), (-7.6, 3.2), (-5.4, 7.6), (0, 8.8), (5.4, 7.6), (7.6, 3.2), (7.4, -2), (0, -5)))
        p.form(b, SOOT, 0.02)
        for u in (-0.2, 5.0):
            e = q((u + look, 3.4))[0]
            p.eye(e[0] - 1, e[1] - 1, hot, shut=shut)
    _cone(p, (c[0], c[1]), c[2], s, maw=maw)
    if smoke > 0:                                              # what is left of a light, coming out under the rim
        for k, s in enumerate((-1, 1)):
            b = (x + s * 9.5, rim - 1)
            pts = [b, (b[0] + s * 2.5, b[1] - 4), (b[0] + s * (0.6 + 1.2 * K.sin(f * math.pi / 2 + k)), b[1] - 8 * smoke), (b[0] + s * 2.6, b[1] - 13 * smoke)]
            m = np.zeros((48, 48), bool)
            P_ = K.spline(pts, False, 5)
            for i, (a, b2) in enumerate(zip(P_, P_[1:])):
                m |= p.cap(a, b2, 1.2 - 0.6 * i / len(P_))
            p.under(m & p.box(), DUST[2])
    p.puffs(x, fl, dust, f, 8, 9)
    return p.done(True, tag)


def douser_frames():
    B = keyed(douser)
    idle = [B(rim=27 + (0, 0, 1, 1)[f], tail=((-13, -18 + (0, 1, 1, 0)[f]), (-17 + (0, 0, 1, 1)[f], -27 + BEAT[f] * 0.5)), f=f, shut=f == 3) for f in range(4)]
    walk = []
    for f in range(8):                                         # a prance on tiptoe
        a = 2 * math.pi * f / 8
        up = [max(0.0, K.sin(a + d)) * 6 for d in (0, math.pi)]
        st = [K.cos(a + d) * 5.5 for d in (0, math.pi)]
        walk.append(B(rim=26 - abs(K.sin(a)) * 2, deg=5 + 4 * K.sin(a), f=f, tail=((-14, -17 - 2 * K.cos(a)), (-19, -25 - 3 * K.cos(a - 0.8))),
                      feet=((st[0], up[0], up[0] * 4), (st[1], up[1], up[1] * 4))))
    # it goes down on its knees, then stands up as tall as it gets, cone tipped back, its dark open to you
    windup = [B(rim=33, deg=6, feet=((-7, 0, 0), (7, 0, 0)), bend=(1, -1), tail=((-14, -15), (-20, -22)), hot=0.6),
              B(rim=26, deg=-10, feet=((-4, 0, 0), (5, 0, 0)), tail=((-13, -12), (-19, -14)), maw=0.5, hot=0.6),
              B(rim=21.5, deg=-20, feet=((-3, 0, 24), (5, 0, 24)), tail=((-13, -7), (-19, -5)), maw=0.95, hot=1.0, look=0.8)]
    drop = [B(rim=20, deg=-6, feet=((-6, 12, 40), (6, 13, 50)), bend=(1, 1), tail=((-9, -19), (-12, -16)), hot=1.0),
            B(rim=26, deg=0, feet=((-9, 13, 60), (9, 13, -60)), bend=(1, -1), tail=((-6, -18), (-9, -21)), hot=1.0, marks=0.8),
            B(rim=45.4, deg=0, down=True, body=False, tail=((-14, -18), (-22, -21)), dust=0.4)]
    # stuck: the cone sits fast on the boards; a knee and a shoe are out on either side, pulling
    def fast(a, rim=45.4, tail=(0.0, 0.0), knees=0.0, out=14.0, f=0, dust=0.0):
        p = B(rim=rim, deg=a * 1.6, down=True, body=False, tail=((-13, -18 + a + tail[0]), (-19 - a, -25 + a * 2 + tail[1])), f=f, dust=dust)
        under = p.rgba.copy()
        p2 = E(48, 48)
        for s, far in ((-1, True), (1, False)):
            y = 39.5 - (1 + a * s) * 0.9 - knees
            _wire(p2, (24 + s * 5, 43), (24 + s * out, min(46.4, y + 5.5 + knees)), far, s, 0)
        p2.rgba[under[..., 3] > 0] = under[under[..., 3] > 0]
        return p2.done(True, "douser.stuck")
    stuck = [fast((-1, -0.4, 1, 2, 2.2, 1.4, 0, -0.8)[f], 45.4 - (0, 0, 0, 0.6, 1, 0.5, 0, 0)[f], knees=(0, 0, 0.6, 1.2, 1.4, 0.8, 0, 0)[f], f=f // 2) for f in range(8)]
    stuck_hit = [fast(-5, tail=(7, 11), out=15), fast(-2.4, tail=(2, 4))]
    rise = [fast(3, 42, knees=2.4, out=12), B(rim=34, deg=12, feet=((-8, 0, 0), (8, 0, 0)), bend=(-1, 1), tail=((-14, -16), (-21, -24)), dust=0.5), B(rim=25, deg=-7, feet=((-5, 0, 0), (6, 0, 0)), tail=((-13, -20), (-16, -28)), dust=0.8)]
    # capping: it takes its cone off by the handle and holds it out over the lamp, the stub bare
    cap_windup = [B(deg=4, rim=27, feet=((-5, 0, 0), (6, 0, 0)), cone_at=(25, 23, 10), hot=0.6, tail=((-13, -14), (-19, -20))),
                  B(deg=6, rim=28, feet=((-6, 0, 0), (7, 0, 0)), cone_at=(29, 19.5, 22), hot=0.8, tail=((-14, -8), (-19, -10)), maw=0.5),
                  B(deg=8, rim=29, feet=((-8, 0, 0), (7, 0, 0)), cone_at=(33, 21, 30), hot=1.0, tail=((-13, -4), (-21, -2)), maw=0.9)]
    capping = [B(deg=0, rim=36 + (0, 0, 1, 0)[f], feet=((-10, 0, 0), (10, 0, 0)), bend=(-1, 1), shut=True, smoke=(0.6, 0.8, 1.0, 0.8)[f], f=f,
                 tail=((-13, -15), (-17 + (0, 1, 1, 0)[f], -22))) for f in range(4)]
    recover = [B(rim=28 + (0, 1, 1, 0)[f], deg=(8, 10, 8, 6)[f], feet=((-6, 0, 0), (6, 0, 0)), bend=(1, -1), tail=((-13, -9), (-19, -5 + BEAT[f])), hot=0.0, shut=f % 2 == 1, f=f) for f in range(4)]
    hurt = [B(x=22, rim=26, deg=-22, feet=((-3, 0, 0), (7, 5, -30)), tail=((-14, -10), (-17, -18)), shut=True), B(x=23, rim=27, deg=-12, feet=((-4, 0, 0), (6, 2, -14)), tail=((-13, -14), (-18, -22)), shut=True)]
    # it starts so that its hat flies up; caught, and pulled down
    notice = [B(rim=29, squash=0.96), B(rim=23.4, deg=-8, feet=((-4, 2, 20), (5, 2, 20)), tail=((-12, -23), (-15, -31)), maw=0.35, hot=0.8), B(rim=25, deg=-4, tail=((-13, -20), (-17, -29)), maw=0.15, hot=0.6), B(rim=28, deg=4, tail=((-13, -17), (-18, -25)), hot=0.5)]
    settle = [B(rim=32, deg=8, feet=((-7, 0, 0), (7, 0, 0)), bend=(1, -1), tail=((-13, -13), (-19, -18))), B(rim=26, deg=-4, tail=((-13, -20), (-17, -29))), B(rim=27.6, deg=1)]
    # put out: a last thread of smoke, the legs go, and the cone comes down over what was under it and rocks itself still
    def bell(a, smoke, f=0, dust=0.0):
        p = B(rim=45.4, deg=a, down=True, body=False, tail=((-13, -17 + a * 0.5), (-19, -23 + a)), f=f, dust=dust)
        under = p.rgba.copy()
        p2 = E(48, 48)
        for s, l in ((-1, 15.0), (1, 14.0)):                   # two shoes, toes up
            q = local((24 + s * l, 46), s * 62)
            p2.cord([(24 + s * 6, 44.6), (24 + s * (l - 2), 45)], TIN if s > 0 else SOOT, 0.75, tone=4)
            p2.form(p2.poly(q((-2.2, 0), (-1.6, -2.6), (1.4, -2.8), (4.4, -1.4), (4.6, 0))) & p2.rect(2, 2, 45, 46), TIN if s > 0 else SOOT, -0.05, radius=2)
        p2.rgba[under[..., 3] > 0] = under[under[..., 3] > 0]
        for k in range(smoke):                                 # out of the knob on top
            y = 29 - k * 4.4 - f % 2
            m = p2.ell(24 + a * 0.3 + 1.6 * K.sin(f * 1.3 + k * 1.7), y, 1.2 + 0.5 * k, 1.5 + 0.4 * k)
            p2.under(m & p2.box(), DUST[4 if k < 2 else 3])
        return p2.done(True, "douser.death")
    death = told(B, B(x=22, rim=24, deg=-30, feet=((-3, 1, 0), (8, 8, -40)), tail=((-14, -6), (-16, -13)), hot=1.0), 0.6, B(rim=27, deg=3, feet=((-5, 0, 0), (5, 0, 0)), shut=True, smoke=0.7), B(rim=27.6, deg=-2, feet=((-5, 0, 0), (5, 0, 0)), shut=True, smoke=1.0, f=1),
                 bell(0, 0, dust=0.4), bell(9, 1, 1, dust=0.8), bell(-6, 2, 2), bell(3, 3, 3), bell(-1, 3, 4), bell(0, 1, 5), bell(0, 0))
    r = enliven(B, [("idle", idle), ("walk", walk), ("windup", windup), ("drop", drop), ("stuck", stuck), ("stuck_hit", stuck_hit), ("rise", rise), ("cap_windup", cap_windup), ("capping", capping), ("recover", recover), ("notice", notice), ("settle", settle), ("hurt", hurt), ("death", death)],
                24, dict(feet=((-2.0, 0.0, 0.0), (2.0, 1.5, 0.0)), tail=((-4.0, -24.0), (-2.0, -31.0)), look=-2.4),
                (dict(deg=8.0, look=1.0, tail=((-14, -15), (-20, -21))), dict(deg=-9.0, look=-4.0, tail=((-12, -22), (-15, -30))), dict(rim=30.0, shut=True, smoke=0.5), dict(rim=26.0, deg=-3.0, tail=((-13, -20), (-17, -29)))),
                whole=("walk", "drop", "stuck", "stuck_hit", "rise", "notice", "settle"), loops=("capping", "recover"), past=1.06, rise=None)
    return r


# --- Swathe (96x64, box 26x40) ----------------------------------------------------------------------
def _chair(p, x, fl, deg=0.0, s=1.0, slump=0.0, hot=0.5, shut=False, legs=((-9, 0), (9, 0)), back=1.0):
    """What stands under the sheet: the bare walnut frame of a wing chair, a dark panel between its rails with two eyes in it.
    slump: how far the back has sunk forward and down."""
    seat = fl - 14 * s + slump * 7
    q = local((x, seat), deg)
    for i, (u, up) in enumerate(((legs[0][0] + 4, legs[1][1] * 0.6), (legs[1][0] - 4, legs[0][1] * 0.6), legs[0], legs[1])):
        a = q((u * 0.86, 1))[0]
        p.limb(a, (x + u * (1 + 0.25 * slump), fl - 1.6 - up), 2.2, 1.4, {**WALNUT, 5: WALNUT[4], 6: WALNUT[4]} if i < 2 else WALNUT)
        p.ball(x + u * (1 + 0.25 * slump), fl - 1.8 - up, 2.1, 1.9, WALNUT)
    b = local(q((-7, 0))[0], deg - 8 + slump * 40)
    h = 25 * back
    panel = p.blob(b((-3.6, 0), (-4.6, -h * 0.6), (-2.2, -h * 0.98), (4.2, -h * 1.05), (10.6, -h * 0.98), (12.4, -h * 0.6), (10, 0)))
    p.form(panel, SOOT, 0.0)
    for a_, c_, w in (((-4, 1), (-4.8, -h * 0.62), 1.6), ((10.4, 1), (12.6, -h * 0.62), 1.6), ((3.4, 0), (3.8, -h * 0.55), 1.2), ((-0.4, 0), (-0.6, -h * 0.55), 1.0), ((7.2, 0), (8.0, -h * 0.55), 1.0)):
        a, c = b(a_, c_)
        p.limb(a, c, w, w, WALNUT)
    pts = K.spline(b((-4.8, -h * 0.62), (-4.4, -h * 0.9), (-1, -h * 1.02), (4, -h * 1.10), (9, -h * 1.02), (12.4, -h * 0.9), (12.6, -h * 0.62)), False, 5)
    p.path(pts, 1.9, 1.9, WALNUT)
    a, c = b((-4.6, -h * 0.55), (12.4, -h * 0.55))
    p.limb(a, c, 1.3, 1.3, WALNUT)
    for u in (3.0, 7.8):
        e = b((u, -h * 0.80))[0]
        p.eye(e[0] - 1, e[1] - 1, hot, shut=shut)
    rail = p.poly(q((-11, -2.6), (11.6, -2.6), (12, 2.4), (-11, 2.4)))
    p.form(rail, WALNUT, 0.04, radius=3)
    for s_ in (-1, 1):                                         # its arms, curled at the ends
        a, m, e = q((s_ * 9.6 - 1, -2), (s_ * 10.4, -10 + slump * 3), (s_ * 10.4 + 5, -10.6 + slump * 3))
        p.limb(a, m, 1.4, 1.3, WALNUT)
        p.limb(m, e, 1.5, 1.7, WALNUT)
    return b


FOLDS = ((0.14, 0.09, 0.30, 0.34), (0.36, 0.08, 0.05, 0.30), (0.60, 0.10, 0.25, 0.32), (0.84, 0.08, 0.40, 0.30))


def _face(p, m, q, w=1.0, hot=0.5, shut=False, c=(4.0, -30.0)):
    """Two eyes far back in a deep fold of the cloth."""
    u, v = c
    f = p.blob(q((u - 6.6 * w, v - 0.4), (u - 4 * w, v - 4.2 * w), (u + 1.4, v - 7.4 * w), (u + 5.6 * w, v - 3.8 * w), (u + 8.4 * w, v + 0.4), (u + 6.4 * w, v + 4.4 * w), (u + 4.4 * w, v + 9.4 * w),
                 (u + 2.0 * w, v + 4.8 * w), (u - 3 * w, v + 4.4 * w))) & R.erode(m)
    for d, c_ in (((-1, 0), 2), ((0, -1), 5), ((1, 0), 5), ((1, -1), 5)):
        p.put(R.shift(f, *d) & m & ~f, SHEET[c_])
    p.put(f, SOOT[2])
    for k in (-2.0, 3.4):
        e = q((u + k, v + 0.2))[0]
        p.eye(e[0] - 1, e[1] - 1, hot, shut=shut)


def swathe(pts, x=48.0, folds=FOLDS, legs=None, face=None, hot=0.5, shut=False, chair=None, inside=None, dust=0.0, f=0, deg=0.0, base=0.56, seams=(), hem=True, front=None, tag="swathe"):
    """pts: the outline of the sheet from its left hem over the top to its right hem, x from the middle, height as
    -y above the floor; legs: turned feet that look out under it; face: (x, y, size) of the fold the eyes are in;
    chair: the frame under it (arguments of `_chair`); inside: the outline of its dark underside."""
    p = E(96, 64)
    fl = 63.0
    q = local((x, fl), deg)
    if inside:
        m = p.blob(q(*inside))
        p.form(m, SOOT, 0.04)
    if chair:
        _chair(p, x, fl, **chair)
    for i, (u, up) in enumerate(legs or ()):
        a = (x + u, fl - up)
        rm = {**WALNUT, 5: WALNUT[4], 6: WALNUT[4]} if i % 2 == 0 else WALNUT
        p.limb((a[0], a[1] - 8), (a[0], a[1] - 2), 2.4, 1.5, rm)
        p.ball(a[0] + 0.4, a[1] - 1.8, 2.5, 2.0, rm)
    m = p.poly(K.spline(q(*pts), True, 6)) & p.box()
    p.drape(m, SHEET, folds, base=base, hem=hem)
    if hem:                                                    # a band of blue ticking along it, as on the other sheets
        low = m & ~R.shift(m, 0, -1) & (R.grid(96, 64)[1] > R.grid(96, 64)[1][m].max() - 14)
        band = (R.shift(low, 0, -1) | R.shift(low, 0, -2) | R.shift(low, 0, -3)) & m
        X = np.floor(R.grid(96, 64)[0] - x + 60)
        p.put(band & (X % 11 < 6) & (X % 2 < 1), TICK[4])
    for a, b in seams:                                         # where the cloth lies over an edge of what is under it
        l = np.zeros_like(m)
        P_ = K.spline(q(*a), False, 5)
        for c, d in zip(P_, P_[1:]):
            l |= p.line(c, d)
        p.put(l & R.erode(m), SHEET[b])
        p.put(R.shift(l, 0, -1) & ~l & R.erode(m), SHEET[min(6, b + 3)])
    if face:
        _face(p, m, q, face[2], hot, shut, face[:2])
    if front is not None:
        front(p)
    p.puffs(x, fl, dust, f, 10, 16)
    return p.done(True, tag)


def _hem(x0, x1, y=-1.0, n=5, d=1.6, s=0.0):
    """Points along a hem from right to left, in shallow scallops."""
    return [(x1 + (x0 - x1) * k / n, y - (d if k % 2 else 0) - s * K.sin(k * 1.9)) for k in range(n + 1)]


def swathe_frames():
    B = keyed(swathe)
    # an armchair under a dust sheet, like the others in the room. Once in a while it breathes
    def still(b, **k):
        return B([(-15.5 - b * 0.4, -10), (-13.6 - b, -26), (-12.6, -36 - b * 0.5), (-8, -39.6 - b), (-2, -39 - b), (1.4, -35), (2.4 + b * 0.5, -26.5), (6, -24 - b), (12, -23.4 - b), (15.2 + b, -20), (15 + b, -10),
                  *_hem(-16.5, 16.5, -1.6, 7, 1.4)],
                 folds=((0.10, 0.08, 0.35, 0.30), (0.30, 0.07, 0.10, 0.22), (0.56, 0.09, 0.46, 0.30), (0.80, 0.07, 0.50, 0.32)), legs=((-13, 0), (13, 0)),
                 seams=((((2, -27), (0, -24), (-1, -14)), 2), (((3, -24.5), (9, -21.4), (14, -20)), 3)), base=0.58, **k)
    hidden = [still(b) for b in (0, 0, 0, 0.4, 1.0, 1.6, 1.4, 1.0, 0.5, 0)]
    # one corner of it is lifted a finger's breadth, and laid down again
    peek = [still(0), still(0.3), still(0.9, face=(-2, -33, 0.36), hot=0), still(1.2, face=(-2, -33, 0.5), hot=0.2), still(1.2, face=(-2, -33, 0.5), hot=0.2), still(0.9, face=(-2, -33, 0.36), hot=0), still(0.2), still(0)]
    # the crest and wings of its back, its arms pushing the cloth out in front and behind
    tall = lambda u, h, w=1.0: [(-15 * w, -8), (-14 * w, -17), (-16.4 * w, -23), (-14.6 * w, -27.5), (-12.4 * w, -30), (-14.4 * w, -h + 7), (-14.0 * w, -h + 0.6), (-10 * w, -h - 1), (-6 * w, -h + 1),  # noqa: E731
                                (0, -h - 2.4), (6 * w + u, -h + 1), (9.6 * w + u, -h - 0.8), (13.4 * w + u, -h + 0.8), (13.8 * w + u, -h + 7), (12 * w, -29.6), (17.6 * w, -27), (19 * w, -22.4), (15 * w, -17), (15.4 * w, -8)]
    rise = [B([(-15, -10), (-13, -28), (-11, -40), (-5, -43), (1, -42), (5, -35), (8, -28), (13, -26), (15, -20), (15, -10), *_hem(-16, 16, -3, 7)], legs=((-12, 0), (12, 0)), face=(0, -34, 0.6), hot=0, shut=True, dust=0.2),
            B([*tall(1, 46), *_hem(-15, 15, -5, 7, 2)], legs=((-11, 0), (11, 0)), face=(2, -35, 0.9), hot=0.5, dust=0.5),
            B([*tall(2, 49), *_hem(-16, 16, -7, 7, 2.4)], legs=((-10, 0), (10, 0)), face=(3, -37, 1.1), hot=1.0, dust=0.9)]
    walk = []
    for f in range(8):
        a = 2 * math.pi * f / 8
        up = [max(0.0, K.sin(a + d)) * 5 for d in (0, math.pi)]
        st = [K.cos(a + d) * 4 for d in (0, math.pi)]
        t = K.sin(a)
        walk.append(B([*tall(1, 43 + abs(t) * 1.5), *_hem(-17 - 2 * K.cos(a - 1), 14 - 2 * K.cos(a - 1), -5, 7, 2.2, 0.6 * t)], deg=4 * t + 2, legs=((-9 + st[0], up[0]), (9 + st[1], up[1])), face=(4, -32.5, 0.95), f=f))
    # the sheet goes up over it like a sail filling, the bare frame stands under it
    windup = [B([*tall(-2, 40, 1.15), *_hem(-20, 20, -4, 7, 2.4)], legs=((-12, 0), (12, 0)), face=(2, -28, 1.0), hot=0.6),
              B([(-24, -24), (-22, -40), (-14, -51), (0, -55), (14, -51), (22, -40), (25, -24), (17, -28), (9, -24), (0, -29), (-9, -24), (-17, -28)], chair=dict(hot=0.6), inside=((-19, -26), (-14, -46), (0, -50), (14, -46), (19, -26), (0, -18)),
                folds=((0.10, 0.08, 0, 0.3), (0.32, 0.08, 0, 0.3), (0.56, 0.09, 0, 0.3), (0.80, 0.08, 0, 0.3))),
              B([(-37, -37), (-33, -47), (-20, -56), (0, -60.5), (20, -56), (33, -47), (38, -37), (29, -42), (21, -39), (11, -44), (0, -42), (-11, -44), (-21, -39), (-29, -42)], chair=dict(hot=1.0, legs=((-11, 0), (11, 0))),
                inside=((-31, -40), (-20, -52), (0, -56), (20, -52), (31, -40), (16, -32), (-16, -32)), folds=((0.08, 0.06, 0, 0.3), (0.24, 0.07, 0, 0.3), (0.42, 0.07, 0, 0.3), (0.62, 0.07, 0, 0.3), (0.82, 0.07, 0, 0.3)))]
    wide = ((0.06, 0.05, 0, 0.30), (0.20, 0.06, 0, 0.32), (0.36, 0.06, 0, 0.30), (0.54, 0.06, 0, 0.32), (0.70, 0.06, 0, 0.30), (0.88, 0.05, 0, 0.30))
    slumped = dict(slump=0.85, hot=0.3, back=0.82, legs=((-10, 0), (10, 0)))
    ring = lambda w, h, s=0.0: [(-w, -2.4), (-w * 0.8, -h * 0.72 + s), (-w * 0.45, -h + s), (0, -h * 0.76), (w * 0.45, -h - s), (w * 0.8, -h * 0.7 - s), (w, -2.4), *_hem(-w, w, 0.0, 9, 1.0)]  # noqa: E731
    billow = [B([(-41, -18), (-36, -34), (-20, -45), (0, -48), (20, -45), (36, -34), (42, -18), (31, -20), (20, -14), (9, -19), (-3, -14), (-14, -19), (-26, -14)], chair=dict(hot=1.0, slump=0.3), folds=wide),
              B([(-44, -4), (-38, -17), (-22, -26), (-12, -34), (0, -36), (12, -33), (22, -25), (38, -16), (45, -4), *_hem(-45, 45, 0, 9, 1.6)], folds=wide, dust=0.0, f=1),
              B([(-44, -3), (-36, -11), (-18, -15), (-10, -24), (0, -27), (10, -23), (18, -15), (36, -10), (45, -3), *_hem(-45, 45, 0, 9, 1.6)], folds=wide, f=2)]
    def sunk(w, lift=0.0, how=None, f=0, dust=0.0):
        return B(ring(w, 9.5, lift), folds=wide, hem=False, dust=dust, front=lambda p: _slump(p, 48, 63.0, how or slumped, f, ring(w, 6)))
    flat = [sunk(34 + 0.5 * (1 - K.wave(f, 8, 0.25)), 0.6 * K.wave(f, 8), f=(0, 1, 1, 2, 2, 1, 1, 0)[f]) for f in range(8)]
    flat_hit = [sunk(36, 2.0, {**slumped, "deg": -9, "shut": True}), sunk(35, 1.0, {**slumped, "deg": -4, "shut": True})]
    up_ = lambda w, h, sl, **k: B(ring(w, h), folds=wide, hem=False, front=lambda p: _slump(p, 48, 63.0, {**slumped, "slump": sl, "hot": 0.6}, 0, ring(w * 0.9, h * 0.66)), **k)  # noqa: E731
    lift = [up_(31, 13, 0.55), up_(25, 21, 0.2, dust=0.3), B([*tall(0, 41, 1.06), *_hem(-18, 18, -4, 7, 2.4)], legs=((-11, 0), (11, 0)), face=(2, -31, 0.9), hot=0.6, dust=0.6)]
    hurt = [B([*tall(-6, 42, 1.0), *_hem(-13, 19, -6, 7, 2.6)], deg=-11, legs=((-8, 0), (12, 5)), face=(0, -31, 0.8), hot=0, shut=True),
            B([*tall(-3, 43, 1.0), *_hem(-15, 16, -5, 7, 2.4)], deg=-5, legs=((-9, 0), (11, 2)), face=(1, -32, 0.9), hot=0, shut=True)]
    # there is nobody under it any more: the sheet stands a moment by itself, and goes down fold by fold over a few sticks
    stands = lambda h, w=1.0, **k: B([*tall(0, h, w), *_hem(-15 * w, 15 * w, -2, 7, 2)], legs=None, **k)  # noqa: E731
    death = [B([*tall(-6, 44, 1.05), *_hem(-13, 20, -8, 7, 3)], deg=-14, legs=((-7, 0), (13, 7)), face=(0, -32, 1.1), hot=1.0), B([*tall(-2, 44), *_hem(-15, 16, -4, 7, 2.4)], deg=-4, legs=((-9, 0), (11, 0)), face=(2, -33, 1.0), hot=0.2), stands(45, face=(3, -34, 0.9), hot=0, shut=True), stands(44.4, 1.03, face=(3, -33.6, 0.5), hot=0, shut=True)]
    for k, (w, h) in enumerate(((19, 38), (23, 29), (27, 20), (31, 14), (33, 10.6), (33.6, 9.6), (33.6, 9.6))):
        def bones(p, k=k):
            drop = (16, 9, 4, 1, 0, 0, 0)[k]
            for i, (u, v, d, l) in enumerate(((-20, 3, -20, 13), (22, 3, 30, 12), (28, 2, 8, 9), (-28, 2, 60, 8))):
                a, b = local((48 + u * (0.5 + 0.5 * min(1.0, k / 4)), 63 - v - drop * (0.6 + i * 0.3)), d * (1 + drop * 0.12))((-l / 2, 0), (l / 2, 0))
                p.limb(a, b, 1.9, 1.4, WALNUT)
            if k in (3, 4):
                p.mote(50 + k, 63 - h - 1 - (k - 2) * 7)
        death.append(B([(-w, -3), (-w * 0.66, -h * 0.62), (-w * 0.3, -h), (w * 0.12, -h * 0.86), (w * 0.4, -h * 0.94), (w * 0.72, -h * 0.5), (w, -3), *_hem(-w, w, 0, 7, 1.2)], folds=wide, front=bones, dust=(0.2, 0.4, 0.7, 0.9, 0, 0, 0)[k], f=k))
    settle = [B([*tall(2, 39, 1.06), *_hem(-19, 19, -3, 7, 2)], legs=((-11, 0), (11, 0)), face=(4, -29, 0.9), dust=0.4), B([*tall(0, 45), *_hem(-15, 15, -6, 7, 2.2)], legs=((-10, 0), (10, 0)), face=(3, -34, 1.0)), B([*tall(1, 43), *_hem(-16, 15, -5, 7, 2.2)], legs=((-10, 0), (10, 0)), face=(4, -32.5, 0.95))]
    stand = walk[0]
    bare = ("hidden", "hidden_look", "flat", "flat_hit", "rise", "settle", "walk")
    turn = [mirrored(B([*tall(0, 43, 0.86), *_hem(-13, 13, -5, 7, 2.2)], legs=((-7, 0), (7, 2)), face=(3, -32.5, 0.8)), 48), mirrored(B([*tall(-1, 44, 0.74), *_hem(-11, 11, -6, 7, 2.2)], legs=((-5, 1), (5, 0)), face=(-3, -33, 0.9)), 48),
            B([*tall(-1, 44, 0.74), *_hem(-11, 11, -6, 7, 2.2)], legs=((-5, 0), (5, 1)), face=(-1, -33, 0.9)), B([*tall(0, 43, 0.88), *_hem(-13, 13, -5, 7, 2.2)], legs=((-8, 0), (8, 0)), face=(3, -32.5, 0.9))]
    r = enliven(B, [("idle", [stand]), ("hidden", hidden), ("hidden_look", peek), ("rise", [*rise[:2], between(B, rise[0], rise[1], 1.3), rise[2], stand]), ("walk", walk), ("windup", windup), ("billow", billow), ("flat", flat), ("flat_hit", flat_hit), ("settle", settle), ("hurt", hurt), ("death", death)],
                48, {}, (), whole=("idle", *bare, "billow"), past=1.0, rise=None)
    r = [(n, f) for n, f in r if n not in ("idle", "idle_look", "turn")]
    return [*r, ("lift", lift), ("turn", turn)]


def _slump(p, x, fl, how, f, near):
    """The bare frame sunk down in the middle of its sheet, one edge of the cloth still over its lap."""
    _chair(p, x, fl - 2, **{**how, "slump": how["slump"] + 0.05 * BEAT[f], "shut": f == 2})
    m = p.poly(K.spline(local((x, fl), 0)(*near), True, 6)) & p.box()
    p.drape(m, SHEET, ((0.08, 0.06, 0, 0.3), (0.27, 0.06, 0, 0.3), (0.45, 0.07, 0, 0.3), (0.66, 0.06, 0, 0.3), (0.86, 0.05, 0, 0.3)), base=0.62)


ENEMIES = {"dustkin": rows(dustkin_frames), "douser": rows(douser_frames), "swathe": rows(swathe_frames)}
ENEMY_GLOW = {k: glow_overlay for k in ENEMIES}
