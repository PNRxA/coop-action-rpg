"""Paper-doll part drawing.

Every layer is drawn from the shared Skeleton (rig.py). Each part is a list of
*segments*; every segment lives in a depth *slot* so that layers stacked in
fixed engine order still look right:

    -1 behind-body (cape, hair_back)   0 back leg   1 back arm   2 front leg
     3 torso/hips                       4 head      5 front arm  6 weapon

After drawing, every non-body layer is masked against the body: a pixel of a
layer in slot s is erased where the body has a pixel in a higher slot. That is
what lets e.g. the front forearm show over a jacket, while the engine simply
stacks PNGs in the fixed order.

To add a variant: write a function (sk, cv) -> None that calls cv.seg(...) and
register it in the VARIANTS table at the bottom.
"""
from __future__ import annotations

import contextlib
import dataclasses
import math

import numpy as np

import raster as R
from palette import (GREY, STEEL_RAMP, GOLD_RAMP, WOOD_RAMP, LEATHER_RAMP,
                     CRYSTAL_RAMP, INK, WHITE, hx)
from rig import CELL

W = H = CELL
# Back to front. Round 3 added `hip` (belt / held accessories), `mouth` and `brows` (the face
# split into eyes, mouth and brows) and `face_acc` (masks, glasses, scarves, face paint).
LAYERS = ["cape", "hair_back", "body", "bottom", "top", "hip", "face", "mouth", "brows",
          "face_acc", "hair", "headgear", "weapon"]
TINTED = {"cape": "cloth", "hair_back": "hair", "body": "skin", "bottom": "cloth",
          "top": "cloth", "hip": "cloth", "face": None, "mouth": None, "brows": "hair",
          "face_acc": "cloth", "hair": "hair", "headgear": "cloth", "weapon": None}

# Dye channels of the `_dye.png` mask that goes with a sheet (see characters.py):
PRIMARY, SECONDARY, TRIM = 0, 1, 2


class Canvas:
    """One 48x48 frame of one layer. Besides the colour it records, per pixel, the dye channel
    (primary / secondary / trim, or a secondary *weight* for gradients such as hair tips),
    whether the pixel glows (stays lit in the dark) and whether a pattern overlay may print on
    it. Drawing calls take the current defaults (`ch`, `glow`), see `channel()`."""

    def __init__(self):
        self.rgba = np.zeros((H, W, 4), dtype=np.uint8)
        self.slot = np.full((H, W), -99, dtype=np.int16)
        self.dye = np.zeros((H, W, 3), dtype=np.uint8)   # R secondary w, G trim w, B glow
        self.pat = np.zeros((H, W), dtype=bool)
        self.ch = PRIMARY
        self.glow = False
        self.patternable = True

    @contextlib.contextmanager
    def channel(self, ch=None, glow=None, pattern=None):
        old = (self.ch, self.glow, self.patternable)
        if ch is not None:
            self.ch = ch
        if glow is not None:
            self.glow = glow
        if pattern is not None:
            self.patternable = pattern
        try:
            yield self
        finally:
            self.ch, self.glow, self.patternable = old

    def _tag(self, mask, ch, glow, pattern=True):
        self.dye[mask] = (255 if ch == SECONDARY else 0, 255 if ch == TRIM else 0,
                          255 if glow else 0)
        self.pat[mask] = pattern and self.patternable and ch == PRIMARY and not glow

    def put(self, mask, color, slot, ch=None, glow=None):
        self.rgba[mask] = color
        self.slot[mask] = slot
        self._tag(mask, self.ch if ch is None else ch, self.glow if glow is None else glow)

    def paint(self, mask, ch=None, glow=None):
        """Re-tags already drawn pixels (e.g. a belt drawn as a detail becomes trim)."""
        m = mask & (self.rgba[..., 3] > 0)
        self._tag(m, self.ch if ch is None else ch, self.glow if glow is None else glow)

    def seg(self, mask, slot, ramp=GREY, top=1, bottom=1, back=1, front=0,
            outline=True, base=None, details=(), diag=False, ch=None, glow=None):
        """Draw a shaded, outlined segment. details: list of (mask, ramp_index)."""
        if not mask.any():
            return
        ch = self.ch if ch is None else ch
        glow = self.glow if glow is None else glow
        if outline:
            ring = R.dilate(mask, diag=diag) & ~mask
            self.rgba[ring] = ramp[1]
            self.slot[ring] = slot
            # Outlines keep their channel (a dyed trim gets a dyed edge) but never glow or
            # carry a pattern.
            self._tag(ring, ch, False, pattern=False)
        idx = R.shade_index(mask, top=top, bottom=bottom, back=back, front=front)
        if base is not None:
            idx[mask] = np.clip(idx[mask] + (base - 4), 1, 6)
        for dm, di in details:
            idx[dm & mask] = di
        for k in range(1, 7):
            m = mask & (idx == k)
            if m.any():
                self.put(m, ramp[k], slot, ch=ch, glow=glow)

    def erase(self, mask):
        self.rgba[mask] = 0
        self.slot[mask] = -99
        self.dye[mask] = 0
        self.pat[mask] = False


# ---------------------------------------------------------------------------
# Coordinate frames
# ---------------------------------------------------------------------------

