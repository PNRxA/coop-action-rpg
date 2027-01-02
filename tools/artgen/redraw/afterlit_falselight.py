"""The Falselight, Afterlit (docs/REMATCHES.md): the hermit of redraw/tide_foes.py under a lighthouse that still told the
truth. Its light is warm, its bands are navy and freshly painted, a brass foghorn stands on the gallery, a vane on
the dome, and signal flags run from there to its brow. The tower holds in every phase.

Cell 264x176, feet at (112, 175); facing right. The old rows are drawn in their own cell and laid into this one at
(16, 16); the new moves use all of it.
"""
from __future__ import annotations

import math

import numpy as np

import artkit as K
import raster as R
from palette import hx
from redraw import tide_foes as M
from redraw.afterlit_kit import instead

W, H, OX, OY = 264, 176, 16, 16
NAVY = M.ramp("10122c", "1c2450", "2c3c78", "42609c", "6a92bc", "a8cada")
BRASS = M.ramp("33182a", "5c3430", "8a5a2a", "c98f3a", "eec060", "fdeaa0")
L_D, L_M, L_C, L_W = hx("a8622a"), hx("f0a23c"), hx("fcd568"), hx("fff6cc")
LIGHT = (L_M, L_C, L_W)
FLAGS = (M.ramp("3a1028", "6e1c34", "a83440", "d45a4c", "ee9468", "fccca0"), BRASS, NAVY, M.SHELL_R)
FALSE, TOWER = M.falselight, M._tower


class Q(M.Q):
    keep = (*LIGHT, M.FOAM, M.SHELL_R[6], M.BRASS_R[6])


STOOD = {}


def tower(p, o, lean, phase, lit, f, lift=0.0, flare=0.0, hot=False, glowing=0.0):
    """Whole in every phase. One that lies over the body is drawn when that is done."""
    STOOD.update(o=o, lean=lean, lift=lift, lit=lit)
    if lean > 48:
        STOOD["later"] = (lit, f, lift, flare, glowing)
        a = math.radians(lean)
        return o[0] + 70 * K.sin(a), o[1] - 70 * K.cos(a)
    return TOWER(p, o, lean, 1, lit, f, lift, flare, hot, glowing)


def place(o, lean):
    a = math.radians(lean)
    c, s = K.cos(a), K.sin(a)
    return lambda u, v: (o[0] + u * c + v * s, o[1] + u * s - v * c)


def horn(p, at, deg, z=1.0, blow=0.0):
    """The foghorn: a bent tube that opens into a bell. deg: where it points (0 forwards, + down); z its size."""
    q = lambda pts: K.xform(pts, at, deg, z, z)
    tube = p.blob(q([(-7, -2.2), (0, -2.6), (9, -3.2), (16, -6), (20, -9.5), (20.5, 9.5), (16, 6), (9, 3.2), (0, 2.6), (-7, 2.2)]))
    p.form(tube, BRASS, 0.06, radius=5 * z)
    for x, h in ((1, 3.2), (10, 4.2)):
        m = p.poly(q([(x - 1.1, -h), (x + 1.1, -h), (x + 1.1, h), (x - 1.1, h)]))
        p.tone(m, BRASS, 0.85)
    (x, y), = q([(20.6, 0)])
    lip = p.ell(x, y, 2.6 * z, 10 * z, math.radians(deg))
    p.ring(lip)
    p.put(lip, BRASS[6])
    p.put(p.ell(x + 0.4, y, 1.5 * z, 8.2 * z, math.radians(deg)), M.OUT if blow <= 0 else L_M)
    if blow > 0:
        p.put(p.ell(x + 0.4, y, 1.1 * z, 5.6 * z * blow, math.radians(deg)), L_W)
    post = p.poly([(at[0] - 1.5, at[1] + 1), (at[0] + 1.5, at[1] + 1), (at[0] + 2.5, at[1] + 7 * z), (at[0] - 2.5, at[1] + 7 * z)])
    p.under(R.dilate(post), M.OUT)
    p.put(post & (p.rgba[..., 3] > 0) & ~tube, BRASS[3])
    return x, y


