"""Shared drawing kit of the paper doll (style rules: docs/ART_STYLE.md, format: docs/COSMETICS.md).

Every part is drawn from the shared skeleton (`rig.py`) into a `Canvas`, one 48x48 frame at a
time. A pixel carries a tone, a dye channel and a depth *slot*, so the layers can be stacked in
one fixed order and still look right:

    -1 behind the body (cape, hair_back)   0 far leg   1 far arm   2 near leg
     3 torso, hips                          4 head      5 near arm  6 weapon

`parts.render_part` erases a pixel of slot s where the body has a pixel in a higher slot: that is
what puts the near forearm over a coat.

Two ways to draw:

- **Head pieces** (hair, hats, faces) are hand-placed pixels: `Art` grids in the head frame. The
  head always sits on a whole pixel, so they are the same pixels on every frame.
- **Everything that bends** (limbs, torso, cloth) is a mask in a body frame plus hand-set tone
  planes: `Canvas.part(mask, slot, base, planes)`.

The head frame, in pixels from the head's centre pixel (x forward, y down):

    skull      x -5..5, y -4..5     (`HEAD` in doll_body.py)
    brows      y -2      eyes  x 2 and 4, y 0..1      mouth  x 3..4, y 3
    face skin  x 0..5, y -2..5: hair and hats leave it free
    hat line   a hat's lowest filled row is y -4 in front (x >= 0) and y -3..-2 behind; at the
               back its fill reaches at least x -7
    hair       above y 1 its fill stays inside x -7..6, so no hat has hair beside it; below that
               it may widen to x -10 (the part's own outline then closes the shape)
"""
from __future__ import annotations

import contextlib
import math

import numpy as np

import artkit as K
import raster as R
from rig import CELL

W = H = CELL
# Tones of the dyed parts (multiplied by the dye in game): 1 outline, 2 dark, 3 shade, 4 base,
# 5 light, 6 glint. Keep most of a part on 4 and 3.
T = {1: (40, 36, 44, 255), 2: (88, 80, 100, 255), 3: (136, 128, 144, 255), 4: (190, 186, 190, 255),
     5: (228, 226, 224, 255), 6: (255, 255, 255, 255)}
PRIMARY, SECONDARY, TRIM = 0, 1, 2      # dye channels of the `_dye.png` mask (characters.py)


def own(ramp):
    """An artkit ramp (0..5) addressed like T (1..6), for parts with their own colours."""
    return {i + 1: c for i, c in enumerate(ramp)}


STEEL, GOLD, LEATHER, TEAL, NAVY, CRIMSON, BONE, EMBER, MOSS, STONE = (own(r) for r in (
    K.STEEL, K.GOLD, K.LEATHER, K.TEAL, K.NAVY, K.CRIMSON, K.BONE, K.EMBER, K.MOSS, K.STONE))


