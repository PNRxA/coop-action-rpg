"""The Slackwater (act 5): props (water surface and bubbles, tide gauge, tide bell, drowned
lights, the lantern-boat, harbour lamp, wreck ribs, mooring post, diving bell, net rack, lock
wheel). Appended to `props.PROPS` (new keys only).

Drawn to the redraw's standard: `Draw.seg` shades every part as a solid lit from the upper right
in flat hue-shifted tones, puts the dark outline only round the outside and lets touching parts
meet in their own darkest tone. The tileset is in `tide_tiles.py`, the parallax in
`tide_backdrop.py`.
"""
from __future__ import annotations

import math

import numpy as np

import raster as R
from painter import Painter
from palette import WHITE, hx
import artkit as K
import backdrop_kit as BK
import tide_tiles as TT
from tide_tiles import OUT


def _r(six):
    """kit ramp (6 tones, dark -> light) as the painter's index -> colour table"""
    return {i + 1: c for i, c in enumerate(six)}


BRASS_R, CLAY_R, CORAL_R, GLASS_R, KELP_R, ROPE_R, SALT_R, TAR_R, VERD_R = (
    _r(x) for x in (TT.BRASS, TT.CLAY, TT.CORAL, TT.GLASS, TT.KELP, TT.ROPE, TT.SALT, TT.TAR, TT.VERD))
LIGHT_R = _r(TT.LIGHT)


class Draw(Painter):
    """The painter's shapes with the redraw's shading (see the module text)."""

    def seg(self, mask, ramp, top=1, bottom=1, back=1, front=0, outline=True, details=(), outline_color=OUT,
            tones=(2, 3, 4, 5), bias=0.0, radius=3.5, **_):
        if not mask.any():
            return
        if outline:
            ring = R.dilate(mask) & ~mask
            on = self.rgba[..., 3] == 255
            self.put(ring & ~on, OUT)
            self.put(ring & on, ramp[1])
        v = np.clip(K.form(mask, radius=radius) + bias, 0, 1)
        cuts = {2: (0.45,), 3: (0.32, 0.74), 4: (0.24, 0.55, 0.86)}[len(tones)]
        idx = K.merge_specks(np.digitize(v, cuts), mask, 3)
        for k, t in enumerate(tones):
            self.put(mask & (idx == k), ramp[t])
        for dm, di in details:
            self.put(dm & mask, ramp[di])


FOAM = hx("dff5d8")
WATER_D, WATER_M, WATER_L = hx("0e2f2a"), hx("2f6e5c"), hx("5aa78a")


def _alpha(c, a):
    return (c[0], c[1], c[2], a)


def _empty(p):
    return p.rgba[..., 3] == 0