def rings(p, x, y, deg, k, n=3):
    """The blast: bows of light before the mouth. k: how far they have gone (0..)."""
    for i in range(n):
        r = 12 + 11 * i + 12 * k
        a, b = math.radians(deg - 42), math.radians(deg + 42)
        ln = [(x - 6 + r * K.cos(a + (b - a) * j / 8), y + r * K.sin(a + (b - a) * j / 8)) for j in range(9)]
        w = 1.9 - 0.45 * i - 0.3 * k
        if w <= 0.3:
            continue
        m = np.zeros((p.h, p.w), bool)
        for u, v in zip(ln, ln[1:]):
            m |= p.cap(u, v, w)
        p.under(R.dilate(m), M.OUT)
        p.put(m, (L_W, L_C, L_M)[min(i + k, 2)])


def dressing(p, f, slack=0.0, horn_=(1.0, 6, 0.0), sway=0.0):
    """Vane, flags, horn: what stands on the tower goes with it."""
    at = place(STOOD["o"], STOOD["lean"])
    lift = STOOD["lift"] * 7
    top = at(0, 94 + lift)
    if STOOD["lean"] > -60:
        vane = at(0, 100 + lift)
        p.under(R.dilate(p.line(top, vane)), M.OUT)
        p.put(p.line(top, vane), BRASS[5])
        d = STOOD["lean"] + 8 * K.sin(f * 1.57)
        m = p.poly(K.xform([(-8, -2.4), (-4, 0), (4, -0.9), (4, -3), (10, 0), (4, 3), (4, 0.9), (-4, 0), (-8, 2.4)], vane, d))
        p.under(R.dilate(m), M.OUT)
        p.put(m, BRASS[6])
    b = STOOD["bow"]
    stern = STOOD["stern"]
    for end, n, k0 in ((b, 9, 0), (stern, 6, 2)):
        sag = (12 if end is b else 7) + slack
        P = []
        for i in range(n * 2 + 1):
            t = i / (n * 2)
            P.append((top[0] + (end[0] - top[0]) * t, top[1] + (end[1] - top[1]) * t + sag * 4 * t * (1 - t)))
        for i in range(n * 2):
            ln = p.line(P[i], P[i + 1])
            p.under(ln, M.SHELL_R[3])
        for i in range(1, n):
            x, y = P[2 * i]
            w = sway + 1.8 * K.sin(f * 1.57 + i * 1.3)
            ramp = FLAGS[(i + k0) % 4]
            m = p.poly([(x - 3.4, y), (x + 3.4, y + 0.6), (x + 0.6 + w, y + 8.4)])
            p.under(R.dilate(m), M.OUT)
            free = m
            p.put(free, ramp[4])
            p.put(free & p.poly([(x, y), (x + 3.6, y + 0.6), (x + 0.6 + w, y + 8.4)]), ramp[3])
            p.put(p.line((x - 3, y), (x + 3, y)), ramp[6])
    z, deg, blow = horn_
    return horn(p, at(8, 66), STOOD["lean"] * 0.35 + deg, z, blow)


def hermit(phase=1, pose="idle", f=0, lit=None, lean=None, horn_=(1.0, 6, 0.0), slack=0.0, sway=0.0, over=None, **kw):
    """`tide_foes.falselight`, dressed."""
    bare = pose == "death" and f >= 2 or pose == "still"
    if bare:
        return FALSE(phase, pose, f, lit=lit, lean=lean, **kw)
    if phase == 3:                                      # (poses written for a broken tower: this one stands)
        lean = -7 + (((-46 if lean is None else lean) + 46) * 0.9)
    elif phase == 2:
        lean = None if lean is None else lean + 6
    lit = {1: 0.5, 2: 0.8, 3: 1.0}[phase] if lit is None else lit
    for k in ("lamp", "held_flare", "column", "no_lamp", "chunks"):
        kw.pop(k, None)
    STOOD.clear()
    dx, crouch = kw.get("dx", 0), kw.get("crouch", 0) + 28 * kw.get("rest", 0)
    a = math.radians(-kw.get("rear", 0))
    bx, by = 98.0 + dx + M.OX, 112.0 + crouch + M.OY
    at = lambda u, v: (bx + u * K.cos(a) - v * K.sin(a), by + u * K.sin(a) + v * K.cos(a))
    STOOD.update(bow=at(40, -9), stern=at(-38, -5))
    p = FALSE(1, pose, f, lit=lit, lean=lean, **kw)
    later = STOOD.pop("later", None)
    if later:
        lit_, f_, lift, flare, glowing = later
        TOWER(p, STOOD["o"], STOOD["lean"], 1, lit_, f_, lift, flare, False, glowing)
    mouth = dressing(p, f, slack, horn_, sway)
    if over:
        over(p, mouth)
    return p.done(True, f"{pose}.{f}")