class Frame:
    """Local frame: x = forward, y = down, rotated by deg (+ = tilt forward)."""

    def __init__(self, origin, deg):
        self.o = origin
        self.r = math.radians(deg)
        self.c, self.s = math.cos(self.r), math.sin(self.r)

    def p(self, x, y):
        return (self.o[0] + x * self.c - y * self.s, self.o[1] + x * self.s + y * self.c)

    def poly(self, pts):
        return R.polygon(W, H, [self.p(*q) for q in pts])

    def ell(self, x, y, rx, ry, rot=0.0):
        c = self.p(x, y)
        return R.ellipse(W, H, c[0], c[1], rx, ry, self.r + rot)

    def cap(self, a, b, r):
        return R.capsule(W, H, self.p(*a), self.p(*b), r)

    def taper(self, a, b, r0, r1):
        return R.tapered(W, H, self.p(*a), self.p(*b), r0, r1)

    def line(self, a, b):
        return R.line(W, H, self.p(*a), self.p(*b))


def head_frame(sk):
    return Frame(sk.head, sk.head_rot)


def torso_frame(sk):
    # origin at hip, x = forward, y = down (so up the torso is negative y)
    deg = math.degrees(math.atan2(sk.up[0], -sk.up[1]))
    return Frame(sk.hip, deg)


HEAD_RX, HEAD_RY = 5.5, 5.0


def hat_frame(sk, bottom=0.0):
    """Headgear frame. Follows the head unless the pose knocks the hat off:
    pose.hat = (x, y, rot, mode); mode 'air' -> origin at (x, y); mode 'ground' -> the
    hat rests with its lowest point (local y = bottom) on y."""
    h = sk.pose.hat
    if h is None:
        return head_frame(sk)
    x, y, rot, mode = h
    if mode == "ground":
        r = math.radians(rot)
        y = y - bottom * math.cos(r)
    return Frame((x, y), rot)


# ---------------------------------------------------------------------------
# Body (skin) - single variant, defines the silhouette everything fits onto
# ---------------------------------------------------------------------------

def leg_mask(sk, front, r_th=1.6, r_sh=1.4, r_ft=1.1, foot=True, t0=0.0, t1=1.0):
    hp, kn, an, to = ((sk.hip_f, sk.knee_f, sk.ank_f, sk.toe_f) if front else
                      (sk.hip_b, sk.knee_b, sk.ank_b, sk.toe_b))
    m = R.capsule(W, H, hp, kn, r_th) | R.capsule(W, H, kn, an, r_sh)
    if foot:
        m |= R.capsule(W, H, an, to, r_ft)
    return m


def arm_mask(sk, front, r_up=1.2, r_lo=1.05, hand=1.35):
    sh, el, hd = ((sk.sh_f, sk.el_f, sk.hand_f) if front else (sk.sh_b, sk.el_b, sk.hand_b))
    m = R.capsule(W, H, sh, el, r_up) | R.capsule(W, H, el, hd, r_lo)
    if hand:
        m |= R.ellipse(W, H, hd[0], hd[1], hand, hand)
    return m


def torso_mask(sk, grow=0.0, hem=-1.2, top=7.0):
    F = torso_frame(sk)
    g = grow
    pts = [(-2.9 - g, -top - g * 0.5), (2.4 + g, -top - g * 0.5), (2.9 + g, -top + 1.5),
           (2.3 + g, -3.0), (2.8 + g, 0.0), (2.6 + g, -hem),
           (-2.7 - g, -hem), (-3.0 - g, 0.0), (-2.6 - g, -3.0), (-3.2 - g, -top + 1.5)]
    return F.poly(pts)


def draw_body(sk, cv, v):
    cv.seg(leg_mask(sk, False), 0, base=3)
    cv.seg(arm_mask(sk, False), 1, base=3)
    cv.seg(leg_mask(sk, True), 2)
    F = torso_frame(sk)
    neck = R.capsule(W, H, sk.neck, R.add(sk.neck, sk.up, 1.5), 1.3)
    cv.seg(torso_mask(sk) | neck, 3, bottom=1)
    hf = head_frame(sk)
    head = hf.ell(0, 0, HEAD_RX, HEAD_RY)
    ear = hf.ell(-0.6, 0.9, 1.0, 1.4)
    cv.seg(head, 4, top=1, bottom=2, back=1,
           details=[(ear & ~hf.ell(-0.6, 0.7, 0.5, 0.8), 3)])
    cv.seg(arm_mask(sk, True), 5)


# ---------------------------------------------------------------------------
# Face (own colour)
# ---------------------------------------------------------------------------

EYE = hx("2a2040")
EYE_HI = WHITE
BLUSH = hx("e88a8a")
MOUTH = hx("7a3a44")


def _px(hf, x, y):
    p = hf.p(x, y)
    m = R.empty(W, H)
    xi, yi = int(math.floor(p[0])), int(math.floor(p[1]))
    if 0 <= xi < W and 0 <= yi < H:
        m[yi, xi] = True
    return m