def _halo(p, cx, cy, r, a=44):
    """Two flat rings of lime glow behind a light (only on empty pixels)."""
    e = _empty(p)
    outer = p.ell(cx, cy, r, r)
    inner = p.ell(cx, cy, r * 0.68, r * 0.68)
    p.put(outer & ~inner & e, _alpha(LIGHT_R[4], a // 2))
    p.put(inner & e, _alpha(LIGHT_R[5], a))


def _barnacles(p, spots):
    """Salt-white cones, three pixels high, with a dark mouth and a lit right side; on drawn pixels only."""
    on = p.rgba[..., 3] == 255
    key = {"5": SALT_R[5], "3": SALT_R[3], "1": SALT_R[1]}
    for x, y in spots:
        for j, row in enumerate((".55.", "3115", "3335")):
            for i, ch in enumerate(row):
                if ch != ".":
                    p.put(p.px(x - 1 + i, y - 1 + j) & on, key[ch])


def _calm(p):
    """Lone opaque pixels, left over where shapes cross, take the colour most of their neighbours have."""
    src = p.rgba.copy()
    h, w = src.shape[:2]
    for y, x in zip(*np.nonzero(src[..., 3] == 255)):
        near = [tuple(int(v) for v in src[j, i]) for j in range(max(y - 1, 0), min(y + 2, h))
                for i in range(max(x - 1, 0), min(x + 2, w)) if (j, i) != (y, x) and src[j, i, 3] == 255]
        if near and tuple(int(v) for v in src[y, x]) not in near:
            p.rgba[y, x] = max(sorted(set(near)), key=near.count)
    return p.rgba


# ---------------------------------------------------------------------------
# Water
# ---------------------------------------------------------------------------

def water_surface(f=0, n=6):
    """One 16-px run of the water line (seamless in x, loops in time): a foam cap that rolls to the
    right over a bright lip, then the lit top of the body, which it hands over to a flat
    translucent fill below."""
    p = Draw(16, 8)
    t = 2 * math.pi * f / n
    u = 2 * math.pi * np.arange(16) / 16
    h = K.ncos(u - t)
    top = np.where(h > 0.35, 1, np.where(h > -0.6, 2, 3))
    for x in range(16):
        y = top[x]
        p.rgba[y:, x] = _alpha(hx("1f5246"), 140)
        p.rgba[y + 1:y + 4, x] = _alpha(WATER_M, 165)
        p.rgba[y + 1, x] = _alpha(WATER_L, 195)
        p.rgba[y, x] = _alpha(FOAM if h[x] > -0.35 else hx("a8dcb8"), 255 if h[x] > -0.35 else 235)
        if h[x] > 0.8:                              # the cap is two pixels thick at its crest
            p.rgba[y + 1, x] = _alpha(FOAM, 235)
    g = (f * 16 // n + 3) % 16                       # one glint slides along under the surface
    for k in range(4):
        p.rgba[6, (g + k) % 16] = _alpha(WATER_L, 165)
    return p.rgba


def water_bubble(f=0):
    p = Draw(8, 8)
    if f == 3:              # pops: a broken ring of drops
        for x, y in ((3, 1), (6, 3), (1, 4), (4, 6)):
            p.put(p.px(x, y), FOAM)
        return p.rgba
    r = (1.2, 1.9, 2.6)[f]
    cx, cy = 4 + (0, 0.4, 0)[f], 4
    ring = p.ell(cx, cy, r, r)
    p.put(ring, _alpha(hx("9ad8b4"), 255))
    p.put(p.ell(cx, cy, r - 0.9, r - 0.9), _alpha(WATER_M, 130))
    p.put(p.px(cx - r * 0.5, cy - r * 0.55), WHITE)
    return p.rgba


# ---------------------------------------------------------------------------
# Tide furniture
# ---------------------------------------------------------------------------

def tide_gauge(state="low", f=0):
    """A tarred post with brass height marks and a glass sight-tube: the drowned light in the
    tube stands at the foot (low), climbs while the bell rings (turning) or stands at the top
    (high). The cap lamp is dark, blinks, or burns."""
    p = Draw(16, 64)
    p.seg(p.rect(3, 12, 11, 62), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.line((10, 14), (10, 62)), TAR_R[5])
    # foot, crusted with salt
    p.seg(p.poly([(1, 63.9), (2.5, 57), (12.5, 57), (14.4, 63.9)]), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(2, 57, 12, 57), SALT_R[5])
    p.put(p.rect(3, 58, 5, 58) | p.rect(8, 58, 11, 58), SALT_R[4])
    _barnacles(p, ((9, 61),))
    # sight-tube
    p.put(p.rect(4, 15, 6, 55), OUT)
    p.put(p.rect(5, 16, 5, 54), GLASS_R[3])
    # brass marks: long every 16 px (a tile), short between
    for i, y in enumerate(range(16, 56, 4)):
        if i % 4 == 3:
            p.put(p.rect(8, y, 12, y), BRASS_R[5])
            p.put(p.rect(8, y + 1, 12, y + 1), BRASS_R[3])
        elif i % 2 == 1:
            p.put(p.rect(8, y, 10, y), BRASS_R[4])
        else:
            p.put(p.rect(8, y, 9, y), BRASS_R[3])
    level = {"low": 50 - (f % 2), "high": 17 + (f % 2)}.get(state, 50 - f * 5)
    p.put(p.rect(5, level + 2, 5, 54), LIGHT_R[3])
    p.put(p.rect(4, level, 6, level + 1), LIGHT_R[6])
    p.put(p.px(5, level + 2), LIGHT_R[5])
    # cap: a brass hood over a small lamp
    lit = state == "high" or (state == "turning" and f % 2 == 0)
    p.seg(p.rect(4, 6, 10, 11), BRASS_R, top=0, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(5, 7, 9, 10), LIGHT_R[4] if lit else GLASS_R[3])
    p.put(p.rect(6, 8, 8, 9), LIGHT_R[6] if lit else GLASS_R[4])
    p.seg(p.poly([(2, 6), (5, 2.6), (10, 2.6), (13, 6)]), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.px(7, 1), BRASS_R[5])
    if lit:
        _halo(p, 7.5, 8.5, 7.4, 52)
    return p.rgba


def tide_bell(f=None):
    """A brass bell on a bracket post; `ring`: the bell swings and the clapper flies."""
    p = Draw(16, 32)
    p.seg(p.rect(1, 4, 3, 31), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(1, 29, 3, 31), CORAL_R[3])
    p.put(p.px(1, 28) | p.px(2, 28) | p.px(3, 29), SALT_R[5])
    p.seg(p.rect(1, 3, 13, 4), TAR_R, top=1, bottom=1, back=0, outline_color=OUT)
    p.put(p.line((4, 8), (7, 5)), TAR_R[4])
    p.put(p.rect(1, 3, 2, 3) | p.rect(12, 3, 13, 3), BRASS_R[5])
    ang = 0.0 if f is None else (0.42, 0.18, -0.3, -0.42, -0.12, 0.3)[f % 6]
    px_, py = 9.5, 5.5
    c, s = K.cos(ang), K.sin(ang)

    def at(x, y):
        return (px_ + x * c - y * s, py + x * s + y * c)
    p.put(p.line((9, 5), at(0, 2)), BRASS_R[3])
    clap = at((0 if f is None else -3.4 * s), 12.2)
    p.seg(p.ell(clap[0], clap[1], 1.2, 1.2), VERD_R, top=1, bottom=0, back=0, outline_color=OUT)
    bell = p.poly([at(-1.6, 1.4), at(1.6, 1.4), at(2.7, 4), at(3.0, 8), at(4.4, 10.6), at(-4.4, 10.6), at(-3.0, 8), at(-2.7, 4)])
    p.seg(bell, BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    band = p.line(at(-2.8, 6.4), at(2.8, 6.4)) & bell
    p.put(band, VERD_R[3])
    p.put(p.line(at(1.2, 2.6), at(1.7, 8.4)) & bell, BRASS_R[6])
    if f is not None and f % 3 == 0:       # sound ticks on the strike frames
        for x, y in ((14, 8), (14, 12), (5, 21), (13, 21)):
            p.put(p.rect(x, y, x, y + 1) & _empty(p), FOAM)
    return _calm(p)


def drowned_light(f=0):
    """A spent light adrift: a drop of pale fire with a trailing wick of sparks, breathing."""
    p = Draw(16, 16)
    n = 6
    bob = int(round(K.sin(2 * math.pi * f / n)))
    br = 0.5 + 0.5 * K.cos(2 * math.pi * f / n)
    cx, cy = 8, 9 + bob
    p.put(p.ell(cx, cy, 5.6 + br * 0.6, 5.2 + br * 0.5) & p.rect(1, 1, 14, 14), _alpha(LIGHT_R[4], 34))
    p.put(p.ell(cx, cy, 4.0 + br * 0.4, 3.8 + br * 0.4), _alpha(LIGHT_R[4], 84))
    lean = K.sin(2 * math.pi * f / n + 1.2) * 1.1
    p.put(p.ell(cx, cy, 2.7, 2.6) | p.poly([(cx - 2.3, cy - 0.6), (cx + lean, cy - 6), (cx + 2.3, cy - 0.6)]), LIGHT_R[4])
    p.put(p.ell(cx, cy + 0.2, 1.9, 1.8) | p.poly([(cx - 1.3, cy), (cx + lean * 0.6, cy - 4), (cx + 1.3, cy)]), LIGHT_R[5])
    p.put(p.ell(cx, cy + 0.5, 1.0, 1.0), WHITE)
    # the snuffed wick it still carries
    p.put(p.px(cx, cy + 2) | p.px(cx, cy + 3), LIGHT_R[2])
    for k in range(2):
        y = 14 - ((f + k * 3) % 6) // 2 * 1
        x = (4, 11)[k]
        x += (f // 2) % 2
        p.put(p.rect(x, y - k * 2 - 1, x, y - k * 2), _alpha(LIGHT_R[5], 210))
    return p.rgba


# ---------------------------------------------------------------------------
# Decorative props
# ---------------------------------------------------------------------------

def _lantern(p, cx, y, f):
    """Hanging ferry lantern (9 px wide, 11 high), top centre at (cx, y)."""
    p.seg(p.rect(cx - 2, y + 3, cx + 2, y + 9), BRASS_R, tones=(2, 3, 4))
    p.put(p.rect(cx - 1, y + 4, cx + 1, y + 8), LIGHT_R[4])
    p.put(p.rect(cx, y + 5 - f % 2, cx, y + 8), LIGHT_R[5])
    p.put(p.rect(cx, y + 7, cx, y + 8), LIGHT_R[6])
    p.seg(p.poly([(cx - 3, y + 3), (cx - 0.6, y + 0.2), (cx + 1.6, y + 0.2), (cx + 4, y + 3)]), BRASS_R, tones=(3, 4, 5))


def ferry_boat(f=0):
    """A moored lantern-boat (96x48): a deep round-bellied hull, high curled prow with the lantern
    on its crook, a striped awning astern, an oar shipped along the thwarts."""
    p = Draw(96, 48)
    sway = [0, 1, 0, -1][f % 4]
    # the inside, then the awning on its hoops
    p.put(K.R.polygon(96, 48, [(12, 30), (80, 30), (74, 38), (18, 38)]), TAR_R[1])
    for x in (12, 32):
        p.seg(p.rect(x, 13, x + 2, 34), TAR_R, tones=(2, 3, 4))
    cloth = p.poly(K.spline([(8, 17), (13, 11), (23, 8), (33, 11), (38, 17), (36, 20), (32.6, 18), (28.6, 21), (23, 18.6),
                             (17.4, 21), (13.4, 18), (10, 20)]))
    p.seg(cloth, CORAL_R, radius=7)
    for a, b in ((15, 19), (27, 31)):               # two broad cream stripes, following the fall of the cloth
        strip = cloth & p.poly([(a + 3, 7), (b + (0 if a < 20 else -2), 7), (b, 22), (a, 22)])
        p.put(strip, SALT_R[4])
        p.put(strip & (p.rect(0, 15, 95, 22)), SALT_R[3])
    # cargo: a crate and a net float
    p.seg(p.rect(41, 22, 50, 34), TAR_R, tones=(3, 4, 5), radius=2)
    p.put(p.rect(41, 26, 50, 26), TAR_R[2])
    p.seg(p.ell(56.5, 30, 4.4, 4.4), GLASS_R)
    p.put(p.line((54, 26), (55, 34)) | p.line((59, 27), (58, 34)), ROPE_R[4])
    # hull
    hull = p.poly(K.spline([(3.4, 23), (9, 25), (15, 31.4), (40, 33.6), (66, 32.4), (78, 28), (85, 19), (86, 11), (83, 8.6),
                            (80, 9.6), (79.4, 6), (84, 3.4), (90, 6), (92.6, 13), (91, 25), (85, 37), (76, 45.4), (66, 48.6),
                            (28, 48.6), (15, 45), (8, 36)]))
    p.seg(hull, TAR_R, radius=11)
    xs = np.arange(96)

    def sheer(d):
        """y of a line running d px below the gunwale"""
        return np.interp(xs, [4, 14, 26, 44, 64, 74, 82, 88, 91],
                         [24 + d * 0.9, 31.4 + d * 0.95, 33.6 + d, 34.4 + d, 33 + d, 30.4 + d, 24.6 + d * 0.9, 14 + d * 0.8, 8])
    yy = np.arange(48)[:, None] + 0.5
    for d in (6.5, 10.5):                           # two strake lines, each with a lit upper edge below it
        m = np.abs(yy - sheer(d)) <= 0.5
        p.put(m & hull, TAR_R[2])
        p.put(BK.down(m) & hull & p.rect(20, 0, 82, 47), TAR_R[5])
    rail = (yy >= sheer(-1.6)) & (yy <= sheer(2.4)) & hull
    p.put(rail, TAR_R[5])
    p.put(rail & ~BK.down(rail), TAR_R[6])
    p.put(rail & ~BK.up(rail), TAR_R[2])
    for x in (22, 40, 58, 74):
        p.put(p.rect(x, int(sheer(4.4)[x]), x + 1, int(sheer(4.4)[x])) & hull, BRASS_R[4])
    p.put(p.poly([(2, 21), (8, 23.6), (10, 28), (5, 27.4)]) & hull, BRASS_R[4])        # stern cap
    stem = hull & p.poly([(78, 2), (85, 2), (83.6, 7), (83, 11), (78, 11)])
    p.put(stem, BRASS_R[4])                                                              # curled stem head
    p.put(stem & ~BK.down(stem), BRASS_R[5])
    p.put(p.rect(83, 22, 86, 24) & hull, SALT_R[5])                                      # the painted eye
    p.put(p.rect(84, 23, 85, 24) & hull, OUT)
    # waterline: a worn band of salt, two clusters of barnacles, weed
    p.put(p.rect(19, 46, 33, 47) & hull, SALT_R[3])
    p.put(p.rect(42, 47, 66, 47) & hull, SALT_R[3])
    _barnacles(p, ((27, 45), (62, 45)))
    p.put(p.poly([(35, 43), (37, 43), (38, 48), (34, 48)]) & hull, KELP_R[4])
    p.put(p.rect(36, 44, 36, 47), KELP_R[5])
    # oar
    p.seg(p.cap((22, 29.4), (66, 25.4), 1.1), ROPE_R, tones=(3, 4, 5), radius=1)
    p.seg(p.poly(K.spline([(64, 23.6), (71, 21.4), (77, 22), (76, 25), (66, 27.4)])), ROPE_R, tones=(3, 4, 5))
    # lantern on the crook, mooring line astern
    p.put(p.line((81, 9), (79 + sway, 12)), ROPE_R[5])
    _lantern(p, 78 + sway, 11, f)
    _halo(p, 78.5 + sway, 17.5, 9.5, 50)
    p.put((p.line((4, 27), (1, 35)) | p.line((1, 35), (1, 47))) & _empty(p), ROPE_R[4])
    return p.rgba


def harbour_lamp(f=0):
    """A salt-crusted harbour lantern on a post (16x48). The Wicklure's disguise copies it: post
    3 px wide at x 6-8, collar at y 20, lamp room x 3-11 / y 8-18, hood above."""
    p = Draw(16, 48)
    p.seg(p.rect(6, 20, 8, 46), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.line((8, 22), (8, 42)), TAR_R[5])
    p.seg(p.poly([(2.4, 47.9), (4, 42), (11, 42), (12.8, 47.9)]), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(4, 42, 10, 42), SALT_R[5])
    p.put(p.rect(4, 43, 6, 43) | p.rect(9, 43, 10, 43), SALT_R[4])
    _barnacles(p, ((9, 45),))
    p.put(p.rect(6, 36, 8, 41), SALT_R[3])                              # salt crept up the post
    p.put(p.rect(7, 34, 8, 40) | p.px(8, 33), SALT_R[5])
    p.put(p.rect(5, 30, 9, 30), BRASS_R[3])
    # bracket collar and lamp room
    p.seg(p.poly([(3, 18), (12, 18), (9.6, 21.4), (5.4, 21.4)]), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.seg(p.rect(3, 8, 11, 17), BRASS_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(4, 8, 10, 17), LIGHT_R[2])
    p.put(p.poly(K.spline([(4, 14), (5.4, 9.4), (9.6, 9.4), (11, 14), (9.4, 18), (5.6, 18)])) & p.rect(4, 8, 10, 17), LIGHT_R[3])
    ln = [0, 0.7, 0.2, -0.6][f % 4]
    p.put(p.poly(K.spline([(5, 14.6), (7.4 + ln, 9.2 + f % 2), (10, 14.4), (9, 17.4), (6, 17.4)])), LIGHT_R[4])
    p.put(p.poly(K.spline([(6, 15), (7.6 + ln, 12), (9, 15), (7.5, 17)])), LIGHT_R[5])
    p.put(p.rect(7, 15, 7, 16), LIGHT_R[6])
    p.put(p.line((3, 8), (3, 17)) | p.line((11, 8), (11, 17)), BRASS_R[4])
    p.seg(p.poly([(1, 8), (4.6, 3.6), (10.4, 3.6), (14, 8)]), VERD_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(5, 3, 9, 3), SALT_R[5])
    p.put(p.rect(4, 4, 7, 4), SALT_R[5])
    p.put(p.rect(6, 1, 8, 2), VERD_R[4])
    p.put(p.rect(2, 8, 2, 10) | p.rect(12, 8, 12, 9), SALT_R[4])       # salt icicles off the hood
    post = p.rgba[:41].copy()
    _calm(p)
    p.rgba[:41] = post                                                 # above the foot it stays the Wicklure's
    _halo(p, 7.5, 13, 7.4, 52)
    return p.rgba


def wreck_rib(_f=0):
    """The broken ribs of a lantern-boat rising out of a salt drift (48x64)."""
    p = Draw(48, 64)

    def rib(x0, top, bulge, curl, w, r_):
        """a ship's frame: foot at x0, swelling to the left and curling over at the top"""
        m = np.zeros((64, 48), bool)
        pts = []
        for i in range(17):
            t = i / 16
            x = x0 - bulge * K.sin(t * math.pi * 0.62) + curl * max(0.0, t - 0.45) ** 1.8
            pts.append((x, 61 - (61 - top) * K.sin(t * math.pi / 2) ** 0.92))
        for i, (a, b) in enumerate(zip(pts, pts[1:])):
            m |= p.taper(a, b, w * (1 - i * 0.032), w * (1 - (i + 1) * 0.032))
        p.seg(m & p.rect(1, 1, 46, 63), r_, top=1, bottom=0, back=1, outline_color=OUT)
        return m
    far = _r(K.ramp("140b16", "1c121c", "2c1d24", "3e2a2a", "543a30", "6a4c3a"))
    rib(27, 13, 12, 34, 1.7, far)
    rib(40, 25, 11, 26, 1.6, far)
    a = rib(16, 4, 13, 52, 2.7, TAR_R)
    b = rib(30, 17, 12, 40, 2.5, TAR_R)
    c = rib(42, 32, 10, 30, 2.3, TAR_R)
    # two strakes still pegged across
    s1 = p.poly([(2, 36), (24, 38.5), (23, 42.5), (2, 40)])
    p.seg(s1, TAR_R, top=1, bottom=1, back=1, outline_color=OUT, details=[(p.line((3, 38), (22, 40)), 3)])
    s2 = p.poly([(4, 48), (40, 50), (43, 54), (6, 52)])
    p.seg(s2, TAR_R, top=1, bottom=1, back=1, outline_color=OUT, details=[(p.line((6, 50), (40, 52)), 3)])
    for x, y in ((4, 38), (13, 39), (19, 40), (9, 50), (22, 51), (36, 52)):
        p.put(p.rect(x, y, x + 1, y), BRASS_R[5])
        p.put(p.rect(x, y + 1, x + 1, y + 1), BRASS_R[3])
    # weed and net hung from the ribs
    for x, y, ln in ((17, 5, 11), (29, 18, 9), (40, 33, 7)):
        for i in range(ln):
            u = x + int(round(K.sin(i * 0.7)))
            p.put(p.rect(u, y + i, u + (i < ln - 3), y + i) & _empty(p), KELP_R[4 if i > 3 else 3])
    for m in (a, b, c):                 # salt settled on the tips
        tip = m & ~R.shift(m, 0, 1)
        tip &= R.shift(tip, 1, 0) | R.shift(tip, -1, 0)             # level runs only
        p.put(tip & p.rect(0, 0, 47, 36), SALT_R[5])
    # keel buried in a salt drift
    drift = p.poly([(1, 63.9), (5, 59.6), (14, 57.6), (24, 59.8), (33, 57.4), (42, 59.6), (46.6, 63.9)])
    p.seg(drift, SALT_R, top=1, bottom=1, back=1, outline_color=OUT)
    _barnacles(p, ((13, 52), (31, 53)))
    return _calm(p)


def mooring_post(_f=0):
    """A mooring post with a rope made fast and a tide-line of barnacles (16x32)."""
    p = Draw(16, 32)
    p.seg(p.rect(5, 8, 11, 31), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.line((8, 9), (8, 31)), TAR_R[3])
    p.put(p.line((10, 9), (10, 31)), TAR_R[5])
    p.seg(p.poly([(3.6, 8), (5, 4), (12, 4), (13.4, 8)]), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.rect(5, 3, 11, 3), SALT_R[5])
    p.put(p.rect(4, 4, 7, 4), SALT_R[5])
    for k, y in enumerate((13, 15, 17)):
        turn = p.rect(4, y, 12, y + 1)
        p.seg(turn, ROPE_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.seg(p.cap((12.5, 18), (13.4, 24), 0.8), ROPE_R, top=0, bottom=0, back=1, outline_color=OUT)
    p.put(p.px(12, 25) | p.px(13, 26) | p.px(14, 25), ROPE_R[5])
    _barnacles(p, ((6, 27),))
    p.put(p.px(11, 30) | p.px(10, 31) | p.px(11, 31), KELP_R[5])
    return _calm(p)


def diving_bell(f=0):
    """An old diving bell set down on its weights (48x64): verdigris copper, one lit port."""
    p = Draw(48, 64)
    # chain up out of frame
    for y in (1, 5):
        p.put(p.rect(23, y, 25, y + 2) & ~p.px(24, y + 1), VERD_R[3])
        p.put(p.rect(24, y + 2, 24, y + 3), VERD_R[2])
    ring = p.ell(24.5, 11.5, 3.4, 3.0) & ~p.ell(24.5, 11.5, 1.7, 1.4)
    p.seg(ring, BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.ell(24.5, 11.5, 1.7, 1.4), OUT)
    # legs with cast weights
    for x in (9, 23, 37):
        p.seg(p.rect(x, 50, x + 2, 58), TAR_R, top=0, bottom=0, back=1, outline_color=OUT)
        p.seg(p.poly([(x - 3, 63.9), (x - 2, 58), (x + 5, 58), (x + 6, 63.9)]), VERD_R, top=1, bottom=1, back=1,
              outline_color=OUT)
    p.put(p.rect(12, 52, 36, 57) & _empty(p), hx("0b1614"))
    body = p.poly([(17, 15), (32, 15), (37, 21), (40, 34), (42, 48), (7, 48), (9, 34), (12, 21)])
    p.seg(body, VERD_R, radius=13)
    for y0, y1 in ((22, 23), (45, 47)):         # brass hoops
        band = body & p.rect(0, y0, 47, y1)
        p.put(band, BRASS_R[4])
        p.put(band & p.rect(0, y0, 47, y0), BRASS_R[5])
        p.put(band & p.rect(0, y1, 47, y1), BRASS_R[3])
    for x in range(10, 41, 6):
        p.put(p.rect(x, 46, x + 1, 46) & body, BRASS_R[6])
    # porthole, the light of a lamp somebody left on
    p.seg(p.ell(24.5, 34, 7.2, 7.2), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    p.put(p.ell(24.5, 34, 5.2, 5.2), OUT)
    p.put(p.ell(24.5, 34, 4.6, 4.6), LIGHT_R[2] if f % 4 != 2 else hx("2f4c18"))
    p.put(p.ell(24.5, 35, 3.2, 3.0), LIGHT_R[3])
    p.put(p.ell(24.5, 35.4, 1.9, 1.7), LIGHT_R[4])
    p.put(p.rect(24, 35, 25, 35), LIGHT_R[6])
    p.put(p.px(22, 31) | p.px(21, 32), FOAM)
    for a in range(0, 360, 60):
        x, y = int(24.5 + 6.2 * K.cos(math.radians(a))), int(34 + 6.2 * K.sin(math.radians(a)))
        p.put(p.rect(x, y, x + (1 if a % 180 else 0), y + (0 if a % 180 else 1)), BRASS_R[6])
    # weathering: salt runs and barnacles
    p.put((p.rect(13, 24, 14, 29) | p.rect(13, 30, 13, 33) | p.rect(34, 24, 35, 26) | p.rect(34, 27, 34, 30)) & body, SALT_R[4])
    _barnacles(p, ((13, 41), (17, 42), (36, 42), (38, 61)))
    p.put(p.rect(18, 15, 31, 15), SALT_R[5])
    p.put(p.rect(19, 16, 22, 16) | p.rect(27, 16, 29, 16) | p.rect(20, 17, 20, 18), SALT_R[4])
    return _calm(p)


def net_rack(f=0):
    """A drying rack with a net, cork floats and one forgotten fish (32x48)."""
    p = Draw(32, 48)
    for x, lean in ((3, 1), (27, -1)):
        p.seg(p.poly([(x + lean, 6), (x + 2 + lean, 6), (x + 2, 47.9), (x, 47.9)]), TAR_R, top=1, bottom=0, back=1,
              outline_color=OUT)
    sway = [0, 0, 1, 1][f % 4]
    net = np.zeros((48, 32), bool)
    for x in range(6, 27):
        t = (x - 6) / 20
        low = 25 + 9 * K.sin(math.pi * t) + (3 if x > 18 else 0)
        for y in range(9, int(low)):
            sx = x + (sway if y > 22 else 0)
            if ((x + y) % 6 == 0 or (x - y) % 6 == 0) and sx < 27:
                net[y, sx] = True
    p.put(R.shift(net, 1, 1) & _empty(p), hx("0c0a0c"))
    p.put(net, ROPE_R[4])
    p.put(net & p.rect(0, 9, 31, 14), ROPE_R[5])
    p.seg(p.rect(2, 6, 29, 8), TAR_R, top=1, bottom=1, back=1, outline_color=OUT)
    for x in (7, 15, 23):               # lashings
        p.put(p.rect(x, 6, x + 1, 9), ROPE_R[5])
    for x, y, r_ in ((9, 26, CLAY_R), (14, 32, SALT_R), (20, 34, CLAY_R)):
        p.seg(p.ell(x + sway, y, 1.9, 1.6), r_, top=1, bottom=1, back=0, outline_color=OUT)
    # a dried fish on a peg
    p.put(p.line((25, 9), (25, 12)), ROPE_R[4])
    fish = p.ell(25, 16.5, 1.9, 3.8) | p.poly([(23, 23), (25, 19.4), (27, 23)])
    p.seg(fish & p.rect(0, 0, 27, 47), SALT_R, tones=(3, 4, 5))
    for x in (2, 27):
        p.put(p.rect(x, 46, x + 2, 47) & ~_empty(p), SALT_R[4])
    # a tub of floats at the foot
    p.seg(p.poly([(10, 41), (21, 41), (20, 47.9), (11, 47.9)]), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(11, 44, 20, 44), BRASS_R[4])
    p.seg(p.ell(13, 39.6, 1.8, 1.8), GLASS_R, outline_color=OUT)
    p.seg(p.ell(17.6, 39.2, 2.1, 2.1), GLASS_R, outline_color=OUT)
    p.put(p.rect(17, 38, 18, 38) | p.rect(12, 39, 13, 39), FOAM)
    _calm(p)
    p.put(p.px(25, 14), OUT)            # the fish's eye
    return p.rgba


def lock_gate_wheel(ang=0.0):
    """The hand-wheel that works a lock gate, on a stone-footed stand (32x32)."""
    p = Draw(32, 32)
    p.seg(p.poly([(9, 31.9), (12, 16), (20, 16), (23, 31.9)]), TAR_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.seg(p.poly([(5, 31.9), (7, 27.6), (25, 27.6), (27, 31.9)]), CORAL_R, top=1, bottom=0, back=1, outline_color=OUT)
    p.put(p.rect(7, 27, 24, 27), SALT_R[5])
    p.put(p.rect(8, 28, 11, 28) | p.rect(19, 28, 22, 28), SALT_R[4])
    for k in range(6):                  # handles poking past the rim
        a = ang + k * math.pi / 3
        c, s = K.cos(a), K.sin(a)
        p.seg(p.cap((16 + 2 * c, 13.5 + 2 * s), (16 + 10.4 * c, 13.5 + 10.4 * s), 1.05), TAR_R, top=1, bottom=0, back=0,
              outline_color=OUT)
    rim = p.ell(16, 13.5, 9.0, 9.0) & ~p.ell(16, 13.5, 6.8, 6.8)
    p.seg(rim, VERD_R, radius=1.6)
    p.seg(p.ell(16, 13.5, 2.9, 2.9), BRASS_R, top=1, bottom=1, back=1, outline_color=OUT)
    # one handle painted, so the turning reads
    p.put(p.ell(16 + 10.4 * K.cos(ang), 13.5 + 10.4 * K.sin(ang), 1.4, 1.4), LIGHT_R[4])
    return p.rgba


_WHEEL = math.radians(-60)

PROPS = {
    "water_surface": dict(cell=(16, 8), anchor=[0, 2], collision=None, rows=lambda: [
        ("idle", [water_surface(f) for f in range(6)], 8, True)],
        note="one tile of the Slackwater's water line, seamless in x and looping: put row 2 of the cell on the "
             "surface height, repeat it across the basin, and fill below the cell with body colour (31,82,70,140) "
             "fading to (14,47,42,180) over the first 60 px"),
    "water_bubble": dict(cell=(8, 8), anchor=[4, 4], collision=None, rows=lambda: [
        ("rise", [water_bubble(f) for f in range(4)], 6, False)],
        note="rising bubble before the tide turns: grows for 3 frames, pops on the last"),
    "tide_gauge": dict(cell=(16, 64), anchor=[8, 63], collision=None, rows=lambda: [
        ("low", [tide_gauge("low", f) for f in range(2)], 2, True),
        ("turning", [tide_gauge("turning", f) for f in range(6)], 8, True),
        ("high", [tide_gauge("high", f) for f in range(2)], 2, True)],
        note="tide post: its light stands at the foot (low), climbs with a blinking lamp (turning), or stands at the "
             "top with the lamp lit (high)"),
    "tide_bell": dict(cell=(16, 32), anchor=[2, 31], collision=None, rows=lambda: [
        ("idle", [tide_bell()], 1, False),
        ("ring", [tide_bell(f) for f in range(6)], 12, True)],
        note="bell on a bracket post (post at the left); rings while the tide turns"),
    "drowned_light": dict(cell=(16, 16), anchor=[8, 8], collision=None, rows=lambda: [
        ("idle", [drowned_light(f) for f in range(6)], 7, True)],
        note="a spent light adrift (float it over water; light colour e6ff80)"),
    "ferry_boat": dict(cell=(96, 48), anchor=[48, 47], collision=None, rows=lambda: [
        ("idle", [ferry_boat(f) for f in range(4)], 4, True)],
        note="moored lantern-boat, prow to the right; lamp at (78, 17)"),
    "harbour_lamp": dict(cell=(16, 48), anchor=[8, 47], collision=None, rows=lambda: [
        ("idle", [harbour_lamp(f) for f in range(4)], 6, True)],
        note="salt-crusted lantern on a post (what the Wicklure imitates); lamp at (7, 13)"),
    "wreck_rib": dict(cell=(48, 64), anchor=[24, 63], collision=None, rows=lambda: [
        ("idle", [wreck_rib()], 1, False)]),
    "mooring_post": dict(cell=(16, 32), anchor=[8, 31], collision=None, rows=lambda: [
        ("idle", [mooring_post()], 1, False)]),
    "diving_bell": dict(cell=(48, 64), anchor=[24, 63], collision=None, rows=lambda: [
        ("idle", [diving_bell(f) for f in range(4)], 3, True)],
        note="lit porthole at (24, 34)"),
    "net_rack": dict(cell=(32, 48), anchor=[16, 47], collision=None, rows=lambda: [
        ("idle", [net_rack(f) for f in range(4)], 3, True)]),
    "lock_gate_wheel": dict(cell=(32, 32), anchor=[16, 31], collision=None, rows=lambda: [
        ("idle", [lock_gate_wheel(_WHEEL)], 1, False),
        ("turn", [lock_gate_wheel(_WHEEL + k * math.pi / 6) for k in range(12)], 12, True)],
        note="hand-wheel of a lock gate"),
}

EDGE_OK = {k: ("bottom",) for k in PROPS}
EDGE_OK.update({"water_surface": ("top", "bottom", "left", "right"), "water_bubble": (), "drowned_light": (),
                "tide_gauge": ("bottom", "left", "right"), "harbour_lamp": ("bottom", "left", "right"),
                "tide_bell": ("bottom", "left", "right"), "wreck_rib": ("bottom", "left", "right")})
