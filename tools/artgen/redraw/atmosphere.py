"""The textures of the air in front of the play (`assets/atmosphere/`): `mist.png`, `mist_banks.png`,
`shafts.png`, the insects, ash and dust.

mist, banks and shafts are data, not pictures: the shader reads single channels and cuts them into flat tones itself.
The dark shapes close to the camera are in atmosphere_front.py and atmosphere_frame.py, the lamps in atmosphere_lamps.py."""
from __future__ import annotations

import numpy as np

import artkit as kit
import raster as R
from artkit import hx

MIST = (256, 128)
SHAFTS = 512


# --- mist ------------------------------------------------------------------------------------
def waves(u, v, reach, band, seed):
    """Smooth hills that wrap at 1 in u and v: whole-numbered waves, weighted round a ring. `reach` = the waves
    across and down at the ring, `band` = how wide the ring is (0.3 = even hills, 0.6 = mixed sizes)."""
    out = np.zeros(np.broadcast(u, v).shape)
    nx, ny = int(reach[0] * (1 + 2.5 * band)) + 1, int(reach[1] * (1 + 2.5 * band)) + 1
    for i in range(nx + 1):
        for j in range(-ny, ny + 1):
            if i == 0 and j <= 0:
                continue
            r = ((i / reach[0]) ** 2 + (j / reach[1]) ** 2) ** 0.5
            weight = round(2.0 ** (-((r - 1) / band) ** 2 * 1.5), 9)
            if weight > 0.02:
                out += weight * (0.4 + R.hash01(i, j, seed)) * kit.nsin(2 * np.pi * (i * u + j * v + R.hash01(i, j, seed + 1)))
    return np.round(out / np.abs(out).max(), 7)


def level(a):
    """Spreads the values evenly over 0..255: a cut at t leaves the share 1 - t standing."""
    a = np.round(a, 6)
    rank = np.searchsorted(np.sort(a, axis=None), a, side="right") / a.size
    return np.round(rank * 255).astype(np.uint8)


def bank(x, y, cx, cy, back, front, up, down, lean, ph, size=MIST):
    """One long bank on the loop: it tapers over `back` px to the left and `front` px to the right, thins out over
    `up` px above and more sharply over `down` px below, rises to the right by `lean` and rolls a little."""
    w, h = size
    d = (x - cx + w / 2) % w - w / 2
    t = np.clip(np.where(d < 0, -d / back, d / front), 0, 1)
    body = np.round((1 - t * t) ** 1.5, 9)
    mid = cy - lean * d + 0.16 * up * kit.nsin(2 * np.pi * (d / (0.8 * (back + front)) + ph))
    dy = (y - mid + h / 2) % h - h / 2
    thick = np.where(dy < 0, up, down) * (0.35 + 0.65 * body)
    return body * np.round(np.exp(-(dy / thick) ** 2), 9)


# centre x, y, reach to the left, to the right, thickness above, below, brightness
BANKS = ((34, 12, 52, 84, 9, 6, 1.0), (154, 18, 40, 50, 7, 5, 0.7), (214, 5, 40, 58, 6, 4, 0.6),
         (90, 38, 50, 48, 7, 5, 0.75), (210, 46, 84, 74, 12, 7, 1.0), (20, 52, 48, 60, 6, 4, 0.55),
         (64, 70, 70, 88, 12, 7, 0.95), (178, 72, 46, 60, 9, 6, 0.8), (242, 80, 44, 48, 6, 4, 0.6),
         (110, 98, 70, 80, 10, 6, 1.0), (222, 104, 72, 58, 10, 6, 0.95), (28, 100, 50, 46, 7, 4, 0.65), (160, 118, 50, 44, 5, 4, 0.5))


