"""Light pools, the slanted shaft and the haze bands (`assets/lights/`).

Pools and shaft are white with the falloff in alpha; the engine tints them. Their reach and mean brightness
matter for play (how far you see), so the band limits are tuned to them. Haze is drawn as banks of flat tones
that tile every 640 px; dots only join two tones. The haze of the ruins and the caverns is in ruins_bg.py and crystal_bg.py.
"""
from __future__ import annotations

import numpy as np

import artkit as kit
from artkit import hx

W, H = 640, 120


def turn_wave(t, *waves):
    """Sum of sines over t in turns: (cycles, amplitude, phase in turns), rounded."""
    return np.round(sum(amp * np.sin(2 * np.pi * (n * t + ph)) for n, amp, ph in waves), 6)


# --- pools of light --------------------------------------------------------------------------
def pool(size, bands, shift, wobble=0.022, strip=0.34):
    """A round pool in flat bands. Every band has its own slightly uneven, hand-cut edge; `shift` moves all
    edges (in bands) and sets the mean brightness, `strip` is the dotted part of a band."""
    c = (size - 1) / 2
    y, x = np.mgrid[0:size, 0:size] - c
    d = np.hypot(x, y) / (size / 2)
    turn = np.arctan2(y, x) / (2 * np.pi)
    level = np.zeros((size, size))
    for k in range(1, bands):
        uneven = turn_wave(turn, (3, wobble, 0.13 * k), (5, wobble * 0.6, 0.31 * k), (8, wobble * 0.3, 0.57 * k))
        glow = np.clip(1 - d * (1 + uneven), 0, 1) ** 1.15 * bands
        level += kit.dither(np.clip((glow - k + shift) / strip, 0, 1))
    out = np.full((size, size, 4), 255, np.uint8)
    out[..., 3] = np.round(level * 255 / bands)
    return out


def shaft():
    """Light through a crack: three strips side by side, uneven in width and length, thinner step by step."""
    h, w = 240, 64
    y, x = np.mgrid[0:h, 0:w]
    u = x - y // 8                            # across the strips, which lean to the right
    a = np.zeros((h, w))
    # left edge, width at the top, how much wider at the foot, brightness, length
    for x0, x1, spread, power, length in ((10, 13, 1, 1.9, 170), (16, 23, 4, 3.1, 236), (27, 29, 1, 2.3, 200)):
        grow = np.floor(spread * y / h + 0.5)
        inside = (u >= x0) & (u <= x1 + grow)
        fade = power * (1 - np.clip((y + (u - x0) * 0.8) / length, 0, 1)) ** 0.9
        steps = sum(kit.dither(np.clip((fade - k + 0.75) / 0.22, 0, 1)).astype(int) for k in range(1, 5))
        a = np.where(inside, steps, a)
    out = np.full((h, w, 4), 255, np.uint8)
    out[..., 3] = a * 34
    return out


# --- haze ------------------------------------------------------------------------------------
X = np.arange(W)
Y = np.arange(H)[:, None]


def around(cx):
    """Signed distance of every column to cx on the 640 px loop."""
    return (X - cx + W / 2) % W - W / 2


class Haze:
    """A band of haze: alpha in flat steps and one of two air tones per pixel."""

    def __init__(self, air, far):
        self.alpha = np.zeros((H, W))
        self.rgb = np.zeros((H, W, 3), np.uint8)
        self.rgb[:] = air[:3]
        self.air, self.far = air, far

    def lay(self, cover, alpha, far=False):
        """Paints where `cover` (0..1, dotted in between) wins; thicker haze is never thinned by it."""
        m = kit.dither(np.clip(cover, 0, 1)) & (alpha > self.alpha)
        self.alpha[m] = alpha
        self.rgb[m] = (self.far if far else self.air)[:3]

    def bank(self, top, alpha, soft=5, far=False):
        """Everything below the line `top` (one height per column)."""
        self.lay((Y - np.round(top) + 1) / soft, alpha, far)

    def sheet(self, cx, y, back, front, thick, alpha, lean=0.0, power=1.0, soft=1.6, far=False):
        """A long flat lens: `back` px to the left, `front` px to the right, `thick` high, rising to the
        right by `lean`. power < 1 = blunt ends, > 1 = needle ends."""
        d = around(cx)
        t = np.where(d < 0, -d / back, d / front)
        half = thick / 2 * np.clip(1 - t, 0, 1) ** power
        dist = np.round(half - np.abs(Y - (y - lean * d)), 6)
        self.lay(np.where(half > 0.4, dist / soft + 0.5, 0), alpha, far)

    def done(self):
        return np.dstack([self.rgb, self.alpha.astype(np.uint8)])


