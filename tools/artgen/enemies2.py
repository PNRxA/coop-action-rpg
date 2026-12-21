"""Round-2 enemies: Bloomspitter (ranged turret), Stonehorn (48px charging brute),
Driplurk (ceiling clinger), and the 96px boss, the Lantern Colossus.
All original designs, full colour, facing right."""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from enemies import STONE_R, MOSS_R, FLESH_R, AMBER_R, FUR_R, WING_R, EYE_R

BULB_R = ramp(hx("3a1f3e"), hx("5e2f5a"), hx("8a4a7a"), hx("b8749e"), hx("e2b0cc"))
ACID_R = ramp(MOSS, LEAF, LIME, SPRING, WHITE)
STEM_R = ramp(MOSS_D, MOSS, LEAF, LIME, SPRING)
CHITIN_R = ramp(NIGHT, DUSK, hx("3b3a5c"), hx("5a5a80"), LILAC)
EMBER_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)


def _noise(w, h, seed):
    X, Y = R.grid(w, h)
    return np.vectorize(lambda x, y: R.hash01(int(x), int(y), seed))(X, Y)


def _fade(p, amt, seed=3, spark=None):
    if amt <= 0:
        return
    alive = p.rgba[..., 3] > 0
    n = _noise(p.w, p.h, seed)
    p.rgba[alive & (n < amt)] = 0
    if spark is not None:
        p.rgba[alive & (n >= amt) & (n < amt + 0.06)] = spark


def _shift(p, dx, dy=0):
    p.rgba = np.roll(np.roll(p.rgba, dy, axis=0), dx, axis=1)
    if dx > 0:
        p.rgba[:, :dx] = 0
    elif dx < 0:
        p.rgba[:, dx:] = 0
    if dy > 0:
        p.rgba[:dy] = 0
    elif dy < 0:
        p.rgba[dy:] = 0


# ---------------------------------------------------------------------------
# Bloomspitter (32x32, rooted turret)
# ---------------------------------------------------------------------------

def bloomspitter(opn=0.0, puff=0.0, sway=0.0, recoil=0.0, wilt=0.0, eye="open", fade=0.0):
    p = Painter(32, 32)
    # root mound
    mound = p.ell(15, 30.5, 9.5, 3.4) & p.rect(0, 0, 31, 30)
    p.seg(mound, MOSS_R, top=1, bottom=0, back=1,
          details=[(p.px(10, 28) | p.px(19, 28) | p.px(14, 29), 5)])
    for rx, ry, ex in ((7, 30, 3), (23, 30, 28)):
        p.put(p.line((rx, ry), (ex, 30)), MOSS_D)
    hx_, hy = 15.5 + sway - recoil + wilt * 5, 14.0 + puff * 0.5 + wilt * 9
    stem_top = (hx_ - 1.0, hy + 4.0)
    stem = p.taper((15, 29), ((15 + stem_top[0]) / 2 - 1.5 * (1 - wilt), 22 + wilt * 2), 2.2, 1.8) | \
        p.taper(((15 + stem_top[0]) / 2 - 1.5 * (1 - wilt), 22 + wilt * 2), stem_top, 1.8, 1.6)
    p.seg(stem, STEM_R, top=0, bottom=0, back=1, front=1)
    for lx, ly, rot in ((11.5, 24.5, 0.5), (19.5, 23.0, -0.5)):
        leaf = p.ell(lx + (lx - 15) * wilt * 0.3, ly + wilt * 3, 3.0, 1.3, rot + wilt * (1 if lx > 15 else -1))
        p.seg(leaf, STEM_R, top=1, bottom=1, back=1, details=[(p.line((lx - 2, ly), (lx + 2, ly)), 3)])
    # bulb
    rx, ry = 6.2 + puff * 1.2, 5.8 + puff * 0.8 - wilt * 0.8
    bulb = p.ell(hx_, hy, rx, ry)
    a = 0.55 * opn
    mouth = p.poly([(hx_ + 1.0, hy), (hx_ + rx + 3, hy - 2 - 7 * a), (hx_ + rx + 3, hy + 2 + 7 * a)])
    spots = p.ell(hx_ - 3, hy - 2.5, 1.2, 0.9) | p.ell(hx_ - 1, hy + 3, 1.0, 0.8) | p.ell(hx_ - 4.5, hy + 1.5, 0.8, 0.8)
    body = bulb & ~mouth
    p.seg(body, BULB_R, top=1, bottom=2, back=1, details=[(spots, 5)])
    if opn > 0.1:
        inner = bulb & mouth & R.erode(bulb)
        p.put(inner, MOSS_D)
        glow = inner & p.ell(hx_ + rx * 0.4, hy, 2.4, 1.6 + 2 * a)
        p.put(glow, LIME)
        p.put(glow & p.ell(hx_ + rx * 0.4, hy, 1.2, 0.9), SPRING)
    # petals (lips)
    for s in (-1, 1):
        tip = (hx_ + rx + 2.2, hy + s * (1.0 + 7 * a))
        petal = p.taper((hx_ + rx - 2.5, hy + s * (1.6 + 2 * a)), tip, 1.4, 0.5)
        p.seg(petal, BULB_R, top=1, bottom=1, back=0)
    # eye
    ex, ey = hx_ - 1.5, hy - 3.2
    if eye == "open":
        p.seg(p.ell(ex, ey, 1.6, 1.6), AMBER_R, top=1, bottom=1, back=0, outline=True)
        p.put(p.px(ex + 0.5, ey), INK)
    elif eye == "x":
        p.put(p.line((ex - 1, ey - 1), (ex + 1, ey + 1)) | p.line((ex - 1, ey + 1), (ex + 1, ey - 1)), INK)
    else:
        p.put(p.line((ex - 1.4, ey), (ex + 1.4, ey + 0.5)), INK)
    _fade(p, fade, 5, LIME)
    return p