# --- canvas ----------------------------------------------------------------------------------
class Canvas:
    """One frame of one layer. Besides the colour it records, per pixel, the dye channel, whether
    the pixel glows (stays lit in the dark) and whether a pattern may print on it."""

    def __init__(self):
        self.rgba = np.zeros((H, W, 4), dtype=np.uint8)
        self.slot = np.full((H, W), -99, dtype=np.int16)
        self.dye = np.zeros((H, W, 3), dtype=np.uint8)   # R secondary weight, G trim weight, B glow
        self.pat = np.zeros((H, W), dtype=bool)
        self.ink = np.zeros((H, W), dtype=bool)          # outline pixels
        self.thread = np.zeros((H, W), dtype=bool)       # outline of strings and cords: not kept on the body
        self.fingers = []                                # (hand, body slot) that also wrap the weapon
        self.ch, self.glow, self.patternable = PRIMARY, False, True

    @property
    def drawn(self):
        return self.rgba[..., 3] > 0

    @property
    def fill(self):
        """Drawn pixels that are not outline."""
        return self.drawn & ~self.ink

    @contextlib.contextmanager
    def channel(self, ch=None, glow=None, pattern=None):
        """Dye channel, glow and pattern printing of everything drawn inside."""
        old = (self.ch, self.glow, self.patternable)
        self.ch = self.ch if ch is None else ch
        self.glow = self.glow if glow is None else glow
        self.patternable = self.patternable if pattern is None else pattern
        try:
            yield self
        finally:
            self.ch, self.glow, self.patternable = old

    def _tag(self, mask, ch, glow, pattern=True):
        self.dye[mask] = (255 if ch == SECONDARY else 0, 255 if ch == TRIM else 0, 255 if glow else 0)
        self.pat[mask] = pattern and self.patternable and ch == PRIMARY and not glow

    def put(self, mask, color, slot, ch=None, glow=None):
        """Flat pixels, no outline."""
        self.rgba[mask] = color
        self.slot[mask] = slot
        self.ink[mask] = False
        self._tag(mask, self.ch if ch is None else ch, self.glow if glow is None else glow)

    def tone(self, mask, t, ch=None, glow=None):
        """Repaints pixels that are already filled (a belt, a seam, a patch) in tone t; keeps their
        slot and never touches the outline."""
        m = mask & self.fill
        self.rgba[m] = T[t]
        self._tag(m, self.ch if ch is None else ch, self.glow if glow is None else glow)

    def paint(self, mask, ch=None, glow=None):
        """Changes only the dye channel / glow of drawn pixels."""
        self._tag(mask & self.drawn, self.ch if ch is None else ch, self.glow if glow is None else glow)

    def part(self, mask, slot, base=4, planes=(), ramp=T, ring=True, inner=None, soft=2):
        """One shape: a one-pixel outline, a flat base tone, then `planes` = (mask, tone) in order
        (clipped to the shape). The outline is ink; where it crosses pixels of `inner` (default:
        what this layer has drawn so far) it is the dark tone `soft`, an inner line. soft=1 keeps
        it ink everywhere."""
        if not mask.any():
            return
        if ring:
            r = R.dilate(mask) & ~mask
            line = r & (self.fill if inner is None else inner)
            self.rgba[r] = ramp[1]
            self.rgba[line] = ramp[soft]
            self.slot[r] = slot
            self._tag(r, self.ch, False, pattern=False)
            self.ink[r] = True
            if soft > 1:
                self.ink[line] = False
        self.put(mask, ramp[base], slot)
        for pm, t in planes:
            self.rgba[pm & mask] = ramp[t]

    def erase(self, mask):
        self.rgba[mask] = 0
        self.slot[mask] = -99
        self.dye[mask] = 0
        self.pat[mask] = False
        self.ink[mask] = False


def flesh(sk):
    """The body's own filled pixels: pass as `inner` so a garment's edge on skin is a soft line."""
    if not hasattr(sk, "_flesh"):
        from redraw import doll_body
        cv = Canvas()
        doll_body.draw_body(sk, cv)
        sk._flesh = cv.fill
    return sk._flesh


# --- masks -----------------------------------------------------------------------------------
def none():
    return R.empty(W, H)


def edge(m, dx, dy):
    """Pixels of m whose neighbour at (dx, dy) is outside: edge(m, 0, 1) = the bottom row."""
    return m & ~R.shift(m, -dx, -dy)


def lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def cap(a, b, r):
    return R.capsule(W, H, a, b, r)


def taper(a, b, r0, r1):
    return R.tapered(W, H, a, b, r0, r1)


def disc(c, r, ry=None):
    return R.ellipse(W, H, c[0], c[1], r, r if ry is None else ry)


def line(a, b):
    return R.line(W, H, (math.floor(a[0]), math.floor(a[1])), (math.floor(b[0]), math.floor(b[1])))


def poly(pts):
    return R.polygon(W, H, pts)


def direction(deg):
    """Unit vector of a pose angle (0 = down, 90 = forward, 180 = up)."""
    a = math.radians(deg)
    return (K.sin(a), K.cos(a))


class Frame:
    """Local frame: x = forward, y = down, turned by deg (+ = tilt forward)."""

    def __init__(self, origin, deg):
        self.o, self.deg = origin, deg
        self.r = math.radians(deg)
        self.c, self.s = K.cos(self.r), K.sin(self.r)

    def p(self, x, y):
        return (self.o[0] + x * self.c - y * self.s, self.o[1] + x * self.s + y * self.c)

    def poly(self, pts):
        return R.polygon(W, H, [self.p(*q) for q in pts])

    def blob(self, pts):
        """Smooth closed outline through the points."""
        return R.polygon(W, H, K.spline([self.p(*q) for q in pts]))

    def ell(self, x, y, rx, ry, rot=0.0):
        c = self.p(x, y)
        return R.ellipse(W, H, c[0], c[1], rx, ry, self.r + rot)

    def cap(self, a, b, r):
        return R.capsule(W, H, self.p(*a), self.p(*b), r)

    def taper(self, a, b, r0, r1):
        return R.tapered(W, H, self.p(*a), self.p(*b), r0, r1)

    def line(self, *pts):
        m = none()
        q = [self.p(*p) for p in pts]
        for a, b in zip(q, q[1:]):
            m |= line(a, b)
        return m

    def px(self, *pts):
        """Single pixels at local points."""
        m = none()
        for q in pts:
            x, y = self.p(*q)
            x, y = int(math.floor(x)), int(math.floor(y))
            if 0 <= x < W and 0 <= y < H:
                m[y, x] = True
        return m

    def band(self, y0, y1, x0=-20, x1=20):
        """The strip y0 <= y <= y1 of the frame (a belt, a hem line, a stripe)."""
        X, Y = self.local()
        return (Y >= y0) & (Y <= y1) & (X >= x0) & (X <= x1)

    def local(self):
        """(x, y) of every pixel centre in this frame."""
        X, Y = R.grid(W, H)
        dx, dy = X - self.o[0], Y - self.o[1]
        return np.round(dx * self.c + dy * self.s, 6), np.round(dy * self.c - dx * self.s, 6)