def draw_face(sk, cv, v):
    hf = head_frame(sk)
    expr = sk.pose.face
    # eye columns (local x): back eye ~1.2, front eye ~3.8; eye row y 0..1
    ex = [2.1, 4.4]
    if expr == "hurt":
        for x in ex:
            cv.put(_px(hf, x - 0.5, 0.2) | _px(hf, x + 0.5, 0.9) | _px(hf, x - 0.5, 1.6), EYE, 4)
        cv.put(_px(hf, 3.0, 3.2) | _px(hf, 3.9, 3.2), MOUTH, 4)
        return
    if expr == "dead":
        for x in ex:
            cv.put(_px(hf, x - 0.5, 0.0) | _px(hf, x + 0.5, 1.0) | _px(hf, x + 0.5, 0.0)
                   | _px(hf, x - 0.5, 1.0), EYE, 4)
        return
    if v == 1:     # round bright eyes
        for x in ex:
            cv.put(_px(hf, x, 0.1) | _px(hf, x, 1.1), EYE, 4)
        cv.put(_px(hf, ex[1], 0.1), EYE_HI, 4)
        cv.put(_px(hf, 3.3, 3.3), MOUTH, 4)
        cv.put(_px(hf, 4.5, 2.3), BLUSH, 4)
    elif v == 2:   # determined: brows + narrowed eyes
        for x in ex:
            cv.put(_px(hf, x, 1.0) | _px(hf, x + 0.9, 1.0), EYE, 4)
            cv.put(_px(hf, x - 0.4, -0.6), EYE, 4)
            cv.put(_px(hf, x + 0.6, -0.1), EYE, 4)
        cv.put(_px(hf, 3.2, 3.3) | _px(hf, 4.1, 3.3), MOUTH, 4)
    else:          # big gem eyes, coloured iris
        iris = hx("3fb3b8")
        for x in ex:
            cv.put(_px(hf, x, -0.4) | _px(hf, x, 0.6) | _px(hf, x, 1.6), EYE, 4)
            cv.put(_px(hf, x, 0.6) | _px(hf, x, 1.6), iris, 4)
            cv.put(_px(hf, x, -0.4), EYE_HI, 4)
        cv.put(_px(hf, 3.5, 3.4), MOUTH, 4)


# ---------------------------------------------------------------------------
# Hair (+ hair_back)
# ---------------------------------------------------------------------------

def _hair_cap(hf, low_back=2.6, grow=0.0):
    cap = hf.ell(-0.5, -1.0, 6.1 + grow, 5.3 + grow)
    cut = hf.poly([(0.2, -1.0), (2.5, -2.0), (8, -1.7), (8, 9), (-1.2, 9), (-1.2, low_back),
                   (-0.2, 0.6)])
    return cap & ~cut


def _strands(hf, pts_list):
    m = R.empty(W, H)
    for a, b in pts_list:
        m |= hf.line(a, b)
    return m


def hair_scruffy(sk, cv):
    hf = head_frame(sk)
    sw, lift = sk.pose.hair
    m = _hair_cap(hf, 1.8)
    m |= hf.poly([(-5.0, -2.5), (-8.7 - sw, -3.5 - lift * .3), (-5.3, -5.0)])
    m |= hf.poly([(-4.0, -4.6), (-6.8 - sw * .6, -7.6 - lift * .3), (-1.5, -6.0)])
    m |= hf.poly([(-1.5, -5.6), (-0.8, -8.9 - lift * .2), (1.8, -5.6)])
    m |= hf.poly([(1.0, -5.0), (3.6, -7.0), (3.8, -3.2)])
    m |= hf.poly([(0.6, -2.6), (1.9, 0.3), (2.9, -2.4)])
    m |= hf.poly([(2.6, -2.6), (4.4, -0.2), (5.4, -2.1)])
    m |= hf.poly([(-5.5, -0.5), (-7.6 - sw, 1.0), (-5.2, 1.8)])
    m = R.clean(m)
    det = _strands(hf, [((-3.0, -3.5), (-1.5, -1.5)), ((0.5, -4.5), (1.0, -3.0))])
    cv.seg(m, 4, top=1, bottom=1, back=1, details=[(det, 3), (hf.line((-4.0, -3.4), (-1.5, -4.4)), 6)])


def hair_bob(sk, cv):
    hf = head_frame(sk)
    sw, lift = sk.pose.hair
    m = hf.ell(-0.7, -0.9, 6.2, 5.4)
    cut = hf.poly([(0.3, -1.3), (6.0, -1.2), (9, 0), (9, 9), (0.4, 9), (0.4, 1.0)])
    m &= ~cut
    # straight fringe
    m |= hf.poly([(0.0, -5.2), (4.5, -4.8), (6.2, -2.4), (6.0, -1.1), (0.5, -1.1)])
    # rounded bottom that curls under at jaw level
    m |= hf.ell(-3.0 - sw * .4, 1.4 - lift * .3, 3.7, 3.0)
    m |= hf.ell(-0.6, 2.0, 1.1, 2.6)
    m = R.clean(m)
    det = _strands(hf, [((1.6, -4.0), (1.8, -1.6)), ((3.6, -3.8), (3.9, -1.6)),
                        ((-2.0, -1.0), (-2.4, 2.6)), ((-4.5, -1.5), (-5.4, 2.6))])
    shine = hf.line((-4.5, -3.6), (-1.5, -4.6))
    cv.seg(m, 4, top=1, bottom=2, back=1, details=[(det, 3), (shine, 6)])


def hair_long(sk, cv):
    hf = head_frame(sk)
    m = _hair_cap(hf, 3.5, grow=0.2)
    # side-swept fringe covering top of forehead
    m |= hf.poly([(-0.5, -5.2), (3.0, -5.0), (5.9, -2.6), (5.0, -1.5), (2.0, -2.2), (0.6, -0.4)])
    m |= hf.poly([(-1.6, 0.0), (0.3, 0.3), (0.1, 5.5), (-1.8, 5.0)])
    m = R.clean(m)
    det = _strands(hf, [((0.5, -4.5), (2.5, -2.5)), ((-2.5, -3.8), (-3.5, 1.0))])
    cv.seg(m, 4, top=1, bottom=1, back=1, details=[(det, 3), (hf.line((-4.6, -2.6), (-2.0, -4.4)), 6)])


