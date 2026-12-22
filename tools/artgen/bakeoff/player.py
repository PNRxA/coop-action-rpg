"""Bake-off redraw of the player's paper doll: poses (player_poses.py) and eleven layers.

The slot / occlusion mechanism is the one of `parts.py`: inside `redrawn()` the entries of
`parts.VARIANTS` for the redrawn parts (and the shared body, tool and sheath functions) are
replaced by the functions below, so `parts.render_part` and `characters.render_sheet` do the
masking, dye channels and pattern coordinates exactly as they do for every other cosmetic.

Head, hair, cap and face are hand-placed pixels on whole-pixel head positions. Limbs, torso and
cloak are masks built from the skeleton with explicit tone planes. Most of a part sits on the two
middle tones; the lightest tone is kept for small planes because the lantern lifts the sprite.
"""
from __future__ import annotations

import contextlib
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

_HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, _HERE)
sys.path.insert(0, os.path.dirname(_HERE))
import kit  # noqa: E402
import raster as R  # noqa: E402
import rig  # noqa: E402
import parts as P  # noqa: E402
import characters as CH  # noqa: E402
import compose as CO  # noqa: E402
from palette import hx  # noqa: E402
from player_poses import POSES  # noqa: E402,F401  (importable from here)

W = H = P.W
# Paper-doll tones, multiplied by the tint in game.
T = {1: (40, 36, 44, 255), 2: (84, 76, 96, 255), 3: (132, 124, 140, 255), 4: (188, 184, 188, 255),
     5: (226, 224, 222, 255), 6: (255, 255, 255, 255)}


def own(ramp_):
    """A kit ramp (0..5) addressed like T (1..6)."""
    return {i + 1: c for i, c in enumerate(ramp_)}


STEEL, GOLD, LEATHER, WOOD, TEAL, NAVY = (own(r) for r in (kit.STEEL, kit.GOLD, kit.LEATHER, kit.WOOD,
                                                           kit.TEAL, kit.NAVY))


# --- drawing helpers -------------------------------------------------------------------------
def flesh(sk):
    """The body's own filled pixels (no outline): an edge that falls on them is an inner edge."""
    if not hasattr(sk, "_flesh"):
        cv = P.Canvas()
        draw_body(sk, cv, 1)
        a = cv.rgba[..., 3] > 0
        sk._flesh = a & ~np.all(cv.rgba[..., :3] == np.array(T[1][:3]), axis=-1)
    return sk._flesh


def part(cv, m, slot, base=4, planes=(), ramp=T, inner=None, soft=2, ring=True):
    """One shape: outline ring, flat base tone, then `planes` = (mask, tone) in order. The ring is
    ink against the background and the dark tone `soft` where it crosses pixels in `inner`."""
    if not m.any():
        return
    if ring:
        r = R.dilate(m) & ~m
        cv.put(r, ramp[1], slot)
        if inner is not None:
            cv.put(r & inner, ramp[soft], slot)
        cv.pat[r] = False
    cv.put(m, ramp[base], slot)
    for pm, t in planes:
        cv.put(pm & m, ramp[t], slot)


def edge(m, dx, dy):
    """Pixels of m whose neighbour at (dx, dy) is outside."""
    return m & ~R.shift(m, -dx, -dy)


def _shear_rotate(cells, deg):
    """Three integer shears: rotates placed pixels without holes or doubled pixels."""
    deg = (deg + 180) % 360 - 180
    while deg > 45:
        cells = {(-y, x): c for (x, y), c in cells.items()}
        deg -= 90
    while deg < -45:
        cells = {(y, -x): c for (x, y), c in cells.items()}
        deg += 90
    a = math.radians(deg)
    t, s = -math.tan(a / 2), math.sin(a)
    r = lambda v: int(math.floor(v + 0.5))
    cells = {(x + r(t * y), y): c for (x, y), c in cells.items()}
    cells = {(x, y + r(s * x)): c for (x, y), c in cells.items()}
    return {(x + r(t * y), y): c for (x, y), c in cells.items()}