def heaps(base, puffs):
    """Top line of a smoke bank: round heads (cx, height, half width) standing on a base line."""
    top = np.full(W, float(base))
    for cx, up, half in puffs:
        t = np.clip(np.abs(around(cx)) / half, 0, 1)
        top = np.minimum(top, base + 6 - (up + 6) * np.round(np.sqrt(1 - t * t), 6))
    return top


def fog_foundry():
    """Warm sooty smoke that rolls: heads of uneven size, three banks deep, thin loose puffs above."""
    z = Haze(hx("c8785a"), hx("9c5a56"))
    banks = [(82, 34, True, [(40, 22, 46), (104, 34, 40), (160, 18, 44), (262, 26, 52), (322, 40, 38), (372, 24, 36),
                             (470, 20, 50), (548, 32, 44), (604, 16, 40)]),
             (97, 68, False, [(4, 18, 48), (76, 26, 40), (128, 13, 46), (216, 24, 52), (392, 18, 46),
                              (446, 30, 42), (506, 14, 44)]),
             (110, 104, False, [(56, 15, 52), (164, 20, 44), (226, 10, 40), (330, 18, 54),
                                (500, 20, 46), (560, 11, 44)]),
             (119, 140, False, [(110, 12, 56), (266, 13, 50), (420, 14, 60),
                                (604, 12, 48)])]
    for base, alpha, far, puffs in banks:
        z.bank(heaps(base, puffs), alpha, soft=3, far=far)
    for cx, y, back, front, thick in ((226, 47, 34, 26, 9), (424, 40, 26, 40, 10), (4, 52, 30, 22, 8)):
        z.sheet(cx, y, back, front, thick, 34, power=0.5, far=True)
    return z.done()


def gusts(base, crests):
    """Top line of a wind-combed bank: long backs that rise to the right and break off steeply."""
    top = np.full(W, float(base))
    for cx, up, back, front in crests:
        d = around(cx)
        t = np.clip(np.where(d < 0, 1 + d / back, 1 - d / front), 0, 1)
        top = np.minimum(top, base + 1 - (up + 1) * np.round(t ** 1.6, 6))
    return top


def fog_gale():
    """Wind-torn haze: combed crests that all lean to the right, long rags flying off them."""
    z = Haze(hx("aacdd2"), hx("86b0ba"))
    z.bank(gusts(80, [(96, 24, 150, 22), (250, 16, 110, 16), (420, 28, 160, 24), (590, 18, 130, 18)]), 32, 4, True)
    z.bank(gusts(94, [(40, 18, 120, 18), (190, 22, 130, 20), (340, 14, 100, 14), (520, 24, 150, 22)]), 66, 4)
    z.bank(gusts(107, [(120, 16, 120, 16), (286, 14, 110, 14), (450, 18, 130, 18), (620, 14, 120, 14)]), 102, 4)
    z.bank(gusts(117, [(60, 10, 110, 12), (230, 11, 120, 12), (390, 9, 100, 12), (560, 11, 120, 12)]), 138, 4)
    for cx, y, back, front, thick, alpha, far in (
            (150, 42, 130, 26, 6, 32, True), (330, 50, 110, 20, 5, 32, True), (500, 34, 140, 24, 6, 32, True),
            (640, 46, 100, 22, 5, 32, True), (236, 62, 110, 20, 6, 66, False), (460, 56, 120, 18, 6, 66, False),
            (40, 63, 100, 20, 5, 66, False), (330, 74, 100, 18, 5, 102, False), (566, 70, 110, 18, 5, 102, False),
            (150, 78, 90, 16, 5, 102, False)):
        z.sheet(cx, y, back, front, thick, alpha, lean=0.07, power=0.9, soft=1.2, far=far)
    return z.done()