def hair_back_long(sk, cv):
    hf = head_frame(sk)
    sw, lift = sk.pose.hair
    tail_x = -4.0 - sw * 1.1
    tail_y = 11.0 - lift * 1.4
    m = hf.poly([(-5.8, -2.0), (-1.0, -1.0), (-0.2, 5.0), (tail_x + 3.6, tail_y - 0.8),
                 (tail_x + 2.0, tail_y + 0.6), (tail_x + 0.5, tail_y - 0.5),
                 (tail_x - 0.9, tail_y + 0.4), (tail_x - 1.6, tail_y - 1.6), (-6.6, 4.0)])
    m = R.clean(m)
    det = _strands(hf, [((-3.0, 1.0), (tail_x + 1.5, tail_y - 1.5)),
                        ((-5.0, 2.0), (tail_x - 0.5, tail_y - 2.5))])
    cv.seg(m, -1, top=1, bottom=1, back=1, base=4, details=[(det, 3)])


def hair_pony(sk, cv):
    hf = head_frame(sk)
    m = _hair_cap(hf, 2.0, grow=-0.1)
    m |= hf.poly([(0.2, -4.8), (4.0, -4.4), (5.8, -2.2), (3.4, -2.6), (2.4, -0.8), (1.2, -2.6)])
    m = R.clean(m)
    tie = hf.ell(-5.3, -3.0, 1.1, 1.1)
    det = _strands(hf, [((-1.5, -4.5), (-4.0, -3.0)), ((-1.0, -2.5), (-4.0, -2.5))])
    cv.seg(m, 4, top=1, bottom=1, back=1, details=[(det, 3), (tie, 2)])


def hair_back_pony(sk, cv):
    hf = head_frame(sk)
    sw, lift = sk.pose.hair
    a = (-5.6, -3.2)
    mid = (-8.0 - sw * 0.9, -0.5 - lift * 0.8)
    end = (-8.2 - sw * 1.8, 5.5 - lift * 1.8)
    m = hf.taper(a, mid, 2.0, 2.2) | hf.taper(mid, end, 2.2, 0.6)
    m = R.clean(m)
    det = _strands(hf, [(( -6.5, -2.0), (mid[0], mid[1] + 2.0))])
    cv.seg(m, -1, top=1, bottom=1, back=1, details=[(det, 3)])


# ---------------------------------------------------------------------------
# Headgear (tintable)
# ---------------------------------------------------------------------------

def hat_cap(sk, cv):
    hf = hat_frame(sk, -0.9)
    dome = hf.ell(-0.4, -1.8, 6.3, 4.6) & ~hf.poly([(-9, -1.0), (9, -1.6), (9, 9), (-9, 9)])
    brim = hf.poly([(1.0, -2.7), (8.4, -2.0), (8.0, -0.9), (1.0, -1.3)])
    band = hf.poly([(-7, -3.0), (7, -3.4), (7, -2.4), (-7, -2.0)])
    cv.seg(dome, 4, top=1, bottom=1, back=1, details=[(band & dome, 3)])
    cv.seg(brim, 4, top=1, bottom=1, back=0, base=3)
    # little sprig/feather on the back
    fe = hf.taper((-3.5, -4.4), (-8.6, -5.6), 1.1, 0.5)
    cv.seg(fe, 4, top=1, bottom=0, back=0, base=5)


def hat_witch(sk, cv):
    hf = hat_frame(sk, -1.5)
    sw, lift = sk.pose.hair
    brim = hf.ell(0.0, -3.2, 8.0, 1.7)
    tip = (-5.5 - sw * 0.8, -12.0 - lift * 0.3)
    cone = hf.poly([(-4.6, -3.6), (4.4, -3.6), (1.0, -9.0), tip, (-3.0, -8.0)])
    cone = R.clean(cone)
    band = hf.poly([(-5, -5.3), (5, -5.3), (5, -3.6), (-5, -3.6)]) & cone
    cv.seg(cone, 4, top=1, bottom=1, back=1, details=[(band, 3)])
    cv.seg(brim, 4, top=1, bottom=1, back=0, base=4)
    buckle = _px(hf, 1.4, -4.8) | _px(hf, 2.4, -4.8)
    cv.put(buckle & cone, GREY[6], 4)


def hat_helm(sk, cv):
    hf = hat_frame(sk, 4.6)
    dome = hf.ell(-0.4, -0.9, 6.4, 5.6)
    face_open = hf.poly([(0.8, -1.6), (9, -1.9), (9, 9), (0.9, 9)])
    cheek = hf.poly([(-1.0, -1.0), (0.9, -1.0), (1.2, 4.2), (-0.8, 4.4)])
    dome = (dome & ~face_open) | (cheek & hf.ell(-0.4, -0.9, 6.4, 5.8))
    nose = hf.poly([(1.0, -2.6), (6.4, -2.4), (6.4, -1.5), (1.0, -1.6)])
    ridge = hf.line((-5.5, -2.0), (3.0, -5.5))
    rivets = _px(hf, -3.2, 1.6) | _px(hf, 0.5, 2.3)
    m = dome | nose
    cv.seg(m, 4, top=1, bottom=1, back=1, base=4,
           details=[(ridge, 5), (rivets, 6), (hf.line((-1.2, -1.0), (-0.8, 4.0)), 3)])
    # curved horns (back one darker)
    hb = hf.taper((-3.8, -3.6), (-5.6, -7.0), 1.3, 0.9) | hf.taper((-5.6, -7.0), (-4.0, -9.6), 0.9, 0.3)
    hfm = hf.taper((-1.0, -4.6), (-2.4, -8.6), 1.5, 1.0) | hf.taper((-2.4, -8.6), (-0.4, -11.4), 1.0, 0.3)
    cv.seg(hb, 4, base=3, top=0)
    cv.seg(hfm, 4, top=1, bottom=0, back=1, base=5)