def spitter_frames():
    idle = [bloomspitter(sway=s, puff=pf) for s, pf in ((0, 0), (0.6, 0.2), (1.0, 0.3), (0.5, 0.1))]
    attack = [bloomspitter(puff=1.0, sway=-1.0, eye="squint"),
              bloomspitter(puff=1.4, sway=-1.5, eye="squint"),
              bloomspitter(opn=1.0, puff=0.2, recoil=1.5),
              bloomspitter(opn=0.7, recoil=1.0),
              bloomspitter(opn=0.3, recoil=0.4),
              bloomspitter(opn=0.0)]
    hurt = [bloomspitter(sway=-2.0, recoil=1.0, eye="squint", puff=-0.3)]
    death = [bloomspitter(wilt=0.25, eye="x", opn=0.4), bloomspitter(wilt=0.55, eye="x", opn=0.6),
             bloomspitter(wilt=0.9, eye="x", opn=0.3, fade=0.3), bloomspitter(wilt=1.0, eye="x", fade=0.75)]
    return [("idle", idle, 6, True), ("attack", attack, 12, False), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]


def spit_glob_fx():
    fly, burst = [], []
    for f in range(4):
        p = Painter(16, 16)
        sq = [0.0, 0.6, 0.0, -0.6][f]
        m = p.ell(9, 8, 3.4 + sq, 3.0 - sq)
        p.put(R.dilate(m) & ~m, (143, 240, 120, 110))
        p.seg(m, ACID_R, top=1, bottom=1, back=1, outline=False)
        p.put(p.px(9.5, 7) | p.px(10, 6.5), WHITE)
        for k in range(2):
            p.put(p.px(4 - k * 2 - f % 2, 8 + (k * 2 - 1) * (1 if f % 2 else -1)), LIME)
        fly.append(p.rgba)
    for f in range(4):
        p = Painter(16, 16)
        r = [2.5, 4.5, 6.0, 7.0][f]
        for k in range(8):
            a = k / 8 * 2 * math.pi + f * 0.2
            x, y = 8 + r * math.cos(a), 8 + r * math.sin(a) * 0.8
            if f < 3:
                p.seg(p.ell(x, y, 1.3 - f * 0.3, 1.3 - f * 0.3), ACID_R, top=1, bottom=0, back=0, outline=False)
            else:
                p.put(p.px(x, y), LIME)
        if f == 0:
            p.seg(p.ell(8, 8, 2.5, 2.5), ACID_R, outline=False)
        burst.append(p.rgba)
    return [("fly", fly), ("burst", burst)]


# ---------------------------------------------------------------------------
# Stonehorn (48x48 charging brute)
# ---------------------------------------------------------------------------