def swapped(**more):
    return instead(M, falselight=hermit, _tower=tower, Q=Q, WINE_R=NAVY, L_D=L_D, L_M=L_M, L_C=L_C, L_W=L_W, LIGHT=LIGHT,
                   GLOW_R=M.ramp(hx("7a4420"), L_D, L_M, L_C, L_W), **more)


def laid(p):
    """A frame in the old cell, into the new one."""
    out = np.zeros((H, W, 4), np.uint8)
    a = p.rgba if hasattr(p, "rgba") else p
    out[OY:OY + 160, OX:OX + 192] = a
    return out


def big():
    return swapped(FW=W, FH=H, FG=M.FG + OY, OX=OX, OY=OY)


# --- new moves -----------------------------------------------------------------------------------------
def swipe(p, o, r0, r1, a0, a1, tones):
    """The tower's way through the air (degrees from upright, clockwise)."""
    n = 16
    for k, c in enumerate(tones):
        q = lambda a, r: (o[0] + r * K.sin(math.radians(a)), o[1] - r * K.cos(math.radians(a)))
        t = 1 - 0.3 * k
        pts = [q(a1 + (a0 - a1) * t * i / n, r1 - 3 * k) for i in range(n + 1)]
        back = [q(a1 + (a0 - a1) * t * i / n, r1 - 3 * k - (r1 - r0) * (1 - i / n) * t) for i in range(n + 1)]
        p.under(p.poly(pts + back[::-1]), c)


def crash(p, x, k):
    """Where the lamp meets the floor."""
    y = M.FG + 0.8
    if k == 0:
        for d, n, w in ((-90, 40, 6), (-58, 42, 5), (-122, 40, 5), (-30, 40, 5), (-150, 34, 5), (-8, 42, 4)):
            p.under(p.poly(K.xform([(2, -w), (n, 0), (2, w)], (x, y - 8), d)), L_C)
            p.under(p.poly(K.xform([(2, -w - 2), (n + 4, 0), (2, w + 2)], (x, y - 8), d)), L_M)
        p.put(p.ell(x, y - 10, 13, 11), L_W)
    for i in range(7):
        q = R.hash01(i, k, 31)
        xx = x - 40 + i * 14 + 6 * q + (i - 3) * 3 * k
        yy = y - (14 + 30 * R.hash01(i, 5)) * (0.5 + 0.35 * k) * (1 if k < 3 else 0.2)
        if k < 3 and 6 < xx < p.w - 6:
            M._brick(p, xx, yy, 2.4 + 2 * q, i)
        r = (3.2 + 3 * q) * (1 + 0.3 * k) * (1 if k < 3 else 0.5)
        m = p.ell(xx, y - r * 0.5, r, r * 0.75)
        p.under(R.dilate(m), M.OUT)
        p.put(m & p.rect(0, 0, p.w, y), M.SHELL_R[4 if i % 2 else 3])


def landfall_windup():
    """Forelegs push, the whole tower goes back over its tail; held there, flags streaming, the lamp blazing."""
    with big():
        return [hermit(1, "landfall", 0, lean=-15, rear=4, crouch=3, claw=(40, 14, 0, 0.2), far=(42, 4, 10, 0.2), eye="open", lit=0.6),
                hermit(1, "landfall", 1, lean=-33, rear=15, crouch=6, claw=(42, 12, -14, 0.1), far=(44, 2, 0, 0.1), eye="angry", lit=0.8, sway=4, slack=4, legs="bunch"),
                hermit(1, "landfall", 2, lean=-52, rear=25, crouch=9, claw=(42, 14, -24, 0.0), far=(44, 6, -14, 0.0), eye="angry", lit=1.0, flare=0.45, sway=6, slack=8,
                       legs="bunch", dx=-4)]