class Art:
    """Hand-placed pixels. (ox, oy) is the character that lies on the frame's origin pixel."""

    def __init__(self, rows, ox, oy):
        self.cells = {(i - ox, j - oy): ch for j, row in enumerate(rows)
                      for i, ch in enumerate(row) if ch not in ". "}

    def moved(self, fn):
        a = Art([], 0, 0)
        a.cells = fn(self.cells)
        return a

    def place(self, fr, sel=None):
        """{char: mask} on the cell. Tilts below 9 degrees keep the drawing upright."""
        deg = math.degrees(fr.r)
        cells = self.cells if abs(deg) < 9 else _shear_rotate(self.cells, deg)
        x0, y0 = int(math.floor(fr.o[0])), int(math.floor(fr.o[1]))
        out = {}
        for (x, y), ch in cells.items():
            if 0 <= x + x0 < W and 0 <= y + y0 < H:
                out.setdefault(ch, R.empty(W, H))[y + y0, x + x0] = True
        return out


def draw_art(cv, art, fr, slot, ramp=T, inner=None, soft=2, ring=True):
    ms = art.place(fr)
    whole = R.empty(W, H)
    for m in ms.values():
        whole |= m
    part(cv, whole, slot, 4, [(m, int(ch)) for ch, m in ms.items()], ramp, inner, soft, ring)
    return whole


# --- body ------------------------------------------------------------------------------------
HEAD = Art([
    "..3444444..",
    ".344444444.",
    "33444455555",
    "33444555555",
    "34445555555",
    "33344555555",
    "34344555555",
    ".3344555554",
    "..33445554.",
    "....33444..",
], 5, 4)


def _limb(sk, front):
    return ((sk.sh_f, sk.el_f, sk.hand_f) if front else (sk.sh_b, sk.el_b, sk.hand_b))


def _leg(sk, front):
    return ((sk.hip_f, sk.knee_f, sk.ank_f, sk.toe_f) if front else
            (sk.hip_b, sk.knee_b, sk.ank_b, sk.toe_b))


def _lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def _hand(h, r=1.35):
    return R.ellipse(W, H, h[0], h[1], r, r)


def draw_body(sk, cv, v=1):
    for front, slot in ((False, 0), (True, 2)):
        hp, kn, an, to = _leg(sk, front)
        m = R.capsule(W, H, hp, kn, 1.6) | R.capsule(W, H, kn, an, 1.4) | R.capsule(W, H, an, to, 1.1)
        part(cv, m, slot, 4 if front else 3, [(edge(m, -1, 0), 3 if front else 2)])
        if not front:
            sh, el, hd = _limb(sk, False)
            m = R.capsule(W, H, sh, el, 1.2) | R.capsule(W, H, el, hd, 1.05) | _hand(hd)
            part(cv, m, 1, 3, [(edge(m, 0, 1), 2)])
    F = P.torso_frame(sk)
    body = P.torso_mask(sk)
    neck = R.capsule(W, H, sk.neck, R.add(sk.neck, sk.up, 1.5), 1.3)
    m = body | neck
    part(cv, m, 3, 4, [(edge(m, -1, 0), 3), (F.poly([(0.6, -6.6), (3.4, -6.6), (3.0, -4.4), (0.8, -4.2)]), 5),
                       (F.line((0.6, -2.2), (0.8, -1.4)), 3)])
    draw_art(cv, HEAD, P.head_frame(sk), 4, inner=m)
    sh, el, hd = _limb(sk, True)
    m = R.capsule(W, H, sh, el, 1.2) | R.capsule(W, H, el, hd, 1.05) | _hand(hd)
    inner = cv.rgba[..., 3] > 0
    inner &= ~np.all(cv.rgba[..., :3] == np.array(T[1][:3]), axis=-1)
    part(cv, m, 5, 4, [(edge(m, 0, -1), 5), (_hand(hd), 5), (edge(m, 0, 1), 3)], inner=inner)


