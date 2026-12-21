"""Cinderworks enemies (act 3): Anvilback (shield-bearer), Slagworm (burrower), Cinderpot
(lobbing kiln), Sparkmite (swarm) and the Kilnwraith boss, plus their projectile/effect sheets.

Same conventions as enemies.py / enemies2.py: square cells, facing right, feet on the bottom
row for ground kinds (flyers centred), full-colour with the shared palette. Every kind carries a
bright accent (amber eyes, glowing cores) so it reads against the dark foundry rock.
Merged into the manifest by enemies.build (ENEMIES / FX / META below).
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from enemies2 import _fade, _shift

IRON_R = ramp(hx("241c24"), STEEL_D, hx("59607a"), STEEL, STEEL_L)
BRASS_R = ramp(GOLD_D, GOLD_D, GOLD, GOLD_L, CREAM)
SOOT_R = ramp(hx("170f13"), hx("2e2224"), hx("4a3634"), hx("6a5048"), hx("8c6c5c"))
CLAY_R = ramp(EMBER_D, hx("7a3a32"), hx("a8583e"), hx("d08a5a"), CREAM)
EMBER_R = ramp(EMBER_D, RUST, RED, ORANGE, AMBER)
FLAME_R = ramp(RUST, ORANGE, AMBER, CREAM, WHITE)
SHELL_R = ramp(hx("3a2428"), hx("6a3c34"), hx("945440"), hx("c07450"), hx("e09a68"))


# ---------------------------------------------------------------------------
# Anvilback (48x48): armoured beetle behind a riveted iron slab
# ---------------------------------------------------------------------------

def anvilback(phase=0.0, mode="walk", shield=0.0, bob=0.0, eye="open", fade=0.0, tilt=0.0):
    """shield: 0 = held in front, 1 = raised/pulled back (windup), -1 = lowered (recover),
    2 = thrust forward (bash)."""
    p = Painter(48, 48)
    cx, cy = 20.0, 34.0 + bob
    # legs (three pairs, far ones darker)
    amp = 1.6 if mode == "walk" else 0.0
    for i, x0 in enumerate((-8, -1, 6)):
        for near in (False, True):
            ph = phase + (0.5 if (i + near) % 2 else 0.0)
            dx = amp * math.cos(2 * math.pi * ph)
            lift = max(0.0, math.sin(2 * math.pi * ph)) * 1.5 if amp else 0
            top = (cx + x0 + (1 if near else -1), cy + 4)
            foot = (top[0] + dx + 2, 46.0 - lift)
            m = p.taper(top, foot, 1.6, 1.1)
            p.seg(m, SHELL_R if near else ramp(NIGHT, hx("1d1419"), hx("2e1c20"), hx("3a2428"), hx("5c3430")),
                  top=0, bottom=0, back=1)
    # body: domed carapace with plates
    body = p.ell(cx, cy, 13.5, 9.5) & p.rect(0, 0, 47, cy + 6)
    p.seg(body, SHELL_R, top=1, bottom=1, back=1,
          details=[(p.line((cx - 9, cy - 4), (cx + 6, cy - 7)), 2), (p.line((cx - 4, cy - 9), (cx - 2, cy + 5)), 2)])
    # soot-iron plates on the back with ember seams
    for k, (px_, py_) in enumerate(((cx - 7, cy - 5), (cx + 1, cy - 7))):
        pl = p.ell(px_, py_, 5, 3.2)
        p.seg(pl & body, IRON_R, top=1, bottom=0, back=1, outline=False)
        p.put(p.px(px_ - 2 + k, py_ + 1) & body, ORANGE)
    # head peeking from under the shell with an amber eye
    hx_, hy = cx + 11, cy - 1
    head = p.ell(hx_, hy, 4.5, 4.0)
    p.seg(head, SHELL_R, top=1, bottom=1, back=1)
    if eye == "open":
        p.put(p.px(hx_ + 1, hy - 1) | p.px(hx_ + 2, hy - 1), AMBER)
        p.put(p.px(hx_ + 2, hy - 1), CREAM)
    elif eye == "x":
        p.put(p.line((hx_, hy - 2), (hx_ + 2, hy)) | p.line((hx_, hy), (hx_ + 2, hy - 2)), INK)
    else:
        p.put(p.line((hx_, hy - 1), (hx_ + 2, hy - 1)), INK)
    # the slab: big riveted shield in front
    if shield >= 0:
        sx = cx + 16 + (3.5 if shield == 2 else 0.0) - (2.5 if shield == 1 else 0.0)
        top_y = 14 - (5 if shield == 1 else 0) + bob
        lean = -0.12 if shield == 1 else (0.1 if shield == 2 else 0.0)
        pts = [(sx - 3, top_y + 2), (sx + 3, top_y), (sx + 4 + lean * 30, 45), (sx - 3 + lean * 30, 46)]
    else:   # lowered: tipped forward, resting on the floor, flank open
        sx = cx + 16
        pts = [(sx - 8, 38), (sx + 5, 33), (sx + 7, 44), (sx - 6, 46)]
    slab = p.poly(pts)
    p.seg(slab, IRON_R, top=1, bottom=1, back=1, front=1,
          details=[(p.line(pts[0], pts[3]), 3)])
    rim = slab & ~R.erode(slab)
    p.put(rim & (p.rgba[..., 3] > 0) & ~(R.dilate(slab) & ~slab), BRASS_R[4])
    for t in (0.2, 0.5, 0.8):
        rx = pts[0][0] + (pts[3][0] - pts[0][0]) * t + 3
        ry = pts[0][1] + (pts[3][1] - pts[0][1]) * t
        p.put(p.px(rx, ry) & slab, BRASS_R[6])
    if shield == 2:     # bash: dust kicked up in front
        for k in range(3):
            p.put(p.ell(sx + 6 + k * 2, 44 - k, 1.6 - k * 0.3, 1.0) & p.rect(0, 0, 46, 46), MIST)
    _fade(p, fade, 21, AMBER)
    return p


def anvilback_frames():
    idle = [anvilback(0, "idle", 0, bob=b) for b in (0, 0, 0.6, 0.6)]
    walk = [anvilback(i / 6, "walk", 0, bob=(i % 2) * 0.5) for i in range(6)]
    windup = [anvilback(0, "idle", 1, bob=b) for b in (0, -0.5, -1)]
    bash = [anvilback(0, "idle", 2), anvilback(0, "idle", 2, bob=0.5)]
    recover = [anvilback(0, "idle", -1, eye="closed"), anvilback(0, "idle", -1, eye="closed", bob=0.5),
               anvilback(0, "idle", -1)]
    hurt = [anvilback(0, "idle", 0, eye="closed", bob=1)]
    death = [anvilback(0, "dead", -1, eye="x", fade=f) for f in (0.0, 0.2, 0.45, 0.7, 0.9)]
    return [("idle", idle, 4, True), ("walk", walk, 8, True), ("windup", windup, 8, False),
            ("bash", bash, 10, False), ("recover", recover, 5, False), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Slagworm (48x48): a crusted lava worm that swims under the floor
# ---------------------------------------------------------------------------

def _mound(p, size, f, glow):
    cx = 24
    m = p.ell(cx, 47.5, 5 + size * 7, 2 + size * 3.5) & p.rect(0, 0, 47, 47)
    p.seg(m, SOOT_R, top=1, bottom=0, back=1)
    for k in range(int(2 + size * 4)):
        a = R.hash01(k, f, 7)
        x = cx - 5 - size * 6 + a * (10 + size * 12)
        y = 46 - size * 3 * R.hash01(k, f, 9)
        p.put(p.px(x, y) & p.rect(0, 0, 47, 46), ORANGE if (k + f) % 2 else AMBER)
    if glow:    # cracks glowing before the eruption
        p.put((p.line((cx - 4, 46), (cx - 1, 43)) | p.line((cx + 1, 43), (cx + 5, 46))) & m, CREAM)
    for k in range(int(size * 3)):     # debris hopping
        y = 40 - ((f * 3 + k * 5) % 7) - size * 4
        p.put(p.px(cx - 6 + k * 6, y), SOOT_R[5])


def slagworm(rise=1.0, sway=0.0, maw=0.0, eye="open", fade=0.0, lie=0.0):
    """rise: 0 = hidden, 1 = fully out (standing up); lie: 0 upright, 1 arched along the floor."""
    p = Painter(48, 48)
    segs = 6
    pts = []
    for i in range(segs):
        t = i / (segs - 1)
        up = (1 - lie) * t * 34 * rise
        along = lie * t * 16
        x = 22 + along + sway * math.sin(t * 3) * 3 + (1 - lie) * t * 4
        y = 46 - up - lie * math.sin(t * math.pi) * 10 * rise
        pts.append((x, y, 6.2 - t * 1.4))
    for i, (x, y, r) in enumerate(pts):
        seg = p.ell(x, y, r, r * 0.85) & p.rect(0, 0, 47, 47)
        p.seg(seg, SHELL_R if i % 2 else SOOT_R, top=1, bottom=1, back=1)
        p.put(p.line((x - r * 0.6, y), (x + r * 0.6, y - 1)) & seg, ORANGE if i % 2 else RED)
    hx_, hy, hr = pts[-1]
    head = p.ell(hx_ + 1.5, hy - 1, hr + 1.2, hr) & p.rect(0, 0, 47, 47)
    p.seg(head, SHELL_R, top=1, bottom=1, back=1)
    if maw > 0:     # glowing maw
        mw = p.ell(hx_ + 4, hy, 2.2, 1.0 + maw * 1.8)
        p.put(mw & head, EMBER_D)
        p.put(p.ell(hx_ + 4, hy, 1.2, 0.5 + maw) & head, AMBER)
        for k in range(3):
            p.put(p.px(hx_ + 2 + k * 2, hy - 1 - maw * 1.5) & head, BONE)
    if eye == "open":
        p.put(p.px(hx_ + 1, hy - 3) | p.px(hx_ + 2, hy - 3), AMBER)
    elif eye == "x":
        p.put(p.line((hx_, hy - 4), (hx_ + 2, hy - 2)), INK)
    # base: crust ring where it breaks through the floor
    if lie < 0.5:
        ring = p.ell(24, 47.5, 9, 2.5) & p.rect(0, 0, 47, 47)
        p.seg(ring, SOOT_R, top=1, bottom=0, back=1)
    _fade(p, fade, 23, ORANGE)
    return p


def slagworm_frames():
    burrow = []
    for f in range(4):
        p = Painter(48, 48)
        _mound(p, 0.15, f, False)
        burrow.append(p)
    rumble = []
    for f in range(4):
        p = Painter(48, 48)
        _mound(p, 0.55 + 0.1 * (f % 2), f, True)
        rumble.append(p)
    erupt = [slagworm(r, 0.3 * k, maw=1.0) for k, r in enumerate((0.45, 0.8, 1.0, 1.0))]
    exposed = [slagworm(0.8, 0.2 * math.sin(f), maw=0.6 + 0.2 * (f % 2), lie=0.7) for f in range(4)]
    dive = [slagworm(r, 0, maw=0.2) for r in (0.6, 0.35, 0.15)]
    hurt = [slagworm(0.8, 0.5, maw=0.4, eye="closed", lie=0.7)]
    death = [slagworm(0.7, 0, eye="x", lie=0.9, fade=f) for f in (0.0, 0.2, 0.45, 0.7, 0.9)]
    return [("burrow", burrow, 8, True), ("rumble", rumble, 12, True), ("erupt", erupt, 12, False),
            ("exposed", exposed, 6, True), ("dive", dive, 8, False), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Cinderpot (32x32): a walking clay kiln that lobs ember bombs
# ---------------------------------------------------------------------------

def cinderpot(phase=0.0, mode="walk", heat=0.0, recoil=0.0, bob=0.0, fade=0.0, eye="open"):
    p = Painter(32, 32)
    cx, cy = 15.0 - recoil, 19.0 + bob
    # stubby legs
    for i, x0 in enumerate((-4, 3)):
        ph = phase + 0.5 * i
        dx = (1.4 if mode == "walk" else 0) * math.cos(2 * math.pi * ph)
        lift = max(0.0, math.sin(2 * math.pi * ph)) * 1.2 if mode == "walk" else 0
        m = p.taper((cx + x0, cy + 7), (cx + x0 + dx, 30.0 - lift), 1.7, 1.4)
        p.seg(m, SHELL_R, top=0, bottom=0, back=1)
    # pot body (swells with heat)
    w = 8.0 + heat * 1.2
    body = p.ell(cx, cy, w, 8.5 + heat * 0.6)
    p.seg(body, CLAY_R, top=1, bottom=1, back=1,
          details=[(p.line((cx - w + 2, cy + 2), (cx + w - 2, cy + 2)), 3)])
    # iron bands + chimney mouth (aims up-forward)
    p.put(p.line((cx - w + 1, cy - 3), (cx + w - 1, cy - 3)) & body, IRON_R[3])
    neck = p.poly([(cx - 1, cy - 7), (cx + 4, cy - 8), (cx + 6 + recoil, cy - 12), (cx + 1 + recoil, cy - 12)])
    p.seg(neck, CLAY_R, top=1, bottom=0, back=1)
    mouth = p.ell(cx + 3.5 + recoil, cy - 12, 2.6, 1.2)
    p.put(mouth, EMBER_D)
    p.put(p.ell(cx + 3.5 + recoil, cy - 12, 1.6, 0.6), AMBER if heat > 0.3 else ORANGE)
    # glowing grate "face"
    for k in range(3):
        gx = cx + 1 + k * 2
        p.put(p.line((gx, cy - 1), (gx, cy + 3)) & body, CREAM if heat > 0.6 else (AMBER if heat > 0.2 else ORANGE))
    if eye == "x":
        p.put(p.line((cx + 1, cy - 1), (cx + 5, cy + 3)), INK)
    if heat > 0.4:      # heat shimmer sparks
        for k in range(2):
            p.put(p.px(cx + 2 + k * 3, cy - 15 - (k + int(heat * 3)) % 3), AMBER)
    if recoil > 0:      # puff of smoke
        p.put(p.ell(cx + 6 + recoil, cy - 15, 2.5, 2), MIST)
    _fade(p, fade, 25, ORANGE)
    return p


def cinderpot_frames():
    idle = [cinderpot(0, "idle", 0.1 * (f % 2), bob=0.5 * (f // 2)) for f in range(4)]
    walk = [cinderpot(i / 6, "walk", 0.1, bob=(i % 2) * 0.5) for i in range(6)]
    windup = [cinderpot(0, "idle", h) for h in (0.4, 0.7, 1.0)]
    attack = [cinderpot(0, "idle", 0.8, recoil=2), cinderpot(0, "idle", 0.5, recoil=1), cinderpot(0, "idle", 0.3)]
    hurt = [cinderpot(0, "idle", 0, bob=1)]
    death = [cinderpot(0, "idle", 0, eye="x", fade=f) for f in (0.0, 0.2, 0.45, 0.7, 0.9)]
    return [("idle", idle, 4, True), ("walk", walk, 8, True), ("windup", windup, 6, False),
            ("attack", attack, 10, False), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Sparkmite (16x16, centred): tiny glowing beetle
# ---------------------------------------------------------------------------

def sparkmite(flap=0.0, glow=0.5, stretch=0.0, fade=0.0):
    p = Painter(16, 16)
    cx, cy = 7.5, 8.0
    wing = p.ell(cx - 0.5, cy - 2.5 - flap * 1.5, 3.0, 1.4 + flap, -0.4)
    p.rgba[wing & (p.rgba[..., 3] == 0)] = (200, 220, 255, 255)
    body = p.ell(cx - stretch, cy, 3.0 + stretch, 2.2)
    p.seg(body, SHELL_R, top=1, bottom=1, back=1)
    tail = p.ell(cx - 2.2 - stretch, cy + 0.3, 1.8, 1.6)
    p.put(tail, AMBER if glow > 0.6 else ORANGE)
    p.put(p.px(cx - 2.5 - stretch, cy), CREAM if glow > 0.3 else AMBER)
    p.put(p.px(cx + 2 - stretch, cy - 1), WHITE)
    if stretch > 0:      # motion streak
        p.put(p.line((cx - 6 - stretch, cy), (cx - 4 - stretch, cy)) & p.rect(1, 1, 14, 14), AMBER)
    # keep 1 px clear of every edge
    p.rgba[0, :] = p.rgba[-1, :] = 0
    p.rgba[:, 0] = p.rgba[:, -1] = 0
    _fade(p, fade, 27, AMBER)
    return p


def sparkmite_frames():
    fly = [sparkmite(f, 0.4 + 0.2 * f) for f in (0.0, 0.6, 1.0, 0.6)]
    windup = [sparkmite(1.0, 1.0), sparkmite(0.2, 1.0)]
    dart = [sparkmite(0.0, 0.8, stretch=1.5), sparkmite(0.3, 0.8, stretch=1.5)]
    hurt = [sparkmite(0.5, 0.1)]
    death = [sparkmite(0.5, 0.5, fade=f) for f in (0.2, 0.5, 0.75, 0.9)]
    return [("fly", fly, 14, True), ("windup", windup, 12, True), ("dart", dart, 14, True),
            ("hurt", hurt, 1, False), ("death", death, 10, False)]


# ---------------------------------------------------------------------------
# Kilnwraith (64x64 boss): a masked fire spirit on a tail of flame
# ---------------------------------------------------------------------------

KW = 96   # Kilnwraith cell (boss scale: about twice a player's height with its crown)


def _kw_arms(p, cx, sh_y, top, arms, sway):
    for side in (-1, 1):
        sh = (cx + side * 16, sh_y + 3)
        if arms > 0.5:
            el = (cx + side * 24, sh_y - 6)
            hand = (cx + side * 22, top - 10 + sway)
        elif arms < -0.5:
            el = (cx - 20 + side * 3, sh_y + 8)
            hand = (cx - 32 + side * 3, sh_y + 16)
        else:
            el = (cx + side * 22, sh_y + 14)
            hand = (cx + side * 20 + (6 if side > 0 else 0) * arms, sh_y + 30 + sway)
        col = SOOT_R if side < 0 else SHELL_R
        m = p.taper(sh, el, 3.6, 2.8) | p.taper(el, hand, 2.8, 2.0)
        p.seg(m, col, top=1, bottom=0, back=1, outline_color=hx("0d080b"))
        p.put(p.px(el[0], el[1]), EMBER_R[3])
        claw = p.ell(hand[0], hand[1], 3.4, 3.0)
        p.seg(claw, IRON_R, top=1, bottom=1, back=1, outline_color=hx("0d080b"))
        for k in (-1, 0, 1):        # talons
            tip = (hand[0] + k * 2.5, hand[1] + (4 if arms <= 0.5 else -5))
            p.put(p.line((hand[0] + k * 1.5, hand[1]), tip), STEEL_L)
        if arms > 0.5:              # fire gathering in the claws
            p.put(p.ell(hand[0], hand[1] - 5, 3.0, 3.6), ORANGE)
            p.put(p.ell(hand[0], hand[1] - 5, 1.6, 2.0), CREAM)


def kilnwraith(pose="idle", f=0, lean=0.0, arms=0.0, fade=0.0, rise=0.0, mask="glow"):
    """A towering kiln spirit: a flame column for legs, a broad soot-iron mantle split by a
    molten core, long iron-clawed arms, a horned kiln-mask and a crown of fire.
    arms: 0 down, 1 raised (cast/roar), -1 swept back (dash); rise: crouch(-) / lift(+)."""
    p = Painter(KW, KW)
    cx = 46.0 + lean * 8
    base_y = 94.0
    top = 34.0 - rise * 6          # top of the hood
    flick = [0.0, 1.5, -0.8, 0.9, -1.5, 0.5][f % 6]
    sway = [0.0, 0.6, 1.0, 0.4, -0.4, -0.8][f % 6]
    # --- flame column (legs): two tongues twisting to the floor, hot core inside
    for side, ph in ((-1, 0.0), (1, 1.3)):
        x0 = cx + side * 6
        pts = [(x0 - 6, top + 34), (x0 + 6, top + 34),
               (x0 + 3 + flick * side, base_y - 14), (x0 + side * 1 - lean * 16, base_y),
               (x0 - 3 - flick * 0.5, base_y - 12)]
        tongue = p.poly(pts)
        p.seg(tongue, FLAME_R, top=0, bottom=0, back=1, outline_color=EMBER_D, details=[(tongue, 3)])
    core = p.poly([(cx - 6, top + 36), (cx + 6, top + 36), (cx + 2 + flick, base_y - 12), (cx - 2, base_y - 16)])
    p.put(core, AMBER)
    p.put(p.poly([(cx - 2, top + 38), (cx + 2, top + 38), (cx + flick * 0.5, base_y - 22)]), CREAM)
    sh_y = top + 14
    hem = top + 40
    if arms < -0.5:               # swept back: behind the mantle
        _kw_arms(p, cx, sh_y, top, arms, sway)
    # --- mantle: broad shoulders tapering to a tattered hem
    lw = lean * 4
    mantle = p.poly([(cx - 18, sh_y), (cx + 18, sh_y), (cx + 13 + lw, sh_y + 14), (cx + 10 + lw, hem - 2),
                     (cx + 8 + lw, hem + 6), (cx + 4 + lw, hem), (cx + 1 + lw, hem + 8), (cx - 3 + lw, hem + 1),
                     (cx - 6 + lw, hem + 7), (cx - 9 + lw, hem - 1), (cx - 12 + lw, sh_y + 14)])
    p.seg(mantle, SOOT_R, top=1, bottom=1, back=1, outline_color=hx("0d080b"),
          details=[(p.line((cx - 9, sh_y + 3), (cx - 11, hem - 1)), 2), (p.line((cx + 8, sh_y + 3), (cx + 10, hem - 2)), 4)])
    # pauldrons: riveted iron plates on the shoulders
    for side in (-1, 1):
        pl = p.ell(cx + side * 15, sh_y + 2, 7.0, 4.5)
        p.seg(pl, IRON_R, top=1, bottom=1, back=1, outline_color=hx("0d080b"))
        p.put(p.px(cx + side * 15, sh_y + 1), STEEL_L)
        p.put(p.px(cx + side * 12, sh_y + 3) | p.px(cx + side * 18, sh_y + 3), BRASS_R[5])
    # molten core: a split down the chest showing the fire inside, with glowing ribs
    split = p.poly([(cx - 3, sh_y + 4), (cx + 3, sh_y + 4), (cx + 5 + lean * 2, hem - 6), (cx - 4 + lean * 2, hem - 6)])
    p.put(split & mantle, EMBER_R[3])
    p.put(p.poly([(cx - 1, sh_y + 6), (cx + 1, sh_y + 6), (cx + 2 + lean * 2, hem - 9), (cx - 1 + lean * 2, hem - 9)])
          & mantle, AMBER)
    for k in range(4):
        y = sh_y + 8 + k * 5
        rib = (p.line((cx - 9, y + 1), (cx - 4, y)) | p.line((cx + 4, y), (cx + 9, y + 1))) & mantle
        p.put(rib, ORANGE if k % 2 else EMBER_R[3])
    if arms >= -0.5:
        _kw_arms(p, cx, sh_y, top, arms, sway)
    # --- hood, horned kiln-mask
    hood = p.ell(cx + 1, top + 6, 10.5, 10.0)
    p.seg(hood, SOOT_R, top=1, bottom=0, back=1, outline_color=hx("0d080b"))
    for side in (-1, 1):            # swept horns
        horn = p.taper((cx + side * 6, top + 1), (cx + side * 15, top - 9), 2.4, 0.6)
        p.seg(horn, IRON_R, top=1, bottom=0, back=1, outline_color=hx("0d080b"))
    m = p.ell(cx + 4, top + 7, 6.5, 7.0)
    p.seg(m, IRON_R, top=1, bottom=1, back=1, outline_color=hx("0d080b"))
    if mask == "glow":
        p.put(p.line((cx + 1, top + 5), (cx + 4, top + 6)) | p.line((cx + 6, top + 6), (cx + 9, top + 5)), AMBER)
        p.put(p.px(cx + 3, top + 6) | p.px(cx + 7, top + 6), CREAM)
        p.put(p.line((cx + 2, top + 10), (cx + 7, top + 10)), ORANGE)   # grate mouth
        p.put(p.px(cx + 3, top + 11) | p.px(cx + 5, top + 11) | p.px(cx + 7, top + 11), EMBER_R[3])
    elif mask == "x":
        p.put(p.line((cx + 2, top + 4), (cx + 7, top + 9)) | p.line((cx + 7, top + 4), (cx + 2, top + 9)), INK)
    else:
        p.put(p.line((cx + 1, top + 6), (cx + 9, top + 6)), RUST)
    # --- crown of fire: tall licking flames behind the horns
    for k in range(6):
        x = cx - 8 + k * 3.4
        h = 7 + ((f + k) % 3) * 2.5 + (3 if k in (2, 3) else 0)
        fl = p.poly([(x - 2.2, top - 1), (x + flick * 0.6 + sway * 0.4, top - 1 - h), (x + 2.2, top - 1)])
        p.put(fl & (p.rgba[..., 3] == 0), ORANGE if k % 2 else AMBER)
        p.put(p.poly([(x - 0.8, top - 1), (x + flick * 0.3, top - 1 - h * 0.5), (x + 0.8, top - 1)])
              & (p.rgba[..., 3] == 0), CREAM)
    if pose == "dash":      # streak behind
        for k in range(4):
            y = sh_y + k * 8
            p.put(p.line((cx - 44 + k * 3, y), (cx - 20, y)) & p.rect(1, 1, KW - 2, KW - 2), AMBER if k % 2 else ORANGE)
    if pose == "dive":
        for k in range(4):
            x = cx - 12 + k * 8
            p.put(p.line((x, top - 30), (x, top - 14)) & p.rect(1, 1, KW - 2, KW - 2), AMBER)
    p.rgba[0, :] = 0
    p.rgba[:, 0] = p.rgba[:, -1] = 0
    _fade(p, fade, 29, AMBER)
    return p


def kilnwraith_frames():
    idle = [kilnwraith("idle", f) for f in range(4)]
    run = [kilnwraith("run", f, lean=0.4) for f in range(6)]
    crouch = [kilnwraith("crouch", f, lean=-0.3, arms=-1, rise=-1.5) for f in range(3)]
    dash = [kilnwraith("dash", f, lean=1.0, arms=-1) for f in range(4)]
    rise_ = [kilnwraith("rise", f, arms=1, rise=1) for f in range(3)]
    dive = [kilnwraith("dive", f, arms=-1, rise=0.5) for f in range(3)]
    perch = [kilnwraith("perch", f, lean=-0.4, arms=1) for f in range(4)]
    cast = [kilnwraith("cast", f, arms=1) for f in range(4)]
    roar = [kilnwraith("roar", f, arms=1, rise=0.5) for f in range(4)]
    hurt = [kilnwraith("hurt", 0, lean=-0.5, mask="dim"), kilnwraith("hurt", 1, lean=-0.3, mask="dim")]
    death = [kilnwraith("death", f, arms=0, mask="x", fade=v) for f, v in enumerate((0.0, 0.15, 0.35, 0.55, 0.75, 0.9))]
    return [("idle", idle, 8, True), ("run", run, 12, True), ("crouch", crouch, 10, False),
            ("dash", dash, 14, True), ("rise", rise_, 10, False), ("dive", dive, 12, True),
            ("perch", perch, 8, True), ("cast", cast, 10, True), ("roar", roar, 8, True),
            ("hurt", hurt, 6, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Effects / projectiles
# ---------------------------------------------------------------------------

def _orb(r, core, rim, f, n=16):
    p = Painter(n, n)
    c = (n - 1) / 2
    o = p.ell(c + 0.5, c + 0.5, r + 0.6 * (f % 2), r + 0.6 * (f % 2))
    p.seg(o, rim, top=1, bottom=1, back=1, outline_color=EMBER_D)
    p.put(p.ell(c + 0.5, c + 0.5, r * 0.5, r * 0.5), core)
    p.put(p.px(c - 0.5, c - 0.5), WHITE)
    return p.rgba


def cinderpot_bomb_fx():
    fly = [_orb(3.6, AMBER, CLAY_R, f) for f in range(4)]
    burst = []
    for f in range(4):
        p = Painter(16, 16)
        r = 2 + f * 1.6
        ring = p.ell(8, 8, r, r) & ~p.ell(8, 8, max(0.1, r - 1.6), max(0.1, r - 1.6))
        p.put(ring, (239, 141, 60, 255 - f * 50))
        burst.append(p.rgba)
    return [("fly", fly), ("burst", burst)]


def kilnwraith_bolt_fx():
    fly = []
    for f in range(4):
        p = Painter(16, 16)
        head = p.ell(10, 8, 3.2, 2.6)
        trail = p.poly([(2, 8 - 1 - (f % 2)), (9, 6), (9, 10), (2, 8 + 1 + (f % 2))])
        p.put(trail, (239, 141, 60, 170))
        p.seg(head, FLAME_R, top=1, bottom=1, back=1, outline_color=EMBER_D)
        p.put(p.px(11, 7), WHITE)
        fly.append(p.rgba)
    burst = []
    for f in range(4):
        p = Painter(16, 16)
        for k in range(5):
            a = k * 2 * math.pi / 5 + f
            r = 2 + f * 1.5
            p.put(p.px(8 + r * math.cos(a), 8 + r * math.sin(a)), AMBER if k % 2 else ORANGE)
        burst.append(p.rgba)
    return [("fly", fly), ("burst", burst)]


def kilnwraith_flame_fx():
    rows = []
    for f in range(4):
        p = Painter(16, 16)
        fl = [0.0, 1.0, -0.6, 0.5][f]
        outer = p.poly([(2, 15.5), (5 + fl, 6), (8, 9), (11 - fl, 3 + f % 2), (14, 15.5)])
        p.seg(outer, FLAME_R, top=0, bottom=0, back=1, outline_color=EMBER_D, details=[(outer, 3)])
        p.put(p.poly([(5, 15.5), (8 + fl * 0.5, 9), (11, 15.5)]), AMBER)
        p.put(p.px(8, 13), CREAM)
        rows.append(p.rgba)
    return [("shockwave", rows)]


ENEMIES = {
    "anvilback": (anvilback_frames, [24, 47], "Anvilback", "shield-bearer"),
    "slagworm": (slagworm_frames, [24, 47], "Slagworm", "burrower"),
    "cinderpot": (cinderpot_frames, [16, 31], "Cinderpot", "mobile mortar (lobber)"),
    "sparkmite": (sparkmite_frames, [8, 8], "Sparkmite", "swarm flyer (anchor = body centre)"),
    "kilnwraith": (kilnwraith_frames, [48, 95], "Kilnwraith", "boss (agile)"),
}

FX = {
    "cinderpot_bomb": (cinderpot_bomb_fx, (16, 16), [8, 8],
                       {"fly": {"fps": 12, "loop": True}, "burst": {"fps": 14, "loop": False}}),
    "kilnwraith_bolt": (kilnwraith_bolt_fx, (16, 16), [8, 8],
                        {"fly": {"fps": 14, "loop": True}, "burst": {"fps": 14, "loop": False}}),
    "kilnwraith_flame": (kilnwraith_flame_fx, (16, 16), [8, 15],
                         {"shockwave": {"fps": 10, "loop": True}}),
}

META = {
    "anvilback": {"hitbox": [11, 23, 26, 24], "hp_tier": "mid", "contact_damage": True,
                  "behaviour": "walks behind a riveted slab that blocks side hits from the front; turns slowly; "
                               "windup (slab raised) -> bash (slab thrust) -> recover (slab lowered: guard down)",
                  "weak_point": "its back, or from above/below (pogo / up-slash)"},
    "slagworm": {"hitbox": [15, 25, 18, 22], "hp_tier": "mid", "contact_damage": True,
                 "behaviour": "burrow row = ash trail while under the floor (untouchable); rumble = telegraph mound; "
                              "erupt -> exposed (vulnerable) -> dive"},
    "cinderpot": {"hitbox": [7, 11, 18, 20], "hp_tier": "mid", "contact_damage": True,
                  "behaviour": "keeps its distance; windup (heats up) then attack fires cinderpot_bomb x3 in a spread",
                  "projectile": "cinderpot_bomb", "projectile_spawn": [20, 11]},
    "sparkmite": {"hitbox": [4, 4, 8, 8], "hp_tier": "minion", "contact_damage": True,
                  "behaviour": "circles its target with its group; windup (flash) then dart"},
    "kilnwraith": {"hitbox": [35, 55, 26, 40], "hp_tier": "boss", "contact_damage": True,
                   "behaviour": "agile boss: crouch->dash (leaves kilnwraith_flame), rise->dive (marked spot), "
                                "cast (kilnwraith_bolt fan), perch (wall, shoots down)",
                   "projectile": "kilnwraith_bolt", "projectile_spawn": [58, 67]},
}