def mist():
    """R: wide low banks of fog, G: small torn wisps, both 0..255 and wrapping both ways. B is empty."""
    w, h = MIST
    y, x = np.mgrid[0:h, 0:w]
    u, v = x / w, y / h
    drift = 0.16 * waves(u, v, (2, 4), 0.35, 19) + 0.05 * waves(u, v, (7, 9), 0.3, 23)
    for k, (cx, cy, back, front, up, down, power) in enumerate(BANKS):
        drift += power * bank(x, y, cx, cy, back, front, up, down, 0.03 * (k % 3 - 1), 0.37 * k)
    # wisps: one in every field of a 4 x 6 grid, off its middle, on air that pulls them out of line
    xx = x + 7 * waves(u, v, (2, 5), 0.35, 31)
    yy = y + 5 * waves(u, v, (3, 3), 0.35, 37)
    torn = 0.24 * waves(u, v, (4, 7), 0.35, 43) + 0.09 * waves(u, v, (9, 12), 0.25, 53)
    for k in range(24):
        r = [R.hash01(k, i, 61) for i in range(7)]
        j, i = divmod(k, 4)
        torn += (0.45 + 0.55 * r[0]) * bank(xx, yy, (i + 0.5 * (j % 2) + 0.7 * r[1]) * w / 4, (j + 0.7 * r[2]) * h / 6,
                                           18 + 34 * r[3], 14 + 26 * r[4], 3.4 + 3 * r[5], 2.4 + 1.4 * r[5], 0.24 * r[6] - 0.08, r[2])
    out = np.zeros((h, w, 4), np.uint8)
    out[..., 0], out[..., 1], out[..., 3] = level(drift), level(torn), 255
    return out


# --- cloud banks and storm streaks -----------------------------------------------------------
BANKS_SIZE = (512, 256)
# One bank a line: foot (x, y), then its heads: (x from the foot's middle, height, half width)
CLOUDS = (((96, 74), (-92, 22, 30), (-56, 44, 32), (-14, 66, 38), (30, 50, 32), (66, 58, 30), (98, 26, 28)),
          ((362, 58), (-98, 18, 28), (-64, 36, 30), (-24, 48, 34), (18, 64, 36), (60, 42, 32), (96, 22, 30)),
          ((232, 144), (-112, 24, 30), (-74, 52, 34), (-30, 40, 30), (12, 70, 40), (58, 54, 34), (96, 30, 30), (122, 16, 22)),
          ((478, 158), (-84, 26, 30), (-44, 60, 36), (-2, 46, 30), (36, 56, 32), (74, 28, 30)),
          ((66, 226), (-88, 20, 28), (-50, 40, 32), (-8, 62, 38), (36, 44, 32), (74, 24, 28)),
          ((334, 240), (-118, 20, 28), (-84, 42, 32), (-40, 68, 38), (4, 48, 32), (44, 60, 34), (86, 36, 32), (118, 16, 24)))
# Streaks: head (x, y), length of the tail to the left and of the tip to the right, thickness, brightness
STREAKS = ((150, 14, 190, 46, 3.4, 1.0), (420, 26, 130, 34, 2.4, 0.7), (300, 44, 230, 52, 4.2, 1.0), (60, 58, 110, 30, 2.2, 0.65),
           (500, 70, 200, 44, 3.6, 0.95), (220, 86, 150, 40, 2.6, 0.75), (390, 100, 170, 38, 3.0, 0.85), (110, 112, 240, 50, 4.4, 1.0),
           (300, 130, 120, 32, 2.2, 0.6), (480, 142, 210, 48, 3.8, 1.0), (180, 158, 160, 40, 2.8, 0.8), (350, 174, 220, 46, 4.0, 0.95),
           (40, 188, 140, 34, 2.4, 0.7), (250, 204, 180, 42, 3.2, 0.9), (450, 218, 120, 30, 2.2, 0.65), (120, 232, 200, 48, 3.8, 1.0),
           (370, 246, 150, 38, 2.8, 0.8))