# --- hand-placed pixels ----------------------------------------------------------------------
def _turn(cells, deg):
    """Three integer shears: turns placed pixels without holes or doubled pixels."""
    deg = (deg + 180) % 360 - 180
    while deg > 45:
        cells = {(-y, x): c for (x, y), c in cells.items()}
        deg -= 90
    while deg < -45:
        cells = {(y, -x): c for (x, y), c in cells.items()}
        deg += 90
    a = math.radians(deg)
    t, s = -round(math.tan(a / 2), 9), K.sin(a)

    def r(v):
        return int(math.floor(v + 0.5))
    cells = {(x + r(t * y), y): c for (x, y), c in cells.items()}
    cells = {(x, y + r(s * x)): c for (x, y), c in cells.items()}
    return {(x + r(t * y), y): c for (x, y), c in cells.items()}


# Characters of an `Art` grid -> (tone, channel, glow).
KEY = {**{str(t): (t, PRIMARY, False) for t in range(1, 7)},
       **{"abcdef"[t - 1]: (t, SECONDARY, False) for t in range(1, 7)},
       **{"ABCDEF"[t - 1]: (t, TRIM, False) for t in range(1, 7)},
       "*": (6, TRIM, True), "+": (5, TRIM, True), "@": (6, SECONDARY, True), "&": (5, SECONDARY, True)}


class Art:
    """Hand-placed pixels. (ox, oy) is the grid cell that lies on the frame's origin pixel.

    1-6 = main dye tones, a-f = second dye tones 1-6, A-F = trim dye tones 1-6, * + = glowing trim,
    @ & = glowing second dye; '.' and ' ' are empty. Tones 1 (a, A) are ink lines inside the piece;
    the outer outline is added by `draw`."""

    def __init__(self, rows, ox, oy):
        if isinstance(rows, str):
            rows = rows.strip("\n").split("\n")
        self.cells = {(i - ox, j - oy): ch for j, row in enumerate(rows)
                      for i, ch in enumerate(row) if ch not in ". "}

    @classmethod
    def of(cls, cells):
        a = cls([], 0, 0)
        a.cells = dict(cells)
        return a

    def moved(self, fn):
        """A copy with fn({(x, y): char}) -> {(x, y): char} applied (sway, a loose feather...)."""
        return Art.of(fn(self.cells))

    def shifted(self, dx, dy):
        return Art.of({(x + dx, y + dy): c for (x, y), c in self.cells.items()})

    def __or__(self, other):
        """Both, `other` on top."""
        return Art.of({**self.cells, **other.cells})

    @property
    def bottom(self):
        return max(y for _, y in self.cells) + 1

    def place(self, fr):
        """{char: mask}. Tilts under 9 degrees keep the drawing upright and crisp."""
        cells = self.cells if abs(fr.deg) < 9 else _turn(self.cells, fr.deg)
        x0, y0 = int(math.floor(fr.o[0])), int(math.floor(fr.o[1]))
        out = {}
        for (x, y), ch in cells.items():
            if 0 <= x + x0 < W and 0 <= y + y0 < H:
                out.setdefault(ch, none())[y + y0, x + x0] = True
        return out


def draw(cv, art, fr, slot, inner=None, soft=2, ring=True):
    """Draws a dyed `Art` with its outline. Returns the filled mask."""
    masks = art.place(fr)
    whole = none()
    for m in masks.values():
        whole |= m
    cv.part(whole, slot, 4, inner=inner, soft=soft, ring=ring)
    for ch, m in sorted(masks.items()):
        t, chan, glow = KEY[ch]
        cv.put(m, T[t], slot, ch=chan, glow=glow)
        if t == 1:
            cv.ink[m] = True
    return whole


