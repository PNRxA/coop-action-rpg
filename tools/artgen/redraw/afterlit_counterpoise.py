"""The Counterpoise, Afterlit (docs/REMATCHES.md): the balance of redraw/dusk_foes_counterpoise.py when it still weighed what it was
built for, the day against the night. Gilt beam and pans, a sun in one and a moon in the other, a graduated arch of seven stars over
its eye, and a line that holds in every phase.

Cell 300x160, feet at (96, 159); facing right. The old rows are the old rig, dressed; the new moves use the room to the right.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from palette import hx
from redraw import dusk_foes_counterpoise as M
from redraw.afterlit_kit import instead
from redraw.dusk_foes_kit import CORD, INK, NIGHT, PEWTER, RIM, RIM_D, S_C, S_D, S_M, S_W, glow_overlay, local, pol, ramp

W, H, FL, CX = 300, 160, 159.0, 96.0
GILT = ramp("2a1530", "5a3238", "93622c", "cf9a3c", "f0c968", "fdedb0")
MARBLE = ramp("231d3e", "454068", "716e98", "a5a4c0", "d2d0dc", "f4f0ec")
PAN, EYE = M._pan, M._eye
STARS = [2]                     # how many of the arch's seven burn


def sun(p, c, r, f, hot=True):
    for k in range(8):
        a = k * 45 + (11 if f % 2 else 0)
        q = pol(c, a, r + 1)
        t = p.taper(q, pol(c, a, r + (4.4 if k % 2 else 3)), 1.5, 0.4)
        p.under(R.dilate(t), INK)
        p.put(t, S_M)
    m = p.ell(c[0], c[1], r, r)
    p.ring(m)
    p.put(m, S_M)
    p.put(p.ell(c[0] + 0.5, c[1] - 0.6, r * 0.78, r * 0.78), S_C)
    p.put(p.ell(c[0] + 0.9, c[1] - 1.2, r * 0.46, r * 0.46), S_W)


def moon(p, c, r, f):
    m = p.ell(c[0], c[1], r, r)
    p.ring(m)
    p.put(m, NIGHT[2])
    lit = m & ~p.ell(c[0] + r * 0.62, c[1] - r * 0.28, r * 0.86, r * 0.86)
    p.put(lit, RIM_D)
    p.put(lit & R.shift(m, 1, 0) & ~p.ell(c[0] + r * 0.46, c[1] - r * 0.2, r * 0.9, r * 0.9), RIM)
    p.put(p.px(c[0] + r * 0.4, c[1] - r * 0.3) | p.px(c[0] + r * 0.1, c[1] + r * 0.45), RIM)


def pan(p, hook, c, turn=None, frayed=False, glow=1.0, burn=False, n=6, f=0, flat=1.0, yoke=21.0):
    """A pan with one thing in it: the sun ahead, the moon behind (dark ones when it sleeps)."""
    ring = PAN(p, hook, c, turn, False, 0.0, False, 0, f, flat, yoke)
    if turn is None:
        dx, dy = hook[0] - c[0], hook[1] - c[1]
        turn = max(-75.0, min(75.0, math.degrees(math.atan2(dx, -dy)))) if math.hypot(dx, dy) > 4 else 0.0
    U, V = p.xf(c[0], c[1], turn)
    front = V > -3.0 * np.sqrt(np.clip(1 - (U / 18.5) ** 2, 0, 1)) + 0.4
    o = local(c, turn)((0, -4.5))[0]
    over = M.D(p.w, p.h)
    (sun if hook[0] >= CX else moon)(over, o, 8.6, f)
    if glow <= 0.5:
        over.dull()
    m = (over.rgba[..., 3] > 0) & front
    p.rgba[m] = over.rgba[m]
    return ring


def arch(p, o, deg, f, lit):
    """A graduated half ring over the pivot, seven stars on it; behind everything."""
    X, Y = R.grid(p.w, p.h)
    r = np.hypot(X - o[0], Y - o[1])
    an = np.degrees(np.arctan2(X - o[0], o[1] - Y)) - deg
    top = M.D(p.w, p.h)
    for k in range(7):
        a = (k - 3) * 23
        c = pol(o, 90 - a - deg, 32)
        on = lit >= 7 or k in (3, 2, 4, 1, 5, 0, 6)[:lit]
        rr = 5.0 if k == 3 else 4.0
        st = top.poly([pol(c, 45 * j, rr if j % 2 == 0 else rr * 0.36) for j in range(8)])
        top.under(R.dilate(st), INK)
        top.put(st, (S_C if on else GILT[3]))
        if on:
            top.put(top.ell(c[0], c[1], 1.2, 1.2), S_W)
    band = (np.abs(r - 26) < 2.0) & (np.abs(an) < 82)
    top.put(R.dilate(band) & ~(top.rgba[..., 3] > 0), INK)
    top.put(band, GILT[4])
    top.put(band & (r > 27), GILT[6])
    top.put(band & (r < 24.9), GILT[2])
    for a in range(-80, 81, 10):                                 # the scale on it
        top.put(band & (np.abs(an - a) * r * math.pi / 180 < 0.55), GILT[2])
    for s in (-1, 1):                                            # two struts down to the housing
        st = top.cap(pol(o, 90 - s * 58 - deg, 12), pol(o, 90 - s * 58 - deg, 25), 0.8)
        top.under(R.dilate(st), INK)
        top.put(st, GILT[3])
    free = (p.rgba[..., 3] == 0) & (top.rgba[..., 3] > 0) & p.rect(1, 1, p.w - 2, p.h - 1)
    p.rgba[free] = top.rgba[free]


def eye(p, o, deg, phase, open_, hot, look, f):
    EYE(p, o, deg, phase, open_, hot, look, f)
    arch(p, o, deg, f, STARS[0] if open_ > 0.2 else 0)
    # an inlaid star on the drum under the scale's plate, and gilt bands on two of its joints
    for h in (M_BANDS if o[1] < 75 else ()):
        q = local((CX_OF["x"], FL - CX_OF["up"]), CX_OF["lean"])
        a, b = q((-22, -h), (22, -h))
        m = p.cap(a, b, 1.3) & np.isin(p.rgba[..., 0], [MARBLE[k][0] for k in range(1, 7)])
        p.put(m, GILT[4])
        p.put(m & ~R.shift(m, 0, 1), GILT[6])


M_BANDS = (13.8, 44.0)
CX_OF = {}
RIG = M.counterpoise


def balance(phase=1, pose="idle", f=0, lit=None, after=None, **kw):
    """`dusk_foes_counterpoise.counterpoise`, whole and dressed. lit: stars of the arch (from the phase)."""
    STARS[0] = lit if lit is not None else {1: 2, 2: 5, 3: 7}[phase]
    CX_OF.update(x=CX + kw.get("x", 0), up=kw.get("up", 0), lean=kw.get("lean", 0))
    if pose in ("death", "still"):
        return RIG(phase, pose, f, **kw)
    if phase == 3 and pose != "whirl":
        kw.pop("rub", None)
    if pose == "whirl":                                          # it turns about its line
        kw.update(line="taut", up=0)
    p = RIG(1, pose, f, **kw)
    if after:
        after(p)
        p.done(True, f"{pose}.{f}")
    return p


def swapped():
    return instead(M, counterpoise=balance, _pan=pan, _eye=eye, PEWTER=GILT, STONE=MARBLE, W=W)


def dressed(fn):
    def run():
        with swapped():
            return fn()
    return run


B = lambda pose, f, lit=4, **k: balance(1, pose, f, lit=lit, **k)  # noqa: E731


# --- lend: the day goes out along the floor on its chain, and comes back -----------------------------------
def skid(p, u, way, n, k=0):
    """Streaks and sparks where the pan runs. u: the pan; way: +1 out, -1 back; n: how long the track."""
    x = CX + u
    for y, a, w, c in ((FL - 3, 16, 2.2, S_M), (FL - 9, 18, 1.5, S_C), (FL - 15, 17, 1.0, S_M)):
        m = p.taper((x - way * a, y), (x - way * (a + n), y), w, 0.3)
        p.under(m & p.rect(2, 2, W - 3, H - 2), c)
    for i in range(6):
        h = R.hash01(i, k, 17)
        sx, sy = x - way * (8 + 9 * i + 5 * h), FL - 2 - (4 + 13 * h) * (0.4 + 0.12 * i)
        if 4 < sx < W - 5:
            m = p.taper((sx, sy), (sx - way * (3 + 3 * h), sy - 2), 1.3, 0.4)
            p.under(R.dilate(m), INK)
            p.put(m, S_C if i % 2 else S_W)


@dressed
def lend_windup():
    """Its day set down on the floor and drawn in under the beam; the pillar leans away from it, the chain creaks."""
    return [B("lend", 0, lean=-2, tilt=4, right=(58, 12), turns=(None, 0), open_=0.7, hot=0.3, look=(3, 3)),
            B("lend", 1, lean=-8, eye_h=95, arms=(-8, -14), right=(40, 12), turns=(None, -8), open_=0.85, hot=0.6, look=(4, 3), drift=-5),
            B("lend", 2, x=-3, lean=-15, eye_h=91, arms=(-16, -26), left=(-66, 30), right=(34, 15), turns=(None, -20), open_=1.0, hot=1.0, look=(4, 3), drift=-10, lift=(0, 5), dust=0.3)]


@dressed
def lend():
    out = lambda u, way, n, k: (lambda p: skid(p, u, way, n, k))  # noqa: E731
    return [B("lend", 0, x=2, lean=3, eye_h=92, arms=(6, 4), right=(84, 12), turns=(None, 8), open_=1.0, hot=1.0, look=(4, 3), drift=-10, dust=0.3, after=out(84, 1, 34, 0)),
            B("lend", 1, x=5, lean=11, eye_h=89, arms=(14, 16), right=(132, 12), turns=(None, 4), open_=1.0, hot=1.0, look=(4, 3), drift=-18, lift=(6, 0), dust=0.6, after=out(132, 1, 60, 1)),
            B("lend", 2, x=6, lean=15, eye_h=87, arms=(18, 22), right=(172, 12), turns=(None, -4), open_=0.95, hot=1.0, look=(4, 3), drift=-22, lift=(9, 0), dust=0.9, after=out(172, 1, 46, 2)),
            B("lend", 3, x=5, lean=12, eye_h=89, arms=(15, 19), right=(176, 11), turns=(None, 6), open_=0.8, hot=0.6, look=(4, 3), drift=-8, lift=(6, 0)),
            B("lend", 4, x=2, lean=-4, eye_h=91, arms=(-6, 4), right=(164, 13), turns=(None, -10), open_=1.0, hot=1.0, look=(4, 3), drift=8, after=out(164, -1, 10, 4)),
            B("lend", 5, x=-1, lean=-10, eye_h=92, arms=(-12, -8), right=(118, 13), turns=(None, -12), open_=1.0, hot=1.0, look=(4, 3), drift=14, lift=(0, 5), after=out(118, -1, 50, 5)),
            B("lend", 6, x=-3, lean=-12, eye_h=92, arms=(-14, -16), right=(62, 16), turns=(None, -22), open_=0.6, look=(3, 2), drift=14, lift=(0, 6), dust=0.5, after=out(62, -1, 42, 6)),
            B("lend", 7, lean=-3, eye_h=97, tilt=-4, right=(58, 34), turns=(None, 8), open_=0.6, look=(2, 1), drift=4)]


# --- settle: hauled up by its line, and let go -----------------------------------------------------------------
def gusts(p, way, n, k=0):
    """Lines of its way up or down."""
    for i, u in enumerate((-30, -19, 20, 31, -44, 45)):
        y = FL - 20 - 9 * (i % 3) - (4 * k if i % 2 else 0)
        a, b = (y, y + n) if way < 0 else (y - 60, y - 60 - n)
        m = p.taper((CX + u, a), (CX + u, min(b, FL - 1)), 1.4, 0.3) & p.rect(2, 3, W - 3, H - 2)
        p.under(m, S_M if i < 4 else S_D)


def thud(p, big=1.0):
    for s in (-1, 1):
        for i in range(5):
            r = (5.5 - 0.6 * i) * big
            x = CX + s * (34 + i * 9 * big)
            m = p.ell(x, FL - r * 0.5 - (2 + i) * big * R.hash01(i, 9), r, r * 0.8) & p.rect(2, 2, W - 3, H - 1)
            p.under(m, MARBLE[5 if i % 2 else 4])
            p.under(R.dilate(m) & p.rect(2, 2, W - 3, H - 1), INK)
        if big > 0.8:
            m = p.taper((CX + s * 40, FL - 10), (CX + s * 78, FL - 44), 3.6, 0.4)
            p.under(m, S_C)
            m = p.taper((CX + s * 28, FL - 6), (CX + s * 94, FL - 24), 4.5, 0.4)
            p.under(m, S_C)
            m = p.taper((CX + s * 28, FL - 2), (CX + s * 104, FL - 3), 4.0, 0.4)
            p.under(m, S_M)


@dressed
def settle_windup():
    """It sits down into its plinth, both pans on the floor, and looks up its line."""
    return [B("settle", 0, eye_h=92, arms=(-8, 8), left=(-60, 26), right=(60, 26), open_=0.7, hot=0.3, look=(0, -2)),
            B("settle", 1, eye_h=80, arms=(-20, 20), left=(-56, 12), right=(56, 12), turns=(5, -5), open_=0.85, hot=0.6, look=(0, -4), dust=0.5),
            B("settle", 2, eye_h=71, arms=(-32, 32), left=(-50, 11), right=(50, 11), turns=(10, -10), open_=1.0, hot=1.0, look=(0, -4), spread=3, dust=0.2)]


@dressed
def settle():
    gu, gd = (lambda p: gusts(p, -1, 18)), (lambda p: gusts(p, 1, 22))
    return [B("settle", 0, eye_h=106, arms=(-30, 30), left=(-42, 36), right=(42, 36), turns=(14, -14), open_=1.0, hot=1.0, look=(0, -3), after=gu),
            B("settle", 1, eye_h=103, arms=(-14, 14), left=(-60, 40), right=(60, 40), lift=(2, 2), spread=1, open_=1.0, hot=1.0, look=(0, 2)),
            B("settle", 2, eye_h=99, lean=2, arms=(8, -6), left=(-66, 52), right=(66, 50), open_=1.0, hot=1.0, look=(1, 5)),
            B("settle", 3, eye_h=103, arms=(34, -34), left=(-52, 112), right=(52, 112), turns=(8, -8), open_=1.0, hot=1.0, look=(0, 5), after=gd),
            B("settle", 4, eye_h=70, arms=(-38, 38), left=(-62, 12), right=(62, 12), turns=(-8, 8), spread=5, open_=0.9, hot=1.0, look=(0, 4), after=lambda p: thud(p)),
            B("settle", 5, eye_h=101, arms=(16, -16), left=(-66, 58), right=(66, 58), turns=(8, -8), lift=(4, 4), open_=0.5, look=(0, 2), after=lambda p: thud(p, 0.7)),
            B("settle", 6, eye_h=90, lean=-2, arms=(-9, 7), left=(-64, 34), right=(64, 38), spread=1, open_=0.35, look=(1, 3), dust=0.8),
            B("settle", 7, eye_h=97, lean=1, arms=(3, -2), open_=0.5, look=(2, 1))]


# --- the sheet ----------------------------------------------------------------------------------------------
@dressed
def old():
    one, two, three = M._phase(1), M._phase(2), M._phase(3)
    out = dict(one)
    for n in one:
        for ph, src in ((2, two), (3, three)):
            out[f"{n}_{ph}"] = src[n] if n in ("idle", "hurt") else one[n]
    for n in ("gather", "cast"):
        out[n + "_2"] = out[n + "_3"] = two[n]
    for n in ("whirl_windup", "whirl"):
        out[n + "_3"] = three[n]
    out.update({n: fr for n, fr in M.counterpoise_frames() if n in ("rest", "roar", "death")})
    return out


def sheet():
    out = old()
    out.update(lend_windup=lend_windup(), lend=lend(), settle_windup=settle_windup(), settle=settle())
    return {n: [getattr(p, "rgba", p) for p in fr] for n, fr in out.items()}


ENEMIES = {"counterpoise_afterlit": sheet}
ENEMY_GLOW = {"counterpoise_afterlit": glow_overlay}