# ---------------------------------------------------------------------------
# Tops (tintable)
# ---------------------------------------------------------------------------

def _sleeve(sk, front, frac, r=1.6):
    sh, el, hd = ((sk.sh_f, sk.el_f, sk.hand_f) if front else (sk.sh_b, sk.el_b, sk.hand_b))
    if frac <= 1.0:
        end = (sh[0] + (el[0] - sh[0]) * frac, sh[1] + (el[1] - sh[1]) * frac)
        return R.capsule(W, H, sh, end, r)
    f2 = frac - 1.0
    end = (el[0] + (hd[0] - el[0]) * f2, el[1] + (hd[1] - el[1]) * f2)
    return R.capsule(W, H, sh, el, r) | R.capsule(W, H, el, end, r - 0.15)


def top_tunic(sk, cv):
    F = torso_frame(sk)
    cv.seg(_sleeve(sk, False, 0.6), 1, base=3)
    body = torso_mask(sk, grow=0.4, hem=-2.6, top=6.9)
    body |= F.poly([(-3.3, -1.0), (3.4, -1.0), (3.9, 2.8), (-3.6, 2.8)])
    belt = F.poly([(-4, -0.4), (4, -0.4), (4, 0.6), (-4, 0.6)])
    vcol = F.line((1.4, -6.8), (2.4, -5.0)) | F.line((2.4, -5.0), (2.9, -6.8))
    hem = F.line((-3.5, 2.8), (3.9, 2.8))
    cv.seg(body, 3, top=1, bottom=1, back=1, details=[(belt, 2), (vcol, 2), (hem, 3)])
    buckle = R.dilate(_px(F, 2.0, 0.1)) & body & belt
    cv.put(buckle, GREY[6], 3)
    cv.seg(_sleeve(sk, True, 0.6), 5)


def top_jacket(sk, cv):
    F = torso_frame(sk)
    cv.seg(_sleeve(sk, False, 1.85, r=1.55), 1, base=3)
    body = torso_mask(sk, grow=0.5, hem=-2.0, top=7.0)
    tail = F.poly([(-3.6, -1.0), (2.0, -1.0), (0.5, 4.6), (-4.4, 4.0)])
    fr = F.poly([(1.0, -1.0), (3.4, -1.0), (3.6, 2.4), (1.4, 2.2)])
    body |= tail | fr
    seam = F.line((1.6, -6.0), (1.6, 2.0))
    coll = F.poly([(-1.0, -8.0), (2.4, -8.0), (2.6, -6.2), (-1.4, -5.8)])
    cuffline = R.empty(W, H)
    cv.seg(body, 3, top=1, bottom=1, back=1, details=[(seam, 2), (F.line((-3.8, 0.0), (0.0, 0.0)), 3)])
    cv.seg(coll, 3, top=1, bottom=0, back=0, base=5)
    sl = _sleeve(sk, True, 1.85, r=1.55)
    hd = sk.hand_f
    cuff = sl & R.ellipse(W, H, hd[0], hd[1], 2.6, 2.6)
    cv.seg(sl, 5, details=[(cuff, 3)])


def top_plate(sk, cv):
    F = torso_frame(sk)

    def pauldron(front, slot):
        sh = sk.sh_f if front else sk.sh_b
        pa = R.ellipse(W, H, sh[0] + (0.3 if front else -0.2), sh[1] + 0.3, 2.5, 2.2)
        cv.seg(pa, slot, top=1, bottom=1, back=1, base=4 if front else 3,
               details=[(R.line(W, H, (sh[0] - 1.6, sh[1] + 1.1), (sh[0] + 1.6, sh[1] + 1.1)), 3)])

    # back pieces first so the cuirass (slot 3) is never overwritten by a lower slot
    cv.seg(_sleeve(sk, False, 0.75, r=1.7), 1, base=3)
    pauldron(False, 1)
    body = torso_mask(sk, grow=0.8, hem=-1.8, top=7.0)
    skirt = F.poly([(-3.6, -0.5), (3.6, -0.5), (4.0, 3.0), (-3.9, 3.0)])
    plates = F.line((-3.6, 1.2), (3.8, 1.2))
    pec = F.line((-1.0, -4.2), (3.0, -3.4))
    shine = F.line((1.8, -6.5), (2.8, -5.0))
    gorget = F.ell(-0.4, -7.4, 3.0, 1.5)
    cv.seg(body | skirt | gorget, 3, top=1, bottom=1, back=2, details=[(plates, 2), (pec, 3), (shine, 6)])
    cv.seg(_sleeve(sk, True, 0.75, r=1.7), 5)
    pauldron(True, 5)


# ---------------------------------------------------------------------------
# Bottoms (tintable)
# ---------------------------------------------------------------------------

def _hips(sk, grow=0.3, low=1.6):
    F = torso_frame(sk)
    return F.poly([(-3.0 - grow, -2.4), (2.8 + grow, -2.4), (2.9 + grow, low), (-3.1 - grow, low)])