# --- face, mouth, brows ----------------------------------------------------------------------
EYE = hx("1d1430")
EYE_W = hx("f6efe4")
BLUSH = hx("dd8468")
LIP = hx("8c4038")
FACES = {
    "normal": [".E.E", ".E.E"],
    "hurt": ["E..E", ".E.E", "E..E"],
    "dead": ["....", "EE.EE"],
    "happy": ["EE.E"],
    "calm": ["....", "EE.E"],
}
MOUTHS = {
    "normal": [".....", ".....", "bb.mm"],
    "hurt": [".....", ".....", "..mm."],
    "dead": [".....", ".....", "...m."],
    "happy": [".....", "b.mmm", "...o."],
    "calm": [".....", "b....", "...m."],
}


def _own_art(cv, rows, x0, y0, fr, key, slot=4):
    for ch, m in Art(rows, -x0, -y0).place(fr).items():
        cv.put(m, key[ch], slot)


def draw_eyes(sk, cv, v=1):
    _own_art(cv, FACES[sk.pose.face], 1, 0, P.head_frame(sk), {"E": EYE, "w": EYE_W})


def draw_mouth(sk, cv, v=1):
    _own_art(cv, MOUTHS[sk.pose.face], 0, 1, P.head_frame(sk),
             {"b": BLUSH, "m": LIP, "o": hx("c85a6a")})


def draw_brows(sk, cv, v=1):
    e = sk.pose.face
    if e == "dead":
        return
    rows = {"hurt": [".#..#", "#..#."]}.get(e, ["##.##"])
    y = -2
    _own_art(cv, rows, 1, y, P.head_frame(sk), {"#": T[3]})


# --- hair: Scruffy ---------------------------------------------------------------------------
HAIR = Art([
    "......5...5.....",
    "..5..55..55..5..",
    "..554.55425542..",
    "..45542555245524",
    "4.34455245552455",
    "4543445524455244",
    ".433444424444.44",
    "..3332444.44..4.",
    "3.23333442......",
    "4433233342......",
    ".43332332.......",
    "..333323........",
    ".333323.........",
    "..3..33.........",
], 9, 9)


def _sway(cells, sw, lift):
    """Moves the tufts behind the head: columns further back trail (sw) and rise (lift) more."""
    out = {}
    for (x, y), ch in cells.items():
        t = max(0.0, (-4 - x) / 4.0)
        if t:
            dx, dy = -int(round(sw * t * 0.45)), -int(round(lift * t * 0.7))
            for k in range(0, dx - 1, -1):
                out.setdefault((x + k, y + dy), ch)
            out[(x + dx, y + dy)] = ch
        else:
            out[(x, y)] = ch
    return out


def draw_hair(sk, cv, v=1):
    sw, lift = sk.pose.hair
    art = HAIR.moved(lambda c: _sway(c, sw, lift))
    draw_art(cv, art, P.head_frame(sk), 4, inner=flesh(sk))


# --- headgear: Wanderer Cap ------------------------------------------------------------------
CROWN = Art([
    "..334445...",
    ".223344445.",
    "22333344444",
    "22333333344",
], 5, 9)
BRIM = Art([
    "344.................",
    ".3344444444445555...",
    "..2222333333444455..",
    "..............22334.",
], 9, 6)
FEATHER = Art([
    "66.........",
    "4566.......",
    ".45566.....",
    "...45566...",
    ".....44556.",
    ".......445.",
], 11, 11)


def draw_cap(sk, cv, v=1):
    fr = P.hat_frame(sk, -2.0)
    sw, lift = sk.pose.hair
    k = int(round(max(-1.0, min(2.0, 0.6 * lift))))
    on = flesh(sk) if sk.pose.hat is None else None
    draw_art(cv, CROWN, fr, 4)
    draw_art(cv, BRIM, fr, 4, inner=on)
    feather = FEATHER.moved(lambda c: {(x, y - int(round(k * max(0, -x) / 9.0))): ch
                                       for (x, y), ch in c.items()})
    a = cv.rgba[..., 3] > 0
    with cv.channel(pattern=False):
        draw_art(cv, feather, fr, 4, inner=a)