def landfall():
    with big():
        down = dict(claw=(40, 15, -12, 0.0), far=(38, 9, 0, 0.0), legs="buckle", eye="angry")
        o = (98 - 14 + OX + 4, 112 + 8 + OY)
        out = [hermit(1, "landfall", 0, lean=34, rear=2, crouch=4, dx=4, claw=(46, 8, 0, 0.3), far=(46, 0, 10, 0.3), eye="angry", lit=1.0, flare=0.7, sway=-8, slack=14,
                      over=lambda p, m: swipe(p, o, 60, 98, -46, 30, (L_C, L_M, L_D)))]
        for f, (lean, crouch, rear, k) in enumerate(((113, 17, -12, 0), (106, 14, -9, 1), (112, 17, -12, 2), (111, 18, -12, 3)), 1):
            out.append(hermit(1, "landfall", f, lean=lean, rear=rear, crouch=crouch, dx=8, lit=1.0 if f < 4 else 0.5, flare=(0.9, 0.5, 0.2, 0)[f - 1], slack=20 - 2 * f, sway=-4,
                              over=lambda p, m, k=k, l=lean: crash(p, STOOD["o"][0] + 78 * K.sin(math.radians(l)), k), horn_=(1.0, -50, 0), **{**down, "eye": "angry" if f < 4 else "shut"}))
        out.append(hermit(1, "landfall", 5, lean=80, rear=-2, crouch=12, dx=5, claw=(42, 12, 10, 0.3), far=(44, 2, 10, 0.2), eye="shut", lit=0.5, slack=10, legs="bunch", horn_=(1.0, -30, 0)))
        out.append(hermit(1, "landfall", 6, lean=30, rear=6, crouch=6, dx=1, claw=(40, 14, 10, 0.3), far=(42, 0, 20, 0.2), eye="open", lit=0.5, slack=4))
        out.append(hermit(1, "landfall", 7, lean=-12, rear=2, crouch=1, claw=(36, 16, 14, 0.3), far=(38, -8, 40, 0.2), eye="open", lit=0.5, sway=3))
        return out


def foghorn_windup():
    """It draws breath: down on its knees, the horn swelling and turning up, both claws over where it keeps its ears."""
    with big():
        return [hermit(1, "foghorn", 0, lean=-11, crouch=5, rear=2, horn_=(1.15, -4, 0), claw=(38, 8, 40, 0.1), far=(40, -2, 50, 0.1), lit=0.5),
                hermit(1, "foghorn", 1, lean=-18, crouch=11, rear=5, horn_=(1.5, -20, 0), claw=(34, -2, 66, 0.05), far=(36, -6, 76, 0.05), eye="angry", lit=0.7, motes=0.4),
                hermit(1, "foghorn", 2, lean=-24, crouch=15, rear=7, dx=-4, horn_=(1.95, -34, 0), claw=(33, -6, 78, 0.0), far=(36, -9, 84, 0.0), eye="shut", lit=1.0, motes=1.0, sway=5)]


