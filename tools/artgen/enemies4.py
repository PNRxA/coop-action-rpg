"""Galewell enemies (act 4): Galeshrike (anti-air raptor), Reelhook (grappler), Cairnwarden
(paired ward-bearer), Hushpiper (summoner) and its Hushmotes, and the Soughmother boss, plus
their projectile/effect sheets.

Same conventions as enemies.py - enemies3.py: square cells, facing right, feet on the bottom
row for ground kinds, full colour from the shared palette. The Galewell look: pale wind-worn
bone and slate, rose prayer-cloth streamers, and cold teal eyes/gills (which the glow overlay
keeps bright under the lighting), so they read against the pale chasm rock by value and shape
rather than by warm colour like the Cinderworks foes.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter, ramp
from palette import *  # noqa: F401,F403
from enemies2 import _fade

BONE_R = ramp(hx("2a2f3a"), hx("5a6270"), hx("9aa3ad"), hx("cfd6d8"), hx("f2f4ee"))
SLATE_R = ramp(hx("1a1e2a"), hx("2c3444"), hx("44506a"), hx("6a7a92"), hx("9aaac0"))
FEATHER_R = ramp(hx("23283a"), hx("3c4a60"), hx("6a8298"), hx("a8c4d0"), hx("e6f4f4"))
ROSE_R = ramp(hx("4a2433"), hx("8a3c52"), hx("c06478"), hx("e8a0ae"), hx("ffd8dc"))
DUSK_R = ramp(hx("161a26"), hx("252c3c"), hx("38445a"), hx("566a84"), hx("8aa0b8"))
OUT = hx("10131c")
EYE = AQUA
EYE_HI = hx("e8fffa")
WIND = (200, 240, 240, 255)


def _clip(p, m=1):
    p.rgba[:m, :] = 0
    p.rgba[-m:, :] = 0
    p.rgba[:, :m] = 0
    p.rgba[:, -m:] = 0


def _streaks(p, x0, x1, ys, col=WIND, bound=None):
    for y in ys:
        m = p.line((x0, y), (x1, y))
        if bound is not None:
            m &= bound
        p.put(m & (p.rgba[..., 3] == 0), col)


# ---------------------------------------------------------------------------
# Galeshrike (48x48, flyer): a lean wind raptor with streamer tail ribbons
# ---------------------------------------------------------------------------

def galeshrike(wing=0.0, sweep=0.0, tilt=0.0, eye="open", fade=0.0, streak=False, droop=0.0):
    """wing: -1 down .. 1 up; sweep: 0 spread .. 1 swept back (rake); droop: tired (recover)."""
    p = Painter(48, 48)
    cx, cy = 23.0, 20.0 + droop * 3
    # tail streamers (rose cloth): two long ribbons trailing behind
    for k, ph in enumerate((0.0, 1.6)):
        pts = []
        for i in range(7):
            t = i / 6
            x = cx - 6 - t * (14 + 6 * sweep)
            y = cy + 2 + k * 2 + math.sin(t * 4 + ph + wing) * (2.0 - sweep) + t * droop * 4
            pts.append((x, y))
        for a, b in zip(pts, pts[1:]):
            p.put(p.cap(a, b, 0.9) & p.rect(1, 1, 46, 46), ROSE_R[4] if k == 0 else ROSE_R[3])
    # far wing (behind the body, darker)
    def wing_poly(side_y, up, back, scale):
        # a long pointed wing: leading edge to the tip, a feathered (notched) trailing edge
        u = up * scale
        root = (cx + 4, cy - 2 + side_y * 0.3)
        tip = (cx - 10 - back * 10, cy - 1 - 15 * u + side_y)
        return p.poly([root, (cx - 1, cy - 3 - 7 * u + side_y * 0.5), tip,
                       (cx - 7 - back * 6, cy - 6 * u + 1 + side_y), (cx - 6 - back * 5, cy - 4 * u + 3 + side_y),
                       (cx - 3 - back * 3, cy - 2 * u + 2 + side_y), (cx - 2, cy + 2)])
    far = wing_poly(-1, wing * 0.7 + 0.3, sweep, 0.8)
    p.seg(far, DUSK_R, top=1, bottom=0, back=1, outline_color=OUT)
    # body: sleek teardrop
    body = p.ell(cx, cy, 9.0 + sweep * 2, 4.6, -0.12 * tilt)
    p.seg(body, FEATHER_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((cx - 7, cy + 1), (cx + 5, cy + 2)), 3)])
    # head + bone mask beak
    hx_, hy = cx + 8 + sweep * 2, cy - 2
    head = p.ell(hx_, hy, 4.2, 3.6)
    p.seg(head, FEATHER_R, top=1, bottom=1, back=1, outline_color=OUT)
    beak = p.poly([(hx_ + 2, hy - 2), (hx_ + 9 + sweep * 2, hy + 1), (hx_ + 2, hy + 2)])
    p.seg(beak, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    if eye == "open":
        p.put(p.px(hx_ + 1, hy - 1) | p.px(hx_ + 2, hy - 1), EYE)
        p.put(p.px(hx_ + 2, hy - 1), EYE_HI)
    elif eye == "x":
        p.put(p.line((hx_, hy - 2), (hx_ + 2, hy)), INK)
    else:
        p.put(p.line((hx_, hy - 1), (hx_ + 2, hy - 1)), INK)
    # near wing (in front), banded feathers with a pale edge
    near = wing_poly(2, wing, sweep, 1.0)
    p.seg(near, FEATHER_R, top=1, bottom=0, back=1, outline_color=OUT,
          details=[(p.line((cx - 2, cy - 1), (cx - 9 - sweep * 8, cy - 10 * wing + 2)), 3)])
    edge = near & ~R.erode(near)
    p.put(edge & (p.rgba[..., 3] > 0) & ~(R.dilate(near) & ~near), FEATHER_R[6])
    # talons
    for k in (-1, 1):
        p.put(p.line((cx + k * 2, cy + 4), (cx + k * 2 + 1, cy + 7 - sweep * 2)), BONE_R[3])
    if streak:
        _streaks(p, 2, cx - 10, (cy - 6, cy - 1, cy + 4, cy + 8))
    _clip(p)
    _fade(p, fade, 31, EYE)
    return p


def galeshrike_frames():
    glide = [galeshrike(w) for w in (0.2, 0.7, 1.0, 0.5, -0.2, -0.4)]
    windup = [galeshrike(1.0, 0.3, eye="open"), galeshrike(1.0, 0.6), galeshrike(0.8, 0.8)]
    rake = [galeshrike(0.1, 1.0, streak=True), galeshrike(-0.2, 1.0, streak=True)]
    recover = [galeshrike(w, droop=1.0) for w in (0.9, 0.2, -0.6, 0.0)]
    hurt = [galeshrike(-0.5, 0.2, eye="closed", droop=0.6)]
    death = [galeshrike(-0.8, 0.0, eye="x", droop=d, fade=f) for d, f in
             ((1.0, 0.0), (1.5, 0.2), (2.0, 0.45), (2.5, 0.7), (3.0, 0.9))]
    return [("glide", glide, 8, True), ("windup", windup, 8, False), ("rake", rake, 14, True),
            ("recover", recover, 6, True), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Reelhook (40x40, ground): a squat bone-plated line-thrower with a reel on its back
# ---------------------------------------------------------------------------

def reelhook(phase=0.0, mode="idle", arm=0.0, jaw=0.0, bob=0.0, eye="open", fade=0.0, lunge=0.0):
    """arm: 0 tucked, 1 cocked back (windup), 2 thrown forward (reel); jaw 0..1 open."""
    p = Painter(40, 40)
    cx, cy = 18.0 + lunge * 3, 29.0 + bob
    # four stubby legs
    for i, x0 in enumerate((-7, -2, 3, 8)):
        ph = phase + (0.5 if i % 2 else 0.0)
        dx = (1.5 if mode == "walk" else 0) * math.cos(2 * math.pi * ph)
        lift = max(0.0, math.sin(2 * math.pi * ph)) * 1.2 if mode == "walk" else 0
        m = p.taper((cx + x0, cy + 3), (cx + x0 + dx + 1, 39.0 - lift), 1.6, 1.0)
        p.seg(m, SLATE_R if i % 2 else BONE_R, top=0, bottom=0, back=1, outline_color=OUT)
    # body: low plated dome
    body = p.ell(cx, cy, 11.0, 7.5) & p.rect(0, 0, 39, cy + 5)
    p.seg(body, SLATE_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((cx - 8, cy - 2), (cx + 6, cy - 4)), 4)])
    for k, (px_, py_) in enumerate(((cx - 5, cy - 5), (cx + 3, cy - 6))):
        pl = p.ell(px_, py_, 4.2, 2.6)
        p.seg(pl & body, BONE_R, top=1, bottom=0, back=1, outline=False)
    # the reel: a drum of rose-wrapped line on its back
    rx, ry = cx - 5, cy - 9
    drum = p.ell(rx, ry, 4.5, 4.0)
    p.seg(drum, ROSE_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((rx - 3, ry), (rx + 3, ry)), 3), (p.line((rx - 3, ry + 2), (rx + 3, ry + 2)), 3)])
    p.put(p.px(rx, ry), BONE_R[6])
    # throwing arm with the hook
    sh = (cx + 5, cy - 5)
    if arm >= 1.5:
        hand = (cx + 17, cy - 9)
    elif arm >= 0.5:
        hand = (cx - 4, cy - 16)
    else:
        hand = (cx + 9, cy - 1)
    am = p.taper(sh, hand, 2.2, 1.6)
    p.seg(am, BONE_R, top=1, bottom=0, back=1, outline_color=OUT)
    hook = p.taper(hand, (hand[0] + 2, hand[1] - 3), 1.2, 0.6) | p.taper((hand[0] + 2, hand[1] - 3), (hand[0] - 1, hand[1] - 4), 0.8, 0.5)
    p.put(hook & p.rect(1, 1, 38, 38), STEEL_L)
    if arm >= 1.5:  # line stretching out from the reel
        p.put(p.line((rx + 3, ry), hand) & (p.rgba[..., 3] == 0), ROSE_R[5])
    # head with a wide jaw and teal eyes
    hx_, hy = cx + 11 + lunge * 2, cy - 1
    head = p.ell(hx_, hy, 5.5, 4.4)
    p.seg(head, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    if jaw > 0:
        mw = p.poly([(hx_ + 1, hy + 1), (hx_ + 7, hy - 1 - jaw * 2), (hx_ + 7, hy + 2 + jaw * 3)])
        p.put(mw, INK)
        for k in range(3):
            p.put(p.px(hx_ + 3 + k * 1.5, hy + 1 + jaw * 2), BONE_R[6])
    if eye == "open":
        p.put(p.px(hx_ + 1, hy - 2) | p.px(hx_ + 3, hy - 2), EYE)
        p.put(p.px(hx_ + 3, hy - 2), EYE_HI)
    elif eye == "x":
        p.put(p.line((hx_, hy - 3), (hx_ + 3, hy)), INK)
    else:
        p.put(p.line((hx_, hy - 2), (hx_ + 3, hy - 2)), INK)
    _clip(p)
    _fade(p, fade, 33, EYE)
    return p


def reelhook_frames():
    idle = [reelhook(0, "idle", bob=b) for b in (0, 0, 0.5, 0.5)]
    walk = [reelhook(i / 6, "walk", bob=(i % 2) * 0.5) for i in range(6)]
    windup = [reelhook(0, "idle", arm=1, bob=b) for b in (0, -0.5, -0.5)]
    reel = [reelhook(0, "idle", arm=2), reelhook(0, "idle", arm=2, bob=0.5)]
    snap_windup = [reelhook(0, "idle", jaw=j) for j in (0.4, 0.8, 1.0)]
    bite = [reelhook(0, "idle", jaw=1.0, lunge=1.0), reelhook(0, "idle", jaw=0.2, lunge=1.0)]
    recover = [reelhook(0, "idle", eye="closed", bob=1), reelhook(0, "idle", eye="closed", bob=0.5),
               reelhook(0, "idle")]
    hurt = [reelhook(0, "idle", eye="closed", bob=1, jaw=0.5)]
    death = [reelhook(0, "idle", eye="x", bob=1, fade=f) for f in (0.0, 0.2, 0.45, 0.7, 0.9)]
    return [("idle", idle, 4, True), ("walk", walk, 8, True), ("windup", windup, 6, False),
            ("reel", reel, 8, True), ("snap_windup", snap_windup, 10, False), ("bite", bite, 12, False),
            ("recover", recover, 5, False), ("hurt", hurt, 1, False), ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Cairnwarden (48x48, ground): a stacked-stone keeper behind a carved wind ward
# ---------------------------------------------------------------------------

def cairnwarden(phase=0.0, mode="idle", ward=0.0, bob=0.0, eye="open", fade=0.0, swirl=0):
    """ward: 0 held in front, 1 raised (windup), 2 thrust (shove), -1 lowered (recover)."""
    p = Painter(48, 48)
    cx = 22.0
    base = 47.0
    # two thick stone legs
    for i, x0 in enumerate((-4, 4)):
        ph = phase + 0.5 * i
        dx = (1.4 if mode == "walk" else 0) * math.cos(2 * math.pi * ph)
        lift = max(0.0, math.sin(2 * math.pi * ph)) * 1.2 if mode == "walk" else 0
        m = p.taper((cx + x0, base - 12 + bob), (cx + x0 + dx, base - lift), 3.0, 2.6)
        p.seg(m, SLATE_R, top=1, bottom=0, back=1, outline_color=OUT)
    # stacked cairn body: three stones, the middle one the widest
    stones = [(cx, base - 15 + bob, 9.5, 5.0), (cx - 1, base - 24 + bob, 8.5, 4.8), (cx + 1, base - 32 + bob, 6.5, 4.4)]
    for k, (sx, sy, rx, ry) in enumerate(stones):
        st = p.ell(sx, sy, rx, ry)
        p.seg(st, BONE_R if k % 2 == 0 else SLATE_R, top=1, bottom=1, back=1, outline_color=OUT,
              details=[(p.line((sx - rx + 2, sy + 1), (sx + rx - 3, sy + 2)), 3)])
    # rose prayer-cloth sash, fluttering behind
    flick = [0, 1, 0, -1][swirl % 4]
    sash = p.poly([(cx - 7, base - 27 + bob), (cx - 11, base - 25 + bob), (cx - 13 + flick, base - 14 + bob),
                   (cx - 10 + flick, base - 16 + bob), (cx - 9, base - 11 + bob), (cx - 6, base - 22 + bob)])
    p.seg(sash, ROSE_R, top=1, bottom=0, back=1, outline_color=OUT)
    # masked head stone with a teal slit
    hx_, hy = cx + 2, base - 38 + bob
    head = p.ell(hx_, hy, 4.6, 4.0)
    p.seg(head, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    if eye == "open":
        p.put(p.line((hx_ + 1, hy), (hx_ + 4, hy)), EYE)
        p.put(p.px(hx_ + 3, hy), EYE_HI)
    elif eye == "x":
        p.put(p.line((hx_, hy - 2), (hx_ + 3, hy + 1)), INK)
    else:
        p.put(p.line((hx_ + 1, hy), (hx_ + 4, hy)), INK)
    # the ward: a round carved stone disc with a glowing spiral
    if ward >= 0:
        wx = cx + 12 + (4 if ward == 2 else 0) - (2 if ward == 1 else 0)
        wy = base - 22 - (7 if ward == 1 else 0) + bob
        rr = 8.0
    else:
        wx, wy, rr = cx + 12, base - 8, 7.0
    disc = p.ell(wx, wy, rr * 0.55, rr)
    p.seg(disc, SLATE_R, top=1, bottom=1, back=1, front=1, outline_color=OUT)
    rim = disc & ~R.erode(disc)
    p.put(rim & ~(R.dilate(disc) & ~disc), BONE_R[5])
    glow = EYE if ward != -1 else TEAL
    for k in range(10):
        a = k * 0.7 + swirl * 0.6
        r = 1.0 + k * 0.6
        p.put(p.px(wx + math.cos(a) * r * 0.5, wy + math.sin(a) * r) & disc, glow)
    if ward == 2:   # gust leaving the ward
        _streaks(p, wx + 4, 46, (wy - 6, wy - 1, wy + 4, wy + 9))
    elif ward == 1:  # gathering
        for k in range(4):
            a = swirl + k * 1.6
            p.put(p.px(wx + 6 + math.cos(a) * 4, wy + math.sin(a) * 6) & p.rect(1, 1, 46, 46), WIND)
    _clip(p)
    _fade(p, fade, 35, EYE)
    return p


def cairnwarden_frames():
    idle = [cairnwarden(0, "idle", bob=b, swirl=k) for k, b in enumerate((0, 0, 0.5, 0.5))]
    walk = [cairnwarden(i / 6, "walk", bob=(i % 2) * 0.5, swirl=i) for i in range(6)]
    windup = [cairnwarden(0, "idle", 1, bob=b, swirl=k * 2) for k, b in enumerate((0, -0.5, -1))]
    shove = [cairnwarden(0, "idle", 2, swirl=1), cairnwarden(0, "idle", 2, bob=0.5, swirl=3)]
    recover = [cairnwarden(0, "idle", -1, eye="closed"), cairnwarden(0, "idle", -1, eye="closed", bob=0.5),
               cairnwarden(0, "idle", -1)]
    hurt = [cairnwarden(0, "idle", 0, eye="closed", bob=1)]
    death = [cairnwarden(0, "idle", -1, eye="x", bob=1, fade=f) for f in (0.0, 0.2, 0.45, 0.7, 0.9)]
    return [("idle", idle, 4, True), ("walk", walk, 6, True), ("windup", windup, 6, False),
            ("shove", shove, 10, False), ("recover", recover, 4, False), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Hushpiper (40x40, ground): a gaunt hooded piper in rose rags
# ---------------------------------------------------------------------------

def hushpiper(phase=0.0, mode="idle", pipe=0.0, bob=0.0, eye="open", fade=0.0, notes=0):
    """pipe: 0 held low, 1 raised to play, 2 slammed down (hush)."""
    p = Painter(40, 40)
    cx = 18.0
    base = 39.0
    # thin legs under the robe
    for i, x0 in enumerate((-2, 3)):
        ph = phase + 0.5 * i
        dx = (1.3 if mode == "walk" else 0) * math.cos(2 * math.pi * ph)
        m = p.taper((cx + x0, base - 9 + bob), (cx + x0 + dx, base), 1.2, 1.0)
        p.seg(m, DUSK_R, top=0, bottom=0, back=1, outline_color=OUT)
    # robe: a tall tattered triangle
    sway = [0, 1, 0, -1][notes % 4] if mode != "walk" else [0, 1, 1, 0, -1, -1][int(phase * 6) % 6]
    robe = p.poly([(cx - 3, base - 26 + bob), (cx + 4, base - 26 + bob), (cx + 8 + sway, base - 6),
                   (cx + 5, base - 8), (cx + 2, base - 5), (cx - 1, base - 8), (cx - 4, base - 5),
                   (cx - 7 + sway, base - 7)])
    p.seg(robe, ROSE_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.line((cx, base - 24 + bob), (cx + 1, base - 7)), 3)])
    # hood with a bone mask and teal eyes
    hx_, hy = cx + 1, base - 29 + bob
    hood = p.ell(hx_, hy, 5.0, 5.2)
    p.seg(hood, DUSK_R, top=1, bottom=0, back=1, outline_color=OUT)
    mask = p.ell(hx_ + 2, hy + 1, 3.0, 3.4)
    p.seg(mask, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    if eye == "open":
        p.put(p.px(hx_ + 2, hy) | p.px(hx_ + 4, hy), EYE)
    elif eye == "x":
        p.put(p.line((hx_ + 1, hy - 1), (hx_ + 4, hy + 2)), INK)
    else:
        p.put(p.line((hx_ + 1, hy), (hx_ + 4, hy)), INK)
    # the bone pipe
    if pipe >= 1.5:
        a, b = (cx + 4, base - 18), (cx + 12, base - 2)
    elif pipe >= 0.5:
        a, b = (hx_ + 4, hy + 3), (hx_ + 16, hy - 3)
    else:
        a, b = (cx + 4, base - 18), (cx + 13, base - 12)
    pm = p.taper(a, b, 1.4, 1.1)
    p.seg(pm, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    for k in range(3):
        t = 0.35 + k * 0.2
        p.put(p.px(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t), INK)
    # hand
    p.put(p.ell(a[0] + 1, a[1] + 1, 1.4, 1.4), BONE_R[3])
    if pipe >= 0.5 and pipe < 1.5:   # notes drifting out (teal, so they glow)
        for k in range(3):
            nx = b[0] + 2 + k * 3
            ny = b[1] - 3 - ((notes + k * 2) % 6)
            p.put(p.ell(nx, ny, 1.0, 1.0) & p.rect(1, 1, 38, 38), EYE if k % 2 == 0 else EYE_HI)
    if pipe >= 1.5:   # hush ring
        ring = p.ell(b[0], b[1] - 1, 6 + notes, 2.5) & ~p.ell(b[0], b[1] - 1, 5 + notes, 1.5)
        p.put(ring & p.rect(1, 1, 38, 38) & (p.rgba[..., 3] == 0), WIND)
    _clip(p)
    _fade(p, fade, 37, EYE)
    return p


def hushpiper_frames():
    idle = [hushpiper(0, "idle", bob=b, notes=k) for k, b in enumerate((0, 0, 0.5, 0.5))]
    walk = [hushpiper(i / 6, "walk", bob=(i % 2) * 0.5) for i in range(6)]
    play = [hushpiper(0, "idle", 1, notes=k) for k in range(4)]
    hush = [hushpiper(0, "idle", 2, notes=k) for k in (0, 2, 4)]
    recover = [hushpiper(0, "idle", 0, eye="closed", bob=1), hushpiper(0, "idle", 0, bob=0.5)]
    hurt = [hushpiper(0, "idle", 0, eye="closed", bob=1)]
    death = [hushpiper(0, "idle", 0, eye="x", bob=1, fade=f) for f in (0.0, 0.2, 0.45, 0.7, 0.9)]
    return [("idle", idle, 4, True), ("walk", walk, 7, True), ("play", play, 8, True),
            ("hush", hush, 10, False), ("recover", recover, 4, False), ("hurt", hurt, 1, False),
            ("death", death, 8, False)]


# ---------------------------------------------------------------------------
# Hushmote (16x16, centred): a pale wisp called by the piper
# ---------------------------------------------------------------------------

def hushmote(f=0, stretch=0.0, fade=0.0, bright=0.5):
    p = Painter(16, 16)
    cx, cy = 8.0 + stretch * 0.5, 8.0
    tail = p.poly([(cx - 1, cy - 2), (cx - 6 - stretch * 2, cy - 1 + (f % 2)), (cx - 4 - stretch, cy + 2), (cx - 1, cy + 2)])
    p.put(tail, BONE_R[4])
    body = p.ell(cx, cy, 3.2 + stretch * 0.5, 3.0)
    p.seg(body, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.px(cx + 1, cy - 1), EYE if bright < 0.8 else EYE_HI)
    p.put(p.px(cx - 1, cy - 1), EYE)
    if stretch > 0:
        _streaks(p, 1, cx - 5, (cy - 1, cy + 1))
    _clip(p)
    _fade(p, fade, 39, EYE)
    return p


def hushmote_frames():
    fly = [hushmote(f) for f in range(4)]
    windup = [hushmote(0, bright=1.0), hushmote(1, bright=1.0)]
    dart = [hushmote(0, 1.5), hushmote(1, 1.5)]
    hurt = [hushmote(0, bright=0.0)]
    death = [hushmote(0, fade=f) for f in (0.2, 0.5, 0.75, 0.9)]
    return [("fly", fly, 12, True), ("windup", windup, 12, True), ("dart", dart, 14, True),
            ("hurt", hurt, 1, False), ("death", death, 10, False)]


# ---------------------------------------------------------------------------
# The Soughmother (160x160 boss): a vast wind-ray that swallowed a procession's lanterns
# ---------------------------------------------------------------------------
#
# Side view, facing right. Back to front: the whip tail (rose streamers, a caged tail lamp),
# the far wing, the lantern pods hanging on cords from her belly, the body (bone dorsal plates,
# a ribbed belly with the swallowed lamplight showing through its windows, teal gill slits),
# the head (curled cephalic lobes, a wide baleen mouth), the near wing (bone spars, a pale
# leading edge, rose markings, prayer-cloth strips hanging from the spar ends).
#
# Three phases read at a glance: 1 whole and calm (lamplight a low ember glow); 2 torn
# (holes in both wings, a cracked back leaking light, brighter windows, a pod gone); 3 the
# roof gives (wings shredded to the spars, the belly split open on a blazing core, streamers
# burning at the tips, bone shards orbiting her). Every attack has its own telegraph row:
# bank (swoop), draw (inhale), rear (squall), gather (lances / summon / shards).

SM = 160
LAMP_R = ramp(hx("6a2a1a"), hx("b0552a"), ORANGE, AMBER, CREAM)
CORE_R = ramp(ORANGE, AMBER, CREAM, hx("fff6d8"), WHITE)
BURN = (ORANGE, AMBER, CREAM)


def _wing_geom(cx, cy, lift, far, bank, rest):
    """Shoulder, tip and the trailing-edge points of a wing (side view)."""
    sx, sy = (cx + 4 - (12 if far else 0), cy - 9 - (2 if far else 0) + rest * 4)
    length = (64 if far else 72) * (1 - rest * 0.35)
    a = math.pi - lift * 1.15 - bank * 0.25
    tip = (sx + length * math.cos(a) - bank * 6, sy - length * math.sin(a) * (0.92 if far else 1.0))
    root = (cx - 34 - (8 if far else 0), cy + 1 + rest * 3)
    return (sx, sy), tip, root


def _wing(p, cx, cy, lift, far, bank, rest, f, phase, fade_cloth=0.0):
    """Draws one wing; returns its membrane mask (for later masking)."""
    (sx, sy), tip, root = _wing_geom(cx, cy, lift, far, bank, rest)
    front = (sx + 18, sy + 3)
    up = 1 if tip[1] < sy else -1
    pts = []
    for i in range(9):                   # leading edge, bowed outward
        t = i / 8
        x = front[0] + (tip[0] - front[0]) * t
        y = front[1] + (tip[1] - front[1]) * t
        bow = math.sin(t * math.pi) * 8
        pts.append((x - bow * 0.35 * up, y - bow * 0.75 * up))
    ends = []
    n = 4                                # spar ends on the trailing edge
    for i in range(1, 25):               # trailing edge: scallops sagging between spars
        t = i / 24
        x = tip[0] + (root[0] - tip[0]) * t
        y = tip[1] + (root[1] - tip[1]) * t
        k = t * n
        sag = math.sin(math.pi * (k - int(k))) * (5.0 + (3.0 if phase >= 3 else 0.0)) * (1 - t * 0.5)
        dx, dy = sx - x, sy - y
        d = math.hypot(dx, dy) or 1
        if phase >= 3:                   # ragged: jagged cuts into the edge
            sag += 3.0 * R.hash01(i, int(far), 77)
        pts.append((x + dx / d * sag, y + dy / d * sag))
        if abs(k - round(k)) < 1e-6 and 0 < round(k) < n:
            ends.append((x, y))
    clip = p.rect(1, 1, SM - 2, SM - 2)
    mem = p.poly(pts) & clip
    # tears: phase 2 a few holes, phase 3 most of the membrane gone between the spars
    holes = np.zeros_like(mem)
    if phase >= 2:
        spots = [(0.6, 0.25, 4.6), (0.5, 0.6, 4.2), (0.78, 0.8, 3.4)] if phase == 2 else \
                [(0.5, 0.2, 7.5), (0.5, 0.55, 8.0), (0.75, 0.38, 6.0), (0.3, 0.4, 5.0), (0.78, 0.8, 5.5)]
        for j, (u, v, r) in enumerate(spots):
            # u along the shoulder->edge direction, v across from leading edge to root
            ex = tip[0] + (root[0] - tip[0]) * v
            ey = tip[1] + (root[1] - tip[1]) * v
            hx_, hy_ = sx + (ex - sx) * u, sy + (ey - sy) * u
            holes |= p.ell(hx_ + (j % 2), hy_, r, r * 0.8)
    mem_t = mem & ~holes
    ramp_ = DUSK_R if far else FEATHER_R
    p.seg(mem_t, ramp_, top=1, bottom=1, back=1, outline_color=OUT)
    if not far:
        edge_pts = pts[:9]
        lead = np.zeros_like(mem)
        for a_, b_ in zip(edge_pts, edge_pts[1:]):
            lead |= p.cap(a_, b_, 1.2)
        p.put(lead & mem_t & R.erode(mem | ~mem) , FEATHER_R[6])
        # rose spots near the leading edge (a ray's markings)
        for k in range(4):
            t = 0.22 + k * 0.17
            x = front[0] + (tip[0] - front[0]) * t
            y = front[1] + (tip[1] - front[1]) * t
            p.put(p.ell(x - 4 * up * 0, y + 5 * up, 1.7, 1.3) & mem_t, ROSE_R[4] if phase < 3 else ROSE_R[3])
    # bone spars over the membrane (they stay when it tears)
    spar_r = BONE_R if not far else ramp(BONE_R[2], BONE_R[3], BONE_R[3], BONE_R[4], BONE_R[4])
    spars = p.taper((sx, sy), tip, 2.2, 0.8)
    for e in ends:
        spars |= p.taper((sx + 2, sy + 1), e, 1.8, 0.7)
    p.seg(spars & clip, spar_r, top=1, bottom=0, back=1, outline_color=OUT)
    # prayer-cloth strips from the spar ends (and the tip): they flutter back
    for j, e in enumerate([tip] + ends):
        if phase >= 3 and j == 2:
            continue
        ln = 7 + (j * 3) % 5
        cpts = []
        for i in range(ln):
            cpts.append((e[0] - i * 0.9, e[1] + i * 1.0 + math.sin(i * 0.8 + f * 1.3 + j) * 1.2))
        for i, (a_, b_) in enumerate(zip(cpts, cpts[1:])):
            col = ROSE_R[5] if i % 3 else ROSE_R[4]
            if far:
                col = ROSE_R[3]
            if phase >= 3 and i >= len(cpts) - 3:
                col = BURN[min(2, i - (len(cpts) - 3))]
            m = p.cap(a_, b_, 0.9) & clip & (p.rgba[..., 3] == 0) if far else p.cap(a_, b_, 0.9) & clip
            p.put(m, col)
    return mem


def _pods(p, cx, cy, f, phase, rest, lit):
    """Lantern pods hanging from the belly on cords (on the floor when resting)."""
    clip = p.rect(1, 1, SM - 2, SM - 2)
    for k, (dx, ln) in enumerate(((-20, 12), (-4, 16), (12, 10))):
        if phase >= 2 and k == 2:
            continue                       # one pod torn off
        top = (cx + dx, cy + 12)
        sway = math.sin(f * 0.9 + k * 1.7) * 2.5 * (1 - rest)
        bot = (top[0] + sway, top[1] + ln * (1 - rest * 0.6))
        p.put(p.line(top, bot) & clip, DUSK_R[3])
        pod = p.ell(bot[0], bot[1] + 3, 3.0, 3.8)
        p.seg(pod & clip, LAMP_R if lit < 0.5 else CORE_R, top=1, bottom=1, back=1, outline_color=OUT)
        # cage ribs over the pod
        p.put((p.line((bot[0] - 3, bot[1] + 3), (bot[0] + 3, bot[1] + 3)) |
               p.line((bot[0], bot[1]), (bot[0], bot[1] + 6))) & pod, BONE_R[3])
        p.put(p.px(bot[0] - 1, bot[1] + 2), CREAM if lit > 0.2 else AMBER)


def soughmother(pose="glide", f=0, wing=0.0, bank=0.0, mouth=0.0, gills=0.5, fade=0.0, eye="open",
                rest=0.0, phase=1, lit=None, sink=0.0, gather=0.0, burst=0.0):
    """wing: -1 down .. 1 up; bank: -1..1 tilt; mouth 0..1 open; rest: 1 = folded on the floor;
    phase 1..3 (the fight's damage states); lit: lamplight 0..1 (default by phase); sink: px
    lower (draw / rear); gather: light drawn to the head lobes (cast telegraph); burst: the
    belly breaking open (death)."""
    p = Painter(SM, SM)
    lit = (0.15, 0.5, 1.0)[phase - 1] if lit is None else lit
    cx = 72.0
    cy = 86.0 + rest * 8 + sink
    lift = wing * (1 - rest)
    clip = p.rect(1, 1, SM - 2, SM - 2)
    # whip tail, behind everything: bone knots, rose streamers, a caged lamp at the tip
    pts = []
    for i in range(14):
        t = i / 13
        x = cx - 36 - t * 50
        y = cy + 3 + math.sin(t * 5 + f * 0.9) * (3 + t * 5) * (1 - rest * 0.7) + rest * t * 12
        pts.append((x, y))
    tail = np.zeros((SM, SM), bool)
    for i, (a_, b_) in enumerate(zip(pts, pts[1:])):
        tail |= p.cap(a_, b_, 3.0 - i * 0.18)
    p.seg(tail & clip, DUSK_R, top=1, bottom=1, back=1, outline_color=OUT,
          details=[(p.ell(*pts[k], 1.6, 1.6), 5) for k in (2, 5, 8, 11)])
    for k in (3, 6, 9):
        x, y = pts[k]
        rib = p.poly([(x, y), (x - 7, y + 7 + (f + k) % 3), (x - 3, y + 9), (x + 2, y + 2)])
        p.seg(rib & clip, ROSE_R, top=1, bottom=0, back=1, outline_color=OUT)
        if phase >= 3:
            p.put(p.px(x - 6, y + 8 + (f + k) % 3) | p.px(x - 3, y + 8), AMBER)
    tx, ty = pts[-1]
    cage = p.ell(tx - 1, ty + 3, 2.6, 3.2)
    p.seg(cage & clip, LAMP_R if lit < 0.5 else CORE_R, outline_color=OUT)
    # the far wing
    _wing(p, cx, cy, lift * 0.94, True, bank, rest, f, phase)
    # lantern pods hang between the far wing and the body
    _pods(p, cx, cy, f, phase, rest, lit)
    # body: a broad flat disc with a heavy belly
    body = p.ell(cx, cy, 46, 13 - rest * 2, -0.06 * bank) | p.ell(cx - 4, cy + 5, 36, 10 - rest * 2)
    body &= clip
    crack = p.line((cx - 30, cy - 4), (cx - 18, cy - 8)) | p.line((cx - 18, cy - 8), (cx - 8, cy - 5)) | \
        p.line((cx - 8, cy - 5), (cx + 4, cy - 9))
    det = [(p.line((cx - 28, cy - 4), (cx + 26, cy - 7)), 5)]
    p.seg(body, SLATE_R, top=1, bottom=1, back=1, outline_color=OUT, details=det)
    belly = p.ell(cx - 2, cy + 8, 38, 6) & body
    p.seg(belly, BONE_R, top=1, bottom=0, back=1, outline=False)
    # ribbed windows: the swallowed lamplight shows through the belly
    glow_col = CORE_R if lit >= 0.5 else LAMP_R
    for k in range(5):
        wx = cx - 26 + k * 11
        win = p.ell(wx, cy + 5, 3.6 + lit * 1.2, 2.6 + lit) & body
        p.seg(win, glow_col, top=1, bottom=0, back=1, outline_color=OUT)
        p.put(p.line((wx, cy + 2), (wx, cy + 9)) & win, BONE_R[3])
    # phase 2+: the back cracks and leaks light; phase 3: the belly splits on a blazing core
    if phase >= 2:
        wide = crack | R.dilate(crack)
        p.put(wide & body, SLATE_R[2])
        p.put(crack & body, AMBER if phase == 2 else CREAM)
        p.put(p.px(cx - 18, cy - 7) & body, CREAM)
        # a second crack down the flank toward the belly windows
        c2 = p.line((cx + 8, cy - 9), (cx + 12, cy - 2)) | p.line((cx + 12, cy - 2), (cx + 9, cy + 3))
        p.put((c2 | R.dilate(c2)) & body, SLATE_R[2])
        p.put(c2 & body, AMBER if phase == 2 else CREAM)
    if phase >= 3 or burst > 0:
        b = max(burst, 0.6 if phase >= 3 else 0.0)
        core = p.ell(cx - 6, cy + 4, 14 + b * 10, 3 + b * 4) & body
        p.seg(core, CORE_R, top=1, bottom=1, back=1, outline=False)
        for k in range(5):           # jagged edges of the split
            x = cx - 18 + k * 6
            p.put(p.line((x, cy + 1), (x + 2, cy + 4 + (k % 2) * 2)) & body, SLATE_R[2])
    # dorsal bone plates, worn by the wind
    for k in range(6):
        rx = cx - 30 + k * 10
        if phase >= 3 and k in (1, 4):
            continue                   # shed in the last phase
        plate = p.poly([(rx - 3, cy - 11), (rx + 1, cy - 17 - (k % 2) * 2), (rx + 4, cy - 11)]) & clip
        p.seg(plate, BONE_R, top=1, bottom=0, back=1, outline_color=OUT)
    # gill slits behind the head (bright while inhaling)
    gc = EYE_HI if gills > 0.8 else (EYE if gills > 0.3 else TEAL)
    for k in range(5):
        gx = cx + 22 + k * 3
        arc = p.line((gx, cy - 3 + (k % 2)), (gx - 1, cy + 4)) & body
        p.put(arc, gc)
        if gills > 0.8:
            p.put(p.line((gx + 1, cy - 2), (gx, cy + 4)) & body, EYE)
    # head: broad and blunt, with the lamplight deep in the mouth
    mx, my = cx + 46, cy
    head = p.ell(mx - 4, my - 1, 11, 10 - rest * 2) | p.ell(mx - 1, my + 5, 9, 4 + mouth * 2)
    p.seg(head & clip, SLATE_R, top=1, bottom=1, back=1, outline_color=OUT)
    # cephalic lobes: two curls forward of the head (they spread when roaring / gathering)
    for s_ in (-1, 1):
        spread = mouth * 3 + gather * 2
        a0 = (mx - 2, my - 5 + s_ * 3)
        a1 = (mx + 9, my - 9 + s_ * (7 + spread))
        a2 = (mx + 12, my - 4 + s_ * (6 + spread))
        lobe = p.taper(a0, a1, 3.2, 2.0) | p.taper(a1, a2, 2.0, 1.0)
        p.seg(lobe & clip, FEATHER_R, top=1, bottom=1, back=1, outline_color=OUT)
        if gather > 0:
            p.put(p.ell(*a2, 1.0 + gather * 1.5, 1.0 + gather * 1.5) & clip, CREAM if gather > 0.5 else AMBER)
    if mouth > 0:
        m = p.ell(mx + 4, my + 2, 2.5 + mouth * 3, 1.2 + mouth * 4.5) & clip
        p.put(m, INK)
        p.put(p.ell(mx + 3, my + 2, 1.2 + mouth * 2, 0.6 + mouth * 2.5) & m, AMBER)
        p.put(p.ell(mx + 2, my + 2, 0.6 + mouth, 0.4 + mouth * 1.2) & m, CREAM)
        for k in range(3):            # baleen slats
            p.put(p.line((mx + 3 + k * 2, my - 1 - mouth * 3), (mx + 3 + k * 2, my + 1 - mouth * 2)) & m, BONE_R[4])
        if mouth > 0.7:   # air rushing in
            _streaks(p, mx + 12, SM - 4, (my - 10, my - 3, my + 4, my + 11), bound=clip)
    else:
        p.put(p.line((mx + 1, my + 3), (mx + 7, my + 3)), INK)
        p.put(p.px(mx + 4, my + 3), AMBER)
    ex_, ey_ = mx - 6, my - 4
    if eye == "open":
        p.put(p.ell(ex_, ey_, 1.6, 1.2), EYE)
        p.put(p.px(ex_ + 1, ey_ - 1), EYE_HI)
        if phase >= 3:
            p.put(p.line((ex_ + 2, ey_), (ex_ + 5, ey_ - 1)) & clip, EYE)   # blazing trail
    elif eye == "x":
        p.put(p.line((ex_ - 2, ey_ - 2), (ex_ + 2, ey_ + 2)) | p.line((ex_ - 2, ey_ + 2), (ex_ + 2, ey_ - 2)), INK)
    else:
        p.put(p.line((ex_ - 2, ey_), (ex_ + 2, ey_)), INK)
    # the near wing over the body
    _wing(p, cx, cy, lift, False, bank, rest, f, phase)
    # pose effects
    if pose == "swoop":
        _streaks(p, 4, cx - 44, (cy - 22, cy - 10, cy + 4, cy + 16), bound=clip)
    if pose == "beat":
        for k in range(5):
            x = cx - 30 + k * 15
            p.put(p.line((x, SM - 12), (x + 6, SM - 12)) & (p.rgba[..., 3] == 0), WIND)
    if pose == "rear":                  # wind gathering under the raised wings
        for k in range(3):
            r = 10 + k * 7 + f * 2
            arc = p.ell(cx - 12, cy + 26, r, r * 0.3) & ~p.ell(cx - 12, cy + 25, r - 1.5, r * 0.3 - 1)
            p.put(arc & (p.rgba[..., 3] == 0) & clip & p.rect(0, cy + 22, SM, SM), WIND)
    if pose == "draw":                  # air beginning to bend toward the mouth
        for k in range(f + 1):
            y = my - 9 + k * 6
            p.put(p.line((mx + 16 + k * 3, y), (mx + 24 + k * 3, y + 1)) & (p.rgba[..., 3] == 0) & clip, WIND)
    if pose in ("gather", "cast") and gather > 0:
        # motes spiralling in to the lobes
        for k in range(6):
            a = k * math.pi / 3 + f * 0.5
            r = 18 * (1 - gather) + 6
            p.put(p.px(mx + 8 + r * math.cos(a), my - 2 + r * math.sin(a) * 0.7) & (p.rgba[..., 3] == 0) & clip,
                  AMBER if k % 2 else EYE)
    if phase >= 3 and pose not in ("death", "rest"):
        # bone shards orbiting her (the roof gives)
        for k in range(4):
            a = k * math.pi / 2 + f * 0.6
            x, y = cx - 6 + 52 * math.cos(a), cy - 6 + 20 * math.sin(a)
            shard = p.poly([(x - 2, y + 1), (x, y - 2), (x + 2, y), (x, y + 2)]) & clip
            p.seg(shard & (p.rgba[..., 3] == 0), BONE_R, outline_color=OUT)
    if burst > 0:
        # light bursting out of the split belly
        for k in range(8):
            a = -math.pi * (0.1 + 0.8 * k / 7)
            r0, r1 = 6 + burst * 6, 14 + burst * 22
            a_ = (cx - 6 + r0 * math.cos(a) * 1.6, cy + 4 + r0 * math.sin(a))
            b_ = (cx - 6 + r1 * math.cos(a) * 1.6, cy + 4 + r1 * math.sin(a))
            p.put(p.line(a_, b_) & clip & (p.rgba[..., 3] == 0), CREAM if k % 2 else AMBER)
    _clip(p)
    _fade(p, fade, 41, AMBER)
    return p


SOUGH_ROWS = ("glide", "bank", "swoop", "draw", "inhale", "rear", "beat", "gather", "cast", "hurt")


def _sough_phase(ph):
    """Every fighting row of one phase (row names get `_2` / `_3` after phase 1)."""
    w6 = [0.2, 0.7, 1.0, 0.6, -0.2, -0.5]
    sm = lambda pose, f, w, **k: soughmother(pose, f, w, phase=ph, **k)  # noqa: E731
    rows = {
        "glide": [sm("glide", f, w6[f]) for f in range(6)],
        # telegraphs: each attack's windup has its own row (held on the last frame)
        "bank": [sm("bank", f, 0.9, bank=-0.6 - 0.15 * f) for f in range(3)],
        "swoop": [sm("swoop", f, -0.6 + 0.2 * (f % 2), bank=0.4) for f in range(4)],
        "draw": [sm("draw", f, 0.5 - 0.25 * f, mouth=0.15 + 0.15 * f, gills=0.6 + 0.2 * f, sink=2 + 2 * f)
                 for f in range(3)],
        "inhale": [sm("inhale", f, 0.3 * (f % 2), mouth=0.6 + 0.13 * f, gills=1.0, sink=6) for f in range(4)],
        "rear": [sm("rear", f, 0.85 + 0.15 * min(f, 1), sink=2 + f, mouth=0.1) for f in range(3)],
        "beat": [sm("beat", f, w) for f, w in enumerate((1.0, 0.4, -0.8, -1.0))],
        "gather": [sm("gather", f, 0.6, mouth=0.2, gills=0.8, gather=0.35 + 0.3 * f) for f in range(3)],
        "cast": [sm("cast", f, 0.8, mouth=0.4, gills=0.9, gather=1.0 if f < 2 else 0.6) for f in range(4)],
        "hurt": [sm("hurt", 0, -0.6, eye="closed", gills=0.1), sm("hurt", 1, -0.8, eye="closed", gills=0.1)],
    }
    return rows


SOUGH_META = {"glide": (8, True), "bank": (8, False), "swoop": (12, True), "draw": (8, False),
              "inhale": (8, True), "rear": (8, False), "beat": (10, True), "gather": (8, False),
              "cast": (8, True), "hurt": (6, False)}


def soughmother_frames():
    out = []
    for ph in (1, 2, 3):
        rows = _sough_phase(ph)
        for name in SOUGH_ROWS:
            fps, loop = SOUGH_META[name]
            out.append((name if ph == 1 else f"{name}_{ph}", rows[name], fps, loop))
    out.append(("rest", [soughmother("rest", f, -0.3, rest=1.0, gills=0.2, eye="closed", lit=0.05)
                         for f in range(2)], 2, True))
    out.append(("roar", [soughmother("roar", f, 1.0, mouth=1.0, gills=1.0, gather=0.5 * (f % 2), lit=0.4)
                         for f in range(4)], 8, True))
    # death: recoil, the belly bursts with light, the wings fold, she sinks and comes apart
    death = [soughmother("death", 0, 1.0, eye="x", gills=0.0, phase=3, mouth=0.8),
             soughmother("death", 1, 0.7, eye="x", gills=0.0, phase=3, mouth=0.6, burst=0.3),
             soughmother("death", 2, 0.2, eye="x", gills=0.0, phase=3, burst=0.7, lit=1.0),
             soughmother("death", 3, -0.3, eye="x", gills=0.0, phase=3, burst=1.0, rest=0.25),
             soughmother("death", 4, -0.7, eye="x", gills=0.0, phase=3, burst=0.6, rest=0.55, fade=0.15),
             soughmother("death", 5, -0.9, eye="x", gills=0.0, phase=3, burst=0.3, rest=0.8, fade=0.35),
             soughmother("death", 6, -0.9, eye="x", gills=0.0, phase=3, rest=1.0, fade=0.6),
             soughmother("death", 7, -0.9, eye="x", gills=0.0, phase=3, rest=1.0, fade=0.85)]
    out.append(("death", death, 8, False))
    return out


# ---------------------------------------------------------------------------
# Effects / projectiles
# ---------------------------------------------------------------------------

def reelhook_hook_fx():
    fly = []
    for f in range(4):
        p = Painter(16, 16)
        p.put(p.line((1, 8), (9, 8)), ROSE_R[5])
        hook = p.taper((9, 8), (13, 6), 1.3, 0.8) | p.taper((13, 6), (12, 3), 1.0, 0.5) | p.taper((9, 8), (12, 11), 1.0, 0.5)
        p.seg(hook, ramp(STEEL_D, STEEL, STEEL_L, WHITE), top=1, bottom=1, back=1, outline_color=OUT)
        if f % 2:
            p.put(p.px(12, 5), WHITE)
        fly.append(p.rgba)
    return [("fly", fly)]


def cairnwarden_gust_fx():
    rows = []
    for f in range(4):
        p = Painter(32, 32)
        for k in range(4):
            y = 30 - k * 7
            x0 = 4 + ((f + k) % 3) * 2
            arc = p.ell(x0 + 10, y - 2, 10 - k, 3) & ~p.ell(x0 + 8, y - 1, 9 - k, 2.2)
            p.put(arc & p.rect(1, 1, 30, 30), (210, 245, 240, 230 - k * 30))
        p.put(p.ell(20 + f, 26, 2, 1.2), EYE)
        rows.append(p.rgba)
    return [("roll", rows)]


def soughmother_lance_fx():
    fly = []
    for f in range(4):
        p = Painter(16, 32)
        spear = p.poly([(8, 31), (5, 12), (7, 2), (9, 2), (11, 12)])
        p.seg(spear, ramp(TEAL_D, CYAN, AQUA, EYE_HI, WHITE), top=1, bottom=1, back=1, outline_color=OUT)
        for k in range(3):
            y = 2 + ((f * 3 + k * 4) % 10)
            p.put(p.line((4, y), (4, y + 3)) & (p.rgba[..., 3] == 0), WIND)
            p.put(p.line((12, y + 2), (12, y + 5)) & (p.rgba[..., 3] == 0), WIND)
        fly.append(p.rgba)
    return [("fly", fly)]


def soughmother_debris_fx():
    fly = []
    for f in range(4):
        p = Painter(16, 16)
        rock = p.poly([(3, 6), (8, 2 + f % 2), (13, 5), (12, 12), (6, 13)])
        p.seg(rock, BONE_R, top=1, bottom=1, back=1, outline_color=OUT)
        p.put(p.px(7, 6), BONE_R[6])
        fly.append(p.rgba)
    burst = []
    for f in range(4):
        p = Painter(16, 16)
        for k in range(6):
            a = k * math.pi / 3 + f * 0.3
            r = 2 + f * 1.6
            p.put(p.px(8 + r * math.cos(a), 8 + r * math.sin(a)), BONE_R[4 + k % 2])
        burst.append(p.rgba)
    return [("fly", fly), ("burst", burst)]


def soughmother_wave_fx():
    rows = []
    for f in range(4):
        p = Painter(32, 24)
        for k in range(3):
            h = 18 - k * 5
            x = 6 + k * 6 + (f % 2)
            arc = p.poly([(x, 23), (x + 4, 23 - h), (x + 10, 23 - h + 4), (x + 8, 23)])
            p.put(arc & p.rect(1, 1, 30, 22), (190, 240, 235, 220 - k * 50))
        p.put(p.line((4, 22), (26, 22)), EYE)
        rows.append(p.rgba)
    return [("shockwave", rows)]


ENEMIES = {
    "galeshrike": (galeshrike_frames, [24, 27], "Galeshrike", "anti-air raptor (anchor = under the body)"),
    "reelhook": (reelhook_frames, [20, 39], "Reelhook", "grappler"),
    "cairnwarden": (cairnwarden_frames, [24, 47], "Cairnwarden", "paired ward-bearer"),
    "hushpiper": (hushpiper_frames, [20, 39], "Hushpiper", "summoner"),
    "hushmote": (hushmote_frames, [8, 13], "Hushmote", "summoned wisp (swarm)"),
    "soughmother": (soughmother_frames, [76, 104], "The Soughmother", "boss (gale)"),
}

# Sheets packed row-major into this many columns (animations start mid-row and wrap): the
# Soughmother's three phases of rows would otherwise need a sheet three times as tall.
PACKED = {"soughmother": 6}

FX = {
    "reelhook_hook": (reelhook_hook_fx, (16, 16), [8, 8], {"fly": {"fps": 12, "loop": True}}),
    "cairnwarden_gust": (cairnwarden_gust_fx, (32, 32), [16, 31], {"roll": {"fps": 12, "loop": True}}),
    "soughmother_lance": (soughmother_lance_fx, (16, 32), [8, 16], {"fly": {"fps": 12, "loop": True}}),
    "soughmother_debris": (soughmother_debris_fx, (16, 16), [8, 8],
                           {"fly": {"fps": 8, "loop": True}, "burst": {"fps": 14, "loop": False}}),
    "soughmother_wave": (soughmother_wave_fx, (32, 24), [16, 23], {"shockwave": {"fps": 12, "loop": True}}),
}

META = {
    "galeshrike": {"hitbox": [13, 13, 22, 14], "hp_tier": "low", "contact_damage": True,
                   "behaviour": "glides high; rakes flat across the altitude of airborne players (windup: "
                                "wings back + aim line), then labours back up (recover: the opening)"},
    "reelhook": {"hitbox": [10, 21, 20, 18], "hp_tier": "mid", "contact_damage": True,
                 "behaviour": "throws reelhook_hook (reels the player in), then snaps at close range",
                 "projectile": "reelhook_hook", "projectile_spawn": [28, 25]},
    "cairnwarden": {"hitbox": [13, 19, 22, 28], "hp_tier": "mid", "contact_damage": True,
                    "behaviour": "ward blocks side hits from the front; linked with a partner it blocks both "
                                 "sides; windup (ward raised) -> shove (cairnwarden_gust) -> recover (guard down)",
                    "weak_point": "split the pair; from above/below; after a shove"},
    "hushpiper": {"hitbox": [12, 13, 16, 26], "hp_tier": "low", "contact_damage": True,
                  "behaviour": "keeps away; play = calls dormant hushmotes; hush = burst when cornered"},
    "hushmote": {"hitbox": [3, 3, 10, 10], "hp_tier": "minion", "contact_damage": True,
                 "behaviour": "summoned swarm wisp: circles and darts"},
    "soughmother": {"hitbox": [26, 56, 104, 40], "hp_tier": "boss", "contact_damage": True,
                    "behaviour": "gale boss: glide, bank->swoop, cast (lances per player), inhale (pull; gills "
                                 "open = vulnerable), beat (squall waves), roar (intro/summon)"},
}