# --- top: Tunic ------------------------------------------------------------------------------
def draw_tunic(sk, cv, v=1):
    F = P.torso_frame(sk)
    skin = flesh(sk)
    sh, el, hd = _limb(sk, False)
    m = R.capsule(W, H, sh, _lerp(sh, el, 0.9), 1.6)
    part(cv, m, 1, 3, [(edge(m, 0, 1), 2)], inner=skin)
    sway = 0.5 * sk.pose.cape
    body = P.torso_mask(sk, grow=0.45, hem=0.0, top=6.9)
    skirt = F.poly([(-3.2, -0.6), (3.3, -0.6), (4.0, 1.7), (1.4, 2.1), (-1.2, 1.9), (-3.8 - sway, 1.9)])
    m = body | skirt
    belt = F.poly([(-4.4, -1.5), (4.4, -1.5), (4.4, -0.5), (-4.4, -0.5)])
    light = F.poly([(1.4, -7.2), (4.4, -7.2), (4.0, -2.0), (2.4, -2.0)])
    back = F.poly([(-6, -9), (-2.0, -9), (-1.6, -1.0), (-2.4, 4), (-7, 4)])
    fold = F.line((-0.8, 0.0), (-1.2, 2.2))
    part(cv, m, 3, 4, [(back, 3), (light, 5), (fold, 3), (belt, 2)], inner=skin)
    collar = F.poly([(-2.6, -8.1), (2.6, -8.1), (3.0, -6.6), (-2.6, -6.2)])
    cv.put(collar & m, T[5], 3)
    buckle = P._px(F, 1.4, -1.0) | P._px(F, 2.4, -1.0)
    cv.put(buckle & m, T[6], 3)
    # near sleeve, ends in a turned cuff at the elbow
    sh, el, hd = _limb(sk, True)
    m = R.capsule(W, H, sh, _lerp(sh, el, 1.0), 1.75)
    cuff = m & R.capsule(W, H, _lerp(sh, el, 1.05), _lerp(sh, el, 1.6), 1.9)
    inner = skin | (cv.rgba[..., 3] > 0)
    part(cv, m, 5, 5, [(edge(m, 0, 1) | (edge(m, -1, 0) & ~edge(m, 0, -1)), 4), (cuff, 6)], inner=inner)


# --- bottom: Trousers & Boots ----------------------------------------------------------------
def draw_trousers(sk, cv, v=1):
    for front, slot in ((False, 0), (True, 2)):
        hp, kn, an, to = _leg(sk, front)
        thigh = R.tapered(W, H, hp, kn, 2.0, 1.75)
        leg = thigh | R.capsule(W, H, kn, _lerp(kn, an, 0.5), 1.6)
        base, dark, light = (4, 3, 5) if front else (3, 2, 3)
        part(cv, leg, slot, base, [(edge(leg, -1, 0), dark), (edge(leg, 1, 0), light if front else base)])
        # boot: shaft, foot, sole; the cuff is a light turned band
        s0 = _lerp(kn, an, 0.42)
        shaft = R.tapered(W, H, s0, an, 1.75, 1.5)
        foot = R.tapered(W, H, an, to, 1.45, 1.25)
        boot = shaft | foot
        d = R.angdir(math.degrees(math.atan2(to[0] - an[0], to[1] - an[1])))
        n = (-d[1], d[0])                     # towards the sole
        X, Y = R.grid(W, H)
        sole = boot & (((X - an[0]) * n[0] + (Y - an[1]) * n[1]) > 0.55)
        cuff = R.capsule(W, H, _lerp(kn, an, 0.30), _lerp(kn, an, 0.52), 1.9) & (
            ((X - s0[0]) * (an[0] - s0[0]) + (Y - s0[1]) * (an[1] - s0[1])) >= -3.0)
        part(cv, boot, slot, 3 if front else 2, [(edge(boot, 1, -1), 4 if front else 2),
                                                 (sole, 2 if front else 1)])
        part(cv, cuff, slot, 5 if front else 3, [(edge(cuff, -1, 0), 4 if front else 2)], ring=False)
    F = P.torso_frame(sk)
    m = F.poly([(-3.2, -2.4), (3.1, -2.4), (3.2, 1.6), (-3.4, 1.6)])
    part(cv, m, 3, 4, [(edge(m, -1, 0), 3), (F.line((-3.4, -1.7), (3.2, -1.7)), 2)], inner=flesh(sk))