def foghorn():
    with big():
        ears = dict(claw=(33, -6, 78, 0.0), far=(36, -9, 84, 0.0), eye="shut")

        def blast(f, k, **kw):
            d = dict(lean=9, crouch=5, rear=-3, dx=5, horn_=(2.1, 0, 1.0), lit=1.0, flare=0.5, sway=7, slack=-4, dust=0.5)
            d.update(kw)
            return hermit(1, "foghorn", f, over=lambda p, m: rings(p, m[0], m[1], 4, k), **d, **ears)
        return [blast(0, 0),
                blast(1, 1, lean=2, dx=2, rear=0, horn_=(1.7, -6, 0.5), flare=0.2, dust=0.3),
                hermit(1, "foghorn", 2, lean=-14, crouch=12, rear=5, dx=-2, horn_=(1.6, -24, 0), lit=0.9, sway=3, **ears),
                blast(3, 0),
                hermit(1, "foghorn", 4, lean=-6, crouch=10, rear=2, horn_=(1.75, -12, 0.3), lit=1.0, sway=4, over=lambda p, m: rings(p, m[0], m[1], 0, 1), **ears),
                blast(5, 0, lean=12, dx=6, horn_=(2.25, 2, 1.0)),
                hermit(1, "foghorn", 6, lean=2, crouch=12, rear=-3, horn_=(1.2, 34, 0), claw=(42, 16, 0, 0.3), far=(44, 6, 10, 0.3), eye="shut", lit=0.3, slack=6, dust=0.3),
                hermit(1, "foghorn", 7, lean=-6, crouch=4, horn_=(1.0, 12, 0), claw=(36, 16, 14, 0.3), far=(38, -8, 40, 0.2), lit=0.5)]


# --- the sheet --------------------------------------------------------------------------------------------
ONCE = ("idle", "walk", "pincer_windup", "pincer", "beam_windup", "beam", "hunch", "lob", "bellow", "surge", "hurt")
LAST = ("scuttle_windup", "scuttle", "gather", "cast")


def sheet():
    """The tower never breaks, so the phases differ by how bright it burns (idle) and share the other rows."""
    with swapped():
        one, three = M._false_phase(1), M._false_phase(3)
        rest = {n: fr for n, fr, *_ in M.falselight_frames() if n in ("rest", "roar", "death")}
    out = {n: [laid(p) for p in one[n]] for n in ONCE}
    for n in ONCE:
        for ph in (2, 3):
            out[f"{n}_{ph}"] = out[n]
    out["idle_2"] = out["idle_3"] = [laid(p) for p in three["idle"]]
    out.update({n + "_3": [laid(p) for p in three[n]] for n in LAST})
    out.update({n: [laid(p) for p in fr] for n, fr in rest.items()})
    out.update(landfall_windup=landfall_windup(), landfall=landfall(), foghorn_windup=foghorn_windup(), foghorn=foghorn())
    return {n: [getattr(p, "rgba", p) for p in fr] for n, fr in out.items()}


# --- what it lets go ---------------------------------------------------------------------------------------
def blast():
    """One blast of the horn on its way along the floor, 32x40: bows of light, the foremost highest, and what it blows along."""
    roll = []
    for f in range(4):
        p = Q(32, 40)
        k = (0, 1, 2, 1)[f]
        for x, h, w, tone in ((25, 29 + k, 2.3, 0), (17, 22 - k, 1.7, 1), (9.5, 15 + k, 1.2, 2)):
            pts = [(x - 7 * (1 - K.sin(math.pi * i / 10)) ** 1.0, 38.5 - h * i / 10) for i in range(11)]
            m = np.zeros((p.h, p.w), bool)
            for i in range(10):
                m |= p.cap(pts[i], pts[i + 1], w * (0.45 + 0.75 * K.sin(math.pi * (i + 0.5) / 10)))
            m &= p.rect(1, 1, 30, 39)
            p.under(R.dilate(m), M.OUT)
            p.put(m, (L_C, L_M, L_D)[tone])
            if tone < 2:
                p.put(m & ~R.shift(m, -1, 0) & p.rect(0, 39 - h * 0.8, 31, 39 - h * 0.2), (L_W, L_C)[tone])
        for i in range(4):
            q = R.hash01(i, 8)
            x = (23 - i * 7 - f * 3.5 * (1 + q)) % 21 + 5
            m = p.ell(x, 37.5 - 3 * q * (f % 2), 1.5 + q, 1.2 + 0.6 * q)
            p.under(m, M.SHELL_R[4])
            p.under(R.dilate(m) & p.rect(0, 0, 31, 39), M.OUT)
        roll.append(p.rgba)
    return {"roll": roll}


ENEMIES = {"falselight_afterlit": sheet}
ENEMY_GLOW = {"falselight_afterlit": M.glow_overlay}
ENEMY_FX = {"afterlit_blast": blast}