def stonehorn(phase=0.0, mode="walk", tilt=0.0, bob=0.0, eye="angry", stars=None, crack=0, fall=0.0,
              stretch=0.0, fade=0.0):
    p = Painter(48, 48)
    cx, cy = 22.0 - stretch * 2, 31.0 + bob + fall * 6
    a = math.radians(tilt)
    cs, sn = math.cos(a), math.sin(a)

    def L(x, y):
        return (cx + x * cs - y * sn, cy + x * sn + y * cs)

    # legs (far pair darker, then near pair)
    def leg(x0, ph, near):
        if mode == "dead":
            top = L(x0, 4)
            foot = (top[0] + 3, top[1] + 2)
        else:
            amp = 3.0 if mode == "charge" else (1.6 if mode == "walk" else 0.0)
            dx = amp * math.cos(2 * math.pi * ph)
            lift = max(0.0, math.sin(2 * math.pi * ph)) * (3.0 if mode == "charge" else 1.8) if amp else 0
            top = L(x0, 4)
            foot = (top[0] + dx, 46.0 - lift)
        m = p.taper(top, foot, 2.6 if near else 2.3, 2.0)
        hoof = p.ell(foot[0] + 0.6, foot[1] - 0.6, 2.2, 1.3)
        p.seg(m, STONE_R if near else ramp(NIGHT, STONE_D, STONE_D, STONE, STONE_L),
              top=0, bottom=0, back=1, details=[(hoof, 2)])

    paw = mode == "paw"
    leg(-8, phase + 0.5, False)
    leg(7, phase, False)
    # body
    body = p.ell(*L(0, 0), 14.0 + stretch * 2, 9.0 - stretch, a)
    belly = p.ell(*L(1, 4.5), 11.0, 4.0, a) & body
    p.seg(body, ramp(EARTH_D, EARTH, EARTH_L, hx("8a6058"), hx("b08070")), top=1, bottom=2, back=1,
          details=[(belly, 5)])
    # stone back plates + moss
    plates = np.zeros((48, 48), dtype=bool)
    for i, (px_, py_, r) in enumerate(((-9, -5, 5.0), (-2, -7.5, 5.6), (5.5, -6.5, 5.0))):
        pl = p.ell(*L(px_, py_), r, r * 0.8, a) & ~p.ell(*L(px_, py_ + r * 0.9), r * 1.2, r * 0.6, a)
        plates |= pl
    p.seg(plates, STONE_R, top=1, bottom=1, back=1,
          details=[(p.line(L(-6, -8), L(-5, -3)) | p.line(L(1.5, -10), L(2.0, -5)), 2)])
    moss = plates & (p.ell(*L(-2, -11), 9.0, 3.5, a))
    p.put(moss, LEAF)
    p.put(moss & ~R.shift(moss, 0, 1), LIME)
    if crack:
        p.put((p.line(L(-4, -9), L(-1, -4)) | p.line(L(-1, -4), L(-3, 0)) | p.line(L(4, -8), L(6, -3))) & plates, INK)
    leg(-5, phase, True)
    leg(10, phase + 0.5 if not paw else phase, True)
    # head + horn
    hd = 3.0 if mode == "charge" else 0.0
    hx_, hy = L(15.5 + stretch * 2, 1.5 + hd)
    head = p.ell(hx_, hy, 5.6, 4.8, a)
    snout = p.ell(hx_ + 4.5, hy + 1.6, 2.6, 2.2, a)
    p.seg(head | snout, ramp(EARTH_D, EARTH, EARTH_L, hx("8a6058"), hx("b08070")), top=1, bottom=1, back=1,
          details=[(p.px(hx_ + 6, hy + 1.4), 2)])
    hrn_base = (hx_ + 2.0, hy - 3.0)
    tipx, tipy = (hx_ + 9.5, hy - 3.0) if mode == "charge" else (hx_ + 6.5, hy - 10.5)
    horn = p.taper(hrn_base, ((hrn_base[0] + tipx) / 2 + 1.5, (hrn_base[1] + tipy) / 2), 2.2, 1.4) | \
        p.taper(((hrn_base[0] + tipx) / 2 + 1.5, (hrn_base[1] + tipy) / 2), (tipx, tipy), 1.4, 0.4)
    p.seg(horn, ramp(LILAC, MIST, BONE, WHITE, WHITE), top=1, bottom=1, back=1,
          details=[(p.line(hrn_base, (tipx, tipy)), 3)])
    tusk = p.taper((hx_ + 4, hy + 3.4), (hx_ + 6.5, hy + 1.2), 0.9, 0.4)
    p.seg(tusk, ramp(LILAC, MIST, BONE, WHITE, WHITE), top=0, bottom=0, back=0)
    ex, ey = hx_ + 0.6, hy - 1.0
    if eye == "angry":
        p.put(p.px(ex, ey) | p.px(ex + 1, ey), AMBER)
        p.put(p.px(ex - 1, ey - 1) | p.px(ex, ey - 1) | p.px(ex + 1, ey - 1.5), INK)
    elif eye == "dizzy":
        p.put(p.px(ex, ey) | p.px(ex + 1, ey + 1) | p.px(ex + 1, ey - 1) | p.px(ex - 1, ey + 1), INK)
    elif eye == "x":
        p.put(p.line((ex - 1, ey - 1), (ex + 1, ey + 1)) | p.line((ex - 1, ey + 1), (ex + 1, ey - 1)), INK)
    else:
        p.put(p.line((ex - 1, ey), (ex + 1, ey)), INK)
    if stars is not None:
        for k in range(3):
            ang = stars + k * 2 * math.pi / 3
            sx, sy = hx_ - 2 + 6 * math.cos(ang), hy - 9 + 2 * math.sin(ang)
            p.put(p.px(sx, sy) | p.px(sx + 1, sy) | p.px(sx - 1, sy) | p.px(sx, sy + 1) | p.px(sx, sy - 1), AMBER)
            p.put(p.px(sx, sy), CREAM)
    if mode == "charge":
        for k in range(3):
            dx = 4 + k * 4 + (phase * 8) % 4
            p.put(p.ell(dx, 44 - k % 2, 2.2 - k * 0.4, 1.4), LILAC)
    _fade(p, fade, 9, MIST)
    return p