def fog_tide():
    """Sea mist on still water: long level sheets lying over each other, open lanes between them."""
    z = Haze(hx("6f9c88"), hx("4b7f72"))
    swell = lambda base, up, k, ph: base - up * np.round(np.cos(2 * np.pi * (k * X / W + ph)), 6)
    z.bank(swell(92, 3, 2, .1), 32, 5, True)
    z.bank(swell(103, 2, 3, .45), 66, 4)
    z.bank(swell(112, 1.5, 2, .7), 102, 4)
    z.bank(swell(117, 1, 5, .2), 138, 3)
    for cx, y, back, front, thick, alpha, far in (
            (90, 58, 110, 150, 7, 32, True), (300, 48, 130, 90, 6, 32, True), (520, 62, 120, 130, 8, 32, True),
            (200, 74, 140, 110, 8, 32, True), (420, 80, 110, 150, 7, 66, False), (30, 84, 130, 90, 7, 66, False),
            (590, 88, 90, 120, 6, 66, False), (250, 94, 120, 130, 6, 102, False), (480, 99, 100, 90, 5, 102, False)):
        z.sheet(cx, y, back, front, thick, alpha, power=0.7, soft=1.3, far=far)
    return z.done()


def fog_dusk():
    """What the evening breathes: broad slow swells that rise from below, long level veils pulled off them."""
    z = Haze(hx("b48ab0"), hx("8a5f92"))
    swell = lambda base, *waves: base - turn_wave(X / W, *waves)
    z.bank(swell(82, (1, 9, .1), (3, 5, .4)), 32, 8, True)
    z.bank(swell(98, (2, 6, .6), (3, 3, .1)), 66, 7)
    z.bank(swell(110, (1, 3, .3), (4, 2.5, .8)), 102, 6)
    z.bank(swell(117, (3, 1.5, .5)), 138, 4)
    for cx, y, back, front, thick, alpha, far in (
            (150, 44, 150, 120, 7, 32, True), (450, 34, 160, 130, 6, 32, True), (610, 56, 110, 140, 8, 32, True), (330, 60, 120, 110, 6, 32, True),
            (240, 74, 140, 130, 7, 66, False), (500, 84, 130, 110, 6, 66, False), (20, 88, 110, 130, 7, 66, False),
            (400, 100, 120, 130, 6, 102, False), (110, 102, 100, 110, 5, 102, False)):
        z.sheet(cx, y, back, front, thick, alpha, power=0.6, soft=1.6, far=far)
    return z.done()


def fog_eaves():
    """Dust that hangs over the floor: long thin layers, hardly any body, one thicker roll low down."""
    z = Haze(hx("cfc0ac"), hx("a89a9c"))
    swell = lambda base, *waves: base - turn_wave(X / W, *waves)
    z.bank(swell(98, (2, 4, .2), (3, 3, .7)), 32, 7, True)
    z.bank(swell(110, (1, 4, .5), (4, 2, .3)), 66, 6)
    z.bank(swell(117, (2, 2, .9)), 102, 4)
    for cx, y, back, front, thick, alpha, far in (
            (90, 30, 170, 150, 4, 32, True), (380, 42, 180, 140, 4, 32, True), (560, 24, 120, 130, 3, 32, True), (250, 62, 150, 160, 5, 32, True),
            (520, 74, 160, 130, 5, 32, True), (60, 84, 130, 150, 4, 66, False), (340, 94, 150, 120, 4, 66, False), (600, 100, 100, 110, 4, 66, False)):
        z.sheet(cx, y, back, front, thick, alpha, power=0.6, soft=1.4, far=far)
    return z.done()


FILES = {
    "lights/light_s.png": lambda: pool(96, 7, 0.32),
    "lights/light_m.png": lambda: pool(160, 7, 0.32),
    "lights/light_l.png": lambda: pool(256, 7, 0.32),
    "lights/light_glint.png": lambda: pool(32, 6, 0.28, wobble=0.03, strip=0.5),
    "lights/shaft.png": shaft,
    "lights/fog_foundry.png": fog_foundry,
    "lights/fog_gale.png": fog_gale,
    "lights/fog_tide.png": fog_tide,
    "lights/fog_dusk.png": fog_dusk,
    "lights/fog_eaves.png": fog_eaves,
}