def _boot(sk, front, from_knee=0.55, r=1.75):
    kn, an, to = ((sk.knee_f, sk.ank_f, sk.toe_f) if front else (sk.knee_b, sk.ank_b, sk.toe_b))
    st = (kn[0] + (an[0] - kn[0]) * from_knee, kn[1] + (an[1] - kn[1]) * from_knee)
    m = R.tapered(W, H, st, an, r, 1.4) | R.capsule(W, H, an, to, 1.3)
    return m, R.capsule(W, H, an, to, 1.3)


def bottom_trousers(sk, cv):
    for front, slot in ((False, 0), (True, 2)):
        leg = leg_mask(sk, front, r_th=1.9, r_sh=1.45, foot=False)
        b, sole = _boot(sk, front, 0.5)
        cv.seg(leg, slot, base=3 if not front else 4)
        cv.seg(b, slot, base=2 if not front else 3, top=1, details=[])
    cv.seg(_hips(sk), 3, details=[(torso_frame(sk).line((-3.3, -1.8), (3.2, -1.8)), 2)])


def bottom_shorts(sk, cv):
    F = torso_frame(sk)
    for front, slot in ((False, 0), (True, 2)):
        hp, kn = (sk.hip_f, sk.knee_f) if front else (sk.hip_b, sk.knee_b)
        mid = (hp[0] + (kn[0] - hp[0]) * 0.6, hp[1] + (kn[1] - hp[1]) * 0.6)
        sh = R.capsule(W, H, hp, mid, 2.0)
        b, _ = _boot(sk, front, 0.1, r=1.8)
        top_band = R.capsule(W, H, *(lambda kn, an: (kn, (kn[0] + (an[0] - kn[0]) * 0.25, kn[1] + (an[1] - kn[1]) * 0.25)))(
            *(((sk.knee_f, sk.ank_f) if front else (sk.knee_b, sk.ank_b)))), 2.0) & b
        cv.seg(sh, slot, base=3 if not front else 4)
        cv.seg(b, slot, base=2 if not front else 3, details=[(top_band, 4 if front else 3)])
    cv.seg(_hips(sk), 3)


def bottom_skirt(sk, cv):
    F = torso_frame(sk)
    for front, slot in ((False, 0), (True, 2)):
        b, _ = _boot(sk, front, 0.45, r=1.7)
        leg = leg_mask(sk, front, r_th=1.75, r_sh=1.4, foot=False)
        cv.seg(leg, slot, base=2 if not front else 3)
        cv.seg(b, slot, base=2 if not front else 3)
    sw = sk.pose.cape * 1.5
    skirt = F.poly([(-3.1, -2.4), (2.9, -2.4), (4.4, 3.6), (2.0, 4.2), (-1.0, 4.4),
                    (-4.6 - sw, 3.8)])
    folds = F.line((0.2, -0.5), (0.8, 3.8)) | F.line((-2.2, -0.5), (-2.8, 3.8))
    cv.seg(skirt, 3, top=1, bottom=1, back=1,
           details=[(folds, 3), (F.line((-3.3, -1.6), (3.0, -1.6)), 2)])


# ---------------------------------------------------------------------------
# Capes (tintable)
# ---------------------------------------------------------------------------

def _cape_poly(sk, length, width_bot, tatter):
    p = sk.pose
    F = torso_frame(sk)
    tf = F.p(1.0, -7.4)
    tb = F.p(-3.0, -6.6)
    flow = p.cape
    ang_b = -6 - 84 * flow
    ang_f = -2 - 80 * flow
    db = R.angdir(ang_b)
    df = R.angdir(ang_f)
    lift = p.cape_lift
    bb = (tb[0] + db[0] * length - width_bot * 0.5, tb[1] + db[1] * length - lift * length * 0.45)
    bf = (tf[0] + df[0] * length * 0.92, tf[1] + df[1] * length * 0.92 - lift * length * 0.4)
    # bottom hem (zigzag for tattered)
    pts = [tf, tb, bb]
    n = 5
    for i in range(1, n):
        t = i / n
        x = bb[0] + (bf[0] - bb[0]) * t
        y = bb[1] + (bf[1] - bb[1]) * t
        if tatter and i % 2 == 1:
            # notch back toward the shoulders
            vx, vy = (tf[0] + tb[0]) / 2 - x, (tf[1] + tb[1]) / 2 - y
            l = math.hypot(vx, vy) or 1
            x += vx / l * 2.2
            y += vy / l * 2.2
        pts.append((x, y))
    pts.append(bf)
    return R.polygon(W, H, pts), F


def cape_short(sk, cv):
    m, F = _cape_poly(sk, 10.0, 3.0, False)
    m |= F.ell(-1.0, -7.0, 3.6, 1.8)
    m = R.clean(m)
    cv.seg(m, -1, top=1, bottom=1, back=2, base=4,
           details=[(F.line((-2.0, -7.6), (0.6, -7.8)), 5)])


def cape_long(sk, cv):
    m, F = _cape_poly(sk, 15.0, 4.0, True)
    m |= F.ell(-1.0, -7.0, 3.8, 2.0)
    m = R.clean(m)
    cv.seg(m, -1, top=1, bottom=1, back=2, base=3)


# ---------------------------------------------------------------------------
# Weapons (own colours)
# ---------------------------------------------------------------------------

def _wframe(sk):
    d = R.angdir(sk.weapon_dir)
    n = (-d[1], d[0])
    return d, n