def stonehorn_frames():
    idle = [stonehorn(mode="idle", bob=b) for b in (0, 0, 1, 1)]
    walk = [stonehorn(phase=i / 6, mode="walk", bob=[0, 1, 1, 0, 1, 1][i]) for i in range(6)]
    windup = [stonehorn(mode="paw", tilt=-6, phase=0.25), stonehorn(mode="paw", tilt=-10, phase=0.75, bob=-1),
              stonehorn(mode="idle", tilt=6, bob=1)]
    charge = [stonehorn(phase=i / 4, mode="charge", tilt=8, stretch=0.6, bob=[0, -1, 0, -1][i]) for i in range(4)]
    stun = [stonehorn(mode="idle", tilt=-4, eye="dizzy", stars=i * math.pi / 6 * 2, bob=1) for i in range(4)]
    hurt = [stonehorn(mode="idle", tilt=-10, eye="closed", bob=-1)]
    death = [stonehorn(mode="idle", tilt=-12, eye="x", crack=1),
             stonehorn(mode="idle", tilt=10, eye="x", crack=1, bob=3),
             stonehorn(mode="dead", tilt=14, eye="x", crack=1, fall=0.5),
             stonehorn(mode="dead", tilt=16, eye="x", crack=1, fall=0.7, fade=0.35),
             stonehorn(mode="dead", tilt=16, eye="x", crack=1, fall=0.7, fade=0.75)]
    return [("idle", idle, 5, True), ("walk", walk, 8, True), ("windup", windup, 8, False),
            ("charge", charge, 14, True), ("stun", stun, 8, True), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Driplurk (32x32 ceiling clinger). Drawn ground-up then flipped for ceiling rows.
# ---------------------------------------------------------------------------

def driplurk(phase=0.0, crouch=0.0, splay=0.0, legs_up=0.0, eye="open", thread=0, fade=0.0, lean=0.0,
             ceiling=False):
    p = Painter(32, 32)
    cx, cy = 16.0, 22.0 + crouch * 2 - legs_up * 3
    body = p.ell(cx - 1.5 + lean, cy - 1.5, 6.4, 5.0)
    head = p.ell(cx + 5.0 + lean, cy, 3.6, 3.2)
    # legs (3 visible per side, far side darker)
    for side in (0, 1):
        for i in range(3):
            base = (cx - 3 + i * 3 + lean, cy + 1)
            ph = phase + i * 0.33 + side * 0.5
            step = 2.0 * math.cos(2 * math.pi * ph)
            lift = max(0.0, math.sin(2 * math.pi * ph)) * 2.0
            sx = (-8.5 + i * 7.0 + side * 1.2) * (1 + splay * 0.15)
            knee = (base[0] + sx * 0.55 + step * 0.5, cy - 6.5 - crouch * 1.5 + legs_up * 9)
            foot = (base[0] + sx + step, 31.0 - lift - splay * 3 - legs_up * 22)
            m = p.cap(base, knee, 0.8) | p.cap(knee, foot, 0.7)
            p.seg(m, CHITIN_R if side else ramp(NIGHT, NIGHT, DUSK, hx("3b3a5c"), LILAC),
                  top=0, bottom=0, back=0)
    p.seg(body, CHITIN_R, top=1, bottom=2, back=1,
          details=[(p.ell(cx - 3 + lean, cy - 3, 2.0, 1.4), 5), (p.line((cx - 6, cy), (cx + 2, cy - 1)), 3)])
    # glowing sac (lantern-like)
    sac = p.ell(cx - 6.5 + lean, cy + 1.5, 2.4, 2.2)
    p.seg(sac, ramp(TEAL_D, TEAL, CYAN, AQUA, WHITE), top=1, bottom=1, back=1)
    p.seg(head, CHITIN_R, top=1, bottom=1, back=1)
    ex, ey = cx + 6.5 + lean, cy - 0.8
    if eye == "open":
        p.put(p.px(ex, ey) | p.px(ex - 1.6, ey - 0.4), AQUA)
        p.put(p.px(ex, ey + 1), CYAN)
    elif eye == "x":
        p.put(p.line((ex - 1, ey - 1), (ex + 1, ey + 1)) | p.line((ex - 1, ey + 1), (ex + 1, ey - 1)), AQUA)
    else:
        p.put(p.line((ex - 2, ey), (ex, ey)), AQUA)
    p.put(p.taper((cx + 8 + lean, cy + 1.5), (cx + 9.5 + lean, cy + 3.5), 0.8, 0.3), BONE)
    if thread:
        rows = p.rgba
        p.put(p.line((cx - 1, 0), (cx - 1, cy - 6)), MIST)
    _fade(p, fade, 7, AQUA)
    if ceiling:
        p.rgba = p.rgba[::-1].copy()
    return p


def driplurk_frames():
    cling = [driplurk(phase=0, crouch=c, ceiling=True) for c in (0, 0.3, 0.5, 0.3)]
    crawl = [driplurk(phase=i / 4, ceiling=True) for i in range(4)]
    drop = [driplurk(splay=1.0, crouch=-0.5, ceiling=True, eye="open", thread=0),
            driplurk(splay=0.6, legs_up=0.6, eye="open")]
    pounce = [driplurk(crouch=1.2, eye="squint"), driplurk(splay=1.0, crouch=-1.0, lean=2, legs_up=0.3),
              driplurk(crouch=0.6, splay=0.4, lean=1)]
    hurt = [driplurk(crouch=0.4, splay=0.3, lean=-1, eye="squint")]
    death = [driplurk(legs_up=0.3, eye="x", splay=0.5), driplurk(legs_up=0.7, eye="x", crouch=1),
             driplurk(legs_up=0.8, eye="x", crouch=1.5, fade=0.4), driplurk(legs_up=0.8, eye="x", crouch=1.5, fade=0.8)]
    return [("cling", cling, 4, True), ("crawl", crawl, 8, True), ("drop", drop, 8, False),
            ("pounce", pounce, 10, False), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Lantern Colossus (96x96 boss)
# ---------------------------------------------------------------------------

def colossus(bob=0.0, core=1, fist_b=(28, 68), fist_f=(70, 66), lean=0.0, eye="glow", crack=0,
             sink=0.0, open_chest=0.0, fade=0.0, rubble=False):
    S = 96
    p = Painter(S, S)
    cx, cy = 46.0 + lean * 0.5, 50.0 + bob + sink
    dark_stone = ramp(NIGHT, STONE_D, STONE_D, STONE, STONE_L)
    if rubble:
        for i, (x, y, r) in enumerate(((22, 90, 7), (36, 88, 9), (52, 89, 8), (66, 90, 7), (44, 82, 7), (74, 91, 5))):
            p.seg(p.ell(x, y, r, r * 0.7), STONE_R if i % 2 else dark_stone, top=1, bottom=1, back=1)
            if i in (1, 4):
                p.put(p.ell(x - 1, y - r * 0.6, r * 0.7, 1.4), LEAF)
        g = p.ell(48, 84, 4.0, 3.6)
        p.seg(g, ramp(RUST, RUST, ORANGE, AMBER, CREAM), top=1, bottom=1, back=1)
        p.put(p.px(48, 83), CREAM)
        _fade(p, fade, 21)
        return p
    # legs
    for lx, ramp_ in ((cx - 11, dark_stone), (cx + 9, STONE_R)):
        leg = p.rect(lx - 6, cy + 18, lx + 6, 93)
        foot = p.ell(lx + 1, 92, 9, 3.5) & p.rect(0, 0, 95, 94)
        p.seg(leg | foot, ramp_, top=1, bottom=1, back=1,
              details=[(p.line((lx - 6, cy + 30), (lx + 6, cy + 30)), 2)])
    # back arm
    sh_b = (cx - 14, cy - 12)
    el_b = ((sh_b[0] + fist_b[0]) / 2 - 6, (sh_b[1] + fist_b[1]) / 2)
    arm = p.taper(sh_b, el_b, 6.0, 5.0) | p.taper(el_b, fist_b, 5.0, 5.5)
    p.seg(arm, dark_stone, top=1, bottom=1, back=1)
    p.seg(p.ell(fist_b[0], fist_b[1], 9.0, 8.4), dark_stone, top=1, bottom=2, back=1,
          details=[(p.line((fist_b[0] - 3, fist_b[1] - 4), (fist_b[0] - 3, fist_b[1] + 4)), 2)])
    # torso
    lr = math.radians(lean)
    def T(x, y):
        return (cx + x * math.cos(lr) - y * math.sin(lr), cy + x * math.sin(lr) + y * math.cos(lr))
    torso = p.poly([T(-20, -16), T(18, -18), T(22, -4), T(16, 20), T(-16, 20), T(-22, -2)])
    seams = (p.line(T(-10, -15), T(-12, 18)) | p.line(T(8, -16), T(10, 18)) | p.line(T(-18, 6), T(18, 6)))
    p.seg(torso, STONE_R, top=2, bottom=2, back=2, details=[(seams, 2)])
    # core lantern
    cc = T(-1, -3)
    ring = p.ell(cc[0], cc[1], 9.0, 9.0) & ~p.ell(cc[0], cc[1], 6.6, 6.6)
    p.seg(ring, ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM), top=1, bottom=1, back=1)
    gl = [ramp(EMBER_D, RUST, RUST, ORANGE, AMBER), ramp(RUST, ORANGE, AMBER, CREAM, WHITE),
          ramp(ORANGE, AMBER, CREAM, WHITE, WHITE), ramp(AMBER, CREAM, WHITE, WHITE, WHITE)][core]
    inner = p.ell(cc[0], cc[1], 6.6, 6.6)
    p.seg(inner, gl, top=1, bottom=1, back=1, front=1, outline=False)
    bars = (p.line((cc[0] - 6, cc[1]), (cc[0] + 6, cc[1])) | p.line((cc[0], cc[1] - 6), (cc[0], cc[1] + 6))) & inner
    if open_chest < 0.5:
        p.put(bars, GOLD_D)
    if core >= 2:
        halo = p.ell(cc[0], cc[1], 11.5 + core, 11.5 + core) & ~p.ell(cc[0], cc[1], 9.2, 9.2)
        X, Y = R.grid(S, S)
        dith = ((X.astype(int) + Y.astype(int)) % 2 == 0)
        p.put(halo & dith & torso, ORANGE)
        p.put(halo & dith & ~torso, AMBER)
    if crack:
        cr = p.line(T(-14, -10), T(-6, 0)) | p.line(T(-6, 0), T(-9, 12)) | p.line(T(10, -14), T(14, 2))
        if crack > 1:
            cr |= p.line(T(2, 8), T(8, 18)) | p.line(T(-18, 2), T(-10, 6))
        p.put(cr & torso, INK)
        p.put(R.shift(cr, 1, 0) & torso & ~cr, ORANGE if core else STONE_D)
    # shoulders (mossy boulders)
    for sx, sy, r, rm in ((-17, -15, 9.5, dark_stone), (16, -17, 10.5, STONE_R)):
        c = T(sx, sy)
        b = p.ell(c[0], c[1], r, r * 0.85)
        p.seg(b, rm, top=1, bottom=2, back=1)
        moss = b & p.ell(c[0] - 1, c[1] - r * 0.6, r * 0.9, r * 0.45)
        p.put(moss, LEAF)
        p.put(moss & ~R.shift(moss, 0, 1), LIME)
        for k in range(3):
            vx = int(c[0] - r * 0.6 + k * r * 0.5)
            col = moss[:, vx] if 0 <= vx < S else np.zeros(S, bool)
            if col.any():
                yb = np.where(col)[0].max()
                p.put(p.line((vx, yb), (vx, yb + 2 + k)), MOSS)
    # head
    hc = T(0, -27)
    head = p.poly([(hc[0] - 8, hc[1] - 6), (hc[0] + 8, hc[1] - 7), (hc[0] + 10, hc[1] + 1), (hc[0] + 8, hc[1] + 7),
                   (hc[0] - 8, hc[1] + 7)])
    crown = p.poly([(hc[0] - 7, hc[1] - 5), (hc[0] - 6, hc[1] - 11), (hc[0] - 3, hc[1] - 6), (hc[0] + 1, hc[1] - 12),
                    (hc[0] + 3, hc[1] - 6), (hc[0] + 7, hc[1] - 10), (hc[0] + 7, hc[1] - 6)])
    p.seg(head | crown, STONE_R, top=1, bottom=1, back=1, details=[(crown & ~head, 3)])
    ey = hc[1] - 0.5
    if eye == "glow":
        brow = p.rect(hc[0] - 1, ey - 2, hc[0] + 9, ey - 2)
        p.put(brow, STONE_D)
        e = p.rect(hc[0] + 2, ey, hc[0] + 8, ey + 2)
        p.put(R.dilate(e) & ~e & ~brow & p.rect(0, ey + 3, 95, ey + 3), ORANGE)
        p.put(e, AMBER)
        p.put(p.rect(hc[0] + 5, ey, hc[0] + 7, ey + 1), CREAM)
    elif eye == "angry":
        p.put(p.poly([(hc[0] + 1, ey - 1.5), (hc[0] + 9, ey + 0.5), (hc[0] + 9, ey + 3), (hc[0] + 1, ey + 2.5)]), RED)
        p.put(p.rect(hc[0] + 5, ey + 1, hc[0] + 7, ey + 1.5), CREAM)
    elif eye == "dim":
        p.put(p.rect(hc[0] + 2, ey + 1, hc[0] + 8, ey + 1), RUST)
    # front arm
    sh_f = T(16, -12)
    el_f = ((sh_f[0] + fist_f[0]) / 2 + 6, (sh_f[1] + fist_f[1]) / 2)
    arm = p.taper(sh_f, el_f, 7.5, 6.5) | p.taper(el_f, fist_f, 6.5, 7.0)
    p.seg(arm, STONE_R, top=1, bottom=1, back=1, details=[(p.line(el_f, fist_f), 3)])
    fist = p.ell(fist_f[0], fist_f[1], 10.0, 9.0)
    knuck = p.line((fist_f[0] + 4, fist_f[1] - 5), (fist_f[0] + 4, fist_f[1] + 5))
    p.seg(fist, STONE_R, top=1, bottom=2, back=1, details=[(knuck, 2)])
    moss = fist & p.ell(fist_f[0] - 2, fist_f[1] - 6, 6, 2.5)
    p.put(moss, LEAF)
    _fade(p, fade, 23, ORANGE)
    return p


def colossus_frames():
    idle = [colossus(bob=b, core=c) for b, c in ((0, 1), (1, 1), (2, 2), (1, 1))]
    slam = [colossus(fist_b=(32, 40), fist_f=(66, 38), lean=-4, eye="angry", core=1),
            colossus(fist_b=(36, 20), fist_f=(58, 16), lean=-8, bob=-2, eye="angry", core=2),
            colossus(fist_b=(34, 56), fist_f=(70, 54), lean=6, bob=1, eye="angry", core=2),
            colossus(fist_b=(34, 84), fist_f=(74, 84), lean=12, bob=5, eye="angry", core=3),
            colossus(fist_b=(32, 84), fist_f=(74, 84), lean=10, bob=4, eye="angry", core=2),
            colossus(fist_b=(30, 72), fist_f=(70, 70), lean=4, bob=2, eye="glow", core=1)]
    volley = [colossus(fist_b=(24, 62), fist_f=(76, 60), lean=-6, eye="angry", core=1),
              colossus(fist_b=(20, 56), fist_f=(80, 54), lean=-10, bob=-1, eye="angry", core=2, open_chest=1),
              colossus(fist_b=(20, 56), fist_f=(80, 54), lean=-10, bob=-1, eye="angry", core=3, open_chest=1),
              colossus(fist_b=(22, 58), fist_f=(78, 56), lean=-4, eye="angry", core=3, open_chest=1),
              colossus(fist_b=(24, 62), fist_f=(76, 60), lean=-6, eye="angry", core=2, open_chest=1),
              colossus(fist_b=(28, 68), fist_f=(70, 66), lean=0, eye="glow", core=1)]
    hurt = [colossus(fist_b=(26, 64), fist_f=(66, 62), lean=-8, bob=1, eye="dim", core=2, crack=1),
            colossus(fist_b=(28, 66), fist_f=(68, 64), lean=-4, bob=0, eye="glow", core=1, crack=1)]
    death = [colossus(lean=-10, eye="dim", core=3, crack=2),
             colossus(lean=-4, eye="dim", core=2, crack=2, sink=4, fist_b=(30, 78), fist_f=(70, 78)),
             colossus(lean=6, eye="dim", core=1, crack=2, sink=10, fist_b=(32, 84), fist_f=(70, 84), fade=0.25),
             colossus(lean=10, eye="none", core=0, crack=2, sink=16, fist_b=(32, 86), fist_f=(70, 86), fade=0.55),
             colossus(rubble=True, fade=0.0),
             colossus(rubble=True, fade=0.15)]
    return [("idle", idle, 5, True), ("slam", slam, 10, False), ("volley", volley, 10, False),
            ("hurt", hurt, 10, False), ("death", death, 6, False)]


def colossus_orb_fx():
    fly, burst = [], []
    for f in range(4):
        p = Painter(16, 16)
        r = 3.6 + (0.5 if f % 2 else 0)
        p.put(p.ell(8, 8, r + 2.2, r + 2.2) & ~p.ell(8, 8, r + 0.8, r + 0.8), (245, 196, 90, 80))
        m = p.ell(8, 8, r, r)
        p.seg(m, EMBER_R, top=1, bottom=1, back=1, outline=False)
        p.put(p.ell(8, 8, r * 0.5, r * 0.5), WHITE)
        for k in range(3):
            a = f * 0.9 + k * 2.1
            p.put(p.px(8 + 6 * math.cos(a), 8 + 6 * math.sin(a)), AMBER)
        fly.append(p.rgba)
    for f in range(4):
        p = Painter(16, 16)
        r = [3, 5, 6.5, 7.5][f]
        ri = max(0.4, r - [3, 2, 1.4, 1][f])
        ring = p.ell(8, 8, r, r) & ~p.ell(8, 8, ri, ri)
        p.put(ring, [WHITE, CREAM, AMBER, (239, 141, 60, 160)][f])
        if f < 2:
            p.put(p.ell(8, 8, 2.5 - f, 2.5 - f), WHITE)
        burst.append(p.rgba)
    return [("fly", fly), ("burst", burst)]


def colossus_slam_fx():
    tele, wave = [], []
    for f in range(4):
        p = Painter(96, 32)
        a = [90, 160, 90, 200][f]
        band = p.ell(48, 30, 44, 4.5) & p.rect(0, 0, 95, 31)
        p.put(band, (210, 83, 62, a // 2))
        core = p.ell(48, 30, 40, 2.2) & p.rect(0, 0, 95, 31)
        p.put(core, (239, 141, 60, a))
        for k in range(-3, 4):
            x = 48 + k * 12
            if (k + f) % 2 == 0:
                p.put(p.line((x - 2, 26), (x, 22)) | p.line((x, 22), (x + 2, 26)), (245, 196, 90, a))
        tele.append(p.rgba)
    for f in range(4):
        p = Painter(96, 32)
        spread = [12, 22, 32, 38][f]
        h = [10, 14, 10, 6][f]
        for s in (-1, 1):
            x = 48 + s * spread
            wave_m = p.poly([(x - s * 8, 31), (x - s * 2, 31 - h), (x + s * 3, 31 - h * 0.6), (x + s * 5, 31)])
            p.seg(wave_m, ramp(EARTH_D, STONE_D, STONE, STONE_L, STONE_LL), top=1, bottom=0, back=1)
            for k in range(3):
                rx = x + s * (k * 3 - 2)
                ry = 31 - h - 3 - k * 2 - f
                p.seg(p.ell(rx, ry, 1.4, 1.2), STONE_R, top=1, bottom=0, back=0)
        dust = p.ell(48, 30, spread + 4, 3) & p.rect(0, 0, 95, 31)
        p.put(dust & (p.rgba[..., 3] == 0), (200, 188, 207, 140 - f * 30))
        wave.append(p.rgba)
    return [("telegraph", tele), ("shockwave", wave)]


def driplurk_glow_fx():
    """Readability overlay for the Driplurk (dark chitin on dark caves): a soft cyan rim around
    the silhouette plus brightened eyes/sac, frame-for-frame with the main sheet's rows. Drawn
    on top of the body by the game (it pulses while the Driplurk hangs in hiding)."""
    rows = []
    for an, frames, _fps, _loop in driplurk_frames():
        out = []
        for pnt in frames:
            src = pnt.rgba
            body = src[..., 3] > 0
            rim = R.dilate(body) & ~body
            g = np.zeros_like(src)
            g[rim] = (110, 235, 225, 150)
            # Eyes and the glowing sac: anything already bright cyan in the body.
            bright = body & (src[..., 1] > 170) & (src[..., 2] > 170)
            g[bright] = (200, 255, 250, 255)
            out.append(g)
        rows.append((an, out))
    return rows


ENEMIES = {
    "bloomspitter": (spitter_frames, [16, 31], "Bloomspitter", "ranged turret (rooted)"),
    "stonehorn": (stonehorn_frames, [24, 47], "Stonehorn", "charging brute"),
    "driplurk": (driplurk_frames, [16, 16], "Driplurk", "ceiling clinger / dropper"),
    "colossus": (colossus_frames, [48, 95], "Lantern Colossus", "boss"),
}

FX = {
    "bloomspitter_glob": (spit_glob_fx, (16, 16), [8, 8],
                          {"fly": {"fps": 12, "loop": True}, "burst": {"fps": 14, "loop": False}}),
    "colossus_orb": (colossus_orb_fx, (16, 16), [8, 8],
                     {"fly": {"fps": 12, "loop": True}, "burst": {"fps": 14, "loop": False}}),
    "driplurk_glow": (driplurk_glow_fx, (32, 32), [16, 16],
                      {"cling": {"fps": 4, "loop": True}, "crawl": {"fps": 8, "loop": True},
                       "drop": {"fps": 8, "loop": False}, "pounce": {"fps": 10, "loop": False},
                       "hurt": {"fps": 1, "loop": False}, "death": {"fps": 8, "loop": False}}),
    "colossus_slam_fx": (colossus_slam_fx, (96, 32), [48, 31],
                         {"telegraph": {"fps": 8, "loop": True,
                                        "note": "ground warning under the boss before slam lands"},
                          "shockwave": {"fps": 12, "loop": False}}),
}

META = {
    "shellgrub": {"hitbox": [6, 13, 21, 18], "hp_tier": "low", "contact_damage": True,
                  "behaviour": "patrols ground, turns at ledges/walls"},
    "gloam_moth": {"hitbox": [10, 8, 16, 16], "hp_tier": "low", "contact_damage": True,
                   "behaviour": "hovers, then dives at player (dive row)"},
    "bloomspitter": {"hitbox": [9, 8, 15, 23], "hp_tier": "mid", "contact_damage": False,
                     "behaviour": "stationary; attack row fires bloomspitter_glob on frame 2",
                     "projectile": "bloomspitter_glob", "projectile_spawn": [26, 14], "projectile_frame": 2},
    "stonehorn": {"hitbox": [8, 20, 34, 27], "hp_tier": "high", "contact_damage": True,
                  "behaviour": "walks; on sight plays windup then charge (loop) until it hits a wall -> stun",
                  "weak_point": "stun state takes extra damage"},
    "driplurk": {"hitbox": [8, 14, 18, 12], "hp_tier": "low", "contact_damage": True,
                 "behaviour": "cling/crawl rows are drawn upside-down hanging from a ceiling (surface at y=0); "
                              "drop when player passes below, then pounce on the ground (ground rows: feet at y=31)",
                 "surface": {"cling": "ceiling", "crawl": "ceiling", "drop": "ceiling->air",
                             "pounce": "ground", "hurt": "ground", "death": "ground"}},
    "colossus": {"hitbox": [22, 20, 52, 75], "hp_tier": "boss", "contact_damage": True,
                 "weak_point": {"rect": [37, 37, 18, 18], "note": "lantern core; glows brighter (core>=2) when vulnerable"},
                 "behaviour": "alternates slam (impact on frame 3; spawn colossus_slam_fx shockwave at feet, "
                              "telegraph shown before) and volley (fires colossus_orb from core on frames 2-3)",
                 "projectile": "colossus_orb", "projectile_spawn": [45, 47]},
}