# --- cape: Tattered Cloak --------------------------------------------------------------------
def draw_cloak(sk, cv, v=1):
    p = sk.pose
    F = P.torso_frame(sk)
    flow, lift = p.cape, p.cape_lift
    n = 9
    length = 14.5 + 1.5 * flow
    x, y = F.p(-1.4, -7.2)
    mid, wid = [(x, y)], [2.6]
    for i in range(1, n + 1):
        t = i / n
        # the shoulders follow the body, the hem follows the air a little later
        a = -(3 + 65 * flow) - t * (24 * flow + 6) - 62 * lift * t
        if t > 0.6:
            a += 26 * flow * (t - 0.6) / 0.4            # the tail droops again: an S, not a flag
        d = R.angdir(a)
        x, y = x + d[0] * length / n, y + d[1] * length / n
        mid.append((x, y))
        wid.append(2.6 + (3.4 - 2.3 * flow) * min(1.0, t * 1.25))
    front, back = [], []
    for i, (cx, cy) in enumerate(mid):
        a, b = mid[max(0, i - 1)], mid[min(n, i + 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        l = math.hypot(dx, dy) or 1.0
        nx, ny = -dy / l, dx / l                          # towards the back / upper side
        back.append((cx + nx * wid[i], min(46.0, cy + ny * wid[i])))
        front.append((cx - nx * wid[i], min(46.0, cy - ny * wid[i])))
    # torn hem: three uneven tongues
    e0, e1 = back[-1], front[-1]
    dx, dy = mid[-1][0] - mid[-2][0], mid[-1][1] - mid[-2][1]
    hem = []
    for t, k in ((0.0, 0.7), (0.20, 1.2), (0.34, -1.0), (0.55, 1.0), (0.70, -0.8), (0.86, 0.6), (1.0, -0.6)):
        q = _lerp(e0, e1, t)
        hem.append((q[0] + dx * k, min(46.0, q[1] + dy * k)))
    m = R.polygon(W, H, back + hem + front[::-1])
    m |= F.ell(-1.0, -7.0, 3.9, 1.9)
    m = R.clean(m)
    m[46:] = False

    def strip(t0, t1, i0=0, i1=n):
        a = [_lerp(back[i], front[i], t0) for i in range(i0, i1 + 1)]
        b = [_lerp(back[i], front[i], t1) for i in range(i0, i1 + 1)]
        a.append((a[-1][0] + dx * 2, a[-1][1] + dy * 2))
        b.append((b[-1][0] + dx * 2, b[-1][1] + dy * 2))
        return R.polygon(W, H, a + b[::-1])

    part(cv, m, -1, 3, [(strip(-0.1, 0.26, 1), 4), (strip(0.30, 0.44, 3), 2), (strip(0.44, 0.62, 2), 4),
                        (strip(0.76, 1.1, 1), 2), (F.ell(-1.0, -7.4, 3.6, 1.2), 4)])


# --- weapons ---------------------------------------------------------------------------------
def _axes(sk):
    d = R.angdir(sk.weapon_dir)
    n = (-d[1], d[0])
    if n[1] > 0.02 or (abs(n[1]) <= 0.02 and n[0] < 0):
        n = (-n[0], -n[1])                               # n = the lit side
    h = sk.hand_f
    X, Y = R.grid(W, H)
    a = (X - h[0]) * d[0] + (Y - h[1]) * d[1]
    b = (X - h[0]) * n[0] + (Y - h[1]) * n[1]
    return a, b, d, n, (lambda s, t=0.0: (h[0] + d[0] * s + n[0] * t, h[1] + d[1] * s + n[1] * t))


def _sword(sk, cv, length, half, guard, gem):
    a, b, d, n, at = _axes(sk)
    start = 2.0
    if sk.pose.tool == "sheathed":
        m = (a >= start) & (a <= length - 1.5) & (np.abs(b) <= half * 0.9)
        part(cv, R.clean(m), 6, 3, [(b > half * 0.2, 4)], ramp=NAVY)
        cv.put(R.clean(m) & (a > length - 3.4), GOLD[3], 6)
    else:
        w = np.minimum(half, (length + 0.4 - a) * 0.62)     # the point: both edges run together
        m = (a >= start) & (b <= w) & (b >= -w) & (a <= length)
        m = R.clean(m)
        part(cv, m, 6, 4, [(b < -half * 0.30, 3), (b > half * 0.22, 6), ((a > length - 2.4) & (b > -half * 0.3), 6),
                           ((a < start + 1.6), 3)], ramp=STEEL)
    grip = R.capsule(W, H, at(-1.8), at(1.0), 0.75)
    part(cv, grip, 6, 4, ramp=LEATHER)
    g = R.capsule(W, H, at(1.5, -guard), at(1.5, guard), 0.75)
    part(cv, g, 6, 4, [(b > guard * 0.45, 5), (b < -guard * 0.45, 3)], ramp=GOLD)
    pm = R.ellipse(W, H, *at(-2.4), 0.8, 0.8)
    part(cv, pm, 6, 4, ramp=TEAL if gem else GOLD)
    if gem:
        cv.put(P._px(P.Frame(at(1.5), 0), 0, 0), TEAL[5], 6)


def draw_short(sk, cv, v=1):
    _sword(sk, cv, 9.0, 1.55, 1.7, False)


def draw_long(sk, cv, v=1):
    _sword(sk, cv, 13.3, 1.45, 2.6, True)


def sheathed(sk):
    import dataclasses
    sh = sk.sh_b
    return dataclasses.replace(sk, hand_f=(sh[0] - 2.6, sh[1] - 1.6), weapon_dir=-24.0)


def draw_tool(sk, cv, kind):
    import dataclasses
    sk2 = dataclasses.replace(sk, weapon_dir=sk.pose.tool_dir if sk.pose.tool_dir is not None else sk.weapon_dir)
    a, b, d, n, at = _axes(sk2)
    if kind == "pick":
        part(cv, R.capsule(W, H, at(-2.5), at(8.6), 0.75), 6, 4, [(b > 0.3, 5)], ramp=WOOD)
        curve = 8.9 - 0.10 * b * b
        head = (np.abs(b) <= 5.2) & (np.abs(a - curve) <= 1.25 - 0.17 * np.abs(b))
        head |= R.ellipse(W, H, *at(8.6), 1.5, 1.5)
        part(cv, R.clean(head), 6, 4, [(a > curve + 0.3, 5), (a < curve - 0.5, 3)], ramp=STEEL)
    elif kind == "rod":
        part(cv, R.capsule(W, H, at(-2.8), at(2.6), 0.8), 6, 4, ramp=LEATHER)
        tip = at(14.5)
        cv.put(R.line(W, H, at(3.0), at(9.0)), WOOD[4], 6)
        cv.put(R.line(W, H, at(9.0), tip), WOOD[5], 6)
        end = (tip[0], min(43.0, sk.hand_f[1] + 9.0))
        cv.put(R.line(W, H, (tip[0], tip[1] + 1), end), (170, 174, 190, 255), 6)
        cv.put(R.rect(W, H, int(end[0]), int(end[1]) + 1, int(end[0]) + 1, int(end[1]) + 1), (240, 232, 214, 255), 6)
        cv.put(R.rect(W, H, int(end[0]), int(end[1]) + 2, int(end[0]) + 1, int(end[1]) + 2), hx("cc5444"), 6)
    else:
        part(cv, R.capsule(W, H, at(-2.0), at(5.6), 0.75), 6, 4, ramp=WOOD)
        head = (a >= 5.0) & (a <= 8.2) & (np.abs(b) <= 2.9)
        part(cv, R.clean(head), 6, 4, [(b > 0.9, 5), (b < -1.4, 3)], ramp=STEEL)


# --- the engine's part table with the redrawn entries ----------------------------------------
NEW = {
    ("body", 0): draw_body, ("face", 0): draw_eyes, ("mouth", 0): draw_mouth, ("brows", 0): draw_brows,
    ("hair", 0): draw_hair, ("headgear", 0): draw_cap, ("top", 0): draw_tunic, ("bottom", 0): draw_trousers,
    ("cape", 1): draw_cloak, ("weapon", 0): draw_short, ("weapon", 1): draw_long,
}


@contextlib.contextmanager
def redrawn():
    """Inside this context parts.render_part draws the new parts; everything is restored after."""
    saved = {k: P.VARIANTS[k[0]][k[1]] for k in NEW}
    fns = (P.draw_body, P._tool, P._sheathed)
    try:
        for (layer, i), fn in NEW.items():
            P.VARIANTS[layer][i] = (saved[layer, i][0], fn) + tuple(saved[layer, i][2:])
        P.draw_body, P._tool, P._sheathed = draw_body, draw_tool, sheathed
        yield
    finally:
        for (layer, i), e in saved.items():
            P.VARIANTS[layer][i] = e
        P.draw_body, P._tool, P._sheathed = fns


_CACHE = {}


def frames():
    """[(row, col, skeleton, body canvas)] of the new poses. Call inside redrawn()."""
    if "frames" not in _CACHE:
        _CACHE["frames"] = [(row, col, sk, P.body_slot_map(sk))
                            for row, (name, n, _, _) in enumerate(rig.ANIMS)
                            for col, sk in enumerate(rig.build(p) for p in POSES[name])]
    return _CACHE["frames"]


def _clear_rim(sheet, mask):
    """Keeps the outermost pixel ring of every cell empty and the ground row the last one."""
    C = rig.CELL
    y, x = np.mgrid[0:sheet.shape[0], 0:sheet.shape[1]]
    rim = (y % C == 0) | (x % C == 0) | (x % C == C - 1) | (y % C == C - 1)
    sheet[rim] = 0
    if mask is not None:
        mask[rim] = 0


def sheet(layer, number):
    """(sheet, dye mask or None) of `<layer>_<number>` drawn on the new poses; numbers other than
    the redrawn ones use the current part functions."""
    key = (layer, number)
    if key not in _CACHE:
        with redrawn():
            fr = frames()
            idx = number - 1
            if layer == "hair_back":
                idx = [e[2] for e in P.VARIANTS["hair_back"]].index(number)
            s, m = CH.render_sheet(layer, idx, fr)
        _clear_rim(s, m)
        _CACHE[key] = (s, m)
    return _CACHE[key]


def hair_mask(number):
    if P.VARIANTS["headgear"][number - 1][0] in CH.HAIR_KEEP:
        return None
    with redrawn():
        return CH.hair_cut_sheet(sheet("headgear", number)[0], frames())


# --- composed looks --------------------------------------------------------------------------
HAIR_TINT = hx("462d1e")
TINTS = {"body": hx("e0ac82"), "hair": HAIR_TINT, "hair_back": HAIR_TINT, "brows": HAIR_TINT,
         "top": hx("3c6eaa"), "bottom": hx("6b5444"), "cape": hx("b0483f"), "headgear": hx("c49a3d")}
LOOK = {"cape": 2, "body": 1, "bottom": 1, "top": 1, "face": 1, "mouth": 1, "brows": 1, "hair": 1,
        "headgear": 1, "weapon": 2}


def _compose(layers, get, cut):
    out = np.zeros((CH.SHEET_H, CH.SHEET_W, 4), dtype=np.uint8)
    for layer in P.LAYERS:
        if not layers.get(layer):
            continue
        s = get(layer, layers[layer]).copy()
        if layer in ("hair", "hair_back") and cut is not None:
            s[cut[..., 3] > 0] = 0
        if layer in TINTS:
            s = CO.tint(s, TINTS[layer])
        out = CO.over(out, s)
    return out


def look(**change):
    """The redrawn full look (288x1056 RGBA), tinted like `look_current`."""
    cfg = dict(LOOK, **change)
    cut = hair_mask(cfg["headgear"]) if cfg.get("headgear") else None
    return _compose(cfg, lambda layer, n: sheet(layer, n)[0], cut)


def look_current(**change):
    """The same look from the files in godot/assets."""
    cfg = dict(LOOK, **change)
    cut = None
    if cfg.get("headgear"):
        path = os.path.join(kit.CURRENT, f"characters/headgear/headgear_{cfg['headgear']:02d}_hair.png")
        if os.path.exists(path):
            cut = np.array(Image.open(path).convert("RGBA"))
    return _compose(cfg, lambda layer, n: CO.load_sheet(kit.CURRENT, layer, n), cut)


# --- compatibility sheet ---------------------------------------------------------------------
def _num(layer, name):
    return next(i for i, e in enumerate(P.VARIANTS[layer]) if e[0] == name) + 1


def compat_sheet():
    """Eight outfits of existing cosmetics on the new body and poses -> player_compat.png."""
    outfits = [
        ("witch hat, robe, long hair", dict(headgear="Hedge-Witch Hat", top="Mystic Robe", hair="Long", hair_back=3)),
        ("horned helm, plate, greaves", dict(headgear="Horned Helm", top="Plate Cuirass", bottom="Greaves", cape="Royal Mantle", weapon="Maul")),
        ("ponytail, jacket, shorts", dict(headgear=None, top="Field Jacket", bottom="Shorts & Tall Boots", hair="Ponytail", hair_back=4, cape="Short Mantle", weapon="Spear")),
        ("straw hat, poncho, kilt", dict(headgear="Straw Hat", top="Poncho", bottom="Kilt", hair="Bob", cape="Travel Pack", weapon="Hatchet")),
        ("goggles, vest, long skirt", dict(headgear="Delver Goggles", top="Vest", bottom="Long Skirt", hair="Swept", cape="Long Scarf", weapon="Dagger")),
        ("beret, sailor blouse", dict(headgear="Beret", top="Sailor Blouse", bottom="Leggings", hair="Mohawk", cape="Feather Cape", weapon="Crystal Staff")),
        ("hood, scale mail, breeches", dict(headgear="Traveller's Hood", top="Scale Mail", bottom="Puffed Breeches", cape="Moth Wings", weapon="Scythe")),
        ("bandana, coat, new trousers", dict(headgear="Bandana", top="Fur-Collar Coat", hair="Curls", cape="Hooded Cloak")),
    ]
    rows = ["idle", "run", "slash_side", "sit", "dance"]
    order = [n for n, *_ in rig.ANIMS]
    s, C = 3, rig.CELL
    pick = [(r, c) for r in rows for c in ({"run": (0, 2, 4), "slash_side": (0, 1, 2), "dance": (1, 4)}.get(r, (0,)))]
    lab = 28
    img = Image.new("RGBA", (len(pick) * C * s, len(outfits) * (C * s + lab)), (43, 34, 57, 255))
    d = ImageDraw.Draw(img)
    for j, (title, want) in enumerate(outfits):
        cfg = {k: (_num(k, v) if isinstance(v, str) else v) for k, v in want.items()}
        full = Image.fromarray(look(**cfg), "RGBA")
        y = j * (C * s + lab)
        for i, (r, c) in enumerate(pick):
            ry = order.index(r)
            cell = full.crop((c * C, ry * C, (c + 1) * C, (ry + 1) * C)).resize((C * s, C * s), Image.NEAREST)
            img.alpha_composite(cell, (i * C * s, y + lab))
            d.text((i * C * s + 4, y + 14), f"{r} {c + 1}", fill=(170, 160, 185, 255))
        d.text((4, y + 1), title, fill=(249, 217, 108, 255))
    path = os.path.join(os.path.dirname(kit.OUT), "player_compat.png")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.convert("RGB").save(path)
    return path


def build():
    written = []
    for (layer, i) in NEW:
        stem = f"characters/{layer}/{layer}_{i + 1:02d}"
        s, m = sheet(layer, i + 1)
        written.append(kit.save(s, stem + ".png"))
        if m is not None and os.path.exists(os.path.join(kit.CURRENT, stem + "_dye.png")):
            written.append(kit.save(m, stem + "_dye.png"))
        if layer == "headgear":
            written.append(kit.save(hair_mask(i + 1), stem + "_hair.png"))
    written.append(compat_sheet())
    return written


if __name__ == "__main__":
    for f in build():
        print(os.path.relpath(f, kit.ROOT))