def _blade(sk, cv, length, width, guard, pommel=True, gem=None):
    d, n = _wframe(sk)
    h = sk.hand_f
    P = lambda a, b=0.0: (h[0] + d[0] * a + n[0] * b, h[1] + d[1] * a + n[1] * b)
    handle = R.capsule(W, H, P(-2.4), P(1.0), 0.75)
    g = R.capsule(W, H, P(1.6, -guard), P(1.6, guard), 0.8)
    blade = R.tapered(W, H, P(2.2), P(length - 1.5), width, width * 0.8)
    blade |= R.tapered(W, H, P(length - 1.5), P(length + 0.3), width * 0.8, 0.3)
    edge = R.line(W, H, P(3.0, 0), P(length - 1.0, 0))
    cv.seg(blade, 6, ramp=STEEL_RAMP, top=1, bottom=1, back=0, details=[(edge, 6)])
    cv.seg(handle, 6, ramp=LEATHER_RAMP, top=0, bottom=0, back=0)
    cv.seg(g, 6, ramp=GOLD_RAMP, top=1, bottom=1, back=0)
    if pommel:
        pm = R.ellipse(W, H, *P(-2.6), 0.9, 0.9)
        cv.seg(pm, 6, ramp=GOLD_RAMP if gem is None else gem, top=1, bottom=0, back=0)


def weapon_short(sk, cv):
    _blade(sk, cv, 8.5, 1.15, 2.0)


def weapon_long(sk, cv):
    _blade(sk, cv, 13.0, 1.25, 2.8, gem=CRYSTAL_RAMP)


def weapon_hammer(sk, cv):
    d, n = _wframe(sk)
    h = sk.hand_f
    P = lambda a, b=0.0: (h[0] + d[0] * a + n[0] * b, h[1] + d[1] * a + n[1] * b)
    shaft = R.capsule(W, H, P(-3.0), P(9.0), 0.8)
    cv.seg(shaft, 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0)
    c = P(10.5)
    head = R.polygon(W, H, [P(7.5, -4.0), P(11.9, -4.0), P(12.1, 3.6), P(7.3, 3.6)])
    band = R.polygon(W, H, [P(9.1, -4.5), P(10.3, -4.5), P(10.3, 4.5), P(9.1, 4.5)])
    cv.seg(head, 6, ramp=STEEL_RAMP, top=1, bottom=1, back=1, base=4)
    cv.seg(band & head, 6, ramp=GOLD_RAMP, top=0, bottom=0, back=0, outline=False)
    knob = R.ellipse(W, H, *P(-3.2), 1.0, 1.0)
    cv.seg(knob, 6, ramp=GOLD_RAMP, top=1, bottom=0, back=0)


# ---------------------------------------------------------------------------
# Registry
# ---------------------------------------------------------------------------

def _wrap(fn):
    return lambda sk, cv, v: fn(sk, cv)


VARIANTS = {
    "body": [("Base", draw_body)],
    "face": [("Bright", lambda sk, cv, v: draw_face(sk, cv, 1)),
             ("Determined", lambda sk, cv, v: draw_face(sk, cv, 2)),
             ("Gem-eyed", lambda sk, cv, v: draw_face(sk, cv, 3))],
    "hair": [("Scruffy", _wrap(hair_scruffy)), ("Bob", _wrap(hair_bob)),
             ("Long", _wrap(hair_long)), ("Ponytail", _wrap(hair_pony))],
    # hair_back index matches the hair style that needs it (None = no back piece)
    "hair_back": [("Long (back)", _wrap(hair_back_long), 3), ("Ponytail (back)", _wrap(hair_back_pony), 4)],
    "headgear": [("Wanderer Cap", _wrap(hat_cap)), ("Hedge-Witch Hat", _wrap(hat_witch)),
                 ("Horned Helm", _wrap(hat_helm))],
    "top": [("Tunic", _wrap(top_tunic)), ("Field Jacket", _wrap(top_jacket)),
            ("Plate Cuirass", _wrap(top_plate))],
    "bottom": [("Trousers & Boots", _wrap(bottom_trousers)), ("Shorts & Tall Boots", _wrap(bottom_shorts)),
               ("Kilt", _wrap(bottom_skirt))],
    "cape": [("Short Mantle", _wrap(cape_short)), ("Tattered Cloak", _wrap(cape_long))],
    "weapon": [("Shortblade", _wrap(weapon_short)), ("Longblade", _wrap(weapon_long)),
               ("Maul", _wrap(weapon_hammer))],
}


def body_slot_map(sk):
    cv = Canvas()
    draw_body(sk, cv, 1)
    ground_clip(cv)
    return cv


def ground_clip(cv):
    """Nothing may go below the ground line (row 47). Cloth/blades touching the ground get a
    clean outlined edge on row 46 instead of being cut mid-shade."""
    below = cv.rgba[47:, :, 3] > 0
    if below.any():
        cut = below[0] & (cv.rgba[46, :, 3] > 0)
        cv.rgba[46, cut] = np.array(GREY[1], dtype=np.uint8)
        cv.rgba[47:] = 0
        cv.slot[47:] = -99


def _sheathed(sk):
    """The skeleton a weapon is drawn on when it rests on the back: the grip just behind and
    above the back shoulder, the blade pointing down and back."""
    sh = sk.sh_b
    return dataclasses.replace(sk, hand_f=(sh[0] - 2.6, sh[1] - 3.4), weapon_dir=-14.0)