def mist_banks():
    """R: big billowing cloud banks with clear air between them, G: long streaks torn by a wind to the right. Full range
    in both, spread evenly like mist.png, and wrapping both ways."""
    w, h = BANKS_SIZE
    y, x = np.mgrid[0:h, 0:w]
    u, v = x / w, y / h
    cloud = 0.05 * waves(u, v, (4, 5), 0.35, 71) + 0.035 * waves(u, v, (13, 11), 0.3, 73)
    pull = 13 * waves(u, v, (4, 5), 0.35, 76)
    roll = 7 * waves(u, v, (9, 5), 0.4, 77) + 2.5 * waves(u, v, (17, 11), 0.3, 78)
    for (fx, fy), *heads in CLOUDS:
        # domes on one flat foot; the highest wins, softly, and their creases show in the top tones
        near = np.zeros((h, w))
        for k, (dx, up, half) in enumerate(heads):
            ax = ((x + pull - fx - dx + w / 2) % w - w / 2) / (1.45 * half)
            ay = (y + roll - fy + 24 + h / 2) % h - h / 2 - 24
            ay = np.where(ay < 0, ay / up, ay / (9 + 3 * (k % 2)))
            near += np.round(np.exp(-4 * (ax * ax + ay * ay) ** 1.2), 9)
        cloud += np.round(near ** 0.4, 9)
    # the wind pulls every streak along the same long waves
    yy = y + 5 * waves(u, v, (2, 1.5), 0.3, 79) + 1.2 * waves(u, v, (7, 6), 0.3, 83)
    streak = 0.07 * waves(u, v, (2, 14), 0.3, 89)
    for k, (hx_, hy, tail, tip, thick, power) in enumerate(STREAKS):
        streak += power * bank(x, yy, hx_, hy, tail, tip, thick, thick * 0.8, 0.025 * (k % 3 - 1), 0.29 * k, BANKS_SIZE)
    out = np.zeros((h, w, 4), np.uint8)
    out[..., 0], out[..., 1], out[..., 3] = level(cloud), level(streak), 255
    return out


# --- shafts ----------------------------------------------------------------------------------
# left edge, width, edge tone on the left and on the right (px), phase of the slow breathing (turns)
SHAFT_ROW = ((22, 56, 5, 9, 0.00), (112, 10, 2, 2, 0.62), (196, 13, 2, 3, 0.31), (268, 42, 6, 4, 0.47), (404, 9, 2, 2, 0.84))


def shafts():
    """Two rows, grey. 0: light across the shafts (255 core, 128 edge, 0 dark), wraps. 1: the phase of the shaft
    nearest to the column, 0..255 for one turn."""
    row = np.zeros((2, SHAFTS), np.uint8)
    x = np.arange(SHAFTS)
    far = np.full(SHAFTS, float(SHAFTS))
    for x0, width, left, right, phase in SHAFT_ROW:
        row[0, x0:x0 + width] = 128
        row[0, x0 + left:x0 + width - right] = 255
        away = np.abs((x - (x0 + (width - 1) / 2) + SHAFTS / 2) % SHAFTS - SHAFTS / 2) - width / 2
        row[1, away < far] = round(phase * 256)
        far = np.minimum(far, away)
    return np.dstack([row, row, row, np.full_like(row, 255)])


# --- insects ---------------------------------------------------------------------------------
INSECT_CELLS = (("..p.....", "..pp....", "..sp....", "...ss..."),
                ("........", ".pp.....", "..pp....", "...ss..."),
                ("........", "........", "...ss...", "..pp....", "..p....."),
                ("........", "........", ".pps....", "...ss..."))


def insects():
    """Four 8x8 cells: a moth from the side, wings up, half, down, half."""
    s = kit.Spr(32, 8)
    for k, art in enumerate(INSECT_CELLS):
        s.stamp(art, 8 * k + 1, 2, {"p": hx("d9c6a0"), "s": hx("7d6570")})
    return s


# --- ash -------------------------------------------------------------------------------------
def ash():
    """Three 8x8 frames of a flake that turns over: flat, on edge, tilted."""
    s = kit.Spr(24, 8)
    for k, art in enumerate((("aab", ".b."), (".a.", ".b."), (".aa", "b.."))):
        s.stamp(art, 8 * k + 2, 3, {"a": hx("a4a8b8"), "b": hx("6c7088")})
    return s


# --- dust ------------------------------------------------------------------------------------
def dust():
    """Three 8x8 frames of a wisp of fluff that turns as it sinks, for the Eaves; the same cells as ash.png."""
    s = kit.Spr(24, 8)
    for k, art in enumerate(((".a..", "aabb", "..b."), (".a.", "ab.", ".b.", "..b"), ("..a.", ".aab", "bb.."))):
        s.stamp(art, 8 * k + 2, 2, {"a": hx("e6e0d2"), "b": hx("b0a7a8")})
    return s


FILES = {
    "atmosphere/mist.png": mist,
    "atmosphere/mist_banks.png": mist_banks,
    "atmosphere/shafts.png": shafts,
    "atmosphere/insects.png": insects,
    "atmosphere/ash.png": ash,
    "atmosphere/dust.png": dust,
}