def stamp(cv, art, fr, slot, key):
    """Draws an `Art` in its own colours without an outline (faces). key: char -> colour, or
    (colour, channel) or (colour, channel, glow) for a dyed pixel."""
    for ch, m in sorted(art.place(fr).items()):
        k = key[ch]
        if isinstance(k[0], tuple):
            cv.put(m, k[0], slot, ch=k[1], glow=len(k) > 2 and k[2])
        else:
            cv.put(m, k, slot, ch=PRIMARY)


# --- body frames and shapes ------------------------------------------------------------------
def head_frame(sk):
    return Frame(sk.head, sk.head_rot)


def torso_frame(sk):
    """Origin at the hips; up the torso is negative y (shoulders about y -6, neck -7.5)."""
    return Frame(sk.hip, round(math.degrees(math.atan2(sk.up[0], -sk.up[1])), 6))


def hat_frame(sk, bottom=0.0):
    """The head frame, unless the pose knocks the hat off: pose.hat = (x, y, turn, mode), 'air' =
    origin at (x, y), 'ground' = the hat's lowest row (local y `bottom`) stands on y."""
    h = sk.pose.hat
    if h is None:
        return head_frame(sk)
    x, y, turn, mode = h
    if mode == "ground":
        y = y - bottom * K.cos(math.radians(turn))
    return Frame((x, y), turn)


def arm(sk, front):
    """(shoulder, elbow, hand)"""
    return (sk.sh_f, sk.el_f, sk.hand_f) if front else (sk.sh_b, sk.el_b, sk.hand_b)


def leg(sk, front):
    """(hip, knee, ankle, toe)"""
    return ((sk.hip_f, sk.knee_f, sk.ank_f, sk.toe_f) if front else
            (sk.hip_b, sk.knee_b, sk.ank_b, sk.toe_b))


HAND_R = 1.75


def hand(c, r=HAND_R):
    return disc(c, r)


def arm_mask(sk, front, r_up=1.45, r_lo=1.3):
    sh, el, hd = arm(sk, front)
    return cap(sh, el, r_up) | cap(el, hd, r_lo) | hand(hd)


def leg_mask(sk, front, r_th=1.85, r_sh=1.6, r_ft=1.3, foot=True):
    hp, kn, an, to = leg(sk, front)
    m = cap(hp, kn, r_th) | cap(kn, an, r_sh)
    return m | cap(an, to, r_ft) if foot else m


def torso_mask(sk, grow=0.0, hem=1.4, top=7.0):
    """Chest, waist and hips; `grow` widens it for clothes (0.5 a shirt, 1.0 a padded coat)."""
    g = grow
    return torso_frame(sk).poly([
        (-3.3 - g, -top - g * 0.5), (2.8 + g, -top - g * 0.5), (3.5 + g, -top + 1.6), (2.7 + g, -3.0),
        (3.1 + g, 0.0), (3.0 + g, hem), (-3.1 - g, hem), (-3.3 - g, 0.0), (-3.0 - g, -3.0), (-3.8 - g, -top + 1.6)])


def sleeve(sk, front, reach=1.0, r=1.9, r_end=None):
    """A sleeve from the shoulder: reach 1 = to the elbow, 2 = to the wrist."""
    sh, el, hd = arm(sk, front)
    r_end = r if r_end is None else r_end
    if reach <= 1.0:
        return taper(sh, lerp(sh, el, reach), r, r_end)
    return cap(sh, el, r) | taper(el, lerp(el, hd, reach - 1.0), r, r_end)


# --- secondary motion ------------------------------------------------------------------------
def trail(cells, sw, lift, start=-4, span=4.0, gain=(0.45, 0.7)):
    """Moves the pixels behind column `start` with the pose's hair motion: the further back, the
    more they trail (sw) and rise (lift). Gaps are filled, so a tuft stretches."""
    out = {}
    for (x, y), ch in cells.items():
        t = max(0.0, (start - x) / span)
        dx, dy = -int(round(sw * t * gain[0])), -int(round(lift * t * gain[1]))
        for k in range(0, dx - 1, -1):
            out.setdefault((x + k, y + dy), ch)
        out[(x + dx, y + dy)] = ch
    return out


def hang(cells, sw, lift, start=2, span=6.0, gain=(1.0, 0.7)):
    """Moves the pixels below row `start` (long hair, tassels, veils): the lower, the more they
    trail back (sw) and shorten (lift)."""
    out = {}
    for (x, y), ch in sorted(cells.items(), key=lambda c: c[0][1]):
        t = max(0.0, (y - start) / span)
        out[(x - int(round(sw * t * gain[0])), y - int(round(lift * t * gain[1])))] = ch
    return out