def _tool(sk, cv, kind):
    """Profession tools, the same for every weapon skin (own colours)."""
    d = R.angdir(sk.pose.tool_dir if sk.pose.tool_dir is not None else sk.weapon_dir)
    n = (-d[1], d[0])
    h = sk.hand_f
    Pt = lambda a, b=0.0: (h[0] + d[0] * a + n[0] * b, h[1] + d[1] * a + n[1] * b)
    if kind == "pick":
        cv.seg(R.capsule(W, H, Pt(-2.5), Pt(9.0), 0.75), 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0)
        head = R.polygon(W, H, [Pt(7.6, -4.6), Pt(9.4, -1.0), Pt(9.4, 1.0), Pt(7.6, 4.6),
                                Pt(8.8, 1.2), Pt(8.8, -1.2)])
        head |= R.capsule(W, H, Pt(8.6, -1.2), Pt(8.6, 1.2), 1.1)
        cv.seg(R.clean(head), 6, ramp=STEEL_RAMP, top=1, bottom=1, back=0)
    elif kind == "rod":
        cv.seg(R.capsule(W, H, Pt(-2.5), Pt(3.0), 0.8), 6, ramp=LEATHER_RAMP, top=0, bottom=0, back=0)
        rod = R.line(W, H, Pt(3.0), Pt(15.0))
        cv.put(rod, WOOD_RAMP[4], 6)
        tip = Pt(15.0)
        line_end = (tip[0], min(45.0, h[1] + 9.0))
        cv.put(R.line(W, H, tip, line_end) & ~rod, (230, 230, 240, 255), 6)
        cv.put(R.ellipse(W, H, line_end[0], line_end[1], 0.8, 0.8), (210, 70, 60, 255), 6)
    else:  # mallet
        cv.seg(R.capsule(W, H, Pt(-2.0), Pt(6.0), 0.7), 6, ramp=WOOD_RAMP, top=0, bottom=0, back=0)
        head = R.polygon(W, H, [Pt(5.4, -2.6), Pt(8.4, -2.6), Pt(8.4, 2.6), Pt(5.4, 2.6)])
        cv.seg(head, 6, ramp=STEEL_RAMP, top=1, bottom=1, back=1, base=4)


def hair_tips(cv, sk, back):
    """Hair tips / gradient: pixels far from the head centre blend towards the SECONDARY dye
    (three steps). Pixels a style already put on another channel keep it."""
    a = cv.rgba[..., 3] > 0
    if not a.any():
        return
    X, Y = R.grid(W, H)
    d = np.hypot(X - sk.head[0], Y - sk.head[1])
    r0, r1 = (6.0, 12.0) if back else (5.2, 8.6)
    q = np.round(np.clip((d - r0) / (r1 - r0), 0.0, 1.0) * 2.0) / 2.0
    free = a & (cv.dye[..., 0] == 0) & (cv.dye[..., 1] == 0)
    cv.dye[..., 0][free] = (q[free] * 255).astype(np.uint8)
    cv.pat[:] = False


def render_part(layer, vidx, sk, body_cv=None):
    entry = VARIANTS[layer][vidx]
    fn = entry[1]
    cv = Canvas()
    if layer == "weapon" and sk.pose.tool is not None:
        if body_cv is None:
            body_cv = body_slot_map(sk)
        if sk.pose.tool == "sheathed":
            fn(_sheathed(sk), cv, vidx + 1)
            ground_clip(cv)
            # behind the body (the layer is drawn last, so cut the body out of it)
            cv.erase(R.dilate(body_cv.slot >= 0, diag=True))
        else:
            _tool(sk, cv, sk.pose.tool)
            ground_clip(cv)
            hd = sk.hand_f
            cv.erase(R.ellipse(W, H, hd[0], hd[1], 1.35, 1.35) & (body_cv.slot == 5))
        return cv
    fn(sk, cv, vidx + 1)
    ground_clip(cv)
    if layer in ("body", "cape", "hair", "hair_back", "headgear", "hip", "face_acc"):
        # nothing may touch a cell edge (round-3 parts are big; the legacy ones never did)
        edge = np.zeros((H, W), dtype=bool)
        edge[0, :] = edge[:, 0] = edge[:, -1] = True
        cv.erase(edge)
    if layer in ("hair", "hair_back"):
        hair_tips(cv, sk, layer == "hair_back")
    if layer in ("body", "cape", "hair_back"):
        return cv
    if body_cv is None:
        body_cv = body_slot_map(sk)
    if layer == "weapon":
        # fingers wrap the grip: punch the hand out of the weapon
        hd = sk.hand_f
        cv.erase(R.ellipse(W, H, hd[0], hd[1], 1.35, 1.35) & (body_cv.slot == 5))
        return cv
    occl = (body_cv.slot > cv.slot) & (cv.slot > -99)
    cv.erase(occl)
    return cv


import parts_extra  # noqa: E402  (registers round-2 variants)
parts_extra.register(VARIANTS)
VARIANTS.setdefault("hip", [])
VARIANTS.setdefault("face_acc", [])
import cos_face  # noqa: E402  (round 3: eyes / mouths / brows / body variants)
cos_face.register(VARIANTS)
import cos_wear  # noqa: E402  (round 3: tops and bottoms)
cos_wear.register(VARIANTS)
import cos_head  # noqa: E402  (round 3: headgear)
cos_head.register(VARIANTS)
import cos_back  # noqa: E402  (round 3: back items, hip and face accessories)
cos_back.register(VARIANTS)
import cos_hair  # noqa: E402  (round 3: hairstyles)
cos_hair.register(VARIANTS)
import cos_weapons  # noqa: E402  (round 3: weapon skins)
cos_weapons.register(VARIANTS)
